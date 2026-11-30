//! End-to-end verification suite `e2e:lab-b` for `GATE-AS-RUN-01 (b)` (`BD-016`).
//!
//! Exercises:
//! 1. Assertion 5 source audit (zero `catch_unwind` around `Cx` or any `asupersync` value).
//! 2. `e2e:lab-b` smoke batch across `seeds 0..=99` (`100/100` pass across all five mandatory
//!    scenarios — normal, cancel_during_run, panic_during_run, cancel_during_close,
//!    outliving_child_task — with 20 seeds per scenario; full 1,000-seed certification `0..=999`
//!    runs via `xtask lab-run --suite b --seeds 0..999` and is recorded in
//!    `gate_records/GATE-AS-RUN-01.toml`), writing structured non-PII JSONL to
//!    `target/test-logs/lab-b.jsonl`.
//! 3. Cancelled runs produce zero scoreable output and record an `AttemptLogEntry`.
//! 4. Deterministic repeatability check (`seed 0`, `seed 42` golden identity digest, `seed 99`).
//! 5. All five planted bugs (`drain-only-close`, `stray-child`, `early-close-return`,
//!    `trace-fingerprint-identity`, `task-per-event`), proving each is killed with seed + replay
//!    command reported.
//! 6. Compiled `fdcare-lab` binary execution on `--suite b --seeds 0..9 --json`.
//! 7. Real `UnixStream::pair()` `FMT-SEALER-1` `Episode::Open` / `Episode::Close` wire framing.
//! 8. `gate_records/GATE-AS-RUN-01.toml` `[gate]` and `[b]` verification with verbatim 12 oracles.

#![forbid(unsafe_code)]

use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_runtime::guards::NoopRuntimeTraceSink;
use fdcare_runtime::lab::FED_ORACLE_NAMES;
use fdcare_runtime::lab_a1::verify_no_catch_unwind_around_asupersync;
use fdcare_runtime::lab_b::{
    B_DES_EVENTS_PER_EPISODE, GOLDEN_IDENTITY_DIGEST_SEED_42, GOLDEN_IDENTITY_SEED, LabBPlantedBug,
    LabBScenario, SealerEpisodeBoundary, SealerEpisodeReply, SealerEpisodeRequest,
    decode_sealer_episode_reply_frame, encode_sealer_episode_request_frame, run_b_batch,
    run_b_seed, run_b_seed_with_bug,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

#[test]
fn e2e_lab_b_smoke_all_five_scenarios_and_five_planted_bugs() {
    let root = repo_root();
    let log_path = root.join("target").join("test-logs").join("lab-b.jsonl");
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create target/test-logs directory");
    }
    let log_display = log_path.display().to_string();

    // Zero user `catch_unwind` around `Cx` or any `asupersync` value across lab harness sources.
    verify_no_catch_unwind_around_asupersync(&root)
        .unwrap_or_else(|e| panic!("catch_unwind audit failed (log: {log_display}): {e}"));

    let mut sink = NoopRuntimeTraceSink;

    // 1. `e2e:lab-b` smoke batch across `seeds 0..=99` (100 seeds, 20 per scenario).
    let batch = run_b_batch(0, 99, &mut sink)
        .unwrap_or_else(|e| panic!("lab-b batch 0..=99 errored (log: {log_display}): {e}"));

    // 2. Execute all five planted bugs so their JSONL failure records are captured too.
    let mut planted_reports = Vec::with_capacity(LabBPlantedBug::ALL.len());
    for (idx, bug) in LabBPlantedBug::ALL.iter().enumerate() {
        let rep = run_b_seed_with_bug(1_100 + idx as u64, *bug, &mut sink).unwrap_or_else(|e| {
            panic!(
                "planted bug {} errored unexpectedly (log: {log_display}): {e}",
                bug.as_str()
            )
        });
        planted_reports.push((*bug, rep));
    }

    // Write structured non-PII JSONL log BEFORE asserting so any failure leaves a log on disk.
    let mut full_log = batch.to_jsonl();
    for (_, rep) in &planted_reports {
        full_log.push('\n');
        full_log.push_str(&rep.to_jsonl());
    }
    full_log.push('\n');
    fs::write(&log_path, &full_log).unwrap_or_else(|e| panic!("failed writing {log_display}: {e}"));

    if !batch.all_passed() {
        let first = batch
            .reports
            .iter()
            .find(|r| !r.passed)
            .expect("failed batch must have failing seed");
        panic!(
            "GATE-AS-RUN-01 (b) failed at seed {} ({:?}); log: {log_display}; replay: {}",
            first.seed, first.failure_reason, first.replay_cmd
        );
    }

    assert_eq!(batch.total_seeds, 100, "expected 100 smoke seeds (0..=99)");
    assert_eq!(batch.passed_seeds, 100, "all 100 smoke seeds must pass");
    assert_eq!(batch.failed_seeds, 0, "zero failures allowed");
    assert!(
        batch.all_five_scenarios_covered(),
        "all 5 EpisodeRegion scenarios must run in 0..=99 (log: {log_display})"
    );
    for scenario in LabBScenario::ALL {
        assert_eq!(
            batch.scenario_counts.get(scenario.as_str()).copied(),
            Some(20),
            "expected 20 seeds for scenario {} across 0..=99 (log: {log_display})",
            scenario.as_str()
        );
    }

    // Verify every interrupted seed produced zero scoreable output + an attempt-log entry,
    // and every seed had spawn_count == 1, batch_spawn_count == 1, quiescent == true, and
    // premature close refused 518.
    for rep in &batch.reports {
        assert!(
            rep.quiescent,
            "seed {} not quiescent (log: {log_display})",
            rep.seed
        );
        assert_eq!(rep.spawn_count, 1, "seed {} spawn_count != 1", rep.seed);
        assert_eq!(
            rep.batch_spawn_count, 1,
            "seed {} batch_spawn_count != 1",
            rep.seed
        );
        assert!(rep.premature_close_refused_518);
        assert!(rep.explicit_handles_verified);
        if rep.scenario.is_interrupted() {
            assert!(
                rep.scoreable_output.is_none(),
                "interrupted seed {} ({}) emitted scoreable output (log: {log_display})",
                rep.seed,
                rep.scenario.as_str()
            );
            assert_eq!(
                rep.attempt_log.len(),
                1,
                "interrupted seed {} ({}) missing attempt-log entry (log: {log_display})",
                rep.seed,
                rep.scenario.as_str()
            );
        } else {
            assert!(rep.scoreable_output.is_some());
            assert!(rep.attempt_log.is_empty());
        }
    }

    // 3. Determinism & golden identity spot check (`seed 0`, `seed 42`, `seed 99`).
    for check_seed in [0_u64, GOLDEN_IDENTITY_SEED, 99_u64] {
        let rerun = run_b_seed(check_seed, &mut sink).expect("determinism rerun");
        let original = &batch.reports[check_seed as usize];
        assert_eq!(
            rerun.identity_digest, original.identity_digest,
            "seed {check_seed} identity_digest must be repeatable (log: {log_display})"
        );
        assert_eq!(
            rerun.trace_digest, original.trace_digest,
            "seed {check_seed} trace_digest must be repeatable (log: {log_display})"
        );
        if check_seed == GOLDEN_IDENTITY_SEED {
            assert_eq!(
                rerun.identity_digest.to_hex(),
                GOLDEN_IDENTITY_DIGEST_SEED_42
            );
        }
    }

    // 4. Verify all 5 planted bugs failed their exact expected assertions with seed + replay cmd.
    for (bug, rep) in &planted_reports {
        assert!(
            !rep.passed,
            "planted bug {} must fail (log: {log_display})",
            bug.as_str()
        );
        assert!(
            rep.replay_cmd.contains(&format!("--seed {}", rep.seed)),
            "planted bug {} missing seed in replay_cmd (log: {log_display})",
            bug.as_str()
        );
        match bug {
            LabBPlantedBug::DrainOnlyClose => {
                assert!(!rep.quiescent);
                assert!(
                    rep.assertion_failures
                        .iter()
                        .any(|f| f.assertion == 1 && f.refusal_code == 518)
                );
            }
            LabBPlantedBug::StrayChildOutsideRegion => {
                assert!(!rep.quiescent);
                assert!(rep.failed_oracle_names().contains(&"task_leak"));
                assert!(rep.failed_oracle_names().contains(&"quiescence"));
            }
            LabBPlantedBug::EarlyCloseReturn => {
                assert!(
                    rep.assertion_failures
                        .iter()
                        .any(|f| f.assertion == 1 && f.refusal_code == 518)
                );
                assert!(rep.close_receipt.is_none());
            }
            LabBPlantedBug::TraceFingerprintIdentity => {
                assert!(rep.assertion_failures.iter().any(|f| f.assertion == 3));
            }
            LabBPlantedBug::TaskPerEventSpawning => {
                assert_eq!(rep.spawn_count, B_DES_EVENTS_PER_EPISODE);
                assert!(rep.assertion_failures.iter().any(|f| f.assertion == 6));
            }
        }
    }

    // 5. Verify `target/test-logs/lab-b.jsonl` carries every required field, scenario, and oracle.
    let written = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed reading {log_display}: {e}"));
    for required in [
        "\"seed\":0",
        "\"seed\":99",
        "\"scenario\":\"normal\"",
        "\"scenario\":\"cancel_during_run\"",
        "\"scenario\":\"panic_during_run\"",
        "\"scenario\":\"cancel_during_close\"",
        "\"scenario\":\"outliving_child_task\"",
        "\"quiescent\":true",
        "\"spawn_count\":1",
        "\"identity_digest\":\"",
        "\"oracle_verdicts\":",
        "\"scoreable_output\":null",
        "\"attempt_log_count\":1",
    ] {
        assert!(
            written.contains(required),
            "lab-b.jsonl at {log_display} missing required field {required}"
        );
    }
    for oracle in FED_ORACLE_NAMES {
        assert!(
            written.contains(oracle),
            "lab-b.jsonl at {log_display} missing fed oracle '{oracle}'"
        );
    }
}

#[test]
fn compiled_fdcare_lab_bin_executes_suite_b_with_structured_b_fields() {
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_fdcare-lab"));
    assert!(
        bin.is_file(),
        "compiled fdcare-lab binary must exist at {}",
        bin.display()
    );

    let root = repo_root();
    let log_path = root
        .join("target")
        .join("test-logs")
        .join("lab-b-bin.jsonl");
    let log_display = log_path.display().to_string();

    let out = Command::new(&bin)
        .args([
            "--suite",
            "b",
            "--seeds",
            "0..9",
            "--json",
            "--log-file",
            &log_display,
        ])
        .current_dir(&root)
        .output()
        .expect("execute fdcare-lab --suite b --seeds 0..9");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(
        out.status.code(),
        Some(0),
        "fdcare-lab --suite b failed (log: {log_display}): stdout={stdout} stderr={stderr}"
    );
    for required in [
        "\"ok\":true",
        "\"suite\":\"b\"",
        "\"total_runs\":10",
        "\"passed_runs\":10",
        "\"failed_runs\":0",
        "\"scenario\":",
        "\"spawn_count\":1",
        "\"identity_digest\":\"",
        "\"oracle_verdicts\":",
    ] {
        assert!(
            stdout.contains(required),
            "fdcare-lab --suite b JSON missing {required} (log: {log_display}): {stdout}"
        );
    }

    let mut sink = NoopRuntimeTraceSink;
    let direct = run_b_seed(0, &mut sink).expect("direct run_b_seed(0)");
    assert!(
        stdout.contains(&direct.trace_digest.to_hex()),
        "fdcare-lab --suite b seed 0 trace digest must match run_b_seed(0)"
    );
    assert!(
        stdout.contains(&direct.identity_digest.to_hex()),
        "fdcare-lab --suite b seed 0 identity digest must match run_b_seed(0)"
    );
}

#[test]
fn fmt_sealer_1_unix_socket_roundtrip_wire_compatibility() {
    let (mut client_sock, mut server_sock) =
        UnixStream::pair().expect("create UnixStream pair for FMT-SEALER-1 roundtrip");
    let mut sealer = SealerEpisodeBoundary::new(2026);

    // 1. Send Episode::Open frame over real Unix domain socket.
    let open_frame = encode_sealer_episode_request_frame(&SealerEpisodeRequest::Open {
        task: "KA-DC-08".to_owned(),
        world: "sim-lab-b-001".to_owned(),
    })
    .expect("encode open frame");
    client_sock
        .write_all(&open_frame)
        .expect("write open frame");
    let mut recv_buf = vec![0u8; open_frame.len()];
    server_sock
        .read_exact(&mut recv_buf)
        .expect("read open frame");
    let reply_frame = sealer
        .handle_framed_call(&recv_buf)
        .expect("sealer handle open");
    server_sock
        .write_all(&reply_frame)
        .expect("write open reply");

    let mut client_reply = vec![0u8; reply_frame.len()];
    client_sock
        .read_exact(&mut client_reply)
        .expect("read open reply");
    let handle = match decode_sealer_episode_reply_frame(&client_reply).expect("decode open reply")
    {
        SealerEpisodeReply::Episode(h) => h,
        other => panic!("expected Episode handle reply, got {other:?}"),
    };
    assert_eq!(handle.id, 1);
    assert_eq!(sealer.open_count(), 1);

    // 2. Send Episode::Close frame over real Unix domain socket.
    let close_frame =
        encode_sealer_episode_request_frame(&SealerEpisodeRequest::Close { episode: handle })
            .expect("encode close frame");
    client_sock
        .write_all(&close_frame)
        .expect("write close frame");
    let mut recv_close = vec![0u8; close_frame.len()];
    server_sock
        .read_exact(&mut recv_close)
        .expect("read close frame");
    let close_reply_frame = sealer
        .handle_framed_call(&recv_close)
        .expect("sealer handle close");
    server_sock
        .write_all(&close_reply_frame)
        .expect("write close reply");

    let mut client_close_reply = vec![0u8; close_reply_frame.len()];
    client_sock
        .read_exact(&mut client_close_reply)
        .expect("read close reply");
    assert_eq!(
        decode_sealer_episode_reply_frame(&client_close_reply).expect("decode close reply"),
        SealerEpisodeReply::Episode(handle)
    );
    assert_eq!(sealer.open_count(), 0);
}

#[test]
fn gate_as_run_01_b_section_in_gate_record_is_well_formed() {
    let root = repo_root();
    let path = root.join("gate_records").join("GATE-AS-RUN-01.toml");
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing gate record {}: {e}", path.display()));
    let doc =
        parse_toml(&raw).unwrap_or_else(|e| panic!("invalid TOML in {}: {e}", path.display()));
    let gate = doc
        .get("gate")
        .and_then(TomlValue::as_table)
        .expect("GATE-AS-RUN-01.toml missing [gate] table");
    assert_eq!(
        gate.get("id").and_then(TomlValue::as_str),
        Some("GATE-AS-RUN-01")
    );
    assert_eq!(
        gate.get("outcome").and_then(TomlValue::as_str),
        Some("Passed")
    );
    let oracles: Vec<&str> = gate
        .get("fed_oracles")
        .and_then(TomlValue::as_array)
        .expect("GATE-AS-RUN-01.toml missing fed_oracles")
        .iter()
        .filter_map(TomlValue::as_str)
        .collect();
    assert_eq!(oracles.as_slice(), FED_ORACLE_NAMES.as_slice());

    let b = doc
        .get("b")
        .and_then(TomlValue::as_table)
        .expect("GATE-AS-RUN-01.toml missing [b] section");
    assert_eq!(
        b.get("bead").and_then(TomlValue::as_str),
        Some("fdc-program-upi.1.17")
    );
    assert_eq!(b.get("seeds").and_then(TomlValue::as_str), Some("0..999"));
    assert_eq!(
        b.get("passed_seeds").and_then(TomlValue::as_usize),
        Some(1000)
    );
    assert_eq!(b.get("failed_seeds").and_then(TomlValue::as_usize), Some(0));
    assert_eq!(
        b.get("log_path").and_then(TomlValue::as_str),
        Some("target/test-logs/lab-b.jsonl")
    );
    assert_eq!(b.get("outcome").and_then(TomlValue::as_str), Some("Passed"));
}
