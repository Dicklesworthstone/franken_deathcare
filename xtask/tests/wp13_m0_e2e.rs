//! Real-binary composed end-to-end tests for `fdc-program-upi.1.91` (`e2e:wp-13-m0`, WP-13 M0).
//!
//! Pure `std`-only test harness driving the compiled `xtask` and `fdcare` binaries against real
//! on-disk five-cell register persistence (`Wp13FsStore`), zero mocks, zero network, zero PII:
//! - runs `xtask e2e wp-13-m0` and verifies all 41 steps of `target/test-logs/wp-13-m0.jsonl`
//!   (BD-049 five register cells & `proptest:registers-append-only` -> BD-050 two-leg bilateral
//!   custody + `GATE-CUSTODY-00` + `KA-DC-8` + `CUSTODY_HARM_MARGIN == 0` + BD-026 `LegalClock` +
//!   BD-008 `AuthzEngine` -> live `fdcare why 342` -> cross-component negatives `342`/`114`/`109`/
//!   `108`/`332` -> all BD-049/BD-050 per-refusal negatives `120`..`129`, `130`, `134`, `135`,
//!   `140`, `142`, `175`, `176`, `179`, `215`, `243`, `248`, `750`..`754` -> hard rules `340`,
//!   `524`, `325`);
//! - runs twice and executes `xtask e2e --replay wp-13-m0`, proving byte-identical logs except
//!   timing fields and matching `summary.log_digest`;
//! - runs missing-output self-tests proving that omitting a covered bead's output fails EXACTLY
//!   that step (naming it in `summary.failed_assertions` and printing `replay_command`) and that
//!   omitting upstream BD-049 output breaks downstream BD-050 consumption;
//! - verifies `wp-13-m0` is registered in `xtask e2e --list` (for `xtask e2e --all`) and that
//!   `--world real-prod-001` refuses `FDCARE-REF-325` (exit `7`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::log::{JsonValue, StepRecord};
use xtask::e2e::script::wp13_m0_e2e_script;
use xtask::e2e::{
    RunOptions, StepResult, parse_test_log, registered_script_names, run_script, zero_timing_fields,
};
use xtask::refusals::resolve_or_build_fdcare_bin;
use xtask::workspace::close_reason_lint;

static WP13_TEST_SEQ: AtomicU64 = AtomicU64::new(0);
static PREBUILT_FDCARE_BIN: OnceLock<Option<PathBuf>> = OnceLock::new();

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repository root")
        .to_path_buf()
}

/// `OnceLock` build guard ensuring the compiled `fdcare` binary is resolved/built at most once
/// across parallel test threads.
fn prebuilt_fdcare_bin() -> Option<&'static Path> {
    PREBUILT_FDCARE_BIN
        .get_or_init(|| resolve_or_build_fdcare_bin(&repo_root()).ok())
        .as_deref()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

struct TempLogDir(PathBuf);

impl TempLogDir {
    fn new(label: &str) -> Self {
        let seq = WP13_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!(
            "fdcare_wp13_e2e_{label}_{}_{seq}",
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
    if let Some(fdcare) = prebuilt_fdcare_bin() {
        cmd.env("FDCARE_BIN", fdcare);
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

fn checked_text<'a>(step: &'a StepRecord, path: &str) -> &'a str {
    let mut actual = step.assertions.iter().filter(|a| {
        a.expect
            .as_object()
            .and_then(|o| o.get("json_path"))
            .and_then(JsonValue::as_str)
            == Some(path)
    });
    let assertion = actual.next().unwrap_or_else(|| panic!("missing {path}"));
    assert!(actual.next().is_none(), "duplicate {path}");
    assert!(assertion.ok, "failed {path}");
    assert_eq!(assertion.expect, assertion.observed, "{path}");
    assertion
        .observed
        .as_object()
        .and_then(|o| o.get("value"))
        .and_then(JsonValue::as_str)
        .unwrap_or_else(|| panic!("missing string at {path}"))
}

fn check_sources(step: &StepRecord, sources: &[(&str, &str)]) {
    assert_eq!(checked_text(step, "/role"), "sim-input");
    for &(key, source) in sources {
        let bytes = fs::read(repo_root().join(source)).expect("read WP-13 source");
        let digest = fdcare_core::ids::Digest32::blake3(&bytes).to_hex();
        assert_eq!(checked_text(step, key), digest, "{source}");
        assert!(step.evidence_paths.iter().any(|p| p == source), "{source}");
    }
}

// Known answers from independent little-endian FMT-REG-CELL-1 encodings.
// Both attempts cite right 178. Only the issue tick changes, from 21 to 19.
fn check_funding(step: &StepRecord, sale: &str, rejected: &str, deposit: &str) {
    assert_eq!(step.step, "effective-space-rights");
    check_sources(
        step,
        &[
            ("/revision", "crates/fdcare-world/src/registers.rs"),
            (
                "/funding/revision",
                "crates/fdcare-world/src/registers/funding.rs",
            ),
        ],
    );
    assert_eq!(checked_text(step, "/funding/sale"), sale);
    assert_eq!(checked_text(step, "/funding/rejected_sale"), rejected);
    assert_eq!(checked_text(step, "/funding/deposit"), deposit);
    assert_eq!(
        checked_text(step, "/funding/alternate_input"),
        "5ae379801e063af8ae568656f91e3b07e19e6671dcf0f7268838b9e42fd28a6e"
    );
    let fix = checked_text(step, "/funding/fix");
    assert!(fix.contains("fdcare trust deposits --due-before D"));
    assert!(fix.contains("unlocks post-M0"));
}

#[test]
fn cli_e2e_wp13_m0_passes_and_writes_complete_jsonl_log() {
    let (code, stdout, stderr) = run_xtask(&["e2e", "wp-13-m0"]);
    assert_eq!(
        code, 0,
        "xtask e2e wp-13-m0 must pass; stdout={stdout}; stderr={stderr}"
    );

    let log_path = repo_root().join("target/test-logs/wp-13-m0.jsonl");
    assert!(
        log_path.is_file(),
        "expected JSONL log at {}",
        log_path.display()
    );
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", log_path.display()));
    let (steps, summary) = parse_test_log(&log_text)
        .unwrap_or_else(|e| panic!("invalid FMT-E2E-LOG-1 at {}: {e}", log_path.display()));

    assert_eq!(summary.test, "e2e:wp-13-m0", "log={}", log_path.display());
    assert_eq!(
        summary.world_id,
        "sim-wp13-m0-001",
        "log={}",
        log_path.display()
    );
    assert_eq!(summary.seed, 13, "log={}", log_path.display());
    assert_eq!(summary.steps, 41, "log={}", log_path.display());
    assert_eq!(summary.passed, 41, "log={}", log_path.display());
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
            "wp-13-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp13-m0-001".to_owned(),
            "--seed".to_owned(),
            "13".to_owned(),
        ],
        "summary must print exact replay command (log={})",
        log_path.display()
    );

    let expected_step_names = [
        "bd049-registers-five-cells",
        "bd050-two-leg-custody-clocks-interlocks",
        "fdcare-live-why-342",
        "neg-cross-tampered-give-leg-case-view-342",
        "neg-cross-clock-edition-stale-114",
        "neg-cross-clock-calendar-mismatch-109",
        "neg-cross-clock-lookahead-108",
        "neg-cross-interlock-bypass-332",
        "neg-bd050-custody-conservation-120",
        "neg-bd050-identity-chain-broken-121",
        "neg-bd050-holding-clock-exceeded-122",
        "neg-bd049-cooler-over-capacity-123",
        "neg-bd049-disposition-precondition-124",
        "neg-bd050-disposition-not-lawful-125",
        "neg-bd050-unilateral-custody-leg-126",
        "neg-bd050-custody-unknown-127",
        "neg-bd049-objection-open-128",
        "neg-bd049-identity-discrepancy-129",
        "neg-bd049-space-not-saleable-130",
        "neg-bd049-right-double-issue-134",
        "neg-bd049-inter-over-capacity-135",
        "neg-bd049-trust-deposit-short-140",
        "neg-bd049-principal-not-permitted-142",
        "neg-bd049-cohort-key-pii-175",
        "neg-bd049-payment-allocation-176",
        "neg-bd049-maturity-unattested-179",
        "neg-bd049-pii-in-register-215",
        "neg-bd049-projection-as-authority-243",
        "neg-bd049-malformed-register-bytes-248",
        "neg-bd050-consumed-unit-reused-750",
        "neg-bd049-unauthorized-split-751",
        "neg-bd049-unauthorized-commingling-752",
        "neg-bd049-recipient-mismatch-753",
        "neg-bd049-lineage-incomplete-754",
        "hard-rule-reserved-act-by-agent-340",
        "hard-rule-fdcare-no-agent-reserved-act-524",
        "hard-rule-real-lane-closed-325",
        "holding-recovery-cli",
        "performed-contract-maturity",
        "aggregate-contract-cohort",
        "effective-space-rights",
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
        assert_eq!(s.world_id, "sim-wp13-m0-001");
        assert_eq!(s.seed, 13);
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

    // Verify all composed handoff evidence artifacts were logged on BD-049 & BD-050 steps.
    assert!(
        steps[0]
            .evidence_paths
            .iter()
            .any(|p| p == "wp13/bd049-registers.json"),
        "BD-049 step missing evidence path: {:?}",
        steps[0].evidence_paths
    );
    assert!(
        steps[1]
            .evidence_paths
            .iter()
            .any(|p| p == "wp13/bd050-custody.json"),
        "BD-050 step missing custody evidence path: {:?}",
        steps[1].evidence_paths
    );
    assert!(
        steps[1]
            .evidence_paths
            .iter()
            .any(|p| p == "wp13/give-leg-signed.json"),
        "BD-050 step missing give-leg evidence path: {:?}",
        steps[1].evidence_paths
    );

    for (path, value) in [
        ("/zero_window_signed_code", 126),
        ("/zero_window_signed_exit", 3),
        ("/zero_window_register_code", 126),
        ("/zero_window_register_exit", 3),
        ("/same_leg_code", 126),
        ("/same_leg_exit", 3),
        ("/reused_leg_code", 126),
        ("/handoff_retries", 1),
        ("/give_leg_id", 13_801),
        ("/receive_leg_id", 13_811),
        ("/successor_give_code", 126),
        ("/successor_give_exit", 3),
        ("/successor_move_code", 120),
        ("/successor_move_exit", 3),
        ("/successor_reopened_prefixes", 4),
        ("/observed_tag_code", 121),
        ("/observed_tag_exit", 3),
        ("/reused_confirmation_code", 121),
        ("/reused_confirmation_exit", 3),
        ("/observed_tag_held_bays", 2),
        ("/observed_tag_released_bays", 1),
    ] {
        let actual = steps[1].assertions.iter().filter(|a| {
            a.ok && a.expect == a.observed
                && a.observed.as_object().is_some_and(|fields| {
                    fields.get("json_path").and_then(JsonValue::as_str) == Some(path)
                        && fields.get("value") == Some(&JsonValue::Int(value))
                })
        });
        assert_eq!(actual.count(), 1, "BD-050 must verify {path} exactly once");
    }

    // Verify exact exit code, refusal code, and non-empty fix text on every negative & hard-rule step.
    let recovery = &steps[37];
    assert!(
        recovery
            .evidence_paths
            .iter()
            .any(|p| p == "wp13/holding.json")
    );
    check_sources(
        recovery,
        &[
            ("/revision", "crates/fdcare-world/src/registers.rs"),
            (
                "/custody_source_blake3",
                "crates/fdcare-world/src/custody.rs",
            ),
            (
                "/lab_source_blake3",
                "crates/fdcare-runtime/lab/m0_reads_custody.rs",
            ),
        ],
    );
    for (key, expected) in [
        ("/timely_holds", 1),
        ("/late_holds", 2),
        ("/timely_alerts", 0),
        ("/late_alerts", 1),
    ] {
        assert!(recovery.assertions.iter().any(|a| a.ok
            && a.expect == a.observed
            && a.observed.as_object().is_some_and(|fields| {
                fields.get("json_path").and_then(JsonValue::as_str) == Some(key)
                    && fields.get("value") == Some(&JsonValue::Int(expected))
            })));
    }

    let maturity = &steps[38];
    assert_eq!(maturity.exit_code, 0);
    assert!(
        maturity
            .evidence_paths
            .iter()
            .any(|p| p == "wp13/maturity.json")
    );
    for (key, expected) in [
        ("/case_count", 2),
        ("/payments", 1),
        ("/paid", 500),
        ("/rejected_179", 5),
        ("/disputed_179", 3),
        ("/performed", 30),
        ("/effective", 40),
        ("/registered", 50),
        ("/settled", 60),
    ] {
        assert!(maturity.assertions.iter().any(|a| a.ok
            && a.expect == a.observed
            && a.observed.as_object().is_some_and(|fields| {
                fields.get("json_path").and_then(JsonValue::as_str) == Some(key)
                    && fields.get("value") == Some(&JsonValue::Int(expected))
            })));
    }
    let cohort = &steps[39];
    assert_eq!(cohort.exit_code, 0);
    assert!(
        cohort
            .evidence_paths
            .iter()
            .any(|p| p == "wp13/cohort.json")
    );
    for (path, expected) in [
        ("/rejected", 175),
        ("/exit", 7),
        ("/rights_after_refusal", 1),
        ("/rights", 2),
        ("/contracts", 2),
        ("/space_events", 6),
    ] {
        assert!(cohort.assertions.iter().any(|a| a.ok
            && a.expect == a.observed
            && a.observed.as_object().is_some_and(|fields| {
                fields.get("json_path").and_then(JsonValue::as_str) == Some(path)
                    && fields.get("value") == Some(&JsonValue::Int(expected))
            })));
    }
    for output in [&log_text, &stdout, &stderr] {
        assert!(!output.contains("Zzsynthetic Qqexcluded"));
    }
    let space = &steps[40];
    assert_eq!(space.exit_code, 0);
    check_funding(
        space,
        "1fd720e7cecfa6a809534087a6848462661fa5f1823641337811e0644310b21e",
        "90b00d02c2eebdeb4735b3f2bb8aa2fe5595f0ce67f412fb421e525165bf8b53",
        "0977d28add62ffdad55d831efe52e4605b6790ec62ae4d8cccc6bc1d1a580854",
    );
    assert!(space.assertions.iter().any(|a| a.ok
        && a.expect == a.observed
        && a.observed.as_object().is_some_and(|fields| {
            fields.get("json_path").and_then(JsonValue::as_str) == Some("/funding/rejected_cell")
                && fields.get("value").and_then(JsonValue::as_str) == Some("CELL-TRUST")
        })));
    assert!(
        space
            .evidence_paths
            .iter()
            .any(|p| p == "wp13/space-calendar.json")
    );
    for (path, value) in [
        ("/issued", 20),
        ("/observed", 50),
        ("/paired", 2),
        ("/balance", 1250),
        ("/journal", 1),
        ("/funding/contract", 178),
        ("/funding/right", 178),
        ("/funding/issue", 19),
        ("/funding/refusal", 140),
        ("/funding/exit", 3),
        ("/funding/conflict", 231),
        ("/funding/retried_seq", 1),
        ("/funding/last_credit", 30),
        ("/funding/principal", 41_202_000),
    ] {
        assert!(space.assertions.iter().any(|a| a.ok
            && a.expect == a.observed
            && a.observed.as_object().is_some_and(|fields| {
                fields.get("json_path").and_then(JsonValue::as_str) == Some(path)
                    && fields.get("value") == Some(&JsonValue::Int(value))
            })));
    }
    // The common intake is ten minutes after the Sim start. The corrected
    // receipt is two hours later. The ambient bay opens one hour after
    // intake and reaches its exact holding limit twenty-four hours later.
    let intake = 1_775_952_000_000_000_i64 + 600_000_000;
    let hour = 3_600_000_000_i64;
    for (index, path, expected) in [
        (8, "/intake_us", JsonValue::str(intake.to_string())),
        (8, "/expected_active", JsonValue::Int(2)),
        (8, "/observed_active", JsonValue::Int(1)),
        (
            9,
            "/receipt_us",
            JsonValue::str((intake + 2 * hour).to_string()),
        ),
        (9, "/retained_identity_hold", JsonValue::Int(129)),
        (
            10,
            "/signed_terminal_due_us",
            JsonValue::str((intake + 25 * hour).to_string()),
        ),
        (12, "/unverified_split_code", JsonValue::Int(124)),
        (12, "/early_split_code", JsonValue::Int(124)),
        (12, "/split_at_scan", JsonValue::Bool(true)),
        (12, "/unverified_children", JsonValue::Int(2)),
    ] {
        assert!(
            steps[index].assertions.iter().any(|a| a.ok
                && a.expect == a.observed
                && a.observed.as_object().is_some_and(|fields| {
                    fields.get("json_path").and_then(JsonValue::as_str) == Some(path)
                        && fields.get("value") == Some(&expected)
                })),
            "missing signed custody evidence for {path}"
        );
    }
    let expected_refusals: [(usize, i32, &str); 34] = [
        (3, 6, "FDCARE-REF-342"),
        (4, 6, "FDCARE-REF-114"),
        (5, 3, "FDCARE-REF-109"),
        (6, 3, "FDCARE-REF-108"),
        (7, 7, "FDCARE-REF-332"),
        (8, 3, "FDCARE-REF-120"),
        (9, 3, "FDCARE-REF-121"),
        (10, 3, "FDCARE-REF-122"),
        (11, 3, "FDCARE-REF-123"),
        (12, 3, "FDCARE-REF-124"),
        (13, 3, "FDCARE-REF-125"),
        (14, 3, "FDCARE-REF-126"),
        (15, 3, "FDCARE-REF-127"),
        (16, 3, "FDCARE-REF-128"),
        (17, 3, "FDCARE-REF-129"),
        (18, 3, "FDCARE-REF-130"),
        (19, 3, "FDCARE-REF-134"),
        (20, 3, "FDCARE-REF-135"),
        (21, 3, "FDCARE-REF-140"),
        (22, 3, "FDCARE-REF-142"),
        (23, 7, "FDCARE-REF-175"),
        (24, 3, "FDCARE-REF-176"),
        (25, 3, "FDCARE-REF-179"),
        (26, 7, "FDCARE-REF-215"),
        (27, 3, "FDCARE-REF-243"),
        (28, 3, "FDCARE-REF-248"),
        (29, 3, "FDCARE-REF-750"),
        (30, 3, "FDCARE-REF-751"),
        (31, 3, "FDCARE-REF-752"),
        (32, 3, "FDCARE-REF-753"),
        (33, 3, "FDCARE-REF-754"),
        (34, 7, "FDCARE-REF-340"),
        (35, 8, "FDCARE-REF-524"),
        (36, 7, "FDCARE-REF-325"),
    ];
    for (idx, exp_exit, exp_code) in expected_refusals {
        let s = &steps[idx];
        assert_eq!(
            s.exit_code,
            exp_exit,
            "step '{}' exit code mismatch (log={})",
            s.step,
            log_path.display()
        );
        assert_eq!(
            s.refusal_code.as_deref(),
            Some(exp_code),
            "step '{}' refusal code mismatch (log={})",
            s.step,
            log_path.display()
        );
        assert!(
            s.refusal_fix
                .as_deref()
                .is_some_and(|f| !f.trim().is_empty()),
            "step '{}' missing non-empty refusal_fix (log={})",
            s.step,
            log_path.display()
        );
    }

    assert!(
        close_reason_lint("e2e:wp-13-m0 passed; target/test-logs/wp-13-m0.jsonl").is_ok(),
        "close-reason-lint must accept target/test-logs/wp-13-m0.jsonl"
    );
}

#[test]
fn cli_e2e_wp13_m0_binds_funding_to_the_overridden_seed() {
    let dir = TempLogDir::new("funding");
    let path = dir.path().to_str().expect("utf8 log dir");
    let (code, stdout, stderr) = run_xtask(&["e2e", "wp-13-m0", "--seed", "29", "--log-dir", path]);
    assert_eq!(code, 0, "{stdout} {stderr}");
    let log = fs::read_to_string(dir.path().join("wp-13-m0.jsonl")).expect("read seed 29");
    let (steps, summary) = parse_test_log(&log).expect("seed 29 WP-13 log");
    assert_eq!((summary.seed, summary.passed, summary.failed), (29, 41, 0));
    assert_eq!(steps[40].seed, 29);
    check_funding(
        &steps[40],
        "030663975d2348521326465317c17ab01a3213ffed77425a2c49211764640eec",
        "27ea35333171eb8ff21e00ffc0f031e166c53704ca2b010e7d4f94528d9a1cd1",
        "c63fda9f51089366400c068bf9c68169b49c7ed196ed0b140009729bca48f6d2",
    );
}

#[test]
fn cli_e2e_wp13_m0_run_twice_byte_identical_except_timing_and_replay_ok() {
    let dir1 = TempLogDir::new("det-1");
    let dir2 = TempLogDir::new("det-2");
    let d1 = dir1.path().to_str().expect("utf8 tmp dir1");
    let d2 = dir2.path().to_str().expect("utf8 tmp dir2");

    let (c1, out1, err1) = run_xtask(&["e2e", "wp-13-m0", "--log-dir", d1]);
    assert_eq!(c1, 0, "first run failed: stdout={out1}; stderr={err1}");
    let (c2, out2, err2) = run_xtask(&["e2e", "wp-13-m0", "--log-dir", d2]);
    assert_eq!(c2, 0, "second run failed: stdout={out2}; stderr={err2}");

    let raw1 = fs::read_to_string(dir1.path().join("wp-13-m0.jsonl")).expect("read log 1");
    let raw2 = fs::read_to_string(dir2.path().join("wp-13-m0.jsonl")).expect("read log 2");
    let z1 = zero_timing_fields(&raw1).expect("zero timing 1");
    let z2 = zero_timing_fields(&raw2).expect("zero timing 2");
    assert_eq!(
        z1, z2,
        "re-running e2e:wp-13-m0 must produce byte-identical JSONL logs except timing fields"
    );

    let (_, s1) = parse_test_log(&raw1).expect("parse log 1");
    let (_, s2) = parse_test_log(&raw2).expect("parse log 2");
    assert_eq!(s1.log_digest, s2.log_digest);

    let (cr, out_r, err_r) = run_xtask(&["e2e", "--replay", "wp-13-m0", "--log-dir", d1]);
    assert_eq!(
        cr, 0,
        "xtask e2e --replay wp-13-m0 must pass: stdout={out_r}; stderr={err_r}"
    );
    assert!(
        out_r.contains(&s1.log_digest),
        "replay output must cite matching log_digest {}: stdout={out_r}",
        s1.log_digest
    );
}

#[test]
fn cli_e2e_wp13_m0_missing_output_selftest_names_exact_step_and_replay_command() {
    let root = repo_root();
    let fdcare = prebuilt_fdcare_bin().map(Path::to_path_buf);

    // 1. Terminal covered-bead omission: omitting `wp13/bd050-custody.json` on BD-050 makes
    //    EXACTLY `bd050-two-leg-custody-clocks-interlocks` fail, names it in
    //    `summary.failed_assertions`, and prints the exact replay command.
    let tmp_term = TempLogDir::new("omit-terminal");
    let mut term_script = wp13_m0_e2e_script();
    term_script.steps[1].argv.push("--omit-output".to_owned());

    let term_opts = RunOptions {
        log_dir: Some(tmp_term.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        fdcare_bin: fdcare.clone(),
        ..RunOptions::default()
    };
    let term_out = run_script(&root, &term_script, &term_opts).expect("run terminal omit");
    assert_ne!(
        term_out.effective_exit_code, 0,
        "omitting terminal BD-050 output must fail the script"
    );
    assert_eq!(
        term_out.summary.failed, 1,
        "expected exactly 1 failed step, got {}: {:?}",
        term_out.summary.failed, term_out.summary.failed_assertions
    );
    assert!(
        term_out
            .summary
            .failed_assertions
            .iter()
            .all(|f| f.step == "bd050-two-leg-custody-clocks-interlocks"),
        "summary must name ONLY bd050-two-leg-custody-clocks-interlocks: {:?}",
        term_out.summary.failed_assertions
    );
    assert_eq!(
        term_out.summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            "wp-13-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp13-m0-001".to_owned(),
            "--seed".to_owned(),
            "13".to_owned(),
        ]
    );

    // 2. Upstream handoff omission: omitting `wp13/bd049-registers.json` breaks BOTH BD-049
    //    evidence AND downstream BD-050 consumption (proving real on-disk handoff!).
    let tmp_up = TempLogDir::new("omit-upstream");
    let mut up_script = wp13_m0_e2e_script();
    up_script.steps[0].argv.push("--omit-output".to_owned());

    let up_opts = RunOptions {
        log_dir: Some(tmp_up.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        fdcare_bin: fdcare,
        ..RunOptions::default()
    };
    let up_out = run_script(&root, &up_script, &up_opts).expect("run upstream omit");
    assert_ne!(
        up_out.effective_exit_code, 0,
        "omitting upstream BD-049 handoff must fail the script"
    );
    assert_eq!(
        up_out.steps[0].result,
        StepResult::Fail,
        "bd049-registers-five-cells must fail when its output is omitted"
    );
    assert_eq!(
        up_out.steps[1].result,
        StepResult::Fail,
        "downstream bd050-two-leg-custody-clocks-interlocks must fail when BD-049 output is missing"
    );
    assert_eq!(
        up_out.steps[1].exit_code, 3,
        "missing upstream BD-049 handoff must refuse with exit 3"
    );
    assert!(
        up_out
            .summary
            .failed_assertions
            .iter()
            .any(|f| f.step == "bd049-registers-five-cells"),
        "summary must name bd049-registers-five-cells"
    );
    assert!(
        up_out
            .summary
            .failed_assertions
            .iter()
            .any(|f| f.step == "bd050-two-leg-custody-clocks-interlocks"),
        "summary must name downstream bd050-two-leg-custody-clocks-interlocks"
    );
}

#[test]
fn cli_e2e_wp13_m0_registered_in_list_and_refuses_real_world_325() {
    assert!(
        registered_script_names().iter().any(|n| n == "wp-13-m0"),
        "wp-13-m0 must be registered in xtask e2e --all registry"
    );

    let (cl, out_l, err_l) = run_xtask(&["e2e", "--list"]);
    assert_eq!(cl, 0, "xtask e2e --list failed: {err_l}");
    assert!(
        out_l.lines().any(|line| line.starts_with("wp-13-m0 ")),
        "wp-13-m0 missing from `xtask e2e --list`: {out_l}"
    );

    let tmp = TempLogDir::new("real-325");
    let dir_s = tmp.path().to_str().expect("utf8 tmp dir");
    let (code, stdout, stderr) = run_xtask(&[
        "e2e",
        "wp-13-m0",
        "--world",
        "real-prod-001",
        "--log-dir",
        dir_s,
    ]);
    assert_eq!(
        code, 7,
        "Real world must refuse with exit 7 (325); stdout={stdout}; stderr={stderr}"
    );
    let combined = format!("{stdout}\n{stderr}");
    assert!(
        combined.contains("FDCARE-REF-325"),
        "Real world refusal must cite FDCARE-REF-325: {combined}"
    );
}
