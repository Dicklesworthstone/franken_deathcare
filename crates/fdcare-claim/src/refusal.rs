//! Typed claim-algebra refusals matching `registries/refusals.toml` (plan §7.5, §11.4, §12.5).
//!
//! Pre-sibling local refusal type for BD-027 (migrated onto `fdcare-core::refusal::Refusal`
//! by BD-028). Every variant carries its exact catalogue numeric code, canonical name, CLI exit
//! code (`3`, `7`, or `8`), owning guard, and verbatim fix hint from `registries/refusals.toml`.

use std::error::Error;
use std::fmt;

/// Catalogue refusal codes emitted by `fdcare-claim`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ClaimRefusalCode {
    /// `200 NoClaimInDomain` (exit 3)
    NoClaimInDomain = 200,
    /// `201 NotObservable` (exit 3)
    NotObservable = 201,
    /// `202 NonIdentifiable` (exit 3)
    NonIdentifiable = 202,
    /// `203 OutsideAoa` (exit 3)
    OutsideAoa = 203,
    /// `204 CalibrationRequired` (exit 3)
    CalibrationRequired = 204,
    /// `205 AssertionCannotChangeState` (exit 3)
    AssertionCannotChangeState = 205,
    /// `206 RedactedInput` (exit 3)
    RedactedInput = 206,
    /// `207 MeasurandFamilyMix` (exit 3)
    MeasurandFamilyMix = 207,
    /// `208 ClaimWorldMismatch` (exit 3)
    ClaimWorldMismatch = 208,
    /// `209 AbsenceNotEvidence` (exit 3)
    AbsenceNotEvidence = 209,
    /// `238 ForgedComputedField` (exit 8)
    ForgedComputedField = 238,
    /// `240 ConflictedSources` (exit 3)
    ConflictedSources = 240,
    /// `244 CrossWorldMerge` (exit 3)
    CrossWorldMerge = 244,
    /// `248 NonCanonicalScalar` (exit 3)
    NonCanonicalScalar = 248,
    /// `257 ExcludedSourceT3` (exit 7)
    ExcludedSourceT3 = 257,
    /// `490 NoClaimWording` (exit 7)
    NoClaimWording = 490,
    /// `491 UnbudgetedUnknowns` (exit 7)
    UnbudgetedUnknowns = 491,
    /// `493 IndeterminateRenderedAsNumber` (exit 7)
    IndeterminateRenderedAsNumber = 493,
    /// `494 NakedNumber` (exit 7)
    NakedNumber = 494,
    /// `495 CategoryAsNumber` (exit 7)
    CategoryAsNumber = 495,
    /// `496 CounterfactualAsObserved` (exit 7)
    CounterfactualAsObserved = 496,
    /// `497 RequirementAsNumber` (exit 7)
    RequirementAsNumber = 497,
    /// `498 ObservationalAsInterventional` (exit 7)
    ObservationalAsInterventional = 498,
}

impl ClaimRefusalCode {
    /// Numeric `FDCARE-REF-nnn` code.
    #[must_use]
    pub const fn code(self) -> u16 {
        self as u16
    }

    /// Canonical catalogue name from `registries/refusals.toml`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoClaimInDomain => "NoClaimInDomain",
            Self::NotObservable => "NotObservable",
            Self::NonIdentifiable => "NonIdentifiable",
            Self::OutsideAoa => "OutsideAoa",
            Self::CalibrationRequired => "CalibrationRequired",
            Self::AssertionCannotChangeState => "AssertionCannotChangeState",
            Self::RedactedInput => "RedactedInput",
            Self::MeasurandFamilyMix => "MeasurandFamilyMix",
            Self::ClaimWorldMismatch => "ClaimWorldMismatch",
            Self::AbsenceNotEvidence => "AbsenceNotEvidence",
            Self::ForgedComputedField => "ForgedComputedField",
            Self::ConflictedSources => "ConflictedSources",
            Self::CrossWorldMerge => "CrossWorldMerge",
            Self::NonCanonicalScalar => "NonCanonicalScalar",
            Self::ExcludedSourceT3 => "ExcludedSourceT3",
            Self::NoClaimWording => "NoClaimWording",
            Self::UnbudgetedUnknowns => "UnbudgetedUnknowns",
            Self::IndeterminateRenderedAsNumber => "IndeterminateRenderedAsNumber",
            Self::NakedNumber => "NakedNumber",
            Self::CategoryAsNumber => "CategoryAsNumber",
            Self::CounterfactualAsObserved => "CounterfactualAsObserved",
            Self::RequirementAsNumber => "RequirementAsNumber",
            Self::ObservationalAsInterventional => "ObservationalAsInterventional",
        }
    }

    /// CLI exit code per `registries/refusal_families.toml` (`3`, `7`, or `8`).
    #[must_use]
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::NoClaimInDomain
            | Self::NotObservable
            | Self::NonIdentifiable
            | Self::OutsideAoa
            | Self::CalibrationRequired
            | Self::AssertionCannotChangeState
            | Self::RedactedInput
            | Self::MeasurandFamilyMix
            | Self::ClaimWorldMismatch
            | Self::AbsenceNotEvidence
            | Self::ConflictedSources
            | Self::CrossWorldMerge
            | Self::NonCanonicalScalar => 3,
            Self::ExcludedSourceT3
            | Self::NoClaimWording
            | Self::UnbudgetedUnknowns
            | Self::IndeterminateRenderedAsNumber
            | Self::NakedNumber
            | Self::CategoryAsNumber
            | Self::CounterfactualAsObserved
            | Self::RequirementAsNumber
            | Self::ObservationalAsInterventional => 7,
            Self::ForgedComputedField => 8,
        }
    }

    /// Guard family responsible for this refusal.
    #[must_use]
    pub const fn guard(self) -> &'static str {
        match self {
            Self::NoClaimInDomain | Self::ConflictedSources => "G-CLAIM",
            Self::NotObservable | Self::IndeterminateRenderedAsNumber => "G-EXEC",
            Self::NonIdentifiable | Self::ObservationalAsInterventional => "G-EFFECT",
            Self::OutsideAoa => "G-AOA",
            Self::CalibrationRequired => "G-CALIB",
            Self::AssertionCannotChangeState => "G-ASSERT",
            Self::RedactedInput => "G-REDACT",
            Self::MeasurandFamilyMix => "G-MEAS",
            Self::ClaimWorldMismatch | Self::CrossWorldMerge => "G-WORLD",
            Self::AbsenceNotEvidence => "G-ABS",
            Self::ForgedComputedField => "G-VERIFY",
            Self::NonCanonicalScalar => "G-SCALAR",
            Self::ExcludedSourceT3 => "G-LANE",
            Self::NoClaimWording => "G-NOCLAIM",
            Self::UnbudgetedUnknowns => "G-UU",
            Self::NakedNumber => "G-CLAIM",
            Self::CategoryAsNumber => "G-CAT",
            Self::CounterfactualAsObserved => "G-CF",
            Self::RequirementAsNumber => "G-REQ",
        }
    }

    /// Verbatim actionable fix hint from `registries/refusals.toml`.
    #[must_use]
    pub const fn fix(self) -> &'static str {
        match self {
            Self::NoClaimInDomain => "names the validity edge; `fdcare claim why <id>`",
            Self::NotObservable => "names the effort that would observe it",
            Self::NonIdentifiable => "names the separating measurement; `fdcare claim why <id>`",
            Self::OutsideAoa => {
                "a reference class whose area covers the case: `fdcare refclass list`"
            }
            Self::CalibrationRequired => {
                "calibration comes only from the forecast record (NL-8): `fdcare forecast ledger`"
            }
            Self::AssertionCannotChangeState => {
                "independent evidence or the named phase record (NL-18); `claim why <id>`"
            }
            Self::RedactedInput => {
                "use a coarser aggregate: `fdcare support check … --to <support>`"
            }
            Self::MeasurandFamilyMix => {
                "keep the families apart; only a registered renderer changes family (NL-9)"
            }
            Self::ClaimWorldMismatch => "use a claim from the verb's world; `fdcare world show`",
            Self::AbsenceNotEvidence => {
                "`fdcare claim absence <id>` shows the extent, q_min and decay"
            }
            Self::ForgedComputedField => {
                "colour, state, calibration or eligibility arrived caller-set"
            }
            Self::ConflictedSources => {
                "opens a reconciliation case; `fdcare claim trace <id>` lists the sources"
            }
            Self::CrossWorldMerge => "worlds never merge (INV-P3)",
            Self::NonCanonicalScalar => {
                "names the field and FMT-SCALAR-1 rule: NaN, infinity, order, signed zero, support"
            }
            Self::ExcludedSourceT3 => {
                "excluded T3 source stays refused (registries/excluded_sources.toml)"
            }
            Self::NoClaimWording => "fdcare robot-docs lexicon",
            Self::UnbudgetedUnknowns => {
                "attach one `UuTerm`; each ε cites a `RefClassId` (`fdcare refclass list`)"
            }
            Self::IndeterminateRenderedAsNumber => {
                "render the state; `fdcare claim why <id>` names what would resolve it"
            }
            Self::NakedNumber => {
                "emit a Claim with unit, support, as-of and class; `fdcare claim show <id>`"
            }
            Self::CategoryAsNumber => {
                "render the `Category` as its typed value, never a number or score"
            }
            Self::CounterfactualAsObserved => {
                "a CRN-paired `SealedWorld` branch, or `Elicited` with a `FlipMargin`"
            }
            Self::RequirementAsNumber => "render the outcome as `Met`, `NotMet` or `Indeterminate`",
            Self::ObservationalAsInterventional => {
                "cite the assignment record, or render an observational association"
            }
        }
    }
}

/// Structured domain/guard/verification refusal produced by `fdcare-claim`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ClaimRefusal {
    code: ClaimRefusalCode,
    field: Option<String>,
    detail: String,
}

impl ClaimRefusal {
    /// Construct a typed refusal carrying `code` and contextual `detail`.
    #[must_use]
    pub fn new(code: ClaimRefusalCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            field: None,
            detail: detail.into(),
        }
    }

    /// Construct a typed refusal naming a specific `field` (used by `248 NonCanonicalScalar`,
    /// `238 ForgedComputedField`, etc.).
    #[must_use]
    pub fn with_field(
        code: ClaimRefusalCode,
        field: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            field: Some(field.into()),
            detail: detail.into(),
        }
    }

    /// Typed catalogue code enum.
    #[must_use]
    pub const fn refusal_code(&self) -> ClaimRefusalCode {
        self.code
    }

    /// Numeric `FDCARE-REF-nnn` code.
    #[must_use]
    pub const fn code(&self) -> u16 {
        self.code.code()
    }

    /// Canonical catalogue name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.code.name()
    }

    /// CLI exit code (`3`, `7`, or `8`).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        self.code.exit_code()
    }

    /// Guard family responsible.
    #[must_use]
    pub const fn guard(&self) -> &'static str {
        self.code.guard()
    }

    /// Verbatim catalogue fix hint.
    #[must_use]
    pub const fn fix(&self) -> &'static str {
        self.code.fix()
    }

    /// Optional offending field name.
    #[must_use]
    pub fn field(&self) -> Option<&str> {
        self.field.as_deref()
    }

    /// Contextual detail message.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// Canonical binary encoding for `FMT-CLAIM-1` hashing.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.code.code().to_le_bytes());
        match &self.field {
            None => out.push(0),
            Some(f) => {
                out.push(1);
                out.extend_from_slice(&(f.len() as u64).to_le_bytes());
                out.extend_from_slice(f.as_bytes());
            }
        }
        out.extend_from_slice(&(self.detail.len() as u64).to_le_bytes());
        out.extend_from_slice(self.detail.as_bytes());
    }

    /// Convert this claim refusal into an authoritative registry-backed
    /// [`fdcare_core::refusal::Refusal`] (BD-028 migration).
    #[must_use]
    pub fn to_refusal(
        &self,
        catalog: &fdcare_core::refusal::RefusalCatalog,
    ) -> fdcare_core::refusal::Refusal {
        use fdcare_core::refusal::{Locator, RaiseContext, RefusalBasis, RefusalCode};

        let code = RefusalCode::new(self.code()).expect("ClaimRefusalCode values are valid");
        let locator = match &self.field {
            Some(f) => Locator::field("claim", self.guard(), f.clone()),
            None => Locator::resource("claim", self.guard()),
        };
        let basis = match self.code {
            ClaimRefusalCode::ExcludedSourceT3 => RefusalBasis::EthicalPolicy,
            _ => RefusalBasis::EpistemicRule {
                rule: format!("{}:{}", self.guard(), self.name()),
            },
        };
        let ctx = RaiseContext::new(self.detail.clone(), locator, basis);
        catalog
            .raise(code, ctx)
            .expect("all ClaimRefusalCode values are active in RefusalCatalog")
    }

    /// Convert this claim refusal using [`fdcare_core::refusal::RefusalCatalog::embedded_m0`].
    #[must_use]
    pub fn into_refusal(self) -> fdcare_core::refusal::Refusal {
        self.to_refusal(fdcare_core::refusal::RefusalCatalog::embedded_m0())
    }
}

impl From<ClaimRefusal> for fdcare_core::refusal::Refusal {
    fn from(value: ClaimRefusal) -> Self {
        value.into_refusal()
    }
}

impl fmt::Display for ClaimRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.field {
            Some(field) => write!(
                f,
                "FDCARE-REF-{} {} [{} exit={}] field='{}': {} (fix: {})",
                self.code(),
                self.name(),
                self.guard(),
                self.exit_code(),
                field,
                self.detail,
                self.fix()
            ),
            None => write!(
                f,
                "FDCARE-REF-{} {} [{} exit={}]: {} (fix: {})",
                self.code(),
                self.name(),
                self.guard(),
                self.exit_code(),
                self.detail,
                self.fix()
            ),
        }
    }
}

impl Error for ClaimRefusal {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_23_claim_refusal_codes_match_core_refusal_catalog() {
        let catalog = fdcare_core::refusal::RefusalCatalog::embedded_m0();
        let all_codes = [
            ClaimRefusalCode::NoClaimInDomain,
            ClaimRefusalCode::NotObservable,
            ClaimRefusalCode::NonIdentifiable,
            ClaimRefusalCode::OutsideAoa,
            ClaimRefusalCode::CalibrationRequired,
            ClaimRefusalCode::AssertionCannotChangeState,
            ClaimRefusalCode::RedactedInput,
            ClaimRefusalCode::MeasurandFamilyMix,
            ClaimRefusalCode::ClaimWorldMismatch,
            ClaimRefusalCode::AbsenceNotEvidence,
            ClaimRefusalCode::ForgedComputedField,
            ClaimRefusalCode::ConflictedSources,
            ClaimRefusalCode::CrossWorldMerge,
            ClaimRefusalCode::NonCanonicalScalar,
            ClaimRefusalCode::ExcludedSourceT3,
            ClaimRefusalCode::NoClaimWording,
            ClaimRefusalCode::UnbudgetedUnknowns,
            ClaimRefusalCode::IndeterminateRenderedAsNumber,
            ClaimRefusalCode::NakedNumber,
            ClaimRefusalCode::CategoryAsNumber,
            ClaimRefusalCode::CounterfactualAsObserved,
            ClaimRefusalCode::RequirementAsNumber,
            ClaimRefusalCode::ObservationalAsInterventional,
        ];

        for c in all_codes {
            let local = ClaimRefusal::with_field(c, "value", "claim guard fired");
            let core: fdcare_core::refusal::Refusal = local.clone().into();
            assert_eq!(core.code().as_u16(), c.code());
            assert_eq!(
                core.exit().as_u8(),
                c.exit_code(),
                "exit mismatch on ClaimRefusalCode::{c:?}"
            );
            assert_eq!(local.to_refusal(catalog), core);
            assert!(!core.fix_hint().trim().is_empty());
        }
    }
}
