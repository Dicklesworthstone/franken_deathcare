//! End-to-end integration test for `e2e:m0-reads-custody` (`BD-307`, `GATE-CUSTODY-00` display).
//!
//! Runs the shared deterministic `xtask e2e` harness on `m0-reads-custody` (writing
//! `target/test-logs/m0-reads-custody.jsonl`) against the `fdcare` binary built from this tree and
//! a partition provisioned by `fdcare-lab --m0-reads-custody-seed`, and verifies byte-identical
//! timing-zeroed replay.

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
fn e2e_m0_reads_custody_runs_through_shared_harness_and_replays_byte_identically() {
    assert!(
        registered_script_names()
            .iter()
            .any(|n| n == "m0-reads-custody"),
        "m0-reads-custody must be registered"
    );
    let steps = find_script("e2e:m0-reads-custody")
        .expect("registered")
        .steps
        .len();
    let root = repo_root();
    let opts = RunOptions::default();

    let first = run_named(&root, "m0-reads-custody", &opts)
        .unwrap_or_else(|e| panic!("e2e:m0-reads-custody run failed: {e}"));
    let log_path = first.log_path.clone();
    assert_eq!(
        first.summary.failed, 0,
        "e2e:m0-reads-custody had failed steps (log: {log_path}): {:?}",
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

    let replay = replay_named(&root, "m0-reads-custody", &opts)
        .unwrap_or_else(|e| panic!("e2e:m0-reads-custody replay failed (log: {log_path}): {e}"));
    assert!(
        replay.matched,
        "e2e:m0-reads-custody replay was not byte-identical (log: {log_path})"
    );
    assert_eq!(
        first.summary.log_digest, replay.replayed_digest,
        "e2e:m0-reads-custody log digest drifted across replay (log: {log_path})"
    );
}
