//! Append-only vintage tape (`FMT-TAPE-1`), resolution log (`FMT-RESL-1`), staleness monitor,
//! §10.4 seven-lane registry, and bit-identical `ReplayKernel` projection (plan §10.4–§10.8;
//! `BD-033`, `GATE-TAPE-01 (a), (d)`).
//!
//! # Layer law (S1)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero `serde`, zero `asupersync`, zero direct
//! OS I/O (persists strictly through [`crate::ledger::Store`] + [`crate::ledger::LedgerWriter`]
//! in `CELL-TAPE`), zero `HashMap` iteration feeding any digest (`BTreeMap`/`BTreeSet` only).
//!
//! # Invariants enforced here
//!
//! - **INV-TAPE-1:** Every public or synthetic source pull commits an append-only [`TapeEntry`]
//!   (`FMT-TAPE-1`) carrying pull time (`captured`), data `vintage`, `population_vintage`
//!   (where denominators enter), `content_digest`, `terms_digest`, and `manifest_digest`
//!   referencing the single `SourceManifest` (`FMT-VINTAGE-1`) by digest (no second snapshot
//!   record exists). Existing tape entries are never rewritten or backdated (`230`).
//! - **G-TAPE (`234 SourceStale`, exit `6`):** Gate-eligible scoring and `ResolutionKind::First`
//!   resolution accept ONLY the vintage rule's first-capture snapshot on a non-stale lane.
//!   Attempting to resolve from a non-first snapshot or a stale lane refuses `234 SourceStale`
//!   (exit `6`); no CLI flag waives `234`.
//! - **ADR-GUARD-03 (Stale reads):** Plain reads of a stale lane (e.g. paused StatCan
//!   `13-10-0768`, `GATE-TAPE-01 (d)`) succeed with `LaneState::Stale { since }` and CLI outcome
//!   exit code `4` (never a refusal).

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use fdcare_core::ids::{ClaimId, Digest32, SourceId, VintageRef, WorldKind};
use fdcare_core::kernelctl::{DeterminismClass, KernelId};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::refusal::{
    Locator, RaiseContext, Refusal, RefusalBasis, RefusalCatalog, RefusalCode,
};
use fdcare_core::time::{DcInstant, Duration};

use crate::cas::{MetadataContract, read_cas_verified};
use crate::ledger::{
    Anchor, AppendRequest, CellId, CommittedRecord, LedgerReader, LedgerRecord, LedgerRefusal,
    LedgerTraceEvent, LedgerWriter, RecordKind, RecordTime, Store, TraceSink,
};
use crate::replay::ReplayKernel;

/// Canonical magic bytes for `FMT-TAPE-1` (`TapeEntry`, plan §10.6, §12.4).
pub const FMT_TAPE_MAGIC: [u8; 4] = *b"FDTP";
/// Canonical version for `FMT-TAPE-1` (`N = 1`).
pub const FMT_TAPE_VERSION: u16 = 1;
/// Previous canonical version `N - 1` accepted by the `FMT-TAPE-1` reader (ADR-LEDGER-03).
pub const FMT_TAPE_VERSION_PREV: u16 = 0;

/// Canonical magic bytes for `FMT-RESL-1` (`Resolution`, plan §10.6).
pub const FMT_RESL_MAGIC: [u8; 4] = *b"FDLR";
/// Canonical version for `FMT-RESL-1` (`N = 1`).
pub const FMT_RESL_VERSION: u16 = 1;
/// Previous canonical version `N - 1` accepted by the `FMT-RESL-1` reader (ADR-LEDGER-03).
pub const FMT_RESL_VERSION_PREV: u16 = 0;

/// Non-refusal CLI exit code for reading a stale lane (`ADR-GUARD-03`, §10.7, `GATE-TAPE-01 (d)`).
pub const STALE_READ_EXIT_CODE: u8 = 4;

/// Maximum length in bytes of a tape slug identifier or URL.
pub const MAX_TAPE_STR_LEN: usize = 512;

const TAPE_ENTRY_ID_DOMAIN: &[u8] = b"FDCARE-FMT-TAPE-1-ENTRY-ID-V1\0";
const RESOLUTION_ID_DOMAIN: &[u8] = b"FDCARE-FMT-RESL-1-ID-V1\0";
const SOURCE_MANIFEST_REF_DOMAIN: &[u8] = b"FDCARE-FMT-VINTAGE-1-MANIFEST-V1\0";
const WEEK1_MANIFEST_DOMAIN: &[u8] = b"FDCARE-WEEK1-TAPE-MANIFEST-V1\0";
const TAPE_PROJ_DOMAIN: &[u8] = b"FDCARE-PROJ-TAPE-V1\0";

// ============================================================================
// Typed Tape Refusals (exact codes & exits from registries/refusals.toml)
// ============================================================================

/// Typed refusal produced by the vintage tape and resolution engine (plan §10.7).
///
/// Every refusal code and exit code matches `registries/refusals.toml` and
/// `registries/refusal_families.toml` verbatim.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TapeRefusal {
    /// `FDCARE-REF-230` (`ForecastAmendmentForbidden`, family `STALE`, exit `6`):
    /// attempt to overwrite, mutate, or backdate an append-only tape entry (`INV-TAPE-1`).
    TapeMutationForbidden {
        lane: String,
        vintage: String,
        snapshot: String,
        detail: String,
    },
    /// `FDCARE-REF-234` (`SourceStale`, family `STALE`, exit `6`):
    /// gate-eligible scoring or resolution attempted on a stale lane or non-first snapshot (`G-TAPE`).
    SourceStale {
        lane: String,
        source: String,
        detail: String,
    },
    /// `FDCARE-REF-235` (`DigestMismatch`, family `VERIFY`, exit `8`):
    /// underlying ledger verification or digest mismatch.
    DigestMismatch { detail: String },
    /// `FDCARE-REF-248` (`NonCanonicalScalar`, family `LEDGER`, exit `3`):
    /// malformed `FMT-TAPE-1`/`FMT-RESL-1` bytes, missing `INV-TAPE-1` field, or invalid input.
    InvalidTapeRecord { field: String, detail: String },
    /// Propagated refusal from the underlying append-only ledger layer.
    Ledger(LedgerRefusal),
}

impl TapeRefusal {
    /// Catalogue numeric refusal code matching `registries/refusals.toml`.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::TapeMutationForbidden { .. } => 230,
            Self::SourceStale { .. } => 234,
            Self::DigestMismatch { .. } => 235,
            Self::InvalidTapeRecord { .. } => 248,
            Self::Ledger(inner) => inner.code(),
        }
    }

    /// Canonical refusal name matching `registries/refusals.toml`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::TapeMutationForbidden { .. } => "ForecastAmendmentForbidden",
            Self::SourceStale { .. } => "SourceStale",
            Self::DigestMismatch { .. } => "DigestMismatch",
            Self::InvalidTapeRecord { .. } => "NonCanonicalScalar",
            Self::Ledger(inner) => inner.name(),
        }
    }

    /// CLI exit code matching `registries/refusal_families.toml`.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::TapeMutationForbidden { .. } | Self::SourceStale { .. } => 6,
            Self::DigestMismatch { .. } => 8,
            Self::InvalidTapeRecord { .. } => 3,
            Self::Ledger(inner) => inner.exit_code(),
        }
    }

    /// Actionable fix hint matching `registries/refusals.toml`.
    #[must_use]
    pub fn fix(&self) -> String {
        match self {
            Self::TapeMutationForbidden { .. } => {
                "append a new tape entry rather than rewriting or backdating an existing vintage"
                    .to_string()
            }
            Self::SourceStale { source, .. } => {
                format!(
                    "only gate-eligible scoring or resolution refuses; `fdcare tape status --source {source}`"
                )
            }
            Self::DigestMismatch { .. } => {
                "never repaired in place; fdcare ledger verify --cell tape".to_string()
            }
            Self::InvalidTapeRecord { field, .. } => {
                format!("fix field `{field}` to satisfy FMT-TAPE-1 / INV-TAPE-1")
            }
            Self::Ledger(inner) => inner.fix(),
        }
    }

    /// Convert into an authoritative S0 [`Refusal`] minted from [`RefusalCatalog`].
    pub fn to_refusal(&self, catalog: &RefusalCatalog) -> Result<Refusal, String> {
        let code = RefusalCode::new(self.code())
            .ok_or_else(|| format!("invalid refusal code {}", self.code()))?;
        let locator = match self {
            Self::TapeMutationForbidden {
                lane,
                vintage,
                snapshot,
                ..
            } => Locator::resource("tape-entry", format!("{lane}/{vintage}/{snapshot}")),
            Self::SourceStale { lane, source, .. } => {
                Locator::resource("tape-lane", format!("{lane}:{source}"))
            }
            Self::DigestMismatch { .. } => Locator::resource("cell", "CELL-TAPE"),
            Self::InvalidTapeRecord { field, .. } => Locator::field("tape", "entry", field.clone()),
            Self::Ledger(_) => Locator::resource("cell", "CELL-TAPE"),
        };
        let basis = match self {
            Self::SourceStale { lane, .. } => RefusalBasis::EpistemicRule {
                rule: format!("G-TAPE ({lane})"),
            },
            Self::TapeMutationForbidden { .. } => RefusalBasis::EpistemicRule {
                rule: "INV-TAPE-1".to_string(),
            },
            Self::DigestMismatch { .. } => RefusalBasis::EpistemicRule {
                rule: "FMT-TAPE-1".to_string(),
            },
            Self::InvalidTapeRecord { .. } => RefusalBasis::EpistemicRule {
                rule: "INV-TAPE-1".to_string(),
            },
            Self::Ledger(_) => RefusalBasis::EpistemicRule {
                rule: "INV-LEDGER-1".to_string(),
            },
        };
        catalog
            .raise(code, RaiseContext::new(self.to_string(), locator, basis))
            .map_err(|e| e.to_string())
    }
}

impl From<LedgerRefusal> for TapeRefusal {
    fn from(value: LedgerRefusal) -> Self {
        Self::Ledger(value)
    }
}

impl fmt::Display for TapeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TapeMutationForbidden {
                lane,
                vintage,
                snapshot,
                detail,
            } => write!(
                f,
                "FDCARE-REF-230 TapeMutationForbidden ({lane}/{vintage}/{snapshot}): {detail}"
            ),
            Self::SourceStale {
                lane,
                source,
                detail,
            } => write!(
                f,
                "FDCARE-REF-234 SourceStale (lane={lane}, source={source}): {detail}"
            ),
            Self::DigestMismatch { detail } => {
                write!(f, "FDCARE-REF-235 DigestMismatch: {detail}")
            }
            Self::InvalidTapeRecord { field, detail } => {
                write!(f, "FDCARE-REF-248 NonCanonicalScalar ({field}): {detail}")
            }
            Self::Ledger(inner) => write!(f, "{inner}"),
        }
    }
}

impl Error for TapeRefusal {}

// ============================================================================
// Hand-Written Little-Endian Codec Helpers (ADR-LEDGER-03, zero serde)
// ============================================================================

fn validate_slug_str(s: &str, field: &'static str, max_len: usize) -> Result<(), TapeRefusal> {
    if s.trim().is_empty() {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "cannot be empty or whitespace-only".to_string(),
        });
    }
    if s.len() > max_len {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: format!("length {} exceeds max {max_len}", s.len()),
        });
    }
    if s.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "cannot contain ASCII control characters".to_string(),
        });
    }
    Ok(())
}

pub(crate) fn encode_str_le(s: &str, out: &mut Vec<u8>) -> Result<(), TapeRefusal> {
    let len = u32::try_from(s.len()).map_err(|_| TapeRefusal::InvalidTapeRecord {
        field: "string".to_string(),
        detail: "string length exceeds u32::MAX".to_string(),
    })?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

pub(crate) fn decode_u8_le<'a>(
    input: &'a [u8],
    field: &'static str,
) -> Result<(u8, &'a [u8]), TapeRefusal> {
    let (&first, rest) = input
        .split_first()
        .ok_or_else(|| TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "unexpected EOF reading u8".to_string(),
        })?;
    Ok((first, rest))
}

pub(crate) fn decode_u16_le<'a>(
    input: &'a [u8],
    field: &'static str,
) -> Result<(u16, &'a [u8]), TapeRefusal> {
    if input.len() < 2 {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "unexpected EOF reading u16".to_string(),
        });
    }
    Ok((u16::from_le_bytes([input[0], input[1]]), &input[2..]))
}

pub(crate) fn decode_u32_le<'a>(
    input: &'a [u8],
    field: &'static str,
) -> Result<(u32, &'a [u8]), TapeRefusal> {
    if input.len() < 4 {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "unexpected EOF reading u32".to_string(),
        });
    }
    Ok((
        u32::from_le_bytes([input[0], input[1], input[2], input[3]]),
        &input[4..],
    ))
}

pub(crate) fn decode_i64_le<'a>(
    input: &'a [u8],
    field: &'static str,
) -> Result<(i64, &'a [u8]), TapeRefusal> {
    if input.len() < 8 {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "unexpected EOF reading i64".to_string(),
        });
    }
    Ok((
        i64::from_le_bytes([
            input[0], input[1], input[2], input[3], input[4], input[5], input[6], input[7],
        ]),
        &input[8..],
    ))
}

pub(crate) fn decode_digest32_le<'a>(
    input: &'a [u8],
    field: &'static str,
) -> Result<(Digest32, &'a [u8]), TapeRefusal> {
    if input.len() < 32 {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "unexpected EOF reading Digest32".to_string(),
        });
    }
    let mut buf = [0u8; 32];
    buf.copy_from_slice(&input[..32]);
    Ok((Digest32::from_bytes(buf), &input[32..]))
}

pub(crate) fn decode_str_le<'a>(
    input: &'a [u8],
    field: &'static str,
    max_len: usize,
) -> Result<(String, &'a [u8]), TapeRefusal> {
    let (len_u32, rest) = decode_u32_le(input, field)?;
    let len = len_u32 as usize;
    if len > max_len {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: format!("string length {len} exceeds max {max_len}"),
        });
    }
    if rest.len() < len {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "unexpected EOF reading string payload".to_string(),
        });
    }
    let s = std::str::from_utf8(&rest[..len]).map_err(|_| TapeRefusal::InvalidTapeRecord {
        field: field.to_string(),
        detail: "invalid UTF-8 in canonical string".to_string(),
    })?;
    validate_slug_str(s, field, max_len)?;
    Ok((s.to_string(), &rest[len..]))
}

fn ensure_nonzero_digest(digest: Digest32, field: &'static str) -> Result<(), TapeRefusal> {
    if *digest.as_bytes() == [0u8; 32] {
        return Err(TapeRefusal::InvalidTapeRecord {
            field: field.to_string(),
            detail: "digest must be non-zero (INV-TAPE-1)".to_string(),
        });
    }
    Ok(())
}

// ============================================================================
// §10.6 Tape Identifiers
// ============================================================================

macro_rules! define_tape_slug_id {
    ($(#[$meta:meta])* $name:ident, $field:literal) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct $name(String);

        impl $name {
            /// Construct a validated identifier.
            pub fn parse(raw: impl Into<String>) -> Result<Self, TapeRefusal> {
                let s = raw.into();
                validate_slug_str(&s, $field, 256)?;
                Ok(Self(s))
            }

            /// Borrow the underlying canonical identifier string.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Encode canonical length-prefixed UTF-8 bytes.
            pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), TapeRefusal> {
                encode_str_le(&self.0, out)
            }

            /// Decode canonical length-prefixed UTF-8 bytes.
            pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), TapeRefusal> {
                let (s, rest) = decode_str_le(input, $field, 256)?;
                Ok((Self(s), rest))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_tape_slug_id!(
    /// Scoring lane identifier (plan §10.4, §10.6).
    LaneId,
    "lane_id"
);
define_tape_slug_id!(
    /// External snapshot identifier pinned by `SourceManifest` (`FMT-VINTAGE-1`, §10.6).
    SnapshotId,
    "snapshot_id"
);
define_tape_slug_id!(
    /// Forecast question identifier (§10.6).
    QuestionId,
    "question_id"
);
define_tape_slug_id!(
    /// Resolver module identifier (§10.6).
    ResolverId,
    "resolver_id"
);

/// Content-addressed BLAKE3 identifier of one canonical `FMT-TAPE-1` [`TapeEntry`] (§10.6).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TapeEntryId(Digest32);

impl TapeEntryId {
    /// Wrap a raw BLAKE3 digest.
    #[must_use]
    pub const fn from_digest(digest: Digest32) -> Self {
        Self(digest)
    }

    /// Borrow the underlying BLAKE3 digest.
    #[must_use]
    pub const fn as_digest(&self) -> Digest32 {
        self.0
    }

    /// Encode canonical 32-byte digest.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.0.encode_canonical(out);
    }

    /// Decode canonical 32-byte digest.
    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), TapeRefusal> {
        let (d, rest) = decode_digest32_le(input, "tape_entry_id")?;
        ensure_nonzero_digest(d, "tape_entry_id")?;
        Ok((Self(d), rest))
    }
}

impl fmt::Display for TapeEntryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tape:{}", self.0.to_hex())
    }
}

// ============================================================================
// §10.4 Seven Public & Filing Lanes (`GATE-TAPE-01 (a), (d)`)
// ============================================================================

/// All seven public/filing lanes specified in plan §10.4.
///
/// Every lane must appear on the vintage tape with a week-1 snapshot entry carrying all
/// `INV-TAPE-1` fields (`GATE-TAPE-01 (a)`). StatCan (`13-10-0768`) pauses and renders
/// `LaneState::Stale` (`GATE-TAPE-01 (d)`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Section10Lane {
    /// 1. CDC WONDER Provisional county × month, **residence** (`1.02`, never summed with occurrence).
    WonderProvisionalResidence,
    /// 2. CDC WONDER Provisional county × month, **occurrence** (`1.02`, never summed with residence).
    WonderProvisionalOccurrence,
    /// 3. StatCan `13-10-0768` province/territory × week (monthly batch; `Stale` while paused).
    StatCan13100768,
    /// 4. SCI & Carriage EX-99.1 quarterly KPI vectors (first-published filing).
    IssuerKpiSciCarriage,
    /// 5. BLS CPI `SEGD02` funeral expenses (monthly; Oct 2025 `MissingShutdown`).
    CpiSegd02,
    /// 6. Texas TFSC crematory annual counts.
    TxCrematoryAnnual,
    /// 7. CDC WONDER Final county × year (`1.01`; restated outcomes / L3 corrections).
    WonderFinalAnnual,
}

impl Section10Lane {
    /// Complete ordered list of all seven §10.4 lanes.
    pub const ALL: [Self; 7] = [
        Self::WonderProvisionalResidence,
        Self::WonderProvisionalOccurrence,
        Self::StatCan13100768,
        Self::IssuerKpiSciCarriage,
        Self::CpiSegd02,
        Self::TxCrematoryAnnual,
        Self::WonderFinalAnnual,
    ];

    /// Canonical lane slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::WonderProvisionalResidence => "wonder-provisional-residence",
            Self::WonderProvisionalOccurrence => "wonder-provisional-occurrence",
            Self::StatCan13100768 => "statcan-13-10-0768",
            Self::IssuerKpiSciCarriage => "issuer-kpi-sci-carriage",
            Self::CpiSegd02 => "cpi-segd02",
            Self::TxCrematoryAnnual => "tx-crematory-annual",
            Self::WonderFinalAnnual => "wonder-final-annual",
        }
    }

    /// Parse a canonical lane slug into its §10.4 enum variant.
    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lane| lane.slug() == slug)
    }

    /// Typed [`LaneId`] for this §10.4 lane.
    #[must_use]
    pub fn lane_id(self) -> LaneId {
        LaneId(self.slug().to_string())
    }

    /// Authoritative source catalog slug (§10.4, §32).
    #[must_use]
    pub const fn source_slug(self) -> &'static str {
        match self {
            Self::WonderProvisionalResidence | Self::WonderProvisionalOccurrence => {
                "cdc-wonder-1.02"
            }
            Self::StatCan13100768 => "statcan-13-10-0768",
            Self::IssuerKpiSciCarriage => "sec-edgar-ex99-1",
            Self::CpiSegd02 => "bls-cpi-segd02",
            Self::TxCrematoryAnnual => "tx-tfsc-crematory-annual",
            Self::WonderFinalAnnual => "cdc-wonder-1.01",
        }
    }

    /// Typed [`SourceId`] for this §10.4 lane.
    #[must_use]
    pub fn source_id(self) -> SourceId {
        SourceId::mint(self.source_slug()).expect("static §10.4 source slug is valid")
    }

    /// Default §10.4 [`OutcomeVintageRule`] governing first-capture resolution.
    #[must_use]
    pub fn default_outcome_rule(self) -> OutcomeVintageRule {
        match self {
            Self::WonderProvisionalResidence | Self::WonderProvisionalOccurrence => {
                OutcomeVintageRule::ProvisionalFixedLagWeeks { weeks: 12 }
            }
            Self::StatCan13100768 | Self::CpiSegd02 => OutcomeVintageRule::ReleaseBatch {
                source: self.source_id(),
            },
            Self::IssuerKpiSciCarriage => OutcomeVintageRule::FirstPublishedFiling {
                comparable_base_year: 2025,
            },
            Self::TxCrematoryAnnual | Self::WonderFinalAnnual => {
                OutcomeVintageRule::AnnualFinalRelease
            }
        }
    }

    /// Default staleness threshold (`Staleness { max_age }`) for this lane.
    #[must_use]
    pub fn default_max_age(self) -> Duration {
        let days = match self {
            Self::WonderProvisionalResidence | Self::WonderProvisionalOccurrence => 45,
            Self::StatCan13100768 => 45,
            Self::CpiSegd02 => 45,
            Self::IssuerKpiSciCarriage => 110,
            Self::TxCrematoryAnnual | Self::WonderFinalAnnual => 400,
        };
        Duration::from_days(days).expect("static lane max_age days fit in i64")
    }

    /// Whether population denominators enter this lane (requiring `population_vintage` under `INV-TAPE-1`).
    #[must_use]
    pub const fn requires_population_vintage(self) -> bool {
        matches!(
            self,
            Self::WonderProvisionalResidence
                | Self::WonderProvisionalOccurrence
                | Self::StatCan13100768
                | Self::WonderFinalAnnual
        )
    }

    /// Default canonical upstream endpoint URL recorded in the manifest / tape.
    #[must_use]
    pub const fn default_endpoint_url(self) -> &'static str {
        match self {
            Self::WonderProvisionalResidence => {
                "https://wonder.cdc.gov/mcd-icd10-provisional.html#residence"
            }
            Self::WonderProvisionalOccurrence => {
                "https://wonder.cdc.gov/mcd-icd10-provisional.html#occurrence"
            }
            Self::StatCan13100768 => {
                "https://www150.statcan.gc.ca/t1/tbl1/en/tv.action?pid=1310076801"
            }
            Self::IssuerKpiSciCarriage => "https://www.sec.gov/edgar/ex99-1/sci-carriage",
            Self::CpiSegd02 => "https://api.bls.gov/publicAPI/v2/timeseries/data/CUUR0000SEGD02",
            Self::TxCrematoryAnnual => "https://tfsc.texas.gov/reports/crematory-annual",
            Self::WonderFinalAnnual => "https://wonder.cdc.gov/mcd-icd10-expanded.html",
        }
    }
}

// ============================================================================
// §10.6 OutcomeVintageRule, LaneState, SourceManifestRef, TapeEntry, Resolution
// ============================================================================

/// Rule determining which snapshot of a source resolves a forecast (`G-TAPE`, plan §10.6).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum OutcomeVintageRule {
    /// First provisional release at a fixed lag of `weeks` after period end.
    ProvisionalFixedLagWeeks { weeks: u16 },
    /// Specific monthly/periodic release batch from `source`.
    ReleaseBatch { source: SourceId },
    /// First published quarterly/annual issuer filing (`comparable_base_year` for restatements).
    FirstPublishedFiling { comparable_base_year: i16 },
    /// Annual final release (restated L3 outcomes recorded separately as `Restated(n)`).
    AnnualFinalRelease,
}

impl OutcomeVintageRule {
    /// Encode to canonical little-endian bytes.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), TapeRefusal> {
        match self {
            Self::ProvisionalFixedLagWeeks { weeks } => {
                out.push(0);
                out.extend_from_slice(&weeks.to_le_bytes());
            }
            Self::ReleaseBatch { source } => {
                out.push(1);
                encode_str_le(source.as_str(), out)?;
            }
            Self::FirstPublishedFiling {
                comparable_base_year,
            } => {
                out.push(2);
                out.extend_from_slice(&comparable_base_year.to_le_bytes());
            }
            Self::AnnualFinalRelease => {
                out.push(3);
            }
        }
        Ok(())
    }

    /// Decode from canonical little-endian bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), TapeRefusal> {
        let (tag, rest) = decode_u8_le(input, "outcome_vintage_rule.tag")?;
        match tag {
            0 => {
                let (weeks, rest) = decode_u16_le(rest, "outcome_vintage_rule.weeks")?;
                Ok((Self::ProvisionalFixedLagWeeks { weeks }, rest))
            }
            1 => {
                let (src, rest) = decode_str_le(rest, "outcome_vintage_rule.source", 256)?;
                let source = SourceId::mint(&src).map_err(|e| TapeRefusal::InvalidTapeRecord {
                    field: "outcome_vintage_rule.source".to_string(),
                    detail: e.to_string(),
                })?;
                Ok((Self::ReleaseBatch { source }, rest))
            }
            2 => {
                let (raw_year, rest) =
                    decode_u16_le(rest, "outcome_vintage_rule.comparable_base_year")?;
                Ok((
                    Self::FirstPublishedFiling {
                        comparable_base_year: i16::from_le_bytes(raw_year.to_le_bytes()),
                    },
                    rest,
                ))
            }
            3 => Ok((Self::AnnualFinalRelease, rest)),
            other => Err(TapeRefusal::InvalidTapeRecord {
                field: "outcome_vintage_rule.tag".to_string(),
                detail: format!("unknown OutcomeVintageRule tag {other}"),
            }),
        }
    }
}

/// Freshness / endpoint state of a tape lane (plan §10.6, `GATE-TAPE-01 (d)`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LaneState {
    /// Lane has a fresh capture within `StalenessMonitor::max_age`.
    Live,
    /// Lane exceeded `max_age` at `since` (reads return `Stale` exit `4`; gate scoring refuses `234`).
    Stale { since: DcInstant },
    /// Upstream endpoint relocated to `to` (recorded by appending a new [`TapeEntry`], never rewriting).
    Moved { to: String },
}

impl LaneState {
    /// Return `true` iff this state is [`LaneState::Stale`].
    #[must_use]
    pub const fn is_stale(&self) -> bool {
        matches!(self, Self::Stale { .. })
    }

    /// Human-readable short status label (`"Live"`, `"Stale"`, `"Moved"`).
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Live => "Live",
            Self::Stale { .. } => "Stale",
            Self::Moved { .. } => "Moved",
        }
    }

    /// Encode to canonical little-endian bytes.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), TapeRefusal> {
        match self {
            Self::Live => out.push(0),
            Self::Stale { since } => {
                out.push(1);
                out.extend_from_slice(&since.as_micros().to_le_bytes());
            }
            Self::Moved { to } => {
                validate_slug_str(to, "lane_state.moved.to", MAX_TAPE_STR_LEN)?;
                out.push(2);
                encode_str_le(to, out)?;
            }
        }
        Ok(())
    }

    /// Decode from canonical little-endian bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), TapeRefusal> {
        let (tag, rest) = decode_u8_le(input, "lane_state.tag")?;
        match tag {
            0 => Ok((Self::Live, rest)),
            1 => {
                let (since_us, rest) = decode_i64_le(rest, "lane_state.stale.since")?;
                Ok((
                    Self::Stale {
                        since: DcInstant::from_micros(since_us),
                    },
                    rest,
                ))
            }
            2 => {
                let (to, rest) = decode_str_le(rest, "lane_state.moved.to", MAX_TAPE_STR_LEN)?;
                Ok((Self::Moved { to }, rest))
            }
            other => Err(TapeRefusal::InvalidTapeRecord {
                field: "lane_state.tag".to_string(),
                detail: format!("unknown LaneState tag {other}"),
            }),
        }
    }
}

/// Reference to a single `SourceManifest` (`FMT-VINTAGE-1`) by canonical digest.
///
/// Per `INV-TAPE-1` / `GATE-TAPE-01 (a)`, `TapeEntry` references `SourceManifest` strictly
/// by `manifest_digest` so no second snapshot record exists.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceManifestRef {
    pub source: SourceId,
    pub vintage: VintageRef,
    pub snapshot: SnapshotId,
    pub captured: DcInstant,
    pub content_digest: Digest32,
    pub terms_digest: Digest32,
    pub endpoint_url: String,
}

impl SourceManifestRef {
    /// Compute the deterministic `FMT-VINTAGE-1` manifest digest referenced by [`TapeEntry`].
    pub fn manifest_digest(&self) -> Result<Digest32, TapeRefusal> {
        validate_slug_str(
            &self.endpoint_url,
            "manifest.endpoint_url",
            MAX_TAPE_STR_LEN,
        )?;
        ensure_nonzero_digest(self.content_digest, "manifest.content_digest")?;
        ensure_nonzero_digest(self.terms_digest, "manifest.terms_digest")?;

        let mut h = Blake3::new();
        h.update(SOURCE_MANIFEST_REF_DOMAIN);
        h.update(&(self.source.as_str().len() as u32).to_le_bytes());
        h.update(self.source.as_str().as_bytes());
        h.update(&(self.vintage.as_str().len() as u32).to_le_bytes());
        h.update(self.vintage.as_str().as_bytes());
        h.update(&(self.snapshot.as_str().len() as u32).to_le_bytes());
        h.update(self.snapshot.as_str().as_bytes());
        h.update(&self.captured.as_micros().to_le_bytes());
        h.update(self.content_digest.as_bytes());
        h.update(self.terms_digest.as_bytes());
        h.update(&(self.endpoint_url.len() as u32).to_le_bytes());
        h.update(self.endpoint_url.as_bytes());
        Ok(Digest32::from_bytes(h.finalize().0))
    }
}

/// Append-only vintage tape entry (`FMT-TAPE-1`, plan §10.6, `INV-TAPE-1`).
///
/// Carries pull time (`captured`), data `vintage`, optional `population_vintage` (required
/// on demographic lanes), `content_digest`, `terms_digest`, and `manifest_digest` referencing
/// the single `SourceManifest` (`FMT-VINTAGE-1`) by digest.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TapeEntry {
    pub source: SourceId,
    pub lane: LaneId,
    pub vintage: VintageRef,
    pub population_vintage: Option<VintageRef>,
    pub snapshot: SnapshotId,
    /// BLAKE3 digest referencing the single `SourceManifest` (`FMT-VINTAGE-1`); no second snapshot record.
    pub manifest_digest: Digest32,
    /// BLAKE3 digest of fetched payload content.
    pub content_digest: Digest32,
    /// BLAKE3 digest of source license/terms pinned at capture time (`INV-TAPE-1`).
    pub terms_digest: Digest32,
    /// Exact pull timestamp (`captured`).
    pub captured: DcInstant,
    /// Lower bound on public availability of this release (`release_available_lo <= captured` or declared release).
    pub release_available_lo: DcInstant,
    /// Upstream source endpoint URL recorded at pull time.
    pub endpoint_url: String,
    /// Recorded lane state (`Live`, `Stale { since }`, or `Moved { to }`).
    pub lane_state: LaneState,
}

impl TapeEntry {
    /// Validate all `INV-TAPE-1` fields on this [`TapeEntry`].
    pub fn validate(&self) -> Result<(), TapeRefusal> {
        validate_slug_str(self.source.as_str(), "tape_entry.source", 256)?;
        validate_slug_str(self.lane.as_str(), "tape_entry.lane", 256)?;
        validate_slug_str(self.vintage.as_str(), "tape_entry.vintage", 256)?;
        validate_slug_str(self.snapshot.as_str(), "tape_entry.snapshot", 256)?;
        validate_slug_str(
            &self.endpoint_url,
            "tape_entry.endpoint_url",
            MAX_TAPE_STR_LEN,
        )?;
        ensure_nonzero_digest(self.manifest_digest, "tape_entry.manifest_digest")?;
        ensure_nonzero_digest(self.content_digest, "tape_entry.content_digest")?;
        ensure_nonzero_digest(self.terms_digest, "tape_entry.terms_digest")?;

        if let Some(known_lane) = Section10Lane::from_slug(self.lane.as_str())
            && known_lane.requires_population_vintage()
            && self.population_vintage.is_none()
        {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "tape_entry.population_vintage".to_string(),
                detail: format!(
                    "demographic lane `{}` requires population_vintage (INV-TAPE-1)",
                    known_lane.slug()
                ),
            });
        }
        if let Some(pop) = &self.population_vintage {
            validate_slug_str(pop.as_str(), "tape_entry.population_vintage", 256)?;
        }
        if let LaneState::Moved { to } = &self.lane_state {
            validate_slug_str(to, "tape_entry.lane_state.moved.to", MAX_TAPE_STR_LEN)?;
        }
        Ok(())
    }

    /// Encode to canonical `FMT-TAPE-1` little-endian bytes (`b"FDTP" || v1 || ...`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, TapeRefusal> {
        self.validate()?;
        let mut out = Vec::with_capacity(256);
        out.extend_from_slice(&FMT_TAPE_MAGIC);
        out.extend_from_slice(&FMT_TAPE_VERSION.to_le_bytes());
        encode_str_le(self.source.as_str(), &mut out)?;
        self.lane.encode_canonical(&mut out)?;
        encode_str_le(self.vintage.as_str(), &mut out)?;
        match &self.population_vintage {
            Some(pop) => {
                out.push(1);
                encode_str_le(pop.as_str(), &mut out)?;
            }
            None => out.push(0),
        }
        self.snapshot.encode_canonical(&mut out)?;
        self.manifest_digest.encode_canonical(&mut out);
        self.content_digest.encode_canonical(&mut out);
        self.terms_digest.encode_canonical(&mut out);
        out.extend_from_slice(&self.captured.as_micros().to_le_bytes());
        out.extend_from_slice(&self.release_available_lo.as_micros().to_le_bytes());
        encode_str_le(&self.endpoint_url, &mut out)?;
        self.lane_state.encode_canonical(&mut out)?;
        Ok(out)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_bytes_for_compat_test(&self) -> Result<Vec<u8>, TapeRefusal> {
        let mut bytes = self.to_canonical_bytes()?;
        bytes[4..6].copy_from_slice(&FMT_TAPE_VERSION_PREV.to_le_bytes());
        Ok(bytes)
    }

    /// Decode from canonical `FMT-TAPE-1` little-endian bytes (accepting `N = 1` and `N - 1 = 0`),
    /// rejecting malformed or trailing bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, TapeRefusal> {
        if input.len() < 6 || input[0..4] != FMT_TAPE_MAGIC {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "fmt_tape_magic".to_string(),
                detail: "invalid FMT-TAPE-1 magic (expected FDTP)".to_string(),
            });
        }
        let (ver, rest) = decode_u16_le(&input[4..], "fmt_tape_version")?;
        if ver != FMT_TAPE_VERSION && ver != FMT_TAPE_VERSION_PREV {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "fmt_tape_version".to_string(),
                detail: format!(
                    "unsupported FMT-TAPE-1 version {ver} (supported: {FMT_TAPE_VERSION_PREV}..={FMT_TAPE_VERSION})"
                ),
            });
        }
        let (src_s, rest) = decode_str_le(rest, "tape_entry.source", 256)?;
        let source = SourceId::mint(&src_s).map_err(|e| TapeRefusal::InvalidTapeRecord {
            field: "tape_entry.source".to_string(),
            detail: e.to_string(),
        })?;
        let (lane, rest) = LaneId::decode_canonical(rest)?;
        let (vint_s, rest) = decode_str_le(rest, "tape_entry.vintage", 256)?;
        let vintage = VintageRef::mint(&vint_s).map_err(|e| TapeRefusal::InvalidTapeRecord {
            field: "tape_entry.vintage".to_string(),
            detail: e.to_string(),
        })?;
        let (has_pop, rest) = decode_u8_le(rest, "tape_entry.has_population_vintage")?;
        let (population_vintage, rest) = match has_pop {
            0 => (None, rest),
            1 => {
                let (pop_s, next) = decode_str_le(rest, "tape_entry.population_vintage", 256)?;
                let pop = VintageRef::mint(&pop_s).map_err(|e| TapeRefusal::InvalidTapeRecord {
                    field: "tape_entry.population_vintage".to_string(),
                    detail: e.to_string(),
                })?;
                (Some(pop), next)
            }
            other => {
                return Err(TapeRefusal::InvalidTapeRecord {
                    field: "tape_entry.has_population_vintage".to_string(),
                    detail: format!("invalid optional tag {other}"),
                });
            }
        };
        let (snapshot, rest) = SnapshotId::decode_canonical(rest)?;
        let (manifest_digest, rest) = decode_digest32_le(rest, "tape_entry.manifest_digest")?;
        let (content_digest, rest) = decode_digest32_le(rest, "tape_entry.content_digest")?;
        let (terms_digest, rest) = decode_digest32_le(rest, "tape_entry.terms_digest")?;
        let (captured_us, rest) = decode_i64_le(rest, "tape_entry.captured")?;
        let (avail_us, rest) = decode_i64_le(rest, "tape_entry.release_available_lo")?;
        let (endpoint_url, rest) =
            decode_str_le(rest, "tape_entry.endpoint_url", MAX_TAPE_STR_LEN)?;
        let (lane_state, rest) = LaneState::decode_canonical(rest)?;
        if !rest.is_empty() {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "tape_entry.trailing".to_string(),
                detail: format!("{} unexpected trailing byte(s) in FMT-TAPE-1", rest.len()),
            });
        }
        let entry = Self {
            source,
            lane,
            vintage,
            population_vintage,
            snapshot,
            manifest_digest,
            content_digest,
            terms_digest,
            captured: DcInstant::from_micros(captured_us),
            release_available_lo: DcInstant::from_micros(avail_us),
            endpoint_url,
            lane_state,
        };
        entry.validate()?;
        Ok(entry)
    }

    /// Compute the canonical content-addressed [`TapeEntryId`] (BLAKE3 over `FMT-TAPE-1` bytes).
    pub fn entry_id(&self) -> Result<TapeEntryId, TapeRefusal> {
        let bytes = self.to_canonical_bytes()?;
        let mut h = Blake3::new();
        h.update(TAPE_ENTRY_ID_DOMAIN);
        h.update(&bytes);
        Ok(TapeEntryId::from_digest(Digest32::from_bytes(
            h.finalize().0,
        )))
    }
}

/// Reason a forecast slot resolved as void (unscored, denominator preserved per `ADR-FCST-10`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum VoidReason {
    /// Cell suppressed for privacy (e.g., CDC WONDER `< 10` deaths; `ADR-FCST-10`).
    Suppressed,
    /// Release withdrawn by publisher before resolution.
    Withdrawn,
    /// Upstream source permanently retired or unavailable (e.g., shutdown missing release).
    SourceGone,
}

impl VoidReason {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Suppressed => 0,
            Self::Withdrawn => 1,
            Self::SourceGone => 2,
        }
    }

    pub fn from_tag(tag: u8) -> Result<Self, TapeRefusal> {
        match tag {
            0 => Ok(Self::Suppressed),
            1 => Ok(Self::Withdrawn),
            2 => Ok(Self::SourceGone),
            other => Err(TapeRefusal::InvalidTapeRecord {
                field: "void_reason".to_string(),
                detail: format!("unknown VoidReason tag {other}"),
            }),
        }
    }
}

/// Resolution lifecycle kind (plan §10.6).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ResolutionKind {
    /// First-capture resolution from the vintage rule's initial snapshot (scores the forecast).
    First,
    /// Subsequent restated outcome (`n >= 1`); appended separately and never overwrites `First`.
    Restated(u32),
    /// Void slot (unscored; fixed cluster/epoch denominator stays intact per `ADR-FCST-10`).
    Void(VoidReason),
}

impl ResolutionKind {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), TapeRefusal> {
        match *self {
            Self::First => out.push(0),
            Self::Restated(n) => {
                if n == 0 {
                    return Err(TapeRefusal::InvalidTapeRecord {
                        field: "resolution_kind.restated".to_string(),
                        detail: "Restated revision index must be >= 1".to_string(),
                    });
                }
                out.push(1);
                out.extend_from_slice(&n.to_le_bytes());
            }
            Self::Void(reason) => {
                out.push(2);
                out.push(reason.tag());
            }
        }
        Ok(())
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), TapeRefusal> {
        let (tag, rest) = decode_u8_le(input, "resolution_kind.tag")?;
        match tag {
            0 => Ok((Self::First, rest)),
            1 => {
                let (n, rest) = decode_u32_le(rest, "resolution_kind.restated")?;
                if n == 0 {
                    return Err(TapeRefusal::InvalidTapeRecord {
                        field: "resolution_kind.restated".to_string(),
                        detail: "Restated revision index must be >= 1".to_string(),
                    });
                }
                Ok((Self::Restated(n), rest))
            }
            2 => {
                let (r_tag, rest) = decode_u8_le(rest, "resolution_kind.void_reason")?;
                let reason = VoidReason::from_tag(r_tag)?;
                Ok((Self::Void(reason), rest))
            }
            other => Err(TapeRefusal::InvalidTapeRecord {
                field: "resolution_kind.tag".to_string(),
                detail: format!("unknown ResolutionKind tag {other}"),
            }),
        }
    }
}

/// Tape-backed resolution record (`FMT-RESL-1`, plan §10.6).
///
/// Agents NEVER supply an outcome directly; outcomes enter strictly via a committed
/// [`TapeEntryId`] referencing the first-capture snapshot for `ResolutionKind::First`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Resolution {
    pub question: QuestionId,
    pub entry: TapeEntryId,
    pub outcome: ClaimId,
    pub kind: ResolutionKind,
    pub recorded_at: DcInstant,
}

impl Resolution {
    /// Encode to canonical `FMT-RESL-1` little-endian bytes (`b"FDLR" || v1 || ...`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, TapeRefusal> {
        ensure_nonzero_digest(self.entry.as_digest(), "resolution.entry")?;
        ensure_nonzero_digest(self.outcome.as_digest(), "resolution.outcome")?;
        let mut out = Vec::with_capacity(128);
        out.extend_from_slice(&FMT_RESL_MAGIC);
        out.extend_from_slice(&FMT_RESL_VERSION.to_le_bytes());
        self.question.encode_canonical(&mut out)?;
        self.entry.encode_canonical(&mut out);
        self.outcome.encode_canonical(&mut out);
        self.kind.encode_canonical(&mut out)?;
        out.extend_from_slice(&self.recorded_at.as_micros().to_le_bytes());
        Ok(out)
    }

    /// Decode from canonical `FMT-RESL-1` little-endian bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, TapeRefusal> {
        if input.len() < 6 || input[0..4] != FMT_RESL_MAGIC {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "fmt_resl_magic".to_string(),
                detail: "invalid FMT-RESL-1 magic (expected FDLR)".to_string(),
            });
        }
        let (ver, rest) = decode_u16_le(&input[4..], "fmt_resl_version")?;
        if ver != FMT_RESL_VERSION && ver != FMT_RESL_VERSION_PREV {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "fmt_resl_version".to_string(),
                detail: format!(
                    "unsupported FMT-RESL-1 version {ver} (supported: {FMT_RESL_VERSION_PREV}..={FMT_RESL_VERSION})"
                ),
            });
        }
        let (question, rest) = QuestionId::decode_canonical(rest)?;
        let (entry, rest) = TapeEntryId::decode_canonical(rest)?;
        let (outcome_digest, rest) = decode_digest32_le(rest, "resolution.outcome")?;
        ensure_nonzero_digest(outcome_digest, "resolution.outcome")?;
        let outcome = ClaimId::from_digest(outcome_digest);
        let (kind, rest) = ResolutionKind::decode_canonical(rest)?;
        let (recorded_us, rest) = decode_i64_le(rest, "resolution.recorded_at")?;
        if !rest.is_empty() {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "resolution.trailing".to_string(),
                detail: format!("{} unexpected trailing byte(s) in FMT-RESL-1", rest.len()),
            });
        }
        Ok(Self {
            question,
            entry,
            outcome,
            kind,
            recorded_at: DcInstant::from_micros(recorded_us),
        })
    }

    /// Canonical BLAKE3 digest of this resolution record.
    pub fn digest(&self) -> Result<Digest32, TapeRefusal> {
        let bytes = self.to_canonical_bytes()?;
        let mut h = Blake3::new();
        h.update(RESOLUTION_ID_DOMAIN);
        h.update(&bytes);
        Ok(Digest32::from_bytes(h.finalize().0))
    }
}

// ============================================================================
// Staleness Monitor (`Monitor::Staleness { max_age }`, GATE-TAPE-01 (d))
// ============================================================================

/// Active M0 staleness monitor (`Monitor::Staleness { max_age }`, plan §10.6, `GATE-TAPE-01 (d)`).
///
/// Transitions a lane from `Live` to `Stale { since }` once `now >= last_captured + max_age`
/// and transitions back to `Live` upon a fresh capture within `max_age`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct StalenessMonitor {
    pub max_age: Duration,
}

impl StalenessMonitor {
    /// Construct a validated staleness monitor requiring `max_age > 0`.
    pub fn new(max_age: Duration) -> Result<Self, TapeRefusal> {
        if max_age.as_micros() <= 0 {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "staleness.max_age".to_string(),
                detail: format!("max_age must be > 0, got {}us", max_age.as_micros()),
            });
        }
        Ok(Self { max_age })
    }

    /// Evaluate lane freshness at `now` given the latest capture timestamp `last_captured`
    /// and any explicit recorded state (e.g., `Moved` or paused `Stale`).
    #[must_use]
    pub fn evaluate(
        &self,
        last_captured: DcInstant,
        recorded_state: &LaneState,
        now: DcInstant,
    ) -> LaneState {
        self.evaluate_with_boundary(last_captured, recorded_state, now, false)
    }

    /// Apply the registered lane's exact freshness boundary. BD-039 allows
    /// StatCan through day 45 and marks it stale strictly afterward. Custom
    /// tighter monitors, including historical 35-day captures, retain their
    /// original inclusive expiry boundary.
    #[must_use]
    pub fn evaluate_for_lane(
        &self,
        lane: &LaneId,
        last_captured: DcInstant,
        recorded_state: &LaneState,
        now: DcInstant,
    ) -> LaneState {
        let strictly_after = lane.as_str() == Section10Lane::StatCan13100768.slug()
            && self.max_age == Section10Lane::StatCan13100768.default_max_age();
        self.evaluate_with_boundary(last_captured, recorded_state, now, strictly_after)
    }

    fn evaluate_with_boundary(
        &self,
        last_captured: DcInstant,
        recorded_state: &LaneState,
        now: DcInstant,
        strictly_after: bool,
    ) -> LaneState {
        // Explicit stale marker on the latest entry remains Stale until a fresher Live capture lands.
        if let LaneState::Stale { since } = recorded_state {
            return LaneState::Stale { since: *since };
        }
        let stale_at = last_captured
            .checked_add_micros(self.max_age.as_micros())
            .unwrap_or(DcInstant::from_micros(i64::MAX));
        if now > stale_at || (!strictly_after && now == stale_at) {
            LaneState::Stale {
                since: if strictly_after {
                    stale_at.checked_add_micros(1).unwrap_or(stale_at)
                } else {
                    stale_at
                },
            }
        } else {
            recorded_state.clone()
        }
    }
}

/// Read-only status view returned by `tape status` (`ADR-GUARD-03`, `GATE-TAPE-01 (d)`).
///
/// Plain reads on a stale lane NEVER refuse; they return `state = LaneState::Stale { since }`
/// and `read_exit_code = 4`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LaneStatusView {
    pub lane: LaneId,
    pub source: Option<SourceId>,
    pub state: LaneState,
    pub latest_entry: Option<TapeEntryId>,
    pub latest_captured: Option<DcInstant>,
    pub entry_count: usize,
    /// CLI outcome code for plain reads (`0` when fresh/moved, `4` when `Stale`).
    pub read_exit_code: u8,
}

// ============================================================================
// Committed Wrappers & Week-1 Snapshot Manifest (`GATE-TAPE-01 (a)`)
// ============================================================================

/// A [`TapeEntry`] committed durably to `CELL-TAPE`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommittedTapeEntry {
    pub entry_id: TapeEntryId,
    pub seq: u64,
    pub record_digest: Digest32,
    pub body_digest: Digest32,
    pub entry: TapeEntry,
}

/// A [`Resolution`] committed durably to `CELL-TAPE`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommittedResolution {
    pub resolution_digest: Digest32,
    pub seq: u64,
    pub record_digest: Digest32,
    pub resolution: Resolution,
}

/// Verified week-1 snapshot manifest covering all 7 §10.4 lanes (`GATE-TAPE-01 (a), (d)`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Week1SnapshotManifest {
    pub lane_entries: BTreeMap<LaneId, TapeEntryId>,
    pub source_manifest_digests: BTreeMap<LaneId, Digest32>,
    pub lane_states: BTreeMap<LaneId, LaneState>,
    pub manifest_digest: Digest32,
}

// ============================================================================
// Append-Only TapeRegistry backed by `CELL-TAPE` (`LedgerWriter` + `Store`)
// ============================================================================

/// Append-only vintage tape and resolution registry persisted strictly via `CELL-TAPE`.
#[derive(Clone, Debug)]
pub struct TapeRegistry {
    world: WorldKind,
    head: Option<(u64, Digest32)>,
    entries_by_id: BTreeMap<TapeEntryId, CommittedTapeEntry>,
    /// Keyed by `(lane, vintage, snapshot)` -> committed entry id (enforces append-only immutability).
    entries_by_lvs: BTreeMap<(LaneId, VintageRef, SnapshotId), TapeEntryId>,
    /// Ordered (ledger sequence, entry id) history per lane, including gaps for other records.
    entries_by_lane: BTreeMap<LaneId, Vec<(u64, TapeEntryId)>>,
    /// First-capture entry id per `(lane, vintage)` (`G-TAPE`: only first capture scores `First`).
    first_capture: BTreeMap<(LaneId, VintageRef), TapeEntryId>,
    /// Latest capture timestamp per `(lane, vintage)` (forbids backdating `captured`).
    latest_capture_time: BTreeMap<(LaneId, VintageRef), DcInstant>,
    /// Committed resolutions per question in append order.
    resolutions_by_question: BTreeMap<QuestionId, Vec<CommittedResolution>>,
    /// Captures whose manifest, payload and terms are authenticated prior ledger bodies.
    source_entries: BTreeSet<TapeEntryId>,
    /// A trusted resolution binds its predeclared resolver policy to a captured manifest.
    source_resolutions: BTreeMap<u64, (Digest32, Digest32)>,
    /// Source-backed outcome lifecycles are scoped by the policy's immutable slot.
    source_slots: BTreeMap<u64, String>,
}

impl TapeRegistry {
    /// Create an empty tape registry bound to `world`.
    #[must_use]
    pub fn new(world: WorldKind) -> Self {
        Self {
            world,
            head: None,
            entries_by_id: BTreeMap::new(),
            entries_by_lvs: BTreeMap::new(),
            entries_by_lane: BTreeMap::new(),
            first_capture: BTreeMap::new(),
            latest_capture_time: BTreeMap::new(),
            resolutions_by_question: BTreeMap::new(),
            source_entries: BTreeSet::new(),
            source_resolutions: BTreeMap::new(),
            source_slots: BTreeMap::new(),
        }
    }

    /// Open the authenticated committed prefix of CELL-TAPE, including prior epochs.
    /// Partial tail writes are invisible. A malformed or inconsistent committed
    /// history fails the entire open, without exposing a partially rebuilt view.
    pub fn open<S: Store>(
        store: &mut S,
        world: WorldKind,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, TapeRefusal> {
        let records = LedgerReader::new(world).read_committed_records(store, CellId::Tape, sink)?;
        Self::rebuild_records(store, world, &records)
    }

    /// Rebuild exactly the authenticated tape prefix in a dependency-closed historical cut.
    /// Later captures and resolutions cannot enter this view. Every cell named by the
    /// cut is authenticated and checked for dependency closure, including transitive links.
    pub fn open_at_anchor<S: Store>(
        store: &mut S,
        world: WorldKind,
        anchor: &Anchor,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, TapeRefusal> {
        anchor.encode_canonical(&mut Vec::new())?;
        let reader = LedgerReader::new(world);
        let records = reader.read_at_anchor(store, CellId::Tape, anchor, sink)?;
        for &(cell, _, _) in &anchor.0 {
            if cell != CellId::Tape {
                reader.read_at_anchor(store, cell, anchor, sink)?;
            }
        }
        Self::rebuild_records(store, world, &records)
    }

    fn rebuild_records<S: Store>(
        store: &S,
        world: WorldKind,
        records: &[LedgerRecord],
    ) -> Result<Self, TapeRefusal> {
        let mut tape = Self::new(world);
        for record in records {
            let digest = record.digest()?;
            if record.kind == RecordKind::TapeEntry {
                let body = read_cas_verified(store, world, CellId::Tape, record.body)?;
                tape.restore_record(store, record, digest, &body, records)?;
            }
            tape.head = Some((record.seq, digest));
        }
        Ok(tape)
    }

    /// Sequence and digest of the authenticated CELL-TAPE head represented by this view.
    #[must_use]
    pub const fn head(&self) -> Option<(u64, Digest32)> {
        self.head
    }

    fn restore_record<S: Store>(
        &mut self,
        store: &S,
        record: &LedgerRecord,
        digest: Digest32,
        bytes: &[u8],
        records: &[LedgerRecord],
    ) -> Result<(), TapeRefusal> {
        let invalid = |detail: &str| TapeRefusal::InvalidTapeRecord {
            field: format!("CELL-TAPE[{}]", record.seq),
            detail: detail.to_string(),
        };
        let prior = |seq: u64, before: u64| {
            usize::try_from(seq)
                .ok()
                .filter(|_| seq < before)
                .and_then(|index| records.get(index))
                .filter(|r| r.seq == seq && r.kind == RecordKind::ClaimCommit)
                .ok_or_else(|| invalid("source evidence lacks a prior committed document"))
        };
        if bytes.starts_with(&FMT_TAPE_MAGIC) {
            let entry = TapeEntry::decode_canonical(bytes)?;
            let entry_id = entry.entry_id()?;
            if self.check_entry(&entry, entry_id)?.is_some() {
                return Err(invalid("duplicate capture committed for a single snapshot"));
            }
            if !record.deps.is_empty() {
                let [(CellId::Tape, manifest_seq)] = record.deps.as_slice() else {
                    return Err(invalid("source capture requires one manifest dependency"));
                };
                let manifest = prior(*manifest_seq, record.seq)?;
                let [(CellId::Tape, content_seq), (CellId::Tape, terms_seq)] =
                    manifest.deps.as_slice()
                else {
                    return Err(invalid(
                        "source manifest requires payload and terms dependencies",
                    ));
                };
                if manifest.body != entry.manifest_digest
                    || prior(*content_seq, manifest.seq)?.body != entry.content_digest
                    || prior(*terms_seq, manifest.seq)?.body != entry.terms_digest
                {
                    return Err(invalid(
                        "source capture digests differ from committed documents",
                    ));
                }
                self.source_entries.insert(entry_id);
            }
            self.index_entry(CommittedTapeEntry {
                entry_id,
                seq: record.seq,
                record_digest: digest,
                body_digest: record.body,
                entry,
            });
        } else if bytes.starts_with(&FMT_RESL_MAGIC) {
            let resolution = Resolution::decode_canonical(bytes)?;
            let entry = self
                .entries_by_id
                .get(&resolution.entry)
                .ok_or_else(|| invalid("resolution cites an uncommitted capture"))?;
            if !record.deps.contains(&(CellId::Tape, entry.seq)) {
                return Err(invalid("resolution lacks its capture dependency"));
            }
            if record.deps.len() > 1 {
                let [(CellId::Tape, capture_seq), (CellId::Tape, proof_seq)] =
                    record.deps.as_slice()
                else {
                    return Err(invalid("source resolution has invalid dependencies"));
                };
                let proof = prior(*proof_seq, record.seq)?;
                let [(CellId::Tape, binding_seq), (CellId::Tape, manifest_seq)] =
                    proof.deps.as_slice()
                else {
                    return Err(invalid(
                        "source observation requires policy and manifest dependencies",
                    ));
                };
                let binding = prior(*binding_seq, proof.seq)?;
                let manifest = prior(*manifest_seq, proof.seq)?;
                if *capture_seq != entry.seq
                    || !self.source_entries.contains(&entry.entry_id)
                    || manifest.body != entry.entry.manifest_digest
                    || proof.body != resolution.outcome.as_digest()
                    || Digest32::blake3(&crate::source_resolver::source_evidence_bytes(
                        binding.body,
                        manifest.body,
                    )) != proof.body
                {
                    return Err(invalid(
                        "source observation differs from its captured evidence",
                    ));
                }
                self.source_resolutions
                    .insert(record.seq, (binding.body, manifest.body));
                let policy = crate::source_resolver::SourceResolverBinding::decode_canonical(
                    &read_cas_verified(store, self.world, CellId::Tape, binding.body)?,
                )
                .map_err(|_| invalid("source resolution has an invalid resolver policy"))?;
                if policy.question != resolution.question.as_str() {
                    return Err(invalid("source policy selects another question"));
                }
                self.source_slots.insert(record.seq, policy.slot);
            }
            let has_first =
                self.has_first_for_slot(&resolution.question, self.source_slot(record.seq));
            match resolution.kind {
                ResolutionKind::First
                    if has_first
                        || self.first_capture_entry(&entry.entry.lane, &entry.entry.vintage)
                            != Some(entry) =>
                {
                    return Err(invalid("duplicate or non-first capture resolution"));
                }
                ResolutionKind::Restated(_) if !has_first => {
                    return Err(invalid("restatement precedes first resolution"));
                }
                _ => {}
            }
            self.resolutions_by_question
                .entry(resolution.question.clone())
                .or_default()
                .push(CommittedResolution {
                    resolution_digest: resolution.digest()?,
                    seq: record.seq,
                    record_digest: digest,
                    resolution,
                });
        } else {
            return Err(invalid("unknown vintage tape record format"));
        }
        Ok(())
    }

    /// A reader or another registry may have been created at an older head.
    /// Refresh before making any domain decision under the writer's exclusive lease.
    fn sync_writer<S: Store>(
        &mut self,
        store: &mut S,
        writer: &LedgerWriter,
        sink: &mut dyn TraceSink,
    ) -> Result<(), TapeRefusal> {
        if writer.cell() != CellId::Tape {
            return Err(TapeRefusal::InvalidTapeRecord {
                field: "writer.cell".to_string(),
                detail: format!(
                    "TapeRegistry requires CELL-TAPE writer, got {}",
                    writer.cell()
                ),
            });
        }
        if writer.world() != self.world {
            return Err(TapeRefusal::Ledger(LedgerRefusal::CrossWorldMerge {
                target: self.world,
                source: writer.world(),
            }));
        }
        let durable = store.read_committed_head(self.world, CellId::Tape)?;
        if durable != writer.committed_head()
            || store
                .active_epoch(self.world, CellId::Tape)?
                .is_some_and(|ep| ep != writer.epoch())
        {
            return Err(TapeRefusal::Ledger(LedgerRefusal::WriterConflict {
                cell: CellId::Tape,
                epoch: writer.epoch(),
                detail: "writer no longer reflects the committed tape head; reopen it".into(),
            }));
        }
        if self.head != durable.map(|head| (head.seq, head.digest)) {
            *self = Self::open(store, self.world, sink)?;
        }
        Ok(())
    }

    fn check_entry(
        &self,
        entry: &TapeEntry,
        entry_id: TapeEntryId,
    ) -> Result<Option<&CommittedTapeEntry>, TapeRefusal> {
        let key = (
            entry.lane.clone(),
            entry.vintage.clone(),
            entry.snapshot.clone(),
        );
        let conflict = |detail: String| TapeRefusal::TapeMutationForbidden {
            lane: entry.lane.as_str().to_string(),
            vintage: entry.vintage.as_str().to_string(),
            snapshot: entry.snapshot.as_str().to_string(),
            detail,
        };
        if let Some(&existing) = self.entries_by_lvs.get(&key) {
            if existing == entry_id {
                return Ok(self.get_entry(existing));
            }
            return Err(conflict(
                "cannot overwrite an existing vintage tape entry (INV-TAPE-1)".into(),
            ));
        }
        if let Some(&prior) = self
            .latest_capture_time
            .get(&(entry.lane.clone(), entry.vintage.clone()))
            && entry.captured < prior
        {
            return Err(conflict(format!(
                "backdated capture {} precedes prior committed capture {prior}",
                entry.captured
            )));
        }
        Ok(None)
    }

    fn index_entry(&mut self, rec: CommittedTapeEntry) {
        let entry = &rec.entry;
        let lv_key = (entry.lane.clone(), entry.vintage.clone());
        self.entries_by_lvs.insert(
            (
                entry.lane.clone(),
                entry.vintage.clone(),
                entry.snapshot.clone(),
            ),
            rec.entry_id,
        );
        self.entries_by_lane
            .entry(entry.lane.clone())
            .or_default()
            .push((rec.seq, rec.entry_id));
        self.first_capture
            .entry(lv_key.clone())
            .or_insert(rec.entry_id);
        self.latest_capture_time.insert(lv_key, entry.captured);
        self.entries_by_id.insert(rec.entry_id, rec);
    }

    /// World lane bound to this tape registry.
    #[must_use]
    pub const fn world(&self) -> WorldKind {
        self.world
    }

    /// Append a new [`TapeEntry`] (`FMT-TAPE-1`) to `CELL-TAPE`.
    ///
    /// - Idempotent when an exact byte-identical entry already exists for `(lane, vintage, snapshot)`.
    /// - Refuses `230` (`TapeMutationForbidden`, exit `6`) if `(lane, vintage, snapshot)` already
    ///   exists with different bytes OR if `entry.captured` attempts to backdate earlier than an
    ///   already-committed capture on the same `(lane, vintage)`.
    pub fn append_entry<S: Store>(
        &mut self,
        store: &mut S,
        writer: &mut LedgerWriter,
        entry: TapeEntry,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedTapeEntry, TapeRefusal> {
        self.append_entry_with_dependencies(store, writer, entry, Vec::new(), recorded, sink)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn append_entry_with_dependencies<S: Store>(
        &mut self,
        store: &mut S,
        writer: &mut LedgerWriter,
        entry: TapeEntry,
        deps: Vec<(CellId, u64)>,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedTapeEntry, TapeRefusal> {
        self.sync_writer(store, writer, sink)?;
        let canonical_bytes = entry.to_canonical_bytes()?;
        let entry_id = entry.entry_id()?;
        let existing = self.check_entry(&entry, entry_id).inspect_err(|err| {
            self.emit_tape_refusal(sink, writer.epoch(), Some(entry_id.as_digest()), err);
        })?;
        if let Some(existing) = existing {
            sink.emit(LedgerTraceEvent {
                event: "tape_entry_idempotent_hit",
                world: self.world,
                cell: CellId::Tape,
                epoch: writer.epoch(),
                seq: Some(existing.seq),
                digest: Some(existing.entry_id.as_digest()),
                body: Some(existing.body_digest),
                refusal_code: None,
                exit_code: None,
                detail: format!(
                    "lane={} vintage={} snapshot={}",
                    entry.lane,
                    entry.vintage.as_str(),
                    entry.snapshot
                ),
            });
            return Ok(existing.clone());
        }

        let committed: CommittedRecord = writer.append(
            store,
            AppendRequest {
                world: self.world,
                kind: RecordKind::TapeEntry,
                recorded,
                body_bytes: canonical_bytes,
                deps: deps.clone(),
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            sink,
        )?;

        let rec = CommittedTapeEntry {
            entry_id,
            seq: committed.record.seq,
            record_digest: committed.digest,
            body_digest: committed.record.body,
            entry: entry.clone(),
        };

        if !deps.is_empty() {
            self.source_entries.insert(entry_id);
        }
        self.index_entry(rec.clone());
        self.head = Some((rec.seq, rec.record_digest));

        sink.emit(LedgerTraceEvent {
            event: "tape_entry_committed",
            world: self.world,
            cell: CellId::Tape,
            epoch: writer.epoch(),
            seq: Some(rec.seq),
            digest: Some(rec.entry_id.as_digest()),
            body: Some(rec.body_digest),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "lane={} source={} vintage={} snapshot={} manifest={} state={}",
                entry.lane,
                entry.source.as_str(),
                entry.vintage.as_str(),
                entry.snapshot,
                entry.manifest_digest,
                entry.lane_state.label()
            ),
        });
        Ok(rec)
    }

    /// Append a new [`TapeEntry`] recording an upstream endpoint relocation (`LaneState::Moved { to }`),
    /// leaving every prior entry on the lane completely untouched (`INV-TAPE-1`).
    #[allow(clippy::too_many_arguments)]
    pub fn record_endpoint_move<S: Store>(
        &mut self,
        store: &mut S,
        writer: &mut LedgerWriter,
        lane: &LaneId,
        new_vintage: VintageRef,
        new_snapshot: SnapshotId,
        new_endpoint_url: String,
        new_manifest_digest: Digest32,
        new_content_digest: Digest32,
        new_terms_digest: Digest32,
        captured: DcInstant,
        release_available_lo: DcInstant,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedTapeEntry, TapeRefusal> {
        self.sync_writer(store, writer, sink)?;
        let prior = self
            .latest_entry(lane)
            .ok_or_else(|| TapeRefusal::InvalidTapeRecord {
                field: "lane".to_string(),
                detail: format!("cannot move lane `{lane}` before its initial tape entry"),
            })?;
        let moved_entry = TapeEntry {
            source: prior.entry.source.clone(),
            lane: lane.clone(),
            vintage: new_vintage,
            population_vintage: prior.entry.population_vintage.clone(),
            snapshot: new_snapshot,
            manifest_digest: new_manifest_digest,
            content_digest: new_content_digest,
            terms_digest: new_terms_digest,
            captured,
            release_available_lo,
            endpoint_url: new_endpoint_url.clone(),
            lane_state: LaneState::Moved {
                to: new_endpoint_url,
            },
        };
        self.append_entry(store, writer, moved_entry, recorded, sink)
    }

    /// Look up a committed [`TapeEntry`] by its content-addressed [`TapeEntryId`].
    #[must_use]
    pub fn get_entry(&self, id: TapeEntryId) -> Option<&CommittedTapeEntry> {
        self.entries_by_id.get(&id)
    }

    /// Whether this view links the capture to committed source documents.
    /// Metadata-only and absent entries return false. Callers inspecting rights
    /// still have to authenticate the bytes with `read_source_capture`.
    #[must_use]
    pub fn has_source_documents(&self, id: TapeEntryId) -> bool {
        self.source_entries.contains(&id)
    }

    pub(crate) fn source_evidence(&self, resolution_seq: u64) -> Option<(Digest32, Digest32)> {
        self.source_resolutions.get(&resolution_seq).copied()
    }

    pub(crate) fn source_slot(&self, resolution_seq: u64) -> Option<&str> {
        self.source_slots.get(&resolution_seq).map(String::as_str)
    }

    fn has_first_for_slot(&self, question: &QuestionId, slot: Option<&str>) -> bool {
        self.resolutions_for_question(question).iter().any(|r| {
            r.resolution.kind == ResolutionKind::First
                && slot.is_none_or(|slot| {
                    self.source_slot(r.seq)
                        .is_none_or(|previous| previous == slot)
                })
        })
    }

    /// Return the full append-only history of committed tape entries for `lane` (`tape show`).
    #[must_use]
    pub fn tape_show(&self, lane: &LaneId) -> Vec<&CommittedTapeEntry> {
        self.entries_after(lane, None).collect()
    }

    /// Seek to the first capture strictly after the supplied CELL-TAPE sequence.
    /// An absent cursor starts at the first capture, including sequence zero.
    /// Callers can take a bounded page without copying or scanning previous pages.
    pub fn entries_after<'a>(
        &'a self,
        lane: &LaneId,
        after: Option<u64>,
    ) -> impl Iterator<Item = &'a CommittedTapeEntry> + use<'a> {
        let history = self
            .entries_by_lane
            .get(lane)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let start = after.map_or(0, |cursor| {
            history.partition_point(|(seq, _)| *seq <= cursor)
        });
        history[start..]
            .iter()
            .map(|(_, id)| &self.entries_by_id[id])
    }

    /// Return the latest committed entry on `lane`, if any.
    #[must_use]
    pub fn latest_entry(&self, lane: &LaneId) -> Option<&CommittedTapeEntry> {
        self.entries_by_lane
            .get(lane)
            .and_then(|entries| entries.last())
            .map(|(_, id)| &self.entries_by_id[id])
    }

    /// Return the first-capture [`CommittedTapeEntry`] for `(lane, vintage)`.
    #[must_use]
    pub fn first_capture_entry(
        &self,
        lane: &LaneId,
        vintage: &VintageRef,
    ) -> Option<&CommittedTapeEntry> {
        self.first_capture
            .get(&(lane.clone(), vintage.clone()))
            .and_then(|id| self.entries_by_id.get(id))
    }

    /// Evaluate read-only lane status (`tape status`, `ADR-GUARD-03`, `GATE-TAPE-01 (d)`).
    ///
    /// Plain reads on a stale lane return `state = LaneState::Stale { since }` with
    /// `read_exit_code = 4` (never a refusal).
    pub fn tape_status(
        &self,
        lane: &LaneId,
        now: DcInstant,
        monitor: StalenessMonitor,
        sink: &mut dyn TraceSink,
    ) -> LaneStatusView {
        let entry_count = self.entries_by_lane.get(lane).map_or(0, Vec::len);
        let Some(latest) = self.latest_entry(lane) else {
            let view = LaneStatusView {
                lane: lane.clone(),
                source: None,
                state: LaneState::Stale { since: now },
                latest_entry: None,
                latest_captured: None,
                entry_count: 0,
                read_exit_code: STALE_READ_EXIT_CODE,
            };
            sink.emit(LedgerTraceEvent {
                event: "tape_status_read",
                world: self.world,
                cell: CellId::Tape,
                epoch: 0,
                seq: None,
                digest: None,
                body: None,
                refusal_code: None,
                exit_code: Some(STALE_READ_EXIT_CODE),
                detail: format!("lane={lane} state=Stale(no_entries)"),
            });
            return view;
        };

        let state =
            monitor.evaluate_for_lane(lane, latest.entry.captured, &latest.entry.lane_state, now);
        let read_exit_code = if state.is_stale() {
            STALE_READ_EXIT_CODE
        } else {
            0
        };
        sink.emit(LedgerTraceEvent {
            event: "tape_status_read",
            world: self.world,
            cell: CellId::Tape,
            epoch: 0,
            seq: Some(latest.seq),
            digest: Some(latest.entry_id.as_digest()),
            body: Some(latest.entry.manifest_digest),
            refusal_code: None,
            exit_code: Some(read_exit_code),
            detail: format!(
                "lane={lane} source={} state={} entries={}",
                latest.entry.source.as_str(),
                state.label(),
                entry_count
            ),
        });
        LaneStatusView {
            lane: lane.clone(),
            source: Some(latest.entry.source.clone()),
            state,
            latest_entry: Some(latest.entry_id),
            latest_captured: Some(latest.entry.captured),
            entry_count,
            read_exit_code,
        }
    }

    /// Enforce `G-TAPE` for gate-eligible scoring or `ResolutionKind::First`:
    ///
    /// 1. The lane must not be `Stale` at `now` under `monitor` (else `234 SourceStale`, exit `6`;
    ///    no flag waives this).
    /// 2. `candidate_entry_id` MUST equal the vintage rule's first-capture entry for
    ///    `(lane, vintage)` (a second/restated snapshot refuses `234 SourceStale`, exit `6`).
    #[allow(clippy::too_many_arguments)]
    pub fn verify_first_capture_for_resolution(
        &self,
        lane: &LaneId,
        vintage: &VintageRef,
        rule: &OutcomeVintageRule,
        candidate_entry_id: TapeEntryId,
        now: DcInstant,
        monitor: StalenessMonitor,
        sink: &mut dyn TraceSink,
    ) -> Result<&CommittedTapeEntry, TapeRefusal> {
        let Some(candidate) = self.entries_by_id.get(&candidate_entry_id) else {
            let err = TapeRefusal::SourceStale {
                lane: lane.as_str().to_string(),
                source: "unknown".to_string(),
                detail: format!(
                    "candidate tape entry {candidate_entry_id} is not committed on CELL-TAPE"
                ),
            };
            self.emit_tape_refusal(sink, 0, Some(candidate_entry_id.as_digest()), &err);
            return Err(err);
        };

        if &candidate.entry.lane != lane || &candidate.entry.vintage != vintage {
            let err = TapeRefusal::SourceStale {
                lane: lane.as_str().to_string(),
                source: candidate.entry.source.as_str().to_string(),
                detail: format!(
                    "candidate tape entry belongs to ({}, {}), not ({}, {})",
                    candidate.entry.lane,
                    candidate.entry.vintage.as_str(),
                    lane,
                    vintage.as_str()
                ),
            };
            self.emit_tape_refusal(sink, 0, Some(candidate_entry_id.as_digest()), &err);
            return Err(err);
        }

        if let OutcomeVintageRule::ReleaseBatch { source } = rule
            && &candidate.entry.source != source
        {
            let err = TapeRefusal::SourceStale {
                lane: lane.as_str().to_string(),
                source: candidate.entry.source.as_str().to_string(),
                detail: format!(
                    "ReleaseBatch rule expects source {}, got {}",
                    source.as_str(),
                    candidate.entry.source.as_str()
                ),
            };
            self.emit_tape_refusal(sink, 0, Some(candidate_entry_id.as_digest()), &err);
            return Err(err);
        }

        // Check lane staleness — NO waiver for gate-eligible scoring or resolution (`234`, exit `6`).
        let status = self.tape_status(lane, now, monitor, sink);
        if let LaneState::Stale { since } = status.state {
            let err = TapeRefusal::SourceStale {
                lane: lane.as_str().to_string(),
                source: candidate.entry.source.as_str().to_string(),
                detail: format!(
                    "lane `{lane}` is Stale since {since}; gate-eligible scoring/resolution refuses 234 with no waiver"
                ),
            };
            self.emit_tape_refusal(sink, 0, Some(candidate_entry_id.as_digest()), &err);
            return Err(err);
        }

        // Check first-capture rule (`G-TAPE`): only the initial snapshot may resolve `First`.
        let Some(first_entry) = self.first_capture_entry(lane, vintage) else {
            let err = TapeRefusal::SourceStale {
                lane: lane.as_str().to_string(),
                source: candidate.entry.source.as_str().to_string(),
                detail: format!(
                    "no first-capture snapshot recorded for ({lane}, {})",
                    vintage.as_str()
                ),
            };
            self.emit_tape_refusal(sink, 0, Some(candidate_entry_id.as_digest()), &err);
            return Err(err);
        };

        if first_entry.entry_id != candidate_entry_id {
            let err = TapeRefusal::SourceStale {
                lane: lane.as_str().to_string(),
                source: candidate.entry.source.as_str().to_string(),
                detail: format!(
                    "G-TAPE: non-first snapshot {} rejected for First resolution; first-capture snapshot is {}",
                    candidate.entry.snapshot, first_entry.entry.snapshot
                ),
            };
            self.emit_tape_refusal(sink, 0, Some(candidate_entry_id.as_digest()), &err);
            return Err(err);
        }

        Ok(first_entry)
    }

    /// Persist a tape-backed [`Resolution`] (`FMT-RESL-1`) to `CELL-TAPE`.
    ///
    /// - `ResolutionKind::First` strictly enforces [`Self::verify_first_capture_for_resolution`]
    ///   (`G-TAPE`, refusing `234 SourceStale` on non-first snapshot or stale lane) and refuses
    ///   duplicate `First` resolution (`230`).
    /// - `ResolutionKind::Restated(n)` (`n >= 1`) requires an existing `First` resolution and
    ///   appends as a separate record without mutating `First`.
    /// - `ResolutionKind::Void(_)` appends a void resolution referencing a committed tape entry
    ///   (preserving fixed cluster/epoch denominators per `ADR-FCST-10`).
    #[allow(clippy::too_many_arguments)]
    pub fn record_resolution<S: Store>(
        &mut self,
        store: &mut S,
        writer: &mut LedgerWriter,
        resolution: Resolution,
        lane: &LaneId,
        vintage: &VintageRef,
        rule: &OutcomeVintageRule,
        now: DcInstant,
        monitor: StalenessMonitor,
        recorded: RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedResolution, TapeRefusal> {
        self.record_resolution_with_evidence(
            store, writer, resolution, lane, vintage, rule, now, monitor, recorded, None, sink,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_resolution_with_evidence<S: Store>(
        &mut self,
        store: &mut S,
        writer: &mut LedgerWriter,
        resolution: Resolution,
        lane: &LaneId,
        vintage: &VintageRef,
        rule: &OutcomeVintageRule,
        now: DcInstant,
        monitor: StalenessMonitor,
        recorded: RecordTime,
        evidence: Option<(u64, Digest32, Digest32)>,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedResolution, TapeRefusal> {
        self.sync_writer(store, writer, sink)?;

        let source_slot = if let Some((_, binding, _)) = evidence {
            let policy = crate::source_resolver::SourceResolverBinding::decode_canonical(
                &read_cas_verified(store, self.world, CellId::Tape, binding)?,
            )
            .map_err(|_| TapeRefusal::InvalidTapeRecord {
                field: "source_binding".into(),
                detail: "source resolution requires a valid committed policy".into(),
            })?;
            if policy.question != resolution.question.as_str() {
                return Err(TapeRefusal::InvalidTapeRecord {
                    field: "source_binding.question".into(),
                    detail: "source policy selects another question".into(),
                });
            }
            Some(policy.slot)
        } else {
            None
        };

        let dep_entry_seq = match resolution.kind {
            ResolutionKind::First => {
                if self.has_first_for_slot(&resolution.question, source_slot.as_deref()) {
                    let err = TapeRefusal::TapeMutationForbidden {
                        lane: lane.as_str().to_string(),
                        vintage: vintage.as_str().to_string(),
                        snapshot: resolution.entry.to_string(),
                        detail: format!(
                            "First resolution already committed for question `{}`; append Restated(n) instead",
                            resolution.question
                        ),
                    };
                    self.emit_tape_refusal(
                        sink,
                        writer.epoch(),
                        Some(resolution.entry.as_digest()),
                        &err,
                    );
                    return Err(err);
                }
                self.verify_first_capture_for_resolution(
                    lane,
                    vintage,
                    rule,
                    resolution.entry,
                    now,
                    monitor,
                    sink,
                )?
                .seq
            }
            ResolutionKind::Restated(rev) => {
                if rev == 0 {
                    return Err(TapeRefusal::InvalidTapeRecord {
                        field: "resolution.kind".to_string(),
                        detail: "Restated revision must be >= 1".to_string(),
                    });
                }
                let has_first =
                    self.has_first_for_slot(&resolution.question, source_slot.as_deref());
                if !has_first {
                    return Err(TapeRefusal::InvalidTapeRecord {
                        field: "resolution.kind".to_string(),
                        detail: format!(
                            "cannot record Restated({rev}) before First resolution for `{}`",
                            resolution.question
                        ),
                    });
                }
                self.entries_by_id
                    .get(&resolution.entry)
                    .ok_or_else(|| TapeRefusal::SourceStale {
                        lane: lane.as_str().to_string(),
                        source: "unknown".to_string(),
                        detail: format!(
                            "restated resolution cites unknown tape entry {}",
                            resolution.entry
                        ),
                    })?
                    .seq
            }
            ResolutionKind::Void(_) => {
                self.entries_by_id
                    .get(&resolution.entry)
                    .ok_or_else(|| TapeRefusal::SourceStale {
                        lane: lane.as_str().to_string(),
                        source: "unknown".to_string(),
                        detail: format!(
                            "void resolution cites unknown tape entry {}",
                            resolution.entry
                        ),
                    })?
                    .seq
            }
        };

        let bytes = resolution.to_canonical_bytes()?;
        let resolution_digest = resolution.digest()?;
        let mut deps = vec![(CellId::Tape, dep_entry_seq)];
        if let Some((seq, _, _)) = evidence {
            deps.push((CellId::Tape, seq));
        }
        let committed = writer.append(
            store,
            AppendRequest {
                world: self.world,
                kind: RecordKind::TapeEntry,
                recorded,
                body_bytes: bytes,
                deps,
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            sink,
        )?;

        let rec = CommittedResolution {
            resolution_digest,
            seq: committed.record.seq,
            record_digest: committed.digest,
            resolution: resolution.clone(),
        };
        self.head = Some((rec.seq, rec.record_digest));
        if let Some((_, binding, manifest)) = evidence {
            self.source_resolutions.insert(rec.seq, (binding, manifest));
        }
        if let Some(slot) = source_slot {
            self.source_slots.insert(rec.seq, slot);
        }
        self.resolutions_by_question
            .entry(resolution.question.clone())
            .or_default()
            .push(rec.clone());

        sink.emit(LedgerTraceEvent {
            event: "tape_resolution_committed",
            world: self.world,
            cell: CellId::Tape,
            epoch: writer.epoch(),
            seq: Some(rec.seq),
            digest: Some(rec.resolution_digest),
            body: Some(rec.resolution.outcome.as_digest()),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "question={} entry={} kind={:?}",
                rec.resolution.question, rec.resolution.entry, rec.resolution.kind
            ),
        });
        Ok(rec)
    }

    /// Return all committed resolutions for `question` in append order.
    #[must_use]
    pub fn resolutions_for_question(&self, question: &QuestionId) -> &[CommittedResolution] {
        self.resolutions_by_question
            .get(question)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Verify `GATE-TAPE-01 (a)` and `(d)` against the committed tape:
    ///
    /// - Every one of the 7 §10.4 lanes has at least one committed [`TapeEntry`] with all
    ///   `INV-TAPE-1` fields and a non-zero `SourceManifest` (`FMT-VINTAGE-1`) digest.
    /// - Computes and returns the deterministic week-1 snapshot manifest digest.
    pub fn verify_week_1_manifest(
        &self,
        now: DcInstant,
        sink: &mut dyn TraceSink,
    ) -> Result<Week1SnapshotManifest, TapeRefusal> {
        let mut lane_entries = BTreeMap::new();
        let mut source_manifest_digests = BTreeMap::new();
        let mut lane_states = BTreeMap::new();

        for spec in Section10Lane::ALL {
            let lane_id = spec.lane_id();
            let history = self.tape_show(&lane_id);
            let Some(first) = history.first().copied() else {
                return Err(TapeRefusal::InvalidTapeRecord {
                    field: "week_1_manifest".to_string(),
                    detail: format!(
                        "GATE-TAPE-01 (a): missing week-1 tape entry for §10.4 lane `{}`",
                        spec.slug()
                    ),
                });
            };
            first.entry.validate()?;
            let monitor = StalenessMonitor::new(spec.default_max_age())?;
            let status = self.tape_status(&lane_id, now, monitor, sink);

            lane_entries.insert(lane_id.clone(), first.entry_id);
            source_manifest_digests.insert(lane_id.clone(), first.entry.manifest_digest);
            lane_states.insert(lane_id, status.state);
        }

        let mut h = Blake3::new();
        h.update(WEEK1_MANIFEST_DOMAIN);
        h.update(&(lane_entries.len() as u64).to_le_bytes());
        for (lane, entry_id) in &lane_entries {
            h.update(&(lane.as_str().len() as u32).to_le_bytes());
            h.update(lane.as_str().as_bytes());
            h.update(entry_id.as_digest().as_bytes());
            let m_digest = source_manifest_digests
                .get(lane)
                .expect("manifest digest populated for every lane");
            h.update(m_digest.as_bytes());
        }
        let manifest_digest = Digest32::from_bytes(h.finalize().0);

        sink.emit(LedgerTraceEvent {
            event: "week1_snapshot_manifest_verified",
            world: self.world,
            cell: CellId::Tape,
            epoch: 0,
            seq: None,
            digest: Some(manifest_digest),
            body: None,
            refusal_code: None,
            exit_code: None,
            detail: format!("lanes={}/7", lane_entries.len()),
        });

        Ok(Week1SnapshotManifest {
            lane_entries,
            source_manifest_digests,
            lane_states,
            manifest_digest,
        })
    }

    /// Total committed [`TapeEntry`] count across all lanes.
    #[must_use]
    pub fn total_entries(&self) -> usize {
        self.entries_by_id.len()
    }

    /// All distinct lanes that have committed entries.
    #[must_use]
    pub fn lanes(&self) -> BTreeSet<LaneId> {
        self.entries_by_lane.keys().cloned().collect()
    }

    fn emit_tape_refusal(
        &self,
        sink: &mut dyn TraceSink,
        epoch: u64,
        digest: Option<Digest32>,
        err: &TapeRefusal,
    ) {
        sink.emit(LedgerTraceEvent {
            event: "tape_refusal",
            world: self.world,
            cell: CellId::Tape,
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
// Deterministic ReplayKernel for `CELL-TAPE` (`INV-DET-1`, `INV-LEDGER-2`)
// ============================================================================

/// Deterministic `Exact` [`ReplayKernel`] rebuilding the complete vintage tape and resolution
/// projection strictly from committed `CELL-TAPE` ledger records (`INV-DET-1`, `INV-LEDGER-2`).
#[derive(Clone, Debug)]
pub struct TapeProjectionKernel {
    id: KernelId,
    /// Committed `FMT-TAPE-1` entries indexed by `(seq, entry_id)`.
    pub entries: BTreeMap<u64, (TapeEntryId, TapeEntry)>,
    /// First-capture `TapeEntryId` per `(lane, vintage)`.
    pub first_captures: BTreeMap<(LaneId, VintageRef), TapeEntryId>,
    /// Committed `FMT-RESL-1` resolutions indexed by `seq`.
    pub resolutions: BTreeMap<u64, (Digest32, Resolution)>,
}

impl Default for TapeProjectionKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl TapeProjectionKernel {
    /// Construct a fresh `TapeProjectionKernel` (`DeterminismClass::Exact`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: KernelId::parse("fdcare.ledger.tape_projection")
                .expect("static kernel id is valid"),
            entries: BTreeMap::new(),
            first_captures: BTreeMap::new(),
            resolutions: BTreeMap::new(),
        }
    }
}

impl ReplayKernel for TapeProjectionKernel {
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
        if record.cell != CellId::Tape || record.kind != RecordKind::TapeEntry {
            return Ok(());
        }
        if body_bytes.len() < 4 {
            return Err(LedgerRefusal::InvalidInput {
                detail: "CELL-TAPE record body shorter than 4-byte format magic".to_string(),
            });
        }
        let magic: [u8; 4] = [body_bytes[0], body_bytes[1], body_bytes[2], body_bytes[3]];
        if magic == FMT_TAPE_MAGIC {
            let entry = TapeEntry::decode_canonical(body_bytes).map_err(|e| {
                LedgerRefusal::InvalidInput {
                    detail: format!("FMT-TAPE-1 decode failed at seq {}: {e}", record.seq),
                }
            })?;
            let entry_id = entry.entry_id().map_err(|e| LedgerRefusal::InvalidInput {
                detail: format!("FMT-TAPE-1 entry_id failed at seq {}: {e}", record.seq),
            })?;
            self.first_captures
                .entry((entry.lane.clone(), entry.vintage.clone()))
                .or_insert(entry_id);
            self.entries.insert(record.seq, (entry_id, entry));
            Ok(())
        } else if magic == FMT_RESL_MAGIC {
            let res = Resolution::decode_canonical(body_bytes).map_err(|e| {
                LedgerRefusal::InvalidInput {
                    detail: format!("FMT-RESL-1 decode failed at seq {}: {e}", record.seq),
                }
            })?;
            let digest = res.digest().map_err(|e| LedgerRefusal::InvalidInput {
                detail: format!("FMT-RESL-1 digest failed at seq {}: {e}", record.seq),
            })?;
            self.resolutions.insert(record.seq, (digest, res));
            Ok(())
        } else {
            Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "unknown CELL-TAPE record magic {magic:?} at seq {}",
                    record.seq
                ),
            })
        }
    }

    fn state_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(TAPE_PROJ_DOMAIN);
        h.update(&(self.entries.len() as u64).to_le_bytes());
        for (&seq, (entry_id, entry)) in &self.entries {
            h.update(&seq.to_le_bytes());
            h.update(entry_id.as_digest().as_bytes());
            if let Ok(bytes) = entry.to_canonical_bytes() {
                h.update(&(bytes.len() as u64).to_le_bytes());
                h.update(&bytes);
            }
        }
        h.update(&(self.first_captures.len() as u64).to_le_bytes());
        for ((lane, vintage), entry_id) in &self.first_captures {
            h.update(&(lane.as_str().len() as u32).to_le_bytes());
            h.update(lane.as_str().as_bytes());
            h.update(&(vintage.as_str().len() as u32).to_le_bytes());
            h.update(vintage.as_str().as_bytes());
            h.update(entry_id.as_digest().as_bytes());
        }
        h.update(&(self.resolutions.len() as u64).to_le_bytes());
        for (&seq, (digest, res)) in &self.resolutions {
            h.update(&seq.to_le_bytes());
            h.update(digest.as_bytes());
            if let Ok(bytes) = res.to_canonical_bytes() {
                h.update(&(bytes.len() as u64).to_le_bytes());
                h.update(&bytes);
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }
}

/// Populate all seven §10.4 week-1 snapshot entries on `CELL-TAPE` with a paused StatCan lane
/// (`GATE-TAPE-01 (a), (d)`). Useful for both M0 verification harnesses and `e2e:tape-register`.
pub fn populate_section_10_4_week_1_tape<S: Store>(
    registry: &mut TapeRegistry,
    store: &mut S,
    writer: &mut LedgerWriter,
    week_1_captured: DcInstant,
    statcan_paused_captured: DcInstant,
    sink: &mut dyn TraceSink,
) -> Result<Vec<CommittedTapeEntry>, TapeRefusal> {
    let mut committed = Vec::with_capacity(Section10Lane::ALL.len());
    for spec in Section10Lane::ALL {
        let captured = if spec == Section10Lane::StatCan13100768 {
            statcan_paused_captured
        } else {
            week_1_captured
        };
        let vintage =
            VintageRef::mint(&format!("2026-W01-{}", spec.slug())).expect("valid vintage");
        let snapshot = SnapshotId::parse(format!("snap-w01-{}", spec.slug())).expect("valid snap");
        let content_digest = Digest32::blake3(format!("week1-content:{}", spec.slug()).as_bytes());
        let terms_digest =
            Digest32::blake3(format!("week1-terms:{}", spec.source_slug()).as_bytes());
        let manifest_ref = SourceManifestRef {
            source: spec.source_id(),
            vintage: vintage.clone(),
            snapshot: snapshot.clone(),
            captured,
            content_digest,
            terms_digest,
            endpoint_url: spec.default_endpoint_url().to_string(),
        };
        let manifest_digest = manifest_ref.manifest_digest()?;
        let population_vintage = if spec.requires_population_vintage() {
            Some(VintageRef::mint("pop-2025-vintage-v1").expect("valid pop vintage"))
        } else {
            None
        };
        let entry = TapeEntry {
            source: spec.source_id(),
            lane: spec.lane_id(),
            vintage,
            population_vintage,
            snapshot,
            manifest_digest,
            content_digest,
            terms_digest,
            captured,
            release_available_lo: captured,
            endpoint_url: spec.default_endpoint_url().to_string(),
            lane_state: LaneState::Live,
        };
        let rt = RecordTime::new(captured.as_micros(), "sim-tape-clock", 0)?;
        committed.push(registry.append_entry(store, writer, entry, rt, sink)?);
    }
    Ok(committed)
}

// ============================================================================
// Unit Tests (`unit:fdcare-ledger::tape`, BD-033)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{InMemoryFaultStore, LedgerReader, NoopTraceSink, VecTraceSink};
    use crate::replay::{replay_at_anchor, verify_replay_match};

    fn make_entry(
        spec: Section10Lane,
        vintage: &str,
        snapshot: &str,
        captured_secs: i64,
        content_tag: &str,
    ) -> TapeEntry {
        let captured = DcInstant::from_secs(captured_secs).expect("instant");
        let vintage_ref = VintageRef::mint(vintage).expect("vintage");
        let snap_id = SnapshotId::parse(snapshot).expect("snapshot");
        let content_digest = Digest32::blake3(content_tag.as_bytes());
        let terms_digest = Digest32::blake3(format!("terms:{}", spec.source_slug()).as_bytes());
        let manifest_ref = SourceManifestRef {
            source: spec.source_id(),
            vintage: vintage_ref.clone(),
            snapshot: snap_id.clone(),
            captured,
            content_digest,
            terms_digest,
            endpoint_url: spec.default_endpoint_url().to_string(),
        };
        let manifest_digest = manifest_ref.manifest_digest().expect("manifest digest");
        TapeEntry {
            source: spec.source_id(),
            lane: spec.lane_id(),
            vintage: vintage_ref,
            population_vintage: spec
                .requires_population_vintage()
                .then(|| VintageRef::mint("pop-2025-v1").expect("pop vintage")),
            snapshot: snap_id,
            manifest_digest,
            content_digest,
            terms_digest,
            captured,
            release_available_lo: captured,
            endpoint_url: spec.default_endpoint_url().to_string(),
            lane_state: LaneState::Live,
        }
    }

    #[test]
    fn statcan_default_freshness_is_current_through_day_45_and_stale_afterward() {
        let lane = Section10Lane::StatCan13100768.lane_id();
        let monitor = StalenessMonitor::new(Section10Lane::StatCan13100768.default_max_age())
            .expect("monitor");
        assert_eq!(monitor.max_age, Duration::from_days(45).expect("45d"));
        let captured = DcInstant::from_secs(1_770_000_000).expect("capture");
        for days in [44, 45] {
            let now = captured
                .checked_add_micros(Duration::from_days(days).expect("days").as_micros())
                .expect("evaluation time");
            assert_eq!(
                monitor.evaluate_for_lane(&lane, captured, &LaneState::Live, now),
                LaneState::Live
            );
        }
        let boundary = captured
            .checked_add_micros(monitor.max_age.as_micros())
            .expect("boundary");
        let first_stale = boundary.checked_add_micros(1).expect("first stale instant");
        let day_46 = captured
            .checked_add_micros(Duration::from_days(46).expect("46d").as_micros())
            .expect("day 46");
        assert_eq!(
            monitor.evaluate_for_lane(&lane, captured, &LaneState::Live, first_stale),
            LaneState::Stale { since: first_stale }
        );
        assert!(
            monitor
                .evaluate_for_lane(&lane, captured, &LaneState::Live, day_46)
                .is_stale()
        );
        assert!(
            monitor
                .evaluate_for_lane(
                    &lane,
                    captured,
                    &LaneState::Stale { since: captured },
                    captured
                )
                .is_stale()
        );
        // Generic and other-lane policies retain their existing inclusive expiry.
        assert!(
            monitor
                .evaluate(captured, &LaneState::Live, boundary)
                .is_stale()
        );
        assert!(
            monitor
                .evaluate_for_lane(
                    &Section10Lane::CpiSegd02.lane_id(),
                    captured,
                    &LaneState::Live,
                    boundary
                )
                .is_stale()
        );
        let legacy =
            StalenessMonitor::new(Duration::from_days(35).expect("35d")).expect("legacy monitor");
        let legacy_boundary = captured
            .checked_add_micros(legacy.max_age.as_micros())
            .expect("legacy boundary");
        assert!(
            legacy
                .evaluate_for_lane(&lane, captured, &LaneState::Live, legacy_boundary)
                .is_stale()
        );
    }

    #[test]
    fn reopen_preserves_committed_receipts_and_append_guards_across_epochs() {
        let world = WorldKind::Sim;
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer = LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut sink).unwrap();
        let mut tape = TapeRegistry::new(world);
        let entry = make_entry(Section10Lane::CpiSegd02, "v1", "snap-1", 100, "public-cpi");
        let recorded = RecordTime::new(100_000_000, "sim", 0).unwrap();
        let first = tape
            .append_entry(
                &mut store,
                &mut writer,
                entry.clone(),
                recorded.clone(),
                &mut sink,
            )
            .unwrap();
        let mut stale_view = tape.clone();
        let update = make_entry(
            Section10Lane::CpiSegd02,
            "v1",
            "snap-2",
            120,
            "public-cpi-revision",
        );
        let latest = tape
            .append_entry(
                &mut store,
                &mut writer,
                update.clone(),
                recorded.clone(),
                &mut sink,
            )
            .unwrap();
        writer.close(&mut store).unwrap();
        crate::ledger::handover_cell_epoch(&mut store, world, CellId::Tape, 1, 2, &mut sink)
            .unwrap();
        let mut writer = LedgerWriter::open(&mut store, world, CellId::Tape, 2, &mut sink).unwrap();

        let restored = TapeRegistry::open(&mut store, world, &mut sink).unwrap();
        assert_eq!(restored.tape_show(&entry.lane), vec![&first, &latest]);
        assert_eq!(restored.head(), Some((latest.seq, latest.record_digest)));
        assert_eq!(
            restored.first_capture_entry(&entry.lane, &entry.vintage),
            Some(&first)
        );

        let original_head = writer.committed_head();
        assert_eq!(
            stale_view
                .append_entry(
                    &mut store,
                    &mut writer,
                    update.clone(),
                    recorded.clone(),
                    &mut sink
                )
                .unwrap(),
            latest
        );
        let mut restarted = TapeRegistry::new(world);
        let mut amended = entry.clone();
        amended.content_digest = Digest32::blake3(b"amended");
        assert_eq!(
            restarted
                .append_entry(
                    &mut store,
                    &mut writer,
                    amended,
                    recorded.clone(),
                    &mut sink
                )
                .unwrap_err()
                .code(),
            230
        );
        let backdated = make_entry(Section10Lane::CpiSegd02, "v1", "snap-3", 119, "backdated");
        assert_eq!(
            restarted
                .append_entry(&mut store, &mut writer, backdated, recorded, &mut sink)
                .unwrap_err()
                .code(),
            230
        );
        assert_eq!(writer.committed_head(), original_head);
    }

    #[test]
    fn cursor_pages_include_genesis_and_seek_across_other_lanes() {
        let world = WorldKind::Sim;
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer = LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut sink).unwrap();
        let mut tape = TapeRegistry::new(world);
        let cpi = Section10Lane::CpiSegd02;
        let other = Section10Lane::TxCrematoryAnnual;
        for (lane, epoch, snap) in [(cpi, 100, "a"), (other, 110, "b"), (cpi, 120, "c")] {
            let capture = make_entry(lane, "v1", snap, epoch, "sample");
            let recorded = RecordTime::new(epoch * 1_000_000, "sim", 0).unwrap();
            tape.append_entry(&mut store, &mut writer, capture, recorded, &mut sink)
                .unwrap();
        }
        let tape = TapeRegistry::open(&mut store, world, &mut sink).unwrap();
        let id = cpi.lane_id();
        let first = tape.entries_after(&id, None).next().unwrap();
        assert_eq!(first.seq, 0);
        for cursor in [0, 1] {
            assert_eq!(
                tape.entries_after(&id, Some(cursor))
                    .map(|e| e.seq)
                    .collect::<Vec<_>>(),
                vec![2]
            );
        }
        assert_eq!(tape.entries_after(&id, Some(u64::MAX)).count(), 0);
        assert_eq!(
            tape.entries_after(&Section10Lane::StatCan13100768.lane_id(), None)
                .count(),
            0
        );
    }

    #[test]
    fn authenticated_but_conflicting_tape_history_fails_open() {
        let world = WorldKind::Shadow;
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer = LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut sink).unwrap();
        let mut entry = make_entry(Section10Lane::CpiSegd02, "v1", "snap-1", 100, "original");
        let recorded = RecordTime::new(100_000_000, "sim", 0).unwrap();
        TapeRegistry::new(world)
            .append_entry(
                &mut store,
                &mut writer,
                entry.clone(),
                recorded.clone(),
                &mut sink,
            )
            .unwrap();
        entry.content_digest = Digest32::blake3(b"replacement");
        writer
            .append(
                &mut store,
                AppendRequest {
                    world,
                    kind: RecordKind::TapeEntry,
                    recorded,
                    body_bytes: entry.to_canonical_bytes().unwrap(),
                    deps: vec![],
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(1),
                },
                &mut sink,
            )
            .unwrap();
        assert_eq!(
            TapeRegistry::open(&mut store, world, &mut sink)
                .unwrap_err()
                .code(),
            230
        );
    }

    #[test]
    fn fmt_tape_1_canonical_round_trip_and_field_mutation_changes_digest() {
        let base = make_entry(
            Section10Lane::WonderProvisionalResidence,
            "2026-01",
            "snap-001",
            1_770_000_000,
            "payload-v1",
        );
        let bytes = base.to_canonical_bytes().expect("encode FMT-TAPE-1");
        assert_eq!(&bytes[0..4], b"FDTP");
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 1);

        let decoded = TapeEntry::decode_canonical(&bytes).expect("decode FMT-TAPE-1");
        assert_eq!(decoded, base);
        let base_id = base.entry_id().expect("entry_id");
        assert_eq!(decoded.entry_id().expect("decoded entry_id"), base_id);

        // Mutating EVERY individual field MUST alter the canonical digest.
        let mut variants = Vec::new();

        let mut e = base.clone();
        e.source = SourceId::mint("cdc-wonder-alt").expect("src");
        variants.push(("source", e));

        let mut e = base.clone();
        e.lane = LaneId::parse("wonder-provisional-occurrence").expect("lane");
        variants.push(("lane", e));

        let mut e = base.clone();
        e.vintage = VintageRef::mint("2026-02").expect("v");
        variants.push(("vintage", e));

        let mut e = base.clone();
        e.population_vintage = Some(VintageRef::mint("pop-2026-v2").expect("pop"));
        variants.push(("population_vintage", e));

        let mut e = base.clone();
        e.snapshot = SnapshotId::parse("snap-002").expect("snap");
        variants.push(("snapshot", e));

        let mut e = base.clone();
        e.manifest_digest = Digest32::blake3(b"other-manifest");
        variants.push(("manifest_digest", e));

        let mut e = base.clone();
        e.content_digest = Digest32::blake3(b"other-content");
        variants.push(("content_digest", e));

        let mut e = base.clone();
        e.terms_digest = Digest32::blake3(b"other-terms");
        variants.push(("terms_digest", e));

        let mut e = base.clone();
        e.captured = DcInstant::from_secs(1_770_000_001).expect("ts");
        variants.push(("captured", e));

        let mut e = base.clone();
        e.release_available_lo = DcInstant::from_secs(1_769_999_999).expect("avail");
        variants.push(("release_available_lo", e));

        let mut e = base.clone();
        e.endpoint_url = "https://wonder.cdc.gov/v2".to_string();
        variants.push(("endpoint_url", e));

        let mut e = base.clone();
        e.lane_state = LaneState::Moved {
            to: "https://wonder.cdc.gov/v2".to_string(),
        };
        variants.push(("lane_state", e));

        for (field_name, mutated) in variants {
            let id = mutated.entry_id().expect("mutated id");
            assert_ne!(
                id, base_id,
                "mutating field `{field_name}` must change FMT-TAPE-1 TapeEntryId digest"
            );
        }

        // Malformed inputs rejected cleanly.
        assert!(TapeEntry::decode_canonical(b"BAD!").is_err());
        let mut bad_trailing = bytes.clone();
        bad_trailing.push(0xFF);
        assert!(TapeEntry::decode_canonical(&bad_trailing).is_err());
        assert!(TapeEntry::decode_canonical(&bytes[..bytes.len() - 1]).is_err());

        // Missing population_vintage on demographic lane rejected (`INV-TAPE-1`).
        let mut missing_pop = base;
        missing_pop.population_vintage = None;
        assert_eq!(missing_pop.validate().expect_err("must reject").code(), 248);
    }

    #[test]
    fn tape_entry_is_never_rewritten_and_moved_appends_new_entry() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink)
            .expect("open tape writer");
        let mut tape = TapeRegistry::new(WorldKind::Sim);

        let e1 = make_entry(
            Section10Lane::CpiSegd02,
            "2026-01",
            "snap-001",
            1_770_000_000,
            "cpi-jan-v1",
        );
        let rt1 = RecordTime::new(1_770_000_000 * 1_000_000, "sim", 0).expect("rt");
        let c1 = tape
            .append_entry(&mut store, &mut writer, e1.clone(), rt1.clone(), &mut sink)
            .expect("commit first entry");

        // Exact retry is idempotent (no duplicate appended).
        let c1_retry = tape
            .append_entry(&mut store, &mut writer, e1.clone(), rt1, &mut sink)
            .expect("idempotent retry");
        assert_eq!(c1_retry.entry_id, c1.entry_id);
        assert_eq!(tape.total_entries(), 1);

        // Attempting to overwrite same `(lane, vintage, snapshot)` with altered content refuses `230`.
        let mut tampered = e1.clone();
        tampered.content_digest = Digest32::blake3(b"cpi-jan-tampered");
        let rt2 = RecordTime::new(1_770_000_100 * 1_000_000, "sim", 0).expect("rt");
        let err = tape
            .append_entry(&mut store, &mut writer, tampered, rt2.clone(), &mut sink)
            .expect_err("overwrite must refuse 230");
        assert_eq!(err.code(), 230);
        assert_eq!(err.exit_code(), 6);

        // Attempting to backdate a new snapshot on the same `(lane, vintage)` refuses `230`.
        let backdated = make_entry(
            Section10Lane::CpiSegd02,
            "2026-01",
            "snap-backdated",
            1_769_999_000,
            "cpi-jan-backdated",
        );
        let err_back = tape
            .append_entry(&mut store, &mut writer, backdated, rt2.clone(), &mut sink)
            .expect_err("backdate must refuse 230");
        assert_eq!(err_back.code(), 230);
        assert_eq!(err_back.exit_code(), 6);

        // Endpoint move appends a NEW entry with `LaneState::Moved { to }` while keeping `c1` untouched.
        let moved = tape
            .record_endpoint_move(
                &mut store,
                &mut writer,
                &Section10Lane::CpiSegd02.lane_id(),
                VintageRef::mint("2026-02").expect("v"),
                SnapshotId::parse("snap-002").expect("s"),
                "https://api.bls.gov/publicAPI/v3/timeseries/data/CUUR0000SEGD02".to_string(),
                Digest32::blake3(b"moved-manifest"),
                Digest32::blake3(b"moved-content"),
                Digest32::blake3(b"moved-terms"),
                DcInstant::from_secs(1_772_000_000).expect("ts"),
                DcInstant::from_secs(1_772_000_000).expect("ts"),
                rt2,
                &mut sink,
            )
            .expect("record move");
        assert_ne!(moved.entry_id, c1.entry_id);
        assert!(matches!(moved.entry.lane_state, LaneState::Moved { .. }));
        let hist = tape.tape_show(&Section10Lane::CpiSegd02.lane_id());
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].entry_id, c1.entry_id);
        assert_eq!(hist[0].entry.lane_state, LaneState::Live);
        assert_eq!(hist[1].entry_id, moved.entry_id);
    }

    #[test]
    fn lane_transitions_live_to_stale_at_max_age_and_back_to_live_on_fresh_capture() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink)
            .expect("open writer");
        let mut tape = TapeRegistry::new(WorldKind::Sim);

        let t0 = 1_770_000_000_i64;
        let max_age = Duration::from_days(35).expect("35d");
        let monitor = StalenessMonitor::new(max_age).expect("monitor");
        let lane = Section10Lane::StatCan13100768.lane_id();

        let e1 = make_entry(
            Section10Lane::StatCan13100768,
            "2026-W01",
            "snap-w01",
            t0,
            "statcan-w01",
        );
        let rt1 = RecordTime::new(t0 * 1_000_000, "sim", 0).expect("rt");
        tape.append_entry(&mut store, &mut writer, e1, rt1, &mut sink)
            .expect("append e1");

        // Just before max_age: Live (exit 0).
        let before_stale = DcInstant::from_secs(t0 + 35 * 86_400 - 1).expect("ts");
        let st_live = tape.tape_status(&lane, before_stale, monitor, &mut sink);
        assert_eq!(st_live.state, LaneState::Live);
        assert_eq!(st_live.read_exit_code, 0);

        // At exact max_age: Stale { since } (read exit 4, ADR-GUARD-03).
        let at_stale = DcInstant::from_secs(t0 + 35 * 86_400).expect("ts");
        let st_stale = tape.tape_status(&lane, at_stale, monitor, &mut sink);
        assert_eq!(st_stale.state, LaneState::Stale { since: at_stale });
        assert_eq!(st_stale.read_exit_code, STALE_READ_EXIT_CODE);

        // Fresh pull transitions back to Live (exit 0).
        let t_fresh = t0 + 40 * 86_400;
        let e2 = make_entry(
            Section10Lane::StatCan13100768,
            "2026-W06",
            "snap-w06",
            t_fresh,
            "statcan-w06",
        );
        let rt2 = RecordTime::new(t_fresh * 1_000_000, "sim", 0).expect("rt");
        tape.append_entry(&mut store, &mut writer, e2, rt2, &mut sink)
            .expect("append e2");

        let st_recovered = tape.tape_status(
            &lane,
            DcInstant::from_secs(t_fresh + 3600).expect("ts"),
            monitor,
            &mut sink,
        );
        assert_eq!(st_recovered.state, LaneState::Live);
        assert_eq!(st_recovered.read_exit_code, 0);
    }

    #[test]
    fn non_first_snapshot_and_stale_lane_resolution_refuse_234() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink)
            .expect("open writer");
        let mut tape = TapeRegistry::new(WorldKind::Sim);

        let t0 = 1_770_000_000_i64;
        let spec = Section10Lane::WonderProvisionalResidence;
        let lane = spec.lane_id();
        let vintage = VintageRef::mint("2026-01").expect("v");
        let rule = spec.default_outcome_rule();
        let monitor = StalenessMonitor::new(spec.default_max_age()).expect("mon");

        let snap1 = make_entry(spec, "2026-01", "snap-first", t0, "first-release");
        let snap2 = make_entry(spec, "2026-01", "snap-restated", t0 + 86_400, "restated");
        let c1 = tape
            .append_entry(
                &mut store,
                &mut writer,
                snap1,
                RecordTime::new(t0 * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect("commit snap1");
        let c2 = tape
            .append_entry(
                &mut store,
                &mut writer,
                snap2,
                RecordTime::new((t0 + 86_400) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect("commit snap2");

        let q = QuestionId::parse("q-wonder-res-2026-01").expect("q");
        let outcome = ClaimId::from_digest(Digest32::blake3(b"outcome-claim-1"));

        // Non-first snapshot refuses `234 SourceStale` (exit 6, `G-TAPE`).
        let res_non_first = Resolution {
            question: q.clone(),
            entry: c2.entry_id,
            outcome,
            kind: ResolutionKind::First,
            recorded_at: DcInstant::from_secs(t0 + 90_000).expect("ts"),
        };
        let err_non_first = tape
            .record_resolution(
                &mut store,
                &mut writer,
                res_non_first,
                &lane,
                &vintage,
                &rule,
                DcInstant::from_secs(t0 + 90_000).expect("now"),
                monitor,
                RecordTime::new((t0 + 90_000) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect_err("non-first snapshot must refuse 234");
        assert_eq!(err_non_first.code(), 234);
        assert_eq!(err_non_first.exit_code(), 6);

        // Stale lane refuses `234 SourceStale` (exit 6) even for first snapshot.
        let stale_now = DcInstant::from_secs(t0 + 60 * 86_400).expect("stale now");
        let res_stale = Resolution {
            question: q.clone(),
            entry: c1.entry_id,
            outcome,
            kind: ResolutionKind::First,
            recorded_at: stale_now,
        };
        let err_stale = tape
            .record_resolution(
                &mut store,
                &mut writer,
                res_stale,
                &lane,
                &vintage,
                &rule,
                stale_now,
                monitor,
                RecordTime::new(stale_now.as_micros(), "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect_err("stale lane resolution must refuse 234");
        assert_eq!(err_stale.code(), 234);
        assert_eq!(err_stale.exit_code(), 6);

        // Fresh lane + first snapshot succeeds!
        let res_ok = Resolution {
            question: q.clone(),
            entry: c1.entry_id,
            outcome,
            kind: ResolutionKind::First,
            recorded_at: DcInstant::from_secs(t0 + 90_000).expect("ts"),
        };
        let committed_first = tape
            .record_resolution(
                &mut store,
                &mut writer,
                res_ok,
                &lane,
                &vintage,
                &rule,
                DcInstant::from_secs(t0 + 90_000).expect("now"),
                monitor,
                RecordTime::new((t0 + 90_000) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect("first-capture resolution succeeds");

        // A new process recovers the durable First before it can append a restatement.
        let mut tape = TapeRegistry::open(&mut store, WorldKind::Sim, &mut sink).unwrap();
        assert_eq!(
            tape.resolutions_for_question(&q),
            std::slice::from_ref(&committed_first)
        );
        let duplicate = tape
            .record_resolution(
                &mut store,
                &mut writer,
                committed_first.resolution.clone(),
                &lane,
                &vintage,
                &rule,
                DcInstant::from_secs(t0 + 90_000).unwrap(),
                monitor,
                RecordTime::new((t0 + 90_000) * 1_000_000, "sim", 0).unwrap(),
                &mut sink,
            )
            .expect_err("reopen must preserve First uniqueness");
        assert_eq!(duplicate.code(), 230);

        // Restated(1) appends alongside First without overwriting it.
        let res_restated = Resolution {
            question: q.clone(),
            entry: c2.entry_id,
            outcome: ClaimId::from_digest(Digest32::blake3(b"outcome-claim-restated-1")),
            kind: ResolutionKind::Restated(1),
            recorded_at: DcInstant::from_secs(t0 + 180_000).expect("ts"),
        };
        let committed_restated = tape
            .record_resolution(
                &mut store,
                &mut writer,
                res_restated,
                &lane,
                &vintage,
                &rule,
                DcInstant::from_secs(t0 + 180_000).expect("now"),
                monitor,
                RecordTime::new((t0 + 180_000) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect("restated resolution succeeds");
        assert_ne!(
            committed_first.resolution_digest,
            committed_restated.resolution_digest
        );
        assert_eq!(tape.resolutions_for_question(&q).len(), 2);
    }

    #[test]
    fn seven_section_10_4_lanes_week_1_manifest_and_bit_identical_replay() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink)
            .expect("open writer");
        let mut tape = TapeRegistry::new(WorldKind::Sim);

        let t_week1 = DcInstant::from_secs(1_770_000_000).expect("week1");
        let t_statcan_paused = DcInstant::from_secs(1_770_000_000 - 50 * 86_400).expect("paused");
        let committed = populate_section_10_4_week_1_tape(
            &mut tape,
            &mut store,
            &mut writer,
            t_week1,
            t_statcan_paused,
            &mut sink,
        )
        .expect("populate 7 lanes");
        assert_eq!(committed.len(), 7);

        let manifest = tape
            .verify_week_1_manifest(
                DcInstant::from_secs(1_770_000_000 + 86_400).expect("now"),
                &mut sink,
            )
            .expect("week-1 manifest passes GATE-TAPE-01 (a)");
        assert_eq!(manifest.lane_entries.len(), 7);
        assert!(
            manifest
                .lane_states
                .get(&Section10Lane::StatCan13100768.lane_id())
                .expect("statcan state")
                .is_stale(),
            "GATE-TAPE-01 (d): paused StatCan lane must render Stale"
        );
        assert_eq!(
            manifest
                .lane_states
                .get(&Section10Lane::WonderProvisionalResidence.lane_id()),
            Some(&LaneState::Live)
        );

        // Bit-identical replay through `fdcare-ledger::replay::replay_at_anchor`.
        let reader = LedgerReader::new(WorldKind::Sim);
        let anchor = reader
            .snapshot_anchor(&mut store, &[CellId::Tape], &mut sink)
            .expect("snapshot anchor");

        let mut k1 = TapeProjectionKernel::new();
        let r1 = replay_at_anchor(
            &mut store,
            WorldKind::Sim,
            &anchor,
            &reader,
            &mut [&mut k1],
            &mut sink,
        )
        .expect("replay 1");

        let mut k2 = TapeProjectionKernel::new();
        let r2 = replay_at_anchor(
            &mut store,
            WorldKind::Sim,
            &anchor,
            &reader,
            &mut [&mut k2],
            &mut sink,
        )
        .expect("replay 2");

        verify_replay_match(&r1, &r2, &mut sink).expect("replays must be bit-identical");
        assert_eq!(r1.combined_digest, r2.combined_digest);
        assert_eq!(k1.entries.len(), 7);
        assert_eq!(k1.first_captures.len(), 7);
    }
}
