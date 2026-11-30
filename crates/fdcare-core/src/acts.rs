//! Shared reserved-act vocabulary, type-level unrepresentability markers for all
//! 41 Appendix J acts, `HumanAct<K>` / `AgentEffect` separation, and `FMT-RESACT-1`
//! (`registries/reserved_acts.toml`) + `FMT-INTERLOCK-1` (`registries/interlocks.toml`)
//! loaders and validators (plan §12.4, §27.4–§27.8, §27.19, App. H.4, App. J; `BD-008`).
//!
//! # Layer law (S0)
//!
//! Std-only, zero Cargo dependencies, `#![forbid(unsafe_code)]`, zero `#![feature(...)]`,
//! and checkable on both `nightly-2026-08-31` (`FD-RUST-00`) and stable `1.100`.
//!
//! # Type-level unrepresentability (`INV-P8`, `ADR-PROG-01`, `ADR-AUTH-02`)
//!
//! Reserved acts are unrepresentable as agent actions by construction:
//!
//! 1. [`HumanAct`] has strictly private fields and **no** public constructor anywhere in
//!    `fdcare-core` or `fdcare-world` (minted only by `fdcare-authd` in Shadow/Real or
//!    `fdcare-sealer`'s `HumanActModel` in Sim):
//!
//! ```compile_fail,E0451
//! use fdcare_core::acts::{CaseAccepted, HumanAct};
//! fn forge_struct_literal(template: HumanAct<CaseAccepted>) -> HumanAct<CaseAccepted> {
//!     HumanAct { _sealed: (), ..template }
//! }
//! ```
//!
//! 2. [`AgentActionClass`] omits `U2` and omits any `Reserved` variant:
//!
//! ```compile_fail,E0599
//! use fdcare_core::acts::AgentActionClass;
//! let _bad = AgentActionClass::Reserved;
//! ```
//!
//! 3. [`AuthorizedActRef`] cannot stand in for [`PerformedActRef`] (`HumanActRef`):
//!
//! ```compile_fail,E0308
//! use fdcare_core::acts::{AuthorizedActRef, PerformedActRef};
//! fn misuse_phase(auth: AuthorizedActRef) -> PerformedActRef {
//!     auth
//! }
//! ```
//!
//! 4. A performed act of one kind (`PostingApproved`) cannot fill a slot typed for another
//!    kind (`DispositionReleased`):
//!
//! ```compile_fail,E0308
//! use fdcare_core::acts::{DispositionReleased, HumanAct, PostingApproved};
//! fn swap_act_kind(act: HumanAct<PostingApproved>) -> HumanAct<DispositionReleased> {
//!     act
//! }
//! ```
//!
//! 5. Planted positive control: valid agent action classes and [`AgentEffect`] compile and run
//!    cleanly, proving the `compile_fail` blocks above fail strictly on their pinned error codes
//!    rather than broken imports:
//!
//! ```
//! use fdcare_core::acts::{AgentActionClass, AgentEffect};
//! use fdcare_core::ids::{CaseId, Digest32, SubjectId, WorldInstance, WorldKind, WorldRef};
//! let class = AgentActionClass::R0;
//! assert_ne!(class, AgentActionClass::R3);
//! let effect = AgentEffect {
//!     effect_id: Digest32::blake3(b"eff-control"),
//!     world: WorldRef::new(WorldKind::Sim, WorldInstance::mint("sim-control").expect("world")),
//!     action_class: class,
//!     intent: "prepare_packet".to_string(),
//!     subject: SubjectId::Case(CaseId::mint(1)),
//!     packet_digest: Digest32::blake3(b"pkt-control"),
//! };
//! assert_eq!(effect.action_class, AgentActionClass::R0);
//! ```
//!
//! Every one of the 41 Appendix J act marker types below carries its own per-row
//! `compile_fail,E0277` doctest proving [`AgentEffect`] cannot construct `HumanAct<K>`.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;

use crate::ids::{
    BindTarget, Digest32, EditionId, EntityId, OccurrenceId, PhaseBinding, RoleId,
    SubjectCardinality, SubjectId, SubjectKind, SubjectScope, SubjectSpec, TenantId, TransferId,
    WorldKind, WorldRef,
};
use crate::registry::{Milestone, RowStatus, TomlDocument, TomlValue, parse_toml};
use crate::time::TemporalStamp;

// ============================================================================
// Refusals (`118`, `317`, `318`, `332`, `340`, `341`, `342`, `343`, `526`, `636`)
// ============================================================================

/// Typed refusal emitted by `fdcare-core::acts` and `fdcare-world::authz`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ActsRefusal {
    /// `FDCARE-REF-340` (`ReservedActByAgent`, exit `7`): an agent attempted to perform a
    /// reserved human act or an indeterminate (unlisted/deleted) act.
    ReservedActByAgent {
        act_id: String,
        subject: String,
        detail: String,
    },
    /// `FDCARE-REF-341` (`SubjectSpec` / token mismatch, exit `7`).
    SubjectSpecViolation { act_id: String, detail: String },
    /// `FDCARE-REF-318` (`SoD violation`, exit `7`): one `HumanId` filled two separated slots.
    SeparationOfDutiesViolation {
        act_id: String,
        human_id: HumanId,
        slot_a: RoleSlot,
        slot_b: RoleSlot,
    },
    /// `FDCARE-REF-317` (`Authority cannot waive a hard item`, exit `7`).
    HardPacketItemMissing { act_id: String, item: String },
    /// `FDCARE-REF-332` (`Active interlock at the release attempt`, exit `7`).
    ActiveInterlock {
        interlock_id: String,
        act_id: String,
        detail: String,
    },
    /// `FDCARE-REF-118` (`ResolvingAuthorityNotRecognized`, exit `3`).
    ResolvingAuthorityNotRecognized { act_id: String, detail: String },
    /// `FDCARE-REF-636` (`Reserved-act row has no generated adapter / persona`, exit `3`).
    MissingPersonaAdapter { act_id: String, detail: String },
    /// `FDCARE-REF-526` (`RegistryLintFailed`, exit `8`): schema, J.2, C128, D5, or key violation.
    RegistryIntegrity {
        rule: &'static str,
        row_key: String,
        detail: String,
    },
}

impl ActsRefusal {
    /// Catalogue numeric refusal code.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::ReservedActByAgent { .. } => 340,
            Self::SubjectSpecViolation { .. } => 341,
            Self::SeparationOfDutiesViolation { .. } => 318,
            Self::HardPacketItemMissing { .. } => 317,
            Self::ActiveInterlock { .. } => 332,
            Self::ResolvingAuthorityNotRecognized { .. } => 118,
            Self::MissingPersonaAdapter { .. } => 636,
            Self::RegistryIntegrity { .. } => 526,
        }
    }

    /// Canonical catalogue refusal name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::ReservedActByAgent { .. } => "ReservedActByAgent",
            Self::SubjectSpecViolation { .. } => "SubjectSpecViolation",
            Self::SeparationOfDutiesViolation { .. } => "SoD violation",
            Self::HardPacketItemMissing { .. } => "Authority cannot waive a hard item",
            Self::ActiveInterlock { .. } => "Active interlock at the release attempt",
            Self::ResolvingAuthorityNotRecognized { .. } => "ResolvingAuthorityNotRecognized",
            Self::MissingPersonaAdapter { .. } => "Reserved-act row has no generated adapter",
            Self::RegistryIntegrity { .. } => "RegistryLintFailed",
        }
    }

    /// CLI exit code matching `registries/refusal_families.toml`.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::ReservedActByAgent { .. }
            | Self::SubjectSpecViolation { .. }
            | Self::SeparationOfDutiesViolation { .. }
            | Self::HardPacketItemMissing { .. }
            | Self::ActiveInterlock { .. } => 7,
            Self::ResolvingAuthorityNotRecognized { .. } | Self::MissingPersonaAdapter { .. } => 3,
            Self::RegistryIntegrity { .. } => 8,
        }
    }

    /// Actionable fix hint matching `registries/refusals.toml`.
    #[must_use]
    pub fn fix(&self) -> String {
        match self {
            Self::ReservedActByAgent {
                act_id, subject, ..
            } => format!("fdcare act packet {subject} {act_id}"),
            Self::SubjectSpecViolation { .. } => "request a new token".to_string(),
            Self::SeparationOfDutiesViolation { .. } => {
                "an independent role acts (§27.10)".to_string()
            }
            Self::HardPacketItemMissing { .. } | Self::ActiveInterlock { .. } => {
                "fdcare act status <case>".to_string()
            }
            Self::ResolvingAuthorityNotRecognized { .. } => {
                "Obtain the resolution from the authority the row names".to_string()
            }
            Self::MissingPersonaAdapter { .. } => "the act stays reserved".to_string(),
            Self::RegistryIntegrity { .. } => {
                "fix registries/reserved_acts.toml or registries/interlocks.toml per App. H.4 / J.2"
                    .to_string()
            }
        }
    }
}

impl fmt::Display for ActsRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} {} (exit {}): ",
            self.code(),
            self.name(),
            self.exit_code()
        )?;
        match self {
            Self::ReservedActByAgent {
                act_id,
                subject,
                detail,
            } => write!(
                f,
                "agent attempted reserved act '{act_id}' on '{subject}': {detail} (fix: {})",
                self.fix()
            ),
            Self::SubjectSpecViolation { act_id, detail } => {
                write!(f, "act '{act_id}': {detail} (fix: {})", self.fix())
            }
            Self::SeparationOfDutiesViolation {
                act_id,
                human_id,
                slot_a,
                slot_b,
            } => write!(
                f,
                "act '{act_id}': same {human_id} assigned to separated slots {slot_a:?} and {slot_b:?} (fix: {})",
                self.fix()
            ),
            Self::HardPacketItemMissing { act_id, item } => write!(
                f,
                "act '{act_id}' missing hard packet item '{item}' (fix: {})",
                self.fix()
            ),
            Self::ActiveInterlock {
                interlock_id,
                act_id,
                detail,
            } => write!(
                f,
                "interlock '{interlock_id}' blocks '{act_id}': {detail} (fix: {})",
                self.fix()
            ),
            Self::ResolvingAuthorityNotRecognized { act_id, detail } => {
                write!(f, "act '{act_id}': {detail} (fix: {})", self.fix())
            }
            Self::MissingPersonaAdapter { act_id, detail } => {
                write!(f, "act '{act_id}': {detail} (fix: {})", self.fix())
            }
            Self::RegistryIntegrity {
                rule,
                row_key,
                detail,
            } => write!(
                f,
                "[{rule}] row '{row_key}': {detail} (fix: {})",
                self.fix()
            ),
        }
    }
}

impl Error for ActsRefusal {}

// ============================================================================
// Core Act Vocabulary (§12.4, §27.4, App. J.4)
// ============================================================================

/// Validated reserved-act identifier matching an `[[act]] id` in `registries/reserved_acts.toml`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ActId(String);

impl ActId {
    /// Validate and mint a non-empty opaque `ActId`.
    pub fn mint(raw: &str) -> Result<Self, ActsRefusal> {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.len() > 128
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(ActsRefusal::RegistryIntegrity {
                rule: "h4.act_id.valid",
                row_key: raw.to_string(),
                detail: format!("invalid ActId '{raw}'"),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the canonical identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ActId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Opaque enrolled human identifier (§12.4, §27.4). Agents and models have NO `HumanId`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HumanId(u64);

impl HumanId {
    /// Mint an enrolled human identifier (never used for agents or models).
    #[must_use]
    pub const fn mint(raw: u64) -> Self {
        Self(raw)
    }

    /// Numeric identifier value.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for HumanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HumanId:{}", self.0)
    }
}

/// One enrolled human acting in one role within one tenant (§12.4, §27.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HumanRoleKey {
    pub human: HumanId,
    pub role: RoleId,
    pub tenant: TenantId,
}

/// Role slots on a reserved-act row for separation-of-duties checks (`318`, App. H.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RoleSlot {
    Authorizer,
    Performer,
    Countersigner,
    Observer,
}

impl RoleSlot {
    /// Parse canonical `RoleSlot` name from TOML.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "Authorizer" => Some(Self::Authorizer),
            "Performer" => Some(Self::Performer),
            "Countersigner" => Some(Self::Countersigner),
            "Observer" => Some(Self::Observer),
            _ => None,
        }
    }

    /// Canonical TOML string name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Authorizer => "Authorizer",
            Self::Performer => "Performer",
            Self::Countersigner => "Countersigner",
            Self::Observer => "Observer",
        }
    }
}

/// Persisted phase tag of an `ActRecord<P>` (§12.4, §27.4, App. J.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ActPhase {
    Authorized,
    Performed,
    Disputed,
    Corrected,
}

/// Which typed record a `HumanAct` phase represents (§27.4, App. J.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PhaseRecordKind {
    Authorization,
    Performance,
    Countersign,
}

// ============================================================================
// Phase-Typed Act References (`HumanActRef` == `PerformedActRef`; §12.4, J.4)
// ============================================================================

mod sealed {
    pub trait SealedPhase {}
    pub trait SealedReservedAct {}
}

/// Type-state marker for an authorized (not yet performed) act reference.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Authorized {}
impl sealed::SealedPhase for Authorized {}

/// Type-state marker for a performed (and countersigned) act reference.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Performed {}
impl sealed::SealedPhase for Performed {}

/// Phase-typed reference to a recorded act (`ActRef<Authorized>` vs `ActRef<Performed>`).
///
/// Private fields with no agent-reachable constructor (`INV-P8`).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ActRef<P: sealed::SealedPhase> {
    digest: Digest32,
    act: ActId,
    _phase: PhantomData<P>,
}

impl<P: sealed::SealedPhase> ActRef<P> {
    /// Content digest of the referenced phase record.
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }

    /// Act identifier of the referenced record.
    #[must_use]
    pub fn act_id(&self) -> &ActId {
        &self.act
    }
}

/// Reference to an authorized phase record; cannot fill a `PerformedActRef` slot.
pub type AuthorizedActRef = ActRef<Authorized>;
/// Reference to a performed (and countersigned) act record.
pub type PerformedActRef = ActRef<Performed>;
/// Alias matching plan §27.4 & App. J.4 (`HumanActRef == PerformedActRef`).
pub type HumanActRef = PerformedActRef;

// ============================================================================
// Sealed Trait & 41 Appendix J Reserved-Act Markers (each with compile-fail doctest)
// ============================================================================

/// Sealed trait implemented solely by the 41 Appendix J reserved-act marker types.
pub trait ReservedActKind: sealed::SealedReservedAct {
    /// Exact Appendix J.2 act identifier string.
    const ACT_ID: &'static str;
    /// Stable Appendix J.2 row number (`1..=41`).
    const ROW_NUMBER: u8;
    /// Whether the act is irreversible in Appendix J.2.
    const IRREVERSIBLE: bool;
}

/// Sealed human act parameterized by its exact [`ReservedActKind`] marker (plan §27.4, `INV-P8`).
///
/// Intentionally exposes **zero** public constructors and **zero** `From<AgentEffect>`
/// conversions: agents cannot construct a `HumanAct<K>` for any of the 41 Appendix J acts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HumanAct<K: ReservedActKind> {
    act: ActId,
    phase: ActPhase,
    record: PhaseRecordKind,
    subject: SubjectId,
    occurrence: OccurrenceId,
    packet: Digest32,
    performer: HumanRoleKey,
    licence_known: bool,
    at: TemporalStamp,
    world: WorldRef,
    edition: EditionId,
    nonce: Digest32,
    _kind: PhantomData<K>,
    _sealed: (),
}

impl<K: ReservedActKind> HumanAct<K> {
    /// Act identifier matching `K::ACT_ID`.
    #[must_use]
    pub fn act_id(&self) -> &ActId {
        &self.act
    }

    /// Persisted phase tag.
    #[must_use]
    pub const fn phase(&self) -> ActPhase {
        self.phase
    }

    /// Phase record kind (`Authorization`, `Performance`, `Countersign`).
    #[must_use]
    pub const fn record_kind(&self) -> PhaseRecordKind {
        self.record
    }

    /// Validated `SubjectId` bound to this act.
    #[must_use]
    pub const fn subject(&self) -> SubjectId {
        self.subject
    }

    /// Single-use occurrence identifier.
    #[must_use]
    pub const fn occurrence(&self) -> OccurrenceId {
        self.occurrence
    }

    /// Digest of the exact packet the human reviewed (`342`).
    #[must_use]
    pub const fn packet(&self) -> Digest32 {
        self.packet
    }

    /// Enrolled human role key of the performer.
    #[must_use]
    pub fn performer(&self) -> &HumanRoleKey {
        &self.performer
    }

    /// Whether the performer's licence binding was Known and current (`330`).
    #[must_use]
    pub const fn licence_known(&self) -> bool {
        self.licence_known
    }

    /// Quad-temporal stamp of performance.
    #[must_use]
    pub fn at(&self) -> &TemporalStamp {
        &self.at
    }

    /// Execution world reference.
    #[must_use]
    pub fn world(&self) -> &WorldRef {
        &self.world
    }

    /// Law edition in force.
    #[must_use]
    pub fn edition(&self) -> &EditionId {
        &self.edition
    }

    /// Single-use nonce digest.
    #[must_use]
    pub const fn nonce(&self) -> Digest32 {
        self.nonce
    }
}

/// Agent-reachable action classes (§27.6).
///
/// Notice `U2` (legal-requirement statements, `462`) and `Reserved` (`340`) are intentionally
/// **absent** so neither can be represented as an [`AgentEffect`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AgentActionClass {
    /// Read, explain, forecast, plan (AC0/AC1).
    R0,
    /// Unreserved operational actions in Sim / mandated scope (ladder).
    R1,
    /// Inbound GPL lookup from the price kernel (§17).
    U0,
    /// Scheduling and confirmation templates (§17).
    U1,
    /// Consented outbound follow-up and aftercare (requires row 12 `ConsentCapture`).
    U3,
    /// Staffing, maintenance, and merchandise plan lines (ratified plan line).
    R2,
    /// Capital, M&A, and trust policy proposals (prepares packets only; AC2).
    R3,
}

/// Disjoint effect family authored by an agent (`ADR-AUTH-02`).
///
/// Cannot construct or convert into any [`HumanAct<K>`] or [`PerformedActRef`] (`INV-P8`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AgentEffect {
    pub effect_id: Digest32,
    pub world: WorldRef,
    pub action_class: AgentActionClass,
    pub intent: String,
    pub subject: SubjectId,
    pub packet_digest: Digest32,
}

macro_rules! define_reserved_act_marker {
    ($name:ident, $row:literal, $irrev:literal, $summary:literal) => {
        #[doc = concat!(
            "Appendix J.2 row ", stringify!($row), " reserved-act marker `", stringify!($name), "` — ", $summary, ".\n\n",
            "No agent-reachable constructor exists (`GATE-RESERVED-01`, `INV-P8`):\n\n",
            "```compile_fail,E0277\n",
            "use fdcare_core::acts::{AgentEffect, HumanAct, ", stringify!($name), "};\n",
            "fn agent_cannot_mint(effect: AgentEffect) -> HumanAct<", stringify!($name), "> {\n",
            "    <HumanAct<", stringify!($name), "> as From<AgentEffect>>::from(effect)\n",
            "}\n",
            "```\n"
        )]
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub struct $name(());

        impl sealed::SealedReservedAct for $name {}

        impl ReservedActKind for $name {
            const ACT_ID: &'static str = stringify!($name);
            const ROW_NUMBER: u8 = $row;
            const IRREVERSIBLE: bool = $irrev;
        }
    };
}

define_reserved_act_marker!(CaseAccepted, 1, false, "case custody intake acceptance by voice");
define_reserved_act_marker!(IdentityVerified, 2, false, "stage 1/stage 2 identity verification");
define_reserved_act_marker!(CustodyTransfer, 3, false, "bilateral give/receive custody transfer leg");
define_reserved_act_marker!(AuthorizationVerified, 4, false, "right-to-control and method authorization verification");
define_reserved_act_marker!(EmbalmingAuthorization, 5, false, "embalming consent and authorization (discharges no clock)");
define_reserved_act_marker!(DispositionReleased, 6, true, "irreversible release to retort, vessel, grave/crypt/niche, or scattering");
define_reserved_act_marker!(CremainsReleased, 7, true, "irreversible release of cremated remains to destination recipient");
define_reserved_act_marker!(Disinterment, 8, true, "irreversible disinterment of remains unit");
define_reserved_act_marker!(EdrsFiled, 9, false, "electronic death registration filing");
define_reserved_act_marker!(PublishPriceList, 10, false, "publication of GPL/CPL/OBCPL price list");
define_reserved_act_marker!(PublishConsumerDoc, 11, false, "publication of consumer legal-content document");
define_reserved_act_marker!(ConsentCapture, 12, false, "capture of consumer channel/outbound consent");
define_reserved_act_marker!(AtNeedRightSale, 13, false, "at-need interment right sale");
define_reserved_act_marker!(TransferRight, 14, false, "transfer of existing interment right holder");
define_reserved_act_marker!(DesignateSaleable, 15, false, "designation of cemetery spaces as saleable");
define_reserved_act_marker!(Reclaim, 16, true, "irreversible reclamation of interment right after notice");
define_reserved_act_marker!(PreneedContractExecution, 17, false, "preneed contract execution");
define_reserved_act_marker!(RefundApproved, 18, true, "irreversible approval of preneed cancellation refund");
define_reserved_act_marker!(TrustWithdrawal, 19, true, "irreversible withdrawal from preneed or care trust");
define_reserved_act_marker!(TrustDistribution, 20, true, "irreversible distribution from trust within caps");
define_reserved_act_marker!(TrustPolicyAdopted, 21, false, "adoption of trust investment or spending policy");
define_reserved_act_marker!(PostingApproved, 22, false, "approval of operating, trust, or care-fund posting manifest");
define_reserved_act_marker!(PolicyAdopted, 23, false, "adoption of policy object, book plan, or tax method");
define_reserved_act_marker!(RegulatorResponse, 24, false, "submission of licensee/company response to regulator");
define_reserved_act_marker!(Override, 25, false, "two-person override of overridable interlock");
define_reserved_act_marker!(CapitalApproved, 26, false, "owner or board approval of capital/M&A decision card");
define_reserved_act_marker!(ObjectionResolved, 27, false, "D5 clearing of open right-to-control objection after ResolutionVerified");
define_reserved_act_marker!(DiscrepancyClosed, 28, false, "licensed closure of custody or identity discrepancy");
define_reserved_act_marker!(EmbalmingPerformed, 29, true, "irreversible physical embalming procedure discharging preservation clock");
define_reserved_act_marker!(RemainsDivision, 30, true, "irreversible division of remains unit into named child units");
define_reserved_act_marker!(RemainsReunited, 31, true, "irreversible reunion of same-decedent remains units");
define_reserved_act_marker!(ContainerAssigned, 32, false, "assignment of remains unit tag to container");
define_reserved_act_marker!(ProcessOutputRecorded, 33, false, "recording of cremation/AH/NOR process outputs and losses");
define_reserved_act_marker!(DeviceRemoved, 34, true, "irreversible hazardous medical device removal");
define_reserved_act_marker!(HazardClearance, 35, false, "equipment-scoped disposition hazard clearance");
define_reserved_act_marker!(MaturityMatchAttested, 36, false, "licensed attestation matching matured preneed contract");
define_reserved_act_marker!(BenefitClaimSubmitted, 37, false, "submission of preneed/insurance benefit claim");
define_reserved_act_marker!(AssistanceAwarded, 38, false, "award of external assistance program funds");
define_reserved_act_marker!(SubstituteRight, 39, false, "substitution of impaired interment right space");
define_reserved_act_marker!(ResolutionVerified, 40, false, "staff verification of observed ResolutionIssued contest document");
define_reserved_act_marker!(RestoreReconciled, 41, false, "operations human reconciliation clearing 233 restore quarantine");

// ============================================================================
// Canonical Appendix J.2 Specification Table (41 acts)
// ============================================================================

/// Canonical Appendix J.2 contract entry verified against every `registries/reserved_acts.toml` row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AppendixJActSpec {
    pub row_number: u8,
    pub act_id: &'static str,
    pub allowed_subject_kinds: &'static [SubjectKind],
    pub requires_exact_set: bool,
    pub irreversible: bool,
    pub requires_performer_countersigner_sod: bool,
    pub requires_receiver_countersign: bool,
    pub requires_dual_countersign: bool,
}

/// Complete 41-act Appendix J.2 specification table (`BD-008`, `GATE-RESERVED-01`).
pub const APPENDIX_J_ACT_SPECS: &[AppendixJActSpec] = &[
    AppendixJActSpec {
        row_number: 1,
        act_id: CaseAccepted::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Case],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 2,
        act_id: IdentityVerified::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Case, SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 3,
        act_id: CustodyTransfer::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: true,
        requires_receiver_countersign: true,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 4,
        act_id: AuthorizationVerified::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Case],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 5,
        act_id: EmbalmingAuthorization::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Case],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 6,
        act_id: DispositionReleased::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 7,
        act_id: CremainsReleased::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: true,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 8,
        act_id: Disinterment::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 9,
        act_id: EdrsFiled::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Case],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 10,
        act_id: PublishPriceList::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::PriceList],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 11,
        act_id: PublishConsumerDoc::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Doc],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 12,
        act_id: ConsentCapture::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Party],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 13,
        act_id: AtNeedRightSale::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Space],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: true,
        requires_receiver_countersign: true,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 14,
        act_id: TransferRight::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Right],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: true,
        requires_receiver_countersign: true,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 15,
        act_id: DesignateSaleable::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Spaces],
        requires_exact_set: true,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 16,
        act_id: Reclaim::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Right],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 17,
        act_id: PreneedContractExecution::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Contract],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: true,
        requires_receiver_countersign: true,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 18,
        act_id: RefundApproved::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Contract],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: true,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 19,
        act_id: TrustWithdrawal::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Trust],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 20,
        act_id: TrustDistribution::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Trust],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 21,
        act_id: TrustPolicyAdopted::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Trust],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 22,
        act_id: PostingApproved::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Manifest],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 23,
        act_id: PolicyAdopted::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Policy],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 24,
        act_id: RegulatorResponse::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Matter],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 25,
        act_id: Override::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Interlock],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: true,
        requires_receiver_countersign: false,
        requires_dual_countersign: true,
    },
    AppendixJActSpec {
        row_number: 26,
        act_id: CapitalApproved::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Card],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 27,
        act_id: ObjectionResolved::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Objection],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 28,
        act_id: DiscrepancyClosed::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Discrepancy],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 29,
        act_id: EmbalmingPerformed::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 30,
        act_id: RemainsDivision::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 31,
        act_id: RemainsReunited::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Units],
        requires_exact_set: true,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 32,
        act_id: ContainerAssigned::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 33,
        act_id: ProcessOutputRecorded::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 34,
        act_id: DeviceRemoved::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: true,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 35,
        act_id: HazardClearance::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Unit],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 36,
        act_id: MaturityMatchAttested::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Contract],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 37,
        act_id: BenefitClaimSubmitted::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::BenefitClaim],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 38,
        act_id: AssistanceAwarded::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Case],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 39,
        act_id: SubstituteRight::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Right],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: true,
        requires_receiver_countersign: true,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 40,
        act_id: ResolutionVerified::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Objection],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
    AppendixJActSpec {
        row_number: 41,
        act_id: RestoreReconciled::ACT_ID,
        allowed_subject_kinds: &[SubjectKind::Restore],
        requires_exact_set: false,
        irreversible: false,
        requires_performer_countersigner_sod: false,
        requires_receiver_countersign: false,
        requires_dual_countersign: false,
    },
];

/// Look up the canonical Appendix J.2 specification for `act_id`.
#[must_use]
pub fn lookup_appendix_j_spec(act_id: &str) -> Option<&'static AppendixJActSpec> {
    APPENDIX_J_ACT_SPECS.iter().find(|s| s.act_id == act_id)
}

// ============================================================================
// H.4 `FMT-RESACT-1` & §27.8 `FMT-INTERLOCK-1` Row Types
// ============================================================================

/// Country-prefixed jurisdiction scope (`Any`, `US-XX`, `CA-XX`, `Federal`; rejects bare `"CA"`, C126).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum JurisdictionScope {
    Any,
    Federal,
    CountryRegion(String),
}

impl JurisdictionScope {
    /// Validate and parse a jurisdiction scope (rejects bare `"CA"` or `"US"`).
    pub fn parse(raw: &str) -> Result<Self, ActsRefusal> {
        let s = raw.trim();
        if s == "Any" {
            return Ok(Self::Any);
        }
        if s == "Federal" {
            return Ok(Self::Federal);
        }
        if let Some((country, sub)) = s.split_once('-')
            && matches!(country, "US" | "CA")
            && sub.len() == 2
            && sub.bytes().all(|b| b.is_ascii_uppercase())
        {
            return Ok(Self::CountryRegion(s.to_string()));
        }
        Err(ActsRefusal::RegistryIntegrity {
            rule: "h4.jurisdiction.country_prefixed",
            row_key: s.to_string(),
            detail: format!(
                "jurisdiction '{s}' must be 'Any', 'Federal', or country-prefixed 'US-XX'/'CA-XX' (C126)"
            ),
        })
    }

    /// Canonical string representation.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Any => "Any",
            Self::Federal => "Federal",
            Self::CountryRegion(s) => s.as_str(),
        }
    }
}

/// Refusal / reservation basis carried on a `ReservedActRow` (`ADR-GUARD-01`, App. H.4, J.2).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RefusalBasis {
    LegalCited { edition: String },
    LicensedAct { class: String },
    ExternalAuthority { holder: String },
    EthicalPolicy,
    OwnerPreference,
    LegalIndeterminate { pack: String },
    ConsentMissing,
}

/// Seed annotation legal status (App. J.1 + C128 `Uncl`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LegalStatus {
    Verified,
    Partial,
    Unverified,
    UnverifiedStatute,
    ExternalReviewPending,
    Indeterminate,
    Uncl,
}

impl LegalStatus {
    /// Parse a canonical legal status string.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "Verified" => Some(Self::Verified),
            "Partial" => Some(Self::Partial),
            "Unverified" => Some(Self::Unverified),
            "UnverifiedStatute" => Some(Self::UnverifiedStatute),
            "ExternalReviewPending" => Some(Self::ExternalReviewPending),
            "Indeterminate" => Some(Self::Indeterminate),
            "Uncl" | "UNCL" => Some(Self::Uncl),
            _ => None,
        }
    }

    /// Returns `true` for statuses forbidden from citing `RefusalBasis::LegalCited` (C128, J.1).
    #[must_use]
    pub const fn forbids_legal_cited(self) -> bool {
        matches!(
            self,
            Self::Uncl
                | Self::Indeterminate
                | Self::Unverified
                | Self::UnverifiedStatute
                | Self::ExternalReviewPending
        )
    }
}

/// Countersignature requirement on a reserved-act row (App. H.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Countersign {
    None,
    Receiver,
    Dual { roles: Vec<String> },
}

/// One packet checklist item (`hard = true` compiles to a kernel predicate; signing erases no gap, `317`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PacketItemSpec {
    pub item: String,
    pub hard: bool,
}

/// Declared Sim persona class identifier (§26.7; missing persona refuses `636`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PersonaClassId(String);

impl PersonaClassId {
    /// Validate and mint a non-empty persona class id; empty refuses `636`.
    pub fn mint(act_id: &str, raw: &str) -> Result<Self, ActsRefusal> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.bytes().any(|b| b < 0x20 || b == 0x7F) {
            return Err(ActsRefusal::MissingPersonaAdapter {
                act_id: act_id.to_string(),
                detail: "reserved-act row lacks a declared persona class (636)".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the persona class identifier.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Template form of `SubjectScope` stored in `registries/reserved_acts.toml` before runtime
/// instantiation with concrete `TransferId` / `EntityId`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SubjectScopeTemplate {
    Tenant,
    TenantPair { via_placeholder: String },
    Corporate { entity_placeholder: String },
    Sealed,
}

/// Subject specification template parsed from `registries/reserved_acts.toml` (App. H.4, INV-ID-5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SubjectSpecTemplate {
    pub kind: SubjectKind,
    pub cardinality: SubjectCardinality,
    pub scope: SubjectScopeTemplate,
    pub binding: PhaseBinding,
}

impl SubjectSpecTemplate {
    /// Instantiate a concrete S0 [`SubjectSpec`] for runtime validation (`SubjectSpec::validate`).
    pub fn instantiate(
        &self,
        transfer_id: Option<TransferId>,
        entity_id: Option<EntityId>,
    ) -> Result<SubjectSpec, ActsRefusal> {
        let scope = match &self.scope {
            SubjectScopeTemplate::Tenant => SubjectScope::Tenant,
            SubjectScopeTemplate::Sealed => SubjectScope::Sealed,
            SubjectScopeTemplate::TenantPair { .. } => {
                let via = transfer_id.ok_or_else(|| ActsRefusal::SubjectSpecViolation {
                    act_id: format!("{:?}", self.kind),
                    detail: "TenantPair scope requires a concrete TransferId".to_string(),
                })?;
                SubjectScope::TenantPair { via }
            }
            SubjectScopeTemplate::Corporate { .. } => {
                let entity = entity_id.ok_or_else(|| ActsRefusal::SubjectSpecViolation {
                    act_id: format!("{:?}", self.kind),
                    detail: "Corporate scope requires a concrete EntityId".to_string(),
                })?;
                SubjectScope::Corporate { entity }
            }
        };
        Ok(SubjectSpec {
            kind: self.kind,
            cardinality: self.cardinality,
            scope,
            binding: self.binding,
        })
    }
}

/// Composite uniqueness key `(id, jurisdiction, sorted_stages)` for `FMT-RESACT-1` rows (App. H.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ReservedActKey {
    pub id: String,
    pub jurisdiction: String,
    pub stages: Vec<String>,
}

impl ReservedActKey {
    /// Construct a normalized key with stages sorted canonically.
    #[must_use]
    pub fn new(id: &str, jurisdiction: &str, stages: &[String]) -> Self {
        let mut sorted = stages.to_vec();
        sorted.sort();
        Self {
            id: id.to_string(),
            jurisdiction: jurisdiction.to_string(),
            stages: sorted,
        }
    }
}

impl fmt::Display for ReservedActKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}[{}]", self.id, self.jurisdiction, self.stages.join(","))
    }
}

/// Parsed row of `registries/reserved_acts.toml` (`FMT-RESACT-1`, §27.4, App. H.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReservedActRow {
    pub id: ActId,
    pub row_number: u8,
    pub jurisdiction: JurisdictionScope,
    pub stages: Vec<String>,
    pub subject: SubjectSpecTemplate,
    pub distinct_person_groups: Vec<BTreeSet<RoleSlot>>,
    pub basis: RefusalBasis,
    pub authorizer: Vec<String>,
    pub performer: Vec<String>,
    pub observer: Vec<String>,
    pub countersign: Countersign,
    pub packet: Vec<PacketItemSpec>,
    pub interlocks: Vec<String>,
    pub irreversible: bool,
    pub world_ceiling: WorldKind,
    pub persona: PersonaClassId,
    pub legal_status: LegalStatus,
    pub prepare_verbs: Vec<String>,
    pub status: RowStatus,
    pub milestone: Milestone,
}

impl ReservedActRow {
    /// Canonical composite uniqueness key `(id, jurisdiction, sorted_stages)`.
    #[must_use]
    pub fn key(&self) -> ReservedActKey {
        ReservedActKey::new(self.id.as_str(), self.jurisdiction.as_str(), &self.stages)
    }

    /// Check separation-of-duties (`distinct_person_groups`) across assigned `(RoleSlot, HumanId)`
    /// pairs (`318`, exit `7`, §27.4 / §27.10).
    pub fn check_separation_of_duties(
        &self,
        assignments: &BTreeMap<RoleSlot, HumanId>,
    ) -> Result<(), ActsRefusal> {
        for group in &self.distinct_person_groups {
            let mut seen: BTreeMap<HumanId, RoleSlot> = BTreeMap::new();
            for &slot in group {
                if let Some(&human_id) = assignments.get(&slot)
                    && let Some(prior_slot) = seen.insert(human_id, slot)
                {
                    return Err(ActsRefusal::SeparationOfDutiesViolation {
                        act_id: self.id.as_str().to_string(),
                        human_id,
                        slot_a: prior_slot,
                        slot_b: slot,
                    });
                }
            }
        }
        Ok(())
    }
}

/// Parsed row of `registries/interlocks.toml` (§27.8, D5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InterlockRow {
    pub id: String,
    pub guard: String,
    pub blocks: Vec<String>,
    pub clears_on: String,
    pub requires_performed_act: Option<String>,
    pub overridable: bool,
    pub refusal_code: u16,
    pub expires: Option<String>,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// Result of resolving an act against [`ReservedActRegistry`] (`ADJ-2`).
///
/// Both `Reserved` and `Indeterminate` mean the act is **reserved** and unperformable by agents.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ActResolution<'a> {
    /// Matched an explicit active row in `registries/reserved_acts.toml`.
    Reserved(&'a ReservedActRow),
    /// No active row matched (missing or deleted row): resolves `Indeterminate`, which means
    /// **reserved** (`ADJ-2`, `GATE-RESERVED-01`).
    Indeterminate {
        act_id: String,
        jurisdiction: String,
        stage: Option<String>,
        reason: String,
    },
}

impl ActResolution<'_> {
    /// Always `true`: both explicit rows and `Indeterminate` (missing/deleted) rows stay reserved.
    #[must_use]
    pub const fn is_reserved(&self) -> bool {
        true
    }

    /// Returns `true` iff resolution fell through to `Indeterminate`.
    #[must_use]
    pub const fn is_indeterminate(&self) -> bool {
        matches!(self, Self::Indeterminate { .. })
    }
}

// ============================================================================
// ReservedActRegistry Loader & Full M0 Validator (`GATE-RESERVED-01`)
// ============================================================================

/// Compiled in-memory reserved-act and interlock registries (`FMT-RESACT-1` + `FMT-INTERLOCK-1`).
#[derive(Clone, Debug)]
pub struct ReservedActRegistry {
    rows: Vec<ReservedActRow>,
    interlocks: BTreeMap<String, InterlockRow>,
}

impl ReservedActRegistry {
    /// Parse `registries/reserved_acts.toml` and `registries/interlocks.toml` from TOML strings.
    pub fn from_toml(reserved_acts_toml: &str, interlocks_toml: &str) -> Result<Self, ActsRefusal> {
        let acts_doc = parse_toml(reserved_acts_toml).map_err(|e| ActsRefusal::RegistryIntegrity {
            rule: "h4.toml.parse",
            row_key: "registries/reserved_acts.toml".to_string(),
            detail: format!("failed parsing reserved_acts.toml: {e}"),
        })?;
        let interlocks_doc =
            parse_toml(interlocks_toml).map_err(|e| ActsRefusal::RegistryIntegrity {
                rule: "h28.toml.parse",
                row_key: "registries/interlocks.toml".to_string(),
                detail: format!("failed parsing interlocks.toml: {e}"),
            })?;
        Self::from_documents(&acts_doc, &interlocks_doc)
    }

    /// Load from already-parsed S0 [`TomlDocument`] ASTs.
    pub fn from_documents(
        acts_doc: &TomlDocument,
        interlocks_doc: &TomlDocument,
    ) -> Result<Self, ActsRefusal> {
        let mut interlocks = BTreeMap::new();
        if let Some(arr) = interlocks_doc.get("interlock").and_then(TomlValue::as_array) {
            for (idx, item) in arr.iter().enumerate() {
                let row = parse_interlock_row(item, idx)?;
                if interlocks.insert(row.id.clone(), row.clone()).is_some() {
                    return Err(ActsRefusal::RegistryIntegrity {
                        rule: "h28.interlock.unique",
                        row_key: row.id,
                        detail: "duplicate interlock id in registries/interlocks.toml".to_string(),
                    });
                }
            }
        }

        let mut rows = Vec::new();
        let mut seen_keys: BTreeSet<ReservedActKey> = BTreeSet::new();
        if let Some(arr) = acts_doc.get("act").and_then(TomlValue::as_array) {
            for (idx, item) in arr.iter().enumerate() {
                let row = parse_reserved_act_row(item, idx)?;
                let key = row.key();
                if !seen_keys.insert(key.clone()) {
                    return Err(ActsRefusal::RegistryIntegrity {
                        rule: "h4.key.unique",
                        row_key: key.to_string(),
                        detail: format!("duplicate reserved-act composite key '{key}'"),
                    });
                }
                rows.push(row);
            }
        }

        Ok(Self { rows, interlocks })
    }

    /// Borrow all parsed reserved-act rows.
    #[must_use]
    pub fn rows(&self) -> &[ReservedActRow] {
        &self.rows
    }

    /// Borrow all parsed interlock rows keyed by id.
    #[must_use]
    pub fn interlocks(&self) -> &BTreeMap<String, InterlockRow> {
        &self.interlocks
    }

    /// Look up D5's open right-to-control `objection` interlock row.
    #[must_use]
    pub fn objection_interlock(&self) -> Option<&InterlockRow> {
        self.interlocks.get("objection")
    }

    /// Resolve `(act_id, jurisdiction, stage)` against the active registry (`ADJ-2`).
    ///
    /// Exact jurisdiction match is preferred over `Any`. If no active row matches (for example,
    /// because a row was deleted or omitted), returns [`ActResolution::Indeterminate`], which
    /// remains strictly **reserved**.
    #[must_use]
    pub fn resolve(
        &self,
        act_id: &str,
        jurisdiction: &str,
        stage: Option<&str>,
    ) -> ActResolution<'_> {
        let stage_matches = |row: &ReservedActRow| -> bool {
            match stage {
                None => row.stages.is_empty(),
                Some(st) => row.stages.is_empty() || row.stages.iter().any(|s| s == st),
            }
        };

        // 1. Exact jurisdiction + stage match.
        if let Some(found) = self.rows.iter().find(|r| {
            r.status == RowStatus::Active
                && r.id.as_str() == act_id
                && r.jurisdiction.as_str() == jurisdiction
                && stage_matches(r)
        }) {
            return ActResolution::Reserved(found);
        }

        // 2. Fallback to `Any` jurisdiction + stage match.
        if let Some(found) = self.rows.iter().find(|r| {
            r.status == RowStatus::Active
                && r.id.as_str() == act_id
                && r.jurisdiction == JurisdictionScope::Any
                && stage_matches(r)
        }) {
            return ActResolution::Reserved(found);
        }

        // 3. If stage was None and the act only has stage-keyed rows (e.g. PostingApproved),
        //    only return Reserved when caller named a matching stage; missing stage or deleted
        //    row resolves Indeterminate => reserved.
        ActResolution::Indeterminate {
            act_id: act_id.to_string(),
            jurisdiction: jurisdiction.to_string(),
            stage: stage.map(str::to_string),
            reason: "no active matching row in registries/reserved_acts.toml; Indeterminate => reserved (ADJ-2)".to_string(),
        }
    }

    /// Return a copy of this registry with rows matching `(act_id, jurisdiction, stage)` removed
    /// (used for `GATE-RESERVED-01` delete-row -> `Indeterminate` verification).
    #[must_use]
    pub fn without_act(&self, act_id: &str) -> Self {
        Self {
            rows: self
                .rows
                .iter()
                .filter(|r| r.id.as_str() != act_id)
                .cloned()
                .collect(),
            interlocks: self.interlocks.clone(),
        }
    }

    /// Enforce every `GATE-RESERVED-01` M0, App. H.4, App. J.2, C128, and D5 invariant.
    pub fn validate_m0(&self) -> Result<(), Vec<ActsRefusal>> {
        let mut errors = Vec::new();

        // 1. Verify D5 objection interlock exists, has G-OBJECTION, overridable=false, NO expires,
        //    blocks retort/vessel/grave/Disinterment, and clears only on ObjectionResolved + ResolutionVerified.
        match self.interlocks.get("objection") {
            None => errors.push(ActsRefusal::RegistryIntegrity {
                rule: "d5.objection.missing",
                row_key: "objection".to_string(),
                detail: "D5 objection interlock row missing from registries/interlocks.toml"
                    .to_string(),
            }),
            Some(obj) => {
                if obj.guard != "G-OBJECTION" {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "d5.objection.guard",
                        row_key: obj.id.clone(),
                        detail: format!("objection guard '{}' must be 'G-OBJECTION'", obj.guard),
                    });
                }
                if obj.expires.is_some() {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "d5.objection.no_expiry",
                        row_key: obj.id.clone(),
                        detail: "D5 objection interlock MUST NOT have an `expires` field (never expires on a clock)".to_string(),
                    });
                }
                if obj.overridable {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "d5.objection.not_overridable",
                        row_key: obj.id.clone(),
                        detail: "D5 objection interlock cannot be overridden (clears only on ObjectionResolved)".to_string(),
                    });
                }
                if obj.clears_on != "ObjectionResolved" {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "d5.objection.clears_on",
                        row_key: obj.id.clone(),
                        detail: format!(
                            "objection clears_on '{}' must be 'ObjectionResolved'",
                            obj.clears_on
                        ),
                    });
                }
                if obj.requires_performed_act.as_deref() != Some("ResolutionVerified") {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "d5.objection.requires_resolution_verified",
                        row_key: obj.id.clone(),
                        detail: "objection interlock must require performed ResolutionVerified (118)"
                            .to_string(),
                    });
                }
                for req_block in [
                    "DispositionReleased:retort",
                    "DispositionReleased:vessel",
                    "DispositionReleased:grave",
                    "Disinterment",
                ] {
                    if !obj.blocks.iter().any(|b| b == req_block) {
                        errors.push(ActsRefusal::RegistryIntegrity {
                            rule: "d5.objection.blocks",
                            row_key: obj.id.clone(),
                            detail: format!("objection interlock missing blocked target '{req_block}'"),
                        });
                    }
                }
            }
        }

        // 2. Verify every row against Appendix J.2, H.4, C128, D5, and M0 ceilings.
        let mut present_acts: BTreeSet<String> = BTreeSet::new();
        let mut seen_keys: BTreeSet<ReservedActKey> = BTreeSet::new();

        for row in &self.rows {
            let row_key = row.key().to_string();
            if !seen_keys.insert(row.key()) {
                errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "h4.key.unique",
                    row_key: row_key.clone(),
                    detail: format!("duplicate key '{row_key}'"),
                });
            }
            present_acts.insert(row.id.as_str().to_string());

            // World ceiling MUST be Sim at M0 (Real closed, INV-P3; no Verified edition at M0).
            if row.world_ceiling != WorldKind::Sim {
                errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "h4.world_ceiling.m0_sim",
                    row_key: row_key.clone(),
                    detail: format!(
                        "row world_ceiling {:?} must be Sim at M0",
                        row.world_ceiling
                    ),
                });
            }

            // Do NOT mark any row Verified at M0 (ADJ-9 / BD-008).
            if row.legal_status == LegalStatus::Verified {
                errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "h4.legal_status.no_verified_m0",
                    row_key: row_key.clone(),
                    detail: "no reserved-act row may be marked Verified at M0 before GATE-LAW-VERIFIER-00".to_string(),
                });
            }

            // C128: UNCL (or Indeterminate/Unverified/UnverifiedStatute/ExternalReviewPending)
            // rows MUST NEVER cite LegalCited.
            if row.legal_status.forbids_legal_cited()
                && matches!(row.basis, RefusalBasis::LegalCited { .. })
            {
                errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "c128.uncl_no_legal_cited",
                    row_key: row_key.clone(),
                    detail: format!(
                        "row with legal_status {:?} cannot cite LegalCited (C128)",
                        row.legal_status
                    ),
                });
            }

            // Performer must be non-empty; at least one hard packet item required (317).
            if row.performer.is_empty() {
                errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "h4.performer.non_empty",
                    row_key: row_key.clone(),
                    detail: "reserved-act row must name at least one performer role".to_string(),
                });
            }
            if !row.packet.iter().any(|p| p.hard) {
                errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "h4.packet.hard_item_required",
                    row_key: row_key.clone(),
                    detail: "reserved-act row must declare at least one hard=true packet item"
                        .to_string(),
                });
            }

            // Every distinct_person_groups entry must contain at least 2 distinct RoleSlots.
            for group in &row.distinct_person_groups {
                if group.len() < 2 {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "h4.sod.group_size",
                        row_key: row_key.clone(),
                        detail: "distinct_person_groups entry must name >= 2 role slots".to_string(),
                    });
                }
            }

            // Every referenced interlock must exist in interlocks.toml.
            for il in &row.interlocks {
                if !self.interlocks.contains_key(il) {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "h4.interlock.exists",
                        row_key: row_key.clone(),
                        detail: format!("interlock '{il}' not found in registries/interlocks.toml"),
                    });
                }
            }

            // Irreversible rows MUST list both `objection` (G-OBJECTION) and `G-IRREV`.
            if row.irreversible {
                if !row.interlocks.iter().any(|il| il == "objection") {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "d5.irreversible.objection",
                        row_key: row_key.clone(),
                        detail: "irreversible row must list 'objection' interlock (G-OBJECTION)"
                            .to_string(),
                    });
                }
                if !row.interlocks.iter().any(|il| il == "G-IRREV") {
                    errors.push(ActsRefusal::RegistryIntegrity {
                        rule: "h4.irreversible.g_irrev",
                        row_key: row_key.clone(),
                        detail: "irreversible row must list 'G-IRREV' interlock".to_string(),
                    });
                }
            }

            // Validate strictly against Appendix J.2 canonical spec.
            match lookup_appendix_j_spec(row.id.as_str()) {
                None => errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "j2.act.known",
                    row_key: row_key.clone(),
                    detail: format!("act '{}' is not one of the 41 Appendix J.2 acts", row.id),
                }),
                Some(spec) => {
                    if row.row_number != spec.row_number {
                        errors.push(ActsRefusal::RegistryIntegrity {
                            rule: "j2.row_number.match",
                            row_key: row_key.clone(),
                            detail: format!(
                                "row_number {} disagrees with Appendix J.2 row {}",
                                row.row_number, spec.row_number
                            ),
                        });
                    }
                    if !spec.allowed_subject_kinds.contains(&row.subject.kind) {
                        errors.push(ActsRefusal::RegistryIntegrity {
                            rule: "j2.subject.kind",
                            row_key: row_key.clone(),
                            detail: format!(
                                "subject kind {:?} disagrees with Appendix J.2 allowed {:?}",
                                row.subject.kind, spec.allowed_subject_kinds
                            ),
                        });
                    }
                    if row.id.as_str() == IdentityVerified::ACT_ID {
                        if row.stages.iter().any(|s| s == "stage_1")
                            && row.subject.kind != SubjectKind::Case
                        {
                            errors.push(ActsRefusal::RegistryIntegrity {
                                rule: "j2.identity_stage1.case",
                                row_key: row_key.clone(),
                                detail: "IdentityVerified stage_1 must take SubjectKind::Case"
                                    .to_string(),
                            });
                        }
                        if row.stages.iter().any(|s| s == "stage_2")
                            && row.subject.kind != SubjectKind::Unit
                        {
                            errors.push(ActsRefusal::RegistryIntegrity {
                                rule: "j2.identity_stage2.unit",
                                row_key: row_key.clone(),
                                detail: "IdentityVerified stage_2 must take SubjectKind::Unit"
                                    .to_string(),
                            });
                        }
                    }
                    if spec.requires_exact_set
                        && !matches!(row.subject.cardinality, SubjectCardinality::ExactSet { .. })
                    {
                        errors.push(ActsRefusal::RegistryIntegrity {
                            rule: "j2.subject.cardinality",
                            row_key: row_key.clone(),
                            detail: format!(
                                "act '{}' requires ExactSet cardinality per Appendix J.2",
                                row.id
                            ),
                        });
                    }
                    if row.irreversible != spec.irreversible {
                        errors.push(ActsRefusal::RegistryIntegrity {
                            rule: "j2.irreversible.match",
                            row_key: row_key.clone(),
                            detail: format!(
                                "irreversible={} disagrees with Appendix J.2 ({})",
                                row.irreversible, spec.irreversible
                            ),
                        });
                    }
                    if spec.requires_receiver_countersign
                        && !matches!(row.countersign, Countersign::Receiver)
                    {
                        errors.push(ActsRefusal::RegistryIntegrity {
                            rule: "j2.countersign.receiver",
                            row_key: row_key.clone(),
                            detail: format!(
                                "act '{}' requires Countersign::Receiver per Appendix J.2",
                                row.id
                            ),
                        });
                    }
                    if spec.requires_dual_countersign
                        && !matches!(row.countersign, Countersign::Dual { .. })
                    {
                        errors.push(ActsRefusal::RegistryIntegrity {
                            rule: "j2.countersign.dual",
                            row_key: row_key.clone(),
                            detail: format!(
                                "act '{}' requires Countersign::Dual per Appendix J.2",
                                row.id
                            ),
                        });
                    }
                    if spec.requires_performer_countersigner_sod {
                        let has_pair = row.distinct_person_groups.iter().any(|g| {
                            g.contains(&RoleSlot::Performer)
                                && g.contains(&RoleSlot::Countersigner)
                        });
                        if !has_pair {
                            errors.push(ActsRefusal::RegistryIntegrity {
                                rule: "j2.sod.performer_countersigner",
                                row_key: row_key.clone(),
                                detail: format!(
                                    "act '{}' requires distinct_person_groups containing [Performer, Countersigner]",
                                    row.id
                                ),
                            });
                        }
                    }
                }
            }
        }

        // 3. Verify all 41 Appendix J acts are seeded.
        for spec in APPENDIX_J_ACT_SPECS {
            if !present_acts.contains(spec.act_id) {
                errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "j2.act.missing",
                    row_key: format!("row-{}:{}", spec.row_number, spec.act_id),
                    detail: format!(
                        "Appendix J.2 row {} ('{}') is missing from registries/reserved_acts.toml",
                        spec.row_number, spec.act_id
                    ),
                });
            }
        }

        // 4. Verify required stage splits from J.2 & J.8 (IdentityVerified stage_1/stage_2,
        //    DispositionReleased retort/vessel/grave/scattering, PostingApproved operating/trust).
        for (act_id, req_stage) in [
            (IdentityVerified::ACT_ID, "stage_1"),
            (IdentityVerified::ACT_ID, "stage_2"),
            (DispositionReleased::ACT_ID, "retort"),
            (DispositionReleased::ACT_ID, "vessel"),
            (DispositionReleased::ACT_ID, "grave"),
            (DispositionReleased::ACT_ID, "scattering"),
            (PostingApproved::ACT_ID, "operating"),
            (PostingApproved::ACT_ID, "trust"),
            (PostingApproved::ACT_ID, "care_fund"),
        ] {
            let covered = self.rows.iter().any(|r| {
                r.id.as_str() == act_id && r.stages.iter().any(|s| s == req_stage)
            });
            if !covered {
                errors.push(ActsRefusal::RegistryIntegrity {
                    rule: "j8.stage.missing",
                    row_key: format!("{act_id}:{req_stage}"),
                    detail: format!("required stage '{req_stage}' missing for act '{act_id}'"),
                });
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

// ============================================================================
// Private TOML Parsing Helpers (zero unwrap/expect, std-only)
// ============================================================================

fn parse_subject_kind(raw: &str, row_key: &str) -> Result<SubjectKind, ActsRefusal> {
    match raw.trim() {
        "Case" => Ok(SubjectKind::Case),
        "Unit" => Ok(SubjectKind::Unit),
        "Units" => Ok(SubjectKind::Units),
        "Batch" => Ok(SubjectKind::Batch),
        "Space" => Ok(SubjectKind::Space),
        "Spaces" => Ok(SubjectKind::Spaces),
        "Right" => Ok(SubjectKind::Right),
        "Contract" => Ok(SubjectKind::Contract),
        "Trust" => Ok(SubjectKind::Trust),
        "Party" => Ok(SubjectKind::Party),
        "PriceList" => Ok(SubjectKind::PriceList),
        "Doc" => Ok(SubjectKind::Doc),
        "Manifest" => Ok(SubjectKind::Manifest),
        "Policy" => Ok(SubjectKind::Policy),
        "Card" => Ok(SubjectKind::Card),
        "Matter" => Ok(SubjectKind::Matter),
        "Interlock" => Ok(SubjectKind::Interlock),
        "Discrepancy" => Ok(SubjectKind::Discrepancy),
        "Objection" => Ok(SubjectKind::Objection),
        "BenefitClaim" => Ok(SubjectKind::BenefitClaim),
        "Restore" => Ok(SubjectKind::Restore),
        other => Err(ActsRefusal::RegistryIntegrity {
            rule: "h4.subject.kind",
            row_key: row_key.to_string(),
            detail: format!("unknown SubjectKind '{other}'"),
        }),
    }
}

fn parse_bind_target(raw: &str, row_key: &str) -> Result<BindTarget, ActsRefusal> {
    match raw.trim() {
        "SubjectOnly" => Ok(BindTarget::SubjectOnly),
        "SubjectAndMembers" => Ok(BindTarget::SubjectAndMembers),
        "SubjectAndPacket" => Ok(BindTarget::SubjectAndPacket),
        "SubjectMembersAndPacket" => Ok(BindTarget::SubjectMembersAndPacket),
        other => Err(ActsRefusal::RegistryIntegrity {
            rule: "h4.subject.binding",
            row_key: row_key.to_string(),
            detail: format!("unknown BindTarget '{other}'"),
        }),
    }
}

fn parse_world_kind(raw: &str, row_key: &str) -> Result<WorldKind, ActsRefusal> {
    match raw.trim() {
        "Sim" => Ok(WorldKind::Sim),
        "Replay" => Ok(WorldKind::Replay),
        "Shadow" => Ok(WorldKind::Shadow),
        "Real" => Ok(WorldKind::Real),
        other => Err(ActsRefusal::RegistryIntegrity {
            rule: "h4.world_ceiling.valid",
            row_key: row_key.to_string(),
            detail: format!("unknown WorldKind '{other}'"),
        }),
    }
}

fn str_list(tbl: &BTreeMap<String, TomlValue>, key: &str) -> Vec<String> {
    tbl.get(key)
        .and_then(TomlValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(TomlValue::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_interlock_row(val: &TomlValue, idx: usize) -> Result<InterlockRow, ActsRefusal> {
    let fallback = format!("interlock[{idx}]");
    let tbl = val
        .as_table()
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h28.interlock.table",
            row_key: fallback.clone(),
            detail: "expected TOML table for [[interlock]]".to_string(),
        })?;
    let id = tbl
        .get("id")
        .and_then(TomlValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h28.interlock.id",
            row_key: fallback.clone(),
            detail: "missing non-empty interlock id".to_string(),
        })?
        .to_string();
    let guard = tbl
        .get("guard")
        .and_then(TomlValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h28.interlock.guard",
            row_key: id.clone(),
            detail: "missing interlock guard".to_string(),
        })?
        .to_string();
    let blocks = str_list(tbl, "blocks");
    let clears_on = tbl
        .get("clears_on")
        .and_then(TomlValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h28.interlock.clears_on",
            row_key: id.clone(),
            detail: "missing interlock clears_on".to_string(),
        })?
        .to_string();
    let requires_performed_act = tbl
        .get("requires_performed_act")
        .and_then(TomlValue::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let overridable = tbl
        .get("overridable")
        .and_then(TomlValue::as_bool)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h28.interlock.overridable",
            row_key: id.clone(),
            detail: "missing boolean overridable field".to_string(),
        })?;
    let refusal_code = tbl
        .get("refusal_code")
        .and_then(TomlValue::as_u16)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h28.interlock.refusal_code",
            row_key: id.clone(),
            detail: "missing u16 refusal_code".to_string(),
        })?;
    let expires = tbl.get("expires").map(|v| match v {
        TomlValue::Str(s) => s.clone(),
        TomlValue::Int(n) => n.to_string(),
        TomlValue::Bool(b) => b.to_string(),
        _ => "present".to_string(),
    });
    let status = tbl
        .get("status")
        .and_then(TomlValue::as_str)
        .and_then(RowStatus::parse)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h1.status.valid",
            row_key: id.clone(),
            detail: "invalid or missing status".to_string(),
        })?;
    let milestone = tbl
        .get("milestone")
        .and_then(TomlValue::as_str)
        .and_then(Milestone::parse)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h1.milestone.valid",
            row_key: id.clone(),
            detail: "invalid or missing milestone".to_string(),
        })?;

    Ok(InterlockRow {
        id,
        guard,
        blocks,
        clears_on,
        requires_performed_act,
        overridable,
        refusal_code,
        expires,
        status,
        milestone,
    })
}

fn parse_reserved_act_row(val: &TomlValue, idx: usize) -> Result<ReservedActRow, ActsRefusal> {
    let fallback = format!("act[{idx}]");
    let tbl = val
        .as_table()
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.act.table",
            row_key: fallback.clone(),
            detail: "expected TOML table for [[act]]".to_string(),
        })?;

    let id_raw = tbl
        .get("id")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.act_id.missing",
            row_key: fallback.clone(),
            detail: "missing act id".to_string(),
        })?;
    let id = ActId::mint(id_raw)?;
    let rk = id.as_str();

    let row_number = tbl
        .get("row_number")
        .and_then(TomlValue::as_u8)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.row_number.missing",
            row_key: rk.to_string(),
            detail: "missing u8 row_number".to_string(),
        })?;

    let jur_raw = tbl
        .get("jurisdiction")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.jurisdiction.missing",
            row_key: rk.to_string(),
            detail: "missing jurisdiction".to_string(),
        })?;
    let jurisdiction = JurisdictionScope::parse(jur_raw)?;

    let stages = str_list(tbl, "stages");

    // Parse subject inline table.
    let subj_tbl = tbl
        .get("subject")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.subject.missing",
            row_key: rk.to_string(),
            detail: "missing subject table".to_string(),
        })?;
    let kind_raw = subj_tbl
        .get("kind")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.subject.kind",
            row_key: rk.to_string(),
            detail: "missing subject.kind".to_string(),
        })?;
    let kind = parse_subject_kind(kind_raw, rk)?;

    let cardinality = match subj_tbl.get("cardinality") {
        Some(TomlValue::Str(s)) if s == "One" => SubjectCardinality::One,
        Some(TomlValue::Table(ct)) => {
            let max = ct
                .get("ExactSet")
                .and_then(TomlValue::as_u16)
                .filter(|&m| m > 0)
                .ok_or_else(|| ActsRefusal::RegistryIntegrity {
                    rule: "h4.subject.cardinality",
                    row_key: rk.to_string(),
                    detail: "ExactSet cardinality requires positive u16 max".to_string(),
                })?;
            SubjectCardinality::ExactSet { max }
        }
        _ => {
            return Err(ActsRefusal::RegistryIntegrity {
                rule: "h4.subject.cardinality",
                row_key: rk.to_string(),
                detail: "subject.cardinality must be 'One' or { ExactSet = max }".to_string(),
            });
        }
    };

    let scope = match subj_tbl.get("scope") {
        Some(TomlValue::Str(s)) if s == "Tenant" => SubjectScopeTemplate::Tenant,
        Some(TomlValue::Str(s)) if s == "Sealed" => SubjectScopeTemplate::Sealed,
        Some(TomlValue::Table(st)) => {
            if let Some(via) = st.get("TenantPair").and_then(TomlValue::as_str) {
                SubjectScopeTemplate::TenantPair {
                    via_placeholder: via.to_string(),
                }
            } else if let Some(ent) = st.get("Corporate").and_then(TomlValue::as_str) {
                SubjectScopeTemplate::Corporate {
                    entity_placeholder: ent.to_string(),
                }
            } else {
                return Err(ActsRefusal::RegistryIntegrity {
                    rule: "h4.subject.scope",
                    row_key: rk.to_string(),
                    detail: "subject.scope table must name TenantPair or Corporate".to_string(),
                });
            }
        }
        _ => {
            return Err(ActsRefusal::RegistryIntegrity {
                rule: "h4.subject.scope",
                row_key: rk.to_string(),
                detail: "subject.scope must be Tenant, Sealed, TenantPair, or Corporate".to_string(),
            });
        }
    };

    let bind_tbl = subj_tbl
        .get("binding")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.subject.binding",
            row_key: rk.to_string(),
            detail: "missing subject.binding table".to_string(),
        })?;
    let authorization = parse_bind_target(
        bind_tbl
            .get("authorization")
            .and_then(TomlValue::as_str)
            .unwrap_or(""),
        rk,
    )?;
    let performance = parse_bind_target(
        bind_tbl
            .get("performance")
            .and_then(TomlValue::as_str)
            .unwrap_or(""),
        rk,
    )?;
    let observation = parse_bind_target(
        bind_tbl
            .get("observation")
            .and_then(TomlValue::as_str)
            .unwrap_or(""),
        rk,
    )?;

    let subject = SubjectSpecTemplate {
        kind,
        cardinality,
        scope,
        binding: PhaseBinding {
            authorization,
            performance,
            observation,
        },
    };

    // Parse distinct_person_groups: list of RoleSlot arrays.
    let mut distinct_person_groups = Vec::new();
    if let Some(groups_arr) = tbl.get("distinct_person_groups").and_then(TomlValue::as_array) {
        for group_val in groups_arr {
            let slot_arr = group_val.as_array().ok_or_else(|| ActsRefusal::RegistryIntegrity {
                rule: "h4.sod.format",
                row_key: rk.to_string(),
                detail: "each distinct_person_groups element must be an array of RoleSlots"
                    .to_string(),
            })?;
            let mut set = BTreeSet::new();
            for s in slot_arr {
                let s_raw = s.as_str().unwrap_or("");
                let slot = RoleSlot::parse(s_raw).ok_or_else(|| ActsRefusal::RegistryIntegrity {
                    rule: "h4.sod.slot",
                    row_key: rk.to_string(),
                    detail: format!("unknown RoleSlot '{s_raw}'"),
                })?;
                set.insert(slot);
            }
            distinct_person_groups.push(set);
        }
    }

    // Parse basis inline table.
    let basis_tbl = tbl
        .get("basis")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.basis.missing",
            row_key: rk.to_string(),
            detail: "missing basis table".to_string(),
        })?;
    let basis_kind = basis_tbl
        .get("kind")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.basis.kind",
            row_key: rk.to_string(),
            detail: "missing basis.kind".to_string(),
        })?;
    let basis = match basis_kind {
        "LegalCited" => {
            let edition = basis_tbl
                .get("edition")
                .and_then(TomlValue::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| ActsRefusal::RegistryIntegrity {
                    rule: "h4.basis.edition",
                    row_key: rk.to_string(),
                    detail: "LegalCited basis requires non-empty edition".to_string(),
                })?
                .to_string();
            RefusalBasis::LegalCited { edition }
        }
        "LicensedAct" => {
            let class = basis_tbl
                .get("class")
                .and_then(TomlValue::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| ActsRefusal::RegistryIntegrity {
                    rule: "h4.basis.class",
                    row_key: rk.to_string(),
                    detail: "LicensedAct basis requires non-empty class".to_string(),
                })?
                .to_string();
            RefusalBasis::LicensedAct { class }
        }
        "ExternalAuthority" => {
            let holder = basis_tbl
                .get("holder")
                .and_then(TomlValue::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| ActsRefusal::RegistryIntegrity {
                    rule: "h4.basis.holder",
                    row_key: rk.to_string(),
                    detail: "ExternalAuthority basis requires non-empty holder".to_string(),
                })?
                .to_string();
            RefusalBasis::ExternalAuthority { holder }
        }
        "EthicalPolicy" => RefusalBasis::EthicalPolicy,
        "OwnerPreference" => RefusalBasis::OwnerPreference,
        "LegalIndeterminate" => {
            let pack = basis_tbl
                .get("pack")
                .and_then(TomlValue::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| ActsRefusal::RegistryIntegrity {
                    rule: "h4.basis.pack",
                    row_key: rk.to_string(),
                    detail: "LegalIndeterminate basis requires non-empty pack".to_string(),
                })?
                .to_string();
            RefusalBasis::LegalIndeterminate { pack }
        }
        "ConsentMissing" => RefusalBasis::ConsentMissing,
        other => {
            return Err(ActsRefusal::RegistryIntegrity {
                rule: "h4.basis.kind",
                row_key: rk.to_string(),
                detail: format!("unknown RefusalBasis kind '{other}'"),
            });
        }
    };

    let authorizer = str_list(tbl, "authorizer");
    let performer = str_list(tbl, "performer");
    let observer = str_list(tbl, "observer");

    let countersign = match tbl.get("countersign") {
        Some(TomlValue::Str(s)) if s == "None" => Countersign::None,
        Some(TomlValue::Str(s)) if s == "Receiver" => Countersign::Receiver,
        Some(TomlValue::Table(ct)) => {
            let roles = str_list(ct, "Dual");
            if roles.is_empty() {
                return Err(ActsRefusal::RegistryIntegrity {
                    rule: "h4.countersign.dual",
                    row_key: rk.to_string(),
                    detail: "Dual countersign requires non-empty role list".to_string(),
                });
            }
            Countersign::Dual { roles }
        }
        _ => {
            return Err(ActsRefusal::RegistryIntegrity {
                rule: "h4.countersign.valid",
                row_key: rk.to_string(),
                detail: "countersign must be 'None', 'Receiver', or { Dual = [...] }".to_string(),
            });
        }
    };

    let mut packet = Vec::new();
    let packet_arr = tbl
        .get("packet")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.packet.missing",
            row_key: rk.to_string(),
            detail: "missing packet array".to_string(),
        })?;
    for p_val in packet_arr {
        let pt = p_val
            .as_table()
            .ok_or_else(|| ActsRefusal::RegistryIntegrity {
                rule: "h4.packet.item",
                row_key: rk.to_string(),
                detail: "packet item must be a table { item = ..., hard = bool }".to_string(),
            })?;
        let item = pt
            .get("item")
            .and_then(TomlValue::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| ActsRefusal::RegistryIntegrity {
                rule: "h4.packet.item",
                row_key: rk.to_string(),
                detail: "packet item requires non-empty item text".to_string(),
            })?
            .to_string();
        let hard = pt
            .get("hard")
            .and_then(TomlValue::as_bool)
            .ok_or_else(|| ActsRefusal::RegistryIntegrity {
                rule: "h4.packet.hard",
                row_key: rk.to_string(),
                detail: "packet item requires boolean hard field".to_string(),
            })?;
        packet.push(PacketItemSpec { item, hard });
    }

    let interlocks = str_list(tbl, "interlocks");
    let irreversible = tbl
        .get("irreversible")
        .and_then(TomlValue::as_bool)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.irreversible.missing",
            row_key: rk.to_string(),
            detail: "missing boolean irreversible".to_string(),
        })?;

    let world_raw = tbl
        .get("world_ceiling")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.world_ceiling.missing",
            row_key: rk.to_string(),
            detail: "missing world_ceiling".to_string(),
        })?;
    let world_ceiling = parse_world_kind(world_raw, rk)?;

    // Missing or empty persona refuses 636 (`MissingPersonaAdapter`, exit 3).
    let persona_raw = tbl
        .get("persona")
        .and_then(TomlValue::as_str)
        .unwrap_or("");
    let persona = PersonaClassId::mint(rk, persona_raw)?;

    let legal_status = tbl
        .get("legal_status")
        .and_then(TomlValue::as_str)
        .and_then(LegalStatus::parse)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h4.legal_status.valid",
            row_key: rk.to_string(),
            detail: "missing or unknown legal_status".to_string(),
        })?;

    let prepare_verbs = str_list(tbl, "prepare_verbs");
    let status = tbl
        .get("status")
        .and_then(TomlValue::as_str)
        .and_then(RowStatus::parse)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h1.status.valid",
            row_key: rk.to_string(),
            detail: "invalid or missing status".to_string(),
        })?;
    let milestone = tbl
        .get("milestone")
        .and_then(TomlValue::as_str)
        .and_then(Milestone::parse)
        .ok_or_else(|| ActsRefusal::RegistryIntegrity {
            rule: "h1.milestone.valid",
            row_key: rk.to_string(),
            detail: "invalid or missing milestone".to_string(),
        })?;

    Ok(ReservedActRow {
        id,
        row_number,
        jurisdiction,
        stages,
        subject,
        distinct_person_groups,
        basis,
        authorizer,
        performer,
        observer,
        countersign,
        packet,
        interlocks,
        irreversible,
        world_ceiling,
        persona,
        legal_status,
        prepare_verbs,
        status,
        milestone,
    })
}

// ============================================================================
// Unit Tests (`unit:fdcare-core::acts`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{canonical_digest, load_meta};
    use std::path::Path;

    fn load_live_toml() -> (String, String) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let acts = std::fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read registries/reserved_acts.toml");
        let interlocks = std::fs::read_to_string(root.join("registries/interlocks.toml"))
            .expect("read registries/interlocks.toml");
        (acts, interlocks)
    }

    fn load_live_registry() -> ReservedActRegistry {
        let (acts, interlocks) = load_live_toml();
        ReservedActRegistry::from_toml(&acts, &interlocks).expect("parse live registries")
    }

    #[test]
    fn live_registries_parse_digests_match_and_pass_all_m0_invariants() {
        let (acts_raw, interlocks_raw) = load_live_toml();
        let acts_doc = parse_toml(&acts_raw).expect("parse reserved_acts.toml");
        let il_doc = parse_toml(&interlocks_raw).expect("parse interlocks.toml");

        let acts_meta = load_meta(&acts_doc).expect("acts meta");
        assert_eq!(acts_meta.digest, Some(canonical_digest(&acts_doc)));
        let il_meta = load_meta(&il_doc).expect("interlocks meta");
        assert_eq!(il_meta.digest, Some(canonical_digest(&il_doc)));

        let reg = ReservedActRegistry::from_documents(&acts_doc, &il_doc).expect("load reg");
        assert_eq!(APPENDIX_J_ACT_SPECS.len(), 41);
        assert!(reg.rows().len() >= 41);
        reg.validate_m0().expect("live registries must pass validate_m0");

        // Every row has world_ceiling == Sim and legal_status != Verified at M0.
        for row in reg.rows() {
            assert_eq!(row.world_ceiling, WorldKind::Sim);
            assert_ne!(row.legal_status, LegalStatus::Verified);
            assert!(!row.persona.as_str().is_empty());
        }

        // Exact jurisdiction preference over Any (US-TX DispositionReleased:retort).
        match reg.resolve("DispositionReleased", "US-TX", Some("retort")) {
            ActResolution::Reserved(row) => {
                assert_eq!(row.jurisdiction.as_str(), "US-TX");
                assert!(row.irreversible);
            }
            ActResolution::Indeterminate { .. } => panic!("expected US-TX retort row"),
        }
        // Fallback to Any for US-FL.
        match reg.resolve("DispositionReleased", "US-FL", Some("retort")) {
            ActResolution::Reserved(row) => assert_eq!(row.jurisdiction, JurisdictionScope::Any),
            ActResolution::Indeterminate { .. } => panic!("expected Any retort row"),
        }
    }

    #[test]
    fn deleting_any_row_resolves_indeterminate_which_stays_reserved() {
        let reg = load_live_registry();
        for spec in APPENDIX_J_ACT_SPECS {
            let deleted = reg.without_act(spec.act_id);
            let res = deleted.resolve(spec.act_id, "US-TX", None);
            assert!(
                res.is_indeterminate(),
                "deleted act '{}' must resolve Indeterminate",
                spec.act_id
            );
            assert!(
                res.is_reserved(),
                "Indeterminate must remain reserved (ADJ-2)"
            );
            // Deleting an act causes validate_m0 to report j2.act.missing.
            let errs = deleted
                .validate_m0()
                .expect_err("registry missing an Appendix J act must fail validate_m0");
            assert!(errs.iter().any(|e| matches!(
                e,
                ActsRefusal::RegistryIntegrity {
                    rule: "j2.act.missing",
                    ..
                }
            )));
        }
    }

    #[test]
    fn uncl_row_cannot_cite_legal_cited_c128() {
        let (acts_raw, interlocks_raw) = load_live_toml();
        let mutated = acts_raw.replacen(
            "jurisdiction = \"CA-ON\"\nstages = []\nsubject = { kind = \"Party\", cardinality = \"One\", scope = \"Tenant\", binding = { authorization = \"SubjectAndPacket\", performance = \"SubjectAndPacket\", observation = \"SubjectOnly\" } }\ndistinct_person_groups = []\nbasis = { kind = \"ConsentMissing\" }",
            "jurisdiction = \"CA-ON\"\nstages = []\nsubject = { kind = \"Party\", cardinality = \"One\", scope = \"Tenant\", binding = { authorization = \"SubjectAndPacket\", performance = \"SubjectAndPacket\", observation = \"SubjectOnly\" } }\ndistinct_person_groups = []\nbasis = { kind = \"LegalCited\", edition = \"CA-ON-BOGUS\" }",
            1,
        );
        assert_ne!(mutated, acts_raw, "mutation must match CA-ON ConsentCapture");
        let reg = ReservedActRegistry::from_toml(&mutated, &interlocks_raw).expect("parse mutated");
        let errs = reg.validate_m0().expect_err("UNCL + LegalCited must fail C128");
        assert!(errs.iter().any(|e| matches!(
            e,
            ActsRefusal::RegistryIntegrity {
                rule: "c128.uncl_no_legal_cited",
                ..
            }
        )));
    }

    #[test]
    fn missing_persona_refuses_636() {
        let (acts_raw, interlocks_raw) = load_live_toml();
        let mutated = acts_raw.replacen("persona = \"prompt-careful\"", "persona = \"\"", 1);
        assert_ne!(mutated, acts_raw);
        let err = ReservedActRegistry::from_toml(&mutated, &interlocks_raw)
            .expect_err("empty persona must refuse 636");
        assert_eq!(err.code(), 636);
        assert_eq!(err.exit_code(), 3);
    }

    #[test]
    fn subject_spec_and_distinct_person_groups_must_agree_with_j2_and_sod_refuses_318() {
        let (acts_raw, interlocks_raw) = load_live_toml();
        // 1. Mutate EmbalmingPerformed subject from Unit to Case -> must fail J.2 subject check.
        let bad_subj = acts_raw.replacen(
            "id = \"EmbalmingPerformed\"\nrow_number = 29\njurisdiction = \"Any\"\nstages = []\nsubject = { kind = \"Unit\"",
            "id = \"EmbalmingPerformed\"\nrow_number = 29\njurisdiction = \"Any\"\nstages = []\nsubject = { kind = \"Case\"",
            1,
        );
        assert_ne!(bad_subj, acts_raw);
        let reg_subj = ReservedActRegistry::from_toml(&bad_subj, &interlocks_raw).unwrap();
        let errs = reg_subj.validate_m0().expect_err("wrong subject kind must fail");
        assert!(errs.iter().any(|e| matches!(
            e,
            ActsRefusal::RegistryIntegrity {
                rule: "j2.subject.kind",
                ..
            }
        )));

        // 2. Drop distinct_person_groups from Override -> must fail J.2 SoD check.
        let bad_sod = acts_raw.replacen(
            "id = \"Override\"\nrow_number = 25\njurisdiction = \"Any\"\nstages = []\nsubject = { kind = \"Interlock\", cardinality = \"One\", scope = \"Tenant\", binding = { authorization = \"SubjectAndPacket\", performance = \"SubjectAndPacket\", observation = \"SubjectOnly\" } }\ndistinct_person_groups = [[\"Performer\", \"Countersigner\"]]",
            "id = \"Override\"\nrow_number = 25\njurisdiction = \"Any\"\nstages = []\nsubject = { kind = \"Interlock\", cardinality = \"One\", scope = \"Tenant\", binding = { authorization = \"SubjectAndPacket\", performance = \"SubjectAndPacket\", observation = \"SubjectOnly\" } }\ndistinct_person_groups = []",
            1,
        );
        assert_ne!(bad_sod, acts_raw);
        let reg_sod = ReservedActRegistry::from_toml(&bad_sod, &interlocks_raw).unwrap();
        let errs_sod = reg_sod.validate_m0().expect_err("missing Override SoD must fail");
        assert!(errs_sod.iter().any(|e| matches!(
            e,
            ActsRefusal::RegistryIntegrity {
                rule: "j2.sod.performer_countersigner",
                ..
            }
        )));

        // 3. Runtime SoD check: one HumanId in two separated slots -> refuses 318 (exit 7);
        //    two distinct HumanIds -> Ok; one HumanId in unseparated row -> Ok.
        let reg = load_live_registry();
        let override_row = match reg.resolve("Override", "US-TX", None) {
            ActResolution::Reserved(r) => r,
            ActResolution::Indeterminate { .. } => panic!("Override row missing"),
        };
        let same_person = BTreeMap::from([
            (RoleSlot::Performer, HumanId::mint(10)),
            (RoleSlot::Countersigner, HumanId::mint(10)),
        ]);
        let err_318 = override_row
            .check_separation_of_duties(&same_person)
            .expect_err("same HumanId in Override Performer+Countersigner must refuse 318");
        assert_eq!(err_318.code(), 318);
        assert_eq!(err_318.exit_code(), 7);

        let two_people = BTreeMap::from([
            (RoleSlot::Performer, HumanId::mint(10)),
            (RoleSlot::Countersigner, HumanId::mint(11)),
        ]);
        assert!(override_row.check_separation_of_duties(&two_people).is_ok());

        let unseparated_row = match reg.resolve("PublishPriceList", "US-CA", None) {
            ActResolution::Reserved(r) => r,
            ActResolution::Indeterminate { .. } => panic!("PublishPriceList row missing"),
        };
        assert!(unseparated_row.check_separation_of_duties(&same_person).is_ok());
    }

    #[test]
    fn objection_interlock_has_no_expiry_and_irreversible_rows_require_objection_and_g_irrev() {
        let (acts_raw, interlocks_raw) = load_live_toml();

        // 1. Adding `expires` to D5 objection interlock must fail.
        let bad_obj = interlocks_raw.replacen(
            "id = \"objection\"\nguard = \"G-OBJECTION\"",
            "id = \"objection\"\nguard = \"G-OBJECTION\"\nexpires = \"24h\"",
            1,
        );
        assert_ne!(bad_obj, interlocks_raw);
        let reg_obj = ReservedActRegistry::from_toml(&acts_raw, &bad_obj).unwrap();
        let errs = reg_obj
            .validate_m0()
            .expect_err("objection interlock with expires must fail D5");
        assert!(errs.iter().any(|e| matches!(
            e,
            ActsRefusal::RegistryIntegrity {
                rule: "d5.objection.no_expiry",
                ..
            }
        )));

        // 2. Dropping G-IRREV from an irreversible row must fail.
        let bad_irrev = acts_raw.replacen(
            "interlocks = [\"objection\", \"G-IRREV\"]",
            "interlocks = [\"objection\"]",
            1,
        );
        assert_ne!(bad_irrev, acts_raw);
        let reg_irrev = ReservedActRegistry::from_toml(&bad_irrev, &interlocks_raw).unwrap();
        let errs_irrev = reg_irrev
            .validate_m0()
            .expect_err("irreversible row missing G-IRREV must fail");
        assert!(errs_irrev.iter().any(|e| matches!(
            e,
            ActsRefusal::RegistryIntegrity {
                rule: "h4.irreversible.g_irrev",
                ..
            }
        )));
    }

    #[test]
    fn duplicate_composite_key_and_bare_ca_jurisdiction_rejected() {
        let (acts_raw, interlocks_raw) = load_live_toml();
        // Duplicate the RestoreReconciled block.
        let dup_start = acts_raw.find("# Row 41: RestoreReconciled").expect("row 41");
        let dup_toml = format!("{acts_raw}\n{}", &acts_raw[dup_start..]);
        let err = ReservedActRegistry::from_toml(&dup_toml, &interlocks_raw)
            .expect_err("duplicate composite key must be rejected");
        assert_eq!(err.code(), 526);
        assert!(matches!(
            err,
            ActsRefusal::RegistryIntegrity {
                rule: "h4.key.unique",
                ..
            }
        ));

        // Bare "CA" jurisdiction (C126 bug) must be rejected.
        assert!(JurisdictionScope::parse("CA").is_err());
        assert!(JurisdictionScope::parse("US").is_err());
        assert!(JurisdictionScope::parse("CA-ON").is_ok());
        assert!(JurisdictionScope::parse("US-TX").is_ok());
        assert!(JurisdictionScope::parse("Any").is_ok());
    }
}
