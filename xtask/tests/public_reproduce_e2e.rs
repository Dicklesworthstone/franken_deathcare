//! `e2e:public-reproduce` through the shared harness with the `fdcare` binary built from this tree,
//! and its timing-zeroed log replayed byte for byte.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

const NAME: &str = "public-reproduce";

#[test]
fn the_published_identities_foot_and_replay_byte_identically() {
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
        "log={}: {}",
        first.log_path,
        first.failure_message.unwrap_or_default()
    );
    let replay = replay_named(&root, NAME, &opts)
        .unwrap_or_else(|e| panic!("e2e:{NAME} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{NAME} replay differs (log: {})",
        first.log_path
    );
}
