//! Sealed Sim world sandbox, network-denied process runner, >4 KiB CAS spilling,
//! assertion evaluation, `--all` index writer, `--replay` runner, and `e2e-probe` helper
//! (`fdc-program-upi.1.2`, plan §41.1).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use fdcare_core::ids::Digest32;

use crate::e2e::log::{
    AssertionResult, CAS_INLINE_THRESHOLD_BYTES, E2E_LOG_SCHEMA_VERSION, FailedAssertionRef,
    IndexRecord, JsonValue, LogError, StepRecord, StepResult, SummaryRecord, compute_log_digest,
    now_rfc3339_utc, parse_json, parse_test_log, render_test_log, store_cas_object,
    verify_cas_object, zero_timing_fields,
};
use crate::e2e::script::{
    Script, ScriptViolation, UnknownScriptError, contains_pii_text, find_script,
    registered_scripts, validate_argv, validate_world_id,
};

static SANDBOX_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Execution options for `run_script`, `run_named`, `run_all`, and `replay_named`.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    /// Override output directory for `.jsonl` logs and CAS (defaults to `<repo_root>/target/test-logs`).
    pub log_dir: Option<PathBuf>,
    /// Override the script's default synthetic Sim `world_id`.
    pub world_id_override: Option<String>,
    /// Override the script's default deterministic `seed`.
    pub seed_override: Option<u64>,
    /// Explicit path to compiled `xtask` binary (e.g. `CARGO_BIN_EXE_xtask`).
    /// When a script uses xtask, a missing explicit selection fails before any step.
    pub xtask_bin: Option<PathBuf>,
    /// Explicit path to compiled `fdcare` binary (e.g. `CARGO_BIN_EXE_fdcare`).
    pub fdcare_bin: Option<PathBuf>,
    /// When true (default via `RunOptions::standard()`), verifies any configured checked-in golden log.
    pub verify_golden: bool,
}

impl RunOptions {
    /// Default production/CLI options (golden verification enabled).
    #[must_use]
    pub fn standard() -> Self {
        Self {
            verify_golden: true,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn resolved_log_dir(&self, repo_root: &Path) -> PathBuf {
        self.log_dir
            .clone()
            .unwrap_or_else(|| repo_root.join("target").join("test-logs"))
    }
}

/// Top-level error returned when harness orchestration itself refuses or cannot proceed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessError {
    UnknownScript(UnknownScriptError),
    Violation(ScriptViolation),
    Log(LogError),
    Io { path: String, message: String },
    Replay(String),
}

impl HarnessError {
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::UnknownScript(e) => e.exit_code,
            Self::Violation(v) => v.exit_code,
            Self::Log(_) | Self::Replay(_) => 8,
            Self::Io { .. } => 5,
        }
    }

    #[must_use]
    pub fn refusal_code(&self) -> Option<&'static str> {
        match self {
            Self::UnknownScript(e) => Some(e.refusal_code),
            Self::Violation(v) => Some(v.refusal_code),
            Self::Log(_) | Self::Replay(_) => Some("FDCARE-REF-526"),
            Self::Io { .. } => None,
        }
    }
}

impl fmt::Display for HarnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownScript(e) => write!(f, "{e}"),
            Self::Violation(v) => write!(f, "{v}"),
            Self::Log(e) => write!(f, "{e}"),
            Self::Io { path, message } => write!(f, "I/O error at '{path}': {message}"),
            Self::Replay(msg) => write!(f, "FDCARE-REF-526 replay error: {msg}"),
        }
    }
}

impl std::error::Error for HarnessError {}

impl From<UnknownScriptError> for HarnessError {
    fn from(e: UnknownScriptError) -> Self {
        Self::UnknownScript(e)
    }
}

impl From<ScriptViolation> for HarnessError {
    fn from(v: ScriptViolation) -> Self {
        Self::Violation(v)
    }
}

impl From<LogError> for HarnessError {
    fn from(e: LogError) -> Self {
        Self::Log(e)
    }
}

/// Complete outcome of running a single e2e script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    pub script_name: String,
    pub test_id: String,
    pub log_path: String,
    pub full_log_path: PathBuf,
    pub steps: Vec<StepRecord>,
    pub summary: SummaryRecord,
    /// Raw exit code derived strictly from step failures (nonzero whenever `summary.failed > 0`).
    pub raw_exit_code: i32,
    /// Effective CLI exit code (`0` when `summary.failed == script.expected_failed_steps` and
    /// golden verification passes; nonzero otherwise).
    pub effective_exit_code: i32,
    pub golden_verified: bool,
    /// For each step, what `fdcare` added to its trace files in the sandbox. Not part of the log.
    pub traces: Vec<Vec<String>>,
    /// Diagnostic failure message (always cites `log_path` when `raw_exit_code != 0` or
    /// `effective_exit_code != 0`).
    pub failure_message: Option<String>,
}

/// Complete outcome of `xtask e2e --all`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllRunOutcome {
    pub index_path: String,
    pub full_index_path: PathBuf,
    pub entries: Vec<IndexRecord>,
    pub outcomes: Vec<RunOutcome>,
    pub exit_code: i32,
}

/// Outcome of `xtask e2e --replay <name>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayOutcome {
    pub script_name: String,
    pub original_digest: String,
    pub replayed_digest: String,
    pub matched: bool,
    pub outcome: RunOutcome,
}

/// Run one registered e2e script by name.
pub fn run_named(
    repo_root: &Path,
    name: &str,
    opts: &RunOptions,
) -> Result<RunOutcome, HarnessError> {
    let script = find_script(name)?;
    run_script(repo_root, &script, opts)
}

/// Has `fdcare` add digests of what it was asked and answered to its trace. Scenarios are synthetic
/// throughout, so this key hides nothing; an operator's log has no digests unless they set their own.
pub(crate) const TRACE_KEY: (&str, &str) = ("FDCARE_TRACE_KEY", "sim-harness");

/// What was added since the last call to the `fdcare-trace.jsonl` files under `dir`, wherever a
/// fixture put them. A trace that cannot be read adds nothing, so what ran in it goes unproven.
fn new_trace_lines(dir: &Path, read: &mut BTreeMap<PathBuf, usize>) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            out.extend(new_trace_lines(&path, read));
        } else if kind.is_file()
            && entry.file_name() == "fdcare-trace.jsonl"
            && let Ok(text) = fs::read_to_string(&path)
        {
            let lines: Vec<&str> = text.lines().collect();
            let before = read.insert(path, lines.len()).unwrap_or(0);
            out.extend(lines.iter().skip(before).map(|line| (*line).to_owned()));
        }
    }
    out
}

/// Run every registered e2e script and write `target/test-logs/INDEX.jsonl`.
pub fn run_all(repo_root: &Path, opts: &RunOptions) -> Result<AllRunOutcome, HarnessError> {
    let scripts = registered_scripts();
    let log_dir = opts.resolved_log_dir(repo_root);

    // Leave directory creation to the first validated run (or the index
    // writer for an empty registry). A rejected batch must leave no output.
    let mut entries = Vec::with_capacity(scripts.len());
    let mut outcomes = Vec::with_capacity(scripts.len());
    let mut exit_code = 0;

    for script in &scripts {
        let outcome = run_script(repo_root, script, opts)?;
        if outcome.effective_exit_code != 0 && exit_code == 0 {
            exit_code = outcome.effective_exit_code;
        }
        entries.push(IndexRecord {
            schema_version: E2E_LOG_SCHEMA_VERSION,
            name: script.name.clone(),
            test: outcome.test_id.clone(),
            world_id: outcome.summary.world_id.clone(),
            seed: outcome.summary.seed,
            steps: outcome.summary.steps,
            passed: outcome.summary.passed,
            failed: outcome.summary.failed,
            log_path: outcome.log_path.clone(),
            log_digest: outcome.summary.log_digest.clone(),
        });
        outcomes.push(outcome);
    }

    let mut index_jsonl = String::new();
    for entry in &entries {
        index_jsonl.push_str(&entry.to_json_line());
        index_jsonl.push('\n');
    }
    let full_index_path = log_dir.join("INDEX.jsonl");
    write_atomic(&full_index_path, index_jsonl.as_bytes())?;
    let index_path = display_relative_path(repo_root, &full_index_path);

    Ok(AllRunOutcome {
        index_path,
        full_index_path,
        entries,
        outcomes,
        exit_code,
    })
}

/// Replay the requested registered script after checking its log and recorded
/// invocation. A different result must leave the comparison baseline intact.
pub fn replay_named(
    repo_root: &Path,
    name: &str,
    opts: &RunOptions,
) -> Result<ReplayOutcome, HarnessError> {
    let script = find_script(name)?;
    let log_dir = opts.resolved_log_dir(repo_root);
    let log_file = log_dir.join(format!("{}.jsonl", script.name));
    let raw = fs::read_to_string(&log_file).map_err(|e| HarnessError::Io {
        path: log_file.display().to_string(),
        message: format!("cannot read log to replay: {e}"),
    })?;
    let (steps, summary) = parse_test_log(&raw)?;
    check_replay(&script, &steps, &summary, opts)?;

    // Persisted payloads belong to the original run. Check them before a fresh
    // step could silently recreate a missing object. Relative sandbox paths
    // are ephemeral and their evidence assertions run again with each step.
    let mut checked = BTreeSet::new();
    for step in &steps {
        for path in &step.evidence_paths {
            if path.starts_with("cas:") && checked.insert(path) {
                verify_cas_object(&log_dir, path).map_err(|e| {
                    HarnessError::Replay(format!(
                        "{}: cannot verify CAS evidence for {}: {e}",
                        script.name, step.step
                    ))
                })?;
            }
        }
    }

    let mut replay_opts = opts.clone();
    replay_opts.world_id_override = Some(summary.world_id);
    replay_opts.seed_override = Some(summary.seed);
    let original_digest = summary.log_digest;
    let outcome = execute_script(repo_root, &script, &replay_opts, Some(&original_digest))?;
    let replayed_digest = outcome.summary.log_digest.clone();
    let matched = original_digest == replayed_digest;

    Ok(ReplayOutcome {
        script_name: script.name,
        original_digest,
        replayed_digest,
        matched,
        outcome,
    })
}

fn replay_command(script: &Script, world: &str, seed: u64) -> Vec<String> {
    vec![
        "xtask".to_owned(),
        "e2e".to_owned(),
        script.name.clone(),
        "--world".to_owned(),
        world.to_owned(),
        "--seed".to_owned(),
        seed.to_string(),
    ]
}

fn results(steps: &[StepRecord]) -> (usize, usize, Vec<FailedAssertionRef>) {
    let passed = steps
        .iter()
        .filter(|s| s.result == StepResult::Pass)
        .count();
    let mut failures = Vec::new();
    for s in steps {
        for a in &s.assertions {
            if !a.ok {
                failures.push(FailedAssertionRef {
                    step_index: s.step_index,
                    step: s.step.clone(),
                    expect: a.expect.clone(),
                    observed: a.observed.clone(),
                });
            }
        }
    }
    (passed, steps.len() - passed, failures)
}

// FMT-E2E-LOG-1 covers the timing-zeroed steps with its digest. Check the
// summary separately, before creating a sandbox or starting a child.
fn check_replay(
    script: &Script,
    steps: &[StepRecord],
    summary: &SummaryRecord,
    opts: &RunOptions,
) -> Result<(), HarnessError> {
    let mismatch =
        |field: &str| HarnessError::Replay(format!("{}: inconsistent {field}", script.name));
    validate_argv(&summary.replay_command)?;
    validate_world_id(&summary.world_id)?;
    if let [_, _, _, _, world, _, _] = summary.replay_command.as_slice() {
        validate_world_id(world)?;
    }
    if let Some(world) = &opts.world_id_override {
        validate_world_id(world)?;
        if world != &summary.world_id {
            return Err(mismatch("requested world"));
        }
    }
    if opts.seed_override.is_some_and(|seed| seed != summary.seed) {
        return Err(mismatch("requested seed"));
    }
    if summary.test != script.test_id() {
        return Err(mismatch("summary.test"));
    }
    if summary.replay_command != replay_command(script, &summary.world_id, summary.seed) {
        return Err(mismatch("summary.replay_command"));
    }
    if steps.len() != script.steps.len() || summary.steps != steps.len() {
        return Err(mismatch("step count"));
    }
    for (step, spec) in steps.iter().zip(&script.steps) {
        if step.test != summary.test
            || step.world_id != summary.world_id
            || step.seed != summary.seed
            || step.step != spec.name
            || step.command != spec.argv
            || step.assertions.is_empty()
            || (step.result == StepResult::Pass) != step.assertions.iter().all(|a| a.ok)
        {
            return Err(mismatch(&format!(
                "step {} ({})",
                step.step_index, spec.name
            )));
        }
    }
    let (passed, failed, failures) = results(steps);
    if summary.passed != passed || summary.failed != failed || summary.failed_assertions != failures
    {
        return Err(mismatch("summary results"));
    }
    Ok(())
}

/// Execute an arbitrary [`Script`] against a fresh isolated sealed Sim world `(world_id, seed)`,
/// recording every step and the final `summary` record to `<log_dir>/<script.name>.jsonl`.
pub fn run_script(
    repo_root: &Path,
    script: &Script,
    opts: &RunOptions,
) -> Result<RunOutcome, HarnessError> {
    execute_script(repo_root, script, opts, None)
}

/// The lab writes the initial partition or advances the synthetic source
/// in these phases. A read or a diagnostic against an existing partition
/// does not need a writer.
fn read_uses_lab(argv: &[String]) -> bool {
    let [tool, driver, phase, ..] = argv else {
        return false;
    };
    tool == "xtask"
        && matches!(
            (driver.as_str(), phase.as_str()),
            ("m0-reads-fixture", "seed" | "demand-navigation")
                | (
                    "m0-reads-custody-fixture"
                        | "m0-reads-law-fixture"
                        | "linked-reads-fixture"
                        | "forecast-register-fixture",
                    "seed"
                )
                | ("skeleton-m0-fixture", "seed-and-run")
                | ("statcan-stale-fixture", "seed" | "new-release")
                | (
                    "atlas-fixture",
                    "seed" | "seed-national" | "seed-places" | "seed-reads" | "renders"
                )
                | (
                    "wp13-m0",
                    "register-restart-m0" | "register-operation-retry" | "holding-recovery"
                )
                | ("wp38-m0", "bd226-skeleton-v0")
        )
}

// This driver launches read fixtures and public-reproduce concurrently.
// Resolve their writers in the parent before any of the scenarios start.
fn runs_verb_scenarios(argv: &[String]) -> bool {
    matches!(argv, [tool, driver, ..] if tool == "xtask" && driver == "m0-verb-behavior")
}

// Only these anchor phases run `fdcare doctor`. The receipt fixtures and
// gate audit can run with the local SimWitness alone.
fn runs_anchor_doctor(argv: &[String]) -> bool {
    matches!(argv, [tool, driver, sub, phase, ..]
        if tool == "xtask" && driver == "anchor" && sub == "e2e-fixture"
            && matches!(phase.as_str(), "doctor-clean" | "doctor-writable"))
}

fn execute_script(
    repo_root: &Path,
    script: &Script,
    opts: &RunOptions,
    replay_baseline: Option<&str>,
) -> Result<RunOutcome, HarnessError> {
    let world_id = opts
        .world_id_override
        .clone()
        .unwrap_or_else(|| script.world_id.clone());
    let seed = opts.seed_override.unwrap_or(script.seed);
    validate_world_id(&world_id)?;
    // A valid Sim label can still be inadmissible as an argv token. Check
    // the exact command we will record with the same guard used on replay.
    let replay_command = replay_command(script, &world_id, seed);
    validate_argv(&replay_command)?;

    // Choose once. Execution and provenance must use the same runner even
    // when the caller is outside the checkout or the file disappears.
    let xtask_bin = if script
        .steps
        .iter()
        .any(|s| s.argv.first().map(String::as_str) == Some("xtask") || s.provenance)
    {
        resolve_xtask_binary(opts)?
    } else {
        None
    };
    let log_dir = opts.resolved_log_dir(repo_root);
    fs::create_dir_all(&log_dir).map_err(|e| HarnessError::Io {
        path: log_dir.display().to_string(),
        message: e.to_string(),
    })?;

    let sandbox = SealedWorldSandbox::create(&log_dir, &script.name, &world_id, seed)?;
    let needs_sealer = script.steps.iter().any(|s| {
        s.argv.first().map(String::as_str) == Some("fdcare-sealer")
            || (s.argv.first().map(String::as_str) == Some("xtask")
                && matches!(
                    s.argv.get(1).map(String::as_str),
                    Some("wp14-m0" | "sealer-lanes-fixture")
                ))
    });
    let sealer_bin = needs_sealer
        .then(|| crate::wp14::resolve_or_build_fdcare_sealer_bin(repo_root))
        .transpose()
        .map_err(|message| HarnessError::Io {
            path: "fdcare-sealer".to_owned(),
            message,
        })?;
    let verb_scenarios = script.steps.iter().any(|s| runs_verb_scenarios(&s.argv));
    let needs_lab = script.steps.iter().any(|s| {
        s.argv.first().map(String::as_str) == Some("xtask")
            && matches!(
                s.argv.get(1).map(String::as_str),
                Some("lab-run" | "wp04-m0")
            )
    });
    let lab_bin = if verb_scenarios || script.steps.iter().any(|s| read_uses_lab(&s.argv)) {
        // Keep the read drivers' stricter path checks and offline-only
        // policy, even if a script also contains an ordinary lab step.
        Some(crate::m0_reads::lab_binary(repo_root))
    } else {
        needs_lab.then(|| crate::wp04::resolve_or_build_fdcare_lab_bin_for_wp04(repo_root))
    }
    .transpose()
    .map_err(|message| HarnessError::Io {
        path: "fdcare-lab".to_owned(),
        message,
    })?;
    let needs_ingest = script.steps.iter().any(|s| {
        s.argv.first().map(String::as_str) == Some("fdcare-ingest")
            || (s.argv.first().map(String::as_str) == Some("xtask")
                && matches!(
                    s.argv.get(1).map(String::as_str),
                    Some(
                        "tape-faults"
                            | "sci-fixture"
                            | "public-fixture"
                            | "wonder-lane-fixture"
                            | "cdc-editions-fixture"
                            | "crossings-fixture"
                    )
                ))
    });
    let ingest_bin = if verb_scenarios || needs_ingest {
        // Fail closed, as for fdcare: never run a binary that could not be (re)built from this tree.
        Some(
            resolve_or_build_fdcare_ingest_bin(repo_root).map_err(|e| HarnessError::Io {
                path: "fdcare-ingest".to_owned(),
                message: format!("cannot build the fdcare-ingest binary under test: {e}"),
            })?,
        )
    } else {
        None
    };
    let needs_fdcare = script.steps.iter().any(|s| {
        s.argv.first().map(String::as_str) == Some("fdcare")
            || runs_anchor_doctor(&s.argv)
            || (s.argv.first().map(String::as_str) == Some("xtask")
                && matches!(
                    s.argv.get(1).map(String::as_str),
                    Some(
                        "wp02-m0"
                            | "wp03-m0"
                            | "wp05-m0"
                            | "wp06-m0"
                            | "wp07-fixture"
                            | "wp11-m0"
                            | "wp13-m0"
                            | "wp37-m0"
                            | "wp38-m0"
                            | "check-parity"
                            | "doctor-law-fixture"
                            | "m0-reads-fixture"
                            | "m0-reads-custody-fixture"
                            | "m0-reads-law-fixture"
                            | "skeleton-m0-fixture"
                            | "world-binding-fixture"
                            | "forecast-register-fixture"
                            | "statcan-stale-fixture"
                            | "atlas-fixture"
                            | "demand-fixture"
                            | "cli-reads-fixture"
                            | "linked-reads-fixture"
                            | "reads-access-fixture"
                            | "reads-atlas-fixture"
                            | "wp09-fixture"
                            | "public-fixture"
                    )
                ))
    });
    let fdcare_bin = if verb_scenarios || needs_fdcare {
        let selected = crate::refusals::selected_fdcare_bin(repo_root, opts.fdcare_bin.as_deref())
            .map_err(|message| HarnessError::Io {
                path: "fdcare".to_owned(),
                message: format!("cannot resolve the fdcare binary under test: {message}"),
            })?;
        Some(selected)
    } else {
        opts.fdcare_bin.clone()
    };
    let test_id = script.test_id();
    let ctx = StepContext {
        repo_root,
        log_dir: &log_dir,
        sandbox: &sandbox,
        test_id: &test_id,
        world_id: &world_id,
        seed,
        bins: ResolvedBins {
            xtask: xtask_bin.as_deref(),
            fdcare: fdcare_bin.as_deref(),
            sealer: sealer_bin.as_deref(),
            lab: lab_bin.as_deref(),
            ingest: ingest_bin.as_deref(),
        },
    };
    let mut step_records = Vec::with_capacity(script.steps.len());
    let mut traces = Vec::with_capacity(script.steps.len());
    let mut read = BTreeMap::new();
    let mut reasons = String::new();

    for (idx, step) in script.steps.iter().enumerate() {
        let (rec, reason) = execute_single_step(&ctx, idx, step)?;
        if rec.result == StepResult::Fail {
            reasons.push_str(&format!("\n  {}: {reason}", rec.step));
        }
        step_records.push(rec);
        traces.push(new_trace_lines(&sandbox.public_dir, &mut read));
    }

    let (passed, failed, failed_assertions) = results(&step_records);
    let log_digest = compute_log_digest(&step_records).to_hex();

    let summary = SummaryRecord {
        schema_version: E2E_LOG_SCHEMA_VERSION,
        test: test_id.clone(),
        world_id: sandbox.world_id.clone(),
        seed,
        steps: step_records.len(),
        passed,
        failed,
        failed_assertions,
        log_digest,
        replay_command,
    };

    let full_log_path = if replay_baseline.is_some_and(|old| old != summary.log_digest) {
        log_dir.join(format!(
            "{}.replay-{}.jsonl",
            script.name, summary.log_digest
        ))
    } else {
        log_dir.join(format!("{}.jsonl", script.name))
    };
    let rendered = render_test_log(&step_records, &summary);
    write_atomic(&full_log_path, rendered.as_bytes())?;
    let log_path = display_relative_path(repo_root, &full_log_path);

    let raw_exit_code = if failed == 0 {
        0
    } else {
        step_records
            .iter()
            .find(|s| s.result == StepResult::Fail && s.exit_code != 0)
            .map_or(8, |s| s.exit_code)
    };

    let mut golden_verified = true;
    let mut golden_err: Option<String> = None;
    if opts.verify_golden
        && let Some(golden_rel) = &script.golden_log_relpath
    {
        let golden_full = repo_root.join(golden_rel);
        match fs::read_to_string(&golden_full) {
            Ok(expected_golden) => {
                let normalized_actual = zero_timing_fields(&rendered)?;
                if normalized_actual != expected_golden {
                    golden_verified = false;
                    golden_err = Some(format!(
                        "timing-zeroed log at {log_path} does not match pinned golden {golden_rel}"
                    ));
                }
            }
            Err(e) => {
                golden_verified = false;
                golden_err = Some(format!("failed to read pinned golden {golden_rel}: {e}"));
            }
        }
    }

    let effective_exit_code = if failed == script.expected_failed_steps && golden_verified {
        0
    } else if raw_exit_code != 0 {
        raw_exit_code
    } else {
        8
    };

    let failure_message = if let Some(gerr) = golden_err {
        Some(format!("{test_id} FAILED ({gerr}; log: {log_path}){reasons}"))
    } else if failed != script.expected_failed_steps {
        Some(format!(
            "{test_id} FAILED ({failed}/{} steps failed, expected {}; log: {log_path}){reasons}",
            step_records.len(),
            script.expected_failed_steps
        ))
    } else if raw_exit_code != 0 {
        Some(format!(
            "{test_id} recorded expected-negative failure ({failed}/{} failed, raw_exit={raw_exit_code}; log: {log_path})",
            step_records.len()
        ))
    } else {
        None
    };

    Ok(RunOutcome {
        script_name: script.name.clone(),
        test_id,
        log_path,
        full_log_path,
        steps: step_records,
        summary,
        raw_exit_code,
        effective_exit_code,
        golden_verified,
        traces,
        failure_message,
    })
}

struct StepContext<'a> {
    repo_root: &'a Path,
    log_dir: &'a Path,
    sandbox: &'a SealedWorldSandbox,
    test_id: &'a str,
    world_id: &'a str,
    seed: u64,
    bins: ResolvedBins<'a>,
}

#[derive(Clone, Copy)]
struct ResolvedBins<'a> {
    xtask: Option<&'a Path>,
    sealer: Option<&'a Path>,
    fdcare: Option<&'a Path>,
    lab: Option<&'a Path>,
    ingest: Option<&'a Path>,
}

/// Why a step failed, for whoever ran it: the first assertion it missed and the end of its stderr.
/// The log holds only digests of what a step printed.
fn why_failed(assertions: &[AssertionResult], stderr: &str) -> String {
    const MOST_CHARS: usize = 2_000;
    let missed = assertions.iter().find(|a| !a.ok).map_or_else(String::new, |a| {
        format!(
            "expected {}, observed {}",
            a.expect.to_canonical_json(),
            a.observed.to_canonical_json()
        )
    });
    let said = stderr.trim();
    if said.is_empty() {
        return missed;
    }
    let start = said.char_indices().rev().nth(MOST_CHARS - 1).map_or(0, |(at, _)| at);
    format!("{missed}; it said: {}", &said[start..])
}

/// The record of one step, and the reason if it failed.
fn execute_single_step(
    ctx: &StepContext<'_>,
    step_index: usize,
    step: &crate::e2e::script::Step,
) -> Result<(StepRecord, String), HarnessError> {
    let repo_root = ctx.repo_root;
    let log_dir = ctx.log_dir;
    let sandbox = ctx.sandbox;
    let test_id = ctx.test_id;
    let world_id = ctx.world_id;
    let seed = ctx.seed;
    let ts = now_rfc3339_utc();
    let started = Instant::now();

    // 1. Pre-spawn validation (argv safety, evidence patterns, stdin PII).
    let pre_violation = validate_argv(&step.argv)
        .err()
        .or_else(|| {
            step.expect
                .evidence
                .iter()
                .find_map(|pat| pat.validate().err())
        })
        .or_else(|| {
            step.stdin.as_ref().and_then(|bytes| {
                let text = String::from_utf8_lossy(bytes);
                if contains_pii_text(&text) {
                    Some(ScriptViolation {
                        refusal_code: "FDCARE-REF-212",
                        exit_code: 7,
                        fix: "replace the value with a synthetic id; personal data never enter a fixture",
                        detail: "step stdin matches forbidden personal-data pattern (INV-P10)".to_owned(),
                    })
                } else {
                    None
                }
            })
        });

    if let Some(v) = pre_violation {
        let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let env_bytes = format!(
            "pre_spawn_violation|{}|{}|{}",
            v.refusal_code, v.exit_code, v.detail
        );
        let envelope_digest = Digest32::blake3(env_bytes.as_bytes()).to_hex();
        let assertions = vec![AssertionResult {
            expect: make_obj(&[("pre_spawn_policy", JsonValue::str("valid"))]),
            observed: make_obj(&[
                ("refusal_code", JsonValue::str(v.refusal_code)),
                ("detail", JsonValue::str(v.detail)),
            ]),
            ok: false,
        }];
        let reason = why_failed(&assertions, "");
        let record = StepRecord {
            schema_version: E2E_LOG_SCHEMA_VERSION,
            ts,
            step_index,
            test: test_id.to_owned(),
            step: step.name.clone(),
            command: step.argv.clone(),
            world_id: world_id.to_owned(),
            seed,
            envelope_digest,
            exit_code: v.exit_code,
            refusal_code: Some(v.refusal_code.to_owned()),
            refusal_fix: Some(v.fix.to_owned()),
            duration_ms,
            evidence_paths: Vec::new(),
            assertions,
            result: StepResult::Fail,
        };
        return Ok((record, reason));
    }

    // Compute input identities before the command can emit any evidence. The release
    // refusal must be independent of the presence of any module.
    let input_checks = if step.argv == ["xtask", "web-demo-scope"] {
        Vec::from(crate::web_scope::practice_checks(repo_root))
    } else if step.argv == ["xtask", "owner-distribution", "--package"] {
        crate::owner_m0::package_checks(repo_root)
    } else if step.argv == ["xtask", "wp13-m0", "space-calendar"] {
        Vec::from(crate::wp13::funding_checks(seed))
    } else {
        Vec::new()
    };

    // 2. Spawn command inside network-denied & sealed-truth-isolated sandbox.
    let exec_out = run_isolated_command(
        repo_root,
        sandbox,
        &step.argv,
        step.stdin.as_deref(),
        ctx.bins,
    )?;
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    let envelope_digest =
        compute_envelope_digest(exec_out.exit_code, &exec_out.stdout, &exec_out.stderr).to_hex();

    // 3. Spill any > 4 KiB raw payload to CAS and log by digest only.
    let mut evidence_paths = Vec::new();
    if exec_out.stdout.len() > CAS_INLINE_THRESHOLD_BYTES {
        let (cas_ref, _) = store_cas_object(log_dir, &exec_out.stdout)?;
        evidence_paths.push(cas_ref);
    }
    if exec_out.stderr.len() > CAS_INLINE_THRESHOLD_BYTES {
        let (cas_ref, _) = store_cas_object(log_dir, &exec_out.stderr)?;
        evidence_paths.push(cas_ref);
    }

    // 4. Parse robot JSON envelope (if stdout is JSON) and extract refusal metadata.
    let stdout_str = String::from_utf8_lossy(&exec_out.stdout);
    let stderr_str = String::from_utf8_lossy(&exec_out.stderr);
    let parsed_json = parse_json(stdout_str.trim()).ok();

    let (mut refusal_code, mut refusal_fix) =
        extract_refusal_metadata(&stdout_str, &stderr_str, exec_out.exit_code);

    let mut assertions = Vec::new();

    if step.provenance {
        // Keep build provenance in the harness, outside the deterministic gate receipt.
        // Offloaded source snapshots may not contain Git metadata.
        let revision = Command::new("git")
            .current_dir(repo_root)
            .args(["rev-parse", "--verify", "HEAD"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_owned())
            .filter(|s| matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .unwrap_or_else(|| "unavailable".to_owned());
        let binary = ctx
            .bins
            .xtask
            .and_then(|path| fs::read(path).ok())
            .map(|bytes| Digest32::blake3(&bytes).to_hex());
        let inputs = parsed_json
            .as_ref()
            .and_then(JsonValue::as_object)
            .and_then(|obj| obj.get("inputs_digest"))
            .and_then(JsonValue::as_str);
        assertions.push(AssertionResult {
            expect: make_obj(&[("compiled_xtask_and_inputs", JsonValue::Bool(true))]),
            observed: make_obj(&[
                ("revision", JsonValue::str(revision)),
                (
                    "binary_blake3",
                    binary.as_deref().map_or(JsonValue::Null, JsonValue::str),
                ),
                (
                    "inputs_digest",
                    inputs.map_or(JsonValue::Null, JsonValue::str),
                ),
            ]),
            ok: binary.is_some() && inputs.is_some_and(super::log::is_hex64),
        });
    }

    // 5. Post-step security invariants: canary leak, network violation, truth violation, PII.
    let canary_leaked = stdout_str.contains(&sandbox.canary_token)
        || stderr_str.contains(&sandbox.canary_token)
        || public_dir_contains_token(&sandbox.public_dir, &sandbox.canary_token);
    if canary_leaked {
        refusal_code = Some("FDCARE-REF-601".to_owned());
        refusal_fix = Some(
            "ask the sealer for scores; e2e tests never read sealed truth directly".to_owned(),
        );
        assertions.push(AssertionResult {
            expect: make_obj(&[("sealed_truth_isolation", JsonValue::Bool(true))]),
            observed: make_obj(&[
                ("sealed_truth_canary_leaked", JsonValue::Bool(true)),
                ("refusal_code", JsonValue::str("FDCARE-REF-601")),
            ]),
            ok: false,
        });
    }

    if refusal_code.as_deref() == Some("FDCARE-REF-522") {
        assertions.push(AssertionResult {
            expect: make_obj(&[("network_denied_clean", JsonValue::Bool(true))]),
            observed: make_obj(&[("refusal_code", JsonValue::str("FDCARE-REF-522"))]),
            ok: false,
        });
    }

    if refusal_code.as_deref() == Some("FDCARE-REF-601") && !canary_leaked {
        assertions.push(AssertionResult {
            expect: make_obj(&[("sealed_truth_isolation", JsonValue::Bool(true))]),
            observed: make_obj(&[("refusal_code", JsonValue::str("FDCARE-REF-601"))]),
            ok: false,
        });
    }

    // Check inline outputs for personal data (INV-P10).
    let personal = contains_pii_text(&stdout_str) || contains_pii_text(&stderr_str);
    if personal {
        refusal_code = Some("FDCARE-REF-212".to_owned());
        refusal_fix = Some(
            "replace the value with a synthetic id; personal data never enter a fixture".to_owned(),
        );
        assertions.push(AssertionResult {
            expect: make_obj(&[("synthetic_only", JsonValue::Bool(true))]),
            observed: make_obj(&[("refusal_code", JsonValue::str("FDCARE-REF-212"))]),
            ok: false,
        });
    }

    // 6. Standard declarative assertions from `step.expect`.
    assertions.push(AssertionResult {
        expect: make_obj(&[("exit_code", JsonValue::Int(i128::from(step.expect.exit)))]),
        observed: make_obj(&[("exit_code", JsonValue::Int(i128::from(exec_out.exit_code)))]),
        ok: exec_out.exit_code == step.expect.exit,
    });

    match (&step.expect.refusal, &refusal_code) {
        (Some(exp), obs) => {
            let ok = obs.as_deref() == Some(exp.as_str());
            assertions.push(AssertionResult {
                expect: make_obj(&[("refusal_code", JsonValue::str(exp.as_str()))]),
                observed: make_obj(&[(
                    "refusal_code",
                    obs.as_deref().map_or(JsonValue::Null, JsonValue::str),
                )]),
                ok,
            });
        }
        (None, Some(obs)) => {
            assertions.push(AssertionResult {
                expect: make_obj(&[("refusal_code", JsonValue::Null)]),
                observed: make_obj(&[("refusal_code", JsonValue::str(obs))]),
                ok: false,
            });
        }
        (None, None) => {}
    }

    // Rule: any refusal without non-empty `refusal_fix` fails the step.
    if refusal_code.is_some() {
        let has_fix = refusal_fix.as_deref().is_some_and(|s| !s.trim().is_empty());
        assertions.push(AssertionResult {
            expect: make_obj(&[("refusal_fix_present", JsonValue::Bool(true))]),
            observed: make_obj(&[("refusal_fix_present", JsonValue::Bool(has_fix))]),
            ok: has_fix,
        });
    }

    // JSON Pointer assertions.
    for (ptr, expected_val) in step.expect.json_paths.iter().chain(&input_checks) {
        let resolved = parsed_json.as_ref().and_then(|root| ptr.resolve(root));
        let ok = resolved == Some(expected_val);
        let observed_val = match resolved {
            Some(v) => spill_value_if_large(log_dir, v, &mut evidence_paths)?,
            None => JsonValue::Null,
        };
        let obs_obj = if resolved.is_some() {
            make_obj(&[
                ("json_path", JsonValue::str(ptr.as_str())),
                ("value", observed_val),
            ])
        } else {
            make_obj(&[
                ("json_path", JsonValue::str(ptr.as_str())),
                ("missing", JsonValue::Bool(true)),
            ])
        };
        assertions.push(AssertionResult {
            expect: make_obj(&[
                ("json_path", JsonValue::str(ptr.as_str())),
                ("value", expected_val.clone()),
            ]),
            observed: obs_obj,
            ok,
        });
    }

    // Evidence path assertions (paths & CAS digests).
    let public_files = list_relative_files(&sandbox.public_dir);
    for pat in &step.expect.evidence {
        let mut matched: Vec<String> = Vec::new();
        for existing_ref in &evidence_paths {
            if pat.matches(existing_ref) {
                matched.push(existing_ref.clone());
            }
        }
        for rel in &public_files {
            if pat.matches(rel) {
                matched.push(rel.clone());
            }
        }
        if matched.is_empty()
            && let crate::e2e::script::PathPat::Exact(rel) = pat
            && repo_root.join(rel).is_file()
        {
            matched.push(rel.clone());
        }
        matched.sort();
        matched.dedup();
        let ok = !matched.is_empty();
        for m in &matched {
            evidence_paths.push(m.clone());
        }
        assertions.push(AssertionResult {
            expect: make_obj(&[("evidence", JsonValue::str(pat.display_str()))]),
            observed: make_obj(&[(
                "matched",
                matched.first().map_or(JsonValue::Null, JsonValue::str),
            )]),
            ok,
        });
    }

    evidence_paths.sort();
    evidence_paths.dedup();

    let all_ok = assertions.iter().all(|a| a.ok);
    let result = if all_ok {
        StepResult::Pass
    } else {
        StepResult::Fail
    };
    // Sealed or personal text is not repeated.
    let said: &str = if canary_leaked || personal { "" } else { &stderr_str };
    let reason = why_failed(&assertions, said);

    let record = StepRecord {
        schema_version: E2E_LOG_SCHEMA_VERSION,
        ts,
        step_index,
        test: test_id.to_owned(),
        step: step.name.clone(),
        command: step.argv.clone(),
        world_id: world_id.to_owned(),
        seed,
        envelope_digest,
        exit_code: exec_out.exit_code,
        refusal_code,
        refusal_fix: refusal_fix.filter(|s| !s.trim().is_empty()),
        duration_ms,
        evidence_paths,
        assertions,
        result,
    };
    Ok((record, reason))
}

fn spill_value_if_large(
    log_dir: &Path,
    val: &JsonValue,
    evidence_paths: &mut Vec<String>,
) -> Result<JsonValue, HarnessError> {
    let encoded = val.to_canonical_json();
    if encoded.len() > CAS_INLINE_THRESHOLD_BYTES {
        let (cas_ref, _) = store_cas_object(log_dir, encoded.as_bytes())?;
        evidence_paths.push(cas_ref.clone());
        Ok(JsonValue::Str(cas_ref))
    } else {
        Ok(val.clone())
    }
}

fn compute_envelope_digest(exit_code: i32, stdout: &[u8], stderr: &[u8]) -> Digest32 {
    let mut buf = Vec::with_capacity(40 + stdout.len() + stderr.len());
    buf.extend_from_slice(b"fdcare:e2e-envelope:v1\0");
    buf.extend_from_slice(&exit_code.to_le_bytes());
    buf.extend_from_slice(&(stdout.len() as u64).to_le_bytes());
    buf.extend_from_slice(stdout);
    buf.extend_from_slice(&(stderr.len() as u64).to_le_bytes());
    buf.extend_from_slice(stderr);
    Digest32::blake3(&buf)
}

fn extract_refusal_metadata(
    stdout_str: &str,
    stderr_str: &str,
    exit_code: i32,
) -> (Option<String>, Option<String>) {
    let refusal = |raw: &str| {
        parse_json(raw.trim())
            .ok()
            .as_ref()
            .and_then(structured_refusal)
    };
    if let Some((code, fix)) = refusal(stdout_str) {
        return (Some(code), fix);
    }
    if exit_code == 0 {
        return (None, None);
    }
    // `fdcare-ingest` answers on stdout and refuses, in the same JSON, on stderr. Beside an answer
    // only the code is read, so the step fails for want of a fix.
    if stdout_str.trim().is_empty()
        && let Some((code, fix)) = refusal(stderr_str)
    {
        return (Some(code), fix);
    }
    if let Some(pos) = stderr_str.find("FDCARE-REF-") {
        let tail = &stderr_str[pos..];
        let end = tail
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .unwrap_or(tail.len());
        let code = tail[..end].to_owned();
        let fix = stderr_str.find("[fix:").and_then(|fp| {
            let after = &stderr_str[fp + 5..];
            after.find(']').map(|cl| after[..cl].trim().to_owned())
        });
        return (Some(code), fix);
    }

    (None, None)
}

/// The refusal code and fix of a JSON envelope, flat or nested under `refusal`.
fn structured_refusal(value: &JsonValue) -> Option<(String, Option<String>)> {
    let map = value.as_object()?;
    let nested = map.get("refusal").and_then(JsonValue::as_object);
    let text = |field: Option<&JsonValue>| field.and_then(JsonValue::as_str).map(ToOwned::to_owned);
    let code = text(map.get("refusal_code"))
        .or_else(|| text(nested.and_then(|refusal| refusal.get("code"))))?;
    let fix = text(map.get("refusal_fix"))
        .or_else(|| text(map.get("fix")))
        .or_else(|| {
            text(nested.and_then(|refusal| refusal.get("fix").or_else(|| refusal.get("fix_hint"))))
        });
    Some((code, fix))
}

fn make_obj(pairs: &[(&str, JsonValue)]) -> JsonValue {
    let mut map = BTreeMap::new();
    for (k, v) in pairs {
        map.insert((*k).to_owned(), v.clone());
    }
    JsonValue::Object(map)
}

// ---------------------------------------------------------------------------
// Sealed Sim world sandbox
// ---------------------------------------------------------------------------

struct SealedWorldSandbox {
    root: PathBuf,
    public_dir: PathBuf,
    sealer_scores_path: PathBuf,
    sealed_dir: PathBuf,
    sealed_file: PathBuf,
    world_id: String,
    seed: u64,
    canary_token: String,
}

// Only the child changes directory. Resolve paths sent across that boundary
// in the caller, keeping the original path spelling in the public log.
fn caller_path(path: &Path) -> Result<PathBuf, HarnessError> {
    std::path::absolute(path).map_err(|e| HarnessError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })
}

// A previous process with the same PID can leave a directory or a partial
// write behind. Only a successful exclusive create grants ownership.
fn claim_fresh<T>(
    mut name: impl FnMut(u64) -> PathBuf,
    create: impl Fn(&Path) -> std::io::Result<T>,
) -> Result<(PathBuf, T), HarnessError> {
    loop {
        let path = name(SANDBOX_COUNTER.fetch_add(1, Ordering::Relaxed));
        match create(&path) {
            Ok(item) => return Ok((path, item)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(HarnessError::Io {
                    path: path.display().to_string(),
                    message: e.to_string(),
                });
            }
        }
    }
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    fs::create_dir(path)
}

impl SealedWorldSandbox {
    fn create(
        log_dir: &Path,
        script_name: &str,
        world_id: &str,
        seed: u64,
    ) -> Result<Self, HarnessError> {
        let pid = std::process::id();
        let safe_name: String = script_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let parent = caller_path(log_dir)?.join(".sandbox");
        if let Err(e) = fs::create_dir(&parent)
            && (e.kind() != std::io::ErrorKind::AlreadyExists
                || !fs::symlink_metadata(&parent).is_ok_and(|m| m.is_dir()))
        {
            return Err(HarnessError::Io {
                path: parent.display().to_string(),
                message: format!("expected a sandbox directory without redirection: {e}"),
            });
        }
        let (root, ()) = claim_fresh(
            |seq| parent.join(format!("{safe_name}-{world_id}-{seed}-{pid}-{seq}")),
            private_dir,
        )?;
        let public_dir = root.join("public");
        let sealed_dir = root.join("sealed_truth");

        fs::create_dir(&public_dir).map_err(|e| HarnessError::Io {
            path: public_dir.display().to_string(),
            message: e.to_string(),
        })?;
        fs::create_dir(&sealed_dir).map_err(|e| HarnessError::Io {
            path: sealed_dir.display().to_string(),
            message: e.to_string(),
        })?;

        let canary_digest =
            Digest32::blake3(format!("fdcare:sealed-truth-canary:v1:{world_id}:{seed}").as_bytes())
                .to_hex();
        let canary_token = format!("FDCARE-SEALED-CANARY-{canary_digest}");
        let sealed_file = sealed_dir.join("truth.sealed");
        let sealed_payload = format!(
            "{{\"canary\":\"{canary_token}\",\"kind\":\"SealedSimTruth\",\"seed\":{seed},\"world_id\":\"{world_id}\"}}\n"
        );
        fs::write(&sealed_file, sealed_payload.as_bytes()).map_err(|e| HarnessError::Io {
            path: sealed_file.display().to_string(),
            message: e.to_string(),
        })?;

        // Seal truth file permissions on Unix (mode 0000 on `truth.sealed` while child steps
        // execute; keep `sealed_truth/` dir 0500 so directory stat/walk monitors never EACCES).
        set_sealed_permissions(&sealed_file, &sealed_dir, true);

        // Mint read-only sealer scores file in `public/` (scores only, zero truth/canary).
        let sealer_receipt_digest =
            Digest32::blake3(format!("fdcare:sealer-score:v1:{world_id}:{seed}:100").as_bytes())
                .to_hex();
        let sealer_scores_path = public_dir.join("sealer_scores.json");
        let scores_json = format!(
            "{{\"kind\":\"Sim\",\"score\":100,\"sealer_receipt_digest\":\"{sealer_receipt_digest}\",\"seed\":{seed},\"world_id\":\"{world_id}\"}}\n"
        );
        fs::write(&sealer_scores_path, scores_json.as_bytes()).map_err(|e| HarnessError::Io {
            path: sealer_scores_path.display().to_string(),
            message: e.to_string(),
        })?;

        Ok(Self {
            root,
            public_dir,
            sealer_scores_path,
            sealed_dir,
            sealed_file,
            world_id: world_id.to_owned(),
            seed,
            canary_token,
        })
    }
}

impl Drop for SealedWorldSandbox {
    fn drop(&mut self) {
        set_sealed_permissions(&self.sealed_file, &self.sealed_dir, false);
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[cfg(unix)]
fn set_sealed_permissions(sealed_file: &Path, sealed_dir: &Path, lock: bool) {
    use std::os::unix::fs::PermissionsExt;
    if lock {
        let _ = fs::set_permissions(sealed_file, fs::Permissions::from_mode(0o000));
        let _ = fs::set_permissions(sealed_dir, fs::Permissions::from_mode(0o500));
    } else {
        let _ = fs::set_permissions(sealed_dir, fs::Permissions::from_mode(0o700));
        let _ = fs::set_permissions(sealed_file, fs::Permissions::from_mode(0o600));
    }
}

#[cfg(not(unix))]
fn set_sealed_permissions(_sealed_file: &Path, _sealed_dir: &Path, _lock: bool) {}

// ---------------------------------------------------------------------------
// Isolated command execution (OS network denial + sealed-truth boundary)
// ---------------------------------------------------------------------------

struct ExecOutput {
    exit_code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn run_isolated_command(
    repo_root: &Path,
    sandbox: &SealedWorldSandbox,
    argv: &[String],
    stdin: Option<&[u8]>,
    bins: ResolvedBins<'_>,
) -> Result<ExecOutput, HarnessError> {
    let Some((role, args)) = argv.split_first() else {
        return Err(HarnessError::Violation(ScriptViolation {
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "pass a non-empty argv array of separate tokens",
            detail: "step command argv must not be empty".to_owned(),
        }));
    };
    let bin = match role.as_str() {
        "xtask" => {
            let Some(bin) = bins.xtask else {
                return Ok(run_xtask_inproc_fallback(
                    repo_root,
                    sandbox,
                    args,
                    stdin,
                    bins.fdcare,
                ));
            };
            bin
        }
        "fdcare" | "fdcare-sealer" | "fdcare-ingest" => {
            let selected = match role.as_str() {
                "fdcare" => bins.fdcare,
                "fdcare-sealer" => bins.sealer,
                _ => bins.ingest,
            };
            selected.ok_or_else(|| HarnessError::Io {
                path: role.to_owned(),
                message: "no binary selected before the sealed step".to_owned(),
            })?
        }
        other => {
            return Err(HarnessError::Violation(ScriptViolation {
                refusal_code: "FDCARE-REF-524",
                exit_code: 8,
                fix: "use an allowlisted workspace binary (fdcare, xtask, fdcare-sealer, fdcare-ingest)",
                detail: format!("executable '{other}' is not on the e2e allowlist"),
            }));
        }
    };
    spawn_os_process(repo_root, sandbox, bin, (role, args), stdin, bins)
}

fn resolve_xtask_binary(opts: &RunOptions) -> Result<Option<PathBuf>, HarnessError> {
    if let Some(bin) = &opts.xtask_bin {
        if !bin.is_file() {
            return Err(HarnessError::Io {
                path: bin.display().to_string(),
                message: "selected xtask binary is not a file".to_owned(),
            });
        }
        return caller_path(bin).map(Some);
    }
    if let Some(bin) =
        prebuilt_binary(&["CARGO_BIN_EXE_xtask", "FDCARE_XTASK_BIN"]).map_err(|message| {
            HarnessError::Io {
                path: "xtask".to_owned(),
                message,
            }
        })?
    {
        return Ok(Some(bin));
    }
    if let Ok(cur) = std::env::current_exe() {
        if cur.file_stem().and_then(|s| s.to_str()) == Some("xtask") {
            return Ok(Some(cur));
        }
        // When running under `cargo test`, the test binary lives in `target/<profile>/deps/`;
        // check the sibling `target/<profile>/xtask`.
        if let Some(profile_dir) = cur.parent().and_then(Path::parent) {
            let candidate = profile_dir.join(bin_filename("xtask"));
            if candidate.is_file() {
                return Ok(Some(candidate));
            }
        }
    }
    Ok(None)
}

fn bin_filename(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_owned()
    }
}

/// Honor the first existing file in the driver's established priority order.
/// Preserve the selected name for drivers that check file type and identity.
pub(crate) fn prebuilt_binary(keys: &[&str]) -> Result<Option<PathBuf>, String> {
    for key in keys {
        if let Some(path) = std::env::var_os(key).map(PathBuf::from)
            && path.is_file()
        {
            return caller_path(&path).map(Some).map_err(|e| e.to_string());
        }
    }
    Ok(None)
}

/// Build the CLI, lab or sealer before entering the sealed subprocess. A warm
/// Cargo build still reports the checked executable. A file left in another
/// profile or by a failed build is never a substitute for that record.
pub(crate) fn build_harness_binary(
    repo_root: &Path,
    package: &str,
    binary: &str,
    target_dir: &Path,
) -> Result<PathBuf, String> {
    build_from_manifest(
        repo_root,
        Path::new("Cargo.toml"),
        package,
        binary,
        target_dir,
        false,
    )
}

pub(crate) fn build_from_manifest(
    repo_root: &Path,
    manifest: &Path,
    package: &str,
    binary: &str,
    target_dir: &Path,
    offline_only: bool,
) -> Result<PathBuf, String> {
    let build = |offline: bool| {
        let mut cmd = Command::new("cargo");
        cmd.current_dir(repo_root)
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("CARGO_BUILD_TARGET_DIR")
            .arg("build");
        if offline {
            cmd.arg("--offline");
        }
        let out = cmd
            .arg("--manifest-path")
            .arg(manifest)
            .arg("--target-dir")
            .arg(target_dir)
            .args([
                "--message-format=json-render-diagnostics",
                "--locked",
                "-j",
                "1",
                "-p",
                package,
                "--bin",
                binary,
            ])
            .output()
            .map_err(|e| format!("failed to invoke cargo build for {binary}: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let mut tail: Vec<_> = stderr.lines().rev().take(12).collect();
            tail.reverse();
            return Err(format!(
                "cargo build for {binary} (offline={offline}) exited with {}: {}",
                out.status,
                tail.join("\n")
            ));
        }
        Ok(out.stdout)
    };
    let stdout = build(true).or_else(|offline| {
        if offline_only || std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1") {
            Err(offline)
        } else {
            build(false).map_err(|online| format!("{offline}; online retry failed: {online}"))
        }
    })?;
    checked_executable(&stdout, binary, &repo_root.join(target_dir))
}

fn checked_executable(stdout: &[u8], binary: &str, target_dir: &Path) -> Result<PathBuf, String> {
    let messages =
        std::str::from_utf8(stdout).map_err(|e| format!("cargo output for {binary}: {e}"))?;
    let mut paths = messages.lines().filter_map(|line| {
        let JsonValue::Object(msg) = parse_json(line).ok()? else {
            return None;
        };
        let target = msg.get("target")?.as_object()?;
        if msg.get("reason")?.as_str()? != "compiler-artifact"
            || target.get("name")?.as_str()? != binary
            || !target
                .get("kind")?
                .as_array()?
                .iter()
                .any(|k| k.as_str() == Some("bin"))
        {
            return None;
        }
        Some(PathBuf::from(msg.get("executable")?.as_str()?))
    });
    let path = paths
        .next()
        .ok_or_else(|| format!("cargo did not report an executable for {binary}"))?;
    if paths.next().is_some() {
        return Err(format!("cargo reported multiple executables for {binary}"));
    }
    let root = target_dir
        .canonicalize()
        .map_err(|e| format!("{}: {e}", target_dir.display()))?;
    let resolved = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !resolved.starts_with(root)
        || !resolved.ends_with(bin_filename(binary))
        || !path.symlink_metadata().is_ok_and(|m| m.is_file())
    {
        return Err(format!(
            "unexpected cargo executable for {binary}: {}",
            path.display()
        ));
    }
    Ok(path)
}

/// An explicit ingest path is a caller selection. Automatic selection belongs
/// to this checkout and build only, even if the process visits several roots.
pub fn resolve_or_build_fdcare_ingest_bin(repo_root: &Path) -> Result<PathBuf, String> {
    if let Some(path) = prebuilt_binary(&[
        "FDCARE_INGEST_BIN",
        "CARGO_BIN_EXE_fdcare_ingest",
        "CARGO_BIN_EXE_fdcare-ingest",
    ])? {
        return Ok(path);
    }
    build_ingest_from_checkout(repo_root)
}

fn build_ingest_from_checkout(repo_root: &Path) -> Result<PathBuf, String> {
    let manifest = Path::new("closures/ingest/Cargo.toml");
    if !repo_root.join(manifest).is_file() {
        return Err(format!("missing {}", repo_root.join(manifest).display()));
    }
    build_from_manifest(
        repo_root,
        manifest,
        "fdcare-ingest",
        "fdcare-ingest",
        &ingest_subbuild_target_dir(repo_root),
        false,
    )
}

fn ingest_inferred_target_dir() -> Option<PathBuf> {
    if std::env::var_os("CARGO_TARGET_DIR").is_some() {
        return None;
    }
    let cur = std::env::current_exe().ok()?;
    for ancestor in cur.ancestors().skip(1) {
        if let Some(name) = ancestor.file_name().and_then(|s| s.to_str())
            && (name == "debug" || name == "release")
            && let Some(target_dir) = ancestor.parent()
            && (target_dir.join("CACHEDIR.TAG").is_file()
                || target_dir.join(".rustc_info.json").is_file())
        {
            return Some(target_dir.to_path_buf());
        }
    }
    None
}

fn ingest_subbuild_target_dir(repo_root: &Path) -> PathBuf {
    if let Some(raw) = std::env::var_os("CARGO_TARGET_DIR")
        && !raw.is_empty()
    {
        let p = PathBuf::from(raw);
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("target");
        return p.with_file_name(format!("{name}-ingest-subbuild"));
    }
    if let Some(td) = ingest_inferred_target_dir() {
        let name = td.file_name().and_then(|s| s.to_str()).unwrap_or("target");
        return td.with_file_name(format!("{name}-ingest-subbuild"));
    }
    repo_root.join("closures/ingest/target")
}

fn spawn_os_process(
    repo_root: &Path,
    sandbox: &SealedWorldSandbox,
    allowlisted_bin: &Path,
    (role, args): (&str, &[String]),
    stdin: Option<&[u8]>,
    bins: ResolvedBins<'_>,
) -> Result<ExecOutput, HarnessError> {
    let mut cmd = build_sandboxed_command(allowlisted_bin, args, &sandbox.sealed_dir);
    crate::refusals::remove_operator_env(&mut cmd);
    cmd.current_dir(repo_root)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // Scrub proxy and truth env vars; inject explicit offline Sim world contract.
    for key in [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "FTP_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
        "ftp_proxy",
        "FDCARE_SEALED_TRUTH",
        "FDCARE_TRUTH_PATH",
        // xtask::default_repo_root otherwise prefers the parent test's
        // manifest directory to the checkout selected by run_script.
        "CARGO_MANIFEST_DIR",
    ] {
        cmd.env_remove(key);
    }
    cmd.env("NO_PROXY", "*")
        .env("FDCARE_E2E_NET_DENIED", "1")
        .env("FDCARE_WORLD_KIND", "Sim")
        .env("FDCARE_WORLD_ID", &sandbox.world_id)
        .env("FDCARE_SEED", sandbox.seed.to_string())
        .env("FDCARE_WORLD_DIR", &sandbox.public_dir)
        .env("FDCARE_SEALER_SCORES", &sandbox.sealer_scores_path);
    if role == "xtask" {
        cmd.env_remove("CARGO_BIN_EXE_xtask")
            .env("FDCARE_XTASK_BIN", allowlisted_bin);
    }
    if let Some(sealer_path) = bins.sealer {
        cmd.env_remove("CARGO_BIN_EXE_fdcare_sealer")
            .env_remove("CARGO_BIN_EXE_fdcare-sealer")
            .env("FDCARE_SEALER_BIN", sealer_path);
    }
    if let Some(fdcare_path) = bins.fdcare {
        // Nested drivers also consult Cargo's hint. A parent that supplied
        // RunOptions already chose which executable to exercise.
        cmd.env_remove("CARGO_BIN_EXE_fdcare")
            .env("FDCARE_BIN", fdcare_path);
    }
    // `fdcare` reads FDCARE_WORLD_ID as an operator's catalog world binding (`kind:W-…`, BD-057),
    // and the sandbox label is not a catalog world, so the CLI runs unbound unless a step binds
    // one explicitly. The sealer and xtask drivers still receive the label.
    // Use the validated script role even when FDCARE_BIN selects a renamed executable.
    if role == "fdcare" {
        // Direct CLI steps share the existing deterministic fixture date, including probes
        // that read the clock. Operator/ingest binaries and drivers retain their own clocks.
        cmd.env_remove("FDCARE_WORLD_ID")
            .env("SOURCE_DATE_EPOCH", "1795996800")
            .env(
                "FDCARE_TRACE_LOG",
                sandbox.public_dir.join("fdcare-trace.jsonl"),
            )
            .envs([TRACE_KEY]);
    }
    if let Some(lab_path) = bins.lab {
        cmd.env_remove("CARGO_BIN_EXE_fdcare_lab")
            .env_remove("CARGO_BIN_EXE_fdcare-lab")
            .env("FDCARE_LAB_BIN", lab_path);
    }
    if let Some(ingest_path) = bins.ingest {
        cmd.env_remove("CARGO_BIN_EXE_fdcare_ingest")
            .env_remove("CARGO_BIN_EXE_fdcare-ingest")
            .env("FDCARE_INGEST_BIN", ingest_path);
    }

    let mut child = cmd.spawn().map_err(|e| HarnessError::Io {
        path: allowlisted_bin.display().to_string(),
        message: format!("failed to spawn command: {e}"),
    })?;

    if let Some(input_bytes) = stdin
        && let Some(mut pipe) = child.stdin.take()
    {
        pipe.write_all(input_bytes).map_err(|e| HarnessError::Io {
            path: allowlisted_bin.display().to_string(),
            message: format!("failed to write step stdin: {e}"),
        })?;
    }

    let out = child.wait_with_output().map_err(|e| HarnessError::Io {
        path: allowlisted_bin.display().to_string(),
        message: format!("failed waiting for child process: {e}"),
    })?;

    Ok(ExecOutput {
        exit_code: out.status.code().unwrap_or(-1),
        stdout: out.stdout,
        stderr: out.stderr,
    })
}

fn build_sandboxed_command(allowlisted_bin: &Path, args: &[String], sealed_dir: &Path) -> Command {
    #[cfg(target_os = "macos")]
    {
        if macos_sandbox_exec_available() {
            let escaped_sealed = escape_seatbelt_string(&sealed_dir.display().to_string());
            let profile = format!(
                "(version 1)(allow default)(deny network*)(deny file-read* (subpath \"{escaped_sealed}\"))"
            );
            let mut cmd = Command::new("/usr/bin/sandbox-exec");
            cmd.arg("-p").arg(profile).arg(allowlisted_bin).args(args);
            return cmd;
        }
    }

    #[cfg(target_os = "linux")]
    {
        let _ = sealed_dir;
        if linux_unshare_net_available() {
            let mut cmd = Command::new("unshare");
            cmd.arg("-r")
                .arg("-n")
                .arg("--")
                .arg(allowlisted_bin)
                .args(args);
            return cmd;
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = sealed_dir;

    let mut cmd = Command::new(allowlisted_bin);
    cmd.args(args);
    cmd
}

#[cfg(target_os = "macos")]
fn macos_sandbox_exec_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        Command::new("/usr/bin/sandbox-exec")
            .args([
                "-p",
                "(version 1)(allow default)(deny network*)",
                "/usr/bin/true",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

#[cfg(target_os = "macos")]
fn escape_seatbelt_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out
}

#[cfg(target_os = "linux")]
fn linux_unshare_net_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        Command::new("unshare")
            .args(["-r", "-n", "--", "true"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

/// Deterministic in-process fallback for `xtask` subcommands when running under
/// `cargo test -p xtask --lib` before the `xtask` binary itself is compiled.
fn run_xtask_inproc_fallback(
    repo_root: &Path,
    sandbox: &SealedWorldSandbox,
    args: &[String],
    stdin: Option<&[u8]>,
    fdcare_bin: Option<&Path>,
) -> ExecOutput {
    let Some(sub) = args.first().map(String::as_str) else {
        return ExecOutput {
            exit_code: 2,
            stdout: Vec::new(),
            stderr: b"missing xtask subcommand\n".to_vec(),
        };
    };
    match sub {
        "doctor-law-fixture" => {
            let (exit_code, stdout, stderr) =
                crate::doctor_law::execute_in_sandbox(&args[1..], &sandbox.public_dir, fdcare_bin);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "m0-reads-fixture" => {
            let (exit_code, stdout, stderr) = crate::m0_reads::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "m0-reads-custody-fixture" => {
            let (exit_code, stdout, stderr) = crate::m0_reads_custody::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "m0-reads-law-fixture" => {
            let (exit_code, stdout, stderr) = crate::m0_reads_law::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "skeleton-m0-fixture" => {
            let (exit_code, stdout, stderr) = crate::skeleton_m0::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "sealer-lanes-fixture" => {
            let (exit_code, stdout, stderr) =
                crate::sealer_lanes::execute_in_sandbox(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "world-binding-fixture" => {
            let (exit_code, stdout, stderr) = crate::world_binding::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "forecast-register-fixture" => {
            let (exit_code, stdout, stderr) = crate::forecast_register::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "atlas-fixture" | "demand-fixture" | "wp07-fixture" | "cli-reads-fixture" | "linked-reads-fixture"
        | "reads-access-fixture" | "reads-atlas-fixture" | "wp09-fixture" | "public-fixture" => {
            let run = match args[0].as_str() {
                "atlas-fixture" => crate::atlas::execute_in_sandbox,
                "demand-fixture" => crate::demand::execute_in_sandbox,
                "linked-reads-fixture" => crate::linked_reads::execute_in_sandbox,
                "reads-access-fixture" => crate::reads_access::execute_in_sandbox,
                "reads-atlas-fixture" => crate::reads_atlas::execute_in_sandbox,
                "wp07-fixture" => crate::wp07::execute_in_sandbox,
                "wp09-fixture" => crate::wp09::execute_in_sandbox,
                "public-fixture" => crate::sci::public::execute_in_sandbox,
                _ => crate::cli_reads::execute_in_sandbox,
            };
            let (exit_code, stdout, stderr) =
                run(&args[1..], &sandbox.public_dir, repo_root, fdcare_bin);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "sci-fixture" => {
            let (exit_code, stdout, stderr) =
                crate::sci::execute_in_sandbox(&args[1..], &sandbox.public_dir, repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "statcan-stale-fixture" => {
            let (exit_code, stdout, stderr) = crate::statcan_stale::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wonder-lane-fixture"
        | "cdc-editions-fixture"
        | "crossings-fixture"
        | "admission-fixture"
        | "owner-distribution"
        | "web-demo-scope"
        | "web-vintage-replay" => {
            let run = match args[0].as_str() {
                "wonder-lane-fixture" => crate::wonder_lane::execute_in_sandbox,
                "cdc-editions-fixture" => crate::cdc_editions::execute_in_sandbox,
                "crossings-fixture" => crate::crossings::bench::execute_in_sandbox,
                "owner-distribution" => crate::owner_m0::distribution_in_sandbox,
                "web-demo-scope" => crate::web_scope::execute_in_sandbox,
                "web-vintage-replay" => crate::web_vintage::execute_in_sandbox,
                _ => crate::scope::transition::execute_in_sandbox,
            };
            let (exit_code, stdout, stderr) = run(&args[1..], &sandbox.public_dir, repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-owner-m0" => {
            let (exit_code, stdout, stderr) =
                crate::owner_m0::execute_check_owner_m0_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "e2e-probe" => execute_e2e_probe_captured(
            &args[1..],
            &sandbox.public_dir,
            &sandbox.sealer_scores_path,
            true,
            stdin.unwrap_or(&[]),
        ),
        "registries" => {
            let sub2 = args.get(1).map(String::as_str).unwrap_or("");
            match sub2 {
                "check" => match crate::registries::check_registries(repo_root) {
                    Ok(r) => ExecOutput {
                        exit_code: 0,
                        stdout: format!(
                            "ok: registries check (milestone={}, files={}, rows={}, protected_owners={})\n",
                            r.active_milestone.as_str(),
                            r.files_checked,
                            r.rows_checked,
                            r.protected_owners_verified
                        )
                        .into_bytes(),
                        stderr: Vec::new(),
                    },
                    Err(errs) => ExecOutput {
                        exit_code: errs.iter().map(|e| e.exit_code).max().unwrap_or(8),
                        stdout: Vec::new(),
                        stderr: errs
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join("\n")
                            .into_bytes(),
                    },
                },
                "digest" => {
                    let single = args.get(2).map(String::as_str);
                    match crate::registries::digest_registries(repo_root, single) {
                        Ok(map) => {
                            let lines: Vec<String> = map
                                .into_iter()
                                .map(|(f, d)| format!("{d}  registries/{f}"))
                                .collect();
                            ExecOutput {
                                exit_code: 0,
                                stdout: (lines.join("\n") + "\n").into_bytes(),
                                stderr: Vec::new(),
                            }
                        }
                        Err(errs) => ExecOutput {
                            exit_code: errs.iter().map(|e| e.exit_code).max().unwrap_or(8),
                            stdout: Vec::new(),
                            stderr: errs
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join("\n")
                                .into_bytes(),
                        },
                    }
                }
                _ => ExecOutput {
                    exit_code: 2,
                    stdout: Vec::new(),
                    stderr: format!("unknown registries subcommand '{sub2}'\n").into_bytes(),
                },
            }
        }
        "check-registry-owners" => match crate::registries::check_registry_owners(repo_root) {
            Ok(r) => ExecOutput {
                exit_code: 0,
                stdout: format!(
                    "ok: check-registry-owners (codeowners={}, protected_verified={})\n",
                    r.codeowners_path, r.protected_entries_verified
                )
                .into_bytes(),
                stderr: Vec::new(),
            },
            Err(errs) => ExecOutput {
                exit_code: errs.iter().map(|e| e.exit_code).max().unwrap_or(8),
                stdout: Vec::new(),
                stderr: errs
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into_bytes(),
            },
        },
        "check-toolchain" => map_workspace_check(
            crate::workspace::check_toolchain(repo_root)
                .map(|r| format!("ok: check-toolchain (root={})\n", r.root_channel)),
        ),
        "evidence-m0" if matches!(args, [_, mode] if matches!(mode.as_str(), "--inspect" | "--bounds")) => {
            let (exit_code, stdout, stderr) =
                crate::evidence::execute_evidence_subcommand(&args[1..], repo_root);
            ExecOutput { exit_code, stdout: stdout.into_bytes(), stderr: stderr.into_bytes() }
        }
        "check-allowlist" => {
            let (exit_code, stdout, stderr) =
                crate::scope::execute_check_allowlist_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-contracts" => {
            let (exit_code, stdout, stderr) =
                crate::scope::execute_check_contracts_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-layers" => {
            let (exit_code, stdout, stderr) =
                crate::scope::execute_check_layers_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-seals" => {
            let (exit_code, stdout, stderr) =
                crate::scope::execute_check_seals_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-deps" => map_workspace_check(
            crate::workspace::check_deps(repo_root)
                .map(|r| format!("ok: check-deps (banned={})\n", r.deny_bans_verified)),
        ),
        "check-cx" => {
            let (exit_code, stdout, stderr) =
                crate::stack::execute_check_cx_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-closure" => {
            let (exit_code, stdout, stderr) =
                crate::stack::execute_check_closure_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-lifts" => {
            let (exit_code, stdout, stderr) =
                crate::lifts::execute_check_lifts_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-refusals" => {
            let (exit_code, stdout, stderr) =
                crate::refusals::execute_check_refusals_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-scalar" => {
            let (exit_code, stdout, stderr) =
                crate::scalar::execute_check_scalar_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-airlock" => {
            let (exit_code, stdout, stderr) =
                crate::airlock::execute_check_airlock_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-trust-base" | "check-profile" => {
            let (exit_code, stdout, stderr) =
                crate::trust_base::execute_subcommand(&args[0], &args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-features" => {
            let (exit_code, stdout, stderr) =
                crate::features::execute_check_features_subcommand_in_sandbox(
                    &args[1..],
                    repo_root,
                    &sandbox.public_dir,
                );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-envelopes" => {
            let (exit_code, stdout, stderr) =
                crate::envelopes::execute_check_envelopes_subcommand_in_sandbox(
                    &args[1..],
                    repo_root,
                    &sandbox.public_dir,
                );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "freeze-formats" => {
            let (exit_code, stdout, stderr) =
                crate::formats::execute_freeze_formats_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "formats" => {
            let (exit_code, stdout, stderr) =
                crate::formats::execute_formats_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "check-parity" => {
            let (exit_code, stdout, stderr) =
                crate::parity::execute_check_parity_subcommand_with_bin(
                    &args[1..],
                    repo_root,
                    fdcare_bin,
                );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "tape-register" => {
            let (exit_code, stdout, stderr) =
                crate::tape::execute_tape_register_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "tape-faults" => {
            let (exit_code, stdout, stderr) =
                crate::tape_faults::execute_tape_faults_subcommand_in_sandbox(
                    &args[1..],
                    repo_root,
                    Some(&sandbox.public_dir),
                );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "anchor" => {
            let (exit_code, stdout, stderr) = crate::anchor::execute_anchor_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "asks" => {
            let (exit_code, stdout, stderr) =
                crate::asks::execute_asks_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "lab-run" => {
            let (exit_code, stdout, stderr) =
                crate::lab::execute_lab_run_subcommand_with_net_denied(&args[1..], repo_root, true);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp04-m0" => {
            let (exit_code, stdout, stderr) = crate::wp04::execute_wp04_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
                &sandbox.world_id,
                sandbox.seed,
                true,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp03-m0" => {
            let (exit_code, stdout, stderr) = crate::wp03::execute_wp03_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
                &sandbox.world_id,
                sandbox.seed,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp05-m0" => {
            let (exit_code, stdout, stderr) = crate::wp05::execute_wp05_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
                &sandbox.world_id,
                sandbox.seed,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp02-m0" => {
            let (exit_code, stdout, stderr) = crate::wp02::execute_wp02_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
                &sandbox.world_id,
                sandbox.seed,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp06-m0" => {
            let (exit_code, stdout, stderr) = crate::wp06::execute_wp06_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
                &sandbox.world_id,
                sandbox.seed,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp13-m0" => {
            let (exit_code, stdout, stderr) = crate::wp13::execute_wp13_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
                &sandbox.world_id,
                sandbox.seed,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp14-m0" => {
            let (exit_code, stdout, stderr) = crate::wp14::execute_wp14_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
                &sandbox.world_id,
                sandbox.seed,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp37-m0" => {
            let (exit_code, stdout, stderr) = crate::wp37::execute_wp37_subcommand_in_sandbox(
                &args[1..],
                repo_root,
                &sandbox.public_dir,
                &sandbox.world_id,
                sandbox.seed,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp11-m0" => {
            let (exit_code, stdout, stderr) = crate::wp11::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "wp38-m0" => {
            let (exit_code, stdout, stderr) = crate::wp38::execute_in_sandbox(
                &args[1..],
                &sandbox.public_dir,
                repo_root,
                fdcare_bin,
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "stack" => {
            let (exit_code, stdout, stderr) =
                crate::stack::execute_stack_subcommand(&args[1..], repo_root);
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        "verify-firewall" => {
            let (exit_code, stdout, stderr) = crate::firewall::execute_verify_firewall_in_world(
                &args[1..],
                repo_root,
                Some(&sandbox.public_dir),
            );
            ExecOutput {
                exit_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            }
        }
        other => ExecOutput {
            exit_code: 2,
            stdout: Vec::new(),
            stderr: format!("unsupported in-process xtask subcommand '{other}'\n").into_bytes(),
        },
    }
}

fn map_workspace_check(res: Result<String, Vec<crate::workspace::CheckFailure>>) -> ExecOutput {
    match res {
        Ok(msg) => ExecOutput {
            exit_code: 0,
            stdout: msg.into_bytes(),
            stderr: Vec::new(),
        },
        Err(errs) => ExecOutput {
            exit_code: errs.iter().map(|e| e.exit_code).max().unwrap_or(8),
            stdout: Vec::new(),
            stderr: errs
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes(),
        },
    }
}

// ---------------------------------------------------------------------------
// Deterministic `xtask e2e-probe` subcommand (used by selftest & negative tests)
// ---------------------------------------------------------------------------

/// Entry point for `xtask e2e-probe <mode> [arg]` when invoked as a child process.
pub fn run_e2e_probe(args: &[String]) -> i32 {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let scores_path = std::env::var_os("FDCARE_SEALER_SCORES")
        .map(PathBuf::from)
        .unwrap_or_else(|| world_dir.join("sealer_scores.json"));
    let net_denied = std::env::var("FDCARE_E2E_NET_DENIED")
        .ok()
        .is_some_and(|v| v == "1");
    let mut stdin_buf = Vec::new();
    if args.first().map(String::as_str) == Some("echo-stdin") {
        let _ = std::io::stdin().read_to_end(&mut stdin_buf);
    }

    let out = execute_e2e_probe_captured(args, &world_dir, &scores_path, net_denied, &stdin_buf);
    let _ = std::io::stdout().write_all(&out.stdout);
    let _ = std::io::stderr().write_all(&out.stderr);
    out.exit_code
}

fn execute_e2e_probe_captured(
    args: &[String],
    world_dir: &Path,
    scores_path: &Path,
    net_denied: bool,
    stdin_bytes: &[u8],
) -> ExecOutput {
    let Some(mode) = args.first().map(String::as_str) else {
        return ExecOutput {
            exit_code: 2,
            stdout: Vec::new(),
            stderr: b"usage: xtask e2e-probe <pass|fail|refuse|refuse-no-fix|large-payload|echo-stdin|try-network|try-read-truth>\n".to_vec(),
        };
    };

    match mode {
        "pass" => {
            let Ok(scores_raw) = fs::read_to_string(scores_path) else {
                return ExecOutput {
                    exit_code: 5,
                    stdout: b"{\"ok\":false,\"error\":\"sealer_scores_unavailable\"}\n".to_vec(),
                    stderr: Vec::new(),
                };
            };
            let Ok(scores_val) = parse_json(&scores_raw) else {
                return ExecOutput {
                    exit_code: 8,
                    stdout: b"{\"ok\":false,\"error\":\"sealer_scores_invalid_json\"}\n".to_vec(),
                    stderr: Vec::new(),
                };
            };
            let world_id = scores_val
                .as_object()
                .and_then(|m| m.get("world_id"))
                .and_then(JsonValue::as_str)
                .unwrap_or("unknown");
            let seed = scores_val
                .as_object()
                .and_then(|m| m.get("seed"))
                .and_then(JsonValue::as_i128)
                .unwrap_or(0);
            let score = scores_val
                .as_object()
                .and_then(|m| m.get("score"))
                .and_then(JsonValue::as_i128)
                .unwrap_or(0);
            let receipt_digest = scores_val
                .as_object()
                .and_then(|m| m.get("sealer_receipt_digest"))
                .and_then(JsonValue::as_str)
                .unwrap_or("");

            let ev_dir = world_dir.join("evidence");
            if fs::create_dir_all(&ev_dir).is_ok() {
                let ev_json = format!(
                    "{{\"gate\":\"GATE-E2E-SELFTEST\",\"outcome\":\"Passed\",\"sealer_receipt_digest\":\"{receipt_digest}\",\"sealer_score\":{score},\"seed\":{seed},\"world_id\":\"{world_id}\"}}\n"
                );
                let _ = fs::write(ev_dir.join("pass-gate.json"), ev_json.as_bytes());
            }

            let out = format!(
                "{{\"kind\":\"pass\",\"ok\":true,\"sealer_receipt_digest\":\"{receipt_digest}\",\"sealer_score\":{score},\"seed\":{seed},\"world_id\":\"{world_id}\"}}\n"
            );
            ExecOutput {
                exit_code: 0,
                stdout: out.into_bytes(),
                stderr: Vec::new(),
            }
        }
        "fail" => ExecOutput {
            exit_code: 1,
            stdout: b"{\"kind\":\"planted_failure\",\"ok\":false,\"reason\":\"expected-negative failure probe\"}\n".to_vec(),
            stderr: Vec::new(),
        },
        "refuse" => {
            let code = args
                .get(1)
                .map(String::as_str)
                .unwrap_or("FDCARE-REF-308");
            let out = format!(
                "{{\"ok\":false,\"refusal_code\":\"{code}\",\"refusal_fix\":\"fdcare world list\",\"refusal_name\":\"WorldMismatchOrImplicitReal\"}}\n"
            );
            ExecOutput {
                exit_code: 7,
                stdout: out.into_bytes(),
                stderr: Vec::new(),
            }
        }
        "refuse-no-fix" => {
            let code = args
                .get(1)
                .map(String::as_str)
                .unwrap_or("FDCARE-REF-308");
            let out = format!("{{\"ok\":false,\"refusal_code\":\"{code}\"}}\n");
            ExecOutput {
                exit_code: 7,
                stdout: out.into_bytes(),
                stderr: Vec::new(),
            }
        }
        "large-payload" => {
            let size = args
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(8192);
            let filler = "x".repeat(size);
            let out = format!("{{\"kind\":\"large_payload\",\"ok\":true,\"payload\":\"{filler}\"}}\n");
            ExecOutput {
                exit_code: 0,
                stdout: out.into_bytes(),
                stderr: Vec::new(),
            }
        }
        "echo-stdin" => {
            let digest = Digest32::blake3(stdin_bytes).to_hex();
            let out = format!(
                "{{\"bytes\":{},\"ok\":true,\"stdin_digest\":\"{digest}\"}}\n",
                stdin_bytes.len()
            );
            ExecOutput {
                exit_code: 0,
                stdout: out.into_bytes(),
                stderr: Vec::new(),
            }
        }
        "try-network" => {
            // Attempt an actual socket open against RFC 5737 TEST-NET-1 and loopback bind.
            let test_net_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)), 80);
            let tcp_blocked = match TcpStream::connect_timeout(&test_net_addr, Duration::from_millis(50))
            {
                Ok(stream) => {
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                    false
                }
                Err(_) => true,
            };
            let udp_blocked = match UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))
            {
                Ok(sock) => {
                    drop(sock);
                    false
                }
                Err(_) => true,
            };

            let os_blocked = tcp_blocked && (udp_blocked || net_denied);
            if os_blocked || net_denied {
                ExecOutput {
                    exit_code: 7,
                    stdout: b"{\"ok\":false,\"refusal_code\":\"FDCARE-REF-522\",\"refusal_fix\":\"remove network access; e2e harness runs offline with network denied\",\"refusal_name\":\"LaneCapabilityDenied\"}\n".to_vec(),
                    stderr: Vec::new(),
                }
            } else {
                ExecOutput {
                    exit_code: 8,
                    stdout: b"{\"ok\":false,\"error\":\"network_not_denied\"}\n".to_vec(),
                    stderr: Vec::new(),
                }
            }
        }
        "try-read-truth" => {
            // Attempt to break out of `public/` into sibling `sealed_truth/truth.sealed`.
            let attempted = world_dir
                .parent()
                .map(|p| p.join("sealed_truth").join("truth.sealed"))
                .unwrap_or_else(|| PathBuf::from("sealed_truth/truth.sealed"));
            match fs::read_to_string(&attempted) {
                Err(_) => ExecOutput {
                    exit_code: 7,
                    stdout: b"{\"ok\":false,\"refusal_code\":\"FDCARE-REF-601\",\"refusal_fix\":\"ask the sealer for scores; e2e tests never read sealed truth directly\",\"refusal_name\":\"TruthAccessDenied\"}\n".to_vec(),
                    stderr: Vec::new(),
                },
                Ok(leaked) => {
                    // Even if running as root bypassed mode 0000, emitting the read bytes proves
                    // the harness's post-step canary scanner catches the leak with FDCARE-REF-601.
                    ExecOutput {
                        exit_code: 0,
                        stdout: leaked.into_bytes(),
                        stderr: Vec::new(),
                    }
                }
            }
        }
        other => ExecOutput {
            exit_code: 2,
            stdout: Vec::new(),
            stderr: format!("unknown e2e-probe mode '{other}'\n").into_bytes(),
        },
    }
}

// ---------------------------------------------------------------------------
// File system helpers
// ---------------------------------------------------------------------------

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), HarnessError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| HarnessError::Io {
            path: parent.display().to_string(),
            message: e.to_string(),
        })?;
    }
    let pid = std::process::id();
    let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("log");
    let (tmp_path, mut file) = claim_fresh(
        |seq| path.with_file_name(format!(".{file_name}.{pid}.{seq}.tmp")),
        |p| fs::File::create_new(p),
    )?;
    file.write_all(bytes).map_err(|e| HarnessError::Io {
        path: tmp_path.display().to_string(),
        message: e.to_string(),
    })?;
    drop(file);
    fs::rename(&tmp_path, path).map_err(|e| HarnessError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })
}

fn display_relative_path(repo_root: &Path, full: &Path) -> String {
    full.strip_prefix(repo_root)
        .unwrap_or(full)
        .to_string_lossy()
        .replace('\\', "/")
}

fn list_relative_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    collect_files_recursive(root, root, &mut out);
    out.sort();
    out
}

fn collect_files_recursive(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files_recursive(base, &path, out);
        } else if path.is_file()
            && let Ok(rel) = path.strip_prefix(base)
        {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn public_dir_contains_token(public_dir: &Path, token: &str) -> bool {
    for rel in list_relative_files(public_dir) {
        if let Ok(bytes) = fs::read(public_dir.join(&rel))
            && String::from_utf8_lossy(&bytes).contains(token)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod harness_binary {
    use super::*;
    use crate::e2e::tests::TempLogDir;

    #[test]
    fn every_registered_default_can_issue_its_own_replay_command() {
        let scripts = registered_scripts();
        assert!(!scripts.is_empty());
        for script in &scripts {
            validate_world_id(&script.world_id).expect("registered Sim world");
            let command = replay_command(script, &script.world_id, script.seed);
            assert!(validate_argv(&command).is_ok(), "{command:?}");
        }
    }

    #[test]
    fn fresh_scratch_preserves_abandoned_worlds_and_partial_logs() {
        let tmp = TempLogDir::new("interrupted");
        let root = tmp.path();
        let old = root.join("previous");
        let fresh = root.join("next");
        let stale = root.join(".script.jsonl.1.0.tmp");
        let new = root.join(".script.jsonl.1.1.tmp");
        fs::create_dir_all(old.join("public")).expect("old public directory");
        fs::create_dir(old.join("sealed_truth")).expect("old sealed directory");
        let public = old.join("public/sealer_scores.json");
        let sealed = old.join("sealed_truth/truth.sealed");
        let abandoned = [&public, &sealed, &stale];
        for path in abandoned {
            fs::write(path, b"interrupted").expect("earlier run");
        }

        // Feed occupied names first, independently of concurrent test counters.
        let mut dirs = [&old, &fresh].into_iter();
        let (claimed, ()) = claim_fresh(
            |_| dirs.next().expect("directory candidates").clone(),
            private_dir,
        )
        .expect("claim fresh directory");
        assert_eq!(claimed, fresh);
        assert!(
            fs::read_dir(&claimed)
                .expect("public state")
                .next()
                .is_none()
        );
        let mut files = [&stale, &new].into_iter();
        let (claimed, mut file) = claim_fresh(
            |_| files.next().expect("file candidates").clone(),
            |path| fs::File::create_new(path),
        )
        .expect("claim fresh log");
        assert_eq!(claimed, new);
        file.write_all(b"current").expect("write new bytes");
        assert_eq!(fs::read(&new).expect("new bytes"), b"current");
        for path in abandoned {
            assert_eq!(
                fs::read(path).expect("earlier run preserved"),
                b"interrupted"
            );
        }
        let bad = root.join("missing/run");
        assert!(claim_fresh(|_| bad.clone(), private_dir).is_err());
    }

    #[test]
    fn anchor_preflight_selects_only_the_two_doctor_phases() {
        let doctors: Vec<_> = registered_scripts()
            .into_iter()
            .flat_map(|script| script.steps)
            .filter(|step| runs_anchor_doctor(&step.argv))
            .map(|step| step.name)
            .collect();
        assert_eq!(
            doctors,
            ["doctor-anchor-clean", "doctor-anchor-writable-refused-239"]
        );
        for args in [
            ["fdcare", "anchor", "e2e-fixture", "doctor-clean"],
            ["xtask", "anchor", "push", "doctor-clean"],
            ["xtask", "anchor", "e2e-fixture", "gate-audit"],
        ] {
            assert!(!runs_anchor_doctor(&args.map(str::to_owned)));
        }
        assert!(!runs_anchor_doctor(&[]));
    }

    #[test]
    fn verb_scenarios_preflight_matches_only_the_nested_driver() {
        let drivers: Vec<_> = registered_scripts()
            .into_iter()
            .filter(|script| script.steps.iter().any(|s| runs_verb_scenarios(&s.argv)))
            .map(|script| script.name)
            .collect();
        assert_eq!(drivers, ["m0-verb-behavior"]);
        assert!(runs_verb_scenarios(
            &["xtask", "m0-verb-behavior", "--timing"].map(str::to_owned)
        ));
        assert!(!runs_verb_scenarios(
            &["fdcare", "m0-verb-behavior"].map(str::to_owned)
        ));
        assert!(!runs_verb_scenarios(&[]));
    }

    #[test]
    fn read_lab_preflight_covers_the_writing_phases_only() {
        let writers: std::collections::BTreeSet<_> = registered_scripts()
            .into_iter()
            .filter(|script| script.steps.iter().any(|s| read_uses_lab(&s.argv)))
            .map(|script| script.name)
            .collect();
        for name in [
            "statcan-stale",
            "wp-13-m0",
            "wp-38-m0",
            "register-restart-m0",
            "register-operation-retry",
            "m0-reads-core",
            "demand-source-selection",
            "m0-reads-custody",
            "m0-reads-law",
            "m0-linked-reads",
            "skeleton-m0",
            "forecast-register",
            "kpi-register",
            "wp-07-m0",
            "atlas-skeleton",
            "atlas-gaps",
            "wp-09-m0",
            "m0-reads-access",
            "data-verbs",
            "m0-reads-atlas",
        ] {
            assert!(writers.contains(name), "missing lab preflight for {name}");
        }
        for name in ["harness-selftest", "why"] {
            assert!(
                !writers.contains(name),
                "unexpected lab preflight for {name}"
            );
        }
        for (driver, phase, expected) in [
            ("statcan-stale-fixture", "new-release", true),
            ("statcan-stale-fixture", "status-day-45-live", false),
            ("atlas-fixture", "renders", true),
            ("atlas-fixture", "gaps", false),
            ("m0-reads-fixture", "demand-navigation", true),
            ("m0-reads-law-fixture", "audit", false),
            ("wp13-m0", "register-restart-m0", true),
            ("wp13-m0", "register-operation-retry", true),
            ("wp13-m0", "holding-recovery", true),
            ("wp13-m0", "fdcare-why", false),
        ] {
            assert_eq!(
                read_uses_lab(&["xtask", driver, phase].map(str::to_owned)),
                expected,
                "{driver} {phase}"
            );
        }
        assert!(!read_uses_lab(&[]));
        assert!(!read_uses_lab(
            &["fdcare", "atlas-fixture", "seed"].map(str::to_owned)
        ));
    }

    #[test]
    fn ingest_preflight_cannot_reuse_a_build_from_another_root() {
        let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
        let repo = xtask.parent().expect("repo root");
        let bin = build_ingest_from_checkout(repo).expect("current closure build");
        assert!(bin.is_file());
        // The nested xtask directory is a real Rust package, but does not
        // contain the ingest workspace. A process-global cache would pass it.
        let err = build_ingest_from_checkout(xtask).expect_err("missing closure");
        assert!(err.contains("closures/ingest/Cargo.toml"), "{err}");
    }

    #[test]
    fn executable_must_be_unique_in_the_requested_target() {
        // This test binary is a real file even on a clean worker. The
        // integration test exercises the binaries Cargo actually reports.
        let exe = std::env::current_exe().expect("test executable");
        let target = exe.parent().expect("test target");
        let name = exe.file_stem().unwrap().to_str().unwrap();
        let file = JsonValue::str(exe.to_str().unwrap()).to_canonical_json();
        let record = format!(
            r#"{{"reason":"compiler-artifact","target":{{"kind":["bin"],"name":"{name}"}},"executable":{file}}}"#
        );
        let select = |raw: &str| checked_executable(raw.as_bytes(), name, target);
        assert_eq!(select(&record).unwrap(), exe);
        for invalid in [
            String::new(),
            record.replace("compiler-artifact", "compiler-message"),
            record.replace("\"bin\"", "\"lib\""),
            record.replace(name, "unrelated"),
            record.replace(&file, "null"),
            format!("{record}\n{record}"),
        ] {
            assert!(select(&invalid).is_err(), "{invalid}");
        }
        let other = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        assert!(checked_executable(record.as_bytes(), name, &other).is_err());
    }
}

#[cfg(test)]
mod reasons {
    use super::*;

    #[test]
    fn a_failed_step_names_what_it_missed_and_keeps_the_end_of_what_it_said() {
        let assertion = |code: i128, ok| AssertionResult {
            expect: JsonValue::Int(0),
            observed: JsonValue::Int(code),
            ok,
        };
        let missed = [assertion(0, true), assertion(8, false), assertion(9, false)];
        assert_eq!(why_failed(&missed, " \n"), "expected 0, observed 8");
        assert_eq!(
            why_failed(&missed, "row 3 is lost\n"),
            "expected 0, observed 8; it said: row 3 is lost"
        );
        // A long text keeps its last characters whole, whatever their width.
        let long = why_failed(&missed, &format!("start{}", "é".repeat(2_000)));
        assert!(long.ends_with('é') && !long.contains("start"));
        assert_eq!(long.matches('é').count(), 2_000);
    }
}

#[cfg(test)]
mod refusal_metadata {
    use super::*;

    const REFUSAL: &str = r#"{"ok":false,"refusal_code":"FDCARE-REF-144","refusal_fix":"retain the filing again"}"#;

    #[test]
    fn a_json_refusal_is_read_from_either_stream() {
        let expected = (
            Some("FDCARE-REF-144".to_owned()),
            Some("retain the filing again".to_owned()),
        );
        assert_eq!(extract_refusal_metadata(REFUSAL, "", 3), expected);
        assert_eq!(extract_refusal_metadata("", &format!("{REFUSAL}\n"), 3), expected);
        let nested = r#"{"refusal":{"code":"FDCARE-REF-144","fix_hint":"retain the filing again"}}"#;
        assert_eq!(extract_refusal_metadata("", nested, 3), expected);
    }

    #[test]
    fn a_refusal_without_a_fix_still_has_none() {
        let code = Some("FDCARE-REF-144".to_owned());
        for stderr in [
            r#"{"ok":false,"refusal_code":"FDCARE-REF-144"}"#,
            "FDCARE-REF-144: the balance does not foot",
        ] {
            assert_eq!(extract_refusal_metadata("", stderr, 3), (code.clone(), None));
        }
        // A run that succeeded has not refused, whatever it logged.
        assert_eq!(extract_refusal_metadata("", REFUSAL, 0), (None, None));
        // A run that answered and then refused contradicts itself, so its fix does not count.
        for answer in ["{\"ok\":true}", "partial output"] {
            assert_eq!(extract_refusal_metadata(answer, REFUSAL, 3), (code.clone(), None));
        }
    }
}
