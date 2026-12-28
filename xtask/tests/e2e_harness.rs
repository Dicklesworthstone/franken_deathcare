//! Real-binary integration tests for the shared e2e harness (`fdc-program-upi.1.2`).
//!
//! Spawns the compiled `xtask` binary (`CARGO_BIN_EXE_xtask`) end-to-end to verify:
//! - `xtask e2e harness-selftest` writes `target/test-logs/harness-selftest.jsonl` matching the
//!   checked-in golden with timing fields zeroed.
//! - `xtask e2e --all` runs all registered scripts and writes `INDEX.jsonl`.
//! - `xtask e2e --replay <name>` replays from `summary.replay_command` with identical digest.
//! - `xtask e2e <unknown>` refuses with `FDCARE-REF-346` listing all registered scripts.
//! - Planted negative steps attempting network access or sealed-truth reads are denied in real OS
//!   subprocesses and fail the run with `FDCARE-REF-522` / `FDCARE-REF-601`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::e2e::{
    Expect, IndexRecord, LogRecord, RunOptions, Script, Step, StepResult, SummaryRecord,
    compute_log_digest, parse_test_log, registered_script_names, render_test_log, run_all,
    run_script, zero_timing_fields,
};

static IT_SEQ: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives under repository root")
        .to_path_buf()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for _ in 0..128 {
            let seq = IT_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "fdcare_e2e_it_{label}_{}_{seq}",
                std::process::id()
            ));
            match builder.create(&dir) {
                Ok(()) => return Self(dir),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create {}: {e}", dir.display()),
            }
        }
        panic!("no unused test directory for {label}");
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn cli_e2e_harness_selftest_writes_target_test_logs_and_matches_golden() {
    let root = repo_root();
    let out = Command::new(xtask_bin())
        .args(["e2e", "harness-selftest"])
        .current_dir(&root)
        .output()
        .expect("run xtask e2e harness-selftest");

    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let log_path = root.join("target/test-logs/harness-selftest.jsonl");
    assert!(
        log_path.is_file(),
        "expected selftest log at {}",
        log_path.display()
    );
    let actual =
        fs::read_to_string(&log_path).expect("read target/test-logs/harness-selftest.jsonl");
    let (steps, summary) = parse_test_log(&actual).expect("valid v1 test log");
    assert_eq!(steps.len(), 3);
    assert_eq!(summary.steps, 3);
    assert_eq!(summary.passed, 2);
    assert_eq!(summary.failed, 1);
    assert_eq!(steps[0].result, StepResult::Pass);
    assert_eq!(steps[1].result, StepResult::Fail);
    assert_eq!(steps[2].result, StepResult::Pass);
    assert_eq!(steps[2].refusal_code.as_deref(), Some("FDCARE-REF-308"));
    assert!(steps[2].refusal_fix.is_some());

    let normalized = zero_timing_fields(&actual).expect("zero timing fields");
    let golden = fs::read_to_string(root.join("xtask/tests/goldens/harness_selftest.jsonl"))
        .expect("read golden");
    assert_eq!(normalized, golden);
}

#[test]
fn cli_e2e_all_writes_index_and_passes() {
    let root = repo_root();
    let tmp = TempDir::new("all");
    let out = Command::new(xtask_bin())
        .args(["e2e", "--all", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("run xtask e2e --all");

    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let index_raw = fs::read_to_string(tmp.path().join("INDEX.jsonl")).expect("read INDEX.jsonl");
    let mut names = Vec::new();
    for line in index_raw.lines().filter(|l| !l.trim().is_empty()) {
        match LogRecord::from_json_line(line).expect("parse index line") {
            LogRecord::Index(idx) => {
                let script_log = tmp.path().join(format!("{}.jsonl", idx.name));
                let raw_log = fs::read_to_string(&script_log).expect("script log exists");
                let (_, summary) = parse_test_log(&raw_log).expect("script log valid");
                assert_eq!(summary.log_digest, idx.log_digest);
                names.push(idx.name);
            }
            other => panic!("expected Index record in INDEX.jsonl, got {other:?}"),
        }
    }
    assert_eq!(names, registered_script_names());
}

#[test]
fn all_index_lists_every_registered_script() {
    let root = repo_root();
    let tmp = TempDir::new("all-index");
    // `check-envelopes` records which xtask binary it ran, so it needs the compiled one.
    let opts = RunOptions {
        log_dir: Some(tmp.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        ..RunOptions::standard()
    };
    let all = run_all(&root, &opts).expect("run_all");
    let failed_scripts: Vec<_> = all.outcomes.iter()
        .filter(|outcome| outcome.effective_exit_code != 0)
        .map(|outcome| {
            // Keep diagnostics limited to harness metadata and bounded expected assertions.
            // Raw child stdout, stderr, and complete JSONL logs are intentionally omitted.
            let failed_steps: Vec<_> = outcome.steps.iter()
                .filter(|step| step.result == StepResult::Fail)
                .take(8)
                .map(|step| {
                    let expectations: Vec<_> = step.assertions.iter()
                        .filter(|assertion| !assertion.ok)
                        .take(4)
                        .map(|assertion| assertion.expect.to_canonical_json()
                            .chars().take(384).collect::<String>())
                        .collect();
                    format!(
                        "{}: exit={}, refusal={:?}, failed_expectations={expectations:?}",
                        step.step, step.exit_code, step.refusal_code,
                    )
                })
                .collect();
            format!(
                "{}: effective_exit={}, failed_steps={}/{}, golden_verified={}, first_failed_steps=[{}]",
                outcome.script_name, outcome.effective_exit_code,
                outcome.summary.failed, outcome.summary.steps, outcome.golden_verified,
                failed_steps.join("; "),
            )
        })
        .collect();
    assert_eq!(
        all.exit_code,
        0,
        "all registered scripts must pass; failed script diagnostics:\n{}",
        failed_scripts.join("\n"),
    );

    let expected_names = registered_script_names();
    let observed_names: Vec<String> = all.entries.iter().map(|e| e.name.clone()).collect();
    assert_eq!(observed_names, expected_names);

    let raw_idx = fs::read_to_string(&all.full_index_path).expect("read INDEX.jsonl");
    let parsed: Vec<IndexRecord> = raw_idx
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(
            |l| match LogRecord::from_json_line(l).expect("parse index line") {
                LogRecord::Index(rec) => rec,
                other => panic!("expected Index record, got {other:?}"),
            },
        )
        .collect();
    assert_eq!(parsed, all.entries);
}

#[test]
fn cli_e2e_replay_matches_original_digest() {
    let root = repo_root();
    let tmp = TempDir::new("replay");

    let first = Command::new(xtask_bin())
        .args(["e2e", "harness-selftest", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("initial selftest run");
    assert_eq!(first.status.code(), Some(0));

    let replay = Command::new(xtask_bin())
        .args(["e2e", "--replay", "harness-selftest", "--log-dir"])
        .arg(tmp.path())
        .current_dir(&root)
        .output()
        .expect("replay selftest run");
    assert_eq!(
        replay.status.code(),
        Some(0),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&replay.stdout),
        String::from_utf8_lossy(&replay.stderr)
    );
    let stdout = String::from_utf8_lossy(&replay.stdout);
    assert!(stdout.contains("ok: replay e2e:harness-selftest"));
}

fn run_e2e(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(xtask_bin())
        .current_dir(repo_root())
        .arg("e2e")
        .args(args)
        .arg("--log-dir")
        .arg(dir)
        .output()
        .expect("run xtask e2e")
}

// Cargo selects the checkout through CARGO_MANIFEST_DIR. The caller is free
// to start in a different directory and pass a path relative to that caller.
fn from_caller(dir: &Path) -> Command {
    let mut cmd = Command::new(xtask_bin());
    cmd.current_dir(dir)
        .env_clear()
        .env("CARGO_MANIFEST_DIR", repo_root().join("xtask"))
        .env("FDCARE_E2E_NET_DENIED", "1");
    cmd
}

#[test]
fn fresh_scratch_refuses_a_redirected_or_occupied_sandbox_before_logging() {
    let tmp = TempDir::new("scratch-parent");
    let check = |dir: &Path| {
        let out = run_e2e(dir, &["harness-selftest"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(5), "{err}");
        assert!(err.contains(".sandbox"), "{err}");
        assert!(!dir.join("harness-selftest.jsonl").exists());
    };
    let file = tmp.path().join(".sandbox");
    fs::write(&file, b"occupied").expect("occupied sandbox name");
    check(tmp.path());
    assert_eq!(fs::read(file).expect("original file"), b"occupied");

    #[cfg(unix)]
    {
        let logs = tmp.path().join("logs");
        let other = tmp.path().join("other");
        fs::create_dir(&logs).expect("log directory");
        fs::create_dir(&other).expect("separate empty directory");
        std::os::unix::fs::symlink(&other, logs.join(".sandbox")).expect("redirect");
        check(&logs);
        assert!(
            fs::read_dir(other)
                .expect("unchanged directory")
                .next()
                .is_none()
        );
    }
}

#[test]
fn fresh_scratch_concurrent_selftests_leave_one_complete_replayable_log() {
    let tmp = TempDir::new("parallel-logs");
    let logs = tmp.path().join("logs");
    #[cfg(unix)]
    {
        let real = tmp.path().join("real");
        fs::create_dir(&real).expect("actual log directory");
        std::os::unix::fs::symlink(&real, &logs).expect("caller-selected log directory");
    }
    let check = |args: &[&str]| {
        let out = run_e2e(&logs, args);
        assert!(out.status.success(), "{out:?}");
        let bytes = fs::read_to_string(logs.join("harness-selftest.jsonl")).expect("complete log");
        assert_eq!(
            zero_timing_fields(&bytes).expect("normalized log"),
            include_str!("goldens/harness_selftest.jsonl")
        );
    };
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| check(&["harness-selftest"]));
        }
    });
    check(&["--replay", "harness-selftest"]);
    assert!(
        fs::read_dir(logs.join(".sandbox"))
            .expect("sandbox parent")
            .next()
            .is_none()
    );
    assert_eq!(fs::read_dir(&logs).expect("logs").count(), 2);
}

#[test]
fn cli_e2e_rejects_ambiguous_requests_before_touching_logs() {
    let tmp = TempDir::new("arguments");
    let saved = tmp.path().join("saved");
    let unused = tmp.path().join("unused");
    let name = "harness-selftest";
    let original = run_e2e(&saved, &[name]);
    assert!(original.status.success(), "{original:?}");
    let log = saved.join("harness-selftest.jsonl");
    let before = fs::read(&log).expect("original evidence");
    let reject = |args: &[&str], dir: &Path| {
        let output = from_caller(tmp.path())
            .env("PATH", tmp.path())
            .args(["e2e", "--log-dir"])
            .arg(dir)
            .args(args)
            .output()
            .expect("parse e2e request");
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
        assert!(!unused.exists(), "{args:?} created a log directory");
        assert!(!tmp.path().join("other").exists());
        assert_eq!(fs::read(&log).expect("preserved log"), before);
    };
    for args in [
        &[name, "--all"][..],
        &["--all", name],
        &["--all", "--all"],
        &["--all", "--replay", name],
        &["--replay", "--all"],
        &["--replay", name, name],
        &[name, "--world", "--all"],
        &[name, "--seed", "--world", "sim-x"],
        &[name, "--log-dir", "other"],
        &[name, "--seed", "43", "--seed", "42"],
        &["--world", "sim-day", name, "--world", "sim-selftest-001"],
    ] {
        reject(args, &unused);
    }
    for args in [
        &["--replay", name, "--seed", "43", "--seed", "42"][..],
        &[
            "--world",
            "sim-day",
            "--replay",
            name,
            "--world",
            "sim-selftest-001",
        ],
        &["--replay", name, "--log-dir", "other"],
    ] {
        reject(args, &saved);
    }
    for missing in ["", "--all", "--replay", "--world", "--seed", "--log-dir"] {
        let out = from_caller(tmp.path())
            .args(["e2e", name, "--log-dir", missing])
            .output()
            .expect("reject missing log directory");
        assert_eq!(out.status.code(), Some(2), "{missing:?}: {out:?}");
    }
    assert_eq!(fs::read_dir(tmp.path()).expect("caller folder").count(), 1);
    let replay = run_e2e(&saved, &["--seed", "42", "--replay", name]);
    assert!(replay.status.success(), "{replay:?}");
}

#[test]
fn cli_e2e_replay_rejects_a_misfiled_run_and_inconsistent_summaries() {
    let source = TempDir::new("replay-source");
    let first = run_e2e(source.path(), &["harness-selftest"]);
    assert!(first.status.success());
    let raw = fs::read_to_string(source.path().join("harness-selftest.jsonl")).unwrap();
    let (steps, summary) = parse_test_log(&raw).unwrap();

    let rejected = |name: &str, log: &str, options: &[&str], exit: i32| {
        let input = TempDir::new("replay-check");
        let path = input.path().join(format!("{name}.jsonl"));
        fs::write(&path, log).unwrap();
        let mut args = vec!["--replay", name];
        args.extend_from_slice(options);
        let out = run_e2e(input.path(), &args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(exit), "{err}");
        if exit == 8 {
            assert!(err.contains("FDCARE-REF-526 replay error"), "{err}");
        } else if exit == 7 {
            assert!(err.contains("FDCARE-REF-325"), "{err}");
        }
        assert!(!String::from_utf8_lossy(&out.stdout).contains("ok: replay"));
        assert_eq!(fs::read_to_string(path).unwrap(), log);
        assert_eq!(fs::read_dir(input.path()).unwrap().count(), 1);
    };
    rejected("wp-13-m0", &raw, &[], 8);
    let change = |edit: fn(&mut SummaryRecord)| {
        let mut other = summary.clone();
        edit(&mut other);
        rejected("harness-selftest", &render_test_log(&steps, &other), &[], 8);
    };
    change(|s| s.test = "e2e:wp-13-m0".into());
    change(|s| s.world_id = "sim-other".into());
    change(|s| s.seed += 1);
    change(|s| s.replay_command[2] = "wp-13-m0".into());
    change(|s| s.replay_command[4] = "sim-other".into());
    change(|s| s.replay_command[6] = "43".into());
    change(|s| s.replay_command[6] = "042".into());
    change(|s| s.replay_command.push("--all".into()));
    change(|s| {
        s.steps += 1;
        s.passed += 1;
    });
    change(|s| {
        s.passed += 1;
        s.failed -= 1;
    });
    change(|s| s.failed_assertions.clear());
    rejected("harness-selftest", &raw, &["--world", "sim-other"], 8);
    rejected("harness-selftest", &raw, &["--seed", "43"], 8);
    rejected("harness-selftest", &raw, &["--world", "real"], 7);
    rejected("harness-selftest", &raw, &["--replay", "wp-13-m0"], 2);
    rejected("harness-selftest", &raw, &["wp-13-m0"], 2);
    rejected("harness-selftest", &raw, &["--all"], 2);
    rejected("harness-selftest", &raw, &["--list"], 2);
    let unknown = run_e2e(source.path(), &["--replay", "not-registered"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("FDCARE-REF-346"));
    let alias = run_e2e(
        source.path(),
        &[
            "--replay",
            "e2e:harness-selftest",
            "--world",
            "sim-selftest-001",
            "--seed",
            "42",
        ],
    );
    assert!(alias.status.success());
    assert!(String::from_utf8_lossy(&alias.stdout).contains(&summary.log_digest));
}

#[test]
fn cli_e2e_replay_rejects_unusable_worlds_before_the_original_run() {
    let tmp = TempDir::new("replay-preflight");
    let logs = tmp.path().join("saved");
    let unused = tmp.path().join("unused");
    let seed = u64::MAX.to_string();
    for world in ["sim-night", "sim-night.ordinary"] {
        let run = run_e2e(&logs, &["registries", "--world", world, "--seed", &seed]);
        assert!(run.status.success(), "{run:?}");
        let path = logs.join("registries.jsonl");
        let original = fs::read_to_string(&path).expect("original registry log");
        let (_, summary) = parse_test_log(&original).expect("original registry summary");
        assert_eq!(summary.world_id, world);
        assert_eq!(summary.seed, u64::MAX);

        for rejected in ["sim-night.sealed", "sim-sealed_truth-label"] {
            for (mode, dest) in [
                ("registries", &unused),
                ("registries", &logs),
                ("--all", &unused),
            ] {
                let out = from_caller(tmp.path())
                    .env("PATH", tmp.path())
                    .args(["e2e", mode, "--world", rejected, "--log-dir"])
                    .arg(dest)
                    .output()
                    .expect("preflight");
                assert_eq!(out.status.code(), Some(7), "{out:?}");
                assert!(String::from_utf8_lossy(&out.stderr).contains("FDCARE-REF-601"));
                assert!(!unused.exists());
                assert_eq!(fs::read_to_string(&path).expect("preserved log"), original);
            }
        }
        let replay = run_e2e(&logs, &["--replay", "registries"]);
        assert!(replay.status.success(), "{replay:?}");
        let rerun = fs::read_to_string(&path).expect("replayed registry log");
        assert_eq!(
            zero_timing_fields(&rerun).expect("normalized replay"),
            zero_timing_fields(&original).expect("normalized original")
        );
    }
}

#[test]
fn cli_e2e_replay_uses_the_logged_world_and_seed_for_a_registered_run() {
    let dir = TempDir::new("replay-sim");
    let run = run_e2e(
        dir.path(),
        &["registries", "--world", "sim-replay-008", "--seed", "91"],
    );
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let path = dir.path().join("registries.jsonl");
    let raw = fs::read_to_string(&path).unwrap();
    let (_, summary) = parse_test_log(&raw).unwrap();
    assert_eq!(summary.world_id, "sim-replay-008");
    assert_eq!(summary.seed, 91);
    let replay = run_e2e(dir.path(), &["--replay", "registries"]);
    assert!(
        replay.status.success(),
        "{}",
        String::from_utf8_lossy(&replay.stderr)
    );
    assert!(String::from_utf8_lossy(&replay.stdout).contains(&summary.log_digest));
    let rerun = fs::read_to_string(path).unwrap();
    assert_eq!(
        zero_timing_fields(&rerun).unwrap(),
        zero_timing_fields(&raw).unwrap()
    );
}

#[test]
fn cli_e2e_replay_preserves_the_original_when_observations_differ() {
    let source = TempDir::new("replay-original");
    assert!(
        run_e2e(source.path(), &["harness-selftest"])
            .status
            .success()
    );
    let name = "harness-selftest.jsonl";
    let raw = fs::read_to_string(source.path().join(name)).unwrap();
    let (mut steps, mut summary) = parse_test_log(&raw).unwrap();
    let actual = summary.log_digest.clone();
    // Keep all the metadata consistent but give step 0 a different observed
    // envelope. Only a real rerun can tell that this observation differs.
    steps[0].envelope_digest = steps[2].envelope_digest.clone();
    summary.log_digest = compute_log_digest(&steps).to_hex();
    assert_ne!(summary.log_digest, actual);
    let input = TempDir::new("replay-drift");
    let original = render_test_log(&steps, &summary);
    let path = input.path().join(name);
    fs::write(&path, &original).unwrap();
    for _ in 0..2 {
        let out = run_e2e(input.path(), &["--replay", "harness-selftest"]);
        assert_eq!(out.status.code(), Some(8));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("matched=false"), "{err}");
        assert!(err.contains(&summary.log_digest) && err.contains(&actual));
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        let result = input
            .path()
            .join(format!("harness-selftest.replay-{actual}.jsonl"));
        let compared = fs::read_to_string(result).unwrap();
        assert_eq!(
            zero_timing_fields(&compared).unwrap(),
            zero_timing_fields(&raw).unwrap()
        );
    }
}

#[test]
fn cli_e2e_unknown_script_refuses_with_registered_list() {
    let root = repo_root();
    let out = Command::new(xtask_bin())
        .args(["e2e", "no-such-script"])
        .current_dir(&root)
        .output()
        .expect("run unknown e2e script");

    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("FDCARE-REF-346"), "stderr={stderr}");
    for name in registered_script_names() {
        assert!(
            stderr.contains(&name),
            "unknown-script refusal must list '{name}': {stderr}"
        );
    }
}

#[test]
fn os_subprocess_denies_network_and_sealed_truth() {
    let root = repo_root();
    let tmp = TempDir::new("neg-os");
    let opts = RunOptions {
        log_dir: Some(tmp.path().to_path_buf()),
        xtask_bin: Some(xtask_bin()),
        verify_golden: false,
        ..RunOptions::default()
    };

    let script = Script {
        name: "os-security-negatives".to_owned(),
        description: "Planted negative OS subprocess steps for network and sealed truth".to_owned(),
        world_id: "sim-sec-001".to_owned(),
        seed: 77,
        steps: vec![
            Step::new(
                "planted-socket-open",
                vec!["xtask".into(), "e2e-probe".into(), "try-network".into()],
                Expect::ok(),
            ),
            Step::new(
                "planted-truth-read",
                vec!["xtask".into(), "e2e-probe".into(), "try-read-truth".into()],
                Expect::ok(),
            ),
            Step::new(
                "control-pass-after-negatives",
                vec!["xtask".into(), "e2e-probe".into(), "pass".into()],
                Expect::ok(),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    };

    let outcome = run_script(&root, &script, &opts).expect("run security negatives");
    assert_ne!(outcome.effective_exit_code, 0);
    assert_eq!(outcome.summary.steps, 3);
    assert_eq!(outcome.summary.passed, 1);
    assert_eq!(outcome.summary.failed, 2);

    assert_eq!(outcome.steps[0].result, StepResult::Fail);
    assert_eq!(
        outcome.steps[0].refusal_code.as_deref(),
        Some("FDCARE-REF-522")
    );
    assert_eq!(outcome.steps[1].result, StepResult::Fail);
    assert_eq!(
        outcome.steps[1].refusal_code.as_deref(),
        Some("FDCARE-REF-601")
    );
    assert_eq!(outcome.steps[2].result, StepResult::Pass);
    assert!(
        outcome
            .failure_message
            .as_deref()
            .is_some_and(|m| m.contains("os-security-negatives.jsonl"))
    );
}
