//! End-to-end verification for `e2e:tape-faults` (`target/test-logs/tape-faults.jsonl`,
//! `BD-037`, `GATE-TAPE-01 (f)`): the positive control, the twelve planted snapshot faults, the
//! guard-order combinations and the suite summary, run through the shared harness and replayed.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use xtask::e2e::{RunOptions, replay_named, run_named};
use xtask::tape_faults::{COMBOS, TAPE_FAULTS};

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
}

#[test]
fn tape_faults_e2e_refuses_all_twelve_with_nothing_persisted_and_replays_byte_identically() {
    let root = repo_root();
    let opts = RunOptions::standard();
    let outcome = run_named(&root, "tape-faults", &opts).expect("run e2e:tape-faults");
    assert_eq!(
        outcome.effective_exit_code, 0,
        "e2e:tape-faults failed; log={} detail={:?}",
        outcome.log_path, outcome.failure_message
    );
    let steps = 4 + TAPE_FAULTS.len() + COMBOS.len();
    assert_eq!(outcome.summary.steps, steps);
    assert_eq!(outcome.summary.passed, steps);
    assert_eq!(outcome.summary.failed, 0);
    assert_eq!(outcome.log_path, "target/test-logs/tape-faults.jsonl");
    assert!(outcome.full_log_path.is_file());

    let log = fs::read_to_string(&outcome.full_log_path).expect("read tape-faults.jsonl");
    assert!(log.contains("tape-faults-positive-control"));
    assert!(log.contains("tape-faults-control-stale-read-exit-4"));
    assert!(log.contains("tape-faults-control-stale-gate-read-refuse-234"));
    assert!(log.contains("tape-faults-summary-12-of-12"));
    for f in &TAPE_FAULTS {
        assert!(
            log.contains(&format!("tape-faults-fault-{}-{}", f.kind(), f.variant())),
            "log misses fault step {}",
            f.id
        );
    }
    for code in ["250", "251", "252", "221", "234", "226"] {
        assert!(
            log.contains(&format!("FDCARE-REF-{code}")),
            "log misses {code}"
        );
    }

    let replay = replay_named(&root, "tape-faults", &opts).expect("replay e2e:tape-faults");
    assert!(
        replay.matched,
        "e2e:tape-faults replay must be byte-identical"
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);
}
