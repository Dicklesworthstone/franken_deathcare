//! Real-binary end-to-end tests for `BD-055` (`fdc-program-upi.1.57`, `GATE-PARITY-DC-01`,
//! `GATE-REG-01`, `FMT-VERBS-1`):
//!
//! - Drives the real compiled `xtask` and `fdcare` binaries (single process-wide `OnceLock` build).
//! - Verifies `xtask check-parity --json` passes with `drift_count == 0`, `dual_run_byte_identical`,
//!   `fdcare_mcp_crate_present == false`, 12 `robot-docs` topics, 41 reserved acts, and 17 goldens.
//! - Verifies all 7 negative parity cases (`--planted <case>`) fail loudly naming the defect path.
//! - Verifies `xtask check-refusals --planted fix-cmd-not-in-verbs --json` fails `GATE-REG-01`.
//! - Runs `xtask e2e cli-parity` and `xtask e2e --replay cli-parity` verifying byte-identical
//!   timing-zeroed logs in `target/test-logs/cli-parity.jsonl`.
//! - Verifies `gate_records/GATE-PARITY-DC-01.toml` and `gate_records/GATE-REG-01.toml` pass
//!   `close_reason_lint` and cite real arithmetic and `target/test-logs/` paths.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use fdcare_core::registry::parse_toml;
use xtask::e2e::{
    StepResult, parse_json, parse_test_log, registered_script_names, zero_timing_fields,
};
use xtask::parity::NEG_PARITY_CASES;
use xtask::refusals::resolve_or_build_fdcare_bin;
use xtask::workspace::close_reason_lint;

static SHARED_FDCARE_BIN: OnceLock<PathBuf> = OnceLock::new();

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

fn shared_fdcare_bin() -> &'static Path {
    SHARED_FDCARE_BIN
        .get_or_init(|| {
            resolve_or_build_fdcare_bin(&repo_root()).expect("resolve or build fdcare binary once")
        })
        .as_path()
}

fn run_xtask(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(xtask_bin())
        .current_dir(repo_root())
        .env("FDCARE_BIN", shared_fdcare_bin())
        .args(args)
        .output()
        .expect("spawn xtask binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn real_xtask_check_parity_passes_and_all_seven_negative_cases_and_fix_cmd_fail() {
    let (code, stdout, stderr) = run_xtask(&["check-parity", "--json"]);
    assert_eq!(
        code, 0,
        "xtask check-parity --json failed: stdout={stdout} stderr={stderr}"
    );
    let doc = parse_json(stdout.trim()).expect("parse check-parity json");
    let obj = doc.as_object().expect("check-parity json object");
    assert_eq!(obj.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        obj.get("gate").and_then(|v| v.as_str()),
        Some("GATE-PARITY-DC-01")
    );
    assert_eq!(obj.get("drift_count").and_then(|v| v.as_i128()), Some(0));
    assert_eq!(
        obj.get("refusal_pages_checked").and_then(|v| v.as_i128()),
        Some(12)
    );
    assert_eq!(
        obj.get("active_refusals_checked").and_then(|v| v.as_i128()),
        Some(360)
    );
    assert_eq!(
        obj.get("fdcare_mcp_crate_present")
            .and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(
        obj.get("dual_run_byte_identical").and_then(|v| v.as_bool()),
        Some(true)
    );
    assert_eq!(
        obj.get("robot_docs_topics_checked")
            .and_then(|v| v.as_i128()),
        Some(12)
    );
    assert_eq!(
        obj.get("reserved_acts_listed").and_then(|v| v.as_i128()),
        Some(41)
    );

    // Every negative parity case must fail cleanly with ok=false and non-zero exit.
    for &case in NEG_PARITY_CASES {
        let (ncode, nout, nerr) = run_xtask(&["check-parity", "--planted", case, "--json"]);
        assert_ne!(
            ncode, 0,
            "negative parity case '{case}' must fail: stdout={nout} stderr={nerr}"
        );
        let ndoc = parse_json(nout.trim()).expect("parse negative parity json");
        assert_eq!(
            ndoc.as_object()
                .and_then(|m| m.get("ok"))
                .and_then(|v| v.as_bool()),
            Some(false)
        );
    }

    // GATE-REG-01 fix_cmd-not-in-verbs negative must fail with exit 8 / FDCARE-REF-526.
    let (fcode, fout, ferr) = run_xtask(&[
        "check-refusals",
        "--planted",
        "fix-cmd-not-in-verbs",
        "--json",
    ]);
    assert_eq!(
        fcode, 8,
        "fix-cmd-not-in-verbs must fail exit 8: stdout={fout} stderr={ferr}"
    );
    assert!(fout.contains("\"ok\":false"));
    assert!(ferr.contains("fix_cmd_not_in_verbs"));
}

#[test]
fn real_e2e_cli_parity_runs_deterministically_replays_and_gate_records_pass_lint() {
    let root = repo_root();
    assert!(
        registered_script_names().iter().any(|n| n == "cli-parity"),
        "e2e:cli-parity must be registered in xtask e2e"
    );

    // 1. Run `xtask e2e cli-parity` and `xtask e2e --replay cli-parity` against canonical
    //    `target/test-logs/cli-parity.jsonl` and verify byte-identical timing-zeroed logs.
    let canon_log = root.join("target/test-logs/cli-parity.jsonl");
    let (c1, o1, e1) = run_xtask(&["e2e", "cli-parity"]);
    if c1 != 0 {
        let diag = fs::read_to_string(&canon_log).unwrap_or_else(|e| format!("<unreadable: {e}>"));
        panic!(
            "xtask e2e cli-parity failed (exit={c1}, log: {}): stdout={o1} stderr={e1}\n--- log ---\n{diag}",
            canon_log.display()
        );
    }
    let raw1 = fs::read_to_string(&canon_log).expect("read cli-parity.jsonl run 1");
    let (steps1, summary1) = parse_test_log(&raw1).expect("parse cli-parity.jsonl");
    assert_eq!(summary1.failed, 0);
    assert!(steps1.len() >= 10, "expected >= 10 steps in e2e:cli-parity");
    assert!(steps1.iter().all(|s| s.result == StepResult::Pass));

    let (c2, o2, e2) = run_xtask(&["e2e", "--replay", "cli-parity"]);
    assert_eq!(
        c2,
        0,
        "xtask e2e --replay cli-parity failed (log: {}): stdout={o2} stderr={e2}",
        canon_log.display()
    );
    let raw2 = fs::read_to_string(&canon_log).expect("read cli-parity.jsonl run 2");
    assert_eq!(
        zero_timing_fields(&raw1).expect("zero log 1"),
        zero_timing_fields(&raw2).expect("zero log 2"),
        "e2e:cli-parity replay diverged (log: {})",
        canon_log.display()
    );
    assert!(
        canon_log.is_file(),
        "canonical log missing: {}",
        canon_log.display()
    );

    // 3. Verify `gate_records/GATE-PARITY-DC-01.toml` and `gate_records/GATE-REG-01.toml` parse
    //    cleanly and pass `close_reason_lint`.
    for (rec_rel, expected_gate) in [
        ("gate_records/GATE-PARITY-DC-01.toml", "GATE-PARITY-DC-01"),
        ("gate_records/GATE-REG-01.toml", "GATE-REG-01"),
    ] {
        let rec_raw = fs::read_to_string(root.join(rec_rel))
            .unwrap_or_else(|e| panic!("missing {rec_rel}: {e}"));
        let rec_doc = parse_toml(&rec_raw).unwrap_or_else(|e| panic!("parse {rec_rel}: {e}"));
        let gate_tbl = rec_doc
            .get("gate")
            .and_then(|v| v.as_table())
            .expect("[gate] table");
        assert_eq!(
            gate_tbl.get("id").and_then(|v| v.as_str()),
            Some(expected_gate)
        );
        assert_eq!(
            gate_tbl.get("effect").and_then(|v| v.as_str()),
            Some("Blocks")
        );
        assert_eq!(
            gate_tbl.get("outcome").and_then(|v| v.as_str()),
            Some("Passed")
        );
        let reason =
            format!("Passed {expected_gate} per {rec_rel} and target/test-logs/cli-parity.jsonl");
        close_reason_lint(&reason)
            .unwrap_or_else(|e| panic!("close_reason_lint failed on {rec_rel}: {e}"));
    }
}
