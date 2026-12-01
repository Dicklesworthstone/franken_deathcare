//! End-to-end integration test for `e2e:orientation-m0` (`BD-056`, `GATE-ENV-DC-01`).
//!
//! Runs the shared deterministic `xtask e2e` harness on `orientation-m0` (writing
//! `target/test-logs/orientation-m0.jsonl`) against the `fdcare` binary built from this tree, and
//! verifies byte-identical timing-zeroed replay.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, registered_script_names, replay_named, run_named};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

#[test]
fn e2e_orientation_m0_runs_through_shared_harness_and_replays_byte_identically() {
    assert!(
        registered_script_names()
            .iter()
            .any(|n| n == "orientation-m0"),
        "orientation-m0 must be registered"
    );
    let steps = find_script("e2e:orientation-m0")
        .expect("registered")
        .steps
        .len();
    let root = repo_root();
    let opts = RunOptions::default();

    let first = run_named(&root, "orientation-m0", &opts)
        .unwrap_or_else(|e| panic!("e2e:orientation-m0 run failed: {e}"));
    let log_path = first.log_path.clone();
    assert_eq!(
        first.summary.failed, 0,
        "e2e:orientation-m0 had failed steps (log: {log_path}): {:?}",
        first.summary.failed_assertions
    );
    assert_eq!(
        first.summary.passed, steps,
        "every step passes (log: {log_path})"
    );
    assert!(
        root.join(&log_path).is_file(),
        "expected JSONL log at {log_path}"
    );

    let replay = replay_named(&root, "orientation-m0", &opts)
        .unwrap_or_else(|e| panic!("e2e:orientation-m0 replay failed (log: {log_path}): {e}"));
    assert!(
        replay.matched,
        "e2e:orientation-m0 replay was not byte-identical (log: {log_path})"
    );
    assert_eq!(
        first.summary.log_digest, replay.replayed_digest,
        "e2e:orientation-m0 log digest drifted across replay (log: {log_path})"
    );
}
