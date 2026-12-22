//! End-to-end verification for `e2e:wonder-lane` (`BD-038`).
//!
//! Runs the registered `wonder-lane` script through the shared `xtask e2e` harness,
//! verifies all 10 steps pass through the real compiled `fdcare-ingest` binary, writes
//! `target/test-logs/wonder-lane.jsonl`, and proves byte-identical timing-zeroed replay.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, replay_named, run_named};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under workspace root")
        .to_path_buf()
}

#[test]
fn e2e_wonder_lane_runs_through_shared_harness_and_replays_byte_identically() {
    let root = repo_root();
    let opts = RunOptions::standard();

    let first = run_named(&root, "wonder-lane", &opts).expect("run e2e:wonder-lane");
    assert_eq!(
        first.effective_exit_code, 0,
        "e2e:wonder-lane failed; log={} detail={:?}",
        first.log_path, first.failure_message
    );
    // Four reads and seven refusals: 255 twice, 252, 260, 258, and 101 for no basis and for the other one.
    assert_eq!(first.summary.steps, 11, "log={}", first.log_path);
    assert_eq!(first.summary.passed, 11, "log={}", first.log_path);
    assert_eq!(first.summary.failed, 0, "log={}", first.log_path);
    assert_eq!(first.log_path, "target/test-logs/wonder-lane.jsonl");
    assert!(first.full_log_path.is_file());

    let replay = replay_named(&root, "wonder-lane", &opts).expect("replay e2e:wonder-lane");
    assert!(
        replay.matched,
        "e2e:wonder-lane replay must be byte-identical; log={}",
        first.log_path
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);
}
