//! Real-binary integration tests for `xtask check-day1-manifest` (`[H] BD-003`,
//! `fdc-program-upi.1.4`, `audit:day1-manifest`).
//!
//! Exercises the compiled `xtask` binary against the repository's real
//! `data/snapshots/week1/week1_manifest.jsonl` + real BLAKE3 CAS payloads:
//! - `--prep-check --run-negatives` passes 7/7 §10.4 lanes, 5/5 real CAS SHA-256 + BLAKE3
//!   re-derivations (0 mismatches), and all 7 isolated negative controls, writing
//!   `target/test-logs/day1-manifest.jsonl` stamped `prepared_by="agent"`, `performed_by=null`,
//!   `human_signoff_required=true`.
//! - Strict mode against the unsigned template FAILS CLOSED (`FDCARE-REF-526`, exit `8`).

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
fn cli_check_day1_manifest_prep_negatives_and_strict_fail_closed() {
    let root = repo_root();

    let prep = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["check-day1-manifest", "--prep-check", "--run-negatives", "--json"])
        .current_dir(&root)
        .output()
        .expect("run xtask check-day1-manifest --prep-check");
    assert_eq!(
        prep.status.code(),
        Some(0),
        "prep-check failed: stdout={} stderr={}",
        String::from_utf8_lossy(&prep.stdout),
        String::from_utf8_lossy(&prep.stderr)
    );
    let stdout = String::from_utf8(prep.stdout).expect("utf8 stdout");
    assert!(stdout.contains("\"lanes_present\":7"), "{stdout}");
    assert!(stdout.contains("\"digest_mismatches\":0"), "{stdout}");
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
    assert!(logs.join("day1-manifest.jsonl").is_file());
    assert_eq!(log_path.parent(), Some(logs.as_path()));
    assert!(log_path.file_name().unwrap().to_str().unwrap().starts_with("day1-manifest."));
    assert!(log_path.is_file(), "expected log at {}", log_path.display());
    let log_text = fs::read_to_string(&log_path).expect("read day1-manifest.jsonl");
    assert!(log_text.contains("\"record\":\"lane\""), "{log_text}");
    assert!(log_text.contains("\"record\":\"summary\""), "{log_text}");
    assert!(log_text.contains("\"record\":\"negative\""), "{log_text}");

    // Strict mode against the unsigned template MUST fail closed with exit 8 (526).
    let strict_log = log_path.with_extension("strict.jsonl");
    let strict = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args([
            "check-day1-manifest",
            "--witness",
            "planning/audits/day1-manifest-witness-template.toml",
            "--log",
            strict_log.to_str().expect("utf8 temp log path"),
        ])
        .current_dir(&root)
        .output()
        .expect("run strict xtask check-day1-manifest");
    assert_eq!(strict.status.code(), Some(8));
    let strict_err = String::from_utf8_lossy(&strict.stderr);
    assert!(strict_err.contains("FDCARE-REF-526"), "{strict_err}");
    assert!(strict_err.contains(strict_log.to_str().unwrap()), "{strict_err}");
    let refusal = fs::read_to_string(&strict_log).expect("strict log");
    assert!(refusal.contains("FDCARE-REF-526"), "{refusal}");
    assert_eq!(fs::read_to_string(&log_path).unwrap(), log_text);
}
