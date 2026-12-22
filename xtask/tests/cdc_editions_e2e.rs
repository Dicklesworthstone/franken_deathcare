//! `GATE-DATA-02` through the shared harness: `e2e:cdc-editions` (BD-222), with the `fdcare-ingest`
//! binary built from this tree. The timing-zeroed log must replay byte for byte.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

#[test]
fn all_seven_edition_cases_pass_and_replay_byte_identically() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf();
    let name = "cdc-editions";
    let steps = find_script(name).expect("registered").steps;
    // The gate is seven cases: each runs once, none is left out.
    let cases: Vec<char> = steps
        .iter()
        .filter(|step| step.name.as_bytes().get(1) == Some(&b'-'))
        .filter_map(|step| step.name.chars().next())
        .collect();
    assert_eq!(cases, ['a', 'b', 'c', 'd', 'e', 'f', 'g']);

    let opts = RunOptions::default();
    let first = run_named(&root, name, &opts).unwrap_or_else(|e| panic!("e2e:{name} failed: {e}"));
    assert_eq!(
        (first.summary.failed, first.summary.passed),
        (0, steps.len()),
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
