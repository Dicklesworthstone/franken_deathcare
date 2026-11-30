//! Real-binary integration tests for `BD-013`: `xtask lab-run`, `e2e:lab-run`,
//! `target/test-logs/lab-run.jsonl`, 12 fed oracles (`E110`), repeatable FDC BLAKE3
//! trace digests (`INV-CX-8`), and the planted-leak nonzero exit fixture.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::{JsonValue, StepResult, parse_json, parse_test_log, verify_cas_object};
use xtask::lab::FED_ORACLE_NAMES;
use xtask::workspace::close_reason_lint;

static LAB_IT_SEQ: AtomicU64 = AtomicU64::new(0);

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
        let seq = LAB_IT_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("fdcare_lab_it_{label}_{}_{seq}", std::process::id()));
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

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

#[test]
fn cli_xtask_lab_run_executes_all_suites_and_repeatable_trace_digest() {
    let root = repo_root();

    let run1 = Command::new(xtask_bin())
        .args(["lab-run", "--suite", "all", "--seeds", "0..2", "--json"])
        .current_dir(&root)
        .output()
        .expect("run xtask lab-run (pass 1)");
    assert_eq!(
        run1.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&run1.stdout),
        String::from_utf8_lossy(&run1.stderr)
    );

    let run2 = Command::new(xtask_bin())
        .args(["lab-run", "--suite", "all", "--seeds", "0..2", "--json"])
        .current_dir(&root)
        .output()
        .expect("run xtask lab-run (pass 2)");
    assert_eq!(
        run2.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&run2.stdout),
        String::from_utf8_lossy(&run2.stderr)
    );

    let parsed1 = parse_json(String::from_utf8_lossy(&run1.stdout).trim())
        .expect("pass 1 emits valid JSON");
    let parsed2 = parse_json(String::from_utf8_lossy(&run2.stdout).trim())
        .expect("pass 2 emits valid JSON");
    assert_eq!(
        parsed1, parsed2,
        "identical seeds must yield bit-for-bit identical lab-run JSON"
    );

    let obj = parsed1.as_object().expect("JSON object");
    assert_eq!(obj.get("ok"), Some(&JsonValue::Bool(true)));
    assert_eq!(obj.get("fed_oracle_count"), Some(&JsonValue::Int(12)));
    assert_eq!(obj.get("total_runs"), Some(&JsonValue::Int(12)));
    assert_eq!(obj.get("passed_runs"), Some(&JsonValue::Int(12)));
    assert_eq!(obj.get("failed_runs"), Some(&JsonValue::Int(0)));
    assert_eq!(
        obj.get("sec_variant").and_then(JsonValue::as_str),
        Some("full"),
        "standalone xtask lab-run (no net-denied sandbox) must report sec_variant=full"
    );
    assert_eq!(
        obj.get("skipped").and_then(JsonValue::as_array),
        Some([].as_slice()),
        "full sec run must have an empty skipped list"
    );
    assert!(
        obj.get("batch_digest")
            .and_then(JsonValue::as_str)
            .is_some_and(is_hex64),
        "batch_digest must be a 64-char BLAKE3 hex string"
    );

    let records = obj
        .get("records")
        .and_then(JsonValue::as_array)
        .expect("records array");
    assert_eq!(records.len(), 12);
    for rec in records {
        let r = rec.as_object().expect("record object");
        assert_eq!(r.get("verdict").and_then(JsonValue::as_str), Some("pass"));
        assert_eq!(r.get("quiescent"), Some(&JsonValue::Bool(true)));
        assert_eq!(r.get("oracle_count"), Some(&JsonValue::Int(12)));
        if r.get("suite").and_then(JsonValue::as_str) == Some("sec") {
            assert_eq!(r.get("sec_variant").and_then(JsonValue::as_str), Some("full"));
            assert_eq!(r.get("skipped").and_then(JsonValue::as_array), Some([].as_slice()));
        } else {
            assert_eq!(r.get("sec_variant"), Some(&JsonValue::Null));
            assert_eq!(r.get("skipped").and_then(JsonValue::as_array), Some([].as_slice()));
        }
        assert!(
            r.get("trace_digest")
                .and_then(JsonValue::as_str)
                .is_some_and(is_hex64),
            "every seed record must carry a 64-char BLAKE3 trace_digest"
        );
        let oracles = r
            .get("oracles")
            .and_then(JsonValue::as_array)
            .expect("oracles array");
        assert_eq!(oracles.len(), FED_ORACLE_NAMES.len());
        for (o, expected_name) in oracles.iter().zip(FED_ORACLE_NAMES.iter()) {
            let oo = o.as_object().expect("oracle object");
            assert_eq!(
                oo.get("name").and_then(JsonValue::as_str),
                Some(*expected_name)
            );
            assert_eq!(oo.get("ok"), Some(&JsonValue::Bool(true)));
        }
    }
}

#[test]
fn cli_xtask_lab_run_planted_leak_exits_nonzero_with_replay_command() {
    let root = repo_root();

    let out = Command::new(xtask_bin())
        .args([
            "lab-run",
            "--suite",
            "a1",
            "--seed",
            "17",
            "--planted-leak",
            "--json",
        ])
        .current_dir(&root)
        .output()
        .expect("run planted-leak lab-run");

    assert_eq!(
        out.status.code(),
        Some(8),
        "planted-leak must exit nonzero (8): stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let parsed = parse_json(String::from_utf8_lossy(&out.stdout).trim())
        .expect("planted-leak emits valid JSON");
    let obj = parsed.as_object().expect("JSON object");
    assert_eq!(obj.get("ok"), Some(&JsonValue::Bool(false)));
    assert_eq!(obj.get("planted_leak"), Some(&JsonValue::Bool(true)));
    assert_eq!(obj.get("failed_runs"), Some(&JsonValue::Int(1)));

    let first_fail = obj
        .get("first_failure")
        .and_then(JsonValue::as_object)
        .expect("first_failure object");
    assert_eq!(first_fail.get("seed"), Some(&JsonValue::Int(17)));
    let failed_oracles: Vec<&str> = first_fail
        .get("failed_oracles")
        .and_then(JsonValue::as_array)
        .expect("failed_oracles array")
        .iter()
        .filter_map(JsonValue::as_str)
        .collect();
    assert!(
        failed_oracles.contains(&"task_leak"),
        "expected task_leak in {failed_oracles:?}"
    );
    assert!(
        failed_oracles.contains(&"quiescence"),
        "expected quiescence in {failed_oracles:?}"
    );
    let replay_cmd = first_fail
        .get("replay_cmd")
        .and_then(JsonValue::as_str)
        .expect("replay_cmd");
    assert!(
        replay_cmd.contains("xtask lab-run") && replay_cmd.contains("17"),
        "replay_cmd must name xtask lab-run and seed 17: {replay_cmd}"
    );
}

#[test]
fn cli_e2e_lab_run_writes_target_test_logs_and_replays_identically() {
    let root = repo_root();

    let out = Command::new(xtask_bin())
        .args(["e2e", "lab-run"])
        .current_dir(&root)
        .output()
        .expect("run xtask e2e lab-run");

    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let log_path = root.join("target/test-logs/lab-run.jsonl");
    assert!(
        log_path.is_file(),
        "expected lab-run log at {}",
        log_path.display()
    );
    let raw = fs::read_to_string(&log_path).expect("read target/test-logs/lab-run.jsonl");
    let (steps, summary) = parse_test_log(&raw).expect("valid v1 e2e JSONL log");
    assert_eq!(summary.test, "e2e:lab-run");
    assert_eq!(summary.steps, 12);
    assert_eq!(summary.passed, 12);
    assert_eq!(summary.failed, 0);
    for s in &steps {
        assert_eq!(s.result, StepResult::Pass, "step '{}' failed", s.step);
    }

    // Steps 0..=9 are individual per-seed records (seeds 0..=9), each asserting 12 oracle verdicts
    // and explicitly recording `sec_variant: "offline_net_denied"` + `skipped` in lab-run.jsonl.
    for (seed_idx, step) in steps.iter().enumerate().take(10) {
        assert_eq!(step.step, format!("lab-seed-{seed_idx}"));
        assert_eq!(step.exit_code, 0);
        let step_json = step.to_json_line();
        assert!(
            step_json.contains("offline_net_denied")
                && step_json.contains("sec_e_loopback_positive_control"),
            "step '{}' in lab-run.jsonl must explicitly label offline_net_denied + skipped: {step_json}",
            step.step
        );
    }

    // Step 10 is the batch 0..9 run whose full JSON payload (all 40 trace digests + 12 oracles)
    // is spilled to CAS under target/test-logs/cas/.
    assert_eq!(steps[10].step, "lab-batch-0-9");
    let cas_ref = steps[10]
        .evidence_paths
        .iter()
        .find(|p| p.starts_with("cas:blake3:"))
        .expect("batch step must spill full per-seed trace digest payload to CAS");
    let cas_bytes =
        verify_cas_object(&root.join("target/test-logs"), cas_ref).expect("verify batch CAS");
    let cas_raw = String::from_utf8(cas_bytes).expect("batch CAS payload is valid UTF-8");
    let cas_json = parse_json(cas_raw.trim()).expect("parse spilled batch JSON");
    let cas_obj = cas_json.as_object().expect("CAS batch JSON object");
    assert_eq!(
        cas_obj.get("sec_variant").and_then(JsonValue::as_str),
        Some("offline_net_denied"),
        "e2e:lab-run batch under network-denied sandbox must explicitly label sec_variant=offline_net_denied"
    );
    let expected_skipped = [JsonValue::str("sec_e_loopback_positive_control")];
    assert_eq!(
        cas_obj.get("skipped").and_then(JsonValue::as_array),
        Some(expected_skipped.as_slice()),
        "e2e:lab-run batch under network-denied sandbox must explicitly list skipped loopback control"
    );
    let cas_records = cas_obj
        .get("records")
        .and_then(JsonValue::as_array)
        .expect("records in CAS payload");
    assert_eq!(cas_records.len(), 40);
    for rec in cas_records {
        let r = rec.as_object().expect("record object");
        assert!(
            r.get("trace_digest")
                .and_then(JsonValue::as_str)
                .is_some_and(is_hex64)
        );
        assert_eq!(r.get("oracle_count"), Some(&JsonValue::Int(12)));
        if r.get("suite").and_then(JsonValue::as_str) == Some("sec") {
            assert_eq!(
                r.get("sec_variant").and_then(JsonValue::as_str),
                Some("offline_net_denied")
            );
            assert_eq!(
                r.get("skipped").and_then(JsonValue::as_array),
                Some(expected_skipped.as_slice())
            );
        }
    }

    // Step 11 is the planted-leak fixture asserting nonzero exit code 8.
    assert_eq!(steps[11].step, "lab-planted-leak");
    assert_eq!(steps[11].exit_code, 8);

    assert!(close_reason_lint("passed: target/test-logs/lab-run.jsonl").is_ok());

    // Replay into an isolated log dir and verify timing-zeroed digest parity.
    let tmp = TempDir::new("replay-lab-run");
    let first = Command::new(xtask_bin())
        .args(["e2e", "lab-run", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("initial lab-run e2e");
    assert_eq!(first.status.code(), Some(0));

    let replay = Command::new(xtask_bin())
        .args(["e2e", "--replay", "lab-run", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("replay lab-run e2e");
    assert_eq!(
        replay.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&replay.stdout),
        String::from_utf8_lossy(&replay.stderr)
    );
    assert!(
        String::from_utf8_lossy(&replay.stdout).contains("ok: replay e2e:lab-run"),
        "unexpected replay output: {}",
        String::from_utf8_lossy(&replay.stdout)
    );
}
