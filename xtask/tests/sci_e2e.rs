//! `KAT-DC-19` and the clauses of `GATE-PUB-01` through the shared harness: `e2e:sci-rollforward`
//! (BD-006), `e2e:gate-pub-01` (BD-040), `e2e:decide-pub-01` (BD-041) and `e2e:kpi-register` (BD-042), with
//! the `fdcare-ingest` and `fdcare` binaries built from this tree. The timing-zeroed logs must replay byte
//! for byte.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

fn passes_and_replays_byte_identically(name: &str) {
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
}

#[test]
fn sci_rollforward_passes_and_replays_byte_identically() {
    passes_and_replays_byte_identically("sci-rollforward");
}

#[test]
fn gate_pub_01_passes_and_replays_byte_identically() {
    passes_and_replays_byte_identically("gate-pub-01");
}

#[test]
fn decide_pub_01_passes_and_replays_byte_identically() {
    passes_and_replays_byte_identically("decide-pub-01");
}

#[test]
fn kpi_register_passes_and_replays_byte_identically() {
    passes_and_replays_byte_identically("kpi-register");
}
