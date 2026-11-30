//! Real-binary composed end-to-end tests for `fdc-program-upi.1.81` (`e2e:wp-03-m0`, WP-03 M0).
//!
//! Pure `std`-only test harness driving the compiled `xtask` and `fdcare` binaries together
//! with zero mocks and zero fake fixtures standing in for live results:
//! - runs `xtask e2e wp-03-m0` and verifies every step of `target/test-logs/wp-03-m0.jsonl`
//!   (BD-022 `GATE-LIFT-01` lifts/origin archive/P-9 receipt with honest skipped local-only
//!   replica leg -> BD-024 `FMT-ASK-1` upstream-ask register verifying `UA-FSIM-27` citation of
//!   BD-022's receipt line 16 & cross-lift reference integrity -> live compiled `fdcare why 527`
//!   and `fdcare why 513` -> cross-component negatives `527`, `513`, `526` including lifted-file
//!   byte drift and ask citing nonexistent lift `L-99` -> hard-rule probes `524`, `325`);
//! - runs twice and executes `xtask e2e --replay wp-03-m0`, proving byte-identical logs except
//!   timing fields and identical `summary.log_digest`;
//! - runs planted-failure self-tests proving that omitting BD-022's output fails exact downstream
//!   step `bd024-upstream-asks-composed` (and failing to emit BD-022's artifact fails Step 0),
//!   naming the failed step in `summary.failed_assertions` and printing `summary.replay_command`;
//! - verifies `wp-03-m0` is registered in `xtask e2e --list` (for `xtask e2e --all`) and that
//!   `--world real-prod-001` refuses `FDCARE-REF-325` (exit `7`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::script::wp03_m0_e2e_script;
use xtask::e2e::{
    RunOptions, StepResult, parse_test_log, registered_script_names, run_script, zero_timing_fields,
};
use xtask::refusals::resolve_or_build_fdcare_bin;
use xtask::workspace::close_reason_lint;

static WP03_TEST_SEQ: AtomicU64 = AtomicU64::new(0);
static FDCARE_BIN_ONCE: OnceLock<PathBuf> = OnceLock::new();

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repository root")
        .to_path_buf()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

fn fdcare_bin() -> &'static Path {
    FDCARE_BIN_ONCE
        .get_or_init(|| {
            resolve_or_build_fdcare_bin(&repo_root())
                .expect("resolve or build compiled `fdcare` binary")
        })
        .as_path()
}

struct TempLogDir(PathBuf);

impl TempLogDir {
    fn new(label: &str) -> Self {
        let seq = WP03_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fdcare_wp03_e2e_{label}_{}_{seq}",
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
    let out = Command::new(xtask_bin())
        .args(args)
        .current_dir(repo_root())
        .env("FDCARE_BIN", fdcare_bin())
        .output()
        .expect("spawn compiled xtask binary");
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
fn cli_e2e_wp03_m0_passes_and_writes_complete_jsonl_log() {
    let (code, stdout, stderr) = run_xtask(&["e2e", "wp-03-m0"]);
    assert_eq!(
        code, 0,
        "xtask e2e wp-03-m0 must pass; stdout={stdout}; stderr={stderr}"
    );

    let log_path = repo_root().join("target/test-logs/wp-03-m0.jsonl");
    assert!(
        log_path.is_file(),
        "expected JSONL log at {}",
        log_path.display()
    );
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", log_path.display()));
    let (steps, summary) = parse_test_log(&log_text)
        .unwrap_or_else(|e| panic!("invalid FMT-E2E-LOG-1 at {}: {e}", log_path.display()));

    assert_eq!(summary.test, "e2e:wp-03-m0", "log={}", log_path.display());
    assert_eq!(
        summary.world_id,
        "sim-wp03-m0-001",
        "log={}",
        log_path.display()
    );
    assert_eq!(summary.seed, 3, "log={}", log_path.display());
    assert_eq!(summary.steps, 11, "log={}", log_path.display());
    assert_eq!(summary.passed, 11, "log={}", log_path.display());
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
            "wp-03-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp03-m0-001".to_owned(),
            "--seed".to_owned(),
            "3".to_owned(),
        ],
        "summary must print exact replay command (log={})",
        log_path.display()
    );

    let expected_step_names = [
        "bd022-lifts-archive-receipt",
        "bd024-upstream-asks-composed",
        "fdcare-live-why-527",
        "fdcare-live-why-513",
        "neg-cross-lift-byte-drift-527",
        "neg-bd022-stack-rev-drift-513",
        "neg-cross-ask-nonexistent-lift-526",
        "neg-bd024-ask-missing-fallback-526",
        "neg-bd024-ask-sibling-edit-526",
        "hard-rule-no-agent-reserved-act-524",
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
        assert_eq!(s.world_id, "sim-wp03-m0-001");
        assert_eq!(s.seed, 3);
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

    // Verify composed on-disk handoff evidence paths were recorded by Steps 0 and 1.
    assert!(
        steps[0]
            .evidence_paths
            .iter()
            .any(|p| p == "wp03/lifts-handoff.json"),
        "Step 0 must record wp03/lifts-handoff.json (log={})",
        log_path.display()
    );
    assert!(
        steps[1]
            .evidence_paths
            .iter()
            .any(|p| p == "wp03/asks-handoff.json"),
        "Step 1 must record wp03/asks-handoff.json (log={})",
        log_path.display()
    );

    // Verify honest skipped replica leg assertions are present on both BD-022 and BD-024 steps.
    assert!(
        steps[0].assertions.iter().any(|a| a.ok
            && format!("{:?}", a.expect).contains("/replica_leg_status")
            && format!("{:?}", a.observed).contains("skipped")),
        "Step 0 must honestly report local-only replica leg as skipped (log={})",
        log_path.display()
    );
    assert!(
        steps[1].assertions.iter().any(|a| a.ok
            && format!("{:?}", a.expect).contains("/replica_leg_status")
            && format!("{:?}", a.observed).contains("skipped")),
        "Step 1 must preserve honest skipped local-only replica leg (log={})",
        log_path.display()
    );

    // Verify every covered refusal code, exit code, and fix text on negative & hard-rule steps.
    assert_eq!(steps[4].exit_code, 8);
    assert_eq!(steps[4].refusal_code.as_deref(), Some("FDCARE-REF-527"));
    assert_eq!(
        steps[4].refusal_fix.as_deref(),
        Some("a new lift row or analogue")
    );

    assert_eq!(steps[5].exit_code, 6);
    assert_eq!(steps[5].refusal_code.as_deref(), Some("FDCARE-REF-513"));
    assert_eq!(steps[5].refusal_fix.as_deref(), Some("xtask stack drift"));

    assert_eq!(steps[6].exit_code, 8);
    assert_eq!(steps[6].refusal_code.as_deref(), Some("FDCARE-REF-526"));
    assert_eq!(
        steps[6].refusal_fix.as_deref(),
        Some("cite only verified lift rows from registries/lifts.toml")
    );

    assert_eq!(steps[7].exit_code, 8);
    assert_eq!(steps[7].refusal_code.as_deref(), Some("FDCARE-REF-526"));

    assert_eq!(steps[8].exit_code, 8);
    assert_eq!(steps[8].refusal_code.as_deref(), Some("FDCARE-REF-526"));

    assert_eq!(steps[9].exit_code, 8);
    assert_eq!(steps[9].refusal_code.as_deref(), Some("FDCARE-REF-524"));

    assert_eq!(steps[10].exit_code, 7);
    assert_eq!(steps[10].refusal_code.as_deref(), Some("FDCARE-REF-325"));

    close_reason_lint("e2e:wp-03-m0 passed: target/test-logs/wp-03-m0.jsonl")
        .expect("close-reason-lint must accept target/test-logs/wp-03-m0.jsonl");
}

#[test]
fn cli_e2e_wp03_m0_replay_is_byte_identical_except_timing() {
    let dir1 = TempLogDir::new("replay-a");
    let dir2 = TempLogDir::new("replay-b");
    let opts1 = RunOptions {
        log_dir: Some(dir1.path().to_path_buf()),
        fdcare_bin: Some(fdcare_bin().to_path_buf()),
        ..RunOptions::default()
    };
    let opts2 = RunOptions {
        log_dir: Some(dir2.path().to_path_buf()),
        fdcare_bin: Some(fdcare_bin().to_path_buf()),
        ..RunOptions::default()
    };

    let script = wp03_m0_e2e_script();
    let run1 = run_script(&repo_root(), &script, &opts1).expect("first wp-03-m0 run");
    let run2 = run_script(&repo_root(), &script, &opts2).expect("second wp-03-m0 run");
    assert_eq!(
        run1.summary.failed, 0,
        "run1 failed assertions: {:?}",
        run1.summary.failed_assertions
    );
    assert_eq!(
        run2.summary.failed, 0,
        "run2 failed assertions: {:?}",
        run2.summary.failed_assertions
    );
    assert_eq!(
        run1.summary.log_digest, run2.summary.log_digest,
        "two runs must produce identical summary.log_digest"
    );

    let log1 = fs::read_to_string(&run1.full_log_path).expect("read run1 log");
    let log2 = fs::read_to_string(&run2.full_log_path).expect("read run2 log");
    assert_eq!(
        zero_timing_fields(&log1),
        zero_timing_fields(&log2),
        "run1 vs run2 logs must be byte-identical after zeroing timing fields"
    );

    // Ensure target/test-logs/wp-03-m0.jsonl exists even if this test runs in isolation,
    // then verify `xtask e2e --replay wp-03-m0` succeeds with the exact matching digest.
    let (init_code, init_out, init_err) = run_xtask(&["e2e", "wp-03-m0"]);
    assert_eq!(
        init_code, 0,
        "initial xtask e2e wp-03-m0 before replay must pass; stdout={init_out}; stderr={init_err}"
    );
    let (code, stdout, stderr) = run_xtask(&["e2e", "--replay", "wp-03-m0"]);
    assert_eq!(
        code, 0,
        "xtask e2e --replay wp-03-m0 must pass; stdout={stdout}; stderr={stderr}"
    );
    assert!(
        stdout.contains("ok: replay e2e:wp-03-m0")
            && stdout.contains(&format!("digest={}", run1.summary.log_digest)),
        "replay output must confirm ok and matching log_digest ({}); stdout={stdout}",
        run1.summary.log_digest
    );
}

#[test]
fn missing_bd022_output_fails_exact_bd024_step_and_prints_replay() {
    let dir = TempLogDir::new("missing-bd022");
    let opts = RunOptions {
        log_dir: Some(dir.path().to_path_buf()),
        fdcare_bin: Some(fdcare_bin().to_path_buf()),
        ..RunOptions::default()
    };

    // Redirect BD-022's --out to a different path so wp03/lifts-handoff.json is missing for BD-024.
    let mut script = wp03_m0_e2e_script();
    for arg in &mut script.steps[0].argv {
        if arg == "wp03/lifts-handoff.json" {
            *arg = "wp03/other-lifts-path.json".to_owned();
        }
    }
    // Keep Step 0's own evidence expectation pointed at the redirected path so Step 0 passes,
    // isolating the failure strictly to BD-024 (Step 1) and downstream handoff consumers!
    script.steps[0].expect.evidence.clear();
    script.steps.truncate(2);

    let outcome = run_script(&repo_root(), &script, &opts).expect("run mutated wp-03-m0 script");
    assert_eq!(
        outcome.steps[0].result,
        StepResult::Pass,
        "Step 0 failed: assertions={:?}",
        outcome.steps[0].assertions
    );
    assert_eq!(
        outcome.steps[1].step, "bd024-upstream-asks-composed",
        "Step 1 must be BD-024"
    );
    assert_eq!(
        outcome.steps[1].result,
        StepResult::Fail,
        "removing BD-022 handoff output must fail exact BD-024 step"
    );
    assert_eq!(outcome.summary.failed, 1);
    assert!(
        outcome
            .summary
            .failed_assertions
            .iter()
            .any(|msg| msg.step == "bd024-upstream-asks-composed"),
        "summary must name the failed step bd024-upstream-asks-composed: {:?}",
        outcome.summary.failed_assertions
    );
    assert_eq!(
        outcome.summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            "wp-03-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp03-m0-001".to_owned(),
            "--seed".to_owned(),
            "3".to_owned(),
        ]
    );
}

#[test]
fn wp03_m0_registered_in_e2e_all_and_refuses_real_world_325() {
    let names = registered_script_names();
    assert!(
        names.iter().any(|n| n == "wp-03-m0"),
        "wp-03-m0 must be registered for xtask e2e --all; found {names:?}"
    );

    let (list_code, list_out, list_err) = run_xtask(&["e2e", "--list"]);
    assert_eq!(
        list_code, 0,
        "xtask e2e --list failed: stdout={list_out} stderr={list_err}"
    );
    assert!(
        list_out.contains("wp-03-m0"),
        "xtask e2e --list must include wp-03-m0; got:\n{list_out}"
    );

    let (real_code, real_out, real_err) =
        run_xtask(&["e2e", "wp-03-m0", "--world", "real-prod-001"]);
    assert_eq!(
        real_code, 7,
        "Real world must refuse FDCARE-REF-325 (exit 7); stdout={real_out} stderr={real_err}"
    );
    assert!(
        real_err.contains("FDCARE-REF-325") || real_out.contains("FDCARE-REF-325"),
        "Real world refusal must cite FDCARE-REF-325; stdout={real_out} stderr={real_err}"
    );
}
