//! `public reproduce`: figures a public operator printed, added up again from the filing cells they
//! were read from (plan §32.3 and §32.7, GATE-PUB-01, BD-059).
//!
//! The operator pins one `FMT-ISSUER-MIRROR-1` file. Its codec has added every identity up from the
//! rows before anything is shown. Without `--kat` each identity of the issuer is listed as the mirror
//! carries it. `--kat 19` and `--kat 33` go further and hold the mirror against amounts compiled in
//! here, so a mirror that is consistent with itself and wrong does not pass.
//!
//! Nothing is fetched, converted or written, and agreement shows what the filings print, not that it
//! is true.

mod known;

use std::collections::{BTreeMap, BTreeSet};

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{
    EnvelopeClaim, EnvelopeClaimProvenance, ListPage, format_dc_instant_rfc3339, parse_json_bounded,
};
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_core::rights::LicenceLane;
use fdcare_core::rights::issuer_mirror::{
    Capture, Cell, FORMAT, Filing, ISSUERS, IssuerMirror, MAX_CELLS, MAX_HEADER_BYTES,
    MAX_ROW_BYTES, Published, Rounding, Series, Unit,
};
use fdcare_core::rights::source_manifest::SnapshotRefusal;
use fdcare_core::rights::source_manifest::wire::encode_source_rights_json;
use fdcare_core::time::DcInstant;

use super::atlas_source::{absolute, admitted_producer, read_file};
use super::store_read::{ReadError, RetainedCursor as Cursor, precise_clock};
use super::{
    AnchorFreshness, CliEnv, CliRegistries, CliResult, DeterminismClass, EnvelopeAnchor,
    EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue, Locator, NextAction,
    ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow, build_refusal_cli_result,
    fdcare_cmd, format_trace,
};
use known::{COMPARABLE, EIGHT, GAPS, Known, MEASURE, SCI, SUPPORT, Sum, YEAR_END};

const MIRROR: &str = "FDCARE_ISSUER_MIRROR";
const PIN: &str = "FDCARE_ISSUER_MIRROR_DIGEST";
const CURSOR_FAMILY: &str = "public1";
/// Rows, their claims and their filings on one page. The rest of an envelope needs under 8 KiB.
const PAGE_BYTES: usize = 24 * 1024;
const MAX_MIRROR_BYTES: usize = MAX_HEADER_BYTES + (MAX_CELLS + 2) * MAX_ROW_BYTES;
const DAY_MICROS: i64 = 86_400_000_000;

fn string(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut value = JsonObject::new();
    for (key, field) in fields {
        value.insert(key, field);
    }
    JsonValue::Object(value)
}

fn refused(refusal: SnapshotRefusal) -> ReadError {
    ReadError(refusal.code_num, refusal.detail)
}

fn unequal(detail: String) -> ReadError {
    ReadError(144, detail)
}

fn missing(detail: String) -> ReadError {
    ReadError(250, detail)
}

/// Which list of known answers the mirror is held against.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kat {
    /// `KAT-DC-19`: the eight FY2025 identities and the two open gaps.
    Annual,
    /// `KAT-DC-33`: comparable services on two base years.
    Bases,
}

impl Kat {
    fn name(self) -> &'static str {
        match self {
            Self::Annual => "KAT-DC-19",
            Self::Bases => "KAT-DC-33",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Exact,
    /// The total is off by no more than one unit of its last digit.
    RoundingResidual,
    /// The issuer's own figures disagree, and the gap stays open.
    Conflicted,
}

impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "Exact",
            Self::RoundingResidual => "RoundingResidual",
            Self::Conflicted => "Conflicted",
        }
    }
}

/// One published figure and what it is held against.
struct Row<'a> {
    id: String,
    cell: &'a Cell,
    /// What `cell` should be: the sum of its parts, or the known answer when it has none.
    observed: Published,
    residual: Published,
    rule: &'static str,
    verdict: Verdict,
    known: Option<Published>,
    terms: Vec<(&'a Cell, i8)>,
}

/// One issuer's part of a pinned mirror.
struct Book<'a> {
    mirror: &'a IssuerMirror,
    pin: Digest32,
    issuer: u32,
    name: &'static str,
    synthetic: bool,
}

impl<'a> Book<'a> {
    fn cell(&self, accession: &str, name: &str) -> Result<&'a Cell, ReadError> {
        self.mirror
            .parts()
            .cells
            .iter()
            .find(|cell| cell.accession == accession && cell.cell == name)
            .ok_or_else(|| missing(format!("filing {accession} has no cell `{name}`")))
    }

    fn filing(&self, cell: &Cell) -> Result<&'a Filing, ReadError> {
        self.mirror
            .parts()
            .filings
            .iter()
            .find(|filing| filing.accession == cell.accession)
            .ok_or_else(|| missing(format!("filing {} is not in the mirror", cell.accession)))
    }

    fn series(&self, cell: &Cell) -> Result<&'a Series, ReadError> {
        self.mirror
            .parts()
            .series
            .iter()
            .find(|series| series.id == cell.series)
            .ok_or_else(|| missing(format!("series `{}` is not in the mirror", cell.series)))
    }

    /// Every identity of the issuer, as the mirror carries it.
    fn identities(&self) -> Result<Vec<Row<'a>>, ReadError> {
        let mut rows = Vec::new();
        for identity in &self.mirror.parts().identities {
            let cell = self.cell(&identity.accession, &identity.total)?;
            if self.filing(cell)?.issuer_cik != self.issuer {
                continue;
            }
            let terms = identity
                .terms
                .iter()
                .map(|(name, sign)| Ok((self.cell(&identity.accession, name)?, *sign)))
                .collect::<Result<Vec<_>, ReadError>>()?;
            rows.push(Row {
                id: identity.id.clone(),
                cell,
                observed: add_up(&terms)?,
                residual: identity.residual,
                rule: identity.rounding.as_str(),
                verdict: match identity.rounding {
                    Rounding::Conflicted => Verdict::Conflicted,
                    _ if identity.residual.is_zero() => Verdict::Exact,
                    _ => Verdict::RoundingResidual,
                },
                known: None,
                terms,
            });
        }
        if rows.is_empty() {
            return Err(missing(format!(
                "the mirror has no published identity of {}",
                self.name
            )));
        }
        Ok(rows)
    }

    /// The one annual report whose liability closes at the known year end.
    fn annual(&self) -> Result<&'a str, ReadError> {
        let mut reports = self.mirror.parts().filings.iter().filter(|filing| {
            filing.issuer_cik == self.issuer
                && filing.form == "10-K"
                && self
                    .cell(&filing.accession, "closing")
                    .is_ok_and(|cell| cell.period_end.to_string() == YEAR_END)
        });
        let report = reports.next().ok_or_else(|| {
            missing(format!(
                "the mirror has no 10-K whose `closing` cell is a balance at {YEAR_END}"
            ))
        })?;
        if reports.next().is_some() {
            return Err(ReadError(
                251,
                format!("the mirror has two 10-K reports closing at {YEAR_END}"),
            ));
        }
        Ok(&report.accession)
    }

    fn sum(&self, accession: &str, of: &Known, sum: &Sum) -> Result<Row<'a>, ReadError> {
        let cell = self.cell(accession, sum.total)?;
        let terms = sum
            .terms
            .iter()
            .map(|(name, sign)| Ok((self.cell(accession, name)?, *sign)))
            .collect::<Result<Vec<_>, ReadError>>()?;
        for (cell, _) in terms.iter().chain([&(cell, 1)]) {
            let unit = self.series(cell)?.unit;
            if unit != sum.unit {
                return Err(ReadError(
                    251,
                    format!(
                        "`{}` is in {} and the known answer in {}",
                        cell.cell,
                        unit.as_str(),
                        sum.unit.as_str()
                    ),
                ));
            }
        }
        let known = Published::parse(sum.amount).map_err(refused)?;
        let observed = add_up(&terms)?;
        let (verdict, residual) = judge(cell.value, observed, known).ok_or_else(|| {
            unequal(format!(
                "{}: `{}` is printed as {}, its parts add up to {observed} and the known answer is {known}",
                of.id, sum.total, cell.value
            ))
        })?;
        Ok(Row {
            id: of.id.to_owned(),
            cell,
            observed,
            residual,
            rule: "exact",
            verdict,
            known: Some(known),
            terms,
        })
    }

    /// `KAT-DC-19`, and how many of its identities foot exactly.
    fn known_annual(&self) -> Result<(Vec<Row<'a>>, usize), ReadError> {
        let accession = self.annual()?;
        let mut rows = Vec::new();
        let mut exact = 0;
        for known in &EIGHT {
            let sums = known
                .sums
                .iter()
                .map(|sum| self.sum(accession, known, sum))
                .collect::<Result<Vec<_>, ReadError>>()?;
            exact += usize::from(sums.iter().all(|row| row.verdict == Verdict::Exact));
            rows.extend(sums);
        }
        let mut carried = self.identities()?;
        for (id, amount) in GAPS {
            let at = carried
                .iter()
                .position(|row| row.id == id && row.cell.accession == accession)
                .ok_or_else(|| missing(format!("the annual report has no gap `{id}`")))?;
            let mut row = carried.swap_remove(at);
            let known = Published::parse(amount).map_err(refused)?;
            if row.verdict != Verdict::Conflicted || row.residual != known {
                return Err(unequal(format!(
                    "`{id}` is an open gap of {known}, and the mirror carries {} as {}",
                    row.residual,
                    row.verdict.as_str()
                )));
            }
            row.known = Some(known);
            rows.push(row);
        }
        Ok((rows, exact))
    }

    /// `KAT-DC-33`: each base keeps its own history, and there is none without a base.
    fn known_bases(&self) -> Result<Vec<Row<'a>>, ReadError> {
        let history = |base| {
            self.mirror
                .history(self.issuer, MEASURE, SUPPORT, Unit::Count, base)
        };
        let mut rows = Vec::new();
        for (base, when, amount) in COMPARABLE {
            let cell = history(Some(base))
                .map_err(refused)?
                .into_iter()
                .find(|cell| period(cell) == when)
                .ok_or_else(|| missing(format!("base {base} has no `{MEASURE}` for {when}")))?;
            let known = Published::parse(amount).map_err(refused)?;
            if cell.value != known {
                return Err(ReadError(
                    261,
                    format!(
                        "`{MEASURE}` for {when} on base {base} was published as {known}, and the mirror has {}",
                        cell.value
                    ),
                ));
            }
            rows.push(Row {
                id: format!("{MEASURE}.{base}"),
                cell,
                observed: known,
                residual: add(cell.value, known, -1)?,
                rule: "exact",
                verdict: Verdict::Exact,
                known: Some(known),
                terms: Vec::new(),
            });
        }
        match history(None) {
            Err(refusal) if refusal.code_num == 261 => Ok(rows),
            _ => Err(ReadError(
                261,
                format!("`{MEASURE}` can be read without naming its base year"),
            )),
        }
    }

    fn claim_id(&self, cell: &Cell) -> String {
        let mirror = self.pin.to_hex();
        format!("figure:{}:{}:{}", cell.accession, cell.cell, &mirror[..12])
    }

    /// The figure a filing prints, as an extracted assertion about what the filing says.
    fn claim(&self, cell: &Cell) -> Result<EnvelopeClaim, ReadError> {
        let (filing, series) = (self.filing(cell)?, self.series(cell)?);
        let base = cell
            .comparable_base_year
            .map_or(String::new(), |year| format!(", comparable base {year}"));
        let mut provenance = EnvelopeClaimProvenance::observed(
            vec![
                format!("mirror:{}", self.pin),
                format!("document:{}", filing.document),
                format!("extraction:{}", cell.extraction_digest),
            ],
            None,
            vec![LicenceLane::CoreT0T1.as_str().to_owned()],
        );
        provenance.synthetic = self.synthetic || filing.capture == Capture::Fixture;
        let (lo, hi) = enclosure(cell.value)?;
        EnvelopeClaim::new_interval(
            self.claim_id(cell),
            series.unit.as_str(),
            format!(
                "{} {} on {}, {}{base}",
                self.name,
                series.measure,
                series.support,
                period(cell)
            ),
            as_of(filing)?,
            EvidenceClass::Assertion {
                source: AssertionSource::Extraction,
            },
            Color::Red,
            KnowledgeState::Known,
            FamilyKind::World,
            CalibrationFlag::Uncalibrated,
            None,
            None,
            Some(lo),
            Some(hi),
            "Enclosure",
            provenance,
        )
        .map_err(|error| {
            ReadError(
                error.code(),
                "cannot represent a published figure as a typed claim".into(),
            )
        })
    }

    fn row_json(&self, row: &Row<'_>) -> Result<JsonValue, ReadError> {
        let series = self.series(row.cell)?;
        let terms = row
            .terms
            .iter()
            .map(|(cell, sign)| {
                object([
                    ("cell", string(&cell.cell)),
                    ("sign", string(if *sign < 0 { "-" } else { "+" })),
                    ("value", string(cell.value)),
                ])
            })
            .collect();
        Ok(object([
            ("identity", string(&row.id)),
            ("filing", string(&row.cell.accession)),
            ("cell", string(&row.cell.cell)),
            ("claim_ref", string(self.claim_id(row.cell))),
            ("unit", string(series.unit.as_str())),
            ("support", string(&series.support)),
            ("period", string(period(row.cell))),
            (
                "comparable_base_year",
                row.cell
                    .comparable_base_year
                    .map_or(JsonValue::Null, string),
            ),
            ("expected", string(row.cell.value)),
            ("observed", string(row.observed)),
            ("residual", string(row.residual)),
            ("known_answer", row.known.map_or(JsonValue::Null, string)),
            ("rule", string(row.rule)),
            ("verdict", string(row.verdict.as_str())),
            ("terms", JsonValue::Array(terms)),
        ]))
    }
}

fn period(cell: &Cell) -> String {
    match cell.period_start {
        Some(start) => format!("{start}/{}", cell.period_end),
        None => cell.period_end.to_string(),
    }
}

fn as_of(filing: &Filing) -> Result<String, ReadError> {
    DcInstant::from_secs(filing.as_of.to_unix_days() * (DAY_MICROS / 1_000_000))
        .map(format_dc_instant_rfc3339)
        .map_err(|_| ReadError(251, "a filing is read outside the supported dates".into()))
}

fn add(left: Published, right: Published, sign: i8) -> Result<Published, ReadError> {
    left.plus(right, sign)
        .ok_or_else(|| ReadError(251, "the figures are too large to add exactly".into()))
}

fn add_up(terms: &[(&Cell, i8)]) -> Result<Published, ReadError> {
    let mut sum = Published::parse("0").map_err(refused)?;
    for (cell, sign) in terms {
        sum = add(sum, cell.value, *sign)?;
    }
    Ok(sum)
}

/// `None` when the total misses its parts by more than one unit of its last digit, or when neither
/// side is the known answer. A total and parts that agree with each other on another amount fail too.
fn judge(
    printed: Published,
    observed: Published,
    known: Published,
) -> Option<(Verdict, Published)> {
    let residual = printed.plus(observed, -1)?;
    let is_known = |value: Published| value.plus(known, -1).is_some_and(Published::is_zero);
    if residual.is_zero() {
        return is_known(printed).then_some((Verdict::Exact, residual));
    }
    let digit = 10u128.checked_pow(u32::from(residual.places() - printed.places()))?;
    (residual.coefficient().unsigned_abs() <= digit && (is_known(printed) || is_known(observed)))
        .then_some((Verdict::RoundingResidual, residual))
}

/// The nearest doubles around a decimal. They are one number when that number prints as the decimal.
fn enclosure(value: Published) -> Result<(f64, f64), ReadError> {
    let text = value.to_string();
    let near: f64 = text
        .parse()
        .map_err(|_| ReadError(251, format!("`{text}` is not a number")))?;
    let places = usize::from(value.places());
    Ok(if format!("{near:.places$}") == text {
        (near, near)
    } else {
        (near.next_down(), near.next_up())
    })
}

fn filing_json(filing: &Filing) -> JsonValue {
    object([
        ("accession", string(&filing.accession)),
        ("form", string(&filing.form)),
        ("filed", string(filing.filed)),
        ("as_of", string(filing.as_of)),
        (
            "freshness",
            string(if filing.stale { "Stale" } else { "Unknown" }),
        ),
        ("capture", string(filing.capture.as_str())),
        ("bundle", string(filing.bundle)),
        ("document_sha256", string(filing.document_sha256.to_hex())),
    ])
}

/// One page of rows with their claims and filings, cut by count and by size.
struct Page {
    rows: Vec<JsonValue>,
    claims: BTreeMap<String, EnvelopeClaim>,
    filings: BTreeMap<String, JsonValue>,
    text: String,
    more: bool,
}

fn page(book: &Book<'_>, rows: &[Row<'_>], offset: usize, limit: usize) -> Result<Page, ReadError> {
    let mut page = Page {
        rows: Vec::new(),
        claims: BTreeMap::new(),
        filings: BTreeMap::new(),
        text: String::new(),
        more: false,
    };
    let mut bytes = 0;
    for row in rows.iter().skip(offset) {
        let filing = book.filing(row.cell)?;
        let (json, claim, from) = (
            book.row_json(row)?,
            book.claim(row.cell)?,
            filing_json(filing),
        );
        let mut needs = json.to_canonical_json().len() + 1;
        if !page.claims.contains_key(&claim.id) {
            needs += claim.to_json_value().to_canonical_json().len() + 1;
        }
        if !page.filings.contains_key(&filing.accession) {
            needs += from.to_canonical_json().len() + 1;
        }
        if needs > PAGE_BYTES {
            return Err(ReadError(
                526,
                "one identity exceeds the bounded envelope page".into(),
            ));
        }
        if page.rows.len() == limit || bytes + needs > PAGE_BYTES {
            page.more = true;
            break;
        }
        bytes += needs;
        page.text.push_str(&format!(
            "{:<17}{} {}: {} printed as {}, {} {}, residual {}\n",
            row.verdict.as_str(),
            row.cell.accession,
            row.id,
            row.cell.cell,
            row.cell.value,
            if row.terms.is_empty() {
                "known answer"
            } else {
                "parts add up to"
            },
            row.observed,
            row.residual,
        ));
        page.rows.push(json);
        page.claims.insert(claim.id.clone(), claim);
        page.filings.insert(filing.accession.clone(), from);
    }
    Ok(page)
}

struct Asked {
    issuer: u32,
    name: &'static str,
    kat: Option<Kat>,
    limit: u32,
}

fn asked(rest: &[String], parsed: &ParsedArgs) -> Result<Asked, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage(
            "public reproduce takes no positional arguments",
        ));
    }
    for flag in ["--limit", "--cursor"] {
        let given = parsed
            .passed_flags
            .iter()
            .filter(|passed| passed.as_str() == flag);
        if given.count() > 1 {
            return Err(ReadError::usage(
                "--limit and --cursor may only be supplied once",
            ));
        }
    }
    let named = parsed.read_options.get("--issuer").map(String::as_str);
    let (issuer, name) = ISSUERS
        .into_iter()
        .find(|(_, name)| Some(*name) == named)
        .ok_or_else(|| {
            ReadError::usage("public reproduce requires --issuer SCI or --issuer CSV")
        })?;
    let kat = match parsed.read_options.get("--kat").map(String::as_str) {
        None => None,
        Some("19") => Some(Kat::Annual),
        Some("33") => Some(Kat::Bases),
        Some(_) => return Err(ReadError::usage("--kat requires 19 or 33")),
    };
    if kat.is_some() && issuer != SCI {
        return Err(ReadError::usage(
            "the known answers 19 and 33 are SCI's; read another issuer without --kat",
        ));
    }
    let limit = parsed
        .limit
        .as_deref()
        .unwrap_or("50")
        .parse()
        .ok()
        .filter(|limit| (1..=1000).contains(limit))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    Ok(Asked {
        issuer,
        name,
        kat,
        limit,
    })
}

/// The pinned mirror, from the admitted closure and fit for this world and time.
fn open(
    env: &CliEnv,
    world: WorldKind,
    at: DcInstant,
) -> Result<(IssuerMirror, Digest32), ReadError> {
    let set = |key| {
        env.get(key).ok_or_else(|| {
            ReadError(
                346,
                format!("set {key} to select a provisioned issuer mirror"),
            )
        })
    };
    let path = absolute(set(MIRROR)?)?;
    let pin = Digest32::from_hex(set(PIN)?)
        .map_err(|_| ReadError(346, format!("{PIN} must be a BLAKE3 digest")))?;
    let bytes = read_file(&path, MAX_MIRROR_BYTES).map_err(|ReadError(code, _)| {
        ReadError(
            code,
            "the issuer mirror is absent, too long or not a plain file".into(),
        )
    })?;
    let mirror = IssuerMirror::open(&bytes, pin).map_err(refused)?;
    if mirror.contract().producer != admitted_producer()? {
        return Err(ReadError(
            514,
            "the issuer mirror was not written by the admitted ingest closure".into(),
        ));
    }
    fits(&mirror, world, at)?;
    Ok((mirror, pin))
}

/// Made-up filings stay in Sim and Replay, and no filing is read before the day it was read for.
fn fits(mirror: &IssuerMirror, world: WorldKind, at: DcInstant) -> Result<(), ReadError> {
    if mirror.holds_fixtures() && !matches!(world, WorldKind::Sim | WorldKind::Replay) {
        return Err(ReadError(
            308,
            "filings made up for a test require a Sim or Replay world".into(),
        ));
    }
    let today = at.as_micros().div_euclid(DAY_MICROS);
    if mirror
        .parts()
        .filings
        .iter()
        .any(|filing| filing.as_of.to_unix_days() > today)
    {
        return Err(ReadError(
            108,
            "observation time precedes a filing in the issuer mirror".into(),
        ));
    }
    Ok(())
}

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    read(row, rest, parsed, regs, env).unwrap_or_else(|ReadError(code, detail)| {
        let refusal = regs
            .catalog
            .raise(
                RefusalCode::new(code).expect("registered public reproduction refusal"),
                RaiseContext::new(
                    detail,
                    Locator::resource("public", "reproduce"),
                    RefusalBasis::EpistemicRule {
                        rule: "ADR-DATA-04;GATE-PUB-01".into(),
                    },
                ),
            )
            .expect("public reproduction refusal is active at M0");
        let fix = if code == 346 {
            fdcare_cmd(&row.name, vec!["--help".into()])
        } else {
            fdcare_cmd("why", vec![code.to_string()])
        };
        build_refusal_cli_result(
            &regs.catalog,
            &row.name,
            Some(&parsed.world_id),
            as_of,
            &refusal,
            Some(fix),
            parsed.json_mode,
            None,
        )
    })
}

fn read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    let asked = asked(rest, parsed)?;
    let bound = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "public reproduction requires a bound world".into()))?;
    let kind = bound.world().kind();
    if kind == WorldKind::Real {
        return Err(ReadError(325, "Real public reads are closed".into()));
    }
    let tenant = env
        .get("FDCARE_TENANT")
        .map(TenantId::mint)
        .transpose()
        .map_err(|_| ReadError::usage("FDCARE_TENANT must be a valid tenant identifier"))?
        .map(|tenant| tenant.as_str().to_owned());
    let continuation = parsed
        .cursor
        .as_deref()
        .map(|raw| Cursor::parse(CURSOR_FAMILY, raw))
        .transpose()?;
    let (now, _) = precise_clock(env)?;
    let at = continuation.as_ref().map_or(now, |cursor| cursor.at);
    if at > now {
        return Err(ReadError::usage(
            "the continuation is from a later time than the clock",
        ));
    }
    let (mirror, pin) = open(env, kind, at)?;
    let book = Book {
        mirror: &mirror,
        pin,
        issuer: asked.issuer,
        name: asked.name,
        synthetic: kind == WorldKind::Sim,
    };
    let (rows, eight) = match asked.kat {
        None => (book.identities()?, None),
        Some(Kat::Annual) => {
            let (rows, exact) = book.known_annual()?;
            (rows, Some(exact))
        }
        Some(Kat::Bases) => (book.known_bases()?, None),
    };

    let mut query = b"fdcare:public-reproduce:v1\0".to_vec();
    for digest in [pin, *bound.descriptor().data_hash()] {
        query.extend_from_slice(digest.as_bytes());
    }
    for part in [
        parsed.world_id.as_str(),
        tenant.as_deref().unwrap_or_default(),
        asked.name,
        asked.kat.map_or("", Kat::name),
    ] {
        query.extend_from_slice(&(part.len() as u64).to_le_bytes());
        query.extend_from_slice(part.as_bytes());
    }
    let query = Digest32::blake3(&query);
    if continuation
        .as_ref()
        .is_some_and(|cursor| !cursor.matches(query))
    {
        return Err(ReadError::usage(
            "the continuation belongs to another mirror, issuer, world or tenant",
        ));
    }
    let offset = continuation.as_ref().map_or(0, |cursor| cursor.offset);
    if offset > rows.len() {
        return Err(ReadError::usage(
            "the continuation is past the last identity",
        ));
    }
    let page = page(&book, &rows, offset, asked.limit as usize)?;
    let end = offset + page.rows.len();
    let next = page
        .more
        .then(|| Cursor::encode(CURSOR_FAMILY, query, at, end));

    let count = |verdict| rows.iter().filter(|row| row.verdict == verdict).count();
    let (exact, rounded, conflicted) = (
        count(Verdict::Exact),
        count(Verdict::RoundingResidual),
        count(Verdict::Conflicted),
    );
    let mut used = BTreeSet::new();
    let mut stale = false;
    for row in &rows {
        let filing = book.filing(row.cell)?;
        used.insert(filing.accession.as_str());
        stale |= filing.stale;
    }
    let short = eight.is_some_and(|exact| exact < EIGHT.len());
    let degraded = conflicted > 0 || stale || short;
    let (status, exit) = if degraded {
        (EnvelopeStatus::Degraded, 4)
    } else {
        (EnvelopeStatus::Ok, 0)
    };

    let mut canonical = Vec::new();
    mirror.parts().rights.encode_canonical(&mut canonical);
    let mut rights = String::new();
    encode_source_rights_json(&mirror.parts().rights, &mut rights);
    let rights = parse_json_bounded(&rights, 16 * 1024).map_err(|error| {
        ReadError(
            error.code(),
            "cannot encode the joined source rights".into(),
        )
    })?;
    let observed_at = format_dc_instant_rfc3339(at);
    let reproduction = object([
        ("issuer", string(asked.name)),
        ("issuer_cik", string(asked.issuer)),
        (
            "known_answers",
            asked.kat.map_or(JsonValue::Null, |kat| string(kat.name())),
        ),
        (
            "known_identities",
            eight.map_or(JsonValue::Null, |exact| {
                object([("exact", string(exact)), ("of", string(EIGHT.len()))])
            }),
        ),
        (
            "without_a_base_year",
            if asked.kat == Some(Kat::Bases) {
                string("FDCARE-REF-261")
            } else {
                JsonValue::Null
            },
        ),
        (
            "verdicts",
            object([
                ("exact", string(exact)),
                ("rounding_residual", string(rounded)),
                ("conflicted", string(conflicted)),
            ]),
        ),
        ("matching_rows", string(rows.len())),
        ("returned_rows", string(page.rows.len())),
        ("rows", JsonValue::Array(page.rows)),
        (
            "rule",
            string(
                "a total equals its parts exactly, or misses them by at most one unit of its last digit and the residual is recorded; a larger gap refuses unless the issuer's own figures disagree, and then it stays open as conflicted",
            ),
        ),
        (
            "use",
            string(
                "what the filings print; no audit, no attestation by the issuer and no forecast",
            ),
        ),
    ]);
    let sources = object([
        ("format", string(FORMAT)),
        ("mirror_digest", string(pin)),
        ("producer", string(mirror.contract().producer)),
        ("recipe_digest", string(mirror.parts().recipe)),
        ("lineage_digest", string(mirror.contract().lineage)),
        ("lane", string(LicenceLane::CoreT0T1.as_str())),
        ("rights", rights),
        ("rights_digest", string(Digest32::blake3(&canonical))),
        ("filing_count", string(used.len())),
        (
            "filings",
            JsonValue::Array(page.filings.into_values().collect()),
        ),
        ("observed_at", string(&observed_at)),
    ]);
    let pagination = ListPage::new(asked.limit, parsed.cursor.clone(), next.clone(), page.more)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let mut builder = EnvelopeBuilder::new(&row.name, status, exit)
        .world(EnvelopeWorld {
            kind,
            instance: bound.world().instance().as_str().to_owned(),
            tenant,
        })
        .anchor(EnvelopeAnchor::empty(
            AnchorFreshness::Unknown,
            Some(&observed_at),
        ))
        .data_extension("reproduction", reproduction)
        .data_extension("sources", sources)
        .list_page(pagination);
    for claim in page.claims.into_values() {
        builder = builder.add_claim(claim);
    }
    let command = |kat: Option<&str>, cursor: Option<&str>| {
        let mut args = vec![
            "--world",
            parsed.world_id.as_str(),
            "--json",
            "--issuer",
            asked.name,
        ];
        args.extend(kat.into_iter().flat_map(|kat| ["--kat", kat]));
        let limit = asked.limit.to_string();
        args.extend(
            cursor
                .into_iter()
                .flat_map(|cursor| ["--limit", limit.as_str(), "--cursor", cursor]),
        );
        fdcare_cmd(&row.name, args.into_iter().map(str::to_owned).collect())
    };
    let kat = parsed.read_options.get("--kat").map(String::as_str);
    if let Some(next) = &next {
        builder = builder.add_next_action(NextAction {
            command: command(kat, Some(next)),
            why: "read the next identities of the same mirror".into(),
            requires: "the same mirror, pin, world and tenant".into(),
        });
    }
    if asked.issuer == SCI {
        let (other, why) = match asked.kat {
            None => ("19", "hold the FY2025 report against its known answers"),
            Some(Kat::Annual) => ("33", "show that comparable figures keep their base year"),
            Some(Kat::Bases) => ("19", "hold the FY2025 report against its known answers"),
        };
        builder = builder.add_next_action(NextAction {
            command: command(Some(other), None),
            why: why.into(),
            requires: "the same mirror, pin, world and tenant".into(),
        });
    }
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|error| ReadError(error.code(), error.to_string()))?;

    let title = asked
        .kat
        .map_or(String::new(), |kat| format!(" {}", kat.name()));
    let mut text = format!(
        "public reproduce: {}{title}, {} rows from {} filings; showing {offset}..{end}\n{}",
        asked.name,
        rows.len(),
        used.len(),
        page.text
    );
    if let Some(exact) = eight {
        text.push_str(&format!(
            "{exact} of {} known identities foot exactly.\n",
            EIGHT.len()
        ));
    }
    if asked.kat == Some(Kat::Bases) {
        text.push_str("Read without a base year, the measure refuses (FDCARE-REF-261).\n");
    }
    if conflicted > 0 {
        text.push_str(&format!(
            "{conflicted} gaps between the issuer's own figures stay open.\n"
        ));
    }
    if let Some(next) = &next {
        text.push_str(&format!("next cursor: {next}\n"));
    }
    if mirror.holds_fixtures() {
        text.push_str("The mirror holds filings made up for a test.\n");
    }
    let dispatch = format_trace(
        &row.name,
        exit,
        None,
        None,
        &parsed.world_id,
        regs.catalog.refusals_digest(),
    );
    Ok(CliResult {
        exit_code: exit,
        stdout: if parsed.json_mode {
            format!("{}\n", envelope.to_canonical_json())
        } else {
            text
        },
        stderr: String::new(),
        trace_event: format!(
            "{dispatch}\n{{\"event\":\"public_reproduce_read\",\"mirror\":\"{pin}\",\"issuer_cik\":{},\"rows\":{},\"exact\":{exact},\"rounding_residual\":{rounded},\"conflicted\":{conflicted}}}",
            asked.issuer,
            rows.len()
        ),
    })
}

#[cfg(test)]
mod tests;
