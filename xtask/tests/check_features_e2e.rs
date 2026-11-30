//! Real-binary E2E integration tests for BD-021 (`xtask check-features`, `e2e:check-features`,
//! `GATE-AS-RUN-01` feature-parity clause).

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use xtask::e2e::log::{JsonPtr, JsonValue, parse_json, parse_test_log, zero_timing_fields};
use xtask::e2e::script::registered_script_names;
use xtask::features::{FEATURE_PARITY_RECEIPT_SCHEMA, PLANTED_FEATURE_CASES, check_features};
use xtask::toml_lite::{self, Value};
use xtask::workspace::close_reason_lint;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives under workspace root")
        .to_path_buf()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

fn ptr(raw: &str) -> JsonPtr {
    JsonPtr::new(raw).expect("valid JSON pointer")
}

#[test]
fn real_xtask_check_features_passes_deterministically_and_kills_all_six_planted_divergences() {
    let root = repo_root();

    // 1. Run real `xtask check-features --json` twice and verify byte-identical deterministic receipts.
    let run_a = Command::new(xtask_bin())
        .args(["check-features", "--json"])
        .current_dir(&root)
        .output()
        .expect("spawn xtask check-features --json (run A)");
    assert_eq!(
        run_a.status.code(),
        Some(0),
        "xtask check-features must succeed on live repo; stderr={}",
        String::from_utf8_lossy(&run_a.stderr)
    );

    let run_b = Command::new(xtask_bin())
        .args(["check-features", "--json"])
        .current_dir(&root)
        .output()
        .expect("spawn xtask check-features --json (run B)");
    assert_eq!(run_b.status.code(), Some(0));

    let stdout_a = String::from_utf8(run_a.stdout).expect("utf-8 stdout A");
    let stdout_b = String::from_utf8(run_b.stdout).expect("utf-8 stdout B");
    assert_eq!(
        stdout_a, stdout_b,
        "xtask check-features --json must be byte-identical across consecutive runs"
    );

    let doc = parse_json(stdout_a.trim()).expect("parse check-features JSON");
    let expected_feats = JsonValue::Array(vec![
        JsonValue::str("process"),
        JsonValue::str("slim-runtime-profile"),
    ]);
    assert_eq!(ptr("/ok").resolve(&doc), Some(&JsonValue::Bool(true)));
    assert_eq!(
        ptr("/schema").resolve(&doc),
        Some(&JsonValue::str(FEATURE_PARITY_RECEIPT_SCHEMA))
    );
    assert_eq!(
        ptr("/gate").resolve(&doc),
        Some(&JsonValue::str("GATE-AS-RUN-01"))
    );
    assert_eq!(
        ptr("/clause").resolve(&doc),
        Some(&JsonValue::str("check-features"))
    );
    assert_eq!(
        ptr("/asupersync_version").resolve(&doc),
        Some(&JsonValue::str("0.7.0"))
    );
    assert_eq!(
        ptr("/asupersync_checksum").resolve(&doc),
        Some(&JsonValue::str(
            "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2"
        ))
    );
    assert_eq!(
        ptr("/default_features").resolve(&doc),
        Some(&JsonValue::Bool(false))
    );
    assert_eq!(
        ptr("/all_three_equal").resolve(&doc),
        Some(&JsonValue::Bool(true))
    );
    assert_eq!(
        ptr("/profiles/production/features").resolve(&doc),
        Some(&expected_feats)
    );
    assert_eq!(
        ptr("/profiles/lab/features").resolve(&doc),
        Some(&expected_feats)
    );
    assert_eq!(
        ptr("/profiles/cargo_test/features").resolve(&doc),
        Some(&expected_feats)
    );
    let prod_dig = ptr("/profiles/production/digest")
        .resolve(&doc)
        .and_then(JsonValue::as_str)
        .expect("production digest");
    let lab_dig = ptr("/profiles/lab/digest")
        .resolve(&doc)
        .and_then(JsonValue::as_str)
        .expect("lab digest");
    let test_dig = ptr("/profiles/cargo_test/digest")
        .resolve(&doc)
        .and_then(JsonValue::as_str)
        .expect("cargo_test digest");
    let unified_dig = ptr("/unified_feature_set_digest")
        .resolve(&doc)
        .and_then(JsonValue::as_str)
        .expect("unified_feature_set_digest");
    assert_eq!(prod_dig, lab_dig);
    assert_eq!(prod_dig, test_dig);
    assert_eq!(prod_dig, unified_dig);
    assert_eq!(unified_dig.len(), 64);

    let receipt_dig = ptr("/receipt_digest")
        .resolve(&doc)
        .and_then(JsonValue::as_str)
        .expect("receipt_digest");
    assert_eq!(receipt_dig.len(), 64);
    assert_eq!(
        ptr("/ingest_closure_isolated").resolve(&doc),
        Some(&JsonValue::Bool(true))
    );
    assert_eq!(
        ptr("/all_features_hits").resolve(&doc),
        Some(&JsonValue::Int(0))
    );

    // 2. Run all 6 planted-divergence checks through the real binary and assert 512 / exit 8 / fix text.
    for &case in PLANTED_FEATURE_CASES {
        let out = Command::new(xtask_bin())
            .args(["check-features", "--planted", case, "--json"])
            .current_dir(&root)
            .output()
            .expect("spawn planted xtask check-features");
        assert_eq!(
            out.status.code(),
            Some(8),
            "planted case '{case}' must exit 8; stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
        let stdout = String::from_utf8(out.stdout).expect("utf-8 planted stdout");
        let stderr = String::from_utf8(out.stderr).expect("utf-8 planted stderr");
        let pdoc = parse_json(stdout.trim()).expect("parse planted JSON");
        assert_eq!(ptr("/ok").resolve(&pdoc), Some(&JsonValue::Bool(false)));
        assert_eq!(
            ptr("/refusal_code").resolve(&pdoc),
            Some(&JsonValue::str("FDCARE-REF-512"))
        );
        assert_eq!(ptr("/exit_code").resolve(&pdoc), Some(&JsonValue::Int(8)));
        assert_eq!(ptr("/planted").resolve(&pdoc), Some(&JsonValue::str(case)));
        let fix = ptr("/refusal_fix")
            .resolve(&pdoc)
            .and_then(JsonValue::as_str)
            .expect("refusal_fix present");
        assert!(
            fix.contains("its airlock row"),
            "planted case '{case}' fix text missing canonical airlock hint: {fix}"
        );
        assert!(
            stderr.contains("FDCARE-REF-512"),
            "planted case '{case}' stderr must cite FDCARE-REF-512: {stderr}"
        );
    }
}

#[test]
fn real_e2e_check_features_writes_target_test_logs_replays_identically_and_validates_gate_record() {
    let root = repo_root();

    // 1. Registered in central e2e harness registry.
    let names = registered_script_names();
    assert!(
        names.iter().any(|n| n == "check-features"),
        "registered e2e scripts must include 'check-features': {names:?}"
    );

    // 2. Run `xtask e2e check-features` writing `target/test-logs/check-features.jsonl`.
    let e2e_out = Command::new(xtask_bin())
        .args(["e2e", "check-features"])
        .current_dir(&root)
        .output()
        .expect("spawn xtask e2e check-features");
    assert_eq!(
        e2e_out.status.code(),
        Some(0),
        "xtask e2e check-features failed; stdout={} stderr={}",
        String::from_utf8_lossy(&e2e_out.stdout),
        String::from_utf8_lossy(&e2e_out.stderr),
    );

    let log_path = root
        .join("target")
        .join("test-logs")
        .join("check-features.jsonl");
    assert!(
        log_path.is_file(),
        "expected e2e log at {}",
        log_path.display()
    );
    let raw_log_a = fs::read_to_string(&log_path).expect("read check-features.jsonl");
    let (steps_a, summary_a) = parse_test_log(&raw_log_a).expect("parse check-features.jsonl");
    let expected_steps = 1 + PLANTED_FEATURE_CASES.len();
    assert_eq!(steps_a.len(), expected_steps);
    assert_eq!(summary_a.steps, expected_steps);
    assert_eq!(summary_a.passed, expected_steps);
    assert_eq!(summary_a.failed, 0);
    assert_eq!(steps_a[0].step, "live-repo-feature-parity");
    assert_eq!(steps_a[0].exit_code, 0);
    for (idx, &case) in PLANTED_FEATURE_CASES.iter().enumerate() {
        let step = &steps_a[idx + 1];
        assert_eq!(step.step, format!("planted-{case}"));
        assert_eq!(step.exit_code, 8);
        assert_eq!(step.refusal_code.as_deref(), Some("FDCARE-REF-512"));
        assert!(
            step.refusal_fix
                .as_deref()
                .is_some_and(|f| f.contains("its airlock row")),
            "step {} must record non-empty canonical refusal_fix",
            step.step
        );
    }

    // 3. Replay `xtask e2e --replay check-features` and verify timing-zeroed byte identity.
    let replay_out = Command::new(xtask_bin())
        .args(["e2e", "--replay", "check-features"])
        .current_dir(&root)
        .output()
        .expect("spawn xtask e2e --replay check-features");
    assert_eq!(
        replay_out.status.code(),
        Some(0),
        "xtask e2e --replay check-features failed; stdout={} stderr={}",
        String::from_utf8_lossy(&replay_out.stdout),
        String::from_utf8_lossy(&replay_out.stderr),
    );
    let raw_log_b = fs::read_to_string(&log_path).expect("re-read check-features.jsonl");
    let (_steps_b, summary_b) = parse_test_log(&raw_log_b).expect("re-parse check-features.jsonl");
    assert_eq!(summary_a.log_digest, summary_b.log_digest);
    assert_eq!(
        zero_timing_fields(&raw_log_a).expect("zero timing A"),
        zero_timing_fields(&raw_log_b).expect("zero timing B"),
        "timing-zeroed check-features.jsonl must be byte-identical across replay"
    );

    // 4. Validate `gate_records/GATE-AS-RUN-01-features.toml` matches the live receipt digests
    //    and satisfies `xtask close-reason-lint`.
    let live_receipt = check_features(&root).expect("live check_features receipt");
    let gate_path = root
        .join("gate_records")
        .join("GATE-AS-RUN-01-features.toml");
    let gate_raw = fs::read_to_string(&gate_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", gate_path.display()));
    let gate_doc = toml_lite::parse(&gate_raw).expect("parse GATE-AS-RUN-01-features.toml");
    let gate_tbl = gate_doc
        .get("gate")
        .and_then(Value::as_table)
        .expect("[gate] table");
    assert_eq!(
        gate_tbl.get("id").and_then(Value::as_str),
        Some("GATE-AS-RUN-01")
    );
    assert_eq!(
        gate_tbl.get("bead").and_then(Value::as_str),
        Some("fdc-program-upi.1.22")
    );
    assert_eq!(
        gate_tbl.get("effect").and_then(Value::as_str),
        Some("Blocks")
    );
    assert_eq!(
        gate_tbl.get("outcome").and_then(Value::as_str),
        Some("Passed")
    );
    assert_eq!(
        gate_tbl.get("log_path").and_then(Value::as_str),
        Some("target/test-logs/check-features.jsonl")
    );

    let feat_tbl = gate_doc
        .get("check_features")
        .and_then(Value::as_table)
        .expect("[check_features] table");
    assert_eq!(
        feat_tbl
            .get("unified_feature_set_digest")
            .and_then(Value::as_str),
        Some(live_receipt.unified_feature_set_digest.as_str()),
        "GATE-AS-RUN-01-features.toml unified_feature_set_digest must match live receipt"
    );
    assert_eq!(
        feat_tbl.get("receipt_digest").and_then(Value::as_str),
        Some(live_receipt.receipt_digest.as_str()),
        "GATE-AS-RUN-01-features.toml receipt_digest must match live receipt"
    );

    close_reason_lint(
        "GATE-AS-RUN-01 feature-parity passed (gate_records/GATE-AS-RUN-01-features.toml, target/test-logs/check-features.jsonl)",
    )
    .expect("close_reason_lint must accept GATE-AS-RUN-01-features.toml + check-features.jsonl");
}
