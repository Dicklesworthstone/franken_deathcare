//! Reproducibility qualification needs the real binary and an eligible build host.
#![forbid(unsafe_code)]
use std::{fs, path::Path, process::Command};
use xtask::e2e::{StepResult, parse_test_log};

#[test]
fn eligible_host_reproduces_binary_and_crossing_and_replays_input_mutations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let path = root.join("target/test-logs/ingest-readmission.jsonl");
    let invoke = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        parse_test_log(&fs::read_to_string(&path).unwrap()).unwrap()
    };
    let (steps, first) = invoke(&["e2e", "ingest-readmission"]);
    assert_eq!(first.test, "e2e:ingest-readmission");
    assert_eq!((first.seed, first.passed, first.failed), (108, 7, 0));
    assert_eq!(steps.len(), 7);
    for step in &steps {
        assert_eq!(step.result, StepResult::Pass);
        assert!(!step.evidence_paths.is_empty());
        assert!(!step.assertions.is_empty() && step.assertions.iter().all(|a| a.ok));
        if matches!(
            step.step.as_str(),
            "ingest-inputs" | "live-repo-ingest-airlock"
        ) {
            assert_eq!(step.exit_code, 0);
            assert!(step.refusal_code.is_none());
        } else {
            assert_eq!(step.exit_code, 8);
            assert_eq!(step.refusal_code.as_deref(), Some("FDCARE-REF-514"));
        }
    }
    let (_, replay) = invoke(&["e2e", "--replay", "ingest-readmission"]);
    assert_eq!(first.log_digest, replay.log_digest);
}
