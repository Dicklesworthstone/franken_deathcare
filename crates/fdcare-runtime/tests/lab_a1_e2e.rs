//! End-to-end verification suite `e2e:lab-a1` for `GATE-AS-RUN-01 (a1)` (`BD-014`).
//!
//! Exercises:
//! 1. Golden await-point enumeration (`64 * 6 = 384` named await points across `obtain_cx`,
//!    `cas_put`, `segment_write`, `fsync`, `head_publish`, `ack`) on `N = 64` custody events
//!    including `RecordKind::Supersede` and multi-edge `deps`.
//! 2. Explicit cancel + panic sweep over every named await stage at both genesis (`seq = 0`)
//!    and `RecordKind::Supersede` (`seq = 7`).
//! 3. `e2e:lab-a1` smoke batch across `seeds 0..=99` (`100/100` pass across `200` independent
//!    `LabRuntime::new(LabConfig::new(seed))` runs, hitting every named await stage >= 16 times
//!    for BOTH cancel and panic; the full `0..=999` 1,000-seed certification runs via
//!    `xtask lab-run --suite a1 --seeds 0..999` and is recorded in `gate_records/GATE-AS-RUN-01.toml`),
//!    writing structured non-PII JSONL to `target/test-logs/lab-a1.jsonl`.
//! 4. Deterministic repeatability check (`seed 0` and `seed 99`) and Assertion 5 source audit
//!    (zero `catch_unwind` around `Cx` or any `asupersync` value).
//! 5. All three planted negative fixtures (`ack-before-publish`, `leaked-guard`,
//!    `double-append`), proving each fails its exact assertion (`235`/`518`) with seed +
//!    replay command reported.
//! 6. Compiled `fdcare-lab` binary execution on `--suite a1 --seeds 0..9 --json` verifying
//!    matching digests and required JSONL fields.
//! 7. `gate_records/GATE-AS-RUN-01.toml` schema and verbatim 12-fed-oracle verification.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_runtime::guards::NoopRuntimeTraceSink;
use fdcare_runtime::lab::FED_ORACLE_NAMES;
use fdcare_runtime::lab_a1::{
    A1_AWAIT_POINT_NAMES, A1_SCRIPTED_EVENT_COUNT, A1_TOTAL_AWAIT_POINTS, A1AwaitPoint,
    A1InjectionKind, A1PlantedBug, EnumeratedAwaitPoint, enumerate_a1_await_points,
    golden_a1_await_points, run_a1_batch, run_a1_seed, run_a1_seed_with_planted_bug,
    run_a1_single_injection, verify_no_catch_unwind_around_asupersync,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

#[test]
fn e2e_lab_a1_smoke_all_awaits_and_planted_negatives() {
    let root = repo_root();
    let log_path = root.join("target").join("test-logs").join("lab-a1.jsonl");
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create target/test-logs directory");
    }
    let log_display = log_path.display().to_string();

    // Assertion 5: zero `catch_unwind` in lab harness sources.
    verify_no_catch_unwind_around_asupersync(&root)
        .unwrap_or_else(|e| panic!("Assertion 5 failed (log: {log_display}): {e}"));

    // 1. Dry-run enumeration stability (`384` golden await points over `N = 64` custody events).
    let dry = enumerate_a1_await_points(0)
        .unwrap_or_else(|e| panic!("a1 dry-run failed (log: {log_display}): {e}"));
    assert_eq!(dry.committed_count, A1_SCRIPTED_EVENT_COUNT);
    assert_eq!(dry.supersede_count, 8);
    assert_eq!(dry.points.len(), A1_TOTAL_AWAIT_POINTS);
    assert_eq!(dry.points, golden_a1_await_points());
    assert!(dry.quiescent);
    assert!(dry.oracles.iter().all(|o| o.ok));

    let mut sink = NoopRuntimeTraceSink;

    // 2. Explicit sweep hitting every named await stage at genesis (`seq = 0`) and at a
    //    `RecordKind::Supersede` event (`seq = 7`) with BOTH cancellation and panic.
    let mut extra_lines = Vec::new();
    for event_seq in [0_u64, 7_u64] {
        for stage in A1AwaitPoint::ALL {
            let idx = EnumeratedAwaitPoint::canonical(event_seq, stage).index;
            for kind in [A1InjectionKind::Cancel, A1InjectionKind::Panic] {
                let rep = run_a1_single_injection(0, kind, idx, None, &mut sink).unwrap_or_else(
                    |e| {
                        panic!(
                            "sweep seq={event_seq} stage={} kind={} errored (log: {log_display}): {e}",
                            stage.name(),
                            kind.as_str()
                        )
                    },
                );
                assert!(
                    rep.passed,
                    "sweep failed at seq={event_seq} stage={} kind={} (log: {log_display}; replay: {}): {:?}",
                    stage.name(),
                    kind.as_str(),
                    rep.replay_cmd,
                    rep.assertion_failures
                );
                extra_lines.push(rep.to_jsonl());
            }
        }
    }

    // 3. `e2e:lab-a1` smoke batch across `seeds 0..=99` (100 seeds = 200 LabRuntimes).
    let batch = run_a1_batch(0, 99, &mut sink)
        .unwrap_or_else(|e| panic!("a1 batch 0..=99 errored (log: {log_display}): {e}"));

    // Persist structured non-PII JSONL log BEFORE asserting so failures always leave a log on disk.
    let mut full_log = batch.to_jsonl();
    for line in &extra_lines {
        full_log.push('\n');
        full_log.push_str(line);
    }

    // 4. Planted negative fixtures (all 3 MUST fail with exact refusal codes + replay cmd).
    let neg_ack = run_a1_seed_with_planted_bug(101, A1PlantedBug::AckBeforePublish, &mut sink)
        .expect("planted ack-before-publish runs");
    let neg_leak = run_a1_seed_with_planted_bug(102, A1PlantedBug::LeakedGuard, &mut sink)
        .expect("planted leaked-guard runs");
    let neg_dup = run_a1_seed_with_planted_bug(103, A1PlantedBug::DoubleAppend, &mut sink)
        .expect("planted double-append runs");
    for neg in [&neg_ack, &neg_leak, &neg_dup] {
        full_log.push('\n');
        full_log.push_str(&neg.to_jsonl());
    }
    full_log.push('\n');
    fs::write(&log_path, &full_log)
        .unwrap_or_else(|e| panic!("failed to write {log_display}: {e}"));

    if !batch.all_passed() {
        let first = batch
            .reports
            .iter()
            .find(|r| !r.passed)
            .expect("failed batch must have failing seed");
        panic!(
            "GATE-AS-RUN-01 (a1) failed at seed {} ({:?}); log: {log_display}; replay: {}",
            first.seed, first.failure_reason, first.replay_cmd
        );
    }

    assert_eq!(batch.total_seeds, 100, "expected 100 smoke seeds (0..=99)");
    assert_eq!(batch.passed_seeds, 100, "all 100 smoke seeds must pass");
    assert_eq!(batch.failed_seeds, 0, "zero failures allowed");
    assert!(
        batch.all_six_stages_covered_both_ways(),
        "every named await stage must be hit with cancel and panic (log: {log_display})"
    );
    assert_eq!(
        batch.distinct_cancel_points_hit, 100,
        "coprime bijection must hit 100 distinct cancel points across 0..=99"
    );
    assert_eq!(
        batch.distinct_panic_points_hit, 100,
        "coprime bijection must hit 100 distinct panic points across 0..=99"
    );

    // Determinism spot check: re-running seed 0 and seed 99 reproduces exact trace digests.
    for check_seed in [0_u64, 99_u64] {
        let rerun = run_a1_seed(check_seed, &mut sink).expect("determinism rerun");
        let original = &batch.reports[check_seed as usize];
        assert_eq!(
            rerun.combined_trace_digest, original.combined_trace_digest,
            "seed {check_seed} trace digest must be repeatable (log: {log_display})"
        );
    }

    // Verify all 3 planted negative fixtures failed cleanly with their exact expected refusals.
    assert!(
        !neg_ack.passed
            && neg_ack
                .assertion_failures
                .iter()
                .any(|f| f.assertion == 2 && f.refusal_code == 235)
            && neg_ack.replay_cmd.contains("--seed 101"),
        "ack-before-publish fixture must fail Assertion 2 (235) with replay cmd (log: {log_display})"
    );
    assert!(
        !neg_leak.passed
            && !neg_leak.quiescent
            && neg_leak
                .assertion_failures
                .iter()
                .any(|f| f.assertion == 4 && f.refusal_code == 518)
            && neg_leak.failed_oracle_names().contains(&"task_leak")
            && neg_leak.failed_oracle_names().contains(&"quiescence")
            && neg_leak.replay_cmd.contains("--seed 102"),
        "leaked-guard fixture must fail Assertion 4 (518) + task_leak/quiescence (log: {log_display})"
    );
    assert!(
        !neg_dup.passed
            && neg_dup
                .assertion_failures
                .iter()
                .any(|f| f.assertion == 2 && f.refusal_code == 235)
            && neg_dup
                .assertion_failures
                .iter()
                .any(|f| f.assertion == 3 && f.refusal_code == 235)
            && neg_dup.replay_cmd.contains("--seed 103"),
        "double-append fixture must fail Assertions 2 & 3 (235) with replay cmd (log: {log_display})"
    );

    // Verify JSONL log contains every required field, all 6 await stage names, and all 12 fed oracles.
    let written = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {log_display}: {e}"));
    for field in [
        "\"seed\":0",
        "\"seed\":99",
        "\"cancel_point\":",
        "\"panic_point\":",
        "\"recovered_seq\":",
        "\"oracle_verdicts\":",
        "\"replay_cmd\":\"xtask lab-run --suite a1 --seed 0\"",
    ] {
        assert!(
            written.contains(field),
            "lab-a1.jsonl at {log_display} missing required field {field}"
        );
    }
    for stage in A1_AWAIT_POINT_NAMES {
        assert!(
            written.contains(stage),
            "lab-a1.jsonl at {log_display} missing stage name '{stage}'"
        );
    }
    for oracle in FED_ORACLE_NAMES {
        assert!(
            written.contains(oracle),
            "lab-a1.jsonl at {log_display} missing fed oracle '{oracle}'"
        );
    }
}

#[test]
fn compiled_fdcare_lab_bin_executes_suite_a1_with_structured_a1_fields() {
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
        .join("lab-a1-bin.jsonl");
    let log_display = log_path.display().to_string();

    let out = Command::new(&bin)
        .args([
            "--suite",
            "a1",
            "--seeds",
            "0..9",
            "--json",
            "--log-file",
            &log_display,
        ])
        .current_dir(&root)
        .output()
        .expect("execute fdcare-lab --suite a1 --seeds 0..9");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(
        out.status.code(),
        Some(0),
        "fdcare-lab --suite a1 failed (log: {log_display}): stdout={stdout} stderr={stderr}"
    );
    assert!(
        stdout.contains("\"ok\":true")
            && stdout.contains("\"suite\":\"a1\"")
            && stdout.contains("\"total_runs\":10")
            && stdout.contains("\"passed_runs\":10")
            && stdout.contains("\"failed_runs\":0")
            && stdout.contains("\"cancel_point\":")
            && stdout.contains("\"panic_point\":")
            && stdout.contains("\"recovered_seq\":")
            && stdout.contains("\"oracle_verdicts\":"),
        "fdcare-lab --suite a1 JSON missing required BD-014 fields (log: {log_display}): {stdout}"
    );

    // Cross-check seed 0 trace digest against direct `run_a1_seed(0)` call.
    let mut sink = NoopRuntimeTraceSink;
    let direct = run_a1_seed(0, &mut sink).expect("direct run_a1_seed(0)");
    assert!(
        stdout.contains(&direct.combined_trace_digest.to_hex()),
        "fdcare-lab --suite a1 seed 0 digest must match run_a1_seed(0) digest {}",
        direct.combined_trace_digest.to_hex()
    );
}

#[test]
fn gate_as_run_01_record_is_well_formed_and_names_all_12_fed_oracles() {
    let root = repo_root();
    let path = root.join("gate_records").join("GATE-AS-RUN-01.toml");
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing gate record {}: {e}", path.display()));
    let doc = parse_toml(&raw)
        .unwrap_or_else(|e| panic!("invalid TOML in {}: {e}", path.display()));
    let gate = doc
        .get("gate")
        .and_then(TomlValue::as_table)
        .expect("GATE-AS-RUN-01.toml missing [gate] table");

    assert_eq!(gate.get("id").and_then(TomlValue::as_str), Some("GATE-AS-RUN-01"));
    assert_eq!(gate.get("milestone").and_then(TomlValue::as_str), Some("M0"));
    assert_eq!(gate.get("effect").and_then(TomlValue::as_str), Some("Blocks"));
    assert_eq!(gate.get("outcome").and_then(TomlValue::as_str), Some("Passed"));
    assert_eq!(
        gate.get("log_path").and_then(TomlValue::as_str),
        Some("target/test-logs/lab-a1.jsonl")
    );
    let oracles: Vec<&str> = gate
        .get("fed_oracles")
        .and_then(TomlValue::as_array)
        .expect("GATE-AS-RUN-01.toml missing fed_oracles array")
        .iter()
        .filter_map(TomlValue::as_str)
        .collect();
    assert_eq!(
        oracles.as_slice(),
        FED_ORACLE_NAMES.as_slice(),
        "GATE-AS-RUN-01.toml fed_oracles must match exact 12 fed oracles verbatim"
    );
}
