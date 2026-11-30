//! Effective-dated statutory law editions, `FMT-EDITION-1` canonical codec (N and N-1),
//! non-author `DistinctReview` verification enforcement, and admission guards
//! (plan §24.4–§24.6, App. H.11; `BD-046`).
//!
//! # Layer law (`K` rank 1, §30.5)
//!
//! Pure `std` + `fdcare-core` + `fdcare-claim`, `Cx`-free, `#![forbid(unsafe_code)]`,
//! zero floating-point types or operations (`INV-LAW-4`, `INV-MONEY-1`).
//!
//! # Compile-fail discipline (`INV-LAW-3`, `ADJ-9`)
//!
//! `DistinctReview` has strictly private fields and no public setters: the ONLY way to mint
//! [`VerificationState::Verified`] is via [`DistinctReview::new`], which refuses
//! `curator == verifier` (`318`).
//!
//! ```compile_fail,E0451
//! use fdcare_core::acts::HumanId;
//! use fdcare_core::ids::Digest32;
//! use fdcare_core::time::DcInstant;
//! use fdcare_law::edition::{CoiDeclarationRef, DistinctReview, VerificationState, VerifierBasis};
//!
//! let forged = DistinctReview {
//!     curator: HumanId::mint(1),
//!     verifier: HumanId::mint(1),
//!     basis: VerifierBasis::Counsel,
//!     coi: CoiDeclarationRef::parse("COI-1").unwrap(),
//!     read_digest: Digest32::blake3(b"src"),
//!     verified_at: DcInstant::from_micros(0),
//! };
//! let _ = VerificationState::Verified(forged);
//! ```

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use fdcare_core::acts::{HumanId, JurisdictionScope};
use fdcare_core::ids::{Digest32, EditionId, WorldKind, WorldRef};
use fdcare_core::kernelctl::{KernelCtlRefusal, KernelId};
use fdcare_core::money::{FaUnitRef, Money, RoundingRule};
use fdcare_core::registry::{
    TomlDocument, TomlValue, canonical_digest, canonicalize_toml, parse_toml,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_core::units::{ExactQty, ExactRational, UnitRef, UnitRefusal};

/// Current (`N`) canonical schema identifier for `FMT-EDITION-1` files (App. H.11).
pub const FMT_EDITION_SCHEMA_V1: &str = "fdcare.edition/1";

/// Previous (`N-1`) schema identifier accepted by the N/N-1 reader for backward compatibility.
pub const FMT_EDITION_SCHEMA_V0: &str = "fdcare.edition/0";

/// Current (`N`) format identifier.
pub const FMT_EDITION_FORMAT_V1: &str = "FMT-EDITION-1";

/// Previous (`N-1`) format identifier accepted by the N/N-1 reader.
pub const FMT_EDITION_FORMAT_V0: &str = "FMT-EDITION-0";

/// Canonical verifier-route fix text rendered when a non-Verified (`Synthetic`/`Assumed`/
/// `Unverified`) edition is queried outside `Sim` (ODR-06, `FDCARE-REF-111`).
pub const VERIFIER_ROUTE_FIX_TEXT: &str =
    "Verify the scoped edition or evaluate the declared Sim case";

/// Re-export S0 country-prefixed jurisdiction scope as §24.4 `Jurisdiction`.
pub type Jurisdiction = JurisdictionScope;

// ============================================================================
// Structured Non-PII Law Decision Trace (`schema_version = 1`)
// ============================================================================

/// Non-PII structured decision event emitted by `fdcare-law` evaluators and guards.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LawTraceEvent {
    pub event: &'static str,
    pub world: String,
    pub edition_id: String,
    pub jurisdiction: String,
    pub topic: String,
    pub verification: String,
    pub digest: Digest32,
    pub outcome: String,
    pub refusal_code: Option<u16>,
    pub exit_code: Option<u8>,
    pub fix: Option<String>,
}

impl LawTraceEvent {
    /// Render this trace event as a single canonical `schema_version = 1` JSONL line.
    #[must_use]
    pub fn to_jsonl(&self, step_index: usize, test_name: &str, command: &str) -> String {
        let code_json = match self.refusal_code {
            Some(c) => c.to_string(),
            None => "null".to_owned(),
        };
        let exit_json = match self.exit_code {
            Some(e) => e.to_string(),
            None => "null".to_owned(),
        };
        let fix_json = match &self.fix {
            Some(f) => format!("\"{}\"", json_escape(f)),
            None => "null".to_owned(),
        };
        format!(
            "{{\"schema_version\":1,\"record\":\"step\",\"step_index\":{step_index},\"test\":\"{}\",\"step\":\"{}\",\"command\":\"{}\",\"world_id\":\"{}\",\"edition_id\":\"{}\",\"jurisdiction\":\"{}\",\"topic\":\"{}\",\"verification\":\"{}\",\"digest\":\"{}\",\"outcome\":\"{}\",\"refusal_code\":{code_json},\"exit_code\":{exit_json},\"fix\":{fix_json}}}",
            json_escape(test_name),
            json_escape(self.event),
            json_escape(command),
            json_escape(&self.world),
            json_escape(&self.edition_id),
            json_escape(&self.jurisdiction),
            json_escape(&self.topic),
            json_escape(&self.verification),
            self.digest.to_hex(),
            json_escape(&self.outcome),
        )
    }
}

/// Sink collecting non-PII [`LawTraceEvent`] decision records (pure, I/O-free).
pub trait LawTraceSink {
    fn record(&mut self, event: LawTraceEvent);
}

/// In-memory [`LawTraceSink`] for deterministic tests and e2e JSONL serialization.
#[derive(Clone, Default, Debug)]
pub struct VecLawTraceSink {
    pub events: Vec<LawTraceEvent>,
}

impl VecLawTraceSink {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl LawTraceSink for VecLawTraceSink {
    fn record(&mut self, event: LawTraceEvent) {
        self.events.push(event);
    }
}

/// No-op [`LawTraceSink`] for callers that do not collect trace records.
#[derive(Clone, Copy, Default, Debug)]
pub struct NullLawTraceSink;

impl LawTraceSink for NullLawTraceSink {
    fn record(&mut self, _event: LawTraceEvent) {}
}

pub(crate) fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn format_world_id(world: &WorldRef) -> String {
    let kind = match world.kind() {
        WorldKind::Sim => "sim",
        WorldKind::Replay => "replay",
        WorldKind::Shadow => "shadow",
        WorldKind::Real => "real",
    };
    format!("{kind}:{}", world.instance().as_str())
}

// ============================================================================
// Refusal Types (plan §24.6, `registries/refusals.toml` verbatim)
// ============================================================================

/// Typed refusal returned by `fdcare-law` edition loading, validation, guards, and kernels.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LawRefusal {
    /// `FDCARE-REF-110` (`RuleEditionMissing`, exit `3`).
    RuleEditionMissing {
        jurisdiction: String,
        topic: String,
        as_of: CivilDate,
        detail: String,
    },
    /// `FDCARE-REF-111` (`EditionNotAdmittedInWorld`, exit `3`).
    EditionNotAdmittedInWorld {
        edition_id: String,
        world: WorldKind,
        verification: String,
        detail: String,
    },
    /// `FDCARE-REF-112` (`AggregateWhereLawIsPerItem`, exit `3`).
    AggregateWhereLawIsPerItem { edition_id: String, detail: String },
    /// `FDCARE-REF-113` (`JurisdictionUnsupported`, exit `3`).
    JurisdictionUnsupported {
        jurisdiction: String,
        detail: String,
    },
    /// `FDCARE-REF-114` (`EditionStale`, exit **`6`** — `LAW-STALE`).
    EditionStale {
        edition_id: String,
        as_of: CivilDate,
        detail: String,
    },
    /// `FDCARE-REF-115` (`LawPriced`, exit `3`).
    LawPriced { detail: String },
    /// `FDCARE-REF-116` (`RuleConflictUnresolved`, exit `3`): overlapping effective periods or
    /// unresolved rule conflict.
    RuleConflictUnresolved {
        jurisdiction: String,
        topic: String,
        detail: String,
    },
    /// `FDCARE-REF-117` (`EditionNotYetInForce`, exit `3`).
    EditionNotYetInForce {
        edition_id: String,
        effective_from: CivilDate,
        as_of: CivilDate,
    },
    /// `FDCARE-REF-118` (`ResolvingAuthorityNotRecognized`, exit `3`).
    ResolvingAuthorityNotRecognized { detail: String },
    /// `FDCARE-REF-205` (`AssertionCannotChangeState`, exit `3`): attempted `ReqOutcome::Met`
    /// or `NotMet` without a valid non-zero [`EvidenceRef`].
    MissingEvidence { detail: String },
    /// `FDCARE-REF-242` / `241` / cancellation / budget forwarded from `KernelCtl`.
    Kernel(KernelCtlRefusal),
    /// `FDCARE-REF-317` (`Authority cannot waive a hard item`, exit `7`): reserved-act registry
    /// diff missing dual sign-off (§24 law lead + §27 owner) or invalid diff signature.
    DualSignoffRequired { detail: String },
    /// `FDCARE-REF-318` (`SoD violation`, exit `7`): `DistinctReview` with `curator == verifier`
    /// or dual-signoff diff signed by the same `HumanId` for both roles.
    DistinctReviewViolation { human_id: HumanId, detail: String },
    /// `FDCARE-REF-325` (`RealDeploymentClosed`, exit `7`): `WorldKind::Real` is closed.
    RealDeploymentClosed { detail: String },
    /// `FDCARE-REF-526` (`ContractIncomplete`, exit `8`): reserved-act registry / coverage
    /// contract violation (e.g. `UNCL` cited as `LegalCited`, missing `basis` kind, or bad digest).
    ContractIncomplete { rule: &'static str, detail: String },
    /// `FDCARE-REF-636` (`MissingPersonaClass`, exit `3`): reserved-act row lacks a persona class.
    MissingPersonaClass { act_id: String, detail: String },
    /// Upstream S0 units/money refusal (`100..=107`, exit `3`).
    Unit(UnitRefusal),
    /// Malformed or tampered `FMT-EDITION-1` document or invalid input parameter.
    FormatError { rule: &'static str, detail: String },
    /// Edition parameter missing (maps to `Indeterminate(CoverageGap::EditionUnverified)` at query layer).
    ParameterNotFound { edition_id: String, name: String },
}

impl LawRefusal {
    /// Catalogue numeric refusal code (`registries/refusals.toml`).
    #[must_use]
    pub fn code(&self) -> u16 {
        match self {
            Self::RuleEditionMissing { .. } | Self::ParameterNotFound { .. } => 110,
            Self::EditionNotAdmittedInWorld { .. } => 111,
            Self::AggregateWhereLawIsPerItem { .. } => 112,
            Self::JurisdictionUnsupported { .. } => 113,
            Self::EditionStale { .. } => 114,
            Self::LawPriced { .. } => 115,
            Self::RuleConflictUnresolved { .. } => 116,
            Self::EditionNotYetInForce { .. } => 117,
            Self::ResolvingAuthorityNotRecognized { .. } => 118,
            Self::MissingEvidence { .. } => 205,
            Self::Kernel(k) => k.refusal_code().unwrap_or(242),
            Self::DualSignoffRequired { .. } => 317,
            Self::DistinctReviewViolation { .. } => 318,
            Self::RealDeploymentClosed { .. } => 325,
            Self::ContractIncomplete { .. } => 526,
            Self::MissingPersonaClass { .. } => 636,
            Self::Unit(u) => u.code(),
            Self::FormatError { .. } => 110,
        }
    }

    /// Canonical refusal name (`registries/refusals.toml`).
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::RuleEditionMissing { .. } | Self::ParameterNotFound { .. } => {
                "RuleEditionMissing"
            }
            Self::EditionNotAdmittedInWorld { .. } => "EditionNotAdmittedInWorld",
            Self::AggregateWhereLawIsPerItem { .. } => "AggregateWhereLawIsPerItem",
            Self::JurisdictionUnsupported { .. } => "JurisdictionUnsupported",
            Self::EditionStale { .. } => "EditionStale",
            Self::LawPriced { .. } => "LawPriced",
            Self::RuleConflictUnresolved { .. } => "RuleConflictUnresolved",
            Self::EditionNotYetInForce { .. } => "EditionNotYetInForce",
            Self::ResolvingAuthorityNotRecognized { .. } => "ResolvingAuthorityNotRecognized",
            Self::MissingEvidence { .. } => "AssertionCannotChangeState",
            Self::Kernel(k) => k.name(),
            Self::DualSignoffRequired { .. } => "Authority cannot waive a hard item",
            Self::DistinctReviewViolation { .. } => "SoD violation",
            Self::RealDeploymentClosed { .. } => "RealDeploymentClosed",
            Self::ContractIncomplete { .. } => "ContractIncomplete",
            Self::MissingPersonaClass { .. } => "ReservedActMissingPersona",
            Self::Unit(u) => u.name(),
            Self::FormatError { .. } => "EditionFormatInvalid",
        }
    }

    /// CLI exit code (`registries/refusals.toml` & §24.6: `114` exits `6`, `317`/`318`/`325` exit
    /// `7`, `526` exits `8`, `110..=113`, `115..=118`, `205`, `241`/`242`, `636`, `100..=107` exit `3`).
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::EditionStale { .. } => 6,
            Self::DualSignoffRequired { .. }
            | Self::DistinctReviewViolation { .. }
            | Self::RealDeploymentClosed { .. } => 7,
            Self::ContractIncomplete { .. } => 8,
            Self::Kernel(k) => k.exit_code().unwrap_or(3),
            Self::Unit(u) => u.exit_code(),
            Self::RuleEditionMissing { .. }
            | Self::ParameterNotFound { .. }
            | Self::EditionNotAdmittedInWorld { .. }
            | Self::AggregateWhereLawIsPerItem { .. }
            | Self::JurisdictionUnsupported { .. }
            | Self::LawPriced { .. }
            | Self::RuleConflictUnresolved { .. }
            | Self::EditionNotYetInForce { .. }
            | Self::ResolvingAuthorityNotRecognized { .. }
            | Self::MissingEvidence { .. }
            | Self::MissingPersonaClass { .. }
            | Self::FormatError { .. } => 3,
        }
    }

    /// Actionable catalogue fix hint (`registries/refusals.toml` verbatim).
    #[must_use]
    pub fn fix(&self) -> &'static str {
        match self {
            Self::RuleEditionMissing { .. }
            | Self::ParameterNotFound { .. }
            | Self::FormatError { .. } => {
                "Inspect topic/date, request a cited edition or declare a Sim assumption"
            }
            Self::EditionNotAdmittedInWorld { .. } => VERIFIER_ROUTE_FIX_TEXT,
            Self::AggregateWhereLawIsPerItem { .. } => {
                "Recompute per item under the pinned formula"
            }
            Self::JurisdictionUnsupported { .. } => {
                "Inspect the coverage map and route the affected aspect"
            }
            Self::EditionStale { .. } => {
                "Reload the current edition with `rules show`, or obtain text and re-verify"
            }
            Self::LawPriced { .. } => {
                "Make the requirement an admission bound, then recompute lawful costs"
            }
            Self::RuleConflictUnresolved { .. } => {
                "Record the cited precedence or route the conflict to counsel"
            }
            Self::EditionNotYetInForce { .. } => {
                "Evaluate on the in-force edition, or plan the act for the later date"
            }
            Self::ResolvingAuthorityNotRecognized { .. } => {
                "Obtain the resolution from the authority the row names"
            }
            Self::MissingEvidence { .. } => {
                "independent evidence or the named phase record (NL-18); `claim why <id>`"
            }
            Self::Kernel(k) => k.fix(),
            Self::DualSignoffRequired { .. } => {
                "`fdcare act status <case>` / \"a signature never erases a gap\" (both §24 law lead and §27 owner must sign)"
            }
            Self::DistinctReviewViolation { .. } => "an independent role acts (§27.10)",
            Self::RealDeploymentClosed { .. } => "run in Sim or Shadow only (INV-P3, ODR-02)",
            Self::ContractIncomplete { .. } => "the named heading",
            Self::MissingPersonaClass { .. } => "the act stays reserved",
            Self::Unit(_) => "correct unit, currency, or exact arithmetic inputs",
        }
    }
}

impl From<KernelCtlRefusal> for LawRefusal {
    fn from(value: KernelCtlRefusal) -> Self {
        Self::Kernel(value)
    }
}

impl From<UnitRefusal> for LawRefusal {
    fn from(value: UnitRefusal) -> Self {
        Self::Unit(value)
    }
}

impl fmt::Display for LawRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} {} (exit {}): ",
            self.code(),
            self.name(),
            self.exit_code()
        )?;
        match self {
            Self::RuleEditionMissing {
                jurisdiction,
                topic,
                as_of,
                detail,
            } => write!(f, "{jurisdiction}/{topic} at {as_of}: {detail}"),
            Self::EditionNotAdmittedInWorld {
                edition_id,
                world,
                verification,
                detail,
            } => write!(
                f,
                "edition '{edition_id}' ({verification}) not admitted in {world:?}: {detail}"
            ),
            Self::AggregateWhereLawIsPerItem { edition_id, detail } => {
                write!(f, "edition '{edition_id}': {detail}")
            }
            Self::JurisdictionUnsupported {
                jurisdiction,
                detail,
            } => write!(f, "jurisdiction '{jurisdiction}': {detail}"),
            Self::EditionStale {
                edition_id,
                as_of,
                detail,
            } => write!(f, "edition '{edition_id}' stale at {as_of}: {detail}"),
            Self::LawPriced { detail } => write!(f, "{detail}"),
            Self::RuleConflictUnresolved {
                jurisdiction,
                topic,
                detail,
            } => write!(f, "{jurisdiction}/{topic}: {detail}"),
            Self::EditionNotYetInForce {
                edition_id,
                effective_from,
                as_of,
            } => write!(
                f,
                "edition '{edition_id}' effective {effective_from} not yet in force at {as_of}"
            ),
            Self::ResolvingAuthorityNotRecognized { detail } => write!(f, "{detail}"),
            Self::MissingEvidence { detail } => write!(f, "{detail}"),
            Self::Kernel(k) => write!(f, "{k}"),
            Self::DualSignoffRequired { detail } => write!(f, "{detail}"),
            Self::DistinctReviewViolation { human_id, detail } => {
                write!(f, "{human_id}: {detail}")
            }
            Self::RealDeploymentClosed { detail } => write!(f, "{detail}"),
            Self::ContractIncomplete { rule, detail } => write!(f, "[{rule}] {detail}"),
            Self::MissingPersonaClass { act_id, detail } => write!(f, "{act_id}: {detail}"),
            Self::Unit(u) => write!(f, "{u}"),
            Self::FormatError { rule, detail } => write!(f, "[{rule}] {detail}"),
            Self::ParameterNotFound { edition_id, name } => {
                write!(f, "edition '{edition_id}' missing parameter '{name}'")
            }
        }?;
        write!(f, "; fix={}", self.fix())
    }
}

impl Error for LawRefusal {}

// ============================================================================
// Normative §24.4 Types
// ============================================================================

/// Non-empty ordered list guaranteed to hold at least one element (`sources`, etc.).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NonEmpty<T>(Vec<T>);

impl<T> NonEmpty<T> {
    /// Wrap a vector only when non-empty.
    #[must_use]
    pub fn new(items: Vec<T>) -> Option<Self> {
        if items.is_empty() {
            None
        } else {
            Some(Self(items))
        }
    }

    /// Construct a single-element non-empty list.
    #[must_use]
    pub fn singleton(item: T) -> Self {
        Self(vec![item])
    }

    #[must_use]
    pub fn first(&self) -> &T {
        &self.0[0]
    }

    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }
}

/// Validated lowercase law-topic slug (e.g. `"preneed"`, `"preneed-retention-deposit-cancellation"`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LawTopic(String);

impl LawTopic {
    pub fn parse(raw: &str) -> Result<Self, LawRefusal> {
        let s = raw.trim();
        if s.is_empty() || s.len() > 128 {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.topic.len",
                detail: format!("topic length {} outside 1..=128", s.len()),
            });
        }
        if !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.topic.charset",
                detail: format!("topic '{s}' must use lowercase ASCII [a-z0-9_-]"),
            });
        }
        Ok(Self(s.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LawTopic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Inclusive civil effective-date interval `[from, to]` (or open-ended `[from, ∞)` when `to == None`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CivilInterval {
    from: CivilDate,
    to: Option<CivilDate>,
}

impl CivilInterval {
    /// Construct a validated effective interval requiring `to >= from` when closed.
    pub fn new(from: CivilDate, to: Option<CivilDate>) -> Result<Self, LawRefusal> {
        if let Some(end) = to
            && end < from
        {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.effective.inverted",
                detail: format!("effective end {end} precedes start {from}"),
            });
        }
        Ok(Self { from, to })
    }

    #[must_use]
    pub const fn open_from(from: CivilDate) -> Self {
        Self { from, to: None }
    }

    #[must_use]
    pub const fn from(&self) -> CivilDate {
        self.from
    }

    #[must_use]
    pub const fn to(&self) -> Option<CivilDate> {
        self.to
    }

    /// Returns `true` iff `date` lies within `[from, to]`.
    #[must_use]
    pub fn contains(&self, date: CivilDate) -> bool {
        date >= self.from && self.to.is_none_or(|end| date <= end)
    }

    /// Returns `true` iff `self` and `other` share at least one civil date.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.to.is_none_or(|end| end >= other.from) && other.to.is_none_or(|end| end >= self.from)
    }
}

/// Primary statutory or regulatory source citation archived in CAS (App. H.7, H.11).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceCitation {
    pub citation: String,
    pub section: String,
    pub anchor: String,
    pub source_url: String,
    pub source_hash: Digest32,
    pub fetched: CivilDate,
}

/// Non-author verifier qualification basis (ADJ-9, §24.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum VerifierBasis {
    Counsel,
    Licensee(Jurisdiction),
}

impl VerifierBasis {
    #[must_use]
    pub fn as_canonical_str(&self) -> String {
        match self {
            Self::Counsel => "Counsel".to_owned(),
            Self::Licensee(jur) => format!("Licensee({})", jur.as_str()),
        }
    }

    pub fn parse(raw: &str) -> Result<Self, LawRefusal> {
        let s = raw.trim();
        if s == "Counsel" {
            return Ok(Self::Counsel);
        }
        if let Some(inner) = s
            .strip_prefix("Licensee(")
            .and_then(|r| r.strip_suffix(')'))
        {
            let jur = Jurisdiction::parse(inner).map_err(|e| LawRefusal::FormatError {
                rule: "fmt_edition.review.basis",
                detail: format!("invalid Licensee jurisdiction in basis '{s}': {e}"),
            })?;
            return Ok(Self::Licensee(jur));
        }
        Err(LawRefusal::FormatError {
            rule: "fmt_edition.review.basis",
            detail: format!("unknown VerifierBasis '{s}' (expected Counsel or Licensee(<jur>))"),
        })
    }
}

/// Validated conflict-of-interest declaration reference for a [`DistinctReview`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CoiDeclarationRef(String);

impl CoiDeclarationRef {
    pub fn parse(raw: &str) -> Result<Self, LawRefusal> {
        let s = raw.trim();
        if s.is_empty() || s.len() > 128 || s.bytes().any(|b| b < 0x20 || b == 0x7F) {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.review.coi",
                detail: format!("invalid CoiDeclarationRef '{raw}'"),
            });
        }
        Ok(Self(s.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Independent non-author review record required to construct [`VerificationState::Verified`]
/// (`INV-LAW-3`, `ADJ-9`, §24.4).
///
/// All fields are strictly private with no setters. [`DistinctReview::new`] is the sole
/// constructor and refuses `curator == verifier` with `FDCARE-REF-318` (`SoD violation`, exit `7`).
/// Agents and models have no [`HumanId`], so no agent can construct a `DistinctReview`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DistinctReview {
    curator: HumanId,
    verifier: HumanId,
    basis: VerifierBasis,
    coi: CoiDeclarationRef,
    read_digest: Digest32,
    verified_at: DcInstant,
}

impl DistinctReview {
    /// Construct a `DistinctReview`, refusing when `curator == verifier` (`FDCARE-REF-318`).
    pub fn new(
        curator: HumanId,
        verifier: HumanId,
        basis: VerifierBasis,
        coi: CoiDeclarationRef,
        read_digest: Digest32,
        verified_at: DcInstant,
    ) -> Result<Self, LawRefusal> {
        if curator == verifier {
            return Err(LawRefusal::DistinctReviewViolation {
                human_id: curator,
                detail: "DistinctReview requires verifier != curator by HumanId (INV-LAW-3, ADJ-9)"
                    .to_owned(),
            });
        }
        Ok(Self {
            curator,
            verifier,
            basis,
            coi,
            read_digest,
            verified_at,
        })
    }

    #[must_use]
    pub const fn curator(&self) -> HumanId {
        self.curator
    }

    #[must_use]
    pub const fn verifier(&self) -> HumanId {
        self.verifier
    }

    #[must_use]
    pub fn basis(&self) -> &VerifierBasis {
        &self.basis
    }

    #[must_use]
    pub fn coi(&self) -> &CoiDeclarationRef {
        &self.coi
    }

    #[must_use]
    pub const fn read_digest(&self) -> Digest32 {
        self.read_digest
    }

    #[must_use]
    pub const fn verified_at(&self) -> DcInstant {
        self.verified_at
    }
}

/// Edition verification state (§24.4, `INV-LAW-3`, `ODR-06`).
///
/// There is NO path to [`VerificationState::Verified`] except by passing a valid
/// [`DistinctReview`] constructed via [`DistinctReview::new`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum VerificationState {
    Synthetic,
    Assumed,
    Unverified { curator: HumanId },
    Verified(DistinctReview),
}

impl VerificationState {
    /// Canonical verification label printed in outputs and JSONL logs.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Synthetic => "Synthetic",
            Self::Assumed => "Assumed",
            Self::Unverified { .. } => "Unverified",
            Self::Verified(_) => "Verified",
        }
    }

    #[must_use]
    pub const fn is_verified(&self) -> bool {
        matches!(self, Self::Verified(_))
    }
}

/// Lifecycle status of an [`Edition`] (`ADR-LAW-04`, §24.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EditionStatus {
    /// Proposal text: registered Sim scenario only, never Shadow.
    Draft,
    /// Adopted future-effective successor with explicit commencement date (`117` before `effective`).
    AdoptedScheduled { effective: CivilDate },
    /// Currently in force during its `effective` interval.
    InForce,
    /// Superseded by `by`; kept with its `DistinctReview` for replay (`114` for current Shadow).
    Superseded { by: EditionId },
}

/// Aggregation grain declared by an edition (`INV-LAW-4`, §24.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AggregationGrain {
    PerContract,
    PerPayment,
    PerItem,
    PerCemetery,
}

impl AggregationGrain {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PerContract => "PerContract",
            Self::PerPayment => "PerPayment",
            Self::PerItem => "PerItem",
            Self::PerCemetery => "PerCemetery",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, LawRefusal> {
        match raw.trim() {
            "PerContract" => Ok(Self::PerContract),
            "PerPayment" => Ok(Self::PerPayment),
            "PerItem" => Ok(Self::PerItem),
            "PerCemetery" => Ok(Self::PerCemetery),
            other => Err(LawRefusal::FormatError {
                rule: "fmt_edition.aggregation",
                detail: format!("unknown AggregationGrain '{other}'"),
            }),
        }
    }
}

/// Input grain for a computable rule aspect (§24.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum InputGrain {
    Contract,
    Payment,
    Item,
    CustodyEvent,
}

impl InputGrain {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Contract => "Contract",
            Self::Payment => "Payment",
            Self::Item => "Item",
            Self::CustodyEvent => "CustodyEvent",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, LawRefusal> {
        match raw.trim() {
            "Contract" => Ok(Self::Contract),
            "Payment" => Ok(Self::Payment),
            "Item" => Ok(Self::Item),
            "CustodyEvent" => Ok(Self::CustodyEvent),
            other => Err(LawRefusal::FormatError {
                rule: "fmt_edition.aspect.inputs",
                detail: format!("unknown InputGrain '{other}'"),
            }),
        }
    }
}

/// Typed reason an edition aspect or requirement evaluates to `Indeterminate` (L3, §24.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CoverageGap {
    /// Edition is not independently verified (`Synthetic`, `Assumed`, `Unverified`) or required
    /// parameter is absent.
    EditionUnverified,
    /// No edition exists for `(jurisdiction, topic, date)`.
    EditionMissing,
    /// Edition or parameter is stale/superseded (`114`).
    EditionStale,
    /// Primary source text has not been read yet (e.g., TAC portal unread).
    SourceUnread,
    /// Clock semantics (elapsed vs wall, cutoff comparator) not yet read (`OPEN-TIME-2`).
    ClockSemanticsUnread,
    /// Named statutory parameter absent from edition.
    ParameterMissing { name: String },
    /// Jurisdiction is not covered by the pack (`113`).
    JurisdictionUnsupported,
    /// Exact `(jurisdiction, topic, aspect)` coverage row is absent or deleted (L3 fail-closed;
    /// never defaults to `Met`, `NotMet`, allow, or deny).
    RowMissing {
        jurisdiction: String,
        topic: String,
        aspect: String,
    },
    /// Aspect is an L2 reserved determination requiring a §27 `HumanAct` rather than computation.
    ReservedActRequired { act_id: String },
    /// Edition verification state is not admitted in this world (e.g., `Synthetic` outside `Sim`).
    WorldNotAdmitted {
        world: WorldKind,
        verification_label: &'static str,
        fix: String,
    },
}

impl CoverageGap {
    /// Actionable fix hint describing why the aspect/requirement resolved `Indeterminate`.
    #[must_use]
    pub fn fix_text(&self) -> String {
        match self {
            Self::EditionUnverified => VERIFIER_ROUTE_FIX_TEXT.to_owned(),
            Self::EditionMissing => {
                "Inspect topic/date, request a cited edition or declare a Sim assumption".to_owned()
            }
            Self::EditionStale => {
                "Reload the current edition with `rules show`, or obtain text and re-verify"
                    .to_owned()
            }
            Self::SourceUnread => {
                "Acquire and hash primary statutory text before computing this aspect".to_owned()
            }
            Self::ClockSemanticsUnread => {
                "Read and record edition clock semantics (OPEN-TIME-2) before evaluating cutoff"
                    .to_owned()
            }
            Self::ParameterMissing { name } => {
                format!("Add dated statutory parameter '{name}' to the cited edition")
            }
            Self::JurisdictionUnsupported => {
                "Inspect the coverage map and route the affected aspect".to_owned()
            }
            Self::RowMissing {
                jurisdiction,
                topic,
                aspect,
            } => format!(
                "Inspect the coverage map (`{jurisdiction}/{topic}/{aspect}` absent) and add a cited row or route to human review"
            ),
            Self::ReservedActRequired { act_id } => {
                format!("`fdcare act packet <subject> {act_id}` (L2 reserved act; never computed)")
            }
            Self::WorldNotAdmitted { fix, .. } => fix.clone(),
        }
    }
}

/// Validated reference to a reserved act row in `registries/reserved_acts.toml` (App. H.4 / J).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ReservedActRef(String);

impl ReservedActRef {
    pub fn parse(raw: &str) -> Result<Self, LawRefusal> {
        let s = raw.trim();
        if s.is_empty() || s.len() > 128 || s.bytes().any(|b| b < 0x20 || b == 0x7F) {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.aspect.reserved_ref",
                detail: format!("invalid ReservedActRef '{raw}'"),
            });
        }
        Ok(Self(s.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Per-aspect classification within an edition (L1 Computable, L2 Reserved, L3 Indeterminate; §24.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RuleAspect {
    Computable {
        kernel: KernelId,
        inputs: InputGrain,
    },
    Reserved {
        reference: ReservedActRef,
    },
    Indeterminate {
        reason: CoverageGap,
    },
}

/// Typed evidence reference digest for requirement outcomes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct EvidenceRef(pub Digest32);

impl EvidenceRef {
    /// Construct a validated [`EvidenceRef`], refusing an all-zero sentinel digest (`205`).
    pub fn new(digest: Digest32) -> Result<Self, LawRefusal> {
        if digest == Digest32::from_bytes([0u8; 32]) {
            return Err(LawRefusal::MissingEvidence {
                detail:
                    "EvidenceRef digest cannot be all-zero (ReqOutcome::Met requires real evidence)"
                        .to_owned(),
            });
        }
        Ok(Self(digest))
    }

    /// Return whether this reference carries a real non-zero digest.
    #[must_use]
    pub fn is_non_zero(&self) -> bool {
        self.0 != Digest32::from_bytes([0u8; 32])
    }

    /// Return the underlying BLAKE3 digest.
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.0
    }
}

/// Tri-state statutory requirement outcome (`NL-15`, `INV-LAW-6`, §24.4).
///
/// A requirement outcome NEVER becomes a numeric cost, fine, or reward weight, and
/// `ReqOutcome::Met` requires a real non-zero [`EvidenceRef`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReqOutcome {
    Met {
        evidence: EvidenceRef,
    },
    NotMet {
        edition: EditionId,
        evidence: EvidenceRef,
    },
    Indeterminate {
        reason: CoverageGap,
    },
}

impl ReqOutcome {
    /// Construct [`ReqOutcome::Met`] ONLY when a real non-zero [`EvidenceRef`] is provided.
    /// Missing (`None`) or all-zero digest refuses with `FDCARE-REF-205`.
    pub fn met(evidence: Option<EvidenceRef>) -> Result<Self, LawRefusal> {
        let ev = evidence.ok_or_else(|| LawRefusal::MissingEvidence {
            detail: "ReqOutcome::Met requires an EvidenceRef (none supplied)".to_owned(),
        })?;
        let checked = EvidenceRef::new(ev.0)?;
        Ok(Self::Met { evidence: checked })
    }

    /// Construct [`ReqOutcome::NotMet`] ONLY with a cited [`EditionId`] and real non-zero [`EvidenceRef`].
    pub fn not_met(edition: EditionId, evidence: Option<EvidenceRef>) -> Result<Self, LawRefusal> {
        let ev = evidence.ok_or_else(|| LawRefusal::MissingEvidence {
            detail: "ReqOutcome::NotMet requires an EvidenceRef (none supplied)".to_owned(),
        })?;
        let checked = EvidenceRef::new(ev.0)?;
        Ok(Self::NotMet {
            edition,
            evidence: checked,
        })
    }

    /// Construct [`ReqOutcome::Indeterminate`] with an explicit [`CoverageGap`] reason.
    #[must_use]
    pub const fn indeterminate(reason: CoverageGap) -> Self {
        Self::Indeterminate { reason }
    }

    #[must_use]
    pub const fn is_met(&self) -> bool {
        matches!(self, Self::Met { .. })
    }

    #[must_use]
    pub const fn is_not_met(&self) -> bool {
        matches!(self, Self::NotMet { .. })
    }

    #[must_use]
    pub const fn is_indeterminate(&self) -> bool {
        matches!(self, Self::Indeterminate { .. })
    }

    #[must_use]
    pub const fn evidence(&self) -> Option<EvidenceRef> {
        match self {
            Self::Met { evidence } | Self::NotMet { evidence, .. } => Some(*evidence),
            Self::Indeterminate { .. } => None,
        }
    }

    #[must_use]
    pub const fn coverage_gap(&self) -> Option<&CoverageGap> {
        match self {
            Self::Indeterminate { reason } => Some(reason),
            Self::Met { .. } | Self::NotMet { .. } => None,
        }
    }
}

// ============================================================================
// Exact Dated Parameters (R3-D08; ZERO floating point)
// ============================================================================

/// Status of a dated statutory constant/parameter row (R3-D08, App. H.11).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ParameterStatus {
    Active,
    Superseded,
}

impl ParameterStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Superseded => "superseded",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, LawRefusal> {
        match raw.trim() {
            "active" => Ok(Self::Active),
            "superseded" => Ok(Self::Superseded),
            other => Err(LawRefusal::FormatError {
                rule: "fmt_edition.param.status",
                detail: format!("unknown parameter status '{other}'"),
            }),
        }
    }
}

/// Strictly exact parameter value (never `f32`/`f64`; `INV-LAW-4`, `INV-MONEY-1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ExactParamValue {
    Rational(ExactRational),
    Money(Money),
    Integer(i128),
    Qty(ExactQty),
}

impl ExactParamValue {
    #[must_use]
    pub fn as_rational(&self) -> Option<ExactRational> {
        match self {
            Self::Rational(r) => Some(*r),
            Self::Qty(q) => q.to_rational().ok(),
            Self::Integer(n) => Some(ExactRational::from_int(*n)),
            Self::Money(_) => None,
        }
    }

    #[must_use]
    pub fn as_integer(&self) -> Option<i128> {
        match self {
            Self::Integer(n) => Some(*n),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_money(&self) -> Option<&Money> {
        match self {
            Self::Money(m) => Some(m),
            _ => None,
        }
    }
}

/// Single dated, cited statutory parameter or constant row (`R3-D08`, §24.4, App. H.11).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExactParameter {
    pub name: String,
    pub value: ExactParamValue,
    pub unit: String,
    pub provision: String,
    pub effective: CivilInterval,
    pub source_url: String,
    pub retrieved: CivilDate,
    pub status: ParameterStatus,
}

/// Collection of dated statutory parameters supporting superseded rows for replay and
/// refusing `114 EditionStale` outside active effective intervals (`R3-D08`).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ExactParameters {
    rows: BTreeMap<String, Vec<ExactParameter>>,
}

impl ExactParameters {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a dated parameter row, refusing overlapping `Active` intervals for the same name.
    pub fn insert(&mut self, param: ExactParameter) -> Result<(), LawRefusal> {
        if param.name.trim().is_empty() {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.param.name",
                detail: "parameter name must be non-empty".to_owned(),
            });
        }
        if param.provision.trim().is_empty() {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.param.provision",
                detail: format!("parameter '{}' missing statutory provision", param.name),
            });
        }
        if param.source_url.trim().is_empty() {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.param.source_url",
                detail: format!("parameter '{}' missing source_url", param.name),
            });
        }
        let entry = self.rows.entry(param.name.clone()).or_default();
        if param.status == ParameterStatus::Active {
            for existing in entry.iter().filter(|e| e.status == ParameterStatus::Active) {
                if existing.effective.overlaps(&param.effective) {
                    return Err(LawRefusal::RuleConflictUnresolved {
                        jurisdiction: "param".to_owned(),
                        topic: param.name.clone(),
                        detail: format!(
                            "overlapping active effective periods for parameter '{}'",
                            param.name
                        ),
                    });
                }
            }
        }
        entry.push(param);
        entry.sort_by_key(|p| (p.effective.from(), p.effective.to(), p.status.as_str()));
        Ok(())
    }

    /// Look up the active parameter `name` at civil date `as_of`:
    /// - Missing name -> `LawRefusal::ParameterNotFound` (caller surfaces `Indeterminate(EditionUnverified)`).
    /// - Name exists, but `as_of` falls outside every active interval (or hits only a superseded row)
    ///   -> `LawRefusal::EditionStale` (`114`, exit `6`; `R3-D08`).
    pub fn lookup_at(
        &self,
        edition_id: &str,
        name: &str,
        as_of: CivilDate,
    ) -> Result<&ExactParameter, LawRefusal> {
        let Some(rows) = self.rows.get(name) else {
            return Err(LawRefusal::ParameterNotFound {
                edition_id: edition_id.to_owned(),
                name: name.to_owned(),
            });
        };
        if let Some(active) = rows
            .iter()
            .find(|r| r.status == ParameterStatus::Active && r.effective.contains(as_of))
        {
            return Ok(active);
        }
        Err(LawRefusal::EditionStale {
            edition_id: edition_id.to_owned(),
            as_of,
            detail: format!(
                "parameter '{name}' has no active effective interval containing {as_of} (R3-D08)"
            ),
        })
    }

    /// Iterate all parameter rows in canonical `(name, effective.from)` order.
    pub fn all_rows(&self) -> impl Iterator<Item = &ExactParameter> {
        self.rows.values().flat_map(|v| v.iter())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Known-answer test receipt embedded in an `FMT-EDITION-1` edition (`INV-LAW-2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KatRef {
    pub kat_id: String,
    pub description: String,
    pub expected_digest: Digest32,
    pub expected_minor_units: i128,
    pub currency: String,
}

/// Optional clock semantics recorded on clocked rules (`OPEN-TIME-2`, §24.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClockSemanticsSpec {
    pub reading: Option<String>,
    pub day_count: Option<String>,
    pub start_event: String,
    pub cutoff_comparator: Option<String>,
    pub continuity_rule: Option<String>,
}

/// Optional physical measurand and measurement location binding (`INV-LAW-9`, §24.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ThresholdBinding {
    pub measurand: String,
    pub measurement_location: String,
}

/// Complete effective-dated statutory edition (`FMT-EDITION-1`, §24.4, App. H.11).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Edition {
    pub id: EditionId,
    pub jurisdiction: Jurisdiction,
    pub topic: LawTopic,
    pub effective: CivilInterval,
    pub verified_to: CivilDate,
    pub sources: NonEmpty<SourceCitation>,
    pub verification: VerificationState,
    pub status: EditionStatus,
    pub supersedes: Option<EditionId>,
    pub kernel: Option<KernelId>,
    pub aggregation: AggregationGrain,
    pub rounding_sites: BTreeMap<String, RoundingRule>,
    pub aspects: BTreeMap<String, RuleAspect>,
    pub params: ExactParameters,
    pub kats: Vec<KatRef>,
    pub clock: Option<ClockSemanticsSpec>,
    pub threshold: Option<ThresholdBinding>,
}

/// Result of checking whether an [`Edition`] may compute in a given [`WorldKind`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WorldAdmission {
    /// Admitted to compute with its explicit verification label (`"Synthetic"`, `"Verified"`, etc.).
    Admitted { verification_label: &'static str },
    /// Must render `Indeterminate` (never silently substitute a number) with actionable fix text.
    Indeterminate { reason: CoverageGap, fix: String },
}

impl Edition {
    /// Verify that `as_of` lies within this edition's enforceable effective and verified interval
    /// (`G-LAW-EDITION`, §24.5).
    ///
    /// - `AdoptedScheduled { effective }` with `as_of < effective` -> `117 EditionNotYetInForce`.
    /// - Outside `self.effective` or `as_of > self.verified_to` -> `114 EditionStale` (exit `6`).
    pub fn check_date_admissible(&self, as_of: CivilDate) -> Result<(), LawRefusal> {
        if let EditionStatus::AdoptedScheduled { effective } = self.status
            && as_of < effective
        {
            return Err(LawRefusal::EditionNotYetInForce {
                edition_id: self.id.as_str().to_owned(),
                effective_from: effective,
                as_of,
            });
        }
        if !self.effective.contains(as_of) {
            return Err(LawRefusal::EditionStale {
                edition_id: self.id.as_str().to_owned(),
                as_of,
                detail: format!(
                    "date {as_of} is outside effective interval {}..={}",
                    self.effective.from(),
                    self.effective
                        .to()
                        .map_or_else(|| "open".to_owned(), |d| d.to_string())
                ),
            });
        }
        if as_of > self.verified_to {
            return Err(LawRefusal::EditionStale {
                edition_id: self.id.as_str().to_owned(),
                as_of,
                detail: format!(
                    "date {as_of} exceeds verified_to horizon {}",
                    self.verified_to
                ),
            });
        }
        Ok(())
    }

    /// Evaluate world-admission policy for this edition (`§24.4` table, `ADR-LAW-04`, `ODR-06`,
    /// `INV-P3`):
    ///
    /// - `WorldKind::Real` ALWAYS refuses `325 RealDeploymentClosed` (exit `7`).
    /// - `EditionStatus::Superseded` refuses `114 EditionStale` (exit `6`) in `Shadow`.
    /// - `EditionStatus::Draft` renders `Indeterminate` outside `Sim`.
    /// - `Synthetic` / `Assumed` / `Unverified` render `Indeterminate` with verifier-route fix
    ///   text outside `Sim` (admitted in `Sim` with explicit label).
    /// - `Verified(DistinctReview)` is admitted in `Sim`, `Replay`, and `Shadow` (when not `Draft`
    ///   or `Superseded` in `Shadow`).
    pub fn check_world_admission(
        &self,
        world: &WorldRef,
        sink: &mut dyn LawTraceSink,
    ) -> Result<WorldAdmission, LawRefusal> {
        let digest = edition_canonical_digest(self)?;
        let world_str = format_world_id(world);
        let ver_label = self.verification.label();

        if world.kind() == WorldKind::Real {
            let err = LawRefusal::RealDeploymentClosed {
                detail: "WorldKind::Real is closed in this plan (INV-P3, ODR-02)".to_owned(),
            };
            sink.record(LawTraceEvent {
                event: "check_world_admission",
                world: world_str,
                edition_id: self.id.as_str().to_owned(),
                jurisdiction: self.jurisdiction.as_str().to_owned(),
                topic: self.topic.as_str().to_owned(),
                verification: ver_label.to_owned(),
                digest,
                outcome: "Refused".to_owned(),
                refusal_code: Some(err.code()),
                exit_code: Some(err.exit_code()),
                fix: Some(err.fix().to_owned()),
            });
            return Err(err);
        }

        if world.kind() == WorldKind::Shadow
            && let EditionStatus::Superseded { by } = &self.status
        {
            let err = LawRefusal::EditionStale {
                edition_id: self.id.as_str().to_owned(),
                as_of: self.verified_to,
                detail: format!(
                    "Shadow packet bound to superseded edition '{}' (superseded by '{}')",
                    self.id.as_str(),
                    by.as_str()
                ),
            };
            sink.record(LawTraceEvent {
                event: "check_world_admission",
                world: world_str,
                edition_id: self.id.as_str().to_owned(),
                jurisdiction: self.jurisdiction.as_str().to_owned(),
                topic: self.topic.as_str().to_owned(),
                verification: ver_label.to_owned(),
                digest,
                outcome: "Refused".to_owned(),
                refusal_code: Some(err.code()),
                exit_code: Some(err.exit_code()),
                fix: Some(err.fix().to_owned()),
            });
            return Err(err);
        }

        if world.kind() != WorldKind::Sim
            && (matches!(self.status, EditionStatus::Draft) || !self.verification.is_verified())
        {
            let fix = format!(
                "{VERIFIER_ROUTE_FIX_TEXT}; ODR-06 requires DistinctReview (curator != verifier) before non-Sim use"
            );
            let reason = CoverageGap::WorldNotAdmitted {
                world: world.kind(),
                verification_label: ver_label,
                fix: fix.clone(),
            };
            sink.record(LawTraceEvent {
                event: "check_world_admission",
                world: world_str,
                edition_id: self.id.as_str().to_owned(),
                jurisdiction: self.jurisdiction.as_str().to_owned(),
                topic: self.topic.as_str().to_owned(),
                verification: ver_label.to_owned(),
                digest,
                outcome: "Indeterminate".to_owned(),
                refusal_code: Some(111),
                exit_code: Some(3),
                fix: Some(fix.clone()),
            });
            return Ok(WorldAdmission::Indeterminate { reason, fix });
        }

        sink.record(LawTraceEvent {
            event: "check_world_admission",
            world: world_str,
            edition_id: self.id.as_str().to_owned(),
            jurisdiction: self.jurisdiction.as_str().to_owned(),
            topic: self.topic.as_str().to_owned(),
            verification: ver_label.to_owned(),
            digest,
            outcome: format!("Admitted({ver_label})"),
            refusal_code: None,
            exit_code: None,
            fix: None,
        });
        Ok(WorldAdmission::Admitted {
            verification_label: ver_label,
        })
    }

    /// Look up a registered rounding rule for `site` (defaulting to refusing undeclared sites).
    pub fn rounding_rule_for(&self, site: &str) -> Result<RoundingRule, LawRefusal> {
        self.rounding_sites
            .get(site)
            .copied()
            .ok_or_else(|| LawRefusal::ParameterNotFound {
                edition_id: self.id.as_str().to_owned(),
                name: format!("rounding_site:{site}"),
            })
    }

    /// Render a deterministic, non-PII summary card matching `fdcare rules show` fields (§24.7).
    pub fn show_summary(&self) -> Result<EditionShowCard, LawRefusal> {
        let digest = edition_canonical_digest(self)?;
        Ok(EditionShowCard {
            edition_id: self.id.as_str().to_owned(),
            jurisdiction: self.jurisdiction.as_str().to_owned(),
            topic: self.topic.as_str().to_owned(),
            effective_from: self.effective.from(),
            effective_to: self.effective.to(),
            verified_to: self.verified_to,
            verification: self.verification.label().to_owned(),
            status: edition_status_label(&self.status),
            kernel: self.kernel.as_ref().map(|k| k.as_str().to_owned()),
            aggregation: self.aggregation.as_str().to_owned(),
            citations: self
                .sources
                .iter()
                .map(|s| format!("{} {} ({})", s.citation, s.section, s.anchor))
                .collect(),
            kat_ids: self.kats.iter().map(|k| k.kat_id.clone()).collect(),
            canonical_digest: digest,
        })
    }
}

/// Deterministic display/JSON card produced by `rules show` (§24.7).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EditionShowCard {
    pub edition_id: String,
    pub jurisdiction: String,
    pub topic: String,
    pub effective_from: CivilDate,
    pub effective_to: Option<CivilDate>,
    pub verified_to: CivilDate,
    pub verification: String,
    pub status: String,
    pub kernel: Option<String>,
    pub aggregation: String,
    pub citations: Vec<String>,
    pub kat_ids: Vec<String>,
    pub canonical_digest: Digest32,
}

fn edition_status_label(status: &EditionStatus) -> String {
    match status {
        EditionStatus::Draft => "Draft".to_owned(),
        EditionStatus::AdoptedScheduled { effective } => {
            format!("AdoptedScheduled({effective})")
        }
        EditionStatus::InForce => "InForce".to_owned(),
        EditionStatus::Superseded { by } => format!("Superseded({})", by.as_str()),
    }
}

// ============================================================================
// EditionSet — Pack Index & Overlap Guard (`110`, `113`, `114`, `116`, `117`)
// ============================================================================

/// Indexed set of editions enforcing non-overlapping effective periods per `(jurisdiction, topic)`.
#[derive(Clone, Default, Debug)]
pub struct EditionSet {
    editions: Vec<Edition>,
}

impl EditionSet {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Build a validated [`EditionSet`] from a list of editions, refusing duplicate edition IDs
    /// and overlapping effective periods for the same `(jurisdiction, topic)` (`116`).
    pub fn from_editions(editions: Vec<Edition>) -> Result<Self, LawRefusal> {
        let mut set = Self::new();
        for edition in editions {
            set.insert(edition)?;
        }
        Ok(set)
    }

    /// Insert one edition, refusing duplicate IDs and overlapping effective periods for one
    /// `(jurisdiction, topic)` (`116 RuleConflictUnresolved`).
    pub fn insert(&mut self, edition: Edition) -> Result<(), LawRefusal> {
        for existing in &self.editions {
            if existing.id == edition.id {
                return Err(LawRefusal::RuleConflictUnresolved {
                    jurisdiction: edition.jurisdiction.as_str().to_owned(),
                    topic: edition.topic.as_str().to_owned(),
                    detail: format!("duplicate edition id '{}'", edition.id.as_str()),
                });
            }
            if existing.jurisdiction == edition.jurisdiction
                && existing.topic == edition.topic
                && existing.effective.overlaps(&edition.effective)
            {
                return Err(LawRefusal::RuleConflictUnresolved {
                    jurisdiction: edition.jurisdiction.as_str().to_owned(),
                    topic: edition.topic.as_str().to_owned(),
                    detail: format!(
                        "overlapping effective periods between '{}' and '{}' for {}/{}",
                        existing.id.as_str(),
                        edition.id.as_str(),
                        edition.jurisdiction.as_str(),
                        edition.topic.as_str(),
                    ),
                });
            }
        }
        self.editions.push(edition);
        Ok(())
    }

    /// Resolve the edition governing `(jurisdiction, topic)` at `as_of`:
    /// - No editions for `jurisdiction` at all -> `113 JurisdictionUnsupported`.
    /// - No editions for `(jurisdiction, topic)` -> `110 RuleEditionMissing`.
    /// - Future `AdoptedScheduled` edition -> `117 EditionNotYetInForce`.
    /// - Date outside every effective/verified interval -> `114 EditionStale` (exit `6`).
    pub fn resolve(
        &self,
        jurisdiction: &Jurisdiction,
        topic: &LawTopic,
        as_of: CivilDate,
    ) -> Result<&Edition, LawRefusal> {
        let has_jur = self
            .editions
            .iter()
            .any(|e| &e.jurisdiction == jurisdiction);
        if !has_jur {
            return Err(LawRefusal::JurisdictionUnsupported {
                jurisdiction: jurisdiction.as_str().to_owned(),
                detail: format!(
                    "no editions loaded for jurisdiction '{}'",
                    jurisdiction.as_str()
                ),
            });
        }
        let matching: Vec<&Edition> = self
            .editions
            .iter()
            .filter(|e| &e.jurisdiction == jurisdiction && &e.topic == topic)
            .collect();
        if matching.is_empty() {
            return Err(LawRefusal::RuleEditionMissing {
                jurisdiction: jurisdiction.as_str().to_owned(),
                topic: topic.as_str().to_owned(),
                as_of,
                detail: format!(
                    "no edition for {}/{} at {as_of}",
                    jurisdiction.as_str(),
                    topic.as_str()
                ),
            });
        }

        // 1. Exact in-interval match, verifying date admissibility (`verified_to` & `AdoptedScheduled`).
        if let Some(ed) = matching
            .iter()
            .copied()
            .find(|e| e.effective.contains(as_of))
        {
            ed.check_date_admissible(as_of)?;
            return Ok(ed);
        }

        // 2. If a future AdoptedScheduled edition starts after `as_of` and no earlier edition covers
        //    `as_of`, surface 117 (`EditionNotYetInForce`).
        if let Some(ed) = matching.iter().copied().find(|e| {
            matches!(e.status, EditionStatus::AdoptedScheduled { effective } if as_of < effective)
        }) && let EditionStatus::AdoptedScheduled { effective } = ed.status
        {
            return Err(LawRefusal::EditionNotYetInForce {
                edition_id: ed.id.as_str().to_owned(),
                effective_from: effective,
                as_of,
            });
        }

        // 3. Date lies outside every effective/verified interval -> 114 EditionStale (exit 6).
        let latest = matching
            .iter()
            .copied()
            .max_by_key(|e| e.effective.from())
            .expect("matching is non-empty");
        Err(LawRefusal::EditionStale {
            edition_id: latest.id.as_str().to_owned(),
            as_of,
            detail: format!(
                "date {as_of} lies outside every verified effective interval for {}/{}",
                jurisdiction.as_str(),
                topic.as_str()
            ),
        })
    }

    #[must_use]
    pub fn editions(&self) -> &[Edition] {
        &self.editions
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.editions.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.editions.is_empty()
    }
}

// ============================================================================
// FMT-EDITION-1 Canonical Encoder & N/N-1 Decoder (ZERO FLOATS)
// ============================================================================

/// Compute the deterministic canonical BLAKE3 digest of an [`Edition`] in `FMT-EDITION-1`.
pub fn edition_canonical_digest(edition: &Edition) -> Result<Digest32, LawRefusal> {
    let doc = edition_to_toml_doc(edition)?;
    Ok(canonical_digest(&doc))
}

/// Encode an [`Edition`] to canonical `FMT-EDITION-1` TOML bytes with its embedded canonical
/// BLAKE3 `[meta] digest` (round-trips byte-identically through [`decode_fmt_edition_1`]).
pub fn encode_fmt_edition_1(edition: &Edition) -> Result<String, LawRefusal> {
    let mut doc = edition_to_toml_doc(edition)?;
    let digest = canonical_digest(&doc);
    let body_without_digest = canonicalize_toml(&doc);
    if let Some(TomlValue::Table(meta)) = doc.root.get_mut("meta") {
        meta.insert("digest".to_owned(), TomlValue::Str(digest.to_hex()));
    }
    // Emit canonical TOML preserving `[meta]` with `digest` in sorted key order so re-parsing
    // yields the exact same AST and canonical digest.
    let rendered = render_canonical_doc_with_digest(&doc);
    debug_assert_eq!(
        parse_toml(&rendered).ok().map(|d| canonicalize_toml(&d)),
        Some(body_without_digest)
    );
    Ok(rendered)
}

/// Decode and strictly validate an `FMT-EDITION-1` (`N`) or `FMT-EDITION-0` (`N-1`) TOML document.
///
/// Enforces every format rule:
/// - Rejects any floating-point literal anywhere in the AST (`fmt_edition.no_float`).
/// - Accepts `fdcare.edition/1` (`FMT-EDITION-1`, N) and `fdcare.edition/0` (`FMT-EDITION-0`, N-1).
/// - Verifies `[meta].digest` matches `canonical_digest(&doc)` verbatim (`fmt_edition.digest.mismatch`).
/// - Enforces country-prefixed `Jurisdiction`, non-empty `sources`, valid `CivilInterval`,
///   `DistinctReview` (`curator != verifier` on `Verified`), exact rational/integer/money params
///   without overlapping active intervals, and valid `KatRef` digests.
pub fn decode_fmt_edition_1(raw: &str) -> Result<Edition, LawRefusal> {
    let doc = parse_toml(raw).map_err(|e| LawRefusal::FormatError {
        rule: "fmt_edition.toml.parse",
        detail: format!("TOML parse error: {e}"),
    })?;

    // 1. Recursively forbid ANY floating-point literal anywhere in the edition AST.
    reject_any_float_in_table(&doc.root, "")?;

    // 2. Validate [meta] header (N = fdcare.edition/1, N-1 = fdcare.edition/0) and BLAKE3 digest.
    let meta = doc
        .get("meta")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| LawRefusal::FormatError {
            rule: "fmt_edition.meta.missing",
            detail: "missing required [meta] table".to_owned(),
        })?;

    let schema = req_str(meta, "meta", "schema", "fmt_edition.meta.schema")?;
    let format = req_str(meta, "meta", "format", "fmt_edition.meta.format")?;
    let is_n_minus_1 = match (schema.as_str(), format.as_str()) {
        (FMT_EDITION_SCHEMA_V1, FMT_EDITION_FORMAT_V1) => false,
        (FMT_EDITION_SCHEMA_V0, FMT_EDITION_FORMAT_V0) => true,
        _ => {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.meta.version",
                detail: format!(
                    "unsupported schema/format '{schema}' / '{format}' (expected N={FMT_EDITION_SCHEMA_V1}/{FMT_EDITION_FORMAT_V1} or N-1={FMT_EDITION_SCHEMA_V0}/{FMT_EDITION_FORMAT_V0})"
                ),
            });
        }
    };
    let _owner = req_str(meta, "meta", "owner", "fmt_edition.meta.owner")?;
    let _edit = req_str(meta, "meta", "edit", "fmt_edition.meta.edit")?;
    let digest_hex = req_str(meta, "meta", "digest", "fmt_edition.meta.digest")?;
    let claimed_digest = Digest32::from_hex(&digest_hex).map_err(|e| LawRefusal::FormatError {
        rule: "fmt_edition.digest.hex",
        detail: format!("invalid [meta].digest '{digest_hex}': {e}"),
    })?;
    let computed_digest = canonical_digest(&doc);
    if claimed_digest != computed_digest {
        return Err(LawRefusal::FormatError {
            rule: "fmt_edition.digest.mismatch",
            detail: format!(
                "[meta].digest {} does not match canonical BLAKE3 {}",
                claimed_digest.to_hex(),
                computed_digest.to_hex()
            ),
        });
    }

    // 3. Core edition identity & dates (supporting N-1 root `effective_from`/`effective_to`).
    let id_str = req_str(&doc.root, "edition", "id", "fmt_edition.id")?;
    let id = EditionId::mint(&id_str).map_err(|e| LawRefusal::FormatError {
        rule: "fmt_edition.id",
        detail: format!("invalid edition id '{id_str}': {e}"),
    })?;
    let jur_str = req_str(
        &doc.root,
        "edition",
        "jurisdiction",
        "fmt_edition.jurisdiction",
    )?;
    let jurisdiction = Jurisdiction::parse(&jur_str).map_err(|e| LawRefusal::FormatError {
        rule: "fmt_edition.jurisdiction",
        detail: format!("invalid jurisdiction '{jur_str}': {e}"),
    })?;
    let topic_str = req_str(&doc.root, "edition", "topic", "fmt_edition.topic")?;
    let topic = LawTopic::parse(&topic_str)?;

    let effective = if let Some(eff_tbl) = doc.get("effective").and_then(TomlValue::as_table) {
        let from_s = req_str(eff_tbl, "effective", "from", "fmt_edition.effective.from")?;
        let from = parse_civil_date(&from_s, "fmt_edition.effective.from")?;
        let to = match eff_tbl.get("to") {
            Some(v) => {
                let s = v.as_str().ok_or_else(|| LawRefusal::FormatError {
                    rule: "fmt_edition.effective.to",
                    detail: "effective.to must be an ISO date string".to_owned(),
                })?;
                if s.is_empty() {
                    None
                } else {
                    Some(parse_civil_date(s, "fmt_edition.effective.to")?)
                }
            }
            None => None,
        };
        CivilInterval::new(from, to)?
    } else if is_n_minus_1 {
        let from_s = req_str(
            &doc.root,
            "edition",
            "effective_from",
            "fmt_edition.effective.from",
        )?;
        let from = parse_civil_date(&from_s, "fmt_edition.effective.from")?;
        let to = match doc.get("effective_to").and_then(TomlValue::as_str) {
            Some(s) if !s.is_empty() => Some(parse_civil_date(s, "fmt_edition.effective.to")?),
            _ => None,
        };
        CivilInterval::new(from, to)?
    } else {
        return Err(LawRefusal::FormatError {
            rule: "fmt_edition.effective.missing",
            detail: "missing required [effective] table".to_owned(),
        });
    };

    let verified_to_s = req_str(
        &doc.root,
        "edition",
        "verified_to",
        "fmt_edition.verified_to",
    )?;
    let verified_to = parse_civil_date(&verified_to_s, "fmt_edition.verified_to")?;

    let supersedes = match doc.get("supersedes") {
        Some(v) => {
            let s = v.as_str().ok_or_else(|| LawRefusal::FormatError {
                rule: "fmt_edition.supersedes",
                detail: "supersedes must be a string".to_owned(),
            })?;
            if s.is_empty() {
                None
            } else {
                Some(EditionId::mint(s).map_err(|e| LawRefusal::FormatError {
                    rule: "fmt_edition.supersedes",
                    detail: format!("invalid supersedes EditionId '{s}': {e}"),
                })?)
            }
        }
        None => None,
    };

    let kernel = match doc.get("kernel") {
        Some(v) => {
            let s = v.as_str().ok_or_else(|| LawRefusal::FormatError {
                rule: "fmt_edition.kernel",
                detail: "kernel must be a string".to_owned(),
            })?;
            if s.is_empty() {
                None
            } else {
                Some(KernelId::parse(s)?)
            }
        }
        None => None,
    };

    let agg_str = req_str(
        &doc.root,
        "edition",
        "aggregation",
        "fmt_edition.aggregation",
    )?;
    let aggregation = AggregationGrain::parse(&agg_str)?;

    // 4. Status (N-1 allows omitting `status`, defaulting to `InForce`).
    let status = parse_status(&doc.root, is_n_minus_1)?;

    // 5. Verification + DistinctReview guard (strictly via DistinctReview::new).
    let verification = parse_verification(&doc.root)?;

    // 6. Sources (NonEmpty).
    let sources = parse_sources(&doc.root)?;

    // 7. Rounding sites.
    let rounding_sites = parse_rounding_sites(&doc.root, is_n_minus_1)?;

    // 8. Aspects.
    let aspects = parse_aspects(&doc.root, is_n_minus_1)?;

    // 9. Dated exact parameters (R3-D08; rejects floats, den <= 0, overlapping active intervals).
    let params = parse_parameters(&doc.root)?;

    // 10. KAT receipts.
    let kats = parse_kats(&doc.root)?;

    // 11. Optional clock semantics & threshold binding.
    let clock = parse_clock_semantics(&doc.root)?;
    let threshold = parse_threshold_binding(&doc.root)?;

    Ok(Edition {
        id,
        jurisdiction,
        topic,
        effective,
        verified_to,
        sources,
        verification,
        status,
        supersedes,
        kernel,
        aggregation,
        rounding_sites,
        aspects,
        params,
        kats,
        clock,
        threshold,
    })
}

fn edition_to_toml_doc(edition: &Edition) -> Result<TomlDocument, LawRefusal> {
    let mut root = BTreeMap::new();

    let mut meta = BTreeMap::new();
    meta.insert(
        "schema".to_owned(),
        TomlValue::Str(FMT_EDITION_SCHEMA_V1.to_owned()),
    );
    meta.insert(
        "format".to_owned(),
        TomlValue::Str(FMT_EDITION_FORMAT_V1.to_owned()),
    );
    meta.insert("owner".to_owned(), TomlValue::Str("§24.4".to_owned()));
    meta.insert("edit".to_owned(), TomlValue::Str("generated".to_owned()));
    root.insert("meta".to_owned(), TomlValue::Table(meta));

    root.insert(
        "id".to_owned(),
        TomlValue::Str(edition.id.as_str().to_owned()),
    );
    root.insert(
        "jurisdiction".to_owned(),
        TomlValue::Str(edition.jurisdiction.as_str().to_owned()),
    );
    root.insert(
        "topic".to_owned(),
        TomlValue::Str(edition.topic.as_str().to_owned()),
    );
    root.insert(
        "verified_to".to_owned(),
        TomlValue::Str(edition.verified_to.to_string()),
    );
    root.insert(
        "aggregation".to_owned(),
        TomlValue::Str(edition.aggregation.as_str().to_owned()),
    );

    if let Some(sup) = &edition.supersedes {
        root.insert(
            "supersedes".to_owned(),
            TomlValue::Str(sup.as_str().to_owned()),
        );
    }
    if let Some(k) = &edition.kernel {
        root.insert("kernel".to_owned(), TomlValue::Str(k.as_str().to_owned()));
    }

    // [effective]
    let mut eff = BTreeMap::new();
    eff.insert(
        "from".to_owned(),
        TomlValue::Str(edition.effective.from().to_string()),
    );
    if let Some(to) = edition.effective.to() {
        eff.insert("to".to_owned(), TomlValue::Str(to.to_string()));
    }
    root.insert("effective".to_owned(), TomlValue::Table(eff));

    // [status]
    let mut st = BTreeMap::new();
    match &edition.status {
        EditionStatus::Draft => {
            st.insert("kind".to_owned(), TomlValue::Str("Draft".to_owned()));
        }
        EditionStatus::AdoptedScheduled { effective } => {
            st.insert(
                "kind".to_owned(),
                TomlValue::Str("AdoptedScheduled".to_owned()),
            );
            st.insert(
                "effective".to_owned(),
                TomlValue::Str(effective.to_string()),
            );
        }
        EditionStatus::InForce => {
            st.insert("kind".to_owned(), TomlValue::Str("InForce".to_owned()));
        }
        EditionStatus::Superseded { by } => {
            st.insert("kind".to_owned(), TomlValue::Str("Superseded".to_owned()));
            st.insert("by".to_owned(), TomlValue::Str(by.as_str().to_owned()));
        }
    }
    root.insert("status".to_owned(), TomlValue::Table(st));

    // verification + optional [review]
    match &edition.verification {
        VerificationState::Synthetic => {
            root.insert(
                "verification".to_owned(),
                TomlValue::Str("Synthetic".to_owned()),
            );
        }
        VerificationState::Assumed => {
            root.insert(
                "verification".to_owned(),
                TomlValue::Str("Assumed".to_owned()),
            );
        }
        VerificationState::Unverified { curator } => {
            root.insert(
                "verification".to_owned(),
                TomlValue::Str("Unverified".to_owned()),
            );
            root.insert(
                "curator_human_id".to_owned(),
                TomlValue::Int(i128::from(curator.as_u64())),
            );
        }
        VerificationState::Verified(review) => {
            root.insert(
                "verification".to_owned(),
                TomlValue::Str("Verified".to_owned()),
            );
            let mut rev = BTreeMap::new();
            rev.insert(
                "curator".to_owned(),
                TomlValue::Int(i128::from(review.curator().as_u64())),
            );
            rev.insert(
                "verifier".to_owned(),
                TomlValue::Int(i128::from(review.verifier().as_u64())),
            );
            rev.insert(
                "basis".to_owned(),
                TomlValue::Str(review.basis().as_canonical_str()),
            );
            rev.insert(
                "coi".to_owned(),
                TomlValue::Str(review.coi().as_str().to_owned()),
            );
            rev.insert(
                "read_digest".to_owned(),
                TomlValue::Str(review.read_digest().to_hex()),
            );
            rev.insert(
                "verified_at_us".to_owned(),
                TomlValue::Int(i128::from(review.verified_at().as_micros())),
            );
            root.insert("review".to_owned(), TomlValue::Table(rev));
        }
    }

    // [[sources]]
    let mut srcs = Vec::with_capacity(edition.sources.len());
    for s in edition.sources.iter() {
        let mut t = BTreeMap::new();
        t.insert("citation".to_owned(), TomlValue::Str(s.citation.clone()));
        t.insert("section".to_owned(), TomlValue::Str(s.section.clone()));
        t.insert("anchor".to_owned(), TomlValue::Str(s.anchor.clone()));
        t.insert(
            "source_url".to_owned(),
            TomlValue::Str(s.source_url.clone()),
        );
        t.insert(
            "source_hash".to_owned(),
            TomlValue::Str(s.source_hash.to_hex()),
        );
        t.insert("fetched".to_owned(), TomlValue::Str(s.fetched.to_string()));
        srcs.push(TomlValue::Table(t));
    }
    root.insert("sources".to_owned(), TomlValue::Array(srcs));

    // [rounding_sites]
    if !edition.rounding_sites.is_empty() {
        let mut rs = BTreeMap::new();
        for (site, rule) in &edition.rounding_sites {
            rs.insert(
                site.clone(),
                TomlValue::Str(rounding_rule_str(*rule).to_owned()),
            );
        }
        root.insert("rounding_sites".to_owned(), TomlValue::Table(rs));
    }

    // [[aspects]]
    if !edition.aspects.is_empty() {
        let mut arr = Vec::with_capacity(edition.aspects.len());
        for (name, aspect) in &edition.aspects {
            let mut t = BTreeMap::new();
            t.insert("name".to_owned(), TomlValue::Str(name.clone()));
            match aspect {
                RuleAspect::Computable { kernel, inputs } => {
                    t.insert("kind".to_owned(), TomlValue::Str("Computable".to_owned()));
                    t.insert(
                        "kernel".to_owned(),
                        TomlValue::Str(kernel.as_str().to_owned()),
                    );
                    t.insert(
                        "inputs".to_owned(),
                        TomlValue::Str(inputs.as_str().to_owned()),
                    );
                }
                RuleAspect::Reserved { reference } => {
                    t.insert("kind".to_owned(), TomlValue::Str("Reserved".to_owned()));
                    t.insert(
                        "reference".to_owned(),
                        TomlValue::Str(reference.as_str().to_owned()),
                    );
                }
                RuleAspect::Indeterminate { reason } => {
                    t.insert(
                        "kind".to_owned(),
                        TomlValue::Str("Indeterminate".to_owned()),
                    );
                    t.insert(
                        "reason".to_owned(),
                        TomlValue::Str(coverage_gap_code(reason)),
                    );
                }
            }
            arr.push(TomlValue::Table(t));
        }
        root.insert("aspects".to_owned(), TomlValue::Array(arr));
    }

    // [[params]]
    if !edition.params.is_empty() {
        let mut arr = Vec::new();
        for p in edition.params.all_rows() {
            let mut t = BTreeMap::new();
            t.insert("name".to_owned(), TomlValue::Str(p.name.clone()));
            t.insert("unit".to_owned(), TomlValue::Str(p.unit.clone()));
            t.insert("provision".to_owned(), TomlValue::Str(p.provision.clone()));
            t.insert(
                "effective_from".to_owned(),
                TomlValue::Str(p.effective.from().to_string()),
            );
            if let Some(to) = p.effective.to() {
                t.insert("effective_to".to_owned(), TomlValue::Str(to.to_string()));
            }
            t.insert(
                "source_url".to_owned(),
                TomlValue::Str(p.source_url.clone()),
            );
            t.insert(
                "retrieved".to_owned(),
                TomlValue::Str(p.retrieved.to_string()),
            );
            t.insert(
                "status".to_owned(),
                TomlValue::Str(p.status.as_str().to_owned()),
            );
            match &p.value {
                ExactParamValue::Rational(r) => {
                    t.insert(
                        "value_kind".to_owned(),
                        TomlValue::Str("rational".to_owned()),
                    );
                    t.insert("num".to_owned(), TomlValue::Int(r.num()));
                    t.insert("den".to_owned(), TomlValue::Int(r.den()));
                }
                ExactParamValue::Money(m) => {
                    t.insert("value_kind".to_owned(), TomlValue::Str("money".to_owned()));
                    t.insert("minor".to_owned(), TomlValue::Int(m.mantissa()));
                    t.insert("currency".to_owned(), TomlValue::Str(m.unit().code.clone()));
                }
                ExactParamValue::Integer(n) => {
                    t.insert(
                        "value_kind".to_owned(),
                        TomlValue::Str("integer".to_owned()),
                    );
                    t.insert("value".to_owned(), TomlValue::Int(*n));
                }
                ExactParamValue::Qty(q) => {
                    t.insert("value_kind".to_owned(), TomlValue::Str("qty".to_owned()));
                    t.insert("mantissa".to_owned(), TomlValue::Int(q.mantissa()));
                    t.insert("scale".to_owned(), TomlValue::Int(i128::from(q.scale())));
                    t.insert(
                        "qty_unit".to_owned(),
                        TomlValue::Str(q.unit().code().to_owned()),
                    );
                    t.insert(
                        "qty_unit_version".to_owned(),
                        TomlValue::Int(i128::from(q.unit().version())),
                    );
                }
            }
            arr.push(TomlValue::Table(t));
        }
        root.insert("params".to_owned(), TomlValue::Array(arr));
    }

    // [[kats]]
    if !edition.kats.is_empty() {
        let mut arr = Vec::with_capacity(edition.kats.len());
        for k in &edition.kats {
            let mut t = BTreeMap::new();
            t.insert("kat_id".to_owned(), TomlValue::Str(k.kat_id.clone()));
            t.insert(
                "description".to_owned(),
                TomlValue::Str(k.description.clone()),
            );
            t.insert(
                "expected_digest".to_owned(),
                TomlValue::Str(k.expected_digest.to_hex()),
            );
            t.insert(
                "expected_minor_units".to_owned(),
                TomlValue::Int(k.expected_minor_units),
            );
            t.insert("currency".to_owned(), TomlValue::Str(k.currency.clone()));
            arr.push(TomlValue::Table(t));
        }
        root.insert("kats".to_owned(), TomlValue::Array(arr));
    }

    if let Some(c) = &edition.clock {
        let mut t = BTreeMap::new();
        t.insert(
            "start_event".to_owned(),
            TomlValue::Str(c.start_event.clone()),
        );
        if let Some(r) = &c.reading {
            t.insert("reading".to_owned(), TomlValue::Str(r.clone()));
        }
        if let Some(d) = &c.day_count {
            t.insert("day_count".to_owned(), TomlValue::Str(d.clone()));
        }
        if let Some(cc) = &c.cutoff_comparator {
            t.insert("cutoff_comparator".to_owned(), TomlValue::Str(cc.clone()));
        }
        if let Some(cr) = &c.continuity_rule {
            t.insert("continuity_rule".to_owned(), TomlValue::Str(cr.clone()));
        }
        root.insert("clock".to_owned(), TomlValue::Table(t));
    }

    if let Some(th) = &edition.threshold {
        let mut t = BTreeMap::new();
        t.insert("measurand".to_owned(), TomlValue::Str(th.measurand.clone()));
        t.insert(
            "measurement_location".to_owned(),
            TomlValue::Str(th.measurement_location.clone()),
        );
        root.insert("threshold".to_owned(), TomlValue::Table(t));
    }

    Ok(TomlDocument { root })
}

pub(crate) fn render_canonical_doc_with_digest(doc: &TomlDocument) -> String {
    let mut out = String::new();
    emit_toml_table(&doc.root, &[], &mut out);
    out
}

fn emit_toml_table(table: &BTreeMap<String, TomlValue>, prefix: &[String], out: &mut String) {
    for (key, val) in table {
        if !is_toml_section(val) {
            emit_toml_key(key, out);
            out.push_str(" = ");
            emit_toml_inline(val, out);
            out.push('\n');
        }
    }
    for (key, val) in table {
        if !is_toml_section(val) {
            continue;
        }
        let mut next = prefix.to_vec();
        next.push(key.clone());
        match val {
            TomlValue::Table(sub) => {
                if !out.is_empty() && !out.ends_with("\n\n") {
                    out.push('\n');
                }
                out.push('[');
                emit_toml_path(&next, out);
                out.push_str("]\n");
                emit_toml_table(sub, &next, out);
            }
            TomlValue::Array(items) => {
                for item in items {
                    if let TomlValue::Table(sub) = item {
                        if !out.is_empty() && !out.ends_with("\n\n") {
                            out.push('\n');
                        }
                        out.push_str("[[");
                        emit_toml_path(&next, out);
                        out.push_str("]]\n");
                        emit_toml_table(sub, &next, out);
                    }
                }
            }
            _ => {}
        }
    }
}

fn is_toml_section(val: &TomlValue) -> bool {
    match val {
        TomlValue::Table(_) => true,
        TomlValue::Array(items) => {
            !items.is_empty() && items.iter().all(|v| matches!(v, TomlValue::Table(_)))
        }
        _ => false,
    }
}

fn emit_toml_path(path: &[String], out: &mut String) {
    for (i, seg) in path.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        emit_toml_key(seg, out);
    }
}

fn emit_toml_key(key: &str, out: &mut String) {
    let bare = !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if bare {
        out.push_str(key);
    } else {
        emit_toml_str(key, out);
    }
}

fn emit_toml_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn emit_toml_inline(val: &TomlValue, out: &mut String) {
    match val {
        TomlValue::Str(s) => emit_toml_str(s, out),
        TomlValue::Int(n) => {
            use std::fmt::Write as _;
            let _ = write!(out, "{n}");
        }
        TomlValue::Float(raw) => out.push_str(raw),
        TomlValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        TomlValue::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                emit_toml_inline(item, out);
            }
            out.push(']');
        }
        TomlValue::Table(map) => {
            out.push_str("{ ");
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                emit_toml_key(k, out);
                out.push_str(" = ");
                emit_toml_inline(v, out);
            }
            out.push_str(" }");
        }
    }
}

pub(crate) fn reject_any_float_in_table(
    table: &BTreeMap<String, TomlValue>,
    prefix: &str,
) -> Result<(), LawRefusal> {
    for (k, v) in table {
        let path = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        reject_any_float_in_value(v, &path)?;
    }
    Ok(())
}

fn reject_any_float_in_value(val: &TomlValue, path: &str) -> Result<(), LawRefusal> {
    match val {
        TomlValue::Float(raw) => Err(LawRefusal::FormatError {
            rule: "fmt_edition.no_float",
            detail: format!(
                "floating-point literal '{raw}' forbidden at '{path}' (use exact rational or integer minor units)"
            ),
        }),
        TomlValue::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                reject_any_float_in_value(item, &format!("{path}[{idx}]"))?;
            }
            Ok(())
        }
        TomlValue::Table(map) => reject_any_float_in_table(map, path),
        TomlValue::Str(_) | TomlValue::Int(_) | TomlValue::Bool(_) => Ok(()),
    }
}

pub(crate) fn req_str(
    tbl: &BTreeMap<String, TomlValue>,
    ctx: &str,
    field: &str,
    rule: &'static str,
) -> Result<String, LawRefusal> {
    tbl.get(field)
        .and_then(TomlValue::as_str)
        .map(str::to_owned)
        .ok_or_else(|| LawRefusal::FormatError {
            rule,
            detail: format!("missing or non-string field '{ctx}.{field}'"),
        })
}

fn req_i128(
    tbl: &BTreeMap<String, TomlValue>,
    ctx: &str,
    field: &str,
    rule: &'static str,
) -> Result<i128, LawRefusal> {
    tbl.get(field)
        .and_then(TomlValue::as_i128)
        .ok_or_else(|| LawRefusal::FormatError {
            rule,
            detail: format!("missing or non-integer field '{ctx}.{field}'"),
        })
}

pub(crate) fn parse_civil_date(raw: &str, rule: &'static str) -> Result<CivilDate, LawRefusal> {
    let s = raw.trim();
    let mut parts = s.split('-');
    let (Some(y_s), Some(m_s), Some(d_s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LawRefusal::FormatError {
            rule,
            detail: format!("invalid ISO civil date '{s}' (expected YYYY-MM-DD)"),
        });
    };
    if y_s.len() != 4 || m_s.len() != 2 || d_s.len() != 2 {
        return Err(LawRefusal::FormatError {
            rule,
            detail: format!("civil date '{s}' must be zero-padded YYYY-MM-DD"),
        });
    }
    let y = y_s.parse::<i16>().map_err(|_| LawRefusal::FormatError {
        rule,
        detail: format!("invalid year in civil date '{s}'"),
    })?;
    let m = m_s.parse::<u8>().map_err(|_| LawRefusal::FormatError {
        rule,
        detail: format!("invalid month in civil date '{s}'"),
    })?;
    let d = d_s.parse::<u8>().map_err(|_| LawRefusal::FormatError {
        rule,
        detail: format!("invalid day in civil date '{s}'"),
    })?;
    CivilDate::new(y, m, d).map_err(|e| LawRefusal::FormatError {
        rule,
        detail: format!("invalid calendar date '{s}': {e}"),
    })
}

fn parse_status(
    root: &BTreeMap<String, TomlValue>,
    is_n_minus_1: bool,
) -> Result<EditionStatus, LawRefusal> {
    let Some(st_val) = root.get("status") else {
        if is_n_minus_1 {
            return Ok(EditionStatus::InForce);
        }
        return Err(LawRefusal::FormatError {
            rule: "fmt_edition.status.missing",
            detail: "missing required [status] table".to_owned(),
        });
    };
    if let Some(kind_str) = st_val.as_str() {
        // N-1 compact scalar status (`status = "InForce"` or `"Draft"`).
        if is_n_minus_1 {
            return match kind_str {
                "Draft" => Ok(EditionStatus::Draft),
                "InForce" => Ok(EditionStatus::InForce),
                other => Err(LawRefusal::FormatError {
                    rule: "fmt_edition.status.kind",
                    detail: format!("unsupported compact N-1 status '{other}'"),
                }),
            };
        }
        return Err(LawRefusal::FormatError {
            rule: "fmt_edition.status.type",
            detail: "FMT-EDITION-1 requires [status] table with 'kind'".to_owned(),
        });
    }
    let st = st_val.as_table().ok_or_else(|| LawRefusal::FormatError {
        rule: "fmt_edition.status.type",
        detail: "[status] must be a table".to_owned(),
    })?;
    let kind = req_str(st, "status", "kind", "fmt_edition.status.kind")?;
    match kind.as_str() {
        "Draft" => Ok(EditionStatus::Draft),
        "InForce" => Ok(EditionStatus::InForce),
        "AdoptedScheduled" => {
            let eff_s = req_str(st, "status", "effective", "fmt_edition.status.effective")?;
            let effective = parse_civil_date(&eff_s, "fmt_edition.status.effective")?;
            Ok(EditionStatus::AdoptedScheduled { effective })
        }
        "Superseded" => {
            let by_s = req_str(st, "status", "by", "fmt_edition.status.by")?;
            let by = EditionId::mint(&by_s).map_err(|e| LawRefusal::FormatError {
                rule: "fmt_edition.status.by",
                detail: format!("invalid Superseded EditionId '{by_s}': {e}"),
            })?;
            Ok(EditionStatus::Superseded { by })
        }
        other => Err(LawRefusal::FormatError {
            rule: "fmt_edition.status.kind",
            detail: format!("unknown EditionStatus kind '{other}'"),
        }),
    }
}

fn parse_verification(root: &BTreeMap<String, TomlValue>) -> Result<VerificationState, LawRefusal> {
    let ver = req_str(root, "edition", "verification", "fmt_edition.verification")?;
    let review_tbl = root.get("review");
    match ver.as_str() {
        "Synthetic" => {
            if review_tbl.is_some() {
                return Err(LawRefusal::FormatError {
                    rule: "fmt_edition.review.unexpected",
                    detail: "Synthetic edition must not carry a [review] table".to_owned(),
                });
            }
            Ok(VerificationState::Synthetic)
        }
        "Assumed" => {
            if review_tbl.is_some() {
                return Err(LawRefusal::FormatError {
                    rule: "fmt_edition.review.unexpected",
                    detail: "Assumed edition must not carry a [review] table".to_owned(),
                });
            }
            Ok(VerificationState::Assumed)
        }
        "Unverified" => {
            if review_tbl.is_some() {
                return Err(LawRefusal::FormatError {
                    rule: "fmt_edition.review.unexpected",
                    detail: "Unverified edition must not carry a [review] table".to_owned(),
                });
            }
            let raw_id = req_i128(
                root,
                "edition",
                "curator_human_id",
                "fmt_edition.verification.curator",
            )?;
            let id_u64 = u64::try_from(raw_id).map_err(|_| LawRefusal::FormatError {
                rule: "fmt_edition.verification.curator",
                detail: format!("curator_human_id {raw_id} out of u64 range"),
            })?;
            Ok(VerificationState::Unverified {
                curator: HumanId::mint(id_u64),
            })
        }
        "Verified" => {
            let rev = review_tbl.and_then(TomlValue::as_table).ok_or_else(|| {
                LawRefusal::FormatError {
                    rule: "fmt_edition.review.missing",
                    detail: "Verified edition requires a [review] table (DistinctReview)"
                        .to_owned(),
                }
            })?;
            let cur_i = req_i128(rev, "review", "curator", "fmt_edition.review.curator")?;
            let ver_i = req_i128(rev, "review", "verifier", "fmt_edition.review.verifier")?;
            let cur_u = u64::try_from(cur_i).map_err(|_| LawRefusal::FormatError {
                rule: "fmt_edition.review.curator",
                detail: format!("review.curator {cur_i} out of u64 range"),
            })?;
            let ver_u = u64::try_from(ver_i).map_err(|_| LawRefusal::FormatError {
                rule: "fmt_edition.review.verifier",
                detail: format!("review.verifier {ver_i} out of u64 range"),
            })?;
            let basis_s = req_str(rev, "review", "basis", "fmt_edition.review.basis")?;
            let basis = VerifierBasis::parse(&basis_s)?;
            let coi_s = req_str(rev, "review", "coi", "fmt_edition.review.coi")?;
            let coi = CoiDeclarationRef::parse(&coi_s)?;
            let dig_s = req_str(
                rev,
                "review",
                "read_digest",
                "fmt_edition.review.read_digest",
            )?;
            let read_digest = Digest32::from_hex(&dig_s).map_err(|e| LawRefusal::FormatError {
                rule: "fmt_edition.review.read_digest",
                detail: format!("invalid review.read_digest '{dig_s}': {e}"),
            })?;
            let at_i = req_i128(
                rev,
                "review",
                "verified_at_us",
                "fmt_edition.review.verified_at_us",
            )?;
            let at_i64 = i64::try_from(at_i).map_err(|_| LawRefusal::FormatError {
                rule: "fmt_edition.review.verified_at_us",
                detail: format!("review.verified_at_us {at_i} out of i64 range"),
            })?;
            let review = DistinctReview::new(
                HumanId::mint(cur_u),
                HumanId::mint(ver_u),
                basis,
                coi,
                read_digest,
                DcInstant::from_micros(at_i64),
            )?;
            Ok(VerificationState::Verified(review))
        }
        other => Err(LawRefusal::FormatError {
            rule: "fmt_edition.verification.unknown",
            detail: format!("unknown VerificationState '{other}'"),
        }),
    }
}

fn parse_sources(
    root: &BTreeMap<String, TomlValue>,
) -> Result<NonEmpty<SourceCitation>, LawRefusal> {
    let arr = root
        .get("sources")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| LawRefusal::FormatError {
            rule: "fmt_edition.sources.missing",
            detail: "missing required [[sources]] array".to_owned(),
        })?;
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("sources[{idx}]");
        let t = item.as_table().ok_or_else(|| LawRefusal::FormatError {
            rule: "fmt_edition.sources.entry",
            detail: format!("{ctx} must be a table"),
        })?;
        let citation = req_str(t, &ctx, "citation", "fmt_edition.sources.citation")?;
        if citation.trim().is_empty() {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.sources.citation",
                detail: format!("{ctx}.citation must be non-empty"),
            });
        }
        let section = req_str(t, &ctx, "section", "fmt_edition.sources.section")?;
        let anchor = req_str(t, &ctx, "anchor", "fmt_edition.sources.anchor")?;
        let source_url = req_str(t, &ctx, "source_url", "fmt_edition.sources.source_url")?;
        let hash_s = req_str(t, &ctx, "source_hash", "fmt_edition.sources.source_hash")?;
        let source_hash = Digest32::from_hex(&hash_s).map_err(|e| LawRefusal::FormatError {
            rule: "fmt_edition.sources.source_hash",
            detail: format!("{ctx}.source_hash invalid BLAKE3 hex '{hash_s}': {e}"),
        })?;
        let fetched_s = req_str(t, &ctx, "fetched", "fmt_edition.sources.fetched")?;
        let fetched = parse_civil_date(&fetched_s, "fmt_edition.sources.fetched")?;
        out.push(SourceCitation {
            citation,
            section,
            anchor,
            source_url,
            source_hash,
            fetched,
        });
    }
    NonEmpty::new(out).ok_or_else(|| LawRefusal::FormatError {
        rule: "fmt_edition.sources.empty",
        detail: "edition must cite at least one source (NonEmpty<SourceCitation>)".to_owned(),
    })
}

fn parse_rounding_sites(
    root: &BTreeMap<String, TomlValue>,
    is_n_minus_1: bool,
) -> Result<BTreeMap<String, RoundingRule>, LawRefusal> {
    let mut sites = BTreeMap::new();
    let Some(val) = root.get("rounding_sites") else {
        if is_n_minus_1 {
            // N-1 legacy editions default standard rounding sites to HalfEven.
            sites.insert("retention_cap".to_owned(), RoundingRule::HalfEven);
            sites.insert("payment_retention".to_owned(), RoundingRule::HalfEven);
            sites.insert("earnings_share".to_owned(), RoundingRule::HalfEven);
            sites.insert("first_year_floor".to_owned(), RoundingRule::HalfEven);
        }
        return Ok(sites);
    };
    let tbl = val.as_table().ok_or_else(|| LawRefusal::FormatError {
        rule: "fmt_edition.rounding_sites",
        detail: "[rounding_sites] must be a table".to_owned(),
    })?;
    for (site, rule_val) in tbl {
        let rule_s = rule_val.as_str().ok_or_else(|| LawRefusal::FormatError {
            rule: "fmt_edition.rounding_sites",
            detail: format!("rounding_sites.{site} must be a string"),
        })?;
        let rule = parse_rounding_rule(rule_s)?;
        sites.insert(site.clone(), rule);
    }
    Ok(sites)
}

fn parse_aspects(
    root: &BTreeMap<String, TomlValue>,
    _is_n_minus_1: bool,
) -> Result<BTreeMap<String, RuleAspect>, LawRefusal> {
    let mut out = BTreeMap::new();
    let Some(val) = root.get("aspects") else {
        return Ok(out);
    };
    let arr = val.as_array().ok_or_else(|| LawRefusal::FormatError {
        rule: "fmt_edition.aspects",
        detail: "[[aspects]] must be an array".to_owned(),
    })?;
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("aspects[{idx}]");
        let t = item.as_table().ok_or_else(|| LawRefusal::FormatError {
            rule: "fmt_edition.aspects.entry",
            detail: format!("{ctx} must be a table"),
        })?;
        let name = req_str(t, &ctx, "name", "fmt_edition.aspects.name")?;
        let kind = req_str(t, &ctx, "kind", "fmt_edition.aspects.kind")?;
        let aspect = match kind.as_str() {
            "Computable" => {
                let k_s = req_str(t, &ctx, "kernel", "fmt_edition.aspects.kernel")?;
                let i_s = req_str(t, &ctx, "inputs", "fmt_edition.aspects.inputs")?;
                RuleAspect::Computable {
                    kernel: KernelId::parse(&k_s)?,
                    inputs: InputGrain::parse(&i_s)?,
                }
            }
            "Reserved" => {
                let r_s = req_str(t, &ctx, "reference", "fmt_edition.aspects.reference")?;
                RuleAspect::Reserved {
                    reference: ReservedActRef::parse(&r_s)?,
                }
            }
            "Indeterminate" => {
                let reason_s = req_str(t, &ctx, "reason", "fmt_edition.aspects.reason")?;
                RuleAspect::Indeterminate {
                    reason: parse_coverage_gap(&reason_s)?,
                }
            }
            other => {
                return Err(LawRefusal::FormatError {
                    rule: "fmt_edition.aspects.kind",
                    detail: format!("unknown RuleAspect kind '{other}'"),
                });
            }
        };
        if out.insert(name.clone(), aspect).is_some() {
            return Err(LawRefusal::FormatError {
                rule: "fmt_edition.aspects.duplicate",
                detail: format!("duplicate aspect name '{name}'"),
            });
        }
    }
    Ok(out)
}

fn parse_parameters(root: &BTreeMap<String, TomlValue>) -> Result<ExactParameters, LawRefusal> {
    let mut params = ExactParameters::new();
    let Some(val) = root.get("params") else {
        return Ok(params);
    };
    let arr = val.as_array().ok_or_else(|| LawRefusal::FormatError {
        rule: "fmt_edition.params",
        detail: "[[params]] must be an array".to_owned(),
    })?;
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("params[{idx}]");
        let t = item.as_table().ok_or_else(|| LawRefusal::FormatError {
            rule: "fmt_edition.params.entry",
            detail: format!("{ctx} must be a table"),
        })?;
        let name = req_str(t, &ctx, "name", "fmt_edition.param.name")?;
        let unit = req_str(t, &ctx, "unit", "fmt_edition.param.unit")?;
        let provision = req_str(t, &ctx, "provision", "fmt_edition.param.provision")?;
        let eff_from_s = req_str(
            t,
            &ctx,
            "effective_from",
            "fmt_edition.param.effective_from",
        )?;
        let eff_from = parse_civil_date(&eff_from_s, "fmt_edition.param.effective_from")?;
        let eff_to = match t.get("effective_to").and_then(TomlValue::as_str) {
            Some(s) if !s.is_empty() => {
                Some(parse_civil_date(s, "fmt_edition.param.effective_to")?)
            }
            _ => None,
        };
        let effective = CivilInterval::new(eff_from, eff_to)?;
        let source_url = req_str(t, &ctx, "source_url", "fmt_edition.param.source_url")?;
        let retrieved_s = req_str(t, &ctx, "retrieved", "fmt_edition.param.retrieved")?;
        let retrieved = parse_civil_date(&retrieved_s, "fmt_edition.param.retrieved")?;
        let status_s = t
            .get("status")
            .and_then(TomlValue::as_str)
            .unwrap_or("active");
        let status = ParameterStatus::parse(status_s)?;
        let value_kind = req_str(t, &ctx, "value_kind", "fmt_edition.param.value_kind")?;
        let value = match value_kind.as_str() {
            "rational" => {
                let num = req_i128(t, &ctx, "num", "fmt_edition.param.num")?;
                let den = req_i128(t, &ctx, "den", "fmt_edition.param.den")?;
                if den <= 0 {
                    return Err(LawRefusal::FormatError {
                        rule: "fmt_edition.param.den",
                        detail: format!("{ctx}.den must be > 0, got {den}"),
                    });
                }
                ExactParamValue::Rational(ExactRational::new(num, den)?)
            }
            "money" => {
                let minor = req_i128(t, &ctx, "minor", "fmt_edition.param.minor")?;
                let ccy = req_str(t, &ctx, "currency", "fmt_edition.param.currency")?;
                let fa_unit = parse_fa_currency(&ccy)?;
                ExactParamValue::Money(Money::from_minor(fa_unit, minor))
            }
            "integer" => {
                let v = req_i128(t, &ctx, "value", "fmt_edition.param.value")?;
                ExactParamValue::Integer(v)
            }
            "qty" => {
                let mantissa = req_i128(t, &ctx, "mantissa", "fmt_edition.param.mantissa")?;
                let scale_i = req_i128(t, &ctx, "scale", "fmt_edition.param.scale")?;
                let scale = u8::try_from(scale_i).map_err(|_| LawRefusal::FormatError {
                    rule: "fmt_edition.param.scale",
                    detail: format!("{ctx}.scale {scale_i} out of u8 range"),
                })?;
                let u_code = req_str(t, &ctx, "qty_unit", "fmt_edition.param.qty_unit")?;
                let u_ver_i = req_i128(
                    t,
                    &ctx,
                    "qty_unit_version",
                    "fmt_edition.param.qty_unit_version",
                )?;
                let u_ver = u16::try_from(u_ver_i).map_err(|_| LawRefusal::FormatError {
                    rule: "fmt_edition.param.qty_unit_version",
                    detail: format!("{ctx}.qty_unit_version {u_ver_i} out of u16 range"),
                })?;
                let uref = UnitRef::new(&u_code, u_ver)?;
                ExactParamValue::Qty(ExactQty::new(mantissa, scale, uref)?)
            }
            other => {
                return Err(LawRefusal::FormatError {
                    rule: "fmt_edition.param.value_kind",
                    detail: format!("unknown parameter value_kind '{other}'"),
                });
            }
        };
        params.insert(ExactParameter {
            name,
            value,
            unit,
            provision,
            effective,
            source_url,
            retrieved,
            status,
        })?;
    }
    Ok(params)
}

fn parse_kats(root: &BTreeMap<String, TomlValue>) -> Result<Vec<KatRef>, LawRefusal> {
    let Some(val) = root.get("kats") else {
        return Ok(Vec::new());
    };
    let arr = val.as_array().ok_or_else(|| LawRefusal::FormatError {
        rule: "fmt_edition.kats",
        detail: "[[kats]] must be an array".to_owned(),
    })?;
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("kats[{idx}]");
        let t = item.as_table().ok_or_else(|| LawRefusal::FormatError {
            rule: "fmt_edition.kats.entry",
            detail: format!("{ctx} must be a table"),
        })?;
        let kat_id = req_str(t, &ctx, "kat_id", "fmt_edition.kats.kat_id")?;
        let description = req_str(t, &ctx, "description", "fmt_edition.kats.description")?;
        let dig_s = req_str(
            t,
            &ctx,
            "expected_digest",
            "fmt_edition.kats.expected_digest",
        )?;
        let expected_digest = Digest32::from_hex(&dig_s).map_err(|e| LawRefusal::FormatError {
            rule: "fmt_edition.kats.expected_digest",
            detail: format!("{ctx}.expected_digest invalid BLAKE3 hex '{dig_s}': {e}"),
        })?;
        let expected_minor_units = req_i128(
            t,
            &ctx,
            "expected_minor_units",
            "fmt_edition.kats.expected_minor_units",
        )?;
        let currency = req_str(t, &ctx, "currency", "fmt_edition.kats.currency")?;
        let _ = parse_fa_currency(&currency)?;
        out.push(KatRef {
            kat_id,
            description,
            expected_digest,
            expected_minor_units,
            currency,
        });
    }
    Ok(out)
}

fn parse_clock_semantics(
    root: &BTreeMap<String, TomlValue>,
) -> Result<Option<ClockSemanticsSpec>, LawRefusal> {
    let Some(val) = root.get("clock") else {
        return Ok(None);
    };
    let t = val.as_table().ok_or_else(|| LawRefusal::FormatError {
        rule: "fmt_edition.clock",
        detail: "[clock] must be a table".to_owned(),
    })?;
    let start_event = req_str(t, "clock", "start_event", "fmt_edition.clock.start_event")?;
    Ok(Some(ClockSemanticsSpec {
        reading: t
            .get("reading")
            .and_then(TomlValue::as_str)
            .map(str::to_owned),
        day_count: t
            .get("day_count")
            .and_then(TomlValue::as_str)
            .map(str::to_owned),
        start_event,
        cutoff_comparator: t
            .get("cutoff_comparator")
            .and_then(TomlValue::as_str)
            .map(str::to_owned),
        continuity_rule: t
            .get("continuity_rule")
            .and_then(TomlValue::as_str)
            .map(str::to_owned),
    }))
}

fn parse_threshold_binding(
    root: &BTreeMap<String, TomlValue>,
) -> Result<Option<ThresholdBinding>, LawRefusal> {
    let Some(val) = root.get("threshold") else {
        return Ok(None);
    };
    let t = val.as_table().ok_or_else(|| LawRefusal::FormatError {
        rule: "fmt_edition.threshold",
        detail: "[threshold] must be a table".to_owned(),
    })?;
    Ok(Some(ThresholdBinding {
        measurand: req_str(
            t,
            "threshold",
            "measurand",
            "fmt_edition.threshold.measurand",
        )?,
        measurement_location: req_str(
            t,
            "threshold",
            "measurement_location",
            "fmt_edition.threshold.location",
        )?,
    }))
}

fn rounding_rule_str(rule: RoundingRule) -> &'static str {
    match rule {
        RoundingRule::HalfUp => "HalfUp",
        RoundingRule::HalfDown => "HalfDown",
        RoundingRule::HalfEven => "HalfEven",
        RoundingRule::HalfAwayFromZero => "HalfAwayFromZero",
        RoundingRule::HalfTowardZero => "HalfTowardZero",
        RoundingRule::Ceiling => "Ceiling",
        RoundingRule::Floor => "Floor",
        RoundingRule::TowardZero => "TowardZero",
        RoundingRule::AwayFromZero => "AwayFromZero",
    }
}

fn parse_rounding_rule(raw: &str) -> Result<RoundingRule, LawRefusal> {
    match raw.trim() {
        "HalfUp" => Ok(RoundingRule::HalfUp),
        "HalfDown" => Ok(RoundingRule::HalfDown),
        "HalfEven" => Ok(RoundingRule::HalfEven),
        "HalfAwayFromZero" => Ok(RoundingRule::HalfAwayFromZero),
        "HalfTowardZero" => Ok(RoundingRule::HalfTowardZero),
        "Ceiling" => Ok(RoundingRule::Ceiling),
        "Floor" => Ok(RoundingRule::Floor),
        "TowardZero" => Ok(RoundingRule::TowardZero),
        "AwayFromZero" => Ok(RoundingRule::AwayFromZero),
        other => Err(LawRefusal::FormatError {
            rule: "fmt_edition.rounding_rule",
            detail: format!("unknown RoundingRule '{other}'"),
        }),
    }
}

fn parse_fa_currency(code: &str) -> Result<FaUnitRef, LawRefusal> {
    match code.trim() {
        "USD" => Ok(FaUnitRef::usd()),
        "CAD" => Ok(FaUnitRef::cad()),
        "EUR" => Ok(FaUnitRef::eur()),
        other => Err(LawRefusal::FormatError {
            rule: "fmt_edition.currency",
            detail: format!("unsupported currency '{other}' in FMT-EDITION-1"),
        }),
    }
}

pub(crate) fn coverage_gap_code(gap: &CoverageGap) -> String {
    match gap {
        CoverageGap::EditionUnverified => "EditionUnverified".to_owned(),
        CoverageGap::EditionMissing => "EditionMissing".to_owned(),
        CoverageGap::EditionStale => "EditionStale".to_owned(),
        CoverageGap::SourceUnread => "SourceUnread".to_owned(),
        CoverageGap::ClockSemanticsUnread => "ClockSemanticsUnread".to_owned(),
        CoverageGap::ParameterMissing { name } => format!("ParameterMissing:{name}"),
        CoverageGap::JurisdictionUnsupported => "JurisdictionUnsupported".to_owned(),
        CoverageGap::RowMissing {
            jurisdiction,
            topic,
            aspect,
        } => format!("RowMissing:{jurisdiction}:{topic}:{aspect}"),
        CoverageGap::ReservedActRequired { act_id } => format!("ReservedActRequired:{act_id}"),
        CoverageGap::WorldNotAdmitted { .. } => "WorldNotAdmitted".to_owned(),
    }
}

pub(crate) fn parse_coverage_gap(raw: &str) -> Result<CoverageGap, LawRefusal> {
    match raw.trim() {
        "EditionUnverified" => Ok(CoverageGap::EditionUnverified),
        "EditionMissing" => Ok(CoverageGap::EditionMissing),
        "EditionStale" => Ok(CoverageGap::EditionStale),
        "SourceUnread" => Ok(CoverageGap::SourceUnread),
        "ClockSemanticsUnread" => Ok(CoverageGap::ClockSemanticsUnread),
        "JurisdictionUnsupported" => Ok(CoverageGap::JurisdictionUnsupported),
        other => {
            if let Some(name) = other.strip_prefix("ParameterMissing:")
                && !name.is_empty()
            {
                return Ok(CoverageGap::ParameterMissing {
                    name: name.to_owned(),
                });
            }
            if let Some(rest) = other.strip_prefix("RowMissing:") {
                let parts: Vec<&str> = rest.splitn(3, ':').collect();
                if parts.len() == 3 && parts.iter().all(|p| !p.is_empty()) {
                    return Ok(CoverageGap::RowMissing {
                        jurisdiction: parts[0].to_owned(),
                        topic: parts[1].to_owned(),
                        aspect: parts[2].to_owned(),
                    });
                }
            }
            if let Some(act_id) = other.strip_prefix("ReservedActRequired:")
                && !act_id.is_empty()
            {
                return Ok(CoverageGap::ReservedActRequired {
                    act_id: act_id.to_owned(),
                });
            }
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.aspect.reason",
                detail: format!("unknown CoverageGap reason '{other}'"),
            })
        }
    }
}

// ============================================================================
// Unit Tests (`unit:fdcare-law::edition`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::ids::WorldInstance;

    fn d(y: i16, m: u8, day: u8) -> CivilDate {
        CivilDate::new(y, m, day).expect("valid date")
    }

    fn sim_world() -> WorldRef {
        WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-SIM-LAW-01").unwrap())
    }

    fn shadow_world() -> WorldRef {
        WorldRef::new(
            WorldKind::Shadow,
            WorldInstance::mint("W-SHD-LAW-01").unwrap(),
        )
    }

    fn replay_world() -> WorldRef {
        WorldRef::new(
            WorldKind::Replay,
            WorldInstance::mint("W-REP-LAW-01").unwrap(),
        )
    }

    fn sample_edition(id: &str, from: CivilDate, to: Option<CivilDate>) -> Edition {
        let mut params = ExactParameters::new();
        params
            .insert(ExactParameter {
                name: "max_retention_rate".to_owned(),
                value: ExactParamValue::Rational(ExactRational::new(1, 10).unwrap()),
                unit: "ratio".to_owned(),
                provision: "Tex. Fin. Code §154.252".to_owned(),
                effective: CivilInterval::new(from, to).unwrap(),
                source_url: "https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm".to_owned(),
                retrieved: d(2026, 11, 30),
                status: ParameterStatus::Active,
            })
            .unwrap();
        let mut rounding_sites = BTreeMap::new();
        rounding_sites.insert("retention_cap".to_owned(), RoundingRule::HalfEven);
        let mut aspects = BTreeMap::new();
        aspects.insert(
            "deposit_retention".to_owned(),
            RuleAspect::Computable {
                kernel: KernelId::parse("kernel-law-preneed-tx").unwrap(),
                inputs: InputGrain::Contract,
            },
        );
        aspects.insert(
            "trust_withdrawal".to_owned(),
            RuleAspect::Reserved {
                reference: ReservedActRef::parse("TrustWithdrawal").unwrap(),
            },
        );
        aspects.insert(
            "tac_implementing_rules".to_owned(),
            RuleAspect::Indeterminate {
                reason: CoverageGap::SourceUnread,
            },
        );
        Edition {
            id: EditionId::mint(id).unwrap(),
            jurisdiction: Jurisdiction::parse("US-TX").unwrap(),
            topic: LawTopic::parse("preneed").unwrap(),
            effective: CivilInterval::new(from, to).unwrap(),
            verified_to: d(2026, 12, 31),
            sources: NonEmpty::singleton(SourceCitation {
                citation: "Tex. Fin. Code ch. 154".to_owned(),
                section: "Secs. 154.155, 154.251-154.254".to_owned(),
                anchor: "E249".to_owned(),
                source_url: "https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm".to_owned(),
                source_hash: Digest32::from_hex(
                    "cf7e28fd56222f5f02e4b3eec9d597ef05476c7680cf14aaaefc8d414e2875bf",
                )
                .unwrap(),
                fetched: d(2026, 11, 30),
            }),
            verification: VerificationState::Synthetic,
            status: EditionStatus::InForce,
            supersedes: None,
            kernel: Some(KernelId::parse("kernel-law-preneed-tx").unwrap()),
            aggregation: AggregationGrain::PerContract,
            rounding_sites,
            aspects,
            params,
            kats: vec![KatRef {
                kat_id: "KAT-DC-08".to_owned(),
                description: "TX 10,000 lump sum year-3 cancel refund 9,300".to_owned(),
                expected_digest: Digest32::blake3(b"kat-dc-08-sample"),
                expected_minor_units: 930_000,
                currency: "USD".to_owned(),
            }],
            clock: None,
            threshold: None,
        }
    }

    #[test]
    fn distinct_review_refuses_curator_eq_verifier_and_accepts_distinct_humans() {
        let same = DistinctReview::new(
            HumanId::mint(7),
            HumanId::mint(7),
            VerifierBasis::Counsel,
            CoiDeclarationRef::parse("COI-2026-01").unwrap(),
            Digest32::blake3(b"tx-fi-154"),
            DcInstant::from_micros(1_800_000_000_000_000),
        )
        .expect_err("curator == verifier must refuse 318");
        assert_eq!(same.code(), 318);
        assert_eq!(same.exit_code(), 7);

        let ok = DistinctReview::new(
            HumanId::mint(7),
            HumanId::mint(8),
            VerifierBasis::Licensee(Jurisdiction::parse("US-TX").unwrap()),
            CoiDeclarationRef::parse("COI-2026-01").unwrap(),
            Digest32::blake3(b"tx-fi-154"),
            DcInstant::from_micros(1_800_000_000_000_000),
        )
        .expect("distinct curator != verifier succeeds");
        assert_eq!(ok.curator(), HumanId::mint(7));
        assert_eq!(ok.verifier(), HumanId::mint(8));
        let verified = VerificationState::Verified(ok);
        assert!(verified.is_verified());
        assert_eq!(verified.label(), "Verified");
    }

    #[test]
    fn synthetic_edition_admitted_in_sim_and_indeterminate_outside_sim() {
        let ed = sample_edition("US-TX-PRENEED-2026-SYNTH", d(2026, 1, 1), None);
        let mut sink = VecLawTraceSink::new();

        // Sim admits Synthetic with explicit Synthetic label.
        let sim_adm = ed.check_world_admission(&sim_world(), &mut sink).unwrap();
        assert_eq!(
            sim_adm,
            WorldAdmission::Admitted {
                verification_label: "Synthetic"
            }
        );

        // Shadow and Replay render Indeterminate with verifier-route fix text.
        for non_sim in [shadow_world(), replay_world()] {
            let adm = ed.check_world_admission(&non_sim, &mut sink).unwrap();
            match adm {
                WorldAdmission::Indeterminate { reason, fix } => {
                    assert!(matches!(
                        reason,
                        CoverageGap::WorldNotAdmitted {
                            verification_label: "Synthetic",
                            ..
                        }
                    ));
                    assert!(fix.contains(VERIFIER_ROUTE_FIX_TEXT));
                }
                WorldAdmission::Admitted { .. } => {
                    panic!("Synthetic must never be admitted in {:?}", non_sim.kind())
                }
            }
        }

        // Real is always closed (325).
        let real = WorldRef::new(WorldKind::Real, WorldInstance::mint("W-REAL-01").unwrap());
        let err = ed
            .check_world_admission(&real, &mut sink)
            .expect_err("Real world must refuse 325");
        assert_eq!(err.code(), 325);
        assert_eq!(err.exit_code(), 7);
    }

    #[test]
    fn date_outside_verified_interval_refuses_114_exit_6_and_overlapping_periods_refuse_116() {
        let ed1 = sample_edition("US-TX-PRENEED-2026-A", d(2026, 1, 1), Some(d(2026, 6, 30)));
        let ed_overlap = sample_edition("US-TX-PRENEED-2026-B", d(2026, 6, 15), None);

        // Overlapping effective periods for one topic refuse 116.
        let conflict = EditionSet::from_editions(vec![ed1.clone(), ed_overlap])
            .expect_err("overlapping effective periods must refuse 116");
        assert_eq!(conflict.code(), 116);
        assert_eq!(conflict.exit_code(), 3);

        // Non-overlapping editions succeed.
        let mut ed2 = sample_edition("US-TX-PRENEED-2026-C", d(2026, 7, 1), Some(d(2026, 12, 31)));
        ed2.verified_to = d(2026, 10, 31);
        let set = EditionSet::from_editions(vec![ed1, ed2]).unwrap();
        let tx = Jurisdiction::parse("US-TX").unwrap();
        let topic = LawTopic::parse("preneed").unwrap();

        // Inside verified interval succeeds.
        assert_eq!(
            set.resolve(&tx, &topic, d(2026, 8, 1)).unwrap().id.as_str(),
            "US-TX-PRENEED-2026-C"
        );
        // Before effective start -> 114 (exit 6).
        let before = set
            .resolve(&tx, &topic, d(2025, 12, 31))
            .expect_err("before effective interval must refuse 114");
        assert_eq!(before.code(), 114);
        assert_eq!(before.exit_code(), 6);

        // Past verified_to (even within effective) -> 114 (exit 6).
        let past_ver = set
            .resolve(&tx, &topic, d(2026, 11, 15))
            .expect_err("past verified_to must refuse 114");
        assert_eq!(past_ver.code(), 114);
        assert_eq!(past_ver.exit_code(), 6);

        // Dated constant outside its active interval (R3-D08 FTC $51,744 superseded vs $53,088 active).
        let mut params = ExactParameters::new();
        params
            .insert(ExactParameter {
                name: "funeral_rule_civil_penalty_max".to_owned(),
                value: ExactParamValue::Money(Money::from_minor(FaUnitRef::usd(), 5_174_400)),
                unit: "USD".to_owned(),
                provision: "16 CFR 1.98 (2024)".to_owned(),
                effective: CivilInterval::new(d(2024, 1, 17), Some(d(2025, 1, 16))).unwrap(),
                source_url: "https://www.ftc.gov/".to_owned(),
                retrieved: d(2026, 11, 30),
                status: ParameterStatus::Superseded,
            })
            .unwrap();
        params
            .insert(ExactParameter {
                name: "funeral_rule_civil_penalty_max".to_owned(),
                value: ExactParamValue::Money(Money::from_minor(FaUnitRef::usd(), 5_308_800)),
                unit: "USD".to_owned(),
                provision: "16 CFR 1.98 (2025 adjustment; unchanged 2026)".to_owned(),
                effective: CivilInterval::open_from(d(2025, 1, 17)),
                source_url: "https://www.govinfo.gov/content/pkg/FR-2026-09-15/html/2026-18853.htm"
                    .to_owned(),
                retrieved: d(2026, 11, 30),
                status: ParameterStatus::Active,
            })
            .unwrap();
        assert_eq!(
            params
                .lookup_at(
                    "US-FED-FTC",
                    "funeral_rule_civil_penalty_max",
                    d(2026, 6, 1)
                )
                .unwrap()
                .value
                .as_money()
                .unwrap()
                .mantissa(),
            5_308_800
        );
        let stale_param = params
            .lookup_at(
                "US-FED-FTC",
                "funeral_rule_civil_penalty_max",
                d(2024, 6, 1),
            )
            .expect_err("2024 date hitting only superseded row must refuse 114");
        assert_eq!(stale_param.code(), 114);
        assert_eq!(stale_param.exit_code(), 6);
    }

    #[test]
    fn fmt_edition_1_roundtrip_golden_digest_sensitivity_and_n_minus_1_reader() {
        let ed = sample_edition("US-TX-PRENEED-2026-SYNTH", d(2026, 1, 1), None);
        let encoded_1 = encode_fmt_edition_1(&ed).unwrap();
        let decoded = decode_fmt_edition_1(&encoded_1).unwrap();
        assert_eq!(decoded, ed);

        // Byte-identical re-encode round-trip.
        let encoded_2 = encode_fmt_edition_1(&decoded).unwrap();
        assert_eq!(encoded_1, encoded_2);

        // Changing ANY parameter changes canonical digest.
        let mut modified = ed.clone();
        let mut p2 = ExactParameters::new();
        p2.insert(ExactParameter {
            name: "max_retention_rate".to_owned(),
            value: ExactParamValue::Rational(ExactRational::new(1, 9).unwrap()),
            unit: "ratio".to_owned(),
            provision: "Tex. Fin. Code §154.252".to_owned(),
            effective: CivilInterval::open_from(d(2026, 1, 1)),
            source_url: "https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm".to_owned(),
            retrieved: d(2026, 11, 30),
            status: ParameterStatus::Active,
        })
        .unwrap();
        modified.params = p2;
        assert_ne!(
            edition_canonical_digest(&ed).unwrap(),
            edition_canonical_digest(&modified).unwrap()
        );

        // Verified edition with DistinctReview also round-trips byte-identically.
        let mut ver_ed = ed.clone();
        let review = DistinctReview::new(
            HumanId::mint(101),
            HumanId::mint(202),
            VerifierBasis::Counsel,
            CoiDeclarationRef::parse("COI-TX-01").unwrap(),
            Digest32::blake3(b"fi-154-text"),
            DcInstant::from_micros(1_790_000_000_000_000),
        )
        .unwrap();
        ver_ed.verification = VerificationState::Verified(review);
        let ver_enc = encode_fmt_edition_1(&ver_ed).unwrap();
        let ver_dec = decode_fmt_edition_1(&ver_enc).unwrap();
        assert_eq!(ver_dec, ver_ed);
        assert_eq!(encode_fmt_edition_1(&ver_dec).unwrap(), ver_enc);

        // N-1 (FMT-EDITION-0 / fdcare.edition/0) legacy document decodes cleanly and upgrades to N.
        let n_minus_1_body = r#"id = "US-TX-PRENEED-2025-V0"
jurisdiction = "US-TX"
topic = "preneed"
effective_from = "2025-01-01"
verified_to = "2025-12-31"
verification = "Synthetic"
status = "InForce"
aggregation = "PerContract"
kernel = "kernel-law-preneed-tx"

[meta]
edit = "generated"
format = "FMT-EDITION-0"
owner = "§24.4"
schema = "fdcare.edition/0"

[[sources]]
anchor = "E249"
citation = "Tex. Fin. Code ch. 154"
fetched = "2025-11-30"
section = "Secs. 154.251-154.254"
source_hash = "cf7e28fd56222f5f02e4b3eec9d597ef05476c7680cf14aaaefc8d414e2875bf"
source_url = "https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm"
"#;
        let v0_doc = parse_toml(n_minus_1_body).unwrap();
        let v0_digest = canonical_digest(&v0_doc).to_hex();
        let n_minus_1_with_digest = n_minus_1_body.replace(
            "schema = \"fdcare.edition/0\"\n",
            &format!("digest = \"{v0_digest}\"\nschema = \"fdcare.edition/0\"\n"),
        );
        let upgraded = decode_fmt_edition_1(&n_minus_1_with_digest).unwrap();
        assert_eq!(upgraded.id.as_str(), "US-TX-PRENEED-2025-V0");
        assert_eq!(upgraded.effective.from(), d(2025, 1, 1));
        assert_eq!(upgraded.status, EditionStatus::InForce);
        assert_eq!(
            upgraded.rounding_rule_for("retention_cap").unwrap(),
            RoundingRule::HalfEven
        );
        let re_encoded_v1 = encode_fmt_edition_1(&upgraded).unwrap();
        assert!(re_encoded_v1.contains("FMT-EDITION-1"));
        assert_eq!(decode_fmt_edition_1(&re_encoded_v1).unwrap(), upgraded);
    }

    #[test]
    fn fmt_edition_1_planted_negatives_for_every_format_rule() {
        let ed = sample_edition("US-TX-PRENEED-2026-SYNTH", d(2026, 1, 1), None);
        let valid = encode_fmt_edition_1(&ed).unwrap();

        let restamp = |mutated: &str| -> String {
            let doc = parse_toml(mutated).expect("planted mutant still valid TOML");
            let new_dig = canonical_digest(&doc).to_hex();
            let mut out = String::new();
            for line in mutated.lines() {
                if line.starts_with("digest = ") {
                    out.push_str(&format!("digest = \"{new_dig}\"\n"));
                } else {
                    out.push_str(line);
                    out.push('\n');
                }
            }
            out
        };

        // 1. Tampered digest (without restamping) -> fmt_edition.digest.mismatch.
        let tampered = valid.replace("max_retention_rate", "max_retention_rate_tampered");
        assert!(matches!(
            decode_fmt_edition_1(&tampered),
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.digest.mismatch",
                ..
            })
        ));

        // 2. Float literal anywhere in TOML -> fmt_edition.no_float.
        let with_float = restamp(&valid.replace("num = 1", "num = 0.10"));
        assert!(matches!(
            decode_fmt_edition_1(&with_float),
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.no_float",
                ..
            })
        ));

        // 3. Unknown schema version (N+1) -> fmt_edition.meta.version.
        let bad_schema = restamp(&valid.replace("fdcare.edition/1", "fdcare.edition/2"));
        assert!(matches!(
            decode_fmt_edition_1(&bad_schema),
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.meta.version",
                ..
            })
        ));

        // 4. Bare jurisdiction "US" (not country-prefixed) -> fmt_edition.jurisdiction.
        let bare_jur = restamp(&valid.replace("jurisdiction = \"US-TX\"", "jurisdiction = \"US\""));
        assert!(matches!(
            decode_fmt_edition_1(&bare_jur),
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.jurisdiction",
                ..
            })
        ));

        // 5. Inverted effective interval (to < from) -> fmt_edition.effective.inverted.
        let inverted_eff = restamp(&valid.replace(
            "[effective]\nfrom = \"2026-01-01\"",
            "[effective]\nfrom = \"2026-06-01\"\nto = \"2026-01-01\"",
        ));
        assert!(matches!(
            decode_fmt_edition_1(&inverted_eff),
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.effective.inverted",
                ..
            })
        ));

        // 6. Verified without [review] -> fmt_edition.review.missing.
        let no_review = restamp(&valid.replace(
            "verification = \"Synthetic\"",
            "verification = \"Verified\"",
        ));
        assert!(matches!(
            decode_fmt_edition_1(&no_review),
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.review.missing",
                ..
            })
        ));

        // 7. Verified with curator == verifier in [review] -> 318 DistinctReviewViolation.
        let self_review = restamp(&format!(
            "{}\n[review]\nbasis = \"Counsel\"\ncoi = \"COI-1\"\ncurator = 42\nread_digest = \"cf7e28fd56222f5f02e4b3eec9d597ef05476c7680cf14aaaefc8d414e2875bf\"\nverified_at_us = 1000\nverifier = 42\n",
            valid.replace(
                "verification = \"Synthetic\"",
                "verification = \"Verified\""
            )
        ));
        let err_sod = decode_fmt_edition_1(&self_review).expect_err("self-review must refuse 318");
        assert_eq!(err_sod.code(), 318);
        assert_eq!(err_sod.exit_code(), 7);

        // 8. Zero denominator in rational parameter -> fmt_edition.param.den.
        let zero_den = restamp(&valid.replace("den = 10", "den = 0"));
        assert!(matches!(
            decode_fmt_edition_1(&zero_den),
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.param.den",
                ..
            })
        ));

        // 9. Empty [[sources]] -> fmt_edition.sources.missing.
        let no_sources_doc = {
            let mut d = parse_toml(&valid).unwrap();
            d.root.remove("sources");
            let dig = canonical_digest(&d).to_hex();
            if let Some(TomlValue::Table(m)) = d.root.get_mut("meta") {
                m.insert("digest".to_owned(), TomlValue::Str(dig));
            }
            render_canonical_doc_with_digest(&d)
        };
        assert!(matches!(
            decode_fmt_edition_1(&no_sources_doc),
            Err(LawRefusal::FormatError {
                rule: "fmt_edition.sources.missing",
                ..
            })
        ));

        // 10. Overlapping active periods for same parameter name -> 116 RuleConflictUnresolved.
        let dup_param = restamp(&format!(
            "{valid}\n[[params]]\nden = 10\neffective_from = \"2026-06-01\"\nname = \"max_retention_rate\"\nnum = 1\nprovision = \"Tex. Fin. Code §154.252\"\nretrieved = \"2026-11-30\"\nsource_url = \"https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm\"\nstatus = \"active\"\nunit = \"ratio\"\nvalue_kind = \"rational\"\n"
        ));
        let err_ov = decode_fmt_edition_1(&dup_param)
            .expect_err("overlapping active parameter periods must refuse 116");
        assert_eq!(err_ov.code(), 116);
    }
}
