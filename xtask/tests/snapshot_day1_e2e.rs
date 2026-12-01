//! End-to-end verification tests for `e2e:snapshot-day1` (`target/test-logs/snapshot-day1.jsonl`),
//! live week-1 snapshot manifest verification, and `gate_records/GATE-TAPE-01.toml`
//! (`BD-009`, `FMT-VINTAGE-1`, `FMT-CROSS-1`, `GATE-TAPE-01 (f)`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use xtask::e2e::{RunOptions, replay_named, run_named};
use xtask::workspace::close_reason_lint;

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
}

#[test]
fn snapshot_day1_e2e_passes_replays_byte_identically_and_verifies_week1_manifest() {
    let root = repo_root();

    // 1. Verify the real committed week-1 manifest and rows exist and carry honest provenance.
    let week1_manifest = root.join("data/snapshots/week1/week1_manifest.jsonl");
    let week1_rows = root.join("data/snapshots/week1/week1_rows.jsonl");
    assert!(
        week1_manifest.is_file(),
        "missing real week-1 crossing manifest at {}",
        week1_manifest.display()
    );
    assert!(
        week1_rows.is_file(),
        "missing real week-1 FMT-VINTAGE-1 rows at {}",
        week1_rows.display()
    );
    let raw_manifest = fs::read_to_string(&week1_manifest).expect("read week1_manifest.jsonl");
    assert!(raw_manifest.contains("\"format\":\"FMT-CROSS-1\""));
    assert!(raw_manifest.contains("\"format\":\"FMT-VINTAGE-1\""));
    assert!(raw_manifest.contains("\"kind\":\"Captured\""));
    assert!(raw_manifest.contains("\"kind\":\"Missing\""));
    assert!(raw_manifest.contains("BD-003"));
    assert!(
        !raw_manifest.contains("\"kind\":\"Fixture\""),
        "live week-1 manifest must never pass off a Fixture as live"
    );

    // 2. Run registered `e2e:snapshot-day1` through the shared harness, writing canonical
    //    `target/test-logs/snapshot-day1.jsonl`.
    let opts = RunOptions::standard();
    let outcome = run_named(&root, "snapshot-day1", &opts).expect("run e2e:snapshot-day1");
    assert_eq!(
        outcome.effective_exit_code, 0,
        "e2e:snapshot-day1 failed; log={} detail={:?}",
        outcome.log_path, outcome.failure_message
    );
    assert_eq!(outcome.summary.steps, 14);
    assert_eq!(outcome.summary.passed, 14);
    assert_eq!(outcome.summary.failed, 0);
    assert_eq!(outcome.log_path, "target/test-logs/snapshot-day1.jsonl");
    assert!(outcome.full_log_path.is_file());

    // Confirm the JSONL log records Stale exit-4 read, 260 terms-drift hold, and CAS verification.
    let log_raw = fs::read_to_string(&outcome.full_log_path).expect("read snapshot-day1.jsonl");
    assert!(log_raw.contains("snapshot-day1-stale-read-exit-4"));
    assert!(log_raw.contains("snapshot-day1-terms-drift-hold-260"));
    assert!(log_raw.contains("FDCARE-REF-260"));
    assert!(log_raw.contains("Confirm or re-read terms"));
    assert!(log_raw.contains("snapshot-day1-verify-live-week1-manifest"));

    // 3. Deterministic replay yields byte-identical timing-zeroed log and matching digest.
    let replay = replay_named(&root, "snapshot-day1", &opts).expect("replay e2e:snapshot-day1");
    assert!(
        replay.matched,
        "e2e:snapshot-day1 replay must be byte-identical"
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);

    // 4. Verify gate_records/GATE-TAPE-01.toml preserves clauses (a)(d)(e) and records BD-009 (f).
    let gate_path = root.join("gate_records/GATE-TAPE-01.toml");
    let gate_toml = fs::read_to_string(&gate_path).expect("read GATE-TAPE-01.toml");
    for required in [
        "id = \"GATE-TAPE-01\"",
        "outcome = \"Passed\"",
        "log_path = \"target/test-logs/tape-register.jsonl\"",
        "target/test-logs/snapshot-day1.jsonl",
        "data/snapshots/week1/week1_manifest.jsonl",
        "BD-009",
        "clause_f",
        "ADR-LEDGER-10",
    ] {
        assert!(
            gate_toml.contains(required),
            "GATE-TAPE-01.toml missing `{required}`"
        );
    }
    close_reason_lint(
        "GATE-TAPE-01 (a)(d)(e)(f) passed; gate_records/GATE-TAPE-01.toml; target/test-logs/snapshot-day1.jsonl",
    )
    .expect("close-reason-lint must accept GATE-TAPE-01 BD-009 close reason");
}
