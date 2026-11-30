//! End-to-end verification tests for `e2e:scalar-goldens` (`target/test-logs/scalar-goldens.jsonl`)
//! and `gate_records/GATE-SCALAR-01.toml` (`BD-220`, `GATE-SCALAR-01`, `OPEN-DET-2`).

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::log::parse_json;
use xtask::e2e::{RunOptions, replay_named, run_named};
use xtask::scalar::execute_check_scalar_subcommand;
use xtask::workspace::close_reason_lint;

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
}

#[test]
fn scalar_goldens_e2e_passes_replays_byte_identically_and_verifies_gate_record() {
    let root = repo_root();

    // 1. Direct CLI smoke check (`xtask check-scalar --json`).
    let (code, out, err) = execute_check_scalar_subcommand(&["--json".to_owned()], &root);
    assert_eq!(code, 0, "check-scalar --json failed: out={out} err={err}");
    let parsed = parse_json(out.trim()).expect("parse check-scalar json");
    let obj = parsed.as_object().expect("json object");
    assert_eq!(obj.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        obj.get("two_isa_equal").and_then(|v| v.as_bool()),
        Some(true)
    );
    assert_eq!(
        obj.get("one_isa_selected").and_then(|v| v.as_str()),
        Some("DeterministicPerIsa")
    );
    assert_eq!(
        obj.get("two_isa_selected").and_then(|v| v.as_str()),
        Some("BitwisePortable")
    );
    assert_eq!(
        obj.get("nan_bound_safe").and_then(|v| v.as_bool()),
        Some(true)
    );
    assert_eq!(
        obj.get("fuzz_cap_breaches").and_then(|v| v.as_i128()),
        Some(0)
    );

    // 2. Run registered `e2e:scalar-goldens` through the shared harness, writing canonical
    //    `target/test-logs/scalar-goldens.jsonl`.
    let opts = RunOptions::standard();
    let outcome = run_named(&root, "scalar-goldens", &opts).expect("run e2e:scalar-goldens");
    assert_eq!(
        outcome.effective_exit_code, 0,
        "e2e:scalar-goldens failed; log={} detail={:?}",
        outcome.log_path, outcome.failure_message
    );
    assert_eq!(outcome.summary.steps, 11);
    assert_eq!(outcome.summary.passed, 11);
    assert_eq!(outcome.summary.failed, 0);
    assert_eq!(outcome.log_path, "target/test-logs/scalar-goldens.jsonl");
    assert!(outcome.full_log_path.is_file());

    // 3. Deterministic replay yields byte-identical timing-zeroed log and matching digest.
    let replay = replay_named(&root, "scalar-goldens", &opts).expect("replay e2e:scalar-goldens");
    assert!(
        replay.matched,
        "e2e:scalar-goldens replay must be byte-identical"
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);

    // 4. Verify gate_records/GATE-SCALAR-01.toml exists, carries ADR-LEDGER-10 fields, and passes close-reason-lint.
    let gate_path = root.join("gate_records/GATE-SCALAR-01.toml");
    let gate_toml = std::fs::read_to_string(&gate_path).expect("read GATE-SCALAR-01.toml");
    for required in [
        "id = \"GATE-SCALAR-01\"",
        "outcome = \"Passed\"",
        "log_path = \"target/test-logs/scalar-goldens.jsonl\"",
        "aarch64-darwin",
        "x86_64-linux",
        "DeterministicPerIsa",
        "BitwisePortable",
        "ADR-LEDGER-10",
    ] {
        assert!(
            gate_toml.contains(required),
            "GATE-SCALAR-01.toml missing `{required}`"
        );
    }
    close_reason_lint(
        "GATE-SCALAR-01 passed on aarch64-darwin and x86_64-linux; gate_records/GATE-SCALAR-01.toml; target/test-logs/scalar-goldens.jsonl",
    )
    .expect("close-reason-lint must accept GATE-SCALAR-01 close reason");
}
