//! Computable statutory law editions (`FMT-EDITION-1`), exact known-answer kernels,
//! reserved determinations (L2), and coverage guards (L3) (plan §24, §30.4–§30.5; `BD-046`).
//!
//! Layer `K` (rank 1): depends only on `fdcare-core` (S0) and `fdcare-claim` (K rank 0).
//! `Cx`-free, I/O-free, clock-free, zero floating-point types or operations, `#![forbid(unsafe_code)]`.
//!
//! # Compile-fail verification discipline (`INV-LAW-3`, `ADJ-9`)
//!
//! There is no path to [`edition::VerificationState::Verified`] except via a valid
//! [`edition::DistinctReview`] created by [`edition::DistinctReview::new`] (which refuses
//! `curator == verifier` with `FDCARE-REF-318`):
//!
//! ```compile_fail,E0451
//! use fdcare_core::acts::HumanId;
//! use fdcare_core::ids::Digest32;
//! use fdcare_core::time::DcInstant;
//! use fdcare_law::edition::{CoiDeclarationRef, DistinctReview, VerificationState, VerifierBasis};
//!
//! let forged = DistinctReview {
//!     curator: HumanId::mint(1),
//!     verifier: HumanId::mint(2),
//!     basis: VerifierBasis::Counsel,
//!     coi: CoiDeclarationRef::parse("COI-1").unwrap(),
//!     read_digest: Digest32::blake3(b"source"),
//!     verified_at: DcInstant::from_micros(0),
//! };
//! let _ = VerificationState::Verified(forged);
//! ```
//!
//! ```compile_fail,E0308
//! use fdcare_core::acts::HumanId;
//! use fdcare_law::edition::VerificationState;
//!
//! // Cannot bypass DistinctReview by passing a bare HumanId into Verified.
//! let _ = VerificationState::Verified(HumanId::mint(1));
//! ```
//!
//! ```compile_fail,E0616
//! use fdcare_core::acts::HumanId;
//! use fdcare_core::ids::Digest32;
//! use fdcare_core::time::DcInstant;
//! use fdcare_law::edition::{CoiDeclarationRef, DistinctReview, VerifierBasis};
//!
//! let mut rev = DistinctReview::new(
//!     HumanId::mint(1),
//!     HumanId::mint(2),
//!     VerifierBasis::Counsel,
//!     CoiDeclarationRef::parse("COI-1").unwrap(),
//!     Digest32::blake3(b"source"),
//!     DcInstant::from_micros(0),
//! ).unwrap();
//! rev.verifier = HumanId::mint(1);
//! ```

#![forbid(unsafe_code)]

pub mod coverage;
pub mod edition;
pub mod kernel;
pub mod reserved;

pub use coverage::{
    CoverageKey, CoverageMap, CoverageResolution, CoverageRow, CoverageSummary,
    FMT_COVERAGE_FORMAT, FMT_COVERAGE_SCHEMA, RESERVED_ACTS_TOPIC,
};
pub use edition::{
    AggregationGrain, CivilInterval, ClockSemanticsSpec, CoiDeclarationRef, CoverageGap,
    DistinctReview, Edition, EditionSet, EditionShowCard, EditionStatus, EvidenceRef,
    ExactParamValue, ExactParameter, ExactParameters, FMT_EDITION_FORMAT_V0, FMT_EDITION_FORMAT_V1,
    FMT_EDITION_SCHEMA_V0, FMT_EDITION_SCHEMA_V1, InputGrain, Jurisdiction, KatRef, LawRefusal,
    LawTopic, LawTraceEvent, LawTraceSink, NonEmpty, NullLawTraceSink, ParameterStatus, ReqOutcome,
    ReservedActRef, RuleAspect, SourceCitation, ThresholdBinding, VERIFIER_ROUTE_FIX_TEXT,
    VecLawTraceSink, VerificationState, VerifierBasis, WorldAdmission, decode_fmt_edition_1,
    edition_canonical_digest, encode_fmt_edition_1,
};
pub use kernel::{
    CancellationKind, PaymentAllocation, RoundingSiteTrace, TX_FI_154_CAS_BLAKE3,
    TX_FI_154_SOURCE_URL, TX_PRENEED_KERNEL_ID, TX_SYNTHETIC_EDITION_ID, TxPreneedComputation,
    TxPreneedEvaluation, TxPreneedQuery, build_tx_synthetic_preneed_edition,
    build_tx_synthetic_preneed_edition_from_registry, evaluate_tx_preneed, kat_dc_08_query,
    kat_dc_09_query, kat_dc_34_query, verify_tx_preneed_kats,
};
pub use reserved::{
    ApprovedRegistryDiff, LawReservedSlot, RegistryDiffSignature, ReservedGateAudit,
    ReservedLawLookup, ReservedLawRegistry, ReservedRegistryDiff, SignoffRole,
    approve_registry_diff, audit_basis_and_persona_rows, audit_uncl_not_legal_cited,
    basis_kind_label,
};
