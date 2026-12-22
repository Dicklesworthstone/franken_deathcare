//! `GATE-ATLAS-00` through the shared harness: `e2e:atlas-skeleton` (BD-043) and `e2e:atlas-gaps`
//! (BD-044), with the `fdcare` and `fdcare-lab` binaries built from this tree.
//!
//! Each script runs twice; the timing-zeroed logs must be byte-identical.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

fn passes_and_replays(name: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf();
    let steps = find_script(name).expect("registered").steps.len();
    let opts = RunOptions::default();
    let first = run_named(&root, name, &opts).unwrap_or_else(|e| panic!("e2e:{name} failed: {e}"));
    assert_eq!(
        (first.summary.failed, first.summary.passed),
        (0, steps),
        "e2e:{name} (log: {}): {:?}",
        first.log_path,
        first.summary.failed_assertions
    );
    let replay = replay_named(&root, name, &opts)
        .unwrap_or_else(|e| panic!("e2e:{name} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{name} replay differs (log: {})",
        first.log_path
    );
    assert_eq!(first.summary.log_digest, replay.replayed_digest);
}

#[test]
fn atlas_skeleton_passes_and_replays_byte_identically() {
    passes_and_replays("atlas-skeleton");
}

#[test]
fn atlas_gaps_passes_and_replays_byte_identically() {
    passes_and_replays("atlas-gaps");
}
