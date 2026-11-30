//! `GATE-AS-RUN-01 (a1)`: deterministic cancel and panic injection at every await point
//! on the custody-cell append path (`BD-014`, plan §29.1, §29.9, §34.3).
//!
//! # What This Suite Proves
//!
//! Inside real ungated `asupersync::lab::LabRuntime::new(LabConfig::new(seed))` instances
//! (never `#[lab_test]`, strictly `ADR-SUB-02` features `default-features = false`,
//! `["slim-runtime-profile", "process"]`):
//!
//! 1. Drives real [`fdcare_ledger::ledger::LedgerWriter`] over a scripted sequence of
//!    `N = 64` custody events (including [`RecordKind::Supersede`] and explicit dependency
//!    edges `deps`).
//! 2. Enumerates every await point on the custody append path in a deterministic first dry
//!    run — six named stages per event:
//!    `(1) obtain_cx`, `(2) cas_put`, `(3) segment_write`, `(4) fsync`,
//!    `(5) head_publish`, `(6) ack` (`64 * 6 = 384` total await points).
//! 3. For each seed `s` in `0..=999` (`10^4` nightly), deterministically maps `s` to
//!    `(cancel_index k, panic_index j)` via coprime bijections mod `384`, running
//!    cancellation at `k` and injected task panic at `j` in separate `LabRuntime` runs so
//!    every enumerated await point is hit with BOTH cancel and panic across the suite.
//! 4. **Zero `catch_unwind` around `Cx` or any `asupersync` value:** injected panics unwind
//!    natively inside the `LabRuntime` task and are caught by `asupersync`'s own task
//!    terminal boundary (`Outcome::Panicked`).
//! 5. After each injected event, drains to quiescence, verifies `INV-CX-6` via
//!    [`close_lab_region_checked`] (`518 CloseWithoutQuiescence` on violation), drops the
//!    writer region, simulates crash restart on the [`Store`], runs real [`recover_cell`],
//!    [`verify_cell`], and [`LedgerReader::read_committed_records`], and checks all six
//!    mandatory assertions plus all **12 fed oracles** (`E110`).

use std::collections::BTreeSet;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex, Once};
use std::task::{Context, Poll};

use asupersync::cx::Cx;
use asupersync::lab::{LabConfig, LabRuntime};
use asupersync::runtime::JoinError;
use asupersync::types::{Budget, CancelReason};

use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_ledger::cas::{MetadataContract, compute_cas_digest};
use fdcare_ledger::ledger::{
    AppendRequest, CellId, CellMacKey, CommittedHead, LedgerReader, LedgerRefusal, LedgerWriter,
    NoopTraceSink, QuarantineInfo, RecordKind, RecordTime, Store, WriterLease, recover_cell,
    verify_cell,
};

use crate::guards::{
    PINNED_ASUPERSYNC_VERSION, RuntimeRefusal, RuntimeTraceEvent, RuntimeTraceSink,
    push_json_escaped,
};
use crate::lab::{
    FED_ORACLE_NAMES, FaultInjectingStore, LabHarnessError, LabSuite, OracleVerdict,
    compute_fdc_trace_digest, extract_12_fed_oracles, strip_comments_and_strings,
    verify_fed_oracle_roster,
};
use crate::regions::close_lab_region_checked;

// ============================================================================
// Constants & Golden Named Await-Point Enumeration
// ============================================================================

/// Number of scripted custody events appended per `a1` run (`BD-014`: `N = 64`).
pub const A1_SCRIPTED_EVENT_COUNT: usize = 64;

/// Number of named await points traversed per custody event (`obtain_cx`..`ack`).
pub const A1_AWAIT_POINTS_PER_EVENT: usize = 6;

/// Total enumerated await points across the scripted `N = 64` sequence (`64 * 6 = 384`).
pub const A1_TOTAL_AWAIT_POINTS: usize = A1_SCRIPTED_EVENT_COUNT * A1_AWAIT_POINTS_PER_EVENT;

/// Golden ordered stage names for the custody append path (`BD-014` Polish r1).
pub const A1_AWAIT_POINT_NAMES: [&str; A1_AWAIT_POINTS_PER_EVENT] = [
    "obtain_cx",
    "cas_put",
    "segment_write",
    "fsync",
    "head_publish",
    "ack",
];

/// Exact panic payload prefix emitted by intentional `a1` task panic injections.
///
/// Only panics matching this exact prefix are filtered from stderr spam; all other panics
/// propagate verbatim to the pre-existing panic hook.
const A1_INJECTED_PANIC_PREFIX: &str = "FDCARE_A1_INJECTED_PANIC:";

/// Maximum `step_for_test` iterations while advancing to a target cancellation await point.
const MAX_CANCEL_SEEK_STEPS: usize = 100_000;

/// Named await stage on the custody-cell append path (`BD-014`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum A1AwaitPoint {
    /// `(1) obtain_cx`: acquire/checkpoint task `Cx` before touching storage for this event.
    ObtainCx = 0,
    /// `(2) cas_put`: CAS body written and fsynced (`put_cas_object` + `fsync_cas`).
    CasPut = 1,
    /// `(3) segment_write`: `FMT-LEDGER-1` header/frame appended to segment, pre-`fsync_segment`.
    SegmentWrite = 2,
    /// `(4) fsync`: segment bytes fsynced (`fsync_segment`), pre-`write_committed_head`.
    Fsync = 3,
    /// `(5) head_publish`: authenticated `CommittedHead` + dir fsynced, pre-caller `ack`.
    HeadPublish = 4,
    /// `(6) ack`: caller acknowledgement recorded post-durable publish.
    Ack = 5,
}

impl A1AwaitPoint {
    /// All six await stages in canonical execution order.
    pub const ALL: [Self; A1_AWAIT_POINTS_PER_EVENT] = [
        Self::ObtainCx,
        Self::CasPut,
        Self::SegmentWrite,
        Self::Fsync,
        Self::HeadPublish,
        Self::Ack,
    ];

    /// Canonical stage name matching [`A1_AWAIT_POINT_NAMES`].
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ObtainCx => "obtain_cx",
            Self::CasPut => "cas_put",
            Self::SegmentWrite => "segment_write",
            Self::Fsync => "fsync",
            Self::HeadPublish => "head_publish",
            Self::Ack => "ack",
        }
    }

    /// Zero-based stage ordinal (`0..6`).
    #[must_use]
    pub const fn ordinal(self) -> usize {
        self as usize
    }

    /// Construct from zero-based ordinal (`0..6`).
    #[must_use]
    pub const fn from_ordinal(ord: usize) -> Option<Self> {
        match ord {
            0 => Some(Self::ObtainCx),
            1 => Some(Self::CasPut),
            2 => Some(Self::SegmentWrite),
            3 => Some(Self::Fsync),
            4 => Some(Self::HeadPublish),
            5 => Some(Self::Ack),
            _ => None,
        }
    }
}

/// One enumerated await point on the `N = 64` custody append path.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EnumeratedAwaitPoint {
    pub index: usize,
    pub event_seq: u64,
    pub stage: A1AwaitPoint,
    pub name: String,
}

impl EnumeratedAwaitPoint {
    /// Construct the canonical golden descriptor for `(event_seq, stage)`.
    #[must_use]
    pub fn canonical(event_seq: u64, stage: A1AwaitPoint) -> Self {
        let index = (event_seq as usize)
            .saturating_mul(A1_AWAIT_POINTS_PER_EVENT)
            .saturating_add(stage.ordinal());
        Self {
            index,
            event_seq,
            stage,
            name: format!("e{event_seq:02}:{}", stage.name()),
        }
    }
}

/// Deterministic injection kind executed inside a `LabRuntime` run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum A1InjectionKind {
    Cancel,
    Panic,
}

impl A1InjectionKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cancel => "cancel",
            Self::Panic => "panic",
        }
    }
}

/// Planted negative fixtures proving `GATE-AS-RUN-01 (a1)` catches real bugs (`BD-014`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum A1PlantedBug {
    /// Writer acknowledges the event to the caller before `CommittedHead` is published;
    /// fails Assertion 2 (acknowledged event lost on restart -> refusal `235`).
    AckBeforePublish,
    /// Writer leaks a child guard task inside the writer region that never drains on cancel
    /// or panic; fails Assertion 4 (`INV-CX-6`, refusal `518`) and `task_leak`/`quiescence`.
    LeakedGuard,
    /// Recovery/retry naively re-appends an unacknowledged in-flight event that had already
    /// published durably; fails Assertions 1, 2, and 3 (duplicate event -> refusal `235`).
    DoubleAppend,
}

impl A1PlantedBug {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AckBeforePublish => "ack-before-publish",
            Self::LeakedGuard => "leaked-guard",
            Self::DoubleAppend => "double-append",
        }
    }
}

/// Deterministic per-seed plan mapping `seed` -> `(cancel_index, panic_index)`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A1InjectionPlan {
    pub seed: u64,
    pub cancel_index: usize,
    pub panic_index: usize,
    pub cancel_point: EnumeratedAwaitPoint,
    pub panic_point: EnumeratedAwaitPoint,
}

/// One violated `a1` assertion carrying its catalogue refusal code (`518` or `235`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A1AssertionFailure {
    pub assertion: u8,
    pub refusal_code: u16,
    pub exit_code: u8,
    pub detail: String,
}

/// Result of the uninjected dry run that enumerates all `384` await points.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A1EnumerationReport {
    pub seed: u64,
    pub points: Vec<EnumeratedAwaitPoint>,
    pub committed_count: usize,
    pub supersede_count: usize,
    pub head_digest: Digest32,
    pub trace_digest: Digest32,
    pub quiescent: bool,
    pub oracles: Vec<OracleVerdict>,
}

/// Detailed result of one cancel OR panic injection run on a single `LabRuntime`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A1SingleRunReport {
    pub seed: u64,
    pub kind: A1InjectionKind,
    pub target_point: EnumeratedAwaitPoint,
    pub planted_bug: Option<A1PlantedBug>,
    pub acked_seqs: Vec<u64>,
    pub in_flight_unacked_seq: Option<u64>,
    pub recovered_seq: Option<u64>,
    pub recovered_count: usize,
    pub abandoned_tail_bytes: usize,
    pub quiescent: bool,
    pub close_receipt_ok: bool,
    pub injection_observed: bool,
    pub oracles: Vec<OracleVerdict>,
    pub assertion_failures: Vec<A1AssertionFailure>,
    pub trace_digest: Digest32,
    pub replay_cmd: String,
    pub passed: bool,
}

impl A1SingleRunReport {
    /// Names of any failed oracles in this single run.
    #[must_use]
    pub fn failed_oracle_names(&self) -> Vec<&'static str> {
        self.oracles
            .iter()
            .filter(|o| !o.ok)
            .map(|o| o.name)
            .collect()
    }

    /// Render one single-line structured JSONL entry (zero PII).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(512);
        out.push_str("{\"event\":\"lab_a1_single_run\",\"seed\":");
        out.push_str(&self.seed.to_string());
        out.push_str(",\"kind\":\"");
        out.push_str(self.kind.as_str());
        out.push_str("\",\"target_point\":");
        push_point_json(&mut out, &self.target_point);
        out.push_str(",\"planted_bug\":");
        match self.planted_bug {
            Some(b) => {
                out.push('"');
                out.push_str(b.as_str());
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"recovered_seq\":");
        match self.recovered_seq {
            Some(seq) => out.push_str(&seq.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"recovered_count\":");
        out.push_str(&self.recovered_count.to_string());
        out.push_str(",\"acked_count\":");
        out.push_str(&self.acked_seqs.len().to_string());
        out.push_str(",\"abandoned_tail_bytes\":");
        out.push_str(&self.abandoned_tail_bytes.to_string());
        out.push_str(",\"quiescent\":");
        out.push_str(if self.quiescent { "true" } else { "false" });
        out.push_str(",\"injection_observed\":");
        out.push_str(if self.injection_observed { "true" } else { "false" });
        out.push_str(",\"oracle_verdicts\":");
        push_oracles_json(&mut out, &self.oracles);
        out.push_str(",\"assertion_failures\":[");
        for (i, f) in self.assertion_failures.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"assertion\":");
            out.push_str(&f.assertion.to_string());
            out.push_str(",\"refusal_code\":");
            out.push_str(&f.refusal_code.to_string());
            out.push_str(",\"exit_code\":");
            out.push_str(&f.exit_code.to_string());
            out.push_str(",\"detail\":\"");
            push_json_escaped(&mut out, &f.detail);
            out.push_str("\"}");
        }
        out.push_str("],\"trace_digest\":\"");
        out.push_str(&self.trace_digest.to_hex());
        out.push_str("\",\"verdict\":\"");
        out.push_str(if self.passed { "pass" } else { "fail" });
        out.push_str("\",\"replay_cmd\":\"");
        push_json_escaped(&mut out, &self.replay_cmd);
        out.push_str("\"}");
        out
    }
}

/// Complete per-seed `GATE-AS-RUN-01 (a1)` report combining separate cancel and panic runs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A1SeedReport {
    pub seed: u64,
    pub plan: A1InjectionPlan,
    pub cancel_run: A1SingleRunReport,
    pub panic_run: A1SingleRunReport,
    pub combined_oracles: Vec<OracleVerdict>,
    pub combined_trace_digest: Digest32,
    pub passed: bool,
    pub failure_reason: Option<String>,
    pub replay_cmd: String,
}

impl A1SeedReport {
    /// Render one single-line structured JSONL record matching `target/test-logs/lab-a1.jsonl`
    /// (`seed`, `cancel_point`, `panic_point`, `recovered_seq`, `oracle_verdicts`, `replay_cmd`).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(768);
        out.push_str("{\"event\":\"lab_a1_seed\",\"seed\":");
        out.push_str(&self.seed.to_string());
        out.push_str(",\"cancel_point\":");
        push_point_json(&mut out, &self.plan.cancel_point);
        out.push_str(",\"panic_point\":");
        push_point_json(&mut out, &self.plan.panic_point);
        out.push_str(",\"recovered_seq\":{\"cancel\":");
        match self.cancel_run.recovered_seq {
            Some(s) => out.push_str(&s.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"panic\":");
        match self.panic_run.recovered_seq {
            Some(s) => out.push_str(&s.to_string()),
            None => out.push_str("null"),
        }
        out.push_str("},\"recovered_count\":{\"cancel\":");
        out.push_str(&self.cancel_run.recovered_count.to_string());
        out.push_str(",\"panic\":");
        out.push_str(&self.panic_run.recovered_count.to_string());
        out.push_str("},\"quiescent\":");
        out.push_str(if self.cancel_run.quiescent && self.panic_run.quiescent {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"oracle_verdicts\":");
        push_oracles_json(&mut out, &self.combined_oracles);
        out.push_str(",\"trace_digest\":\"");
        out.push_str(&self.combined_trace_digest.to_hex());
        out.push_str("\",\"verdict\":\"");
        out.push_str(if self.passed { "pass" } else { "fail" });
        out.push_str("\",\"replay_cmd\":\"");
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
        out.push('}');
        out
    }
}

/// Compact A1 log metadata carried on [`crate::lab::SeedRunRecord`] so `xtask lab-run --suite a1`
/// emits `cancel_point`, `panic_point`, `recovered_seq`, and `oracle_verdicts` natively.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A1SeedLogMeta {
    pub cancel_point: EnumeratedAwaitPoint,
    pub panic_point: EnumeratedAwaitPoint,
    pub cancel_recovered_seq: Option<u64>,
    pub panic_recovered_seq: Option<u64>,
    pub cancel_recovered_count: usize,
    pub panic_recovered_count: usize,
}

/// Summary of running `GATE-AS-RUN-01 (a1)` across an inclusive range of seeds (`0..=999`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A1BatchReport {
    pub seed_start: u64,
    pub seed_end_inclusive: u64,
    pub total_seeds: usize,
    pub passed_seeds: usize,
    pub failed_seeds: usize,
    pub cancel_stage_counts: [usize; A1_AWAIT_POINTS_PER_EVENT],
    pub panic_stage_counts: [usize; A1_AWAIT_POINTS_PER_EVENT],
    pub distinct_cancel_points_hit: usize,
    pub distinct_panic_points_hit: usize,
    pub batch_digest: Digest32,
    pub reports: Vec<A1SeedReport>,
}

impl A1BatchReport {
    #[must_use]
    pub const fn all_passed(&self) -> bool {
        self.failed_seeds == 0 && self.total_seeds > 0
    }

    /// True iff every one of the 6 named await stages was hit at least once with cancel AND panic.
    #[must_use]
    pub fn all_six_stages_covered_both_ways(&self) -> bool {
        self.cancel_stage_counts.iter().all(|&c| c > 0)
            && self.panic_stage_counts.iter().all(|&c| c > 0)
    }

    /// Render newline-delimited per-seed JSONL records plus a closing batch summary record.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut lines = Vec::with_capacity(self.reports.len() + 1);
        for rep in &self.reports {
            lines.push(rep.to_jsonl());
        }
        let mut summary = String::with_capacity(384);
        summary.push_str("{\"event\":\"lab_a1_batch_summary\",\"seed_start\":");
        summary.push_str(&self.seed_start.to_string());
        summary.push_str(",\"seed_end\":");
        summary.push_str(&self.seed_end_inclusive.to_string());
        summary.push_str(",\"total_seeds\":");
        summary.push_str(&self.total_seeds.to_string());
        summary.push_str(",\"passed_seeds\":");
        summary.push_str(&self.passed_seeds.to_string());
        summary.push_str(",\"failed_seeds\":");
        summary.push_str(&self.failed_seeds.to_string());
        summary.push_str(",\"distinct_cancel_points_hit\":");
        summary.push_str(&self.distinct_cancel_points_hit.to_string());
        summary.push_str(",\"distinct_panic_points_hit\":");
        summary.push_str(&self.distinct_panic_points_hit.to_string());
        summary.push_str(",\"cancel_stage_counts\":");
        push_stage_counts_json(&mut summary, &self.cancel_stage_counts);
        summary.push_str(",\"panic_stage_counts\":");
        push_stage_counts_json(&mut summary, &self.panic_stage_counts);
        summary.push_str(",\"batch_digest\":\"");
        summary.push_str(&self.batch_digest.to_hex());
        summary.push_str("\",\"verdict\":\"");
        summary.push_str(if self.all_passed() { "pass" } else { "fail" });
        summary.push_str("\"}");
        lines.push(summary);
        lines.join("\n")
    }
}

// ============================================================================
// Golden Enumeration, Seed Mapping & Scripted N=64 Custody Sequence
// ============================================================================

/// Return the canonical golden list of all `384` named await points (`64 * 6`).
#[must_use]
pub fn golden_a1_await_points() -> Vec<EnumeratedAwaitPoint> {
    let mut out = Vec::with_capacity(A1_TOTAL_AWAIT_POINTS);
    for seq in 0..(A1_SCRIPTED_EVENT_COUNT as u64) {
        for stage in A1AwaitPoint::ALL {
            out.push(EnumeratedAwaitPoint::canonical(seq, stage));
        }
    }
    out
}

/// Deterministically map `seed` -> `(cancel_index, panic_index)` over `points`.
///
/// Uses coprime affine bijections mod `384` (`gcd(137, 384) = 1`, `gcd(251, 384) = 1`,
/// with `cancel_index != panic_index` for every `seed` when `points.len() == 384`),
/// guaranteeing that across `0..=999` every single one of the `384` await points is hit
/// at least twice with cancellation AND at least twice with panic.
pub fn seed_to_injection_plan(
    seed: u64,
    points: &[EnumeratedAwaitPoint],
) -> Result<A1InjectionPlan, LabHarnessError> {
    if points.is_empty() {
        return Err(LabHarnessError::InvalidArgument(
            "a1 await-point list must not be empty".to_owned(),
        ));
    }
    let total = points.len() as u64;
    let (cancel_index, panic_index) = if total == A1_TOTAL_AWAIT_POINTS as u64 {
        // 384 = 2^7 * 3. Both 137 and 251 are coprime to 6 -> exact bijections mod 384.
        // Furthermore (251 - 137) = 114 == 0 (mod 3) while (131 - 19) = 112 == 1 (mod 3),
        // so cancel_index != panic_index for EVERY seed in 0..=u64::MAX.
        let k = (seed.wrapping_mul(137).wrapping_add(19) % total) as usize;
        let j = (seed.wrapping_mul(251).wrapping_add(131) % total) as usize;
        (k, j)
    } else {
        let mut h_cancel = Vec::with_capacity(24);
        h_cancel.extend_from_slice(b"FDCARE-A1-CANCEL:");
        h_cancel.extend_from_slice(&seed.to_le_bytes());
        let dc = Digest32::blake3(&h_cancel);
        let kc = u64::from_le_bytes(dc.as_bytes()[0..8].try_into().unwrap_or([0; 8])) % total;

        let mut h_panic = Vec::with_capacity(24);
        h_panic.extend_from_slice(b"FDCARE-A1-PANIC:");
        h_panic.extend_from_slice(&seed.to_le_bytes());
        let dp = Digest32::blake3(&h_panic);
        let mut jp = u64::from_le_bytes(dp.as_bytes()[0..8].try_into().unwrap_or([0; 8])) % total;
        if total > 1 && jp == kc {
            jp = (jp + 1) % total;
        }
        (kc as usize, jp as usize)
    };

    Ok(A1InjectionPlan {
        seed,
        cancel_index,
        panic_index,
        cancel_point: points[cancel_index].clone(),
        panic_point: points[panic_index].clone(),
    })
}

/// Build the scripted `N = 64` custody event sequence for `seed` (including
/// [`RecordKind::Supersede`] records and multi-edge dependency links `deps`, zero PII).
pub fn build_scripted_custody_sequence(seed: u64) -> Result<Vec<AppendRequest>, LabHarnessError> {
    let mut reqs = Vec::with_capacity(A1_SCRIPTED_EVENT_COUNT);
    for seq in 0..(A1_SCRIPTED_EVENT_COUNT as u64) {
        let is_supersede = seq >= 7 && (seq + 1) % 8 == 0;
        let (kind, deps, body_bytes) = if is_supersede {
            let target = seq - 4;
            (
                RecordKind::Supersede,
                vec![(CellId::Custody, target), (CellId::Custody, seq - 1)],
                format!("custody-a1-supersede:seed={seed}:seq={seq}:replaces={target}").into_bytes(),
            )
        } else {
            let deps = if seq == 0 {
                Vec::new()
            } else if seq >= 4 && seq % 4 == 0 {
                vec![(CellId::Custody, seq - 4), (CellId::Custody, seq - 1)]
            } else {
                vec![(CellId::Custody, seq - 1)]
            };
            (
                RecordKind::ClaimCommit,
                deps,
                format!("custody-a1-commit:seed={seed}:seq={seq}:slot={}", seq % 6).into_bytes(),
            )
        };

        let recorded = RecordTime::new(
            1_700_100_000_000_000_i64
                + i64::try_from(seed.saturating_mul(1_024).saturating_add(seq)).unwrap_or(0),
            "lab-a1-sim-clock",
            0,
        )
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;

        reqs.push(AppendRequest {
            world: WorldKind::Sim,
            kind,
            body_bytes,
            deps,
            recorded,
            metadata: MetadataContract::non_personal(),
            expected_seq: Some(seq),
        });
    }
    Ok(reqs)
}

// ============================================================================
// Internal Phase-Pausing Store Wrapper, Deterministic Yield & RAII Guard
// ============================================================================

/// Exact storage phase barrier where `A1PhaseStore` pauses an in-flight `LedgerWriter::append`
/// so the async pipeline can suspend at `segment_write` or `fsync` with real uncommitted tail
/// bytes on disk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum A1StorePause {
    /// Allow `append_segment_bytes` to write the real `FMT-LEDGER-1` frame bytes, then pause
    /// before `fsync_segment` and `write_committed_head`.
    AfterSegmentWrite,
    /// Allow `append_segment_bytes` AND `fsync_segment`, then pause before `write_committed_head`.
    AfterFsyncSegment,
}

const PAUSE_OP_SEGMENT_WRITE: &str = "a1_phase_pause_after_segment_write";
const PAUSE_OP_FSYNC: &str = "a1_phase_pause_after_fsync";

struct A1PhaseStore {
    inner: FaultInjectingStore,
    pause: Option<A1StorePause>,
    segment_written_for_pause: bool,
    segment_fsynced_for_pause: bool,
}

impl A1PhaseStore {
    fn new(seed: u64) -> Self {
        Self {
            inner: FaultInjectingStore::new(seed),
            pause: None,
            segment_written_for_pause: false,
            segment_fsynced_for_pause: false,
        }
    }

    fn arm_pause(&mut self, pause: A1StorePause) {
        self.pause = Some(pause);
        self.segment_written_for_pause = false;
        self.segment_fsynced_for_pause = false;
    }

    fn clear_pause(&mut self) {
        self.pause = None;
        self.segment_written_for_pause = false;
        self.segment_fsynced_for_pause = false;
    }

    fn simulate_crash_restart(&mut self) {
        self.clear_pause();
        self.inner.simulate_crash_restart();
    }
}

impl Store for A1PhaseStore {
    fn put_cas_object(
        &mut self,
        world: WorldKind,
        digest: Digest32,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.inner.put_cas_object(world, digest, bytes)
    }

    fn fsync_cas(&mut self, world: WorldKind, digest: Digest32) -> Result<(), LedgerRefusal> {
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
        self.inner.append_segment_bytes(world, cell, epoch, bytes)?;
        if self.pause.is_some() {
            self.segment_written_for_pause = true;
        }
        Ok(())
    }

    fn fsync_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<(), LedgerRefusal> {
        if self.pause == Some(A1StorePause::AfterSegmentWrite) && self.segment_written_for_pause {
            self.pause = None;
            return Err(LedgerRefusal::StoreIo {
                op: PAUSE_OP_SEGMENT_WRITE,
                detail: "paused after append_segment_bytes for a1 await boundary".to_owned(),
            });
        }
        self.inner.fsync_segment(world, cell, epoch)?;
        if self.pause == Some(A1StorePause::AfterFsyncSegment) && self.segment_written_for_pause {
            self.segment_fsynced_for_pause = true;
        }
        Ok(())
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
        if self.pause == Some(A1StorePause::AfterFsyncSegment) && self.segment_fsynced_for_pause {
            self.pause = None;
            return Err(LedgerRefusal::StoreIo {
                op: PAUSE_OP_FSYNC,
                detail: "paused after fsync_segment for a1 await boundary".to_owned(),
            });
        }
        self.inner.write_committed_head(world, head)
    }

    fn fsync_head(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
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

/// Minimal deterministic single-yield future introducing an explicit `LabRuntime` await boundary.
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

/// Shared execution telemetry observed by the host driver and writer task inside `LabRuntime`.
#[derive(Default)]
struct A1TaskTelemetry {
    entered_await: Option<usize>,
    traversed_points: Vec<EnumeratedAwaitPoint>,
    acked_seqs: Vec<u64>,
    in_flight_unacked_seq: Option<u64>,
    cancel_acknowledged: bool,
    guard_dropped: bool,
    fatal_error: Option<String>,
}

/// RAII custody writer lease guard ensuring zero leaked guards on either normal completion,
/// cooperative cancellation, or task panic unwinding.
struct CustodyWriterGuard {
    writer: Option<LedgerWriter>,
    store: Arc<Mutex<A1PhaseStore>>,
    telemetry: Arc<Mutex<A1TaskTelemetry>>,
    release_on_drop: bool,
}

impl Drop for CustodyWriterGuard {
    fn drop(&mut self) {
        if self.release_on_drop {
            if let Some(writer) = self.writer.take() {
                let mut store = self
                    .store
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let _ = writer.close(&mut *store);
            }
            self.telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .guard_dropped = true;
        }
    }
}

/// Install a process-wide panic hook filter once so intentional `a1` injected panics
/// (tagged with [`A1_INJECTED_PANIC_PREFIX`]) do not flood stderr during 1,000-seed batches,
/// while forwarding every non-injected panic verbatim to the previous hook.
fn install_injected_panic_stderr_filter() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let is_a1_injected = info
                .payload()
                .downcast_ref::<String>()
                .is_some_and(|s| s.starts_with(A1_INJECTED_PANIC_PREFIX))
                || info
                    .payload()
                    .downcast_ref::<&str>()
                    .is_some_and(|s| s.starts_with(A1_INJECTED_PANIC_PREFIX));
            if !is_a1_injected {
                prev(info);
            }
        }));
    });
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum A1RunMode {
    DryRun,
    CancelAt(usize),
    PanicAt(usize),
}

impl A1RunMode {
    const fn target_index(self) -> Option<usize> {
        match self {
            Self::DryRun => None,
            Self::CancelAt(idx) | Self::PanicAt(idx) => Some(idx),
        }
    }
}

/// Execute one await boundary `(event_seq, stage)` inside the `LabRuntime` writer task:
/// records traversal, yields once (suspending in `LabRuntime`), checks `Cx::checkpoint()`
/// for cooperative cancellation, and panics natively if `mode == PanicAt(index)`.
///
/// Returns `true` if the task should terminate cleanly due to cancellation.
async fn await_boundary(
    seed: u64,
    event_seq: u64,
    stage: A1AwaitPoint,
    mode: A1RunMode,
    telemetry: &Arc<Mutex<A1TaskTelemetry>>,
) -> bool {
    let point = EnumeratedAwaitPoint::canonical(event_seq, stage);
    let idx = point.index;
    {
        let mut t = telemetry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        t.entered_await = Some(idx);
        t.traversed_points.push(point);
    }

    YieldOnce::new().await;

    // Cooperative `asupersync` cancellation checkpoint (observed by `cancellation_protocol`
    // and `cancel_correctness` oracles on the next poll boundary).
    if let Some(cx) = Cx::current()
        && cx.checkpoint().is_err()
    {
        telemetry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .cancel_acknowledged = true;
        return true;
    }

    // Native task panic injection caught strictly by `asupersync`'s own `LabRuntime`
    // task wrapper (`Outcome::Panicked`) — ZERO user `catch_unwind` around `Cx` or runtime values!
    if mode == A1RunMode::PanicAt(idx) {
        std::panic::panic_any(format!(
            "{A1_INJECTED_PANIC_PREFIX}seed={seed}:await={idx}:seq={event_seq}:stage={}",
            stage.name()
        ));
    }

    false
}

/// Async custody-append pipeline driving real [`LedgerWriter`] through all 6 named await points
/// per event across the scripted `N = 64` custody sequence.
async fn run_custody_writer_task(
    seed: u64,
    requests: Vec<AppendRequest>,
    mode: A1RunMode,
    planted_bug: Option<A1PlantedBug>,
    store: Arc<Mutex<A1PhaseStore>>,
    telemetry: Arc<Mutex<A1TaskTelemetry>>,
) {
    let mut ledger_sink = NoopTraceSink;
    let opened = {
        let mut s = store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        LedgerWriter::open(&mut *s, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink)
    };
    let writer = match opened {
        Ok(w) => w,
        Err(e) => {
            telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .fatal_error = Some(format!("a1 LedgerWriter::open failed: {e}"));
            return;
        }
    };

    let mut guard = CustodyWriterGuard {
        writer: Some(writer),
        store: Arc::clone(&store),
        telemetry: Arc::clone(&telemetry),
        release_on_drop: planted_bug != Some(A1PlantedBug::LeakedGuard),
    };

    let target_index = mode.target_index();

    for (seq_usize, req) in requests.into_iter().enumerate() {
        let seq = seq_usize as u64;
        let target_stage_for_this_event = target_index.and_then(|ti| {
            if ti / A1_AWAIT_POINTS_PER_EVENT == seq_usize {
                A1AwaitPoint::from_ordinal(ti % A1_AWAIT_POINTS_PER_EVENT)
            } else {
                None
            }
        });

        telemetry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .in_flight_unacked_seq = Some(seq);

        // (1) obtain_cx: before touching CAS or segment storage for event `seq`.
        if await_boundary(seed, seq, A1AwaitPoint::ObtainCx, mode, &telemetry).await {
            return;
        }

        // (2) cas_put: stage and fsync CAS body object durably.
        let body_digest = compute_cas_digest(&req.body_bytes);
        {
            let mut s = store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Err(e) = s.put_cas_object(WorldKind::Sim, body_digest, &req.body_bytes)
                .and_then(|()| s.fsync_cas(WorldKind::Sim, body_digest))
            {
                telemetry
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .fatal_error = Some(format!("a1 cas_put seq={seq} failed: {e}"));
                return;
            }
        }
        if await_boundary(seed, seq, A1AwaitPoint::CasPut, mode, &telemetry).await {
            return;
        }

        // (3)-(5) segment_write -> fsync -> head_publish via real `LedgerWriter::append_with_prestored_body`.
        match target_stage_for_this_event {
            Some(A1AwaitPoint::SegmentWrite) => {
                // Arm store to write real FMT-LEDGER-1 segment frame bytes and pause pre-fsync.
                let append_res = {
                    let mut s = store
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    s.arm_pause(A1StorePause::AfterSegmentWrite);
                    let res = match guard.writer.as_mut() {
                        Some(w) => w.append_with_prestored_body(
                            &mut *s,
                            req,
                            body_digest,
                            &mut ledger_sink,
                        ),
                        None => Err(LedgerRefusal::StoreIo {
                            op: "a1_writer_missing",
                            detail: "writer missing from CustodyWriterGuard".to_owned(),
                        }),
                    };
                    s.clear_pause();
                    res
                };
                match append_res {
                    Err(LedgerRefusal::StoreIo { op, .. }) if op == PAUSE_OP_SEGMENT_WRITE => {}
                    other => {
                        telemetry
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .fatal_error = Some(format!(
                            "a1 expected segment_write pause at seq={seq}, got {other:?}"
                        ));
                        return;
                    }
                }
                if planted_bug == Some(A1PlantedBug::AckBeforePublish) {
                    // Planted bug: prematurely acknowledge before head publish!
                    telemetry
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .acked_seqs
                        .push(seq);
                }
                if await_boundary(seed, seq, A1AwaitPoint::SegmentWrite, mode, &telemetry).await {
                    return;
                }
                return;
            }
            Some(A1AwaitPoint::Fsync) => {
                // Arm store to write + fsync segment frame bytes and pause pre-head-publish.
                let append_res = {
                    let mut s = store
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    s.arm_pause(A1StorePause::AfterFsyncSegment);
                    let res = match guard.writer.as_mut() {
                        Some(w) => w.append_with_prestored_body(
                            &mut *s,
                            req,
                            body_digest,
                            &mut ledger_sink,
                        ),
                        None => Err(LedgerRefusal::StoreIo {
                            op: "a1_writer_missing",
                            detail: "writer missing from CustodyWriterGuard".to_owned(),
                        }),
                    };
                    s.clear_pause();
                    res
                };
                match append_res {
                    Err(LedgerRefusal::StoreIo { op, .. }) if op == PAUSE_OP_FSYNC => {}
                    other => {
                        telemetry
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .fatal_error = Some(format!(
                            "a1 expected fsync pause at seq={seq}, got {other:?}"
                        ));
                        return;
                    }
                }
                if await_boundary(seed, seq, A1AwaitPoint::SegmentWrite, mode, &telemetry).await {
                    return;
                }
                if planted_bug == Some(A1PlantedBug::AckBeforePublish) {
                    // Planted bug: prematurely acknowledge before head publish!
                    telemetry
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .acked_seqs
                        .push(seq);
                }
                if await_boundary(seed, seq, A1AwaitPoint::Fsync, mode, &telemetry).await {
                    return;
                }
                return;
            }
            _ => {
                // Full durable publish through real `LedgerWriter::append_with_prestored_body`.
                let append_res = {
                    let mut s = store
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    match guard.writer.as_mut() {
                        Some(w) => w.append_with_prestored_body(
                            &mut *s,
                            req,
                            body_digest,
                            &mut ledger_sink,
                        ),
                        None => Err(LedgerRefusal::StoreIo {
                            op: "a1_writer_missing",
                            detail: "writer missing from CustodyWriterGuard".to_owned(),
                        }),
                    }
                };
                if let Err(e) = append_res {
                    telemetry
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .fatal_error = Some(format!("a1 append seq={seq} failed: {e}"));
                    return;
                }

                if await_boundary(seed, seq, A1AwaitPoint::SegmentWrite, mode, &telemetry).await {
                    return;
                }
                if await_boundary(seed, seq, A1AwaitPoint::Fsync, mode, &telemetry).await {
                    return;
                }
                // (5) head_publish: CommittedHead is now durable on disk, NOT YET acked to caller!
                if await_boundary(seed, seq, A1AwaitPoint::HeadPublish, mode, &telemetry).await {
                    return;
                }

                // Caller acknowledgement recorded strictly AFTER durable head publish.
                {
                    let mut t = telemetry
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    t.acked_seqs.push(seq);
                    t.in_flight_unacked_seq = None;
                }

                // (6) ack: await boundary after durable publish + caller ack.
                if await_boundary(seed, seq, A1AwaitPoint::Ack, mode, &telemetry).await {
                    return;
                }
            }
        }
    }
}

// ============================================================================
// Core Runners: Dry-Run Enumeration, Single Injection, Seed & Batch Runners
// ============================================================================

/// Run the uninjected first dry run on `LabRuntime::new(LabConfig::new(seed))` to enumerate
/// every await point on the `N = 64` custody append path and verify clean recovery.
pub fn enumerate_a1_await_points(seed: u64) -> Result<A1EnumerationReport, LabHarnessError> {
    verify_fed_oracle_roster()?;
    let requests = build_scripted_custody_sequence(seed)?;
    let supersede_count = requests
        .iter()
        .filter(|r| r.kind == RecordKind::Supersede)
        .count();

    let mut lab = LabRuntime::new(
        LabConfig::new(seed).panic_on_cancellation_violation(false),
    );
    let root = lab.state.create_root_region(Budget::INFINITE);
    let authority = lab
        .state
        .create_child_region(root, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a1 dry-run create AuthorityRegion failed: {e:?}"),
            })
        })?;
    let custody_region = lab
        .state
        .create_child_region(authority, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a1 dry-run create LedgerWriter{{custody}} failed: {e:?}"),
            })
        })?;

    let store = Arc::new(Mutex::new(A1PhaseStore::new(seed)));
    let telemetry = Arc::new(Mutex::new(A1TaskTelemetry::default()));
    let (writer_task, _wh) = lab
        .state
        .create_task(
            custody_region,
            Budget::INFINITE,
            run_custody_writer_task(
                seed,
                requests,
                A1RunMode::DryRun,
                None,
                Arc::clone(&store),
                Arc::clone(&telemetry),
            ),
        )
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a1 dry-run create writer task failed: {e:?}"),
            })
        })?;
    lab.scheduler.lock().schedule(writer_task, 0);

    let report = lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;

    let mut rt_sink = crate::guards::NoopRuntimeTraceSink;
    close_lab_region_checked(
        &lab,
        custody_region,
        "LedgerWriter{custody}",
        report.quiescent,
        &mut rt_sink,
    )
    .map_err(LabHarnessError::Runtime)?;

    let tel = telemetry
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(ref err) = tel.fatal_error {
        return Err(LabHarnessError::Ledger(err.clone()));
    }
    let points = tel.traversed_points.clone();
    drop(tel);

    let mut ledger_sink = NoopTraceSink;
    let mut s = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    s.simulate_crash_restart();
    let rec = recover_cell(&mut *s, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink)
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    let ver = verify_cell(&mut *s, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink)
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    let head_digest = rec
        .recovered_head
        .map_or(Digest32::from_bytes([0u8; 32]), |h| h.digest);
    let trace_digest = compute_fdc_trace_digest(LabSuite::A1, seed, &lab, head_digest.as_bytes());

    let expected_records_u64 = A1_SCRIPTED_EVENT_COUNT as u64;
    if rec.record_count != expected_records_u64 || ver.record_count != expected_records_u64 {
        return Err(LabHarnessError::Ledger(format!(
            "a1 dry-run expected {A1_SCRIPTED_EVENT_COUNT} committed records, recovered {} verified {}",
            rec.record_count, ver.record_count
        )));
    }

    Ok(A1EnumerationReport {
        seed,
        points,
        committed_count: usize::try_from(rec.record_count).unwrap_or(A1_SCRIPTED_EVENT_COUNT),
        supersede_count,
        head_digest,
        trace_digest,
        quiescent: report.quiescent,
        oracles,
    })
}

/// Run a single `GATE-AS-RUN-01 (a1)` injection (`Cancel` or `Panic`) at exact await point
/// `target_index` (`0..384`), optionally enabling a planted negative fixture.
#[allow(clippy::too_many_lines)]
pub fn run_a1_single_injection(
    seed: u64,
    kind: A1InjectionKind,
    target_index: usize,
    planted_bug: Option<A1PlantedBug>,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<A1SingleRunReport, LabHarnessError> {
    verify_fed_oracle_roster()?;
    if target_index >= A1_TOTAL_AWAIT_POINTS {
        return Err(LabHarnessError::InvalidArgument(format!(
            "a1 target await index {target_index} >= total {A1_TOTAL_AWAIT_POINTS}"
        )));
    }
    if kind == A1InjectionKind::Panic {
        install_injected_panic_stderr_filter();
    }

    let target_seq = (target_index / A1_AWAIT_POINTS_PER_EVENT) as u64;
    let target_stage = A1AwaitPoint::from_ordinal(target_index % A1_AWAIT_POINTS_PER_EVENT)
        .ok_or_else(|| {
            LabHarnessError::InvalidArgument(format!("invalid await stage for {target_index}"))
        })?;
    let target_point = EnumeratedAwaitPoint::canonical(target_seq, target_stage);

    let requests = build_scripted_custody_sequence(seed)?;
    let expected_digests: Vec<Digest32> = requests
        .iter()
        .map(|r| compute_cas_digest(&r.body_bytes))
        .collect();
    let expected_kinds: Vec<RecordKind> = requests.iter().map(|r| r.kind).collect();
    let expected_deps: Vec<Vec<(CellId, u64)>> = requests.iter().map(|r| r.deps.clone()).collect();
    let duplicate_retry_req = requests[target_seq as usize].clone();

    let mode = match kind {
        A1InjectionKind::Cancel => A1RunMode::CancelAt(target_index),
        A1InjectionKind::Panic => A1RunMode::PanicAt(target_index),
    };

    let mut lab = LabRuntime::new(
        LabConfig::new(seed).panic_on_cancellation_violation(false),
    );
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

    let store = Arc::new(Mutex::new(A1PhaseStore::new(seed)));
    let telemetry = Arc::new(Mutex::new(A1TaskTelemetry::default()));

    let (writer_task, mut writer_handle) = lab
        .state
        .create_task(
            custody_region,
            Budget::INFINITE,
            run_custody_writer_task(
                seed,
                requests,
                mode,
                planted_bug,
                Arc::clone(&store),
                Arc::clone(&telemetry),
            ),
        )
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a1 create writer task failed: {e:?}"),
            })
        })?;
    lab.scheduler.lock().schedule(writer_task, 0);

    // Planted bug `leaked-guard`: spawn a child guard task inside `custody_region` that ignores
    // cancellation and never drains, preventing quiescence and tripping `task_leak` + `518`.
    if planted_bug == Some(A1PlantedBug::LeakedGuard) {
        let (leak_task, _lh) = lab
            .state
            .create_task(custody_region, Budget::INFINITE, async {
                YieldOnce::new().await;
                std::future::pending::<()>().await;
            })
            .map_err(|e| {
                LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("a1 create leaked-guard task failed: {e:?}"),
                })
            })?;
        lab.scheduler.lock().schedule(leak_task, 0);
    }

    // Drive `LabRuntime` deterministically up to the exact target cancellation await boundary.
    let mut cancel_dispatched = false;
    if kind == A1InjectionKind::Cancel {
        let mut seek_steps = 0usize;
        while !lab.is_quiescent() && seek_steps < MAX_CANCEL_SEEK_STEPS {
            lab.step_for_test();
            seek_steps = seek_steps.saturating_add(1);
            let at_target = telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .entered_await
                == Some(target_index);
            if at_target {
                let reason = CancelReason::user("a1-cancel-at-await");
                let effects = lab.state.cancel_request(custody_region, &reason, None);
                let (targets, wake_effects) = effects.into_parts();
                {
                    let mut scheduler = lab.scheduler.lock();
                    for (tid, prio) in targets {
                        scheduler.schedule_cancel(tid, prio);
                    }
                }
                wake_effects.dispatch();
                cancel_dispatched = true;
                break;
            }
        }
    }

    let report = lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;

    // Observe exact terminal outcome via `TaskHandle::try_join()` (`JoinError::Cancelled`
    // or `JoinError::Panicked`), which remains available after `LabRuntime` reaps completed tasks.
    let writer_join = writer_handle.try_join();
    let tel_snapshot = {
        let t = telemetry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            t.acked_seqs.clone(),
            t.in_flight_unacked_seq,
            t.cancel_acknowledged,
            t.guard_dropped,
            t.fatal_error.clone(),
        )
    };
    let (acked_seqs, in_flight_unacked_seq, cancel_acknowledged, guard_dropped, fatal_error) =
        tel_snapshot;

    if let Some(err) = fatal_error {
        return Err(LabHarnessError::Ledger(err));
    }

    let injection_observed = match kind {
        A1InjectionKind::Cancel => {
            cancel_dispatched
                && cancel_acknowledged
                && matches!(writer_join, Err(JoinError::Cancelled(_)))
        }
        A1InjectionKind::Panic => matches!(
            writer_join,
            Err(JoinError::Panicked(ref p))
                if p.message().starts_with(A1_INJECTED_PANIC_PREFIX)
        ),
    };

    // Assertion 4 (`INV-CX-6`): require `is_quiescent()` AND drain via `close_lab_region_checked` (`518`).
    let close_res = close_lab_region_checked(
        &lab,
        custody_region,
        "LedgerWriter{custody}",
        report.quiescent,
        sink,
    );
    let close_receipt_ok = close_res.is_ok();

    let mut assertion_failures = Vec::new();
    if !injection_observed {
        assertion_failures.push(A1AssertionFailure {
            assertion: 4,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} await={} ({}): injected {} did not produce expected terminal outcome (join={writer_join:?})",
                target_point.index,
                target_point.name,
                kind.as_str()
            ),
        });
    }
    if let Err(refusal) = close_res {
        assertion_failures.push(A1AssertionFailure {
            assertion: 4,
            refusal_code: refusal.code(),
            exit_code: refusal.exit_code(),
            detail: format!(
                "seed={seed} await={} ({}): {refusal}",
                target_point.index, target_point.name
            ),
        });
    }
    if !guard_dropped {
        assertion_failures.push(A1AssertionFailure {
            assertion: 4,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} await={} ({}): CustodyWriterGuard leaked (Drop did not run)",
                target_point.index, target_point.name
            ),
        });
    }

    // Drop the writer region's LabRuntime BEFORE restart recovery on the Store, capturing trace digest first.
    let mut extra_digest_preimage = Vec::with_capacity(64);
    extra_digest_preimage.extend_from_slice(kind.as_str().as_bytes());
    extra_digest_preimage.push(0);
    extra_digest_preimage.extend_from_slice(&(target_index as u64).to_le_bytes());
    extra_digest_preimage.push(u8::from(injection_observed));
    extra_digest_preimage.push(u8::from(close_receipt_ok));
    if let Some(bug) = planted_bug {
        extra_digest_preimage.extend_from_slice(bug.as_str().as_bytes());
    }
    let lab_digest = compute_fdc_trace_digest(LabSuite::A1, seed, &lab, &extra_digest_preimage);
    drop(lab);

    // Simulate process restart on Store, recover and verify the custody cell.
    let mut ledger_sink = NoopTraceSink;
    let mut store_guard = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    store_guard.simulate_crash_restart();

    let recovery = recover_cell(
        &mut *store_guard,
        WorldKind::Sim,
        CellId::Custody,
        0,
        &mut ledger_sink,
    );

    // Planted bug `double-append`: buggy retry client naively re-appends the interrupted
    // event after recovery without deduping an already-committed unacknowledged record.
    if planted_bug == Some(A1PlantedBug::DoubleAppend) && recovery.is_ok() {
        let mut retry_writer = LedgerWriter::open(
            &mut *store_guard,
            WorldKind::Sim,
            CellId::Custody,
            0,
            &mut ledger_sink,
        )
        .map_err(|e| LabHarnessError::Ledger(format!("double-append open failed: {e}")))?;
        let mut dup_req = duplicate_retry_req;
        dup_req.expected_seq = None;
        retry_writer
            .append(&mut *store_guard, dup_req, &mut ledger_sink)
            .map_err(|e| LabHarnessError::Ledger(format!("double-append write failed: {e}")))?;
        let _ = retry_writer.close(&mut *store_guard);
    }

    let (recovered_seq, recovered_count, abandoned_tail_bytes) = match recovery {
        Ok(rec_report) => {
            let verify_res = verify_cell(
                &mut *store_guard,
                WorldKind::Sim,
                CellId::Custody,
                0,
                &mut ledger_sink,
            );
            let records_res = LedgerReader::new(WorldKind::Sim).read_committed_records(
                &mut *store_guard,
                CellId::Custody,
                &mut ledger_sink,
            );

            match (verify_res, records_res) {
                (Ok(ver), Ok(records)) => {
                    let count = records.len();
                    let head_seq = ver.head.map(|h| h.seq);

                    // Assertion 1: recovered chain is prefix-closed (exact prefix of intended N=64 sequence).
                    if ver.record_count != count as u64 || count > A1_SCRIPTED_EVENT_COUNT {
                        assertion_failures.push(A1AssertionFailure {
                            assertion: 1,
                            refusal_code: 235,
                            exit_code: 8,
                            detail: format!(
                                "seed={seed} await={} ({}): recovered count mismatch (verify={}, reader={count})",
                                target_point.index, target_point.name, ver.record_count
                            ),
                        });
                    }
                    let mut seen_bodies = BTreeSet::new();
                    let mut prev_digest = fdcare_ledger::ledger::GENESIS_PREV;
                    for (idx, r) in records.iter().enumerate() {
                        if r.seq != idx as u64 {
                            assertion_failures.push(A1AssertionFailure {
                                assertion: 1,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} await={} ({}): non-contiguous seq {} at index {idx}",
                                    target_point.index, target_point.name, r.seq
                                ),
                            });
                        }
                        if r.prev != prev_digest {
                            assertion_failures.push(A1AssertionFailure {
                                assertion: 1,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} await={} ({}): broken prev hash link at seq {}",
                                    target_point.index, target_point.name, r.seq
                                ),
                            });
                        }
                        if idx < A1_SCRIPTED_EVENT_COUNT
                            && (r.body != expected_digests[idx]
                                || r.kind != expected_kinds[idx]
                                || r.deps != expected_deps[idx])
                        {
                            assertion_failures.push(A1AssertionFailure {
                                assertion: 1,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} await={} ({}): record seq={idx} diverged from intended custody prefix",
                                    target_point.index, target_point.name
                                ),
                            });
                        }
                        // Assertion 2 (duplicate half): no custody event body duplicated.
                        if !seen_bodies.insert(r.body) {
                            assertion_failures.push(A1AssertionFailure {
                                assertion: 2,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} await={} ({}): duplicate custody event body at seq {}",
                                    target_point.index, target_point.name, r.seq
                                ),
                            });
                        }
                        if let Ok(rec_bytes) = r.to_canonical_bytes() {
                            prev_digest = fdcare_ledger::ledger::record_bytes_digest(&rec_bytes);
                        }
                    }

                    // Assertion 2 (lost-ack half): no event lost that was acknowledged to the caller.
                    for &acked in &acked_seqs {
                        let present = records
                            .get(acked as usize)
                            .is_some_and(|r| r.seq == acked && r.body == expected_digests[acked as usize]);
                        if !present {
                            assertion_failures.push(A1AssertionFailure {
                                assertion: 2,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} await={} ({}): acknowledged custody event seq={acked} was lost on recovery (recovered_count={count})",
                                    target_point.index, target_point.name
                                ),
                            });
                        }
                    }

                    // Assertion 3: an unacknowledged in-flight event appears at most once (0 or 1).
                    if let Some(in_flight) = in_flight_unacked_seq {
                        let target_body = expected_digests[in_flight as usize];
                        let occurrences = records.iter().filter(|r| r.body == target_body).count();
                        if occurrences > 1 {
                            assertion_failures.push(A1AssertionFailure {
                                assertion: 3,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} await={} ({}): unacknowledged in-flight seq={in_flight} appeared {occurrences} times (> 1)",
                                    target_point.index, target_point.name
                                ),
                            });
                        }
                        // Also check exact stage durability contract when no bug is planted:
                        // pre-head-publish stages MUST NOT have published `in_flight`;
                        // `head_publish` MUST have published `in_flight` exactly once.
                        if planted_bug.is_none() {
                            let expected_occ = match target_stage {
                                A1AwaitPoint::ObtainCx
                                | A1AwaitPoint::CasPut
                                | A1AwaitPoint::SegmentWrite
                                | A1AwaitPoint::Fsync => 0,
                                A1AwaitPoint::HeadPublish | A1AwaitPoint::Ack => 1,
                            };
                            if occurrences != expected_occ {
                                assertion_failures.push(A1AssertionFailure {
                                    assertion: 3,
                                    refusal_code: 235,
                                    exit_code: 8,
                                    detail: format!(
                                        "seed={seed} await={} ({}): expected {expected_occ} occurrence(s) of seq={in_flight}, found {occurrences}",
                                        target_point.index, target_point.name
                                    ),
                                });
                            }
                        }
                    }

                    (head_seq, count, rec_report.abandoned_tail_bytes)
                }
                (Err(e), _) | (_, Err(e)) => {
                    assertion_failures.push(A1AssertionFailure {
                        assertion: 1,
                        refusal_code: 235,
                        exit_code: 8,
                        detail: format!(
                            "seed={seed} await={} ({}): post-recovery verification failed: {e}",
                            target_point.index, target_point.name
                        ),
                    });
                    (None, 0, rec_report.abandoned_tail_bytes)
                }
            }
        }
        Err(e) => {
            assertion_failures.push(A1AssertionFailure {
                assertion: 1,
                refusal_code: 235,
                exit_code: 8,
                detail: format!(
                    "seed={seed} await={} ({}): recover_cell failed: {e}",
                    target_point.index, target_point.name
                ),
            });
            (None, 0, 0)
        }
    };

    // Assertion 6: all 12 fed oracles (`E110`) clean.
    for oracle in &oracles {
        if !oracle.ok {
            assertion_failures.push(A1AssertionFailure {
                assertion: 6,
                refusal_code: 518,
                exit_code: 6,
                detail: format!(
                    "seed={seed} await={} ({}): fed oracle '{}' failed: {}",
                    target_point.index,
                    target_point.name,
                    oracle.name,
                    oracle.violation.as_deref().unwrap_or("violation")
                ),
            });
        }
    }

    let all_oracles_ok = oracles.iter().all(|o| o.ok);
    let passed = report.quiescent
        && close_receipt_ok
        && injection_observed
        && all_oracles_ok
        && assertion_failures.is_empty();

    let mut digest_preimage = Vec::with_capacity(96);
    digest_preimage.extend_from_slice(b"FDCARE-LAB-A1-SINGLE-V1\0");
    digest_preimage.extend_from_slice(PINNED_ASUPERSYNC_VERSION.as_bytes());
    digest_preimage.push(0);
    digest_preimage.extend_from_slice(lab_digest.as_bytes());
    digest_preimage.extend_from_slice(&(recovered_count as u64).to_le_bytes());
    digest_preimage.extend_from_slice(&recovered_seq.unwrap_or(u64::MAX).to_le_bytes());
    digest_preimage.extend_from_slice(&(abandoned_tail_bytes as u64).to_le_bytes());
    let trace_digest = Digest32::blake3(&digest_preimage);

    let replay_cmd = match planted_bug {
        Some(bug) => format!(
            "xtask lab-run --suite a1 --seed {seed} # planted={} kind={} await={} ({})",
            bug.as_str(),
            kind.as_str(),
            target_point.index,
            target_point.name
        ),
        None => format!("xtask lab-run --suite a1 --seed {seed}"),
    };

    let first_refusal = assertion_failures.first().map(|f| (f.refusal_code, f.exit_code));
    sink.emit(RuntimeTraceEvent {
        event: if passed {
            "lab_a1_injection_passed"
        } else {
            "lab_a1_injection_failed"
        },
        component: "fdcare-runtime::lab_a1",
        id: format!(
            "a1:seed={seed}:{}:await={}:{}",
            kind.as_str(),
            target_point.index,
            target_point.name
        ),
        digest: Some(trace_digest),
        refusal_code: first_refusal.map(|(c, _)| c),
        exit_code: first_refusal.map(|(_, e)| e),
        detail: format!(
            "recovered_count={recovered_count} acked={} abandoned_tail={} quiescent={} failures={}",
            acked_seqs.len(),
            abandoned_tail_bytes,
            report.quiescent,
            assertion_failures.len()
        ),
    });

    Ok(A1SingleRunReport {
        seed,
        kind,
        target_point,
        planted_bug,
        acked_seqs,
        in_flight_unacked_seq,
        recovered_seq,
        recovered_count,
        abandoned_tail_bytes,
        quiescent: report.quiescent,
        close_receipt_ok,
        injection_observed,
        oracles,
        assertion_failures,
        trace_digest,
        replay_cmd,
        passed,
    })
}

/// Run the full `GATE-AS-RUN-01 (a1)` seed protocol: maps `seed` -> `(cancel k, panic j)`
/// and executes cancellation at `k` and injected panic at `j` in separate `LabRuntime` runs.
pub fn run_a1_seed(
    seed: u64,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<A1SeedReport, LabHarnessError> {
    verify_fed_oracle_roster()?;
    let points = golden_a1_await_points();
    let plan = seed_to_injection_plan(seed, &points)?;

    let cancel_run = run_a1_single_injection(seed, A1InjectionKind::Cancel, plan.cancel_index, None, sink)?;
    let panic_run = run_a1_single_injection(seed, A1InjectionKind::Panic, plan.panic_index, None, sink)?;

    let mut combined_oracles = Vec::with_capacity(FED_ORACLE_NAMES.len());
    for (c, p) in cancel_run.oracles.iter().zip(panic_run.oracles.iter()) {
        let ok = c.ok && p.ok;
        let violation = match (&c.violation, &p.violation) {
            (Some(cv), Some(pv)) => Some(format!("cancel: {cv}; panic: {pv}")),
            (Some(cv), None) => Some(format!("cancel: {cv}")),
            (None, Some(pv)) => Some(format!("panic: {pv}")),
            (None, None) => None,
        };
        combined_oracles.push(OracleVerdict {
            name: c.name,
            ok,
            violation,
        });
    }

    let mut combined_preimage = Vec::with_capacity(128);
    combined_preimage.extend_from_slice(b"FDCARE-LAB-A1-SEED-V1\0");
    combined_preimage.extend_from_slice(&seed.to_le_bytes());
    combined_preimage.extend_from_slice(&(plan.cancel_index as u64).to_le_bytes());
    combined_preimage.extend_from_slice(cancel_run.trace_digest.as_bytes());
    combined_preimage.extend_from_slice(&(plan.panic_index as u64).to_le_bytes());
    combined_preimage.extend_from_slice(panic_run.trace_digest.as_bytes());
    let combined_trace_digest = Digest32::blake3(&combined_preimage);

    let passed = cancel_run.passed && panic_run.passed;
    let replay_cmd = format!("xtask lab-run --suite a1 --seed {seed}");
    let failure_reason = if passed {
        None
    } else {
        let mut parts = Vec::new();
        if !cancel_run.passed {
            let msg = cancel_run
                .assertion_failures
                .first()
                .map_or("cancel run failed", |f| f.detail.as_str());
            parts.push(format!("cancel@{}: {msg}", plan.cancel_point.name));
        }
        if !panic_run.passed {
            let msg = panic_run
                .assertion_failures
                .first()
                .map_or("panic run failed", |f| f.detail.as_str());
            parts.push(format!("panic@{}: {msg}", plan.panic_point.name));
        }
        Some(format!(
            "a1 failed at seed {seed} ({}); replay: {replay_cmd}",
            parts.join("; ")
        ))
    };

    Ok(A1SeedReport {
        seed,
        plan,
        cancel_run,
        panic_run,
        combined_oracles,
        combined_trace_digest,
        passed,
        failure_reason,
        replay_cmd,
    })
}

/// Run one of the three planted negative fixtures (`ack-before-publish`, `leaked-guard`,
/// `double-append`) for `seed` at its exact sensitive await point, proving the harness
/// catches the bug and emits the failing seed + replay command.
pub fn run_a1_seed_with_planted_bug(
    seed: u64,
    bug: A1PlantedBug,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<A1SingleRunReport, LabHarnessError> {
    let points = golden_a1_await_points();
    let plan = seed_to_injection_plan(seed, &points)?;
    let event_seq = plan.cancel_point.event_seq;
    let target_index = match bug {
        // Trigger cancel right after fsync (pre-head-publish) so the early ack is lost on restart.
        A1PlantedBug::AckBeforePublish => {
            EnumeratedAwaitPoint::canonical(event_seq, A1AwaitPoint::Fsync).index
        }
        // Any await point leaks the child guard task and fails quiescence / `518`.
        A1PlantedBug::LeakedGuard => plan.cancel_index,
        // Trigger cancel at head_publish (durable on disk, unacked) so naive retry double-appends.
        A1PlantedBug::DoubleAppend => {
            EnumeratedAwaitPoint::canonical(event_seq, A1AwaitPoint::HeadPublish).index
        }
    };
    run_a1_single_injection(seed, A1InjectionKind::Cancel, target_index, Some(bug), sink)
}

/// Run `GATE-AS-RUN-01 (a1)` across an inclusive seed range (`seed_start..=seed_end_inclusive`),
/// tracking per-stage coverage and distinct await points hit with cancel and panic.
pub fn run_a1_batch(
    seed_start: u64,
    seed_end_inclusive: u64,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<A1BatchReport, LabHarnessError> {
    if seed_start > seed_end_inclusive {
        return Err(LabHarnessError::InvalidArgument(format!(
            "seed_start {seed_start} > seed_end_inclusive {seed_end_inclusive}"
        )));
    }
    verify_fed_oracle_roster()?;

    let total_seeds = usize::try_from(seed_end_inclusive - seed_start + 1).map_err(|_| {
        LabHarnessError::InvalidArgument("seed range exceeds usize capacity".to_owned())
    })?;
    let mut reports = Vec::with_capacity(total_seeds);
    let mut passed_seeds = 0usize;
    let mut failed_seeds = 0usize;
    let mut cancel_stage_counts = [0usize; A1_AWAIT_POINTS_PER_EVENT];
    let mut panic_stage_counts = [0usize; A1_AWAIT_POINTS_PER_EVENT];
    let mut distinct_cancel = BTreeSet::new();
    let mut distinct_panic = BTreeSet::new();

    let mut digest_preimage = Vec::with_capacity(64 + total_seeds * 40);
    digest_preimage.extend_from_slice(b"FDCARE-LAB-A1-BATCH-V1\0");
    digest_preimage.extend_from_slice(&seed_start.to_le_bytes());
    digest_preimage.extend_from_slice(&seed_end_inclusive.to_le_bytes());

    for seed in seed_start..=seed_end_inclusive {
        let rep = run_a1_seed(seed, sink)?;
        if rep.passed {
            passed_seeds = passed_seeds.saturating_add(1);
        } else {
            failed_seeds = failed_seeds.saturating_add(1);
        }
        cancel_stage_counts[rep.plan.cancel_point.stage.ordinal()] += 1;
        panic_stage_counts[rep.plan.panic_point.stage.ordinal()] += 1;
        distinct_cancel.insert(rep.plan.cancel_index);
        distinct_panic.insert(rep.plan.panic_index);

        digest_preimage.extend_from_slice(&seed.to_le_bytes());
        digest_preimage.extend_from_slice(rep.combined_trace_digest.as_bytes());
        reports.push(rep);
    }

    let batch_digest = Digest32::blake3(&digest_preimage);

    Ok(A1BatchReport {
        seed_start,
        seed_end_inclusive,
        total_seeds,
        passed_seeds,
        failed_seeds,
        cancel_stage_counts,
        panic_stage_counts,
        distinct_cancel_points_hit: distinct_cancel.len(),
        distinct_panic_points_hit: distinct_panic.len(),
        batch_digest,
        reports,
    })
}

/// Assertion 5 static source audit: verify that executable code in `crates/fdcare-runtime/src/lab_a1.rs`
/// and `crates/fdcare-runtime/src/lab.rs` NEVER invokes `catch_unwind` around `Cx` or any
/// `asupersync` value (panics are caught strictly inside `asupersync`'s own runtime boundary).
pub fn verify_no_catch_unwind_around_asupersync(repo_root: &Path) -> Result<(), LabHarnessError> {
    for rel_src in ["src/lab_a1.rs", "src/lab.rs", "lab/main.rs"] {
        let path = repo_root
            .join("crates")
            .join("fdcare-runtime")
            .join(rel_src);
        let raw = std::fs::read_to_string(&path).map_err(|e| LabHarnessError::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
        let code_only = strip_comments_and_strings(&raw);
        if code_only.contains("catch_unwind(")
            || code_only.contains("catch_unwind::<")
            || code_only.contains("::catch_unwind")
            || code_only.contains("CatchUnwind")
        {
            return Err(LabHarnessError::Allowlist(format!(
                "Assertion 5 violated: '{rel_src}' invokes catch_unwind in executable code"
            )));
        }
    }
    Ok(())
}

// ============================================================================
// JSON Helpers (zero serde, deterministic, zero PII)
// ============================================================================

pub(crate) fn push_point_json(out: &mut String, point: &EnumeratedAwaitPoint) {
    out.push_str("{\"index\":");
    out.push_str(&point.index.to_string());
    out.push_str(",\"event_seq\":");
    out.push_str(&point.event_seq.to_string());
    out.push_str(",\"stage\":\"");
    out.push_str(point.stage.name());
    out.push_str("\",\"name\":\"");
    push_json_escaped(out, &point.name);
    out.push_str("\"}");
}

pub(crate) fn push_oracles_json(out: &mut String, oracles: &[OracleVerdict]) {
    out.push('[');
    for (i, o) in oracles.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"name\":\"");
        push_json_escaped(out, o.name);
        out.push_str("\",\"ok\":");
        out.push_str(if o.ok { "true" } else { "false" });
        if let Some(ref v) = o.violation {
            out.push_str(",\"violation\":\"");
            push_json_escaped(out, v);
            out.push('"');
        }
        out.push('}');
    }
    out.push(']');
}

fn push_stage_counts_json(out: &mut String, counts: &[usize; A1_AWAIT_POINTS_PER_EVENT]) {
    out.push('{');
    for (i, stage) in A1AwaitPoint::ALL.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(stage.name());
        out.push_str("\":");
        out.push_str(&counts[i].to_string());
    }
    out.push('}');
}

// ============================================================================
// Unit Tests (`unit:fdcare-runtime::lab_a1`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::VecRuntimeTraceSink;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .to_path_buf()
    }

    #[test]
    fn await_point_enumeration_is_stable_and_matches_golden_list() {
        let golden = golden_a1_await_points();
        assert_eq!(golden.len(), A1_TOTAL_AWAIT_POINTS);
        assert_eq!(golden.len(), 384);

        let dry0 = enumerate_a1_await_points(0).expect("dry run seed 0");
        let dry42 = enumerate_a1_await_points(42).expect("dry run seed 42");

        assert!(dry0.quiescent);
        assert!(dry42.quiescent);
        assert_eq!(dry0.committed_count, A1_SCRIPTED_EVENT_COUNT);
        assert_eq!(dry42.committed_count, A1_SCRIPTED_EVENT_COUNT);
        assert_eq!(dry0.supersede_count, 8, "scripted sequence must include Supersede records");
        assert_eq!(dry0.oracles.len(), 12);
        assert!(dry0.oracles.iter().all(|o| o.ok));

        // Golden stability: enumerated await points are byte-for-byte identical to golden list
        // and independent of seed.
        assert_eq!(dry0.points, golden);
        assert_eq!(dry42.points, golden);

        // Verify exact ordered stage names on event 0 and final event 63.
        let first_six: Vec<&str> = dry0.points[0..6].iter().map(|p| p.stage.name()).collect();
        assert_eq!(first_six.as_slice(), A1_AWAIT_POINT_NAMES.as_slice());
        assert_eq!(dry0.points[0].name, "e00:obtain_cx");
        assert_eq!(dry0.points[5].name, "e00:ack");
        assert_eq!(dry0.points[383].name, "e63:ack");
    }

    #[test]
    fn seed_mapping_is_deterministic_distinct_and_covers_all_384_points_across_0_to_999() {
        let golden = golden_a1_await_points();
        let mut cancel_hits = BTreeSet::new();
        let mut panic_hits = BTreeSet::new();

        for seed in 0..=999_u64 {
            let p1 = seed_to_injection_plan(seed, &golden).expect("plan 1");
            let p2 = seed_to_injection_plan(seed, &golden).expect("plan 2");
            assert_eq!(p1, p2, "seed {seed} plan must be deterministic");
            assert_ne!(
                p1.cancel_index, p1.panic_index,
                "seed {seed} cancel and panic indices must be distinct"
            );
            cancel_hits.insert(p1.cancel_index);
            panic_hits.insert(p1.panic_index);
        }

        assert_eq!(
            cancel_hits.len(),
            A1_TOTAL_AWAIT_POINTS,
            "seeds 0..=999 must hit every one of the 384 await points with cancel"
        );
        assert_eq!(
            panic_hits.len(),
            A1_TOTAL_AWAIT_POINTS,
            "seeds 0..=999 must hit every one of the 384 await points with panic"
        );
    }

    #[test]
    fn every_named_await_stage_passes_both_cancel_and_panic_with_exact_recovery() {
        let mut sink = VecRuntimeTraceSink::new();
        // Exercise event seq=7 (a `RecordKind::Supersede` event with multi-deps!) across all
        // 6 named await stages with BOTH cancel and panic.
        let target_seq = 7_u64;
        for stage in A1AwaitPoint::ALL {
            let idx = EnumeratedAwaitPoint::canonical(target_seq, stage).index;
            for kind in [A1InjectionKind::Cancel, A1InjectionKind::Panic] {
                let rep = run_a1_single_injection(19, kind, idx, None, &mut sink)
                    .expect("injection run must execute");
                assert!(
                    rep.passed,
                    "stage={} kind={} failed: {:?} (replay: {})",
                    stage.name(),
                    kind.as_str(),
                    rep.assertion_failures,
                    rep.replay_cmd
                );
                assert!(rep.quiescent);
                assert!(rep.close_receipt_ok);
                assert!(rep.injection_observed);
                assert_eq!(rep.oracles.len(), 12);
                assert!(rep.oracles.iter().all(|o| o.ok));

                match stage {
                    A1AwaitPoint::ObtainCx | A1AwaitPoint::CasPut => {
                        assert_eq!(rep.recovered_count, target_seq as usize);
                        assert_eq!(rep.abandoned_tail_bytes, 0);
                    }
                    A1AwaitPoint::SegmentWrite | A1AwaitPoint::Fsync => {
                        assert_eq!(rep.recovered_count, target_seq as usize);
                        assert!(
                            rep.abandoned_tail_bytes > 0,
                            "stage={} kind={} must exercise real uncommitted tail abandonment",
                            stage.name(),
                            kind.as_str()
                        );
                    }
                    A1AwaitPoint::HeadPublish => {
                        // Durably published before ack -> recovered once even though unacked!
                        assert_eq!(rep.recovered_count, (target_seq + 1) as usize);
                        assert_eq!(rep.acked_seqs.len(), target_seq as usize);
                        assert_eq!(rep.in_flight_unacked_seq, Some(target_seq));
                    }
                    A1AwaitPoint::Ack => {
                        assert_eq!(rep.recovered_count, (target_seq + 1) as usize);
                        assert_eq!(rep.acked_seqs.len(), (target_seq + 1) as usize);
                    }
                }
            }
        }
    }

    #[test]
    fn planted_bug_ack_before_publish_fails_assertion_2_with_refusal_235_and_replay() {
        let mut sink = VecRuntimeTraceSink::new();
        let rep = run_a1_seed_with_planted_bug(23, A1PlantedBug::AckBeforePublish, &mut sink)
            .expect("planted ack-before-publish runs cleanly");
        assert!(!rep.passed, "ack-before-publish MUST fail a1");
        assert!(
            rep.assertion_failures
                .iter()
                .any(|f| f.assertion == 2 && f.refusal_code == 235),
            "expected Assertion 2 refusal 235 (lost acknowledged event), got {:?}",
            rep.assertion_failures
        );
        assert!(
            rep.replay_cmd.contains("--seed 23")
                && rep.replay_cmd.contains("ack-before-publish"),
            "replay command must report failing seed and planted fixture: {}",
            rep.replay_cmd
        );
    }

    #[test]
    fn planted_bug_leaked_guard_fails_assertion_4_with_refusal_518_and_oracles() {
        let mut sink = VecRuntimeTraceSink::new();
        let rep = run_a1_seed_with_planted_bug(29, A1PlantedBug::LeakedGuard, &mut sink)
            .expect("planted leaked-guard runs cleanly");
        assert!(!rep.passed, "leaked-guard MUST fail a1");
        assert!(!rep.quiescent, "leaked-guard must prevent quiescence");
        assert!(!rep.close_receipt_ok, "INV-CX-6 close check must fail");
        assert!(
            rep.assertion_failures
                .iter()
                .any(|f| f.assertion == 4 && f.refusal_code == 518),
            "expected Assertion 4 refusal 518 (CloseWithoutQuiescence), got {:?}",
            rep.assertion_failures
        );
        let failed_oracles = rep.failed_oracle_names();
        assert!(
            failed_oracles.contains(&"task_leak") && failed_oracles.contains(&"quiescence"),
            "expected task_leak and quiescence failures, got {failed_oracles:?}"
        );
        assert!(
            rep.replay_cmd.contains("--seed 29") && rep.replay_cmd.contains("leaked-guard"),
            "replay command must report failing seed and planted fixture: {}",
            rep.replay_cmd
        );
    }

    #[test]
    fn planted_bug_double_append_fails_assertions_2_and_3_with_refusal_235_and_replay() {
        let mut sink = VecRuntimeTraceSink::new();
        let rep = run_a1_seed_with_planted_bug(31, A1PlantedBug::DoubleAppend, &mut sink)
            .expect("planted double-append runs cleanly");
        assert!(!rep.passed, "double-append MUST fail a1");
        assert!(
            rep.assertion_failures
                .iter()
                .any(|f| f.assertion == 2 && f.refusal_code == 235),
            "expected Assertion 2 refusal 235 (duplicate event), got {:?}",
            rep.assertion_failures
        );
        assert!(
            rep.assertion_failures
                .iter()
                .any(|f| f.assertion == 3 && f.refusal_code == 235),
            "expected Assertion 3 refusal 235 (in-flight event appeared > 1), got {:?}",
            rep.assertion_failures
        );
        assert!(
            rep.replay_cmd.contains("--seed 31") && rep.replay_cmd.contains("double-append"),
            "replay command must report failing seed and planted fixture: {}",
            rep.replay_cmd
        );
    }

    #[test]
    fn assertion_5_no_catch_unwind_in_lab_harness_sources() {
        verify_no_catch_unwind_around_asupersync(&repo_root())
            .expect("Assertion 5: lab_a1/lab sources must never call catch_unwind");
    }

    #[test]
    fn per_seed_a1_report_is_repeatable_and_serializes_required_jsonl_fields() {
        let mut sink = VecRuntimeTraceSink::new();
        let r1 = run_a1_seed(11, &mut sink).expect("a1 seed 11 run 1");
        let r2 = run_a1_seed(11, &mut sink).expect("a1 seed 11 run 2");
        assert!(r1.passed, "seed 11 failed: {:?}", r1.failure_reason);
        assert_eq!(r1.combined_trace_digest, r2.combined_trace_digest);
        let line = r1.to_jsonl();
        for required in [
            "\"seed\":11",
            "\"cancel_point\":",
            "\"panic_point\":",
            "\"recovered_seq\":",
            "\"oracle_verdicts\":",
            "\"replay_cmd\":\"xtask lab-run --suite a1 --seed 11\"",
        ] {
            assert!(
                line.contains(required),
                "lab-a1 JSONL missing required field {required}: {line}"
            );
        }
    }
}
