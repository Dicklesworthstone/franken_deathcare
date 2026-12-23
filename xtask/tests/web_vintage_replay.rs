//! Exercise the real browser revision kernel and the serialized historical comparison.
#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::process::Command;
use xtask::e2e::{JsonValue, StepResult, parse_test_log, zero_timing_fields};

#[test]
fn retained_mortality_weeks_replay_with_only_timing_normalized() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let logs = root.join("target/test-logs").join(format!(
        "web-vintage-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let run = |replay: bool| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
        cmd.current_dir(root).arg("e2e");
        if replay {
            cmd.arg("--replay");
        }
        let out = cmd
            .args(["web-vintage-replay", "--log-dir"])
            .arg(&logs)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let raw = fs::read_to_string(logs.join("web-vintage-replay.jsonl")).unwrap();
        let (steps, summary) = parse_test_log(&raw).unwrap();
        assert_eq!((summary.passed, summary.failed), (1, 0));
        let [step] = steps.as_slice() else {
            panic!("expected one historical replay")
        };
        assert_eq!(step.command, ["xtask", "web-vintage-replay"]);
        assert_eq!(step.step, "historical-national-revisions");
        assert_eq!(step.world_id, "sim-web-vintage-001");
        assert_eq!(step.seed, 187);
        assert_eq!(step.result, StepResult::Pass);
        assert_eq!(step.exit_code, 0);
        assert!(step.refusal_code.is_none() && step.refusal_fix.is_none());
        for path in [
            "web-vintage-replay.json",
            "web/data/deaths.json",
            "web/wasm/pkg/engine.wasm",
        ] {
            assert!(step.evidence_paths.iter().any(|p| p == path));
        }
        assert!(step.assertions.iter().all(|a| a.ok));
        for (path, expected) in [
            ("/role", JsonValue::str("browser-replay")),
            ("/matched", JsonValue::Int(60)),
            ("/slider_matched", JsonValue::Int(48)),
            ("/no_report", JsonValue::Int(72)),
            ("/model_ppm", JsonValue::Int(68_342)),
            ("/carry_ppm", JsonValue::Int(51_751)),
        ] {
            assert!(
                step.assertions.iter().any(|a| {
                    a.observed == a.expect
                        && a.observed.as_object().is_some_and(|o| {
                            o.get("json_path").and_then(JsonValue::as_str) == Some(path)
                                && o.get("value") == Some(&expected)
                        })
                }),
                "missing historical evidence for {path}"
            );
        }
        zero_timing_fields(&raw).unwrap()
    };
    assert_eq!(run(false), run(true));
}
