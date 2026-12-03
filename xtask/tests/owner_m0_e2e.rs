//! End-to-end integration test for `audit:owner-m0` (`BD-018`, `AUDIT-OWNER-M0`).
//!
//! Runs the real compiled `xtask check-owner-m0` CLI subprocess against the live
//! `planning/audits/owner-m0-2026-11-29.md` ruling record and `registries/distribution_targets.toml`,
//! verifies the JSON receipt and `target/test-logs/owner-m0.jsonl` log, and proves all three
//! planted negatives refuse with exact codes and exits.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::e2e::log::{JsonValue, parse_json};
use xtask::owner_m0::{DEFAULT_OWNER_M0_LOG_RELPATH, NEG_OWNER_M0_CASES};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

fn run_xtask(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("spawn xtask binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn cli_check_owner_m0_passes_and_writes_decision_log() {
    let (code, stdout, stderr) = run_xtask(&["check-owner-m0", "--json"]);
    assert_eq!(code, 0, "stdout={stdout}; stderr={stderr}");
    let v = parse_json(stdout.trim()).expect("valid JSON receipt");
    let obj = v.as_object().expect("JSON object");
    assert_eq!(obj.get("ok").and_then(JsonValue::as_bool), Some(true));
    assert_eq!(
        obj.get("audit").and_then(JsonValue::as_str),
        Some("AUDIT-OWNER-M0")
    );
    assert_eq!(obj.get("open_ids_verified"), Some(&JsonValue::Int(3)));
    assert_eq!(
        obj.get("authority_present").and_then(JsonValue::as_bool),
        Some(true)
    );
    assert_eq!(
        obj.get("distribution_targets_empty")
            .and_then(JsonValue::as_bool),
        Some(true)
    );
    assert_eq!(
        obj.get("scope_closed").and_then(JsonValue::as_bool),
        Some(true)
    );
    let doc_digest = obj
        .get("doc_digest")
        .and_then(JsonValue::as_str)
        .expect("doc_digest");
    assert_eq!(doc_digest.len(), 64, "64-hex BLAKE3 digest: {doc_digest}");

    let log_path = repo_root().join(DEFAULT_OWNER_M0_LOG_RELPATH);
    assert!(log_path.is_file(), "expected log at {}", log_path.display());
    let log = fs::read_to_string(&log_path).expect("read owner-m0.jsonl");
    assert!(log.contains("\"audit\":\"AUDIT-OWNER-M0\""), "{log}");
    assert!(log.contains(doc_digest), "{log}");
}

#[test]
fn cli_check_owner_m0_refuses_all_four_planted_negatives() {
    for case in NEG_OWNER_M0_CASES {
        let (code, stdout, stderr) = run_xtask(&["check-owner-m0", "--planted", case]);
        let (want_exit, want_code, want_rule) = match case {
            "blank-answer" => (8, "FDCARE-REF-526", "owner_m0.blank_ruling"),
            "missing-authority" => (8, "FDCARE-REF-526", "owner_m0.missing_authority"),
            "opens-distribution-or-real" => (7, "FDCARE-REF-259", "owner_m0.forbidden_scope"),
            "nonempty-distribution-targets" => (7, "FDCARE-REF-259", "owner_m0.distribution_open"),
            other => panic!("unexpected planted case {other}"),
        };
        assert_eq!(
            code, want_exit,
            "planted '{case}': stdout={stdout}; stderr={stderr}"
        );
        let v = parse_json(stdout.trim()).expect("refusal receipt");
        let obj = v.as_object().expect("JSON object");
        assert_eq!(obj.get("ok").and_then(JsonValue::as_bool), Some(false));
        assert_eq!(
            obj.get("refusal_code").and_then(JsonValue::as_str),
            Some(want_code),
            "planted '{case}': {stdout}"
        );
        assert_eq!(
            obj.get("rule").and_then(JsonValue::as_str),
            Some(want_rule),
            "planted '{case}': {stdout}"
        );
    }
}
