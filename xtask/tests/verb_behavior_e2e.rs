//! `e2e:m0-verb-behavior` through the shared harness: every command scenario runs with one `fdcare`
//! built from this tree, each active verb needs a checked, unrefused answer that follows its input,
//! and the timing-zeroed log must replay byte for byte.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

#[test]
fn verb_behavior_passes_and_replays_byte_identically() {
    const NAME: &str = "m0-verb-behavior";
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf();
    let steps = find_script(NAME).expect("registered").steps.len();
    let opts = RunOptions::default();
    let first = run_named(&root, NAME, &opts).unwrap_or_else(|e| panic!("e2e:{NAME} failed: {e}"));
    assert_eq!(
        (first.summary.failed, first.summary.passed),
        (0, steps),
        "e2e:{NAME} (log: {}): {:?}",
        first.log_path,
        first.summary.failed_assertions
    );
    let replay = replay_named(&root, NAME, &opts)
        .unwrap_or_else(|e| panic!("e2e:{NAME} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{NAME} replay differs (log: {})",
        first.log_path
    );
}
