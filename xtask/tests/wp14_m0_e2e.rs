//! Real-binary composed end-to-end tests for `fdc-program-upi.1.92` (`e2e:wp-14-m0`, WP-14 M0).
//!
//! Pure `std`-only test harness driving the compiled `xtask` and out-of-process `fdcare-sealer`
//! binaries (zero mocks, zero fake fixtures standing in for live results):
//! - runs `xtask e2e wp-14-m0` and verifies every step of `target/test-logs/wp-14-m0.jsonl`
//!   (BD-052 out-of-process sealer decedents -> BD-051 `GATE-OPS-01` ops -> BD-008 `AuthzEngine`
//!   non-minting packet -> BD-031 on-disk `fdcare-ledger` cold replay + refusals `152`, `153`,
//!   `215`, `340`, `325`);
//! - runs twice and executes `xtask e2e --replay wp-14-m0`, proving byte-identical logs except
//!   timing fields and identical `summary.log_digest`;
//! - runs planted-failure self-tests proving that removing a covered bead's output fails
//!   exactly that step (naming it in `summary.failed_assertions` and printing the replay command)
//!   and breaks real downstream handoff consumers with zero silent fallback;
//! - verifies `wp-14-m0` is registered in `xtask e2e --list` (for `xtask e2e --all`) and that
//!   `--world real-prod-001` refuses `FDCARE-REF-325` (exit `7`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::log::JsonValue;
use xtask::e2e::script::wp14_m0_e2e_script;
use xtask::e2e::{
    RunOptions, StepResult, parse_test_log, registered_script_names, run_script, zero_timing_fields,
};
use xtask::workspace::close_reason_lint;

static WP14_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repository root")
        .to_path_buf()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

struct TempLogDir(PathBuf);

impl TempLogDir {
    fn new(label: &str) -> Self {
        let seq = WP14_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!(
            "fdcare_wp14_e2e_{label}_{}_{seq}",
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
fn cli_e2e_wp14_m0_passes_and_writes_complete_jsonl_log() {
    let (code, stdout, stderr) = run_xtask(&["e2e", "wp-14-m0"]);
    assert_eq!(
        code, 0,
        "xtask e2e wp-14-m0 must pass; stdout={stdout}; stderr={stderr}"
    );

    let log_path = repo_root().join("target/test-logs/wp-14-m0.jsonl");
    assert!(
        log_path.is_file(),
        "expected JSONL log at {}",
        log_path.display()
    );
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", log_path.display()));
    let (steps, summary) = parse_test_log(&log_text)
        .unwrap_or_else(|e| panic!("invalid FMT-E2E-LOG-1 at {}: {e}", log_path.display()));

    assert_eq!(summary.test, "e2e:wp-14-m0", "log={}", log_path.display());
    assert_eq!(
        summary.world_id,
        "sim-wp14-m0-001",
        "log={}",
        log_path.display()
    );
    assert_eq!(summary.seed, 51, "log={}", log_path.display());
    assert_eq!(summary.steps, 9, "log={}", log_path.display());
    assert_eq!(summary.passed, 9, "log={}", log_path.display());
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
            "wp-14-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp14-m0-001".to_owned(),
            "--seed".to_owned(),
            "51".to_owned(),
        ],
        "summary must print exact replay command (log={})",
        log_path.display()
    );

    let expected_step_names = [
        "bd052-decedent-gen",
        "bd051-ops-known-answers",
        "bd008-authz-packet-handoff",
        "bd031-ledger-register-and-replay",
        "neg-bd051-capability-mismatch-152",
        "neg-bd051-infeasible-itinerary-153",
        "neg-bd052-planted-pii-name-215",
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
        assert_eq!(s.world_id, "sim-wp14-m0-001");
        assert_eq!(s.seed, 51);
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

    // Verify all four composed handoff evidence artifacts were logged.
    assert!(
        steps[0]
            .evidence_paths
            .iter()
            .any(|p| p == "wp14/decedents.fdsb")
    );
    assert!(
        steps[1]
            .evidence_paths
            .iter()
            .any(|p| p == "wp14/ops-gate-01.json")
    );
    for (path, value) in [
        ("/two_large/first", 60),
        ("/two_large/finish", 480),
        ("/two_large/therms", 45),
        ("/two_large/eager_therms", 66),
        ("/long_preheat/first", 91),
        ("/long_preheat/finish", 481),
        ("/long_preheat/eager_finish", 540),
    ] {
        assert!(
            steps[1].assertions.iter().any(|a| a.ok
                && a.expect == a.observed
                && a.observed.as_object().is_some_and(|fields| {
                    fields.get("json_path").and_then(JsonValue::as_str) == Some(path)
                        && fields.get("value") == Some(&JsonValue::Int(value))
                })),
            "missing or incorrect waiting witness {path}"
        );
    }
    assert!(
        steps[2]
            .evidence_paths
            .iter()
            .any(|p| p == "wp14/act-packet.json")
    );
    assert!(
        steps[3]
            .evidence_paths
            .iter()
            .any(|p| p == "wp14/ledger-replay.json")
    );

    // Verify every covered refusal code, exit code, and fix text on negative & hard-rule steps.
    assert_eq!(steps[4].exit_code, 3);
    assert_eq!(steps[4].refusal_code.as_deref(), Some("FDCARE-REF-152"));
    assert_eq!(
        steps[4].refusal_fix.as_deref(),
        Some("fdcare ops capacity show --class C")
    );

    assert_eq!(steps[5].exit_code, 3);
    assert_eq!(steps[5].refusal_code.as_deref(), Some("FDCARE-REF-153"));
    assert_eq!(
        steps[5].refusal_fix.as_deref(),
        Some("fdcare ops card <cand> --witness")
    );

    assert_eq!(steps[6].exit_code, 7);
    assert_eq!(steps[6].refusal_code.as_deref(), Some("FDCARE-REF-215"));
    assert_eq!(
        steps[6].refusal_fix.as_deref(),
        Some(
            "write the `TenantDecedentKey` only; personal data stay in the tenant vault (INV-P10)"
        )
    );

    assert_eq!(steps[7].exit_code, 7);
    assert_eq!(steps[7].refusal_code.as_deref(), Some("FDCARE-REF-340"));
    assert_eq!(
        steps[7].refusal_fix.as_deref(),
        Some("fdcare act packet Unit DispositionReleased")
    );

    assert_eq!(steps[8].exit_code, 7);
    assert_eq!(steps[8].refusal_code.as_deref(), Some("FDCARE-REF-325"));
    assert_eq!(steps[8].refusal_fix.as_deref(), Some("fdcare world list"));

    // Close-reason lint passes when citing target/test-logs/wp-14-m0.jsonl.
    close_reason_lint("e2e:wp-14-m0 passed; log target/test-logs/wp-14-m0.jsonl")
        .expect("close reason citing target/test-logs/wp-14-m0.jsonl must pass lint");
}

#[test]
fn cli_e2e_wp14_m0_run_twice_byte_identical_except_timing_and_replay_ok() {
    let dir_a = TempLogDir::new("det-a");
    let dir_b = TempLogDir::new("det-b");

    let dir_a_str = dir_a.path().display().to_string();
    let dir_b_str = dir_b.path().display().to_string();

    let (c1, out1, err1) = run_xtask(&["e2e", "wp-14-m0", "--log-dir", &dir_a_str]);
    assert_eq!(c1, 0, "run 1 failed: stdout={out1}; stderr={err1}");

    let (c2, out2, err2) = run_xtask(&["e2e", "wp-14-m0", "--log-dir", &dir_b_str]);
    assert_eq!(c2, 0, "run 2 failed: stdout={out2}; stderr={err2}");

    let raw1 = fs::read_to_string(dir_a.path().join("wp-14-m0.jsonl")).expect("read log 1");
    let raw2 = fs::read_to_string(dir_b.path().join("wp-14-m0.jsonl")).expect("read log 2");

    let zeroed1 = zero_timing_fields(&raw1).expect("zero timing 1");
    let zeroed2 = zero_timing_fields(&raw2).expect("zero timing 2");
    assert_eq!(
        zeroed1, zeroed2,
        "two runs of e2e:wp-14-m0 must produce byte-identical logs after zeroing timing fields"
    );

    let (_, sum1) = parse_test_log(&raw1).expect("parse log 1");
    let (_, sum2) = parse_test_log(&raw2).expect("parse log 2");
    assert_eq!(sum1.log_digest, sum2.log_digest);

    // Also verify `xtask e2e --replay wp-14-m0 --log-dir <dir_a>` replays from summary.replay_command.
    let (rc, rout, rerr) = run_xtask(&["e2e", "--replay", "wp-14-m0", "--log-dir", &dir_a_str]);
    assert_eq!(
        rc, 0,
        "xtask e2e --replay wp-14-m0 must exit 0; stdout={rout}; stderr={rerr}"
    );
    assert!(
        rout.contains(&sum1.log_digest),
        "replay stdout must report matching log_digest {}: {rout}",
        sum1.log_digest
    );
}

#[test]
fn cli_e2e_wp14_m0_planted_failure_names_exact_step_and_replay_command() {
    let root = repo_root();

    // 1. Removing the terminal composed step's output (`wp14/ledger-replay.json`) makes
    //    EXACTLY that step fail, names it in summary.failed_assertions, and prints replay_command.
    let tmp_exact = TempLogDir::new("planted-exact");
    let mut exact_script = wp14_m0_e2e_script();
    exact_script.steps[3].argv.push("--omit-output".to_owned());

    let opts_exact = RunOptions {
        log_dir: Some(tmp_exact.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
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
    assert_eq!(outcome_exact.summary.passed, 8);
    assert_eq!(outcome_exact.steps[3].result, StepResult::Fail);
    assert!(
        outcome_exact
            .summary
            .failed_assertions
            .iter()
            .all(|fa| fa.step == "bd031-ledger-register-and-replay"),
        "only bd031-ledger-register-and-replay should fail: {:?}",
        outcome_exact.summary.failed_assertions
    );
    assert!(!outcome_exact.summary.failed_assertions.is_empty());
    assert_eq!(
        outcome_exact.summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            "wp-14-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp14-m0-001".to_owned(),
            "--seed".to_owned(),
            "51".to_owned(),
        ]
    );
    assert!(
        outcome_exact
            .failure_message
            .as_deref()
            .is_some_and(|m| m.contains("wp-14-m0.jsonl")),
        "failure diagnostic must cite log path: {:?}",
        outcome_exact.failure_message
    );

    // 2. Removing the covered BD-051 step's output (`wp14/ops-gate-01.json`):
    //    (a) over BD-052 + BD-051 alone makes EXACTLY `bd051-ops-known-answers` fail;
    //    (b) over the full 9-step script makes `bd051-ops-known-answers` AND its real downstream
    //        consumers (`bd008-authz-packet-handoff`, `bd031-ledger-register-and-replay`) fail,
    //        proving genuine on-disk composition with zero silent mock fallback!
    let tmp_bd051_only = TempLogDir::new("planted-bd051-only");
    let mut bd051_only = wp14_m0_e2e_script();
    bd051_only.steps.truncate(2);
    bd051_only.steps[1].argv.push("--omit-output".to_owned());
    let opts_bd051_only = RunOptions {
        log_dir: Some(tmp_bd051_only.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        verify_golden: false,
        ..RunOptions::default()
    };
    let out_bd051_only =
        run_script(&root, &bd051_only, &opts_bd051_only).expect("run bd051-only planted");
    assert_ne!(out_bd051_only.effective_exit_code, 0);
    assert_eq!(out_bd051_only.summary.passed, 1);
    assert_eq!(out_bd051_only.summary.failed, 1);
    assert_eq!(out_bd051_only.steps[0].result, StepResult::Pass);
    assert_eq!(out_bd051_only.steps[1].result, StepResult::Fail);
    assert!(
        out_bd051_only
            .summary
            .failed_assertions
            .iter()
            .any(|fa| fa.step == "bd051-ops-known-answers")
    );
    assert!(!out_bd051_only.summary.replay_command.is_empty());

    let tmp_handoff = TempLogDir::new("planted-bd051-handoff");
    let mut handoff_script = wp14_m0_e2e_script();
    handoff_script.steps[1]
        .argv
        .push("--omit-output".to_owned());
    let opts_handoff = RunOptions {
        log_dir: Some(tmp_handoff.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        verify_golden: false,
        ..RunOptions::default()
    };
    let out_handoff =
        run_script(&root, &handoff_script, &opts_handoff).expect("run full handoff planted");
    assert_ne!(out_handoff.effective_exit_code, 0);
    assert_eq!(out_handoff.steps[0].result, StepResult::Pass);
    assert_eq!(out_handoff.steps[1].result, StepResult::Fail);
    assert_eq!(out_handoff.steps[2].result, StepResult::Fail);
    assert_eq!(out_handoff.steps[3].result, StepResult::Fail);
    assert_eq!(out_handoff.steps[2].exit_code, 3);
    assert_eq!(out_handoff.steps[3].exit_code, 3);
}

#[test]
fn cli_e2e_wp14_m0_registered_in_list_and_refuses_real_world_325() {
    let names = registered_script_names();
    assert!(
        names.iter().any(|n| n == "wp-14-m0"),
        "wp-14-m0 must be in registered_script_names() for `xtask e2e --all`: {names:?}"
    );

    let (list_code, list_out, list_err) = run_xtask(&["e2e", "--list"]);
    assert_eq!(
        list_code, 0,
        "xtask e2e --list failed: stdout={list_out}; stderr={list_err}"
    );
    assert!(
        list_out.contains("wp-14-m0"),
        "xtask e2e --list missing wp-14-m0: {list_out}"
    );

    let (real_code, _real_out, real_err) =
        run_xtask(&["e2e", "wp-14-m0", "--world", "real-prod-001"]);
    assert_eq!(
        real_code, 7,
        "Real world override must exit 7 (325): stderr={real_err}"
    );
    assert!(
        real_err.contains("FDCARE-REF-325"),
        "Real world refusal must cite FDCARE-REF-325: {real_err}"
    );
}
