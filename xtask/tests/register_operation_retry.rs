//! End-to-end loss of an acknowledgement from a real filesystem-backed Sim ledger.
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::Command;
use xtask::e2e::{StepResult, parse_test_log, registered_script_names, zero_timing_fields};

const NAME: &str = "register-operation-retry";

#[test]
fn the_same_operation_has_one_stable_decision_after_a_cold_retry() {
    assert!(registered_script_names().iter().any(|s| s == NAME));
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let base = repo.join("target/test-logs").join(format!(
        "retry-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let run = |pass: &str, replay: bool| {
        let dir = base.join(pass);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
        cmd.current_dir(repo).arg("e2e");
        if replay {
            cmd.arg("--replay");
        }
        let out = cmd.args([NAME, "--log-dir"]).arg(&dir).output().unwrap();
        assert!(
            out.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let raw = std::fs::read_to_string(dir.join(format!("{NAME}.jsonl"))).unwrap();
        let (steps, summary) = parse_test_log(&raw).unwrap();
        assert_eq!((summary.passed, summary.failed), (1, 0));
        let [step] = steps.as_slice() else {
            panic!("one complete retry scenario required");
        };
        assert_eq!(
            (step.seed, step.exit_code, &step.result),
            (190, 0, &StepResult::Pass)
        );
        assert!(
            step.evidence_paths
                .iter()
                .any(|p| p == "register-retry/result.json")
        );
        assert!(step.assertions.len() >= 16 && step.assertions.iter().all(|a| a.ok));
        if replay {
            assert!(String::from_utf8_lossy(&out.stdout).contains(&summary.log_digest));
        }
        zero_timing_fields(&raw).unwrap()
    };
    let first = run("first", false);
    assert_eq!(first, run("independent", false));
    assert_eq!(first, run("first", true));
}
