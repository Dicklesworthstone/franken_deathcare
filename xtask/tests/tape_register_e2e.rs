//! End-to-end verification tests for `e2e:tape-register` (`target/test-logs/tape-register.jsonl`)
//! and `gate_records/GATE-TAPE-01.toml` (`BD-033`, `GATE-TAPE-01 (a), (d), (e)`).

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::log::parse_json;
use xtask::e2e::{RunOptions, replay_named, run_named};
use xtask::tape::execute_tape_register_subcommand;
use xtask::workspace::close_reason_lint;

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
}

#[test]
fn tape_register_e2e_passes_replays_byte_identically_and_verifies_gate_record() {
    let root = repo_root();

    // 1. Direct CLI smoke check (`xtask tape-register --json` and `--case status-statcan --json`).
    let (code, out, err) = execute_tape_register_subcommand(&["--json".to_owned()], &root);
    assert_eq!(code, 0, "tape-register --json failed: out={out} err={err}");
    let parsed = parse_json(out.trim()).expect("parse tape-register json");
    let obj = parsed.as_object().expect("json object");
    assert_eq!(obj.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(obj.get("week1_lanes").and_then(|v| v.as_i128()), Some(7));
    assert_eq!(
        obj.get("statcan_state").and_then(|v| v.as_str()),
        Some("Stale")
    );
    assert_eq!(
        obj.get("eligible_after_cutoff").and_then(|v| v.as_i128()),
        Some(0)
    );
    assert_eq!(
        obj.get("replay_bit_identical").and_then(|v| v.as_bool()),
        Some(true)
    );

    let (st_code, st_out, st_err) = execute_tape_register_subcommand(
        &[
            "--case".to_owned(),
            "status-statcan".to_owned(),
            "--json".to_owned(),
        ],
        &root,
    );
    assert_eq!(
        st_code, 4,
        "paused StatCan read must exit 4 (ADR-GUARD-03): out={st_out} err={st_err}"
    );

    // 2. Run registered `e2e:tape-register` through the shared harness, writing canonical
    //    `target/test-logs/tape-register.jsonl`.
    let opts = RunOptions::standard();
    let outcome = run_named(&root, "tape-register", &opts).expect("run e2e:tape-register");
    assert_eq!(
        outcome.effective_exit_code, 0,
        "e2e:tape-register failed; log={} detail={:?}",
        outcome.log_path, outcome.failure_message
    );
    assert_eq!(outcome.summary.steps, 12);
    assert_eq!(outcome.summary.passed, 12);
    assert_eq!(outcome.summary.failed, 0);
    assert_eq!(outcome.log_path, "target/test-logs/tape-register.jsonl");
    assert!(outcome.full_log_path.is_file());

    // 3. Deterministic replay yields byte-identical timing-zeroed log and matching digest.
    let replay = replay_named(&root, "tape-register", &opts).expect("replay e2e:tape-register");
    assert!(
        replay.matched,
        "e2e:tape-register replay must be byte-identical"
    );
    assert_eq!(replay.original_digest, replay.replayed_digest);

    // 4. Verify gate_records/GATE-TAPE-01.toml exists, carries ADR-LEDGER-10 fields, and passes close-reason-lint.
    let gate_path = root.join("gate_records/GATE-TAPE-01.toml");
    let gate_toml = std::fs::read_to_string(&gate_path).expect("read GATE-TAPE-01.toml");
    for required in [
        "id = \"GATE-TAPE-01\"",
        "outcome = \"Passed\"",
        "log_path = \"target/test-logs/tape-register.jsonl\"",
        "effect = \"Blocks",
        "arithmetic = \"",
        "licenses = \"",
        "ADR-LEDGER-10",
    ] {
        assert!(
            gate_toml.contains(required),
            "GATE-TAPE-01.toml missing `{required}`"
        );
    }
    close_reason_lint(
        "GATE-TAPE-01 (a)(d)(e) passed; gate_records/GATE-TAPE-01.toml; target/test-logs/tape-register.jsonl",
    )
    .expect("close-reason-lint must accept GATE-TAPE-01 close reason");
}
