//! End-to-end integration test for `e2e:m0-reads-law` (`BD-308`, M0 law & rules reads,
//! plan §24, §27, §28.5).
//!
//! Runs `e2e:m0-reads-law` through the shared harness, writing `target/test-logs/m0-reads-law.jsonl`,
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
fn e2e_m0_reads_law_runs_and_replays_bit_identically() {
    let root = repo_root();
    let opts = RunOptions::standard();

    let first = run_named(&root, "m0-reads-law", &opts).expect("run e2e:m0-reads-law");
    assert_eq!(
        first.effective_exit_code, 0,
        "e2e:m0-reads-law failed (passed={}/{}, log={}): {:?} {:?}",
        first.summary.passed,
        first.summary.steps,
        first.log_path,
        first.failure_message,
        first.summary.failed_assertions
    );
    assert_eq!(first.summary.failed, 0, "log={}", first.log_path);
    assert_eq!(first.log_path, "target/test-logs/m0-reads-law.jsonl");
    assert!(first.full_log_path.is_file());

    let replay = replay_named(&root, "m0-reads-law", &opts).expect("replay e2e:m0-reads-law");
    assert!(
        replay.matched,
        "e2e:m0-reads-law replay diverged (log={}): orig={} replay={}",
        first.log_path, replay.original_digest, replay.replayed_digest
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);
}
