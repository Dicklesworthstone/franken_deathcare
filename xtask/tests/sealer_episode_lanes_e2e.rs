//! `e2e:sealer-episode-lanes` (fdc-program-upi.1.179) through the shared harness with the `fdcare-sealer` binary
//! built from this tree, logged to `target/test-logs/sealer-episode-lanes.jsonl`, run twice and compared after the
//! harness's timing normalization.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{JsonValue, RunOptions, find_script, replay_named, run_named};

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
    // Every step keeps the sealer's reply as its evidence file and records the build, the sealer's identity and
    // who ran it.
    for step in &first.steps {
        assert!(
            step.evidence_paths.contains(&format!("{}.json", step.step)),
            "{}: {:?}",
            step.step,
            step.evidence_paths
        );
        let passed = |key: &str| {
            step.assertions.iter().any(|a| {
                a.ok && a.expect.as_object().is_some_and(|o| {
                    o.contains_key(key) || o.get("json_path").and_then(JsonValue::as_str) == Some(key)
                })
            })
        };
        assert!(passed("compiled_xtask_and_inputs"), "{}: no build provenance", step.step);
        assert!(passed("/role"), "{}: no role", step.step);
    }
    let replay = replay_named(&root, NAME, &opts)
        .unwrap_or_else(|e| panic!("e2e:{NAME} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{NAME} replay differs (log: {})",
        first.log_path
    );
}
