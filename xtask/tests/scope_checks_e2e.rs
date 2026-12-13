//! End-to-end integration tests for BD-019 (`GATE-SCOPE-01`, `GATE-LAYER-01`,
//! `GATE-CONTRACT-01`, `e2e:scope-checks`; plan §30.4–§30.9, §34.3).
//!
//! Executes the compiled `xtask` CLI binary in real OS subprocesses (zero mocks):
//! - runs `xtask e2e scope-checks` and `xtask e2e --replay scope-checks`, verifying
//!   `target/test-logs/scope-checks.jsonl` and deterministic replay digest;
//! - runs `xtask check-allowlist`, `xtask check-layers`, `xtask check-seals`,
//!   `xtask check-contracts`, and `xtask check-registry-owners` on the clean repo and
//!   against every planted negative (`524`, `525`, `526`, exit `8`, exact fix text);
//! - validates `gate_records/GATE-SCOPE-01.toml`, `gate_records/GATE-LAYER-01.toml`, and
//!   `gate_records/GATE-CONTRACT-01.toml` against §34.3 and `close_reason_lint`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::e2e::{StepResult, parse_test_log};
use xtask::toml_lite::{self, Value};
use xtask::workspace::close_reason_lint;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives under repo root")
        .to_path_buf()
}

fn run_xtask(args: &[&str]) -> (i32, String, String) {
    let bin = env!("CARGO_BIN_EXE_xtask");
    let output = Command::new(bin)
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("spawn xtask binary");
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (code, stdout, stderr)
}

#[test]
fn cli_m0_command_scope_checks_each_refusal_and_replays() {
    let (code, stdout, stderr) = run_xtask(&["e2e", "m0-command-scope"]);
    assert_eq!(code, 0, "{stdout} {stderr}");
    let path = repo_root().join("target/test-logs/m0-command-scope.jsonl");
    let (steps, summary) = parse_test_log(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(summary.test, "e2e:m0-command-scope");
    assert_eq!(summary.failed, 0);
    for step in &steps {
        assert_eq!(step.result, StepResult::Pass, "{}", step.step);
    }
    for name in [
        "strict-unresolved", "reserved-act-refused", "refuse-ledger-anchor",
        "refuse-demand-vintage-import", "refuse-support-check", "refuse-data-import-review",
        "refuse-data-release-plan",
    ] {
        let step = steps.iter().find(|s| s.step == name).unwrap();
        assert_eq!(step.exit_code, 8);
        assert_eq!(step.refusal_code.as_deref(), Some("FDCARE-REF-524"));
    }
    let real = steps.iter().find(|s| s.step == "real-refused").unwrap();
    assert_eq!(real.exit_code, 7);
    assert_eq!(real.refusal_code.as_deref(), Some("FDCARE-REF-325"));
    let (code, stdout, stderr) = run_xtask(&["e2e", "--replay", "m0-command-scope"]);
    assert_eq!(code, 0, "{stdout} {stderr}");
}

#[test]
fn cli_e2e_scope_checks_writes_log_and_replays_identically() {
    let (code, stdout, stderr) = run_xtask(&["e2e", "scope-checks"]);
    assert_eq!(
        code, 0,
        "xtask e2e scope-checks must exit 0; stdout={stdout}; stderr={stderr}"
    );

    let log_path = repo_root().join("target/test-logs/scope-checks.jsonl");
    assert!(
        log_path.is_file(),
        "expected log file at {}",
        log_path.display()
    );
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", log_path.display()));
    let (steps, summary) = parse_test_log(&log_text)
        .unwrap_or_else(|e| panic!("invalid v1 e2e JSONL log {}: {e}", log_path.display()));
    assert_eq!(summary.test, "e2e:scope-checks");
    assert_eq!(summary.steps, 17, "log={}", log_path.display());
    assert_eq!(summary.passed, 17, "log={}", log_path.display());
    assert_eq!(summary.failed, 0, "log={}", log_path.display());
    for s in &steps {
        assert_eq!(
            s.result,
            StepResult::Pass,
            "step '{}' failed (log={})",
            s.step,
            log_path.display()
        );
    }
    // Verify planted refusal metadata was recorded accurately in the JSONL steps.
    assert_eq!(steps[5].exit_code, 8);
    assert_eq!(steps[5].refusal_code.as_deref(), Some("FDCARE-REF-524"));
    assert_eq!(
        steps[5].refusal_fix.as_deref(),
        Some("wait, or draft an amendment")
    );
    assert_eq!(steps[9].exit_code, 8);
    assert_eq!(steps[9].refusal_code.as_deref(), Some("FDCARE-REF-525"));
    assert_eq!(steps[9].refusal_fix.as_deref(), Some("move the type down"));
    assert_eq!(steps[13].exit_code, 8);
    assert_eq!(steps[13].refusal_code.as_deref(), Some("FDCARE-REF-525"));
    assert_eq!(steps[14].exit_code, 8);
    assert_eq!(steps[14].refusal_code.as_deref(), Some("FDCARE-REF-526"));
    assert_eq!(steps[14].refusal_fix.as_deref(), Some("the named heading"));

    let (rc, r_out, r_err) = run_xtask(&["e2e", "--replay", "scope-checks"]);
    assert_eq!(
        rc,
        0,
        "xtask e2e --replay scope-checks must exit 0 (log={}); stdout={r_out}; stderr={r_err}",
        log_path.display()
    );
}

#[test]
fn cli_scope_checks_planted_defects_and_gate_records_valid() {
    // 1. Clean repo checks all pass with exit 0 and JSON receipt `ok:true`.
    for cmd in [
        &["check-allowlist"][..],
        &["check-layers"][..],
        &["check-seals"][..],
        &["check-contracts"][..],
    ] {
        let (code, stdout, stderr) = run_xtask(cmd);
        assert_eq!(
            code, 0,
            "xtask {:?} must pass on clean repo; stdout={stdout}; stderr={stderr}",
            cmd
        );
        assert!(
            stdout.contains("\"ok\":true") && stdout.contains("\"outcome\":\"Passed\""),
            "expected Passed JSON receipt for {:?}, got: {stdout}",
            cmd
        );
    }

    let (own_code, own_out, own_err) = run_xtask(&["check-registry-owners"]);
    assert_eq!(
        own_code, 0,
        "check-registry-owners must exit 0; stdout={own_out}; stderr={own_err}"
    );

    // 2. Planted negatives via real CLI subprocesses: exit 8 + exact refusal code + exact fix.
    let planted_cases: &[(&[&str], &str, &str)] = &[
        (
            &["check-allowlist", "--planted", "extra-crate"],
            "FDCARE-REF-524",
            "wait, or draft an amendment",
        ),
        (
            &["check-allowlist", "--planted", "extra-bin"],
            "FDCARE-REF-524",
            "wait, or draft an amendment",
        ),
        (
            &["check-allowlist", "--planted", "verb-above-ceiling"],
            "FDCARE-REF-524",
            "wait, or draft an amendment",
        ),
        (
            &["check-allowlist", "--planted", "thirteenth-crate"],
            "FDCARE-REF-524",
            "wait, or draft an amendment",
        ),
        (
            &["check-layers", "--planted", "back-edge"],
            "FDCARE-REF-525",
            "move the type down",
        ),
        (
            &["check-layers", "--planted", "k-type-non-s0"],
            "FDCARE-REF-525",
            "move the type down",
        ),
        (
            &["check-layers", "--planted", "score-simfold"],
            "FDCARE-REF-525",
            "move the type down",
        ),
        (
            &["check-layers", "--planted", "boundary-escape"],
            "FDCARE-REF-525",
            "move the type down",
        ),
        (
            &["check-seals", "--planted", "ops-calls-contracted"],
            "FDCARE-REF-525",
            "move the type down",
        ),
        (
            &["check-contracts", "--planted", "missing-heading"],
            "FDCARE-REF-526",
            "the named heading",
        ),
        (
            &["check-contracts", "--planted", "unknown-refusal"],
            "FDCARE-REF-526",
            "the named heading",
        ),
        (
            &["check-contracts", "--planted", "missing-boundary-section"],
            "FDCARE-REF-526",
            "the named heading",
        ),
    ];

    for (args, expected_code, expected_fix) in planted_cases {
        let (code, stdout, stderr) = run_xtask(args);
        assert_eq!(
            code, 8,
            "xtask {:?} must exit 8; stdout={stdout}; stderr={stderr}",
            args
        );
        assert!(
            stdout.contains("\"ok\":false") && stdout.contains(expected_code),
            "xtask {:?} stdout missing {expected_code}: {stdout}",
            args
        );
        assert!(
            stdout.contains(expected_fix) && stderr.contains(expected_fix),
            "xtask {:?} missing fix '{expected_fix}'; stdout={stdout}; stderr={stderr}",
            args
        );
    }

    // 3. Validate all three gate records (`GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`).
    for (gate_id, rel_path) in [
        ("GATE-SCOPE-01", "gate_records/GATE-SCOPE-01.toml"),
        ("GATE-LAYER-01", "gate_records/GATE-LAYER-01.toml"),
        ("GATE-CONTRACT-01", "gate_records/GATE-CONTRACT-01.toml"),
    ] {
        let full = repo_root().join(rel_path);
        let raw = fs::read_to_string(&full)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", full.display()));
        let doc = toml_lite::parse(&raw)
            .unwrap_or_else(|e| panic!("failed to parse {}: {e}", full.display()));
        assert_eq!(
            doc.get_path(&["gate", "id"]).and_then(Value::as_str),
            Some(gate_id)
        );
        assert_eq!(
            doc.get_path(&["gate", "milestone"]).and_then(Value::as_str),
            Some("M0")
        );
        assert_eq!(
            doc.get_path(&["gate", "owner"]).and_then(Value::as_str),
            Some("§30.9")
        );
        assert_eq!(
            doc.get_path(&["gate", "bead"]).and_then(Value::as_str),
            Some("fdc-program-upi.1.20")
        );
        assert_eq!(
            doc.get_path(&["gate", "effect"]).and_then(Value::as_str),
            Some("Blocks")
        );
        assert_eq!(
            doc.get_path(&["gate", "outcome"]).and_then(Value::as_str),
            Some("Passed")
        );
        assert_eq!(
            doc.get_path(&["gate", "log_path"]).and_then(Value::as_str),
            Some("target/test-logs/scope-checks.jsonl")
        );
        assert!(
            !doc.get_path(&["gate", "command"])
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty(),
            "{rel_path} must declare non-empty command"
        );
        assert!(
            !doc.get_path(&["gate", "arithmetic"])
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty(),
            "{rel_path} must declare non-empty arithmetic"
        );
        close_reason_lint(&format!(
            "{gate_id} passed; record {rel_path}; log target/test-logs/scope-checks.jsonl"
        ))
        .expect("close reason citing gate record must pass close-reason-lint");
    }
}
