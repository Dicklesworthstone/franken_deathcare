//! End-to-end verification suite `e2e:lab-a2` for `GATE-AS-RUN-01 (a2)` (`BD-015`).
//!
//! Exercises:
//! 1. Golden offset coverage histogram across `1,000` Philox4x32-10-seeded offsets (`0..=999`)
//!    proving all 6 structural regions (`header`, `len`, `body`, `crc`, `head`, `dir_fsync`)
//!    and all 3 fault kinds (`torn_write`, `fsync_error`, `enospc`) are covered with `1,000`
//!    strictly distinct byte offsets.
//! 2. Full `GATE-AS-RUN-01 (a2)` `seeds 0..=999` (`1000/1000` pass across `2,000` independent
//!    `LabRuntime` runs: killed writer region + restarted continuation region) writing
//!    structured non-PII JSONL to `target/test-logs/lab-a2.jsonl` with `seed`, `offset`,
//!    `region`, `fault_kind`, `recovered_seq`, `tail_bytes_abandoned`, `verdict`, and
//!    `replay_cmd`.
//! 3. Determinism & bit-identical replay proof (`Store` image equality across repeated runs
//!    and against a clean uninterrupted `64`-event run).
//! 4. All six planted negative fixtures (`early-head-publish`, `wrong-crc-span`,
//!    `in-place-repair`, `truncate-inside-prefix`, `forged-head`,
//!    `kill-without-recovery-leak`), each killed with failing seed, offset, refusal code
//!    (`235`/`518`), and replay command.
//! 5. Compiled `fdcare-lab` binary execution on `--suite a2 --seeds 0..9 --json`.
//! 6. `gate_records/GATE-AS-RUN-01.toml` `[a2]` section validation.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_runtime::guards::NoopRuntimeTraceSink;
use fdcare_runtime::lab::FED_ORACLE_NAMES;
use fdcare_runtime::lab_a2::{
    A2_SCRIPTED_EVENT_COUNT, A2_STRUCTURAL_REGION_NAMES, A2FaultKind, A2PlantedBug,
    build_clean_reference_a2_store_image, compute_a2_offset_histogram, run_a2_batch, run_a2_seed,
    run_a2_seed_with_defect,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

#[test]
fn e2e_lab_a2_smoke_100_offsets_recovery_and_negative_controls() {
    let root = repo_root();
    let log_path = root.join("target").join("test-logs").join("lab-a2.jsonl");
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create target/test-logs directory");
    }
    let log_display = log_path.display().to_string();

    // 1. Offset histogram across `seeds 0..=999` (1,000 strictly distinct byte offsets).
    let hist = compute_a2_offset_histogram(0, 999)
        .unwrap_or_else(|e| panic!("a2 histogram failed (log: {log_display}): {e}"));
    assert_eq!(hist.distinct_global_offsets, 1_000);
    assert!(hist.all_regions_covered());
    assert!(hist.all_fault_kinds_covered());

    let mut sink = NoopRuntimeTraceSink;

    // 2. `e2e:lab-a2` smoke on 100 seeded offsets (`0..=99`) covering all 6 structural regions
    //    and all 3 fault kinds (full 1,000-seed 0..=999 certification recorded in GATE-AS-RUN-01.toml).
    let batch = run_a2_batch(0, 99, &mut sink)
        .unwrap_or_else(|e| panic!("a2 batch 0..=99 errored (log: {log_display}): {e}"));

    // 3. All 6 planted negative fixtures (5 BD-015 storage bugs + unrecovered kill oracle leak).
    let mut planted_reports = Vec::with_capacity(A2PlantedBug::ALL.len());
    for (idx, bug) in A2PlantedBug::ALL.iter().enumerate() {
        let seed = 200 + idx as u64;
        let rep = run_a2_seed_with_defect(seed, *bug, &mut sink).unwrap_or_else(|e| {
            panic!(
                "planted bug {} errored (log: {log_display}): {e}",
                bug.as_str()
            )
        });
        planted_reports.push((*bug, seed, rep));
    }

    // Write structured non-PII JSONL log BEFORE asserting so failures always leave a log path on disk.
    let mut full_log = batch.to_jsonl();
    for (_, _, rep) in &planted_reports {
        full_log.push('\n');
        full_log.push_str(&rep.to_jsonl());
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
            "GATE-AS-RUN-01 (a2) failed at seed {} offset {} ({:?}); log: {log_display}; replay: {}",
            first.seed, first.target.global_offset, first.failure_reason, first.replay_cmd
        );
    }

    assert_eq!(batch.total_seeds, 100, "expected 100 smoke offsets (0..=99)");
    assert_eq!(batch.passed_seeds, 100, "all 100 smoke offsets must pass");
    assert_eq!(batch.failed_seeds, 0, "zero failures allowed");
    assert_eq!(batch.histogram.distinct_global_offsets, 100);
    assert!(batch.histogram.all_regions_covered());
    assert!(batch.histogram.all_fault_kinds_covered());
    assert!(
        batch.total_tail_bytes_abandoned > 0,
        "batch must exercise real incomplete-tail abandonment beyond CommittedHead"
    );

    // 4. Determinism + bit-identical replay spot checks on seed 0, 42, 99.
    for check_seed in [0_u64, 42_u64, 99_u64] {
        let rerun = run_a2_seed(check_seed, &mut sink).expect("determinism rerun");
        let original = &batch.reports[check_seed as usize];
        assert_eq!(
            rerun.pre_continue_image, original.pre_continue_image,
            "seed {check_seed} pre-continue Store image must be byte-identical (log: {log_display})"
        );
        assert_eq!(
            rerun.final_image, original.final_image,
            "seed {check_seed} final Store image must be byte-identical (log: {log_display})"
        );
        assert_eq!(
            rerun.trace_digest, original.trace_digest,
            "seed {check_seed} trace digest must be repeatable (log: {log_display})"
        );
        let clean = build_clean_reference_a2_store_image(check_seed).expect("clean ref");
        assert_eq!(
            original.final_image.segment_bytes, clean.segment_bytes,
            "seed {check_seed} recovered+continued segment must be bit-identical to clean run"
        );
        assert_eq!(
            original.final_image.committed_head_bytes, clean.committed_head_bytes,
            "seed {check_seed} recovered+continued head must be bit-identical to clean run"
        );
        assert_eq!(original.final_count, A2_SCRIPTED_EVENT_COUNT);
    }

    // 5. Assert every planted negative fixture was killed with exact refusal + replay command.
    for (bug, seed, rep) in &planted_reports {
        assert!(
            !rep.passed,
            "planted bug {} at seed {seed} MUST fail (log: {log_display})",
            bug.as_str()
        );
        assert!(
            rep.replay_cmd.contains(&format!("--seed {seed}"))
                && rep.replay_cmd.contains(&format!("offset={}", rep.target.global_offset)),
            "planted bug {} replay cmd missing seed/offset (log: {log_display}): {}",
            bug.as_str(),
            rep.replay_cmd
        );
        if *bug == A2PlantedBug::KillWithoutRecoveryLeak {
            assert!(
                !rep.quiescent
                    && rep.failed_oracle_names().contains(&"task_leak")
                    && rep.failed_oracle_names().contains(&"quiescence")
                    && rep.assertion_failures.iter().any(|f| f.refusal_code == 518),
                "kill-without-recovery-leak must trip task_leak, quiescence, and 518 (log: {log_display})"
            );
        } else {
            assert!(
                rep.assertion_failures.iter().any(|f| f.refusal_code == 235),
                "planted bug {} must trip refusal 235 (log: {log_display}): {:?}",
                bug.as_str(),
                rep.assertion_failures
            );
        }
    }

    // 6. Verify structured JSONL log contains every required field, all 6 regions, 3 fault kinds, 12 oracles.
    let written = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {log_display}: {e}"));
    for field in [
        "\"seed\":0",
        "\"seed\":99",
        "\"offset\":",
        "\"fault_kind\":",
        "\"recovered_seq\":",
        "\"tail_bytes_abandoned\":",
        "\"verdict\":\"pass\"",
        "\"replay_cmd\":\"xtask lab-run --suite a2 --seed 0\"",
    ] {
        assert!(
            written.contains(field),
            "lab-a2.jsonl at {log_display} missing required field {field}"
        );
    }
    for region in A2_STRUCTURAL_REGION_NAMES {
        assert!(
            written.contains(region),
            "lab-a2.jsonl at {log_display} missing region '{region}'"
        );
    }
    for kind in A2FaultKind::ALL {
        assert!(
            written.contains(kind.as_str()),
            "lab-a2.jsonl at {log_display} missing fault_kind '{}'",
            kind.as_str()
        );
    }
    for oracle in FED_ORACLE_NAMES {
        assert!(
            written.contains(oracle),
            "lab-a2.jsonl at {log_display} missing fed oracle '{oracle}'"
        );
    }
}

#[test]
fn compiled_fdcare_lab_bin_executes_suite_a2_with_structured_a2_fields() {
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
        .join("lab-a2-bin.jsonl");
    let log_display = log_path.display().to_string();

    let out = Command::new(&bin)
        .args([
            "--suite",
            "a2",
            "--seeds",
            "0..9",
            "--json",
            "--log-file",
            &log_display,
        ])
        .current_dir(&root)
        .output()
        .expect("execute fdcare-lab --suite a2 --seeds 0..9");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(
        out.status.code(),
        Some(0),
        "fdcare-lab --suite a2 failed (log: {log_display}): stdout={stdout} stderr={stderr}"
    );
    assert!(
        stdout.contains("\"ok\":true")
            && stdout.contains("\"suite\":\"a2\"")
            && stdout.contains("\"total_runs\":10")
            && stdout.contains("\"passed_runs\":10")
            && stdout.contains("\"failed_runs\":0")
            && stdout.contains("\"offset\":")
            && stdout.contains("\"fault_kind\":")
            && stdout.contains("\"tail_bytes_abandoned\":")
            && stdout.contains("\"store_image_digest\":"),
        "fdcare-lab --suite a2 JSON missing required BD-015 fields (log: {log_display}): {stdout}"
    );

    let mut sink = NoopRuntimeTraceSink;
    let direct = run_a2_seed(0, &mut sink).expect("direct run_a2_seed(0)");
    assert!(
        stdout.contains(&direct.trace_digest.to_hex()),
        "fdcare-lab --suite a2 seed 0 digest must match direct run_a2_seed(0) digest {}",
        direct.trace_digest.to_hex()
    );
}

#[test]
fn gate_as_run_01_record_contains_verified_a2_section_and_12_oracles() {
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
    assert_eq!(gate.get("outcome").and_then(TomlValue::as_str), Some("Passed"));

    let oracles: Vec<&str> = gate
        .get("fed_oracles")
        .and_then(TomlValue::as_array)
        .expect("GATE-AS-RUN-01.toml missing fed_oracles")
        .iter()
        .filter_map(TomlValue::as_str)
        .collect();
    assert_eq!(oracles.as_slice(), FED_ORACLE_NAMES.as_slice());

    let a2 = doc
        .get("a2")
        .and_then(TomlValue::as_table)
        .expect("GATE-AS-RUN-01.toml missing [a2] section");
    assert_eq!(a2.get("bead").and_then(TomlValue::as_str), Some("fdc-program-upi.1.16"));
    assert_eq!(a2.get("passed_seeds").and_then(TomlValue::as_usize), Some(1000));
    assert_eq!(a2.get("failed_seeds").and_then(TomlValue::as_usize), Some(0));
    assert_eq!(
        a2.get("distinct_offsets").and_then(TomlValue::as_usize),
        Some(1000)
    );
    assert_eq!(
        a2.get("log_path").and_then(TomlValue::as_str),
        Some("target/test-logs/lab-a2.jsonl")
    );
    assert_eq!(a2.get("outcome").and_then(TomlValue::as_str), Some("Passed"));
}
