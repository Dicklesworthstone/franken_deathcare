//! Forecast registry (`FMT-FCST-1`), encapsulated [`ForecastAssessment`], `ADR-FCST-08`
//! [`NullContract`] validation, log-score `min_mass` refusal (`228`) with zero post-resolution
//! clipping, `CELL-FCST` append-only ledger persistence, and bit-identical [`ReplayKernel`]
//! projection (plan §10.5–§10.8; `BD-033`, `GATE-TAPE-01 (e)`).
//!
//! # Layer law (S1)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero `serde`, zero `asupersync`, zero direct
//! OS I/O (persists strictly through [`crate::ledger::Store`] + [`crate::ledger::LedgerWriter`]
//! in `CELL-FCST`), zero `HashMap` iteration feeding any digest (`BTreeMap`/`BTreeSet` only).
//!
//! # Compile-fail encapsulation proofs for [`ForecastAssessment`] (`INV-FCST-1`, `238`)
//!
//! [`ForecastAssessment`] carries computed `eligible`, `calibration`, and `lane_evidence`
//! strictly derived from a committed ledger record at a cut anchor. Callers can NEVER
//! construct, mutate, or override those computed fields:
//!
//! 1. Constructing [`ForecastAssessment`] directly via struct literal fails (`E0451`):
//!
//! ```compile_fail,E0451
//! use fdcare_core::ids::{AnchorRef, Digest32, ForecastId};
//! use fdcare_ledger::forecast::{CalibrationFlag, Eligibility, ForecastAssessment, LaneEvidence};
//!
//! fn forge_literal(
//!     fid: ForecastId,
//!     ev: LaneEvidence,
//!     cut: AnchorRef,
//!     rec: Digest32,
//! ) -> ForecastAssessment {
//!     ForecastAssessment {
//!         forecast_id: fid,
//!         eligible: Eligibility::Eligible,
//!         calibration: CalibrationFlag::Uncalibrated,
//!         lane_evidence: ev,
//!         cut_anchor: cut,
//!         record_digest: rec,
//!     }
//! }
//! ```
//!
//! 2. Mutating [`ForecastAssessment`] fields directly fails (`E0616`):
//!
//! ```compile_fail,E0616
//! use fdcare_ledger::forecast::{Eligibility, ForecastAssessment};
//!
//! fn mutate_field(a: &mut ForecastAssessment) {
//!     a.eligible = Eligibility::Eligible;
//! }
//! ```
//!
//! 3. Calling any setter on [`ForecastAssessment`] fails (`E0599`):
//!
//! ```compile_fail,E0599
//! use fdcare_ledger::forecast::{Eligibility, ForecastAssessment};
//!
//! fn call_setter(a: &mut ForecastAssessment) {
//!     a.set_eligible(Eligibility::Eligible);
//! }
//! ```
//!
//! 4. Positive control — deriving a [`ForecastAssessment`] via [`ForecastRegistry::assess_at_cut`]
//!    compiles cleanly and exposes read-only getters (proving the `compile_fail` blocks above
//!    fail strictly on their pinned rustc codes rather than broken imports):
//!
//! ```
//! use fdcare_core::ids::{
//!     AnchorEntry, AnchorRef, Digest32, MeasurandId, ModelFamilyId, WorldKind,
//! };
//! use fdcare_core::time::DcInstant;
//! use fdcare_ledger::forecast::{
//!     CutoffRule, Eligibility, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec,
//!     ForecastDistribution, ForecastPurpose, ForecastRecord, ForecastRegistry, GuaranteeScope,
//!     LambdaRange, LossTransform, NullContract, NullDirection, Principal, PrincipalKind, Ratio,
//!     RegistrationRule, ScoringRule, SegmentKey, SlotId, TestRegime, UpdateBlock,
//! };
//! use fdcare_ledger::ledger::{
//!     CellId, InMemoryFaultStore, LedgerWriter, NoopTraceSink, RecordTime,
//! };
//! use fdcare_ledger::tape::{QuestionId, Section10Lane};
//!
//! let mut store = InMemoryFaultStore::default();
//! let mut sink = NoopTraceSink;
//! let mut writer =
//!     LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink).unwrap();
//! let mut reg = ForecastRegistry::new(WorldKind::Sim);
//! let t_reg = DcInstant::from_secs(1_770_000_000).unwrap();
//! let t_cut = DcInstant::from_secs(1_770_086_400).unwrap();
//! let lane = Section10Lane::WonderProvisionalResidence;
//! let author = Principal::new(PrincipalKind::Baseline, "seasonal-naive").unwrap();
//! let record = ForecastRecord {
//!     question: QuestionId::parse("q-doc-01").unwrap(),
//!     slot: SlotId::parse("slot-2026-01").unwrap(),
//!     author: author.clone(),
//!     lane: lane.lane_id(),
//!     segment: SegmentKey {
//!         family: ModelFamilyId::mint("baseline-seasonal").unwrap(),
//!         estimand: "county-monthly-deaths".to_string(),
//!         lane: lane.lane_id(),
//!         region: "US-TX-48201".to_string(),
//!         horizon_days: 30,
//!         author,
//!     },
//!     measurand: MeasurandId::mint("deaths.provisional.residence").unwrap(),
//!     world: WorldKind::Sim,
//!     purpose: ForecastPurpose::Baseline {
//!         baseline_name: "seasonal-naive".to_string(),
//!     },
//!     test_regime: TestRegime::SequentialEProcess,
//!     registration_rule: RegistrationRule::Strict,
//!     cutoff_rule: CutoffRule::StrictValidStart(t_cut),
//!     outcome_rule: lane.default_outcome_rule(),
//!     scoring_rule: ScoringRule::Log {
//!         min_mass: Ratio::new(1, 100).unwrap(),
//!     },
//!     null_contract: NullContract {
//!         filtration: FiltrationSpec::conditional("F_{t-1}: prior releases & vintage tape")
//!             .unwrap(),
//!         direction: NullDirection::AtMost { mu0_ppm: 500_000 },
//!         update_block: UpdateBlock::new("county-month", 1).unwrap(),
//!         loss_transform: LossTransform::bounded("log-diff-scaled").unwrap(),
//!         lambda: LambdaRange::new(0, 500_000).unwrap(),
//!         scope: GuaranteeScope::SingleLane,
//!         allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest).unwrap(),
//!     },
//!     required_baselines: vec![],
//!     min_resolved_epochs_for_precision: 1,
//!     min_clusters_for_precision: 1,
//!     distribution: ForecastDistribution::categorical_ppm(vec![500_000, 500_000]).unwrap(),
//!     registered_at: t_reg,
//!     code_digest: Digest32::blake3(b"code-v1"),
//!     config_digest: Digest32::blake3(b"cfg-v1"),
//! };
//! let rt = RecordTime::new(t_reg.as_micros(), "sim-clock", 0).unwrap();
//! let committed = reg
//!     .register(&mut store, &mut writer, record, None, rt, &mut sink)
//!     .unwrap();
//! let cut_anchor = AnchorRef::from_anchor_entries(&[AnchorEntry::new(
//!     "CELL-FCST",
//!     committed.reg_seq,
//!     committed.reg_record_digest,
//! )
//! .unwrap()])
//! .unwrap();
//! let assessment = reg
//!     .assess_at_cut(&committed.forecast_id, cut_anchor, &mut sink)
//!     .unwrap();
//! assert_eq!(assessment.eligible(), &Eligibility::Eligible);
//! assert_eq!(assessment.forecast_id(), &committed.forecast_id);
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub use fdcare_claim::claim::{CalibrationFlag, NotCalibReason};
pub use fdcare_claim::measurand::{Bound, DistSpec, IntervalKind, Representation};
pub use fdcare_claim::support::{Support, SupportUnit, TemporalSupport};

use fdcare_core::ids::{
    AnchorRef, CalibRecordId, ClaimId, Digest32, ForecastId, MeasurandId, ModelFamilyId,
    VintageRef, VintageSplitId, WorldKind,
};
use fdcare_core::kernelctl::{DeterminismClass, KernelId};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::refusal::{
    Locator, RaiseContext, Refusal, RefusalBasis, RefusalCatalog, RefusalCode,
};
use fdcare_core::time::{DcInstant, MICROS_PER_DAY};

mod cut;
mod evidence;
pub mod kpi;
mod observation;
mod reopen;
mod scoring;

pub(crate) use observation::ForecastObservation;

pub use cut::ForecastScoringView;
pub use evidence::{CalibrationAssessment, LaneEvidence};

use crate::cas::MetadataContract;
use crate::ledger::{
    Anchor, AppendRequest, CellId, LedgerRecord, LedgerRefusal, LedgerTraceEvent, LedgerWriter,
    RecordKind, RecordTime, RegistrationPayload, ResolutionPayload, Store, TraceSink,
};
use crate::replay::ReplayKernel;
use crate::tape::{
    LaneId, OutcomeVintageRule, QuestionId, Resolution, ResolutionKind, StalenessMonitor,
    TapeEntryId, TapeRefusal, TapeRegistry, decode_digest32_le, decode_i64_le, decode_str_le,
    decode_u8_le, decode_u16_le, decode_u32_le, encode_str_le,
};

/// Canonical magic bytes for `FMT-FCST-1` (`ForecastRecord`, plan §10.6, §12.4).
pub const FMT_FCST_MAGIC: [u8; 4] = *b"FDFC";
/// Canonical version for `FMT-FCST-1` (`N = 1`).
pub const FMT_FCST_VERSION: u16 = 1;
/// Previous canonical version `N - 1` accepted by the `FMT-FCST-1` reader (ADR-LEDGER-03).
pub const FMT_FCST_VERSION_PREV: u16 = 0;

/// Canonical magic bytes for `FMT-WITN-1` (`CommittedWitness` on `CELL-FCST`).
pub const FMT_WITN_MAGIC: [u8; 4] = *b"FDWT";
/// Canonical version for `FMT-WITN-1`.
pub const FMT_WITN_VERSION: u16 = 1;

/// Canonical magic bytes for `FMT-FASM-1` wire-encoded [`ForecastAssessment`].
pub const FMT_FASM_MAGIC: [u8; 4] = *b"FDFA";
/// Derived-assessment wire version. Version 2 distinguishes unavailable evidence from zero.
pub const FMT_FASM_VERSION: u16 = 2;
/// Version 1 is parsed for verification only; its numeric claims must match recomputation.
pub const FMT_FASM_VERSION_PREV: u16 = 1;

/// Scale denominator for exact parts-per-million (`1_000_000` = `1.0`).
pub const PPM_SCALE: u32 = 1_000_000;
/// Scale denominator for basis points (`10_000` = `1.0`).
pub const BPS_SCALE: u16 = 10_000;

const FCST_RECORD_ID_DOMAIN: &[u8] = b"FDCARE-FMT-FCST-1-ID-V1\0";
const FCST_PROJ_DOMAIN: &[u8] = b"FDCARE-PROJ-FORECAST-REGISTRY-V1\0";

// ============================================================================
// Typed Forecast Refusals (exact codes & exits from registries/refusals.toml)
// ============================================================================

/// Typed refusal produced by the forecast registry, scoring, and assessment engine (plan §10.7).
///
/// Every code and exit code matches `registries/refusals.toml` and
/// `registries/refusal_families.toml` verbatim.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ForecastRefusal {
    /// `FDCARE-REF-220` (`UnregisteredForecast`, family `FCST`, exit `3`).
    UnregisteredForecast { target: String, detail: String },
    /// `FDCARE-REF-221` (`RegisteredAfterAvailability`, family `FCST`, exit `3`).
    RegisteredAfterAvailability {
        question: String,
        registered_upper_us: i64,
        cutoff_lower_us: i64,
        detail: String,
    },
    /// `FDCARE-REF-222` (`BaselineMissing`, family `FCST`, exit `3`).
    BaselineMissing {
        question: String,
        missing_baseline: String,
    },
    /// `FDCARE-REF-223` (`PrecisionPolicyUnmet`, family `FCST`, exit `3`).
    PrecisionPolicyUnmet {
        lane: String,
        required_epochs: u32,
        actual_epochs: u32,
        required_clusters: u32,
        actual_clusters: u32,
        detail: String,
    },
    /// `FDCARE-REF-224` (`HindcastAsProspective`, family `FCST`, exit `3`).
    HindcastAsProspective { question: String, split: String },
    /// `FDCARE-REF-225` (`UnwitnessedForGate`, family `FCST`, exit `3`).
    UnwitnessedForGate { forecast_id: String, detail: String },
    /// `FDCARE-REF-226` (`PooledAuthorsOrLanes`, family `FCST`, exit `3`).
    PooledAuthorsOrLanes { detail: String },
    /// `FDCARE-REF-227` (`MixedTestRegime`, family `FCST`, exit `3`).
    MixedTestRegime { question: String, detail: String },
    /// `FDCARE-REF-228` (`ScoreOutsideLossSpan`, family `FCST`, exit `3`).
    ScoreOutsideLossSpan { field: String, detail: String },
    /// `FDCARE-REF-229` (`SkillClaimWording`, family `FCST`, exit `3`).
    SkillClaimWording { detail: String },
    /// `FDCARE-REF-230` (`ForecastAmendmentForbidden`, family `STALE`, exit `6`).
    ForecastAmendmentForbidden {
        question: String,
        forecast_id: String,
        detail: String,
    },
    /// `FDCARE-REF-234` (`SourceStale`, family `STALE`, exit `6`).
    SourceStale {
        lane: String,
        source: String,
        detail: String,
    },
    /// `FDCARE-REF-238` (`ForgedComputedField`, family `VERIFY`, exit `8`).
    ForgedComputedField { field: String, detail: String },
    /// `FDCARE-REF-247` (`NullContractInvalid`, family `LEDGER`, exit `3`).
    NullContractInvalid { field: String, detail: String },
    /// `FDCARE-REF-248` (`NonCanonicalScalar`, family `LEDGER`, exit `3`).
    NonCanonicalScalar { field: String, detail: String },
    /// Propagated vintage tape refusal.
    Tape(TapeRefusal),
    /// Propagated ledger refusal.
    Ledger(LedgerRefusal),
}

impl ForecastRefusal {
    /// Catalogue numeric refusal code matching `registries/refusals.toml`.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::UnregisteredForecast { .. } => 220,
            Self::RegisteredAfterAvailability { .. } => 221,
            Self::BaselineMissing { .. } => 222,
            Self::PrecisionPolicyUnmet { .. } => 223,
            Self::HindcastAsProspective { .. } => 224,
            Self::UnwitnessedForGate { .. } => 225,
            Self::PooledAuthorsOrLanes { .. } => 226,
            Self::MixedTestRegime { .. } => 227,
            Self::ScoreOutsideLossSpan { .. } => 228,
            Self::SkillClaimWording { .. } => 229,
            Self::ForecastAmendmentForbidden { .. } => 230,
            Self::SourceStale { .. } => 234,
            Self::ForgedComputedField { .. } => 238,
            Self::NullContractInvalid { .. } => 247,
            Self::NonCanonicalScalar { .. } => 248,
            Self::Tape(inner) => inner.code(),
            Self::Ledger(inner) => inner.code(),
        }
    }

    /// Canonical refusal name matching `registries/refusals.toml`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::UnregisteredForecast { .. } => "UnregisteredForecast",
            Self::RegisteredAfterAvailability { .. } => "RegisteredAfterAvailability",
            Self::BaselineMissing { .. } => "BaselineMissing",
            Self::PrecisionPolicyUnmet { .. } => "PrecisionPolicyUnmet",
            Self::HindcastAsProspective { .. } => "HindcastAsProspective",
            Self::UnwitnessedForGate { .. } => "UnwitnessedForGate",
            Self::PooledAuthorsOrLanes { .. } => "PooledAuthorsOrLanes",
            Self::MixedTestRegime { .. } => "MixedTestRegime",
            Self::ScoreOutsideLossSpan { .. } => "ScoreOutsideLossSpan",
            Self::SkillClaimWording { .. } => "SkillClaimWording",
            Self::ForecastAmendmentForbidden { .. } => "ForecastAmendmentForbidden",
            Self::SourceStale { .. } => "SourceStale",
            Self::ForgedComputedField { .. } => "ForgedComputedField",
            Self::NullContractInvalid { .. } => "NullContractInvalid",
            Self::NonCanonicalScalar { .. } => "NonCanonicalScalar",
            Self::Tape(inner) => inner.name(),
            Self::Ledger(inner) => inner.name(),
        }
    }

    /// CLI exit code matching `registries/refusal_families.toml`.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::UnregisteredForecast { .. }
            | Self::RegisteredAfterAvailability { .. }
            | Self::BaselineMissing { .. }
            | Self::PrecisionPolicyUnmet { .. }
            | Self::HindcastAsProspective { .. }
            | Self::UnwitnessedForGate { .. }
            | Self::PooledAuthorsOrLanes { .. }
            | Self::MixedTestRegime { .. }
            | Self::ScoreOutsideLossSpan { .. }
            | Self::SkillClaimWording { .. }
            | Self::NullContractInvalid { .. }
            | Self::NonCanonicalScalar { .. } => 3,
            Self::ForecastAmendmentForbidden { .. } | Self::SourceStale { .. } => 6,
            Self::ForgedComputedField { .. } => 8,
            Self::Tape(inner) => inner.exit_code(),
            Self::Ledger(inner) => inner.exit_code(),
        }
    }

    /// Convert into an authoritative S0 [`Refusal`] minted from [`RefusalCatalog`].
    pub fn to_refusal(&self, catalog: &RefusalCatalog) -> Result<Refusal, String> {
        let code = RefusalCode::new(self.code())
            .ok_or_else(|| format!("invalid refusal code {}", self.code()))?;
        let locator = match self {
            Self::UnregisteredForecast { target, .. } => {
                Locator::resource("forecast", target.clone())
            }
            Self::RegisteredAfterAvailability { question, .. }
            | Self::BaselineMissing { question, .. }
            | Self::HindcastAsProspective { question, .. }
            | Self::MixedTestRegime { question, .. } => {
                Locator::resource("question", question.clone())
            }
            Self::PrecisionPolicyUnmet { lane, .. } => Locator::resource("lane", lane.clone()),
            Self::UnwitnessedForGate { forecast_id, .. }
            | Self::ForecastAmendmentForbidden { forecast_id, .. } => {
                Locator::resource("forecast", forecast_id.clone())
            }
            Self::PooledAuthorsOrLanes { .. } | Self::SkillClaimWording { .. } => {
                Locator::resource("cell", "CELL-FCST")
            }
            Self::ScoreOutsideLossSpan { field, .. }
            | Self::ForgedComputedField { field, .. }
            | Self::NullContractInvalid { field, .. }
            | Self::NonCanonicalScalar { field, .. } => {
                Locator::field("forecast", "record", field.clone())
            }
            Self::SourceStale { lane, source, .. } => {
                Locator::resource("tape-lane", format!("{lane}:{source}"))
            }
            Self::Tape(inner) => return inner.to_refusal(catalog),
            Self::Ledger(_) => Locator::resource("cell", "CELL-FCST"),
        };
        let basis = match self {
            Self::ForgedComputedField { field, .. } => RefusalBasis::EpistemicRule {
                rule: format!("FMT-FASM-1:{field}"),
            },
            _ => RefusalBasis::EpistemicRule {
                rule: format!("INV-FCST ({})", self.name()),
            },
        };
        catalog
            .raise(code, RaiseContext::new(self.to_string(), locator, basis))
            .map_err(|e| e.to_string())
    }
}

impl From<TapeRefusal> for ForecastRefusal {
    fn from(value: TapeRefusal) -> Self {
        match value {
            TapeRefusal::SourceStale {
                lane,
                source,
                detail,
            } => Self::SourceStale {
                lane,
                source,
                detail,
            },
            other => Self::Tape(other),
        }
    }
}

impl From<LedgerRefusal> for ForecastRefusal {
    fn from(value: LedgerRefusal) -> Self {
        match value {
            LedgerRefusal::UnregisteredForecast { question_id } => Self::UnregisteredForecast {
                target: question_id,
                detail: "no prior committed registration found on CELL-FCST".to_string(),
            },
            LedgerRefusal::RegisteredAfterAvailability {
                question_id,
                registered_upper_us,
                cutoff_lower_us,
            } => Self::RegisteredAfterAvailability {
                question: question_id,
                registered_upper_us,
                cutoff_lower_us,
                detail: "committed registration upper bound does not strictly precede cutoff"
                    .to_string(),
            },
            LedgerRefusal::ForecastAmendmentForbidden {
                question_id,
                forecast_id,
            } => Self::ForecastAmendmentForbidden {
                question: question_id,
                forecast_id,
                detail: "registered forecasts may never be edited or superseded".to_string(),
            },
            other => Self::Ledger(other),
        }
    }
}

impl fmt::Display for ForecastRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnregisteredForecast { target, detail } => {
                write!(
                    f,
                    "FDCARE-REF-220 UnregisteredForecast ({target}): {detail}"
                )
            }
            Self::RegisteredAfterAvailability {
                question,
                registered_upper_us,
                cutoff_lower_us,
                detail,
            } => write!(
                f,
                "FDCARE-REF-221 RegisteredAfterAvailability ({question}, reg_hi={registered_upper_us}us >= cut_lo={cutoff_lower_us}us): {detail}"
            ),
            Self::BaselineMissing {
                question,
                missing_baseline,
            } => write!(
                f,
                "FDCARE-REF-222 BaselineMissing ({question}): required baseline `{missing_baseline}` not registered"
            ),
            Self::PrecisionPolicyUnmet {
                lane,
                required_epochs,
                actual_epochs,
                required_clusters,
                actual_clusters,
                detail,
            } => write!(
                f,
                "FDCARE-REF-223 PrecisionPolicyUnmet ({lane}: epochs {actual_epochs}/{required_epochs}, clusters {actual_clusters}/{required_clusters}): {detail}"
            ),
            Self::HindcastAsProspective { question, split } => write!(
                f,
                "FDCARE-REF-224 HindcastAsProspective ({question}, split={split}): hindcasts admit models only"
            ),
            Self::UnwitnessedForGate {
                forecast_id,
                detail,
            } => write!(
                f,
                "FDCARE-REF-225 UnwitnessedForGate ({forecast_id}): {detail}"
            ),
            Self::PooledAuthorsOrLanes { detail } => {
                write!(f, "FDCARE-REF-226 PooledAuthorsOrLanes: {detail}")
            }
            Self::MixedTestRegime { question, detail } => {
                write!(f, "FDCARE-REF-227 MixedTestRegime ({question}): {detail}")
            }
            Self::ScoreOutsideLossSpan { field, detail } => {
                write!(f, "FDCARE-REF-228 ScoreOutsideLossSpan ({field}): {detail}")
            }
            Self::SkillClaimWording { detail } => {
                write!(f, "FDCARE-REF-229 SkillClaimWording: {detail}")
            }
            Self::ForecastAmendmentForbidden {
                question,
                forecast_id,
                detail,
            } => write!(
                f,
                "FDCARE-REF-230 ForecastAmendmentForbidden ({question}, {forecast_id}): {detail}"
            ),
            Self::SourceStale {
                lane,
                source,
                detail,
            } => write!(
                f,
                "FDCARE-REF-234 SourceStale (lane={lane}, source={source}): {detail}"
            ),
            Self::ForgedComputedField { field, detail } => {
                write!(f, "FDCARE-REF-238 ForgedComputedField ({field}): {detail}")
            }
            Self::NullContractInvalid { field, detail } => {
                write!(f, "FDCARE-REF-247 NullContractInvalid ({field}): {detail}")
            }
            Self::NonCanonicalScalar { field, detail } => {
                write!(f, "FDCARE-REF-248 NonCanonicalScalar ({field}): {detail}")
            }
            Self::Tape(inner) => write!(f, "{inner}"),
            Self::Ledger(inner) => write!(f, "{inner}"),
        }
    }
}

impl Error for ForecastRefusal {}

// ============================================================================
// Codec Validation Helpers
// ============================================================================

fn validate_nonempty_str(s: &str, field: &'static str) -> Result<(), ForecastRefusal> {
    if s.trim().is_empty() {
        return Err(ForecastRefusal::NonCanonicalScalar {
            field: field.to_string(),
            detail: "cannot be empty or whitespace-only".to_string(),
        });
    }
    if s.len() > 256 {
        return Err(ForecastRefusal::NonCanonicalScalar {
            field: field.to_string(),
            detail: format!("length {} exceeds max 256", s.len()),
        });
    }
    if s.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(ForecastRefusal::NonCanonicalScalar {
            field: field.to_string(),
            detail: "cannot contain ASCII control characters".to_string(),
        });
    }
    Ok(())
}

fn ensure_nonzero_digest(digest: Digest32, field: &'static str) -> Result<(), ForecastRefusal> {
    if *digest.as_bytes() == [0u8; 32] {
        return Err(ForecastRefusal::NonCanonicalScalar {
            field: field.to_string(),
            detail: "digest must be non-zero".to_string(),
        });
    }
    Ok(())
}

fn map_tape_decode(e: TapeRefusal) -> ForecastRefusal {
    match e {
        TapeRefusal::InvalidTapeRecord { field, detail } => {
            ForecastRefusal::NonCanonicalScalar { field, detail }
        }
        other => ForecastRefusal::from(other),
    }
}

// ============================================================================
// §10.6 Forecast Identifiers, Principals, Rules, Scoring, NullContract
// ============================================================================

/// Forecast slot identifier (combined with `(question, author)` for idempotent registration).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SlotId(String);

impl SlotId {
    pub fn parse(raw: impl Into<String>) -> Result<Self, ForecastRefusal> {
        let s = raw.into();
        validate_nonempty_str(&s, "slot_id")?;
        Ok(Self(s))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        encode_str_le(&self.0, out).map_err(map_tape_decode)
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (s, rest) = decode_str_le(input, "slot_id", 256).map_err(map_tape_decode)?;
        Ok((Self(s), rest))
    }
}

impl fmt::Display for SlotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Kind of forecast author principal (never pooled across authors, `226`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PrincipalKind {
    Model = 0,
    Agent = 1,
    Human = 2,
    Baseline = 3,
}

impl PrincipalKind {
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub fn from_tag(tag: u8) -> Result<Self, ForecastRefusal> {
        match tag {
            0 => Ok(Self::Model),
            1 => Ok(Self::Agent),
            2 => Ok(Self::Human),
            3 => Ok(Self::Baseline),
            other => Err(ForecastRefusal::NonCanonicalScalar {
                field: "principal.kind".to_string(),
                detail: format!("unknown PrincipalKind tag {other}"),
            }),
        }
    }
}

/// Forecast author identity (plan §10.6).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Principal {
    pub kind: PrincipalKind,
    pub id: String,
}

impl Principal {
    pub fn new(kind: PrincipalKind, id: impl Into<String>) -> Result<Self, ForecastRefusal> {
        let id = id.into();
        validate_nonempty_str(&id, "principal.id")?;
        Ok(Self { kind, id })
    }

    #[must_use]
    pub fn canonical_label(&self) -> String {
        let prefix = match self.kind {
            PrincipalKind::Model => "model",
            PrincipalKind::Agent => "agent",
            PrincipalKind::Human => "human",
            PrincipalKind::Baseline => "baseline",
        };
        format!("{prefix}:{}", self.id)
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        validate_nonempty_str(&self.id, "principal.id")?;
        out.push(self.kind.tag());
        encode_str_le(&self.id, out).map_err(map_tape_decode)
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) = decode_u8_le(input, "principal.kind").map_err(map_tape_decode)?;
        let kind = PrincipalKind::from_tag(tag)?;
        let (id, rest) = decode_str_le(rest, "principal.id", 256).map_err(map_tape_decode)?;
        Ok((Self { kind, id }, rest))
    }
}

/// Forecast segment identity key (plan §10.6; every score is stratified by segment/author/lane).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SegmentKey {
    pub family: ModelFamilyId,
    pub estimand: String,
    pub lane: LaneId,
    pub region: String,
    pub horizon_days: u32,
    pub author: Principal,
}

impl SegmentKey {
    pub fn validate(&self) -> Result<(), ForecastRefusal> {
        validate_nonempty_str(self.family.as_str(), "segment.family")?;
        validate_nonempty_str(&self.estimand, "segment.estimand")?;
        validate_nonempty_str(self.lane.as_str(), "segment.lane")?;
        validate_nonempty_str(&self.region, "segment.region")?;
        validate_nonempty_str(&self.author.id, "segment.author.id")?;
        Ok(())
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        self.validate()?;
        encode_str_le(self.family.as_str(), out).map_err(map_tape_decode)?;
        encode_str_le(&self.estimand, out).map_err(map_tape_decode)?;
        self.lane.encode_canonical(out).map_err(map_tape_decode)?;
        encode_str_le(&self.region, out).map_err(map_tape_decode)?;
        out.extend_from_slice(&self.horizon_days.to_le_bytes());
        self.author.encode_canonical(out)?;
        Ok(())
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (fam_s, rest) = decode_str_le(input, "segment.family", 256).map_err(map_tape_decode)?;
        let family =
            ModelFamilyId::mint(&fam_s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                field: "segment.family".to_string(),
                detail: e.to_string(),
            })?;
        let (estimand, rest) =
            decode_str_le(rest, "segment.estimand", 256).map_err(map_tape_decode)?;
        let (lane, rest) = LaneId::decode_canonical(rest).map_err(map_tape_decode)?;
        let (region, rest) = decode_str_le(rest, "segment.region", 256).map_err(map_tape_decode)?;
        let (horizon_days, rest) =
            decode_u32_le(rest, "segment.horizon_days").map_err(map_tape_decode)?;
        let (author, rest) = Principal::decode_canonical(rest)?;
        Ok((
            Self {
                family,
                estimand,
                lane,
                region,
                horizon_days,
                author,
            },
            rest,
        ))
    }
}

/// Detached witness receipt identifier (e.g., git signed tag or RFC 3161 TSA token digest).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct WitnessReceiptId(String);

impl WitnessReceiptId {
    pub fn parse(raw: impl Into<String>) -> Result<Self, ForecastRefusal> {
        let s = raw.into();
        validate_nonempty_str(&s, "witness_receipt_id")?;
        Ok(Self(s))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Conservative time-bound interval attested by an independent witness (`INV-FCST-6`).
///
/// Eligibility requires `accepted_hi < cutoff_lo` strictly; overlapping intervals
/// (`accepted_lo < cutoff_lo <= accepted_hi`) ALWAYS produce `Descriptive`, NEVER `Eligible`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WitnessTimeBound {
    pub receipt_id: WitnessReceiptId,
    pub accepted_lo: DcInstant,
    pub accepted_hi: DcInstant,
    pub detached_token_digest: Digest32,
    pub verified: bool,
}

impl WitnessTimeBound {
    pub fn validate(&self) -> Result<(), ForecastRefusal> {
        validate_nonempty_str(self.receipt_id.as_str(), "witness.receipt_id")?;
        ensure_nonzero_digest(self.detached_token_digest, "witness.detached_token_digest")?;
        if self.accepted_lo > self.accepted_hi {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "witness.interval".to_string(),
                detail: format!(
                    "witness accepted_lo {} > accepted_hi {}",
                    self.accepted_lo, self.accepted_hi
                ),
            });
        }
        Ok(())
    }

    /// Encode canonical `FMT-WITN-1` payload bound to `forecast_id`.
    pub fn encode_committed_bytes(
        &self,
        forecast_id: &ForecastId,
    ) -> Result<Vec<u8>, ForecastRefusal> {
        self.validate()?;
        let mut out = Vec::with_capacity(128);
        out.extend_from_slice(&FMT_WITN_MAGIC);
        out.extend_from_slice(&FMT_WITN_VERSION.to_le_bytes());
        encode_str_le(forecast_id.as_str(), &mut out).map_err(map_tape_decode)?;
        encode_str_le(self.receipt_id.as_str(), &mut out).map_err(map_tape_decode)?;
        out.extend_from_slice(&self.accepted_lo.as_micros().to_le_bytes());
        out.extend_from_slice(&self.accepted_hi.as_micros().to_le_bytes());
        self.detached_token_digest.encode_canonical(&mut out);
        out.push(u8::from(self.verified));
        Ok(out)
    }

    /// Decode canonical `FMT-WITN-1` payload, returning `(ForecastId, WitnessTimeBound)`.
    pub fn decode_committed_bytes(input: &[u8]) -> Result<(ForecastId, Self), ForecastRefusal> {
        if input.len() < 6 || input[0..4] != FMT_WITN_MAGIC {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "fmt_witn_magic".to_string(),
                detail: "invalid FMT-WITN-1 magic (expected FDWT)".to_string(),
            });
        }
        let (ver, rest) =
            decode_u16_le(&input[4..], "fmt_witn_version").map_err(map_tape_decode)?;
        if ver != FMT_WITN_VERSION {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "fmt_witn_version".to_string(),
                detail: format!("unsupported FMT-WITN-1 version {ver}"),
            });
        }
        let (fid_s, rest) =
            decode_str_le(rest, "witness.forecast_id", 256).map_err(map_tape_decode)?;
        let forecast_id =
            ForecastId::mint(&fid_s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                field: "witness.forecast_id".to_string(),
                detail: e.to_string(),
            })?;
        let (rid_s, rest) =
            decode_str_le(rest, "witness.receipt_id", 256).map_err(map_tape_decode)?;
        let (lo_us, rest) = decode_i64_le(rest, "witness.accepted_lo").map_err(map_tape_decode)?;
        let (hi_us, rest) = decode_i64_le(rest, "witness.accepted_hi").map_err(map_tape_decode)?;
        let (tok, rest) =
            decode_digest32_le(rest, "witness.detached_token_digest").map_err(map_tape_decode)?;
        let (ver_flag, rest) = decode_u8_le(rest, "witness.verified").map_err(map_tape_decode)?;
        let verified = match ver_flag {
            0 => false,
            1 => true,
            other => {
                return Err(ForecastRefusal::NonCanonicalScalar {
                    field: "witness.verified".to_string(),
                    detail: format!("invalid boolean tag {other}"),
                });
            }
        };
        if !rest.is_empty() {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "witness.trailing".to_string(),
                detail: format!("{} unexpected trailing byte(s)", rest.len()),
            });
        }
        let wb = Self {
            receipt_id: WitnessReceiptId(rid_s),
            accepted_lo: DcInstant::from_micros(lo_us),
            accepted_hi: DcInstant::from_micros(hi_us),
            detached_token_digest: tok,
            verified,
        };
        wb.validate()?;
        Ok((forecast_id, wb))
    }
}

/// Registration timing policy (`Strict` before valid-time start vs `Availability` before release).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RegistrationRule {
    Strict = 0,
    Availability = 1,
}

impl RegistrationRule {
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub fn from_tag(tag: u8) -> Result<Self, ForecastRefusal> {
        match tag {
            0 => Ok(Self::Strict),
            1 => Ok(Self::Availability),
            other => Err(ForecastRefusal::NonCanonicalScalar {
                field: "registration_rule".to_string(),
                detail: format!("unknown RegistrationRule tag {other}"),
            }),
        }
    }
}

/// Cutoff rule governing prospective eligibility (`INV-FCST-1`, `INV-FCST-6`, `GATE-TAPE-01 (e)`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CutoffRule {
    /// Strict cutoff: registration upper bound MUST strictly precede `valid_start`.
    StrictValidStart(DcInstant),
    /// Availability cutoff: registration upper bound MUST strictly precede `lower_bound` AND
    /// the author must attest non-access to unreleased data.
    AvailabilityLowerBound {
        lower_bound: DcInstant,
        author_non_access_attested: bool,
    },
}

impl CutoffRule {
    /// Lower bound of the cutoff window (registration upper bound MUST be `< lower_bound()`).
    #[must_use]
    pub const fn lower_bound(&self) -> DcInstant {
        match *self {
            Self::StrictValidStart(t) | Self::AvailabilityLowerBound { lower_bound: t, .. } => t,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match *self {
            Self::StrictValidStart(t) => {
                out.push(0);
                out.extend_from_slice(&t.as_micros().to_le_bytes());
            }
            Self::AvailabilityLowerBound {
                lower_bound,
                author_non_access_attested,
            } => {
                out.push(1);
                out.extend_from_slice(&lower_bound.as_micros().to_le_bytes());
                out.push(u8::from(author_non_access_attested));
            }
        }
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) = decode_u8_le(input, "cutoff_rule.tag").map_err(map_tape_decode)?;
        match tag {
            0 => {
                let (us, rest) = decode_i64_le(rest, "cutoff_rule.strict_valid_start")
                    .map_err(map_tape_decode)?;
                Ok((Self::StrictValidStart(DcInstant::from_micros(us)), rest))
            }
            1 => {
                let (us, rest) =
                    decode_i64_le(rest, "cutoff_rule.lower_bound").map_err(map_tape_decode)?;
                let (att, rest) = decode_u8_le(rest, "cutoff_rule.non_access_attested")
                    .map_err(map_tape_decode)?;
                let author_non_access_attested = match att {
                    0 => false,
                    1 => true,
                    other => {
                        return Err(ForecastRefusal::NonCanonicalScalar {
                            field: "cutoff_rule.non_access_attested".to_string(),
                            detail: format!("invalid boolean tag {other}"),
                        });
                    }
                };
                Ok((
                    Self::AvailabilityLowerBound {
                        lower_bound: DcInstant::from_micros(us),
                        author_non_access_attested,
                    },
                    rest,
                ))
            }
            other => Err(ForecastRefusal::NonCanonicalScalar {
                field: "cutoff_rule.tag".to_string(),
                detail: format!("unknown CutoffRule tag {other}"),
            }),
        }
    }
}

/// Exact rational probability floor `num / den` strictly inside `(0, 1)` (plan §10.6).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Ratio {
    pub num: u64,
    pub den: u64,
}

impl Ratio {
    /// Construct a validated rational strictly inside `(0, 1)`.
    pub fn new(num: u64, den: u64) -> Result<Self, ForecastRefusal> {
        if den == 0 || num == 0 || num >= den {
            return Err(ForecastRefusal::ScoreOutsideLossSpan {
                field: "ratio".to_string(),
                detail: format!("Ratio must satisfy 0 < num < den, got {num}/{den}"),
            });
        }
        Ok(Self { num, den })
    }

    /// Exact integer cross-multiplication comparison: returns `true` iff `prob_ppm / 1_000_000 >= num / den`.
    #[must_use]
    pub fn allows_prob_ppm(self, prob_ppm: u32) -> bool {
        let lhs = u128::from(prob_ppm) * u128::from(self.den);
        let rhs = u128::from(self.num) * u128::from(PPM_SCALE);
        lhs >= rhs
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.num.to_le_bytes());
        out.extend_from_slice(&self.den.to_le_bytes());
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        if input.len() < 16 {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "ratio".to_string(),
                detail: "unexpected EOF reading Ratio".to_string(),
            });
        }
        let num = u64::from_le_bytes([
            input[0], input[1], input[2], input[3], input[4], input[5], input[6], input[7],
        ]);
        let den = u64::from_le_bytes([
            input[8], input[9], input[10], input[11], input[12], input[13], input[14], input[15],
        ]);
        let r = Self::new(num, den)?;
        Ok((r, &input[16..]))
    }
}

/// Bounded loss span `[lo_ppm, hi_ppm]` required by bounded betting e-processes (`228`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LossSpan {
    pub lo_ppm: i64,
    pub hi_ppm: i64,
}

impl LossSpan {
    pub fn new(lo_ppm: i64, hi_ppm: i64) -> Result<Self, ForecastRefusal> {
        if lo_ppm >= hi_ppm {
            return Err(ForecastRefusal::ScoreOutsideLossSpan {
                field: "loss_span".to_string(),
                detail: format!("LossSpan requires lo_ppm < hi_ppm, got [{lo_ppm}, {hi_ppm}]"),
            });
        }
        Ok(Self { lo_ppm, hi_ppm })
    }

    #[must_use]
    pub const fn contains_ppm(self, val_ppm: i64) -> bool {
        val_ppm >= self.lo_ppm && val_ppm <= self.hi_ppm
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.lo_ppm.to_le_bytes());
        out.extend_from_slice(&self.hi_ppm.to_le_bytes());
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (lo_ppm, rest) = decode_i64_le(input, "loss_span.lo_ppm").map_err(map_tape_decode)?;
        let (hi_ppm, rest) = decode_i64_le(rest, "loss_span.hi_ppm").map_err(map_tape_decode)?;
        let span = Self::new(lo_ppm, hi_ppm)?;
        Ok((span, rest))
    }
}

/// Proper scoring rule declared at registration time (plan §10.6).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ScoringRule {
    Crps {
        span: LossSpan,
    },
    Wis {
        levels_bps: Vec<u16>,
    },
    Interval {
        level_bps: u16,
    },
    /// Proper log score with pre-registered minimum admissible probability mass `min_mass`.
    /// Any admissible outcome with mass `< min_mass` is REFUSED at registration (`228`);
    /// zero post-resolution clipping is ever applied!
    Log {
        min_mass: Ratio,
    },
    Brier,
}

impl ScoringRule {
    pub fn validate(&self) -> Result<(), ForecastRefusal> {
        match self {
            Self::Crps { span } => {
                LossSpan::new(span.lo_ppm, span.hi_ppm)?;
                Ok(())
            }
            Self::Wis { levels_bps } => {
                if !(1..=1024).contains(&levels_bps.len()) {
                    return Err(ForecastRefusal::ScoreOutsideLossSpan {
                        field: "scoring_rule.wis.levels_bps".to_string(),
                        detail: "WIS levels_bps requires 1..=1024 levels".to_string(),
                    });
                }
                let mut prev = 0u16;
                for &lvl in levels_bps {
                    if lvl == 0 || lvl >= BPS_SCALE || lvl <= prev {
                        return Err(ForecastRefusal::ScoreOutsideLossSpan {
                            field: "scoring_rule.wis.levels_bps".to_string(),
                            detail: format!(
                                "WIS levels_bps must be strictly increasing in 1..=9999, got {lvl}"
                            ),
                        });
                    }
                    prev = lvl;
                }
                Ok(())
            }
            Self::Interval { level_bps } => {
                if *level_bps == 0 || *level_bps >= BPS_SCALE {
                    return Err(ForecastRefusal::ScoreOutsideLossSpan {
                        field: "scoring_rule.interval.level_bps".to_string(),
                        detail: format!("Interval level_bps={level_bps} outside 1..=9999"),
                    });
                }
                Ok(())
            }
            Self::Log { min_mass } => {
                Ratio::new(min_mass.num, min_mass.den)?;
                Ok(())
            }
            Self::Brier => Ok(()),
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        self.validate()?;
        match self {
            Self::Crps { span } => {
                out.push(0);
                span.encode_canonical(out);
            }
            Self::Wis { levels_bps } => {
                out.push(1);
                let len = u32::try_from(levels_bps.len()).unwrap_or(u32::MAX);
                out.extend_from_slice(&len.to_le_bytes());
                for &lvl in levels_bps {
                    out.extend_from_slice(&lvl.to_le_bytes());
                }
            }
            Self::Interval { level_bps } => {
                out.push(2);
                out.extend_from_slice(&level_bps.to_le_bytes());
            }
            Self::Log { min_mass } => {
                out.push(3);
                min_mass.encode_canonical(out);
            }
            Self::Brier => out.push(4),
        }
        Ok(())
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) = decode_u8_le(input, "scoring_rule.tag").map_err(map_tape_decode)?;
        let (rule, rest) = match tag {
            0 => {
                let (span, rest) = LossSpan::decode_canonical(rest)?;
                (Self::Crps { span }, rest)
            }
            1 => {
                let (len, mut rest) =
                    decode_u32_le(rest, "scoring_rule.wis.len").map_err(map_tape_decode)?;
                let len = len as usize;
                if len == 0 || len > 1024 {
                    return Err(ForecastRefusal::ScoreOutsideLossSpan {
                        field: "scoring_rule.wis.len".to_string(),
                        detail: format!("WIS level count {len} outside 1..=1024"),
                    });
                }
                let mut levels_bps = Vec::with_capacity(len);
                for _ in 0..len {
                    let (lvl, next) =
                        decode_u16_le(rest, "scoring_rule.wis.level").map_err(map_tape_decode)?;
                    levels_bps.push(lvl);
                    rest = next;
                }
                (Self::Wis { levels_bps }, rest)
            }
            2 => {
                let (level_bps, rest) =
                    decode_u16_le(rest, "scoring_rule.interval.level").map_err(map_tape_decode)?;
                (Self::Interval { level_bps }, rest)
            }
            3 => {
                let (min_mass, rest) = Ratio::decode_canonical(rest)?;
                (Self::Log { min_mass }, rest)
            }
            4 => (Self::Brier, rest),
            other => {
                return Err(ForecastRefusal::NonCanonicalScalar {
                    field: "scoring_rule.tag".to_string(),
                    detail: format!("unknown ScoringRule tag {other}"),
                });
            }
        };
        rule.validate()?;
        Ok((rule, rest))
    }
}

// ============================================================================
// ADR-FCST-08 NullContract (refusal 247 NullContractInvalid, exit 3)
// ============================================================================

/// Filtration declaration for `NullContract` (`ADR-FCST-08`).
///
/// A marginal-mean-only declaration is NEVER valid for sequential e-processes (`247`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FiltrationSpec {
    /// Proper conditional filtration `E[X_t | F_{t-1}]` naming its conditioning sigma-field.
    ConditionalPredictable { conditioning_set: String },
    /// Invalid marginal-mean-only hypothesis (always refused by `NullContract::validate` with `247`).
    MarginalMeanOnly,
}

impl FiltrationSpec {
    pub fn conditional(conditioning_set: impl Into<String>) -> Result<Self, ForecastRefusal> {
        let s = conditioning_set.into();
        validate_nonempty_str(&s, "null_contract.filtration.conditioning_set")?;
        Ok(Self::ConditionalPredictable {
            conditioning_set: s,
        })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        match self {
            Self::ConditionalPredictable { conditioning_set } => {
                out.push(0);
                encode_str_le(conditioning_set, out).map_err(map_tape_decode)
            }
            Self::MarginalMeanOnly => {
                out.push(1);
                Ok(())
            }
        }
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) =
            decode_u8_le(input, "null_contract.filtration.tag").map_err(map_tape_decode)?;
        match tag {
            0 => {
                let (s, rest) = decode_str_le(rest, "null_contract.filtration", 256)
                    .map_err(map_tape_decode)?;
                Ok((
                    Self::ConditionalPredictable {
                        conditioning_set: s,
                    },
                    rest,
                ))
            }
            1 => Ok((Self::MarginalMeanOnly, rest)),
            other => Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.filtration".to_string(),
                detail: format!("unknown FiltrationSpec tag {other}"),
            }),
        }
    }
}

/// Conditional null direction (`ADR-FCST-08`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum NullDirection {
    /// Two-sided `E[X_t | F_{t-1}] = mu0` (requires `lambda.min_ppm < 0 < lambda.max_ppm`).
    Equality { mu0_ppm: i64 },
    /// Upper one-sided `E[X_t | F_{t-1}] <= mu0` (requires `0 <= lambda.min_ppm < lambda.max_ppm`).
    AtMost { mu0_ppm: i64 },
    /// Lower one-sided `E[X_t | F_{t-1}] >= mu0` (requires `lambda.min_ppm < lambda.max_ppm <= 0`).
    AtLeast { mu0_ppm: i64 },
}

impl NullDirection {
    #[must_use]
    pub const fn mu0_ppm(self) -> i64 {
        match self {
            Self::Equality { mu0_ppm } | Self::AtMost { mu0_ppm } | Self::AtLeast { mu0_ppm } => {
                mu0_ppm
            }
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match *self {
            Self::Equality { mu0_ppm } => {
                out.push(0);
                out.extend_from_slice(&mu0_ppm.to_le_bytes());
            }
            Self::AtMost { mu0_ppm } => {
                out.push(1);
                out.extend_from_slice(&mu0_ppm.to_le_bytes());
            }
            Self::AtLeast { mu0_ppm } => {
                out.push(2);
                out.extend_from_slice(&mu0_ppm.to_le_bytes());
            }
        }
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) =
            decode_u8_le(input, "null_contract.direction.tag").map_err(map_tape_decode)?;
        let (mu0_ppm, rest) =
            decode_i64_le(rest, "null_contract.direction.mu0_ppm").map_err(map_tape_decode)?;
        match tag {
            0 => Ok((Self::Equality { mu0_ppm }, rest)),
            1 => Ok((Self::AtMost { mu0_ppm }, rest)),
            2 => Ok((Self::AtLeast { mu0_ppm }, rest)),
            other => Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.direction".to_string(),
                detail: format!("unknown NullDirection tag {other}"),
            }),
        }
    }
}

/// Update block granularity for martingale updates (`ADR-FCST-08`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct UpdateBlock {
    pub block_kind: String,
    pub block_size_units: u32,
}

impl UpdateBlock {
    pub fn new(
        block_kind: impl Into<String>,
        block_size_units: u32,
    ) -> Result<Self, ForecastRefusal> {
        let block_kind = block_kind.into();
        validate_nonempty_str(&block_kind, "null_contract.update_block.kind")?;
        if block_size_units == 0 {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.update_block.block_size_units".to_string(),
                detail: "update block size must be >= 1".to_string(),
            });
        }
        Ok(Self {
            block_kind,
            block_size_units,
        })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        encode_str_le(&self.block_kind, out).map_err(map_tape_decode)?;
        out.extend_from_slice(&self.block_size_units.to_le_bytes());
        Ok(())
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (block_kind, rest) = decode_str_le(input, "null_contract.update_block.kind", 256)
            .map_err(map_tape_decode)?;
        let (block_size_units, rest) =
            decode_u32_le(rest, "null_contract.update_block.size").map_err(map_tape_decode)?;
        Ok((
            Self {
                block_kind,
                block_size_units,
            },
            rest,
        ))
    }
}

/// Bounded loss-difference transform feeding the e-process (`ADR-FCST-08`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LossTransform {
    pub name: String,
    pub bounded_0_1: bool,
}

impl LossTransform {
    pub fn bounded(name: impl Into<String>) -> Result<Self, ForecastRefusal> {
        let name = name.into();
        validate_nonempty_str(&name, "null_contract.loss_transform.name")?;
        Ok(Self {
            name,
            bounded_0_1: true,
        })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        encode_str_le(&self.name, out).map_err(map_tape_decode)?;
        out.push(u8::from(self.bounded_0_1));
        Ok(())
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (name, rest) = decode_str_le(input, "null_contract.loss_transform.name", 256)
            .map_err(map_tape_decode)?;
        let (b, rest) =
            decode_u8_le(rest, "null_contract.loss_transform.bounded").map_err(map_tape_decode)?;
        let bounded_0_1 = match b {
            0 => false,
            1 => true,
            other => {
                return Err(ForecastRefusal::NullContractInvalid {
                    field: "null_contract.loss_transform.bounded_0_1".to_string(),
                    detail: format!("invalid boolean tag {other}"),
                });
            }
        };
        Ok((Self { name, bounded_0_1 }, rest))
    }
}

/// Predictable betting domain `[min_ppm, max_ppm]` for `λ_t` (`ADR-FCST-08`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LambdaRange {
    pub min_ppm: i64,
    pub max_ppm: i64,
}

impl LambdaRange {
    pub fn new(min_ppm: i64, max_ppm: i64) -> Result<Self, ForecastRefusal> {
        if min_ppm >= max_ppm {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.lambda".to_string(),
                detail: format!(
                    "LambdaRange requires min_ppm < max_ppm, got [{min_ppm}, {max_ppm}]"
                ),
            });
        }
        Ok(Self { min_ppm, max_ppm })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.min_ppm.to_le_bytes());
        out.extend_from_slice(&self.max_ppm.to_le_bytes());
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (min_ppm, rest) =
            decode_i64_le(input, "null_contract.lambda.min").map_err(map_tape_decode)?;
        let (max_ppm, rest) =
            decode_i64_le(rest, "null_contract.lambda.max").map_err(map_tape_decode)?;
        Ok((Self { min_ppm, max_ppm }, rest))
    }
}

/// Guarantee scope of the error budget (`ADR-FCST-08`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum GuaranteeScope {
    SingleLane,
    CrossHorizonFamily { family_id: String },
}

impl GuaranteeScope {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        match self {
            Self::SingleLane => {
                out.push(0);
                Ok(())
            }
            Self::CrossHorizonFamily { family_id } => {
                validate_nonempty_str(family_id, "null_contract.scope.family_id")?;
                out.push(1);
                encode_str_le(family_id, out).map_err(map_tape_decode)
            }
        }
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) =
            decode_u8_le(input, "null_contract.scope.tag").map_err(map_tape_decode)?;
        match tag {
            0 => Ok((Self::SingleLane, rest)),
            1 => {
                let (family_id, rest) = decode_str_le(rest, "null_contract.scope.family_id", 256)
                    .map_err(map_tape_decode)?;
                Ok((Self::CrossHorizonFamily { family_id }, rest))
            }
            other => Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.scope".to_string(),
                detail: format!("unknown GuaranteeScope tag {other}"),
            }),
        }
    }
}

/// Multiple-testing / sequential error allocation rule (`ADR-FCST-08`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ErrorAllocationMethod {
    SingleTest = 0,
    EBh = 1,
    AlphaSpending = 2,
}

impl ErrorAllocationMethod {
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub fn from_tag(tag: u8) -> Result<Self, ForecastRefusal> {
        match tag {
            0 => Ok(Self::SingleTest),
            1 => Ok(Self::EBh),
            2 => Ok(Self::AlphaSpending),
            other => Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.allocation.method".to_string(),
                detail: format!("unknown ErrorAllocationMethod tag {other}"),
            }),
        }
    }
}

/// Error allocation budget (`alpha_bps` in `1..=5000`, `ADR-FCST-08`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ErrorAllocation {
    pub alpha_bps: u16,
    pub method: ErrorAllocationMethod,
}

impl ErrorAllocation {
    pub fn new(alpha_bps: u16, method: ErrorAllocationMethod) -> Result<Self, ForecastRefusal> {
        if alpha_bps == 0 || alpha_bps > 5_000 {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.allocation.alpha_bps".to_string(),
                detail: format!("alpha_bps={alpha_bps} outside 1..=5000"),
            });
        }
        Ok(Self { alpha_bps, method })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.alpha_bps.to_le_bytes());
        out.push(self.method.tag());
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (alpha_bps, rest) =
            decode_u16_le(input, "null_contract.allocation.alpha_bps").map_err(map_tape_decode)?;
        let (tag, rest) =
            decode_u8_le(rest, "null_contract.allocation.method").map_err(map_tape_decode)?;
        let method = ErrorAllocationMethod::from_tag(tag)?;
        Ok((Self { alpha_bps, method }, rest))
    }
}

/// Sequential hypothesis contract (`ADR-FCST-08`, plan §10.6).
///
/// Must declare a conditional filtration (never marginal-mean-only), direction matching the
/// sign of `lambda`, positive update block, bounded `[0, 1]` transform, and valid error allocation;
/// any violation refuses **`247 NullContractInvalid`** (exit `3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NullContract {
    pub filtration: FiltrationSpec,
    pub direction: NullDirection,
    pub update_block: UpdateBlock,
    pub loss_transform: LossTransform,
    pub lambda: LambdaRange,
    pub scope: GuaranteeScope,
    pub allocation: ErrorAllocation,
}

impl NullContract {
    /// Validate every `ADR-FCST-08` requirement, refusing `247 NullContractInvalid` on any gap.
    pub fn validate(&self) -> Result<(), ForecastRefusal> {
        match &self.filtration {
            FiltrationSpec::MarginalMeanOnly => {
                return Err(ForecastRefusal::NullContractInvalid {
                    field: "null_contract.filtration".to_string(),
                    detail: "marginal-mean-only null is invalid; declare a conditional filtration (ADR-FCST-08)"
                        .to_string(),
                });
            }
            FiltrationSpec::ConditionalPredictable { conditioning_set } => {
                if conditioning_set.trim().is_empty() {
                    return Err(ForecastRefusal::NullContractInvalid {
                        field: "null_contract.filtration".to_string(),
                        detail: "conditioning_set must be non-empty (ADR-FCST-08)".to_string(),
                    });
                }
            }
        }
        if self.update_block.block_kind.trim().is_empty() || self.update_block.block_size_units == 0
        {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.update_block".to_string(),
                detail: "update_block requires non-empty kind and size >= 1 (ADR-FCST-08)"
                    .to_string(),
            });
        }
        if self.loss_transform.name.trim().is_empty() || !self.loss_transform.bounded_0_1 {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.loss_transform".to_string(),
                detail: "loss_transform must name a [0, 1]-bounded transform (ADR-FCST-08)"
                    .to_string(),
            });
        }
        if self.lambda.min_ppm >= self.lambda.max_ppm {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.lambda".to_string(),
                detail: "lambda range requires min_ppm < max_ppm (ADR-FCST-08)".to_string(),
            });
        }
        // Check mu0 inside (0, 1) for bounded betting null.
        let mu0 = self.direction.mu0_ppm();
        if mu0 <= 0 || mu0 >= i64::from(PPM_SCALE) {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.direction.mu0_ppm".to_string(),
                detail: format!(
                    "mu0_ppm={mu0} must lie strictly inside (0, 1_000_000) (ADR-FCST-08)"
                ),
            });
        }
        // Enforce ADR-FCST-08 sign discipline between `direction` and `lambda`.
        match self.direction {
            NullDirection::AtMost { .. } => {
                if self.lambda.min_ppm < 0 || self.lambda.max_ppm <= 0 {
                    return Err(ForecastRefusal::NullContractInvalid {
                        field: "null_contract.lambda".to_string(),
                        detail: "AtMost null requires non-negative betting range 0 <= min_ppm < max_ppm (ADR-FCST-08)"
                            .to_string(),
                    });
                }
            }
            NullDirection::AtLeast { .. } => {
                if self.lambda.min_ppm >= 0 || self.lambda.max_ppm > 0 {
                    return Err(ForecastRefusal::NullContractInvalid {
                        field: "null_contract.lambda".to_string(),
                        detail: "AtLeast null requires non-positive betting range min_ppm < max_ppm <= 0 (ADR-FCST-08)"
                            .to_string(),
                    });
                }
            }
            NullDirection::Equality { .. } => {
                if self.lambda.min_ppm >= 0 || self.lambda.max_ppm <= 0 {
                    return Err(ForecastRefusal::NullContractInvalid {
                        field: "null_contract.lambda".to_string(),
                        detail: "Equality null requires two-sided betting range min_ppm < 0 < max_ppm (ADR-FCST-08)"
                            .to_string(),
                    });
                }
            }
        }
        // Every admitted bet must keep 1 + lambda * (x - mu0) nonnegative
        // for every x in [0, 1]. Sign checks alone do not ensure a valid e-process.
        let scale = i128::from(PPM_SCALE);
        if i128::from(self.lambda.min_ppm) * (scale - i128::from(mu0)) < -scale * scale
            || i128::from(self.lambda.max_ppm) * i128::from(mu0) > scale * scale
        {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.lambda".to_string(),
                detail:
                    "lambda range exceeds the nonnegative-wealth bounds for the declared null mean"
                        .to_string(),
            });
        }
        if self.allocation.alpha_bps == 0 || self.allocation.alpha_bps > 5_000 {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.allocation".to_string(),
                detail: format!(
                    "alpha_bps={} outside 1..=5000 (ADR-FCST-08)",
                    self.allocation.alpha_bps
                ),
            });
        }
        if let GuaranteeScope::CrossHorizonFamily { family_id } = &self.scope
            && family_id.trim().is_empty()
        {
            return Err(ForecastRefusal::NullContractInvalid {
                field: "null_contract.scope".to_string(),
                detail: "CrossHorizonFamily requires non-empty family_id (ADR-FCST-08)".to_string(),
            });
        }
        Ok(())
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        self.validate()?;
        self.filtration.encode_canonical(out)?;
        self.direction.encode_canonical(out);
        self.update_block.encode_canonical(out)?;
        self.loss_transform.encode_canonical(out)?;
        self.lambda.encode_canonical(out);
        self.scope.encode_canonical(out)?;
        self.allocation.encode_canonical(out);
        Ok(())
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (filtration, rest) = FiltrationSpec::decode_canonical(input)?;
        let (direction, rest) = NullDirection::decode_canonical(rest)?;
        let (update_block, rest) = UpdateBlock::decode_canonical(rest)?;
        let (loss_transform, rest) = LossTransform::decode_canonical(rest)?;
        let (lambda, rest) = LambdaRange::decode_canonical(rest)?;
        let (scope, rest) = GuaranteeScope::decode_canonical(rest)?;
        let (allocation, rest) = ErrorAllocation::decode_canonical(rest)?;
        let nc = Self {
            filtration,
            direction,
            update_block,
            loss_transform,
            lambda,
            scope,
            allocation,
        };
        nc.validate()?;
        Ok((nc, rest))
    }
}

// ============================================================================
// Probabilistic Forecast Distribution (zero float drift in canonical bytes)
// ============================================================================

/// Canonical probabilistic representation carried on a [`ForecastRecord`] (`ADR-FCST-01`).
///
/// Point-only outputs (`Representation::Projected`, `Category`, `Refused`) are refused (`248`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ForecastDistribution {
    /// Discrete categorical probability vector in exact parts-per-million summing to `1_000_000`.
    Categorical { probs_ppm: Vec<u32> },
    /// Strictly increasing quantile levels (`1..=9999` bps) with non-decreasing scaled values.
    Quantiles { pairs: Vec<(u16, i64)> },
    /// Predictive interval `[lo_ppm, hi_ppm]` at nominal coverage `level_bps` in `1..=9999`.
    Interval {
        lo_ppm: i64,
        hi_ppm: i64,
        level_bps: u16,
    },
    /// Closed Normal predictive distribution parameterized in exact scaled ppm (`std_dev_ppm > 0`).
    Normal { mean_ppm: i64, std_dev_ppm: u64 },
}

impl ForecastDistribution {
    /// Construct a validated categorical distribution in exact ppm summing to `1_000_000`.
    pub fn categorical_ppm(probs_ppm: Vec<u32>) -> Result<Self, ForecastRefusal> {
        let d = Self::Categorical { probs_ppm };
        d.validate()?;
        Ok(d)
    }

    /// Construct a binary categorical distribution `[p_ppm, 1_000_000 - p_ppm]`.
    pub fn binary_ppm(p_ppm: u32) -> Result<Self, ForecastRefusal> {
        if p_ppm > PPM_SCALE {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "distribution.binary_ppm".to_string(),
                detail: format!("p_ppm={p_ppm} exceeds 1_000_000"),
            });
        }
        Self::categorical_ppm(vec![p_ppm, PPM_SCALE - p_ppm])
    }

    /// Convert from an `fdcare-claim` [`Representation`], refusing point-only or non-canonical values.
    pub fn from_representation(repr: &Representation) -> Result<Self, ForecastRefusal> {
        repr.validate_fmt_scalar_1()
            .map_err(|e| ForecastRefusal::NonCanonicalScalar {
                field: "distribution.representation".to_string(),
                detail: e.to_string(),
            })?;
        match repr {
            Representation::Closed(DistSpec::Categorical { probs }) => {
                let mut ppm = Vec::with_capacity(probs.len());
                let mut sum: u64 = 0;
                for &p in probs {
                    let v = (p * f64::from(PPM_SCALE)).round() as u32;
                    sum += u64::from(v);
                    ppm.push(v);
                }
                if sum != u64::from(PPM_SCALE) {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.categorical".to_string(),
                        detail: format!(
                            "rounded categorical probabilities sum to {sum}ppm, expected 1_000_000"
                        ),
                    });
                }
                Self::categorical_ppm(ppm)
            }
            Representation::Closed(DistSpec::Normal { mean, std_dev }) => {
                let mean_ppm = (*mean * f64::from(PPM_SCALE)).round() as i64;
                let std_dev_ppm = (*std_dev * f64::from(PPM_SCALE)).round() as u64;
                let d = Self::Normal {
                    mean_ppm,
                    std_dev_ppm,
                };
                d.validate()?;
                Ok(d)
            }
            Representation::Quantiles(pairs) => {
                let scaled = pairs
                    .iter()
                    .map(|&(q, v)| (q, (v * f64::from(PPM_SCALE)).round() as i64))
                    .collect();
                let d = Self::Quantiles { pairs: scaled };
                d.validate()?;
                Ok(d)
            }
            Representation::Interval {
                lo: Bound::Finite(lo),
                hi: Bound::Finite(hi),
                kind:
                    IntervalKind::Credible { level_bps }
                    | IntervalKind::Confidence { level_bps, .. },
            } => {
                let d = Self::Interval {
                    lo_ppm: (*lo * f64::from(PPM_SCALE)).round() as i64,
                    hi_ppm: (*hi * f64::from(PPM_SCALE)).round() as i64,
                    level_bps: *level_bps,
                };
                d.validate()?;
                Ok(d)
            }
            _ => Err(ForecastRefusal::NonCanonicalScalar {
                field: "distribution.representation".to_string(),
                detail: "ADR-FCST-01 requires a probabilistic distribution (not point-only or non-numeric)"
                    .to_string(),
            }),
        }
    }

    /// Validate structural integrity (`248`).
    pub fn validate(&self) -> Result<(), ForecastRefusal> {
        match self {
            Self::Categorical { probs_ppm } => {
                if !(2..=4096).contains(&probs_ppm.len()) {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.categorical".to_string(),
                        detail: "Categorical forecast requires 2..=4096 admissible outcomes"
                            .to_string(),
                    });
                }
                let sum: u64 = probs_ppm.iter().map(|&p| u64::from(p)).sum();
                if sum != u64::from(PPM_SCALE) {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.categorical".to_string(),
                        detail: format!("categorical probs sum to {sum}ppm, expected 1_000_000"),
                    });
                }
                Ok(())
            }
            Self::Quantiles { pairs } => {
                if !(1..=4096).contains(&pairs.len()) {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.quantiles".to_string(),
                        detail: "Quantiles require 1..=4096 pairs".to_string(),
                    });
                }
                let mut prev_q = 0u16;
                let mut prev_v: Option<i64> = None;
                for &(q, v) in pairs {
                    if q == 0 || q >= BPS_SCALE || q <= prev_q {
                        return Err(ForecastRefusal::NonCanonicalScalar {
                            field: "distribution.quantiles".to_string(),
                            detail: format!(
                                "quantile levels must strictly increase in 1..=9999, got {q}"
                            ),
                        });
                    }
                    if let Some(pv) = prev_v
                        && v < pv
                    {
                        return Err(ForecastRefusal::NonCanonicalScalar {
                            field: "distribution.quantiles".to_string(),
                            detail: format!("quantile values must be non-decreasing ({v} < {pv})"),
                        });
                    }
                    prev_q = q;
                    prev_v = Some(v);
                }
                Ok(())
            }
            Self::Interval {
                lo_ppm,
                hi_ppm,
                level_bps,
            } => {
                if lo_ppm > hi_ppm {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.interval".to_string(),
                        detail: format!("interval lo_ppm {lo_ppm} > hi_ppm {hi_ppm}"),
                    });
                }
                if *level_bps == 0 || *level_bps >= BPS_SCALE {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.interval.level_bps".to_string(),
                        detail: format!("level_bps={level_bps} outside 1..=9999"),
                    });
                }
                Ok(())
            }
            Self::Normal { std_dev_ppm, .. } => {
                if *std_dev_ppm == 0 {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.normal.std_dev_ppm".to_string(),
                        detail: "Normal std_dev_ppm must be > 0".to_string(),
                    });
                }
                Ok(())
            }
        }
    }

    /// Validate the distribution/rule contract before registration (`228`).
    ///
    /// No scoring rule is silently replaced by another. WIS requires the registered
    /// median and central quantiles; interval scores require their exact coverage.
    pub fn validate_against_scoring_rule(&self, rule: &ScoringRule) -> Result<(), ForecastRefusal> {
        scoring::validate(self, rule)
    }

    /// Score a realized category using its registered log, Brier, or ordered-category CRPS rule.
    /// Arithmetic is integer/fixed-point and rounds once to ppm; losses are never clipped.
    pub fn score_categorical_outcome(
        &self,
        outcome_index: usize,
        rule: &ScoringRule,
    ) -> Result<i64, ForecastRefusal> {
        scoring::categorical(self, outcome_index, rule)
    }

    /// Score a numeric observation in the same scaled microunits as this forecast.
    ///
    /// Supports interval scores and WIS through the shared exact rational kernels.
    /// Source resolution derives these values from an authenticated operator capture;
    /// this pure kernel alone makes no provenance or eligibility claim.
    pub fn score_numeric_outcome(
        &self,
        outcome_ppm: i64,
        rule: &ScoringRule,
    ) -> Result<i64, ForecastRefusal> {
        scoring::numeric(self, outcome_ppm, rule)
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        self.validate()?;
        match self {
            Self::Categorical { probs_ppm } => {
                out.push(0);
                let len = u32::try_from(probs_ppm.len()).unwrap_or(u32::MAX);
                out.extend_from_slice(&len.to_le_bytes());
                for &p in probs_ppm {
                    out.extend_from_slice(&p.to_le_bytes());
                }
            }
            Self::Quantiles { pairs } => {
                out.push(1);
                let len = u32::try_from(pairs.len()).unwrap_or(u32::MAX);
                out.extend_from_slice(&len.to_le_bytes());
                for &(q, v) in pairs {
                    out.extend_from_slice(&q.to_le_bytes());
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            Self::Interval {
                lo_ppm,
                hi_ppm,
                level_bps,
            } => {
                out.push(2);
                out.extend_from_slice(&lo_ppm.to_le_bytes());
                out.extend_from_slice(&hi_ppm.to_le_bytes());
                out.extend_from_slice(&level_bps.to_le_bytes());
            }
            Self::Normal {
                mean_ppm,
                std_dev_ppm,
            } => {
                out.push(3);
                out.extend_from_slice(&mean_ppm.to_le_bytes());
                out.extend_from_slice(&std_dev_ppm.to_le_bytes());
            }
        }
        Ok(())
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) = decode_u8_le(input, "distribution.tag").map_err(map_tape_decode)?;
        let (dist, rest) = match tag {
            0 => {
                let (len, mut rest) =
                    decode_u32_le(rest, "distribution.categorical.len").map_err(map_tape_decode)?;
                let len = len as usize;
                if !(2..=4096).contains(&len) {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.categorical.len".to_string(),
                        detail: format!("categorical len {len} outside 2..=4096"),
                    });
                }
                let mut probs_ppm = Vec::with_capacity(len);
                for _ in 0..len {
                    let (p, next) = decode_u32_le(rest, "distribution.categorical.p")
                        .map_err(map_tape_decode)?;
                    probs_ppm.push(p);
                    rest = next;
                }
                (Self::Categorical { probs_ppm }, rest)
            }
            1 => {
                let (len, mut rest) =
                    decode_u32_le(rest, "distribution.quantiles.len").map_err(map_tape_decode)?;
                let len = len as usize;
                if !(1..=4096).contains(&len) {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.quantiles.len".to_string(),
                        detail: format!("quantiles len {len} outside 1..=4096"),
                    });
                }
                let mut pairs = Vec::with_capacity(len);
                for _ in 0..len {
                    let (q, next) =
                        decode_u16_le(rest, "distribution.quantiles.q").map_err(map_tape_decode)?;
                    let (v, next) =
                        decode_i64_le(next, "distribution.quantiles.v").map_err(map_tape_decode)?;
                    pairs.push((q, v));
                    rest = next;
                }
                (Self::Quantiles { pairs }, rest)
            }
            2 => {
                let (lo_ppm, rest) =
                    decode_i64_le(rest, "distribution.interval.lo").map_err(map_tape_decode)?;
                let (hi_ppm, rest) =
                    decode_i64_le(rest, "distribution.interval.hi").map_err(map_tape_decode)?;
                let (level_bps, rest) =
                    decode_u16_le(rest, "distribution.interval.level").map_err(map_tape_decode)?;
                (
                    Self::Interval {
                        lo_ppm,
                        hi_ppm,
                        level_bps,
                    },
                    rest,
                )
            }
            3 => {
                let (mean_ppm, rest) =
                    decode_i64_le(rest, "distribution.normal.mean").map_err(map_tape_decode)?;
                if rest.len() < 8 {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "distribution.normal.std_dev".to_string(),
                        detail: "unexpected EOF reading std_dev_ppm".to_string(),
                    });
                }
                let std_dev_ppm = u64::from_le_bytes([
                    rest[0], rest[1], rest[2], rest[3], rest[4], rest[5], rest[6], rest[7],
                ]);
                (
                    Self::Normal {
                        mean_ppm,
                        std_dev_ppm,
                    },
                    &rest[8..],
                )
            }
            other => {
                return Err(ForecastRefusal::NonCanonicalScalar {
                    field: "distribution.tag".to_string(),
                    detail: format!("unknown ForecastDistribution tag {other}"),
                });
            }
        };
        dist.validate()?;
        Ok((dist, rest))
    }
}

/// Statistical testing regime (`227 MixedTestRegime` when mixed in one study).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TestRegime {
    SequentialEProcess,
    FixedN { target_n: u32 },
}

impl TestRegime {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        match *self {
            Self::SequentialEProcess => {
                out.push(0);
                Ok(())
            }
            Self::FixedN { target_n } => {
                if target_n == 0 {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "test_regime.target_n".to_string(),
                        detail: "FixedN target_n must be >= 1".to_string(),
                    });
                }
                out.push(1);
                out.extend_from_slice(&target_n.to_le_bytes());
                Ok(())
            }
        }
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) = decode_u8_le(input, "test_regime.tag").map_err(map_tape_decode)?;
        match tag {
            0 => Ok((Self::SequentialEProcess, rest)),
            1 => {
                let (target_n, rest) =
                    decode_u32_le(rest, "test_regime.target_n").map_err(map_tape_decode)?;
                if target_n == 0 {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "test_regime.target_n".to_string(),
                        detail: "FixedN target_n must be >= 1".to_string(),
                    });
                }
                Ok((Self::FixedN { target_n }, rest))
            }
            other => Err(ForecastRefusal::NonCanonicalScalar {
                field: "test_regime.tag".to_string(),
                detail: format!("unknown TestRegime tag {other}"),
            }),
        }
    }
}

/// Purpose / role of a registered forecast (`INV-FCST-2`, `222`, `224`, `230`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ForecastPurpose {
    /// Primary prospective forecast eligible for gate scoring (requires declared baselines).
    ProspectivePrimary,
    /// Secondary non-primary view on a question (separate record, descriptive only; never edits primary).
    ProspectiveSecondaryView,
    /// Mandatory baseline forecast (`seasonal-naive`, `life-table`, `reference`, etc.).
    Baseline { baseline_name: String },
    /// Retroactive vintage hindcast (admits models only; submitting as prospective refuses `224`).
    Hindcast { split: VintageSplitId },
}

impl ForecastPurpose {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        match self {
            Self::ProspectivePrimary => {
                out.push(0);
                Ok(())
            }
            Self::ProspectiveSecondaryView => {
                out.push(1);
                Ok(())
            }
            Self::Baseline { baseline_name } => {
                validate_nonempty_str(baseline_name, "purpose.baseline_name")?;
                out.push(2);
                encode_str_le(baseline_name, out).map_err(map_tape_decode)
            }
            Self::Hindcast { split } => {
                out.push(3);
                encode_str_le(split.as_str(), out).map_err(map_tape_decode)
            }
        }
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) = decode_u8_le(input, "purpose.tag").map_err(map_tape_decode)?;
        match tag {
            0 => Ok((Self::ProspectivePrimary, rest)),
            1 => Ok((Self::ProspectiveSecondaryView, rest)),
            2 => {
                let (baseline_name, rest) =
                    decode_str_le(rest, "purpose.baseline_name", 256).map_err(map_tape_decode)?;
                Ok((Self::Baseline { baseline_name }, rest))
            }
            3 => {
                let (s, rest) =
                    decode_str_le(rest, "purpose.hindcast.split", 256).map_err(map_tape_decode)?;
                let split =
                    VintageSplitId::mint(&s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                        field: "purpose.hindcast.split".to_string(),
                        detail: e.to_string(),
                    })?;
                Ok((Self::Hindcast { split }, rest))
            }
            other => Err(ForecastRefusal::NonCanonicalScalar {
                field: "purpose.tag".to_string(),
                detail: format!("unknown ForecastPurpose tag {other}"),
            }),
        }
    }
}

// ============================================================================
// ForecastRecord (`FMT-FCST-1`, plan §10.6)
// ============================================================================

/// Append-only forecast registration record (`FMT-FCST-1`, plan §10.6).
///
/// Immutable once committed to `CELL-FCST` (`230 ForecastAmendmentForbidden`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ForecastRecord {
    pub question: QuestionId,
    pub slot: SlotId,
    pub author: Principal,
    pub lane: LaneId,
    pub segment: SegmentKey,
    pub measurand: MeasurandId,
    pub world: WorldKind,
    pub purpose: ForecastPurpose,
    pub test_regime: TestRegime,
    pub registration_rule: RegistrationRule,
    pub cutoff_rule: CutoffRule,
    pub outcome_rule: OutcomeVintageRule,
    pub scoring_rule: ScoringRule,
    pub null_contract: NullContract,
    pub required_baselines: Vec<String>,
    pub min_resolved_epochs_for_precision: u32,
    pub min_clusters_for_precision: u32,
    pub distribution: ForecastDistribution,
    pub registered_at: DcInstant,
    pub code_digest: Digest32,
    pub config_digest: Digest32,
}

impl ForecastRecord {
    /// Validate all structural, `ADR-FCST-08`, and `ScoringRule` invariants.
    pub fn validate(&self) -> Result<(), ForecastRefusal> {
        validate_nonempty_str(self.question.as_str(), "forecast.question")?;
        validate_nonempty_str(self.slot.as_str(), "forecast.slot")?;
        validate_nonempty_str(&self.author.id, "forecast.author.id")?;
        validate_nonempty_str(self.lane.as_str(), "forecast.lane")?;
        self.segment.validate()?;
        if self.segment.lane != self.lane {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "forecast.segment.lane".to_string(),
                detail: format!(
                    "segment.lane ({}) must match record.lane ({})",
                    self.segment.lane, self.lane
                ),
            });
        }
        if self.segment.author != self.author {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "forecast.segment.author".to_string(),
                detail: "segment.author must match record.author".to_string(),
            });
        }
        ensure_nonzero_digest(self.code_digest, "forecast.code_digest")?;
        ensure_nonzero_digest(self.config_digest, "forecast.config_digest")?;
        if self.min_resolved_epochs_for_precision == 0 {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "forecast.min_resolved_epochs_for_precision".to_string(),
                detail: "min_resolved_epochs_for_precision must be >= 1".to_string(),
            });
        }
        if self.min_clusters_for_precision == 0 {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "forecast.min_clusters_for_precision".to_string(),
                detail: "min_clusters_for_precision must be >= 1".to_string(),
            });
        }
        for b in &self.required_baselines {
            validate_nonempty_str(b, "forecast.required_baselines")?;
        }
        self.null_contract.validate()?;
        self.distribution.validate()?;
        self.distribution
            .validate_against_scoring_rule(&self.scoring_rule)?;
        Ok(())
    }

    /// The earliest release that may settle this forecast, where its vintage rule names a lag.
    ///
    /// The lag runs from the end of the period. A strict cutoff gives only its start, and the period
    /// is taken to end `horizon_days` later. An availability cutoff already is the earliest release.
    /// A date too far off to be written down is never reached. The sum is taken whole before that
    /// limit applies, so a start before the epoch still reaches a release that can be written down.
    #[must_use]
    pub fn outcome_release_lo(&self) -> Option<DcInstant> {
        let OutcomeVintageRule::ProvisionalFixedLagWeeks { weeks } = self.outcome_rule else {
            return None;
        };
        Some(match self.cutoff_rule {
            CutoffRule::StrictValidStart(start) => {
                let days = i128::from(self.segment.horizon_days) + 7 * i128::from(weeks);
                let release = i128::from(start.as_micros()) + days * i128::from(MICROS_PER_DAY);
                DcInstant::from_micros(i64::try_from(release).unwrap_or(i64::MAX))
            }
            CutoffRule::AvailabilityLowerBound { lower_bound, .. } => lower_bound,
        })
    }

    /// Encode to canonical `FMT-FCST-1` little-endian bytes (`b"FDFC" || v1 || ...`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, ForecastRefusal> {
        self.validate()?;
        let mut out = Vec::with_capacity(512);
        out.extend_from_slice(&FMT_FCST_MAGIC);
        out.extend_from_slice(&FMT_FCST_VERSION.to_le_bytes());
        self.question
            .encode_canonical(&mut out)
            .map_err(map_tape_decode)?;
        self.slot.encode_canonical(&mut out)?;
        self.author.encode_canonical(&mut out)?;
        self.lane
            .encode_canonical(&mut out)
            .map_err(map_tape_decode)?;
        self.segment.encode_canonical(&mut out)?;
        encode_str_le(self.measurand.as_str(), &mut out).map_err(map_tape_decode)?;
        self.world.encode_canonical(&mut out);
        self.purpose.encode_canonical(&mut out)?;
        self.test_regime.encode_canonical(&mut out)?;
        out.push(self.registration_rule.tag());
        self.cutoff_rule.encode_canonical(&mut out);
        self.outcome_rule
            .encode_canonical(&mut out)
            .map_err(map_tape_decode)?;
        self.scoring_rule.encode_canonical(&mut out)?;
        self.null_contract.encode_canonical(&mut out)?;
        // Canonical deterministic order for required_baselines.
        let sorted_baselines: BTreeSet<&str> =
            self.required_baselines.iter().map(String::as_str).collect();
        let blen = u32::try_from(sorted_baselines.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&blen.to_le_bytes());
        for b in sorted_baselines {
            encode_str_le(b, &mut out).map_err(map_tape_decode)?;
        }
        out.extend_from_slice(&self.min_resolved_epochs_for_precision.to_le_bytes());
        out.extend_from_slice(&self.min_clusters_for_precision.to_le_bytes());
        self.distribution.encode_canonical(&mut out)?;
        out.extend_from_slice(&self.registered_at.as_micros().to_le_bytes());
        self.code_digest.encode_canonical(&mut out);
        self.config_digest.encode_canonical(&mut out);
        Ok(out)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_bytes_for_compat_test(&self) -> Result<Vec<u8>, ForecastRefusal> {
        let mut bytes = self.to_canonical_bytes()?;
        bytes[4..6].copy_from_slice(&FMT_FCST_VERSION_PREV.to_le_bytes());
        Ok(bytes)
    }

    /// Decode from canonical `FMT-FCST-1` little-endian bytes (accepting `N = 1` and `N - 1 = 0`).
    pub fn decode_canonical(input: &[u8]) -> Result<Self, ForecastRefusal> {
        if input.len() < 6 || input[0..4] != FMT_FCST_MAGIC {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "fmt_fcst_magic".to_string(),
                detail: "invalid FMT-FCST-1 magic (expected FDFC)".to_string(),
            });
        }
        let (ver, rest) =
            decode_u16_le(&input[4..], "fmt_fcst_version").map_err(map_tape_decode)?;
        if ver != FMT_FCST_VERSION && ver != FMT_FCST_VERSION_PREV {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "fmt_fcst_version".to_string(),
                detail: format!(
                    "unsupported FMT-FCST-1 version {ver} (supported: {FMT_FCST_VERSION_PREV}..={FMT_FCST_VERSION})"
                ),
            });
        }
        let (question, rest) = QuestionId::decode_canonical(rest).map_err(map_tape_decode)?;
        let (slot, rest) = SlotId::decode_canonical(rest)?;
        let (author, rest) = Principal::decode_canonical(rest)?;
        let (lane, rest) = LaneId::decode_canonical(rest).map_err(map_tape_decode)?;
        let (segment, rest) = SegmentKey::decode_canonical(rest)?;
        let (meas_s, rest) =
            decode_str_le(rest, "forecast.measurand", 256).map_err(map_tape_decode)?;
        let measurand =
            MeasurandId::mint(&meas_s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                field: "forecast.measurand".to_string(),
                detail: e.to_string(),
            })?;
        let (world, rest) =
            WorldKind::decode_canonical(rest).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                field: "forecast.world".to_string(),
                detail: e.to_string(),
            })?;
        let (purpose, rest) = ForecastPurpose::decode_canonical(rest)?;
        let (test_regime, rest) = TestRegime::decode_canonical(rest)?;
        let (reg_rule_tag, rest) =
            decode_u8_le(rest, "forecast.registration_rule").map_err(map_tape_decode)?;
        let registration_rule = RegistrationRule::from_tag(reg_rule_tag)?;
        let (cutoff_rule, rest) = CutoffRule::decode_canonical(rest)?;
        let (outcome_rule, rest) =
            OutcomeVintageRule::decode_canonical(rest).map_err(map_tape_decode)?;
        let (scoring_rule, rest) = ScoringRule::decode_canonical(rest)?;
        let (null_contract, rest) = NullContract::decode_canonical(rest)?;
        let (blen, mut rest) =
            decode_u32_le(rest, "forecast.required_baselines.len").map_err(map_tape_decode)?;
        if blen > 256 {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "forecast.required_baselines.len".to_string(),
                detail: format!("required_baselines count {blen} exceeds max 256"),
            });
        }
        let mut required_baselines = Vec::with_capacity(blen as usize);
        for _ in 0..blen {
            let (b, next) =
                decode_str_le(rest, "forecast.required_baselines", 256).map_err(map_tape_decode)?;
            required_baselines.push(b);
            rest = next;
        }
        let (min_resolved_epochs_for_precision, rest) =
            decode_u32_le(rest, "forecast.min_resolved_epochs").map_err(map_tape_decode)?;
        let (min_clusters_for_precision, rest) =
            decode_u32_le(rest, "forecast.min_clusters").map_err(map_tape_decode)?;
        let (distribution, rest) = ForecastDistribution::decode_canonical(rest)?;
        let (reg_us, rest) =
            decode_i64_le(rest, "forecast.registered_at").map_err(map_tape_decode)?;
        let (code_digest, rest) =
            decode_digest32_le(rest, "forecast.code_digest").map_err(map_tape_decode)?;
        let (config_digest, rest) =
            decode_digest32_le(rest, "forecast.config_digest").map_err(map_tape_decode)?;
        if !rest.is_empty() {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "forecast.trailing".to_string(),
                detail: format!("{} unexpected trailing byte(s) in FMT-FCST-1", rest.len()),
            });
        }
        let rec = Self {
            question,
            slot,
            author,
            lane,
            segment,
            measurand,
            world,
            purpose,
            test_regime,
            registration_rule,
            cutoff_rule,
            outcome_rule,
            scoring_rule,
            null_contract,
            required_baselines,
            min_resolved_epochs_for_precision,
            min_clusters_for_precision,
            distribution,
            registered_at: DcInstant::from_micros(reg_us),
            code_digest,
            config_digest,
        };
        rec.validate()?;
        Ok(rec)
    }

    /// Canonical BLAKE3 content digest of this `FMT-FCST-1` record.
    pub fn content_digest(&self) -> Result<Digest32, ForecastRefusal> {
        let bytes = self.to_canonical_bytes()?;
        let mut h = Blake3::new();
        h.update(FCST_RECORD_ID_DOMAIN);
        h.update(&bytes);
        Ok(Digest32::from_bytes(h.finalize().0))
    }

    /// Canonical [`ForecastId`] derived strictly from the BLAKE3 digest of `FMT-FCST-1` bytes.
    pub fn forecast_id(&self) -> Result<ForecastId, ForecastRefusal> {
        let digest = self.content_digest()?;
        ForecastId::mint(&format!("fcst:{}", digest.to_hex())).map_err(|e| {
            ForecastRefusal::NonCanonicalScalar {
                field: "forecast_id".to_string(),
                detail: e.to_string(),
            }
        })
    }
}

// ============================================================================
// Five-Field LaneEvidence & CalibrationAssessment (ADR-FCST-09) + ForecastAssessment
// ============================================================================

/// Reason a forecast is `Descriptive` rather than gate-eligible (`INV-FCST-1`, `INV-FCST-5`, `INV-FCST-6`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DescriptiveReason {
    /// Registration lower bound was at or after cutoff lower bound (`221`).
    AfterCutoff,
    /// Registration/witness interval overlapped cutoff lower bound (`accepted_hi >= cutoff_lo`, `INV-FCST-6`).
    OverlappingTimeBounds,
    /// Non-Sim forecast lacks a verified independent witness (`225`).
    Unwitnessed,
    /// Hindcast split admits models only, never prospective gate scoring (`224`).
    HindcastOnly { split: VintageSplitId },
    /// Non-primary secondary view on the same question (`230` forbids editing primary).
    NonPrimaryView,
    /// `AvailabilityLowerBound` rule lacked author non-access attestation.
    NonAccessUnattested,
}

impl DescriptiveReason {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        match self {
            Self::AfterCutoff => out.push(0),
            Self::OverlappingTimeBounds => out.push(1),
            Self::Unwitnessed => out.push(2),
            Self::HindcastOnly { split } => {
                out.push(3);
                encode_str_le(split.as_str(), out).map_err(map_tape_decode)?;
            }
            Self::NonPrimaryView => out.push(4),
            Self::NonAccessUnattested => out.push(5),
        }
        Ok(())
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) = decode_u8_le(input, "descriptive_reason.tag").map_err(map_tape_decode)?;
        match tag {
            0 => Ok((Self::AfterCutoff, rest)),
            1 => Ok((Self::OverlappingTimeBounds, rest)),
            2 => Ok((Self::Unwitnessed, rest)),
            3 => {
                let (s, rest) = decode_str_le(rest, "descriptive_reason.split", 256)
                    .map_err(map_tape_decode)?;
                let split =
                    VintageSplitId::mint(&s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                        field: "descriptive_reason.split".to_string(),
                        detail: e.to_string(),
                    })?;
                Ok((Self::HindcastOnly { split }, rest))
            }
            4 => Ok((Self::NonPrimaryView, rest)),
            5 => Ok((Self::NonAccessUnattested, rest)),
            other => Err(ForecastRefusal::NonCanonicalScalar {
                field: "descriptive_reason.tag".to_string(),
                detail: format!("unknown DescriptiveReason tag {other}"),
            }),
        }
    }
}

/// Gate eligibility status derived strictly from committed record + witness + cutoff.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Eligibility {
    Eligible,
    Descriptive(DescriptiveReason),
}

impl Eligibility {
    #[must_use]
    pub const fn is_eligible(&self) -> bool {
        matches!(self, Self::Eligible)
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), ForecastRefusal> {
        match self {
            Self::Eligible => {
                out.push(0);
                Ok(())
            }
            Self::Descriptive(reason) => {
                out.push(1);
                reason.encode_canonical(out)
            }
        }
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (tag, rest) = decode_u8_le(input, "eligibility.tag").map_err(map_tape_decode)?;
        match tag {
            0 => Ok((Self::Eligible, rest)),
            1 => {
                let (reason, rest) = DescriptiveReason::decode_canonical(rest)?;
                Ok((Self::Descriptive(reason), rest))
            }
            other => Err(ForecastRefusal::NonCanonicalScalar {
                field: "eligibility.tag".to_string(),
                detail: format!("unknown Eligibility tag {other}"),
            }),
        }
    }
}

/// Encapsulated forecast assessment derived strictly from a committed ledger record at a cut
/// anchor (`INV-FCST-1`, `INV-FCST-5`, `INV-FCST-6`, refusal `238 ForgedComputedField`).
///
/// All fields are private and there are NO public constructors or setters. Callers obtain a
/// `ForecastAssessment` strictly via [`ForecastRegistry::assess_at_cut`] or
/// [`ForecastAssessment::decode_wire_verified`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ForecastAssessment {
    forecast_id: ForecastId,
    eligible: Eligibility,
    calibration: CalibrationFlag,
    lane_evidence: LaneEvidence,
    cut_anchor: AnchorRef,
    record_digest: Digest32,
}

impl ForecastAssessment {
    /// Content-addressed [`ForecastId`] of the assessed forecast record.
    #[must_use]
    pub fn forecast_id(&self) -> &ForecastId {
        &self.forecast_id
    }

    /// Derived gate eligibility (`Eligible` or `Descriptive(reason)`).
    #[must_use]
    pub fn eligible(&self) -> &Eligibility {
        &self.eligible
    }

    /// Derived calibration status (`fdcare_claim::CalibrationFlag`).
    #[must_use]
    pub fn calibration(&self) -> &CalibrationFlag {
        &self.calibration
    }

    /// Derived five-field [`LaneEvidence`] (`ADR-FCST-09`).
    #[must_use]
    pub const fn lane_evidence(&self) -> LaneEvidence {
        self.lane_evidence
    }

    /// High-water mark cut anchor at which this assessment was computed.
    #[must_use]
    pub const fn cut_anchor(&self) -> AnchorRef {
        self.cut_anchor
    }

    /// Canonical BLAKE3 digest of the committed `FMT-FCST-1` record.
    #[must_use]
    pub const fn record_digest(&self) -> Digest32 {
        self.record_digest
    }

    /// Encode this derived assessment as `FMT-FASM-1` version 2 with explicit evidence availability.
    /// Registered forecasts and vintage tape bytes retain their frozen versions.
    pub fn to_wire_bytes(&self) -> Result<Vec<u8>, ForecastRefusal> {
        let mut out = Vec::with_capacity(256);
        out.extend_from_slice(&FMT_FASM_MAGIC);
        out.extend_from_slice(&FMT_FASM_VERSION.to_le_bytes());
        encode_str_le(self.forecast_id.as_str(), &mut out).map_err(map_tape_decode)?;
        self.eligible.encode_canonical(&mut out)?;
        encode_calibration_flag(&self.calibration, &mut out)?;
        self.lane_evidence.encode_canonical(&mut out);
        self.cut_anchor.as_digest().encode_canonical(&mut out);
        self.record_digest.encode_canonical(&mut out);
        Ok(out)
    }

    /// Decode `FMT-FASM-1` wire bytes and verify EVERY computed field against the freshly
    /// recomputed `expected` assessment derived from the ledger at the cut.
    ///
    /// Any caller-forged `eligible`, `calibration`, `lane_evidence`, or `record_digest` refuses
    /// **`238 ForgedComputedField`** (exit `8`)!
    pub fn decode_wire_verified(wire: &[u8], expected: &Self) -> Result<Self, ForecastRefusal> {
        if wire.len() < 6 || wire[0..4] != FMT_FASM_MAGIC {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "fmt_fasm_magic".to_string(),
                detail: "invalid FMT-FASM-1 magic (expected FDFA)".to_string(),
            });
        }
        let (ver, rest) = decode_u16_le(&wire[4..], "fmt_fasm_version").map_err(map_tape_decode)?;
        if ver != FMT_FASM_VERSION && ver != FMT_FASM_VERSION_PREV {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "fmt_fasm_version".to_string(),
                detail: format!("unsupported FMT-FASM-1 version {ver}"),
            });
        }
        let (fid_s, rest) =
            decode_str_le(rest, "assessment.forecast_id", 256).map_err(map_tape_decode)?;
        let forecast_id =
            ForecastId::mint(&fid_s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                field: "assessment.forecast_id".to_string(),
                detail: e.to_string(),
            })?;
        let (eligible, rest) = Eligibility::decode_canonical(rest)?;
        let (calibration, rest) = decode_calibration_flag(rest)?;
        let (lane_evidence, rest) = if ver == FMT_FASM_VERSION {
            LaneEvidence::decode_canonical(rest)?
        } else {
            LaneEvidence::decode_legacy(rest)?
        };
        let (anchor_d, rest) =
            decode_digest32_le(rest, "assessment.cut_anchor").map_err(map_tape_decode)?;
        let cut_anchor = AnchorRef::from_digest(anchor_d);
        let (record_digest, rest) =
            decode_digest32_le(rest, "assessment.record_digest").map_err(map_tape_decode)?;
        if !rest.is_empty() {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "assessment.trailing".to_string(),
                detail: format!("{} unexpected trailing byte(s)", rest.len()),
            });
        }

        if forecast_id != expected.forecast_id || record_digest != expected.record_digest {
            return Err(ForecastRefusal::ForgedComputedField {
                field: "assessment.record_digest".to_string(),
                detail: format!(
                    "wire ForecastAssessment does not match committed forecast {}",
                    expected.forecast_id.as_str()
                ),
            });
        }
        if eligible != expected.eligible {
            return Err(ForecastRefusal::ForgedComputedField {
                field: "assessment.eligible".to_string(),
                detail: format!(
                    "wire claimed eligible={eligible:?}, ledger recomputed {:?}",
                    expected.eligible
                ),
            });
        }
        if calibration != expected.calibration {
            return Err(ForecastRefusal::ForgedComputedField {
                field: "assessment.calibration".to_string(),
                detail: format!(
                    "wire claimed calibration={calibration:?}, ledger recomputed {:?}",
                    expected.calibration
                ),
            });
        }
        if lane_evidence != expected.lane_evidence || cut_anchor != expected.cut_anchor {
            return Err(ForecastRefusal::ForgedComputedField {
                field: "assessment.lane_evidence".to_string(),
                detail: "wire lane_evidence or cut_anchor disagreed with ledger recomputation"
                    .to_string(),
            });
        }

        Ok(expected.clone())
    }
}

fn encode_calibration_flag(
    flag: &CalibrationFlag,
    out: &mut Vec<u8>,
) -> Result<(), ForecastRefusal> {
    match flag {
        CalibrationFlag::Calibrated { record, epochs } => {
            out.push(0);
            encode_str_le(record.as_str(), out).map_err(map_tape_decode)?;
            out.extend_from_slice(&epochs.to_le_bytes());
        }
        CalibrationFlag::HindcastOnly { split } => {
            out.push(1);
            encode_str_le(split.as_str(), out).map_err(map_tape_decode)?;
        }
        CalibrationFlag::Uncalibrated => out.push(2),
        CalibrationFlag::Miscalibrated { record } => {
            out.push(3);
            encode_str_le(record.as_str(), out).map_err(map_tape_decode)?;
        }
        CalibrationFlag::NotCalibratable { reason } => {
            out.push(4);
            let rtag: u8 = match reason {
                NotCalibReason::HorizonBeyondRecord => 0,
                NotCalibReason::NoPublicStudy => 1,
                NotCalibReason::UniqueEvent => 2,
            };
            out.push(rtag);
        }
    }
    Ok(())
}

fn decode_calibration_flag(input: &[u8]) -> Result<(CalibrationFlag, &[u8]), ForecastRefusal> {
    let (tag, rest) = decode_u8_le(input, "calibration_flag.tag").map_err(map_tape_decode)?;
    match tag {
        0 => {
            let (rec_s, rest) =
                decode_str_le(rest, "calibration_flag.record", 256).map_err(map_tape_decode)?;
            let record =
                CalibRecordId::mint(&rec_s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                    field: "calibration_flag.record".to_string(),
                    detail: e.to_string(),
                })?;
            let (epochs, rest) =
                decode_u32_le(rest, "calibration_flag.epochs").map_err(map_tape_decode)?;
            Ok((CalibrationFlag::Calibrated { record, epochs }, rest))
        }
        1 => {
            let (s, rest) =
                decode_str_le(rest, "calibration_flag.split", 256).map_err(map_tape_decode)?;
            let split =
                VintageSplitId::mint(&s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                    field: "calibration_flag.split".to_string(),
                    detail: e.to_string(),
                })?;
            Ok((CalibrationFlag::HindcastOnly { split }, rest))
        }
        2 => Ok((CalibrationFlag::Uncalibrated, rest)),
        3 => {
            let (rec_s, rest) =
                decode_str_le(rest, "calibration_flag.record", 256).map_err(map_tape_decode)?;
            let record =
                CalibRecordId::mint(&rec_s).map_err(|e| ForecastRefusal::NonCanonicalScalar {
                    field: "calibration_flag.record".to_string(),
                    detail: e.to_string(),
                })?;
            Ok((CalibrationFlag::Miscalibrated { record }, rest))
        }
        4 => {
            let (rtag, rest) =
                decode_u8_le(rest, "calibration_flag.not_calibratable").map_err(map_tape_decode)?;
            let reason = match rtag {
                0 => NotCalibReason::HorizonBeyondRecord,
                1 => NotCalibReason::NoPublicStudy,
                2 => NotCalibReason::UniqueEvent,
                other => {
                    return Err(ForecastRefusal::NonCanonicalScalar {
                        field: "calibration_flag.not_calibratable".to_string(),
                        detail: format!("unknown NotCalibReason tag {other}"),
                    });
                }
            };
            Ok((CalibrationFlag::NotCalibratable { reason }, rest))
        }
        other => Err(ForecastRefusal::NonCanonicalScalar {
            field: "calibration_flag.tag".to_string(),
            detail: format!("unknown CalibrationFlag tag {other}"),
        }),
    }
}

// ============================================================================
// §10.6 Monitor Enum (Staleness active at M0; statistical monitors require bound studies)
// ============================================================================

/// Mondrian conformal group monitor configuration (plan §10.6).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MondrianConformal {
    pub target_miscoverage_bps: u16,
    pub group_key: String,
}

/// Monitoring family declared on forecast lanes (plan §10.6).
///
/// `Monitor::Staleness` is active at M0 (`GATE-TAPE-01 (d)`). Statistical variants describe
/// requested monitors; a declaration alone does not execute or certify a sequential study.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Monitor {
    Coverage { target_bps: u16, window: u32 },
    Race { null_mean_ppm: i64, alpha_bps: u16 },
    Cusum { threshold_ppm: i64, drift_ppm: i64 },
    SequentialPit { alpha_bps: u16 },
    Staleness(StalenessMonitor),
    Aoa { max_distance_ppm: i64 },
    Conformal(MondrianConformal),
}

// ============================================================================
// Honesty-Loop Skill Wording Guard (`229 SkillClaimWording`, `ADR-FCST-10`)
// ============================================================================

/// Enforce honesty-loop skill wording (`229 SkillClaimWording`, exit `3`, `ADR-FCST-10`).
///
/// - Rejects any skill statement when no eligible prospective forecasts exist or precision is unmet.
/// - Whenever `void_slot_count > 0` (e.g., suppressed WONDER cells), requires the literal
///   qualification `"on eligible public cells"`.
/// - Rejects overclaiming phrases (`"guaranteed"`, `"pooled across"`, `"certified forecast"`).
pub fn validate_skill_claim_wording(
    claim_text: &str,
    void_slot_count: usize,
    precision_met: bool,
    has_eligible_prospective: bool,
) -> Result<(), ForecastRefusal> {
    if claim_text.trim().is_empty() {
        return Err(ForecastRefusal::SkillClaimWording {
            detail: "skill claim statement cannot be empty".to_string(),
        });
    }
    if !has_eligible_prospective {
        return Err(ForecastRefusal::SkillClaimWording {
            detail: "cannot state prospective skill without eligible prospective forecasts (honesty loop)"
                .to_string(),
        });
    }
    if !precision_met {
        return Err(ForecastRefusal::SkillClaimWording {
            detail: "cannot state skill before registered precision floor is met (honesty loop)"
                .to_string(),
        });
    }
    let lower = claim_text.to_ascii_lowercase();
    for banned in [
        "guaranteed",
        "proven accurate",
        "pooled across",
        "certified forecast",
    ] {
        if lower.contains(banned) {
            return Err(ForecastRefusal::SkillClaimWording {
                detail: format!(
                    "prohibited overclaiming phrase `{banned}` violates honesty-loop wording"
                ),
            });
        }
    }
    if void_slot_count > 0 && !lower.contains("on eligible public cells") {
        return Err(ForecastRefusal::SkillClaimWording {
            detail: format!(
                "{void_slot_count} void/suppressed slot(s) exist; statement must include \"on eligible public cells\" (ADR-FCST-10)"
            ),
        });
    }
    Ok(())
}

// ============================================================================
// Committed Wrappers & Score Reports
// ============================================================================

/// A [`ForecastRecord`] durably committed to `CELL-FCST`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommittedForecast {
    pub forecast_id: ForecastId,
    pub content_digest: Digest32,
    pub body_seq: u64,
    pub reg_seq: u64,
    pub reg_record_digest: Digest32,
    pub witness_seq: Option<u64>,
    pub record: ForecastRecord,
    pub recorded_upper: DcInstant,
    pub witness: Option<WitnessTimeBound>,
}

/// Resolution outcome for one registered forecast on `CELL-FCST`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ForecastOutcomeRecord {
    pub forecast_id: ForecastId,
    pub tape_resolution_seq: u64,
    pub fcst_resolution_seq: u64,
    pub tape_entry_id: TapeEntryId,
    pub outcome_claim: ClaimId,
    pub kind: ResolutionKind,
    /// Unclipped proper loss in scaled ppm. Void and historical non-void resolutions
    /// committed without a scoring category have no reproducible loss.
    pub proper_loss_ppm: Option<i64>,
}

/// Single-(author, lane) scoring summary (never pooled across authors or lanes, `226`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LaneScoreReport {
    pub author: Principal,
    pub lane: LaneId,
    pub eligible_scored_count: u32,
    pub void_slot_count: u32,
    pub distinct_clusters: u32,
    pub mean_proper_loss_ppm: i64,
    /// Unavailable until an executable transform, frozen cohort, release cuts and void policy
    /// are bound to the registered null. A descriptive loss is not sequential evidence.
    pub sequential_log_e_value_ppm: Option<i64>,
    pub lane_evidence: LaneEvidence,
}

// ============================================================================
// Pure Eligibility Evaluation (`GATE-TAPE-01 (e)` property-testable kernel)
// ============================================================================

/// Pure deterministic eligibility rule (`INV-FCST-1`, `INV-FCST-5`, `INV-FCST-6`, `GATE-TAPE-01 (e)`).
///
/// Guarantees `0` eligible registrations whenever:
/// - registration time or witness interval upper bound is `>= cutoff_lo` (after OR overlapping!),
/// - non-Sim registration lacks a verified witness,
/// - `AvailabilityLowerBound` lacks author non-access attestation, or
/// - purpose is `Hindcast` or `ProspectiveSecondaryView`.
#[must_use]
pub fn evaluate_eligibility(
    world: WorldKind,
    purpose: &ForecastPurpose,
    cutoff_rule: CutoffRule,
    recorded_lo: DcInstant,
    recorded_hi: DcInstant,
    witness: Option<&WitnessTimeBound>,
) -> Eligibility {
    match purpose {
        ForecastPurpose::Hindcast { split } => {
            return Eligibility::Descriptive(DescriptiveReason::HindcastOnly {
                split: split.clone(),
            });
        }
        ForecastPurpose::ProspectiveSecondaryView => {
            return Eligibility::Descriptive(DescriptiveReason::NonPrimaryView);
        }
        ForecastPurpose::ProspectivePrimary | ForecastPurpose::Baseline { .. } => {}
    }

    if let CutoffRule::AvailabilityLowerBound {
        author_non_access_attested: false,
        ..
    } = cutoff_rule
    {
        return Eligibility::Descriptive(DescriptiveReason::NonAccessUnattested);
    }

    // Outside Sim, an independent verified witness is mandatory for gate eligibility (`225`).
    let (eff_lo, eff_hi) = if world != WorldKind::Sim {
        let Some(w) = witness else {
            return Eligibility::Descriptive(DescriptiveReason::Unwitnessed);
        };
        if !w.verified || w.accepted_lo > w.accepted_hi {
            return Eligibility::Descriptive(DescriptiveReason::Unwitnessed);
        }
        (
            recorded_lo.min(w.accepted_lo),
            recorded_hi.max(w.accepted_hi),
        )
    } else if let Some(w) = witness {
        if !w.verified || w.accepted_lo > w.accepted_hi {
            return Eligibility::Descriptive(DescriptiveReason::Unwitnessed);
        }
        (
            recorded_lo.min(w.accepted_lo),
            recorded_hi.max(w.accepted_hi),
        )
    } else {
        (recorded_lo, recorded_hi)
    };

    let cutoff_lo = cutoff_rule.lower_bound();
    if eff_lo >= cutoff_lo {
        return Eligibility::Descriptive(DescriptiveReason::AfterCutoff);
    }
    if eff_hi >= cutoff_lo {
        return Eligibility::Descriptive(DescriptiveReason::OverlappingTimeBounds);
    }
    Eligibility::Eligible
}

// ============================================================================
// GATE-TAPE-01 (f) ledger guards and their test-only mutation switch (BD-037)
// ============================================================================

/// The two forecast-ledger guards of the `GATE-TAPE-01 (f)` pipeline
/// (full order `250 -> 251 -> 252 -> 221 -> 234 -> 226`; see [`crate::tape_faults`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LedgerGuard {
    /// `221 RegisteredAfterAvailability` in [`ForecastRegistry::register`]: a
    /// `ProspectivePrimary` whose recorded or witnessed upper bound reaches the cutoff.
    RegisteredBeforeCutoff,
    /// `226 PooledAuthorsOrLanes` in [`ForecastRegistry::score_lane_author`]: one author, one lane,
    /// and one unit of loss.
    SingleAuthorLane,
}

impl LedgerGuard {
    /// The ledger guards in documented evaluation order.
    pub const ORDER: [Self; 2] = [Self::RegisteredBeforeCutoff, Self::SingleAuthorLane];

    /// Catalogue refusal code raised by this guard.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::RegisteredBeforeCutoff => 221,
            Self::SingleAuthorLane => 226,
        }
    }
}

/// Which ledger guards a [`ForecastRegistry`] enforces. Every shipped path enforces both.
///
/// Outside `cfg(test)` this type is zero-sized and [`LedgerGuards::enforces`] is the constant
/// `true`; only this crate's unit tests can disable one guard (`GATE-TAPE-01 (f)` mutation
/// sensitivity, via `ForecastRegistry::with_guard_disabled`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct LedgerGuards {
    #[cfg(test)]
    disabled: Option<LedgerGuard>,
}

impl LedgerGuards {
    /// Every guard enforced (the only value a shipped build can construct).
    pub(crate) const ALL: Self = Self {
        #[cfg(test)]
        disabled: None,
    };

    /// Whether `guard` is enforced.
    #[cfg(not(test))]
    #[must_use]
    pub(crate) const fn enforces(self, _guard: LedgerGuard) -> bool {
        true
    }

    /// Whether `guard` is enforced.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn enforces(self, guard: LedgerGuard) -> bool {
        self.disabled != Some(guard)
    }
}

// ============================================================================
// ForecastRegistry backed by `CELL-FCST` (`LedgerWriter` + `Store`)
// ============================================================================

/// Append-only forecast registry persisted strictly to `CELL-FCST`.
#[derive(Clone, Debug)]
pub struct ForecastRegistry {
    guards: LedgerGuards,
    world: WorldKind,
    head: Option<(u64, Digest32)>,
    registration_order: Vec<(u64, ForecastId)>,
    forecasts_by_id: BTreeMap<ForecastId, CommittedForecast>,
    /// Committed history per `(question, slot, author)`, original first. Secondary
    /// views append without replacing the original or changing its score.
    by_qsa: BTreeMap<(QuestionId, SlotId, Principal), Vec<ForecastId>>,
    /// Declared test regime per `(question, lane)` to detect mixed regimes (`227`).
    study_regime: BTreeMap<(QuestionId, LaneId), TestRegime>,
    /// Registered baseline names per `(question, lane)` to check `222 BaselineMissing`.
    registered_baselines: BTreeMap<(QuestionId, LaneId), BTreeSet<String>>,
    /// Resolved outcomes indexed by `ForecastId`.
    outcomes_by_id: BTreeMap<ForecastId, u64>,
    applied_resolutions: BTreeMap<(ForecastId, u64), ForecastOutcomeRecord>,
    observations: BTreeMap<u64, Option<ForecastObservation>>,
}

impl ForecastRegistry {
    /// Create a fresh forecast registry bound to `world`.
    #[must_use]
    pub fn new(world: WorldKind) -> Self {
        Self {
            guards: LedgerGuards::ALL,
            world,
            head: None,
            registration_order: Vec::new(),
            forecasts_by_id: BTreeMap::new(),
            by_qsa: BTreeMap::new(),
            study_regime: BTreeMap::new(),
            registered_baselines: BTreeMap::new(),
            outcomes_by_id: BTreeMap::new(),
            applied_resolutions: BTreeMap::new(),
            observations: BTreeMap::new(),
        }
    }

    /// Test-only: a fresh registry with `guard` disabled (`GATE-TAPE-01 (f)` mutation tests).
    #[cfg(test)]
    #[must_use]
    pub(crate) fn with_guard_disabled(world: WorldKind, guard: LedgerGuard) -> Self {
        Self {
            guards: LedgerGuards {
                disabled: Some(guard),
            },
            ..Self::new(world)
        }
    }

    /// World lane bound to this forecast registry.
    #[must_use]
    pub const fn world(&self) -> WorldKind {
        self.world
    }

    /// Validate continuity for a new record sharing an already occupied slot. Only explicitly
    /// descriptive views may follow its frozen original; changing the question's
    /// resolver, scoring domain or study contract requires another slot. This is
    /// also usable for read-only previews; registration repeats it under its writer.
    pub fn validate_slot_successor(&self, record: &ForecastRecord) -> Result<(), ForecastRefusal> {
        let Some(original) = self.get_by_slot(&record.question, &record.slot, &record.author)
        else {
            // Existing FMT-FCST-1 histories may contain a standalone secondary view.
            return Ok(());
        };
        let mut frozen_context = record.clone();
        frozen_context.purpose = original.record.purpose.clone();
        frozen_context.distribution = original.record.distribution.clone();
        frozen_context.registered_at = original.record.registered_at;
        frozen_context.code_digest = original.record.code_digest;
        let same_domain = match (&original.record.distribution, &record.distribution) {
            (
                ForecastDistribution::Categorical { probs_ppm: a },
                ForecastDistribution::Categorical { probs_ppm: b },
            ) => a.len() == b.len(),
            (
                ForecastDistribution::Quantiles { pairs: a },
                ForecastDistribution::Quantiles { pairs: b },
            ) => a.iter().map(|p| p.0).eq(b.iter().map(|p| p.0)),
            (
                ForecastDistribution::Interval { level_bps: a, .. },
                ForecastDistribution::Interval { level_bps: b, .. },
            ) => a == b,
            (ForecastDistribution::Normal { .. }, ForecastDistribution::Normal { .. }) => true,
            _ => false,
        };
        if record.purpose != ForecastPurpose::ProspectiveSecondaryView
            || record.registered_at < original.recorded_upper
            || frozen_context != original.record
            || !same_domain
        {
            return Err(ForecastRefusal::ForecastAmendmentForbidden {
                question: record.question.as_str().into(),
                forecast_id: original.forecast_id.as_str().into(),
                detail: "the original slot is frozen; append an explicitly non-primary view with the same resolver, scoring and study context".into(),
            });
        }
        Ok(())
    }

    /// Register a forecast on `CELL-FCST` (`FMT-FCST-1` + `RecordKind::Registration` + optional
    /// `RecordKind::Witness`), enforcing:
    ///
    /// - Idempotent exact retry by content id, including any earlier secondary view.
    /// - A changed primary on an existing `(question, slot, author)` refuses `230` (exit `6`).
    /// - Explicit secondary views append to the same slot without replacing its original.
    /// - `NullContract` validation (`247`, exit `3`).
    /// - `ScoringRule::Log { min_mass }` validation without clipping (`228`, exit `3`).
    /// - `ProspectivePrimary` requires registered baselines (`222`, exit `3`) and strict pre-cutoff
    ///   registration (`221`, exit `3`).
    /// - Mixing e-process and fixed-n regimes in the same `(question, lane)` study refuses `227`.
    pub fn register<S: Store>(
        &mut self,
        store: &mut S,
        writer: &mut LedgerWriter,
        record: ForecastRecord,
        witness: Option<WitnessTimeBound>,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedForecast, ForecastRefusal> {
        self.register_internal(store, writer, record, witness, recorded, false, sink)
    }

    /// Explicitly submit a forecast as **prospective**, refusing `224 HindcastAsProspective` if
    /// `record.purpose` is `ForecastPurpose::Hindcast`.
    pub fn register_prospective<S: Store>(
        &mut self,
        store: &mut S,
        writer: &mut LedgerWriter,
        record: ForecastRecord,
        witness: Option<WitnessTimeBound>,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedForecast, ForecastRefusal> {
        self.register_internal(store, writer, record, witness, recorded, true, sink)
    }

    #[allow(clippy::too_many_arguments)]
    fn register_internal<S: Store>(
        &mut self,
        store: &mut S,
        writer: &mut LedgerWriter,
        record: ForecastRecord,
        witness: Option<WitnessTimeBound>,
        recorded: RecordTime,
        submitted_as_prospective: bool,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedForecast, ForecastRefusal> {
        if writer.cell() != CellId::Forecast {
            return Err(ForecastRefusal::NonCanonicalScalar {
                field: "writer.cell".to_string(),
                detail: format!(
                    "ForecastRegistry requires CELL-FCST writer, got {}",
                    writer.cell()
                ),
            });
        }
        if writer.world() != self.world || record.world != self.world {
            return Err(ForecastRefusal::Ledger(LedgerRefusal::CrossWorldMerge {
                target: self.world,
                source: if writer.world() != self.world {
                    writer.world()
                } else {
                    record.world
                },
            }));
        }

        self.sync_writer(store, writer, sink)?;

        // 1. Check `224 HindcastAsProspective` BEFORE generic validation if submitted as prospective.
        if submitted_as_prospective && let ForecastPurpose::Hindcast { split } = &record.purpose {
            let err = ForecastRefusal::HindcastAsProspective {
                question: record.question.as_str().to_string(),
                split: split.as_str().to_string(),
            };
            self.emit_fcst_refusal(sink, writer.epoch(), None, &err);
            return Err(err);
        }

        // 2. Validate structural, ADR-FCST-08 NullContract (`247`), and ScoringRule (`228`).
        if let Err(err) = record.validate() {
            self.emit_fcst_refusal(sink, writer.epoch(), None, &err);
            return Err(err);
        }
        if let Some(w) = &witness
            && let Err(err) = w.validate()
        {
            self.emit_fcst_refusal(sink, writer.epoch(), None, &err);
            return Err(err);
        }

        let canonical_bytes = record.to_canonical_bytes()?;
        let content_digest = record.content_digest()?;
        let forecast_id = record.forecast_id()?;

        // 3. Exact retries may name the original or any historical secondary view.
        // The slot index remains frozen; it is never the latest-view index.
        if let Some(existing) = self.forecasts_by_id.get(&forecast_id).cloned() {
            sink.emit(LedgerTraceEvent {
                event: "forecast_register_idempotent_hit",
                world: self.world,
                cell: CellId::Forecast,
                epoch: writer.epoch(),
                seq: Some(existing.reg_seq),
                digest: Some(existing.content_digest),
                body: Some(existing.reg_record_digest),
                refusal_code: None,
                exit_code: None,
                detail: format!(
                    "forecast_id={} question={} slot={} author={}",
                    existing.forecast_id.as_str(),
                    record.question,
                    record.slot,
                    record.author.canonical_label()
                ),
            });
            return Ok(existing);
        }
        if let Err(err) = self.validate_slot_successor(&record) {
            self.emit_fcst_refusal(sink, writer.epoch(), Some(content_digest), &err);
            return Err(err);
        }

        // 4. Enforce single test regime per `(question, lane)` study (`227 MixedTestRegime`).
        let ql_key = (record.question.clone(), record.lane.clone());
        if let Some(&prior_regime) = self.study_regime.get(&ql_key)
            && prior_regime != record.test_regime
        {
            let err = ForecastRefusal::MixedTestRegime {
                question: record.question.as_str().to_string(),
                detail: format!(
                    "study ({}, {}) already uses {:?}; cannot mix with {:?}",
                    record.question, record.lane, prior_regime, record.test_regime
                ),
            };
            self.emit_fcst_refusal(sink, writer.epoch(), Some(content_digest), &err);
            return Err(err);
        }

        // 5. Enforce baseline presence for `ProspectivePrimary` (`222 BaselineMissing`).
        if matches!(record.purpose, ForecastPurpose::ProspectivePrimary) {
            if record.required_baselines.is_empty() {
                let err = ForecastRefusal::BaselineMissing {
                    question: record.question.as_str().to_string(),
                    missing_baseline: "seasonal-naive".to_string(),
                };
                self.emit_fcst_refusal(sink, writer.epoch(), Some(content_digest), &err);
                return Err(err);
            }
            let existing_baselines = self.registered_baselines.get(&ql_key);
            for req_b in &record.required_baselines {
                let present = existing_baselines.is_some_and(|set| set.contains(req_b));
                if !present {
                    let err = ForecastRefusal::BaselineMissing {
                        question: record.question.as_str().to_string(),
                        missing_baseline: req_b.clone(),
                    };
                    self.emit_fcst_refusal(sink, writer.epoch(), Some(content_digest), &err);
                    return Err(err);
                }
            }
        }

        // 6. Enforce pre-cutoff registration for `ProspectivePrimary` (`221`).
        let rec_upper_us = reopen::registration_upper(&recorded, &record).as_micros();
        let witness_upper_us = witness.as_ref().map_or(rec_upper_us, |w| {
            rec_upper_us.max(w.accepted_hi.as_micros())
        });
        let cutoff_lo_us = record.cutoff_rule.lower_bound().as_micros();

        if matches!(record.purpose, ForecastPurpose::ProspectivePrimary)
            && witness_upper_us >= cutoff_lo_us
            && self.guards.enforces(LedgerGuard::RegisteredBeforeCutoff)
        {
            let err = ForecastRefusal::RegisteredAfterAvailability {
                question: record.question.as_str().to_string(),
                registered_upper_us: witness_upper_us,
                cutoff_lower_us: cutoff_lo_us,
                detail: "prospective primary forecast must strictly precede cutoff lower bound"
                    .to_string(),
            };
            self.emit_fcst_refusal(sink, writer.epoch(), Some(content_digest), &err);
            return Err(err);
        }

        // 7. Commit `FMT-FCST-1` body (`ClaimCommit`), `RegistrationPayload` (`Registration`),
        //    and optional `FMT-WITN-1` (`Witness`) onto `CELL-FCST`.
        let body_commit = writer.append(
            store,
            AppendRequest {
                world: self.world,
                kind: RecordKind::ClaimCommit,
                recorded: recorded.clone(),
                body_bytes: canonical_bytes,
                deps: Vec::new(),
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            sink,
        )?;

        let reg_payload = RegistrationPayload {
            forecast_id: forecast_id.as_str().to_string(),
            question_id: record.question.as_str().to_string(),
            author_principal: record.author.canonical_label(),
            registered_at_us: record.registered_at.as_micros(),
            availability_cutoff_lo_us: cutoff_lo_us,
            prediction_digest: body_commit.record.body,
            amends_forecast_id: None,
        };
        let reg_commit = writer.append(
            store,
            AppendRequest {
                world: self.world,
                kind: RecordKind::Registration,
                recorded: recorded.clone(),
                body_bytes: reg_payload.to_canonical_bytes()?,
                deps: vec![(CellId::Forecast, body_commit.record.seq)],
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            sink,
        )?;

        let witness_seq = if let Some(wb) = &witness {
            let wit_bytes = wb.encode_committed_bytes(&forecast_id)?;
            let w_commit = writer.append(
                store,
                AppendRequest {
                    world: self.world,
                    kind: RecordKind::Witness,
                    recorded,
                    body_bytes: wit_bytes,
                    deps: vec![(CellId::Forecast, reg_commit.record.seq)],
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                sink,
            )?;
            Some(w_commit.record.seq)
        } else {
            None
        };

        let committed = CommittedForecast {
            forecast_id: forecast_id.clone(),
            content_digest,
            body_seq: body_commit.record.seq,
            reg_seq: reg_commit.record.seq,
            reg_record_digest: reg_commit.digest,
            witness_seq,
            record: record.clone(),
            recorded_upper: DcInstant::from_micros(rec_upper_us),
            witness,
        };

        self.index_registration(committed.clone());
        self.head = writer.committed_head().map(|h| (h.seq, h.digest));

        sink.emit(LedgerTraceEvent {
            event: "forecast_registered",
            world: self.world,
            cell: CellId::Forecast,
            epoch: writer.epoch(),
            seq: Some(committed.reg_seq),
            digest: Some(committed.content_digest),
            body: Some(committed.reg_record_digest),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "forecast_id={} question={} slot={} lane={} author={}",
                committed.forecast_id.as_str(),
                record.question,
                record.slot,
                record.lane,
                record.author.canonical_label()
            ),
        });
        Ok(committed)
    }

    /// Explicitly attempt to edit/amend a registered forecast: ALWAYS refuses `230` (exit `6`).
    pub fn attempt_amend_forecast(
        &self,
        forecast_id: &ForecastId,
        sink: &mut dyn TraceSink,
    ) -> Result<(), ForecastRefusal> {
        let question = self.forecasts_by_id.get(forecast_id).map_or_else(
            || "unknown".to_string(),
            |c| c.record.question.as_str().to_string(),
        );
        let err = ForecastRefusal::ForecastAmendmentForbidden {
            question,
            forecast_id: forecast_id.as_str().to_string(),
            detail: "registered forecasts are immutable; register a separate record on the same question"
                .to_string(),
        };
        self.emit_fcst_refusal(sink, 0, None, &err);
        Err(err)
    }

    /// Assess the registration receipt at its own single-cell cut. An opaque digest cannot
    /// establish a different historical state: other cuts refuse `232`. Use
    /// [`Self::assess_at_verified_cut`] with the full anchor to include subsequent evidence.
    pub fn assess_at_cut(
        &self,
        forecast_id: &ForecastId,
        cut_anchor: AnchorRef,
        sink: &mut dyn TraceSink,
    ) -> Result<ForecastAssessment, ForecastRefusal> {
        let committed = self.assessment_registration(forecast_id, sink)?;
        let registration_cut = Anchor(vec![(
            CellId::Forecast,
            committed.reg_seq,
            committed.reg_record_digest,
        )])
        .to_anchor_ref()?;
        if registration_cut != cut_anchor {
            let err = ForecastRefusal::Ledger(LedgerRefusal::DanglingReference {
                cell: CellId::Forecast,
                seq: committed.reg_seq,
                anchor_ref: cut_anchor.to_string(),
                detail: "opaque cut is not this registration receipt; use assess_at_verified_cut with the full authenticated anchor".into(),
            });
            self.emit_fcst_refusal(sink, 0, Some(committed.content_digest), &err);
            return Err(err);
        }
        self.derive_assessment(forecast_id, cut_anchor, committed.reg_seq, sink)
    }

    /// Derive an assessment from the authenticated, dependency-closed ledger prefix at
    /// `anchor` (`INV-FCST-1`, `INV-FCST-5`, `INV-FCST-6`). Reopens both forecast and tape
    /// evidence at that cut, so later witnesses, outcomes and restatements cannot leak in.
    /// A count policy alone never establishes calibration or sequential validity.
    pub fn assess_at_verified_cut<S: Store>(
        &self,
        store: &mut S,
        forecast_id: &ForecastId,
        anchor: &Anchor,
        sink: &mut dyn TraceSink,
    ) -> Result<ForecastAssessment, ForecastRefusal> {
        let historical = Self::open_at_anchor(store, self.world, anchor, sink)?;
        let (cut_seq, _) = historical
            .head
            .expect("authenticated forecast cut has a head");
        historical.derive_assessment(forecast_id, anchor.to_anchor_ref()?, cut_seq, sink)
    }

    fn assessment_registration(
        &self,
        forecast_id: &ForecastId,
        sink: &mut dyn TraceSink,
    ) -> Result<&CommittedForecast, ForecastRefusal> {
        let Some(committed) = self.forecasts_by_id.get(forecast_id) else {
            let err = ForecastRefusal::UnregisteredForecast {
                target: forecast_id.as_str().to_string(),
                detail: "forecast_id is not committed on CELL-FCST".to_string(),
            };
            self.emit_fcst_refusal(sink, 0, None, &err);
            return Err(err);
        };
        Ok(committed)
    }

    fn derive_assessment(
        &self,
        forecast_id: &ForecastId,
        cut_anchor: AnchorRef,
        cut_seq: u64,
        sink: &mut dyn TraceSink,
    ) -> Result<ForecastAssessment, ForecastRefusal> {
        let committed = self.assessment_registration(forecast_id, sink)?;
        let witness = committed
            .witness_seq
            .filter(|seq| *seq <= cut_seq)
            .and(committed.witness.as_ref());
        let eligible = evaluate_eligibility(
            committed.record.world,
            &committed.record.purpose,
            committed.record.cutoff_rule,
            committed.record.registered_at,
            committed.recorded_upper,
            witness,
        );

        let resolved_count = u32::from(self.outcome(forecast_id).is_some_and(|outcome| {
            outcome.fcst_resolution_seq <= cut_seq
                && matches!(outcome.kind, ResolutionKind::First)
                && outcome.proper_loss_ppm.is_some()
        }));
        let resolved_clusters = u32::from(resolved_count > 0);
        let precision_met = resolved_count >= committed.record.min_resolved_epochs_for_precision
            && resolved_clusters >= committed.record.min_clusters_for_precision;

        let calibration = match &committed.record.purpose {
            ForecastPurpose::Hindcast { split } => CalibrationFlag::HindcastOnly {
                split: split.clone(),
            },
            _ => CalibrationFlag::Uncalibrated,
        };

        let lane_evidence = LaneEvidence::descriptive(resolved_count, precision_met);

        sink.emit(LedgerTraceEvent {
            event: "forecast_assessed_at_cut",
            world: self.world,
            cell: CellId::Forecast,
            epoch: 0,
            seq: Some(committed.reg_seq),
            digest: Some(committed.content_digest),
            body: Some(cut_anchor.as_digest()),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "forecast_id={} eligible={:?} cut={cut_anchor}",
                committed.forecast_id.as_str(),
                eligible
            ),
        });

        Ok(ForecastAssessment {
            forecast_id: committed.forecast_id.clone(),
            eligible,
            calibration,
            lane_evidence,
            cut_anchor,
            record_digest: committed.content_digest,
        })
    }

    /// Resolve a registered forecast strictly from the vintage tape's first-capture snapshot
    /// (`G-TAPE`, `INV-P4`, `ADR-FCST-10`). Agents NEVER supply an outcome directly.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_from_tape<S: Store>(
        &mut self,
        store: &mut S,
        fcst_writer: &mut LedgerWriter,
        tape_writer: &mut LedgerWriter,
        tape: &mut TapeRegistry,
        forecast_id: &ForecastId,
        vintage: &VintageRef,
        tape_entry_id: TapeEntryId,
        outcome_claim: ClaimId,
        outcome_category_index: Option<usize>,
        kind: ResolutionKind,
        now: DcInstant,
        monitor: StalenessMonitor,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<ForecastOutcomeRecord, ForecastRefusal> {
        self.resolve_observed_from_tape(
            store,
            fcst_writer,
            tape_writer,
            tape,
            forecast_id,
            vintage,
            tape_entry_id,
            outcome_claim,
            outcome_category_index
                .filter(|_| !matches!(kind, ResolutionKind::Void(_)))
                .map(ForecastObservation::Category),
            kind,
            now,
            monitor,
            recorded,
            sink,
        )
    }

    /// Apply a typed observation after the source adapter has authenticated its capture.
    /// Kept inside the crate so callers cannot submit numeric outcomes directly.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_observed_from_tape<S: Store>(
        &mut self,
        store: &mut S,
        fcst_writer: &mut LedgerWriter,
        tape_writer: &mut LedgerWriter,
        tape: &mut TapeRegistry,
        forecast_id: &ForecastId,
        vintage: &VintageRef,
        tape_entry_id: TapeEntryId,
        outcome_claim: ClaimId,
        observation: Option<ForecastObservation>,
        kind: ResolutionKind,
        now: DcInstant,
        monitor: StalenessMonitor,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<ForecastOutcomeRecord, ForecastRefusal> {
        self.sync_writer(store, fcst_writer, sink)?;
        if tape.world() != self.world || tape_writer.world() != self.world {
            return Err(ForecastRefusal::Ledger(LedgerRefusal::CrossWorldMerge {
                target: self.world,
                source: if tape.world() != self.world {
                    tape.world()
                } else {
                    tape_writer.world()
                },
            }));
        }
        if tape_writer.cell() != CellId::Tape {
            return Err(ForecastRefusal::Ledger(LedgerRefusal::InvalidInput {
                detail: "resolution requires a tape writer".into(),
            }));
        }
        let Some(committed) = self.forecasts_by_id.get(forecast_id).cloned() else {
            let err = ForecastRefusal::UnregisteredForecast {
                target: forecast_id.as_str().to_string(),
                detail: "cannot resolve an unregistered forecast (INV-P4)".to_string(),
            };
            self.emit_fcst_refusal(sink, fcst_writer.epoch(), None, &err);
            return Err(err);
        };

        // Check eligibility at the cut before gate resolution.
        let elig = evaluate_eligibility(
            committed.record.world,
            &committed.record.purpose,
            committed.record.cutoff_rule,
            committed.record.registered_at,
            committed.recorded_upper,
            committed.witness.as_ref(),
        );
        match &elig {
            Eligibility::Eligible => {}
            Eligibility::Descriptive(DescriptiveReason::Unwitnessed) => {
                let err = ForecastRefusal::UnwitnessedForGate {
                    forecast_id: forecast_id.as_str().to_string(),
                    detail: "non-Sim forecast lacks a verified independent witness (225)"
                        .to_string(),
                };
                self.emit_fcst_refusal(
                    sink,
                    fcst_writer.epoch(),
                    Some(committed.content_digest),
                    &err,
                );
                return Err(err);
            }
            Eligibility::Descriptive(
                DescriptiveReason::AfterCutoff | DescriptiveReason::OverlappingTimeBounds,
            ) => {
                let err = ForecastRefusal::RegisteredAfterAvailability {
                    question: committed.record.question.as_str().to_string(),
                    registered_upper_us: committed.recorded_upper.as_micros(),
                    cutoff_lower_us: committed.record.cutoff_rule.lower_bound().as_micros(),
                    detail: format!("forecast ineligible for gate resolution: {elig:?}"),
                };
                self.emit_fcst_refusal(
                    sink,
                    fcst_writer.epoch(),
                    Some(committed.content_digest),
                    &err,
                );
                return Err(err);
            }
            Eligibility::Descriptive(DescriptiveReason::HindcastOnly { split }) => {
                let err = ForecastRefusal::HindcastAsProspective {
                    question: committed.record.question.as_str().to_string(),
                    split: split.as_str().to_string(),
                };
                self.emit_fcst_refusal(
                    sink,
                    fcst_writer.epoch(),
                    Some(committed.content_digest),
                    &err,
                );
                return Err(err);
            }
            Eligibility::Descriptive(other) => {
                let err = ForecastRefusal::UnwitnessedForGate {
                    forecast_id: forecast_id.as_str().to_string(),
                    detail: format!("forecast is descriptive ({other:?}), not gate-eligible"),
                };
                self.emit_fcst_refusal(
                    sink,
                    fcst_writer.epoch(),
                    Some(committed.content_digest),
                    &err,
                );
                return Err(err);
            }
        }

        // Compute proper score without clipping (`None` for Void slots per ADR-FCST-10).
        let proper_loss_ppm =
            match (kind, observation) {
                (ResolutionKind::Void(_), None) => None,
                (ResolutionKind::First | ResolutionKind::Restated(_), Some(observed)) => {
                    Some(observed.score(&committed.record)?)
                }
                _ => return Err(ForecastRefusal::ScoreOutsideLossSpan {
                    field: "source_observation".into(),
                    detail:
                        "non-void resolutions require an observation; void resolutions must omit it"
                            .into(),
                }),
            };

        // Commit tape resolution onto `CELL-TAPE` (enforces `G-TAPE` first-capture + staleness `234`).
        let tape_res = Resolution {
            question: committed.record.question.clone(),
            entry: tape_entry_id,
            outcome: outcome_claim,
            kind,
            recorded_at: now,
        };
        // Resume an exact tape-side commit after an interrupted cross-cell publication.
        // A retry must never create a second First or reinterpret an existing outcome.
        if tape.head() != tape_writer.committed_head().map(|h| (h.seq, h.digest)) {
            *tape = TapeRegistry::open(store, self.world, sink)?;
        }
        let captured =
            tape.get_entry(tape_entry_id)
                .ok_or_else(|| ForecastRefusal::SourceStale {
                    lane: committed.record.lane.to_string(),
                    source: "unknown".into(),
                    detail: "resolution cites an absent capture".into(),
                })?;
        if captured.entry.lane != committed.record.lane || &captured.entry.vintage != vintage {
            return Err(ForecastRefusal::SourceStale {
                lane: committed.record.lane.to_string(),
                source: captured.entry.source.as_str().into(),
                detail: "resolution cites another lane or vintage".into(),
            });
        }
        if matches!(observation, Some(ForecastObservation::NumericMicrounits(_)))
            && !tape.has_source_documents(tape_entry_id)
        {
            return Err(ForecastRefusal::SourceStale {
                lane: committed.record.lane.to_string(),
                source: captured.entry.source.as_str().into(),
                detail: "numeric observations require authenticated source documents".into(),
            });
        }
        let committed_tape_res = if let Some(prior) = tape
            .resolutions_for_question(&committed.record.question)
            .iter()
            .find(|r| {
                r.resolution.kind == kind
                    && r.resolution.entry == tape_res.entry
                    && r.resolution.outcome == tape_res.outcome
            }) {
            // Source-backed captures cannot be reinterpreted through the older explicit
            // category API. Re-derive the result from its authenticated policy and bytes.
            if tape.has_source_documents(tape_entry_id) {
                let source_invalid = || ForecastRefusal::SourceStale {
                    lane: committed.record.lane.to_string(),
                    source: captured.entry.source.as_str().into(),
                    detail: "source capture requires its committed resolver evidence".into(),
                };
                let (binding, manifest) =
                    tape.source_evidence(prior.seq).ok_or_else(source_invalid)?;
                let observed = crate::source_resolver::reopen_source_assessment(
                    store, self.world, binding, manifest,
                )
                .map_err(|_| source_invalid())?;
                observed
                    .validate_registration(&committed)
                    .map_err(|_| source_invalid())?;
                crate::source_resolver::validate_baselines(self, &committed, &observed)
                    .map_err(|_| source_invalid())?;
                if observed.observation != observation
                    || observed.kind != kind
                    || observed.outcome != outcome_claim
                    || observed
                        .tape_entry()
                        .map_or(true, |entry| entry != captured.entry)
                {
                    return Err(ForecastRefusal::ScoreOutsideLossSpan {
                        field: "source_observation".into(),
                        detail:
                            "supplied observation differs from the authenticated source measurement"
                                .into(),
                    });
                }
            }
            self.check_observation(prior.seq, observation, kind)?;
            if let Some(applied) = self
                .applied_resolutions
                .get(&(forecast_id.clone(), prior.seq))
            {
                return Ok(applied.clone());
            }
            // This publishes a *new* forecast link even though the tape does not
            // change. A cached capture from a fenced writer cannot authorize it.
            tape_writer.check_write_authority(store, sink)?;
            if store.read_committed_head(self.world, CellId::Tape)? != tape_writer.committed_head()
            {
                return Err(ForecastRefusal::Ledger(LedgerRefusal::WriterConflict {
                    cell: CellId::Tape,
                    epoch: tape_writer.epoch(),
                    detail: "tape writer no longer covers the current head".into(),
                }));
            }
            if kind == ResolutionKind::First {
                tape.verify_first_capture_for_resolution(
                    &committed.record.lane,
                    vintage,
                    &committed.record.outcome_rule,
                    tape_entry_id,
                    now,
                    monitor,
                    sink,
                )?;
            }
            prior.clone()
        } else {
            if tape.has_source_documents(tape_entry_id) {
                return Err(ForecastRefusal::SourceStale {
                    lane: committed.record.lane.to_string(),
                    source: captured.entry.source.as_str().into(),
                    detail: "source captures resolve through their frozen source policy".into(),
                });
            }
            tape.record_resolution(
                store,
                tape_writer,
                tape_res,
                &committed.record.lane,
                vintage,
                &committed.record.outcome_rule,
                now,
                monitor,
                recorded.clone(),
                sink,
            )?
        };

        let mut deps = vec![
            (CellId::Forecast, committed.reg_seq),
            (CellId::Tape, committed_tape_res.seq),
        ];
        if let Some(observed) = observation.filter(|_| proper_loss_ppm.is_some()) {
            let bytes = observed.to_canonical_bytes()?;
            let observation = fcst_writer.append(
                store,
                AppendRequest {
                    world: self.world,
                    kind: RecordKind::ClaimCommit,
                    recorded: recorded.clone(),
                    body_bytes: bytes,
                    deps: deps.clone(),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                sink,
            )?;
            deps.push((CellId::Forecast, observation.record.seq));
        }

        // Build dependency-closed cross-cell `resolution_anchor` covering `CELL-FCST` + `CELL-TAPE`.
        let fcst_head =
            fcst_writer
                .committed_head()
                .ok_or_else(|| ForecastRefusal::UnregisteredForecast {
                    target: forecast_id.as_str().to_string(),
                    detail: "CELL-FCST has no committed head".to_string(),
                })?;
        let resolution_anchor = Anchor(vec![
            (CellId::Forecast, fcst_head.seq, fcst_head.digest),
            (
                CellId::Tape,
                committed_tape_res.seq,
                committed_tape_res.record_digest,
            ),
        ]);

        let res_payload = ResolutionPayload {
            question_id: committed.record.question.as_str().to_string(),
            forecast_id: Some(forecast_id.as_str().to_string()),
            availability_cutoff_lo_us: committed.record.cutoff_rule.lower_bound().as_micros(),
            outcome_digest: committed_tape_res.resolution_digest,
            resolution_anchor,
        };
        let fcst_res_commit = fcst_writer.append(
            store,
            AppendRequest {
                world: self.world,
                kind: RecordKind::Resolution,
                recorded,
                body_bytes: res_payload.to_canonical_bytes()?,
                deps,
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            sink,
        )?;

        self.head = Some((fcst_res_commit.record.seq, fcst_res_commit.digest));
        let outcome_rec = ForecastOutcomeRecord {
            forecast_id: forecast_id.clone(),
            tape_resolution_seq: committed_tape_res.seq,
            fcst_resolution_seq: fcst_res_commit.record.seq,
            tape_entry_id,
            outcome_claim,
            kind,
            proper_loss_ppm,
        };
        self.index_outcome(outcome_rec.clone(), observation);

        sink.emit(LedgerTraceEvent {
            event: "forecast_resolved_from_tape",
            world: self.world,
            cell: CellId::Forecast,
            epoch: fcst_writer.epoch(),
            seq: Some(fcst_res_commit.record.seq),
            digest: Some(committed_tape_res.resolution_digest),
            body: Some(outcome_claim.as_digest()),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "forecast_id={} entry={} kind={:?} loss_ppm={:?}",
                forecast_id.as_str(),
                tape_entry_id,
                kind,
                proper_loss_ppm
            ),
        });
        Ok(outcome_rec)
    }

    /// Score a set of registered forecasts strictly within a single `(author, lane)` (`226`).
    ///
    /// Enforces:
    /// - Every `ForecastId` is registered (`220 UnregisteredForecast`).
    /// - Zero pooling across authors or lanes (`226 PooledAuthorsOrLanes`), or across measurands where
    ///   the loss is in the unit of the measurand: one lane holds the dollars and counts of two issuers.
    /// - Non-stale lane at `now` (`234 SourceStale`, no waiver!).
    /// - Witnessed & eligible (`225 UnwitnessedForGate` / `221`).
    /// - Registered precision floor met (`223 PrecisionPolicyUnmet`).
    ///
    /// Returns observed proper loss and release/cluster counts. Power, sequential inference
    /// and calibration stay explicitly unavailable until their registered, executable
    /// studies are bound to this cohort; see [`LaneEvidence::unavailable_evidence`].
    /// For a report attributed to a committed cut, use [`ForecastScoringView`], which
    /// authenticates this registry and its tape at that same cut before scoring.
    pub fn score_lane_author(
        &self,
        tape: &TapeRegistry,
        forecast_ids: &[ForecastId],
        now: DcInstant,
        monitor: StalenessMonitor,
        sink: &mut dyn TraceSink,
    ) -> Result<LaneScoreReport, ForecastRefusal> {
        if forecast_ids.is_empty() {
            return Err(ForecastRefusal::UnregisteredForecast {
                target: "<empty>".to_string(),
                detail: "no forecast_ids provided to score".to_string(),
            });
        }

        let mut single_author: Option<Principal> = None;
        let mut single_lane: Option<LaneId> = None;
        let mut single_unit: Option<Option<MeasurandId>> = None;
        let mut req_epochs: u32 = 1;
        let mut req_clusters: u32 = 1;
        let mut distinct_regions: BTreeSet<String> = BTreeSet::new();
        // Multiple slots can resolve from the same release of one source.
        let mut by_release: BTreeMap<u64, (i128, u64)> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut void_slot_count: u32 = 0;

        for fid in forecast_ids {
            if !seen.insert(fid) {
                continue;
            }
            let Some(committed) = self.forecasts_by_id.get(fid) else {
                let err = ForecastRefusal::UnregisteredForecast {
                    target: fid.as_str().to_string(),
                    detail: "cannot score unregistered forecast output (`220`)".to_string(),
                };
                self.emit_fcst_refusal(sink, 0, None, &err);
                return Err(err);
            };

            // Reject pooled authors or pooled lanes (`226 PooledAuthorsOrLanes`).
            let pooling_guard = self.guards.enforces(LedgerGuard::SingleAuthorLane);
            if let Some(ref a) = single_author {
                if pooling_guard && *a != committed.record.author {
                    let err = ForecastRefusal::PooledAuthorsOrLanes {
                        detail: format!(
                            "cannot pool scores across distinct authors `{}` and `{}`",
                            a.canonical_label(),
                            committed.record.author.canonical_label()
                        ),
                    };
                    self.emit_fcst_refusal(sink, 0, Some(committed.content_digest), &err);
                    return Err(err);
                }
            } else {
                single_author = Some(committed.record.author.clone());
            }

            if let Some(ref l) = single_lane {
                if pooling_guard && *l != committed.record.lane {
                    let err = ForecastRefusal::PooledAuthorsOrLanes {
                        detail: format!(
                            "cannot pool scores across distinct lanes `{l}` and `{}`",
                            committed.record.lane
                        ),
                    };
                    self.emit_fcst_refusal(sink, 0, Some(committed.content_digest), &err);
                    return Err(err);
                }
            } else {
                single_lane = Some(committed.record.lane.clone());
            }

            // A categorical loss has no unit. Any other is as large as the figure it is about.
            let unit = (!matches!(
                committed.record.distribution,
                ForecastDistribution::Categorical { .. }
            ))
            .then(|| committed.record.measurand.clone());
            let pooled = single_unit.get_or_insert_with(|| unit.clone());
            if pooling_guard && *pooled != unit {
                let name = |unit: &Option<MeasurandId>| {
                    unit.as_ref()
                        .map_or("categories".to_owned(), |id| id.as_str().to_owned())
                };
                let err = ForecastRefusal::PooledAuthorsOrLanes {
                    detail: format!(
                        "cannot average losses in the units of `{}` and `{}`",
                        name(pooled),
                        name(&unit)
                    ),
                };
                self.emit_fcst_refusal(sink, 0, Some(committed.content_digest), &err);
                return Err(err);
            }

            let elig = evaluate_eligibility(
                committed.record.world,
                &committed.record.purpose,
                committed.record.cutoff_rule,
                committed.record.registered_at,
                committed.recorded_upper,
                committed.witness.as_ref(),
            );
            if !elig.is_eligible() {
                let err = match elig {
                    Eligibility::Descriptive(
                        DescriptiveReason::Unwitnessed
                        | DescriptiveReason::NonPrimaryView
                        | DescriptiveReason::NonAccessUnattested,
                    ) => {
                        ForecastRefusal::UnwitnessedForGate {
                            forecast_id: fid.as_str().to_string(),
                            detail: format!("descriptive forecast {elig:?} cannot enter gate scoring"),
                        }
                    }
                    Eligibility::Descriptive(DescriptiveReason::HindcastOnly { split }) => {
                        ForecastRefusal::HindcastAsProspective {
                            question: committed.record.question.as_str().to_string(),
                            split: split.as_str().to_string(),
                        }
                    }
                    _ => ForecastRefusal::RegisteredAfterAvailability {
                        question: committed.record.question.as_str().to_string(),
                        registered_upper_us: committed.recorded_upper.as_micros(),
                        cutoff_lower_us: committed.record.cutoff_rule.lower_bound().as_micros(),
                        detail: format!("ineligible forecast {elig:?} cannot enter gate scoring"),
                    },
                };
                self.emit_fcst_refusal(sink, 0, Some(committed.content_digest), &err);
                return Err(err);
            }

            req_epochs = req_epochs.max(committed.record.min_resolved_epochs_for_precision);
            req_clusters = req_clusters.max(committed.record.min_clusters_for_precision);

            if let Some(outcome) = self.outcome(fid) {
                if matches!(outcome.kind, ResolutionKind::Restated(_)) {
                    return Err(ForecastRefusal::ScoreOutsideLossSpan {
                        field: "resolution_kind".into(),
                        detail: "a restatement cannot stand in for the first-vintage score".into(),
                    });
                }
                match outcome.proper_loss_ppm {
                    Some(loss) => {
                        let capture = tape
                            .get_entry(outcome.tape_entry_id)
                            .filter(|capture| capture.entry.lane == committed.record.lane)
                            .ok_or_else(|| ForecastRefusal::SourceStale {
                                lane: committed.record.lane.as_str().to_owned(),
                                source: "unknown".to_owned(),
                                detail: "score requires its registered lane's resolution capture"
                                    .to_owned(),
                            })?;
                        let (sum, count) = by_release.entry(capture.seq).or_default();
                        *sum += i128::from(loss);
                        *count += 1;
                        distinct_regions.insert(committed.record.segment.region.clone());
                    }
                    None if matches!(outcome.kind, ResolutionKind::Void(_)) => {
                        void_slot_count = void_slot_count.saturating_add(1)
                    }
                    None => {
                        return Err(ForecastRefusal::ScoreOutsideLossSpan {
                            field: "outcome_category_index".into(),
                            detail: "historical resolution has no recorded scoring category".into(),
                        });
                    }
                }
            }
        }

        let author = single_author.expect("non-empty");
        let lane = single_lane.expect("non-empty");

        // Enforce lane freshness (`234 SourceStale`, NO waiver for gate-eligible scoring!).
        let status = tape.tape_status(&lane, now, monitor, sink);
        if status.state.is_stale() {
            let err = ForecastRefusal::SourceStale {
                lane: lane.as_str().to_string(),
                source: status
                    .source
                    .map_or_else(|| "unknown".to_string(), |s| s.as_str().to_string()),
                detail: format!(
                    "lane `{lane}` is Stale; gate-eligible scoring refuses 234 with no waiver"
                ),
            };
            self.emit_fcst_refusal(sink, 0, None, &err);
            return Err(err);
        }

        // Enforce registered precision policy (`223 PrecisionPolicyUnmet`).
        let actual_epochs = u32::try_from(by_release.len()).unwrap_or(u32::MAX);
        let actual_clusters = u32::try_from(distinct_regions.len()).unwrap_or(u32::MAX);
        if actual_epochs < req_epochs || actual_clusters < req_clusters {
            let err = ForecastRefusal::PrecisionPolicyUnmet {
                lane: lane.as_str().to_string(),
                required_epochs: req_epochs,
                actual_epochs,
                required_clusters: req_clusters,
                actual_clusters,
                detail: format!(
                    "resolved epochs {actual_epochs} < {req_epochs} or clusters {actual_clusters} < {req_clusters}"
                ),
            };
            self.emit_fcst_refusal(sink, 0, None, &err);
            return Err(err);
        }

        // Actual proper loss is descriptive evidence, not a sequential study. A symbolic
        // loss-transform name does not bind executable observations or a release/void schedule.
        let scored_count: u64 = by_release.values().map(|(_, count)| count).sum();
        let sum_loss: i128 = by_release.values().map(|(sum, _)| sum).sum();
        let mean_proper_loss_ppm = (sum_loss / i128::from(scored_count.max(1))) as i64;
        let lane_evidence = LaneEvidence::descriptive(actual_epochs, true);

        Ok(LaneScoreReport {
            author,
            lane,
            eligible_scored_count: u32::try_from(scored_count).unwrap_or(u32::MAX),
            void_slot_count,
            distinct_clusters: actual_clusters,
            mean_proper_loss_ppm,
            sequential_log_e_value_ppm: None,
            lane_evidence,
        })
    }

    /// Library query (`forecast due`): return unresolved forecasts whose cutoff precedes `now`.
    /// Descriptive secondary views are retained in history, never queued for gate resolution.
    #[must_use]
    pub fn due(&self, now: DcInstant) -> Vec<&CommittedForecast> {
        self.forecasts_by_id
            .values()
            .filter(|c| {
                c.record.purpose != ForecastPurpose::ProspectiveSecondaryView
                    && !self.outcomes_by_id.contains_key(&c.forecast_id)
                    && c.record.cutoff_rule.lower_bound() <= now
            })
            .collect()
    }

    /// Library query (`forecast ledger`): list all committed forecasts in deterministic `ForecastId` order.
    #[must_use]
    pub fn ledger_records(&self) -> Vec<&CommittedForecast> {
        self.forecasts_by_id.values().collect()
    }

    /// Library query (`forecast lanes`): list distinct lanes with registered forecasts.
    #[must_use]
    pub fn lanes(&self) -> BTreeSet<LaneId> {
        self.forecasts_by_id
            .values()
            .map(|c| c.record.lane.clone())
            .collect()
    }

    /// Look up one committed forecast by [`ForecastId`].
    #[must_use]
    pub fn get(&self, id: &ForecastId) -> Option<&CommittedForecast> {
        self.forecasts_by_id.get(id)
    }

    fn emit_fcst_refusal(
        &self,
        sink: &mut dyn TraceSink,
        epoch: u64,
        digest: Option<Digest32>,
        err: &ForecastRefusal,
    ) {
        sink.emit(LedgerTraceEvent {
            event: "forecast_refusal",
            world: self.world,
            cell: CellId::Forecast,
            epoch,
            seq: None,
            digest,
            body: None,
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.to_string(),
        });
    }
}

// ============================================================================
// Deterministic ReplayKernel for `CELL-FCST` (`INV-DET-1`, `INV-LEDGER-2`)
// ============================================================================

/// Deterministic `Exact` [`ReplayKernel`] rebuilding the complete `FMT-FCST-1` forecast registry,
/// witnesses, and resolutions strictly from committed `CELL-FCST` ledger records.
#[derive(Clone, Debug)]
pub struct ForecastRegistryProjectionKernel {
    id: KernelId,
    /// Full `FMT-FCST-1` records decoded from `RecordKind::ClaimCommit` on `CELL-FCST`.
    pub records: BTreeMap<ForecastId, (u64, Digest32, ForecastRecord)>,
    /// Committed `RegistrationPayload` records indexed by `ForecastId`.
    pub registrations: BTreeMap<String, (u64, RegistrationPayload)>,
    /// Committed `FMT-WITN-1` witness bounds indexed by `ForecastId`.
    pub witnesses: BTreeMap<ForecastId, (u64, WitnessTimeBound)>,
    /// Committed `ResolutionPayload` records indexed by `seq`.
    pub resolutions: BTreeMap<u64, ResolutionPayload>,
}

impl Default for ForecastRegistryProjectionKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl ForecastRegistryProjectionKernel {
    /// Construct a fresh `ForecastRegistryProjectionKernel` (`DeterminismClass::Exact`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: KernelId::parse("fdcare.ledger.forecast_registry_projection")
                .expect("static kernel id is valid"),
            records: BTreeMap::new(),
            registrations: BTreeMap::new(),
            witnesses: BTreeMap::new(),
            resolutions: BTreeMap::new(),
        }
    }
}

impl ReplayKernel for ForecastRegistryProjectionKernel {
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
            RecordKind::ClaimCommit => {
                if body_bytes.len() >= 4 && body_bytes[0..4] == FMT_FCST_MAGIC {
                    let fcst = ForecastRecord::decode_canonical(body_bytes).map_err(|e| {
                        LedgerRefusal::InvalidInput {
                            detail: format!("FMT-FCST-1 decode failed at seq {}: {e}", record.seq),
                        }
                    })?;
                    let digest =
                        fcst.content_digest()
                            .map_err(|e| LedgerRefusal::InvalidInput {
                                detail: e.to_string(),
                            })?;
                    let fid = fcst
                        .forecast_id()
                        .map_err(|e| LedgerRefusal::InvalidInput {
                            detail: e.to_string(),
                        })?;
                    self.records.insert(fid, (record.seq, digest, fcst));
                }
            }
            RecordKind::Registration => {
                let reg = RegistrationPayload::decode_canonical(body_bytes)?;
                self.registrations
                    .insert(reg.forecast_id.clone(), (record.seq, reg));
            }
            RecordKind::Witness => {
                if body_bytes.len() >= 4 && body_bytes[0..4] == FMT_WITN_MAGIC {
                    let (fid, wb) =
                        WitnessTimeBound::decode_committed_bytes(body_bytes).map_err(|e| {
                            LedgerRefusal::InvalidInput {
                                detail: format!(
                                    "FMT-WITN-1 decode failed at seq {}: {e}",
                                    record.seq
                                ),
                            }
                        })?;
                    self.witnesses.insert(fid, (record.seq, wb));
                }
            }
            RecordKind::Resolution => {
                let res = ResolutionPayload::decode_canonical(body_bytes)?;
                self.resolutions.insert(record.seq, res);
            }
            _ => {}
        }
        Ok(())
    }

    fn state_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(FCST_PROJ_DOMAIN);
        h.update(&(self.records.len() as u64).to_le_bytes());
        for (fid, (seq, digest, rec)) in &self.records {
            h.update(&(fid.as_str().len() as u32).to_le_bytes());
            h.update(fid.as_str().as_bytes());
            h.update(&seq.to_le_bytes());
            h.update(digest.as_bytes());
            if let Ok(bytes) = rec.to_canonical_bytes() {
                h.update(&(bytes.len() as u64).to_le_bytes());
                h.update(&bytes);
            }
        }
        h.update(&(self.registrations.len() as u64).to_le_bytes());
        for (fid, (seq, reg)) in &self.registrations {
            h.update(&(fid.len() as u32).to_le_bytes());
            h.update(fid.as_bytes());
            h.update(&seq.to_le_bytes());
            h.update(reg.prediction_digest.as_bytes());
        }
        h.update(&(self.witnesses.len() as u64).to_le_bytes());
        for (fid, (seq, wb)) in &self.witnesses {
            h.update(&(fid.as_str().len() as u32).to_le_bytes());
            h.update(fid.as_str().as_bytes());
            h.update(&seq.to_le_bytes());
            h.update(&wb.accepted_lo.as_micros().to_le_bytes());
            h.update(&wb.accepted_hi.as_micros().to_le_bytes());
            h.update(wb.detached_token_digest.as_bytes());
            h.push_bool(wb.verified);
        }
        h.update(&(self.resolutions.len() as u64).to_le_bytes());
        for (&seq, res) in &self.resolutions {
            h.update(&seq.to_le_bytes());
            h.update(&(res.question_id.len() as u32).to_le_bytes());
            h.update(res.question_id.as_bytes());
            h.update(res.outcome_digest.as_bytes());
        }
        Digest32::from_bytes(h.finalize().0)
    }
}

trait Blake3BoolExt {
    fn push_bool(&mut self, b: bool);
}

impl Blake3BoolExt for Blake3 {
    fn push_bool(&mut self, b: bool) {
        self.update(&[u8::from(b)]);
    }
}

// ============================================================================
// Unit Tests (`unit:fdcare-ledger::forecast`, BD-033)
// ============================================================================

#[cfg(test)]
mod tests {
    mod assessment;
    mod secondary_views;

    use super::*;
    use crate::ledger::{InMemoryFaultStore, LedgerReader, NoopTraceSink, VecTraceSink};
    use crate::replay::{ForecastProjectionKernel, replay_at_anchor, verify_replay_match};
    use crate::tape::{
        Section10Lane, SnapshotId, SourceManifestRef, TapeEntry, TapeProjectionKernel,
    };
    use fdcare_core::ids::AnchorEntry;
    use fdcare_core::lift::philox::philox4x32_10;
    use fdcare_core::time::Duration;

    fn valid_null_contract() -> NullContract {
        NullContract {
            filtration: FiltrationSpec::conditional("F_{t-1}: prior tape vintages").expect("filt"),
            direction: NullDirection::AtMost { mu0_ppm: 500_000 },
            update_block: UpdateBlock::new("county-month", 1).expect("ub"),
            loss_transform: LossTransform::bounded("scaled-log-diff").expect("lt"),
            lambda: LambdaRange::new(0, 500_000).expect("lam"),
            scope: GuaranteeScope::SingleLane,
            allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest).expect("ea"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn make_record(
        world: WorldKind,
        question: &str,
        slot: &str,
        author_kind: PrincipalKind,
        author_id: &str,
        lane: Section10Lane,
        purpose: ForecastPurpose,
        t_reg_secs: i64,
        t_cut_secs: i64,
        probs_ppm: Vec<u32>,
    ) -> ForecastRecord {
        let author = Principal::new(author_kind, author_id).expect("author");
        ForecastRecord {
            question: QuestionId::parse(question).expect("q"),
            slot: SlotId::parse(slot).expect("slot"),
            author: author.clone(),
            lane: lane.lane_id(),
            segment: SegmentKey {
                family: ModelFamilyId::mint("model-fam-1").expect("fam"),
                estimand: "monthly-deaths".to_string(),
                lane: lane.lane_id(),
                region: "US-TX-48201".to_string(),
                horizon_days: 30,
                author,
            },
            measurand: MeasurandId::mint("deaths.provisional.residence").expect("meas"),
            world,
            purpose,
            test_regime: TestRegime::SequentialEProcess,
            registration_rule: RegistrationRule::Strict,
            cutoff_rule: CutoffRule::StrictValidStart(
                DcInstant::from_secs(t_cut_secs).expect("cut"),
            ),
            outcome_rule: lane.default_outcome_rule(),
            scoring_rule: ScoringRule::Log {
                min_mass: Ratio::new(1, 100).expect("ratio"),
            },
            null_contract: valid_null_contract(),
            required_baselines: vec!["seasonal-naive".to_string()],
            min_resolved_epochs_for_precision: 1,
            min_clusters_for_precision: 1,
            distribution: ForecastDistribution::categorical_ppm(probs_ppm).expect("dist"),
            registered_at: DcInstant::from_secs(t_reg_secs).expect("reg"),
            code_digest: Digest32::blake3(b"model-code-v1"),
            config_digest: Digest32::blake3(b"model-config-v1"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_tape_snap(
        store: &mut InMemoryFaultStore,
        tape_writer: &mut LedgerWriter,
        tape: &mut TapeRegistry,
        spec: Section10Lane,
        vintage: &str,
        snap: &str,
        captured_secs: i64,
        sink: &mut dyn TraceSink,
    ) -> TapeEntryId {
        let captured = DcInstant::from_secs(captured_secs).expect("ts");
        let v = VintageRef::mint(vintage).expect("v");
        let s = SnapshotId::parse(snap).expect("s");
        let content_digest = Digest32::blake3(format!("content:{vintage}:{snap}").as_bytes());
        let terms_digest = Digest32::blake3(b"terms-v1");
        let manifest_digest = SourceManifestRef {
            source: spec.source_id(),
            vintage: v.clone(),
            snapshot: s.clone(),
            captured,
            content_digest,
            terms_digest,
            endpoint_url: spec.default_endpoint_url().to_string(),
        }
        .manifest_digest()
        .expect("manifest");
        let entry = TapeEntry {
            source: spec.source_id(),
            lane: spec.lane_id(),
            vintage: v,
            population_vintage: spec
                .requires_population_vintage()
                .then(|| VintageRef::mint("pop-2025-v1").expect("pop")),
            snapshot: s,
            manifest_digest,
            content_digest,
            terms_digest,
            captured,
            release_available_lo: captured,
            endpoint_url: spec.default_endpoint_url().to_string(),
            lane_state: crate::tape::LaneState::Live,
        };
        let rt = RecordTime::new(captured.as_micros(), "sim-tape", 0).expect("rt");
        tape.append_entry(store, tape_writer, entry, rt, sink)
            .expect("commit tape entry")
            .entry_id
    }

    #[test]
    fn fmt_fcst_1_canonical_round_trip_and_field_mutation_changes_digest() {
        let base = make_record(
            WorldKind::Sim,
            "q-golden-01",
            "slot-01",
            PrincipalKind::Baseline,
            "seasonal-naive",
            Section10Lane::WonderProvisionalResidence,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".to_string(),
            },
            1_770_000_000,
            1_770_086_400,
            vec![600_000, 400_000],
        );
        let bytes = base.to_canonical_bytes().expect("encode FMT-FCST-1");
        assert_eq!(&bytes[0..4], b"FDFC");
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 1);
        let decoded = ForecastRecord::decode_canonical(&bytes).expect("decode FMT-FCST-1");
        assert_eq!(decoded, base);
        let base_id = base.forecast_id().expect("fid");

        // Mutating individual fields must change canonical digest.
        let mut r1 = base.clone();
        r1.distribution = ForecastDistribution::categorical_ppm(vec![599_999, 400_001]).unwrap();
        assert_ne!(r1.forecast_id().unwrap(), base_id);

        let mut r2 = base.clone();
        r2.registered_at = DcInstant::from_secs(1_770_000_001).unwrap();
        assert_ne!(r2.forecast_id().unwrap(), base_id);

        let mut r3 = base.clone();
        r3.code_digest = Digest32::blake3(b"different-code");
        assert_ne!(r3.forecast_id().unwrap(), base_id);

        let mut r4 = base.clone();
        r4.config_digest = Digest32::blake3(b"different-cfg");
        assert_ne!(r4.forecast_id().unwrap(), base_id);

        let mut r5 = base;
        r5.null_contract.allocation =
            ErrorAllocation::new(100, ErrorAllocationMethod::EBh).unwrap();
        assert_ne!(r5.forecast_id().unwrap(), base_id);

        // Malformed/truncated/trailing decode rejected.
        assert!(ForecastRecord::decode_canonical(b"NOPE").is_err());
        assert!(ForecastRecord::decode_canonical(&bytes[..bytes.len() - 1]).is_err());
        let mut extra = bytes;
        extra.push(0xAA);
        assert!(ForecastRecord::decode_canonical(&extra).is_err());
    }

    #[test]
    fn idempotent_registration_and_edit_refuses_230() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
                .expect("writer");
        let mut reg = ForecastRegistry::new(WorldKind::Sim);

        let rec = make_record(
            WorldKind::Sim,
            "q-idem-01",
            "slot-01",
            PrincipalKind::Baseline,
            "seasonal-naive",
            Section10Lane::WonderProvisionalResidence,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".to_string(),
            },
            1_770_000_000,
            1_770_086_400,
            vec![500_000, 500_000],
        );
        let rt = RecordTime::new(1_770_000_000 * 1_000_000, "sim", 0).expect("rt");
        let c1 = reg
            .register(
                &mut store,
                &mut writer,
                rec.clone(),
                None,
                rt.clone(),
                &mut sink,
            )
            .expect("first register");

        // Exact retry by `(question, slot, author)` returns original ForecastId without duplicate.
        let c1_retry = reg
            .register(
                &mut store,
                &mut writer,
                rec.clone(),
                None,
                rt.clone(),
                &mut sink,
            )
            .expect("idempotent retry");
        assert_eq!(c1_retry.forecast_id, c1.forecast_id);
        assert_eq!(reg.ledger_records().len(), 1);

        // Attempting to amend/edit the same `(question, slot, author)` with changed distribution refuses 230.
        let mut edited = rec;
        edited.distribution =
            ForecastDistribution::categorical_ppm(vec![700_000, 300_000]).unwrap();
        let err = reg
            .register(&mut store, &mut writer, edited, None, rt.clone(), &mut sink)
            .expect_err("edit must refuse 230");
        assert_eq!(err.code(), 230);
        assert_eq!(err.exit_code(), 6);

        // Explicit attempt_amend_forecast also refuses 230.
        let err2 = reg
            .attempt_amend_forecast(&c1.forecast_id, &mut sink)
            .expect_err("amend must refuse 230");
        assert_eq!(err2.code(), 230);
        assert_eq!(err2.exit_code(), 6);

        // Later view on same question succeeds as a SEPARATE non-primary record with its own slot.
        let mut secondary = make_record(
            WorldKind::Sim,
            "q-idem-01",
            "slot-01-followup-view",
            PrincipalKind::Baseline,
            "seasonal-naive",
            Section10Lane::WonderProvisionalResidence,
            ForecastPurpose::ProspectiveSecondaryView,
            1_770_010_000,
            1_770_086_400,
            vec![700_000, 300_000],
        );
        secondary.required_baselines.clear();
        let c_sec = reg
            .register(&mut store, &mut writer, secondary, None, rt, &mut sink)
            .expect("separate non-primary view succeeds");
        assert_ne!(c_sec.forecast_id, c1.forecast_id);
    }

    #[test]
    fn named_fixtures_for_all_refusals_220_to_230_234_238_and_247() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();
        let mut fcst_writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
                .expect("fcst writer");
        let mut tape_writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink)
                .expect("tape writer");
        let mut tape = TapeRegistry::new(WorldKind::Sim);
        let mut reg = ForecastRegistry::new(WorldKind::Sim);

        let lane = Section10Lane::WonderProvisionalResidence;
        let t0 = 1_770_000_000_i64;
        let t_cut = t0 + 86_400;
        let rt0 = RecordTime::new(t0 * 1_000_000, "sim", 0).expect("rt");
        let mon = StalenessMonitor::new(lane.default_max_age()).expect("mon");

        let snap1 = commit_tape_snap(
            &mut store,
            &mut tape_writer,
            &mut tape,
            lane,
            "2026-01",
            "snap-1",
            t_cut + 3600,
            &mut sink,
        );

        // --- Fixture 220: UnregisteredForecast ---
        let bogus_fid = ForecastId::mint("fcst:unregistered-000").expect("fid");
        let err_220 = reg
            .score_lane_author(
                &tape,
                &[bogus_fid],
                DcInstant::from_secs(t_cut + 7200).unwrap(),
                mon,
                &mut sink,
            )
            .expect_err("220");
        assert_eq!(err_220.code(), 220);
        assert_eq!(err_220.exit_code(), 3);

        // --- Fixture 222: BaselineMissing ---
        let primary_no_base = make_record(
            WorldKind::Sim,
            "q-222",
            "slot-1",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t0,
            t_cut,
            vec![500_000, 500_000],
        );
        let err_222 = reg
            .register(
                &mut store,
                &mut fcst_writer,
                primary_no_base,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect_err("222");
        assert_eq!(err_222.code(), 222);
        assert_eq!(err_222.exit_code(), 3);

        // Register mandatory baseline first so subsequent primary tests can pass 222.
        let baseline_rec = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-base",
            PrincipalKind::Baseline,
            "seasonal-naive",
            lane,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".to_string(),
            },
            t0,
            t_cut,
            vec![500_000, 500_000],
        );
        let c_base = reg
            .register(
                &mut store,
                &mut fcst_writer,
                baseline_rec,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect("baseline ok");

        // --- Fixture 221: RegisteredAfterAvailability ---
        let late_primary = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-late",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t_cut, // at cutoff -> refused!
            t_cut,
            vec![600_000, 400_000],
        );
        let err_221 = reg
            .register(
                &mut store,
                &mut fcst_writer,
                late_primary,
                None,
                RecordTime::new(t_cut * 1_000_000, "sim", 0).unwrap(),
                &mut sink,
            )
            .expect_err("221");
        assert_eq!(err_221.code(), 221);
        assert_eq!(err_221.exit_code(), 3);

        // --- Fixture 224: HindcastAsProspective ---
        let hindcast = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-hind",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::Hindcast {
                split: VintageSplitId::mint("split-2024").expect("split"),
            },
            t0,
            t_cut,
            vec![500_000, 500_000],
        );
        let err_224 = reg
            .register_prospective(
                &mut store,
                &mut fcst_writer,
                hindcast,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect_err("224");
        assert_eq!(err_224.code(), 224);
        assert_eq!(err_224.exit_code(), 3);

        // --- Fixture 227: MixedTestRegime ---
        let mut fixed_n = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-fixed",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t0,
            t_cut,
            vec![550_000, 450_000],
        );
        fixed_n.test_regime = TestRegime::FixedN { target_n: 50 };
        let err_227 = reg
            .register(
                &mut store,
                &mut fcst_writer,
                fixed_n,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect_err("227");
        assert_eq!(err_227.code(), 227);
        assert_eq!(err_227.exit_code(), 3);

        // --- Fixture 228: ScoreOutsideLossSpan (Log min_mass binary p=0.0001 < 0.01, zero clipping!) ---
        let low_mass = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-low-mass",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t0,
            t_cut,
            vec![100, 999_900], // p = 0.0001 < min_mass 1/100 = 0.01!
        );
        let err_228_lo = reg
            .register(
                &mut store,
                &mut fcst_writer,
                low_mass,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect_err("228 low p");
        assert_eq!(err_228_lo.code(), 228);
        assert_eq!(err_228_lo.exit_code(), 3);

        // Also checks 1 - p < min_mass!
        let high_mass = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-high-mass",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t0,
            t_cut,
            vec![999_900, 100], // 1 - p = 0.0001 < min_mass 0.01!
        );
        let err_228_hi = reg
            .register(
                &mut store,
                &mut fcst_writer,
                high_mass,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect_err("228 low 1-p");
        assert_eq!(err_228_hi.code(), 228);
        assert_eq!(err_228_hi.exit_code(), 3);

        // --- Fixture 247: NullContractInvalid (marginal-mean-only & wrong lambda sign) ---
        let mut bad_null_marginal = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-bad-null-1",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t0,
            t_cut,
            vec![500_000, 500_000],
        );
        bad_null_marginal.null_contract.filtration = FiltrationSpec::MarginalMeanOnly;
        let err_247_a = reg
            .register(
                &mut store,
                &mut fcst_writer,
                bad_null_marginal,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect_err("247 marginal");
        assert_eq!(err_247_a.code(), 247);
        assert_eq!(err_247_a.exit_code(), 3);

        let mut bad_null_sign = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-bad-null-2",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t0,
            t_cut,
            vec![500_000, 500_000],
        );
        bad_null_sign.null_contract.direction = NullDirection::AtMost { mu0_ppm: 500_000 };
        bad_null_sign.null_contract.lambda = LambdaRange::new(-500_000, -10_000).unwrap();
        let err_247_b = reg
            .register(
                &mut store,
                &mut fcst_writer,
                bad_null_sign,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect_err("247 lambda sign");
        assert_eq!(err_247_b.code(), 247);
        assert_eq!(err_247_b.exit_code(), 3);

        // Register a valid primary forecast requiring 2 epochs for precision floor test (`223`).
        let mut primary_ok = make_record(
            WorldKind::Sim,
            "q-main",
            "slot-primary-1",
            PrincipalKind::Model,
            "model-alpha",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t0,
            t_cut,
            vec![650_000, 350_000],
        );
        primary_ok.min_resolved_epochs_for_precision = 2;
        let c_prim = reg
            .register(
                &mut store,
                &mut fcst_writer,
                primary_ok,
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect("primary ok");

        // --- Fixture 230: ForecastAmendmentForbidden ---
        let err_230 = reg
            .attempt_amend_forecast(&c_prim.forecast_id, &mut sink)
            .expect_err("230");
        assert_eq!(err_230.code(), 230);
        assert_eq!(err_230.exit_code(), 6);

        // Resolve primary from first-capture snapshot.
        reg.resolve_from_tape(
            &mut store,
            &mut fcst_writer,
            &mut tape_writer,
            &mut tape,
            &c_prim.forecast_id,
            &VintageRef::mint("2026-01").unwrap(),
            snap1,
            ClaimId::from_digest(Digest32::blake3(b"outcome-1")),
            Some(0),
            ResolutionKind::First,
            DcInstant::from_secs(t_cut + 7200).unwrap(),
            mon,
            RecordTime::new((t_cut + 7200) * 1_000_000, "sim", 0).unwrap(),
            &mut sink,
        )
        .expect("resolve primary");

        // --- Fixture 223: PrecisionPolicyUnmet (1 resolved < 2 required) ---
        let err_223 = reg
            .score_lane_author(
                &tape,
                std::slice::from_ref(&c_prim.forecast_id),
                DcInstant::from_secs(t_cut + 7200).unwrap(),
                mon,
                &mut sink,
            )
            .expect_err("223");
        assert_eq!(err_223.code(), 223);
        assert_eq!(err_223.exit_code(), 3);

        let duplicate = vec![c_prim.forecast_id.clone(), c_prim.forecast_id.clone()];
        let error = reg
            .score_lane_author(
                &tape,
                &duplicate,
                DcInstant::from_secs(t_cut + 7200).unwrap(),
                mon,
                &mut sink,
            )
            .expect_err("repeating a forecast cannot meet a two-release precision floor");
        assert!(matches!(
            error,
            ForecastRefusal::PrecisionPolicyUnmet {
                actual_epochs: 1,
                ..
            }
        ));

        // --- Fixture 226: PooledAuthorsOrLanes (baseline author + model-alpha author) ---
        let err_226 = reg
            .score_lane_author(
                &tape,
                &[c_base.forecast_id.clone(), c_prim.forecast_id.clone()],
                DcInstant::from_secs(t_cut + 7200).unwrap(),
                mon,
                &mut sink,
            )
            .expect_err("226 pooled authors");
        assert_eq!(err_226.code(), 226);
        assert_eq!(err_226.exit_code(), 3);

        // --- Fixture 234: SourceStale (scoring when lane is stale, zero waiver) ---
        let stale_now = DcInstant::from_secs(t_cut + 60 * 86_400).unwrap();
        let err_234 = reg
            .score_lane_author(
                &tape,
                std::slice::from_ref(&c_prim.forecast_id),
                stale_now,
                mon,
                &mut sink,
            )
            .expect_err("234 stale scoring");
        assert_eq!(err_234.code(), 234);
        assert_eq!(err_234.exit_code(), 6);

        // --- Fixture 225: UnwitnessedForGate (Shadow world without witness) ---
        let mut shadow_store = InMemoryFaultStore::default();
        let mut shadow_fcst_writer = LedgerWriter::open(
            &mut shadow_store,
            WorldKind::Shadow,
            CellId::Forecast,
            1,
            &mut sink,
        )
        .expect("shadow writer");
        let mut shadow_reg = ForecastRegistry::new(WorldKind::Shadow);
        let shadow_base = make_record(
            WorldKind::Shadow,
            "q-shadow",
            "slot-s1",
            PrincipalKind::Baseline,
            "seasonal-naive",
            lane,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".to_string(),
            },
            t0,
            t_cut,
            vec![500_000, 500_000],
        );
        let c_shadow = shadow_reg
            .register(
                &mut shadow_store,
                &mut shadow_fcst_writer,
                shadow_base,
                None,
                rt0,
                &mut sink,
            )
            .expect("shadow register unwitnessed stays descriptive");
        let err_225 = shadow_reg
            .score_lane_author(
                &tape,
                &[c_shadow.forecast_id],
                DcInstant::from_secs(t_cut + 7200).unwrap(),
                mon,
                &mut sink,
            )
            .expect_err("225 unwitnessed");
        assert_eq!(err_225.code(), 225);
        assert_eq!(err_225.exit_code(), 3);

        // --- Fixture 229: SkillClaimWording (missing "on eligible public cells" when void > 0) ---
        let err_229 =
            validate_skill_claim_wording("Model beats baseline across all counties", 1, true, true)
                .expect_err("229");
        assert_eq!(err_229.code(), 229);
        assert_eq!(err_229.exit_code(), 3);
        assert!(
            validate_skill_claim_wording(
                "Model improves log score vs seasonal-naive on eligible public cells",
                1,
                true,
                true,
            )
            .is_ok()
        );

        // --- Fixture 238: ForgedComputedField on ForecastAssessment wire decode ---
        let cut_anchor = AnchorRef::from_anchor_entries(&[AnchorEntry::new(
            "CELL-FCST",
            c_prim.reg_seq,
            c_prim.reg_record_digest,
        )
        .unwrap()])
        .unwrap();
        let legitimate = reg
            .assess_at_cut(&c_prim.forecast_id, cut_anchor, &mut sink)
            .expect("assess");
        let mut forged_wire = legitimate.to_wire_bytes().expect("wire");
        // Flip the eligibility byte right after magic(4) + ver(2) + fid_len(4) + fid_bytes.
        let elig_offset = 6 + 4 + c_prim.forecast_id.as_str().len();
        assert_eq!(forged_wire[elig_offset], 0); // Eligible
        forged_wire[elig_offset] = 1; // Descriptive
        forged_wire.insert(elig_offset + 1, 0); // DescriptiveReason::AfterCutoff
        let err_238 = ForecastAssessment::decode_wire_verified(&forged_wire, &legitimate)
            .expect_err("forged assessment must refuse 238");
        assert_eq!(err_238.code(), 238);
        assert_eq!(err_238.exit_code(), 8);

        // Clean wire decodes cleanly!
        let clean_wire = legitimate.to_wire_bytes().expect("wire");
        let verified = ForecastAssessment::decode_wire_verified(&clean_wire, &legitimate)
            .expect("clean assessment verifies");
        assert_eq!(verified, legitimate);

        // Verify ALL codes exist in the embedded authoritative M0 RefusalCatalog!
        let cat = RefusalCatalog::embedded_m0();
        for err in [
            err_220, err_221, err_222, err_223, err_224, err_225, err_226, err_227, err_228_lo,
            err_229, err_230, err_234, err_238, err_247_a,
        ] {
            let raised = err.to_refusal(cat).expect("must raise in RefusalCatalog");
            assert_eq!(raised.code().as_u16(), err.code());
            assert_eq!(raised.exit().as_u8(), err.exit_code());
        }
    }

    #[test]
    fn gate_tape_01_e_zero_eligible_after_or_overlapping_cutoff_property_test() {
        // Philox4x32-10 seeded deterministic property test over 2,500 random registration,
        // cutoff, and witness-interval orders (`GATE-TAPE-01 (e)`).
        let base_ts: i64 = 1_770_000_000 * 1_000_000;
        let mut eligible_after_or_overlap: usize = 0;
        let mut eligible_strictly_before: usize = 0;

        for seed in 0u64..2_500 {
            let [w0, w1, w2, w3] =
                philox4x32_10([seed as u32, (seed >> 32) as u32, 0xF0C5, 1], [0x33, 0x10]);
            let cutoff_off = i64::from(w0 % 200_000) * 1_000_000;
            let reg_off = i64::from(w1 % 200_000) * 1_000_000;
            let span_us = i64::from(w2 % 50_000) * 1_000_000;
            let wit_lo_off = i64::from((w3 & 0xFFFF) % 200_000) * 1_000_000;
            let wit_span_us = i64::from(((w3 >> 16) & 0xFFFF) % 50_000) * 1_000_000;

            let cutoff_lo = DcInstant::from_micros(base_ts + cutoff_off);
            let rec_lo = DcInstant::from_micros(base_ts + reg_off);
            let rec_hi = DcInstant::from_micros(base_ts + reg_off + span_us);
            let wit_lo = DcInstant::from_micros(base_ts + wit_lo_off);
            let wit_hi = DcInstant::from_micros(base_ts + wit_lo_off + wit_span_us);

            let world = if seed % 2 == 0 {
                WorldKind::Sim
            } else {
                WorldKind::Shadow
            };
            let witness = if seed % 5 == 0 {
                None
            } else {
                Some(WitnessTimeBound {
                    receipt_id: WitnessReceiptId::parse(format!("wit-{seed}")).unwrap(),
                    accepted_lo: wit_lo,
                    accepted_hi: wit_hi,
                    detached_token_digest: Digest32::blake3(&seed.to_le_bytes()),
                    verified: seed % 7 != 0,
                })
            };
            let cutoff_rule = if seed % 3 == 0 {
                CutoffRule::StrictValidStart(cutoff_lo)
            } else {
                CutoffRule::AvailabilityLowerBound {
                    lower_bound: cutoff_lo,
                    author_non_access_attested: seed % 11 != 0,
                }
            };

            let elig = evaluate_eligibility(
                world,
                &ForecastPurpose::ProspectivePrimary,
                cutoff_rule,
                rec_lo,
                rec_hi,
                witness.as_ref(),
            );

            let effective_upper = match &witness {
                Some(w) => rec_hi.max(w.accepted_hi),
                None => rec_hi,
            };

            if elig.is_eligible() {
                if effective_upper >= cutoff_lo {
                    eligible_after_or_overlap += 1;
                } else {
                    eligible_strictly_before += 1;
                }
                // Non-Sim eligible MUST have verified witness.
                if world != WorldKind::Sim {
                    assert!(witness.as_ref().is_some_and(|w| w.verified));
                }
            }
        }

        assert_eq!(
            eligible_after_or_overlap, 0,
            "GATE-TAPE-01 (e): eligible-after-or-overlapping-cutoff count MUST be 0"
        );
        assert!(
            eligible_strictly_before > 0,
            "property test must exercise genuine strictly-before-cutoff eligible cases"
        );
    }

    #[test]
    fn authenticated_reopen_restores_indexes_and_ignores_staged_bodies() {
        let world = WorldKind::Sim;
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut sink).unwrap();
        let mut reg = ForecastRegistry::new(world);
        let lane = Section10Lane::WonderProvisionalResidence;
        let rec = make_record(
            world,
            "q-restart",
            "s1",
            PrincipalKind::Baseline,
            "seasonal-naive",
            lane,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".into(),
            },
            100,
            200,
            vec![500_000, 500_000],
        );
        let rt = RecordTime::new(100_000_000, "sim", 6).unwrap();
        writer
            .append(
                &mut store,
                AppendRequest {
                    world,
                    kind: RecordKind::ClaimCommit,
                    recorded: rt.clone(),
                    body_bytes: rec.to_canonical_bytes().unwrap(),
                    deps: vec![],
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                &mut sink,
            )
            .unwrap();
        let staged = ForecastRegistry::open(&mut store, world, &mut sink).unwrap();
        assert_eq!(staged.registrations_after(None).count(), 0);
        let registered = reg
            .register(
                &mut store,
                &mut writer,
                rec.clone(),
                None,
                rt.clone(),
                &mut sink,
            )
            .unwrap();
        writer.close(&mut store).unwrap();
        crate::ledger::handover_cell_epoch(&mut store, world, CellId::Forecast, 1, 2, &mut sink)
            .unwrap();
        let mut writer =
            LedgerWriter::open(&mut store, world, CellId::Forecast, 2, &mut sink).unwrap();
        let head = writer.committed_head();
        let retry = ForecastRegistry::new(world)
            .register(
                &mut store,
                &mut writer,
                rec.clone(),
                None,
                rt.clone(),
                &mut sink,
            )
            .unwrap();
        assert_eq!(retry, registered);
        assert_eq!(writer.committed_head(), head);
        let mut restored = ForecastRegistry::open(&mut store, world, &mut sink).unwrap();
        assert_eq!(
            restored.get_by_slot(&rec.question, &rec.slot, &rec.author),
            Some(&registered)
        );
        assert_eq!(
            restored
                .registrations_after(Some(registered.reg_seq))
                .count(),
            0
        );
        let primary = make_record(
            world,
            "q-restart",
            "s2",
            PrincipalKind::Model,
            "model",
            lane,
            ForecastPurpose::ProspectivePrimary,
            101,
            200,
            vec![800_000, 200_000],
        );
        let p = restored
            .register(&mut store, &mut writer, primary, None, rt, &mut sink)
            .unwrap();
        assert_eq!(
            restored
                .registrations_after(Some(registered.reg_seq))
                .next(),
            Some(&p)
        );
        assert_eq!(
            ForecastRegistry::open(&mut store, WorldKind::Shadow, &mut sink)
                .unwrap()
                .registrations_after(None)
                .count(),
            0
        );
    }

    #[test]
    fn legacy_nonvoid_outcome_remains_resolved_and_unscored() {
        let world = WorldKind::Sim;
        let lane = Section10Lane::WonderProvisionalResidence;
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut fw = LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut sink).unwrap();
        let mut tw = LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut sink).unwrap();
        let mut tape = TapeRegistry::new(world);
        let record = make_record(
            world,
            "q-legacy",
            "s1",
            PrincipalKind::Baseline,
            "baseline",
            lane,
            ForecastPurpose::Baseline {
                baseline_name: "baseline".into(),
            },
            100,
            200,
            vec![800_000, 200_000],
        );
        let rt = RecordTime::new(100_000_000, "sim", 0).unwrap();
        let registered = ForecastRegistry::new(world)
            .register(&mut store, &mut fw, record, None, rt, &mut sink)
            .unwrap();
        let entry = commit_tape_snap(
            &mut store, &mut tw, &mut tape, lane, "v1", "first", 205, &mut sink,
        );
        let now = DcInstant::from_secs(210).unwrap();
        let recorded = RecordTime::new(now.as_micros(), "sim", 0).unwrap();
        let monitor = StalenessMonitor::new(lane.default_max_age()).unwrap();
        let resolved = tape
            .record_resolution(
                &mut store,
                &mut tw,
                Resolution {
                    question: registered.record.question.clone(),
                    entry,
                    outcome: ClaimId::from_digest(Digest32::blake3(b"legacy")),
                    kind: ResolutionKind::First,
                    recorded_at: now,
                },
                &lane.lane_id(),
                &VintageRef::mint("v1").unwrap(),
                &lane.default_outcome_rule(),
                now,
                monitor,
                recorded.clone(),
                &mut sink,
            )
            .unwrap();
        let anchor = Anchor(vec![
            (
                CellId::Forecast,
                registered.reg_seq,
                registered.reg_record_digest,
            ),
            (CellId::Tape, resolved.seq, resolved.record_digest),
        ]);
        // Exact historical FDRS layout: authenticated outcome but no category dependency.
        let payload = ResolutionPayload {
            question_id: registered.record.question.to_string(),
            forecast_id: Some(registered.forecast_id.as_str().into()),
            availability_cutoff_lo_us: 200_000_000,
            outcome_digest: resolved.resolution_digest,
            resolution_anchor: anchor,
        };
        fw.append(
            &mut store,
            AppendRequest {
                world,
                kind: RecordKind::Resolution,
                recorded,
                body_bytes: payload.to_canonical_bytes().unwrap(),
                deps: vec![
                    (CellId::Forecast, registered.reg_seq),
                    (CellId::Tape, resolved.seq),
                ],
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            &mut sink,
        )
        .unwrap();
        let reopened = ForecastRegistry::open(&mut store, world, &mut sink).unwrap();
        let outcome = reopened.outcome(&registered.forecast_id).unwrap();
        assert_eq!(outcome.kind, ResolutionKind::First);
        assert!(outcome.proper_loss_ppm.is_none());
        assert!(reopened.due(now).is_empty());
        let cut = LedgerReader::new(world)
            .snapshot_closed_anchor(&mut store, &[CellId::Forecast, CellId::Tape], &mut sink)
            .unwrap();
        let assessment = reopened
            .assess_at_verified_cut(&mut store, &registered.forecast_id, &cut, &mut sink)
            .unwrap();
        assert_eq!(
            assessment.lane_evidence(),
            LaneEvidence::descriptive(0, false)
        );
        assert_eq!(assessment.calibration(), &CalibrationFlag::Uncalibrated);
        assert_eq!(
            reopened
                .score_lane_author(&tape, &[registered.forecast_id], now, monitor, &mut sink)
                .unwrap_err()
                .code(),
            228
        );
        let records = LedgerReader::new(world)
            .read_committed_records(&mut store, CellId::Forecast, &mut sink)
            .unwrap();
        assert!(store.flip_cas_byte(world, records.last().unwrap().body, 0, 1));
        assert_eq!(
            ForecastRegistry::open(&mut store, world, &mut sink)
                .unwrap_err()
                .code(),
            235
        );
    }

    #[test]
    fn reopen_retains_first_score_and_shares_only_identical_observations() {
        let world = WorldKind::Sim;
        let lane = Section10Lane::WonderProvisionalResidence;
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut fw = LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut sink).unwrap();
        let mut tw = LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut sink).unwrap();
        let mut reg = ForecastRegistry::new(world);
        let mut tape = TapeRegistry::new(world);
        let mut register = |slot, author, probs| {
            let r = make_record(
                world,
                "q-compare",
                slot,
                PrincipalKind::Baseline,
                author,
                lane,
                ForecastPurpose::Baseline {
                    baseline_name: author.into(),
                },
                100,
                200,
                probs,
            );
            reg.register(
                &mut store,
                &mut fw,
                r,
                None,
                RecordTime::new(100_000_000, "sim", 0).unwrap(),
                &mut sink,
            )
            .unwrap()
        };
        let first = register("s1", "one", vec![500_000, 500_000]);
        let second = register("s2", "two", vec![750_000, 250_000]);
        let snap = commit_tape_snap(
            &mut store, &mut tw, &mut tape, lane, "v1", "first", 210, &mut sink,
        );
        let rev = commit_tape_snap(
            &mut store, &mut tw, &mut tape, lane, "v1", "revision", 220, &mut sink,
        );
        let resolve = |registry: &mut ForecastRegistry,
                       store: &mut InMemoryFaultStore,
                       fw: &mut LedgerWriter,
                       tw: &mut LedgerWriter,
                       tape: &mut TapeRegistry,
                       fid: &ForecastId,
                       entry,
                       kind,
                       category,
                       ts| {
            registry.resolve_from_tape(
                store,
                fw,
                tw,
                tape,
                fid,
                &VintageRef::mint("v1").unwrap(),
                entry,
                ClaimId::from_digest(Digest32::blake3(b"observed")),
                Some(category),
                kind,
                DcInstant::from_secs(ts).unwrap(),
                StalenessMonitor::new(lane.default_max_age()).unwrap(),
                RecordTime::new(ts * 1_000_000, "sim", 0).unwrap(),
                &mut NoopTraceSink,
            )
        };
        let a = resolve(
            &mut reg,
            &mut store,
            &mut fw,
            &mut tw,
            &mut tape,
            &first.forecast_id,
            snap,
            ResolutionKind::First,
            0,
            225,
        )
        .unwrap();
        let mut reg = ForecastRegistry::open(&mut store, world, &mut sink).unwrap();
        assert_eq!(reg.outcome(&first.forecast_id), Some(&a));
        assert!(reg.outcome(&second.forecast_id).is_none());
        assert_eq!(
            resolve(
                &mut reg,
                &mut store,
                &mut fw,
                &mut tw,
                &mut tape,
                &second.forecast_id,
                snap,
                ResolutionKind::First,
                1,
                230
            )
            .unwrap_err()
            .code(),
            228
        );
        // The durable head and epoch can both survive restart. Only the new
        // writer has authority to add another forecast's dependency on First.
        store.simulate_restart();
        let mut fw = LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut sink).unwrap();
        let active_tape =
            LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut sink).unwrap();
        let previous_head = fw.committed_head();
        assert_eq!(tw.committed_head(), active_tape.committed_head());
        let fenced = resolve(
            &mut reg,
            &mut store,
            &mut fw,
            &mut tw,
            &mut tape,
            &second.forecast_id,
            snap,
            ResolutionKind::First,
            0,
            230,
        )
        .expect_err("same-head, same-epoch stale tape handle must not publish a new link");
        assert_eq!(fenced.code(), 231);
        assert_eq!(fw.committed_head(), previous_head);
        let mut tw = active_tape;
        let b = resolve(
            &mut reg,
            &mut store,
            &mut fw,
            &mut tw,
            &mut tape,
            &second.forecast_id,
            snap,
            ResolutionKind::First,
            0,
            230,
        )
        .unwrap();
        assert_eq!(a.tape_resolution_seq, b.tape_resolution_seq);
        assert_ne!(a.proper_loss_ppm, b.proper_loss_ppm);
        let revised = resolve(
            &mut reg,
            &mut store,
            &mut fw,
            &mut tw,
            &mut tape,
            &first.forecast_id,
            rev,
            ResolutionKind::Restated(1),
            1,
            240,
        )
        .unwrap();
        assert_ne!(a.tape_resolution_seq, revised.tape_resolution_seq);
        let reg = ForecastRegistry::open(&mut store, world, &mut sink).unwrap();
        assert_eq!(reg.outcome(&first.forecast_id), Some(&a));
        assert_eq!(reg.outcome(&second.forecast_id), Some(&b));
        assert!(reg.due(DcInstant::from_secs(250).unwrap()).is_empty());
    }

    #[test]
    fn bit_identical_dual_replay_of_cell_fcst_and_cell_tape() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut fcst_writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
                .expect("fcst writer");
        let mut tape_writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink)
                .expect("tape writer");
        let mut tape = TapeRegistry::new(WorldKind::Sim);
        let mut reg = ForecastRegistry::new(WorldKind::Sim);

        let lane = Section10Lane::WonderProvisionalResidence;
        let t0 = 1_770_000_000_i64;
        let t_cut = t0 + 86_400;
        let rt0 = RecordTime::new(t0 * 1_000_000, "sim", 0).unwrap();

        let base = make_record(
            WorldKind::Sim,
            "q-replay-01",
            "slot-base",
            PrincipalKind::Baseline,
            "seasonal-naive",
            lane,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".to_string(),
            },
            t0,
            t_cut,
            vec![500_000, 500_000],
        );
        reg.register(
            &mut store,
            &mut fcst_writer,
            base,
            None,
            rt0.clone(),
            &mut sink,
        )
        .expect("base");

        let prim = make_record(
            WorldKind::Sim,
            "q-replay-01",
            "slot-prim",
            PrincipalKind::Model,
            "model-replay",
            lane,
            ForecastPurpose::ProspectivePrimary,
            t0 + 10,
            t_cut,
            vec![750_000, 250_000],
        );
        let wit = WitnessTimeBound {
            receipt_id: WitnessReceiptId::parse("git-tag-01").unwrap(),
            accepted_lo: DcInstant::from_secs(t0 + 10).unwrap(),
            accepted_hi: DcInstant::from_secs(t0 + 15).unwrap(),
            detached_token_digest: Digest32::blake3(b"sig-01"),
            verified: true,
        };
        let c_prim = reg
            .register(
                &mut store,
                &mut fcst_writer,
                prim,
                Some(wit),
                rt0,
                &mut sink,
            )
            .expect("prim");

        let snap1 = commit_tape_snap(
            &mut store,
            &mut tape_writer,
            &mut tape,
            lane,
            "2026-01",
            "snap-1",
            t_cut + 3600,
            &mut sink,
        );
        let mon = StalenessMonitor::new(Duration::from_days(45).unwrap()).unwrap();
        reg.resolve_from_tape(
            &mut store,
            &mut fcst_writer,
            &mut tape_writer,
            &mut tape,
            &c_prim.forecast_id,
            &VintageRef::mint("2026-01").unwrap(),
            snap1,
            ClaimId::from_digest(Digest32::blake3(b"resolved-outcome-01")),
            Some(0),
            ResolutionKind::First,
            DcInstant::from_secs(t_cut + 7200).unwrap(),
            mon,
            RecordTime::new((t_cut + 7200) * 1_000_000, "sim", 0).unwrap(),
            &mut sink,
        )
        .expect("resolve");

        let restored = ForecastRegistry::open(&mut store, WorldKind::Sim, &mut sink).unwrap();
        assert_eq!(restored.get(&c_prim.forecast_id), Some(&c_prim));
        assert_eq!(
            restored.outcome(&c_prim.forecast_id),
            reg.outcome(&c_prim.forecast_id)
        );

        // Replay both CELL-FCST and CELL-TAPE through all 3 kernels twice and assert bit-identity!
        let reader = LedgerReader::new(WorldKind::Sim);
        let anchor = reader
            .snapshot_anchor(&mut store, &[CellId::Forecast, CellId::Tape], &mut sink)
            .expect("anchor");

        let mut f1 = ForecastRegistryProjectionKernel::new();
        let mut t1 = TapeProjectionKernel::new();
        let mut legacy1 = ForecastProjectionKernel::new();
        let r1 = replay_at_anchor(
            &mut store,
            WorldKind::Sim,
            &anchor,
            &reader,
            &mut [&mut f1, &mut t1, &mut legacy1],
            &mut sink,
        )
        .expect("replay 1");

        let mut f2 = ForecastRegistryProjectionKernel::new();
        let mut t2 = TapeProjectionKernel::new();
        let mut legacy2 = ForecastProjectionKernel::new();
        let r2 = replay_at_anchor(
            &mut store,
            WorldKind::Sim,
            &anchor,
            &reader,
            &mut [&mut f2, &mut t2, &mut legacy2],
            &mut sink,
        )
        .expect("replay 2");

        verify_replay_match(&r1, &r2, &mut sink).expect("bit-identical dual replay");
        assert_eq!(r1.combined_digest, r2.combined_digest);
        assert_eq!(f1.records.len(), 2);
        assert_eq!(f1.witnesses.len(), 1);
        assert_eq!(f1.resolutions.len(), 1);
        assert_eq!(t1.entries.len(), 1);
        assert_eq!(t1.resolutions.len(), 1);
    }
}
