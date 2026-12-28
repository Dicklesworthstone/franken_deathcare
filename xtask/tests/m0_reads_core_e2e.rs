//! End-to-end integration test for `e2e:m0-reads-core` (`BD-058`, `GATE-ENV-DC-01`).
//!
//! Runs the shared deterministic `xtask e2e` harness on `m0-reads-core` (writing
//! `target/test-logs/m0-reads-core.jsonl`) against the `fdcare` binary built from this tree and a
//! partition provisioned by `fdcare-lab --m0-reads-seed`, and verifies byte-identical
//! timing-zeroed replay.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{
    RunOptions, find_script, parse_test_log, registered_script_names, replay_named, run_named,
    zero_timing_fields,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

#[test]
fn e2e_m0_reads_core_runs_through_shared_harness_and_replays_byte_identically() {
    assert!(
        registered_script_names()
            .iter()
            .any(|n| n == "m0-reads-core"),
        "m0-reads-core must be registered"
    );
    let steps = find_script("e2e:m0-reads-core")
        .expect("registered")
        .steps
        .len();
    let root = repo_root();
    let opts = RunOptions::default();

    let first = run_named(&root, "m0-reads-core", &opts)
        .unwrap_or_else(|e| panic!("e2e:m0-reads-core run failed: {e}"));
    let log_path = first.log_path.clone();
    // Keep the first fixture error visible even when later reads fail on missing inputs.
    assert_eq!(
        first.summary.failed,
        0,
        "e2e:m0-reads-core missed {} assertions (log {log_path})\n{:.2048}",
        first.summary.failed_assertions.len(),
        first.failure_message.as_deref().unwrap_or_default()
    );
    assert_eq!(
        first.summary.passed, steps,
        "every step passes (log: {log_path})"
    );
    assert!(
        root.join(&log_path).is_file(),
        "expected JSONL log at {log_path}"
    );

    let original = std::fs::read_to_string(&first.full_log_path).unwrap();
    let (records, summary) = parse_test_log(&original).unwrap();
    assert_eq!(summary.world_id, "sim-m0-reads-core-001");
    assert_eq!(summary.seed, 58);
    let i = records
        .iter()
        .position(|r| r.step == "refclass-list")
        .unwrap();
    for (row, phase) in [
        (&records[i], "refclass-list"),
        (&records[i + 1], "refclass-inputs"),
    ] {
        assert_eq!(row.schema_version, 1);
        assert_eq!(row.command, ["xtask", "m0-reads-fixture", phase]);
        assert_eq!(row.world_id, summary.world_id);
        assert_eq!(row.seed, summary.seed);
        assert_eq!(row.exit_code, 0);
        assert!(row.refusal_code.is_none() && row.refusal_fix.is_none());
        assert!(row.assertions.iter().all(|a| a.ok));
    }
    for path in [
        "m0-reads/refclass-list.json",
        "registries/verbs.toml",
        "registries/lifts.toml",
        "crates/fdcare-cli/tests/goldens/envelopes/refclass_list.golden.json",
        "crates/fdcare-claim/src/lift/refclass.rs",
    ] {
        assert!(
            records[i + 1].evidence_paths.iter().any(|p| p == path),
            "{path}"
        );
    }

    let replay = replay_named(&root, "m0-reads-core", &opts)
        .unwrap_or_else(|e| panic!("e2e:m0-reads-core replay failed (log: {log_path}): {e}"));
    assert!(
        replay.matched,
        "e2e:m0-reads-core replay differs (original {log_path}, replay {})\n{:.2048}",
        replay.outcome.log_path,
        replay
            .outcome
            .failure_message
            .as_deref()
            .unwrap_or_default()
    );
    assert_eq!(
        first.summary.log_digest, replay.replayed_digest,
        "e2e:m0-reads-core log digest drifted across replay (log: {log_path})"
    );
    let repeated = std::fs::read_to_string(&replay.outcome.full_log_path).unwrap();
    assert_eq!(
        zero_timing_fields(&original).unwrap(),
        zero_timing_fields(&repeated).unwrap()
    );
}
