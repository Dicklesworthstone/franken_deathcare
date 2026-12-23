//! `e2e:sealer-episode-lanes` (fdc-program-upi.1.179) through the shared harness with the `fdcare-sealer` binary
//! built from this tree, logged to `target/test-logs/sealer-episode-lanes.jsonl`, run twice and compared after the
//! harness's timing normalization.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

const NAME: &str = "sealer-episode-lanes";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

#[cfg(unix)]
#[test]
fn the_sealer_lanes_pass_and_replay_byte_identically() {
    let root = root();
    let steps = find_script(NAME).expect("registered").steps.len();
    let opts = RunOptions::default();
    let first = run_named(&root, NAME, &opts).unwrap_or_else(|e| panic!("e2e:{NAME} failed: {e}"));
    assert_eq!(
        (first.summary.failed, first.summary.passed),
        (0, steps),
        "{}",
        first.failure_message.unwrap_or_default()
    );
    assert!(
        first.log_path.ends_with("sealer-episode-lanes.jsonl"),
        "{}",
        first.log_path
    );
    let replay = replay_named(&root, NAME, &opts)
        .unwrap_or_else(|e| panic!("e2e:{NAME} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{NAME} replay differs (log: {})",
        first.log_path
    );
}
