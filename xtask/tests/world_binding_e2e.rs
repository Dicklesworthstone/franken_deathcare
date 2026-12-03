//! End-to-end integration test for `e2e:world-binding` (`BD-057`, `345`, `308`, `325`, `329`,
//! `524`).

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
fn e2e_world_binding_runs_through_shared_harness_and_replays_byte_identically() {
    assert!(
        registered_script_names()
            .iter()
            .any(|n| n == "world-binding"),
        "world-binding must be registered"
    );
    let steps = find_script("e2e:world-binding")
        .expect("registered")
        .steps
        .len();
    let root = repo_root();
    let opts = RunOptions::default();

    let first = run_named(&root, "world-binding", &opts)
        .unwrap_or_else(|e| panic!("e2e:world-binding run failed: {e}"));
    let log_path = first.log_path.clone();
    assert_eq!(
        first.summary.failed, 0,
        "e2e:world-binding had failed steps (log: {log_path}): {:?}",
        first.summary.failed_assertions
    );
    assert_eq!(first.summary.passed, steps);
    assert!(root.join(&log_path).is_file());

    let replay = replay_named(&root, "world-binding", &opts)
        .unwrap_or_else(|e| panic!("e2e:world-binding replay failed (log: {log_path}): {e}"));
    assert!(replay.matched, "e2e:world-binding replay must be byte-identical");
    assert_eq!(first.summary.log_digest, replay.replayed_digest);
}
