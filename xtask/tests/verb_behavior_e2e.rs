//! `e2e:m0-verb-behavior` through the shared harness: every command scenario runs with one `fdcare`
//! built from this tree, each active verb needs a checked, unrefused answer that follows its input,
//! and the timing-zeroed log must replay byte for byte.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{
    CAS_BLAKE3_PREFIX, RunOptions, find_script, parse_json, replay_named, run_named,
    verify_cas_object,
};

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
    // The report is larger than the log inlines; show what each failed scenario missed.
    let missed: Vec<String> = first
        .steps
        .iter()
        .flat_map(|step| &step.evidence_paths)
        .filter(|path| path.starts_with(CAS_BLAKE3_PREFIX))
        .filter_map(|path| verify_cas_object(&opts.resolved_log_dir(&root), path).ok())
        .filter_map(|bytes| parse_json(String::from_utf8_lossy(&bytes).lines().next()?).ok())
        .filter_map(|report| Some(report.as_object()?.get("failures")?.to_canonical_json()))
        .collect();
    assert_eq!(
        (first.summary.failed, first.summary.passed),
        (0, steps),
        "e2e:{NAME} (log: {}): {:?}\nmissed: {missed:?}\n{}",
        first.log_path,
        first.summary.failed_assertions,
        first.failure_message.as_deref().unwrap_or_default()
    );
    let replay = replay_named(&root, NAME, &opts)
        .unwrap_or_else(|e| panic!("e2e:{NAME} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{NAME} replay differs (log: {})",
        first.log_path
    );
}
