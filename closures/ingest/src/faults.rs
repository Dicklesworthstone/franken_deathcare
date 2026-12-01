//! `GATE-TAPE-01 (f)` planted snapshot faults, ingest side (`BD-037`).
//!
//! Eight of the twelve planted faults are snapshot defects caught by this closure's own guards;
//! the other four (`backdated/*` `221`, `cross-domain-pooled/*` `226`) are forecast-ledger defects
//! caught in `fdcare-ledger` (`fdcare_ledger::tape_faults`). `xtask tape-faults` composes both
//! stages in the documented guard order `250 -> 251 -> 252 -> 221 -> 234 -> 226`.
//!
//! The ingest stage ([`run_tape_stage`]):
//!
//! 1. builds the clean Day-1 fixture snapshot set ([`run_fixture_snapshot_set`]) under
//!    `<scratch>/staging/` (the stage's input, not its output);
//! 2. plants the requested [`IngestFault`]s into that staging set (idempotent injectors);
//! 3. runs the gate pipeline over the staged crossing, guard-major: parse, `250` (every row's
//!    source registered, every gate source present), `251` (crossing seal, CAS BLAKE3 + SHA-256),
//!    `252` (`data_vintage`, mortality `pop_vintage`), `234` (gate-eligible read of each gate
//!    source), then a full [`validate_manifest_semantics`](crate::snapshot::validate_manifest_semantics)
//!    precheck of every row;
//! 4. only when every check passed, admits each row into a fresh gate store `<scratch>/gate/` and
//!    writes `<scratch>/gate/tape_gate_manifest.jsonl`;
//! 5. reads every flagged-`Stale` committed row as a plain (non-gate) monitoring read, which is the
//!    exit-`4` `Stale` outcome and never a refusal.
//!
//! A refusal leaves `<scratch>/gate/` absent: no partial manifest and no reachable CAS blob. The
//! [`Footprint`] in every report is measured from disk, never assumed.
//!
//! The faults are reachable only through `fdcare-ingest check-fault tape [--inject <ids>]`, the
//! `BD-009` probe subcommand, which builds its own fixture in a fresh scratch directory and never
//! reads or writes an operator snapshot store.

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::Digest32;
use fdcare_core::rights::{FreshnessState, TermsStatus};
use fdcare_core::time::CivilDate;

use crate::snapshot::{
    CaptureStatus, CrossingManifest, IngestGuard, IngestGuards, SnapshotReadOutcome,
    SnapshotRefusal, SnapshotStore, SourceCatalog, SourceManifest, UnsealedCrossing,
    guard_content_digest, guard_data_vintage, guard_pop_vintage, push_json_escaped,
    read_manifest_with_staleness_check, read_threshold_days, run_fixture_snapshot_set,
    sha256_bytes, validate_manifest_semantics_guarded,
};

/// Sources whose rows feed gate-eligible scoring (`wonder-provisional-residence`, `cpi-segd02`).
pub const GATE_SOURCES: [&str; 2] = ["1.02", "2.04"];

/// Staging (input) directory under the stage scratch directory.
pub const STAGING_DIR: &str = "staging";

/// Gate store directory under the stage scratch directory (exists only after a full pass).
pub const GATE_DIR: &str = "gate";

/// Gate crossing written inside [`GATE_DIR`] on a full pass.
pub const GATE_MANIFEST_FILE: &str = "tape_gate_manifest.jsonl";

/// Name of the gate crossing in refusal details (never an absolute path).
const GATE_CROSSING_ORIGIN: &str = "the staged gate crossing";

/// Source id planted by `missing/unregistered-source` (absent from `registries/sources.toml`).
pub const UNREGISTERED_SOURCE_ID: &str = "99.99";

const UNREGISTERED_PAYLOAD: &[u8] = b"{\"seriesID\":\"UNREGISTERED-FEED\",\"value\":\"1.0\"}\n";

/// Evaluation date of every read in the stage (the fixture's pull date).
#[must_use]
pub fn tape_as_of() -> CivilDate {
    CivilDate::new(2026, 11, 30).expect("static as-of date is valid")
}

/// Pull date planted by the two `stale-unflagged` faults (60 silent days at [`tape_as_of`]).
fn stale_pull_date() -> CivilDate {
    CivilDate::new(2026, 10, 1).expect("static stale pull date is valid")
}

/// One planted ingest-side snapshot fault. Each is a different defect; two per kind.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IngestFault {
    /// A row whose source id is not in `registries/sources.toml`.
    UnregisteredSource,
    /// A gate source (`2.04`) with no row in the crossing.
    AbsentGateRow,
    /// The `2.04` CAS blob's first byte overwritten after capture.
    BlobTampered,
    /// The last row dropped while the header still declares the full `manifest_count`.
    TruncatedManifest,
    /// The `7.02` row with an empty `data_vintage`.
    NoDataVintage,
    /// The `1.02` mortality row with no `pop_vintage`.
    NoPopVintage,
    /// The `2.04` row marked `Current` 60 days after its last pull (threshold 35).
    CurrentPastThreshold,
    /// The `1.02` row marked `MonthlyBatchPending` 60 days after its last pull (threshold 35).
    PendingPastThreshold,
}

impl IngestFault {
    /// Every ingest fault, in catalog order.
    pub const ALL: [Self; 8] = [
        Self::UnregisteredSource,
        Self::AbsentGateRow,
        Self::BlobTampered,
        Self::TruncatedManifest,
        Self::NoDataVintage,
        Self::NoPopVintage,
        Self::CurrentPastThreshold,
        Self::PendingPastThreshold,
    ];

    /// Order in which planted faults are applied to the staging set. Row edits run first,
    /// `AbsentGateRow` after the edits that target `2.04`, and the text-level truncation last.
    const APPLY_ORDER: [Self; 8] = [
        Self::UnregisteredSource,
        Self::NoDataVintage,
        Self::NoPopVintage,
        Self::CurrentPastThreshold,
        Self::PendingPastThreshold,
        Self::AbsentGateRow,
        Self::BlobTampered,
        Self::TruncatedManifest,
    ];

    /// Fault id, `<kind>/<variant>`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::UnregisteredSource => "missing/unregistered-source",
            Self::AbsentGateRow => "missing/absent-gate-row",
            Self::BlobTampered => "corrupt/blob-tampered",
            Self::TruncatedManifest => "corrupt/truncated-manifest",
            Self::NoDataVintage => "unvintaged/no-data-vintage",
            Self::NoPopVintage => "unvintaged/no-pop-vintage",
            Self::CurrentPastThreshold => "stale-unflagged/current-past-threshold",
            Self::PendingPastThreshold => "stale-unflagged/pending-past-threshold",
        }
    }

    /// Fault kind (the part of [`Self::id`] before `/`).
    #[must_use]
    pub fn kind(self) -> &'static str {
        self.id().split_once('/').map_or(self.id(), |(k, _)| k)
    }

    /// Fault variant (the part of [`Self::id`] after `/`).
    #[must_use]
    pub fn variant(self) -> &'static str {
        self.id().split_once('/').map_or(self.id(), |(_, v)| v)
    }

    /// The guard expected to refuse this fault.
    #[must_use]
    pub const fn guard(self) -> IngestGuard {
        match self {
            Self::UnregisteredSource | Self::AbsentGateRow => IngestGuard::SourcePresent,
            Self::BlobTampered | Self::TruncatedManifest => IngestGuard::ManifestIntact,
            Self::NoDataVintage | Self::NoPopVintage => IngestGuard::Vintaged,
            Self::CurrentPastThreshold | Self::PendingPastThreshold => IngestGuard::FreshForGate,
        }
    }

    /// Expected refusal code (`250`, `251`, `252` or `234`).
    #[must_use]
    pub const fn expected_code(self) -> u16 {
        self.guard().code()
    }

    /// Parse a fault id.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }

    fn apply_rank(self) -> usize {
        Self::APPLY_ORDER
            .iter()
            .position(|f| *f == self)
            .unwrap_or(Self::APPLY_ORDER.len())
    }

    /// Plant this fault into the staging set. Applying a fault twice leaves the same bytes.
    fn inject(self, staging: &Staging) -> Result<(), TapeSetupError> {
        match self {
            Self::UnregisteredSource => staging.rewrite_rows(|rows| {
                if rows.iter().any(|m| m.source_id == UNREGISTERED_SOURCE_ID) {
                    return Ok(());
                }
                let mut row = staging.clean_row("2.04")?.clone();
                row.source_id = UNREGISTERED_SOURCE_ID.to_owned();
                row.tape_lane = "unregistered-feed".to_owned();
                row.cas_blake3 = Digest32::blake3(UNREGISTERED_PAYLOAD);
                row.content_sha256 = sha256_bytes(UNREGISTERED_PAYLOAD);
                row.capture_status = CaptureStatus::Fixture {
                    fixture_id: "tape-fault-99.99-unregistered-feed".to_owned(),
                    byte_len: UNREGISTERED_PAYLOAD.len() as u64,
                };
                staging.write_blob(row.cas_blake3, UNREGISTERED_PAYLOAD)?;
                rows.insert(0, row);
                Ok(())
            }),
            Self::AbsentGateRow => staging.rewrite_rows(|rows| {
                rows.retain(|m| m.source_id != "2.04");
                Ok(())
            }),
            Self::BlobTampered => {
                let path = staging
                    .store
                    .cas_blob_path(staging.clean_row("2.04")?.cas_blake3);
                let mut bytes = fs::read(&path).map_err(|e| TapeSetupError::io("read blob", e))?;
                let Some(first) = bytes.first_mut() else {
                    return Err(TapeSetupError::new("the 2.04 fixture blob is empty"));
                };
                *first = b'#';
                fs::write(&path, &bytes).map_err(|e| TapeSetupError::io("write blob", e))
            }
            Self::TruncatedManifest => {
                let raw = staging.read_manifest()?;
                let declared = UnsealedCrossing::parse(&raw, false)
                    .map_err(|r| TapeSetupError::new(format!("parse staged crossing: {r}")))?
                    .declared_count();
                let keep = declared.saturating_sub(1);
                let mut out = String::with_capacity(raw.len());
                for line in raw.lines().filter(|l| !l.trim().is_empty()).take(1 + keep) {
                    out.push_str(line);
                    out.push('\n');
                }
                staging.write_manifest(&out)
            }
            Self::NoDataVintage => staging.rewrite_rows(|rows| {
                row_mut(rows, "7.02")?.data_vintage = String::new();
                Ok(())
            }),
            Self::NoPopVintage => staging.rewrite_rows(|rows| {
                row_mut(rows, "1.02")?.pop_vintage = None;
                Ok(())
            }),
            Self::CurrentPastThreshold => staging.rewrite_rows(|rows| {
                let row = row_mut(rows, "2.04")?;
                row.pull_date_utc = stale_pull_date();
                row.freshness = FreshnessState::Current;
                Ok(())
            }),
            Self::PendingPastThreshold => staging.rewrite_rows(|rows| {
                let row = row_mut(rows, "1.02")?;
                row.pull_date_utc = stale_pull_date();
                row.freshness = FreshnessState::MonthlyBatchPending;
                Ok(())
            }),
        }
    }
}

fn row_mut<'a>(
    rows: &'a mut [SourceManifest],
    source_id: &str,
) -> Result<&'a mut SourceManifest, TapeSetupError> {
    rows.iter_mut()
        .find(|m| m.source_id == source_id)
        .ok_or_else(|| TapeSetupError::new(format!("fixture row {source_id} is absent")))
}

/// The stage could not be set up (fixture build, injection, or scratch I/O). Never a guard result.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TapeSetupError {
    pub detail: String,
}

impl TapeSetupError {
    fn new(detail: impl Into<String>) -> Self {
        Self {
            detail: detail.into(),
        }
    }

    fn io(what: &str, e: std::io::Error) -> Self {
        Self::new(format!("{what}: {e}"))
    }

    /// One-line JSON (`phase: "setup"`).
    #[must_use]
    pub fn to_json_line(&self, faults: &[IngestFault]) -> String {
        let mut out = String::from("{\"ok\":false,\"command\":\"check-fault\",\"stage\":\"tape\"");
        push_faults(&mut out, faults);
        out.push_str(",\"phase\":\"setup\",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

impl std::fmt::Display for TapeSetupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "tape-fault stage setup failed: {}", self.detail)
    }
}

/// Where in the stage a refusal was raised.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StagePhase {
    /// The staged crossing did not parse (`251`, inherent: there is nothing to guard).
    Parse,
    /// One of the four ordered guards.
    Guard(IngestGuard),
    /// The full semantic validation of every row, before any write.
    Precheck,
    /// Admission into the gate store.
    Commit,
    /// A plain monitoring read of a committed row.
    Monitor,
}

impl StagePhase {
    /// Stable label (`parse`, `guard:250`, `precheck`, `commit`, `monitor`).
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Parse => "parse".to_owned(),
            Self::Guard(g) => format!("guard:{}", g.code()),
            Self::Precheck => "precheck".to_owned(),
            Self::Commit => "commit".to_owned(),
            Self::Monitor => "monitor".to_owned(),
        }
    }
}

/// What the gate store holds on disk, measured by walking `<scratch>/gate/`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Footprint {
    pub files: u64,
    pub bytes: u64,
    pub cas_blobs: u64,
    pub manifest_files: u64,
}

impl Footprint {
    /// Measure `gate_dir` (all zero when it does not exist).
    #[must_use]
    pub fn measure(gate_dir: &Path) -> Self {
        let mut fp = Self::default();
        walk(gate_dir, &mut |path, len| {
            fp.files += 1;
            fp.bytes += len;
            if path.starts_with(gate_dir.join("cas")) {
                fp.cas_blobs += 1;
            }
            if path.starts_with(gate_dir.join("manifests")) {
                fp.manifest_files += 1;
            }
        });
        fp
    }

    /// Whether nothing at all is on disk.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.files == 0 && self.bytes == 0
    }

    fn push_json(self, out: &mut String) {
        out.push_str(&format!(
            "{{\"files\":{},\"bytes\":{},\"cas_blobs\":{},\"manifest_files\":{}}}",
            self.files, self.bytes, self.cas_blobs, self.manifest_files
        ));
    }
}

fn walk(dir: &Path, visit: &mut dyn FnMut(&Path, u64)) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk(&path, visit);
        } else if let Ok(meta) = fs::metadata(&path) {
            visit(&path, meta.len());
        }
    }
}

/// A committed gate row, as handed to the forecast-ledger stage.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateRow {
    pub source_id: String,
    pub tape_lane: String,
    pub data_vintage: String,
    pub pop_vintage: Option<String>,
    pub cas_blake3: Digest32,
    pub terms_blake3: Option<Digest32>,
    pub fetched_us: i64,
}

impl GateRow {
    fn from_manifest(m: &SourceManifest) -> Self {
        Self {
            source_id: m.source_id.clone(),
            tape_lane: m.tape_lane.clone(),
            data_vintage: m.data_vintage.clone(),
            pop_vintage: m.pop_vintage.clone(),
            cas_blake3: m.cas_blake3,
            terms_blake3: match m.rights.terms {
                TermsStatus::Confirmed(d) => Some(d),
                TermsStatus::Unconfirmed | TermsStatus::Held { .. } => None,
            },
            fetched_us: m.fetched.as_micros(),
        }
    }
}

/// A plain (non-gate) read of a flagged-`Stale` committed row: exit `4`, never a refusal.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MonitorRead {
    pub source_id: String,
    pub silent_days: u32,
    pub threshold_days: u32,
}

/// Exit code of a plain read of a `Stale` lane (`GATE-TAPE-01 (f)`).
pub const STALE_READ_EXIT_CODE: i32 = 4;

/// Every guard passed and the gate store was written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TapePassReport {
    pub faults: Vec<IngestFault>,
    pub committed_rows: usize,
    pub gate_rows: Vec<GateRow>,
    pub monitor_reads: Vec<MonitorRead>,
    pub gate_manifest_blake3: Digest32,
    pub persisted: Footprint,
}

impl TapePassReport {
    /// One-line JSON (`ok: true`), free of absolute paths and timings.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::from("{\"ok\":true,\"command\":\"check-fault\",\"stage\":\"tape\"");
        push_faults(&mut out, &self.faults);
        out.push_str(&format!(
            ",\"phase\":\"pass\",\"committed_rows\":{},\"gate_manifest\":\"{GATE_DIR}/{GATE_MANIFEST_FILE}\",\"gate_manifest_blake3\":\"{}\",\"gate_rows\":[",
            self.committed_rows,
            self.gate_manifest_blake3.to_hex()
        ));
        for (i, r) in self.gate_rows.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"source_id\":");
            push_str_json(&mut out, &r.source_id);
            out.push_str(",\"tape_lane\":");
            push_str_json(&mut out, &r.tape_lane);
            out.push_str(",\"data_vintage\":");
            push_str_json(&mut out, &r.data_vintage);
            out.push_str(",\"pop_vintage\":");
            match &r.pop_vintage {
                Some(p) => push_str_json(&mut out, p),
                None => out.push_str("null"),
            }
            out.push_str(&format!(
                ",\"cas_blake3\":\"{}\",\"terms_blake3\":",
                r.cas_blake3.to_hex()
            ));
            match r.terms_blake3 {
                Some(d) => out.push_str(&format!("\"{}\"", d.to_hex())),
                None => out.push_str("null"),
            }
            out.push_str(&format!(",\"fetched_us\":{}}}", r.fetched_us));
        }
        out.push_str("],\"monitor_reads\":[");
        for (i, r) in self.monitor_reads.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"source_id\":");
            push_str_json(&mut out, &r.source_id);
            out.push_str(&format!(
                ",\"freshness_state\":\"Stale\",\"exit_code\":{STALE_READ_EXIT_CODE},\"refused\":false,\"silent_days\":{},\"threshold_days\":{}}}",
                r.silent_days, r.threshold_days
            ));
        }
        out.push_str("],\"persisted\":");
        self.persisted.push_json(&mut out);
        out.push('}');
        out
    }
}

/// A guard (or the parse/precheck/commit step) refused; nothing reached the gate store.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TapeRefusalReport {
    pub faults: Vec<IngestFault>,
    pub phase: StagePhase,
    pub refusal: SnapshotRefusal,
    pub persisted: Footprint,
}

impl TapeRefusalReport {
    /// One-line JSON (`ok: false`) carrying code, name, exit, fix, phase and the measured footprint.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::from("{\"ok\":false,\"command\":\"check-fault\",\"stage\":\"tape\"");
        push_faults(&mut out, &self.faults);
        out.push_str(",\"phase\":");
        push_str_json(&mut out, &self.phase.label());
        let r = &self.refusal;
        out.push_str(&format!(
            ",\"refusal_code\":\"{}\",\"code_num\":{},\"refusal_name\":\"{}\",\"exit_code\":{},\"refusal_fix\":",
            r.code, r.code_num, r.name, r.exit_code
        ));
        push_str_json(&mut out, r.fix);
        out.push_str(",\"source_id\":");
        match r.source_id.as_deref() {
            Some(s) => push_str_json(&mut out, s),
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":");
        push_str_json(&mut out, &r.detail);
        out.push_str(&format!(
            ",\"persisted\":{},\"persisted_footprint\":",
            !self.persisted.is_empty()
        ));
        self.persisted.push_json(&mut out);
        out.push('}');
        out
    }
}

/// Result of one stage run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TapeStageOutcome {
    Passed(TapePassReport),
    Refused(TapeRefusalReport),
}

fn push_str_json(out: &mut String, s: &str) {
    out.push('"');
    push_json_escaped(out, s);
    out.push('"');
}

fn push_faults(out: &mut String, faults: &[IngestFault]) {
    out.push_str(",\"faults\":[");
    for (i, f) in faults.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_str_json(out, f.id());
    }
    out.push(']');
}

/// The staged (input) fixture set.
struct Staging {
    store: SnapshotStore,
    manifest_path: PathBuf,
    clean: CrossingManifest,
}

impl Staging {
    fn clean_row(&self, source_id: &str) -> Result<&SourceManifest, TapeSetupError> {
        self.clean
            .manifests
            .iter()
            .find(|m| m.source_id == source_id)
            .ok_or_else(|| TapeSetupError::new(format!("clean fixture lacks {source_id}")))
    }

    fn read_manifest(&self) -> Result<String, TapeSetupError> {
        fs::read_to_string(&self.manifest_path)
            .map_err(|e| TapeSetupError::io("read staged crossing", e))
    }

    fn write_manifest(&self, text: &str) -> Result<(), TapeSetupError> {
        fs::write(&self.manifest_path, text.as_bytes())
            .map_err(|e| TapeSetupError::io("write staged crossing", e))
    }

    fn write_blob(&self, digest: Digest32, bytes: &[u8]) -> Result<(), TapeSetupError> {
        let path = self.store.cas_blob_path(digest);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| TapeSetupError::io("mkdir blob bucket", e))?;
        }
        fs::write(&path, bytes).map_err(|e| TapeSetupError::io("write blob", e))
    }

    /// Parse the staged crossing, edit its rows, and re-seal it (a well-formed crossing carrying a
    /// semantic defect, so the seal guard passes and the targeted guard must catch it).
    fn rewrite_rows(
        &self,
        edit: impl FnOnce(&mut Vec<SourceManifest>) -> Result<(), TapeSetupError>,
    ) -> Result<(), TapeSetupError> {
        let crossing = CrossingManifest::from_jsonl(&self.read_manifest()?)
            .map_err(|r| TapeSetupError::new(format!("parse staged crossing: {r}")))?;
        let mut rows = crossing.manifests;
        edit(&mut rows)?;
        let resealed =
            CrossingManifest::build(rows, crossing.contract.producer, crossing.contract.status);
        self.write_manifest(&resealed.to_canonical_jsonl())
    }
}

/// Run the ingest stage with `faults` planted (none: the positive control).
///
/// `scratch` must not exist or be empty. Returns `Err` only when the stage could not be set up.
pub fn run_tape_stage(
    faults: &[IngestFault],
    sources_registry_path: &Path,
    scratch: &Path,
) -> Result<TapeStageOutcome, TapeSetupError> {
    run_tape_stage_guarded(faults, sources_registry_path, scratch, IngestGuards::ALL)
}

enum PipelineStop {
    Refused(StagePhase, SnapshotRefusal),
    Setup(TapeSetupError),
}

struct PipelinePass {
    committed_rows: usize,
    gate_rows: Vec<GateRow>,
    monitor_reads: Vec<MonitorRead>,
    gate_manifest_blake3: Digest32,
}

/// [`run_tape_stage`] with an explicit guard set. Shipped callers pass [`IngestGuards::ALL`];
/// only unit tests can pass a set with one guard disabled.
pub(crate) fn run_tape_stage_guarded(
    faults: &[IngestFault],
    sources_registry_path: &Path,
    scratch: &Path,
    guards: IngestGuards,
) -> Result<TapeStageOutcome, TapeSetupError> {
    if scratch.exists()
        && fs::read_dir(scratch)
            .map_err(|e| TapeSetupError::io("read scratch", e))?
            .next()
            .is_some()
    {
        return Err(TapeSetupError::new(
            "scratch directory must be fresh (absent or empty)",
        ));
    }
    let mut planted = faults.to_vec();
    planted.sort_by_key(|f| f.apply_rank());
    planted.dedup();

    let staging_dir = scratch.join(STAGING_DIR);
    let (clean, manifest_path) =
        run_fixture_snapshot_set(&staging_dir, sources_registry_path, false)
            .map_err(|r| TapeSetupError::new(format!("clean fixture build refused: {r}")))?;
    let store = SnapshotStore::open(&staging_dir)
        .map_err(|r| TapeSetupError::new(format!("open staging store: {r}")))?;
    let staging = Staging {
        store,
        manifest_path,
        clean,
    };
    for fault in &planted {
        fault.inject(&staging)?;
    }
    let catalog = SourceCatalog::load_from_path(sources_registry_path)
        .map_err(|r| TapeSetupError::new(format!("load source catalog: {r}")))?;

    let gate_dir = scratch.join(GATE_DIR);
    let mut reported: Vec<IngestFault> = faults.to_vec();
    reported.sort();
    reported.dedup();
    match gate_pipeline(&staging, &catalog, &gate_dir, guards) {
        Ok(pass) => Ok(TapeStageOutcome::Passed(TapePassReport {
            faults: reported,
            committed_rows: pass.committed_rows,
            gate_rows: pass.gate_rows,
            monitor_reads: pass.monitor_reads,
            gate_manifest_blake3: pass.gate_manifest_blake3,
            persisted: Footprint::measure(&gate_dir),
        })),
        Err(PipelineStop::Refused(phase, refusal)) => {
            Ok(TapeStageOutcome::Refused(TapeRefusalReport {
                faults: reported,
                phase,
                refusal,
                persisted: Footprint::measure(&gate_dir),
            }))
        }
        Err(PipelineStop::Setup(e)) => Err(e),
    }
}

fn gate_pipeline(
    staging: &Staging,
    catalog: &SourceCatalog,
    gate_dir: &Path,
    guards: IngestGuards,
) -> Result<PipelinePass, PipelineStop> {
    let refuse = |phase: StagePhase| move |r: SnapshotRefusal| PipelineStop::Refused(phase, r);
    let raw = staging.read_manifest().map_err(PipelineStop::Setup)?;
    let unsealed = UnsealedCrossing::parse(&raw, false).map_err(refuse(StagePhase::Parse))?;
    let rows = unsealed.crossing().manifests.clone();
    let as_of = tape_as_of();

    // 250: every row's source is registered; every gate source has a row.
    let g = IngestGuard::SourcePresent;
    if guards.enforces(g) {
        for m in &rows {
            catalog
                .lookup_registered(&m.source_id)
                .map_err(refuse(StagePhase::Guard(g)))?;
        }
        for sid in GATE_SOURCES {
            unsealed
                .crossing()
                .require_source(sid, GATE_CROSSING_ORIGIN)
                .map_err(refuse(StagePhase::Guard(g)))?;
        }
    }

    // 251: crossing seal, then every CAS blob's BLAKE3 and SHA-256.
    let g = IngestGuard::ManifestIntact;
    if guards.enforces(g) {
        unsealed
            .clone()
            .verify_seal()
            .map_err(refuse(StagePhase::Guard(g)))?;
    }
    let mut payloads: Vec<Option<Vec<u8>>> = Vec::with_capacity(rows.len());
    for m in &rows {
        if m.capture_status.is_missing() {
            payloads.push(None);
            continue;
        }
        let bytes = staging
            .store
            .read_cas_blob(m)
            .map_err(refuse(StagePhase::Guard(g)))?;
        if guards.enforces(g) {
            guard_content_digest(m, &bytes).map_err(refuse(StagePhase::Guard(g)))?;
        }
        payloads.push(Some(bytes));
    }

    // 252: data vintage on every row, population vintage on mortality rows.
    let g = IngestGuard::Vintaged;
    if guards.enforces(g) {
        for m in &rows {
            guard_data_vintage(m).map_err(refuse(StagePhase::Guard(g)))?;
            guard_pop_vintage(m, false).map_err(refuse(StagePhase::Guard(g)))?;
        }
    }

    // 234: a gate-eligible read of each gate source present.
    let g = IngestGuard::FreshForGate;
    if guards.enforces(g) {
        for sid in GATE_SOURCES {
            if let Some(m) = rows.iter().find(|m| m.source_id == sid) {
                read_manifest_with_staleness_check(m, as_of, read_threshold_days(sid), true)
                    .map_err(refuse(StagePhase::Guard(g)))?;
            }
        }
    }

    // Full semantic validation of every row before the first write.
    for (m, bytes) in rows.iter().zip(&payloads) {
        validate_manifest_semantics_guarded(m, Some(catalog), bytes.as_deref(), false, guards)
            .map_err(refuse(StagePhase::Precheck))?;
    }

    // Commit: admit every row into a fresh gate store and write the gate crossing.
    let gate = SnapshotStore::open(gate_dir).map_err(refuse(StagePhase::Commit))?;
    for (m, bytes) in rows.iter().zip(&payloads) {
        gate.admit_snapshot_guarded(m, bytes.as_deref(), Some(catalog), false, guards)
            .map_err(refuse(StagePhase::Commit))?;
    }
    let contract = &unsealed.crossing().contract;
    let sealed = CrossingManifest::build(rows, contract.producer, contract.status);
    let text = sealed.to_canonical_jsonl();
    fs::write(gate_dir.join(GATE_MANIFEST_FILE), text.as_bytes())
        .map_err(|e| PipelineStop::Setup(TapeSetupError::io("write gate crossing", e)))?;

    // Plain monitoring reads of flagged-Stale rows: exit 4, never refused.
    let mut monitor_reads = Vec::new();
    for m in sealed.manifests.iter().filter(|m| m.freshness.is_stale()) {
        match read_manifest_with_staleness_check(m, as_of, read_threshold_days(&m.source_id), false)
            .map_err(refuse(StagePhase::Monitor))?
        {
            SnapshotReadOutcome::Stale {
                silent_days,
                threshold_days,
                ..
            } => monitor_reads.push(MonitorRead {
                source_id: m.source_id.clone(),
                silent_days,
                threshold_days,
            }),
            SnapshotReadOutcome::Fresh { .. } => {}
        }
    }

    let gate_rows = GATE_SOURCES
        .iter()
        .filter_map(|sid| sealed.manifests.iter().find(|m| m.source_id == *sid))
        .map(GateRow::from_manifest)
        .collect();
    Ok(PipelinePass {
        committed_rows: sealed.manifests.len(),
        gate_rows,
        monitor_reads,
        gate_manifest_blake3: Digest32::blake3(text.as_bytes()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::refusal::RefusalCatalog;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn sources_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("closures/ingest sits two levels below workspace root")
            .join("registries/sources.toml")
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "fdcare_ingest_tape_faults_{label}_{}_{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn run(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run(faults: &[IngestFault], scratch: &Path, guards: IngestGuards) -> TapeStageOutcome {
        run_tape_stage_guarded(faults, &sources_path(), scratch, guards)
            .unwrap_or_else(|e| panic!("setup failed for {faults:?}: {e}"))
    }

    fn expect_refused(outcome: TapeStageOutcome, what: &str) -> TapeRefusalReport {
        match outcome {
            TapeStageOutcome::Refused(r) => r,
            TapeStageOutcome::Passed(p) => panic!("{what} unexpectedly passed: {p:?}"),
        }
    }

    fn expect_passed(outcome: TapeStageOutcome, what: &str) -> TapePassReport {
        match outcome {
            TapeStageOutcome::Passed(p) => p,
            TapeStageOutcome::Refused(r) => panic!("{what} unexpectedly refused: {r:?}"),
        }
    }

    fn assert_catalog_refusal(r: &TapeRefusalReport, code: u16) {
        let entry = RefusalCatalog::embedded_m0()
            .get_active(code)
            .expect("catalog entry");
        assert_eq!(r.refusal.code_num, code, "{r:?}");
        assert_eq!(r.refusal.code, entry.id, "{r:?}");
        assert_eq!(r.refusal.name, entry.name, "{r:?}");
        assert_eq!(r.refusal.exit_code, i32::from(entry.exit.as_u8()), "{r:?}");
        assert_eq!(r.refusal.fix, entry.fix_hint, "{r:?}");
        assert!(!r.refusal.fix.trim().is_empty(), "fix text present");
    }

    fn assert_nothing_persisted(r: &TapeRefusalReport, scratch: &Path) {
        assert_eq!(r.persisted, Footprint::default(), "{r:?}");
        assert!(
            !scratch.join(GATE_DIR).exists(),
            "a refused stage must not create the gate store"
        );
    }

    #[test]
    fn fault_catalog_is_two_distinct_variants_per_kind() {
        let mut kinds = std::collections::BTreeMap::<&str, Vec<&str>>::new();
        for f in IngestFault::ALL {
            kinds.entry(f.kind()).or_default().push(f.variant());
            assert_eq!(IngestFault::from_id(f.id()), Some(f));
        }
        assert_eq!(kinds.len(), 4);
        for (kind, variants) in kinds {
            assert_eq!(variants.len(), 2, "{kind}");
            assert_ne!(variants[0], variants[1], "{kind}");
        }
        for g in IngestGuard::ORDER {
            assert_eq!(
                IngestFault::ALL.iter().filter(|f| f.guard() == g).count(),
                2,
                "{g:?}"
            );
        }
    }

    #[test]
    fn positive_control_passes_and_flagged_stale_read_exits_4() {
        let tmp = TempDir::new("control");
        let scratch = tmp.run("control");
        let pass = expect_passed(run(&[], &scratch, IngestGuards::ALL), "control");
        assert_eq!(pass.committed_rows, 4);
        let gate: Vec<&str> = pass
            .gate_rows
            .iter()
            .map(|r| r.source_id.as_str())
            .collect();
        assert_eq!(gate, GATE_SOURCES);
        assert_eq!(
            pass.monitor_reads,
            vec![MonitorRead {
                source_id: "1.22".to_owned(),
                silent_days: 144,
                threshold_days: 45,
            }]
        );
        assert_eq!(pass.persisted.cas_blobs, 4);
        assert_eq!(pass.persisted.manifest_files, 4);
        let gate_text =
            fs::read_to_string(scratch.join(GATE_DIR).join(GATE_MANIFEST_FILE)).expect("gate");
        let gate_crossing = CrossingManifest::from_jsonl(&gate_text).expect("sealed gate crossing");
        assert_eq!(gate_crossing.manifests.len(), 4);
        assert_eq!(
            Digest32::blake3(gate_text.as_bytes()),
            pass.gate_manifest_blake3
        );
        let line = pass.to_json_line();
        assert!(line.starts_with("{\"ok\":true,"), "{line}");
        assert!(line.contains("\"exit_code\":4,\"refused\":false"), "{line}");
        assert!(
            !line.contains(&*scratch.to_string_lossy()),
            "no absolute path"
        );

        // The same flagged row is refused only on a gate-eligible read.
        let row = gate_crossing
            .require_source("1.22", "gate")
            .expect("1.22 committed");
        assert!(matches!(
            read_manifest_with_staleness_check(row, tape_as_of(), 45, false),
            Ok(SnapshotReadOutcome::Stale { .. })
        ));
        assert_eq!(
            read_manifest_with_staleness_check(row, tape_as_of(), 45, true)
                .expect_err("gate read refuses")
                .code_num,
            234
        );
    }

    #[test]
    fn each_planted_fault_is_refused_by_its_guard_with_nothing_persisted() {
        let tmp = TempDir::new("each");
        for f in IngestFault::ALL {
            let scratch = tmp.run(&f.id().replace('/', "_"));
            let r = expect_refused(run(&[f], &scratch, IngestGuards::ALL), f.id());
            assert_eq!(r.phase, StagePhase::Guard(f.guard()), "{}", f.id());
            assert_catalog_refusal(&r, f.expected_code());
            assert_nothing_persisted(&r, &scratch);
            let line = r.to_json_line();
            assert!(line.contains("\"persisted\":false"), "{line}");
            assert!(
                !line.contains("CUUR0000SEGD02") && !line.contains("county_fips"),
                "refusal output carries no payload bytes: {line}"
            );
            assert!(!line.contains(&*scratch.to_string_lossy()), "{line}");
        }
    }

    #[test]
    fn refusals_are_idempotent_across_runs_and_double_injection() {
        let tmp = TempDir::new("idem");
        for f in IngestFault::ALL {
            let tag = f.id().replace('/', "_");
            let a = expect_refused(
                run(&[f], &tmp.run(&format!("{tag}_a")), IngestGuards::ALL),
                f.id(),
            );
            let b = expect_refused(
                run(&[f, f], &tmp.run(&format!("{tag}_b")), IngestGuards::ALL),
                f.id(),
            );
            assert_eq!(a, b, "{}", f.id());
        }
        // Applying an injector twice leaves the staged bytes unchanged.
        for f in IngestFault::ALL {
            let dir = tmp.run(&format!("double_{}", f.id().replace('/', "_")));
            let (clean, manifest_path) =
                run_fixture_snapshot_set(&dir, &sources_path(), false).expect("fixture");
            let staging = Staging {
                store: SnapshotStore::open(&dir).expect("store"),
                manifest_path,
                clean,
            };
            f.inject(&staging).expect("first injection");
            let once = snapshot_tree(&dir);
            f.inject(&staging).expect("second injection");
            assert_eq!(once, snapshot_tree(&dir), "{}", f.id());
        }
    }

    fn snapshot_tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        walk(dir, &mut |p, _| {
            out.push((p.to_path_buf(), fs::read(p).expect("read")));
        });
        out
    }

    #[test]
    fn combined_faults_refuse_with_the_first_guard_in_order() {
        use IngestFault as F;
        let tmp = TempDir::new("combo");
        let cases: [(&[IngestFault], u16); 5] = [
            (&[F::BlobTampered, F::UnregisteredSource], 250),
            (&[F::NoPopVintage, F::TruncatedManifest], 251),
            (&[F::CurrentPastThreshold, F::NoDataVintage], 252),
            (&[F::PendingPastThreshold, F::AbsentGateRow], 250),
            (&IngestFault::ALL, 250),
        ];
        for (i, (faults, code)) in cases.iter().enumerate() {
            let scratch = tmp.run(&format!("combo_{i}"));
            let r = expect_refused(run(faults, &scratch, IngestGuards::ALL), "combo");
            assert_catalog_refusal(&r, *code);
            assert_nothing_persisted(&r, &scratch);
        }
    }

    #[test]
    fn disabling_one_guard_lets_exactly_its_two_faults_through() {
        let tmp = TempDir::new("mutation");
        let baseline = expect_passed(
            run(&[], &tmp.run("unmasked_control"), IngestGuards::ALL),
            "control",
        );
        for g in IngestGuard::ORDER {
            let guards = IngestGuards::without(g);
            let control = tmp.run(&format!("{}_control", g.code()));
            // The forecast-ledger faults see exactly this stage output: unchanged by the mask.
            assert_eq!(
                expect_passed(run(&[], &control, guards), "control under mutation"),
                baseline
            );
            for f in IngestFault::ALL {
                let scratch = tmp.run(&format!("{}_{}", g.code(), f.id().replace('/', "_")));
                let outcome = run(&[f], &scratch, guards);
                if f.guard() == g {
                    let pass = expect_passed(outcome, f.id());
                    assert!(pass.persisted.files > 0, "a pass commits the gate store");
                } else {
                    let r = expect_refused(outcome, f.id());
                    assert_eq!(r.phase, StagePhase::Guard(f.guard()), "{}", f.id());
                    assert_catalog_refusal(&r, f.expected_code());
                    assert_nothing_persisted(&r, &scratch);
                }
            }
        }
    }

    #[test]
    fn a_used_scratch_directory_is_a_setup_error_not_a_refusal() {
        let tmp = TempDir::new("used");
        let scratch = tmp.run("used");
        fs::create_dir_all(&scratch).expect("mkdir");
        fs::write(scratch.join("leftover"), b"x").expect("write");
        let err = run_tape_stage(&[], &sources_path(), &scratch).expect_err("setup error");
        assert!(err.to_json_line(&[]).contains("\"phase\":\"setup\""));
    }
}
