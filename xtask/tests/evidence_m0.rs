//! Native, offline M0 evidence checks through the same harness used for handoff.
#![forbid(unsafe_code)]
use std::{fs, path::Path, process::Command};
use xtask::e2e::parse_test_log;

fn run(name: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let invoke = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    };
    let path = root.join(format!("target/test-logs/{name}.jsonl"));
    invoke(&["e2e", name]);
    let (steps, summary) = parse_test_log(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(summary.test, format!("e2e:{name}"));
    assert_eq!(summary.failed, 0);
    assert_eq!(summary.passed, steps.len());
    if name == "gate-bound-precision" {
        assert_eq!(summary.seed, 111);
        assert_eq!(steps.len(), 7);
        for step in steps.iter().skip(1) {
            assert!(
                step.evidence_paths
                    .iter()
                    .any(|s| s.ends_with("/evidence/M0.toml"))
            );
            assert!(step.assertions.iter().all(|a| a.ok));
        }
    }
    if name == "m0-evidence-claims" {
        assert_eq!(steps.len(), 8);
        assert_eq!(summary.seed, 106);
        for (step, code) in [
            ("neg-235-region-source-byte", 235),
            ("neg-232-gate-record-withheld", 232),
            ("neg-490-banned-criterion-wording", 490),
        ] {
            let observed = steps.iter().find(|s| s.step == step).unwrap();
            assert_eq!(observed.refusal_code, Some(format!("FDCARE-REF-{code}")));
        }
    }
    invoke(&["e2e", "--replay", name]);
    let (_, again) = parse_test_log(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(summary.log_digest, again.log_digest);
}

#[test]
fn both_bundle_readers_reject_tampering_and_replay() {
    run("m0-evidence-claims");
}

#[test]
fn gate_bound_precision_runs_both_evidence_paths_and_replays() {
    run("gate-bound-precision");
}
