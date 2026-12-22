//! `e2e:m0-admission-transition` through the shared harness (BD-064, BD-065), with the `fdcare` binary
//! built from this tree. The timing-zeroed log must replay byte for byte.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

#[test]
fn only_an_owners_record_moves_the_milestone_and_the_run_replays() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf();
    let name = "m0-admission-transition";
    let steps = find_script(name).expect("registered").steps;
    // Exactly one case may end in M1; every other sandbox decision is a refusal.
    let admitting: Vec<&str> = steps
        .iter()
        .filter(|step| step.expect.exit == 0)
        .filter(|step| {
            step.expect.json_paths.iter().any(|(path, value)| {
                format!("{path:?}{value:?}").contains("effective")
                    && format!("{value:?}").contains("M1")
            })
        })
        .map(|step| step.name.as_str())
        .collect();
    assert_eq!(admitting, ["authorized"]);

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
