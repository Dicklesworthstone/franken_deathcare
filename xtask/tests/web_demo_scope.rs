//! Exercise the built site and the two independent proximity editions through the shared harness.
#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::process::Command;
use xtask::e2e::{JsonValue, StepResult, parse_test_log, zero_timing_fields};

#[test]
fn web_demo_scope_replays_the_real_shift_and_checks_the_tract_cut() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let logs = root.join("target/test-logs").join(format!(
        "web-scope-{}-{}",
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
            .args(["web-demo-scope", "--log-dir"])
            .arg(&logs)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let raw = fs::read_to_string(logs.join("web-demo-scope.jsonl")).unwrap();
        let (steps, summary) = parse_test_log(&raw).unwrap();
        assert_eq!((summary.passed, summary.failed), (1, 0));
        let [step] = steps.as_slice() else {
            panic!("expected a single private demo step")
        };
        assert_eq!(step.command, ["xtask", "web-demo-scope"]);
        assert_eq!(step.step, "practice-and-proximity");
        assert_eq!(step.world_id, "sim-web-scope-001");
        assert_eq!(step.seed, 188);
        assert_eq!(step.result, StepResult::Pass);
        assert_eq!(step.exit_code, 0);
        assert!(step.refusal_code.is_none() && step.refusal_fix.is_none());
        for path in [
            "web-demo-scope.json",
            "web/data/twin.bin",
            "web/data/counties.json",
            "web/data/deaths.json",
            "web/src/figures/county.ts",
            "web/src/figures/_counties.ts",
            "web/data/twin-check.json",
            "web/data/twin.json",
            "scripts/US_ATLAS.md",
            "web/wasm/pkg/company.wasm",
            "web/wasm/pkg/fdcare.wasm",
            "web/wasm/pkg/engine.wasm",
        ] {
            assert!(step.evidence_paths.iter().any(|p| p == path));
        }
        assert!(step.assertions.iter().all(|a| a.ok));
        for (path, expected) in [
            ("/role", JsonValue::str("owner-local-sim")),
            ("/records", JsonValue::Int(72)),
            ("/county_count", JsonValue::Int(3144)),
            ("/kalawao_bays", JsonValue::Int(0)),
            ("/mcpherson_bays", JsonValue::Int(1)),
            ("/bristol_bays", JsonValue::Int(4)),
            ("/rankin_pooled", JsonValue::Int(16)),
            ("/full_refusal", JsonValue::Int(123)),
            ("/repeat_release_refusal", JsonValue::Int(120)),
            (
                "/occupied",
                JsonValue::Array(vec![
                    JsonValue::Int(3),
                    JsonValue::Int(2),
                    JsonValue::Int(3),
                ]),
            ),
            ("/reset_verified", JsonValue::Bool(true)),
            ("/independent_views", JsonValue::Bool(true)),
            ("/tract_outside", JsonValue::Int(73_364_433)),
            ("/flow", JsonValue::Int(8_134_704)),
            ("/cut", JsonValue::Int(8_134_704)),
            ("/study_outside", JsonValue::Int(73_381_892)),
            ("/study_flow", JsonValue::Int(8_358_588)),
        ] {
            assert!(
                step.assertions.iter().any(|a| {
                    a.observed == a.expect
                        && a.observed.as_object().is_some_and(|o| {
                            o.get("json_path").and_then(JsonValue::as_str) == Some(path)
                                && o.get("value") == Some(&expected)
                        })
                }),
                "missing private demo evidence for {path}"
            );
        }
        zero_timing_fields(&raw).unwrap()
    };
    assert_eq!(run(false), run(true));
}
