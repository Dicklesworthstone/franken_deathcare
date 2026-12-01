//! `e2e:firewall-arm-a` (BD-036, GATE-DATA-01 arm A, §32.9) through the shared xtask e2e harness:
//! one step per lane x sink cell via the real `xtask verify-firewall --cell` binary entry, then the
//! whole-matrix summary; the harness log is `target/test-logs/firewall-arm-a.jsonl`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use xtask::e2e::{RunOptions, replay_named, run_named};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
}

#[test]
fn firewall_arm_a_e2e_224_cells_zero_escapes_zero_false_refusals_and_replays() {
    let root = repo_root();
    let opts = RunOptions::standard();
    let outcome = run_named(&root, "firewall-arm-a", &opts).expect("run e2e:firewall-arm-a");
    assert_eq!(
        outcome.effective_exit_code, 0,
        "e2e:firewall-arm-a failed; log={} detail={:?}",
        outcome.log_path, outcome.failure_message
    );
    assert_eq!(outcome.summary.steps, 225, "224 cells + summary");
    assert_eq!(outcome.summary.passed, 225);
    assert_eq!(outcome.summary.failed, 0);
    assert_eq!(outcome.log_path, "target/test-logs/firewall-arm-a.jsonl");

    let log = fs::read_to_string(&outcome.full_log_path).expect("read firewall-arm-a.jsonl");
    // One step record per cell, named by its canonical cell id.
    for id in [
        "cell-L-CORE-fixture-raw-read",
        "cell-L-ODBL-fa_outbox-derived-read",
        "cell-L-SUP-agent_context-derived-read",
        "cell-L-INT-public_release-derived-read",
        "cell-L-BAN-log-derived-ingest",
        "cell-PII-fa_outbox-raw-ingest",
        "cell-RiderBound-upstream_patch-raw-read",
        "firewall-arm-a-summary",
    ] {
        assert!(
            log.contains(&format!("\"step\":\"{id}\"")),
            "{id} missing from {}",
            outcome.log_path
        );
    }
    for code in [212, 213, 253, 254, 255, 256, 257, 258, 259, 260, 265] {
        assert!(
            log.contains(&format!("FDCARE-REF-{code}")),
            "refusal {code} missing from {}",
            outcome.log_path
        );
    }

    let replay = replay_named(&root, "firewall-arm-a", &opts).expect("replay e2e:firewall-arm-a");
    assert!(
        replay.matched,
        "e2e:firewall-arm-a replay must be byte-identical; log={}",
        outcome.log_path
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);
}
