//! End-to-end integration tests for BD-225 (`audit:ingest-airlock`, `e2e:ingest-airlock`; plan §29.7,
//! §29.12, App. H.23).
//!
//! Executes the compiled `xtask` binary in real OS subprocesses (zero mocks): the audit builds the real
//! `fdcare-ingest` binary from the locked closure, recomputes the row's digests, runs one real control
//! call under the row's `ResourceBudget`, and then each planted negative is refused with its exact
//! refusal code and fix text.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

use xtask::airlock::PLANTED_AIRLOCK_CASES;
use xtask::e2e::log::{JsonValue, parse_json, zero_timing_fields};
use xtask::e2e::script::registered_script_names;
use xtask::e2e::{StepResult, parse_test_log};

/// The planted CPU and memory negatives stream 100+ MiB through a real child and the audit builds
/// the ingest closure: run the tests of this file one at a time so they never starve each other.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives under repo root")
        .to_path_buf()
}

fn run_xtask(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("spawn xtask binary");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The failing step lines of an e2e log, for assertion messages.
fn failing_steps(log: &Path) -> String {
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains("\"result\":\"fail\""))
        .collect::<Vec<_>>()
        .join("\n")
}

fn field<'a>(v: &'a JsonValue, key: &str) -> Option<&'a JsonValue> {
    v.as_object().and_then(|m| m.get(key))
}

#[test]
fn cli_check_airlock_passes_on_the_live_row_and_records_its_digests() {
    let _guard = serial();
    let (code, stdout, stderr) = run_xtask(&["check-airlock", "--json"]);
    assert_eq!(code, 0, "stdout={stdout}; stderr={stderr}");
    let v = parse_json(stdout.trim()).expect("one JSON receipt");
    assert_eq!(field(&v, "ok").and_then(JsonValue::as_bool), Some(true));
    assert_eq!(
        field(&v, "gate").and_then(JsonValue::as_str),
        Some("audit:ingest-airlock")
    );
    assert_eq!(
        field(&v, "effect_class").and_then(JsonValue::as_str),
        Some("Pure")
    );
    let closure = field(&v, "closure_digest")
        .and_then(JsonValue::as_str)
        .expect("closure digest");
    assert_eq!(
        field(&v, "producer").and_then(JsonValue::as_str),
        Some(closure),
        "closure digest must equal data.producer"
    );
    for key in ["binary_digest", "audit_digest", "admitted_binary"] {
        let d = field(&v, key).and_then(JsonValue::as_str).expect(key);
        assert_eq!(d.len(), 64, "{key} is a BLAKE3 hex digest");
    }
    let compare = field(&v, "binary_compare")
        .and_then(JsonValue::as_str)
        .expect("binary_compare");
    assert!(
        matches!(compare, "matched" | "host-bound-not-compared"),
        "{compare}"
    );
    assert_eq!(
        field(&v, "receipts")
            .and_then(|r| field(r, "status"))
            .and_then(JsonValue::as_str),
        Some("OPEN"),
        "no independent receipt exists; the audit must not claim one"
    );
    let (_, again, _) = run_xtask(&["check-airlock", "--json"]);
    let v2 = parse_json(again.trim()).expect("second receipt");
    assert_eq!(
        field(&v, "audit_digest"),
        field(&v2, "audit_digest"),
        "the audit digest is stable across runs"
    );
}

#[test]
fn cli_check_airlock_refuses_every_planted_negative_with_its_code_and_fix() {
    let _guard = serial();
    for &case in PLANTED_AIRLOCK_CASES {
        let (code, stdout, stderr) = run_xtask(&["check-airlock", "--planted", case]);
        assert_eq!(
            code, 8,
            "planted '{case}': stdout={stdout}; stderr={stderr}"
        );
        let v = parse_json(stdout.trim()).expect("refusal receipt");
        let (want_code, want_fix) =
            if matches!(case, "binary-digest" | "closure-digest" | "producer-digest") {
                ("FDCARE-REF-514", "rebuild at the pin")
            } else {
                ("FDCARE-REF-524", "wait, or draft an amendment")
            };
        assert_eq!(
            field(&v, "refusal_code").and_then(JsonValue::as_str),
            Some(want_code),
            "planted '{case}': {stdout}"
        );
        assert_eq!(
            field(&v, "refusal_fix").and_then(JsonValue::as_str),
            Some(want_fix),
            "planted '{case}'"
        );
        assert_eq!(field(&v, "planted").and_then(JsonValue::as_str), Some(case));
    }
}

#[test]
fn cli_e2e_ingest_airlock_writes_log_and_replays_identically() {
    let _guard = serial();
    assert!(
        registered_script_names()
            .iter()
            .any(|n| n == "ingest-airlock"),
        "ingest-airlock must be registered for `xtask e2e --all`"
    );
    let (code, stdout, stderr) = run_xtask(&["e2e", "ingest-airlock"]);
    let log_path = repo_root().join("target/test-logs/ingest-airlock.jsonl");
    assert_eq!(
        code,
        0,
        "stdout={stdout}; stderr={stderr}; failing={}",
        failing_steps(&log_path)
    );
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", log_path.display()));
    let (steps, summary) = parse_test_log(&log_text)
        .unwrap_or_else(|e| panic!("invalid e2e log {}: {e}", log_path.display()));
    assert_eq!(summary.test, "e2e:ingest-airlock");
    assert_eq!(summary.steps, 1 + PLANTED_AIRLOCK_CASES.len());
    assert_eq!(summary.failed, 0, "log={}", log_path.display());
    for s in &steps {
        assert_eq!(
            s.result,
            StepResult::Pass,
            "step '{}' (log={})",
            s.step,
            log_path.display()
        );
    }
    let before = zero_timing_fields(&log_text).expect("normalize original log");
    let (rc, r_out, r_err) = run_xtask(&["e2e", "--replay", "ingest-airlock"]);
    let after = zero_timing_fields(&fs::read_to_string(&log_path).expect("replayed log"))
        .expect("normalize replayed log");
    for (i, (a, b)) in before.lines().zip(after.lines()).enumerate() {
        assert_eq!(a, b, "log line {i} differs between the run and its replay");
    }
    assert_eq!(
        rc,
        0,
        "replay (log={}); stdout={r_out}; stderr={r_err}",
        log_path.display()
    );
}

#[test]
fn e2e_ingest_airlock_logs_are_identical_across_two_runs() {
    let _guard = serial();
    let root = repo_root();
    let mut normalized = Vec::new();
    for tag in ["a", "b"] {
        let dir = root.join(format!("target/ingest-airlock-determinism-{tag}"));
        let (code, stdout, stderr) = run_xtask(&[
            "e2e",
            "ingest-airlock",
            "--log-dir",
            &dir.display().to_string(),
        ]);
        assert_eq!(
            code,
            0,
            "run {tag}: stdout={stdout}; stderr={stderr}; failing={}",
            failing_steps(&dir.join("ingest-airlock.jsonl"))
        );
        let raw = fs::read_to_string(dir.join("ingest-airlock.jsonl")).expect("log");
        normalized.push(zero_timing_fields(&raw).expect("normalize"));
    }
    let (a, b) = (&normalized[0], &normalized[1]);
    for (i, (la, lb)) in a.lines().zip(b.lines()).enumerate() {
        assert_eq!(la, lb, "log line {i} differs between two runs");
    }
    assert_eq!(a.lines().count(), b.lines().count());
}
