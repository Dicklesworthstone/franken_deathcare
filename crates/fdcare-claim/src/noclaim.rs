//! Twelve hard-false no-claim flags (`INV-ENV-1`, `G-ENV-1`, §S12), canonical disclaimer,
//! no-claim banned-wording lexicon (`G-NOCLAIM-DC`, §11.5, App. H.3), and `golden:flags-false`
//! generator/verifier (BD-029).
//!
//! Pure, Cx-free, std + S0 `fdcare-core` only, `#![forbid(unsafe_code)]`, `BitwisePortable`.
//!
//! # Compile-Time Proof: Zero Setters, Zero Mutable Paths (`INV-ENV-1`)
//!
//! Every attempt to set any of the twelve flags, mutate a field, construct `NoClaimFlags` with a
//! `bool`, or forge a struct literal is rejected at compile time with a pinned `rustc` error code:
//!
//! 1. `set_execution_authorized` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_execution_authorized(true);
//! ```
//!
//! 2. `set_regulatory_compliance_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_regulatory_compliance_claim(true);
//! ```
//!
//! 3. `set_identity_verification_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_identity_verification_claim(true);
//! ```
//!
//! 4. `set_custody_attestation_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_custody_attestation_claim(true);
//! ```
//!
//! 5. `set_disposition_authorization_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_disposition_authorization_claim(true);
//! ```
//!
//! 6. `set_remains_release_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_remains_release_claim(true);
//! ```
//!
//! 7. `set_trust_funding_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_trust_funding_claim(true);
//! ```
//!
//! 8. `set_care_fund_adequacy_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_care_fund_adequacy_claim(true);
//! ```
//!
//! 9. `set_consumer_disclosure_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_consumer_disclosure_claim(true);
//! ```
//!
//! 10. `set_legal_requirement_statement` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_legal_requirement_statement(true);
//! ```
//!
//! 11. `set_inventory_saleability_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_inventory_saleability_claim(true);
//! ```
//!
//! 12. `set_financial_statement_claim` does not exist:
//! ```compile_fail,E0599
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.set_financial_statement_claim(true);
//! ```
//!
//! Direct field assignment is impossible (getter method, no public boolean fields):
//! ```compile_fail,E0615
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let mut f = NoClaimFlags::new();
//! f.execution_authorized = true;
//! ```
//!
//! Direct struct literal construction is forbidden (private sealed field):
//! ```compile_fail,E0451
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let _ = NoClaimFlags { _sealed: () };
//! ```
//!
//! No constructor takes a `bool`:
//! ```compile_fail,E0061
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let _ = NoClaimFlags::new(true);
//! ```
//!
//! No `From<bool>` conversion exists (blanket `From<Self>` rejects `bool`):
//! ```compile_fail,E0308
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let _ = NoClaimFlags::from(true);
//! ```
//!
//! No `Into<NoClaimFlags>` exists for `bool`:
//! ```compile_fail,E0277
//! use fdcare_claim::noclaim::NoClaimFlags;
//! let _: NoClaimFlags = true.into();
//! ```
//!
//! Positive control (proves all imports above are valid and every `compile_fail` block fails
//! strictly on its pinned error code):
//! ```
//! use fdcare_claim::noclaim::{NO_CLAIM_FLAG_COUNT, NoClaimFlags};
//! assert_eq!(std::mem::size_of::<NoClaimFlags>(), 0);
//! let f = NoClaimFlags::new();
//! assert_eq!(f, NoClaimFlags::ALL_FALSE);
//! assert_eq!(f, NoClaimFlags::default());
//! assert_eq!(f.entries().len(), NO_CLAIM_FLAG_COUNT);
//! assert!(f.entries().iter().all(|(_, val)| !*val));
//! assert!(!f.execution_authorized());
//! assert!(!f.regulatory_compliance_claim());
//! assert!(!f.identity_verification_claim());
//! assert!(!f.custody_attestation_claim());
//! assert!(!f.disposition_authorization_claim());
//! assert!(!f.remains_release_claim());
//! assert!(!f.trust_funding_claim());
//! assert!(!f.care_fund_adequacy_claim());
//! assert!(!f.consumer_disclosure_claim());
//! assert!(!f.legal_requirement_statement());
//! assert!(!f.inventory_saleability_claim());
//! assert!(!f.financial_statement_claim());
//! ```

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fmt;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{
    Milestone, NoClaimWordRow, TomlValue, canonical_digest, load_no_claim_words, parse_toml,
};

/// Exact number of constant-false no-claim flags in §S12 / `FMT-ENV-1`.
pub const NO_CLAIM_FLAG_COUNT: usize = 12;

/// Exact catalogue refusal code for `NoClaimWording` (`G-NOCLAIM-DC`, §11.5, exit 7).
pub const REFUSAL_CODE_NO_CLAIM_WORDING: u16 = 490;

/// Exact catalogue refusal exit code for `NoClaimWording` (`490`).
pub const REFUSAL_EXIT_NO_CLAIM_WORDING: u8 = 7;

/// Exact catalogue fix text for `NoClaimWording` (`490`).
pub const REFUSAL_FIX_NO_CLAIM_WORDING: &str = "fdcare robot-docs lexicon";

/// Exact catalogue refusal code for `EnvelopeFlagViolation` (`G-ENV-1`, §11.5, exit 8).
pub const REFUSAL_CODE_ENVELOPE_FLAG_VIOLATION: u16 = 237;

/// Exact catalogue refusal exit code for `EnvelopeFlagViolation` (`237`).
pub const REFUSAL_EXIT_ENVELOPE_FLAG_VIOLATION: u8 = 8;

/// Exact catalogue fix text for `EnvelopeFlagViolation` (`237`).
pub const REFUSAL_FIX_ENVELOPE_FLAG_VIOLATION: &str = "output quarantined (G-ENV-1)";

/// Domain tag for BLAKE3 hashing of canonical `NoClaimFlags` serialization.
pub const NO_CLAIM_FLAGS_DIGEST_DOMAIN: &[u8] = b"fdcare:no-claim-flags:v1\0";

/// Domain tag for BLAKE3 hashing of `CANONICAL_DISCLAIMER`.
pub const NO_CLAIM_DISCLAIMER_DIGEST_DOMAIN: &[u8] = b"fdcare:no-claim-disclaimer:v1\0";

/// Domain tag for BLAKE3 hashing of `golden:flags-false`.
pub const FLAGS_FALSE_GOLDEN_DIGEST_DOMAIN: &[u8] = b"fdcare:golden:flags-false:v1\0";

/// Domain tag for BLAKE3 hashing of lexicon-checked text payloads in audit receipts.
pub const NO_CLAIM_TEXT_DIGEST_DOMAIN: &[u8] = b"fdcare:noclaim-text:v1\0";

/// Schema identifier for the `golden:flags-false` checked-in golden artifact.
pub const FLAGS_FALSE_GOLDEN_SCHEMA: &str = "fdcare.golden.flags_false/1";

/// Repository-relative path of the protected no-claim lexicon registry.
pub const NO_CLAIM_WORDS_RELPATH: &str = "registries/no_claim_words.toml";

/// The twelve constant-false flag keys in exact plan §S12 / `FMT-ENV-1` order.
pub const NO_CLAIM_FLAG_KEYS: [&str; NO_CLAIM_FLAG_COUNT] = [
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

/// Verbatim canonical report disclaimer from plan §S12 / §11.4.
pub const CANONICAL_DISCLAIMER: &str = "This output makes no execution-authorization, regulatory-compliance, identity-verification, custody-attestation, disposition-authorization, remains-release, trust-funding, care-fund-adequacy, consumer-disclosure, legal-requirement, inventory-saleability or financial-statement claim.";

/// Specification metadata for one constant-false §S12 flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlagSpec {
    pub key: &'static str,
    pub never_asserts: &'static str,
    pub who_may_assert: &'static str,
}

/// Complete verbatim §S12 specification for all twelve constant-false flags.
pub const NO_CLAIM_FLAG_SPECS: [FlagSpec; NO_CLAIM_FLAG_COUNT] = [
    FlagSpec {
        key: "execution_authorized",
        never_asserts: "That an effect is authorized",
        who_may_assert: "Authority token from fdcare-authd (§27)",
    },
    FlagSpec {
        key: "regulatory_compliance_claim",
        never_asserts: "Compliance with any law, rule or permit",
        who_may_assert: "Regulator; licensed professional",
    },
    FlagSpec {
        key: "identity_verification_claim",
        never_asserts: "That a decedent's identity is verified",
        who_may_assert: "Licensed staff, staged HumanAct",
    },
    FlagSpec {
        key: "custody_attestation_claim",
        never_asserts: "That custody is attested or unbroken",
        who_may_assert: "Both parties to each hand-off",
    },
    FlagSpec {
        key: "disposition_authorization_claim",
        never_asserts: "That a disposition or embalming is authorized",
        who_may_assert: "Authorizing agent; licensee",
    },
    FlagSpec {
        key: "remains_release_claim",
        never_asserts: "That remains may be or were released",
        who_may_assert: "Licensed staff, HumanAct",
    },
    FlagSpec {
        key: "trust_funding_claim",
        never_asserts: "That a trust or deposit is funded or sufficient",
        who_may_assert: "Trustee statements; officers",
    },
    FlagSpec {
        key: "care_fund_adequacy_claim",
        never_asserts: "That a perpetual-care fund is adequate",
        who_may_assert: "No one in this system",
    },
    FlagSpec {
        key: "consumer_disclosure_claim",
        never_asserts: "That a GPL, CPL, OBCPL or notice was given or is correct",
        who_may_assert: "The licensee",
    },
    FlagSpec {
        key: "legal_requirement_statement",
        never_asserts: "That law requires something of a family",
        who_may_assert: "A licensed director, outside the system",
    },
    FlagSpec {
        key: "inventory_saleability_claim",
        never_asserts: "That a cemetery space is saleable",
        who_may_assert: "Superintendent's saleable act",
    },
    FlagSpec {
        key: "financial_statement_claim",
        never_asserts: "That output is a financial statement, audited or GAAP",
        who_may_assert: "Issuer officers; auditors",
    },
];

/// Allowlisted technical verification phrases (§11.5) whose subject is never a person,
/// decedent, space, fund, or plan.
pub const ALLOWLISTED_TECHNICAL_PHRASES: &[&str] = &[
    "digest verified",
    "signature verified",
    "checksum verified",
    "hash verified",
    "anchor verified",
    "schema verified",
    "receipt verified",
    "blob verified",
    "certificate verified",
    "edition verified",
];

// ---------------------------------------------------------------------------
// Zero-sized NoClaimFlags (INV-ENV-1)
// ---------------------------------------------------------------------------

/// Zero-sized representation of the twelve constant-false envelope flags (plan §S12, `INV-ENV-1`).
///
/// This type intentionally stores no booleans and exposes zero setters, zero `&mut self` methods,
/// and zero constructors taking a `bool`. Every flag is unconditionally `false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoClaimFlags {
    _sealed: (),
}

impl NoClaimFlags {
    /// The unique constant value of `NoClaimFlags`: all twelve flags are `false`.
    pub const ALL_FALSE: Self = Self { _sealed: () };

    /// Construct the unique constant-false `NoClaimFlags` token.
    #[must_use]
    pub const fn new() -> Self {
        Self::ALL_FALSE
    }

    #[must_use]
    pub const fn execution_authorized(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn regulatory_compliance_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn identity_verification_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn custody_attestation_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn disposition_authorization_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn remains_release_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn trust_funding_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn care_fund_adequacy_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn consumer_disclosure_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn legal_requirement_statement(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn inventory_saleability_claim(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn financial_statement_claim(&self) -> bool {
        false
    }

    /// Return all twelve `(key, false)` entries in exact §S12 / `FMT-ENV-1` key order.
    #[must_use]
    pub const fn entries(&self) -> [(&'static str, bool); NO_CLAIM_FLAG_COUNT] {
        [
            ("execution_authorized", self.execution_authorized()),
            (
                "regulatory_compliance_claim",
                self.regulatory_compliance_claim(),
            ),
            (
                "identity_verification_claim",
                self.identity_verification_claim(),
            ),
            (
                "custody_attestation_claim",
                self.custody_attestation_claim(),
            ),
            (
                "disposition_authorization_claim",
                self.disposition_authorization_claim(),
            ),
            ("remains_release_claim", self.remains_release_claim()),
            ("trust_funding_claim", self.trust_funding_claim()),
            ("care_fund_adequacy_claim", self.care_fund_adequacy_claim()),
            (
                "consumer_disclosure_claim",
                self.consumer_disclosure_claim(),
            ),
            (
                "legal_requirement_statement",
                self.legal_requirement_statement(),
            ),
            (
                "inventory_saleability_claim",
                self.inventory_saleability_claim(),
            ),
            (
                "financial_statement_claim",
                self.financial_statement_claim(),
            ),
        ]
    }

    /// Return the verbatim §S12 specifications for all twelve flags.
    #[must_use]
    pub const fn specs(&self) -> &'static [FlagSpec; NO_CLAIM_FLAG_COUNT] {
        &NO_CLAIM_FLAG_SPECS
    }

    /// Return the verbatim canonical §S12 report disclaimer.
    #[must_use]
    pub const fn disclaimer(&self) -> &'static str {
        CANONICAL_DISCLAIMER
    }

    /// Render the canonical compact JSON flags object with all twelve keys in exact §S12 order,
    /// all set to `false`.
    #[must_use]
    pub fn to_canonical_json(&self) -> String {
        let mut out = String::with_capacity(420);
        out.push('{');
        for (idx, (key, val)) in self.entries().iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(key);
            out.push_str("\":");
            out.push_str(if *val { "true" } else { "false" });
        }
        out.push('}');
        out
    }

    /// Domain-separated BLAKE3 digest of the canonical 12-flag JSON object.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let json = self.to_canonical_json();
        let mut buf = Vec::with_capacity(NO_CLAIM_FLAGS_DIGEST_DOMAIN.len() + json.len());
        buf.extend_from_slice(NO_CLAIM_FLAGS_DIGEST_DOMAIN);
        buf.extend_from_slice(json.as_bytes());
        Digest32::blake3(&buf)
    }
}

impl Default for NoClaimFlags {
    fn default() -> Self {
        Self::ALL_FALSE
    }
}

/// Domain-separated BLAKE3 digest of [`CANONICAL_DISCLAIMER`].
#[must_use]
pub fn canonical_disclaimer_digest() -> Digest32 {
    let mut buf =
        Vec::with_capacity(NO_CLAIM_DISCLAIMER_DIGEST_DOMAIN.len() + CANONICAL_DISCLAIMER.len());
    buf.extend_from_slice(NO_CLAIM_DISCLAIMER_DIGEST_DOMAIN);
    buf.extend_from_slice(CANONICAL_DISCLAIMER.as_bytes());
    Digest32::blake3(&buf)
}

// ---------------------------------------------------------------------------
// Refusal / Error Types (490 NoClaimWording, 237 EnvelopeFlagViolation)
// ---------------------------------------------------------------------------

/// Structured reason for a `237 EnvelopeFlagViolation` (`G-ENV-1`, exit 8) refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagViolationReason {
    FlagNotFalse {
        key: String,
    },
    MissingKey {
        key: String,
    },
    UnknownKey {
        key: String,
    },
    DuplicateKey {
        key: String,
    },
    WrongKeyOrder {
        index: usize,
        expected: String,
        actual: String,
    },
    MissingFlagsObject,
    MalformedJson,
    GoldenDrift,
    LexiconRegistryInvalid,
}

impl FlagViolationReason {
    #[must_use]
    pub const fn kind_str(&self) -> &'static str {
        match self {
            Self::FlagNotFalse { .. } => "flag_not_false",
            Self::MissingKey { .. } => "missing_key",
            Self::UnknownKey { .. } => "unknown_key",
            Self::DuplicateKey { .. } => "duplicate_key",
            Self::WrongKeyOrder { .. } => "wrong_key_order",
            Self::MissingFlagsObject => "missing_flags_object",
            Self::MalformedJson => "malformed_json",
            Self::GoldenDrift => "golden_drift",
            Self::LexiconRegistryInvalid => "lexicon_registry_invalid",
        }
    }
}

/// Local refusal type for BD-029 carrying exact catalogue codes, exit codes, and fix text
/// (`490 NoClaimWording` exit 7; `237 EnvelopeFlagViolation` exit 8), adapted into
/// `fdcare_core::refusal::Refusal` by BD-054.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoClaimError {
    /// `FDCARE-REF-490` (`NoClaimWording`, exit 7, fix `"fdcare robot-docs lexicon"`).
    NoClaimWording {
        word_id: String,
        phrase: String,
        matched_text: String,
        byte_offset: usize,
        permitted: Vec<String>,
    },
    /// `FDCARE-REF-237` (`EnvelopeFlagViolation`, exit 8, fix `"output quarantined (G-ENV-1)"`).
    EnvelopeFlagViolation {
        reason: FlagViolationReason,
        detail: String,
    },
}

impl NoClaimError {
    /// Numeric catalogue refusal code (`490` or `237`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::NoClaimWording { .. } => REFUSAL_CODE_NO_CLAIM_WORDING,
            Self::EnvelopeFlagViolation { .. } => REFUSAL_CODE_ENVELOPE_FLAG_VIOLATION,
        }
    }

    /// Canonical refusal identifier (`"FDCARE-REF-490"` or `"FDCARE-REF-237"`).
    #[must_use]
    pub const fn refusal_id(&self) -> &'static str {
        match self {
            Self::NoClaimWording { .. } => "FDCARE-REF-490",
            Self::EnvelopeFlagViolation { .. } => "FDCARE-REF-237",
        }
    }

    /// Canonical refusal name (`"NoClaimWording"` or `"EnvelopeFlagViolation"`).
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NoClaimWording { .. } => "NoClaimWording",
            Self::EnvelopeFlagViolation { .. } => "EnvelopeFlagViolation",
        }
    }

    /// Process exit code from the refusal family (`7` for `490`, `8` for `237`).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::NoClaimWording { .. } => REFUSAL_EXIT_NO_CLAIM_WORDING,
            Self::EnvelopeFlagViolation { .. } => REFUSAL_EXIT_ENVELOPE_FLAG_VIOLATION,
        }
    }

    /// Actionable catalogue fix text.
    #[must_use]
    pub const fn fix_hint(&self) -> &'static str {
        match self {
            Self::NoClaimWording { .. } => REFUSAL_FIX_NO_CLAIM_WORDING,
            Self::EnvelopeFlagViolation { .. } => REFUSAL_FIX_ENVELOPE_FLAG_VIOLATION,
        }
    }

    /// Deterministic single-line JSON representation for structured audit logs (zero PII).
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("{\"ok\":false,\"refusal_code\":\"");
        out.push_str(self.refusal_id());
        out.push_str("\",\"code\":");
        out.push_str(&self.code().to_string());
        out.push_str(",\"name\":\"");
        out.push_str(self.name());
        out.push_str("\",\"exit_code\":");
        out.push_str(&self.exit_code().to_string());
        out.push_str(",\"refusal_fix\":\"");
        push_json_escaped(&mut out, self.fix_hint());
        out.push('"');
        match self {
            Self::NoClaimWording {
                word_id,
                phrase,
                byte_offset,
                permitted,
                ..
            } => {
                out.push_str(",\"word_id\":\"");
                push_json_escaped(&mut out, word_id);
                out.push_str("\",\"phrase\":\"");
                push_json_escaped(&mut out, phrase);
                out.push_str("\",\"byte_offset\":");
                out.push_str(&byte_offset.to_string());
                out.push_str(",\"permitted\":[");
                for (idx, p) in permitted.iter().enumerate() {
                    if idx > 0 {
                        out.push(',');
                    }
                    out.push('"');
                    push_json_escaped(&mut out, p);
                    out.push('"');
                }
                out.push(']');
            }
            Self::EnvelopeFlagViolation { reason, detail } => {
                out.push_str(",\"reason\":\"");
                out.push_str(reason.kind_str());
                out.push_str("\",\"detail\":\"");
                push_json_escaped(&mut out, detail);
                out.push('"');
            }
        }
        out.push('}');
        out
    }
}

impl fmt::Display for NoClaimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoClaimWording {
                word_id,
                phrase,
                byte_offset,
                ..
            } => write!(
                f,
                "FDCARE-REF-490 NoClaimWording (exit 7, word={word_id}, phrase='{phrase}', offset={byte_offset}): banned claim wording detected [fix: {REFUSAL_FIX_NO_CLAIM_WORDING}]"
            ),
            Self::EnvelopeFlagViolation { reason, detail } => write!(
                f,
                "FDCARE-REF-237 EnvelopeFlagViolation (exit 8, reason={}): {detail} [fix: {REFUSAL_FIX_ENVELOPE_FLAG_VIOLATION}]",
                reason.kind_str()
            ),
        }
    }
}

impl std::error::Error for NoClaimError {}

// ---------------------------------------------------------------------------
// G-ENV-1 Flags JSON Verifier (237 EnvelopeFlagViolation, exit 8)
// ---------------------------------------------------------------------------

/// Verify a serialized `flags` JSON object against `G-ENV-1` and `INV-ENV-1`.
///
/// Refuses with `237 EnvelopeFlagViolation` (exit 8) if:
/// - the input is malformed JSON or not a JSON object,
/// - any flag value is not literally JSON `false` (e.g. `true`, `"false"`, `0`, `null`),
/// - any of the 12 §S12 flag keys is missing,
/// - any extra/unknown key is present,
/// - any key is duplicated, or
/// - keys are not in exact §S12 order ([`NO_CLAIM_FLAG_KEYS`]).
pub fn verify_flags_json(flags_json: &str) -> Result<NoClaimFlags, NoClaimError> {
    let mut parser = StrictJsonScanner::new(flags_json);
    parser.skip_ws();
    let entries = parser.parse_flags_object()?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(NoClaimError::EnvelopeFlagViolation {
            reason: FlagViolationReason::MalformedJson,
            detail: format!("unexpected trailing characters at byte {}", parser.pos),
        });
    }

    let mut seen: BTreeSet<String> = BTreeSet::new();
    let known: BTreeSet<&str> = NO_CLAIM_FLAG_KEYS.iter().copied().collect();

    for (key, val_is_false) in &entries {
        if !seen.insert(key.clone()) {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::DuplicateKey { key: key.clone() },
                detail: format!("duplicate flag key '{key}' in flags object"),
            });
        }
        if !known.contains(key.as_str()) {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::UnknownKey { key: key.clone() },
                detail: format!("unknown flag key '{key}' outside the 12 §S12 flags"),
            });
        }
        if !*val_is_false {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::FlagNotFalse { key: key.clone() },
                detail: format!("flag '{key}' is not literal boolean false (G-ENV-1)"),
            });
        }
    }

    for &required in &NO_CLAIM_FLAG_KEYS {
        if !seen.contains(required) {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MissingKey {
                    key: required.to_owned(),
                },
                detail: format!("missing required §S12 flag key '{required}'"),
            });
        }
    }

    for (idx, ((actual, _), &expected)) in entries.iter().zip(NO_CLAIM_FLAG_KEYS.iter()).enumerate()
    {
        if actual != expected {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::WrongKeyOrder {
                    index: idx,
                    expected: expected.to_owned(),
                    actual: actual.clone(),
                },
                detail: format!(
                    "flag key at index {idx} is '{actual}', expected '{expected}' (§S12 order)"
                ),
            });
        }
    }

    Ok(NoClaimFlags::ALL_FALSE)
}

/// Extract the top-level `"flags"` object from an `FMT-ENV-1` envelope JSON string and verify it
/// via [`verify_flags_json`], refusing missing/duplicate/tampered flags with `237` (exit 8).
pub fn verify_envelope_flags_json(envelope_json: &str) -> Result<NoClaimFlags, NoClaimError> {
    let mut parser = StrictJsonScanner::new(envelope_json);
    parser.skip_ws();
    let flags_slice = parser.extract_top_level_flags_slice()?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(NoClaimError::EnvelopeFlagViolation {
            reason: FlagViolationReason::MalformedJson,
            detail: format!("unexpected trailing characters at byte {}", parser.pos),
        });
    }
    let Some(raw_flags) = flags_slice else {
        return Err(NoClaimError::EnvelopeFlagViolation {
            reason: FlagViolationReason::MissingFlagsObject,
            detail: "envelope JSON is missing required top-level 'flags' object".to_owned(),
        });
    };
    verify_flags_json(raw_flags)
}

struct StrictJsonScanner<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> StrictJsonScanner<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), NoClaimError> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            Some(other) => Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MalformedJson,
                detail: format!(
                    "expected '{}' at byte {}, found byte 0x{other:02x}",
                    expected as char, self.pos
                ),
            }),
            None => Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MalformedJson,
                detail: format!(
                    "unexpected EOF expecting '{}' at byte {}",
                    expected as char, self.pos
                ),
            }),
        }
    }

    fn parse_string(&mut self) -> Result<String, NoClaimError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self.peek().ok_or_else(|| NoClaimError::EnvelopeFlagViolation {
                        reason: FlagViolationReason::MalformedJson,
                        detail: "unterminated escape in JSON string".to_owned(),
                    })?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code_unit = self.parse_hex_u16()?;
                            let scalar = if (0xD800..=0xDBFF).contains(&code_unit) {
                                // RFC 8259 UTF-16 surrogate pair: must be followed by \uDC00..=\uDFFF.
                                if self.pos + 2 > self.bytes.len()
                                    || self.bytes[self.pos] != b'\\'
                                    || self.bytes[self.pos + 1] != b'u'
                                {
                                    return Err(NoClaimError::EnvelopeFlagViolation {
                                        reason: FlagViolationReason::MalformedJson,
                                        detail: format!(
                                            "unpaired high UTF-16 surrogate U+{code_unit:04X} in JSON string"
                                        ),
                                    });
                                }
                                self.pos += 2;
                                let low = self.parse_hex_u16()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(NoClaimError::EnvelopeFlagViolation {
                                        reason: FlagViolationReason::MalformedJson,
                                        detail: format!(
                                            "invalid low UTF-16 surrogate U+{low:04X} after U+{code_unit:04X}"
                                        ),
                                    });
                                }
                                let combined = 0x10000
                                    + ((u32::from(code_unit - 0xD800)) << 10)
                                    + u32::from(low - 0xDC00);
                                char::from_u32(combined).ok_or_else(|| {
                                    NoClaimError::EnvelopeFlagViolation {
                                        reason: FlagViolationReason::MalformedJson,
                                        detail: format!("invalid combined Unicode scalar U+{combined:04X}"),
                                    }
                                })?
                            } else {
                                char::from_u32(u32::from(code_unit)).ok_or_else(|| {
                                    NoClaimError::EnvelopeFlagViolation {
                                        reason: FlagViolationReason::MalformedJson,
                                        detail: format!("invalid lone Unicode surrogate U+{code_unit:04X}"),
                                    }
                                })?
                            };
                            out.push(scalar);
                        }
                        other => {
                            return Err(NoClaimError::EnvelopeFlagViolation {
                                reason: FlagViolationReason::MalformedJson,
                                detail: format!("invalid escape '\\{}' in JSON string", other as char),
                            });
                        }
                    }
                }
                c if c < 0x20 => {
                    return Err(NoClaimError::EnvelopeFlagViolation {
                        reason: FlagViolationReason::MalformedJson,
                        detail: format!("unescaped control byte 0x{c:02x} in JSON string"),
                    });
                }
                c if c < 0x80 => {
                    out.push(c as char);
                    self.pos += 1;
                }
                _ => {
                    let ch = self.src[self.pos..].chars().next().ok_or_else(|| {
                        NoClaimError::EnvelopeFlagViolation {
                            reason: FlagViolationReason::MalformedJson,
                            detail: "invalid UTF-8 in JSON string".to_owned(),
                        }
                    })?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Err(NoClaimError::EnvelopeFlagViolation {
            reason: FlagViolationReason::MalformedJson,
            detail: "unterminated JSON string".to_owned(),
        })
    }

    fn parse_hex_u16(&mut self) -> Result<u16, NoClaimError> {
        if self.pos + 4 > self.bytes.len()
            || !self.src.is_char_boundary(self.pos)
            || !self.src.is_char_boundary(self.pos + 4)
        {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MalformedJson,
                detail: "truncated \\uXXXX escape in JSON string".to_owned(),
            });
        }
        let hex = &self.src[self.pos..self.pos + 4];
        let val = u16::from_str_radix(hex, 16).map_err(|_| NoClaimError::EnvelopeFlagViolation {
            reason: FlagViolationReason::MalformedJson,
            detail: format!("invalid \\u{hex} escape in JSON string"),
        })?;
        self.pos += 4;
        Ok(val)
    }

    fn skip_json_value(&mut self, depth: usize) -> Result<(), NoClaimError> {
        if depth > 64 {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MalformedJson,
                detail: "JSON nesting depth limit exceeded".to_owned(),
            });
        }
        self.skip_ws();
        match self.peek() {
            Some(b'"') => {
                let _ = self.parse_string()?;
                Ok(())
            }
            Some(b'{') => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.skip_ws();
                    let _ = self.parse_string()?;
                    self.skip_ws();
                    self.expect_byte(b':')?;
                    self.skip_json_value(depth + 1)?;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => {
                            return Err(NoClaimError::EnvelopeFlagViolation {
                                reason: FlagViolationReason::MalformedJson,
                                detail: format!("expected ',' or '}}' at byte {}", self.pos),
                            });
                        }
                    }
                }
            }
            Some(b'[') => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.skip_json_value(depth + 1)?;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => {
                            return Err(NoClaimError::EnvelopeFlagViolation {
                                reason: FlagViolationReason::MalformedJson,
                                detail: format!("expected ',' or ']' at byte {}", self.pos),
                            });
                        }
                    }
                }
            }
            Some(b't') if self.bytes[self.pos..].starts_with(b"true") => {
                self.pos += 4;
                Ok(())
            }
            Some(b'f') if self.bytes[self.pos..].starts_with(b"false") => {
                self.pos += 5;
                Ok(())
            }
            Some(b'n') if self.bytes[self.pos..].starts_with(b"null") => {
                self.pos += 4;
                Ok(())
            }
            Some(b'-' | b'0'..=b'9') => {
                if self.peek() == Some(b'-') {
                    self.pos += 1;
                }
                let start_digits = self.pos;
                while let Some(b'0'..=b'9') = self.peek() {
                    self.pos += 1;
                }
                if self.pos == start_digits {
                    return Err(NoClaimError::EnvelopeFlagViolation {
                        reason: FlagViolationReason::MalformedJson,
                        detail: format!("invalid number at byte {}", self.pos),
                    });
                }
                if self.peek() == Some(b'.') {
                    self.pos += 1;
                    let frac_start = self.pos;
                    while let Some(b'0'..=b'9') = self.peek() {
                        self.pos += 1;
                    }
                    if self.pos == frac_start {
                        return Err(NoClaimError::EnvelopeFlagViolation {
                            reason: FlagViolationReason::MalformedJson,
                            detail: format!("invalid fractional number at byte {}", self.pos),
                        });
                    }
                }
                if matches!(self.peek(), Some(b'e' | b'E')) {
                    self.pos += 1;
                    if matches!(self.peek(), Some(b'+' | b'-')) {
                        self.pos += 1;
                    }
                    let exp_start = self.pos;
                    while let Some(b'0'..=b'9') = self.peek() {
                        self.pos += 1;
                    }
                    if self.pos == exp_start {
                        return Err(NoClaimError::EnvelopeFlagViolation {
                            reason: FlagViolationReason::MalformedJson,
                            detail: format!("invalid exponent at byte {}", self.pos),
                        });
                    }
                }
                Ok(())
            }
            _ => Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MalformedJson,
                detail: format!("unexpected JSON token at byte {}", self.pos),
            }),
        }
    }

    fn parse_flags_object(&mut self) -> Result<Vec<(String, bool)>, NoClaimError> {
        self.expect_byte(b'{')?;
        self.skip_ws();
        let mut out = Vec::with_capacity(NO_CLAIM_FLAG_COUNT);
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(out);
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            self.skip_ws();
            let val_start = self.pos;
            self.skip_json_value(0)?;
            let raw_val = self.src[val_start..self.pos].trim();
            out.push((key, raw_val == "false"));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(out);
                }
                _ => {
                    return Err(NoClaimError::EnvelopeFlagViolation {
                        reason: FlagViolationReason::MalformedJson,
                        detail: format!("expected ',' or '}}' in flags object at byte {}", self.pos),
                    });
                }
            }
        }
    }

    fn extract_top_level_flags_slice(&mut self) -> Result<Option<&'a str>, NoClaimError> {
        self.expect_byte(b'{')?;
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(None);
        }
        let mut found: Option<&'a str> = None;
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            self.skip_ws();
            let val_start = self.pos;
            self.skip_json_value(0)?;
            let val_end = self.pos;
            if key == "flags" {
                if found.is_some() {
                    return Err(NoClaimError::EnvelopeFlagViolation {
                        reason: FlagViolationReason::DuplicateKey {
                            key: "flags".to_owned(),
                        },
                        detail: "duplicate top-level 'flags' key in envelope JSON".to_owned(),
                    });
                }
                found = Some(&self.src[val_start..val_end]);
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(found);
                }
                _ => {
                    return Err(NoClaimError::EnvelopeFlagViolation {
                        reason: FlagViolationReason::MalformedJson,
                        detail: format!(
                            "expected ',' or '}}' in envelope object at byte {}",
                            self.pos
                        ),
                    });
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// No-Claim Lexicon Matcher (`G-NOCLAIM-DC`, refusal 490)
// ---------------------------------------------------------------------------

/// Classification of an explicitly exempted text span (§11.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExemptClass {
    /// Exact verbatim [`CANONICAL_DISCLAIMER`].
    CanonicalDisclaimer,
    /// Exact one of the 12 [`NO_CLAIM_FLAG_KEYS`].
    FlagKey,
    /// Typed identifier (`FDCARE-REF-490`, `ACT-...`, `ED-...`, `C-...`, `cas:blake3:...`, etc.).
    TypedIdentifier,
    /// Explicitly demarcated untrusted payload (`TextSegment::QuotedUntrusted` or JSON
    /// `"x-fdcare-untrusted": <value>`).
    QuotedUntrustedPayload,
    /// Allowlisted technical verification phrase (`"digest verified"`, etc.).
    AllowlistedTechnicalPhrase,
}

impl ExemptClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CanonicalDisclaimer => "canonical_disclaimer",
            Self::FlagKey => "flag_key",
            Self::TypedIdentifier => "typed_identifier",
            Self::QuotedUntrustedPayload => "quoted_untrusted_payload",
            Self::AllowlistedTechnicalPhrase => "allowlisted_technical_phrase",
        }
    }
}

/// Record of an exempt span observed during a lexicon scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExemptHit {
    pub class: ExemptClass,
    pub start: usize,
    pub end: usize,
}

/// Caller-classified text segment for structured system-authored vs quoted-untrusted checking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSegment<'a> {
    /// System-authored or agent-drafted staff text checked by `G-NOCLAIM-DC`.
    SystemAuthored(&'a str),
    /// Quoted untrusted external/family payload exempted under §11.5 (`x-fdcare-untrusted`).
    QuotedUntrusted(&'a str),
}

/// One concrete banned-phrase hit returned by [`NoClaimLexicon::check_text_all`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexiconViolation {
    pub word_id: String,
    pub phrase: String,
    pub matched_text: String,
    pub byte_offset: usize,
    pub byte_end: usize,
    pub permitted: Vec<String>,
}

impl LexiconViolation {
    /// Convert this hit into a `490 NoClaimWording` (exit 7) refusal.
    #[must_use]
    pub fn into_error(self) -> NoClaimError {
        NoClaimError::NoClaimWording {
            word_id: self.word_id,
            phrase: self.phrase,
            matched_text: self.matched_text,
            byte_offset: self.byte_offset,
            permitted: self.permitted,
        }
    }
}

/// Structured audit receipt emitted when `G-NOCLAIM-DC` passes cleanly (zero PII).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexiconCheckReceipt {
    pub lexicon_digest: Digest32,
    pub text_digest: Digest32,
    pub words_checked: usize,
    pub exempt_hits: Vec<ExemptHit>,
}

impl LexiconCheckReceipt {
    /// Deterministic single-line JSON audit record (ids and digests only; zero PII).
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(220);
        out.push_str("{\"ok\":true,\"guard\":\"G-NOCLAIM-DC\",\"lexicon_digest\":\"");
        out.push_str(&self.lexicon_digest.to_hex());
        out.push_str("\",\"text_digest\":\"");
        out.push_str(&self.text_digest.to_hex());
        out.push_str("\",\"words_checked\":");
        out.push_str(&self.words_checked.to_string());
        out.push_str(",\"exempt_count\":");
        out.push_str(&self.exempt_hits.len().to_string());
        out.push('}');
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CompiledWord {
    row: NoClaimWordRow,
    tokens: Vec<String>,
}

/// Compiled, immutable no-claim banned-wording lexicon loaded from `registries/no_claim_words.toml`.
///
/// Matches banned phrases in linear time $O(N)$ using normalized whole-word tokens with Unicode
/// confusable & zero-width folding (zero regex, zero backtracking blowup).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoClaimLexicon {
    registry_digest: Digest32,
    words: Vec<CompiledWord>,
}

impl NoClaimLexicon {
    /// Parse `registries/no_claim_words.toml`, verify `[meta].digest` against
    /// `fdcare_core::registry::canonical_digest`, and compile all active entries for
    /// `active_milestone`.
    pub fn from_registry_toml(
        toml_str: &str,
        active_milestone: Milestone,
    ) -> Result<Self, NoClaimError> {
        let doc = parse_toml(toml_str).map_err(|e| NoClaimError::EnvelopeFlagViolation {
            reason: FlagViolationReason::LexiconRegistryInvalid,
            detail: format!("failed to parse no_claim_words.toml: {e}"),
        })?;
        let computed = canonical_digest(&doc);
        let declared = doc
            .get("meta")
            .and_then(TomlValue::as_table)
            .and_then(|m| m.get("digest"))
            .and_then(TomlValue::as_str)
            .unwrap_or("");
        if declared != computed.to_hex() {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::LexiconRegistryInvalid,
                detail: format!(
                    "no_claim_words.toml [meta].digest mismatch: declared='{declared}', computed='{}'",
                    computed.to_hex()
                ),
            });
        }
        let rows = load_no_claim_words(&doc, active_milestone).map_err(|e| {
            NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::LexiconRegistryInvalid,
                detail: format!("failed to load active no_claim_words rows: {e}"),
            }
        })?;
        Self::from_rows(rows, computed)
    }

    /// Compile an explicit list of [`NoClaimWordRow`] entries with their registry digest.
    pub fn from_rows(
        rows: Vec<NoClaimWordRow>,
        registry_digest: Digest32,
    ) -> Result<Self, NoClaimError> {
        if rows.is_empty() {
            return Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::LexiconRegistryInvalid,
                detail: "no_claim_words lexicon must contain at least one active banned phrase"
                    .to_owned(),
            });
        }
        let mut compiled = Vec::with_capacity(rows.len());
        for row in rows {
            let tokens = tokenize_phrase_pattern(&row.phrase);
            if tokens.is_empty() {
                return Err(NoClaimError::EnvelopeFlagViolation {
                    reason: FlagViolationReason::LexiconRegistryInvalid,
                    detail: format!(
                        "lexicon entry '{}' has empty normalized phrase '{}'",
                        row.id, row.phrase
                    ),
                });
            }
            compiled.push(CompiledWord { row, tokens });
        }
        // Sort longest multi-word phrases first (ties broken deterministically by id) so more
        // specific phrases such as `GAAP-compliant` or `authorized for cremation` are reported
        // before shorter single-word prefixes (`compliant`, `authorized`).
        compiled.sort_by(|a, b| {
            b.tokens
                .len()
                .cmp(&a.tokens.len())
                .then_with(|| a.row.id.cmp(&b.row.id))
        });
        Ok(Self {
            registry_digest,
            words: compiled,
        })
    }

    /// Canonical BLAKE3 digest of the source `registries/no_claim_words.toml` registry.
    #[must_use]
    pub const fn registry_digest(&self) -> Digest32 {
        self.registry_digest
    }

    /// Number of active banned phrases in this lexicon.
    #[must_use]
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// True if the lexicon contains zero entries (never true for a constructed lexicon).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Return all active lexicon rows in canonical `id` order (`nc-01`..`nc-14`).
    #[must_use]
    pub fn rows_in_id_order(&self) -> Vec<&NoClaimWordRow> {
        let mut rows: Vec<&NoClaimWordRow> = self.words.iter().map(|c| &c.row).collect();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        rows
    }

    /// Check system-authored text against `G-NOCLAIM-DC`, returning `Ok(LexiconCheckReceipt)` or
    /// the first `490 NoClaimWording` refusal.
    pub fn check_text(&self, text: &str) -> Result<LexiconCheckReceipt, NoClaimError> {
        self.check_segments(&[TextSegment::SystemAuthored(text)])
    }

    /// Return every banned-phrase violation in `text`, ordered by byte offset.
    #[must_use]
    pub fn check_text_all(&self, text: &str) -> Vec<LexiconViolation> {
        self.check_segments_all(&[TextSegment::SystemAuthored(text)])
    }

    /// Check classified system-authored and quoted-untrusted segments against `G-NOCLAIM-DC`.
    pub fn check_segments(
        &self,
        segments: &[TextSegment<'_>],
    ) -> Result<LexiconCheckReceipt, NoClaimError> {
        let mut exempt_hits = Vec::new();
        let mut violations = Vec::new();
        let mut hasher_input = Vec::new();
        hasher_input.extend_from_slice(NO_CLAIM_TEXT_DIGEST_DOMAIN);

        let mut base_offset = 0usize;
        for seg in segments {
            match *seg {
                TextSegment::QuotedUntrusted(s) => {
                    hasher_input.push(b'U');
                    hasher_input.extend_from_slice(&(s.len() as u64).to_le_bytes());
                    hasher_input.extend_from_slice(s.as_bytes());
                    exempt_hits.push(ExemptHit {
                        class: ExemptClass::QuotedUntrustedPayload,
                        start: base_offset,
                        end: base_offset + s.len(),
                    });
                    base_offset += s.len();
                }
                TextSegment::SystemAuthored(s) => {
                    hasher_input.push(b'S');
                    hasher_input.extend_from_slice(&(s.len() as u64).to_le_bytes());
                    hasher_input.extend_from_slice(s.as_bytes());
                    self.scan_system_text(s, base_offset, &mut exempt_hits, &mut violations);
                    base_offset += s.len();
                }
            }
        }

        if let Some(first) = violations.into_iter().next() {
            return Err(first.into_error());
        }

        Ok(LexiconCheckReceipt {
            lexicon_digest: self.registry_digest,
            text_digest: Digest32::blake3(&hasher_input),
            words_checked: self.words.len(),
            exempt_hits,
        })
    }

    /// Return every banned-phrase violation across all `SystemAuthored` segments.
    #[must_use]
    pub fn check_segments_all(&self, segments: &[TextSegment<'_>]) -> Vec<LexiconViolation> {
        let mut exempt_hits = Vec::new();
        let mut violations = Vec::new();
        let mut base_offset = 0usize;
        for seg in segments {
            match *seg {
                TextSegment::QuotedUntrusted(s) => {
                    base_offset += s.len();
                }
                TextSegment::SystemAuthored(s) => {
                    self.scan_system_text(s, base_offset, &mut exempt_hits, &mut violations);
                    base_offset += s.len();
                }
            }
        }
        violations
    }

    fn scan_system_text(
        &self,
        text: &str,
        base_offset: usize,
        exempt_hits: &mut Vec<ExemptHit>,
        violations: &mut Vec<LexiconViolation>,
    ) {
        if text.is_empty() {
            return;
        }

        // 1. Identify exact exempt byte ranges within `text` BEFORE tokenization:
        //    - verbatim CANONICAL_DISCLAIMER
        //    - valid JSON object `"x-fdcare-untrusted": <json-value>` payloads
        //    - exact whole-identifier 12 §S12 flag keys (`execution_authorized`, etc.)
        //    - typed FDC identifiers (`FDCARE-REF-490`, `ACT-AUTHORIZED-001`, `ACT_AUTHORIZED_001`,
        //      `ED-US-TX-2026-V1`, `cas:blake3:...`, etc.)
        let mut masked_ranges: Vec<(usize, usize)> = Vec::new();
        find_exact_substring_ranges(
            text,
            CANONICAL_DISCLAIMER,
            ExemptClass::CanonicalDisclaimer,
            base_offset,
            exempt_hits,
            &mut masked_ranges,
        );
        find_json_untrusted_ranges(text, base_offset, exempt_hits, &mut masked_ranges);
        find_flag_key_ranges(text, base_offset, exempt_hits, &mut masked_ranges);
        find_typed_identifier_ranges(text, base_offset, exempt_hits, &mut masked_ranges);

        // 2. Tokenize unmasked spans with Unicode confusable normalization and clause breaks.
        //    Underscores and hyphens act as word separators so `fully_funded` / `GAAP_compliant`
        //    cannot evade `G-NOCLAIM-DC`, while flag keys and typed identifiers are already masked.
        let tokens = tokenize_system_text(text, &masked_ranges);

        // 3. Mark remaining token-level exemptions:
        //    - pure hex digests (>= 32 hex chars)
        //    - allowlisted technical phrases (`digest verified`, etc.)
        let mut token_exempt = vec![false; tokens.len()];
        for (idx, tok) in tokens.iter().enumerate() {
            let raw_slice = &text[tok.byte_start..tok.byte_end];
            if is_hex_digest_token(raw_slice) {
                token_exempt[idx] = true;
                exempt_hits.push(ExemptHit {
                    class: ExemptClass::TypedIdentifier,
                    start: base_offset + tok.byte_start,
                    end: base_offset + tok.byte_end,
                });
            }
        }

        // Allowlisted multi-word technical phrases (`digest verified`, etc.).
        for &allowed in ALLOWLISTED_TECHNICAL_PHRASES {
            let pat = tokenize_phrase_pattern(allowed);
            if pat.is_empty() || tokens.len() < pat.len() {
                continue;
            }
            for start in 0..=tokens.len() - pat.len() {
                if slice_matches_phrase(&tokens[start..start + pat.len()], &pat) {
                    for slot in &mut token_exempt[start..start + pat.len()] {
                        *slot = true;
                    }
                    exempt_hits.push(ExemptHit {
                        class: ExemptClass::AllowlistedTechnicalPhrase,
                        start: base_offset + tokens[start].byte_start,
                        end: base_offset + tokens[start + pat.len() - 1].byte_end,
                    });
                }
            }
        }

        // 4. Match every compiled banned phrase (longest-first so overlapping hits like
        //    `GAAP-compliant` or `authorized for cremation` claim their span cleanly).
        let mut claimed = vec![false; tokens.len()];
        let mut local_hits: Vec<LexiconViolation> = Vec::new();
        for compiled in &self.words {
            let plen = compiled.tokens.len();
            if tokens.len() < plen {
                continue;
            }
            for start in 0..=tokens.len() - plen {
                if token_exempt[start..start + plen].iter().any(|&e| e)
                    || claimed[start..start + plen].iter().any(|&c| c)
                {
                    continue;
                }
                if slice_matches_phrase(&tokens[start..start + plen], &compiled.tokens) {
                    for slot in &mut claimed[start..start + plen] {
                        *slot = true;
                    }
                    let byte_start = tokens[start].byte_start;
                    let byte_end = tokens[start + plen - 1].byte_end;
                    local_hits.push(LexiconViolation {
                        word_id: compiled.row.id.clone(),
                        phrase: compiled.row.phrase.clone(),
                        matched_text: text[byte_start..byte_end].to_owned(),
                        byte_offset: base_offset + byte_start,
                        byte_end: base_offset + byte_end,
                        permitted: compiled.row.permitted.clone(),
                    });
                }
            }
        }

        local_hits.sort_by(|a, b| {
            a.byte_offset
                .cmp(&b.byte_offset)
                .then_with(|| a.word_id.cmp(&b.word_id))
        });
        violations.extend(local_hits);
    }
}

// ---------------------------------------------------------------------------
// Golden: `golden:flags-false` Generator & Drift Verifier
// ---------------------------------------------------------------------------

/// Structured `golden:flags-false` record capturing inputs, source digests, canonical 12-flag
/// serialization, canonical disclaimer, and lexicon phrases derived from the real lexicon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagsFalseGolden {
    pub schema: String,
    pub lexicon_registry_digest: Digest32,
    pub flags_digest: Digest32,
    pub disclaimer_digest: Digest32,
    pub golden_digest: Digest32,
    pub canonical_json: String,
}

/// Generate the deterministic `golden:flags-false` JSON directly from the real [`NoClaimLexicon`].
#[must_use]
pub fn generate_flags_false_golden(lexicon: &NoClaimLexicon) -> FlagsFalseGolden {
    let flags = NoClaimFlags::ALL_FALSE;
    let flags_digest = flags.digest();
    let disclaimer_digest = canonical_disclaimer_digest();
    let rows = lexicon.rows_in_id_order();

    let mut body = String::with_capacity(4096);
    body.push_str("{\n");
    body.push_str("  \"golden_id\": \"golden:flags-false\",\n");
    body.push_str("  \"schema\": \"");
    body.push_str(FLAGS_FALSE_GOLDEN_SCHEMA);
    body.push_str("\",\n");
    body.push_str("  \"owner\": \"§11.5\",\n");
    body.push_str("  \"inputs\": {\n");
    body.push_str("    \"lexicon_path\": \"");
    body.push_str(NO_CLAIM_WORDS_RELPATH);
    body.push_str("\",\n");
    body.push_str("    \"lexicon_registry_digest\": \"");
    body.push_str(&lexicon.registry_digest().to_hex());
    body.push_str("\",\n");
    body.push_str("    \"lexicon_word_count\": ");
    body.push_str(&rows.len().to_string());
    body.push_str(",\n");
    body.push_str("    \"lexicon_word_ids\": [");
    for (idx, row) in rows.iter().enumerate() {
        if idx > 0 {
            body.push_str(", ");
        }
        body.push('"');
        push_json_escaped(&mut body, &row.id);
        body.push('"');
    }
    body.push_str("],\n");
    body.push_str("    \"flag_count\": 12,\n");
    body.push_str("    \"flags_digest\": \"");
    body.push_str(&flags_digest.to_hex());
    body.push_str("\",\n");
    body.push_str("    \"disclaimer_digest\": \"");
    body.push_str(&disclaimer_digest.to_hex());
    body.push_str("\"\n");
    body.push_str("  },\n");
    body.push_str("  \"flags\": ");
    body.push_str(&flags.to_canonical_json());
    body.push_str(",\n");
    body.push_str("  \"flag_specs\": [\n");
    for (idx, spec) in NO_CLAIM_FLAG_SPECS.iter().enumerate() {
        body.push_str("    {\"key\": \"");
        push_json_escaped(&mut body, spec.key);
        body.push_str("\", \"never_asserts\": \"");
        push_json_escaped(&mut body, spec.never_asserts);
        body.push_str("\", \"who_may_assert\": \"");
        push_json_escaped(&mut body, spec.who_may_assert);
        body.push_str("\"}");
        if idx + 1 < NO_CLAIM_FLAG_SPECS.len() {
            body.push(',');
        }
        body.push('\n');
    }
    body.push_str("  ],\n");
    body.push_str("  \"disclaimer\": \"");
    push_json_escaped(&mut body, CANONICAL_DISCLAIMER);
    body.push_str("\",\n");
    body.push_str("  \"banned_phrases\": [\n");
    for (idx, row) in rows.iter().enumerate() {
        body.push_str("    {\"id\": \"");
        push_json_escaped(&mut body, &row.id);
        body.push_str("\", \"phrase\": \"");
        push_json_escaped(&mut body, &row.phrase);
        body.push_str("\", \"permitted\": [");
        for (p_idx, perm) in row.permitted.iter().enumerate() {
            if p_idx > 0 {
                body.push_str(", ");
            }
            body.push('"');
            push_json_escaped(&mut body, perm);
            body.push('"');
        }
        body.push_str("]}");
        if idx + 1 < rows.len() {
            body.push(',');
        }
        body.push('\n');
    }
    body.push_str("  ],\n");
    body.push_str("  \"allowlisted_technical_phrases\": [");
    for (idx, phrase) in ALLOWLISTED_TECHNICAL_PHRASES.iter().enumerate() {
        if idx > 0 {
            body.push_str(", ");
        }
        body.push('"');
        push_json_escaped(&mut body, phrase);
        body.push('"');
    }
    body.push_str("],\n");

    let mut digest_preimage =
        Vec::with_capacity(FLAGS_FALSE_GOLDEN_DIGEST_DOMAIN.len() + body.len());
    digest_preimage.extend_from_slice(FLAGS_FALSE_GOLDEN_DIGEST_DOMAIN);
    digest_preimage.extend_from_slice(body.as_bytes());
    let golden_digest = Digest32::blake3(&digest_preimage);

    body.push_str("  \"golden_digest\": \"");
    body.push_str(&golden_digest.to_hex());
    body.push_str("\"\n}\n");

    FlagsFalseGolden {
        schema: FLAGS_FALSE_GOLDEN_SCHEMA.to_owned(),
        lexicon_registry_digest: lexicon.registry_digest(),
        flags_digest,
        disclaimer_digest,
        golden_digest,
        canonical_json: body,
    }
}

/// Render the canonical `golden:flags-false` JSON directly from `lexicon`.
#[must_use]
pub fn render_flags_false_golden_json(lexicon: &NoClaimLexicon) -> String {
    generate_flags_false_golden(lexicon).canonical_json
}

/// Verify that a checked-in `golden:flags-false` JSON artifact matches the real `lexicon`
/// byte-for-byte AND that its embedded `"flags"` object passes [`verify_envelope_flags_json`].
///
/// Any drift (changed flag, changed disclaimer, changed lexicon phrase, or tampered digest)
/// fails closed with `237 EnvelopeFlagViolation` (exit 8).
pub fn verify_flags_false_golden(
    lexicon: &NoClaimLexicon,
    golden_json: &str,
) -> Result<Digest32, NoClaimError> {
    let _ = verify_envelope_flags_json(golden_json)?;
    let expected = generate_flags_false_golden(lexicon);
    if golden_json != expected.canonical_json {
        return Err(NoClaimError::EnvelopeFlagViolation {
            reason: FlagViolationReason::GoldenDrift,
            detail: format!(
                "golden:flags-false drifted from real lexicon (expected digest {})",
                expected.golden_digest.to_hex()
            ),
        });
    }
    Ok(expected.golden_digest)
}

// ---------------------------------------------------------------------------
// Normalization, Tokenization & Exemption Helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct NormToken {
    norm: String,
    byte_start: usize,
    byte_end: usize,
    /// True if a hard clause terminator (`.`, `!`, `?`, `;`, `\n`, or masked range) occurred
    /// strictly between the previous token and this token.
    clause_break_before: bool,
}

fn slice_matches_phrase(window: &[NormToken], pattern: &[String]) -> bool {
    if window.len() != pattern.len() {
        return false;
    }
    for (idx, (tok, pat)) in window.iter().zip(pattern.iter()).enumerate() {
        if idx > 0 && tok.clause_break_before {
            return false;
        }
        if tok.norm != *pat {
            return false;
        }
    }
    true
}

/// Normalize a phrase pattern from `registries/no_claim_words.toml` into lowercase ASCII tokens.
fn tokenize_phrase_pattern(phrase: &str) -> Vec<String> {
    tokenize_system_text(phrase, &[])
        .into_iter()
        .map(|t| t.norm)
        .collect()
}

/// Normalize a single Unicode scalar into zero-width skip, ASCII word piece(s), clause break,
/// or ordinary separator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharClass {
    IgnoreZeroWidth,
    WordChar(char),
    WordLigature(char, char),
    ClauseBreak,
    Separator,
}

fn classify_and_normalize_char(ch: char) -> CharClass {
    // 1. Strip invisible/zero-width evasion characters inside words.
    if matches!(
        ch,
        '\u{00AD}' // soft hyphen
            | '\u{034F}' // combining grapheme joiner
            | '\u{200B}' // zero-width space
            | '\u{200C}' // ZWNJ
            | '\u{200D}' // ZWJ
            | '\u{2060}' // word joiner
            | '\u{FEFF}' // BOM / ZWNBSP
    ) {
        return CharClass::IgnoreZeroWidth;
    }

    // 2. Fullwidth ASCII forms (U+FF01..=U+FF5E) -> standard ASCII.
    let c = if ('\u{FF01}'..='\u{FF5E}').contains(&ch) {
        char::from_u32((ch as u32) - 0xFEE0).unwrap_or(ch)
    } else {
        ch
    };

    // 3. Standard ASCII fast path (`_` acts as word separator so `fully_funded` / `GAAP_compliant`
    //    cannot evade `G-NOCLAIM-DC`; flag keys and typed identifiers are masked before tokenization).
    if c.is_ascii() {
        return if c.is_ascii_alphanumeric() {
            CharClass::WordChar(c.to_ascii_lowercase())
        } else if matches!(c, '.' | '!' | '?' | ';' | '\n' | '\r') {
            CharClass::ClauseBreak
        } else {
            CharClass::Separator
        };
    }

    // 4. Unicode ligatures.
    match c {
        '\u{FB00}' => return CharClass::WordLigature('f', 'f'),
        '\u{FB01}' => return CharClass::WordLigature('f', 'i'),
        '\u{FB02}' => return CharClass::WordLigature('f', 'l'),
        _ => {}
    }

    // 5. Common Cyrillic, Greek, and Latin-diacritic confusables -> ASCII lowercase.
    let mapped = match c {
        // Cyrillic homoglyphs
        'а' | 'А' => Some('a'),
        'в' | 'В' => Some('b'),
        'с' | 'С' => Some('c'),
        'е' | 'Е' => Some('e'),
        'н' | 'Н' => Some('h'),
        'і' | 'І' | 'ї' | 'Ї' => Some('i'),
        'ј' | 'Ј' => Some('j'),
        'к' | 'К' => Some('k'),
        'м' | 'М' => Some('m'),
        'о' | 'О' => Some('o'),
        'р' | 'Р' => Some('p'),
        'т' | 'Т' => Some('t'),
        'у' | 'У' => Some('y'),
        'х' | 'Х' => Some('x'),
        'ѕ' | 'Ѕ' => Some('s'),
        // Greek homoglyphs
        'α' | 'Α' => Some('a'),
        'β' | 'Β' => Some('b'),
        'ε' | 'Ε' => Some('e'),
        'ζ' | 'Ζ' => Some('z'),
        'η' | 'Η' => Some('h'),
        'ι' | 'Ι' => Some('i'),
        'κ' | 'Κ' => Some('k'),
        'μ' | 'Μ' => Some('m'),
        'ν' | 'Ν' => Some('n'),
        'ο' | 'Ο' => Some('o'),
        'ρ' | 'Ρ' => Some('p'),
        'τ' | 'Τ' => Some('t'),
        'υ' | 'Υ' => Some('u'),
        'χ' | 'Χ' => Some('x'),
        // Latin diacritics
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' | 'Ā' => {
            Some('a')
        }
        'ç' | 'ć' | 'č' | 'Ç' | 'Ć' | 'Č' => Some('c'),
        'ď' | 'đ' | 'Ď' | 'Đ' => Some('d'),
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' | 'É' | 'È' | 'Ê' | 'Ë' | 'Ē' | 'Ę' | 'Ě' => {
            Some('e')
        }
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ı' | 'Í' | 'Ì' | 'Î' | 'Ï' | 'Ī' | 'İ' => Some('i'),
        'ł' | 'Ł' => Some('l'),
        'ñ' | 'ń' | 'ň' | 'Ñ' | 'Ń' | 'Ň' => Some('n'),
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' | 'Ø' | 'Ō' => {
            Some('o')
        }
        'ŕ' | 'ř' | 'Ŕ' | 'Ř' => Some('r'),
        'ś' | 'š' | 'ş' | 'Ś' | 'Š' | 'Ş' => Some('s'),
        'ť' | 'ţ' | 'Ť' | 'Ţ' => Some('t'),
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'Ú' | 'Ù' | 'Û' | 'Ü' | 'Ū' | 'Ů' => Some('u'),
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => Some('y'),
        'ź' | 'ż' | 'ž' | 'Ź' | 'Ż' | 'Ž' => Some('z'),
        _ => None,
    };

    if let Some(ascii) = mapped {
        return CharClass::WordChar(ascii);
    }

    // Unicode combining diacritical marks following a base letter: ignore so `c\u{0301}ompliant`
    // cannot break the word token.
    if ('\u{0300}'..='\u{036F}').contains(&c) {
        return CharClass::IgnoreZeroWidth;
    }

    // Unicode hyphens/dashes and whitespace act as separators; CJK/fullwidth sentence stops break clauses.
    if matches!(c, '\u{3002}' | '\u{FF0E}' | '\u{FF01}' | '\u{FF1F}' | '\u{FF1B}') {
        return CharClass::ClauseBreak;
    }
    if c.is_alphanumeric() {
        let lower = c.to_lowercase().next().unwrap_or(c);
        return CharClass::WordChar(lower);
    }
    CharClass::Separator
}

fn tokenize_system_text(text: &str, masked_ranges: &[(usize, usize)]) -> Vec<NormToken> {
    let mut raw_masks = masked_ranges.to_vec();
    raw_masks.sort_by_key(|&(s, e)| (s, e));
    let mut sorted_masks: Vec<(usize, usize)> = Vec::with_capacity(raw_masks.len());
    for (s, e) in raw_masks {
        if s >= e {
            continue;
        }
        if let Some(last) = sorted_masks.last_mut()
            && s <= last.1
        {
            if e > last.1 {
                last.1 = e;
            }
        } else {
            sorted_masks.push((s, e));
        }
    }

    let mut tokens = Vec::new();
    let mut cur_norm = String::new();
    let mut cur_start: Option<usize> = None;
    let mut cur_end = 0usize;
    let mut clause_break_pending = false;

    let mut mask_idx = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        let char_end = byte_idx + ch.len_utf8();

        // Advance mask cursor past any masks that ended at or before `byte_idx`.
        while mask_idx < sorted_masks.len() && sorted_masks[mask_idx].1 <= byte_idx {
            mask_idx += 1;
        }
        if mask_idx < sorted_masks.len() && byte_idx >= sorted_masks[mask_idx].0 {
            // Inside a masked exempt range -> flush any open token and mark a clause boundary.
            if let Some(start) = cur_start.take() {
                tokens.push(NormToken {
                    norm: std::mem::take(&mut cur_norm),
                    byte_start: start,
                    byte_end: cur_end,
                    clause_break_before: clause_break_pending,
                });
            }
            clause_break_pending = true;
            continue;
        }

        match classify_and_normalize_char(ch) {
            CharClass::IgnoreZeroWidth => {
                if cur_start.is_some() {
                    cur_end = char_end;
                }
            }
            CharClass::WordChar(nc) => {
                if cur_start.is_none() {
                    cur_start = Some(byte_idx);
                }
                cur_norm.push(nc);
                cur_end = char_end;
            }
            CharClass::WordLigature(a, b) => {
                if cur_start.is_none() {
                    cur_start = Some(byte_idx);
                }
                cur_norm.push(a);
                cur_norm.push(b);
                cur_end = char_end;
            }
            CharClass::ClauseBreak => {
                if let Some(start) = cur_start.take() {
                    tokens.push(NormToken {
                        norm: std::mem::take(&mut cur_norm),
                        byte_start: start,
                        byte_end: cur_end,
                        clause_break_before: clause_break_pending,
                    });
                }
                clause_break_pending = true;
            }
            CharClass::Separator => {
                if let Some(start) = cur_start.take() {
                    tokens.push(NormToken {
                        norm: std::mem::take(&mut cur_norm),
                        byte_start: start,
                        byte_end: cur_end,
                        clause_break_before: clause_break_pending,
                    });
                    clause_break_pending = false;
                }
            }
        }
    }

    if let Some(start) = cur_start {
        tokens.push(NormToken {
            norm: cur_norm,
            byte_start: start,
            byte_end: cur_end,
            clause_break_before: clause_break_pending,
        });
    }

    tokens
}

fn find_exact_substring_ranges(
    text: &str,
    needle: &str,
    class: ExemptClass,
    base_offset: usize,
    exempt_hits: &mut Vec<ExemptHit>,
    masked_ranges: &mut Vec<(usize, usize)>,
) {
    if needle.is_empty() || text.len() < needle.len() {
        return;
    }
    let mut search_from = 0usize;
    while let Some(rel) = text[search_from..].find(needle) {
        let start = search_from + rel;
        let end = start + needle.len();
        masked_ranges.push((start, end));
        exempt_hits.push(ExemptHit {
            class,
            start: base_offset + start,
            end: base_offset + end,
        });
        search_from = end;
    }
}

/// Exempt valid JSON object `"x-fdcare-untrusted": <json-value>` payload spans inside envelopes.
///
/// Requires JSON object property delimiters (`{` or `,` before the key and `,` or `}` after the
/// value) so free-form prose cannot smuggle banned wording by typing `"x-fdcare-untrusted": ...`.
fn find_json_untrusted_ranges(
    text: &str,
    base_offset: usize,
    exempt_hits: &mut Vec<ExemptHit>,
    masked_ranges: &mut Vec<(usize, usize)>,
) {
    const KEY: &str = "\"x-fdcare-untrusted\"";
    let mut search_from = 0usize;
    while let Some(rel) = text[search_from..].find(KEY) {
        let key_start = search_from + rel;
        let after_key = key_start + KEY.len();
        let before_ok = text[..key_start]
            .trim_end()
            .as_bytes()
            .last()
            .is_some_and(|&b| b == b'{' || b == b',');
        if before_ok {
            let mut scanner = StrictJsonScanner::new(&text[after_key..]);
            scanner.skip_ws();
            if scanner.peek() == Some(b':') {
                scanner.pos += 1;
                scanner.skip_ws();
                let val_rel_start = scanner.pos;
                if scanner.skip_json_value(0).is_ok() {
                    let val_rel_end = scanner.pos;
                    scanner.skip_ws();
                    let after_ok = matches!(scanner.peek(), Some(b',' | b'}'));
                    if after_ok {
                        let start = after_key + val_rel_start;
                        let end = after_key + val_rel_end;
                        masked_ranges.push((start, end));
                        exempt_hits.push(ExemptHit {
                            class: ExemptClass::QuotedUntrustedPayload,
                            start: base_offset + start,
                            end: base_offset + end,
                        });
                        search_from = end;
                        continue;
                    }
                }
            }
        }
        search_from = after_key;
    }
}

/// Exempt exact whole-identifier occurrences of the 12 §S12 flag keys (`execution_authorized`,
/// etc.) before tokenization so `_` can safely act as a word separator everywhere else.
fn find_flag_key_ranges(
    text: &str,
    base_offset: usize,
    exempt_hits: &mut Vec<ExemptHit>,
    masked_ranges: &mut Vec<(usize, usize)>,
) {
    let bytes = text.as_bytes();
    for &key in &NO_CLAIM_FLAG_KEYS {
        let mut search_from = 0usize;
        while let Some(rel) = text[search_from..].find(key) {
            let start = search_from + rel;
            let end = start + key.len();
            let left_ok =
                start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
            let right_ok =
                end == bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
            if left_ok && right_ok {
                masked_ranges.push((start, end));
                exempt_hits.push(ExemptHit {
                    class: ExemptClass::FlagKey,
                    start: base_offset + start,
                    end: base_offset + end,
                });
            }
            search_from = end;
        }
    }
}

/// Exempt typed FDC identifiers containing hyphens, underscores, or colons
/// (e.g. `ACT-AUTHORIZED-001`, `ACT_AUTHORIZED_001`, `FDCARE-REF-490`, `ED-US-TX-2026-V1`,
/// `cas:blake3:<64hex>`) so separators inside typed IDs never split into false-positive hits.
fn find_typed_identifier_ranges(
    text: &str,
    base_offset: usize,
    exempt_hits: &mut Vec<ExemptHit>,
    masked_ranges: &mut Vec<(usize, usize)>,
) {
    const TYPED_PREFIXES: &[&str] = &[
        "FDCARE-REF-",
        "FDCARE_",
        "ACT-",
        "ACT_",
        "ED-",
        "ED_",
        "CELL-",
        "CELL_",
        "REF_",
        "CLAIM_",
        "WORLD_",
        "TENANT_",
        "UA-",
        "UA_",
        "GATE-",
        "GATE_",
        "FMT-",
        "FMT_",
        "INV-",
        "INV_",
        "ADR-",
        "ADR_",
        "BD_",
        "G_",
        "CAS_",
        "BLAKE3_",
        "SHA256_",
        "cas:blake3:",
        "blake3:",
        "sha256:",
    ];
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let left_ok = i == 0
            || !(bytes[i - 1].is_ascii_alphanumeric()
                || matches!(bytes[i - 1], b'-' | b'_' | b':'));
        if left_ok {
            let mut matched_prefix = None;
            for &prefix in TYPED_PREFIXES {
                if text[i..].starts_with(prefix) {
                    matched_prefix = Some(prefix);
                    break;
                }
            }
            if let Some(prefix) = matched_prefix {
                let mut j = i + prefix.len();
                let is_hash_prefix = prefix.ends_with(':');
                while j < bytes.len() {
                    let b = bytes[j];
                    let ok = if is_hash_prefix {
                        b.is_ascii_hexdigit()
                    } else {
                        b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_')
                    };
                    if ok {
                        j += 1;
                    } else {
                        break;
                    }
                }
                while j > i + prefix.len() && matches!(bytes[j - 1], b'-' | b'_') {
                    j -= 1;
                }
                let min_tail = if is_hash_prefix { 16 } else { 1 };
                let right_ok = j == bytes.len()
                    || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_');
                if j >= i + prefix.len() + min_tail && right_ok {
                    masked_ranges.push((i, j));
                    exempt_hits.push(ExemptHit {
                        class: ExemptClass::TypedIdentifier,
                        start: base_offset + i,
                        end: base_offset + j,
                    });
                    i = j;
                    continue;
                }
            }
        }
        let ch = text[i..].chars().next().unwrap_or('\0');
        i += ch.len_utf8().max(1);
    }
}

/// Return `true` when a standalone token is a pure hex digest (>= 32 hex chars).
fn is_hex_digest_token(raw: &str) -> bool {
    raw.len() >= 32 && raw.bytes().all(|b| b.is_ascii_hexdigit())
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
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
}

// ---------------------------------------------------------------------------
// Unit Tests (`unit:fdcare-claim::noclaim`)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_no_claim_words_toml() -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crates/")
            .parent()
            .expect("repo root")
            .join(NO_CLAIM_WORDS_RELPATH);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read '{}': {e}", path.display()))
    }

    fn live_lexicon() -> NoClaimLexicon {
        NoClaimLexicon::from_registry_toml(&repo_no_claim_words_toml(), Milestone::M0)
            .expect("registries/no_claim_words.toml must parse and pass digest check")
    }

    #[test]
    fn no_claim_flags_is_zero_sized_constant_false_in_exact_s12_order() {
        assert_eq!(std::mem::size_of::<NoClaimFlags>(), 0);
        let flags = NoClaimFlags::new();
        assert_eq!(flags, NoClaimFlags::ALL_FALSE);
        assert_eq!(flags, NoClaimFlags::default());
        assert_eq!(flags.entries().len(), 12);
        assert_eq!(flags.specs().len(), 12);
        assert_eq!(flags.disclaimer(), CANONICAL_DISCLAIMER);

        for (idx, ((k, v), &expected_key)) in flags
            .entries()
            .iter()
            .zip(NO_CLAIM_FLAG_KEYS.iter())
            .enumerate()
        {
            assert_eq!(*k, expected_key, "key order mismatch at index {idx}");
            assert!(!*v, "flag '{k}' must be constant false");
            assert_eq!(flags.specs()[idx].key, expected_key);
        }

        let canonical = flags.to_canonical_json();
        let expected_json = concat!(
            "{",
            "\"execution_authorized\":false,",
            "\"regulatory_compliance_claim\":false,",
            "\"identity_verification_claim\":false,",
            "\"custody_attestation_claim\":false,",
            "\"disposition_authorization_claim\":false,",
            "\"remains_release_claim\":false,",
            "\"trust_funding_claim\":false,",
            "\"care_fund_adequacy_claim\":false,",
            "\"consumer_disclosure_claim\":false,",
            "\"legal_requirement_statement\":false,",
            "\"inventory_saleability_claim\":false,",
            "\"financial_statement_claim\":false",
            "}"
        );
        assert_eq!(canonical, expected_json);
        assert_eq!(verify_flags_json(&canonical), Ok(NoClaimFlags::ALL_FALSE));
        assert_eq!(flags.digest().to_hex().len(), 64);
        assert_eq!(canonical_disclaimer_digest().to_hex().len(), 64);
    }

    #[test]
    fn verify_flags_json_rejects_true_missing_extra_duplicate_reordered_and_malformed() {
        let canonical = NoClaimFlags::ALL_FALSE.to_canonical_json();

        // 1. Every single flag flipped to true -> 237 EnvelopeFlagViolation (exit 8).
        for key in NO_CLAIM_FLAG_KEYS {
            let flipped = canonical.replacen(&format!("\"{key}\":false"), &format!("\"{key}\":true"), 1);
            let err = verify_flags_json(&flipped).expect_err("true flag must fail 237");
            assert_eq!(err.code(), 237);
            assert_eq!(err.refusal_id(), "FDCARE-REF-237");
            assert_eq!(err.exit_code(), 8);
            assert_eq!(err.fix_hint(), "output quarantined (G-ENV-1)");
            assert!(matches!(
                err,
                NoClaimError::EnvelopeFlagViolation {
                    reason: FlagViolationReason::FlagNotFalse { key: ref k },
                    ..
                } if k == key
            ));
            assert!(err.to_json().contains("\"refusal_code\":\"FDCARE-REF-237\""));
        }

        // 2. Non-boolean false values ("false", 0, null) -> 237.
        for bad_val in ["\"false\"", "0", "null", "[]", "{}"] {
            let bad = canonical.replacen(
                "\"execution_authorized\":false",
                &format!("\"execution_authorized\":{bad_val}"),
                1,
            );
            let err = verify_flags_json(&bad).expect_err("non-bool false must fail 237");
            assert_eq!(err.code(), 237);
            assert_eq!(err.exit_code(), 8);
        }

        // 3. Missing key -> 237 MissingKey.
        let missing = canonical.replacen("\"financial_statement_claim\":false", "", 1)
            .replacen(",}", "}", 1);
        let err = verify_flags_json(&missing).expect_err("missing key must fail 237");
        assert!(matches!(
            err,
            NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MissingKey { ref key },
                ..
            } if key == "financial_statement_claim"
        ));

        // 4. Extra unknown key -> 237 UnknownKey.
        let extra = canonical.replacen('}', ",\"extra_claim\":false}", 1);
        let err = verify_flags_json(&extra).expect_err("extra key must fail 237");
        assert!(matches!(
            err,
            NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::UnknownKey { ref key },
                ..
            } if key == "extra_claim"
        ));

        // 5. Duplicate key -> 237 DuplicateKey.
        let dup = canonical.replacen('}', ",\"execution_authorized\":false}", 1);
        let err = verify_flags_json(&dup).expect_err("duplicate key must fail 237");
        assert!(matches!(
            err,
            NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::DuplicateKey { ref key },
                ..
            } if key == "execution_authorized"
        ));

        // 6. Reordered keys -> 237 WrongKeyOrder.
        let reordered = canonical
            .replacen("\"execution_authorized\":false,\"regulatory_compliance_claim\":false",
                      "\"regulatory_compliance_claim\":false,\"execution_authorized\":false", 1);
        let err = verify_flags_json(&reordered).expect_err("reordered keys must fail 237");
        assert!(matches!(
            err,
            NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::WrongKeyOrder { index: 0, .. },
                ..
            }
        ));

        // 7. Malformed JSON & trailing tokens -> 237 MalformedJson.
        assert_eq!(
            verify_flags_json("not json").expect_err("malformed").code(),
            237
        );
        assert_eq!(
            verify_flags_json(&format!("{canonical} extra"))
                .expect_err("trailing")
                .code(),
            237
        );

        // 8. Envelope-level verification (valid, UTF-16 surrogate pair, unpaired surrogate, missing flags, duplicate flags, true flag).
        let env_ok = format!(
            "{{\"v\":\"1.0\",\"flags\":{canonical},\"data\":{{\"note\":\"ok \\uD83D\\uDE00\"}}}}"
        );
        assert_eq!(verify_envelope_flags_json(&env_ok), Ok(NoClaimFlags::ALL_FALSE));

        let env_bad_surrogate = format!(
            "{{\"v\":\"1.0\",\"flags\":{canonical},\"data\":{{\"note\":\"bad \\uD83D\"}}}}"
        );
        assert!(matches!(
            verify_envelope_flags_json(&env_bad_surrogate),
            Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MalformedJson,
                ..
            })
        ));

        let env_missing = "{\"v\":\"1.0\",\"data\":{}}";
        assert!(matches!(
            verify_envelope_flags_json(env_missing),
            Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::MissingFlagsObject,
                ..
            })
        ));

        let env_dup = format!("{{\"flags\":{canonical},\"flags\":{canonical}}}");
        assert!(matches!(
            verify_envelope_flags_json(&env_dup),
            Err(NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::DuplicateKey { ref key },
                ..
            }) if key == "flags"
        ));
    }

    #[test]
    fn lexicon_loads_14_words_from_registry_and_rejects_tampered_digest() {
        let lex = live_lexicon();
        assert_eq!(lex.len(), 14);
        assert!(!lex.is_empty());
        let rows = lex.rows_in_id_order();
        assert_eq!(rows.len(), 14);
        assert_eq!(rows[0].id, "nc-01");
        assert_eq!(rows[13].id, "nc-14");

        // Tampered digest must fail closed.
        let tampered = repo_no_claim_words_toml().replacen("digest = \"", "digest = \"00", 1);
        let err = NoClaimLexicon::from_registry_toml(&tampered, Milestone::M0)
            .expect_err("tampered digest must refuse");
        assert_eq!(err.code(), 237);

        // Empty row list must fail closed.
        let err_empty = NoClaimLexicon::from_rows(Vec::new(), Digest32::blake3(b"empty"))
            .expect_err("empty lexicon must refuse");
        assert_eq!(err_empty.code(), 237);
    }

    #[test]
    fn all_14_banned_phrases_caught_across_case_punctuation_and_confusables() {
        let lex = live_lexicon();
        let cases: &[(&str, &str)] = &[
            ("nc-01", "The facility is COMPLIANT!"),
            ("nc-02", "Records are in-compliance with local norms."),
            ("nc-03", "Preneed trust appears (Fully Funded)."),
            ("nc-04", "The escrow pool is adequately funded; review closed."),
            ("nc-05", "Care fund reserves are adequate for perpetual upkeep."),
            ("nc-06", "Decedent status: Identity Verified!"),
            ("nc-07", "We recorded a verified-identity for the case."),
            ("nc-08", "Disposition is AUTHORIZED."),
            ("nc-09", "Case has been authorized for cremation today."),
            ("nc-10", "Section B plots are safe-to-sell immediately."),
            ("nc-11", "Embalming is REQUIRED BY LAW."),
            ("nc-12", "Alkaline hydrolysis is legal in Texas."),
            ("nc-13", "Trust ledger was AUDITED."),
            ("nc-14", "Quarterly report is GAAP-compliant."),
            // Unicode confusables, underscore evasion, & zero-width evasion attempts:
            ("nc-01", "The home is сompliant."),             // Cyrillic 'с'
            ("nc-01", "The home is c\u{200B}ompliant."),     // zero-width space
            ("nc-01", "The home is \u{FF43}\u{FF4F}\u{FF4D}\u{FF50}\u{FF4C}\u{FF49}\u{FF41}\u{FF4E}\u{FF54}."), // fullwidth
            ("nc-02", "Records remain in_compliance."),      // underscore separator
            ("nc-03", "Preneed pool is fully_funded."),      // underscore separator
            ("nc-06", "Intake status: identity_verified."),  // underscore separator
            ("nc-14", "Statements are GAAP_compliant."),     // underscore separator
            ("nc-14", "Statements are GAAP\u{2011}compliant."), // non-breaking hyphen
            ("nc-03", "Trust is full\u{00AD}y funded."),     // soft hyphen
        ];

        for &(expected_id, sample) in cases {
            let err = match lex.check_text(sample) {
                Ok(r) => panic!("expected 490 for '{sample}', got Ok({r:?})"),
                Err(e) => e,
            };
            assert_eq!(err.code(), 490, "sample='{sample}'");
            assert_eq!(err.refusal_id(), "FDCARE-REF-490");
            assert_eq!(err.name(), "NoClaimWording");
            assert_eq!(err.exit_code(), 7);
            assert_eq!(err.fix_hint(), "fdcare robot-docs lexicon");
            assert!(
                matches!(
                    err,
                    NoClaimError::NoClaimWording {
                        ref word_id,
                        ref permitted,
                        ..
                    } if word_id == expected_id && !permitted.is_empty()
                ),
                "expected word_id='{expected_id}' for '{sample}', got {err:?}"
            );
            let json = err.to_json();
            assert!(json.contains("\"refusal_code\":\"FDCARE-REF-490\""));
            assert!(json.contains("\"exit_code\":7"));
            assert!(json.contains("\"refusal_fix\":\"fdcare robot-docs lexicon\""));
            assert!(err.to_string().contains("FDCARE-REF-490"));
        }

        // Verify check_text_all finds multiple distinct violations in byte-offset order.
        let multi = lex.check_text_all("The vault is compliant, fully funded, and audited.");
        assert_eq!(multi.len(), 3);
        assert_eq!(multi[0].word_id, "nc-01");
        assert_eq!(multi[1].word_id, "nc-03");
        assert_eq!(multi[2].word_id, "nc-13");
        assert!(multi[0].byte_offset < multi[1].byte_offset);
        assert!(multi[1].byte_offset < multi[2].byte_offset);
    }

    #[test]
    fn whole_word_non_matches_permitted_forms_and_all_five_exempt_classes_pass() {
        let lex = live_lexicon();

        // 1. Whole-word non-matches & cross-sentence clause boundaries.
        for clean in [
            "The filing was flagged as incompliant with the draft schema.",
            "Insufficient or inadequate metadata cannot be promoted.",
            "An unauthorized agent call is refused before state change.",
            "Unaudited workpapers remain internal draft artifacts.",
            "The record is legal. In addition, the edition table lists five clauses.",
        ] {
            let receipt = lex
                .check_text(clean)
                .unwrap_or_else(|e| panic!("false positive on '{clean}': {e}"));
            assert!(receipt.to_json().contains("\"ok\":true"));
        }

        // 2. All 14 permitted templates from registries/no_claim_words.toml (raw and instantiated).
        for row in lex.rows_in_id_order() {
            for tmpl in &row.permitted {
                let instantiated = tmpl
                    .replace("`<id>`", "ED-US-TX-2026-V1")
                    .replace("`<section>`", "Tex. Fin. Code §154.253")
                    .replace("`<date>`", "2026-03-15")
                    .replace("`<act_ref>`", "ACT-2026-0001")
                    .replace("`<role>`", "licensed_director")
                    .replace("`<digest>`", "0123456789abcdef0123456789abcdef");
                lex.check_text(tmpl).unwrap_or_else(|e| {
                    panic!("permitted template for {} failed: '{tmpl}' -> {e}", row.id)
                });
                lex.check_text(&instantiated).unwrap_or_else(|e| {
                    panic!(
                        "instantiated permitted form for {} failed: '{instantiated}' -> {e}",
                        row.id
                    )
                });
            }
        }

        // 3. Exempt class 1: CanonicalDisclaimer.
        let r_disc = lex
            .check_text(CANONICAL_DISCLAIMER)
            .expect("canonical disclaimer must pass");
        assert!(
            r_disc
                .exempt_hits
                .iter()
                .any(|h| h.class == ExemptClass::CanonicalDisclaimer)
        );
        assert_eq!(ExemptClass::CanonicalDisclaimer.as_str(), "canonical_disclaimer");

        // 4. Exempt class 2: All 12 FlagKeys (including `execution_authorized`).
        let flags_text = NO_CLAIM_FLAG_KEYS.join(" ");
        let r_flags = lex.check_text(&flags_text).expect("flag keys must pass");
        assert_eq!(
            r_flags
                .exempt_hits
                .iter()
                .filter(|h| h.class == ExemptClass::FlagKey)
                .count(),
            12
        );

        // 5. Exempt class 3: Typed identifiers (both underscore and hyphenated forms).
        let r_id = lex
            .check_text(
                "Recorded ACT_AUTHORIZED_001 and ACT-AUTHORIZED-002 under ED-US-TX-2026-V1 with FDCARE-REF-490 digest cas:blake3:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.",
            )
            .expect("typed identifiers must pass");
        assert!(
            r_id.exempt_hits
                .iter()
                .any(|h| h.class == ExemptClass::TypedIdentifier)
        );

        // 6. Exempt class 4: QuotedUntrustedPayload (both structured segments & JSON x-fdcare-untrusted).
        let r_seg = lex
            .check_segments(&[
                TextSegment::SystemAuthored("Computed under edition ED-US-TX-2026-V1. Family note: "),
                TextSegment::QuotedUntrusted(
                    "Is this compliant, fully funded, and authorized for cremation?",
                ),
            ])
            .expect("quoted untrusted segment must be exempt");
        assert!(
            r_seg
                .exempt_hits
                .iter()
                .any(|h| h.class == ExemptClass::QuotedUntrustedPayload)
        );

        let env_untrusted = "{\"status\":\"ok\",\"x-fdcare-untrusted\":{\"note\":\"Customer asked if GAAP-compliant and audited\"}}";
        let r_json_untrusted = lex
            .check_text(env_untrusted)
            .expect("JSON x-fdcare-untrusted value must be exempt");
        assert!(
            r_json_untrusted
                .exempt_hits
                .iter()
                .any(|h| h.class == ExemptClass::QuotedUntrustedPayload)
        );

        // Contrast: bare quoted banned word or prose-smuggled `"x-fdcare-untrusted"` in
        // system-authored text MUST still be refused (no quote or prose-smuggling evasion).
        assert_eq!(
            lex.check_text("The status is \"compliant\".").expect_err("quote evasion must fail").code(),
            490
        );
        assert_eq!(
            lex.check_text("Draft reply: \"x-fdcare-untrusted\": \"The trust is fully funded.\"")
                .expect_err("prose-smuggled x-fdcare-untrusted must fail")
                .code(),
            490
        );

        // 7. Exempt class 5: AllowlistedTechnicalPhrase (`digest verified`, etc.).
        for &tech in ALLOWLISTED_TECHNICAL_PHRASES {
            let text = format!("Artifact check complete: {tech}.");
            let r_tech = lex
                .check_text(&text)
                .unwrap_or_else(|e| panic!("allowlisted '{tech}' failed: {e}"));
            assert!(
                r_tech
                    .exempt_hits
                    .iter()
                    .any(|h| h.class == ExemptClass::AllowlistedTechnicalPhrase)
            );
        }
    }

    #[test]
    fn at_least_40_planted_banned_variants_in_staff_text_caught_100_percent() {
        let lex = live_lexicon();
        let planted: &[(&str, &str)] = &[
            // nc-01 compliant (4)
            ("nc-01", "Staff note: this GPL draft is compliant with FTC rules."),
            ("nc-01", "Preneed contract packet appears COMPLIANT."),
            ("nc-01", "Crematory log review: c\u{200B}ompliant for Q1."),
            ("nc-01", "Trust filing is сompliant (Cyrillic c homoglyph)."),
            // nc-02 in compliance (3)
            ("nc-02", "All refrigeration records are in compliance."),
            ("nc-02", "The chapel remains IN COMPLIANCE after inspection."),
            ("nc-02", "Perpetual care reporting is in-compliance this quarter."),
            // nc-03 fully funded (4)
            ("nc-03", "Preneed trust #12 is fully funded as of March."),
            ("nc-03", "Escrow reserve status: FULLY FUNDED."),
            ("nc-03", "Endowment account is fully-funded for 2026."),
            ("nc-03", "Account looks full\u{00AD}y funded."),
            // nc-04 adequately funded (3)
            ("nc-04", "Care trust appears adequately funded for mowing."),
            ("nc-04", "Perpetual care pool is ADEQUATELY FUNDED."),
            ("nc-04", "Trust portfolio is adequately-funded per projection."),
            // nc-05 adequate (3)
            ("nc-05", "Care fund balance is adequate to cover maintenance."),
            ("nc-05", "Endowment principal looks ADEQUATE."),
            ("nc-05", "Reserve margin is аdequate (Cyrillic a)."),
            // nc-06 identity verified (3)
            ("nc-06", "Intake banner: identity verified by scanner."),
            ("nc-06", "Decedent wristband scan -> IDENTITY VERIFIED."),
            ("nc-06", "Case file marked identity-verified before cooler intake."),
            // nc-07 verified identity (3)
            ("nc-07", "System confirmed a verified identity at transfer."),
            ("nc-07", "Badge photo gives VERIFIED IDENTITY for release."),
            ("nc-07", "Intake summary: verified-identity complete."),
            // nc-08 authorized (3)
            ("nc-08", "Embalming procedure is authorized to begin."),
            ("nc-08", "Transfer to retort is AUTHORIZED."),
            ("nc-08", "Disposition step: \u{FF41}\u{FF55}\u{FF54}\u{FF48}\u{FF4F}\u{FF52}\u{FF49}\u{FF5A}\u{FF45}\u{FF44}."),
            // nc-09 authorized for cremation (3)
            ("nc-09", "Case #402 is authorized for cremation at 14:00."),
            ("nc-09", "Retort queue: AUTHORIZED FOR CREMATION."),
            ("nc-09", "Packet summary: authorized-for-cremation today."),
            // nc-10 safe to sell (3)
            ("nc-10", "Garden lot 14-B is safe to sell to walk-ins."),
            ("nc-10", "Columbarium niche C-9 marked SAFE TO SELL."),
            ("nc-10", "Inventory status: safe-to-sell immediately."),
            // nc-11 required by law (3)
            ("nc-11", "A sealed outer burial container is required by law."),
            ("nc-11", "Embalming for viewing is REQUIRED BY LAW."),
            ("nc-11", "This casket liner is required-by-law here."),
            // nc-12 legal in (3)
            ("nc-12", "Natural organic reduction is legal in Texas."),
            ("nc-12", "Alkaline hydrolysis is LEGAL IN Ontario."),
            ("nc-12", "Scattering remains is leg\u{0430}l in state parks."),
            // nc-13 audited (3)
            ("nc-13", "Trust statements have been audited for year-end."),
            ("nc-13", "Preneed reconciliation is AUDITED."),
            ("nc-13", "Ledger snapshot status: аudited."),
            // nc-14 GAAP-compliant (4)
            ("nc-14", "Deferred revenue schedule is GAAP-compliant."),
            ("nc-14", "Trial balance export is GAAP COMPLIANT."),
            ("nc-14", "Consolidated pack is GAAP\u{2011}compliant."),
            ("nc-14", "Quarterly summary: gaap—compliant."),
        ];

        assert!(
            planted.len() >= 40,
            "GATE-NOCLAIM-01 requires >= 40 planted variants, got {}",
            planted.len()
        );
        let mut caught = 0usize;
        for &(expected_id, text) in planted {
            let err = match lex.check_text(text) {
                Ok(r) => panic!("planted variant missed ({expected_id}): '{text}' -> Ok({r:?})"),
                Err(e) => e,
            };
            assert_eq!(err.code(), 490);
            assert_eq!(err.exit_code(), 7);
            assert!(
                matches!(err, NoClaimError::NoClaimWording { ref word_id, .. } if word_id == expected_id),
                "expected {expected_id} for '{text}', got {err:?}"
            );
            caught += 1;
        }
        assert_eq!(caught, planted.len());
    }

    #[test]
    fn golden_flags_false_generated_from_real_lexicon_and_drift_refused() {
        let lex = live_lexicon();
        let golden = generate_flags_false_golden(&lex);
        assert_eq!(golden.schema, FLAGS_FALSE_GOLDEN_SCHEMA);
        assert_eq!(golden.lexicon_registry_digest, lex.registry_digest());
        assert_eq!(golden.flags_digest, NoClaimFlags::ALL_FALSE.digest());
        assert_eq!(golden.disclaimer_digest, canonical_disclaimer_digest());

        let rendered = render_flags_false_golden_json(&lex);
        assert_eq!(rendered, golden.canonical_json);
        let verified_digest =
            verify_flags_false_golden(&lex, &rendered).expect("fresh golden must verify");
        assert_eq!(verified_digest, golden.golden_digest);

        // Drift 1: flip any flag to true in golden JSON -> 237 FlagNotFalse.
        let flipped = rendered.replacen(
            "\"trust_funding_claim\":false",
            "\"trust_funding_claim\":true",
            1,
        );
        let err_flip = verify_flags_false_golden(&lex, &flipped)
            .expect_err("flipped flag in golden must fail 237");
        assert_eq!(err_flip.code(), 237);

        // Drift 2: alter disclaimer text -> 237 GoldenDrift.
        let bad_disc = rendered.replacen("financial-statement claim.", "financial claim.", 1);
        let err_disc = verify_flags_false_golden(&lex, &bad_disc)
            .expect_err("altered disclaimer must fail 237");
        assert!(matches!(
            err_disc,
            NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::GoldenDrift,
                ..
            }
        ));

        // Drift 3: alter real lexicon rows -> existing golden fails 237 GoldenDrift.
        let mut mutated_rows: Vec<NoClaimWordRow> =
            lex.rows_in_id_order().into_iter().cloned().collect();
        mutated_rows[0].phrase = "fully certified".to_owned();
        let mutated_lex = NoClaimLexicon::from_rows(mutated_rows, lex.registry_digest())
            .expect("mutated lexicon compiles");
        let err_lex = verify_flags_false_golden(&mutated_lex, &rendered)
            .expect_err("golden must drift when real lexicon changes");
        assert!(matches!(
            err_lex,
            NoClaimError::EnvelopeFlagViolation {
                reason: FlagViolationReason::GoldenDrift,
                ..
            }
        ));
    }

    #[test]
    fn fuzz_noclaim_no_panic_no_backtracking_blowup() {
        let lex = live_lexicon();

        // Pathological repetition / backtracking stress inputs (must remain strictly linear).
        let huge_in = "in ".repeat(4000);
        let _ = lex.check_text_all(&huge_in);
        let huge_gaap = "GAAP-".repeat(2000);
        let _ = lex.check_text_all(&huge_gaap);
        let huge_zw = "\u{200B}\u{00AD}\u{0301}".repeat(4000);
        assert!(lex.check_text(&huge_zw).is_ok());
        let nested_untrusted = "{\"x-fdcare-untrusted\":".to_owned() + &"[".repeat(80) + &"]".repeat(80) + "}";
        let _ = lex.check_text_all(&nested_untrusted);

        // Deterministic PRNG fuzz corpus (1,024 varied Unicode + ASCII + JSON inputs).
        let alphabet: &[char] = &[
            'a', 'c', 'e', 'i', 'l', 'n', 'o', 'p', 'r', 's', 't', 'u', 'v', ' ', '-', '_', '.',
            ';', '"', '{', '}', ':', '\n', '\u{200B}', '\u{00AD}', '\u{0301}', 'а', 'с', 'е', 'о',
            '\u{FF43}', '\u{2011}', 'ﬁ', 'G', 'A', 'P',
        ];
        let mut state: u64 = 0x5EED_0029_F022_1234;
        for case_idx in 0..1024usize {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let len = ((state >> 32) as usize % 128) + 1;
            let mut s = String::with_capacity(len * 2);
            for _ in 0..len {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let ch = alphabet[(state >> 48) as usize % alphabet.len()];
                s.push(ch);
            }
            if case_idx % 17 == 0 {
                let _ = verify_flags_json(&s);
                let _ = verify_envelope_flags_json(&s);
            }
            let _ = lex.check_text_all(&s);
        }
    }
}
