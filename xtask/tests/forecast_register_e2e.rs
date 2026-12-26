//! End-to-end integration test for `e2e:forecast-register` (`BD-061`, `221`, `222`, `226`, `228`,
//! `234`, `246`).

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{
    RunOptions, RunOutcome, find_script, registered_script_names, replay_named, run_named,
};
use xtask::verb_behavior::dispatches;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

// The trace is outside the replay log. It lets us distinguish two genuine
// registrations from a cached report that happens to repeat the same counts.
fn lane_and_ledger_digests(run: &RunOutcome) -> (String, String) {
    let (step, trace) = run
        .steps
        .iter()
        .zip(&run.traces)
        .find(|(step, _)| step.step == "forecast-register-lanes")
        .expect("lane coverage was exercised");
    assert_eq!(step.exit_code, 4);
    let calls = dispatches(trace, true, &step.step).expect("live lane trace");
    let [
        first,
        ledger,
        linked_ledger,
        later_ledger,
        due,
        linked_due,
        later_due,
        last,
    ] = calls.as_slice()
    else {
        panic!(
            "missing lane, direct, linked or later reads in {} calls",
            calls.len()
        );
    };
    for lane in [first, last] {
        assert_eq!(lane.verb, "forecast lanes");
        assert_eq!(lane.exit, 4);
        assert_eq!(lane.answer, first.answer);
    }
    for (verb, direct, linked, later) in [
        ("forecast ledger", ledger, linked_ledger, later_ledger),
        ("forecast due", due, linked_due, later_due),
    ] {
        assert_ne!(
            direct.input, linked.input,
            "follow the actual {verb} cursor"
        );
        assert_eq!(direct.input, later.input);
        for call in [direct, linked, later] {
            assert_eq!(call.verb, verb);
            assert_eq!(call.exit, 0);
            assert!(call.answer.is_some());
            assert_eq!(call.answer, direct.answer);
        }
    }
    (
        first.answer.clone().expect("lane data"),
        ledger.answer.clone().expect("ledger data"),
    )
}

#[test]
fn e2e_forecast_register_runs_through_shared_harness_and_replays_byte_identically() {
    assert!(
        registered_script_names()
            .iter()
            .any(|n| n == "forecast-register"),
        "forecast-register must be registered"
    );
    let steps = find_script("e2e:forecast-register")
        .expect("registered")
        .steps
        .len();
    let root = repo_root();
    let opts = RunOptions::default();

    let first = run_named(&root, "forecast-register", &opts)
        .unwrap_or_else(|e| panic!("e2e:forecast-register run failed: {e}"));
    let log_path = first.log_path.clone();
    assert_eq!(
        first.summary.failed, 0,
        "e2e:forecast-register had failed steps (log: {log_path}): {:?}",
        first.summary.failed_assertions
    );
    assert_eq!(first.summary.passed, steps);
    assert!(root.join(&log_path).is_file());

    let replay = replay_named(&root, "forecast-register", &opts)
        .unwrap_or_else(|e| panic!("e2e:forecast-register replay failed (log: {log_path}): {e}"));
    assert_eq!(
        replay.outcome.summary.failed, 0,
        "{:?}",
        replay.outcome.failure_message
    );
    let (lanes, ledger) = lane_and_ledger_digests(&first);
    let (replayed_lanes, replayed_ledger) = lane_and_ledger_digests(&replay.outcome);
    assert_ne!(
        ledger, replayed_ledger,
        "expected independently timed live registrations"
    );
    assert_eq!(lanes, replayed_lanes, "the complete lane data must replay");
    assert_eq!(first.steps.len(), replay.outcome.steps.len());
    for (before, after) in first.steps.iter().zip(&replay.outcome.steps) {
        assert_eq!(
            before.with_zeroed_timing(),
            after.with_zeroed_timing(),
            "changed step {}",
            before.step
        );
    }
    assert!(
        replay.matched,
        "e2e:forecast-register replay must be byte-identical"
    );
    assert_eq!(first.summary.log_digest, replay.replayed_digest);
}
