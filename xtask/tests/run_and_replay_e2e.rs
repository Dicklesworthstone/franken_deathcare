//! Runs each registered e2e script that has no test file of its own, then replays it.
//!
//! `xtask e2e --all` runs these too, but only once each, so a script whose log changes from run to
//! run would pass there.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use xtask::e2e::{RunOptions, find_script, replay_named, run_named};

fn run_and_replay(name: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives under the repository root");
    let opts = RunOptions {
        xtask_bin: Some(PathBuf::from(env!("CARGO_BIN_EXE_xtask"))),
        ..RunOptions::standard()
    };
    let script = find_script(name).expect("registered");
    assert_eq!(
        script.expected_failed_steps, 0,
        "e2e:{name} plans no failures"
    );

    let first = run_named(root, name, &opts).unwrap_or_else(|e| panic!("e2e:{name}: {e}"));
    assert_eq!(
        first.summary.failed, 0,
        "e2e:{name} failed (log: {}): {:?}",
        first.log_path, first.summary.failed_assertions
    );
    assert_eq!(first.summary.passed, script.steps.len());

    let replay =
        replay_named(root, name, &opts).unwrap_or_else(|e| panic!("replay of e2e:{name}: {e}"));
    assert!(
        replay.matched,
        "e2e:{name} must replay to the same log (log: {})",
        first.log_path
    );
    assert_eq!(first.summary.log_digest, replay.replayed_digest);
}

#[test]
fn demand_source_selection_replays_byte_identically() {
    run_and_replay("demand-source-selection");
}

#[test]
fn scope_status_replays_byte_identically() {
    run_and_replay("scope-status");
}

#[test]
fn thc_internal_terms_replays_byte_identically() {
    run_and_replay("thc-internal-terms");
}

#[test]
fn workspace_checks_replay_byte_identically() {
    run_and_replay("workspace-checks");
}
