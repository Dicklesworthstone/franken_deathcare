//! Deterministic `asupersync::lab::LabRuntime` harness, 12 fed oracles (`E110`),
//! fault-injecting [`Store`] (`FaultInjectingStore`), executable lab suites
//! (`a1`, `a2`, `b`, `sec`, `all`), and CLI driver for the never-shipped
//! `fdcare-lab` binary (`crates/fdcare-runtime/lab/main.rs`) run by `xtask lab-run`
//! (plan §29.1, §29.9; `BD-013`).
//!
//! # Hard Substrate Invariants
//! - Constructs `asupersync::lab::LabRuntime::new(LabConfig::new(seed))` **directly**
//!   (ungated, §29.1). `#[lab_test]` is **never** used (it requires `proc-macros` and
//!   `test-internals`, which are forbidden by `ADR-SUB-02` / `P-3`).
//! - Built with `default-features = false` and exactly `["slim-runtime-profile", "process"]`.
//! - Only the **12 fed oracles** (`E110`, matching `LAB_RUNTIME_FED_ORACLE_NAMES` from
//!   `asupersync =0.7.0`) count. Any upstream rename or missing oracle fails the harness.
//! - Per-seed trace digests are FDC-owned canonical BLAKE3 digests (`INV-CX-8`), **never**
//!   `asupersync::trace_fingerprint`.
//! - Zero personal data in any trace, log, or verdict (`INV-P10`).

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use asupersync::cx::{ChildRegionSpec, Cx};
use asupersync::fs::File;
use asupersync::lab::oracle::LAB_RUNTIME_FED_ORACLE_NAMES;
use asupersync::lab::{LabConfig, LabRunReport, LabRuntime};
use asupersync::net::TcpStream;
use asupersync::types::Budget;

use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::kernelctl::PhiloxKey;
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{
    AppendRequest, CellId, CellMacKey, CommittedHead, InMemoryFaultStore, LedgerReader,
    LedgerRefusal, LedgerWriter, NoopTraceSink, QuarantineInfo, RecordKind, RecordTime, Store,
    WriterLease, recover_cell,
};

use crate::guards::{
    FORBIDDEN_ASUPERSYNC_FEATURES, PINNED_ASUPERSYNC_VERSION, REQUIRED_ASUPERSYNC_FEATURES,
    RuntimeRefusal, RuntimeTraceEvent, RuntimeTraceSink, VecRuntimeTraceSink, push_json_escaped,
};
use crate::regions::{
    ComputeCaps, EpisodeId, LabRegionTree, OperationsCaps, ProcessCaps, build_in_process_runtime,
};
use crate::sec::{
    ScoringCaps, assert_sec_a, assert_sec_b, assert_sec_c, assert_sec_d, assert_sec_f,
    extract_io_capability_denied, run_gate_as_sec_01_suite,
};

// ============================================================================
// Exact 12 Fed Oracles (E110, asupersync =0.7.0 README & LAB_RUNTIME_FED_ORACLE_NAMES)
// ============================================================================

/// The exact 12 `LabRuntime`-fed oracles that count for `GATE-AS-RUN-01` (`E110`).
///
/// Re-listed verbatim from the pinned `asupersync =0.7.0` README and
/// `asupersync::lab::oracle::LAB_RUNTIME_FED_ORACLE_NAMES`:
/// task leak, obligation leak, quiescence, loser drain, finalizer, region tree,
/// deadline monotonicity, cancellation protocol, cancellation-witness consistency,
/// DOWN-message order, managed-supervisor restarts, and GenServer replies.
pub const FED_ORACLE_NAMES: [&str; 12] = [
    "task_leak",
    "obligation_leak",
    "quiescence",
    "loser_drain",
    "finalizer",
    "region_tree",
    "deadline_monotone",
    "cancellation_protocol",
    "cancel_correctness",
    "down_order",
    "supervision",
    "reply_linearity",
];

/// Canonical binary name of the never-shipped lab harness binary (`crates/fdcare-runtime/lab/main.rs`).
pub const LAB_HARNESS_BIN_NAME: &str = "fdcare-lab";

/// Canonical crate-relative path of the lab harness binary entrypoint.
pub const LAB_HARNESS_BIN_PATH: &str = "lab/main.rs";

/// Verify that [`FED_ORACLE_NAMES`] matches `asupersync`'s pinned `LAB_RUNTIME_FED_ORACLE_NAMES`
/// verbatim (a rename, removal, or addition fails the harness loudly).
pub fn verify_fed_oracle_roster() -> Result<(), LabHarnessError> {
    if FED_ORACLE_NAMES.as_slice() != LAB_RUNTIME_FED_ORACLE_NAMES {
        return Err(LabHarnessError::OracleRosterDrift {
            expected: FED_ORACLE_NAMES.iter().map(|s| (*s).to_owned()).collect(),
            actual: LAB_RUNTIME_FED_ORACLE_NAMES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
        });
    }
    Ok(())
}

// ============================================================================
// Errors & Suites
// ============================================================================

/// Typed error returned by the lab harness.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LabHarnessError {
    InvalidArgument(String),
    OracleRosterDrift {
        expected: Vec<String>,
        actual: Vec<String>,
    },
    MissingOracleInReport {
        oracle: &'static str,
    },
    Runtime(RuntimeRefusal),
    Ledger(String),
    Allowlist(String),
    Io {
        path: String,
        message: String,
    },
}

impl LabHarnessError {
    /// CLI exit code (plan §S10: never `1`).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::InvalidArgument(_) => 2,
            Self::Io { .. } => 5,
            Self::Runtime(r) => r.exit_code(),
            Self::OracleRosterDrift { .. }
            | Self::MissingOracleInReport { .. }
            | Self::Ledger(_)
            | Self::Allowlist(_) => 8,
        }
    }
}

impl fmt::Display for LabHarnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(msg) => write!(f, "invalid lab-run argument: {msg}"),
            Self::OracleRosterDrift { expected, actual } => write!(
                f,
                "12 fed oracle roster drift at asupersync {PINNED_ASUPERSYNC_VERSION}: expected {expected:?}, got {actual:?}"
            ),
            Self::MissingOracleInReport { oracle } => write!(
                f,
                "required fed oracle '{oracle}' absent from LabRunReport::oracle_report"
            ),
            Self::Runtime(r) => write!(f, "{r}"),
            Self::Ledger(msg) => write!(f, "lab ledger error: {msg}"),
            Self::Allowlist(msg) => write!(f, "lab allowlist/feature violation: {msg}"),
            Self::Io { path, message } => write!(f, "lab I/O error at '{path}': {message}"),
        }
    }
}

impl std::error::Error for LabHarnessError {}

impl From<RuntimeRefusal> for LabHarnessError {
    fn from(r: RuntimeRefusal) -> Self {
        Self::Runtime(r)
    }
}

/// Named executable lab suites driven by `fdcare-lab` / `xtask lab-run`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LabSuite {
    /// `GATE-AS-RUN-01 (a1)`: `LedgerWriter` custody append under `LabRuntime` cancellation & await-point checks.
    A1,
    /// `GATE-AS-RUN-01 (a2)`: `LedgerWriter` custody append under seeded fault-injecting `Store` (torn write, fsync error, ENOSPC) + crash recovery.
    A2,
    /// `GATE-AS-RUN-01 (b)`: `EpisodeRegion` open, run, cancel, and quiescence-checked close (`INV-CX-6`, `INV-CX-8`).
    B,
    /// `GATE-AS-SEC-01`: real R5 `INT-AS-SEC-001 (a)-(f)` capability, macaroon, ATP, IO-denial, and `0.7.0` inheritance suite.
    Sec,
    /// All four executable suites (`a1`, `a2`, `b`, `sec`).
    All,
}

impl LabSuite {
    /// Parse a CLI suite selector (`a1 | a2 | b | sec | all`).
    pub fn parse(raw: &str) -> Result<Self, LabHarnessError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "a1" => Ok(Self::A1),
            "a2" => Ok(Self::A2),
            "b" => Ok(Self::B),
            "sec" => Ok(Self::Sec),
            "all" => Ok(Self::All),
            other => Err(LabHarnessError::InvalidArgument(format!(
                "unknown --suite '{other}'; expected one of: a1, a2, b, sec, all"
            ))),
        }
    }

    /// Canonical lowercase CLI name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::A1 => "a1",
            Self::A2 => "a2",
            Self::B => "b",
            Self::Sec => "sec",
            Self::All => "all",
        }
    }

    /// Expand `All` into the concrete suites executed per seed.
    #[must_use]
    pub const fn expand(self) -> &'static [Self] {
        match self {
            Self::A1 => &[Self::A1],
            Self::A2 => &[Self::A2],
            Self::B => &[Self::B],
            Self::Sec => &[Self::Sec],
            Self::All => &[Self::A1, Self::A2, Self::B, Self::Sec],
        }
    }
}

// ============================================================================
// Fault-Injecting Store (real fdcare_ledger::ledger::Store impl for BD-013/BD-015)
// ============================================================================

/// Specific fsync barrier targeted by [`SeededFaultRule::FsyncError`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FsyncTarget {
    Cas,
    Segment,
    Head,
    Dir,
}

impl FsyncTarget {
    #[must_use]
    pub const fn op_name(self) -> &'static str {
        match self {
            Self::Cas => "fsync_cas",
            Self::Segment => "fsync_segment",
            Self::Head => "fsync_head",
            Self::Dir => "fsync_dir",
        }
    }
}

/// Deterministic crash/storage fault injected by [`FaultInjectingStore`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SeededFaultRule {
    /// Truncate the next `append_segment_bytes` call at `byte_offset` bytes (writing a real
    /// torn tail into the segment) and return `LedgerRefusal::StoreIo`.
    TornWrite { byte_offset: usize },
    /// Fail the `(after_hits + 1)`-th call to the targeted fsync barrier with `LedgerRefusal::StoreIo`.
    FsyncError {
        target: FsyncTarget,
        after_hits: usize,
    },
    /// Fail writes once cumulative written bytes exceed `after_bytes` with `LedgerRefusal::StoreIo` (`ENOSPC`).
    Enospc { after_bytes: usize },
}

/// Record of one fault actually triggered during a lab seed run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InjectedFaultRecord {
    pub kind: &'static str,
    pub op: &'static str,
    pub byte_offset: Option<usize>,
    pub detail: String,
}

/// Deterministic fault-injecting [`Store`] wrapping [`InMemoryFaultStore`] with seeded
/// torn-write, fsync-error, and ENOSPC injection (`BD-013`, `BD-015`).
///
/// Crash faults are FDC's own because `asupersync`'s lab `HostCrash` faults are simulated
/// network faults that tear no write and lose no fsync (plan §29.1).
#[derive(Clone, Debug)]
pub struct FaultInjectingStore {
    inner: InMemoryFaultStore,
    rules: Vec<SeededFaultRule>,
    fsync_cas_hits: usize,
    fsync_segment_hits: usize,
    fsync_head_hits: usize,
    fsync_dir_hits: usize,
    bytes_written: usize,
    injected: Vec<InjectedFaultRecord>,
}

impl FaultInjectingStore {
    /// Construct a fresh fault-injecting store with MAC keys deterministically derived from `seed`.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut key_seed = Vec::with_capacity(32);
        key_seed.extend_from_slice(b"FDCARE-LAB-STORE-V1:");
        key_seed.extend_from_slice(&seed.to_le_bytes());
        Self {
            inner: InMemoryFaultStore::new(&key_seed),
            rules: Vec::new(),
            fsync_cas_hits: 0,
            fsync_segment_hits: 0,
            fsync_head_hits: 0,
            fsync_dir_hits: 0,
            bytes_written: 0,
            injected: Vec::new(),
        }
    }

    /// Arm one fault rule (consumed once triggered).
    pub fn arm_fault(&mut self, rule: SeededFaultRule) {
        self.rules.push(rule);
    }

    /// Arm multiple fault rules in order.
    pub fn arm_faults(&mut self, rules: impl IntoIterator<Item = SeededFaultRule>) {
        self.rules.extend(rules);
    }

    /// Simulate process restart after a crash: drops active writer leases and disarms remaining
    /// transient fault rules while preserving every durable and torn byte on storage.
    pub fn simulate_crash_restart(&mut self) {
        self.inner.simulate_restart();
        self.rules.clear();
        self.fsync_cas_hits = 0;
        self.fsync_segment_hits = 0;
        self.fsync_head_hits = 0;
        self.fsync_dir_hits = 0;
    }

    /// Faults that actually fired during execution.
    #[must_use]
    pub fn injected_faults(&self) -> &[InjectedFaultRecord] {
        &self.injected
    }

    /// Cumulative bytes written through `put_cas_object` and `append_segment_bytes`.
    #[must_use]
    pub const fn bytes_written(&self) -> usize {
        self.bytes_written
    }

    /// Inspect raw segment bytes (including any torn uncommitted tail).
    #[must_use]
    pub fn raw_segment_bytes(&self, world: WorldKind, cell: CellId, epoch: u64) -> Vec<u8> {
        self.inner.raw_segment_bytes(world, cell, epoch)
    }

    fn check_enospc(&mut self, op: &'static str, write_len: usize) -> Result<(), LedgerRefusal> {
        let next_total = self.bytes_written.saturating_add(write_len);
        if let Some(pos) = self.rules.iter().position(|r| {
            matches!(r, SeededFaultRule::Enospc { after_bytes } if next_total > *after_bytes)
        }) {
            let SeededFaultRule::Enospc { after_bytes } = self.rules.remove(pos) else {
                unreachable!()
            };
            let detail = format!("ENOSPC at {op}: cumulative {next_total} > limit {after_bytes}");
            self.injected.push(InjectedFaultRecord {
                kind: "enospc",
                op,
                byte_offset: Some(after_bytes),
                detail: detail.clone(),
            });
            return Err(LedgerRefusal::StoreIo { op, detail });
        }
        Ok(())
    }

    fn check_fsync_fault(&mut self, target: FsyncTarget) -> Result<(), LedgerRefusal> {
        let counter = match target {
            FsyncTarget::Cas => &mut self.fsync_cas_hits,
            FsyncTarget::Segment => &mut self.fsync_segment_hits,
            FsyncTarget::Head => &mut self.fsync_head_hits,
            FsyncTarget::Dir => &mut self.fsync_dir_hits,
        };
        let prior_hits = *counter;
        *counter = counter.saturating_add(1);

        if let Some(pos) = self.rules.iter().position(|r| {
            matches!(
                r,
                SeededFaultRule::FsyncError {
                    target: t,
                    after_hits
                } if *t == target && prior_hits >= *after_hits
            )
        }) {
            self.rules.remove(pos);
            let op = target.op_name();
            let detail = format!("injected fsync error on {op} (hit #{prior_hits})");
            self.injected.push(InjectedFaultRecord {
                kind: "fsync_error",
                op,
                byte_offset: None,
                detail: detail.clone(),
            });
            return Err(LedgerRefusal::StoreIo { op, detail });
        }
        Ok(())
    }
}

impl Store for FaultInjectingStore {
    fn put_cas_object(
        &mut self,
        world: WorldKind,
        digest: Digest32,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.check_enospc("put_cas_object", bytes.len())?;
        self.inner.put_cas_object(world, digest, bytes)?;
        self.bytes_written = self.bytes_written.saturating_add(bytes.len());
        Ok(())
    }

    fn fsync_cas(&mut self, world: WorldKind, digest: Digest32) -> Result<(), LedgerRefusal> {
        self.check_fsync_fault(FsyncTarget::Cas)?;
        self.inner.fsync_cas(world, digest)
    }

    fn read_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<Option<Vec<u8>>, LedgerRefusal> {
        self.inner.read_cas_object(world, digest)
    }

    fn has_durable_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<bool, LedgerRefusal> {
        self.inner.has_durable_cas_object(world, digest)
    }

    fn append_segment_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.check_enospc("append_segment_bytes", bytes.len())?;

        if let Some(pos) = self
            .rules
            .iter()
            .position(|r| matches!(r, SeededFaultRule::TornWrite { .. }))
        {
            let SeededFaultRule::TornWrite { byte_offset } = self.rules.remove(pos) else {
                unreachable!()
            };
            let written = byte_offset.min(bytes.len());
            if written > 0 {
                self.inner
                    .append_raw_tail(world, cell, epoch, &bytes[..written]);
                self.bytes_written = self.bytes_written.saturating_add(written);
            }
            let detail = format!(
                "injected torn write on append_segment_bytes: wrote {written}/{} bytes",
                bytes.len()
            );
            self.injected.push(InjectedFaultRecord {
                kind: "torn_write",
                op: "append_segment_bytes",
                byte_offset: Some(written),
                detail: detail.clone(),
            });
            return Err(LedgerRefusal::StoreIo {
                op: "append_segment_bytes",
                detail,
            });
        }

        self.inner.append_segment_bytes(world, cell, epoch, bytes)?;
        self.bytes_written = self.bytes_written.saturating_add(bytes.len());
        Ok(())
    }

    fn fsync_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<(), LedgerRefusal> {
        self.check_fsync_fault(FsyncTarget::Segment)?;
        self.inner.fsync_segment(world, cell, epoch)
    }

    fn read_segment_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        self.inner.read_segment_bytes(world, cell, epoch)
    }

    fn truncate_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        self.inner.truncate_segment(world, cell, epoch, new_len)
    }

    fn write_committed_head(
        &mut self,
        world: WorldKind,
        head: CommittedHead,
    ) -> Result<(), LedgerRefusal> {
        self.check_enospc("write_committed_head", 64)?;
        self.inner.write_committed_head(world, head)
    }

    fn fsync_head(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
        self.check_fsync_fault(FsyncTarget::Head)?;
        self.inner.fsync_head(world, cell)
    }

    fn read_committed_head(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Option<CommittedHead>, LedgerRefusal> {
        self.inner.read_committed_head(world, cell)
    }

    fn fsync_dir(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
        self.check_fsync_fault(FsyncTarget::Dir)?;
        self.inner.fsync_dir(world, cell)
    }

    fn acquire_writer_lease(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<WriterLease, LedgerRefusal> {
        self.inner.acquire_writer_lease(world, cell, epoch)
    }

    fn release_writer_lease(&mut self, lease: WriterLease) -> Result<(), LedgerRefusal> {
        self.inner.release_writer_lease(lease)
    }

    fn is_writer_lease_active(&self, lease: WriterLease) -> bool {
        self.inner.is_writer_lease_active(lease)
    }

    fn quarantine_cell(&mut self, info: QuarantineInfo) {
        self.inner.quarantine_cell(info);
    }

    fn quarantine_info(&self, world: WorldKind, cell: CellId) -> Option<QuarantineInfo> {
        self.inner.quarantine_info(world, cell)
    }

    fn cell_mac_key(&self, world: WorldKind, cell: CellId) -> Option<CellMacKey> {
        self.inner.cell_mac_key(world, cell)
    }
}

// ============================================================================
// Per-Seed Result Records & Batch Summary (JSONL / JSON, zero PII)
// ============================================================================

/// Outcome of one of the 12 fed oracles (`E110`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OracleVerdict {
    pub name: &'static str,
    pub ok: bool,
    pub violation: Option<String>,
}

/// Execution mode for the `sec` (`GATE-AS-SEC-01`) suite (`BD-013`).
///
/// Explicitly distinguishes a full run (including the `sec(e)` loopback `TcpListener` positive
/// control) from an offline network-denied sandbox run (`FDCARE_E2E_NET_DENIED=1`, e.g.
/// `unshare -r -n` or `sandbox-exec (deny network*)`), where the loopback positive control is
/// skipped and recorded in `SeedRunRecord::skipped`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SecVariant {
    Full,
    OfflineNetDenied,
}

impl SecVariant {
    /// Canonical lowercase JSON string representation (`"full"` | `"offline_net_denied"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::OfflineNetDenied => "offline_net_denied",
        }
    }
}

/// Skip label emitted whenever `sec` runs under `FDCARE_E2E_NET_DENIED=1` without binding a
/// loopback `TcpListener` for `sec(e)`'s positive control.
pub const SKIPPED_SEC_E_LOOPBACK_POSITIVE_CONTROL: &str = "sec_e_loopback_positive_control";

/// Deterministic per-seed result emitted by the lab harness (`BD-013`).
///
/// Shape matches the BD-013 contract:
/// `{suite, seed, trace_digest, oracles: [{name, ok}], quiescent, faults_injected, verdict, sec_variant, skipped, replay_cmd}`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SeedRunRecord {
    pub suite: LabSuite,
    pub seed: u64,
    pub trace_digest: Digest32,
    pub oracles: Vec<OracleVerdict>,
    pub quiescent: bool,
    pub faults_injected: usize,
    pub passed: bool,
    pub sec_variant: Option<SecVariant>,
    pub skipped: Vec<&'static str>,
    pub replay_cmd: String,
    pub failure_reason: Option<String>,
    pub detail: String,
}

impl SeedRunRecord {
    /// Names of any failed oracles in this seed run.
    #[must_use]
    pub fn failed_oracle_names(&self) -> Vec<&'static str> {
        self.oracles
            .iter()
            .filter(|o| !o.ok)
            .map(|o| o.name)
            .collect()
    }

    /// Render one single-line deterministic JSONL object (zero personal data).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(512);
        out.push_str("{\"event\":\"lab_seed_result\",\"suite\":\"");
        push_json_escaped(&mut out, self.suite.as_str());
        out.push_str("\",\"seed\":");
        out.push_str(&self.seed.to_string());
        out.push_str(",\"trace_digest\":\"");
        out.push_str(&self.trace_digest.to_hex());
        out.push_str("\",\"oracles\":[");
        for (i, o) in self.oracles.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"name\":\"");
            push_json_escaped(&mut out, o.name);
            out.push_str("\",\"ok\":");
            out.push_str(if o.ok { "true" } else { "false" });
            if let Some(ref v) = o.violation {
                out.push_str(",\"violation\":\"");
                push_json_escaped(&mut out, v);
                out.push('"');
            }
            out.push('}');
        }
        out.push_str("],\"oracle_count\":");
        out.push_str(&self.oracles.len().to_string());
        out.push_str(",\"quiescent\":");
        out.push_str(if self.quiescent { "true" } else { "false" });
        out.push_str(",\"faults_injected\":");
        out.push_str(&self.faults_injected.to_string());
        out.push_str(",\"verdict\":\"");
        out.push_str(if self.passed { "pass" } else { "fail" });
        out.push_str("\",\"sec_variant\":");
        match self.sec_variant {
            Some(variant) => {
                out.push('"');
                push_json_escaped(&mut out, variant.as_str());
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"skipped\":[");
        for (i, skip) in self.skipped.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push('"');
            push_json_escaped(&mut out, skip);
            out.push('"');
        }
        out.push_str("],\"replay_cmd\":\"");
        push_json_escaped(&mut out, &self.replay_cmd);
        out.push_str("\",\"failure_reason\":");
        match &self.failure_reason {
            Some(reason) => {
                out.push('"');
                push_json_escaped(&mut out, reason);
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

/// Complete batch run summary for `fdcare-lab` / `xtask lab-run`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LabBatchSummary {
    pub suite: LabSuite,
    pub seed_start: u64,
    pub seed_end_inclusive: u64,
    pub planted_leak: bool,
    pub asupersync_pin: &'static str,
    pub oracle_names: Vec<&'static str>,
    pub records: Vec<SeedRunRecord>,
    pub total_runs: usize,
    pub passed_runs: usize,
    pub failed_runs: usize,
    pub batch_digest: Digest32,
    pub log_path: Option<String>,
}

impl LabBatchSummary {
    #[must_use]
    pub const fn all_passed(&self) -> bool {
        self.failed_runs == 0 && self.total_runs > 0
    }

    /// `SecVariant` recorded across any `sec` runs in this batch (`None` if `sec` was not run).
    #[must_use]
    pub fn sec_variant(&self) -> Option<SecVariant> {
        self.records.iter().find_map(|r| r.sec_variant)
    }

    /// Deduplicated sorted list of skipped checks across all seed records in this batch.
    #[must_use]
    pub fn skipped_checks(&self) -> Vec<&'static str> {
        let mut set = BTreeSet::new();
        for rec in &self.records {
            for &item in &rec.skipped {
                set.insert(item);
            }
        }
        set.into_iter().collect()
    }

    /// Render a single machine-readable JSON object for stdout (`--json`).
    #[must_use]
    pub fn to_summary_json(&self) -> String {
        let first_fail = self.records.iter().find(|r| !r.passed);
        let sec_variant = self.sec_variant();
        let skipped = self.skipped_checks();
        let mut out = String::with_capacity(768);
        out.push_str("{\"ok\":");
        out.push_str(if self.all_passed() { "true" } else { "false" });
        out.push_str(",\"suite\":\"");
        push_json_escaped(&mut out, self.suite.as_str());
        out.push_str("\",\"seed_start\":");
        out.push_str(&self.seed_start.to_string());
        out.push_str(",\"seed_end\":");
        out.push_str(&self.seed_end_inclusive.to_string());
        out.push_str(",\"planted_leak\":");
        out.push_str(if self.planted_leak { "true" } else { "false" });
        out.push_str(",\"asupersync_pin\":\"");
        push_json_escaped(&mut out, self.asupersync_pin);
        out.push_str("\",\"fed_oracle_count\":");
        out.push_str(&self.oracle_names.len().to_string());
        out.push_str(",\"total_runs\":");
        out.push_str(&self.total_runs.to_string());
        out.push_str(",\"passed_runs\":");
        out.push_str(&self.passed_runs.to_string());
        out.push_str(",\"failed_runs\":");
        out.push_str(&self.failed_runs.to_string());
        out.push_str(",\"sec_variant\":");
        match sec_variant {
            Some(v) => {
                out.push('"');
                push_json_escaped(&mut out, v.as_str());
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"skipped\":[");
        for (i, s) in skipped.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push('"');
            push_json_escaped(&mut out, s);
            out.push('"');
        }
        out.push_str("],\"batch_digest\":\"");
        out.push_str(&self.batch_digest.to_hex());
        out.push_str("\",\"log_path\":");
        match &self.log_path {
            Some(p) => {
                out.push('"');
                push_json_escaped(&mut out, p);
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"first_failure\":");
        match first_fail {
            Some(r) => {
                out.push_str("{\"suite\":\"");
                push_json_escaped(&mut out, r.suite.as_str());
                out.push_str("\",\"seed\":");
                out.push_str(&r.seed.to_string());
                out.push_str(",\"failed_oracles\":[");
                for (idx, name) in r.failed_oracle_names().iter().enumerate() {
                    if idx > 0 {
                        out.push(',');
                    }
                    out.push('"');
                    push_json_escaped(&mut out, name);
                    out.push('"');
                }
                out.push_str("],\"replay_cmd\":\"");
                push_json_escaped(&mut out, &r.replay_cmd);
                out.push_str("\",\"trace_digest\":\"");
                out.push_str(&r.trace_digest.to_hex());
                out.push_str("\"}");
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"records\":[");
        for (i, rec) in self.records.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&rec.to_jsonl());
        }
        out.push_str("]}");
        out
    }

    /// Render newline-delimited per-seed JSONL records plus a closing summary line.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let sec_variant = self.sec_variant();
        let skipped = self.skipped_checks();
        let mut lines = Vec::with_capacity(self.records.len() + 1);
        for rec in &self.records {
            lines.push(rec.to_jsonl());
        }
        let mut summary = String::with_capacity(256);
        summary.push_str("{\"event\":\"lab_batch_summary\",\"suite\":\"");
        push_json_escaped(&mut summary, self.suite.as_str());
        summary.push_str("\",\"seed_start\":");
        summary.push_str(&self.seed_start.to_string());
        summary.push_str(",\"seed_end\":");
        summary.push_str(&self.seed_end_inclusive.to_string());
        summary.push_str(",\"total_runs\":");
        summary.push_str(&self.total_runs.to_string());
        summary.push_str(",\"passed_runs\":");
        summary.push_str(&self.passed_runs.to_string());
        summary.push_str(",\"failed_runs\":");
        summary.push_str(&self.failed_runs.to_string());
        summary.push_str(",\"fed_oracle_count\":");
        summary.push_str(&self.oracle_names.len().to_string());
        summary.push_str(",\"sec_variant\":");
        match sec_variant {
            Some(v) => {
                summary.push('"');
                push_json_escaped(&mut summary, v.as_str());
                summary.push('"');
            }
            None => summary.push_str("null"),
        }
        summary.push_str(",\"skipped\":[");
        for (i, s) in skipped.iter().enumerate() {
            if i > 0 {
                summary.push(',');
            }
            summary.push('"');
            push_json_escaped(&mut summary, s);
            summary.push('"');
        }
        summary.push_str("],\"batch_digest\":\"");
        summary.push_str(&self.batch_digest.to_hex());
        summary.push_str("\",\"verdict\":\"");
        summary.push_str(if self.all_passed() { "pass" } else { "fail" });
        summary.push_str("\"}");
        lines.push(summary);
        lines.join("\n")
    }
}

// ============================================================================
// Deterministic Yield Helper & Trace/Oracle Extraction
// ============================================================================

/// Minimal deterministic single-yield future (introduces an explicit await boundary
/// inside `LabRuntime` without touching ambient clocks or randomness).
struct YieldOnce {
    yielded: bool,
}

impl YieldOnce {
    const fn new() -> Self {
        Self { yielded: false }
    }
}

impl Future for YieldOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            Poll::Ready(())
        } else {
            self.yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

fn compute_fdc_trace_digest(
    suite: LabSuite,
    seed: u64,
    lab: &LabRuntime,
    extra_payload: &[u8],
) -> Digest32 {
    let events = lab.trace().snapshot();
    let mut preimage = Vec::with_capacity(128 + events.len() * 32 + extra_payload.len());
    preimage.extend_from_slice(b"FDCARE-LAB-TRACE-DIGEST-V1\0");
    preimage.extend_from_slice(PINNED_ASUPERSYNC_VERSION.as_bytes());
    preimage.push(0);
    preimage.extend_from_slice(suite.as_str().as_bytes());
    preimage.push(0);
    preimage.extend_from_slice(&seed.to_le_bytes());
    preimage.extend_from_slice(&(events.len() as u64).to_le_bytes());
    for ev in &events {
        preimage.extend_from_slice(&ev.seq.to_le_bytes());
        preimage.extend_from_slice(&ev.time.as_nanos().to_le_bytes());
        let kind_str = format!("{:?}", ev.kind);
        preimage.extend_from_slice(&(kind_str.len() as u32).to_le_bytes());
        preimage.extend_from_slice(kind_str.as_bytes());
    }
    preimage.push(0);
    preimage.extend_from_slice(extra_payload);
    Digest32::blake3(&preimage)
}

fn is_task_leak_violation(msg: &str) -> bool {
    let low = msg.to_ascii_lowercase();
    low.contains("tasks leaked") || low.contains("task leak") || low.contains("task_leak")
}

fn extract_12_fed_oracles(report: &LabRunReport) -> Result<Vec<OracleVerdict>, LabHarnessError> {
    verify_fed_oracle_roster()?;

    let has_runtime_task_leak = report
        .invariant_violations
        .iter()
        .any(|v| is_task_leak_violation(v));
    let has_runtime_obligation_leak = report
        .invariant_violations
        .iter()
        .any(|v| v.to_ascii_lowercase().contains("obligation"));
    let has_runtime_quiescence = report
        .invariant_violations
        .iter()
        .any(|v| v.to_ascii_lowercase().contains("quiescence"));
    let has_runtime_cancel_proto = report
        .invariant_violations
        .iter()
        .any(|v| v.to_ascii_lowercase().contains("cancellation"));

    let mut out = Vec::with_capacity(FED_ORACLE_NAMES.len());
    for &name in &FED_ORACLE_NAMES {
        let Some(entry) = report.oracle_report.entry(name) else {
            return Err(LabHarnessError::MissingOracleInReport { oracle: name });
        };

        let (ok, violation) = match name {
            "task_leak" => {
                if !entry.passed {
                    (false, entry.violation.clone())
                } else if has_runtime_task_leak {
                    let detail = report
                        .invariant_violations
                        .iter()
                        .find(|v| is_task_leak_violation(v))
                        .cloned()
                        .unwrap_or_else(|| "live task(s) remaining at quiescence check".to_owned());
                    (false, Some(detail))
                } else {
                    (true, None)
                }
            }
            "obligation_leak" => {
                if !entry.passed {
                    (false, entry.violation.clone())
                } else if has_runtime_obligation_leak {
                    let detail = report
                        .invariant_violations
                        .iter()
                        .find(|v| v.to_ascii_lowercase().contains("obligation"))
                        .cloned()
                        .unwrap_or_else(|| "obligation leak detected".to_owned());
                    (false, Some(detail))
                } else {
                    (true, None)
                }
            }
            "quiescence" => {
                if !entry.passed {
                    (false, entry.violation.clone())
                } else if !report.quiescent || has_runtime_quiescence {
                    (
                        false,
                        Some("runtime did not reach quiescence (live task/region remaining)".to_owned()),
                    )
                } else {
                    (true, None)
                }
            }
            "cancellation_protocol" => {
                if !entry.passed {
                    (false, entry.violation.clone())
                } else if has_runtime_cancel_proto {
                    let detail = report
                        .invariant_violations
                        .iter()
                        .find(|v| v.to_ascii_lowercase().contains("cancellation"))
                        .cloned()
                        .unwrap_or_else(|| "cancellation protocol violation".to_owned());
                    (false, Some(detail))
                } else {
                    (true, None)
                }
            }
            _ => (entry.passed, entry.violation.clone()),
        };

        out.push(OracleVerdict {
            name,
            ok,
            violation,
        });
    }

    Ok(out)
}

fn custody_append_request(seed: u64, seq: u64, phase: &str) -> Result<AppendRequest, LabHarnessError> {
    let body_bytes =
        format!("custody-lab-event:seed={seed}:seq={seq}:phase={phase}").into_bytes();
    let recorded = RecordTime::new(
        1_700_000_000_000_000_i64 + i64::try_from(seed * 1_000 + seq).unwrap_or(0),
        "lab-sim-clock",
        0,
    )
    .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;

    Ok(AppendRequest {
        world: WorldKind::Sim,
        kind: RecordKind::ClaimCommit,
        body_bytes,
        deps: if seq == 0 {
            Vec::new()
        } else {
            vec![(CellId::Custody, seq - 1)]
        },
        recorded,
        metadata: MetadataContract::non_personal(),
        expected_seq: Some(seq),
    })
}

// ============================================================================
// Executable Suites: a1, a2, b, sec + Planted-Leak Fixture
// ============================================================================

/// Run one concrete suite (`a1`, `a2`, `b`, or `sec`) for a single deterministic `seed`.
pub fn run_seed_suite(
    suite: LabSuite,
    seed: u64,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<SeedRunRecord, LabHarnessError> {
    verify_fed_oracle_roster()?;
    let rec = match suite {
        LabSuite::A1 => run_suite_a1_seed(seed)?,
        LabSuite::A2 => run_suite_a2_seed(seed)?,
        LabSuite::B => run_suite_b_seed(seed)?,
        LabSuite::Sec => run_suite_sec_seed(seed)?,
        LabSuite::All => {
            return Err(LabHarnessError::InvalidArgument(
                "run_seed_suite requires a single concrete suite (a1|a2|b|sec), not all".to_owned(),
            ));
        }
    };
    emit_seed_trace(sink, &rec);
    Ok(rec)
}

/// Run the planted-leak negative fixture for `(suite, seed)`: intentionally leaks a live task
/// inside a real `LabRuntime::new(LabConfig::new(seed))` so the `task_leak` and `quiescence`
/// oracles fail, reporting the failing oracle name, seed, trace digest, and replay command.
pub fn run_seed_planted_leak(
    suite: LabSuite,
    seed: u64,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<SeedRunRecord, LabHarnessError> {
    verify_fed_oracle_roster()?;
    let concrete = match suite {
        LabSuite::All => LabSuite::A1,
        other => other,
    };

    let mut lab = LabRuntime::new(LabConfig::new(seed));
    let root = lab.state.create_root_region(Budget::INFINITE);
    let leak_region = lab
        .state
        .create_child_region(root, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create planted-leak child region failed: {e:?}"),
            })
        })?;

    // Planted leak: spawn a task that yields once and then pends forever, so the runtime
    // cannot reach quiescence and `LabRuntime::check_invariants()` reports `TaskLeak { count: 1 }`.
    let (task_id, _handle) = lab
        .state
        .create_task(leak_region, Budget::INFINITE, async {
            YieldOnce::new().await;
            std::future::pending::<()>().await;
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create planted-leak task failed: {e:?}"),
            })
        })?;
    lab.scheduler.lock().schedule(task_id, 0);

    let report = lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;
    let trace_digest = compute_fdc_trace_digest(concrete, seed, &lab, b"planted-leak");

    let failed_names: Vec<&str> = oracles
        .iter()
        .filter(|o| !o.ok)
        .map(|o| o.name)
        .collect();
    let passed = report.quiescent && failed_names.is_empty();
    let replay_cmd = format!(
        "xtask lab-run --suite {} --seed {seed} --planted-leak",
        concrete.as_str()
    );
    let failure_reason = if passed {
        None
    } else {
        Some(format!(
            "planted task leak detected by oracles [{}] at seed {seed}; replay: {replay_cmd}",
            failed_names.join(", ")
        ))
    };

    let rec = SeedRunRecord {
        suite: concrete,
        seed,
        trace_digest,
        oracles,
        quiescent: report.quiescent,
        faults_injected: 1,
        passed,
        sec_variant: None,
        skipped: Vec::new(),
        replay_cmd,
        failure_reason,
        detail: format!(
            "planted_leak=true steps={} violations={}",
            report.steps_total,
            report.invariant_violations.len()
        ),
    };
    emit_seed_trace(sink, &rec);
    Ok(rec)
}

fn run_suite_a1_seed(seed: u64) -> Result<SeedRunRecord, LabHarnessError> {
    let mut lab = LabRuntime::new(LabConfig::new(seed));
    let root = lab.state.create_root_region(Budget::INFINITE);
    let authority = lab
        .state
        .create_child_region(root, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a1 create AuthorityRegion failed: {e:?}"),
            })
        })?;
    let custody_region = lab
        .state
        .create_child_region(authority, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a1 create LedgerWriter{{custody}} region failed: {e:?}"),
            })
        })?;

    let store = Arc::new(Mutex::new(FaultInjectingStore::new(seed)));
    let err_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    let store_w = Arc::clone(&store);
    let err_w = Arc::clone(&err_slot);
    let (writer_task, _wh) = lab
        .state
        .create_task(custody_region, Budget::INFINITE, async move {
            let mut ledger_sink = NoopTraceSink;
            // Yield before opening and between appends so LabRuntime exercises await-point
            // scheduling deterministically across seeds.
            YieldOnce::new().await;
            let open_res = {
                let mut guard = store_w
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                LedgerWriter::open(&mut *guard, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink)
            };
            let mut writer = match open_res {
                Ok(w) => w,
                Err(e) => {
                    *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(format!("a1 writer open failed: {e}"));
                    return;
                }
            };

            for seq in 0..3_u64 {
                YieldOnce::new().await;
                let req = match custody_append_request(seed, seq, "a1-commit") {
                    Ok(r) => r,
                    Err(e) => {
                        *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                            Some(e.to_string());
                        let mut guard = store_w
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let _ = writer.close(&mut *guard);
                        return;
                    }
                };
                let append_res = {
                    let mut guard = store_w
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    writer.append(&mut *guard, req, &mut ledger_sink)
                };
                if let Err(e) = append_res {
                    *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(format!("a1 append seq {seq} failed: {e}"));
                    let mut guard = store_w
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let _ = writer.close(&mut *guard);
                    return;
                }
            }

            YieldOnce::new().await;
            let mut guard = store_w
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Err(e) = writer.close(&mut *guard) {
                *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some(format!("a1 writer close failed: {e}"));
            }
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a1 create writer task failed: {e:?}"),
            })
        })?;
    lab.scheduler.lock().schedule(writer_task, 0);

    // Sibling task exercising a deterministic multi-await lifecycle under the same LabRuntime seed.
    let (probe_task, _ph) = lab
        .state
        .create_task(authority, Budget::INFINITE, async move {
            YieldOnce::new().await;
            YieldOnce::new().await;
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a1 create probe task failed: {e:?}"),
            })
        })?;
    lab.scheduler.lock().schedule(probe_task, 0);

    let report = lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;

    if let Some(msg) = err_slot
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
    {
        return Err(LabHarnessError::Ledger(msg));
    }

    // Verify recovered custody cell has exact prefix-closed 3-record hash chain.
    let mut ledger_sink = NoopTraceSink;
    let mut store_guard = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let recovery = recover_cell(&mut *store_guard, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink)
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    let records = LedgerReader::new(WorldKind::Sim)
        .read_committed_records(&mut *store_guard, CellId::Custody, &mut ledger_sink)
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;

    let chain_ok = recovery.record_count == 3
        && records.len() == 3
        && records.iter().enumerate().all(|(i, r)| r.seq == i as u64);
    let head_bytes = recovery
        .recovered_head
        .map_or([0u8; 32], |h| *h.digest.as_bytes());
    let trace_digest = compute_fdc_trace_digest(LabSuite::A1, seed, &lab, &head_bytes);

    let all_oracles_ok = oracles.iter().all(|o| o.ok);
    let passed = report.quiescent && all_oracles_ok && chain_ok;
    let replay_cmd = format!("xtask lab-run --suite a1 --seed {seed}");
    let failure_reason = if passed {
        None
    } else {
        Some(format!(
            "a1 failed at seed {seed}: quiescent={} chain_ok={chain_ok}; replay: {replay_cmd}",
            report.quiescent
        ))
    };

    Ok(SeedRunRecord {
        suite: LabSuite::A1,
        seed,
        trace_digest,
        oracles,
        quiescent: report.quiescent,
        faults_injected: store_guard.injected_faults().len(),
        passed,
        sec_variant: None,
        skipped: Vec::new(),
        replay_cmd,
        failure_reason,
        detail: format!(
            "custody_records={} steps={} head_seq={}",
            records.len(),
            report.steps_total,
            recovery.recovered_head.map_or(0, |h| h.seq)
        ),
    })
}

fn run_suite_a2_seed(seed: u64) -> Result<SeedRunRecord, LabHarnessError> {
    let mut lab = LabRuntime::new(LabConfig::new(seed));
    let root = lab.state.create_root_region(Budget::INFINITE);
    let custody_region = lab
        .state
        .create_child_region(root, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a2 create custody region failed: {e:?}"),
            })
        })?;

    let store = Arc::new(Mutex::new(FaultInjectingStore::new(seed)));
    let err_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let fault_mode_label = match seed % 3 {
        0 => "torn_write",
        1 => "fsync_error",
        _ => "enospc",
    };

    let store_w = Arc::clone(&store);
    let err_w = Arc::clone(&err_slot);
    let (task_id, _th) = lab
        .state
        .create_task(custody_region, Budget::INFINITE, async move {
            let mut ledger_sink = NoopTraceSink;
            YieldOnce::new().await;

            // Phase 1: commit custody event seq=0 cleanly.
            let open1 = {
                let mut guard = store_w
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                LedgerWriter::open(&mut *guard, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink)
            };
            let mut writer = match open1 {
                Ok(w) => w,
                Err(e) => {
                    *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(format!("a2 phase1 open failed: {e}"));
                    return;
                }
            };
            let req0 = match custody_append_request(seed, 0, "a2-pre-fault") {
                Ok(r) => r,
                Err(e) => {
                    *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(e.to_string());
                    return;
                }
            };
            let bytes_after_first = {
                let mut guard = store_w
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Err(e) = writer.append(&mut *guard, req0, &mut ledger_sink) {
                    *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(format!("a2 seq0 append failed: {e}"));
                    return;
                }
                guard.bytes_written()
            };

            // Phase 2: arm deterministic crash/storage fault derived from `seed`, attempt seq=1,
            // and verify the fault fires as `LedgerRefusal::StoreIo`.
            YieldOnce::new().await;
            let rule = match seed % 3 {
                0 => SeededFaultRule::TornWrite {
                    byte_offset: 1 + (usize::try_from(seed % 47).unwrap_or(1)),
                },
                1 => SeededFaultRule::FsyncError {
                    target: FsyncTarget::Segment,
                    after_hits: 1,
                },
                _ => SeededFaultRule::Enospc {
                    after_bytes: bytes_after_first.saturating_add(16),
                },
            };
            let req1_fail = match custody_append_request(seed, 1, "a2-during-fault") {
                Ok(r) => r,
                Err(e) => {
                    *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(e.to_string());
                    return;
                }
            };
            let fault_fired = {
                let mut guard = store_w
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.arm_fault(rule);
                matches!(
                    writer.append(&mut *guard, req1_fail, &mut ledger_sink),
                    Err(LedgerRefusal::StoreIo { .. })
                )
            };
            if !fault_fired {
                *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some(format!("a2 expected StoreIo fault ({fault_mode_label}) did not fire"));
                return;
            }

            // Phase 3: simulate process kill & restart; reopen LedgerWriter (runs recover_cell),
            // verify seq=0 is intact, then commit seq=1 cleanly after recovery.
            YieldOnce::new().await;
            let _ = writer;
            let req1_retry = match custody_append_request(seed, 1, "a2-post-restart") {
                Ok(r) => r,
                Err(e) => {
                    *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(e.to_string());
                    return;
                }
            };
            let mut guard = store_w
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.simulate_crash_restart();
            let mut recovered_writer = match LedgerWriter::open(
                &mut *guard,
                WorldKind::Sim,
                CellId::Custody,
                0,
                &mut ledger_sink,
            ) {
                Ok(w) => w,
                Err(e) => {
                    *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(format!("a2 post-restart open failed: {e}"));
                    return;
                }
            };
            if recovered_writer.next_seq() != 1 {
                *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(format!(
                    "a2 post-restart next_seq expected 1, got {}",
                    recovered_writer.next_seq()
                ));
                return;
            }
            if let Err(e) = recovered_writer.append(&mut *guard, req1_retry, &mut ledger_sink) {
                *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some(format!("a2 post-restart seq1 append failed: {e}"));
                return;
            }
            if let Err(e) = recovered_writer.close(&mut *guard) {
                *err_w.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some(format!("a2 post-restart close failed: {e}"));
            }
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a2 create task failed: {e:?}"),
            })
        })?;
    lab.scheduler.lock().schedule(task_id, 0);

    let report = lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;

    if let Some(msg) = err_slot
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
    {
        return Err(LabHarnessError::Ledger(msg));
    }

    let mut ledger_sink = NoopTraceSink;
    let mut store_guard = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let recovery = recover_cell(&mut *store_guard, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink)
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    let records = LedgerReader::new(WorldKind::Sim)
        .read_committed_records(&mut *store_guard, CellId::Custody, &mut ledger_sink)
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;

    let faults_injected = store_guard.injected_faults().len();
    let chain_ok = recovery.record_count == 2
        && recovery.abandoned_tail_bytes == 0
        && records.len() == 2
        && records[0].seq == 0
        && records[1].seq == 1
        && faults_injected == 1;

    let head_bytes = recovery
        .recovered_head
        .map_or([0u8; 32], |h| *h.digest.as_bytes());
    let trace_digest = compute_fdc_trace_digest(LabSuite::A2, seed, &lab, &head_bytes);

    let all_oracles_ok = oracles.iter().all(|o| o.ok);
    let passed = report.quiescent && all_oracles_ok && chain_ok;
    let replay_cmd = format!("xtask lab-run --suite a2 --seed {seed}");
    let failure_reason = if passed {
        None
    } else {
        Some(format!(
            "a2 failed at seed {seed}: fault={fault_mode_label} injected={faults_injected} chain_ok={chain_ok}; replay: {replay_cmd}"
        ))
    };

    Ok(SeedRunRecord {
        suite: LabSuite::A2,
        seed,
        trace_digest,
        oracles,
        quiescent: report.quiescent,
        faults_injected,
        passed,
        sec_variant: None,
        skipped: Vec::new(),
        replay_cmd,
        failure_reason,
        detail: format!(
            "fault_mode={fault_mode_label} recovered_records={} steps={}",
            records.len(),
            report.steps_total
        ),
    })
}

fn run_suite_b_seed(seed: u64) -> Result<SeedRunRecord, LabHarnessError> {
    let mut tree = LabRegionTree::build(seed)?;
    let mut seed_bytes = [0u8; 32];
    seed_bytes[..8].copy_from_slice(&seed.to_le_bytes());
    seed_bytes[8..16].copy_from_slice(b"FDC-EP-B");
    let ep_id = EpisodeId::derive(
        "sim-lab-001",
        &format!("ep-{seed:06}"),
        &PhiloxKey::from_sealer_bytes(seed_bytes),
    );
    let ep_region = tree.open_episode_region(ep_id, 1_000 + (seed % 500))?;

    // One task per EpisodeRegion (INV-CX-3).
    let (task_id, _handle) = tree
        .lab
        .state
        .create_task(ep_region, Budget::INFINITE, async move {
            YieldOnce::new().await;
            YieldOnce::new().await;
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("b create EpisodeRegion task failed: {e:?}"),
            })
        })?;
    tree.lab.scheduler.lock().schedule(task_id, 0);

    let report = tree.lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;

    let mut close_sink = VecRuntimeTraceSink::new();
    let close_receipt = tree.close_episode_checked(ep_id, true, &mut close_sink)?;
    let trace_digest = compute_fdc_trace_digest(
        LabSuite::B,
        seed,
        &tree.lab,
        close_receipt.receipt_digest.as_bytes(),
    );

    let all_oracles_ok = oracles.iter().all(|o| o.ok);
    let passed = report.quiescent && close_receipt.quiescent_verified && all_oracles_ok;
    let replay_cmd = format!("xtask lab-run --suite b --seed {seed}");
    let failure_reason = if passed {
        None
    } else {
        Some(format!(
            "b EpisodeRegion failed at seed {seed}: quiescent={}; replay: {replay_cmd}",
            report.quiescent
        ))
    };

    Ok(SeedRunRecord {
        suite: LabSuite::B,
        seed,
        trace_digest,
        oracles,
        quiescent: report.quiescent,
        faults_injected: 0,
        passed,
        sec_variant: None,
        skipped: Vec::new(),
        replay_cmd,
        failure_reason,
        detail: format!(
            "episode_id={} close_digest={} steps={}",
            ep_id.as_digest().to_hex(),
            close_receipt.receipt_digest.to_hex(),
            report.steps_total
        ),
    })
}

fn run_sec_e_offline_io_gate() -> Result<bool, LabHarnessError> {
    let probe_path = if Path::new("Cargo.toml").is_file() {
        PathBuf::from("Cargo.toml")
    } else {
        PathBuf::from("/dev/null")
    };
    let loopback_probe = SocketAddr::from((Ipv4Addr::LOCALHOST, 9));

    let runtime = build_in_process_runtime()?;
    let ok = runtime.block_on(async {
        let root_cx = Cx::current().expect("runtime root Cx installed");
        let proc_cx: Cx<ProcessCaps> = root_cx.restrict::<ProcessCaps>();

        let compute_region = proc_cx
            .open_child_region(ChildRegionSpec::inherit())
            .await
            .expect("ComputeRegion child open must succeed");
        let scoring_region = proc_cx
            .open_child_region(ChildRegionSpec::inherit())
            .await
            .expect("ScoringRegion child open must succeed");
        let ops_region = proc_cx
            .open_child_region(ChildRegionSpec::inherit())
            .await
            .expect("OperationsRegion child open must succeed");

        let compute_cx: Cx<ComputeCaps> = compute_region.cx().restrict::<ComputeCaps>();
        let compute_file_denied = compute_cx
            .with_ambient(File::open(probe_path.clone()))
            .await
            .err()
            .as_ref()
            .and_then(extract_io_capability_denied)
            .is_some();
        let compute_tcp_denied = compute_cx
            .with_ambient(TcpStream::connect(loopback_probe))
            .await
            .err()
            .as_ref()
            .and_then(extract_io_capability_denied)
            .is_some();

        let scoring_cx: Cx<ScoringCaps> = scoring_region.cx().restrict::<ScoringCaps>();
        let scoring_file_denied = scoring_cx
            .with_ambient(File::open(probe_path.clone()))
            .await
            .err()
            .as_ref()
            .and_then(extract_io_capability_denied)
            .is_some();
        let scoring_tcp_denied = scoring_cx
            .with_ambient(TcpStream::connect(loopback_probe))
            .await
            .err()
            .as_ref()
            .and_then(extract_io_capability_denied)
            .is_some();

        let ops_cx: Cx<OperationsCaps> = ops_region.cx().restrict::<OperationsCaps>();
        let ops_file_ok = ops_cx
            .with_ambient(File::open(probe_path))
            .await
            .is_ok();

        compute_region
            .close()
            .await
            .expect("ComputeRegion close to quiescence");
        scoring_region
            .close()
            .await
            .expect("ScoringRegion close to quiescence");
        ops_region
            .close()
            .await
            .expect("OperationsRegion close to quiescence");

        compute_file_denied
            && compute_tcp_denied
            && scoring_file_denied
            && scoring_tcp_denied
            && ops_file_ok
    });
    Ok(ok)
}

fn run_suite_sec_seed(seed: u64) -> Result<SeedRunRecord, LabHarnessError> {
    let net_denied = std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1");
    run_suite_sec_seed_with_mode(seed, net_denied)
}

/// Run the `sec` (`GATE-AS-SEC-01`) suite for `seed` under an explicit network-denial posture.
///
/// When `net_denied` is `false`, runs the full `GATE-AS-SEC-01` suite (`sec_variant: "full"`,
/// `skipped: []`), including the `sec(e)` loopback `TcpListener` positive control.
/// When `net_denied` is `true` (e.g. inside `xtask e2e`'s `unshare -r -n` / `sandbox-exec`
/// network-denied sandbox), runs all six assertions verbatim without binding a loopback listener
/// and explicitly marks `sec_variant: "offline_net_denied"` and
/// `skipped: ["sec_e_loopback_positive_control"]`.
pub fn run_suite_sec_seed_with_mode(
    seed: u64,
    net_denied: bool,
) -> Result<SeedRunRecord, LabHarnessError> {
    verify_fed_oracle_roster()?;
    let mut sec_sink = VecRuntimeTraceSink::new();
    let (sec_variant, skipped, sec_outcome, sec_ok, sec_receipt_digest) = if net_denied {
        let va = assert_sec_a(&mut sec_sink)?;
        let vb = assert_sec_b(&mut sec_sink);
        let vc = assert_sec_c(&mut sec_sink);
        let vd = assert_sec_d(&mut sec_sink)?;
        let ve_ok = run_sec_e_offline_io_gate()?;
        let vf = assert_sec_f(&mut sec_sink)?;
        let all_ok = va.passed && vb.passed && vc.passed && vd.passed && ve_ok && vf.passed;
        let mut preimage = Vec::with_capacity(128);
        preimage.extend_from_slice(b"FDCARE-LAB-SEC-OFFLINE-V1\0");
        for v in [&va, &vb, &vc, &vd, &vf] {
            preimage.extend_from_slice(v.assertion.as_str().as_bytes());
            preimage.push(u8::from(v.passed));
        }
        preimage.push(b'e');
        preimage.push(u8::from(ve_ok));
        let digest = Digest32::blake3(&preimage);
        let outcome = if all_ok { "Passed" } else { "Failed" };
        (
            SecVariant::OfflineNetDenied,
            vec![SKIPPED_SEC_E_LOOPBACK_POSITIVE_CONTROL],
            outcome,
            all_ok,
            digest,
        )
    } else {
        let sec_receipt = run_gate_as_sec_01_suite(None, &mut sec_sink)?;
        let ok = sec_receipt.outcome == "Passed"
            && sec_receipt.verdicts.iter().all(|v| v.passed);
        (
            SecVariant::Full,
            Vec::new(),
            if ok { "Passed" } else { "Failed" },
            ok,
            sec_receipt.receipt_digest,
        )
    };

    // 2. Also execute a deterministic LabRuntime::new(LabConfig::new(seed)) run and verify all
    //    12 fed oracles so every `sec` seed produces full 12-oracle verdicts + FDC trace digest.
    let mut lab = LabRuntime::new(LabConfig::new(seed));
    let root = lab.state.create_root_region(Budget::INFINITE);
    let sec_region = lab
        .state
        .create_child_region(root, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("sec create child region failed: {e:?}"),
            })
        })?;
    let sec_digest_copy = sec_receipt_digest;
    let (task_id, _handle) = lab
        .state
        .create_task(sec_region, Budget::INFINITE, async move {
            YieldOnce::new().await;
            let _ = sec_digest_copy;
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("sec create lab task failed: {e:?}"),
            })
        })?;
    lab.scheduler.lock().schedule(task_id, 0);

    let report = lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;
    let trace_digest = compute_fdc_trace_digest(
        LabSuite::Sec,
        seed,
        &lab,
        sec_receipt_digest.as_bytes(),
    );

    let all_oracles_ok = oracles.iter().all(|o| o.ok);
    let passed = sec_ok && report.quiescent && all_oracles_ok;
    let replay_cmd = format!("xtask lab-run --suite sec --seed {seed}");
    let failure_reason = if passed {
        None
    } else {
        Some(format!(
            "sec failed at seed {seed}: gate_outcome={sec_outcome} sec_variant={} quiescent={}; replay: {replay_cmd}",
            sec_variant.as_str(),
            report.quiescent
        ))
    };

    Ok(SeedRunRecord {
        suite: LabSuite::Sec,
        seed,
        trace_digest,
        oracles,
        quiescent: report.quiescent,
        faults_injected: 0,
        passed,
        sec_variant: Some(sec_variant),
        skipped,
        replay_cmd,
        failure_reason,
        detail: format!(
            "gate_as_sec_01={sec_outcome} sec_variant={} sec_digest={} steps={}",
            sec_variant.as_str(),
            sec_receipt_digest.to_hex(),
            report.steps_total
        ),
    })
}

fn emit_seed_trace(sink: &mut dyn RuntimeTraceSink, rec: &SeedRunRecord) {
    sink.emit(RuntimeTraceEvent {
        event: if rec.passed {
            "lab_seed_passed"
        } else {
            "lab_seed_failed"
        },
        component: "fdcare-runtime::lab",
        id: format!("{}:seed={}", rec.suite.as_str(), rec.seed),
        digest: Some(rec.trace_digest),
        refusal_code: None,
        exit_code: if rec.passed { None } else { Some(8) },
        detail: rec.detail.clone(),
    });
}

// ============================================================================
// Batch Runner & CLI Parser (`fdcare-lab` binary + `xtask lab-run`)
// ============================================================================

/// Parsed CLI configuration for `fdcare-lab` / `xtask lab-run`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LabRunConfig {
    pub suite: LabSuite,
    pub seed_start: u64,
    pub seed_end_inclusive: u64,
    pub planted_leak: bool,
    pub log_file: Option<PathBuf>,
    pub json_output: bool,
}

impl Default for LabRunConfig {
    fn default() -> Self {
        Self {
            suite: LabSuite::All,
            seed_start: 0,
            seed_end_inclusive: 9,
            planted_leak: false,
            log_file: None,
            json_output: false,
        }
    }
}

/// Parse a seed range token (`"0..9"`, `"0..=9"`, `"0..999"`, or single integer `"42"`).
///
/// Matches the plan's closed-interval notation (`0..999` = 1,000 seeds `0..=999`,
/// `0..9` = 10 smoke seeds `0..=9`).
pub fn parse_seed_range(raw: &str) -> Result<(u64, u64), LabHarnessError> {
    let trimmed = raw.trim();
    if let Some((a, b)) = trimmed.split_once("..=") {
        let start = a.parse::<u64>().map_err(|_| {
            LabHarnessError::InvalidArgument(format!("invalid seed range start '{a}'"))
        })?;
        let end = b.parse::<u64>().map_err(|_| {
            LabHarnessError::InvalidArgument(format!("invalid seed range end '{b}'"))
        })?;
        if start > end {
            return Err(LabHarnessError::InvalidArgument(format!(
                "seed range start {start} > end {end}"
            )));
        }
        return Ok((start, end));
    }
    if let Some((a, b)) = trimmed.split_once("..") {
        let start = a.parse::<u64>().map_err(|_| {
            LabHarnessError::InvalidArgument(format!("invalid seed range start '{a}'"))
        })?;
        let end = b.parse::<u64>().map_err(|_| {
            LabHarnessError::InvalidArgument(format!("invalid seed range end '{b}'"))
        })?;
        if start > end {
            return Err(LabHarnessError::InvalidArgument(format!(
                "seed range start {start} > end {end}"
            )));
        }
        return Ok((start, end));
    }
    let single = trimmed.parse::<u64>().map_err(|_| {
        LabHarnessError::InvalidArgument(format!("invalid seed value '{trimmed}'"))
    })?;
    Ok((single, single))
}

/// Parse CLI arguments for `fdcare-lab` / `xtask lab-run`.
pub fn parse_lab_cli_args(args: &[String]) -> Result<LabRunConfig, LabHarnessError> {
    let mut cfg = LabRunConfig::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--suite" => {
                let Some(val) = args.get(i + 1) else {
                    return Err(LabHarnessError::InvalidArgument(
                        "--suite requires one of: a1, a2, b, sec, all".to_owned(),
                    ));
                };
                cfg.suite = LabSuite::parse(val)?;
                i += 2;
            }
            "--seeds" => {
                let Some(val) = args.get(i + 1) else {
                    return Err(LabHarnessError::InvalidArgument(
                        "--seeds requires a range such as 0..9 or 0..999".to_owned(),
                    ));
                };
                let (s, e) = parse_seed_range(val)?;
                cfg.seed_start = s;
                cfg.seed_end_inclusive = e;
                i += 2;
            }
            "--seed" => {
                let Some(val) = args.get(i + 1) else {
                    return Err(LabHarnessError::InvalidArgument(
                        "--seed requires an unsigned 64-bit integer".to_owned(),
                    ));
                };
                let single = val.parse::<u64>().map_err(|_| {
                    LabHarnessError::InvalidArgument(format!("invalid --seed '{val}'"))
                })?;
                cfg.seed_start = single;
                cfg.seed_end_inclusive = single;
                i += 2;
            }
            "--nightly" => {
                cfg.seed_start = 0;
                cfg.seed_end_inclusive = 9_999;
                i += 1;
            }
            "--planted-leak" => {
                cfg.planted_leak = true;
                i += 1;
            }
            "--log-file" => {
                let Some(val) = args.get(i + 1) else {
                    return Err(LabHarnessError::InvalidArgument(
                        "--log-file requires a filesystem path".to_owned(),
                    ));
                };
                cfg.log_file = Some(PathBuf::from(val));
                i += 2;
            }
            "--json" => {
                cfg.json_output = true;
                i += 1;
            }
            other => {
                return Err(LabHarnessError::InvalidArgument(format!(
                    "unknown flag or argument '{other}'"
                )));
            }
        }
    }
    Ok(cfg)
}

/// Execute a batch of lab seeds according to `cfg` (constructing one fresh `LabRuntime`
/// per seed) and optionally write per-seed JSONL records to `cfg.log_file`.
pub fn run_lab_batch(
    cfg: &LabRunConfig,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<LabBatchSummary, LabHarnessError> {
    verify_fed_oracle_roster()?;
    let concrete_suites = cfg.suite.expand();
    let mut records = Vec::new();

    for seed in cfg.seed_start..=cfg.seed_end_inclusive {
        if cfg.planted_leak {
            let target_suite = concrete_suites[0];
            records.push(run_seed_planted_leak(target_suite, seed, sink)?);
        } else {
            for &suite in concrete_suites {
                records.push(run_seed_suite(suite, seed, sink)?);
            }
        }
    }

    let total_runs = records.len();
    let passed_runs = records.iter().filter(|r| r.passed).count();
    let failed_runs = total_runs.saturating_sub(passed_runs);

    let mut digest_preimage = Vec::with_capacity(64 + total_runs * 40);
    digest_preimage.extend_from_slice(b"FDCARE-LAB-BATCH-V1\0");
    digest_preimage.extend_from_slice(cfg.suite.as_str().as_bytes());
    digest_preimage.push(0);
    digest_preimage.extend_from_slice(&cfg.seed_start.to_le_bytes());
    digest_preimage.extend_from_slice(&cfg.seed_end_inclusive.to_le_bytes());
    for rec in &records {
        digest_preimage.extend_from_slice(rec.trace_digest.as_bytes());
        digest_preimage.push(u8::from(rec.passed));
    }
    let batch_digest = Digest32::blake3(&digest_preimage);

    let log_path = cfg.log_file.as_ref().map(|p| p.display().to_string());
    let summary = LabBatchSummary {
        suite: cfg.suite,
        seed_start: cfg.seed_start,
        seed_end_inclusive: cfg.seed_end_inclusive,
        planted_leak: cfg.planted_leak,
        asupersync_pin: PINNED_ASUPERSYNC_VERSION,
        oracle_names: FED_ORACLE_NAMES.to_vec(),
        records,
        total_runs,
        passed_runs,
        failed_runs,
        batch_digest,
        log_path,
    };

    if let Some(ref path) = cfg.log_file {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| LabHarnessError::Io {
                path: parent.display().to_string(),
                message: e.to_string(),
            })?;
        }
        fs::write(path, summary.to_jsonl()).map_err(|e| LabHarnessError::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
    }

    Ok(summary)
}

/// CLI entrypoint for the never-shipped `fdcare-lab` binary (`crates/fdcare-runtime/lab/main.rs`).
pub fn run_lab_cli(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "Usage: fdcare-lab [--suite a1|a2|b|sec|all] [--seeds 0..9 | --seed N | --nightly] [--planted-leak] [--log-file <path>] [--json]"
        );
        return 0;
    }

    let cfg = match parse_lab_cli_args(args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return i32::from(e.exit_code());
        }
    };

    let mut sink = VecRuntimeTraceSink::new();
    let summary = match run_lab_batch(&cfg, &mut sink) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return i32::from(e.exit_code());
        }
    };

    if cfg.json_output {
        println!("{}", summary.to_summary_json());
    } else if summary.all_passed() {
        println!(
            "ok: fdcare-lab suite={} seeds={}..={} runs={}/{} oracles={} digest={}",
            summary.suite.as_str(),
            summary.seed_start,
            summary.seed_end_inclusive,
            summary.passed_runs,
            summary.total_runs,
            summary.oracle_names.len(),
            summary.batch_digest.to_hex()
        );
    } else {
        for rec in summary.records.iter().filter(|r| !r.passed) {
            eprintln!(
                "FAIL: suite={} seed={} failed_oracles={:?} trace_digest={} replay=\"{}\" log={}",
                rec.suite.as_str(),
                rec.seed,
                rec.failed_oracle_names(),
                rec.trace_digest.to_hex(),
                rec.replay_cmd,
                summary.log_path.as_deref().unwrap_or("<stdout>")
            );
        }
    }

    if summary.all_passed() { 0 } else { 8 }
}

// ============================================================================
// Allowlist, Release-Exclusion, and ADR-SUB-02 Feature Checks
// ============================================================================

/// Verify that `fdcare-lab` is built with ONLY ADR-SUB-02 `asupersync` features
/// (`default-features = false`, `["slim-runtime-profile", "process"]`) and never uses
/// `#[lab_test]` or `test-internals` / `proc-macros`.
pub fn verify_harness_adr_sub_02_features(repo_root: &Path) -> Result<(), LabHarnessError> {
    let manifest_path = repo_root
        .join("crates")
        .join("fdcare-runtime")
        .join("Cargo.toml");
    let raw_manifest = fs::read_to_string(&manifest_path).map_err(|e| LabHarnessError::Io {
        path: manifest_path.display().to_string(),
        message: e.to_string(),
    })?;
    let doc = parse_toml(&raw_manifest)
        .map_err(|e| LabHarnessError::Allowlist(format!("parse fdcare-runtime/Cargo.toml: {e}")))?;

    let dep = doc
        .get("dependencies")
        .and_then(TomlValue::as_table)
        .and_then(|t| t.get("asupersync"))
        .and_then(TomlValue::as_table)
        .ok_or_else(|| {
            LabHarnessError::Allowlist("fdcare-runtime missing asupersync inline table".to_owned())
        })?;
    if dep.get("default-features").and_then(TomlValue::as_bool) != Some(false) {
        return Err(LabHarnessError::Allowlist(
            "fdcare-runtime asupersync must set default-features = false".to_owned(),
        ));
    }
    let mut feats: Vec<String> = dep
        .get("features")
        .and_then(TomlValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(TomlValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    for f in &feats {
        if FORBIDDEN_ASUPERSYNC_FEATURES.contains(&f.as_str()) {
            return Err(LabHarnessError::Allowlist(format!(
                "fdcare-runtime enables forbidden asupersync feature '{f}'"
            )));
        }
    }
    feats.sort();
    let expected: Vec<String> = REQUIRED_ASUPERSYNC_FEATURES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    if feats != expected {
        return Err(LabHarnessError::Allowlist(format!(
            "fdcare-runtime asupersync features {feats:?} != ADR-SUB-02 {expected:?}"
        )));
    }

    // Verify `#[lab_test]` attribute / `asupersync::lab_test` is never used in executable code
    // of the lab harness sources (comments and string literals excluded).
    for rel_src in [LAB_HARNESS_BIN_PATH, "src/lab.rs"] {
        let src_path = repo_root
            .join("crates")
            .join("fdcare-runtime")
            .join(rel_src);
        let raw_src = fs::read_to_string(&src_path).map_err(|e| LabHarnessError::Io {
            path: src_path.display().to_string(),
            message: e.to_string(),
        })?;
        let code_only = strip_comments_and_strings(&raw_src);
        if code_only.contains("#[lab_test]") || code_only.contains("asupersync::lab_test") {
            return Err(LabHarnessError::Allowlist(format!(
                "lab harness source '{rel_src}' must construct LabRuntime directly and never use #[lab_test]"
            )));
        }
    }
    Ok(())
}

fn strip_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < bytes.len() {
        // Line comment `// ... \n`
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment `/* ... */` (supports nesting)
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        // Raw string literal `r"..."` or `r#"..."#`
        if bytes[i] == b'r' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] == b'#' {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                let hashes = j - (i + 1);
                j += 1;
                while j < bytes.len() {
                    if bytes[j] == b'"' {
                        let mut k = j + 1;
                        let mut matched = 0;
                        while matched < hashes && k < bytes.len() && bytes[k] == b'#' {
                            matched += 1;
                            k += 1;
                        }
                        if matched == hashes {
                            j = k;
                            break;
                        }
                    }
                    j += 1;
                }
                i = j;
                out.push(' ');
                continue;
            }
        }
        // Normal double-quoted string literal `"..."`
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = i.saturating_add(2);
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Summary proving `fdcare-lab` is allowlisted at M0 AND excluded from shipped release artifacts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LabReleaseExclusionReport {
    pub bin_name: String,
    pub bin_path: String,
    pub allowlisted_bins: Vec<(String, String)>,
    pub never_shipped_bins: Vec<(String, String)>,
    pub shipped_release_bins: Vec<(String, String)>,
}

/// Verify that `fdcare-lab` is declared at `crates/fdcare-runtime/lab/main.rs`, appears on
/// the active M0 allowlist, is explicitly marked in `never_shipped_bins`, and is absent from
/// `shipped_release_bins` (`BD-013`).
pub fn verify_lab_bin_excluded_from_release_artifacts(
    repo_root: &Path,
) -> Result<LabReleaseExclusionReport, LabHarnessError> {
    let manifest_path = repo_root
        .join("crates")
        .join("fdcare-runtime")
        .join("Cargo.toml");
    let raw_manifest = fs::read_to_string(&manifest_path).map_err(|e| LabHarnessError::Io {
        path: manifest_path.display().to_string(),
        message: e.to_string(),
    })?;
    let manifest_doc = parse_toml(&raw_manifest)
        .map_err(|e| LabHarnessError::Allowlist(format!("parse fdcare-runtime/Cargo.toml: {e}")))?;

    let bin_entry = manifest_doc
        .get("bin")
        .and_then(TomlValue::as_array)
        .and_then(|arr| {
            arr.iter().filter_map(TomlValue::as_table).find(|t| {
                t.get("name").and_then(TomlValue::as_str) == Some(LAB_HARNESS_BIN_NAME)
            })
        })
        .ok_or_else(|| {
            LabHarnessError::Allowlist(format!(
                "crates/fdcare-runtime/Cargo.toml missing [[bin]] name = \"{LAB_HARNESS_BIN_NAME}\""
            ))
        })?;
    let bin_path = bin_entry
        .get("path")
        .and_then(TomlValue::as_str)
        .unwrap_or("")
        .to_owned();
    if bin_path != LAB_HARNESS_BIN_PATH {
        return Err(LabHarnessError::Allowlist(format!(
            "fdcare-lab [[bin]] path is '{bin_path}', expected '{LAB_HARNESS_BIN_PATH}'"
        )));
    }

    let allowlist_path = repo_root.join("registries").join("allowlist.toml");
    let raw_allow = fs::read_to_string(&allowlist_path).map_err(|e| LabHarnessError::Io {
        path: allowlist_path.display().to_string(),
        message: e.to_string(),
    })?;
    let allow_doc = parse_toml(&raw_allow)
        .map_err(|e| LabHarnessError::Allowlist(format!("parse allowlist.toml: {e}")))?;

    let active_ms = allow_doc
        .get("meta")
        .and_then(TomlValue::as_table)
        .and_then(|m| m.get("active_milestone"))
        .and_then(TomlValue::as_str)
        .unwrap_or("M0");

    let ms_row = allow_doc
        .get("milestone")
        .and_then(TomlValue::as_array)
        .and_then(|arr| {
            arr.iter()
                .filter_map(TomlValue::as_table)
                .find(|t| t.get("milestone").and_then(TomlValue::as_str) == Some(active_ms))
        })
        .ok_or_else(|| {
            LabHarnessError::Allowlist(format!(
                "allowlist.toml missing active milestone '{active_ms}'"
            ))
        })?;

    let extract_pairs = |key: &str| -> Vec<(String, String)> {
        ms_row
            .get(key)
            .and_then(TomlValue::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(TomlValue::as_array)
                    .filter_map(|pair| {
                        if pair.len() == 2 {
                            Some((
                                pair[0].as_str()?.to_owned(),
                                pair[1].as_str()?.to_owned(),
                            ))
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    };

    let allowlisted_bins = extract_pairs("bins");
    let never_shipped_bins = extract_pairs("never_shipped_bins");
    let target_pair = ("fdcare-runtime".to_owned(), LAB_HARNESS_BIN_NAME.to_owned());

    if !allowlisted_bins.contains(&target_pair) {
        return Err(LabHarnessError::Allowlist(format!(
            "allowlist.toml {active_ms}.bins must list {target_pair:?}"
        )));
    }
    if !never_shipped_bins.contains(&target_pair) {
        return Err(LabHarnessError::Allowlist(format!(
            "allowlist.toml {active_ms}.never_shipped_bins must exclude {target_pair:?} from release artifacts"
        )));
    }

    let never_set: BTreeSet<(String, String)> = never_shipped_bins.iter().cloned().collect();
    let shipped_release_bins: Vec<(String, String)> = allowlisted_bins
        .iter()
        .filter(|pair| !never_set.contains(*pair))
        .cloned()
        .collect();
    if shipped_release_bins.contains(&target_pair) {
        return Err(LabHarnessError::Allowlist(
            "fdcare-lab appeared in shipped_release_bins".to_owned(),
        ));
    }

    Ok(LabReleaseExclusionReport {
        bin_name: LAB_HARNESS_BIN_NAME.to_owned(),
        bin_path,
        allowlisted_bins,
        never_shipped_bins,
        shipped_release_bins,
    })
}

// ============================================================================
// Unit Tests (`unit:fdcare-runtime::lab`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::verify_stack_lock_and_cargo_lock;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .to_path_buf()
    }

    #[test]
    fn harness_uses_adr_sub_02_features_only_and_no_lab_test_macro() {
        verify_harness_adr_sub_02_features(&repo_root())
            .expect("harness must use strictly ADR-SUB-02 features without #[lab_test]");
    }

    #[test]
    fn two_asupersync_ids_still_refuse_510_in_lab_harness() {
        let root = repo_root();
        let stack_lock =
            fs::read_to_string(root.join("franken-stack.lock")).expect("read franken-stack.lock");
        let two_ids = r#"
version = 4

[[package]]
name = "asupersync"
version = "0.6.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "1111111111111111111111111111111111111111111111111111111111111111"

[[package]]
name = "asupersync"
version = "0.7.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2"
"#;
        let mut sink = VecRuntimeTraceSink::new();
        let err = verify_stack_lock_and_cargo_lock(&stack_lock, two_ids, &mut sink)
            .expect_err("two asupersync ids must refuse 510");
        assert_eq!(err.code(), 510);
        assert_eq!(err.exit_code(), 8);
    }

    #[test]
    fn oracle_list_equals_exact_12_fed_names() {
        verify_fed_oracle_roster().expect("12 fed oracle names must match pinned 0.7.0 roster");
        assert_eq!(FED_ORACLE_NAMES.len(), 12);
        assert_eq!(FED_ORACLE_NAMES.as_slice(), LAB_RUNTIME_FED_ORACLE_NAMES);
    }

    #[test]
    fn per_seed_trace_digest_is_repeatable_across_all_suites() {
        let mut sink = VecRuntimeTraceSink::new();
        for suite in [LabSuite::A1, LabSuite::A2, LabSuite::B, LabSuite::Sec] {
            let run1 = run_seed_suite(suite, 7, &mut sink).expect("run 1 must succeed");
            let run2 = run_seed_suite(suite, 7, &mut sink).expect("run 2 must succeed");
            assert!(run1.passed, "suite {} seed 7 failed: {:?}", suite.as_str(), run1.failure_reason);
            assert!(run1.quiescent);
            assert_eq!(run1.oracles.len(), 12);
            assert!(run1.oracles.iter().all(|o| o.ok));
            assert_eq!(
                run1.trace_digest,
                run2.trace_digest,
                "suite {} seed 7 trace_digest must be byte-identical across runs",
                suite.as_str()
            );
        }
    }

    #[test]
    fn planted_leak_fails_seed_with_oracle_name_and_replay_command_reproduces() {
        let mut sink = VecRuntimeTraceSink::new();
        let fail1 =
            run_seed_planted_leak(LabSuite::A1, 42, &mut sink).expect("planted leak runs cleanly");
        assert!(!fail1.passed, "planted leak MUST fail the seed");
        assert!(!fail1.quiescent, "planted leak must not be quiescent");
        let failed_oracles = fail1.failed_oracle_names();
        assert!(
            failed_oracles.contains(&"task_leak"),
            "planted leak must fail task_leak oracle, got {failed_oracles:?}"
        );
        assert!(
            failed_oracles.contains(&"quiescence"),
            "planted leak must fail quiescence oracle, got {failed_oracles:?}"
        );
        assert!(
            fail1.replay_cmd.contains("xtask lab-run")
                && fail1.replay_cmd.contains("--suite a1")
                && fail1.replay_cmd.contains("--seed 42"),
            "replay command missing suite/seed: {}",
            fail1.replay_cmd
        );

        // Replaying with the exact parsed replay command reproduces the same failure and digest.
        let replay_args: Vec<String> = fail1
            .replay_cmd
            .split_whitespace()
            .skip(2) // skip "xtask lab-run"
            .map(str::to_owned)
            .collect();
        let parsed = parse_lab_cli_args(&replay_args).expect("replay command must parse cleanly");
        assert_eq!(parsed.suite, LabSuite::A1);
        assert_eq!(parsed.seed_start, 42);
        assert_eq!(parsed.seed_end_inclusive, 42);
        assert!(parsed.planted_leak);

        let replay_batch = run_lab_batch(&parsed, &mut sink).expect("replay batch executes");
        assert!(!replay_batch.all_passed());
        assert_eq!(replay_batch.records.len(), 1);
        assert_eq!(replay_batch.records[0].trace_digest, fail1.trace_digest);
        assert_eq!(
            replay_batch.records[0].failed_oracle_names(),
            failed_oracles
        );
    }

    #[test]
    fn fault_injecting_store_injects_exact_torn_write_fsync_and_enospc_faults() {
        let mut sink = NoopTraceSink;

        // 1. Torn write fault: writes exact byte_offset tail and returns StoreIo,
        //    and recover_cell truncates only the torn tail beyond CommittedHead.
        {
            let mut store = FaultInjectingStore::new(101);
            let mut writer =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 0, &mut sink)
                    .expect("open writer");
            writer
                .append(
                    &mut store,
                    custody_append_request(101, 0, "clean").unwrap(),
                    &mut sink,
                )
                .expect("seq 0 commits");
            let pre_len = store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 0).len();
            store.arm_fault(SeededFaultRule::TornWrite { byte_offset: 13 });
            let err = writer
                .append(
                    &mut store,
                    custody_append_request(101, 1, "torn").unwrap(),
                    &mut sink,
                )
                .expect_err("torn write must return StoreIo");
            assert!(matches!(err, LedgerRefusal::StoreIo { op: "append_segment_bytes", .. }));
            assert_eq!(store.injected_faults().len(), 1);
            assert_eq!(store.injected_faults()[0].kind, "torn_write");
            assert_eq!(store.injected_faults()[0].byte_offset, Some(13));
            assert_eq!(
                store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 0).len(),
                pre_len + 13
            );

            let _ = writer;
            store.simulate_crash_restart();
            let rec = recover_cell(&mut store, WorldKind::Sim, CellId::Custody, 0, &mut sink)
                .expect("recover truncates torn tail");
            assert_eq!(rec.record_count, 1);
            assert_eq!(rec.abandoned_tail_bytes, 13);
            assert_eq!(
                store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 0).len(),
                pre_len
            );
        }

        // 2. Fsync error fault: triggers on exact configured target and hit index.
        {
            let mut store = FaultInjectingStore::new(202);
            let mut writer =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 0, &mut sink)
                    .expect("open writer");
            store.arm_fault(SeededFaultRule::FsyncError {
                target: FsyncTarget::Head,
                after_hits: 0,
            });
            let err = writer
                .append(
                    &mut store,
                    custody_append_request(202, 0, "fsync-fail").unwrap(),
                    &mut sink,
                )
                .expect_err("fsync_head fault must return StoreIo");
            assert!(matches!(err, LedgerRefusal::StoreIo { op: "fsync_head", .. }));
            assert_eq!(store.injected_faults().len(), 1);
            assert_eq!(store.injected_faults()[0].kind, "fsync_error");
            assert_eq!(store.injected_faults()[0].op, "fsync_head");
        }

        // 3. ENOSPC fault: triggers when cumulative written bytes exceed after_bytes.
        {
            let mut store = FaultInjectingStore::new(303);
            let mut writer =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 0, &mut sink)
                    .expect("open writer");
            store.arm_fault(SeededFaultRule::Enospc { after_bytes: 8 });
            let err = writer
                .append(
                    &mut store,
                    custody_append_request(303, 0, "enospc-fail").unwrap(),
                    &mut sink,
                )
                .expect_err("ENOSPC fault must return StoreIo");
            assert!(matches!(err, LedgerRefusal::StoreIo { .. }));
            assert_eq!(store.injected_faults().len(), 1);
            assert_eq!(store.injected_faults()[0].kind, "enospc");
            assert_eq!(store.injected_faults()[0].byte_offset, Some(8));
        }
    }

    #[test]
    fn lab_bin_is_allowlisted_at_m0_and_excluded_from_release_artifacts() {
        let report = verify_lab_bin_excluded_from_release_artifacts(&repo_root())
            .expect("fdcare-lab must be allowlisted and marked never_shipped");
        assert_eq!(report.bin_name, "fdcare-lab");
        assert_eq!(report.bin_path, "lab/main.rs");
        assert!(
            !report
                .shipped_release_bins
                .iter()
                .any(|(_, b)| b == "fdcare-lab"),
            "fdcare-lab must never appear in shipped_release_bins: {:?}",
            report.shipped_release_bins
        );
    }

    #[test]
    fn sec_suite_labels_full_vs_offline_net_denied_and_skipped_controls() {
        let mut sink = VecRuntimeTraceSink::new();

        // Full variant (default environment without FDCARE_E2E_NET_DENIED=1):
        // must explicitly record sec_variant="full" and skipped=[].
        let full = run_seed_suite(LabSuite::Sec, 7, &mut sink).expect("full sec run");
        assert!(full.passed);
        assert_eq!(full.sec_variant, Some(SecVariant::Full));
        assert!(
            full.skipped.is_empty(),
            "full sec run must have empty skipped list, got {:?}",
            full.skipped
        );
        let full_jsonl = full.to_jsonl();
        assert!(
            full_jsonl.contains("\"sec_variant\":\"full\"")
                && full_jsonl.contains("\"skipped\":[]"),
            "full sec JSONL missing explicit full label / empty skipped: {full_jsonl}"
        );

        // Offline network-denied variant (FDCARE_E2E_NET_DENIED=1):
        // must explicitly record sec_variant="offline_net_denied" and
        // skipped=["sec_e_loopback_positive_control"].
        let offline = run_suite_sec_seed_with_mode(7, true).expect("offline sec run");
        assert!(offline.passed);
        assert_eq!(offline.sec_variant, Some(SecVariant::OfflineNetDenied));
        assert_eq!(
            offline.skipped,
            vec![SKIPPED_SEC_E_LOOPBACK_POSITIVE_CONTROL]
        );
        let offline_jsonl = offline.to_jsonl();
        assert!(
            offline_jsonl.contains("\"sec_variant\":\"offline_net_denied\"")
                && offline_jsonl.contains("\"skipped\":[\"sec_e_loopback_positive_control\"]"),
            "offline sec JSONL missing explicit offline label / skipped list: {offline_jsonl}"
        );
        assert_ne!(
            full.trace_digest, offline.trace_digest,
            "full and offline_net_denied sec runs must never collide in trace_digest"
        );
    }
}
