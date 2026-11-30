//! `GATE-AS-RUN-01 (a2)`: deterministic seeded process kills against a fault-injecting
//! [`Store`] (`torn_write`, `fsync_error`, `enospc`) across 1,000 Philox4x32-10-seeded byte
//! offsets spanning `N = 64` custody events (`BD-015`, plan §29.1, §29.6, §29.9, §34.3).
//!
//! # Why This Harness Exists
//!
//! `asupersync`'s built-in lab crash faults model network partitions/reboots rather than torn
//! writes, failed `fsync` barriers, or `ENOSPC` (plan §29.1). Suite `(a2)` therefore pairs
//! ungated `asupersync::lab::LabRuntime::new(LabConfig::new(seed))` task/region kills (zero
//! `#[lab_test]`, strictly `ADR-SUB-02` features `default-features = false`,
//! `["slim-runtime-profile", "process"]`) with FDC's own fault-injecting [`Store`] and real
//! [`LedgerWriter`], [`recover_cell`], [`verify_cell`], and [`LedgerReader`].
//!
//! # Eight Mandatory Assertions (BD-015 Polish r1)
//!
//! 1. Recovered chain is prefix-closed and equals a prefix of the intended `N = 64` sequence.
//! 2. Bytes strictly beyond the independently verified [`CommittedHead`] are abandoned as an
//!    incomplete tail and counted (`abandoned_tail_bytes`).
//! 3. A length or CRC failure INSIDE the committed prefix quarantines the cell (`235`, exit
//!    `8`) and preserves raw bytes untouched — never repaired in place or silently truncated.
//! 4. No acknowledged event is lost and no event is duplicated.
//! 5. The [`CommittedHead`] MAC verifies under the external per-cell MAC key.
//! 6. Restarting and continuing to append the remaining sequence yields a complete `64/64`
//!    chain that verifies end to end (bit-identical to an uninterrupted run).
//! 7. `fsync` errors are surfaced to the caller as typed [`LedgerRefusal::StoreIo`] (never
//!    swallowed); `ENOSPC` leaves the committed prefix intact.
//! 8. All 12 fed oracles (`E110`) are clean (`quiescent == true`, `INV-CX-6`), and two
//!    independent runs of the same seed produce byte-identical [`Store`] images.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use asupersync::cx::Cx;
use asupersync::lab::{LabConfig, LabRuntime};
use asupersync::runtime::JoinError;
use asupersync::types::{Budget, CancelReason};

use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_ledger::cas::{MetadataContract, compute_cas_digest};
use fdcare_ledger::ledger::{
    AppendRequest, COMMITTED_HEAD_LEN, CellId, CellMacKey, CommittedHead, Frame, GENESIS_PREV,
    LedgerReader, LedgerRecord, LedgerRefusal, LedgerWriter, NoopTraceSink, QuarantineInfo,
    RecordKind, RecordTime, SEGMENT_HEADER_LEN, SegmentHeader, Store, Tag, WriterLease,
    record_bytes_digest, recover_cell, verify_cell,
};

use crate::guards::{
    PINNED_ASUPERSYNC_VERSION, RuntimeRefusal, RuntimeTraceEvent, RuntimeTraceSink,
    push_json_escaped,
};
use crate::lab::{
    FED_ORACLE_NAMES, FaultInjectingStore, FsyncTarget, LabHarnessError, LabSuite, OracleVerdict,
    SeededFaultRule, compute_fdc_trace_digest, extract_12_fed_oracles, verify_fed_oracle_roster,
};
use crate::lab_a1::push_oracles_json;
use crate::regions::close_lab_region_checked;

// ============================================================================
// Constants, Structural Regions, Fault Kinds & Planted Bugs
// ============================================================================

/// Number of scripted custody events appended across each `a2` kill + recovery cycle (`N = 64`).
pub const A2_SCRIPTED_EVENT_COUNT: usize = 64;

/// Number of structural byte regions classified by the offset generator and coverage histogram.
pub const A2_STRUCTURAL_REGION_COUNT: usize = 6;

/// Golden ordered structural region names (`BD-015`).
pub const A2_STRUCTURAL_REGION_NAMES: [&str; A2_STRUCTURAL_REGION_COUNT] = [
    "header",
    "len",
    "body",
    "crc",
    "head",
    "dir_fsync",
];

/// Exact stratified seed quotas across the `1,000` seeds (`0..=999`), summing to `1,000`:
/// - `header`: all `15` bytes (`0..15`) of `SegmentHeader` exhaustively covered;
/// - `dir_fsync`: all `64` `fsync_dir` barriers (`seq = 0..63`) exhaustively covered;
/// - `len`: `150` distinct frame length-prefix bytes;
/// - `crc`: `150` distinct frame CRC-32C bytes;
/// - `head`: `221` distinct `CommittedHead` byte offsets;
/// - `body`: `400` distinct `LedgerRecord` body byte offsets.
const A2_REGION_QUOTAS_1000: [usize; A2_STRUCTURAL_REGION_COUNT] = [15, 150, 400, 150, 221, 64];

/// Maximum `step_for_test` steps while driving the writer task to the kill barrier.
const MAX_KILL_SEEK_STEPS: usize = 100_000;

/// Structural byte region of the custody durability stream targeted by a seeded kill offset.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum A2StructuralRegion {
    /// Bytes `0..15` of `SegmentHeader` (`magic || version || cell || epoch`) on event `0`.
    Header = 0,
    /// The 4-byte little-endian frame length prefix `Frame::len` (`u32`).
    Len = 1,
    /// Canonical `LedgerRecord` payload bytes inside a `Frame`.
    Body = 2,
    /// The trailing 4-byte Castagnoli `Frame::crc32c` (`u32`).
    Crc = 3,
    /// The 81-byte MAC-authenticated `CommittedHead` persistence / `fsync_head` boundary.
    Head = 4,
    /// The directory entry `fsync_dir` durability barrier after `CommittedHead` fsync.
    DirFsync = 5,
}

impl A2StructuralRegion {
    pub const ALL: [Self; A2_STRUCTURAL_REGION_COUNT] = [
        Self::Header,
        Self::Len,
        Self::Body,
        Self::Crc,
        Self::Head,
        Self::DirFsync,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Len => "len",
            Self::Body => "body",
            Self::Crc => "crc",
            Self::Head => "head",
            Self::DirFsync => "dir_fsync",
        }
    }

    #[must_use]
    pub const fn ordinal(self) -> usize {
        self as usize
    }
}

/// Storage crash/fault kind injected at the seeded offset (`BD-015`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum A2FaultKind {
    /// Cut the write at the seeded byte offset (leaving a torn uncommitted tail).
    TornWrite = 0,
    /// Fail the targeted `fsync` barrier with `LedgerRefusal::StoreIo`.
    FsyncError = 1,
    /// Fail storage allocation/write with `ENOSPC` (`LedgerRefusal::StoreIo`).
    Enospc = 2,
}

impl A2FaultKind {
    pub const ALL: [Self; 3] = [Self::TornWrite, Self::FsyncError, Self::Enospc];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TornWrite => "torn_write",
            Self::FsyncError => "fsync_error",
            Self::Enospc => "enospc",
        }
    }

    #[must_use]
    pub const fn ordinal(self) -> usize {
        self as usize
    }
}

/// Planted negative fixtures proving `GATE-AS-RUN-01 (a2)` kills real durability/recovery bugs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum A2PlantedBug {
    /// Bug 1: `CommittedHead` published BEFORE the segment frame bytes are written/fsynced.
    EarlyHeadPublish,
    /// Bug 2: frame CRC-32C computed over the wrong byte span instead of the full record.
    WrongCrcSpan,
    /// Bug 3: buggy recovery "repairs" a corrupt committed-prefix byte in place instead of
    /// quarantining with `235` and preserving raw bytes untouched.
    InPlaceRepair,
    /// Bug 4: buggy recovery silently truncates to the last good frame INSIDE the committed
    /// prefix instead of quarantining with `235`.
    TruncateInsidePrefix,
    /// Bug 5: buggy recovery accepts a `CommittedHead` with a forged MAC (`235` / Assertion 5).
    ForgedHead,
    /// Bug 6: process kill leaves a leaked task inside the writer region without draining to
    /// quiescence (trips `task_leak`, `quiescence`, and `518 CloseWithoutQuiescence`).
    KillWithoutRecoveryLeak,
}

impl A2PlantedBug {
    /// All five BD-015 Polish r1 storage/recovery planted bugs plus the unrecovered-kill oracle leak.
    pub const ALL: [Self; 6] = [
        Self::EarlyHeadPublish,
        Self::WrongCrcSpan,
        Self::InPlaceRepair,
        Self::TruncateInsidePrefix,
        Self::ForgedHead,
        Self::KillWithoutRecoveryLeak,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EarlyHeadPublish => "early-head-publish",
            Self::WrongCrcSpan => "wrong-crc-span",
            Self::InPlaceRepair => "in-place-repair",
            Self::TruncateInsidePrefix => "truncate-inside-prefix",
            Self::ForgedHead => "forged-head",
            Self::KillWithoutRecoveryLeak => "kill-without-recovery-leak",
        }
    }
}

/// Exact byte-offset layout of one scripted event `seq` in the `N = 64` custody stream.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A2EventByteLayout {
    pub seq: u64,
    pub segment_start_offset: usize,
    pub header_len: usize,
    pub len_field_start: usize,
    pub body_start: usize,
    pub body_len: usize,
    pub crc_start: usize,
    pub chunk_len: usize,
    pub cas_body_len: usize,
    /// Monotone virtual stream offset for the start of this event's `CommittedHead` (`81` bytes).
    pub head_stream_start: usize,
    /// Monotone virtual stream offset for this event's `fsync_dir` barrier (`1` slot).
    pub dir_fsync_stream_offset: usize,
}

/// Deterministic Philox4x32-10-seeded target describing ONE kill offset for `seed`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A2KillTarget {
    pub seed: u64,
    /// Globally unique stream byte offset across `0..total_stream_positions`.
    pub global_offset: usize,
    pub event_seq: u64,
    pub region: A2StructuralRegion,
    /// Byte offset inside the event's segment chunk (`0..chunk_len`), or inside `CommittedHead`
    /// (`0..81`) for `Head`, or `0` for `DirFsync`.
    pub local_offset: usize,
    pub fault_kind: A2FaultKind,
    pub expected_fault_op: &'static str,
}

/// One violated `a2` assertion with its catalogue refusal code (`235` or `518`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A2AssertionFailure {
    pub assertion: u8,
    pub refusal_code: u16,
    pub exit_code: u8,
    pub detail: String,
}

/// Complete canonical snapshot of persisted bytes in `Store` for byte-identical determinism checks.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A2StoreImageSnapshot {
    pub segment_bytes: Vec<u8>,
    pub committed_head_bytes: Option<[u8; COMMITTED_HEAD_LEN]>,
    pub cas_objects: Vec<(Digest32, Vec<u8>)>,
    pub quarantined: bool,
    pub image_digest: Digest32,
}

/// Coverage histogram across structural regions and fault kinds for a seed batch.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct A2CoverageHistogram {
    pub region_counts: [usize; A2_STRUCTURAL_REGION_COUNT],
    pub fault_kind_counts: [usize; 3],
    pub distinct_global_offsets: usize,
}

impl A2CoverageHistogram {
    #[must_use]
    pub fn all_regions_covered(&self) -> bool {
        self.region_counts.iter().all(|&c| c > 0)
    }

    #[must_use]
    pub fn all_fault_kinds_covered(&self) -> bool {
        self.fault_kind_counts.iter().all(|&c| c > 0)
    }
}

/// Compact metadata attached to [`crate::lab::SeedRunRecord`] for `LabSuite::A2`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A2SeedLogMeta {
    pub offset: usize,
    pub event_seq: u64,
    pub region: A2StructuralRegion,
    pub fault_kind: A2FaultKind,
    pub recovered_seq: Option<u64>,
    pub recovered_count: usize,
    pub tail_bytes_abandoned: usize,
    pub final_count: usize,
    pub store_image_digest: Digest32,
}

/// Full result of one `GATE-AS-RUN-01 (a2)` seeded kill + recovery + continuation run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A2SeedReport {
    pub seed: u64,
    pub target: A2KillTarget,
    pub planted_bug: Option<A2PlantedBug>,
    pub fault_surfaced_op: Option<&'static str>,
    pub recovered_seq: Option<u64>,
    pub recovered_count: usize,
    pub tail_bytes_abandoned: usize,
    pub prefix_corruption_quarantined_235: bool,
    pub final_count: usize,
    pub quiescent: bool,
    pub oracles: Vec<OracleVerdict>,
    pub assertion_failures: Vec<A2AssertionFailure>,
    pub pre_continue_image: A2StoreImageSnapshot,
    pub final_image: A2StoreImageSnapshot,
    pub trace_digest: Digest32,
    pub replay_cmd: String,
    pub failure_reason: Option<String>,
    pub passed: bool,
}

impl A2SeedReport {
    #[must_use]
    pub fn failed_oracle_names(&self) -> Vec<&'static str> {
        self.oracles
            .iter()
            .filter(|o| !o.ok)
            .map(|o| o.name)
            .collect()
    }

    /// Render one single-line structured JSONL entry matching `target/test-logs/lab-a2.jsonl`
    /// (`seed`, `offset`, `region`, `fault_kind`, `recovered_seq`, `tail_bytes_abandoned`,
    /// `oracle_verdicts`, `store_image_digest`, `verdict`, `replay_cmd`).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(640);
        out.push_str("{\"event\":\"lab_a2_seed\",\"seed\":");
        out.push_str(&self.seed.to_string());
        out.push_str(",\"offset\":");
        out.push_str(&self.target.global_offset.to_string());
        out.push_str(",\"event_seq\":");
        out.push_str(&self.target.event_seq.to_string());
        out.push_str(",\"local_offset\":");
        out.push_str(&self.target.local_offset.to_string());
        out.push_str(",\"region\":\"");
        out.push_str(self.target.region.name());
        out.push_str("\",\"fault_kind\":\"");
        out.push_str(self.target.fault_kind.as_str());
        out.push_str("\",\"planted_bug\":");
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
            Some(s) => out.push_str(&s.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"recovered_count\":");
        out.push_str(&self.recovered_count.to_string());
        out.push_str(",\"tail_bytes_abandoned\":");
        out.push_str(&self.tail_bytes_abandoned.to_string());
        out.push_str(",\"final_count\":");
        out.push_str(&self.final_count.to_string());
        out.push_str(",\"prefix_corruption_quarantined_235\":");
        out.push_str(if self.prefix_corruption_quarantined_235 {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"quiescent\":");
        out.push_str(if self.quiescent { "true" } else { "false" });
        out.push_str(",\"store_image_digest\":\"");
        out.push_str(&self.final_image.image_digest.to_hex());
        out.push_str("\",\"trace_digest\":\"");
        out.push_str(&self.trace_digest.to_hex());
        out.push_str("\",\"oracle_verdicts\":");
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
        out.push_str("],\"verdict\":\"");
        out.push_str(if self.passed { "pass" } else { "fail" });
        out.push_str("\",\"replay_cmd\":\"");
        push_json_escaped(&mut out, &self.replay_cmd);
        out.push_str("\",\"failure_reason\":");
        match &self.failure_reason {
            Some(r) => {
                out.push('"');
                push_json_escaped(&mut out, r);
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push('}');
        out
    }
}

/// Summary of running `GATE-AS-RUN-01 (a2)` across an inclusive seed range (`0..=999`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct A2BatchReport {
    pub seed_start: u64,
    pub seed_end_inclusive: u64,
    pub total_seeds: usize,
    pub passed_seeds: usize,
    pub failed_seeds: usize,
    pub total_tail_bytes_abandoned: usize,
    pub histogram: A2CoverageHistogram,
    pub batch_digest: Digest32,
    pub reports: Vec<A2SeedReport>,
}

impl A2BatchReport {
    #[must_use]
    pub const fn all_passed(&self) -> bool {
        self.failed_seeds == 0 && self.total_seeds > 0
    }

    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut lines = Vec::with_capacity(self.reports.len() + 1);
        for r in &self.reports {
            lines.push(r.to_jsonl());
        }
        let mut summary = String::with_capacity(448);
        summary.push_str("{\"event\":\"lab_a2_batch_summary\",\"seed_start\":");
        summary.push_str(&self.seed_start.to_string());
        summary.push_str(",\"seed_end\":");
        summary.push_str(&self.seed_end_inclusive.to_string());
        summary.push_str(",\"total_seeds\":");
        summary.push_str(&self.total_seeds.to_string());
        summary.push_str(",\"passed_seeds\":");
        summary.push_str(&self.passed_seeds.to_string());
        summary.push_str(",\"failed_seeds\":");
        summary.push_str(&self.failed_seeds.to_string());
        summary.push_str(",\"distinct_offsets\":");
        summary.push_str(&self.histogram.distinct_global_offsets.to_string());
        summary.push_str(",\"total_tail_bytes_abandoned\":");
        summary.push_str(&self.total_tail_bytes_abandoned.to_string());
        summary.push_str(",\"region_histogram\":");
        push_region_histogram_json(&mut summary, &self.histogram.region_counts);
        summary.push_str(",\"fault_kind_histogram\":");
        push_fault_histogram_json(&mut summary, &self.histogram.fault_kind_counts);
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
// Scripted N=64 Custody Sequence & Exact Canonical Byte-Offset Layout
// ============================================================================

/// Build the scripted `N = 64` custody event sequence for `seed` (fixed-width canonical
/// zero-PII bodies so every event's exact byte layout is deterministic and reproducible).
pub fn build_a2_custody_sequence(seed: u64) -> Result<Vec<AppendRequest>, LabHarnessError> {
    let mut reqs = Vec::with_capacity(A2_SCRIPTED_EVENT_COUNT);
    for seq in 0..(A2_SCRIPTED_EVENT_COUNT as u64) {
        let is_supersede = seq == 31 || seq == 63;
        let (kind, deps, body_bytes) = if is_supersede {
            let target = seq - 4;
            (
                RecordKind::Supersede,
                vec![(CellId::Custody, target), (CellId::Custody, seq - 1)],
                format!("custody-a2-supersede:seed={seed:010}:seq={seq:02}:old={target:02}")
                    .into_bytes(),
            )
        } else {
            let deps = if seq == 0 {
                Vec::new()
            } else if seq >= 4 && seq.is_multiple_of(8) {
                vec![(CellId::Custody, seq - 4), (CellId::Custody, seq - 1)]
            } else {
                vec![(CellId::Custody, seq - 1)]
            };
            (
                RecordKind::ClaimCommit,
                deps,
                format!("custody-a2-commit:seed={seed:010}:seq={seq:02}:tag={:02}", seq % 6)
                    .into_bytes(),
            )
        };

        let recorded = RecordTime::new(
            1_700_200_000_000_000_i64
                + i64::try_from(seed.saturating_mul(1_024).saturating_add(seq)).unwrap_or(0),
            "lab-a2-sim-clock",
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

/// Compute the exact canonical `FMT-LEDGER-1` byte-offset layout of all `N = 64` custody events.
pub fn compute_a2_stream_layout(seed: u64) -> Result<Vec<A2EventByteLayout>, LabHarnessError> {
    let reqs = build_a2_custody_sequence(seed)?;
    let mut layouts = Vec::with_capacity(reqs.len());
    let mut prev_digest = GENESIS_PREV;
    let mut seg_cursor = 0usize;
    let mut stream_cursor = 0usize;

    for (idx, req) in reqs.iter().enumerate() {
        let seq = idx as u64;
        let body_digest = compute_cas_digest(&req.body_bytes);
        let record = LedgerRecord {
            cell: CellId::Custody,
            epoch: 0,
            seq,
            prev: prev_digest,
            body: body_digest,
            kind: req.kind,
            deps: req.deps.clone(),
            recorded: req.recorded.clone(),
        };
        let record_bytes = record
            .to_canonical_bytes()
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
        let frame = Frame::from_record_bytes(record_bytes)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
        let body_len = frame.record.len();
        prev_digest = record_bytes_digest(&frame.record);

        let header_len = if seq == 0 { SEGMENT_HEADER_LEN } else { 0 };
        let len_field_start = header_len;
        let body_start = len_field_start + 4;
        let crc_start = body_start + body_len;
        let chunk_len = crc_start + 4;

        let head_stream_start = stream_cursor + chunk_len;
        let dir_fsync_stream_offset = head_stream_start + COMMITTED_HEAD_LEN;

        layouts.push(A2EventByteLayout {
            seq,
            segment_start_offset: seg_cursor,
            header_len,
            len_field_start,
            body_start,
            body_len,
            crc_start,
            chunk_len,
            cas_body_len: req.body_bytes.len(),
            head_stream_start,
            dir_fsync_stream_offset,
        });

        seg_cursor = seg_cursor.saturating_add(chunk_len);
        stream_cursor = dir_fsync_stream_offset.saturating_add(1);
    }

    Ok(layouts)
}

/// Deterministic Philox4x32-10-seeded permutation index inside `[0, pool_len)`.
///
/// Uses an invertible affine permutation `(rank * stride + offset) % pool_len` where `stride`
/// is guaranteed coprime to `pool_len`, derived strictly from `philox4x32_10` (`L-03`).
fn philox_unique_pool_index(pool_len: usize, region: A2StructuralRegion, rank: usize, epoch: u64) -> usize {
    if pool_len <= 1 {
        return 0;
    }
    let ctr = [
        region.ordinal() as u32,
        (epoch & 0xFFFF_FFFF) as u32,
        (epoch >> 32) as u32,
        0xA2_4C_52_01,
    ];
    let key = [0xFDCA_2E01, 0x1057_A215];
    let out = philox4x32_10(ctr, key);
    let offset = (u64::from(out[0]) | (u64::from(out[1]) << 32)) % (pool_len as u64);
    let mut stride = ((u64::from(out[2]) | (u64::from(out[3]) << 32)) % (pool_len as u64)).max(1);
    while gcd_u64(stride, pool_len as u64) != 1 {
        stride = (stride + 1) % (pool_len as u64);
        if stride == 0 {
            stride = 1;
        }
    }
    let idx = ((rank as u64)
        .wrapping_mul(stride)
        .wrapping_add(offset))
        % (pool_len as u64);
    idx as usize
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Map `seed` deterministically via Philox4x32-10 (`L-03`) to a unique `(global_offset,
/// event_seq, region, local_offset, fault_kind)` across the `N = 64` custody stream.
///
/// For `seeds 0..=999`, guarantees **1,000 strictly distinct byte offsets**, covering every
/// structural region (`header`, `len`, `body`, `crc`, `head`, `dir_fsync`) and rotating all
/// three fault kinds (`torn_write`, `fsync_error`, `enospc`).
pub fn seed_to_a2_kill_target(
    seed: u64,
    layouts: &[A2EventByteLayout],
) -> Result<A2KillTarget, LabHarnessError> {
    if layouts.len() != A2_SCRIPTED_EVENT_COUNT {
        return Err(LabHarnessError::InvalidArgument(format!(
            "a2 stream layout len {} != expected {A2_SCRIPTED_EVENT_COUNT}",
            layouts.len()
        )));
    }

    // Permute slot within each 1,000-seed block using Philox4x32-10 so consecutive seeds
    // interleave across all 6 structural regions even in a 100-seed smoke window (`0..=99`)!
    let block_epoch = seed / 1_000;
    let block_pos = (seed % 1_000) as usize;
    let permuted_slot = philox_unique_pool_index(1_000, A2StructuralRegion::Body, block_pos, block_epoch ^ 0x55AA);

    // Resolve (region, rank_within_region) from the stratified quotas summing to 1,000.
    let mut rem = permuted_slot;
    let mut chosen_region = A2StructuralRegion::Body;
    let mut region_rank = 0usize;
    for region in A2StructuralRegion::ALL {
        let q = A2_REGION_QUOTAS_1000[region.ordinal()];
        if rem < q {
            chosen_region = region;
            region_rank = rem;
            break;
        }
        rem -= q;
    }

    // Build exact candidate pool for `chosen_region`: `(global_offset, event_seq, local_offset)`.
    let mut pool: Vec<(usize, u64, usize)> = Vec::new();
    for ev in layouts {
        let ev_stream_base = ev.head_stream_start - ev.chunk_len;
        match chosen_region {
            A2StructuralRegion::Header => {
                for b in 0..ev.header_len {
                    pool.push((ev_stream_base + b, ev.seq, b));
                }
            }
            A2StructuralRegion::Len => {
                for d in 0..4 {
                    let local = ev.len_field_start + d;
                    pool.push((ev_stream_base + local, ev.seq, local));
                }
            }
            A2StructuralRegion::Body => {
                for d in 0..ev.body_len {
                    let local = ev.body_start + d;
                    pool.push((ev_stream_base + local, ev.seq, local));
                }
            }
            A2StructuralRegion::Crc => {
                for d in 0..4 {
                    let local = ev.crc_start + d;
                    pool.push((ev_stream_base + local, ev.seq, local));
                }
            }
            A2StructuralRegion::Head => {
                for d in 0..COMMITTED_HEAD_LEN {
                    pool.push((ev.head_stream_start + d, ev.seq, d));
                }
            }
            A2StructuralRegion::DirFsync => {
                pool.push((ev.dir_fsync_stream_offset, ev.seq, 0));
            }
        }
    }

    let chosen_idx = philox_unique_pool_index(pool.len(), chosen_region, region_rank, block_epoch);
    let (global_offset, event_seq, local_offset) = pool[chosen_idx];

    // Rotate fault kind across the 3 fault kinds while respecting storage physics
    // (`DirFsync` is strictly an `fsync_dir` barrier).
    let (fault_kind, expected_fault_op) = match chosen_region {
        A2StructuralRegion::DirFsync => (A2FaultKind::FsyncError, "fsync_dir"),
        A2StructuralRegion::Head => match region_rank % 3 {
            0 => (A2FaultKind::TornWrite, "write_committed_head"),
            1 => (A2FaultKind::FsyncError, "fsync_head"),
            _ => (A2FaultKind::Enospc, "write_committed_head"),
        },
        A2StructuralRegion::Header
        | A2StructuralRegion::Len
        | A2StructuralRegion::Body
        | A2StructuralRegion::Crc => match region_rank % 3 {
            0 => (A2FaultKind::TornWrite, "append_segment_bytes"),
            1 => (A2FaultKind::FsyncError, "fsync_segment"),
            _ => (A2FaultKind::Enospc, "append_segment_bytes"),
        },
    };

    Ok(A2KillTarget {
        seed,
        global_offset,
        event_seq,
        region: chosen_region,
        local_offset,
        fault_kind,
        expected_fault_op,
    })
}

/// Compute the golden offset coverage histogram across an inclusive seed range (`0..=999`).
pub fn compute_a2_offset_histogram(
    seed_start: u64,
    seed_end_inclusive: u64,
) -> Result<A2CoverageHistogram, LabHarnessError> {
    if seed_start > seed_end_inclusive {
        return Err(LabHarnessError::InvalidArgument(format!(
            "seed_start {seed_start} > seed_end_inclusive {seed_end_inclusive}"
        )));
    }
    // Layouts have identical byte dimensions for every seed because formatted fields are fixed-width.
    let layouts = compute_a2_stream_layout(seed_start)?;
    let mut hist = A2CoverageHistogram::default();
    let mut seen = BTreeSet::new();
    for seed in seed_start..=seed_end_inclusive {
        let target = seed_to_a2_kill_target(seed, &layouts)?;
        hist.region_counts[target.region.ordinal()] += 1;
        hist.fault_kind_counts[target.fault_kind.ordinal()] += 1;
        seen.insert(target.global_offset);
    }
    hist.distinct_global_offsets = seen.len();
    Ok(hist)
}

// ============================================================================
// Fault-Injecting Store Wrapper for A2 + Exact Canonical Store Image Snapshot
// ============================================================================

#[derive(Clone)]
struct A2FaultStore {
    inner: FaultInjectingStore,
    /// Optional one-shot torn `write_committed_head` fault (cuts head file at `byte_offset`,
    /// failing atomic head replacement while preserving prior `CommittedHead`).
    torn_head_offset: Option<usize>,
    /// Record any torn-head fault injected directly at this layer.
    extra_faults_injected: usize,
}

impl A2FaultStore {
    fn new(seed: u64) -> Self {
        Self {
            inner: FaultInjectingStore::new(seed),
            torn_head_offset: None,
            extra_faults_injected: 0,
        }
    }

    fn arm_fault(&mut self, rule: SeededFaultRule) {
        self.inner.arm_fault(rule);
    }

    fn arm_torn_head(&mut self, head_byte_offset: usize) {
        self.torn_head_offset = Some(head_byte_offset);
    }

    fn bytes_written(&self) -> usize {
        self.inner.bytes_written()
    }

    fn total_faults_injected(&self) -> usize {
        self.inner.injected_faults().len() + self.extra_faults_injected
    }

    fn simulate_crash_restart(&mut self) {
        self.torn_head_offset = None;
        self.inner.simulate_crash_restart();
    }

    fn raw_segment_bytes(&self) -> Vec<u8> {
        self.inner
            .raw_segment_bytes(WorldKind::Sim, CellId::Custody, 0)
    }

    fn flip_segment_byte(&mut self, byte_offset: usize, xor_mask: u8) -> bool {
        self.inner
            .inner_mut()
            .flip_segment_byte(WorldKind::Sim, CellId::Custody, 0, byte_offset, xor_mask)
    }

    fn set_raw_segment_bytes(&mut self, bytes: Vec<u8>) {
        self.inner
            .inner_mut()
            .set_raw_segment_bytes(WorldKind::Sim, CellId::Custody, 0, bytes);
    }

    fn overwrite_committed_head_raw(&mut self, head: CommittedHead) {
        self.inner
            .inner_mut()
            .overwrite_committed_head_raw(WorldKind::Sim, head);
    }

    fn snapshot_image(&self) -> Result<A2StoreImageSnapshot, LabHarnessError> {
        let segment_bytes = self.raw_segment_bytes();
        let committed_head_bytes = self
            .inner
            .read_committed_head(WorldKind::Sim, CellId::Custody)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?
            .map(|h| h.to_canonical_bytes());
        let cas_digests = self
            .inner
            .inner()
            .list_cas_digests(WorldKind::Sim)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
        let mut cas_objects = Vec::with_capacity(cas_digests.len());
        for d in cas_digests {
            if let Some(bytes) = self
                .inner
                .read_cas_object(WorldKind::Sim, d)
                .map_err(|e| LabHarnessError::Ledger(e.to_string()))?
            {
                cas_objects.push((d, bytes));
            }
        }
        let quarantined = self
            .inner
            .quarantine_info(WorldKind::Sim, CellId::Custody)
            .is_some();

        let mut preimage = Vec::with_capacity(128 + segment_bytes.len() + cas_objects.len() * 64);
        preimage.extend_from_slice(b"FDCARE-A2-STORE-IMAGE-V1\0");
        preimage.extend_from_slice(&(segment_bytes.len() as u64).to_le_bytes());
        preimage.extend_from_slice(&segment_bytes);
        match committed_head_bytes {
            Some(hb) => {
                preimage.push(1);
                preimage.extend_from_slice(&hb);
            }
            None => preimage.push(0),
        }
        preimage.extend_from_slice(&(cas_objects.len() as u64).to_le_bytes());
        for (d, b) in &cas_objects {
            preimage.extend_from_slice(d.as_bytes());
            preimage.extend_from_slice(&(b.len() as u64).to_le_bytes());
            preimage.extend_from_slice(b);
        }
        preimage.push(u8::from(quarantined));
        let image_digest = Digest32::blake3(&preimage);

        Ok(A2StoreImageSnapshot {
            segment_bytes,
            committed_head_bytes,
            cas_objects,
            quarantined,
            image_digest,
        })
    }
}

impl Store for A2FaultStore {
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
        self.inner.append_segment_bytes(world, cell, epoch, bytes)
    }

    fn fsync_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<(), LedgerRefusal> {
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
        if let Some(off) = self.torn_head_offset.take() {
            self.extra_faults_injected = self.extra_faults_injected.saturating_add(1);
            return Err(LedgerRefusal::StoreIo {
                op: "write_committed_head",
                detail: format!(
                    "injected torn CommittedHead write at byte offset {off}/{COMMITTED_HEAD_LEN}"
                ),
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

/// Deterministic single-yield future introducing an explicit `LabRuntime` poll boundary.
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

#[derive(Default)]
struct A2Phase1Telemetry {
    acked_seqs: Vec<u64>,
    committed_prefix_bytes_before_fault: Vec<u8>,
    fault_surfaced_op: Option<&'static str>,
    kill_barrier_reached: bool,
    kill_acknowledged: bool,
    fatal_error: Option<String>,
}

/// Arm the exact fault rule corresponding to `target` on `store` right before appending `target.event_seq`.
fn arm_target_fault(
    store: &mut A2FaultStore,
    target: &A2KillTarget,
    layout: &A2EventByteLayout,
) {
    match target.region {
        A2StructuralRegion::DirFsync => {
            store.arm_fault(SeededFaultRule::FsyncError {
                target: FsyncTarget::Dir,
                after_hits: target.event_seq as usize,
            });
        }
        A2StructuralRegion::Head => match target.fault_kind {
            A2FaultKind::TornWrite => {
                store.arm_torn_head(target.local_offset);
            }
            A2FaultKind::FsyncError => {
                store.arm_fault(SeededFaultRule::FsyncError {
                    target: FsyncTarget::Head,
                    after_hits: target.event_seq as usize,
                });
            }
            A2FaultKind::Enospc => {
                // Allow CAS + segment frame to write, then fail `write_committed_head` with ENOSPC.
                let after = store
                    .bytes_written()
                    .saturating_add(layout.cas_body_len)
                    .saturating_add(layout.chunk_len);
                store.arm_fault(SeededFaultRule::Enospc { after_bytes: after });
            }
        },
        A2StructuralRegion::Header
        | A2StructuralRegion::Len
        | A2StructuralRegion::Body
        | A2StructuralRegion::Crc => match target.fault_kind {
            A2FaultKind::TornWrite => {
                store.arm_fault(SeededFaultRule::TornWrite {
                    byte_offset: target.local_offset,
                });
            }
            A2FaultKind::FsyncError => {
                store.arm_fault(SeededFaultRule::FsyncError {
                    target: FsyncTarget::Segment,
                    after_hits: target.event_seq as usize,
                });
            }
            A2FaultKind::Enospc => {
                // Allow CAS body put, then trigger ENOSPC inside `append_segment_bytes` at `local_offset`.
                let after = store
                    .bytes_written()
                    .saturating_add(layout.cas_body_len)
                    .saturating_add(target.local_offset.min(layout.chunk_len.saturating_sub(1)));
                store.arm_fault(SeededFaultRule::Enospc { after_bytes: after });
            }
        },
    }
}

/// Apply a planted writer-side storage defect (`EarlyHeadPublish` or `WrongCrcSpan`) at `target_seq`.
fn inject_a2_writer_defect(
    store: &mut A2FaultStore,
    req: &AppendRequest,
    seq: u64,
    prev_digest: Digest32,
    bug: A2PlantedBug,
) -> Result<(), LabHarnessError> {
    let body_digest = compute_cas_digest(&req.body_bytes);
    store
        .put_cas_object(WorldKind::Sim, body_digest, &req.body_bytes)
        .and_then(|()| store.fsync_cas(WorldKind::Sim, body_digest))
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;

    let record = LedgerRecord {
        cell: CellId::Custody,
        epoch: 0,
        seq,
        prev: prev_digest,
        body: body_digest,
        kind: req.kind,
        deps: req.deps.clone(),
        recorded: req.recorded.clone(),
    };
    let rec_bytes = record
        .to_canonical_bytes()
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    let rec_digest = record_bytes_digest(&rec_bytes);
    let mac_key = store
        .cell_mac_key(WorldKind::Sim, CellId::Custody)
        .ok_or_else(|| LabHarnessError::Ledger("missing custody MAC key".to_owned()))?;
    let head = CommittedHead::new_authenticated(
        &mac_key,
        WorldKind::Sim,
        CellId::Custody,
        0,
        seq,
        rec_digest,
    );

    match bug {
        A2PlantedBug::EarlyHeadPublish => {
            // Bug: publish CommittedHead BEFORE segment frame bytes are written/fsynced!
            store.overwrite_committed_head_raw(head);
            Ok(())
        }
        A2PlantedBug::WrongCrcSpan => {
            // Bug: compute CRC-32C over a wrong span (missing last byte of record) and publish.
            let mut chunk = Vec::new();
            if seq == 0 {
                SegmentHeader::new(CellId::Custody, 0).encode_canonical(&mut chunk);
            }
            let len_u32 = u32::try_from(rec_bytes.len()).unwrap_or(u32::MAX);
            chunk.extend_from_slice(&len_u32.to_le_bytes());
            chunk.extend_from_slice(&rec_bytes);
            let wrong_span = &rec_bytes[..rec_bytes.len().saturating_sub(1)];
            let bad_crc = fdcare_ledger::ledger::crc32c(wrong_span);
            chunk.extend_from_slice(&bad_crc.to_le_bytes());
            store
                .append_segment_bytes(WorldKind::Sim, CellId::Custody, 0, &chunk)
                .and_then(|()| store.fsync_segment(WorldKind::Sim, CellId::Custody, 0))
                .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
            store.overwrite_committed_head_raw(head);
            Ok(())
        }
        _ => Ok(()),
    }
}

// ============================================================================
// Core Seeded Kill + Recovery + Continuation Driver (`GATE-AS-RUN-01 (a2)`)
// ============================================================================

/// Execute one complete `GATE-AS-RUN-01 (a2)` cycle for `seed`:
/// 1. Select Philox4x32-10 seeded kill target `(offset, event_seq, region, fault_kind)`.
/// 2. Drive real [`LedgerWriter`] inside `LabRuntime::new(LabConfig::new(seed))` up to the
///    fault, assert typed [`LedgerRefusal::StoreIo`] is surfaced, and execute a real
///    `LabRuntime` region kill dropping `LedgerWriter` without clean close.
/// 3. Restart storage (`simulate_crash_restart`), recover & verify all prefix/tail/MAC/no-loss/
///    no-dup assertions (Assertions 1–5), AND test committed-prefix corruption quarantine (`235`,
///    bytes untouched) on a cloned store image.
/// 4. Continue appending `next_seq..64` in a fresh restarted `LabRuntime` and prove end-to-end
///    `64/64` verification (Assertion 6) plus all 12 fed oracles clean (Assertion 8).
#[allow(clippy::too_many_lines)]
pub fn run_a2_seed_internal(
    seed: u64,
    planted_bug: Option<A2PlantedBug>,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<A2SeedReport, LabHarnessError> {
    verify_fed_oracle_roster()?;
    let requests = build_a2_custody_sequence(seed)?;
    let layouts = compute_a2_stream_layout(seed)?;
    let mut target = seed_to_a2_kill_target(seed, &layouts)?;

    // Ensure planted prefix-corruption/forgery fixtures always have a non-empty committed prefix
    // (`event_seq >= 1`) so every seed cleanly exercises the exact planted defect.
    if matches!(
        planted_bug,
        Some(
            A2PlantedBug::InPlaceRepair
                | A2PlantedBug::TruncateInsidePrefix
                | A2PlantedBug::ForgedHead
        )
    ) && target.event_seq == 0
    {
        target.event_seq = 1;
        target.region = A2StructuralRegion::Body;
        target.local_offset = layouts[1].body_start;
        target.global_offset = (layouts[1].head_stream_start - layouts[1].chunk_len) + target.local_offset;
        target.fault_kind = A2FaultKind::TornWrite;
        target.expected_fault_op = "append_segment_bytes";
    }

    let expected_digests: Vec<Digest32> = requests
        .iter()
        .map(|r| compute_cas_digest(&r.body_bytes))
        .collect();
    let expected_kinds: Vec<RecordKind> = requests.iter().map(|r| r.kind).collect();
    let expected_deps: Vec<Vec<(CellId, u64)>> = requests.iter().map(|r| r.deps.clone()).collect();

    let store = Arc::new(Mutex::new(A2FaultStore::new(seed)));
    let telemetry = Arc::new(Mutex::new(A2Phase1Telemetry::default()));

    // ------------------------------------------------------------------------
    // Phase 1: Run writer inside `LabRuntime` up to seeded fault, then KILL writer region
    // ------------------------------------------------------------------------
    let mut lab1 = LabRuntime::new(
        LabConfig::new(seed).panic_on_cancellation_violation(false),
    );
    let root1 = lab1.state.create_root_region(Budget::INFINITE);
    let authority1 = lab1
        .state
        .create_child_region(root1, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a2 phase1 create AuthorityRegion failed: {e:?}"),
            })
        })?;
    let custody_region1 = lab1
        .state
        .create_child_region(authority1, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a2 phase1 create LedgerWriter{{custody}} failed: {e:?}"),
            })
        })?;

    let reqs_p1 = requests.clone();
    let target_p1 = target.clone();
    let target_layout = layouts[target.event_seq as usize].clone();
    let store_p1 = Arc::clone(&store);
    let tel_p1 = Arc::clone(&telemetry);

    let (writer_task1, mut writer_handle1) = lab1
        .state
        .create_task(custody_region1, Budget::INFINITE, async move {
            let mut ledger_sink = NoopTraceSink;
            let mut writer = {
                let mut s = store_p1
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                match LedgerWriter::open(&mut *s, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink) {
                    Ok(w) => w,
                    Err(e) => {
                        tel_p1
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .fatal_error = Some(format!("a2 phase1 open failed: {e}"));
                        return;
                    }
                }
            };

            let mut last_digest = GENESIS_PREV;
            for (idx, req) in reqs_p1.into_iter().enumerate() {
                let seq = idx as u64;
                YieldOnce::new().await;
                if let Some(cx) = Cx::current()
                    && cx.checkpoint().is_err()
                {
                    tel_p1
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .kill_acknowledged = true;
                    // Abrupt kill: abandon `writer` WITHOUT calling `writer.close`.
                    let _ = writer;
                    return;
                }

                if seq < target_p1.event_seq {
                    let append_res = {
                        let mut s = store_p1
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        writer.append(&mut *s, req, &mut ledger_sink)
                    };
                    match append_res {
                        Ok(committed) => {
                            last_digest = committed.digest;
                            tel_p1
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .acked_seqs
                                .push(seq);
                        }
                        Err(e) => {
                            tel_p1
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .fatal_error = Some(format!("a2 pre-fault seq={seq} failed: {e}"));
                            return;
                        }
                    }
                    continue;
                }

                // Reached target seeded fault event `seq == target_p1.event_seq`.
                {
                    let mut s = store_p1
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    tel_p1
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .committed_prefix_bytes_before_fault = s.raw_segment_bytes();

                    if matches!(
                        planted_bug,
                        Some(A2PlantedBug::EarlyHeadPublish | A2PlantedBug::WrongCrcSpan)
                    ) {
                        if let Err(e) = inject_a2_writer_defect(
                            &mut s,
                            &req,
                            seq,
                            last_digest,
                            planted_bug.unwrap_or(A2PlantedBug::EarlyHeadPublish),
                        ) {
                            tel_p1
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .fatal_error = Some(e.to_string());
                            return;
                        }
                        tel_p1
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .fault_surfaced_op = Some(target_p1.expected_fault_op);
                    } else {
                        arm_target_fault(&mut s, &target_p1, &target_layout);
                        match writer.append(&mut *s, req, &mut ledger_sink) {
                            Err(LedgerRefusal::StoreIo { op, .. }) => {
                                tel_p1
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                                    .fault_surfaced_op = Some(op);
                            }
                            Ok(_) => {
                                // Fault swallowed or did not trigger — leave `fault_surfaced_op = None`
                                // so Assertion 7 fails cleanly!
                            }
                            Err(other) => {
                                tel_p1
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                                    .fatal_error = Some(format!(
                                    "a2 unexpected non-StoreIo refusal at seq={seq}: {other}"
                                ));
                                return;
                            }
                        }
                    }
                }

                // Signal host to deliver a real `LabRuntime` region kill while writer is still open!
                tel_p1
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .kill_barrier_reached = true;
                YieldOnce::new().await;
                if let Some(cx) = Cx::current()
                    && cx.checkpoint().is_err()
                {
                    tel_p1
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .kill_acknowledged = true;
                }
                // Abandon `writer` without calling `writer.close` (abrupt process kill).
                let _ = writer;
                return;
            }
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("a2 phase1 create writer task failed: {e:?}"),
            })
        })?;
    lab1.scheduler.lock().schedule(writer_task1, 0);

    // Planted negative: kill without recovery leaves a non-draining orphan task in the killed region!
    if planted_bug == Some(A2PlantedBug::KillWithoutRecoveryLeak) {
        let (orphan_task, _oh) = lab1
            .state
            .create_task(custody_region1, Budget::INFINITE, async {
                YieldOnce::new().await;
                std::future::pending::<()>().await;
            })
            .map_err(|e| {
                LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("a2 create orphan task failed: {e:?}"),
                })
            })?;
        lab1.scheduler.lock().schedule(orphan_task, 0);
    }

    // Drive `lab1` up to the kill barrier, then execute a real `LabRuntime` region kill.
    let mut kill_dispatched = false;
    let mut seek_steps = 0usize;
    while !lab1.is_quiescent() && seek_steps < MAX_KILL_SEEK_STEPS {
        lab1.step_for_test();
        seek_steps = seek_steps.saturating_add(1);
        let at_kill = telemetry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .kill_barrier_reached;
        if at_kill {
            let reason = CancelReason::user("a2-seeded-process-kill");
            let effects = lab1.state.cancel_request(custody_region1, &reason, None);
            let (targets, wake_effects) = effects.into_parts();
            {
                let mut sched = lab1.scheduler.lock();
                for (tid, prio) in targets {
                    sched.schedule_cancel(tid, prio);
                }
            }
            wake_effects.dispatch();
            kill_dispatched = true;
            break;
        }
    }

    let report1 = lab1.run_until_quiescent_with_report();
    let oracles1 = extract_12_fed_oracles(&report1)?;
    let writer1_join = writer_handle1.try_join();
    let close1_res = close_lab_region_checked(
        &lab1,
        custody_region1,
        "LedgerWriter{custody}",
        report1.quiescent,
        sink,
    );

    let p1_digest = compute_fdc_trace_digest(
        LabSuite::A2,
        seed,
        &lab1,
        format!(
            "p1:off={}:reg={}:kind={}",
            target.global_offset,
            target.region.name(),
            target.fault_kind.as_str()
        )
        .as_bytes(),
    );
    // Drop the dead process's `LabRuntime` completely before recovery.
    drop(lab1);

    let (
        acked_seqs,
        committed_prefix_bytes_before_fault,
        fault_surfaced_op,
        kill_acknowledged,
        fatal_p1,
    ) = {
        let t = telemetry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            t.acked_seqs.clone(),
            t.committed_prefix_bytes_before_fault.clone(),
            t.fault_surfaced_op,
            t.kill_acknowledged,
            t.fatal_error.clone(),
        )
    };
    if let Some(err) = fatal_p1 {
        return Err(LabHarnessError::Ledger(err));
    }

    let mut assertion_failures = Vec::new();
    let kill_observed = kill_dispatched
        && kill_acknowledged
        && matches!(writer1_join, Err(JoinError::Cancelled(_)));
    if !kill_observed {
        assertion_failures.push(A2AssertionFailure {
            assertion: 8,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} offset={}: LabRuntime kill was not observed (dispatched={kill_dispatched} ack={kill_acknowledged} join={writer1_join:?})",
                target.global_offset
            ),
        });
    }
    if let Err(refusal) = close1_res {
        assertion_failures.push(A2AssertionFailure {
            assertion: 8,
            refusal_code: refusal.code(),
            exit_code: refusal.exit_code(),
            detail: format!(
                "seed={seed} offset={}: phase1 close check failed: {refusal}",
                target.global_offset
            ),
        });
    }

    // Assertion 7: fault MUST be surfaced as typed `StoreIo` matching expected op (never swallowed).
    let faults_fired = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .total_faults_injected();
    let expected_fault_count = if matches!(
        planted_bug,
        Some(A2PlantedBug::EarlyHeadPublish | A2PlantedBug::WrongCrcSpan)
    ) {
        0
    } else {
        1
    };
    if fault_surfaced_op != Some(target.expected_fault_op) || faults_fired != expected_fault_count {
        assertion_failures.push(A2AssertionFailure {
            assertion: 7,
            refusal_code: 235,
            exit_code: 8,
            detail: format!(
                "seed={seed} offset={}: expected StoreIo op '{}' (faults={expected_fault_count}) for {}, got {:?} (faults={faults_fired})",
                target.global_offset,
                target.expected_fault_op,
                target.fault_kind.as_str(),
                fault_surfaced_op
            ),
        });
    }

    // ------------------------------------------------------------------------
    // Phase 2: Crash restart, recovery, Assertions 1–5 & prefix-corruption quarantine check
    // ------------------------------------------------------------------------
    let mut ledger_sink = NoopTraceSink;
    let (
        recovered_seq,
        recovered_count,
        tail_bytes_abandoned,
        prefix_corruption_quarantined_235,
        pre_continue_image,
    ) = {
        let mut s = store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        s.simulate_crash_restart();

        // Planted bug `forged-head`: tamper the persisted CommittedHead MAC before recovery!
        if planted_bug == Some(A2PlantedBug::ForgedHead)
            && let Ok(Some(mut head)) = s.read_committed_head(WorldKind::Sim, CellId::Custody)
        {
            let mut mac_bytes = *head.mac.as_bytes();
            mac_bytes[0] ^= 0xFF;
            head.mac = Tag::from_bytes(mac_bytes);
            s.overwrite_committed_head_raw(head);
        }

        // Planted bugs `in-place-repair` and `truncate-inside-prefix`: corrupt a committed-prefix
        // byte, simulate the buggy recovery behavior, and verify our assertions kill it!
        if matches!(
            planted_bug,
            Some(A2PlantedBug::InPlaceRepair | A2PlantedBug::TruncateInsidePrefix)
        ) {
            let mut raw = s.raw_segment_bytes();
            let corrupt_pos = SEGMENT_HEADER_LEN + 4;
            if corrupt_pos < raw.len() {
                raw[corrupt_pos] ^= 0x5A;
                s.set_raw_segment_bytes(raw.clone());
                let raw_corrupt = raw;

                match planted_bug {
                    Some(A2PlantedBug::InPlaceRepair) => {
                        // Buggy recovery "repairs" the corrupt byte in place instead of quarantining 235!
                        let mut repaired = raw_corrupt.clone();
                        repaired[corrupt_pos] ^= 0x5A;
                        s.set_raw_segment_bytes(repaired);
                        let after = s.raw_segment_bytes();
                        // Assertion 3 catches BOTH missing 235 quarantine AND mutated corrupt bytes!
                        if s.quarantine_info(WorldKind::Sim, CellId::Custody).is_none()
                            || after != raw_corrupt
                        {
                            assertion_failures.push(A2AssertionFailure {
                                assertion: 3,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} offset={}: planted in-place-repair mutated committed-prefix byte without 235 quarantine",
                                    target.global_offset
                                ),
                            });
                        }
                    }
                    Some(A2PlantedBug::TruncateInsidePrefix) => {
                        // Buggy recovery silently truncates to the prior good frame inside the committed prefix!
                        let trunc_len = layouts[0].chunk_len;
                        let truncated = raw_corrupt[..trunc_len.min(raw_corrupt.len())].to_vec();
                        s.set_raw_segment_bytes(truncated);
                        if s.quarantine_info(WorldKind::Sim, CellId::Custody).is_none()
                            || s.raw_segment_bytes() != raw_corrupt
                        {
                            assertion_failures.push(A2AssertionFailure {
                                assertion: 3,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} offset={}: planted truncate-inside-prefix truncated committed prefix instead of 235 quarantine",
                                    target.global_offset
                                ),
                            });
                        }
                    }
                    _ => {}
                }
            }
        }

        let pre_recover_len = s.raw_segment_bytes().len();
        let rec_res = recover_cell(&mut *s, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink);

        let (rec_seq, rec_count, abandoned, mut corr_quarantined) = match rec_res {
            Ok(rec) => {
                // Assertion 2: abandoned tail accounted for and raw segment equals committed_end_offset.
                let post_recover_bytes = s.raw_segment_bytes();
                let expected_abandoned = pre_recover_len.saturating_sub(rec.committed_end_offset);
                if rec.abandoned_tail_bytes != expected_abandoned
                    || post_recover_bytes.len() != rec.committed_end_offset
                {
                    assertion_failures.push(A2AssertionFailure {
                        assertion: 2,
                        refusal_code: 235,
                        exit_code: 8,
                        detail: format!(
                            "seed={seed} offset={}: tail abandonment mismatch (abandoned={}, expected={expected_abandoned}, post_len={}, committed_end={})",
                            target.global_offset,
                            rec.abandoned_tail_bytes,
                            post_recover_bytes.len(),
                            rec.committed_end_offset
                        ),
                    });
                }

                // Assertion 7 (ENOSPC half): committed prefix bytes prior to fault remained intact.
                if target.fault_kind == A2FaultKind::Enospc
                    && !post_recover_bytes.starts_with(&committed_prefix_bytes_before_fault)
                {
                    assertion_failures.push(A2AssertionFailure {
                        assertion: 7,
                        refusal_code: 235,
                        exit_code: 8,
                        detail: format!(
                            "seed={seed} offset={}: ENOSPC altered committed prefix bytes",
                            target.global_offset
                        ),
                    });
                }

                // Assertion 5: CommittedHead MAC verifies under external cell MAC key.
                if let Some(head) = rec.recovered_head {
                    let mac_ok = s
                        .cell_mac_key(WorldKind::Sim, CellId::Custody)
                        .is_some_and(|k| head.verify_mac(&k, WorldKind::Sim));
                    if !mac_ok {
                        assertion_failures.push(A2AssertionFailure {
                            assertion: 5,
                            refusal_code: 235,
                            exit_code: 8,
                            detail: format!(
                                "seed={seed} offset={}: CommittedHead MAC failed verification",
                                target.global_offset
                            ),
                        });
                    }
                }

                // Re-verify post-recovery has 0 uncommitted tail and matches exact prefix of N=64 sequence.
                let ver_res =
                    verify_cell(&mut *s, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink);
                let records_res = LedgerReader::new(WorldKind::Sim).read_committed_records(
                    &mut *s,
                    CellId::Custody,
                    &mut ledger_sink,
                );
                let count = match (ver_res, records_res) {
                    (Ok(ver), Ok(records)) => {
                        if ver.uncommitted_tail_bytes != 0 {
                            assertion_failures.push(A2AssertionFailure {
                                assertion: 2,
                                refusal_code: 235,
                                exit_code: 8,
                                detail: format!(
                                    "seed={seed} offset={}: post-recovery verify still saw {} uncommitted tail byte(s)",
                                    target.global_offset, ver.uncommitted_tail_bytes
                                ),
                            });
                        }
                        check_prefix_and_no_loss_or_dup(
                            seed,
                            target.global_offset,
                            &records,
                            &acked_seqs,
                            &expected_digests,
                            &expected_kinds,
                            &expected_deps,
                            &mut assertion_failures,
                        );
                        records.len()
                    }
                    (Err(e), _) | (_, Err(e)) => {
                        assertion_failures.push(A2AssertionFailure {
                            assertion: 1,
                            refusal_code: 235,
                            exit_code: 8,
                            detail: format!(
                                "seed={seed} offset={}: post-recovery verify/read failed: {e}",
                                target.global_offset
                            ),
                        });
                        0
                    }
                };

                // Assertion 3 (live committed-prefix corruption probe on a cloned store image):
                // flip a length or CRC byte INSIDE the committed prefix and verify `235` quarantine
                // with raw bytes preserved completely untouched!
                let quarantined_ok = if count > 0 && planted_bug.is_none() {
                    verify_committed_prefix_corruption_quarantines(&s, seed, &target, &layouts)
                } else {
                    true
                };
                if !quarantined_ok {
                    assertion_failures.push(A2AssertionFailure {
                        assertion: 3,
                        refusal_code: 235,
                        exit_code: 8,
                        detail: format!(
                            "seed={seed} offset={}: committed-prefix corruption failed to quarantine with 235 or mutated raw bytes",
                            target.global_offset
                        ),
                    });
                }

                (
                    rec.recovered_head.map(|h| h.seq),
                    count,
                    rec.abandoned_tail_bytes,
                    quarantined_ok,
                )
            }
            Err(e) => {
                let code = match e {
                    LedgerRefusal::DigestMismatch { .. } => 235,
                    _ => 235,
                };
                assertion_failures.push(A2AssertionFailure {
                    assertion: 1,
                    refusal_code: code,
                    exit_code: 8,
                    detail: format!(
                        "seed={seed} offset={}: recover_cell refused with {e}",
                        target.global_offset
                    ),
                });
                (None, 0, 0, matches!(e, LedgerRefusal::DigestMismatch { quarantined: true, .. }))
            }
        };

        if matches!(
            planted_bug,
            Some(A2PlantedBug::InPlaceRepair | A2PlantedBug::TruncateInsidePrefix)
        ) {
            corr_quarantined = false;
        }

        let img = s.snapshot_image()?;
        (rec_seq, rec_count, abandoned, corr_quarantined, img)
    };

    // ------------------------------------------------------------------------
    // Phase 3: Restart in a fresh `LabRuntime` and continue appending `next_seq..64` (Assertion 6)
    // ------------------------------------------------------------------------
    let mut oracles_combined = oracles1;
    let mut quiescent_both = report1.quiescent;
    let mut final_count = recovered_count;
    let mut p2_digest = Digest32::from_bytes([0u8; 32]);

    if assertion_failures.is_empty() && planted_bug.is_none() {
        let mut lab2 = LabRuntime::new(
            LabConfig::new(seed ^ 0xA2_C0_11_7E).panic_on_cancellation_violation(false),
        );
        let root2 = lab2.state.create_root_region(Budget::INFINITE);
        let authority2 = lab2
            .state
            .create_child_region(root2, Budget::INFINITE)
            .map_err(|e| {
                LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("a2 phase3 create AuthorityRegion failed: {e:?}"),
                })
            })?;
        let custody_region2 = lab2
            .state
            .create_child_region(authority2, Budget::INFINITE)
            .map_err(|e| {
                LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("a2 phase3 create LedgerWriter{{custody}} failed: {e:?}"),
                })
            })?;

        let store_p2 = Arc::clone(&store);
        let err_p2: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let err_p2_w = Arc::clone(&err_p2);
        let reqs_p2 = requests;

        let (writer_task2, _wh2) = lab2
            .state
            .create_task(custody_region2, Budget::INFINITE, async move {
                let mut ledger_sink = NoopTraceSink;
                let mut writer = {
                    let mut s = store_p2
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    match LedgerWriter::open(
                        &mut *s,
                        WorldKind::Sim,
                        CellId::Custody,
                        0,
                        &mut ledger_sink,
                    ) {
                        Ok(w) => w,
                        Err(e) => {
                            *err_p2_w
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                                Some(format!("a2 phase3 reopen failed: {e}"));
                            return;
                        }
                    }
                };
                let start_seq = writer.next_seq() as usize;
                for req in reqs_p2.into_iter().skip(start_seq) {
                    YieldOnce::new().await;
                    let res = {
                        let mut s = store_p2
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        writer.append(&mut *s, req, &mut ledger_sink)
                    };
                    if let Err(e) = res {
                        *err_p2_w
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) =
                            Some(format!("a2 phase3 continue append failed: {e}"));
                        return;
                    }
                }
                let mut s = store_p2
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Err(e) = writer.close(&mut *s) {
                    *err_p2_w
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(format!("a2 phase3 close failed: {e}"));
                }
            })
            .map_err(|e| {
                LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("a2 phase3 create continue task failed: {e:?}"),
                })
            })?;
        lab2.scheduler.lock().schedule(writer_task2, 0);

        let report2 = lab2.run_until_quiescent_with_report();
        let oracles2 = extract_12_fed_oracles(&report2)?;
        let close2_res = close_lab_region_checked(
            &lab2,
            custody_region2,
            "LedgerWriter{custody}",
            report2.quiescent,
            sink,
        );
        quiescent_both = quiescent_both && report2.quiescent;
        p2_digest = compute_fdc_trace_digest(LabSuite::A2, seed, &lab2, b"p2-continue");
        drop(lab2);

        // Merge 12 fed oracles across phase 1 (killed runtime) and phase 3 (restarted runtime).
        for (o1, o2) in oracles_combined.iter_mut().zip(oracles2.iter()) {
            o1.ok = o1.ok && o2.ok;
            o1.violation = match (&o1.violation, &o2.violation) {
                (Some(a), Some(b)) => Some(format!("kill: {a}; continue: {b}")),
                (Some(a), None) => Some(format!("kill: {a}")),
                (None, Some(b)) => Some(format!("continue: {b}")),
                (None, None) => None,
            };
        }

        if let Err(refusal) = close2_res {
            assertion_failures.push(A2AssertionFailure {
                assertion: 8,
                refusal_code: refusal.code(),
                exit_code: refusal.exit_code(),
                detail: format!(
                    "seed={seed} offset={}: phase3 close check failed: {refusal}",
                    target.global_offset
                ),
            });
        }
        if let Some(err) = err_p2
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
        {
            assertion_failures.push(A2AssertionFailure {
                assertion: 6,
                refusal_code: 235,
                exit_code: 8,
                detail: format!("seed={seed} offset={}: {err}", target.global_offset),
            });
        } else {
            let mut s = store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let ver_final =
                verify_cell(&mut *s, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink);
            let recs_final = LedgerReader::new(WorldKind::Sim).read_committed_records(
                &mut *s,
                CellId::Custody,
                &mut ledger_sink,
            );
            match (ver_final, recs_final) {
                (Ok(ver), Ok(records)) => {
                    final_count = records.len();
                    if final_count != A2_SCRIPTED_EVENT_COUNT
                        || ver.record_count != A2_SCRIPTED_EVENT_COUNT as u64
                        || ver.uncommitted_tail_bytes != 0
                    {
                        assertion_failures.push(A2AssertionFailure {
                            assertion: 6,
                            refusal_code: 235,
                            exit_code: 8,
                            detail: format!(
                                "seed={seed} offset={}: end-to-end continued chain count {final_count} != {A2_SCRIPTED_EVENT_COUNT} (tail={})",
                                target.global_offset, ver.uncommitted_tail_bytes
                            ),
                        });
                    }
                    let all_seqs: Vec<u64> = (0..(A2_SCRIPTED_EVENT_COUNT as u64)).collect();
                    check_prefix_and_no_loss_or_dup(
                        seed,
                        target.global_offset,
                        &records,
                        &all_seqs,
                        &expected_digests,
                        &expected_kinds,
                        &expected_deps,
                        &mut assertion_failures,
                    );
                }
                (Err(e), _) | (_, Err(e)) => {
                    assertion_failures.push(A2AssertionFailure {
                        assertion: 6,
                        refusal_code: 235,
                        exit_code: 8,
                        detail: format!(
                            "seed={seed} offset={}: final end-to-end verify failed: {e}",
                            target.global_offset
                        ),
                    });
                }
            }
        }
    }

    // Assertion 8: all 12 fed oracles (`E110`) clean.
    if oracles_combined.len() != FED_ORACLE_NAMES.len() {
        assertion_failures.push(A2AssertionFailure {
            assertion: 8,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} offset={}: expected {} fed oracles, got {}",
                target.global_offset,
                FED_ORACLE_NAMES.len(),
                oracles_combined.len()
            ),
        });
    }
    for oracle in &oracles_combined {
        if !oracle.ok {
            assertion_failures.push(A2AssertionFailure {
                assertion: 8,
                refusal_code: 518,
                exit_code: 6,
                detail: format!(
                    "seed={seed} offset={}: fed oracle '{}' failed: {}",
                    target.global_offset,
                    oracle.name,
                    oracle.violation.as_deref().unwrap_or("violation")
                ),
            });
        }
    }

    let final_image = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .snapshot_image()?;

    let all_oracles_ok = oracles_combined.iter().all(|o| o.ok);
    let passed = quiescent_both
        && all_oracles_ok
        && assertion_failures.is_empty()
        && (planted_bug.is_some() || final_count == A2_SCRIPTED_EVENT_COUNT);

    let mut digest_preimage = Vec::with_capacity(160);
    digest_preimage.extend_from_slice(b"FDCARE-LAB-A2-SEED-V1\0");
    digest_preimage.extend_from_slice(PINNED_ASUPERSYNC_VERSION.as_bytes());
    digest_preimage.push(0);
    digest_preimage.extend_from_slice(&seed.to_le_bytes());
    digest_preimage.extend_from_slice(&(target.global_offset as u64).to_le_bytes());
    digest_preimage.extend_from_slice(p1_digest.as_bytes());
    digest_preimage.extend_from_slice(p2_digest.as_bytes());
    digest_preimage.extend_from_slice(pre_continue_image.image_digest.as_bytes());
    digest_preimage.extend_from_slice(final_image.image_digest.as_bytes());
    let trace_digest = Digest32::blake3(&digest_preimage);

    let replay_cmd = match planted_bug {
        Some(bug) => format!(
            "xtask lab-run --suite a2 --seed {seed} # planted={} offset={} region={} fault={}",
            bug.as_str(),
            target.global_offset,
            target.region.name(),
            target.fault_kind.as_str()
        ),
        None => format!("xtask lab-run --suite a2 --seed {seed}"),
    };
    let failure_reason = if passed {
        None
    } else {
        let first_msg = assertion_failures
            .first()
            .map_or("a2 assertion failed", |f| f.detail.as_str());
        Some(format!(
            "a2 failed at seed {seed} offset {} ({}/{}): {first_msg}; replay: {replay_cmd}",
            target.global_offset,
            target.region.name(),
            target.fault_kind.as_str()
        ))
    };

    let first_refusal = assertion_failures
        .first()
        .map(|f| (f.refusal_code, f.exit_code));
    sink.emit(RuntimeTraceEvent {
        event: if passed {
            "lab_a2_seed_passed"
        } else {
            "lab_a2_seed_failed"
        },
        component: "fdcare-runtime::lab_a2",
        id: format!(
            "a2:seed={seed}:off={}:{}:{}",
            target.global_offset,
            target.region.name(),
            target.fault_kind.as_str()
        ),
        digest: Some(trace_digest),
        refusal_code: first_refusal.map(|(c, _)| c),
        exit_code: first_refusal.map(|(_, e)| e),
        detail: format!(
            "recovered_count={recovered_count} abandoned_tail={tail_bytes_abandoned} final_count={final_count} image={}",
            final_image.image_digest.to_hex()
        ),
    });

    Ok(A2SeedReport {
        seed,
        target,
        planted_bug,
        fault_surfaced_op,
        recovered_seq,
        recovered_count,
        tail_bytes_abandoned,
        prefix_corruption_quarantined_235,
        final_count,
        quiescent: quiescent_both,
        oracles: oracles_combined,
        assertion_failures,
        pre_continue_image,
        final_image,
        trace_digest,
        replay_cmd,
        failure_reason,
        passed,
    })
}

/// Run clean `GATE-AS-RUN-01 (a2)` for a single deterministic `seed`.
pub fn run_a2_seed(
    seed: u64,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<A2SeedReport, LabHarnessError> {
    run_a2_seed_internal(seed, None, sink)
}

/// Run one of the planted negative fixtures (`early-head-publish`, `wrong-crc-span`,
/// `in-place-repair`, `truncate-inside-prefix`, `forged-head`, `kill-without-recovery-leak`)
/// proving the suite catches it and reports failing seed, offset, and replay command.
pub fn run_a2_seed_with_defect(
    seed: u64,
    bug: A2PlantedBug,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<A2SeedReport, LabHarnessError> {
    run_a2_seed_internal(seed, Some(bug), sink)
}

/// Run `GATE-AS-RUN-01 (a2)` across an inclusive range of seeds (`0..=999`), recording
/// the exact coverage histogram across all 6 structural regions and all 3 fault kinds.
pub fn run_a2_batch(
    seed_start: u64,
    seed_end_inclusive: u64,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<A2BatchReport, LabHarnessError> {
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
    let mut total_tail_bytes_abandoned = 0usize;
    let mut histogram = A2CoverageHistogram::default();
    let mut distinct_offsets = BTreeSet::new();

    let mut digest_preimage = Vec::with_capacity(64 + total_seeds * 72);
    digest_preimage.extend_from_slice(b"FDCARE-LAB-A2-BATCH-V1\0");
    digest_preimage.extend_from_slice(&seed_start.to_le_bytes());
    digest_preimage.extend_from_slice(&seed_end_inclusive.to_le_bytes());

    for seed in seed_start..=seed_end_inclusive {
        let rep = run_a2_seed(seed, sink)?;
        if rep.passed {
            passed_seeds = passed_seeds.saturating_add(1);
        } else {
            failed_seeds = failed_seeds.saturating_add(1);
        }
        total_tail_bytes_abandoned =
            total_tail_bytes_abandoned.saturating_add(rep.tail_bytes_abandoned);
        histogram.region_counts[rep.target.region.ordinal()] += 1;
        histogram.fault_kind_counts[rep.target.fault_kind.ordinal()] += 1;
        distinct_offsets.insert(rep.target.global_offset);

        digest_preimage.extend_from_slice(&seed.to_le_bytes());
        digest_preimage.extend_from_slice(rep.trace_digest.as_bytes());
        digest_preimage.extend_from_slice(rep.final_image.image_digest.as_bytes());
        reports.push(rep);
    }
    histogram.distinct_global_offsets = distinct_offsets.len();
    let batch_digest = Digest32::blake3(&digest_preimage);

    Ok(A2BatchReport {
        seed_start,
        seed_end_inclusive,
        total_seeds,
        passed_seeds,
        failed_seeds,
        total_tail_bytes_abandoned,
        histogram,
        batch_digest,
        reports,
    })
}

/// Run a clean fault-free `N = 64` append sequence on `seed` to obtain the reference Store image
/// for bit-identical replay comparison (`FrostyBrook #40528`).
pub fn build_clean_reference_a2_store_image(
    seed: u64,
) -> Result<A2StoreImageSnapshot, LabHarnessError> {
    let reqs = build_a2_custody_sequence(seed)?;
    let mut store = A2FaultStore::new(seed);
    let mut sink = NoopTraceSink;
    let mut writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 0, &mut sink)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    for req in reqs {
        writer
            .append(&mut store, req, &mut sink)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    }
    writer
        .close(&mut store)
        .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    store.snapshot_image()
}

// ============================================================================
// Verification Helpers (Assertions 1, 3, 4) & JSON Helpers
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn check_prefix_and_no_loss_or_dup(
    seed: u64,
    global_offset: usize,
    records: &[LedgerRecord],
    acked_seqs: &[u64],
    expected_digests: &[Digest32],
    expected_kinds: &[RecordKind],
    expected_deps: &[Vec<(CellId, u64)>],
    failures: &mut Vec<A2AssertionFailure>,
) {
    if records.len() > A2_SCRIPTED_EVENT_COUNT {
        failures.push(A2AssertionFailure {
            assertion: 1,
            refusal_code: 235,
            exit_code: 8,
            detail: format!(
                "seed={seed} offset={global_offset}: recovered {} records > max {A2_SCRIPTED_EVENT_COUNT}",
                records.len()
            ),
        });
    }
    let mut seen_bodies = BTreeSet::new();
    let mut prev_digest = GENESIS_PREV;
    for (idx, r) in records.iter().enumerate() {
        if r.seq != idx as u64 {
            failures.push(A2AssertionFailure {
                assertion: 1,
                refusal_code: 235,
                exit_code: 8,
                detail: format!(
                    "seed={seed} offset={global_offset}: non-contiguous seq {} at index {idx}",
                    r.seq
                ),
            });
        }
        if r.prev != prev_digest {
            failures.push(A2AssertionFailure {
                assertion: 1,
                refusal_code: 235,
                exit_code: 8,
                detail: format!(
                    "seed={seed} offset={global_offset}: broken prev link at seq {}",
                    r.seq
                ),
            });
        }
        if idx < A2_SCRIPTED_EVENT_COUNT
            && (r.body != expected_digests[idx]
                || r.kind != expected_kinds[idx]
                || r.deps != expected_deps[idx])
        {
            failures.push(A2AssertionFailure {
                assertion: 1,
                refusal_code: 235,
                exit_code: 8,
                detail: format!(
                    "seed={seed} offset={global_offset}: seq={idx} diverged from intended custody prefix"
                ),
            });
        }
        if !seen_bodies.insert(r.body) {
            failures.push(A2AssertionFailure {
                assertion: 4,
                refusal_code: 235,
                exit_code: 8,
                detail: format!(
                    "seed={seed} offset={global_offset}: duplicate custody event body at seq {}",
                    r.seq
                ),
            });
        }
        if let Ok(rec_bytes) = r.to_canonical_bytes() {
            prev_digest = record_bytes_digest(&rec_bytes);
        }
    }
    for &acked in acked_seqs {
        let ok = records.get(acked as usize).is_some_and(|r| {
            r.seq == acked && r.body == expected_digests[acked as usize]
        });
        if !ok {
            failures.push(A2AssertionFailure {
                assertion: 4,
                refusal_code: 235,
                exit_code: 8,
                detail: format!(
                    "seed={seed} offset={global_offset}: acknowledged event seq={acked} lost on restart (count={})",
                    records.len()
                ),
            });
        }
    }
}

/// Assertion 3 probe on a cloned store image: corrupt either a frame length byte or a frame
/// CRC byte strictly INSIDE the committed prefix and confirm `recover_cell` returns
/// `LedgerRefusal::DigestMismatch { quarantined: true, .. }` (`235`, exit `8`) while keeping
/// all raw segment bytes byte-for-byte untouched!
fn verify_committed_prefix_corruption_quarantines(
    store: &A2FaultStore,
    seed: u64,
    _target: &A2KillTarget,
    layouts: &[A2EventByteLayout],
) -> bool {
    let mut cloned = store.clone();
    let raw_before = cloned.raw_segment_bytes();
    if raw_before.len() < layouts[0].chunk_len {
        return false;
    }
    // Alternate between corrupting the frame `len` prefix and the frame `crc32c` trailer inside seq=0.
    let flip_offset = if seed.is_multiple_of(2) {
        layouts[0].len_field_start
    } else {
        layouts[0].crc_start
    };
    if !cloned.flip_segment_byte(flip_offset, 0x80) {
        return false;
    }
    let raw_corrupted = cloned.raw_segment_bytes();

    let mut sink = NoopTraceSink;
    let res = recover_cell(&mut cloned, WorldKind::Sim, CellId::Custody, 0, &mut sink);
    let quarantined_err = matches!(
        res,
        Err(LedgerRefusal::DigestMismatch {
            quarantined: true,
            ..
        })
    );
    let quarantine_recorded = cloned
        .quarantine_info(WorldKind::Sim, CellId::Custody)
        .is_some();
    let bytes_untouched = cloned.raw_segment_bytes() == raw_corrupted;

    quarantined_err && quarantine_recorded && bytes_untouched
}

fn push_region_histogram_json(out: &mut String, counts: &[usize; A2_STRUCTURAL_REGION_COUNT]) {
    out.push('{');
    for (i, region) in A2StructuralRegion::ALL.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(region.name());
        out.push_str("\":");
        out.push_str(&counts[i].to_string());
    }
    out.push('}');
}

fn push_fault_histogram_json(out: &mut String, counts: &[usize; 3]) {
    out.push('{');
    for (i, kind) in A2FaultKind::ALL.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(kind.as_str());
        out.push_str("\":");
        out.push_str(&counts[i].to_string());
    }
    out.push('}');
}

// ============================================================================
// Unit Tests (`unit:fdcare-runtime::lab_a2`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::VecRuntimeTraceSink;

    #[test]
    fn offset_coverage_histogram_covers_all_six_structural_regions_and_1000_distinct_offsets() {
        let hist = compute_a2_offset_histogram(0, 999).expect("compute histogram 0..=999");
        assert_eq!(
            hist.distinct_global_offsets, 1_000,
            "seeds 0..=999 must yield 1,000 strictly distinct byte offsets"
        );
        assert!(
            hist.all_regions_covered(),
            "every structural region must be covered: {:?}",
            hist.region_counts
        );
        assert!(
            hist.all_fault_kinds_covered(),
            "every fault kind must be reachable: {:?}",
            hist.fault_kind_counts
        );
        // Golden exact stratified region coverage histogram over 0..=999.
        assert_eq!(hist.region_counts, A2_REGION_QUOTAS_1000);
        // Every fault kind must have >= 300 seeds across 0..=999.
        assert!(
            hist.fault_kind_counts[A2FaultKind::TornWrite.ordinal()] >= 300
                && hist.fault_kind_counts[A2FaultKind::FsyncError.ordinal()] >= 300
                && hist.fault_kind_counts[A2FaultKind::Enospc.ordinal()] >= 300,
            "fault kind counts must be well-balanced: {:?}",
            hist.fault_kind_counts
        );
    }

    #[test]
    fn identical_seed_produces_byte_identical_store_images_and_matches_clean_replay() {
        let mut sink = VecRuntimeTraceSink::new();
        for seed in [0_u64, 7_u64, 42_u64] {
            let r1 = run_a2_seed(seed, &mut sink).expect("a2 seed run 1");
            let r2 = run_a2_seed(seed, &mut sink).expect("a2 seed run 2");
            assert!(r1.passed, "seed {seed} failed: {:?}", r1.failure_reason);
            assert!(r1.quiescent);
            assert_eq!(r1.final_count, A2_SCRIPTED_EVENT_COUNT);
            assert_eq!(r1.oracles.len(), 12);
            assert!(r1.oracles.iter().all(|o| o.ok));

            // Identical seed -> byte-identical Store images (both pre-continue and final!) and trace digest.
            assert_eq!(
                r1.pre_continue_image, r2.pre_continue_image,
                "seed {seed} pre-continue Store image must be byte-identical"
            );
            assert_eq!(
                r1.final_image, r2.final_image,
                "seed {seed} final Store image must be byte-identical"
            );
            assert_eq!(r1.trace_digest, r2.trace_digest);

            // Bit-identical replay proof: post-kill-recovery-continue segment & CommittedHead
            // match an uninterrupted clean 64-event run byte-for-byte!
            let clean = build_clean_reference_a2_store_image(seed).expect("clean ref image");
            assert_eq!(
                r1.final_image.segment_bytes, clean.segment_bytes,
                "seed {seed} recovered+continued segment bytes must be bit-identical to clean run"
            );
            assert_eq!(
                r1.final_image.committed_head_bytes, clean.committed_head_bytes,
                "seed {seed} recovered+continued CommittedHead must be bit-identical to clean run"
            );
        }
    }

    #[test]
    fn all_negative_defect_controls_are_killed_with_seed_offset_and_replay_command() {
        let mut sink = VecRuntimeTraceSink::new();
        for (idx, bug) in A2PlantedBug::ALL.iter().enumerate() {
            let seed = 50 + idx as u64;
            let rep = run_a2_seed_with_defect(seed, *bug, &mut sink)
                .unwrap_or_else(|e| panic!("planted bug {} errored: {e}", bug.as_str()));
            assert!(
                !rep.passed,
                "planted bug {} MUST fail a2 at seed {seed}",
                bug.as_str()
            );
            assert!(
                !rep.assertion_failures.is_empty(),
                "planted bug {} must record structured assertion failure(s)",
                bug.as_str()
            );
            assert!(
                rep.replay_cmd.contains(&format!("--seed {seed}"))
                    && rep.replay_cmd.contains(&format!("offset={}", rep.target.global_offset))
                    && rep.replay_cmd.contains(bug.as_str()),
                "planted bug {} replay_cmd missing seed/offset/bug: {}",
                bug.as_str(),
                rep.replay_cmd
            );

            match bug {
                A2PlantedBug::EarlyHeadPublish
                | A2PlantedBug::WrongCrcSpan
                | A2PlantedBug::ForgedHead => {
                    assert!(
                        rep.assertion_failures.iter().any(|f| f.refusal_code == 235),
                        "bug {} must trigger refusal 235, got {:?}",
                        bug.as_str(),
                        rep.assertion_failures
                    );
                }
                A2PlantedBug::InPlaceRepair | A2PlantedBug::TruncateInsidePrefix => {
                    assert!(
                        rep.assertion_failures
                            .iter()
                            .any(|f| f.assertion == 3 && f.refusal_code == 235),
                        "bug {} must fail Assertion 3 (235), got {:?}",
                        bug.as_str(),
                        rep.assertion_failures
                    );
                }
                A2PlantedBug::KillWithoutRecoveryLeak => {
                    assert!(!rep.quiescent, "unrecovered kill leak must prevent quiescence");
                    assert!(
                        rep.assertion_failures.iter().any(|f| f.refusal_code == 518),
                        "unrecovered kill leak must trip 518, got {:?}",
                        rep.assertion_failures
                    );
                    let failed = rep.failed_oracle_names();
                    assert!(
                        failed.contains(&"task_leak") && failed.contains(&"quiescence"),
                        "unrecovered kill leak must trip task_leak & quiescence oracles, got {failed:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn committed_prefix_corruption_yields_235_quarantine_and_keeps_raw_bytes_untouched() {
        let seed = 13_u64;
        let reqs = build_a2_custody_sequence(seed).expect("sequence");
        let layouts = compute_a2_stream_layout(seed).expect("layouts");
        let mut store = A2FaultStore::new(seed);
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 0, &mut sink)
                .expect("open");
        for req in reqs.into_iter().take(4) {
            writer.append(&mut store, req, &mut sink).expect("append");
        }
        writer.close(&mut store).expect("close");

        // Test BOTH length corruption AND CRC corruption inside committed prefix.
        for (label, offset) in [
            ("len_byte", layouts[1].segment_start_offset + layouts[1].len_field_start),
            ("crc_byte", layouts[2].segment_start_offset + layouts[2].crc_start),
        ] {
            let mut corrupted = store.clone();
            assert!(corrupted.flip_segment_byte(offset, 0xFF));
            let snapshot_corrupt = corrupted.raw_segment_bytes();

            let err = recover_cell(&mut corrupted, WorldKind::Sim, CellId::Custody, 0, &mut sink)
                .expect_err("corruption inside committed prefix MUST fail recover_cell");
            assert!(
                matches!(err, LedgerRefusal::DigestMismatch { quarantined: true, .. }),
                "{label}: expected 235 DigestMismatch quarantined=true, got {err:?}"
            );
            assert!(
                corrupted.quarantine_info(WorldKind::Sim, CellId::Custody).is_some(),
                "{label}: cell must be marked quarantined"
            );
            assert_eq!(
                corrupted.raw_segment_bytes(),
                snapshot_corrupt,
                "{label}: raw segment bytes MUST remain completely untouched (never repaired in place)"
            );
        }
    }

    #[test]
    fn all_six_structural_regions_pass_live_kill_recovery_and_jsonl_fields() {
        let mut sink = VecRuntimeTraceSink::new();
        let layouts = compute_a2_stream_layout(0).expect("layouts");
        let mut hit_regions = BTreeSet::new();
        for seed in 0..=150_u64 {
            let t = seed_to_a2_kill_target(seed, &layouts).expect("target");
            if hit_regions.insert(t.region) {
                let rep = run_a2_seed(seed, &mut sink).expect("a2 seed");
                assert!(
                    rep.passed,
                    "region={} seed={seed} failed: {:?}",
                    t.region.name(),
                    rep.failure_reason
                );
                let jsonl = rep.to_jsonl();
                for key in [
                    "\"seed\":",
                    "\"offset\":",
                    "\"fault_kind\":",
                    "\"recovered_seq\":",
                    "\"tail_bytes_abandoned\":",
                    "\"verdict\":\"pass\"",
                    "\"replay_cmd\":",
                ] {
                    assert!(jsonl.contains(key), "missing {key} in {jsonl}");
                }
            }
            if hit_regions.len() == A2_STRUCTURAL_REGION_COUNT {
                break;
            }
        }
        assert_eq!(
            hit_regions.len(),
            A2_STRUCTURAL_REGION_COUNT,
            "must exercise all 6 structural regions live"
        );
    }
}
