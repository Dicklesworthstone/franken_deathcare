//! A forecast of an operator's next quarter, from its releases to its score (BD-042, `GATE-TAPE-01`
//! clause (c)).
//!
//! `xtask kpi-register freeze` takes an issuer mirror and a plan with one author's quantiles. It writes
//! what `fdcare forecast register` reads, in the order to register it, and prints the digest a witness has
//! to accept first. `outcome` takes the mirror of the release as well and prints the rows the resolver
//! reads. Neither asks a clock. The registration time comes from the ledger and from the witness.
//!
//! `e2e:kpi-register` takes six synthetic releases through the filing reader, the mirror and both
//! commands. The batch is witnessed by the local stand-in, registered in a Sim ledger and settled by the
//! first release of the quarter. The scores it expects were worked out apart from this code. One more
//! batch, for a quarter far ahead, goes through the compiled `fdcare forecast register`.
//!
//! The issuer is SCI and every number is made up. A real registration needs a mirror of real filings and
//! a witness this repository does not control, so this does not close the clause.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_claim::envelope::parse_dc_instant_rfc3339;
use fdcare_core::ids::{AnchorRef, Digest32, Sha256, WorldKind};
use fdcare_core::rights::issuer_mirror::{IssuerMirror, Published, Unit};
use fdcare_core::rights::vintage::{
    ADAPTER_ID, AccessState, FreshnessState, ManifestVersion, SourceManifest, source_policy,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::forecast::kpi::{
    Asked, KpiRefusal, KpiVector, LEVELS, Plan, Quarter, Reference, millionths,
};
use fdcare_ledger::forecast::{
    CommittedForecast, Eligibility, ForecastDistribution, ForecastPurpose, ForecastRegistry,
    Principal, PrincipalKind, WitnessReceiptId, WitnessTimeBound, evaluate_eligibility,
};
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, InMemoryFaultStore, LedgerReader, LedgerWriter, NoopTraceSink,
    RecordKind, RecordTime,
};
use fdcare_ledger::source_resolver::{
    SourceResolutionRefusal, SourceSnapshot, resolve_source_snapshot,
};
use fdcare_ledger::tape::{Section10Lane, StalenessMonitor, TapeRegistry};
use fdcare_ledger::witness::{
    NullWitnessTraceSink, RegistrationBatchCommitment, verify_witness_receipt,
};

use super::blind::Refused;
use super::release::{self, Column, Line, Table};
use super::{
    Document, Ingest, JsonValue, Output, Printed, TERMS, err, gate, int, object, options, s, text,
    url, verdict,
};
use crate::anchor;
use crate::e2e::{Expect, RefusalCode, Script, Step, parse_json};

pub(super) const PHASES: [&str; 15] = [
    "kpi-releases",
    "kpi-freeze",
    "kpi-register",
    "kpi-neg-unpublished",
    "kpi-settle",
    "kpi-neg-published",
    "kpi-neg-baseline",
    "kpi-neg-splice",
    "kpi-neg-point",
    "kpi-neg-late",
    "kpi-neg-overlap",
    "kpi-neg-edit",
    "kpi-neg-pooled",
    "kpi-neg-second",
    "kpi-neg-shadow",
];
const USAGE: &str = "Usage: xtask kpi-register freeze  --mirror FILE --mirror-digest BLAKE3 --plan FILE --out DIR
       xtask kpi-register outcome --mirror FILE --mirror-digest BLAKE3 --plan FILE --release FILE --release-digest BLAKE3
       freeze writes the templates, resolvers and predictions of a plan below a new folder, and registrations.jsonl
       with the arguments of one `fdcare forecast register` per line, in order; outcome prints the observations of the
       first filing in the release mirror that states the quarter\n";

const SCHEMA: &str = "fdcare.kpi-plan/1";
const WHOLE: &str = "consolidated";
const MAX_BYTES: u64 = 8 * 1024 * 1024;

impl From<KpiRefusal> for Refused {
    fn from(refusal: KpiRefusal) -> Self {
        Self(Some(refusal.code()), refusal.to_string())
    }
}

impl From<SourceResolutionRefusal> for Refused {
    fn from(refusal: SourceResolutionRefusal) -> Self {
        Self(Some(refusal.code()), refusal.to_string())
    }
}

/// One quarter's forecasts by one author, and what their witness is told about them.
struct Batch {
    id: String,
    /// The ledger as it stood when the forecasts were made.
    info_anchor: AnchorRef,
    plan: Plan,
}

/// The fields of an object that has exactly these.
fn fields<'a>(
    value: &'a JsonValue,
    names: &[&str],
) -> Result<&'a BTreeMap<String, JsonValue>, String> {
    value
        .as_object()
        .filter(|fields| {
            fields.len() == names.len() && names.iter().all(|name| fields.contains_key(*name))
        })
        .ok_or_else(|| format!("a plan states exactly {}", names.join(", ")))
}

fn year(value: &JsonValue) -> Result<i16, String> {
    value
        .as_i128()
        .and_then(|year| i16::try_from(year).ok())
        .ok_or_else(|| "a base year is a whole number".to_owned())
}

fn asked(value: &JsonValue) -> Result<Asked, String> {
    let row = fields(
        value,
        &[
            "measure",
            "support",
            "unit",
            "comparable_base_year",
            "references",
            "quantiles",
        ],
    )?;
    let list = |name: &str| {
        row[name]
            .as_array()
            .ok_or_else(|| format!("{name} is a list"))
    };
    let references = list("references")?
        .iter()
        .map(|name| {
            Reference::ALL
                .into_iter()
                .find(|known| name.as_str() == Some(known.as_str()))
                .ok_or("a reference is seasonal-naive or persistence")
        })
        .collect::<Result<_, _>>()?;
    let values = list("quantiles")?
        .iter()
        .map(|value| {
            let value = value
                .as_str()
                .ok_or("a quantile is an exact decimal in quotation marks")?;
            let value = millionths(Published::parse(value).map_err(err)?).map_err(err)?;
            i64::try_from(value).map_err(err)
        })
        .collect::<Result<Vec<_>, String>>()?;
    if values.len() != LEVELS.len() {
        return Err(format!("a figure has a quantile at each of {LEVELS:?}"));
    }
    Ok(Asked {
        measure: text(value, "measure")?,
        support: text(value, "support")?,
        unit: Unit::parse(&text(value, "unit")?).map_err(err)?,
        comparable_base_year: match &row["comparable_base_year"] {
            JsonValue::Null => None,
            base => Some(year(base)?),
        },
        references,
        prediction: ForecastDistribution::Quantiles {
            pairs: LEVELS.into_iter().zip(values).collect(),
        },
    })
}

fn batch(raw: &[u8]) -> Result<Batch, String> {
    let json = parse_json(std::str::from_utf8(raw).map_err(err)?).map_err(err)?;
    let root = fields(
        &json,
        &[
            "schema",
            "batch",
            "issuer_cik",
            "quarter",
            "comparable_base_year",
            "release_not_before",
            "agent",
            "code_digest",
            "made_at",
            "world",
            "terms_sha256",
            "info_anchor",
            "figures",
        ],
    )?;
    let said = |name: &str| text(&json, name);
    let time = |name: &str| parse_dc_instant_rfc3339(&said(name)?, name).map_err(err);
    if said("schema")? != SCHEMA {
        return Err(format!("this is not a {SCHEMA}"));
    }
    Ok(Batch {
        id: said("batch")?,
        info_anchor: AnchorRef::from_digest(
            Digest32::from_hex(&said("info_anchor")?).map_err(err)?,
        ),
        plan: Plan {
            issuer_cik: root["issuer_cik"]
                .as_i128()
                .and_then(|cik| u32::try_from(cik).ok())
                .ok_or("issuer_cik is a whole number")?,
            quarter: Quarter::parse(&said("quarter")?).ok_or("a quarter reads like 2026-Q4")?,
            comparable_base_year: year(&root["comparable_base_year"])?,
            release_not_before: time("release_not_before")?,
            author: Principal::new(PrincipalKind::Agent, said("agent")?).map_err(err)?,
            code_digest: Digest32::from_hex(&said("code_digest")?).map_err(err)?,
            registered_at: time("made_at")?,
            world: match said("world")?.as_str() {
                "sim" => WorldKind::Sim,
                "shadow" => WorldKind::Shadow,
                _ => return Err("a world is sim or shadow".to_owned()),
            },
            terms_sha256: Sha256::from_hex(&said("terms_sha256")?).map_err(err)?,
            asked: root["figures"]
                .as_array()
                .ok_or("figures is a list")?
                .iter()
                .map(asked)
                .collect::<Result<_, _>>()?,
        },
    })
}

/// The files of a batch by their place below its folder.
fn files(vector: &KpiVector) -> Result<BTreeMap<String, Vec<u8>>, Refused> {
    let mut files = BTreeMap::new();
    let mut calls = String::new();
    for (at, record) in vector.records().iter().enumerate() {
        let template = record.to_canonical_bytes().map_err(KpiRefusal::from)?;
        let digest = Digest32::blake3(&template).to_hex();
        let ForecastDistribution::Quantiles { pairs } = &record.distribution else {
            return Err(Refused(
                Some(228),
                "a forecast without quantiles".to_owned(),
            ));
        };
        let pairs = pairs
            .iter()
            .map(|(level, value)| {
                JsonValue::Array(vec![
                    JsonValue::Int((*level).into()),
                    JsonValue::Int((*value).into()),
                ])
            })
            .collect();
        let prediction = format!("predictions/{at:03}.json");
        let baselines = match &record.purpose {
            ForecastPurpose::Baseline { baseline_name } => baseline_name.clone(),
            _ => record.required_baselines.join(","),
        };
        let call = object([
            ("template", s(&digest)),
            ("question", s(record.question.as_str())),
            ("dist", s(&prediction)),
            ("rule", s("availability")),
            ("baseline", s(&baselines)),
        ]);
        calls += &format!("{}\n", call.to_canonical_json());
        files.insert(format!("forecast-templates/{digest}.fdfc"), template);
        files.insert(
            prediction,
            object([("pairs", JsonValue::Array(pairs))])
                .to_canonical_json()
                .into_bytes(),
        );
    }
    for binding in vector.resolvers() {
        files.insert(
            format!("forecast-resolvers/{}.json", binding.digest()?.to_hex()),
            binding.to_canonical_bytes()?,
        );
    }
    files.insert("registrations.jsonl".to_owned(), calls.into_bytes());
    Ok(files)
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    let size = fs::metadata(path)
        .map_err(|e| format!("{path}: {e}"))?
        .len();
    if size > MAX_BYTES {
        return Err(format!("{path} is larger than {MAX_BYTES} bytes"));
    }
    fs::read(path).map_err(|e| format!("{path}: {e}"))
}

fn open(path: &str, pin: &str) -> Result<IssuerMirror, Refused> {
    let pin = Digest32::from_hex(pin).map_err(|e| Refused(Some(248), err(e)))?;
    IssuerMirror::open(&read(path)?, pin)
        .map_err(|refusal| Refused(Some(refusal.code_num), refusal.detail))
}

fn command(verb: &str, given: &BTreeMap<&str, &str>) -> Result<Output, Refused> {
    let batch = batch(&read(given["--plan"])?).map_err(|why| Refused(Some(248), why))?;
    let mirror = open(given["--mirror"], given["--mirror-digest"])?;
    let vector = KpiVector::build(&mirror, &batch.plan)?;
    if verb == "outcome" {
        let release = open(given["--release"], given["--release-digest"])?;
        return Ok((0, vector.observations(&release)?, String::new()));
    }
    let files = files(&vector)?;
    let commitment = vector.commitment(&batch.id, batch.info_anchor)?;
    let body = commitment
        .body_digest()
        .map_err(|refusal| Refused(Some(refusal.code()), refusal.to_string()))?;
    let out = Path::new(given["--out"]);
    if out.exists() {
        return Err(Refused(
            None,
            format!("{} exists. A batch gets a folder of its own", out.display()),
        ));
    }
    for (name, bytes) in &files {
        let path = out.join(name);
        fs::create_dir_all(path.parent().unwrap_or(out)).map_err(err)?;
        fs::write(path, bytes).map_err(err)?;
    }
    let answer = object([
        ("ok", JsonValue::Bool(true)),
        ("quarter", s(&batch.plan.quarter.to_string())),
        ("figures", int(vector.resolvers().count())),
        ("forecasts", int(vector.records().len())),
        ("batch", s(&batch.id)),
        ("batch_digest", s(&body.to_hex())),
    ]);
    Ok((
        0,
        format!("{}\n", answer.to_canonical_json()),
        String::new(),
    ))
}

/// `xtask kpi-register <freeze|outcome>`.
pub fn execute_subcommand(args: &[String]) -> Output {
    let required: &[&str] = match args.first().map(String::as_str) {
        Some("freeze") => &["--mirror", "--mirror-digest", "--plan", "--out"],
        Some("outcome") => &[
            "--mirror",
            "--mirror-digest",
            "--plan",
            "--release",
            "--release-digest",
        ],
        Some("-h" | "--help") => return (0, USAGE.to_owned(), String::new()),
        _ => return (2, String::new(), USAGE.to_owned()),
    };
    match options(&args[1..], required, &[]) {
        Some(given) => command(&args[0], &given).unwrap_or_else(|refused| refused.answer()),
        None => (2, String::new(), USAGE.to_owned()),
    }
}

/// One line of the synthetic releases, and what the scenario's author says of the fourth quarter.
struct Figure {
    /// The quarter's cell, and that of the quarter a year before.
    ids: [&'static str; 2],
    measure: &'static str,
    unit: &'static str,
    comparable: bool,
    quantiles: [&'static str; 7],
    /// Interval scores against the first release, by author, worked out with exact fractions elsewhere.
    losses: &'static [(&'static str, i64)],
}

const AGENT: &str = "kpi-forecaster";
const FIGURES: [Figure; 5] = [
    Figure {
        ids: ["revenue", "revenue-prior"],
        measure: "revenue",
        unit: "USD_millions",
        comparable: false,
        quantiles: ["1030", "1050", "1070", "1085", "1100", "1120", "1140"],
        losses: &[
            (AGENT, 5_285_714),
            ("seasonal-naive", 9_768_822),
            ("persistence", 23_193_385),
        ],
    },
    Figure {
        ids: ["preneed", "preneed-prior"],
        measure: "preneed-cemetery-sales",
        unit: "USD_millions",
        comparable: false,
        quantiles: ["290", "300", "310", "320", "330", "340", "350"],
        losses: &[
            (AGENT, 3_285_714),
            ("seasonal-naive", 18_228_433),
            ("persistence", 5_911_361),
        ],
    },
    Figure {
        ids: ["average", "average-prior"],
        measure: "comparable-average-revenue",
        unit: "USD",
        comparable: true,
        quantiles: ["5780", "5820", "5860", "5890", "5920", "5960", "6000"],
        losses: &[(AGENT, 12_000_000), ("persistence", 30_433_408)],
    },
    Figure {
        ids: ["services", "services-prior"],
        measure: "comparable-services",
        unit: "count",
        comparable: true,
        quantiles: [
            "80000", "81200", "82300", "83000", "83700", "84800", "86000",
        ],
        losses: &[(AGENT, 331_428_571), ("persistence", 1_446_900_952)],
    },
    Figure {
        ids: ["cremation", "cremation-prior"],
        measure: "comparable-cremation-rate",
        unit: "percent",
        comparable: true,
        quantiles: ["57.6", "57.9", "58.2", "58.5", "58.8", "59.1", "59.4"],
        losses: &[(AGENT, 104_286), ("persistence", 130_207)],
    },
];
/// The references that stand next to the five forecasts.
const REFERENCES: usize = 7;

macro_rules! column {
    ($id:literal, $months:literal, $last:literal, $year:literal, $from:literal, $to:literal) => {
        Column {
            id: $id,
            headings: &[concat!($months, " Months Ended ", $last, ","), $year],
            start: Some(concat!($year, "-", $from)),
            end: concat!($year, "-", $to),
        }
    };
}

const FIRST: [Column; 2] = [
    column!("quarter", "Three", "March 31", "2026", "01-01", "03-31"),
    column!(
        "quarter-prior",
        "Three",
        "March 31",
        "2025",
        "01-01",
        "03-31"
    ),
];
const SECOND: [Column; 4] = [
    column!("quarter", "Three", "June 30", "2026", "04-01", "06-30"),
    column!(
        "quarter-prior",
        "Three",
        "June 30",
        "2025",
        "04-01",
        "06-30"
    ),
    column!("so-far", "Six", "June 30", "2026", "01-01", "06-30"),
    column!("so-far-prior", "Six", "June 30", "2025", "01-01", "06-30"),
];
const THIRD: [Column; 4] = [
    column!("quarter", "Three", "September 30", "2026", "07-01", "09-30"),
    column!(
        "quarter-prior",
        "Three",
        "September 30",
        "2025",
        "07-01",
        "09-30"
    ),
    column!("so-far", "Nine", "September 30", "2026", "01-01", "09-30"),
    column!(
        "so-far-prior",
        "Nine",
        "September 30",
        "2025",
        "01-01",
        "09-30"
    ),
];
const FOURTH: [Column; 4] = [
    column!("quarter", "Three", "December 31", "2026", "10-01", "12-31"),
    column!(
        "quarter-prior",
        "Three",
        "December 31",
        "2025",
        "10-01",
        "12-31"
    ),
    column!("so-far", "Twelve", "December 31", "2026", "01-01", "12-31"),
    column!(
        "so-far-prior",
        "Twelve",
        "December 31",
        "2025",
        "01-01",
        "12-31"
    ),
];
const FOURTH_BEFORE: [Column; 4] = [
    column!("quarter", "Three", "December 31", "2025", "10-01", "12-31"),
    column!(
        "quarter-prior",
        "Three",
        "December 31",
        "2024",
        "10-01",
        "12-31"
    ),
    column!("so-far", "Twelve", "December 31", "2025", "01-01", "12-31"),
    column!(
        "so-far-prior",
        "Twelve",
        "December 31",
        "2024",
        "01-01",
        "12-31"
    ),
];

struct Release {
    of: Document,
    columns: &'static [Column],
    base: i64,
    /// Funeral and cemetery revenue of the quarter, which add up to the total.
    segments: [&'static str; 2],
    /// By figure: the quarter, and the quarter a year before.
    printed: [[&'static str; 2]; 5],
}

const fn filing(
    name: &'static str,
    accession: &'static str,
    form: &'static str,
    filed: &'static str,
) -> Document {
    Document {
        name,
        accession,
        form,
        filed,
        issuer: 89_089,
        sums: &[("revenue-sum", "revenue", &[("funeral", 1), ("cemetery", 1)])],
        rounded: &[],
        gaps: &[],
    }
}

/// Four releases to forecast from, the one that settles the forecast, and its correction.
#[rustfmt::skip]
const RELEASES: [Release; 6] = [
    Release {
        of: filing("q4-2025", "0000089089-26-000011", "8-K", "2026-02-11"),
        columns: &FOURTH_BEFORE,
        base: 2025,
        segments: ["600.5", "459.5"],
        printed: [["1,060.0", "1,040.0"], ["290.0", "280.0"], ["5,700", "5,600"], ["84,000", "85,000"], ["57.0%", "56.2%"]],
    },
    Release {
        of: filing("q1-2026", "0000089089-26-000012", "8-K", "2026-04-29"),
        columns: &FIRST,
        base: 2026,
        segments: ["590.5", "440.0"],
        printed: [["1,030.5", "1,010.0"], ["310.0", "300.0"], ["5,850", "5,750"], ["89,000", "90,000"], ["57.4%", "56.5%"]],
    },
    Release {
        of: filing("q2-2026", "0000089089-26-000013", "8-K", "2026-07-29"),
        columns: &SECOND,
        base: 2026,
        segments: ["580.2", "464.8"],
        printed: [["1,045.0", "1,020.0"], ["345.0", "330.0"], ["5,870", "5,760"], ["82,500", "83,000"], ["57.8%", "56.9%"]],
    },
    Release {
        of: filing("q3-2026", "0000089089-26-000014", "8-K", "2026-10-28"),
        columns: &THIRD,
        base: 2026,
        segments: ["570.3", "464.7"],
        printed: [["1,035.0", "1,000.0"], ["325.0", "320.0"], ["5,860", "5,740"], ["79,500", "80,000"], ["58.1%", "57.1%"]],
    },
    Release {
        of: filing("q4-2026", "0000089089-27-000011", "8-K", "2027-02-10"),
        columns: &FOURTH,
        base: 2026,
        segments: ["612.5", "470.0"],
        printed: [["1,082.5", "1,060.0"], ["318.0", "290.0"], ["5,905", "5,730"], ["82,400", "83,500"], ["58.4%", "57.3%"]],
    },
    Release {
        of: filing("q4-2026-corrected", "0000089089-27-000012", "8-K/A", "2027-02-24"),
        columns: &FOURTH,
        base: 2026,
        segments: ["613.5", "470.0"],
        printed: [["1,083.5", "1,060.0"], ["318.0", "290.0"], ["5,905", "5,730"], ["82,400", "83,500"], ["58.4%", "57.3%"]],
    },
];
/// The releases that are out when the forecasts are made.
const KNOWN: usize = 4;

const RESULTS: &[Line] = &[
    ("Revenue:", &[]),
    ("Funeral", &[(0, "funeral")]),
    ("Cemetery", &[(0, "cemetery")]),
    ("Total revenue", &[(0, "revenue"), (1, "revenue-prior")]),
];
const SALES: &[Line] = &[
    ("Preneed funeral sales production", &[]),
    (
        "Preneed cemetery sales production",
        &[(0, "preneed"), (1, "preneed-prior")],
    ),
];
const COMPARABLE: &[Line] = &[
    (
        "Comparable average revenue per service",
        &[(0, "average"), (1, "average-prior")],
    ),
    (
        "Comparable funeral services performed",
        &[(0, "services"), (1, "services-prior")],
    ),
    (
        "Comparable cremation rate",
        &[(0, "cremation"), (1, "cremation-prior")],
    ),
];

impl Release {
    fn tables(&self) -> [Table; 3] {
        let table = |title, note, lines| Table {
            title,
            note,
            columns: self.columns,
            lines,
        };
        [
            table(
                "Consolidated Segment Results",
                "(Dollars in millions)",
                RESULTS,
            ),
            table("Preneed Sales Production", "(Dollars in millions)", SALES),
            table(
                "Comparable Funeral Results",
                "(Dollars, except volume and cremation rate)",
                COMPARABLE,
            ),
        ]
    }

    fn cells(&self) -> Vec<Printed> {
        let segment = |at: usize, id, measure| Printed {
            id,
            measure,
            support: WHOLE,
            unit: "USD_millions",
            start: self.columns[0].start,
            end: self.columns[0].end,
            base: None,
            value: self.segments[at].to_owned(),
        };
        let segments = [
            segment(0, "funeral", "funeral-revenue"),
            segment(1, "cemetery", "cemetery-revenue"),
        ];
        FIGURES
            .iter()
            .zip(&self.printed)
            .flat_map(|(figure, printed)| {
                [0, 1].map(|at| Printed {
                    id: figure.ids[at],
                    measure: figure.measure,
                    support: WHOLE,
                    unit: figure.unit,
                    start: self.columns[at].start,
                    end: self.columns[at].end,
                    base: figure.comparable.then_some(self.base),
                    value: printed[at].to_owned(),
                })
            })
            .chain(segments)
            .collect()
    }

    fn template(&self) -> Result<Vec<u8>, String> {
        release::template_of("synthetic-quarter", &self.tables(), &self.of, &self.cells())
    }

    /// Have the binary find the figures of this release by label and file it. Returns its bundle and how
    /// many figures were read as they are printed.
    fn retain(&self, ingest: &Ingest, repo_root: &Path) -> Result<(String, usize), String> {
        let cells = self.cells();
        let document = release::page_of(&self.tables(), &cells, None)?.into_bytes();
        let mut manifest = super::capture(repo_root, &self.of, &document)?;
        manifest.fetched = noon(self.of.filed)?;
        manifest.pull_date_utc = date(self.of.filed)?;
        let manifest = manifest.to_canonical_json().into_bytes();
        let template = self.template()?;
        let day = self.of.filed;
        let (exit, recipe, report) =
            ingest.locate(&self.of, &manifest, &document, &template, day)?;
        if exit != 0 {
            return Err(format!(
                "{}: edgar-locate exited {exit}: {report}",
                self.of.name
            ));
        }
        let (read, _) = gate::reported(&report)?;
        let found = cells
            .iter()
            .filter(|cell| read.get(cell.id) == Some(&amount(&cell.value)))
            .count();
        let filing = super::Filing {
            manifest,
            document,
            terms: TERMS.to_vec(),
            recipe: recipe.into_bytes(),
        };
        let (exit, stdout, stderr) = ingest.retain_on(&filing, day)?;
        if exit != 0 {
            return Err(format!(
                "{}: edgar-retain exited {exit}: {stderr}",
                self.of.name
            ));
        }
        let bundle = text(&parse_json(stdout.trim()).map_err(err)?, "bundle_digest")?;
        Ok((bundle, found))
    }
}

/// A printed figure without its separators and its percent sign.
fn amount(printed: &str) -> String {
    gate::plain(printed).trim_end_matches('%').to_owned()
}

fn date(day: &str) -> Result<CivilDate, String> {
    crate::scope::admission::civil_date(day).ok_or_else(|| format!("{day} is not a date"))
}

fn noon(day: &str) -> Result<DcInstant, String> {
    parse_dc_instant_rfc3339(&format!("{day}T12:00:00Z"), "kpi-register").map_err(err)
}

/// File `releases` next to the bundles kept in `bundles.txt`, and write the mirror of all of them.
fn mirror(
    ingest: &Ingest,
    repo_root: &Path,
    releases: std::ops::Range<usize>,
    name: &str,
) -> Result<(IssuerMirror, usize), String> {
    let mut bundles = String::new();
    if releases.start > 0 {
        bundles = fs::read_to_string(ingest.dir.join("bundles.txt")).map_err(err)?;
    }
    let mut found = 0;
    for release in &RELEASES[releases.clone()] {
        let (bundle, read) = release.retain(ingest, repo_root)?;
        bundles += &format!("{bundle}\n");
        found += read;
    }
    ingest.put("bundles.txt", bundles.as_bytes())?;
    let mut members = gate::Members::new();
    for (bundle, release) in bundles.lines().zip(&RELEASES[..releases.end]) {
        for cell in release.cells() {
            members
                .entry(gate::series_id(&cell))
                .or_insert_with(|| (cell.measure.to_owned(), Vec::new()))
                .1
                .push((bundle.to_owned(), cell.id));
        }
    }
    let (exit, csv, stderr) = gate::mirror(ingest, &members)?;
    if exit != 0 {
        return Err(format!("edgar-mirror exited {exit}: {stderr}"));
    }
    ingest.put(name, csv.as_bytes())?;
    Ok((kept(ingest, name)?.0, found))
}

/// A mirror written earlier, its path and its digest.
fn kept(ingest: &Ingest, name: &str) -> Result<(IssuerMirror, String, String), String> {
    let path = ingest.path(name);
    let bytes = read(&path)?;
    let pin = Digest32::blake3(&bytes);
    Ok((
        IssuerMirror::open(&bytes, pin).map_err(err)?,
        path,
        pin.to_hex(),
    ))
}

const BEFORE: &str = "before.csv";
const AFTER: &str = "after.csv";
/// The quarter is not over before.
const CUTOFF: &str = "2027-01-01T00:00:00Z";
const CUTOFF_US: i64 = 1_798_761_600_000_000;
const HOUR_US: i64 = 3_600_000_000;
const DAY_US: i64 = 24 * HOUR_US;
/// Two weeks after the release for the third quarter.
const MADE: &str = "2026-11-12T00:00:00Z";
const MADE_US: i64 = CUTOFF_US - 50 * DAY_US;

fn row(figure: &Figure, base: i64, references: &[Reference], quantiles: &[&str; 7]) -> JsonValue {
    object([
        ("measure", s(figure.measure)),
        ("support", s(WHOLE)),
        ("unit", s(figure.unit)),
        (
            "comparable_base_year",
            if figure.comparable {
                JsonValue::Int(base.into())
            } else {
                JsonValue::Null
            },
        ),
        (
            "references",
            JsonValue::Array(references.iter().map(|which| s(which.as_str())).collect()),
        ),
        (
            "quantiles",
            JsonValue::Array(quantiles.iter().map(|value| s(value)).collect()),
        ),
    ])
}

/// The references the history can give: a comparable figure has no quarter of last year on its base.
fn available(figure: &Figure) -> &'static [Reference] {
    if figure.comparable {
        &[Reference::Persistence]
    } else {
        &Reference::ALL
    }
}

fn rows() -> Vec<JsonValue> {
    FIGURES
        .iter()
        .map(|figure| row(figure, 2026, available(figure), &figure.quantiles))
        .collect()
}

fn plan(
    (quarter, base, release_not_before): (&str, i64, &str),
    info_anchor: AnchorRef,
    figures: Vec<JsonValue>,
) -> Vec<u8> {
    object([
        ("schema", s(SCHEMA)),
        ("batch", s(&format!("SCI-{quarter}"))),
        ("issuer_cik", int(89_089)),
        ("quarter", s(quarter)),
        ("comparable_base_year", JsonValue::Int(base.into())),
        ("release_not_before", s(release_not_before)),
        ("agent", s(AGENT)),
        (
            "code_digest",
            s(&Digest32::blake3(b"synthetic forecaster").to_hex()),
        ),
        ("made_at", s(MADE)),
        ("world", s("sim")),
        ("terms_sha256", s(&Sha256::digest(TERMS).to_hex())),
        ("info_anchor", s(&info_anchor.as_digest().to_hex())),
        ("figures", JsonValue::Array(figures)),
    ])
    .to_canonical_json()
    .into_bytes()
}

const FOURTH_QUARTER: (&str, i64, &str) = ("2026-Q4", 2026, CUTOFF);

/// A folder nobody has written yet, so that a repeated run overwrites nothing.
fn fresh(ingest: &Ingest, name: &str) -> PathBuf {
    let mut run = 0;
    loop {
        let folder = ingest.dir.join(format!("{name}-{run}"));
        if !folder.exists() {
            return folder;
        }
        run += 1;
    }
}

/// Run `freeze` as an operator would. Returns its answer and the folder it was given.
fn freeze(ingest: &Ingest, mirror: &str, plan: &[u8]) -> Result<(Output, PathBuf), String> {
    let (_, path, pin) = kept(ingest, mirror)?;
    let out = fresh(ingest, "batch");
    let plan = ingest.put("plan.json", plan)?;
    let args = [
        "freeze",
        "--mirror",
        &path,
        "--mirror-digest",
        &pin,
        "--plan",
        &plan,
        "--out",
        &out.to_string_lossy(),
    ]
    .map(str::to_owned);
    Ok((execute_subcommand(&args), out))
}

/// Run `outcome` against the mirror of that name.
fn outcome(ingest: &Ingest, release: &str) -> Result<Output, String> {
    let (_, before, before_pin) = kept(ingest, BEFORE)?;
    let (_, after, after_pin) = kept(ingest, release)?;
    let args = [
        "outcome",
        "--mirror",
        &before,
        "--mirror-digest",
        &before_pin,
        "--plan",
        &ingest.path("frozen-plan.json"),
        "--release",
        &after,
        "--release-digest",
        &after_pin,
    ]
    .map(str::to_owned);
    Ok(execute_subcommand(&args))
}

/// A Sim ledger whose first record names the mirror the forecasts are made from.
struct Ledger {
    store: InMemoryFaultStore,
    writer: LedgerWriter,
    registry: ForecastRegistry,
    head: Anchor,
}

fn clock(at_us: i64) -> Result<RecordTime, String> {
    RecordTime::new(at_us, "sim_virtual_clock", 0).map_err(err)
}

impl Ledger {
    fn new(mirror: &IssuerMirror) -> Result<Self, String> {
        let world = WorldKind::Sim;
        let mut sink = NoopTraceSink;
        let mut store = InMemoryFaultStore::new(b"xtask-kpi-register");
        let mut claims =
            LedgerWriter::open(&mut store, world, CellId::Claim, 1, &mut sink).map_err(err)?;
        let request = AppendRequest {
            world,
            kind: RecordKind::ClaimCommit,
            body_bytes: format!("issuer mirror {}", mirror.digest().to_hex()).into_bytes(),
            deps: Vec::new(),
            recorded: clock(MADE_US)?,
            metadata: MetadataContract::non_personal(),
            expected_seq: Some(0),
        };
        claims.append(&mut store, request, &mut sink).map_err(err)?;
        claims.close(&mut store).map_err(err)?;
        let head = LedgerReader::new(world)
            .snapshot_closed_anchor(&mut store, &[CellId::Claim], &mut sink)
            .map_err(err)?;
        let writer =
            LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut sink).map_err(err)?;
        Ok(Self {
            store,
            writer,
            registry: ForecastRegistry::new(world),
            head,
        })
    }

    fn register(
        &mut self,
        vector: &KpiVector,
        witness: &WitnessTimeBound,
        at_us: i64,
    ) -> Result<Vec<CommittedForecast>, Refused> {
        let recorded = clock(at_us)?;
        Ok(vector.register(
            &mut self.store,
            &mut self.registry,
            &mut self.writer,
            Some(witness),
            &recorded,
            &mut NoopTraceSink,
        )?)
    }

    /// How many registrations a fresh reader finds.
    fn held(&mut self) -> Result<usize, String> {
        ForecastRegistry::open(&mut self.store, WorldKind::Sim, &mut NoopTraceSink)
            .map(|registry| registry.ledger_records().len())
            .map_err(err)
    }
}

/// Have the local stand-in witness a batch between two moments. Also returns what a gate answers to it.
fn stand_in(
    ingest: &Ingest,
    batch: &RegistrationBatchCommitment,
    head: &Anchor,
    (earliest, latest): (i64, i64),
) -> Result<(WitnessTimeBound, u16), String> {
    let work = fresh(ingest, "witness");
    let bare = work.join("remote.git");
    anchor::init_local_bare_repo(&bare)?;
    let key = anchor::sim_shim_verifier_key();
    let receipt = anchor::push_anchor_to_local_bare_standin(
        &bare,
        &work.join("local"),
        batch,
        head,
        earliest,
        latest,
        &key,
        anchor::SIM_STANDIN_REMOTE_URI,
    )?
    .receipt;
    let body = batch.body_digest().map_err(err)?;
    let verify = |sim| {
        verify_witness_receipt(
            &receipt,
            body,
            Some(head),
            &key,
            sim,
            &mut NullWitnessTraceSink,
        )
    };
    let at_a_gate = match verify(false) {
        Ok(_) => return Err("the stand-in passed for an independent witness".to_owned()),
        Err(refusal) => refusal.code(),
    };
    let verified = verify(true).map_err(err)?;
    let bound = WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse(format!("sim-{}", verified.receipt_id)).map_err(err)?,
        accepted_lo: *verified.accepted.lo(),
        accepted_hi: *verified.accepted.hi(),
        detached_token_digest: Digest32::blake3(&receipt.token),
        verified: true,
    };
    Ok((bound, at_a_gate))
}

/// The frozen batch, built again from its files, with an empty ledger to register it in.
struct Bench {
    vector: KpiVector,
    commitment: RegistrationBatchCommitment,
    ledger: Ledger,
}

impl Bench {
    fn new(ingest: &Ingest) -> Result<Self, String> {
        Self::of(ingest, &read(&ingest.path("frozen-plan.json"))?)
    }

    fn of(ingest: &Ingest, plan: &[u8]) -> Result<Self, String> {
        let (mirror, ..) = kept(ingest, BEFORE)?;
        let batch = batch(plan)?;
        let vector = KpiVector::build(&mirror, &batch.plan).map_err(err)?;
        Ok(Self {
            commitment: vector
                .commitment(&batch.id, batch.info_anchor)
                .map_err(err)?,
            ledger: Ledger::new(&mirror)?,
            vector,
        })
    }

    /// Witnessed between two moments and then recorded at a third.
    fn register(
        &mut self,
        ingest: &Ingest,
        witnessed: (i64, i64),
        at_us: i64,
    ) -> Result<(Vec<CommittedForecast>, u16), Refused> {
        let (bound, at_a_gate) = stand_in(ingest, &self.commitment, &self.ledger.head, witnessed)?;
        let committed = self.ledger.register(&self.vector, &bound, at_us)?;
        Ok((committed, at_a_gate))
    }

    fn in_time(&mut self, ingest: &Ingest) -> Result<(Vec<CommittedForecast>, u16), String> {
        self.register(
            ingest,
            (MADE_US + HOUR_US, MADE_US + 2 * HOUR_US),
            MADE_US + 3 * HOUR_US,
        )
        .map_err(|refused| refused.1)
    }
}

/// The manifest an operator writes for the observations of one filing.
fn observed(release: &Release, content: &[u8]) -> Result<Vec<u8>, String> {
    let lane = Section10Lane::IssuerKpiSciCarriage.slug();
    let policy = source_policy("7.02", lane).map_err(err)?;
    let (content_digest, terms_digest) = (Digest32::blake3(content), Digest32::blake3(TERMS));
    let fetched = noon(release.of.filed)?;
    SourceManifest {
        wire_version: ManifestVersion::V2,
        content_len: Some(content.len() as u64),
        source_id: "7.02".to_owned(),
        resolver_lane: lane.to_owned(),
        adapter: ADAPTER_ID.to_owned(),
        endpoint_url: url(&release.of),
        fetched,
        release_available_lo: fetched,
        pull_date_utc: date(release.of.filed)?,
        data_vintage: FOURTH_QUARTER.0.to_owned(),
        pop_vintage: None,
        content_digest,
        terms_digest,
        content_sha256: Sha256::digest(content),
        terms_sha256: Sha256::digest(TERMS),
        rights: policy.rights(content_digest, terms_digest),
        lane: policy.licence_lane,
        edition: None,
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        max_age_seconds: policy.max_age_seconds,
    }
    .to_canonical_bytes()
    .map_err(err)
}

/// Settle every forecast of the bench from the rows of one filing.
fn settle(
    bench: &mut Bench,
    committed: &[CommittedForecast],
    release: &Release,
    content: &str,
) -> Result<BTreeMap<(String, String), i64>, Refused> {
    let manifest = observed(release, content.as_bytes())?;
    let now = noon(release.of.filed)?;
    let ledger = &mut bench.ledger;
    let mut tape = LedgerWriter::open(
        &mut ledger.store,
        WorldKind::Sim,
        CellId::Tape,
        1,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let mut losses = BTreeMap::new();
    for one in committed {
        let binding = bench
            .vector
            .resolvers()
            .find(|binding| binding.question == one.record.question.as_str())
            .ok_or_else(|| format!("nothing resolves {}", one.record.question.as_str()))?;
        let settled = resolve_source_snapshot(
            &mut ledger.store,
            &mut ledger.writer,
            &mut tape,
            &one.forecast_id,
            binding,
            SourceSnapshot {
                manifest: &manifest,
                content: content.as_bytes(),
                terms: TERMS,
            },
            now,
            clock(now.as_micros())?,
            &mut NoopTraceSink,
        );
        let loss = match settled {
            Ok(outcome) => outcome
                .proper_loss_ppm
                .ok_or_else(|| "an outcome without a score".to_owned())?,
            Err(refusal) => {
                tape.close(&mut ledger.store).map_err(err)?;
                return Err(refusal.into());
            }
        };
        losses.insert(
            (
                one.record.measurand.as_str().to_owned(),
                one.record.author.id.clone(),
            ),
            loss,
        );
    }
    tape.close(&mut ledger.store).map_err(err)?;
    Ok(losses)
}

/// The scores of the table above, under the names the ledger gives its forecasts.
fn expected() -> BTreeMap<(String, String), i64> {
    FIGURES
        .iter()
        .flat_map(|figure| {
            let base = if figure.comparable { ":2026" } else { "" };
            let measurand = format!(
                "issuer:89089:{}:{WHOLE}:{}{base}",
                figure.measure, figure.unit
            );
            figure
                .losses
                .iter()
                .map(move |(author, loss)| ((measurand.clone(), (*author).to_owned()), *loss))
        })
        .collect()
}

fn check_releases(ingest: &Ingest, repo_root: &Path) -> Result<(bool, String), String> {
    let (mirror, found) = mirror(ingest, repo_root, 0..KNOWN, BEFORE)?;
    let printed: usize = RELEASES[..KNOWN].iter().map(|one| one.cells().len()).sum();
    let mut amounts = 0;
    for release in &RELEASES[..KNOWN] {
        let template = String::from_utf8(release.template()?).map_err(err)?;
        amounts += release
            .cells()
            .iter()
            .filter(|cell| template.contains(&cell.value))
            .count();
    }
    let parts = mirror.parts();
    // Three comparable measures on two bases, and four measures without one.
    let ok = (found, parts.cells.len(), parts.series.len(), amounts) == (printed, printed, 10, 0);
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"releases\":{},\"figures\":{printed},\"read_as_printed\":{found},\"amounts_in_templates\":{amounts},\"series\":{}}}\n",
            parts.filings.len(),
            parts.series.len()
        ),
    ))
}

fn tree(root: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut pending = vec![root.to_path_buf()];
    let mut files = BTreeMap::new();
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder).map_err(err)? {
            let path = entry.map_err(err)?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let name = path.strip_prefix(root).map_err(err)?;
                files.insert(
                    name.to_string_lossy().into_owned(),
                    fs::read(&path).map_err(err)?,
                );
            }
        }
    }
    Ok(files)
}

fn check_freeze(ingest: &Ingest) -> Result<Output, String> {
    let (mirror, ..) = kept(ingest, BEFORE)?;
    let info_anchor = Ledger::new(&mirror)?.head.to_anchor_ref().map_err(err)?;
    let plan = plan(FOURTH_QUARTER, info_anchor, rows());
    ingest.put("frozen-plan.json", &plan)?;
    let (first, folder) = freeze(ingest, BEFORE, &plan)?;
    if first.0 != 0 {
        return Ok(first);
    }
    let (second, again) = freeze(ingest, BEFORE, &plan)?;
    let written = tree(&folder)?;
    let same = first == second && written == tree(&again)?;
    let count = |folder: &str| {
        written
            .keys()
            .filter(|name| name.starts_with(folder))
            .count()
    };
    let (templates, resolvers, predictions) = (
        count("forecast-templates/"),
        count("forecast-resolvers/"),
        count("predictions/"),
    );
    // What is on disk is what the ledger will be asked to register, and what the witness is shown.
    let bench = Bench::new(ingest)?;
    let as_built = files(&bench.vector).map_err(|refused| refused.1)? == written;
    let digest = bench.commitment.body_digest().map_err(err)?.to_hex();
    let shown = text(&parse_json(first.1.trim()).map_err(err)?, "batch_digest")? == digest;
    let all = FIGURES.len() + REFERENCES;
    let ok = same
        && as_built
        && shown
        && (templates, resolvers, predictions) == (all, FIGURES.len(), all);
    Ok(verdict((
        ok,
        format!(
            "{{\"ok\":{ok},\"figures\":{},\"forecasts\":{templates},\"resolvers\":{resolvers},\"byte_identical\":{same},\"batch_digest\":\"{digest}\"}}\n",
            FIGURES.len()
        ),
    )))
}

fn check_register(ingest: &Ingest) -> Result<(bool, String), String> {
    let mut bench = Bench::new(ingest)?;
    let (committed, at_a_gate) = bench.in_time(ingest)?;
    let eligible = committed
        .iter()
        .filter(|one| {
            evaluate_eligibility(
                one.record.world,
                &one.record.purpose,
                one.record.cutoff_rule,
                one.record.registered_at,
                one.recorded_upper,
                one.witness.as_ref(),
            ) == Eligibility::Eligible
        })
        .count();
    let bound = committed
        .first()
        .and_then(|one| one.witness.clone())
        .ok_or("the first forecast has no witness")?;
    // Days later, with the same witness.
    let again = bench
        .ledger
        .register(&bench.vector, &bound, MADE_US + 5 * DAY_US)
        .map_err(|refused| refused.1)?;
    let same = again == committed;
    let held = bench.ledger.held()?;
    let all = FIGURES.len() + REFERENCES;
    let ok = (committed.len(), eligible, held) == (all, all, all) && same && at_a_gate == 239;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"registered\":{},\"eligible\":{eligible},\"witness\":\"SimWitness\",\"at_a_gate\":{at_a_gate},\"registered_again\":{{\"same\":{same},\"held\":{held}}}}}\n",
            committed.len()
        ),
    ))
}

/// The release comes out, and its correction two weeks later. The first one settles the batch.
fn check_settle(ingest: &Ingest, repo_root: &Path) -> Result<Output, String> {
    let (after, found) = mirror(ingest, repo_root, KNOWN..RELEASES.len(), AFTER)?;
    let (exit, rows, stderr) = outcome(ingest, AFTER)?;
    if exit != 0 {
        return Ok((exit, rows, stderr));
    }
    ingest.put("outcome.csv", rows.as_bytes())?;
    let corrected = after
        .parts()
        .cells
        .iter()
        .any(|cell| cell.value.to_string() == "1083.5");
    let first = rows.contains(",1082500000,observed") && !rows.contains("1083500000");
    let mut bench = Bench::new(ingest)?;
    let (committed, _) = bench.in_time(ingest)?;
    let scored =
        settle(&mut bench, &committed, &RELEASES[KNOWN], &rows).map_err(|refused| refused.1)?;
    let expected = expected();
    let right = expected
        .iter()
        .filter(|(which, loss)| scored.get(*which) == Some(*loss))
        .count();
    let read: usize = RELEASES[KNOWN..].iter().map(|one| one.cells().len()).sum();
    let ok =
        corrected && first && right == expected.len() && scored.len() == right && found == read;
    let detail: String = scored
        .iter()
        .map(|((measurand, author), loss)| format!("{measurand} by {author}: {loss}\n"))
        .collect();
    ingest.put("losses.txt", detail.as_bytes())?;
    Ok((
        i32::from(!ok) * 8,
        format!(
            "{{\"ok\":{ok},\"read_as_printed\":{found},\"settled\":{},\"scored_as_worked_out\":{right},\"first_filing_counts\":{first},\"correction_is_in_the_mirror\":{corrected}}}\n",
            scored.len()
        ),
        if ok { String::new() } else { detail },
    ))
}

/// A refused registration, which must leave the ledger empty.
fn refused_and_empty(ingest: &Ingest, witnessed: (i64, i64), at_us: i64) -> Result<Output, String> {
    let mut bench = Bench::new(ingest)?;
    let refused = match bench.register(ingest, witnessed, at_us) {
        Ok(_) => return Ok((0, "{\"ok\":true}\n".to_owned(), String::new())),
        Err(refused) => refused,
    };
    match bench.ledger.held()? {
        0 => Ok(refused.answer()),
        held => Err(format!("a refused batch left {held} registrations")),
    }
}

fn negative(phase: &str, ingest: &Ingest) -> Result<Output, String> {
    let anchored = |figures| -> Result<Vec<u8>, String> {
        let (mirror, ..) = kept(ingest, BEFORE)?;
        let info_anchor = Ledger::new(&mirror)?.head.to_anchor_ref().map_err(err)?;
        Ok(plan(FOURTH_QUARTER, info_anchor, figures))
    };
    let instead = |at: usize, row: JsonValue| {
        let mut rows = rows();
        rows[at] = row;
        anchored(rows)
    };
    let revenue = &FIGURES[0];
    let services = &FIGURES[3];
    match phase {
        "kpi-neg-unpublished" => outcome(ingest, BEFORE),
        "kpi-neg-published" => Ok(freeze(ingest, AFTER, &anchored(rows())?)?.0),
        "kpi-neg-baseline" => {
            // The 2025 quarter is stated on the 2025 base, and restated only with the release itself.
            let seasonal = row(services, 2026, &Reference::ALL, &services.quantiles);
            Ok(freeze(ingest, BEFORE, &instead(3, seasonal)?)?.0)
        }
        "kpi-neg-splice" => {
            let old = row(services, 2025, available(services), &services.quantiles);
            Ok(freeze(ingest, BEFORE, &instead(3, old)?)?.0)
        }
        "kpi-neg-point" => {
            let point = row(revenue, 2026, available(revenue), &["1085"; 7]);
            Ok(freeze(ingest, BEFORE, &instead(0, point)?)?.0)
        }
        // The same releases in a world that is no test.
        "kpi-neg-shadow" => {
            let sim = String::from_utf8(anchored(rows())?).map_err(err)?;
            let shadow = sim.replace("\"world\":\"sim\"", "\"world\":\"shadow\"");
            if shadow == sim {
                return Err("the plan names no Sim world".to_owned());
            }
            Ok(freeze(ingest, BEFORE, shadow.as_bytes())?.0)
        }
        "kpi-neg-late" => {
            let day = CUTOFF_US + 41 * DAY_US;
            refused_and_empty(ingest, (day, day + HOUR_US), day + 2 * HOUR_US)
        }
        // The clock says an hour before the quarter ends. The witness cannot tell.
        "kpi-neg-overlap" => refused_and_empty(
            ingest,
            (CUTOFF_US - 2 * HOUR_US, CUTOFF_US + 2 * HOUR_US),
            CUTOFF_US - HOUR_US,
        ),
        "kpi-neg-edit" => {
            let mut bench = Bench::new(ingest)?;
            let (committed, _) = bench.in_time(ingest)?;
            let mut quantiles = revenue.quantiles;
            quantiles[3] = "1082.5";
            let changed = instead(0, row(revenue, 2026, available(revenue), &quantiles))?;
            let changed = Bench::of(ingest, &changed)?.vector;
            let bound = committed[0].witness.clone().ok_or("no witness")?;
            match bench
                .ledger
                .register(&changed, &bound, MADE_US + 4 * HOUR_US)
            {
                Ok(_) => Ok((0, "{\"ok\":true}\n".to_owned(), String::new())),
                Err(refused) if bench.ledger.held()? == committed.len() => Ok(refused.answer()),
                Err(_) => Err("a refused change was written".to_owned()),
            }
        }
        "kpi-neg-pooled" => {
            let mut bench = Bench::new(ingest)?;
            let (committed, _) = bench.in_time(ingest)?;
            // Dollars and services of one author in one lane.
            let own: Vec<_> = committed
                .iter()
                .filter(|one| one.record.author.kind == PrincipalKind::Agent)
                .map(|one| one.forecast_id.clone())
                .collect();
            let lane = Section10Lane::IssuerKpiSciCarriage;
            let scored = bench.ledger.registry.score_lane_author(
                &TapeRegistry::new(WorldKind::Sim),
                &[own[0].clone(), own[3].clone()],
                noon(RELEASES[KNOWN].of.filed)?,
                StalenessMonitor::new(lane.default_max_age()).map_err(err)?,
                &mut NoopTraceSink,
            );
            Ok(match scored {
                Ok(_) => (0, "{\"ok\":true}\n".to_owned(), String::new()),
                Err(refusal) => Refused(Some(refusal.code()), refusal.to_string()).answer(),
            })
        }
        "kpi-neg-second" => {
            let rows = String::from_utf8(read(&ingest.path("outcome.csv"))?).map_err(err)?;
            let corrected = rows.replace(",1082500000,", ",1083500000,");
            if corrected == rows {
                return Err("the outcome has no 1,082.5".to_owned());
            }
            let mut bench = Bench::new(ingest)?;
            let (committed, _) = bench.in_time(ingest)?;
            settle(&mut bench, &committed, &RELEASES[KNOWN], &rows).map_err(|refused| refused.1)?;
            Ok(
                match settle(&mut bench, &committed, &RELEASES[KNOWN + 1], &corrected) {
                    Ok(_) => (0, "{\"ok\":true}\n".to_owned(), String::new()),
                    Err(refused) => refused.answer(),
                },
            )
        }
        other => Err(format!("phase '{other}' is listed but does nothing")),
    }
}

pub(super) fn run(phase: &str, main: &Ingest, repo_root: &Path) -> Result<Output, String> {
    let ingest = Ingest {
        binary: main.binary.clone(),
        dir: main.dir.join("kpi"),
    };
    match phase {
        "kpi-releases" => check_releases(&ingest, repo_root).map(verdict),
        "kpi-freeze" => check_freeze(&ingest),
        "kpi-register" => check_register(&ingest).map(verdict),
        "kpi-settle" => check_settle(&ingest, repo_root),
        _ => negative(phase, &ingest),
    }
}

/// The folder of a store that takes templates.
fn partition(root: &Path) -> Result<PathBuf, String> {
    let mut pending = vec![root.to_path_buf()];
    while let Some(folder) = pending.pop() {
        if folder.join("forecast-templates").is_dir() {
            return Ok(folder);
        }
        for entry in fs::read_dir(&folder).map_err(err)? {
            let path = entry.map_err(err)?.path();
            if path.is_dir() {
                pending.push(path);
            }
        }
    }
    Err(format!("no store below {}", root.display()))
}

/// Take a batch through the compiled `fdcare forecast register`, which reads the machine's clock. Its
/// quarter is far ahead, so that the clock is always in time.
pub(crate) fn live(
    sandbox: &Path,
    store: &Path,
    fdcare: impl Fn(&[&str]) -> Result<Output, String>,
) -> Result<Output, String> {
    let ingest = Ingest {
        // Nothing here reads a filing.
        binary: PathBuf::new(),
        dir: sandbox.join(super::DIR).join("kpi"),
    };
    let (mirror, ..) = kept(&ingest, BEFORE)?;
    let info_anchor = Ledger::new(&mirror)?.head.to_anchor_ref().map_err(err)?;
    let figures = FIGURES
        .iter()
        .filter(|figure| !figure.comparable)
        .map(|figure| row(figure, 2099, &[Reference::Persistence], &figure.quantiles))
        .collect();
    let plan = plan(
        ("2099-Q4", 2099, "2100-01-01T00:00:00Z"),
        info_anchor,
        figures,
    );
    let (frozen, folder) = freeze(&ingest, BEFORE, &plan)?;
    if frozen.0 != 0 {
        return Ok(frozen);
    }
    let partition = partition(store)?;
    for (name, bytes) in tree(&folder)? {
        if name.starts_with("forecast-") {
            let to = partition.join(name);
            fs::create_dir_all(to.parent().unwrap_or(&partition)).map_err(err)?;
            fs::write(to, bytes).map_err(err)?;
        }
    }
    let calls = fs::read_to_string(folder.join("registrations.jsonl")).map_err(err)?;
    let calls = calls
        .lines()
        .map(|line| {
            let call = parse_json(line).map_err(err)?;
            let of = |name: &str| text(&call, name);
            Ok([
                "forecast".to_owned(),
                "register".to_owned(),
                "--template".to_owned(),
                of("template")?,
                "--question".to_owned(),
                of("question")?,
                "--dist".to_owned(),
                folder.join(of("dist")?).to_string_lossy().into_owned(),
                "--rule".to_owned(),
                of("rule")?,
                "--baseline".to_owned(),
                of("baseline")?,
            ])
        })
        .collect::<Result<Vec<_>, String>>()?;
    let call = |arguments: &[String; 12]| fdcare(&arguments.each_ref().map(String::as_str));
    let field = |answer: &str, name: &str| -> Result<JsonValue, String> {
        let json = parse_json(answer.trim()).map_err(err)?;
        ["data", "registration", name]
            .into_iter()
            .try_fold(&json, |at, key| at.as_object()?.get(key))
            .cloned()
            .ok_or_else(|| format!("the answer has no {name}: {answer}"))
    };
    // A forecast whose reference is not there yet.
    let last = calls.last().ok_or("the batch is empty")?;
    let (alone, answer, _) = call(last)?;
    let alone = alone == 3 && answer.contains("FDCARE-REF-222");
    let mut digests = BTreeSet::new();
    let mut eligible = 0;
    let mut answers = Vec::new();
    for arguments in &calls {
        let (exit, answer, stderr) = call(arguments)?;
        if exit != 0 {
            return Err(format!(
                "fdcare forecast register exited {exit}: {answer} {stderr}"
            ));
        }
        digests.insert(
            field(&answer, "record_digest")?
                .as_str()
                .ok_or("a digest is a string")?
                .to_owned(),
        );
        if field(&answer, "eligible_at_registration")?.as_bool() == Some(true) {
            eligible += 1;
        }
        answers.push(answer);
    }
    let mut same = 0;
    for (arguments, answer) in calls.iter().zip(&answers) {
        same += usize::from(call(arguments)?.1 == *answer);
    }
    let ok = alone && [digests.len(), eligible, same] == [4; 3];
    Ok(verdict((
        ok,
        format!(
            "{{\"ok\":{ok},\"refused_without_its_reference\":{alone},\"registered\":{},\"eligible\":{eligible},\"same_answer_again\":{same}}}\n",
            digests.len()
        ),
    )))
}

/// `e2e:kpi-register`.
#[must_use]
pub fn e2e_script() -> Script {
    let run = |name: &str, fixture: &str, phase: &str, paths: &[(&str, JsonValue)]| {
        let expect = paths
            .iter()
            .try_fold(Expect::ok(), |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("KPI expectation");
        Step::new(
            name,
            vec!["xtask".into(), fixture.into(), phase.into()],
            expect,
        )
    };
    let step = |phase: &str, paths: &[(&str, JsonValue)]| run(phase, "sci-fixture", phase, paths);
    let refuse = |phase: &str, exit: i32, code: u16| {
        let mut step = step(phase, &[]);
        step.expect = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code));
        step
    };
    let yes = || JsonValue::Bool(true);
    let all = FIGURES.len() + REFERENCES;
    let store = "forecast-register-fixture";
    Script {
        name: "kpi-register".to_owned(),
        description: "The next quarter of one operator, forecast from four synthetic releases read by fdcare-ingest: five figures with seven references are frozen, witnessed by the local stand-in, registered once and settled by the first release of the quarter at the scores worked out beforehand, and a batch goes through fdcare forecast register. A late, overlapping, changed, pooled, spliced or pointlike forecast is refused, and so are a missing reference, a second release and these made-up filings in a Shadow world. The clause itself waits for real filings and an independent witness".to_owned(),
        world_id: "sim-kpi-register-001".to_owned(),
        seed: 42,
        steps: vec![
            step(
                "kpi-releases",
                &[
                    ("/ok", yes()),
                    ("/releases", int(4)),
                    ("/figures", int(48)),
                    ("/read_as_printed", int(48)),
                    ("/amounts_in_templates", int(0)),
                    ("/series", int(10)),
                ],
            ),
            step(
                "kpi-freeze",
                &[
                    ("/ok", yes()),
                    ("/figures", int(5)),
                    ("/forecasts", int(all)),
                    ("/resolvers", int(5)),
                    ("/byte_identical", yes()),
                ],
            ),
            step(
                "kpi-register",
                &[
                    ("/ok", yes()),
                    ("/registered", int(all)),
                    ("/eligible", int(all)),
                    ("/witness", s("SimWitness")),
                    ("/at_a_gate", int(239)),
                    ("/registered_again/same", yes()),
                    ("/registered_again/held", int(all)),
                ],
            ),
            run("kpi-store", store, "seed", &[("/ok", yes())]),
            run(
                "kpi-live",
                store,
                "kpi-vector",
                &[
                    ("/ok", yes()),
                    ("/refused_without_its_reference", yes()),
                    ("/registered", int(4)),
                    ("/eligible", int(4)),
                    ("/same_answer_again", int(4)),
                ],
            ),
            refuse("kpi-neg-unpublished", 3, 250),
            step(
                "kpi-settle",
                &[
                    ("/ok", yes()),
                    ("/read_as_printed", int(24)),
                    ("/settled", int(all)),
                    ("/scored_as_worked_out", int(all)),
                    ("/first_filing_counts", yes()),
                    ("/correction_is_in_the_mirror", yes()),
                ],
            ),
            refuse("kpi-neg-published", 3, 221),
            refuse("kpi-neg-baseline", 3, 222),
            refuse("kpi-neg-splice", 3, 261),
            refuse("kpi-neg-point", 3, 228),
            refuse("kpi-neg-late", 3, 221),
            refuse("kpi-neg-overlap", 3, 225),
            refuse("kpi-neg-edit", 6, 230),
            refuse("kpi-neg-pooled", 3, 226),
            refuse("kpi-neg-second", 6, 230),
            refuse("kpi-neg-shadow", 7, 308),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor() -> AnchorRef {
        AnchorRef::from_digest(Digest32::blake3(b"anchor"))
    }

    fn written() -> String {
        String::from_utf8(plan(FOURTH_QUARTER, anchor(), rows())).expect("text")
    }

    #[test]
    fn a_plan_reads_back_as_it_was_written() {
        let batch = batch(written().as_bytes()).expect("plan");
        assert_eq!(batch.id, "SCI-2026-Q4");
        assert_eq!(batch.info_anchor, anchor());
        assert_eq!(batch.plan.release_not_before.as_micros(), CUTOFF_US);
        assert_eq!(batch.plan.registered_at.as_micros(), MADE_US);
        assert_eq!(batch.plan.asked.len(), FIGURES.len());
        let rate = &batch.plan.asked[4];
        assert_eq!(rate.unit, Unit::Percent);
        assert_eq!(rate.comparable_base_year, Some(2026));
        let ForecastDistribution::Quantiles { pairs } = &rate.prediction else {
            panic!("{rate:?}")
        };
        assert_eq!(pairs[0], (250, 57_600_000));
        assert_eq!(pairs[3], (5_000, 58_500_000));
        let references: usize = batch
            .plan
            .asked
            .iter()
            .map(|asked| asked.references.len())
            .sum();
        assert_eq!(references, REFERENCES);
        assert_eq!(expected().len(), FIGURES.len() + REFERENCES);
    }

    #[test]
    fn a_plan_with_anything_else_in_it_is_refused() {
        let plan = written();
        for (from, to) in [
            ("\"agent\"", "\"author\""),
            ("fdcare.kpi-plan/1", "fdcare.kpi-plan/2"),
            ("\"2026-Q4\"", "\"2026-4\""),
            ("\"sim\"", "\"real\""),
            ("\"persistence\"", "\"climatology\""),
            ("\"57.6\",", ""),
            ("\"57.6\"", "\"57,6\""),
            ("\"57.6\"", "57"),
            ("\"percent\"", "\"per cent\""),
            (
                "\"comparable_base_year\":2026",
                "\"comparable_base_year\":70000",
            ),
            ("{\"agent\"", "{\"note\":\"\",\"agent\""),
        ] {
            let edited = plan.replace(from, to);
            assert_ne!(edited, plan, "{from}");
            assert!(batch(edited.as_bytes()).is_err(), "{from} -> {to}");
        }
    }

    #[test]
    fn the_command_wants_every_option_once_and_no_other() {
        let run = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
            execute_subcommand(&args)
        };
        let all = [
            "freeze",
            "--mirror",
            "absent",
            "--mirror-digest",
            "00",
            "--plan",
            "absent",
            "--out",
            "absent",
        ];
        for bad in [
            &[][..],
            &["check"],
            &all[..7],
            &all[..8],
            &[&all[..], &["--out", "x"]].concat(),
            &[&all[..], &["--release", "x"]].concat(),
        ] {
            assert_eq!(run(bad).0, 2, "{bad:?}");
        }
        assert_eq!(run(&["--help"]).0, 0);
        // Complete, but there is no such file.
        let (exit, _, stderr) = run(&all);
        assert!(exit == 5 && stderr.contains("absent"), "{exit}: {stderr}");
    }

    #[test]
    fn a_release_prints_each_figure_once_and_its_template_none() {
        for release in &RELEASES {
            let cells = release.cells();
            let page = release::page_of(&release.tables(), &cells, None).expect("page");
            let template = String::from_utf8(release.template().expect("template")).expect("text");
            for cell in &cells {
                let shown = |end| page.matches(&format!(">{}{end}", cell.value)).count();
                assert_eq!(
                    shown('<') + shown('&'),
                    1,
                    "{} {}",
                    release.of.name,
                    cell.id
                );
                assert!(!template.contains(&cell.value), "{}", cell.id);
                Published::parse(&amount(&cell.value)).expect("an exact decimal");
            }
        }
    }

    #[test]
    fn every_release_states_a_whole_quarter_and_the_one_a_year_before() {
        let day = |text: &str| date(text).expect("date");
        let quarters: Vec<Vec<String>> = RELEASES
            .iter()
            .map(|release| {
                assert!(release.columns[0].end < release.of.filed);
                release.columns[..2]
                    .iter()
                    .map(|column| {
                        let start = day(column.start.expect("a period"));
                        Quarter::of(start, day(column.end))
                            .expect("a whole quarter")
                            .to_string()
                    })
                    .collect()
            })
            .collect();
        assert_eq!(
            quarters,
            [
                ["2025-Q4", "2024-Q4"],
                ["2026-Q1", "2025-Q1"],
                ["2026-Q2", "2025-Q2"],
                ["2026-Q3", "2025-Q3"],
                ["2026-Q4", "2025-Q4"],
                ["2026-Q4", "2025-Q4"],
            ]
        );
    }

    #[test]
    fn every_phase_is_a_step_of_the_scenario() {
        let steps: Vec<String> = e2e_script()
            .steps
            .into_iter()
            .map(|step| step.name)
            .filter(|name| !["kpi-store", "kpi-live"].contains(&name.as_str()))
            .collect();
        assert_eq!(steps, PHASES);
    }
}
