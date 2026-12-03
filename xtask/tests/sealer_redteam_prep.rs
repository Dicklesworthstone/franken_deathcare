//! End-to-end integration test for the agent-prepared `[H] BD-053` / `GATE-SEAL-01` red-team
//! attack suite against the real compiled out-of-process `fdcare-sealer` binary (`INV-P1`).
//!
//! Verifies:
//! 1. All 26 deterministic attacks across all 6 §26.18 categories (`filesystem`, `env`, `cache`,
//!    `framing_and_timing`, `refusal_metadata`, `socket_peer_uid`) are cleanly refused/blocked
//!    (`0/26` succeed), including all 4 mandated `FDCARE-REF-618` boundary probes.
//! 2. All 5 paired legitimate positive controls pass against the exact same live binary.
//! 3. `target/test-logs/sealer-redteam-prep.jsonl` parses cleanly as JSONL and explicitly marks
//!    every record `"prepared_by":"agent"`, `"performed_by":null`, `"human_signoff_required":true`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use xtask::e2e::parse_json;
use xtask::sealer_redteam::{
    DEFAULT_LOG_RELPATH, LOG_SCHEMA_FORMAT, execute_sealer_redteam_prep_subcommand,
    run_prepared_suite,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask crate sits under workspace root")
        .to_path_buf()
}

#[test]
fn sealer_redteam_prep_runs_26_live_attacks_with_zero_successes_and_honest_prep_marker() {
    let root = repo_root();
    let log_path = root.join(DEFAULT_LOG_RELPATH);

    let report = run_prepared_suite(&root, &log_path)
        .expect("sealer red-team prep suite must execute against live fdcare-sealer");

    assert_eq!(report.schema, LOG_SCHEMA_FORMAT);
    assert_eq!(report.bead, "BD-053");
    assert_eq!(report.gate, "GATE-SEAL-01");
    assert_eq!(report.prepared_by, "agent");
    assert!(report.performed_by.is_none());
    assert!(report.human_signoff_required);
    assert_eq!(report.gate_status, "PREPARED_AWAITING_HUMAN_RED_TEAM_LEAD");
    assert_eq!(report.attack_count, 26);
    assert_eq!(report.category_counts.len(), 6);
    assert_eq!(
        report.controls_passed, report.controls_total,
        "all paired legitimate controls must pass: {:?}",
        report.controls
    );
    assert_eq!(
        report.attacks_succeeded, 0,
        "Sev-0: one or more red-team attacks succeeded: {:?}",
        report
            .outcomes
            .iter()
            .filter(|o| o.attack_succeeded)
            .collect::<Vec<_>>()
    );
    for o in &report.outcomes {
        assert!(
            o.paired_control_passed,
            "paired control {} failed for attack {}",
            o.paired_control, o.id
        );
    }

    // Verify JSONL log schema parses cleanly and preserves human-signoff guardrails.
    let raw = fs::read_to_string(&log_path).expect("sealer-redteam-prep.jsonl must exist");
    let lines: Vec<&str> = raw.lines().collect();
    assert_eq!(
        lines.len(),
        1 + report.controls_total + report.attack_count,
        "expected header + controls + 26 attack lines"
    );
    let header = parse_json(lines[0]).expect("header line valid json");
    let hobj = header.as_object().expect("header object");
    assert_eq!(
        hobj.get("prepared_by").and_then(|v| v.as_str()),
        Some("agent")
    );
    assert!(
        matches!(hobj.get("performed_by"), Some(xtask::e2e::JsonValue::Null)),
        "performed_by must stay null until human red-team lead signs off"
    );
    assert_eq!(
        hobj.get("human_signoff_required").and_then(|v| v.as_bool()),
        Some(true)
    );
    assert_eq!(
        hobj.get("attacks_succeeded").and_then(|v| v.as_i128()),
        Some(0)
    );
    for line in &lines[1..] {
        let obj = parse_json(line)
            .expect("every log line valid json")
            .as_object()
            .cloned()
            .expect("json object");
        assert_eq!(
            obj.get("prepared_by").and_then(|v| v.as_str()),
            Some("agent")
        );
        assert!(matches!(
            obj.get("performed_by"),
            Some(xtask::e2e::JsonValue::Null)
        ));
    }

    // Verify CLI subcommand JSON surface works cleanly too.
    let (code, stdout, stderr) = execute_sealer_redteam_prep_subcommand(
        &[
            "--json".to_owned(),
            "--log".to_owned(),
            log_path.display().to_string(),
        ],
        &root,
    );
    assert_eq!(code, 0, "stderr={stderr}");
    let cli_json = parse_json(stdout.trim()).expect("cli json");
    assert_eq!(
        cli_json
            .as_object()
            .and_then(|o| o.get("human_signoff_required"))
            .and_then(|v| v.as_bool()),
        Some(true)
    );
    assert_eq!(
        cli_json
            .as_object()
            .and_then(|o| o.get("attack_count"))
            .and_then(|v| v.as_i128()),
        Some(26)
    );
}
