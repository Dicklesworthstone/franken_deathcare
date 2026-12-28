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

fn write_operator_catalog(dir: &Path, original: &str, replacement: &str) {
    use std::io::Write;

    use fdcare_core::refusal::{
        PINNED_REFUSAL_FAMILIES_TOML, PINNED_REFUSALS_TOML, PINNED_VERBS_TOML,
    };
    use fdcare_core::registry::canonical_digest_str;

    let amended = PINNED_REFUSALS_TOML.replacen(
        &format!("fix_hint = \"{original}\""),
        &format!("fix_hint = \"{replacement}\""),
        1,
    );
    assert_ne!(amended, PINNED_REFUSALS_TOML);
    let stamp = amended
        .lines()
        .find(|s| s.starts_with("digest = "))
        .expect("digest");
    let digest = canonical_digest_str(&amended)
        .expect("operator registry")
        .to_hex();
    let catalog = amended.replacen(stamp, &format!("digest = \"{digest}\""), 1);
    for (name, text) in [
        ("refusals.toml", catalog.as_str()),
        ("refusal_families.toml", PINNED_REFUSAL_FAMILIES_TOML),
        ("verbs.toml", PINNED_VERBS_TOML),
    ] {
        fs::File::create_new(dir.join(name))
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .unwrap_or_else(|e| panic!("write synthetic {name}: {e}"));
    }
}

fn checked_stdout(cmd: &mut Command) -> String {
    let out = cmd.output().expect("execute real binary");
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).expect("UTF-8 command output")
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
fn caller_relative_xtask_explicit_selection_never_falls_back_on_run_or_replay() {
    use xtask::e2e::{HarnessError, replay_named, run_named};

    let tmp = TempDir::new("explicit-xtask");
    let root = repo_root();
    let logs = tmp.path().join("logs");
    let name = "harness-selftest";
    let mut opts = RunOptions {
        log_dir: Some(logs.clone()),
        ..RunOptions::standard()
    };
    // A real sibling xtask and the in-process probe can both pass this golden.
    // Neither may stand in for a caller-selected file that is no longer there.
    let invalid = [tmp.path().join("missing-xtask"), tmp.path().to_path_buf()];
    let check = |err: HarnessError, selected: &Path| {
        assert_eq!(err.exit_code(), 5);
        let HarnessError::Io { path, message } = err else {
            panic!("expected a selection error, got {err}");
        };
        assert_eq!(path, selected.display().to_string());
        assert!(message.contains("selected xtask binary"), "{message}");
    };
    for path in &invalid {
        opts.xtask_bin = Some(path.clone());
        check(
            run_named(&root, name, &opts).expect_err("no substitute runner"),
            path,
        );
        assert!(!logs.exists());
    }

    opts.xtask_bin = Some(xtask_bin());
    let run = run_named(&root, name, &opts).expect("compiled runner");
    assert_eq!(run.effective_exit_code, 0);
    let original = fs::read_to_string(logs.join("harness-selftest.jsonl")).expect("first run");
    assert_eq!(
        zero_timing_fields(&original).expect("normalized log"),
        include_str!("goldens/harness_selftest.jsonl")
    );
    // Replay the actual evidence in a directory that has never had a sandbox.
    let replay_logs = tmp.path().join("replay");
    fs::create_dir(&replay_logs).expect("replay directory");
    let log = replay_logs.join("harness-selftest.jsonl");
    fs::write(&log, &original).expect("original evidence");
    opts.log_dir = Some(replay_logs.clone());
    for path in &invalid {
        opts.xtask_bin = Some(path.clone());
        check(
            replay_named(&root, name, &opts).expect_err("refuse replay"),
            path,
        );
        assert_eq!(fs::read_to_string(&log).expect("original log"), original);
        assert!(!replay_logs.join(".sandbox").exists());
    }
    opts.xtask_bin = Some(xtask_bin());
    let replay = replay_named(&root, name, &opts).expect("compiled replay");
    assert!(replay.matched);
    assert_eq!(replay.replayed_digest, run.summary.log_digest);
}

#[test]
fn caller_relative_xtask_and_log_dir_preserve_the_golden_across_replay() {
    let tmp = TempDir::new("caller");
    let binary = xtask_bin();
    let profile = binary.parent().expect("xtask directory");
    let relative = Path::new(".").join(binary.file_name().expect("xtask filename"));
    let golden = include_str!("goldens/harness_selftest.jsonl");
    for (key, caller, tool, dir) in [
        (
            "FDCARE_XTASK_BIN",
            tmp.path(),
            &binary,
            PathBuf::from("./logs"),
        ),
        (
            "FDCARE_XTASK_BIN",
            profile,
            &relative,
            tmp.path().join("explicit"),
        ),
        (
            "CARGO_BIN_EXE_xtask",
            profile,
            &relative,
            tmp.path().join("cargo"),
        ),
    ] {
        let log = caller.join(&dir).join("harness-selftest.jsonl");
        for args in [
            &["e2e", "harness-selftest"][..],
            &["e2e", "--replay", "harness-selftest"][..],
        ] {
            checked_stdout(
                from_caller(caller)
                    .env(key, tool)
                    .args(args)
                    .arg("--log-dir")
                    .arg(&dir),
            );
            let actual = fs::read_to_string(&log).expect("caller-selected log");
            assert_eq!(zero_timing_fields(&actual).expect("normalized log"), golden);
        }
    }
}

fn check_relative_tool(bin: &Path, key: &str, script: &str, tmp: &Path) {
    let logs = tmp.join(script);
    checked_stdout(
        from_caller(bin.parent().expect("tool directory"))
            .env(
                key,
                Path::new(".").join(bin.file_name().expect("tool filename")),
            )
            .env("PATH", tmp.join("empty-path"))
            .args(["e2e", script, "--log-dir"])
            .arg(&logs),
    );
    let path = logs.join(format!("{script}.jsonl"));
    let log = fs::read_to_string(path).expect("selected tool log");
    let (steps, summary) = parse_test_log(&log).expect("registered script result");
    assert!(!steps.is_empty());
    assert_eq!(summary.failed, 0, "{script}");
}

#[test]
fn harness_binary_failure_never_launches_an_old_lab_or_sealer() {
    use std::time::{Duration, SystemTime};

    let tmp = TempDir::new("unverified-tools");
    let root = tmp.path();
    let empty = root.join("empty-path");
    fs::create_dir(&empty).expect("empty tool search path");
    // The original offline failure returned the stale file. Keep it
    // non-executable so the regression observes an attempted spawn safely.
    for role in ["lab", "sealer"] {
        let dir = root.join(format!("outer-{role}-subbuild/debug"));
        fs::create_dir_all(&dir).expect("old target");
        let old = dir.join(format!("fdcare-{role}{}", std::env::consts::EXE_SUFFIX));
        let file = fs::File::create_new(&old).expect("inert candidate");
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(946_684_800))
            .expect("set an old file timestamp");
    }

    let logs = root.join("logs");
    for (verb, arg, tool) in [
        ("lab-run", "--json", "fdcare-lab"),
        ("wp04-m0", "bd011-single-cx", "fdcare-lab"),
        ("wp14-m0", "decedent-gen", "fdcare-sealer"),
        ("e2e", "lab-run", "fdcare-lab"),
        ("e2e", "wp-04-m0", "fdcare-lab"),
        ("e2e", "wp-14-m0", "fdcare-sealer"),
        ("e2e", "sealer-episode-lanes", "fdcare-sealer"),
    ] {
        for denied in [true, false] {
            let mut cmd = Command::new(xtask_bin());
            cmd.current_dir(repo_root())
                .env_clear()
                .env("PATH", &empty)
                .env("CARGO_TARGET_DIR", root.join("outer"))
                .env("FDCARE_WORLD_DIR", root)
                .args([verb, arg]);
            if denied {
                cmd.env("FDCARE_E2E_NET_DENIED", "1");
            }
            if verb == "e2e" {
                cmd.arg("--log-dir").arg(&logs);
            }
            let out = cmd.output().expect("run compiled xtask without Cargo");
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(5), "{verb} {arg}: {err}");
            assert!(
                err.contains(&format!("failed to invoke cargo build for {tool}")),
                "{err}"
            );
            assert_eq!(err.contains("online retry failed"), !denied, "{err}");
            assert!(!err.contains("failed to spawn"), "{err}");
            assert!(!logs.join(format!("{arg}.jsonl")).exists());
        }
    }
}

#[test]
fn harness_binary_prebuilt_tools_work_without_cargo_in_the_sandbox() {
    use xtask::e2e::log::{JsonValue, parse_json};
    use xtask::wp04::resolve_or_build_fdcare_lab_bin_for_wp04;
    use xtask::wp14::{decode_syndec_batch, resolve_or_build_fdcare_sealer_bin};

    let root = repo_root();
    let lab = resolve_or_build_fdcare_lab_bin_for_wp04(&root).expect("resolve current lab");
    let sealer = resolve_or_build_fdcare_sealer_bin(&root).expect("resolve current sealer");
    let tmp = TempDir::new("explicit-tools");
    let dir = tmp.path();
    let empty = dir.join("empty-path");
    fs::create_dir(&empty).expect("empty tool search path");
    let run = |args: &[&str]| {
        checked_stdout(
            Command::new(xtask_bin())
                .current_dir(&root)
                .env_clear()
                .env("PATH", &empty)
                .env("FDCARE_WORLD_DIR", dir)
                .env("FDCARE_E2E_NET_DENIED", "1")
                .env("FDCARE_LAB_BIN", &lab)
                .env("FDCARE_SEALER_BIN", &sealer)
                .args(args),
        )
    };
    let report = run(&["lab-run", "--suite", "all", "--seeds", "0..2", "--json"]);
    let result = parse_json(&report).expect("real lab report");
    let fields = result.as_object().expect("lab result");
    assert_eq!(
        fields.get("sec_variant").and_then(JsonValue::as_str),
        Some("offline_net_denied")
    );
    run(&["wp14-m0", "decedent-gen", "--count", "4"]);
    let bytes = fs::read(dir.join("wp14/decedents.fdsb")).expect("out-of-process batch");
    assert_eq!(
        decode_syndec_batch(&bytes)
            .expect("valid synthetic batch")
            .len(),
        4
    );
    check_relative_tool(&lab, "CARGO_BIN_EXE_fdcare_lab", "lab-run", dir);
    check_relative_tool(&sealer, "CARGO_BIN_EXE_fdcare-sealer", "wp-14-m0", dir);
}

#[test]
fn ingest_preflight_ignores_timestamp_only_candidates_before_any_data_step() {
    use std::time::{Duration, SystemTime};

    let tmp = TempDir::new("unverified-ingest");
    let root = tmp.path();
    let empty = root.join("empty-path");
    let logs = root.join("logs");
    let dir = root.join("outer-ingest-subbuild/debug");
    fs::create_dir(&empty).expect("empty tool search path");
    fs::create_dir_all(&dir).expect("worker target");
    let old = dir.join(format!("fdcare-ingest{}", std::env::consts::EXE_SUFFIX));
    let candidate = fs::File::create_new(&old).expect("non-executable candidate");
    let run = |verb: &str, arg: &str| {
        let mut cmd = Command::new(xtask_bin());
        cmd.current_dir(repo_root())
            .env_clear()
            .env("PATH", &empty)
            .env("CARGO_TARGET_DIR", root.join("outer"))
            .env("FDCARE_WORLD_DIR", root)
            .env("FDCARE_E2E_NET_DENIED", "1")
            .args([verb, arg]);
        if verb == "e2e" {
            cmd.arg("--log-dir").arg(&logs);
        }
        cmd.output()
            .expect("run compiled data driver without Cargo")
    };
    assert!(run("wonder-lane-fixture", "seed").status.success());
    for when in [
        SystemTime::UNIX_EPOCH + Duration::from_secs(946_684_800),
        SystemTime::now() + Duration::from_secs(86_400),
    ] {
        candidate
            .set_modified(when)
            .expect("date the unchanged file");
        for (verb, name) in [
            ("wonder-lane-fixture", "read-residence"),
            ("e2e", "wonder-lane"),
            ("e2e", "cdc-editions"),
            ("e2e", "m0-crossings"),
            ("e2e", "sci-rollforward"),
            ("e2e", "public-reproduce"),
            ("e2e", "tape-faults"),
        ] {
            let out = run(verb, name);
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(5), "{verb} {name}: {err}");
            assert!(
                err.contains("failed to invoke cargo build for fdcare-ingest"),
                "{err}"
            );
            assert!(!err.contains("online retry failed"), "{err}");
            assert!(!logs.join(format!("{name}.jsonl")).exists());
        }
        assert!(fs::read(&old).expect("same candidate").is_empty());
    }
}

#[test]
fn ingest_preflight_supplies_a_real_producer_to_an_offline_read() {
    use xtask::e2e::log::{JsonValue, parse_json};
    use xtask::e2e::run::resolve_or_build_fdcare_ingest_bin;

    let root = repo_root();
    let binary = resolve_or_build_fdcare_ingest_bin(&root).expect("resolve current ingest");
    let tmp = TempDir::new("explicit-ingest");
    let empty = tmp.path().join("empty-path");
    fs::create_dir(&empty).expect("empty tool search path");
    let run = |phase: &str| {
        checked_stdout(
            Command::new(xtask_bin())
                .current_dir(&root)
                .env_clear()
                .env("PATH", &empty)
                .env("FDCARE_WORLD_DIR", tmp.path())
                .env("FDCARE_E2E_NET_DENIED", "1")
                .env("FDCARE_INGEST_BIN", &binary)
                .args(["wonder-lane-fixture", phase]),
        )
    };
    run("seed");
    let report = parse_json(&run("read-residence")).expect("WONDER read");
    let values = report.as_object().expect("WONDER fields");
    assert_eq!(
        values.get("lane").and_then(JsonValue::as_str),
        Some("wonder-provisional-residence")
    );
    for key in [
        "permutation_invariant",
        "observed_zero",
        "suppressed_0_9",
        "withheld_pop",
        "missing",
    ] {
        assert_eq!(values.get(key), Some(&JsonValue::Bool(true)), "{key}");
    }
    assert_eq!(values.get("witnessed"), Some(&JsonValue::Bool(false)));
    check_relative_tool(&binary, "FDCARE_INGEST_BIN", "wonder-lane", tmp.path());
}

#[test]
fn read_lab_preflight_stops_before_logging_with_unavailable_or_invalid_lab() {
    let tmp = TempDir::new("read-preflight");
    let logs = tmp.path().join("logs");
    let empty = tmp.path().join("empty-path");
    fs::create_dir(&empty).expect("empty tool search path");
    let check = |name: &str, lab: Option<&Path>, reason: &str| {
        let mut cmd = Command::new(xtask_bin());
        cmd.current_dir(repo_root())
            .env_clear()
            .env("PATH", &empty)
            .env("CARGO_TARGET_DIR", tmp.path().join("outer"))
            .args(["e2e", name, "--log-dir"])
            .arg(&logs);
        if let Some(bin) = lab {
            cmd.env("FDCARE_LAB_BIN", bin);
        }
        let out = cmd.output().expect("run read preflight without Cargo");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(5), "{name}: {err}");
        assert!(err.contains("I/O error at 'fdcare-lab'"), "{name}: {err}");
        assert!(err.contains(reason), "{name}: {err}");
        // Reads stay offline even when the parent itself has network access.
        assert!(!err.contains("online retry"), "{err}");
        assert!(!logs.join(format!("{name}.jsonl")).exists());
    };
    for name in [
        "statcan-stale",
        "m0-reads-core",
        "m0-reads-custody",
        "m0-linked-reads",
        "atlas-skeleton",
        "register-restart-m0",
        "wp-38-m0",
        "m0-verb-behavior",
    ] {
        check(name, None, "failed to invoke cargo build for fdcare-lab");
    }
    check(
        "m0-verb-behavior",
        Some(&xtask_bin()),
        "refusing to invoke non-fdcare-lab binary",
    );
    check(
        "statcan-stale",
        Some(&xtask_bin()),
        "refusing to invoke non-fdcare-lab binary",
    );
    #[cfg(unix)]
    {
        let link = tmp.path().join("fdcare-lab");
        std::os::unix::fs::symlink(xtask_bin(), &link).expect("mislabeled lab symlink");
        check(
            "register-restart-m0",
            Some(&link),
            "refusing to invoke symlink or non-file fdcare-lab binary",
        );
    }
}

#[test]
fn anchor_preflight_keeps_the_callers_cli_and_preserves_evidence_on_failure() {
    let tmp = TempDir::new("anchor-cli");
    let logs = tmp.path().join("logs");
    let log = logs.join("anchor.jsonl");
    let cli = xtask::refusals::resolve_or_build_fdcare_bin(&repo_root()).expect("current CLI");
    let caller = cli.parent().expect("CLI directory");
    let relative = Path::new(".").join(cli.file_name().expect("CLI file name"));

    // The witness uses a real local Git repository. Keep Git available even
    // when the system installs git and cargo in the same bin directory.
    let git = checked_stdout(Command::new("git").arg("--exec-path"));
    let path = std::env::var_os("PATH").expect("system path");
    let cargo = format!("cargo{}", std::env::consts::EXE_SUFFIX);
    let without_cargo = std::env::join_paths(
        std::env::split_paths(&path)
            .chain([PathBuf::from(git.trim())])
            .filter(|dir| dir.is_absolute() && !dir.join(&cargo).is_file()),
    )
    .expect("tool search path");
    let command = |args: &[&str]| {
        let mut cmd = from_caller(caller);
        cmd.env("PATH", &without_cargo)
            .args(args)
            .args(["anchor", "--log-dir"])
            .arg(&logs);
        cmd
    };
    let unavailable = |args: &[&str]| {
        let out = command(args).output().expect("anchor without CLI");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(5), "{err}");
        assert!(err.contains("I/O error at 'fdcare'"), "{err}");
        assert!(err.contains("failed to invoke cargo build"), "{err}");
    };
    unavailable(&["e2e"]);
    assert!(!log.exists());

    checked_stdout(command(&["e2e"]).env("FDCARE_BIN", &relative));
    let first = fs::read_to_string(&log).expect("original anchor evidence");
    let (steps, summary) = parse_test_log(&first).expect("anchor log");
    assert_eq!(summary.failed, 0);
    let doctors: Vec<_> = steps
        .iter()
        .filter(|step| step.step.starts_with("doctor-anchor-"))
        .map(|step| (step.exit_code, step.refusal_code.as_deref()))
        .collect();
    assert_eq!(doctors, [(0, None), (8, Some("FDCARE-REF-239"))]);
    for args in [&["e2e"][..], &["e2e", "--replay"][..]] {
        unavailable(args);
        assert_eq!(fs::read_to_string(&log).expect("preserved evidence"), first);
    }
    checked_stdout(command(&["e2e", "--replay"]).env("CARGO_BIN_EXE_fdcare", relative));
    let replay = fs::read_to_string(log).expect("replayed evidence");
    assert_eq!(
        zero_timing_fields(&replay).expect("normalize replay"),
        zero_timing_fields(&first).expect("normalize original")
    );
}

#[test]
fn verb_scenarios_preflight_requires_ingest_and_cli_before_any_scenario() {
    let root = repo_root();
    let lab = xtask::lab::resolve_or_build_fdcare_lab_bin(&root).expect("current lab");
    let ingest =
        xtask::e2e::run::resolve_or_build_fdcare_ingest_bin(&root).expect("current ingest");
    let tmp = TempDir::new("verb-tools");
    let empty = tmp.path().join("empty-path");
    fs::create_dir(&empty).expect("empty tool search path");
    for (producer, missing) in [(None, "fdcare-ingest"), (Some(&ingest), "fdcare")] {
        let logs = tmp.path().join(missing);
        let mut cmd = from_caller(tmp.path());
        cmd.env("PATH", &empty)
            .env("FDCARE_LAB_BIN", &lab)
            .args(["e2e", "m0-verb-behavior", "--log-dir"])
            .arg(&logs);
        if let Some(bin) = producer {
            cmd.env("FDCARE_INGEST_BIN", bin);
        }
        let out = cmd.output().expect("preflight nested scenarios");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(5), "{err}");
        assert!(err.contains(&format!("I/O error at '{missing}'")), "{err}");
        assert!(
            err.contains(&format!("failed to invoke cargo build for {missing}:")),
            "{err}"
        );
        assert!(!err.contains("online retry"), "{err}");
        assert!(!logs.join("m0-verb-behavior.jsonl").exists());
    }
}

#[test]
fn read_lab_preflight_drives_a_real_release_and_pinned_reads_without_cargo() {
    use xtask::e2e::{JsonPtr, JsonValue, parse_json};

    let root = repo_root();
    let lab = xtask::lab::resolve_or_build_fdcare_lab_bin(&root).expect("current lab");
    let binary = xtask::refusals::resolve_or_build_fdcare_bin(&root).expect("current CLI");
    let tmp = TempDir::new("statcan-release");
    let empty = tmp.path().join("empty-path");
    fs::create_dir(&empty).expect("empty tool search path");
    let run = |phase: &str, code: i32| {
        let out = Command::new(xtask_bin())
            .current_dir(&root)
            .env_clear()
            .env("PATH", &empty)
            .env("FDCARE_WORLD_DIR", tmp.path())
            .env("FDCARE_E2E_NET_DENIED", "1")
            .env("FDCARE_BIN", &binary)
            .env("FDCARE_LAB_BIN", &lab)
            .args(["statcan-stale-fixture", phase])
            .output()
            .expect("run compiled StatCan phase");
        assert_eq!(out.status.code(), Some(code), "{phase}: {out:?}");
        parse_json(std::str::from_utf8(&out.stdout).expect("UTF-8 result")).expect("phase JSON")
    };
    let check = |doc: &JsonValue, path: &str, value: &str| {
        assert_eq!(
            JsonPtr::new(path)
                .expect("valid pointer")
                .resolve(doc)
                .and_then(JsonValue::as_str),
            Some(value),
            "{path}: {doc:?}"
        );
    };
    let first = "statcan-cube-2026-03-21";
    let second = "statcan-cube-2026-05-02";
    check(&run("seed", 0), "/initial_vintage", first);
    let live = run("status-day-45-live", 0);
    check(&live, "/data/lanes/0/state", "Live");
    check(
        &run("status-day-46-stale", 4),
        "/data/lanes/0/state",
        "Stale",
    );
    // A read past the cutoff must not mutate the earlier observation.
    let data = JsonPtr::new("/data").expect("valid pointer");
    assert_eq!(
        data.resolve(&live),
        data.resolve(&run("status-day-45-live", 0))
    );
    check(&run("new-release", 0), "/vintage", second);
    let restored = run("status-after-release-live", 0);
    check(&restored, "/data/lanes/0/state", "Live");
    check(&restored, "/data/lanes/0/capture_count", "2");
    let tape = run("tape-show-preserves-vintages", 0);
    check(&tape, "/data/captures/0/vintage", first);
    check(&tape, "/data/captures/1/vintage", second);
}

#[test]
fn cli_selection_uses_the_reported_host_target_and_stays_bound_in_nested_steps() {
    const CHILD: &str = "XTASK_TEST_CLI_SELECTION_DIR";
    // Keep the target and conflicting Cargo hint local to these processes.
    // Other tests may be resolving their own tools concurrently.
    if let Some(dir) = std::env::var_os(CHILD) {
        let dir = PathBuf::from(dir);
        let host = std::env::var("CARGO_BUILD_TARGET").expect("host target");
        let cli = dir
            .join("outer-fdcare-subbuild")
            .join(host)
            .join("debug")
            .join(format!("fdcare{}", std::env::consts::EXE_SUFFIX));
        if std::env::var_os("CARGO_BIN_EXE_fdcare").is_some() {
            verify_nested_cli_selection(&dir, &cli);
        } else {
            verify_cli_across_roots(&dir, &cli);
        }
        return;
    }

    let tmp = TempDir::new("cli-selection");
    let dir = tmp.path();
    let version = checked_stdout(Command::new("rustc").arg("-vV"));
    let host = version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .expect("rustc host");
    let unqualified = dir.join("outer-fdcare-subbuild/debug");
    fs::create_dir_all(&unqualified).expect("unqualified build directory");
    let old = unqualified.join(format!("fdcare{}", std::env::consts::EXE_SUFFIX));
    fs::File::create_new(&old).expect("inert previous candidate");

    for conflict in [false, true] {
        let mut cmd = Command::new(std::env::current_exe().expect("test executable"));
        cmd.current_dir(repo_root())
            .args([
                "--exact",
                "cli_selection_uses_the_reported_host_target_and_stays_bound_in_nested_steps",
                "--nocapture",
            ])
            .env(CHILD, dir)
            .env("CARGO_TARGET_DIR", dir.join("outer"))
            .env("CARGO_BUILD_TARGET", host)
            .env("FDCARE_E2E_NET_DENIED", "1")
            .env_remove("FDCARE_BIN")
            .env_remove("CARGO_BIN_EXE_fdcare");
        if conflict {
            cmd.env("CARGO_BIN_EXE_fdcare", &old);
        }
        let output = checked_stdout(&mut cmd);
        assert!(output.contains("1 passed"), "{output}");
        assert_eq!(fs::metadata(&old).expect("old candidate").len(), 0);
    }
}

fn verify_cli_across_roots(dir: &Path, cli: &Path) {
    type Resolver = fn(&Path) -> Result<PathBuf, String>;
    let resolvers: [Resolver; 3] = [
        xtask::wp03::cached_fdcare_bin,
        xtask::wp06::cached_fdcare_bin,
        xtask::wp13::cached_fdcare_bin,
    ];
    let missing = dir.join("absent-checkout");
    for resolve in resolvers {
        assert!(resolve(&missing).is_err());
        let built = resolve(&repo_root()).expect("resolve CLI after a failed lookup");
        assert_eq!(
            built.canonicalize().expect("built path"),
            cli.canonicalize().expect("target CLI")
        );
        assert!(resolve(&missing).is_err(), "reused another checkout's CLI");
    }
}

fn verify_nested_cli_selection(dir: &Path, cli: &Path) {
    use xtask::e2e::script::{
        why_e2e_script, wp03_m0_e2e_script, wp06_m0_e2e_script, wp13_m0_e2e_script,
    };

    // Run the registered assertions for one direct and three nested reads.
    let steps = [
        why_e2e_script(),
        wp03_m0_e2e_script(),
        wp06_m0_e2e_script(),
        wp13_m0_e2e_script(),
    ]
    .into_iter()
    .map(|script| {
        script
            .steps
            .into_iter()
            .find(|s| s.argv.iter().any(|arg| arg == "why" || arg == "fdcare-why"))
            .expect("registered explanation step")
    })
    .collect();
    let script = Script {
        name: "cli-selection".to_owned(),
        description: "Read refusal explanations through one selected CLI".to_owned(),
        world_id: "sim-cli-selection".to_owned(),
        seed: 21,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    };
    let root = repo_root();
    let mut opts = RunOptions {
        log_dir: Some(dir.join("logs")),
        xtask_bin: Some(xtask_bin()),
        fdcare_bin: Some(dir.join("missing-cli")),
        ..RunOptions::standard()
    };
    let err = run_script(&root, &script, &opts).expect_err("explicit CLI is missing");
    assert_eq!(err.exit_code(), 5);
    assert!(
        err.to_string()
            .contains("selected fdcare binary is not a file"),
        "{err}"
    );
    assert!(!dir.join("logs/cli-selection.jsonl").exists());

    opts.fdcare_bin = Some(cli.to_path_buf());
    let first = run_script(&root, &script, &opts).expect("run selected CLI");
    assert_eq!(first.effective_exit_code, 0, "{:?}", first.failure_message);
    assert_eq!(first.summary.passed, 4);
    let repeat = run_script(&root, &script, &opts).expect("repeat selected CLI");
    assert_eq!(
        repeat.effective_exit_code, 0,
        "{:?}",
        repeat.failure_message
    );
    assert_eq!(first.summary.log_digest, repeat.summary.log_digest);
}

#[test]
fn cli_e2e_replay_ignores_operator_paths_but_keeps_local_traces() {
    use fdcare_core::refusal::RefusalCatalog;
    use xtask::refusals::{fdcare_command, resolve_or_build_fdcare_bin};

    let root = repo_root();
    let binary = resolve_or_build_fdcare_bin(&root)
        .expect("build fdcare")
        .canonicalize()
        .expect("fdcare path");
    assert!(binary.is_file());
    let operator = TempDir::new("operator");
    let trace = operator.path().join("operator.jsonl");
    let normal = &RefusalCatalog::embedded_m0()
        .get_active(340)
        .expect("340")
        .fix_hint;
    let alternate = format!("Synthetic operator note. {normal}");
    write_operator_catalog(operator.path(), normal, &alternate);

    // The ordinary CLI sees the alternate catalog and writes the requested trace.
    let args = ["why", "340", "--json"];
    let raw = checked_stdout(
        fdcare_command(&binary)
            .env_clear()
            .env("FDCARE_REGISTRIES_DIR", operator.path())
            .env("FDCARE_TRACE_LOG", &trace)
            .args(args),
    );
    assert!(raw.contains(&alternate), "{raw}");
    let before = fs::read_to_string(&trace).expect("operator trace");
    assert!(before.contains("\"event\":\"cli_result\""));
    let fixture = checked_stdout(
        fdcare_command(&binary)
            .env("FDCARE_REGISTRIES_DIR", operator.path())
            .args(args),
    );
    assert!(fixture.contains(&alternate), "{fixture}");

    let tmp = TempDir::new("sealed-why");
    // Exercise binary resolution independently of the executable's basename.
    #[cfg(unix)]
    let binary = {
        let renamed = tmp.path().join("selected-cli");
        std::os::unix::fs::symlink(&binary, &renamed).expect("alternate FDCARE_BIN name");
        renamed
    };
    let affected = || {
        let mut cmd = Command::new(xtask_bin());
        cmd.current_dir(&root)
            .env_remove("CARGO_BIN_EXE_fdcare")
            .env("FDCARE_BIN", &binary)
            .env("FDCARE_WORLD_DIR", tmp.path())
            .env("FDCARE_REGISTRIES_DIR", operator.path())
            .env("FDCARE_TRACE_LOG", &trace)
            .env("FDCARE_TRACE_KEY", "synthetic-operator");
        cmd
    };
    let driver = checked_stdout(affected().args(["wp13-m0", "fdcare-why", "--code", "340"]));
    assert!(
        driver.contains(&format!("\"fix_hint\":\"{normal}\"")),
        "{driver}"
    );
    assert_eq!(fs::read_to_string(&trace).expect("after driver"), before);

    let opts = RunOptions {
        log_dir: Some(tmp.path().to_path_buf()),
        fdcare_bin: Some(binary.clone()),
        xtask_bin: Some(xtask_bin()),
        ..RunOptions::standard()
    };
    let baseline = xtask::e2e::run_named(&root, "why", &opts).expect("run registered why");
    assert_eq!(
        baseline.effective_exit_code, 0,
        "{:?}",
        baseline.failure_message
    );
    let script = xtask::e2e::find_script("why").expect("registered");
    assert_eq!(script.steps.len(), baseline.traces.len());
    for (step, lines) in script.steps.iter().zip(&baseline.traces) {
        if step.argv.first().is_some_and(|arg| arg == "fdcare") {
            assert!(
                lines
                    .iter()
                    .any(|line| line.contains("\"event\":\"cli_result\"")
                        && line.contains("\"args_digest\"")),
                "missing keyed sandbox trace for {}",
                step.name
            );
        }
    }
    let replay = checked_stdout(
        affected()
            .args(["e2e", "--replay", "why", "--log-dir"])
            .arg(tmp.path()),
    );
    assert!(replay.contains("ok: replay e2e:why"), "{replay}");
    assert!(replay.contains(&baseline.summary.log_digest), "{replay}");
    assert_eq!(fs::read_to_string(&trace).expect("after replay"), before);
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
