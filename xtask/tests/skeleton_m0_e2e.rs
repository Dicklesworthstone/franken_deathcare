//! End-to-end integration test for `e2e:skeleton-m0` (`BD-226`, Walking Skeleton v0 on stubs,
//! plan §39.1, §35.6, `WP-38`).
//!
//! Runs `e2e:skeleton-m0` through the shared harness, writing `target/test-logs/skeleton-m0.jsonl`,
//! and runs `replay_named` to prove byte-identical deterministic replay across two independent
//! sandboxes.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use xtask::e2e::{
    JsonValue, RunOptions, parse_test_log, replay_named, run_named, zero_timing_fields,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask crate sits under repo root")
        .to_path_buf()
}

#[test]
fn e2e_skeleton_m0_runs_and_replays_bit_identically() {
    let root = repo_root();
    let opts = RunOptions::standard();

    let first = run_named(&root, "skeleton-m0", &opts).expect("run e2e:skeleton-m0");
    assert_eq!(
        first.effective_exit_code,
        0,
        "e2e:skeleton-m0 failed (passed={}/{}, log={}): {:?} {:?}",
        first.summary.passed,
        first.summary.steps,
        first.log_path,
        first.failure_message,
        first.summary.failed_assertions
    );
    assert_eq!(first.summary.failed, 0, "log={}", first.log_path);
    assert_eq!(first.log_path, "target/test-logs/skeleton-m0.jsonl");
    assert!(first.full_log_path.is_file());
    let raw = fs::read_to_string(&first.full_log_path).unwrap();
    let (steps, summary) = parse_test_log(&raw).unwrap();
    assert_eq!(summary.seed, 226);
    assert_eq!(summary.world_id, "sim-skeleton-m0-001");
    let seed = steps.first().unwrap();
    assert!(
        seed.evidence_paths
            .iter()
            .any(|p| p == "skeleton-m0/stages.txt")
    );
    for key in [
        "/comparison",
        "/rejected_cell",
        "/comparison_revision",
        "/original_input",
        "/swapped_input",
    ] {
        assert!(
            seed.assertions.iter().any(|a| a.ok
                && a.expect == a.observed
                && a.observed.as_object().is_some_and(|fields| {
                    fields.get("json_path").and_then(JsonValue::as_str) == Some(key)
                })),
            "{key}"
        );
    }

    let replay = replay_named(&root, "skeleton-m0", &opts).expect("replay e2e:skeleton-m0");
    assert!(
        replay.matched,
        "e2e:skeleton-m0 replay diverged (log={}): orig={} replay={}",
        first.log_path, replay.original_digest, replay.replayed_digest
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);

    let dir = root
        .join("target/test-logs")
        .join(format!("skeleton-cli-{}", std::process::id()));
    for args in [
        vec!["e2e", "skeleton-m0"],
        vec!["e2e", "--replay", "skeleton-m0"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .current_dir(&root)
            .args(args)
            .arg("--log-dir")
            .arg(&dir)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let cli = fs::read_to_string(dir.join("skeleton-m0.jsonl")).unwrap();
    assert_eq!(
        zero_timing_fields(&raw).unwrap(),
        zero_timing_fields(&cli).unwrap()
    );
}
