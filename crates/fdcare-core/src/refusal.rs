//! Typed refusal protocol, exit sub-families, recovery classes, and authoritative registry
//! catalog (plan §11.3–§11.5, App. H.3, App. I, ADR-GUARD-01, ADR-GUARD-02, ADR-GUARD-05,
//! ADJ-14, X6; BD-028).
//!
//! # Layer law (S0)
//!
//! `fdcare-core` is std-only, has zero Cargo dependencies, forbids `unsafe`, and compiles on
//! both `nightly-2026-08-31` (`FD-RUST-00`) and stable `1.100`.
//!
//! # Hard invariants enforced here
//!
//! - **Single source of truth:** Every live [`Refusal`] is minted by [`RefusalCatalog::raise`]
//!   from `registries/refusals.toml`, `registries/refusal_families.toml`, and
//!   `registries/verbs.toml`. Raisers supply contextual [`RaiseContext`] only; they can **never**
//!   construct a [`Refusal`] literal or set its [`Recovery`], [`ExitCode`], or family
//!   (`ADR-GUARD-05`).
//! - **One sub-family and one exit per code (`ADR-GUARD-02`, `ADJ-14`):** Exit codes live
//!   strictly on `registries/refusal_families.toml` in `2..=9` (never `0` or `1`); a refusal
//!   row carrying an `exit` field is rejected.
//! - **Actionable fix & X6 milestone gating:** Every row carries a non-empty `fix_hint` (bare
//!   `"none"` fails). Every `fix_cmd` parses into a typed [`CommandTemplate`] (never prose,
//!   never a shell string) and is nulled on live M0 refusals if its verb is above the active
//!   milestone, with the milestone noted in `fix_hint`.
//! - **Recovery discipline:** `Terminal` refusals never offer a rule-changing command;
//!   unknown-effect codes (exit `9`) offer [`RecoveryClass::Reconcile`] only.
//! - **Tombstones & stage pairs:** Retired codes (`181`, `263`, `264`, `702`) are never
//!   redefined as live rows and always name their `superseded_by` replacement. Stage pairs
//!   (`128`/`332` and `262`/`700`) are mutual. Codes `501..=509` have a single `§33.8`
//!   definition.
//!
//! # Compile-fail encapsulation proofs (`ADR-GUARD-05`)
//!
//! Raisers cannot mutate `recovery` directly (`E0616`):
//!
//! ```compile_fail,E0616
//! use fdcare_core::refusal::{
//!     Locator, RaiseContext, RecoveryClass, RefusalBasis, RefusalCatalog, RefusalCode,
//! };
//!
//! let cat = RefusalCatalog::embedded_m0();
//! let mut r = cat
//!     .raise(
//!         RefusalCode::new(340).unwrap(),
//!         RaiseContext::new(
//!             "agent attempted reserved act",
//!             Locator::resource("case", "CASE-1"),
//!             RefusalBasis::LicensedAct { class: "ReservedHumanAct".into() },
//!         ),
//!     )
//!     .unwrap();
//! r.recovery = r.recovery.clone();
//! ```
//!
//! Raisers cannot construct `Refusal` via struct literal (`E0451`):
//!
//! ```compile_fail,E0451
//! use fdcare_core::refusal::{
//!     DocAnchor, ExitCode, Locator, Refusal, RefusalBasis, RefusalCode, RegistryRef,
//! };
//!
//! let _ = Refusal {
//!     code: RefusalCode::new(340).unwrap(),
//!     name: "ReservedActByAgent".into(),
//!     family: "AUTH-SAFE".into(),
//!     exit: ExitCode::new(7).unwrap(),
//!     what: "forged".into(),
//!     where_: Locator::resource("case", "CASE-1"),
//!     why: RegistryRef::refusal_row("FDCARE-REF-340", "§27.17"),
//!     basis: RefusalBasis::EthicalPolicy,
//!     fix_cmd: None,
//!     fix_hint: "forged".into(),
//!     alternatives: Vec::new(),
//!     docs: DocAnchor::new("§27.17", "refusals/FDCARE-REF-340"),
//!     recovery: unreachable!(),
//! };
//! ```
//!
//! Raisers cannot call any `set_recovery` method (`E0599`):
//!
//! ```compile_fail,E0599
//! use fdcare_core::refusal::{
//!     Locator, RaiseContext, RecoveryClass, RefusalBasis, RefusalCatalog, RefusalCode,
//! };
//!
//! let cat = RefusalCatalog::embedded_m0();
//! let mut r = cat
//!     .raise(
//!         RefusalCode::new(340).unwrap(),
//!         RaiseContext::new(
//!             "agent attempted reserved act",
//!             Locator::resource("case", "CASE-1"),
//!             RefusalBasis::LicensedAct { class: "ReservedHumanAct".into() },
//!         ),
//!     )
//!     .unwrap();
//! r.set_recovery(RecoveryClass::ReviseRequest);
//! ```
//!
//! Raisers cannot construct `Recovery` directly (`E0451`):
//!
//! ```compile_fail,E0451
//! use fdcare_core::refusal::{Recovery, RecoveryClass};
//!
//! let _ = Recovery {
//!     class: RecoveryClass::ReviseRequest,
//!     retryable: true,
//!     preconditions: Vec::new(),
//! };
//! ```
//!
//! Positive control — raising through `RefusalCatalog::embedded_m0()` compiles and derives
//! `exit` and `recovery` strictly from the registry:
//!
//! ```
//! use fdcare_core::refusal::{
//!     Locator, RaiseContext, RecoveryClass, RefusalBasis, RefusalCatalog, RefusalCode,
//! };
//!
//! let cat = RefusalCatalog::embedded_m0();
//! let r = cat
//!     .raise(
//!         RefusalCode::new(340).unwrap(),
//!         RaiseContext::new(
//!             "agent attempted reserved act",
//!             Locator::resource("case", "CASE-1"),
//!             RefusalBasis::LicensedAct { class: "ReservedHumanAct".into() },
//!         ),
//!     )
//!     .expect("active code 340 raises");
//! assert_eq!(r.code().as_u16(), 340);
//! assert_eq!(r.exit().as_u8(), 7);
//! assert_eq!(r.family(), "AUTH-SAFE");
//! assert!(matches!(r.recovery().class(), RecoveryClass::RequestHumanAct { .. }));
//! ```

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::sync::OnceLock;

use crate::ids::Digest32;
use crate::registry::{
    Milestone, RefusalFamilyRow, RowStatus, TomlDocument, TomlValue, VerbSeedRow, canonical_digest,
    load_refusal_families, load_verbs, parse_toml,
};
use crate::time::Duration;

/// Embedded authoritative `registries/refusals.toml`.
pub const PINNED_REFUSALS_TOML: &str = include_str!("../../../registries/refusals.toml");

/// Embedded authoritative `registries/refusal_families.toml`.
pub const PINNED_REFUSAL_FAMILIES_TOML: &str =
    include_str!("../../../registries/refusal_families.toml");

/// Embedded authoritative `registries/verbs.toml`.
pub const PINNED_VERBS_TOML: &str = include_str!("../../../registries/verbs.toml");

/// Canonical retired/tombstoned refusal codes that may never be redefined as live rows (App. I.3).
pub const KNOWN_TOMBSTONED_CODES: &[u16] = &[181, 263, 264, 702];

/// Mutual stage-pair refusal codes that name each other across pipeline stages (App. I.3).
pub const STAGE_PAIRS: &[(u16, u16, &str)] = &[
    (
        128,
        332,
        "RightToControlObjectionOpen (§15.6 custody stage) <-> Active interlock at release (§27.17 auth stage)",
    ),
    (
        262,
        700,
        "UnobservedAttributeImputed (§32.7 data ingest) <-> UnknownAttributeNoNumber (§13.6 atlas query)",
    ),
];

/// Twelve constant-false §S12 no-claim flags emitted in every `FMT-ENV-1` envelope.
pub const NO_CLAIM_FLAG_NAMES: [&str; 12] = [
    "execution_authorized",
    "regulatory_compliance_claim",
    "identity_verification_claim",
    "custody_attestation_claim",
    "disposition_authorization_claim",
    "remains_release_claim",
    "trust_funding_claim",
    "care_fund_adequacy_claim",
    "consumer_disclosure_claim",
    "legal_requirement_statement",
    "inventory_saleability_claim",
    "financial_statement_claim",
];

/// Forbidden rule-changing verb/subcommand/flag tokens that a `Terminal` refusal may never offer
/// (`ADR-GUARD-05`, `GATE-REG-01`).
const RULE_CHANGING_TOKENS: &[&str] = &[
    "amend",
    "override",
    "bypass",
    "force",
    "disable",
    "unlock",
    "waive",
    "set-rule",
    "edit-registry",
    "approve",
    "mint",
    "sign",
    "grant-authority",
    "allow-real",
    "--force",
    "--bypass",
    "--override",
    "--skip-guard",
    "--no-verify",
    "--approve-protected",
];

/// Active M0 `xtask` maintenance commands permitted when referenced by a registry `fix_cmd`.
const M0_ACTIVE_XTASK_VERBS: &[&str] = &["stack drift"];

/// Maximum input byte length accepted by [`RefusalCode::parse_flexible`].
const MAX_CODE_INPUT_LEN: usize = 64;

// ============================================================================
// Core Typed Primitives (§11.4)
// ============================================================================

/// Numeric `FDCARE-REF-nnn` refusal identifier (`1..=9999`, formatted with at least 3 digits).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RefusalCode(u16);

/// Parse failure for [`RefusalCode`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RefusalCodeParseError {
    Empty,
    TooLong { len: usize, max: usize },
    ControlOrInvalidByte,
    InvalidFormat { input: String },
    OutOfRange { value: u32 },
}

impl fmt::Display for RefusalCodeParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("refusal code input is empty"),
            Self::TooLong { len, max } => {
                write!(f, "refusal code input length {len} exceeds maximum {max}")
            }
            Self::ControlOrInvalidByte => {
                f.write_str("refusal code input contains control or non-ASCII bytes")
            }
            Self::InvalidFormat { input } => write!(
                f,
                "invalid refusal code '{input}'; expected `nnn` or `FDCARE-REF-nnn`"
            ),
            Self::OutOfRange { value } => {
                write!(f, "refusal code {value} is outside valid range 1..=9999")
            }
        }
    }
}

impl Error for RefusalCodeParseError {}

impl RefusalCode {
    /// Construct a `RefusalCode` if `value` is in `1..=9999`.
    #[must_use]
    pub const fn new(value: u16) -> Option<Self> {
        if value >= 1 && value <= 9999 {
            Some(Self(value))
        } else {
            None
        }
    }

    /// Underlying numeric code.
    #[must_use]
    pub const fn as_u16(self) -> u16 {
        self.0
    }

    /// Canonical string form `FDCARE-REF-nnn`.
    #[must_use]
    pub fn canonical_id(self) -> String {
        format!("FDCARE-REF-{:03}", self.0)
    }

    /// Strictly parse canonical `"FDCARE-REF-nnn"` (3 or 4 ASCII digits, exact uppercase prefix).
    pub fn parse_canonical(raw: &str) -> Result<Self, RefusalCodeParseError> {
        if raw.is_empty() {
            return Err(RefusalCodeParseError::Empty);
        }
        if raw.len() > MAX_CODE_INPUT_LEN {
            return Err(RefusalCodeParseError::TooLong {
                len: raw.len(),
                max: MAX_CODE_INPUT_LEN,
            });
        }
        if raw.bytes().any(|b| !b.is_ascii() || b < 0x20 || b == 0x7F) {
            return Err(RefusalCodeParseError::ControlOrInvalidByte);
        }
        let Some(digits) = raw.strip_prefix("FDCARE-REF-") else {
            return Err(RefusalCodeParseError::InvalidFormat {
                input: raw.to_owned(),
            });
        };
        parse_digits_to_code(digits, raw, true)
    }

    /// Zero-panic flexible parser accepting `"340"`, `"FDCARE-REF-340"`, or case-insensitive
    /// `"fdcare-ref-340"` (trimmed of outer ASCII spaces/tabs).
    ///
    /// Rejects empty input, inputs longer than 64 bytes, control chars, non-ASCII chars,
    /// signs, internal whitespace, and numeric values outside `1..=9999`.
    pub fn parse_flexible(raw: &str) -> Result<Self, RefusalCodeParseError> {
        if raw.len() > MAX_CODE_INPUT_LEN {
            return Err(RefusalCodeParseError::TooLong {
                len: raw.len(),
                max: MAX_CODE_INPUT_LEN,
            });
        }
        if raw.bytes().any(|b| !b.is_ascii() || b < 0x20 || b == 0x7F) {
            return Err(RefusalCodeParseError::ControlOrInvalidByte);
        }
        let trimmed = raw.trim_matches(|c| c == ' ' || c == '\t');
        if trimmed.is_empty() {
            return Err(RefusalCodeParseError::Empty);
        }
        let upper = trimmed.to_ascii_uppercase();
        let digits = upper.strip_prefix("FDCARE-REF-").unwrap_or(&upper);
        parse_digits_to_code(digits, trimmed, false)
    }
}

fn parse_digits_to_code(
    digits: &str,
    original: &str,
    require_three_plus: bool,
) -> Result<RefusalCode, RefusalCodeParseError> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(RefusalCodeParseError::InvalidFormat {
            input: original.to_owned(),
        });
    }
    if require_three_plus && digits.len() < 3 {
        return Err(RefusalCodeParseError::InvalidFormat {
            input: original.to_owned(),
        });
    }
    if digits.len() > 5 {
        return Err(RefusalCodeParseError::OutOfRange { value: u32::MAX });
    }
    let mut acc: u32 = 0;
    for b in digits.bytes() {
        acc = acc.saturating_mul(10).saturating_add(u32::from(b - b'0'));
    }
    if !(1..=9999).contains(&acc) {
        return Err(RefusalCodeParseError::OutOfRange { value: acc });
    }
    Ok(RefusalCode(acc as u16))
}

impl fmt::Display for RefusalCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{:03}", self.0)
    }
}

/// Process exit code for a refusal sub-family: strictly `2..=9`, never `0` or `1` (§S10, §11.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ExitCode(u8);

impl ExitCode {
    /// Construct an `ExitCode` strictly in `2..=9`.
    #[must_use]
    pub const fn new(value: u8) -> Option<Self> {
        if value >= 2 && value <= 9 {
            Some(Self(value))
        } else {
            None
        }
    }

    /// Underlying `u8` (`2..=9`).
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self.0
    }

    /// Underlying `i32` for process exit status.
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        self.0 as i32
    }

    /// Normative §S10 / App. I.1 meaning of this exit class.
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self.0 {
            2 => "Usage, syntax, or unknown verb/flag/code (caller revises request)",
            3 => "Domain, epistemic, claim, unit, time, or statutory-law refusal",
            4 => "Degraded outcome, missing evidence, or held-prepared item",
            5 => "Transient I/O, dependency unavailability, or retryable budget/lease fault",
            6 => "Stale snapshot, anchor drift, or concurrent write conflict (refresh and retry)",
            7 => "Safety, policy, reserved-act, PII, or lane-boundary refusal",
            8 => "Integrity, verification, scope/allowlist, lift, or contract failure",
            9 => "Unknown external effect outcome (reconcile only; never blind-retry)",
            _ => "Invalid exit class",
        }
    }

    /// All eight valid refusal exit classes (`2..=9`).
    pub const ALL: [Self; 8] = [
        Self(2),
        Self(3),
        Self(4),
        Self(5),
        Self(6),
        Self(7),
        Self(8),
        Self(9),
    ];
}

impl fmt::Display for ExitCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Non-PII structural locator identifying where a refusal occurred (§11.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Locator {
    pub kind: String,
    pub id: String,
    pub field: Option<String>,
}

impl Locator {
    /// Locate a resource without a sub-field.
    #[must_use]
    pub fn resource(kind: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            id: id.into(),
            field: None,
        }
    }

    /// Locate a specific field on a resource.
    #[must_use]
    pub fn field(kind: impl Into<String>, id: impl Into<String>, field: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            id: id.into(),
            field: Some(field.into()),
        }
    }
}

/// Pointer to the authoritative registry row backing a refusal (§11.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RegistryRef {
    pub registry: String,
    pub row_id: String,
    pub section: Option<String>,
}

impl RegistryRef {
    /// Construct a reference into `registries/refusals.toml`.
    #[must_use]
    pub fn refusal_row(row_id: impl Into<String>, section: impl Into<String>) -> Self {
        Self {
            registry: "registries/refusals.toml".to_owned(),
            row_id: row_id.into(),
            section: Some(section.into()),
        }
    }

    /// Construct a general registry reference.
    #[must_use]
    pub fn new(
        registry: impl Into<String>,
        row_id: impl Into<String>,
        section: Option<String>,
    ) -> Self {
        Self {
            registry: registry.into(),
            row_id: row_id.into(),
            section,
        }
    }
}

/// Documentation anchor pointing to the owning plan section and topic (§11.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DocAnchor {
    pub section: String,
    pub topic: String,
}

impl DocAnchor {
    #[must_use]
    pub fn new(section: impl Into<String>, topic: impl Into<String>) -> Self {
        Self {
            section: section.into(),
            topic: topic.into(),
        }
    }
}

/// Typed evidence-kind reference for [`RecoveryClass::ProduceEvidence`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct EvidenceKindRef(pub String);

/// Typed reserved-act row identifier for [`RecoveryClass::RequestHumanAct`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ReservedActRowId(pub String);

/// Typed milestone identifier for [`RecoveryClass::CapabilityUnavailable`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct MilestoneId(pub String);

/// Typed reconciliation operation identifier for [`RecoveryClass::Reconcile`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct OperationId(pub String);

/// Declarative recovery precondition attached to [`Recovery`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Precondition(pub String);

/// Eight normative refusal basis kinds (`ADR-GUARD-01`, plan §11.3, C115 VERIFIED).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RefusalBasis {
    LegalCited { edition: String },
    ExternalAuthority { holder: String },
    LicensedAct { class: String },
    EthicalPolicy,
    OwnerPreference,
    LegalIndeterminate { pack: String },
    ConsentMissing,
    EpistemicRule { rule: String },
}

impl RefusalBasis {
    /// Canonical variant tag.
    #[must_use]
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::LegalCited { .. } => "LegalCited",
            Self::ExternalAuthority { .. } => "ExternalAuthority",
            Self::LicensedAct { .. } => "LicensedAct",
            Self::EthicalPolicy => "EthicalPolicy",
            Self::OwnerPreference => "OwnerPreference",
            Self::LegalIndeterminate { .. } => "LegalIndeterminate",
            Self::ConsentMissing => "ConsentMissing",
            Self::EpistemicRule { .. } => "EpistemicRule",
        }
    }

    /// Optional detail parameter on the basis variant.
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::LegalCited { edition } => Some(edition.as_str()),
            Self::ExternalAuthority { holder } => Some(holder.as_str()),
            Self::LicensedAct { class } => Some(class.as_str()),
            Self::LegalIndeterminate { pack } => Some(pack.as_str()),
            Self::EpistemicRule { rule } => Some(rule.as_str()),
            Self::EthicalPolicy | Self::OwnerPreference | Self::ConsentMissing => None,
        }
    }
}

impl From<crate::acts::RefusalBasis> for RefusalBasis {
    fn from(value: crate::acts::RefusalBasis) -> Self {
        match value {
            crate::acts::RefusalBasis::LegalCited { edition } => Self::LegalCited { edition },
            crate::acts::RefusalBasis::LicensedAct { class } => Self::LicensedAct { class },
            crate::acts::RefusalBasis::ExternalAuthority { holder } => {
                Self::ExternalAuthority { holder }
            }
            crate::acts::RefusalBasis::EthicalPolicy => Self::EthicalPolicy,
            crate::acts::RefusalBasis::OwnerPreference => Self::OwnerPreference,
            crate::acts::RefusalBasis::LegalIndeterminate { pack } => {
                Self::LegalIndeterminate { pack }
            }
            crate::acts::RefusalBasis::ConsentMissing => Self::ConsentMissing,
        }
    }
}

/// Typed CLI command template `{verb, argv}` — never prose, never a shell string (§11.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CommandTemplate {
    /// Binary prefix (`"fdcare"` or `"xtask"`).
    pub program: String,
    /// Canonical space-separated verb path matching `registries/verbs.toml` (e.g., `"world list"`).
    pub verb: String,
    /// Positional/flag template arguments (e.g., `["--component", "sealer"]`).
    pub argv: Vec<String>,
}

/// Parse failure for [`CommandTemplate`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommandTemplateError {
    pub raw: String,
    pub reason: String,
}

impl fmt::Display for CommandTemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid CommandTemplate '{}': {}", self.raw, self.reason)
    }
}

impl Error for CommandTemplateError {}

impl CommandTemplate {
    /// Parse a raw registry `fix_cmd` string into a typed [`CommandTemplate`].
    ///
    /// Rejects empty strings, shell metacharacters (`;`, `|`, `&`, `$`, `` ` ``, quotes,
    /// newlines, redirections), prose, and executables outside `fdcare` / `xtask`.
    pub fn parse(raw: &str) -> Result<Self, CommandTemplateError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CommandTemplateError {
                raw: raw.to_owned(),
                reason: "empty command template".to_owned(),
            });
        }
        if trimmed.bytes().any(|b| {
            matches!(
                b,
                b';' | b'|' | b'&' | b'$' | b'`' | b'"' | b'\'' | b'\\' | b'\n' | b'\r' | b'\t'
            )
        }) {
            return Err(CommandTemplateError {
                raw: raw.to_owned(),
                reason: "shell metacharacters or quotes are forbidden in CommandTemplate"
                    .to_owned(),
            });
        }

        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 2 {
            return Err(CommandTemplateError {
                raw: raw.to_owned(),
                reason: "command template must include binary and at least one verb token"
                    .to_owned(),
            });
        }

        let program = tokens[0];
        if program != "fdcare" && program != "xtask" {
            return Err(CommandTemplateError {
                raw: raw.to_owned(),
                reason: format!("program '{program}' is forbidden; expected 'fdcare' or 'xtask'"),
            });
        }

        // Split leading verb tokens (lowercase ASCII letters, digits, hyphens; stop at flags,
        // placeholders `<...>`, ellipses `…`/`...`, or uppercase template arguments like `S`, `J`).
        let mut verb_tokens: Vec<&str> = Vec::new();
        let mut arg_start = 1;
        for (idx, tok) in tokens.iter().enumerate().skip(1) {
            if is_verb_token(tok) && verb_tokens.len() < 3 {
                verb_tokens.push(tok);
                arg_start = idx + 1;
            } else {
                break;
            }
        }

        if verb_tokens.is_empty() {
            return Err(CommandTemplateError {
                raw: raw.to_owned(),
                reason: "missing valid kebab-case verb token after program".to_owned(),
            });
        }

        let argv: Vec<String> = tokens[arg_start..]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();

        Ok(Self {
            program: program.to_owned(),
            verb: verb_tokens.join(" "),
            argv,
        })
    }

    /// Render the canonical space-joined command line (display only; never passed to a shell).
    #[must_use]
    pub fn render_display(&self) -> String {
        let mut out = format!("{} {}", self.program, self.verb);
        for arg in &self.argv {
            out.push(' ');
            out.push_str(arg);
        }
        out
    }

    /// Return `true` if this template contains any rule-changing / bypass verb or flag
    /// forbidden on `Terminal` refusals (`ADR-GUARD-05`, `GATE-REG-01`).
    #[must_use]
    pub fn is_rule_changing(&self) -> bool {
        let verb_lower = self.verb.to_ascii_lowercase();
        for tok in verb_lower.split_whitespace() {
            if RULE_CHANGING_TOKENS.contains(&tok) {
                return true;
            }
        }
        for arg in &self.argv {
            let lower = arg.to_ascii_lowercase();
            if RULE_CHANGING_TOKENS.contains(&lower.as_str()) {
                return true;
            }
        }
        false
    }

    /// Return `true` if this template is a reconciliation command (required for exit-9 unknown
    /// external effects).
    #[must_use]
    pub fn is_reconcile_command(&self) -> bool {
        self.verb
            .split_whitespace()
            .any(|tok| tok.eq_ignore_ascii_case("reconcile"))
    }
}

fn is_verb_token(tok: &str) -> bool {
    if tok.is_empty() || tok.starts_with('-') || tok.starts_with('<') || tok.contains('…') {
        return false;
    }
    let bytes = tok.as_bytes();
    bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Nine normative refusal recovery classes (`ADR-GUARD-05`, plan §11.4, R3-S16).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RecoveryClass {
    /// Retry identical request bytes later (budget, lease, or transient outage).
    RetryIdentical { after: Option<Duration> },
    /// Re-read at a fresh ledger/register anchor, then retry (`230..=234`, `513`, etc.).
    RefreshSnapshot,
    /// Caller revises its own arguments; no additional authority required.
    ReviseRequest,
    /// Attach or register the named missing evidence.
    ProduceEvidence { kind: EvidenceKindRef },
    /// Prepare a packet for the licensed human holder (§27); the agent never performs the act.
    RequestHumanAct { row: ReservedActRowId },
    /// Propose a reviewed change to a registry, policy, or law edition.
    ProposeAmendment { registry: RegistryRef },
    /// Verb, crate, or capability unlocks at a later milestone.
    CapabilityUnavailable { milestone: MilestoneId },
    /// Sole lawful next action after an unknown external effect (exit `9`).
    Reconcile { operation: OperationId },
    /// No bypass; fix only removes the violating content or inspects the block.
    Terminal,
}

impl RecoveryClass {
    /// Exact registry class name (`"RetryIdentical"` .. `"Terminal"`).
    #[must_use]
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::RetryIdentical { .. } => "RetryIdentical",
            Self::RefreshSnapshot => "RefreshSnapshot",
            Self::ReviseRequest => "ReviseRequest",
            Self::ProduceEvidence { .. } => "ProduceEvidence",
            Self::RequestHumanAct { .. } => "RequestHumanAct",
            Self::ProposeAmendment { .. } => "ProposeAmendment",
            Self::CapabilityUnavailable { .. } => "CapabilityUnavailable",
            Self::Reconcile { .. } => "Reconcile",
            Self::Terminal => "Terminal",
        }
    }

    /// True iff this class is [`Self::Terminal`].
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Terminal)
    }

    /// True iff this class is [`Self::Reconcile`].
    #[must_use]
    pub const fn is_reconcile(&self) -> bool {
        matches!(self, Self::Reconcile { .. })
    }

    /// Whether the underlying request is mechanically retryable once preconditions hold.
    #[must_use]
    pub const fn default_retryable(&self) -> bool {
        matches!(
            self,
            Self::RetryIdentical { .. } | Self::RefreshSnapshot | Self::Reconcile { .. }
        )
    }

    /// Parse a registry `recovery` string into a typed `RecoveryClass`, populating contextual
    /// metadata from the row's code, owner, and family.
    pub fn from_registry_tag(
        tag: &str,
        code: u16,
        family: &str,
        owner: &str,
    ) -> Result<Self, CatalogError> {
        match tag {
            "RetryIdentical" => Ok(Self::RetryIdentical { after: None }),
            "RefreshSnapshot" => Ok(Self::RefreshSnapshot),
            "ReviseRequest" => Ok(Self::ReviseRequest),
            "ProduceEvidence" => Ok(Self::ProduceEvidence {
                kind: EvidenceKindRef(format!("{family}:{code}")),
            }),
            "RequestHumanAct" => Ok(Self::RequestHumanAct {
                row: ReservedActRowId(format!("FDCARE-REF-{code:03}")),
            }),
            "ProposeAmendment" => Ok(Self::ProposeAmendment {
                registry: RegistryRef::new(
                    "registries/refusals.toml",
                    format!("FDCARE-REF-{code:03}"),
                    Some(owner.to_owned()),
                ),
            }),
            "CapabilityUnavailable" => Ok(Self::CapabilityUnavailable {
                milestone: MilestoneId("post-M0".to_owned()),
            }),
            "Reconcile" => Ok(Self::Reconcile {
                operation: OperationId(format!("{family}:{code}")),
            }),
            "Terminal" => Ok(Self::Terminal),
            other => Err(CatalogError::InvalidRecoveryClass {
                context: format!("FDCARE-REF-{code:03}"),
                value: other.to_owned(),
            }),
        }
    }
}

/// Typed recovery protocol attached to a [`Refusal`] (`ADR-GUARD-05`).
///
/// All fields are private with **no public constructor or setter**; only [`RefusalCatalog`]
/// mints `Recovery` from the authoritative registry row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Recovery {
    class: RecoveryClass,
    retryable: bool,
    preconditions: Vec<Precondition>,
}

impl Recovery {
    fn from_row(row: &ActiveRefusalEntry) -> Self {
        let retryable = row.recovery.default_retryable();
        let preconditions = match &row.recovery {
            RecoveryClass::RetryIdentical { .. } => {
                vec![Precondition(
                    "wait for backoff or capacity release".to_owned(),
                )]
            }
            RecoveryClass::RefreshSnapshot => {
                vec![Precondition("read fresh ledger/register anchor".to_owned())]
            }
            RecoveryClass::ReviseRequest => {
                vec![Precondition(
                    "revise caller arguments per fix_hint".to_owned(),
                )]
            }
            RecoveryClass::ProduceEvidence { kind } => {
                vec![Precondition(format!("attach evidence {}", kind.0))]
            }
            RecoveryClass::RequestHumanAct { row: act_row } => vec![Precondition(format!(
                "licensed human completes reserved act packet ({})",
                act_row.0
            ))],
            RecoveryClass::ProposeAmendment { registry } => vec![Precondition(format!(
                "human-reviewed amendment to {}",
                registry.registry
            ))],
            RecoveryClass::CapabilityUnavailable { milestone } => vec![Precondition(format!(
                "wait for milestone {} admission",
                milestone.0
            ))],
            RecoveryClass::Reconcile { operation } => vec![Precondition(format!(
                "reconcile external effect {} by idempotency key/digest before any retry",
                operation.0
            ))],
            RecoveryClass::Terminal => Vec::new(),
        };
        Self {
            class: row.recovery.clone(),
            retryable,
            preconditions,
        }
    }

    /// Typed [`RecoveryClass`] from the registry row.
    #[must_use]
    pub fn class(&self) -> &RecoveryClass {
        &self.class
    }

    /// Whether retrying after preconditions is lawful.
    #[must_use]
    pub const fn retryable(&self) -> bool {
        self.retryable
    }

    /// Declarative preconditions required before acting on recovery.
    #[must_use]
    pub fn preconditions(&self) -> &[Precondition] {
        &self.preconditions
    }
}

/// Caller-supplied refusal context passed to [`RefusalCatalog::raise`].
///
/// Intentionally carries **no** `exit`, `family`, or `recovery` field (`ADR-GUARD-02`,
/// `ADR-GUARD-05`): those are populated strictly from the authoritative registry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RaiseContext {
    pub what: String,
    pub where_: Locator,
    pub basis: RefusalBasis,
    pub alternatives: Vec<CommandTemplate>,
    pub detail_hint: Option<String>,
}

impl RaiseContext {
    /// Construct a `RaiseContext` with required `what`, `where_`, and `basis`.
    #[must_use]
    pub fn new(what: impl Into<String>, where_: Locator, basis: RefusalBasis) -> Self {
        Self {
            what: what.into(),
            where_,
            basis,
            alternatives: Vec::new(),
            detail_hint: None,
        }
    }

    /// Append contextual non-PII diagnostic detail to the registry's `fix_hint`.
    #[must_use]
    pub fn with_detail_hint(mut self, hint: impl Into<String>) -> Self {
        self.detail_hint = Some(hint.into());
        self
    }

    /// Attach alternative typed [`CommandTemplate`]s (validated against the active milestone by
    /// [`RefusalCatalog::raise`]).
    #[must_use]
    pub fn with_alternatives(mut self, alternatives: Vec<CommandTemplate>) -> Self {
        self.alternatives = alternatives;
        self
    }
}

/// Authoritative typed refusal (`ADR-GUARD-01`, `ADR-GUARD-02`, `ADR-GUARD-05`, §11.4).
///
/// All fields are private with **no setter**; `code`, `name`, `family`, `exit`, `fix_cmd`,
/// `fix_hint`, and `recovery` come exclusively from [`RefusalCatalog`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Refusal {
    code: RefusalCode,
    name: String,
    family: String,
    exit: ExitCode,
    what: String,
    where_: Locator,
    why: RegistryRef,
    basis: RefusalBasis,
    fix_cmd: Option<CommandTemplate>,
    fix_hint: String,
    alternatives: Vec<CommandTemplate>,
    docs: DocAnchor,
    recovery: Recovery,
}

impl Refusal {
    #[must_use]
    pub const fn code(&self) -> RefusalCode {
        self.code
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn family(&self) -> &str {
        &self.family
    }

    #[must_use]
    pub const fn exit(&self) -> ExitCode {
        self.exit
    }

    #[must_use]
    pub fn what(&self) -> &str {
        &self.what
    }

    #[must_use]
    pub fn where_(&self) -> &Locator {
        &self.where_
    }

    #[must_use]
    pub fn why(&self) -> &RegistryRef {
        &self.why
    }

    #[must_use]
    pub fn basis(&self) -> &RefusalBasis {
        &self.basis
    }

    #[must_use]
    pub fn fix_cmd(&self) -> Option<&CommandTemplate> {
        self.fix_cmd.as_ref()
    }

    #[must_use]
    pub fn fix_hint(&self) -> &str {
        &self.fix_hint
    }

    #[must_use]
    pub fn alternatives(&self) -> &[CommandTemplate] {
        &self.alternatives
    }

    #[must_use]
    pub fn docs(&self) -> &DocAnchor {
        &self.docs
    }

    #[must_use]
    pub fn recovery(&self) -> &Recovery {
        &self.recovery
    }

    /// Deterministic JSON object representation of this `Refusal` (RFC 8259, zero external deps).
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut s = String::with_capacity(512);
        s.push('{');
        push_kv_str(&mut s, "code", &self.code.canonical_id(), true);
        push_kv_u64(&mut s, "code_num", u64::from(self.code.as_u16()), false);
        push_kv_str(&mut s, "name", &self.name, false);
        push_kv_str(&mut s, "family", &self.family, false);
        push_kv_u64(&mut s, "exit", u64::from(self.exit.as_u8()), false);
        push_kv_str(&mut s, "what", &self.what, false);
        s.push_str(",\"where\":{");
        push_kv_str(&mut s, "kind", &self.where_.kind, true);
        push_kv_str(&mut s, "id", &self.where_.id, false);
        push_kv_opt_str(&mut s, "field", self.where_.field.as_deref(), false);
        s.push('}');
        s.push_str(",\"why\":{");
        push_kv_str(&mut s, "registry", &self.why.registry, true);
        push_kv_str(&mut s, "row_id", &self.why.row_id, false);
        push_kv_opt_str(&mut s, "section", self.why.section.as_deref(), false);
        s.push('}');
        s.push_str(",\"basis\":{");
        push_kv_str(&mut s, "kind", self.basis.kind_name(), true);
        push_kv_opt_str(&mut s, "detail", self.basis.detail(), false);
        s.push('}');
        s.push_str(",\"fix_cmd\":");
        push_opt_cmd_template(&mut s, self.fix_cmd.as_ref());
        push_kv_str(&mut s, "fix_hint", &self.fix_hint, false);
        // `fix` mirrors `fix_hint` so the shared e2e harness extractor finds it directly.
        push_kv_str(&mut s, "fix", &self.fix_hint, false);
        s.push_str(",\"alternatives\":[");
        for (idx, alt) in self.alternatives.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            push_cmd_template(&mut s, alt);
        }
        s.push(']');
        s.push_str(",\"docs\":{");
        push_kv_str(&mut s, "section", &self.docs.section, true);
        push_kv_str(&mut s, "topic", &self.docs.topic, false);
        s.push('}');
        s.push_str(",\"recovery\":{");
        push_kv_str(&mut s, "class", self.recovery.class.kind_name(), true);
        push_kv_bool(&mut s, "retryable", self.recovery.retryable, false);
        s.push_str(",\"preconditions\":[");
        for (idx, pre) in self.recovery.preconditions.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            push_json_string(&mut s, &pre.0);
        }
        s.push_str("]}");
        s.push('}');
        s
    }

    /// Deterministic `FMT-ENV-1` (v `"1.0"`) JSON envelope carrying this `Refusal`, all 21
    /// normative top-level keys in §11.4 order, and all twelve constant-`false` §S12 flags.
    #[must_use]
    pub fn to_envelope_json(&self, verb: &str, world_id: &str) -> String {
        let refusal_json = self.to_json();
        let cert_digest = Digest32::blake3(
            format!("fdcare:refusal-envelope:v1:{verb}:{refusal_json}").as_bytes(),
        )
        .to_hex();
        let mut s = String::with_capacity(1400);
        s.push('{');
        push_kv_str(&mut s, "v", "1.0", true);
        push_kv_str(&mut s, "verb", verb, false);
        push_kv_str(&mut s, "status", "refused", false);
        push_kv_u64(&mut s, "exit", u64::from(self.exit.as_u8()), false);
        s.push_str(",\"world\":{\"kind\":\"sim\",\"instance\":");
        push_json_string(&mut s, world_id);
        s.push_str(",\"tenant\":null}");
        s.push_str(",\"anchor\":{\"heads\":[],\"as_of\":null,\"freshness\":\"current\"}");
        s.push_str(",\"certificate\":{\"digest\":");
        push_json_string(&mut s, &cert_digest);
        s.push_str(",\"class\":\"Exact\"}");
        s.push_str(",\"data\":{}");
        s.push_str(",\"epistemic\":{\"decision_grade\":false,\"non_decision_reasons\":[\"refused\"],\"weakest_class\":null,\"weakest_color\":null,\"states\":[\"refused\"],\"uu\":[],\"calibration\":[],\"families\":[],\"requirements\":{},\"absence\":[],\"provenance\":{\"synthetic\":true}}");
        s.push_str(",\"flags\":{");
        for (idx, flag) in NO_CLAIM_FLAG_NAMES.iter().enumerate() {
            push_kv_bool(&mut s, flag, false, idx == 0);
        }
        s.push('}');
        s.push_str(",\"refusal\":");
        s.push_str(&refusal_json);
        s.push_str(",\"warnings\":[],\"receipts\":[],\"holds\":[],\"advisories\":[],\"deadlines\":[],\"effect_state\":null,\"mandate\":null,\"page\":null,\"next_actions\":[");
        if let Some(cmd) = &self.fix_cmd {
            s.push_str("{\"command\":");
            push_cmd_template(&mut s, cmd);
            push_kv_str(&mut s, "why", &self.fix_hint, false);
            push_kv_str(&mut s, "requires", "none", false);
            s.push('}');
        }
        s.push_str("],\"x-fdcare-untrusted\":{}}");
        s
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} [{} exit={} recovery={}]: {} [fix: {}]",
            self.code,
            self.name,
            self.family,
            self.exit,
            self.recovery.class.kind_name(),
            self.what,
            self.fix_hint
        )
    }
}

impl Error for Refusal {}

// ============================================================================
// Catalog Entries & Errors
// ============================================================================

/// Validated active refusal entry compiled from `registries/refusals.toml` +
/// `registries/refusal_families.toml`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActiveRefusalEntry {
    pub id: String,
    pub code: RefusalCode,
    pub name: String,
    pub family: String,
    pub exit: ExitCode,
    pub owner: String,
    pub raising_guard: String,
    pub default_basis: RefusalBasis,
    pub recovery: RecoveryClass,
    pub planned_fix_cmd: Option<CommandTemplate>,
    pub live_fix_cmd: Option<CommandTemplate>,
    pub fix_cmd_available_at_active_milestone: bool,
    pub fix_hint: String,
    pub stage_peer: Option<RefusalCode>,
    pub milestone: Milestone,
}

/// Validated retired/tombstoned refusal entry (App. I.3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TombstonedRefusalEntry {
    pub id: String,
    pub code: RefusalCode,
    pub name: String,
    pub owner: String,
    pub superseded_by: RefusalCode,
    pub fix_hint: String,
    pub milestone: Milestone,
}

/// Nearest-code suggestion attached to an unknown-code `why` refusal (`FDCARE-REF-346`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NearestCode {
    pub code: RefusalCode,
    pub name: String,
    pub family: String,
    pub exit: ExitCode,
    pub distance: u32,
}

/// Typed `why <code>` output rendered directly from the authoritative registry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WhyExplanation {
    pub id: String,
    pub code: RefusalCode,
    pub name: String,
    pub status: RowStatus,
    pub family: Option<String>,
    pub exit: Option<ExitCode>,
    pub exit_meaning: Option<&'static str>,
    pub owner: String,
    pub raising_guard: String,
    pub basis: RefusalBasis,
    pub recovery: Option<Recovery>,
    pub planned_fix_cmd: Option<CommandTemplate>,
    pub live_fix_cmd: Option<CommandTemplate>,
    pub fix_cmd_available_at_active_milestone: bool,
    pub fix_hint: String,
    pub stage_peer: Option<RefusalCode>,
    pub superseded_by: Option<RefusalCode>,
    pub superseded_by_name: Option<String>,
    pub superseded_by_exit: Option<ExitCode>,
    pub example: String,
    pub docs: DocAnchor,
    pub registry_digest: String,
}

impl WhyExplanation {
    /// Human-readable deterministic text rendering (non-PII, sourced directly from registry).
    #[must_use]
    pub fn render_text(&self) -> String {
        let mut out = String::with_capacity(512);
        out.push_str(&format!("{} — {}\n", self.id, self.name));
        out.push_str(&format!("status: {}\n", self.status.as_str()));
        if let Some(fam) = &self.family {
            out.push_str(&format!("family: {fam}\n"));
        }
        if let Some(exit) = self.exit {
            out.push_str(&format!(
                "exit: {} ({})\n",
                exit.as_u8(),
                self.exit_meaning.unwrap_or("")
            ));
        }
        out.push_str(&format!("owner: {}\n", self.owner));
        out.push_str(&format!("raising_guard: {}\n", self.raising_guard));
        match self.basis.detail() {
            Some(d) => out.push_str(&format!("basis: {}({d})\n", self.basis.kind_name())),
            None => out.push_str(&format!("basis: {}\n", self.basis.kind_name())),
        }
        if let Some(rec) = &self.recovery {
            out.push_str(&format!(
                "recovery: {} (retryable={})\n",
                rec.class().kind_name(),
                rec.retryable()
            ));
        }
        match &self.live_fix_cmd {
            Some(cmd) => out.push_str(&format!("fix_cmd: {}\n", cmd.render_display())),
            None => match &self.planned_fix_cmd {
                Some(planned) => out.push_str(&format!(
                    "fix_cmd: null (planned post-M0: {})\n",
                    planned.render_display()
                )),
                None => out.push_str("fix_cmd: null\n"),
            },
        }
        out.push_str(&format!("fix_hint: {}\n", self.fix_hint));
        if let Some(peer) = self.stage_peer {
            out.push_str(&format!("stage_pair: {peer}\n"));
        }
        if let Some(sup) = self.superseded_by {
            let sup_name = self.superseded_by_name.as_deref().unwrap_or("");
            let sup_exit = self
                .superseded_by_exit
                .map(|e| format!("exit {}", e.as_u8()))
                .unwrap_or_default();
            out.push_str(&format!("superseded_by: {sup} ({sup_name}, {sup_exit})\n"));
        }
        out.push_str(&format!("example: {}\n", self.example));
        out.push_str(&format!(
            "docs: {} ({})\n",
            self.docs.section, self.docs.topic
        ));
        out
    }

    /// Deterministic JSON object representation for `fdcare why <code> --json`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut s = String::with_capacity(768);
        s.push('{');
        push_kv_str(&mut s, "id", &self.id, true);
        push_kv_u64(&mut s, "code", u64::from(self.code.as_u16()), false);
        push_kv_str(&mut s, "name", &self.name, false);
        push_kv_str(&mut s, "status", self.status.as_str(), false);
        push_kv_opt_str(&mut s, "family", self.family.as_deref(), false);
        match self.exit {
            Some(ex) => push_kv_u64(&mut s, "exit", u64::from(ex.as_u8()), false),
            None => s.push_str(",\"exit\":null"),
        }
        push_kv_opt_str(&mut s, "exit_meaning", self.exit_meaning, false);
        push_kv_str(&mut s, "owner", &self.owner, false);
        push_kv_str(&mut s, "raising_guard", &self.raising_guard, false);
        s.push_str(",\"basis\":{");
        push_kv_str(&mut s, "kind", self.basis.kind_name(), true);
        push_kv_opt_str(&mut s, "detail", self.basis.detail(), false);
        s.push('}');
        match &self.recovery {
            Some(rec) => {
                s.push_str(",\"recovery\":{");
                push_kv_str(&mut s, "class", rec.class().kind_name(), true);
                push_kv_bool(&mut s, "retryable", rec.retryable(), false);
                s.push_str(",\"preconditions\":[");
                for (i, pre) in rec.preconditions().iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    push_json_string(&mut s, &pre.0);
                }
                s.push_str("]}");
            }
            None => s.push_str(",\"recovery\":null"),
        }
        s.push_str(",\"fix_cmd\":");
        push_opt_cmd_template(&mut s, self.live_fix_cmd.as_ref());
        s.push_str(",\"planned_fix_cmd\":");
        push_opt_cmd_template(&mut s, self.planned_fix_cmd.as_ref());
        push_kv_bool(
            &mut s,
            "fix_cmd_available_at_active_milestone",
            self.fix_cmd_available_at_active_milestone,
            false,
        );
        push_kv_str(&mut s, "fix_hint", &self.fix_hint, false);
        push_kv_opt_str(
            &mut s,
            "stage_pair",
            self.stage_peer.map(|c| c.canonical_id()).as_deref(),
            false,
        );
        push_kv_opt_str(
            &mut s,
            "superseded_by",
            self.superseded_by.map(|c| c.canonical_id()).as_deref(),
            false,
        );
        push_kv_opt_str(
            &mut s,
            "superseded_by_name",
            self.superseded_by_name.as_deref(),
            false,
        );
        match self.superseded_by_exit {
            Some(ex) => push_kv_u64(&mut s, "superseded_by_exit", u64::from(ex.as_u8()), false),
            None => s.push_str(",\"superseded_by_exit\":null"),
        }
        push_kv_str(&mut s, "example", &self.example, false);
        s.push_str(",\"docs\":{");
        push_kv_str(&mut s, "section", &self.docs.section, true);
        push_kv_str(&mut s, "topic", &self.docs.topic, false);
        s.push('}');
        push_kv_str(&mut s, "registry_digest", &self.registry_digest, false);
        s.push('}');
        s
    }
}

/// Typed refusal returned by [`RefusalCatalog::explain`] when a requested code does not exist.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnknownCodeRefusal {
    pub query: String,
    pub refusal: Refusal,
    pub nearest: Vec<NearestCode>,
}

/// Validation or lookup failure in [`RefusalCatalog`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CatalogError {
    TomlParse {
        file: String,
        detail: String,
    },
    ForbiddenExitFieldOnRow {
        code: u16,
        row_id: String,
    },
    InvalidExitCode {
        family: String,
        exit: u8,
    },
    DuplicateFamily {
        family: String,
    },
    DuplicateCode {
        code: u16,
    },
    UnknownFamily {
        code: u16,
        family: String,
    },
    CodeNotListedInFamily {
        code: u16,
        family: String,
    },
    CodeInMultipleFamilies {
        code: u16,
        first: String,
        second: String,
    },
    FamilyCodeMissingRow {
        family: String,
        code: u16,
    },
    EmptyOrNoneFixHint {
        code: u16,
        hint: String,
    },
    InvalidRecoveryClass {
        context: String,
        value: String,
    },
    InvalidFixCmd {
        code: u16,
        detail: String,
    },
    TerminalRuleChangingFixCmd {
        code: u16,
        cmd: String,
    },
    UnknownEffectMustReconcile {
        code: u16,
        recovery: String,
        fix_cmd: Option<String>,
    },
    TombstonedCodeRedefined {
        code: u16,
    },
    TombstoneMissingSupersedingCode {
        code: u16,
        superseded_by: Option<u16>,
    },
    StagePairNotMutual {
        left: u16,
        right: u16,
        detail: String,
    },
    FaBlockSingleDefinition {
        code: u16,
        detail: String,
    },
    UnknownCode {
        code: RefusalCode,
    },
    TombstonedCodeCannotRaise {
        code: RefusalCode,
        superseded_by: RefusalCode,
    },
    MissingField {
        context: String,
        field: String,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TomlParse { file, detail } => write!(f, "failed to parse {file}: {detail}"),
            Self::ForbiddenExitFieldOnRow { code, row_id } => write!(
                f,
                "refusal row {row_id} (code {code}) carries forbidden `exit` field (ADJ-14: exit belongs strictly to refusal_families.toml)"
            ),
            Self::InvalidExitCode { family, exit } => write!(
                f,
                "family '{family}' has invalid exit code {exit}; must be in 2..=9 (never 0 or 1)"
            ),
            Self::DuplicateFamily { family } => {
                write!(f, "duplicate refusal family id '{family}'")
            }
            Self::DuplicateCode { code } => write!(f, "duplicate refusal code {code}"),
            Self::UnknownFamily { code, family } => {
                write!(f, "code {code} cites undeclared refusal family '{family}'")
            }
            Self::CodeNotListedInFamily { code, family } => write!(
                f,
                "code {code} declares family '{family}' but is absent from family.codes"
            ),
            Self::CodeInMultipleFamilies {
                code,
                first,
                second,
            } => write!(
                f,
                "code {code} appears in multiple refusal families ('{first}' and '{second}')"
            ),
            Self::FamilyCodeMissingRow { family, code } => write!(
                f,
                "family '{family}' lists code {code} with no matching active row in refusals.toml"
            ),
            Self::EmptyOrNoneFixHint { code, hint } => write!(
                f,
                "code {code} has empty or bare-none fix_hint '{hint}' (GATE-REG-01)"
            ),
            Self::InvalidRecoveryClass { context, value } => {
                write!(f, "{context}: unknown RecoveryClass '{value}'")
            }
            Self::InvalidFixCmd { code, detail } => {
                write!(f, "code {code} has invalid fix_cmd: {detail}")
            }
            Self::TerminalRuleChangingFixCmd { code, cmd } => write!(
                f,
                "Terminal code {code} offers forbidden rule-changing command '{cmd}' (ADR-GUARD-05)"
            ),
            Self::UnknownEffectMustReconcile {
                code,
                recovery,
                fix_cmd,
            } => write!(
                f,
                "exit-9 unknown-effect code {code} must offer Reconcile only (got recovery='{recovery}', fix_cmd={fix_cmd:?})"
            ),
            Self::TombstonedCodeRedefined { code } => write!(
                f,
                "tombstoned refusal code {code} cannot be redefined as an active row (App. I.3)"
            ),
            Self::TombstoneMissingSupersedingCode {
                code,
                superseded_by,
            } => write!(
                f,
                "tombstoned code {code} has missing or non-active superseded_by={superseded_by:?}"
            ),
            Self::StagePairNotMutual {
                left,
                right,
                detail,
            } => write!(f, "stage pair {left}/{right} is not mutual: {detail}"),
            Self::FaBlockSingleDefinition { code, detail } => {
                write!(f, "FA block 501..=509 rule violated on {code}: {detail}")
            }
            Self::UnknownCode { code } => write!(f, "refusal code {code} is not in the catalog"),
            Self::TombstonedCodeCannotRaise {
                code,
                superseded_by,
            } => write!(
                f,
                "cannot raise tombstoned refusal code {code}; use replacement {superseded_by}"
            ),
            Self::MissingField { context, field } => {
                write!(f, "{context}: missing required field '{field}'")
            }
        }
    }
}

impl Error for CatalogError {}

// ============================================================================
// RefusalCatalog — Single Source of Truth
// ============================================================================

/// Validated refusal catalog compiled from `registries/{refusals,refusal_families,verbs}.toml`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RefusalCatalog {
    active_milestone: Milestone,
    refusals_digest: String,
    families_digest: String,
    verbs_digest: String,
    families: BTreeMap<String, RefusalFamilyRow>,
    active: BTreeMap<u16, ActiveRefusalEntry>,
    tombstones: BTreeMap<u16, TombstonedRefusalEntry>,
    active_verbs: BTreeSet<String>,
}

impl RefusalCatalog {
    /// Return the embedded, validated M0 refusal catalog compiled from `registries/*.toml`.
    #[must_use]
    pub fn embedded_m0() -> &'static Self {
        static CATALOG: OnceLock<RefusalCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Self::from_toml(
                PINNED_REFUSALS_TOML,
                PINNED_REFUSAL_FAMILIES_TOML,
                PINNED_VERBS_TOML,
                Milestone::M0,
            )
            .expect("embedded registries/{refusals,refusal_families,verbs}.toml must validate")
        })
    }

    /// Parse and strictly validate a `RefusalCatalog` from raw TOML strings at `active_milestone`.
    ///
    /// Enforces every §11.5 / `GATE-REG-01` / `ADR-GUARD-02` / `ADR-GUARD-05` / `ADJ-14` / X6
    /// / App. I.3 / §33.8 invariant.
    pub fn from_toml(
        refusals_toml: &str,
        families_toml: &str,
        verbs_toml: &str,
        active_milestone: Milestone,
    ) -> Result<Self, CatalogError> {
        let ref_doc = parse_toml(refusals_toml).map_err(|e| CatalogError::TomlParse {
            file: "registries/refusals.toml".to_owned(),
            detail: e.to_string(),
        })?;
        let fam_doc = parse_toml(families_toml).map_err(|e| CatalogError::TomlParse {
            file: "registries/refusal_families.toml".to_owned(),
            detail: e.to_string(),
        })?;
        let verbs_doc = parse_toml(verbs_toml).map_err(|e| CatalogError::TomlParse {
            file: "registries/verbs.toml".to_owned(),
            detail: e.to_string(),
        })?;

        Self::from_documents(&ref_doc, &fam_doc, &verbs_doc, active_milestone)
    }

    /// Build and strictly validate a `RefusalCatalog` from parsed `TomlDocument`s.
    pub fn from_documents(
        ref_doc: &TomlDocument,
        fam_doc: &TomlDocument,
        verbs_doc: &TomlDocument,
        active_milestone: Milestone,
    ) -> Result<Self, CatalogError> {
        let refusals_digest = canonical_digest(ref_doc).to_hex();
        let families_digest = canonical_digest(fam_doc).to_hex();
        let verbs_digest = canonical_digest(verbs_doc).to_hex();

        // 1. Load active verbs + aliases from `registries/verbs.toml`.
        let verb_rows: Vec<VerbSeedRow> =
            load_verbs(verbs_doc, active_milestone).map_err(|e| CatalogError::TomlParse {
                file: "registries/verbs.toml".to_owned(),
                detail: e.to_string(),
            })?;
        let mut active_verbs: BTreeSet<String> = BTreeSet::new();
        for v in &verb_rows {
            active_verbs.insert(v.name.clone());
        }
        if let Some(arr) = verbs_doc.get("verb").and_then(TomlValue::as_array) {
            for item in arr {
                let Some(tbl) = item.as_table() else { continue };
                let is_active = tbl
                    .get("status")
                    .and_then(TomlValue::as_str)
                    .and_then(RowStatus::parse)
                    == Some(RowStatus::Active);
                let ms_ok = tbl
                    .get("milestone")
                    .and_then(TomlValue::as_str)
                    .and_then(Milestone::parse)
                    .is_some_and(|m| m <= active_milestone);
                if !(is_active && ms_ok) {
                    continue;
                }
                if let Some(aliases) = tbl.get("aliases").and_then(TomlValue::as_array) {
                    for alias in aliases.iter().filter_map(TomlValue::as_str) {
                        if !alias.trim().is_empty() {
                            active_verbs.insert(alias.to_owned());
                        }
                    }
                }
            }
        }

        // 2. Load and validate all active refusal sub-families (exit strictly 2..=9, disjoint codes).
        let fam_rows = load_refusal_families(fam_doc, active_milestone).map_err(|e| {
            CatalogError::TomlParse {
                file: "registries/refusal_families.toml".to_owned(),
                detail: e.to_string(),
            }
        })?;
        let mut families: BTreeMap<String, RefusalFamilyRow> = BTreeMap::new();
        let mut code_to_family_decl: BTreeMap<u16, String> = BTreeMap::new();
        for fam in fam_rows {
            if ExitCode::new(fam.exit).is_none() {
                return Err(CatalogError::InvalidExitCode {
                    family: fam.id,
                    exit: fam.exit,
                });
            }
            // Validate family default recovery class tag.
            let _ = RecoveryClass::from_registry_tag(&fam.recovery, 0, &fam.id, &fam.declared_by)?;
            if families.contains_key(&fam.id) {
                return Err(CatalogError::DuplicateFamily { family: fam.id });
            }
            for &code in &fam.codes {
                if let Some(prev) = code_to_family_decl.insert(code, fam.id.clone()) {
                    return Err(CatalogError::CodeInMultipleFamilies {
                        code,
                        first: prev,
                        second: fam.id.clone(),
                    });
                }
            }
            families.insert(fam.id.clone(), fam);
        }

        // 3. Parse every `[[refusal]]` row (active AND tombstoned) enforcing ADJ-14 (no `exit` field).
        let Some(ref_arr) = ref_doc.get("refusal").and_then(TomlValue::as_array) else {
            return Err(CatalogError::MissingField {
                context: "registries/refusals.toml".to_owned(),
                field: "refusal".to_owned(),
            });
        };

        let mut active: BTreeMap<u16, ActiveRefusalEntry> = BTreeMap::new();
        let mut tombstones: BTreeMap<u16, TombstonedRefusalEntry> = BTreeMap::new();
        let mut stage_peer_map: BTreeMap<u16, u16> = BTreeMap::new();
        for &(a, b, _) in STAGE_PAIRS {
            stage_peer_map.insert(a, b);
            stage_peer_map.insert(b, a);
        }

        for (idx, item) in ref_arr.iter().enumerate() {
            let ctx = format!("refusal[{idx}]");
            let Some(tbl) = item.as_table() else {
                return Err(CatalogError::TomlParse {
                    file: "registries/refusals.toml".to_owned(),
                    detail: format!("{ctx} is not a table"),
                });
            };
            let code_u16 = tbl.get("code").and_then(TomlValue::as_u16).ok_or_else(|| {
                CatalogError::MissingField {
                    context: ctx.clone(),
                    field: "code".to_owned(),
                }
            })?;
            let id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| CatalogError::MissingField {
                    context: ctx.clone(),
                    field: "id".to_owned(),
                })?
                .to_owned();

            // ADJ-14 / H.3: refusal rows must NEVER carry an `exit` field.
            if tbl.contains_key("exit") {
                return Err(CatalogError::ForbiddenExitFieldOnRow {
                    code: code_u16,
                    row_id: id,
                });
            }

            let code = RefusalCode::new(code_u16).ok_or_else(|| CatalogError::TomlParse {
                file: "registries/refusals.toml".to_owned(),
                detail: format!("{ctx}: code {code_u16} outside 1..=9999"),
            })?;
            let name = tbl
                .get("name")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| CatalogError::MissingField {
                    context: ctx.clone(),
                    field: "name".to_owned(),
                })?
                .to_owned();
            let owner = tbl
                .get("owner")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| CatalogError::MissingField {
                    context: ctx.clone(),
                    field: "owner".to_owned(),
                })?
                .to_owned();
            let status_raw = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| CatalogError::MissingField {
                    context: ctx.clone(),
                    field: "status".to_owned(),
                })?;
            let status = RowStatus::parse(status_raw).ok_or_else(|| CatalogError::TomlParse {
                file: "registries/refusals.toml".to_owned(),
                detail: format!("{ctx}: unknown status '{status_raw}'"),
            })?;
            let ms_raw = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| CatalogError::MissingField {
                    context: ctx.clone(),
                    field: "milestone".to_owned(),
                })?;
            let milestone = Milestone::parse(ms_raw).ok_or_else(|| CatalogError::TomlParse {
                file: "registries/refusals.toml".to_owned(),
                detail: format!("{ctx}: unknown milestone '{ms_raw}'"),
            })?;
            let fix_hint = tbl
                .get("fix_hint")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            if is_invalid_fix_hint(&fix_hint) {
                return Err(CatalogError::EmptyOrNoneFixHint {
                    code: code_u16,
                    hint: fix_hint,
                });
            }

            match status {
                RowStatus::Tombstoned => {
                    if active.contains_key(&code_u16) {
                        return Err(CatalogError::TombstonedCodeRedefined { code: code_u16 });
                    }
                    if tombstones.contains_key(&code_u16) {
                        return Err(CatalogError::DuplicateCode { code: code_u16 });
                    }
                    let sup_u16 = tbl.get("superseded_by").and_then(TomlValue::as_u16);
                    let Some(sup_code) = sup_u16.and_then(RefusalCode::new) else {
                        return Err(CatalogError::TombstoneMissingSupersedingCode {
                            code: code_u16,
                            superseded_by: sup_u16,
                        });
                    };
                    tombstones.insert(
                        code_u16,
                        TombstonedRefusalEntry {
                            id,
                            code,
                            name,
                            owner,
                            superseded_by: sup_code,
                            fix_hint,
                            milestone,
                        },
                    );
                }
                RowStatus::Active if milestone <= active_milestone => {
                    if tombstones.contains_key(&code_u16)
                        || KNOWN_TOMBSTONED_CODES.contains(&code_u16)
                    {
                        return Err(CatalogError::TombstonedCodeRedefined { code: code_u16 });
                    }
                    if active.contains_key(&code_u16) {
                        return Err(CatalogError::DuplicateCode { code: code_u16 });
                    }

                    let family = tbl
                        .get("family")
                        .and_then(TomlValue::as_str)
                        .ok_or_else(|| CatalogError::MissingField {
                            context: ctx.clone(),
                            field: "family".to_owned(),
                        })?
                        .to_owned();
                    let Some(fam_row) = families.get(&family) else {
                        return Err(CatalogError::UnknownFamily {
                            code: code_u16,
                            family,
                        });
                    };
                    if code_to_family_decl.get(&code_u16).map(String::as_str)
                        != Some(family.as_str())
                    {
                        return Err(CatalogError::CodeNotListedInFamily {
                            code: code_u16,
                            family,
                        });
                    }
                    let exit = ExitCode::new(fam_row.exit).ok_or_else(|| {
                        CatalogError::InvalidExitCode {
                            family: family.clone(),
                            exit: fam_row.exit,
                        }
                    })?;

                    let rec_raw = tbl
                        .get("recovery")
                        .and_then(TomlValue::as_str)
                        .unwrap_or(&fam_row.recovery);
                    let recovery =
                        RecoveryClass::from_registry_tag(rec_raw, code_u16, &family, &owner)?;

                    let planned_fix_cmd = match tbl
                        .get("fix_cmd")
                        .and_then(TomlValue::as_str)
                        .filter(|s| !s.trim().is_empty())
                    {
                        Some(raw_cmd) => {
                            let parsed = CommandTemplate::parse(raw_cmd).map_err(|e| {
                                CatalogError::InvalidFixCmd {
                                    code: code_u16,
                                    detail: e.to_string(),
                                }
                            })?;
                            Some(parsed)
                        }
                        None => None,
                    };

                    // ADR-GUARD-05: Terminal code must never offer a rule-changing command.
                    if recovery.is_terminal()
                        && let Some(cmd) = &planned_fix_cmd
                        && cmd.is_rule_changing()
                    {
                        return Err(CatalogError::TerminalRuleChangingFixCmd {
                            code: code_u16,
                            cmd: cmd.render_display(),
                        });
                    }

                    // ADR-GUARD-05 / GATE-REG-01: Unknown-effect (exit 9) offers Reconcile only.
                    if exit.as_u8() == 9 {
                        let cmd_ok = planned_fix_cmd
                            .as_ref()
                            .is_none_or(CommandTemplate::is_reconcile_command);
                        if !recovery.is_reconcile() || !cmd_ok {
                            return Err(CatalogError::UnknownEffectMustReconcile {
                                code: code_u16,
                                recovery: recovery.kind_name().to_owned(),
                                fix_cmd: planned_fix_cmd
                                    .as_ref()
                                    .map(CommandTemplate::render_display),
                            });
                        }
                    }

                    // X6 (§11.4): live `fix_cmd` is Some iff its verb is admitted at `active_milestone`.
                    let (live_fix_cmd, fix_cmd_available) = match &planned_fix_cmd {
                        Some(cmd) if is_cmd_active_at_milestone(cmd, &active_verbs) => {
                            (Some(cmd.clone()), true)
                        }
                        _ => (None, false),
                    };

                    let raising_guard = derive_raising_guard(code_u16, &family, &owner);
                    let default_basis = derive_default_basis(code_u16, &family, &name, &owner);
                    let stage_peer = stage_peer_map
                        .get(&code_u16)
                        .and_then(|&c| RefusalCode::new(c));

                    active.insert(
                        code_u16,
                        ActiveRefusalEntry {
                            id,
                            code,
                            name,
                            family,
                            exit,
                            owner,
                            raising_guard,
                            default_basis,
                            recovery,
                            planned_fix_cmd,
                            live_fix_cmd,
                            fix_cmd_available_at_active_milestone: fix_cmd_available,
                            fix_hint,
                            stage_peer,
                            milestone,
                        },
                    );
                }
                RowStatus::Proposed | RowStatus::Active => {
                    // Proposed or future-milestone rows compile to nothing at active_milestone.
                }
            }
        }

        // 4. Every code declared in `refusal_families.toml` must exist as an active row,
        //    except declared spares explicitly listed in Appendix I.3 (`757..=769` on `REMAINS`
        //    and `773..=789` on `OPS-COORD`). A tombstoned code may never appear in `family.codes`.
        for (&decl_code, fam_id) in &code_to_family_decl {
            if tombstones.contains_key(&decl_code) || KNOWN_TOMBSTONED_CODES.contains(&decl_code) {
                return Err(CatalogError::TombstonedCodeRedefined { code: decl_code });
            }
            if !active.contains_key(&decl_code) && !is_declared_family_spare(fam_id, decl_code) {
                return Err(CatalogError::FamilyCodeMissingRow {
                    family: fam_id.clone(),
                    code: decl_code,
                });
            }
        }

        // 5. Every tombstone's `superseded_by` must point to a live active code.
        for (code_u16, tomb) in &tombstones {
            if !active.contains_key(&tomb.superseded_by.as_u16()) {
                return Err(CatalogError::TombstoneMissingSupersedingCode {
                    code: *code_u16,
                    superseded_by: Some(tomb.superseded_by.as_u16()),
                });
            }
        }

        // 6. Stage pairs (128/332 and 262/700) must be mutual and active.
        for &(left, right, desc) in STAGE_PAIRS {
            let left_ok = active
                .get(&left)
                .is_some_and(|e| e.stage_peer.map(RefusalCode::as_u16) == Some(right));
            let right_ok = active
                .get(&right)
                .is_some_and(|e| e.stage_peer.map(RefusalCode::as_u16) == Some(left));
            if !(left_ok && right_ok) {
                return Err(CatalogError::StagePairNotMutual {
                    left,
                    right,
                    detail: format!(
                        "missing mutual active entries for stage pair ({desc}); left_ok={left_ok}, right_ok={right_ok}"
                    ),
                });
            }
        }

        // 7. Codes 501..=509 have a single §33.8 definition in FA-* sub-families.
        for fa_code in 501..=509 {
            let Some(entry) = active.get(&fa_code) else {
                return Err(CatalogError::FaBlockSingleDefinition {
                    code: fa_code,
                    detail: "missing active §33.8 FA refusal row".to_owned(),
                });
            };
            if entry.owner != "§33.8" || !entry.family.starts_with("FA-") {
                return Err(CatalogError::FaBlockSingleDefinition {
                    code: fa_code,
                    detail: format!(
                        "expected owner '§33.8' and FA-* family, got owner='{}' family='{}'",
                        entry.owner, entry.family
                    ),
                });
            }
        }

        Ok(Self {
            active_milestone,
            refusals_digest,
            families_digest,
            verbs_digest,
            families,
            active,
            tombstones,
            active_verbs,
        })
    }

    /// Active milestone at which this catalog was compiled.
    #[must_use]
    pub const fn active_milestone(&self) -> Milestone {
        self.active_milestone
    }

    /// Canonical BLAKE3 digest of `registries/refusals.toml`.
    #[must_use]
    pub fn refusals_digest(&self) -> &str {
        &self.refusals_digest
    }

    /// Canonical BLAKE3 digest of `registries/refusal_families.toml`.
    #[must_use]
    pub fn families_digest(&self) -> &str {
        &self.families_digest
    }

    /// Canonical BLAKE3 digest of `registries/verbs.toml`.
    #[must_use]
    pub fn verbs_digest(&self) -> &str {
        &self.verbs_digest
    }

    /// Active refusal entries keyed by numeric code.
    #[must_use]
    pub fn active_entries(&self) -> &BTreeMap<u16, ActiveRefusalEntry> {
        &self.active
    }

    /// Tombstoned refusal entries keyed by numeric code.
    #[must_use]
    pub fn tombstoned_entries(&self) -> &BTreeMap<u16, TombstonedRefusalEntry> {
        &self.tombstones
    }

    /// Validated refusal sub-families keyed by family id.
    #[must_use]
    pub fn families(&self) -> &BTreeMap<String, RefusalFamilyRow> {
        &self.families
    }

    /// Look up an active refusal entry by numeric code.
    #[must_use]
    pub fn get_active(&self, code: u16) -> Option<&ActiveRefusalEntry> {
        self.active.get(&code)
    }

    /// Look up a tombstoned refusal entry by numeric code.
    #[must_use]
    pub fn get_tombstone(&self, code: u16) -> Option<&TombstonedRefusalEntry> {
        self.tombstones.get(&code)
    }

    /// Look up the authoritative exit code for an active numeric refusal code.
    #[must_use]
    pub fn exit_for_code(&self, code: u16) -> Option<ExitCode> {
        self.active.get(&code).map(|e| e.exit)
    }

    /// Raise a typed [`Refusal`] from the authoritative registry (`ADR-GUARD-05`).
    ///
    /// Populates `name`, `family`, `exit`, `fix_cmd` (milestone-gated per X6), `fix_hint`,
    /// `why`, `docs`, and `recovery` strictly from the registry row. Refuses tombstoned or
    /// unknown codes.
    pub fn raise(&self, code: RefusalCode, ctx: RaiseContext) -> Result<Refusal, CatalogError> {
        let code_u16 = code.as_u16();
        if let Some(tomb) = self.tombstones.get(&code_u16) {
            return Err(CatalogError::TombstonedCodeCannotRaise {
                code,
                superseded_by: tomb.superseded_by,
            });
        }
        let Some(entry) = self.active.get(&code_u16) else {
            return Err(CatalogError::UnknownCode { code });
        };

        let recovery = Recovery::from_row(entry);
        let mut fix_hint = entry.fix_hint.clone();
        if entry.live_fix_cmd.is_none()
            && let Some(planned) = &entry.planned_fix_cmd
        {
            fix_hint = format!(
                "{fix_hint} (planned command `{}` unlocks post-{})",
                planned.render_display(),
                self.active_milestone.as_str()
            );
        }
        if let Some(extra) = ctx
            .detail_hint
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            fix_hint = format!("{fix_hint}; {extra}");
        }

        // Filter alternatives through X6 (active milestone + non-rule-changing on Terminal + reconcile on exit 9).
        let alternatives: Vec<CommandTemplate> = ctx
            .alternatives
            .into_iter()
            .filter(|cmd| {
                is_cmd_active_at_milestone(cmd, &self.active_verbs)
                    && !(entry.recovery.is_terminal() && cmd.is_rule_changing())
                    && !(entry.exit.as_u8() == 9 && !cmd.is_reconcile_command())
            })
            .collect();

        Ok(Refusal {
            code: entry.code,
            name: entry.name.clone(),
            family: entry.family.clone(),
            exit: entry.exit,
            what: ctx.what,
            where_: ctx.where_,
            why: RegistryRef::refusal_row(entry.id.clone(), entry.owner.clone()),
            basis: ctx.basis,
            fix_cmd: entry.live_fix_cmd.clone(),
            fix_hint,
            alternatives,
            docs: DocAnchor::new(entry.owner.clone(), format!("refusals/{}", entry.id)),
            recovery,
        })
    }

    /// Explain an active or tombstoned refusal code from the live registry (`fdcare why <code>`).
    ///
    /// For an unknown or malformed code, returns a typed `FDCARE-REF-346` (`AUTH-USAGE`, exit `2`)
    /// [`UnknownCodeRefusal`] listing the nearest valid codes.
    pub fn explain(&self, raw_query: &str) -> Result<WhyExplanation, Box<UnknownCodeRefusal>> {
        let parsed = RefusalCode::parse_flexible(raw_query);
        if let Ok(code) = parsed {
            let code_u16 = code.as_u16();
            if let Some(entry) = self.active.get(&code_u16) {
                let recovery = Recovery::from_row(entry);
                let example = format!(
                    "{} ({}) raised by {} in family {} (exit {}): {}",
                    entry.id,
                    entry.name,
                    entry.raising_guard,
                    entry.family,
                    entry.exit.as_u8(),
                    entry.fix_hint
                );
                return Ok(WhyExplanation {
                    id: entry.id.clone(),
                    code: entry.code,
                    name: entry.name.clone(),
                    status: RowStatus::Active,
                    family: Some(entry.family.clone()),
                    exit: Some(entry.exit),
                    exit_meaning: Some(entry.exit.meaning()),
                    owner: entry.owner.clone(),
                    raising_guard: entry.raising_guard.clone(),
                    basis: entry.default_basis.clone(),
                    recovery: Some(recovery),
                    planned_fix_cmd: entry.planned_fix_cmd.clone(),
                    live_fix_cmd: entry.live_fix_cmd.clone(),
                    fix_cmd_available_at_active_milestone: entry
                        .fix_cmd_available_at_active_milestone,
                    fix_hint: entry.fix_hint.clone(),
                    stage_peer: entry.stage_peer,
                    superseded_by: None,
                    superseded_by_name: None,
                    superseded_by_exit: None,
                    example,
                    docs: DocAnchor::new(entry.owner.clone(), format!("refusals/{}", entry.id)),
                    registry_digest: self.refusals_digest.clone(),
                });
            }
            if let Some(tomb) = self.tombstones.get(&code_u16) {
                let sup = self.active.get(&tomb.superseded_by.as_u16());
                let sup_name = sup.map(|e| e.name.clone());
                let sup_exit = sup.map(|e| e.exit);
                let example = format!(
                    "{} ({}) is tombstoned; use {} ({}) instead",
                    tomb.id,
                    tomb.name,
                    tomb.superseded_by,
                    sup_name.as_deref().unwrap_or("active replacement")
                );
                return Ok(WhyExplanation {
                    id: tomb.id.clone(),
                    code: tomb.code,
                    name: tomb.name.clone(),
                    status: RowStatus::Tombstoned,
                    family: None,
                    exit: None,
                    exit_meaning: None,
                    owner: tomb.owner.clone(),
                    raising_guard: "G-REGISTRY".to_owned(),
                    basis: RefusalBasis::EpistemicRule {
                        rule: "tombstoned-code".to_owned(),
                    },
                    recovery: None,
                    planned_fix_cmd: None,
                    live_fix_cmd: None,
                    fix_cmd_available_at_active_milestone: false,
                    fix_hint: tomb.fix_hint.clone(),
                    stage_peer: None,
                    superseded_by: Some(tomb.superseded_by),
                    superseded_by_name: sup_name,
                    superseded_by_exit: sup_exit,
                    example,
                    docs: DocAnchor::new(tomb.owner.clone(), format!("refusals/{}", tomb.id)),
                    registry_digest: self.refusals_digest.clone(),
                });
            }
        }

        let nearest = self.nearest_codes(raw_query, 5);
        let nearest_csv: String = nearest
            .iter()
            .map(|n| format!("{} ({})", n.code, n.name))
            .collect::<Vec<_>>()
            .join(", ");
        let detail = format!("nearest valid codes: {nearest_csv}");
        let safe_query = sanitize_query_for_display(raw_query);
        let refusal = self
            .raise(
                RefusalCode(346),
                RaiseContext::new(
                    format!("unknown refusal code '{safe_query}'"),
                    Locator::resource("refusal_code", safe_query.clone()),
                    RefusalBasis::EpistemicRule {
                        rule: "unknown-refusal-code".to_owned(),
                    },
                )
                .with_detail_hint(detail),
            )
            .expect("active catalog always contains FDCARE-REF-346");

        Err(Box::new(UnknownCodeRefusal {
            query: safe_query,
            refusal,
            nearest,
        }))
    }

    /// Find up to `limit` nearest active refusal codes to `raw_query`.
    #[must_use]
    pub fn nearest_codes(&self, raw_query: &str, limit: usize) -> Vec<NearestCode> {
        let numeric_hint = RefusalCode::parse_flexible(raw_query)
            .ok()
            .map(RefusalCode::as_u16)
            .or_else(|| {
                let digits: String = raw_query
                    .chars()
                    .filter(char::is_ascii_digit)
                    .take(5)
                    .collect();
                digits
                    .parse::<u32>()
                    .ok()
                    .and_then(|v| u16::try_from(v).ok())
            });

        let query_lower = raw_query.trim().to_ascii_lowercase();
        let mut scored: Vec<NearestCode> = self
            .active
            .values()
            .map(|entry| {
                let distance = if let Some(num) = numeric_hint {
                    u32::from(entry.code.as_u16().abs_diff(num))
                } else {
                    let d_name = levenshtein(&query_lower, &entry.name.to_ascii_lowercase());
                    let d_id = levenshtein(&query_lower, &entry.id.to_ascii_lowercase());
                    d_name.min(d_id)
                };
                NearestCode {
                    code: entry.code,
                    name: entry.name.clone(),
                    family: entry.family.clone(),
                    exit: entry.exit,
                    distance,
                }
            })
            .collect();
        scored.sort_by_key(|n| (n.distance, n.code.as_u16()));
        scored.truncate(limit);
        scored
    }

    /// Render deterministic `fdcare robot-docs refusals` JSON consumed by BD-055 and `GATE-REG-01`.
    #[must_use]
    pub fn render_robot_docs_refusals_json(&self) -> String {
        let mut s = String::with_capacity(64 * 1024);
        s.push('{');
        push_kv_str(&mut s, "schema", "fdcare.robot_docs.refusals/1", true);
        push_kv_str(&mut s, "milestone", self.active_milestone.as_str(), false);
        push_kv_str(&mut s, "refusals_digest", &self.refusals_digest, false);
        push_kv_str(&mut s, "families_digest", &self.families_digest, false);
        push_kv_u64(&mut s, "active_count", self.active.len() as u64, false);
        push_kv_u64(
            &mut s,
            "tombstoned_count",
            self.tombstones.len() as u64,
            false,
        );
        s.push_str(",\"refusals\":[");
        for (idx, entry) in self.active.values().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            s.push('{');
            push_kv_str(&mut s, "id", &entry.id, true);
            push_kv_u64(&mut s, "code", u64::from(entry.code.as_u16()), false);
            push_kv_str(&mut s, "name", &entry.name, false);
            push_kv_str(&mut s, "family", &entry.family, false);
            push_kv_u64(&mut s, "exit", u64::from(entry.exit.as_u8()), false);
            push_kv_str(&mut s, "owner", &entry.owner, false);
            push_kv_str(&mut s, "raising_guard", &entry.raising_guard, false);
            push_kv_str(&mut s, "recovery", entry.recovery.kind_name(), false);
            s.push_str(",\"fix_cmd\":");
            push_opt_cmd_template(&mut s, entry.live_fix_cmd.as_ref());
            s.push_str(",\"planned_fix_cmd\":");
            push_opt_cmd_template(&mut s, entry.planned_fix_cmd.as_ref());
            push_kv_str(&mut s, "fix_hint", &entry.fix_hint, false);
            push_kv_opt_str(
                &mut s,
                "stage_pair",
                entry.stage_peer.map(|c| c.canonical_id()).as_deref(),
                false,
            );
            s.push('}');
        }
        s.push_str("],\"tombstones\":[");
        for (idx, tomb) in self.tombstones.values().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            s.push('{');
            push_kv_str(&mut s, "id", &tomb.id, true);
            push_kv_u64(&mut s, "code", u64::from(tomb.code.as_u16()), false);
            push_kv_str(&mut s, "name", &tomb.name, false);
            push_kv_str(&mut s, "owner", &tomb.owner, false);
            push_kv_u64(
                &mut s,
                "superseded_by",
                u64::from(tomb.superseded_by.as_u16()),
                false,
            );
            push_kv_str(&mut s, "fix_hint", &tomb.fix_hint, false);
            s.push('}');
        }
        s.push_str("]}");
        s
    }

    /// Render deterministic `fdcare robot-docs exit-codes` JSON consumed by BD-055 and `GATE-REG-01`.
    #[must_use]
    pub fn render_robot_docs_exit_codes_json(&self) -> String {
        let mut s = String::with_capacity(16 * 1024);
        s.push('{');
        push_kv_str(&mut s, "schema", "fdcare.robot_docs.exit_codes/1", true);
        push_kv_str(&mut s, "milestone", self.active_milestone.as_str(), false);
        push_kv_str(&mut s, "families_digest", &self.families_digest, false);
        push_kv_u64(&mut s, "family_count", self.families.len() as u64, false);
        s.push_str(",\"exits\":[");
        for (idx, ex) in ExitCode::ALL.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            let fams: Vec<&str> = self
                .families
                .values()
                .filter(|f| f.exit == ex.as_u8())
                .map(|f| f.id.as_str())
                .collect();
            let code_count = self.active.values().filter(|e| e.exit == *ex).count() as u64;
            s.push('{');
            push_kv_u64(&mut s, "exit", u64::from(ex.as_u8()), true);
            push_kv_str(&mut s, "meaning", ex.meaning(), false);
            push_kv_u64(&mut s, "code_count", code_count, false);
            s.push_str(",\"families\":[");
            for (fi, fid) in fams.iter().enumerate() {
                if fi > 0 {
                    s.push(',');
                }
                push_json_string(&mut s, fid);
            }
            s.push_str("]}");
        }
        s.push_str("],\"families\":[");
        for (idx, fam) in self.families.values().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            s.push('{');
            push_kv_str(&mut s, "id", &fam.id, true);
            push_kv_u64(&mut s, "exit", u64::from(fam.exit), false);
            push_kv_str(&mut s, "recovery", &fam.recovery, false);
            push_kv_str(&mut s, "declared_by", &fam.declared_by, false);
            s.push_str(",\"codes\":[");
            for (ci, c) in fam.codes.iter().enumerate() {
                if ci > 0 {
                    s.push(',');
                }
                s.push_str(&c.to_string());
            }
            s.push_str("]}");
        }
        s.push_str("]}");
        s
    }
}

// ============================================================================
// Helpers (strictly pure, std-only, zero panic)
// ============================================================================

fn is_declared_family_spare(family: &str, code: u16) -> bool {
    (family == "REMAINS" && (757..=769).contains(&code))
        || (family == "OPS-COORD" && (773..=789).contains(&code))
}

fn is_invalid_fix_hint(hint: &str) -> bool {
    let trimmed = hint.trim();
    if trimmed.is_empty() {
        return true;
    }
    let stripped = trimmed
        .trim_matches(|c| c == '`' || c == '"' || c == '\'' || c == '.' || c == '-' || c == '—')
        .trim();
    stripped.is_empty()
        || stripped.eq_ignore_ascii_case("none")
        || stripped.eq_ignore_ascii_case("n/a")
}

fn is_cmd_active_at_milestone(cmd: &CommandTemplate, active_verbs: &BTreeSet<String>) -> bool {
    match cmd.program.as_str() {
        "fdcare" => {
            if active_verbs.contains(&cmd.verb) {
                return true;
            }
            // Check 2-token and 1-token prefixes in case a sub-verb takes a bare positional arg
            // that matched `is_verb_token` (e.g., `fdcare robot-docs autonomy`).
            let parts: Vec<&str> = cmd.verb.split_whitespace().collect();
            if parts.len() >= 2 && active_verbs.contains(&format!("{} {}", parts[0], parts[1])) {
                return true;
            }
            parts.first().is_some_and(|p| active_verbs.contains(*p))
        }
        "xtask" => M0_ACTIVE_XTASK_VERBS.contains(&cmd.verb.as_str()),
        _ => false,
    }
}

fn derive_raising_guard(code: u16, family: &str, owner: &str) -> String {
    match code {
        100..=104 => "G-UNIT".to_owned(),
        105..=107 => "G-MONEY".to_owned(),
        108..=109 => "G-TIME".to_owned(),
        212..=216 | 258 => "G-PII".to_owned(),
        241..=242 => "G-DET".to_owned(),
        246 => "G-KEY".to_owned(),
        248 => "G-SCALAR".to_owned(),
        255 => "G-SUPP".to_owned(),
        318 => "G-SOD".to_owned(),
        325 => "G-WORLD".to_owned(),
        332 | 343 => "G-INTERLOCK".to_owned(),
        340 | 341 => "G-ACT".to_owned(),
        490 => "G-NOCLAIM-DC".to_owned(),
        491 => "G-UU".to_owned(),
        494 => "G-NAKED".to_owned(),
        498 => "G-EFFECT".to_owned(),
        _ => {
            let prefix = family.split('-').next().unwrap_or("GUARD");
            if prefix.is_empty() {
                format!("G-{}", owner.trim_start_matches('§').replace('.', "_"))
            } else {
                format!("G-{prefix}")
            }
        }
    }
}

fn derive_default_basis(code: u16, family: &str, name: &str, owner: &str) -> RefusalBasis {
    match code {
        340 | 341 | 317 | 318 | 332 | 492 | 128 => RefusalBasis::LicensedAct {
            class: format!("{family}:{name}"),
        },
        325 | 212..=216 | 255..=260 | 265 | 472 => RefusalBasis::EthicalPolicy,
        _ if family.starts_with("LAW-") => RefusalBasis::LegalCited {
            edition: owner.to_owned(),
        },
        _ if family.contains("CONSENT") => RefusalBasis::ConsentMissing,
        _ if family.starts_with("FA-") => RefusalBasis::ExternalAuthority {
            holder: "FA".to_owned(),
        },
        _ if family.starts_with("AUTH-") => RefusalBasis::LicensedAct {
            class: format!("{family}:{name}"),
        },
        _ => RefusalBasis::EpistemicRule {
            rule: format!("{family}:{name}"),
        },
    }
}

fn sanitize_query_for_display(raw: &str) -> String {
    raw.chars()
        .take(48)
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect()
}

fn levenshtein(a: &str, b: &str) -> u32 {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    let m = a_bytes.len().min(64);
    let n = b_bytes.len().min(64);
    let mut prev: Vec<u32> = (0..=n as u32).collect();
    let mut curr = vec![0u32; n + 1];
    for i in 1..=m {
        curr[0] = i as u32;
        for j in 1..=n {
            let cost = u32::from(a_bytes[i - 1] != b_bytes[j - 1]);
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

// ============================================================================
// Minimal Std-Only RFC 8259 JSON Serialization Helpers
// ============================================================================

fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_kv_str(out: &mut String, k: &str, v: &str, first: bool) {
    if !first {
        out.push(',');
    }
    push_json_string(out, k);
    out.push(':');
    push_json_string(out, v);
}

fn push_kv_opt_str(out: &mut String, k: &str, v: Option<&str>, first: bool) {
    if !first {
        out.push(',');
    }
    push_json_string(out, k);
    out.push(':');
    match v {
        Some(val) => push_json_string(out, val),
        None => out.push_str("null"),
    }
}

fn push_kv_u64(out: &mut String, k: &str, v: u64, first: bool) {
    if !first {
        out.push(',');
    }
    push_json_string(out, k);
    out.push(':');
    out.push_str(&v.to_string());
}

fn push_kv_bool(out: &mut String, k: &str, v: bool, first: bool) {
    if !first {
        out.push(',');
    }
    push_json_string(out, k);
    out.push(':');
    out.push_str(if v { "true" } else { "false" });
}

fn push_cmd_template(out: &mut String, cmd: &CommandTemplate) {
    out.push('{');
    push_kv_str(out, "verb", &cmd.verb, true);
    s_push_argv(out, &cmd.argv);
    out.push('}');
}

fn s_push_argv(out: &mut String, argv: &[String]) {
    out.push_str(",\"argv\":[");
    for (idx, a) in argv.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_string(out, a);
    }
    out.push(']');
}

fn push_opt_cmd_template(out: &mut String, cmd: Option<&CommandTemplate>) {
    match cmd {
        Some(c) => push_cmd_template(out, c),
        None => out.push_str("null"),
    }
}

// ============================================================================
// Unit Tests (`unit:fdcare-core::refusal` & `fuzz:refusal-code`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lift::philox::philox4x32_10;

    #[test]
    fn embedded_m0_catalog_validates_every_code_family_exit_and_recovery() {
        let cat = RefusalCatalog::embedded_m0();
        assert_eq!(cat.active_entries().len(), 360);
        assert_eq!(cat.tombstoned_entries().len(), 4);
        assert_eq!(cat.families().len(), 71);

        // Every active code maps to exactly one sub-family and one exit in 2..=9 (never 0/1).
        for entry in cat.active_entries().values() {
            assert!(
                (2..=9).contains(&entry.exit.as_u8()),
                "code {} exit {} out of 2..=9",
                entry.code,
                entry.exit
            );
            let fam = cat
                .families()
                .get(&entry.family)
                .expect("entry family must exist");
            assert_eq!(fam.exit, entry.exit.as_u8());
            assert!(fam.codes.contains(&entry.code.as_u16()));
            assert!(!is_invalid_fix_hint(&entry.fix_hint));
            if entry.recovery.is_terminal()
                && let Some(cmd) = &entry.planned_fix_cmd
            {
                assert!(
                    !cmd.is_rule_changing(),
                    "Terminal code {} must not offer rule-changing cmd {}",
                    entry.code,
                    cmd.render_display()
                );
            }
            if entry.exit.as_u8() == 9 {
                assert!(
                    entry.recovery.is_reconcile(),
                    "exit-9 code {} must offer Reconcile only",
                    entry.code
                );
            }
        }

        // Known tombstones present and never active.
        for &t in KNOWN_TOMBSTONED_CODES {
            assert!(cat.get_tombstone(t).is_some(), "tombstone {t} missing");
            assert!(
                cat.get_active(t).is_none(),
                "tombstone {t} must not be active"
            );
        }

        // Stage pairs mutual (128 <-> 332, 262 <-> 700).
        assert_eq!(
            cat.get_active(128)
                .and_then(|e| e.stage_peer)
                .map(RefusalCode::as_u16),
            Some(332)
        );
        assert_eq!(
            cat.get_active(332)
                .and_then(|e| e.stage_peer)
                .map(RefusalCode::as_u16),
            Some(128)
        );
        assert_eq!(
            cat.get_active(262)
                .and_then(|e| e.stage_peer)
                .map(RefusalCode::as_u16),
            Some(700)
        );
        assert_eq!(
            cat.get_active(700)
                .and_then(|e| e.stage_peer)
                .map(RefusalCode::as_u16),
            Some(262)
        );

        // 501..=509 single §33.8 definition.
        for code in 501..=509 {
            let entry = cat.get_active(code).expect("501..=509 must be active");
            assert_eq!(entry.owner, "§33.8");
            assert!(entry.family.starts_with("FA-"));
        }
    }

    #[test]
    fn planted_row_with_exit_field_fails_adj_14() {
        let mutated = PINNED_REFUSALS_TOML.replacen("code = 100\n", "code = 100\nexit = 3\n", 1);
        let err = RefusalCatalog::from_toml(
            &mutated,
            PINNED_REFUSAL_FAMILIES_TOML,
            PINNED_VERBS_TOML,
            Milestone::M0,
        )
        .expect_err("row with exit field must fail ADJ-14");
        assert!(matches!(
            err,
            CatalogError::ForbiddenExitFieldOnRow { code: 100, .. }
        ));
    }

    #[test]
    fn planted_empty_and_bare_none_fix_hint_fail() {
        for bad_hint in ["", "   ", "none", "None", "`none`"] {
            let mutated = PINNED_REFUSALS_TOML.replacen(
                "fix_hint = \"names the field\"",
                &format!("fix_hint = \"{bad_hint}\""),
                1,
            );
            let err = RefusalCatalog::from_toml(
                &mutated,
                PINNED_REFUSAL_FAMILIES_TOML,
                PINNED_VERBS_TOML,
                Milestone::M0,
            )
            .expect_err("empty/bare-none fix_hint must fail");
            assert!(
                matches!(err, CatalogError::EmptyOrNoneFixHint { code: 101, .. }),
                "expected EmptyOrNoneFixHint for '{bad_hint}', got {err:?}"
            );
        }
    }

    #[test]
    fn planted_terminal_with_rule_changing_command_fails() {
        let mutated = PINNED_REFUSALS_TOML.replacen(
            "code = 325\nname = \"Real closed\"\nfamily = \"AUTH-SAFE\"\nowner = \"§27.17\"\nfix_cmd = \"fdcare world list\"",
            "code = 325\nname = \"Real closed\"\nfamily = \"AUTH-SAFE\"\nowner = \"§27.17\"\nfix_cmd = \"fdcare rules override --force\"",
            1,
        );
        let err = RefusalCatalog::from_toml(
            &mutated,
            PINNED_REFUSAL_FAMILIES_TOML,
            PINNED_VERBS_TOML,
            Milestone::M0,
        )
        .expect_err("Terminal with rule-changing fix_cmd must fail");
        assert!(matches!(
            err,
            CatalogError::TerminalRuleChangingFixCmd { code: 325, .. }
        ));
    }

    #[test]
    fn planted_exit_9_unknown_effect_without_reconcile_fails() {
        let mutated = PINNED_REFUSALS_TOML.replacen(
            "code = 506\nname = \"FaOutcomeUnknown\"\nfamily = \"FA-UNKNOWN\"\nowner = \"§33.8\"\nfix_cmd = \"fdcare fa reconcile --key\"\nfix_hint = \"`fdcare fa reconcile --key`\"\nrecovery = \"Reconcile\"",
            "code = 506\nname = \"FaOutcomeUnknown\"\nfamily = \"FA-UNKNOWN\"\nowner = \"§33.8\"\nfix_cmd = \"fdcare fa retry --key\"\nfix_hint = \"`fdcare fa retry --key`\"\nrecovery = \"RetryIdentical\"",
            1,
        );
        let err = RefusalCatalog::from_toml(
            &mutated,
            PINNED_REFUSAL_FAMILIES_TOML,
            PINNED_VERBS_TOML,
            Milestone::M0,
        )
        .expect_err("exit-9 without Reconcile must fail");
        assert!(matches!(
            err,
            CatalogError::UnknownEffectMustReconcile { code: 506, .. }
        ));
    }

    #[test]
    fn planted_tombstone_redefinition_and_raising_tombstone_refused() {
        let mut mutated = PINNED_REFUSALS_TOML.to_owned();
        mutated.push_str(
            "\n[[refusal]]\nid = \"FDCARE-REF-181-live\"\ncode = 181\nname = \"Resurrected\"\nfamily = \"UNITS\"\nowner = \"§8.6\"\nfix_hint = \"do not resurrect\"\nrecovery = \"ReviseRequest\"\nstatus = \"active\"\nmilestone = \"M0\"\n",
        );
        let err = RefusalCatalog::from_toml(
            &mutated,
            PINNED_REFUSAL_FAMILIES_TOML,
            PINNED_VERBS_TOML,
            Milestone::M0,
        )
        .expect_err("redefining tombstoned 181 must fail");
        assert!(matches!(
            err,
            CatalogError::TombstonedCodeRedefined { code: 181 }
        ));

        let cat = RefusalCatalog::embedded_m0();
        let raise_err = cat
            .raise(
                RefusalCode::new(181).unwrap(),
                RaiseContext::new(
                    "attempt to raise retired code",
                    Locator::resource("card", "CARD-1"),
                    RefusalBasis::EpistemicRule {
                        rule: "test".into(),
                    },
                ),
            )
            .expect_err("raising tombstoned 181 must be refused");
        assert!(matches!(
            raise_err,
            CatalogError::TombstonedCodeCannotRaise {
                code,
                superseded_by,
            } if code.as_u16() == 181 && superseded_by.as_u16() == 533
        ));
    }

    #[test]
    fn why_340_golden_and_tombstone_and_unknown_code_nearest_suggestions() {
        let cat = RefusalCatalog::embedded_m0();

        let w340 = cat.explain("340").expect("340 is active");
        assert_eq!(w340.id, "FDCARE-REF-340");
        assert_eq!(w340.name, "ReservedActByAgent");
        assert_eq!(w340.family.as_deref(), Some("AUTH-SAFE"));
        assert_eq!(w340.exit.map(ExitCode::as_u8), Some(7));
        assert_eq!(w340.owner, "§27.17");
        assert_eq!(w340.raising_guard, "G-ACT");
        assert_eq!(
            w340.recovery.as_ref().map(|r| r.class().kind_name()),
            Some("RequestHumanAct")
        );
        assert_eq!(
            w340.planned_fix_cmd
                .as_ref()
                .map(CommandTemplate::render_display)
                .as_deref(),
            Some("fdcare act packet <subject> <ActId>")
        );
        // X6: `act packet` is post-M0 in `registries/verbs.toml`, so live_fix_cmd is None at M0!
        assert!(w340.live_fix_cmd.is_none());
        assert!(!w340.fix_cmd_available_at_active_milestone);
        assert_eq!(w340.fix_hint, "`fdcare act packet <subject> <ActId>`");
        let text340 = w340.render_text();
        assert!(text340.contains("FDCARE-REF-340 — ReservedActByAgent"));
        assert!(text340.contains("family: AUTH-SAFE"));
        assert!(text340.contains("exit: 7"));
        assert!(text340.contains("recovery: RequestHumanAct"));
        assert!(
            text340
                .contains("fix_cmd: null (planned post-M0: fdcare act packet <subject> <ActId>)")
        );
        assert!(text340.contains("fix_hint: `fdcare act packet <subject> <ActId>`"));

        // Active M0 verb `world list` on 325 stays populated on live `fix_cmd`!
        let w325 = cat.explain("FDCARE-REF-325").expect("325 is active");
        assert!(w325.fix_cmd_available_at_active_milestone);
        assert_eq!(
            w325.live_fix_cmd
                .as_ref()
                .map(CommandTemplate::render_display)
                .as_deref(),
            Some("fdcare world list")
        );

        // Tombstone 181 points to 533.
        let w181 = cat.explain("181").expect("181 is tombstoned");
        assert_eq!(w181.status, RowStatus::Tombstoned);
        assert_eq!(w181.superseded_by.map(RefusalCode::as_u16), Some(533));
        assert!(w181.exit.is_none());

        // Unknown code 999 returns FDCARE-REF-346 (exit 2) with nearest valid codes.
        let unk = cat.explain("999").expect_err("999 is unknown");
        assert_eq!(unk.refusal.code().as_u16(), 346);
        assert_eq!(unk.refusal.exit().as_u8(), 2);
        assert_eq!(unk.refusal.family(), "AUTH-USAGE");
        assert_eq!(unk.nearest.len(), 5);
        assert_eq!(unk.nearest[0].code.as_u16(), 772);
        assert!(unk.refusal.fix_hint().contains("FDCARE-REF-772"));
    }

    #[test]
    fn refusal_envelope_json_golden_has_21_fmt_env_1_keys_and_12_false_flags() {
        let cat = RefusalCatalog::embedded_m0();
        let r = cat
            .raise(
                RefusalCode::new(325).unwrap(),
                RaiseContext::new(
                    "Real deployment lane is closed through M4",
                    Locator::resource("world", "real-prod-001"),
                    RefusalBasis::EthicalPolicy,
                ),
            )
            .expect("raise 325");

        let env = r.to_envelope_json("world open", "sim-test-001");
        // Verify exact top-level key ordering per FMT-ENV-1 (§11.4).
        let expected_keys = [
            "\"v\":\"1.0\"",
            "\"verb\":\"world open\"",
            "\"status\":\"refused\"",
            "\"exit\":7",
            "\"world\":",
            "\"anchor\":",
            "\"certificate\":",
            "\"data\":{}",
            "\"epistemic\":",
            "\"flags\":{",
            "\"refusal\":{",
            "\"warnings\":[]",
            "\"receipts\":[]",
            "\"holds\":[]",
            "\"advisories\":[]",
            "\"deadlines\":[]",
            "\"effect_state\":null",
            "\"mandate\":null",
            "\"page\":null",
            "\"next_actions\":[",
            "\"x-fdcare-untrusted\":{}",
        ];
        let mut cursor = 0usize;
        for key in expected_keys {
            let pos = env[cursor..]
                .find(key)
                .unwrap_or_else(|| panic!("missing FMT-ENV-1 key '{key}' after {cursor} in {env}"));
            cursor += pos + key.len();
        }
        // All 12 §S12 flags constant false.
        for flag in NO_CLAIM_FLAG_NAMES {
            let needle = format!("\"{flag}\":false");
            assert!(
                env.contains(&needle),
                "missing constant-false flag {needle}"
            );
        }
        // Typed CommandTemplate `{verb, argv}` present in refusal.fix_cmd and next_actions.
        assert!(env.contains("\"fix_cmd\":{\"verb\":\"world list\",\"argv\":[]}"));
        assert!(env.contains("\"code\":\"FDCARE-REF-325\""));
        assert!(env.contains("\"class\":\"Terminal\""));
    }

    #[test]
    fn fuzz_refusal_code_parser_no_panic_over_12000_inputs() {
        // Explicit adversarial boundary cases (`fuzz:refusal-code`).
        let edge_cases = [
            "",
            " ",
            "\t",
            "\n",
            "\r\n",
            "\0",
            "0",
            "000",
            "0000",
            "-1",
            "+340",
            "10000",
            "65535",
            "999999999999999999999",
            "FDCARE-REF-",
            "FDCARE-REF-0",
            "FDCARE-REF-000",
            "FDCARE-REF-340",
            "fdcare-ref-340",
            "  fdcare-ref-340  ",
            "FDCARE-REF-340; rm -rf /",
            "FDCARE-REF-340\0",
            "FDCARE-REF-٣٤٠",
            "🦀",
            &"9".repeat(256),
            &format!("FDCARE-REF-{}", "1".repeat(100)),
        ];
        for s in edge_cases {
            let _ = RefusalCode::parse_canonical(s);
            let _ = RefusalCode::parse_flexible(s);
        }

        // Valid round-trips across all 360 active codes.
        for &code in RefusalCatalog::embedded_m0().active_entries().keys() {
            let rc = RefusalCode::new(code).unwrap();
            let canon = rc.canonical_id();
            assert_eq!(RefusalCode::parse_canonical(&canon), Ok(rc));
            assert_eq!(RefusalCode::parse_flexible(&canon), Ok(rc));
            assert_eq!(RefusalCode::parse_flexible(&code.to_string()), Ok(rc));
            assert_eq!(
                RefusalCode::parse_flexible(&canon.to_ascii_lowercase()),
                Ok(rc)
            );
        }

        // 12,000 Philox4x32-10-seeded pseudo-random strings covering ASCII, control bytes,
        // digits, prefixes, and multi-byte UTF-8.
        let key = [0xBD28_0001_u32, 0x0000_0028_u32];
        let mut blk_idx = 0u64;
        let mut lane = 4usize;
        let mut block = [0u32; 4];
        let mut next_u32 = || -> u32 {
            if lane >= 4 {
                block = philox4x32_10([blk_idx as u32, (blk_idx >> 32) as u32, 0, 0], key);
                blk_idx += 1;
                lane = 0;
            }
            let v = block[lane];
            lane += 1;
            v
        };
        let alphabet: &[char] = &[
            '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'F', 'D', 'C', 'A', 'R', 'E', '-',
            'f', 'r', ' ', '\t', '\n', '\0', ';', '|', '+', '_', '§', '…', 'é', '🦀',
        ];
        let mut buf = String::with_capacity(96);
        for _ in 0..12_000 {
            buf.clear();
            let len = (next_u32() % 80) as usize;
            if next_u32() % 4 == 0 {
                buf.push_str("FDCARE-REF-");
            }
            for _ in 0..len {
                let idx = (next_u32() as usize) % alphabet.len();
                buf.push(alphabet[idx]);
            }
            let res_c = RefusalCode::parse_canonical(&buf);
            let res_f = RefusalCode::parse_flexible(&buf);
            if let Ok(c) = res_c {
                assert_eq!(res_f, Ok(c));
                assert!((1..=9999).contains(&c.as_u16()));
            }
            if let Ok(c) = res_f {
                assert!((1..=9999).contains(&c.as_u16()));
            }
        }
    }

    #[test]
    fn planted_broken_stage_pair_fails() {
        // Remove active row 700 from both refusals.toml and ATLAS family so stage pair 262/700 is broken.
        let mut ref_mut = String::new();
        let mut skip = false;
        for line in PINNED_REFUSALS_TOML.lines() {
            if line.trim() == "[[refusal]]" {
                skip = false;
            }
            if line.trim() == "id = \"FDCARE-REF-700\"" {
                // Roll back the preceding [[refusal]] header we just appended.
                if let Some(pos) = ref_mut.rfind("[[refusal]]") {
                    ref_mut.truncate(pos);
                }
                skip = true;
                continue;
            }
            if !skip {
                ref_mut.push_str(line);
                ref_mut.push('\n');
            }
        }
        let fam_mut = PINNED_REFUSAL_FAMILIES_TOML.replacen(
            "codes = [700, 701, 703, 704, 705, 706, 707, 708, 709]",
            "codes = [701, 703, 704, 705, 706, 707, 708, 709]",
            1,
        );
        let err = RefusalCatalog::from_toml(&ref_mut, &fam_mut, PINNED_VERBS_TOML, Milestone::M0)
            .expect_err("removing one side of stage pair 262/700 must fail");
        assert!(matches!(
            err,
            CatalogError::StagePairNotMutual {
                left: 262,
                right: 700,
                ..
            }
        ));
    }

    #[test]
    fn planted_fa_block_501_to_509_non_33_8_owner_fails() {
        let mutated = PINNED_REFUSALS_TOML.replacen(
            "code = 501\nname = \"FaRefusalRelayed\"\nfamily = \"FA-VERIFY\"\nowner = \"§33.8\"",
            "code = 501\nname = \"FaRefusalRelayed\"\nfamily = \"FA-VERIFY\"\nowner = \"§11.4\"",
            1,
        );
        let err = RefusalCatalog::from_toml(
            &mutated,
            PINNED_REFUSAL_FAMILIES_TOML,
            PINNED_VERBS_TOML,
            Milestone::M0,
        )
        .expect_err("501..=509 with owner != §33.8 must fail");
        assert!(matches!(
            err,
            CatalogError::FaBlockSingleDefinition { code: 501, .. }
        ));
    }
}
