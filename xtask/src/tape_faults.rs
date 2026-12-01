//! `xtask tape-faults`: the twelve planted snapshot faults of `GATE-TAPE-01 (f)` (`BD-037`).
//!
//! Twelve enumerated faults, two per kind (`missing`, `corrupt`, `unvintaged`, `backdated`,
//! `stale-unflagged`, `cross-domain-pooled`), each a different defect planted into a clean
//! fixture snapshot set, and each refused by a real guard:
//!
//! - the eight snapshot faults by the `fdcare-ingest` closure's own guards, through the shipped
//!   airlock binary's `BD-009` probe subcommand `fdcare-ingest check-fault tape --inject <ids>`
//!   (`fdcare_ingest::faults`, run as a subprocess: the main closure never links the ingest crate);
//! - the four forecast faults by `fdcare-ledger`'s `ForecastRegistry` guards
//!   (`fdcare_ledger::tape_faults`, in process), fed with the committed gate rows the ingest stage
//!   reports.
//!
//! Composition follows the documented guard order `250 -> 251 -> 252 -> 221 -> 234 -> 226`: an
//! ingest refusal at `250`/`251`/`252` wins; otherwise the ledger registration phase (`221`) runs;
//! otherwise an ingest `234` wins; otherwise the ledger scores (`226`). Every observed refusal is
//! cross-checked against `registries/refusals.toml` (name, exit, fix) and against the on-disk
//! footprint of the refusing stage; a fault "refuses" only if the real guard refused it.
//!
//! Mutation sensitivity (disabling one guard lets exactly its two faults through) is exercised by
//! the stage unit tests behind `cfg(test)`-only switches; no shipped path can disable a guard.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::time::DcInstant;
use fdcare_ledger::tape::Section10Lane;
use fdcare_ledger::tape_faults::{
    GateCapture, LedgerFault, LedgerPassReport, LedgerStageOutcome, run_ledger_stage,
};

use crate::e2e::run::resolve_or_build_fdcare_ingest_bin;
use crate::e2e::{JsonValue, format_json, parse_json};

/// The documented, deterministic guard order.
pub const GUARD_ORDER: [u16; 6] = [250, 251, 252, 221, 234, 226];

/// Which stage owns a fault's guard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Ingest,
    Ledger,
}

impl Stage {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ingest => "ingest",
            Self::Ledger => "ledger",
        }
    }
}

/// One enumerated planted fault.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TapeFault {
    pub id: &'static str,
    pub expected_code: u16,
    pub stage: Stage,
}

impl TapeFault {
    /// Fault kind (before `/`).
    #[must_use]
    pub fn kind(&self) -> &'static str {
        self.id.split_once('/').map_or(self.id, |(k, _)| k)
    }

    /// Fault variant (after `/`).
    #[must_use]
    pub fn variant(&self) -> &'static str {
        self.id.split_once('/').map_or(self.id, |(_, v)| v)
    }
}

const fn fault(id: &'static str, expected_code: u16, stage: Stage) -> TapeFault {
    TapeFault {
        id,
        expected_code,
        stage,
    }
}

/// The twelve enumerated faults, two per kind, in kind order.
pub const TAPE_FAULTS: [TapeFault; 12] = [
    fault("missing/unregistered-source", 250, Stage::Ingest),
    fault("missing/absent-gate-row", 250, Stage::Ingest),
    fault("corrupt/blob-tampered", 251, Stage::Ingest),
    fault("corrupt/truncated-manifest", 251, Stage::Ingest),
    fault("unvintaged/no-data-vintage", 252, Stage::Ingest),
    fault("unvintaged/no-pop-vintage", 252, Stage::Ingest),
    fault(
        "backdated/registered-after-availability",
        221,
        Stage::Ledger,
    ),
    fault("backdated/witness-overlaps-cutoff", 221, Stage::Ledger),
    fault("stale-unflagged/current-past-threshold", 234, Stage::Ingest),
    fault("stale-unflagged/pending-past-threshold", 234, Stage::Ingest),
    fault("cross-domain-pooled/pooled-authors", 226, Stage::Ledger),
    fault("cross-domain-pooled/pooled-lanes", 226, Stage::Ledger),
];

/// Combined faults: each adjacent pair of the guard order (listed later-guard first, so the input
/// order never decides), and all twelve at once.
pub const COMBOS: [&[&str]; 6] = [
    &["corrupt/blob-tampered", "missing/unregistered-source"],
    &["unvintaged/no-pop-vintage", "corrupt/truncated-manifest"],
    &[
        "backdated/registered-after-availability",
        "unvintaged/no-data-vintage",
    ],
    &[
        "stale-unflagged/current-past-threshold",
        "backdated/witness-overlaps-cutoff",
    ],
    &[
        "cross-domain-pooled/pooled-lanes",
        "stale-unflagged/pending-past-threshold",
    ],
    &[
        "cross-domain-pooled/pooled-lanes",
        "cross-domain-pooled/pooled-authors",
        "stale-unflagged/pending-past-threshold",
        "stale-unflagged/current-past-threshold",
        "backdated/witness-overlaps-cutoff",
        "backdated/registered-after-availability",
        "unvintaged/no-pop-vintage",
        "unvintaged/no-data-vintage",
        "corrupt/truncated-manifest",
        "corrupt/blob-tampered",
        "missing/absent-gate-row",
        "missing/unregistered-source",
    ],
];

/// Look up an enumerated fault by id.
#[must_use]
pub fn find_fault(id: &str) -> Option<&'static TapeFault> {
    TAPE_FAULTS.iter().find(|f| f.id == id)
}

fn order_rank(code: u16) -> usize {
    GUARD_ORDER
        .iter()
        .position(|c| *c == code)
        .unwrap_or(GUARD_ORDER.len())
}

/// The code a combination must refuse with: the first failing guard in [`GUARD_ORDER`].
#[must_use]
pub fn first_guard_code(faults: &[&TapeFault]) -> Option<u16> {
    faults
        .iter()
        .map(|f| f.expected_code)
        .min_by_key(|c| order_rank(*c))
}

/// A refusal observed from a real guard, after composition.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FinalRefusal {
    pub stage: Stage,
    pub phase: String,
    pub code: u16,
    pub name: String,
    pub exit_code: i32,
    pub fix: String,
    pub source_id: Option<String>,
    pub detail: String,
    /// Whether the refusing stage left anything behind for the refused operation.
    pub persisted: bool,
    /// Bytes the refusing stage holds for the refused operation (ingest: the gate store; ledger:
    /// segment bytes appended by the refused call).
    pub persisted_bytes_after: u64,
    /// Name, exit and fix equal `registries/refusals.toml`'s row for `code`.
    pub catalog_match: bool,
}

impl FinalRefusal {
    #[must_use]
    pub fn refusal_code(&self) -> String {
        format!("FDCARE-REF-{}", self.code)
    }
}

/// A plain read of a flagged-`Stale` row in the committed gate set.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MonitorRead {
    pub source_id: String,
    pub exit_code: i32,
    pub silent_days: i128,
    pub threshold_days: i128,
    pub refused: bool,
}

/// The ingest stage passed and committed its gate set.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IngestPass {
    pub committed_rows: i128,
    pub gate_manifest_blake3: String,
    pub monitor_reads: Vec<MonitorRead>,
    pub gate_files: i128,
    pub captures: Vec<GateCapture>,
}

/// Composition result.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Observed {
    Passed {
        ingest: IngestPass,
        ledger: LedgerPassReport,
    },
    Refused(FinalRefusal),
}

/// One composed run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Observation {
    pub faults: Vec<&'static TapeFault>,
    pub expected_code: Option<u16>,
    pub observed: Observed,
}

impl Observation {
    /// The observed refusal, if any.
    #[must_use]
    pub fn refusal(&self) -> Option<&FinalRefusal> {
        match &self.observed {
            Observed::Refused(r) => Some(r),
            Observed::Passed { .. } => None,
        }
    }

    /// Whether this run met its expectation exactly (refused by the expected code, catalog-exact,
    /// nothing persisted; or, for the control, passed with the exit-4 stale read).
    #[must_use]
    pub fn as_expected(&self) -> bool {
        match (self.expected_code, &self.observed) {
            (Some(code), Observed::Refused(r)) => {
                r.code == code && r.catalog_match && !r.persisted && r.persisted_bytes_after == 0
            }
            (None, Observed::Passed { ingest, ledger }) => {
                ledger.scoring_ran
                    && ingest
                        .monitor_reads
                        .iter()
                        .any(|m| m.source_id == "1.22" && m.exit_code == 4 && !m.refused)
            }
            _ => false,
        }
    }

    /// Process exit code for a single-run mode: the refusal's exit, `0` for a passing control, `8`
    /// for any other unmet expectation.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match (&self.observed, self.expected_code) {
            (Observed::Refused(r), _) => r.exit_code,
            (Observed::Passed { .. }, None) if self.as_expected() => 0,
            _ => 8,
        }
    }

    fn to_json(&self, mode: &str) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("command".to_owned(), JsonValue::str("tape-faults"));
        m.insert("mode".to_owned(), JsonValue::str(mode));
        m.insert(
            "as_expected".to_owned(),
            JsonValue::Bool(self.as_expected()),
        );
        m.insert(
            "faults".to_owned(),
            JsonValue::Array(self.faults.iter().map(|f| JsonValue::str(f.id)).collect()),
        );
        if let [only] = self.faults.as_slice() {
            m.insert("fault".to_owned(), JsonValue::str(only.id));
            m.insert("kind".to_owned(), JsonValue::str(only.kind()));
            m.insert("variant".to_owned(), JsonValue::str(only.variant()));
        }
        m.insert(
            "expected_code".to_owned(),
            self.expected_code
                .map_or(JsonValue::Null, |c| JsonValue::Int(i128::from(c))),
        );
        match &self.observed {
            Observed::Refused(r) => {
                m.insert("ok".to_owned(), JsonValue::Bool(false));
                m.insert("stage".to_owned(), JsonValue::str(r.stage.label()));
                m.insert("phase".to_owned(), JsonValue::str(r.phase.clone()));
                m.insert(
                    "observed_code".to_owned(),
                    JsonValue::Int(i128::from(r.code)),
                );
                m.insert("refusal_code".to_owned(), JsonValue::str(r.refusal_code()));
                m.insert("refusal_name".to_owned(), JsonValue::str(r.name.clone()));
                m.insert("refusal_fix".to_owned(), JsonValue::str(r.fix.clone()));
                m.insert(
                    "exit_code".to_owned(),
                    JsonValue::Int(i128::from(r.exit_code)),
                );
                m.insert("catalog_match".to_owned(), JsonValue::Bool(r.catalog_match));
                m.insert("persisted".to_owned(), JsonValue::Bool(r.persisted));
                m.insert(
                    "persisted_bytes_after".to_owned(),
                    JsonValue::Int(i128::from(r.persisted_bytes_after)),
                );
                m.insert(
                    "source_id".to_owned(),
                    r.source_id.clone().map_or(JsonValue::Null, JsonValue::Str),
                );
                m.insert("detail".to_owned(), JsonValue::str(r.detail.clone()));
            }
            Observed::Passed { ingest, ledger } => {
                m.insert("ok".to_owned(), JsonValue::Bool(self.as_expected()));
                m.insert("observed_code".to_owned(), JsonValue::Null);
                m.insert(
                    "exit_code".to_owned(),
                    JsonValue::Int(i128::from(self.exit_code())),
                );
                m.insert("ingest".to_owned(), ingest_json(ingest));
                m.insert("ledger".to_owned(), ledger_json(ledger));
            }
        }
        JsonValue::Object(m)
    }
}

fn ingest_json(p: &IngestPass) -> JsonValue {
    let reads = p
        .monitor_reads
        .iter()
        .map(|r| {
            JsonValue::Object(BTreeMap::from([
                ("source_id".to_owned(), JsonValue::str(r.source_id.clone())),
                ("freshness_state".to_owned(), JsonValue::str("Stale")),
                (
                    "exit_code".to_owned(),
                    JsonValue::Int(i128::from(r.exit_code)),
                ),
                ("refused".to_owned(), JsonValue::Bool(r.refused)),
                ("silent_days".to_owned(), JsonValue::Int(r.silent_days)),
                (
                    "threshold_days".to_owned(),
                    JsonValue::Int(r.threshold_days),
                ),
            ]))
        })
        .collect();
    JsonValue::Object(BTreeMap::from([
        (
            "committed_rows".to_owned(),
            JsonValue::Int(p.committed_rows),
        ),
        ("gate_files".to_owned(), JsonValue::Int(p.gate_files)),
        (
            "gate_manifest_blake3".to_owned(),
            JsonValue::str(p.gate_manifest_blake3.clone()),
        ),
        (
            "gate_rows".to_owned(),
            JsonValue::Int(i128::try_from(p.captures.len()).unwrap_or(i128::MAX)),
        ),
        ("monitor_reads".to_owned(), JsonValue::Array(reads)),
    ]))
}

fn ledger_json(p: &LedgerPassReport) -> JsonValue {
    let int = |n: usize| JsonValue::Int(i128::try_from(n).unwrap_or(i128::MAX));
    JsonValue::Object(BTreeMap::from([
        ("registrations".to_owned(), int(p.registrations)),
        ("scoring_ran".to_owned(), JsonValue::Bool(p.scoring_ran)),
        ("captures".to_owned(), int(p.captures)),
        ("resolutions".to_owned(), int(p.resolutions)),
        ("scored_requests".to_owned(), int(p.scored.len())),
    ]))
}

/// Resolved inputs of a run: the ingest binary under test and the source registry.
#[derive(Clone, Debug)]
pub struct Ctx {
    pub repo_root: PathBuf,
    pub ingest_bin: PathBuf,
    pub sources: PathBuf,
}

impl Ctx {
    /// Resolve (or build once) the `fdcare-ingest` binary from this tree.
    pub fn resolve(repo_root: &Path) -> Result<Self, String> {
        Ok(Self {
            repo_root: repo_root.to_path_buf(),
            ingest_bin: resolve_or_build_fdcare_ingest_bin(repo_root)?,
            sources: repo_root.join("registries/sources.toml"),
        })
    }
}

enum IngestResult {
    Passed(IngestPass),
    Refused(FinalRefusal),
}

fn obj_get<'a>(v: &'a JsonValue, key: &str) -> Option<&'a JsonValue> {
    v.as_object().and_then(|m| m.get(key))
}

fn get_str(v: &JsonValue, key: &str) -> Result<String, String> {
    obj_get(v, key)
        .and_then(JsonValue::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("ingest output lacks string '{key}'"))
}

fn get_int(v: &JsonValue, key: &str) -> Result<i128, String> {
    obj_get(v, key)
        .and_then(JsonValue::as_i128)
        .ok_or_else(|| format!("ingest output lacks integer '{key}'"))
}

/// Compare a refusal with its `registries/refusals.toml` row.
fn catalog_match(code: u16, name: &str, exit_code: i32, fix: &str) -> bool {
    RefusalCatalog::embedded_m0()
        .get_active(code)
        .is_some_and(|e| {
            e.name == name
                && i32::from(e.exit.as_u8()) == exit_code
                && e.fix_hint == fix
                && !fix.trim().is_empty()
        })
}

fn parse_capture(row: &JsonValue) -> Result<GateCapture, String> {
    let lane_slug = get_str(row, "tape_lane")?;
    let lane = Section10Lane::from_slug(&lane_slug)
        .ok_or_else(|| format!("gate row lane '{lane_slug}' is not a §10.4 lane"))?;
    let digest = |key: &str| -> Result<Digest32, String> {
        Digest32::from_hex(&get_str(row, key)?).map_err(|e| format!("gate row {key}: {e:?}"))
    };
    let fetched = i64::try_from(get_int(row, "fetched_us")?)
        .map_err(|_| "gate row fetched_us out of range".to_owned())?;
    Ok(GateCapture {
        lane,
        vintage: get_str(row, "data_vintage")?,
        population_vintage: obj_get(row, "pop_vintage")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned),
        content_digest: digest("cas_blake3")?,
        terms_digest: digest("terms_blake3")?,
        captured: DcInstant::from_micros(fetched),
    })
}

fn run_ingest(ctx: &Ctx, ids: &[&str], scratch: &Path) -> Result<IngestResult, String> {
    let mut cmd = Command::new(&ctx.ingest_bin);
    cmd.current_dir(&ctx.repo_root)
        .arg("check-fault")
        .arg("tape")
        .arg("--sources")
        .arg(&ctx.sources)
        .arg("--scratch")
        .arg(scratch);
    if !ids.is_empty() {
        cmd.arg("--inject").arg(ids.join(","));
    }
    let out = cmd
        .output()
        .map_err(|e| format!("spawn fdcare-ingest check-fault tape: {e}"))?;
    let exit = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let v = parse_json(line.trim()).map_err(|e| {
        format!(
            "fdcare-ingest check-fault tape exit {exit} printed no JSON ({e:?}); stderr: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })?;
    let phase = get_str(&v, "phase")?;
    let gate_dir = scratch.join("gate");
    match obj_get(&v, "ok").and_then(JsonValue::as_bool) {
        Some(true) if exit == 0 && phase == "pass" => {
            let rows = obj_get(&v, "gate_rows")
                .and_then(JsonValue::as_array)
                .ok_or("ingest pass lacks gate_rows")?;
            let captures = rows.iter().map(parse_capture).collect::<Result<_, _>>()?;
            let reads = obj_get(&v, "monitor_reads")
                .and_then(JsonValue::as_array)
                .ok_or("ingest pass lacks monitor_reads")?
                .iter()
                .map(|r| {
                    Ok(MonitorRead {
                        source_id: get_str(r, "source_id")?,
                        exit_code: i32::try_from(get_int(r, "exit_code")?)
                            .map_err(|_| "exit_code range".to_owned())?,
                        silent_days: get_int(r, "silent_days")?,
                        threshold_days: get_int(r, "threshold_days")?,
                        refused: obj_get(r, "refused").and_then(JsonValue::as_bool) != Some(false),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let persisted = obj_get(&v, "persisted").ok_or("ingest pass lacks persisted")?;
            Ok(IngestResult::Passed(IngestPass {
                committed_rows: get_int(&v, "committed_rows")?,
                gate_manifest_blake3: get_str(&v, "gate_manifest_blake3")?,
                monitor_reads: reads,
                gate_files: get_int(persisted, "files")?,
                captures,
            }))
        }
        Some(false) if phase != "setup" => {
            let code = u16::try_from(get_int(&v, "code_num")?)
                .map_err(|_| "code_num out of range".to_owned())?;
            let exit_code = i32::try_from(get_int(&v, "exit_code")?)
                .map_err(|_| "exit_code out of range".to_owned())?;
            if exit_code != exit {
                return Err(format!(
                    "fdcare-ingest exited {exit} but reported exit_code {exit_code}"
                ));
            }
            let name = get_str(&v, "refusal_name")?;
            let fix = get_str(&v, "refusal_fix")?;
            let footprint = obj_get(&v, "persisted_footprint").ok_or("lacks footprint")?;
            let bytes = get_int(footprint, "bytes")?;
            let files = get_int(footprint, "files")?;
            let reported = obj_get(&v, "persisted").and_then(JsonValue::as_bool);
            Ok(IngestResult::Refused(FinalRefusal {
                stage: Stage::Ingest,
                phase,
                code,
                catalog_match: catalog_match(code, &name, exit_code, &fix),
                name,
                exit_code,
                fix,
                source_id: obj_get(&v, "source_id")
                    .and_then(JsonValue::as_str)
                    .map(ToOwned::to_owned),
                detail: get_str(&v, "detail")?,
                // Independently of the stage's own report: the gate store must not exist.
                persisted: reported != Some(false) || files != 0 || gate_dir.exists(),
                persisted_bytes_after: u64::try_from(bytes).unwrap_or(u64::MAX),
            }))
        }
        _ => Err(format!(
            "fdcare-ingest check-fault tape could not run (exit {exit}): {line}"
        )),
    }
}

enum LedgerResult {
    Passed(LedgerPassReport),
    Refused(FinalRefusal),
}

fn ledger_result(outcome: LedgerStageOutcome) -> LedgerResult {
    match outcome {
        LedgerStageOutcome::Passed(p) => LedgerResult::Passed(p),
        LedgerStageOutcome::Refused(r) => {
            let exit_code = i32::from(r.exit_code);
            LedgerResult::Refused(FinalRefusal {
                stage: Stage::Ledger,
                phase: r.phase.label().to_owned(),
                code: r.code,
                catalog_match: catalog_match(r.code, &r.name, exit_code, &r.fix),
                name: r.name,
                exit_code,
                fix: r.fix,
                source_id: None,
                detail: r.detail,
                persisted: r.persisted.persisted(),
                persisted_bytes_after: u64::try_from(r.persisted.segment_bytes_appended)
                    .unwrap_or(u64::MAX),
            })
        }
    }
}

/// Run one composition of `faults` (empty: the positive control) in the fresh `scratch` directory.
pub fn run_composition(
    ctx: &Ctx,
    faults: &[&'static TapeFault],
    scratch: &Path,
) -> Result<Observation, String> {
    let ingest_ids: Vec<&str> = faults
        .iter()
        .filter(|f| f.stage == Stage::Ingest)
        .map(|f| f.id)
        .collect();
    let mut ledger_faults = Vec::new();
    for f in faults.iter().filter(|f| f.stage == Stage::Ledger) {
        ledger_faults.push(
            LedgerFault::from_id(f.id).ok_or_else(|| format!("unknown ledger fault {}", f.id))?,
        );
    }
    let observation = |observed| Observation {
        faults: faults.to_vec(),
        expected_code: first_guard_code(faults),
        observed,
    };

    let ingest = run_ingest(ctx, &ingest_ids, &scratch.join("ingest"))?;
    let (ingest_pass, stale_refusal) = match ingest {
        IngestResult::Refused(r) if r.code == 234 => (None, Some(r)),
        IngestResult::Refused(r) => return Ok(observation(Observed::Refused(r))),
        IngestResult::Passed(p) => (Some(p), None),
    };
    let captures = ingest_pass.as_ref().map(|p| p.captures.as_slice());
    let ledger = run_ledger_stage(&ledger_faults, captures).map_err(|e| e.to_string())?;
    let observed = match (ledger_result(ledger), stale_refusal, ingest_pass) {
        // 221 orders before 234.
        (LedgerResult::Refused(r), _, _) if r.phase == "register" => Observed::Refused(r),
        (_, Some(stale), _) => Observed::Refused(stale),
        (LedgerResult::Refused(r), None, _) => Observed::Refused(r),
        (LedgerResult::Passed(ledger), None, Some(ingest)) => Observed::Passed { ingest, ledger },
        (LedgerResult::Passed(_), None, None) => {
            return Err("ingest stage neither passed nor refused".to_owned());
        }
    };
    Ok(observation(observed))
}

/// Pick a fresh directory: `base`, else `base-1`, `base-2`, ... (never reuses or removes one).
fn fresh_dir(base: PathBuf) -> PathBuf {
    let mut dir = base.clone();
    let mut n = 0u32;
    while dir.exists() {
        n = n.saturating_add(1);
        let name = base
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("tape-faults");
        dir = base.with_file_name(format!("{name}-{n}"));
    }
    dir
}

/// Scratch base: `--scratch <dir>` (relative to `FDCARE_WORLD_DIR` when set, else to
/// `target/tape-faults/`), else `<FDCARE_WORLD_DIR>/tape-faults/<label>`, else
/// `target/tape-faults/<label>`.
fn scratch_base(
    repo_root: &Path,
    world: Option<&Path>,
    explicit: Option<&str>,
    label: &str,
) -> PathBuf {
    let base = match (explicit, world) {
        (Some(p), _) if Path::new(p).is_absolute() => PathBuf::from(p),
        (Some(p), Some(w)) => w.join(p),
        (Some(p), None) => repo_root.join("target/tape-faults").join(p),
        (None, Some(w)) => w.join("tape-faults").join(label),
        (None, None) => repo_root.join("target/tape-faults").join(label),
    };
    fresh_dir(base)
}

fn slug(id: &str) -> String {
    id.replace('/', "__")
}

/// The full suite: control, twelve faults, combinations and idempotence.
#[derive(Clone, Debug)]
pub struct SuiteReport {
    pub control: Observation,
    pub faults: Vec<Observation>,
    pub combos: Vec<Observation>,
    /// Per fault: a second run in a fresh scratch observed the identical refusal.
    pub idempotent: Vec<(&'static str, bool)>,
}

impl SuiteReport {
    #[must_use]
    pub fn faults_as_expected(&self) -> usize {
        self.faults.iter().filter(|o| o.as_expected()).count()
    }

    #[must_use]
    pub fn combos_as_expected(&self) -> usize {
        self.combos.iter().filter(|o| o.as_expected()).count()
    }

    #[must_use]
    pub fn idempotent_count(&self) -> usize {
        self.idempotent.iter().filter(|(_, ok)| *ok).count()
    }

    #[must_use]
    pub fn persisted_on_refusal(&self) -> usize {
        self.faults
            .iter()
            .chain(&self.combos)
            .filter_map(Observation::refusal)
            .filter(|r| r.persisted || r.persisted_bytes_after != 0)
            .count()
    }

    /// Whether every check holds.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.control.as_expected()
            && self.faults.len() == TAPE_FAULTS.len()
            && self.faults_as_expected() == TAPE_FAULTS.len()
            && self.combos_as_expected() == self.combos.len()
            && self.idempotent_count() == TAPE_FAULTS.len()
            && self.persisted_on_refusal() == 0
    }

    fn stale_read_exit(&self) -> Option<i32> {
        match &self.control.observed {
            Observed::Passed { ingest, .. } => ingest
                .monitor_reads
                .iter()
                .find(|m| m.source_id == "1.22")
                .map(|m| m.exit_code),
            Observed::Refused(_) => None,
        }
    }

    fn summary_line(&self) -> String {
        format!(
            "tape-faults (faults={}/{} refused as expected, control={}, stale_read_exit={}, combos={}/{} first-guard, idempotent={}/{}, persisted_on_refusal={}, order=250>251>252>221>234>226)",
            self.faults_as_expected(),
            TAPE_FAULTS.len(),
            if self.control.as_expected() {
                "pass"
            } else {
                "FAIL"
            },
            self.stale_read_exit()
                .map_or_else(|| "none".to_owned(), |c| c.to_string()),
            self.combos_as_expected(),
            self.combos.len(),
            self.idempotent_count(),
            TAPE_FAULTS.len(),
            self.persisted_on_refusal()
        )
    }

    fn to_json(&self) -> JsonValue {
        let int = |n: usize| JsonValue::Int(i128::try_from(n).unwrap_or(i128::MAX));
        let results = self
            .faults
            .iter()
            .map(|o| {
                let f = o.faults[0];
                let mut m = BTreeMap::from([
                    ("fault".to_owned(), JsonValue::str(f.id)),
                    ("kind".to_owned(), JsonValue::str(f.kind())),
                    ("variant".to_owned(), JsonValue::str(f.variant())),
                    (
                        "expected_code".to_owned(),
                        JsonValue::Int(i128::from(f.expected_code)),
                    ),
                    ("as_expected".to_owned(), JsonValue::Bool(o.as_expected())),
                ]);
                if let Some(r) = o.refusal() {
                    m.insert(
                        "observed_code".to_owned(),
                        JsonValue::Int(i128::from(r.code)),
                    );
                    m.insert(
                        "exit_code".to_owned(),
                        JsonValue::Int(i128::from(r.exit_code)),
                    );
                    m.insert("persisted".to_owned(), JsonValue::Bool(r.persisted));
                } else {
                    m.insert("observed_code".to_owned(), JsonValue::Null);
                }
                JsonValue::Object(m)
            })
            .collect();
        JsonValue::Object(BTreeMap::from([
            ("ok".to_owned(), JsonValue::Bool(self.passed())),
            ("command".to_owned(), JsonValue::str("tape-faults")),
            ("mode".to_owned(), JsonValue::str("suite")),
            ("faults_total".to_owned(), int(TAPE_FAULTS.len())),
            (
                "faults_refused_as_expected".to_owned(),
                int(self.faults_as_expected()),
            ),
            (
                "control_passed".to_owned(),
                JsonValue::Bool(self.control.as_expected()),
            ),
            (
                "stale_read_exit_code".to_owned(),
                self.stale_read_exit()
                    .map_or(JsonValue::Null, |c| JsonValue::Int(i128::from(c))),
            ),
            ("combos_total".to_owned(), int(self.combos.len())),
            (
                "combos_first_guard".to_owned(),
                int(self.combos_as_expected()),
            ),
            ("idempotent".to_owned(), int(self.idempotent_count())),
            (
                "persisted_on_refusal".to_owned(),
                int(self.persisted_on_refusal()),
            ),
            (
                "guard_order".to_owned(),
                JsonValue::Array(
                    GUARD_ORDER
                        .iter()
                        .map(|c| JsonValue::Int(i128::from(*c)))
                        .collect(),
                ),
            ),
            ("results".to_owned(), JsonValue::Array(results)),
        ]))
    }
}

fn resolve_combo(ids: &[&str]) -> Result<Vec<&'static TapeFault>, String> {
    ids.iter()
        .map(|id| find_fault(id).ok_or_else(|| format!("unknown tape fault '{id}'")))
        .collect()
}

/// Run the whole suite under `base` (each run gets its own fresh subdirectory).
pub fn run_suite(ctx: &Ctx, base: &Path) -> Result<SuiteReport, String> {
    let control = run_composition(ctx, &[], &fresh_dir(base.join("control")))?;
    let mut faults = Vec::with_capacity(TAPE_FAULTS.len());
    let mut idempotent = Vec::with_capacity(TAPE_FAULTS.len());
    for f in &TAPE_FAULTS {
        let first = run_composition(ctx, &[f], &fresh_dir(base.join(slug(f.id))))?;
        let again = run_composition(
            ctx,
            &[f, f],
            &fresh_dir(base.join(format!("{}-again", slug(f.id)))),
        )?;
        idempotent.push((
            f.id,
            first.refusal().is_some() && first.refusal() == again.refusal(),
        ));
        faults.push(first);
    }
    let mut combos = Vec::with_capacity(COMBOS.len());
    for (i, ids) in COMBOS.iter().enumerate() {
        let set = resolve_combo(ids)?;
        combos.push(run_composition(
            ctx,
            &set,
            &fresh_dir(base.join(format!("combo-{i}"))),
        )?);
    }
    Ok(SuiteReport {
        control,
        faults,
        combos,
        idempotent,
    })
}

const USAGE_FIX: &str = "use `xtask tape-faults [--json] | --control | --fault <kind/variant> | --combo <id,id,...>` with `[--scratch <dir>]`";

/// Execute `xtask tape-faults`, returning `(exit_code, stdout, stderr)`.
///
/// - no mode: the full suite; prints `ok: tape-faults (...)` (or a JSON summary with `--json`),
///   exit `0`, or `FAIL: ...` with exit `8`;
/// - `--control`: the clean set; JSON, exit `0` when it passes with the exit-4 stale read;
/// - `--fault <id>` / `--combo <id,id,...>`: JSON, exit = the observed refusal's exit code (`8` if
///   nothing refused).
///
/// Harness errors (the ingest binary cannot be built or run) exit `5`.
#[must_use]
pub fn execute_tape_faults_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    execute_tape_faults_subcommand_in_sandbox(args, repo_root, world.as_deref())
}

/// [`execute_tape_faults_subcommand`] with an explicit sandbox world directory (the e2e harness's
/// in-process path, where `FDCARE_WORLD_DIR` is not in this process's environment).
#[must_use]
pub fn execute_tape_faults_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world: Option<&Path>,
) -> (i32, String, String) {
    let mut json_mode = false;
    let mut mode: Option<(&str, String)> = None;
    let mut scratch: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        match flag {
            "--json" => json_mode = true,
            "--control" if mode.is_none() => mode = Some(("control", String::new())),
            "--fault" | "--combo" | "--scratch" => {
                let Some(value) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        format!("FDCARE-REF-346: {flag} needs a value [fix: {USAGE_FIX}]\n"),
                    );
                };
                i += 1;
                match flag {
                    "--scratch" => scratch = Some(value.clone()),
                    _ if mode.is_none() => mode = Some((&flag[2..], value.clone())),
                    _ => {
                        return (
                            2,
                            String::new(),
                            format!("FDCARE-REF-346: one mode per run [fix: {USAGE_FIX}]\n"),
                        );
                    }
                }
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!(
                        "FDCARE-REF-346: unknown tape-faults flag '{other}' [fix: {USAGE_FIX}]\n"
                    ),
                );
            }
        }
        i += 1;
    }

    let single: Option<(&str, Vec<&'static TapeFault>)> = match &mode {
        None => None,
        Some(("control", _)) => Some(("control", Vec::new())),
        Some((kind, value)) => {
            let ids: Vec<&str> = value
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            match resolve_combo(&ids) {
                Ok(set) if !set.is_empty() && (*kind == "combo" || set.len() == 1) => {
                    Some((if *kind == "combo" { "combo" } else { "fault" }, set))
                }
                Ok(_) => {
                    return (
                        2,
                        String::new(),
                        format!(
                            "FDCARE-REF-346: --{kind} takes {} [fix: {USAGE_FIX}]\n",
                            if *kind == "combo" {
                                "one or more ids"
                            } else {
                                "exactly one id"
                            }
                        ),
                    );
                }
                Err(e) => {
                    let known: Vec<&str> = TAPE_FAULTS.iter().map(|f| f.id).collect();
                    return (
                        2,
                        String::new(),
                        format!(
                            "FDCARE-REF-346: {e} [fix: use one of: {}]\n",
                            known.join(", ")
                        ),
                    );
                }
            }
        }
    };

    let ctx = match Ctx::resolve(repo_root) {
        Ok(c) => c,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("tape-faults: cannot build the fdcare-ingest binary under test: {e}\n"),
            );
        }
    };

    match single {
        Some((label, set)) => {
            let scratch_label = match label {
                "control" => "control".to_owned(),
                "fault" => slug(set[0].id),
                _ => "combo".to_owned(),
            };
            let dir = scratch_base(repo_root, world, scratch.as_deref(), &scratch_label);
            match run_composition(&ctx, &set, &dir) {
                Ok(obs) => {
                    let code = obs.exit_code();
                    let mut err = String::new();
                    if !obs.as_expected() {
                        let _ = writeln!(err, "tape-faults: {label} did not meet its expectation");
                    }
                    (code, format!("{}\n", format_json(&obs.to_json(label))), err)
                }
                Err(e) => (5, String::new(), format!("tape-faults: {e}\n")),
            }
        }
        None => {
            let dir = scratch_base(repo_root, world, scratch.as_deref(), "suite");
            match run_suite(&ctx, &dir) {
                Ok(report) => {
                    let ok = report.passed();
                    let stdout = if json_mode {
                        format!("{}\n", format_json(&report.to_json()))
                    } else if ok {
                        format!("ok: {}\n", report.summary_line())
                    } else {
                        String::new()
                    };
                    let mut stderr = String::new();
                    if !ok {
                        let _ = writeln!(stderr, "FAIL: {}", report.summary_line());
                        for o in report.faults.iter().chain(&report.combos) {
                            if !o.as_expected() {
                                let _ = writeln!(stderr, "  {}", format_json(&o.to_json("fault")));
                            }
                        }
                        if !report.control.as_expected() {
                            let _ = writeln!(
                                stderr,
                                "  {}",
                                format_json(&report.control.to_json("control"))
                            );
                        }
                    }
                    (if ok { 0 } else { 8 }, stdout, stderr)
                }
                Err(e) => (5, String::new(), format!("tape-faults: {e}\n")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under the repo root")
            .to_path_buf()
    }

    #[test]
    fn tape_faults_catalog_is_twelve_faults_two_per_kind_in_guard_order() {
        let mut kinds: Vec<&str> = Vec::new();
        for f in &TAPE_FAULTS {
            if !kinds.contains(&f.kind()) {
                kinds.push(f.kind());
            }
            assert_eq!(find_fault(f.id), Some(f));
        }
        assert_eq!(
            kinds,
            [
                "missing",
                "corrupt",
                "unvintaged",
                "backdated",
                "stale-unflagged",
                "cross-domain-pooled"
            ]
        );
        for (kind, code) in kinds.iter().zip([250, 251, 252, 221, 234, 226]) {
            let of: Vec<_> = TAPE_FAULTS.iter().filter(|f| f.kind() == *kind).collect();
            assert_eq!(of.len(), 2, "{kind}");
            assert_ne!(of[0].variant(), of[1].variant(), "{kind}");
            assert!(of.iter().all(|f| f.expected_code == code), "{kind}");
        }
        for f in TAPE_FAULTS.iter().filter(|f| f.stage == Stage::Ledger) {
            let lf = LedgerFault::from_id(f.id).expect("ledger fault id");
            assert_eq!(lf.expected_code(), f.expected_code);
        }
        assert_eq!(LedgerFault::ALL.len(), 4);
    }

    #[test]
    fn tape_faults_first_guard_follows_documented_order() {
        let expected = [250, 251, 252, 221, 234, 250];
        for (ids, code) in COMBOS.iter().zip(expected) {
            let set = resolve_combo(ids).expect("known ids");
            assert_eq!(first_guard_code(&set), Some(code), "{ids:?}");
        }
        assert_eq!(first_guard_code(&[]), None);
    }

    #[test]
    fn tape_faults_unknown_flag_and_fault_are_usage_errors() {
        let root = repo_root();
        let (code, _, err) = execute_tape_faults_subcommand(&["--bogus".to_owned()], &root);
        assert_eq!(code, 2);
        assert!(err.contains("FDCARE-REF-346"));
        let (code, _, err) = execute_tape_faults_subcommand(
            &["--fault".to_owned(), "missing/nope".to_owned()],
            &root,
        );
        assert_eq!(code, 2);
        assert!(err.contains("missing/unregistered-source"));
    }

    #[test]
    fn tape_faults_suite_refuses_all_twelve_and_passes_the_control() {
        let root = repo_root();
        let ctx = Ctx::resolve(&root).expect("fdcare-ingest under test");
        let base = fresh_dir(root.join("target/tape-faults/unit-suite"));
        let report = run_suite(&ctx, &base).expect("suite ran");
        for o in &report.faults {
            let f = o.faults[0];
            let r = o
                .refusal()
                .unwrap_or_else(|| panic!("{} was not refused: {o:?}", f.id));
            assert_eq!(r.code, f.expected_code, "{}: {r:?}", f.id);
            assert_eq!(r.stage, f.stage, "{}", f.id);
            assert!(r.catalog_match, "{}: {r:?}", f.id);
            assert!(!r.fix.is_empty());
            assert!(!r.persisted, "{}: {r:?}", f.id);
            assert_eq!(r.persisted_bytes_after, 0, "{}", f.id);
            if f.stage == Stage::Ingest {
                assert_eq!(r.phase, format!("guard:{}", f.expected_code), "{}", f.id);
            }
        }
        assert!(report.control.as_expected(), "{:?}", report.control);
        assert_eq!(report.stale_read_exit(), Some(4));
        assert_eq!(
            report.combos_as_expected(),
            COMBOS.len(),
            "{:?}",
            report.combos
        );
        assert_eq!(report.idempotent_count(), TAPE_FAULTS.len());
        assert!(report.passed());
        let line = report.summary_line();
        assert!(line.contains("faults=12/12"), "{line}");
        assert!(!format_json(&report.to_json()).contains(&*base.to_string_lossy()));
    }
}
