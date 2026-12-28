//! Day-1 public-data snapshotter, immutable CAS store, `FMT-VINTAGE-1` (`SourceManifest`) &
//! `FMT-CROSS-1` (`CrossingManifest`) canonical JSONL codecs, refusal/fault hooks, read-only
//! `FD-FSQL-00` (`fsqlite =0.5.1`) index inspection, and live/fixture capture runner
//! (plan §10.4, §10.8, §32.4–§32.9, R3-S05; `BD-009`).
//!
//! # Hard invariants
//!
//! - `#![forbid(unsafe_code)]`, zero `asupersync` / `fsqlite::Cx` naming (`INV-CX-4`).
//! - Links only S0 `fdcare-core` among main-closure crates (`INV-SUB-1`).
//! - Immutable pulls: a second pull writes a new manifest; overwriting refuses `251`.
//! - Terms drift (`terms_sha256` change) is held by `G-TERMS-DRIFT` (`FDCARE-REF-260`, exit `7`).
//! - Missed pulls degrade to `FreshnessState::Stale { silent_days }`, never silent backfill.
//! - Plain read of a `Stale` lane returns exit `4` with `Stale`; gate-eligible read or
//!   stale-unflagged manifest refuses `234` (exit `6`).
//! - Pre-persistence PII check (`G-PII-INGEST`, `INV-DATA-7`, `INV-P10`) rejects personal data
//!   before disk (`258` / `212`, exit `7`).
//! - Never scrapes WONDER web forms (`E321`); non-automatable lanes receive explicit
//!   `CaptureStatus::Missing` entries naming why and the owning operator bead (`BD-003`).

#![forbid(unsafe_code)]

/// Operator aggregate captures (`fdcare-ingest snapshot`, commit 0bd145b): bounded aggregate CSV plus accepted
/// terms under a trusted root with create-once first-capture markers. Re-exported so
/// `fdcare_ingest::snapshot::{capture, read_config, ...}` keep their paths.
pub mod aggregate;
pub use aggregate::{
    CaptureReceipt, SnapshotConfig, SnapshotError, capture, read_bounded, read_config,
    read_verified_manifest,
};

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::registry::{Milestone, SourceRow, load_sources, parse_toml};
use fdcare_core::rights::{
    AccessState, AcquisitionId, CrossingContract, FreshnessState, LicenceLane,
    SourceEditionId, SourceRights, TermsStatus, UncertaintyForm,
    VerificationStatus,
};
use fdcare_core::time::{CivilDate, DcInstant};

pub use fdcare_core::rights::source_manifest::wire::parse_civil_date_iso;
pub(crate) use fdcare_core::rights::source_manifest::wire::{
    JsonValue, parse_json, push_json_escaped,
};
use fdcare_core::rights::source_manifest::wire::{
    encode_source_rights_json, push_json_str, req_json_i64, req_json_str, req_json_u64,
};
pub use fdcare_core::rights::source_manifest::{
    CaptureStatus, FMT_VINTAGE_0_SCHEMA, FMT_VINTAGE_1_ID, FMT_VINTAGE_1_SCHEMA,
    FMT_VINTAGE_1_SCHEMA_SIGNATURE, SnapshotRefusal, SourceManifest,
    ingest_crossing_lineage_digest, ingest_crossing_rights_digest,
};

/// Canonical format id for ingest-to-main crossings (§32.4, App. K.2).
pub const FMT_CROSS_1_ID: &str = "FMT-CROSS-1";
/// Canonical schema tag for `FMT-CROSS-1` v1 header.
pub const FMT_CROSS_1_SCHEMA: &str = "fdcare.crossing/1";
/// N-1 schema tag accepted by the `FMT-CROSS-1` reader (`ADR-LEDGER-03`).
pub const FMT_CROSS_0_SCHEMA: &str = "fdcare.crossing/0";

/// Canonical schema signature hashed into `registries/formats.toml` for `FMT-CROSS-1`.
pub const FMT_CROSS_1_SCHEMA_SIGNATURE: &str = "FMT-CROSS-1|v1|text-jsonl-strict|schema=fdcare.crossing/1|header=contract,format,manifest_count,rows_blake3,schema,version|rows=FMT-VINTAGE-1";

/// Dedicated exit code for plain reads of a `Stale` source lane (plan §10.7, §32.7, `GATE-TAPE-01`).
pub const EXIT_STALE_LANE: i32 = 4;

/// Default staleness threshold (days) for paused StatCan `13-10-0768` monthly batch (§32.5).
pub const STATCAN_STALE_THRESHOLD_DAYS: u32 = 45;
/// Default staleness threshold (days) for monthly US lanes (WONDER Provisional, CPI SEGD02).
pub const MONTHLY_LANE_STALE_THRESHOLD_DAYS: u32 = 35;
/// Default staleness threshold (days) for quarterly public operator filings (SCI, Carriage).
pub const QUARTERLY_LANE_STALE_THRESHOLD_DAYS: u32 = 105;
/// Default staleness threshold (days) for annual lanes (TX crematory, WONDER final).
pub const ANNUAL_LANE_STALE_THRESHOLD_DAYS: u32 = 400;

/// WONDER catalog source IDs for which `edition` is mandatory (`ADR-DATA-09`, `INV-DATA-11`).
pub const WONDER_SOURCE_IDS: &[&str] = &["1.01", "1.02", "1.08"];

/// Mortality-rate source IDs for which `pop_vintage` is mandatory (`INV-DATA-4`, `E320`).
pub const MORTALITY_RATE_SOURCE_IDS: &[&str] = &["1.01", "1.02", "1.03", "1.20", "1.21", "1.22"];

// ============================================================================
// SHA-256 for external publisher bytes & terms digests (S0 `Sha256::digest`)
// ============================================================================
/// FIPS 180-4 SHA-256 of external publisher bytes, via the shared S0 implementation
/// ([`Sha256::digest`]); CAS identities stay BLAKE3.
#[must_use]
pub fn sha256_bytes(data: &[u8]) -> Sha256 {
    Sha256::digest(data)
}

// ============================================================================
// Structured Refusals (matching `registries/refusals.toml` & §32.7 / §10.7)
// ============================================================================

/// Complete `FMT-CROSS-1` crossing manifest wrapping a `CrossingContract` header and one or more
/// `FMT-VINTAGE-1` `SourceManifest` JSONL rows (plan §32.4, `ADR-DATA-13`, `INV-SUB-1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CrossingManifest {
    pub contract: CrossingContract,
    pub manifests: Vec<SourceManifest>,
    // Only the explicit legacy parser can establish this historical mapping. Keeping both
    // sides prevents public field mutation from silently changing an already parsed crossing.
    legacy_row_bindings: Option<LegacyRowBindings>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct LegacyRowBindings {
    original_references: Vec<Digest32>,
    decoded_row_identities: Vec<Digest32>,
}

impl CrossingManifest {
    /// Construct a `CrossingManifest` computing `contract.manifests`, `contract.rights`, and
    /// `contract.lineage` from the included `SourceManifest` rows.
    #[must_use]
    pub fn build(
        manifests: Vec<SourceManifest>,
        producer_receipt: Digest32,
        status: VerificationStatus,
    ) -> Self {
        let manifest_digests: Vec<Digest32> = manifests
            .iter()
            .map(SourceManifest::canonical_digest)
            .collect();
        let rights_digest = ingest_crossing_rights_digest(&manifests);
        let lineage = ingest_crossing_lineage_digest(&manifest_digests);
        let contract = CrossingContract {
            schema: Digest32::blake3(FMT_VINTAGE_1_SCHEMA_SIGNATURE.as_bytes()),
            rights: rights_digest,
            lineage,
            manifests: manifest_digests,
            determinism: DeterminismClass::Exact,
            producer: producer_receipt,
            uncertainty: UncertaintyForm::Exact,
            status,
        };
        Self {
            contract,
            manifests,
            legacy_row_bindings: None,
        }
    }

    /// Check derived header bindings on parsed and directly constructed in-memory crossings.
    ///
    /// Status remains the producer's assertion. These checks establish row/rights/lineage
    /// consistency, not independent evidence for that assertion.
    fn verify_contract_bindings(&self) -> Result<(), SnapshotRefusal> {
        let decoded: Vec<Digest32> = self.manifests
            .iter()
            .map(SourceManifest::canonical_digest)
            .collect();
        let references_match = match &self.legacy_row_bindings {
            Some(legacy) => {
                legacy.original_references == self.contract.manifests
                    && legacy.decoded_row_identities == decoded
            }
            None => self.contract.manifests == decoded,
        };
        if !references_match {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                "FMT-CROSS-1 CrossingContract.manifests digests do not match rows",
            ));
        }
        let rights = ingest_crossing_rights_digest(&self.manifests);
        if self.contract.rights != rights {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                "FMT-CROSS-1 CrossingContract.rights differs from the joined row rights",
            ));
        }
        let lineage = ingest_crossing_lineage_digest(&self.contract.manifests);
        if self.contract.lineage != lineage {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                "FMT-CROSS-1 CrossingContract.lineage differs from the ordered manifest references",
            ));
        }
        Ok(())
    }

    /// Encode as canonical `FMT-CROSS-1` JSONL (line 0 = `CrossingContract` header, lines 1..=N =
    /// `FMT-VINTAGE-1` rows).
    #[must_use]
    pub fn to_canonical_jsonl(&self) -> String {
        let mut rows_body = String::new();
        for m in &self.manifests {
            rows_body.push_str(&m.to_canonical_json());
            rows_body.push('\n');
        }
        let rows_blake3 = Digest32::blake3(rows_body.as_bytes());
        let mut header = String::with_capacity(512);
        header.push_str("{\"contract\":");
        encode_crossing_contract_json(&self.contract, &mut header);
        header.push_str(",\"format\":");
        push_json_str(&mut header, FMT_CROSS_1_ID);
        header.push_str(",\"manifest_count\":");
        header.push_str(&self.manifests.len().to_string());
        header.push_str(",\"rows_blake3\":");
        push_json_str(&mut header, &rows_blake3.to_hex());
        header.push_str(",\"schema\":");
        push_json_str(&mut header, FMT_CROSS_1_SCHEMA);
        header.push_str(",\"version\":1}\n");
        header.push_str(&rows_body);
        header
    }

    /// Canonical BLAKE3 digest of the full `FMT-CROSS-1` crossing payload.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        Digest32::blake3(self.to_canonical_jsonl().as_bytes())
    }

    /// The row for `source_id`, refusing `250` when the crossing (named `origin` in the detail)
    /// carries no such row.
    pub fn require_source(
        &self,
        source_id: &str,
        origin: &str,
    ) -> Result<&SourceManifest, SnapshotRefusal> {
        self.manifests
            .iter()
            .find(|m| m.source_id == source_id)
            .ok_or_else(|| {
                SnapshotRefusal::source_missing(
                    Some(source_id.to_owned()),
                    format!("source '{source_id}' not present in {origin}"),
                )
            })
    }

    /// Parse and cryptographically verify a `FMT-CROSS-1` JSONL stream (verifying `rows_blake3`,
    /// `manifest_count`, embedded row identities, joined rights, and snapshot lineage).
    pub fn from_jsonl(raw: &str) -> Result<Self, SnapshotRefusal> {
        Self::from_jsonl_with_compat(raw, false)
    }

    /// Parse `FMT-CROSS-1` v1 (or N-1 `fdcare.crossing/0` when `allow_n_minus_1` is true).
    pub fn from_jsonl_with_compat(
        raw: &str,
        allow_n_minus_1: bool,
    ) -> Result<Self, SnapshotRefusal> {
        UnsealedCrossing::parse(raw, allow_n_minus_1)?.verify_seal()
    }
}

/// A parsed `FMT-CROSS-1` stream whose seal (header `manifest_count`, `rows_blake3`, and
/// `CrossingContract.manifests` digests) has not been checked yet.
///
/// [`CrossingManifest::from_jsonl_with_compat`] is `parse` followed by `verify_seal`; the split
/// lets the `GATE-TAPE-01 (f)` pipeline ([`crate::faults`]) run the seal as its own `251` guard.
#[derive(Clone, Debug)]
pub struct UnsealedCrossing {
    crossing: CrossingManifest,
    expected_count: usize,
    expected_rows_b3: Digest32,
    actual_rows_b3: Digest32,
}

impl UnsealedCrossing {
    /// Parse the header and every row (refusing `251` on malformed JSON, an unsupported schema, or
    /// a malformed row) without verifying the seal.
    pub fn parse(raw: &str, allow_n_minus_1: bool) -> Result<Self, SnapshotRefusal> {
        let mut lines = raw.lines().filter(|l| !l.trim().is_empty());
        let Some(first) = lines.next() else {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                "empty FMT-CROSS-1 JSONL stream",
            ));
        };
        let hdr_val = parse_json(first.trim()).map_err(|e| {
            SnapshotRefusal::manifest_corrupt(None, format!("invalid FMT-CROSS-1 header JSON: {e}"))
        })?;
        let hdr = hdr_val.as_object().ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(None, "FMT-CROSS-1 header must be JSON object")
        })?;
        let schema = req_json_str(hdr, "schema", None)?;
        let version = req_json_i64(hdr, "version", None)?;
        let legacy_format = schema == FMT_CROSS_0_SCHEMA && version == 0;
        let valid_ver = (schema == FMT_CROSS_1_SCHEMA && version == 1)
            || (allow_n_minus_1 && legacy_format);
        if !valid_ver {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                format!("unsupported FMT-CROSS-1 schema='{schema}' version={version}"),
            ));
        }
        let expected_count = req_json_u64(hdr, "manifest_count", None)? as usize;
        let expected_rows_b3 = Digest32::from_hex(req_json_str(hdr, "rows_blake3", None)?)
            .map_err(|e| {
                SnapshotRefusal::manifest_corrupt(None, format!("invalid rows_blake3 hex: {e}"))
            })?;
        let contract = decode_crossing_contract_json(hdr.get("contract").ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(None, "FMT-CROSS-1 header missing 'contract'")
        })?)?;

        let mut manifests = Vec::with_capacity(expected_count);
        let mut reconstructed_rows = String::new();
        for row_line in lines {
            reconstructed_rows.push_str(row_line);
            reconstructed_rows.push('\n');
            manifests.push(SourceManifest::from_json_line_with_compat(
                row_line,
                allow_n_minus_1,
            )?);
        }
        let legacy_row_bindings = legacy_format.then(|| LegacyRowBindings {
            original_references: contract.manifests.clone(),
            decoded_row_identities: manifests.iter().map(SourceManifest::canonical_digest).collect(),
        });
        Ok(Self {
            crossing: CrossingManifest {
                contract,
                manifests,
                legacy_row_bindings,
            },
            expected_count,
            expected_rows_b3,
            actual_rows_b3: Digest32::blake3(reconstructed_rows.as_bytes()),
        })
    }

    /// The parsed crossing, seal unverified (read-only view).
    #[must_use]
    pub fn crossing(&self) -> &CrossingManifest {
        &self.crossing
    }

    /// Row count the header declares (`manifest_count`), whether or not the rows agree.
    #[must_use]
    pub const fn declared_count(&self) -> usize {
        self.expected_count
    }

    /// Verify the wire seal and derived contract bindings. Explicit legacy references remain
    /// historical identities; opting into compatibility never weakens a current-format crossing.
    pub fn verify_seal(self) -> Result<CrossingManifest, SnapshotRefusal> {
        let Self {
            crossing,
            expected_count,
            expected_rows_b3,
            actual_rows_b3,
        } = self;
        if crossing.manifests.len() != expected_count {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                format!(
                    "FMT-CROSS-1 manifest_count mismatch: header={expected_count} actual={}",
                    crossing.manifests.len()
                ),
            ));
        }
        if actual_rows_b3 != expected_rows_b3 {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                format!(
                    "FMT-CROSS-1 rows_blake3 drift: header={} actual={}",
                    expected_rows_b3.to_hex(),
                    actual_rows_b3.to_hex()
                ),
            ));
        }
        crossing.verify_contract_bindings()?;
        Ok(crossing)
    }
}

// ============================================================================
// Validation, PII Scrubbing, Staleness, Cutoff & Pooling Guards
// ============================================================================

/// Detect forbidden personal-data patterns in raw ingest bytes or manifest text
/// (`G-PII-INGEST`, `INV-DATA-7`, `INV-P10`).
#[must_use]
pub fn detect_pii_pattern(text: &str) -> Option<&'static str> {
    let bytes = text.as_bytes();
    // 1. SSN NNN-NN-NNNN
    if bytes.len() >= 11 {
        for i in 0..=bytes.len() - 11 {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let after_ok = i + 11 == bytes.len() || !bytes[i + 11].is_ascii_digit();
            if before_ok
                && after_ok
                && bytes[i].is_ascii_digit()
                && bytes[i + 1].is_ascii_digit()
                && bytes[i + 2].is_ascii_digit()
                && bytes[i + 3] == b'-'
                && bytes[i + 4].is_ascii_digit()
                && bytes[i + 5].is_ascii_digit()
                && bytes[i + 6] == b'-'
                && bytes[i + 7].is_ascii_digit()
                && bytes[i + 8].is_ascii_digit()
                && bytes[i + 9].is_ascii_digit()
                && bytes[i + 10].is_ascii_digit()
            {
                return Some("ssn-pattern");
            }
        }
    }

    // 2. Street address pattern: `<2..5 digits> <Capitalized> <Suffix>`
    let tokens: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'))
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.len() >= 3 {
        for win in tokens.windows(3) {
            let num_ok =
                (2..=5).contains(&win[0].len()) && win[0].bytes().all(|b| b.is_ascii_digit());
            let name_ok = win[1]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
                && win[1].len() >= 2;
            let suffix = win[2].trim_end_matches('.').to_ascii_lowercase();
            let suffix_ok = matches!(
                suffix.as_str(),
                "st" | "street"
                    | "ave"
                    | "avenue"
                    | "rd"
                    | "road"
                    | "blvd"
                    | "boulevard"
                    | "ln"
                    | "lane"
                    | "dr"
                    | "drive"
                    | "ct"
                    | "court"
            );
            if num_ok && name_ok && suffix_ok {
                return Some("street-address");
            }
        }
    }

    // 3. Personal email outside URLs (`local@domain.tld`)
    if !text.contains("://") {
        for tok in &tokens {
            let trimmed = tok.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '"'));
            if let Some((local, domain)) = trimmed.split_once('@')
                && !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && local
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
            {
                return Some("personal-email");
            }
        }
    }

    // 4. Labeled personal-data & Find-a-Grave markers
    let lower = text.to_ascii_lowercase();
    for (needle, label) in [
        ("decedent:", "decedent-label"),
        ("next of kin:", "next-of-kin-label"),
        ("ssn:", "ssn-label"),
        ("findagrave_memorial_id", "find-a-grave-column"),
        ("parcel_owner_name", "parcel-owner-column"),
    ] {
        if lower.contains(needle) {
            return Some(label);
        }
    }
    None
}

/// Check a `SourceManifest` and optional raw payload bytes for PII (`258` ingest / `212` fixture).
pub fn check_manifest_and_bytes_no_pii(
    manifest: &SourceManifest,
    raw_bytes: Option<&[u8]>,
) -> Result<(), SnapshotRefusal> {
    let is_fixture = matches!(manifest.capture_status, CaptureStatus::Fixture { .. });
    let make_err = |where_found: &str, pattern: &str| {
        let detail = format!("PII pattern '{pattern}' detected in {where_found} (INV-P10)");
        if is_fixture {
            SnapshotRefusal::pii_in_fixture(Some(manifest.source_id.clone()), detail)
        } else {
            SnapshotRefusal::pii_at_ingest(Some(manifest.source_id.clone()), detail)
        }
    };

    for (field, val) in [
        ("source_id", manifest.source_id.as_str()),
        ("tape_lane", manifest.tape_lane.as_str()),
        ("domain", manifest.domain.as_str()),
        ("data_vintage", manifest.data_vintage.as_str()),
    ] {
        if let Some(pat) = detect_pii_pattern(val) {
            return Err(make_err(field, pat));
        }
    }
    if let Some(ref pv) = manifest.pop_vintage
        && let Some(pat) = detect_pii_pattern(pv)
    {
        return Err(make_err("pop_vintage", pat));
    }
    if let Some(ref ed) = manifest.edition {
        if let Some(pat) = detect_pii_pattern(&ed.edition) {
            return Err(make_err("edition.edition", pat));
        }
        if let Some(pat) = detect_pii_pattern(&ed.source) {
            return Err(make_err("edition.source", pat));
        }
    }
    if let CaptureStatus::Missing { ref reason, .. } = manifest.capture_status
        && let Some(pat) = detect_pii_pattern(reason)
    {
        return Err(make_err("capture_status.reason", pat));
    }
    if let Some(bytes) = raw_bytes
        && let Ok(text) = std::str::from_utf8(bytes)
        && let Some(pat) = detect_pii_pattern(text)
    {
        return Err(make_err("raw_payload", pat));
    }
    Ok(())
}

/// Indexed lookup over `registries/sources.toml` (`R6_public_data_catalog.csv`).
#[derive(Clone, Debug)]
pub struct SourceCatalog {
    rows: BTreeMap<String, SourceRow>,
}

impl SourceCatalog {
    /// Load and parse `registries/sources.toml`.
    pub fn load_from_path(path: &Path) -> Result<Self, SnapshotRefusal> {
        let raw = fs::read_to_string(path).map_err(|e| {
            SnapshotRefusal::source_missing(
                None,
                format!("cannot read sources registry {}: {e}", path.display()),
            )
        })?;
        Self::parse_str(&raw)
    }

    /// Parse `registries/sources.toml` contents.
    pub fn parse_str(raw: &str) -> Result<Self, SnapshotRefusal> {
        let doc = parse_toml(raw).map_err(|e| {
            SnapshotRefusal::manifest_corrupt(
                None,
                format!("failed parsing registries/sources.toml TOML: {e}"),
            )
        })?;
        let rows_vec = load_sources(&doc, Milestone::M4).map_err(|e| {
            SnapshotRefusal::manifest_corrupt(
                None,
                format!("failed loading registries/sources.toml: {e}"),
            )
        })?;
        let mut rows = BTreeMap::new();
        for row in rows_vec {
            rows.insert(row.id.clone(), row);
        }
        Ok(Self { rows })
    }

    /// Lookup a source row, refusing `250` if absent or `257` if T3/Excluded (`INV-DATA-6`).
    pub fn require_admitted(&self, source_id: &str) -> Result<&SourceRow, SnapshotRefusal> {
        let row = self.lookup_registered(source_id)?;
        refuse_excluded_row(source_id, row)?;
        Ok(row)
    }

    /// Lookup a registered source row, refusing `250` if `source_id` is absent from
    /// `registries/sources.toml` (the `missing` guard of `GATE-TAPE-01 (f)`). T3/Excluded rows are
    /// returned; [`Self::require_admitted`] adds the `257` check.
    pub fn lookup_registered(&self, source_id: &str) -> Result<&SourceRow, SnapshotRefusal> {
        self.rows.get(source_id).ok_or_else(|| {
            SnapshotRefusal::source_missing(
                Some(source_id.to_owned()),
                format!("source_id '{source_id}' is absent from registries/sources.toml"),
            )
        })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Refuse `257` when a registered catalog row is T3 or `Excluded` (`INV-DATA-6`).
fn refuse_excluded_row(source_id: &str, row: &SourceRow) -> Result<(), SnapshotRefusal> {
    if row.disposition == "Excluded" || row.tier == "T3" {
        return Err(SnapshotRefusal::excluded_t3(
            Some(source_id.to_owned()),
            format!(
                "source '{source_id}' ({}) is T3/Excluded ({}) and hard-blocked (INV-DATA-6)",
                row.name,
                row.exclusion_ground.as_deref().unwrap_or("PolicyForbidden")
            ),
        ));
    }
    Ok(())
}

/// A label may be narrower than its source's tier and never wider: public core takes T0 and T1, and
/// the OpenStreetMap lane takes T1-SA and nothing else does (plan §32.4). Checked when a snapshot is
/// admitted. The week-1 tape was admitted before this rule and is verified as it stands.
fn refuse_wider_lane(manifest: &SourceManifest, row: &SourceRow) -> Result<(), SnapshotRefusal> {
    let held = match manifest.lane {
        LicenceLane::CoreT0T1 => matches!(row.tier.as_str(), "T0" | "T1"),
        lane => (lane == LicenceLane::OdblT1Sa) == (row.tier == "T1-SA"),
    };
    if held {
        return Ok(());
    }
    Err(SnapshotRefusal::rights_label_weakened(
        Some(manifest.source_id.clone()),
        format!(
            "a {} source may not be admitted to {}",
            row.tier,
            manifest.lane.as_str()
        ),
    ))
}

// ============================================================================
// GATE-TAPE-01 (f) ingest guards and their test-only mutation switch (BD-037)
// ============================================================================

/// The four ingest-side guards of the `GATE-TAPE-01 (f)` pipeline, in documented order
/// `250 -> 251 -> 252 -> 234`. The forecast ledger owns the other two (`221`, `226`); the full
/// order is `250 -> 251 -> 252 -> 221 -> 234 -> 226` (see [`crate::faults`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IngestGuard {
    /// `250 SourceUnregisteredOrMissing`: every row's source is registered and every gate source
    /// has a row.
    SourcePresent,
    /// `251 VintageManifestCorrupt`: the crossing seal (row count, `rows_blake3`, contract
    /// digests) and every CAS blob's BLAKE3 and SHA-256 content digests.
    ManifestIntact,
    /// `252 PopVintageMissing`: non-empty `data_vintage`, and `pop_vintage` on mortality sources.
    Vintaged,
    /// `234 SourceStale`: a gate-eligible read only of a fresh, correctly flagged row.
    FreshForGate,
}

impl IngestGuard {
    /// The ingest guards in documented evaluation order.
    pub const ORDER: [Self; 4] = [
        Self::SourcePresent,
        Self::ManifestIntact,
        Self::Vintaged,
        Self::FreshForGate,
    ];

    /// Catalogue refusal code raised by this guard.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::SourcePresent => 250,
            Self::ManifestIntact => 251,
            Self::Vintaged => 252,
            Self::FreshForGate => 234,
        }
    }
}

/// Which ingest guards run. Every shipped path uses [`IngestGuards::ALL`].
///
/// Outside `cfg(test)` this type is zero-sized and [`IngestGuards::enforces`] is the constant
/// `true`: no shipped build carries state that could switch a guard off. Only this crate's unit
/// tests can build a set with one guard disabled (`GATE-TAPE-01 (f)` mutation sensitivity).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct IngestGuards {
    #[cfg(test)]
    disabled: Option<IngestGuard>,
}

impl IngestGuards {
    /// Every guard enforced (the only value a shipped build can construct).
    pub(crate) const ALL: Self = Self {
        #[cfg(test)]
        disabled: None,
    };

    /// Whether `guard` is enforced.
    #[cfg(not(test))]
    #[must_use]
    pub(crate) const fn enforces(self, _guard: IngestGuard) -> bool {
        true
    }

    /// Whether `guard` is enforced.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn enforces(self, guard: IngestGuard) -> bool {
        self.disabled != Some(guard)
    }

    /// Test-only: every guard except `guard` (mutation-sensitivity tests).
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn without(guard: IngestGuard) -> Self {
        Self {
            disabled: Some(guard),
        }
    }
}

/// Default staleness threshold (days) for a read of `source_id`, as used by `fdcare-ingest read`:
/// paused StatCan `1.22` uses [`STATCAN_STALE_THRESHOLD_DAYS`], every other lane
/// [`MONTHLY_LANE_STALE_THRESHOLD_DAYS`].
#[must_use]
pub fn read_threshold_days(source_id: &str) -> u32 {
    if source_id == "1.22" {
        STATCAN_STALE_THRESHOLD_DAYS
    } else {
        MONTHLY_LANE_STALE_THRESHOLD_DAYS
    }
}

/// `252` guard: refuse an unvintaged pull (empty `data_vintage`).
pub fn guard_data_vintage(manifest: &SourceManifest) -> Result<(), SnapshotRefusal> {
    if manifest.data_vintage.trim().is_empty() {
        return Err(SnapshotRefusal::pop_vintage_missing(
            Some(manifest.source_id.clone()),
            "manifest data_vintage is empty (unvintaged pull refused)",
        ));
    }
    Ok(())
}

/// `252` guard (`INV-DATA-4`, `E320`): a mortality-rate claim requires a non-empty `pop_vintage`.
///
/// Mortality sources are [`MORTALITY_RATE_SOURCE_IDS`] rows that are not explicit `Missing`
/// lanes, or any row when `require_pop_vintage` is set.
pub fn guard_pop_vintage(
    manifest: &SourceManifest,
    require_pop_vintage: bool,
) -> Result<(), SnapshotRefusal> {
    let mortality_source = require_pop_vintage
        || (MORTALITY_RATE_SOURCE_IDS.contains(&manifest.source_id.as_str())
            && !manifest.capture_status.is_missing());
    if mortality_source {
        let missing_pv = manifest
            .pop_vintage
            .as_deref()
            .is_none_or(|s| s.trim().is_empty());
        if missing_pv {
            return Err(SnapshotRefusal::pop_vintage_missing(
                Some(manifest.source_id.clone()),
                format!(
                    "mortality-rate source '{}' missing mandatory pop_vintage (E320, INV-DATA-4)",
                    manifest.source_id
                ),
            ));
        }
    }
    Ok(())
}

/// `251` guard: the stored bytes must match the manifest's CAS BLAKE3 and publisher SHA-256.
pub fn guard_content_digest(
    manifest: &SourceManifest,
    bytes: &[u8],
) -> Result<(), SnapshotRefusal> {
    let actual_b3 = Digest32::blake3(bytes);
    if actual_b3 != manifest.cas_blake3 {
        return Err(SnapshotRefusal::manifest_corrupt(
            Some(manifest.source_id.clone()),
            format!(
                "CAS BLAKE3 mismatch: manifest={} actual={}",
                manifest.cas_blake3.to_hex(),
                actual_b3.to_hex()
            ),
        ));
    }
    let actual_sha = sha256_bytes(bytes);
    if actual_sha != manifest.content_sha256 {
        return Err(SnapshotRefusal::manifest_corrupt(
            Some(manifest.source_id.clone()),
            format!(
                "content SHA-256 mismatch: manifest={} actual={}",
                manifest.content_sha256.to_hex(),
                actual_sha.to_hex()
            ),
        ));
    }
    Ok(())
}

/// Evaluate freshness relative to `as_of_date` and a lane's staleness threshold (days).
///
/// Transition is strictly deterministic: `silent_days >= threshold_days` -> `Stale { silent_days }`.
#[must_use]
pub fn evaluate_freshness(
    last_pull_date: CivilDate,
    as_of_date: CivilDate,
    threshold_days: u32,
) -> FreshnessState {
    let delta = as_of_date.to_unix_days() - last_pull_date.to_unix_days();
    let silent_days = if delta <= 0 { 0u32 } else { delta as u32 };
    if silent_days >= threshold_days {
        FreshnessState::Stale { silent_days }
    } else {
        FreshnessState::Current
    }
}

/// Outcome of reading a `SourceManifest` for plain monitoring vs gate-eligible scoring.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SnapshotReadOutcome {
    /// Lane is fresh (`exit 0`).
    Fresh { manifest: SourceManifest },
    /// Lane is stale on a plain read (`exit 4`, `freshness_state: Stale`; `GATE-TAPE-01 (f)`).
    Stale {
        manifest: SourceManifest,
        silent_days: u32,
        threshold_days: u32,
    },
}

impl SnapshotReadOutcome {
    #[must_use]
    pub const fn exit_code(&self) -> i32 {
        match self {
            Self::Fresh { .. } => 0,
            Self::Stale { .. } => EXIT_STALE_LANE,
        }
    }
}

/// Validate a manifest read against staleness rules (`GATE-TAPE-01 (f)`, §10.7, §32.7):
/// - If a manifest claims `Current` while `silent_days >= threshold_days` (stale-unflagged),
///   refuses `234 SourceStale` (exit `6`).
/// - If the manifest is `Stale` and `gate_eligible == true`, refuses `234 SourceStale` (exit `6`).
/// - If the manifest is `Stale` and `gate_eligible == false`, returns `SnapshotReadOutcome::Stale`
///   (exit `4`).
pub fn read_manifest_with_staleness_check(
    manifest: &SourceManifest,
    as_of_date: CivilDate,
    threshold_days: u32,
    gate_eligible: bool,
) -> Result<SnapshotReadOutcome, SnapshotRefusal> {
    // Native StatCan rows bind the data clock into their immutable vintage key.
    // Re-fetching an unchanged cube cannot create a fresh observation or a new
    // scoreable release. Legacy rows keep their original conservative semantics.
    if manifest.source_id == "1.22"
        && let Some(observed) =
            crate::statcan::vintage_freshness(&manifest.data_vintage, as_of_date)?
    {
        let at_capture =
            crate::statcan::vintage_freshness(&manifest.data_vintage, manifest.pull_date_utc)?;
        if at_capture != Some(manifest.freshness) || as_of_date < manifest.pull_date_utc {
            return Err(SnapshotRefusal::source_stale(
                Some(manifest.source_id.clone()),
                "StatCan stored freshness disagrees with its authenticated source clock",
            ));
        }
        return match observed {
            FreshnessState::Stale { silent_days } if gate_eligible => {
                Err(SnapshotRefusal::source_stale(
                    Some(manifest.source_id.clone()),
                    format!(
                        "StatCan cube coverage is {silent_days} days old; gate-eligible read refused"
                    ),
                ))
            }
            FreshnessState::Stale { silent_days } => Ok(SnapshotReadOutcome::Stale {
                // The read projection must not invent a different stored manifest digest.
                manifest: manifest.clone(),
                silent_days,
                threshold_days: crate::statcan::STALE_AFTER_DAYS,
            }),
            _ => Ok(SnapshotReadOutcome::Fresh {
                manifest: manifest.clone(),
            }),
        };
    }
    let observed = evaluate_freshness(manifest.pull_date_utc, as_of_date, threshold_days);
    match (manifest.freshness, observed) {
        (FreshnessState::Current, FreshnessState::Stale { silent_days }) => {
            Err(SnapshotRefusal::source_stale(
                Some(manifest.source_id.clone()),
                format!(
                    "stale-unflagged manifest for '{}' ({silent_days} silent days >= threshold {threshold_days} while marked Current)",
                    manifest.source_id
                ),
            ))
        }
        (FreshnessState::Stale { silent_days }, _) => {
            if gate_eligible {
                Err(SnapshotRefusal::source_stale(
                    Some(manifest.source_id.clone()),
                    format!(
                        "gate-eligible read/scoring refused on Stale lane '{}' (silent_days={silent_days})",
                        manifest.tape_lane
                    ),
                ))
            } else {
                Ok(SnapshotReadOutcome::Stale {
                    manifest: manifest.clone(),
                    silent_days,
                    threshold_days,
                })
            }
        }
        (_, FreshnessState::Stale { silent_days }) => {
            if gate_eligible {
                Err(SnapshotRefusal::source_stale(
                    Some(manifest.source_id.clone()),
                    format!(
                        "gate-eligible read/scoring refused on Stale lane '{}' (silent_days={silent_days} >= {threshold_days})",
                        manifest.tape_lane
                    ),
                ))
            } else {
                let mut m = manifest.clone();
                m.freshness = FreshnessState::Stale { silent_days };
                Ok(SnapshotReadOutcome::Stale {
                    manifest: m,
                    silent_days,
                    threshold_days,
                })
            }
        }
        _ => Ok(SnapshotReadOutcome::Fresh {
            manifest: manifest.clone(),
        }),
    }
}

/// Enforce cutoff ordering for forecast/snapshot registration (`221 RegisteredAfterAvailability`).
pub fn check_registration_before_availability(
    source_id: &str,
    registered_at: DcInstant,
    availability_lower_bound: DcInstant,
) -> Result<(), SnapshotRefusal> {
    if registered_at >= availability_lower_bound {
        return Err(SnapshotRefusal::registered_after_availability(
            Some(source_id.to_owned()),
            format!(
                "backdated/late registration at {} >= availability lower bound {} (INV-FCST-1)",
                registered_at.as_micros(),
                availability_lower_bound.as_micros()
            ),
        ));
    }
    Ok(())
}

/// Enforce single-domain isolation (`INV-DATA-8`, `INV-FCST-4`, `226 PooledAuthorsOrLanes`).
pub fn validate_single_domain_cohort(manifests: &[SourceManifest]) -> Result<(), SnapshotRefusal> {
    let mut domains = BTreeSet::new();
    let mut tape_lanes = BTreeSet::new();
    for m in manifests {
        domains.insert(m.domain.as_str());
        tape_lanes.insert(m.tape_lane.as_str());
    }
    if domains.len() > 1 {
        return Err(SnapshotRefusal::pooled_domains_or_lanes(
            manifests.first().map(|m| m.source_id.clone()),
            format!(
                "cross-domain pooling forbidden (INV-DATA-8): attempted to pool domains {:?}",
                domains
            ),
        ));
    }
    if tape_lanes.len() > 1 {
        return Err(SnapshotRefusal::pooled_domains_or_lanes(
            manifests.first().map(|m| m.source_id.clone()),
            format!(
                "cross-lane pooling forbidden (INV-FCST-4): attempted to pool lanes {:?}",
                tape_lanes
            ),
        ));
    }
    Ok(())
}

/// Validate all semantic invariants on a `SourceManifest` (without disk I/O).
pub fn validate_manifest_semantics(
    manifest: &SourceManifest,
    catalog: Option<&SourceCatalog>,
    raw_bytes: Option<&[u8]>,
    require_pop_vintage: bool,
) -> Result<(), SnapshotRefusal> {
    validate_manifest_semantics_guarded(
        manifest,
        catalog,
        raw_bytes,
        require_pop_vintage,
        IngestGuards::ALL,
    )
}

/// [`validate_manifest_semantics`] with an explicit guard set. Shipped callers pass
/// [`IngestGuards::ALL`]; only unit tests can pass a set with one guard disabled.
pub(crate) fn validate_manifest_semantics_guarded(
    manifest: &SourceManifest,
    catalog: Option<&SourceCatalog>,
    raw_bytes: Option<&[u8]>,
    require_pop_vintage: bool,
    guards: IngestGuards,
) -> Result<(), SnapshotRefusal> {
    if manifest.source_id.trim().is_empty() {
        return Err(SnapshotRefusal::source_missing(
            None,
            "manifest source_id is empty",
        ));
    }
    if let Some(cat) = catalog {
        if guards.enforces(IngestGuard::SourcePresent) {
            cat.require_admitted(&manifest.source_id)?;
        } else if let Some(row) = cat.rows.get(&manifest.source_id) {
            refuse_excluded_row(&manifest.source_id, row)?;
        }
    }

    // Check T3 excluded rights disposition even without catalog lookup.
    if manifest.rights.disposition.is_excluded() {
        return Err(SnapshotRefusal::excluded_t3(
            Some(manifest.source_id.clone()),
            "manifest SourceRights carries Excluded disposition (INV-DATA-6)",
        ));
    }

    if !manifest.rights.respects_source_terms(&manifest.source_id) {
        return Err(SnapshotRefusal::terms_drift_quarantined(
            Some(manifest.source_id.clone()),
            "OPEN-DATA-3 internal-only source terms missing or weakened",
        ));
    }

    // G-TERMS-DRIFT / confirmed terms check.
    match manifest.rights.terms {
        TermsStatus::Confirmed(_) => {}
        TermsStatus::Unconfirmed => {
            return Err(SnapshotRefusal::terms_drift_quarantined(
                Some(manifest.source_id.clone()),
                "source terms are Unconfirmed; quarantined until terms are read (260)",
            ));
        }
        TermsStatus::Held { since } => {
            return Err(SnapshotRefusal::terms_drift_quarantined(
                Some(manifest.source_id.clone()),
                format!(
                    "source terms Held since {} under G-TERMS-DRIFT (260)",
                    since.as_micros()
                ),
            ));
        }
    }

    // INV-DATA-1: stored lane must agree with rights.derived_lane.
    let is_count_table = WONDER_SOURCE_IDS.contains(&manifest.source_id.as_str());
    let is_internal = manifest.lane == LicenceLane::InternalT2;
    let derived = manifest.rights.derived_lane(is_internal, is_count_table);
    if derived != Some(manifest.lane) {
        return Err(SnapshotRefusal::rights_label_weakened(
            Some(manifest.source_id.clone()),
            format!(
                "stored lane '{}' disagrees with derived lane {:?} (INV-DATA-1)",
                manifest.lane.as_str(),
                derived.map(LicenceLane::as_str)
            ),
        ));
    }

    // Unvintaged check (empty data_vintage -> 252).
    if guards.enforces(IngestGuard::Vintaged) {
        guard_data_vintage(manifest)?;
    }

    // ADR-DATA-09: WONDER sources require explicit SourceEditionId.
    if WONDER_SOURCE_IDS.contains(&manifest.source_id.as_str()) && manifest.edition.is_none() {
        return Err(SnapshotRefusal::edition_rule_mismatch(
            Some(manifest.source_id.clone()),
            format!(
                "WONDER source '{}' requires explicit SourceEditionId (ADR-DATA-09)",
                manifest.source_id
            ),
        ));
    }

    // INV-DATA-4 (E320): mortality-rate claims require explicit non-empty pop_vintage.
    if guards.enforces(IngestGuard::Vintaged) {
        guard_pop_vintage(manifest, require_pop_vintage)?;
    }

    // INV-P10 / G-PII-INGEST: zero PII in manifest or raw bytes.
    check_manifest_and_bytes_no_pii(manifest, raw_bytes)?;

    // Content digest consistency when raw bytes are provided.
    if let Some(bytes) = raw_bytes
        && guards.enforces(IngestGuard::ManifestIntact)
    {
        guard_content_digest(manifest, bytes)?;
    }

    Ok(())
}

// ============================================================================
// Immutable CAS & Append-Only Snapshot Store
// ============================================================================

const MAX_SNAPSHOT_HISTORY_BYTES: usize = 8 * 1024 * 1024;
const MAX_SNAPSHOT_HISTORY_RECORDS: usize = 4096;
const MAX_SNAPSHOT_MANIFEST_BYTES: usize = 16 * 1024;

struct SnapshotHistory {
    bytes: Vec<u8>,
    records: Vec<SourceManifest>,
}

fn snapshot_storage_error(error: aggregate::SnapshotError) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, error.to_string())
}

/// Check each ancestor before following it. Existing system ancestors need not
/// be private; new store directories use the publisher's private, synced mkdir.
fn snapshot_directory(path: &Path, create: bool) -> Result<(), SnapshotRefusal> {
    let mut ancestor = PathBuf::new();
    for component in path.components() {
        ancestor.push(component);
        match fs::symlink_metadata(&ancestor) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Err(error) if create && error.kind() == std::io::ErrorKind::NotFound => {
                aggregate::ensure_directory(&ancestor).map_err(snapshot_storage_error)?;
            }
            _ => {
                return Err(SnapshotRefusal::manifest_corrupt(
                    None,
                    format!("snapshot directory is invalid or inaccessible: {}", ancestor.display()),
                ));
            }
        }
    }
    Ok(())
}

/// Immutable content-addressed snapshot store (`cas/blake3/` + `manifests/` + append-only log).
#[derive(Clone, Debug)]
pub struct SnapshotStore {
    root: PathBuf,
}

/// Exclusive admission authority for one live store instance. The owned file
/// lock is released on drop; the guard cannot be cloned or constructed by callers.
///
/// The guard may move to another thread, but sharing a guard between concurrent
/// writers is rejected by the type system:
///
/// ```compile_fail
/// use fdcare_ingest::snapshot::{SnapshotStore, SourceManifest};
/// fn share_admission(store: &SnapshotStore, manifest: &SourceManifest, bytes: &[u8]) {
///     let admission = store.lock_admission().unwrap();
///     let shared = &admission;
///     std::thread::scope(|scope| {
///         scope.spawn(move || shared.admit_snapshot(manifest, Some(bytes), None, false));
///     });
/// }
/// ```
#[derive(Debug)]
#[must_use = "keep the admission guard alive through validation and publication"]
pub struct SnapshotAdmissionGuard<'a> {
    store: &'a SnapshotStore,
    _lock: fs::File,
    _not_sync: std::marker::PhantomData<std::cell::Cell<()>>,
}

impl SnapshotAdmissionGuard<'_> {
    pub(crate) fn require_store(&self, store: &SnapshotStore) -> Result<(), SnapshotRefusal> {
        if !std::ptr::eq(self.store, store) {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                "snapshot admission guard belongs to a different store instance",
            ));
        }
        self.store.validate_admission_lock(&self._lock)
    }

    /// Persist while retaining this same live admission guard. All ordinary
    /// snapshot guards still run; no recursive file lock is acquired.
    pub fn admit_snapshot(
        &self,
        manifest: &SourceManifest,
        raw_bytes: Option<&[u8]>,
        catalog: Option<&SourceCatalog>,
        require_pop_vintage: bool,
    ) -> Result<Digest32, SnapshotRefusal> {
        self.store.admit_snapshot_locked(
            self, manifest, raw_bytes, catalog, require_pop_vintage, IngestGuards::ALL,
        )
    }
}

impl SnapshotStore {
    /// Open or initialize a snapshot store at `root`.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, SnapshotRefusal> {
        let root = root.into();
        snapshot_directory(&root, true)?;
        for directory in ["cas/blake3", "manifests", "quarantine", ".pending"] {
            snapshot_directory(&root.join(directory), true)?;
        }
        let store = Self { root };
        // Establish the lock before no-write admission/refusal baselines are
        // observed. Merely opening a store does not acquire admission authority.
        let _lock_file = store.open_admission_lock()?;
        Ok(store)
    }

    fn invalid_admission_lock() -> SnapshotRefusal {
        SnapshotRefusal::manifest_corrupt(
            None,
            "snapshot admission lock is invalid or inaccessible",
        )
    }

    fn admission_lock_path(&self) -> Result<PathBuf, SnapshotRefusal> {
        let path = self.root.join("snapshot-admission.lock");
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path),
            _ => Err(Self::invalid_admission_lock()),
        }
    }

    fn open_admission_lock(&self) -> Result<fs::File, SnapshotRefusal> {
        let path = self.admission_lock_path()?;
        let mut options = fs::OpenOptions::new();
        options.create(true).truncate(false).read(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let lock = options
            .open(path)
            .map_err(|_| Self::invalid_admission_lock())?;
        self.validate_admission_lock(&lock)?;
        Ok(lock)
    }

    fn validate_admission_lock(&self, lock: &fs::File) -> Result<(), SnapshotRefusal> {
        let invalid = || SnapshotRefusal::manifest_corrupt(
            None, "snapshot admission lock changed or is not a regular file",
        );
        let opened = lock.metadata().map_err(|_| invalid())?;
        let current = fs::symlink_metadata(self.root.join("snapshot-admission.lock"))
            .map_err(|_| invalid())?;
        if !opened.is_file() || !current.is_file() || current.file_type().is_symlink() {
            return Err(invalid());
        }
        // The existing Unix filesystem-hardening convention: bind the open
        // handle to the post-open path by device and inode, without unsafe code.
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if opened.dev() != current.dev() || opened.ino() != current.ino() {
                return Err(invalid());
            }
        }
        Ok(())
    }

    /// Serialize all history/terms validation and publication for this store.
    /// Capture adapters that pre-publish interpretation inputs must retain the
    /// guard across their preflight, CAS writes and final guarded admission.
    pub fn lock_admission(&self) -> Result<SnapshotAdmissionGuard<'_>, SnapshotRefusal> {
        let lock = self.open_admission_lock()?;
        lock.lock().map_err(|_| SnapshotRefusal::manifest_corrupt(
            None, "cannot acquire snapshot admission lock",
        ))?;
        self.validate_admission_lock(&lock)?;
        Ok(SnapshotAdmissionGuard {
            store: self, _lock: lock, _not_sync: std::marker::PhantomData,
        })
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn cas_blob_path(&self, digest: Digest32) -> PathBuf {
        let hex = digest.to_hex();
        self.root.join("cas/blake3").join(&hex[..2]).join(hex)
    }

    #[must_use]
    pub fn manifest_file_path(&self, source_id: &str, manifest_digest: Digest32) -> PathBuf {
        let safe_src: String = source_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.root
            .join("manifests")
            .join(safe_src)
            .join(format!("{}.jsonl", manifest_digest.to_hex()))
    }

    #[must_use]
    pub fn history_log_path(&self) -> PathBuf {
        self.root.join("snapshot_history.jsonl")
    }

    /// `G-TERMS-DRIFT` hold record path for a held pull:
    /// `quarantine/<source>-<manifest digest>.terms-drift.jsonl`.
    #[must_use]
    pub fn terms_drift_hold_path(&self, manifest: &SourceManifest) -> PathBuf {
        self.root.join("quarantine").join(format!(
            "{}-{}.terms-drift.jsonl",
            manifest.source_id.replace('/', "_"),
            manifest.canonical_digest().to_hex()
        ))
    }

    /// Load all previously admitted `SourceManifest` rows from the append-only history log.
    pub fn load_history(&self) -> Result<Vec<SourceManifest>, SnapshotRefusal> {
        Ok(self.read_history()?.records)
    }

    /// Preserve the exact committed bytes, including archived v1 encoding, for
    /// the next atomic append. An unreadable history is never treated as empty.
    fn read_history(&self) -> Result<SnapshotHistory, SnapshotRefusal> {
        snapshot_directory(&self.root, false)?;
        let path = self.history_log_path();
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(SnapshotHistory { bytes: Vec::new(), records: Vec::new() });
            }
            Ok(_) => {}
            Err(error) => {
                return Err(SnapshotRefusal::manifest_corrupt(
                    None, format!("inspect snapshot history failed: {error}"),
                ));
            }
        }
        let bytes = aggregate::read_bounded(&path, MAX_SNAPSHOT_HISTORY_BYTES)
            .map_err(snapshot_storage_error)?;
        let corrupt = || SnapshotRefusal::manifest_corrupt(
            None, "snapshot history is not a bounded, canonical, consistent JSONL log",
        );
        let text = std::str::from_utf8(&bytes).map_err(|_| corrupt())?;
        if (!text.is_empty() && !text.ends_with('\n')) || text.contains('\r') {
            return Err(corrupt());
        }
        let mut records = Vec::new();
        let mut seen = BTreeSet::new();
        let mut captures = BTreeSet::new();
        let mut clocks = BTreeMap::new();
        let mut terms = BTreeMap::new();
        for line in text.lines() {
            if records.len() >= MAX_SNAPSHOT_HISTORY_RECORDS
                || line.len() + 1 > MAX_SNAPSHOT_MANIFEST_BYTES
            {
                return Err(corrupt());
            }
            let record = SourceManifest::from_json_line(line).map_err(|_| corrupt())?;
            if record.to_canonical_json() != line
                || !seen.insert(record.canonical_digest())
                || !captures.insert((
                    record.source_id.clone(), record.tape_lane.clone(),
                    record.pull_date_utc, record.data_vintage.clone(),
                ))
                || clocks.insert(
                    (record.source_id.clone(), record.tape_lane.clone()), record.fetched,
                ).is_some_and(|prior| prior > record.fetched)
                || terms.insert(record.source_id.clone(), record.terms_sha256)
                    .is_some_and(|prior| prior != record.terms_sha256)
            {
                return Err(corrupt());
            }
            records.push(record);
        }
        Ok(SnapshotHistory { bytes, records })
    }

    /// Return the latest admitted manifest for `source_id`, if any.
    pub fn latest_for_source(
        &self,
        source_id: &str,
    ) -> Result<Option<SourceManifest>, SnapshotRefusal> {
        let hist = self.load_history()?;
        Ok(hist.into_iter().rev().find(|m| m.source_id == source_id))
    }

    /// Record a new immutable snapshot pull (enforcing immutability, zero overwrite, zero backdate,
    /// `G-TERMS-DRIFT` 260, PII scrubbing, WONDER edition, mortality `pop_vintage`, and CAS SHA-256
    /// + BLAKE3 verification).
    pub fn admit_snapshot(
        &self,
        manifest: &SourceManifest,
        raw_bytes: Option<&[u8]>,
        catalog: Option<&SourceCatalog>,
        require_pop_vintage: bool,
    ) -> Result<Digest32, SnapshotRefusal> {
        self.admit_snapshot_guarded(
            manifest,
            raw_bytes,
            catalog,
            require_pop_vintage,
            IngestGuards::ALL,
        )
    }

    /// [`Self::admit_snapshot`] with an explicit guard set. Shipped callers pass
    /// [`IngestGuards::ALL`]; only unit tests can pass a set with one guard disabled.
    pub(crate) fn admit_snapshot_guarded(
        &self,
        manifest: &SourceManifest,
        raw_bytes: Option<&[u8]>,
        catalog: Option<&SourceCatalog>,
        require_pop_vintage: bool,
        guards: IngestGuards,
    ) -> Result<Digest32, SnapshotRefusal> {
        let admission = self.lock_admission()?;
        self.admit_snapshot_locked(
            &admission, manifest, raw_bytes, catalog, require_pop_vintage, guards,
        )
    }

    fn admit_snapshot_locked(
        &self,
        admission: &SnapshotAdmissionGuard<'_>,
        manifest: &SourceManifest,
        raw_bytes: Option<&[u8]>,
        catalog: Option<&SourceCatalog>,
        require_pop_vintage: bool,
        guards: IngestGuards,
    ) -> Result<Digest32, SnapshotRefusal> {
        admission.require_store(self)?;
        validate_manifest_semantics_guarded(
            manifest,
            catalog,
            raw_bytes,
            require_pop_vintage,
            guards,
        )?;
        if let Some(row) = catalog.and_then(|catalog| catalog.rows.get(&manifest.source_id)) {
            refuse_wider_lane(manifest, row)?;
        }

        let history = self.read_history()?;
        let manifest_digest = manifest.canonical_digest();
        let manifest_path = self.manifest_file_path(&manifest.source_id, manifest_digest);
        let line = format!("{}\n", manifest.to_canonical_json());
        if line.len() > MAX_SNAPSHOT_MANIFEST_BYTES
            || history.records.len() >= MAX_SNAPSHOT_HISTORY_RECORDS
            || history.bytes.len().saturating_add(line.len()) > MAX_SNAPSHOT_HISTORY_BYTES
        {
            return Err(SnapshotRefusal::manifest_corrupt(
                Some(manifest.source_id.clone()), "snapshot history capacity exceeded",
            ));
        }

        // Authenticate the committed history before publishing any new payload.
        // A history edit cannot silently rewrite the retained manifest it names.
        for previous in &history.records {
            let path = self.manifest_file_path(&previous.source_id, previous.canonical_digest());
            if let Some(parent) = path.parent() {
                snapshot_directory(parent, false)?;
            }
            let retained = aggregate::read_bounded(&path, MAX_SNAPSHOT_MANIFEST_BYTES)
                .map_err(snapshot_storage_error)?;
            if retained != format!("{}\n", previous.to_canonical_json()).as_bytes() {
                return Err(SnapshotRefusal::manifest_corrupt(
                    Some(previous.source_id.clone()),
                    "retained manifest differs from committed snapshot history",
                ));
            }
        }

        // A history row is the commit point. Exact orphan files from an
        // interrupted admission may be reused, but committed duplicates refuse.
        let prior_for_source: Vec<&SourceManifest> = history.records
            .iter()
            .filter(|m| m.source_id == manifest.source_id)
            .collect();

        for prev in &prior_for_source {
            if prev.pull_date_utc == manifest.pull_date_utc
                && prev.data_vintage == manifest.data_vintage
                && prev.tape_lane == manifest.tape_lane
            {
                return Err(SnapshotRefusal::manifest_corrupt(
                    Some(manifest.source_id.clone()),
                    format!(
                        "snapshot for ('{}', lane='{}', pull={}, vintage='{}') already admitted; overwrite forbidden",
                        manifest.source_id,
                        manifest.tape_lane,
                        manifest.pull_date_utc,
                        manifest.data_vintage
                    ),
                ));
            }
        }

        // 2. Search the same tape lane even if another lane was admitted later.
        if let Some(last) = prior_for_source.iter().rev()
            .find(|previous| previous.tape_lane == manifest.tape_lane)
            && manifest.fetched < last.fetched
        {
            tracing::warn!(
                source_id = %manifest.source_id,
                fetched_us = manifest.fetched.as_micros(),
                prior_fetched_us = last.fetched.as_micros(),
                refusal_code = "FDCARE-REF-221",
                "refused backdated pull timestamp"
            );
            return Err(SnapshotRefusal::registered_after_availability(
                Some(manifest.source_id.clone()),
                format!(
                    "backdated pull: fetched {} precedes prior admitted pull {} for '{}'",
                    manifest.fetched.as_micros(),
                    last.fetched.as_micros(),
                    manifest.source_id
                ),
            ));
        }

        if let Some(last) = prior_for_source.last() {
            // 3. G-TERMS-DRIFT (refusal 260): any change in `terms_sha256` holds the pull in
            //    quarantine without modifying earlier vintages.
            if manifest.terms_sha256 != last.terms_sha256 {
                let q_path = self.terms_drift_hold_path(manifest);
                let _ = fs::write(&q_path, format!("{}\n", manifest.to_canonical_json()));
                tracing::warn!(
                    source_id = %manifest.source_id,
                    prior_terms_sha256 = %last.terms_sha256.to_hex(),
                    new_terms_sha256 = %manifest.terms_sha256.to_hex(),
                    refusal_code = "FDCARE-REF-260",
                    "held pull in quarantine under G-TERMS-DRIFT"
                );
                return Err(SnapshotRefusal::terms_drift_quarantined(
                    Some(manifest.source_id.clone()),
                    format!(
                        "G-TERMS-DRIFT: terms_sha256 changed from {} to {} for '{}'; held until human re-reads terms",
                        last.terms_sha256.to_hex(),
                        manifest.terms_sha256.to_hex(),
                        manifest.source_id
                    ),
                ));
            }
        }

        // 4. Publish synced immutable objects. A retry after an interrupted
        // admission only reuses exact bytes; partial or conflicting files refuse.
        snapshot_directory(&self.root.join(".pending"), false)?;
        if let Some(bytes) = raw_bytes {
            let cas_path = self.cas_blob_path(manifest.cas_blake3);
            if let Some(parent) = cas_path.parent() {
                snapshot_directory(parent, true)?;
            }
            aggregate::publish_immutable(&self.root, &cas_path, bytes, bytes.len())
                .map_err(snapshot_storage_error)?;
        } else if !manifest.capture_status.is_missing() {
            return Err(SnapshotRefusal::source_missing(
                Some(manifest.source_id.clone()),
                "non-Missing manifest requires raw payload bytes for CAS persistence",
            ));
        }

        // 5. Make the manifest durable before atomically publishing the new
        // history. Readers observe either complete history, never a truncation.
        if let Some(parent) = manifest_path.parent() {
            snapshot_directory(parent, true)?;
        }
        aggregate::publish_immutable(
            &self.root, &manifest_path, line.as_bytes(), MAX_SNAPSHOT_MANIFEST_BYTES,
        ).map_err(snapshot_storage_error)?;
        let mut committed = history.bytes;
        committed.extend_from_slice(line.as_bytes());
        aggregate::replace_synced(&self.root, &self.history_log_path(), &committed)
            .map_err(snapshot_storage_error)?;

        tracing::info!(
            source_id = %manifest.source_id,
            tape_lane = %manifest.tape_lane,
            lane = %manifest.lane.as_str(),
            capture_status = %manifest.capture_status.kind_str(),
            cas_blake3 = %manifest.cas_blake3.to_hex(),
            content_sha256 = %manifest.content_sha256.to_hex(),
            terms_sha256 = %manifest.terms_sha256.to_hex(),
            manifest_digest = %manifest_digest.to_hex(),
            "admitted immutable FMT-VINTAGE-1 snapshot manifest"
        );

        Ok(manifest_digest)
    }

    /// Observe a missed operator pull without synthesizing or backfilling any missing period rows.
    ///
    /// Returns the degraded `FreshnessState` (`Stale { silent_days }` once `silent_days >= threshold_days`)
    /// and leaves `history_log_path()` untouched (zero silent backfill).
    pub fn observe_missed_pull(
        &self,
        source_id: &str,
        as_of_date: CivilDate,
        threshold_days: u32,
    ) -> Result<FreshnessState, SnapshotRefusal> {
        let Some(last) = self.latest_for_source(source_id)? else {
            return Err(SnapshotRefusal::source_missing(
                Some(source_id.to_owned()),
                format!("no prior snapshot exists for '{source_id}'"),
            ));
        };
        let state = evaluate_freshness(last.pull_date_utc, as_of_date, threshold_days);
        tracing::info!(
            source_id = %source_id,
            last_pull_date = %last.pull_date_utc,
            as_of_date = %as_of_date,
            freshness = %state.as_str(),
            silent_days = ?state.silent_days(),
            "missed operator pull observed; degraded without backfill"
        );
        Ok(state)
    }

    /// Verify a crossing in an existing store without initializing a writer.
    /// Frozen captures can omit the admission lock and empty directories.
    /// The producer must be pinned independently of the submitted manifest.
    pub fn verify_manifest(
        root: &Path,
        manifest_path: &Path,
        catalog: &SourceCatalog,
        expected_producer: Digest32,
    ) -> Result<VerifyCrossingReport, SnapshotRefusal> {
        snapshot_directory(root, false)?;
        // Keep the writer's path checks for entries that do exist. Inspect
        // cas before cas/blake3 so we never descend through a linked store.
        for name in ["cas", "cas/blake3", "manifests", "quarantine", ".pending"] {
            let path = root.join(name);
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                _ => {
                    return Err(SnapshotRefusal::manifest_corrupt(
                        None,
                        format!(
                            "snapshot directory is invalid or inaccessible: {}",
                            path.display()
                        ),
                    ));
                }
            }
        }
        let store = Self {
            root: root.to_path_buf(),
        };
        store.admission_lock_path()?;
        let raw = fs::read_to_string(manifest_path).map_err(|e| {
            SnapshotRefusal::manifest_corrupt(
                None,
                format!("read {}: {e}", manifest_path.display()),
            )
        })?;
        let crossing = CrossingManifest::from_jsonl(&raw)?;
        store.verify_crossing_from(&crossing, Some(catalog), expected_producer)
    }

    /// Re-derive and verify every CAS BLAKE3 + content SHA-256 digest for every non-Missing row
    /// inside a `CrossingManifest` (`FMT-CROSS-1`).
    pub fn verify_crossing(
        &self,
        crossing: &CrossingManifest,
        catalog: Option<&SourceCatalog>,
    ) -> Result<VerifyCrossingReport, SnapshotRefusal> {
        self.verify_crossing_from(crossing, catalog, crate::producer::closure_digest())
    }

    /// Verify an archived crossing against its independently pinned producer receipt.
    /// The expected receipt must come from the admission record, never the input crossing.
    pub fn verify_crossing_from(
        &self,
        crossing: &CrossingManifest,
        catalog: Option<&SourceCatalog>,
        expected_producer: Digest32,
    ) -> Result<VerifyCrossingReport, SnapshotRefusal> {
        crate::producer::verify_producer(crossing, expected_producer)?;
        crossing.verify_contract_bindings()?;
        let mut verified_blobs = 0usize;
        let mut missing_lanes = 0usize;
        for m in &crossing.manifests {
            if m.capture_status.is_missing() {
                validate_manifest_semantics(m, catalog, None, false)?;
                missing_lanes += 1;
                continue;
            }
            let bytes = self.read_cas_blob(m)?;
            validate_manifest_semantics(m, catalog, Some(&bytes), false)?;
            verified_blobs += 1;
        }
        Ok(VerifyCrossingReport {
            crossing_digest: crossing.canonical_digest().to_hex(),
            contract_digest: crossing.contract.digest().to_hex(),
            total_rows: crossing.manifests.len(),
            verified_blobs,
            missing_lanes,
        })
    }

    /// Read the CAS blob a manifest row points at, refusing `251` if it is unreadable.
    pub fn read_cas_blob(&self, manifest: &SourceManifest) -> Result<Vec<u8>, SnapshotRefusal> {
        let cas_path = self.cas_blob_path(manifest.cas_blake3);
        if let Some(parent) = cas_path.parent() {
            snapshot_directory(parent, false)?;
        }
        let unreadable = |e: std::io::Error| {
            SnapshotRefusal::manifest_corrupt(
                Some(manifest.source_id.clone()),
                format!("CAS blob missing at {}: {e}", cas_path.display()),
            )
        };
        if !fs::symlink_metadata(&cas_path)
            .map_err(unreadable)?
            .is_file()
        {
            return Err(SnapshotRefusal::manifest_corrupt(
                Some(manifest.source_id.clone()),
                format!("CAS blob is not a regular file at {}", cas_path.display()),
            ));
        }
        fs::read(&cas_path).map_err(unreadable)
    }
}

/// Verification summary emitted by `SnapshotStore::verify_crossing` and `fdcare-ingest verify`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VerifyCrossingReport {
    pub crossing_digest: String,
    pub contract_digest: String,
    pub total_rows: usize,
    pub verified_blobs: usize,
    pub missing_lanes: usize,
}

impl VerifyCrossingReport {
    #[must_use]
    pub fn to_json_line(&self) -> String {
        format!(
            "{{\"ok\":true,\"command\":\"verify\",\"crossing_digest\":\"{}\",\"contract_digest\":\"{}\",\"total_rows\":{},\"verified_blobs\":{},\"missing_lanes\":{}}}",
            self.crossing_digest,
            self.contract_digest,
            self.total_rows,
            self.verified_blobs,
            self.missing_lanes
        )
    }
}

// ============================================================================
// Read-Only `FD-FSQL-00` (`fsqlite =0.5.1`) Local Index Inspector
// ============================================================================

/// Summary returned by reading a snapshot SQLite index strictly in read-only mode via `FD-FSQL-00`
/// (`fsqlite =0.5.1`, never naming `asupersync` or `fsqlite::Cx` per `INV-CX-4`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReadonlySqliteSummary {
    pub db_path: String,
    pub table_count: i64,
    pub row_count: i64,
    pub query_only: bool,
}

/// Open an existing SQLite database strictly read-only via `fsqlite::blocking::Connection`
/// (`FD-FSQL-00`, `SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only = ON`) and return table/row counts.
pub fn inspect_readonly_sqlite_index(
    db_path: &Path,
) -> Result<ReadonlySqliteSummary, SnapshotRefusal> {
    use fsqlite::blocking::{Connection, OpenFlags};

    if !db_path.is_file() {
        return Err(SnapshotRefusal::source_missing(
            None,
            format!("SQLite snapshot index missing at {}", db_path.display()),
        ));
    }
    let conn =
        Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| {
            SnapshotRefusal::manifest_corrupt(
                None,
                format!(
                    "fsqlite read-only open failed for {}: {e}",
                    db_path.display()
                ),
            )
        })?;
    conn.execute_batch("PRAGMA query_only = ON;").map_err(|e| {
        SnapshotRefusal::manifest_corrupt(None, format!("fsqlite PRAGMA query_only failed: {e}"))
    })?;

    let table_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| {
            SnapshotRefusal::manifest_corrupt(None, format!("fsqlite read-only query failed: {e}"))
        })?;

    let has_manifests_table: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'snapshot_manifests'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let row_count = if has_manifests_table > 0 {
        conn.query_row("SELECT COUNT(*) FROM snapshot_manifests", [], |row| {
            row.get(0)
        })
        .map_err(|e| {
            SnapshotRefusal::manifest_corrupt(
                None,
                format!("fsqlite snapshot_manifests count failed: {e}"),
            )
        })?
    } else {
        0
    };

    tracing::info!(
        db_path = %db_path.display(),
        table_count,
        row_count,
        "inspected SQLite snapshot index read-only via FD-FSQL-00"
    );

    Ok(ReadonlySqliteSummary {
        db_path: db_path.display().to_string(),
        table_count,
        row_count,
        query_only: true,
    })
}

// ============================================================================
// Live Week-1 Public-Source Capture & Offline Fixture Runner
// ============================================================================

/// Specification of one §10.4 public-data lane for the real week-1 capture run.
#[derive(Clone, Debug)]
pub struct LiveLaneSpec {
    pub source_id: &'static str,
    pub tape_lane: &'static str,
    pub domain: &'static str,
    pub lane: LicenceLane,
    pub access: AccessState,
    pub requires_operator_wonder: bool,
    pub endpoint_url: Option<&'static str>,
    pub post_json_body: Option<&'static str>,
    pub default_pop_vintage: Option<&'static str>,
    pub default_edition: Option<(&'static str, &'static str)>,
    pub terms_label: &'static str,
    pub stale_threshold_days: u32,
}

/// Canonical week-1 capture matrix covering every §10.4 lane (7 lanes) plus CDC NCHS VSRR (`1.03`).
#[must_use]
pub fn week1_live_lane_specs() -> Vec<LiveLaneSpec> {
    vec![
        // 1. WONDER Provisional county × month, residence (operator web-form export under BD-003; zero scraping E321).
        LiveLaneSpec {
            source_id: "1.02",
            tape_lane: "wonder-provisional-residence",
            domain: "us-mortality-live",
            lane: LicenceLane::WonderSuppressed,
            access: AccessState::OperatorControlled,
            requires_operator_wonder: true,
            endpoint_url: None,
            post_json_body: None,
            default_pop_vintage: Some("PEP-2025"),
            default_edition: Some(("1.02", "wonder-provisional-2026-02-ci160")),
            terms_label: "CDC WONDER Data Use Restrictions (NCHS <=9 suppression, no re-identification)",
            stale_threshold_days: MONTHLY_LANE_STALE_THRESHOLD_DAYS,
        },
        // 2. WONDER Provisional county × month, occurrence basis (operator web-form export under BD-003; E321/E322).
        LiveLaneSpec {
            source_id: "1.02",
            tape_lane: "wonder-provisional-occurrence",
            domain: "us-mortality-live",
            lane: LicenceLane::WonderSuppressed,
            access: AccessState::OperatorControlled,
            requires_operator_wonder: true,
            endpoint_url: None,
            post_json_body: None,
            default_pop_vintage: Some("PEP-2025"),
            default_edition: Some(("1.02", "wonder-provisional-2026-02-ci160")),
            terms_label: "CDC WONDER Data Use Restrictions (NCHS <=9 suppression, no re-identification)",
            stale_threshold_days: MONTHLY_LANE_STALE_THRESHOLD_DAYS,
        },
        // 3. CDC NCHS VSRR Socrata (`1.03`, automatable T0 public-domain provisional mortality stream).
        LiveLaneSpec {
            source_id: "1.03",
            tape_lane: "cdc-vsrr-provisional",
            domain: "us-mortality-live",
            lane: LicenceLane::CoreT0T1,
            access: AccessState::BulkDownload,
            requires_operator_wonder: false,
            endpoint_url: Some("https://data.cdc.gov/resource/489q-934x.json?$limit=5"),
            post_json_body: None,
            default_pop_vintage: Some("PEP-2025"),
            default_edition: None,
            terms_label: "US Government public domain (CDC NCHS Socrata open data)",
            stale_threshold_days: MONTHLY_LANE_STALE_THRESHOLD_DAYS,
        },
        // 4. StatCan 13-10-0768-01 Provisional weekly deaths (WDS REST metadata; `Stale` when paused >45d).
        LiveLaneSpec {
            source_id: "1.22",
            tape_lane: "statcan-13-10-0768",
            domain: "ca-mortality-live",
            lane: LicenceLane::CoreT0T1,
            access: AccessState::BulkDownload,
            requires_operator_wonder: false,
            endpoint_url: Some("https://www150.statcan.gc.ca/t1/wds/rest/getCubeMetadata"),
            post_json_body: Some("[{\"productId\":13100768}]"),
            default_pop_vintage: Some("StatCan-17-10-0005-2025"),
            default_edition: None,
            terms_label: "Statistics Canada Open Licence (T1 attribution required)",
            stale_threshold_days: STATCAN_STALE_THRESHOLD_DAYS,
        },
        // 5. SCI EDGAR XBRL Revenues KPI (`7.02`, SEC EDGAR public companyconcept API; ~35 KiB pure JSON).
        LiveLaneSpec {
            source_id: "7.02",
            tape_lane: "issuer-kpi-sci-carriage",
            domain: "public-operators",
            lane: LicenceLane::CoreT0T1,
            access: AccessState::BulkDownload,
            requires_operator_wonder: false,
            endpoint_url: Some(
                "https://data.sec.gov/api/xbrl/companyconcept/CIK0000089089/us-gaap/Revenues.json",
            ),
            post_json_body: None,
            default_pop_vintage: None,
            default_edition: None,
            terms_label: "SEC EDGAR public filings (US Government T0, honest User-Agent)",
            stale_threshold_days: QUARTERLY_LANE_STALE_THRESHOLD_DAYS,
        },
        // 6. CPI Funeral expenses `CUUR0000SEGD02` (`2.04`, BLS Public API v1).
        LiveLaneSpec {
            source_id: "2.04",
            tape_lane: "cpi-segd02",
            domain: "prices-labour",
            lane: LicenceLane::CoreT0T1,
            access: AccessState::BulkDownload,
            requires_operator_wonder: false,
            endpoint_url: Some("https://api.bls.gov/publicAPI/v1/timeseries/data/CUUR0000SEGD02"),
            post_json_body: None,
            default_pop_vintage: None,
            default_edition: None,
            terms_label: "US BLS Public Data API v1 (US Government public domain T0)",
            stale_threshold_days: MONTHLY_LANE_STALE_THRESHOLD_DAYS,
        },
        // 7. TX TFSC crematory annual counts (`3.03`, TX Funeral Service Commission agency reports JSON index).
        LiveLaneSpec {
            source_id: "3.03",
            tape_lane: "tx-crematory-annual",
            domain: "cremation-mix",
            // T2: a regulator's counts are for internal calibration (plan §32, rights class R-08).
            lane: LicenceLane::InternalT2,
            access: AccessState::PublicIndividualDocument,
            requires_operator_wonder: false,
            endpoint_url: Some(
                "https://tfsc.texas.gov/wp-json/wp/v2/pages?slug=agency-reports-plans",
            ),
            post_json_body: None,
            default_pop_vintage: None,
            default_edition: None,
            terms_label: "Texas Funeral Service Commission public agency report (T1)",
            stale_threshold_days: ANNUAL_LANE_STALE_THRESHOLD_DAYS,
        },
        // 8. WONDER Final county × year (`1.01`, operator web-form export under BD-003; zero scraping E321).
        LiveLaneSpec {
            source_id: "1.01",
            tape_lane: "wonder-final-annual",
            domain: "us-mortality-final",
            lane: LicenceLane::WonderSuppressed,
            access: AccessState::OperatorControlled,
            requires_operator_wonder: true,
            endpoint_url: None,
            post_json_body: None,
            default_pop_vintage: Some("PEP-2025"),
            default_edition: Some(("1.01", "wonder-final-2024-mcd")),
            terms_label: "CDC WONDER Data Use Restrictions (NCHS <=9 suppression, no re-identification)",
            stale_threshold_days: ANNUAL_LANE_STALE_THRESHOLD_DAYS,
        },
    ]
}

fn current_utc_instant_and_date() -> (DcInstant, CivilDate) {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let micros = i64::try_from(dur.as_micros()).unwrap_or(0);
    let instant = DcInstant::from_micros(micros);
    let days = i64::try_from(dur.as_secs() / 86_400).unwrap_or(0);
    let date = CivilDate::from_unix_days(days)
        .unwrap_or_else(|_| CivilDate::new(2026, 11, 30).expect("fallback civil date valid"));
    (instant, date)
}

fn fetch_live_http_bytes(
    url: &str,
    post_json_body: Option<&str>,
) -> Result<(u16, Vec<u8>), String> {
    if std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1") {
        return Err("offline network-denied sandbox (FDCARE_E2E_NET_DENIED=1)".to_owned());
    }
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "-L",
        "--max-time",
        "20",
        "-A",
        "FrankenDeathcare/0.1 (public-data-snapshotter; contact: research@frankendeathcare.invalid)",
        "-w",
        "\nFDCARE_HTTP_STATUS:%{http_code}",
    ]);
    if let Some(body) = post_json_body {
        cmd.args(["-H", "Content-Type: application/json", "-d", body]);
    }
    cmd.arg(url);

    let out = cmd
        .output()
        .map_err(|e| format!("failed spawning curl for {url}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "curl exited {} for {url}: {}",
            out.status,
            err.trim()
        ));
    }
    let marker = b"\nFDCARE_HTTP_STATUS:";
    let Some(pos) = out.stdout.windows(marker.len()).rposition(|w| w == marker) else {
        return Err(format!("missing HTTP status marker from curl for {url}"));
    };
    let body_bytes = out.stdout[..pos].to_vec();
    let status_str = String::from_utf8_lossy(&out.stdout[pos + marker.len()..]);
    let status = status_str
        .trim()
        .parse::<u16>()
        .map_err(|e| format!("invalid HTTP status '{}': {e}", status_str.trim()))?;
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status} from {url}"));
    }
    Ok((status, body_bytes))
}

/// Execute the real week-1 snapshot capture across every §10.4 lane:
/// - Automatable endpoints fetch live bytes, compute real SHA-256 + BLAKE3, run `G-PII-INGEST`,
///   and store raw bytes in CAS.
/// - Non-automatable lanes (operator WONDER web-form exports under BD-003) and any unreachable
///   endpoint receive explicit `CaptureStatus::Missing` rows naming why — never a silent gap and
///   never a fixture passed off as live.
pub fn run_live_week1_capture(
    out_dir: &Path,
    sources_registry_path: &Path,
) -> Result<(CrossingManifest, PathBuf), SnapshotRefusal> {
    let catalog = SourceCatalog::load_from_path(sources_registry_path)?;
    let store = SnapshotStore::open(out_dir)?;
    let (fetched, pull_date_utc) = current_utc_instant_and_date();
    let mut manifests = Vec::new();

    for spec in week1_live_lane_specs() {
        let _row = catalog.require_admitted(spec.source_id)?;
        let terms_sha256 = sha256_bytes(spec.terms_label.as_bytes());
        let terms_b3 = Digest32::blake3(spec.terms_label.as_bytes());
        let lineage = Digest32::blake3(
            format!("fdcare:live-pull:{}:{}", spec.source_id, spec.tape_lane).as_bytes(),
        );
        let rights = match spec.lane {
            LicenceLane::WonderSuppressed => {
                SourceRights::wonder_suppressed(lineage, terms_b3, "NCHS-9")
            }
            LicenceLane::InternalT2 => SourceRights::internal_t2(lineage, terms_b3),
            _ => SourceRights::public_core(lineage, terms_b3),
        }.for_source(spec.source_id);
        let edition = spec
            .default_edition
            .map(|(s, e)| SourceEditionId::new(s, e).expect("static live edition spec valid"));

        let (raw_bytes_opt, capture_status, data_vintage, freshness) = if spec
            .requires_operator_wonder
        {
            (
                    None,
                    CaptureStatus::Missing {
                        reason: "operator WONDER web-form export performed under BD-003 (zero scraping, E321)".to_owned(),
                        operator_bead: Some("BD-003".to_owned()),
                    },
                    format!("pending-operator-{}", pull_date_utc),
                    FreshnessState::MonthlyBatchPending,
                )
        } else if let Some(url) = spec.endpoint_url {
            match fetch_live_http_bytes(url, spec.post_json_body) {
                Ok((http_status, bytes)) => {
                    // Trim large SEC submissions JSON to deterministic prefix summary ONLY if
                    // > 256 KiB? No: store exact raw bytes hashed; for SEC CIK JSON (which can
                    // be ~600 KiB), keep exact bytes so SHA-256 & BLAKE3 match 100% verbatim!
                    let source_clock = if spec.source_id == "1.22" {
                        crate::statcan::StatCanMetadata::parse(&bytes).and_then(|metadata| {
                            let freshness = metadata.capture_freshness(fetched)?;
                            Ok((metadata.vintage_key(), freshness))
                        })
                    } else {
                        Ok((format!("live-{pull_date_utc}"), FreshnessState::Current))
                    };
                    match source_clock {
                        Ok((vintage, freshness)) => {
                            let byte_len = bytes.len() as u64;
                            (
                                Some(bytes),
                                CaptureStatus::Captured {
                                    url: url.to_owned(),
                                    http_status,
                                    byte_len,
                                },
                                vintage,
                                freshness,
                            )
                        }
                        Err(refusal) => (
                            None,
                            CaptureStatus::Missing {
                                reason: format!("source metadata refused: {}", refusal.detail),
                                operator_bead: Some("BD-039".to_owned()),
                            },
                            format!("uninterpretable-{pull_date_utc}"),
                            FreshnessState::MonthlyBatchPending,
                        ),
                    }
                }
                Err(err_reason) => (
                    None,
                    CaptureStatus::Missing {
                        reason: format!("live fetch unavailable: {err_reason}"),
                        operator_bead: Some("BD-003".to_owned()),
                    },
                    format!("unavailable-{pull_date_utc}"),
                    FreshnessState::MonthlyBatchPending,
                ),
            }
        } else {
            (
                None,
                CaptureStatus::Missing {
                    reason: "no automated endpoint configured; operator capture under BD-003"
                        .to_owned(),
                    operator_bead: Some("BD-003".to_owned()),
                },
                format!("pending-operator-{pull_date_utc}"),
                FreshnessState::MonthlyBatchPending,
            )
        };

        let (cas_blake3, content_sha256, pii_att) = match &raw_bytes_opt {
            Some(bytes) => {
                // Pre-persistence G-PII-INGEST check on live bytes before touching disk.
                let b3 = Digest32::blake3(bytes);
                let s256 = sha256_bytes(bytes);
                let att = Digest32::blake3(
                    format!("fdcare:pii-scrub-ok:v1:{}:{}", spec.source_id, b3.to_hex()).as_bytes(),
                );
                (b3, s256, Some(att))
            }
            None => (Digest32::blake3(b""), sha256_bytes(b""), None),
        };

        let manifest = SourceManifest {
            wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
            resolver: None,
            source_id: spec.source_id.to_owned(),
            tape_lane: spec.tape_lane.to_owned(),
            domain: spec.domain.to_owned(),
            lane: spec.lane,
            pull_date_utc,
            fetched,
            data_vintage,
            pop_vintage: spec.default_pop_vintage.map(str::to_owned),
            cas_blake3,
            content_sha256,
            terms_sha256,
            rights,
            edition,
            access: spec.access,
            acquisition: None,
            pii_stripped_attestation: pii_att,
            freshness,
            capture_status,
        };

        store.admit_snapshot(&manifest, raw_bytes_opt.as_deref(), Some(&catalog), false)?;
        manifests.push(manifest);
    }

    let producer_receipt = crate::producer::closure_digest();
    let crossing = CrossingManifest::build(
        manifests,
        producer_receipt,
        VerificationStatus::OperationallyObserved,
    );
    let out_manifest_path = out_dir.join("week1_manifest.jsonl");
    fs::write(&out_manifest_path, crossing.to_canonical_jsonl().as_bytes()).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(
            None,
            format!("write {} failed: {e}", out_manifest_path.display()),
        )
    })?;
    let mut rows_only = String::new();
    for m in &crossing.manifests {
        rows_only.push_str(&m.to_canonical_json());
        rows_only.push('\n');
    }
    let out_rows_path = out_dir.join("week1_rows.jsonl");
    fs::write(&out_rows_path, rows_only.as_bytes()).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(
            None,
            format!("write {} failed: {e}", out_rows_path.display()),
        )
    })?;

    Ok((crossing, out_manifest_path))
}

/// Recorded synthetic fixture bundle used deterministically in offline `e2e:snapshot-day1` and
/// unit tests (always explicitly tagged `CaptureStatus::Fixture`, never passed off as live!).
pub fn run_fixture_snapshot_set(
    out_dir: &Path,
    sources_registry_path: &Path,
    trigger_terms_drift: bool,
) -> Result<(CrossingManifest, PathBuf), SnapshotRefusal> {
    let catalog = SourceCatalog::load_from_path(sources_registry_path)?;
    let store = SnapshotStore::open(out_dir)?;
    let pull_date_utc = CivilDate::new(2026, 11, 30).expect("valid fixed fixture date");
    let base_fetched = DcInstant::from_micros(1_796_040_000_000_000);

    struct FixtureRowSpec<'a> {
        sid: &'a str,
        tape_lane: &'a str,
        domain: &'a str,
        lane: LicenceLane,
        vintage: &'a str,
        pop_v: Option<&'a str>,
        ed_opt: Option<(&'a str, &'a str)>,
        payload: &'a [u8],
        terms_text: &'a str,
        fresh: FreshnessState,
    }

    let fixture_rows: &[FixtureRowSpec<'_>] = &[
        FixtureRowSpec {
            sid: "1.02",
            tape_lane: "wonder-provisional-residence",
            domain: "us-mortality-live",
            lane: LicenceLane::WonderSuppressed,
            vintage: "2026-10-provisional",
            pop_v: Some("PEP-2025"),
            ed_opt: Some(("1.02", "wonder-provisional-2026-02-ci160")),
            payload: b"county_fips\tmonth\tdeaths\n48201\t2026-10\t2410\n48001\t2026-10\tSuppressed\n",
            terms_text: "CDC WONDER terms v1",
            fresh: FreshnessState::Current,
        },
        FixtureRowSpec {
            sid: "1.22",
            tape_lane: "statcan-13-10-0768",
            domain: "ca-mortality-live",
            lane: LicenceLane::CoreT0T1,
            vintage: "2026-07-09-batch",
            pop_v: Some("StatCan-17-10-0005-2025"),
            ed_opt: None,
            payload: b"{\"productId\":13100768,\"releaseTime\":\"2026-07-09\",\"status\":\"paused\"}\n",
            terms_text: "StatCan Open Licence v1",
            fresh: FreshnessState::Stale { silent_days: 144 },
        },
        FixtureRowSpec {
            sid: "2.04",
            tape_lane: "cpi-segd02",
            domain: "prices-labour",
            lane: LicenceLane::CoreT0T1,
            vintage: "2026-10",
            pop_v: None,
            ed_opt: None,
            payload: b"{\"seriesID\":\"CUUR0000SEGD02\",\"period\":\"M10\",\"value\":\"332.4\"}\n",
            terms_text: "BLS Public API v1 terms",
            fresh: FreshnessState::Current,
        },
        FixtureRowSpec {
            sid: "7.02",
            tape_lane: "issuer-kpi-sci-carriage",
            domain: "public-operators",
            lane: LicenceLane::CoreT0T1,
            vintage: "9M-2026-EX99.1",
            pop_v: None,
            ed_opt: None,
            payload: b"{\"cik\":\"0000089089\",\"form\":\"8-K\",\"item\":\"EX-99.1\",\"rev_usd_m\":\"3307.0\"}\n",
            terms_text: "SEC EDGAR public filings v1",
            fresh: FreshnessState::Current,
        },
    ];

    let mut manifests = Vec::with_capacity(fixture_rows.len());
    for (idx, row) in fixture_rows.iter().enumerate() {
        let FixtureRowSpec {
            sid,
            tape_lane,
            domain,
            lane,
            vintage,
            pop_v,
            ed_opt,
            payload,
            terms_text,
            fresh,
        } = *row;
        let cas_b3 = Digest32::blake3(payload);
        let content_sha = sha256_bytes(payload);
        let terms_sha = sha256_bytes(terms_text.as_bytes());
        let terms_b3 = Digest32::blake3(terms_text.as_bytes());
        let lineage = Digest32::blake3(format!("fixture:day1:{sid}:{tape_lane}").as_bytes());
        let rights = match lane {
            LicenceLane::WonderSuppressed => {
                SourceRights::wonder_suppressed(lineage, terms_b3, "NCHS-9")
            }
            _ => SourceRights::public_core(lineage, terms_b3),
        };
        let edition = ed_opt.map(|(s, e)| SourceEditionId::new(s, e).expect("fixture edition"));
        let pii_att =
            Digest32::blake3(format!("fixture:pii-ok:{sid}:{}", cas_b3.to_hex()).as_bytes());
        let manifest = SourceManifest {
            wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
            resolver: None,
            source_id: sid.to_owned(),
            tape_lane: tape_lane.to_owned(),
            domain: domain.to_owned(),
            lane,
            pull_date_utc,
            fetched: DcInstant::from_micros(base_fetched.as_micros() + (idx as i64) * 1_000_000),
            data_vintage: vintage.to_owned(),
            pop_vintage: pop_v.map(str::to_owned),
            cas_blake3: cas_b3,
            content_sha256: content_sha,
            terms_sha256: terms_sha,
            rights,
            edition,
            access: AccessState::BulkDownload,
            acquisition: None,
            pii_stripped_attestation: Some(pii_att),
            freshness: fresh,
            capture_status: CaptureStatus::Fixture {
                fixture_id: format!("fixture-day1-{sid}-{tape_lane}"),
                byte_len: payload.len() as u64,
            },
        };
        store.admit_snapshot(&manifest, Some(payload), Some(&catalog), false)?;
        manifests.push(manifest);
    }

    if trigger_terms_drift {
        // Second pull for 2.04 with changed terms_sha256 -> MUST hold & refuse 260 (G-TERMS-DRIFT).
        let payload2 =
            b"{\"seriesID\":\"CUUR0000SEGD02\",\"period\":\"M11\",\"value\":\"333.1\"}\n";
        let drifted_terms = "BLS Public API v2 DRIFTED TERMS (requires human review)";
        let terms_b3 = Digest32::blake3(drifted_terms.as_bytes());
        let cas_b3 = Digest32::blake3(payload2);
        let drifted = SourceManifest {
            wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
            resolver: None,
            source_id: "2.04".to_owned(),
            tape_lane: "cpi-segd02".to_owned(),
            domain: "prices-labour".to_owned(),
            lane: LicenceLane::CoreT0T1,
            pull_date_utc: CivilDate::new(2026, 12, 1).expect("valid date"),
            fetched: DcInstant::from_micros(base_fetched.as_micros() + 86_400_000_000),
            data_vintage: "2026-11".to_owned(),
            pop_vintage: None,
            cas_blake3: cas_b3,
            content_sha256: sha256_bytes(payload2),
            terms_sha256: sha256_bytes(drifted_terms.as_bytes()),
            rights: SourceRights::public_core(Digest32::blake3(b"fixture:day1:2.04:v2"), terms_b3),
            edition: None,
            access: AccessState::BulkDownload,
            acquisition: None,
            pii_stripped_attestation: Some(Digest32::blake3(b"fixture:pii-ok:2.04:v2")),
            freshness: FreshnessState::Current,
            capture_status: CaptureStatus::Fixture {
                fixture_id: "fixture-day1-2.04-terms-drift".to_owned(),
                byte_len: payload2.len() as u64,
            },
        };
        store.admit_snapshot(&drifted, Some(payload2), Some(&catalog), false)?;
    }

    let producer_receipt = crate::producer::closure_digest();
    let crossing =
        CrossingManifest::build(manifests, producer_receipt, VerificationStatus::FaultTested);
    let out_manifest_path = out_dir.join("day1_fixture_manifest.jsonl");
    fs::write(&out_manifest_path, crossing.to_canonical_jsonl().as_bytes()).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(
            None,
            format!("write {} failed: {e}", out_manifest_path.display()),
        )
    })?;

    Ok((crossing, out_manifest_path))
}

/// Exercise any named fault scenario cleanly for CLI / `e2e:snapshot-day1` / BD-037 verification.
pub fn run_fault_probe(
    kind: &str,
    sources_registry_path: &Path,
    scratch_dir: &Path,
) -> Result<(), SnapshotRefusal> {
    let catalog = SourceCatalog::load_from_path(sources_registry_path)?;
    let store = SnapshotStore::open(scratch_dir)?;
    let pull_date = CivilDate::new(2026, 11, 30).expect("valid date");
    let fetched = DcInstant::from_micros(1_796_040_000_000_000);
    let base_payload = b"{\"seriesID\":\"CUUR0000SEGD02\",\"value\":\"332.4\"}\n";
    let base_terms_sha = sha256_bytes(b"terms-v1");
    let base_terms_b3 = Digest32::blake3(b"terms-v1");
    let base_lineage = Digest32::blake3(b"fault-probe-lineage");

    let make_core = |sid: &str, lane_name: &str, domain: &str, payload: &[u8]| SourceManifest {
        wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
        resolver: None,
        source_id: sid.to_owned(),
        tape_lane: lane_name.to_owned(),
        domain: domain.to_owned(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: pull_date,
        fetched,
        data_vintage: "2026-10".to_owned(),
        pop_vintage: None,
        cas_blake3: Digest32::blake3(payload),
        content_sha256: sha256_bytes(payload),
        terms_sha256: base_terms_sha,
        rights: SourceRights::public_core(base_lineage, base_terms_b3),
        edition: None,
        access: AccessState::BulkDownload,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(b"pii-ok")),
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::Fixture {
            fixture_id: format!("fault-{kind}"),
            byte_len: payload.len() as u64,
        },
    };

    match kind {
        "missing" => {
            let m = make_core("99.99", "unknown-lane", "unknown", base_payload);
            store.admit_snapshot(&m, Some(base_payload), Some(&catalog), false)?;
            Ok(())
        }
        "corrupt" => {
            let mut m = make_core("2.04", "cpi-segd02", "prices-labour", base_payload);
            m.content_sha256 = sha256_bytes(b"different-bytes");
            store.admit_snapshot(&m, Some(base_payload), Some(&catalog), false)?;
            Ok(())
        }
        "unvintaged" => {
            let m = make_core(
                "1.03",
                "cdc-vsrr-provisional",
                "us-mortality-live",
                base_payload,
            );
            store.admit_snapshot(&m, Some(base_payload), Some(&catalog), true)?;
            Ok(())
        }
        "backdated" => check_registration_before_availability(
            "2.04",
            DcInstant::from_micros(2_000_000_000_000_000),
            DcInstant::from_micros(1_900_000_000_000_000),
        ),
        "stale-unflagged" => {
            let mut m = make_core(
                "1.22",
                "statcan-13-10-0768",
                "ca-mortality-live",
                base_payload,
            );
            m.pull_date_utc = CivilDate::new(2026, 7, 9).expect("valid date");
            m.pop_vintage = Some("StatCan-17-10-0005-2025".to_owned());
            m.freshness = FreshnessState::Current;
            let _ = read_manifest_with_staleness_check(
                &m,
                CivilDate::new(2026, 11, 30).expect("valid date"),
                STATCAN_STALE_THRESHOLD_DAYS,
                false,
            )?;
            Ok(())
        }
        "cross-domain-pooled" => {
            let m1 = make_core("2.04", "cpi-segd02", "prices-labour", base_payload);
            let m2 = make_core(
                "7.02",
                "issuer-kpi-sci-carriage",
                "public-operators",
                base_payload,
            );
            validate_single_domain_cohort(&[m1, m2])
        }
        "terms-drift" => {
            let m1 = make_core("2.04", "cpi-segd02", "prices-labour", base_payload);
            store.admit_snapshot(&m1, Some(base_payload), Some(&catalog), false)?;
            let mut m2 = make_core("2.04", "cpi-segd02", "prices-labour", b"{\"v\":2}\n");
            m2.pull_date_utc = CivilDate::new(2026, 12, 1).expect("valid date");
            m2.fetched = DcInstant::from_micros(fetched.as_micros() + 86_400_000_000);
            m2.data_vintage = "2026-11".to_owned();
            m2.terms_sha256 = sha256_bytes(b"terms-v2-drifted");
            store.admit_snapshot(&m2, Some(b"{\"v\":2}\n"), Some(&catalog), false)?;
            Ok(())
        }
        "pii" => {
            let pii_bytes = b"Decedent: synthetic-check SSN 123-45-6789\n";
            let m = make_core("2.04", "cpi-segd02", "prices-labour", pii_bytes);
            store.admit_snapshot(&m, Some(pii_bytes), Some(&catalog), false)?;
            Ok(())
        }
        "wonder-no-edition" => {
            let mut m = make_core(
                "1.02",
                "wonder-provisional-residence",
                "us-mortality-live",
                base_payload,
            );
            m.lane = LicenceLane::WonderSuppressed;
            m.rights = SourceRights::wonder_suppressed(base_lineage, base_terms_b3, "NCHS-9");
            m.pop_vintage = Some("PEP-2025".to_owned());
            m.edition = None;
            store.admit_snapshot(&m, Some(base_payload), Some(&catalog), true)?;
            Ok(())
        }
        other => Err(SnapshotRefusal::manifest_corrupt(
            None,
            format!("unknown fault kind '{other}'"),
        )),
    }
}

// ============================================================================
// Minimal Deterministic JSON Parser & Canonical JSON Encoders (Zero Serde)
// ============================================================================

fn encode_crossing_contract_json(c: &CrossingContract, out: &mut String) {
    let det_str = match c.determinism {
        DeterminismClass::Exact => "Exact",
        DeterminismClass::BitwisePortable => "BitwisePortable",
        DeterminismClass::DeterministicPerIsa => "DeterministicPerIsa",
        DeterminismClass::ThreadVariant => "ThreadVariant",
    };
    out.push_str("{\"determinism\":");
    push_json_str(out, det_str);
    out.push_str(",\"lineage\":");
    push_json_str(out, &c.lineage.to_hex());
    out.push_str(",\"manifests\":[");
    for (idx, m) in c.manifests.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_str(out, &m.to_hex());
    }
    out.push_str("],\"producer\":");
    push_json_str(out, &c.producer.to_hex());
    out.push_str(",\"rights\":");
    push_json_str(out, &c.rights.to_hex());
    out.push_str(",\"schema\":");
    push_json_str(out, &c.schema.to_hex());
    out.push_str(",\"status\":");
    push_json_str(out, c.status.as_str());
    out.push_str(",\"uncertainty\":");
    push_json_str(out, c.uncertainty.as_str());
    out.push('}');
}

fn decode_crossing_contract_json(val: &JsonValue) -> Result<CrossingContract, SnapshotRefusal> {
    let obj = val.as_object().ok_or_else(|| {
        SnapshotRefusal::manifest_corrupt(None, "CrossingContract must be JSON object")
    })?;
    let parse_d32 = |key: &str| -> Result<Digest32, SnapshotRefusal> {
        Digest32::from_hex(req_json_str(obj, key, None)?).map_err(|e| {
            SnapshotRefusal::manifest_corrupt(None, format!("bad CrossingContract.{key} hex: {e}"))
        })
    };
    let schema = parse_d32("schema")?;
    let rights = parse_d32("rights")?;
    let lineage = parse_d32("lineage")?;
    let producer = parse_d32("producer")?;
    let determinism = DeterminismClass::parse(req_json_str(obj, "determinism", None)?)
        .map_err(|e| SnapshotRefusal::manifest_corrupt(None, format!("bad determinism: {e}")))?;
    let uncertainty = UncertaintyForm::parse(req_json_str(obj, "uncertainty", None)?)
        .map_err(|e| SnapshotRefusal::manifest_corrupt(None, format!("bad uncertainty: {e}")))?;
    let status = VerificationStatus::parse(req_json_str(obj, "status", None)?)
        .map_err(|e| SnapshotRefusal::manifest_corrupt(None, format!("bad status: {e}")))?;
    let arr = obj
        .get("manifests")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(None, "CrossingContract missing manifests array")
        })?;
    let mut manifests = Vec::with_capacity(arr.len());
    for item in arr {
        let hex = item.as_str().ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(None, "CrossingContract.manifests item must be str")
        })?;
        manifests.push(Digest32::from_hex(hex).map_err(|e| {
            SnapshotRefusal::manifest_corrupt(None, format!("bad manifest digest hex: {e}"))
        })?);
    }
    Ok(CrossingContract {
        schema,
        rights,
        lineage,
        manifests,
        determinism,
        producer,
        uncertainty,
        status,
    })
}

// ============================================================================
// Frozen Format Golden Generator (`FMT-VINTAGE-1` & `FMT-CROSS-1`, BD-009)
// ============================================================================

/// Summary returned after writing `FMT-VINTAGE-1.golden.toml` and `FMT-CROSS-1.golden.toml`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GeneratedGoldensSummary {
    pub vintage_golden_blake3: String,
    pub vintage_schema_digest: String,
    pub vintage_source_digest: String,
    pub cross_golden_blake3: String,
    pub cross_schema_digest: String,
    pub cross_source_digest: String,
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn render_text_golden_toml(
    format_id: &str,
    decoder_module: &str,
    live_source_path: &str,
    schema_signature: &str,
    source_digest: &str,
    vectors: &[(&str, &str, bool, &str, &str)],
) -> (String, String) {
    let schema_digest = Digest32::blake3(schema_signature.as_bytes()).to_hex();
    let mut out = String::with_capacity(16384);
    out.push_str("# Frozen text-jsonl-strict format golden fixture (`golden:formats-m0`, ADR-LEDGER-03, BD-009).\n");
    out.push_str("# Generated from canonical fdcare-ingest::snapshot codecs and real L-01 BLAKE3 digests.\n\n");
    out.push_str("[format]\n");
    out.push_str(&format!("id = \"{format_id}\"\n"));
    out.push_str("owner_section = \"§32.4\"\n");
    out.push_str("owning_bead = \"BD-009\"\n");
    if format_id == FMT_VINTAGE_1_ID {
        out.push_str("version = 2\nn_minus_1_version = 1\n");
        out.push_str("kind = \"text_jsonl\"\n");
        out.push_str("decoder_crate = \"fdcare-core\"\n");
    } else {
        out.push_str("version = 1\nn_minus_1_version = 0\n");
        out.push_str("kind = \"text_jsonl\"\n");
        out.push_str("decoder_crate = \"fdcare-ingest\"\n");
    }
    out.push_str(&format!("decoder_module = \"{decoder_module}\"\n"));
    out.push_str(&format!("live_source_path = \"{live_source_path}\"\n"));
    out.push_str(&format!("schema_signature = \"{schema_signature}\"\n"));
    out.push_str(&format!("schema_digest = \"{schema_digest}\"\n"));
    out.push_str(&format!("source_digest = \"{source_digest}\"\n"));
    out.push_str(&format!("vector_count = {}\n", vectors.len()));

    for &(name, kind, expect_ok, payload, note) in vectors {
        let bytes = payload.as_bytes();
        let b3 = Digest32::blake3(bytes).to_hex();
        let hex = encode_hex_lower(bytes);
        out.push_str("\n[[vector]]\n");
        out.push_str(&format!("name = \"{name}\"\n"));
        out.push_str(&format!("kind = \"{kind}\"\n"));
        out.push_str(&format!("expect_ok = {expect_ok}\n"));
        out.push_str(&format!("byte_len = {}\n", bytes.len()));
        out.push_str(&format!("blake3 = \"{b3}\"\n"));
        out.push_str(&format!("hex = \"{hex}\"\n"));
        out.push_str(&format!("note = \"{note}\"\n"));
    }

    (out, schema_digest)
}

/// Generate frozen `FMT-VINTAGE-1.golden.toml` and `FMT-CROSS-1.golden.toml` directly from the
/// live `week1_manifest.jsonl` + `week1_rows.jsonl` and canonical `fdcare-ingest::snapshot` codecs.
pub fn generate_format_golden_files(
    out_dir: &Path,
    week1_manifest_path: &Path,
    week1_rows_path: &Path,
) -> Result<GeneratedGoldensSummary, SnapshotRefusal> {
    let week1_manifest_raw = fs::read_to_string(week1_manifest_path).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(
            None,
            format!("read {}: {e}", week1_manifest_path.display()),
        )
    })?;
    let week1_rows_raw = fs::read_to_string(week1_rows_path).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(None, format!("read {}: {e}", week1_rows_path.display()))
    })?;
    // Verify live crossing parses strictly before freezing it as the typical golden vector.
    let _parsed_live = CrossingManifest::from_jsonl(&week1_manifest_raw)?;

    let pull_date = CivilDate::new(2026, 11, 30).expect("valid date");
    let fetched = DcInstant::from_micros(1_796_040_000_000_000);
    let minimal_payload = b"{\"seriesID\":\"CUUR0000SEGD02\",\"value\":\"332.4\"}\n";
    let minimal_terms = b"US BLS Public Data API v1";
    let minimal_manifest = SourceManifest {
        wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
        resolver: None,
        source_id: "2.04".to_owned(),
        tape_lane: "cpi-segd02".to_owned(),
        domain: "prices-labour".to_owned(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: pull_date,
        fetched,
        data_vintage: "2026-10".to_owned(),
        pop_vintage: None,
        cas_blake3: Digest32::blake3(minimal_payload),
        content_sha256: sha256_bytes(minimal_payload),
        terms_sha256: sha256_bytes(minimal_terms),
        rights: SourceRights::public_core(
            Digest32::blake3(b"golden:minimal:2.04"),
            Digest32::blake3(minimal_terms),
        ),
        edition: None,
        access: AccessState::BulkDownload,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(b"golden:pii:minimal")),
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::Fixture {
            fixture_id: "golden-minimal-cpi".to_owned(),
            byte_len: minimal_payload.len() as u64,
        },
    };
    let minimal_row_jsonl = format!("{}\n", minimal_manifest.to_canonical_json());

    let boundary_terms = b"CDC WONDER Data Use Restrictions";
    let boundary_manifest = SourceManifest {
        wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
        resolver: None,
        source_id: "1.02".to_owned(),
        tape_lane: "wonder-provisional-residence".to_owned(),
        domain: "us-mortality-live".to_owned(),
        lane: LicenceLane::WonderSuppressed,
        pull_date_utc: pull_date,
        fetched: DcInstant::from_micros(1_796_040_001_000_000),
        data_vintage: "pending-operator-2026-11-30".to_owned(),
        pop_vintage: Some("PEP-2025".to_owned()),
        cas_blake3: Digest32::blake3(b""),
        content_sha256: sha256_bytes(b""),
        terms_sha256: sha256_bytes(boundary_terms),
        rights: SourceRights::wonder_suppressed(
            Digest32::blake3(b"golden:boundary:1.02"),
            Digest32::blake3(boundary_terms),
            "NCHS-9",
        ),
        edition: Some(
            SourceEditionId::new("1.02", "wonder-provisional-2026-02-ci160").expect("edition"),
        ),
        access: AccessState::OperatorControlled,
        acquisition: Some(AcquisitionId::parse("acq-bd003-2026w48").expect("acq id")),
        pii_stripped_attestation: None,
        freshness: FreshnessState::Stale { silent_days: 144 },
        capture_status: CaptureStatus::Missing {
            reason: "operator WONDER web-form export performed under BD-003 (zero scraping, E321)"
                .to_owned(),
            operator_bead: Some("BD-003".to_owned()),
        },
    };
    let boundary_row_jsonl = format!("{}\n", boundary_manifest.to_canonical_json());

    let mut minimal_rights_json = String::new();
    encode_source_rights_json(&minimal_manifest.rights, &mut minimal_rights_json);
    let legacy_vintage_0 = format!(
        "{{\"access\":{{\"kind\":\"BulkDownload\"}},\"acquisition\":null,\"cas_blake3\":\"{}\",\"content_sha256\":\"{}\",\"data_vintage\":\"2026-09\",\"domain\":\"prices-labour\",\"edition\":null,\"fetched_us\":1796040000000000,\"format\":\"FMT-VINTAGE-0\",\"freshness\":{{\"state\":\"Current\"}},\"lane\":\"CoreT0T1\",\"pii_stripped_attestation\":null,\"pop_vintage\":null,\"pull_date_utc\":\"2026-11-30\",\"rights\":{minimal_rights_json},\"schema\":\"fdcare.vintage/0\",\"source_id\":\"2.04\",\"tape_lane\":\"cpi-segd02\",\"terms_sha256\":\"{}\",\"version\":0}}\n",
        minimal_manifest.cas_blake3.to_hex(),
        minimal_manifest.content_sha256.to_hex(),
        minimal_manifest.terms_sha256.to_hex(),
    );
    // Verify our own N-1 reader accepts it.
    SourceManifest::from_json_line_with_compat(&legacy_vintage_0, true)?;
    let n_minus_1_vintage = format!(
        "{}\n",
        week1_rows_raw
            .lines()
            .next()
            .ok_or_else(|| SnapshotRefusal::manifest_corrupt(
                None,
                "archive has no prior-version manifest"
            ))?
    );
    let mut aggregate_manifest = minimal_manifest.clone();
    let aggregate_payload = b"question,slot,measurand,region,horizon_days,value_microunits,status\nq-cpi,s-nov,cpi,US,30,301250000,observed\n";
    aggregate_manifest.cas_blake3 = Digest32::blake3(aggregate_payload);
    aggregate_manifest.content_sha256 = sha256_bytes(aggregate_payload);
    aggregate_manifest.rights = SourceRights::public_core(
        aggregate_manifest.cas_blake3,
        Digest32::blake3(minimal_terms),
    );
    aggregate_manifest.access = AccessState::OperatorControlled;
    aggregate_manifest.capture_status = CaptureStatus::OperatorProvided {
        byte_len: aggregate_payload.len() as u64,
    };
    aggregate_manifest.resolver = Some(fdcare_core::rights::source_manifest::ResolverMetadata {
        adapter: fdcare_core::rights::vintage::ADAPTER_ID.into(),
        endpoint_url: "https://api.bls.gov/publicAPI/v2/timeseries/data/".into(),
        release_available_lo: DcInstant::from_micros(fetched.as_micros() - 1_000_000),
        terms_blake3: Digest32::blake3(minimal_terms),
        max_age_seconds: fdcare_core::rights::vintage::source_policy("2.04", "cpi-segd02")
            .expect("admitted source")
            .max_age_seconds,
    });
    fdcare_core::rights::vintage::SourceManifest::from_capture_manifest(aggregate_manifest.clone())
        .and_then(|manifest| manifest.verify_content(aggregate_payload, minimal_terms))
        .map_err(|error| SnapshotRefusal::manifest_corrupt(None, error.to_string()))?;
    let aggregate_row_jsonl = format!("{}\n", aggregate_manifest.to_canonical_json());

    let malformed_vintage_schema = "{\"schema\":\"fdcare.vintage/99\",\"format\":\"FMT-VINTAGE-99\",\"version\":99,\"source_id\":\"2.04\"}\n";
    let malformed_vintage_hex = minimal_row_jsonl.replace(
        &minimal_manifest.cas_blake3.to_hex(),
        "not-a-valid-blake3-hex",
    );

    let vintage_source_digest = Digest32::blake3(week1_rows_raw.as_bytes()).to_hex();
    let (vintage_toml, vintage_schema_digest) = render_text_golden_toml(
        FMT_VINTAGE_1_ID,
        "fdcare_core::rights::source_manifest",
        "data/snapshots/week1/week1_rows.jsonl",
        FMT_VINTAGE_1_SCHEMA_SIGNATURE,
        &vintage_source_digest,
        &[
            (
                "minimal",
                "minimal",
                true,
                &minimal_row_jsonl,
                "single CoreT0T1 FMT-VINTAGE-1 SourceManifest JSONL row",
            ),
            (
                "typical",
                "typical",
                true,
                &week1_rows_raw,
                "live week-1 capture FMT-VINTAGE-1 JSONL rows across all §10.4 lanes",
            ),
            (
                "boundary",
                "boundary",
                true,
                &boundary_row_jsonl,
                "WonderSuppressed Stale(144d) Missing lane with SourceEditionId and AcquisitionId",
            ),
            (
                "n_minus_1",
                "n_minus_1",
                true,
                &n_minus_1_vintage,
                "N-1 fdcare.vintage/1 archived row retaining its original identity",
            ),
            (
                "operator_aggregate",
                "typical",
                true,
                &aggregate_row_jsonl,
                "operator aggregate uses the same v2 capture codec and preserves frozen resolver evidence",
            ),
            (
                "malformed_bad_schema",
                "malformed",
                false,
                malformed_vintage_schema,
                "unsupported schema/version rejected by strict FMT-VINTAGE-1 reader",
            ),
            (
                "malformed_bad_digest_hex",
                "malformed",
                false,
                &malformed_vintage_hex,
                "non-hex cas_blake3 rejected by strict FMT-VINTAGE-1 reader",
            ),
        ],
    );

    let minimal_crossing = CrossingManifest::build(
        vec![minimal_manifest.clone()],
        Digest32::blake3(b"golden:cross:minimal"),
        VerificationStatus::ContractTested,
    );
    let minimal_cross_jsonl = minimal_crossing.to_canonical_jsonl();

    let boundary_crossing = CrossingManifest::build(
        vec![minimal_manifest, boundary_manifest],
        Digest32::blake3(b"golden:cross:boundary"),
        VerificationStatus::OperationallyObserved,
    );
    let boundary_cross_jsonl = boundary_crossing.to_canonical_jsonl();

    let mut minimal_contract_json = String::new();
    encode_crossing_contract_json(&minimal_crossing.contract, &mut minimal_contract_json);
    let n_minus_1_cross = format!(
        "{{\"contract\":{minimal_contract_json},\"format\":\"FMT-CROSS-0\",\"manifest_count\":1,\"rows_blake3\":\"{}\",\"schema\":\"fdcare.crossing/0\",\"version\":0}}\n{}",
        Digest32::blake3(legacy_vintage_0.as_bytes()).to_hex(),
        legacy_vintage_0,
    );
    CrossingManifest::from_jsonl_with_compat(&n_minus_1_cross, true)?;

    let malformed_cross_schema =
        "{\"schema\":\"fdcare.crossing/99\",\"format\":\"FMT-CROSS-99\",\"version\":99}\n";
    let malformed_cross_tampered = minimal_cross_jsonl.replace("cpi-segd02", "cpi-tampered");

    let cross_source_digest = Digest32::blake3(week1_manifest_raw.as_bytes()).to_hex();
    let (cross_toml, cross_schema_digest) = render_text_golden_toml(
        FMT_CROSS_1_ID,
        "fdcare_ingest::crossing",
        "data/snapshots/week1/week1_manifest.jsonl",
        FMT_CROSS_1_SCHEMA_SIGNATURE,
        &cross_source_digest,
        &[
            (
                "minimal",
                "minimal",
                true,
                &minimal_cross_jsonl,
                "single-row FMT-CROSS-1 CrossingManifest with exact rows_blake3",
            ),
            (
                "typical",
                "typical",
                true,
                &week1_manifest_raw,
                "live week-1 capture FMT-CROSS-1 CrossingManifest across all §10.4 lanes",
            ),
            (
                "boundary",
                "boundary",
                true,
                &boundary_cross_jsonl,
                "mixed Captured/Fixture + WonderSuppressed Stale Missing FMT-CROSS-1 crossing",
            ),
            (
                "n_minus_1",
                "n_minus_1",
                true,
                &n_minus_1_cross,
                "N-1 fdcare.crossing/0 compatibility crossing wrapping fdcare.vintage/0 row",
            ),
            (
                "malformed_bad_schema",
                "malformed",
                false,
                malformed_cross_schema,
                "unsupported FMT-CROSS-1 header schema/version rejected",
            ),
            (
                "malformed_rows_blake3_mismatch",
                "malformed",
                false,
                &malformed_cross_tampered,
                "tampered embedded row violating header rows_blake3 rejected",
            ),
        ],
    );

    fs::create_dir_all(out_dir).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(None, format!("mkdir {}: {e}", out_dir.display()))
    })?;
    let vintage_path = out_dir.join("FMT-VINTAGE-1.golden.toml");
    let cross_path = out_dir.join("FMT-CROSS-1.golden.toml");
    fs::write(&vintage_path, vintage_toml.as_bytes()).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(None, format!("write {}: {e}", vintage_path.display()))
    })?;
    fs::write(&cross_path, cross_toml.as_bytes()).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(None, format!("write {}: {e}", cross_path.display()))
    })?;

    Ok(GeneratedGoldensSummary {
        vintage_golden_blake3: Digest32::blake3(vintage_toml.as_bytes()).to_hex(),
        vintage_schema_digest,
        vintage_source_digest,
        cross_golden_blake3: Digest32::blake3(cross_toml.as_bytes()).to_hex(),
        cross_schema_digest,
        cross_source_digest,
    })
}

// ============================================================================
// Unit Tests (`unit:fdcare-ingest::snapshot`)
// ============================================================================

#[cfg(test)]
mod durability_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("closures/ingest sits two levels below workspace root")
            .to_path_buf()
    }

    fn live_sources_path() -> PathBuf {
        workspace_root().join("registries/sources.toml")
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "fdcare_ingest_snapshot_{label}_{}_{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_cpi_manifest(
        payload: &[u8],
        pull_date: CivilDate,
        fetched_us: i64,
        vintage: &str,
        terms: &str,
    ) -> SourceManifest {
        SourceManifest {
            wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
            resolver: None,
            source_id: "2.04".to_owned(),
            tape_lane: "cpi-segd02".to_owned(),
            domain: "prices-labour".to_owned(),
            lane: LicenceLane::CoreT0T1,
            pull_date_utc: pull_date,
            fetched: DcInstant::from_micros(fetched_us),
            data_vintage: vintage.to_owned(),
            pop_vintage: None,
            cas_blake3: Digest32::blake3(payload),
            content_sha256: sha256_bytes(payload),
            terms_sha256: sha256_bytes(terms.as_bytes()),
            rights: SourceRights::public_core(
                Digest32::blake3(b"lin-2.04"),
                Digest32::blake3(terms.as_bytes()),
            ),
            edition: None,
            access: AccessState::BulkDownload,
            acquisition: None,
            pii_stripped_attestation: Some(Digest32::blake3(b"pii-ok-2.04")),
            freshness: FreshnessState::Current,
            capture_status: CaptureStatus::Fixture {
                fixture_id: "unit-cpi-segd02".to_owned(),
                byte_len: payload.len() as u64,
            },
        }
    }

    #[test]
    fn sha256_matches_fips_180_4_kat_vectors() {
        assert_eq!(
            sha256_bytes(b"").to_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc").to_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq").to_hex(),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn manifest_round_trip_canonical_key_order_and_digest_stability() {
        let payload = b"{\"seriesID\":\"CUUR0000SEGD02\",\"value\":\"332.4\"}\n";
        let m = sample_cpi_manifest(
            payload,
            CivilDate::new(2026, 11, 30).unwrap(),
            1_796_040_000_000_000,
            "2026-10",
            "BLS Public API v1",
        );
        let line1 = m.to_canonical_json();
        let d1 = m.canonical_digest();
        let parsed = SourceManifest::from_json_line(&line1).expect("round-trip parse");
        assert_eq!(parsed, m);
        assert_eq!(parsed.to_canonical_json(), line1);
        assert_eq!(parsed.canonical_digest(), d1);

        // Verify crossing round-trip & BLAKE3 digest stability.
        let crossing = CrossingManifest::build(
            vec![m],
            Digest32::blake3(b"producer-unit"),
            VerificationStatus::ContractTested,
        );
        let jsonl = crossing.to_canonical_jsonl();
        let parsed_cross = CrossingManifest::from_jsonl(&jsonl).expect("crossing round-trip");
        assert_eq!(parsed_cross, crossing);
        assert_eq!(parsed_cross.canonical_digest(), crossing.canonical_digest());
    }

    #[test]
    fn terms_drift_held_260_and_earlier_vintage_remains_intact() {
        let tmp = TempDir::new("terms-drift");
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();

        let p1 = b"{\"v\":1}\n";
        let m1 = sample_cpi_manifest(
            p1,
            CivilDate::new(2026, 11, 1).unwrap(),
            1_793_491_200_000_000,
            "2026-10",
            "BLS terms v1",
        );
        let d1 = store
            .admit_snapshot(&m1, Some(p1), Some(&catalog), false)
            .expect("first pull admitted");

        let p2 = b"{\"v\":2}\n";
        let m2 = sample_cpi_manifest(
            p2,
            CivilDate::new(2026, 12, 1).unwrap(),
            1_796_083_200_000_000,
            "2026-11",
            "BLS terms v2 CHANGED",
        );
        let err = store
            .admit_snapshot(&m2, Some(p2), Some(&catalog), false)
            .expect_err("terms drift must refuse 260");
        assert_eq!(err.code, "FDCARE-REF-260");
        assert_eq!(err.exit_code, 7);
        assert_eq!(err.fix, "Confirm or re-read terms");

        // Earlier vintage remains intact and sole entry in history.
        let hist = store.load_history().unwrap();
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].canonical_digest(), d1);
    }

    /// A manifest agrees with its own rights whatever it is labelled, so the registry's tier decides.
    #[test]
    fn a_label_wider_than_its_sources_tier_is_not_admitted() {
        let tmp = TempDir::new("wider-lane");
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();
        let bytes = b"{\"v\":1}\n";
        let labelled = |source: &str, lane: LicenceLane, rights: SourceRights| {
            let date = CivilDate::new(2026, 12, 1).unwrap();
            let base = sample_cpi_manifest(bytes, date, 1_796_083_200_000_000, "2026-11", "terms");
            SourceManifest {
                source_id: source.to_owned(),
                lane,
                rights,
                ..base
            }
        };
        let (lineage, terms) = (Digest32::blake3(b"lineage"), Digest32::blake3(b"terms"));
        let public = SourceRights::public_core(lineage, terms);
        let share_alike = SourceRights::odbl_t1_sa(lineage, terms, Digest32::blake3(b"by"));
        for (source, lane, rights) in [
            ("3.03", LicenceLane::CoreT0T1, public.clone()),
            ("4.03", LicenceLane::CoreT0T1, public),
            ("2.04", LicenceLane::OdblT1Sa, share_alike),
        ] {
            let manifest = labelled(source, lane, rights);
            let refusal = store
                .admit_snapshot(&manifest, Some(bytes), Some(&catalog), false)
                .unwrap_err();
            assert_eq!(refusal.code, "FDCARE-REF-265", "{source}");
        }
        assert!(store.load_history().unwrap().is_empty());
        let internal = SourceRights::internal_t2(lineage, terms);
        store
            .admit_snapshot(
                &labelled("3.03", LicenceLane::InternalT2, internal),
                Some(bytes),
                Some(&catalog),
                false,
            )
            .unwrap();
        // The live capture asks for no more than that for any of its sources.
        for spec in week1_live_lane_specs() {
            let row = catalog.require_admitted(spec.source_id).unwrap();
            let public = SourceRights::public_core(lineage, terms);
            refuse_wider_lane(&labelled(spec.source_id, spec.lane, public), row).unwrap();
        }
    }

    #[test]
    fn wonder_without_edition_refused_271() {
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();
        let payload = b"county\tdeaths\n48201\t2410\n";
        let terms_b3 = Digest32::blake3(b"wonder-terms");
        let m = SourceManifest {
            wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
            resolver: None,
            source_id: "1.02".to_owned(),
            tape_lane: "wonder-provisional-residence".to_owned(),
            domain: "us-mortality-live".to_owned(),
            lane: LicenceLane::WonderSuppressed,
            pull_date_utc: CivilDate::new(2026, 11, 30).unwrap(),
            fetched: DcInstant::from_micros(1_796_040_000_000_000),
            data_vintage: "2026-10".to_owned(),
            pop_vintage: Some("PEP-2025".to_owned()),
            cas_blake3: Digest32::blake3(payload),
            content_sha256: sha256_bytes(payload),
            terms_sha256: sha256_bytes(b"wonder-terms"),
            rights: SourceRights::wonder_suppressed(
                Digest32::blake3(b"lin-1.02"),
                terms_b3,
                "NCHS-9",
            ),
            edition: None,
            access: AccessState::OperatorControlled,
            acquisition: None,
            pii_stripped_attestation: Some(Digest32::blake3(b"pii-ok")),
            freshness: FreshnessState::Current,
            capture_status: CaptureStatus::Fixture {
                fixture_id: "unit-wonder-no-edition".to_owned(),
                byte_len: payload.len() as u64,
            },
        };
        let err = validate_manifest_semantics(&m, Some(&catalog), Some(payload), true)
            .expect_err("WONDER without edition must refuse");
        assert_eq!(err.code, "FDCARE-REF-271");
        assert_eq!(err.exit_code, 3);
    }

    #[test]
    fn mortality_claim_without_pop_vintage_refused_252() {
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();
        let payload = b"{\"deaths\":2410}\n";
        let mut m = sample_cpi_manifest(
            payload,
            CivilDate::new(2026, 11, 30).unwrap(),
            1_796_040_000_000_000,
            "2026-10",
            "CDC terms",
        );
        m.source_id = "1.03".to_owned();
        m.tape_lane = "cdc-vsrr-provisional".to_owned();
        m.domain = "us-mortality-live".to_owned();
        m.pop_vintage = None;
        let err = validate_manifest_semantics(&m, Some(&catalog), Some(payload), true)
            .expect_err("mortality claim without pop_vintage must refuse 252");
        assert_eq!(err.code, "FDCARE-REF-252");
        assert_eq!(err.exit_code, 3);
    }

    #[test]
    fn content_digest_mismatch_and_overwrite_refused_251() {
        let tmp = TempDir::new("corrupt-overwrite");
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();

        let p1 = b"{\"seriesID\":\"CUUR0000SEGD02\",\"value\":\"332.4\"}\n";
        let mut bad = sample_cpi_manifest(
            p1,
            CivilDate::new(2026, 11, 30).unwrap(),
            1_796_040_000_000_000,
            "2026-10",
            "BLS terms",
        );
        bad.content_sha256 = sha256_bytes(b"corrupted");
        let err = store
            .admit_snapshot(&bad, Some(p1), Some(&catalog), false)
            .expect_err("digest mismatch must refuse 251");
        assert_eq!(err.code, "FDCARE-REF-251");
        assert_eq!(err.exit_code, 8);

        // Admit valid manifest, then attempt overwrite for same pull_date/vintage -> refused 251.
        let good = sample_cpi_manifest(
            p1,
            CivilDate::new(2026, 11, 30).unwrap(),
            1_796_040_000_000_000,
            "2026-10",
            "BLS terms",
        );
        store
            .admit_snapshot(&good, Some(p1), Some(&catalog), false)
            .expect("first admit ok");
        let ow = store
            .admit_snapshot(&good, Some(p1), Some(&catalog), false)
            .expect_err("overwrite attempt must refuse 251");
        assert_eq!(ow.code, "FDCARE-REF-251");
        assert_eq!(ow.exit_code, 8);
    }

    #[test]
    fn native_statcan_read_uses_cube_clock_and_preserves_stored_manifest_identity() {
        let payload = br#"[{"status":"SUCCESS","object":{"productId":13100768,"cubeStartDate":"2026-01-03","cubeEndDate":"2026-05-02","releaseTime":"2026-05-03T08:30","frequencyCode":2}}]"#;
        let metadata = crate::statcan::StatCanMetadata::parse(payload).unwrap();
        let mut manifest = sample_cpi_manifest(
            payload,
            CivilDate::new(2026, 5, 3).unwrap(),
            metadata.release_at.as_micros(),
            &metadata.vintage_key(),
            "StatCan Open Licence",
        );
        manifest.source_id = "1.22".into();
        manifest.tape_lane = "statcan-13-10-0768".into();
        manifest.domain = "ca-mortality-live".into();
        manifest.pop_vintage = Some("StatCan-pop-2025".into());
        let original_bytes = manifest.to_canonical_json();
        let boundary = read_manifest_with_staleness_check(
            &manifest,
            CivilDate::new(2026, 6, 16).unwrap(),
            1,
            true,
        )
        .unwrap();
        assert_eq!(boundary.exit_code(), 0);
        let observed = read_manifest_with_staleness_check(
            &manifest,
            CivilDate::new(2026, 6, 17).unwrap(),
            u32::MAX,
            false,
        )
        .unwrap();
        let SnapshotReadOutcome::Stale {
            manifest: projection,
            silent_days,
            threshold_days,
        } = observed
        else {
            panic!("native coverage must be stale even with a caller-provided long threshold");
        };
        assert_eq!((silent_days, threshold_days), (46, 45));
        assert_eq!(projection.to_canonical_json(), original_bytes);
        assert_eq!(
            read_manifest_with_staleness_check(
                &manifest,
                CivilDate::new(2026, 6, 17).unwrap(),
                u32::MAX,
                true,
            )
            .unwrap_err()
            .code_num,
            234
        );
        // Downloading the same old cube later does not reset its age.
        manifest.pull_date_utc = CivilDate::new(2026, 7, 9).unwrap();
        assert_eq!(
            read_manifest_with_staleness_check(&manifest, manifest.pull_date_utc, u32::MAX, false,)
                .unwrap_err()
                .code_num,
            234
        );
        manifest.freshness = FreshnessState::Stale { silent_days: 68 };
        assert_eq!(
            read_manifest_with_staleness_check(&manifest, manifest.pull_date_utc, u32::MAX, false,)
                .unwrap()
                .exit_code(),
            4
        );
    }

    #[test]
    fn stale_at_threshold_exits_4_on_read_refuses_234_on_gate_and_never_backfills() {
        let tmp = TempDir::new("stale-no-backfill");
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();

        let payload = b"{\"productId\":13100768}\n";
        let mut m = sample_cpi_manifest(
            payload,
            CivilDate::new(2026, 7, 9).unwrap(),
            1_783_555_200_000_000,
            "2026-07-09-batch",
            "StatCan Open Licence",
        );
        m.source_id = "1.22".to_owned();
        m.tape_lane = "statcan-13-10-0768".to_owned();
        m.domain = "ca-mortality-live".to_owned();
        m.pop_vintage = Some("StatCan-17-10-0005-2025".to_owned());
        m.freshness = FreshnessState::Stale { silent_days: 45 };
        store
            .admit_snapshot(&m, Some(payload), Some(&catalog), false)
            .expect("admit paused StatCan snapshot");

        // Exactly at 44 days: Current; at 45 days: Stale.
        assert_eq!(
            evaluate_freshness(
                CivilDate::new(2026, 7, 9).unwrap(),
                CivilDate::new(2026, 8, 22).unwrap(),
                STATCAN_STALE_THRESHOLD_DAYS
            ),
            FreshnessState::Current
        );
        assert_eq!(
            evaluate_freshness(
                CivilDate::new(2026, 7, 9).unwrap(),
                CivilDate::new(2026, 8, 23).unwrap(),
                STATCAN_STALE_THRESHOLD_DAYS
            ),
            FreshnessState::Stale { silent_days: 45 }
        );

        // Plain read on Stale lane -> exit 4 (`Stale`), never error.
        let plain = read_manifest_with_staleness_check(
            &m,
            CivilDate::new(2026, 8, 23).unwrap(),
            STATCAN_STALE_THRESHOLD_DAYS,
            false,
        )
        .expect("plain read returns Stale outcome");
        assert_eq!(plain.exit_code(), EXIT_STALE_LANE);
        assert!(matches!(plain, SnapshotReadOutcome::Stale { .. }));

        // Gate-eligible read on Stale lane -> refuses 234 (exit 6).
        let gated = read_manifest_with_staleness_check(
            &m,
            CivilDate::new(2026, 8, 23).unwrap(),
            STATCAN_STALE_THRESHOLD_DAYS,
            true,
        )
        .expect_err("gate-eligible read must refuse 234");
        assert_eq!(gated.code, "FDCARE-REF-234");
        assert_eq!(gated.exit_code, 6);

        // Stale-unflagged manifest (marked Current past threshold) -> refuses 234 (exit 6).
        let mut unflagged = m.clone();
        unflagged.freshness = FreshnessState::Current;
        let unf = read_manifest_with_staleness_check(
            &unflagged,
            CivilDate::new(2026, 8, 23).unwrap(),
            STATCAN_STALE_THRESHOLD_DAYS,
            false,
        )
        .expect_err("stale-unflagged must refuse 234");
        assert_eq!(unf.code, "FDCARE-REF-234");
        assert_eq!(unf.exit_code, 6);

        // Missed operator pull degrades to Stale and never backfills history.
        let degraded = store
            .observe_missed_pull(
                "1.22",
                CivilDate::new(2026, 11, 30).unwrap(),
                STATCAN_STALE_THRESHOLD_DAYS,
            )
            .expect("missed pull observed");
        assert_eq!(degraded, FreshnessState::Stale { silent_days: 144 });
        assert_eq!(
            store.load_history().unwrap().len(),
            1,
            "missed pull must never synthesize or backfill rows"
        );
    }

    #[test]
    fn pii_pattern_rejected_and_six_gate_tape_01_f_fault_hooks_refuse_exact_codes() {
        let tmp = TempDir::new("fault-hooks");
        let src = live_sources_path();

        let expected: &[(&str, &str, i32)] = &[
            ("missing", "FDCARE-REF-250", 3),
            ("corrupt", "FDCARE-REF-251", 8),
            ("unvintaged", "FDCARE-REF-252", 3),
            ("backdated", "FDCARE-REF-221", 3),
            ("stale-unflagged", "FDCARE-REF-234", 6),
            ("cross-domain-pooled", "FDCARE-REF-226", 3),
            ("terms-drift", "FDCARE-REF-260", 7),
            ("pii", "FDCARE-REF-212", 7),
            ("wonder-no-edition", "FDCARE-REF-271", 3),
        ];

        for &(kind, exp_code, exp_exit) in expected {
            let sub = tmp.0.join(kind);
            let err = run_fault_probe(kind, &src, &sub)
                .expect_err(&format!("fault '{kind}' must refuse {exp_code}"));
            assert_eq!(err.code, exp_code, "fault '{kind}' code mismatch: {err}");
            assert_eq!(
                err.exit_code, exp_exit,
                "fault '{kind}' exit mismatch: {err}"
            );
        }
    }

    #[test]
    fn fd_fsql_00_readonly_sqlite_index_reads_and_blocks_writes() {
        use fsqlite::blocking::{Connection, OpenFlags};

        let tmp = TempDir::new("fsql-ro");
        let db_path = tmp.0.join("snapshot_index.db");
        {
            let seed = Connection::open(&db_path).expect("create temp test sqlite db");
            seed.execute_batch(
                "CREATE TABLE snapshot_manifests (source_id TEXT PRIMARY KEY, digest TEXT NOT NULL);
                 INSERT INTO snapshot_manifests (source_id, digest) VALUES ('2.04', 'abc123');",
            )
            .expect("seed snapshot_manifests table");
        }

        let summary =
            inspect_readonly_sqlite_index(&db_path).expect("read-only fsqlite inspection succeeds");
        assert!(summary.query_only);
        assert_eq!(summary.table_count, 1);
        assert_eq!(summary.row_count, 1);

        // Confirm read-only connection refuses writes.
        let ro = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .expect("open read-only");
        ro.execute_batch("PRAGMA query_only = ON;")
            .expect("enable query_only");
        assert!(
            ro.execute(
                "INSERT INTO snapshot_manifests (source_id, digest) VALUES ('7.02', 'def456')",
                []
            )
            .is_err(),
            "read-only FD-FSQL-00 connection must reject writes"
        );
    }

    #[test]
    fn concurrent_snapshot_writers_keep_every_admitted_history_record() {
        use std::sync::{Arc, Barrier};
        const WRITERS: usize = 12;
        let tmp = TempDir::new("concurrent-appends");
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let barrier = Arc::new(Barrier::new(WRITERS));
        let admitted = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..WRITERS).map(|index| {
                let root = tmp.0.clone();
                let barrier = Arc::clone(&barrier);
                scope.spawn(move || {
                    let writer = SnapshotStore::open(root).unwrap();
                    let payload = format!("{{\"synthetic_value\":{}}}\n", 100 + index);
                    let manifest = sample_cpi_manifest(
                        payload.as_bytes(), CivilDate::new(2026, 11, 30).unwrap(),
                        1_796_040_000_000_000, &format!("2026-10-concurrent-{index}"),
                        "unchanged synthetic terms",
                    );
                    let request = crate::lanes::LaneAdmission {
                        manifest: &manifest,
                        raw_bytes: Some(payload.as_bytes()),
                        sensitivity: fdcare_core::rights::firewall::Sensitivity::Public,
                        shape: fdcare_core::rights::Shape::CountTable,
                    };
                    barrier.wait();
                    match index % 3 {
                        0 => writer.admit_snapshot(&manifest, Some(payload.as_bytes()), None, false),
                        1 => crate::lanes::LaneGate::new(&writer, None).admit(&request)
                            .map(|receipt| receipt.manifest_digest),
                        _ => {
                            let admission = writer.lock_admission().unwrap();
                            crate::lanes::LaneGate::new(&writer, None)
                                .admit_with_guard(&request, &admission)
                                .map(|receipt| receipt.manifest_digest)
                        }
                    }.unwrap()
                })
            }).collect();
            handles.into_iter().map(|handle| handle.join().unwrap()).collect::<BTreeSet<_>>()
        });
        assert_eq!(admitted.len(), WRITERS);
        let history = store.load_history().unwrap();
        assert_eq!(history.len(), WRITERS);
        assert_eq!(history.iter().map(SourceManifest::canonical_digest).collect::<BTreeSet<_>>(), admitted);
        for manifest in history {
            let bytes = store.read_cas_blob(&manifest).unwrap();
            guard_content_digest(&manifest, &bytes).unwrap();
            assert_eq!(
                fs::read_to_string(store.manifest_file_path(&manifest.source_id, manifest.canonical_digest())).unwrap(),
                format!("{}\n", manifest.to_canonical_json()),
            );
        }
    }

    #[test]
    fn concurrent_first_captures_cannot_admit_conflicting_source_terms() {
        use std::sync::{Arc, Barrier};
        let tmp = TempDir::new("concurrent-terms");
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let barrier = Arc::new(Barrier::new(2));
        let results = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..2).map(|index| {
                let root = tmp.0.clone();
                let barrier = Arc::clone(&barrier);
                scope.spawn(move || {
                    let writer = SnapshotStore::open(root).unwrap();
                    let payload = format!("{{\"synthetic_value\":{}}}\n", 200 + index);
                    let manifest = sample_cpi_manifest(
                        payload.as_bytes(), CivilDate::new(2026, 11, 30).unwrap(),
                        1_796_040_000_000_000, &format!("2026-10-first-{index}"),
                        if index == 0 { "synthetic terms A" } else { "synthetic terms B" },
                    );
                    barrier.wait();
                    let result = if index == 0 {
                        let admission = writer.lock_admission().unwrap();
                        let request = crate::lanes::LaneAdmission {
                            manifest: &manifest,
                            raw_bytes: Some(payload.as_bytes()),
                            sensitivity: fdcare_core::rights::firewall::Sensitivity::Public,
                            shape: fdcare_core::rights::Shape::CountTable,
                        };
                        crate::lanes::LaneGate::new(&writer, None)
                            .admit_with_guard(&request, &admission)
                            .map(|receipt| receipt.manifest_digest)
                    } else {
                        writer.admit_snapshot(&manifest, Some(payload.as_bytes()), None, false)
                    };
                    (manifest, result)
                })
            }).collect();
            handles.into_iter().map(|handle| handle.join().unwrap()).collect::<Vec<_>>()
        });
        assert_eq!(results.iter().filter(|(_, result)| result.is_ok()).count(), 1);
        let history = store.load_history().unwrap();
        assert_eq!(history.len(), 1);
        for (manifest, result) in results {
            match result {
                Ok(digest) => {
                    assert_eq!(digest, history[0].canonical_digest());
                    assert_eq!(manifest.terms_sha256, history[0].terms_sha256);
                    assert!(store.cas_blob_path(manifest.cas_blake3).is_file());
                }
                Err(error) => {
                    assert_eq!(error.code_num, 260);
                    assert!(!store.cas_blob_path(manifest.cas_blake3).exists());
                }
            }
        }
    }

    #[test]
    fn admission_guard_cannot_authorize_a_different_store_instance() {
        let first = TempDir::new("guard-owner");
        let second = TempDir::new("guard-other");
        let owner = SnapshotStore::open(&first.0).unwrap();
        let other = SnapshotStore::open(&second.0).unwrap();
        let admission = owner.lock_admission().unwrap();
        let payload = b"{\"synthetic_value\":42}\n";
        let manifest = sample_cpi_manifest(
            payload, CivilDate::new(2026, 11, 30).unwrap(),
            1_796_040_000_000_000, "2026-10", "synthetic terms",
        );
        let request = crate::lanes::LaneAdmission {
            manifest: &manifest,
            raw_bytes: Some(payload),
            sensitivity: fdcare_core::rights::firewall::Sensitivity::Public,
            shape: fdcare_core::rights::Shape::CountTable,
        };
        let error = crate::lanes::LaneGate::new(&other, None)
            .admit_with_guard(&request, &admission).unwrap_err();
        assert_eq!(error.code_num, 251);
        assert!(other.load_history().unwrap().is_empty());
        assert!(!other.cas_blob_path(manifest.cas_blake3).exists());
        assert!(admission.admit_snapshot(&manifest, Some(payload), None, false).is_ok());
    }


    #[test]
    fn admission_guard_can_transfer_ownership_to_one_writer_thread() {
        let tmp = TempDir::new("guard-transfer");
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let admission = store.lock_admission().unwrap();
        let payload = b"{\"synthetic_value\":43}\n";
        let manifest = sample_cpi_manifest(
            payload, CivilDate::new(2026, 11, 30).unwrap(),
            1_796_040_000_000_000, "2026-10-transfer", "synthetic terms",
        );
        let digest = std::thread::scope(|scope| {
            scope.spawn(move || admission.admit_snapshot(&manifest, Some(payload), None, false))
                .join().unwrap().unwrap()
        });
        let history = store.load_history().unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].canonical_digest(), digest);
    }

    #[cfg(unix)]
    #[test]
    fn admission_guard_refuses_a_replaced_lock_inode() {
        let tmp = TempDir::new("guard-inode");
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let admission = store.lock_admission().unwrap();
        let lock_path = tmp.0.join("snapshot-admission.lock");
        fs::rename(&lock_path, tmp.0.join("original-admission.lock")).unwrap();
        fs::write(&lock_path, b"").unwrap();
        let payload = b"{\"synthetic_value\":44}\n";
        let manifest = sample_cpi_manifest(
            payload, CivilDate::new(2026, 11, 30).unwrap(),
            1_796_040_000_000_000, "2026-10-replaced", "synthetic terms",
        );
        assert_eq!(admission.admit_snapshot(&manifest, Some(payload), None, false).unwrap_err().code_num, 251);
        assert!(store.load_history().unwrap().is_empty());
        assert!(!store.cas_blob_path(manifest.cas_blake3).exists());
    }

    #[test]
    fn verification_does_not_initialize_a_store_or_accept_invalid_writer_paths() {
        let tmp = TempDir::new("verify-existing");
        let writer = tmp.0.join("writer");
        let (crossing, manifest) =
            run_fixture_snapshot_set(&writer, &live_sources_path(), false).unwrap();
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();
        let producer = crate::producer::closure_digest();
        let verify =
            |root: &Path| SnapshotStore::verify_manifest(root, &manifest, &catalog, producer);
        assert_eq!(verify(&writer).unwrap().verified_blobs, 4);

        let archive = tmp.0.join("archive");
        assert_eq!(verify(&archive).unwrap_err().code_num, 251);
        assert!(!archive.exists());
        fs::create_dir(&archive).unwrap();
        assert_eq!(verify(&archive).unwrap_err().code_num, 251);
        assert_eq!(fs::read_dir(&archive).unwrap().count(), 0);

        let source = SnapshotStore::open(&writer).unwrap();
        for row in &crossing.manifests {
            if !row.capture_status.is_missing() {
                let blob = source.cas_blob_path(row.cas_blake3);
                let copy = archive.join(blob.strip_prefix(&writer).unwrap());
                fs::create_dir_all(copy.parent().unwrap()).unwrap();
                fs::copy(blob, copy).unwrap();
            }
        }
        assert_eq!(verify(&archive).unwrap(), verify(&writer).unwrap());
        assert_eq!(fs::read_dir(&archive).unwrap().count(), 1);
        fs::create_dir(archive.join("snapshot-admission.lock")).unwrap();
        assert_eq!(verify(&archive).unwrap_err().code_num, 251);
        assert_eq!(fs::read_dir(&archive).unwrap().count(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn verification_refuses_redirected_store_entries_and_linked_cas_bytes() {
        use std::os::unix::fs::symlink;

        let tmp = TempDir::new("verify-archive-links");
        let writer = tmp.0.join("writer");
        let (crossing, manifest) =
            run_fixture_snapshot_set(&writer, &live_sources_path(), false).unwrap();
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();
        let producer = crate::producer::closure_digest();
        let verify =
            |root: &Path| SnapshotStore::verify_manifest(root, &manifest, &catalog, producer);
        let linked = tmp.0.join("linked");
        symlink(&writer, &linked).unwrap();
        assert_eq!(verify(&linked).unwrap_err().code_num, 251);
        let archive = tmp.0.join("archive");
        fs::create_dir(&archive).unwrap();
        symlink(writer.join("cas"), archive.join("cas")).unwrap();
        assert_eq!(verify(&archive).unwrap_err().code_num, 251);

        let row = crossing
            .manifests
            .iter()
            .find(|m| !m.capture_status.is_missing())
            .unwrap();
        let source = SnapshotStore::open(&writer).unwrap();
        let original = source.cas_blob_path(row.cas_blake3);
        for shard in [false, true] {
            let store =
                SnapshotStore::open(tmp.0.join(if shard { "shard" } else { "blob" })).unwrap();
            let path = store.cas_blob_path(row.cas_blake3);
            if shard {
                symlink(original.parent().unwrap(), path.parent().unwrap()).unwrap();
            } else {
                fs::create_dir(path.parent().unwrap()).unwrap();
                symlink(&original, &path).unwrap();
            }
            assert_eq!(fs::read(&path).unwrap(), source.read_cas_blob(row).unwrap());
            assert_eq!(store.read_cas_blob(row).unwrap_err().code_num, 251);
        }
    }

    #[test]
    fn derived_crossing_headers_guard_parsed_and_in_memory_verification() {
        let tmp = TempDir::new("crossing-header-bindings");
        let (crossing, _) = run_fixture_snapshot_set(&tmp.0, &live_sources_path(), false).unwrap();
        let store = SnapshotStore::open(&tmp.0).unwrap();
        let catalog = SourceCatalog::load_from_path(&live_sources_path()).unwrap();
        let producer = crate::producer::closure_digest();
        assert_eq!(
            store.verify_crossing_from(&crossing, Some(&catalog), producer).unwrap().verified_blobs,
            4,
        );
        for field in ["rights", "lineage", "manifests", "rows"] {
            let mut changed = crossing.clone();
            let forged = Digest32::blake3(format!("forged-{field}").as_bytes());
            match field {
                "rights" => changed.contract.rights = forged,
                "lineage" => changed.contract.lineage = forged,
                "manifests" => changed.contract.manifests[0] = forged,
                "rows" => changed.manifests[0].data_vintage.push_str("-different"),
                _ => unreachable!(),
            }
            let bytes = changed.to_canonical_jsonl();
            assert_eq!(CrossingManifest::from_jsonl(&bytes).unwrap_err().code_num, 251, "{field}");
            assert_eq!(
                CrossingManifest::from_jsonl_with_compat(&bytes, true).unwrap_err().code_num,
                251,
                "compatibility must not weaken a current-format {field} binding",
            );
            assert_eq!(
                store.verify_crossing_from(&changed, Some(&catalog), producer).unwrap_err().code_num,
                251,
                "public in-memory verification must check {field}",
            );
        }
    }

    #[test]
    fn frozen_crossings_preserve_legacy_references_without_weakening_derived_bindings() {
        let raw = fs::read_to_string(workspace_root().join("goldens/formats/FMT-CROSS-1.golden.toml")).unwrap();
        let document = parse_toml(&raw).unwrap();
        let vectors = document.get("vector").and_then(|value| value.as_array()).unwrap();
        let mut legacy_seen = false;
        for vector in vectors {
            let fields = vector.as_table().unwrap();
            let text = |key: &str| fields.get(key).and_then(|value| value.as_str()).unwrap();
            let hex = text("hex");
            let (pairs, remainder) = hex.as_bytes().as_chunks::<2>();
            assert!(remainder.is_empty(), "golden hex must contain complete bytes");
            let bytes: Vec<u8> = pairs.iter()
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect();
            assert_eq!(Digest32::blake3(&bytes).to_hex(), text("blake3"));
            let source = String::from_utf8(bytes).unwrap();
            let parsed = CrossingManifest::from_jsonl_with_compat(&source, true);
            let expected = fields.get("expect_ok").and_then(|value| value.as_bool()).unwrap();
            assert_eq!(parsed.is_ok(), expected, "{}", text("name"));
            if text("name") != "n_minus_1" {
                continue;
            }
            legacy_seen = true;
            assert!(CrossingManifest::from_jsonl(&source).is_err());
            let crossing = parsed.unwrap();
            let original = crossing.contract.manifests.clone();
            let decoded: Vec<_> = crossing.manifests.iter().map(SourceManifest::canonical_digest).collect();
            assert_ne!(original, decoded, "legacy references must not be replaced with migrated identities");
            crossing.verify_contract_bindings().unwrap();
            for field in ["rights", "lineage", "manifests", "rows"] {
                let mut changed = crossing.clone();
                match field {
                    "rights" => changed.contract.rights = Digest32::blake3(b"forged legacy rights"),
                    "lineage" => changed.contract.lineage = Digest32::blake3(b"forged legacy lineage"),
                    "manifests" => changed.contract.manifests = decoded.clone(),
                    "rows" => changed.manifests[0].data_vintage.push_str("-changed"),
                    _ => unreachable!(),
                }
                assert_eq!(changed.verify_contract_bindings().unwrap_err().code_num, 251, "{field}");
            }
            assert_eq!(crossing.contract.manifests, original);
        }
        assert!(legacy_seen);
    }

}
