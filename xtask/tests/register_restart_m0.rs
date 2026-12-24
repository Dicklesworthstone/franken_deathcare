//! Each pass drives the real harness, laboratory, WP-13 store and native CLI.
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::Command;
use xtask::e2e::{
    JsonValue, StepRecord, StepResult, parse_test_log, registered_script_names, zero_timing_fields,
};

const NAME: &str = "register-restart-m0";

fn value<'a>(step: &'a StepRecord, key: &str) -> &'a JsonValue {
    step.assertions
        .iter()
        .find_map(|a| {
            let fields = a.observed.as_object()?;
            if fields.get("json_path")?.as_str()? != key {
                return None;
            }
            assert!(a.ok);
            assert_eq!(a.expect, a.observed);
            fields.get("value")
        })
        .unwrap_or_else(|| panic!("{}: no checked {key}", step.step))
}

fn verify(raw: &str) -> String {
    let (steps, summary) = parse_test_log(raw).unwrap();
    assert_eq!((summary.passed, summary.failed), (12, 0));
    assert_eq!(steps.len(), 12);
    for marker in [
        "2026Q1-65_74-F-TRUST-private",
        "decedent_key",
        "party_key",
        "tag_digest",
        "act_ref",
        "keys.toml",
        "61616161616161616161616161616161",
    ] {
        assert!(
            !raw.contains(marker),
            "sensitive material in the replay log"
        );
    }
    let checks = [
        ("prefix", 0, 0, 16),
        ("holder", 3, 120, 16),
        ("overdue", 3, 122, 16),
        ("cohort", 7, 175, 16),
        ("match", 3, 179, 16),
        ("right", 3, 140, 16),
        ("draw", 3, 142, 16),
        ("settle", 0, 0, 29),
        ("torn", 0, 0, 16),
        ("interrupt", 8, 235, 16),
        ("republish", 0, 0, 29),
        ("final", 0, 0, 32),
    ];
    let mut inputs = std::collections::BTreeSet::new();
    for (step, (phase, exit, code, records)) in steps.iter().zip(checks) {
        assert_eq!(step.schema_version, 1);
        assert_eq!(step.test, "e2e:register-restart-m0");
        assert_eq!(step.result, StepResult::Pass);
        assert_eq!(step.step, phase);
        assert_eq!(step.world_id, "sim-register-restart-001");
        assert_eq!(step.seed, 185);
        assert_eq!(step.exit_code, exit);
        assert_eq!(step.command, ["xtask", "wp13-m0", NAME, phase]);
        assert_eq!(step.envelope_digest.len(), 64);
        assert!(
            step.evidence_paths
                .contains(&format!("wp13/restart/{phase}.json"))
        );
        assert!(step.assertions.iter().all(|a| a.ok));
        assert_eq!(value(step, "/world").as_str(), Some("sim:W-custody"));
        assert_eq!(
            value(step, "/role").as_str(),
            Some("wp13-fs+fdcare-lab+fdcare")
        );
        assert_eq!(
            value(step, "/acts").as_str(),
            Some("synthetic-sim-demonstration")
        );
        assert_eq!(
            value(step, "/last_complete_records").as_i128(),
            Some(records)
        );
        assert_eq!(value(step, "/revision"), value(&steps[0], "/revision"));
        assert_eq!(value(step, "/revision").as_str().unwrap().len(), 64);
        assert_eq!(
            value(step, "/reader_revision"),
            value(&steps[0], "/reader_revision")
        );
        assert_eq!(value(step, "/reader_revision").as_str().unwrap().len(), 64);
        let input = value(step, "/input").as_str().unwrap();
        assert_eq!(input.len(), 64);
        inputs.insert(input);
        if code != 0 {
            assert_eq!(step.refusal_code, Some(format!("FDCARE-REF-{code}")));
            assert!(
                step.refusal_fix
                    .as_deref()
                    .is_some_and(|fix| !fix.trim().is_empty())
            );
        } else {
            assert!(step.refusal_code.is_none());
        }
    }
    assert_eq!(inputs.len(), 9);
    for step in &steps[1..11] {
        assert_eq!(value(step, "/operation"), value(&steps[7], "/operation"));
    }
    for step in &steps[7..11] {
        assert_eq!(value(step, "/input"), value(&steps[7], "/input"));
    }
    assert_ne!(
        value(&steps[11], "/operation"),
        value(&steps[7], "/operation")
    );
    for (index, count) in [(0, 2), (7, 1), (10, 1), (11, 0)] {
        assert_eq!(value(&steps[index], "/deadlines").as_i128(), Some(count));
        assert_eq!(
            value(&steps[index], "/empty_cells").as_i128(),
            Some(i128::from(index == 0))
        );
    }
    assert_eq!(value(&steps[7], "/counterexamples").as_i128(), Some(2));
    assert_eq!(
        value(&steps[7], "/omitted_event_cell").as_str(),
        Some("CELL-CUST")
    );
    assert_eq!(
        value(&steps[7], "/stale_summary_cell").as_str(),
        Some("CELL-TRUST")
    );
    assert_eq!(value(&steps[9], "/reads_refused").as_i128(), Some(121));
    assert_eq!(value(&steps[10], "/republished").as_i128(), Some(4));
    assert_eq!(value(&steps[10], "/again").as_i128(), Some(0));
    assert_eq!(value(&steps[10], "/present_again").as_i128(), Some(27));
    assert_eq!(value(&steps[11], "/replayed").as_i128(), Some(32));
    assert_eq!(value(&steps[11], "/conflict").as_i128(), Some(231));
    assert_eq!(value(&steps[11], "/conflict_exit").as_i128(), Some(6));
    assert_eq!(value(&steps[11], "/balance").as_i128(), Some(126_500));
    assert_eq!(value(&steps[11], "/available").as_i128(), Some(1_500));
    assert_eq!(value(&steps[11], "/refrigerated").as_i128(), Some(2));
    assert_eq!(value(&steps[11], "/unresolved").as_str(), Some("C-1-3"));
    assert_eq!(value(&steps[11], "/holding_refusal").as_i128(), Some(122));
    assert_eq!(value(&steps[11], "/case_links").as_i128(), Some(2));
    assert_eq!(value(&steps[11], "/changed_cursor").as_i128(), Some(346));
    summary.log_digest
}

#[test]
fn register_restart_and_replay_preserve_every_non_timing_field() {
    assert!(registered_script_names().iter().any(|name| name == NAME));
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let base = repo.join("target/test-logs");
    let independent = base.join(format!(
        "restart-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let run = |dir: &Path, replay: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
        command.current_dir(repo).arg("e2e");
        if replay {
            command.arg("--replay");
        }
        command.arg(NAME);
        if dir != base {
            command.arg("--log-dir").arg(dir);
        }
        let out = command.output().unwrap();
        let path = dir.join(format!("{NAME}.jsonl"));
        let raw = std::fs::read_to_string(&path).unwrap_or_default();
        if !out.status.success() {
            if let Ok((steps, _)) = parse_test_log(&raw) {
                for step in steps
                    .iter()
                    .filter(|s| s.result != StepResult::Pass)
                    .take(1)
                {
                    eprintln!(
                        "first failed phase {}: {:?}",
                        step.step,
                        step.assertions
                            .iter()
                            .filter(|a| !a.ok)
                            .take(3)
                            .collect::<Vec<_>>()
                    );
                }
            }
            panic!(
                "{}\n{}\n{}",
                path.display(),
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let digest = verify(&raw);
        if replay {
            assert!(String::from_utf8_lossy(&out.stdout).contains(&digest));
        }
        println!("register-restart-m0 replay={replay} log_digest={digest}");
        zero_timing_fields(&raw).unwrap()
    };
    let first = run(&base, false);
    assert_eq!(first, run(&independent, false));
    assert_eq!(first, run(&base, true));
}
