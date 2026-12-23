//! `FMT-ISSUER-MIRROR-1`: published figures of a public operator, each tied to the filing cell it was
//! read from (plan §32.3 and §32.4, ADR-DATA-04, BD-040).
//!
//! A file is one JSON header line, one CSV column line and one CSV row per cell. The header holds the
//! source rights, the filings, the series and the published identities. [`IssuerMirror::open`] adds
//! every identity up again from the rows, so a residual in the file is one the figures really leave.
//!
//! A comparable-location series is stated on one base year, and an issuer restates it every year. SCI
//! gives 2024 comparable services as 347,894 on one base and 350,607 on the next. The series names its
//! base and every row repeats it, so rows from both sides of a reset refuse with 261 instead of
//! reading as growth.
//!
//! The figures are exact decimals in the unit the filing prints. Nothing here fetches, converts,
//! rounds or fills in a number, and a mirror is evidence of what was read, not of who published it.
//! Each filing says whether it was downloaded, handed in by an operator or made up for a test, so that
//! a reader can keep a test's figures out of a world that is not one.

use std::collections::{BTreeMap, BTreeSet};

use super::source_manifest::wire::{
    JsonValue, decode_source_rights_json, encode_source_rights_json, parse_civil_date_iso,
    parse_json, push_json_str,
};
use super::source_manifest::{CaptureStatus, SnapshotRefusal};
use super::{
    CrossingContract, DeterminismClass, ExportForm, InputRole, LicenceLane, LineageNode, OdblClass,
    Purpose, RetentionRule, SourceRights, TermsStatus, UncertaintyForm, VerificationStatus,
};
use crate::ids::{Digest32, Sha256};
use crate::time::CivilDate;

pub const FORMAT: &str = "FMT-ISSUER-MIRROR-1";
pub const CELL_HEADER: &str = "accession,cell,series,period_start,period_end,comparable_base_year,value,start,end,cell_blake3,context_blake3,extraction_blake3";
pub const SCHEMA_SIGNATURE: &str = "FMT-ISSUER-MIRROR-1|v1|text-csv-strict\
|header=format,version,lane,producer,contract,recipe_blake3,row_count,rows_blake3,rights,filings,series,identities\
|filing=accession,issuer_cik,form,filed,as_of,freshness,capture,bundle_blake3,manifest_blake3,document_blake3,document_sha256\
|series=id,issuer_cik,measure,support,unit,comparable_base_year\
|identity=accession,id,rounding,total,residual,terms(cell,sign)\
|row=accession,cell,series,period_start,period_end,comparable_base_year,value,start,end,cell_blake3,context_blake3,extraction_blake3\
|order=ascending|base=one_per_series|residual=recomputed";

/// The two issuers this lane covers. Hillenbrand sold its casket business in 2023 and is not one.
pub const ISSUERS: [(u32, &str); 2] = [(89_089, "SCI"), (1_016_281, "CSV")];

/// The header goes through the shared JSON parser, which stops at one MiB.
pub const MAX_HEADER_BYTES: usize = 1024 * 1024;
pub const MAX_ROW_BYTES: usize = 1024;
pub const MAX_FILINGS: usize = 64;
pub const MAX_CELLS: usize = 8192;
pub const MAX_IDENTITIES: usize = 1024;
pub const MAX_DECIMAL_PLACES: u8 = 18;

fn invalid(detail: impl Into<String>) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, detail)
}

fn digest_mismatch(detail: &str) -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-235",
        code_num: 235,
        name: "DigestMismatch",
        exit_code: 8,
        fix: "never repaired in place; verify the original bytes and independent pins",
        source_id: None,
        detail: detail.to_owned(),
    }
}

fn plugged(detail: String) -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-144",
        code_num: 144,
        name: "PlugRow",
        exit_code: 3,
        fix: "Record the residual as `conflicted`",
        source_id: None,
        detail,
    }
}

fn spliced(detail: String) -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-261",
        code_num: 261,
        name: "ComparableBaseSpliceBlocked",
        exit_code: 3,
        fix: "Use one base year; never splice",
        source_id: None,
        detail,
    }
}

/// An exact decimal with the places its filing prints: `1838.0` is not `1838`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Published {
    coefficient: i128,
    places: u8,
}

impl Published {
    pub const fn coefficient(self) -> i128 {
        self.coefficient
    }

    pub const fn places(self) -> u8 {
        self.places
    }

    pub const fn is_zero(self) -> bool {
        self.coefficient == 0
    }

    /// Read the one spelling [`std::fmt::Display`] writes. Grouping commas, `$` and parentheses belong
    /// to the filing and are gone by now.
    pub fn parse(text: &str) -> Result<Self, SnapshotRefusal> {
        let refuse = || invalid(format!("`{text}` is not an exact decimal"));
        let (whole, fraction) = match text.split_once('.') {
            Some((_, "")) => return Err(refuse()),
            Some(parts) => parts,
            None => (text, ""),
        };
        let digits = whole.strip_prefix('-').unwrap_or(whole);
        let places = u8::try_from(fraction.len()).map_err(|_| refuse())?;
        if digits.is_empty()
            || places > MAX_DECIMAL_PLACES
            || !digits
                .bytes()
                .chain(fraction.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return Err(refuse());
        }
        let value = Self {
            coefficient: format!("{whole}{fraction}").parse().map_err(|_| refuse())?,
            places,
        };
        if value.to_string() == text {
            Ok(value)
        } else {
            Err(refuse())
        }
    }

    /// `self` plus or minus `other`, exactly. `None` when the digits do not fit.
    pub fn plus(self, other: Self, sign: i8) -> Option<Self> {
        let places = self.places.max(other.places);
        let other = other.at(places)?.checked_mul(i128::from(sign))?;
        Some(Self {
            coefficient: self.at(places)?.checked_add(other)?,
            places,
        })
    }

    fn at(self, places: u8) -> Option<i128> {
        let shift = places.checked_sub(self.places)?;
        self.coefficient
            .checked_mul(10i128.checked_pow(u32::from(shift))?)
    }
}

impl std::fmt::Display for Published {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sign = if self.coefficient < 0 { "-" } else { "" };
        let places = usize::from(self.places);
        let digits = format!(
            "{:0>width$}",
            self.coefficient.unsigned_abs(),
            width = places + 1
        );
        let (whole, fraction) = digits.split_at(digits.len() - places);
        let point = if fraction.is_empty() { "" } else { "." };
        write!(f, "{sign}{whole}{point}{fraction}")
    }
}

/// The unit a filing prints. No conversion between them exists here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unit {
    Usd,
    UsdThousands,
    UsdMillions,
    UsdBillions,
    /// A number of things, such as services performed. Never a currency.
    Count,
    /// Hundredths, such as a cremation rate: `64.4` for 64.4%.
    Percent,
}

impl Unit {
    pub const ALL: [Self; 6] = [
        Self::Usd,
        Self::UsdThousands,
        Self::UsdMillions,
        Self::UsdBillions,
        Self::Count,
        Self::Percent,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::UsdThousands => "USD_thousands",
            Self::UsdMillions => "USD_millions",
            Self::UsdBillions => "USD_billions",
            Self::Count => "count",
            Self::Percent => "percent",
        }
    }

    pub fn parse(text: &str) -> Result<Self, SnapshotRefusal> {
        Self::ALL
            .into_iter()
            .find(|unit| unit.as_str() == text)
            .ok_or_else(|| invalid(format!("unknown unit `{text}`")))
    }
}

/// How an identity may miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    /// It foots exactly.
    Exact,
    /// Its total is printed rounded, so it may miss by one unit of the total's last digit.
    LastDigit,
    /// The issuer's own figures disagree. The gap is carried as it is and never closed.
    Conflicted,
}

impl Rounding {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::LastDigit => "last_digit",
            Self::Conflicted => "conflicted",
        }
    }

    pub fn parse(text: &str) -> Result<Self, SnapshotRefusal> {
        [Self::Exact, Self::LastDigit, Self::Conflicted]
            .into_iter()
            .find(|rounding| rounding.as_str() == text)
            .ok_or_else(|| invalid(format!("unknown rounding rule `{text}`")))
    }
}

/// How the bytes of a filing were obtained, in the words of its source manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    /// Downloaded from the publisher.
    Captured,
    /// Handed in by an operator, whose word is all there is on where they came from.
    OperatorProvided,
    /// Made up for a test.
    Fixture,
}

impl Capture {
    const ALL: [Self; 3] = [Self::Captured, Self::OperatorProvided, Self::Fixture];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Captured => "Captured",
            Self::OperatorProvided => "OperatorProvided",
            Self::Fixture => "Fixture",
        }
    }

    pub fn parse(text: &str) -> Result<Self, SnapshotRefusal> {
        Self::ALL
            .into_iter()
            .find(|capture| capture.as_str() == text)
            .ok_or_else(|| invalid(format!("unknown capture `{text}`")))
    }

    /// `None` for a source that was not captured, which has no figures either.
    pub const fn of(status: &CaptureStatus) -> Option<Self> {
        match status {
            CaptureStatus::Captured { .. } => Some(Self::Captured),
            CaptureStatus::OperatorProvided { .. } => Some(Self::OperatorProvided),
            CaptureStatus::Fixture { .. } => Some(Self::Fixture),
            CaptureStatus::Missing { .. } => None,
        }
    }
}

/// One filing whose cells are in the mirror, with the retained bundle that reproduces them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filing {
    pub accession: String,
    pub issuer_cik: u32,
    pub form: String,
    pub filed: CivilDate,
    /// The date the retained reproduction was made for.
    pub as_of: CivilDate,
    pub stale: bool,
    pub capture: Capture,
    pub bundle: Digest32,
    pub manifest: Digest32,
    pub document: Digest32,
    pub document_sha256: Sha256,
}

/// One measure on one support, in one unit and on one comparable base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    pub id: String,
    pub issuer_cik: u32,
    pub measure: String,
    pub support: String,
    pub unit: Unit,
    /// `None` when the issuer reports the measure for all its locations.
    pub comparable_base_year: Option<i16>,
}

/// One published figure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub accession: String,
    pub cell: String,
    pub series: String,
    /// `None` for a balance at `period_end`.
    pub period_start: Option<CivilDate>,
    pub period_end: CivilDate,
    pub comparable_base_year: Option<i16>,
    pub value: Published,
    /// Byte range of the table cell in the filing.
    pub start: u64,
    pub end: u64,
    pub cell_digest: Digest32,
    pub context_digest: Digest32,
    pub extraction_digest: Digest32,
}

/// `total` less the signed sum of `terms`, all cells of one filing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub accession: String,
    pub id: String,
    pub rounding: Rounding,
    pub total: String,
    pub residual: Published,
    /// Cell and sign, by cell name.
    pub terms: Vec<(String, i8)>,
}

/// The parts of a mirror, before they are checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts {
    /// Digest of the reviewed list that put the cells into series.
    pub recipe: Digest32,
    /// Joined rights of the filings. The lineage is set by [`IssuerMirror::build`].
    pub rights: SourceRights,
    pub filings: Vec<Filing>,
    pub series: Vec<Series>,
    pub cells: Vec<Cell>,
    pub identities: Vec<Identity>,
}

/// A checked mirror. Its parts cannot be changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuerMirror {
    parts: Parts,
    contract: CrossingContract,
}

impl IssuerMirror {
    /// Check the parts and put them in order.
    pub fn build(mut parts: Parts, producer: Digest32) -> Result<Self, SnapshotRefusal> {
        parts.filings.sort_by(|a, b| a.accession.cmp(&b.accession));
        parts.series.sort_by(|a, b| a.id.cmp(&b.id));
        parts
            .cells
            .sort_by(|a, b| (&a.accession, &a.cell).cmp(&(&b.accession, &b.cell)));
        parts
            .identities
            .sort_by(|a, b| (&a.accession, &a.id).cmp(&(&b.accession, &b.id)));
        for identity in &mut parts.identities {
            identity.terms.sort();
        }
        parts.rights.lineage = lineage(parts.recipe, &parts.filings).digest();
        check(&parts)?;
        let mut rights = Vec::new();
        parts.rights.encode_canonical(&mut rights);
        let manifests: BTreeSet<Digest32> = parts.filings.iter().map(|f| f.manifest).collect();
        let contract = CrossingContract {
            schema: Digest32::blake3(FORMAT.as_bytes()),
            rights: Digest32::blake3(&rights),
            lineage: parts.rights.lineage,
            manifests: manifests.into_iter().collect(),
            determinism: DeterminismClass::Exact,
            producer,
            uncertainty: UncertaintyForm::Exact,
            status: VerificationStatus::SourceInspected,
        };
        let mirror = Self { parts, contract };
        // A mirror that could not be read back is refused here, not by its reader.
        if mirror.header(&mirror.rows()).len() > MAX_HEADER_BYTES {
            return Err(invalid("the mirror's header is too long"));
        }
        Ok(mirror)
    }

    /// Read a mirror, whole or not at all. `expected` is the digest the caller already holds.
    pub fn open(bytes: &[u8], expected: Digest32) -> Result<Self, SnapshotRefusal> {
        if Digest32::blake3(bytes) != expected {
            return Err(digest_mismatch(
                "the mirror is not the file that was pinned",
            ));
        }
        let text = std::str::from_utf8(bytes).map_err(|_| invalid("a mirror is UTF-8"))?;
        let (line, rows) = text
            .split_once('\n')
            .filter(|(line, _)| line.len() <= MAX_HEADER_BYTES)
            .ok_or_else(|| invalid("a mirror starts with one header line"))?;
        let header = parse_json(line).map_err(|_| invalid("the header is not JSON"))?;
        let header = Fields::new(&header, "header")?;
        if header.text("format")? != FORMAT || header.int("version")? != 1 {
            return Err(invalid("the file is not FMT-ISSUER-MIRROR-1 version 1"));
        }
        if header.text("lane")? != LicenceLane::CoreT0T1.as_str() {
            return Err(SnapshotRefusal::rights_label_weakened(
                None,
                "an issuer mirror holds public core filings only",
            ));
        }
        if header.digest("rows_blake3")? != Digest32::blake3(rows.as_bytes()) {
            return Err(digest_mismatch(
                "the rows are not the ones the header was written for",
            ));
        }
        let rights = header
            .get("rights")
            .ok_or_else(|| invalid("header.rights is absent"))?;
        let parts = Parts {
            recipe: header.digest("recipe_blake3")?,
            rights: decode_source_rights_json(rights, None)?,
            filings: header.list("filings", MAX_FILINGS, read_filing)?,
            series: header.list("series", MAX_CELLS, read_series)?,
            cells: read_rows(rows)?,
            identities: header.list("identities", MAX_IDENTITIES, read_identity)?,
        };
        let mirror = Self::build(parts, header.digest("producer")?)?;
        // One spelling: order, spacing, repeated keys, lineage and contract are all settled here.
        if mirror.encode() != bytes {
            return Err(invalid(
                "the file is not written the way this format writes it",
            ));
        }
        Ok(mirror)
    }

    pub fn encode(&self) -> Vec<u8> {
        let rows = self.rows();
        let mut text = self.header(&rows);
        text.push('\n');
        text.push_str(&rows);
        text.into_bytes()
    }

    pub fn digest(&self) -> Digest32 {
        Digest32::blake3(&self.encode())
    }

    pub fn parts(&self) -> &Parts {
        &self.parts
    }

    pub const fn contract(&self) -> &CrossingContract {
        &self.contract
    }

    /// Whether a filing was made up for a test. Only Sim and Replay may take figures from such a mirror.
    pub fn holds_fixtures(&self) -> bool {
        self.parts
            .filings
            .iter()
            .any(|filing| filing.capture == Capture::Fixture)
    }

    /// Whether a filing was stale when it was read, or the issuer's own figures disagree.
    pub fn degraded(&self) -> bool {
        self.parts.filings.iter().any(|filing| filing.stale)
            || self
                .parts
                .identities
                .iter()
                .any(|identity| identity.rounding == Rounding::Conflicted)
    }

    /// Every figure of one measure in one unit on one base, oldest period first and first published first.
    ///
    /// A comparable measure has a history on each of its bases. Asking for it without naming one
    /// refuses with 261, because no single history exists.
    pub fn history(
        &self,
        issuer_cik: u32,
        measure: &str,
        support: &str,
        unit: Unit,
        comparable_base_year: Option<i16>,
    ) -> Result<Vec<&Cell>, SnapshotRefusal> {
        let on_any_base: Vec<&Series> = self
            .parts
            .series
            .iter()
            .filter(|s| {
                (s.issuer_cik, s.measure.as_str(), s.support.as_str(), s.unit)
                    == (issuer_cik, measure, support, unit)
            })
            .collect();
        let Some(series) = on_any_base
            .iter()
            .find(|s| s.comparable_base_year == comparable_base_year)
        else {
            let bases: Vec<String> = on_any_base
                .iter()
                .filter_map(|s| s.comparable_base_year)
                .map(|year| year.to_string())
                .collect();
            return Err(if comparable_base_year.is_none() && !bases.is_empty() {
                spliced(format!(
                    "`{measure}` is stated on base {}",
                    bases.join(" and ")
                ))
            } else {
                SnapshotRefusal::source_missing(
                    None,
                    format!(
                        "the mirror has no `{measure}` on `{support}` in {} for that base",
                        unit.as_str()
                    ),
                )
            });
        };
        let filed: BTreeMap<&str, CivilDate> = self
            .parts
            .filings
            .iter()
            .map(|f| (f.accession.as_str(), f.filed))
            .collect();
        let mut cells: Vec<&Cell> = self
            .parts
            .cells
            .iter()
            .filter(|cell| cell.series == series.id)
            .collect();
        cells.sort_by_key(|cell| {
            (
                cell.period_end,
                cell.period_start,
                filed.get(cell.accession.as_str()).copied(),
                cell.accession.as_str(),
            )
        });
        Ok(cells)
    }

    fn rows(&self) -> String {
        let mut text = format!("{CELL_HEADER}\n");
        for cell in &self.parts.cells {
            let start = cell.period_start.map(|date| date.to_string());
            let base = cell.comparable_base_year.map(|year| year.to_string());
            text.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{}\n",
                cell.accession,
                cell.cell,
                cell.series,
                start.unwrap_or_default(),
                cell.period_end,
                base.unwrap_or_default(),
                cell.value,
                cell.start,
                cell.end,
                cell.cell_digest.to_hex(),
                cell.context_digest.to_hex(),
                cell.extraction_digest.to_hex(),
            ));
        }
        text
    }

    fn header(&self, rows: &str) -> String {
        let mut contract = Vec::new();
        self.contract.encode_canonical(&mut contract);
        let contract: String = contract.iter().map(|byte| format!("{byte:02x}")).collect();
        let mut out = format!(
            "{{\"format\":\"{FORMAT}\",\"version\":1,\"lane\":\"{}\",\"producer\":\"{}\",\
             \"contract\":\"{contract}\",\"recipe_blake3\":\"{}\",\"row_count\":{},\
             \"rows_blake3\":\"{}\",\"rights\":",
            LicenceLane::CoreT0T1.as_str(),
            self.contract.producer.to_hex(),
            self.parts.recipe.to_hex(),
            self.parts.cells.len(),
            Digest32::blake3(rows.as_bytes()).to_hex(),
        );
        encode_source_rights_json(&self.parts.rights, &mut out);
        push_list(&mut out, "filings", &self.parts.filings, |out, filing| {
            out.push_str("{\"accession\":");
            push_json_str(out, &filing.accession);
            out.push_str(&format!(",\"issuer_cik\":{}", filing.issuer_cik));
            push_text(out, "form", &filing.form);
            push_text(out, "filed", &filing.filed.to_string());
            push_text(out, "as_of", &filing.as_of.to_string());
            push_text(
                out,
                "freshness",
                if filing.stale { "Stale" } else { "Unknown" },
            );
            push_text(out, "capture", filing.capture.as_str());
            push_text(out, "bundle_blake3", &filing.bundle.to_hex());
            push_text(out, "manifest_blake3", &filing.manifest.to_hex());
            push_text(out, "document_blake3", &filing.document.to_hex());
            push_text(out, "document_sha256", &filing.document_sha256.to_hex());
            out.push('}');
        });
        push_list(&mut out, "series", &self.parts.series, |out, series| {
            out.push_str("{\"id\":");
            push_json_str(out, &series.id);
            out.push_str(&format!(",\"issuer_cik\":{}", series.issuer_cik));
            push_text(out, "measure", &series.measure);
            push_text(out, "support", &series.support);
            push_text(out, "unit", series.unit.as_str());
            match series.comparable_base_year {
                Some(year) => out.push_str(&format!(",\"comparable_base_year\":{year}}}")),
                None => out.push_str(",\"comparable_base_year\":null}"),
            }
        });
        push_list(
            &mut out,
            "identities",
            &self.parts.identities,
            |out, identity| {
                out.push_str("{\"accession\":");
                push_json_str(out, &identity.accession);
                push_text(out, "id", &identity.id);
                push_text(out, "rounding", identity.rounding.as_str());
                push_text(out, "total", &identity.total);
                push_text(out, "residual", &identity.residual.to_string());
                push_list(out, "terms", &identity.terms, |out, (cell, sign)| {
                    out.push_str("{\"cell\":");
                    push_json_str(out, cell);
                    out.push_str(&format!(",\"sign\":{sign}}}"));
                });
                out.push('}');
            },
        );
        out.push('}');
        out
    }
}

/// The lineage of a mirror: the reviewed recipe selects, the retained bundles supply the values.
fn lineage(recipe: Digest32, filings: &[Filing]) -> LineageNode {
    let mut inputs = vec![(recipe, InputRole::Selection)];
    inputs.extend(filings.iter().map(|f| (f.bundle, InputRole::ValueSource)));
    inputs.sort();
    inputs.dedup();
    LineageNode {
        inputs,
        transform: Digest32::blake3(FORMAT.as_bytes()),
        odbl: OdblClass::NotDerived,
    }
}

fn is_token(text: &str) -> bool {
    text.len() <= 128
        && text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn is_accession(text: &str) -> bool {
    text.len() == 20
        && text.bytes().enumerate().all(|(at, b)| {
            if matches!(at, 10 | 13) {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

/// Refuses parts that do not hold together. The parts are already in order.
fn check(parts: &Parts) -> Result<(), SnapshotRefusal> {
    let zero = Digest32::from_bytes([0; 32]);
    let rights = &parts.rights;
    if !rights.obligations.is_empty()
        || rights.purposes != BTreeSet::from([Purpose::Any])
        || !rights.export.contains(&ExportForm::Raw)
        || !rights
            .retention
            .iter()
            .all(|rule| *rule == RetentionRule::Indefinite)
        || rights.disposition.is_excluded()
        || !matches!(rights.terms, TermsStatus::Confirmed(terms) if terms != zero)
    {
        return Err(SnapshotRefusal::rights_label_weakened(
            None,
            "an issuer mirror needs public filings with confirmed terms",
        ));
    }
    if parts.filings.is_empty()
        || parts.filings.len() > MAX_FILINGS
        || parts.cells.is_empty()
        || parts.cells.len() > MAX_CELLS
        || parts.identities.len() > MAX_IDENTITIES
    {
        return Err(invalid(
            "a mirror holds some filings and some cells, within its bounds",
        ));
    }
    let mut filings = BTreeMap::new();
    let mut bundles = BTreeSet::new();
    for filing in &parts.filings {
        if !is_accession(&filing.accession)
            || !ISSUERS.iter().any(|(cik, _)| *cik == filing.issuer_cik)
            || !matches!(
                filing.form.as_str(),
                "8-K" | "8-K/A" | "10-K" | "10-K/A" | "10-Q" | "10-Q/A"
            )
            || filing.filed > filing.as_of
            || [filing.bundle, filing.manifest, filing.document].contains(&zero)
        {
            return Err(invalid(format!(
                "filing {} is not one of an issuer's",
                filing.accession
            )));
        }
        if filings.insert(filing.accession.as_str(), filing).is_some()
            || !bundles.insert(filing.bundle)
        {
            return Err(invalid(format!(
                "filing {} is listed twice",
                filing.accession
            )));
        }
    }
    let series = check_series(&parts.series)?;
    let cells = check_cells(&parts.cells, &filings, &series)?;
    for accession in filings.keys() {
        if !parts.cells.iter().any(|cell| cell.accession == **accession) {
            return Err(invalid(format!("filing {accession} has no cell")));
        }
    }
    let mut named = BTreeSet::new();
    for identity in &parts.identities {
        if !is_token(&identity.id) || !named.insert((&identity.accession, &identity.id)) {
            return Err(invalid(format!(
                "identity `{}` is misnamed or repeated",
                identity.id
            )));
        }
        let left = foot(identity, &cells, &series)?;
        if left != identity.residual {
            return Err(plugged(format!(
                "`{}` leaves {left}, and the file says {}",
                identity.id, identity.residual
            )));
        }
    }
    Ok(())
}

fn check_series(all: &[Series]) -> Result<BTreeMap<&str, &Series>, SnapshotRefusal> {
    let mut by_id = BTreeMap::new();
    let mut defined = BTreeSet::new();
    let mut comparable: BTreeMap<(u32, &str), bool> = BTreeMap::new();
    for series in all {
        if ![&series.id, &series.measure, &series.support]
            .into_iter()
            .all(|text| is_token(text))
        {
            return Err(invalid(format!("series `{}` is misnamed", series.id)));
        }
        let base = series.comparable_base_year;
        if base.is_some_and(|year| !(1900..=9999).contains(&year)) {
            return Err(invalid(format!(
                "series `{}` has no such base year",
                series.id
            )));
        }
        // A comparable measure that drops its base year could then hold rows of every base.
        if *comparable
            .entry((series.issuer_cik, series.measure.as_str()))
            .or_insert(base.is_some())
            != base.is_some()
        {
            return Err(spliced(format!(
                "`{}` is given with and without a base year",
                series.measure
            )));
        }
        let definition = (
            series.issuer_cik,
            &series.measure,
            &series.support,
            series.unit,
            base,
        );
        if by_id.insert(series.id.as_str(), series).is_some() || !defined.insert(definition) {
            return Err(invalid(format!("series `{}` is defined twice", series.id)));
        }
    }
    Ok(by_id)
}

type Cells<'a> = BTreeMap<(&'a str, &'a str), &'a Cell>;

fn check_cells<'a>(
    all: &'a [Cell],
    filings: &BTreeMap<&str, &Filing>,
    series: &BTreeMap<&str, &Series>,
) -> Result<Cells<'a>, SnapshotRefusal> {
    let mut by_name = BTreeMap::new();
    let mut places = BTreeSet::new();
    let mut periods = BTreeSet::new();
    let mut used = BTreeSet::new();
    for cell in all {
        let name = &cell.cell;
        let (Some(filing), Some(of)) = (
            filings.get(cell.accession.as_str()),
            series.get(cell.series.as_str()),
        ) else {
            return Err(invalid(format!(
                "cell `{name}` names an unlisted filing or series"
            )));
        };
        if cell.comparable_base_year != of.comparable_base_year {
            return Err(spliced(format!(
                "cell `{name}` is not on the base of `{}`",
                of.id
            )));
        }
        if !is_token(name)
            || filing.issuer_cik != of.issuer_cik
            || cell.start >= cell.end
            || cell.period_end > filing.filed
            || cell
                .period_start
                .is_some_and(|start| start > cell.period_end)
            || of.unit == Unit::Count && (cell.value.places != 0 || cell.value.coefficient < 0)
            || cell
                .comparable_base_year
                .is_some_and(|year| year > filing.filed.year())
        {
            return Err(invalid(format!("cell `{name}` does not fit its filing")));
        }
        let accession = cell.accession.as_str();
        if by_name.insert((accession, name.as_str()), cell).is_some()
            || !places.insert((accession, cell.start))
            || !periods.insert((accession, &cell.series, cell.period_start, cell.period_end))
        {
            return Err(invalid(format!("cell `{name}` repeats another")));
        }
        used.insert(cell.series.as_str());
    }
    match series.keys().find(|id| !used.contains(**id)) {
        Some(id) => Err(invalid(format!("series `{id}` has no cell"))),
        None => Ok(by_name),
    }
}

/// Add an identity up from its cells and give what it leaves.
fn foot(
    identity: &Identity,
    cells: &Cells<'_>,
    series: &BTreeMap<&str, &Series>,
) -> Result<Published, SnapshotRefusal> {
    let id = &identity.id;
    let cell = |name: &str| {
        cells
            .get(&(identity.accession.as_str(), name))
            .copied()
            .ok_or_else(|| invalid(format!("`{id}` names no cell `{name}` of its filing")))
    };
    let total = cell(&identity.total)?;
    let basis = |cell: &Cell| {
        series
            .get(cell.series.as_str())
            .map(|s| (s.unit, s.support.as_str()))
    };
    let mut names = BTreeSet::from([identity.total.as_str()]);
    let mut terms = Vec::with_capacity(identity.terms.len());
    for (name, sign) in &identity.terms {
        let term = cell(name)?;
        if term.comparable_base_year != total.comparable_base_year {
            return Err(spliced(format!("`{id}` adds figures of different bases")));
        }
        if !names.insert(name)
            || !matches!(sign, 1 | -1)
            || basis(term) != basis(total)
            || (term.period_start, term.period_end) != (total.period_start, total.period_end)
        {
            return Err(invalid(format!("`{id}` cannot add `{name}`")));
        }
        terms.push((term.value, *sign));
    }
    if terms.is_empty() {
        return Err(invalid(format!("`{id}` adds nothing")));
    }
    let left = terms
        .into_iter()
        .try_fold(total.value, |left, (value, sign)| left.plus(value, -sign))
        .ok_or_else(|| invalid(format!("`{id}` is too large to add exactly")))?;
    let allowed = match identity.rounding {
        Rounding::Exact => 0,
        Rounding::LastDigit => 10u128.pow(u32::from(left.places - total.value.places)),
        Rounding::Conflicted => u128::MAX,
    };
    if left.coefficient.unsigned_abs() > allowed {
        return Err(plugged(format!("`{id}` does not foot")));
    }
    Ok(left)
}

/// A JSON object of the header. Unknown and repeated keys are caught when the file is written again.
struct Fields<'a> {
    of: &'static str,
    object: &'a BTreeMap<String, JsonValue>,
}

impl<'a> Fields<'a> {
    fn new(value: &'a JsonValue, of: &'static str) -> Result<Self, SnapshotRefusal> {
        let object = value
            .as_object()
            .ok_or_else(|| invalid(format!("{of} is not an object")))?;
        Ok(Self { of, object })
    }

    fn get(&self, key: &str) -> Option<&'a JsonValue> {
        self.object.get(key)
    }

    fn bad(&self, key: &str) -> SnapshotRefusal {
        invalid(format!("{}.{key} is absent or malformed", self.of))
    }

    fn text(&self, key: &str) -> Result<&'a str, SnapshotRefusal> {
        self.get(key)
            .and_then(JsonValue::as_str)
            .ok_or_else(|| self.bad(key))
    }

    fn int(&self, key: &str) -> Result<i64, SnapshotRefusal> {
        self.get(key)
            .and_then(JsonValue::as_i64)
            .ok_or_else(|| self.bad(key))
    }

    fn digest(&self, key: &str) -> Result<Digest32, SnapshotRefusal> {
        Digest32::from_hex(self.text(key)?).map_err(|_| self.bad(key))
    }

    fn date(&self, key: &str) -> Result<CivilDate, SnapshotRefusal> {
        parse_civil_date_iso(self.text(key)?, None)
    }

    fn cik(&self) -> Result<u32, SnapshotRefusal> {
        u32::try_from(self.int("issuer_cik")?).map_err(|_| self.bad("issuer_cik"))
    }

    fn list<T>(
        &self,
        key: &str,
        most: usize,
        read: fn(&JsonValue) -> Result<T, SnapshotRefusal>,
    ) -> Result<Vec<T>, SnapshotRefusal> {
        self.get(key)
            .and_then(JsonValue::as_array)
            .filter(|items| items.len() <= most)
            .ok_or_else(|| self.bad(key))?
            .iter()
            .map(read)
            .collect()
    }
}

fn read_filing(value: &JsonValue) -> Result<Filing, SnapshotRefusal> {
    let row = Fields::new(value, "filing")?;
    Ok(Filing {
        accession: row.text("accession")?.to_owned(),
        issuer_cik: row.cik()?,
        form: row.text("form")?.to_owned(),
        filed: row.date("filed")?,
        as_of: row.date("as_of")?,
        stale: match row.text("freshness")? {
            "Stale" => true,
            "Unknown" => false,
            _ => return Err(row.bad("freshness")),
        },
        capture: Capture::parse(row.text("capture")?)?,
        bundle: row.digest("bundle_blake3")?,
        manifest: row.digest("manifest_blake3")?,
        document: row.digest("document_blake3")?,
        document_sha256: Sha256::from_hex(row.text("document_sha256")?)
            .map_err(|_| row.bad("document_sha256"))?,
    })
}

fn read_series(value: &JsonValue) -> Result<Series, SnapshotRefusal> {
    let row = Fields::new(value, "series")?;
    Ok(Series {
        id: row.text("id")?.to_owned(),
        issuer_cik: row.cik()?,
        measure: row.text("measure")?.to_owned(),
        support: row.text("support")?.to_owned(),
        unit: Unit::parse(row.text("unit")?)?,
        comparable_base_year: match row.get("comparable_base_year") {
            Some(JsonValue::Null) => None,
            _ => Some(base_year(&row.int("comparable_base_year")?.to_string())?),
        },
    })
}

fn read_identity(value: &JsonValue) -> Result<Identity, SnapshotRefusal> {
    let row = Fields::new(value, "identity")?;
    Ok(Identity {
        accession: row.text("accession")?.to_owned(),
        id: row.text("id")?.to_owned(),
        rounding: Rounding::parse(row.text("rounding")?)?,
        total: row.text("total")?.to_owned(),
        residual: Published::parse(row.text("residual")?)?,
        terms: row.list("terms", MAX_CELLS, |value| {
            let term = Fields::new(value, "term")?;
            let sign = i8::try_from(term.int("sign")?).map_err(|_| term.bad("sign"))?;
            Ok((term.text("cell")?.to_owned(), sign))
        })?,
    })
}

fn base_year(text: &str) -> Result<i16, SnapshotRefusal> {
    text.parse()
        .map_err(|_| invalid(format!("`{text}` is not a base year")))
}

fn read_rows(text: &str) -> Result<Vec<Cell>, SnapshotRefusal> {
    let mut lines = text.lines();
    if lines.next() != Some(CELL_HEADER) || !text.ends_with('\n') {
        return Err(invalid("the rows do not start with this format's columns"));
    }
    let mut cells = Vec::new();
    for line in lines {
        let fields: Vec<&str> = line.split(',').collect();
        let [
            accession,
            cell,
            series,
            start,
            end,
            base,
            value,
            from,
            to,
            own,
            context,
            extraction,
        ] = fields[..]
        else {
            return Err(invalid("a row has another number of columns"));
        };
        if cells.len() == MAX_CELLS || line.len() > MAX_ROW_BYTES {
            return Err(invalid("a mirror has too many rows, or one too long"));
        }
        let offset = |text: &str| {
            text.parse::<u64>()
                .map_err(|_| invalid(format!("cell `{cell}` has no byte range")))
        };
        let digest = |text: &str| {
            Digest32::from_hex(text).map_err(|_| invalid(format!("cell `{cell}` has a bad digest")))
        };
        cells.push(Cell {
            accession: accession.to_owned(),
            cell: cell.to_owned(),
            series: series.to_owned(),
            period_start: match start {
                "" => None,
                date => Some(parse_civil_date_iso(date, None)?),
            },
            period_end: parse_civil_date_iso(end, None)?,
            comparable_base_year: match base {
                "" => None,
                year => Some(base_year(year)?),
            },
            value: Published::parse(value)?,
            start: offset(from)?,
            end: offset(to)?,
            cell_digest: digest(own)?,
            context_digest: digest(context)?,
            extraction_digest: digest(extraction)?,
        });
    }
    Ok(cells)
}

fn push_text(out: &mut String, key: &str, value: &str) {
    out.push_str(&format!(",\"{key}\":"));
    push_json_str(out, value);
}

fn push_list<T>(out: &mut String, key: &str, items: &[T], write: impl Fn(&mut String, &T)) {
    out.push_str(&format!(",\"{key}\":["));
    for (at, item) in items.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        write(out, item);
    }
    out.push(']');
}

#[cfg(test)]
mod tests;
