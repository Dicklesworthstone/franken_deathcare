//! Real-binary integration tests for the shared e2e harness (`fdc-program-upi.1.2`).
//!
//! Spawns the compiled `xtask` binary (`CARGO_BIN_EXE_xtask`) end-to-end to verify:
//! - `xtask e2e harness-selftest` writes `target/test-logs/harness-selftest.jsonl` matching the
//!   checked-in golden with timing fields zeroed.
//! - `xtask e2e --all` runs all registered scripts and writes `INDEX.jsonl`.
//! - `xtask e2e --replay <name>` replays from `summary.replay_command` with identical digest.
//! - `xtask e2e <unknown>` refuses with `FDCARE-REF-346` listing all registered scripts.
//! - Planted negative steps attempting network access or sealed-truth reads are denied in real OS
//!   subprocesses and fail the run with `FDCARE-REF-522` / `FDCARE-REF-601`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::{
    Expect, IndexRecord, LogRecord, RunOptions, Script, Step, StepResult, parse_test_log,
    registered_script_names, run_all, run_script, zero_timing_fields,
};

static IT_SEQ: AtomicU64 = AtomicU64::new(0);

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
        let seq = IT_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fdcare_e2e_it_{label}_{}_{seq}",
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
fn cli_e2e_harness_selftest_writes_target_test_logs_and_matches_golden() {
    let root = repo_root();
    let out = Command::new(xtask_bin())
        .args(["e2e", "harness-selftest"])
        .current_dir(&root)
        .output()
        .expect("run xtask e2e harness-selftest");

    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let log_path = root.join("target/test-logs/harness-selftest.jsonl");
    assert!(
        log_path.is_file(),
        "expected selftest log at {}",
        log_path.display()
    );
    let actual =
        fs::read_to_string(&log_path).expect("read target/test-logs/harness-selftest.jsonl");
    let (steps, summary) = parse_test_log(&actual).expect("valid v1 test log");
    assert_eq!(steps.len(), 3);
    assert_eq!(summary.steps, 3);
    assert_eq!(summary.passed, 2);
    assert_eq!(summary.failed, 1);
    assert_eq!(steps[0].result, StepResult::Pass);
    assert_eq!(steps[1].result, StepResult::Fail);
    assert_eq!(steps[2].result, StepResult::Pass);
    assert_eq!(steps[2].refusal_code.as_deref(), Some("FDCARE-REF-308"));
    assert!(steps[2].refusal_fix.is_some());

    let normalized = zero_timing_fields(&actual).expect("zero timing fields");
    let golden = fs::read_to_string(root.join("xtask/tests/goldens/harness_selftest.jsonl"))
        .expect("read golden");
    assert_eq!(normalized, golden);
}

#[test]
fn cli_e2e_all_writes_index_and_passes() {
    let root = repo_root();
    let tmp = TempDir::new("all");
    let out = Command::new(xtask_bin())
        .args(["e2e", "--all", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("run xtask e2e --all");

    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let index_raw = fs::read_to_string(tmp.path().join("INDEX.jsonl")).expect("read INDEX.jsonl");
    let mut names = Vec::new();
    for line in index_raw.lines().filter(|l| !l.trim().is_empty()) {
        match LogRecord::from_json_line(line).expect("parse index line") {
            LogRecord::Index(idx) => {
                let script_log = tmp.path().join(format!("{}.jsonl", idx.name));
                let raw_log = fs::read_to_string(&script_log).expect("script log exists");
                let (_, summary) = parse_test_log(&raw_log).expect("script log valid");
                assert_eq!(summary.log_digest, idx.log_digest);
                names.push(idx.name);
            }
            other => panic!("expected Index record in INDEX.jsonl, got {other:?}"),
        }
    }
    assert_eq!(names, registered_script_names());
}

#[test]
fn all_index_lists_every_registered_script() {
    let root = repo_root();
    let tmp = TempDir::new("all-index");
    // `check-envelopes` records which xtask binary it ran, so it needs the compiled one.
    let opts = RunOptions {
        log_dir: Some(tmp.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        ..RunOptions::standard()
    };
    let all = run_all(&root, &opts).expect("run_all");
    let failed_scripts: Vec<_> = all.outcomes.iter()
        .filter(|outcome| outcome.effective_exit_code != 0)
        .map(|outcome| {
            // Keep diagnostics limited to harness metadata and bounded expected assertions.
            // Raw child stdout, stderr, and complete JSONL logs are intentionally omitted.
            let failed_steps: Vec<_> = outcome.steps.iter()
                .filter(|step| step.result == StepResult::Fail)
                .take(8)
                .map(|step| {
                    let expectations: Vec<_> = step.assertions.iter()
                        .filter(|assertion| !assertion.ok)
                        .take(4)
                        .map(|assertion| assertion.expect.to_canonical_json()
                            .chars().take(384).collect::<String>())
                        .collect();
                    format!(
                        "{}: exit={}, refusal={:?}, failed_expectations={expectations:?}",
                        step.step, step.exit_code, step.refusal_code,
                    )
                })
                .collect();
            format!(
                "{}: effective_exit={}, failed_steps={}/{}, golden_verified={}, first_failed_steps=[{}]",
                outcome.script_name, outcome.effective_exit_code,
                outcome.summary.failed, outcome.summary.steps, outcome.golden_verified,
                failed_steps.join("; "),
            )
        })
        .collect();
    assert_eq!(
        all.exit_code,
        0,
        "all registered scripts must pass; failed script diagnostics:\n{}",
        failed_scripts.join("\n"),
    );

    let expected_names = registered_script_names();
    let observed_names: Vec<String> = all.entries.iter().map(|e| e.name.clone()).collect();
    assert_eq!(observed_names, expected_names);

    let raw_idx = fs::read_to_string(&all.full_index_path).expect("read INDEX.jsonl");
    let parsed: Vec<IndexRecord> = raw_idx
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(
            |l| match LogRecord::from_json_line(l).expect("parse index line") {
                LogRecord::Index(rec) => rec,
                other => panic!("expected Index record, got {other:?}"),
            },
        )
        .collect();
    assert_eq!(parsed, all.entries);
}

#[test]
fn cli_e2e_replay_matches_original_digest() {
    let root = repo_root();
    let tmp = TempDir::new("replay");

    let first = Command::new(xtask_bin())
        .args(["e2e", "harness-selftest", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("initial selftest run");
    assert_eq!(first.status.code(), Some(0));

    let replay = Command::new(xtask_bin())
        .args(["e2e", "--replay", "harness-selftest", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("replay selftest run");
    assert_eq!(
        replay.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&replay.stdout),
        String::from_utf8_lossy(&replay.stderr)
    );
    let stdout = String::from_utf8_lossy(&replay.stdout);
    assert!(stdout.contains("ok: replay e2e:harness-selftest"));
}

#[test]
fn cli_e2e_unknown_script_refuses_with_registered_list() {
    let root = repo_root();
    let out = Command::new(xtask_bin())
        .args(["e2e", "no-such-script"])
        .current_dir(&root)
        .output()
        .expect("run unknown e2e script");

    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("FDCARE-REF-346"), "stderr={stderr}");
    for name in registered_script_names() {
        assert!(
            stderr.contains(&name),
            "unknown-script refusal must list '{name}': {stderr}"
        );
    }
}

#[test]
fn os_subprocess_denies_network_and_sealed_truth() {
    let root = repo_root();
    let tmp = TempDir::new("neg-os");
    let opts = RunOptions {
        log_dir: Some(tmp.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        verify_golden: false,
        ..RunOptions::default()
    };

    let script = Script {
        name: "os-security-negatives".to_owned(),
        description: "Planted negative OS subprocess steps for network and sealed truth".to_owned(),
        world_id: "sim-sec-001".to_owned(),
        seed: 77,
        steps: vec![
            Step::new(
                "planted-socket-open",
                vec!["xtask".into(), "e2e-probe".into(), "try-network".into()],
                Expect::ok(),
            ),
            Step::new(
                "planted-truth-read",
                vec!["xtask".into(), "e2e-probe".into(), "try-read-truth".into()],
                Expect::ok(),
            ),
            Step::new(
                "control-pass-after-negatives",
                vec!["xtask".into(), "e2e-probe".into(), "pass".into()],
                Expect::ok(),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    };

    let outcome = run_script(&root, &script, &opts).expect("run security negatives");
    assert_ne!(outcome.effective_exit_code, 0);
    assert_eq!(outcome.summary.steps, 3);
    assert_eq!(outcome.summary.passed, 1);
    assert_eq!(outcome.summary.failed, 2);

    assert_eq!(outcome.steps[0].result, StepResult::Fail);
    assert_eq!(
        outcome.steps[0].refusal_code.as_deref(),
        Some("FDCARE-REF-522")
    );
    assert_eq!(outcome.steps[1].result, StepResult::Fail);
    assert_eq!(
        outcome.steps[1].refusal_code.as_deref(),
        Some("FDCARE-REF-601")
    );
    assert_eq!(outcome.steps[2].result, StepResult::Pass);
    assert!(
        outcome
            .failure_message
            .as_deref()
            .is_some_and(|m| m.contains("os-security-negatives.jsonl"))
    );
}
