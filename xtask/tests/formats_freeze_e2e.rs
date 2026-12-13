//! End-to-end verification for `BD-034` (`e2e:formats-freeze`, `ADR-LEDGER-03`, `golden:formats-m0`).
//!
//! Runs the shared deterministic `xtask e2e` harness on `formats-freeze` (writing
//! `target/test-logs/formats-freeze.jsonl`), verifies exit 0 on the clean repository and exit
//! nonzero naming the offending format on all 5 negative defect mutations in isolated temp copies,
//! verifies byte-identical replay, and prints the log path on any failure.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use xtask::e2e::{RunOptions, replay_named, run_named};
use xtask::formats::{
    NEGATIVE_FORMAT_DEFECT_CASES, execute_formats_subcommand, execute_freeze_formats_subcommand,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

#[test]
fn e2e_formats_freeze_runs_through_shared_harness_and_replays_byte_identically() {
    let root = repo_root();
    let opts = RunOptions::default();

    let first = run_named(&root, "formats-freeze", &opts)
        .unwrap_or_else(|e| panic!("e2e:formats-freeze run failed: {e}"));
    let log_path = first.log_path.clone();

    assert_eq!(
        first.summary.failed, 0,
        "e2e:formats-freeze had failed steps (log: {log_path}): {:?}",
        first.summary.failed_assertions
    );
    assert_eq!(
        first.summary.passed,
        1 + NEGATIVE_FORMAT_DEFECT_CASES.len(),
        "expected 1 clean + {} negative defect steps (log: {log_path})",
        NEGATIVE_FORMAT_DEFECT_CASES.len()
    );
    assert!(
        root.join(&log_path).is_file(),
        "expected JSONL log at {log_path}"
    );

    let raw_log = fs::read_to_string(root.join(&log_path))
        .unwrap_or_else(|e| panic!("failed reading {log_path}: {e}"));
    assert!(
        !raw_log.trim().is_empty(),
        "JSONL log {log_path} must not be empty"
    );
    for (idx, line) in raw_log.lines().enumerate() {
        assert!(
            line.contains("\"schema_version\":1"),
            "line {idx} of {log_path} missing schema_version:1: {line}"
        );
    }

    let replay = replay_named(&root, "formats-freeze", &opts)
        .unwrap_or_else(|e| panic!("e2e:formats-freeze replay failed (log: {log_path}): {e}"));
    assert!(
        replay.matched,
        "e2e:formats-freeze replay was not byte-identical (log: {log_path})"
    );
    assert_eq!(
        first.summary.log_digest, replay.replayed_digest,
        "e2e:formats-freeze log digest drifted across replay (log: {log_path})"
    );

    // Direct CLI verification for `xtask formats` and `xtask freeze-formats --check`.
    let (code, stdout, stderr) = execute_formats_subcommand(&[], &root);
    assert_eq!(
        code, 0,
        "xtask formats failed (log: {log_path}): {stderr}"
    );
    assert!(stdout.contains("FMT-LEDGER-1"));
    assert!(stdout.contains("FMT-SCALAR-1"));
    assert!(stdout.contains("FMT-ENV-1"));
    assert!(stdout.contains("BD-009"));

    let (check_code, check_out, check_err) = execute_freeze_formats_subcommand(
        &[
            "--check".to_owned(),
            "--no-fuzz".to_owned(),
            "--log-file".to_owned(),
            "target/test-logs/formats-freeze-detail.jsonl".to_owned(),
            "--json".to_owned(),
        ],
        &root,
    );
    assert_eq!(
        check_code, 0,
        "xtask freeze-formats --check failed (log: {log_path}): {check_err}"
    );
    assert!(check_out.contains("\"ok\":true"));
    assert!(check_out.contains("\"total_formats\":63"));
    // Independently account for each of the five remaining BD-034 owners.
    let mut binary = 13;
    let mut text = 13;
    for (id, owner) in [
        ("FMT-ISSUER-MIRROR-1", "BD-040"),
        ("FMT-ASSETBASE-CORE-1", "BD-043"),
        ("FMT-ASSETBASE-ODBL-1", "BD-043"),
        ("FMT-ATLAS-2", "BD-044"),
        ("FMT-TRUSTBASE-1", "BD-064"),
    ] {
        if check_out.contains(&format!("\"id\":\"{id}\"")) {
            assert!(check_out.contains(&format!("\"id\":\"{id}\",\"owning_bead\":\"{owner}\"")));
        } else if id == "FMT-ATLAS-2" {
            binary += 1;
        } else {
            text += 1;
        }
    }
    for (field, count) in [
        ("frozen_binary_formats", binary),
        ("frozen_text_formats", text),
        ("binary_fuzz_targets_verified", binary),
        ("pending_m0_count", 31 - binary - text),
        ("draft_later_formats", 32),
    ] {
        assert!(check_out.contains(&format!("\"{field}\":{count},")), "{check_out}");
    }
}

#[test]
fn format_exit_transition_checks_strict_exit_and_replays() {
    let root = repo_root();
    let opts = RunOptions::default();
    let name = "format-exit-transition";
    let first = run_named(&root, name, &opts).unwrap();
    assert_eq!(first.summary.failed, 0, "{:?}", first.summary.failed_assertions);
    assert_eq!(first.summary.passed, 9);
    assert_eq!(first.log_path, "target/test-logs/format-exit-transition.jsonl");
    assert!(root.join(&first.log_path).is_file());
    let replay = replay_named(&root, name, &opts).unwrap();
    assert!(replay.matched);
    assert_eq!(first.summary.log_digest, replay.replayed_digest);
}
