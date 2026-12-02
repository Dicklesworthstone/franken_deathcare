//! Core deathcare [`Claim`], [`ClaimView`], [`Color`] (A-01), [`ClaimConfidentiality`] (L-05 +
//! S0 `SourceRights`), `FMT-CLAIM-1` canonical hashing & wire-forgery verification (`238`), and
//! `NL-1..NL-20` derivation laws (plan §7.4–§7.6, `GATE-CLAIM-01`).
//!
//! # Compile-fail constructor invariants (`GATE-CLAIM-01`, `INV-CLAIM-3`)
//!
//! Computed fields (`color`, `state`, `evidence`, `calibration`, `id`) are NEVER caller arguments
//! and have NO public setters:
//!
//! 1. Passing `color` to [`LeafClaimInput`] fails to compile:
//!
//! ```compile_fail,E0560
//! use fdcare_claim::claim::{Color, LeafClaimInput};
//! fn bad_color(base: LeafClaimInput) -> LeafClaimInput {
//!     LeafClaimInput { color: Color::Green, ..base }
//! }
//! ```
//!
//! 2. Passing `state` to [`LeafClaimInput`] fails to compile:
//!
//! ```compile_fail,E0560
//! use fdcare_claim::claim::LeafClaimInput;
//! use fdcare_claim::lift::epistemic::KnowledgeState;
//! fn bad_state(base: LeafClaimInput) -> LeafClaimInput {
//!     LeafClaimInput { state: KnowledgeState::Known, ..base }
//! }
//! ```
//!
//! 3. Passing `calibration` to [`LeafClaimInput`] fails to compile:
//!
//! ```compile_fail,E0560
//! use fdcare_claim::claim::{CalibrationFlag, LeafClaimInput};
//! fn bad_calib(base: LeafClaimInput) -> LeafClaimInput {
//!     LeafClaimInput { calibration: CalibrationFlag::Uncalibrated, ..base }
//! }
//! ```
//!
//! 4. Constructing [`Claim`] directly via struct literal fails to compile (private fields):
//!
//! ```compile_fail,E0451
//! use fdcare_claim::claim::{Claim, Color};
//! fn forge_claim(template: Claim) -> Claim {
//!     Claim { color: Color::Green, ..template }
//! }
//! ```
//!
//! 5. No public setter exists for computed fields (`set_color`, `set_state`, `set_evidence`):
//!
//! ```compile_fail,E0599
//! use fdcare_claim::claim::{Claim, Color};
//! fn mutate_claim(c: &mut Claim) {
//!     c.set_color(Color::Green);
//! }
//! ```
//!
//! 6. Planted positive control: valid `LeafClaimInput` constructs and derives a `Claim` cleanly,
//!    proving the `compile_fail` blocks above fail strictly on their pinned error codes rather
//!    than broken imports:
//!
//! ```
//! use std::collections::BTreeSet;
//! use fdcare_claim::claim::{
//!     Claim, ClaimConfidentiality, LeafClaimInput, LeafEvidenceSource, Producer, ProvenanceNode,
//!     SensitivityTier, Validity,
//! };
//! use fdcare_claim::lift::epistemic::{AoaStatus, EpistemicStatus, EvidenceClass, KnowledgeState};
//! use fdcare_claim::measurand::{Bound, IntervalKind, MeasurandFamily, Representation};
//! use fdcare_claim::support::{Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport};
//! use fdcare_core::ids::{
//!     CaseId, Digest32, MeasurandId, SensorId, SubjectId, TenantId, WorldInstance, WorldKind,
//!     WorldRef,
//! };
//! use fdcare_core::kernelctl::DeterminismClass;
//! use fdcare_core::rights::SourceRights;
//! use fdcare_core::time::{DcInstant, Interval, RecordRef, TemporalStamp};
//!
//! let t0 = DcInstant::from_secs(1_700_000_000).expect("instant");
//! let world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-SIM-01").expect("inst"));
//! let mut tenants = BTreeSet::new();
//! tenants.insert(TenantId::mint("tenant-a").expect("tenant"));
//! let conf = ClaimConfidentiality::new(
//!     SourceRights::public_core(Digest32::blake3(b"lin"), Digest32::blake3(b"terms")),
//!     tenants,
//!     SensitivityTier::Tenant,
//!     BTreeSet::new(),
//! );
//! let input = LeafClaimInput {
//!     world,
//!     subject: SubjectId::Case(CaseId::mint(1)),
//!     measurand: MeasurandId::mint("cooler-temp").expect("meas"),
//!     family: MeasurandFamily::World,
//!     qty: QtySpec::new("temperature", "degF", "calibrated_probe", "v2026-11"),
//!     support: Support::new(SupportUnit::Case(CaseId::mint(1)), TemporalSupport::Instant, None),
//!     additivity: Additivity::Extensive { by: ExtBy::Count },
//!     repr: Representation::Interval {
//!         lo: Bound::Finite(38.0),
//!         hi: Bound::Finite(39.0),
//!         kind: IntervalKind::Enclosure,
//!     },
//!     epistemic: EpistemicStatus::KnownKnown,
//!     source_kind: LeafEvidenceSource::MeasuredInstrument,
//!     absence: None,
//!     uu: None,
//!     validity: Validity::new(t0, t0, AoaStatus::Inside, "cooler-band"),
//!     provenance: ProvenanceNode::leaf("ingest.sensor", vec![], vec![]),
//!     confidentiality: conf,
//!     producer: Producer::Instrument(SensorId::mint("probe-01").expect("sensor")),
//!     forecast: None,
//!     time: TemporalStamp {
//!         valid: Interval::new(t0, t0).expect("interval"),
//!         collected: Some(t0),
//!         available: t0,
//!         recorded: RecordRef::new("CELL-CUST", 1, t0, None).expect("rec"),
//!         vintage: None,
//!     },
//!     determinism: DeterminismClass::Exact,
//!     supersedes: None,
//! };
//! let claim = Claim::derive_leaf(input).expect("derive leaf claim");
//! assert_eq!(claim.evidence(), EvidenceClass::Measured);
//! assert_eq!(claim.state(), KnowledgeState::Known);
//! ```

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::acts::HumanActRef;
use fdcare_core::ids::{
    AnchorRef, CalibRecordId, ClaimId, Digest32, ForecastId, MeasurandId, ModuleRef, ProtocolId,
    RegisterRef, RoleId, SensorId, SessionId, SourceId, SubjectRef, TenantId, ToolRef, VintageRef,
    VintageSplitId, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::rights::{DocRef, LicenceLane, SourceRights};
use fdcare_core::time::{DcInstant, TemporalStamp};

use crate::absence::AbsenceClass;
use crate::lift::epistemic::{
    AoaStatus, AssertionSource, EpistemicStatus, EvidenceClass, KnowledgeState,
};
use crate::lift::label::WallId;
use crate::measurand::{
    Identification, MeasurandFamily, RegisteredRenderer, Representation, ReqView, Tri,
};
use crate::refusal::{ClaimRefusal, ClaimRefusalCode};
use crate::support::{Additivity, QtySpec, Support, encode_str};
use crate::uu::UuTerm;

mod codec;

pub use codec::{ClaimDecodeContext, ClaimDecodeError, TransformSpec};

/// Domain separator for `FMT-CLAIM-1` canonical body BLAKE3 hashing.
pub const FMT_CLAIM_1_DOMAIN: &[u8] = b"fdcare:FMT-CLAIM-1:v1\0";

// ============================================================================
// Color Lattice (A-01 pattern, NL-1)
// ============================================================================

/// Epistemic traffic-light colour (`NL-1`, A-01 analogue of `fs-evidence`).
///
/// Ordered strongest-to-weakest: `Green > Amber > Red > Black`.
/// Composition [`Color::meet`] NEVER exceeds the weakest input (`NL-1`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Color {
    /// Refused, redacted, unmodelled, or T3/black-box failure (weakest).
    Black = 0,
    /// Assertion, Assumed, conflicted, unknown, not_observable, or stale.
    Red = 1,
    /// Estimated, ModelledUncalibrated, Transferred, Elicited, or Scenario.
    Amber = 2,
    /// Known + Measured/Derived/ModelledCalibrated with intact provenance (strongest).
    Green = 3,
}

impl Color {
    /// Compose two colours under **NL-1**: strictly the weaker of the two (`min`).
    #[must_use]
    pub const fn meet(self, other: Self) -> Self {
        if (self as u8) <= (other as u8) {
            self
        } else {
            other
        }
    }

    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// Derive intrinsic colour solely from verified `(evidence, state, repr, family)`.
    #[must_use]
    pub fn derive_intrinsic(
        evidence: EvidenceClass,
        state: KnowledgeState,
        repr: &Representation,
        family: &MeasurandFamily,
    ) -> Self {
        if repr.is_refused()
            || matches!(
                state,
                KnowledgeState::Redacted
                    | KnowledgeState::Indeterminate
                    | KnowledgeState::Conflicted
            )
        {
            return Self::Black;
        }
        if matches!(
            state,
            KnowledgeState::Unknown | KnowledgeState::NotObservable | KnowledgeState::Stale
        ) {
            return Self::Red;
        }
        if family.is_scenario() {
            // Scenarios are never Green (NL-20).
            let ev_col = Self::from_evidence(evidence);
            return ev_col.meet(Self::Amber);
        }
        let ev_col = Self::from_evidence(evidence);
        match state {
            KnowledgeState::Known | KnowledgeState::NotApplicable => ev_col,
            KnowledgeState::Estimated => ev_col.meet(Self::Amber),
            _ => Self::Red,
        }
    }

    #[must_use]
    const fn from_evidence(evidence: EvidenceClass) -> Self {
        match evidence {
            EvidenceClass::Measured
            | EvidenceClass::Derived
            | EvidenceClass::ModelledCalibrated => Self::Green,
            EvidenceClass::ModelledUncalibrated
            | EvidenceClass::Elicited
            | EvidenceClass::Transferred { .. } => Self::Amber,
            EvidenceClass::Assumed | EvidenceClass::Assertion { .. } => Self::Red,
        }
    }
}

// ============================================================================
// Confidentiality Product Lattice (L-05 `label.rs` + S0 `SourceRights`; NL-7, NL-14)
// ============================================================================

/// Data sensitivity tier (§7.4): `Public < Internal < Tenant < DecedentRestricted`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SensitivityTier {
    Public = 0,
    Internal = 1,
    Tenant = 2,
    DecedentRestricted = 3,
}

impl SensitivityTier {
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }
}

/// Product confidentiality label (§7.4, NL-7, NL-14):
/// `SourceRights × tenant set × sensitivity × walls` (`WallId` from L-05 `label.rs`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClaimConfidentiality {
    pub rights: SourceRights,
    pub tenants: BTreeSet<TenantId>,
    pub sensitivity: SensitivityTier,
    pub walls: BTreeSet<WallId>,
}

impl ClaimConfidentiality {
    #[must_use]
    pub fn new(
        rights: SourceRights,
        tenants: BTreeSet<TenantId>,
        sensitivity: SensitivityTier,
        walls: BTreeSet<WallId>,
    ) -> Self {
        Self {
            rights,
            tenants,
            sensitivity,
            walls,
        }
    }

    /// Componentwise least-upper-bound join (`NL-7`, `NL-14`):
    /// - `rights`: `SourceRights::join` (obligations/retention union; purposes/export intersection)
    /// - `tenants`: set union (cross-tenant join requires clearance for ALL tenants)
    /// - `sensitivity`: `max`
    /// - `walls`: set union (MNPI / COI walls never drop)
    #[must_use]
    pub fn join(&self, other: &Self) -> Self {
        Self {
            rights: self.rights.join(&other.rights),
            tenants: self.tenants.union(&other.tenants).cloned().collect(),
            sensitivity: self.sensitivity.max(other.sensitivity),
            walls: self.walls.union(&other.walls).cloned().collect(),
        }
    }

    /// Return `true` iff `self >= other` in every product component (`NL-7`, `NL-14`).
    #[must_use]
    pub fn dominates(&self, other: &Self) -> bool {
        self.rights.dominates(&other.rights)
            && other.tenants.is_subset(&self.tenants)
            && self.sensitivity >= other.sensitivity
            && other.walls.is_subset(&self.walls)
    }

    /// Principal clearance check: reader must clear sensitivity, EVERY tenant, and EVERY wall.
    #[must_use]
    pub fn readable_by(
        &self,
        cleared_tenants: &BTreeSet<TenantId>,
        max_sensitivity: SensitivityTier,
        cleared_walls: &BTreeSet<WallId>,
    ) -> bool {
        !self.rights.disposition.is_excluded()
            && max_sensitivity >= self.sensitivity
            && self.tenants.is_subset(cleared_tenants)
            && self.walls.is_subset(cleared_walls)
    }

    /// Derived storage lane (§32.4, R3-S05); `None` if T3 excluded (`257`).
    #[must_use]
    pub fn derived_lane(&self, is_count_table: bool) -> Option<LicenceLane> {
        self.rights.derived_lane(
            self.sensitivity >= SensitivityTier::Internal,
            is_count_table,
        )
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.rights.encode_canonical(out);
        out.extend_from_slice(&(self.tenants.len() as u64).to_le_bytes());
        for t in &self.tenants {
            t.encode_canonical(out);
        }
        out.push(self.sensitivity.tag());
        out.extend_from_slice(&(self.walls.len() as u64).to_le_bytes());
        for w in &self.walls {
            encode_str(w.as_str(), out);
        }
    }
}

// ============================================================================
// Validity, ProvenanceNode, Producer, Authority, CalibrationFlag, ClaimView
// ============================================================================

/// Claim validity box and area-of-applicability (`G-AOA`, `200`, `203`, included in `ClaimId`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Validity {
    pub valid_from: DcInstant,
    pub valid_to: DcInstant,
    pub aoa: AoaStatus,
    pub domain_tag: String,
}

impl Validity {
    #[must_use]
    pub fn new(
        valid_from: DcInstant,
        valid_to: DcInstant,
        aoa: AoaStatus,
        domain_tag: impl Into<String>,
    ) -> Self {
        Self {
            valid_from,
            valid_to,
            aoa,
            domain_tag: domain_tag.into(),
        }
    }

    #[must_use]
    pub fn contains(&self, at: DcInstant) -> bool {
        at >= self.valid_from && at <= self.valid_to
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.valid_from.as_micros().to_le_bytes());
        out.extend_from_slice(&self.valid_to.as_micros().to_le_bytes());
        out.push(match self.aoa {
            AoaStatus::Outside => 0,
            AoaStatus::NotAssessed => 1,
            AoaStatus::Inside => 2,
        });
        encode_str(&self.domain_tag, out);
    }
}

/// Bounded provenance node (direct parents or CAS input-set digest, one transform, `HumanActRef`s,
/// `DocRef`s — never full ancestor closure; §7.4, §12.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProvenanceNode {
    pub parent_ids: Vec<ClaimId>,
    pub input_set_digest: Option<Digest32>,
    pub transform: String,
    pub human_acts: Vec<HumanActRef>,
    pub doc_refs: Vec<DocRef>,
    /// Whether a conversion/correlation card participated (NL-13: a card never raises class).
    pub card_used: bool,
}

impl ProvenanceNode {
    #[must_use]
    pub fn leaf(
        transform: impl Into<String>,
        human_acts: Vec<HumanActRef>,
        doc_refs: Vec<DocRef>,
    ) -> Self {
        Self {
            parent_ids: Vec::new(),
            input_set_digest: None,
            transform: transform.into(),
            human_acts,
            doc_refs,
            card_used: false,
        }
    }

    #[must_use]
    pub fn derived(
        parent_ids: Vec<ClaimId>,
        transform: impl Into<String>,
        human_acts: Vec<HumanActRef>,
        doc_refs: Vec<DocRef>,
        card_used: bool,
    ) -> Self {
        let mut sorted_parents = parent_ids;
        sorted_parents.sort();
        sorted_parents.dedup();
        Self {
            parent_ids: sorted_parents,
            input_set_digest: None,
            transform: transform.into(),
            human_acts,
            doc_refs,
            card_used,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        let mut sorted = self.parent_ids.clone();
        sorted.sort();
        out.extend_from_slice(&(sorted.len() as u64).to_le_bytes());
        for pid in &sorted {
            pid.encode_canonical(out);
        }
        match &self.input_set_digest {
            None => out.push(0),
            Some(d) => {
                out.push(1);
                out.extend_from_slice(d.as_bytes());
            }
        }
        encode_str(&self.transform, out);
        out.extend_from_slice(&(self.human_acts.len() as u64).to_le_bytes());
        for act in &self.human_acts {
            out.extend_from_slice(act.digest().as_bytes());
        }
        out.extend_from_slice(&(self.doc_refs.len() as u64).to_le_bytes());
        for doc in &self.doc_refs {
            doc.encode_canonical(out);
        }
        out.push(u8::from(self.card_used));
    }
}

/// Producer of a claim (all 7 variants from plan §7.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Producer {
    Instrument(SensorId),
    Register(RegisterRef),
    Extraction {
        tool: ToolRef,
    },
    Agent {
        program: String,
        model: String,
        version: String,
        session: SessionId,
    },
    Human {
        role: RoleId,
    },
    Harness,
    Public {
        source: SourceId,
        vintage: VintageRef,
    },
}

impl Producer {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Instrument(s) => {
                out.push(0);
                s.encode_canonical(out);
            }
            Self::Register(r) => {
                out.push(1);
                r.encode_canonical(out);
            }
            Self::Extraction { tool } => {
                out.push(2);
                tool.encode_canonical(out);
            }
            Self::Agent {
                program,
                model,
                version,
                session,
            } => {
                out.push(3);
                encode_str(program, out);
                encode_str(model, out);
                encode_str(version, out);
                session.encode_canonical(out);
            }
            Self::Human { role } => {
                out.push(4);
                role.encode_canonical(out);
            }
            Self::Harness => out.push(5),
            Self::Public { source, vintage } => {
                out.push(6);
                source.encode_canonical(out);
                vintage.encode_canonical(out);
            }
        }
    }
}

/// Authority view derived at an anchor (`ClaimView`, NEVER stored in hashed `Claim` body; NL-3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Authority {
    Computed { module: ModuleRef },
    Elicited { role: RoleId, protocol: ProtocolId },
    Attested { act: HumanActRef },
}

/// Reason a forecast/claim cannot be calibrated (§7.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum NotCalibReason {
    HorizonBeyondRecord,
    NoPublicStudy,
    UniqueEvent,
}

/// Calibration view derived strictly from the forecast ledger (`ClaimView`; NL-4, NL-8, NL-12).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CalibrationFlag {
    Calibrated { record: CalibRecordId, epochs: u32 },
    Uncalibrated,
    Miscalibrated { record: CalibRecordId },
    HindcastOnly { split: VintageSplitId },
    NotCalibratable { reason: NotCalibReason },
}

/// Forecast ledger record consulted to derive [`CalibrationFlag`] (`NL-4`, `NL-8`, `NL-12`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ForecastLedgerEntry {
    ResolvedCalibrated { record: CalibRecordId, epochs: u32 },
    ResolvedMiscalibrated { record: CalibRecordId },
    Hindcast { split: VintageSplitId },
    NotCalibratable { reason: NotCalibReason },
}

/// Forecast ledger mapping `ForecastId` -> resolved calibration assessment (NL-8).
#[derive(Clone, Default, Debug)]
pub struct ForecastLedger {
    entries: BTreeMap<ForecastId, ForecastLedgerEntry>,
}

impl ForecastLedger {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, forecast_id: ForecastId, entry: ForecastLedgerEntry) {
        self.entries.insert(forecast_id, entry);
    }

    /// Derive [`CalibrationFlag`] strictly from `claim`'s own `ForecastId` (NEVER inherited
    /// from parents — NL-4, NL-8; hindcasts ALWAYS yield `HindcastOnly` — NL-12; scenarios and
    /// requirements are NEVER calibrated).
    #[must_use]
    pub fn derive_calibration(&self, claim: &Claim) -> CalibrationFlag {
        if claim.family().is_scenario()
            || matches!(
                claim.family(),
                MeasurandFamily::Requirement { .. }
                    | MeasurandFamily::Contract { .. }
                    | MeasurandFamily::Counterfactual { .. }
            )
        {
            return CalibrationFlag::Uncalibrated;
        }
        let Some(fid) = claim.forecast() else {
            return CalibrationFlag::Uncalibrated;
        };
        match self.entries.get(fid) {
            None => CalibrationFlag::Uncalibrated,
            Some(ForecastLedgerEntry::ResolvedCalibrated { record, epochs }) => {
                CalibrationFlag::Calibrated {
                    record: record.clone(),
                    epochs: *epochs,
                }
            }
            Some(ForecastLedgerEntry::ResolvedMiscalibrated { record }) => {
                CalibrationFlag::Miscalibrated {
                    record: record.clone(),
                }
            }
            Some(ForecastLedgerEntry::Hindcast { split }) => CalibrationFlag::HindcastOnly {
                split: split.clone(),
            },
            Some(ForecastLedgerEntry::NotCalibratable { reason }) => {
                CalibrationFlag::NotCalibratable { reason: *reason }
            }
        }
    }
}

/// View of a [`Claim`] at an [`AnchorRef`] carrying derived `authority` and `calibration`
/// (plan §7.4; NEVER stored in the hashed `Claim` body).
#[derive(Clone, PartialEq, Debug)]
pub struct ClaimView<'a> {
    claim: &'a Claim,
    at: AnchorRef,
    authority: Authority,
    calibration: CalibrationFlag,
}

impl<'a> ClaimView<'a> {
    /// Construct a computed view deriving `calibration` solely from `ledger` (NL-4, NL-8, NL-12).
    #[must_use]
    pub fn computed(
        claim: &'a Claim,
        at: AnchorRef,
        module: ModuleRef,
        ledger: &ForecastLedger,
    ) -> Self {
        let calibration = ledger.derive_calibration(claim);
        Self {
            claim,
            at,
            authority: Authority::Computed { module },
            calibration,
        }
    }

    /// Record a human attestation (`HumanActRef`): changes `authority` ONLY, NEVER modifying
    /// `claim.evidence()`, `claim.color()`, `claim.state()`, or `claim.id()` (**NL-3**).
    #[must_use]
    pub fn with_attestation(mut self, act: HumanActRef) -> Self {
        self.authority = Authority::Attested { act };
        self
    }

    #[must_use]
    pub const fn claim(&self) -> &'a Claim {
        self.claim
    }

    #[must_use]
    pub const fn at(&self) -> AnchorRef {
        self.at
    }

    #[must_use]
    pub fn authority(&self) -> &Authority {
        &self.authority
    }

    #[must_use]
    pub fn calibration(&self) -> &CalibrationFlag {
        &self.calibration
    }
}

// ============================================================================
// Leaf & Derived Inputs (NO color, state, evidence, or calibration fields!)
// ============================================================================

/// Verified source origin kind for a leaf claim (determines [`EvidenceClass`]; callers never
/// pass `EvidenceClass`, `Color`, `KnowledgeState`, or `CalibrationFlag`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeafEvidenceSource {
    /// Calibrated instrument scan, dual-digest custody tag, or footed bank/trustee record.
    MeasuredInstrument,
    /// Authenticated operational register log (e.g. retort operating log after review).
    AuthenticatedRegisterLog,
    /// Scored model inside validity box with resolved forecast record.
    CalibratedModel { has_resolved_forecast: bool },
    /// Uncalibrated simulation/statistical model.
    UncalibratedModel,
    /// Structured human expert elicitation.
    ExpertElicited,
    /// Transferred literature/analogue parameter with area-of-applicability status.
    TransferredAnalogue { aoa: AoaStatus },
    /// Declared assumption (e.g. uncited prior, scenario assumption).
    DeclaredAssumption,
    /// Unverified assertion (agent/LLM/OCR/seller data room/family text -> ALWAYS `Assertion`).
    UnverifiedAssertion(AssertionSource),
    /// Small-cell suppressed source (e.g. CDC WONDER `<10` count suppression -> `KnowledgeState::Redacted`, never `0`).
    SuppressedCell,
}

/// Non-computed leaf-claim input (`GATE-CLAIM-01`: omits `color`, `state`, `evidence`, `calibration`).
#[derive(Clone, Debug)]
pub struct LeafClaimInput {
    pub world: WorldRef,
    pub subject: SubjectRef,
    pub measurand: MeasurandId,
    pub family: MeasurandFamily,
    pub qty: QtySpec,
    pub support: Support,
    pub additivity: Additivity,
    pub repr: Representation,
    pub epistemic: EpistemicStatus,
    pub source_kind: LeafEvidenceSource,
    pub absence: Option<AbsenceClass>,
    pub uu: Option<UuTerm>,
    pub validity: Validity,
    pub provenance: ProvenanceNode,
    pub confidentiality: ClaimConfidentiality,
    pub producer: Producer,
    pub forecast: Option<ForecastId>,
    pub time: TemporalStamp,
    pub determinism: DeterminismClass,
    pub supersedes: Option<ClaimId>,
}

/// Non-computed derived-claim input (`GATE-CLAIM-01`: omits `color`, `state`, `evidence`, `calibration`).
#[derive(Clone, Debug)]
pub struct DerivedClaimInput {
    pub world: WorldRef,
    pub subject: SubjectRef,
    pub measurand: MeasurandId,
    pub family: MeasurandFamily,
    pub qty: QtySpec,
    pub support: Support,
    pub additivity: Additivity,
    pub repr: Representation,
    pub epistemic: EpistemicStatus,
    pub absence: Option<AbsenceClass>,
    pub uu: Option<UuTerm>,
    pub validity: Validity,
    pub provenance: ProvenanceNode,
    pub producer: Producer,
    pub forecast: Option<ForecastId>,
    pub time: TemporalStamp,
    pub determinism: DeterminismClass,
    pub supersedes: Option<ClaimId>,
    /// Optional registered NL-9 family renderer authorizing a family change.
    pub renderer: Option<RegisteredRenderer>,
    /// Explicit fallback declaration for NL-6 (`Refused` absorption).
    pub declared_fallback: bool,
    /// Enforce NL-17 same-basis/same-vintage across parents (default `true` for additive/combining ops).
    pub enforce_same_basis_vintage: bool,
    /// Optional additional confidentiality restrictions added by this transform (joined with parents).
    pub extra_confidentiality: Option<ClaimConfidentiality>,
    /// Optional weakening if a derived step uses an uncalibrated model or assumption (never strengthens!).
    pub transform_evidence_cap: Option<EvidenceClass>,
}

// ============================================================================
// Claim (private fields; constructed ONLY by derive_leaf / derive / decode_fmt_claim_1)
// ============================================================================

/// The one epistemic unit in FrankenDeathcare (plan §7.4, `FMT-CLAIM-1`, `INV-CLAIM-1..5`).
///
/// All fields are strictly private; `id`, `evidence`, `color`, `state`, and `confidentiality`
/// are derived strictly by construction and cannot be passed in or mutated.
#[derive(Clone, PartialEq, Debug)]
pub struct Claim {
    id: ClaimId,
    world: WorldRef,
    subject: SubjectRef,
    measurand: MeasurandId,
    family: MeasurandFamily,
    qty: QtySpec,
    support: Support,
    additivity: Additivity,
    repr: Representation,
    epistemic: EpistemicStatus,
    evidence: EvidenceClass,
    color: Color,
    state: KnowledgeState,
    absence: Option<AbsenceClass>,
    uu: Option<UuTerm>,
    validity: Validity,
    provenance: ProvenanceNode,
    confidentiality: ClaimConfidentiality,
    producer: Producer,
    forecast: Option<ForecastId>,
    time: TemporalStamp,
    determinism: DeterminismClass,
    supersedes: Option<ClaimId>,
}

/// Wire envelope for `FMT-CLAIM-1` transmission and forgery verification (`238 ForgedComputedField`).
#[derive(Clone, PartialEq, Debug)]
pub struct FmtClaim1Wire {
    pub claimed_id: ClaimId,
    pub claimed_evidence: EvidenceClass,
    pub claimed_color: Color,
    pub claimed_state: KnowledgeState,
    pub claimed_confidentiality: ClaimConfidentiality,
    pub body_bytes: Vec<u8>,
    pub body_digest: Digest32,
}

impl Claim {
    /// Derive a leaf [`Claim`] from verified source/producer metadata (`INV-CLAIM-3`).
    pub fn derive_leaf(input: LeafClaimInput) -> Result<Self, ClaimRefusal> {
        // T3 excluded sources stay refused (257).
        if input.confidentiality.rights.disposition.is_excluded() {
            return Err(ClaimRefusal::with_field(
                ClaimRefusalCode::ExcludedSourceT3,
                "confidentiality.rights.disposition",
                "T3 excluded source cannot enter any Claim (registries/excluded_sources.toml)",
            ));
        }

        // FMT-SCALAR-1 validation (248).
        input.repr.validate_fmt_scalar_1()?;

        // Family / representation / support invariants.
        validate_family_and_repr(
            &input.world,
            &input.family,
            &input.repr,
            &input.support,
            input.uu.as_ref(),
        )?;

        // Derive EvidenceClass strictly from verified producer + source_kind (ADR-CLAIM-05!).
        let evidence = derive_leaf_evidence(&input.producer, input.source_kind, &input.family);

        // Derive KnowledgeState strictly from repr, absence, epistemic status, and AOA.
        let now = input.time.valid.hi();
        let mut state = derive_leaf_state(
            &input.repr,
            input.absence.as_ref(),
            &input.epistemic,
            &input.validity,
            input.source_kind,
            *now,
        );
        if input.family.is_scenario() && matches!(state, KnowledgeState::Known) {
            // NL-20: Scenario claims never take factual `Known` state.
            state = KnowledgeState::Estimated;
        }

        // Derive Color strictly from (evidence, state, repr, family) (NL-1).
        let color = Color::derive_intrinsic(evidence, state, &input.repr, &input.family);

        let mut claim = Self {
            id: ClaimId::from_digest(Digest32::from_bytes([0u8; 32])),
            world: input.world,
            subject: input.subject,
            measurand: input.measurand,
            family: input.family,
            qty: input.qty,
            support: input.support,
            additivity: input.additivity,
            repr: input.repr,
            epistemic: input.epistemic,
            evidence,
            color,
            state,
            absence: input.absence,
            uu: input.uu,
            validity: input.validity,
            provenance: input.provenance,
            confidentiality: input.confidentiality,
            producer: input.producer,
            forecast: input.forecast,
            time: input.time,
            determinism: input.determinism,
            supersedes: input.supersedes,
        };
        claim.id = ClaimId::from_digest(Digest32::blake3(&claim.canonical_body_bytes()));
        Ok(claim)
    }

    /// Derive a composite [`Claim`] from one or more parent claims, enforcing ALL 20 NL laws
    /// (`NL-1..NL-20`) simultaneously (`GATE-CLAIM-01`).
    pub fn derive(input: DerivedClaimInput, parents: &[&Claim]) -> Result<Self, ClaimRefusal> {
        if parents.is_empty() {
            return Err(ClaimRefusal::new(
                ClaimRefusalCode::NoClaimInDomain,
                "Claim::derive requires at least one parent claim",
            ));
        }
        // Every fold below runs over the parents in id order, each once: the body records the
        // sorted, deduplicated parent ids, and the confidentiality join is not associative (the
        // lineage is a pairwise hash; `Excluded` keeps the first ground), nor is "first refused
        // parent" order-free. Argument order must never reach the bytes or the id.
        let mut by_id: Vec<&Claim> = parents.to_vec();
        by_id.sort_by_key(|p| p.id);
        by_id.dedup_by_key(|p| p.id);
        let parents = by_id.as_slice();

        // NL-10 (`G-WORLD`): WorldKind is absorbing — Sim|Replay|Shadow|Real NEVER merge (`244` / `208`).
        for p in parents {
            if p.world.kind() != input.world.kind() {
                return Err(ClaimRefusal::with_field(
                    ClaimRefusalCode::CrossWorldMerge,
                    "world.kind",
                    format!(
                        "NL-10 cross-world merge forbidden: parent {:?} != target {:?}",
                        p.world.kind(),
                        input.world.kind()
                    ),
                ));
            }
            if p.world.instance() != input.world.instance() {
                return Err(ClaimRefusal::with_field(
                    ClaimRefusalCode::ClaimWorldMismatch,
                    "world.instance",
                    format!(
                        "parent world instance '{}' != target '{}'",
                        p.world.instance().as_str(),
                        input.world.instance().as_str()
                    ),
                ));
            }
        }

        // NL-7 & NL-14: Confidentiality joins componentwise; T3 excluded stays refused (257).
        let mut confidentiality = parents[0].confidentiality.clone();
        for p in &parents[1..] {
            confidentiality = confidentiality.join(&p.confidentiality);
        }
        if let Some(extra) = &input.extra_confidentiality {
            confidentiality = confidentiality.join(extra);
        }
        if confidentiality.rights.disposition.is_excluded() {
            return Err(ClaimRefusal::with_field(
                ClaimRefusalCode::ExcludedSourceT3,
                "confidentiality.rights.disposition",
                "T3 excluded source stays refused across derivation",
            ));
        }

        // NL-20 (`G-SCEN`): Any claim with a Scenario parent MUST be a Scenario (never factual!).
        let has_scenario_parent = parents.iter().any(|p| p.family.is_scenario());
        if has_scenario_parent && !input.family.is_scenario() {
            return Err(ClaimRefusal::with_field(
                ClaimRefusalCode::MeasurandFamilyMix,
                "family",
                format!(
                    "NL-20 (G-SCEN): Scenario input cannot derive factual family {}",
                    input.family.kind().as_str()
                ),
            ));
        }

        // NL-15 (`G-REQ`): Requirement parent cannot derive a numeric output.
        let has_requirement_parent = parents
            .iter()
            .any(|p| matches!(p.family, MeasurandFamily::Requirement { .. }));
        if has_requirement_parent && input.repr.is_numeric() {
            return Err(ClaimRefusal::with_field(
                ClaimRefusalCode::RequirementAsNumber,
                "repr",
                "NL-15 (G-REQ): Requirement outcome can never become a number, price, probability, or score",
            ));
        }

        // NL-9 (`G-MEAS`): Family changes ONLY through a registered renderer (outside Scenario propagation).
        let target_kind = input.family.kind();
        for p in parents {
            let p_kind = p.family.kind();
            if p_kind != target_kind
                && !(has_scenario_parent && target_kind == crate::measurand::FamilyKind::Scenario)
            {
                match &input.renderer {
                    Some(r) if r.from_kind() == p_kind && r.to_kind() == target_kind => {}
                    _ => {
                        return Err(ClaimRefusal::with_field(
                            ClaimRefusalCode::MeasurandFamilyMix,
                            "family",
                            format!(
                                "NL-9 (G-MEAS): cannot change measurand family {} -> {} without a matching RegisteredRenderer",
                                p_kind.as_str(),
                                target_kind.as_str()
                            ),
                        ));
                    }
                }
            }
        }

        // NL-17: Basis and vintage are part of the quantity kind.
        if input.enforce_same_basis_vintage {
            let base_qty = &parents[0].qty;
            for p in &parents[1..] {
                if !p.qty.same_basis_and_vintage(base_qty) {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::MeasurandFamilyMix,
                        "qty",
                        format!(
                            "NL-17: cannot mix basis/vintage ({}/{}) with ({}/{})",
                            base_qty.basis, base_qty.vintage, p.qty.basis, p.qty.vintage
                        ),
                    ));
                }
            }
        }

        // NL-19 (`G-EFFECT`): Effect identification NEVER upgrades and transport preserves conditions.
        let mut family = input.family;
        let parent_idents: Vec<&Identification> = parents
            .iter()
            .filter_map(|p| match &p.family {
                MeasurandFamily::Effect { estimand } => Some(estimand.identification()),
                _ => None,
            })
            .collect();
        if let MeasurandFamily::Effect { ref mut estimand } = family
            && !parent_idents.is_empty()
        {
            let mut weakest = parent_idents[0].clone();
            for pi in &parent_idents[1..] {
                weakest = weakest.compose_nl19(pi);
            }
            if !estimand.identification().no_stronger_than(&weakest) {
                return Err(ClaimRefusal::with_field(
                    ClaimRefusalCode::ObservationalAsInterventional,
                    "family.effect.identification",
                    format!(
                        "NL-19 (G-EFFECT): derived identification '{}' cannot upgrade beyond weakest parent '{}'",
                        estimand.identification(),
                        weakest
                    ),
                ));
            }
            *estimand = estimand.with_weakened_identification(weakest);
        }

        // NL-6: `Refused` is absorbing without an explicit declared fallback.
        let mut repr = input.repr;
        if !input.declared_fallback
            && let Some(first_refused) = parents.iter().find_map(|p| match &p.repr {
                Representation::Refused(r) => Some(r.clone()),
                _ => None,
            })
        {
            repr = Representation::Refused(first_refused);
        }

        // FMT-SCALAR-1 validation (248).
        repr.validate_fmt_scalar_1()?;
        if !repr.is_refused() {
            validate_family_and_repr(
                &input.world,
                &family,
                &repr,
                &input.support,
                input.uu.as_ref(),
            )?;
        }

        // NL-2 & NL-13: EvidenceClass = weakest input via lifted `EvidenceClass::meet`;
        // a card (`provenance.card_used`) NEVER raises class! Also Producer::Agent -> Assertion.
        let mut evidence = parents[0].evidence;
        for p in &parents[1..] {
            evidence = evidence.meet(p.evidence);
        }
        // A derived transform on Measured inputs becomes at most Derived (NL-2), never raising weak inputs.
        evidence = evidence.meet(EvidenceClass::Derived);
        if let Some(cap) = input.transform_evidence_cap {
            evidence = evidence.meet(cap);
        }
        if matches!(input.producer, Producer::Agent { .. }) {
            evidence = evidence.meet(EvidenceClass::Assertion {
                source: AssertionSource::Agent,
            });
        } else if matches!(input.producer, Producer::Extraction { .. }) {
            evidence = evidence.meet(EvidenceClass::Assertion {
                source: AssertionSource::Extraction,
            });
        }

        // NL-4: Extrapolation / AoA never upgrades above worst parent (`Outside < NotAssessed < Inside`).
        let mut validity = input.validity;
        for p in parents {
            validity.aoa = match (validity.aoa, p.validity.aoa) {
                (AoaStatus::Outside, _) | (_, AoaStatus::Outside) => AoaStatus::Outside,
                (AoaStatus::NotAssessed, _) | (_, AoaStatus::NotAssessed) => AoaStatus::NotAssessed,
                (AoaStatus::Inside, AoaStatus::Inside) => AoaStatus::Inside,
            };
        }

        // NL-10: Availability monotonicity — derived claim is never available before its parents.
        let mut time = input.time;
        for p in parents {
            if p.time.available > time.available {
                time.available = p.time.available;
            }
        }

        // Epistemic status monotonicity — weakest epistemic status persists via lifted `and`.
        let mut epistemic = input.epistemic;
        for p in parents {
            epistemic = epistemic.and(p.epistemic);
        }

        // NL-5 & NL-11: KnowledgeState = conjunction of parent states via lifted `KnowledgeState::and`
        // (and respects absence class, Outside AoA, & Refused absorption). Never upgrades!
        let mut state = parents[0].state;
        for p in &parents[1..] {
            state = state.and(p.state);
        }
        if validity.aoa == AoaStatus::Outside {
            state = state.and(KnowledgeState::Unknown);
        }
        if repr.is_refused() {
            state = state.and(KnowledgeState::Indeterminate);
        }
        if let Some(abs) = &input.absence {
            let abs_state = abs.derived_knowledge_state(*time.valid.hi());
            state = state.and(abs_state);
        }
        if family.is_scenario() && matches!(state, KnowledgeState::Known) {
            // NL-20: Scenario claims never take factual `Known` state.
            state = KnowledgeState::Estimated;
        }

        // NL-1: Color composes via `Color::meet`, NEVER above weakest parent or intrinsic colour.
        let mut color = parents[0].color;
        for p in &parents[1..] {
            color = color.meet(p.color);
        }
        let intrinsic_color = Color::derive_intrinsic(evidence, state, &repr, &family);
        color = color.meet(intrinsic_color);

        // Bind exact sorted parent ClaimIds into provenance.
        let mut provenance = input.provenance;
        provenance.parent_ids = parents.iter().map(|p| p.id).collect();
        provenance.parent_ids.sort();
        provenance.parent_ids.dedup();

        let mut claim = Self {
            id: ClaimId::from_digest(Digest32::from_bytes([0u8; 32])),
            world: input.world,
            subject: input.subject,
            measurand: input.measurand,
            family,
            qty: input.qty,
            support: input.support,
            additivity: input.additivity,
            repr,
            epistemic,
            evidence,
            color,
            state,
            absence: input.absence,
            uu: input.uu,
            validity,
            provenance,
            confidentiality,
            producer: input.producer,
            forecast: input.forecast,
            time,
            determinism: input.determinism,
            supersedes: input.supersedes,
        };
        claim.id = ClaimId::from_digest(Digest32::blake3(&claim.canonical_body_bytes()));
        Ok(claim)
    }

    /// Serialize this claim to a [`FmtClaim1Wire`] envelope carrying its canonical body and digest.
    #[must_use]
    pub fn to_wire(&self) -> FmtClaim1Wire {
        let body_bytes = self.canonical_body_bytes();
        let body_digest = Digest32::blake3(&body_bytes);
        FmtClaim1Wire {
            claimed_id: self.id,
            claimed_evidence: self.evidence,
            claimed_color: self.color,
            claimed_state: self.state,
            claimed_confidentiality: self.confidentiality.clone(),
            body_bytes,
            body_digest,
        }
    }

    /// Decode and verify a [`FmtClaim1Wire`] envelope for a **derived** claim by independently
    /// re-deriving all computed fields (`evidence`, `color`, `state`, `confidentiality`, `id`).
    ///
    /// Refuses **`238 ForgedComputedField` (exit `8`)** on ANY caller-set computed field forgery,
    /// body/digest mismatch, or weakened confidentiality join. A legitimate independent derivation
    /// succeeds (`GATE-CLAIM-01`, `INV-CLAIM-3`).
    pub fn decode_fmt_claim_1_derived(
        wire: &FmtClaim1Wire,
        input: DerivedClaimInput,
        parents: &[&Claim],
    ) -> Result<Self, ClaimRefusal> {
        verify_wire_body_digest(wire)?;
        let rederived = Self::derive(input, parents)?;
        verify_wire_against_rederived(wire, &rederived)?;
        Ok(rederived)
    }

    /// Decode and verify a [`FmtClaim1Wire`] envelope for a **leaf** claim (`238` on forgery).
    pub fn decode_fmt_claim_1_leaf(
        wire: &FmtClaim1Wire,
        input: LeafClaimInput,
    ) -> Result<Self, ClaimRefusal> {
        verify_wire_body_digest(wire)?;
        let rederived = Self::derive_leaf(input)?;
        verify_wire_against_rederived(wire, &rederived)?;
        Ok(rederived)
    }

    /// Canonical `FMT-CLAIM-1` body bytes hashed to produce [`Claim::id`].
    ///
    /// Includes ALL body fields (`world` kind+instance, `confidentiality` [incl. `tenants`,
    /// `rights`, `walls`], `subject`, `measurand`, `family`, `qty` [quantity+unit+basis+vintage],
    /// `support`, `additivity`, `repr`, `epistemic`, `evidence`, `color`, `state`, `absence`,
    /// `uu`, `validity`, `provenance`, `producer`, `forecast`, `time`, `determinism`, `supersedes`).
    #[must_use]
    pub fn canonical_body_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(512);
        out.extend_from_slice(FMT_CLAIM_1_DOMAIN);
        self.world.encode_canonical(&mut out);
        self.subject.encode_canonical(&mut out);
        self.measurand.encode_canonical(&mut out);
        self.family.encode_canonical(&mut out);
        self.qty.encode_canonical(&mut out);
        self.support.encode_canonical(&mut out);
        self.additivity.encode_canonical(&mut out);
        self.repr.encode_canonical(&mut out);
        encode_epistemic_status(&self.epistemic, &mut out);
        encode_evidence_class(self.evidence, &mut out);
        out.push(self.color.tag());
        encode_knowledge_state(self.state, &mut out);
        match &self.absence {
            None => out.push(0),
            Some(a) => {
                out.push(1);
                a.encode_canonical(&mut out);
            }
        }
        match &self.uu {
            None => out.push(0),
            Some(u) => {
                out.push(1);
                u.encode_canonical(&mut out);
            }
        }
        self.validity.encode_canonical(&mut out);
        self.provenance.encode_canonical(&mut out);
        self.confidentiality.encode_canonical(&mut out);
        self.producer.encode_canonical(&mut out);
        match &self.forecast {
            None => out.push(0),
            Some(f) => {
                out.push(1);
                f.encode_canonical(&mut out);
            }
        }
        encode_temporal_stamp(&self.time, &mut out);
        out.push(self.determinism as u8);
        match &self.supersedes {
            None => out.push(0),
            Some(s) => {
                out.push(1);
                s.encode_canonical(&mut out);
            }
        }
        out
    }

    // ---- Read-only accessors (zero setters for computed fields!) ----

    #[must_use]
    pub const fn id(&self) -> ClaimId {
        self.id
    }

    #[must_use]
    pub fn world(&self) -> &WorldRef {
        &self.world
    }

    #[must_use]
    pub const fn subject(&self) -> SubjectRef {
        self.subject
    }

    #[must_use]
    pub fn measurand(&self) -> &MeasurandId {
        &self.measurand
    }

    #[must_use]
    pub fn family(&self) -> &MeasurandFamily {
        &self.family
    }

    #[must_use]
    pub fn qty(&self) -> &QtySpec {
        &self.qty
    }

    #[must_use]
    pub fn support(&self) -> &Support {
        &self.support
    }

    #[must_use]
    pub fn additivity(&self) -> &Additivity {
        &self.additivity
    }

    #[must_use]
    pub fn repr(&self) -> &Representation {
        &self.repr
    }

    #[must_use]
    pub fn epistemic(&self) -> &EpistemicStatus {
        &self.epistemic
    }

    #[must_use]
    pub const fn evidence(&self) -> EvidenceClass {
        self.evidence
    }

    #[must_use]
    pub const fn color(&self) -> Color {
        self.color
    }

    #[must_use]
    pub const fn state(&self) -> KnowledgeState {
        self.state
    }

    #[must_use]
    pub fn absence(&self) -> Option<&AbsenceClass> {
        self.absence.as_ref()
    }

    #[must_use]
    pub fn uu(&self) -> Option<&UuTerm> {
        self.uu.as_ref()
    }

    #[must_use]
    pub fn validity(&self) -> &Validity {
        &self.validity
    }

    #[must_use]
    pub fn provenance(&self) -> &ProvenanceNode {
        &self.provenance
    }

    #[must_use]
    pub fn confidentiality(&self) -> &ClaimConfidentiality {
        &self.confidentiality
    }

    #[must_use]
    pub fn producer(&self) -> &Producer {
        &self.producer
    }

    #[must_use]
    pub fn forecast(&self) -> Option<&ForecastId> {
        self.forecast.as_ref()
    }

    #[must_use]
    pub fn time(&self) -> &TemporalStamp {
        &self.time
    }

    #[must_use]
    pub const fn determinism(&self) -> DeterminismClass {
        self.determinism
    }

    #[must_use]
    pub const fn supersedes(&self) -> Option<ClaimId> {
        self.supersedes
    }
}

fn verify_wire_body_digest(wire: &FmtClaim1Wire) -> Result<(), ClaimRefusal> {
    let actual_digest = Digest32::blake3(&wire.body_bytes);
    if actual_digest != wire.body_digest {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::ForgedComputedField,
            "wire.body_digest",
            format!(
                "body bytes BLAKE3 {} disagrees with wire body_digest {}",
                actual_digest.to_hex(),
                wire.body_digest.to_hex()
            ),
        ));
    }
    if wire.claimed_id != ClaimId::from_digest(actual_digest) {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::ForgedComputedField,
            "wire.claimed_id",
            format!(
                "claimed_id {} disagrees with body BLAKE3 {}",
                wire.claimed_id.as_digest().to_hex(),
                actual_digest.to_hex()
            ),
        ));
    }
    Ok(())
}

fn verify_wire_against_rederived(
    wire: &FmtClaim1Wire,
    rederived: &Claim,
) -> Result<(), ClaimRefusal> {
    if wire.claimed_evidence != rederived.evidence {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::ForgedComputedField,
            "evidence",
            format!(
                "caller-set evidence {:?} disagrees with derived {:?}",
                wire.claimed_evidence, rederived.evidence
            ),
        ));
    }
    if wire.claimed_color != rederived.color {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::ForgedComputedField,
            "color",
            format!(
                "caller-set color {:?} disagrees with derived {:?}",
                wire.claimed_color, rederived.color
            ),
        ));
    }
    if wire.claimed_state != rederived.state {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::ForgedComputedField,
            "state",
            format!(
                "caller-set state {:?} disagrees with derived {:?}",
                wire.claimed_state, rederived.state
            ),
        ));
    }
    if !wire
        .claimed_confidentiality
        .dominates(&rederived.confidentiality)
    {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::ForgedComputedField,
            "confidentiality",
            "caller-set confidentiality fails to dominate derived parent join (NL-7)",
        ));
    }
    if wire.claimed_id != rederived.id || wire.body_bytes != rederived.canonical_body_bytes() {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::ForgedComputedField,
            "id",
            format!(
                "wire claim body/id {} disagrees with independently re-derived id {}",
                wire.claimed_id.as_digest().to_hex(),
                rederived.id.as_digest().to_hex()
            ),
        ));
    }
    Ok(())
}

fn validate_family_and_repr(
    world: &WorldRef,
    family: &MeasurandFamily,
    repr: &Representation,
    support: &Support,
    uu: Option<&UuTerm>,
) -> Result<(), ClaimRefusal> {
    match family {
        MeasurandFamily::Requirement { .. } => {
            if repr.is_numeric() {
                return Err(ClaimRefusal::with_field(
                    ClaimRefusalCode::RequirementAsNumber,
                    "repr",
                    "NL-15 (G-REQ): Requirement claim cannot carry a numeric representation",
                ));
            }
            if let Representation::Requirement(ReqView::Sim(_)) = repr
                && world.kind() != WorldKind::Sim
            {
                return Err(ClaimRefusal::with_field(
                    ClaimRefusalCode::ClaimWorldMismatch,
                    "repr.requirement",
                    "ADR-CLAIM-07: ReqView::Sim is valid only in WorldKind::Sim",
                ));
            }
        }
        MeasurandFamily::Counterfactual { branch } => {
            // §7.4: Counterfactual has a numeric value only as CRN-paired SealedWorld branch
            // OR Elicited with a FlipMargin; elsewhere refuses 496.
            if repr.is_numeric() {
                let sealed_crn = branch.crn_paired_sealed_world && support.unit.is_sealed_world();
                let flip_margin = matches!(uu, Some(UuTerm::FlipMargin { .. }));
                if !sealed_crn && !flip_margin {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::CounterfactualAsObserved,
                        "family.counterfactual",
                        "Counterfactual requires CRN-paired SealedWorld support or FlipMargin",
                    ));
                }
            }
        }
        _ => {
            if matches!(repr, Representation::Requirement(_)) {
                return Err(ClaimRefusal::with_field(
                    ClaimRefusalCode::MeasurandFamilyMix,
                    "repr",
                    "Representation::Requirement is admissible only on MeasurandFamily::Requirement",
                ));
            }
        }
    }
    Ok(())
}

fn derive_leaf_evidence(
    producer: &Producer,
    source_kind: LeafEvidenceSource,
    family: &MeasurandFamily,
) -> EvidenceClass {
    // ADR-CLAIM-05: Agent/LLM/Extraction producer ALWAYS yields Assertion!
    match producer {
        Producer::Agent { .. } => {
            return EvidenceClass::Assertion {
                source: AssertionSource::Agent,
            };
        }
        Producer::Extraction { .. } => {
            return EvidenceClass::Assertion {
                source: AssertionSource::Extraction,
            };
        }
        _ => {}
    }

    let raw = match source_kind {
        LeafEvidenceSource::MeasuredInstrument
        | LeafEvidenceSource::AuthenticatedRegisterLog
        | LeafEvidenceSource::SuppressedCell => EvidenceClass::Measured,
        LeafEvidenceSource::CalibratedModel {
            has_resolved_forecast: true,
        } => EvidenceClass::ModelledCalibrated,
        LeafEvidenceSource::CalibratedModel {
            has_resolved_forecast: false,
        }
        | LeafEvidenceSource::UncalibratedModel => EvidenceClass::ModelledUncalibrated,
        LeafEvidenceSource::ExpertElicited => EvidenceClass::Elicited,
        LeafEvidenceSource::TransferredAnalogue { aoa } => EvidenceClass::Transferred { aoa },
        LeafEvidenceSource::DeclaredAssumption => EvidenceClass::Assumed,
        LeafEvidenceSource::UnverifiedAssertion(src) => EvidenceClass::Assertion { source: src },
    };

    if family.is_scenario() {
        // Scenarios are at most Assumed / weakest assumption (NL-20).
        raw.meet(EvidenceClass::Assumed)
    } else {
        raw
    }
}

fn derive_leaf_state(
    repr: &Representation,
    absence: Option<&AbsenceClass>,
    epistemic: &EpistemicStatus,
    validity: &Validity,
    source_kind: LeafEvidenceSource,
    now: DcInstant,
) -> KnowledgeState {
    if matches!(source_kind, LeafEvidenceSource::SuppressedCell) {
        return KnowledgeState::Redacted;
    }
    if repr.is_refused() {
        return KnowledgeState::Indeterminate;
    }
    if let Some(abs) = absence {
        return abs.derived_knowledge_state(now);
    }
    if let Representation::Requirement(rv) = repr {
        return match rv {
            ReqView::Sim(Tri::Met { .. } | Tri::NotMet { .. }) => KnowledgeState::Known,
            ReqView::Sim(Tri::Indeterminate(_)) => KnowledgeState::Indeterminate,
            ReqView::Evidence(crate::measurand::EvidenceState::Current) => KnowledgeState::Known,
            ReqView::Evidence(crate::measurand::EvidenceState::Stale) => KnowledgeState::Stale,
            ReqView::Evidence(crate::measurand::EvidenceState::Missing) => KnowledgeState::Unknown,
            ReqView::Evidence(crate::measurand::EvidenceState::Conflicted) => {
                KnowledgeState::Conflicted
            }
            ReqView::Evidence(crate::measurand::EvidenceState::NotApplicable { .. }) => {
                KnowledgeState::NotApplicable
            }
        };
    }
    match epistemic {
        EpistemicStatus::KnownUnknown(_) | EpistemicStatus::UnmodelledBudget => {
            return KnowledgeState::Unknown;
        }
        EpistemicStatus::KnownKnown => {}
    }
    if validity.aoa == AoaStatus::Outside {
        return KnowledgeState::Unknown;
    }
    match repr {
        Representation::Projected { .. } | Representation::Category(_) => KnowledgeState::Known,
        Representation::Interval {
            kind: crate::measurand::IntervalKind::Enclosure,
            ..
        } => KnowledgeState::Known,
        _ => KnowledgeState::Estimated,
    }
}

fn encode_epistemic_status(status: &EpistemicStatus, out: &mut Vec<u8>) {
    out.extend_from_slice(&status.tag());
}

fn encode_evidence_class(ev: EvidenceClass, out: &mut Vec<u8>) {
    match ev {
        EvidenceClass::Measured => out.push(0),
        EvidenceClass::Derived => out.push(1),
        EvidenceClass::ModelledCalibrated => out.push(2),
        EvidenceClass::ModelledUncalibrated => out.push(3),
        EvidenceClass::Elicited => out.push(4),
        EvidenceClass::Transferred { aoa } => {
            out.push(5);
            out.push(match aoa {
                AoaStatus::Outside => 0,
                AoaStatus::NotAssessed => 1,
                AoaStatus::Inside => 2,
            });
        }
        EvidenceClass::Assumed => out.push(6),
        EvidenceClass::Assertion { source } => {
            out.push(7);
            out.push(match source {
                AssertionSource::Agent => 0,
                AssertionSource::Extraction => 1,
                AssertionSource::Issuer => 2,
                AssertionSource::Secondary => 3,
            });
        }
    }
}

fn encode_knowledge_state(st: KnowledgeState, out: &mut Vec<u8>) {
    out.push(match st {
        KnowledgeState::Known => 0,
        KnowledgeState::Estimated => 1,
        KnowledgeState::Unknown => 2,
        KnowledgeState::Conflicted => 3,
        KnowledgeState::Stale => 4,
        KnowledgeState::NotObservable => 5,
        KnowledgeState::Redacted => 6,
        KnowledgeState::Indeterminate => 7,
        KnowledgeState::NotApplicable => 8,
    });
}

fn encode_temporal_stamp(ts: &TemporalStamp, out: &mut Vec<u8>) {
    out.extend_from_slice(&ts.valid.lo().as_micros().to_le_bytes());
    out.extend_from_slice(&ts.valid.hi().as_micros().to_le_bytes());
    match ts.collected {
        None => out.push(0),
        Some(c) => {
            out.push(1);
            out.extend_from_slice(&c.as_micros().to_le_bytes());
        }
    }
    out.extend_from_slice(&ts.available.as_micros().to_le_bytes());
    encode_str(&ts.recorded.cell_id, out);
    out.extend_from_slice(&ts.recorded.seq.to_le_bytes());
    out.extend_from_slice(&ts.recorded.recorded_at.as_micros().to_le_bytes());
    match &ts.recorded.anchor_ref {
        None => out.push(0),
        Some(a) => {
            out.push(1);
            a.encode_canonical(out);
        }
    }
    match &ts.vintage {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            v.encode_canonical(out);
        }
    }
}
