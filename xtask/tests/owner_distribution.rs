//! Private site packaging and the ODR-07 refusal must both replay through FMT-E2E-LOG-1.
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::Command;
use xtask::e2e::{JsonValue, StepResult, parse_test_log, zero_timing_fields};

#[test]
fn owner_build_and_blocked_release_replay_identically() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let inputs = [
        ("/company_sha256", "web/wasm/pkg/company.wasm"),
        ("/cli_sha256", "web/wasm/pkg/fdcare.wasm"),
        ("/engine_sha256", "web/wasm/pkg/engine.wasm"),
        ("/works_sha256", "web/works/pkg/works.wasm"),
    ]
    .map(|(key, path)| {
        let bytes = std::fs::read(repo.join(path)).unwrap();
        (key, path, xtask::workspace::sha256_hex(&bytes))
    });
    let logs = repo.join("target/test-logs").join(format!(
        "owner-distribution-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let run = |replay: bool| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
        cmd.current_dir(repo).arg("e2e");
        if replay {
            cmd.arg("--replay");
        }
        let out = cmd
            .args(["owner-distribution", "--log-dir"])
            .arg(&logs)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let raw = std::fs::read_to_string(logs.join("owner-distribution.jsonl")).unwrap();
        let (steps, summary) = parse_test_log(&raw).unwrap();
        assert_eq!((summary.passed, summary.failed), (2, 0));
        let [release, package] = steps.as_slice() else {
            panic!("both checks required");
        };
        assert_eq!(release.exit_code, 7);
        assert_eq!(release.refusal_code.as_deref(), Some("FDCARE-REF-259"));
        assert_eq!(
            release.refusal_fix.as_deref(),
            Some("Keep internal (ODR-07: internal through M4)")
        );
        assert_eq!(package.exit_code, 0);
        assert_eq!(package.refusal_code, None);
        for (step, path, expected) in [
            (release, "/misplaced_targets_rejected", JsonValue::Int(3)),
            (package, "/ledger_records", JsonValue::Int(72)),
            (package, "/downloads_checked", JsonValue::Int(6)),
            (package, "/changed_json_rejected", JsonValue::Int(5)),
            (
                package,
                "/downloads/twin.bin",
                JsonValue::str("8c6ac5d5ef7f8bc9b475237b82e127be3238cd4bdbe966b5a7ff3b81327184c3"),
            ),
        ] {
            assert!(
                step.assertions.iter().any(|a| {
                    a.expect == a.observed
                        && a.observed.as_object().is_some_and(|o| {
                            o.get("json_path").and_then(JsonValue::as_str) == Some(path)
                                && o.get("value") == Some(&expected)
                        })
                }),
                "missing owner check for {path}"
            );
        }
        for (key, file, sha) in &inputs {
            assert!(package.evidence_paths.iter().any(|path| path == *file));
            assert!(!release.evidence_paths.iter().any(|path| path == *file));
            assert!(package.assertions.iter().any(|a| {
                a.expect == a.observed
                    && a.observed.as_object().is_some_and(|o| {
                        o.get("json_path").and_then(JsonValue::as_str) == Some(*key)
                            && o.get("value").and_then(JsonValue::as_str) == Some(sha.as_str())
                    })
            }));
        }
        assert!(package.assertions.iter().any(|a| {
            a.expect == a.observed
                && a.observed.as_object().is_some_and(|o| {
                    o.get("json_path").and_then(JsonValue::as_str) == Some("/replay_output")
                        && o.get("value").and_then(JsonValue::as_str).is_some_and(|s| {
                            s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
                        })
                })
        }));
        for (step, flag) in [(release, "--refusal"), (package, "--package")] {
            assert_eq!(step.command, ["xtask", "owner-distribution", flag]);
            assert_eq!(step.world_id, "sim-owner-distribution-001");
            assert_eq!(step.seed, 183);
            assert_eq!(step.result, StepResult::Pass);
            assert!(step.evidence_paths.contains(&format!("{}.json", step.step)));
            for file in [
                "web/src/build.ts",
                "web/src/distribution.ts",
                "web/src/site-package.ts",
                "web/src/verify-distribution.ts",
                "web/src/client/practice.ts",
                "web/src/client/wasi.ts",
            ] {
                assert!(step.evidence_paths.iter().any(|path| path == file));
            }
            assert!(
                step.evidence_paths
                    .iter()
                    .any(|p| p == "registries/distribution_targets.toml")
            );
            assert!(step.assertions.len() >= 12 && step.assertions.iter().all(|a| a.ok));
        }
        zero_timing_fields(&raw).unwrap()
    };
    assert_eq!(run(false), run(true));
}
