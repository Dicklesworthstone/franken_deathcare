//! Native, offline M0 evidence checks through the same harness used for handoff.
#![forbid(unsafe_code)]
use std::{fs, path::Path, process::Command};
use xtask::e2e::{
    log::{JsonValue, parse_json},
    parse_test_log,
};

fn run(name: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let invoke = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    };
    let path = root.join(format!("target/test-logs/{name}.jsonl"));
    invoke(&["e2e", name]);
    let (steps, summary) = parse_test_log(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(summary.test, format!("e2e:{name}"));
    assert_eq!(summary.failed, 0);
    assert_eq!(summary.passed, steps.len());
    if name == "gate-bound-precision" {
        assert_eq!(summary.seed, 111);
        assert_eq!(steps.len(), 7);
        for step in steps.iter().skip(1) {
            assert!(
                step.evidence_paths
                    .iter()
                    .any(|s| s.ends_with("/evidence/M0.toml"))
            );
            assert!(step.assertions.iter().all(|a| a.ok));
        }
    }
    if name == "m0-evidence-claims" {
        assert_eq!(steps.len(), 24);
        assert_eq!(summary.seed, 106);
        for (step, code) in [
            ("neg-235-region-source-byte", 235),
            ("neg-232-gate-record-withheld", 232),
            ("neg-490-banned-criterion-wording", 490),
            ("due-same-count-substitution", 232),
            ("due-missing-row", 232),
            ("due-other-default", 526),
            ("due-agent-ruling", 526),
            ("due-delegate-for-counsel", 526),
            ("due-unknown-role", 526),
            ("due-missing-record", 232),
            ("due-altered-record", 235),
            ("due-other-schedule", 235),
            ("due-verifier-stage", 526),
            ("due-florida-reading", 526),
            ("due-closed-row", 526),
        ] {
            let observed = steps.iter().find(|s| s.step == step).unwrap();
            assert_eq!(
                observed.refusal_code,
                Some(format!("FDCARE-REF-{code}")),
                "{step}"
            );
        }
        // These answer without a refusal, so only their names show that they ran.
        for step in [
            "due-defaults",
            "due-code-drift",
            "due-counsel-denies",
            "due-covered-control",
        ] {
            assert!(steps.iter().any(|s| s.step == step), "{step}");
        }
    }
    invoke(&["e2e", "--replay", name]);
    let (_, again) = parse_test_log(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(summary.log_digest, again.log_digest);
}

/// The planning tool reads the same table by its own rules. Both must name the same rows and stages.
#[test]
fn the_due_rows_are_the_plans_own() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let text = |command: &mut Command| {
        let output = command.current_dir(root).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let field =
        |row: &JsonValue, name: &str| row.as_object().unwrap()[name].as_str().unwrap().to_owned();
    let keys = |row: &JsonValue, stage: &str| {
        ["id", "owner", stage, "default"].map(|name| field(row, name))
    };
    let tool = text(Command::new("python3").args([
        "-I",
        "planning/plan_parts/tools/p7_milestones.py",
        "--open-schedule",
    ]));
    let mut planned: Vec<_> = tool
        .lines()
        .map(|line| parse_json(line).unwrap())
        .filter(|row| row.as_object().unwrap()["milestone"].as_str() == Some("M0"))
        .map(|row| keys(&row, "timing"))
        .collect();
    planned.sort();
    let due = parse_json(
        text(Command::new(env!("CARGO_BIN_EXE_xtask")).args(["evidence-m0", "--due"])).trim(),
    )
    .unwrap();
    let due = due.as_object().unwrap();
    let mut filed: Vec<_> = due["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| keys(row, "stage"))
        .collect();
    filed.sort();
    assert_eq!(planned.len(), 23);
    assert_eq!(planned, filed);
    assert!(due["scanned"].as_i128().unwrap() > 100);
}

#[test]
fn both_bundle_readers_reject_tampering_and_replay() {
    run("m0-evidence-claims");
}

#[test]
fn gate_bound_precision_runs_both_evidence_paths_and_replays() {
    run("gate-bound-precision");
}
