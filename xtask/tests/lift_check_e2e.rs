//! Real-binary integration tests for `BD-022`: `e2e:lift-check`, `xtask check-lifts`,
//! `GATE-LIFT-01` record, and planted `FDCARE-REF-527` / `FDCARE-REF-513` refusals.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::{JsonValue, StepResult, parse_json, parse_test_log};
use xtask::toml_lite::{self, Value};
use xtask::workspace::close_reason_lint;

static LIFT_IT_SEQ: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives under repository root")
        .to_path_buf()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let seq = LIFT_IT_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!(
            "fdcare_lift_it_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn cli_e2e_lift_check_writes_log_and_replays_identically() {
    let root = repo_root();

    let out = Command::new(xtask_bin())
        .args(["e2e", "lift-check"])
        .current_dir(&root)
        .output()
        .expect("run xtask e2e lift-check");

    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let log_path = root.join("target/test-logs/lift-check.jsonl");
    assert!(
        log_path.is_file(),
        "expected lift-check log at {}",
        log_path.display()
    );
    let raw = fs::read_to_string(&log_path).expect("read target/test-logs/lift-check.jsonl");
    let (steps, summary) = parse_test_log(&raw).expect("valid v1 e2e JSONL log");
    assert_eq!(summary.test, "e2e:lift-check");
    assert_eq!(summary.steps, 5);
    assert_eq!(summary.passed, 5);
    assert_eq!(summary.failed, 0);
    for s in &steps {
        assert_eq!(s.result, StepResult::Pass, "step '{}' failed", s.step);
    }

    // Planted refusal metadata recorded accurately in the JSONL steps.
    assert_eq!(steps[1].exit_code, 8);
    assert_eq!(steps[1].refusal_code.as_deref(), Some("FDCARE-REF-527"));
    assert_eq!(
        steps[1].refusal_fix.as_deref(),
        Some("a new lift row or analogue")
    );
    assert_eq!(steps[2].exit_code, 8);
    assert_eq!(steps[2].refusal_code.as_deref(), Some("FDCARE-REF-527"));
    assert_eq!(steps[3].exit_code, 8);
    assert_eq!(steps[3].refusal_code.as_deref(), Some("FDCARE-REF-527"));
    assert_eq!(steps[4].exit_code, 6);
    assert_eq!(steps[4].refusal_code.as_deref(), Some("FDCARE-REF-513"));
    assert_eq!(steps[4].refusal_fix.as_deref(), Some("xtask stack drift"));

    // Replay into an isolated log dir and verify timing-zeroed digest parity.
    let tmp = TempDir::new("replay-lift-check");
    let first = Command::new(xtask_bin())
        .args(["e2e", "lift-check", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("initial lift-check run");
    assert_eq!(first.status.code(), Some(0));

    let replay = Command::new(xtask_bin())
        .args(["e2e", "--replay", "lift-check", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("replay lift-check");
    assert_eq!(
        replay.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&replay.stdout),
        String::from_utf8_lossy(&replay.stderr)
    );
    assert!(
        String::from_utf8_lossy(&replay.stdout).contains("ok: replay e2e:lift-check"),
        "unexpected replay output"
    );
}

#[test]
fn cli_check_lifts_planted_defects_and_gate_lift_01_record() {
    let root = repo_root();

    for (kind, expected_exit, expected_code, expected_fix) in [
        (
            "one-byte-edit",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        (
            "one-byte-edit-philox",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        (
            "one-byte-edit-eproc",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        (
            "one-byte-edit-l05",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        (
            "stale-golden",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        (
            "stale-golden-l05",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        (
            "missing-receipt",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        (
            "missing-receipt-l05",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        (
            "missing-archive-blob",
            8,
            "FDCARE-REF-527",
            "a new lift row or analogue",
        ),
        ("short-git-id", 6, "FDCARE-REF-513", "xtask stack drift"),
        ("lock-pin-drift", 6, "FDCARE-REF-513", "xtask stack drift"),
    ] {
        let out = Command::new(xtask_bin())
            .args(["check-lifts", "--planted", kind])
            .current_dir(&root)
            .output()
            .expect("run planted check-lifts");
        assert_eq!(
            out.status.code(),
            Some(expected_exit),
            "kind={kind} stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let parsed = parse_json(String::from_utf8_lossy(&out.stdout).trim())
            .expect("planted check-lifts emits valid JSON");
        let obj = parsed.as_object().expect("JSON object");
        assert_eq!(obj.get("ok"), Some(&JsonValue::Bool(false)));
        assert_eq!(
            obj.get("refusal_code").and_then(JsonValue::as_str),
            Some(expected_code)
        );
        assert_eq!(
            obj.get("refusal_fix").and_then(JsonValue::as_str),
            Some(expected_fix)
        );
    }

    // Verify checked-in gate record `gate_records/GATE-LIFT-01.toml`.
    let gate_rel = "gate_records/GATE-LIFT-01.toml";
    let raw = fs::read_to_string(root.join(gate_rel)).expect("read gate_records/GATE-LIFT-01.toml");
    let doc = toml_lite::parse(&raw).expect("parse GATE-LIFT-01.toml");
    assert_eq!(
        doc.get_path(&["gate", "id"]).and_then(Value::as_str),
        Some("GATE-LIFT-01")
    );
    assert_eq!(
        doc.get_path(&["gate", "milestone"]).and_then(Value::as_str),
        Some("M0")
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
        Some("target/test-logs/lift-check.jsonl")
    );
    let arith = doc
        .get_path(&["gate", "arithmetic"])
        .and_then(Value::as_str)
        .unwrap_or("");
    for tok in [
        "lifts_verified=5/5",
        "files_verified=17/17",
        "goldens_verified=5/5",
        "LocalOnlyPendingReplica",
        "remote_fetchable=false",
        "09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23",
        "0647adfd258ee9e36b2fdb3eae538a5edd8bbd53",
    ] {
        assert!(
            arith.contains(tok),
            "GATE-LIFT-01 arithmetic missing '{tok}': {arith}"
        );
    }
    assert!(
        close_reason_lint(
            "passed: gate_records/GATE-LIFT-01.toml and target/test-logs/lift-check.jsonl"
        )
        .is_ok()
    );
}
