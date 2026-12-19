//! Exercise the candidate measurement and the planted producer through the shared harness.
#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::process::Command;
use xtask::e2e::{StepResult, parse_test_log};

#[test]
fn verify_control_requires_independent_targets_without_receipt_emission() {
    for args in [
        vec!["--verify-control"],
        vec!["--measure", "--verify-control"],
        vec![
            "--measure",
            "--alt-target",
            "--verify-control",
            "--verify-control",
        ],
        vec![
            "--measure",
            "--alt-target",
            "--verify-control",
            "--planted",
            "producer-digest",
        ],
        vec![
            "--measure",
            "--alt-target",
            "--verify-control",
            "--emit-closure-receipt",
            "receipt",
        ],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("check-airlock")
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains("--verify-control"));
    }
}

#[test]
fn owner_control_reproduces_and_replays_the_identical_crossing() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let log = root.join("target/test-logs/owner-verification.jsonl");
    let invoke = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?} failed: {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let (steps, summary) = parse_test_log(&fs::read_to_string(&log).unwrap()).unwrap();
        assert_eq!(summary.test, "e2e:owner-verification");
        assert_eq!((summary.seed, summary.passed, summary.failed), (124, 1, 0));
        assert_eq!(steps.len(), 1);
        let step = &steps[0];
        assert_eq!(step.step, "reproduce-and-replay-ingest");
        assert_eq!(step.result, StepResult::Pass);
        assert_eq!(step.exit_code, 0);
        assert!(!step.evidence_paths.is_empty());
        assert!(step.assertions.len() >= 8 && step.assertions.iter().all(|a| a.ok));
        summary.log_digest
    };
    let first = invoke(&["e2e", "owner-verification"]);
    assert_eq!(first, invoke(&["e2e", "--replay", "owner-verification"]));
}
