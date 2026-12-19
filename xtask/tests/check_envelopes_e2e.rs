//! End-to-end integration test for `e2e:check-envelopes` (`BD-054`, `GATE-ENV-DC-01`).
//!
//! Runs the shared deterministic `xtask e2e` harness on `check-envelopes` (writing
//! `target/test-logs/check-envelopes.jsonl`) and verifies byte-identical timing-zeroed replay.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, replay_named, run_named};
use xtask::envelopes::NEGATIVE_ENVELOPE_CASES;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

#[test]
fn e2e_check_envelopes_runs_through_shared_harness_and_replays_byte_identically() {
    let root = repo_root();
    let opts = RunOptions {
        xtask_bin: Some(PathBuf::from(env!("CARGO_BIN_EXE_xtask"))),
        ..RunOptions::default()
    };

    let first = run_named(&root, "check-envelopes", &opts)
        .unwrap_or_else(|e| panic!("e2e:check-envelopes run failed: {e}"));
    let log_path = first.log_path.clone();

    assert_eq!(
        first.summary.failed, 0,
        "e2e:check-envelopes had failed steps (log: {log_path}): {:?}",
        first.summary.failed_assertions
    );
    assert_eq!(
        first.summary.passed,
        2 + NEGATIVE_ENVELOPE_CASES.len(),
        "expected both clean readers + {} negative steps (log: {log_path})",
        NEGATIVE_ENVELOPE_CASES.len()
    );
    assert!(
        root.join(&log_path).is_file(),
        "expected JSONL log at {log_path}"
    );
    let [clean, freeze, negatives @ ..] = first.steps.as_slice() else {
        panic!("missing clean steps in {log_path}");
    };
    assert_eq!(freeze.step, "live-repo-freeze-formats");
    let logged = clean.to_json_line();
    for field in [
        "revision",
        "binary_blake3",
        "inputs_digest",
        "full_manifest_digest",
        "goldens_manifest_digest",
        "reviewed_extras_checked",
    ] {
        assert!(logged.contains(field), "missing {field} in {log_path}");
    }
    for (step, case) in negatives.iter().zip(NEGATIVE_ENVELOPE_CASES) {
        assert_eq!(step.step.strip_prefix("negative-"), Some(*case));
        assert!(step.refusal_fix.as_deref().is_some_and(|s| !s.is_empty()));
    }

    let replay = replay_named(&root, "check-envelopes", &opts)
        .unwrap_or_else(|e| panic!("e2e:check-envelopes replay failed (log: {log_path}): {e}"));
    assert!(
        replay.matched,
        "e2e:check-envelopes replay was not byte-identical (log: {log_path})"
    );
    assert_eq!(
        first.summary.log_digest, replay.replayed_digest,
        "e2e:check-envelopes log digest drifted across replay (log: {log_path})"
    );
}
