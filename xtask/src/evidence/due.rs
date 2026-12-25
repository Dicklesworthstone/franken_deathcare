//! The defaults and decisions due by the M0 exit (plan §38), who answered each, and what the code does.
//!
//! The plan's own table is the schedule. [`FILED`] answers it row by row: a decision with its record and
//! the record's digest, the table's conservative default applied as written, or an open row naming whom
//! it waits for. The answer is then held against the shipped code. `PROBES` runs what each default
//! governs, because a record can agree with the plan while the code does something else: OPEN-FCST-1 says
//! twelve weeks, and the forecast lanes waited four until fdc-program-upi.1.170.
//!
//! Nothing here grants anything. A default that is applied stays a default, and a decision against one
//! keeps the exit closed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use fdcare_core::count::{CountCell, CountLane};
use fdcare_core::ids::{Digest32, EditionId, SourceId};
use fdcare_core::money::{Rounding, RoundingRule};
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::registry::{
    DataEncoding, DataPath, SinkKind, TomlDocument, TomlValue, parse_toml,
};
use fdcare_core::rights::firewall::guard_260_export_terms;
use fdcare_core::rights::lineage::route_overture;
use fdcare_core::rights::vintage::source_policy;
use fdcare_core::rights::{
    DistributionPolicy, FirewallVerdict, Flow, FlowCheck, LaneLabel, ReliabilityRule, Sensitivity,
    Shape, SourceEditionId, SourceRights, StoragePlacement, evaluate_flow, storage_lane,
};
use fdcare_core::time::{
    CivilDate, ClockEvidence, DcInstant, Interval, LegalClock, MmwrOraclePin, MmwrWeek,
};
use fdcare_core::units::constants::{ConstantReadStatus, pinned_constants_registry};
use fdcare_core::units::{ExactQty, UnitRef};
use fdcare_law::edition::{CoverageGap, Edition, RuleAspect, decode_fmt_edition_1};
use fdcare_ledger::scalar::parse_kernels_toml_host_isas;
use fdcare_ledger::tape::{OutcomeVintageRule, Section10Lane};
use fdcare_world::demand::{
    DemandArchive, DemandCellKey, DemandSeries, DemandSource, ExpectedVintage, WonderEdition,
    WonderEditions, reliable_from,
};

use super::{b3, keys_exactly, req_str, rows, str_of, tables};
use crate::e2e::log::JsonValue;
use crate::scope::admission::civil_date;

/// The plan part holding the OPEN tables of §38.
const SCHEDULE: &str = "planning/plan_parts/P6_lead.md";
/// The answers filed for M0.
pub(super) const FILED: &str = "planning/audits/due-m0-2026-12-22.toml";
const SCHEMA: &str = "fdcare.due_m0/1";

const AS_RUN: &str = "gate_records/GATE-AS-RUN-01.toml";
const DECEDENTS: &str = "crates/fdcare-sealer/src/decedent_gen.rs";
/// Where the curator files the care-fund read, beside the blank one that agents prepared.
const AUDITS: &str = "planning/audits";
const DATA_RULINGS: &str = "planning/audits/data-open-m0-2026-12-02.toml";
const M0B_RULINGS: &str = "planning/audits/open-m0b-2026-11-30.toml";
const HOLDING: &str = "registries/editions/US-TX/holding/tx-holding-2026-assumed.toml";
const PRENEED: &str = "registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml";
const SIGNERS: &str = "registries/editions/US-TX/signers/tx-signers-2026-synth.toml";
const WAITING: &str = "registries/editions/US-TX/waiting/tx-waiting-2026-synth.toml";

/// Files read here beyond the filed answers' own records.
const READS: [&str; 11] = [
    SCHEDULE,
    FILED,
    AS_RUN,
    DECEDENTS,
    DATA_RULINGS,
    M0B_RULINGS,
    HOLDING,
    PRENEED,
    SIGNERS,
    WAITING,
    "registries/kernels.toml",
];

/// The rows that the planning tool's older M0 query lists, which BD-064 was written against.
const FIRST_LIST: [&str; 25] = [
    "OPEN-ATLAS-4",
    "OPEN-DATA-1",
    "OPEN-DATA-11",
    "OPEN-DATA-2",
    "OPEN-DATA-3",
    "OPEN-DATA-6",
    "OPEN-DATA-7",
    "OPEN-DATA-9",
    "OPEN-DEMAND-1",
    "OPEN-DEMAND-6",
    "OPEN-FCST-1",
    "OPEN-FCST-4",
    "OPEN-GYM-14",
    "OPEN-GYM-7",
    "OPEN-GYM-9",
    "OPEN-LAW-1",
    "OPEN-LEDGER-1",
    "OPEN-LIC-1a",
    "OPEN-PN-8",
    "OPEN-SUB-4",
    "OPEN-SUB-5",
    "OPEN-TIME-1",
    "OPEN-TIME-2",
    "OPEN-TRUST-1",
    "OPEN-UNIT-1",
];
/// The one row of that list whose own table gives it a later milestone.
const MOVED_LATER: &str = "OPEN-LEDGER-1";

/// One row due by M0.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Due {
    pub id: String,
    pub owner: String,
    pub stage: String,
    pub default: String,
}

#[derive(Clone, Debug, Default)]
struct Schedule {
    due: Vec<Due>,
    closed: BTreeMap<String, String>,
    later: BTreeSet<String>,
}

impl Schedule {
    fn digest(&self) -> String {
        let text: String = self
            .due
            .iter()
            .map(|d| format!("{}|{}|{}|{}\n", d.id, d.owner, d.stage, d.default))
            .collect();
        b3(text.as_bytes())
    }
}

/// Read the OPEN tables: `| id | question | owner · due | default |`.
fn schedule(text: &str) -> Result<Schedule, String> {
    let mut found = Schedule::default();
    let mut seen = BTreeSet::new();
    for line in text.lines().filter(|line| line.starts_with("| OPEN-")) {
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        let [id, _, owner_due, default] = cells[..] else {
            return Err(format!(
                "an OPEN row has {} cells, not 4: {line}",
                cells.len()
            ));
        };
        if !seen.insert(id) {
            return Err(format!("{id} has two rows"));
        }
        // `owner · stage`, or a stage for each role as in `curator M0 wk 2 (Assumed); verifier ≤ M1`.
        let separated = owner_due.split_once('·');
        let mut stages = owner_due.split([',', ';', '·']).filter_map(|part| {
            part.trim()
                .split_once("M0")
                .map(|(role, rest)| (role.trim(), rest))
        });
        match (separated, stages.next()) {
            (None, None) => return Err(format!("{id} has no due stage")),
            (Some((_, due)), None) if due.trim() == "closed" => {
                found.closed.insert(id.to_owned(), default.to_owned());
            }
            (Some(_), None) => {
                found.later.insert(id.to_owned());
            }
            (_, Some((role, rest))) => {
                let named = separated.map_or("", |(owner, _)| owner.trim());
                let owner = if role.is_empty() { named } else { role };
                if owner.is_empty() {
                    return Err(format!("{id} names no owner"));
                }
                if stages.next().is_some() {
                    return Err(format!("{id} names M0 twice"));
                }
                found.due.push(Due {
                    id: id.to_owned(),
                    owner: owner.to_owned(),
                    stage: format!("M0{rest}"),
                    default: default.to_owned(),
                });
            }
        }
    }
    found.due.sort();
    if found.due.is_empty() {
        return Err("no OPEN row is due by M0".to_owned());
    }
    Ok(found)
}

/// How a due row was answered.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Answer {
    /// The table's default is applied as written. No one's ruling is claimed.
    Default,
    /// The row's owner decided.
    Ruling,
    /// The row's owner decided against what the default allows.
    Denial,
    Open {
        waits_for: String,
    },
}

impl Answer {
    const fn label(&self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Ruling => "ruling",
            Self::Denial => "denial",
            Self::Open { .. } => "open",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    due: Due,
    answer: Answer,
    by: String,
    date: String,
    /// Empty when this file is itself the record, which only an applied default may be.
    record: String,
    blake3: String,
}

#[derive(Clone, Debug)]
struct Filed {
    schedule: String,
    items: Vec<Item>,
}

fn filed(text: &str) -> Result<Filed, String> {
    let doc = parse_toml(text).map_err(|e| e.to_string())?;
    let top = |key: &str| doc.get(key).and_then(TomlValue::as_str).unwrap_or_default();
    if top("schema") != SCHEMA || top("milestone") != "M0" {
        return Err(format!("the answers must be `{SCHEMA}` for M0"));
    }
    let mut items = Vec::new();
    for row in tables(&doc, "item")? {
        let id = req_str(row, "item", "id")?;
        let text = |key: &str| req_str(row, id, key).map(str::to_owned);
        let answer = text("answer")?;
        let mut keys = vec!["id", "owner", "stage", "default", "answer"];
        keys.extend(if answer == "open" {
            &["waits_for"][..]
        } else {
            &["by", "date", "record", "blake3"][..]
        });
        keys_exactly(row, id, &keys)?;
        let answer = match answer.as_str() {
            "default" => Answer::Default,
            "ruling" => Answer::Ruling,
            "denial" => Answer::Denial,
            "open" => Answer::Open {
                waits_for: text("waits_for")?,
            },
            other => return Err(format!("{id}: unknown answer `{other}`")),
        };
        let recorded = !matches!(answer, Answer::Open { .. });
        let filled = |key: &str| {
            if recorded {
                text(key)
            } else {
                Ok(String::new())
            }
        };
        items.push(Item {
            due: Due {
                id: id.to_owned(),
                owner: text("owner")?,
                stage: text("stage")?,
                default: text("default")?,
            },
            answer,
            by: filled("by")?,
            date: filled("date")?,
            record: filled("record")?,
            blake3: filled("blake3")?,
        });
    }
    Ok(Filed {
        schedule: top("schedule").to_owned(),
        items,
    })
}

/// The profession a row's owner must hold in person. The owner's delegate rules on every other row.
fn profession(owner: &str) -> Option<&'static str> {
    match owner {
        "counsel" => Some("counsel"),
        // §24 is the law curator's section.
        "curator" | "law curator" | "§24" => Some("law curator"),
        "law verifier" => Some("law verifier"),
        _ => None,
    }
}

fn may_answer(item: &Item) -> bool {
    let by = item.by.as_str();
    match item.answer {
        Answer::Open { .. } => true,
        Answer::Default => {
            matches!(by, "agent" | "owner" | "owner-delegate")
                || profession(&item.due.owner) == Some(by)
        }
        Answer::Ruling | Answer::Denial => match profession(&item.due.owner) {
            Some(role) => by == role,
            None => matches!(by, "owner" | "owner-delegate"),
        },
    }
}

/// One thing wrong with the filed answers or with the code they describe.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Finding {
    id: String,
    kind: &'static str,
    refusal: Option<u16>,
    detail: String,
}

type Observed = BTreeMap<&'static str, Result<String, String>>;

fn judge(
    schedule: &Schedule,
    filed: &Filed,
    observed: &Observed,
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut find = |id: &str, kind, refusal, detail: String| {
        findings.push(Finding {
            id: id.to_owned(),
            kind,
            refusal,
            detail,
        });
    };
    if filed.schedule != schedule.digest() {
        find(
            "*",
            "schedule",
            Some(235),
            "the answers were filed against another schedule".to_owned(),
        );
    }
    for due in &schedule.due {
        if !filed.items.iter().any(|item| item.due.id == due.id) {
            find(
                &due.id,
                "missing",
                Some(232),
                format!("due {} and not answered", due.stage),
            );
        }
    }
    let mut answered = BTreeSet::new();
    for item in &filed.items {
        let id = item.due.id.as_str();
        let Some(due) = schedule.due.iter().find(|due| due.id == id) else {
            let why = match schedule.closed.get(id) {
                Some(by) => format!("closed by {by}"),
                None if schedule.later.contains(id) => "due after M0".to_owned(),
                None => "not in the plan's register".to_owned(),
            };
            find(id, "not-due", Some(526), why);
            continue;
        };
        if !answered.insert(id) {
            find(id, "repeated", Some(526), "answered twice".to_owned());
        }
        if (&item.due.owner, &item.due.stage) != (&due.owner, &due.stage) {
            find(
                id,
                "stage",
                Some(526),
                format!(
                    "answered for {} {}; due from {} {}",
                    item.due.owner, item.due.stage, due.owner, due.stage
                ),
            );
        }
        if item.due.default != due.default {
            find(
                id,
                "default",
                Some(526),
                format!("the plan's default is `{}`", due.default),
            );
        }
        if !may_answer(item) {
            find(
                id,
                "role",
                Some(526),
                format!(
                    "a {} on this row is for {} to give, not `{}`",
                    item.answer.label(),
                    profession(&due.owner).unwrap_or(&due.owner),
                    item.by
                ),
            );
        }
        match &item.answer {
            Answer::Open { waits_for } => {
                if waits_for.trim().is_empty() {
                    find(
                        id,
                        "open",
                        Some(526),
                        "an open row must say whom it waits for".to_owned(),
                    );
                }
            }
            answer => {
                if civil_date(&item.date).is_none() {
                    find(
                        id,
                        "date",
                        Some(526),
                        format!("`{}` is not a date", item.date),
                    );
                }
                if item.record.is_empty() {
                    if *answer != Answer::Default || !item.blake3.is_empty() {
                        find(
                            id,
                            "record",
                            Some(232),
                            "a decision needs its record".to_owned(),
                        );
                    }
                } else {
                    match read(&item.record) {
                        None => find(
                            id,
                            "record",
                            Some(232),
                            format!("{} cannot be read", item.record),
                        ),
                        Some(bytes) if b3(&bytes) != item.blake3 => {
                            find(
                                id,
                                "digest",
                                Some(235),
                                format!("{} is not the file answered from", item.record),
                            );
                        }
                        Some(bytes) if !String::from_utf8_lossy(&bytes).contains(id) => {
                            find(
                                id,
                                "record",
                                Some(232),
                                format!("{} does not name this row", item.record),
                            );
                        }
                        Some(_) => {}
                    }
                }
            }
        }
    }
    for probe in &PROBES {
        match observed.get(probe.id) {
            Some(Ok(seen)) if seen == probe.expected => {}
            Some(Ok(seen)) => find(
                probe.id,
                "code",
                None,
                format!("the code gives `{seen}`, not `{}`", probe.expected),
            ),
            Some(Err(e)) => find(probe.id, "code", None, format!("cannot be observed: {e}")),
            None => find(probe.id, "code", None, "was not observed".to_owned()),
        }
    }
    for due in &schedule.due {
        if !PROBES.iter().any(|probe| probe.id == due.id) {
            find(
                &due.id,
                "code",
                None,
                "no probe asks the code about this row".to_owned(),
            );
        }
    }
    for id in FIRST_LIST {
        let due = schedule.due.iter().any(|due| due.id == id);
        let accounted = due
            || schedule
                .closed
                .get(id)
                .is_some_and(|by| by.starts_with("ODR-"))
            || id == MOVED_LATER && schedule.later.contains(id);
        if !accounted {
            find(
                id,
                "first-list",
                Some(232),
                "was due when BD-064 was written and is not accounted for".to_owned(),
            );
        }
    }
    findings
}

/// What the code does with one default.
struct Probe {
    id: &'static str,
    /// What `look` answers while the code follows the default.
    expected: &'static str,
    /// What it could answer if the code had drifted, for the check of the check.
    drifted: &'static str,
    look: fn(&Tree<'_>) -> Result<String, String>,
}

/// The repository, with the one pass over its sources that three probes share.
struct Tree<'a> {
    root: &'a Path,
    scan: Scan,
}

impl Tree<'_> {
    fn text(&self, rel: &str) -> Result<String, String> {
        fs::read_to_string(self.root.join(rel)).map_err(|e| format!("{rel}: {}", e.kind()))
    }

    fn toml(&self, rel: &str) -> Result<TomlDocument, String> {
        parse_toml(&self.text(rel)?).map_err(|e| format!("{rel}: {e}"))
    }

    fn edition(&self, rel: &str) -> Result<Edition, String> {
        decode_fmt_edition_1(&self.text(rel)?).map_err(|e| e.to_string())
    }

    /// One `[[item]]` of a recorded audit.
    fn ruling(&self, rel: &str, id: &str) -> Result<BTreeMap<String, TomlValue>, String> {
        rows(&self.toml(rel)?, "item")
            .find(|row| str_of(row, "id") == Some(id))
            .cloned()
            .ok_or_else(|| format!("{rel} has no {id}"))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Scan {
    files: usize,
    /// Files naming the USGS host that retires in 2027.
    retired_host: usize,
    /// Ingest sources naming CDC WONDER's host. The operator exports by hand; nothing fetches.
    wonder_fetchers: usize,
    /// Files with a national count of counties, block groups, CBSAs or dissemination areas in them.
    unit_counts: usize,
}

/// The 2020 and 2021 census counts, with and without the territories.
const UNIT_COUNTS: [&str; 7] = ["3143", "3144", "3234", "3235", "239780", "242335", "57936"];

impl Scan {
    fn of(root: &Path) -> Result<Self, String> {
        let mut scan = Self::default();
        let mut stack = vec![
            "registries".to_owned(),
            "closures/ingest/src".to_owned(),
            "crates".to_owned(),
        ];
        while let Some(rel) = stack.pop() {
            let entries = match fs::read_dir(root.join(&rel)) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("{rel}: {}", e.kind())),
            };
            for entry in entries {
                let entry = entry.map_err(|e| format!("{rel}: {}", e.kind()))?;
                let child = format!("{rel}/{}", entry.file_name().to_string_lossy());
                // Only a directory can own a crate source tree. Do not try to
                // open e.g. crates/.DS_Store/src, or hide a real src read error.
                if rel == "crates" {
                    if entry
                        .path()
                        .metadata()
                        .map_err(|e| format!("{child}: {}", e.kind()))?
                        .is_dir()
                    {
                        stack.push(format!("{child}/src"));
                    }
                } else if entry
                    .file_type()
                    .map_err(|e| format!("{child}: {}", e.kind()))?
                    .is_dir()
                {
                    stack.push(child);
                } else if child.ends_with(".rs") || child.ends_with(".toml") {
                    let text = fs::read_to_string(entry.path())
                        .map_err(|e| format!("{child}: {}", e.kind()))?;
                    scan.add(&child, &text);
                }
            }
        }
        Ok(scan)
    }

    fn add(&mut self, rel: &str, text: &str) {
        self.files += 1;
        // Split so that this file does not name the host itself.
        self.retired_host += usize::from(text.contains(concat!("water", "services.usgs.gov")));
        self.wonder_fetchers +=
            usize::from(rel.starts_with("closures/") && text.contains("wonder.cdc.gov"));
        self.unit_counts += usize::from(UNIT_COUNTS.iter().any(|count| {
            let (thousands, rest) = count.split_at(count.len() - 3);
            holds_number(text, count) || holds_number(text, &format!("{thousands}_{rest}"))
        }));
    }
}

/// Whether `number` stands alone in `text`, not inside a digest or a longer number.
fn holds_number(text: &str, number: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
    text.match_indices(number)
        .any(|(at, _)| !text[..at].ends_with(part) && !text[at + number.len()..].starts_with(part))
}

fn said<T, E: std::fmt::Display>(result: Result<T, E>) -> Result<T, String> {
    result.map_err(|e| e.to_string())
}

/// `refused CODE`, or `allowed`.
fn verdict(code: Option<u16>) -> String {
    code.map_or_else(|| "allowed".to_owned(), |code| format!("refused {code}"))
}

fn placeholder() -> Digest32 {
    Digest32::blake3(b"fdcare:due-m0:probe")
}

const WONDER_LANES: [DemandSource; 2] = [
    DemandSource::WonderProvisionalResidence,
    DemandSource::WonderProvisionalOccurrence,
];

static PROBES: [Probe; 23] = [
    Probe {
        id: "OPEN-ATLAS-4",
        expected: "0 files hold a national unit count",
        drifted: "1 files hold a national unit count",
        look: |tree| {
            Ok(format!(
                "{} files hold a national unit count",
                tree.scan.unit_counts
            ))
        },
    },
    // Intervals are written as ranges: audit:data-open-m0 refuses the bracketed narrower interval
    // anywhere in the code, this check's own words included.
    Probe {
        id: "OPEN-DATA-1",
        expected: "1..=9 refused 255; stored 0..=9; the publisher's 1..=9 kept apart",
        drifted: "1..=9 allowed; stored 1..=9; the publisher's 1..=9 kept apart",
        look: |_| {
            let narrow = CountCell::suppressed_for_lane(1, 9, CountLane::Wonder);
            let CountCell::Suppressed { lo, hi } = CountCell::wonder_suppressed() else {
                return Err("a suppressed cell is not an interval".to_owned());
            };
            let stated = edition_stating((1, 9))?.suppressed;
            Ok(format!(
                "1..=9 {}; stored {lo}..={hi}; the publisher's {}..={} kept apart",
                verdict(narrow.err().and_then(|e| e.refusal_code())),
                stated.0,
                stated.1
            ))
        },
    },
    Probe {
        id: "OPEN-DATA-11",
        expected: "without terms refused 260",
        drifted: "without terms allowed",
        look: |_| {
            let route = route_overture(&[], "places", "2026-12-16.0", Shape::RecordLevel);
            Ok(format!(
                "without terms {}",
                verdict(route.err().map(|r| r.code_u16()))
            ))
        },
    },
    Probe {
        id: "OPEN-DATA-2",
        expected: "final annual admitted; monthly county exports admitted; the ViSER dashboard refused",
        drifted: "final annual admitted; monthly county exports admitted; the ViSER dashboard admitted",
        look: |_| {
            let state = |ok: bool| if ok { "admitted" } else { "refused" };
            Ok(format!(
                "final annual {}; monthly county exports {}; the ViSER dashboard {}",
                state(source_policy("1.01", "wonder-final-annual").is_ok()),
                state(
                    WONDER_LANES
                        .iter()
                        .all(|lane| source_policy("1.02", lane.lane()).is_ok())
                ),
                state(
                    WONDER_LANES
                        .iter()
                        .any(|lane| source_policy("1.04", lane.lane()).is_ok())
                ),
            ))
        },
    },
    Probe {
        id: "OPEN-DATA-3",
        expected: "stored in CoreT0T1; every sink refused 260",
        drifted: "stored in CoreT0T1; every sink allowed",
        look: |_| {
            let rights = SourceRights::public_core(placeholder(), placeholder()).for_source("4.14");
            let label = LaneLabel::new(rights, Sensitivity::Public);
            let stored = storage_lane(&label, Shape::RecordLevel).map_err(|r| r.to_string())?;
            let StoragePlacement::Lane(lane) = stored else {
                return Err("4.14 is stored as tenant data".to_owned());
            };
            let policy = DistributionPolicy::closed();
            let codes: BTreeSet<Option<u16>> = SinkKind::ALL
                .into_iter()
                .map(|sink| {
                    let flow = Flow::new(sink, DataEncoding::Derived, DataPath::Read);
                    guard_260_export_terms(&FlowCheck::new(
                        &label,
                        Shape::RecordLevel,
                        flow,
                        &policy,
                    ))
                    .map(|r| r.code_u16())
                })
                .collect();
            let sinks: Vec<String> = codes.into_iter().map(verdict).collect();
            Ok(format!(
                "stored in {}; every sink {}",
                lane.as_str(),
                sinks.join(" or ")
            ))
        },
    },
    // The replacement address is pinned by its BLAKE3, not written out: audit:data-open-m0 admits no
    // Rust file naming that host, so that no code can look it up. The address is the record's
    // `replacement_url`; the drifted answer is the retired page's, its `old_url`.
    Probe {
        id: "OPEN-DATA-6",
        expected: "replacement b3:55a4d20cc2c838e01cfd3ef306469b8a8c206fd753964b0977fd1e6d732ae2c2, manual checks; automatic capture refused",
        drifted: "replacement b3:89f6acebf3f8a8521a8cf1575ee0c2e9551e53713360521c86159ba959e373a4, manual checks; automatic capture refused",
        look: |tree| {
            let ruling = tree.ruling(DATA_RULINGS, "OPEN-DATA-6")?;
            let automatic = Section10Lane::ALL
                .iter()
                .any(|lane| source_policy("3.11", lane.lane_id().as_str()).is_ok());
            Ok(format!(
                "replacement b3:{}, manual checks; automatic capture {}",
                b3(req_str(&ruling, "OPEN-DATA-6", "replacement_url")?.as_bytes()),
                if automatic { "admitted" } else { "refused" },
            ))
        },
    },
    Probe {
        id: "OPEN-DATA-7",
        expected: "0 files name the retired host",
        drifted: "1 files name the retired host",
        look: |tree| {
            Ok(format!(
                "{} files name the retired host",
                tree.scan.retired_host
            ))
        },
    },
    Probe {
        id: "OPEN-DATA-9",
        expected: "suppressed counts reach agent_context, mcp_payload",
        drifted: "suppressed counts reach agent_context, mcp_payload, public_release",
        look: |_| {
            let policy = said(source_policy(
                "1.02",
                DemandSource::WonderProvisionalResidence.lane(),
            ))?;
            let label = LaneLabel::new(
                policy.rights(placeholder(), placeholder()),
                Sensitivity::Internal,
            );
            let closed = DistributionPolicy::closed();
            let mut reached = BTreeSet::new();
            for sink in SinkKind::ALL {
                for encoding in [DataEncoding::Raw, DataEncoding::Derived] {
                    for path in [DataPath::Read, DataPath::Ingest] {
                        let flow = Flow::new(sink, encoding, path);
                        let check = FlowCheck::new(&label, Shape::CountTable, flow, &closed);
                        if evaluate_flow(&check) == FirewallVerdict::Allow {
                            reached.insert(sink.as_str());
                        }
                    }
                }
            }
            let reached: Vec<&str> = reached.into_iter().collect();
            Ok(format!("suppressed counts reach {}", reached.join(", ")))
        },
    },
    Probe {
        id: "OPEN-DEMAND-1",
        expected: "a missed month has no count (VintageAbsent); a lane is stale after 45 days",
        drifted: "a missed month has a count; a lane is stale after 45 days",
        look: |_| {
            let source = DemandSource::WonderProvisionalResidence;
            let series = DemandSeries {
                source,
                population_vintage: "2024".to_owned(),
                key: DemandCellKey {
                    question: "deaths".to_owned(),
                    slot: "2026-10".to_owned(),
                    measurand: source.measurand().to_owned(),
                    region: "US-TX-113".to_owned(),
                    horizon_days: 31,
                },
            };
            let month = ExpectedVintage {
                data_vintage: "2026-11".to_owned(),
                report_lag: 1,
            };
            let timeline = said(DemandArchive::new().timeline(&series, &[month]))?;
            let [entry] = timeline.entries() else {
                return Err("one month gave another number of entries".to_owned());
            };
            let missed = match (entry.count, entry.missing) {
                (None, Some(reason)) => format!("no count ({reason:?})"),
                _ => "a count".to_owned(),
            };
            let days = said(source_policy("1.02", source.lane()))?.max_age_seconds / 86_400;
            Ok(format!(
                "a missed month has {missed}; a lane is stale after {days} days"
            ))
        },
    },
    Probe {
        id: "OPEN-DEMAND-6",
        expected: "under 20 deaths is unreliable; without a rule no threshold is assumed",
        drifted: "under 20 deaths is unreliable; without a rule 20 is assumed",
        look: |_| {
            let from = reliable_from(ReliabilityRule::MinDeaths(20))
                .ok_or("the rule gives no threshold")?;
            let unstated = match edition_stating((1, 9))?.all_age.and_then(reliable_from) {
                None => "no threshold".to_owned(),
                Some(deaths) => deaths.to_string(),
            };
            Ok(format!(
                "under {from} deaths is unreliable; without a rule {unstated} is assumed"
            ))
        },
    },
    Probe {
        id: "OPEN-DET-2",
        expected: "1 host ISA; 0 kernels claim equality across ISAs",
        drifted: "1 host ISA; 1 kernels claim equality across ISAs",
        look: |tree| {
            const KERNELS: &str = "registries/kernels.toml";
            let isas = parse_kernels_toml_host_isas(&tree.text(KERNELS)?)?;
            // A kernel's `target` is its goal. Its `class` is what it claims today.
            let across = rows(&tree.toml(KERNELS)?, "kernel")
                .filter(|kernel| str_of(kernel, "class") == Some("BitwisePortable"))
                .count();
            Ok(format!(
                "{} host ISA; {across} kernels claim equality across ISAs",
                isas.len()
            ))
        },
    },
    Probe {
        id: "OPEN-FCST-1",
        expected: "residence 12 weeks, occurrence 12 weeks",
        drifted: "residence 4 weeks, occurrence 4 weeks",
        look: |_| {
            let weeks = |lane: Section10Lane| match lane.default_outcome_rule() {
                OutcomeVintageRule::ProvisionalFixedLagWeeks { weeks } => Ok(weeks),
                other => Err(format!("a provisional lane settles by {other:?}")),
            };
            Ok(format!(
                "residence {} weeks, occurrence {} weeks",
                weeks(Section10Lane::WonderProvisionalResidence)?,
                weeks(Section10Lane::WonderProvisionalOccurrence)?,
            ))
        },
    },
    Probe {
        id: "OPEN-FCST-4",
        expected: "0 ingest sources fetch from WONDER",
        drifted: "1 ingest sources fetch from WONDER",
        look: |tree| {
            Ok(format!(
                "{} ingest sources fetch from WONDER",
                tree.scan.wonder_fetchers
            ))
        },
    },
    Probe {
        id: "OPEN-GYM-14",
        // Nothing consumes the budget yet: the M0 sealer runs no protected binary (GATE-SEAL-01).
        expected: "222 of 400, yearly rotation, recorded; GATE-SEAL-01 not run",
        drifted: "240 of 400, yearly rotation, recorded; GATE-SEAL-01 not run",
        look: |tree| {
            let ruling = tree.ruling(M0B_RULINGS, "OPEN-GYM-14")?;
            let number = |key: &str| {
                ruling
                    .get(key)
                    .and_then(TomlValue::as_i128)
                    .ok_or(format!("no {key}"))
            };
            let run = tree.root.join("gate_records/GATE-SEAL-01.toml").exists();
            Ok(format!(
                "{} of {}, {} rotation, recorded; GATE-SEAL-01 {}",
                number("max_correct")?,
                number("observations")?,
                req_str(&ruling, "OPEN-GYM-14", "rotation")?,
                if run { "run" } else { "not run" },
            ))
        },
    },
    Probe {
        id: "OPEN-GYM-9",
        expected: "TenantDecedentKey, TenantPartyKey, CaseId, RemainsUnitId, TagDigest, SiteId, OriginId, \
                   OccurrenceId, AnchorRef, CountCell, CountCell",
        drifted: "TenantDecedentKey, TenantPartyKey, CaseId, RemainsUnitId, TagDigest, SiteId, OriginId, \
                  OccurrenceId, AnchorRef, CountCell, String",
        look: |tree| {
            let source = tree.text(DECEDENTS)?;
            let (_, rest) = source
                .split_once("pub struct SyntheticDecedentRecord {")
                .ok_or("the generated record is gone")?;
            let (fields, _) = rest
                .split_once("\n}")
                .ok_or("the generated record has no end")?;
            let types: Option<Vec<&str>> = fields
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with("//"))
                .map(|line| {
                    line.split_once(": ")
                        .map(|(_, kind)| kind.trim_end_matches(','))
                })
                .collect();
            Ok(types
                .ok_or("the generated record has an unreadable field")?
                .join(", "))
        },
    },
    Probe {
        id: "OPEN-LAW-1",
        expected: "holding Assumed, waiting Synthetic, signers Synthetic",
        drifted: "holding Verified, waiting Synthetic, signers Synthetic",
        look: |tree| {
            Ok(format!(
                "holding {}, waiting {}, signers {}",
                tree.edition(HOLDING)?.verification.label(),
                tree.edition(WAITING)?.verification.label(),
                tree.edition(SIGNERS)?.verification.label(),
            ))
        },
    },
    Probe {
        id: "OPEN-PN-8",
        expected: "PerContract, Synthetic",
        drifted: "PerItem, Synthetic",
        look: |tree| {
            let edition = tree.edition(PRENEED)?;
            Ok(format!(
                "{}, {}",
                edition.aggregation.as_str(),
                edition.verification.label()
            ))
        },
    },
    Probe {
        id: "OPEN-SUB-4",
        expected: "GATE-AS-RUN-01 Passed",
        drifted: "GATE-AS-RUN-01 Failed",
        look: |tree| {
            let doc = tree.toml(AS_RUN)?;
            let gate = doc
                .get("gate")
                .and_then(TomlValue::as_table)
                .ok_or("no [gate]")?;
            Ok(format!(
                "{} {}",
                req_str(gate, "gate", "id")?,
                req_str(gate, "gate", "outcome")?
            ))
        },
    },
    Probe {
        id: "OPEN-SUB-5",
        expected: "0 hosted workflows",
        drifted: "1 hosted workflows",
        look: |tree| {
            Ok(format!(
                "{} hosted workflows",
                crate::registries::hosted_workflows(tree.root).len()
            ))
        },
    },
    Probe {
        id: "OPEN-TIME-1",
        expected: "without the CDC table a source's week is kept; a computed week is refused 109",
        drifted: "without the CDC table a source's week is kept; a computed week is allowed",
        look: |_| {
            let source = said(SourceId::mint("cdc-wonder-1.02"))?;
            said(MmwrWeek::from_source_label(2025, 53, source))?;
            let day = said(CivilDate::new(2026, 1, 2))?;
            let computed = MmwrWeek::from_civil_date_checked(day, &MmwrOraclePin::Absent);
            Ok(format!(
                "without the CDC table a source's week is kept; a computed week is {}",
                verdict(computed.err().map(|e| e.code()))
            ))
        },
    },
    Probe {
        id: "OPEN-TIME-2",
        expected: "48 h elapsed and 49 h by the wall clock over the clock change; 49 h binds from the latest start; \
                   the cutoff is Indeterminate",
        drifted: "48 h elapsed and 49 h by the wall clock over the clock change; 48 h binds from the latest start; \
                  the cutoff is Indeterminate",
        look: |tree| {
            const HOUR: i64 = 3_600_000_000;
            // 31 October 2026, 12:00 UTC. Chicago's clocks go back the next night.
            let earliest = said(DcInstant::from_secs(1_793_448_000))?;
            let latest = DcInstant::from_micros(earliest.as_micros() + HOUR);
            let clock = said(LegalClock::tx_cremation_wait_48h(said(EditionId::mint(
                "US-TX-716-004",
            ))?))?;
            let mut evidence = ClockEvidence::point(earliest, latest);
            evidence.anchor_window = said(Interval::new(earliest, latest))?;
            let deadlines = said(clock.compute_deadlines(&evidence))?;
            let hours = |at: DcInstant| (at.as_micros() - latest.as_micros()) / HOUR;
            let (Some(elapsed), Some(wall)) = (deadlines.elapsed, deadlines.wall_clock) else {
                return Err("only one reading was computed".to_owned());
            };
            let cutoff = tree
                .edition(WAITING)?
                .aspects
                .remove("waiting_period_clock_cutoff");
            let hard = match cutoff {
                Some(RuleAspect::Indeterminate {
                    reason: CoverageGap::ClockSemanticsUnread,
                }) => "Indeterminate",
                _ => "decided",
            };
            Ok(format!(
                "{} h elapsed and {} h by the wall clock over the clock change; {} h binds from the {} start; \
                 the cutoff is {hard}",
                hours(elapsed),
                hours(wall),
                hours(deadlines.binding),
                if deadlines.anchor_used == latest {
                    "latest"
                } else {
                    "earliest"
                },
            ))
        },
    },
    Probe {
        id: "OPEN-TRUST-1",
        // No care fund is modelled at M0, so only the curator's read itself can be looked for.
        expected: "no curator has signed the care-fund read",
        drifted: "a curator has signed the care-fund read",
        look: |tree| {
            let mut signed = false;
            for read in curators_reads(tree.root)? {
                let doc = tree.toml(&read)?;
                signed |= doc
                    .get("performed_by")
                    .and_then(TomlValue::as_str)
                    .is_some_and(|by| !by.is_empty());
            }
            Ok(format!(
                "{} curator has signed the care-fund read",
                if signed { "a" } else { "no" }
            ))
        },
    },
    Probe {
        id: "OPEN-UNIT-1",
        expected: "ft to m is converted from its read source; from an unread one it is refused 104",
        drifted: "ft to m is converted from its read source; from an unread one it is allowed",
        look: |_| {
            let feet = said(ExactQty::parse_decimal("10", UnitRef::feet()))?;
            let rounding = said(Rounding::new(RoundingRule::HalfEven, 4, "due-m0"))?;
            let mut constants = said(pinned_constants_registry())?.clone();
            said(constants.convert_definitional(&feet, &UnitRef::meters(), &rounding))?;
            for row in &mut constants.rows {
                row.read_status = ConstantReadStatus::Unread;
            }
            let unread = constants.convert_definitional(&feet, &UnitRef::meters(), &rounding);
            Ok(format!(
                "ft to m is converted from its read source; from an unread one it is {}",
                verdict(unread.err().map(|e| e.code()))
            ))
        },
    },
];

/// The blank care-fund read, and any that a curator has filed beside it under its own date.
fn curators_reads(root: &Path) -> Result<Vec<String>, String> {
    let folder = fs::read_dir(root.join(AUDITS)).map_err(|e| format!("{AUDITS}: {}", e.kind()))?;
    let mut reads = Vec::new();
    for entry in folder {
        let name = entry
            .map_err(|e| format!("{AUDITS}: {}", e.kind()))?
            .file_name();
        let name = name.to_string_lossy();
        if name.starts_with("pool-read-") && name.ends_with(".toml") {
            reads.push(format!("{AUDITS}/{name}"));
        }
    }
    if reads.is_empty() {
        return Err("no care-fund read is prepared".to_owned());
    }
    reads.sort();
    Ok(reads)
}

/// An edition of WONDER that prints `suppressed` for its counts and states no reliability rule.
fn edition_stating(suppressed: (u64, u64)) -> Result<WonderEdition, String> {
    let edition = WonderEdition {
        id: said(SourceEditionId::new("cdc-wonder-1.02", "due-m0-probe"))?,
        effective_from: said(CivilDate::new(2026, 1, 1))?,
        suppressed,
        all_age: None,
        infant: None,
    };
    said(WonderEditions::new(vec![edition.clone()]))?;
    Ok(edition)
}

fn observe(root: &Path) -> Result<(Observed, Scan), String> {
    let tree = Tree {
        root,
        scan: Scan::of(root)?,
    };
    Ok((
        PROBES
            .iter()
            .map(|probe| (probe.id, (probe.look)(&tree)))
            .collect(),
        tree.scan,
    ))
}

/// Everything the check reads, so that a bundle can list it.
pub(super) fn inputs(root: &Path) -> BTreeSet<String> {
    let mut paths: BTreeSet<String> = READS.iter().map(|&rel| rel.to_owned()).collect();
    if let Some(filed) = fs::read_to_string(root.join(FILED))
        .ok()
        .and_then(|text| filed(&text).ok())
    {
        paths.extend(
            filed
                .items
                .into_iter()
                .map(|item| item.record)
                .filter(|rel| !rel.is_empty() && root.join(rel).is_file()),
        );
    }
    paths.extend(curators_reads(root).unwrap_or_default());
    paths
}

/// What keeps the M0 exit open: every finding, every open row and every decision against a default.
pub(super) fn gaps(root: &Path) -> Vec<String> {
    match Check::load(root) {
        Ok(check) => {
            let findings = check.judge();
            let mut gaps: Vec<String> = findings
                .iter()
                .map(|f| format!("{}: {} ({})", f.id, f.detail, f.kind))
                .collect();
            gaps.extend(
                check
                    .unmet()
                    .into_iter()
                    .map(|(id, why)| format!("{id}: {why}")),
            );
            gaps
        }
        Err(e) => vec![format!("the defaults due at M0 cannot be checked: {e}")],
    }
}

struct Check<'a> {
    root: &'a Path,
    schedule: Schedule,
    filed: Filed,
    observed: Observed,
    scan: Scan,
}

impl<'a> Check<'a> {
    fn load(root: &'a Path) -> Result<Self, String> {
        let text = |rel: &str| {
            fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {}", e.kind()))
        };
        let (observed, scan) = observe(root)?;
        Ok(Self {
            root,
            schedule: schedule(&text(SCHEDULE)?)?,
            filed: filed(&text(FILED)?)?,
            observed,
            scan,
        })
    }

    fn judge(&self) -> Vec<Finding> {
        judge(&self.schedule, &self.filed, &self.observed, &|rel| {
            fs::read(self.root.join(rel)).ok()
        })
    }

    /// Well-formed answers that still leave their row unmet.
    fn unmet(&self) -> Vec<(&str, String)> {
        self.filed
            .items
            .iter()
            .filter_map(|item| match &item.answer {
                Answer::Open { waits_for } => {
                    Some((item.due.id.as_str(), format!("waits for {waits_for}")))
                }
                Answer::Denial => Some((
                    item.due.id.as_str(),
                    format!("{} decided against the default in {}", item.by, item.record),
                )),
                Answer::Default | Answer::Ruling => None,
            })
            .collect()
    }

    fn item(&mut self, id: &str) -> &mut Item {
        self.filed
            .items
            .iter_mut()
            .find(|item| item.due.id == id)
            .expect("a filed row")
    }

    /// Exit and canonical JSON. A refusal is worded as the registry has it.
    fn answer(&self, case: Option<&str>) -> (i32, String, String) {
        let findings = self.judge();
        let unmet = self.unmet();
        let catalog = RefusalCatalog::embedded_m0();
        let refusal = findings.first().and_then(|f| f.refusal);
        let exit = match (findings.is_empty(), refusal) {
            (true, _) => 0,
            (false, Some(code)) => catalog.exit_for_code(code).map_or(8, |exit| exit.as_i32()),
            (false, None) => 1,
        };
        let entry = refusal.and_then(|code| catalog.get_active(code));
        let list = |pairs: Vec<(&str, String)>| {
            JsonValue::Array(
                pairs
                    .into_iter()
                    .map(|(id, why)| {
                        object([("id", JsonValue::str(id)), ("why", JsonValue::str(why))])
                    })
                    .collect(),
            )
        };
        let rows = self.filed.items.iter().map(|item| {
            object([
                ("answer", JsonValue::str(item.answer.label())),
                ("by", JsonValue::str(&item.by)),
                (
                    "code",
                    match self.observed.get(item.due.id.as_str()) {
                        Some(Ok(seen)) => JsonValue::str(seen),
                        _ => JsonValue::Null,
                    },
                ),
                ("default", JsonValue::str(&item.due.default)),
                ("id", JsonValue::str(&item.due.id)),
                ("owner", JsonValue::str(&item.due.owner)),
                (
                    "record",
                    JsonValue::str(if item.record.is_empty() {
                        FILED
                    } else {
                        &item.record
                    }),
                ),
                ("stage", JsonValue::str(&item.due.stage)),
            ])
        });
        let body = object([
            ("case", case.map_or(JsonValue::Null, JsonValue::str)),
            ("due", count(self.schedule.due.len())),
            ("exit_code", JsonValue::Int(i128::from(exit))),
            (
                "findings",
                JsonValue::Array(
                    findings
                        .iter()
                        .map(|f| {
                            object([
                                ("detail", JsonValue::str(&f.detail)),
                                ("id", JsonValue::str(&f.id)),
                                ("kind", JsonValue::str(f.kind)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "met",
                JsonValue::Bool(findings.is_empty() && unmet.is_empty()),
            ),
            ("ok", JsonValue::Bool(findings.is_empty())),
            (
                "refusal_code",
                refusal.map_or(JsonValue::Null, |code| {
                    JsonValue::str(format!("FDCARE-REF-{code:03}"))
                }),
            ),
            (
                "refusal_fix",
                entry.map_or(JsonValue::Null, |e| JsonValue::str(&e.fix_hint)),
            ),
            (
                "refusal_name",
                entry.map_or(JsonValue::Null, |e| JsonValue::str(&e.name)),
            ),
            ("rows", JsonValue::Array(rows.collect())),
            ("scanned", count(self.scan.files)),
            ("schedule", JsonValue::str(self.schedule.digest())),
            ("unmet", list(unmet)),
        ]);
        (
            exit,
            format!("{}\n", body.to_canonical_json()),
            String::new(),
        )
    }
}

fn object(fields: impl IntoIterator<Item = (&'static str, JsonValue)>) -> JsonValue {
    JsonValue::Object(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

fn count(n: usize) -> JsonValue {
    JsonValue::Int(n as i128)
}

/// One altered submission: its name, the refusal it earns, and every finding it must produce.
pub(crate) type Case = (
    &'static str,
    Option<u16>,
    &'static [(&'static str, &'static str)],
);

/// `code-drift` is separate: it alters what the code answers, once per row.
pub(crate) const CASES: [Case; 14] = [
    (
        "same-count-substitution",
        Some(232),
        &[("OPEN-FCST-1", "missing"), ("OPEN-FCST-2", "not-due")],
    ),
    ("missing-row", Some(232), &[("OPEN-FCST-4", "missing")]),
    ("other-default", Some(526), &[("OPEN-FCST-1", "default")]),
    ("agent-ruling", Some(526), &[("OPEN-DATA-2", "role")]),
    (
        "delegate-for-counsel",
        Some(526),
        &[("OPEN-DATA-9", "role")],
    ),
    ("unknown-role", Some(526), &[("OPEN-ATLAS-4", "role")]),
    ("missing-record", Some(232), &[("OPEN-DATA-1", "record")]),
    ("altered-record", Some(235), &[("OPEN-DEMAND-6", "digest")]),
    ("other-schedule", Some(235), &[("*", "schedule")]),
    ("verifier-stage", Some(526), &[("OPEN-TRUST-1", "stage")]),
    ("florida-reading", Some(526), &[("OPEN-TIME-2", "stage")]),
    ("closed-row", Some(526), &[("OPEN-GYM-7", "not-due")]),
    // A decision against the default is an answer. It keeps the exit closed without being a fault.
    ("counsel-denies", None, &[]),
    // Every row answered, on a curator's read that does not exist. It shows the check can be met.
    ("covered-control", None, &[]),
];

fn alter(check: &mut Check<'_>, case: &str) -> bool {
    match case {
        "same-count-substitution" => check.item("OPEN-FCST-1").due.id = "OPEN-FCST-2".to_owned(),
        "missing-row" => check
            .filed
            .items
            .retain(|item| item.due.id != "OPEN-FCST-4"),
        "other-default" => check.item("OPEN-FCST-1").due.default = "4 weeks".to_owned(),
        "agent-ruling" => check.item("OPEN-DATA-2").by = "agent".to_owned(),
        "delegate-for-counsel" => {
            let item = check.item("OPEN-DATA-9");
            item.answer = Answer::Ruling;
            item.by = "owner-delegate".to_owned();
        }
        "unknown-role" => check.item("OPEN-ATLAS-4").by = "contractor".to_owned(),
        "missing-record" => {
            check.item("OPEN-DATA-1").record = "planning/audits/absent.toml".to_owned()
        }
        "altered-record" => check.item("OPEN-DEMAND-6").blake3 = "0".repeat(64),
        "other-schedule" => check.filed.schedule = "0".repeat(64),
        "verifier-stage" => {
            let due = &mut check.item("OPEN-TRUST-1").due;
            due.owner = "verifier".to_owned();
            due.stage = "≤ M1, BD-309".to_owned();
        }
        "florida-reading" => check.item("OPEN-TIME-2").due.stage = "M1 FL".to_owned(),
        "closed-row" => {
            let mut item = check.item("OPEN-SUB-4").clone();
            item.due.id = "OPEN-GYM-7".to_owned();
            check.filed.items.push(item);
        }
        "counsel-denies" => {
            let item = check.item("OPEN-DATA-9");
            item.answer = Answer::Denial;
            item.by = "counsel".to_owned();
        }
        "covered-control" => {
            let record = FILED.to_owned();
            let blake3 = fs::read(check.root.join(FILED))
                .map(|bytes| b3(&bytes))
                .unwrap_or_default();
            let item = check.item("OPEN-TRUST-1");
            *item = Item {
                due: item.due.clone(),
                answer: Answer::Ruling,
                by: "law curator".to_owned(),
                date: "2026-12-13".to_owned(),
                record,
                blake3,
            };
        }
        _ => return false,
    }
    true
}

/// Alter what the code answers, one row at a time, and count how many the check reports.
fn drift(check: &mut Check<'_>) -> (i32, String, String) {
    let mut missed = Vec::new();
    for probe in &PROBES {
        let kept = check
            .observed
            .insert(probe.id, Ok(probe.drifted.to_owned()));
        let findings = check.judge();
        if !matches!(&findings[..], [only] if only.id == probe.id && only.kind == "code") {
            missed.push(JsonValue::str(probe.id));
        }
        if let Some(kept) = kept {
            check.observed.insert(probe.id, kept);
        }
    }
    let exit = i32::from(!missed.is_empty());
    let body = object([
        ("altered", count(PROBES.len())),
        ("case", JsonValue::str("code-drift")),
        ("missed", JsonValue::Array(missed)),
        ("ok", JsonValue::Bool(exit == 0)),
    ]);
    (
        exit,
        format!("{}\n", body.to_canonical_json()),
        String::new(),
    )
}

/// `evidence-m0 --due [CASE]`.
pub(super) fn execute(root: &Path, case: Option<&str>) -> (i32, String, String) {
    let mut check = match Check::load(root) {
        Ok(check) => check,
        Err(e) => return (1, String::new(), format!("evidence-m0 --due: {e}\n")),
    };
    match case {
        None => check.answer(None),
        Some("code-drift") => drift(&mut check),
        Some(name) => {
            if alter(&mut check, name) {
                check.answer(case)
            } else {
                (
                    2,
                    String::new(),
                    format!("evidence-m0 --due: no case `{name}`\n"),
                )
            }
        }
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

    fn table() -> String {
        fs::read_to_string(root().join(SCHEDULE)).expect("the plan's register")
    }

    #[test]
    fn the_register_gives_each_role_its_own_stage() {
        let found = schedule(&table()).expect("the register parses");
        assert_eq!(
            (found.due.len(), found.closed.len(), found.later.len()),
            (23, 6, 151)
        );
        let due = |id: &str| found.due.iter().find(|due| due.id == id).expect("due");
        assert_eq!(
            (
                due("OPEN-TRUST-1").owner.as_str(),
                due("OPEN-TRUST-1").stage.as_str()
            ),
            ("curator", "M0 wk 2 (Assumed)")
        );
        assert_eq!(
            (
                due("OPEN-TIME-2").owner.as_str(),
                due("OPEN-TIME-2").stage.as_str()
            ),
            ("§24", "M0 TX")
        );
        assert_eq!(due("OPEN-DET-2").owner, "lead operator, §29");
        assert!(found.later.contains(MOVED_LATER));
        assert!(found.closed["OPEN-LIC-1a"].starts_with("ODR-08"));
    }

    #[test]
    fn a_damaged_register_is_refused() {
        let table = table();
        let row = table
            .lines()
            .find(|line| line.starts_with("| OPEN-FCST-1 "))
            .expect("a row");
        for (damaged, why) in [
            (table.replace(row, &format!("{row}\n{row}")), "two rows"),
            (
                table.replace(row, "| OPEN-FCST-1 | WONDER | 12 weeks |"),
                "3 cells",
            ),
            (
                table.replace(row, "| OPEN-FCST-1 | WONDER | §14 | 12 weeks |"),
                "no due stage",
            ),
            (
                table.replace(row, "| OPEN-FCST-1 | WONDER | §14, M0 | 12 weeks |"),
                "names no owner",
            ),
            (
                table.replace(
                    row,
                    "| OPEN-FCST-1 | WONDER | §14 · M0 TX; M0 FL | 12 weeks |",
                ),
                "M0 twice",
            ),
            (String::new(), "no OPEN row"),
        ] {
            let refused = schedule(&damaged).expect_err(why);
            assert!(refused.contains(why), "{refused}");
        }
    }

    #[test]
    fn the_filed_answers_match_the_code_and_leave_the_curators_read_open() {
        let check = Check::load(root()).expect("the check loads");
        assert_eq!(check.judge(), []);
        assert!(check.scan.files > 100, "{:?}", check.scan);
        let unmet = check.unmet();
        assert_eq!(
            unmet.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            ["OPEN-TRUST-1"]
        );
        assert_eq!(gaps(root()), [format!("OPEN-TRUST-1: {}", unmet[0].1)]);
    }

    #[test]
    fn each_altered_submission_gives_exactly_its_own_findings() {
        for (name, refusal, expected) in CASES {
            let mut check = Check::load(root()).expect("the check loads");
            assert!(alter(&mut check, name), "{name}");
            let findings = check.judge();
            let seen: Vec<(&str, &str)> =
                findings.iter().map(|f| (f.id.as_str(), f.kind)).collect();
            assert_eq!(seen, expected, "{name}: {findings:?}");
            assert_eq!(findings.first().and_then(|f| f.refusal), refusal, "{name}");
        }
        let mut check = Check::load(root()).expect("the check loads");
        assert!(!alter(&mut check, "no-such-case"));
        assert_eq!(check.judge(), []);
    }

    #[test]
    fn a_denial_and_an_open_row_both_keep_the_exit_closed() {
        let mut check = Check::load(root()).expect("the check loads");
        assert!(alter(&mut check, "counsel-denies"));
        let unmet: Vec<String> = check
            .unmet()
            .into_iter()
            .map(|(id, _)| id.to_owned())
            .collect();
        assert!(
            unmet.contains(&"OPEN-DATA-9".to_owned()) && unmet.contains(&"OPEN-TRUST-1".to_owned())
        );
        let mut check = Check::load(root()).expect("the check loads");
        assert!(alter(&mut check, "covered-control"));
        assert!(check.unmet().is_empty());
        assert!(check.answer(None).1.contains("\"met\":true"));
    }

    #[test]
    fn code_that_drifts_from_any_default_is_reported() {
        let mut check = Check::load(root()).expect("the check loads");
        let (exit, out, _) = drift(&mut check);
        assert_eq!(exit, 0, "{out}");
        assert!(
            out.contains("\"altered\":23") && out.contains("\"missed\":[]"),
            "{out}"
        );
        assert_eq!(check.judge(), [], "every answer was put back");
        check.observed.remove("OPEN-DATA-7");
        assert_eq!(check.judge().len(), 1);
    }

    #[test]
    fn unknown_answers_and_fields_do_not_parse() {
        let text = fs::read_to_string(root().join(FILED)).expect("the filed answers");
        assert!(filed(&text).is_ok());
        for (from, to, why) in [
            ("answer = \"open\"", "answer = \"waived\"", "waits_for"),
            (
                "answer = \"ruling\"",
                "answer = \"approved\"",
                "unknown answer",
            ),
            ("milestone = \"M0\"", "milestone = \"M1\"", "for M0"),
            (
                "answer = \"default\"\n",
                "answer = \"default\"\npermission = \"granted\"\n",
                "unknown key",
            ),
        ] {
            let refused = filed(&text.replacen(from, to, 1)).expect_err(why);
            assert!(refused.contains(why), "{refused}");
        }
    }

    #[test]
    fn crate_root_files_do_not_change_the_scan_or_mask_a_broken_source_tree()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!(
            "fdcare-due-scan-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let crates = root.join("crates");
        let nested = crates.join("sample/src/nested");
        fs::create_dir_all(&nested)?;
        fs::write(nested.join("sample.rs"), "const N: usize = 3_143;")?;
        let clean = Scan::of(&root)?;
        assert_eq!((clean.files, clean.unit_counts), (1, 1));

        fs::write(crates.join(".DS_Store"), [0xff, 0])?;
        fs::write(crates.join("README.md"), "ordinary file")?;
        fs::create_dir(crates.join("no-src"))?;
        assert_eq!(Scan::of(&root)?, clean);

        let other = crates.join("second");
        fs::create_dir(&other)?;
        fs::write(other.join("src"), "expected a directory")?;
        let error = Scan::of(&root).unwrap_err();
        assert!(error.starts_with("crates/second/src:"), "{error}");
        Ok(())
    }

    #[test]
    fn a_number_inside_a_digest_or_a_longer_number_is_not_a_count() {
        assert!(holds_number("counties = 3143", "3143"));
        assert!(holds_number("[3_143, 2]", "3_143"));
        for text in ["a3143b", "13143", "3143_000", "0.3143", "3143.5"] {
            assert!(!holds_number(text, "3143"), "{text}");
        }
        let mut scan = Scan::default();
        scan.add("crates/x/src/a.rs", "const BLOCK_GROUPS: u32 = 242_335;");
        scan.add("closures/ingest/src/a.rs", "\"https://wonder.cdc.gov/\"");
        scan.add(
            "registries/a.toml",
            concat!("host = \"water", "services.usgs.gov\""),
        );
        assert_eq!(
            scan,
            Scan {
                files: 3,
                retired_host: 1,
                wonder_fetchers: 1,
                unit_counts: 1
            }
        );
    }
}
