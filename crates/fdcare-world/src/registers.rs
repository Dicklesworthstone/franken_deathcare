//! Five append-only domain register cells (`custody`, `case`, `space`, `contract`, `trust`),
//! canonical little-endian wire codecs, zero-margin custody invariants (`ODR-03`), acyclic
//! physical-remains lineage DAG (`ADR-CUST-09`), PII/T3 schema audit (`INV-P10`), S0/S1/S2
//! custody counterexample schedules (§15.2), and pure deterministic projections (`BD-049`).
//!
//! # Layer law (`K` rank 2, plan §30.5)
//!
//! - Depends strictly on `fdcare-core` (S0), `fdcare-claim` (K0), and `fdcare-law` (K1).
//! - Zero `asupersync`, zero `fdcare-ledger`, zero `serde`, zero ambient clock/RNG,
//!   `#![forbid(unsafe_code)]`, `BTreeMap`/`BTreeSet` only for digest determinism.
//! - Storage persistence (`LedgerWriter`, `CommitSequencer`, `CELL-OPJ`, register-before-resolve,
//!   and `replay_at_anchor`) binds to these types in `fdcare-ledger::registers` (Layer `S1`).
//!
//! # Compile-time guards (`INV-P8`, `INV-P10`, BD-049 / BD-050 split)
//!
//! No `ActRecord` type or constructor exists in `fdcare-world::registers` (that boundary belongs
//! to BD-050 and `fdcare-authd` / `fdcare-sealer` only):
//!
//! ```compile_fail,E0432
//! use fdcare_world::registers::ActRecord;
//! ```
//!
//! No register event constructor accepts a decedent name, calendar birth date, or T3 field:
//!
//! ```compile_fail,E0599
//! use fdcare_world::registers::CaseEvent;
//! let _ = CaseEvent::open_with_name("Jane Doe");
//! ```
//!
//! Positive control (proves `fdcare_world::registers` compiles cleanly and schema audit passes):
//!
//! ```
//! use fdcare_world::registers::{
//!     RegisterCellKind, WorldRegisterProjection, audit_register_schemas,
//!     canonical_register_schemas,
//! };
//! let audit = audit_register_schemas(&canonical_register_schemas())
//!     .expect("canonical five-register schemas carry zero PII, calendar date, or T3 fields");
//! assert_eq!(audit.cells_audited, 5);
//! assert_eq!(RegisterCellKind::ALL_FIVE.len(), 5);
//! let proj = WorldRegisterProjection::new();
//! assert_eq!(proj.total_applied(), 0);
//! ```

#![forbid(unsafe_code)]

mod funding;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, CustodyLegId, Digest32, DiscrepancyId, EditionId,
    MAX_CANONICAL_VEC_LEN, ObjectionId, OccurrenceId, OperatorId, PriceListDigest, RemainsUnitId,
    ResourceId, RightId, RoleId, SiteId, SpaceId, TagDigest, TenantDecedentKey, TenantPartyKey,
    TransferId, TrustId, UnitHandoff,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney, RoundingRule};
use fdcare_core::refusal::{Locator, RaiseContext, Refusal, RefusalBasis, RefusalCatalog, RefusalCode};
use fdcare_core::time::DcInstant;

/// Magic header for canonical `fdcare-world::registers` payloads (`FMT-REG-CELL-1`).
pub const REGISTER_CELL_MAGIC: [u8; 4] = *b"FDRC";

/// Canonical wire format version for `FMT-REG-CELL-1`.
pub const REGISTER_CELL_VERSION: u16 = 1;

/// Fixed Sim intake assumption for §15.2. An event can tighten this limit
/// for its transition but cannot establish legal compliance or extend it.
pub const DEFAULT_HOLDING_CLOCK_LIMIT_HOURS: u32 = 24;

const REGISTER_PAYLOAD_DIGEST_DOMAIN: &[u8] = b"FDCARE-REG-CELL-PAYLOAD-V1\0";
const REGISTER_STATE_DIGEST_DOMAIN: &[u8] = b"FDCARE-REG-STATE-DIGEST-V1\0";
const REGISTER_CELL_STATE_DOMAIN: &[u8] = b"FDCARE-REG-SINGLE-CELL-V1\0";
const SCHEMA_AUDIT_DIGEST_DOMAIN: &[u8] = b"FDCARE-REG-SCHEMA-AUDIT-V1\0";

/// Exact five domain register cells owned by `BD-049` (plan §12.3, §15, §18–§20).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum RegisterCellKind {
    Custody = 1,
    Case = 2,
    Space = 5,
    Contract = 6,
    Trust = 7,
}

impl RegisterCellKind {
    /// All five BD-049 register cells in canonical order.
    pub const ALL_FIVE: [Self; 5] = [
        Self::Custody,
        Self::Case,
        Self::Space,
        Self::Contract,
        Self::Trust,
    ];

    /// Numeric wire tag matching `fdcare-ledger::ledger::CellId`.
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// Decode wire tag back into a [`RegisterCellKind`].
    pub fn from_tag(tag: u8) -> Result<Self, RegisterRefusal> {
        match tag {
            1 => Ok(Self::Custody),
            2 => Ok(Self::Case),
            5 => Ok(Self::Space),
            6 => Ok(Self::Contract),
            7 => Ok(Self::Trust),
            other => Err(RegisterRefusal::InvalidInput {
                cell: Self::Custody,
                detail: format!("unknown RegisterCellKind wire tag {other}"),
            }),
        }
    }

    /// Canonical plan cell id (`CELL-CUST`, `CELL-CASE`, `CELL-SPACE`, `CELL-CONTRACT`, `CELL-TRUST`).
    #[must_use]
    pub const fn canonical_id(self) -> &'static str {
        match self {
            Self::Custody => "CELL-CUST",
            Self::Case => "CELL-CASE",
            Self::Space => "CELL-SPACE",
            Self::Contract => "CELL-CONTRACT",
            Self::Trust => "CELL-TRUST",
        }
    }

    /// Canonical lowercase slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Custody => "custody",
            Self::Case => "case",
            Self::Space => "space",
            Self::Contract => "contract",
            Self::Trust => "trust",
        }
    }
}

impl fmt::Display for RegisterCellKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.canonical_id())
    }
}

// ============================================================================
// Typed Register Refusals (100% aligned with registries/refusals.toml)
// ============================================================================

/// Domain refusals raised by the five register cells, carrying exact `registries/refusals.toml`
/// codes and convertible to authoritative `fdcare_core::refusal::Refusal` via [`Self::to_refusal`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RegisterRefusal {
    /// `FDCARE-REF-120` (`CustodyConservation`, exit 3).
    CustodyConservation { cell: RegisterCellKind, detail: String },
    /// `FDCARE-REF-121` (`IdentityChainBroken`, exit 3).
    IdentityChainBroken { detail: String },
    /// `FDCARE-REF-122` (`HoldingClockExceeded`, exit 3).
    HoldingClockExceeded {
        unit: RemainsUnitId,
        elapsed_hours: u64,
        limit_hours: u32,
        detail: String,
    },
    /// `FDCARE-REF-123` (`CoolerOverCapacity`, exit 3).
    CoolerOverCapacity {
        site: SiteId,
        occupied: u32,
        rated_bays: u32,
    },
    /// `FDCARE-REF-124` (`DispositionPreconditionIndeterminate`, exit 3).
    DispositionPreconditionIndeterminate { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-126` (`UnilateralCustodyLeg`, exit 3).
    UnilateralCustodyLeg { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-127` (`DecedentCustodyUnknown`, exit 3).
    DecedentCustodyUnknown { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-128` (`RightToControlObjectionOpen`, exit 3).
    RightToControlObjectionOpen {
        provider_case: ProviderCaseId,
        objection_id: ObjectionId,
    },
    /// `FDCARE-REF-129` (`OpenIdentityDiscrepancy`, exit 3).
    OpenIdentityDiscrepancy {
        unit: RemainsUnitId,
        discrepancy_id: DiscrepancyId,
    },
    /// `FDCARE-REF-130` (`SpaceNotSaleable`, exit 3).
    SpaceNotSaleable { space: SpaceId, detail: String },
    /// `FDCARE-REF-134` (`RightDoubleIssue`, exit 3).
    RightDoubleIssue {
        space: SpaceId,
        right: RightId,
        detail: String,
    },
    /// `FDCARE-REF-135` (`InterOverCapacity`, exit 3).
    InterOverCapacity {
        space: SpaceId,
        slot_index: u8,
        capacity: u8,
        detail: String,
    },
    /// `FDCARE-REF-140` (`TrustDepositShort`, exit 3).
    TrustDepositShort { trust: TrustId, detail: String },
    /// `FDCARE-REF-142` (`PrincipalSourceNotPermitted`, exit 3).
    PrincipalSourceNotPermitted { trust: TrustId, detail: String },
    /// `FDCARE-REF-175` (`CohortKeyPiiField`, exit 7).
    CohortKeyPiiField { contract: ContractId, detail: String },
    /// `FDCARE-REF-176` (`PaymentAllocationInvalid`, exit 3).
    PaymentAllocationInvalid { contract: ContractId, detail: String },
    /// `FDCARE-REF-179` (`MaturityMatchUnattested`, exit 3).
    MaturityMatchUnattested { contract: ContractId, detail: String },
    /// `FDCARE-REF-215` (`PiiInRegister`, exit 7).
    PiiInRegister {
        cell: RegisterCellKind,
        rule: String,
        detail: String,
    },
    /// `FDCARE-REF-248` (`InvalidInput`, exit 3).
    InvalidInput { cell: RegisterCellKind, detail: String },
    /// `FDCARE-REF-750` (`ConsumedUnitReused`, exit 3).
    ConsumedUnitReused {
        unit: RemainsUnitId,
        consumed_by: LineageEventId,
    },
    /// `FDCARE-REF-751` (`UnauthorizedRemainsSplit`, exit 3).
    UnauthorizedRemainsSplit { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-752` (`UnauthorizedCommingling`, exit 3).
    UnauthorizedCommingling { detail: String },
    /// `FDCARE-REF-753` (`UnitRecipientMismatch`, exit 3).
    UnitRecipientMismatch { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-754` (`LineageIncomplete`, exit 3).
    LineageIncomplete { detail: String },
}

impl RegisterRefusal {
    /// Numeric catalogue refusal code from `registries/refusals.toml`.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::CustodyConservation { .. } => 120,
            Self::IdentityChainBroken { .. } => 121,
            Self::HoldingClockExceeded { .. } => 122,
            Self::CoolerOverCapacity { .. } => 123,
            Self::DispositionPreconditionIndeterminate { .. } => 124,
            Self::UnilateralCustodyLeg { .. } => 126,
            Self::DecedentCustodyUnknown { .. } => 127,
            Self::RightToControlObjectionOpen { .. } => 128,
            Self::OpenIdentityDiscrepancy { .. } => 129,
            Self::SpaceNotSaleable { .. } => 130,
            Self::RightDoubleIssue { .. } => 134,
            Self::InterOverCapacity { .. } => 135,
            Self::TrustDepositShort { .. } => 140,
            Self::PrincipalSourceNotPermitted { .. } => 142,
            Self::CohortKeyPiiField { .. } => 175,
            Self::PaymentAllocationInvalid { .. } => 176,
            Self::MaturityMatchUnattested { .. } => 179,
            Self::PiiInRegister { .. } => 215,
            Self::InvalidInput { .. } => 248,
            Self::ConsumedUnitReused { .. } => 750,
            Self::UnauthorizedRemainsSplit { .. } => 751,
            Self::UnauthorizedCommingling { .. } => 752,
            Self::UnitRecipientMismatch { .. } => 753,
            Self::LineageIncomplete { .. } => 754,
        }
    }

    /// Canonical process exit code from `registries/refusal_families.toml`.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::CohortKeyPiiField { .. } | Self::PiiInRegister { .. } => 7,
            _ => 3,
        }
    }

    /// Canonical `FDCARE-REF-NNN` identifier.
    #[must_use]
    pub fn refusal_id(&self) -> String {
        format!("FDCARE-REF-{}", self.code())
    }

    /// Affected register cell.
    #[must_use]
    pub const fn cell(&self) -> RegisterCellKind {
        match self {
            Self::CustodyConservation { cell, .. }
            | Self::PiiInRegister { cell, .. }
            | Self::InvalidInput { cell, .. } => *cell,
            Self::SpaceNotSaleable { .. }
            | Self::RightDoubleIssue { .. }
            | Self::InterOverCapacity { .. } => RegisterCellKind::Space,
            Self::TrustDepositShort { .. } | Self::PrincipalSourceNotPermitted { .. } => {
                RegisterCellKind::Trust
            }
            Self::CohortKeyPiiField { .. }
            | Self::PaymentAllocationInvalid { .. }
            | Self::MaturityMatchUnattested { .. } => RegisterCellKind::Contract,
            _ => RegisterCellKind::Custody,
        }
    }

    /// Raise an authoritative [`fdcare_core::refusal::Refusal`] strictly from the embedded M0
    /// `RefusalCatalog` (proving code, family, exit code, and `Recovery` match the registry).
    #[must_use]
    pub fn to_refusal(&self) -> Refusal {
        let cat = RefusalCatalog::embedded_m0();
        let code = RefusalCode::new(self.code()).expect("registered BD-049 refusal code");
        let basis = match self {
            Self::PiiInRegister { .. } | Self::CohortKeyPiiField { .. } => {
                RefusalBasis::EthicalPolicy
            }
            Self::RightToControlObjectionOpen { .. }
            | Self::DecedentCustodyUnknown { .. }
            | Self::OpenIdentityDiscrepancy { .. }
            | Self::SpaceNotSaleable { .. }
            | Self::MaturityMatchUnattested { .. } => RefusalBasis::LicensedAct {
                class: "ReservedHumanAct".to_owned(),
            },
            _ => RefusalBasis::EpistemicRule {
                rule: "BD-049-register-invariant".to_owned(),
            },
        };
        let ctx = RaiseContext::new(
            self.to_string(),
            Locator::resource("register_cell", self.cell().canonical_id()),
            basis,
        );
        cat.raise(code, ctx)
            .expect("every BD-049 RegisterRefusal code must be active in RefusalCatalog::embedded_m0()")
    }
}

impl fmt::Display for RegisterRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CustodyConservation { cell, detail } => {
                write!(f, "FDCARE-REF-120 CustodyConservation ({cell}): {detail}")
            }
            Self::IdentityChainBroken { detail } => {
                write!(f, "FDCARE-REF-121 IdentityChainBroken: {detail}")
            }
            Self::HoldingClockExceeded {
                unit,
                elapsed_hours,
                limit_hours,
                detail,
            } => write!(
                f,
                "FDCARE-REF-122 HoldingClockExceeded ({unit}: {elapsed_hours}h > {limit_hours}h): {detail}"
            ),
            Self::CoolerOverCapacity {
                site,
                occupied,
                rated_bays,
            } => write!(
                f,
                "FDCARE-REF-123 CoolerOverCapacity ({site}: occupied={occupied} > rated={rated_bays})"
            ),
            Self::DispositionPreconditionIndeterminate { unit, detail } => write!(
                f,
                "FDCARE-REF-124 DispositionPreconditionIndeterminate ({unit}): {detail}"
            ),
            Self::UnilateralCustodyLeg { unit, detail } => {
                write!(f, "FDCARE-REF-126 UnilateralCustodyLeg ({unit}): {detail}")
            }
            Self::DecedentCustodyUnknown { unit, detail } => {
                write!(f, "FDCARE-REF-127 DecedentCustodyUnknown ({unit}): {detail}")
            }
            Self::RightToControlObjectionOpen {
                provider_case,
                objection_id,
            } => write!(
                f,
                "FDCARE-REF-128 RightToControlObjectionOpen ({provider_case}, {objection_id})"
            ),
            Self::OpenIdentityDiscrepancy {
                unit,
                discrepancy_id,
            } => write!(
                f,
                "FDCARE-REF-129 OpenIdentityDiscrepancy ({unit}, {discrepancy_id})"
            ),
            Self::SpaceNotSaleable { space, detail } => {
                write!(f, "FDCARE-REF-130 SpaceNotSaleable ({space}): {detail}")
            }
            Self::RightDoubleIssue {
                space,
                right,
                detail,
            } => write!(
                f,
                "FDCARE-REF-134 RightDoubleIssue ({space}, {right}): {detail}"
            ),
            Self::InterOverCapacity {
                space,
                slot_index,
                capacity,
                detail,
            } => write!(
                f,
                "FDCARE-REF-135 InterOverCapacity ({space}, slot={slot_index}, cap={capacity}): {detail}"
            ),
            Self::TrustDepositShort { trust, detail } => {
                write!(f, "FDCARE-REF-140 TrustDepositShort ({trust}): {detail}")
            }
            Self::PrincipalSourceNotPermitted { trust, detail } => write!(
                f,
                "FDCARE-REF-142 PrincipalSourceNotPermitted ({trust}): {detail}"
            ),
            Self::CohortKeyPiiField { contract, detail } => {
                write!(f, "FDCARE-REF-175 CohortKeyPiiField ({contract}): {detail}")
            }
            Self::PaymentAllocationInvalid { contract, detail } => write!(
                f,
                "FDCARE-REF-176 PaymentAllocationInvalid ({contract}): {detail}"
            ),
            Self::MaturityMatchUnattested { contract, detail } => write!(
                f,
                "FDCARE-REF-179 MaturityMatchUnattested ({contract}): {detail}"
            ),
            Self::PiiInRegister { cell, rule, detail } => {
                write!(f, "FDCARE-REF-215 PiiInRegister ({cell}, rule={rule}): {detail}")
            }
            Self::InvalidInput { cell, detail } => {
                write!(f, "FDCARE-REF-248 InvalidInput ({cell}): {detail}")
            }
            Self::ConsumedUnitReused { unit, consumed_by } => write!(
                f,
                "FDCARE-REF-750 ConsumedUnitReused ({unit} already consumed by {consumed_by})"
            ),
            Self::UnauthorizedRemainsSplit { unit, detail } => {
                write!(f, "FDCARE-REF-751 UnauthorizedRemainsSplit ({unit}): {detail}")
            }
            Self::UnauthorizedCommingling { detail } => {
                write!(f, "FDCARE-REF-752 UnauthorizedCommingling: {detail}")
            }
            Self::UnitRecipientMismatch { unit, detail } => {
                write!(f, "FDCARE-REF-753 UnitRecipientMismatch ({unit}): {detail}")
            }
            Self::LineageIncomplete { detail } => {
                write!(f, "FDCARE-REF-754 LineageIncomplete: {detail}")
            }
        }
    }
}

impl std::error::Error for RegisterRefusal {}

// ============================================================================
// Structured Non-PII Decision Tracing
// ============================================================================

/// Structured decision trace record emitted by [`WorldRegisterProjection`] (ids & digests only;
/// zero PII per `INV-P10`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegisterTraceEvent {
    pub cell: RegisterCellKind,
    pub event: &'static str,
    pub payload_digest: Digest32,
    pub state_digest: Option<Digest32>,
    pub refusal_code: Option<u16>,
    pub exit_code: Option<u8>,
    pub detail: String,
}

impl RegisterTraceEvent {
    /// Render one canonical single-line JSONL record (zero PII).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(220);
        out.push_str("{\"cell\":\"");
        out.push_str(self.cell.canonical_id());
        out.push_str("\",\"event\":\"");
        push_json_escaped(&mut out, self.event);
        out.push_str("\",\"payload_digest\":\"");
        out.push_str(&self.payload_digest.to_hex());
        out.push('"');
        if let Some(sd) = self.state_digest {
            out.push_str(",\"state_digest\":\"");
            out.push_str(&sd.to_hex());
            out.push('"');
        }
        if let Some(rc) = self.refusal_code {
            out.push_str(",\"refusal_code\":");
            out.push_str(&rc.to_string());
        }
        if let Some(ec) = self.exit_code {
            out.push_str(",\"exit_code\":");
            out.push_str(&ec.to_string());
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

/// Sink for non-PII structured register decision events.
pub trait RegisterTraceSink {
    fn emit(&mut self, event: RegisterTraceEvent);
}

/// No-op trace sink.
pub struct NoopRegisterTraceSink;

impl RegisterTraceSink for NoopRegisterTraceSink {
    fn emit(&mut self, _event: RegisterTraceEvent) {}
}

/// In-memory collecting trace sink for tests and harnesses.
#[derive(Default, Clone, Debug)]
pub struct VecRegisterTraceSink {
    pub events: Vec<RegisterTraceEvent>,
}

impl RegisterTraceSink for VecRegisterTraceSink {
    fn emit(&mut self, event: RegisterTraceEvent) {
        self.events.push(event);
    }
}

// ============================================================================
// Domain Newtypes & Five Register Cell Schemas (Tag digests & IDs only!)
// ============================================================================

/// Provider-scoped case episode identifier (`(OperatorId, CaseId)` per plan §15.4).
///
/// Two distinct providers may independently use `CaseId::mint(1)` without colliding; within a
/// single provider, one decedent maps to at most one case episode.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ProviderCaseId {
    pub provider: OperatorId,
    pub case_id: CaseId,
}

impl ProviderCaseId {
    #[must_use]
    pub const fn new(provider: OperatorId, case_id: CaseId) -> Self {
        Self { provider, case_id }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.provider.encode_canonical(out);
        self.case_id.encode_canonical(out);
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), RegisterRefusal> {
        let (provider, rest) =
            OperatorId::decode_canonical(input).map_err(|e| invalid_id(RegisterCellKind::Case, e))?;
        let (case_id, rest) =
            CaseId::decode_canonical(rest).map_err(|e| invalid_id(RegisterCellKind::Case, e))?;
        Ok((Self { provider, case_id }, rest))
    }
}

impl fmt::Display for ProviderCaseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ProviderCase({}:{})",
            self.provider.as_u64(),
            self.case_id.as_u64()
        )
    }
}

/// Opaque append-only lineage event identifier (`FMT-CUSTODY-3`, §15.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LineageEventId(u64);

impl LineageEventId {
    #[must_use]
    pub const fn mint(raw: u64) -> Self {
        Self(raw)
    }

    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0.to_le_bytes());
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), RegisterRefusal> {
        let (raw, rest) = dec_u64(input, RegisterCellKind::Custody, "LineageEventId")?;
        Ok((Self(raw), rest))
    }
}

impl fmt::Display for LineageEventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LineageEventId:{}", self.0)
    }
}

/// Channel by which a case episode entered the provider (§15.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CaseChannel {
    AtNeed,
    MaturedPreneed { contract: ContractId },
    DirectBrand,
}

/// Lifecycle status recorded on a case episode (append-only status progression).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum CaseEpisodeStatus {
    Open = 0,
    DispositionScheduled = 1,
    Closed = 2,
    Disputed = 3,
}

/// Append-only events stored in `CELL-CASE` (tag digests and opaque IDs only; zero PII/date/T3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CaseEvent {
    OpenEpisode {
        provider_case: ProviderCaseId,
        site: SiteId,
        decedent: TenantDecedentKey,
        channel: CaseChannel,
        authorizing_role: RoleId,
        opened_at: DcInstant,
    },
    UpdateStatus {
        provider_case: ProviderCaseId,
        status: CaseEpisodeStatus,
        recorded_at: DcInstant,
    },
    LinkTransferReceipt {
        provider_case: ProviderCaseId,
        transfer_id: TransferId,
        receipt_digest: Digest32,
        linked_at: DcInstant,
    },
}

/// Physical form of one remains unit (`ADR-CUST-09`, §15.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum RemainsForm {
    Body = 0,
    Part = 1,
    Cremated = 2,
    Hydrolyzed = 3,
    Reduced = 4,
    ReturnedDonation = 5,
    RetainedSample = 6,
}

/// Physical custody site and bay (never GPS tracks or street addresses; §15.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CustodyLocation {
    pub site: SiteId,
    pub bay: ResourceId,
    pub refrigerated: bool,
}

/// Per-unit physical custody state (`INV-CUST-1`, §15.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CustodyState {
    NotInCustody,
    InCustody {
        holder: RoleId,
        location: CustodyLocation,
        ambient_since: Option<DcInstant>,
    },
    InTransfer {
        from_holder: RoleId,
        to_holder: RoleId,
        give_leg: CustodyLegId,
        occurrence: OccurrenceId,
        location: CustodyLocation,
        /// Lower bound of the inclusive countersignature window, from Give.at.
        given_at: DcInstant,
        countersign_by: DcInstant,
        ambient_since: Option<DcInstant>,
    },
    Interred {
        space: SpaceId,
    },
    Released {
        to_role: RoleId,
        destination_digest: Digest32,
    },
    TransferredOut {
        transfer_id: TransferId,
        receipt_digest: Digest32,
    },
    Consumed {
        by: LineageEventId,
    },
    Dispersed,
    CustodyUnknown {
        since: DcInstant,
        last_holder: RoleId,
        last_location: CustodyLocation,
        last_leg: CustodyLegId,
        investigation: DiscrepancyId,
        /// Last running holding clock; losing custody never discharges it.
        last_ambient_since: Option<DcInstant>,
    },
}

/// Discrepancy kinds recorded in `CELL-CUST` (`FMT-CUSTODY-2`, §15.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum DiscrepancyKind {
    IdentityMismatch = 0,
    UnrecordedTransfer = 1,
    UnilateralLeg = 2,
    ClockBreach = 3,
    StorageExcursion = 4,
    RecipientMismatch = 5,
    RestoreGap = 6,
}

/// One child unit specification inside a `SplitUnit` lineage event (`INV-CUST-10`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SplitChildSpec {
    pub unit: RemainsUnitId,
    pub tag: TagDigest,
    pub destination_digest: Digest32,
}

/// One output unit specification inside a `TransformUnit` lineage event (`INV-CUST-9`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TransformOutputSpec {
    pub unit: RemainsUnitId,
    pub form: RemainsForm,
    pub tag: TagDigest,
    /// Omission preserves any destination already bound to a process input.
    pub destination_digest: Option<Digest32>,
}

/// Append-only events stored in `CELL-CUST` (tag digests and opaque IDs only; no `ActRecord`
/// constructor here — `act_ref` carries an opaque digest reference to a performed act).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CustodyEvent {
    RegisterCoolerCapacity {
        site: SiteId,
        rated_bays: u32,
        at: DcInstant,
    },
    IntakeUnit {
        event_id: LineageEventId,
        unit: RemainsUnitId,
        provider_case: ProviderCaseId,
        decedent: TenantDecedentKey,
        form: RemainsForm,
        tag: TagDigest,
        location: CustodyLocation,
        holder: RoleId,
        destination_digest: Option<Digest32>,
        stage1_act_ref: Digest32,
        at: DcInstant,
    },
    ReturnUnit {
        event_id: LineageEventId,
        unit: RemainsUnitId,
        provider_case: ProviderCaseId,
        decedent: TenantDecedentKey,
        form: RemainsForm,
        tag: TagDigest,
        location: CustodyLocation,
        holder: RoleId,
        transfer_receipt_digest: Digest32,
        at: DcInstant,
    },
    SplitUnit {
        event_id: LineageEventId,
        parent: RemainsUnitId,
        children: Vec<SplitChildSpec>,
        act_ref: Digest32,
        at: DcInstant,
    },
    TransformUnit {
        event_id: LineageEventId,
        process_id: u64,
        inputs: Vec<RemainsUnitId>,
        outputs: Vec<TransformOutputSpec>,
        act_ref: Digest32,
        at: DcInstant,
    },
    ReuniteUnits {
        event_id: LineageEventId,
        inputs: Vec<RemainsUnitId>,
        output: RemainsUnitId,
        output_tag: TagDigest,
        act_ref: Digest32,
        at: DcInstant,
    },
    RecordLineageEdge {
        event_id: LineageEventId,
        parent: RemainsUnitId,
        child: RemainsUnitId,
        act_ref: Digest32,
        at: DcInstant,
    },
    ChangeContainer {
        event_id: LineageEventId,
        unit: RemainsUnitId,
        from_container: Option<u64>,
        to_container: u64,
        expected_tag: TagDigest,
        new_tag: TagDigest,
        act_ref: Digest32,
        at: DcInstant,
    },
    RecordGiveLeg {
        leg_id: CustodyLegId,
        occurrence: OccurrenceId,
        unit: RemainsUnitId,
        from_holder: RoleId,
        to_holder: RoleId,
        tag: TagDigest,
        from_location: CustodyLocation,
        countersign_by: DcInstant,
        at: DcInstant,
    },
    RecordReceiveLeg {
        leg_id: CustodyLegId,
        occurrence: OccurrenceId,
        unit: RemainsUnitId,
        receiver_holder: RoleId,
        tag: TagDigest,
        to_location: CustodyLocation,
        at: DcInstant,
    },
    MoveStorage {
        unit: RemainsUnitId,
        holder: RoleId,
        tag: TagDigest,
        to_location: CustodyLocation,
        holding_limit_hours: u32,
        at: DcInstant,
    },
    RecordStage2Identity {
        unit: RemainsUnitId,
        tag: TagDigest,
        act_ref: Digest32,
        at: DcInstant,
    },
    OpenObjection {
        objection_id: ObjectionId,
        provider_case: ProviderCaseId,
        at: DcInstant,
    },
    ResolveObjection {
        objection_id: ObjectionId,
        provider_case: ProviderCaseId,
        act_ref: Digest32,
        at: DcInstant,
    },
    OpenDiscrepancy {
        discrepancy_id: DiscrepancyId,
        kind: DiscrepancyKind,
        unit: RemainsUnitId,
        at: DcInstant,
    },
    CloseDiscrepancy {
        discrepancy_id: DiscrepancyId,
        unit: RemainsUnitId,
        restored_holder: Option<RoleId>,
        restored_location: Option<CustodyLocation>,
        act_ref: Digest32,
        at: DcInstant,
    },
    MarkTransferExpired {
        unit: RemainsUnitId,
        discrepancy_id: DiscrepancyId,
        at: DcInstant,
    },
    ReleaseToDisposition {
        unit: RemainsUnitId,
        tag: TagDigest,
        to_role: RoleId,
        destination_digest: Digest32,
        holding_limit_hours: u32,
        release_act_ref: Digest32,
        at: DcInstant,
    },
    InterUnit {
        unit: RemainsUnitId,
        space: SpaceId,
        tag: TagDigest,
        holding_limit_hours: u32,
        release_act_ref: Digest32,
        at: DcInstant,
    },
    /// Observation never mutates `CustodyState` (`ADR-CUST-01`, `INV-CUST-3`).
    RecordObservation {
        unit: RemainsUnitId,
        observed_tag: TagDigest,
        observed_location: CustodyLocation,
        reading_digest: Digest32,
        at: DcInstant,
    },
    /// Authorization never mutates `CustodyState` (`ADR-CUST-01`, `INV-CUST-3`).
    RecordAuthorization {
        provider_case: ProviderCaseId,
        unit: RemainsUnitId,
        scope_digest: Digest32,
        at: DcInstant,
    },
}

/// Append-only events stored in `CELL-SPACE` (§18; consumed by BD-106).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SpaceEvent {
    DevelopSpace {
        space: SpaceId,
        capacity: u8,
        project_id: u64,
        at: DcInstant,
    },
    DesignateSaleable {
        space: SpaceId,
        act_ref: Digest32,
        at: DcInstant,
    },
    IssueRight {
        right: RightId,
        space: SpaceId,
        holder: TenantPartyKey,
        contract: Option<ContractId>,
        slots: u8,
        act_ref: Digest32,
        at: DcInstant,
    },
    RecordInterment {
        right: RightId,
        space: SpaceId,
        provider_case: ProviderCaseId,
        unit: RemainsUnitId,
        slot_index: u8,
        stage2_tag: TagDigest,
        release_act_ref: Digest32,
        at: DcInstant,
    },
    ImpairSpace {
        space: SpaceId,
        evidence_digest: Digest32,
        at: DcInstant,
    },
    RestoreSpace {
        space: SpaceId,
        work_id: u64,
        evidence_digest: Digest32,
        at: DcInstant,
    },
    CancelRight {
        right: RightId,
        act_ref: Digest32,
        at: DcInstant,
    },
}

impl SpaceEvent {
    fn effective_at(&self) -> DcInstant {
        match self {
            Self::DevelopSpace { at, .. }
            | Self::DesignateSaleable { at, .. }
            | Self::IssueRight { at, .. }
            | Self::RecordInterment { at, .. }
            | Self::ImpairSpace { at, .. }
            | Self::RestoreSpace { at, .. }
            | Self::CancelRight { at, .. } => *at,
        }
    }
}

/// Contract lifecycle status stored in `CELL-CONTRACT` (§19.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum ContractStatusTag {
    Open = 0,
    PaidUp = 1,
    Cancelled = 2,
    Defaulted = 3,
    Dormant = 4,
    Transferred = 5,
    Matured = 6,
    Fulfilled = 7,
}

impl ContractStatusTag {
    fn terminal(self) -> bool {
        matches!(self, Self::Cancelled | Self::Transferred | Self::Fulfilled)
    }

    // The local obligation ends on transfer. A successor must have its own
    // binding. Funding changes never settle or revive the service obligation.
    fn permits_update(self, next: Self) -> bool {
        use ContractStatusTag::{
            Cancelled, Defaulted, Dormant, Fulfilled, Matured, Open, PaidUp, Transferred,
        };
        match self {
            Open => matches!(next, PaidUp | Defaulted | Dormant | Cancelled | Transferred),
            PaidUp => matches!(next, Dormant | Cancelled | Transferred),
            Defaulted => matches!(next, Open | PaidUp | Dormant | Cancelled | Transferred),
            Dormant => matches!(next, Open | PaidUp | Defaulted | Cancelled | Transferred),
            Matured => next == Fulfilled,
            Cancelled | Transferred | Fulfilled => false,
        }
    }
}

/// A completed match observed in a synthetic Sim input. This is neither an
/// agent action nor a constructor for a licensed act. M1 must resolve the
/// performed act and its supporting evidence through the sealer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SimMaturityEvidence {
    pub contract: ContractId,
    pub beneficiary: TenantPartyKey,
    pub provider_case: ProviderCaseId,
    pub decedent: TenantDecedentKey,
    pub occurrence: OccurrenceId,
    pub evidence_ref: Digest32,
    pub act_ref: Digest32,
    pub performed_at: DcInstant,
}

/// Append-only events stored in `CELL-CONTRACT` (§19; consumed by BD-109).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ContractEvent {
    ExecuteContract {
        contract: ContractId,
        operator: OperatorId,
        purchaser: TenantPartyKey,
        beneficiary: TenantPartyKey,
        edition: EditionId,
        price_list: PriceListDigest,
        contract_total: PositiveMoney,
        cohort: CohortKey,
        act_ref: Digest32,
        at: DcInstant,
    },
    RecordPayment {
        contract: ContractId,
        payment_id: u64,
        amount: PositiveMoney,
        deposit_due_at: DcInstant,
        at: DcInstant,
    },
    RecordMaturityMatch {
        contract: ContractId,
        provider_case: ProviderCaseId,
        decedent: TenantDecedentKey,
        occurrence: OccurrenceId,
        attested_act_ref: Option<Digest32>,
        at: DcInstant,
    },
    UpdateStatus {
        contract: ContractId,
        status: ContractStatusTag,
        act_ref: Digest32,
        at: DcInstant,
    },
    /// Retain an observed Sim input before applying its specific match.
    ObserveSimMaturity(SimMaturityEvidence),
}

/// Trust classification stored in `CELL-TRUST` (§20.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum TrustKindTag {
    PreneedFuneral = 0,
    PreneedCemeteryMerchServices = 1,
    PerpetualCare = 2,
    PreConstruction = 3,
}

/// Append-only events stored in `CELL-TRUST` (§20).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TrustEvent {
    EstablishTrust {
        trust: TrustId,
        kind: TrustKindTag,
        site: SiteId,
        edition: EditionId,
        trustee_role: RoleId,
        currency: FaUnitRef,
        at: DcInstant,
    },
    RecordDeposit {
        trust: TrustId,
        source_contract: Option<ContractId>,
        source_right: Option<RightId>,
        amount: PositiveMoney,
        edition: EditionId,
        computed_digest: Digest32,
        at: DcInstant,
    },
    RecordIncomeOrGain {
        trust: TrustId,
        signed_amount: Money,
        flow_source_digest: Digest32,
        at: DcInstant,
    },
    RecordWithdrawal {
        trust: TrustId,
        amount: PositiveMoney,
        act_ref: Digest32,
        at: DcInstant,
    },
    RecordDistribution {
        trust: TrustId,
        amount: PositiveMoney,
        act_ref: Digest32,
        at: DcInstant,
    },
    RecordRefund {
        trust: TrustId,
        contract: ContractId,
        amount: PositiveMoney,
        act_ref: Digest32,
        at: DcInstant,
    },
}

/// Unified typed payload wrapper across all five BD-049 register cells.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RegisterPayload {
    Custody(CustodyEvent),
    Case(CaseEvent),
    Space(SpaceEvent),
    Contract(ContractEvent),
    Trust(TrustEvent),
}

impl RegisterPayload {
    #[must_use]
    pub const fn cell_kind(&self) -> RegisterCellKind {
        match self {
            Self::Custody(_) => RegisterCellKind::Custody,
            Self::Case(_) => RegisterCellKind::Case,
            Self::Space(_) => RegisterCellKind::Space,
            Self::Contract(_) => RegisterCellKind::Contract,
            Self::Trust(_) => RegisterCellKind::Trust,
        }
    }

    /// Encode this register event into deterministic little-endian `FMT-REG-CELL-1` bytes.
    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(128);
        out.extend_from_slice(&REGISTER_CELL_MAGIC);
        out.extend_from_slice(&REGISTER_CELL_VERSION.to_le_bytes());
        out.push(self.cell_kind().tag());
        match self {
            Self::Custody(ev) => encode_custody_event(ev, &mut out),
            Self::Case(ev) => encode_case_event(ev, &mut out),
            Self::Space(ev) => encode_space_event(ev, &mut out),
            Self::Contract(ev) => encode_contract_event(ev, &mut out),
            Self::Trust(ev) => encode_trust_event(ev, &mut out),
        }
        out
    }

    /// Decode canonical `FMT-REG-CELL-1` bytes, verifying magic, version, cell tag, and zero trailing bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, RegisterRefusal> {
        if input.len() < 7 {
            return Err(RegisterRefusal::InvalidInput {
                cell: RegisterCellKind::Custody,
                detail: "truncated FMT-REG-CELL-1 header".to_owned(),
            });
        }
        if input[..4] != REGISTER_CELL_MAGIC {
            return Err(RegisterRefusal::InvalidInput {
                cell: RegisterCellKind::Custody,
                detail: "invalid FMT-REG-CELL-1 magic bytes".to_owned(),
            });
        }
        let version = u16::from_le_bytes([input[4], input[5]]);
        if version != REGISTER_CELL_VERSION {
            return Err(RegisterRefusal::InvalidInput {
                cell: RegisterCellKind::Custody,
                detail: format!("unsupported FMT-REG-CELL-1 version {version}"),
            });
        }
        let cell = RegisterCellKind::from_tag(input[6])?;
        let body = &input[7..];
        let (payload, rest) = match cell {
            RegisterCellKind::Custody => {
                let (ev, rest) = decode_custody_event(body)?;
                (Self::Custody(ev), rest)
            }
            RegisterCellKind::Case => {
                let (ev, rest) = decode_case_event(body)?;
                (Self::Case(ev), rest)
            }
            RegisterCellKind::Space => {
                let (ev, rest) = decode_space_event(body)?;
                (Self::Space(ev), rest)
            }
            RegisterCellKind::Contract => {
                // Preserve 215 ahead of the narrower cohort refusal, including direct decodes.
                audit_payload_bytes_for_pii(cell, input)?;
                let (ev, rest) = decode_contract_event(body)?;
                (Self::Contract(ev), rest)
            }
            RegisterCellKind::Trust => {
                let (ev, rest) = decode_trust_event(body)?;
                (Self::Trust(ev), rest)
            }
        };
        if !rest.is_empty() {
            return Err(RegisterRefusal::InvalidInput {
                cell,
                detail: format!("{} trailing byte(s) after FMT-REG-CELL-1 payload", rest.len()),
            });
        }
        Ok(payload)
    }

    /// Domain-separated BLAKE3 digest of this canonical payload.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        payload_bytes_digest(&self.to_canonical_bytes())
    }
}

/// Domain-separated BLAKE3 digest of raw `FMT-REG-CELL-1` payload bytes.
#[must_use]
pub fn payload_bytes_digest(bytes: &[u8]) -> Digest32 {
    let mut h = Blake3::new();
    h.update(REGISTER_PAYLOAD_DIGEST_DOMAIN);
    h.update(bytes);
    Digest32::from_bytes(h.finalize().0)
}

// ============================================================================
// Schema Audit: No Decedent Name, Calendar Date, or T3 Field (`INV-P10`)
// ============================================================================

/// Data sensitivity classification for every register cell field.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FieldSensitivity {
    OpaqueId,
    CryptographicDigest,
    PseudonymousKey,
    QuantifiedMoneyOrCount,
    MonotonicInstant,
    RoleOrEnumTag,
    ForbiddenPersonalName,
    ForbiddenCalendarDate,
    ForbiddenT3Excluded,
    ForbiddenDirectPii,
}

/// One field entry inside a [`RegisterSchemaSpec`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FieldDescriptor {
    pub name: String,
    pub type_name: String,
    pub sensitivity: FieldSensitivity,
}

impl FieldDescriptor {
    #[must_use]
    pub fn new(name: &str, type_name: &str, sensitivity: FieldSensitivity) -> Self {
        Self {
            name: name.to_owned(),
            type_name: type_name.to_owned(),
            sensitivity,
        }
    }
}

/// Complete schema specification of one register cell audited for zero name/date/T3 fields.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegisterSchemaSpec {
    pub cell: RegisterCellKind,
    pub schema_name: String,
    pub fields: Vec<FieldDescriptor>,
}

/// Auditable receipt emitted when [`audit_register_schemas`] passes all five register cells.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SchemaAuditReceipt {
    pub cells_audited: usize,
    pub fields_audited: usize,
    pub schema_digest: Digest32,
}

/// Return the canonical schema descriptors for all five BD-049 register cells.
#[must_use]
pub fn canonical_register_schemas() -> Vec<RegisterSchemaSpec> {
    vec![
        RegisterSchemaSpec {
            cell: RegisterCellKind::Case,
            schema_name: "fdcare.register.case/1".to_owned(),
            fields: vec![
                FieldDescriptor::new("provider_case", "ProviderCaseId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("site", "SiteId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("decedent", "TenantDecedentKey", FieldSensitivity::PseudonymousKey),
                FieldDescriptor::new("channel", "CaseChannel", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("authorizing_role", "RoleId", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("opened_at", "DcInstant", FieldSensitivity::MonotonicInstant),
                FieldDescriptor::new("status", "CaseEpisodeStatus", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("transfer_id", "TransferId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("receipt_digest", "Digest32", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("recorded_at", "DcInstant", FieldSensitivity::MonotonicInstant),
            ],
        },
        RegisterSchemaSpec {
            cell: RegisterCellKind::Custody,
            schema_name: "fdcare.register.custody/1".to_owned(),
            fields: vec![
                FieldDescriptor::new("event_id", "LineageEventId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("unit", "RemainsUnitId", FieldSensitivity::PseudonymousKey),
                FieldDescriptor::new("provider_case", "ProviderCaseId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("decedent", "TenantDecedentKey", FieldSensitivity::PseudonymousKey),
                FieldDescriptor::new("form", "RemainsForm", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("tag", "TagDigest", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("location", "CustodyLocation", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("holder", "RoleId", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("leg_id", "CustodyLegId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("occurrence", "OccurrenceId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("destination_digest", "Option<Digest32>", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("objection_id", "ObjectionId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("discrepancy_id", "DiscrepancyId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("act_ref", "Digest32", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("holding_limit_hours", "u32", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("rated_bays", "u32", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("countersign_by", "DcInstant", FieldSensitivity::MonotonicInstant),
                FieldDescriptor::new("at", "DcInstant", FieldSensitivity::MonotonicInstant),
            ],
        },
        RegisterSchemaSpec {
            cell: RegisterCellKind::Space,
            schema_name: "fdcare.register.space/1".to_owned(),
            fields: vec![
                FieldDescriptor::new("space", "SpaceId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("right", "RightId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("holder", "TenantPartyKey", FieldSensitivity::PseudonymousKey),
                FieldDescriptor::new("contract", "Option<ContractId>", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("provider_case", "ProviderCaseId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("unit", "RemainsUnitId", FieldSensitivity::PseudonymousKey),
                FieldDescriptor::new("capacity", "u8", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("slots", "u8", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("slot_index", "u8", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("stage2_tag", "TagDigest", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("project_id", "u64", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("work_id", "u64", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("evidence_digest", "Digest32", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("act_ref", "Digest32", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("at", "DcInstant", FieldSensitivity::MonotonicInstant),
            ],
        },
        RegisterSchemaSpec {
            cell: RegisterCellKind::Contract,
            schema_name: "fdcare.register.contract/1".to_owned(),
            fields: vec![
                FieldDescriptor::new("contract", "ContractId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("operator", "OperatorId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("purchaser", "TenantPartyKey", FieldSensitivity::PseudonymousKey),
                FieldDescriptor::new("beneficiary", "TenantPartyKey", FieldSensitivity::PseudonymousKey),
                FieldDescriptor::new("edition", "EditionId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("price_list", "PriceListDigest", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("contract_total", "PositiveMoney", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("cohort", "CohortKey", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("payment_id", "u64", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("amount", "PositiveMoney", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("provider_case", "ProviderCaseId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("decedent", "TenantDecedentKey", FieldSensitivity::PseudonymousKey),
                FieldDescriptor::new("occurrence", "OccurrenceId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("status", "ContractStatusTag", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("act_ref", "Digest32", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new(
                    "evidence_ref",
                    "Digest32",
                    FieldSensitivity::CryptographicDigest,
                ),
                FieldDescriptor::new(
                    "performed_at",
                    "DcInstant",
                    FieldSensitivity::MonotonicInstant,
                ),
                FieldDescriptor::new("deposit_due_at", "DcInstant", FieldSensitivity::MonotonicInstant),
                FieldDescriptor::new("at", "DcInstant", FieldSensitivity::MonotonicInstant),
            ],
        },
        RegisterSchemaSpec {
            cell: RegisterCellKind::Trust,
            schema_name: "fdcare.register.trust/1".to_owned(),
            fields: vec![
                FieldDescriptor::new("trust", "TrustId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("kind", "TrustKindTag", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("site", "SiteId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("edition", "EditionId", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("trustee_role", "RoleId", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("currency", "FaUnitRef", FieldSensitivity::RoleOrEnumTag),
                FieldDescriptor::new("source_contract", "Option<ContractId>", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("source_right", "Option<RightId>", FieldSensitivity::OpaqueId),
                FieldDescriptor::new("amount", "PositiveMoney", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("signed_amount", "Money", FieldSensitivity::QuantifiedMoneyOrCount),
                FieldDescriptor::new("computed_digest", "Digest32", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("flow_source_digest", "Digest32", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("act_ref", "Digest32", FieldSensitivity::CryptographicDigest),
                FieldDescriptor::new("at", "DcInstant", FieldSensitivity::MonotonicInstant),
            ],
        },
    ]
}

const FORBIDDEN_FIELD_TOKENS: &[(&str, &str)] = &[
    ("name", "forbidden_name_field"),
    ("first_name", "forbidden_name_field"),
    ("last_name", "forbidden_name_field"),
    ("full_name", "forbidden_name_field"),
    ("surname", "forbidden_name_field"),
    ("given_name", "forbidden_name_field"),
    ("dob", "forbidden_calendar_date_field"),
    ("birth", "forbidden_calendar_date_field"),
    ("date", "forbidden_calendar_date_field"),
    ("dod", "forbidden_calendar_date_field"),
    ("address", "forbidden_direct_pii_field"),
    ("street", "forbidden_direct_pii_field"),
    ("ssn", "forbidden_direct_pii_field"),
    ("sin", "forbidden_direct_pii_field"),
    ("email", "forbidden_direct_pii_field"),
    ("phone", "forbidden_direct_pii_field"),
    ("raw_tag", "forbidden_raw_tag_text"),
    ("t3", "forbidden_t3_excluded_field"),
    ("tier3", "forbidden_t3_excluded_field"),
    ("osm_id", "forbidden_odbl_id_field"),
];

const FORBIDDEN_TYPE_PATTERNS: &[(&str, &str)] = &[
    ("CivilDate", "forbidden_calendar_date_type"),
    ("NaiveDate", "forbidden_calendar_date_type"),
    ("DateTime", "forbidden_calendar_date_type"),
    ("PersonalName", "forbidden_name_type"),
    ("Address", "forbidden_direct_pii_type"),
    ("T3", "forbidden_t3_excluded_type"),
    ("Tier3", "forbidden_t3_excluded_type"),
    ("String", "forbidden_unbounded_free_text_type"),
    ("ActRecord", "forbidden_act_record_in_registers"),
];

/// Audit register schemas ensuring no cell carries a name, calendar date, free text, `ActRecord`,
/// or T3 field (`INV-P10`, `INV-ID-1`, `INV-ID-3`, BD-049 acceptance item 8).
pub fn audit_register_schemas(
    specs: &[RegisterSchemaSpec],
) -> Result<SchemaAuditReceipt, RegisterRefusal> {
    let mut seen_cells = BTreeSet::new();
    let mut fields_audited = 0usize;
    let mut h = Blake3::new();
    h.update(SCHEMA_AUDIT_DIGEST_DOMAIN);

    for spec in specs {
        seen_cells.insert(spec.cell);
        h.update(&[spec.cell.tag()]);
        h.update(spec.schema_name.as_bytes());
        h.update(&[0u8]);

        for field in &spec.fields {
            fields_audited += 1;

            match field.sensitivity {
                FieldSensitivity::ForbiddenPersonalName => {
                    return Err(RegisterRefusal::PiiInRegister {
                        cell: spec.cell,
                        rule: "sensitivity:ForbiddenPersonalName".to_owned(),
                        detail: format!("field '{}' carries personal name sensitivity", field.name),
                    });
                }
                FieldSensitivity::ForbiddenCalendarDate => {
                    return Err(RegisterRefusal::PiiInRegister {
                        cell: spec.cell,
                        rule: "sensitivity:ForbiddenCalendarDate".to_owned(),
                        detail: format!("field '{}' carries calendar date sensitivity", field.name),
                    });
                }
                FieldSensitivity::ForbiddenT3Excluded => {
                    return Err(RegisterRefusal::PiiInRegister {
                        cell: spec.cell,
                        rule: "sensitivity:ForbiddenT3Excluded".to_owned(),
                        detail: format!("field '{}' carries T3-excluded sensitivity", field.name),
                    });
                }
                FieldSensitivity::ForbiddenDirectPii => {
                    return Err(RegisterRefusal::PiiInRegister {
                        cell: spec.cell,
                        rule: "sensitivity:ForbiddenDirectPii".to_owned(),
                        detail: format!("field '{}' carries direct PII sensitivity", field.name),
                    });
                }
                _ => {}
            }

            let lower_name = field.name.to_ascii_lowercase();
            let tokens: Vec<&str> = lower_name
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|t| !t.is_empty())
                .collect();
            for &(needle, rule) in FORBIDDEN_FIELD_TOKENS {
                let matched = if needle.contains('_') {
                    lower_name.contains(needle)
                } else {
                    tokens.contains(&needle)
                };
                if matched {
                    return Err(RegisterRefusal::PiiInRegister {
                        cell: spec.cell,
                        rule: rule.to_owned(),
                        detail: format!(
                            "schema '{}' field '{}' matched forbidden token '{needle}'",
                            spec.schema_name, field.name
                        ),
                    });
                }
            }

            for &(bad_type, rule) in FORBIDDEN_TYPE_PATTERNS {
                if field.type_name == bad_type
                    || field.type_name.starts_with(&format!("{bad_type}<"))
                    || field.type_name.contains(&format!("<{bad_type}>"))
                    || (bad_type == "T3" && field.type_name.starts_with("T3"))
                {
                    return Err(RegisterRefusal::PiiInRegister {
                        cell: spec.cell,
                        rule: rule.to_owned(),
                        detail: format!(
                            "schema '{}' field '{}' uses forbidden type '{}'",
                            spec.schema_name, field.name, field.type_name
                        ),
                    });
                }
            }

            h.update(field.name.as_bytes());
            h.update(&[0x1F]);
            h.update(field.type_name.as_bytes());
            h.update(&[0x1E]);
        }
    }

    for required in RegisterCellKind::ALL_FIVE {
        if !seen_cells.contains(&required) {
            return Err(RegisterRefusal::InvalidInput {
                cell: required,
                detail: format!("schema audit missing required register cell {required}"),
            });
        }
    }

    Ok(SchemaAuditReceipt {
        cells_audited: seen_cells.len(),
        fields_audited,
        schema_digest: Digest32::from_bytes(h.finalize().0),
    })
}

/// Defense-in-depth byte audit on encoded register payloads for forbidden PII/date/T3 markers.
pub fn audit_payload_bytes_for_pii(
    cell: RegisterCellKind,
    bytes: &[u8],
) -> Result<(), RegisterRefusal> {
    const BYTE_MARKERS: &[(&[u8], &str)] = &[
        (b"decedent_name", "payload_marker:decedent_name"),
        (b"full_name", "payload_marker:full_name"),
        (b"birth_date", "payload_marker:birth_date"),
        (b"date_of_birth", "payload_marker:date_of_birth"),
        (b"street_address", "payload_marker:street_address"),
        (b"t3_excluded", "payload_marker:t3_excluded"),
        (b"tier3_", "payload_marker:tier3"),
    ];
    for &(needle, rule) in BYTE_MARKERS {
        if contains_ascii_icase(bytes, needle) {
            return Err(RegisterRefusal::PiiInRegister {
                cell,
                rule: rule.to_owned(),
                detail: format!("encoded register payload triggered {rule}"),
            });
        }
    }
    Ok(())
}

fn invalid_cohort(contract: ContractId) -> RegisterRefusal {
    RegisterRefusal::CohortKeyPiiField {
        contract,
        detail: "use the registered aggregate age band, optional sex and product vintage only"
            .to_owned(),
    }
}

// M0's two existing series use different decade boundaries. Compare the complete ASCII
// spelling, including fixed separators. Neither the opaque slug codec nor an absence of
// familiar PII markers grants permission to add a dimension (INV-PN-5).
fn validate_cohort_key_no_pii(
    contract: ContractId,
    cohort: &CohortKey,
) -> Result<(), RegisterRefusal> {
    fn vintage(year: &str) -> bool {
        matches!(
            year.as_bytes(),
            [b'1'..=b'9', b'0'..=b'9', b'0'..=b'9', b'0'..=b'9']
        )
    }
    fn decade(low: &str, high: &str, start: u8) -> bool {
        let two_digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
        two_digits(low)
            && two_digits(high)
            && low.as_bytes()[1] == start
            && low
                .parse::<u8>()
                .is_ok_and(|n| high.parse::<u8>() == Ok(n + 9))
    }

    let mut fields = cohort.as_str().split('-');
    let permitted = match (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    ) {
        (Some(period), Some(band), Some("F" | "M"), Some("TRUST"), None) => {
            period.split_once('Q').is_some_and(|(year, quarter)| {
                vintage(year) && matches!(quarter, "1" | "2" | "3" | "4")
            }) && band
                .split_once('_')
                .is_some_and(|(low, high)| decade(low, high, b'5'))
        }
        (Some("age"), Some(low), Some(high), Some(period), Some("preneed")) => {
            fields.next().is_none()
                && period.strip_prefix('v').is_some_and(vintage)
                && decade(low, high, b'0')
        }
        _ => false,
    };
    if permitted {
        Ok(())
    } else {
        Err(invalid_cohort(contract))
    }
}

// ============================================================================
// Pure Deterministic Projection State across All Five Register Cells
// ============================================================================

/// Projected state of one case episode (`CELL-CASE`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedCaseEpisode {
    pub provider_case: ProviderCaseId,
    pub site: SiteId,
    pub decedent: TenantDecedentKey,
    pub channel: CaseChannel,
    pub authorizing_role: RoleId,
    pub opened_at: DcInstant,
    pub status: CaseEpisodeStatus,
    // Retain the committed order at equal instants. A later reopening must
    // not make evidence from a disputed interval eligible for settlement.
    status_history: Vec<(DcInstant, CaseEpisodeStatus)>,
    pub linked_transfers: Vec<(TransferId, Digest32)>,
}

impl ProjectedCaseEpisode {
    fn disputed_at(&self, at: DcInstant) -> bool {
        let end = self.status_history.partition_point(|(t, _)| *t <= at);
        self.status_history[..end]
            .last()
            .is_some_and(|(_, status)| *status == CaseEpisodeStatus::Disputed)
    }
}

/// First observed breach of the provisional Sim holding limit. A performed
/// custody recovery is evidence of location, never clearance of this history.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HoldingBreach {
    pub started_at: DcInstant,
    pub due_at: DcInstant,
    pub observed_at: DcInstant,
    pub limit_hours: u32,
}

impl HoldingBreach {
    pub(crate) fn deadline(start: DcInstant, hours: u32) -> Result<DcInstant, RegisterRefusal> {
        i64::from(hours)
            .checked_mul(crate::custody::MICROS_PER_HOUR)
            .and_then(|duration| start.as_micros().checked_add(duration))
            .map(DcInstant::from_micros)
            .ok_or_else(|| RegisterRefusal::CustodyConservation {
                cell: RegisterCellKind::Custody,
                detail: "holding clock deadline outside representable time".to_owned(),
            })
    }

    pub(crate) fn assess(
        started_at: DcInstant,
        at: DcInstant,
        hours: u32,
    ) -> Result<Option<Self>, RegisterRefusal> {
        let limit_hours = hours.min(DEFAULT_HOLDING_CLOCK_LIMIT_HOURS);
        let due_at = Self::deadline(started_at, limit_hours)?;
        Ok((at > due_at).then_some(Self {
            started_at,
            due_at,
            observed_at: at,
            limit_hours,
        }))
    }

    pub(crate) fn elapsed_hours(self) -> u64 {
        self.observed_at
            .as_micros()
            .abs_diff(self.started_at.as_micros())
            .div_ceil(crate::custody::MICROS_PER_HOUR as u64)
    }
}

/// A reader can contradict a token before anyone assigns a discrepancy ID.
/// Keep the whole interval so a later act cannot be backdated into the gap.
#[derive(Clone, PartialEq, Eq, Debug)]
struct TagConflict {
    first: DcInstant,
    last: DcInstant,
    cleared_by: Option<(DcInstant, Digest32)>,
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct TagHistory {
    /// Prior bindings in physical order, each ending at the given instant.
    retired: Vec<(DcInstant, TagDigest)>,
    /// Matching reads still subject to a late report of a container change.
    current_reads: BTreeSet<DcInstant>,
    /// First witness at each instant, including those on earlier containers.
    scans: BTreeMap<DcInstant, Digest32>,
    conflicts: Vec<TagConflict>,
}

impl TagHistory {
    fn conflict(&mut self, first: DcInstant, last: DcInstant) {
        if let Some(open) = self.conflicts.last_mut().filter(|c| c.cleared_by.is_none()) {
            open.first = open.first.min(first);
            open.last = open.last.max(last);
        } else {
            self.conflicts.push(TagConflict {
                first,
                last,
                cleared_by: None,
            });
        }
    }

    fn observe(&mut self, current: TagDigest, observed: TagDigest, at: DcInstant) {
        let index = self.retired.partition_point(|(end, _)| *end <= at);
        let expected = self.retired.get(index).map_or(current, |&(_, tag)| tag);
        if expected != observed {
            self.conflict(at, at);
        } else if index == self.retired.len() {
            self.current_reads.insert(at);
        }
    }

    fn replace(&mut self, old: TagDigest, new: TagDigest, at: DcInstant) {
        // At a tie the read already in the log preceded the replacement.
        self.retired.push((at, old));
        self.current_reads.retain(|read| *read > at);
        if old != new {
            if let (Some(&first), Some(&last)) =
                (self.current_reads.first(), self.current_reads.last())
            {
                self.conflict(first, last);
            }
            self.current_reads.clear();
        }
    }

    fn verify(&mut self, at: DcInstant, act: Digest32) {
        // An older scan remains admissible evidence of its own instant. It
        // cannot resolve a later reading, even if it was appended afterwards.
        if let Some((current, earlier)) = self.conflicts.split_last_mut()
            && current.cleared_by.is_none()
            && at >= current.last
            && !self.scans.values().any(|&prior| prior == act)
            && !earlier
                .iter()
                .any(|c| c.cleared_by.is_some_and(|(_, prior)| prior == act))
        {
            current.cleared_by = Some((at, act));
        }
        self.scans.entry(at).or_insert(act);
    }

    fn blocks_at(&self, at: DcInstant) -> bool {
        self.conflicts.iter().any(|c| {
            c.cleared_by
                .is_none_or(|(end, _)| c.first <= at && at < end)
        })
    }
}

/// Projected state of one physical remains unit (`CELL-CUST`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedRemainsUnit {
    pub unit: RemainsUnitId,
    pub provider_case: ProviderCaseId,
    pub decedent: TenantDecedentKey,
    pub form: RemainsForm,
    pub tag: TagDigest,
    pub origin_event: LineageEventId,
    /// When this unit entered the register by intake, return or derivation.
    /// Independent of any ambient exposure inherited from its inputs.
    pub origin_at: DcInstant,
    /// Effective time of the current physical custody state, in event time.
    /// Separate from a scan, the record time and any inherited holding clock.
    pub custody_since: DcInstant,
    /// The first missed Sim deadline remains blocking even after cold recovery.
    pub holding_breach: Option<HoldingBreach>,
    pub container_id: Option<u64>,
    pub destination_digest: Option<Digest32>,
    /// Current-container scan indicator for reads. Disposition also checks its time.
    pub stage2_verified: bool,
    container_changed_at: Option<DcInstant>,
    /// Earliest qualifying scan for this container and its opaque act reference.
    stage2_evidence: Option<(DcInstant, Digest32)>,
    /// Decision evidence reconstructed from the log, outside frozen v1–v6 summaries.
    tag_history: TagHistory,
    pub custody: CustodyState,
    pub observation_count: u64,
    pub observation_mismatches: u64,
    pub authorization_count: u64,
}

impl ProjectedRemainsUnit {
    /// An observed token conflict still needs a new stage-2 match (§27.8).
    /// A separately recorded identity discrepancy has its own closure.
    #[must_use]
    pub fn requires_tag_recheck(&self) -> bool {
        self.tag_history
            .conflicts
            .last()
            .is_some_and(|c| c.cleared_by.is_none())
    }

    fn breach_at(
        &self,
        at: DcInstant,
        hours: u32,
    ) -> Result<Option<HoldingBreach>, RegisterRefusal> {
        if let Some(breach) = self.holding_breach {
            return Ok(Some(breach));
        }
        let started = match self.custody {
            CustodyState::InCustody { ambient_since, .. }
            | CustodyState::InTransfer { ambient_since, .. } => ambient_since,
            CustodyState::CustodyUnknown {
                last_ambient_since, ..
            } => last_ambient_since,
            _ => None,
        };
        let Some(started_at) = started else {
            return Ok(None);
        };
        HoldingBreach::assess(started_at, at, hours)
    }

    fn require_timely(&self, at: DcInstant, hours: u32) -> Result<(), RegisterRefusal> {
        if let Some(breach) = self.breach_at(at, hours)? {
            return Err(RegisterRefusal::HoldingClockExceeded {
                unit: self.unit,
                elapsed_hours: breach.elapsed_hours(),
                limit_hours: breach.limit_hours,
                detail: format!(
                    "missed Sim holding deadline at {} us, observed at {} us on {}",
                    breach.due_at.as_micros(),
                    breach.observed_at.as_micros(),
                    self.unit,
                ),
            });
        }
        if hours > DEFAULT_HOLDING_CLOCK_LIMIT_HOURS {
            return Err(RegisterRefusal::CustodyConservation {
                cell: RegisterCellKind::Custody,
                detail: "an event cannot extend the Sim intake holding limit".to_owned(),
            });
        }
        Ok(())
    }

    /// Receive, loss and reconciliation describe what happened. Inspect
    /// the old interval before replacing it with the attested physical state.
    fn record_evidence(
        &mut self,
        custody: CustodyState,
        at: DcInstant,
    ) -> Result<(), RegisterRefusal> {
        self.holding_breach = self.breach_at(at, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS)?;
        self.transition(custody, at);
        Ok(())
    }

    fn current_container_since(&self) -> DcInstant {
        self.container_changed_at.unwrap_or(self.origin_at)
    }

    fn physical_since(&self) -> DcInstant {
        self.custody_since.max(self.current_container_since())
    }

    fn require_physical_at(&self, at: DcInstant) -> Result<(), RegisterRefusal> {
        if at < self.physical_since() {
            return Err(RegisterRefusal::CustodyConservation {
                cell: RegisterCellKind::Custody,
                detail: format!(
                    "physical change predates current custody or container on {}",
                    self.unit
                ),
            });
        }
        Ok(())
    }

    fn transition(&mut self, custody: CustodyState, at: DcInstant) {
        self.custody = custody;
        self.custody_since = at;
    }

    fn require_lineage_input_at(&self, at: DcInstant) -> Result<(), RegisterRefusal> {
        if at < self.physical_since() {
            return Err(RegisterRefusal::LineageIncomplete {
                detail: format!("lineage step predates the current input {}", self.unit),
            });
        }
        self.require_timely(at, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS)
    }

    fn require_stage2_at(&self, at: DcInstant) -> Result<(), RegisterRefusal> {
        let reason = match self.stage2_evidence {
            Some((scan, _)) if self.stage2_verified && scan <= at => return Ok(()),
            Some(_) if self.stage2_verified => "stage-2 verification is later than disposition",
            _ => "stage-2 identity verification not recorded",
        };
        Err(RegisterRefusal::DispositionPreconditionIndeterminate {
            unit: self.unit,
            detail: format!("{reason} for {}", self.unit),
        })
    }
}

/// Right-to-control objection history, keyed by the standalone objection subject.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedObjection {
    pub provider_case: ProviderCaseId,
    pub opened_at: DcInstant,
    /// Performed resolution instant and its opaque act reference.
    pub resolution: Option<(DcInstant, Digest32)>,
}

/// Projected discrepancy record (`CELL-CUST`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedDiscrepancy {
    pub id: DiscrepancyId,
    pub kind: DiscrepancyKind,
    pub unit: RemainsUnitId,
    pub opened_at: DcInstant,
    pub closed_by_act: Option<Digest32>,
    pub closed_at: Option<DcInstant>,
}

impl ProjectedDiscrepancy {
    fn blocks_at(&self, at: DcInstant) -> bool {
        self.closed_by_act.is_none()
            || self
                .closed_at
                .is_none_or(|closed| self.opened_at <= at && at < closed)
    }

    fn blocks_identity(&self) -> bool {
        matches!(
            self.kind,
            DiscrepancyKind::IdentityMismatch
                | DiscrepancyKind::UnilateralLeg
                | DiscrepancyKind::RestoreGap
        )
    }
}

/// Projected state of one cemetery space (`CELL-SPACE`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedSpace {
    pub space: SpaceId,
    pub capacity: u8,
    pub project_id: u64,
    pub saleable: bool,
    pub impaired: bool,
    pub active_right: Option<RightId>,
    pub occupied_slots: BTreeMap<u8, (RemainsUnitId, TagDigest)>,
    /// Effective order on this space. Ties retain committed order. A later
    /// receipt of evidence never changes the append order of the source cell.
    calendar: Vec<SpaceEvent>,
}

/// Projected interment right (`CELL-SPACE`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedRight {
    pub right: RightId,
    pub space: SpaceId,
    pub holder: TenantPartyKey,
    pub contract: Option<ContractId>,
    pub slots: u8,
    pub used_slots: u8,
    pub cancelled: bool,
    pub issued_at: DcInstant,
    pub cancelled_at: Option<DcInstant>,
}

impl ProjectedRight {
    /// Eligibility of a new event at this cut. At the same instant an already
    /// committed cancellation precedes this event, as does an existing issue.
    #[must_use]
    pub fn effective_at(&self, at: DcInstant) -> bool {
        self.issued_at <= at && self.cancelled_at.is_none_or(|end| at < end)
    }
}

/// Projected preneed/at-need contract (`CELL-CONTRACT`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedContract {
    pub contract: ContractId,
    pub operator: OperatorId,
    pub purchaser: TenantPartyKey,
    pub beneficiary: TenantPartyKey,
    pub edition: EditionId,
    pub price_list: PriceListDigest,
    pub contract_total: PositiveMoney,
    pub cohort: CohortKey,
    pub status: ContractStatusTag,
    pub executed_at: DcInstant,
    pub status_at: DcInstant,
    pub last_payment_at: Option<DcInstant>,
    pub payments_minor_total: i128,
    pub payment_ids: BTreeSet<u64>,
    pub matched_case: Option<ProviderCaseId>,
    pub matched_at: Option<DcInstant>,
    pub maturity_evidence: Option<SimMaturityEvidence>,
}

impl ProjectedContract {
    fn invalid_allocation(&self, detail: impl Into<String>) -> RegisterRefusal {
        RegisterRefusal::PaymentAllocationInvalid {
            contract: self.contract,
            detail: detail.into(),
        }
    }

    fn missing_match(&self, detail: &str) -> RegisterRefusal {
        RegisterRefusal::MaturityMatchUnattested {
            contract: self.contract,
            detail: detail.into(),
        }
    }

    fn validate_effective_time(&self, at: DcInstant) -> Result<(), RegisterRefusal> {
        if at < self.status_at || self.last_payment_at.is_some_and(|last| at < last) {
            return Err(self.invalid_allocation("event predates current contract terms or payment"));
        }
        Ok(())
    }

    fn check_case(
        &self,
        cases: &BTreeMap<ProviderCaseId, ProjectedCaseEpisode>,
        evidence: &SimMaturityEvidence,
        effective_at: DcInstant,
    ) -> Result<(), RegisterRefusal> {
        let Some(episode) = cases.get(&evidence.provider_case) else {
            return Err(self.missing_match("performed match requires a known provider case"));
        };
        if evidence.contract != self.contract
            || evidence.beneficiary != self.beneficiary
            || evidence.provider_case.provider != self.operator
            || episode.decedent != evidence.decedent
            || matches!(episode.channel, CaseChannel::MaturedPreneed { contract } if contract != self.contract)
            || episode.status == CaseEpisodeStatus::Disputed
            || episode.disputed_at(evidence.performed_at)
            || episode.disputed_at(effective_at)
            || self.matched_at.is_some_and(|t| episode.disputed_at(t))
            || evidence.performed_at < self.executed_at
            || evidence.performed_at < episode.opened_at
            || evidence.act_ref.as_bytes() == &[0; 32]
            || evidence.evidence_ref.as_bytes() == &[0; 32]
        {
            return Err(self.missing_match(
                "performed evidence disagrees with contract, beneficiary, case, decedent or time",
            ));
        }
        Ok(())
    }
}

/// Projected trust account (`CELL-TRUST`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedTrust {
    pub trust: TrustId,
    pub kind: TrustKindTag,
    pub site: SiteId,
    pub edition: EditionId,
    pub trustee_role: RoleId,
    pub currency: FaUnitRef,
    /// Effective instant of the establishment used for this account.
    pub established_at: DcInstant,
    /// Even offsetting income entries consume the opportunity to open a balance.
    pub has_postings: bool,
    /// Pre-construction credits may fund just one project per account.
    pub construction_project: Option<u64>,
    pub principal_minor: i128,
    /// A late cancellation cannot retroactively orphan an accepted deposit.
    pub latest_right_deposit: BTreeMap<RightId, DcInstant>,
    /// Includes the contract bound to a cited right, even on a right-only credit.
    pub latest_contract_deposit: BTreeMap<ContractId, DcInstant>,
    pub income_minor: i128,
    pub distributions_minor: i128,
    pub withdrawals_minor: i128,
    pub refunds_minor: i128,
    /// Every principal deposit, signed income and debit, in effective order (arrival order within one instant).
    /// A debit draws only on what the account held by its own instant, whatever arrived first.
    pub postings: Vec<TrustPosting>,
}

/// One posting to a trust account at the instant it takes effect.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TrustPosting {
    pub at: DcInstant,
    pub kind: TrustPostingKind,
    /// Minor units: positive for a deposit or a debit, signed for income.
    pub minor: i128,
}

/// What a [`TrustPosting`] does to the account.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrustPostingKind {
    Principal,
    Income,
    Debit,
}

impl TrustPostingKind {
    const fn tag(self) -> u8 {
        match self {
            Self::Principal => 0,
            Self::Income => 1,
            Self::Debit => 2,
        }
    }
}

impl ProjectedTrust {
    /// Net tracked balance in minor units (`principal + (income - withdrawals - distributions - refunds)`).
    /// The register refuses every event after which a term of this would not be representable, so on any
    /// state it reaches this equals [`Self::checked_balance_minor`].
    #[must_use]
    pub const fn balance_minor(&self) -> i128 {
        self.principal_minor
            + (self.income_minor
                - self.withdrawals_minor
                - self.distributions_minor
                - self.refunds_minor)
    }

    /// Every withdrawal, distribution and refund charged to the account; `None` past `i128`.
    #[must_use]
    pub fn checked_debits_minor(&self) -> Option<i128> {
        self.withdrawals_minor
            .checked_add(self.distributions_minor)?
            .checked_add(self.refunds_minor)
    }

    /// [`Self::balance_minor`] in checked arithmetic: principal plus income left after every debit.
    #[must_use]
    pub fn checked_balance_minor(&self) -> Option<i128> {
        self.principal_minor
            .checked_add(self.income_minor.checked_sub(self.checked_debits_minor()?)?)
    }

    /// What one more debit of any kind may draw. Perpetual-care principal is never spendable at M0: the
    /// account draws only on cumulative signed income less every debit already charged to it, so a loss
    /// authorizes nothing and an earlier draw of any kind uses up the same income. Other accounts draw on
    /// their balance. `None` when a term is not representable.
    #[must_use]
    pub fn checked_spendable_minor(&self) -> Option<i128> {
        if self.kind == TrustKindTag::PerpetualCare {
            self.income_minor.checked_sub(self.checked_debits_minor()?)
        } else {
            self.checked_balance_minor()
        }
    }

    /// [`Self::checked_spendable_minor`] as the account stood at `at`: only postings effective by then count,
    /// in whatever order they arrived. `None` when a term is not representable.
    #[must_use]
    pub fn checked_spendable_at(&self, at: DcInstant) -> Option<i128> {
        let care = self.kind == TrustKindTag::PerpetualCare;
        self.postings[..self.postings.partition_point(|p| p.at <= at)]
            .iter()
            .try_fold(0_i128, |held, p| match p.kind {
                TrustPostingKind::Principal if care => Some(held),
                TrustPostingKind::Principal | TrustPostingKind::Income => held.checked_add(p.minor),
                TrustPostingKind::Debit => held.checked_sub(p.minor),
            })
    }

    /// Keep [`Self::postings`] in effective order; postings at one instant stay in arrival order.
    pub(crate) fn post(&mut self, at: DcInstant, kind: TrustPostingKind, minor: i128) {
        let index = self.postings.partition_point(|p| p.at <= at);
        self.postings.insert(index, TrustPosting { at, kind, minor });
    }
}

/// The three ways an account is debited at M0; they share one source-of-funds rule.
#[derive(Clone, Copy)]
enum Debit {
    Withdrawal,
    Distribution,
    Refund,
}

/// A leg ID identifies one piece of custody evidence throughout the register.
/// A completed handoff links two distinct legs for the same unit within this
/// provider case. It grants no authority to join another tenant's records.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjectedCustodyLeg {
    Give {
        case: ProviderCaseId,
        occurrence: OccurrenceId,
        unit: RemainsUnitId,
        tag: TagDigest,
        at: DcInstant,
    },
    Receive {
        case: ProviderCaseId,
        occurrence: OccurrenceId,
        handoff: UnitHandoff,
        at: DcInstant,
    },
}

/// Deterministic, rebuildable projection across all five register cells (`BTreeMap`/`BTreeSet` only).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct WorldRegisterProjection {
    pub cases: BTreeMap<ProviderCaseId, ProjectedCaseEpisode>,
    pub provider_decedent_index: BTreeMap<(OperatorId, TenantDecedentKey), ProviderCaseId>,
    pub cooler_capacity: BTreeMap<SiteId, u32>,
    pub units: BTreeMap<RemainsUnitId, ProjectedRemainsUnit>,
    /// Retain accepted IDs even after expiry, reconciliation or terminal disposition.
    pub custody_legs: BTreeMap<CustodyLegId, ProjectedCustodyLeg>,
    pub lineage_events_seen: BTreeSet<LineageEventId>,
    pub lineage_children: BTreeMap<RemainsUnitId, BTreeSet<RemainsUnitId>>,
    pub objections: BTreeMap<ObjectionId, ProjectedObjection>,
    /// Current case index for reads. Resolution retains the original subject in `objections`.
    pub open_objections: BTreeMap<ProviderCaseId, BTreeSet<ObjectionId>>,
    pub discrepancies: BTreeMap<DiscrepancyId, ProjectedDiscrepancy>,
    pub spaces: BTreeMap<SpaceId, ProjectedSpace>,
    pub rights: BTreeMap<RightId, ProjectedRight>,
    pub contracts: BTreeMap<ContractId, ProjectedContract>,
    pub trusts: BTreeMap<TrustId, ProjectedTrust>,
    pub applied_per_cell: BTreeMap<RegisterCellKind, u64>,
}

enum IrreversibleStep {
    Lineage,
    Disposition,
}

impl WorldRegisterProjection {
    /// Compare the complete in-process projections. Return only the first
    /// disagreeing cell in wire order, never a value from the private rows.
    /// Historical state digests summarize particular fields for readers.
    /// They cannot establish equivalence for the next transition.
    pub fn compare_state(&self, other: &Self) -> Result<(), RegisterCellKind> {
        // Exhaustive on purpose. Adding a projection field requires assigning
        // it to a cell here. Nested rows use their derived structural equality.
        let Self {
            cases,
            provider_decedent_index,
            cooler_capacity,
            units,
            custody_legs,
            lineage_events_seen,
            lineage_children,
            objections,
            open_objections,
            discrepancies,
            spaces,
            rights,
            contracts,
            trusts,
            applied_per_cell,
        } = self;
        for cell in RegisterCellKind::ALL_FIVE {
            let equal = match cell {
                RegisterCellKind::Custody => {
                    cooler_capacity == &other.cooler_capacity
                        && units == &other.units
                        && custody_legs == &other.custody_legs
                        && lineage_events_seen == &other.lineage_events_seen
                        && lineage_children == &other.lineage_children
                        && objections == &other.objections
                        && open_objections == &other.open_objections
                        && discrepancies == &other.discrepancies
                }
                RegisterCellKind::Case => {
                    cases == &other.cases && provider_decedent_index == &other.provider_decedent_index
                }
                RegisterCellKind::Space => spaces == &other.spaces && rights == &other.rights,
                RegisterCellKind::Contract => contracts == &other.contracts,
                RegisterCellKind::Trust => trusts == &other.trusts,
            };
            if !equal || applied_per_cell.get(&cell) != other.applied_per_cell.get(&cell) {
                return Err(cell);
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Total register records folded across all five cells.
    #[must_use]
    pub fn total_applied(&self) -> u64 {
        self.applied_per_cell.values().copied().sum()
    }

    /// Applied record count for a single register cell.
    #[must_use]
    pub fn applied_for(&self, cell: RegisterCellKind) -> u64 {
        self.applied_per_cell.get(&cell).copied().unwrap_or(0)
    }

    /// Validate and fold canonical `FMT-REG-CELL-1` bytes into the projection, checking cell
    /// alignment, PII byte guard, and every domain invariant. Leaves state **unchanged** on error.
    pub fn apply_canonical_bytes(
        &mut self,
        expected_cell: RegisterCellKind,
        bytes: &[u8],
        sink: &mut dyn RegisterTraceSink,
    ) -> Result<Digest32, RegisterRefusal> {
        let p_digest = payload_bytes_digest(bytes);
        if let Err(err) = audit_payload_bytes_for_pii(expected_cell, bytes) {
            emit_refusal(sink, expected_cell, "payload_pii_refused", p_digest, &err);
            return Err(err);
        }
        let payload = match RegisterPayload::decode_canonical(bytes) {
            Ok(p) => p,
            Err(err) => {
                emit_refusal(sink, expected_cell, "payload_decode_refused", p_digest, &err);
                return Err(err);
            }
        };
        if payload.cell_kind() != expected_cell {
            let err = RegisterRefusal::InvalidInput {
                cell: expected_cell,
                detail: format!(
                    "payload cell {} does not match target cell {}",
                    payload.cell_kind(),
                    expected_cell
                ),
            };
            emit_refusal(sink, expected_cell, "cell_mismatch_refused", p_digest, &err);
            return Err(err);
        }
        self.apply_payload(&payload, sink)
    }

    /// Validate and fold a typed [`RegisterPayload`] atomically. On refusal, `self` is NOT mutated.
    pub fn apply_payload(
        &mut self,
        payload: &RegisterPayload,
        sink: &mut dyn RegisterTraceSink,
    ) -> Result<Digest32, RegisterRefusal> {
        let bytes = payload.to_canonical_bytes();
        let p_digest = payload_bytes_digest(&bytes);
        let cell = payload.cell_kind();
        if let Err(err) = audit_payload_bytes_for_pii(cell, &bytes) {
            emit_refusal(sink, cell, "payload_pii_refused", p_digest, &err);
            return Err(err);
        }

        // Apply on a transactional clone so any mid-transition refusal leaves state completely clean.
        let mut next = self.clone();
        let event_name = match payload {
            RegisterPayload::Case(ev) => next.apply_case_event(ev),
            RegisterPayload::Custody(ev) => next.apply_custody_event(ev),
            RegisterPayload::Space(ev) => next.apply_space_event(ev),
            RegisterPayload::Contract(ev) => next.apply_contract_event(ev),
            RegisterPayload::Trust(ev) => next.apply_trust_event(ev),
        };

        match event_name {
            Ok(ev_name) => {
                *next.applied_per_cell.entry(cell).or_insert(0) += 1;
                let state_digest = next.state_digest();
                *self = next;
                sink.emit(RegisterTraceEvent {
                    cell,
                    event: ev_name,
                    payload_digest: p_digest,
                    state_digest: Some(state_digest),
                    refusal_code: None,
                    exit_code: None,
                    detail: format!("applied_seq={}", self.applied_for(cell)),
                });
                Ok(state_digest)
            }
            Err(err) => {
                emit_refusal(sink, cell, "register_invariant_refused", p_digest, &err);
                Err(err)
            }
        }
    }

    /// Count refrigerated occupancy at `site`, retaining the last attested location of
    /// unresolved units until reconciliation supplies evidence of a move (`G-HOLD`).
    #[must_use]
    pub fn refrigerated_occupancy(&self, site: SiteId) -> u32 {
        let mut count = 0u32;
        for u in self.units.values() {
            let loc = match &u.custody {
                CustodyState::InCustody { location, .. }
                | CustodyState::InTransfer { location, .. } => Some(*location),
                CustodyState::CustodyUnknown { last_location, .. } => Some(*last_location),
                _ => None,
            };
            if let Some(l) = loc
                && l.site == site
                && l.refrigerated
            {
                count = count.saturating_add(1);
            }
        }
        count
    }

    /// Check if `target` is reachable from `start` in the lineage DAG (prevents any cycle insert).
    #[must_use]
    pub fn lineage_reaches(&self, start: RemainsUnitId, target: RemainsUnitId) -> bool {
        if start == target {
            return true;
        }
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        visited.insert(start);
        queue.push_back(start);
        while let Some(node) = queue.pop_front() {
            if let Some(children) = self.lineage_children.get(&node) {
                for &c in children {
                    if c == target {
                        return true;
                    }
                    if visited.insert(c) {
                        queue.push_back(c);
                    }
                }
            }
        }
        false
    }

    /// Unit-local check for the stage-2 identity scan. Irreversible steps also
    /// require clearance of the entire provider episode under INV-CUST-4.
    #[must_use]
    pub fn open_blocking_discrepancy(&self, unit: RemainsUnitId) -> Option<DiscrepancyId> {
        self.discrepancies
            .values()
            .find(|d| d.unit == unit && d.closed_by_act.is_none() && d.blocks_identity())
            .map(|d| d.id)
    }

    /// A hold on a sibling (even a consumed one) survives until its own closure.
    /// Open holds always block. A later closure cannot license an act recorded
    /// inside the hold interval. At the clearing instant append order controls.
    /// Prefer identity holds, then discrepancy ID, independently of input order.
    fn check_irreversible_holds(
        &self,
        target: &ProjectedRemainsUnit,
        at: DcInstant,
        step: IrreversibleStep,
    ) -> Result<(), RegisterRefusal> {
        let provider_case = target.provider_case;
        if let Some(objection_id) = self.open_objection(provider_case).or_else(|| {
            self.objections.iter().find_map(|(&id, objection)| {
                (objection.provider_case == provider_case
                    && objection
                        .resolution
                        .is_none_or(|(resolved, _)| objection.opened_at <= at && at < resolved))
                .then_some(id)
            })
        }) {
            return Err(RegisterRefusal::RightToControlObjectionOpen {
                provider_case,
                objection_id,
            });
        }
        let hold = self
            .discrepancies
            .values()
            .filter(|d| {
                d.blocks_at(at)
                    && self
                        .units
                        .get(&d.unit)
                        .is_some_and(|u| u.provider_case == provider_case)
            })
            .min_by_key(|d| (!d.blocks_identity(), d.id));
        if let Some(d) = hold {
            if d.blocks_identity() {
                return Err(RegisterRefusal::OpenIdentityDiscrepancy {
                    unit: d.unit,
                    discrepancy_id: d.id,
                });
            }
            return Err(RegisterRefusal::DispositionPreconditionIndeterminate {
                unit: target.unit,
                detail: format!(
                    "open {:?} discrepancy {} on case unit {}",
                    d.kind, d.id, d.unit
                ),
            });
        }
        // Keep the existing named holds and missing-scan refusals first.
        // No discrepancy ID is needed to stop a release on contrary evidence.
        if matches!(step, IrreversibleStep::Disposition) {
            target.require_stage2_at(at)?;
        }
        if let Some(source) = self
            .units
            .values()
            .find(|u| u.provider_case == provider_case && u.tag_history.blocks_at(at))
        {
            return Err(RegisterRefusal::IdentityChainBroken {
                detail: format!(
                    "observed tag conflict requires stage-2 recheck on {}",
                    source.unit
                ),
            });
        }
        Ok(())
    }

    /// Return the first open right-to-control objection on `provider_case`, if any (`G-OBJECTION`).
    #[must_use]
    pub fn open_objection(&self, provider_case: ProviderCaseId) -> Option<ObjectionId> {
        self.open_objections
            .get(&provider_case)
            .and_then(|set| set.iter().next().copied())
    }

    /// Version 1 cell digest retained for frozen register reads. For decisions that
    /// depend on unit origins or recipients use [`Self::cell_state_digest_v2`].
    #[must_use]
    pub fn cell_state_digest(&self, cell: RegisterCellKind) -> Digest32 {
        let mut h = Blake3::new();
        h.update(REGISTER_CELL_STATE_DOMAIN);
        h.update(&[cell.tag()]);
        h.update(&self.applied_for(cell).to_le_bytes());
        match cell {
            RegisterCellKind::Case => self.hash_case_state(&mut h),
            RegisterCellKind::Custody => self.hash_custody_state(&mut h),
            RegisterCellKind::Space => self.hash_space_state(&mut h),
            RegisterCellKind::Contract => self.hash_contract_state(&mut h),
            RegisterCellKind::Trust => self.hash_trust_state(&mut h),
        }
        Digest32::from_bytes(h.finalize().0)
    }

    /// Version 2 binds the earliest instant and optional recipient for each unit.
    /// Cells outside custody keep their existing encoding and digest.
    #[must_use]
    pub fn cell_state_digest_v2(&self, cell: RegisterCellKind) -> Digest32 {
        let base = self.cell_state_digest(cell);
        if cell != RegisterCellKind::Custody {
            return base;
        }
        let mut h = Blake3::new();
        h.update(b"FDCARE-REG-CUSTODY-V2\0");
        h.update(base.as_bytes());
        h.update(&(self.units.len() as u64).to_le_bytes());
        for (id, unit) in &self.units {
            h.update(&id.as_u64().to_le_bytes());
            h.update(&unit.origin_at.as_micros().to_le_bytes());
            h.update(&[u8::from(unit.destination_digest.is_some())]);
            if let Some(destination) = unit.destination_digest {
                h.update(destination.as_bytes());
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }

    /// Combined version 1 digest for comparison with existing register reads.
    #[must_use]
    pub fn state_digest(&self) -> Digest32 {
        self.combine_cells(REGISTER_STATE_DIGEST_DOMAIN, Self::cell_state_digest)
    }

    /// Combined state including the custody origin and recipient constraints.
    #[must_use]
    pub fn state_digest_v2(&self) -> Digest32 {
        self.combine_cells(b"FDCARE-REG-STATE-DIGEST-V2\0", Self::cell_state_digest_v2)
    }

    /// Bind physical transition times and retained breaches. The optional
    /// fixed-width suffix leaves all earlier breach-free summaries intact.
    #[must_use]
    pub fn cell_state_digest_v3(&self, cell: RegisterCellKind) -> Digest32 {
        let base = self.cell_state_digest_v2(cell);
        if cell != RegisterCellKind::Custody {
            return base;
        }
        let mut h = Blake3::new();
        h.update(b"FDCARE-REG-CUSTODY-V3\0");
        h.update(base.as_bytes());
        h.update(&(self.units.len() as u64).to_le_bytes());
        for (id, unit) in &self.units {
            h.update(&id.as_u64().to_le_bytes());
            h.update(&unit.custody_since.as_micros().to_le_bytes());
        }
        for (id, unit) in &self.units {
            if let Some(breach) = unit.holding_breach {
                h.update(b"FDCARE-REG-HOLDING-BREACH-V1\0");
                h.update(&id.as_u64().to_le_bytes());
                h.update(&breach.started_at.as_micros().to_le_bytes());
                h.update(&breach.due_at.as_micros().to_le_bytes());
                h.update(&breach.observed_at.as_micros().to_le_bytes());
                h.update(&breach.limit_hours.to_le_bytes());
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }

    /// Combined summary including the per-unit physical custody boundary.
    #[must_use]
    pub fn state_digest_v3(&self) -> Digest32 {
        self.combine_cells(b"FDCARE-REG-STATE-DIGEST-V3\0", Self::cell_state_digest_v3)
    }

    /// Bind the contract clocks and the complete performed association. Old
    /// summaries remain reproducible but cannot distinguish two occurrences.
    #[must_use]
    pub fn cell_state_digest_v4(&self, cell: RegisterCellKind) -> Digest32 {
        let base = self.cell_state_digest_v3(cell);
        if cell != RegisterCellKind::Contract {
            return base;
        }
        let mut h = Blake3::new();
        h.update(b"FDCARE-REG-CONTRACT-V4\0");
        h.update(base.as_bytes());
        for (id, c) in &self.contracts {
            h.update(&id.as_u64().to_le_bytes());
            h.update(&c.executed_at.as_micros().to_le_bytes());
            h.update(&c.status_at.as_micros().to_le_bytes());
            for time in [c.last_payment_at, c.matched_at] {
                h.update(&[u8::from(time.is_some())]);
                if let Some(t) = time {
                    h.update(&t.as_micros().to_le_bytes());
                }
            }
            h.update(&[u8::from(c.maturity_evidence.is_some())]);
            if let Some(evidence) = c.maturity_evidence {
                let mut body = Vec::new();
                encode_contract_event(&ContractEvent::ObserveSimMaturity(evidence), &mut body);
                h.update(&body);
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }

    /// Combined projection with the retained Sim maturity evidence and effective times.
    #[must_use]
    pub fn state_digest_v4(&self) -> Digest32 {
        self.combine_cells(b"FDCARE-REG-STATE-DIGEST-V4\0", Self::cell_state_digest_v4)
    }

    /// Bind the effective calendar and right-linked credits without changing
    /// the meaning of the v1 through v4 evidence already in circulation.
    #[must_use]
    pub fn cell_state_digest_v5(&self, cell: RegisterCellKind) -> Digest32 {
        let base = self.cell_state_digest_v4(cell);
        let mut h = Blake3::new();
        h.update(b"FDCARE-REG-EFFECTIVE-V5\0");
        h.update(&[cell.tag()]);
        h.update(base.as_bytes());
        match cell {
            RegisterCellKind::Space => {
                for space in self.spaces.values() {
                    h.update(&(space.calendar.len() as u64).to_le_bytes());
                    for event in &space.calendar {
                        let mut bytes = Vec::new();
                        encode_space_event(event, &mut bytes);
                        h.update(&(bytes.len() as u64).to_le_bytes());
                        h.update(&bytes);
                    }
                }
            }
            RegisterCellKind::Trust => {
                for trust in self.trusts.values() {
                    h.update(&trust.trust.as_u64().to_le_bytes());
                    h.update(&(trust.latest_right_deposit.len() as u64).to_le_bytes());
                    for (right, at) in &trust.latest_right_deposit {
                        h.update(&right.as_u64().to_le_bytes());
                        h.update(&at.as_micros().to_le_bytes());
                    }
                }
            }
            _ => return base,
        }
        Digest32::from_bytes(h.finalize().0)
    }

    /// Combined projection including effective cemetery rights and their use.
    #[must_use]
    pub fn state_digest_v5(&self) -> Digest32 {
        self.combine_cells(b"FDCARE-REG-STATE-DIGEST-V5\0", Self::cell_state_digest_v5)
    }

    /// Bind each trust posting's effective instant, which decides what a later debit may draw, without
    /// changing the meaning of the v1 through v5 evidence already in circulation.
    #[must_use]
    pub fn cell_state_digest_v6(&self, cell: RegisterCellKind) -> Digest32 {
        let base = self.cell_state_digest_v5(cell);
        if cell != RegisterCellKind::Trust {
            return base;
        }
        let mut h = Blake3::new();
        h.update(b"FDCARE-REG-TRUST-POSTINGS-V6\0");
        h.update(base.as_bytes());
        for trust in self.trusts.values() {
            h.update(&trust.trust.as_u64().to_le_bytes());
            h.update(&(trust.postings.len() as u64).to_le_bytes());
            for p in &trust.postings {
                h.update(&p.at.as_micros().to_le_bytes());
                h.update(&[p.kind.tag()]);
                h.update(&p.minor.to_le_bytes());
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }

    /// Combined projection including when each trust posting took effect.
    #[must_use]
    pub fn state_digest_v6(&self) -> Digest32 {
        self.combine_cells(b"FDCARE-REG-STATE-DIGEST-V6\0", Self::cell_state_digest_v6)
    }

    fn combine_cells(
        &self,
        domain: &[u8],
        digest: fn(&Self, RegisterCellKind) -> Digest32,
    ) -> Digest32 {
        let mut h = Blake3::new();
        h.update(domain);
        for cell in RegisterCellKind::ALL_FIVE {
            h.update(&[cell.tag()]);
            h.update(digest(self, cell).as_bytes());
        }
        Digest32::from_bytes(h.finalize().0)
    }

    // ------------------------------------------------------------------------
    // Per-cell domain reducers & zero-margin invariant guards
    // ------------------------------------------------------------------------

    fn apply_case_event(&mut self, ev: &CaseEvent) -> Result<&'static str, RegisterRefusal> {
        match ev {
            CaseEvent::OpenEpisode {
                provider_case,
                site,
                decedent,
                channel,
                authorizing_role,
                opened_at,
            } => {
                if self.cases.contains_key(provider_case) {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Case,
                        detail: format!("duplicate provider-scoped case id {provider_case}"),
                    });
                }
                let pd_key = (provider_case.provider, *decedent);
                if let Some(existing) = self.provider_decedent_index.get(&pd_key) {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Case,
                        detail: format!(
                            "second case episode for provider {} and decedent already exists as {existing}",
                            provider_case.provider.as_u64()
                        ),
                    });
                }
                self.cases.insert(
                    *provider_case,
                    ProjectedCaseEpisode {
                        provider_case: *provider_case,
                        site: *site,
                        decedent: *decedent,
                        channel: *channel,
                        authorizing_role: authorizing_role.clone(),
                        opened_at: *opened_at,
                        status: CaseEpisodeStatus::Open,
                        status_history: Vec::new(),
                        linked_transfers: Vec::new(),
                    },
                );
                self.provider_decedent_index.insert(pd_key, *provider_case);
                Ok("case_episode_opened")
            }
            CaseEvent::UpdateStatus {
                provider_case,
                status,
                recorded_at,
            } => {
                let ep = self.cases.get_mut(provider_case).ok_or_else(|| {
                    RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Case,
                        detail: format!("cannot update status of unknown case {provider_case}"),
                    }
                })?;
                let previous = ep.status_history.last().map_or(ep.opened_at, |(t, _)| *t);
                if *recorded_at < previous {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Case,
                        detail: "case status predates opening or a recorded status".into(),
                    });
                }
                ep.status_history.push((*recorded_at, *status));
                ep.status = *status;
                Ok("case_status_updated")
            }
            CaseEvent::LinkTransferReceipt {
                provider_case,
                transfer_id,
                receipt_digest,
                ..
            } => {
                let ep = self.cases.get_mut(provider_case).ok_or_else(|| {
                    RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Case,
                        detail: format!("cannot link transfer receipt to unknown case {provider_case}"),
                    }
                })?;
                ep.linked_transfers.push((*transfer_id, *receipt_digest));
                Ok("case_transfer_receipt_linked")
            }
        }
    }

    fn retain_leg(
        &mut self,
        id: CustodyLegId,
        unit: RemainsUnitId,
        evidence: ProjectedCustodyLeg,
    ) -> Result<(), RegisterRefusal> {
        let std::collections::btree_map::Entry::Vacant(slot) = self.custody_legs.entry(id) else {
            return Err(RegisterRefusal::UnilateralCustodyLeg {
                unit,
                detail: format!("custody leg {id} already identifies an accepted leg"),
            });
        };
        slot.insert(evidence);
        Ok(())
    }

    fn check_cooler_capacity_for_admission(
        &self,
        location: CustodyLocation,
        replacing_unit_already_refrig_at_site: bool,
    ) -> Result<(), RegisterRefusal> {
        self.check_cooler_capacity_for_replacement(
            location,
            usize::from(replacing_unit_already_refrig_at_site),
            1,
        )
    }

    /// Lineage consumes its inputs and admits all outputs in one transition. Count
    /// only the net new bays, while retaining every other held or unresolved unit.
    /// A replacement that reduces occupancy remains admissible after a capacity loss.
    fn check_cooler_capacity_for_replacement(
        &self,
        location: CustodyLocation,
        consumed_units: usize,
        produced_units: usize,
    ) -> Result<(), RegisterRefusal> {
        let additional_units = produced_units.saturating_sub(consumed_units);
        if !location.refrigerated || additional_units == 0 {
            return Ok(());
        }
        if let Some(&rated_bays) = self.cooler_capacity.get(&location.site) {
            let current = self.refrigerated_occupancy(location.site);
            let additional_bays = u32::try_from(additional_units).map_err(|_| {
                RegisterRefusal::CoolerOverCapacity {
                    site: location.site,
                    occupied: u32::MAX,
                    rated_bays,
                }
            })?;
            if current > rated_bays || additional_bays > rated_bays.saturating_sub(current) {
                return Err(RegisterRefusal::CoolerOverCapacity {
                    site: location.site,
                    occupied: current.saturating_add(additional_bays),
                    rated_bays,
                });
            }
        }
        Ok(())
    }

    fn ensure_unit_actionable_custody(
        &self,
        unit_id: RemainsUnitId,
    ) -> Result<&ProjectedRemainsUnit, RegisterRefusal> {
        let u = self.units.get(&unit_id).ok_or_else(|| {
            RegisterRefusal::LineageIncomplete {
                detail: format!("unit {unit_id} has no Intake or Return lineage event"),
            }
        })?;
        match &u.custody {
            CustodyState::Consumed { by } => {
                return Err(RegisterRefusal::ConsumedUnitReused {
                    unit: unit_id,
                    consumed_by: *by,
                });
            }
            CustodyState::CustodyUnknown { investigation, .. } => {
                return Err(RegisterRefusal::DecedentCustodyUnknown {
                    unit: unit_id,
                    detail: format!(
                        "unit {unit_id} is CustodyUnknown (open investigation {investigation}); licensed human must close discrepancy first"
                    ),
                });
            }
            CustodyState::Interred { .. }
            | CustodyState::Released { .. }
            | CustodyState::Dispersed
            | CustodyState::TransferredOut { .. } => {
                return Err(RegisterRefusal::CustodyConservation {
                    cell: RegisterCellKind::Custody,
                    detail: format!("unit {unit_id} is already in terminal custody state"),
                });
            }
            CustodyState::NotInCustody => {
                return Err(RegisterRefusal::CustodyConservation {
                    cell: RegisterCellKind::Custody,
                    detail: format!("unit {unit_id} is NotInCustody"),
                });
            }
            CustodyState::InCustody { .. } | CustodyState::InTransfer { .. } => {}
        }
        Ok(u)
    }

    /// Physical storage, separate from evidence of a qualifying temperature.
    fn next_ambient(
        previous: Option<DcInstant>,
        refrigerated: bool,
        at: DcInstant,
    ) -> Result<Option<DcInstant>, RegisterRefusal> {
        if refrigerated {
            return Ok(None);
        }
        let start = previous.unwrap_or(at);
        HoldingBreach::deadline(start, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS)?;
        Ok(Some(start))
    }

    /// A lineage operation cannot stand in for a bilateral handoff between sites,
    /// holders or provider episodes. Carry the oldest running clock across all inputs;
    /// changing the physical form alone supplies no evidence that discharges it.
    fn common_lineage_custody(
        &self,
        inputs: &[ProjectedRemainsUnit],
        at: DcInstant,
    ) -> Result<(RoleId, CustodyLocation, Option<DcInstant>), RegisterRefusal> {
        let primary = inputs.first().ok_or_else(|| RegisterRefusal::LineageIncomplete {
            detail: "lineage operation requires an input unit".to_owned(),
        })?;
        let CustodyState::InCustody {
            holder,
            location,
            ambient_since,
        } = &primary.custody
        else {
            return Err(RegisterRefusal::UnilateralCustodyLeg {
                unit: primary.unit,
                detail: "lineage input must have settled custody".to_owned(),
            });
        };
        let mut oldest_ambient = *ambient_since;
        for input in &inputs[1..] {
            if input.decedent != primary.decedent {
                return Err(RegisterRefusal::UnauthorizedCommingling {
                    detail: format!(
                        "lineage inputs {} and {} belong to different decedents",
                        primary.unit, input.unit
                    ),
                });
            }
            if input.provider_case != primary.provider_case {
                return Err(RegisterRefusal::CustodyConservation {
                    cell: RegisterCellKind::Custody,
                    detail: format!(
                        "lineage inputs {} and {} belong to different provider case episodes",
                        primary.unit, input.unit
                    ),
                });
            }
            let CustodyState::InCustody {
                holder: input_holder,
                location: input_location,
                ambient_since: input_ambient,
            } = &input.custody
            else {
                return Err(RegisterRefusal::UnilateralCustodyLeg {
                    unit: input.unit,
                    detail: "lineage input must have settled custody".to_owned(),
                });
            };
            if input_holder != holder || input_location != location {
                return Err(RegisterRefusal::UnilateralCustodyLeg {
                    unit: input.unit,
                    detail: "lineage inputs require the same attested holder and physical location"
                        .to_owned(),
                });
            }
            oldest_ambient = oldest_ambient.into_iter().chain(*input_ambient).min();
        }
        self.check_irreversible_holds(primary, at, IrreversibleStep::Lineage)?;
        // Check every input, including the first and single-input transforms.
        // Exposure starts at the oldest ambient input, but a new output
        // cannot exist until the newest input is available.
        for input in inputs {
            input.require_lineage_input_at(at)?;
        }
        Ok((holder.clone(), *location, oldest_ambient))
    }

    /// Transform and reunion consume their inputs together. An unspecified
    /// destination adds no constraint and cannot discharge an existing one.
    /// Split has separate division authority naming each child's recipient.
    fn merge_destination(
        bound: Option<Digest32>,
        input: &ProjectedRemainsUnit,
    ) -> Result<Option<Digest32>, RegisterRefusal> {
        if let (Some(current), Some(incoming)) = (bound, input.destination_digest)
            && current != incoming
        {
            return Err(RegisterRefusal::UnitRecipientMismatch {
                unit: input.unit,
                detail: "lineage inputs have conflicting destination constraints".to_owned(),
            });
        }
        Ok(bound.or(input.destination_digest))
    }

    fn apply_custody_event(&mut self, ev: &CustodyEvent) -> Result<&'static str, RegisterRefusal> {
        match ev {
            CustodyEvent::RegisterCoolerCapacity {
                site, rated_bays, ..
            } => {
                if *rated_bays == 0 {
                    return Err(RegisterRefusal::InvalidInput {
                        cell: RegisterCellKind::Custody,
                        detail: "rated_bays must be >= 1".to_owned(),
                    });
                }
                self.cooler_capacity.insert(*site, *rated_bays);
                Ok("cooler_capacity_registered")
            }
            CustodyEvent::IntakeUnit {
                event_id,
                unit,
                provider_case,
                decedent,
                form,
                tag,
                location,
                holder,
                destination_digest,
                at,
                ..
            } => {
                self.intake_or_return_unit(
                    *event_id,
                    *unit,
                    *provider_case,
                    *decedent,
                    *form,
                    *tag,
                    *location,
                    holder.clone(),
                    *destination_digest,
                    *at,
                )?;
                Ok("custody_unit_intaked")
            }
            CustodyEvent::ReturnUnit {
                event_id,
                unit,
                provider_case,
                decedent,
                form,
                tag,
                location,
                holder,
                at,
                ..
            } => {
                self.intake_or_return_unit(
                    *event_id,
                    *unit,
                    *provider_case,
                    *decedent,
                    *form,
                    *tag,
                    *location,
                    holder.clone(),
                    None,
                    *at,
                )?;
                Ok("custody_unit_returned")
            }
            CustodyEvent::SplitUnit {
                event_id,
                parent,
                children,
                at,
                ..
            } => {
                if !self.lineage_events_seen.insert(*event_id) {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("duplicate lineage event id {event_id}"),
                    });
                }
                if children.is_empty() {
                    return Err(RegisterRefusal::UnauthorizedRemainsSplit {
                        unit: *parent,
                        detail: "split requires at least one named child unit with destination"
                            .to_owned(),
                    });
                }
                let parent_unit = self.ensure_unit_actionable_custody(*parent)?.clone();
                if let CustodyState::InTransfer { .. } = parent_unit.custody {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *parent,
                        detail: "cannot split a unit while a bilateral handoff is open".to_owned(),
                    });
                }
                self.check_irreversible_holds(&parent_unit, *at, IrreversibleStep::Lineage)?;
                parent_unit.require_lineage_input_at(*at)?;
                let (holder, location, ambient_since) = match &parent_unit.custody {
                    CustodyState::InCustody {
                        holder,
                        location,
                        ambient_since,
                    } => (holder.clone(), *location, *ambient_since),
                    _ => unreachable!("checked above"),
                };
                let mut seen_children = BTreeSet::new();
                for child in children {
                    if child.unit == *parent
                        || self.units.contains_key(&child.unit)
                        || !seen_children.insert(child.unit)
                        || self.lineage_reaches(child.unit, *parent)
                    {
                        return Err(RegisterRefusal::LineageIncomplete {
                            detail: format!(
                                "invalid or cyclic split child {} for parent {}",
                                child.unit, parent
                            ),
                        });
                    }
                }
                self.check_cooler_capacity_for_replacement(location, 1, children.len())?;
                // Division is irreversible (INV-CUST-4). Check the parent at
                // the effective split time, before consuming it or creating children.
                parent_unit.require_stage2_at(*at)?;
                // Consume parent, mint child units, record acyclic DAG edges.
                if let Some(p) = self.units.get_mut(parent) {
                    p.transition(CustodyState::Consumed { by: *event_id }, *at);
                }
                for child in children {
                    self.lineage_children
                        .entry(*parent)
                        .or_default()
                        .insert(child.unit);
                    self.units.insert(
                        child.unit,
                        ProjectedRemainsUnit {
                            unit: child.unit,
                            provider_case: parent_unit.provider_case,
                            decedent: parent_unit.decedent,
                            form: parent_unit.form,
                            tag: child.tag,
                            origin_event: *event_id,
                            origin_at: *at,
                            custody_since: *at,
                            holding_breach: None,
                            container_id: None,
                            destination_digest: Some(child.destination_digest),
                            // Identity verification binds the input unit and tag, not a new child.
                            stage2_verified: false,
                            container_changed_at: None,
                            stage2_evidence: None,
                            tag_history: TagHistory::default(),
                            custody: CustodyState::InCustody {
                                holder: holder.clone(),
                                location,
                                ambient_since,
                            },
                            observation_count: 0,
                            observation_mismatches: 0,
                            authorization_count: 0,
                        },
                    );
                }
                Ok("custody_unit_split")
            }
            CustodyEvent::TransformUnit {
                event_id,
                inputs,
                outputs,
                at,
                ..
            } => {
                if !self.lineage_events_seen.insert(*event_id) {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("duplicate lineage event id {event_id}"),
                    });
                }
                if inputs.is_empty() || outputs.is_empty() {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: "transform requires non-empty inputs and declared outputs".to_owned(),
                    });
                }
                let mut input_snapshots = Vec::with_capacity(inputs.len());
                let mut seen_inputs = BTreeSet::new();
                for &inp in inputs {
                    if !seen_inputs.insert(inp) {
                        return Err(RegisterRefusal::LineageIncomplete {
                            detail: format!("duplicate transform input {inp}"),
                        });
                    }
                    let u = self.ensure_unit_actionable_custody(inp)?.clone();
                    if let CustodyState::InTransfer { .. } = u.custody {
                        return Err(RegisterRefusal::UnilateralCustodyLeg {
                            unit: inp,
                            detail: "cannot transform a unit while a bilateral handoff is open"
                                .to_owned(),
                        });
                    }
                    input_snapshots.push(u);
                }
                let primary = &input_snapshots[0];
                let (holder, location, ambient_since) =
                    self.common_lineage_custody(&input_snapshots, *at)?;
                let inherited = input_snapshots
                    .iter()
                    .try_fold(None, Self::merge_destination)?;
                let mut seen_out = BTreeSet::new();
                for out_spec in outputs {
                    if !seen_out.insert(out_spec.unit)
                        || self.units.contains_key(&out_spec.unit)
                        || inputs.contains(&out_spec.unit)
                    {
                        return Err(RegisterRefusal::LineageIncomplete {
                            detail: format!(
                                "transform output {} collides with existing or input unit",
                                out_spec.unit
                            ),
                        });
                    }
                    if let (Some(bound), Some(proposed)) = (inherited, out_spec.destination_digest)
                        && proposed != bound
                    {
                        return Err(RegisterRefusal::UnitRecipientMismatch {
                            unit: out_spec.unit,
                            detail: "transform output conflicts with the input destination"
                                .to_owned(),
                        });
                    }
                    for &inp in inputs {
                        if self.lineage_reaches(out_spec.unit, inp) {
                            return Err(RegisterRefusal::LineageIncomplete {
                                detail: format!(
                                    "cyclic lineage edge {} -> {} refused",
                                    inp, out_spec.unit
                                ),
                            });
                        }
                    }
                }
                self.check_cooler_capacity_for_replacement(location, inputs.len(), outputs.len())?;
                for &inp in inputs {
                    if let Some(u) = self.units.get_mut(&inp) {
                        u.transition(CustodyState::Consumed { by: *event_id }, *at);
                    }
                }
                for out_spec in outputs {
                    for &inp in inputs {
                        self.lineage_children
                            .entry(inp)
                            .or_default()
                            .insert(out_spec.unit);
                    }
                    self.units.insert(
                        out_spec.unit,
                        ProjectedRemainsUnit {
                            unit: out_spec.unit,
                            provider_case: primary.provider_case,
                            decedent: primary.decedent,
                            form: out_spec.form,
                            tag: out_spec.tag,
                            origin_event: *event_id,
                            origin_at: *at,
                            custody_since: *at,
                            holding_breach: None,
                            container_id: None,
                            destination_digest: inherited.or(out_spec.destination_digest),
                            stage2_verified: false,
                            container_changed_at: None,
                            stage2_evidence: None,
                            tag_history: TagHistory::default(),
                            custody: CustodyState::InCustody {
                                holder: holder.clone(),
                                location,
                                ambient_since,
                            },
                            observation_count: 0,
                            observation_mismatches: 0,
                            authorization_count: 0,
                        },
                    );
                }
                Ok("custody_unit_transformed")
            }
            CustodyEvent::ReuniteUnits {
                event_id,
                inputs,
                output,
                output_tag,
                at,
                ..
            } => {
                if !self.lineage_events_seen.insert(*event_id) {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("duplicate lineage event id {event_id}"),
                    });
                }
                if inputs.len() < 2 {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: "reunite requires at least two input units".to_owned(),
                    });
                }
                if self.units.contains_key(output) || inputs.contains(output) {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("reunite output {output} already exists or equals an input"),
                    });
                }
                let mut snaps = Vec::with_capacity(inputs.len());
                let mut seen_inputs = BTreeSet::new();
                for &inp in inputs {
                    if !seen_inputs.insert(inp) {
                        return Err(RegisterRefusal::LineageIncomplete {
                            detail: format!("duplicate reunite input {inp}"),
                        });
                    }
                    let u = self.ensure_unit_actionable_custody(inp)?.clone();
                    if let CustodyState::InTransfer { .. } = u.custody {
                        return Err(RegisterRefusal::UnilateralCustodyLeg {
                            unit: inp,
                            detail: "cannot reunite unit while a bilateral handoff is open"
                                .to_owned(),
                        });
                    }
                    if self.lineage_reaches(*output, inp) {
                        return Err(RegisterRefusal::LineageIncomplete {
                            detail: format!("cyclic lineage edge {inp} -> {output} refused"),
                        });
                    }
                    snaps.push(u);
                }
                let primary = &snaps[0];
                let (holder, location, ambient_since) = self.common_lineage_custody(&snaps, *at)?;
                let mut destination_digest = primary.destination_digest;
                for u in &snaps[1..] {
                    if u.form != primary.form {
                        return Err(RegisterRefusal::InvalidInput {
                            cell: RegisterCellKind::Custody,
                            detail: "reunion inputs must have the same remains form".to_owned(),
                        });
                    }
                    destination_digest = Self::merge_destination(destination_digest, u)?;
                }
                for &inp in inputs {
                    if let Some(u) = self.units.get_mut(&inp) {
                        u.transition(CustodyState::Consumed { by: *event_id }, *at);
                    }
                    self.lineage_children.entry(inp).or_default().insert(*output);
                }
                self.units.insert(
                    *output,
                    ProjectedRemainsUnit {
                        unit: *output,
                        provider_case: primary.provider_case,
                        decedent: primary.decedent,
                        form: primary.form,
                        tag: *output_tag,
                        origin_event: *event_id,
                        origin_at: *at,
                        custody_since: *at,
                        holding_breach: None,
                        container_id: None,
                        destination_digest,
                        stage2_verified: false,
                        container_changed_at: None,
                        stage2_evidence: None,
                        tag_history: TagHistory::default(),
                        custody: CustodyState::InCustody {
                            holder,
                            location,
                            ambient_since,
                        },
                        observation_count: 0,
                        observation_mismatches: 0,
                        authorization_count: 0,
                    },
                );
                Ok("custody_units_reunited")
            }
            CustodyEvent::RecordLineageEdge {
                event_id,
                parent,
                child,
                at,
                ..
            } => {
                if !self.lineage_events_seen.insert(*event_id) {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("duplicate lineage event id {event_id}"),
                    });
                }
                let (Some(source), Some(output)) = (self.units.get(parent), self.units.get(child))
                else {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!(
                            "lineage edge {parent} -> {child} references unknown remains unit"
                        ),
                    });
                };
                // A provenance link can span provider episodes, but M0 admits
                // no batch that could connect two different decedents.
                if source.decedent != output.decedent {
                    return Err(RegisterRefusal::UnauthorizedCommingling {
                        detail: format!(
                            "lineage edge {parent} -> {child} connects different decedents"
                        ),
                    });
                }
                // A provenance record can refer to an older container. Both
                // endpoints must already exist at the recorded link instant.
                if *at < source.origin_at || *at < output.origin_at {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("lineage edge {parent} -> {child} predates an endpoint"),
                    });
                }
                if parent == child || self.lineage_reaches(*child, *parent) {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("lineage cycle insert {parent} -> {child} refused (DAG)"),
                    });
                }
                self.lineage_children
                    .entry(*parent)
                    .or_default()
                    .insert(*child);
                Ok("custody_lineage_edge_recorded")
            }
            CustodyEvent::ChangeContainer {
                event_id,
                unit,
                from_container,
                to_container,
                expected_tag,
                new_tag,
                at,
                ..
            } => {
                if !self.lineage_events_seen.insert(*event_id) {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("duplicate lineage event id {event_id}"),
                    });
                }
                let u = self.ensure_unit_actionable_custody(*unit)?;
                if matches!(u.custody, CustodyState::InTransfer { .. }) {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: "cannot change the container or tag while a bilateral handoff is open"
                            .to_owned(),
                    });
                }
                if u.tag != *expected_tag {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!(
                            "container change tag mismatch on {unit}: expected {}",
                            u.tag
                        ),
                    });
                }
                if u.container_id != *from_container {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!(
                            "container mismatch on {unit}: expected {:?}, found {:?}",
                            from_container, u.container_id
                        ),
                    });
                }
                u.require_physical_at(*at)?;
                u.require_timely(*at, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS)?;
                let u_mut = self.units.get_mut(unit).expect("checked");
                u_mut.tag_history.replace(u_mut.tag, *new_tag, *at);
                u_mut.container_id = Some(*to_container);
                u_mut.container_changed_at = Some(*at);
                u_mut.tag = *new_tag;
                // The prior scan attested the old container/tag. A later irreversible
                // disposition must verify the replacement at the unit again.
                u_mut.stage2_verified = false;
                u_mut.stage2_evidence = None;
                Ok("custody_container_changed")
            }
            CustodyEvent::RecordGiveLeg {
                leg_id,
                occurrence,
                unit,
                from_holder,
                to_holder,
                tag,
                from_location,
                countersign_by,
                at,
            } => {
                if from_holder == to_holder {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: "bilateral Give leg requires distinct giver and receiver roles"
                            .to_owned(),
                    });
                }
                if countersign_by.as_micros() <= at.as_micros() {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: "countersign_by deadline must strictly exceed Give timestamp"
                            .to_owned(),
                    });
                }
                let u = self.ensure_unit_actionable_custody(*unit)?.clone();
                if u.tag != *tag {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!(
                            "Give leg TagDigest mismatch on {unit} (possible token swap)"
                        ),
                    });
                }
                let (cur_holder, cur_loc, ambient_since) = match &u.custody {
                    CustodyState::InCustody {
                        holder,
                        location,
                        ambient_since,
                    } => (holder, *location, *ambient_since),
                    CustodyState::InTransfer { .. } => {
                        return Err(RegisterRefusal::UnilateralCustodyLeg {
                            unit: *unit,
                            detail: format!(
                                "unit {unit} already InTransfer; cannot open second Give leg"
                            ),
                        });
                    }
                    _ => unreachable!("checked above"),
                };
                if cur_holder != from_holder || cur_loc != *from_location {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!(
                            "Give leg holder/location does not match attested custody of {unit}"
                        ),
                    });
                }
                if *at < u.physical_since() {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!("Give leg predates current custody or container on {unit}"),
                    });
                }
                u.require_timely(*at, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS)?;
                self.retain_leg(
                    *leg_id,
                    *unit,
                    ProjectedCustodyLeg::Give {
                        case: u.provider_case,
                        occurrence: *occurrence,
                        unit: *unit,
                        tag: *tag,
                        at: *at,
                    },
                )?;
                let u_mut = self.units.get_mut(unit).expect("checked");
                u_mut.transition(CustodyState::InTransfer {
                    from_holder: from_holder.clone(),
                    to_holder: to_holder.clone(),
                    give_leg: *leg_id,
                    occurrence: *occurrence,
                    location: *from_location,
                    given_at: *at,
                    countersign_by: *countersign_by,
                    ambient_since,
                }, *at);
                Ok("custody_give_leg_recorded")
            }
            CustodyEvent::RecordReceiveLeg {
                leg_id,
                occurrence,
                unit,
                receiver_holder,
                tag,
                to_location,
                at,
            } => {
                let u = self.ensure_unit_actionable_custody(*unit)?.clone();
                if u.tag != *tag {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!(
                            "Receive leg TagDigest mismatch on {unit} (possible token swap)"
                        ),
                    });
                }
                let CustodyState::InTransfer {
                    ref to_holder,
                    give_leg,
                    occurrence: expected_occ,
                    location: prev_loc,
                    given_at,
                    countersign_by,
                    ambient_since: prev_ambient,
                    ..
                } = u.custody
                else {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!(
                            "Receive leg for {unit} refused: no matching open Give leg"
                        ),
                    });
                };
                if expected_occ != *occurrence || to_holder != receiver_holder {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!(
                            "Receive leg occurrence/receiver does not match open Give leg on {unit}"
                        ),
                    });
                }
                // Append order cannot establish event time. Match the signed
                // ledger before changing occupancy or discharging a clock.
                if *at < given_at {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: "Receive timestamp precedes the open Give leg".to_owned(),
                    });
                }
                if at.as_micros() > countersign_by.as_micros() {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!(
                            "Receive leg arrived past countersign_by window on {unit}; unit requires CustUnknown investigation"
                        ),
                    });
                }
                let expected = ProjectedCustodyLeg::Give {
                    case: u.provider_case,
                    occurrence: expected_occ,
                    unit: *unit,
                    tag: u.tag,
                    at: given_at,
                };
                if self.custody_legs.get(&give_leg) != Some(&expected) {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!(
                            "open Give leg {give_leg} lacks matching evidence on {unit}"
                        ),
                    });
                }
                let handoff = UnitHandoff::new(*unit, *unit, u.tag, *tag, give_leg, *leg_id)
                    .map_err(|_| RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!("Give and Receive cannot share custody leg {give_leg}"),
                    })?;
                let already_refrig_same_site =
                    prev_loc.refrigerated && prev_loc.site == to_location.site;
                self.check_cooler_capacity_for_admission(*to_location, already_refrig_same_site)?;
                let next_ambient = Self::next_ambient(prev_ambient, to_location.refrigerated, *at)?;
                self.retain_leg(
                    *leg_id,
                    *unit,
                    ProjectedCustodyLeg::Receive {
                        case: u.provider_case,
                        occurrence: *occurrence,
                        handoff,
                        at: *at,
                    },
                )?;
                let u_mut = self.units.get_mut(unit).expect("checked");
                u_mut.record_evidence(CustodyState::InCustody {
                    holder: receiver_holder.clone(),
                    location: *to_location,
                    ambient_since: next_ambient,
                }, *at)?;
                Ok("custody_receive_leg_recorded")
            }
            CustodyEvent::MoveStorage {
                unit,
                holder,
                tag,
                to_location,
                holding_limit_hours,
                at,
            } => {
                let u = self.ensure_unit_actionable_custody(*unit)?.clone();
                if u.tag != *tag {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!("storage move TagDigest mismatch on {unit}"),
                    });
                }
                let (cur_holder, cur_loc, cur_ambient) = match &u.custody {
                    CustodyState::InCustody {
                        holder,
                        location,
                        ambient_since,
                    } => (holder, *location, *ambient_since),
                    CustodyState::InTransfer { .. } => {
                        return Err(RegisterRefusal::UnilateralCustodyLeg {
                            unit: *unit,
                            detail: format!("cannot move storage on {unit} while InTransfer"),
                        });
                    }
                    _ => unreachable!("checked"),
                };
                if cur_holder != holder {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!(
                            "storage move holder does not match attested custodian of {unit}"
                        ),
                    });
                }
                u.require_physical_at(*at)?;
                u.require_timely(*at, *holding_limit_hours)?;
                let already_refrig_same_site =
                    cur_loc.refrigerated && cur_loc.site == to_location.site;
                self.check_cooler_capacity_for_admission(*to_location, already_refrig_same_site)?;
                let next_ambient = Self::next_ambient(cur_ambient, to_location.refrigerated, *at)?;
                let u_mut = self.units.get_mut(unit).expect("checked");
                u_mut.transition(CustodyState::InCustody {
                    holder: holder.clone(),
                    location: *to_location,
                    ambient_since: next_ambient,
                }, *at);
                Ok("custody_storage_moved")
            }
            CustodyEvent::RecordStage2Identity {
                unit,
                tag,
                act_ref,
                at,
            } => {
                let u = self.ensure_unit_actionable_custody(*unit)?;
                if u.tag != *tag {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!(
                            "Stage-2 identity scan TagDigest mismatch on {unit} (token swap)"
                        ),
                    });
                }
                if let Some(disc) = self.discrepancies.values().find(|d| {
                    d.unit == *unit && d.blocks_identity() && d.blocks_at(*at)
                }) {
                    return Err(RegisterRefusal::OpenIdentityDiscrepancy {
                        unit: *unit,
                        discrepancy_id: disc.id,
                    });
                }
                if *at < u.current_container_since() {
                    return Err(RegisterRefusal::DispositionPreconditionIndeterminate {
                        unit: *unit,
                        detail: format!("stage-2 scan predates the current container on {unit}"),
                    });
                }
                // A later repeat cannot invalidate an earlier qualifying scan.
                // Equal timestamps retain the first witness in replay order.
                let Some(current) = self.units.get_mut(unit) else {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("stage-2 scan cites unknown unit {unit}"),
                    });
                };
                if current.stage2_evidence.is_none_or(|(scan, _)| *at < scan) {
                    current.stage2_evidence = Some((*at, *act_ref));
                }
                current.tag_history.verify(*at, *act_ref);
                current.stage2_verified = true;
                Ok("custody_stage2_identity_verified")
            }
            CustodyEvent::OpenObjection {
                objection_id,
                provider_case,
                at,
            } => {
                if !self.cases.contains_key(provider_case) {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!("objection cites unknown case {provider_case}"),
                    });
                }
                if self.objections.contains_key(objection_id) {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!("duplicate objection id {objection_id}"),
                    });
                }
                self.objections.insert(
                    *objection_id,
                    ProjectedObjection {
                        provider_case: *provider_case,
                        opened_at: *at,
                        resolution: None,
                    },
                );
                self.open_objections
                    .entry(*provider_case)
                    .or_default()
                    .insert(*objection_id);
                Ok("custody_objection_opened")
            }
            CustodyEvent::ResolveObjection {
                objection_id,
                provider_case,
                act_ref,
                at,
            } => {
                let missing = || RegisterRefusal::CustodyConservation {
                    cell: RegisterCellKind::Custody,
                    detail: format!("no open objection {objection_id} on case {provider_case}"),
                };
                let objection = self
                    .objections
                    .get_mut(objection_id)
                    .filter(|o| o.provider_case == *provider_case && o.resolution.is_none())
                    .ok_or_else(missing)?;
                if *at < objection.opened_at {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!("resolution precedes opening of objection {objection_id}"),
                    });
                }
                let open = self
                    .open_objections
                    .get_mut(provider_case)
                    .ok_or_else(missing)?;
                if !open.remove(objection_id) {
                    return Err(missing());
                }
                objection.resolution = Some((*at, *act_ref));
                Ok("custody_objection_resolved")
            }
            CustodyEvent::OpenDiscrepancy {
                discrepancy_id,
                kind,
                unit,
                at,
            } => {
                if !self.units.contains_key(unit) {
                    return Err(RegisterRefusal::LineageIncomplete {
                        detail: format!("discrepancy cites unknown unit {unit}"),
                    });
                }
                if self.discrepancies.contains_key(discrepancy_id) {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!("duplicate discrepancy id {discrepancy_id}"),
                    });
                }
                if matches!(kind, DiscrepancyKind::RestoreGap)
                    && let Some(u) = self.units.get_mut(unit)
                {
                    let last_attested = match &u.custody {
                        CustodyState::InCustody {
                            holder, location, ambient_since,
                        } => Some((holder.clone(), *location, CustodyLegId::mint(0), *ambient_since)),
                        CustodyState::InTransfer {
                            from_holder,
                            location,
                            give_leg,
                            ambient_since,
                            ..
                        } => Some((from_holder.clone(), *location, *give_leg, *ambient_since)),
                        // Additional evidence must not replace an unresolved unit's last
                        // attested holder/location, nor resurrect a consumed or released unit.
                        // The discrepancy itself remains appended for investigation.
                        _ => None,
                    };
                    if let Some((last_holder, last_location, last_leg, last_ambient_since)) = last_attested {
                        u.require_physical_at(*at)?;
                        u.record_evidence(CustodyState::CustodyUnknown {
                            since: *at,
                            last_holder,
                            last_location,
                            last_leg,
                            investigation: *discrepancy_id,
                            last_ambient_since,
                        }, *at)?;
                    }
                }
                self.discrepancies.insert(
                    *discrepancy_id,
                    ProjectedDiscrepancy {
                        id: *discrepancy_id,
                        kind: *kind,
                        unit: *unit,
                        opened_at: *at,
                        closed_by_act: None,
                        closed_at: None,
                    },
                );
                Ok("custody_discrepancy_opened")
            }
            CustodyEvent::CloseDiscrepancy {
                discrepancy_id,
                unit,
                restored_holder,
                restored_location,
                act_ref,
                at,
            } => {
                let missing = || RegisterRefusal::CustodyConservation {
                    cell: RegisterCellKind::Custody,
                    detail: format!("cannot close unknown discrepancy {discrepancy_id}"),
                };
                let d = self.discrepancies.get(discrepancy_id).ok_or_else(missing)?;
                if d.unit != *unit || d.closed_by_act.is_some() {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!(
                            "discrepancy {discrepancy_id} already closed or unit mismatch"
                        ),
                    });
                }
                if *at < d.opened_at {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!("closure precedes opening of discrepancy {discrepancy_id}"),
                    });
                }
                let recovered_custody = if let Some(u) = self.units.get(unit)
                    && let CustodyState::CustodyUnknown {
                        since,
                        last_holder,
                        last_location,
                        last_leg,
                        last_ambient_since,
                        ..
                    } = &u.custody
                    && matches!(d.kind, DiscrepancyKind::RestoreGap | DiscrepancyKind::UnilateralLeg)
                {
                    u.require_physical_at(*at)?;
                    let holder = restored_holder.clone().unwrap_or_else(|| last_holder.clone());
                    let loc = restored_location.unwrap_or(*last_location);
                    let already_refrig_same_site =
                        last_location.refrigerated && last_location.site == loc.site;
                    self.check_cooler_capacity_for_admission(loc, already_refrig_same_site)?;

                    // One closure never discharges a second unresolved custody gap. Keep the
                    // reconciled last evidence, and require a performed closure for each gap.
                    let next_gap = self.discrepancies.values().find(|other| {
                        other.unit == *unit
                            && other.id != *discrepancy_id
                            && other.closed_by_act.is_none()
                            && matches!(
                                other.kind,
                                DiscrepancyKind::RestoreGap | DiscrepancyKind::UnilateralLeg
                            )
                    });
                    Some(match next_gap {
                        Some(other) => CustodyState::CustodyUnknown {
                            since: *since,
                            last_holder: holder,
                            last_location: loc,
                            last_leg: *last_leg,
                            investigation: other.id,
                            // Partial reconciliation cannot discharge a clock. A newly
                            // attested ambient location does start one, even while another
                            // custody gap remains unresolved.
                            last_ambient_since: if loc.refrigerated {
                                *last_ambient_since
                            } else {
                                Self::next_ambient(*last_ambient_since, false, *at)?
                            },
                        },
                        None => CustodyState::InCustody {
                            holder,
                            location: loc,
                            ambient_since: Self::next_ambient(*last_ambient_since, loc.refrigerated, *at)?,
                        },
                    })
                } else {
                    None
                };
                let closed = self
                    .discrepancies
                    .get_mut(discrepancy_id)
                    .ok_or_else(missing)?;
                closed.closed_by_act = Some(*act_ref);
                closed.closed_at = Some(*at);
                if let Some(custody) = recovered_custody {
                    self.units.get_mut(unit).expect("checked").record_evidence(custody, *at)?;
                }
                Ok("custody_discrepancy_closed")
            }
            CustodyEvent::MarkTransferExpired {
                unit,
                discrepancy_id,
                at,
            } => {
                let u = self.ensure_unit_actionable_custody(*unit)?.clone();
                let (from_holder, location, give_leg, countersign_by, last_ambient_since) = match &u.custody {
                    CustodyState::InTransfer {
                        from_holder,
                        location,
                        give_leg,
                        countersign_by,
                        ambient_since,
                        ..
                    } => (from_holder.clone(), *location, *give_leg, *countersign_by, *ambient_since),
                    _ => {
                        return Err(RegisterRefusal::UnilateralCustodyLeg {
                            unit: *unit,
                            detail: format!("unit {unit} is not InTransfer"),
                        });
                    }
                };
                if at.as_micros() <= countersign_by.as_micros() {
                    return Err(RegisterRefusal::UnilateralCustodyLeg {
                        unit: *unit,
                        detail: format!("transfer window on {unit} has not yet expired"),
                    });
                }
                if self.discrepancies.contains_key(discrepancy_id) {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!("duplicate discrepancy id {discrepancy_id}"),
                    });
                }
                self.discrepancies.insert(
                    *discrepancy_id,
                    ProjectedDiscrepancy {
                        id: *discrepancy_id,
                        kind: DiscrepancyKind::UnilateralLeg,
                        unit: *unit,
                        opened_at: *at,
                        closed_by_act: None,
                        closed_at: None,
                    },
                );
                let u_mut = self.units.get_mut(unit).expect("checked");
                u_mut.record_evidence(CustodyState::CustodyUnknown {
                    since: *at,
                    last_holder: from_holder,
                    last_location: location,
                    last_leg: give_leg,
                    investigation: *discrepancy_id,
                    last_ambient_since,
                }, *at)?;
                Ok("custody_transfer_expired_to_unknown")
            }
            CustodyEvent::ReleaseToDisposition {
                unit,
                tag,
                to_role,
                destination_digest,
                holding_limit_hours,
                at,
                ..
            } => {
                let u = self.ensure_unit_actionable_custody(*unit)?.clone();
                match &u.custody {
                    CustodyState::InCustody { .. } => {}
                    CustodyState::InTransfer { .. } => {
                        return Err(RegisterRefusal::UnilateralCustodyLeg {
                            unit: *unit,
                            detail: format!("cannot release {unit} while a bilateral leg is open"),
                        });
                    }
                    _ => unreachable!("checked"),
                };
                if u.tag != *tag {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!(
                            "release TagDigest mismatch on {unit} (token swap prevented)"
                        ),
                    });
                }
                self.check_irreversible_holds(&u, *at, IrreversibleStep::Disposition)?;
                if let Some(expected_dest) = u.destination_digest
                    && expected_dest != *destination_digest
                {
                    return Err(RegisterRefusal::UnitRecipientMismatch {
                        unit: *unit,
                        detail: format!(
                            "release destination digest disagrees with unit DestinationConstraint on {unit}"
                        ),
                    });
                }
                u.require_physical_at(*at)?;
                u.require_timely(*at, *holding_limit_hours)?;
                self.units.get_mut(unit).expect("checked").transition(CustodyState::Released {
                    to_role: to_role.clone(),
                    destination_digest: *destination_digest,
                }, *at);
                Ok("custody_unit_released")
            }
            CustodyEvent::InterUnit {
                unit,
                space,
                tag,
                holding_limit_hours,
                at,
                ..
            } => {
                let u = self.ensure_unit_actionable_custody(*unit)?.clone();
                match &u.custody {
                    CustodyState::InCustody { .. } => {}
                    CustodyState::InTransfer { .. } => {
                        return Err(RegisterRefusal::UnilateralCustodyLeg {
                            unit: *unit,
                            detail: format!("cannot inter {unit} while a bilateral leg is open"),
                        });
                    }
                    _ => unreachable!("checked"),
                };
                if u.tag != *tag {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!("interment TagDigest mismatch on {unit}"),
                    });
                }
                self.check_irreversible_holds(&u, *at, IrreversibleStep::Disposition)?;
                u.require_physical_at(*at)?;
                u.require_timely(*at, *holding_limit_hours)?;
                self.units.get_mut(unit).expect("checked")
                    .transition(CustodyState::Interred { space: *space }, *at);
                Ok("custody_unit_interred")
            }
            CustodyEvent::RecordObservation {
                unit, observed_tag, at, ..
            } => {
                let u = self.units.get_mut(unit).ok_or_else(|| {
                    RegisterRefusal::LineageIncomplete {
                        detail: format!("observation cites unknown unit {unit}"),
                    }
                })?;
                u.tag_history.observe(u.tag, *observed_tag, *at);
                // Frozen counts compare against the tag at append. The interlock
                // above uses the tag bound at the time of the reading.
                u.observation_count = u.observation_count.saturating_add(1);
                if u.tag != *observed_tag {
                    u.observation_mismatches = u.observation_mismatches.saturating_add(1);
                }
                // ADR-CUST-01 / INV-CUST-3: observations NEVER mutate `CustodyState`.
                Ok("custody_observation_recorded")
            }
            CustodyEvent::RecordAuthorization {
                provider_case,
                unit,
                ..
            } => {
                if !self.cases.contains_key(provider_case) {
                    return Err(RegisterRefusal::CustodyConservation {
                        cell: RegisterCellKind::Custody,
                        detail: format!("authorization cites unknown case {provider_case}"),
                    });
                }
                let u = self.units.get_mut(unit).ok_or_else(|| {
                    RegisterRefusal::LineageIncomplete {
                        detail: format!("authorization cites unknown unit {unit}"),
                    }
                })?;
                if u.provider_case != *provider_case {
                    return Err(RegisterRefusal::IdentityChainBroken {
                        detail: format!(
                            "authorization case {provider_case} does not match unit {unit} case {}",
                            u.provider_case
                        ),
                    });
                }
                u.authorization_count = u.authorization_count.saturating_add(1);
                // ADR-CUST-01 / INV-CUST-3: authorization alone NEVER advances `CustodyState`.
                Ok("custody_authorization_recorded")
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn intake_or_return_unit(
        &mut self,
        event_id: LineageEventId,
        unit: RemainsUnitId,
        provider_case: ProviderCaseId,
        decedent: TenantDecedentKey,
        form: RemainsForm,
        tag: TagDigest,
        location: CustodyLocation,
        holder: RoleId,
        destination_digest: Option<Digest32>,
        at: DcInstant,
    ) -> Result<(), RegisterRefusal> {
        let ep = self.cases.get(&provider_case).ok_or_else(|| {
            RegisterRefusal::CustodyConservation {
                cell: RegisterCellKind::Custody,
                detail: format!("cannot intake unit {unit}: case {provider_case} not open"),
            }
        })?;
        if ep.decedent != decedent {
            return Err(RegisterRefusal::IdentityChainBroken {
                detail: format!(
                    "intake decedent key disagrees with case {provider_case} decedent key"
                ),
            });
        }
        if !self.lineage_events_seen.insert(event_id) {
            return Err(RegisterRefusal::LineageIncomplete {
                detail: format!("duplicate lineage event id {event_id}"),
            });
        }
        if self.units.contains_key(&unit) {
            return Err(RegisterRefusal::CustodyConservation {
                cell: RegisterCellKind::Custody,
                detail: format!("duplicate RemainsUnitId {unit} on intake"),
            });
        }
        self.check_cooler_capacity_for_admission(location, false)?;
        let ambient_since = Self::next_ambient(None, location.refrigerated, at)?;
        self.units.insert(
            unit,
            ProjectedRemainsUnit {
                unit,
                provider_case,
                decedent,
                form,
                tag,
                origin_event: event_id,
                origin_at: at,
                custody_since: at,
                holding_breach: None,
                container_id: None,
                destination_digest,
                stage2_verified: false,
                container_changed_at: None,
                stage2_evidence: None,
                tag_history: TagHistory::default(),
                custody: CustodyState::InCustody {
                    holder,
                    location,
                    ambient_since,
                },
                observation_count: 0,
                observation_mismatches: 0,
                authorization_count: 0,
            },
        );
        Ok(())
    }

    fn apply_space_event(&mut self, ev: &SpaceEvent) -> Result<&'static str, RegisterRefusal> {
        // A right's ID is unique even across spaces and after cancellation.
        if let SpaceEvent::IssueRight { right, space, .. } = ev
            && self.rights.contains_key(right)
        {
            return Err(RegisterRefusal::RightDoubleIssue {
                space: *space,
                right: *right,
                detail: format!("duplicate RightId {right}"),
            });
        }
        let space = match ev {
            SpaceEvent::DevelopSpace { space, .. }
            | SpaceEvent::DesignateSaleable { space, .. }
            | SpaceEvent::IssueRight { space, .. }
            | SpaceEvent::RecordInterment { space, .. }
            | SpaceEvent::ImpairSpace { space, .. }
            | SpaceEvent::RestoreSpace { space, .. } => *space,
            SpaceEvent::CancelRight { right, at, .. } => {
                let Some(issued) = self.rights.get(right) else {
                    return self.apply_ordered_space_event(ev);
                };
                if *at < issued.issued_at
                    || self.trusts.values().any(|trust| {
                        trust
                            .latest_right_deposit
                            .get(right)
                            .is_some_and(|credit| credit > at)
                    })
                {
                    return Err(RegisterRefusal::SpaceNotSaleable {
                        space: issued.space,
                        detail: format!(
                            "cancellation of {right} precedes issue or a linked deposit"
                        ),
                    });
                }
                issued.space
            }
        };
        let at = ev.effective_at();
        if let Some(history) = self.spaces.get(&space).map(|s| &s.calendar)
            && history.last().is_some_and(|last| last.effective_at() > at)
        {
            // An earlier observation must satisfy its own prerequisites *and*
            // preserve every already accepted consequence on the same space.
            let mut calendar = history.clone();
            let index = calendar.partition_point(|past| past.effective_at() <= at);
            calendar.insert(index, ev.clone());
            let mut rebuilt = Self::new();
            for earlier in &calendar[..index] {
                rebuilt.apply_ordered_space_event(earlier)?;
            }
            let name = rebuilt.apply_ordered_space_event(ev)?;
            for later in &calendar[index + 1..] {
                rebuilt.apply_ordered_space_event(later)?;
            }
            let mut replacement = rebuilt.spaces.into_values().next().ok_or_else(|| {
                RegisterRefusal::SpaceNotSaleable {
                    space,
                    detail: "effective calendar has no developed space".to_owned(),
                }
            })?;
            replacement.calendar = calendar;
            self.spaces.insert(space, replacement);
            self.rights.extend(rebuilt.rights);
            return Ok(name);
        }
        let name = self.apply_ordered_space_event(ev)?;
        self.spaces
            .get_mut(&space)
            .ok_or_else(|| RegisterRefusal::SpaceNotSaleable {
                space,
                detail: "missing developed space after event".to_owned(),
            })?
            .calendar
            .push(ev.clone());
        Ok(name)
    }

    fn apply_ordered_space_event(
        &mut self,
        ev: &SpaceEvent,
    ) -> Result<&'static str, RegisterRefusal> {
        match ev {
            SpaceEvent::DevelopSpace {
                space,
                capacity,
                project_id,
                ..
            } => {
                if *capacity == 0 {
                    return Err(RegisterRefusal::InvalidInput {
                        cell: RegisterCellKind::Space,
                        detail: "developed space capacity must be >= 1".to_owned(),
                    });
                }
                if self.spaces.contains_key(space) {
                    return Err(RegisterRefusal::RightDoubleIssue {
                        space: *space,
                        right: RightId::mint(0),
                        detail: format!("space {space} already developed"),
                    });
                }
                self.spaces.insert(
                    *space,
                    ProjectedSpace {
                        space: *space,
                        capacity: *capacity,
                        project_id: *project_id,
                        saleable: false,
                        impaired: false,
                        active_right: None,
                        occupied_slots: BTreeMap::new(),
                        calendar: Vec::new(),
                    },
                );
                Ok("space_developed")
            }
            SpaceEvent::DesignateSaleable { space, .. } => {
                let s = self.spaces.get_mut(space).ok_or_else(|| {
                    RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "cannot designate undeveloped space saleable".to_owned(),
                    }
                })?;
                if s.impaired {
                    return Err(RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "cannot designate an impaired space".to_owned(),
                    });
                }
                s.saleable = true;
                Ok("space_designated_saleable")
            }
            SpaceEvent::IssueRight {
                right,
                space,
                holder,
                contract,
                slots,
                at,
                ..
            } => {
                let s = self.spaces.get_mut(space).ok_or_else(|| {
                    RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "space does not exist".to_owned(),
                    }
                })?;
                if !s.saleable || s.impaired {
                    return Err(RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "space is not designated saleable or is impaired".to_owned(),
                    });
                }
                if let Some(existing) = s.active_right {
                    return Err(RegisterRefusal::RightDoubleIssue {
                        space: *space,
                        right: existing,
                        detail: format!("space {space} already holds active right {existing}"),
                    });
                }
                if *slots == 0 || *slots > s.capacity {
                    return Err(RegisterRefusal::InterOverCapacity {
                        space: *space,
                        slot_index: *slots,
                        capacity: s.capacity,
                        detail: "right slot count outside space capacity".to_owned(),
                    });
                }
                s.active_right = Some(*right);
                self.rights.insert(
                    *right,
                    ProjectedRight {
                        right: *right,
                        space: *space,
                        holder: *holder,
                        contract: *contract,
                        slots: *slots,
                        used_slots: 0,
                        cancelled: false,
                        issued_at: *at,
                        cancelled_at: None,
                    },
                );
                Ok("space_right_issued")
            }
            SpaceEvent::RecordInterment {
                right,
                space,
                unit,
                slot_index,
                stage2_tag,
                at,
                ..
            } => {
                let r = self.rights.get_mut(right).ok_or_else(|| {
                    RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: format!("interment cites unknown right {right}"),
                    }
                })?;
                if !r.effective_at(*at) || r.space != *space {
                    return Err(RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: format!("right {right} cancelled or bound to another space"),
                    });
                }
                let s = self.spaces.get_mut(space).ok_or_else(|| {
                    RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "interment cites unknown space".to_owned(),
                    }
                })?;
                if s.impaired || s.active_right != Some(*right) {
                    return Err(RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "interment requires a serviceable space and its active right"
                            .to_owned(),
                    });
                }
                if *slot_index >= s.capacity
                    || r.used_slots >= r.slots
                    || s.occupied_slots.contains_key(slot_index)
                {
                    return Err(RegisterRefusal::InterOverCapacity {
                        space: *space,
                        slot_index: *slot_index,
                        capacity: s.capacity,
                        detail: "slot occupied or exceeds capacity".to_owned(),
                    });
                }
                s.occupied_slots.insert(*slot_index, (*unit, *stage2_tag));
                r.used_slots = r.used_slots.saturating_add(1);
                Ok("space_interment_recorded")
            }
            SpaceEvent::ImpairSpace { space, .. } => {
                let s = self.spaces.get_mut(space).ok_or_else(|| {
                    RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "cannot impair unknown space".to_owned(),
                    }
                })?;
                s.impaired = true;
                Ok("space_impaired")
            }
            SpaceEvent::RestoreSpace { space, .. } => {
                let s = self.spaces.get_mut(space).ok_or_else(|| {
                    RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "cannot restore unknown space".to_owned(),
                    }
                })?;
                if !s.impaired {
                    return Err(RegisterRefusal::SpaceNotSaleable {
                        space: *space,
                        detail: "restoration requires prior impairment".to_owned(),
                    });
                }
                s.impaired = false;
                Ok("space_restored")
            }
            SpaceEvent::CancelRight { right, at, .. } => {
                let r = self.rights.get_mut(right).ok_or_else(|| {
                    RegisterRefusal::SpaceNotSaleable {
                        space: SpaceId::new(
                            SiteId::mint(0),
                            fdcare_core::ids::SectionId::mint(0),
                            0,
                        ),
                        detail: format!("cannot cancel unknown right {right}"),
                    }
                })?;
                if r.used_slots > 0 || r.cancelled {
                    return Err(RegisterRefusal::InterOverCapacity {
                        space: r.space,
                        slot_index: r.used_slots,
                        capacity: r.slots,
                        detail: "cannot cancel a used or already-cancelled right".to_owned(),
                    });
                }
                let space_id = r.space;
                r.cancelled = true;
                r.cancelled_at = Some(*at);
                if let Some(s) = self.spaces.get_mut(&space_id)
                    && s.active_right == Some(*right)
                {
                    s.active_right = None;
                }
                Ok("space_right_cancelled")
            }
        }
    }

    fn apply_contract_event(
        &mut self,
        ev: &ContractEvent,
    ) -> Result<&'static str, RegisterRefusal> {
        match ev {
            ContractEvent::ExecuteContract {
                contract,
                operator,
                purchaser,
                beneficiary,
                edition,
                price_list,
                contract_total,
                cohort,
                at,
                ..
            } => {
                validate_cohort_key_no_pii(*contract, cohort)?;
                if self.contracts.contains_key(contract) {
                    return Err(RegisterRefusal::PaymentAllocationInvalid {
                        contract: *contract,
                        detail: format!("duplicate ContractId {contract}"),
                    });
                }
                self.contracts.insert(
                    *contract,
                    ProjectedContract {
                        contract: *contract,
                        operator: *operator,
                        purchaser: *purchaser,
                        beneficiary: *beneficiary,
                        edition: edition.clone(),
                        price_list: *price_list,
                        contract_total: contract_total.clone(),
                        cohort: cohort.clone(),
                        status: ContractStatusTag::Open,
                        executed_at: *at,
                        status_at: *at,
                        last_payment_at: None,
                        payments_minor_total: 0,
                        payment_ids: BTreeSet::new(),
                        matched_case: None,
                        matched_at: None,
                        maturity_evidence: None,
                    },
                );
                Ok("contract_executed")
            }
            ContractEvent::RecordPayment {
                contract,
                payment_id,
                amount,
                at,
                ..
            } => {
                let c = self.contracts.get_mut(contract).ok_or_else(|| {
                    RegisterRefusal::PaymentAllocationInvalid {
                        contract: *contract,
                        detail: format!("payment cites unknown contract {contract}"),
                    }
                })?;
                if c.status.terminal() || c.status == ContractStatusTag::PaidUp {
                    return Err(c.invalid_allocation("contract is terminal or already paid up"));
                }
                c.validate_effective_time(*at)?;
                if amount.unit() != c.contract_total.unit() {
                    return Err(RegisterRefusal::PaymentAllocationInvalid {
                        contract: *contract,
                        detail: "payment currency unit disagrees with contract currency".to_owned(),
                    });
                }
                if c.payment_ids.contains(payment_id) {
                    return Err(RegisterRefusal::PaymentAllocationInvalid {
                        contract: *contract,
                        detail: format!("duplicate payment_id {payment_id} on {contract}"),
                    });
                }
                c.payments_minor_total = c
                    .payments_minor_total
                    .checked_add(amount.mantissa())
                    .ok_or_else(|| RegisterRefusal::PaymentAllocationInvalid {
                        contract: *contract,
                        detail: "payment total overflow".to_owned(),
                    })?;
                c.payment_ids.insert(*payment_id);
                c.last_payment_at = Some(*at);
                Ok("contract_payment_recorded")
            }
            ContractEvent::ObserveSimMaturity(evidence) => {
                let contract = evidence.contract;
                let reused = self.contracts.values().any(|other| {
                    other
                        .maturity_evidence
                        .is_some_and(|prior| prior.act_ref == evidence.act_ref)
                });
                let c = self.contracts.get_mut(&contract).ok_or_else(|| {
                    RegisterRefusal::PaymentAllocationInvalid {
                        contract,
                        detail: "maturity evidence cites an unknown contract".into(),
                    }
                })?;
                if c.status.terminal() || c.matched_case.is_some() || c.maturity_evidence.is_some()
                {
                    return Err(c.invalid_allocation("terminal or already associated contract"));
                }
                c.check_case(&self.cases, evidence, evidence.performed_at)?;
                if reused {
                    return Err(c.missing_match("the performed reference is already bound"));
                }
                c.maturity_evidence = Some(*evidence);
                Ok("sim_maturity_evidence_observed")
            }
            ContractEvent::RecordMaturityMatch {
                contract,
                provider_case,
                decedent,
                occurrence,
                attested_act_ref,
                at,
            } => {
                let c = self.contracts.get_mut(contract).ok_or_else(|| {
                    RegisterRefusal::PaymentAllocationInvalid {
                        contract: *contract,
                        detail: format!("maturity match cites unknown contract {contract}"),
                    }
                })?;
                if c.status.terminal() || c.matched_case.is_some() {
                    return Err(c.invalid_allocation("terminal or already matched contract"));
                }
                let Some(evidence) = c.maturity_evidence else {
                    return Err(c.missing_match("missing performed MaturityMatchAttested evidence"));
                };
                c.check_case(&self.cases, &evidence, *at)?;
                if *attested_act_ref != Some(evidence.act_ref)
                    || *provider_case != evidence.provider_case
                    || *decedent != evidence.decedent
                    || *occurrence != evidence.occurrence
                    || *at < evidence.performed_at
                {
                    return Err(c.missing_match(
                        "match not supported by this performed act at the effective instant",
                    ));
                }
                c.validate_effective_time(*at)?;
                c.matched_case = Some(*provider_case);
                c.matched_at = Some(*at);
                c.status = ContractStatusTag::Matured;
                c.status_at = *at;
                Ok("contract_maturity_matched")
            }
            ContractEvent::UpdateStatus {
                contract,
                status,
                at,
                ..
            } => {
                let c = self.contracts.get_mut(contract).ok_or_else(|| {
                    RegisterRefusal::PaymentAllocationInvalid {
                        contract: *contract,
                        detail: format!("status update cites unknown contract {contract}"),
                    }
                })?;
                if *status == ContractStatusTag::Matured {
                    return Err(
                        c.missing_match("only the specific performed match can mature a contract")
                    );
                }
                if !c.status.permits_update(*status) {
                    return Err(c.invalid_allocation(format!(
                        "invalid transition {:?} -> {status:?}",
                        c.status
                    )));
                }
                c.validate_effective_time(*at)?;
                if *status == ContractStatusTag::Fulfilled {
                    // This operation addresses only the immutable matched episode.
                    let Some(evidence) = &c.maturity_evidence else {
                        return Err(c.missing_match("fulfilment requires retained evidence"));
                    };
                    c.check_case(&self.cases, evidence, *at)?;
                    if c.matched_case != Some(evidence.provider_case)
                        || !c
                            .matched_at
                            .is_some_and(|t| evidence.performed_at <= t && t <= *at)
                    {
                        return Err(c.missing_match("no effective match for this fulfilment"));
                    }
                }
                if status.terminal()
                    && let Some(t) = self.trusts.values().find(|t| {
                        t.latest_contract_deposit
                            .get(contract)
                            .is_some_and(|last| last > at)
                    })
                {
                    return Err(RegisterRefusal::TrustDepositShort {
                        trust: t.trust,
                        detail: "termination would orphan an accepted deposit".to_owned(),
                    });
                }
                c.status = *status;
                c.status_at = *at;
                Ok("contract_status_updated")
            }
        }
    }

    fn apply_trust_event(&mut self, ev: &TrustEvent) -> Result<&'static str, RegisterRefusal> {
        // These mutations are transactional in apply_payload. Track activity
        // separately from the net balance, which can return to zero.
        if let TrustEvent::RecordIncomeOrGain { trust, .. }
        | TrustEvent::RecordWithdrawal { trust, .. }
        | TrustEvent::RecordDistribution { trust, .. }
        | TrustEvent::RecordRefund { trust, .. } = ev
            && let Some(t) = self.trusts.get_mut(trust)
        {
            t.has_postings = true;
        }
        let event = match ev {
            TrustEvent::EstablishTrust {
                trust,
                kind,
                site,
                edition,
                trustee_role,
                currency,
                at,
            } => {
                if self.trusts.contains_key(trust) {
                    return Err(RegisterRefusal::TrustDepositShort {
                        trust: *trust,
                        detail: format!("duplicate TrustId {trust}"),
                    });
                }
                self.trusts.insert(
                    *trust,
                    ProjectedTrust {
                        trust: *trust,
                        kind: *kind,
                        site: *site,
                        edition: edition.clone(),
                        trustee_role: trustee_role.clone(),
                        currency: currency.clone(),
                        established_at: *at,
                        has_postings: false,
                        construction_project: None,
                        principal_minor: 0,
                        latest_right_deposit: BTreeMap::new(),
                        latest_contract_deposit: BTreeMap::new(),
                        income_minor: 0,
                        distributions_minor: 0,
                        withdrawals_minor: 0,
                        refunds_minor: 0,
                        postings: Vec::new(),
                    },
                );
                Ok("trust_established")
            }
            TrustEvent::RecordDeposit { .. } => self.record_deposit(ev),
            TrustEvent::RecordIncomeOrGain {
                trust,
                signed_amount,
                at,
                ..
            } => {
                let t = self.trusts.get_mut(trust).ok_or_else(|| {
                    RegisterRefusal::TrustDepositShort {
                        trust: *trust,
                        detail: format!("income cites unknown trust {trust}"),
                    }
                })?;
                if signed_amount.unit() != &t.currency {
                    return Err(RegisterRefusal::TrustDepositShort {
                        trust: *trust,
                        detail: "income currency disagrees with trust currency".to_owned(),
                    });
                }
                t.income_minor = t
                    .income_minor
                    .checked_add(signed_amount.mantissa())
                    .ok_or_else(|| RegisterRefusal::TrustDepositShort {
                        trust: *trust,
                        detail: "trust income overflow".to_owned(),
                    })?;
                t.post(*at, TrustPostingKind::Income, signed_amount.mantissa());
                Ok("trust_income_recorded")
            }
            TrustEvent::RecordWithdrawal {
                trust, amount, at, ..
            } => {
                self.record_debit(*trust, amount, *at, Debit::Withdrawal)?;
                Ok("trust_withdrawal_recorded")
            }
            TrustEvent::RecordDistribution {
                trust, amount, at, ..
            } => {
                self.record_debit(*trust, amount, *at, Debit::Distribution)?;
                Ok("trust_distribution_recorded")
            }
            TrustEvent::RecordRefund {
                trust, amount, at, ..
            } => {
                self.record_debit(*trust, amount, *at, Debit::Refund)?;
                Ok("trust_refund_recorded")
            }
        }?;
        // Every derived amount stays representable on every state the register reaches; the
        // transition is refused, on its transactional clone, before one is not.
        let trust = match ev {
            TrustEvent::EstablishTrust { trust, .. }
            | TrustEvent::RecordDeposit { trust, .. }
            | TrustEvent::RecordIncomeOrGain { trust, .. }
            | TrustEvent::RecordWithdrawal { trust, .. }
            | TrustEvent::RecordDistribution { trust, .. }
            | TrustEvent::RecordRefund { trust, .. } => *trust,
        };
        if let Some(t) = self.trusts.get(&trust)
            && (t.checked_balance_minor().is_none() || t.checked_spendable_minor().is_none())
        {
            return Err(RegisterRefusal::TrustDepositShort {
                trust,
                detail: "trust balance or spendable amount would overflow".to_owned(),
            });
        }
        Ok(event)
    }

    /// One source-of-funds rule for every debit: the amount must fit what
    /// [`ProjectedTrust::checked_spendable_minor`] leaves, and what
    /// [`ProjectedTrust::checked_spendable_at`] leaves at its own instant and at every later debit's,
    /// or the debit refuses 142.
    fn record_debit(
        &mut self,
        trust: TrustId,
        amount: &PositiveMoney,
        at: DcInstant,
        debit: Debit,
    ) -> Result<(), RegisterRefusal> {
        let what = match debit {
            Debit::Withdrawal => "withdrawal",
            Debit::Distribution => "distribution",
            Debit::Refund => "refund",
        };
        let refuse = |detail: String| RegisterRefusal::PrincipalSourceNotPermitted { trust, detail };
        let t = self
            .trusts
            .get_mut(&trust)
            .ok_or_else(|| refuse(format!("{what} cites unknown trust {trust}")))?;
        if amount.unit() != &t.currency {
            return Err(refuse(format!("{what} currency disagrees with trust currency")));
        }
        let spendable = t
            .checked_spendable_minor()
            .ok_or_else(|| refuse(format!("trust {what} overflow")))?;
        if amount.mantissa() > spendable {
            return Err(refuse(if t.kind == TrustKindTag::PerpetualCare {
                format!(
                    "perpetual-care {what} {} exceeds net income left after earlier debits {spendable}",
                    amount.mantissa()
                )
            } else {
                format!("{what} {} exceeds tracked balance {spendable}", amount.mantissa())
            }));
        }
        // The same rule as the account stood at the debit's own instant, and at every later debit's: income
        // that takes effect afterwards funds nothing, and a back-dated debit cannot take what a later one drew.
        // With every posting effective by `at` that is the total checked above, so forward history skips it.
        let first_later = t.postings.partition_point(|p| p.at <= at);
        if first_later < t.postings.len() {
            let later = t.postings[first_later..]
                .iter()
                .filter(|p| p.kind == TrustPostingKind::Debit)
                .map(|p| p.at);
            for when in std::iter::once(at).chain(later) {
                let held = t
                    .checked_spendable_at(when)
                    .ok_or_else(|| refuse(format!("trust {what} overflow")))?;
                if amount.mantissa() > held {
                    return Err(refuse(format!(
                        "{what} {} at {} exceeds the {held} the account held by {}",
                        amount.mantissa(),
                        at.as_micros(),
                        when.as_micros()
                    )));
                }
            }
        }
        let slot = match debit {
            Debit::Withdrawal => &mut t.withdrawals_minor,
            Debit::Distribution => &mut t.distributions_minor,
            Debit::Refund => &mut t.refunds_minor,
        };
        *slot = slot
            .checked_add(amount.mantissa())
            .ok_or_else(|| refuse(format!("trust {what} overflow")))?;
        t.post(at, TrustPostingKind::Debit, amount.mantissa());
        Ok(())
    }

    // ------------------------------------------------------------------------
    // Canonical per-cell hashing helpers (deterministic BTreeMap order only)
    // ------------------------------------------------------------------------

    fn hash_case_state(&self, h: &mut Blake3) {
        h.update(&(self.cases.len() as u64).to_le_bytes());
        for (k, v) in &self.cases {
            h.update(&k.provider.as_u64().to_le_bytes());
            h.update(&k.case_id.as_u64().to_le_bytes());
            h.update(&v.site.as_u64().to_le_bytes());
            h.update(v.decedent.as_digest().as_bytes());
            h.update(&[v.status as u8]);
            h.update(&v.opened_at.as_micros().to_le_bytes());
            h.update(&(v.linked_transfers.len() as u64).to_le_bytes());
            for (tid, dig) in &v.linked_transfers {
                h.update(&tid.as_u64().to_le_bytes());
                h.update(dig.as_bytes());
            }
        }
    }

    fn hash_custody_state(&self, h: &mut Blake3) {
        h.update(&(self.cooler_capacity.len() as u64).to_le_bytes());
        for (site, cap) in &self.cooler_capacity {
            h.update(&site.as_u64().to_le_bytes());
            h.update(&cap.to_le_bytes());
        }
        h.update(&(self.units.len() as u64).to_le_bytes());
        for (uid, u) in &self.units {
            h.update(&uid.as_u64().to_le_bytes());
            h.update(&u.provider_case.provider.as_u64().to_le_bytes());
            h.update(&u.provider_case.case_id.as_u64().to_le_bytes());
            h.update(u.decedent.as_digest().as_bytes());
            h.update(&[u.form as u8]);
            h.update(u.tag.as_digest().as_bytes());
            h.update(&u.origin_event.as_u64().to_le_bytes());
            // Extend the old indicator byte with presence bits. Units without
            // a scan or container change retain their original encoding.
            let identity = u8::from(u.stage2_verified)
                | (u8::from(u.stage2_evidence.is_some()) << 1)
                | (u8::from(u.container_changed_at.is_some()) << 2)
                | (u8::from(u.container_id.is_some()) << 3);
            h.update(&[identity]);
            if let Some((at, act)) = u.stage2_evidence {
                h.update(&at.as_micros().to_le_bytes());
                h.update(act.as_bytes());
            }
            if let Some(at) = u.container_changed_at {
                h.update(&at.as_micros().to_le_bytes());
            }
            if let Some(id) = u.container_id {
                h.update(&id.to_le_bytes());
            }
            h.update(&u.observation_count.to_le_bytes());
            h.update(&u.observation_mismatches.to_le_bytes());
            h.update(&u.authorization_count.to_le_bytes());
            hash_custody_enum(&u.custody, h);
        }
        h.update(&(self.lineage_children.len() as u64).to_le_bytes());
        for (p, children) in &self.lineage_children {
            h.update(&p.as_u64().to_le_bytes());
            h.update(&(children.len() as u64).to_le_bytes());
            for c in children {
                h.update(&c.as_u64().to_le_bytes());
            }
        }
        // Every creation ID is already present as a unit's origin_event. A
        // direct edge or container replacement also spends an ID without
        // creating a unit. Those IDs govern duplicate refusals on replay.
        if !self.lineage_children.is_empty()
            || self.units.values().any(|u| u.container_id.is_some())
        {
            h.update(b"fdcare:lineage-events:v1\0");
            h.update(&(self.lineage_events_seen.len() as u64).to_le_bytes());
            for id in &self.lineage_events_seen {
                h.update(&id.as_u64().to_le_bytes());
            }
        }
        h.update(&(self.open_objections.len() as u64).to_le_bytes());
        for (pc, objs) in &self.open_objections {
            h.update(&pc.provider.as_u64().to_le_bytes());
            h.update(&pc.case_id.as_u64().to_le_bytes());
            h.update(&(objs.len() as u64).to_le_bytes());
            for o in objs {
                h.update(&o.as_u64().to_le_bytes());
            }
        }
        h.update(&(self.discrepancies.len() as u64).to_le_bytes());
        for (did, d) in &self.discrepancies {
            h.update(&did.as_u64().to_le_bytes());
            h.update(&[d.kind as u8]);
            h.update(&d.unit.as_u64().to_le_bytes());
            h.update(&d.opened_at.as_micros().to_le_bytes());
            if let Some(act) = d.closed_by_act {
                h.update(&[1u8]);
                h.update(act.as_bytes());
                if let Some(at) = d.closed_at {
                    h.update(&[1u8]);
                    h.update(&at.as_micros().to_le_bytes());
                } else {
                    h.update(&[0u8]);
                }
            } else {
                h.update(&[0u8]);
            }
        }
        // Bind history as well as the live index. Empty histories retain
        // the existing custody encoding, including the quiet S0 projection.
        if !self.objections.is_empty() {
            h.update(b"fdcare:objection-history:v1\0");
            h.update(&(self.objections.len() as u64).to_le_bytes());
            for (id, objection) in &self.objections {
                h.update(&id.as_u64().to_le_bytes());
                h.update(&objection.provider_case.provider.as_u64().to_le_bytes());
                h.update(&objection.provider_case.case_id.as_u64().to_le_bytes());
                h.update(&objection.opened_at.as_micros().to_le_bytes());
                if let Some((at, act)) = objection.resolution {
                    h.update(&[1u8]);
                    h.update(&at.as_micros().to_le_bytes());
                    h.update(act.as_bytes());
                } else {
                    h.update(&[0u8]);
                }
            }
        }
    }

    fn hash_space_state(&self, h: &mut Blake3) {
        h.update(&(self.spaces.len() as u64).to_le_bytes());
        for (sid, s) in &self.spaces {
            h.update(&sid.to_canonical_bytes());
            h.update(&[s.capacity, u8::from(s.saleable), u8::from(s.impaired)]);
            if let Some(r) = s.active_right {
                h.update(&[1u8]);
                h.update(&r.as_u64().to_le_bytes());
            } else {
                h.update(&[0u8]);
            }
            h.update(&(s.occupied_slots.len() as u64).to_le_bytes());
            for (&slot, (uid, tag)) in &s.occupied_slots {
                h.update(&[slot]);
                h.update(&uid.as_u64().to_le_bytes());
                h.update(tag.as_digest().as_bytes());
            }
        }
        h.update(&(self.rights.len() as u64).to_le_bytes());
        for (rid, r) in &self.rights {
            h.update(&rid.as_u64().to_le_bytes());
            h.update(&r.space.to_canonical_bytes());
            h.update(r.holder.as_digest().as_bytes());
            h.update(&[r.slots, r.used_slots, u8::from(r.cancelled)]);
        }
    }

    fn hash_contract_state(&self, h: &mut Blake3) {
        h.update(&(self.contracts.len() as u64).to_le_bytes());
        for (cid, c) in &self.contracts {
            h.update(&cid.as_u64().to_le_bytes());
            h.update(&c.operator.as_u64().to_le_bytes());
            h.update(c.purchaser.as_digest().as_bytes());
            h.update(c.beneficiary.as_digest().as_bytes());
            h.update(&c.contract_total.mantissa().to_le_bytes());
            h.update(&[c.status as u8]);
            h.update(&c.payments_minor_total.to_le_bytes());
            h.update(&(c.payment_ids.len() as u64).to_le_bytes());
            for pid in &c.payment_ids {
                h.update(&pid.to_le_bytes());
            }
            if let Some(pc) = c.matched_case {
                h.update(&[1u8]);
                h.update(&pc.provider.as_u64().to_le_bytes());
                h.update(&pc.case_id.as_u64().to_le_bytes());
            } else {
                h.update(&[0u8]);
            }
        }
    }

    fn hash_trust_state(&self, h: &mut Blake3) {
        h.update(&(self.trusts.len() as u64).to_le_bytes());
        for (tid, t) in &self.trusts {
            h.update(&tid.as_u64().to_le_bytes());
            h.update(&[t.kind as u8]);
            h.update(&t.site.as_u64().to_le_bytes());
            h.update(&t.principal_minor.to_le_bytes());
            h.update(&t.income_minor.to_le_bytes());
            h.update(&t.distributions_minor.to_le_bytes());
            h.update(&t.withdrawals_minor.to_le_bytes());
            h.update(&t.refunds_minor.to_le_bytes());
        }
    }
}

fn hash_custody_enum(c: &CustodyState, h: &mut Blake3) {
    match c {
        CustodyState::NotInCustody => h.update(&[0u8]),
        CustodyState::InCustody {
            holder,
            location,
            ambient_since,
        } => {
            h.update(&[1u8]);
            h.update(holder.as_str().as_bytes());
            h.update(&[0u8]);
            h.update(&location.site.as_u64().to_le_bytes());
            h.update(&location.bay.as_u64().to_le_bytes());
            h.update(&[u8::from(location.refrigerated)]);
            if let Some(t) = ambient_since {
                h.update(&[1u8]);
                h.update(&t.as_micros().to_le_bytes());
            } else {
                h.update(&[0u8]);
            }
        }
        CustodyState::InTransfer {
            from_holder,
            to_holder,
            give_leg,
            occurrence,
            location,
            given_at,
            countersign_by,
            ambient_since,
        } => {
            // Derived state only. Tag 2 did not bind the start of the window.
            // The original Give payload already carries this timestamp.
            h.update(&[10u8]);
            h.update(from_holder.as_str().as_bytes());
            h.update(&[0u8]);
            h.update(to_holder.as_str().as_bytes());
            h.update(&[0u8]);
            h.update(&give_leg.as_u64().to_le_bytes());
            h.update(&occurrence.as_u64().to_le_bytes());
            h.update(&location.site.as_u64().to_le_bytes());
            h.update(&location.bay.as_u64().to_le_bytes());
            h.update(&[u8::from(location.refrigerated)]);
            h.update(&given_at.as_micros().to_le_bytes());
            h.update(&countersign_by.as_micros().to_le_bytes());
            if let Some(t) = ambient_since {
                h.update(&[1u8]);
                h.update(&t.as_micros().to_le_bytes());
            } else {
                h.update(&[0u8]);
            }
        }
        CustodyState::Interred { space } => {
            h.update(&[3u8]);
            h.update(&space.to_canonical_bytes());
        }
        CustodyState::Released {
            to_role,
            destination_digest,
        } => {
            h.update(&[4u8]);
            h.update(to_role.as_str().as_bytes());
            h.update(&[0u8]);
            h.update(destination_digest.as_bytes());
        }
        CustodyState::TransferredOut {
            transfer_id,
            receipt_digest,
        } => {
            h.update(&[5u8]);
            h.update(&transfer_id.as_u64().to_le_bytes());
            h.update(receipt_digest.as_bytes());
        }
        CustodyState::Consumed { by } => {
            h.update(&[6u8]);
            h.update(&by.as_u64().to_le_bytes());
        }
        CustodyState::Dispersed => h.update(&[7u8]),
        CustodyState::CustodyUnknown {
            since,
            last_holder,
            last_location,
            last_leg,
            investigation,
            last_ambient_since,
        } => {
            // This is derived state, not FMT-REG-CELL-1 event encoding. Keep the
            // existing tag/bytes for unknown units with no running clock while
            // distinctly binding the retained clock in newly expressible states.
            h.update(&[if last_ambient_since.is_some() { 9u8 } else { 8u8 }]);
            h.update(&since.as_micros().to_le_bytes());
            h.update(last_holder.as_str().as_bytes());
            h.update(&[0u8]);
            h.update(&last_location.site.as_u64().to_le_bytes());
            h.update(&last_location.bay.as_u64().to_le_bytes());
            h.update(&[u8::from(last_location.refrigerated)]);
            h.update(&last_leg.as_u64().to_le_bytes());
            h.update(&investigation.as_u64().to_le_bytes());
            if let Some(at) = last_ambient_since {
                h.update(&at.as_micros().to_le_bytes());
            }
        }
    }
}

fn emit_refusal(
    sink: &mut dyn RegisterTraceSink,
    cell: RegisterCellKind,
    event: &'static str,
    payload_digest: Digest32,
    err: &RegisterRefusal,
) {
    sink.emit(RegisterTraceEvent {
        cell,
        event,
        payload_digest,
        state_digest: None,
        refusal_code: Some(err.code()),
        exit_code: Some(err.exit_code()),
        detail: err.to_string(),
    });
}

// ============================================================================
// S0 / S1 / S2 Custody Counterexample Schedules (plan §15.2; consumed by BD-050)
// ============================================================================

/// Shared daily count tuple `(intake, disposed, occupancy, refrigerated)` from plan §15.2.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DailyCustodyTuple {
    pub intake: u32,
    pub disposed: u32,
    pub occupancy: u32,
    pub refrigerated: u32,
}

/// The exact §15.2 daily count tuples shared identically by S0, S1, and S2:
/// `[(3, 0, 3, 2), (1, 2, 2, 2), (0, 2, 0, 0)]`.
pub const S0_S1_S2_SHARED_DAILY_TUPLES: [DailyCustodyTuple; 3] = [
    DailyCustodyTuple {
        intake: 3,
        disposed: 0,
        occupancy: 3,
        refrigerated: 2,
    },
    DailyCustodyTuple {
        intake: 1,
        disposed: 2,
        occupancy: 2,
        refrigerated: 2,
    },
    DailyCustodyTuple {
        intake: 0,
        disposed: 2,
        occupancy: 0,
        refrigerated: 0,
    },
];

/// Identifier of one §15.2 custody counterexample schedule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CounterexampleScheduleId {
    /// Clean schedule: passes count conservation and every per-unit custody guard.
    S0Clean,
    /// Holding-clock breach: unit 3 held ambient for 30 h (> 24 h) while sharing exact daily counts.
    S1Ambient30hBreach,
    /// Token swap: units 1 and 2 swap `TagDigest` on Day 1 while sharing exact daily counts.
    S2TokenSwap,
}

/// One day's register events inside a §15.2 counterexample schedule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScheduleDayEvents {
    pub day: u8,
    pub events: Vec<RegisterPayload>,
}

/// Complete §15.2 schedule loadable directly into `CELL-CASE` and `CELL-CUST` registers.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CustodyCounterexampleSchedule {
    pub id: CounterexampleScheduleId,
    pub days: Vec<ScheduleDayEvents>,
}

impl CustodyCounterexampleSchedule {
    /// Compute the count-only daily `(intake, disposed, occupancy, refrigerated)` tuples directly
    /// from the schedule's register events (demonstrating that count conservation alone cannot
    /// distinguish S0, S1, and S2).
    #[must_use]
    pub fn count_only_daily_tuples(&self) -> Vec<DailyCustodyTuple> {
        let mut active: BTreeMap<RemainsUnitId, bool> = BTreeMap::new();
        let mut out = Vec::with_capacity(self.days.len());
        for day in &self.days {
            let mut intake = 0u32;
            let mut disposed = 0u32;
            for ev in &day.events {
                if let RegisterPayload::Custody(cev) = ev {
                    match cev {
                        CustodyEvent::IntakeUnit { unit, location, .. } => {
                            intake += 1;
                            active.insert(*unit, location.refrigerated);
                        }
                        CustodyEvent::MoveStorage {
                            unit, to_location, ..
                        } => {
                            if active.contains_key(unit) {
                                active.insert(*unit, to_location.refrigerated);
                            }
                        }
                        CustodyEvent::ReleaseToDisposition { unit, .. }
                        | CustodyEvent::InterUnit { unit, .. }
                            if active.remove(unit).is_some() =>
                        {
                            disposed += 1;
                        }
                        _ => {}
                    }
                }
            }
            let occupancy = active.len() as u32;
            let refrigerated = active.values().filter(|&&r| r).count() as u32;
            out.push(DailyCustodyTuple {
                intake,
                disposed,
                occupancy,
                refrigerated,
            });
        }
        out
    }

    /// Flatten all events across days in chronological register order.
    #[must_use]
    pub fn all_events(&self) -> Vec<RegisterPayload> {
        self.days
            .iter()
            .flat_map(|d| d.events.iter().cloned())
            .collect()
    }
}

/// Build the three §15.2 custody counterexample schedules (`S0`, `S1`, `S2`) as real `Case` and
/// `Custody` register event sequences sharing `[(3,0,3,2), (1,2,2,2), (0,2,0,0)]`.
///
/// - **S0 (`S0Clean`):** every unit stays within the 24 h holding clock and carries matching tags.
/// - **S1 (`S1Ambient30hBreach`):** unit 3 enters ambient at `Day 0 06:00` and stays unrefrigerated
///   until `Day 1 12:00` (**30 hours > 24 h limit**), tripping `122 HoldingClockExceeded`.
/// - **S2 (`S2TokenSwap`):** on Day 1, unit 1's release carries unit 2's `TagDigest`, tripping
///   `121 IdentityChainBroken`.
#[must_use]
pub fn build_s0_s1_s2_schedules() -> [CustodyCounterexampleSchedule; 3] {
    [
        build_one_counterexample_schedule(CounterexampleScheduleId::S0Clean),
        build_one_counterexample_schedule(CounterexampleScheduleId::S1Ambient30hBreach),
        build_one_counterexample_schedule(CounterexampleScheduleId::S2TokenSwap),
    ]
}

fn build_one_counterexample_schedule(
    id: CounterexampleScheduleId,
) -> CustodyCounterexampleSchedule {
    const HOUR_US: i64 = 3_600_000_000;
    const BASE_US: i64 = 1_700_000_000_000_000;
    let t_h = |h: i64| DcInstant::from_micros(BASE_US + h * HOUR_US);

    let op = OperatorId::mint(1);
    let site = SiteId::mint(10);
    let holder = RoleId::mint("licensed_director").expect("valid slug");
    let auth_role = RoleId::mint("authorizing_agent").expect("valid slug");
    let crematory_role = RoleId::mint("retort_operator").expect("valid slug");

    let refrig_bay = |b: u64| CustodyLocation {
        site,
        bay: ResourceId::mint(b),
        refrigerated: true,
    };
    let ambient_bay = CustodyLocation {
        site,
        bay: ResourceId::mint(99),
        refrigerated: false,
    };

    let dkey = |n: u8| TenantDecedentKey::derive_from_salt_and_nonce(&[0x49u8; 32], &[n; 32]);
    let tag = |n: u8| TagDigest::from_digest(Digest32::blake3(&[b'T', b'A', b'G', n]));
    let dest = |n: u8| Digest32::blake3(&[b'D', b'E', b'S', b'T', n]);
    let act = |n: u8| Digest32::blake3(&[b'A', b'C', b'T', n]);

    let c1 = ProviderCaseId::new(op, CaseId::mint(1));
    let c2 = ProviderCaseId::new(op, CaseId::mint(2));
    let c3 = ProviderCaseId::new(op, CaseId::mint(3));
    let c4 = ProviderCaseId::new(op, CaseId::mint(4));

    let u1 = RemainsUnitId::mint(101);
    let u2 = RemainsUnitId::mint(102);
    let u3 = RemainsUnitId::mint(103);
    let u4 = RemainsUnitId::mint(104);

    // Day 0: intake 3 (u1 refrig, u2 refrig, u3 ambient), disposed 0 -> (3, 0, 3, 2).
    // For S0/S2: u3 arrives at h=18 (ambient 18h before Day 1 h=36 move/release -> <= 24h).
    // For S1: u3 arrives at h=6 and stays ambient until Day 1 h=36 (30h -> > 24h!).
    let u3_intake_hour = match id {
        CounterexampleScheduleId::S1Ambient30hBreach => 6,
        CounterexampleScheduleId::S0Clean | CounterexampleScheduleId::S2TokenSwap => 18,
    };
    let day0 = vec![
        RegisterPayload::Custody(CustodyEvent::RegisterCoolerCapacity {
            site,
            rated_bays: 4,
            at: t_h(0),
        }),
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: c1,
            site,
            decedent: dkey(1),
            channel: CaseChannel::AtNeed,
            authorizing_role: auth_role.clone(),
            opened_at: t_h(1),
        }),
        RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(1),
            unit: u1,
            provider_case: c1,
            decedent: dkey(1),
            form: RemainsForm::Body,
            tag: tag(1),
            location: refrig_bay(1),
            holder: holder.clone(),
            destination_digest: Some(dest(1)),
            stage1_act_ref: act(1),
            at: t_h(1),
        }),
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: c2,
            site,
            decedent: dkey(2),
            channel: CaseChannel::AtNeed,
            authorizing_role: auth_role.clone(),
            opened_at: t_h(2),
        }),
        RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(2),
            unit: u2,
            provider_case: c2,
            decedent: dkey(2),
            form: RemainsForm::Body,
            tag: tag(2),
            location: refrig_bay(2),
            holder: holder.clone(),
            destination_digest: Some(dest(2)),
            stage1_act_ref: act(2),
            at: t_h(2),
        }),
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: c3,
            site,
            decedent: dkey(3),
            channel: CaseChannel::AtNeed,
            authorizing_role: auth_role.clone(),
            opened_at: t_h(u3_intake_hour),
        }),
        RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(3),
            unit: u3,
            provider_case: c3,
            decedent: dkey(3),
            form: RemainsForm::Body,
            tag: tag(3),
            location: ambient_bay,
            holder: holder.clone(),
            destination_digest: Some(dest(3)),
            stage1_act_ref: act(3),
            at: t_h(u3_intake_hour),
        }),
    ];

    // Day 1 (hours 24..48): intake 1 (u4 refrig), move u3 into refrig at h=36, dispose 2 (u1, u2)
    // -> remaining occupancy = 2 (u3, u4), both refrigerated -> (1, 2, 2, 2).
    // In S2, u1's release carries u2's tag (token swap!) and u2's release carries u1's tag.
    let u1_release_tag = match id {
        CounterexampleScheduleId::S2TokenSwap => tag(2),
        _ => tag(1),
    };
    let u2_release_tag = match id {
        CounterexampleScheduleId::S2TokenSwap => tag(1),
        _ => tag(2),
    };
    let day1 = vec![
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: c4,
            site,
            decedent: dkey(4),
            channel: CaseChannel::AtNeed,
            authorizing_role: auth_role,
            opened_at: t_h(26),
        }),
        RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(4),
            unit: u4,
            provider_case: c4,
            decedent: dkey(4),
            form: RemainsForm::Body,
            tag: tag(4),
            location: refrig_bay(3),
            holder: holder.clone(),
            destination_digest: Some(dest(4)),
            stage1_act_ref: act(4),
            at: t_h(26),
        }),
        RegisterPayload::Custody(CustodyEvent::MoveStorage {
            unit: u3,
            holder: holder.clone(),
            tag: tag(3),
            to_location: refrig_bay(4),
            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
            at: t_h(36),
        }),
        RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
            unit: u1,
            tag: tag(1),
            act_ref: act(11),
            at: t_h(37),
        }),
        RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
            unit: u1,
            tag: u1_release_tag,
            to_role: crematory_role.clone(),
            destination_digest: dest(1),
            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
            release_act_ref: act(12),
            at: t_h(38),
        }),
        RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
            unit: u2,
            tag: tag(2),
            act_ref: act(13),
            at: t_h(39),
        }),
        RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
            unit: u2,
            tag: u2_release_tag,
            to_role: crematory_role.clone(),
            destination_digest: dest(2),
            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
            release_act_ref: act(14),
            at: t_h(40),
        }),
    ];

    // Day 2 (hours 48..72): intake 0, dispose 2 (u3, u4) -> occupancy = 0, refrig = 0 -> (0, 2, 0, 0).
    let day2 = vec![
        RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
            unit: u3,
            tag: tag(3),
            act_ref: act(21),
            at: t_h(52),
        }),
        RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
            unit: u3,
            tag: tag(3),
            to_role: crematory_role.clone(),
            destination_digest: dest(3),
            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
            release_act_ref: act(22),
            at: t_h(53),
        }),
        RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
            unit: u4,
            tag: tag(4),
            act_ref: act(23),
            at: t_h(54),
        }),
        RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
            unit: u4,
            tag: tag(4),
            to_role: crematory_role,
            destination_digest: dest(4),
            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
            release_act_ref: act(24),
            at: t_h(55),
        }),
    ];

    CustodyCounterexampleSchedule {
        id,
        days: vec![
            ScheduleDayEvents {
                day: 0,
                events: day0,
            },
            ScheduleDayEvents {
                day: 1,
                events: day1,
            },
            ScheduleDayEvents {
                day: 2,
                events: day2,
            },
        ],
    }
}

// ============================================================================
// Hand-Written Canonical Little-Endian Codecs (zero `serde`, ADR-LEDGER-03)
// ============================================================================

fn invalid_id<E: fmt::Display>(cell: RegisterCellKind, err: E) -> RegisterRefusal {
    RegisterRefusal::InvalidInput {
        cell,
        detail: err.to_string(),
    }
}

fn enc_u32(v: u32, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn enc_u64(v: u64, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn enc_i64(v: i64, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn enc_i128(v: i128, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn enc_instant(t: DcInstant, out: &mut Vec<u8>) {
    enc_i64(t.as_micros(), out);
}

fn enc_opt_u64(v: Option<u64>, out: &mut Vec<u8>) {
    match v {
        None => out.push(0),
        Some(n) => {
            out.push(1);
            enc_u64(n, out);
        }
    }
}

fn enc_opt_digest(v: Option<Digest32>, out: &mut Vec<u8>) {
    match v {
        None => out.push(0),
        Some(d) => {
            out.push(1);
            d.encode_canonical(out);
        }
    }
}

fn enc_loc(loc: CustodyLocation, out: &mut Vec<u8>) {
    loc.site.encode_canonical(out);
    loc.bay.encode_canonical(out);
    out.push(u8::from(loc.refrigerated));
}

fn enc_fa_unit(u: &FaUnitRef, out: &mut Vec<u8>) {
    enc_u32(u.id, out);
    out.extend_from_slice(&u.version.to_le_bytes());
    let code_bytes = u.code.as_bytes();
    enc_u32(code_bytes.len() as u32, out);
    out.extend_from_slice(code_bytes);
    out.push(u.scale);
    out.extend_from_slice(&u.iso4217.to_le_bytes());
    out.push(u.rounding_default.fa_law_id());
}

fn enc_money(m: &Money, out: &mut Vec<u8>) {
    enc_fa_unit(m.unit(), out);
    enc_i128(m.mantissa(), out);
}

fn dec_u8<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(u8, &'a [u8]), RegisterRefusal> {
    let (&b, rest) = input
        .split_first()
        .ok_or_else(|| RegisterRefusal::InvalidInput {
            cell,
            detail: format!("truncated u8 for {field}"),
        })?;
    Ok((b, rest))
}

fn dec_bool<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(bool, &'a [u8]), RegisterRefusal> {
    let (b, rest) = dec_u8(input, cell, field)?;
    match b {
        0 => Ok((false, rest)),
        1 => Ok((true, rest)),
        other => Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("invalid bool byte {other} for {field}"),
        }),
    }
}

fn dec_u16<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(u16, &'a [u8]), RegisterRefusal> {
    if input.len() < 2 {
        return Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("truncated u16 for {field}"),
        });
    }
    Ok((u16::from_le_bytes([input[0], input[1]]), &input[2..]))
}

fn dec_u32<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(u32, &'a [u8]), RegisterRefusal> {
    if input.len() < 4 {
        return Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("truncated u32 for {field}"),
        });
    }
    Ok((
        u32::from_le_bytes([input[0], input[1], input[2], input[3]]),
        &input[4..],
    ))
}

fn dec_u64<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(u64, &'a [u8]), RegisterRefusal> {
    if input.len() < 8 {
        return Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("truncated u64 for {field}"),
        });
    }
    let arr: [u8; 8] = input[..8].try_into().expect("len >= 8");
    Ok((u64::from_le_bytes(arr), &input[8..]))
}

fn dec_i64<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(i64, &'a [u8]), RegisterRefusal> {
    if input.len() < 8 {
        return Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("truncated i64 for {field}"),
        });
    }
    let arr: [u8; 8] = input[..8].try_into().expect("len >= 8");
    Ok((i64::from_le_bytes(arr), &input[8..]))
}

fn dec_i128<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(i128, &'a [u8]), RegisterRefusal> {
    if input.len() < 16 {
        return Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("truncated i128 for {field}"),
        });
    }
    let arr: [u8; 16] = input[..16].try_into().expect("len >= 16");
    Ok((i128::from_le_bytes(arr), &input[16..]))
}

fn dec_instant<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(DcInstant, &'a [u8]), RegisterRefusal> {
    let (us, rest) = dec_i64(input, cell, field)?;
    Ok((DcInstant::from_micros(us), rest))
}

fn dec_opt_u64<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(Option<u64>, &'a [u8]), RegisterRefusal> {
    let (flag, rest) = dec_u8(input, cell, field)?;
    match flag {
        0 => Ok((None, rest)),
        1 => {
            let (v, rest) = dec_u64(rest, cell, field)?;
            Ok((Some(v), rest))
        }
        other => Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("invalid Option tag {other} for {field}"),
        }),
    }
}

fn dec_opt_digest<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(Option<Digest32>, &'a [u8]), RegisterRefusal> {
    let (flag, rest) = dec_u8(input, cell, field)?;
    match flag {
        0 => Ok((None, rest)),
        1 => {
            let (d, rest) = Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            Ok((Some(d), rest))
        }
        other => Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("invalid Option<Digest32> tag {other} for {field}"),
        }),
    }
}

fn dec_loc(
    input: &[u8],
    cell: RegisterCellKind,
) -> Result<(CustodyLocation, &[u8]), RegisterRefusal> {
    let (site, rest) = SiteId::decode_canonical(input).map_err(|e| invalid_id(cell, e))?;
    let (bay, rest) = ResourceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
    let (refrigerated, rest) = dec_bool(rest, cell, "refrigerated")?;
    Ok((
        CustodyLocation {
            site,
            bay,
            refrigerated,
        },
        rest,
    ))
}

fn dec_fa_unit(
    input: &[u8],
    cell: RegisterCellKind,
) -> Result<(FaUnitRef, &[u8]), RegisterRefusal> {
    let (id, rest) = dec_u32(input, cell, "FaUnitRef.id")?;
    let (version, rest) = dec_u16(rest, cell, "FaUnitRef.version")?;
    let (code_len, rest) = dec_u32(rest, cell, "FaUnitRef.code_len")?;
    let len = code_len as usize;
    if len > 16 || rest.len() < len {
        return Err(RegisterRefusal::InvalidInput {
            cell,
            detail: "invalid FaUnitRef.code length".to_owned(),
        });
    }
    let code = std::str::from_utf8(&rest[..len]).map_err(|e| invalid_id(cell, e))?;
    let rest = &rest[len..];
    let (scale, rest) = dec_u8(rest, cell, "FaUnitRef.scale")?;
    let (iso4217, rest) = dec_u16(rest, cell, "FaUnitRef.iso4217")?;
    let (law_id, rest) = dec_u8(rest, cell, "FaUnitRef.rounding")?;
    let rounding = RoundingRule::from_fa_law_id(law_id).map_err(|e| invalid_id(cell, e))?;
    let unit = FaUnitRef::new(id, version, code, scale, iso4217, rounding)
        .map_err(|e| invalid_id(cell, e))?;
    Ok((unit, rest))
}

fn dec_money(
    input: &[u8],
    cell: RegisterCellKind,
) -> Result<(Money, &[u8]), RegisterRefusal> {
    let (unit, rest) = dec_fa_unit(input, cell)?;
    let (mantissa, rest) = dec_i128(rest, cell, "Money.mantissa")?;
    Ok((Money::from_minor(unit, mantissa), rest))
}

fn dec_positive_money(
    input: &[u8],
    cell: RegisterCellKind,
) -> Result<(PositiveMoney, &[u8]), RegisterRefusal> {
    let (money, rest) = dec_money(input, cell)?;
    let pm = PositiveMoney::new(money).ok_or_else(|| RegisterRefusal::InvalidInput {
        cell,
        detail: "PositiveMoney must be strictly positive (> 0)".to_owned(),
    })?;
    Ok((pm, rest))
}

fn dec_vec_len<'a>(
    input: &'a [u8],
    cell: RegisterCellKind,
    field: &str,
) -> Result<(usize, &'a [u8]), RegisterRefusal> {
    let (raw, rest) = dec_u32(input, cell, field)?;
    let len = raw as usize;
    if len > MAX_CANONICAL_VEC_LEN {
        return Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("vector {field} length {len} exceeds bound {MAX_CANONICAL_VEC_LEN}"),
        });
    }
    Ok((len, rest))
}

fn dec_remains_form(
    input: &[u8],
    cell: RegisterCellKind,
) -> Result<(RemainsForm, &[u8]), RegisterRefusal> {
    let (b, rest) = dec_u8(input, cell, "RemainsForm")?;
    let f = match b {
        0 => RemainsForm::Body,
        1 => RemainsForm::Part,
        2 => RemainsForm::Cremated,
        3 => RemainsForm::Hydrolyzed,
        4 => RemainsForm::Reduced,
        5 => RemainsForm::ReturnedDonation,
        6 => RemainsForm::RetainedSample,
        other => {
            return Err(RegisterRefusal::InvalidInput {
                cell,
                detail: format!("unknown RemainsForm tag {other}"),
            });
        }
    };
    Ok((f, rest))
}

fn encode_case_event(ev: &CaseEvent, out: &mut Vec<u8>) {
    match ev {
        CaseEvent::OpenEpisode {
            provider_case,
            site,
            decedent,
            channel,
            authorizing_role,
            opened_at,
        } => {
            out.push(1);
            provider_case.encode_canonical(out);
            site.encode_canonical(out);
            decedent.encode_canonical(out);
            match channel {
                CaseChannel::AtNeed => out.push(0),
                CaseChannel::MaturedPreneed { contract } => {
                    out.push(1);
                    contract.encode_canonical(out);
                }
                CaseChannel::DirectBrand => out.push(2),
            }
            authorizing_role.encode_canonical(out);
            enc_instant(*opened_at, out);
        }
        CaseEvent::UpdateStatus {
            provider_case,
            status,
            recorded_at,
        } => {
            out.push(2);
            provider_case.encode_canonical(out);
            out.push(*status as u8);
            enc_instant(*recorded_at, out);
        }
        CaseEvent::LinkTransferReceipt {
            provider_case,
            transfer_id,
            receipt_digest,
            linked_at,
        } => {
            out.push(3);
            provider_case.encode_canonical(out);
            transfer_id.encode_canonical(out);
            receipt_digest.encode_canonical(out);
            enc_instant(*linked_at, out);
        }
    }
}

fn decode_case_event(input: &[u8]) -> Result<(CaseEvent, &[u8]), RegisterRefusal> {
    let cell = RegisterCellKind::Case;
    let (tag, rest) = dec_u8(input, cell, "CaseEvent.tag")?;
    match tag {
        1 => {
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (site, rest) = SiteId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (decedent, rest) =
                TenantDecedentKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (ch_tag, rest) = dec_u8(rest, cell, "CaseChannel")?;
            let (channel, rest) = match ch_tag {
                0 => (CaseChannel::AtNeed, rest),
                1 => {
                    let (contract, rest) =
                        ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                    (CaseChannel::MaturedPreneed { contract }, rest)
                }
                2 => (CaseChannel::DirectBrand, rest),
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("unknown CaseChannel tag {other}"),
                    });
                }
            };
            let (authorizing_role, rest) =
                RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (opened_at, rest) = dec_instant(rest, cell, "opened_at")?;
            Ok((
                CaseEvent::OpenEpisode {
                    provider_case,
                    site,
                    decedent,
                    channel,
                    authorizing_role,
                    opened_at,
                },
                rest,
            ))
        }
        2 => {
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (st_tag, rest) = dec_u8(rest, cell, "CaseEpisodeStatus")?;
            let status = match st_tag {
                0 => CaseEpisodeStatus::Open,
                1 => CaseEpisodeStatus::DispositionScheduled,
                2 => CaseEpisodeStatus::Closed,
                3 => CaseEpisodeStatus::Disputed,
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("unknown CaseEpisodeStatus tag {other}"),
                    });
                }
            };
            let (recorded_at, rest) = dec_instant(rest, cell, "recorded_at")?;
            Ok((
                CaseEvent::UpdateStatus {
                    provider_case,
                    status,
                    recorded_at,
                },
                rest,
            ))
        }
        3 => {
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (transfer_id, rest) =
                TransferId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (receipt_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (linked_at, rest) = dec_instant(rest, cell, "linked_at")?;
            Ok((
                CaseEvent::LinkTransferReceipt {
                    provider_case,
                    transfer_id,
                    receipt_digest,
                    linked_at,
                },
                rest,
            ))
        }
        other => Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("unknown CaseEvent variant tag {other}"),
        }),
    }
}

fn encode_custody_event(ev: &CustodyEvent, out: &mut Vec<u8>) {
    match ev {
        CustodyEvent::RegisterCoolerCapacity {
            site,
            rated_bays,
            at,
        } => {
            out.push(1);
            site.encode_canonical(out);
            enc_u32(*rated_bays, out);
            enc_instant(*at, out);
        }
        CustodyEvent::IntakeUnit {
            event_id,
            unit,
            provider_case,
            decedent,
            form,
            tag,
            location,
            holder,
            destination_digest,
            stage1_act_ref,
            at,
        } => {
            out.push(2);
            event_id.encode_canonical(out);
            unit.encode_canonical(out);
            provider_case.encode_canonical(out);
            decedent.encode_canonical(out);
            out.push(*form as u8);
            tag.encode_canonical(out);
            enc_loc(*location, out);
            holder.encode_canonical(out);
            enc_opt_digest(*destination_digest, out);
            stage1_act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::ReturnUnit {
            event_id,
            unit,
            provider_case,
            decedent,
            form,
            tag,
            location,
            holder,
            transfer_receipt_digest,
            at,
        } => {
            out.push(3);
            event_id.encode_canonical(out);
            unit.encode_canonical(out);
            provider_case.encode_canonical(out);
            decedent.encode_canonical(out);
            out.push(*form as u8);
            tag.encode_canonical(out);
            enc_loc(*location, out);
            holder.encode_canonical(out);
            transfer_receipt_digest.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::SplitUnit {
            event_id,
            parent,
            children,
            act_ref,
            at,
        } => {
            out.push(4);
            event_id.encode_canonical(out);
            parent.encode_canonical(out);
            enc_u32(children.len() as u32, out);
            for c in children {
                c.unit.encode_canonical(out);
                c.tag.encode_canonical(out);
                c.destination_digest.encode_canonical(out);
            }
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::TransformUnit {
            event_id,
            process_id,
            inputs,
            outputs,
            act_ref,
            at,
        } => {
            out.push(5);
            event_id.encode_canonical(out);
            enc_u64(*process_id, out);
            enc_u32(inputs.len() as u32, out);
            for inp in inputs {
                inp.encode_canonical(out);
            }
            enc_u32(outputs.len() as u32, out);
            for o in outputs {
                o.unit.encode_canonical(out);
                out.push(o.form as u8);
                o.tag.encode_canonical(out);
                enc_opt_digest(o.destination_digest, out);
            }
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::ReuniteUnits {
            event_id,
            inputs,
            output,
            output_tag,
            act_ref,
            at,
        } => {
            out.push(6);
            event_id.encode_canonical(out);
            enc_u32(inputs.len() as u32, out);
            for inp in inputs {
                inp.encode_canonical(out);
            }
            output.encode_canonical(out);
            output_tag.encode_canonical(out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::RecordLineageEdge {
            event_id,
            parent,
            child,
            act_ref,
            at,
        } => {
            out.push(7);
            event_id.encode_canonical(out);
            parent.encode_canonical(out);
            child.encode_canonical(out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::ChangeContainer {
            event_id,
            unit,
            from_container,
            to_container,
            expected_tag,
            new_tag,
            act_ref,
            at,
        } => {
            out.push(8);
            event_id.encode_canonical(out);
            unit.encode_canonical(out);
            enc_opt_u64(*from_container, out);
            enc_u64(*to_container, out);
            expected_tag.encode_canonical(out);
            new_tag.encode_canonical(out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::RecordGiveLeg {
            leg_id,
            occurrence,
            unit,
            from_holder,
            to_holder,
            tag,
            from_location,
            countersign_by,
            at,
        } => {
            out.push(9);
            leg_id.encode_canonical(out);
            occurrence.encode_canonical(out);
            unit.encode_canonical(out);
            from_holder.encode_canonical(out);
            to_holder.encode_canonical(out);
            tag.encode_canonical(out);
            enc_loc(*from_location, out);
            enc_instant(*countersign_by, out);
            enc_instant(*at, out);
        }
        CustodyEvent::RecordReceiveLeg {
            leg_id,
            occurrence,
            unit,
            receiver_holder,
            tag,
            to_location,
            at,
        } => {
            out.push(10);
            leg_id.encode_canonical(out);
            occurrence.encode_canonical(out);
            unit.encode_canonical(out);
            receiver_holder.encode_canonical(out);
            tag.encode_canonical(out);
            enc_loc(*to_location, out);
            enc_instant(*at, out);
        }
        CustodyEvent::MoveStorage {
            unit,
            holder,
            tag,
            to_location,
            holding_limit_hours,
            at,
        } => {
            out.push(11);
            unit.encode_canonical(out);
            holder.encode_canonical(out);
            tag.encode_canonical(out);
            enc_loc(*to_location, out);
            enc_u32(*holding_limit_hours, out);
            enc_instant(*at, out);
        }
        CustodyEvent::RecordStage2Identity {
            unit,
            tag,
            act_ref,
            at,
        } => {
            out.push(12);
            unit.encode_canonical(out);
            tag.encode_canonical(out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::OpenObjection {
            objection_id,
            provider_case,
            at,
        } => {
            out.push(13);
            objection_id.encode_canonical(out);
            provider_case.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::ResolveObjection {
            objection_id,
            provider_case,
            act_ref,
            at,
        } => {
            out.push(14);
            objection_id.encode_canonical(out);
            provider_case.encode_canonical(out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::OpenDiscrepancy {
            discrepancy_id,
            kind,
            unit,
            at,
        } => {
            out.push(15);
            discrepancy_id.encode_canonical(out);
            out.push(*kind as u8);
            unit.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::CloseDiscrepancy {
            discrepancy_id,
            unit,
            restored_holder,
            restored_location,
            act_ref,
            at,
        } => {
            out.push(16);
            discrepancy_id.encode_canonical(out);
            unit.encode_canonical(out);
            match restored_holder {
                None => out.push(0),
                Some(h) => {
                    out.push(1);
                    h.encode_canonical(out);
                }
            }
            match restored_location {
                None => out.push(0),
                Some(loc) => {
                    out.push(1);
                    enc_loc(*loc, out);
                }
            }
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::MarkTransferExpired {
            unit,
            discrepancy_id,
            at,
        } => {
            out.push(17);
            unit.encode_canonical(out);
            discrepancy_id.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::ReleaseToDisposition {
            unit,
            tag,
            to_role,
            destination_digest,
            holding_limit_hours,
            release_act_ref,
            at,
        } => {
            out.push(18);
            unit.encode_canonical(out);
            tag.encode_canonical(out);
            to_role.encode_canonical(out);
            destination_digest.encode_canonical(out);
            enc_u32(*holding_limit_hours, out);
            release_act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::InterUnit {
            unit,
            space,
            tag,
            holding_limit_hours,
            release_act_ref,
            at,
        } => {
            out.push(19);
            unit.encode_canonical(out);
            space.encode_canonical(out);
            tag.encode_canonical(out);
            enc_u32(*holding_limit_hours, out);
            release_act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::RecordObservation {
            unit,
            observed_tag,
            observed_location,
            reading_digest,
            at,
        } => {
            out.push(20);
            unit.encode_canonical(out);
            observed_tag.encode_canonical(out);
            enc_loc(*observed_location, out);
            reading_digest.encode_canonical(out);
            enc_instant(*at, out);
        }
        CustodyEvent::RecordAuthorization {
            provider_case,
            unit,
            scope_digest,
            at,
        } => {
            out.push(21);
            provider_case.encode_canonical(out);
            unit.encode_canonical(out);
            scope_digest.encode_canonical(out);
            enc_instant(*at, out);
        }
    }
}

fn decode_custody_event(input: &[u8]) -> Result<(CustodyEvent, &[u8]), RegisterRefusal> {
    let cell = RegisterCellKind::Custody;
    let (tag, rest) = dec_u8(input, cell, "CustodyEvent.tag")?;
    match tag {
        1 => {
            let (site, rest) = SiteId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (rated_bays, rest) = dec_u32(rest, cell, "rated_bays")?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::RegisterCoolerCapacity {
                    site,
                    rated_bays,
                    at,
                },
                rest,
            ))
        }
        2 => {
            let (event_id, rest) = LineageEventId::decode_canonical(rest)?;
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (decedent, rest) =
                TenantDecedentKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (form, rest) = dec_remains_form(rest, cell)?;
            let (tag, rest) = TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (location, rest) = dec_loc(rest, cell)?;
            let (holder, rest) = RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (destination_digest, rest) = dec_opt_digest(rest, cell, "destination_digest")?;
            let (stage1_act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::IntakeUnit {
                    event_id,
                    unit,
                    provider_case,
                    decedent,
                    form,
                    tag,
                    location,
                    holder,
                    destination_digest,
                    stage1_act_ref,
                    at,
                },
                rest,
            ))
        }
        3 => {
            let (event_id, rest) = LineageEventId::decode_canonical(rest)?;
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (decedent, rest) =
                TenantDecedentKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (form, rest) = dec_remains_form(rest, cell)?;
            let (tag, rest) = TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (location, rest) = dec_loc(rest, cell)?;
            let (holder, rest) = RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (transfer_receipt_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::ReturnUnit {
                    event_id,
                    unit,
                    provider_case,
                    decedent,
                    form,
                    tag,
                    location,
                    holder,
                    transfer_receipt_digest,
                    at,
                },
                rest,
            ))
        }
        4 => {
            let (event_id, rest) = LineageEventId::decode_canonical(rest)?;
            let (parent, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (cnt, mut rest) = dec_vec_len(rest, cell, "children")?;
            let mut children = Vec::with_capacity(cnt);
            for _ in 0..cnt {
                let (unit, next) =
                    RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                let (tag, next) =
                    TagDigest::decode_canonical(next).map_err(|e| invalid_id(cell, e))?;
                let (destination_digest, next) =
                    Digest32::decode_canonical(next).map_err(|e| invalid_id(cell, e))?;
                children.push(SplitChildSpec {
                    unit,
                    tag,
                    destination_digest,
                });
                rest = next;
            }
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::SplitUnit {
                    event_id,
                    parent,
                    children,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        5 => {
            let (event_id, rest) = LineageEventId::decode_canonical(rest)?;
            let (process_id, rest) = dec_u64(rest, cell, "process_id")?;
            let (in_len, mut rest) = dec_vec_len(rest, cell, "inputs")?;
            let mut inputs = Vec::with_capacity(in_len);
            for _ in 0..in_len {
                let (u, next) =
                    RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                inputs.push(u);
                rest = next;
            }
            let (out_len, mut rest) = dec_vec_len(rest, cell, "outputs")?;
            let mut outputs = Vec::with_capacity(out_len);
            for _ in 0..out_len {
                let (unit, next) =
                    RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                let (form, next) = dec_remains_form(next, cell)?;
                let (tag, next) =
                    TagDigest::decode_canonical(next).map_err(|e| invalid_id(cell, e))?;
                let (destination_digest, next) = dec_opt_digest(next, cell, "destination_digest")?;
                outputs.push(TransformOutputSpec {
                    unit,
                    form,
                    tag,
                    destination_digest,
                });
                rest = next;
            }
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::TransformUnit {
                    event_id,
                    process_id,
                    inputs,
                    outputs,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        6 => {
            let (event_id, rest) = LineageEventId::decode_canonical(rest)?;
            let (in_len, mut rest) = dec_vec_len(rest, cell, "inputs")?;
            let mut inputs = Vec::with_capacity(in_len);
            for _ in 0..in_len {
                let (u, next) =
                    RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                inputs.push(u);
                rest = next;
            }
            let (output, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (output_tag, rest) =
                TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::ReuniteUnits {
                    event_id,
                    inputs,
                    output,
                    output_tag,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        7 => {
            let (event_id, rest) = LineageEventId::decode_canonical(rest)?;
            let (parent, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (child, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::RecordLineageEdge {
                    event_id,
                    parent,
                    child,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        8 => {
            let (event_id, rest) = LineageEventId::decode_canonical(rest)?;
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (from_container, rest) = dec_opt_u64(rest, cell, "from_container")?;
            let (to_container, rest) = dec_u64(rest, cell, "to_container")?;
            let (expected_tag, rest) =
                TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (new_tag, rest) =
                TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::ChangeContainer {
                    event_id,
                    unit,
                    from_container,
                    to_container,
                    expected_tag,
                    new_tag,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        9 => {
            let (leg_id, rest) =
                CustodyLegId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (occurrence, rest) =
                OccurrenceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (from_holder, rest) =
                RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (to_holder, rest) =
                RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (tag, rest) = TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (from_location, rest) = dec_loc(rest, cell)?;
            let (countersign_by, rest) = dec_instant(rest, cell, "countersign_by")?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::RecordGiveLeg {
                    leg_id,
                    occurrence,
                    unit,
                    from_holder,
                    to_holder,
                    tag,
                    from_location,
                    countersign_by,
                    at,
                },
                rest,
            ))
        }
        10 => {
            let (leg_id, rest) =
                CustodyLegId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (occurrence, rest) =
                OccurrenceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (receiver_holder, rest) =
                RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (tag, rest) = TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (to_location, rest) = dec_loc(rest, cell)?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::RecordReceiveLeg {
                    leg_id,
                    occurrence,
                    unit,
                    receiver_holder,
                    tag,
                    to_location,
                    at,
                },
                rest,
            ))
        }
        11 => {
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (holder, rest) = RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (tag, rest) = TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (to_location, rest) = dec_loc(rest, cell)?;
            let (holding_limit_hours, rest) = dec_u32(rest, cell, "holding_limit_hours")?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::MoveStorage {
                    unit,
                    holder,
                    tag,
                    to_location,
                    holding_limit_hours,
                    at,
                },
                rest,
            ))
        }
        12 => {
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (tag, rest) = TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::RecordStage2Identity {
                    unit,
                    tag,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        13 => {
            let (objection_id, rest) =
                ObjectionId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::OpenObjection {
                    objection_id,
                    provider_case,
                    at,
                },
                rest,
            ))
        }
        14 => {
            let (objection_id, rest) =
                ObjectionId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::ResolveObjection {
                    objection_id,
                    provider_case,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        15 => {
            let (discrepancy_id, rest) =
                DiscrepancyId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (kind_b, rest) = dec_u8(rest, cell, "DiscrepancyKind")?;
            let kind = match kind_b {
                0 => DiscrepancyKind::IdentityMismatch,
                1 => DiscrepancyKind::UnrecordedTransfer,
                2 => DiscrepancyKind::UnilateralLeg,
                3 => DiscrepancyKind::ClockBreach,
                4 => DiscrepancyKind::StorageExcursion,
                5 => DiscrepancyKind::RecipientMismatch,
                6 => DiscrepancyKind::RestoreGap,
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("unknown DiscrepancyKind tag {other}"),
                    });
                }
            };
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::OpenDiscrepancy {
                    discrepancy_id,
                    kind,
                    unit,
                    at,
                },
                rest,
            ))
        }
        16 => {
            let (discrepancy_id, rest) =
                DiscrepancyId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (h_flag, rest) = dec_u8(rest, cell, "restored_holder")?;
            let (restored_holder, rest) = match h_flag {
                0 => (None, rest),
                1 => {
                    let (h, rest) =
                        RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                    (Some(h), rest)
                }
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("invalid Option<RoleId> tag {other}"),
                    });
                }
            };
            let (l_flag, rest) = dec_u8(rest, cell, "restored_location")?;
            let (restored_location, rest) = match l_flag {
                0 => (None, rest),
                1 => {
                    let (l, rest) = dec_loc(rest, cell)?;
                    (Some(l), rest)
                }
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("invalid Option<CustodyLocation> tag {other}"),
                    });
                }
            };
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::CloseDiscrepancy {
                    discrepancy_id,
                    unit,
                    restored_holder,
                    restored_location,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        17 => {
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (discrepancy_id, rest) =
                DiscrepancyId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::MarkTransferExpired {
                    unit,
                    discrepancy_id,
                    at,
                },
                rest,
            ))
        }
        18 => {
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (tag, rest) = TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (to_role, rest) =
                RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (destination_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (holding_limit_hours, rest) = dec_u32(rest, cell, "holding_limit_hours")?;
            let (release_act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::ReleaseToDisposition {
                    unit,
                    tag,
                    to_role,
                    destination_digest,
                    holding_limit_hours,
                    release_act_ref,
                    at,
                },
                rest,
            ))
        }
        19 => {
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (space, rest) = SpaceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (tag, rest) = TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (holding_limit_hours, rest) = dec_u32(rest, cell, "holding_limit_hours")?;
            let (release_act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::InterUnit {
                    unit,
                    space,
                    tag,
                    holding_limit_hours,
                    release_act_ref,
                    at,
                },
                rest,
            ))
        }
        20 => {
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (observed_tag, rest) =
                TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (observed_location, rest) = dec_loc(rest, cell)?;
            let (reading_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::RecordObservation {
                    unit,
                    observed_tag,
                    observed_location,
                    reading_digest,
                    at,
                },
                rest,
            ))
        }
        21 => {
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (scope_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                CustodyEvent::RecordAuthorization {
                    provider_case,
                    unit,
                    scope_digest,
                    at,
                },
                rest,
            ))
        }
        other => Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("unknown CustodyEvent variant tag {other}"),
        }),
    }
}

fn encode_space_event(ev: &SpaceEvent, out: &mut Vec<u8>) {
    match ev {
        SpaceEvent::DevelopSpace {
            space,
            capacity,
            project_id,
            at,
        } => {
            out.push(1);
            space.encode_canonical(out);
            out.push(*capacity);
            enc_u64(*project_id, out);
            enc_instant(*at, out);
        }
        SpaceEvent::DesignateSaleable { space, act_ref, at } => {
            out.push(2);
            space.encode_canonical(out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        SpaceEvent::IssueRight {
            right,
            space,
            holder,
            contract,
            slots,
            act_ref,
            at,
        } => {
            out.push(3);
            right.encode_canonical(out);
            space.encode_canonical(out);
            holder.encode_canonical(out);
            match contract {
                None => out.push(0),
                Some(c) => {
                    out.push(1);
                    c.encode_canonical(out);
                }
            }
            out.push(*slots);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        SpaceEvent::RecordInterment {
            right,
            space,
            provider_case,
            unit,
            slot_index,
            stage2_tag,
            release_act_ref,
            at,
        } => {
            out.push(4);
            right.encode_canonical(out);
            space.encode_canonical(out);
            provider_case.encode_canonical(out);
            unit.encode_canonical(out);
            out.push(*slot_index);
            stage2_tag.encode_canonical(out);
            release_act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        SpaceEvent::ImpairSpace {
            space,
            evidence_digest,
            at,
        } => {
            out.push(5);
            space.encode_canonical(out);
            evidence_digest.encode_canonical(out);
            enc_instant(*at, out);
        }
        SpaceEvent::RestoreSpace {
            space,
            work_id,
            evidence_digest,
            at,
        } => {
            out.push(6);
            space.encode_canonical(out);
            enc_u64(*work_id, out);
            evidence_digest.encode_canonical(out);
            enc_instant(*at, out);
        }
        SpaceEvent::CancelRight { right, act_ref, at } => {
            out.push(7);
            right.encode_canonical(out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
    }
}

fn decode_space_event(input: &[u8]) -> Result<(SpaceEvent, &[u8]), RegisterRefusal> {
    let cell = RegisterCellKind::Space;
    let (tag, rest) = dec_u8(input, cell, "SpaceEvent.tag")?;
    match tag {
        1 => {
            let (space, rest) = SpaceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (capacity, rest) = dec_u8(rest, cell, "capacity")?;
            let (project_id, rest) = dec_u64(rest, cell, "project_id")?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                SpaceEvent::DevelopSpace {
                    space,
                    capacity,
                    project_id,
                    at,
                },
                rest,
            ))
        }
        2 => {
            let (space, rest) = SpaceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((SpaceEvent::DesignateSaleable { space, act_ref, at }, rest))
        }
        3 => {
            let (right, rest) = RightId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (space, rest) = SpaceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (holder, rest) =
                TenantPartyKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (c_flag, rest) = dec_u8(rest, cell, "contract")?;
            let (contract, rest) = match c_flag {
                0 => (None, rest),
                1 => {
                    let (c, rest) =
                        ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                    (Some(c), rest)
                }
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("invalid Option<ContractId> tag {other}"),
                    });
                }
            };
            let (slots, rest) = dec_u8(rest, cell, "slots")?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                SpaceEvent::IssueRight {
                    right,
                    space,
                    holder,
                    contract,
                    slots,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        4 => {
            let (right, rest) = RightId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (space, rest) = SpaceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (unit, rest) =
                RemainsUnitId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (slot_index, rest) = dec_u8(rest, cell, "slot_index")?;
            let (stage2_tag, rest) =
                TagDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (release_act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                SpaceEvent::RecordInterment {
                    right,
                    space,
                    provider_case,
                    unit,
                    slot_index,
                    stage2_tag,
                    release_act_ref,
                    at,
                },
                rest,
            ))
        }
        5 => {
            let (space, rest) = SpaceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (evidence_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                SpaceEvent::ImpairSpace {
                    space,
                    evidence_digest,
                    at,
                },
                rest,
            ))
        }
        6 => {
            let (space, rest) = SpaceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (work_id, rest) = dec_u64(rest, cell, "work_id")?;
            let (evidence_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                SpaceEvent::RestoreSpace {
                    space,
                    work_id,
                    evidence_digest,
                    at,
                },
                rest,
            ))
        }
        7 => {
            let (right, rest) = RightId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((SpaceEvent::CancelRight { right, act_ref, at }, rest))
        }
        other => Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("unknown SpaceEvent variant tag {other}"),
        }),
    }
}

fn encode_contract_event(ev: &ContractEvent, out: &mut Vec<u8>) {
    match ev {
        ContractEvent::ExecuteContract {
            contract,
            operator,
            purchaser,
            beneficiary,
            edition,
            price_list,
            contract_total,
            cohort,
            act_ref,
            at,
        } => {
            out.push(1);
            contract.encode_canonical(out);
            operator.encode_canonical(out);
            purchaser.encode_canonical(out);
            beneficiary.encode_canonical(out);
            edition.encode_canonical(out);
            price_list.encode_canonical(out);
            enc_money(contract_total.as_money(), out);
            cohort.encode_canonical(out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        ContractEvent::RecordPayment {
            contract,
            payment_id,
            amount,
            deposit_due_at,
            at,
        } => {
            out.push(2);
            contract.encode_canonical(out);
            enc_u64(*payment_id, out);
            enc_money(amount.as_money(), out);
            enc_instant(*deposit_due_at, out);
            enc_instant(*at, out);
        }
        ContractEvent::RecordMaturityMatch {
            contract,
            provider_case,
            decedent,
            occurrence,
            attested_act_ref,
            at,
        } => {
            out.push(3);
            contract.encode_canonical(out);
            provider_case.encode_canonical(out);
            decedent.encode_canonical(out);
            occurrence.encode_canonical(out);
            enc_opt_digest(*attested_act_ref, out);
            enc_instant(*at, out);
        }
        ContractEvent::UpdateStatus {
            contract,
            status,
            act_ref,
            at,
        } => {
            out.push(4);
            contract.encode_canonical(out);
            out.push(*status as u8);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        ContractEvent::ObserveSimMaturity(evidence) => {
            // Tags 1..=4 and all their fields retain the FMT-REG-CELL-1 encoding.
            out.push(5);
            evidence.contract.encode_canonical(out);
            evidence.beneficiary.encode_canonical(out);
            evidence.provider_case.encode_canonical(out);
            evidence.decedent.encode_canonical(out);
            evidence.occurrence.encode_canonical(out);
            evidence.evidence_ref.encode_canonical(out);
            evidence.act_ref.encode_canonical(out);
            enc_instant(evidence.performed_at, out);
        }
    }
}

fn decode_contract_event(input: &[u8]) -> Result<(ContractEvent, &[u8]), RegisterRefusal> {
    let cell = RegisterCellKind::Contract;
    let (tag, rest) = dec_u8(input, cell, "ContractEvent.tag")?;
    match tag {
        1 => {
            let (contract, rest) =
                ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (operator, rest) =
                OperatorId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (purchaser, rest) =
                TenantPartyKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (beneficiary, rest) =
                TenantPartyKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (edition, rest) =
                EditionId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (price_list, rest) =
                PriceListDigest::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (contract_total, rest) = dec_positive_money(rest, cell)?;
            let (cohort, rest) =
                CohortKey::decode_canonical(rest).map_err(|_| invalid_cohort(contract))?;
            validate_cohort_key_no_pii(contract, &cohort)?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                ContractEvent::ExecuteContract {
                    contract,
                    operator,
                    purchaser,
                    beneficiary,
                    edition,
                    price_list,
                    contract_total,
                    cohort,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        2 => {
            let (contract, rest) =
                ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (payment_id, rest) = dec_u64(rest, cell, "payment_id")?;
            let (amount, rest) = dec_positive_money(rest, cell)?;
            let (deposit_due_at, rest) = dec_instant(rest, cell, "deposit_due_at")?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                ContractEvent::RecordPayment {
                    contract,
                    payment_id,
                    amount,
                    deposit_due_at,
                    at,
                },
                rest,
            ))
        }
        3 => {
            let (contract, rest) =
                ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (decedent, rest) =
                TenantDecedentKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (occurrence, rest) =
                OccurrenceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (attested_act_ref, rest) = dec_opt_digest(rest, cell, "attested_act_ref")?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                ContractEvent::RecordMaturityMatch {
                    contract,
                    provider_case,
                    decedent,
                    occurrence,
                    attested_act_ref,
                    at,
                },
                rest,
            ))
        }
        4 => {
            let (contract, rest) =
                ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (st, rest) = dec_u8(rest, cell, "ContractStatusTag")?;
            let status = match st {
                0 => ContractStatusTag::Open,
                1 => ContractStatusTag::PaidUp,
                2 => ContractStatusTag::Cancelled,
                3 => ContractStatusTag::Defaulted,
                4 => ContractStatusTag::Dormant,
                5 => ContractStatusTag::Transferred,
                6 => ContractStatusTag::Matured,
                7 => ContractStatusTag::Fulfilled,
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("unknown ContractStatusTag {other}"),
                    });
                }
            };
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                ContractEvent::UpdateStatus {
                    contract,
                    status,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        5 => {
            let (contract, rest) =
                ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (beneficiary, rest) =
                TenantPartyKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (provider_case, rest) = ProviderCaseId::decode_canonical(rest)?;
            let (decedent, rest) =
                TenantDecedentKey::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (occurrence, rest) =
                OccurrenceId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (evidence_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (performed_at, rest) = dec_instant(rest, cell, "performed_at")?;
            Ok((
                ContractEvent::ObserveSimMaturity(SimMaturityEvidence {
                    contract,
                    beneficiary,
                    provider_case,
                    decedent,
                    occurrence,
                    evidence_ref,
                    act_ref,
                    performed_at,
                }),
                rest,
            ))
        }
        other => Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("unknown ContractEvent variant tag {other}"),
        }),
    }
}

fn encode_trust_event(ev: &TrustEvent, out: &mut Vec<u8>) {
    match ev {
        TrustEvent::EstablishTrust {
            trust,
            kind,
            site,
            edition,
            trustee_role,
            currency,
            at,
        } => {
            out.push(1);
            trust.encode_canonical(out);
            out.push(*kind as u8);
            site.encode_canonical(out);
            edition.encode_canonical(out);
            trustee_role.encode_canonical(out);
            enc_fa_unit(currency, out);
            enc_instant(*at, out);
        }
        TrustEvent::RecordDeposit {
            trust,
            source_contract,
            source_right,
            amount,
            edition,
            computed_digest,
            at,
        } => {
            out.push(2);
            trust.encode_canonical(out);
            match source_contract {
                None => out.push(0),
                Some(c) => {
                    out.push(1);
                    c.encode_canonical(out);
                }
            }
            match source_right {
                None => out.push(0),
                Some(r) => {
                    out.push(1);
                    r.encode_canonical(out);
                }
            }
            enc_money(amount.as_money(), out);
            edition.encode_canonical(out);
            computed_digest.encode_canonical(out);
            enc_instant(*at, out);
        }
        TrustEvent::RecordIncomeOrGain {
            trust,
            signed_amount,
            flow_source_digest,
            at,
        } => {
            out.push(3);
            trust.encode_canonical(out);
            enc_money(signed_amount, out);
            flow_source_digest.encode_canonical(out);
            enc_instant(*at, out);
        }
        TrustEvent::RecordWithdrawal {
            trust,
            amount,
            act_ref,
            at,
        } => {
            out.push(4);
            trust.encode_canonical(out);
            enc_money(amount.as_money(), out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        TrustEvent::RecordDistribution {
            trust,
            amount,
            act_ref,
            at,
        } => {
            out.push(5);
            trust.encode_canonical(out);
            enc_money(amount.as_money(), out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
        TrustEvent::RecordRefund {
            trust,
            contract,
            amount,
            act_ref,
            at,
        } => {
            out.push(6);
            trust.encode_canonical(out);
            contract.encode_canonical(out);
            enc_money(amount.as_money(), out);
            act_ref.encode_canonical(out);
            enc_instant(*at, out);
        }
    }
}

fn decode_trust_event(input: &[u8]) -> Result<(TrustEvent, &[u8]), RegisterRefusal> {
    let cell = RegisterCellKind::Trust;
    let (tag, rest) = dec_u8(input, cell, "TrustEvent.tag")?;
    match tag {
        1 => {
            let (trust, rest) = TrustId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (k_b, rest) = dec_u8(rest, cell, "TrustKindTag")?;
            let kind = match k_b {
                0 => TrustKindTag::PreneedFuneral,
                1 => TrustKindTag::PreneedCemeteryMerchServices,
                2 => TrustKindTag::PerpetualCare,
                3 => TrustKindTag::PreConstruction,
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("unknown TrustKindTag {other}"),
                    });
                }
            };
            let (site, rest) = SiteId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (edition, rest) =
                EditionId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (trustee_role, rest) =
                RoleId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (currency, rest) = dec_fa_unit(rest, cell)?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                TrustEvent::EstablishTrust {
                    trust,
                    kind,
                    site,
                    edition,
                    trustee_role,
                    currency,
                    at,
                },
                rest,
            ))
        }
        2 => {
            let (trust, rest) = TrustId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (c_flag, rest) = dec_u8(rest, cell, "source_contract")?;
            let (source_contract, rest) = match c_flag {
                0 => (None, rest),
                1 => {
                    let (c, rest) =
                        ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                    (Some(c), rest)
                }
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("invalid Option<ContractId> tag {other}"),
                    });
                }
            };
            let (r_flag, rest) = dec_u8(rest, cell, "source_right")?;
            let (source_right, rest) = match r_flag {
                0 => (None, rest),
                1 => {
                    let (r, rest) =
                        RightId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
                    (Some(r), rest)
                }
                other => {
                    return Err(RegisterRefusal::InvalidInput {
                        cell,
                        detail: format!("invalid Option<RightId> tag {other}"),
                    });
                }
            };
            let (amount, rest) = dec_positive_money(rest, cell)?;
            let (edition, rest) =
                EditionId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (computed_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                TrustEvent::RecordDeposit {
                    trust,
                    source_contract,
                    source_right,
                    amount,
                    edition,
                    computed_digest,
                    at,
                },
                rest,
            ))
        }
        3 => {
            let (trust, rest) = TrustId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (signed_amount, rest) = dec_money(rest, cell)?;
            let (flow_source_digest, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                TrustEvent::RecordIncomeOrGain {
                    trust,
                    signed_amount,
                    flow_source_digest,
                    at,
                },
                rest,
            ))
        }
        4 => {
            let (trust, rest) = TrustId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (amount, rest) = dec_positive_money(rest, cell)?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                TrustEvent::RecordWithdrawal {
                    trust,
                    amount,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        5 => {
            let (trust, rest) = TrustId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (amount, rest) = dec_positive_money(rest, cell)?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                TrustEvent::RecordDistribution {
                    trust,
                    amount,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        6 => {
            let (trust, rest) = TrustId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (contract, rest) =
                ContractId::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (amount, rest) = dec_positive_money(rest, cell)?;
            let (act_ref, rest) =
                Digest32::decode_canonical(rest).map_err(|e| invalid_id(cell, e))?;
            let (at, rest) = dec_instant(rest, cell, "at")?;
            Ok((
                TrustEvent::RecordRefund {
                    trust,
                    contract,
                    amount,
                    act_ref,
                    at,
                },
                rest,
            ))
        }
        other => Err(RegisterRefusal::InvalidInput {
            cell,
            detail: format!("unknown TrustEvent variant tag {other}"),
        }),
    }
}

fn contains_ascii_icase(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

fn push_json_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
}
