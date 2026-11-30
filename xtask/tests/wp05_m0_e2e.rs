//! Real-binary composed end-to-end tests for `fdc-program-upi.1.83` (`e2e:wp-05-m0`, WP-05 M0).
//!
//! Pure `std`-only test harness driving the compiled `xtask` and `fdcare` binaries together
//! with zero mocks and zero fake fixtures standing in for live results:
//! - runs `xtask e2e wp-05-m0` and verifies every step of `target/test-logs/wp-05-m0.jsonl`
//!   (BD-007 registries check/owners/digests/compile -> BD-028 `GATE-REG-01` & compiled `fdcare`
//!   `why`/`robot-docs` reading BD-007's staged registries -> BD-029 `NoClaimLexicon` &
//!   `golden:flags-false` + `G-ENV-1` flag verification over BD-028's live `fdcare` envelope +
//!   cross-component negatives `526`, `212`, `346`, `490`, `237` + hard-rule probes `524`, `325`);
//! - runs twice and executes `xtask e2e --replay wp-05-m0`, proving byte-identical logs except
//!   timing fields and identical `summary.log_digest`;
//! - runs planted-failure self-tests proving that removing a covered bead's output fails
//!   exactly that step (naming it in `summary.failed_assertions` and printing `replay_command`)
//!   and breaks real downstream handoff consumers with zero silent mock fallback;
//! - verifies `wp-05-m0` is registered in `xtask e2e --list` (for `xtask e2e --all`) and that
//!   `--world real-prod-001` refuses `FDCARE-REF-325` (exit `7`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::script::wp05_m0_e2e_script;
use xtask::e2e::{
    RunOptions, StepResult, parse_test_log, registered_script_names, run_script, zero_timing_fields,
};
use xtask::refusals::resolve_or_build_fdcare_bin;
use xtask::workspace::close_reason_lint;

static WP05_TEST_SEQ: AtomicU64 = AtomicU64::new(0);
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
        let seq = WP05_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!(
            "fdcare_wp05_e2e_{label}_{}_{seq}",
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
fn cli_e2e_wp05_m0_passes_and_writes_complete_jsonl_log() {
    let (code, stdout, stderr) = run_xtask(&["e2e", "wp-05-m0"]);
    assert_eq!(
        code, 0,
        "xtask e2e wp-05-m0 must pass; stdout={stdout}; stderr={stderr}"
    );

    let log_path = repo_root().join("target/test-logs/wp-05-m0.jsonl");
    assert!(
        log_path.is_file(),
        "expected JSONL log at {}",
        log_path.display()
    );
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", log_path.display()));
    let (steps, summary) = parse_test_log(&log_text)
        .unwrap_or_else(|e| panic!("invalid FMT-E2E-LOG-1 at {}: {e}", log_path.display()));

    assert_eq!(summary.test, "e2e:wp-05-m0", "log={}", log_path.display());
    assert_eq!(
        summary.world_id,
        "sim-wp05-m0-001",
        "log={}",
        log_path.display()
    );
    assert_eq!(summary.seed, 5, "log={}", log_path.display());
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
            "wp-05-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp05-m0-001".to_owned(),
            "--seed".to_owned(),
            "5".to_owned(),
        ],
        "summary must print exact replay command (log={})",
        log_path.display()
    );

    let expected_step_names = [
        "bd007-registries-handoff",
        "bd028-refusals-and-fdcare-why-handoff",
        "bd029-lexicon-and-flags-false-handoff",
        "fdcare-live-why-490",
        "neg-cross-registry-missing-refusal-526",
        "neg-bd007-pii-in-registry-212",
        "neg-bd028-fdcare-unknown-code-346",
        "neg-bd029-noclaim-consumer-bytes-490",
        "neg-bd029-tampered-envelope-flag-237",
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
        assert_eq!(s.world_id, "sim-wp05-m0-001");
        assert_eq!(s.seed, 5);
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

    // Verify all four composed on-disk handoff evidence artifacts were logged.
    assert!(
        steps[0]
            .evidence_paths
            .iter()
            .any(|p| p == "wp05/registries-bundle.json")
    );
    assert!(
        steps[1]
            .evidence_paths
            .iter()
            .any(|p| p == "wp05/refusals-handoff.json")
    );
    assert!(
        steps[1]
            .evidence_paths
            .iter()
            .any(|p| p == "wp05/live-fdcare-envelope.json")
    );
    assert!(
        steps[2]
            .evidence_paths
            .iter()
            .any(|p| p == "wp05/noclaim-handoff.json")
    );

    // Verify every covered refusal code, exit code, and fix text on negative & hard-rule steps.
    assert_eq!(steps[4].exit_code, 8);
    assert_eq!(steps[4].refusal_code.as_deref(), Some("FDCARE-REF-526"));
    assert_eq!(
        steps[4].refusal_fix.as_deref(),
        Some("reference only active refusal codes defined in registries/refusals.toml")
    );

    assert_eq!(steps[5].exit_code, 7);
    assert_eq!(steps[5].refusal_code.as_deref(), Some("FDCARE-REF-212"));
    assert_eq!(
        steps[5].refusal_fix.as_deref(),
        Some("remove personal data; use synthetic opaque ids only (INV-P10)")
    );

    assert_eq!(steps[6].exit_code, 2);
    assert_eq!(steps[6].refusal_code.as_deref(), Some("FDCARE-REF-346"));
    assert!(
        steps[6]
            .refusal_fix
            .as_deref()
            .is_some_and(|f| !f.trim().is_empty()),
        "step 6 (FDCARE-REF-346) must record non-empty refusal_fix"
    );

    assert_eq!(steps[7].exit_code, 7);
    assert_eq!(steps[7].refusal_code.as_deref(), Some("FDCARE-REF-490"));
    assert!(
        steps[7]
            .refusal_fix
            .as_deref()
            .is_some_and(|f| f.contains("fdcare robot-docs lexicon")),
        "step 7 (FDCARE-REF-490) refusal_fix must cite `fdcare robot-docs lexicon`: {:?}",
        steps[7].refusal_fix
    );

    assert_eq!(steps[8].exit_code, 8);
    assert_eq!(steps[8].refusal_code.as_deref(), Some("FDCARE-REF-237"));
    assert_eq!(
        steps[8].refusal_fix.as_deref(),
        Some("output quarantined (G-ENV-1)")
    );

    assert_eq!(steps[9].exit_code, 8);
    assert_eq!(steps[9].refusal_code.as_deref(), Some("FDCARE-REF-524"));
    assert!(
        steps[9]
            .refusal_fix
            .as_deref()
            .is_some_and(|f| f.contains("wait, or draft an amendment")),
        "step 9 (FDCARE-REF-524) refusal_fix mismatch: {:?}",
        steps[9].refusal_fix
    );

    assert_eq!(steps[10].exit_code, 7);
    assert_eq!(steps[10].refusal_code.as_deref(), Some("FDCARE-REF-325"));
    assert!(
        steps[10]
            .refusal_fix
            .as_deref()
            .is_some_and(|f| f.contains("fdcare world list")),
        "step 10 (FDCARE-REF-325) refusal_fix mismatch: {:?}",
        steps[10].refusal_fix
    );

    // Close-reason lint passes when citing target/test-logs/wp-05-m0.jsonl.
    close_reason_lint("e2e:wp-05-m0 passed; log target/test-logs/wp-05-m0.jsonl")
        .expect("close reason citing target/test-logs/wp-05-m0.jsonl must pass lint");
}

#[test]
fn cli_e2e_wp05_m0_run_twice_byte_identical_except_timing_and_replay_ok() {
    let dir_a = TempLogDir::new("det-a");
    let dir_b = TempLogDir::new("det-b");

    let dir_a_str = dir_a.path().display().to_string();
    let dir_b_str = dir_b.path().display().to_string();

    let (c1, out1, err1) = run_xtask(&["e2e", "wp-05-m0", "--log-dir", &dir_a_str]);
    assert_eq!(c1, 0, "run 1 failed: stdout={out1}; stderr={err1}");

    let (c2, out2, err2) = run_xtask(&["e2e", "wp-05-m0", "--log-dir", &dir_b_str]);
    assert_eq!(c2, 0, "run 2 failed: stdout={out2}; stderr={err2}");

    let raw1 = fs::read_to_string(dir_a.path().join("wp-05-m0.jsonl")).expect("read log 1");
    let raw2 = fs::read_to_string(dir_b.path().join("wp-05-m0.jsonl")).expect("read log 2");

    let zeroed1 = zero_timing_fields(&raw1).expect("zero timing 1");
    let zeroed2 = zero_timing_fields(&raw2).expect("zero timing 2");
    assert_eq!(
        zeroed1, zeroed2,
        "two runs of e2e:wp-05-m0 must produce byte-identical logs after zeroing timing fields"
    );

    let (_, sum1) = parse_test_log(&raw1).expect("parse log 1");
    let (_, sum2) = parse_test_log(&raw2).expect("parse log 2");
    assert_eq!(sum1.log_digest, sum2.log_digest);

    // Verify `xtask e2e --replay wp-05-m0 --log-dir <dir_a>` replays from summary.replay_command.
    let (rc, rout, rerr) = run_xtask(&["e2e", "--replay", "wp-05-m0", "--log-dir", &dir_a_str]);
    assert_eq!(
        rc, 0,
        "xtask e2e --replay wp-05-m0 must exit 0; stdout={rout}; stderr={rerr}"
    );
    assert!(
        rout.contains(&sum1.log_digest),
        "replay stdout must report matching log_digest {}: {rout}",
        sum1.log_digest
    );
}

#[test]
fn cli_e2e_wp05_m0_planted_failure_names_exact_step_and_breaks_real_handoff() {
    let root = repo_root();

    // 1. Removing the terminal composed step's output (`wp05/noclaim-handoff.json`) fails
    //    EXACTLY `bd029-lexicon-and-flags-false-handoff`, names it in summary.failed_assertions,
    //    and preserves the exact replay command and log-path diagnostic.
    let tmp_exact = TempLogDir::new("planted-exact");
    let mut exact_script = wp05_m0_e2e_script();
    exact_script.steps[2].argv.push("--omit-output".to_owned());

    let opts_exact = RunOptions {
        log_dir: Some(tmp_exact.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        fdcare_bin: Some(fdcare_bin().to_path_buf()),
        verify_golden: false,
        ..RunOptions::default()
    };
    let outcome_exact = run_script(&root, &exact_script, &opts_exact).expect("run planted script");
    assert_ne!(
        outcome_exact.effective_exit_code, 0,
        "planted missing output must fail nonzero (log={})",
        outcome_exact.log_path
    );
    assert_eq!(outcome_exact.summary.failed, 1);
    assert_eq!(outcome_exact.summary.passed, 10);
    assert_eq!(outcome_exact.steps[2].result, StepResult::Fail);
    assert!(
        outcome_exact
            .summary
            .failed_assertions
            .iter()
            .all(|fa| fa.step == "bd029-lexicon-and-flags-false-handoff"),
        "only bd029-lexicon-and-flags-false-handoff should fail: {:?}",
        outcome_exact.summary.failed_assertions
    );
    assert!(!outcome_exact.summary.failed_assertions.is_empty());
    assert_eq!(
        outcome_exact.summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            "wp-05-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp05-m0-001".to_owned(),
            "--seed".to_owned(),
            "5".to_owned(),
        ]
    );
    assert!(
        outcome_exact
            .failure_message
            .as_deref()
            .is_some_and(|m| m.contains("wp-05-m0.jsonl")),
        "failure diagnostic must cite log path: {:?}",
        outcome_exact.failure_message
    );

    // 2. Removing BD-028's handoff outputs (`wp05/refusals-handoff.json` & live envelope):
    //    (a) over BD-007 + BD-028 alone fails EXACTLY `bd028-refusals-and-fdcare-why-handoff`;
    //    (b) over the full 11-step script breaks BD-028 AND its real downstream consumers
    //        (`bd029-lexicon-and-flags-false-handoff` and `neg-bd029-tampered-envelope-flag-237`),
    //        proving genuine on-disk composition with zero silent mock fallback!
    let tmp_bd028_only = TempLogDir::new("planted-bd028-only");
    let mut bd028_only = wp05_m0_e2e_script();
    bd028_only.steps.truncate(2);
    bd028_only.steps[1].argv.push("--omit-output".to_owned());
    let opts_bd028_only = RunOptions {
        log_dir: Some(tmp_bd028_only.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        fdcare_bin: Some(fdcare_bin().to_path_buf()),
        verify_golden: false,
        ..RunOptions::default()
    };
    let out_bd028_only =
        run_script(&root, &bd028_only, &opts_bd028_only).expect("run bd028-only planted");
    assert_ne!(out_bd028_only.effective_exit_code, 0);
    assert_eq!(out_bd028_only.summary.passed, 1);
    assert_eq!(out_bd028_only.summary.failed, 1);
    assert_eq!(out_bd028_only.steps[0].result, StepResult::Pass);
    assert_eq!(out_bd028_only.steps[1].result, StepResult::Fail);
    assert!(
        out_bd028_only
            .summary
            .failed_assertions
            .iter()
            .any(|fa| fa.step == "bd028-refusals-and-fdcare-why-handoff")
    );
    assert!(!out_bd028_only.summary.replay_command.is_empty());

    let tmp_bd028_handoff = TempLogDir::new("planted-bd028-handoff");
    let mut bd028_handoff = wp05_m0_e2e_script();
    bd028_handoff.steps[1].argv.push("--omit-output".to_owned());
    let opts_bd028_handoff = RunOptions {
        log_dir: Some(tmp_bd028_handoff.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        fdcare_bin: Some(fdcare_bin().to_path_buf()),
        verify_golden: false,
        ..RunOptions::default()
    };
    let out_bd028_handoff =
        run_script(&root, &bd028_handoff, &opts_bd028_handoff).expect("run bd028 handoff planted");
    assert_ne!(out_bd028_handoff.effective_exit_code, 0);
    assert_eq!(out_bd028_handoff.steps[0].result, StepResult::Pass);
    assert_eq!(out_bd028_handoff.steps[1].result, StepResult::Fail);
    assert_eq!(out_bd028_handoff.steps[2].result, StepResult::Fail);
    assert_eq!(out_bd028_handoff.steps[2].exit_code, 3);
    assert_eq!(out_bd028_handoff.steps[8].result, StepResult::Fail);
    assert_eq!(out_bd028_handoff.steps[8].exit_code, 3);

    // 3. Removing BD-007's handoff output (`wp05/registries-bundle.json` & staged repo) breaks
    //    BD-007 AND every downstream consumer (`steps[1]`, `steps[2]`, `steps[4]`, `steps[5]`,
    //    `steps[7]`, `steps[8]`) with exit `3`.
    let tmp_bd007_handoff = TempLogDir::new("planted-bd007-handoff");
    let mut bd007_handoff = wp05_m0_e2e_script();
    bd007_handoff.steps[0].argv.push("--omit-output".to_owned());
    let opts_bd007_handoff = RunOptions {
        log_dir: Some(tmp_bd007_handoff.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        fdcare_bin: Some(fdcare_bin().to_path_buf()),
        verify_golden: false,
        ..RunOptions::default()
    };
    let out_bd007_handoff =
        run_script(&root, &bd007_handoff, &opts_bd007_handoff).expect("run bd007 handoff planted");
    assert_ne!(out_bd007_handoff.effective_exit_code, 0);
    assert_eq!(out_bd007_handoff.steps[0].result, StepResult::Fail);
    for idx in [1, 2, 4, 5, 7, 8] {
        assert_eq!(
            out_bd007_handoff.steps[idx].result,
            StepResult::Fail,
            "downstream step {} should fail when BD-007 output is omitted",
            out_bd007_handoff.steps[idx].step
        );
        assert_eq!(out_bd007_handoff.steps[idx].exit_code, 3);
    }
}

#[test]
fn cli_e2e_wp05_m0_registered_in_list_and_refuses_real_world_325() {
    let names = registered_script_names();
    assert!(
        names.iter().any(|n| n == "wp-05-m0"),
        "wp-05-m0 must be in registered_script_names() for `xtask e2e --all`: {names:?}"
    );

    let (list_code, list_out, list_err) = run_xtask(&["e2e", "--list"]);
    assert_eq!(
        list_code, 0,
        "xtask e2e --list failed: stdout={list_out}; stderr={list_err}"
    );
    assert!(
        list_out.contains("wp-05-m0"),
        "xtask e2e --list must display wp-05-m0: {list_out}"
    );

    let (real_code, real_out, real_err) =
        run_xtask(&["e2e", "wp-05-m0", "--world", "real-prod-001"]);
    assert_eq!(
        real_code, 7,
        "real world must refuse exit 7 (FDCARE-REF-325); stdout={real_out}; stderr={real_err}"
    );
    assert!(
        real_err.contains("FDCARE-REF-325") || real_out.contains("FDCARE-REF-325"),
        "expected FDCARE-REF-325 on real world; stdout={real_out}; stderr={real_err}"
    );
}
