//! Exercise the built site and the two independent proximity editions through the shared harness.
#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::process::Command;
use xtask::e2e::{JsonValue, StepResult, parse_test_log, zero_timing_fields};

#[test]
fn web_demo_scope_replays_the_real_shift_and_checks_the_tract_cut() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let sha = |file: &str| xtask::workspace::sha256_hex(&fs::read(root.join(file)).unwrap());
    let company = sha("web/wasm/pkg/company.wasm");
    let cli = sha("web/wasm/pkg/fdcare.wasm");
    let replay_output = match company.as_str() {
        "5ffe582b4f783f3920d121aa8f5048ecb5fb1b0612855e8728712ace6f27c771"
        | "adf1988a6ac4d83adf57aa5ca00fc3f64e17d4f50124bf0f8b112acf4940c6dc" => {
            "85cdfb3e9bc86665dcfe95c7650b2e82ae359b75631f6114f1fdaa7aa1e87c19"
        }
        "90b8e6e7ac2983d3ec68b23341847d1b9b04f0c7ee76bf8552af9d4ed9a54360"
        | "a1847202b15660609bee4f36ec99a752d967c8f97ba3819df70292a28505c4f7"
        | "79be15bea9e070d94dae59fa328374cbeca15fb1edc4bc2c754dbb241b370f89" => {
            "f3a5ff005e7d97b9bf35830deb73a36db26376eb27b087ee28c1552986f4795e"
        }
        _ => "e128c8cedf1e65419d1b28fac9b8035462b18b25b4dbdaa9444f14f377185750",
    };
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
            "web/src/chapters/money.ts",
            "web/src/client/clock.ts",
            "web/src/client/engine.ts",
            "web/src/figures/wait.ts",
            "web/src/figures/lib.ts",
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
            ("/company_sha256", JsonValue::str(company.as_str())),
            ("/cli_sha256", JsonValue::str(cli.as_str())),
            ("/replay_output", JsonValue::str(replay_output)),
            ("/county_count", JsonValue::Int(3144)),
            ("/kalawao_bays", JsonValue::Int(0)),
            ("/mcpherson_bays", JsonValue::Int(1)),
            ("/bristol_bays", JsonValue::Int(4)),
            ("/rankin_pooled", JsonValue::Int(16)),
            (
                "/wall_minutes",
                JsonValue::Array(vec![
                    JsonValue::Int(2820),
                    JsonValue::Int(2880),
                    JsonValue::Int(2940),
                    JsonValue::Int(2850),
                ]),
            ),
            (
                "/refused_starts",
                JsonValue::Array(vec![
                    JsonValue::str("NonexistentGap"),
                    JsonValue::str("AmbiguousFoldWithoutOffset"),
                ]),
            ),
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
