//! End-to-end integration test for `e2e:forecast-register` (`BD-061`, `221`, `222`, `226`, `228`,
//! `234`, `246`).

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
fn e2e_forecast_register_runs_through_shared_harness_and_replays_byte_identically() {
    assert!(
        registered_script_names()
            .iter()
            .any(|n| n == "forecast-register"),
        "forecast-register must be registered"
    );
    let steps = find_script("e2e:forecast-register")
        .expect("registered")
        .steps
        .len();
    let root = repo_root();
    let opts = RunOptions::default();

    let first = run_named(&root, "forecast-register", &opts)
        .unwrap_or_else(|e| panic!("e2e:forecast-register run failed: {e}"));
    let log_path = first.log_path.clone();
    assert_eq!(
        first.summary.failed, 0,
        "e2e:forecast-register had failed steps (log: {log_path}): {:?}",
        first.summary.failed_assertions
    );
    assert_eq!(first.summary.passed, steps);
    assert!(root.join(&log_path).is_file());

    let replay = replay_named(&root, "forecast-register", &opts)
        .unwrap_or_else(|e| panic!("e2e:forecast-register replay failed (log: {log_path}): {e}"));
    assert!(
        replay.matched,
        "e2e:forecast-register replay must be byte-identical"
    );
    assert_eq!(first.summary.log_digest, replay.replayed_digest);
}
