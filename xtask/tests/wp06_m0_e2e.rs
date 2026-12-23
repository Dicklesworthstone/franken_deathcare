//! Real-binary E2E integration tests for WP-06 · M0 (`fdc-program-upi.1.84`, `e2e:wp-06-m0`,
//! plan §7–§9, §11.4, §12.5, §34.3, §41.1).
//!
//! Covers every acceptance criterion of `fdc-program-upi.1.84`:
//! 1. `e2e:wp-06-m0` runs through the compiled `xtask` + `fdcare` binaries against the pinned Sim
//!    world (`sim-wp06-m0-001`, seed `6`), writes a schema-valid v1 JSONL log to
//!    `target/test-logs/wp-06-m0.jsonl`, and verifies all 46 steps pass (BD-305 -> BD-025 ->
//!    BD-030 -> BD-026 -> BD-027 composed handoffs, live `fdcare why 101/498`, all 36 refusal codes
//!    `100..=109`, `246`, `255`, `341`, `200..=209`, `238`, `240`, `244`, `248`, `257`, `490`,
//!    `491`, `493..=498`, above-milestone `gym status` -> `524`, reserved act -> `524`, Real -> `325`).
//! 2. Running twice produces byte-identical JSONL logs after `zero_timing_fields`, and
//!    `xtask e2e --replay wp-06-m0` matches `summary.log_digest` bit-for-bit.
//! 3. Missing-output self-test:
//!    - Omitting BD-027's terminal output (`wp06/bd027-claims-l05.json`) makes **exact 1 step**
//!      (`bd027-claims-l05`) fail and the summary names it alongside the canonical replay command.
//!    - Omitting BD-305's upstream output (`wp06/bd305-ids-count.json`) makes `bd305-ids-count` fail
//!      AND breaks downstream `bd025-units-money`, `bd030-constants-mmwr`, `bd026-time-clocks`, and
//!      `bd027-claims-l05`, proving real on-disk handoff consumption rather than synthetic pass-through.
//! 4. `e2e:wp-06-m0` is registered in `xtask e2e --list` / `xtask e2e --all`, and Real worlds
//!    refuse with `FDCARE-REF-325` (exit `7`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Digest32;
use xtask::e2e::log::{JsonValue, StepResult, parse_test_log, zero_timing_fields};
use xtask::e2e::run::{RunOptions, run_script};
use xtask::e2e::script::wp06_m0_e2e_script;
use xtask::refusals::resolve_or_build_fdcare_bin;

static SEQ: AtomicU64 = AtomicU64::new(0);

/// `OnceLock` build guard ensuring the compiled `fdcare` binary is resolved/built at most once
/// across all tests in this integration test binary.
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

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fdcare_wp06_e2e_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp log dir");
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

fn run_xtask_cmd(args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(xtask_bin());
    cmd.args(args).current_dir(repo_root());
    if let Some(fdcare) = prebuilt_fdcare_bin() {
        cmd.env("FDCARE_BIN", fdcare);
    }
    cmd.output().expect("spawn compiled xtask binary")
}

#[test]
fn cli_e2e_wp06_m0_passes_and_writes_complete_jsonl_log() {
    let tmp = TempDir::new("pass");
    let log_dir_arg = tmp.path().to_str().expect("utf8 log dir");

    let out = run_xtask_cmd(&["e2e", "wp-06-m0", "--log-dir", log_dir_arg]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(0),
        "xtask e2e wp-06-m0 failed: stdout={stdout} stderr={stderr}"
    );
    assert!(
        stdout.contains("ok: e2e:wp-06-m0"),
        "expected ok summary line in stdout: {stdout}"
    );

    let log_path = tmp.path().join("wp-06-m0.jsonl");
    assert!(log_path.is_file(), "expected JSONL log at {}", log_path.display());

    let raw = fs::read_to_string(&log_path).expect("read wp-06-m0.jsonl");
    let (steps, summary) = parse_test_log(&raw).expect("parse frozen v1 JSONL log");

    assert_eq!(summary.test, "e2e:wp-06-m0");
    assert_eq!(summary.world_id, "sim-wp06-m0-001");
    assert_eq!(summary.seed, 6);
    assert_eq!(summary.steps, 46);
    assert_eq!(summary.passed, 46);
    assert_eq!(summary.failed, 0);
    assert!(summary.failed_assertions.is_empty());
    assert_eq!(
        summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            "wp-06-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp06-m0-001".to_owned(),
            "--seed".to_owned(),
            "6".to_owned(),
        ]
    );

    let step_names: Vec<&str> = steps.iter().map(|s| s.step.as_str()).collect();
    assert_eq!(
        step_names,
        vec![
            "bd305-ids-count",
            "bd025-units-money",
            "bd030-constants-mmwr",
            "bd026-time-clocks",
            "bd027-claims-l05",
            "fdcare-live-why-101",
            "fdcare-live-why-498",
            "neg-refusal-100-unregistered-unit",
            "neg-refusal-101-basis-mismatch",
            "neg-refusal-102-support-mismatch",
            "neg-refusal-103-non-additive-aggregate",
            "neg-refusal-104-unregistered-conversion",
            "neg-refusal-105-currency-without-fx",
            "neg-refusal-106-money-basis-mismatch",
            "neg-refusal-107-undeclared-rounding",
            "neg-refusal-108-availability-lookahead",
            "neg-refusal-109-calendar-mismatch",
            "neg-refusal-246-key-space-mismatch",
            "neg-refusal-255-wonder-suppression-violation",
            "neg-refusal-341-subject-spec-mismatch",
            "neg-refusal-200-no-claim-in-domain",
            "neg-refusal-201-not-observable",
            "neg-refusal-202-non-identifiable",
            "neg-refusal-203-outside-aoa",
            "neg-refusal-204-calibration-required",
            "neg-refusal-205-assertion-cannot-change-state",
            "neg-refusal-206-redacted-input",
            "neg-refusal-207-measurand-family-mix",
            "neg-refusal-208-claim-world-mismatch",
            "neg-refusal-209-absence-not-evidence",
            "neg-refusal-238-forged-computed-field",
            "neg-refusal-240-conflicted-sources",
            "neg-refusal-244-cross-world-merge",
            "neg-refusal-248-non-canonical-scalar",
            "neg-refusal-257-excluded-source-t3",
            "neg-refusal-490-no-claim-wording",
            "neg-refusal-491-unbudgeted-unknowns",
            "neg-refusal-493-indeterminate-rendered-as-number",
            "neg-refusal-494-naked-number",
            "neg-refusal-495-category-as-number",
            "neg-refusal-496-counterfactual-as-observed",
            "neg-refusal-497-requirement-as-number",
            "neg-refusal-498-observational-as-interventional",
            "hard-rule-unwired-verb-524",
            "hard-rule-fdcare-no-agent-reserved-act-524",
            "hard-rule-real-lane-closed-325",
        ]
    );

    for rec in &steps {
        assert_eq!(rec.result, StepResult::Pass, "step {} failed", rec.step);
        assert_eq!(rec.world_id, "sim-wp06-m0-001");
        assert_eq!(rec.seed, 6);
        assert_eq!(rec.envelope_digest.len(), 64);
    }

    assert_eq!(steps[43].command, ["fdcare", "gym", "status", "--json"]);

    // Verify all 5 covered beads produced their real on-disk handoff evidence paths.
    assert!(steps[0].evidence_paths.iter().any(|p| p == "wp06/bd305-ids-count.json"));
    assert!(steps[1].evidence_paths.iter().any(|p| p == "wp06/bd025-units-money.json"));
    assert!(steps[2].evidence_paths.iter().any(|p| p == "wp06/bd030-constants-mmwr.json"));
    assert!(steps[3].evidence_paths.iter().any(|p| p == "wp06/bd026-time-clocks.json"));
    assert!(steps[4].evidence_paths.iter().any(|p| p == "wp06/bd027-claims-l05.json"));

    // Verify every negative and hard-rule probe logged exact exit code, refusal code, and fix text.
    let expected_negatives: &[(usize, i32, &str)] = &[
        (7, 3, "FDCARE-REF-100"),
        (8, 3, "FDCARE-REF-101"),
        (9, 3, "FDCARE-REF-102"),
        (10, 3, "FDCARE-REF-103"),
        (11, 3, "FDCARE-REF-104"),
        (12, 3, "FDCARE-REF-105"),
        (13, 3, "FDCARE-REF-106"),
        (14, 3, "FDCARE-REF-107"),
        (15, 3, "FDCARE-REF-108"),
        (16, 3, "FDCARE-REF-109"),
        (17, 3, "FDCARE-REF-246"),
        (18, 7, "FDCARE-REF-255"),
        (19, 7, "FDCARE-REF-341"),
        (20, 3, "FDCARE-REF-200"),
        (21, 3, "FDCARE-REF-201"),
        (22, 3, "FDCARE-REF-202"),
        (23, 3, "FDCARE-REF-203"),
        (24, 3, "FDCARE-REF-204"),
        (25, 3, "FDCARE-REF-205"),
        (26, 3, "FDCARE-REF-206"),
        (27, 3, "FDCARE-REF-207"),
        (28, 3, "FDCARE-REF-208"),
        (29, 3, "FDCARE-REF-209"),
        (30, 8, "FDCARE-REF-238"),
        (31, 3, "FDCARE-REF-240"),
        (32, 3, "FDCARE-REF-244"),
        (33, 3, "FDCARE-REF-248"),
        (34, 7, "FDCARE-REF-257"),
        (35, 7, "FDCARE-REF-490"),
        (36, 7, "FDCARE-REF-491"),
        (37, 7, "FDCARE-REF-493"),
        (38, 7, "FDCARE-REF-494"),
        (39, 7, "FDCARE-REF-495"),
        (40, 7, "FDCARE-REF-496"),
        (41, 7, "FDCARE-REF-497"),
        (42, 7, "FDCARE-REF-498"),
        (43, 8, "FDCARE-REF-524"),
        (44, 8, "FDCARE-REF-524"),
        (45, 7, "FDCARE-REF-325"),
    ];
    for &(idx, exp_exit, exp_code) in expected_negatives {
        let rec = &steps[idx];
        assert_eq!(rec.exit_code, exp_exit, "step {} wrong exit", rec.step);
        assert_eq!(
            rec.refusal_code.as_deref(),
            Some(exp_code),
            "step {} wrong refusal code",
            rec.step
        );
        assert!(
            rec.refusal_fix.as_deref().is_some_and(|f| !f.trim().is_empty()),
            "step {} missing non-empty refusal_fix",
            rec.step
        );
    }

    // Inspect the serialized assertions, independently of the script's golden digests.
    let uu = &steps[36];
    assert!(uu.evidence_paths.iter().any(|p| p == "wp06/uu-491.json"));
    let guard = fs::read(repo_root().join("crates/fdcare-claim/src/uu.rs")).expect("read G-UU");
    for (path, expected) in [
        (
            "/guard_source_blake3",
            JsonValue::str(Digest32::blake3(&guard).to_hex()),
        ),
        ("/guard", JsonValue::str("G-UU")),
        ("/with_registry", JsonValue::Bool(true)),
        ("/without_registry", JsonValue::Int(491)),
        ("/without_registry_exit", JsonValue::Int(7)),
        (
            "/without_registry_fix",
            JsonValue::str(fdcare_claim::refusal::ClaimRefusalCode::UnbudgetedUnknowns.fix()),
        ),
        ("/missing_term", JsonValue::Int(491)),
    ] {
        assert!(
            uu.assertions.iter().any(|a| {
                a.ok && a.expect == a.observed
                    && a.observed.as_object().is_some_and(|obj| {
                        obj.get("json_path").and_then(JsonValue::as_str) == Some(path)
                            && obj.get("value") == Some(&expected)
                    })
            }),
            "G-UU evidence for {path}"
        );
    }

    let source = fs::read(repo_root().join("crates/fdcare-core/src/count.rs"))
        .expect("read S0 count source");
    let bounds = [0_u64.to_le_bytes(), 10_u64.to_le_bytes()].concat();
    let mut wire = b"FDSC\x01\x00\x01".to_vec();
    wire.extend_from_slice(&1_u64.to_le_bytes());
    wire.extend_from_slice(&9_u64.to_le_bytes());
    for (path, value) in [
        ("/role", JsonValue::str("xtask")),
        (
            "/count_source_blake3",
            JsonValue::str(Digest32::blake3(&source).to_hex()),
        ),
        (
            "/bounds_blake3",
            JsonValue::str(Digest32::blake3(&bounds).to_hex()),
        ),
        (
            "/support_wire_blake3",
            JsonValue::str(Digest32::blake3(&wire).to_hex()),
        ),
        ("/wonder_intervals_refused", JsonValue::Int(2)),
        ("/general_round_trip", JsonValue::Bool(true)),
    ] {
        let matches = steps[18].assertions.iter().filter(|a| {
            a.observed.as_object().is_some_and(|obj| {
                obj.get("json_path").and_then(JsonValue::as_str) == Some(path)
                    && obj.get("value") == Some(&value)
            }) && a.ok
                && a.expect == a.observed
        });
        assert_eq!(matches.count(), 1, "count evidence for {path}");
    }
}

#[test]
fn wp06_count_mismatch_names_the_failed_step_even_when_255_is_correct() {
    let tmp = TempDir::new("count-drift");
    let relative = "crates/fdcare-core/src/count.rs";
    let mut script = wp06_m0_e2e_script();
    let name = "neg-refusal-255-wonder-suppression-violation";
    script.steps.retain(|step| step.name == name);
    assert_eq!(script.steps.len(), 1);
    let opts = RunOptions {
        log_dir: Some(tmp.path().join("logs")),
        xtask_bin: Some(xtask_bin()),
        fdcare_bin: Some(prebuilt_fdcare_bin().expect("real fdcare").to_path_buf()),
        ..RunOptions::default()
    };
    let missing = run_script(tmp.path(), &script, &opts).expect("missing count source");
    assert_ne!(missing.effective_exit_code, 0);
    assert_eq!(missing.steps[0].exit_code, 8);
    assert!(missing.steps[0].refusal_code.is_none());

    let mut changed = fs::read(repo_root().join(relative)).expect("read S0 count source");
    changed.push(b'\n');
    let path = tmp.path().join(relative);
    fs::create_dir_all(path.parent().expect("source parent")).expect("create scratch crate");
    fs::write(path, &changed).expect("write changed count source");
    let drift = run_script(tmp.path(), &script, &opts).expect("changed count source");
    assert_ne!(drift.effective_exit_code, 0);
    assert_eq!(
        drift.steps[0].refusal_code.as_deref(),
        Some("FDCARE-REF-255")
    );
    assert_eq!(drift.steps[0].exit_code, 7);
    let raw = fs::read_to_string(&drift.full_log_path).expect("read failed log");
    let (_, summary) = parse_test_log(&raw).expect("parse failure summary");
    assert_eq!(summary.failed_assertions.len(), 1);
    let failure = &summary.failed_assertions[0];
    assert_eq!(failure.step, name);
    let observed = failure.observed.as_object().expect("observed assertion");
    assert_eq!(
        observed["json_path"],
        JsonValue::str("/count_source_blake3")
    );
    assert_eq!(
        observed["value"],
        JsonValue::str(Digest32::blake3(&changed).to_hex())
    );
}

#[test]
fn cli_e2e_wp06_m0_run_twice_byte_identical_except_timing_and_replay_ok() {
    let d1 = TempDir::new("det1");
    let d2 = TempDir::new("det2");
    let p1 = d1.path().to_str().expect("utf8 d1");
    let p2 = d2.path().to_str().expect("utf8 d2");

    let r1 = run_xtask_cmd(&["e2e", "wp-06-m0", "--log-dir", p1]);
    assert_eq!(
        r1.status.code(),
        Some(0),
        "run 1 failed: {}",
        String::from_utf8_lossy(&r1.stderr)
    );
    let r2 = run_xtask_cmd(&["e2e", "wp-06-m0", "--log-dir", p2]);
    assert_eq!(
        r2.status.code(),
        Some(0),
        "run 2 failed: {}",
        String::from_utf8_lossy(&r2.stderr)
    );

    let raw1 = fs::read_to_string(d1.path().join("wp-06-m0.jsonl")).expect("read log 1");
    let raw2 = fs::read_to_string(d2.path().join("wp-06-m0.jsonl")).expect("read log 2");
    let z1 = zero_timing_fields(&raw1).expect("zero timing 1");
    let z2 = zero_timing_fields(&raw2).expect("zero timing 2");
    assert_eq!(
        z1, z2,
        "running e2e:wp-06-m0 twice must yield byte-identical JSONL except timing fields"
    );

    let (_, s1) = parse_test_log(&raw1).expect("parse 1");
    let (_, s2) = parse_test_log(&raw2).expect("parse 2");
    assert_eq!(s1.log_digest, s2.log_digest);

    // Replay via `xtask e2e --replay wp-06-m0`.
    let rep = run_xtask_cmd(&["e2e", "--replay", "wp-06-m0", "--log-dir", p1]);
    let rep_out = String::from_utf8_lossy(&rep.stdout);
    let rep_err = String::from_utf8_lossy(&rep.stderr);
    assert_eq!(
        rep.status.code(),
        Some(0),
        "replay failed: stdout={rep_out} stderr={rep_err}"
    );
    assert!(
        rep_out.contains("ok: replay e2e:wp-06-m0") && rep_out.contains(&s1.log_digest),
        "replay stdout missing ok/digest: {rep_out}"
    );
}

#[test]
fn cli_e2e_wp06_m0_missing_output_selftest_names_exact_step_and_replay_command() {
    let root = repo_root();
    let fdcare = prebuilt_fdcare_bin().map(Path::to_path_buf);

    // Case A: omitting BD-027's terminal handoff output makes EXACTLY 1 step fail (`bd027-claims-l05`).
    let tmp_terminal = TempDir::new("omit-bd027");
    let mut script_terminal = wp06_m0_e2e_script();
    script_terminal.steps[4]
        .argv
        .push("--omit-output".to_owned());

    let opts_terminal = RunOptions {
        log_dir: Some(tmp_terminal.path().to_path_buf()),
        fdcare_bin: fdcare.clone(),
        ..RunOptions::default()
    };
    let out_terminal = run_script(&root, &script_terminal, &opts_terminal).expect("run terminal");
    assert_ne!(out_terminal.effective_exit_code, 0);
    assert_eq!(out_terminal.summary.steps, 46);
    assert_eq!(out_terminal.summary.passed, 45);
    assert_eq!(out_terminal.summary.failed, 1);
    assert_eq!(out_terminal.steps[4].result, StepResult::Fail);
    assert!(
        out_terminal
            .summary
            .failed_assertions
            .iter()
            .any(|fa| fa.step == "bd027-claims-l05"),
        "summary failed_assertions must name bd027-claims-l05: {:?}",
        out_terminal.summary.failed_assertions
    );
    assert_eq!(
        out_terminal.summary.replay_command,
        vec![
            "xtask".to_owned(),
            "e2e".to_owned(),
            "wp-06-m0".to_owned(),
            "--world".to_owned(),
            "sim-wp06-m0-001".to_owned(),
            "--seed".to_owned(),
            "6".to_owned(),
        ]
    );

    // Case B: omitting upstream BD-305 handoff output fails BD-305 AND breaks downstream steps,
    // proving real on-disk handoff consumption across the entire chain.
    let tmp_upstream = TempDir::new("omit-bd305");
    let mut script_upstream = wp06_m0_e2e_script();
    script_upstream.steps[0]
        .argv
        .push("--omit-output".to_owned());

    let opts_upstream = RunOptions {
        log_dir: Some(tmp_upstream.path().to_path_buf()),
        fdcare_bin: fdcare,
        ..RunOptions::default()
    };
    let out_upstream = run_script(&root, &script_upstream, &opts_upstream).expect("run upstream");
    assert_ne!(out_upstream.effective_exit_code, 0);
    assert_eq!(out_upstream.steps[0].result, StepResult::Fail);
    assert_eq!(out_upstream.steps[1].result, StepResult::Fail);
    assert_eq!(out_upstream.steps[1].exit_code, 3);
    assert_eq!(out_upstream.steps[2].result, StepResult::Fail);
    assert_eq!(out_upstream.steps[2].exit_code, 3);
    assert_eq!(out_upstream.steps[3].result, StepResult::Fail);
    assert_eq!(out_upstream.steps[3].exit_code, 3);
    assert_eq!(out_upstream.steps[4].result, StepResult::Fail);
    assert_eq!(out_upstream.steps[4].exit_code, 3);
}

#[test]
fn cli_e2e_wp06_m0_registered_in_list_and_refuses_real_world_325() {
    let list_out = run_xtask_cmd(&["e2e", "--list"]);
    let list_stdout = String::from_utf8_lossy(&list_out.stdout);
    assert_eq!(list_out.status.code(), Some(0));
    assert!(
        list_stdout.contains("wp-06-m0 "),
        "xtask e2e --list must register wp-06-m0: {list_stdout}"
    );

    let tmp = TempDir::new("real-325");
    let real_out = run_xtask_cmd(&[
        "e2e",
        "wp-06-m0",
        "--world",
        "real-prod-001",
        "--log-dir",
        tmp.path().to_str().expect("utf8"),
    ]);
    let real_stderr = String::from_utf8_lossy(&real_out.stderr);
    assert_eq!(
        real_out.status.code(),
        Some(7),
        "Real world must refuse exit 7: stderr={real_stderr}"
    );
    assert!(
        real_stderr.contains("FDCARE-REF-325"),
        "Real world refusal must cite FDCARE-REF-325: {real_stderr}"
    );
}
