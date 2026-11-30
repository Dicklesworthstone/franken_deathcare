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
    let opts = RunOptions::default();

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
        1 + NEGATIVE_ENVELOPE_CASES.len(),
        "expected 1 clean + {} negative steps (log: {log_path})",
        NEGATIVE_ENVELOPE_CASES.len()
    );
    assert!(
        root.join(&log_path).is_file(),
        "expected JSONL log at {log_path}"
    );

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
