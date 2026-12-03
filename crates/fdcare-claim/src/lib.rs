//! Epistemic claim algebra, measurand families, absence classes, UU terms, `NL-1..NL-20`
//! composition laws, claim guards, and L-05 lifted algebra modules (plan §7, §9.4, §11, §30.5).
//!
//! Layer `K` (rank 0): depends only on S0 (`fdcare-core`). Cx-free, std-only,
//! `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

pub mod absence;
pub mod claim;
pub mod envelope;
pub mod guards;
pub mod lift;
pub mod measurand;
pub mod noclaim;
pub mod refusal;
pub mod support;
pub mod uu;

pub use absence::{AbsenceClass, DEFAULT_A2_DECAY_DAYS};
pub use claim::{
    Authority, CalibrationFlag, Claim, ClaimConfidentiality, ClaimDecodeContext, ClaimDecodeError,
    ClaimView, Color, DerivedClaimInput, FMT_CLAIM_1_DOMAIN, FmtClaim1Wire, ForecastLedger,
    ForecastLedgerEntry, LeafClaimInput, LeafEvidenceSource, NotCalibReason, Producer,
    ProvenanceNode, SensitivityTier, TransformSpec, Validity,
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
pub use noclaim::{
    ALLOWLISTED_TECHNICAL_PHRASES, CANONICAL_DISCLAIMER, ExemptClass, ExemptHit,
    FLAGS_FALSE_GOLDEN_SCHEMA, FlagSpec, FlagViolationReason, FlagsFalseGolden,
    LexiconCheckReceipt, LexiconViolation, NO_CLAIM_FLAG_COUNT, NO_CLAIM_FLAG_KEYS,
    NO_CLAIM_FLAG_SPECS, NoClaimError, NoClaimFlags, NoClaimLexicon, TextSegment,
    canonical_disclaimer_digest, generate_flags_false_golden, render_flags_false_golden_json,
    verify_envelope_flags_json, verify_flags_false_golden, verify_flags_json,
};
pub use refusal::{ClaimRefusal, ClaimRefusalCode};
pub use support::{Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport, WeightKind};
pub use uu::UuTerm;
