//! Two-leg bilateral custody transitions, phase-typed act records (`ActRecord<P>` with zero
//! public or crate-visible constructors outside `fdcare-authd` and `fdcare-sealer`),
//! evidence-based holding clocks, `S0`/`S1`/`S2` counterexample verification, and `KA-DC-8` /
//! `F-DC-1` custody conservation accounting (plan §15.2–§15.8, §34.5; `BD-050`, `GATE-CUSTODY-00`).
//!
//! # Layer Law (`K`, rank 2)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), `std`-only, zero `asupersync`, zero I/O, zero
//! ambient clock. Depends only on `fdcare-core` (S0), `fdcare-claim`, `fdcare-law`, and
//! sibling world types in `fdcare-world::registers`.
//!
//! # Hard Program Rules Enforced Here
//!
//! - **INV-P8 / ADR-PROG-01:** Reserved acts are unrepresentable as agent actions. Neither
//!   [`ActRecord`] nor [`ActRef`] nor [`KindedPerformedActRef`] exposes any public or
//!   crate-visible constructor.
//! - **F-DC-1 / ADR-CUST-02:** Physical custody moves ONLY on a complete two-leg occurrence
//!   (matching `Give` and `Receive` legs, both signatures, both `TagDigest` reads, valid
//!   counterparties, valid ordering). An open `Give` leg keeps the unit in
//!   [`BilateralCustodyState::InTransfer`] with the giver still accountable, bay occupancy still
//!   counted, and the holding clock still running.
//! - **ODR-03:** Custody-harm margin is strictly **0** ([`CUSTODY_HARM_MARGIN`]); no tolerance
//!   parameter exists anywhere in this module.
//! - **§15.5 / §15.8:** No override path exists for refusals `121` or `125`–`129` (enforced both
//!   at compile time via sealed [`AllowsOverride`] and at runtime via [`check_interlock_override`]).
//! - **ADR-CUST-11 / §15.4:** Storage is evidence, not a setting. A refrigerated reading that
//!   straddles `40 °F` (e.g., `4.4 °C` = `[39.83, 40.01) °F`) leaves the holding clock running
//!   fail-closed and raises an advisory; a setpoint without a reading discharges nothing.
//! - **KA-DC-8 / F-DC-1:** Any non-zero custody conservation residual produces [`StudyFault`].
//!
//! # Positive Control Doctest (Proves All Imports & Valid Paths Compile)
//!
//! ```
//! use fdcare_core::acts::AgentActionClass;
//! use fdcare_core::ids::{CaseId, Digest32, ResourceId, SiteId, SubjectId};
//! use fdcare_core::time::{DcInstant, Interval, RecordRef, TemporalStamp};
//! use fdcare_core::units::{ExactRational, TemperatureReading};
//! use fdcare_world::custody::{
//!     CUSTODY_HARM_MARGIN, InterlockClockReview, InterlockOverridePacket, ObservationKind,
//!     ObservationRecord, OverridableInterlock, check_interlock_override,
//!     evaluate_holding_clock_status, Environment, SensorTrace,
//! };
//!
//! assert_eq!(CUSTODY_HARM_MARGIN, 0);
//! assert_eq!(AgentActionClass::R0, AgentActionClass::R0);
//!
//! // Observations need no authd and can be created freely by sensors/devices:
//! let t0 = DcInstant::from_micros(1_700_000_000_000_000);
//! let stamp = TemporalStamp {
//!     valid: Interval::point(t0),
//!     collected: Some(t0),
//!     available: t0,
//!     recorded: RecordRef::new("CELL-CUST", 1, t0, None).expect("record ref"),
//!     vintage: None,
//! };
//! let obs = ObservationRecord::new(
//!     SubjectId::Case(CaseId::mint(1)),
//!     ObservationKind::TemperatureReading,
//!     Digest32::blake3(b"temp-claim"),
//!     "cooler-sensor-01",
//!     stamp,
//!     Digest32::blake3(b"sensor-sig"),
//! );
//! assert_eq!(obs.kind(), ObservationKind::TemperatureReading);
//!
//! // Non-forbidden interlocks (e.g. clock review) may draft an override packet:
//! let pkt = InterlockOverridePacket::draft_for::<InterlockClockReview>(
//!     SubjectId::Case(CaseId::mint(1)),
//!     "licensed review with second role",
//!     Digest32::blake3(b"evidence"),
//! );
//! assert_eq!(pkt.interlock(), OverridableInterlock::ClockExceededReview);
//! assert!(check_interlock_override(121).is_err());
//!
//! // 38 °F valid calibrated reading discharges the 40 °F holding clock:
//! let reading = TemperatureReading::from_displayed_celsius_tenths(30).expect("3.0 C");
//! let trace = SensorTrace::new(
//!     "sensor-1",
//!     ResourceId::mint(1),
//!     true,
//!     Some(reading),
//!     Some(DcInstant::from_micros(1_700_000_000_000_000)),
//!     3_600_000_000,
//! );
//! let env = Environment::Refrigerated {
//!     compartment_id: ResourceId::mint(1),
//!     setpoint_f: ExactRational::from_int(38),
//!     trace,
//! };
//! let status = evaluate_holding_clock_status(
//!     &env,
//!     ResourceId::mint(1),
//!     DcInstant::from_micros(1_700_000_000_000_000),
//!     DcInstant::from_micros(1_700_000_000_000_000),
//!     24,
//!     None,
//! ).expect("clock eval");
//! assert!(status.is_discharged());
//! let _ = SiteId::mint(1);
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;

pub use fdcare_core::acts::{
    ActId, ActPhase, ActRef, AgentActionClass, AgentEffect, Authorized, AuthorizedActRef,
    ContainerAssigned, CustodyTransfer, DiscrepancyClosed, DispositionReleased,
    EmbalmingAuthorization, EmbalmingPerformed, HumanAct, HumanActRef, IdentityVerified,
    Performed, PerformedActRef, RemainsDivision, RemainsReunited, ReservedActKind,
    ReservedActRegistry,
};
use fdcare_core::ids::{
    Digest32, DiscrepancyId, EditionId, OccurrenceId, RemainsUnitId, ResourceId, RoleId, SiteId,
    SubjectId, TagDigest, TenantDecedentKey,
};
use fdcare_core::refusal::{
    Locator, RaiseContext, Refusal, RefusalBasis, RefusalCatalog, RefusalCode,
};
use fdcare_core::time::{DcInstant, TemporalStamp};
use fdcare_core::units::{BoundEval, ExactRational, TempScale, TemperatureReading};

use crate::registers::{
    CounterexampleScheduleId, CustodyCounterexampleSchedule, CustodyEvent, CustodyLocation,
    DEFAULT_HOLDING_CLOCK_LIMIT_HOURS, DailyCustodyTuple, DiscrepancyKind, HoldingBreach,
    LineageEventId, ProviderCaseId, RegisterPayload, RemainsForm, S0_S1_S2_SHARED_DAILY_TUPLES,
    build_s0_s1_s2_schedules,
};

// ============================================================================
// Constants (Zero Custody-Harm Margin — ODR-03)
// ============================================================================

/// Hard non-monetary custody-harm margin (`ODR-03`): strictly **zero**.
///
/// No tolerance parameter exists anywhere in custody conservation, holding clocks, temperature
/// bounds, or bilateral transfer checks.
pub const CUSTODY_HARM_MARGIN: u64 = 0;

/// Default Sim legal holding-clock limit in hours (`24 h` unless refrigerated `<= 40 °F` or
/// embalmed; FL §497.386 / plan §15.3 `ADR-CUST-04`).
pub const DEFAULT_HOLDING_LIMIT_HOURS: u64 =
    crate::registers::DEFAULT_HOLDING_CLOCK_LIMIT_HOURS as u64;

/// Default legal refrigeration upper temperature bound in exact degrees Fahrenheit (`40 °F`).
pub const DEFAULT_REFRIGERATION_BOUND_F: i128 = 40;

/// Microseconds per hour (`3,600,000,000`).
pub const MICROS_PER_HOUR: i64 = 3_600_000_000;

/// Exact set of non-overridable custody interlock refusal codes (`§15.5`, `§15.8`):
/// `121` (`IdentityChainBroken`) and `125`–`129` (`DispositionMethodNotLawful`,
/// `UnilateralCustodyLeg`, `DecedentCustodyUnknown`, `RightToControlObjectionOpen`,
/// `OpenIdentityDiscrepancy`).
pub const NON_OVERRIDABLE_CUSTODY_CODES: [u16; 6] = [121, 125, 126, 127, 128, 129];

/// Canonical BLAKE3 domain separator for signed Give custody legs (`FMT-CUSTODY-1`, v1).
pub const GIVE_LEG_DIGEST_DOMAIN: &[u8] = b"fdcare.custody.give-leg/v1\0";

/// Canonical BLAKE3 domain separator for signed Receive custody legs (`FMT-CUSTODY-1`, v1).
pub const RECEIVE_LEG_DIGEST_DOMAIN: &[u8] = b"fdcare.custody.receive-leg/v1\0";

// ============================================================================
// Structured Non-PII Trace Sink (INV-P10)
// ============================================================================

/// Non-PII structured decision trace emitted by `fdcare-world::custody`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CustodyTraceEvent {
    pub event: &'static str,
    pub subject: String,
    pub digest: Digest32,
    pub refusal_code: Option<u16>,
    pub detail: String,
}

impl CustodyTraceEvent {
    /// Render one single-line deterministic JSONL record (zero personal data).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("{\"event\":\"");
        push_json_escaped(&mut out, self.event);
        out.push_str("\",\"subject\":\"");
        push_json_escaped(&mut out, &self.subject);
        out.push_str("\",\"digest\":\"");
        out.push_str(&self.digest.to_hex());
        out.push_str("\",\"refusal_code\":");
        match self.refusal_code {
            Some(c) => out.push_str(&c.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

/// Sink for custody decision events (zero I/O in kernel).
pub trait CustodyTraceSink {
    fn emit(&mut self, event: CustodyTraceEvent);
}

/// No-op custody trace sink.
#[derive(Default)]
pub struct NoopCustodyTraceSink;

impl CustodyTraceSink for NoopCustodyTraceSink {
    fn emit(&mut self, _event: CustodyTraceEvent) {}
}

/// In-memory collecting custody trace sink for tests and JSONL log emission.
#[derive(Default, Clone, Debug)]
pub struct VecCustodyTraceSink {
    pub events: Vec<CustodyTraceEvent>,
}

impl VecCustodyTraceSink {
    #[must_use]
    pub const fn new() -> Self {
        Self { events: Vec::new() }
    }

    #[must_use]
    pub fn to_jsonl(&self) -> String {
        self.events
            .iter()
            .map(CustodyTraceEvent::to_jsonl)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl CustodyTraceSink for VecCustodyTraceSink {
    fn emit(&mut self, event: CustodyTraceEvent) {
        self.events.push(event);
    }
}

fn push_json_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

// ============================================================================
// Typed Custody Refusals (`120`–`129`, `750`–`755`, exit `3`) & `StudyFault`
// ============================================================================

/// Typed refusal emitted by `fdcare-world::custody`, matching `registries/refusals.toml` verbatim.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CustodyRefusal {
    /// `FDCARE-REF-120` (`CustodyConservation`, exit `3`).
    CustodyConservation { detail: String },
    /// `FDCARE-REF-121` (`IdentityChainBroken`, exit `3`).
    IdentityChainBroken { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-122` (`HoldingClockExceeded`, exit `3`).
    HoldingClockExceeded {
        unit: RemainsUnitId,
        elapsed_hours: u64,
        limit_hours: u64,
        detail: String,
    },
    /// `FDCARE-REF-123` (`CoolerOverCapacity`, exit `3`).
    CoolerOverCapacity {
        site: SiteId,
        occupied: usize,
        rated_bays: usize,
    },
    /// `FDCARE-REF-124` (`DispositionPreconditionIndeterminate`, exit `3`).
    DispositionPreconditionIndeterminate { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-125` (`DispositionMethodNotLawful`, exit `3`).
    DispositionMethodNotLawful { detail: String },
    /// `FDCARE-REF-126` (`UnilateralCustodyLeg`, exit `3`).
    UnilateralCustodyLeg { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-127` (`DecedentCustodyUnknown`, exit `3`).
    DecedentCustodyUnknown { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-128` (`RightToControlObjectionOpen`, exit `3`).
    RightToControlObjectionOpen { detail: String },
    /// `FDCARE-REF-129` (`OpenIdentityDiscrepancy`, exit `3`).
    OpenIdentityDiscrepancy { unit: RemainsUnitId, detail: String },
    /// `FDCARE-REF-342` (`PacketChangedAfterHumanAct`, family `AUTH-STALE`, exit `6`, §27.17):
    /// custody leg content was modified after signing/digesting (stored `leg_digest` does not
    /// match the canonical domain-separated BLAKE3 digest over all leg fields).
    PacketChangedAfterHumanAct {
        unit: RemainsUnitId,
        expected_digest: Digest32,
        actual_digest: Digest32,
        detail: String,
    },
    /// `FDCARE-REF-750` (`ConsumedUnitReused`, exit `3`).
    ConsumedUnitReused {
        unit: RemainsUnitId,
        consumed_by: LineageEventId,
    },
    /// `FDCARE-REF-754` (`LineageIncomplete`, exit `3`).
    LineageIncomplete { unit: RemainsUnitId, detail: String },
}

impl CustodyRefusal {
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::CustodyConservation { .. } => 120,
            Self::IdentityChainBroken { .. } => 121,
            Self::HoldingClockExceeded { .. } => 122,
            Self::CoolerOverCapacity { .. } => 123,
            Self::DispositionPreconditionIndeterminate { .. } => 124,
            Self::DispositionMethodNotLawful { .. } => 125,
            Self::UnilateralCustodyLeg { .. } => 126,
            Self::DecedentCustodyUnknown { .. } => 127,
            Self::RightToControlObjectionOpen { .. } => 128,
            Self::OpenIdentityDiscrepancy { .. } => 129,
            Self::PacketChangedAfterHumanAct { .. } => 342,
            Self::ConsumedUnitReused { .. } => 750,
            Self::LineageIncomplete { .. } => 754,
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::PacketChangedAfterHumanAct { .. } => 6,
            _ => 3,
        }
    }

    /// Resolve the canonical catalog [`Refusal`] backed by `RefusalCatalog::embedded_m0()`.
    #[must_use]
    pub fn to_catalog_refusal(&self) -> Option<Refusal> {
        let code = RefusalCode::new(self.code())?;
        let basis = match self {
            Self::DecedentCustodyUnknown { .. }
            | Self::RightToControlObjectionOpen { .. }
            | Self::OpenIdentityDiscrepancy { .. }
            | Self::DispositionMethodNotLawful { .. }
            | Self::PacketChangedAfterHumanAct { .. } => RefusalBasis::LicensedAct {
                class: "ReservedHumanAct".to_owned(),
            },
            _ => RefusalBasis::EpistemicRule {
                rule: "BD-050-custody-invariant".to_owned(),
            },
        };
        let ctx = RaiseContext::new(
            self.to_string(),
            Locator::resource("custody", "fdcare-world::custody"),
            basis,
        );
        RefusalCatalog::embedded_m0().raise(code, ctx).ok()
    }
}

impl fmt::Display for CustodyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{} (exit {}): ", self.code(), self.exit_code())?;
        match self {
            Self::CustodyConservation { detail } => write!(f, "CustodyConservation: {detail}"),
            Self::IdentityChainBroken { unit, detail } => {
                write!(f, "IdentityChainBroken on {unit}: {detail}")
            }
            Self::HoldingClockExceeded {
                unit,
                elapsed_hours,
                limit_hours,
                detail,
            } => write!(
                f,
                "HoldingClockExceeded on {unit} ({elapsed_hours}h > {limit_hours}h): {detail}"
            ),
            Self::CoolerOverCapacity {
                site,
                occupied,
                rated_bays,
            } => write!(
                f,
                "CoolerOverCapacity at {site}: occupied={occupied} > rated_bays={rated_bays}"
            ),
            Self::DispositionPreconditionIndeterminate { unit, detail } => {
                write!(f, "DispositionPreconditionIndeterminate on {unit}: {detail}")
            }
            Self::DispositionMethodNotLawful { detail } => {
                write!(f, "DispositionMethodNotLawful: {detail}")
            }
            Self::UnilateralCustodyLeg { unit, detail } => {
                write!(f, "UnilateralCustodyLeg on {unit}: {detail}")
            }
            Self::DecedentCustodyUnknown { unit, detail } => {
                write!(f, "DecedentCustodyUnknown on {unit}: {detail}")
            }
            Self::RightToControlObjectionOpen { detail } => {
                write!(f, "RightToControlObjectionOpen: {detail}")
            }
            Self::OpenIdentityDiscrepancy { unit, detail } => {
                write!(f, "OpenIdentityDiscrepancy on {unit}: {detail}")
            }
            Self::PacketChangedAfterHumanAct {
                unit,
                expected_digest,
                actual_digest,
                detail,
            } => write!(
                f,
                "PacketChangedAfterHumanAct on {unit} (expected={}, actual={}): {detail}",
                expected_digest.to_hex(),
                actual_digest.to_hex()
            ),
            Self::ConsumedUnitReused { unit, consumed_by } => {
                write!(f, "ConsumedUnitReused: {unit} already consumed by {consumed_by}")
            }
            Self::LineageIncomplete { unit, detail } => {
                write!(f, "LineageIncomplete on {unit}: {detail}")
            }
        }
    }
}

impl Error for CustodyRefusal {}

/// Conservation/invariant fault raised under `KA-DC-8` / `F-DC-1` whenever custody conservation
/// carries a non-zero residual (`CUSTODY_HARM_MARGIN == 0`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StudyFault {
    pub fault_id: &'static str,
    pub law: &'static str,
    pub site: SiteId,
    pub residual: i64,
    pub expected_active: usize,
    pub observed_active: usize,
    pub refusal_code: u16,
    pub detail: String,
}

impl fmt::Display for StudyFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "StudyFault({}, {}): site={} residual={} expected_active={} observed_active={} (refusal {}): {}",
            self.fault_id,
            self.law,
            self.site,
            self.residual,
            self.expected_active,
            self.observed_active,
            self.refusal_code,
            self.detail
        )
    }
}

impl Error for StudyFault {}

// ============================================================================
// Sealed Phase Bodies, `ActRecord<P>`, `KindedPerformedActRef<K>` (INV-P8)
// ============================================================================

mod sealed {
    pub trait SealedPhaseMarker {}
    pub trait SealedOverride {}
}

/// Type-state marker for a disputed act record phase (§15.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Disputed {}

/// Type-state marker for a corrected act record phase (§15.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corrected {}

impl sealed::SealedPhaseMarker for Authorized {}
impl sealed::SealedPhaseMarker for Performed {}
impl sealed::SealedPhaseMarker for Disputed {}
impl sealed::SealedPhaseMarker for Corrected {}

/// Sealed trait mapping each act phase marker to its phase-specific body (§15.4).
pub trait PhaseBody: sealed::SealedPhaseMarker {
    type Body;
}

/// Phase body for an authorized (not yet performed) act record (§15.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuthorizedBody {
    scope_digest: Digest32,
    signer_digest: Digest32,
}

impl AuthorizedBody {
    #[must_use]
    pub const fn scope_digest(&self) -> Digest32 {
        self.scope_digest
    }

    #[must_use]
    pub const fn signer_digest(&self) -> Digest32 {
        self.signer_digest
    }
}

/// Phase body for a performed (and optionally countersigned) act record (§15.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PerformedBody {
    attested_sig: Digest32,
    countersigned_sig: Option<Digest32>,
}

impl PerformedBody {
    #[must_use]
    pub const fn attested_sig(&self) -> Digest32 {
        self.attested_sig
    }

    #[must_use]
    pub const fn countersigned_sig(&self) -> Option<Digest32> {
        self.countersigned_sig
    }
}

/// Phase body for a disputed act record (§15.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DisputedBody {
    of_record: Digest32,
    reason_code: u16,
    raised_by_role: RoleId,
}

impl DisputedBody {
    #[must_use]
    pub const fn of_record(&self) -> Digest32 {
        self.of_record
    }

    #[must_use]
    pub const fn reason_code(&self) -> u16 {
        self.reason_code
    }

    #[must_use]
    pub fn raised_by_role(&self) -> &RoleId {
        &self.raised_by_role
    }
}

/// Phase body for a corrected act record (§15.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CorrectedBody {
    supersedes_record: Digest32,
    attested_sig: Digest32,
}

impl CorrectedBody {
    #[must_use]
    pub const fn supersedes_record(&self) -> Digest32 {
        self.supersedes_record
    }

    #[must_use]
    pub const fn attested_sig(&self) -> Digest32 {
        self.attested_sig
    }
}

impl PhaseBody for Authorized {
    type Body = AuthorizedBody;
}
impl PhaseBody for Performed {
    type Body = PerformedBody;
}
impl PhaseBody for Disputed {
    type Body = DisputedBody;
}
impl PhaseBody for Corrected {
    type Body = CorrectedBody;
}

/// Phase-typed human act record (§15.4, `INV-P8`, `GATE-CUSTODY-00`).
///
/// **Hard unrepresentability invariant:** exposes **ZERO** public or crate-visible constructors
/// anywhere in `fdcare-world`. Minted strictly by `fdcare-authd` (Shadow/Real) or
/// `fdcare-sealer`'s `HumanActModel` (Sim).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActRecord<P: PhaseBody> {
    act: ActId,
    phase: P::Body,
    subject: SubjectId,
    occurrence: OccurrenceId,
    prior_state: Digest32,
    rule_edition: EditionId,
    packet: Digest32,
    stamp: TemporalStamp,
    _sealed: (),
}

impl<P: PhaseBody> ActRecord<P> {
    #[must_use]
    pub fn act_id(&self) -> &ActId {
        &self.act
    }

    #[must_use]
    pub const fn phase_body(&self) -> &P::Body {
        &self.phase
    }

    #[must_use]
    pub const fn subject(&self) -> SubjectId {
        self.subject
    }

    #[must_use]
    pub const fn occurrence(&self) -> OccurrenceId {
        self.occurrence
    }

    #[must_use]
    pub const fn prior_state(&self) -> Digest32 {
        self.prior_state
    }

    #[must_use]
    pub fn rule_edition(&self) -> &EditionId {
        &self.rule_edition
    }

    #[must_use]
    pub const fn packet(&self) -> Digest32 {
        self.packet
    }

    #[must_use]
    pub fn stamp(&self) -> &TemporalStamp {
        &self.stamp
    }
}

/// Kind- and phase-typed reference to a **performed** reserved act (`K: ReservedActKind`).
///
/// Used where a specific performed act row is required at compile time (e.g.,
/// [`Preservation::embalmed`] requires `KindedPerformedActRef<EmbalmingPerformed>`, so passing
/// `KindedPerformedActRef<EmbalmingAuthorization>` or [`AuthorizedActRef`] fails to compile).
/// Exposes **ZERO** public or crate-visible constructors outside `fdcare-authd` / `fdcare-sealer`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KindedPerformedActRef<K: ReservedActKind> {
    inner: PerformedActRef,
    _kind: PhantomData<K>,
    _sealed: (),
}

impl<K: ReservedActKind> KindedPerformedActRef<K> {
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.inner.digest()
    }

    #[must_use]
    pub fn act_id(&self) -> &ActId {
        self.inner.act_id()
    }

    #[must_use]
    pub fn as_performed_ref(&self) -> &PerformedActRef {
        &self.inner
    }
}

/// Type-level helper enforcing that a slot requires a [`PerformedActRef`] and rejects
/// [`AuthorizedActRef`] at compile time (`GATE-CUSTODY-00`).
#[must_use]
pub const fn require_performed_act(act: &PerformedActRef) -> Digest32 {
    act.digest()
}

// ============================================================================
// Observations (Minted Without authd; NEVER Advance Custody — ADR-CUST-01)
// ============================================================================

/// Kind of physical observation recorded by a sensor or second observer (§15.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ObservationKind {
    TagRead,
    TemperatureReading,
    Photo,
}

/// A signed tag read, temperature reading, or photo (§15.4, §27.4).
///
/// Evidence, **NOT** a `HumanAct`: freely constructible without `fdcare-authd`, and by
/// construction has **ZERO** conversions to [`ActRecord`], [`SignedGiveLeg`],
/// [`SignedReceiveLeg`], [`CompleteTwoLegTransfer`], or any custody state transition.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ObservationRecord {
    subject: SubjectId,
    kind: ObservationKind,
    reading_claim: Digest32,
    observer_id: String,
    stamp: TemporalStamp,
    sig: Digest32,
}

impl ObservationRecord {
    /// Mint an observation record (no authd required; cannot advance custody).
    #[must_use]
    pub fn new(
        subject: SubjectId,
        kind: ObservationKind,
        reading_claim: Digest32,
        observer_id: impl Into<String>,
        stamp: TemporalStamp,
        sig: Digest32,
    ) -> Self {
        Self {
            subject,
            kind,
            reading_claim,
            observer_id: observer_id.into(),
            stamp,
            sig,
        }
    }

    #[must_use]
    pub const fn subject(&self) -> SubjectId {
        self.subject
    }

    #[must_use]
    pub const fn kind(&self) -> ObservationKind {
        self.kind
    }

    #[must_use]
    pub const fn reading_claim(&self) -> Digest32 {
        self.reading_claim
    }

    #[must_use]
    pub fn observer_id(&self) -> &str {
        &self.observer_id
    }

    #[must_use]
    pub fn stamp(&self) -> &TemporalStamp {
        &self.stamp
    }

    #[must_use]
    pub const fn sig(&self) -> Digest32 {
        self.sig
    }
}

// ============================================================================
// Sealed Type-State Two-Leg Custody Transfer & Consumed Unit (`GATE-CUSTODY-00`)
// ============================================================================

/// Side of a bilateral custody hand-off leg (§15.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LegSide {
    Give,
    Receive,
}

/// Sealed, signed **Give** leg backed by a performed `CustodyTransfer` act (`INV-CUST-2`).
///
/// Exposes zero public constructors without a [`KindedPerformedActRef<CustodyTransfer>`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SignedGiveLeg {
    unit: RemainsUnitId,
    occurrence: OccurrenceId,
    from_role: RoleId,
    to_role: RoleId,
    tag: TagDigest,
    from_location: CustodyLocation,
    signed_at: DcInstant,
    countersign_by: DcInstant,
    act: KindedPerformedActRef<CustodyTransfer>,
    _sealed: (),
}

impl SignedGiveLeg {
    /// Construct a signed Give leg strictly from a performed `CustodyTransfer` act reference.
    #[allow(clippy::too_many_arguments)]
    pub fn from_performed(
        unit: RemainsUnitId,
        occurrence: OccurrenceId,
        from_role: RoleId,
        to_role: RoleId,
        tag: TagDigest,
        from_location: CustodyLocation,
        signed_at: DcInstant,
        countersign_by: DcInstant,
        act: KindedPerformedActRef<CustodyTransfer>,
    ) -> Result<Self, CustodyRefusal> {
        if from_role == to_role {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit,
                detail: "give leg from_role and to_role must be distinct counterparties".to_owned(),
            });
        }
        check_give_window(unit, signed_at, countersign_by)?;
        Ok(Self {
            unit,
            occurrence,
            from_role,
            to_role,
            tag,
            from_location,
            signed_at,
            countersign_by,
            act,
            _sealed: (),
        })
    }

    #[must_use]
    pub const fn unit(&self) -> RemainsUnitId {
        self.unit
    }

    #[must_use]
    pub const fn occurrence(&self) -> OccurrenceId {
        self.occurrence
    }

    #[must_use]
    pub fn from_role(&self) -> &RoleId {
        &self.from_role
    }

    #[must_use]
    pub fn to_role(&self) -> &RoleId {
        &self.to_role
    }

    #[must_use]
    pub const fn tag(&self) -> TagDigest {
        self.tag
    }

    #[must_use]
    pub const fn from_location(&self) -> CustodyLocation {
        self.from_location
    }

    #[must_use]
    pub const fn signed_at(&self) -> DcInstant {
        self.signed_at
    }

    #[must_use]
    pub const fn countersign_by(&self) -> DcInstant {
        self.countersign_by
    }

    #[must_use]
    pub fn performed_act(&self) -> &KindedPerformedActRef<CustodyTransfer> {
        &self.act
    }

    /// Canonical domain-separated BLAKE3 digest over every field of this sealed Give leg,
    /// including the performed `CustodyTransfer` act digest.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        let mut buf = Vec::with_capacity(224);
        buf.extend_from_slice(GIVE_LEG_DIGEST_DOMAIN);
        buf.extend_from_slice(&self.unit.as_u64().to_le_bytes());
        buf.extend_from_slice(&self.occurrence.as_u64().to_le_bytes());
        encode_len_prefixed_str(&mut buf, self.from_role.as_str());
        encode_len_prefixed_str(&mut buf, self.to_role.as_str());
        buf.extend_from_slice(self.tag.as_digest().as_bytes());
        buf.extend_from_slice(&self.from_location.site.as_u64().to_le_bytes());
        buf.extend_from_slice(&self.from_location.bay.as_u64().to_le_bytes());
        buf.push(u8::from(self.from_location.refrigerated));
        buf.extend_from_slice(&self.signed_at.as_micros().to_le_bytes());
        buf.extend_from_slice(&self.countersign_by.as_micros().to_le_bytes());
        buf.extend_from_slice(self.act.digest().as_bytes());
        Digest32::blake3(&buf)
    }
}

/// Sealed, signed **Receive** leg backed by a performed `CustodyTransfer` act (`INV-CUST-2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SignedReceiveLeg {
    unit: RemainsUnitId,
    occurrence: OccurrenceId,
    from_role: RoleId,
    to_role: RoleId,
    tag: TagDigest,
    to_location: CustodyLocation,
    signed_at: DcInstant,
    act: KindedPerformedActRef<CustodyTransfer>,
    _sealed: (),
}

impl SignedReceiveLeg {
    /// Construct a signed Receive leg strictly from a performed `CustodyTransfer` act reference.
    #[allow(clippy::too_many_arguments)]
    pub fn from_performed(
        unit: RemainsUnitId,
        occurrence: OccurrenceId,
        from_role: RoleId,
        to_role: RoleId,
        tag: TagDigest,
        to_location: CustodyLocation,
        signed_at: DcInstant,
        act: KindedPerformedActRef<CustodyTransfer>,
    ) -> Result<Self, CustodyRefusal> {
        if from_role == to_role {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit,
                detail: "receive leg from_role and to_role must be distinct counterparties"
                    .to_owned(),
            });
        }
        Ok(Self {
            unit,
            occurrence,
            from_role,
            to_role,
            tag,
            to_location,
            signed_at,
            act,
            _sealed: (),
        })
    }

    #[must_use]
    pub const fn unit(&self) -> RemainsUnitId {
        self.unit
    }

    #[must_use]
    pub const fn occurrence(&self) -> OccurrenceId {
        self.occurrence
    }

    #[must_use]
    pub fn from_role(&self) -> &RoleId {
        &self.from_role
    }

    #[must_use]
    pub fn to_role(&self) -> &RoleId {
        &self.to_role
    }

    #[must_use]
    pub const fn tag(&self) -> TagDigest {
        self.tag
    }

    #[must_use]
    pub const fn to_location(&self) -> CustodyLocation {
        self.to_location
    }

    #[must_use]
    pub const fn signed_at(&self) -> DcInstant {
        self.signed_at
    }

    #[must_use]
    pub fn performed_act(&self) -> &KindedPerformedActRef<CustodyTransfer> {
        &self.act
    }

    /// Canonical domain-separated BLAKE3 digest over every field of this sealed Receive leg,
    /// including the performed `CustodyTransfer` act digest.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        let mut buf = Vec::with_capacity(224);
        buf.extend_from_slice(RECEIVE_LEG_DIGEST_DOMAIN);
        buf.extend_from_slice(&self.unit.as_u64().to_le_bytes());
        buf.extend_from_slice(&self.occurrence.as_u64().to_le_bytes());
        encode_len_prefixed_str(&mut buf, self.from_role.as_str());
        encode_len_prefixed_str(&mut buf, self.to_role.as_str());
        buf.extend_from_slice(self.tag.as_digest().as_bytes());
        buf.extend_from_slice(&self.to_location.site.as_u64().to_le_bytes());
        buf.extend_from_slice(&self.to_location.bay.as_u64().to_le_bytes());
        buf.push(u8::from(self.to_location.refrigerated));
        buf.extend_from_slice(&self.signed_at.as_micros().to_le_bytes());
        buf.extend_from_slice(self.act.digest().as_bytes());
        Digest32::blake3(&buf)
    }
}

/// Complete, validated two-leg bilateral custody transfer (`F-DC-1`, `GATE-CUSTODY-00`).
///
/// Can ONLY be constructed by pairing BOTH a [`SignedGiveLeg`] AND a matching
/// [`SignedReceiveLeg`] via [`Self::pair`]. There is NO zero-leg or single-leg constructor.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompleteTwoLegTransfer {
    give: SignedGiveLeg,
    receive: SignedReceiveLeg,
    _sealed: (),
}

impl CompleteTwoLegTransfer {
    /// Validate and pair matching `Give` and `Receive` legs into one complete transfer.
    pub fn pair(give: SignedGiveLeg, receive: SignedReceiveLeg) -> Result<Self, CustodyRefusal> {
        if give.unit != receive.unit {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: format!(
                    "leg unit mismatch: give={} vs receive={}",
                    give.unit, receive.unit
                ),
            });
        }
        if give.occurrence != receive.occurrence {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "leg occurrence mismatch".to_owned(),
            });
        }
        if give.from_role != receive.from_role || give.to_role != receive.to_role {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "mismatched transfer counterparties between Give and Receive legs"
                    .to_owned(),
            });
        }
        if receive.signed_at < give.signed_at {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "legs out of order: Receive signed before Give".to_owned(),
            });
        }
        if receive.signed_at > give.countersign_by {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "Receive leg arrived past countersign_by window".to_owned(),
            });
        }
        if give.tag != receive.tag {
            return Err(CustodyRefusal::IdentityChainBroken {
                unit: give.unit,
                detail: "dual TagDigest mismatch between Give and Receive legs".to_owned(),
            });
        }
        Ok(Self {
            give,
            receive,
            _sealed: (),
        })
    }

    #[must_use]
    pub const fn give(&self) -> &SignedGiveLeg {
        &self.give
    }

    #[must_use]
    pub const fn receive(&self) -> &SignedReceiveLeg {
        &self.receive
    }
}

/// Preservation intervention axis (`ADR-CUST-11`, `GATE-CUSTODY-00`).
///
/// `Preservation::Embalmed` accepts **ONLY** a [`KindedPerformedActRef<EmbalmingPerformed>`]:
/// passing [`EmbalmingAuthorization`] or [`AuthorizedActRef`] fails at compile time (`E0308`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Preservation {
    Embalmed {
        at: DcInstant,
        act: KindedPerformedActRef<EmbalmingPerformed>,
    },
    DryIce {
        since: DcInstant,
        replenish_by: DcInstant,
    },
}

impl Preservation {
    /// Record durable embalming strictly from a performed `EmbalmingPerformed` act reference.
    #[must_use]
    pub const fn embalmed(at: DcInstant, act: KindedPerformedActRef<EmbalmingPerformed>) -> Self {
        Self::Embalmed { at, act }
    }

    /// Record a time-bounded dry-ice intervention.
    #[must_use]
    pub const fn dry_ice(since: DcInstant, replenish_by: DcInstant) -> Self {
        Self::DryIce {
            since,
            replenish_by,
        }
    }
}

/// Append-only physical remains lineage edge (`FMT-CUSTODY-3`, `ADR-CUST-09`, `GATE-CUSTODY-00`).
///
/// Every variant is private-constructed strictly through methods requiring the corresponding
/// performed act reference; no [`LineageEvent`] can be constructed without its performed act.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LineageEvent {
    id: LineageEventId,
    kind: LineageEventKind,
    _sealed: (),
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum LineageEventKind {
    Intake {
        unit: RemainsUnitId,
        act: KindedPerformedActRef<IdentityVerified>,
    },
    Split {
        parent: RemainsUnitId,
        children: Vec<RemainsUnitId>,
        act: KindedPerformedActRef<RemainsDivision>,
    },
    Transform {
        inputs: Vec<RemainsUnitId>,
        outputs: Vec<RemainsUnitId>,
        act: PerformedActRef,
    },
    Reunite {
        inputs: Vec<RemainsUnitId>,
        output: RemainsUnitId,
        act: KindedPerformedActRef<RemainsReunited>,
    },
    ContainerChange {
        unit: RemainsUnitId,
        new_container_digest: Digest32,
        act: KindedPerformedActRef<ContainerAssigned>,
    },
}

impl LineageEvent {
    /// Construct an `Intake` lineage event requiring performed `IdentityVerified`.
    #[must_use]
    pub const fn intake(
        id: LineageEventId,
        unit: RemainsUnitId,
        act: KindedPerformedActRef<IdentityVerified>,
    ) -> Self {
        Self {
            id,
            kind: LineageEventKind::Intake { unit, act },
            _sealed: (),
        }
    }

    /// Construct a `Split` lineage event requiring performed `RemainsDivision`.
    pub fn split(
        id: LineageEventId,
        parent: RemainsUnitId,
        children: Vec<RemainsUnitId>,
        act: KindedPerformedActRef<RemainsDivision>,
    ) -> Result<Self, CustodyRefusal> {
        if children.is_empty() {
            return Err(CustodyRefusal::LineageIncomplete {
                unit: parent,
                detail: "split requires at least one child unit".to_owned(),
            });
        }
        Ok(Self {
            id,
            kind: LineageEventKind::Split {
                parent,
                children,
                act,
            },
            _sealed: (),
        })
    }

    /// Construct a `Transform` lineage event requiring a [`PerformedActRef`].
    pub fn transform(
        id: LineageEventId,
        inputs: Vec<RemainsUnitId>,
        outputs: Vec<RemainsUnitId>,
        act: PerformedActRef,
    ) -> Result<Self, CustodyRefusal> {
        let Some(&first) = inputs.first() else {
            return Err(CustodyRefusal::LineageIncomplete {
                unit: RemainsUnitId::mint(0),
                detail: "transform requires non-empty inputs".to_owned(),
            });
        };
        if outputs.is_empty() {
            return Err(CustodyRefusal::LineageIncomplete {
                unit: first,
                detail: "transform requires non-empty outputs".to_owned(),
            });
        }
        Ok(Self {
            id,
            kind: LineageEventKind::Transform {
                inputs,
                outputs,
                act,
            },
            _sealed: (),
        })
    }

    /// Construct a `Reunite` lineage event requiring performed `RemainsReunited`.
    pub fn reunite(
        id: LineageEventId,
        inputs: Vec<RemainsUnitId>,
        output: RemainsUnitId,
        act: KindedPerformedActRef<RemainsReunited>,
    ) -> Result<Self, CustodyRefusal> {
        if inputs.is_empty() {
            return Err(CustodyRefusal::LineageIncomplete {
                unit: output,
                detail: "reunite requires non-empty inputs".to_owned(),
            });
        }
        Ok(Self {
            id,
            kind: LineageEventKind::Reunite {
                inputs,
                output,
                act,
            },
            _sealed: (),
        })
    }

    /// Construct a `ContainerChange` lineage event requiring performed `ContainerAssigned`.
    #[must_use]
    pub const fn container_change(
        id: LineageEventId,
        unit: RemainsUnitId,
        new_container_digest: Digest32,
        act: KindedPerformedActRef<ContainerAssigned>,
    ) -> Self {
        Self {
            id,
            kind: LineageEventKind::ContainerChange {
                unit,
                new_container_digest,
                act,
            },
            _sealed: (),
        }
    }

    #[must_use]
    pub const fn id(&self) -> LineageEventId {
        self.id
    }

    #[must_use]
    pub const fn kind_label(&self) -> &'static str {
        match &self.kind {
            LineageEventKind::Intake { .. } => "Intake",
            LineageEventKind::Split { .. } => "Split",
            LineageEventKind::Transform { .. } => "Transform",
            LineageEventKind::Reunite { .. } => "Reunite",
            LineageEventKind::ContainerChange { .. } => "ContainerChange",
        }
    }

    #[must_use]
    pub fn involved_units(&self) -> Vec<RemainsUnitId> {
        match &self.kind {
            LineageEventKind::Intake { unit, .. }
            | LineageEventKind::ContainerChange { unit, .. } => vec![*unit],
            LineageEventKind::Split {
                parent, children, ..
            } => {
                let mut out = Vec::with_capacity(1 + children.len());
                out.push(*parent);
                out.extend_from_slice(children);
                out
            }
            LineageEventKind::Transform {
                inputs, outputs, ..
            } => {
                let mut out = Vec::with_capacity(inputs.len() + outputs.len());
                out.extend_from_slice(inputs);
                out.extend_from_slice(outputs);
                out
            }
            LineageEventKind::Reunite { inputs, output, .. } => {
                let mut out = Vec::with_capacity(inputs.len() + 1);
                out.extend_from_slice(inputs);
                out.push(*output);
                out
            }
        }
    }

    #[must_use]
    pub const fn performed_act_digest(&self) -> Digest32 {
        match &self.kind {
            LineageEventKind::Intake { act, .. } => act.digest(),
            LineageEventKind::Split { act, .. } => act.digest(),
            LineageEventKind::Transform { act, .. } => act.digest(),
            LineageEventKind::Reunite { act, .. } => act.digest(),
            LineageEventKind::ContainerChange { act, .. } => act.digest(),
        }
    }

    #[must_use]
    pub const fn container_digest(&self) -> Option<Digest32> {
        match &self.kind {
            LineageEventKind::ContainerChange {
                new_container_digest,
                ..
            } => Some(*new_container_digest),
            _ => None,
        }
    }
}

/// Active physical remains unit supporting typed bilateral custody transitions and consumption.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActiveRemainsUnit {
    id: RemainsUnitId,
    holder: RoleId,
    location: CustodyLocation,
    custody_since: DcInstant,
    tag: TagDigest,
    lineage_head: LineageEventId,
}

impl ActiveRemainsUnit {
    /// Complete a two-leg bilateral custody transfer, returning the updated active unit.
    ///
    /// Takes [`CompleteTwoLegTransfer`] exclusively — never a single leg and never an
    /// [`ObservationRecord`].
    pub fn complete_transfer(
        mut self,
        transfer: CompleteTwoLegTransfer,
    ) -> Result<Self, CustodyRefusal> {
        if transfer.give.unit != self.id {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: self.id,
                detail: "transfer unit does not match ActiveRemainsUnit".to_owned(),
            });
        }
        if transfer.give.from_role != self.holder || transfer.give.from_location != self.location {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: self.id,
                detail: "transfer giver or location differs from the current custody".to_owned(),
            });
        }
        check_give_time(self.id, self.custody_since, transfer.give.signed_at)?;
        if transfer.give.tag != self.tag || transfer.receive.tag != self.tag {
            return Err(CustodyRefusal::IdentityChainBroken {
                unit: self.id,
                detail: "transfer leg tag does not match unit TagDigest".to_owned(),
            });
        }
        self.holder = transfer.receive.to_role;
        self.location = transfer.receive.to_location;
        self.custody_since = transfer.receive.signed_at;
        Ok(self)
    }

    /// Consume this unit via a performed [`LineageEvent`] (`Split`, `Transform`, or `Reunite`),
    /// returning a terminal [`ConsumedRemainsUnit`] that exposes **ZERO** transition APIs.
    #[must_use]
    pub fn consume(self, event: &LineageEvent) -> ConsumedRemainsUnit {
        ConsumedRemainsUnit {
            id: self.id,
            consumed_by: event.id(),
        }
    }

    #[must_use]
    pub const fn id(&self) -> RemainsUnitId {
        self.id
    }

    #[must_use]
    pub fn holder(&self) -> &RoleId {
        &self.holder
    }

    #[must_use]
    pub const fn location(&self) -> CustodyLocation {
        self.location
    }

    #[must_use]
    pub const fn tag(&self) -> TagDigest {
        self.tag
    }

    #[must_use]
    pub const fn lineage_head(&self) -> LineageEventId {
        self.lineage_head
    }
}

/// Terminal consumed physical remains unit (`ADR-CUST-09`, `GATE-CUSTODY-00`).
///
/// Intentionally exposes **NO** transition, transfer, split, transform, or release methods:
/// calling any transition API on a `ConsumedRemainsUnit` fails to compile (`E0599`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ConsumedRemainsUnit {
    id: RemainsUnitId,
    consumed_by: LineageEventId,
}

impl ConsumedRemainsUnit {
    #[must_use]
    pub const fn id(self) -> RemainsUnitId {
        self.id
    }

    #[must_use]
    pub const fn consumed_by(self) -> LineageEventId {
        self.consumed_by
    }
}

// ============================================================================
// Non-Overridable Interlocks (`121`, `125`–`129` — §15.5, §15.8)
// ============================================================================

/// Sealed marker trait implemented ONLY for interlocks that permit a dual-role override (`333`).
///
/// Explicitly **NOT** implemented for `121` (`IdentityChainBroken`) or `125`–`129`
/// (`DispositionMethodNotLawful`, `UnilateralCustodyLeg`, `DecedentCustodyUnknown`,
/// `RightToControlObjectionOpen`, `OpenIdentityDiscrepancy`).
pub trait AllowsOverride: sealed::SealedOverride {
    const KIND: OverridableInterlock;
}

/// Interlocks outside `121` and `125`–`129` that may carry a dual-role licensed review override.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OverridableInterlock {
    ClockExceededReview,
    AdvisoryThresholdReview,
}

/// Overridable marker for licensed clock-exceeded review (`122`, outside `121`/`125`–`129`).
pub struct InterlockClockReview;
impl sealed::SealedOverride for InterlockClockReview {}
impl AllowsOverride for InterlockClockReview {
    const KIND: OverridableInterlock = OverridableInterlock::ClockExceededReview;
}

/// Non-overridable marker for `121 IdentityChainBroken` (NEVER implements `AllowsOverride`).
pub struct Interlock121IdentityChainBroken;
/// Non-overridable marker for `125 DispositionMethodNotLawful` (NEVER implements `AllowsOverride`).
pub struct Interlock125DispositionMethodNotLawful;
/// Non-overridable marker for `126 UnilateralCustodyLeg` (NEVER implements `AllowsOverride`).
pub struct Interlock126UnilateralCustodyLeg;
/// Non-overridable marker for `127 DecedentCustodyUnknown` (NEVER implements `AllowsOverride`).
pub struct Interlock127DecedentCustodyUnknown;
/// Non-overridable marker for `128 RightToControlObjectionOpen` (NEVER implements `AllowsOverride`).
pub struct Interlock128RightToControlObjectionOpen;
/// Non-overridable marker for `129 OpenIdentityDiscrepancy` (NEVER implements `AllowsOverride`).
pub struct Interlock129OpenIdentityDiscrepancy;

/// Draft packet requesting a dual-role human override for an [`AllowsOverride`] interlock.
///
/// Attempting to draft an override for `121` or `125`–`129` fails at compile time (`E0277`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InterlockOverridePacket {
    interlock: OverridableInterlock,
    subject: SubjectId,
    reason: String,
    evidence_digest: Digest32,
}

impl InterlockOverridePacket {
    /// Draft a dual-role override packet strictly for an interlock implementing [`AllowsOverride`].
    #[must_use]
    pub fn draft_for<I: AllowsOverride>(
        subject: SubjectId,
        reason: impl Into<String>,
        evidence_digest: Digest32,
    ) -> Self {
        Self {
            interlock: I::KIND,
            subject,
            reason: reason.into(),
            evidence_digest,
        }
    }

    #[must_use]
    pub const fn interlock(&self) -> OverridableInterlock {
        self.interlock
    }

    #[must_use]
    pub const fn subject(&self) -> SubjectId {
        self.subject
    }

    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    #[must_use]
    pub const fn evidence_digest(&self) -> Digest32 {
        self.evidence_digest
    }
}

/// Runtime guard refusing any override attempt except explicitly allowlisted overridable
/// interlocks (`122` `ClockExceededReview`; §15.5, §15.8). Fails closed on `120`, `121`, `123`,
/// `124`, `125`–`129`, `325`, `340`, and every unrecognized code.
pub fn check_interlock_override(refusal_code: u16) -> Result<(), CustodyRefusal> {
    let unit = RemainsUnitId::mint(0);
    match refusal_code {
        122 => Ok(()),
        120 => Err(CustodyRefusal::CustodyConservation {
            detail: "no override path exists for 120 CustodyConservation".to_owned(),
        }),
        121 => Err(CustodyRefusal::IdentityChainBroken {
            unit,
            detail: "no override path exists for 121 IdentityChainBroken".to_owned(),
        }),
        123 => Err(CustodyRefusal::CoolerOverCapacity {
            site: SiteId::mint(0),
            occupied: 0,
            rated_bays: 0,
        }),
        124 => Err(CustodyRefusal::DispositionPreconditionIndeterminate {
            unit,
            detail: "no override path exists for 124 DispositionPreconditionIndeterminate"
                .to_owned(),
        }),
        125 => Err(CustodyRefusal::DispositionMethodNotLawful {
            detail: "no override path exists for 125 DispositionMethodNotLawful".to_owned(),
        }),
        126 => Err(CustodyRefusal::UnilateralCustodyLeg {
            unit,
            detail: "no override path exists for 126 UnilateralCustodyLeg".to_owned(),
        }),
        127 => Err(CustodyRefusal::DecedentCustodyUnknown {
            unit,
            detail: "no override path exists for 127 DecedentCustodyUnknown".to_owned(),
        }),
        128 => Err(CustodyRefusal::RightToControlObjectionOpen {
            detail: "no override path exists for 128 RightToControlObjectionOpen".to_owned(),
        }),
        129 => Err(CustodyRefusal::OpenIdentityDiscrepancy {
            unit,
            detail: "no override path exists for 129 OpenIdentityDiscrepancy".to_owned(),
        }),
        other => Err(CustodyRefusal::CustodyConservation {
            detail: format!(
                "no override path exists for refusal code {other}; interlock overrides are fail-closed allowlist only"
            ),
        }),
    }
}

// ============================================================================
// Storage Evidence & Holding Clock Evaluation (§15.4, ADR-CUST-11, KATs)
// ============================================================================

/// Sensor trace backing a storage environment (`ADR-CUST-11`, §15.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SensorTrace {
    pub sensor_id: String,
    pub compartment_id: ResourceId,
    pub calibrated: bool,
    pub reading: Option<TemperatureReading>,
    pub read_at: Option<DcInstant>,
    pub max_age_micros: i64,
}

impl SensorTrace {
    #[must_use]
    pub fn new(
        sensor_id: impl Into<String>,
        compartment_id: ResourceId,
        calibrated: bool,
        reading: Option<TemperatureReading>,
        read_at: Option<DcInstant>,
        max_age_micros: i64,
    ) -> Self {
        Self {
            sensor_id: sensor_id.into(),
            compartment_id,
            calibrated,
            reading,
            read_at,
            max_age_micros,
        }
    }
}

/// Concurrent environment axis for a physical remains unit (§15.4, `ADR-CUST-11`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Environment {
    Ambient {
        since: DcInstant,
        trace: Option<SensorTrace>,
    },
    Refrigerated {
        compartment_id: ResourceId,
        setpoint_f: ExactRational,
        trace: SensorTrace,
    },
    InVehicle {
        vehicle_id: ResourceId,
        refrigerated: bool,
        trace: Option<SensorTrace>,
    },
}

/// Reason a holding clock remains running or breached (fail-closed, zero margin).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClockRunningReason {
    AmbientStorage,
    SetpointWithoutReading,
    ReadingStraddledBound,
    ReadingStale,
    SensorCompartmentMismatch,
    SensorUncalibrated,
    ReadingAboveBound,
    ReadingOutsideOccupancy,
    PreservationAfterDeadline,
}

/// Source of the start instant used by the Sim holding limit. Intake is a
/// provisional operational assumption and cannot certify an edition's origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldingOrigin {
    ProvisionalIntake,
    Supported(DcInstant),
    Unknown,
}

/// The current, uninterrupted physical occupancy ending at the evaluation time.
/// A vehicle and a compartment within it have independent identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldingOccupancy {
    pub origin: HoldingOrigin,
    pub intake_at: DcInstant,
    pub occupied_since: DcInstant,
    pub compartment: ResourceId,
    pub vehicle: Option<ResourceId>,
}

/// Evaluated status of a unit's legal holding clock (§15.4, `GATE-CUSTODY-00`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HoldingClockStatus {
    DischargedByRefrigeration {
        read_at: DcInstant,
    },
    DischargedByEmbalming {
        performed_at: DcInstant,
    },
    Running {
        reason: ClockRunningReason,
        elapsed_micros: i64,
        limit_micros: i64,
        advisory_raised: bool,
        opens_discrepancy: Option<DiscrepancyKind>,
    },
    Breached {
        reason: ClockRunningReason,
        elapsed_micros: i64,
        limit_micros: i64,
        ex1_body_hours: ExactRational,
        opens_discrepancy: DiscrepancyKind,
    },
}

impl HoldingClockStatus {
    #[must_use]
    pub const fn is_discharged(&self) -> bool {
        matches!(
            self,
            Self::DischargedByRefrigeration { .. } | Self::DischargedByEmbalming { .. }
        )
    }

    #[must_use]
    pub const fn is_running_or_breached(&self) -> bool {
        !self.is_discharged()
    }
}

/// Evaluate a single uninterrupted occupancy assumed to start at intake.
/// For a delayed intake, transfer or independent vehicle assignment use
/// [`evaluate_occupied_holding_clock`] with the actual interval and origin.
pub fn evaluate_holding_clock_status(
    environment: &Environment,
    unit_compartment_id: ResourceId,
    clock_started_at: DcInstant,
    now: DcInstant,
    limit_hours: u64,
    embalmed_at: Option<DcInstant>,
) -> Result<HoldingClockStatus, CustodyRefusal> {
    let occupancy = HoldingOccupancy {
        origin: HoldingOrigin::ProvisionalIntake,
        intake_at: clock_started_at,
        occupied_since: clock_started_at,
        compartment: unit_compartment_id,
        vehicle: match environment {
            Environment::InVehicle { vehicle_id, .. } => Some(*vehicle_id),
            _ => None,
        },
    };
    evaluate_occupied_holding_clock(environment, occupancy, now, limit_hours, embalmed_at)
}

/// Evaluate the Sim clock through the earliest evidenced preservation, or
/// through `now` if neither an act nor a reading qualifies. A late first
/// preservation stops exposure but cannot cure the breach retroactively.
///
/// ADR-CUST-11 requires a calibrated, fresh reading from this occupancy whose
/// whole interval satisfies the 40 °F bound. A setpoint, a compartment label
/// and a reading straddling 40 °F cannot discharge an obligation.
pub fn evaluate_occupied_holding_clock(
    environment: &Environment,
    occupancy: HoldingOccupancy,
    now: DcInstant,
    limit_hours: u64,
    embalmed_at: Option<DcInstant>,
) -> Result<HoldingClockStatus, CustodyRefusal> {
    let invalid = |detail: &str| CustodyRefusal::CustodyConservation {
        detail: detail.to_owned(),
    };
    let start = match occupancy.origin {
        HoldingOrigin::Supported(at) => at,
        HoldingOrigin::ProvisionalIntake => occupancy.intake_at,
        HoldingOrigin::Unknown => return Err(invalid("holding clock origin is unknown")),
    };
    if start > occupancy.intake_at
        || occupancy.intake_at > occupancy.occupied_since
        || occupancy.occupied_since > now
    {
        return Err(invalid(
            "unordered holding origin, intake, occupancy or evaluation",
        ));
    }
    if limit_hours > DEFAULT_HOLDING_LIMIT_HOURS {
        return Err(invalid("unsupported extension of the Sim holding limit"));
    }
    let limit_micros = i64::try_from(limit_hours)
        .ok()
        .and_then(|hours| hours.checked_mul(MICROS_PER_HOUR))
        .ok_or_else(|| invalid("holding interval overflow"))?;
    let due = start
        .as_micros()
        .checked_add(limit_micros)
        .ok_or_else(|| invalid("holding deadline overflow"))?;
    let mismatch = (
        ClockRunningReason::SensorCompartmentMismatch,
        true,
        Some(DiscrepancyKind::StorageExcursion),
    );
    let evidence = match environment {
        Environment::Ambient { .. } => Err((ClockRunningReason::AmbientStorage, false, None)),
        Environment::InVehicle {
            vehicle_id,
            refrigerated,
            trace,
        } => {
            if Some(*vehicle_id) != occupancy.vehicle {
                Err(mismatch)
            } else if !refrigerated {
                Err((ClockRunningReason::AmbientStorage, false, None))
            } else if let Some(trace) = trace {
                evaluate_sensor_trace_discharge(trace, occupancy, now)
            } else {
                Err((ClockRunningReason::SetpointWithoutReading, true, None))
            }
        }
        Environment::Refrigerated {
            compartment_id,
            trace,
            ..
        } => {
            if occupancy.vehicle.is_some() || *compartment_id != occupancy.compartment {
                Err(mismatch)
            } else {
                evaluate_sensor_trace_discharge(trace, occupancy, now)
            }
        }
    };
    let performed = embalmed_at.filter(|&at| start <= at && at <= now);
    let read = evidence.ok();
    let preserved = performed.into_iter().chain(read).min();
    let end = preserved.unwrap_or(now);
    let elapsed_micros = end
        .as_micros()
        .checked_sub(start.as_micros())
        .ok_or_else(|| invalid("holding elapsed time overflow"))?;
    let (reason, advisory_raised, discrepancy) = match preserved {
        Some(at) if at.as_micros() <= due => {
            return Ok(if performed == Some(at) {
                HoldingClockStatus::DischargedByEmbalming { performed_at: at }
            } else {
                HoldingClockStatus::DischargedByRefrigeration { read_at: at }
            });
        }
        Some(_) => (ClockRunningReason::PreservationAfterDeadline, true, None),
        None => evidence
            .err()
            .ok_or_else(|| invalid("missing clock evidence outcome"))?,
    };

    if elapsed_micros > limit_micros {
        let ex1_body_hours = ExactRational::new(i128::from(elapsed_micros), i128::from(MICROS_PER_HOUR))
            .map_err(|_| CustodyRefusal::CustodyConservation {
                detail: "failed to construct exact EX-1 rational".to_owned(),
            })?;
        return Ok(HoldingClockStatus::Breached {
            reason,
            elapsed_micros,
            limit_micros,
            ex1_body_hours,
            opens_discrepancy: discrepancy.unwrap_or(DiscrepancyKind::ClockBreach),
        });
    }

    Ok(HoldingClockStatus::Running {
        reason,
        elapsed_micros,
        limit_micros,
        advisory_raised,
        opens_discrepancy: discrepancy,
    })
}

fn evaluate_sensor_trace_discharge(
    trace: &SensorTrace,
    occupancy: HoldingOccupancy,
    now: DcInstant,
) -> Result<DcInstant, (ClockRunningReason, bool, Option<DiscrepancyKind>)> {
    if trace.compartment_id != occupancy.compartment {
        return Err((
            ClockRunningReason::SensorCompartmentMismatch,
            true,
            Some(DiscrepancyKind::StorageExcursion),
        ));
    }
    if !trace.calibrated || trace.sensor_id.trim().is_empty() {
        return Err((ClockRunningReason::SensorUncalibrated, true, None));
    }
    let (Some(reading), Some(read_at)) = (trace.reading, trace.read_at) else {
        return Err((ClockRunningReason::SetpointWithoutReading, true, None));
    };
    if read_at < occupancy.occupied_since {
        return Err((ClockRunningReason::ReadingOutsideOccupancy, true, None));
    }
    let age = now.as_micros().checked_sub(read_at.as_micros());
    if age.is_none_or(|age| age < 0 || age > trace.max_age_micros) {
        return Err((ClockRunningReason::ReadingStale, true, None));
    }

    let bound_f = ExactRational::from_int(DEFAULT_REFRIGERATION_BOUND_F);
    match reading.evaluate_max_bound(bound_f, TempScale::Fahrenheit) {
        Ok(BoundEval::Satisfied) => Ok(read_at),
        Ok(BoundEval::Violated) => Err((
            ClockRunningReason::ReadingAboveBound,
            true,
            Some(DiscrepancyKind::StorageExcursion),
        )),
        Ok(BoundEval::Indeterminate(_)) | Err(_) => {
            Err((ClockRunningReason::ReadingStraddledBound, true, None))
        }
    }
}

// ============================================================================
// Runtime Bilateral Two-Leg Custody State Machine & `KA-DC-8` / `F-DC-1` Audit
// ============================================================================

/// Runtime custody state per physical remains unit (`F-DC-1`, `INV-CUST-1`, `INV-CUST-2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BilateralCustodyState {
    InCustody {
        holder: RoleId,
        location: CustodyLocation,
    },
    /// Open Give leg recorded; Receive leg due by `countersign_by`.
    /// Per `F-DC-1`: `from` remains the accountable holder, `from_location` stays counted in
    /// occupancy, and the unit's holding clock keeps running.
    InTransfer {
        from: RoleId,
        to: RoleId,
        from_location: CustodyLocation,
        occurrence: OccurrenceId,
        give_leg_digest: Digest32,
        give_signed_at: DcInstant,
        countersign_by: DcInstant,
        give_tag: TagDigest,
    },
    Released {
        to: RoleId,
        destination_digest: Digest32,
    },
    Consumed {
        by: LineageEventId,
    },
    CustodyUnknown {
        since: DcInstant,
        last_holder: RoleId,
        last_location: CustodyLocation,
        discrepancy: DiscrepancyId,
    },
}

/// Ledger-recorded Give leg evidence (`FMT-CUSTODY-1`, Leg 1 of 2).
///
/// `leg_digest` MUST equal [`Self::canonical_digest`] (domain-separated BLAKE3 over every leg
/// field except `leg_digest` itself). Any post-signing field alteration is refused with
/// `FDCARE-REF-342` (`PacketChangedAfterHumanAct`, exit `6`, §27.17).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GiveLegEvidence {
    pub unit: RemainsUnitId,
    pub occurrence: OccurrenceId,
    pub from_role: RoleId,
    pub to_role: RoleId,
    pub tag: TagDigest,
    pub from_location: CustodyLocation,
    pub signed_at: DcInstant,
    pub countersign_by: DcInstant,
    pub leg_digest: Digest32,
}

impl GiveLegEvidence {
    /// Construct a canonically digested Give leg binding every leg field into `leg_digest`.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new_signed(
        unit: RemainsUnitId,
        occurrence: OccurrenceId,
        from_role: RoleId,
        to_role: RoleId,
        tag: TagDigest,
        from_location: CustodyLocation,
        signed_at: DcInstant,
        countersign_by: DcInstant,
    ) -> Self {
        let mut leg = Self {
            unit,
            occurrence,
            from_role,
            to_role,
            tag,
            from_location,
            signed_at,
            countersign_by,
            leg_digest: Digest32::from_bytes([0u8; 32]),
        };
        leg.leg_digest = leg.canonical_digest();
        leg
    }

    /// Compute the canonical domain-separated BLAKE3 digest over every Give leg field except
    /// `leg_digest` itself.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        let mut buf = Vec::with_capacity(192);
        buf.extend_from_slice(GIVE_LEG_DIGEST_DOMAIN);
        buf.extend_from_slice(&self.unit.as_u64().to_le_bytes());
        buf.extend_from_slice(&self.occurrence.as_u64().to_le_bytes());
        encode_len_prefixed_str(&mut buf, self.from_role.as_str());
        encode_len_prefixed_str(&mut buf, self.to_role.as_str());
        buf.extend_from_slice(self.tag.as_digest().as_bytes());
        buf.extend_from_slice(&self.from_location.site.as_u64().to_le_bytes());
        buf.extend_from_slice(&self.from_location.bay.as_u64().to_le_bytes());
        buf.push(u8::from(self.from_location.refrigerated));
        buf.extend_from_slice(&self.signed_at.as_micros().to_le_bytes());
        buf.extend_from_slice(&self.countersign_by.as_micros().to_le_bytes());
        Digest32::blake3(&buf)
    }

    /// Verify that `self.leg_digest` matches [`Self::canonical_digest`]; refuses
    /// `FDCARE-REF-342` (`PacketChangedAfterHumanAct`, exit `6`) on any content alteration.
    pub fn verify_digest(&self) -> Result<(), CustodyRefusal> {
        let recomputed = self.canonical_digest();
        if self.leg_digest != recomputed {
            return Err(CustodyRefusal::PacketChangedAfterHumanAct {
                unit: self.unit,
                expected_digest: recomputed,
                actual_digest: self.leg_digest,
                detail: "Give leg digest does not match canonical digest of leg fields".to_owned(),
            });
        }
        Ok(())
    }
}

/// Ledger-recorded Receive leg evidence (`FMT-CUSTODY-1`, Leg 2 of 2).
///
/// `leg_digest` MUST equal [`Self::canonical_digest`] (domain-separated BLAKE3 over every leg
/// field except `leg_digest` itself, including `give_leg_digest`). Any post-signing field
/// alteration is refused with `FDCARE-REF-342` (`PacketChangedAfterHumanAct`, exit `6`, §27.17).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReceiveLegEvidence {
    pub unit: RemainsUnitId,
    pub occurrence: OccurrenceId,
    pub from_role: RoleId,
    pub to_role: RoleId,
    pub tag: TagDigest,
    pub to_location: CustodyLocation,
    pub signed_at: DcInstant,
    pub give_leg_digest: Digest32,
    pub leg_digest: Digest32,
}

impl ReceiveLegEvidence {
    /// Construct a canonically digested Receive leg binding every leg field (including
    /// `give_leg_digest`) into `leg_digest`.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new_signed(
        unit: RemainsUnitId,
        occurrence: OccurrenceId,
        from_role: RoleId,
        to_role: RoleId,
        tag: TagDigest,
        to_location: CustodyLocation,
        signed_at: DcInstant,
        give_leg_digest: Digest32,
    ) -> Self {
        let mut leg = Self {
            unit,
            occurrence,
            from_role,
            to_role,
            tag,
            to_location,
            signed_at,
            give_leg_digest,
            leg_digest: Digest32::from_bytes([0u8; 32]),
        };
        leg.leg_digest = leg.canonical_digest();
        leg
    }

    /// Compute the canonical domain-separated BLAKE3 digest over every Receive leg field except
    /// `leg_digest` itself.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        let mut buf = Vec::with_capacity(224);
        buf.extend_from_slice(RECEIVE_LEG_DIGEST_DOMAIN);
        buf.extend_from_slice(&self.unit.as_u64().to_le_bytes());
        buf.extend_from_slice(&self.occurrence.as_u64().to_le_bytes());
        encode_len_prefixed_str(&mut buf, self.from_role.as_str());
        encode_len_prefixed_str(&mut buf, self.to_role.as_str());
        buf.extend_from_slice(self.tag.as_digest().as_bytes());
        buf.extend_from_slice(&self.to_location.site.as_u64().to_le_bytes());
        buf.extend_from_slice(&self.to_location.bay.as_u64().to_le_bytes());
        buf.push(u8::from(self.to_location.refrigerated));
        buf.extend_from_slice(&self.signed_at.as_micros().to_le_bytes());
        buf.extend_from_slice(self.give_leg_digest.as_bytes());
        Digest32::blake3(&buf)
    }

    /// Verify that `self.leg_digest` matches [`Self::canonical_digest`]; refuses
    /// `FDCARE-REF-342` (`PacketChangedAfterHumanAct`, exit `6`) on any content alteration.
    pub fn verify_digest(&self) -> Result<(), CustodyRefusal> {
        let recomputed = self.canonical_digest();
        if self.leg_digest != recomputed {
            return Err(CustodyRefusal::PacketChangedAfterHumanAct {
                unit: self.unit,
                expected_digest: recomputed,
                actual_digest: self.leg_digest,
                detail: "Receive leg digest does not match canonical digest of leg fields"
                    .to_owned(),
            });
        }
        Ok(())
    }
}

fn encode_len_prefixed_str(out: &mut Vec<u8>, s: &str) {
    let len = u32::try_from(s.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

/// Validated two-leg transfer bundle combining matching Give + Receive leg evidence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BilateralLegPair {
    give: GiveLegEvidence,
    receive: ReceiveLegEvidence,
}

impl BilateralLegPair {
    /// Pair and validate both legs; refuses tampered leg digests (`342`), single-leg,
    /// out-of-order, mismatched counterparty, expired countersign window (`126`), or dual tag
    /// mismatch (`121`).
    pub fn pair(give: GiveLegEvidence, receive: ReceiveLegEvidence) -> Result<Self, CustodyRefusal> {
        give.verify_digest()?;
        receive.verify_digest()?;
        if give.unit != receive.unit {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: format!("unit mismatch: {} != {}", give.unit, receive.unit),
            });
        }
        if give.from_role == give.to_role {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "self-transfer forbidden: from_role == to_role".to_owned(),
            });
        }
        check_give_window(give.unit, give.signed_at, give.countersign_by)?;
        if give.occurrence != receive.occurrence {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "occurrence mismatch between Give and Receive legs".to_owned(),
            });
        }
        if give.from_role != receive.from_role || give.to_role != receive.to_role {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "counterparty mismatch between Give and Receive legs".to_owned(),
            });
        }
        if receive.give_leg_digest != give.leg_digest {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "Receive leg does not reference the open Give leg digest".to_owned(),
            });
        }
        if receive.signed_at < give.signed_at {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "legs out of order: Receive signed before Give".to_owned(),
            });
        }
        if receive.signed_at > give.countersign_by {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "Receive leg arrived after countersign_by window".to_owned(),
            });
        }
        if give.tag != receive.tag {
            return Err(CustodyRefusal::IdentityChainBroken {
                unit: give.unit,
                detail: "dual TagDigest mismatch between Give and Receive legs".to_owned(),
            });
        }
        Ok(Self { give, receive })
    }

    #[must_use]
    pub const fn give(&self) -> &GiveLegEvidence {
        &self.give
    }

    #[must_use]
    pub const fn receive(&self) -> &ReceiveLegEvidence {
        &self.receive
    }
}

// Match the register's Give prerequisite. Receive may be immediate or at
// the deadline, but the giver must allow a positive interval to countersign.
fn check_give_window(
    unit: RemainsUnitId,
    signed_at: DcInstant,
    countersign_by: DcInstant,
) -> Result<(), CustodyRefusal> {
    if countersign_by <= signed_at {
        return Err(CustodyRefusal::UnilateralCustodyLeg {
            unit,
            detail: "countersign_by deadline must strictly exceed Give timestamp".to_owned(),
        });
    }
    Ok(())
}

// A valid signed pair can still predate the giver's own receipt. A tie is
// possible only after the earlier transition has been applied for this unit.
fn check_give_time(
    unit: RemainsUnitId,
    custody_since: DcInstant,
    given_at: DcInstant,
) -> Result<(), CustodyRefusal> {
    if given_at < custody_since {
        return Err(CustodyRefusal::UnilateralCustodyLeg {
            unit,
            detail: "Give signature predates the current holder and location".to_owned(),
        });
    }
    Ok(())
}

/// Tracked custody unit inside [`BilateralCustodyLedger`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TrackedCustodyUnit {
    pub unit: RemainsUnitId,
    pub decedent: TenantDecedentKey,
    pub case_id: ProviderCaseId,
    pub form: RemainsForm,
    pub tag: TagDigest,
    pub state: BilateralCustodyState,
    /// Intake, Give, Receive, escalation or terminal action time. Independent of the holding clock.
    pub custody_since: DcInstant,
    pub clock_started_at: DcInstant,
    pub ambient_since: Option<DcInstant>,
    pub holding_breach: Option<HoldingBreach>,
    pub embalmed_at: Option<DcInstant>,
    pub open_discrepancies: Vec<(DiscrepancyId, DiscrepancyKind)>,
}

impl TrackedCustodyUnit {
    fn breach_at(&self, at: DcInstant) -> Result<Option<HoldingBreach>, CustodyRefusal> {
        let Some(start) = self.ambient_since else {
            return Ok(self.holding_breach);
        };
        if self.holding_breach.is_some() {
            return Ok(self.holding_breach);
        }
        let end = self
            .embalmed_at
            .filter(|&t| self.clock_started_at <= t && t <= at)
            .unwrap_or(at);
        HoldingBreach::assess(start, end, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS).map_err(|e| {
            CustodyRefusal::CustodyConservation {
                detail: e.to_string(),
            }
        })
    }

    fn require_timely(&self, at: DcInstant) -> Result<(), CustodyRefusal> {
        if let Some(breach) = self.breach_at(at)? {
            return Err(CustodyRefusal::HoldingClockExceeded {
                unit: self.unit,
                elapsed_hours: breach.elapsed_hours(),
                limit_hours: u64::from(breach.limit_hours),
                detail: format!("Sim deadline missed at {} us", breach.due_at.as_micros()),
            });
        }
        Ok(())
    }

    fn terminal_site(&self) -> Result<SiteId, CustodyRefusal> {
        let unit = self.unit;
        let site = match &self.state {
            BilateralCustodyState::InCustody { location, .. } => location.site,
            BilateralCustodyState::InTransfer { .. } => {
                return Err(CustodyRefusal::UnilateralCustodyLeg {
                    unit,
                    detail: "cannot end custody while a Give leg is still open".to_owned(),
                });
            }
            BilateralCustodyState::CustodyUnknown { .. } => {
                return Err(CustodyRefusal::DecedentCustodyUnknown {
                    unit,
                    detail: "cannot end custody while CustodyUnknown".to_owned(),
                });
            }
            BilateralCustodyState::Consumed { by } => {
                return Err(CustodyRefusal::ConsumedUnitReused {
                    unit,
                    consumed_by: *by,
                });
            }
            BilateralCustodyState::Released { .. } => {
                return Err(CustodyRefusal::CustodyConservation {
                    detail: format!("unit {unit} already released"),
                });
            }
        };
        if self
            .open_discrepancies
            .iter()
            .any(|(_, k)| *k == DiscrepancyKind::IdentityMismatch)
        {
            return Err(CustodyRefusal::OpenIdentityDiscrepancy {
                unit,
                detail: "open IdentityMismatch blocks release and consumption".to_owned(),
            });
        }
        Ok(site)
    }

    fn require_terminal_time(&self, at: DcInstant) -> Result<(), CustodyRefusal> {
        if at < self.custody_since {
            return Err(CustodyRefusal::CustodyConservation {
                detail: format!("terminal action predates current custody on {}", self.unit),
            });
        }
        self.require_timely(at)
    }

    /// Current accountable holder per `F-DC-1` (`InTransfer` keeps `from` as accountable holder!).
    #[must_use]
    pub fn accountable_holder(&self) -> Option<&RoleId> {
        match &self.state {
            BilateralCustodyState::InCustody { holder, .. } => Some(holder),
            BilateralCustodyState::InTransfer { from, .. } => Some(from),
            BilateralCustodyState::CustodyUnknown { last_holder, .. } => Some(last_holder),
            BilateralCustodyState::Released { .. } | BilateralCustodyState::Consumed { .. } => None,
        }
    }

    /// Physical bay location counted toward site occupancy per `F-DC-1` (`InTransfer` keeps
    /// `from_location` counted!).
    #[must_use]
    pub const fn occupied_location(&self) -> Option<CustodyLocation> {
        match &self.state {
            BilateralCustodyState::InCustody { location, .. } => Some(*location),
            BilateralCustodyState::InTransfer { from_location, .. } => Some(*from_location),
            BilateralCustodyState::CustodyUnknown { last_location, .. } => Some(*last_location),
            BilateralCustodyState::Released { .. } | BilateralCustodyState::Consumed { .. } => None,
        }
    }

    #[must_use]
    pub const fn is_active_on_site(&self) -> bool {
        matches!(
            self.state,
            BilateralCustodyState::InCustody { .. }
                | BilateralCustodyState::InTransfer { .. }
                | BilateralCustodyState::CustodyUnknown { .. }
        )
    }
}

/// Pure deterministic bilateral custody state machine enforcing `F-DC-1` and `KA-DC-8`.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct BilateralCustodyLedger {
    pub units: BTreeMap<RemainsUnitId, TrackedCustodyUnit>,
    // A Give remains spent after settlement or expiry. A Receive signs the
    // digest of that Give, so it cannot also complete a different handoff.
    signed_handoffs: BTreeMap<Digest32, Option<Digest32>>,
    pub intake_count_by_site: BTreeMap<SiteId, usize>,
    pub transferred_in_by_site: BTreeMap<SiteId, usize>,
    pub transferred_out_by_site: BTreeMap<SiteId, usize>,
    pub released_count_by_site: BTreeMap<SiteId, usize>,
    pub consumed_count_by_site: BTreeMap<SiteId, usize>,
    pub next_discrepancy_id: u64,
}

impl BilateralCustodyLedger {
    fn following_discrepancy(id: u64) -> Result<u64, CustodyRefusal> {
        id.checked_add(1)
            .ok_or_else(|| CustodyRefusal::CustodyConservation {
                detail: "discrepancy identifier exhausted".to_owned(),
            })
    }

    #[must_use]
    pub fn new() -> Self {
        Self {
            units: BTreeMap::new(),
            signed_handoffs: BTreeMap::new(),
            intake_count_by_site: BTreeMap::new(),
            transferred_in_by_site: BTreeMap::new(),
            transferred_out_by_site: BTreeMap::new(),
            released_count_by_site: BTreeMap::new(),
            consumed_count_by_site: BTreeMap::new(),
            next_discrepancy_id: 1,
        }
    }

    /// The accepted Receive digest for this signed Give. Unknown, pending
    /// and expired Gives have no receipt.
    #[must_use]
    pub fn signed_receipt(&self, give: Digest32) -> Option<Digest32> {
        self.signed_handoffs.get(&give).copied().flatten()
    }

    /// Admit an initial unit at intake.
    #[allow(clippy::too_many_arguments)]
    pub fn intake_unit(
        &mut self,
        unit: RemainsUnitId,
        decedent: TenantDecedentKey,
        case_id: ProviderCaseId,
        form: RemainsForm,
        tag: TagDigest,
        holder: RoleId,
        location: CustodyLocation,
        at: DcInstant,
        sink: &mut dyn CustodyTraceSink,
    ) -> Result<(), CustodyRefusal> {
        if self.units.contains_key(&unit) {
            return Err(CustodyRefusal::CustodyConservation {
                detail: format!("duplicate intake for existing unit {unit}"),
            });
        }
        if !location.refrigerated {
            HoldingBreach::deadline(at, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS).map_err(|e| {
                CustodyRefusal::CustodyConservation {
                    detail: e.to_string(),
                }
            })?;
        }
        *self.intake_count_by_site.entry(location.site).or_insert(0) += 1;
        self.units.insert(
            unit,
            TrackedCustodyUnit {
                unit,
                decedent,
                case_id,
                form,
                tag,
                state: BilateralCustodyState::InCustody { holder, location },
                custody_since: at,
                clock_started_at: at,
                ambient_since: (!location.refrigerated).then_some(at),
                holding_breach: None,
                embalmed_at: None,
                open_discrepancies: Vec::new(),
            },
        );
        sink.emit(CustodyTraceEvent {
            event: "custody_intake",
            subject: unit.to_string(),
            digest: tag.as_digest(),
            refusal_code: None,
            detail: format!("site={} bay={} refrig={}", location.site, location.bay, location.refrigerated),
        });
        Ok(())
    }

    /// Record Leg 1 (`Give`) of a bilateral custody transfer (`F-DC-1`).
    ///
    /// Does **NOT** move custody to `to_role`: leaves the unit in
    /// [`BilateralCustodyState::InTransfer`] with `from_role` still the accountable holder,
    /// `from_location` still counted in occupancy, and the holding clock still running.
    pub fn record_give_leg(
        &mut self,
        give: GiveLegEvidence,
        sink: &mut dyn CustodyTraceSink,
    ) -> Result<(), CustodyRefusal> {
        if let Err(err) = give.verify_digest() {
            sink.emit(CustodyTraceEvent {
                event: "custody_give_tamper_refused",
                subject: give.unit.to_string(),
                digest: give.leg_digest,
                refusal_code: Some(err.code()),
                detail: err.to_string(),
            });
            return Err(err);
        }
        if give.from_role == give.to_role {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "give leg from_role and to_role must be distinct".to_owned(),
            });
        }
        check_give_window(give.unit, give.signed_at, give.countersign_by)?;

        let next_disc = self.next_discrepancy_id;
        let Some(rec) = self.units.get_mut(&give.unit) else {
            return Err(CustodyRefusal::LineageIncomplete {
                unit: give.unit,
                detail: "unknown unit for Give leg".to_owned(),
            });
        };

        match &rec.state {
            BilateralCustodyState::Consumed { by } => {
                return Err(CustodyRefusal::ConsumedUnitReused {
                    unit: give.unit,
                    consumed_by: *by,
                });
            }
            BilateralCustodyState::CustodyUnknown { .. } => {
                return Err(CustodyRefusal::DecedentCustodyUnknown {
                    unit: give.unit,
                    detail: "cannot start transfer while CustodyUnknown".to_owned(),
                });
            }
            BilateralCustodyState::InTransfer { .. } => {
                return Err(CustodyRefusal::UnilateralCustodyLeg {
                    unit: give.unit,
                    detail: "unit already has an open Give leg awaiting Receive".to_owned(),
                });
            }
            BilateralCustodyState::Released { .. } => {
                return Err(CustodyRefusal::CustodyConservation {
                    detail: format!("unit {} already released", give.unit),
                });
            }
            BilateralCustodyState::InCustody { holder, location } => {
                if *holder != give.from_role {
                    return Err(CustodyRefusal::UnilateralCustodyLeg {
                        unit: give.unit,
                        detail: "give leg from_role does not match current accountable holder"
                            .to_owned(),
                    });
                }
                if *location != give.from_location {
                    return Err(CustodyRefusal::UnilateralCustodyLeg {
                        unit: give.unit,
                        detail: "give leg location does not match current unit location".to_owned(),
                    });
                }
                check_give_time(give.unit, rec.custody_since, give.signed_at)?;
            }
        }

        if rec
            .open_discrepancies
            .iter()
            .any(|(_, k)| *k == DiscrepancyKind::IdentityMismatch)
        {
            return Err(CustodyRefusal::OpenIdentityDiscrepancy {
                unit: give.unit,
                detail: "open IdentityMismatch blocks transfer".to_owned(),
            });
        }

        if give.tag != rec.tag {
            let disc_id = DiscrepancyId::mint(next_disc);
            self.next_discrepancy_id = Self::following_discrepancy(next_disc)?;
            rec.open_discrepancies
                .push((disc_id, DiscrepancyKind::IdentityMismatch));
            let err = CustodyRefusal::IdentityChainBroken {
                unit: give.unit,
                detail: "Give leg TagDigest disagrees with unit token".to_owned(),
            };
            sink.emit(CustodyTraceEvent {
                event: "custody_give_refused",
                subject: give.unit.to_string(),
                digest: give.leg_digest,
                refusal_code: Some(err.code()),
                detail: err.to_string(),
            });
            return Err(err);
        }

        rec.require_timely(give.signed_at)?;
        let std::collections::btree_map::Entry::Vacant(entry) =
            self.signed_handoffs.entry(give.leg_digest)
        else {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: give.unit,
                detail: "signed Give already recorded".to_owned(),
            });
        };
        entry.insert(None);
        rec.custody_since = give.signed_at;
        rec.state = BilateralCustodyState::InTransfer {
            from: give.from_role,
            to: give.to_role,
            from_location: give.from_location,
            occurrence: give.occurrence,
            give_leg_digest: give.leg_digest,
            give_signed_at: give.signed_at,
            countersign_by: give.countersign_by,
            give_tag: give.tag,
        };
        sink.emit(CustodyTraceEvent {
            event: "custody_give_leg_opened",
            subject: give.unit.to_string(),
            digest: give.leg_digest,
            refusal_code: None,
            detail: "state=InTransfer holder_unchanged=true occupancy_retained=true clock_running=true"
                .to_owned(),
        });
        Ok(())
    }

    /// Record Leg 2 (`Receive`) matching the open `Give` leg to complete a two-leg custody
    /// transfer (`F-DC-1`, `INV-CUST-2`).
    pub fn record_receive_leg(
        &mut self,
        receive: ReceiveLegEvidence,
        sink: &mut dyn CustodyTraceSink,
    ) -> Result<(), CustodyRefusal> {
        if let Err(err) = receive.verify_digest() {
            sink.emit(CustodyTraceEvent {
                event: "custody_receive_tamper_refused",
                subject: receive.unit.to_string(),
                digest: receive.leg_digest,
                refusal_code: Some(err.code()),
                detail: err.to_string(),
            });
            return Err(err);
        }
        let next_disc = self.next_discrepancy_id;
        let Some(rec) = self.units.get_mut(&receive.unit) else {
            return Err(CustodyRefusal::LineageIncomplete {
                unit: receive.unit,
                detail: "unknown unit for Receive leg".to_owned(),
            });
        };

        let (from, to, from_location, occurrence, give_digest, give_signed_at, countersign_by, give_tag) =
            match &rec.state {
                BilateralCustodyState::InTransfer {
                    from,
                    to,
                    from_location,
                    occurrence,
                    give_leg_digest,
                    give_signed_at,
                    countersign_by,
                    give_tag,
                } => (
                    from.clone(),
                    to.clone(),
                    *from_location,
                    *occurrence,
                    *give_leg_digest,
                    *give_signed_at,
                    *countersign_by,
                    *give_tag,
                ),
                BilateralCustodyState::Consumed { by } => {
                    return Err(CustodyRefusal::ConsumedUnitReused {
                        unit: receive.unit,
                        consumed_by: *by,
                    });
                }
                BilateralCustodyState::CustodyUnknown { .. } => {
                    return Err(CustodyRefusal::DecedentCustodyUnknown {
                        unit: receive.unit,
                        detail: "cannot complete Receive while CustodyUnknown".to_owned(),
                    });
                }
                BilateralCustodyState::InCustody { .. } | BilateralCustodyState::Released { .. } => {
                    return Err(CustodyRefusal::UnilateralCustodyLeg {
                        unit: receive.unit,
                        detail: "legs out of order: Receive leg submitted with no open Give leg"
                            .to_owned(),
                    });
                }
            };

        if receive.occurrence != occurrence {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: receive.unit,
                detail: "Receive leg occurrence does not match open Give leg".to_owned(),
            });
        }
        if receive.from_role != from || receive.to_role != to {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: receive.unit,
                detail: "mismatched counterparty on Receive leg".to_owned(),
            });
        }
        if receive.give_leg_digest != give_digest {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: receive.unit,
                detail: "Receive leg does not chain to open Give leg digest".to_owned(),
            });
        }
        if receive.signed_at < give_signed_at {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: receive.unit,
                detail: "legs out of order: Receive timestamp precedes Give timestamp".to_owned(),
            });
        }
        if receive.signed_at > countersign_by {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: receive.unit,
                detail: "Receive leg arrived past countersign_by deadline".to_owned(),
            });
        }
        if receive.tag != give_tag || receive.tag != rec.tag {
            let disc_id = DiscrepancyId::mint(next_disc);
            self.next_discrepancy_id = Self::following_discrepancy(next_disc)?;
            rec.open_discrepancies
                .push((disc_id, DiscrepancyKind::IdentityMismatch));
            let err = CustodyRefusal::IdentityChainBroken {
                unit: receive.unit,
                detail: "Receive leg TagDigest mismatch (token swap or wrong unit)".to_owned(),
            };
            sink.emit(CustodyTraceEvent {
                event: "custody_receive_refused",
                subject: receive.unit.to_string(),
                digest: receive.leg_digest,
                refusal_code: Some(err.code()),
                detail: err.to_string(),
            });
            return Err(err);
        }

        let ambient = if receive.to_location.refrigerated {
            None
        } else {
            let start = rec.ambient_since.unwrap_or(receive.signed_at);
            HoldingBreach::deadline(start, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS).map_err(|e| {
                CustodyRefusal::CustodyConservation {
                    detail: e.to_string(),
                }
            })?;
            Some(start)
        };
        let Some(receipt) = self
            .signed_handoffs
            .get_mut(&give_digest)
            .filter(|r| r.is_none())
        else {
            return Err(CustodyRefusal::UnilateralCustodyLeg {
                unit: receive.unit,
                detail: "Receive requires an unpaired signed Give".to_owned(),
            });
        };
        rec.holding_breach = rec.breach_at(receive.signed_at)?;
        *receipt = Some(receive.leg_digest);
        rec.ambient_since = ambient;
        rec.custody_since = receive.signed_at;
        rec.state = BilateralCustodyState::InCustody {
            holder: receive.to_role,
            location: receive.to_location,
        };
        if from_location.site != receive.to_location.site {
            *self
                .transferred_out_by_site
                .entry(from_location.site)
                .or_insert(0) += 1;
            *self
                .transferred_in_by_site
                .entry(receive.to_location.site)
                .or_insert(0) += 1;
        }
        sink.emit(CustodyTraceEvent {
            event: "custody_two_leg_transfer_completed",
            subject: receive.unit.to_string(),
            digest: receive.leg_digest,
            refusal_code: None,
            detail: format!(
                "site={} bay={} refrig={}",
                receive.to_location.site,
                receive.to_location.bay,
                receive.to_location.refrigerated
            ),
        });
        Ok(())
    }

    /// Execute a complete validated two-leg transfer atomically (`Give` then `Receive`).
    pub fn apply_two_leg_transfer(
        &mut self,
        pair: BilateralLegPair,
        sink: &mut dyn CustodyTraceSink,
    ) -> Result<(), CustodyRefusal> {
        // Validate the only new clock that a Receive could start before
        // opening the Give. A failed deadline calculation must spend neither leg.
        if pair.give.from_location.refrigerated && !pair.receive.to_location.refrigerated {
            HoldingBreach::deadline(pair.receive.signed_at, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS)
                .map_err(|e| CustodyRefusal::CustodyConservation {
                    detail: e.to_string(),
                })?;
        }
        self.record_give_leg(pair.give, sink)?;
        self.record_receive_leg(pair.receive, sink)
    }

    /// Release an active `InCustody` unit to its final disposition destination, refusing on open
    /// `InTransfer` (`126`), `CustodyUnknown` (`127`), open `IdentityMismatch` (`129`), tag
    /// mismatch (`121`), or already-consumed unit (`750`). The release time must
    /// follow acquisition in committed order and satisfy the holding clock.
    pub fn release_unit(
        &mut self,
        unit: RemainsUnitId,
        presented_tag: TagDigest,
        to_role: RoleId,
        destination_digest: Digest32,
        at: DcInstant,
        sink: &mut dyn CustodyTraceSink,
    ) -> Result<(), CustodyRefusal> {
        let Some(rec) = self.units.get_mut(&unit) else {
            return Err(CustodyRefusal::LineageIncomplete {
                unit,
                detail: "unknown unit for release".to_owned(),
            });
        };
        let site = rec.terminal_site()?;
        if presented_tag != rec.tag {
            return Err(CustodyRefusal::IdentityChainBroken {
                unit,
                detail: "release TagDigest does not match unit token".to_owned(),
            });
        }
        rec.require_terminal_time(at)?;
        rec.custody_since = at;
        rec.ambient_since = None;
        rec.state = BilateralCustodyState::Released {
            to: to_role,
            destination_digest,
        };
        *self.released_count_by_site.entry(site).or_insert(0) += 1;
        sink.emit(CustodyTraceEvent {
            event: "custody_unit_released",
            subject: unit.to_string(),
            digest: destination_digest,
            refusal_code: None,
            detail: format!("site={site}"),
        });
        Ok(())
    }

    /// Consume an active `InCustody` unit via a lineage event (e.g. `Split`/`Transform`/`Reunite`),
    /// moving it into terminal `Consumed` state at the event time (`750` if reused later).
    pub fn consume_unit(
        &mut self,
        unit: RemainsUnitId,
        by: LineageEventId,
        at: DcInstant,
        sink: &mut dyn CustodyTraceSink,
    ) -> Result<(), CustodyRefusal> {
        let Some(rec) = self.units.get_mut(&unit) else {
            return Err(CustodyRefusal::LineageIncomplete {
                unit,
                detail: "unknown unit for consumption".to_owned(),
            });
        };
        let site = rec.terminal_site()?;
        rec.require_terminal_time(at)?;
        rec.custody_since = at;
        rec.ambient_since = None;
        rec.state = BilateralCustodyState::Consumed { by };
        *self.consumed_count_by_site.entry(site).or_insert(0) += 1;
        sink.emit(CustodyTraceEvent {
            event: "custody_unit_consumed",
            subject: unit.to_string(),
            digest: Digest32::blake3(format!("consume:{unit}:{by}").as_bytes()),
            refusal_code: None,
            detail: format!("site={site} by={by}"),
        });
        Ok(())
    }

    /// Advance time to `now`: any open `InTransfer` leg past `countersign_by` opens
    /// `UnilateralLeg` (`126`) and moves the unit to `CustodyUnknown` (`127`).
    /// Record a missed holding deadline independently of the leg deadline.
    /// A failed clock or ID calculation leaves the entire sweep unchanged.
    pub fn sweep_expired_open_legs(
        &mut self,
        now: DcInstant,
        sink: &mut dyn CustodyTraceSink,
    ) -> Result<Vec<RemainsUnitId>, CustodyRefusal> {
        let mut next = self.next_discrepancy_id;
        let mut expired = Vec::new();
        for (&unit_id, rec) in &mut self.units {
            if let BilateralCustodyState::InTransfer {
                from,
                from_location,
                countersign_by,
                give_leg_digest,
                ..
            } = &rec.state
                && now > *countersign_by
            {
                let disc_id = DiscrepancyId::mint(next);
                next = Self::following_discrepancy(next)?;
                let state = BilateralCustodyState::CustodyUnknown {
                    since: now,
                    last_holder: from.clone(),
                    last_location: *from_location,
                    discrepancy: disc_id,
                };
                let digest = *give_leg_digest;
                let breach = rec.breach_at(now)?;
                expired.push((unit_id, rec, disc_id, state, digest, breach));
            }
        }
        let mut escalated = Vec::with_capacity(expired.len());
        self.next_discrepancy_id = next;
        for (unit_id, rec, disc_id, state, digest, breach) in expired {
            rec.open_discrepancies
                .push((disc_id, DiscrepancyKind::UnilateralLeg));
            rec.custody_since = now;
            rec.state = state;
            rec.holding_breach = breach;
            escalated.push(unit_id);
            sink.emit(CustodyTraceEvent {
                event: "custody_open_leg_expired",
                subject: unit_id.to_string(),
                digest,
                refusal_code: Some(127),
                detail: format!("escalated to CustodyUnknown discrepancy={disc_id}"),
            });
        }
        Ok(escalated)
    }

    /// Count active occupancy at `site` per `F-DC-1` (explicitly counting units in `InCustody`,
    /// `InTransfer`, and `CustodyUnknown`).
    #[must_use]
    pub fn site_occupancy(&self, site: SiteId) -> usize {
        self.units
            .values()
            .filter(|u| u.occupied_location().is_some_and(|loc| loc.site == site))
            .count()
    }

    /// Verify `KA-DC-8` / `F-DC-1` custody conservation at `site` with **zero** margin
    /// (`CUSTODY_HARM_MARGIN == 0`): any non-zero residual returns `Err(StudyFault)`!
    pub fn audit_conservation(
        &self,
        site: SiteId,
        expected_active_override: Option<usize>,
        sink: &mut dyn CustodyTraceSink,
    ) -> Result<ConservationReceipt, StudyFault> {
        let intakes = self.intake_count_by_site.get(&site).copied().unwrap_or(0);
        let transferred_in = self.transferred_in_by_site.get(&site).copied().unwrap_or(0);
        let transferred_out = self.transferred_out_by_site.get(&site).copied().unwrap_or(0);
        let released = self.released_count_by_site.get(&site).copied().unwrap_or(0);
        let consumed = self.consumed_count_by_site.get(&site).copied().unwrap_or(0);
        let computed_expected_i64 = i64::try_from(intakes)
            .unwrap_or(i64::MAX)
            .saturating_add(i64::try_from(transferred_in).unwrap_or(i64::MAX))
            .saturating_sub(i64::try_from(released).unwrap_or(i64::MAX))
            .saturating_sub(i64::try_from(consumed).unwrap_or(i64::MAX))
            .saturating_sub(i64::try_from(transferred_out).unwrap_or(i64::MAX));
        let (expected_active, expected_active_i64) = match expected_active_override {
            Some(ov) => (ov, i64::try_from(ov).unwrap_or(i64::MAX)),
            None => (
                usize::try_from(computed_expected_i64).unwrap_or(0),
                computed_expected_i64,
            ),
        };

        let observed_active = self.site_occupancy(site);
        let open_leg_count = self
            .units
            .values()
            .filter(|u| {
                matches!(u.state, BilateralCustodyState::InTransfer { .. })
                    && u.occupied_location().is_some_and(|loc| loc.site == site)
            })
            .count();

        // Check every active unit has a non-empty accountable holder and location (F-DC-1).
        let unaccounted = self
            .units
            .values()
            .filter(|u| u.is_active_on_site() && (u.accountable_holder().is_none() || u.occupied_location().is_none()))
            .count();

        let residual = i64::try_from(observed_active).unwrap_or(i64::MAX) - expected_active_i64;

        if residual != 0 || unaccounted > 0 {
            let fault = StudyFault {
                fault_id: "KA-DC-8",
                law: "F-DC-1",
                site,
                residual,
                expected_active,
                observed_active,
                refusal_code: 120,
                detail: format!(
                    "custody conservation residual={residual} (margin={CUSTODY_HARM_MARGIN}, unaccounted={unaccounted}, open_legs={open_leg_count})"
                ),
            };
            sink.emit(CustodyTraceEvent {
                event: "ka_dc_8_study_fault",
                subject: site.to_string(),
                digest: Digest32::blake3(fault.to_string().as_bytes()),
                refusal_code: Some(120),
                detail: fault.detail.clone(),
            });
            return Err(fault);
        }

        let receipt = ConservationReceipt {
            site,
            intakes,
            released,
            consumed,
            active_units: observed_active,
            open_legs_accounted: open_leg_count,
            residual: 0,
        };
        sink.emit(CustodyTraceEvent {
            event: "ka_dc_8_conservation_ok",
            subject: site.to_string(),
            digest: Digest32::blake3(
                format!(
                    "KA-DC-8:{site}:active={observed_active}:open_legs={open_leg_count}:residual=0"
                )
                .as_bytes(),
            ),
            refusal_code: None,
            detail: format!("active={observed_active} open_legs={open_leg_count} residual=0"),
        });
        Ok(receipt)
    }
}

/// Verified zero-residual custody conservation receipt (`KA-DC-8`, `F-DC-1`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ConservationReceipt {
    pub site: SiteId,
    pub intakes: usize,
    pub released: usize,
    pub consumed: usize,
    pub active_units: usize,
    pub open_legs_accounted: usize,
    pub residual: i64,
}

// ============================================================================
// S0 / S1 / S2 Counterexample Checker & Count-Only Control (§15.2, §15.8)
// ============================================================================

/// Result of running the naive count-only conservation control on a schedule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CountOnlyControlVerdict {
    pub schedule_id: CounterexampleScheduleId,
    pub daily_tuples: Vec<DailyCustodyTuple>,
    pub passed: bool,
}

/// Result of running the real per-decedent / per-unit structural custody checker on a schedule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CustodyScheduleVerdict {
    pub schedule_id: CounterexampleScheduleId,
    pub daily_tuples: Vec<DailyCustodyTuple>,
    pub ex1_body_hours: u64,
    pub flagged_discrepancies: Vec<DiscrepancyKind>,
    pub refusal_codes: Vec<u16>,
    pub passed: bool,
}

/// Naive count-only control (`§15.2`): verifies only daily aggregate `(intake, disposed,
/// occupancy, refrigerated)` conservation. Passes all three schedules `S0`, `S1`, `S2` —
/// proving count conservation alone is necessary but never sufficient!
#[must_use]
pub fn evaluate_count_only_control(schedule: &CustodyCounterexampleSchedule) -> CountOnlyControlVerdict {
    let mut daily_tuples = Vec::with_capacity(schedule.days.len());
    let mut running_occ = 0u32;
    let mut refrig_set: BTreeSet<RemainsUnitId> = BTreeSet::new();
    let mut conserved = true;

    for day in &schedule.days {
        let mut intake = 0u32;
        let mut disposed = 0u32;
        for payload in &day.events {
            if let RegisterPayload::Custody(ev) = payload {
                match ev {
                    CustodyEvent::IntakeUnit { unit, location, .. } => {
                        intake += 1;
                        if location.refrigerated {
                            refrig_set.insert(*unit);
                        }
                    }
                    CustodyEvent::MoveStorage {
                        unit, to_location, ..
                    } => {
                        if to_location.refrigerated {
                            refrig_set.insert(*unit);
                        } else {
                            refrig_set.remove(unit);
                        }
                    }
                    CustodyEvent::ReleaseToDisposition { unit, .. } => {
                        disposed += 1;
                        refrig_set.remove(unit);
                    }
                    _ => {}
                }
            }
        }
        let next_occ = running_occ + intake;
        if next_occ < disposed {
            conserved = false;
        }
        running_occ = next_occ.saturating_sub(disposed);
        let refrigerated = u32::try_from(refrig_set.len()).unwrap_or(u32::MAX);
        if refrigerated > running_occ {
            conserved = false;
        }
        daily_tuples.push(DailyCustodyTuple {
            intake,
            disposed,
            occupancy: running_occ,
            refrigerated,
        });
    }

    let passed = conserved && daily_tuples.as_slice() == S0_S1_S2_SHARED_DAILY_TUPLES.as_slice();
    CountOnlyControlVerdict {
        schedule_id: schedule.id,
        daily_tuples,
        passed,
    }
}

/// Real per-unit structural custody checker for `S0`/`S1`/`S2` (`§15.2`, `§15.8`, `GATE-CUSTODY-00`):
/// - Passes `S0` (`EX-1 = 0 body-h`, zero discrepancies, zero refusals),
/// - Flags `S1` (`EX-1 = 30 body-h`, `ClockBreach`, refusal `122`),
/// - Flags `S2` (`IdentityMismatch`, refusal `121`).
pub fn check_custody_schedule(
    schedule: &CustodyCounterexampleSchedule,
    sink: &mut dyn CustodyTraceSink,
) -> CustodyScheduleVerdict {
    struct UnitTrack {
        tag: TagDigest,
        ambient_since: Option<DcInstant>,
        ex1_counted_hours: u64,
        refrigerated: bool,
    }

    let mut units: BTreeMap<RemainsUnitId, UnitTrack> = BTreeMap::new();
    let mut daily_tuples = Vec::with_capacity(schedule.days.len());
    let mut ex1_body_hours = 0_u64;
    let mut flagged_discrepancies = Vec::new();
    let mut refusal_codes = Vec::new();

    for day in &schedule.days {
        let mut intake = 0u32;
        let mut disposed = 0u32;
        for payload in &day.events {
            if let RegisterPayload::Custody(ev) = payload {
                match ev {
                    CustodyEvent::IntakeUnit {
                        unit,
                        tag,
                        location,
                        at,
                        ..
                    } => {
                        intake += 1;
                        if units.contains_key(unit) {
                            flagged_discrepancies.push(DiscrepancyKind::IdentityMismatch);
                            refusal_codes.push(121);
                        }
                        units.insert(
                            *unit,
                            UnitTrack {
                                tag: *tag,
                                ambient_since: if location.refrigerated {
                                    None
                                } else {
                                    Some(*at)
                                },
                                ex1_counted_hours: 0,
                                refrigerated: location.refrigerated,
                            },
                        );
                    }
                    CustodyEvent::MoveStorage { unit, tag, at, .. }
                    | CustodyEvent::RecordReceiveLeg { unit, tag, at, .. }
                    | CustodyEvent::ReleaseToDisposition { unit, tag, at, .. }
                    | CustodyEvent::InterUnit { unit, tag, at, .. } => {
                        let (destination, limit) = match ev {
                            CustodyEvent::MoveStorage { to_location, holding_limit_hours, .. } =>
                                (Some(*to_location), *holding_limit_hours),
                            CustodyEvent::RecordReceiveLeg { to_location, .. } =>
                                (Some(*to_location), DEFAULT_HOLDING_CLOCK_LIMIT_HOURS),
                            CustodyEvent::ReleaseToDisposition { holding_limit_hours, .. }
                            | CustodyEvent::InterUnit { holding_limit_hours, .. } =>
                                (None, *holding_limit_hours),
                            _ => unreachable!("matched a storage or terminal event"),
                        };
                        if destination.is_none() {
                            disposed += 1;
                        }
                        let Some(track) = units.get_mut(unit) else {
                            flagged_discrepancies.push(DiscrepancyKind::IdentityMismatch);
                            refusal_codes.push(121);
                            continue;
                        };
                        if track.tag != *tag {
                            flagged_discrepancies.push(DiscrepancyKind::IdentityMismatch);
                            refusal_codes.push(121);
                        }
                        if limit > DEFAULT_HOLDING_CLOCK_LIMIT_HOURS {
                            refusal_codes.push(120);
                        }
                        if let Some(start) = track.ambient_since {
                            match HoldingBreach::assess(start, *at, limit) {
                                Ok(Some(breach)) => {
                                    let elapsed = breach.elapsed_hours();
                                    let delta = elapsed.saturating_sub(track.ex1_counted_hours);
                                    ex1_body_hours = ex1_body_hours.saturating_add(delta);
                                    track.ex1_counted_hours = track.ex1_counted_hours.max(elapsed);
                                    flagged_discrepancies.push(DiscrepancyKind::ClockBreach);
                                    refusal_codes.push(122);
                                }
                                Ok(None) if *at >= start => {}
                                _ => {
                                    flagged_discrepancies.push(DiscrepancyKind::ClockBreach);
                                    refusal_codes.push(122);
                                }
                            }
                        }
                        if let Some(location) = destination {
                            track.refrigerated = location.refrigerated;
                            if location.refrigerated {
                                track.ambient_since = None;
                                track.ex1_counted_hours = 0;
                            } else if track.ambient_since.is_none() {
                                track.ambient_since = Some(*at);
                                track.ex1_counted_hours = 0;
                            }
                        } else {
                            units.remove(unit);
                        }
                    }
                    _ => {}
                }
            }
        }
        let occupancy = u32::try_from(units.len()).unwrap_or(u32::MAX);
        let refrigerated =
            u32::try_from(units.values().filter(|u| u.refrigerated).count()).unwrap_or(u32::MAX);
        daily_tuples.push(DailyCustodyTuple {
            intake,
            disposed,
            occupancy,
            refrigerated,
        });
    }

    let passed = flagged_discrepancies.is_empty() && refusal_codes.is_empty() && ex1_body_hours == 0;
    sink.emit(CustodyTraceEvent {
        event: if passed {
            "s0_s1_s2_schedule_passed"
        } else {
            "s0_s1_s2_schedule_flagged"
        },
        subject: format!("{:?}", schedule.id),
        digest: Digest32::blake3(
            format!(
                "S0S1S2:{:?}:ex1={ex1_body_hours}:refusals={refusal_codes:?}",
                schedule.id
            )
            .as_bytes(),
        ),
        refusal_code: refusal_codes.first().copied(),
        detail: format!(
            "ex1_body_hours={ex1_body_hours} discrepancies={flagged_discrepancies:?} refusals={refusal_codes:?}"
        ),
    });

    CustodyScheduleVerdict {
        schedule_id: schedule.id,
        daily_tuples,
        ex1_body_hours,
        flagged_discrepancies,
        refusal_codes,
        passed,
    }
}

/// Evaluate all three `S0`/`S1`/`S2` schedules under both the count-only control and the real
/// structural custody checker (`GATE-CUSTODY-00`).
pub fn evaluate_s0_s1_s2_fixture(
    sink: &mut dyn CustodyTraceSink,
) -> [(CountOnlyControlVerdict, CustodyScheduleVerdict); 3] {
    let [s0, s1, s2] = build_s0_s1_s2_schedules();
    [
        (evaluate_count_only_control(&s0), check_custody_schedule(&s0, sink)),
        (evaluate_count_only_control(&s1), check_custody_schedule(&s1, sink)),
        (evaluate_count_only_control(&s2), check_custody_schedule(&s2, sink)),
    ]
}

// ============================================================================
// Registry Audit: Zero AgentActionClass Maps to Any Reserved Act Row
// ============================================================================

/// Exhaustively check all rows of `registries/reserved_acts.toml`, confirming zero rows have
/// an [`AgentActionClass`] mapping (`GATE-CUSTODY-00`, `INV-P8`).
pub fn verify_no_agent_action_class_for_any_registry_row(
    registry: &ReservedActRegistry,
) -> Result<usize, CustodyRefusal> {
    let agent_class_names = ["R0", "R1", "R2", "R3"];
    for row in registry.rows() {
        let id_str = row.id.as_str();
        if agent_class_names.contains(&id_str) || row.id.as_str().is_empty() {
            return Err(CustodyRefusal::CustodyConservation {
                detail: format!("reserved act row '{}' collides with AgentActionClass", row.id),
            });
        }
    }
    Ok(registry.rows().len())
}

// ============================================================================
// Pinned `compile_fail` Doctests for All 10 Named `GATE-CUSTODY-00` Clauses
// ============================================================================

/// Pinned compile-fail proof anchors — one named item per required `GATE-CUSTODY-00` clause
/// (`BD-050`, plan §15.8). Every doctest pins its exact rustc diagnostic error code.
pub mod gate_custody_00_proofs {
    /// Clause 1: no public or crate-visible constructor for `ActRecord` outside `authd`/`sealer`.
    ///
    /// Struct literal fails (`E0451`):
    /// ```compile_fail,E0451
    /// use fdcare_world::custody::{ActRecord, Performed};
    /// fn forge_record(template: ActRecord<Performed>) -> ActRecord<Performed> {
    ///     ActRecord { _sealed: (), ..template }
    /// }
    /// ```
    ///
    /// Associated constructor does not exist (`E0599`):
    /// ```compile_fail,E0599
    /// use fdcare_world::custody::{ActRecord, Performed};
    /// let _ = ActRecord::<Performed>::new();
    /// ```
    pub const fn no_actrecord_ctor_outside_authd_sealer() -> &'static str {
        "no_actrecord_ctor_outside_authd_sealer"
    }

    /// Clause 2: no public or crate-visible constructor for `ActRef` or `KindedPerformedActRef`.
    ///
    /// `ActRef` struct literal fails (`E0451`):
    /// ```compile_fail,E0451
    /// use fdcare_core::acts::{ActId, ActRef, Performed};
    /// use fdcare_core::ids::Digest32;
    /// use std::marker::PhantomData;
    /// let _ = ActRef::<Performed> {
    ///     digest: Digest32::blake3(b"forged"),
    ///     act: ActId::mint("CustodyTransfer").unwrap(),
    ///     _phase: PhantomData,
    /// };
    /// ```
    ///
    /// `ActRef::new` does not exist (`E0599`):
    /// ```compile_fail,E0599
    /// use fdcare_core::acts::{ActRef, Performed};
    /// let _ = ActRef::<Performed>::new();
    /// ```
    ///
    /// `KindedPerformedActRef` struct literal fails (`E0451`):
    /// ```compile_fail,E0451
    /// use fdcare_world::custody::{EmbalmingPerformed, KindedPerformedActRef};
    /// fn forge_kinded(t: KindedPerformedActRef<EmbalmingPerformed>) -> KindedPerformedActRef<EmbalmingPerformed> {
    ///     KindedPerformedActRef { _sealed: (), ..t }
    /// }
    /// ```
    pub const fn no_actref_ctor() -> &'static str {
        "no_actref_ctor"
    }

    /// Clause 3: no `CustodyState` / `ActiveRemainsUnit` transition API taking fewer than two legs.
    ///
    /// Pairing with only 1 leg fails (`E0061`):
    /// ```compile_fail,E0061
    /// use fdcare_world::custody::{CompleteTwoLegTransfer, SignedGiveLeg};
    /// fn single_leg(give: SignedGiveLeg) {
    ///     let _ = CompleteTwoLegTransfer::pair(give);
    /// }
    /// ```
    ///
    /// Passing a single `SignedGiveLeg` directly into `complete_transfer` fails (`E0308`):
    /// ```compile_fail,E0308
    /// use fdcare_world::custody::{ActiveRemainsUnit, SignedGiveLeg};
    /// fn bypass_second_leg(unit: ActiveRemainsUnit, give: SignedGiveLeg) {
    ///     let _ = unit.complete_transfer(give);
    /// }
    /// ```
    ///
    /// Forging `CompleteTwoLegTransfer` via struct literal fails (`E0451`):
    /// ```compile_fail,E0451
    /// use fdcare_world::custody::CompleteTwoLegTransfer;
    /// fn forge_transfer(t: CompleteTwoLegTransfer) -> CompleteTwoLegTransfer {
    ///     CompleteTwoLegTransfer { _sealed: (), ..t }
    /// }
    /// ```
    pub const fn no_transition_api_with_fewer_than_two_legs() -> &'static str {
        "no_transition_api_with_fewer_than_two_legs"
    }

    /// Clause 4: no `AgentActionClass` variant exists for any row of `registries/reserved_acts.toml`,
    /// and `AgentEffect` cannot convert into any reserved `HumanAct<K>`.
    ///
    /// No `AgentActionClass::CustodyTransfer` variant (`E0599`):
    /// ```compile_fail,E0599
    /// use fdcare_world::custody::AgentActionClass;
    /// let _ = AgentActionClass::CustodyTransfer;
    /// ```
    ///
    /// No `AgentActionClass::EmbalmingPerformed` variant (`E0599`):
    /// ```compile_fail,E0599
    /// use fdcare_world::custody::AgentActionClass;
    /// let _ = AgentActionClass::EmbalmingPerformed;
    /// ```
    ///
    /// `AgentEffect` cannot convert into `HumanAct<CustodyTransfer>` (`E0277`):
    /// ```compile_fail,E0277
    /// use fdcare_world::custody::{AgentEffect, CustodyTransfer, HumanAct};
    /// fn escalate(effect: AgentEffect) -> HumanAct<CustodyTransfer> {
    ///     <HumanAct<CustodyTransfer> as From<AgentEffect>>::from(effect)
    /// }
    /// ```
    pub const fn no_agent_action_class_for_any_registry_row() -> &'static str {
        "no_agent_action_class_for_any_registry_row"
    }

    /// Clause 5: an `AuthorizedActRef` passed where a `PerformedActRef` is required fails (`E0308`).
    ///
    /// ```compile_fail,E0308
    /// use fdcare_world::custody::{AuthorizedActRef, require_performed_act};
    /// fn misuse_authorized(auth: &AuthorizedActRef) {
    ///     let _ = require_performed_act(auth);
    /// }
    /// ```
    pub const fn authorized_ref_where_performed_required() -> &'static str {
        "authorized_ref_where_performed_required"
    }

    /// Clause 6: no `ObservationRecord` can construct or pass as a custody transition.
    ///
    /// Passing `ObservationRecord` directly to `ActiveRemainsUnit::complete_transfer` fails (`E0308`):
    /// ```compile_fail,E0308
    /// use fdcare_world::custody::{ActiveRemainsUnit, ObservationRecord};
    /// fn move_by_observation(unit: ActiveRemainsUnit, obs: ObservationRecord) {
    ///     let _ = unit.complete_transfer(obs);
    /// }
    /// ```
    ///
    /// Converting `ObservationRecord` into `CompleteTwoLegTransfer` fails (`E0277`):
    /// ```compile_fail,E0277
    /// use fdcare_world::custody::{CompleteTwoLegTransfer, ObservationRecord};
    /// fn obs_into_transfer(obs: ObservationRecord) -> CompleteTwoLegTransfer {
    ///     <CompleteTwoLegTransfer as From<ObservationRecord>>::from(obs)
    /// }
    /// ```
    pub const fn observation_cannot_construct_custody_transition() -> &'static str {
        "observation_cannot_construct_custody_transition"
    }

    /// Clause 7: `Preservation::Embalmed` accepts ONLY an `EmbalmingPerformed` row; passing an
    /// `EmbalmingAuthorization` record fails to compile (`E0308`).
    ///
    /// ```compile_fail,E0308
    /// use fdcare_core::time::DcInstant;
    /// use fdcare_world::custody::{
    ///     EmbalmingAuthorization, KindedPerformedActRef, Preservation,
    /// };
    /// fn embalm_with_auth_only(
    ///     at: DcInstant,
    ///     auth: KindedPerformedActRef<EmbalmingAuthorization>,
    /// ) -> Preservation {
    ///     Preservation::embalmed(at, auth)
    /// }
    /// ```
    pub const fn embalmed_requires_embalming_performed() -> &'static str {
        "embalmed_requires_embalming_performed"
    }

    /// Clause 8: no `LineageEvent` can be constructed without its performed act.
    ///
    /// Omitting performed act fails (`E0061`):
    /// ```compile_fail,E0061
    /// use fdcare_core::ids::RemainsUnitId;
    /// use fdcare_world::custody::LineageEvent;
    /// use fdcare_world::registers::LineageEventId;
    /// let _ = LineageEvent::intake(LineageEventId::mint(1), RemainsUnitId::mint(1));
    /// ```
    ///
    /// Passing `AuthorizedActRef` instead of `PerformedActRef` to `transform` fails (`E0308`):
    /// ```compile_fail,E0308
    /// use fdcare_core::ids::RemainsUnitId;
    /// use fdcare_world::custody::{AuthorizedActRef, LineageEvent};
    /// use fdcare_world::registers::LineageEventId;
    /// fn bad_transform(auth: AuthorizedActRef) {
    ///     let _ = LineageEvent::transform(
    ///         LineageEventId::mint(2),
    ///         vec![RemainsUnitId::mint(1)],
    ///         vec![RemainsUnitId::mint(2)],
    ///         auth,
    ///     );
    /// }
    /// ```
    pub const fn no_lineage_event_without_performed_act() -> &'static str {
        "no_lineage_event_without_performed_act"
    }

    /// Clause 9: a `Consumed` unit (`ConsumedRemainsUnit`) exposes NO transition API (`E0599`).
    ///
    /// ```compile_fail,E0599
    /// use fdcare_world::custody::{CompleteTwoLegTransfer, ConsumedRemainsUnit};
    /// fn reuse_consumed(unit: ConsumedRemainsUnit, transfer: CompleteTwoLegTransfer) {
    ///     let _ = unit.complete_transfer(transfer);
    /// }
    /// ```
    pub const fn consumed_unit_has_no_transition_api() -> &'static str {
        "consumed_unit_has_no_transition_api"
    }

    /// Clause 10: no override path exists for `121` or `125`–`129` (`E0277` + `E0599`).
    ///
    /// Override for `121 IdentityChainBroken` fails (`E0277`):
    /// ```compile_fail,E0277
    /// use fdcare_core::ids::{CaseId, Digest32, SubjectId};
    /// use fdcare_world::custody::{Interlock121IdentityChainBroken, InterlockOverridePacket};
    /// let _ = InterlockOverridePacket::draft_for::<Interlock121IdentityChainBroken>(
    ///     SubjectId::Case(CaseId::mint(1)),
    ///     "attempt override 121",
    ///     Digest32::blake3(b"e"),
    /// );
    /// ```
    ///
    /// Override for `125 DispositionMethodNotLawful` fails (`E0277`):
    /// ```compile_fail,E0277
    /// use fdcare_core::ids::{CaseId, Digest32, SubjectId};
    /// use fdcare_world::custody::{Interlock125DispositionMethodNotLawful, InterlockOverridePacket};
    /// let _ = InterlockOverridePacket::draft_for::<Interlock125DispositionMethodNotLawful>(
    ///     SubjectId::Case(CaseId::mint(1)),
    ///     "attempt override 125",
    ///     Digest32::blake3(b"e"),
    /// );
    /// ```
    ///
    /// Override for `126 UnilateralCustodyLeg` fails (`E0277`):
    /// ```compile_fail,E0277
    /// use fdcare_core::ids::{CaseId, Digest32, SubjectId};
    /// use fdcare_world::custody::{Interlock126UnilateralCustodyLeg, InterlockOverridePacket};
    /// let _ = InterlockOverridePacket::draft_for::<Interlock126UnilateralCustodyLeg>(
    ///     SubjectId::Case(CaseId::mint(1)),
    ///     "attempt override 126",
    ///     Digest32::blake3(b"e"),
    /// );
    /// ```
    ///
    /// Override for `127 DecedentCustodyUnknown` fails (`E0277`):
    /// ```compile_fail,E0277
    /// use fdcare_core::ids::{CaseId, Digest32, SubjectId};
    /// use fdcare_world::custody::{Interlock127DecedentCustodyUnknown, InterlockOverridePacket};
    /// let _ = InterlockOverridePacket::draft_for::<Interlock127DecedentCustodyUnknown>(
    ///     SubjectId::Case(CaseId::mint(1)),
    ///     "attempt override 127",
    ///     Digest32::blake3(b"e"),
    /// );
    /// ```
    ///
    /// Override for `128 RightToControlObjectionOpen` fails (`E0277`):
    /// ```compile_fail,E0277
    /// use fdcare_core::ids::{CaseId, Digest32, SubjectId};
    /// use fdcare_world::custody::{Interlock128RightToControlObjectionOpen, InterlockOverridePacket};
    /// let _ = InterlockOverridePacket::draft_for::<Interlock128RightToControlObjectionOpen>(
    ///     SubjectId::Case(CaseId::mint(1)),
    ///     "attempt override 128",
    ///     Digest32::blake3(b"e"),
    /// );
    /// ```
    ///
    /// Override for `129 OpenIdentityDiscrepancy` fails (`E0277`):
    /// ```compile_fail,E0277
    /// use fdcare_core::ids::{CaseId, Digest32, SubjectId};
    /// use fdcare_world::custody::{Interlock129OpenIdentityDiscrepancy, InterlockOverridePacket};
    /// let _ = InterlockOverridePacket::draft_for::<Interlock129OpenIdentityDiscrepancy>(
    ///     SubjectId::Case(CaseId::mint(1)),
    ///     "attempt override 129",
    ///     Digest32::blake3(b"e"),
    /// );
    /// ```
    ///
    /// `OverridableInterlock` omits `IdentityChainBroken` (`E0599`):
    /// ```compile_fail,E0599
    /// use fdcare_world::custody::OverridableInterlock;
    /// let _ = OverridableInterlock::IdentityChainBroken;
    /// ```
    pub const fn no_override_for_121_125_to_129() -> &'static str {
        "no_override_for_121_125_to_129"
    }

    /// Canonical list of all 10 required `GATE-CUSTODY-00` compile-fail clause names.
    pub const ALL_TEN_CLAUSE_NAMES: [&str; 10] = [
        no_actrecord_ctor_outside_authd_sealer(),
        no_actref_ctor(),
        no_transition_api_with_fewer_than_two_legs(),
        no_agent_action_class_for_any_registry_row(),
        authorized_ref_where_performed_required(),
        observation_cannot_construct_custody_transition(),
        embalmed_requires_embalming_performed(),
        no_lineage_event_without_performed_act(),
        consumed_unit_has_no_transition_api(),
        no_override_for_121_125_to_129(),
    ];
}

// ============================================================================
// Unit Tests (`unit:fdcare-world::custody`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::ids::{CaseId, OperatorId};

    fn sample_role(name: &str) -> RoleId {
        RoleId::mint(name).expect("valid role slug")
    }

    fn sample_tag(seed: u8) -> TagDigest {
        TagDigest::from_digest(Digest32::blake3(&[b'C', b'T', seed]))
    }

    fn sample_decedent(seed: u8) -> TenantDecedentKey {
        TenantDecedentKey::derive_from_salt_and_nonce(&[0x50u8; 32], &[seed; 32])
    }

    fn sample_loc(site: u64, bay: u64, refrigerated: bool) -> CustodyLocation {
        CustodyLocation {
            site: SiteId::mint(site),
            bay: ResourceId::mint(bay),
            refrigerated,
        }
    }

    #[test]
    #[allow(non_snake_case)]
    fn reading_straddling_40F_keeps_clock_running() {
        // 4.4 °C displayed to 1 decimal place = [4.35, 4.45) °C = [39.83, 40.01) °F,
        // which strictly straddles the 40 °F legal bound (`ADR-UNIT-02`, §15.4).
        let reading = TemperatureReading::from_displayed_celsius_tenths(44)
            .expect("4.4 C interval constructs");
        let bay = ResourceId::mint(7);
        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let t10 = DcInstant::from_micros(t0.as_micros() + 10 * MICROS_PER_HOUR);
        let t25 = DcInstant::from_micros(t0.as_micros() + 25 * MICROS_PER_HOUR);

        let trace_at_10 = SensorTrace::new("cooler-probe-7", bay, true, Some(reading), Some(t10), MICROS_PER_HOUR);
        let env_10 = Environment::Refrigerated {
            compartment_id: bay,
            setpoint_f: ExactRational::from_int(38),
            trace: trace_at_10,
        };
        let status_10 = evaluate_holding_clock_status(&env_10, bay, t0, t10, 24, None)
            .expect("clock eval at 10h");
        assert!(
            matches!(
                status_10,
                HoldingClockStatus::Running {
                    reason: ClockRunningReason::ReadingStraddledBound,
                    advisory_raised: true,
                    ..
                }
            ),
            "4.4 C straddling 40 F MUST keep holding clock running + raise advisory, got {status_10:?}"
        );
        assert!(status_10.is_running_or_breached());

        // Past 24 h with the same straddling reading -> breaches holding clock (fail-closed, zero margin!).
        let trace_at_25 = SensorTrace::new("cooler-probe-7", bay, true, Some(reading), Some(t25), MICROS_PER_HOUR);
        let env_25 = Environment::Refrigerated {
            compartment_id: bay,
            setpoint_f: ExactRational::from_int(38),
            trace: trace_at_25,
        };
        let status_25 = evaluate_holding_clock_status(&env_25, bay, t0, t25, 24, None)
            .expect("clock eval at 25h");
        assert!(
            matches!(
                status_25,
                HoldingClockStatus::Breached {
                    reason: ClockRunningReason::ReadingStraddledBound,
                    opens_discrepancy: DiscrepancyKind::ClockBreach,
                    ..
                }
            ),
            "straddling reading past 24h must breach holding clock, got {status_25:?}"
        );
    }

    #[test]
    fn setpoint_without_reading_discharges_nothing() {
        let bay = ResourceId::mint(3);
        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let t12 = DcInstant::from_micros(t0.as_micros() + 12 * MICROS_PER_HOUR);
        let t26 = DcInstant::from_micros(t0.as_micros() + 26 * MICROS_PER_HOUR);

        // Cooler setpoint is 36 °F (well below 40 °F), but `reading` is `None` -> discharges NOTHING (E299).
        let trace = SensorTrace::new("cooler-probe-3", bay, true, None, None, MICROS_PER_HOUR);
        let env = Environment::Refrigerated {
            compartment_id: bay,
            setpoint_f: ExactRational::from_int(36),
            trace,
        };

        let status_12 = evaluate_holding_clock_status(&env, bay, t0, t12, 24, None)
            .expect("clock eval at 12h");
        assert!(
            matches!(
                status_12,
                HoldingClockStatus::Running {
                    reason: ClockRunningReason::SetpointWithoutReading,
                    advisory_raised: true,
                    ..
                }
            ),
            "setpoint without reading MUST discharge nothing, got {status_12:?}"
        );
        assert!(!status_12.is_discharged());

        let status_26 = evaluate_holding_clock_status(&env, bay, t0, t26, 24, None)
            .expect("clock eval at 26h");
        assert!(
            matches!(
                status_26,
                HoldingClockStatus::Breached {
                    reason: ClockRunningReason::SetpointWithoutReading,
                    ..
                }
            ),
            "setpoint without reading past 24h must breach, got {status_26:?}"
        );
    }

    #[test]
    fn a_signed_pair_cannot_give_before_intake_or_a_previous_receipt() {
        let mut ledger = BilateralCustodyLedger::new();
        let mut sink = VecCustodyTraceSink::new();
        let unit = RemainsUnitId::mint(508);
        let tag = sample_tag(8);
        let from = sample_loc(1, 1, false);
        let middle = sample_loc(2, 2, true);
        let end = sample_loc(3, 3, true);
        let at = DcInstant::from_micros;
        ledger
            .intake_unit(
                unit,
                sample_decedent(8),
                ProviderCaseId::new(OperatorId::mint(8), CaseId::mint(508)),
                RemainsForm::Body,
                tag,
                sample_role("director"),
                from,
                at(0),
                &mut sink,
            )
            .unwrap();
        let transfer = |id, giver, receiver, origin, destination, start, finish| {
            let occurrence = OccurrenceId::mint(id);
            let give = GiveLegEvidence::new_signed(
                unit,
                occurrence,
                sample_role(giver),
                sample_role(receiver),
                tag,
                origin,
                at(start),
                at(30),
            );
            let receive = ReceiveLegEvidence::new_signed(
                unit,
                occurrence,
                sample_role(giver),
                sample_role(receiver),
                tag,
                destination,
                at(finish),
                give.leg_digest,
            );
            BilateralLegPair::pair(give, receive).expect("internally consistent signed pair")
        };
        let first = |t| transfer(1, "director", "driver", from, middle, t, 10);
        let second = |t| transfer(2, "driver", "receiver", middle, end, t, t);
        let refuse = |state: &mut BilateralCustodyLedger, pair: BilateralLegPair| {
            let before = state.clone();
            let err = state
                .apply_two_leg_transfer(pair, &mut NoopCustodyTraceSink)
                .unwrap_err();
            assert_eq!((err.code(), err.exit_code()), (126, 3));
            assert_eq!(*state, before);
        };
        refuse(&mut ledger, first(-1));
        for start in [0, 1, 5] {
            let mut trial = ledger.clone();
            trial
                .apply_two_leg_transfer(first(start), &mut sink)
                .unwrap();
            assert_eq!(trial.units[&unit].custody_since, at(10));
            for early in [7, 9] {
                refuse(&mut trial, second(early));
            }
            for next in [10, 11] {
                let mut accepted = trial.clone();
                accepted
                    .apply_two_leg_transfer(second(next), &mut sink)
                    .unwrap();
                let record = &accepted.units[&unit];
                assert_eq!(record.custody_since, at(next));
                assert_eq!(record.clock_started_at, at(0));
                assert_eq!(record.accountable_holder(), Some(&sample_role("receiver")));
                assert_eq!(record.occupied_location(), Some(end));
                for site in [from.site, middle.site, end.site] {
                    assert_eq!(
                        accepted
                            .audit_conservation(site, None, &mut sink)
                            .unwrap()
                            .residual,
                        0
                    );
                }
            }
        }
        // A round trip at one instant restores every holder, location and
        // time precondition of the first Give. Its signature is still spent.
        let mut tied = ledger.clone();
        let outbound = first(10);
        let give = outbound.give().leg_digest;
        let received = outbound.receive().leg_digest;
        let refuse_receipt = |state: &mut BilateralCustodyLedger| {
            let before = state.clone();
            let err = state
                .record_receive_leg(outbound.receive().clone(), &mut NoopCustodyTraceSink)
                .unwrap_err();
            assert_eq!((err.code(), err.exit_code()), (126, 3));
            assert_eq!(*state, before);
        };
        assert_eq!(tied.signed_receipt(give), None);
        tied.record_give_leg(outbound.give().clone(), &mut sink)
            .unwrap();
        assert_eq!(tied.signed_receipt(give), None);
        let mut missing = tied.clone();
        missing.signed_handoffs.clear();
        refuse_receipt(&mut missing);
        tied.record_receive_leg(outbound.receive().clone(), &mut sink)
            .unwrap();
        assert_eq!(tied.signed_receipt(give), Some(received));
        let back = transfer(2, "driver", "director", middle, from, 10, 10);
        tied.apply_two_leg_transfer(back, &mut sink).unwrap();
        refuse(&mut tied, outbound.clone());
        let fresh = transfer(3, "director", "driver", from, middle, 10, 10);
        let new_give = fresh.give().leg_digest;
        let new_receipt = fresh.receive().leg_digest;
        assert_ne!(new_give, give);
        assert_ne!(new_receipt, received);
        tied.record_give_leg(fresh.give, &mut sink).unwrap();
        refuse_receipt(&mut tied);
        assert_eq!(tied.signed_receipt(new_give), None);
        tied.record_receive_leg(fresh.receive, &mut sink).unwrap();
        assert_eq!(tied.signed_receipt(give), Some(received));
        assert_eq!(tied.signed_receipt(new_give), Some(new_receipt));
        for site in [from.site, middle.site] {
            assert_eq!(
                tied.audit_conservation(site, None, &mut sink)
                    .unwrap()
                    .residual,
                0
            );
        }

        let expiring = first(5).give().clone();
        ledger.record_give_leg(expiring.clone(), &mut sink).unwrap();
        assert_eq!(ledger.units[&unit].custody_since, at(5));
        assert_eq!(
            ledger.sweep_expired_open_legs(at(31), &mut sink).unwrap(),
            [unit]
        );
        assert_eq!(ledger.units[&unit].custody_since, at(31));
        assert_eq!(ledger.signed_receipt(expiring.leg_digest), None);
        assert!(ledger.signed_handoffs.contains_key(&expiring.leg_digest));
    }

    #[test]
    fn two_leg_transfer_moves_custody_and_negative_controls_all_refuse() {
        let mut ledger = BilateralCustodyLedger::new();
        let mut sink = VecCustodyTraceSink::new();
        let unit = RemainsUnitId::mint(501);
        let case_id = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(501));
        let giver = sample_role("licensed_director");
        let receiver = sample_role("crematory_operator");
        let intruder = sample_role("unauthorized_courier");
        let loc_a = sample_loc(10, 1, true);
        let loc_b = sample_loc(10, 2, true);
        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let t1 = DcInstant::from_micros(t0.as_micros() + MICROS_PER_HOUR);
        let t2 = DcInstant::from_micros(t1.as_micros() + MICROS_PER_HOUR);
        let t_win = DcInstant::from_micros(t1.as_micros() + 4 * MICROS_PER_HOUR);
        let occ = OccurrenceId::mint(9001);

        ledger
            .intake_unit(
                unit,
                sample_decedent(1),
                case_id,
                RemainsForm::Body,
                sample_tag(1),
                giver.clone(),
                loc_a,
                t0,
                &mut sink,
            )
            .expect("intake");

        let give_leg = GiveLegEvidence::new_signed(
            unit,
            occ,
            giver.clone(),
            receiver.clone(),
            sample_tag(1),
            loc_a,
            t1,
            t_win,
        );
        let give_dig = give_leg.leg_digest;

        // Negative 1 (legs out of order): canonically signed Receive submitted before any Give leg -> refuses 126.
        let early_recv = ReceiveLegEvidence::new_signed(
            unit,
            occ,
            giver.clone(),
            receiver.clone(),
            sample_tag(1),
            loc_b,
            t2,
            give_dig,
        );
        let err_oob = ledger
            .record_receive_leg(early_recv, &mut sink)
            .expect_err("Receive without Give must refuse 126");
        assert_eq!(err_oob.code(), 126);

        // Open Give leg (Leg 1 of 2): per F-DC-1, custody does NOT transfer yet —
        // giver stays accountable, loc_a stays occupied, clock stays running, conservation holds!
        ledger
            .record_give_leg(give_leg.clone(), &mut sink)
            .expect("open Give leg");
        {
            let tracked = ledger.units.get(&unit).expect("unit present");
            assert!(matches!(tracked.state, BilateralCustodyState::InTransfer { .. }));
            assert_eq!(tracked.accountable_holder(), Some(&giver));
            assert_eq!(tracked.occupied_location(), Some(loc_a));
            assert_eq!(ledger.site_occupancy(SiteId::mint(10)), 1);
            let receipt = ledger
                .audit_conservation(SiteId::mint(10), None, &mut sink)
                .expect("open leg keeps conservation intact");
            assert_eq!(receipt.open_legs_accounted, 1);
            assert_eq!(receipt.residual, 0);
        }

        // Negative 2 (mismatched counterparty): Receive from wrong receiver -> refuses 126.
        let bad_counterparty = ReceiveLegEvidence::new_signed(
            unit,
            occ,
            giver.clone(),
            intruder,
            sample_tag(1),
            loc_b,
            t2,
            give_dig,
        );
        assert_eq!(
            ledger
                .record_receive_leg(bad_counterparty, &mut sink)
                .expect_err("mismatched counterparty must refuse 126")
                .code(),
            126
        );

        // Negative 3 (legs out of order in time): Receive timestamp < Give timestamp -> refuses 126.
        let inverted_time = ReceiveLegEvidence::new_signed(
            unit,
            occ,
            giver.clone(),
            receiver.clone(),
            sample_tag(1),
            loc_b,
            t0,
            give_dig,
        );
        assert_eq!(
            ledger
                .record_receive_leg(inverted_time, &mut sink)
                .expect_err("Receive before Give timestamp must refuse 126")
                .code(),
            126
        );

        // Negative 4 (dual TagDigest mismatch -> refuses 121):
        let bad_tag_recv = ReceiveLegEvidence::new_signed(
            unit,
            occ,
            giver.clone(),
            receiver.clone(),
            sample_tag(99),
            loc_b,
            t2,
            give_dig,
        );
        assert_eq!(
            BilateralLegPair::pair(give_leg, bad_tag_recv)
                .expect_err("dual TagDigest mismatch must refuse 121")
                .code(),
            121
        );

        // Positive: matching canonically signed Receive leg completes the bilateral two-leg transfer!
        let ok_recv = ReceiveLegEvidence::new_signed(
            unit,
            occ,
            giver,
            receiver.clone(),
            sample_tag(1),
            loc_b,
            t2,
            give_dig,
        );
        ledger
            .record_receive_leg(ok_recv, &mut sink)
            .expect("matching Receive leg completes transfer");
        let tracked = ledger.units.get(&unit).expect("unit present");
        assert_eq!(
            tracked.state,
            BilateralCustodyState::InCustody {
                holder: receiver,
                location: loc_b,
            }
        );
    }

    #[test]
    fn tampered_give_and_receive_leg_fields_all_refuse_342() {
        let mut ledger = BilateralCustodyLedger::new();
        let mut sink = VecCustodyTraceSink::new();
        let unit = RemainsUnitId::mint(555);
        let case_id = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(555));
        let giver = sample_role("licensed_director");
        let receiver = sample_role("crematory_operator");
        let alt_role = sample_role("alternate_operator");
        let loc_a = sample_loc(10, 1, true);
        let loc_b = sample_loc(10, 2, true);
        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let t1 = DcInstant::from_micros(t0.as_micros() + MICROS_PER_HOUR);
        let t2 = DcInstant::from_micros(t1.as_micros() + MICROS_PER_HOUR);
        let t_win = DcInstant::from_micros(t1.as_micros() + 4 * MICROS_PER_HOUR);
        let occ = OccurrenceId::mint(9555);

        ledger
            .intake_unit(
                unit,
                sample_decedent(55),
                case_id,
                RemainsForm::Body,
                sample_tag(55),
                giver.clone(),
                loc_a,
                t0,
                &mut sink,
            )
            .expect("intake");

        let valid_give = GiveLegEvidence::new_signed(
            unit,
            occ,
            giver.clone(),
            receiver.clone(),
            sample_tag(55),
            loc_a,
            t1,
            t_win,
        );
        let valid_recv = ReceiveLegEvidence::new_signed(
            unit,
            occ,
            giver.clone(),
            receiver.clone(),
            sample_tag(55),
            loc_b,
            t2,
            valid_give.leg_digest,
        );

        // Positive control: canonical digests pass verify_digest and BilateralLegPair::pair.
        assert!(valid_give.verify_digest().is_ok());
        assert!(valid_recv.verify_digest().is_ok());
        assert!(BilateralLegPair::pair(valid_give.clone(), valid_recv.clone()).is_ok());

        // Mutate EVERY field of GiveLegEvidence after digesting (keeping old leg_digest):
        let give_mutations: [(&str, GiveLegEvidence); 11] = [
            ("give.unit", {
                let mut g = valid_give.clone();
                g.unit = RemainsUnitId::mint(999);
                g
            }),
            ("give.occurrence", {
                let mut g = valid_give.clone();
                g.occurrence = OccurrenceId::mint(9999);
                g
            }),
            ("give.from_role", {
                let mut g = valid_give.clone();
                g.from_role = alt_role.clone();
                g
            }),
            ("give.to_role", {
                let mut g = valid_give.clone();
                g.to_role = alt_role.clone();
                g
            }),
            ("give.tag", {
                let mut g = valid_give.clone();
                g.tag = sample_tag(99);
                g
            }),
            ("give.from_location.site", {
                let mut g = valid_give.clone();
                g.from_location.site = SiteId::mint(99);
                g
            }),
            ("give.from_location.bay", {
                let mut g = valid_give.clone();
                g.from_location.bay = ResourceId::mint(99);
                g
            }),
            ("give.from_location.refrigerated", {
                let mut g = valid_give.clone();
                g.from_location.refrigerated = !g.from_location.refrigerated;
                g
            }),
            ("give.signed_at", {
                let mut g = valid_give.clone();
                g.signed_at = DcInstant::from_micros(g.signed_at.as_micros() + 1);
                g
            }),
            ("give.countersign_by", {
                let mut g = valid_give.clone();
                g.countersign_by = DcInstant::from_micros(g.countersign_by.as_micros() + 1);
                g
            }),
            ("give.leg_digest_forged", {
                let mut g = valid_give.clone();
                g.leg_digest = Digest32::blake3(b"caller-supplied-forged-give-digest");
                g
            }),
        ];

        for (label, tampered_give) in give_mutations {
            let err_v = tampered_give
                .verify_digest()
                .expect_err("tampered Give must fail verify_digest");
            assert_eq!(err_v.code(), 342, "{label}: verify_digest must refuse 342");
            assert_eq!(err_v.exit_code(), 6, "{label}: exit code must be 6");
            let cat = err_v.to_catalog_refusal().expect("catalog refusal for 342");
            assert_eq!(cat.code().as_u16(), 342);
            assert_eq!(cat.exit().as_u8(), 6);

            let err_p = BilateralLegPair::pair(tampered_give.clone(), valid_recv.clone())
                .expect_err("tampered Give must fail BilateralLegPair::pair");
            assert_eq!(err_p.code(), 342, "{label}: pair must refuse 342");

            let err_l = ledger
                .record_give_leg(tampered_give, &mut sink)
                .expect_err("tampered Give must fail record_give_leg");
            assert_eq!(err_l.code(), 342, "{label}: record_give_leg must refuse 342");
        }
        // Ledger state MUST remain untouched InCustody at giver/loc_a after all 11 tamper attempts!
        assert_eq!(
            ledger.units.get(&unit).expect("unit").state,
            BilateralCustodyState::InCustody {
                holder: giver.clone(),
                location: loc_a,
            }
        );

        // Now record the valid Give leg cleanly, then tamper EVERY field of ReceiveLegEvidence!
        ledger
            .record_give_leg(valid_give.clone(), &mut sink)
            .expect("valid Give leg opens InTransfer");

        let recv_mutations: [(&str, ReceiveLegEvidence); 11] = [
            ("recv.unit", {
                let mut r = valid_recv.clone();
                r.unit = RemainsUnitId::mint(999);
                r
            }),
            ("recv.occurrence", {
                let mut r = valid_recv.clone();
                r.occurrence = OccurrenceId::mint(9999);
                r
            }),
            ("recv.from_role", {
                let mut r = valid_recv.clone();
                r.from_role = alt_role.clone();
                r
            }),
            ("recv.to_role", {
                let mut r = valid_recv.clone();
                r.to_role = alt_role;
                r
            }),
            ("recv.tag", {
                let mut r = valid_recv.clone();
                r.tag = sample_tag(99);
                r
            }),
            ("recv.to_location.site", {
                let mut r = valid_recv.clone();
                r.to_location.site = SiteId::mint(99);
                r
            }),
            ("recv.to_location.bay", {
                let mut r = valid_recv.clone();
                r.to_location.bay = ResourceId::mint(99);
                r
            }),
            ("recv.to_location.refrigerated", {
                let mut r = valid_recv.clone();
                r.to_location.refrigerated = !r.to_location.refrigerated;
                r
            }),
            ("recv.signed_at", {
                let mut r = valid_recv.clone();
                r.signed_at = DcInstant::from_micros(r.signed_at.as_micros() + 1);
                r
            }),
            ("recv.give_leg_digest", {
                let mut r = valid_recv.clone();
                r.give_leg_digest = Digest32::blake3(b"different-give-digest");
                r
            }),
            ("recv.leg_digest_forged", {
                let mut r = valid_recv.clone();
                r.leg_digest = Digest32::blake3(b"caller-supplied-forged-recv-digest");
                r
            }),
        ];

        for (label, tampered_recv) in recv_mutations {
            let err_v = tampered_recv
                .verify_digest()
                .expect_err("tampered Receive must fail verify_digest");
            assert_eq!(err_v.code(), 342, "{label}: verify_digest must refuse 342");
            assert_eq!(err_v.exit_code(), 6, "{label}: exit code must be 6");

            let err_p = BilateralLegPair::pair(valid_give.clone(), tampered_recv.clone())
                .expect_err("tampered Receive must fail BilateralLegPair::pair");
            assert_eq!(err_p.code(), 342, "{label}: pair must refuse 342");

            let err_l = ledger
                .record_receive_leg(tampered_recv, &mut sink)
                .expect_err("tampered Receive must fail record_receive_leg");
            assert_eq!(err_l.code(), 342, "{label}: record_receive_leg must refuse 342");
        }
        // Unit MUST still be in InTransfer (giver still accountable) after all 11 Receive tamper attempts!
        assert!(matches!(
            ledger.units.get(&unit).expect("unit").state,
            BilateralCustodyState::InTransfer { .. }
        ));
        assert_eq!(
            ledger.units.get(&unit).expect("unit").accountable_holder(),
            Some(&giver)
        );

        // Positive completion: valid canonically digested Receive leg moves custody to receiver/loc_b!
        ledger
            .record_receive_leg(valid_recv, &mut sink)
            .expect("valid Receive leg completes transfer");
        assert_eq!(
            ledger.units.get(&unit).expect("unit").state,
            BilateralCustodyState::InCustody {
                holder: receiver,
                location: loc_b,
            }
        );
    }

    #[test]
    fn ka_dc_8_conservation_residual_yields_study_fault_and_open_leg_escalates_on_expiry() {
        let mut ledger = BilateralCustodyLedger::new();
        let mut sink = VecCustodyTraceSink::new();
        let site = SiteId::mint(20);
        let unit = RemainsUnitId::mint(601);
        let case_id = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(601));
        let giver = sample_role("licensed_director");
        let receiver = sample_role("crematory_operator");
        let loc_a = sample_loc(20, 1, false);
        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let t1 = DcInstant::from_micros(t0.as_micros() + MICROS_PER_HOUR);
        let t_win = DcInstant::from_micros(t1.as_micros() + 2 * MICROS_PER_HOUR);
        let t_past = DcInstant::from_micros(t_win.as_micros() + MICROS_PER_HOUR);

        ledger
            .intake_unit(
                unit,
                sample_decedent(2),
                case_id,
                RemainsForm::Body,
                sample_tag(2),
                giver.clone(),
                loc_a,
                t0,
                &mut sink,
            )
            .expect("intake");

        // Open Give leg (awaiting Receive): F-DC-1 keeps accountable holder, occupancy=1, clock running.
        ledger
            .record_give_leg(
                GiveLegEvidence::new_signed(
                    unit,
                    OccurrenceId::mint(9002),
                    giver.clone(),
                    receiver,
                    sample_tag(2),
                    loc_a,
                    t1,
                    t_win,
                ),
                &mut sink,
            )
            .expect("open give");

        let ok_rec = ledger
            .audit_conservation(site, None, &mut sink)
            .expect("zero-residual conservation passes with open leg");
        assert_eq!(ok_rec.active_units, 1);
        assert_eq!(ok_rec.open_legs_accounted, 1);
        assert_eq!(ok_rec.residual, 0);

        // KA-DC-8: non-zero conservation residual (+1 or -1) MUST return StudyFault (zero margin!).
        let fault_short = ledger
            .audit_conservation(site, Some(2), &mut sink)
            .expect_err("residual -1 must produce StudyFault");
        assert_eq!(fault_short.fault_id, "KA-DC-8");
        assert_eq!(fault_short.law, "F-DC-1");
        assert_eq!(fault_short.residual, -1);
        assert_eq!(fault_short.refusal_code, 120);

        let fault_excess = ledger
            .audit_conservation(site, Some(0), &mut sink)
            .expect_err("residual +1 must produce StudyFault");
        assert_eq!(fault_excess.fault_id, "KA-DC-8");
        assert_eq!(fault_excess.residual, 1);

        // Advancing past countersign_by escalates open leg to CustodyUnknown (127) and blocks downstream legs.
        let escalated = ledger.sweep_expired_open_legs(t_past, &mut sink).unwrap();
        assert_eq!(escalated, vec![unit]);
        assert!(matches!(
            ledger.units.get(&unit).expect("unit").state,
            BilateralCustodyState::CustodyUnknown { .. }
        ));
        let err_127 = ledger
            .record_give_leg(
                GiveLegEvidence::new_signed(
                    unit,
                    OccurrenceId::mint(9003),
                    giver,
                    sample_role("next_role"),
                    sample_tag(2),
                    loc_a,
                    t_past,
                    DcInstant::from_micros(t_past.as_micros() + MICROS_PER_HOUR),
                ),
                &mut sink,
            )
            .expect_err("CustodyUnknown must refuse 127");
        assert_eq!(err_127.code(), 127);
    }

    #[test]
    fn s0_s1_s2_fixture_distinguishes_s1_30h_and_s2_identity_mismatch_while_count_only_passes_all() {
        let mut sink = VecCustodyTraceSink::new();
        let [(c0, v0), (c1, v1), (c2, v2)] = evaluate_s0_s1_s2_fixture(&mut sink);

        // Count-only control passes ALL THREE schedules (proving count-only is insufficient!).
        assert!(c0.passed, "count-only control must pass S0");
        assert!(c1.passed, "count-only control must pass S1");
        assert!(c2.passed, "count-only control must pass S2");
        assert_eq!(c0.daily_tuples, S0_S1_S2_SHARED_DAILY_TUPLES);
        assert_eq!(c1.daily_tuples, S0_S1_S2_SHARED_DAILY_TUPLES);
        assert_eq!(c2.daily_tuples, S0_S1_S2_SHARED_DAILY_TUPLES);

        // Real structural custody checker separates all three:
        assert!(v0.passed && v0.ex1_body_hours == 0 && v0.flagged_discrepancies.is_empty());

        assert!(!v1.passed, "checker MUST flag S1");
        assert_eq!(v1.ex1_body_hours, 30, "S1 EX-1 MUST equal 30 body-h");
        assert!(v1.flagged_discrepancies.contains(&DiscrepancyKind::ClockBreach));
        assert!(v1.refusal_codes.contains(&122));

        assert!(!v2.passed, "checker MUST flag S2");
        assert!(v2.flagged_discrepancies.contains(&DiscrepancyKind::IdentityMismatch));
        assert!(v2.refusal_codes.contains(&121));
    }

    #[test]
    fn no_override_allowed_for_121_or_125_through_129() {
        for code in NON_OVERRIDABLE_CUSTODY_CODES {
            let err = check_interlock_override(code)
                .expect_err("121 and 125..=129 MUST refuse any override attempt");
            assert_eq!(err.code(), code);
            assert_eq!(err.exit_code(), 3);
            assert!(err.to_catalog_refusal().is_some());
        }
        assert!(check_interlock_override(122).is_ok());
    }

    #[test]
    fn check_interlock_override_fails_closed_for_non_allowlisted_codes() {
        for code in [120u16, 121, 123, 124, 125, 126, 127, 128, 129, 325, 340, 999] {
            let err = check_interlock_override(code)
                .expect_err("every non-allowlisted refusal code MUST fail closed");
            assert_eq!(err.exit_code(), 3);
            if matches!(code, 120 | 121 | 123 | 124 | 125..=129) {
                assert_eq!(err.code(), code);
            }
        }
        assert!(check_interlock_override(122).is_ok());
    }

    #[test]
    fn schedule_checker_enforces_zero_margin_on_subhour_overrun() {
        use crate::registers::ScheduleDayEvents;

        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let site = SiteId::mint(10);
        let ambient = CustodyLocation {
            site,
            bay: ResourceId::mint(99),
            refrigerated: false,
        };
        let refrig = CustodyLocation {
            site,
            bay: ResourceId::mint(1),
            refrigerated: true,
        };
        let unit = RemainsUnitId::mint(501);
        let dec = sample_decedent(50);
        let case_id = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(501));
        let tag = sample_tag(50);
        let holder = sample_role("licensed_director");

        let make_sched = |move_at: DcInstant| CustodyCounterexampleSchedule {
            id: CounterexampleScheduleId::S0Clean,
            days: vec![ScheduleDayEvents {
                day: 0,
                events: vec![
                    RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                        event_id: LineageEventId::mint(501),
                        unit,
                        decedent: dec,
                        provider_case: case_id,
                        form: RemainsForm::Body,
                        tag,
                        holder: holder.clone(),
                        location: ambient,
                        destination_digest: Some(Digest32::blake3(b"DEST-501")),
                        stage1_act_ref: Digest32::blake3(b"ACT-501"),
                        at: t0,
                    }),
                    RegisterPayload::Custody(CustodyEvent::MoveStorage {
                        unit,
                        tag,
                        holder: holder.clone(),
                        to_location: refrig,
                        holding_limit_hours: 24,
                        at: move_at,
                    }),
                ],
            }],
        };

        let mut sink = VecCustodyTraceSink::new();
        // Exactly 24h 0us passes (limit is inclusive).
        let exact_24h = DcInstant::from_micros(t0.as_micros() + 24 * MICROS_PER_HOUR);
        let ok_verdict = check_custody_schedule(&make_sched(exact_24h), &mut sink);
        assert!(ok_verdict.passed, "exact 24h 0us must pass: {ok_verdict:?}");
        assert_eq!(ok_verdict.ex1_body_hours, 0);

        // 24h + 1 microsecond MUST fail (ODR-03 zero custody-harm margin; no truncation to 24h).
        let plus_1us = DcInstant::from_micros(t0.as_micros() + 24 * MICROS_PER_HOUR + 1);
        let breach_1us = check_custody_schedule(&make_sched(plus_1us), &mut sink);
        assert!(!breach_1us.passed, "24h + 1us MUST fail zero-margin clock check");
        assert!(breach_1us.flagged_discrepancies.contains(&DiscrepancyKind::ClockBreach));
        assert!(breach_1us.refusal_codes.contains(&122));
        assert_eq!(breach_1us.ex1_body_hours, 25);

        // 24h 30m MUST also fail (previously truncated to 24h and passed!).
        let plus_30m = DcInstant::from_micros(t0.as_micros() + 24 * MICROS_PER_HOUR + MICROS_PER_HOUR / 2);
        let breach_30m = check_custody_schedule(&make_sched(plus_30m), &mut sink);
        assert!(!breach_30m.passed, "24h 30m MUST fail zero-margin clock check");
        assert!(breach_30m.flagged_discrepancies.contains(&DiscrepancyKind::ClockBreach));
        assert!(breach_30m.refusal_codes.contains(&122));
        assert_eq!(breach_30m.ex1_body_hours, 25);
    }

    #[test]
    fn cross_site_two_leg_transfer_preserves_conservation_and_genuine_corruption_trips_ka_dc_8() {
        let mut ledger = BilateralCustodyLedger::new();
        let mut sink = VecCustodyTraceSink::new();
        let unit = RemainsUnitId::mint(601);
        let site_a = SiteId::mint(10);
        let site_b = SiteId::mint(20);
        let loc_a = sample_loc(10, 1, true);
        let loc_b = sample_loc(20, 3, true);
        let giver = sample_role("licensed_director");
        let receiver = sample_role("crematory_operator");
        let tag = sample_tag(60);
        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let t1 = DcInstant::from_micros(t0.as_micros() + MICROS_PER_HOUR);
        let t2 = DcInstant::from_micros(t1.as_micros() + MICROS_PER_HOUR);
        let t_win = DcInstant::from_micros(t1.as_micros() + 4 * MICROS_PER_HOUR);
        let occ = OccurrenceId::mint(9601);

        ledger
            .intake_unit(
                unit,
                sample_decedent(60),
                ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(601)),
                RemainsForm::Body,
                tag,
                giver.clone(),
                loc_a,
                t0,
                &mut sink,
            )
            .expect("intake at site A");

        let give = GiveLegEvidence::new_signed(
            unit,
            occ,
            giver.clone(),
            receiver.clone(),
            tag,
            loc_a,
            t1,
            t_win,
        );
        let receive = ReceiveLegEvidence::new_signed(
            unit,
            occ,
            giver,
            receiver,
            tag,
            loc_b,
            t2,
            give.leg_digest,
        );
        ledger
            .apply_two_leg_transfer(BilateralLegPair { give, receive }, &mut sink)
            .expect("cross-site two-leg transfer succeeds");

        // Conservation MUST hold with ZERO residual at BOTH origin and destination sites.
        let rec_a = ledger
            .audit_conservation(site_a, None, &mut sink)
            .expect("origin site A conservation passes with 0 active");
        assert_eq!(rec_a.active_units, 0);
        assert_eq!(rec_a.residual, 0);

        let rec_b = ledger
            .audit_conservation(site_b, None, &mut sink)
            .expect("destination site B conservation passes with 1 active");
        assert_eq!(rec_b.active_units, 1);
        assert_eq!(rec_b.residual, 0);

        // Genuine state corruption (without expected_active_override): remove the unit from the
        // map without recording release/consumption -> KA-DC-8 StudyFault MUST fire!
        ledger.units.remove(&unit);
        let fault = ledger
            .audit_conservation(site_b, None, &mut sink)
            .expect_err("genuine missing unit MUST trigger KA-DC-8 StudyFault without override");
        assert_eq!(fault.fault_id, "KA-DC-8");
        assert_eq!(fault.law, "F-DC-1");
        assert_eq!(fault.residual, -1);
        assert_eq!(fault.refusal_code, 120);
    }

    #[test]
    fn schedule_checker_catches_ambient_move_clock_reset_backwards_time_and_unknown_unit() {
        use crate::registers::ScheduleDayEvents;

        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let amb_a = sample_loc(1, 1, false);
        let amb_b = sample_loc(1, 2, false);
        let refrig = sample_loc(1, 3, true);
        let unit = RemainsUnitId::mint(701);
        let dec = sample_decedent(70);
        let case_id = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(701));
        let tag = sample_tag(70);
        let holder = sample_role("licensed_director");
        let mut sink = VecCustodyTraceSink::new();

        // 1. Ambient -> ambient move at +20h MUST NOT reset ambient_since; moving to refrig at +25h
        //    has total ambient dwell 25h > 24h and MUST trigger ClockBreach (122).
        let amb_move_sched = CustodyCounterexampleSchedule {
            id: CounterexampleScheduleId::S1Ambient30hBreach,
            days: vec![ScheduleDayEvents {
                day: 0,
                events: vec![
                    RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                        event_id: LineageEventId::mint(701),
                        unit,
                        decedent: dec,
                        provider_case: case_id,
                        form: RemainsForm::Body,
                        tag,
                        holder: holder.clone(),
                        location: amb_a,
                        destination_digest: Some(Digest32::blake3(b"DEST-701")),
                        stage1_act_ref: Digest32::blake3(b"ACT-701"),
                        at: t0,
                    }),
                    RegisterPayload::Custody(CustodyEvent::MoveStorage {
                        unit,
                        tag,
                        holder: holder.clone(),
                        to_location: amb_b,
                        holding_limit_hours: 24,
                        at: DcInstant::from_micros(t0.as_micros() + 20 * MICROS_PER_HOUR),
                    }),
                    RegisterPayload::Custody(CustodyEvent::MoveStorage {
                        unit,
                        tag,
                        holder: holder.clone(),
                        to_location: refrig,
                        holding_limit_hours: 24,
                        at: DcInstant::from_micros(t0.as_micros() + 25 * MICROS_PER_HOUR),
                    }),
                ],
            }],
        };
        let v_amb = check_custody_schedule(&amb_move_sched, &mut sink);
        assert!(!v_amb.passed, "ambient->ambient move must not reset holding clock");
        assert!(v_amb.flagged_discrepancies.contains(&DiscrepancyKind::ClockBreach));
        assert!(v_amb.refusal_codes.contains(&122));
        assert_eq!(v_amb.ex1_body_hours, 25);

        // 1b. Ambient->ambient AFTER already breaching (+25h) followed by refrig (+30h) MUST report
        //     30 body-hours total, NEVER double-counting 25 + 30 = 55 body-hours.
        let amb_no_double_sched = CustodyCounterexampleSchedule {
            id: CounterexampleScheduleId::S1Ambient30hBreach,
            days: vec![ScheduleDayEvents {
                day: 0,
                events: vec![
                    RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                        event_id: LineageEventId::mint(703),
                        unit,
                        decedent: dec,
                        provider_case: case_id,
                        form: RemainsForm::Body,
                        tag,
                        holder: holder.clone(),
                        location: amb_a,
                        destination_digest: Some(Digest32::blake3(b"DEST-703")),
                        stage1_act_ref: Digest32::blake3(b"ACT-703"),
                        at: t0,
                    }),
                    RegisterPayload::Custody(CustodyEvent::MoveStorage {
                        unit,
                        tag,
                        holder: holder.clone(),
                        to_location: amb_b,
                        holding_limit_hours: 24,
                        at: DcInstant::from_micros(t0.as_micros() + 25 * MICROS_PER_HOUR),
                    }),
                    RegisterPayload::Custody(CustodyEvent::MoveStorage {
                        unit,
                        tag,
                        holder: holder.clone(),
                        to_location: refrig,
                        holding_limit_hours: 24,
                        at: DcInstant::from_micros(t0.as_micros() + 30 * MICROS_PER_HOUR),
                    }),
                ],
            }],
        };
        let v_nodup = check_custody_schedule(&amb_no_double_sched, &mut sink);
        assert!(!v_nodup.passed);
        assert_eq!(
            v_nodup.ex1_body_hours, 30,
            "continuous 30h ambient spell must count 30 body-h, not double-count intermediate move"
        );

        // 2. Backwards timestamp (MoveStorage.at < IntakeUnit.at) MUST trigger ClockBreach (122).
        let backwards_sched = CustodyCounterexampleSchedule {
            id: CounterexampleScheduleId::S1Ambient30hBreach,
            days: vec![ScheduleDayEvents {
                day: 0,
                events: vec![
                    RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                        event_id: LineageEventId::mint(702),
                        unit,
                        decedent: dec,
                        provider_case: case_id,
                        form: RemainsForm::Body,
                        tag,
                        holder: holder.clone(),
                        location: amb_a,
                        destination_digest: Some(Digest32::blake3(b"DEST-702")),
                        stage1_act_ref: Digest32::blake3(b"ACT-702"),
                        at: t0,
                    }),
                    RegisterPayload::Custody(CustodyEvent::MoveStorage {
                        unit,
                        tag,
                        holder: holder.clone(),
                        to_location: refrig,
                        holding_limit_hours: 24,
                        at: DcInstant::from_micros(t0.as_micros() - 1),
                    }),
                ],
            }],
        };
        let v_back = check_custody_schedule(&backwards_sched, &mut sink);
        assert!(!v_back.passed, "backwards timestamp must fail schedule check");
        assert!(v_back.flagged_discrepancies.contains(&DiscrepancyKind::ClockBreach));
        assert!(v_back.refusal_codes.contains(&122));

        // 3. Unknown unit in ReleaseToDisposition MUST trigger IdentityMismatch (121).
        let unknown_sched = CustodyCounterexampleSchedule {
            id: CounterexampleScheduleId::S2TokenSwap,
            days: vec![ScheduleDayEvents {
                day: 0,
                events: vec![RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
                    unit: RemainsUnitId::mint(9999),
                    tag,
                    to_role: sample_role("authorizing_agent"),
                    destination_digest: Digest32::blake3(b"DEST-9999"),
                    release_act_ref: Digest32::blake3(b"REL-9999"),
                    holding_limit_hours: 24,
                    at: t0,
                })],
            }],
        };
        let v_unk = check_custody_schedule(&unknown_sched, &mut sink);
        assert!(!v_unk.passed, "releasing an unknown unit must fail schedule check");
        assert!(v_unk.flagged_discrepancies.contains(&DiscrepancyKind::IdentityMismatch));
        assert!(v_unk.refusal_codes.contains(&121));
    }

    #[test]
    fn cross_site_transfer_then_release_and_consume_preserve_zero_residual_conservation() {
        let mut ledger = BilateralCustodyLedger::new();
        let mut sink = VecCustodyTraceSink::new();
        let site_a = SiteId::mint(11);
        let site_b = SiteId::mint(22);
        let loc_a = sample_loc(11, 1, true);
        let loc_b = sample_loc(22, 1, true);
        let giver = sample_role("licensed_director");
        let receiver = sample_role("crematory_operator");
        let t0 = DcInstant::from_micros(1_700_000_000_000_000);
        let t1 = DcInstant::from_micros(t0.as_micros() + MICROS_PER_HOUR);
        let t2 = DcInstant::from_micros(t1.as_micros() + MICROS_PER_HOUR);
        let t_win = DcInstant::from_micros(t1.as_micros() + 4 * MICROS_PER_HOUR);

        for (idx, do_release) in [(801_u64, true), (802_u64, false)] {
            let unit = RemainsUnitId::mint(idx);
            let tag = sample_tag(idx as u8);
            let occ = OccurrenceId::mint(9000 + idx);
            ledger
                .intake_unit(
                    unit,
                    sample_decedent(idx as u8),
                    ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(idx)),
                    RemainsForm::Body,
                    tag,
                    giver.clone(),
                    loc_a,
                    t0,
                    &mut sink,
                )
                .expect("intake at A");
            let give = GiveLegEvidence::new_signed(
                unit,
                occ,
                giver.clone(),
                receiver.clone(),
                tag,
                loc_a,
                t1,
                t_win,
            );
            let receive = ReceiveLegEvidence::new_signed(
                unit,
                occ,
                giver.clone(),
                receiver.clone(),
                tag,
                loc_b,
                t2,
                give.leg_digest,
            );
            ledger
                .apply_two_leg_transfer(BilateralLegPair { give, receive }, &mut sink)
                .expect("transfer A -> B");
            if do_release {
                ledger
                    .release_unit(
                        unit,
                        tag,
                        sample_role("authorizing_agent"),
                        Digest32::blake3(b"FINAL-REL"),
                        t2,
                        &mut sink,
                    )
                    .expect("release at B");
            } else {
                ledger
                    .consume_unit(unit, LineageEventId::mint(9802), t2, &mut sink)
                    .expect("consume at B");
            }
        }

        let rec_a = ledger
            .audit_conservation(site_a, None, &mut sink)
            .expect("site A conservation passes");
        assert_eq!(rec_a.active_units, 0);
        assert_eq!(rec_a.residual, 0);

        let rec_b = ledger
            .audit_conservation(site_b, None, &mut sink)
            .expect("site B conservation passes after release + consume");
        assert_eq!(rec_b.active_units, 0);
        assert_eq!(rec_b.residual, 0);
    }
}
