//! Claim steps of `e2e:m0-reads-core` (BD-058, plan §7.6, §8.7).
//!
//! The `fdcare-lab --m0-reads-seed` partition commits claims derived from the real week-1 tape in
//! `CELL-CLAIM` and records four of their ids in `ids.txt`: the StatCan snapshot-age leaf, the
//! oldest-age derived claim, the StatCan A2 none-found claim, and a forged copy of that absence
//! body with its colour byte raised. These phases run every wired claim read against them through
//! the real `fdcare` binary (via [`crate::m0_reads`]), including the forged claim refusing `238`,
//! a not-yet-available and an out-of-validity `--as-of` (`108`, `200`), a claim with no absence
//! class (`209`) and a one-digit-off id (`346` naming the nearest). The ledger head and partition
//! bytes are checked unchanged by the existing `head-unchanged` and `audit-no-writes` steps,
//! which the claim steps run before.
//!
//! No week-1 claim has a unit a registered card converts, so `units map` reads a second partition
//! (`fdcare-lab --m0-reads-seed <dir> --units-probe`) holding two Sim cooler-probe readings: 40.0
//! degF and 4.4 degC. The units steps convert each through CONST-DEG-F-TO-C, forward and inverse,
//! refuse a card that would chain through another unit (`104`) and a call without `--dry-run`
//! (`346`), and check that partition's bytes unchanged.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use fdcare_core::ids::Digest32;

use crate::e2e::log::JsonValue;
use crate::e2e::script::{Expect, RefusalCode, Script, Step};

/// The tape cut (latest week-1 capture) in unix seconds: every seeded claim's `available` time.
const CUT_SECS: i64 = 8_600_000;
/// The A2 decay horizon the seed records (`DEFAULT_A2_DECAY_DAYS`), plus one day.
const PAST_DECAY_SECS: i64 = CUT_SECS + 91 * 86_400;

/// Claim ids the seed recorded.
struct ClaimIds {
    leaf: String,
    derived: String,
    absence: String,
    forged: String,
}

fn read_claim_ids(dir: &Path) -> Result<ClaimIds, String> {
    let text = fs::read_to_string(dir.join("ids.txt")).map_err(|e| e.to_string())?;
    let map: BTreeMap<&str, &str> = text.lines().filter_map(|l| l.split_once('=')).collect();
    let get = |k: &str| {
        map.get(k)
            .filter(|v| Digest32::from_hex(v).is_ok())
            .map(|v| (*v).to_owned())
            .ok_or_else(|| format!("seed did not record a '{k}' claim id"))
    };
    Ok(ClaimIds {
        leaf: get("claim_leaf")?,
        derived: get("claim_derived")?,
        absence: get("claim_absence")?,
        forged: get("claim_forged")?,
    })
}

/// `argv` (without `--json`) for a claim phase; `None` when `phase` is not a claim phase.
fn argv(phase: &str, ids: &ClaimIds) -> Option<Vec<String>> {
    let near = {
        let mut bytes = ids.derived.clone().into_bytes();
        bytes[20] = if bytes[20] == b'0' { b'1' } else { b'0' };
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let before = (CUT_SECS - 1).to_string();
    let cut = CUT_SECS.to_string();
    let after = (CUT_SECS + 1).to_string();
    let decayed = PAST_DECAY_SECS.to_string();
    let argv: Vec<&str> = match phase {
        "claim-show" => vec!["claim", "show", &ids.derived],
        "claim-show-card" => vec!["claim", "show", &ids.derived, "--card"],
        "claim-show-as-of" => vec!["claim", "show", &ids.leaf, "--as-of", &cut],
        "claim-show-not-available" => vec!["claim", "show", &ids.leaf, "--as-of", &before],
        "claim-show-outside-validity" => vec!["claim", "show", &ids.leaf, "--as-of", &after],
        "claim-why" => vec!["claim", "why", &ids.derived],
        "claim-why-absence" => vec!["claim", "why", &ids.absence],
        "claim-trace" => vec!["claim", "trace", &ids.derived],
        "claim-trace-leaf" => vec!["claim", "trace", &ids.leaf],
        "claim-absence" => vec!["claim", "absence", &ids.absence],
        "claim-absence-decayed" => vec!["claim", "absence", &ids.absence, "--as-of", &decayed],
        "claim-absence-none" => vec!["claim", "absence", &ids.leaf],
        "claim-forged" => vec!["claim", "show", &ids.forged],
        "claim-unknown" => vec!["claim", "why", &near],
        "units-show" => vec!["units", "show", &ids.derived],
        "units-show-count" => vec!["units", "show", &ids.absence],
        "time-show" => vec!["time", "show", &ids.derived],
        "time-show-leaf" => vec!["time", "show", &ids.leaf],
        _ => return None,
    };
    Some(argv.into_iter().map(str::to_owned).collect())
}

/// The `units map` phases: the probe they read and their arguments after it.
const UNITS_PHASES: [(&str, &str, &[&str]); 4] = [
    (
        "units-map",
        "probe_p1",
        &["--card", "CONST-DEG-F-TO-C", "--dry-run"],
    ),
    (
        "units-map-inverse",
        "probe_p2",
        &["--card", "CONST-DEG-F-TO-C", "--dry-run"],
    ),
    (
        "units-map-chained",
        "probe_p1",
        &["--card", "CONST-DEG-C-TO-K", "--dry-run"],
    ),
    (
        "units-map-preview-only",
        "probe_p1",
        &["--card", "CONST-DEG-F-TO-C"],
    ),
];

/// Whether `phase` is a `units map` phase.
pub(crate) fn is_units_phase(phase: &str) -> bool {
    UNITS_PHASES.iter().any(|(name, ..)| *name == phase)
}

/// `argv` (without `--json`) for a `units map` phase over the probe partition under `dir`.
pub(crate) fn units_argv(phase: &str, dir: &Path) -> Result<Vec<String>, String> {
    let (_, key, rest) = UNITS_PHASES
        .iter()
        .find(|(name, ..)| *name == phase)
        .ok_or_else(|| format!("{phase} is not a units map phase"))?;
    let text = fs::read_to_string(dir.join("ids.txt")).map_err(|e| e.to_string())?;
    let id = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, v)| k == key && Digest32::from_hex(v).is_ok())
        .map(|(_, v)| v.to_owned())
        .ok_or_else(|| format!("units seed did not record a '{key}' claim id"))?;
    let mut argv = vec!["units".to_owned(), "map".to_owned(), id];
    argv.extend(rest.iter().map(|a| (*a).to_owned()));
    Ok(argv)
}

/// `argv` for a claim phase of the seeded partition under `dir`, or `Ok(None)` for other phases.
pub(crate) fn claim_argv(phase: &str, dir: &Path) -> Result<Option<Vec<String>>, String> {
    let placeholder = ClaimIds {
        leaf: String::new(),
        derived: "0".repeat(64),
        absence: String::new(),
        forged: String::new(),
    };
    if argv(phase, &placeholder).is_none() {
        return Ok(None);
    }
    Ok(argv(phase, &read_claim_ids(dir)?))
}

fn expect(exit: i32, paths: &[(&str, JsonValue)]) -> Expect {
    paths
        .iter()
        .try_fold(Expect::ok().with_exit(exit), |e, (ptr, v)| {
            e.with_json_path(ptr, v.clone())
        })
        .expect("m0-reads-core claim expectation")
}

fn refuse(code: u16, exit: i32, paths: &[(&str, JsonValue)]) -> Expect {
    let mut all = vec![
        ("/exit", JsonValue::Int(exit.into())),
        (
            "/refusal/code",
            JsonValue::str(format!("FDCARE-REF-{code:03}")),
        ),
    ];
    all.extend(paths.iter().cloned());
    expect(exit, &all).with_refusal(RefusalCode::from_u16(code))
}

fn step(name: &str, phase: &str, expect: Expect) -> Step {
    Step::new(
        name,
        vec!["xtask".into(), "m0-reads-fixture".into(), phase.into()],
        expect,
    )
}

/// The claim steps, in run order.
#[must_use]
pub fn claim_steps() -> Vec<Step> {
    let s = JsonValue::str;
    let t = JsonValue::Bool(true);
    let f = JsonValue::Bool(false);
    vec![
        step(
            "claim-show",
            "claim-show",
            expect(0, &[
                ("/verb", s("claim show")),
                ("/data/measurand", s("tape.week1.oldest_snapshot_age")),
                ("/data/evidence", s("Derived")),
                ("/data/color", s("Green")),
                ("/data/state", s("known")),
                ("/data/repr/hi", s("8600000")),
                ("/data/qty/unit", s("s")),
                ("/data/qty/vintage", s("2026-W01")),
                ("/data/provenance/parents", s("6")),
                ("/next_actions/0/command/verb", s("claim why")),
            ]),
        ),
        step(
            "claim-show-card",
            "claim-show-card",
            expect(0, &[
                ("/data/card/range", s("[8600000, 8600000] s (enclosure)")),
                ("/data/card/class", s("Derived")),
                ("/data/card/flip_margin", s("x-fdcare-untrusted/uu_text")),
                ("/data/card/decision_facing", t.clone()),
            ]),
        ),
        step(
            "claim-show-as-of",
            "claim-show-as-of",
            expect(0, &[
                ("/data/measurand", s("tape.snapshot.age_at_cut")),
                ("/data/evidence", s("Measured")),
                ("/data/as_of/in_validity", t.clone()),
            ]),
        ),
        step(
            "claim-show-not-available-108",
            "claim-show-not-available",
            refuse(108, 3, &[("/refusal/fix_cmd/verb", s("claim show"))]),
        ),
        step(
            "claim-show-outside-validity-200",
            "claim-show-outside-validity",
            refuse(200, 3, &[
                ("/refusal/fix_cmd/verb", s("claim why")),
                ("/data/validity/domain_tag", s("statcan-13-10-0768")),
            ]),
        ),
        step(
            "claim-why",
            "claim-why",
            expect(0, &[
                ("/verb", s("claim why")),
                ("/data/class_rule/parents_meet", s("Measured")),
                ("/data/colour_rule/parents_meet", s("Green")),
                ("/data/weakest_input/evidence", s("Measured")),
                ("/data/sets_value/domain_tag", s("statcan-13-10-0768")),
                ("/data/uu", s("FlipMargin")),
                ("/data/validity_edge/valid_to", s("1970-04-10T12:53:20Z")),
                ("/next_actions/0/command/verb", s("tape show")),
                ("/next_actions/0/command/argv/1", s("statcan-13-10-0768")),
            ]),
        ),
        step(
            "claim-why-absence",
            "claim-why-absence",
            expect(0, &[
                ("/data/state_rule/absence", s("A2SensitiveNoneFound")),
                ("/data/color", s("Amber")),
                ("/data/state", s("estimated")),
                ("/next_actions/0/command/verb", s("claim absence")),
            ]),
        ),
        step(
            "claim-trace",
            "claim-trace",
            expect(0, &[
                ("/verb", s("claim trace")),
                ("/data/sources/0/source", s("1.01")),
                ("/data/sources/0/tier", s("T1")),
                ("/data/sources/0/licence_lane", s("WonderSuppressed")),
                ("/data/dag/0/depth", s("0")),
                ("/data/dag/6/depth", s("1")),
            ]),
        ),
        step(
            "claim-trace-leaf",
            "claim-trace-leaf",
            expect(0, &[
                ("/data/dag/0/measurand", s("tape.snapshot.age_at_cut")),
                ("/data/dag/0/evidence", s("Measured")),
                ("/data/dag/0/depth", s("0")),
            ]),
        ),
        step(
            "claim-absence",
            "claim-absence",
            expect(0, &[
                ("/verb", s("claim absence")),
                ("/data/class", s("A2SensitiveNoneFound")),
                ("/data/effective_class", s("A2SensitiveNoneFound")),
                ("/data/extent/lane", s("statcan-13-10-0768")),
                ("/data/q_min_bps", s("10000")),
                ("/data/decay/decay_days", s("90")),
                ("/data/decay/register_events_since_recounted", s("0")),
                ("/data/negative_update/admitted", t.clone()),
            ]),
        ),
        step(
            "claim-absence-decayed",
            "claim-absence-decayed",
            expect(0, &[
                ("/data/effective_class", s("A1Insensitive")),
                ("/data/decay/decayed", t.clone()),
                ("/data/negative_update/admitted", f),
                ("/data/negative_update/refusal", s("FDCARE-REF-209")),
            ]),
        ),
        step(
            "claim-absence-none-209",
            "claim-absence-none",
            refuse(209, 3, &[("/refusal/fix_cmd/verb", s("claim why"))]),
        ),
        step(
            "claim-forged-238",
            "claim-forged",
            refuse(238, 8, &[
                ("/data/rederivation/field", s("color")),
                ("/refusal/fix_cmd/verb", s("cas get")),
            ]),
        ),
        step(
            "claim-unknown-346",
            "claim-unknown",
            refuse(346, 2, &[("/refusal/fix_cmd/verb", s("claim why"))]),
        ),
        step(
            "units-show",
            "units-show",
            expect(0, &[
                ("/verb", s("units show")),
                (
                    "/data/quantity_kind",
                    s("duration[s] basis tape-cut-minus-capture vintage 2026-W01"),
                ),
                ("/data/additivity", s("non-additive")),
            ]),
        ),
        step(
            "units-show-count",
            "units-show-count",
            expect(0, &[
                (
                    "/data/quantity_kind",
                    s("count[1] basis tape-captures-in-max-age-window vintage 2026-W01"),
                ),
                ("/data/additivity", s("extensive by count")),
            ]),
        ),
        step(
            "time-show-leaf",
            "time-show-leaf",
            expect(0, &[
                ("/verb", s("time show")),
                ("/data/available", s("1970-04-10T12:53:20Z")),
                ("/data/collected", s("1970-01-01T00:00:00Z")),
                ("/data/recorded/cell", s("CELL-TAPE")),
                ("/data/claim_record/cell", s("CELL-CLAIM")),
                ("/data/decision_cut/available_at_decision", t.clone()),
            ]),
        ),
        // A derived claim was collected by nobody and is recorded where it was derived.
        step(
            "time-show",
            "time-show",
            expect(0, &[
                ("/data/available", s("1970-04-10T12:53:20Z")),
                ("/data/collected", JsonValue::Null),
                ("/data/recorded/cell", s("CELL-CLAIM")),
                ("/data/decision_cut/available_at_decision", t),
            ]),
        ),
    ]
}

/// The `units map` steps, in run order: seed the probe partition, convert both readings, refuse a
/// chaining card and a call that would not be a preview, and check the partition unchanged.
#[must_use]
pub fn units_steps() -> Vec<Step> {
    let s = JsonValue::str;
    let converted = |unit: &'static str, lo: &'static str, hi: &'static str, direction: &'static str| {
        expect(
            0,
            &[
                ("/verb", s("units map")),
                ("/data/card/id", s("CONST-DEG-F-TO-C")),
                ("/data/card/direction", s(direction)),
                ("/data/converted/unit", s(unit)),
                ("/data/converted/lo", s(lo)),
                ("/data/converted/hi", s(hi)),
                ("/data/dry_run", JsonValue::Bool(true)),
                ("/data/recorded", JsonValue::Bool(false)),
            ],
        )
    };
    vec![
        step(
            "units-seed",
            "units-seed",
            expect(
                0,
                &[
                    ("/world", s(crate::m0_reads::WORLD)),
                    ("/probes", JsonValue::Int(2)),
                ],
            ),
        ),
        // (39.75 - 32) * 5/9 floored and (40.25 - 32) * 5/9 ceiled at six places.
        step(
            "units-map",
            "units-map",
            converted("degC", "4.305555", "4.583334", "forward"),
        ),
        // 4.35 and 4.45 degC enter just below and above (f64), so the interval straddles 40 degF.
        step(
            "units-map-inverse",
            "units-map-inverse",
            converted("degF", "39.829998", "40.010002", "inverse"),
        ),
        step(
            "units-map-chained-104",
            "units-map-chained",
            refuse(104, 3, &[("/refusal/fix_cmd/verb", s("units cards"))]),
        ),
        step(
            "units-map-preview-only-346",
            "units-map-preview-only",
            refuse(346, 2, &[("/refusal/fix_cmd/verb", s("units map"))]),
        ),
        step(
            "units-unchanged",
            "units-unchanged",
            expect(0, &[("/partition_unchanged", JsonValue::Bool(true))]),
        ),
    ]
}

/// Insert the `units map` steps before `check-envelopes`, after the main partition's checks, and
/// name them in the description.
pub fn splice_units_steps(script: &mut Script) {
    let at = script
        .steps
        .iter()
        .position(|s| s.name == "check-envelopes")
        .unwrap_or(script.steps.len());
    script.steps.splice(at..at, units_steps());
    script.description.push_str(
        "; units map on two Sim cooler-probe readings through CONST-DEG-F-TO-C forward and inverse, \
         a chaining card refusing 104, a call without --dry-run refusing 346, and that partition's \
         bytes unchanged",
    );
}

/// Insert the claim steps before `head-unchanged`, so the head and partition-byte checks cover
/// every claim read, and name them in the description.
pub fn splice_claim_steps(script: &mut Script) {
    let at = script
        .steps
        .iter()
        .position(|s| s.name == "head-unchanged")
        .unwrap_or(script.steps.len());
    script.steps.splice(at..at, claim_steps());
    script.description.push_str(
        "; claim show (--card, --as-of 108/200), claim why, claim trace, claim absence (A2, decayed, \
         none 209), units show and time show on claims seeded from the week-1 tape, a forged stored \
         claim refusing 238 and an unknown claim id 346",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_claim_step_has_a_phase_and_non_claim_phases_are_passed_through() {
        let ids = ClaimIds {
            leaf: "1".repeat(64),
            derived: "2".repeat(64),
            absence: "3".repeat(64),
            forged: "4".repeat(64),
        };
        for step in claim_steps() {
            let phase = step.argv.last().unwrap();
            assert!(argv(phase, &ids).is_some(), "no argv for {phase}");
        }
        let near = argv("claim-unknown", &ids).unwrap();
        assert_eq!(
            near[2].bytes().zip(ids.derived.bytes()).filter(|(a, b)| a != b).count(),
            1
        );
        assert_eq!(
            argv("claim-absence-decayed", &ids).unwrap()[4],
            (CUT_SECS + 91 * 86_400).to_string()
        );
        let dir = Path::new("/nonexistent");
        assert_eq!(claim_argv("verify", dir), Ok(None));
        assert!(claim_argv("claim-show", dir).is_err());
    }

    #[test]
    fn units_phases_read_their_probe_from_the_seed_and_run_after_the_byte_checks() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/test-tmp")
            .join(format!("m0-reads-units-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(units_argv("units-map", &dir).is_err(), "no seed, no argv");
        let (p1, p2) = ("1".repeat(64), "2".repeat(64));
        fs::write(
            dir.join("ids.txt"),
            format!("probe_p1={p1}\nprobe_p2={p2}\n"),
        )
        .unwrap();
        assert_eq!(
            units_argv("units-map-inverse", &dir).unwrap(),
            [
                "units",
                "map",
                &p2,
                "--card",
                "CONST-DEG-F-TO-C",
                "--dry-run"
            ]
        );
        assert_eq!(
            units_argv("units-map-preview-only", &dir).unwrap(),
            ["units", "map", &p1, "--card", "CONST-DEG-F-TO-C"]
        );
        assert!(units_argv("units-show", &dir).is_err());
        for step in units_steps() {
            let phase = step.argv.last().unwrap();
            let fixture = ["units-seed", "units-unchanged"].contains(&phase.as_str());
            assert!(fixture || is_units_phase(phase), "{phase}");
            assert!(
                claim_argv(phase, &dir).unwrap().is_none(),
                "{phase} is not a claim phase"
            );
        }
        let script = crate::e2e::script::m0_reads_core_e2e_script();
        let names: Vec<&str> = script.steps.iter().map(|s| s.name.as_str()).collect();
        let audit = names.iter().position(|n| *n == "audit-no-writes").unwrap();
        let seed = names.iter().position(|n| *n == "units-seed").unwrap();
        assert!(audit < seed);
        assert_eq!(names[seed + units_steps().len() - 1], "units-unchanged");
        assert_eq!(names[seed + units_steps().len()], "check-envelopes");
    }

    #[test]
    fn the_script_runs_every_claim_step_before_the_head_and_byte_checks() {
        let script = crate::e2e::script::m0_reads_core_e2e_script();
        let names: Vec<&str> = script.steps.iter().map(|s| s.name.as_str()).collect();
        let head = names.iter().position(|n| *n == "head-unchanged").unwrap();
        assert_eq!(names[head - 1], "time-show");
        assert_eq!(names[head - claim_steps().len()], "claim-show");
        assert_eq!(names.iter().filter(|n| **n == "claim-show").count(), 1);
        assert!(names[head..].contains(&"audit-no-writes"));
    }
}
