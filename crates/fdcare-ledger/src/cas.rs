//! Minimal S1 content-addressed object presence, digest verification, and direct-identifier
//! ingress guard for `fdcare-ledger` (plan §12.3–§12.5, BD-012).
//!
//! Full 4 MiB fanout-16 Merkle `FMT-CAS-1` chunking, pinning GC, and streaming verification
//! belong to `BD-031`. At `BD-012`, this module provides:
//! - Canonical BLAKE3 content addressing via `fdcare_core::ids::Digest32::blake3` (lifted `L-01`).
//! - Byte-level CAS verification (`verify_cas_bytes`) for committed-prefix audit.
//! - Direct-identifier ingress scanning (`scan_for_direct_identifiers`, `INV-LEDGER-5` / `INV-P10`,
//!   refusal `215 PiiInRegister`).
//! - Pseudonymous metadata contract checks (`ProtectionLabel`, `RetentionClass`, `MetadataContract`,
//!   `validate_metadata_contract`, `INV-ID-4` / `ADR-LEDGER-06`, refusal `216 MetadataUnlabelled`).

use fdcare_core::ids::{Digest32, ProtectedLabel};

/// Maximum single CAS body size accepted at BD-012 (matches 16 MiB frame ceiling).
pub const MAX_CAS_OBJECT_BYTES: usize = 16 * 1024 * 1024;

/// Compute the canonical BLAKE3 content digest of a CAS payload using lifted `L-01`.
#[must_use]
pub fn compute_cas_digest(bytes: &[u8]) -> Digest32 {
    Digest32::blake3(bytes)
}

/// Verify that `bytes` hash to `expected` under lifted `L-01` BLAKE3.
///
/// Returns `Ok(())` on exact match, or `Err(actual_digest)` on mismatch.
pub fn verify_cas_bytes(expected: Digest32, bytes: &[u8]) -> Result<(), Digest32> {
    let actual = compute_cas_digest(bytes);
    if actual == expected {
        Ok(())
    } else {
        Err(actual)
    }
}

/// Summary metadata for a stored CAS object.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CasObjectMeta {
    pub digest: Digest32,
    pub byte_len: u64,
    pub durable: bool,
}

/// Protection classification for operational metadata in ledger records and CAS bodies
/// (`ADR-LEDGER-06`, `INV-ID-4`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum ProtectionLabel {
    /// Strictly non-personal synthetic or aggregate data containing no pseudonymous keys.
    NonPersonal = 1,
    /// Protected pseudonymous operational metadata (`TenantDecedentKey`, `TenantPartyKey`,
    /// `RemainsUnitId`, `TagDigest`, `CaseId`, `HumanId`, role, site, exact occurrence times).
    ProtectedPseudonymous = 2,
}

/// Registered retention class for protected pseudonymous metadata (`ADR-LEDGER-06`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum RetentionClass {
    /// Statutory chain-of-custody / disposition record retention.
    StatutoryCustody = 1,
    /// Preneed / at-need contract and trust obligation retention.
    ContractObligation = 2,
    /// Regulatory / compliance audit trail retention.
    RegulatoryAudit = 3,
    /// Short-lived operational metadata eligible for prompt erasure.
    EphemeralOperational = 4,
}

/// Field-level protection label, purpose, and retention contract attached to a write
/// (`ADR-LEDGER-06`, refusal `216 MetadataUnlabelled`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MetadataContract {
    pub label: ProtectionLabel,
    pub purpose: String,
    pub retention: Option<RetentionClass>,
    pub carries_pseudonymous_keys: bool,
}

impl MetadataContract {
    /// Construct a contract for strictly non-personal records (no pseudonymous keys).
    #[must_use]
    pub fn non_personal() -> Self {
        Self {
            label: ProtectionLabel::NonPersonal,
            purpose: String::new(),
            retention: None,
            carries_pseudonymous_keys: false,
        }
    }

    /// Construct a fully labelled contract for pseudonymous operational metadata.
    #[must_use]
    pub fn protected(purpose: impl Into<String>, retention: RetentionClass) -> Self {
        Self {
            label: ProtectionLabel::ProtectedPseudonymous,
            purpose: purpose.into(),
            retention: Some(retention),
            carries_pseudonymous_keys: true,
        }
    }

    /// Construct an intentionally incomplete contract for testing refusal `216`.
    #[must_use]
    pub fn unlabelled_pseudonymous() -> Self {
        Self {
            label: ProtectionLabel::NonPersonal,
            purpose: String::new(),
            retention: None,
            carries_pseudonymous_keys: true,
        }
    }

    /// Bind an S0 `ProtectedLabel` key to this write contract (`INV-ID-4`), ensuring
    /// the write cannot bypass protected label, purpose, and retention validation.
    pub fn bind_protected_key<K: ProtectedLabel>(&mut self, key: &K) {
        if key.requires_protected_label() {
            self.carries_pseudonymous_keys = true;
        }
    }
}

/// Specific reason a metadata contract failed `ADR-LEDGER-06` validation (`216`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MetadataLabelFailure {
    MissingProtectedLabel,
    MissingPurpose,
    MissingRetentionClass,
}

impl MetadataLabelFailure {
    /// Static human-readable description (never includes user/decedent values).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingProtectedLabel => "missing ProtectedPseudonymous label",
            Self::MissingPurpose => "missing non-empty processing purpose",
            Self::MissingRetentionClass => "missing retention class",
        }
    }
}

/// Known direct-identifier field labels forbidden outside an encrypted tenant vault
/// (`INV-P10`, `INV-LEDGER-5`, refusal `215 PiiInRegister`).
const FORBIDDEN_PII_FIELDS: &[(&str, &str)] = &[
    ("decedent_name", "direct_identifier_field:decedent_name"),
    ("family_name", "direct_identifier_field:family_name"),
    ("full_name", "direct_identifier_field:full_name"),
    ("first_name", "direct_identifier_field:first_name"),
    ("last_name", "direct_identifier_field:last_name"),
    ("given_name", "direct_identifier_field:given_name"),
    ("surname", "direct_identifier_field:surname"),
    ("street_address", "direct_identifier_field:street_address"),
    ("home_address", "direct_identifier_field:home_address"),
    ("mailing_address", "direct_identifier_field:mailing_address"),
    (
        "residential_address",
        "direct_identifier_field:residential_address",
    ),
    ("date_of_birth", "direct_identifier_field:date_of_birth"),
    ("birth_date", "direct_identifier_field:birth_date"),
    ("social_security", "direct_identifier_field:social_security"),
    ("drivers_license", "direct_identifier_field:drivers_license"),
    ("passport_number", "direct_identifier_field:passport_number"),
    ("email_address", "direct_identifier_field:email_address"),
    ("phone_number", "direct_identifier_field:phone_number"),
];

/// Short key-delimited direct-identifier markers checked with explicit key delimiters
/// (`key=`, `key:`, `"key":`) to avoid false positives on opaque slugs.
const FORBIDDEN_DELIMITED_KEYS: &[(&str, &str)] = &[
    ("dob=", "direct_identifier_field:dob"),
    ("dob:", "direct_identifier_field:dob"),
    ("\"dob\"", "direct_identifier_field:dob"),
    ("ssn=", "direct_identifier_field:ssn"),
    ("ssn:", "direct_identifier_field:ssn"),
    ("\"ssn\"", "direct_identifier_field:ssn"),
    ("sin=", "direct_identifier_field:sin"),
    ("sin:", "direct_identifier_field:sin"),
    ("\"sin\"", "direct_identifier_field:sin"),
    ("email=", "direct_identifier_field:email"),
    ("email:", "direct_identifier_field:email"),
    ("\"email\"", "direct_identifier_field:email"),
    ("phone=", "direct_identifier_field:phone"),
    ("phone:", "direct_identifier_field:phone"),
    ("\"phone\"", "direct_identifier_field:phone"),
    ("address=", "direct_identifier_field:address"),
    ("address:", "direct_identifier_field:address"),
    ("\"address\"", "direct_identifier_field:address"),
];

/// Pseudonymous operational key prefixes that require `ProtectedPseudonymous` metadata
/// (`INV-ID-4`, `ADR-LEDGER-06`, refusal `216 MetadataUnlabelled`).
const PSEUDONYMOUS_KEY_MARKERS: &[&str] = &[
    "TenantDecedentKey:",
    "TenantPartyKey:",
    "RemainsUnitId:",
    "TagDigest:",
    "CaseId:",
    "HumanId:",
    "tenant_decedent_key",
    "tenant_party_key",
];

fn bytes_contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn bytes_contains_ascii_icase(haystack: &[u8], lower_needle: &[u8]) -> bool {
    if lower_needle.is_empty() {
        return true;
    }
    haystack.windows(lower_needle.len()).any(|window| {
        window
            .iter()
            .zip(lower_needle.iter())
            .all(|(&h, &n)| h.to_ascii_lowercase() == n)
    })
}

/// Scan a CAS/register payload for direct personal identifiers forbidden outside an
/// encrypted tenant vault (`INV-P10`, `INV-LEDGER-5`).
///
/// Operates directly on raw bytes so non-UTF-8 binary prefixes never bypass PII detection.
/// Returns `Some(kind_label)` if a direct identifier is detected, or `None` if clean.
/// The returned `&'static str` names only the detector rule, never the offending value.
#[must_use]
pub fn scan_for_direct_identifiers(bytes: &[u8]) -> Option<&'static str> {
    for &(needle, label) in FORBIDDEN_PII_FIELDS {
        if bytes_contains_ascii_icase(bytes, needle.as_bytes()) {
            return Some(label);
        }
    }
    for &(needle, label) in FORBIDDEN_DELIMITED_KEYS {
        if bytes_contains_ascii_icase(bytes, needle.as_bytes()) {
            return Some(label);
        }
    }
    if contains_us_ssn(bytes) {
        return Some("direct_identifier_pattern:us_ssn");
    }
    if contains_email_address(bytes) {
        return Some("direct_identifier_pattern:email");
    }
    if contains_north_american_phone(bytes) {
        return Some("direct_identifier_pattern:phone");
    }
    None
}

/// Detect whether `bytes` carries persistent pseudonymous operational keys that require
/// a protected label, purpose, and retention class (`INV-ID-4`, `ADR-LEDGER-06`).
///
/// Operates directly on raw bytes so non-UTF-8 binary prefixes never bypass label checks.
#[must_use]
pub fn body_carries_pseudonymous_markers(bytes: &[u8]) -> bool {
    PSEUDONYMOUS_KEY_MARKERS
        .iter()
        .any(|marker| bytes_contains_subslice(bytes, marker.as_bytes()))
}

/// Validate a `MetadataContract` against `ADR-LEDGER-06` and `INV-ID-4`.
pub fn validate_metadata_contract(
    contract: &MetadataContract,
    body_bytes: &[u8],
) -> Result<(), MetadataLabelFailure> {
    let requires_protected = contract.carries_pseudonymous_keys
        || contract.label == ProtectionLabel::ProtectedPseudonymous
        || body_carries_pseudonymous_markers(body_bytes);

    if !requires_protected {
        return Ok(());
    }
    if contract.label != ProtectionLabel::ProtectedPseudonymous {
        return Err(MetadataLabelFailure::MissingProtectedLabel);
    }
    if contract.purpose.trim().is_empty() {
        return Err(MetadataLabelFailure::MissingPurpose);
    }
    if contract.retention.is_none() {
        return Err(MetadataLabelFailure::MissingRetentionClass);
    }
    Ok(())
}

fn is_boundary_byte(b: Option<u8>) -> bool {
    match b {
        None => true,
        Some(c) => !c.is_ascii_alphanumeric(),
    }
}

/// Match bounded `DDD-DD-DDDD` (US SSN format).
fn contains_us_ssn(bytes: &[u8]) -> bool {
    if bytes.len() < 11 {
        return false;
    }
    for i in 0..=bytes.len() - 11 {
        let before = if i == 0 { None } else { Some(bytes[i - 1]) };
        let after = bytes.get(i + 11).copied();
        if !is_boundary_byte(before) || !is_boundary_byte(after) {
            continue;
        }
        let s = &bytes[i..i + 11];
        if s[0].is_ascii_digit()
            && s[1].is_ascii_digit()
            && s[2].is_ascii_digit()
            && s[3] == b'-'
            && s[4].is_ascii_digit()
            && s[5].is_ascii_digit()
            && s[6] == b'-'
            && s[7].is_ascii_digit()
            && s[8].is_ascii_digit()
            && s[9].is_ascii_digit()
            && s[10].is_ascii_digit()
        {
            return true;
        }
    }
    false
}

/// Match bounded `(DDD) DDD-DDDD` or `DDD-DDD-DDDD` North American phone numbers.
fn contains_north_american_phone(bytes: &[u8]) -> bool {
    if bytes.len() >= 12 {
        for i in 0..=bytes.len() - 12 {
            let before = if i == 0 { None } else { Some(bytes[i - 1]) };
            let after = bytes.get(i + 12).copied();
            if !is_boundary_byte(before) || !is_boundary_byte(after) {
                continue;
            }
            let s = &bytes[i..i + 12];
            if s[0].is_ascii_digit()
                && s[1].is_ascii_digit()
                && s[2].is_ascii_digit()
                && s[3] == b'-'
                && s[4].is_ascii_digit()
                && s[5].is_ascii_digit()
                && s[6].is_ascii_digit()
                && s[7] == b'-'
                && s[8].is_ascii_digit()
                && s[9].is_ascii_digit()
                && s[10].is_ascii_digit()
                && s[11].is_ascii_digit()
            {
                return true;
            }
        }
    }
    if bytes.len() >= 14 {
        for i in 0..=bytes.len() - 14 {
            let before = if i == 0 { None } else { Some(bytes[i - 1]) };
            let after = bytes.get(i + 14).copied();
            if !is_boundary_byte(before) || !is_boundary_byte(after) {
                continue;
            }
            let s = &bytes[i..i + 14];
            if s[0] == b'('
                && s[1].is_ascii_digit()
                && s[2].is_ascii_digit()
                && s[3].is_ascii_digit()
                && s[4] == b')'
                && s[5] == b' '
                && s[6].is_ascii_digit()
                && s[7].is_ascii_digit()
                && s[8].is_ascii_digit()
                && s[9] == b'-'
                && s[10].is_ascii_digit()
                && s[11].is_ascii_digit()
                && s[12].is_ascii_digit()
                && s[13].is_ascii_digit()
            {
                return true;
            }
        }
    }
    false
}

fn is_email_local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn is_domain_label_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

/// Match `local@domain.tld` email patterns.
fn contains_email_address(bytes: &[u8]) -> bool {
    for (idx, &b) in bytes.iter().enumerate() {
        if b != b'@' || idx == 0 || idx + 4 >= bytes.len() {
            continue;
        }
        // Scan backwards for local part
        let mut local_start = idx;
        while local_start > 0 && is_email_local_byte(bytes[local_start - 1]) {
            local_start -= 1;
        }
        if local_start == idx {
            continue;
        }
        // Scan forwards for domain with at least one dot and alphabetic TLD (2..=12)
        let mut domain_end = idx + 1;
        while domain_end < bytes.len()
            && (is_domain_label_byte(bytes[domain_end]) || bytes[domain_end] == b'.')
        {
            domain_end += 1;
        }
        let domain = &bytes[idx + 1..domain_end];
        if let Some(dot_pos) = domain.iter().rposition(|&c| c == b'.') {
            let label_part = &domain[..dot_pos];
            let tld = &domain[dot_pos + 1..];
            if !label_part.is_empty()
                && label_part[0].is_ascii_alphanumeric()
                && (2..=12).contains(&tld.len())
                && tld.iter().all(u8::is_ascii_alphabetic)
            {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cas_digest_matches_l01_and_detects_bit_flip() {
        let payload = b"custody_move;site=SITE-TX-01;leg=LEG-001;seq=1";
        let d = compute_cas_digest(payload);
        assert!(verify_cas_bytes(d, payload).is_ok());
        let mut corrupted = payload.to_vec();
        corrupted[5] ^= 0x01;
        let err = verify_cas_bytes(d, &corrupted).expect_err("flipped CAS byte must fail verify");
        assert_ne!(err, d);
    }

    #[test]
    fn direct_identifier_scanner_catches_pii_and_accepts_opaque_keys() {
        assert!(scan_for_direct_identifiers(b"{\"decedent_name\":\"Jane Doe\"}").is_some());
        assert!(scan_for_direct_identifiers(b"street_address=123 Main St").is_some());
        assert!(scan_for_direct_identifiers(b"birth_date=1942-03-15").is_some());
        assert!(scan_for_direct_identifiers(b"note 123-45-6789 end").is_some());
        assert!(scan_for_direct_identifiers(b"contact alice@example.com").is_some());
        assert!(scan_for_direct_identifiers(b"call (512) 555-0199").is_some());

        let clean = b"custody_event;TenantDecedentKey:af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262;site=SITE-TX-01";
        assert_eq!(scan_for_direct_identifiers(clean), None);
        assert!(body_carries_pseudonymous_markers(clean));
    }

    #[test]
    fn metadata_contract_requires_label_purpose_and_retention_for_pseudonymous_keys() {
        let pseudo_body =
            b"TenantDecedentKey:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(
            validate_metadata_contract(&MetadataContract::non_personal(), pseudo_body),
            Err(MetadataLabelFailure::MissingProtectedLabel)
        );
        assert_eq!(
            validate_metadata_contract(&MetadataContract::unlabelled_pseudonymous(), b"opaque"),
            Err(MetadataLabelFailure::MissingProtectedLabel)
        );
        let no_purpose = MetadataContract {
            label: ProtectionLabel::ProtectedPseudonymous,
            purpose: "   ".to_string(),
            retention: Some(RetentionClass::StatutoryCustody),
            carries_pseudonymous_keys: true,
        };
        assert_eq!(
            validate_metadata_contract(&no_purpose, pseudo_body),
            Err(MetadataLabelFailure::MissingPurpose)
        );
        let no_retention = MetadataContract {
            label: ProtectionLabel::ProtectedPseudonymous,
            purpose: "chain_of_custody".to_string(),
            retention: None,
            carries_pseudonymous_keys: true,
        };
        assert_eq!(
            validate_metadata_contract(&no_retention, pseudo_body),
            Err(MetadataLabelFailure::MissingRetentionClass)
        );
        let valid =
            MetadataContract::protected("chain_of_custody", RetentionClass::StatutoryCustody);
        assert!(validate_metadata_contract(&valid, pseudo_body).is_ok());
    }

    #[test]
    fn non_utf8_binary_payloads_still_enforce_pii_and_pseudonymous_guards() {
        let mut pii_field = vec![0xFF, 0xFE, 0x00];
        pii_field.extend_from_slice(b"DECEDENT_NAME=Jane Doe");
        assert_eq!(
            scan_for_direct_identifiers(&pii_field),
            Some("direct_identifier_field:decedent_name")
        );

        let mut pii_delim = vec![0x80];
        pii_delim.extend_from_slice(b"DOB:1950-01-01");
        assert_eq!(
            scan_for_direct_identifiers(&pii_delim),
            Some("direct_identifier_field:dob")
        );

        let mut pii_ssn = vec![0xFF];
        pii_ssn.extend_from_slice(b" 123-45-6789 ");
        assert_eq!(
            scan_for_direct_identifiers(&pii_ssn),
            Some("direct_identifier_pattern:us_ssn")
        );

        let mut pii_email = vec![0xFF];
        pii_email.extend_from_slice(b" alice@example.com");
        assert_eq!(
            scan_for_direct_identifiers(&pii_email),
            Some("direct_identifier_pattern:email")
        );

        let mut pii_phone = vec![0xFF];
        pii_phone.extend_from_slice(b" (512) 555-0199");
        assert_eq!(
            scan_for_direct_identifiers(&pii_phone),
            Some("direct_identifier_pattern:phone")
        );

        let mut pseudo_bin = vec![0xFF, 0x80, 0x00];
        pseudo_bin.extend_from_slice(b"TenantDecedentKey:af1349b9f5f9a1a6");
        assert_eq!(scan_for_direct_identifiers(&pseudo_bin), None);
        assert!(body_carries_pseudonymous_markers(&pseudo_bin));
        assert_eq!(
            validate_metadata_contract(&MetadataContract::non_personal(), &pseudo_bin),
            Err(MetadataLabelFailure::MissingProtectedLabel)
        );

        let clean_bin = [0xFF, 0x00, 0xFE, 0x01, b'o', b'k'];
        assert_eq!(scan_for_direct_identifiers(&clean_bin), None);
        assert!(!body_carries_pseudonymous_markers(&clean_bin));
    }
}
