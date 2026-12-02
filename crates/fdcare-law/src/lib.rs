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
pub mod source_watch;

pub use coverage::{
    CoverageKey, CoverageMap, CoverageResolution, CoverageRow, CoverageSummary,
    FMT_COVERAGE_FORMAT, FMT_COVERAGE_SCHEMA, RESERVED_ACTS_TOPIC,
};
pub use edition::{
    AggregationGrain, AuditedEditionRow, CivilInterval, ClockSemanticsSpec, CoiDeclarationRef,
    CoverageGap, DistinctReview, Edition, EditionRowsAuditReport, EditionSet, EditionShowCard,
    EditionStatus, EvidenceRef, ExactParamValue, ExactParameter, ExactParameters,
    FMT_EDITION_FORMAT_V0, FMT_EDITION_FORMAT_V1, FMT_EDITION_SCHEMA_V0, FMT_EDITION_SCHEMA_V1,
    InputGrain, Jurisdiction, KatRef, LawRefusal, LawTopic, LawTraceEvent, LawTraceSink, NonEmpty,
    NullLawTraceSink, ParameterStatus, ReqOutcome, ReservedActRef, RowCitationInput, RuleAspect,
    SourceCitation, TX_HOLDING_EDITION_ID, TX_HS_193_CAS_BLAKE3, TX_HS_193_SOURCE_URL,
    TX_HS_711_CAS_BLAKE3, TX_HS_711_SOURCE_URL, TX_HS_716_CAS_BLAKE3, TX_HS_716_SOURCE_URL,
    TX_OC_154_CAS_BLAKE3, TX_OC_154_SOURCE_URL, TX_OC_651_CAS_BLAKE3, TX_OC_651_SOURCE_URL,
    TX_SIGNERS_EDITION_ID, TX_STATUTE_CURRENCY_CAS_BLAKE3, TX_TAC_7_25_UNREAD_CAS_BLAKE3,
    TX_TAC_22_201_203_UNREAD_CAS_BLAKE3, TX_TAC_25_181_4_UNREAD_CAS_BLAKE3, TX_WAITING_EDITION_ID,
    ThresholdBinding, VERIFIER_ROUTE_FIX_TEXT, VecLawTraceSink, VerificationState, VerifierBasis,
    WorldAdmission, audit_m0_edition_rows, build_tx_assumed_holding_edition,
    build_tx_synthetic_signers_edition, build_tx_synthetic_waiting_edition, decode_fmt_edition_1,
    edition_canonical_digest, encode_fmt_edition_1, no_path_to_verified_without_distinctreview,
};
pub use kernel::{
    CancellationKind, PARAM_CANCELLATION_PAYOUT_WITHIN_DAYS, PARAM_INSURANCE_FACE_EXCESS_CAP_RATE,
    PaymentAllocation, RoundingSiteTrace, TX_FI_154_CAS_BLAKE3, TX_FI_154_SOURCE_URL,
    TX_PRENEED_KERNEL_ID, TX_SYNTHETIC_EDITION_ID, TxPreneedComputation, TxPreneedEvaluation,
    TxPreneedQuery, build_all_tx_m0_editions, build_tx_synthetic_preneed_edition,
    build_tx_synthetic_preneed_edition_from_registry, evaluate_tx_preneed, kat_dc_08_query,
    kat_dc_09_query, kat_dc_34_query, verify_tx_preneed_kats,
};
pub use reserved::{
    ApprovedRegistryDiff, LawReservedSlot, RegistryDiffSignature, ReservedGateAudit,
    ReservedLawLookup, ReservedLawRegistry, ReservedRegistryDiff, SignoffRole,
    approve_registry_diff, audit_basis_and_persona_rows, audit_uncl_not_legal_cited,
    basis_kind_label,
};

pub use source_watch::{
    LawSourceCheck, LawSourceDiagnostic, LawSourceError, LawSourceReport, LawSourceRow,
    LawSourceSnapshot, LawSourceWatch,
};
