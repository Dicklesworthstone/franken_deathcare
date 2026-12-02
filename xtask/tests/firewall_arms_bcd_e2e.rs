//! `e2e:firewall-arms-bcd` (BD-223, GATE-DATA-01 arms B, C and D, §32.9) through the shared xtask
//! e2e harness: one step per label-class cell (384), drop-one mutant (47) and lineage fixture (9)
//! via the real `xtask verify-firewall` binary entries, then the three arm summaries; the harness
//! log is `target/test-logs/firewall-arms-bcd.jsonl`.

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
fn firewall_arms_bcd_e2e_384_cells_47_mutants_9_fixtures_and_replays() {
    let root = repo_root();
    let opts = RunOptions::standard();
    let outcome = run_named(&root, "firewall-arms-bcd", &opts).expect("run e2e:firewall-arms-bcd");
    assert_eq!(
        outcome.effective_exit_code, 0,
        "e2e:firewall-arms-bcd failed; log={} detail={:?}",
        outcome.log_path, outcome.failure_message
    );
    let steps = 384 + 47 + 9 + 3;
    assert_eq!(outcome.summary.steps, steps, "cells + mutants + fixtures + 3 summaries");
    assert_eq!(outcome.summary.passed, steps);
    assert_eq!(outcome.summary.failed, 0);
    assert_eq!(outcome.log_path, "target/test-logs/firewall-arms-bcd.jsonl");

    let log = fs::read_to_string(&outcome.full_log_path).expect("read firewall-arms-bcd.jsonl");
    for id in [
        "cell-R-01-mcp_payload-raw-read",
        "cell-R-04-fixture-raw-read",
        "cell-R-11-agent_context-derived-read",
        "cell-R-12-public_release-derived-read",
        "mutant-R-11-tenants",
        "mutant-R-11-sensitivity",
        "mutant-R-12-obligation:ShareAlike",
        "mutant-R-10-terms",
        "fixture-osm-subtracted-core-layer",
        "fixture-derivative-public-map-with-bundle",
        "fixture-overture-unrecognized-theme-release",
        "firewall-arm-b-summary",
        "firewall-arm-c-summary",
        "firewall-arm-d-summary",
    ] {
        assert!(
            log.contains(&format!("\"step\":\"{id}\"")),
            "{id} missing from {}",
            outcome.log_path
        );
    }
    // Arm C's two INV-DATA-9 codes and arm D's lineage, bundle and terms refusals all appear.
    for code in [214, 265, 266, 267, 260] {
        assert!(
            log.contains(&format!("FDCARE-REF-{code}")),
            "refusal {code} missing from {}",
            outcome.log_path
        );
    }

    let replay =
        replay_named(&root, "firewall-arms-bcd", &opts).expect("replay e2e:firewall-arms-bcd");
    assert!(
        replay.matched,
        "e2e:firewall-arms-bcd replay must be byte-identical; log={}",
        outcome.log_path
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);
}
