//! Deterministic as-of replay, rebuildable projections, divergence detection (`236`),
//! and projection-as-authority guards (`243`) for `fdcare-ledger` (plan §12.4–§12.6, `BD-031`).
//!
//! # Layer law (S1)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero `serde`, zero `asupersync`, zero direct
//! OS I/O, zero `HashMap` iteration feeding any digest (`BTreeMap`/`BTreeSet` only).
//!
//! # Invariants enforced here
//!
//! - **INV-LEDGER-2:** Projections are rebuildable strictly from committed ledger records at
//!   a dependency-closed [`Anchor`]; every answer states its high-water mark, and consulting a
//!   projection directly as authority refuses `243 ProjectionAsAuthority` (exit `3`).
//! - **INV-DET-1:** Replaying the same committed ledger records at the same anchor yields a
//!   bit-identical output digest; any divergence refuses `236 ReplayDivergence` (exit `8`),
//!   naming the first diverging kernel and its [`DeterminismClass`].

use std::collections::BTreeMap;

use fdcare_core::ids::{AnchorRef, Digest32, WorldKind};
use fdcare_core::kernelctl::{DeterminismClass, KernelId};
use fdcare_core::lift::hash::Blake3;

pub mod certified;

use crate::cas::read_cas_verified;
use crate::ledger::{
    Anchor, CellId, CommitDecision, LedgerReader, LedgerRecord, LedgerRefusal, LedgerTraceEvent,
    PlannedOpEnvelope, RecordKind, RegistrationPayload, ResolutionPayload, Store, TraceSink,
};

const REPLAY_COMBINED_DOMAIN: &[u8] = b"FDCARE-REPLAY-RESULT-V1\0";
const CUSTODY_PROJ_DOMAIN: &[u8] = b"FDCARE-PROJ-CUSTODY-V1\0";
const FORECAST_PROJ_DOMAIN: &[u8] = b"FDCARE-PROJ-FORECAST-V1\0";
const OPS_PROJ_DOMAIN: &[u8] = b"FDCARE-PROJ-OPS-V1\0";
const AUTHORITY_BASIS_DOMAIN: &[u8] = b"FDCARE-LEDGER-AUTHORITY-V1\0";

// ============================================================================
// ReplayKernel Trait & ReplayResult (INV-LEDGER-2, INV-DET-1, refusal 236)
// ============================================================================

/// Pure, `Cx`-free deterministic projection kernel executed during [`replay_at_anchor`].
pub trait ReplayKernel {
    /// Registered or canonical kernel identifier (named on `236 ReplayDivergence`).
    fn kernel_id(&self) -> &KernelId;

    /// Determinism class of this kernel (named on `236 ReplayDivergence`).
    fn determinism_class(&self) -> DeterminismClass;

    /// Fold one verified committed ledger record and its verified CAS body into projection state.
    fn apply_record(
        &mut self,
        record: &LedgerRecord,
        body_bytes: &[u8],
    ) -> Result<(), LedgerRefusal>;

    /// Compute the canonical BLAKE3 digest of the kernel's rebuilt state.
    fn state_digest(&self) -> Digest32;
}

/// Per-kernel provenance and state digest produced by one [`replay_at_anchor`] execution.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KernelStepDigest {
    pub kernel_id: KernelId,
    pub determinism_class: DeterminismClass,
    pub state_digest: Digest32,
}

/// Complete deterministic replay summary anchored at an explicit high-water mark (`INV-LEDGER-2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReplayResult {
    pub world: WorldKind,
    /// Explicit dependency-closed high-water mark anchor at which projections were rebuilt.
    pub high_water_mark: Anchor,
    /// Canonical S0 `FMT-ANCHOR-1` digest of `high_water_mark`.
    pub anchor_ref: AnchorRef,
    /// Total committed ledger records replayed across all cells in `high_water_mark`.
    pub replayed_records: u64,
    /// Ordered per-kernel state digests (checked in order to pinpoint first diverging kernel).
    pub kernel_digests: Vec<KernelStepDigest>,
    /// Combined canonical BLAKE3 output digest covering anchor, record count, and all kernels.
    pub combined_digest: Digest32,
}

/// Handle to a rebuildable projection — explicitly rejected if presented as authority (`243`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectionHandle {
    pub projection_name: String,
    pub high_water_mark: Anchor,
    pub anchor_ref: AnchorRef,
    pub output_digest: Digest32,
}

/// Typed rebuildable projection wrapper carrying its mandatory high-water mark (`INV-LEDGER-2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectionView<T> {
    pub projection_name: String,
    pub state: T,
    pub high_water_mark: Anchor,
    pub anchor_ref: AnchorRef,
    pub output_digest: Digest32,
}

impl<T> ProjectionView<T> {
    /// Extract a non-authoritative [`ProjectionHandle`] summarizing this view.
    #[must_use]
    pub fn handle(&self) -> ProjectionHandle {
        ProjectionHandle {
            projection_name: self.projection_name.clone(),
            high_water_mark: self.high_water_mark.clone(),
            anchor_ref: self.anchor_ref,
            output_digest: self.output_digest,
        }
    }

    /// Attempting to consult a projection directly as authority ALWAYS refuses `243` (`INV-LEDGER-2`).
    pub fn try_consult_as_authority(&self, sink: &mut dyn TraceSink) -> Result<(), LedgerRefusal> {
        let handle = self.handle();
        require_ledger_authority(AuthorityBasis::Projection(&handle), sink).map(|_| ())
    }
}

/// Explicit basis offered for an authoritative check or decision (`INV-LEDGER-2`).
pub enum AuthorityBasis<'a> {
    /// Valid authority: cites a committed ledger record and its verified high-water mark anchor.
    LedgerRecord {
        world: WorldKind,
        cell: CellId,
        seq: u64,
        record_digest: Digest32,
        high_water_mark: &'a Anchor,
    },
    /// Forbidden: rebuildable projection consulted directly as truth (`243 ProjectionAsAuthority`).
    Projection(&'a ProjectionHandle),
}

/// Enforce `INV-LEDGER-2`: every authoritative decision must cite a committed ledger record
/// and its high-water mark; presenting a rebuildable projection refuses `243 ProjectionAsAuthority`
/// (exit `3`, fix: `"cite the ledger record and high-water mark"`).
pub fn require_ledger_authority(
    basis: AuthorityBasis<'_>,
    sink: &mut dyn TraceSink,
) -> Result<Digest32, LedgerRefusal> {
    match basis {
        AuthorityBasis::Projection(handle) => {
            let err = LedgerRefusal::ProjectionAsAuthority {
                projection_name: handle.projection_name.clone(),
                detail: format!(
                    "projection `{}` at anchor {} is rebuildable and never authoritative",
                    handle.projection_name, handle.anchor_ref
                ),
            };
            sink.emit(LedgerTraceEvent {
                event: "projection_as_authority_refused",
                world: WorldKind::Sim,
                cell: CellId::Quarantine,
                epoch: 0,
                seq: None,
                digest: Some(handle.output_digest),
                body: None,
                refusal_code: Some(err.code()),
                exit_code: Some(err.exit_code()),
                detail: err.fix(),
            });
            Err(err)
        }
        AuthorityBasis::LedgerRecord {
            world,
            cell,
            seq,
            record_digest,
            high_water_mark,
        } => {
            let anchor_ref = high_water_mark.to_anchor_ref()?;
            let Some((hwm_seq, hwm_digest)) = high_water_mark.hwm(cell) else {
                return Err(LedgerRefusal::DanglingReference {
                    cell,
                    seq,
                    anchor_ref: anchor_ref.to_string(),
                    detail: "cited authority cell absent from high_water_mark anchor".to_string(),
                });
            };
            if seq > hwm_seq {
                return Err(LedgerRefusal::StaleAnchor {
                    detail: format!(
                        "cited authority {}#{seq} exceeds high_water_mark seq {hwm_seq}",
                        cell.canonical_id()
                    ),
                });
            }
            if seq == hwm_seq && record_digest != hwm_digest {
                return Err(LedgerRefusal::DigestMismatch {
                    cell,
                    detail: format!(
                        "cited authority digest {record_digest} disagrees with anchor hwm digest {hwm_digest}"
                    ),
                    quarantined: false,
                });
            }
            let mut h = Blake3::new();
            h.update(AUTHORITY_BASIS_DOMAIN);
            h.update(&[cell.tag()]);
            h.update(&seq.to_le_bytes());
            h.update(record_digest.as_bytes());
            h.update(anchor_ref.as_digest().as_bytes());
            let basis_digest = Digest32::from_bytes(h.finalize().0);
            sink.emit(LedgerTraceEvent {
                event: "ledger_authority_verified",
                world,
                cell,
                epoch: 0,
                seq: Some(seq),
                digest: Some(record_digest),
                body: Some(basis_digest),
                refusal_code: None,
                exit_code: None,
                detail: format!("anchor={anchor_ref}"),
            });
            Ok(basis_digest)
        }
    }
}

/// Deterministically replay committed ledger records up to dependency-closed `as_of` through
/// `kernels`, rebuilding projections purely from the ledger (`INV-LEDGER-2`, `INV-DET-1`).
pub fn replay_at_anchor<S: Store>(
    store: &mut S,
    world: WorldKind,
    as_of: &Anchor,
    reader: &LedgerReader,
    kernels: &mut [&mut dyn ReplayKernel],
    sink: &mut dyn TraceSink,
) -> Result<ReplayResult, LedgerRefusal> {
    let mut sorted_entries = as_of.0.clone();
    sorted_entries.sort_by_key(|(cell, seq, _)| (*cell, *seq));
    // Reject duplicate CellId entries in one anchor.
    for pair in sorted_entries.windows(2) {
        if pair[0].0 == pair[1].0 {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "duplicate cell {} in replay Anchor",
                    pair[0].0.canonical_id()
                ),
            });
        }
    }
    let canonical_anchor = Anchor(sorted_entries);
    let anchor_ref = canonical_anchor.to_anchor_ref()?;

    let mut replayed_records: u64 = 0;
    for &(cell, _, _) in &canonical_anchor.0 {
        let records = reader.read_at_anchor(store, cell, &canonical_anchor, sink)?;
        for rec in &records {
            let body_bytes = read_cas_verified(store, world, cell, rec.body)?;
            for kernel in kernels.iter_mut() {
                kernel.apply_record(rec, &body_bytes)?;
            }
            replayed_records = replayed_records.saturating_add(1);
        }
    }

    let mut kernel_digests = Vec::with_capacity(kernels.len());
    let mut combined = Blake3::new();
    combined.update(REPLAY_COMBINED_DOMAIN);
    combined.update(anchor_ref.as_digest().as_bytes());
    combined.update(&replayed_records.to_le_bytes());
    combined.update(&(kernels.len() as u64).to_le_bytes());

    for kernel in kernels.iter() {
        let id = kernel.kernel_id().clone();
        let class = kernel.determinism_class();
        let state_digest = kernel.state_digest();
        combined.update(&(id.as_str().len() as u32).to_le_bytes());
        combined.update(id.as_str().as_bytes());
        combined.update(&[class as u8]);
        combined.update(state_digest.as_bytes());
        kernel_digests.push(KernelStepDigest {
            kernel_id: id,
            determinism_class: class,
            state_digest,
        });
    }
    let combined_digest = Digest32::from_bytes(combined.finalize().0);

    let trace_cell = canonical_anchor
        .0
        .first()
        .map_or(CellId::Custody, |(c, _, _)| *c);
    sink.emit(LedgerTraceEvent {
        event: "replay_completed",
        world,
        cell: trace_cell,
        epoch: 0,
        seq: Some(replayed_records),
        digest: Some(combined_digest),
        body: Some(anchor_ref.as_digest()),
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "anchor={anchor_ref} records={replayed_records} kernels={}",
            kernel_digests.len()
        ),
    });

    Ok(ReplayResult {
        world,
        high_water_mark: canonical_anchor,
        anchor_ref,
        replayed_records,
        kernel_digests,
        combined_digest,
    })
}

/// Compare two [`ReplayResult`] runs at the same anchor for bit-identical equality (`INV-DET-1`).
///
/// Any divergence refuses `236 ReplayDivergence` (exit `8`), naming the **first** diverging
/// kernel and its [`DeterminismClass`].
pub fn verify_replay_match(
    expected: &ReplayResult,
    actual: &ReplayResult,
    sink: &mut dyn TraceSink,
) -> Result<(), LedgerRefusal> {
    if expected.anchor_ref != actual.anchor_ref {
        return Err(LedgerRefusal::StaleAnchor {
            detail: format!(
                "replay anchors differ: expected {} actual {}",
                expected.anchor_ref, actual.anchor_ref
            ),
        });
    }

    for (idx, exp_step) in expected.kernel_digests.iter().enumerate() {
        let Some(act_step) = actual.kernel_digests.get(idx) else {
            let err = LedgerRefusal::ReplayDivergence {
                kernel_id: exp_step.kernel_id.as_str().to_string(),
                class: exp_step.determinism_class,
                expected: exp_step.state_digest,
                actual: Digest32::from_bytes([0u8; 32]),
            };
            emit_replay_divergence(expected.world, &err, sink);
            return Err(err);
        };
        if exp_step.kernel_id != act_step.kernel_id
            || exp_step.determinism_class != act_step.determinism_class
            || exp_step.state_digest != act_step.state_digest
        {
            let err = LedgerRefusal::ReplayDivergence {
                kernel_id: act_step.kernel_id.as_str().to_string(),
                class: act_step.determinism_class,
                expected: exp_step.state_digest,
                actual: act_step.state_digest,
            };
            emit_replay_divergence(expected.world, &err, sink);
            return Err(err);
        }
    }

    if actual.kernel_digests.len() != expected.kernel_digests.len()
        || expected.combined_digest != actual.combined_digest
    {
        let fallback_kernel = actual
            .kernel_digests
            .last()
            .or_else(|| expected.kernel_digests.last());
        let (kernel_id, class) = match fallback_kernel {
            Some(k) => (k.kernel_id.as_str().to_string(), k.determinism_class),
            None => ("replay-pipeline".to_string(), DeterminismClass::Exact),
        };
        let err = LedgerRefusal::ReplayDivergence {
            kernel_id,
            class,
            expected: expected.combined_digest,
            actual: actual.combined_digest,
        };
        emit_replay_divergence(expected.world, &err, sink);
        return Err(err);
    }

    sink.emit(LedgerTraceEvent {
        event: "replay_verified_match",
        world: expected.world,
        cell: expected
            .high_water_mark
            .0
            .first()
            .map_or(CellId::Custody, |(c, _, _)| *c),
        epoch: 0,
        seq: Some(expected.replayed_records),
        digest: Some(expected.combined_digest),
        body: Some(expected.anchor_ref.as_digest()),
        refusal_code: None,
        exit_code: None,
        detail: format!("bit-identical match at anchor={}", expected.anchor_ref),
    });
    Ok(())
}

fn emit_replay_divergence(world: WorldKind, err: &LedgerRefusal, sink: &mut dyn TraceSink) {
    sink.emit(LedgerTraceEvent {
        event: "replay_divergence",
        world,
        cell: CellId::Quarantine,
        epoch: 0,
        seq: None,
        digest: None,
        body: None,
        refusal_code: Some(err.code()),
        exit_code: Some(err.exit_code()),
        detail: err.fix(),
    });
}

// ============================================================================
// Built-In Deterministic Exact Projection Kernels
// ============================================================================

/// Deterministic `Exact` projection rebuilding committed `CELL-CUST` records.
#[derive(Clone, Debug)]
pub struct CustodyProjectionKernel {
    id: KernelId,
    pub total_events: u64,
    pub supersede_count: u64,
    pub seq_bodies: BTreeMap<u64, (RecordKind, Digest32)>,
}

impl Default for CustodyProjectionKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl CustodyProjectionKernel {
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: KernelId::parse("kernel-ledger-custody-proj").expect("valid static KernelId"),
            total_events: 0,
            supersede_count: 0,
            seq_bodies: BTreeMap::new(),
        }
    }
}

impl ReplayKernel for CustodyProjectionKernel {
    fn kernel_id(&self) -> &KernelId {
        &self.id
    }

    fn determinism_class(&self) -> DeterminismClass {
        DeterminismClass::Exact
    }

    fn apply_record(
        &mut self,
        record: &LedgerRecord,
        _body_bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        if record.cell != CellId::Custody {
            return Ok(());
        }
        self.total_events = self.total_events.saturating_add(1);
        if record.kind == RecordKind::Supersede {
            self.supersede_count = self.supersede_count.saturating_add(1);
        }
        self.seq_bodies
            .insert(record.seq, (record.kind, record.body));
        Ok(())
    }

    fn state_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(CUSTODY_PROJ_DOMAIN);
        h.update(&self.total_events.to_le_bytes());
        h.update(&self.supersede_count.to_le_bytes());
        h.update(&(self.seq_bodies.len() as u64).to_le_bytes());
        for (&seq, &(kind, body)) in &self.seq_bodies {
            h.update(&seq.to_le_bytes());
            h.update(&[kind.tag()]);
            h.update(body.as_bytes());
        }
        Digest32::from_bytes(h.finalize().0)
    }
}

/// Projected view of one registered forecast record from `CELL-FCST`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedRegistration {
    pub seq: u64,
    pub question_id: String,
    pub author_principal: String,
    pub registered_at_us: i64,
    pub availability_cutoff_lo_us: i64,
    pub prediction_digest: Digest32,
}

/// Projected view of one resolved question record from `CELL-FCST`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedResolution {
    pub seq: u64,
    pub forecast_id: Option<String>,
    pub availability_cutoff_lo_us: i64,
    pub outcome_digest: Digest32,
}

/// Deterministic `Exact` projection rebuilding `CELL-FCST` registrations and resolutions.
#[derive(Clone, Debug)]
pub struct ForecastProjectionKernel {
    id: KernelId,
    pub registrations: BTreeMap<String, ProjectedRegistration>,
    pub resolutions: BTreeMap<String, Vec<ProjectedResolution>>,
}

impl Default for ForecastProjectionKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl ForecastProjectionKernel {
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: KernelId::parse("kernel-ledger-forecast-proj").expect("valid static KernelId"),
            registrations: BTreeMap::new(),
            resolutions: BTreeMap::new(),
        }
    }
}

impl ReplayKernel for ForecastProjectionKernel {
    fn kernel_id(&self) -> &KernelId {
        &self.id
    }

    fn determinism_class(&self) -> DeterminismClass {
        DeterminismClass::Exact
    }

    fn apply_record(
        &mut self,
        record: &LedgerRecord,
        body_bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        if record.cell != CellId::Forecast {
            return Ok(());
        }
        match record.kind {
            RecordKind::Registration => {
                let reg = RegistrationPayload::decode_canonical(body_bytes)?;
                self.registrations.insert(
                    reg.forecast_id,
                    ProjectedRegistration {
                        seq: record.seq,
                        question_id: reg.question_id,
                        author_principal: reg.author_principal,
                        registered_at_us: reg.registered_at_us,
                        availability_cutoff_lo_us: reg.availability_cutoff_lo_us,
                        prediction_digest: reg.prediction_digest,
                    },
                );
            }
            RecordKind::Resolution => {
                let res = ResolutionPayload::decode_canonical(body_bytes)?;
                self.resolutions
                    .entry(res.question_id)
                    .or_default()
                    .push(ProjectedResolution {
                        seq: record.seq,
                        forecast_id: res.forecast_id,
                        availability_cutoff_lo_us: res.availability_cutoff_lo_us,
                        outcome_digest: res.outcome_digest,
                    });
            }
            _ => {}
        }
        Ok(())
    }

    fn state_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(FORECAST_PROJ_DOMAIN);
        h.update(&(self.registrations.len() as u64).to_le_bytes());
        for (fid, reg) in &self.registrations {
            h.update(&(fid.len() as u32).to_le_bytes());
            h.update(fid.as_bytes());
            h.update(&reg.seq.to_le_bytes());
            h.update(&(reg.question_id.len() as u32).to_le_bytes());
            h.update(reg.question_id.as_bytes());
            h.update(&reg.registered_at_us.to_le_bytes());
            h.update(&reg.availability_cutoff_lo_us.to_le_bytes());
            h.update(reg.prediction_digest.as_bytes());
        }
        h.update(&(self.resolutions.len() as u64).to_le_bytes());
        for (qid, list) in &self.resolutions {
            h.update(&(qid.len() as u32).to_le_bytes());
            h.update(qid.as_bytes());
            h.update(&(list.len() as u64).to_le_bytes());
            for r in list {
                h.update(&r.seq.to_le_bytes());
                h.update(&r.availability_cutoff_lo_us.to_le_bytes());
                h.update(r.outcome_digest.as_bytes());
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }
}

/// Deterministic `Exact` projection summarizing cross-cell `CELL-OPJ` and operational cells.
#[derive(Clone, Debug)]
pub struct OperationsProjectionKernel {
    id: KernelId,
    pub per_cell_counts: BTreeMap<CellId, u64>,
    pub opj_committed: u64,
    pub opj_refused: u64,
    pub per_cell_tip_body: BTreeMap<CellId, Digest32>,
}

impl Default for OperationsProjectionKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl OperationsProjectionKernel {
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: KernelId::parse("kernel-ledger-ops-proj").expect("valid static KernelId"),
            per_cell_counts: BTreeMap::new(),
            opj_committed: 0,
            opj_refused: 0,
            per_cell_tip_body: BTreeMap::new(),
        }
    }
}

impl ReplayKernel for OperationsProjectionKernel {
    fn kernel_id(&self) -> &KernelId {
        &self.id
    }

    fn determinism_class(&self) -> DeterminismClass {
        DeterminismClass::Exact
    }

    fn apply_record(
        &mut self,
        record: &LedgerRecord,
        body_bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        *self.per_cell_counts.entry(record.cell).or_insert(0) += 1;
        self.per_cell_tip_body.insert(record.cell, record.body);
        if record.cell == CellId::OperationJournal
            && let Ok(env) = PlannedOpEnvelope::decode_canonical(body_bytes)
        {
            match env.entry.decision {
                CommitDecision::Committed => {
                    self.opj_committed = self.opj_committed.saturating_add(1);
                }
                CommitDecision::Refused(_) => {
                    self.opj_refused = self.opj_refused.saturating_add(1);
                }
            }
        }
        Ok(())
    }

    fn state_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(OPS_PROJ_DOMAIN);
        h.update(&self.opj_committed.to_le_bytes());
        h.update(&self.opj_refused.to_le_bytes());
        h.update(&(self.per_cell_counts.len() as u64).to_le_bytes());
        for (&cell, &cnt) in &self.per_cell_counts {
            h.update(&[cell.tag()]);
            h.update(&cnt.to_le_bytes());
            if let Some(tip) = self.per_cell_tip_body.get(&cell) {
                h.update(tip.as_bytes());
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }
}

// ============================================================================
// Unit Tests (`unit:fdcare-ledger::replay`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::{MetadataContract, RetentionClass};
    use crate::ledger::{
        AppendRequest, InMemoryFaultStore, LedgerWriter, NoopTraceSink, RecordTime, VecTraceSink,
    };

    fn test_time(us: i64) -> RecordTime {
        RecordTime::new(us, "sim_virtual_clock", 0).expect("time")
    }

    struct PlantedNondeterministicKernel {
        id: KernelId,
        class: DeterminismClass,
        salt: u64,
        count: u64,
    }

    impl ReplayKernel for PlantedNondeterministicKernel {
        fn kernel_id(&self) -> &KernelId {
            &self.id
        }

        fn determinism_class(&self) -> DeterminismClass {
            self.class
        }

        fn apply_record(
            &mut self,
            _record: &LedgerRecord,
            _body_bytes: &[u8],
        ) -> Result<(), LedgerRefusal> {
            self.count += 1;
            Ok(())
        }

        fn state_digest(&self) -> Digest32 {
            let mut h = Blake3::new();
            h.update(b"PLANTED-NONDET-KERNEL\0");
            h.update(&self.salt.to_le_bytes());
            h.update(&self.count.to_le_bytes());
            Digest32::from_bytes(h.finalize().0)
        }
    }

    #[test]
    fn replay_of_real_run_is_bit_identical_at_historical_and_final_anchors() {
        let mut store = InMemoryFaultStore::new(b"replay-real-run-v1");
        let mut sink = VecTraceSink::new();

        // Execute a real Sim multi-cell run (custody + register-then-resolve forecast).
        let mut cust_w =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open custody");
        let c0 = cust_w
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: b"custody_intake:bay=A1".to_vec(),
                    deps: Vec::new(),
                    recorded: test_time(1_000_000),
                    metadata: MetadataContract::protected(
                        "custody_chain",
                        RetentionClass::StatutoryCustody,
                    ),
                    expected_seq: Some(0),
                },
                &mut sink,
            )
            .expect("cust 0");
        let _c1 = cust_w
            .append_supersede(
                &mut store,
                0,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Supersede,
                    body_bytes: b"custody_move:bay=B2".to_vec(),
                    deps: Vec::new(),
                    recorded: test_time(2_000_000),
                    metadata: MetadataContract::protected(
                        "custody_chain",
                        RetentionClass::StatutoryCustody,
                    ),
                    expected_seq: Some(1),
                },
                &mut sink,
            )
            .expect("cust 1");
        cust_w.close(&mut store).expect("close custody");

        let mut fcst_w =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
                .expect("open forecast");
        let reg = RegistrationPayload {
            forecast_id: "fcst-replay-01".to_string(),
            question_id: "tx.q4.volume".to_string(),
            author_principal: "model:tx-v1".to_string(),
            registered_at_us: 1_500_000,
            availability_cutoff_lo_us: 5_000_000,
            prediction_digest: Digest32::blake3(b"pred-420"),
            amends_forecast_id: None,
        };
        let f0 = fcst_w
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Registration,
                    body_bytes: reg.to_canonical_bytes().expect("encode reg"),
                    deps: Vec::new(),
                    recorded: test_time(1_500_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(0),
                },
                &mut sink,
            )
            .expect("reg 0");

        let historical_anchor = Anchor(vec![
            (CellId::Custody, c0.record.seq, c0.digest),
            (CellId::Forecast, f0.record.seq, f0.digest),
        ]);

        let res = ResolutionPayload {
            question_id: "tx.q4.volume".to_string(),
            forecast_id: Some("fcst-replay-01".to_string()),
            availability_cutoff_lo_us: 5_000_000,
            outcome_digest: Digest32::blake3(b"actual-425"),
            resolution_anchor: Anchor(vec![(CellId::Forecast, f0.record.seq, f0.digest)]),
        };
        let _f1 = fcst_w
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Resolution,
                    body_bytes: res.to_canonical_bytes().expect("encode res"),
                    deps: vec![(CellId::Forecast, f0.record.seq)],
                    recorded: test_time(6_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(1),
                },
                &mut sink,
            )
            .expect("res 1");
        fcst_w.close(&mut store).expect("close forecast");

        let reader = LedgerReader::new(WorldKind::Sim);
        let final_anchor = reader
            .snapshot_anchor(&mut store, &[CellId::Custody, CellId::Forecast], &mut sink)
            .expect("snapshot final anchor");

        // Replay #1 and Replay #2 at historical anchor -> bit-identical!
        let run_once = |s: &mut InMemoryFaultStore, anchor: &Anchor| {
            let mut k_cust = CustodyProjectionKernel::new();
            let mut k_fcst = ForecastProjectionKernel::new();
            let mut k_ops = OperationsProjectionKernel::new();
            let mut ks: [&mut dyn ReplayKernel; 3] = [&mut k_cust, &mut k_fcst, &mut k_ops];
            let res = replay_at_anchor(
                s,
                WorldKind::Sim,
                anchor,
                &reader,
                &mut ks,
                &mut NoopTraceSink,
            )
            .expect("replay");
            (res, k_cust, k_fcst)
        };

        let (hist_1, hc1, hf1) = run_once(&mut store, &historical_anchor);
        let (hist_2, _, _) = run_once(&mut store, &historical_anchor);
        verify_replay_match(&hist_1, &hist_2, &mut sink).expect("historical replay matches");
        assert_eq!(hist_1.replayed_records, 2);
        assert_eq!(hc1.total_events, 1);
        assert_eq!(hf1.registrations.len(), 1);
        assert!(hf1.resolutions.is_empty());

        // Replay #1 and Replay #2 at final anchor -> bit-identical and distinct from historical!
        let (fin_1, fc1, ff1) = run_once(&mut store, &final_anchor);
        let (fin_2, _, _) = run_once(&mut store, &final_anchor);
        verify_replay_match(&fin_1, &fin_2, &mut sink).expect("final replay matches");
        assert_eq!(fin_1.replayed_records, 4);
        assert_eq!(fc1.total_events, 2);
        assert_eq!(fc1.supersede_count, 1);
        assert_eq!(ff1.registrations.len(), 1);
        assert_eq!(ff1.resolutions.get("tx.q4.volume").map(Vec::len), Some(1));
        assert_ne!(hist_1.combined_digest, fin_1.combined_digest);
    }

    #[test]
    fn planted_nondeterministic_kernel_refuses_236_naming_kernel_and_class() {
        let mut store = InMemoryFaultStore::new(b"replay-diverge-v1");
        let mut sink = VecTraceSink::new();
        let mut w = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("open");
        let c0 = w
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: b"custody_for_divergence_test".to_vec(),
                    deps: Vec::new(),
                    recorded: test_time(1_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(0),
                },
                &mut sink,
            )
            .expect("append");
        w.close(&mut store).expect("close");

        let reader = LedgerReader::new(WorldKind::Sim);
        let anchor = Anchor(vec![(CellId::Custody, c0.record.seq, c0.digest)]);

        let mut exact1 = CustodyProjectionKernel::new();
        let mut bad1 = PlantedNondeterministicKernel {
            id: KernelId::parse("kernel-planted-nondet").expect("id"),
            class: DeterminismClass::ThreadVariant,
            salt: 1,
            count: 0,
        };
        let mut ks1: [&mut dyn ReplayKernel; 2] = [&mut exact1, &mut bad1];
        let rep1 = replay_at_anchor(
            &mut store,
            WorldKind::Sim,
            &anchor,
            &reader,
            &mut ks1,
            &mut sink,
        )
        .expect("replay 1");

        let mut exact2 = CustodyProjectionKernel::new();
        let mut bad2 = PlantedNondeterministicKernel {
            id: KernelId::parse("kernel-planted-nondet").expect("id"),
            class: DeterminismClass::ThreadVariant,
            salt: 2, // diverges!
            count: 0,
        };
        let mut ks2: [&mut dyn ReplayKernel; 2] = [&mut exact2, &mut bad2];
        let rep2 = replay_at_anchor(
            &mut store,
            WorldKind::Sim,
            &anchor,
            &reader,
            &mut ks2,
            &mut sink,
        )
        .expect("replay 2");

        let err = verify_replay_match(&rep1, &rep2, &mut sink)
            .expect_err("nondeterministic kernel must refuse 236 ReplayDivergence");
        assert_eq!(err.code(), 236);
        assert_eq!(err.name(), "ReplayDivergence");
        assert_eq!(err.exit_code(), 8);
        assert!(err.fix().contains("kernel-planted-nondet"));
        assert!(err.fix().contains("ThreadVariant"));
    }

    #[test]
    fn projection_as_authority_refuses_243_while_ledger_record_basis_succeeds() {
        let mut sink = VecTraceSink::new();
        let rec_digest = Digest32::blake3(b"committed-custody-0");
        let anchor = Anchor(vec![(CellId::Custody, 0, rec_digest)]);
        let anchor_ref = anchor.to_anchor_ref().expect("anchor ref");

        let view = ProjectionView {
            projection_name: "custody_bay_index".to_string(),
            state: 1u64,
            high_water_mark: anchor.clone(),
            anchor_ref,
            output_digest: Digest32::blake3(b"proj-digest"),
        };

        let err = view
            .try_consult_as_authority(&mut sink)
            .expect_err("projection consulted as authority must refuse 243");
        assert_eq!(err.code(), 243);
        assert_eq!(err.name(), "ProjectionAsAuthority");
        assert_eq!(err.exit_code(), 3);
        assert!(
            err.fix()
                .contains("cite the ledger record and high-water mark")
        );

        let ok_digest = require_ledger_authority(
            AuthorityBasis::LedgerRecord {
                world: WorldKind::Sim,
                cell: CellId::Custody,
                seq: 0,
                record_digest: rec_digest,
                high_water_mark: &anchor,
            },
            &mut sink,
        )
        .expect("committed ledger record + high-water mark succeeds");
        assert_eq!(ok_digest.to_hex().len(), 64);
    }
}
