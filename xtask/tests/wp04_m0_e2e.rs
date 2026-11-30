//! Real-binary composed end-to-end tests for `fdc-program-upi.1.82` (`e2e:wp-04-m0`, WP-04 M0).
//!
//! Pure `std`-only test harness driving the compiled `xtask` and out-of-process never-shipped
//! `fdcare-lab` binaries (zero mocks, zero fake fixtures standing in for live results):
//! - runs `xtask e2e wp-04-m0` and verifies all 17 steps of `target/test-logs/wp-04-m0.jsonl`
//!   (BD-011 single-Cx/regions/KernelCtl -> BD-021 feature parity -> BD-023 `GATE-AS-SEC-01` ->
//!   BD-013 `fdcare-lab` 12 fed oracles -> BD-014 `a1` -> BD-015 `a2` -> BD-016 unified single-`Cx`
//!   composed flow + cross-component & per-refusal negatives `510`, `511`, `512`, `513`, `518`,
//!   `519`, `235`, `lab-run` oracle leak + hard rules `340`, `325`);
//! - runs twice and executes `xtask e2e --replay wp-04-m0`, proving byte-identical logs except
//!   timing fields and matching `summary.log_digest`;
//! - runs missing-output self-tests proving that omitting a covered bead's output fails
//!   EXACTLY that step (naming it in `summary.failed_assertions` and printing `replay_command`)
//!   and breaks real downstream handoff consumers with zero silent fallback;
//! - verifies `wp-04-m0` is registered in `xtask e2e --list` (for `xtask e2e --all`) and that
//!   `--world real-prod-001` refuses `FDCARE-REF-325` (exit `7`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::script::wp04_m0_e2e_script;
use xtask::e2e::{
    RunOptions, StepResult, parse_test_log, registered_script_names, run_script, zero_timing_fields,
};
use xtask::workspace::close_reason_lint;
use xtask::wp04::resolve_or_build_fdcare_lab_bin_for_wp04;

static WP04_TEST_SEQ: AtomicU64 = AtomicU64::new(0);
static PREBUILT_LAB_BIN: OnceLock<Option<PathBuf>> = OnceLock::new();

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repository root")
        .to_path_buf()
}

fn prebuilt_lab_bin() -> Option<&'static Path> {
    PREBUILT_LAB_BIN
        .get_or_init(|| resolve_or_build_fdcare_lab_bin_for_wp04(&repo_root()).ok())
        .as_deref()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

struct TempLogDir(PathBuf);

impl TempLogDir {
    fn new(label: &str) -> Self {
        let seq = WP04_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!(
            "fdcare_wp04_e2e_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp e2e log dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempLogDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_xtask(args: &[&str]) -> (i32, String, String) {
    let mut cmd = Command::new(xtask_bin());
    cmd.args(args).current_dir(repo_root());
    if let Some(lab_bin) = prebuilt_lab_bin() {
        cmd.env("FDCARE_LAB_BIN", lab_bin);
    }
    let out = cmd.output().expect("spawn compiled xtask binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

#[test]
fn cli_e2e_wp04_m0_passes_and_writes_complete_jsonl_log() {
    let (code, stdout, stderr) = run_xtask(&["e2e", "wp-04-m0"]);
    assert_eq!(
        code, 0,
        "xtask e2e wp-04-m0 must pass; stdout={stdout}; stderr={stderr}"
    );

    let log_path = repo_root().join("target/test-logs/wp-04-m0.jsonl");
    assert!(
        log_path.is_file(),
        "expected JSONL log at {}",
        log_path.display()
    );
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", log_path.display()));
    let (steps, summary) = parse_test_log(&log_text)
        .unwrap_or_else(|e| panic!("invalid FMT-E2E-LOG-1 at {}: {e}", log_path.display()));

    assert_eq!(summary.test, "e2e:wp-04-m0", "log={}", log_path.display());
    assert_eq!(
        summary.world_id,
        "sim-wp04-m0-001",
        "log={}",
        log_path.display()
    );
    assert_eq!(summary.seed, 4, "log={}", log_path.display());
    assert_eq!(summary.steps, 17, "log={}", log_path.display());
    assert_eq!(summary.passed, 17, "log={}", log_path.display());
    assert_eq!(summary.failed, 0, "log={}", log_path.display());
    assert!(
        summary.failed_assertions.is_empty(),
        "expected 0 failed assertions (log={})",
        log_path.display()
    );
    assert!(
        is_hex64(&summary.log_digest),
        "summary.log_digest must be 64-char BLAKE3 hex (log={})",
        log_path.display()
    );
    assert_eq!(
        summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            "wp-04-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp04-m0-001".to_owned(),
            "--seed".to_owned(),
            "4".to_owned(),
        ],
        "summary must print exact replay command (log={})",
        log_path.display()
    );

    let expected_step_names = [
        "bd011-single-cx-regions-kernelctl",
        "bd021-feature-parity",
        "bd023-sec-capabilities-macaroons-io",
        "bd013-lab-harness-oracles",
        "bd014-suite-a1-cancel-panic",
        "bd015-suite-a2-seeded-kills",
        "bd016-single-cx-composed-episode",
        "neg-cross-second-cx-runtime-510",
        "neg-bd011-stray-cx-outside-runtime-511",
        "neg-bd021-feature-parity-drift-512",
        "neg-bd011-stack-lock-drift-513",
        "neg-cross-region-outlives-episode-518",
        "neg-bd023-legacy-macaroon-caveat-519",
        "neg-bd015-prefix-corrupt-quarantine-235",
        "neg-bd013-lab-oracle-task-leak",
        "hard-rule-reserved-act-by-agent-340",
        "hard-rule-real-lane-closed-325",
    ];
    let observed_names: Vec<&str> = steps.iter().map(|s| s.step.as_str()).collect();
    assert_eq!(
        observed_names,
        expected_step_names,
        "step order/names mismatch (log={})",
        log_path.display()
    );

    for s in &steps {
        assert_eq!(
            s.result,
            StepResult::Pass,
            "step '{}' failed (log={})",
            s.step,
            log_path.display()
        );
        assert!(
            !s.command.is_empty(),
            "step '{}' missing argv (log={})",
            s.step,
            log_path.display()
        );
        assert_eq!(s.world_id, "sim-wp04-m0-001");
        assert_eq!(s.seed, 4);
        assert!(
            is_hex64(&s.envelope_digest),
            "step '{}' missing 64-char envelope_digest (log={})",
            s.step,
            log_path.display()
        );
        assert!(
            !s.assertions.is_empty(),
            "step '{}' missing expect/observed assertions (log={})",
            s.step,
            log_path.display()
        );
    }

    // Verify all seven composed handoff evidence artifacts were logged.
    let expected_artifacts = [
        "wp04/bd011-single-cx.json",
        "wp04/bd021-features.json",
        "wp04/bd023-sec.json",
        "wp04/bd013-lab.json",
        "wp04/bd014-a1.json",
        "wp04/bd015-a2.json",
        "wp04/bd016-composed.json",
    ];
    for (idx, artifact) in expected_artifacts.iter().enumerate() {
        assert!(
            steps[idx].evidence_paths.iter().any(|p| p == artifact),
            "step {} missing evidence path '{artifact}': {:?}",
            steps[idx].step,
            steps[idx].evidence_paths
        );
    }

    // Verify every covered refusal code, exit code, and fix text on negative & hard-rule steps.
    assert_eq!(steps[7].exit_code, 8);
    assert_eq!(steps[7].refusal_code.as_deref(), Some("FDCARE-REF-510"));
    assert_eq!(steps[7].refusal_fix.as_deref(), Some("drop or airlock it"));

    assert_eq!(steps[8].exit_code, 8);
    assert_eq!(steps[8].refusal_code.as_deref(), Some("FDCARE-REF-511"));
    assert_eq!(steps[8].refusal_fix.as_deref(), Some("take KernelCtl"));

    assert_eq!(steps[9].exit_code, 8);
    assert_eq!(steps[9].refusal_code.as_deref(), Some("FDCARE-REF-512"));
    assert!(
        steps[9]
            .refusal_fix
            .as_deref()
            .is_some_and(|f| f.contains("its airlock row")),
        "512 fix mismatch: {:?}",
        steps[9].refusal_fix
    );

    assert_eq!(steps[10].exit_code, 6);
    assert_eq!(steps[10].refusal_code.as_deref(), Some("FDCARE-REF-513"));
    assert_eq!(steps[10].refusal_fix.as_deref(), Some("xtask stack drift"));

    assert_eq!(steps[11].exit_code, 6);
    assert_eq!(steps[11].refusal_code.as_deref(), Some("FDCARE-REF-518"));
    assert_eq!(
        steps[11].refusal_fix.as_deref(),
        Some("retry after quiescence")
    );

    assert_eq!(steps[12].exit_code, 7);
    assert_eq!(steps[12].refusal_code.as_deref(), Some("FDCARE-REF-519"));
    assert_eq!(
        steps[12].refusal_fix.as_deref(),
        Some("protected delegation")
    );

    assert_eq!(steps[13].exit_code, 8);
    assert_eq!(steps[13].refusal_code.as_deref(), Some("FDCARE-REF-235"));
    assert_eq!(
        steps[13].refusal_fix.as_deref(),
        Some("never repaired in place; fdcare ledger verify --cell custody")
    );

    assert_eq!(steps[14].exit_code, 8);

    assert_eq!(steps[15].exit_code, 7);
    assert_eq!(steps[15].refusal_code.as_deref(), Some("FDCARE-REF-340"));
    assert_eq!(
        steps[15].refusal_fix.as_deref(),
        Some("fdcare act packet Unit DispositionReleased")
    );

    assert_eq!(steps[16].exit_code, 7);
    assert_eq!(steps[16].refusal_code.as_deref(), Some("FDCARE-REF-325"));
    assert_eq!(steps[16].refusal_fix.as_deref(), Some("fdcare world list"));

    // Close-reason lint passes when citing target/test-logs/wp-04-m0.jsonl.
    close_reason_lint("e2e:wp-04-m0 passed; log target/test-logs/wp-04-m0.jsonl")
        .expect("close reason citing target/test-logs/wp-04-m0.jsonl must pass lint");
}

#[test]
fn cli_e2e_wp04_m0_run_twice_byte_identical_except_timing_and_replay_ok() {
    let dir_a = TempLogDir::new("det-a");
    let dir_b = TempLogDir::new("det-b");

    let dir_a_str = dir_a.path().display().to_string();
    let dir_b_str = dir_b.path().display().to_string();

    let (c1, out1, err1) = run_xtask(&["e2e", "wp-04-m0", "--log-dir", &dir_a_str]);
    assert_eq!(c1, 0, "run 1 failed: stdout={out1}; stderr={err1}");

    let (c2, out2, err2) = run_xtask(&["e2e", "wp-04-m0", "--log-dir", &dir_b_str]);
    assert_eq!(c2, 0, "run 2 failed: stdout={out2}; stderr={err2}");

    let raw1 = fs::read_to_string(dir_a.path().join("wp-04-m0.jsonl")).expect("read log 1");
    let raw2 = fs::read_to_string(dir_b.path().join("wp-04-m0.jsonl")).expect("read log 2");

    let zeroed1 = zero_timing_fields(&raw1).expect("zero timing 1");
    let zeroed2 = zero_timing_fields(&raw2).expect("zero timing 2");
    assert_eq!(
        zeroed1, zeroed2,
        "two runs of e2e:wp-04-m0 must produce byte-identical logs after zeroing timing fields"
    );

    let (_, sum1) = parse_test_log(&raw1).expect("parse log 1");
    let (_, sum2) = parse_test_log(&raw2).expect("parse log 2");
    assert_eq!(sum1.log_digest, sum2.log_digest);

    // Also verify `xtask e2e --replay wp-04-m0 --log-dir <dir_a>` replays from summary.replay_command.
    let (rc, rout, rerr) = run_xtask(&["e2e", "--replay", "wp-04-m0", "--log-dir", &dir_a_str]);
    assert_eq!(
        rc, 0,
        "xtask e2e --replay wp-04-m0 must exit 0; stdout={rout}; stderr={rerr}"
    );
    assert!(
        rout.contains(&sum1.log_digest),
        "replay stdout must report matching log_digest {}: {rout}",
        sum1.log_digest
    );
}

#[test]
fn cli_e2e_wp04_m0_missing_output_selftest_names_exact_step_and_replay_command() {
    let _ = prebuilt_lab_bin();
    let root = repo_root();

    // 1. Removing the terminal composed step's output (`wp04/bd016-composed.json`) makes
    //    EXACTLY that step fail in the 7-step positive chain, names it in
    //    `summary.failed_assertions`, and prints the exact `replay_command`.
    let tmp_exact = TempLogDir::new("omit-exact");
    let mut exact_script = wp04_m0_e2e_script();
    exact_script.steps.truncate(7);
    exact_script.steps[6].argv.push("--omit-output".to_owned());

    let opts_exact = RunOptions {
        log_dir: Some(tmp_exact.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        verify_golden: false,
        ..RunOptions::default()
    };
    let outcome_exact =
        run_script(&root, &exact_script, &opts_exact).expect("run exact missing-output script");
    assert_ne!(
        outcome_exact.effective_exit_code, 0,
        "missing terminal output must fail nonzero (log={})",
        outcome_exact.log_path
    );
    assert_eq!(outcome_exact.summary.failed, 1);
    assert_eq!(outcome_exact.summary.passed, 6);
    assert_eq!(outcome_exact.steps[6].result, StepResult::Fail);
    assert!(
        outcome_exact
            .summary
            .failed_assertions
            .iter()
            .all(|fa| fa.step == "bd016-single-cx-composed-episode"),
        "only bd016-single-cx-composed-episode should fail: {:?}",
        outcome_exact.summary.failed_assertions
    );
    assert!(!outcome_exact.summary.failed_assertions.is_empty());
    assert_eq!(
        outcome_exact.summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            "wp-04-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp04-m0-001".to_owned(),
            "--seed".to_owned(),
            "4".to_owned(),
        ]
    );
    assert!(
        outcome_exact
            .failure_message
            .as_deref()
            .is_some_and(|m| m.contains("wp-04-m0.jsonl")),
        "failure diagnostic must cite log path: {:?}",
        outcome_exact.failure_message
    );

    // 2. Removing an upstream covered bead's output (`bd014-suite-a1-cancel-panic`) breaks BOTH
    //    `bd014-suite-a1-cancel-panic` AND its real downstream consumers (`bd015-suite-a2-seeded-kills`,
    //    `bd016-single-cx-composed-episode`) with exit code 3 (zero silent mock fallback!).
    let tmp_handoff = TempLogDir::new("omit-bd014-handoff");
    let mut handoff_script = wp04_m0_e2e_script();
    handoff_script.steps.truncate(7);
    handoff_script.steps[4]
        .argv
        .push("--omit-output".to_owned());
    let opts_handoff = RunOptions {
        log_dir: Some(tmp_handoff.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        verify_golden: false,
        ..RunOptions::default()
    };
    let out_handoff =
        run_script(&root, &handoff_script, &opts_handoff).expect("run upstream omit-output");
    assert_ne!(out_handoff.effective_exit_code, 0);
    assert_eq!(out_handoff.steps[3].result, StepResult::Pass);
    assert_eq!(out_handoff.steps[4].result, StepResult::Fail);
    assert_eq!(out_handoff.steps[5].result, StepResult::Fail);
    assert_eq!(out_handoff.steps[6].result, StepResult::Fail);
    assert_eq!(out_handoff.steps[5].exit_code, 3);
    assert_eq!(out_handoff.steps[6].exit_code, 3);
}

#[test]
fn cli_e2e_wp04_m0_registered_in_list_and_refuses_real_world_325() {
    let names = registered_script_names();
    assert!(
        names.iter().any(|n| n == "wp-04-m0"),
        "wp-04-m0 must be in registered_script_names() for `xtask e2e --all`: {names:?}"
    );

    let (list_code, list_out, list_err) = run_xtask(&["e2e", "--list"]);
    assert_eq!(
        list_code, 0,
        "xtask e2e --list failed: stdout={list_out}; stderr={list_err}"
    );
    assert!(
        list_out.contains("wp-04-m0"),
        "xtask e2e --list missing wp-04-m0: {list_out}"
    );

    let (real_code, _real_out, real_err) =
        run_xtask(&["e2e", "wp-04-m0", "--world", "real-prod-001"]);
    assert_eq!(
        real_code, 7,
        "Real world override must exit 7 (325): stderr={real_err}"
    );
    assert!(
        real_err.contains("FDCARE-REF-325"),
        "Real world refusal must cite FDCARE-REF-325: {real_err}"
    );
}
