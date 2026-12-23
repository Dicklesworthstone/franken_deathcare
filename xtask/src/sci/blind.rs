//! `DECIDE-PUB-01` (BD-041): the blind test of the filing reader, fixed before its filing exists.
//!
//! SCI files its fourth-quarter release around February 2027. How much of it `edgar-locate` will read
//! correctly is unknown until then. A registration fixes the question, the cells asked for, the reader's
//! source and the rule, and is witnessed before the filing appears. After that the score is arithmetic.
//!
//! - `freeze` prints the registration this tree derives from a template.
//! - `check` derives it again and names every field that differs (`235`). It also looks through the captures
//!   for a page that may already hold the quarter's figures, and refuses a registration that was witnessed
//!   no earlier than that page or than the filing (`221`).
//! - `score` checks the same, then compares what the reader reported with the amounts a person keyed. A
//!   cell that is missing stays in the denominator, and a reader that found nothing scores zero.
//!
//! The reader is fixed by the digests of its source. `revision` only says where that source can be found.
//! The command takes the witness's time and the filing's as given. It does not verify a receipt.
//!
//! The real registration needs a template proven on a real SCI release, and a witness this repository
//! does not control. The scenario has neither: its page is synthetic and its witness is the local
//! stand-in, which shows the order of events and is no evidence to anyone else.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use fdcare_claim::envelope::parse_dc_instant_rfc3339;
use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::rights::issuer_mirror::Published;
use fdcare_core::rights::source_manifest::{CaptureStatus, SourceManifest};
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{
    AppendRequest, CellId, InMemoryFaultStore, LedgerReader, LedgerWriter, NoopTraceSink,
    RecordKind, RecordTime, RegistrationPayload,
};
use fdcare_ledger::witness::{
    BatchEligibility, CutoffSpec, NullWitnessTraceSink, RegistrationBatchCommitment,
    assess_batch_eligibility,
};

use super::gate::{self, NINE_MONTH_RELEASE, NINE_MONTHS};
use super::{Ingest, JsonValue, Output, err, int, object, options, release, s, text, verdict};
use crate::anchor;
use crate::e2e::{Expect, RefusalCode, Script, Step, parse_json};

pub(super) const PHASES: [&str; 7] = [
    "blind-freeze",
    "blind-score",
    "blind-replay",
    "blind-neg-late",
    "blind-neg-reader",
    "blind-neg-rule",
    "blind-neg-cells",
];
const USAGE: &str = "Usage: xtask decide-pub-01 freeze --template FILE --revision SHA
       xtask decide-pub-01 check  --template FILE --registration FILE --pin BLAKE3 --witnessed TIME [--filed TIME] [--captures DIR]
       xtask decide-pub-01 score  --template FILE --registration FILE --pin BLAKE3 --witnessed TIME --filed TIME --read FILE --reference FILE [--captures DIR]
       --witnessed is the latest time the witness allows, --filed the time EDGAR accepted the filing (both RFC 3339, UTC),
       --read what edgar-locate printed to standard error, --reference one JSON line per cell with id, value and unit,
       and --captures a folder with captures besides data/snapshots\n";

const SCHEMA: &str = "fdcare.decide-pub/1";
/// The source files that decide what a cell reads as.
const READER: [&str; 3] = [
    "closures/ingest/src/edgar.rs",
    "closures/ingest/src/edgar/locate.rs",
    "closures/ingest/src/edgar/reproduce.rs",
];
/// Below four cells in five, `KILL-DATA-2` (§32.9).
const KEPT: (usize, usize) = (4, 5);
/// 2027-01-01T00:00:00Z. No page from before the quarter was over can hold its results.
const QUARTER_OVER_US: i64 = 1_798_761_600_000_000;
/// The scenario's witness accepts the registration on 2026-12-30.
const WITNESSED_US: i64 = QUARTER_OVER_US - 2 * DAY_US;
const DAY_US: i64 = 86_400_000_000;
const MANIFEST_BYTES: u64 = 64 * 1024;

/// A refusal, or without a code a fault in the inputs.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Refused(pub Option<u16>, pub String);

impl From<String> for Refused {
    fn from(detail: String) -> Self {
        Self(None, detail)
    }
}

impl Refused {
    pub(super) fn answer(&self) -> Output {
        let Self(Some(code), detail) = self else {
            return (5, String::new(), format!("{}\n", self.1));
        };
        let catalog = RefusalCatalog::embedded_m0();
        let exit = catalog.exit_for_code(*code).map_or(8, |exit| exit.as_i32());
        let entry = catalog.get_active(*code);
        let line = object([
            ("ok", JsonValue::Bool(false)),
            ("refusal_code", s(&format!("FDCARE-REF-{code:03}"))),
            (
                "refusal_name",
                entry.map_or(JsonValue::Null, |entry| s(&entry.name)),
            ),
            ("exit_code", JsonValue::Int(i128::from(exit))),
            (
                "refusal_fix",
                entry.map_or(JsonValue::Null, |entry| s(&entry.fix_hint)),
            ),
            ("detail", s(detail)),
        ]);
        (
            exit,
            format!("{}\n", line.to_canonical_json()),
            String::new(),
        )
    }
}

/// The template's cells and their units.
fn asked(template: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let template = parse_json(std::str::from_utf8(template).map_err(err)?).map_err(err)?;
    if text(&template, "schema")? != "fdcare.edgar-cell-template/1" {
        return Err("this is not a cell template".to_owned());
    }
    let mut cells = BTreeMap::new();
    let rows = template.as_object().and_then(|fields| fields.get("cells"));
    for row in rows.and_then(JsonValue::as_array).unwrap_or_default() {
        if cells.insert(text(row, "id")?, text(row, "unit")?).is_some() {
            return Err("the template names a cell twice".to_owned());
        }
    }
    if cells.is_empty() {
        return Err("a template without cells has nothing to score".to_owned());
    }
    Ok(cells)
}

/// The registration, complete, as this tree would write it now.
fn registration(root: &Path, template: &[u8], revision: &str) -> Result<JsonValue, String> {
    let reader = READER
        .iter()
        .map(|path| {
            let source = fs::read(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
            Ok(object([
                ("path", s(path)),
                ("blake3", s(&Digest32::blake3(&source).to_hex())),
            ]))
        })
        .collect::<Result<_, String>>()?;
    let outcomes = Outcome::ALL.iter().map(|outcome| s(outcome.as_str()));
    Ok(object([
        ("schema", s(SCHEMA)),
        ("id", s("DECIDE-PUB-01")),
        (
            "question",
            s(
                "Which share of the template's cells does edgar-locate read correctly from SCI's EX-99.1 for the fourth quarter of 2026?",
            ),
        ),
        ("issuer_cik", int(89_089)),
        ("quarter_end", s("2026-12-31")),
        ("template", s(&Digest32::blake3(template).to_hex())),
        ("cells", int(asked(template)?.len())),
        ("reader", JsonValue::Array(reader)),
        ("revision", s(revision)),
        (
            "reference",
            s(
                "One person keys every cell's amount and unit from the filing before seeing what the reader printed.",
            ),
        ),
        ("outcomes", JsonValue::Array(outcomes.collect())),
        (
            "rule",
            object([
                ("correct_at_least", int(KEPT.0)),
                ("of", int(KEPT.1)),
                (
                    "below",
                    s("KILL-DATA-2: quarterly figures are keyed by hand"),
                ),
                ("at_or_above", s("the reader is kept")),
                ("missing_cells", s("stay in the denominator")),
            ]),
        ),
    ]))
}

/// The registration is the pinned one, and this tree would still write the same.
fn unchanged(
    root: &Path,
    registered: &[u8],
    pin: Digest32,
    template: &[u8],
) -> Result<(), Refused> {
    if Digest32::blake3(registered) != pin {
        return Err(Refused(
            Some(235),
            "the registration is not the pinned one".to_owned(),
        ));
    }
    let was = parse_json(std::str::from_utf8(registered).map_err(err)?).map_err(err)?;
    let now = registration(root, template, &text(&was, "revision")?)?;
    let (Some(was), Some(now)) = (was.as_object(), now.as_object()) else {
        return Err("the registration is not an object".to_owned().into());
    };
    let keys: BTreeSet<&String> = was.keys().chain(now.keys()).collect();
    let differs: Vec<&str> = keys
        .into_iter()
        .filter(|key| was.get(*key) != now.get(*key))
        .map(String::as_str)
        .collect();
    if differs.is_empty() {
        Ok(())
    } else {
        Err(Refused(
            Some(235),
            format!("changed since the registration: {}", differs.join(", ")),
        ))
    }
}

/// Whether a capture may hold the quarter's results: anything from EDGAR after the quarter, unless its
/// address is of a filing numbered in an earlier year. A page someone saved by hand has no address.
fn may_hold_the_quarter(manifest: &SourceManifest) -> bool {
    let earlier_filing = match &manifest.capture_status {
        CaptureStatus::Captured { url, .. } => url
            .split('/')
            .find(|part| part.len() == 18 && part.bytes().all(|b| b.is_ascii_digit()))
            .is_some_and(|accession| !("27".."90").contains(&&accession[10..12])),
        CaptureStatus::OperatorProvided { .. } => false,
        _ => return false,
    };
    manifest.source_id == "7.02"
        && manifest.fetched.as_micros() >= QUARTER_OVER_US
        && !earlier_filing
}

/// The earliest such capture in a folder of captures, whatever its layout. An EDGAR manifest that cannot
/// be read may be the one that matters, so it stops the search.
fn first_capture(captures: &Path) -> Result<Option<i64>, String> {
    let mut first: Option<i64> = None;
    let mut pending = vec![captures.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(err)?;
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|end| end == "jsonl")
                || entry.metadata().map_err(err)?.len() <= MANIFEST_BYTES
            {
                let bytes = fs::read(&path).map_err(err)?;
                for line in String::from_utf8_lossy(&bytes).lines().filter(|line| {
                    line.contains("\"schema\":\"fdcare.vintage/")
                        && line.contains("\"source_id\":\"7.02\"")
                }) {
                    let manifest = SourceManifest::from_json_line(line)
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    if may_hold_the_quarter(&manifest) {
                        let seen = manifest.fetched.as_micros();
                        first = Some(first.map_or(seen, |first| first.min(seen)));
                    }
                }
            }
        }
    }
    Ok(first)
}

/// The registration was witnessed before anyone could have seen the figures.
fn in_time(witnessed: i64, filed: Option<i64>, captured: Option<i64>) -> Result<(), Refused> {
    match filed.into_iter().chain(captured).min() {
        Some(seen) if witnessed >= seen => Err(Refused(
            Some(221),
            format!(
                "witnessed at {witnessed} and the figures were out at {seen} (microseconds, UTC)"
            ),
        )),
        _ => Ok(()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Outcome {
    Correct,
    Missing,
    Sign,
    Unit,
    /// The amount of another cell.
    RowShift,
    Value,
}

impl Outcome {
    const ALL: [Self; 6] = [
        Self::Correct,
        Self::Missing,
        Self::Sign,
        Self::Unit,
        Self::RowShift,
        Self::Value,
    ];

    const fn as_str(self) -> &'static str {
        match self {
            Self::Correct => "correct",
            Self::Missing => "missing",
            Self::Sign => "sign",
            Self::Unit => "unit",
            Self::RowShift => "row_shift",
            Self::Value => "value",
        }
    }
}

type Figure = (Published, String);

/// Two amounts on one scale. `3307` and `3307.0` are the same amount.
fn aligned(a: Published, b: Published) -> Option<(i128, i128)> {
    let scaled = |x: Published, places: u8| {
        x.coefficient()
            .checked_mul(10_i128.checked_pow(places.into())?)
    };
    Some((scaled(a, b.places())?, scaled(b, a.places())?))
}

fn same(a: Published, b: Published) -> bool {
    aligned(a, b).is_some_and(|(a, b)| a == b)
}

fn outcome(
    id: &str,
    read: Option<&Figure>,
    reference: &BTreeMap<String, Option<Figure>>,
) -> Outcome {
    let (Some((value, unit)), Some(Some((wanted, wanted_unit)))) = (read, reference.get(id)) else {
        return Outcome::Missing;
    };
    let elsewhere = || {
        reference
            .iter()
            .filter(|(other, _)| *other != id)
            .filter_map(|(_, figure)| figure.as_ref())
            .any(|(other, other_unit)| other_unit == unit && same(*value, *other))
    };
    if unit != wanted_unit {
        Outcome::Unit
    } else if same(*value, *wanted) {
        Outcome::Correct
    } else if aligned(*value, *wanted).is_some_and(|(value, wanted)| value == -wanted) {
        Outcome::Sign
    } else if elsewhere() {
        Outcome::RowShift
    } else {
        Outcome::Value
    }
}

/// Whether the reader is kept, by whole numbers alone.
fn kept(correct: usize, cells: usize) -> Result<bool, String> {
    if cells == 0 || correct > cells {
        return Err(format!("{correct} of {cells} is not a share"));
    }
    Ok(correct * KEPT.1 >= cells * KEPT.0)
}

fn figure(line: &JsonValue) -> Result<Figure, String> {
    Ok((
        Published::parse(&text(line, "value")?).map_err(err)?,
        text(line, "unit")?,
    ))
}

/// Lines of `{"id":…}`, each about one cell of the template. The reader also prints what it left out of
/// the sums and, when it found no cell, its refusal. Neither is about a cell.
fn by_cell<T>(
    lines: &str,
    asked: &BTreeMap<String, String>,
    mut read: impl FnMut(&JsonValue) -> Result<Option<T>, String>,
) -> Result<BTreeMap<String, Option<T>>, String> {
    let mut out = BTreeMap::new();
    for line in lines.lines().filter(|line| !line.trim().is_empty()) {
        let line = parse_json(line).map_err(err)?;
        let field = |name: &str| line.as_object().and_then(|fields| fields.get(name));
        if field("refusal_code").is_some()
            || field("record").is_some_and(|record| record.as_str() != Some("cell"))
        {
            continue;
        }
        let id = text(&line, "id")?;
        if !asked.contains_key(&id) || out.contains_key(&id) {
            return Err(format!(
                "{id} is not a cell of the template, or is there twice"
            ));
        }
        let figure = read(&line).map_err(|e| format!("{id}: {e}"))?;
        out.insert(id, figure);
    }
    Ok(out)
}

/// Every cell's outcome, one line each, and the decision.
fn score(
    template: &[u8],
    read: &str,
    reference: &str,
) -> Result<(BTreeMap<String, Outcome>, String), String> {
    let asked = asked(template)?;
    let read = by_cell(read, &asked, |line| {
        let found = text(line, "status")? == "found";
        found.then(|| figure(line)).transpose()
    })?;
    let reference = by_cell(reference, &asked, |line| {
        let value = line.as_object().and_then(|fields| fields.get("value"));
        let printed = value.is_some_and(|value| *value != JsonValue::Null);
        printed.then(|| figure(line)).transpose()
    })?;
    if let Some(id) = asked.keys().find(|id| !reference.contains_key(*id)) {
        return Err(format!("nobody keyed {id}"));
    }
    let outcomes: BTreeMap<String, Outcome> = asked
        .keys()
        .map(|id| {
            let found = read.get(id).and_then(Option::as_ref);
            (id.clone(), outcome(id, found, &reference))
        })
        .collect();
    let correct = outcomes
        .values()
        .filter(|outcome| **outcome == Outcome::Correct)
        .count();
    let kept = kept(correct, outcomes.len())?;
    let mut lines = String::new();
    for (id, outcome) in &outcomes {
        let line = object([
            ("record", s("cell")),
            ("id", s(id)),
            ("outcome", s(outcome.as_str())),
        ]);
        lines += &format!("{}\n", line.to_canonical_json());
    }
    let summary = object([
        ("record", s("decide-pub-01")),
        ("correct", int(correct)),
        ("cells", int(outcomes.len())),
        ("four_fifths_reached", JsonValue::Bool(kept)),
        (
            "decision",
            s(if kept { "keep-reader" } else { "KILL-DATA-2" }),
        ),
    ]);
    lines += &format!("{}\n", summary.to_canonical_json());
    Ok((outcomes, lines))
}

fn time(raw: &str) -> Result<i64, String> {
    parse_dc_instant_rfc3339(raw, "decide-pub-01")
        .map(DcInstant::as_micros)
        .map_err(err)
}

fn command(verb: &str, options: &BTreeMap<&str, &str>, root: &Path) -> Result<Output, Refused> {
    let read = |name: &str| {
        let path = options[name];
        fs::read(path).map_err(|e| format!("{path}: {e}"))
    };
    let words = |name: &str| read(name).and_then(|bytes| String::from_utf8(bytes).map_err(err));
    let template = read("--template")?;
    if verb == "freeze" {
        let registration = registration(root, &template, options["--revision"])?;
        return Ok((0, registration.to_canonical_json(), String::new()));
    }
    let pin = Digest32::from_hex(options["--pin"]).map_err(err)?;
    unchanged(root, &read("--registration")?, pin, &template)?;
    let filed = options.get("--filed").map(|raw| time(raw)).transpose()?;
    let mut captured = first_capture(&root.join("data/snapshots"))?;
    if let Some(more) = options.get("--captures") {
        captured = captured
            .into_iter()
            .chain(first_capture(Path::new(more))?)
            .min();
    }
    in_time(time(options["--witnessed"])?, filed, captured)?;
    if verb == "score" {
        let (_, lines) = score(&template, &words("--read")?, &words("--reference")?)?;
        return Ok((0, lines, String::new()));
    }
    let answer = object([
        ("ok", JsonValue::Bool(true)),
        ("cells", int(asked(&template)?.len())),
        ("registration", s(&pin.to_hex())),
        ("filed", JsonValue::Bool(filed.is_some())),
    ]);
    Ok((
        0,
        format!("{}\n", answer.to_canonical_json()),
        String::new(),
    ))
}

/// `xtask decide-pub-01 <freeze|check|score>`.
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let (required, optional): (&[&str], &[&str]) = match args.first().map(String::as_str) {
        Some("freeze") => (&["--template", "--revision"], &[]),
        Some("check") => (
            &["--template", "--registration", "--pin", "--witnessed"],
            &["--filed", "--captures"],
        ),
        Some("score") => (
            &[
                "--template",
                "--registration",
                "--pin",
                "--witnessed",
                "--filed",
                "--read",
                "--reference",
            ],
            &["--captures"],
        ),
        Some("-h" | "--help") => return (0, USAGE.to_owned(), String::new()),
        _ => return (2, String::new(), USAGE.to_owned()),
    };
    match options(&args[1..], required, optional) {
        Some(options) => {
            command(&args[0], &options, repo_root).unwrap_or_else(|refused| refused.answer())
        }
        None => (2, String::new(), USAGE.to_owned()),
    }
}

struct Witnessed {
    /// The latest time the stand-in allows.
    accepted: i64,
    /// What a gate answers to the registration without a receipt, and with the stand-in's.
    without: u16,
    stand_in: u16,
}

/// Record the registration in a ledger and have the local stand-in witness it.
fn witness(dir: &Path, registered: &[u8]) -> Result<Witnessed, String> {
    let world = WorldKind::Shadow;
    let pin = Digest32::blake3(registered);
    let mut store = InMemoryFaultStore::new(b"xtask-decide-pub-01");
    let mut sink = NoopTraceSink;
    let mut writer =
        LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut sink).map_err(err)?;
    let body = RegistrationPayload {
        forecast_id: "DECIDE-PUB-01".to_owned(),
        question_id: "DECIDE-PUB-01-Q4-2026".to_owned(),
        author_principal: "fixture".to_owned(),
        registered_at_us: WITNESSED_US - DAY_US,
        availability_cutoff_lo_us: QUARTER_OVER_US,
        prediction_digest: pin,
        amends_forecast_id: None,
    };
    let request = AppendRequest {
        world,
        kind: RecordKind::Registration,
        body_bytes: body.to_canonical_bytes().map_err(err)?,
        deps: Vec::new(),
        recorded: RecordTime::new(WITNESSED_US - DAY_US, "sim_virtual_clock", 0).map_err(err)?,
        metadata: MetadataContract::non_personal(),
        expected_seq: Some(0),
    };
    writer.append(&mut store, request, &mut sink).map_err(err)?;
    writer.close(&mut store).map_err(err)?;
    let head = LedgerReader::new(world)
        .snapshot_anchor(&mut store, &[CellId::Forecast], &mut sink)
        .map_err(err)?;
    let batch = RegistrationBatchCommitment {
        batch_id: "DECIDE-PUB-01".to_owned(),
        world,
        slot_digest: Digest32::blake3(b"SCI EX-99.1 for the fourth quarter of 2026"),
        baseline_digest: pin,
        info_anchor_ref: head.to_anchor_ref().map_err(err)?,
        distribution_digest: pin,
        resolver_digest: pin,
    };
    // A repeated run starts another repository: the same commit cannot be made twice in one.
    let work = (0..)
        .map(|run| dir.join(format!("witness-{run}")))
        .find(|work| !work.exists())
        .ok_or("no folder for the stand-in")?;
    let bare = work.join("remote.git");
    anchor::init_local_bare_repo(&bare)?;
    let key = anchor::sim_shim_verifier_key();
    let pushed = anchor::push_anchor_to_local_bare_standin(
        &bare,
        &work.join("local"),
        &batch,
        &head,
        WITNESSED_US - DAY_US,
        WITNESSED_US,
        &key,
        anchor::SIM_STANDIN_REMOTE_URI,
    )?;
    let assess = |receipt, stand_in: bool| {
        assess_batch_eligibility(
            &batch,
            CutoffSpec::Availability {
                lower_bound: Some(DcInstant::from_micros(QUARTER_OVER_US)),
            },
            None,
            receipt,
            Some(&head),
            &key,
            stand_in,
            &mut NullWitnessTraceSink,
        )
        .map(|assessment| assessment.eligibility)
        .map_err(err)
    };
    let refused = |receipt| match assess(receipt, false)? {
        BatchEligibility::Descriptive { refusal_code, .. } => Ok(refusal_code),
        other => Err(format!("this passed for an independent witness: {other:?}")),
    };
    match assess(Some(&pushed.receipt), true)? {
        BatchEligibility::Eligible { accepted, .. } => Ok(Witnessed {
            accepted: accepted.hi().as_micros(),
            without: refused(None)?,
            stand_in: refused(Some(&pushed.receipt))?,
        }),
        other => Err(format!(
            "the stand-in's receipt was not accepted: {other:?}"
        )),
    }
}

/// The reader's source, laid out below `root` as in the repository.
fn copy_of_the_reader(repo_root: &Path, root: &Path) -> Result<(), String> {
    for path in READER {
        let to = root.join(path);
        fs::create_dir_all(to.parent().ok_or("no parent")?).map_err(err)?;
        fs::write(to, fs::read(repo_root.join(path)).map_err(err)?).map_err(err)?;
    }
    Ok(())
}

/// The nine-month page stands in for the release nobody has. One of its lines has another name.
fn scores(ingest: &Ingest, repo_root: &Path) -> Result<(bool, String), String> {
    let cells = gate::printed(&NINE_MONTHS);
    let template = release::template(&NINE_MONTH_RELEASE, &cells)?;
    let reference: String = cells
        .iter()
        .map(|cell| {
            let line = object([
                ("id", s(cell.id)),
                ("value", s(&gate::plain(&cell.value))),
                ("unit", s(cell.unit)),
            ]);
            format!("{}\n", line.to_canonical_json())
        })
        .collect();
    let (_, (_, _, read)) = gate::locate(ingest, repo_root, Some("preneed-property"))?;
    let (outcomes, lines) = score(&template, &read, &reference)?;
    ingest.put("score.jsonl", lines.as_bytes())?;
    let missing: Vec<&str> = outcomes
        .iter()
        .filter(|(_, outcome)| **outcome != Outcome::Correct)
        .map(|(id, _)| id.as_str())
        .collect();
    // The same report cut short, so that exactly `n` cells were read.
    let decided = |n: usize| -> Result<bool, String> {
        let found: Vec<&str> = read
            .lines()
            .filter(|line| line.contains("\"found\""))
            .take(n)
            .collect();
        let (outcomes, lines) = score(&template, &found.join("\n"), &reference)?;
        let correct = outcomes.values().filter(|o| **o == Outcome::Correct);
        if correct.count() != n {
            return Err(format!("{n} cells were not read"));
        }
        Ok(lines.contains("keep-reader"))
    };
    let (sixteen, fifteen) = (decided(16)?, decided(15)?);
    let ok = missing == ["preneed-property"]
        && outcomes["preneed-property"] == Outcome::Missing
        && lines.contains("\"correct\":19")
        && lines.contains("keep-reader")
        && sixteen
        && !fifteen;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"cells\":{},\"correct\":{},\"missing\":\"{}\",\"sixteen_of_twenty_keeps\":{sixteen},\"fifteen_of_twenty_keeps\":{fifteen}}}\n",
            outcomes.len(),
            outcomes.len() - missing.len(),
            missing.join(",")
        ),
    ))
}

pub(super) fn run(phase: &str, main: &Ingest, repo_root: &Path) -> Result<Output, String> {
    let ingest = Ingest {
        binary: main.binary.clone(),
        dir: main.dir.join("blind"),
    };
    let template = release::template(&NINE_MONTH_RELEASE, &gate::printed(&NINE_MONTHS))?;
    let freeze = || -> Result<Vec<u8>, String> {
        Ok(registration(repo_root, &template, "synthetic")?
            .to_canonical_json()
            .into_bytes())
    };
    let kept = |name: &str| fs::read(ingest.dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let pin = || -> Result<Digest32, String> {
        let hex = String::from_utf8(kept("pin.txt")?).map_err(err)?;
        Digest32::from_hex(&hex).map_err(err)
    };
    let refused = |found: Result<(), Refused>| match found {
        Ok(()) => (0, "{\"ok\":true}\n".to_owned(), String::new()),
        Err(refused) => refused.answer(),
    };
    match phase {
        "blind-freeze" => {
            let registered = freeze()?;
            ingest.put("registration.json", &registered)?;
            ingest.put("pin.txt", Digest32::blake3(&registered).to_hex().as_bytes())?;
            let reopened = kept("registration.json")?;
            let witnessed = witness(&ingest.dir, &reopened)?;
            let checked = unchanged(repo_root, &reopened, pin()?, &template)
                .and_then(|()| Ok(first_capture(&repo_root.join("data/snapshots"))?))
                .and_then(|captured| in_time(witnessed.accepted, None, captured));
            if let Err(refused) = checked {
                return Ok(refused.answer());
            }
            let ok = witnessed.accepted == WITNESSED_US;
            Ok(verdict((
                ok,
                format!(
                    "{{\"ok\":{ok},\"cells\":{},\"registration\":\"{}\",\"witness\":\"SimWitness\",\"at_a_gate\":{{\"without_a_witness\":{},\"with_the_stand_in\":{}}}}}\n",
                    asked(&template)?.len(),
                    pin()?.to_hex(),
                    witnessed.without,
                    witnessed.stand_in
                ),
            )))
        }
        "blind-score" => scores(&ingest, repo_root).map(verdict),
        "blind-replay" => {
            let same = freeze()? == kept("registration.json")?;
            let before = kept("score.jsonl")?;
            scores(&ingest, repo_root)?;
            let scored = kept("score.jsonl")? == before;
            let ok = same && scored;
            Ok(verdict((
                ok,
                format!("{{\"ok\":{ok},\"registration\":{same},\"score\":{scored}}}\n"),
            )))
        }
        "blind-neg-late" => {
            // The release itself, captured the day before the registration was witnessed.
            let page = release::page(&gate::printed(&NINE_MONTHS), None)?;
            let mut manifest = super::capture(repo_root, &NINE_MONTH_RELEASE, page.as_bytes())?;
            let seen = QUARTER_OVER_US + 40 * DAY_US;
            manifest.fetched = DcInstant::from_micros(seen);
            // It says it was downloaded, as the release would. A test's own label would not count.
            manifest.capture_status = CaptureStatus::Captured {
                url: super::url(&NINE_MONTH_RELEASE).replace("000008908926", "000008908927"),
                http_status: 200,
                byte_len: page.len() as u64,
            };
            let captures = ingest.dir.join("late/7.02");
            fs::create_dir_all(&captures).map_err(err)?;
            fs::write(captures.join("q4.jsonl"), manifest.to_canonical_json()).map_err(err)?;
            let captured = first_capture(&captures)?;
            // The same capture is no obstacle to the registration witnessed in time.
            in_time(WITNESSED_US, None, captured).map_err(|refused| refused.1)?;
            Ok(refused(in_time(seen + DAY_US, None, captured)))
        }
        "blind-neg-reader" => {
            let root = ingest.dir.join("another-reader");
            copy_of_the_reader(repo_root, &root)?;
            unchanged(&root, &kept("registration.json")?, pin()?, &template)
                .map_err(|refused| refused.1)?;
            let path = root.join(READER[2]);
            let source = fs::read_to_string(&path).map_err(err)?;
            fs::write(path, source + "// one more line\n").map_err(err)?;
            Ok(refused(unchanged(
                &root,
                &kept("registration.json")?,
                pin()?,
                &template,
            )))
        }
        "blind-neg-rule" => {
            // Three fifths instead of four, under a pin of its own.
            let registered = String::from_utf8(kept("registration.json")?).map_err(err)?;
            let easier = registered.replace("\"correct_at_least\":4", "\"correct_at_least\":3");
            if easier == registered {
                return Err("the registration states no threshold".to_owned());
            }
            let easier = easier.into_bytes();
            let pin = Digest32::blake3(&easier);
            Ok(refused(unchanged(repo_root, &easier, pin, &template)))
        }
        "blind-neg-cells" => {
            let fewer = release::template(&NINE_MONTH_RELEASE, &gate::printed(&NINE_MONTHS[..19]))?;
            Ok(refused(unchanged(
                repo_root,
                &kept("registration.json")?,
                pin()?,
                &fewer,
            )))
        }
        other => Err(format!("phase '{other}' is listed but does nothing")),
    }
}

/// `e2e:decide-pub-01`.
#[must_use]
pub fn e2e_script() -> Script {
    let step = |phase: &str, paths: &[(&str, JsonValue)]| {
        let expect = paths
            .iter()
            .try_fold(Expect::ok(), |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("DECIDE-PUB-01 expectation");
        Step::new(
            phase,
            vec!["xtask".into(), "sci-fixture".into(), phase.into()],
            expect,
        )
    };
    let refuse = |phase: &str, exit: i32, code: u16| {
        let mut step = step(phase, &[]);
        step.expect = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code));
        step
    };
    let yes = || JsonValue::Bool(true);
    let no = || JsonValue::Bool(false);
    Script {
        name: "decide-pub-01".to_owned(),
        description: "The blind test of the filing reader, on a synthetic page: a registration that re-derives from this tree, witnessed by the local stand-in, an exact score at 19, 16 and 15 of 20 cells with the missing one counted, and four altered registrations that are refused. The real one waits for a template proven on a real release and for an independent witness".to_owned(),
        world_id: "sim-decide-pub-01-001".to_owned(),
        seed: 41,
        steps: vec![
            step(
                "blind-freeze",
                &[
                    ("/ok", yes()),
                    ("/cells", int(20)),
                    ("/witness", s("SimWitness")),
                    ("/at_a_gate/without_a_witness", int(225)),
                    ("/at_a_gate/with_the_stand_in", int(239)),
                ],
            ),
            step(
                "blind-score",
                &[
                    ("/ok", yes()),
                    ("/cells", int(20)),
                    ("/correct", int(19)),
                    ("/missing", s("preneed-property")),
                    ("/sixteen_of_twenty_keeps", yes()),
                    ("/fifteen_of_twenty_keeps", no()),
                ],
            ),
            step(
                "blind-replay",
                &[("/registration", yes()), ("/score", yes())],
            ),
            refuse("blind-neg-late", 3, 221),
            refuse("blind-neg-reader", 8, 235),
            refuse("blind-neg-rule", 8, 235),
            refuse("blind-neg-cells", 8, 235),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repository root")
    }

    fn template() -> Vec<u8> {
        release::template(&NINE_MONTH_RELEASE, &gate::printed(&NINE_MONTHS)).expect("template")
    }

    #[test]
    fn four_fifths_is_exact_and_needs_a_denominator() {
        for (correct, cells, stays) in [
            (3, 5, false),
            (4, 5, true),
            (5, 5, true),
            (0, 1, false),
            (799, 1000, false),
            (800, 1000, true),
            (801, 1000, true),
        ] {
            assert_eq!(kept(correct, cells), Ok(stays), "{correct}/{cells}");
        }
        assert!(kept(0, 0).is_err());
        assert!(kept(6, 5).is_err());
    }

    #[test]
    fn every_way_to_be_wrong_has_its_own_name() {
        let line = |id: &str, value: &str, unit: &str| {
            format!(
                "{{\"id\":\"{id}\",\"value\":\"{value}\",\"unit\":\"{unit}\",\"status\":\"found\"}}\n"
            )
        };
        let cells: Vec<JsonValue> = ["a", "b", "c", "d", "e", "f", "g"]
            .iter()
            .map(|id| object([("id", s(id)), ("unit", s("USD_millions"))]))
            .collect();
        let template = object([
            ("schema", s("fdcare.edgar-cell-template/1")),
            ("cells", JsonValue::Array(cells)),
        ])
        .to_canonical_json()
        .into_bytes();
        let m = "USD_millions";
        let reference = line("a", "10.50", m)
            + &line("b", "-4.5", m)
            + &line("c", "7", m)
            + &line("d", "8.1", m)
            + &line("e", "9.9", m)
            + &line("f", "3", m)
            + "{\"id\":\"g\",\"value\":null}\n";
        let read = line("a", "10.5", m)
            + &line("b", "4.5", m)
            + &line("c", "7", "USD_thousands")
            + &line("d", "9.9", m)
            + &line("e", "9.8", m)
            + "{\"record\":\"cell\",\"id\":\"f\",\"status\":\"no_row\"}\n"
            + &line("g", "1", m)
            + "{\"record\":\"check\",\"id\":\"sum\",\"status\":\"left_out\"}\n";
        let (outcomes, lines) = score(&template, &read, &reference).expect("score");
        assert_eq!(
            outcomes.values().copied().collect::<Vec<_>>(),
            [
                Outcome::Correct,
                Outcome::Sign,
                Outcome::Unit,
                Outcome::RowShift,
                Outcome::Value,
                Outcome::Missing,
                Outcome::Missing
            ]
        );
        assert!(lines.contains("\"correct\":1") && lines.contains("\"decision\":\"KILL-DATA-2\""));
        // A reader that found nothing has seven missing cells. A reference with a gap, a stranger or a
        // repeat is refused.
        for nothing in ["", "{\"ok\":false,\"refusal_code\":\"FDCARE-REF-251\"}\n"] {
            let (none, lines) = score(&template, nothing, &reference).expect("score");
            assert!(none.values().all(|outcome| *outcome == Outcome::Missing));
            assert!(lines.contains("KILL-DATA-2"));
        }
        for bad in [
            line("a", "10.5", m),
            reference.clone() + &line("z", "1", m),
            reference.clone() + &line("a", "10.5", m),
            reference.replace("10.50", "10,50"),
        ] {
            assert!(score(&template, &read, &bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_registration_names_what_changed_since() {
        let template = template();
        let registered = registration(root(), &template, "abc")
            .expect("registration")
            .to_canonical_json();
        let pin = |text: &str| Digest32::blake3(text.as_bytes());
        let check = |text: &str, pin| unchanged(root(), text.as_bytes(), pin, &template);
        assert_eq!(check(&registered, pin(&registered)), Ok(()));
        for (from, to, field) in [
            ("\"correct_at_least\":4", "\"correct_at_least\":3", "rule"),
            ("\"cells\":20", "\"cells\":19", "cells"),
            ("row_shift", "row-shift", "outcomes"),
            ("before seeing", "after seeing", "reference"),
        ] {
            let edited = registered.replace(from, to);
            assert_ne!(edited, registered, "{field}");
            assert_eq!(
                check(&edited, pin(&edited)),
                Err(Refused(
                    Some(235),
                    format!("changed since the registration: {field}")
                ))
            );
            let Err(Refused(Some(235), why)) = check(&edited, pin(&registered)) else {
                panic!("an edited registration passed for the pinned one");
            };
            assert!(why.contains("pinned"));
        }
    }

    #[test]
    fn a_registration_has_to_precede_the_figures() {
        let day = |n: i64| QUARTER_OVER_US + n * DAY_US;
        assert_eq!(in_time(day(5), None, None), Ok(()));
        assert_eq!(in_time(day(5), Some(day(41)), None), Ok(()));
        assert_eq!(in_time(day(5), Some(day(41)), Some(day(42))), Ok(()));
        for (filed, captured) in [
            (Some(day(5)), None),
            (Some(day(41)), Some(day(4))),
            (None, Some(day(5))),
        ] {
            let Err(Refused(code, _)) = in_time(day(5), filed, captured) else {
                panic!("a late registration passed");
            };
            assert_eq!(code, Some(221));
        }
    }

    #[test]
    fn only_a_page_from_after_the_quarter_can_give_it_away() {
        let page = b"synthetic";
        let mut manifest =
            super::super::capture(root(), &NINE_MONTH_RELEASE, page).expect("manifest");
        assert!(!may_hold_the_quarter(&manifest));
        manifest.fetched = DcInstant::from_micros(QUARTER_OVER_US);
        // A page made up for a test holds no results.
        assert!(!may_hold_the_quarter(&manifest));
        let mut at = |address: &str| {
            manifest.capture_status = CaptureStatus::Captured {
                url: address.to_owned(),
                http_status: 200,
                byte_len: 9,
            };
            may_hold_the_quarter(&manifest)
        };
        // A filing numbered in 2026 is an earlier one, whenever it is fetched.
        assert!(!at(
            "https://www.sec.gov/Archives/edgar/data/89089/000008908926000003/x.htm"
        ));
        assert!(at(
            "https://www.sec.gov/Archives/edgar/data/89089/000008908927000003/x.htm"
        ));
        assert!(at(
            "https://www.sec.gov/Archives/edgar/data/89089/000162828027000003/x.htm"
        ));
        assert!(at(
            "https://data.sec.gov/api/xbrl/companyconcept/CIK0000089089/us-gaap/Revenues.json"
        ));
        manifest.capture_status = CaptureStatus::OperatorProvided { byte_len: 9 };
        assert!(may_hold_the_quarter(&manifest));
        manifest.fetched = DcInstant::from_micros(QUARTER_OVER_US - 1);
        assert!(!may_hold_the_quarter(&manifest));
        assert_eq!(first_capture(&root().join("data/snapshots")), Ok(None));
    }

    #[test]
    fn every_phase_is_a_step_of_the_scenario() {
        let steps: Vec<String> = e2e_script()
            .steps
            .into_iter()
            .map(|step| step.name)
            .collect();
        assert_eq!(steps, PHASES);
    }
}
