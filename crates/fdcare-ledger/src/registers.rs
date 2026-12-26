//! Five append-only domain register cells (`CELL-CUST`, `CELL-CASE`, `CELL-SPACE`,
//! `CELL-CONTRACT`, `CELL-TRUST`) bound directly onto `fdcare-ledger`'s real `CommitSequencer`,
//! `LedgerWriter`, `CELL-OPJ`, register-before-resolve, and `replay_at_anchor` / `ReplayKernel`
//! machinery (`BD-049`, plan §12 & §15).
//!
//! # Layer law (`S1`, plan §30.5)
//!
//! - Depends strictly on `fdcare-core` (S0) and `fdcare-world` (K rank 2) plus local S1 ledger
//!   storage (`crate::ledger`, `crate::cas`, `crate::replay`).
//! - Zero reimplementation of hash chains, CRC-32C framing, CAS Merkle trees, `CELL-OPJ`
//!   linearization, or replay verification: every durable write flows through [`CommitSequencer`]
//!   and every projection rebuild flows through [`replay_at_anchor`].
//! - `#![forbid(unsafe_code)]`, zero `asupersync`, zero `serde`, zero ambient I/O (`Store` only).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::fmt;

use fdcare_core::ids::{ContractId, Digest32, RemainsUnitId, TenantId, WorldKind};
use fdcare_core::kernelctl::{DeterminismClass, KernelId};
use fdcare_core::lift::hash::Blake3;
use fdcare_world::registers::{
    CaseEvent, ContractEvent, ContractStatusTag, CustodyEvent, CustodyState, NoopRegisterTraceSink,
    REGISTER_CELL_MAGIC, RegisterCellKind, RegisterPayload, RegisterRefusal, SpaceEvent,
    TrustEvent, WorldRegisterProjection, audit_payload_bytes_for_pii, payload_bytes_digest,
};

use crate::cas::{
    MetadataContract, MetadataLabelFailure, RetentionClass, scan_for_direct_identifiers,
};
use crate::ledger::{
    Anchor, CellId, CommitDecision, CommitSequencer, CommittedHead, DecisionOrder,
    GENESIS_PREV, InvariantScopeId, LedgerReader, LedgerRecord, LedgerRefusal, OperationId, OpjRecoveryReport,
    PlannedCellWrite, PlannedOpEnvelope, RecordKind, RecordTime, SequencedCommitReceipt,
    SEQ_EMPTY_CELL, SequencedOperationRequest, Store, TraceSink, guard_action_authority,
    inconsistent_decision,
    verify_cell,
};
use crate::replay::{
    ProjectionView, ReplayKernel, ReplayResult, replay_at_anchor, verify_replay_match,
};

const SINGLE_CELL_KERNEL_DOMAIN: &[u8] = b"FDCARE-LEDGER-REG-SINGLE-CELL-V1\0";
const FIVE_REG_KERNEL_DOMAIN: &[u8] = b"FDCARE-LEDGER-FIVE-REG-REPLAY-V1\0";

/// The five canonical BD-049 ledger cells in deterministic order.
pub const FIVE_REGISTER_CELLS: [CellId; 5] = [
    CellId::Custody,
    CellId::Case,
    CellId::Space,
    CellId::Contract,
    CellId::Trust,
];

/// Map a K-layer [`RegisterCellKind`] onto its exact S1 [`CellId`].
#[must_use]
pub const fn cell_id_for_register(kind: RegisterCellKind) -> CellId {
    match kind {
        RegisterCellKind::Custody => CellId::Custody,
        RegisterCellKind::Case => CellId::Case,
        RegisterCellKind::Space => CellId::Space,
        RegisterCellKind::Contract => CellId::Contract,
        RegisterCellKind::Trust => CellId::Trust,
    }
}

/// Map an S1 [`CellId`] back to its [`RegisterCellKind`], if it is one of the five BD-049 cells.
#[must_use]
pub const fn register_kind_for_cell(cell: CellId) -> Option<RegisterCellKind> {
    match cell {
        CellId::Custody => Some(RegisterCellKind::Custody),
        CellId::Case => Some(RegisterCellKind::Case),
        CellId::Space => Some(RegisterCellKind::Space),
        CellId::Contract => Some(RegisterCellKind::Contract),
        CellId::Trust => Some(RegisterCellKind::Trust),
        _ => None,
    }
}

/// Combined refusal type surfacing either a K-layer register invariant refusal (`120..129`,
/// `130..135`, `140..142`, `175..179`, `215`, `750..754`) or an S1 ledger refusal (`175`, `215`, `216`,
/// `220..221`, `230..236`, `243`, `244`, `248`, `618`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RegisterLedgerError {
    Domain(RegisterRefusal),
    Ledger(LedgerRefusal),
}

impl RegisterLedgerError {
    /// Numeric catalogue refusal code from `registries/refusals.toml`.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::Domain(r) => r.code(),
            Self::Ledger(l) => l.code(),
        }
    }

    /// Canonical process exit code from `registries/refusal_families.toml`.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Domain(r) => r.exit_code(),
            Self::Ledger(l) => l.exit_code(),
        }
    }
}

impl fmt::Display for RegisterLedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(r) => fmt::Display::fmt(r, f),
            Self::Ledger(l) => fmt::Display::fmt(l, f),
        }
    }
}

impl std::error::Error for RegisterLedgerError {}

impl From<RegisterRefusal> for RegisterLedgerError {
    fn from(value: RegisterRefusal) -> Self {
        Self::Domain(value)
    }
}

impl From<LedgerRefusal> for RegisterLedgerError {
    fn from(value: LedgerRefusal) -> Self {
        Self::Ledger(value)
    }
}

/// Build the exact `ADR-LEDGER-06` / `INV-ID-4` [`MetadataContract`] for a typed register payload,
/// explicitly binding every persistent pseudonymous key (`CaseId`, `TenantDecedentKey`,
/// `TenantPartyKey`, `RemainsUnitId`, `TagDigest`) to its registered retention class.
/// This describes the required labels. The ledger checks the actual encoded body independently.
#[must_use]
pub fn metadata_for_register_payload(payload: &RegisterPayload) -> MetadataContract {
    match payload {
        RegisterPayload::Case(ev) => {
            let mut m = MetadataContract::protected(
                "register_cell_case_episode",
                RetentionClass::StatutoryCustody,
            );
            match ev {
                CaseEvent::OpenEpisode {
                    provider_case,
                    decedent,
                    ..
                } => {
                    m.bind_protected_key(&provider_case.case_id);
                    m.bind_protected_key(decedent);
                }
                CaseEvent::UpdateStatus { provider_case, .. }
                | CaseEvent::LinkTransferReceipt { provider_case, .. } => {
                    m.bind_protected_key(&provider_case.case_id);
                }
            }
            m
        }
        RegisterPayload::Custody(ev) => match ev {
            CustodyEvent::RegisterCoolerCapacity { .. } => MetadataContract::non_personal(),
            CustodyEvent::IntakeUnit {
                unit,
                provider_case,
                decedent,
                tag,
                ..
            }
            | CustodyEvent::ReturnUnit {
                unit,
                provider_case,
                decedent,
                tag,
                ..
            } => {
                let mut m = MetadataContract::protected(
                    "register_cell_custody_unit_intake",
                    RetentionClass::StatutoryCustody,
                );
                m.bind_protected_key(unit);
                m.bind_protected_key(&provider_case.case_id);
                m.bind_protected_key(decedent);
                m.bind_protected_key(tag);
                m
            }
            _ => MetadataContract::protected(
                "register_cell_custody_chain",
                RetentionClass::StatutoryCustody,
            ),
        },
        RegisterPayload::Space(ev) => match ev {
            SpaceEvent::DevelopSpace { .. }
            | SpaceEvent::DesignateSaleable { .. }
            | SpaceEvent::ImpairSpace { .. }
            | SpaceEvent::RestoreSpace { .. }
            | SpaceEvent::CancelRight { .. } => MetadataContract::non_personal(),
            SpaceEvent::IssueRight { holder, .. } => {
                let mut m = MetadataContract::protected(
                    "register_cell_space_right_holder",
                    RetentionClass::ContractObligation,
                );
                m.bind_protected_key(holder);
                m
            }
            SpaceEvent::RecordInterment {
                provider_case,
                unit,
                stage2_tag,
                ..
            } => {
                let mut m = MetadataContract::protected(
                    "register_cell_space_interment",
                    RetentionClass::StatutoryCustody,
                );
                m.bind_protected_key(&provider_case.case_id);
                m.bind_protected_key(unit);
                m.bind_protected_key(stage2_tag);
                m
            }
        },
        RegisterPayload::Contract(ev) => {
            let mut m = MetadataContract::protected(
                "register_cell_contract_obligation",
                RetentionClass::ContractObligation,
            );
            match ev {
                ContractEvent::ExecuteContract {
                    purchaser,
                    beneficiary,
                    ..
                } => {
                    m.bind_protected_key(purchaser);
                    m.bind_protected_key(beneficiary);
                }
                ContractEvent::RecordMaturityMatch {
                    provider_case,
                    decedent,
                    ..
                } => {
                    m.bind_protected_key(&provider_case.case_id);
                    m.bind_protected_key(decedent);
                }
                ContractEvent::ObserveSimMaturity(evidence) => {
                    m.bind_protected_key(&evidence.beneficiary);
                    m.bind_protected_key(&evidence.provider_case.case_id);
                    m.bind_protected_key(&evidence.decedent);
                }
                ContractEvent::RecordPayment { .. } | ContractEvent::UpdateStatus { .. } => {}
            }
            m
        }
        RegisterPayload::Trust(ev) => match ev {
            TrustEvent::EstablishTrust { .. } | TrustEvent::RecordIncomeOrGain { .. } => {
                MetadataContract::non_personal()
            }
            TrustEvent::RecordDeposit { .. }
            | TrustEvent::RecordWithdrawal { .. }
            | TrustEvent::RecordDistribution { .. }
            | TrustEvent::RecordRefund { .. } => MetadataContract::protected(
                "register_cell_trust_accounting",
                RetentionClass::ContractObligation,
            ),
        },
    }
}

fn decode_register_body(
    cell: CellId,
    at: Option<(CellId, u64)>,
    bytes: &[u8],
) -> Result<RegisterPayload, LedgerRefusal> {
    if let Some(detector) = scan_for_direct_identifiers(bytes) {
        return Err(LedgerRefusal::PiiInRegister { cell, detector });
    }
    let kind = register_kind_for_cell(cell).ok_or_else(|| LedgerRefusal::InvalidInput {
        detail: "register payload outside a register cell".to_owned(),
    })?;
    let payload = audit_payload_bytes_for_pii(kind, bytes)
        .and_then(|()| RegisterPayload::decode_canonical(bytes))
        .map_err(|err| match err {
            RegisterRefusal::CohortKeyPiiField { .. } => LedgerRefusal::CohortKeyPiiField { at },
            RegisterRefusal::PiiInRegister { .. } => LedgerRefusal::PiiInRegister {
                cell,
                detector: "register_schema_pii_audit",
            },
            _ => LedgerRefusal::InvalidInput {
                detail: format!("invalid {} payload at {at:?}: {err}", cell.canonical_id()),
            },
        })?;
    if payload.cell_kind() != kind {
        return Err(LedgerRefusal::InvalidInput {
            detail: format!(
                "register cell mismatch at {at:?} on {}",
                cell.canonical_id()
            ),
        });
    }
    Ok(payload)
}

fn validate_contract_metadata(
    payload: &RegisterPayload,
    metadata: &MetadataContract,
) -> Result<(), LedgerRefusal> {
    if let Some(detector) = scan_for_direct_identifiers(metadata.purpose.as_bytes()) {
        return Err(LedgerRefusal::PiiInRegister {
            cell: CellId::Contract,
            detector,
        });
    }
    let required = metadata_for_register_payload(payload);
    let reason = if metadata.label != required.label || !metadata.carries_pseudonymous_keys {
        MetadataLabelFailure::MissingProtectedLabel
    } else if metadata.purpose != required.purpose {
        MetadataLabelFailure::MissingPurpose
    } else if metadata.retention != required.retention {
        MetadataLabelFailure::MissingRetentionClass
    } else {
        return Ok(());
    };
    Err(LedgerRefusal::MetadataUnlabelled {
        cell: CellId::Contract,
        reason,
    })
}

// The generic ledger also carries non-register bodies. A canonical contract remains a
// contract even if a low-level caller changes the destination or supplies its own label.
fn contract_frame(cell: CellId, bytes: &[u8]) -> bool {
    bytes.starts_with(&REGISTER_CELL_MAGIC)
        && (cell == CellId::Contract || bytes.get(6) == Some(&RegisterCellKind::Contract.tag()))
}

pub(crate) fn validate_contract_write(
    cell: CellId,
    at: Option<(CellId, u64)>,
    bytes: &[u8],
    metadata: &MetadataContract,
) -> Result<(), LedgerRefusal> {
    if contract_frame(cell, bytes) {
        let payload = decode_register_body(cell, at, bytes)?;
        validate_contract_metadata(&payload, metadata)?;
    }
    Ok(())
}

pub(crate) fn validate_contract_cas(cell: CellId, bytes: &[u8]) -> Result<(), LedgerRefusal> {
    if contract_frame(cell, bytes) {
        decode_register_body(cell, None, bytes)?;
    }
    Ok(())
}

/// Verify the actual referenced body, even when the caller supplies empty request
/// bytes. Retain only a header for unrelated blobs. The header itself may straddle chunks.
pub(crate) fn verify_stored_contract_write<S: Store>(
    store: &S,
    world: WorldKind,
    cell: CellId,
    at: Option<(CellId, u64)>,
    digest: Digest32,
    metadata: &MetadataContract,
) -> Result<(), LedgerRefusal> {
    const HEADER: usize = 7;
    let mut bytes = Vec::with_capacity(HEADER);
    let length = crate::cas::verify_stored_cas_chunks(store, world, cell, digest, |part| {
        let prefix = HEADER.saturating_sub(bytes.len()).min(part.len());
        bytes.extend_from_slice(&part[..prefix]);
        if bytes.len() >= HEADER && contract_frame(cell, &bytes) {
            let space = crate::cas::MAX_CAS_OBJECT_BYTES.saturating_sub(bytes.len());
            let remaining = &part[prefix..];
            bytes.extend_from_slice(&remaining[..space.min(remaining.len())]);
        }
    })?;
    if contract_frame(cell, &bytes) && length > bytes.len() as u64 {
        return Err(LedgerRefusal::OversizeFrame {
            len: u32::try_from(length).unwrap_or(u32::MAX),
            max: crate::cas::MAX_CAS_OBJECT_BYTES as u32,
        });
    }
    validate_contract_write(cell, at, &bytes, metadata)
}

// ============================================================================
// Exact ReplayKernels for Individual Register Cells and Unified 5-Cell Replay
// ============================================================================

/// Exact deterministic [`ReplayKernel`] auditing and hashing one specific register cell
/// (`CELL-CUST`, `CELL-CASE`, `CELL-SPACE`, `CELL-CONTRACT`, or `CELL-TRUST`).
#[derive(Clone, Debug)]
pub struct SingleCellRegisterKernel {
    id: KernelId,
    cell_kind: RegisterCellKind,
    target_cell: CellId,
    expected_next_seq: u64,
    records_applied: u64,
    last_record_digest: Digest32,
    running: Vec<(u64, Digest32, Digest32, Digest32)>,
}

impl SingleCellRegisterKernel {
    /// Construct a per-cell deterministic replay kernel for `cell_kind`.
    #[must_use]
    pub fn new(cell_kind: RegisterCellKind) -> Self {
        let name = format!("kernel-ledger-reg-{}", cell_kind.slug());
        Self {
            id: KernelId::parse(&name).expect("valid static KernelId"),
            cell_kind,
            target_cell: cell_id_for_register(cell_kind),
            expected_next_seq: 0,
            records_applied: 0,
            last_record_digest: Digest32::from_bytes([0u8; 32]),
            running: Vec::new(),
        }
    }

    #[must_use]
    pub const fn cell_kind(&self) -> RegisterCellKind {
        self.cell_kind
    }

    #[must_use]
    pub const fn records_applied(&self) -> u64 {
        self.records_applied
    }

    #[must_use]
    pub const fn last_record_digest(&self) -> Digest32 {
        self.last_record_digest
    }
}

impl ReplayKernel for SingleCellRegisterKernel {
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
        if record.cell != self.target_cell {
            return Ok(());
        }
        if record.seq != self.expected_next_seq {
            return Err(LedgerRefusal::StaleBasis {
                cell: self.target_cell,
                detail: format!(
                    "non-contiguous seq on {}: expected {}, found {}",
                    self.target_cell.canonical_id(),
                    self.expected_next_seq,
                    record.seq
                ),
            });
        }
        decode_register_body(record.cell, Some((record.cell, record.seq)), body_bytes)?;
        let rec_digest = record.digest()?;
        let p_digest = payload_bytes_digest(body_bytes);
        self.running
            .push((record.seq, rec_digest, record.body, p_digest));
        self.expected_next_seq = self.expected_next_seq.saturating_add(1);
        self.records_applied = self.records_applied.saturating_add(1);
        self.last_record_digest = rec_digest;
        Ok(())
    }

    fn state_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(SINGLE_CELL_KERNEL_DOMAIN);
        h.update(&[self.cell_kind.tag()]);
        h.update(&self.records_applied.to_le_bytes());
        for &(seq, rec_d, body_d, pay_d) in &self.running {
            h.update(&seq.to_le_bytes());
            h.update(rec_d.as_bytes());
            h.update(body_d.as_bytes());
            h.update(pay_d.as_bytes());
        }
        Digest32::from_bytes(h.finalize().0)
    }
}

/// Apply-order priority within a single atomic `CELL-OPJ` transaction: `Case` episodes open before
/// `Space`/`Contract`/`Trust` references and before `Custody` units intake into them.
const fn cell_apply_priority(kind: RegisterCellKind) -> u8 {
    match kind {
        RegisterCellKind::Case => 0,
        RegisterCellKind::Space => 1,
        RegisterCellKind::Contract => 2,
        RegisterCellKind::Trust => 3,
        RegisterCellKind::Custody => 4,
    }
}

fn is_interment(payload: &RegisterPayload) -> bool {
    matches!(
        payload,
        RegisterPayload::Custody(CustodyEvent::InterUnit { .. })
            | RegisterPayload::Space(SpaceEvent::RecordInterment { .. })
    )
}

fn maturity_boundary(payload: &RegisterPayload) -> Option<(ContractId, i64)> {
    let RegisterPayload::Contract(event) = payload else {
        return None;
    };
    let (contract, effective) = match event {
        ContractEvent::ObserveSimMaturity(e) => (e.contract, e.performed_at),
        ContractEvent::RecordMaturityMatch { contract, at, .. }
        | ContractEvent::UpdateStatus {
            contract,
            status: ContractStatusTag::Fulfilled | ContractStatusTag::Matured,
            at,
            ..
        } => (*contract, *at),
        _ => return None,
    };
    Some((contract, effective.as_micros()))
}

// The domain layer checks the effective chronology. Only the ledger knows
// the world and the recording clock. Apply the same limit to sealed history.
fn check_registration_time(
    world: Option<WorldKind>,
    payload: &RegisterPayload,
    recorded: &RecordTime,
) -> Result<(), RegisterRefusal> {
    // Evidence must be available even at the earliest possible recording time.
    let lower = i128::from(recorded.instant_us) - i128::from(recorded.evidence.offset_bound_us);
    if let RegisterPayload::Trust(TrustEvent::RecordDeposit {
        trust,
        source_contract,
        source_right,
        at,
        ..
    }) = payload
        && (lower < i128::from(at.as_micros())
            || (source_contract.is_none() && source_right.is_none() && world != Some(WorldKind::Sim)))
    {
        return Err(RegisterRefusal::TrustDepositShort {
            trust: *trust,
            detail: "deposit unavailable at registration or opening outside Sim".to_owned(),
        });
    }
    // Income and every debit take effect by registration too: a receipt not yet available would fund a
    // debit registered beside it, and a debit not yet performed is not one to record.
    if let RegisterPayload::Trust(event) = payload {
        match event {
            TrustEvent::RecordIncomeOrGain { trust, at, .. }
                if lower < i128::from(at.as_micros()) =>
            {
                return Err(RegisterRefusal::TrustDepositShort {
                    trust: *trust,
                    detail: "income unavailable at registration".to_owned(),
                });
            }
            TrustEvent::RecordWithdrawal { trust, at, .. }
            | TrustEvent::RecordDistribution { trust, at, .. }
            | TrustEvent::RecordRefund { trust, at, .. }
                if lower < i128::from(at.as_micros()) =>
            {
                return Err(RegisterRefusal::PrincipalSourceNotPermitted {
                    trust: *trust,
                    detail: "debit not yet performed at registration".to_owned(),
                });
            }
            _ => {}
        }
    }
    if let RegisterPayload::Case(CaseEvent::UpdateStatus { recorded_at, .. }) = payload
        && lower < i128::from(recorded_at.as_micros())
    {
        return Err(RegisterRefusal::CustodyConservation {
            cell: RegisterCellKind::Case,
            detail: "case status is unavailable at ledger registration".into(),
        });
    }
    let Some((contract, effective)) = maturity_boundary(payload) else {
        return Ok(());
    };
    if world != Some(WorldKind::Sim) || lower < i128::from(effective) {
        return Err(RegisterRefusal::MaturityMatchUnattested {
            contract,
            detail: "M0 requires performed Sim evidence available by registration".into(),
        });
    }
    Ok(())
}

/// `INV-SPACE-10`: one physical interment has matching custody and space records in
/// the same atomic operation. Check the completed candidate so opening a case,
/// receiving a unit, verifying its identity and interring it can share one batch.
/// This guard also runs for every authenticated operation during cold replay.
fn validate_interment_bindings<'a>(
    projection: &WorldRegisterProjection,
    payloads: impl IntoIterator<Item = &'a RegisterPayload>,
) -> Result<(), RegisterRefusal> {
    let mut custody = BTreeMap::new();
    let mut spaces = BTreeMap::new();
    for payload in payloads {
        match payload {
            RegisterPayload::Custody(CustodyEvent::InterUnit {
                unit,
                space,
                tag,
                release_act_ref,
                at,
                ..
            }) => {
                let Entry::Vacant(slot) = custody.entry(*unit) else {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!("multiple custody interments for {unit} in one operation"),
                    });
                };
                slot.insert((*space, *tag, *release_act_ref, *at));
            }
            RegisterPayload::Space(SpaceEvent::RecordInterment {
                unit,
                space,
                right,
                slot_index,
                stage2_tag,
                provider_case,
                release_act_ref,
                at,
                ..
            }) => {
                let Entry::Vacant(slot) = spaces.entry(*unit) else {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!("multiple space interments for {unit} in one operation"),
                    });
                };
                slot.insert((
                    (*space, *stage2_tag, *release_act_ref, *at),
                    *provider_case,
                    *right,
                    *slot_index,
                ));
            }
            _ => {}
        }
    }
    if custody.len() != spaces.len() {
        return Err(RegisterRefusal::IdentityChainBroken {
            detail: "interment requires matching custody and space records in one operation"
                .to_owned(),
        });
    }
    for (unit, binding) in custody {
        let Some(&(space_binding, provider_case, right, slot)) = spaces.get(&unit) else {
            return Err(RegisterRefusal::IdentityChainBroken {
                detail: format!("custody interment for {unit} has no matching space record"),
            });
        };
        if binding != space_binding {
            return Err(RegisterRefusal::IdentityChainBroken {
                detail: format!("interment space, tag, performed act or time disagrees for {unit}"),
            });
        }
        let (space, tag, _, at) = binding;
        if !projection
            .rights
            .get(&right)
            .is_some_and(|entitlement| entitlement.space == space && entitlement.effective_at(at))
            || projection
                .spaces
                .get(&space)
                .and_then(|s| s.occupied_slots.get(&slot))
                != Some(&(unit, tag))
        {
            return Err(RegisterRefusal::SpaceNotSaleable {
                space,
                detail: format!("missing effective right {right} or interment slot {slot}"),
            });
        }
        let Some(projected) = projection.units.get(&unit) else {
            return Err(RegisterRefusal::IdentityChainBroken {
                detail: format!("interment cites unknown remains unit {unit}"),
            });
        };
        if projected.provider_case != provider_case
            || projected.tag != tag
            || !projected.stage2_verified
            || projected.custody != (CustodyState::Interred { space })
        {
            return Err(RegisterRefusal::IdentityChainBroken {
                detail: format!(
                    "interment does not bind the verified unit, provider case and space for {unit}"
                ),
            });
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct StagedReplayEntry {
    opj_seq: u64,
    cell: RegisterCellKind,
    cell_seq: u64,
    record_digest: Digest32,
    record: LedgerRecord,
    payload: RegisterPayload,
}

/// The projection retains the first witness at each instant. The journal also
/// records other confirmations at that instant. None can be presented again
/// as fresh evidence after a conflicting reading on the same unit.
#[derive(Default)]
struct RegisterPreview {
    state: WorldRegisterProjection,
    stage2_acts: BTreeSet<(RemainsUnitId, Digest32)>,
}

impl RegisterPreview {
    /// Consume the preview so that a failed check cannot advance either part.
    fn apply(
        mut self,
        payload: &RegisterPayload,
        fold: impl FnOnce(&mut WorldRegisterProjection) -> Result<Digest32, RegisterRefusal>,
    ) -> Result<Self, RegisterRefusal> {
        let pending = |state: &WorldRegisterProjection, unit: &RemainsUnitId| {
            state
                .units
                .get(unit)
                .is_some_and(|u| u.requires_tag_recheck())
        };
        let repeated = match payload {
            RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
                unit, act_ref, ..
            }) => {
                let fresh = self.stage2_acts.insert((*unit, *act_ref));
                (!fresh && pending(&self.state, unit)).then_some(*unit)
            }
            _ => None,
        };
        // Let the register evaluate named holds and chronology first. A
        // redundant confirmation that leaves the hold intact remains valid.
        fold(&mut self.state)?;
        if let Some(unit) = repeated
            && !pending(&self.state, &unit)
        {
            return Err(RegisterRefusal::IdentityChainBroken {
                detail: format!("a prior stage-2 act cannot clear a later tag conflict on {unit}"),
            });
        }
        Ok(self)
    }
}

/// Unified [`ReplayKernel`] that consumes records across all five BD-049 register cells during
/// [`replay_at_anchor`], linearizes them by `CELL-OPJ` sequence (`(opj_seq, priority, cell_seq)`),
/// and rebuilds the complete [`WorldRegisterProjection`].
#[derive(Clone, Debug)]
pub struct FiveRegisterReplayKernel {
    id: KernelId,
    world: Option<WorldKind>,
    staged: Vec<StagedReplayEntry>,
    // A register observation can depend on evidence from another cell in
    // the replay anchor. Retain its header and digest, never its raw body.
    evidence: Vec<(LedgerRecord, Digest32)>,
    journals: BTreeMap<u64, PlannedOpEnvelope>,
}

impl Default for FiveRegisterReplayKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl FiveRegisterReplayKernel {
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: KernelId::parse("kernel-ledger-five-reg-proj").expect("valid static KernelId"),
            world: None,
            staged: Vec::new(),
            evidence: Vec::new(),
            journals: BTreeMap::new(),
        }
    }

    /// Bind replay to its actual store world. An unbound kernel cannot use
    /// synthetic Sim evidence to establish a performed maturity.
    #[must_use]
    pub fn for_world(world: WorldKind) -> Self {
        Self {
            world: Some(world),
            ..Self::new()
        }
    }

    /// Number of register cell records observed during replay.
    #[must_use]
    pub fn staged_count(&self) -> usize {
        self.staged.len()
    }

    fn ordered_entries(&self) -> Result<Vec<StagedReplayEntry>, RegisterRefusal> {
        let mut ordered = self.staged.clone();
        for entry in &mut ordered {
            let dependencies: Vec<_> = entry
                .record
                .deps
                .iter()
                .filter(|(cell, _)| *cell == CellId::OperationJournal)
                .map(|(_, seq)| *seq)
                .collect();
            if is_interment(&entry.payload) && dependencies.len() != 1 {
                return Err(RegisterRefusal::IdentityChainBroken {
                    detail: "interment must cite exactly one atomic operation".to_owned(),
                });
            }
            // A prior journal may be an ordinary dependency of a later write.
            // Its owning operation is established by the actual planned write,
            // rather than by whichever journal dependency happens to come first.
            let mut owner = None;
            for &seq in &dependencies {
                if let Some(envelope) = self.journals.get(&seq)
                    && envelope
                        .write_specs
                        .iter()
                        .any(|spec| spec.matches_publication(&entry.record, seq))
                {
                    if owner.is_some_and(|prior| prior != seq) {
                        return Err(RegisterRefusal::IdentityChainBroken {
                            detail: "register publication has ambiguous operation ownership"
                                .to_owned(),
                        });
                    }
                    owner = Some(seq);
                }
            }
            if let Some(owner) = owner {
                entry.opj_seq = owner;
            } else if let RegisterPayload::Trust(TrustEvent::RecordDeposit { trust, .. }) =
                &entry.payload
            {
                return Err(RegisterRefusal::TrustDepositShort {
                    trust: *trust,
                    detail: "deposit lacks its own committed operation".to_owned(),
                });
            } else if let Some((contract, _)) = maturity_boundary(&entry.payload) {
                return Err(RegisterRefusal::MaturityMatchUnattested {
                    contract,
                    detail: "maturity evidence or transition lacks its own committed operation"
                        .into(),
                });
            } else if !dependencies.is_empty() {
                return Err(RegisterRefusal::IdentityChainBroken {
                    detail: format!(
                        "{}#{} cites a journal without a matching publication",
                        entry.cell.canonical_id(),
                        entry.cell_seq
                    ),
                });
            }
        }
        ordered.sort_by_key(|entry| {
            (
                entry.opj_seq,
                cell_apply_priority(entry.cell),
                entry.cell_seq,
            )
        });
        Ok(ordered)
    }

    /// Dependency presence alone does not prove operation membership. Match the
    /// complete published register subset, including per-cell order, against the
    /// committed journal's actual write plan. Also detect a crash before its first
    /// publication, when there is no staged domain record to trigger the pair guard.
    fn validate_publications(
        &self,
        ordered: &[StagedReplayEntry],
    ) -> Result<(), RegisterLedgerError> {
        let mut published: BTreeMap<u64, Vec<&StagedReplayEntry>> = BTreeMap::new();
        let mut versions: BTreeMap<_, _> = self
            .evidence
            .iter()
            .map(|(record, digest)| ((record.cell, record.seq), (record, *digest)))
            .collect();
        for entry in ordered {
            published.entry(entry.opj_seq).or_default().push(entry);
            versions.insert(
                (entry.record.cell, entry.cell_seq),
                (&entry.record, entry.record_digest),
            );
        }
        let mut committed = BTreeSet::new();
        let mut order = DecisionOrder::default();
        for (&seq, envelope) in &self.journals {
            if committed.contains(&envelope.entry.op) {
                return Err(inconsistent_decision(
                    seq,
                    "repeated decision for a committed operation",
                )
                .into());
            }
            // A receipt need not include a read-only source. Check every version
            // in this cut. Retry and recovery check the complete read vector.
            order.observe(&envelope.entry, |cell, pos| {
                Ok(versions.get(&(cell, pos)).copied())
            })?;
            if envelope.entry.decision != CommitDecision::Committed {
                // The refusal witnessed its reads but did not spend the ID.
                continue;
            }
            committed.insert(envelope.entry.op);
            let mut specs: Vec<_> = envelope
                .write_specs
                .iter()
                .filter(|spec| register_kind_for_cell(spec.cell).is_some())
                .collect();
            let mut records = published.get(&seq).cloned().unwrap_or_default();
            let refusal = || RegisterRefusal::IdentityChainBroken {
                detail: format!(
                    "register publications do not match the committed CELL-OPJ#{seq} write plan"
                ),
            };
            if specs.len() != records.len() {
                return Err(refusal().into());
            }
            specs.sort_by_key(|spec| {
                cell_apply_priority(register_kind_for_cell(spec.cell).expect("filtered"))
            });
            records.sort_by_key(|entry| (cell_apply_priority(entry.cell), entry.cell_seq));
            for (spec, entry) in specs.into_iter().zip(records) {
                if !spec.matches_publication(&entry.record, seq) {
                    return Err(refusal().into());
                }
                order.publish(seq, &entry.record)?;
                if spec.cell == CellId::Contract {
                    validate_contract_metadata(&entry.payload, &spec.metadata)?;
                }
            }
        }
        Ok(())
    }

    // A lower-level publisher must declare the actual source cells at the
    // preceding cut, including empty heads when creating the sources in
    // this operation. Siblings are folded in cell order.
    fn check_deposit_reads(
        &self,
        entry: &StagedReplayEntry,
        prior: &BTreeMap<CellId, (u64, Digest32)>,
        projection: &WorldRegisterProjection,
    ) -> Result<(), RegisterRefusal> {
        let RegisterPayload::Trust(TrustEvent::RecordDeposit {
            trust,
            source_contract,
            source_right,
            ..
        }) = &entry.payload
        else {
            return Ok(());
        };
        let Some(owner) = self.journals.get(&entry.opj_seq) else {
            return Err(RegisterRefusal::TrustDepositShort {
                trust: *trust,
                detail: "missing deposit decision".to_owned(),
            });
        };
        let declared = |cell| {
            let (seq, digest) = prior.get(&cell).copied().unwrap_or((SEQ_EMPTY_CELL, GENESIS_PREV));
            owner.entry.reads.contains(&(cell, seq, digest))
        };
        let uses_contract = source_contract.is_some()
            || source_right
                .and_then(|id| projection.rights.get(&id))
                .is_some_and(|right| right.contract.is_some());
        if !declared(CellId::Trust)
            || (source_right.is_some() && !declared(CellId::Space))
            || (uses_contract && !declared(CellId::Contract))
        {
            return Err(RegisterRefusal::TrustDepositShort {
                trust: *trust,
                detail: format!("deposit lacks a source read at CELL-OPJ#{}", entry.opj_seq),
            });
        }
        Ok(())
    }

    /// Sort staged records strictly by `CELL-OPJ` linearization order and fold every record into
    /// a fresh [`WorldRegisterProjection`].
    pub fn rebuild_projection(&self) -> Result<WorldRegisterProjection, RegisterLedgerError> {
        Ok(self.rebuild_preview()?.state)
    }

    fn rebuild_preview(&self) -> Result<RegisterPreview, RegisterLedgerError> {
        let ordered = self.ordered_entries()?;
        self.validate_publications(&ordered)?;
        let mut preview = RegisterPreview::default();
        let mut prior = BTreeMap::new();
        let mut sink = NoopRegisterTraceSink;
        for operation in ordered.chunk_by(|a, b| a.opj_seq == b.opj_seq) {
            for entry in operation {
                check_registration_time(self.world, &entry.payload, &entry.record.recorded)?;
                self.check_deposit_reads(entry, &prior, &preview.state)?;
                preview = preview
                    .apply(&entry.payload, |state| {
                        state.apply_payload(&entry.payload, &mut sink)
                    })
                    .map_err(|mut err| {
                        // Reporting the authenticated location allows a historical violation
                        // to be found without reordering or modifying the source ledger.
                        if let RegisterRefusal::SpaceNotSaleable { detail, .. }
                        | RegisterRefusal::RightDoubleIssue { detail, .. }
                        | RegisterRefusal::InterOverCapacity { detail, .. }
                        | RegisterRefusal::UnilateralCustodyLeg { detail, .. }
                        | RegisterRefusal::TrustDepositShort { detail, .. } = &mut err
                        {
                            detail.push_str(&format!(
                                " at {}#{} body={}",
                                entry.cell.canonical_id(),
                                entry.cell_seq,
                                entry.record.body
                            ));
                        }
                        err
                    })?;
            }
            validate_interment_bindings(
                &preview.state,
                operation.iter().map(|entry| &entry.payload),
            )?;
            for entry in operation {
                prior.insert(entry.record.cell, (entry.cell_seq, entry.record_digest));
            }
        }
        Ok(preview)
    }
}

impl ReplayKernel for FiveRegisterReplayKernel {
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
        if record.cell == CellId::OperationJournal {
            let plan = PlannedOpEnvelope::from_journal_record(record, body_bytes)?;
            self.journals.insert(record.seq, plan);
            return Ok(());
        }
        let Some(kind) = register_kind_for_cell(record.cell) else {
            self.evidence.push((record.clone(), record.digest()?));
            return Ok(());
        };
        let payload =
            decode_register_body(record.cell, Some((record.cell, record.seq)), body_bytes)?;
        let record_digest = record.digest()?;
        self.staged.push(StagedReplayEntry {
            // Resolve ownership only after seeing all journal plans.
            opj_seq: u64::MAX,
            cell: kind,
            cell_seq: record.seq,
            record_digest,
            record: record.clone(),
            payload,
        });
        Ok(())
    }

    fn state_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(FIVE_REG_KERNEL_DOMAIN);
        let mut ordered = self
            .ordered_entries()
            .unwrap_or_else(|_| self.staged.clone());
        ordered.sort_by_key(|e| (e.opj_seq, cell_apply_priority(e.cell), e.cell_seq));
        h.update(&(ordered.len() as u64).to_le_bytes());
        for e in &ordered {
            h.update(&e.opj_seq.to_le_bytes());
            h.update(&[e.cell.tag()]);
            h.update(&e.cell_seq.to_le_bytes());
            h.update(e.record_digest.as_bytes());
        }
        match self.rebuild_projection() {
            Ok(proj) => {
                h.update(&[1u8]);
                h.update(proj.state_digest().as_bytes());
            }
            Err(err) => {
                h.update(&[0u8]);
                h.update(&err.code().to_le_bytes());
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }
}

// ============================================================================
// RegisterLedgerEngine: Atomic 5-Cell Operations over Real CommitSequencer
// ============================================================================

/// High-level register engine executing all five domain register cells (`custody`, `case`,
/// `space`, `contract`, `trust`) strictly on top of BD-031's real [`CommitSequencer`],
/// [`LedgerReader`], [`verify_cell`], and [`replay_at_anchor`].
#[derive(Clone, Debug)]
pub struct RegisterLedgerEngine {
    world: WorldKind,
    sequencer: CommitSequencer,
    opj_epoch: u64,
    cell_epochs: BTreeMap<CellId, u64>,
}

impl RegisterLedgerEngine {
    /// Create a register engine for `(world, tenant)` pinning `epoch` across `CELL-OPJ` and all
    /// five register cells.
    #[must_use]
    pub fn new(world: WorldKind, tenant: TenantId, epoch: u64) -> Self {
        let mut seq = CommitSequencer::new(world, tenant, epoch);
        let mut cell_epochs = BTreeMap::new();
        for cell in FIVE_REGISTER_CELLS {
            seq = seq.with_cell_epoch(cell, epoch);
            cell_epochs.insert(cell, epoch);
        }
        Self {
            world,
            sequencer: seq,
            opj_epoch: epoch,
            cell_epochs,
        }
    }

    #[must_use]
    pub const fn world(&self) -> WorldKind {
        self.world
    }

    #[must_use]
    pub fn reader(&self) -> LedgerReader {
        let mut reader = LedgerReader::for_tenant(self.world, self.sequencer.tenant().clone())
            .with_cell_epoch(CellId::OperationJournal, self.opj_epoch);
        for (&cell, &ep) in &self.cell_epochs {
            reader = reader.with_cell_epoch(cell, ep);
        }
        reader
    }

    /// Snapshot a dependency-closed [`Anchor`] covering `CELL-OPJ` and every populated cell among
    /// the five register cells.
    pub fn snapshot_anchor<S: Store>(
        &self,
        store: &mut S,
        sink: &mut dyn TraceSink,
    ) -> Result<Anchor, LedgerRefusal> {
        let mut cells = Vec::with_capacity(FIVE_REGISTER_CELLS.len() + 1);
        cells.push(CellId::OperationJournal);
        cells.extend_from_slice(&FIVE_REGISTER_CELLS);
        self.reader().snapshot_anchor(store, &cells, sink)
    }

    /// Verify all five register cells (plus `CELL-OPJ`) using BD-031's real [`verify_cell`]
    /// and return the authenticated [`CommittedHead`] of each cell.
    pub fn verify_all_cells<S: Store>(
        &self,
        store: &mut S,
        sink: &mut dyn TraceSink,
    ) -> Result<BTreeMap<RegisterCellKind, Option<CommittedHead>>, LedgerRefusal> {
        self.reader()
            .snapshot_anchor(store, &[CellId::OperationJournal], sink)?;
        let mut heads = BTreeMap::new();
        for kind in RegisterCellKind::ALL_FIVE {
            let cell = cell_id_for_register(kind);
            let ep = self
                .cell_epochs
                .get(&cell)
                .copied()
                .unwrap_or(self.opj_epoch);
            let rep = verify_cell(store, self.world, cell, ep, sink)?;
            heads.insert(kind, rep.head);
        }
        Ok(heads)
    }

    /// Deterministically replay all five register cells at `as_of` through BD-031's real
    /// [`replay_at_anchor`] using five per-cell `SingleCellRegisterKernel`s plus the unified
    /// `FiveRegisterReplayKernel`, returning both the [`ReplayResult`] and a typed
    /// [`ProjectionView<WorldRegisterProjection>`] carrying its mandatory high-water mark.
    pub fn replay_at_anchor<S: Store>(
        &self,
        store: &mut S,
        as_of: &Anchor,
        sink: &mut dyn TraceSink,
    ) -> Result<(ReplayResult, ProjectionView<WorldRegisterProjection>), RegisterLedgerError> {
        let (result, preview) = self.replay_preview(store, as_of, sink)?;
        let view = ProjectionView {
            projection_name: "five_register_world_projection".to_owned(),
            state: preview.state,
            high_water_mark: result.high_water_mark.clone(),
            anchor_ref: result.anchor_ref,
            output_digest: result.combined_digest,
        };
        Ok((result, view))
    }

    fn replay_preview<S: Store>(
        &self,
        store: &mut S,
        as_of: &Anchor,
        sink: &mut dyn TraceSink,
    ) -> Result<(ReplayResult, RegisterPreview), RegisterLedgerError> {
        let mut k_cust = SingleCellRegisterKernel::new(RegisterCellKind::Custody);
        let mut k_case = SingleCellRegisterKernel::new(RegisterCellKind::Case);
        let mut k_space = SingleCellRegisterKernel::new(RegisterCellKind::Space);
        let mut k_contract = SingleCellRegisterKernel::new(RegisterCellKind::Contract);
        let mut k_trust = SingleCellRegisterKernel::new(RegisterCellKind::Trust);
        let mut k_five = FiveRegisterReplayKernel::for_world(self.world);

        let reader = self.reader();
        let result = replay_at_anchor(
            store,
            self.world,
            as_of,
            &reader,
            &mut [
                &mut k_cust,
                &mut k_case,
                &mut k_space,
                &mut k_contract,
                &mut k_trust,
                &mut k_five,
            ],
            sink,
        )?;
        Ok((result, k_five.rebuild_preview()?))
    }

    /// Execute two independent cold replays at `as_of` and verify bit-identical equality across
    /// every single cell kernel and the unified projection kernel (`INV-DET-1`, refusal `236`).
    pub fn verify_bit_identical_replay<S: Store>(
        &self,
        store: &mut S,
        as_of: &Anchor,
        sink: &mut dyn TraceSink,
    ) -> Result<(ReplayResult, ProjectionView<WorldRegisterProjection>), RegisterLedgerError> {
        let (r1, v1) = self.replay_at_anchor(store, as_of, sink)?;
        let (r2, v2) = self.replay_at_anchor(store, as_of, sink)?;
        verify_replay_match(&r1, &r2, sink)?;
        if v1.state != v2.state {
            return Err(LedgerRefusal::ReplayDivergence {
                kernel_id: "fdcare-ledger::registers::five_cell_projection".to_owned(),
                class: DeterminismClass::Exact,
                expected: v1.state.state_digest_v6(),
                actual: v2.state.state_digest_v6(),
            }
            .into());
        }
        Ok((r1, v1))
    }

    /// Validate and atomically commit one [`RegisterPayload`] onto its owning ledger cell via
    /// [`CommitSequencer`]. On domain refusal, zero bytes are written to any register cell.
    pub fn commit_event<S: Store>(
        &mut self,
        store: &mut S,
        op: OperationId,
        payload: &RegisterPayload,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<SequencedCommitReceipt, RegisterLedgerError> {
        self.commit_batch_internal(
            store,
            op,
            std::slice::from_ref(payload),
            recorded,
            None,
            sink,
        )
    }

    /// Validate and atomically commit a multi-cell batch of [`RegisterPayload`] events through
    /// `CELL-OPJ` and [`CommitSequencer`].
    pub fn commit_batch<S: Store>(
        &mut self,
        store: &mut S,
        op: OperationId,
        payloads: &[RegisterPayload],
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<SequencedCommitReceipt, RegisterLedgerError> {
        self.commit_batch_internal(store, op, payloads, recorded, None, sink)
    }

    /// Same as [`Self::commit_batch`], with deterministic crash injection after `limit` cell
    /// publications post-`CELL-OPJ` commit (delegating directly to
    /// [`CommitSequencer::submit_with_crash_after_publishes`]).
    pub fn commit_batch_with_crash_after_publishes<S: Store>(
        &mut self,
        store: &mut S,
        op: OperationId,
        payloads: &[RegisterPayload],
        recorded: RecordTime,
        max_cell_publishes_before_crash: usize,
        sink: &mut dyn TraceSink,
    ) -> Result<SequencedCommitReceipt, RegisterLedgerError> {
        self.commit_batch_internal(
            store,
            op,
            payloads,
            recorded,
            Some(max_cell_publishes_before_crash),
            sink,
        )
    }

    /// Delegate crash recovery directly to [`CommitSequencer::recover_and_republish`].
    pub fn recover_and_republish<S: Store>(
        &mut self,
        store: &mut S,
        sink: &mut dyn TraceSink,
    ) -> Result<OpjRecoveryReport, LedgerRefusal> {
        self.sequencer.recover_and_republish(store, sink)
    }

    fn commit_batch_internal<S: Store>(
        &mut self,
        store: &mut S,
        op: OperationId,
        payloads: &[RegisterPayload],
        recorded: RecordTime,
        crash_after_publishes: Option<usize>,
        sink: &mut dyn TraceSink,
    ) -> Result<SequencedCommitReceipt, RegisterLedgerError> {
        if payloads.is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: "commit_batch requires at least one RegisterPayload".to_owned(),
            }
            .into());
        }

        guard_action_authority(store, self.world, CellId::OperationJournal, sink)?;
        // Snapshot every register. The sequencer rechecks this vector under its lease.
        let reads = self
            .sequencer
            .snapshot_read_vector(store, &FIVE_REGISTER_CELLS, sink)?;

        // Cross-cell order is canonical. Preserve the caller's occurrence order
        // within each cell, including repeated byte-identical writes.
        let mut sorted_indices: Vec<usize> = (0..payloads.len()).collect();
        sorted_indices.sort_by_key(|&i| (cell_apply_priority(payloads[i].cell_kind()), i));
        let mut planned_writes = Vec::with_capacity(payloads.len());
        let mut scopes = Vec::new();
        for &idx in &sorted_indices {
            let p = &payloads[idx];
            let body_bytes = p.to_canonical_bytes();
            let cell = cell_id_for_register(p.cell_kind());
            let scope_name = format!("register:{}", p.cell_kind().slug());
            let scope = InvariantScopeId::new(scope_name)?;
            if !scopes.contains(&scope) {
                scopes.push(scope);
            }
            planned_writes.push(PlannedCellWrite {
                cell,
                kind: RecordKind::ClaimCommit,
                body_bytes,
                extra_deps: Vec::new(),
                recorded: recorded.clone(),
                metadata: metadata_for_register_payload(p),
            });
        }
        // Resolve a lost reply before replaying non-repeatable domain transitions.
        let req = SequencedOperationRequest {
            op,
            reads,
            scopes,
            writes: planned_writes,
            lease: None,
            recorded,
        };
        self.sequencer.submit_checked(
            store,
            req,
            crash_after_publishes,
            sink,
            |store, req, sink| {
                let anchor = self.snapshot_anchor(store, sink)?;
                let (_, mut candidate) = self.replay_preview(store, &anchor, sink)?;
                for (&idx, write) in sorted_indices.iter().zip(&req.writes) {
                    let payload = &payloads[idx];
                    check_registration_time(Some(self.world), payload, &write.recorded)?;
                    candidate = candidate.apply(payload, |state| {
                        state.apply_canonical_bytes(
                            payload.cell_kind(),
                            &write.body_bytes,
                            &mut NoopRegisterTraceSink,
                        )
                    })?;
                }
                validate_interment_bindings(&candidate.state, payloads)?;
                Ok(None)
            },
        )
    }
}
