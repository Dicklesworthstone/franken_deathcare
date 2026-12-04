//! Real-binary E2E integration tests for WP-11 · M0 (`fdc-program-upi.1.89`, `e2e:wp-11-m0`).
//!
//! Verifies BD-008 -> BD-057 composition through compiled `xtask` and `fdcare`, refusal probes
//! (`340`, `332`, `317`, `118`, `345`, `308`, `329`, `524`, `325`), missing-output self-test,
//! registration in `xtask e2e --list`, Real-world `325` rejection, and byte-identical replay.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::log::{StepResult, parse_test_log, zero_timing_fields};
use xtask::e2e::run::{RunOptions, run_script};
use xtask::refusals::resolve_or_build_fdcare_bin;

const NAME: &str = "wp-11-m0";
const WORLD: &str = "sim-wp11-m0-001";

static SEQ: AtomicU64 = AtomicU64::new(0);
static PREBUILT_FDCARE_BIN: OnceLock<Option<PathBuf>> = OnceLock::new();

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
}

fn prebuilt_fdcare_bin() -> Option<&'static Path> {
    PREBUILT_FDCARE_BIN
        .get_or_init(|| resolve_or_build_fdcare_bin(&repo_root()).ok())
        .as_deref()
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fdcare_wp11_e2e_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp log dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn arg(&self) -> &str {
        self.0.to_str().expect("utf8 temp dir")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_xtask_cmd(args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd.args(args).current_dir(repo_root());
    if let Some(fdcare) = prebuilt_fdcare_bin() {
        cmd.env("FDCARE_BIN", fdcare);
    }
    cmd.output().expect("spawn compiled xtask binary")
}

#[test]
fn cli_e2e_wp11_m0_passes_replays_and_catches_missing_handoff() {
    let list = run_xtask_cmd(&["e2e", "--list"]);
    assert_eq!(list.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&list.stdout).contains("wp-11-m0 "));

    let tmp_real = TempDir::new("real");
    let real = run_xtask_cmd(&["e2e", NAME, "--world", "real-prod-001", "--log-dir", tmp_real.arg()]);
    assert_eq!(real.status.code(), Some(7));
    assert!(String::from_utf8_lossy(&real.stderr).contains("FDCARE-REF-325"));

    let d1 = TempDir::new("run1");
    let d2 = TempDir::new("run2");
    let r1 = run_xtask_cmd(&["e2e", NAME, "--log-dir", d1.arg()]);
    assert_eq!(
        r1.status.code(),
        Some(0),
        "run1 failed: stdout={} stderr={}",
        String::from_utf8_lossy(&r1.stdout),
        String::from_utf8_lossy(&r1.stderr)
    );
    let r2 = run_xtask_cmd(&["e2e", NAME, "--log-dir", d2.arg()]);
    assert_eq!(r2.status.code(), Some(0));

    let raw1 = fs::read_to_string(d1.path().join("wp-11-m0.jsonl")).expect("log1");
    let raw2 = fs::read_to_string(d2.path().join("wp-11-m0.jsonl")).expect("log2");
    let (steps, summary) = parse_test_log(&raw1).expect("parse log1");
    assert_eq!(summary.test, "e2e:wp-11-m0");
    assert_eq!(summary.world_id, WORLD);
    assert_eq!(summary.steps, 12);
    assert_eq!(summary.passed, 12);
    assert_eq!(summary.failed, 0);
    assert_eq!(
        summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            NAME.to_owned(),
            "--world".to_owned(),
            WORLD.to_owned(),
            "--seed".to_owned(),
            "11".to_owned(),
        ],
        "summary must print exact replay command for {NAME}"
    );
    assert!(steps.iter().all(|s| s.result == StepResult::Pass));
    assert_eq!(
        zero_timing_fields(&raw1).expect("z1"),
        zero_timing_fields(&raw2).expect("z2")
    );

    let rep = run_xtask_cmd(&["e2e", "--replay", NAME, "--log-dir", d1.arg()]);
    assert_eq!(rep.status.code(), Some(0));

    // Also run once into the default canonical log path `target/test-logs/wp-11-m0.jsonl`.
    let std_run = run_xtask_cmd(&["e2e", NAME]);
    assert_eq!(
        std_run.status.code(),
        Some(0),
        "canonical log run failed: {}",
        String::from_utf8_lossy(&std_run.stderr)
    );
    assert!(repo_root().join("target/test-logs/wp-11-m0.jsonl").is_file());

    // Missing-output self-test: omitting BD-008's handoff fails BD-008 + BD-057 and names them.
    let tmp_omit = TempDir::new("omit");
    let mut script = xtask::wp11::e2e_script();
    script.steps[0].argv.push("--omit-output".to_owned());
    let opts = RunOptions {
        log_dir: Some(tmp_omit.path().to_path_buf()),
        fdcare_bin: prebuilt_fdcare_bin().map(Path::to_path_buf),
        ..RunOptions::default()
    };
    let out = run_script(&repo_root(), &script, &opts).expect("omit run");
    assert_ne!(out.effective_exit_code, 0);
    assert_eq!(out.steps[0].result, StepResult::Fail);
    assert_eq!(out.steps[1].result, StepResult::Fail);
    assert_eq!(out.steps[1].exit_code, 3);
}
