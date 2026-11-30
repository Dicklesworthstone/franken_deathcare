//! Real-binary integration tests for `BD-020`: `e2e:stack-drift`, `xtask stack drift`,
//! `xtask check-cx`, `xtask check-closure` (`GATE-SUB-01`), `xtask stack pin-bump-dry-run`
//! (`GATE-PIN-BUMP`), and checked-in gate records.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::{JsonValue, StepResult, parse_json, parse_test_log};
use xtask::toml_lite::{self, Value};
use xtask::workspace::close_reason_lint;

static STACK_IT_SEQ: AtomicU64 = AtomicU64::new(0);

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
        let seq = STACK_IT_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!(
            "fdcare_stack_it_{label}_{}_{seq}",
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
fn cli_e2e_stack_drift_writes_log_and_replays_identically() {
    let root = repo_root();

    // Run `e2e:stack-drift` via the shared harness writing `target/test-logs/stack-drift.jsonl`.
    let out = Command::new(xtask_bin())
        .args(["e2e", "stack-drift"])
        .current_dir(&root)
        .output()
        .expect("run xtask e2e stack-drift");

    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let log_path = root.join("target/test-logs/stack-drift.jsonl");
    assert!(
        log_path.is_file(),
        "expected stack-drift log at {}",
        log_path.display()
    );
    let raw = fs::read_to_string(&log_path).expect("read target/test-logs/stack-drift.jsonl");
    let (steps, summary) = parse_test_log(&raw).expect("valid v1 e2e JSONL log");
    assert_eq!(summary.test, "e2e:stack-drift");
    assert_eq!(summary.steps, 7);
    assert_eq!(summary.passed, 7);
    assert_eq!(summary.failed, 0);
    assert_eq!(steps.len(), 7);
    for s in &steps {
        assert_eq!(s.result, StepResult::Pass, "step '{}' failed", s.step);
    }

    // Verify expected refusal metadata recorded on planted-negative steps.
    assert_eq!(steps[1].exit_code, 6);
    assert_eq!(steps[1].refusal_code.as_deref(), Some("FDCARE-REF-513"));
    assert_eq!(steps[1].refusal_fix.as_deref(), Some("xtask stack drift"));

    assert_eq!(steps[2].exit_code, 6);
    assert_eq!(steps[2].refusal_code.as_deref(), Some("FDCARE-REF-513"));
    assert_eq!(steps[2].refusal_fix.as_deref(), Some("xtask stack drift"));

    assert_eq!(steps[4].exit_code, 8);
    assert_eq!(steps[4].refusal_code.as_deref(), Some("FDCARE-REF-511"));
    assert_eq!(steps[4].refusal_fix.as_deref(), Some("take KernelCtl"));

    // Replay into an isolated log dir and verify digest parity.
    let tmp = TempDir::new("replay-stack-drift");
    let first = Command::new(xtask_bin())
        .args(["e2e", "stack-drift", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("initial stack-drift run in temp log dir");
    assert_eq!(first.status.code(), Some(0));

    let replay = Command::new(xtask_bin())
        .args(["e2e", "--replay", "stack-drift", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("replay stack-drift");
    assert_eq!(
        replay.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&replay.stdout),
        String::from_utf8_lossy(&replay.stderr)
    );
    let replay_stdout = String::from_utf8_lossy(&replay.stdout);
    assert!(
        replay_stdout.contains("ok: replay e2e:stack-drift"),
        "unexpected replay output: {replay_stdout}"
    );
}

#[test]
fn cli_five_drift_kinds_stray_cx_closure_and_pin_bump_dry_run() {
    let root = repo_root();
    let lock_before =
        fs::read(root.join("franken-stack.lock")).expect("read franken-stack.lock before");

    for (kind, expected_row) in [
        ("checksum", "FD-AS-00"),
        ("short-git-id", "FD-FSIM-LIFT"),
        ("toolchain", "FD-RUST-00"),
        ("blob-id", "FD-FSIM-LIFT"),
        ("binary-digest", "FD-FA-PLANTED"),
    ] {
        let out = Command::new(xtask_bin())
            .args(["stack", "drift", "--planted", kind])
            .current_dir(&root)
            .output()
            .expect("run planted stack drift");
        assert_eq!(
            out.status.code(),
            Some(6),
            "kind={kind} stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let parsed = parse_json(String::from_utf8_lossy(&out.stdout).trim())
            .expect("planted stack drift emits valid JSON");
        let obj = parsed.as_object().expect("JSON object");
        assert_eq!(obj.get("ok"), Some(&JsonValue::Bool(false)));
        assert_eq!(
            obj.get("refusal_code").and_then(JsonValue::as_str),
            Some("FDCARE-REF-513")
        );
        assert_eq!(
            obj.get("refusal_fix").and_then(JsonValue::as_str),
            Some("xtask stack drift")
        );
        assert_eq!(
            obj.get("row_id").and_then(JsonValue::as_str),
            Some(expected_row),
            "drift kind '{kind}' must name row '{expected_row}'"
        );
    }

    // Planted stray Cx -> exit 8, FDCARE-REF-511, fix "take KernelCtl".
    let cx_out = Command::new(xtask_bin())
        .args(["check-cx", "--planted", "stray-cx"])
        .current_dir(&root)
        .output()
        .expect("run planted stray-cx");
    assert_eq!(cx_out.status.code(), Some(8));
    let cx_json = parse_json(String::from_utf8_lossy(&cx_out.stdout).trim()).expect("cx JSON");
    let cx_obj = cx_json.as_object().expect("cx JSON object");
    assert_eq!(
        cx_obj.get("refusal_code").and_then(JsonValue::as_str),
        Some("FDCARE-REF-511")
    );
    assert_eq!(
        cx_obj.get("refusal_fix").and_then(JsonValue::as_str),
        Some("take KernelCtl")
    );

    // `xtask check-closure` passes with 1 main asupersync id, 0 banned crates, 0 stray Cx.
    let cl_out = Command::new(xtask_bin())
        .args(["check-closure"])
        .current_dir(&root)
        .output()
        .expect("run xtask check-closure");
    assert_eq!(
        cl_out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&cl_out.stdout),
        String::from_utf8_lossy(&cl_out.stderr)
    );
    let cl_json = parse_json(String::from_utf8_lossy(&cl_out.stdout).trim()).expect("closure JSON");
    let cl_obj = cl_json.as_object().expect("closure JSON object");
    assert_eq!(cl_obj.get("ok"), Some(&JsonValue::Bool(true)));
    assert_eq!(
        cl_obj
            .get("main_asupersync_ids")
            .and_then(JsonValue::as_i128),
        Some(1)
    );
    assert_eq!(
        cl_obj.get("banned_crates").and_then(JsonValue::as_i128),
        Some(0)
    );
    assert_eq!(cl_obj.get("stray_cx").and_then(JsonValue::as_i128), Some(0));
    assert_eq!(
        cl_obj
            .get("ingest_closure_digest")
            .and_then(JsonValue::as_str)
            .map(str::len),
        Some(64)
    );

    // `xtask stack pin-bump-dry-run` passes on fixture and leaves live franken-stack.lock untouched.
    let pb_out = Command::new(xtask_bin())
        .args(["stack", "pin-bump-dry-run"])
        .current_dir(&root)
        .output()
        .expect("run xtask stack pin-bump-dry-run");
    assert_eq!(
        pb_out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&pb_out.stdout),
        String::from_utf8_lossy(&pb_out.stderr)
    );
    let pb_json =
        parse_json(String::from_utf8_lossy(&pb_out.stdout).trim()).expect("pin-bump JSON");
    let pb_obj = pb_json.as_object().expect("pin-bump JSON object");
    assert_eq!(pb_obj.get("ok"), Some(&JsonValue::Bool(true)));
    assert_eq!(
        pb_obj.get("touched_crates").and_then(JsonValue::as_i128),
        Some(1)
    );
    assert_eq!(
        pb_obj.get("max_crates").and_then(JsonValue::as_i128),
        Some(8)
    );

    let lock_after =
        fs::read(root.join("franken-stack.lock")).expect("read franken-stack.lock after");
    assert_eq!(
        lock_before, lock_after,
        "dry run and planted checks must never mutate live franken-stack.lock"
    );
}

#[test]
fn gate_records_sub_01_and_pin_bump_are_valid_and_lint_clean() {
    let root = repo_root();

    for (rel, expected_id, expected_log_path, required_arith_tokens) in [
        (
            "gate_records/GATE-SUB-01.toml",
            "GATE-SUB-01",
            "target/test-logs/sub-01.jsonl",
            &[
                "main_asupersync_ids=1",
                "banned_crates=0",
                "stray_cx=0",
                "ingest_closure_blake3=",
                "target/test-logs/stack-drift.jsonl",
            ][..],
        ),
        (
            "gate_records/GATE-PIN-BUMP.toml",
            "GATE-PIN-BUMP",
            "target/test-logs/stack-drift.jsonl",
            &[
                "mode=dry_run",
                "touched_crates=1/8",
                "coupled_rows_consistent=true",
                "goldens_rerun=true",
            ][..],
        ),
    ] {
        let full = root.join(rel);
        let raw =
            fs::read_to_string(&full).unwrap_or_else(|e| panic!("missing gate record {rel}: {e}"));
        let doc = toml_lite::parse(&raw).unwrap_or_else(|e| panic!("invalid TOML in {rel}: {e}"));
        assert_eq!(
            doc.get_path(&["gate", "id"]).and_then(Value::as_str),
            Some(expected_id)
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
            Some(expected_log_path)
        );
        if expected_id == "GATE-SUB-01" {
            assert_eq!(
                doc.get_path(&["gate", "e2e_log_path"])
                    .and_then(Value::as_str),
                Some("target/test-logs/stack-drift.jsonl")
            );
        }
        let cmd = doc
            .get_path(&["gate", "command"])
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(!cmd.is_empty(), "{rel} missing command");
        let arith = doc
            .get_path(&["gate", "arithmetic"])
            .and_then(Value::as_str)
            .unwrap_or("");
        for tok in required_arith_tokens {
            assert!(
                arith.contains(tok),
                "{rel} arithmetic missing '{tok}': {arith}"
            );
        }
        assert!(
            close_reason_lint(&format!(
                "passed: {rel} and target/test-logs/stack-drift.jsonl"
            ))
            .is_ok()
        );
    }
}
