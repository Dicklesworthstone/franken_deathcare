//! Real-binary integration tests for `xtask check-pool-read` (`[H] BD-017`,
//! `fdc-program-upi.1.18`, `audit:pool-read`).
//!
//! Exercises the compiled `xtask` binary against the agent-prepared template
//! `planning/audits/pool-read-template.toml`:
//! - `--prep-check --run-negatives` verifies 3/3 jurisdictions (4 statutory question slots),
//!   0 Verified labels, `OPEN-TRUST-1` disposition, `BD-309`/`BD-004` references, and all 7
//!   isolated negative controls (`verified-label`, `missing-citation`, `missing-jurisdiction`,
//!   `on-unread-marked-assumed`, `missing-bd309-recheck`, `cas-digest-mismatch`,
//!   `unsigned-template-strict`), writing `target/test-logs/pool-read.jsonl` stamped
//!   `prepared_by="agent"`, `performed_by=null`, `human_signoff_required=true`.
//! - Strict mode on the blank template FAILS CLOSED (`FDCARE-REF-526`, exit `8`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
}

#[test]
fn cli_check_pool_read_prep_negatives_and_strict_fail_closed() {
    let root = repo_root();

    let prep = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["check-pool-read", "--prep-check", "--run-negatives", "--json"])
        .current_dir(&root)
        .output()
        .expect("run xtask check-pool-read --prep-check");
    assert_eq!(
        prep.status.code(),
        Some(0),
        "prep-check failed: stdout={} stderr={}",
        String::from_utf8_lossy(&prep.stdout),
        String::from_utf8_lossy(&prep.stderr)
    );
    let stdout = String::from_utf8(prep.stdout).expect("utf8 stdout");
    assert!(stdout.contains("\"jurisdictions_present\":3"), "{stdout}");
    assert!(stdout.contains("\"total_rows\":4"), "{stdout}");
    assert!(stdout.contains("\"verified_rows\":0"), "{stdout}");
    assert!(stdout.contains("\"verifier_recheck_bead\":\"BD-309\""), "{stdout}");
    assert!(stdout.contains("\"verifier_route_bead\":\"BD-004\""), "{stdout}");
    assert!(stdout.contains("\"negatives_run\":7"), "{stdout}");
    assert!(stdout.contains("\"negatives_passed\":7"), "{stdout}");
    assert!(stdout.contains("\"prepared_by\":\"agent\""), "{stdout}");
    assert!(stdout.contains("\"performed_by\":null"), "{stdout}");
    assert!(stdout.contains("\"human_signoff_required\":true"), "{stdout}");

    let report = xtask::e2e::parse_json(stdout.trim()).expect("audit JSON");
    let log_path = PathBuf::from(
        report.as_object().expect("report")["log_path"]
            .as_str()
            .expect("log path"),
    );
    let logs = root.join("target/test-logs");
    assert!(logs.join("pool-read.jsonl").is_file());
    assert_eq!(log_path.parent(), Some(logs.as_path()));
    assert!(log_path.file_name().unwrap().to_str().unwrap().starts_with("pool-read."));
    assert!(log_path.is_file(), "expected log at {}", log_path.display());
    let log_text = fs::read_to_string(&log_path).expect("read pool-read.jsonl");
    assert!(log_text.contains("\"record\":\"row\""), "{log_text}");
    assert!(log_text.contains("\"record\":\"summary\""), "{log_text}");
    assert!(log_text.contains("\"record\":\"negative\""), "{log_text}");

    // Strict mode on the blank template MUST fail closed with exit 8 (526).
    let strict_log = log_path.with_extension("strict.jsonl");
    let strict = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args([
            "check-pool-read",
            "--file",
            "planning/audits/pool-read-template.toml",
            "--log",
            strict_log.to_str().expect("utf8 temp log path"),
        ])
        .current_dir(&root)
        .output()
        .expect("run strict xtask check-pool-read");
    assert_eq!(strict.status.code(), Some(8));
    let strict_err = String::from_utf8_lossy(&strict.stderr);
    assert!(strict_err.contains("FDCARE-REF-526"), "{strict_err}");
    assert!(strict_err.contains(strict_log.to_str().unwrap()), "{strict_err}");
    let refusal = fs::read_to_string(&strict_log).expect("strict log");
    assert!(refusal.contains("FDCARE-REF-526"), "{refusal}");
    assert_eq!(fs::read_to_string(&log_path).unwrap(), log_text);
}
