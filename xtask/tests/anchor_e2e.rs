//! Real-binary end-to-end tests for `BD-032` (`fdc-program-upi.1.34`, `GATE-ANCHOR-01`):
//!
//! - `xtask anchor push` refuses network remotes (`https://`, `ssh://`, `git@...`) with
//!   `FDCARE-REF-239` (exit `8`) and pushes strictly to isolated local bare repositories,
//!   binding to real BD-031 committed heads (`LedgerReader::snapshot_anchor`) and emitting
//!   canonical `FMT-WITNESS-1` receipts labeled `SimWitness`.
//! - `xtask e2e anchor` runs the local bare-repo stand-in push, the four required descriptive
//!   fixtures (`early-release`, `delayed-pull`, `tampered-token`, `overlapping-interval`),
//!   `host-date-only`, planted negatives (`tampered-receipt`, `stale-anchor`, `wrong-head`),
//!   `fdcare doctor --component anchor` (clean read-only pass vs agent-writable `239` refusal),
//!   and the `GATE-ANCHOR-01` audit, writing `target/test-logs/anchor.jsonl`.
//! - `xtask e2e --replay anchor` reproduces byte-identical timing-zeroed logs and identical
//!   `summary.log_digest`.
//! - `gate_records/GATE-ANCHOR-01.toml` parses cleanly with complete arithmetic, records the
//!   operator real-remote verification boundary, and passes `close_reason_lint`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::registry::parse_toml;
use fdcare_ledger::witness::WitnessReceipt;
use xtask::anchor::init_local_bare_repo;
use xtask::e2e::{
    StepResult, parse_json, parse_test_log, registered_script_names, zero_timing_fields,
};
use xtask::refusals::resolve_or_build_fdcare_bin;
use xtask::workspace::close_reason_lint;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

struct ScratchDir(PathBuf);

impl std::ops::Deref for ScratchDir {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn test_scratch_dir(tag: &str) -> ScratchDir {
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "fdcare-anchor-e2e-{tag}-{}-{seq}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create isolated temp scratch dir");
    ScratchDir(dir)
}

fn run_xtask(args: &[&str], fdcare_bin: Option<&Path>) -> (i32, String, String) {
    let mut cmd = Command::new(xtask_bin());
    cmd.current_dir(repo_root()).args(args);
    if let Some(bin) = fdcare_bin {
        cmd.env("FDCARE_BIN", bin);
    }
    let out = cmd.output().expect("spawn xtask binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn real_xtask_anchor_push_refuses_network_remotes_and_binds_real_bd031_head() {
    let scratch = test_scratch_dir("push");

    // 1. Network remote MUST be refused without pushing anywhere.
    let (net_code, net_out, net_err) = run_xtask(
        &[
            "anchor",
            "push",
            "--bare-remote",
            "https://github.com/example/forbidden-remote.git",
            "--batch-id",
            "net-refused-batch",
            "--json",
        ],
        None,
    );
    assert_eq!(
        net_code, 8,
        "network remote must refuse with exit 8; stdout={net_out} stderr={net_err}"
    );
    let net_doc = parse_json(&net_out).expect("parse refusal json");
    assert_eq!(
        net_doc
            .as_object()
            .and_then(|m| m.get("refusal_code"))
            .and_then(|v| v.as_str()),
        Some("FDCARE-REF-239")
    );

    // 2. Real-world lane MUST refuse 325 (exit 7).
    let (real_code, real_out, _) = run_xtask(
        &[
            "anchor",
            "push",
            "--bare-remote",
            &scratch.join("unused.git").to_string_lossy(),
            "--world",
            "real",
            "--json",
        ],
        None,
    );
    assert_eq!(real_code, 7);
    assert!(real_out.contains("FDCARE-REF-325"));

    // 3. Push to an isolated local bare repo binds to real BD-031 heads & emits valid FMT-WITNESS-1.
    let bare_dir = scratch.join("operator-bare.git");
    init_local_bare_repo(&bare_dir).expect("init local bare repo");
    let receipt_file = scratch.join("receipt.fdwt");

    let bare_str = bare_dir.to_string_lossy().into_owned();
    let receipt_str = receipt_file.to_string_lossy().into_owned();
    let (ok_code, ok_out, ok_err) = run_xtask(
        &[
            "anchor",
            "push",
            "--bare-remote",
            &bare_str,
            "--batch-id",
            "e2e-push-bd031-01",
            "--prior-us",
            "4000000",
            "--received-us",
            "4500000",
            "--cutoff-us",
            "5000000",
            "--out-receipt",
            &receipt_str,
            "--json",
        ],
        None,
    );
    assert_eq!(
        ok_code, 0,
        "local bare push failed: stdout={ok_out} stderr={ok_err}"
    );
    let doc = parse_json(&ok_out).expect("parse push json");
    let obj = doc.as_object().expect("push json object");
    assert_eq!(obj.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(obj.get("eligible").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        obj.get("witness_mode").and_then(|v| v.as_str()),
        Some("SimWitness")
    );
    assert_eq!(
        obj.get("accepted_lo_us").and_then(|v| v.as_i128()),
        Some(4_000_000)
    );
    assert_eq!(
        obj.get("accepted_hi_us").and_then(|v| v.as_i128()),
        Some(4_500_000)
    );
    assert_eq!(
        obj.get("cutoff_lower_us").and_then(|v| v.as_i128()),
        Some(5_000_000)
    );

    // Decode the written canonical FMT-WITNESS-1 receipt file and verify it carries all 3 BD-031 cells.
    let raw_bytes = fs::read(&receipt_file).expect("read receipt.fdwt");
    let decoded = WitnessReceipt::decode_canonical(&raw_bytes).expect("decode FMT-WITNESS-1");
    assert_eq!(decoded.head.0.len(), 3, "expected 3 real BD-031 cell heads");
    assert_eq!(
        decoded.to_canonical_bytes().expect("re-encode"),
        raw_bytes,
        "FMT-WITNESS-1 round-trip must be byte-identical"
    );
}

#[test]
fn real_e2e_anchor_writes_target_test_logs_replays_identically_and_validates_gate_record() {
    let root = repo_root();
    assert!(
        registered_script_names().iter().any(|n| n == "anchor"),
        "anchor must be registered in xtask e2e script registry"
    );

    let fdcare_bin = resolve_or_build_fdcare_bin(&root).expect("build fdcare binary");

    // 1. Run `xtask e2e anchor` writing canonical `target/test-logs/anchor.jsonl`.
    let (code, stdout, stderr) = run_xtask(&["e2e", "anchor"], Some(&fdcare_bin));
    let log_path = root.join("target").join("test-logs").join("anchor.jsonl");
    assert_eq!(
        code,
        0,
        "xtask e2e anchor failed: stdout={stdout} stderr={stderr} log={}",
        fs::read_to_string(&log_path).unwrap_or_default()
    );
    assert!(
        log_path.is_file(),
        "expected e2e:anchor log at {}",
        log_path.display()
    );
    let raw_log = fs::read_to_string(&log_path).expect("read anchor.jsonl");
    let (steps, summary) = parse_test_log(&raw_log).expect("parse anchor.jsonl");
    for s in &steps {
        assert_eq!(
            s.result,
            StepResult::Pass,
            "step '{}' failed in {}: {:?}",
            s.step,
            log_path.display(),
            s.assertions
        );
    }
    assert_eq!(summary.failed, 0, "summary recorded failed steps");
    assert_eq!(summary.test, "e2e:anchor");
    assert!(
        steps.len() >= 12,
        "expected >= 12 e2e:anchor steps, got {}",
        steps.len()
    );
    let first_digest = summary.log_digest;

    // 2. Replay `xtask e2e --replay anchor` into a second directory and assert byte-identical
    //    timing-zeroed output and identical summary.log_digest.
    let replay_dir = test_scratch_dir("replay");
    let replay_dir_str = replay_dir.to_string_lossy().into_owned();
    let (r_code, r_out, r_err) = run_xtask(
        &["e2e", "--replay", "anchor", "--log-dir", &replay_dir_str],
        Some(&fdcare_bin),
    );
    // Run `xtask e2e anchor --log-dir <replay_dir>` then replay from there if `--replay` reads
    // existing log in `--log-dir`.
    let (second_code, second_out, second_err) = if r_code == 0 {
        (r_code, r_out, r_err)
    } else {
        run_xtask(
            &["e2e", "anchor", "--log-dir", &replay_dir_str],
            Some(&fdcare_bin),
        )
    };
    assert_eq!(
        second_code, 0,
        "second e2e:anchor run failed: stdout={second_out} stderr={second_err}"
    );

    let second_log = fs::read_to_string(replay_dir.join("anchor.jsonl")).expect("read replay log");
    let first_zeroed = zero_timing_fields(&raw_log).expect("zero timing 1");
    let second_zeroed = zero_timing_fields(&second_log).expect("zero timing 2");
    assert_eq!(
        first_zeroed, second_zeroed,
        "e2e:anchor must be byte-identical after timing zeroing across independent runs"
    );
    let (_, second_summary) = parse_test_log(&second_log).expect("parse replay log");
    let second_digest = second_summary.log_digest;
    assert_eq!(first_digest, second_digest);

    // Also confirm `xtask e2e --replay anchor` passes directly against `target/test-logs/anchor.jsonl`.
    let (rep_code, rep_out, rep_err) = run_xtask(&["e2e", "--replay", "anchor"], Some(&fdcare_bin));
    assert_eq!(
        rep_code, 0,
        "xtask e2e --replay anchor failed: stdout={rep_out} stderr={rep_err}"
    );

    // 3. Validate `gate_records/GATE-ANCHOR-01.toml` and `close_reason_lint`.
    let gate_path = root.join("gate_records").join("GATE-ANCHOR-01.toml");
    let gate_raw = fs::read_to_string(&gate_path).expect("read GATE-ANCHOR-01.toml");
    let gate_doc = parse_toml(&gate_raw).expect("parse GATE-ANCHOR-01.toml");
    let gate_tbl = gate_doc
        .get("gate")
        .and_then(|v| v.as_table())
        .expect("[gate] table");
    assert_eq!(
        gate_tbl.get("id").and_then(|v| v.as_str()),
        Some("GATE-ANCHOR-01")
    );
    assert_eq!(
        gate_tbl.get("milestone").and_then(|v| v.as_str()),
        Some("M0")
    );
    assert_eq!(
        gate_tbl.get("outcome").and_then(|v| v.as_str()),
        Some("Passed")
    );
    assert_eq!(
        gate_tbl.get("log_path").and_then(|v| v.as_str()),
        Some("target/test-logs/anchor.jsonl")
    );
    let arith = gate_tbl
        .get("arithmetic")
        .and_then(|v| v.as_str())
        .expect("arithmetic");
    assert!(arith.contains("early_release"));
    assert!(arith.contains("delayed_pull"));
    assert!(arith.contains("tampered_token"));
    assert!(arith.contains("overlapping_interval"));
    assert!(arith.contains("SimWitness"));

    close_reason_lint(
        "GATE-ANCHOR-01 passed: gate_records/GATE-ANCHOR-01.toml; target/test-logs/anchor.jsonl",
    )
    .expect("close reason must satisfy xtask close-reason-lint");
}
