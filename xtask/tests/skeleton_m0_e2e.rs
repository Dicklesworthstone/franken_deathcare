//! End-to-end integration test for `e2e:skeleton-m0` (`BD-226`, Walking Skeleton v0 on stubs,
//! plan §39.1, §35.6, `WP-38`).
//!
//! Runs `e2e:skeleton-m0` through the shared harness, writing `target/test-logs/skeleton-m0.jsonl`,
//! and runs `replay_named` to prove byte-identical deterministic replay across two independent
//! sandboxes.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, replay_named, run_named};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask crate sits under repo root")
        .to_path_buf()
}

#[test]
fn e2e_skeleton_m0_runs_and_replays_bit_identically() {
    let root = repo_root();
    let opts = RunOptions::standard();

    let first = run_named(&root, "skeleton-m0", &opts).expect("run e2e:skeleton-m0");
    assert_eq!(
        first.effective_exit_code, 0,
        "e2e:skeleton-m0 failed (passed={}/{}, log={}): {:?} {:?}",
        first.summary.passed,
        first.summary.steps,
        first.log_path,
        first.failure_message,
        first.summary.failed_assertions
    );
    assert_eq!(first.summary.failed, 0, "log={}", first.log_path);
    assert_eq!(first.log_path, "target/test-logs/skeleton-m0.jsonl");
    assert!(first.full_log_path.is_file());

    let replay = replay_named(&root, "skeleton-m0", &opts).expect("replay e2e:skeleton-m0");
    assert!(
        replay.matched,
        "e2e:skeleton-m0 replay diverged (log={}): orig={} replay={}",
        first.log_path, replay.original_digest, replay.replayed_digest
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);
}
