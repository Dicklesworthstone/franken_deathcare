//! `e2e:wp-07-m0` through the shared harness with the `fdcare` binary built from this tree, its
//! timing-zeroed log replayed byte for byte, and each hand-over broken once.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{RunOptions, StepResult, find_script, replay_named, run_named, run_script};

const NAME: &str = "wp-07-m0";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

#[test]
fn the_parts_pass_as_one_and_replay_byte_identically() {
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
    let replay = replay_named(&root, NAME, &opts)
        .unwrap_or_else(|e| panic!("e2e:{NAME} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{NAME} replay differs (log: {})",
        first.log_path
    );
}

/// Without the step that files its input, a consumer has to fail, and no step before it may.
#[test]
fn a_part_that_files_nothing_is_missed_by_the_part_that_reads_it() {
    let root = root();
    for (dropped, consumer) in [
        ("seed-store", "bd-012-chain"),
        ("bd-012-chain", "append-only"),
        ("bd-032-anchor", "bd-033-closed-cut"),
        ("bd-219-loss", "bd-220-scalar"),
        ("bd-042-releases", "bd-042-freeze"),
    ] {
        let mut script = find_script(NAME).expect("registered");
        script.name = format!("wp-07-m0-without-{dropped}");
        script.steps.retain(|step| step.name != dropped);
        let last = script
            .steps
            .iter()
            .position(|step| step.name == consumer)
            .expect("the consumer is a step");
        script.steps.truncate(last + 1);
        let run = run_script(&root, &script, &RunOptions::default())
            .unwrap_or_else(|e| panic!("without {dropped}: {e}"));
        let failed: Vec<&str> = run
            .steps
            .iter()
            .filter(|record| record.result == StepResult::Fail)
            .map(|record| record.step.as_str())
            .collect();
        assert_eq!(failed, [consumer], "without {dropped}");
        let message = run.failure_message.unwrap_or_default();
        assert!(message.contains(consumer), "without {dropped}: {message}");
    }
}
