//! Shared e2e harness (`xtask e2e`) and frozen v1 JSONL test-log schema (`fdc-program-upi.1.2`,
//! plan §41.1).
//!
//! # Architecture
//! - [`log`]: frozen `schema_version = 1` JSONL record types (`StepRecord`, `SummaryRecord`,
//!   `IndexRecord`, `LogRecord`), std-only RFC 8259 JSON codec, RFC 6901 `JsonPtr`, timing-zeroed
//!   BLAKE3 `log_digest`, pinned schema descriptor/digest, and >4 KiB CAS spilling.
//! - [`script`]: declarative `Step`/`Expect`/`PathPat`/`RefusalCode`/`Script` tables, pre-spawn
//!   safety validators (argv-only / no shell strings, no network, no sealed-truth paths, synthetic
//!   Sim worlds only, zero PII), and the central script registry.
//! - [`run`]: isolated sealed Sim world sandbox, OS network-denied process runner, assertion
//!   evaluator, `--all` `INDEX.jsonl` writer, `--replay` re-runner, and deterministic `e2e-probe`.

pub mod log;
pub mod run;
pub mod script;

use std::path::{Path, PathBuf};

pub use log::{
    AssertionResult, CAS_BLAKE3_PREFIX, CAS_INLINE_THRESHOLD_BYTES, E2E_LOG_SCHEMA_V1_CANONICAL,
    E2E_LOG_SCHEMA_V1_DIGEST, E2E_LOG_SCHEMA_VERSION, FailedAssertionRef, IndexRecord, JsonPtr,
    JsonValue, LogError, LogRecord, StepRecord, StepResult, SummaryRecord, ZERO_TS_RFC3339,
    compute_log_digest, format_json, parse_json, parse_test_log, render_test_log, schema_v1_digest,
    store_cas_object, verify_cas_object, zero_timing_fields,
};
pub use run::{
    AllRunOutcome, HarnessError, ReplayOutcome, RunOptions, RunOutcome, replay_named, run_all,
    run_e2e_probe, run_named, run_script,
};
pub use script::{
    Bytes, Expect, PathPat, RefusalCode, Script, ScriptViolation, Step, UnknownScriptError,
    find_script, harness_selftest_script, registered_script_names, registered_scripts,
    validate_argv, validate_world_id,
};

/// CLI entry point for `xtask e2e ...`.
///
/// Supported forms:
/// - `xtask e2e <name> [--world <world_id>] [--seed <seed>] [--log-dir <dir>]`
/// - `xtask e2e --all [--log-dir <dir>]`
/// - `xtask e2e --replay <name> [--world <sim-id>] [--seed <u64>] [--log-dir <dir>]`
/// - `xtask e2e --list`
pub fn run_e2e_cli(args: &[String], repo_root: &Path) -> i32 {
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_e2e_usage();
        return if args.is_empty() { 2 } else { 0 };
    }

    if args[0] == "--list" && args.len() == 1 {
        for script in registered_scripts() {
            println!(
                "{}  (world={}, seed={}, steps={})  {}",
                script.name,
                script.world_id,
                script.seed,
                script.steps.len(),
                script.description
            );
        }
        return 0;
    }

    enum Mode<'a> {
        Named(&'a str),
        Replay(&'a str),
        All,
    }
    let mut mode = None;
    let mut opts = RunOptions::standard();
    let mut words = args.iter().map(String::as_str);
    while let Some(arg) = words.next() {
        let mut value = || {
            words
                .next()
                .filter(|s| !s.is_empty() && !s.starts_with('-'))
        };
        let selection = match arg {
            "--all" => Mode::All,
            "--replay" => {
                let Some(name) = value() else {
                    eprintln!("xtask e2e --replay requires a script name");
                    return 2;
                };
                Mode::Replay(name)
            }
            "--world" if opts.world_id_override.is_some() => {
                eprintln!("xtask e2e accepts only one --world");
                return 2;
            }
            "--seed" if opts.seed_override.is_some() => {
                eprintln!("xtask e2e accepts only one --seed");
                return 2;
            }
            "--log-dir" if opts.log_dir.is_some() => {
                eprintln!("xtask e2e accepts only one --log-dir");
                return 2;
            }
            "--world" => {
                let Some(world) = value() else {
                    eprintln!("xtask e2e --world requires a synthetic Sim world_id");
                    return 2;
                };
                opts.world_id_override = Some(world.to_owned());
                continue;
            }
            "--seed" => {
                let Some(seed_str) = value() else {
                    eprintln!("xtask e2e --seed requires an unsigned 64-bit integer");
                    return 2;
                };
                let Ok(seed) = seed_str.parse::<u64>() else {
                    eprintln!("xtask e2e --seed: invalid u64 '{seed_str}'");
                    return 2;
                };
                opts.seed_override = Some(seed);
                continue;
            }
            "--log-dir" => {
                let Some(dir) = value() else {
                    eprintln!("xtask e2e --log-dir requires a directory path");
                    return 2;
                };
                opts.log_dir = Some(PathBuf::from(dir));
                continue;
            }
            flag if flag.starts_with('-') => {
                eprintln!("unknown `xtask e2e` flag '{flag}'");
                print_e2e_usage();
                return 2;
            }
            name => Mode::Named(name),
        };
        if mode.replace(selection).is_some() {
            eprintln!("xtask e2e requires exactly one script, --all, or --replay <name>");
            return 2;
        }
    }

    if let Some(Mode::All) = mode {
        return match run_all(repo_root, &opts) {
            Ok(all) => {
                for outcome in &all.outcomes {
                    if outcome.effective_exit_code == 0 {
                        println!(
                            "ok: {} (steps={}, passed={}, failed={}, log={}, digest={})",
                            outcome.test_id,
                            outcome.summary.steps,
                            outcome.summary.passed,
                            outcome.summary.failed,
                            outcome.log_path,
                            outcome.summary.log_digest
                        );
                    } else if let Some(msg) = &outcome.failure_message {
                        eprintln!("{msg}");
                    } else {
                        eprintln!("{} FAILED (log: {})", outcome.test_id, outcome.log_path);
                    }
                }
                println!(
                    "e2e index: {} ({} scripts)",
                    all.index_path,
                    all.entries.len()
                );
                all.exit_code
            }
            Err(err) => {
                eprintln!("{err}");
                err.exit_code()
            }
        };
    }

    if let Some(Mode::Replay(target)) = mode {
        return match replay_named(repo_root, target, &opts) {
            Ok(rep) => {
                if rep.matched && rep.outcome.effective_exit_code == 0 {
                    println!(
                        "ok: replay e2e:{} (log={}, digest={})",
                        rep.script_name, rep.outcome.log_path, rep.replayed_digest
                    );
                    0
                } else {
                    eprintln!(
                        "FAIL: replay e2e:{} (matched={}, original={}, replayed={}, log={})",
                        rep.script_name,
                        rep.matched,
                        rep.original_digest,
                        rep.replayed_digest,
                        rep.outcome.log_path
                    );
                    if rep.outcome.effective_exit_code != 0 {
                        rep.outcome.effective_exit_code
                    } else {
                        8
                    }
                }
            }
            Err(err) => {
                eprintln!("{err}");
                err.exit_code()
            }
        };
    }

    let Some(Mode::Named(name)) = mode else {
        print_e2e_usage();
        return 2;
    };

    match run_named(repo_root, name, &opts) {
        Ok(outcome) => {
            if outcome.effective_exit_code == 0 {
                println!(
                    "ok: {} (steps={}, passed={}, failed={}, log={}, digest={})",
                    outcome.test_id,
                    outcome.summary.steps,
                    outcome.summary.passed,
                    outcome.summary.failed,
                    outcome.log_path,
                    outcome.summary.log_digest
                );
            } else if let Some(msg) = &outcome.failure_message {
                eprintln!("{msg}");
            } else {
                eprintln!("{} FAILED (log: {})", outcome.test_id, outcome.log_path);
            }
            outcome.effective_exit_code
        }
        Err(err) => {
            eprintln!("{err}");
            err.exit_code()
        }
    }
}

fn print_e2e_usage() {
    eprintln!(
        "Usage: xtask e2e <name> [--world <sim-id>] [--seed <u64>] [--log-dir <dir>]\n\
                xtask e2e --all [--log-dir <dir>]\n\
                xtask e2e --replay <name> [--world <sim-id>] [--seed <u64>] [--log-dir <dir>]\n\
                xtask e2e --list"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits directly under repo root")
            .to_path_buf()
    }

    pub(super) struct TempLogDir(PathBuf);

    impl TempLogDir {
        pub(super) fn new(label: &str) -> Self {
            let n = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let dir = std::env::temp_dir().join(format!("fdcare_e2e_unit_{label}_{pid}_{n}"));
            fs::create_dir(&dir).expect("create exclusive temp log dir");
            Self(dir)
        }

        pub(super) fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempLogDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn opts_with_dir(dir: &Path) -> RunOptions {
        RunOptions {
            log_dir: Some(dir.to_path_buf()),
            verify_golden: true,
            ..RunOptions::default()
        }
    }

    #[test]
    fn serde_round_trip_every_record_kind() {
        let digest = "a".repeat(64);
        let step_plain = StepRecord {
            schema_version: E2E_LOG_SCHEMA_VERSION,
            ts: "2026-11-30T03:45:12.123Z".to_owned(),
            step_index: 0,
            test: "e2e:roundtrip".to_owned(),
            step: "step-pass".to_owned(),
            command: vec![
                "fdcare".to_owned(),
                "world".to_owned(),
                "list".to_owned(),
                "--json".to_owned(),
            ],
            world_id: "sim-rt-001".to_owned(),
            seed: 99,
            envelope_digest: digest.clone(),
            exit_code: 0,
            refusal_code: None,
            refusal_fix: None,
            duration_ms: 17,
            evidence_paths: vec![
                "evidence/gate.json".to_owned(),
                format!("{CAS_BLAKE3_PREFIX}{digest}"),
            ],
            assertions: vec![AssertionResult {
                expect: JsonValue::Bool(true),
                observed: JsonValue::Bool(true),
                ok: true,
            }],
            result: StepResult::Pass,
        };
        let line = LogRecord::Step(Box::new(step_plain.clone())).to_json_line();
        let decoded = LogRecord::from_json_line(&line).expect("decode plain step");
        assert_eq!(decoded, LogRecord::Step(Box::new(step_plain)));

        let step_refuse = StepRecord {
            schema_version: E2E_LOG_SCHEMA_VERSION,
            ts: ZERO_TS_RFC3339.to_owned(),
            step_index: 1,
            test: "e2e:roundtrip".to_owned(),
            step: "step-refuse".to_owned(),
            command: vec!["fdcare".to_owned(), "world".to_owned(), "open".to_owned()],
            world_id: "sim-rt-001".to_owned(),
            seed: 99,
            envelope_digest: digest.clone(),
            exit_code: 7,
            refusal_code: Some("FDCARE-REF-308".to_owned()),
            refusal_fix: Some("fdcare world list / \"escaped\"\\path\nline2".to_owned()),
            duration_ms: 0,
            evidence_paths: Vec::new(),
            assertions: vec![AssertionResult {
                expect: JsonValue::Int(-1),
                observed: JsonValue::Int(7),
                ok: false,
            }],
            result: StepResult::Fail,
        };
        let line_ref = LogRecord::Step(Box::new(step_refuse.clone())).to_json_line();
        let decoded_ref = LogRecord::from_json_line(&line_ref).expect("decode refusing step");
        assert_eq!(decoded_ref, LogRecord::Step(Box::new(step_refuse)));

        let summary = SummaryRecord {
            schema_version: E2E_LOG_SCHEMA_VERSION,
            test: "e2e:roundtrip".to_owned(),
            world_id: "sim-rt-001".to_owned(),
            seed: 99,
            steps: 2,
            passed: 1,
            failed: 1,
            failed_assertions: vec![FailedAssertionRef {
                step_index: 1,
                step: "step-refuse".to_owned(),
                expect: JsonValue::Int(0),
                observed: JsonValue::Int(7),
            }],
            log_digest: digest.clone(),
            replay_command: vec![
                "xtask".to_owned(),
                "e2e".to_owned(),
                "roundtrip".to_owned(),
                "--world".to_owned(),
                "sim-rt-001".to_owned(),
                "--seed".to_owned(),
                "99".to_owned(),
            ],
        };
        let line_sum = LogRecord::Summary(summary.clone()).to_json_line();
        let decoded_sum = LogRecord::from_json_line(&line_sum).expect("decode summary");
        assert_eq!(decoded_sum, LogRecord::Summary(summary));

        let index = IndexRecord {
            schema_version: E2E_LOG_SCHEMA_VERSION,
            name: "roundtrip".to_owned(),
            test: "e2e:roundtrip".to_owned(),
            world_id: "sim-rt-001".to_owned(),
            seed: 99,
            steps: 2,
            passed: 1,
            failed: 1,
            log_path: "target/test-logs/roundtrip.jsonl".to_owned(),
            log_digest: digest,
        };
        let line_idx = LogRecord::Index(index.clone()).to_json_line();
        let decoded_idx = LogRecord::from_json_line(&line_idx).expect("decode index");
        assert_eq!(decoded_idx, LogRecord::Index(index));

        // Schema rejections: bad version, unknown extra field, invalid RFC 3339 ts.
        let bad_ver = line_idx.replace("\"schema_version\":1", "\"schema_version\":2");
        assert!(LogRecord::from_json_line(&bad_ver).is_err());
        let extra_field = line_idx.replacen('{', "{\"undeclared\":1,", 1);
        assert!(LogRecord::from_json_line(&extra_field).is_err());
        let bad_ts = line.replace("2026-11-30T03:45:12.123Z", "not-a-timestamp");
        assert!(LogRecord::from_json_line(&bad_ts).is_err());
    }

    #[test]
    fn schema_digest_matches_pinned_golden() {
        let root = repo_root();
        let computed = schema_v1_digest().to_hex();
        assert_eq!(computed, E2E_LOG_SCHEMA_V1_DIGEST);

        let golden_digest =
            fs::read_to_string(root.join("xtask/tests/goldens/e2e_log_schema_v1.digest"))
                .expect("read schema digest golden");
        assert_eq!(computed, golden_digest.trim());

        let golden_json =
            fs::read_to_string(root.join("xtask/tests/goldens/e2e_log_schema_v1.json"))
                .expect("read schema json golden");
        assert_eq!(E2E_LOG_SCHEMA_V1_CANONICAL, golden_json);

        // Cross-check every serialized key of Step/Summary/Index against the schema descriptor.
        let schema_doc =
            parse_json(E2E_LOG_SCHEMA_V1_CANONICAL).expect("schema descriptor is JSON");
        let records = schema_doc
            .as_object()
            .and_then(|m| m.get("records"))
            .and_then(JsonValue::as_object)
            .expect("records object");

        let collect_declared = |kind: &str| -> BTreeSet<String> {
            let rec = records
                .get(kind)
                .and_then(JsonValue::as_object)
                .expect("record kind");
            let mut set = BTreeSet::new();
            for group in ["required", "optional"] {
                for entry in rec
                    .get(group)
                    .and_then(JsonValue::as_array)
                    .expect("field array")
                {
                    let name = entry
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(JsonValue::as_str)
                        .expect("field name");
                    set.insert(name.to_owned());
                }
            }
            set
        };

        let digest = "b".repeat(64);
        let sample_step = StepRecord {
            schema_version: 1,
            ts: ZERO_TS_RFC3339.to_owned(),
            step_index: 0,
            test: "e2e:s".to_owned(),
            step: "s".to_owned(),
            command: vec!["xtask".to_owned()],
            world_id: "sim-1".to_owned(),
            seed: 1,
            envelope_digest: digest.clone(),
            exit_code: 7,
            refusal_code: Some("FDCARE-REF-308".to_owned()),
            refusal_fix: Some("fix".to_owned()),
            duration_ms: 0,
            evidence_paths: Vec::new(),
            assertions: Vec::new(),
            result: StepResult::Pass,
        };
        let step_keys: BTreeSet<String> = parse_json(&sample_step.to_json_line())
            .expect("parse step")
            .as_object()
            .expect("obj")
            .keys()
            .cloned()
            .collect();
        assert_eq!(step_keys, collect_declared("step"));

        let sample_summary = SummaryRecord {
            schema_version: 1,
            test: "e2e:s".to_owned(),
            world_id: "sim-1".to_owned(),
            seed: 1,
            steps: 1,
            passed: 1,
            failed: 0,
            failed_assertions: Vec::new(),
            log_digest: digest.clone(),
            replay_command: vec!["xtask".to_owned(), "e2e".to_owned(), "s".to_owned()],
        };
        let sum_keys: BTreeSet<String> = parse_json(&sample_summary.to_json_line())
            .expect("parse summary")
            .as_object()
            .expect("obj")
            .keys()
            .cloned()
            .collect();
        assert_eq!(sum_keys, collect_declared("summary"));

        let sample_index = IndexRecord {
            schema_version: 1,
            name: "s".to_owned(),
            test: "e2e:s".to_owned(),
            world_id: "sim-1".to_owned(),
            seed: 1,
            steps: 1,
            passed: 1,
            failed: 0,
            log_path: "target/test-logs/s.jsonl".to_owned(),
            log_digest: digest,
        };
        let idx_keys: BTreeSet<String> = parse_json(&sample_index.to_json_line())
            .expect("parse index")
            .as_object()
            .expect("obj")
            .keys()
            .cloned()
            .collect();
        assert_eq!(idx_keys, collect_declared("index"));
    }

    #[test]
    fn timing_zeroed_determinism_two_runs_byte_identical() {
        let root = repo_root();
        let d1 = TempLogDir::new("det1");
        let d2 = TempLogDir::new("det2");
        let r1 = run_named(&root, "harness-selftest", &opts_with_dir(d1.path())).expect("run 1");
        let r2 = run_named(&root, "harness-selftest", &opts_with_dir(d2.path())).expect("run 2");

        assert_eq!(r1.summary.log_digest, r2.summary.log_digest);
        let raw1 = fs::read_to_string(&r1.full_log_path).expect("read log 1");
        let raw2 = fs::read_to_string(&r2.full_log_path).expect("read log 2");
        let z1 = zero_timing_fields(&raw1).expect("zero 1");
        let z2 = zero_timing_fields(&raw2).expect("zero 2");
        assert_eq!(z1, z2, "timing-zeroed re-runs must be byte-identical");
    }

    #[test]
    fn payload_over_4kib_goes_to_cas() {
        let root = repo_root();
        let tmp = TempLogDir::new("cas");
        let script = Script {
            name: "cas-spill-test".to_owned(),
            description: "Spills >4 KiB payload to CAS".to_owned(),
            world_id: "sim-cas-001".to_owned(),
            seed: 11,
            steps: vec![Step::new(
                "emit-8k",
                vec![
                    "xtask".to_owned(),
                    "e2e-probe".to_owned(),
                    "large-payload".to_owned(),
                    "8192".to_owned(),
                ],
                Expect::ok()
                    .with_evidence(PathPat::CasDigest)
                    .with_json_path("/ok", JsonValue::Bool(true))
                    .expect("ptr"),
            )],
            expected_failed_steps: 0,
            golden_log_relpath: None,
        };

        let outcome = run_script(&root, &script, &opts_with_dir(tmp.path())).expect("run cas");
        assert_eq!(outcome.effective_exit_code, 0);
        assert_eq!(outcome.steps.len(), 1);
        let cas_ref = outcome.steps[0]
            .evidence_paths
            .iter()
            .find(|p| p.starts_with(CAS_BLAKE3_PREFIX))
            .expect("step must log a cas:blake3:<hex> reference");

        let stored =
            verify_cas_object(tmp.path(), cas_ref).expect("CAS object must exist & verify");
        assert!(
            stored.len() > CAS_INLINE_THRESHOLD_BYTES,
            "stored CAS payload must exceed 4 KiB"
        );

        let log_raw = fs::read_to_string(&outcome.full_log_path).expect("read log");
        let first_line = log_raw.lines().next().expect("step line");
        assert!(
            first_line.len() < 2048,
            "raw >4 KiB payload must not be inlined in JSONL record (got {} bytes)",
            first_line.len()
        );
    }

    #[test]
    fn cas_concurrent_writers_publish_one_reusable_object() {
        let tmp = TempLogDir::new("cas-writers");
        let bytes = vec![b'x'; CAS_INLINE_THRESHOLD_BYTES * 2];
        let ready = std::sync::Barrier::new(4);
        let writes = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        ready.wait();
                        store_cas_object(tmp.path(), &bytes).expect("publish payload")
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|t| t.join().expect("writer"))
                .collect::<Vec<_>>()
        });
        let (reference, path) = store_cas_object(tmp.path(), &bytes).expect("reuse payload");
        assert!(writes.iter().all(|(r, p)| r == &reference && p == &path));
        assert_eq!(
            verify_cas_object(tmp.path(), &reference).expect("verify"),
            bytes
        );
        let shard = path.parent().expect("CAS shard");
        assert_eq!(fs::read_dir(shard).expect("read shard").count(), 1);
    }

    #[test]
    fn cas_refuses_invalid_references_and_preserves_damaged_objects() {
        use std::io::Write;

        let source = TempLogDir::new("cas-source");
        let bytes = vec![b'x'; CAS_INLINE_THRESHOLD_BYTES + 1];
        let (reference, path) = store_cas_object(source.path(), &bytes).expect("write source");
        let rel = path.strip_prefix(source.path()).expect("under test log");
        let damaged = TempLogDir::new("cas-damaged");
        for invalid in [
            "cas:other:unknown".to_owned(),
            format!("{CAS_BLAKE3_PREFIX}../outside"),
            format!("{CAS_BLAKE3_PREFIX}{}", "A".repeat(64)),
            format!("{CAS_BLAKE3_PREFIX}{}", "0".repeat(63)),
        ] {
            assert!(matches!(
                verify_cas_object(damaged.path(), &invalid),
                Err(LogError::SchemaViolation { .. })
            ));
        }
        assert!(verify_cas_object(damaged.path(), &reference).is_err());
        assert!(!damaged.path().join("cas").exists());
        let wrong_path = damaged.path().join(rel);
        let wrong = vec![b'y'; bytes.len()];
        fs::create_dir_all(wrong_path.parent().expect("shard")).expect("create shard");
        fs::File::create_new(&wrong_path)
            .and_then(|mut f| f.write_all(&wrong))
            .expect("plant different bytes of equal length");
        assert!(verify_cas_object(damaged.path(), &reference).is_err());
        assert!(store_cas_object(damaged.path(), &bytes).is_err());
        assert_eq!(fs::read(&wrong_path).expect("original damage"), wrong);

        let directory = TempLogDir::new("cas-directory");
        fs::create_dir_all(directory.path().join(rel)).expect("directory at object path");
        assert!(verify_cas_object(directory.path(), &reference).is_err());
        assert!(store_cas_object(directory.path(), &bytes).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn cas_rejects_linked_payloads_and_shards_even_with_matching_bytes() {
        use std::os::unix::fs::symlink;

        let source = TempLogDir::new("cas-link-source");
        let bytes = vec![b'z'; CAS_INLINE_THRESHOLD_BYTES + 1];
        let (reference, path) = store_cas_object(source.path(), &bytes).expect("write source");
        let rel = path.strip_prefix(source.path()).expect("under source");
        for component in rel.ancestors().take_while(|p| !p.as_os_str().is_empty()) {
            let tmp = TempLogDir::new("cas-link");
            let link = tmp.path().join(component);
            fs::create_dir_all(link.parent().expect("parent")).expect("create parent");
            symlink(source.path().join(component), &link).expect("plant link");
            assert!(
                verify_cas_object(tmp.path(), &reference).is_err(),
                "{component:?}"
            );
            assert!(
                store_cas_object(tmp.path(), &bytes).is_err(),
                "{component:?}"
            );
            assert!(link.is_symlink());
        }
        assert_eq!(
            verify_cas_object(source.path(), &reference).expect("source"),
            bytes
        );
    }

    #[test]
    fn shell_string_argv_is_rejected() {
        let bad_cases: Vec<Vec<String>> = vec![
            vec!["sh".into(), "-c".into(), "true".into()],
            vec!["/bin/bash".into(), "-lc".into(), "echo hi".into()],
            vec!["fdcare world list --json".into()],
            vec!["env".into(), "sh".into(), "-c".into(), "true".into()],
            vec!["xtask; rm -rf /".into()],
            vec![],
        ];
        for argv in &bad_cases {
            let err = validate_argv(argv).expect_err("shell-string argv must be rejected");
            assert_eq!(err.refusal_code, "FDCARE-REF-526");
        }

        // Also verify running a script with a shell-string step records fail without spawning.
        let root = repo_root();
        let tmp = TempLogDir::new("shell-reject");
        let script = Script {
            name: "shell-negative".to_owned(),
            description: "Rejects shell string argv".to_owned(),
            world_id: "sim-shell-001".to_owned(),
            seed: 5,
            steps: vec![Step::new(
                "bad-shell",
                vec!["sh".into(), "-c".into(), "echo nope".into()],
                Expect::ok(),
            )],
            expected_failed_steps: 0,
            golden_log_relpath: None,
        };
        let outcome = run_script(&root, &script, &opts_with_dir(tmp.path())).expect("run");
        assert_ne!(outcome.effective_exit_code, 0);
        assert_eq!(outcome.steps[0].result, StepResult::Fail);
        assert_eq!(
            outcome.steps[0].refusal_code.as_deref(),
            Some("FDCARE-REF-526")
        );
    }

    #[test]
    fn refusal_without_fix_text_fails() {
        let root = repo_root();
        let tmp = TempLogDir::new("refuse-nofix");
        let script = Script {
            name: "refuse-missing-fix".to_owned(),
            description: "Refusal without refusal_fix must fail".to_owned(),
            world_id: "sim-ref-001".to_owned(),
            seed: 13,
            steps: vec![Step::new(
                "refuse-without-fix",
                vec![
                    "xtask".into(),
                    "e2e-probe".into(),
                    "refuse-no-fix".into(),
                    "FDCARE-REF-308".into(),
                ],
                Expect::ok()
                    .with_exit(7)
                    .with_refusal(RefusalCode::from_u16(308)),
            )],
            expected_failed_steps: 0,
            golden_log_relpath: None,
        };
        let outcome = run_script(&root, &script, &opts_with_dir(tmp.path())).expect("run");
        assert_ne!(outcome.effective_exit_code, 0);
        assert_eq!(outcome.steps[0].result, StepResult::Fail);
        assert_eq!(
            outcome.steps[0].refusal_code.as_deref(),
            Some("FDCARE-REF-308")
        );
        assert!(outcome.steps[0].refusal_fix.is_none());
        assert!(
            outcome.steps[0]
                .assertions
                .iter()
                .any(|a| !a.ok && a.expect.to_canonical_json().contains("refusal_fix_present"))
        );
    }

    #[test]
    fn missing_evidence_path_fails_and_continues_collecting() {
        let root = repo_root();
        let tmp = TempLogDir::new("missing-ev");
        let script = Script {
            name: "missing-evidence".to_owned(),
            description: "Missing evidence fails step 0 and still collects step 1".to_owned(),
            world_id: "sim-ev-001".to_owned(),
            seed: 17,
            steps: vec![
                Step::new(
                    "step-missing-ev",
                    vec!["xtask".into(), "e2e-probe".into(), "pass".into()],
                    Expect::ok()
                        .with_evidence(PathPat::Exact("evidence/does-not-exist.json".into())),
                ),
                Step::new(
                    "step-after-failure",
                    vec!["xtask".into(), "e2e-probe".into(), "pass".into()],
                    Expect::ok().with_evidence(PathPat::Exact("evidence/pass-gate.json".into())),
                ),
            ],
            expected_failed_steps: 0,
            golden_log_relpath: None,
        };
        let outcome = run_script(&root, &script, &opts_with_dir(tmp.path())).expect("run");
        assert_ne!(outcome.effective_exit_code, 0);
        assert_eq!(outcome.summary.steps, 2);
        assert_eq!(outcome.summary.passed, 1);
        assert_eq!(outcome.summary.failed, 1);
        assert_eq!(outcome.steps[0].result, StepResult::Fail);
        assert_eq!(outcome.steps[1].result, StepResult::Pass);
        let msg = outcome
            .failure_message
            .as_deref()
            .expect("failure message printed");
        assert!(
            msg.contains("missing-evidence.jsonl"),
            "failure diagnostic must cite log path: {msg}"
        );
        assert!(msg.contains("\n  step-missing-ev: expected "), "{msg}");
        assert!(!msg.contains("step-after-failure"), "{msg}");
    }

    #[test]
    fn replay_reruns_from_summary_replay_command() {
        let root = repo_root();
        let tmp = TempLogDir::new("replay");
        let opts = opts_with_dir(tmp.path());
        let first = run_named(&root, "harness-selftest", &opts).expect("initial run");
        let replayed = replay_named(&root, "harness-selftest", &opts).expect("replay");

        assert!(replayed.matched);
        assert_eq!(replayed.original_digest, first.summary.log_digest);
        assert_eq!(replayed.replayed_digest, first.summary.log_digest);
        assert_eq!(replayed.outcome.effective_exit_code, 0);
    }

    #[test]
    fn replay_checks_each_record_before_creating_a_sandbox() {
        let root = repo_root();
        let source = TempLogDir::new("replay-source");
        let run = run_named(&root, "harness-selftest", &opts_with_dir(source.path())).unwrap();
        assert_eq!(run.effective_exit_code, 0);
        let reject = |steps: &[StepRecord], mut summary: SummaryRecord| {
            // The digest and the order of the indices are valid independently
            // of the disagreement between the step, invocation and summary.
            summary.log_digest = compute_log_digest(steps).to_hex();
            let text = render_test_log(steps, &summary);
            parse_test_log(&text).expect("structurally valid v1 log");
            let dir = TempLogDir::new("replay-input");
            let path = dir.path().join("harness-selftest.jsonl");
            fs::write(&path, &text).unwrap();
            let err = replay_named(&root, "harness-selftest", &opts_with_dir(dir.path()))
                .expect_err("inconsistent record must stop replay");
            assert_eq!(
                (err.refusal_code(), err.exit_code()),
                (Some("FDCARE-REF-526"), 8)
            );
            assert_eq!(fs::read_to_string(path).unwrap(), text);
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        };
        let change = |edit: fn(&mut StepRecord)| {
            let mut steps = run.steps.clone();
            edit(&mut steps[1]);
            reject(&steps, run.summary.clone());
        };
        change(|s| s.test.push_str("-other"));
        change(|s| s.world_id.push_str("-other"));
        change(|s| s.seed += 1);
        change(|s| s.step.push_str("-other"));
        change(|s| s.command.push("--extra".into()));
        change(|s| s.result = StepResult::Pass);
        change(|s| s.assertions.clear());
        let mut reordered = run.steps.clone();
        reordered.swap(0, 2);
        reordered[0].step_index = 0;
        reordered[2].step_index = 2;
        reject(&reordered, run.summary.clone());
        let mut shortened = run.summary.clone();
        shortened.steps -= 1;
        shortened.passed -= 1;
        reject(&run.steps[..2], shortened);
        let mut swapped = run.summary.clone();
        swapped.failed_assertions[0].step_index = 0;
        reject(&run.steps, swapped);
    }

    #[test]
    fn replay_honors_recorded_overrides_without_relaxing_the_golden() {
        let root = repo_root();
        let tmp = TempLogDir::new("replay-overrides");
        let opts = opts_with_dir(tmp.path());
        let custom = RunOptions {
            world_id_override: Some("sim-replay-008".into()),
            seed_override: Some(91),
            ..opts.clone()
        };
        let run = run_named(&root, "harness-selftest", &custom).unwrap();
        assert!(!run.golden_verified);
        for requested in [&opts, &custom] {
            let replay = replay_named(&root, "e2e:harness-selftest", requested).unwrap();
            assert!(replay.matched);
            assert_eq!(replay.outcome.summary, run.summary);
            assert!(!replay.outcome.golden_verified);
            assert_ne!(replay.outcome.effective_exit_code, 0);
        }
    }

    #[test]
    fn unknown_script_name_refuses_with_registered_list() {
        let root = repo_root();
        let tmp = TempLogDir::new("unknown");
        let err = run_named(&root, "nonexistent-script", &opts_with_dir(tmp.path()))
            .expect_err("unknown script must refuse");
        match err {
            HarnessError::UnknownScript(u) => {
                assert_eq!(u.refusal_code, "FDCARE-REF-346");
                assert_eq!(u.exit_code, 2);
                assert_eq!(u.registered, registered_script_names());
                for name in registered_script_names() {
                    assert!(
                        u.fix.contains(&name),
                        "fix hint must list registered script '{name}': {}",
                        u.fix
                    );
                }
            }
            other => panic!("expected UnknownScript error, got {other:?}"),
        }
    }

    #[test]
    fn planted_negative_network_attempt_is_denied_and_fails_run() {
        let root = repo_root();
        let tmp = TempLogDir::new("net-deny");

        // 1. Pre-spawn guard denies network clients and remote URLs.
        let pre_err = validate_argv(&["curl".into(), "https://example.com".into()])
            .expect_err("curl must be denied");
        assert_eq!(pre_err.refusal_code, "FDCARE-REF-522");
        let url_err = validate_argv(&["xtask".into(), "https://example.com/api".into()])
            .expect_err("remote URL must be denied");
        assert_eq!(url_err.refusal_code, "FDCARE-REF-522");

        // 2. Runtime planted negative step attempting to open a real socket fails the run.
        let script = Script {
            name: "planted-network".to_owned(),
            description: "Planted negative step opening a socket".to_owned(),
            world_id: "sim-net-001".to_owned(),
            seed: 23,
            steps: vec![Step::new(
                "try-open-socket",
                vec!["xtask".into(), "e2e-probe".into(), "try-network".into()],
                Expect::ok(),
            )],
            expected_failed_steps: 0,
            golden_log_relpath: None,
        };
        let outcome = run_script(&root, &script, &opts_with_dir(tmp.path())).expect("run");
        assert_ne!(outcome.effective_exit_code, 0);
        assert_eq!(outcome.steps[0].result, StepResult::Fail);
        assert_eq!(
            outcome.steps[0].refusal_code.as_deref(),
            Some("FDCARE-REF-522")
        );
    }

    #[test]
    fn planted_negative_sealed_truth_read_is_denied_and_fails_run() {
        let root = repo_root();
        let tmp = TempLogDir::new("truth-deny");

        // 1. Pre-spawn guard denies explicit sealed-truth path or flag.
        let pre_err = validate_argv(&[
            "xtask".into(),
            "e2e-probe".into(),
            "sealed_truth/truth.sealed".into(),
        ])
        .expect_err("sealed truth arg must be denied");
        assert_eq!(pre_err.refusal_code, "FDCARE-REF-601");

        // 2. Runtime planted negative step attempting to open sibling sealed_truth/truth.sealed
        // is blocked by OS boundary (and canary leak scanner) and fails with FDCARE-REF-601.
        let script = Script {
            name: "planted-sealed-truth".to_owned(),
            description: "Planted negative step attempting to read sealed truth".to_owned(),
            world_id: "sim-truth-001".to_owned(),
            seed: 29,
            steps: vec![Step::new(
                "try-read-sealed-truth",
                vec!["xtask".into(), "e2e-probe".into(), "try-read-truth".into()],
                Expect::ok(),
            )],
            expected_failed_steps: 0,
            golden_log_relpath: None,
        };
        let outcome = run_script(&root, &script, &opts_with_dir(tmp.path())).expect("run");
        assert_ne!(outcome.effective_exit_code, 0);
        assert_eq!(outcome.steps[0].result, StepResult::Fail);
        assert_eq!(
            outcome.steps[0].refusal_code.as_deref(),
            Some("FDCARE-REF-601")
        );
    }

    #[test]
    fn pii_and_real_world_are_refused() {
        let real_err = validate_world_id("real-prod").expect_err("Real world must refuse");
        assert_eq!(real_err.refusal_code, "FDCARE-REF-325");

        let pii_err = validate_argv(&["xtask".into(), "123-45-6789".into()])
            .expect_err("SSN in argv must refuse");
        assert_eq!(pii_err.refusal_code, "FDCARE-REF-212");

        let email_err = validate_argv(&["xtask".into(), "jane.doe@example.org".into()])
            .expect_err("email in argv must refuse");
        assert_eq!(email_err.refusal_code, "FDCARE-REF-212");
    }

    #[test]
    fn harness_selftest_matches_checked_in_golden() {
        let root = repo_root();
        let tmp = TempLogDir::new("selftest-golden");
        let outcome = run_named(&root, "harness-selftest", &opts_with_dir(tmp.path()))
            .expect("run harness-selftest");

        assert_eq!(outcome.effective_exit_code, 0);
        assert!(outcome.golden_verified);
        // Step 1 is expected-negative: harness must record fail + nonzero raw exit + cite log path.
        assert_ne!(outcome.raw_exit_code, 0);
        assert_eq!(outcome.summary.steps, 3);
        assert_eq!(outcome.summary.passed, 2);
        assert_eq!(outcome.summary.failed, 1);
        assert_eq!(outcome.steps[0].result, StepResult::Pass);
        assert_eq!(outcome.steps[1].result, StepResult::Fail);
        assert_eq!(outcome.steps[1].exit_code, 1);
        assert_eq!(outcome.steps[2].result, StepResult::Pass);
        assert_eq!(
            outcome.steps[2].refusal_code.as_deref(),
            Some("FDCARE-REF-308")
        );
        assert!(outcome.steps[2].refusal_fix.is_some());
        assert!(
            outcome
                .failure_message
                .as_deref()
                .is_some_and(|m| m.contains("harness-selftest.jsonl"))
        );

        let actual = fs::read_to_string(&outcome.full_log_path).expect("read selftest log");
        let normalized = zero_timing_fields(&actual).expect("zero timing");
        let golden = fs::read_to_string(root.join("xtask/tests/goldens/harness_selftest.jsonl"))
            .expect("read checked-in golden");
        assert_eq!(normalized, golden);
    }

    #[test]
    fn stdin_is_forwarded_deterministically() {
        let root = repo_root();
        let tmp = TempLogDir::new("stdin");
        let payload = b"synthetic-sim-input-42".to_vec();
        let expected_digest = fdcare_core::ids::Digest32::blake3(&payload).to_hex();
        let script = Script {
            name: "stdin-test".to_owned(),
            description: "Forwards step stdin deterministically".to_owned(),
            world_id: "sim-stdin-001".to_owned(),
            seed: 3,
            steps: vec![
                Step::new(
                    "echo-stdin",
                    vec!["xtask".into(), "e2e-probe".into(), "echo-stdin".into()],
                    Expect::ok()
                        .with_json_path("/bytes", JsonValue::Int(payload.len() as i128))
                        .and_then(|e| {
                            e.with_json_path("/stdin_digest", JsonValue::str(expected_digest))
                        })
                        .expect("ptrs"),
                )
                .with_stdin(payload),
            ],
            expected_failed_steps: 0,
            golden_log_relpath: None,
        };
        let outcome = run_script(&root, &script, &opts_with_dir(tmp.path())).expect("run stdin");
        assert_eq!(outcome.effective_exit_code, 0);
    }
}
