//! Epistemic claim algebra, measurand families, absence classes, UU terms, `NL-1..NL-20`
//! composition laws, claim guards, and L-05 lifted algebra modules (plan §7, §9.4, §11, §30.5).
//!
//! Layer `K` (rank 0): depends only on S0 (`fdcare-core`). Cx-free, std-only,
//! `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

pub mod absence;
pub mod claim;
pub mod guards;
pub mod lift;
pub mod measurand;
pub mod refusal;
pub mod support;
pub mod uu;

pub use absence::{AbsenceClass, DEFAULT_A2_DECAY_DAYS};
pub use claim::{
    Authority, CalibrationFlag, Claim, ClaimConfidentiality, ClaimView, Color, DerivedClaimInput,
    FMT_CLAIM_1_DOMAIN, FmtClaim1Wire, ForecastLedger, ForecastLedgerEntry, LeafClaimInput,
    LeafEvidenceSource, NotCalibReason, Producer, ProvenanceNode, SensitivityTier, Validity,
};
pub use lift::epistemic::{
    AoaStatus, AssertionSource, EpistemicStatus, EvidenceClass, KnowledgeState,
};
pub use lift::label::WallId;
pub use lift::refclass::{RefClassId, RefClassRecord, RefClassRegistry};
pub use measurand::{
    AssignmentMechanism, AssignmentRecord, Bound, BranchSpec, CodeClass, DistSpec, EvidenceState,
    FamilyKind, IdentAssumption, Identification, IndetReason, InterferenceMap, IntervalKind,
    InterventionalEstimand, MeasurandFamily, PROBABILITY_SUM_TOLERANCE, PotentialOutcomeTarget,
    RegisteredRenderer, Representation, ReqView, Tri,
};
pub use refusal::{ClaimRefusal, ClaimRefusalCode};
pub use support::{Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport, WeightKind};
pub use uu::UuTerm;
