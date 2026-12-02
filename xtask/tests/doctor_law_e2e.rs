//! BD-047 real CLI composition and deterministic replay through the shared JSONL harness.

use std::fs;
use std::path::{Path, PathBuf};

use xtask::e2e::log::{StepResult, parse_test_log};
use xtask::e2e::script::{doctor_law_e2e_script, registered_script_names};
use xtask::e2e::{RunOptions, replay_named, run_named};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn doctor_law_composes_real_cli_captures_and_replays_identically() {
    let root = repo_root();
    let options = RunOptions {
        xtask_bin: Some(PathBuf::from(env!("CARGO_BIN_EXE_xtask"))),
        ..RunOptions::standard()
    };
    let outcome = run_named(&root, "doctor-law", &options).expect("run e2e:doctor-law");
    assert_eq!(
        outcome.effective_exit_code, 0,
        "log={} detail={:?}",
        outcome.log_path, outcome.failure_message
    );
    assert_eq!((outcome.summary.steps, outcome.summary.failed), (10, 0));
    assert_eq!(outcome.log_path, "target/test-logs/doctor-law.jsonl");
    let text = fs::read_to_string(&outcome.full_log_path).unwrap();
    let (steps, summary) = parse_test_log(&text).unwrap();
    assert_eq!(summary.test, "e2e:doctor-law");
    for step in &steps {
        assert_eq!(
            step.result,
            StepResult::Pass,
            "{} in {}",
            step.step,
            outcome.log_path
        );
        assert_eq!(step.envelope_digest.len(), 64);
        assert!(!step.assertions.is_empty());
    }
    assert_eq!(steps[1].exit_code, 4);
    assert_eq!(steps[3].exit_code, 4);
    assert_eq!(steps[5].exit_code, 4);
    assert_eq!(steps[8].exit_code, 8);
    assert_eq!(steps[8].refusal_code.as_deref(), Some("FDCARE-REF-251"));
    assert!(!steps[6].evidence_paths.is_empty());
    assert!(!text.contains("synthetic tampering"));
    let replay = replay_named(&root, "doctor-law", &options).expect("replay e2e:doctor-law");
    assert!(
        replay.matched,
        "{} != {}",
        replay.original_digest, replay.replayed_digest
    );
}

#[test]
fn doctor_law_is_registered_with_real_cli_reads_between_mutations() {
    assert!(
        registered_script_names()
            .iter()
            .any(|name| name == "doctor-law")
    );
    let script = doctor_law_e2e_script();
    let phases: Vec<_> = script
        .steps
        .iter()
        .map(|step| step.argv[2].as_str())
        .collect();
    assert_eq!(
        phases,
        [
            "seed", "doctor", "change", "doctor", "restore", "doctor", "audit", "corrupt",
            "doctor", "audit"
        ]
    );
}
