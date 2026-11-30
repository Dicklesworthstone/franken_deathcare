//! Synthetic decedent generator (ids and counts only) and `audit:decedent-gen` schema-allowlist
//! auditor inside `fdcare-sealer` (plan §9.3–§9.4, §26.6, `OPEN-GYM-9`, `ADR-ID-01`, `BD-052`).
//!
//! # Layer law (`B`)
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero `serde`, zero `asupersync`, depends strictly
//! on S0 (`fdcare-core`). Determinism derives solely from lifted `L-03` Philox4x32-10
//! (`fdcare_core::lift::philox::philox4x32_10`) and lifted `L-01` BLAKE3 (`fdcare_core::lift::hash`).
//!
//! # Hard id-only rule (`OPEN-GYM-9`, `INV-ID-1`, `INV-P1`)
//!
//! Emitted [`SyntheticDecedentRecord`] values carry **only** allowlisted opaque S0 identifiers,
//! an S0 [`AnchorRef`], and [`CountCell`] counts — zero names, zero calendar dates resembling real
//! persons, zero T3-sourced attributes, zero relationship-to-interred fields (`472`), zero free-text
//! strings, and zero [`WorldDecedentKey`] leakage (`618`):
//!
//! ```compile_fail,E0609
//! use fdcare_sealer::decedent_gen::SyntheticDecedentRecord;
//! fn try_read_name(rec: &SyntheticDecedentRecord) -> &str {
//!     &rec.decedent_name
//! }
//! ```
//!
//! ```compile_fail,E0609
//! use fdcare_sealer::decedent_gen::SyntheticDecedentRecord;
//! fn try_read_birth_date(rec: &SyntheticDecedentRecord) -> i32 {
//!     rec.birth_date
//! }
//! ```
//!
//! ```compile_fail,E0609
//! use fdcare_sealer::decedent_gen::SyntheticDecedentRecord;
//! fn try_read_world_key(rec: &SyntheticDecedentRecord) {
//!     let _ = rec.world_key;
//! }
//! ```
//!
//! ```compile_fail,E0277
//! use fdcare_sealer::decedent_gen::SyntheticDecedentRecord;
//! fn try_from_name() -> SyntheticDecedentRecord {
//!     <SyntheticDecedentRecord as From<&str>>::from("Jane Doe")
//! }
//! ```

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use fdcare_core::count::{CountCell, CountLane};
use fdcare_core::ids::{
    AnchorEntry, AnchorRef, CaseId, Digest32, OccurrenceId, OriginId, RemainsUnitId, SiteId,
    TagDigest, TenantDecedentKey, TenantPartyKey, WorldDecedentKey,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::lift::{L01_SOURCE_TEXT, L03_SOURCE_TEXT};

/// Canonical wire magic for `FMT-SYNDEC-1` synthetic decedent records (hand-written LE, ADR-LEDGER-03).
pub const FMT_SYNDEC_MAGIC: [u8; 4] = *b"FDSD";

/// Current canonical format version for `FMT-SYNDEC-1`.
pub const FMT_SYNDEC_VERSION: u16 = 1;

/// Verbatim source text of this module for mechanical `audit:decedent-gen` source-digest pinning.
pub const DECEDENT_GEN_SOURCE_TEXT: &str = include_str!("decedent_gen.rs");

const PHILOX_KEY_DOMAIN: &[u8] = b"FDCARE-SYNDEC-PHILOX-KEY-V1\0";
const INTAKE_TAG_DOMAIN: &[u8] = b"FDCARE-SYNDEC-INTAKE-TAG-V1\0";
const RECORD_COMMIT_DOMAIN: &[u8] = b"FDCARE-SYNDEC-RECORD-COMMIT-V1\0";
const AUDIT_INPUTS_DOMAIN: &[u8] = b"FDCARE-AUDIT-DECEDENT-GEN-INPUTS-V1\0";
const AUDIT_CORPUS_DOMAIN: &[u8] = b"FDCARE-AUDIT-DECEDENT-GEN-CORPUS-V1\0";

// Disjoint Philox4x32-10 logical stream identifiers per generated decedent (ADR-DET-02).
const STREAM_WORLD_KEY: u32 = 1;
const STREAM_TENANT_DECEDENT: u32 = 2;
const STREAM_TENANT_PARTY: u32 = 3;
const STREAM_INTAKE_TAG: u32 = 4;
const STREAM_OPAQUE_U64_IDS: u32 = 5;
const STREAM_POOLS_AND_COUNTS: u32 = 6;

// ============================================================================
// Refusals (`215`, `248`, `257`, `472`, `618`)
// ============================================================================

/// Typed refusal emitted by the synthetic decedent generator and `audit:decedent-gen` auditor.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DecedentGenRefusal {
    /// `FDCARE-REF-215` (`PiiInRegister`, exit `7`): a name-like or direct personal-identifier
    /// field appeared on a synthetic decedent record (`OPEN-GYM-9`, `INV-ID-1`, `INV-P10`).
    NameOrPiiFieldForbidden { field: String, detail: String },
    /// `FDCARE-REF-215` (`PiiInRegister`, exit `7`): a calendar date / DOB / DOD field appeared
    /// on a synthetic decedent record (`OPEN-GYM-9`).
    DateFieldForbidden { field: String, detail: String },
    /// `FDCARE-REF-257` (`ExcludedT3SourceBlocked`, exit `7`): a T3-sourced attribute appeared on
    /// a synthetic decedent record (`OPEN-GYM-9`, §32.7).
    ExcludedT3FieldForbidden { field: String, detail: String },
    /// `FDCARE-REF-472` (`RelationshipToInterredAttribute`, exit `7`): a relationship-to-interred
    /// attribute appeared on a synthetic decedent record (`OPEN-GYM-9`, §17.6).
    RelationshipToInterredForbidden { field: String },
    /// `FDCARE-REF-215` (`PiiInRegister`, exit `7`): a non-allowlisted field was added to the
    /// generated schema (`OPEN-GYM-9` strict ids-and-counts allowlist).
    UnallowlistedField { field: String, detail: String },
    /// `FDCARE-REF-215` (`PiiInRegister`, exit `7`): an allowlisted id slot carried free text or
    /// the wrong typed value instead of an opaque id / `AnchorRef` / `CountCell`.
    FreeTextOrTypeMismatch { field: String, detail: String },
    /// `FDCARE-REF-618` (`Sealer separation absent`, exit `7`): sealer-only `WorldDecedentKey` or
    /// seed secret leaked into an agent-visible synthetic decedent record (`INV-P1`).
    SealedKeyLeaked { field: String },
    /// `FDCARE-REF-248` (`InvalidInput`, exit `3`): invalid generator configuration or malformed
    /// canonical `FMT-SYNDEC-1` bytes.
    InvalidInput { detail: String },
}

impl DecedentGenRefusal {
    /// Catalogue numeric refusal code (`215`, `248`, `257`, `472`, `618`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::NameOrPiiFieldForbidden { .. }
            | Self::DateFieldForbidden { .. }
            | Self::UnallowlistedField { .. }
            | Self::FreeTextOrTypeMismatch { .. } => 215,
            Self::ExcludedT3FieldForbidden { .. } => 257,
            Self::RelationshipToInterredForbidden { .. } => 472,
            Self::SealedKeyLeaked { .. } => 618,
            Self::InvalidInput { .. } => 248,
        }
    }

    /// Canonical refusal name matching `registries/refusals.toml`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NameOrPiiFieldForbidden { .. }
            | Self::DateFieldForbidden { .. }
            | Self::UnallowlistedField { .. }
            | Self::FreeTextOrTypeMismatch { .. } => "PiiInRegister",
            Self::ExcludedT3FieldForbidden { .. } => "ExcludedT3SourceBlocked",
            Self::RelationshipToInterredForbidden { .. } => "RelationshipToInterredAttribute",
            Self::SealedKeyLeaked { .. } => "Sealer separation absent",
            Self::InvalidInput { .. } => "InvalidInput",
        }
    }

    /// CLI exit code matching `registries/refusal_families.toml` (`7` for safety/PII/T3/UTTER/GYM-SAFE, `3` for domain input).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::NameOrPiiFieldForbidden { .. }
            | Self::DateFieldForbidden { .. }
            | Self::ExcludedT3FieldForbidden { .. }
            | Self::RelationshipToInterredForbidden { .. }
            | Self::UnallowlistedField { .. }
            | Self::FreeTextOrTypeMismatch { .. }
            | Self::SealedKeyLeaked { .. } => 7,
            Self::InvalidInput { .. } => 3,
        }
    }

    /// Actionable catalogue fix hint (never empty, never contains personal data).
    #[must_use]
    pub const fn fix(&self) -> &'static str {
        match self {
            Self::NameOrPiiFieldForbidden { .. }
            | Self::DateFieldForbidden { .. }
            | Self::UnallowlistedField { .. }
            | Self::FreeTextOrTypeMismatch { .. } => {
                "write the `TenantDecedentKey` only; personal data stay in the tenant vault (INV-P10)"
            }
            Self::ExcludedT3FieldForbidden { .. } => "Drop T3 source; inspect `fdcare data gaps`",
            Self::RelationshipToInterredForbidden { .. } => "Use physical tier attributes only",
            Self::SealedKeyLeaked { .. } => "fdcare doctor --component sealer",
            Self::InvalidInput { .. } => {
                "supply valid non-empty atlas id pools and canonical FMT-SYNDEC-1 bytes"
            }
        }
    }
}

impl fmt::Display for DecedentGenRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} {} (exit {}): ",
            self.code(),
            self.name(),
            self.exit_code()
        )?;
        match self {
            Self::NameOrPiiFieldForbidden { field, detail } => {
                write!(f, "forbidden name/PII field '{field}': {detail}")
            }
            Self::DateFieldForbidden { field, detail } => {
                write!(f, "forbidden date field '{field}': {detail}")
            }
            Self::ExcludedT3FieldForbidden { field, detail } => {
                write!(f, "forbidden T3-sourced field '{field}': {detail}")
            }
            Self::RelationshipToInterredForbidden { field } => {
                write!(f, "forbidden relationship-to-interred field '{field}'")
            }
            Self::UnallowlistedField { field, detail } => {
                write!(f, "unallowlisted non-id field '{field}': {detail}")
            }
            Self::FreeTextOrTypeMismatch { field, detail } => {
                write!(
                    f,
                    "field '{field}' violates typed id/AnchorRef contract: {detail}"
                )
            }
            Self::SealedKeyLeaked { field } => {
                write!(
                    f,
                    "sealer-only secret/WorldDecedentKey leaked in field '{field}'"
                )
            }
            Self::InvalidInput { detail } => write!(f, "invalid input: {detail}"),
        }?;
        write!(f, "; fix: {}", self.fix())
    }
}

impl Error for DecedentGenRefusal {}

// ============================================================================
// Structured Non-PII Decision Logging
// ============================================================================

/// Non-PII decision-point trace entry emitted by the synthetic decedent generator and auditor.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DecedentGenTraceEvent {
    pub event: &'static str,
    pub seed: Option<u64>,
    pub occurrence_id: Option<u64>,
    pub anchor_ref: Option<AnchorRef>,
    pub digest: Option<Digest32>,
    pub refusal_code: Option<u16>,
    pub exit_code: Option<u8>,
    pub detail: String,
}

impl DecedentGenTraceEvent {
    /// Render as one deterministic single-line JSONL object (hand-written, zero `serde`).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("{\"event\":\"");
        push_json_escaped(&mut out, self.event);
        out.push_str("\",\"seed\":");
        match self.seed {
            Some(s) => out.push_str(&s.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"occurrence_id\":");
        match self.occurrence_id {
            Some(o) => out.push_str(&o.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"anchor_ref\":");
        match self.anchor_ref {
            Some(a) => {
                out.push('"');
                out.push_str(&a.as_digest().to_hex());
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"digest\":");
        match self.digest {
            Some(d) => {
                out.push('"');
                out.push_str(&d.to_hex());
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"refusal_code\":");
        match self.refusal_code {
            Some(c) => out.push_str(&c.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"exit_code\":");
        match self.exit_code {
            Some(e) => out.push_str(&e.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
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
                out.push_str("\\u00");
                const HEX: &[u8; 16] = b"0123456789abcdef";
                let b = c as u8;
                out.push(HEX[usize::from(b >> 4)] as char);
                out.push(HEX[usize::from(b & 0x0F)] as char);
            }
            c => out.push(c),
        }
    }
}

/// Sink for structured non-PII trace events from generation and audits.
pub trait DecedentGenTraceSink {
    fn emit(&mut self, event: DecedentGenTraceEvent);
}

/// Discard sink for callers not capturing trace lines.
#[derive(Clone, Copy, Default, Debug)]
pub struct NoopDecedentTraceSink;

impl DecedentGenTraceSink for NoopDecedentTraceSink {
    fn emit(&mut self, _event: DecedentGenTraceEvent) {}
}

// ============================================================================
// Pure Ids-and-Counts Record Model (`FMT-SYNDEC-1`, OPEN-GYM-9)
// ============================================================================

/// Configuration for deterministic synthetic decedent generation inside `fdcare-sealer`.
///
/// Raw secrets (`world_seed`, `tenant_salt`, `world_secret`) are redacted in `Debug` so they
/// never appear in logs or diagnostics (`INV-P1`).
#[derive(Clone, PartialEq, Eq)]
pub struct DecedentGenConfig {
    pub world_seed: [u8; 32],
    pub tenant_salt: [u8; 32],
    pub world_secret: [u8; 32],
    pub replicate: u64,
    pub world_anchor: AnchorRef,
    pub site_pool: Vec<SiteId>,
    pub origin_pool: Vec<OriginId>,
    pub max_units_per_decedent: u8,
}

impl fmt::Debug for DecedentGenConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecedentGenConfig")
            .field("world_seed", &"[REDACTED]")
            .field("tenant_salt", &"[REDACTED]")
            .field("world_secret", &"[REDACTED]")
            .field("replicate", &self.replicate)
            .field("world_anchor", &self.world_anchor)
            .field("site_pool_len", &self.site_pool.len())
            .field("origin_pool_len", &self.origin_pool.len())
            .field("max_units_per_decedent", &self.max_units_per_decedent)
            .finish()
    }
}

impl DecedentGenConfig {
    /// Validate configuration invariants before generation.
    pub fn validate(&self) -> Result<(), DecedentGenRefusal> {
        if self.site_pool.is_empty() {
            return Err(DecedentGenRefusal::InvalidInput {
                detail: "site_pool must be non-empty".to_string(),
            });
        }
        if self.origin_pool.is_empty() {
            return Err(DecedentGenRefusal::InvalidInput {
                detail: "origin_pool must be non-empty".to_string(),
            });
        }
        if self.max_units_per_decedent == 0 {
            return Err(DecedentGenRefusal::InvalidInput {
                detail: "max_units_per_decedent must be >= 1".to_string(),
            });
        }
        Ok(())
    }

    /// Compute a non-secret BLAKE3 commitment digest over the generator inputs.
    #[must_use]
    pub fn inputs_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(AUDIT_INPUTS_DOMAIN);
        h.update(&Digest32::blake3(&self.world_seed).into_bytes());
        h.update(&Digest32::blake3(&self.tenant_salt).into_bytes());
        h.update(&self.replicate.to_le_bytes());
        h.update(self.world_anchor.as_digest().as_bytes());
        h.update(&(self.site_pool.len() as u64).to_le_bytes());
        for s in &self.site_pool {
            h.update(&s.as_u64().to_le_bytes());
        }
        h.update(&(self.origin_pool.len() as u64).to_le_bytes());
        for o in &self.origin_pool {
            h.update(&o.as_u64().to_le_bytes());
        }
        h.update(&[self.max_units_per_decedent]);
        Digest32::from_bytes(h.finalize().0)
    }
}

/// Agent-visible Sim synthetic decedent record (`FMT-SYNDEC-1`, `OPEN-GYM-9`).
///
/// Strictly allowlisted to opaque S0 ids, S0 [`AnchorRef`], and [`CountCell`] counts:
/// **zero** names, **zero** calendar dates, **zero** T3-sourced attributes, **zero**
/// relationship-to-interred fields, **zero** free-text strings, and **zero** sealer-only
/// [`WorldDecedentKey`] material.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SyntheticDecedentRecord {
    pub decedent_key: TenantDecedentKey,
    pub authorizing_party_key: TenantPartyKey,
    pub case_id: CaseId,
    pub primary_unit_id: RemainsUnitId,
    pub intake_tag: TagDigest,
    pub site_id: SiteId,
    pub origin_id: OriginId,
    pub occurrence_id: OccurrenceId,
    pub record_anchor: AnchorRef,
    pub remains_unit_count: CountCell,
    pub cohort_cell_count: CountCell,
}

impl SyntheticDecedentRecord {
    /// Encode to canonical little-endian `FMT-SYNDEC-1` bytes (hand-written, zero `serde`),
    /// enforcing `INV-SUP-2` WONDER suppression rules on `cohort_cell_count`.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, DecedentGenRefusal> {
        self.remains_unit_count
            .validate_for_lane(CountLane::General)
            .map_err(|e| DecedentGenRefusal::InvalidInput {
                detail: format!("remains_unit_count encode error: {e}"),
            })?;
        self.cohort_cell_count
            .validate_wonder_release()
            .map_err(|e| DecedentGenRefusal::InvalidInput {
                detail: format!("cohort_cell_count WONDER encode error: {e}"),
            })?;

        let mut out = Vec::with_capacity(224);
        out.extend_from_slice(&FMT_SYNDEC_MAGIC);
        out.extend_from_slice(&FMT_SYNDEC_VERSION.to_le_bytes());
        self.decedent_key.encode_canonical(&mut out);
        self.authorizing_party_key.encode_canonical(&mut out);
        self.case_id.encode_canonical(&mut out);
        self.primary_unit_id.encode_canonical(&mut out);
        self.intake_tag.encode_canonical(&mut out);
        self.site_id.encode_canonical(&mut out);
        self.origin_id.encode_canonical(&mut out);
        self.occurrence_id.encode_canonical(&mut out);
        self.record_anchor.encode_canonical(&mut out);
        self.remains_unit_count
            .encode_canonical(&mut out)
            .map_err(|e| DecedentGenRefusal::InvalidInput {
                detail: format!("remains_unit_count FMT-SUPP-CELL-1 encode error: {e}"),
            })?;
        self.cohort_cell_count
            .encode_canonical(&mut out)
            .map_err(|e| DecedentGenRefusal::InvalidInput {
                detail: format!("cohort_cell_count FMT-SUPP-CELL-1 encode error: {e}"),
            })?;
        Ok(out)
    }

    /// Decode canonical `FMT-SYNDEC-1` bytes, rejecting bad magic, bad version, truncated
    /// payloads, invalid `CountCell` bounds/WONDER release violations, or trailing bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, DecedentGenRefusal> {
        if input.len() < 6 || input[0..4] != FMT_SYNDEC_MAGIC {
            return Err(DecedentGenRefusal::InvalidInput {
                detail: "invalid FMT-SYNDEC-1 magic (expected FDSD)".to_string(),
            });
        }
        let version = u16::from_le_bytes([input[4], input[5]]);
        if version != FMT_SYNDEC_VERSION {
            return Err(DecedentGenRefusal::InvalidInput {
                detail: format!("unsupported FMT-SYNDEC-1 version {version}"),
            });
        }
        let map_id_err = |e: fdcare_core::ids::IdError| DecedentGenRefusal::InvalidInput {
            detail: format!("FMT-SYNDEC-1 id decode error: {e}"),
        };
        let rest = &input[6..];
        let (decedent_key, rest) = TenantDecedentKey::decode_canonical(rest).map_err(map_id_err)?;
        let (authorizing_party_key, rest) =
            TenantPartyKey::decode_canonical(rest).map_err(map_id_err)?;
        let (case_id, rest) = CaseId::decode_canonical(rest).map_err(map_id_err)?;
        let (primary_unit_id, rest) = RemainsUnitId::decode_canonical(rest).map_err(map_id_err)?;
        let (intake_tag, rest) = TagDigest::decode_canonical(rest).map_err(map_id_err)?;
        let (site_id, rest) = SiteId::decode_canonical(rest).map_err(map_id_err)?;
        let (origin_id, rest) = OriginId::decode_canonical(rest).map_err(map_id_err)?;
        let (occurrence_id, rest) = OccurrenceId::decode_canonical(rest).map_err(map_id_err)?;
        let (record_anchor, rest) = AnchorRef::decode_canonical(rest).map_err(map_id_err)?;
        let (remains_unit_count, rest) =
            CountCell::decode_canonical_for_lane(rest, CountLane::General).map_err(|e| {
                DecedentGenRefusal::InvalidInput {
                    detail: format!("remains_unit_count decode error: {e}"),
                }
            })?;
        let (cohort_cell_count, rest) =
            CountCell::decode_canonical_for_lane(rest, CountLane::Wonder).map_err(|e| {
                DecedentGenRefusal::InvalidInput {
                    detail: format!("cohort_cell_count decode error: {e}"),
                }
            })?;
        cohort_cell_count.validate_wonder_release().map_err(|e| {
            DecedentGenRefusal::InvalidInput {
                detail: format!("cohort_cell_count WONDER release violation: {e}"),
            }
        })?;
        if !rest.is_empty() {
            return Err(DecedentGenRefusal::InvalidInput {
                detail: format!("{} unexpected trailing byte(s) in FMT-SYNDEC-1", rest.len()),
            });
        }
        Ok(Self {
            decedent_key,
            authorizing_party_key,
            case_id,
            primary_unit_id,
            intake_tag,
            site_id,
            origin_id,
            occurrence_id,
            record_anchor,
            remains_unit_count,
            cohort_cell_count,
        })
    }

    /// Canonical `L-01` BLAKE3 digest of this record's `FMT-SYNDEC-1` wire bytes.
    pub fn canonical_digest(&self) -> Result<Digest32, DecedentGenRefusal> {
        Ok(Digest32::blake3(&self.to_canonical_bytes()?))
    }

    /// Project this record into an [`AuditableRecord`] for mechanical schema-allowlist auditing.
    #[must_use]
    pub fn to_auditable_record(&self) -> AuditableRecord {
        let mut fields = BTreeMap::new();
        fields.insert(
            "decedent_key".to_string(),
            FieldValue::OpaqueDigest32(self.decedent_key.as_digest()),
        );
        fields.insert(
            "authorizing_party_key".to_string(),
            FieldValue::OpaqueDigest32(self.authorizing_party_key.as_digest()),
        );
        fields.insert(
            "case_id".to_string(),
            FieldValue::OpaqueU64Id(self.case_id.as_u64()),
        );
        fields.insert(
            "primary_unit_id".to_string(),
            FieldValue::OpaqueU64Id(self.primary_unit_id.as_u64()),
        );
        fields.insert(
            "intake_tag".to_string(),
            FieldValue::OpaqueDigest32(self.intake_tag.as_digest()),
        );
        fields.insert(
            "site_id".to_string(),
            FieldValue::OpaqueU64Id(self.site_id.as_u64()),
        );
        fields.insert(
            "origin_id".to_string(),
            FieldValue::OpaqueU64Id(self.origin_id.as_u64()),
        );
        fields.insert(
            "occurrence_id".to_string(),
            FieldValue::OpaqueU64Id(self.occurrence_id.as_u64()),
        );
        fields.insert(
            "record_anchor".to_string(),
            FieldValue::AnchorRef(self.record_anchor),
        );
        fields.insert(
            "remains_unit_count".to_string(),
            FieldValue::Count(self.remains_unit_count),
        );
        fields.insert(
            "cohort_cell_count".to_string(),
            FieldValue::Count(self.cohort_cell_count),
        );
        AuditableRecord { fields }
    }
}

/// Sealer-internal synthetic decedent pairing the sealed [`WorldDecedentKey`] (never leaves
/// `fdcare-sealer`, `INV-P1`) with the agent-visible [`SyntheticDecedentRecord`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SealedSyntheticDecedent {
    world_key: WorldDecedentKey,
    pub record: SyntheticDecedentRecord,
}

impl SealedSyntheticDecedent {
    /// Access the sealer-only [`WorldDecedentKey`] inside sealer code only.
    #[must_use]
    pub const fn sealer_world_key(&self) -> WorldDecedentKey {
        self.world_key
    }

    /// Strip the sealed [`WorldDecedentKey`] before handing the record across the sealer boundary.
    #[must_use]
    pub const fn into_agent_record(self) -> SyntheticDecedentRecord {
        self.record
    }
}

// ============================================================================
// Deterministic L-03 Philox4x32-10 Synthetic Decedent Generator
// ============================================================================

/// Deterministic, `Cx`-free synthetic decedent generator keyed strictly via lifted `L-03`
/// Philox4x32-10 (`fdcare_core::lift::philox::philox4x32_10`).
#[derive(Clone)]
pub struct SyntheticDecedentGenerator {
    config: DecedentGenConfig,
    philox_key: [u32; 2],
}

impl SyntheticDecedentGenerator {
    /// Construct a deterministic generator from a validated [`DecedentGenConfig`].
    pub fn new(config: DecedentGenConfig) -> Result<Self, DecedentGenRefusal> {
        config.validate()?;
        let philox_key =
            derive_philox_key(&config.world_seed, config.replicate, config.world_anchor);
        Ok(Self { config, philox_key })
    }

    /// Borrow the generator configuration.
    #[must_use]
    pub const fn config(&self) -> &DecedentGenConfig {
        &self.config
    }

    /// Deterministically generate one sealed synthetic decedent at logical `occurrence_index`.
    ///
    /// Pure function of `(config, occurrence_index)`: identical seeds and config always yield
    /// byte-identical `FMT-SYNDEC-1` records (`INV-DET-1`).
    pub fn generate_one(
        &self,
        occurrence_index: u64,
        sink: &mut dyn DecedentGenTraceSink,
    ) -> Result<SealedSyntheticDecedent, DecedentGenRefusal> {
        let occ_lo = occurrence_index as u32;
        let occ_hi = (occurrence_index >> 32) as u32;

        // 1. Sealed WorldDecedentKey (never emitted into SyntheticDecedentRecord, INV-P1).
        let world_nonce = self.draw_32_bytes(occ_lo, occ_hi, STREAM_WORLD_KEY);
        let world_key = WorldDecedentKey::sealer_derive(&self.config.world_secret, &world_nonce);

        // 2. Tenant-scoped pseudonymous keys (INV-ID-1, INV-ID-2, INV-ID-4).
        let dec_nonce = self.draw_32_bytes(occ_lo, occ_hi, STREAM_TENANT_DECEDENT);
        let decedent_key =
            TenantDecedentKey::derive_from_salt_and_nonce(&self.config.tenant_salt, &dec_nonce);

        let party_nonce = self.draw_32_bytes(occ_lo, occ_hi, STREAM_TENANT_PARTY);
        let authorizing_party_key =
            TenantPartyKey::derive_from_salt_and_nonce(&self.config.tenant_salt, &party_nonce);

        // 3. Intake tag digest.
        let tag_nonce = self.draw_32_bytes(occ_lo, occ_hi, STREAM_INTAKE_TAG);
        let mut tag_h = Blake3::new();
        tag_h.update(INTAKE_TAG_DOMAIN);
        tag_h.update(&tag_nonce);
        let intake_tag = TagDigest::from_digest(Digest32::from_bytes(tag_h.finalize().0));

        // 4. Opaque numeric ids (CaseId, RemainsUnitId, OccurrenceId).
        let id_blk = philox4x32_10([occ_lo, occ_hi, STREAM_OPAQUE_U64_IDS, 0], self.philox_key);
        let raw_case = ((u64::from(id_blk[1]) << 32) | u64::from(id_blk[0])).max(1);
        let raw_unit = ((u64::from(id_blk[3]) << 32) | u64::from(id_blk[2])).max(1);
        let case_id = CaseId::mint(raw_case);
        let primary_unit_id = RemainsUnitId::mint(raw_unit);
        let occurrence_id = OccurrenceId::mint(occurrence_index.saturating_add(1));

        // 5. Atlas SiteId, OriginId, and suppression-safe CountCells.
        let pool_blk = philox4x32_10(
            [occ_lo, occ_hi, STREAM_POOLS_AND_COUNTS, 0],
            self.philox_key,
        );
        let site_id = self.config.site_pool[(pool_blk[0] as usize) % self.config.site_pool.len()];
        let origin_id =
            self.config.origin_pool[(pool_blk[1] as usize) % self.config.origin_pool.len()];

        let units_n =
            1u64 + (u64::from(pool_blk[2]) % u64::from(self.config.max_units_per_decedent));
        let remains_unit_count = CountCell::observed(units_n);

        // Cohort count obeys WONDER release rule (INV-SUP-2): either Suppressed [0, 9] or Observed(>= 10).
        let cohort_cell_count = if (pool_blk[3] % 10) < 3 {
            CountCell::wonder_suppressed()
        } else {
            CountCell::observed(10 + u64::from(pool_blk[3] % 90))
        };

        // 6. Canonical S0 AnchorRef binding world_anchor and this opaque synthetic record.
        let mut commit_h = Blake3::new();
        commit_h.update(RECORD_COMMIT_DOMAIN);
        commit_h.update(decedent_key.as_digest().as_bytes());
        commit_h.update(authorizing_party_key.as_digest().as_bytes());
        commit_h.update(&case_id.as_u64().to_le_bytes());
        commit_h.update(&primary_unit_id.as_u64().to_le_bytes());
        commit_h.update(intake_tag.as_digest().as_bytes());
        commit_h.update(&site_id.as_u64().to_le_bytes());
        commit_h.update(&origin_id.as_u64().to_le_bytes());
        commit_h.update(&occurrence_id.as_u64().to_le_bytes());
        let record_commit_digest = Digest32::from_bytes(commit_h.finalize().0);

        let anchor_entries = [
            AnchorEntry::new(
                "CELL-GYM-SYNDEC",
                occurrence_id.as_u64(),
                record_commit_digest,
            )
            .map_err(|e| DecedentGenRefusal::InvalidInput {
                detail: format!("failed to build AnchorEntry: {e}"),
            })?,
            AnchorEntry::new(
                "WORLD-ANCHOR",
                self.config.replicate,
                self.config.world_anchor.as_digest(),
            )
            .map_err(|e| DecedentGenRefusal::InvalidInput {
                detail: format!("failed to build world AnchorEntry: {e}"),
            })?,
        ];
        let record_anchor = AnchorRef::from_anchor_entries(&anchor_entries).map_err(|e| {
            DecedentGenRefusal::InvalidInput {
                detail: format!("failed to compute AnchorRef: {e}"),
            }
        })?;

        let record = SyntheticDecedentRecord {
            decedent_key,
            authorizing_party_key,
            case_id,
            primary_unit_id,
            intake_tag,
            site_id,
            origin_id,
            occurrence_id,
            record_anchor,
            remains_unit_count,
            cohort_cell_count,
        };

        // Mechanical self-audit before returning so no invalid record can ever escape the generator.
        let auditable = record.to_auditable_record();
        audit_record(&auditable)?;
        let record_digest = record.canonical_digest()?;

        sink.emit(DecedentGenTraceEvent {
            event: "synthetic_decedent_generated",
            seed: None,
            occurrence_id: Some(occurrence_id.as_u64()),
            anchor_ref: Some(record_anchor),
            digest: Some(record_digest),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "case={} unit={} site={} origin={}",
                case_id.as_u64(),
                primary_unit_id.as_u64(),
                site_id.as_u64(),
                origin_id.as_u64()
            ),
        });

        Ok(SealedSyntheticDecedent { world_key, record })
    }

    /// Deterministically generate `count` synthetic decedents (`0..count`).
    pub fn generate_batch(
        &self,
        count: u64,
        sink: &mut dyn DecedentGenTraceSink,
    ) -> Result<Vec<SealedSyntheticDecedent>, DecedentGenRefusal> {
        let cap = usize::try_from(count).map_err(|_| DecedentGenRefusal::InvalidInput {
            detail: "batch count overflows usize".to_string(),
        })?;
        let mut out = Vec::with_capacity(cap);
        for idx in 0..count {
            out.push(self.generate_one(idx, sink)?);
        }
        Ok(out)
    }

    fn draw_32_bytes(&self, occ_lo: u32, occ_hi: u32, stream_tag: u32) -> [u8; 32] {
        let a = philox4x32_10([occ_lo, occ_hi, stream_tag, 0], self.philox_key);
        let b = philox4x32_10([occ_lo, occ_hi, stream_tag, 1], self.philox_key);
        let mut bytes = [0u8; 32];
        for (i, w) in a.iter().chain(b.iter()).enumerate() {
            bytes[i * 4..(i + 1) * 4].copy_from_slice(&w.to_le_bytes());
        }
        bytes
    }
}

fn derive_philox_key(world_seed: &[u8; 32], replicate: u64, world_anchor: AnchorRef) -> [u32; 2] {
    let mut h = Blake3::new();
    h.update(PHILOX_KEY_DOMAIN);
    h.update(world_seed);
    h.update(&replicate.to_le_bytes());
    h.update(world_anchor.as_digest().as_bytes());
    let d = h.finalize().0;
    let k0 = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
    let k1 = u32::from_le_bytes([d[4], d[5], d[6], d[7]]);
    [k0, k1]
}

// ============================================================================
// Schema Allowlist & `audit:decedent-gen` Auditor (OPEN-GYM-9, BD-052)
// ============================================================================

/// Expected typed value kind for each allowlisted field on [`SyntheticDecedentRecord`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AllowedFieldKind {
    OpaqueDigest32,
    AnchorRef,
    OpaqueU64Id,
    Count,
}

/// Complete normative allowlist of fields permitted on a Sim synthetic decedent record
/// (`OPEN-GYM-9`: ids, `AnchorRef`, and counts only).
pub const ALLOWLISTED_FIELD_SPECS: &[(&str, AllowedFieldKind)] = &[
    ("decedent_key", AllowedFieldKind::OpaqueDigest32),
    ("authorizing_party_key", AllowedFieldKind::OpaqueDigest32),
    ("case_id", AllowedFieldKind::OpaqueU64Id),
    ("primary_unit_id", AllowedFieldKind::OpaqueU64Id),
    ("intake_tag", AllowedFieldKind::OpaqueDigest32),
    ("site_id", AllowedFieldKind::OpaqueU64Id),
    ("origin_id", AllowedFieldKind::OpaqueU64Id),
    ("occurrence_id", AllowedFieldKind::OpaqueU64Id),
    ("record_anchor", AllowedFieldKind::AnchorRef),
    ("remains_unit_count", AllowedFieldKind::Count),
    ("cohort_cell_count", AllowedFieldKind::Count),
];

/// Typed field value inspected by [`audit_record`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FieldValue {
    OpaqueDigest32(Digest32),
    AnchorRef(AnchorRef),
    OpaqueU64Id(u64),
    Count(CountCell),
    /// Free-text string — ALWAYS refused by [`audit_record`].
    FreeText(String),
    /// Calendar date resembling a person's DOB/DOD — ALWAYS refused by [`audit_record`].
    CalendarDate {
        year: i32,
        month: u8,
        day: u8,
    },
    /// T3-sourced attribute — ALWAYS refused (`257 ExcludedT3SourceBlocked`).
    T3Sourced(String),
}

/// Structured record representation inspected by [`audit_record`] (supports negative-plant
/// mutation tests by inserting forbidden or non-allowlisted fields).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuditableRecord {
    pub fields: BTreeMap<String, FieldValue>,
}

const SEALED_KEY_TOKENS: &[&str] = &[
    "world_decedent_key",
    "world_key",
    "world_secret",
    "world_seed",
    "sealer_secret",
    "scorer_secret",
];

const RELATIONSHIP_TOKENS: &[&str] = &[
    "relationship",
    "relationship_to_interred",
    "kinship",
    "next_of_kin",
    "survivor_relation",
    "spouse",
];

const T3_SOURCE_TOKENS: &[&str] = &[
    "t3_",
    "_t3",
    "obituary",
    "findagrave",
    "legacy_com",
    "tribute_wall",
    "scraped_",
    "third_party_pii",
];

const NAME_AND_PII_TOKENS: &[&str] = &[
    "name",
    "given",
    "surname",
    "maiden",
    "alias",
    "ssn",
    "social_insurance",
    "email",
    "phone",
    "address",
    "street",
    "postal",
    "zip_code",
];

fn is_sin_identifier(lower: &str) -> bool {
    lower == "sin"
        || lower.starts_with("sin_")
        || lower.ends_with("_sin")
        || lower.contains("_sin_")
}

const DATE_TOKENS: &[&str] = &[
    "date",
    "dob",
    "dod",
    "birth",
    "death_day",
    "birthday",
    "calendar",
    "age_years",
    "month_of_birth",
];

/// Mechanically audit an [`AuditableRecord`] against the strict `OPEN-GYM-9` schema allowlist.
///
/// Refuses:
/// - Sealed key / secret leakage (`618`)
/// - Relationship-to-interred fields (`472`)
/// - T3-sourced fields (`257`)
/// - Name/PII fields (`215`)
/// - Calendar date fields (`215`)
/// - Any non-allowlisted field (`215`)
/// - Missing required allowlisted fields or any free-text / type mismatch (`215`)
pub fn audit_record(record: &AuditableRecord) -> Result<(), DecedentGenRefusal> {
    // 1. Classify and reject every forbidden field category first so planted negatives return
    //    their exact catalogue refusal code.
    for (field, value) in &record.fields {
        let lower = field.to_ascii_lowercase();

        if SEALED_KEY_TOKENS.iter().any(|tok| lower.contains(tok)) {
            return Err(DecedentGenRefusal::SealedKeyLeaked {
                field: field.clone(),
            });
        }
        if RELATIONSHIP_TOKENS.iter().any(|tok| lower.contains(tok)) {
            return Err(DecedentGenRefusal::RelationshipToInterredForbidden {
                field: field.clone(),
            });
        }
        if matches!(value, FieldValue::T3Sourced(_))
            || T3_SOURCE_TOKENS.iter().any(|tok| lower.contains(tok))
        {
            return Err(DecedentGenRefusal::ExcludedT3FieldForbidden {
                field: field.clone(),
                detail: "T3-sourced fields are barred from Sim decedents (OPEN-GYM-9)".to_string(),
            });
        }
        if NAME_AND_PII_TOKENS.iter().any(|tok| lower.contains(tok)) || is_sin_identifier(&lower) {
            return Err(DecedentGenRefusal::NameOrPiiFieldForbidden {
                field: field.clone(),
                detail: "name-like or direct personal-identifier field is forbidden (OPEN-GYM-9)"
                    .to_string(),
            });
        }
        if matches!(value, FieldValue::CalendarDate { .. })
            || DATE_TOKENS.iter().any(|tok| lower.contains(tok))
        {
            return Err(DecedentGenRefusal::DateFieldForbidden {
                field: field.clone(),
                detail: "calendar date / person-like date field is forbidden (OPEN-GYM-9)"
                    .to_string(),
            });
        }

        // Reject any field name absent from the strict schema allowlist!
        let Some(&(_, expected_kind)) = ALLOWLISTED_FIELD_SPECS
            .iter()
            .find(|&&(allowed, _)| allowed == field.as_str())
        else {
            return Err(DecedentGenRefusal::UnallowlistedField {
                field: field.clone(),
                detail: "field is not in ALLOWLISTED_FIELD_SPECS (ids, AnchorRef, and counts only)"
                    .to_string(),
            });
        };

        // Verify value kind matches the strict typed slot (free text is ALWAYS refused!).
        let type_ok = matches!(
            (expected_kind, value),
            (
                AllowedFieldKind::OpaqueDigest32,
                FieldValue::OpaqueDigest32(_)
            ) | (AllowedFieldKind::AnchorRef, FieldValue::AnchorRef(_))
                | (AllowedFieldKind::OpaqueU64Id, FieldValue::OpaqueU64Id(_))
                | (AllowedFieldKind::Count, FieldValue::Count(_))
        );
        if !type_ok {
            return Err(DecedentGenRefusal::FreeTextOrTypeMismatch {
                field: field.clone(),
                detail: format!(
                    "expected {:?}, found non-matching or FreeText value",
                    expected_kind
                ),
            });
        }

        if let FieldValue::Count(cell) = value {
            if field == "cohort_cell_count" {
                cell.validate_wonder_release()
                    .map_err(|e| DecedentGenRefusal::InvalidInput {
                        detail: format!("cohort_cell_count failed WONDER release check: {e}"),
                    })?;
            } else {
                cell.validate_for_lane(fdcare_core::count::CountLane::General)
                    .map_err(|e| DecedentGenRefusal::InvalidInput {
                        detail: format!("count field '{field}' invalid: {e}"),
                    })?;
            }
        }
    }

    // 2. Verify every required allowlisted field is present.
    for &(required_field, _) in ALLOWLISTED_FIELD_SPECS {
        if !record.fields.contains_key(required_field) {
            return Err(DecedentGenRefusal::FreeTextOrTypeMismatch {
                field: required_field.to_string(),
                detail: "required allowlisted id/count field missing".to_string(),
            });
        }
    }

    Ok(())
}

/// Parameters for a deterministic `audit:decedent-gen` sweep over `seed_count >= 1,000` seeds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuditDecedentGenParams {
    pub seed_start: u64,
    pub seed_count: u64,
    pub records_per_seed: u64,
    pub replicate: u64,
    pub world_anchor: AnchorRef,
    pub site_pool: Vec<SiteId>,
    pub origin_pool: Vec<OriginId>,
    pub max_units_per_decedent: u8,
}

impl AuditDecedentGenParams {
    /// Default M0 audit parameters: `1,000` seeds (`0..1000`) × `4` decedents/seed (`4,000` records).
    #[must_use]
    pub fn default_m0() -> Self {
        let world_anchor = AnchorRef::from_canonical_anchor_bytes(b"FDAN-M0-DECEDENT-GEN-AUDIT-V1");
        Self {
            seed_start: 0,
            seed_count: 1_000,
            records_per_seed: 4,
            replicate: 0,
            world_anchor,
            site_pool: (1u64..=8).map(SiteId::mint).collect(),
            origin_pool: (101u64..=132).map(OriginId::mint).collect(),
            max_units_per_decedent: 3,
        }
    }

    /// Canonical BLAKE3 digest of all audit input parameters.
    #[must_use]
    pub fn inputs_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(AUDIT_INPUTS_DOMAIN);
        h.update(&self.seed_start.to_le_bytes());
        h.update(&self.seed_count.to_le_bytes());
        h.update(&self.records_per_seed.to_le_bytes());
        h.update(&self.replicate.to_le_bytes());
        h.update(self.world_anchor.as_digest().as_bytes());
        h.update(&(self.site_pool.len() as u64).to_le_bytes());
        for s in &self.site_pool {
            h.update(&s.as_u64().to_le_bytes());
        }
        h.update(&(self.origin_pool.len() as u64).to_le_bytes());
        for o in &self.origin_pool {
            h.update(&o.as_u64().to_le_bytes());
        }
        h.update(&[self.max_units_per_decedent]);
        Digest32::from_bytes(h.finalize().0)
    }
}

/// Source digests pinned mechanically in every `audit:decedent-gen` report.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AuditSourceDigests {
    pub decedent_gen_rs_blake3: Digest32,
    pub l01_hash_rs_blake3: Digest32,
    pub l03_philox_rs_blake3: Digest32,
}

impl AuditSourceDigests {
    /// Compute canonical BLAKE3 digests of the live source texts.
    #[must_use]
    pub fn current() -> Self {
        Self {
            decedent_gen_rs_blake3: Digest32::blake3(DECEDENT_GEN_SOURCE_TEXT.as_bytes()),
            l01_hash_rs_blake3: Digest32::blake3(L01_SOURCE_TEXT.as_bytes()),
            l03_philox_rs_blake3: Digest32::blake3(L03_SOURCE_TEXT.as_bytes()),
        }
    }
}

/// Complete structured report produced by [`run_audit_decedent_gen`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DecedentGenAuditReport {
    pub seeds_audited: u64,
    pub records_audited: u64,
    pub name_fields_emitted: u64,
    pub date_fields_emitted: u64,
    pub t3_fields_emitted: u64,
    pub relationship_fields_emitted: u64,
    pub unallowlisted_fields_emitted: u64,
    pub free_text_fields_emitted: u64,
    pub sealed_key_leaks: u64,
    pub byte_identical_replays_passed: u64,
    pub id_collisions: u64,
    pub planted_negatives_killed: u64,
    pub planted_negatives_total: u64,
    pub inputs_digest: Digest32,
    pub corpus_output_digest: Digest32,
    pub source_digests: AuditSourceDigests,
}

impl DecedentGenAuditReport {
    /// Returns `true` iff every zero-defect and negative-plant criterion succeeded.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.seeds_audited >= 1_000
            && self.name_fields_emitted == 0
            && self.date_fields_emitted == 0
            && self.t3_fields_emitted == 0
            && self.relationship_fields_emitted == 0
            && self.unallowlisted_fields_emitted == 0
            && self.free_text_fields_emitted == 0
            && self.sealed_key_leaks == 0
            && self.id_collisions == 0
            && self.byte_identical_replays_passed == self.seeds_audited
            && self.planted_negatives_killed == self.planted_negatives_total
            && self.planted_negatives_total >= 8
    }
}

/// Derive a deterministic 32-byte seed material vector from a numeric seed index and domain tag.
#[must_use]
pub fn derive_seed_bytes(domain: &[u8], seed_index: u64) -> [u8; 32] {
    let mut h = Blake3::new();
    h.update(domain);
    h.update(&seed_index.to_le_bytes());
    h.finalize().0
}

/// Execute the full `audit:decedent-gen` sweep over `params.seed_count` seeds (checking `0` name,
/// date, T3, relationship, unallowlisted, free-text, and sealed-key fields; byte-identical output
/// on repeated runs of the same seed; zero id collisions across seeds; and killing all planted
/// negative mutations).
pub fn run_audit_decedent_gen(
    params: &AuditDecedentGenParams,
    sink: &mut dyn DecedentGenTraceSink,
) -> Result<DecedentGenAuditReport, DecedentGenRefusal> {
    if params.seed_count == 0 || params.records_per_seed == 0 {
        return Err(DecedentGenRefusal::InvalidInput {
            detail: "seed_count and records_per_seed must be >= 1".to_string(),
        });
    }

    let inputs_digest = params.inputs_digest();
    let source_digests = AuditSourceDigests::current();

    sink.emit(DecedentGenTraceEvent {
        event: "audit_decedent_gen_start",
        seed: Some(params.seed_start),
        occurrence_id: None,
        anchor_ref: Some(params.world_anchor),
        digest: Some(inputs_digest),
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "seeds={}..{} records_per_seed={} src_decedent_gen={} src_l01_hash={} src_l03_philox={}",
            params.seed_start,
            params.seed_start.saturating_add(params.seed_count),
            params.records_per_seed,
            source_digests.decedent_gen_rs_blake3.to_hex(),
            source_digests.l01_hash_rs_blake3.to_hex(),
            source_digests.l03_philox_rs_blake3.to_hex()
        ),
    });

    let mut seen_decedent_keys = BTreeSet::new();
    let mut seen_party_keys = BTreeSet::new();
    let mut seen_tags = BTreeSet::new();
    let mut seen_anchors = BTreeSet::new();
    let mut seen_case_ids = BTreeSet::new();
    let mut seen_unit_ids = BTreeSet::new();
    let mut seen_world_keys = BTreeSet::new();

    let mut corpus_hasher = Blake3::new();
    corpus_hasher.update(AUDIT_CORPUS_DOMAIN);
    corpus_hasher.update(inputs_digest.as_bytes());

    let mut records_audited = 0u64;
    let mut byte_identical_replays_passed = 0u64;
    let mut id_collisions = 0u64;
    let mut name_fields_emitted = 0u64;
    let mut date_fields_emitted = 0u64;
    let mut t3_fields_emitted = 0u64;
    let mut relationship_fields_emitted = 0u64;
    let mut unallowlisted_fields_emitted = 0u64;
    let mut free_text_fields_emitted = 0u64;
    let mut sealed_key_leaks = 0u64;

    let mut quiet = NoopDecedentTraceSink;
    let mut sample_record_for_plants: Option<SyntheticDecedentRecord> = None;

    for offset in 0..params.seed_count {
        let seed_idx = params.seed_start.saturating_add(offset);
        let cfg = DecedentGenConfig {
            world_seed: derive_seed_bytes(b"FDCARE-AUDIT-WORLD-SEED\0", seed_idx),
            tenant_salt: derive_seed_bytes(b"FDCARE-AUDIT-TENANT-SALT\0", seed_idx),
            world_secret: derive_seed_bytes(b"FDCARE-AUDIT-WORLD-SECRET\0", seed_idx),
            replicate: params.replicate,
            world_anchor: params.world_anchor,
            site_pool: params.site_pool.clone(),
            origin_pool: params.origin_pool.clone(),
            max_units_per_decedent: params.max_units_per_decedent,
        };

        let gen_a = SyntheticDecedentGenerator::new(cfg.clone())?;
        let gen_b = SyntheticDecedentGenerator::new(cfg)?;
        let batch_a = gen_a.generate_batch(params.records_per_seed, &mut quiet)?;
        let batch_b = gen_b.generate_batch(params.records_per_seed, &mut quiet)?;

        let mut seed_all_identical = batch_a.len() == batch_b.len();
        let mut last_record_digest: Option<Digest32> = None;
        for (sealed_a, sealed_b) in batch_a.iter().zip(batch_b.iter()) {
            let bytes_a = sealed_a.record.to_canonical_bytes()?;
            let bytes_b = sealed_b.record.to_canonical_bytes()?;
            last_record_digest = Some(Digest32::blake3(&bytes_a));
            if bytes_a != bytes_b
                || sealed_a.sealer_world_key().sealer_digest()
                    != sealed_b.sealer_world_key().sealer_digest()
            {
                seed_all_identical = false;
            }

            // Round-trip wire decode check
            let decoded = SyntheticDecedentRecord::decode_canonical(&bytes_a)?;
            if decoded != sealed_a.record {
                return Err(DecedentGenRefusal::InvalidInput {
                    detail: format!("FMT-SYNDEC-1 round-trip mismatch at seed {seed_idx}"),
                });
            }

            let rec = sealed_a.record;
            if sample_record_for_plants.is_none() {
                sample_record_for_plants = Some(rec);
            }

            // Schema allowlist audit
            let auditable = rec.to_auditable_record();
            match audit_record(&auditable) {
                Ok(()) => {}
                Err(DecedentGenRefusal::NameOrPiiFieldForbidden { .. }) => name_fields_emitted += 1,
                Err(DecedentGenRefusal::DateFieldForbidden { .. }) => date_fields_emitted += 1,
                Err(DecedentGenRefusal::ExcludedT3FieldForbidden { .. }) => t3_fields_emitted += 1,
                Err(DecedentGenRefusal::RelationshipToInterredForbidden { .. }) => {
                    relationship_fields_emitted += 1;
                }
                Err(DecedentGenRefusal::UnallowlistedField { .. }) => {
                    unallowlisted_fields_emitted += 1;
                }
                Err(DecedentGenRefusal::FreeTextOrTypeMismatch { .. }) => {
                    free_text_fields_emitted += 1;
                }
                Err(DecedentGenRefusal::SealedKeyLeaked { .. }) => sealed_key_leaks += 1,
                Err(other) => return Err(other),
            }

            // Collision tracking across all seeds and occurrences
            if !seen_decedent_keys.insert(rec.decedent_key)
                || !seen_party_keys.insert(rec.authorizing_party_key)
                || !seen_tags.insert(rec.intake_tag)
                || !seen_anchors.insert(rec.record_anchor)
                || !seen_case_ids.insert(rec.case_id)
                || !seen_unit_ids.insert(rec.primary_unit_id)
                || !seen_world_keys.insert(sealed_a.sealer_world_key().sealer_digest())
            {
                id_collisions += 1;
            }

            corpus_hasher.update(&bytes_a);
            records_audited += 1;
        }

        if seed_all_identical {
            byte_identical_replays_passed += 1;
        }

        // Emit periodic progress checkpoints (every 250 seeds) with ids and digests, zero PII.
        if offset == 0 || (offset + 1).is_multiple_of(250) || offset + 1 == params.seed_count {
            let last_rec = batch_a.last().map(|s| s.record);
            sink.emit(DecedentGenTraceEvent {
                event: "audit_seed_checkpoint",
                seed: Some(seed_idx),
                occurrence_id: last_rec.map(|r| r.occurrence_id.as_u64()),
                anchor_ref: last_rec.map(|r| r.record_anchor),
                digest: last_record_digest,
                refusal_code: None,
                exit_code: None,
                detail: format!(
                    "checked_seeds={} records={} collisions={id_collisions} byte_identical={seed_all_identical}",
                    offset + 1,
                    records_audited
                ),
            });
        }
    }

    // Run planted negatives against the schema allowlist auditor.
    let base_auditable = sample_record_for_plants
        .ok_or_else(|| DecedentGenRefusal::InvalidInput {
            detail: "no sample record generated".to_string(),
        })?
        .to_auditable_record();

    let planted_cases: &[(&str, &str, FieldValue, u16)] = &[
        (
            "planted_name_field",
            "decedent_name",
            FieldValue::FreeText("Jane Synthetic Doe".to_string()),
            215,
        ),
        (
            "planted_surname_field",
            "surname",
            FieldValue::FreeText("Public".to_string()),
            215,
        ),
        (
            "planted_birth_date_field",
            "date_of_birth",
            FieldValue::CalendarDate {
                year: 1945,
                month: 4,
                day: 12,
            },
            215,
        ),
        (
            "planted_death_date_text",
            "death_date",
            FieldValue::FreeText("2026-10-15".to_string()),
            215,
        ),
        (
            "planted_t3_obituary",
            "obituary_source",
            FieldValue::T3Sourced("t3:obituary-scrape".to_string()),
            257,
        ),
        (
            "planted_relationship_472",
            "relationship_to_interred",
            FieldValue::FreeText("spouse".to_string()),
            472,
        ),
        (
            "planted_unallowlisted_non_id",
            "extra_notes",
            FieldValue::FreeText("non-id free text".to_string()),
            215,
        ),
        (
            "planted_free_text_in_anchor_slot",
            "record_anchor",
            FieldValue::FreeText("free-text-anchor-01".to_string()),
            215,
        ),
        (
            "planted_sealed_world_key_leak",
            "world_decedent_key",
            FieldValue::OpaqueDigest32(Digest32::blake3(b"leaked-world-key")),
            618,
        ),
    ];

    let mut planted_negatives_killed = 0u64;
    let planted_negatives_total = planted_cases.len() as u64;
    for &(label, field, ref val, expected_code) in planted_cases {
        let mut mutated = base_auditable.clone();
        mutated.fields.insert(field.to_string(), val.clone());
        match audit_record(&mutated) {
            Err(err) if err.code() == expected_code => {
                planted_negatives_killed += 1;
                sink.emit(DecedentGenTraceEvent {
                    event: "audit_planted_negative_killed",
                    seed: None,
                    occurrence_id: None,
                    anchor_ref: Some(params.world_anchor),
                    digest: None,
                    refusal_code: Some(err.code()),
                    exit_code: Some(err.exit_code()),
                    detail: format!("case={label} refused_field={field}"),
                });
            }
            Err(err) => {
                sink.emit(DecedentGenTraceEvent {
                    event: "audit_planted_negative_wrong_code",
                    seed: None,
                    occurrence_id: None,
                    anchor_ref: Some(params.world_anchor),
                    digest: None,
                    refusal_code: Some(err.code()),
                    exit_code: Some(err.exit_code()),
                    detail: format!("case={label} expected={expected_code} got={}", err.code()),
                });
            }
            Ok(()) => {
                sink.emit(DecedentGenTraceEvent {
                    event: "audit_planted_negative_survived",
                    seed: None,
                    occurrence_id: None,
                    anchor_ref: Some(params.world_anchor),
                    digest: None,
                    refusal_code: None,
                    exit_code: None,
                    detail: format!("case={label} unexpectedly passed"),
                });
            }
        }
    }

    let corpus_output_digest = Digest32::from_bytes(corpus_hasher.finalize().0);
    let report = DecedentGenAuditReport {
        seeds_audited: params.seed_count,
        records_audited,
        name_fields_emitted,
        date_fields_emitted,
        t3_fields_emitted,
        relationship_fields_emitted,
        unallowlisted_fields_emitted,
        free_text_fields_emitted,
        sealed_key_leaks,
        byte_identical_replays_passed,
        id_collisions,
        planted_negatives_killed,
        planted_negatives_total,
        inputs_digest,
        corpus_output_digest,
        source_digests,
    };

    sink.emit(DecedentGenTraceEvent {
        event: "audit_decedent_gen_complete",
        seed: None,
        occurrence_id: None,
        anchor_ref: Some(params.world_anchor),
        digest: Some(corpus_output_digest),
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "passed={} seeds={} records={} planted_killed={}/{} inputs={} corpus={}",
            report.passed(),
            report.seeds_audited,
            report.records_audited,
            report.planted_negatives_killed,
            report.planted_negatives_total,
            report.inputs_digest.to_hex(),
            report.corpus_output_digest.to_hex()
        ),
    });

    Ok(report)
}

// ============================================================================
// Unit Tests (`unit:fdcare-sealer::decedent_gen`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config(seed_idx: u64) -> DecedentGenConfig {
        DecedentGenConfig {
            world_seed: derive_seed_bytes(b"UNIT-WORLD-SEED\0", seed_idx),
            tenant_salt: derive_seed_bytes(b"UNIT-TENANT-SALT\0", seed_idx),
            world_secret: derive_seed_bytes(b"UNIT-WORLD-SECRET\0", seed_idx),
            replicate: 0,
            world_anchor: AnchorRef::from_canonical_anchor_bytes(b"FDAN-UNIT-TEST-ANCHOR-V1"),
            site_pool: vec![SiteId::mint(1), SiteId::mint(2), SiteId::mint(3)],
            origin_pool: vec![OriginId::mint(10), OriginId::mint(11), OriginId::mint(12)],
            max_units_per_decedent: 3,
        }
    }

    #[test]
    fn schema_allowlist() {
        let mut sink = NoopDecedentTraceSink;
        let generator = SyntheticDecedentGenerator::new(test_config(42)).expect("generator");
        let rec = generator
            .generate_one(0, &mut sink)
            .expect("generate one")
            .into_agent_record();

        // Clean generated record passes the strict schema allowlist.
        let clean = rec.to_auditable_record();
        assert!(audit_record(&clean).is_ok());
        assert_eq!(clean.fields.len(), ALLOWLISTED_FIELD_SPECS.len());

        // Planted negative 1: name-like field -> refused 215 (exit 7)
        let mut with_name = clean.clone();
        with_name.fields.insert(
            "decedent_name".to_string(),
            FieldValue::FreeText("Alice Example".to_string()),
        );
        let err_name = audit_record(&with_name).expect_err("name field must be refused");
        assert_eq!(err_name.code(), 215);
        assert_eq!(err_name.exit_code(), 7);
        assert!(matches!(
            err_name,
            DecedentGenRefusal::NameOrPiiFieldForbidden { .. }
        ));

        // Planted negative 2: calendar date field -> refused 215 (exit 7)
        let mut with_dob = clean.clone();
        with_dob.fields.insert(
            "birth_date".to_string(),
            FieldValue::CalendarDate {
                year: 1948,
                month: 7,
                day: 19,
            },
        );
        let err_dob = audit_record(&with_dob).expect_err("birth_date field must be refused");
        assert_eq!(err_dob.code(), 215);
        assert!(matches!(
            err_dob,
            DecedentGenRefusal::DateFieldForbidden { .. }
        ));

        // Planted negative 3: T3-sourced field -> refused 257 (exit 7)
        let mut with_t3 = clean.clone();
        with_t3.fields.insert(
            "t3_obituary_ref".to_string(),
            FieldValue::T3Sourced("https://obits.example/123".to_string()),
        );
        let err_t3 = audit_record(&with_t3).expect_err("T3 field must be refused");
        assert_eq!(err_t3.code(), 257);
        assert_eq!(err_t3.exit_code(), 7);

        // Planted negative 4: relationship-to-interred field -> refused 472 (exit 7)
        let mut with_rel = clean.clone();
        with_rel.fields.insert(
            "relationship_to_interred".to_string(),
            FieldValue::FreeText("child".to_string()),
        );
        let err_rel = audit_record(&with_rel).expect_err("relationship field must be refused");
        assert_eq!(err_rel.code(), 472);
        assert_eq!(err_rel.exit_code(), 7);

        // Planted negative 5: arbitrary unallowlisted non-id field (even numeric!) -> refused 215
        let mut with_extra = clean.clone();
        with_extra
            .fields
            .insert("grief_score".to_string(), FieldValue::OpaqueU64Id(99));
        let err_extra = audit_record(&with_extra).expect_err("non-allowlisted field must fail");
        assert_eq!(err_extra.code(), 215);
        assert!(matches!(
            err_extra,
            DecedentGenRefusal::UnallowlistedField { .. }
        ));

        // Planted negative 6: sealed WorldDecedentKey leaked -> refused 618 (exit 7)
        let mut with_world_key = clean;
        with_world_key.fields.insert(
            "world_decedent_key".to_string(),
            FieldValue::OpaqueDigest32(Digest32::blake3(b"secret")),
        );
        let err_wk = audit_record(&with_world_key).expect_err("sealed key leak must refuse 618");
        assert_eq!(err_wk.code(), 618);
        assert_eq!(err_wk.exit_code(), 7);
    }

    #[test]
    fn distinct_ids_no_collision_across_seeds() {
        let mut sink = NoopDecedentTraceSink;
        let mut dec_keys = BTreeSet::new();
        let mut party_keys = BTreeSet::new();
        let mut tags = BTreeSet::new();
        let mut anchors = BTreeSet::new();
        let mut case_ids = BTreeSet::new();
        let mut unit_ids = BTreeSet::new();
        let mut world_keys = BTreeSet::new();

        for seed in 0u64..256 {
            let generator = SyntheticDecedentGenerator::new(test_config(seed)).expect("gen");
            let batch = generator.generate_batch(4, &mut sink).expect("batch");
            for sealed in batch {
                let r = sealed.record;
                assert!(
                    dec_keys.insert(r.decedent_key),
                    "TenantDecedentKey collision"
                );
                assert!(
                    party_keys.insert(r.authorizing_party_key),
                    "TenantPartyKey collision"
                );
                assert!(tags.insert(r.intake_tag), "TagDigest collision");
                assert!(anchors.insert(r.record_anchor), "AnchorRef collision");
                assert!(case_ids.insert(r.case_id), "CaseId collision");
                assert!(
                    unit_ids.insert(r.primary_unit_id),
                    "RemainsUnitId collision"
                );
                assert!(
                    world_keys.insert(sealed.sealer_world_key().sealer_digest()),
                    "WorldDecedentKey collision"
                );
            }
        }
        assert_eq!(dec_keys.len(), 1_024);
        assert_eq!(anchors.len(), 1_024);
    }

    #[test]
    fn ids_are_anchorref_not_free_text() {
        let mut sink = NoopDecedentTraceSink;
        let generator = SyntheticDecedentGenerator::new(test_config(7)).expect("gen");
        let rec = generator
            .generate_one(0, &mut sink)
            .expect("gen one")
            .into_agent_record();

        let auditable = rec.to_auditable_record();
        // Verify record_anchor is strictly a typed AnchorRef (64-hex digest, never free text),
        // and NO field anywhere in the record carries FreeText or CalendarDate.
        assert!(matches!(
            auditable.fields.get("record_anchor"),
            Some(FieldValue::AnchorRef(a)) if a.as_digest().to_hex().len() == 64
        ));
        for (name, val) in &auditable.fields {
            assert!(
                !matches!(
                    val,
                    FieldValue::FreeText(_)
                        | FieldValue::CalendarDate { .. }
                        | FieldValue::T3Sourced(_)
                ),
                "field '{name}' unexpectedly contained free text, date, or T3 value"
            );
        }

        // Planted negative: replacing `record_anchor` with a FreeText string MUST fail audit!
        let mut bad_anchor = auditable.clone();
        bad_anchor.fields.insert(
            "record_anchor".to_string(),
            FieldValue::FreeText("human-readable-anchor-text".to_string()),
        );
        let err = audit_record(&bad_anchor).expect_err("free-text AnchorRef must fail audit");
        assert_eq!(err.code(), 215);
        assert!(matches!(
            err,
            DecedentGenRefusal::FreeTextOrTypeMismatch { .. }
        ));

        // Planted negative: replacing `decedent_key` with FreeText MUST fail audit!
        let mut bad_key = auditable;
        bad_key.fields.insert(
            "decedent_key".to_string(),
            FieldValue::FreeText("decedent-john-doe".to_string()),
        );
        assert_eq!(
            audit_record(&bad_key)
                .expect_err("free-text decedent_key must fail audit")
                .code(),
            215
        );
    }

    #[test]
    fn same_seed_gives_byte_identical_output_via_l03_philox_and_canonical_codec_round_trips() {
        let mut sink = NoopDecedentTraceSink;
        let cfg = test_config(1337);
        let gen1 = SyntheticDecedentGenerator::new(cfg.clone()).expect("gen1");
        let gen2 = SyntheticDecedentGenerator::new(cfg).expect("gen2");

        let b1 = gen1.generate_batch(16, &mut sink).expect("b1");
        let b2 = gen2.generate_batch(16, &mut sink).expect("b2");

        for (s1, s2) in b1.iter().zip(b2.iter()) {
            let w1 = s1.record.to_canonical_bytes().expect("encode 1");
            let w2 = s2.record.to_canonical_bytes().expect("encode 2");
            assert_eq!(
                w1, w2,
                "same seed MUST yield byte-identical FMT-SYNDEC-1 bytes"
            );
            assert_eq!(
                s1.sealer_world_key().sealer_digest(),
                s2.sealer_world_key().sealer_digest()
            );
            assert_eq!(
                SyntheticDecedentRecord::decode_canonical(&w1).expect("decode"),
                s1.record
            );
        }

        // Different seed produces distinct canonical bytes.
        let gen_other = SyntheticDecedentGenerator::new(test_config(1338)).expect("other");
        let other = gen_other.generate_one(0, &mut sink).expect("other 0");
        assert_ne!(
            b1[0].record.to_canonical_bytes().expect("encode b1[0]"),
            other.record.to_canonical_bytes().expect("encode other")
        );

        // Trailing / malformed wire bytes are refused.
        let mut bad_bytes = b1[0].record.to_canonical_bytes().expect("encode bad_bytes");
        bad_bytes.push(0x00);
        assert!(SyntheticDecedentRecord::decode_canonical(&bad_bytes).is_err());
        assert!(SyntheticDecedentRecord::decode_canonical(b"NOPE").is_err());

        // Redacted Debug never leaks raw seeds.
        let dbg_str = format!("{:?}", gen1.config());
        assert!(dbg_str.contains("[REDACTED]"));
    }

    #[test]
    fn config_validation_and_wonder_suppression_refusals() {
        let mut empty_sites = test_config(1);
        empty_sites.site_pool.clear();
        let err_s = SyntheticDecedentGenerator::new(empty_sites)
            .err()
            .expect("empty site_pool must fail");
        assert_eq!(err_s.code(), 248);
        assert_eq!(err_s.exit_code(), 3);

        let mut empty_origins = test_config(1);
        empty_origins.origin_pool.clear();
        let err_o = SyntheticDecedentGenerator::new(empty_origins)
            .err()
            .expect("empty origin_pool must fail");
        assert_eq!(err_o.code(), 248);

        let mut zero_units = test_config(1);
        zero_units.max_units_per_decedent = 0;
        let err_u = SyntheticDecedentGenerator::new(zero_units)
            .err()
            .expect("zero max_units must fail");
        assert_eq!(err_u.code(), 248);

        // Planted negative: raw unsuppressed WONDER cohort count Observed(5) must be refused
        // on both audit_record and FMT-SYNDEC-1 encode.
        let mut sink = NoopDecedentTraceSink;
        let generator = SyntheticDecedentGenerator::new(test_config(99)).expect("gen");
        let mut rec = generator
            .generate_one(0, &mut sink)
            .expect("gen one")
            .into_agent_record();
        rec.cohort_cell_count = CountCell::observed(5);
        assert!(audit_record(&rec.to_auditable_record()).is_err());
        assert!(rec.to_canonical_bytes().is_err());
    }
}
