//! Real-binary E2E integration tests for WP-37 · M0 (`fdc-program-upi.1.94`, `e2e:wp-37-m0`).
//!
//! 1. `e2e:wp-37-m0` runs through the compiled `xtask` and `fdcare` binaries against the pinned Sim
//!    world (`sim-wp37-m0-001`, seed `37`), writes `wp-37-m0.jsonl`, and all 14 steps pass: BD-221
//!    (`GATE-DOCSCHEMA-01`) -> BD-227 (the M0 evidence bundle rebuilt, laid out in the sandbox and
//!    verified by the `xtask` decoder) -> the compiled `fdcare verify` of that bundle, then the
//!    docschema hand-edit and source-edit negatives, the `235`/`232`/`490` bundle negatives, the
//!    restamped claim map, and the `524`/`325` probes.
//! 2. Two runs give byte-identical logs after `zero_timing_fields`, and `xtask e2e --replay`
//!    matches the log digest.
//! 3. Missing-output self-test: omitting the terminal `fdcare verify` handoff fails exactly that
//!    step; omitting BD-221's handoff fails BD-221 and its two consumers and nothing else.
//! 4. The script is listed by `xtask e2e --list`, and a Real world refuses `325` (exit `7`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::log::{StepResult, parse_test_log, zero_timing_fields};
use xtask::e2e::run::{RunOptions, run_script};
use xtask::e2e::script::wp37_m0_e2e_script;
use xtask::refusals::resolve_or_build_fdcare_bin;

const NAME: &str = "wp-37-m0";
const WORLD: &str = "sim-wp37-m0-001";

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
            "fdcare_wp37_e2e_{label}_{}_{seq}",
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

fn replay_command() -> Vec<String> {
    ["xtask", "e2e", NAME, "--world", WORLD, "--seed", "37"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

const STEPS: [&str; 14] = [
    "bd221-docschema",
    "bd227-evidence-bundle",
    "bd227-fdcare-verify",
    "neg-docschema-struct-hand-edit",
    "neg-docschema-example-hand-edit",
    "neg-docschema-table-hand-edit",
    "neg-docschema-plan-of-record-hand-edit",
    "neg-docschema-source-not-regenerated",
    "neg-235-region-source-byte",
    "neg-232-gate-record-withheld",
    "neg-490-banned-criterion-wording",
    "neg-claim-map-restamped-stale",
    "hard-rule-no-agent-reserved-act-524",
    "hard-rule-real-lane-closed-325",
];

#[test]
fn cli_e2e_wp37_m0_passes_and_writes_complete_jsonl_log() {
    let tmp = TempDir::new("pass");
    let out = run_xtask_cmd(&["e2e", NAME, "--log-dir", tmp.arg()]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "xtask e2e {NAME} failed: stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("ok: e2e:wp-37-m0"), "expected ok summary line: {stdout}");

    let raw = fs::read_to_string(tmp.path().join("wp-37-m0.jsonl")).expect("read wp-37-m0.jsonl");
    let (steps, summary) = parse_test_log(&raw).expect("parse frozen v1 JSONL log");
    assert_eq!(summary.test, "e2e:wp-37-m0");
    assert_eq!(summary.world_id, WORLD);
    assert_eq!(summary.seed, 37);
    assert_eq!(summary.steps, 14);
    assert_eq!(summary.passed, 14);
    assert_eq!(summary.failed, 0);
    assert!(summary.failed_assertions.is_empty());
    assert_eq!(summary.replay_command, replay_command());

    let names: Vec<&str> = steps.iter().map(|s| s.step.as_str()).collect();
    assert_eq!(names, STEPS);
    for rec in &steps {
        assert_eq!(rec.result, StepResult::Pass, "step {} failed", rec.step);
        assert_eq!(rec.world_id, WORLD);
        assert_eq!(rec.envelope_digest.len(), 64);
    }
    for (idx, handoff) in [
        (0, "wp37/bd221-docschema.json"),
        (1, "wp37/bd227-evidence-bundle.json"),
        (2, "wp37/bd227-fdcare-verify.json"),
    ] {
        assert!(
            steps[idx].evidence_paths.iter().any(|p| p == handoff),
            "step {} lacks evidence {handoff}: {:?}",
            steps[idx].step,
            steps[idx].evidence_paths
        );
    }
    // docschema findings carry no refusal code: exit 1, nothing to extract.
    for rec in &steps[3..8] {
        assert_eq!(rec.exit_code, 1, "step {} wrong exit", rec.step);
        assert_eq!(rec.refusal_code, None, "step {} has no refusal row", rec.step);
    }
    assert_eq!(steps[11].exit_code, 1);
    assert_eq!(steps[11].refusal_code, None);
    let refusals: &[(usize, &str)] = &[
        (8, "FDCARE-REF-235"),
        (9, "FDCARE-REF-232"),
        (10, "FDCARE-REF-490"),
        (12, "FDCARE-REF-524"),
        (13, "FDCARE-REF-325"),
    ];
    for &(idx, code) in refusals {
        let rec = &steps[idx];
        assert_ne!(rec.exit_code, 0, "step {} must refuse", rec.step);
        assert_eq!(rec.refusal_code.as_deref(), Some(code), "step {} wrong refusal", rec.step);
        assert!(
            rec.refusal_fix.as_deref().is_some_and(|f| !f.trim().is_empty()),
            "step {} has no fix",
            rec.step
        );
    }
}

#[test]
fn cli_e2e_wp37_m0_run_twice_byte_identical_except_timing_and_replay_ok() {
    let d1 = TempDir::new("det1");
    let d2 = TempDir::new("det2");
    let r1 = run_xtask_cmd(&["e2e", NAME, "--log-dir", d1.arg()]);
    assert_eq!(r1.status.code(), Some(0), "run 1: {}", String::from_utf8_lossy(&r1.stderr));
    let r2 = run_xtask_cmd(&["e2e", NAME, "--log-dir", d2.arg()]);
    assert_eq!(r2.status.code(), Some(0), "run 2: {}", String::from_utf8_lossy(&r2.stderr));

    let raw1 = fs::read_to_string(d1.path().join("wp-37-m0.jsonl")).expect("log 1");
    let raw2 = fs::read_to_string(d2.path().join("wp-37-m0.jsonl")).expect("log 2");
    assert_eq!(
        zero_timing_fields(&raw1).expect("zero 1"),
        zero_timing_fields(&raw2).expect("zero 2"),
        "two runs of e2e:wp-37-m0 must be byte-identical except timing fields"
    );
    let (_, s1) = parse_test_log(&raw1).expect("parse 1");
    let (_, s2) = parse_test_log(&raw2).expect("parse 2");
    assert_eq!(s1.log_digest, s2.log_digest);

    let rep = run_xtask_cmd(&["e2e", "--replay", NAME, "--log-dir", d1.arg()]);
    let rep_out = String::from_utf8_lossy(&rep.stdout);
    assert_eq!(rep.status.code(), Some(0), "replay: {rep_out} {}", String::from_utf8_lossy(&rep.stderr));
    assert!(
        rep_out.contains("ok: replay e2e:wp-37-m0") && rep_out.contains(&s1.log_digest),
        "replay stdout lacks ok/digest: {rep_out}"
    );
}

#[test]
fn cli_e2e_wp37_m0_missing_output_selftest_names_exact_step() {
    let root = repo_root();
    let fdcare = prebuilt_fdcare_bin().map(Path::to_path_buf);

    // Terminal: the fdcare verify handoff is consumed by nobody, so exactly its step fails.
    let tmp = TempDir::new("omit-verify");
    let mut script = wp37_m0_e2e_script();
    script.steps[2].argv.push("--omit-output".to_owned());
    let opts = RunOptions {
        log_dir: Some(tmp.path().to_path_buf()),
        fdcare_bin: fdcare.clone(),
        ..RunOptions::default()
    };
    let out = run_script(&root, &script, &opts).expect("run terminal");
    assert_ne!(out.effective_exit_code, 0);
    assert_eq!(out.summary.steps, 14);
    assert_eq!(out.summary.failed, 1);
    assert_eq!(out.steps[2].result, StepResult::Fail);
    assert!(
        out.summary.failed_assertions.iter().all(|fa| fa.step == "bd227-fdcare-verify")
            && !out.summary.failed_assertions.is_empty(),
        "summary must name only bd227-fdcare-verify: {:?}",
        out.summary.failed_assertions
    );

    // Upstream: BD-221's handoff feeds BD-227, whose handoff feeds fdcare verify.
    let tmp = TempDir::new("omit-bd221");
    let mut script = wp37_m0_e2e_script();
    script.steps[0].argv.push("--omit-output".to_owned());
    let opts = RunOptions {
        log_dir: Some(tmp.path().to_path_buf()),
        fdcare_bin: fdcare,
        ..RunOptions::default()
    };
    let out = run_script(&root, &script, &opts).expect("run upstream");
    assert_ne!(out.effective_exit_code, 0);
    assert_eq!(out.summary.failed, 3);
    let failed: Vec<&str> = out
        .steps
        .iter()
        .filter(|s| s.result == StepResult::Fail)
        .map(|s| s.step.as_str())
        .collect();
    assert_eq!(failed, ["bd221-docschema", "bd227-evidence-bundle", "bd227-fdcare-verify"]);
    assert_eq!(out.steps[1].exit_code, 3, "BD-227 reports the missing BD-221 handoff");
    assert_eq!(out.steps[2].exit_code, 3, "fdcare verify reports the missing BD-227 handoff");
}

#[test]
fn cli_e2e_wp37_m0_registered_in_list_and_refuses_real_world_325() {
    let list = run_xtask_cmd(&["e2e", "--list"]);
    let list_out = String::from_utf8_lossy(&list.stdout);
    assert_eq!(list.status.code(), Some(0));
    assert!(list_out.contains("wp-37-m0 "), "xtask e2e --list must register wp-37-m0: {list_out}");

    let tmp = TempDir::new("real-325");
    let real = run_xtask_cmd(&["e2e", NAME, "--world", "real-prod-001", "--log-dir", tmp.arg()]);
    let real_err = String::from_utf8_lossy(&real.stderr);
    assert_eq!(real.status.code(), Some(7), "Real world must refuse exit 7: {real_err}");
    assert!(real_err.contains("FDCARE-REF-325"), "Real refusal must cite 325: {real_err}");
}
