//! `xtask check-verifier-route`: the GATE-LAW-VERIFIER-00 M0 evidence-route record (plan §24.8, §35.2, §39.2;
//! ODR-06; BD-004).
//!
//! A law pack becomes `Verified` only when a named, non-author human verifier (ODR-06: an external attorney
//! licensed in the wedge state) checks it. At M0 none is engaged, so the record selects the
//! `SyntheticAssumed` route: every pack stays `Synthetic`/`Assumed`, every lane `Sim`, and the gate is re-recorded
//! (never edited) at engagement under BD-309, due by M1 exit, with OPEN-OWNER-LAW-1 left open.
//!
//! This module validates `gate_records/GATE-LAW-VERIFIER-00.toml` against those rules *and* against the law
//! edition registry (`registries/editions/**.toml`): every registered edition must appear in the record with the
//! label its own file declares, so an edition relabelled `Verified` without a verifier is caught at the source.
//! It never names or invents a verifier.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::toml_lite::{self, Value};

/// Repository-relative path of the gate record.
pub const RECORD_PATH: &str = "gate_records/GATE-LAW-VERIFIER-00.toml";
/// Repository-relative root of the law edition registry.
pub const EDITIONS_DIR: &str = "registries/editions";
/// Repository-relative JSONL log written by the check.
pub const LOG_PATH: &str = "target/test-logs/verifier-route.jsonl";
/// The gate this record carries.
pub const GATE_ID: &str = "GATE-LAW-VERIFIER-00";
/// The bead that re-records the gate at verifier engagement (ODR-06).
pub const REREC_BEAD: &str = "BD-309";

/// Evidence route selected by the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// No non-author verifier: every pack `Synthetic`/`Assumed`, every lane `Sim`.
    SyntheticAssumed,
    /// A named non-author verifier is engaged; packs may be `Verified`.
    Verified,
}

impl Route {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "SyntheticAssumed" => Some(Self::SyntheticAssumed),
            "Verified" => Some(Self::Verified),
            _ => None,
        }
    }
}

/// A named verifier; required for the `Verified` route and absent at M0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedVerifier {
    pub name: String,
    pub bar_state: String,
    pub bar_number: String,
    pub engaged_on: String,
    pub non_author: bool,
}

/// One law pack (edition) and the label the record gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackLabel {
    pub edition_id: String,
    pub label: String,
}

/// One lane (jurisdiction × world) the route admits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lane {
    pub jurisdiction: String,
    pub world: String,
}

/// Parsed GATE-LAW-VERIFIER-00 record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifierRouteRecord {
    pub gate_id: String,
    pub milestone: String,
    pub effect: String,
    pub route: String,
    pub ruler: String,
    pub ruled_on: String,
    pub command: String,
    pub verifier_engaged: bool,
    pub verifier: Option<NamedVerifier>,
    pub packs: Vec<PackLabel>,
    pub lanes: Vec<Lane>,
    pub rerecord_bead: String,
    pub rerecord_due: String,
    pub open_owner_law_1: String,
    pub prepared_status: String,
}

/// One edition as declared by its registry file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditionLabel {
    pub edition_id: String,
    pub jurisdiction: String,
    pub label: String,
}

/// A rule the record breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    WrongGate(String),
    WrongMilestone(String),
    WrongEffect(String),
    UnknownRoute(String),
    MissingRuler,
    BadDate(String),
    VerifiedWithoutNamedVerifier,
    VerifierNotNonAuthor,
    EngagedVerifierNotRerecorded,
    PackNotSyntheticOrAssumed { edition_id: String, label: String },
    NonSimLane { jurisdiction: String, world: String },
    RealLane { jurisdiction: String },
    MissingRerecordPointer,
    OwnerLaw1Closed(String),
    NoPacks,
    NoLanes,
    PackNotInRegistry(String),
    RegistryEditionMissing(String),
    PackLabelMismatch { edition_id: String, record: String, registry: String },
    DuplicatePack(String),
    PreparedNotMarked(String),
}

impl Violation {
    /// Stable machine code for logs and tests.
    pub fn code(&self) -> &'static str {
        match self {
            Self::WrongGate(_) => "wrong_gate",
            Self::WrongMilestone(_) => "wrong_milestone",
            Self::WrongEffect(_) => "wrong_effect",
            Self::UnknownRoute(_) => "unknown_route",
            Self::MissingRuler => "missing_ruler",
            Self::BadDate(_) => "bad_date",
            Self::VerifiedWithoutNamedVerifier => "verified_without_named_verifier",
            Self::VerifierNotNonAuthor => "verifier_not_non_author",
            Self::EngagedVerifierNotRerecorded => "engaged_verifier_not_rerecorded",
            Self::PackNotSyntheticOrAssumed { .. } => "pack_not_synthetic_or_assumed",
            Self::NonSimLane { .. } => "non_sim_lane",
            Self::RealLane { .. } => "real_lane",
            Self::MissingRerecordPointer => "missing_rerecord_pointer",
            Self::OwnerLaw1Closed(_) => "owner_law_1_closed",
            Self::NoPacks => "no_packs",
            Self::NoLanes => "no_lanes",
            Self::PackNotInRegistry(_) => "pack_not_in_registry",
            Self::RegistryEditionMissing(_) => "registry_edition_missing",
            Self::PackLabelMismatch { .. } => "pack_label_mismatch",
            Self::DuplicatePack(_) => "duplicate_pack",
            Self::PreparedNotMarked(_) => "prepared_not_marked",
        }
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongGate(g) => write!(f, "gate id is '{g}', expected {GATE_ID}"),
            Self::WrongMilestone(m) => write!(f, "milestone is '{m}', expected M0"),
            Self::WrongEffect(e) => write!(f, "effect class is '{e}', expected sel"),
            Self::UnknownRoute(r) => write!(f, "route '{r}' is neither SyntheticAssumed nor Verified"),
            Self::MissingRuler => write!(f, "the record names no ruler"),
            Self::BadDate(d) => write!(f, "ruled_on '{d}' is not an ISO date"),
            Self::VerifiedWithoutNamedVerifier => {
                write!(f, "a Verified route requires a named verifier with bar state, bar number and engagement date")
            }
            Self::VerifierNotNonAuthor => write!(f, "the verifier must be a non-author (ODR-06)"),
            Self::EngagedVerifierNotRerecorded => {
                write!(f, "a verifier is engaged but the route is still SyntheticAssumed: re-record under {REREC_BEAD}")
            }
            Self::PackNotSyntheticOrAssumed { edition_id, label } => {
                write!(f, "pack {edition_id} is labelled '{label}' under the SyntheticAssumed route")
            }
            Self::NonSimLane { jurisdiction, world } => {
                write!(f, "lane {jurisdiction} is '{world}' under the SyntheticAssumed route; every lane must be Sim")
            }
            Self::RealLane { jurisdiction } => write!(f, "lane {jurisdiction} is Real; Real deployment is closed (325)"),
            Self::MissingRerecordPointer => {
                write!(f, "the record must name the re-record bead ({REREC_BEAD}) and its due milestone")
            }
            Self::OwnerLaw1Closed(s) => write!(f, "OPEN-OWNER-LAW-1 is '{s}'; it stays open until engagement"),
            Self::NoPacks => write!(f, "the record lists no packs"),
            Self::NoLanes => write!(f, "the record lists no lanes"),
            Self::PackNotInRegistry(e) => write!(f, "pack {e} is not in {EDITIONS_DIR}"),
            Self::RegistryEditionMissing(e) => write!(f, "registered edition {e} is missing from the record"),
            Self::PackLabelMismatch { edition_id, record, registry } => write!(
                f,
                "pack {edition_id} is '{record}' in the record but '{registry}' in its edition file"
            ),
            Self::DuplicatePack(e) => write!(f, "pack {e} is listed twice"),
            Self::PreparedNotMarked(s) => {
                write!(f, "agent-prepared inputs must be marked 'prepared', found '{s}'")
            }
        }
    }
}

fn s(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or_default().trim().to_string()
}

/// Parse the record text.
pub fn parse_record(text: &str) -> Result<VerifierRouteRecord, String> {
    let doc = toml_lite::parse(text).map_err(|e| e.to_string())?;
    let gate = doc.get("gate").ok_or("missing [gate] table")?;
    let rerecord = doc.get("rerecord");
    let verifier = match doc.get("verifier") {
        None => None,
        Some(v) => {
            let non_author = match v.get("non_author") {
                None => false,
                Some(raw) => raw
                    .as_bool()
                    .ok_or("verifier.non_author must be a boolean")?,
            };
            Some(NamedVerifier {
                name: s(v.get("name")),
                bar_state: s(v.get("bar_state")),
                bar_number: s(v.get("bar_number")),
                engaged_on: s(v.get("engaged_on")),
                non_author,
            })
        }
    };
    let verifier_engaged = match gate.get("verifier_engaged") {
        None => false,
        Some(raw) => raw
            .as_bool()
            .ok_or("gate.verifier_engaged must be a boolean")?,
    };
    let tables = |key: &str| -> Vec<Value> {
        doc.get(key).and_then(Value::as_array).map(<[Value]>::to_vec).unwrap_or_default()
    };
    let packs = tables("pack")
        .iter()
        .map(|p| PackLabel { edition_id: s(p.get("edition_id")), label: s(p.get("label")) })
        .collect();
    let lanes = tables("lane")
        .iter()
        .map(|l| Lane { jurisdiction: s(l.get("jurisdiction")), world: s(l.get("world")) })
        .collect();
    Ok(VerifierRouteRecord {
        gate_id: s(gate.get("id")),
        milestone: s(gate.get("milestone")),
        effect: s(gate.get("effect")),
        route: s(gate.get("route")),
        ruler: s(gate.get("ruler")),
        ruled_on: s(gate.get("ruled_on")),
        command: s(gate.get("command")),
        verifier_engaged,
        verifier,
        packs,
        lanes,
        rerecord_bead: s(rerecord.and_then(|r| r.get("bead"))),
        rerecord_due: s(rerecord.and_then(|r| r.get("due"))),
        open_owner_law_1: s(rerecord.and_then(|r| r.get("open_owner_law_1"))),
        prepared_status: s(doc.get_path(&["prepared", "status"])),
    })
}

/// Load every edition file under `registries/editions/` (recursively, `*.toml`), sorted by id.
pub fn load_editions(repo_root: &Path) -> Result<Vec<EditionLabel>, String> {
    let mut files = Vec::new();
    collect_toml(&repo_root.join(EDITIONS_DIR), &mut files)?;
    let mut out = Vec::new();
    for path in files {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let doc = toml_lite::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let edition_id = s(doc.get("id"));
        if edition_id.is_empty() {
            return Err(format!("{}: edition has no id", path.display()));
        }
        out.push(EditionLabel {
            edition_id,
            jurisdiction: s(doc.get("jurisdiction")),
            label: s(doc.get("verification")),
        });
    }
    out.sort_by(|a, b| a.edition_id.cmp(&b.edition_id));
    Ok(out)
}

fn collect_toml(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_toml(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "toml") {
            out.push(p);
        }
    }
    Ok(())
}

fn is_iso_date(d: &str) -> bool {
    let b = d.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| d[r].parse::<u32>().ok();
    matches!((num(0..4), num(5..7), num(8..10)), (Some(_), Some(m), Some(day)) if (1..=12).contains(&m) && (1..=31).contains(&day))
}

/// Validate a record against the route rules and the edition registry.
pub fn validate(rec: &VerifierRouteRecord, editions: &[EditionLabel]) -> Vec<Violation> {
    let mut v = Vec::new();
    if rec.gate_id != GATE_ID {
        v.push(Violation::WrongGate(rec.gate_id.clone()));
    }
    if rec.milestone != "M0" {
        v.push(Violation::WrongMilestone(rec.milestone.clone()));
    }
    if rec.effect != "sel" {
        v.push(Violation::WrongEffect(rec.effect.clone()));
    }
    if rec.ruler.is_empty() {
        v.push(Violation::MissingRuler);
    }
    if !is_iso_date(&rec.ruled_on) {
        v.push(Violation::BadDate(rec.ruled_on.clone()));
    }
    if rec.prepared_status != "prepared" {
        v.push(Violation::PreparedNotMarked(rec.prepared_status.clone()));
    }
    if rec.rerecord_bead != REREC_BEAD || rec.rerecord_due.is_empty() {
        v.push(Violation::MissingRerecordPointer);
    }
    if rec.packs.is_empty() {
        v.push(Violation::NoPacks);
    }
    if rec.lanes.is_empty() {
        v.push(Violation::NoLanes);
    }
    for lane in &rec.lanes {
        if lane.world == "Real" {
            v.push(Violation::RealLane { jurisdiction: lane.jurisdiction.clone() });
        }
    }

    match Route::parse(&rec.route) {
        None => v.push(Violation::UnknownRoute(rec.route.clone())),
        Some(Route::Verified) => match &rec.verifier {
            Some(ver)
                if !ver.name.is_empty()
                    && !ver.bar_state.is_empty()
                    && !ver.bar_number.is_empty()
                    && is_iso_date(&ver.engaged_on) =>
            {
                if !ver.non_author {
                    v.push(Violation::VerifierNotNonAuthor);
                }
            }
            _ => v.push(Violation::VerifiedWithoutNamedVerifier),
        },
        Some(Route::SyntheticAssumed) => {
            if rec.verifier_engaged || rec.verifier.is_some() {
                v.push(Violation::EngagedVerifierNotRerecorded);
            }
            for p in &rec.packs {
                if p.label != "Synthetic" && p.label != "Assumed" {
                    v.push(Violation::PackNotSyntheticOrAssumed {
                        edition_id: p.edition_id.clone(),
                        label: p.label.clone(),
                    });
                }
            }
            for lane in &rec.lanes {
                if lane.world != "Sim" && lane.world != "Real" {
                    v.push(Violation::NonSimLane {
                        jurisdiction: lane.jurisdiction.clone(),
                        world: lane.world.clone(),
                    });
                }
            }
            if rec.open_owner_law_1 != "open" {
                v.push(Violation::OwnerLaw1Closed(rec.open_owner_law_1.clone()));
            }
        }
    }

    let mut seen = std::collections::BTreeSet::new();
    for p in &rec.packs {
        if !seen.insert(p.edition_id.as_str()) {
            v.push(Violation::DuplicatePack(p.edition_id.clone()));
        }
        match editions.iter().find(|e| e.edition_id == p.edition_id) {
            None => v.push(Violation::PackNotInRegistry(p.edition_id.clone())),
            Some(e) if e.label != p.label => v.push(Violation::PackLabelMismatch {
                edition_id: p.edition_id.clone(),
                record: p.label.clone(),
                registry: e.label.clone(),
            }),
            Some(_) => {}
        }
    }
    for e in editions {
        if !rec.packs.iter().any(|p| p.edition_id == e.edition_id) {
            v.push(Violation::RegistryEditionMissing(e.edition_id.clone()));
        }
    }
    v
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// `xtask check-verifier-route [--record <path>] [--log <path>]`.
/// Exit 0 when the record holds, 1 on any violation, 2 on usage or read/parse errors.
pub fn execute_check_verifier_route_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let mut record_path: Option<PathBuf> = None;
    let mut log_path: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--record" => {
                if record_path.is_some() {
                    return (2, String::new(), "check-verifier-route: duplicate --record\n".into());
                }
                let Some(p) = args
                    .get(i + 1)
                    .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                else {
                    return (2, String::new(), "check-verifier-route: missing path after --record\n".into());
                };
                record_path = Some(PathBuf::from(p));
                i += 2;
            }
            "--log" => {
                if log_path.is_some() {
                    return (2, String::new(), "check-verifier-route: duplicate --log\n".into());
                }
                let Some(p) = args
                    .get(i + 1)
                    .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                else {
                    return (2, String::new(), "check-verifier-route: missing path after --log\n".into());
                };
                log_path = Some(PathBuf::from(p));
                i += 2;
            }
            "-h" | "--help" | "help" => {
                return (0, "Usage: xtask check-verifier-route [--record <path>] [--log <path>]\n".into(), String::new());
            }
            other => return (2, String::new(), format!("check-verifier-route: unexpected argument '{other}'\n")),
        }
    }
    let record_path = record_path.unwrap_or_else(|| repo_root.join(RECORD_PATH));
    let log_path = log_path.unwrap_or_else(|| repo_root.join(LOG_PATH));
    let text = match fs::read_to_string(&record_path) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("check-verifier-route: {}: {e}\n", record_path.display())),
    };
    let rec = match parse_record(&text) {
        Ok(r) => r,
        Err(e) => return (2, String::new(), format!("check-verifier-route: {}: {e}\n", record_path.display())),
    };
    let editions = match load_editions(repo_root) {
        Ok(e) => e,
        Err(e) => return (2, String::new(), format!("check-verifier-route: {e}\n")),
    };
    let violations = validate(&rec, &editions);

    let mut log = String::new();
    for p in &rec.packs {
        let registry = editions.iter().find(|e| e.edition_id == p.edition_id).map_or("", |e| e.label.as_str());
        log.push_str(&format!(
            "{{\"gate\":\"{GATE_ID}\",\"check\":\"pack\",\"edition_id\":\"{}\",\"label\":\"{}\",\"registry_label\":\"{}\"}}\n",
            json_escape(&p.edition_id),
            json_escape(&p.label),
            json_escape(registry)
        ));
    }
    for l in &rec.lanes {
        log.push_str(&format!(
            "{{\"gate\":\"{GATE_ID}\",\"check\":\"lane\",\"jurisdiction\":\"{}\",\"world\":\"{}\"}}\n",
            json_escape(&l.jurisdiction),
            json_escape(&l.world)
        ));
    }
    for v in &violations {
        log.push_str(&format!(
            "{{\"gate\":\"{GATE_ID}\",\"check\":\"violation\",\"code\":\"{}\",\"detail\":\"{}\"}}\n",
            v.code(),
            json_escape(&v.to_string())
        ));
    }
    let status = if violations.is_empty() { "pass" } else { "fail" };
    log.push_str(&format!(
        "{{\"gate\":\"{GATE_ID}\",\"summary\":true,\"route\":\"{}\",\"packs\":{},\"editions\":{},\"lanes\":{},\"violations\":{},\"status\":\"{status}\"}}\n",
        json_escape(&rec.route),
        rec.packs.len(),
        editions.len(),
        rec.lanes.len(),
        violations.len()
    ));
    if let Err(e) = crate::stack::validate_writable_output_path(&log_path) {
        return (2, String::new(), format!("check-verifier-route: {e}\n"));
    }
    if let Some(dir) = log_path.parent()
        && !dir.as_os_str().is_empty()
        && let Err(e) = fs::create_dir_all(dir)
    {
        return (2, String::new(), format!("check-verifier-route: create {}: {e}\n", dir.display()));
    }
    if let Err(e) = fs::write(&log_path, log) {
        return (2, String::new(), format!("check-verifier-route: write {}: {e}\n", log_path.display()));
    }

    if violations.is_empty() {
        let sims = rec.lanes.iter().filter(|l| l.world == "Sim").count();
        (
            0,
            format!(
                "ok: check-verifier-route (route={}, packs={}/{} labelled per registry, lanes_sim={}/{}, rerecord={} due {}, open_owner_law_1={}, log={})\n",
                rec.route,
                rec.packs.len(),
                editions.len(),
                sims,
                rec.lanes.len(),
                rec.rerecord_bead,
                rec.rerecord_due,
                rec.open_owner_law_1,
                log_path.display()
            ),
            String::new(),
        )
    } else {
        let mut err = String::new();
        for v in &violations {
            err.push_str(&format!("{GATE_ID} [{}]: {v}\n", v.code()));
        }
        (1, String::new(), err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real_repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives under workspace root")
            .to_path_buf()
    }

    fn real_record() -> VerifierRouteRecord {
        let text = fs::read_to_string(real_repo_root().join(RECORD_PATH)).expect("gate record exists");
        parse_record(&text).expect("gate record parses")
    }

    fn real_editions() -> Vec<EditionLabel> {
        load_editions(&real_repo_root()).expect("edition registry loads")
    }

    fn codes(v: &[Violation]) -> Vec<&'static str> {
        v.iter().map(Violation::code).collect()
    }

    #[test]
    fn real_record_selects_synthetic_route_and_matches_edition_registry() {
        let rec = real_record();
        let editions = real_editions();
        assert!(!editions.is_empty(), "the TX Synthetic preneed edition is registered");
        assert_eq!(Route::parse(&rec.route), Some(Route::SyntheticAssumed));
        assert!(rec.verifier.is_none() && !rec.verifier_engaged, "no verifier is named at M0");
        assert_eq!(validate(&rec, &editions), Vec::<Violation>::new());
        assert_eq!(rec.packs.len(), editions.len());
    }

    #[test]
    fn verified_route_without_named_verifier_is_refused() {
        let mut rec = real_record();
        rec.route = "Verified".into();
        assert!(codes(&validate(&rec, &real_editions())).contains(&"verified_without_named_verifier"));

        rec.verifier = Some(NamedVerifier {
            name: "A. Attorney".into(),
            bar_state: "TX".into(),
            bar_number: String::new(),
            engaged_on: "2027-01-15".into(),
            non_author: true,
        });
        assert!(
            codes(&validate(&rec, &real_editions())).contains(&"verified_without_named_verifier"),
            "a verifier without a bar number is not named"
        );
        if let Some(v) = rec.verifier.as_mut() {
            v.bar_number = "24000000".into();
        }
        assert!(!codes(&validate(&rec, &real_editions())).contains(&"verified_without_named_verifier"));
        if let Some(v) = rec.verifier.as_mut() {
            v.non_author = false;
        }
        assert!(codes(&validate(&rec, &real_editions())).contains(&"verifier_not_non_author"));
    }

    #[test]
    fn synthetic_route_with_verified_pack_is_refused() {
        let mut rec = real_record();
        rec.packs[0].label = "Verified".into();
        let got = codes(&validate(&rec, &real_editions()));
        assert!(got.contains(&"pack_not_synthetic_or_assumed"), "{got:?}");
        assert!(got.contains(&"pack_label_mismatch"), "record must agree with the edition file: {got:?}");

        let mut editions = real_editions();
        editions[0].label = "Verified".into();
        let got = codes(&validate(&rec, &editions));
        assert!(
            got.contains(&"pack_not_synthetic_or_assumed"),
            "an edition file relabelled Verified with a matching record is still refused: {got:?}"
        );
    }

    #[test]
    fn synthetic_route_requires_every_lane_sim_and_real_is_always_refused() {
        let mut rec = real_record();
        rec.lanes.push(Lane { jurisdiction: "US-FL".into(), world: "Shadow".into() });
        assert!(codes(&validate(&rec, &real_editions())).contains(&"non_sim_lane"));

        rec.lanes.pop();
        rec.lanes.push(Lane { jurisdiction: "US-TX".into(), world: "Real".into() });
        assert!(codes(&validate(&rec, &real_editions())).contains(&"real_lane"));
        rec.route = "Verified".into();
        assert!(codes(&validate(&rec, &real_editions())).contains(&"real_lane"), "Real is closed on every route");
    }

    #[test]
    fn record_must_name_rerecord_bead_and_due_milestone() {
        let mut rec = real_record();
        rec.rerecord_due.clear();
        assert!(codes(&validate(&rec, &real_editions())).contains(&"missing_rerecord_pointer"));
        let mut rec = real_record();
        rec.rerecord_bead = "BD-999".into();
        assert!(codes(&validate(&rec, &real_editions())).contains(&"missing_rerecord_pointer"));
        let mut rec = real_record();
        rec.open_owner_law_1 = "closed".into();
        assert!(codes(&validate(&rec, &real_editions())).contains(&"owner_law_1_closed"));
    }

    #[test]
    fn registry_and_record_must_list_the_same_editions() {
        let mut rec = real_record();
        let dropped = rec.packs.remove(0);
        let got = validate(&rec, &real_editions());
        assert!(got.contains(&Violation::RegistryEditionMissing(dropped.edition_id.clone())), "{got:?}");

        let mut rec = real_record();
        rec.packs.push(PackLabel { edition_id: "US-FL-PRENEED-2027".into(), label: "Synthetic".into() });
        assert!(codes(&validate(&rec, &real_editions())).contains(&"pack_not_in_registry"));
        rec.packs.push(rec.packs[0].clone());
        assert!(codes(&validate(&rec, &real_editions())).contains(&"duplicate_pack"));
    }

    #[test]
    fn engaged_verifier_and_unmarked_inputs_and_header_fields_are_refused() {
        let mut rec = real_record();
        rec.verifier_engaged = true;
        assert!(codes(&validate(&rec, &real_editions())).contains(&"engaged_verifier_not_rerecorded"));

        let mut rec = real_record();
        rec.prepared_status = "performed".into();
        rec.ruler.clear();
        rec.ruled_on = "2026-13-01".into();
        rec.effect = "Blocks".into();
        rec.route = "Unverified".into();
        let got = codes(&validate(&rec, &real_editions()));
        for want in ["prepared_not_marked", "missing_ruler", "bad_date", "wrong_effect", "unknown_route"] {
            assert!(got.contains(&want), "missing {want} in {got:?}");
        }
    }

    #[test]
    fn subcommand_passes_on_the_real_record_and_fails_on_a_planted_one() {
        let root = real_repo_root();
        let dir = root.join("target/test-logs/verifier-route-unit");
        fs::create_dir_all(&dir).expect("scratch dir");
        let log = dir.join("verifier-route.jsonl");
        let args = |rec: &Path| -> Vec<String> {
            vec!["--record".into(), rec.display().to_string(), "--log".into(), log.display().to_string()]
        };

        let (code, out, err) = execute_check_verifier_route_subcommand(&args(&root.join(RECORD_PATH)), &root);
        assert_eq!(code, 0, "stderr: {err}");
        assert!(out.starts_with("ok: check-verifier-route (route=SyntheticAssumed"), "{out}");
        let logged = fs::read_to_string(&log).expect("log written");
        assert!(logged.lines().last().is_some_and(|l| l.contains("\"status\":\"pass\"")), "{logged}");

        let planted = fs::read_to_string(root.join(RECORD_PATH))
            .expect("record")
            .replace("label = \"Synthetic\"", "label = \"Verified\"");
        let planted_path = dir.join("planted-verified-pack.toml");
        fs::write(&planted_path, planted).expect("write planted");
        let (code, _, err) = execute_check_verifier_route_subcommand(&args(&planted_path), &root);
        assert_eq!(code, 1);
        assert!(err.contains("[pack_not_synthetic_or_assumed]"), "{err}");
        let logged = fs::read_to_string(&log).expect("log written");
        assert!(logged.contains("\"code\":\"pack_label_mismatch\""), "{logged}");

        let (code, _, _) = execute_check_verifier_route_subcommand(&["--bogus".into()], &root);
        assert_eq!(code, 2);
        let (c_dup, _, _) = execute_check_verifier_route_subcommand(
            &[
                "--record".into(),
                "a".into(),
                "--record".into(),
                "b".into(),
            ],
            &root,
        );
        assert_eq!(c_dup, 2);

        // Non-boolean verifier_engaged or non_author must fail closed during parse_record.
        let bad_engaged = fs::read_to_string(root.join(RECORD_PATH))
            .expect("record")
            .replace("verifier_engaged = false", "verifier_engaged = \"true\"");
        let perr = parse_record(&bad_engaged).expect_err("non-bool verifier_engaged must fail");
        assert!(perr.contains("verifier_engaged"), "{perr}");

        let bad_non_author = format!(
            "{}\n[verifier]\nname = \"Jane\"\nbar_state = \"TX\"\nbar_number = \"1\"\nengaged_on = \"2026-12-01\"\nnon_author = \"true\"\n",
            fs::read_to_string(root.join(RECORD_PATH)).expect("record")
        );
        let nerr = parse_record(&bad_non_author).expect_err("non-bool non_author must fail");
        assert!(nerr.contains("non_author"), "{nerr}");

        #[cfg(unix)]
        {
            let target = dir.join("symlink-target.jsonl");
            let link = dir.join("symlink-log.jsonl");
            let _ = fs::remove_file(&link);
            fs::write(&target, "preserve\n").expect("write target");
            std::os::unix::fs::symlink(&target, &link).expect("symlink log");
            let (c_sym, _, err_sym) = execute_check_verifier_route_subcommand(
                &[
                    "--record".into(),
                    root.join(RECORD_PATH).display().to_string(),
                    "--log".into(),
                    link.display().to_string(),
                ],
                &root,
            );
            assert_eq!(c_sym, 2);
            assert!(err_sym.contains("symlink"), "{err_sym}");
            assert_eq!(fs::read_to_string(&target).expect("target intact"), "preserve\n");
            let _ = fs::remove_file(&link);
        }
    }
}
