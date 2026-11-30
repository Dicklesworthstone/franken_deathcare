//! Integration test for the compiled never-shipped `fdcare-lab` binary (`BD-013`).
//!
//! Executes the actual compiled `CARGO_BIN_EXE_fdcare_lab` process across:
//! 1. `--suite all --seeds 0..2 --json --log-file <log>` (proving `a1`, `a2`, `b`, and `sec`
//!    all execute with 12 fed oracle verdicts and deterministic BLAKE3 trace digests);
//! 2. Repeat execution on `--suite all --seeds 0..2 --json` proving identical `batch_digest`;
//! 3. `--suite a1 --seed 17 --planted-leak --json` proving nonzero exit (`8`), failing
//!    `task_leak` + `quiescence` oracle names, and actionable `xtask lab-run` replay command.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_runtime::lab::FED_ORACLE_NAMES;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

#[test]
fn compiled_fdcare_lab_bin_executes_all_suites_deterministically_and_fails_planted_leak() {
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_fdcare-lab"));
    assert!(bin.is_file(), "compiled fdcare-lab binary must exist at {}", bin.display());

    let root = repo_root();
    let log_path = root
        .join("target")
        .join("test-logs")
        .join("lab-harness-bin.jsonl");
    let log_display = log_path.display().to_string();

    // 1. Clean smoke run over seeds 0..2 across all 4 suites (a1, a2, b, sec -> 3*4 = 12 runs).
    let out1 = Command::new(&bin)
        .args([
            "--suite",
            "all",
            "--seeds",
            "0..2",
            "--json",
            "--log-file",
            &log_display,
        ])
        .current_dir(&root)
        .output()
        .expect("execute fdcare-lab clean run 1");

    let stdout1 = String::from_utf8_lossy(&out1.stdout).to_string();
    let stderr1 = String::from_utf8_lossy(&out1.stderr).to_string();
    assert_eq!(
        out1.status.code(),
        Some(0),
        "fdcare-lab clean run failed (log: {log_display}): stdout={stdout1} stderr={stderr1}"
    );
    assert!(
        stdout1.contains("\"ok\":true")
            && stdout1.contains("\"fed_oracle_count\":12")
            && stdout1.contains("\"total_runs\":12")
            && stdout1.contains("\"passed_runs\":12")
            && stdout1.contains("\"failed_runs\":0"),
        "unexpected clean summary JSON (log: {log_display}): {stdout1}"
    );

    // Verify JSONL log contains every fed oracle name and per-seed records.
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {log_display}: {e}"));
    for oracle in FED_ORACLE_NAMES {
        assert!(
            log_text.contains(oracle),
            "lab log at {log_display} missing fed oracle '{oracle}'"
        );
    }
    let lines: Vec<&str> = log_text.lines().collect();
    assert_eq!(
        lines.len(),
        13,
        "expected 12 per-seed JSONL records + 1 batch summary at {log_display}, got {}",
        lines.len()
    );

    // 2. Determinism check: running the exact same command produces identical JSON output.
    let out2 = Command::new(&bin)
        .args([
            "--suite",
            "all",
            "--seeds",
            "0..2",
            "--json",
            "--log-file",
            &log_display,
        ])
        .current_dir(&root)
        .output()
        .expect("execute fdcare-lab clean run 2");
    assert_eq!(out2.status.code(), Some(0));
    let stdout2 = String::from_utf8_lossy(&out2.stdout).to_string();
    assert_eq!(
        stdout1, stdout2,
        "fdcare-lab output must be byte-identical across repeated seeded runs (log: {log_display})"
    );

    // 3. Planted-leak negative fixture: MUST exit nonzero (8), name failing oracle + seed + replay cmd.
    let leak_out = Command::new(&bin)
        .args(["--suite", "a1", "--seed", "17", "--planted-leak", "--json"])
        .current_dir(&root)
        .output()
        .expect("execute fdcare-lab planted-leak");
    let leak_stdout = String::from_utf8_lossy(&leak_out.stdout).to_string();
    let leak_stderr = String::from_utf8_lossy(&leak_out.stderr).to_string();
    assert_eq!(
        leak_out.status.code(),
        Some(8),
        "planted leak must exit 8 (log: {log_display}): stdout={leak_stdout} stderr={leak_stderr}"
    );
    assert!(
        leak_stdout.contains("\"ok\":false")
            && leak_stdout.contains("\"task_leak\"")
            && leak_stdout.contains("\"quiescence\"")
            && leak_stdout.contains("\"seed\":17")
            && leak_stdout.contains("xtask lab-run --suite a1 --seed 17 --planted-leak"),
        "planted leak JSON missing failing oracle/seed/replay (log: {log_display}): {leak_stdout}"
    );
}
