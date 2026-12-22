//! `GATE-DEMAND-00` through the shared harness: `e2e:demand-importer` (BD-045), with the `fdcare`
//! binary built from this tree. The timing-zeroed log must replay byte for byte.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

#[test]
fn demand_importer_passes_and_replays_byte_identically() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf();
    let name = "demand-importer";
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
}
