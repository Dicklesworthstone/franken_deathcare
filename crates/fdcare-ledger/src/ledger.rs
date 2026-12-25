//! Custody-cell `LedgerWriter`, BLAKE3 hash chain, CRC-32C framing, authenticated
//! `CommittedHead`, sans-I/O `Store`, recovery, quarantine, and dependency-closed
//! anchor reads (plan §12.3–§12.5, `FMT-LEDGER-1`, `BD-012`).
//!
//! # Layer law (S1)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero `serde`, zero `asupersync`, zero
//! direct OS I/O. All persistence flows strictly through [`Store`], accompanied here by
//! a deterministic fault-injecting [`InMemoryFaultStore`] for verification and testing.
//!
//! # Invariants enforced here
//!
//! - **INV-LEDGER-1:** Append-only, CRC-32C-framed, BLAKE3 hash-chained records; one
//!   exclusive writer per `(world, cell, epoch)`; monotonic contiguous `seq`; corrections
//!   append [`RecordKind::Supersede`] and never edit historic bytes.
//! - **INV-LEDGER-3:** `CELL-GYM` is unrepresentable in [`CellId`] and refused on parse
//!   or decode.
//! - **INV-LEDGER-4:** `Sim`, `Replay`, and `Shadow` segments never merge into a `Real`
//!   ledger, nor across distinct [`WorldKind`] lanes (`244 CrossWorldMerge`, exit 3).
//! - **INV-LEDGER-5:** No direct personal identifier enters the ledger or CAS outside a
//!   tenant vault (`215 PiiInRegister`, exit 7); pseudonymous operational metadata must
//!   carry a protected label, purpose, and retention class (`216 MetadataUnlabelled`, exit 7).
//! - **INV-LEDGER-6:** Publish executes in strict durability order (CAS durable ->
//!   segment bytes durable -> authenticated `CommittedHead` durable -> dir fsynced). On
//!   restart, only bytes strictly beyond the independently verified `CommittedHead` may
//!   be abandoned as an incomplete tail; any corruption or truncation inside the committed
//!   prefix quarantines the cell (`235 DigestMismatch`, exit 8) and preserves raw bytes
//!   untouched. Readers see only committed records at dependency-closed [`Anchor`]s
//!   (`232 DanglingReference`, exit 6).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fdcare_core::acts::{ActId, HumanRoleKey, ReservedActKind, RestoreReconciled};
use fdcare_core::ids::{AnchorEntry, AnchorRef, Digest32, TenantId, WorldKind, WorldRef};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::lift::hash::Blake3;

use crate::cas::{
    MAX_CAS_OBJECT_BYTES, MetadataContract, MetadataLabelFailure, compute_cas_digest,
    scan_for_direct_identifiers, validate_metadata_contract, verify_stored_cas_body,
};

/// Magic bytes for `FMT-LEDGER-1` segment headers (plan §12.4).
pub const SEGMENT_MAGIC: [u8; 4] = *b"FDLG";

/// Default segment rotation byte threshold (64 MiB, plan §12.4, BD-031).
pub const DEFAULT_SEGMENT_ROTATION_BYTES: usize = 64 * 1024 * 1024;

/// Sentinel sequence number in `OperationJournalEntry.reads` representing an empty cell
/// (no committed head yet at read time).
pub const SEQ_EMPTY_CELL: u64 = u64::MAX;

/// Magic bytes for `FMT-OPJ-1` operation journal entries in `CELL-OPJ` (ADR-LEDGER-07).
pub const FMT_OPJ_MAGIC: [u8; 4] = *b"FDOP";
/// Canonical version for `FMT-OPJ-1` (`N = 1`).
pub const FMT_OPJ_VERSION: u16 = 1;
/// Previous canonical version `N - 1` accepted by the `FMT-OPJ-1` reader (ADR-LEDGER-03).
pub const FMT_OPJ_VERSION_PREV: u16 = 0;

/// Canonical magic bytes for `FMT-ANCHOR-1` (`Anchor`, plan §12.4).
pub const FMT_ANCHOR_MAGIC: [u8; 4] = *b"FDAN";
/// Canonical version for `FMT-ANCHOR-1` (`N = 1`).
pub const FMT_ANCHOR_VERSION: u16 = 1;
/// Previous canonical version `N - 1` accepted by the `FMT-ANCHOR-1` reader (ADR-LEDGER-03).
pub const FMT_ANCHOR_VERSION_PREV: u16 = 0;
/// Maximum cell entries in one `FMT-ANCHOR-1` anchor (bounded allocation, ADR-LEDGER-03).
pub const MAX_ANCHOR_ENTRIES: usize = 64;

/// Magic bytes for canonical `RecordKind::Registration` payloads (INV-P4).
pub const FMT_REG_MAGIC: [u8; 4] = *b"FDRG";
/// Magic bytes for canonical `RecordKind::Resolution` payloads (INV-P4).
pub const FMT_RES_MAGIC: [u8; 4] = *b"FDRS";
/// Magic bytes for durable staged `PlannedOpEnvelope` CAS payloads.
const FMT_PLANNED_OP_MAGIC: [u8; 4] = *b"FDPE";

/// Domain tag for keyed BLAKE3 [`EpochHandover`] authentication MACs.
const EPOCH_HANDOVER_MAC_DOMAIN: &[u8] = b"FDCARE-FMT-LEDGER-1-HANDOVER-MAC\0";
/// Domain tag for deterministic [`OperationId`] and [`BudgetLeaseId`] derivations.
const OPERATION_ID_DOMAIN: &[u8] = b"FDCARE-FMT-OPJ-1-OP-ID\0";
const BUDGET_LEASE_DOMAIN: &[u8] = b"FDCARE-FMT-OPJ-1-BUDGET-LEASE\0";

/// Current `FMT-LEDGER-1` segment format version `N`.
///
/// Readers accept `N` (`2`) and `N - 1` (`1`) per `ADR-LEDGER-03`, and refuse `< N - 1`
/// or `>= N + 1`.
pub const SEGMENT_VERSION_CURRENT: u16 = 2;

/// Previous `FMT-LEDGER-1` segment format version `N - 1` still accepted by readers.
pub const SEGMENT_VERSION_PREV: u16 = 1;

/// Fixed canonical byte length of an encoded [`SegmentHeader`] (`4 + 2 + 1 + 8 = 15`).
pub const SEGMENT_HEADER_LEN: usize = 15;

/// Fixed canonical byte length of an encoded [`CommittedHead`] (`1 + 8 + 8 + 32 + 32 = 81`).
pub const COMMITTED_HEAD_LEN: usize = 81;

/// Maximum encoded record byte length inside one [`Frame`] (16 MiB, plan §12.4).
pub const MAX_FRAME_RECORD_LEN: u32 = 16 * 1024 * 1024;

/// Maximum cross-cell dependency entries per [`LedgerRecord`] (allocation bound, ADR-LEDGER-03).
pub const MAX_DEPS_PER_RECORD: usize = 4_096;

/// Maximum byte length of [`TimeEvidence::source`].
pub const MAX_TIME_SOURCE_LEN: usize = 256;

/// Canonical `prev` digest for the genesis record (`seq == 0`) of an epoch segment.
pub const GENESIS_PREV: Digest32 = Digest32::from_bytes([0u8; 32]);

/// Domain tag separating canonical [`LedgerRecord`] chain digests from raw CAS bodies.
const RECORD_DIGEST_DOMAIN: &[u8] = b"FDCARE-FMT-LEDGER-1-RECORD\0";

/// Domain tag for keyed BLAKE3 [`CommittedHead`] authentication MACs.
const COMMITTED_HEAD_MAC_DOMAIN: &[u8] = b"FDCARE-FMT-LEDGER-1-HEAD-MAC\0";

/// Reserved wire tag for `CELL-GYM` — always rejected in agent-reachable decoders (`INV-LEDGER-3`).
const SEALED_GYM_CELL_TAG: u8 = 0xFE;

// ============================================================================
// Pure-Rust CRC-32C (Castagnoli, reflected polynomial 0x82F63B78)
// ============================================================================

const fn build_crc32c_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0u8;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0x82F6_3B78;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32C_TABLE: [u32; 256] = build_crc32c_table();

/// Compute the RFC 3720 / iSCSI CRC-32C (Castagnoli) checksum of `bytes` (framing only).
#[must_use]
pub fn crc32c(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        let idx = usize::from(((crc ^ u32::from(b)) & 0xFF) as u8);
        crc = (crc >> 8) ^ CRC32C_TABLE[idx];
    }
    !crc
}

/// Constant-time 32-byte equality comparison for MAC verification.
fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

// ============================================================================
// CellId (INV-LEDGER-3: CELL-GYM is unrepresentable and refused on parse/decode)
// ============================================================================

/// Non-sealed ledger cell identifier (plan §12.3).
///
/// `CELL-GYM` is strictly sealer-only (`fdcare-sealer`, `INV-LEDGER-3`) and intentionally
/// omitted from this enum so agent-side code cannot name or open it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum CellId {
    Custody = 1,
    Case = 2,
    Site = 3,
    Reservation = 4,
    Space = 5,
    Contract = 6,
    Trust = 7,
    Market = 8,
    Claim = 9,
    Forecast = 10,
    Tape = 11,
    Quarantine = 12,
    Effect = 13,
    OperationJournal = 14,
    FaOutbox = 15,
}

impl CellId {
    /// Canonical plan cell identifier (e.g., `"CELL-CUST"`).
    #[must_use]
    pub const fn canonical_id(self) -> &'static str {
        match self {
            Self::Custody => "CELL-CUST",
            Self::Case => "CELL-CASE",
            Self::Site => "CELL-SITE",
            Self::Reservation => "CELL-RESV",
            Self::Space => "CELL-SPACE",
            Self::Contract => "CELL-CONTRACT",
            Self::Trust => "CELL-TRUST",
            Self::Market => "CELL-MARKET",
            Self::Claim => "CELL-CLAIM",
            Self::Forecast => "CELL-FCST",
            Self::Tape => "CELL-TAPE",
            Self::Quarantine => "CELL-QUAR",
            Self::Effect => "CELL-EFFECT",
            Self::OperationJournal => "CELL-OPJ",
            Self::FaOutbox => "CELL-FA-OUTBOX",
        }
    }

    /// Lowercase CLI slug used in `fdcare ledger verify --cell <slug>` fix hints.
    #[must_use]
    pub const fn cli_slug(self) -> &'static str {
        match self {
            Self::Custody => "custody",
            Self::Case => "case",
            Self::Site => "site",
            Self::Reservation => "reservation",
            Self::Space => "space",
            Self::Contract => "contract",
            Self::Trust => "trust",
            Self::Market => "market",
            Self::Claim => "claim",
            Self::Forecast => "forecast",
            Self::Tape => "tape",
            Self::Quarantine => "quarantine",
            Self::Effect => "effect",
            Self::OperationJournal => "opj",
            Self::FaOutbox => "fa-outbox",
        }
    }

    /// Canonical 1-byte wire tag.
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// Decode a canonical 1-byte wire tag, explicitly refusing `CELL-GYM` (`INV-LEDGER-3`).
    pub fn from_tag(tag: u8) -> Result<Self, LedgerRefusal> {
        match tag {
            1 => Ok(Self::Custody),
            2 => Ok(Self::Case),
            3 => Ok(Self::Site),
            4 => Ok(Self::Reservation),
            5 => Ok(Self::Space),
            6 => Ok(Self::Contract),
            7 => Ok(Self::Trust),
            8 => Ok(Self::Market),
            9 => Ok(Self::Claim),
            10 => Ok(Self::Forecast),
            11 => Ok(Self::Tape),
            12 => Ok(Self::Quarantine),
            13 => Ok(Self::Effect),
            14 => Ok(Self::OperationJournal),
            15 => Ok(Self::FaOutbox),
            SEALED_GYM_CELL_TAG => Err(LedgerRefusal::SealedCellForbidden {
                requested: "CELL-GYM".to_string(),
            }),
            other => Err(LedgerRefusal::InvalidInput {
                detail: format!("unknown CellId wire tag {other}"),
            }),
        }
    }

    /// Parse a cell name or CLI slug; explicitly refuses `CELL-GYM` (`INV-LEDGER-3`).
    pub fn parse(name: &str) -> Result<Self, LedgerRefusal> {
        let normalized = name.trim().to_ascii_uppercase();
        match normalized.as_str() {
            "CELL-CUST" | "CELL-CUSTODY" | "CUSTODY" | "CUST" => Ok(Self::Custody),
            "CELL-CASE" | "CASE" => Ok(Self::Case),
            "CELL-SITE" | "SITE" => Ok(Self::Site),
            "CELL-RESV" | "RESERVATION" | "RESV" => Ok(Self::Reservation),
            "CELL-SPACE" | "SPACE" => Ok(Self::Space),
            "CELL-CONTRACT" | "CONTRACT" => Ok(Self::Contract),
            "CELL-TRUST" | "TRUST" => Ok(Self::Trust),
            "CELL-MARKET" | "MARKET" => Ok(Self::Market),
            "CELL-CLAIM" | "CLAIM" => Ok(Self::Claim),
            "CELL-FCST" | "FORECAST" | "FCST" => Ok(Self::Forecast),
            "CELL-TAPE" | "TAPE" => Ok(Self::Tape),
            "CELL-QUAR" | "QUARANTINE" | "QUAR" => Ok(Self::Quarantine),
            "CELL-EFFECT" | "EFFECT" => Ok(Self::Effect),
            "CELL-OPJ" | "OPJ" => Ok(Self::OperationJournal),
            "CELL-FA-OUTBOX" | "FA-OUTBOX" => Ok(Self::FaOutbox),
            "CELL-GYM" | "GYM" => Err(LedgerRefusal::SealedCellForbidden {
                requested: name.trim().to_string(),
            }),
            _ => Err(LedgerRefusal::InvalidInput {
                detail: format!("unregistered ledger cell identifier: {name}"),
            }),
        }
    }
}

impl fmt::Display for CellId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.canonical_id())
    }
}

// ============================================================================
// Refusals (catalogue codes 175, 215, 216, 232, 235, 244 + operational guards)
// ============================================================================

/// Local refusal enum for `fdcare-ledger` (migrated onto `fdcare-core::refusal::Refusal`
/// by `BD-028`), preserving exact catalogue codes, exit codes, and actionable fix texts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LedgerRefusal {
    /// `FDCARE-REF-235` (`DigestMismatch`, exit `8`): corruption, MAC forgery, or torn
    /// committed prefix. Quarantines the cell; bytes are kept untouched for diagnosis.
    DigestMismatch {
        cell: CellId,
        detail: String,
        quarantined: bool,
    },
    /// `FDCARE-REF-232` (`DanglingReference`, exit `6`): dependency or anchor reference
    /// cannot be resolved to a verified committed record at the declared anchor.
    DanglingReference {
        cell: CellId,
        seq: u64,
        anchor_ref: String,
        detail: String,
    },
    /// `FDCARE-REF-244` (`CrossWorldMerge`, exit `3`): attempt to merge or append across
    /// distinct world lanes (`Sim`, `Replay`, `Shadow` never merge into `Real`, `INV-P3`).
    CrossWorldMerge {
        target: WorldKind,
        source: WorldKind,
    },
    /// `FDCARE-REF-175` (exit 7). Keep the verified source location, never the cohort token.
    CohortKeyPiiField { at: Option<(CellId, u64)> },
    /// `FDCARE-REF-215` (`PiiInRegister`, exit `7`): direct personal identifier detected
    /// in register or CAS payload (`INV-P10`, `INV-LEDGER-5`).
    PiiInRegister {
        cell: CellId,
        detector: &'static str,
    },
    /// `FDCARE-REF-216` (`MetadataUnlabelled`, exit `7`): pseudonymous operational metadata
    /// lacks a protected label, purpose, or retention class (`ADR-LEDGER-06`, `INV-ID-4`).
    MetadataUnlabelled {
        cell: CellId,
        reason: MetadataLabelFailure,
    },
    /// `FDCARE-REF-220` (`UnregisteredForecast`, exit `3`): resolution attempted for a question
    /// with no committed prior `Registration` record (`INV-P4`).
    UnregisteredForecast { question_id: String },
    /// `FDCARE-REF-221` (`RegisteredAfterAvailability`, exit `3`): registration timestamp does
    /// not strictly precede the resolution's availability cutoff lower bound (`INV-P4`).
    RegisteredAfterAvailability {
        question_id: String,
        registered_upper_us: i64,
        cutoff_lower_us: i64,
    },
    /// `FDCARE-REF-230` (`ForecastAmendmentForbidden`, exit `6`): attempted to edit, amend, or
    /// supersede an already-registered forecast (`INV-P4`; register a separate record instead).
    ForecastAmendmentForbidden {
        question_id: String,
        forecast_id: String,
    },
    /// `FDCARE-REF-231` (`StaleBasis`, exit `6`): read-version vector or dependency superseded
    /// before commit, or stale epoch fence (`ADR-LEDGER-07`, `INV-LEDGER-7`).
    StaleBasis { cell: CellId, detail: String },
    /// `FDCARE-REF-233` (`StaleAnchor`, exit `6`): anchor stale or store restored below a
    /// [`HighWaterWitness`] (recovery quarantine until performed `RestoreReconciled`, `INV-LEDGER-8`).
    StaleAnchor { detail: String },
    /// `FDCARE-REF-236` (`ReplayDivergence`, exit `8`): deterministic replay output digest
    /// diverged from expected digest (`INV-DET-1`), naming the first diverging kernel and class.
    ReplayDivergence {
        kernel_id: String,
        class: DeterminismClass,
        expected: Digest32,
        actual: Digest32,
    },
    /// `FDCARE-REF-243` (`ProjectionAsAuthority`, exit `3`): rebuildable projection consulted
    /// directly as truth instead of citing a committed ledger record and high-water mark (`INV-LEDGER-2`).
    ProjectionAsAuthority {
        projection_name: String,
        detail: String,
    },
    /// Competing or fenced writer attempted to write a cell epoch already held by another
    /// active writer (`INV-LEDGER-1`).
    WriterConflict {
        cell: CellId,
        epoch: u64,
        detail: String,
    },
    /// Non-contiguous or reused sequence number (`INV-LEDGER-1`).
    SequenceViolation {
        cell: CellId,
        expected: u64,
        got: u64,
    },
    /// Frame record exceeds 16 MiB ceiling or is empty (`FMT-LEDGER-1`).
    OversizeFrame { len: u32, max: u32 },
    /// Segment header version outside supported window `[N - 1, N]` (`ADR-LEDGER-03`).
    UnsupportedSegmentVersion {
        found: u16,
        min_supported: u16,
        max_supported: u16,
    },
    /// Attempt to open or decode `CELL-GYM` from agent-reachable code (`INV-LEDGER-3`).
    SealedCellForbidden { requested: String },
    /// Underlying [`Store`] durability or I/O failure.
    StoreIo { op: &'static str, detail: String },
    /// Malformed request or canonical decode input.
    InvalidInput { detail: String },
}

impl LedgerRefusal {
    /// Catalogue numeric refusal code (`175`, `215`, `216`, `220`, `221`, `230`, `231`, `232`, `233`,
    /// `235`, `236`, `243`, `244`, `248`, `618`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::UnregisteredForecast { .. } => 220,
            Self::RegisteredAfterAvailability { .. } => 221,
            Self::ForecastAmendmentForbidden { .. } => 230,
            Self::StaleBasis { .. }
            | Self::WriterConflict { .. }
            | Self::SequenceViolation { .. } => 231,
            Self::DanglingReference { .. } => 232,
            Self::StaleAnchor { .. } => 233,
            Self::DigestMismatch { .. }
            | Self::UnsupportedSegmentVersion { .. }
            | Self::StoreIo { .. } => 235,
            Self::ReplayDivergence { .. } => 236,
            Self::ProjectionAsAuthority { .. } => 243,
            Self::CrossWorldMerge { .. } => 244,
            Self::CohortKeyPiiField { .. } => 175,
            Self::PiiInRegister { .. } => 215,
            Self::MetadataUnlabelled { .. } => 216,
            Self::OversizeFrame { .. } | Self::InvalidInput { .. } => 248,
            Self::SealedCellForbidden { .. } => 618,
        }
    }

    /// Canonical refusal name matching plan §11.4 / §12.5 / App. I.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::UnregisteredForecast { .. } => "UnregisteredForecast",
            Self::RegisteredAfterAvailability { .. } => "RegisteredAfterAvailability",
            Self::ForecastAmendmentForbidden { .. } => "ForecastAmendmentForbidden",
            Self::StaleBasis { .. } => "StaleBasis",
            Self::StaleAnchor { .. } => "StaleAnchor",
            Self::DigestMismatch { .. } => "DigestMismatch",
            Self::ReplayDivergence { .. } => "ReplayDivergence",
            Self::ProjectionAsAuthority { .. } => "ProjectionAsAuthority",
            Self::DanglingReference { .. } => "DanglingReference",
            Self::CrossWorldMerge { .. } => "CrossWorldMerge",
            Self::CohortKeyPiiField { .. } => "CohortKeyPiiField",
            Self::PiiInRegister { .. } => "PiiInRegister",
            Self::MetadataUnlabelled { .. } => "MetadataUnlabelled",
            Self::WriterConflict { .. } => "WriterConflict",
            Self::SequenceViolation { .. } => "SequenceViolation",
            Self::OversizeFrame { .. } => "OversizeFrame",
            Self::UnsupportedSegmentVersion { .. } => "UnsupportedSegmentVersion",
            Self::SealedCellForbidden { .. } => "SealedCellForbidden",
            Self::StoreIo { .. } => "StoreIo",
            Self::InvalidInput { .. } => "InvalidInput",
        }
    }

    /// CLI exit code matching plan §11.4 / §12.5 (`8`, `6`, `3`, `7`).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::DigestMismatch { .. }
            | Self::ReplayDivergence { .. }
            | Self::UnsupportedSegmentVersion { .. }
            | Self::StoreIo { .. } => 8,
            Self::ForecastAmendmentForbidden { .. }
            | Self::StaleBasis { .. }
            | Self::DanglingReference { .. }
            | Self::StaleAnchor { .. }
            | Self::WriterConflict { .. }
            | Self::SequenceViolation { .. } => 6,
            Self::UnregisteredForecast { .. }
            | Self::RegisteredAfterAvailability { .. }
            | Self::ProjectionAsAuthority { .. }
            | Self::CrossWorldMerge { .. }
            | Self::OversizeFrame { .. }
            | Self::InvalidInput { .. } => 3,
            Self::CohortKeyPiiField { .. }
            | Self::PiiInRegister { .. }
            | Self::MetadataUnlabelled { .. }
            | Self::SealedCellForbidden { .. } => 7,
        }
    }

    /// Actionable catalogue fix text (never empty, never contains personal data).
    #[must_use]
    pub fn fix(&self) -> String {
        match self {
            Self::UnregisteredForecast { question_id } => format!(
                "`fdcare forecast register …`; past outputs stay `Uncalibrated` (question={question_id})"
            ),
            Self::RegisteredAfterAvailability {
                question_id,
                registered_upper_us,
                cutoff_lower_us,
            } => format!(
                "register before the next release (shown: question={question_id}, registered_upper_us={registered_upper_us} >= cutoff_lower_us={cutoff_lower_us})"
            ),
            Self::ForecastAmendmentForbidden {
                question_id,
                forecast_id,
            } => format!(
                "register a separate record on the same question (question={question_id}, forecast={forecast_id})"
            ),
            Self::StaleBasis { cell, detail } => format!(
                "recompute at a fresh anchor; superseded dependency {}: {detail}",
                cell.canonical_id()
            ),
            Self::StaleAnchor { detail } => {
                format!("`fdcare ledger head` ({detail})")
            }
            Self::ReplayDivergence {
                kernel_id,
                class,
                expected,
                actual,
            } => format!(
                "first diverging kernel '{kernel_id}' (class {class}); expected {expected} actual {actual}"
            ),
            Self::ProjectionAsAuthority {
                projection_name, ..
            } => {
                format!("cite the ledger record and high-water mark (projection={projection_name})")
            }
            Self::DigestMismatch { cell, .. } => {
                format!(
                    "never repaired in place; fdcare ledger verify --cell {}",
                    cell.cli_slug()
                )
            }
            Self::DanglingReference {
                cell,
                seq,
                anchor_ref,
                ..
            } => format!(
                "unresolvable reference {}#{seq} at anchor {anchor_ref}; refresh to a dependency-closed anchor",
                cell.canonical_id()
            ),
            Self::CrossWorldMerge { .. } => "worlds never merge (INV-P3)".to_string(),
            Self::CohortKeyPiiField { at } => {
                let location = at.map_or_else(String::new, |(cell, seq)| {
                    format!(" ({}#{seq})", cell.canonical_id())
                });
                format!("use only approved aggregate contract cohorts{location} (INV-PN-5)")
            }
            Self::PiiInRegister { .. } => {
                "write the TenantDecedentKey only; personal data stay in the tenant vault (INV-P10)"
                    .to_string()
            }
            Self::MetadataUnlabelled { .. } => {
                "attach the protected label, purpose and retention class (ADR-LEDGER-06)"
                    .to_string()
            }
            Self::WriterConflict { cell, epoch, .. } => format!(
                "one writer per cell per epoch ({} epoch {epoch}); close or fence the active writer",
                cell.canonical_id()
            ),
            Self::SequenceViolation {
                cell,
                expected,
                got,
            } => format!(
                "append {} at contiguous seq {expected} (got {got}); use RecordKind::Supersede for corrections",
                cell.canonical_id()
            ),
            Self::OversizeFrame { len, max } => {
                format!("frame record byte length {len} outside 1..={max} (16 MiB ceiling)")
            }
            Self::UnsupportedSegmentVersion {
                found,
                min_supported,
                max_supported,
            } => format!(
                "segment version {found} outside supported range {min_supported}..={max_supported} (ADR-LEDGER-03)"
            ),
            Self::SealedCellForbidden { .. } => {
                "CELL-GYM is sealer-only and unreachable from the agent account (INV-LEDGER-3)"
                    .to_string()
            }
            Self::StoreIo { op, .. } => {
                format!("underlying store operation `{op}` failed; run recovery before retrying")
            }
            Self::InvalidInput { .. } => {
                "supply valid canonical FMT-LEDGER-1 record fields".to_string()
            }
        }
    }
}

impl fmt::Display for LedgerRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} {} (exit {}): fix={}",
            self.code(),
            self.name(),
            self.exit_code(),
            self.fix()
        )
    }
}

impl std::error::Error for LedgerRefusal {}

// ============================================================================
// Structured Non-PII Trace Sink (sans-I/O decision logging)
// ============================================================================

/// Structured decision-point log entry carrying only ids, digests, and refusal codes
/// (zero personal data, `INV-P10`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LedgerTraceEvent {
    pub event: &'static str,
    pub world: WorldKind,
    pub cell: CellId,
    pub epoch: u64,
    pub seq: Option<u64>,
    pub digest: Option<Digest32>,
    pub body: Option<Digest32>,
    pub refusal_code: Option<u16>,
    pub exit_code: Option<u8>,
    pub detail: String,
}

impl LedgerTraceEvent {
    /// Render as one deterministic single-line JSONL object (hand-written, zero serde).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("{\"event\":\"");
        push_json_escaped(&mut out, self.event);
        out.push_str("\",\"world\":\"");
        out.push_str(world_kind_label(self.world));
        out.push_str("\",\"cell\":\"");
        out.push_str(self.cell.canonical_id());
        out.push_str("\",\"epoch\":");
        out.push_str(&self.epoch.to_string());
        out.push_str(",\"seq\":");
        match self.seq {
            Some(s) => out.push_str(&s.to_string()),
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
        out.push_str(",\"body\":");
        match self.body {
            Some(b) => {
                out.push('"');
                out.push_str(&b.to_hex());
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

fn world_kind_label(world: WorldKind) -> &'static str {
    match world {
        WorldKind::Sim => "Sim",
        WorldKind::Replay => "Replay",
        WorldKind::Shadow => "Shadow",
        WorldKind::Real => "Real",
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
                let byte = c as u8;
                const HEX: &[u8; 16] = b"0123456789abcdef";
                out.push(HEX[usize::from(byte >> 4)] as char);
                out.push(HEX[usize::from(byte & 0x0F)] as char);
            }
            c => out.push(c),
        }
    }
}

/// Sink for structured ledger decision-point events.
pub trait TraceSink {
    fn emit(&mut self, event: LedgerTraceEvent);
}

/// Discard sink for callers that do not need captured trace events.
#[derive(Clone, Copy, Default, Debug)]
pub struct NoopTraceSink;

impl TraceSink for NoopTraceSink {
    fn emit(&mut self, _event: LedgerTraceEvent) {}
}

/// In-memory structured event collector for tests and diagnostics.
#[derive(Clone, Default, Debug)]
pub struct VecTraceSink {
    pub events: Vec<LedgerTraceEvent>,
}

impl VecTraceSink {
    #[must_use]
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }
}

impl TraceSink for VecTraceSink {
    fn emit(&mut self, event: LedgerTraceEvent) {
        self.events.push(event);
    }
}

// ============================================================================
// Hand-Written Little-Endian Binary Codec Helpers (ADR-LEDGER-03, zero serde)
// ============================================================================

fn encode_u32(v: u32, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_u64(v: u64, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_i64(v: i64, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn decode_u8(input: &[u8]) -> Result<(u8, &[u8]), LedgerRefusal> {
    let (&first, rest) = input
        .split_first()
        .ok_or_else(|| LedgerRefusal::InvalidInput {
            detail: "unexpected EOF reading u8".to_string(),
        })?;
    Ok((first, rest))
}

fn decode_u16(input: &[u8]) -> Result<(u16, &[u8]), LedgerRefusal> {
    if input.len() < 2 {
        return Err(LedgerRefusal::InvalidInput {
            detail: "unexpected EOF reading u16".to_string(),
        });
    }
    Ok((u16::from_le_bytes([input[0], input[1]]), &input[2..]))
}

fn decode_u32(input: &[u8]) -> Result<(u32, &[u8]), LedgerRefusal> {
    if input.len() < 4 {
        return Err(LedgerRefusal::InvalidInput {
            detail: "unexpected EOF reading u32".to_string(),
        });
    }
    Ok((
        u32::from_le_bytes([input[0], input[1], input[2], input[3]]),
        &input[4..],
    ))
}

fn decode_u64(input: &[u8]) -> Result<(u64, &[u8]), LedgerRefusal> {
    if input.len() < 8 {
        return Err(LedgerRefusal::InvalidInput {
            detail: "unexpected EOF reading u64".to_string(),
        });
    }
    Ok((
        u64::from_le_bytes([
            input[0], input[1], input[2], input[3], input[4], input[5], input[6], input[7],
        ]),
        &input[8..],
    ))
}

fn decode_i64(input: &[u8]) -> Result<(i64, &[u8]), LedgerRefusal> {
    if input.len() < 8 {
        return Err(LedgerRefusal::InvalidInput {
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

fn decode_digest32(input: &[u8]) -> Result<(Digest32, &[u8]), LedgerRefusal> {
    if input.len() < 32 {
        return Err(LedgerRefusal::InvalidInput {
            detail: "unexpected EOF reading Digest32".to_string(),
        });
    }
    let mut buf = [0u8; 32];
    buf.copy_from_slice(&input[..32]);
    Ok((Digest32::from_bytes(buf), &input[32..]))
}

fn world_kind_tag(world: WorldKind) -> u8 {
    match world {
        WorldKind::Sim => 0,
        WorldKind::Replay => 1,
        WorldKind::Shadow => 2,
        WorldKind::Real => 3,
    }
}

// ============================================================================
// §12.4 Core Ledger Formats (FMT-LEDGER-1)
// ============================================================================

/// Kind of record committed to a ledger cell (exact 7 variants from plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum RecordKind {
    ClaimCommit = 1,
    Supersede = 2,
    Registration = 3,
    Resolution = 4,
    TapeEntry = 5,
    HumanAct = 6,
    Witness = 7,
}

impl RecordKind {
    const fn needs_forecast_check(self) -> bool {
        matches!(
            self,
            Self::Registration | Self::Resolution | Self::Supersede
        )
    }

    /// Canonical 1-byte wire tag.
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// Decode a 1-byte wire tag into [`RecordKind`].
    pub fn from_tag(tag: u8) -> Result<Self, LedgerRefusal> {
        match tag {
            1 => Ok(Self::ClaimCommit),
            2 => Ok(Self::Supersede),
            3 => Ok(Self::Registration),
            4 => Ok(Self::Resolution),
            5 => Ok(Self::TapeEntry),
            6 => Ok(Self::HumanAct),
            7 => Ok(Self::Witness),
            other => Err(LedgerRefusal::InvalidInput {
                detail: format!("unknown RecordKind tag {other}"),
            }),
        }
    }
}

/// Time provenance evidence carried alongside a record timestamp (plan §12.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TimeEvidence {
    pub source: String,
    pub offset_bound_us: u64,
}

impl TimeEvidence {
    /// Construct validated time evidence (`source` non-empty, `<= 256` bytes, no ASCII controls).
    pub fn new(source: impl Into<String>, offset_bound_us: u64) -> Result<Self, LedgerRefusal> {
        let source = source.into();
        validate_time_source(&source)?;
        Ok(Self {
            source,
            offset_bound_us,
        })
    }
}

fn validate_time_source(source: &str) -> Result<(), LedgerRefusal> {
    if source.is_empty() || source.len() > MAX_TIME_SOURCE_LEN {
        return Err(LedgerRefusal::InvalidInput {
            detail: format!(
                "TimeEvidence.source length {} outside 1..={MAX_TIME_SOURCE_LEN}",
                source.len()
            ),
        });
    }
    if source.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(LedgerRefusal::InvalidInput {
            detail: "TimeEvidence.source cannot contain ASCII control characters".to_string(),
        });
    }
    Ok(())
}

/// Timestamp with time-evidence bounds (aligned with S0 `DcInstant` microseconds, §12.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RecordTime {
    pub instant_us: i64,
    pub evidence: TimeEvidence,
}

impl RecordTime {
    /// Latest possible recording time. Widen both operands before adding so
    /// even a full-width uncertainty can never wrap into the visible past.
    #[must_use]
    pub fn upper_bound_us(&self) -> i128 {
        i128::from(self.instant_us) + i128::from(self.evidence.offset_bound_us)
    }

    /// Construct a validated `RecordTime`.
    pub fn new(
        instant_us: i64,
        source: impl Into<String>,
        offset_bound_us: u64,
    ) -> Result<Self, LedgerRefusal> {
        Ok(Self {
            instant_us,
            evidence: TimeEvidence::new(source, offset_bound_us)?,
        })
    }
}

/// One append-only ledger record inside a segment frame (`FMT-LEDGER-1`, plan §12.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LedgerRecord {
    pub cell: CellId,
    pub epoch: u64,
    pub seq: u64,
    pub prev: Digest32,
    pub body: Digest32,
    pub kind: RecordKind,
    pub deps: Vec<(CellId, u64)>,
    pub recorded: RecordTime,
}

impl LedgerRecord {
    /// Append canonical little-endian `FMT-LEDGER-1` bytes to `out`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), LedgerRefusal> {
        if self.deps.len() > MAX_DEPS_PER_RECORD {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "deps length {} exceeds max {MAX_DEPS_PER_RECORD}",
                    self.deps.len()
                ),
            });
        }
        validate_time_source(&self.recorded.evidence.source)?;

        let deps_len = u32::try_from(self.deps.len()).map_err(|_| LedgerRefusal::InvalidInput {
            detail: "deps length exceeds u32::MAX".to_string(),
        })?;
        let src_len = u32::try_from(self.recorded.evidence.source.len()).map_err(|_| {
            LedgerRefusal::InvalidInput {
                detail: "TimeEvidence.source length exceeds u32::MAX".to_string(),
            }
        })?;

        out.push(self.cell.tag());
        encode_u64(self.epoch, out);
        encode_u64(self.seq, out);
        self.prev.encode_canonical(out);
        self.body.encode_canonical(out);
        out.push(self.kind.tag());
        encode_u32(deps_len, out);
        for &(dep_cell, dep_seq) in &self.deps {
            out.push(dep_cell.tag());
            encode_u64(dep_seq, out);
        }
        encode_i64(self.recorded.instant_us, out);
        encode_u32(src_len, out);
        out.extend_from_slice(self.recorded.evidence.source.as_bytes());
        encode_u64(self.recorded.evidence.offset_bound_us, out);
        Ok(())
    }

    /// Encode to a standalone canonical `FMT-LEDGER-1` byte vector.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, LedgerRefusal> {
        let mut out = Vec::with_capacity(128 + self.deps.len() * 9);
        self.encode_canonical(&mut out)?;
        Ok(out)
    }

    /// Decode canonical `FMT-LEDGER-1` bytes, rejecting truncated or trailing bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        let (cell_tag, rest) = decode_u8(input)?;
        let cell = CellId::from_tag(cell_tag)?;
        let (epoch, rest) = decode_u64(rest)?;
        let (seq, rest) = decode_u64(rest)?;
        let (prev, rest) = decode_digest32(rest)?;
        let (body, rest) = decode_digest32(rest)?;
        let (kind_tag, rest) = decode_u8(rest)?;
        let kind = RecordKind::from_tag(kind_tag)?;
        let (deps_len_u32, mut rest) = decode_u32(rest)?;
        let deps_len = usize::try_from(deps_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
            detail: "deps length overflows usize".to_string(),
        })?;
        if deps_len > MAX_DEPS_PER_RECORD {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("deps length {deps_len} exceeds max {MAX_DEPS_PER_RECORD}"),
            });
        }
        let mut deps = Vec::with_capacity(deps_len);
        for _ in 0..deps_len {
            let (dep_cell_tag, next) = decode_u8(rest)?;
            let dep_cell = CellId::from_tag(dep_cell_tag)?;
            let (dep_seq, next) = decode_u64(next)?;
            deps.push((dep_cell, dep_seq));
            rest = next;
        }
        let (instant_us, rest) = decode_i64(rest)?;
        let (src_len_u32, rest) = decode_u32(rest)?;
        let src_len = usize::try_from(src_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
            detail: "source length overflows usize".to_string(),
        })?;
        if src_len == 0 || src_len > MAX_TIME_SOURCE_LEN {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "TimeEvidence.source length {src_len} outside 1..={MAX_TIME_SOURCE_LEN}"
                ),
            });
        }
        if rest.len() < src_len {
            return Err(LedgerRefusal::InvalidInput {
                detail: "unexpected EOF reading TimeEvidence.source".to_string(),
            });
        }
        let source = std::str::from_utf8(&rest[..src_len])
            .map_err(|_| LedgerRefusal::InvalidInput {
                detail: "invalid UTF-8 in TimeEvidence.source".to_string(),
            })?
            .to_string();
        validate_time_source(&source)?;
        let (offset_bound_us, rest) = decode_u64(&rest[src_len..])?;
        if !rest.is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("{} unexpected trailing byte(s) in LedgerRecord", rest.len()),
            });
        }

        Ok(Self {
            cell,
            epoch,
            seq,
            prev,
            body,
            kind,
            deps,
            recorded: RecordTime {
                instant_us,
                evidence: TimeEvidence {
                    source,
                    offset_bound_us,
                },
            },
        })
    }

    /// Compute the canonical domain-separated BLAKE3 chain digest of this record.
    pub fn digest(&self) -> Result<Digest32, LedgerRefusal> {
        let bytes = self.to_canonical_bytes()?;
        Ok(record_bytes_digest(&bytes))
    }
}

/// Compute the canonical domain-separated BLAKE3 digest of encoded `LedgerRecord` bytes
/// using lifted `L-01` (`fdcare_core::lift::hash::Blake3`).
#[must_use]
pub fn record_bytes_digest(record_bytes: &[u8]) -> Digest32 {
    let mut hasher = Blake3::new();
    hasher.update(RECORD_DIGEST_DOMAIN);
    hasher.update(record_bytes);
    Digest32::from_bytes(hasher.finalize().0)
}

/// Segment file header (`FMT-LEDGER-1`, plan §12.4).
///
/// Readers accept version `N` (`2`) and `N - 1` (`1`) per `ADR-LEDGER-03`, and refuse
/// any version `< N - 1` or `>= N + 1`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SegmentHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub cell: CellId,
    pub epoch: u64,
}

impl SegmentHeader {
    /// Construct a header at the current version `N` (`SEGMENT_VERSION_CURRENT`).
    #[must_use]
    pub const fn new(cell: CellId, epoch: u64) -> Self {
        Self {
            magic: SEGMENT_MAGIC,
            version: SEGMENT_VERSION_CURRENT,
            cell,
            epoch,
        }
    }

    /// Construct a header with an explicit version (e.g., `N - 1` compatibility fixtures).
    #[must_use]
    pub const fn with_version(version: u16, cell: CellId, epoch: u64) -> Self {
        Self {
            magic: SEGMENT_MAGIC,
            version,
            cell,
            epoch,
        }
    }

    /// Encode into the fixed 15-byte little-endian canonical header.
    #[must_use]
    pub fn to_canonical_bytes(&self) -> [u8; SEGMENT_HEADER_LEN] {
        let mut buf = [0u8; SEGMENT_HEADER_LEN];
        buf[0..4].copy_from_slice(&self.magic);
        buf[4..6].copy_from_slice(&self.version.to_le_bytes());
        buf[6] = self.cell.tag();
        buf[7..15].copy_from_slice(&self.epoch.to_le_bytes());
        buf
    }

    /// Append canonical header bytes to `out`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_canonical_bytes());
    }

    /// Decode a segment header, accepting versions `N - 1..=N` and refusing all others.
    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), LedgerRefusal> {
        if input.len() < SEGMENT_HEADER_LEN {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "truncated SegmentHeader: need {SEGMENT_HEADER_LEN} bytes, got {}",
                    input.len()
                ),
            });
        }
        let magic = [input[0], input[1], input[2], input[3]];
        if magic != SEGMENT_MAGIC {
            return Err(LedgerRefusal::InvalidInput {
                detail: "invalid SegmentHeader magic bytes (expected FDLG)".to_string(),
            });
        }
        let (version, rest) = decode_u16(&input[4..])?;
        if !(SEGMENT_VERSION_PREV..=SEGMENT_VERSION_CURRENT).contains(&version) {
            return Err(LedgerRefusal::UnsupportedSegmentVersion {
                found: version,
                min_supported: SEGMENT_VERSION_PREV,
                max_supported: SEGMENT_VERSION_CURRENT,
            });
        }
        let (cell_tag, rest) = decode_u8(rest)?;
        let cell = CellId::from_tag(cell_tag)?;
        let (epoch, rest) = decode_u64(rest)?;
        Ok((
            Self {
                magic,
                version,
                cell,
                epoch,
            },
            rest,
        ))
    }
}

/// Specific frame decoding failure distinguishing truncation, oversize, and CRC mismatch.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FrameDecodeError {
    TruncatedLength,
    ZeroLength,
    Oversize { len: u32, max: u32 },
    TruncatedPayload { declared: u32, available: usize },
    CrcMismatch { expected: u32, actual: u32 },
}

impl fmt::Display for FrameDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedLength => f.write_str("truncated 4-byte frame length"),
            Self::ZeroLength => f.write_str("zero-length frame record"),
            Self::Oversize { len, max } => {
                write!(f, "frame length {len} exceeds 16 MiB ceiling ({max})")
            }
            Self::TruncatedPayload {
                declared,
                available,
            } => write!(
                f,
                "truncated frame body/crc: declared {declared} bytes (+ 4 crc), available {available}"
            ),
            Self::CrcMismatch { expected, actual } => write!(
                f,
                "CRC-32C mismatch: header crc 0x{expected:08x} != computed 0x{actual:08x}"
            ),
        }
    }
}

/// Length-prefixed, CRC-32C-framed segment record (`FMT-LEDGER-1`, plan §12.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frame {
    pub len: u32,
    pub record: Vec<u8>,
    pub crc32c: u32,
}

impl Frame {
    /// Wrap canonical `record` bytes into a [`Frame`], enforcing `1..=16 MiB`.
    pub fn from_record_bytes(record: Vec<u8>) -> Result<Self, LedgerRefusal> {
        let len = u32::try_from(record.len()).map_err(|_| LedgerRefusal::OversizeFrame {
            len: u32::MAX,
            max: MAX_FRAME_RECORD_LEN,
        })?;
        if len == 0 || len > MAX_FRAME_RECORD_LEN {
            return Err(LedgerRefusal::OversizeFrame {
                len,
                max: MAX_FRAME_RECORD_LEN,
            });
        }
        let checksum = crc32c(&record);
        Ok(Self {
            len,
            record,
            crc32c: checksum,
        })
    }

    /// Encode this frame as `len(u32 LE) || record || crc32c(u32 LE)`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), LedgerRefusal> {
        let actual_len =
            u32::try_from(self.record.len()).map_err(|_| LedgerRefusal::OversizeFrame {
                len: u32::MAX,
                max: MAX_FRAME_RECORD_LEN,
            })?;
        if actual_len != self.len || self.len == 0 || self.len > MAX_FRAME_RECORD_LEN {
            return Err(LedgerRefusal::OversizeFrame {
                len: actual_len,
                max: MAX_FRAME_RECORD_LEN,
            });
        }
        encode_u32(self.len, out);
        out.extend_from_slice(&self.record);
        encode_u32(self.crc32c, out);
        Ok(())
    }

    /// Encode to a standalone byte vector.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, LedgerRefusal> {
        let mut out = Vec::with_capacity(self.record.len().saturating_add(8));
        self.encode_canonical(&mut out)?;
        Ok(out)
    }

    /// Decode the next frame from `input`, returning `(frame, wire_bytes_consumed, remainder)`.
    pub fn decode_next(input: &[u8]) -> Result<(Self, usize, &[u8]), FrameDecodeError> {
        if input.len() < 4 {
            return Err(FrameDecodeError::TruncatedLength);
        }
        let len = u32::from_le_bytes([input[0], input[1], input[2], input[3]]);
        if len == 0 {
            return Err(FrameDecodeError::ZeroLength);
        }
        if len > MAX_FRAME_RECORD_LEN {
            return Err(FrameDecodeError::Oversize {
                len,
                max: MAX_FRAME_RECORD_LEN,
            });
        }
        let len_usize = usize::try_from(len).map_err(|_| FrameDecodeError::Oversize {
            len,
            max: MAX_FRAME_RECORD_LEN,
        })?;
        let needed_after_len = len_usize.checked_add(4).ok_or(FrameDecodeError::Oversize {
            len,
            max: MAX_FRAME_RECORD_LEN,
        })?;
        let remaining = &input[4..];
        if remaining.len() < needed_after_len {
            return Err(FrameDecodeError::TruncatedPayload {
                declared: len,
                available: remaining.len(),
            });
        }
        let record_slice = &remaining[..len_usize];
        let crc_bytes = &remaining[len_usize..len_usize + 4];
        let expected_crc =
            u32::from_le_bytes([crc_bytes[0], crc_bytes[1], crc_bytes[2], crc_bytes[3]]);
        let actual_crc = crc32c(record_slice);
        if actual_crc != expected_crc {
            return Err(FrameDecodeError::CrcMismatch {
                expected: expected_crc,
                actual: actual_crc,
            });
        }
        let consumed = 4 + needed_after_len;
        Ok((
            Self {
                len,
                record: record_slice.to_vec(),
                crc32c: expected_crc,
            },
            consumed,
            &input[consumed..],
        ))
    }
}

/// 32-byte keyed BLAKE3 authentication tag for [`CommittedHead`] (plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag([u8; 32]);

impl Tag {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    #[must_use]
    pub fn to_hex(&self) -> String {
        Digest32::from_bytes(self.0).to_hex()
    }
}

impl fmt::Debug for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tag({})", self.to_hex())
    }
}

/// Per-cell 32-byte MAC key kept outside every segment file (plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CellMacKey([u8; 32]);

impl CellMacKey {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Derive a deterministic per-cell key for synthetic/test stores from a root seed.
    #[must_use]
    pub fn derive_for_test(seed: &[u8], world: WorldKind, cell: CellId) -> Self {
        let mut hasher = Blake3::new();
        hasher.update(b"FDCARE-TEST-CELL-MAC-KEY-V1\0");
        hasher.update(seed);
        hasher.update(&[world_kind_tag(world), cell.tag()]);
        Self(hasher.finalize().0)
    }
}

impl fmt::Debug for CellMacKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CellMacKey([REDACTED])")
    }
}

/// Durable, MAC-authenticated head pointer for a ledger cell (`FMT-LEDGER-1`, plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CommittedHead {
    pub cell: CellId,
    pub epoch: u64,
    pub seq: u64,
    pub digest: Digest32,
    pub mac: Tag,
}

impl CommittedHead {
    /// Compute the keyed BLAKE3 MAC over `(world, cell, epoch, seq, digest)`.
    #[must_use]
    pub fn compute_mac(
        key: &CellMacKey,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        seq: u64,
        digest: Digest32,
    ) -> Tag {
        let mut msg = Vec::with_capacity(COMMITTED_HEAD_MAC_DOMAIN.len() + 1 + 1 + 8 + 8 + 32);
        msg.extend_from_slice(COMMITTED_HEAD_MAC_DOMAIN);
        msg.push(world_kind_tag(world));
        msg.push(cell.tag());
        encode_u64(epoch, &mut msg);
        encode_u64(seq, &mut msg);
        digest.encode_canonical(&mut msg);
        let mac = Digest32::blake3_keyed(key.as_bytes(), &msg);
        Tag::from_bytes(mac.into_bytes())
    }

    /// Construct a freshly MAC-authenticated `CommittedHead`.
    #[must_use]
    pub fn new_authenticated(
        key: &CellMacKey,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        seq: u64,
        digest: Digest32,
    ) -> Self {
        let mac = Self::compute_mac(key, world, cell, epoch, seq, digest);
        Self {
            cell,
            epoch,
            seq,
            digest,
            mac,
        }
    }

    /// Verify this head's MAC in constant time under `key` and `world`.
    #[must_use]
    pub fn verify_mac(&self, key: &CellMacKey, world: WorldKind) -> bool {
        let expected = Self::compute_mac(key, world, self.cell, self.epoch, self.seq, self.digest);
        ct_eq_32(self.mac.as_bytes(), expected.as_bytes())
    }

    /// Encode to canonical 81-byte little-endian representation.
    #[must_use]
    pub fn to_canonical_bytes(&self) -> [u8; COMMITTED_HEAD_LEN] {
        let mut buf = [0u8; COMMITTED_HEAD_LEN];
        buf[0] = self.cell.tag();
        buf[1..9].copy_from_slice(&self.epoch.to_le_bytes());
        buf[9..17].copy_from_slice(&self.seq.to_le_bytes());
        buf[17..49].copy_from_slice(self.digest.as_bytes());
        buf[49..81].copy_from_slice(self.mac.as_bytes());
        buf
    }

    /// Decode from canonical 81-byte little-endian bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        if input.len() != COMMITTED_HEAD_LEN {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "CommittedHead length {} != expected {COMMITTED_HEAD_LEN}",
                    input.len()
                ),
            });
        }
        let cell = CellId::from_tag(input[0])?;
        let (epoch, rest) = decode_u64(&input[1..])?;
        let (seq, rest) = decode_u64(rest)?;
        let (digest, rest) = decode_digest32(rest)?;
        let (mac_d, _) = decode_digest32(rest)?;
        Ok(Self {
            cell,
            epoch,
            seq,
            digest,
            mac: Tag::from_bytes(mac_d.into_bytes()),
        })
    }
}

/// Dependency-closed vector of cell high-water marks (`FMT-ANCHOR-1`, plan §12.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Anchor(pub Vec<(CellId, u64, Digest32)>);

impl Anchor {
    /// Return the high-water mark `(seq, digest)` for `cell`, if present in this anchor.
    #[must_use]
    pub fn hwm(&self, cell: CellId) -> Option<(u64, Digest32)> {
        self.0
            .iter()
            .find(|(c, _, _)| *c == cell)
            .map(|&(_, seq, digest)| (seq, digest))
    }

    /// Compute the canonical S0 [`AnchorRef`] digest matching `FMT-ANCHOR-1` in `fdcare-core::ids`.
    pub fn to_anchor_ref(&self) -> Result<AnchorRef, LedgerRefusal> {
        let mut sorted = self.0.clone();
        sorted.sort_by_key(|(c, seq, _)| (*c, *seq));
        let mut entries = Vec::with_capacity(sorted.len());
        for (cell, seq, digest) in sorted {
            let entry = AnchorEntry::new(cell.canonical_id(), seq, digest).map_err(|e| {
                LedgerRefusal::InvalidInput {
                    detail: format!("failed to build AnchorEntry: {e}"),
                }
            })?;
            entries.push(entry);
        }
        AnchorRef::from_anchor_entries(&entries).map_err(|e| LedgerRefusal::InvalidInput {
            detail: format!("failed to encode FMT-ANCHOR-1: {e}"),
        })
    }

    /// Append canonical `FMT-ANCHOR-1` little-endian binary bytes to `out`:
    /// `b"FDAN" || version(u16 LE) || count(u32 LE) || (cell_tag(u8) || seq(u64 LE) || digest(32B))*`.
    ///
    /// Entries are validated to be strictly sorted by `CellId`, duplicate-free, bounded by
    /// [`MAX_ANCHOR_ENTRIES`], and carrying non-zero digests.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), LedgerRefusal> {
        if self.0.len() > MAX_ANCHOR_ENTRIES {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "FMT-ANCHOR-1 entry count {} exceeds max {MAX_ANCHOR_ENTRIES}",
                    self.0.len()
                ),
            });
        }
        let mut prev_cell: Option<CellId> = None;
        for &(cell, _, digest) in &self.0 {
            if let Some(prev) = prev_cell
                && cell <= prev
            {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!(
                        "FMT-ANCHOR-1 entries must be strictly sorted and unique by cell ({prev:?} >= {cell:?})"
                    ),
                });
            }
            if digest.as_bytes().iter().all(|&b| b == 0) {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!("FMT-ANCHOR-1 cell {cell:?} digest must be non-zero"),
                });
            }
            prev_cell = Some(cell);
        }
        let count_u32 = u32::try_from(self.0.len()).map_err(|_| LedgerRefusal::InvalidInput {
            detail: "FMT-ANCHOR-1 count exceeds u32::MAX".to_string(),
        })?;
        out.extend_from_slice(&FMT_ANCHOR_MAGIC);
        out.extend_from_slice(&FMT_ANCHOR_VERSION.to_le_bytes());
        encode_u32(count_u32, out);
        for &(cell, seq, digest) in &self.0 {
            out.push(cell.tag());
            encode_u64(seq, out);
            digest.encode_canonical(out);
        }
        Ok(())
    }

    /// Encode to standalone canonical `FMT-ANCHOR-1` bytes (`b"FDAN" || v1 || ...`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, LedgerRefusal> {
        let mut out = Vec::with_capacity(10 + self.0.len() * 41);
        self.encode_canonical(&mut out)?;
        Ok(out)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_bytes_for_compat_test(&self) -> Result<Vec<u8>, LedgerRefusal> {
        let mut bytes = self.to_canonical_bytes()?;
        bytes[4..6].copy_from_slice(&FMT_ANCHOR_VERSION_PREV.to_le_bytes());
        Ok(bytes)
    }

    /// Decode canonical `FMT-ANCHOR-1` bytes (accepting `N = 1` and `N - 1 = 0`), enforcing
    /// bounded allocation BEFORE allocating, strict ascending `CellId` order (rejecting
    /// reordered or duplicate entries), non-zero digests, and zero trailing bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        if input.len() < 10 || input[0..4] != FMT_ANCHOR_MAGIC {
            return Err(LedgerRefusal::InvalidInput {
                detail: "invalid FMT-ANCHOR-1 magic (expected FDAN)".to_string(),
            });
        }
        let (ver, rest) = decode_u16(&input[4..])?;
        if ver != FMT_ANCHOR_VERSION && ver != FMT_ANCHOR_VERSION_PREV {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "unsupported FMT-ANCHOR-1 version {ver} (supported: {FMT_ANCHOR_VERSION_PREV}..={FMT_ANCHOR_VERSION})"
                ),
            });
        }
        let (count_u32, mut rest) = decode_u32(rest)?;
        let count = usize::try_from(count_u32).map_err(|_| LedgerRefusal::InvalidInput {
            detail: "FMT-ANCHOR-1 count overflows usize".to_string(),
        })?;
        if count > MAX_ANCHOR_ENTRIES {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "FMT-ANCHOR-1 entry count {count} exceeds bound {MAX_ANCHOR_ENTRIES}"
                ),
            });
        }
        let needed_bytes = count
            .checked_mul(41)
            .ok_or_else(|| LedgerRefusal::InvalidInput {
                detail: "FMT-ANCHOR-1 byte size overflow".to_string(),
            })?;
        if rest.len() != needed_bytes {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "FMT-ANCHOR-1 payload length {} != expected {needed_bytes} for {count} entries",
                    rest.len()
                ),
            });
        }
        let mut entries = Vec::with_capacity(count);
        let mut prev_cell: Option<CellId> = None;
        for _ in 0..count {
            let (tag, next) = decode_u8(rest)?;
            let cell = CellId::from_tag(tag)?;
            if let Some(prev) = prev_cell
                && cell <= prev
            {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!(
                        "FMT-ANCHOR-1 entries out of canonical order or duplicated ({prev:?} >= {cell:?})"
                    ),
                });
            }
            let (seq, next) = decode_u64(next)?;
            let (digest, next) = decode_digest32(next)?;
            if digest.as_bytes().iter().all(|&b| b == 0) {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!("FMT-ANCHOR-1 cell {cell:?} digest must be non-zero"),
                });
            }
            entries.push((cell, seq, digest));
            prev_cell = Some(cell);
            rest = next;
        }
        Ok(Self(entries))
    }
}

// ============================================================================
// Epoch Handover, High-Water Witnesses, Register-Before-Resolve & OPJ Formats
// ============================================================================

/// Fixed canonical byte length of an encoded [`EpochHandover`] (`1+8+8+1+8+32+32 = 90`).
pub const EPOCH_HANDOVER_LEN: usize = 90;

/// Recorded, MAC-authenticated handover authorizing a new writer epoch (`INV-LEDGER-1`).
///
/// A new epoch may start only after a recorded handover; any writer holding an older
/// epoch is fenced and refused (`231`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EpochHandover {
    pub cell: CellId,
    pub from_epoch: u64,
    pub to_epoch: u64,
    pub handover_seq: Option<u64>,
    pub handover_digest: Digest32,
    pub mac: Tag,
}

impl EpochHandover {
    /// Compute keyed BLAKE3 MAC over `(world, cell, from_epoch, to_epoch, handover_seq, handover_digest)`.
    #[must_use]
    pub fn compute_mac(
        key: &CellMacKey,
        world: WorldKind,
        cell: CellId,
        from_epoch: u64,
        to_epoch: u64,
        handover_seq: Option<u64>,
        handover_digest: Digest32,
    ) -> Tag {
        let mut msg = Vec::with_capacity(EPOCH_HANDOVER_MAC_DOMAIN.len() + 64);
        msg.extend_from_slice(EPOCH_HANDOVER_MAC_DOMAIN);
        msg.push(world_kind_tag(world));
        msg.push(cell.tag());
        encode_u64(from_epoch, &mut msg);
        encode_u64(to_epoch, &mut msg);
        match handover_seq {
            Some(seq) => {
                msg.push(1);
                encode_u64(seq, &mut msg);
            }
            None => {
                msg.push(0);
                encode_u64(0, &mut msg);
            }
        }
        handover_digest.encode_canonical(&mut msg);
        Tag::from_bytes(Digest32::blake3_keyed(key.as_bytes(), &msg).into_bytes())
    }

    /// Construct a freshly MAC-authenticated [`EpochHandover`].
    #[must_use]
    pub fn new_authenticated(
        key: &CellMacKey,
        world: WorldKind,
        cell: CellId,
        from_epoch: u64,
        to_epoch: u64,
        handover_seq: Option<u64>,
        handover_digest: Digest32,
    ) -> Self {
        let mac = Self::compute_mac(
            key,
            world,
            cell,
            from_epoch,
            to_epoch,
            handover_seq,
            handover_digest,
        );
        Self {
            cell,
            from_epoch,
            to_epoch,
            handover_seq,
            handover_digest,
            mac,
        }
    }

    /// Constant-time MAC verification under `key` and `world`.
    #[must_use]
    pub fn verify_mac(&self, key: &CellMacKey, world: WorldKind) -> bool {
        let expected = Self::compute_mac(
            key,
            world,
            self.cell,
            self.from_epoch,
            self.to_epoch,
            self.handover_seq,
            self.handover_digest,
        );
        ct_eq_32(self.mac.as_bytes(), expected.as_bytes())
    }

    /// Encode to canonical 90-byte little-endian bytes.
    #[must_use]
    pub fn to_canonical_bytes(&self) -> [u8; EPOCH_HANDOVER_LEN] {
        let mut buf = [0u8; EPOCH_HANDOVER_LEN];
        buf[0] = self.cell.tag();
        buf[1..9].copy_from_slice(&self.from_epoch.to_le_bytes());
        buf[9..17].copy_from_slice(&self.to_epoch.to_le_bytes());
        match self.handover_seq {
            Some(seq) => {
                buf[17] = 1;
                buf[18..26].copy_from_slice(&seq.to_le_bytes());
            }
            None => {
                buf[17] = 0;
            }
        }
        buf[26..58].copy_from_slice(self.handover_digest.as_bytes());
        buf[58..90].copy_from_slice(self.mac.as_bytes());
        buf
    }

    /// Decode from canonical 90-byte little-endian bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        if input.len() != EPOCH_HANDOVER_LEN {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "EpochHandover length {} != expected {EPOCH_HANDOVER_LEN}",
                    input.len()
                ),
            });
        }
        let cell = CellId::from_tag(input[0])?;
        let (from_epoch, rest) = decode_u64(&input[1..])?;
        let (to_epoch, rest) = decode_u64(rest)?;
        let (has_seq, rest) = decode_u8(rest)?;
        let (raw_seq, rest) = decode_u64(rest)?;
        let handover_seq = match has_seq {
            0 => None,
            1 => Some(raw_seq),
            other => {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!("invalid EpochHandover has_seq flag {other}"),
                });
            }
        };
        let (handover_digest, rest) = decode_digest32(rest)?;
        let (mac_d, _) = decode_digest32(rest)?;
        Ok(Self {
            cell,
            from_epoch,
            to_epoch,
            handover_seq,
            handover_digest,
            mac: Tag::from_bytes(mac_d.into_bytes()),
        })
    }
}

/// High-water witnessed monotonic state category (`ADR-LEDGER-08`, `INV-LEDGER-8`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum WitnessedState {
    SpentAuthority = 1,
    CampaignAlpha = 2,
    HumanActNonce = 3,
    EffectDedup = 4,
    ErasureTombstone = 5,
}

impl WitnessedState {
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub fn from_tag(tag: u8) -> Result<Self, LedgerRefusal> {
        match tag {
            1 => Ok(Self::SpentAuthority),
            2 => Ok(Self::CampaignAlpha),
            3 => Ok(Self::HumanActNonce),
            4 => Ok(Self::EffectDedup),
            5 => Ok(Self::ErasureTombstone),
            other => Err(LedgerRefusal::InvalidInput {
                detail: format!("unknown WitnessedState tag {other}"),
            }),
        }
    }
}

/// Fixed canonical byte length of an encoded [`HighWaterWitness`] (`1+1+8+32+32 = 74`).
pub const HIGH_WATER_WITNESS_LEN: usize = 74;

/// External high-water witness persisted outside the restorable store (`ADR-LEDGER-08`, §12.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HighWaterWitness {
    pub cell: CellId,
    pub kind: WitnessedState,
    pub seq: u64,
    pub digest: Digest32,
    pub receipt: Digest32,
}

impl HighWaterWitness {
    /// Encode to canonical 74-byte little-endian representation.
    #[must_use]
    pub fn to_canonical_bytes(&self) -> [u8; HIGH_WATER_WITNESS_LEN] {
        let mut buf = [0u8; HIGH_WATER_WITNESS_LEN];
        buf[0] = self.cell.tag();
        buf[1] = self.kind.tag();
        buf[2..10].copy_from_slice(&self.seq.to_le_bytes());
        buf[10..42].copy_from_slice(self.digest.as_bytes());
        buf[42..74].copy_from_slice(self.receipt.as_bytes());
        buf
    }

    /// Decode from canonical 74-byte little-endian representation.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        if input.len() != HIGH_WATER_WITNESS_LEN {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "HighWaterWitness length {} != expected {HIGH_WATER_WITNESS_LEN}",
                    input.len()
                ),
            });
        }
        let cell = CellId::from_tag(input[0])?;
        let kind = WitnessedState::from_tag(input[1])?;
        let (seq, rest) = decode_u64(&input[2..])?;
        let (digest, rest) = decode_digest32(rest)?;
        let (receipt, _) = decode_digest32(rest)?;
        Ok(Self {
            cell,
            kind,
            seq,
            digest,
            receipt,
        })
    }
}

/// Recorded human reconciliation (`RestoreReconciled`, Appendix J row 41) lifting recovery
/// quarantine imposed by [`HighWaterWitness`] (`ADR-LEDGER-08`, `INV-LEDGER-8`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RestoreReconciliation {
    pub act_id: ActId,
    pub performer: HumanRoleKey,
    pub act_digest: Digest32,
    pub reconciled_witnesses: Vec<HighWaterWitness>,
}

impl RestoreReconciliation {
    /// Build a validated reconciliation bound strictly to the Appendix J row 41 `RestoreReconciled`
    /// reserved act and an enrolled [`HumanRoleKey`] (agents have no `HumanId`, `INV-P8`).
    pub fn from_performed_restore_act(
        performer: HumanRoleKey,
        act_digest: Digest32,
        reconciled_witnesses: Vec<HighWaterWitness>,
    ) -> Result<Self, LedgerRefusal> {
        if reconciled_witnesses.is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: "RestoreReconciliation must cite at least one HighWaterWitness".to_string(),
            });
        }
        let act_id =
            ActId::mint(RestoreReconciled::ACT_ID).map_err(|e| LedgerRefusal::InvalidInput {
                detail: format!("failed to mint RestoreReconciled ActId: {e}"),
            })?;
        Ok(Self {
            act_id,
            performer,
            act_digest,
            reconciled_witnesses,
        })
    }
}

/// Summary of an active recovery quarantine where one or more [`HighWaterWitness`] entries
/// lie above the restored store's committed heads (`ADR-LEDGER-08`, `INV-LEDGER-8`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecoveryQuarantineReport {
    pub world: WorldKind,
    pub unmet_witnesses: Vec<(HighWaterWitness, Option<(u64, Digest32)>)>,
}

fn encode_len_str(s: &str, out: &mut Vec<u8>) -> Result<(), LedgerRefusal> {
    let len = u32::try_from(s.len()).map_err(|_| LedgerRefusal::InvalidInput {
        detail: "string length exceeds u32::MAX".to_string(),
    })?;
    encode_u32(len, out);
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn decode_len_str(input: &[u8], max_len: usize) -> Result<(String, &[u8]), LedgerRefusal> {
    let (len_u32, rest) = decode_u32(input)?;
    let len = usize::try_from(len_u32).map_err(|_| LedgerRefusal::InvalidInput {
        detail: "string length overflows usize".to_string(),
    })?;
    if len > max_len {
        return Err(LedgerRefusal::InvalidInput {
            detail: format!("string length {len} exceeds max {max_len}"),
        });
    }
    if rest.len() < len {
        return Err(LedgerRefusal::InvalidInput {
            detail: "unexpected EOF reading length-prefixed string".to_string(),
        });
    }
    let s = std::str::from_utf8(&rest[..len])
        .map_err(|_| LedgerRefusal::InvalidInput {
            detail: "invalid UTF-8 in canonical string".to_string(),
        })?
        .to_string();
    Ok((s, &rest[len..]))
}

/// Canonical `RecordKind::Registration` payload enforcing register-before-resolve (`INV-P4`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegistrationPayload {
    pub forecast_id: String,
    pub question_id: String,
    pub author_principal: String,
    pub registered_at_us: i64,
    pub availability_cutoff_lo_us: i64,
    pub prediction_digest: Digest32,
    /// Must remain `None`; setting `Some(...)` is refused as `230 ForecastAmendmentForbidden`.
    pub amends_forecast_id: Option<String>,
}

impl RegistrationPayload {
    /// Encode to canonical little-endian bytes (`b"FDRG" || v1 || ...`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, LedgerRefusal> {
        if self.forecast_id.trim().is_empty() || self.question_id.trim().is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: "RegistrationPayload requires non-empty forecast_id and question_id"
                    .to_string(),
            });
        }
        let mut out = Vec::with_capacity(128);
        out.extend_from_slice(&FMT_REG_MAGIC);
        out.extend_from_slice(&1u16.to_le_bytes());
        encode_len_str(&self.forecast_id, &mut out)?;
        encode_len_str(&self.question_id, &mut out)?;
        encode_len_str(&self.author_principal, &mut out)?;
        encode_i64(self.registered_at_us, &mut out);
        encode_i64(self.availability_cutoff_lo_us, &mut out);
        self.prediction_digest.encode_canonical(&mut out);
        match &self.amends_forecast_id {
            Some(prev_id) => {
                out.push(1);
                encode_len_str(prev_id, &mut out)?;
            }
            None => out.push(0),
        }
        Ok(out)
    }

    /// Decode from canonical `FDRG` bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        if input.len() < 6 || input[0..4] != FMT_REG_MAGIC {
            return Err(LedgerRefusal::InvalidInput {
                detail: "invalid RegistrationPayload magic (expected FDRG)".to_string(),
            });
        }
        let (ver, rest) = decode_u16(&input[4..])?;
        if ver != 1 {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("unsupported RegistrationPayload version {ver}"),
            });
        }
        let (forecast_id, rest) = decode_len_str(rest, 256)?;
        let (question_id, rest) = decode_len_str(rest, 256)?;
        let (author_principal, rest) = decode_len_str(rest, 256)?;
        let (registered_at_us, rest) = decode_i64(rest)?;
        let (availability_cutoff_lo_us, rest) = decode_i64(rest)?;
        let (prediction_digest, rest) = decode_digest32(rest)?;
        let (has_amend, rest) = decode_u8(rest)?;
        let (amends_forecast_id, rest) = match has_amend {
            0 => (None, rest),
            1 => {
                let (s, next) = decode_len_str(rest, 256)?;
                (Some(s), next)
            }
            other => {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!("invalid amends_forecast_id flag {other}"),
                });
            }
        };
        if !rest.is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("{} trailing byte(s) in RegistrationPayload", rest.len()),
            });
        }
        Ok(Self {
            forecast_id,
            question_id,
            author_principal,
            registered_at_us,
            availability_cutoff_lo_us,
            prediction_digest,
            amends_forecast_id,
        })
    }
}

/// Canonical `RecordKind::Resolution` payload checked against prior committed registrations
/// on the ledger append path (`INV-P4`, refusals `220`, `221`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolutionPayload {
    pub question_id: String,
    pub forecast_id: Option<String>,
    pub availability_cutoff_lo_us: i64,
    pub outcome_digest: Digest32,
    pub resolution_anchor: Anchor,
}

impl ResolutionPayload {
    /// Encode to canonical little-endian bytes (`b"FDRS" || v1 || ...`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, LedgerRefusal> {
        if self.question_id.trim().is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: "ResolutionPayload requires non-empty question_id".to_string(),
            });
        }
        let mut out = Vec::with_capacity(128 + self.resolution_anchor.0.len() * 41);
        out.extend_from_slice(&FMT_RES_MAGIC);
        out.extend_from_slice(&1u16.to_le_bytes());
        encode_len_str(&self.question_id, &mut out)?;
        match &self.forecast_id {
            Some(fid) => {
                out.push(1);
                encode_len_str(fid, &mut out)?;
            }
            None => out.push(0),
        }
        encode_i64(self.availability_cutoff_lo_us, &mut out);
        self.outcome_digest.encode_canonical(&mut out);
        let anchor_len = u32::try_from(self.resolution_anchor.0.len()).map_err(|_| {
            LedgerRefusal::InvalidInput {
                detail: "resolution_anchor length exceeds u32::MAX".to_string(),
            }
        })?;
        encode_u32(anchor_len, &mut out);
        for &(cell, seq, digest) in &self.resolution_anchor.0 {
            out.push(cell.tag());
            encode_u64(seq, &mut out);
            digest.encode_canonical(&mut out);
        }
        Ok(out)
    }

    /// Decode from canonical `FDRS` bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        if input.len() < 6 || input[0..4] != FMT_RES_MAGIC {
            return Err(LedgerRefusal::InvalidInput {
                detail: "invalid ResolutionPayload magic (expected FDRS)".to_string(),
            });
        }
        let (ver, rest) = decode_u16(&input[4..])?;
        if ver != 1 {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("unsupported ResolutionPayload version {ver}"),
            });
        }
        let (question_id, rest) = decode_len_str(rest, 256)?;
        let (has_fid, rest) = decode_u8(rest)?;
        let (forecast_id, rest) = match has_fid {
            0 => (None, rest),
            1 => {
                let (s, next) = decode_len_str(rest, 256)?;
                (Some(s), next)
            }
            other => {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!("invalid ResolutionPayload forecast_id flag {other}"),
                });
            }
        };
        let (availability_cutoff_lo_us, rest) = decode_i64(rest)?;
        let (outcome_digest, rest) = decode_digest32(rest)?;
        let (anchor_len_u32, mut rest) = decode_u32(rest)?;
        let anchor_len =
            usize::try_from(anchor_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "resolution_anchor length overflows usize".to_string(),
            })?;
        if anchor_len > MAX_DEPS_PER_RECORD {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("resolution_anchor length {anchor_len} exceeds max"),
            });
        }
        let mut entries = Vec::with_capacity(anchor_len);
        for _ in 0..anchor_len {
            let (tag, next) = decode_u8(rest)?;
            let cell = CellId::from_tag(tag)?;
            let (seq, next) = decode_u64(next)?;
            let (digest, next) = decode_digest32(next)?;
            entries.push((cell, seq, digest));
            rest = next;
        }
        if !rest.is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("{} trailing byte(s) in ResolutionPayload", rest.len()),
            });
        }
        Ok(Self {
            question_id,
            forecast_id,
            availability_cutoff_lo_us,
            outcome_digest,
            resolution_anchor: Anchor(entries),
        })
    }
}

/// Content-addressed cross-cell operation identifier (`FMT-OPJ-1`, plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct OperationId(pub Digest32);

impl OperationId {
    /// Derive a deterministic `OperationId` from an opaque label via lifted `L-01` BLAKE3.
    #[must_use]
    pub fn from_label(label: &str) -> Self {
        let mut h = Blake3::new();
        h.update(OPERATION_ID_DOMAIN);
        h.update(label.as_bytes());
        Self(Digest32::from_bytes(h.finalize().0))
    }

    /// Derive a deterministic `OperationId` from a numeric seed + sequence pair.
    #[must_use]
    pub fn from_seed_and_step(seed: u64, step: u64) -> Self {
        let mut h = Blake3::new();
        h.update(OPERATION_ID_DOMAIN);
        h.update(&seed.to_le_bytes());
        h.update(&step.to_le_bytes());
        Self(Digest32::from_bytes(h.finalize().0))
    }
}

/// Cross-cell invariant scope checked atomically at commit by [`CommitSequencer`] (§12.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct InvariantScopeId(pub String);

impl InvariantScopeId {
    pub fn new(raw: impl Into<String>) -> Result<Self, LedgerRefusal> {
        let s = raw.into();
        if s.trim().is_empty() || s.len() > 256 {
            return Err(LedgerRefusal::InvalidInput {
                detail: "InvariantScopeId length must be in 1..=256".to_string(),
            });
        }
        Ok(Self(s))
    }
}

/// Cross-tenant or corporate budget lease acquired from [`BudgetSequencer`] BEFORE submitting
/// to the tenant [`CommitSequencer`] (canonical deadlock-free order, `ADR-LEDGER-07`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BudgetLeaseId(pub Digest32);

impl BudgetLeaseId {
    /// Derive a deterministic lease digest for `(account, amount, nonce)`.
    #[must_use]
    pub fn derive(account: &str, amount: i64, nonce: u64) -> Self {
        let mut h = Blake3::new();
        h.update(BUDGET_LEASE_DOMAIN);
        h.update(account.as_bytes());
        h.update(&amount.to_le_bytes());
        h.update(&nonce.to_le_bytes());
        Self(Digest32::from_bytes(h.finalize().0))
    }
}

/// Linearization decision recorded in `CELL-OPJ` (`FMT-OPJ-1`, plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommitDecision {
    Committed,
    Refused(u16),
}

/// Operation journal entry persisted in `CELL-OPJ` (`FMT-OPJ-1`, plan §12.4, `ADR-LEDGER-07`).
///
/// One sequencer per `(world, tenant)` validates the whole `reads` vector against current
/// heads, checks `scopes`, and appends one `OperationJournalEntry` before any cell publishes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OperationJournalEntry {
    pub op: OperationId,
    pub seq: u64,
    pub reads: Vec<(CellId, u64, Digest32)>,
    pub scopes: Vec<InvariantScopeId>,
    pub writes: Vec<(CellId, Digest32)>,
    pub lease: Option<BudgetLeaseId>,
    pub decision: CommitDecision,
}

impl OperationJournalEntry {
    /// Encode to canonical `FMT-OPJ-1` little-endian bytes (`b"FDOP" || v1 || ...`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, LedgerRefusal> {
        let mut out = Vec::with_capacity(128);
        out.extend_from_slice(&FMT_OPJ_MAGIC);
        out.extend_from_slice(&FMT_OPJ_VERSION.to_le_bytes());
        self.op.0.encode_canonical(&mut out);
        encode_u64(self.seq, &mut out);

        let reads_len =
            u32::try_from(self.reads.len()).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "OPJ reads len overflow".to_string(),
            })?;
        encode_u32(reads_len, &mut out);
        for &(cell, seq, digest) in &self.reads {
            out.push(cell.tag());
            encode_u64(seq, &mut out);
            digest.encode_canonical(&mut out);
        }

        let scopes_len =
            u32::try_from(self.scopes.len()).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "OPJ scopes len overflow".to_string(),
            })?;
        encode_u32(scopes_len, &mut out);
        for scope in &self.scopes {
            encode_len_str(&scope.0, &mut out)?;
        }

        let writes_len =
            u32::try_from(self.writes.len()).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "OPJ writes len overflow".to_string(),
            })?;
        encode_u32(writes_len, &mut out);
        for &(cell, digest) in &self.writes {
            out.push(cell.tag());
            digest.encode_canonical(&mut out);
        }

        match self.lease {
            Some(l) => {
                out.push(1);
                l.0.encode_canonical(&mut out);
            }
            None => out.push(0),
        }

        match self.decision {
            CommitDecision::Committed => out.push(1),
            CommitDecision::Refused(code) => {
                out.push(2);
                out.extend_from_slice(&code.to_le_bytes());
            }
        }
        Ok(out)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_bytes_for_compat_test(&self) -> Result<Vec<u8>, LedgerRefusal> {
        let mut bytes = self.to_canonical_bytes()?;
        bytes[4..6].copy_from_slice(&FMT_OPJ_VERSION_PREV.to_le_bytes());
        Ok(bytes)
    }

    /// Decode from canonical `FMT-OPJ-1` bytes (accepting `N = 1` and `N - 1 = 0`).
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        if input.len() < 6 || input[0..4] != FMT_OPJ_MAGIC {
            return Err(LedgerRefusal::InvalidInput {
                detail: "invalid OperationJournalEntry magic (expected FDOP)".to_string(),
            });
        }
        let (ver, rest) = decode_u16(&input[4..])?;
        if ver != FMT_OPJ_VERSION && ver != FMT_OPJ_VERSION_PREV {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!(
                    "unsupported FMT-OPJ-1 version {ver} (supported: {FMT_OPJ_VERSION_PREV}..={FMT_OPJ_VERSION})"
                ),
            });
        }
        let (op_d, rest) = decode_digest32(rest)?;
        let (seq, rest) = decode_u64(rest)?;

        let (reads_len_u32, mut rest) = decode_u32(rest)?;
        let reads_len =
            usize::try_from(reads_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "OPJ reads len overflows usize".to_string(),
            })?;
        if reads_len > MAX_DEPS_PER_RECORD {
            return Err(LedgerRefusal::InvalidInput {
                detail: "OPJ reads len exceeds bound".to_string(),
            });
        }
        let mut reads = Vec::with_capacity(reads_len);
        for _ in 0..reads_len {
            let (tag, next) = decode_u8(rest)?;
            let cell = CellId::from_tag(tag)?;
            let (rseq, next) = decode_u64(next)?;
            let (rdig, next) = decode_digest32(next)?;
            reads.push((cell, rseq, rdig));
            rest = next;
        }

        let (scopes_len_u32, mut rest) = decode_u32(rest)?;
        let scopes_len =
            usize::try_from(scopes_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "OPJ scopes len overflows usize".to_string(),
            })?;
        if scopes_len > MAX_DEPS_PER_RECORD {
            return Err(LedgerRefusal::InvalidInput {
                detail: "OPJ scopes len exceeds bound".to_string(),
            });
        }
        let mut scopes = Vec::with_capacity(scopes_len);
        for _ in 0..scopes_len {
            let (s, next) = decode_len_str(rest, 256)?;
            scopes.push(InvariantScopeId::new(s)?);
            rest = next;
        }

        let (writes_len_u32, mut rest) = decode_u32(rest)?;
        let writes_len =
            usize::try_from(writes_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "OPJ writes len overflows usize".to_string(),
            })?;
        if writes_len > MAX_DEPS_PER_RECORD {
            return Err(LedgerRefusal::InvalidInput {
                detail: "OPJ writes len exceeds bound".to_string(),
            });
        }
        let mut writes = Vec::with_capacity(writes_len);
        for _ in 0..writes_len {
            let (tag, next) = decode_u8(rest)?;
            let cell = CellId::from_tag(tag)?;
            let (wdig, next) = decode_digest32(next)?;
            writes.push((cell, wdig));
            rest = next;
        }

        let (has_lease, rest) = decode_u8(rest)?;
        let (lease, rest) = match has_lease {
            0 => (None, rest),
            1 => {
                let (d, next) = decode_digest32(rest)?;
                (Some(BudgetLeaseId(d)), next)
            }
            other => {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!("invalid OPJ lease flag {other}"),
                });
            }
        };

        let (dec_tag, rest) = decode_u8(rest)?;
        let (decision, rest) = match dec_tag {
            1 => (CommitDecision::Committed, rest),
            2 => {
                let (code, next) = decode_u16(rest)?;
                (CommitDecision::Refused(code), next)
            }
            other => {
                return Err(LedgerRefusal::InvalidInput {
                    detail: format!("invalid OPJ decision tag {other}"),
                });
            }
        };
        if !rest.is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("{} trailing byte(s) in OperationJournalEntry", rest.len()),
            });
        }
        Ok(Self {
            op: OperationId(op_d),
            seq,
            reads,
            scopes,
            writes,
            lease,
            decision,
        })
    }
}

/// One planned cell write submitted to [`CommitSequencer`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlannedCellWrite {
    pub cell: CellId,
    pub kind: RecordKind,
    pub body_bytes: Vec<u8>,
    pub extra_deps: Vec<(CellId, u64)>,
    pub recorded: RecordTime,
    pub metadata: MetadataContract,
}

/// Durable CAS envelope linking an [`OperationJournalEntry`] to the exact planned writes
/// required for idempotent crash republishing (`ADR-LEDGER-07`, `INV-LEDGER-7`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlannedOpEnvelope {
    pub entry: OperationJournalEntry,
    pub write_specs: Vec<PlannedWriteMeta>,
}

/// Per-write durable metadata (body bytes stored separately in CAS by digest).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlannedWriteMeta {
    pub cell: CellId,
    pub kind: RecordKind,
    pub body_digest: Digest32,
    pub extra_deps: Vec<(CellId, u64)>,
    pub recorded: RecordTime,
    pub metadata: MetadataContract,
}

impl PlannedOpEnvelope {
    // Historical entries can predate the owner scope. When present, it
    // must be unique, last, and bind the reader or writer's own partition.
    fn check_owner(&self, owner: &InvariantScopeId) -> Result<(), LedgerRefusal> {
        let scopes = &self.entry.scopes;
        for (position, scope) in scopes.iter().enumerate() {
            if scope.0.starts_with(PARTITION_SCOPE)
                && (scope != owner || position + 1 != scopes.len())
            {
                return Err(operation_conflict(format!(
                    "operation partition mismatch at CELL-OPJ#{}",
                    self.entry.seq
                )));
            }
        }
        Ok(())
    }

    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, LedgerRefusal> {
        let entry_bytes = self.entry.to_canonical_bytes()?;
        let mut out = Vec::with_capacity(entry_bytes.len() + 128);
        out.extend_from_slice(&FMT_PLANNED_OP_MAGIC);
        out.extend_from_slice(&1u16.to_le_bytes());
        encode_u32(
            u32::try_from(entry_bytes.len()).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "entry bytes len overflow".to_string(),
            })?,
            &mut out,
        );
        out.extend_from_slice(&entry_bytes);
        encode_u32(
            u32::try_from(self.write_specs.len()).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "write_specs len overflow".to_string(),
            })?,
            &mut out,
        );
        for spec in &self.write_specs {
            out.push(spec.cell.tag());
            out.push(spec.kind.tag());
            spec.body_digest.encode_canonical(&mut out);
            encode_u32(
                u32::try_from(spec.extra_deps.len()).map_err(|_| LedgerRefusal::InvalidInput {
                    detail: "extra_deps len overflow".to_string(),
                })?,
                &mut out,
            );
            for &(dc, ds) in &spec.extra_deps {
                out.push(dc.tag());
                encode_u64(ds, &mut out);
            }
            encode_i64(spec.recorded.instant_us, &mut out);
            encode_len_str(&spec.recorded.evidence.source, &mut out)?;
            encode_u64(spec.recorded.evidence.offset_bound_us, &mut out);
            out.push(spec.metadata.label as u8);
            encode_len_str(&spec.metadata.purpose, &mut out)?;
            match spec.metadata.retention {
                Some(r) => out.push(r as u8),
                None => out.push(0),
            }
            out.push(u8::from(spec.metadata.carries_pseudonymous_keys));
        }
        Ok(out)
    }

    pub fn decode_canonical(input: &[u8]) -> Result<Self, LedgerRefusal> {
        if input.len() < 6 || input[0..4] != FMT_PLANNED_OP_MAGIC {
            return Err(LedgerRefusal::InvalidInput {
                detail: "invalid PlannedOpEnvelope magic (expected FDPE)".to_string(),
            });
        }
        let (ver, rest) = decode_u16(&input[4..])?;
        if ver != 1 {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("unsupported PlannedOpEnvelope version {ver}"),
            });
        }
        let (entry_len_u32, rest) = decode_u32(rest)?;
        let entry_len =
            usize::try_from(entry_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "entry len overflows usize".to_string(),
            })?;
        if rest.len() < entry_len {
            return Err(LedgerRefusal::InvalidInput {
                detail: "truncated PlannedOpEnvelope entry".to_string(),
            });
        }
        let entry = OperationJournalEntry::decode_canonical(&rest[..entry_len])?;
        let (spec_count_u32, mut rest) = decode_u32(&rest[entry_len..])?;
        let spec_count =
            usize::try_from(spec_count_u32).map_err(|_| LedgerRefusal::InvalidInput {
                detail: "write_specs len overflows usize".to_string(),
            })?;
        if spec_count > MAX_DEPS_PER_RECORD {
            return Err(LedgerRefusal::InvalidInput {
                detail: "write_specs len exceeds bound".to_string(),
            });
        }
        let mut write_specs = Vec::with_capacity(spec_count);
        for _ in 0..spec_count {
            let (cell_tag, next) = decode_u8(rest)?;
            let cell = CellId::from_tag(cell_tag)?;
            let (kind_tag, next) = decode_u8(next)?;
            let kind = RecordKind::from_tag(kind_tag)?;
            let (body_digest, next) = decode_digest32(next)?;
            let (deps_len_u32, mut next) = decode_u32(next)?;
            let deps_len =
                usize::try_from(deps_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
                    detail: "extra_deps len overflows usize".to_string(),
                })?;
            if deps_len > MAX_DEPS_PER_RECORD {
                return Err(LedgerRefusal::InvalidInput {
                    detail: "extra_deps len exceeds bound".to_string(),
                });
            }
            let mut extra_deps = Vec::with_capacity(deps_len);
            for _ in 0..deps_len {
                let (dc_tag, n2) = decode_u8(next)?;
                let dc = CellId::from_tag(dc_tag)?;
                let (ds, n2) = decode_u64(n2)?;
                extra_deps.push((dc, ds));
                next = n2;
            }
            let (instant_us, next) = decode_i64(next)?;
            let (source, next) = decode_len_str(next, MAX_TIME_SOURCE_LEN)?;
            validate_time_source(&source)?;
            let (offset_bound_us, next) = decode_u64(next)?;
            let (label_tag, next) = decode_u8(next)?;
            let label = match label_tag {
                1 => crate::cas::ProtectionLabel::NonPersonal,
                2 => crate::cas::ProtectionLabel::ProtectedPseudonymous,
                other => {
                    return Err(LedgerRefusal::InvalidInput {
                        detail: format!("invalid ProtectionLabel tag {other}"),
                    });
                }
            };
            let (purpose, next) = decode_len_str(next, 256)?;
            let (ret_tag, next) = decode_u8(next)?;
            let retention = match ret_tag {
                0 => None,
                1 => Some(crate::cas::RetentionClass::StatutoryCustody),
                2 => Some(crate::cas::RetentionClass::ContractObligation),
                3 => Some(crate::cas::RetentionClass::RegulatoryAudit),
                4 => Some(crate::cas::RetentionClass::EphemeralOperational),
                other => {
                    return Err(LedgerRefusal::InvalidInput {
                        detail: format!("invalid RetentionClass tag {other}"),
                    });
                }
            };
            let (carries_flag, next) = decode_u8(next)?;
            // A retained plan can authorize a retry or a new publication.
            // Accept only the two flag bytes the writer can produce.
            let carries_pseudonymous_keys = match carries_flag {
                0 => false,
                1 => true,
                other => {
                    return Err(LedgerRefusal::InvalidInput {
                        detail: format!("invalid planned write pseudonymous key flag {other}"),
                    });
                }
            };
            write_specs.push(PlannedWriteMeta {
                cell,
                kind,
                body_digest,
                extra_deps,
                recorded: RecordTime {
                    instant_us,
                    evidence: TimeEvidence {
                        source,
                        offset_bound_us,
                    },
                },
                metadata: MetadataContract {
                    label,
                    purpose,
                    retention,
                    carries_pseudonymous_keys,
                },
            });
            rest = next;
        }
        if !rest.is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("{} trailing byte(s) in PlannedOpEnvelope", rest.len()),
            });
        }
        Ok(Self { entry, write_specs })
    }

    // An authenticated journal frame must still describe a possible decision.
    // Use the same interpretation on the read path and under the writer lease.
    pub(crate) fn from_journal_record(
        record: &LedgerRecord,
        bytes: &[u8],
    ) -> Result<Self, LedgerRefusal> {
        let seq = record.seq;
        let plan = Self::decode_canonical(bytes).map_err(|_| {
            inconsistent_decision(seq, &format!("invalid write plan body={}", record.body))
        })?;
        if record.kind != RecordKind::ClaimCommit || plan.entry.seq != seq {
            return Err(inconsistent_decision(
                seq,
                "journal record and decision disagree",
            ));
        }
        let mut seen = BTreeSet::new();
        for &(cell, position, digest) in &plan.entry.reads {
            if !seen.insert(cell) {
                return Err(inconsistent_decision(seq, "duplicate read cell"));
            }
            if position == SEQ_EMPTY_CELL && digest != GENESIS_PREV {
                return Err(inconsistent_decision(seq, "invalid empty read"));
            }
            // No other journal writer can interleave between checking this
            // head and appending the decision, even across a refused attempt.
            if cell == CellId::OperationJournal
                && (position != seq.checked_sub(1).unwrap_or(SEQ_EMPTY_CELL)
                    || digest != record.prev)
            {
                return Err(inconsistent_decision(
                    seq,
                    "journal read is not the prior head",
                ));
            }
        }
        // Even a refusal records the proposed digests. An empty operation or
        // one targeting the journal itself cannot pass request validation.
        if plan.entry.writes.is_empty()
            || plan
                .entry
                .writes
                .iter()
                .any(|(cell, _)| *cell == CellId::OperationJournal)
        {
            return Err(inconsistent_decision(seq, "invalid proposed write targets"));
        }
        if plan.entry.decision == CommitDecision::Committed {
            if !plan.entry.writes.iter().copied().eq(plan
                .write_specs
                .iter()
                .map(|spec| (spec.cell, spec.body_digest)))
            {
                return Err(inconsistent_decision(
                    seq,
                    "committed writes disagree with the plan",
                ));
            }
        } else if !plan.write_specs.is_empty() {
            return Err(inconsistent_decision(
                seq,
                "a refusal carries pending publications",
            ));
        }
        Ok(plan)
    }
}

// ============================================================================
// Sans-I/O Store Trait & Fault-Injecting InMemoryFaultStore
// ============================================================================

/// Active exclusive writer lease token for one `(world, cell, epoch)`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct WriterLease {
    pub world: WorldKind,
    pub cell: CellId,
    pub epoch: u64,
    pub token: u64,
}

/// Quarantine record attached to a cell when committed-prefix corruption is detected
/// (`235 DigestMismatch`, never repaired in place).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantineInfo {
    pub world: WorldKind,
    pub cell: CellId,
    pub detail: String,
    pub preserved_segment_len: usize,
}

/// Sans-I/O persistence interface for `fdcare-ledger` (S1).
///
/// Layer E (`fdcare-runtime`) supplies the real filesystem/OS-fenced implementation;
/// unit and e2e suites use [`InMemoryFaultStore`].
pub trait Store {
    /// A store provisioned for one named partition supplies its authenticated
    /// identity. Multi-lane stores bind new decisions through their journal scope.
    fn journal_partition(&self) -> Option<(&WorldRef, &TenantId)> {
        None
    }

    fn put_cas_object(
        &mut self,
        world: WorldKind,
        digest: Digest32,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal>;

    fn fsync_cas(&mut self, world: WorldKind, digest: Digest32) -> Result<(), LedgerRefusal>;

    fn read_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<Option<Vec<u8>>, LedgerRefusal>;

    fn has_durable_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<bool, LedgerRefusal>;

    fn append_segment_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal>;

    fn fsync_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<(), LedgerRefusal>;

    fn read_segment_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u8>, LedgerRefusal>;

    fn truncate_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal>;

    fn write_committed_head(
        &mut self,
        world: WorldKind,
        head: CommittedHead,
    ) -> Result<(), LedgerRefusal>;

    fn fsync_head(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal>;

    fn read_committed_head(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Option<CommittedHead>, LedgerRefusal>;

    fn fsync_dir(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal>;

    fn acquire_writer_lease(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<WriterLease, LedgerRefusal>;

    fn release_writer_lease(&mut self, lease: WriterLease) -> Result<(), LedgerRefusal>;

    fn is_writer_lease_active(&self, lease: WriterLease) -> bool;

    fn quarantine_cell(&mut self, info: QuarantineInfo);

    fn quarantine_info(&self, world: WorldKind, cell: CellId) -> Option<QuarantineInfo>;

    fn cell_mac_key(&self, world: WorldKind, cell: CellId) -> Option<CellMacKey>;

    // --- BD-031 multi-segment, handover, CAS GC, and HighWaterWitness extensions ---

    /// List sorted segment indices existing for `(world, cell, epoch)`.
    fn list_segment_indices(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u64>, LedgerRefusal> {
        if self.read_segment_bytes(world, cell, epoch)?.is_empty() {
            Ok(Vec::new())
        } else {
            Ok(vec![0])
        }
    }

    /// Append bytes to an explicit segment index `segment_index` (`0` = primary segment).
    fn append_segment_part_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        if segment_index == 0 {
            self.append_segment_bytes(world, cell, epoch, bytes)
        } else {
            Err(LedgerRefusal::StoreIo {
                op: "append_segment_part_bytes",
                detail: format!("store does not implement rotated segment_index={segment_index}"),
            })
        }
    }

    /// Fsync an explicit segment index `segment_index`.
    fn fsync_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<(), LedgerRefusal> {
        if segment_index == 0 {
            self.fsync_segment(world, cell, epoch)
        } else {
            Err(LedgerRefusal::StoreIo {
                op: "fsync_segment_part",
                detail: format!("store does not implement rotated segment_index={segment_index}"),
            })
        }
    }

    /// Read raw bytes of an explicit segment index `segment_index`.
    fn read_segment_part_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        if segment_index == 0 {
            self.read_segment_bytes(world, cell, epoch)
        } else {
            Ok(Vec::new())
        }
    }

    /// Truncate an explicit segment index `segment_index` to `new_len` bytes.
    fn truncate_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        if segment_index == 0 {
            self.truncate_segment(world, cell, epoch, new_len)
        } else {
            Err(LedgerRefusal::StoreIo {
                op: "truncate_segment_part",
                detail: format!("store does not implement rotated segment_index={segment_index}"),
            })
        }
    }

    /// Return the highest active fenced epoch for `(world, cell)`, if any handover or write occurred.
    fn active_epoch(&self, world: WorldKind, cell: CellId) -> Result<Option<u64>, LedgerRefusal> {
        Ok(self.read_committed_head(world, cell)?.map(|h| h.epoch))
    }

    /// Record a MAC-authenticated [`EpochHandover`] advancing the cell's fenced epoch.
    fn record_epoch_handover(
        &mut self,
        _world: WorldKind,
        _handover: EpochHandover,
    ) -> Result<(), LedgerRefusal> {
        Err(LedgerRefusal::StoreIo {
            op: "record_epoch_handover",
            detail: "store does not implement epoch handovers".to_string(),
        })
    }

    /// Read all recorded [`EpochHandover`]s for `(world, cell)` sorted by `from_epoch`.
    fn read_epoch_handovers(
        &self,
        _world: WorldKind,
        _cell: CellId,
    ) -> Result<Vec<EpochHandover>, LedgerRefusal> {
        Ok(Vec::new())
    }

    /// List all CAS digests currently stored in `world` (sorted deterministically for GC).
    fn list_cas_digests(&self, _world: WorldKind) -> Result<Vec<Digest32>, LedgerRefusal> {
        Ok(Vec::new())
    }

    /// Delete one unpinned CAS object from `world`, returning `true` if present and removed.
    fn delete_cas_object(
        &mut self,
        _world: WorldKind,
        _digest: Digest32,
    ) -> Result<bool, LedgerRefusal> {
        Ok(false)
    }

    /// Persist a [`HighWaterWitness`] outside the restorable cell store (`ADR-LEDGER-08`).
    fn put_high_water_witness(
        &mut self,
        _world: WorldKind,
        _witness: HighWaterWitness,
    ) -> Result<(), LedgerRefusal> {
        Ok(())
    }

    /// Read all persisted [`HighWaterWitness`] entries for `world`.
    fn read_high_water_witnesses(
        &self,
        _world: WorldKind,
    ) -> Result<Vec<HighWaterWitness>, LedgerRefusal> {
        Ok(Vec::new())
    }

    /// Record a performed `RestoreReconciled` reconciliation clearing witness quarantine.
    fn record_restore_reconciliation(
        &mut self,
        _world: WorldKind,
        _rec: RestoreReconciliation,
    ) -> Result<(), LedgerRefusal> {
        Ok(())
    }

    /// Read all recorded [`RestoreReconciliation`]s for `world`.
    fn read_restore_reconciliations(
        &self,
        _world: WorldKind,
    ) -> Result<Vec<RestoreReconciliation>, LedgerRefusal> {
        Ok(Vec::new())
    }
}

/// Named durability/persistence operation recorded by [`InMemoryFaultStore`] for verifying
/// publish ordering (`CAS durable -> segment bytes -> CommittedHead -> dir fsync`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StoreOp {
    PutCas,
    FsyncCas,
    AppendSegment,
    FsyncSegment,
    TruncateSegment,
    WriteHead,
    FsyncHead,
    FsyncDir,
    Quarantine,
}

/// Fault-injection rule for [`InMemoryFaultStore`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StoreFault {
    /// Fail immediately on the matching [`StoreOp`] (after `after_hits` clean passes).
    FailOn { op: StoreOp, after_hits: usize },
    /// Write only `max_bytes` of the next `AppendSegment` call and then fail with `StoreIo`,
    /// simulating a mid-frame crash / torn tail write.
    PartialSegmentWrite { max_bytes: usize },
}

#[derive(Clone, Debug)]
struct CasEntry {
    bytes: Vec<u8>,
    durable: bool,
}

/// Deterministic, fault-injecting, sans-I/O [`Store`] for unit, property, and integration tests.
///
/// Keeps per-cell [`CellMacKey`] values strictly outside segment byte buffers (plan §12.4)
/// and records an exact ordered `op_log` of durability barriers.
#[derive(Clone, Debug)]
pub struct InMemoryFaultStore {
    cas: BTreeMap<(WorldKind, Digest32), CasEntry>,
    segments: BTreeMap<(WorldKind, CellId, u64, u64), Vec<u8>>,
    heads: BTreeMap<(WorldKind, CellId), CommittedHead>,
    mac_keys: BTreeMap<(WorldKind, CellId), CellMacKey>,
    leases: BTreeMap<(WorldKind, CellId, u64), u64>,
    active_epochs: BTreeMap<(WorldKind, CellId), u64>,
    handovers: BTreeMap<(WorldKind, CellId), Vec<EpochHandover>>,
    quarantines: BTreeMap<(WorldKind, CellId), QuarantineInfo>,
    high_water_witnesses: BTreeMap<WorldKind, Vec<HighWaterWitness>>,
    restore_reconciliations: BTreeMap<WorldKind, Vec<RestoreReconciliation>>,
    next_lease_token: u64,
    key_seed: Vec<u8>,
    op_log: Vec<StoreOp>,
    op_hits: BTreeMap<&'static str, usize>,
    fault: Option<StoreFault>,
}

impl Default for InMemoryFaultStore {
    fn default() -> Self {
        Self::new(b"fdcare-default-test-key-seed")
    }
}

impl InMemoryFaultStore {
    /// Create a fresh store whose per-cell MAC keys derive deterministically from `key_seed`.
    #[must_use]
    pub fn new(key_seed: &[u8]) -> Self {
        Self {
            cas: BTreeMap::new(),
            segments: BTreeMap::new(),
            heads: BTreeMap::new(),
            mac_keys: BTreeMap::new(),
            leases: BTreeMap::new(),
            active_epochs: BTreeMap::new(),
            handovers: BTreeMap::new(),
            quarantines: BTreeMap::new(),
            high_water_witnesses: BTreeMap::new(),
            restore_reconciliations: BTreeMap::new(),
            next_lease_token: 1,
            key_seed: key_seed.to_vec(),
            op_log: Vec::new(),
            op_hits: BTreeMap::new(),
            fault: None,
        }
    }

    /// Install an explicit per-cell MAC key (kept outside every segment file).
    pub fn set_cell_mac_key(&mut self, world: WorldKind, cell: CellId, key: CellMacKey) {
        self.mac_keys.insert((world, cell), key);
    }

    /// Arm a one-shot fault injection rule.
    pub fn set_fault(&mut self, fault: Option<StoreFault>) {
        self.fault = fault;
        self.op_hits.clear();
    }

    /// Ordered durability/persistence operations executed so far.
    #[must_use]
    pub fn op_log(&self) -> &[StoreOp] {
        &self.op_log
    }

    /// Clear recorded `op_log` between phases of a test.
    pub fn clear_op_log(&mut self) {
        self.op_log.clear();
    }

    /// Inspect raw segment bytes (segment index 0) without triggering verification or modification.
    #[must_use]
    pub fn raw_segment_bytes(&self, world: WorldKind, cell: CellId, epoch: u64) -> Vec<u8> {
        self.raw_segment_part_bytes(world, cell, epoch, 0)
    }

    /// Inspect raw bytes for an explicit rotated `segment_index`.
    #[must_use]
    pub fn raw_segment_part_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Vec<u8> {
        self.segments
            .get(&(world, cell, epoch, segment_index))
            .cloned()
            .unwrap_or_default()
    }

    /// Replace raw segment bytes directly (segment index 0).
    pub fn set_raw_segment_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        bytes: Vec<u8>,
    ) {
        self.segments.insert((world, cell, epoch, 0), bytes);
    }

    /// Flip one bit at `byte_offset` in segment 0 (planted corruption test helper).
    pub fn flip_segment_byte(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        byte_offset: usize,
        xor_mask: u8,
    ) -> bool {
        self.flip_segment_part_byte(world, cell, epoch, 0, byte_offset, xor_mask)
    }

    /// Flip one bit at `byte_offset` in an explicit rotated segment `segment_index`.
    pub fn flip_segment_part_byte(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        byte_offset: usize,
        xor_mask: u8,
    ) -> bool {
        if let Some(seg) = self.segments.get_mut(&(world, cell, epoch, segment_index))
            && byte_offset < seg.len()
        {
            seg[byte_offset] ^= xor_mask;
            return true;
        }
        false
    }

    /// Append arbitrary raw tail bytes directly to segment 0 (for torn-tail recovery tests).
    pub fn append_raw_tail(&mut self, world: WorldKind, cell: CellId, epoch: u64, tail: &[u8]) {
        self.segments
            .entry((world, cell, epoch, 0))
            .or_default()
            .extend_from_slice(tail);
    }

    /// Truncate raw segment bytes directly on segment 0 (simulating storage truncation/crash).
    pub fn truncate_segment_raw(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        new_len: usize,
    ) {
        if let Some(seg) = self.segments.get_mut(&(world, cell, epoch, 0))
            && new_len < seg.len()
        {
            seg.truncate(new_len);
        }
    }

    /// Flip one bit in a stored CAS object's bytes (planted body corruption helper).
    pub fn flip_cas_byte(
        &mut self,
        world: WorldKind,
        digest: Digest32,
        byte_offset: usize,
        xor_mask: u8,
    ) -> bool {
        if let Some(entry) = self.cas.get_mut(&(world, digest))
            && byte_offset < entry.bytes.len()
        {
            entry.bytes[byte_offset] ^= xor_mask;
            return true;
        }
        false
    }

    /// Overwrite the stored `CommittedHead` raw (for forged MAC / stale head tests).
    pub fn overwrite_committed_head_raw(&mut self, world: WorldKind, head: CommittedHead) {
        self.heads.insert((world, head.cell), head);
    }

    /// Restore cell segments/heads/CAS from an older backup snapshot while keeping the
    /// external [`HighWaterWitness`] log intact (`ADR-LEDGER-08`).
    pub fn restore_from_backup_keeping_witnesses(&mut self, older_backup: &Self) {
        self.cas = older_backup.cas.clone();
        self.segments = older_backup.segments.clone();
        self.heads = older_backup.heads.clone();
        self.active_epochs = older_backup.active_epochs.clone();
        self.handovers = older_backup.handovers.clone();
        self.quarantines = older_backup.quarantines.clone();
        self.leases.clear();
        self.fault = None;
        self.op_hits.clear();
    }

    /// Clear active leases and drop non-durable CAS entries (simulating process restart after crash).
    pub fn simulate_restart(&mut self) {
        self.leases.clear();
        self.cas.retain(|_, entry| entry.durable);
        self.fault = None;
        self.op_hits.clear();
    }

    fn op_name(op: StoreOp) -> &'static str {
        match op {
            StoreOp::PutCas => "put_cas_object",
            StoreOp::FsyncCas => "fsync_cas",
            StoreOp::AppendSegment => "append_segment_bytes",
            StoreOp::FsyncSegment => "fsync_segment",
            StoreOp::TruncateSegment => "truncate_segment",
            StoreOp::WriteHead => "write_committed_head",
            StoreOp::FsyncHead => "fsync_head",
            StoreOp::FsyncDir => "fsync_dir",
            StoreOp::Quarantine => "quarantine_cell",
        }
    }

    fn check_fault(&mut self, op: StoreOp) -> Result<(), LedgerRefusal> {
        let name = Self::op_name(op);
        let hits = self.op_hits.entry(name).or_insert(0);
        let prior_hits = *hits;
        *hits += 1;
        if let Some(StoreFault::FailOn {
            op: target,
            after_hits,
        }) = self.fault
            && target == op
            && prior_hits >= after_hits
        {
            self.fault = None;
            return Err(LedgerRefusal::StoreIo {
                op: name,
                detail: "injected fault".to_string(),
            });
        }
        Ok(())
    }
}

impl crate::cas::BoundedCasReader for InMemoryFaultStore {
    fn read_cas_object_bounded(
        &self,
        world: WorldKind,
        digest: Digest32,
        max_bytes: usize,
    ) -> Result<Option<Vec<u8>>, crate::cas::BoundedCasReadError> {
        let Some(entry) = self.cas.get(&(world, digest)) else {
            return Ok(None);
        };
        if entry.bytes.len() > max_bytes {
            return Err(crate::cas::BoundedCasReadError::LimitExceeded);
        }
        Ok(Some(entry.bytes.clone()))
    }
}

impl Store for InMemoryFaultStore {
    fn put_cas_object(
        &mut self,
        world: WorldKind,
        digest: Digest32,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::PutCas)?;
        self.op_log.push(StoreOp::PutCas);
        self.cas.insert(
            (world, digest),
            CasEntry {
                bytes: bytes.to_vec(),
                durable: false,
            },
        );
        Ok(())
    }

    fn fsync_cas(&mut self, world: WorldKind, digest: Digest32) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::FsyncCas)?;
        self.op_log.push(StoreOp::FsyncCas);
        if let Some(entry) = self.cas.get_mut(&(world, digest)) {
            entry.durable = true;
            Ok(())
        } else {
            Err(LedgerRefusal::StoreIo {
                op: "fsync_cas",
                detail: "CAS object absent before fsync".to_string(),
            })
        }
    }

    fn read_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<Option<Vec<u8>>, LedgerRefusal> {
        Ok(self.cas.get(&(world, digest)).map(|e| e.bytes.clone()))
    }

    fn has_durable_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<bool, LedgerRefusal> {
        Ok(self.cas.get(&(world, digest)).is_some_and(|e| e.durable))
    }

    fn append_segment_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.append_segment_part_bytes(world, cell, epoch, 0, bytes)
    }

    fn fsync_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<(), LedgerRefusal> {
        self.fsync_segment_part(world, cell, epoch, 0)
    }

    fn read_segment_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        self.read_segment_part_bytes(world, cell, epoch, 0)
    }

    fn truncate_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        self.truncate_segment_part(world, cell, epoch, 0, new_len)
    }

    fn list_segment_indices(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u64>, LedgerRefusal> {
        let indices: Vec<u64> = self
            .segments
            .iter()
            .filter_map(|(&(w, c, e, seg_idx), buf)| {
                if w == world && c == cell && e == epoch && !buf.is_empty() {
                    Some(seg_idx)
                } else {
                    None
                }
            })
            .collect();
        Ok(indices)
    }

    fn append_segment_part_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        if let Some(StoreFault::PartialSegmentWrite { max_bytes }) = self.fault {
            self.fault = None;
            self.op_log.push(StoreOp::AppendSegment);
            let take = max_bytes.min(bytes.len());
            self.segments
                .entry((world, cell, epoch, segment_index))
                .or_default()
                .extend_from_slice(&bytes[..take]);
            return Err(LedgerRefusal::StoreIo {
                op: "append_segment_bytes",
                detail: format!("injected partial write ({take}/{} bytes)", bytes.len()),
            });
        }
        self.check_fault(StoreOp::AppendSegment)?;
        self.op_log.push(StoreOp::AppendSegment);
        self.segments
            .entry((world, cell, epoch, segment_index))
            .or_default()
            .extend_from_slice(bytes);
        Ok(())
    }

    fn fsync_segment_part(
        &mut self,
        _world: WorldKind,
        _cell: CellId,
        _epoch: u64,
        _segment_index: u64,
    ) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::FsyncSegment)?;
        self.op_log.push(StoreOp::FsyncSegment);
        Ok(())
    }

    fn read_segment_part_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        Ok(self
            .segments
            .get(&(world, cell, epoch, segment_index))
            .cloned()
            .unwrap_or_default())
    }

    fn truncate_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::TruncateSegment)?;
        self.op_log.push(StoreOp::TruncateSegment);
        if let Some(seg) = self.segments.get_mut(&(world, cell, epoch, segment_index))
            && new_len < seg.len()
        {
            seg.truncate(new_len);
        }
        Ok(())
    }

    fn write_committed_head(
        &mut self,
        world: WorldKind,
        head: CommittedHead,
    ) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::WriteHead)?;
        self.op_log.push(StoreOp::WriteHead);
        self.heads.insert((world, head.cell), head);
        self.active_epochs
            .entry((world, head.cell))
            .and_modify(|e| {
                if head.epoch > *e {
                    *e = head.epoch;
                }
            })
            .or_insert(head.epoch);
        Ok(())
    }

    fn fsync_head(&mut self, _world: WorldKind, _cell: CellId) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::FsyncHead)?;
        self.op_log.push(StoreOp::FsyncHead);
        Ok(())
    }

    fn read_committed_head(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Option<CommittedHead>, LedgerRefusal> {
        Ok(self.heads.get(&(world, cell)).copied())
    }

    fn fsync_dir(&mut self, _world: WorldKind, _cell: CellId) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::FsyncDir)?;
        self.op_log.push(StoreOp::FsyncDir);
        Ok(())
    }

    fn acquire_writer_lease(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<WriterLease, LedgerRefusal> {
        if let Some(&active) = self.active_epochs.get(&(world, cell))
            && epoch < active
        {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: format!("stale epoch {epoch} fenced by active epoch {active}"),
            });
        }
        let key = (world, cell, epoch);
        if self.leases.contains_key(&key) {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: "exclusive writer lease already held for this (world, cell, epoch)"
                    .to_string(),
            });
        }
        let token = self.next_lease_token;
        self.next_lease_token = self.next_lease_token.saturating_add(1);
        self.leases.insert(key, token);
        self.active_epochs
            .entry((world, cell))
            .and_modify(|e| {
                if epoch > *e {
                    *e = epoch;
                }
            })
            .or_insert(epoch);
        Ok(WriterLease {
            world,
            cell,
            epoch,
            token,
        })
    }

    fn release_writer_lease(&mut self, lease: WriterLease) -> Result<(), LedgerRefusal> {
        let key = (lease.world, lease.cell, lease.epoch);
        if self.leases.get(&key).copied() == Some(lease.token) {
            self.leases.remove(&key);
            Ok(())
        } else {
            Err(LedgerRefusal::WriterConflict {
                cell: lease.cell,
                epoch: lease.epoch,
                detail: "attempted to release non-active writer lease".to_string(),
            })
        }
    }

    fn is_writer_lease_active(&self, lease: WriterLease) -> bool {
        if let Some(&active) = self.active_epochs.get(&(lease.world, lease.cell))
            && lease.epoch < active
        {
            return false;
        }
        self.leases
            .get(&(lease.world, lease.cell, lease.epoch))
            .copied()
            == Some(lease.token)
    }

    fn active_epoch(&self, world: WorldKind, cell: CellId) -> Result<Option<u64>, LedgerRefusal> {
        Ok(self
            .active_epochs
            .get(&(world, cell))
            .copied()
            .or_else(|| self.heads.get(&(world, cell)).map(|h| h.epoch)))
    }

    fn record_epoch_handover(
        &mut self,
        world: WorldKind,
        handover: EpochHandover,
    ) -> Result<(), LedgerRefusal> {
        let cell = handover.cell;
        // Fence any lease at or below from_epoch.
        self.leases
            .retain(|&(w, c, e), _| !(w == world && c == cell && e <= handover.from_epoch));
        self.active_epochs.insert((world, cell), handover.to_epoch);
        let list = self.handovers.entry((world, cell)).or_default();
        if !list.contains(&handover) {
            list.push(handover);
            list.sort_by_key(|h| (h.from_epoch, h.to_epoch));
        }
        Ok(())
    }

    fn read_epoch_handovers(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Vec<EpochHandover>, LedgerRefusal> {
        Ok(self
            .handovers
            .get(&(world, cell))
            .cloned()
            .unwrap_or_default())
    }

    fn list_cas_digests(&self, world: WorldKind) -> Result<Vec<Digest32>, LedgerRefusal> {
        Ok(self
            .cas
            .keys()
            .filter_map(|&(w, d)| if w == world { Some(d) } else { None })
            .collect())
    }

    fn delete_cas_object(
        &mut self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<bool, LedgerRefusal> {
        Ok(self.cas.remove(&(world, digest)).is_some())
    }

    fn put_high_water_witness(
        &mut self,
        world: WorldKind,
        witness: HighWaterWitness,
    ) -> Result<(), LedgerRefusal> {
        let list = self.high_water_witnesses.entry(world).or_default();
        if !list.contains(&witness) {
            list.push(witness);
            list.sort();
        }
        Ok(())
    }

    fn read_high_water_witnesses(
        &self,
        world: WorldKind,
    ) -> Result<Vec<HighWaterWitness>, LedgerRefusal> {
        Ok(self
            .high_water_witnesses
            .get(&world)
            .cloned()
            .unwrap_or_default())
    }

    fn record_restore_reconciliation(
        &mut self,
        world: WorldKind,
        rec: RestoreReconciliation,
    ) -> Result<(), LedgerRefusal> {
        self.restore_reconciliations
            .entry(world)
            .or_default()
            .push(rec);
        Ok(())
    }

    fn read_restore_reconciliations(
        &self,
        world: WorldKind,
    ) -> Result<Vec<RestoreReconciliation>, LedgerRefusal> {
        Ok(self
            .restore_reconciliations
            .get(&world)
            .cloned()
            .unwrap_or_default())
    }

    fn quarantine_cell(&mut self, info: QuarantineInfo) {
        self.op_log.push(StoreOp::Quarantine);
        self.quarantines
            .entry((info.world, info.cell))
            .or_insert(info);
    }

    fn quarantine_info(&self, world: WorldKind, cell: CellId) -> Option<QuarantineInfo> {
        self.quarantines.get(&(world, cell)).cloned()
    }

    fn cell_mac_key(&self, world: WorldKind, cell: CellId) -> Option<CellMacKey> {
        Some(
            self.mac_keys
                .get(&(world, cell))
                .copied()
                .unwrap_or_else(|| CellMacKey::derive_for_test(&self.key_seed, world, cell)),
        )
    }
}

// ============================================================================
// Verification & Recovery (INV-LEDGER-6: multi-segment, handovers, quarantine)
// ============================================================================

/// Read-only verification summary returned by [`verify_cell`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VerifyReport {
    pub head: Option<CommittedHead>,
    pub record_count: u64,
    pub committed_end_offset: usize,
    pub uncommitted_tail_bytes: usize,
    pub segment_version: Option<u16>,
    /// Index of the segment holding the final committed record (`0` when unrotated).
    pub last_committed_segment_index: u64,
    /// Total segments holding committed records across verified epochs.
    pub segment_count: usize,
}

/// Recovery summary returned by [`recover_cell`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecoveryReport {
    pub recovered_head: Option<CommittedHead>,
    pub record_count: u64,
    pub committed_end_offset: usize,
    pub abandoned_tail_bytes: usize,
    pub segment_version: Option<u16>,
    /// Index of the segment holding the final committed record (`0` when unrotated).
    pub last_committed_segment_index: u64,
    /// Total segments holding committed records across verified epochs.
    pub segment_count: usize,
}

#[derive(Clone, Copy)]
struct CellCoord {
    world: WorldKind,
    cell: CellId,
    epoch: u64,
}

fn quarantine_and_err<S: Store>(
    store: &mut S,
    coord: CellCoord,
    seq: Option<u64>,
    segment_len: usize,
    detail: String,
    sink: &mut dyn TraceSink,
) -> LedgerRefusal {
    store.quarantine_cell(QuarantineInfo {
        world: coord.world,
        cell: coord.cell,
        detail: detail.clone(),
        preserved_segment_len: segment_len,
    });
    sink.emit(LedgerTraceEvent {
        event: "cell_quarantined",
        world: coord.world,
        cell: coord.cell,
        epoch: coord.epoch,
        seq,
        digest: None,
        body: None,
        refusal_code: Some(235),
        exit_code: Some(8),
        detail: detail.clone(),
    });
    LedgerRefusal::DigestMismatch {
        cell: coord.cell,
        detail,
        quarantined: true,
    }
}

/// Trace a verified handover chain ending at `end_epoch`, returning `(epochs_ascending, handovers_ascending)`.
///
/// Every handover in the returned chain has its keyed BLAKE3 MAC verified under `mac_key`.
fn resolve_verified_handover_chain(
    handovers: &[EpochHandover],
    mac_key: &CellMacKey,
    world: WorldKind,
    cell: CellId,
    end_epoch: u64,
) -> Result<(Vec<u64>, Vec<EpochHandover>), String> {
    let mut chain_handovers = Vec::new();
    let mut epochs = vec![end_epoch];
    let mut cursor = end_epoch;
    let mut visited = BTreeSet::new();
    visited.insert(cursor);

    while let Some(ho) = handovers
        .iter()
        .find(|h| h.cell == cell && h.to_epoch == cursor)
    {
        if !ho.verify_mac(mac_key, world) {
            return Err(format!(
                "forged EpochHandover MAC for transition {} -> {}",
                ho.from_epoch, ho.to_epoch
            ));
        }
        if ho.from_epoch >= ho.to_epoch {
            return Err(format!(
                "non-monotonic EpochHandover {} -> {}",
                ho.from_epoch, ho.to_epoch
            ));
        }
        if !visited.insert(ho.from_epoch) {
            return Err(format!("cyclic EpochHandover at epoch {}", ho.from_epoch));
        }
        chain_handovers.push(*ho);
        epochs.push(ho.from_epoch);
        cursor = ho.from_epoch;
    }

    epochs.reverse();
    chain_handovers.reverse();
    Ok((epochs, chain_handovers))
}

/// Verify whether a valid MAC-authenticated handover chain leads from `from_epoch` to `to_epoch`.
fn has_valid_handover_path(
    handovers: &[EpochHandover],
    mac_key: &CellMacKey,
    world: WorldKind,
    cell: CellId,
    from_epoch: u64,
    to_epoch: u64,
) -> Result<Option<Vec<EpochHandover>>, String> {
    if from_epoch == to_epoch {
        return Ok(Some(Vec::new()));
    }
    if to_epoch < from_epoch {
        return Ok(None);
    }
    let (epochs, chain) =
        resolve_verified_handover_chain(handovers, mac_key, world, cell, to_epoch)?;
    if let Some(pos) = epochs.iter().position(|&e| e == from_epoch) {
        Ok(Some(chain[pos..].to_vec()))
    } else {
        Ok(None)
    }
}

/// Internal multi-segment / multi-epoch prefix verifier returning both report and decoded records.
fn verify_committed_prefix_internal<S: Store>(
    store: &mut S,
    world: WorldKind,
    cell: CellId,
    epoch: u64,
    sink: &mut dyn TraceSink,
) -> Result<(VerifyReport, Vec<(LedgerRecord, Digest32)>), LedgerRefusal> {
    let coord = CellCoord { world, cell, epoch };
    if let Some(q) = store.quarantine_info(world, cell) {
        return Err(LedgerRefusal::DigestMismatch {
            cell,
            detail: format!("cell already quarantined: {}", q.detail),
            quarantined: true,
        });
    }

    let head_opt = store.read_committed_head(world, cell)?;

    let Some(head) = head_opt else {
        // No durable CommittedHead exists yet; any bytes present across any segment of `epoch`
        // are uncommitted tail bytes beyond offset 0.
        let seg_indices = store.list_segment_indices(world, cell, epoch)?;
        let mut tail_total = 0usize;
        for seg_idx in seg_indices {
            tail_total = tail_total.saturating_add(
                store
                    .read_segment_part_bytes(world, cell, epoch, seg_idx)?
                    .len(),
            );
        }
        let report = VerifyReport {
            head: None,
            record_count: 0,
            committed_end_offset: 0,
            uncommitted_tail_bytes: tail_total,
            segment_version: None,
            last_committed_segment_index: 0,
            segment_count: 0,
        };
        sink.emit(LedgerTraceEvent {
            event: "verify_ok",
            world,
            cell,
            epoch,
            seq: None,
            digest: None,
            body: None,
            refusal_code: None,
            exit_code: None,
            detail: format!("empty committed prefix; uncommitted_tail_bytes={tail_total}"),
        });
        return Ok((report, Vec::new()));
    };

    let seg0_len_for_diag = store.read_segment_part_bytes(world, cell, epoch, 0)?.len();

    // 1. Independently verify CommittedHead MAC under the per-cell key kept outside every segment.
    let Some(mac_key) = store.cell_mac_key(world, cell) else {
        return Err(quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            seg0_len_for_diag,
            "missing per-cell MAC key for CommittedHead verification".to_string(),
            sink,
        ));
    };
    if !head.verify_mac(&mac_key, world) {
        return Err(quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            seg0_len_for_diag,
            "CommittedHead MAC verification failed (forged or corrupted head)".to_string(),
            sink,
        ));
    }
    if head.cell != cell {
        return Err(quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            seg0_len_for_diag,
            format!(
                "CommittedHead cell mismatch: head=({}, {}) expected=({cell}, {epoch})",
                head.cell, head.epoch
            ),
            sink,
        ));
    }

    let handovers = store.read_epoch_handovers(world, cell)?;

    // If `epoch > head.epoch`, a MAC-verified handover path must connect `head.epoch` -> `epoch`
    // and every handover along that post-head suffix must pin `(Some(head.seq), head.digest)`.
    let mut post_head_epochs: Vec<u64> = Vec::new();
    if head.epoch != epoch {
        let valid_post = has_valid_handover_path(
            &handovers, &mac_key, world, cell, head.epoch, epoch,
        )
        .map_err(|detail| {
            quarantine_and_err(
                store,
                coord,
                Some(head.seq),
                seg0_len_for_diag,
                detail,
                sink,
            )
        })?;
        let Some(post_chain) = valid_post else {
            return Err(quarantine_and_err(
                store,
                coord,
                Some(head.seq),
                seg0_len_for_diag,
                format!(
                    "CommittedHead cell/epoch mismatch: head=({}, {}) expected=({cell}, {epoch})",
                    head.cell, head.epoch
                ),
                sink,
            ));
        };
        for ho in &post_chain {
            if ho.handover_seq != Some(head.seq) || ho.handover_digest != head.digest {
                return Err(quarantine_and_err(
                    store,
                    coord,
                    Some(head.seq),
                    seg0_len_for_diag,
                    format!(
                        "EpochHandover {} -> {} does not match CommittedHead seq {} digest {}",
                        ho.from_epoch, ho.to_epoch, head.seq, head.digest
                    ),
                    sink,
                ));
            }
            post_head_epochs.push(ho.to_epoch);
        }
    }

    // 2. Resolve the full epoch chain ending at `head.epoch`.
    let (epoch_chain, handover_chain) = resolve_verified_handover_chain(
        &handovers, &mac_key, world, cell, head.epoch,
    )
    .map_err(|detail| {
        quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            seg0_len_for_diag,
            detail,
            sink,
        )
    })?;

    // 3. Walk every epoch and rotated segment in ascending order, verifying header (N / N-1),
    //    frame CRC-32C, record decode, contiguous seq, continuous `prev` hash chain across
    //    both rotated segments and epoch handovers, and CAS body/chunk digests.
    let mut expected_prev = GENESIS_PREV;
    let mut expected_seq: u64 = 0;
    let mut records: Vec<(LedgerRecord, Digest32)> = Vec::new();
    let mut last_segment_version: Option<u16> = None;
    let mut committed_end_offset: usize = 0;
    let mut last_committed_segment_index: u64 = 0;
    let mut committed_segment_count: usize = 0;
    let mut uncommitted_tail_bytes: usize = 0;

    for (ep_idx, &ep) in epoch_chain.iter().enumerate() {
        let is_final_epoch = ep_idx + 1 == epoch_chain.len();
        let target_end_seq: Option<u64> = if is_final_epoch {
            Some(head.seq)
        } else {
            handover_chain[ep_idx].handover_seq
        };
        let target_end_digest: Option<Digest32> = if is_final_epoch {
            Some(head.digest)
        } else {
            Some(handover_chain[ep_idx].handover_digest)
        };

        let Some(end_seq_inclusive) = target_end_seq else {
            // Prior epoch committed 0 records before handing over.
            if let Some(d) = target_end_digest
                && d != expected_prev
            {
                return Err(quarantine_and_err(
                    store,
                    coord,
                    None,
                    seg0_len_for_diag,
                    format!("empty epoch {ep} handover digest mismatch"),
                    sink,
                ));
            }
            continue;
        };

        // If an earlier handover already brought `expected_seq > end_seq_inclusive`, this epoch
        // committed zero new records before handing over again.
        if expected_seq > end_seq_inclusive {
            if let Some(d) = target_end_digest
                && d != expected_prev
            {
                return Err(quarantine_and_err(
                    store,
                    coord,
                    Some(end_seq_inclusive),
                    seg0_len_for_diag,
                    format!("zero-record epoch {ep} handover digest mismatch"),
                    sink,
                ));
            }
            continue;
        }

        let seg_indices = store.list_segment_indices(world, cell, ep)?;
        if seg_indices.is_empty() {
            return Err(quarantine_and_err(
                store,
                coord,
                Some(expected_seq),
                0,
                format!("missing segment bytes for epoch {ep} while expecting seq {expected_seq}"),
                sink,
            ));
        }

        let mut reached_epoch_end = false;
        for &seg_idx in &seg_indices {
            let segment = store.read_segment_part_bytes(world, cell, ep, seg_idx)?;
            if reached_epoch_end {
                // Segments strictly after the segment holding `head.seq` in the final epoch are
                // uncommitted rotated tail bytes.
                if is_final_epoch {
                    uncommitted_tail_bytes = uncommitted_tail_bytes.saturating_add(segment.len());
                }
                continue;
            }

            let (header, mut rest) = match SegmentHeader::decode_canonical(&segment) {
                Ok(parsed) => parsed,
                Err(err @ LedgerRefusal::UnsupportedSegmentVersion { .. }) => {
                    sink.emit(LedgerTraceEvent {
                        event: "verify_refused",
                        world,
                        cell,
                        epoch: ep,
                        seq: Some(head.seq),
                        digest: Some(head.digest),
                        body: None,
                        refusal_code: Some(err.code()),
                        exit_code: Some(err.exit_code()),
                        detail: err.fix(),
                    });
                    return Err(err);
                }
                Err(other) => {
                    return Err(quarantine_and_err(
                        store,
                        coord,
                        Some(expected_seq),
                        segment.len(),
                        format!(
                            "corrupt SegmentHeader inside committed prefix (epoch {ep}, seg {seg_idx}): {other}"
                        ),
                        sink,
                    ));
                }
            };
            if header.cell != cell || header.epoch != ep {
                return Err(quarantine_and_err(
                    store,
                    coord,
                    Some(expected_seq),
                    segment.len(),
                    format!(
                        "SegmentHeader cell/epoch mismatch: header=({}, {}) expected=({cell}, {ep})",
                        header.cell, header.epoch
                    ),
                    sink,
                ));
            }
            last_segment_version = Some(header.version);
            committed_segment_count += 1;
            let mut seg_offset = SEGMENT_HEADER_LEN;

            while !rest.is_empty() && expected_seq <= end_seq_inclusive {
                let (frame, consumed, next_rest) = match Frame::decode_next(rest) {
                    Ok(parsed) => parsed,
                    Err(frame_err) => {
                        return Err(quarantine_and_err(
                            store,
                            coord,
                            Some(expected_seq),
                            segment.len(),
                            format!(
                                "frame failure inside committed prefix at seq {expected_seq}: {frame_err}"
                            ),
                            sink,
                        ));
                    }
                };

                let record = match LedgerRecord::decode_canonical(&frame.record) {
                    Ok(rec) => rec,
                    Err(err) => {
                        return Err(quarantine_and_err(
                            store,
                            coord,
                            Some(expected_seq),
                            segment.len(),
                            format!(
                                "record decode failure inside committed prefix at seq {expected_seq}: {err}"
                            ),
                            sink,
                        ));
                    }
                };

                if record.cell != cell || record.epoch != ep || record.seq != expected_seq {
                    return Err(quarantine_and_err(
                        store,
                        coord,
                        Some(expected_seq),
                        segment.len(),
                        format!(
                            "record coordinate mismatch at seq {expected_seq}: got ({}, epoch {}, seq {})",
                            record.cell, record.epoch, record.seq
                        ),
                        sink,
                    ));
                }

                if record.prev != expected_prev {
                    return Err(quarantine_and_err(
                        store,
                        coord,
                        Some(expected_seq),
                        segment.len(),
                        format!("hash chain prev mismatch at seq {expected_seq}"),
                        sink,
                    ));
                }

                // Verify referenced CAS body (raw BD-012 blob OR FMT-CAS-1 chunked Merkle tree).
                if let Err(cas_err) = verify_stored_cas_body(store, world, cell, record.body) {
                    return Err(quarantine_and_err(
                        store,
                        coord,
                        Some(expected_seq),
                        segment.len(),
                        format!(
                            "CAS verification failed at seq {expected_seq} ({}): {cas_err}",
                            record.body
                        ),
                        sink,
                    ));
                }

                let rec_digest = record_bytes_digest(&frame.record);
                expected_prev = rec_digest;
                seg_offset += consumed;
                rest = next_rest;
                records.push((record, rec_digest));
                expected_seq = expected_seq.saturating_add(1);
            }

            if expected_seq > end_seq_inclusive {
                reached_epoch_end = true;
                if is_final_epoch {
                    committed_end_offset = seg_offset;
                    last_committed_segment_index = seg_idx;
                    uncommitted_tail_bytes = uncommitted_tail_bytes
                        .saturating_add(segment.len().saturating_sub(seg_offset));
                }
            }
        }

        if !reached_epoch_end {
            return Err(quarantine_and_err(
                store,
                coord,
                Some(expected_seq),
                seg0_len_for_diag,
                format!(
                    "truncated committed prefix in epoch {ep}: stopped before seq {end_seq_inclusive} (at seq {expected_seq})"
                ),
                sink,
            ));
        }

        if let Some(want_digest) = target_end_digest
            && expected_prev != want_digest
        {
            return Err(quarantine_and_err(
                store,
                coord,
                Some(end_seq_inclusive),
                seg0_len_for_diag,
                format!(
                    "CommittedHead/handover digest mismatch at seq {end_seq_inclusive}: expected {want_digest} computed {expected_prev}"
                ),
                sink,
            ));
        }
    }

    // Any bytes written into post-head handed-over epochs are uncommitted tail bytes.
    for &post_ep in &post_head_epochs {
        for seg_idx in store.list_segment_indices(world, cell, post_ep)? {
            uncommitted_tail_bytes = uncommitted_tail_bytes.saturating_add(
                store
                    .read_segment_part_bytes(world, cell, post_ep, seg_idx)?
                    .len(),
            );
        }
    }

    let record_count = head.seq.saturating_add(1);
    sink.emit(LedgerTraceEvent {
        event: "verify_ok",
        world,
        cell,
        epoch,
        seq: Some(head.seq),
        digest: Some(head.digest),
        body: None,
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "verified {record_count} record(s) across {committed_segment_count} segment(s), header v{}, tail={uncommitted_tail_bytes}B",
            last_segment_version.unwrap_or(SEGMENT_VERSION_CURRENT)
        ),
    });

    Ok((
        VerifyReport {
            head: Some(head),
            record_count,
            committed_end_offset,
            uncommitted_tail_bytes,
            segment_version: last_segment_version,
            last_committed_segment_index,
            segment_count: committed_segment_count,
        },
        records,
    ))
}

/// Verify a cell's committed prefix without modifying or repairing any bytes in place.
///
/// Any length, CRC-32C, hash-chain, CAS body/chunk, handover MAC, or `CommittedHead` MAC
/// mismatch inside the committed prefix quarantines the cell (`235 DigestMismatch`, exit `8`)
/// while keeping raw bytes intact for diagnosis.
pub fn verify_cell<S: Store>(
    store: &mut S,
    world: WorldKind,
    cell: CellId,
    epoch: u64,
    sink: &mut dyn TraceSink,
) -> Result<VerifyReport, LedgerRefusal> {
    let (report, _) = verify_committed_prefix_internal(store, world, cell, epoch, sink)?;
    Ok(report)
}

/// Recover a cell on restart (`INV-LEDGER-6`).
///
/// Only bytes strictly beyond the independently verified [`CommittedHead`] (including any
/// uncommitted rotated segments or uncommitted tail in a newly handed-over epoch) may be
/// abandoned. Any corruption or truncation inside the committed prefix quarantines the cell
/// (`235 DigestMismatch`, exit `8`) and preserves all bytes untouched.
pub fn recover_cell<S: Store>(
    store: &mut S,
    world: WorldKind,
    cell: CellId,
    epoch: u64,
    sink: &mut dyn TraceSink,
) -> Result<RecoveryReport, LedgerRefusal> {
    let report = verify_cell(store, world, cell, epoch, sink)?;
    if report.uncommitted_tail_bytes > 0 {
        match report.head {
            None => {
                let seg_indices = store.list_segment_indices(world, cell, epoch)?;
                for seg_idx in seg_indices {
                    if seg_idx == 0 {
                        store.truncate_segment(world, cell, epoch, 0)?;
                        store.fsync_segment(world, cell, epoch)?;
                    } else {
                        store.truncate_segment_part(world, cell, epoch, seg_idx, 0)?;
                        store.fsync_segment_part(world, cell, epoch, seg_idx)?;
                    }
                }
                store.fsync_dir(world, cell)?;
            }
            Some(head) => {
                // Truncate trailing bytes in `last_committed_segment_index` of `head.epoch`.
                let last_seg = report.last_committed_segment_index;
                let last_len = store
                    .read_segment_part_bytes(world, cell, head.epoch, last_seg)?
                    .len();
                if last_len > report.committed_end_offset {
                    if last_seg == 0 {
                        store.truncate_segment(
                            world,
                            cell,
                            head.epoch,
                            report.committed_end_offset,
                        )?;
                        store.fsync_segment(world, cell, head.epoch)?;
                    } else {
                        store.truncate_segment_part(
                            world,
                            cell,
                            head.epoch,
                            last_seg,
                            report.committed_end_offset,
                        )?;
                        store.fsync_segment_part(world, cell, head.epoch, last_seg)?;
                    }
                }
                // Abandon any rotated segment strictly after `last_seg` in `head.epoch`.
                for seg_idx in store.list_segment_indices(world, cell, head.epoch)? {
                    if seg_idx > last_seg {
                        store.truncate_segment_part(world, cell, head.epoch, seg_idx, 0)?;
                        store.fsync_segment_part(world, cell, head.epoch, seg_idx)?;
                    }
                }
                // Abandon any uncommitted bytes in a newly handed-over epoch > head.epoch.
                if epoch > head.epoch {
                    for seg_idx in store.list_segment_indices(world, cell, epoch)? {
                        if seg_idx == 0 {
                            store.truncate_segment(world, cell, epoch, 0)?;
                            store.fsync_segment(world, cell, epoch)?;
                        } else {
                            store.truncate_segment_part(world, cell, epoch, seg_idx, 0)?;
                            store.fsync_segment_part(world, cell, epoch, seg_idx)?;
                        }
                    }
                }
                store.fsync_dir(world, cell)?;
            }
        }
        sink.emit(LedgerTraceEvent {
            event: "recover_truncated_tail",
            world,
            cell,
            epoch,
            seq: report.head.map(|h| h.seq),
            digest: report.head.map(|h| h.digest),
            body: None,
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "abandoned {} uncommitted tail byte(s) beyond seg {} offset {}",
                report.uncommitted_tail_bytes,
                report.last_committed_segment_index,
                report.committed_end_offset
            ),
        });
    }
    Ok(RecoveryReport {
        recovered_head: report.head,
        record_count: report.record_count,
        committed_end_offset: report.committed_end_offset,
        abandoned_tail_bytes: report.uncommitted_tail_bytes,
        segment_version: report.segment_version,
        last_committed_segment_index: report.last_committed_segment_index,
        segment_count: report.segment_count,
    })
}

/// Record a MAC-authenticated [`EpochHandover`] advancing `(world, cell)` from `from_epoch`
/// to `to_epoch`, fencing any stale writer holding `<= from_epoch` (`INV-LEDGER-1`).
pub fn handover_cell_epoch<S: Store>(
    store: &mut S,
    world: WorldKind,
    cell: CellId,
    from_epoch: u64,
    to_epoch: u64,
    sink: &mut dyn TraceSink,
) -> Result<EpochHandover, LedgerRefusal> {
    if to_epoch <= from_epoch {
        return Err(LedgerRefusal::WriterConflict {
            cell,
            epoch: to_epoch,
            detail: format!("handover target epoch {to_epoch} must exceed from_epoch {from_epoch}"),
        });
    }
    if let Some(q) = store.quarantine_info(world, cell) {
        return Err(LedgerRefusal::DigestMismatch {
            cell,
            detail: format!("cannot hand over quarantined cell: {}", q.detail),
            quarantined: true,
        });
    }
    if let Some(active) = store.active_epoch(world, cell)?
        && active > from_epoch
    {
        return Err(LedgerRefusal::WriterConflict {
            cell,
            epoch: from_epoch,
            detail: format!(
                "stale handover source epoch {from_epoch} behind active epoch {active}"
            ),
        });
    }

    let report = recover_cell(store, world, cell, from_epoch, sink)?;
    let (handover_seq, handover_digest) = match report.recovered_head {
        Some(h) => (Some(h.seq), h.digest),
        None => (None, GENESIS_PREV),
    };
    let Some(mac_key) = store.cell_mac_key(world, cell) else {
        return Err(LedgerRefusal::StoreIo {
            op: "cell_mac_key",
            detail: "missing per-cell MAC key for EpochHandover".to_string(),
        });
    };
    let handover = EpochHandover::new_authenticated(
        &mac_key,
        world,
        cell,
        from_epoch,
        to_epoch,
        handover_seq,
        handover_digest,
    );
    store.record_epoch_handover(world, handover)?;
    store.fsync_dir(world, cell)?;

    sink.emit(LedgerTraceEvent {
        event: "epoch_handover",
        world,
        cell,
        epoch: to_epoch,
        seq: handover_seq,
        digest: Some(handover_digest),
        body: None,
        refusal_code: None,
        exit_code: None,
        detail: format!("handover {from_epoch} -> {to_epoch}"),
    });
    Ok(handover)
}

// ============================================================================
// High-Water Witness Recovery Quarantine (ADR-LEDGER-08, INV-LEDGER-8, 233)
// ============================================================================

/// Inspect whether `world` lies below any recorded external [`HighWaterWitness`] without
/// a subsequent performed `RestoreReconciled` reconciliation (`ADR-LEDGER-08`, `INV-LEDGER-8`).
///
/// Returns `Ok(Some(report))` when recovery quarantine is active (reads work, every action
/// verb must refuse `233 StaleAnchor`), or `Ok(None)` when all witnesses are satisfied.
pub fn check_recovery_quarantine<S: Store>(
    store: &S,
    world: WorldKind,
) -> Result<Option<RecoveryQuarantineReport>, LedgerRefusal> {
    let witnesses = store.read_high_water_witnesses(world)?;
    if witnesses.is_empty() {
        return Ok(None);
    }
    let reconciliations = store.read_restore_reconciliations(world)?;
    let mut reconciled = BTreeSet::new();
    for rec in &reconciliations {
        if rec.act_id.as_str() == RestoreReconciled::ACT_ID {
            for &w in &rec.reconciled_witnesses {
                reconciled.insert(w);
            }
        }
    }

    let mut unmet = Vec::new();
    for w in witnesses {
        if reconciled.contains(&w) {
            continue;
        }
        let head = store.read_committed_head(world, w.cell)?;
        let satisfied = match head {
            Some(h) if h.seq > w.seq => true,
            Some(h) if h.seq == w.seq && h.digest == w.digest => true,
            _ => false,
        };
        if !satisfied {
            unmet.push((w, head.map(|h| (h.seq, h.digest))));
        }
    }

    if unmet.is_empty() {
        Ok(None)
    } else {
        Ok(Some(RecoveryQuarantineReport {
            world,
            unmet_witnesses: unmet,
        }))
    }
}

/// Action-verb authority guard (`INV-LEDGER-8`, `ADR-LEDGER-08`): refuses `233 StaleAnchor`
/// (exit `6`) whenever the restored store lies below any unreconciled [`HighWaterWitness`].
pub fn guard_action_authority<S: Store>(
    store: &S,
    world: WorldKind,
    cell_for_trace: CellId,
    sink: &mut dyn TraceSink,
) -> Result<(), LedgerRefusal> {
    if let Some(report) = check_recovery_quarantine(store, world)? {
        let first = report.unmet_witnesses[0].0;
        let detail = format!(
            "recovery quarantine active: {} ({:?}) head below HighWaterWitness seq {} ({}); perform RestoreReconciled",
            first.cell.canonical_id(),
            first.kind,
            first.seq,
            first.digest
        );
        let err = LedgerRefusal::StaleAnchor { detail };
        sink.emit(LedgerTraceEvent {
            event: "recovery_quarantine_refused",
            world,
            cell: cell_for_trace,
            epoch: 0,
            seq: Some(first.seq),
            digest: Some(first.digest),
            body: None,
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.fix(),
        });
        return Err(err);
    }
    Ok(())
}

/// Record a performed `RestoreReconciled` human reconciliation act (`ADR-LEDGER-08`) to lift
/// recovery quarantine once external effects and physical facts have been reconciled.
pub fn reconcile_restore<S: Store>(
    store: &mut S,
    world: WorldKind,
    reconciliation: RestoreReconciliation,
    sink: &mut dyn TraceSink,
) -> Result<(), LedgerRefusal> {
    if reconciliation.act_id.as_str() != RestoreReconciled::ACT_ID {
        return Err(LedgerRefusal::InvalidInput {
            detail: format!(
                "only performed {} clears recovery quarantine (got {})",
                RestoreReconciled::ACT_ID,
                reconciliation.act_id
            ),
        });
    }
    let count = reconciliation.reconciled_witnesses.len();
    let act_digest = reconciliation.act_digest;
    store.record_restore_reconciliation(world, reconciliation)?;
    sink.emit(LedgerTraceEvent {
        event: "restore_reconciled",
        world,
        cell: CellId::Quarantine,
        epoch: 0,
        seq: None,
        digest: Some(act_digest),
        body: None,
        refusal_code: None,
        exit_code: None,
        detail: format!("reconciled {count} HighWaterWitness entry(ies) via RestoreReconciled"),
    });
    Ok(())
}

// ============================================================================
// Single-Writer LedgerWriter (INV-LEDGER-1, INV-LEDGER-4..6, INV-LEDGER-8, INV-P4)
// ============================================================================

/// Parameters for appending one record through [`LedgerWriter`].
#[derive(Clone, Debug)]
pub struct AppendRequest {
    pub world: WorldKind,
    pub kind: RecordKind,
    pub body_bytes: Vec<u8>,
    pub deps: Vec<(CellId, u64)>,
    pub recorded: RecordTime,
    pub metadata: MetadataContract,
    /// Optional explicit sequence assertion; if `Some(seq)` does not equal the next
    /// contiguous sequence number, append refuses with [`LedgerRefusal::SequenceViolation`].
    pub expected_seq: Option<u64>,
}

/// Committed append receipt returned by [`LedgerWriter::append`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommittedRecord {
    pub record: LedgerRecord,
    pub digest: Digest32,
    pub head: CommittedHead,
}

/// Exclusive single-writer handle for one `(world, cell, epoch)` ledger cell.
#[derive(Debug)]
pub struct LedgerWriter {
    world: WorldKind,
    cell: CellId,
    epoch: u64,
    lease: WriterLease,
    next_seq: u64,
    last_digest: Digest32,
    header_written: bool,
    active_segment_index: u64,
    active_segment_bytes: usize,
    rotation_threshold_bytes: usize,
    head: Option<CommittedHead>,
}

impl LedgerWriter {
    // Keep a writer until the whole operation (including dependent writes) has
    // returned. A refusal, injected crash or I/O error must also release it.
    fn with_writer<S, P, T, E>(
        store: &mut S,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        sink: &mut dyn TraceSink,
        preflight: impl FnOnce(&mut S, &mut dyn TraceSink) -> Result<P, LedgerRefusal>,
        action: impl FnOnce(&mut Self, &mut S, &mut dyn TraceSink, P) -> Result<T, E>,
    ) -> Result<T, E>
    where
        S: Store,
        E: From<LedgerRefusal>,
    {
        let (mut writer, checked) = Self::open_checked(
            store,
            world,
            cell,
            epoch,
            DEFAULT_SEGMENT_ROTATION_BYTES,
            sink,
            preflight,
        )?;
        let result = action(&mut writer, store, sink, checked);
        let released = writer.close(store);
        match result {
            Err(error) => Err(error),
            Ok(value) => released.map(|()| value).map_err(E::from),
        }
    }

    /// Open an exclusive writer for `(world, cell, epoch)` with the default 64 MiB segment
    /// rotation threshold ([`DEFAULT_SEGMENT_ROTATION_BYTES`]).
    ///
    /// Refuses competing or stale-fence writers (`231`), refuses opening a new epoch without
    /// a recorded [`EpochHandover`] (`231`), and recovers any uncommitted tail strictly beyond
    /// the independently verified `CommittedHead`.
    pub fn open<S: Store>(
        store: &mut S,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, LedgerRefusal> {
        Self::open_with_rotation_bytes(
            store,
            world,
            cell,
            epoch,
            DEFAULT_SEGMENT_ROTATION_BYTES,
            sink,
        )
    }

    // A sequenced batch must be eligible for each target writer before making
    // its journal decision durable. Opening a writer rechecks the same fences.
    fn check_open<S: Store>(
        store: &S,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<(), LedgerRefusal> {
        if let Some(q) = store.quarantine_info(world, cell) {
            return Err(LedgerRefusal::DigestMismatch {
                cell,
                detail: format!("cannot open writer on quarantined cell: {}", q.detail),
                quarantined: true,
            });
        }

        // Enforce stale-fence epoch guard and mandatory recorded EpochHandover BEFORE acquiring
        // lease or mutating cell state (never quarantines a healthy cell on stale-epoch open).
        if let Some(active) = store.active_epoch(world, cell)?
            && epoch < active
        {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: format!(
                    "stale-fence competing writer epoch {epoch} refused (active epoch is {active})"
                ),
            });
        }
        if let Some(head) = store.read_committed_head(world, cell)? {
            if epoch < head.epoch {
                return Err(LedgerRefusal::WriterConflict {
                    cell,
                    epoch,
                    detail: format!(
                        "stale-fence writer epoch {epoch} behind committed head epoch {}",
                        head.epoch
                    ),
                });
            }
            if epoch > head.epoch {
                let handovers = store.read_epoch_handovers(world, cell)?;
                let Some(mac_key) = store.cell_mac_key(world, cell) else {
                    return Err(LedgerRefusal::StoreIo {
                        op: "cell_mac_key",
                        detail: "missing per-cell MAC key".to_string(),
                    });
                };
                let valid_path =
                    has_valid_handover_path(&handovers, &mac_key, world, cell, head.epoch, epoch)
                        .map_err(|detail| LedgerRefusal::DigestMismatch {
                        cell,
                        detail,
                        quarantined: false,
                    })?;
                if valid_path.is_none() {
                    return Err(LedgerRefusal::WriterConflict {
                        cell,
                        epoch,
                        detail: format!(
                            "cannot start new epoch {epoch} from epoch {} without a recorded EpochHandover",
                            head.epoch
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    /// Open an exclusive writer with an explicit segment rotation threshold in bytes.
    pub fn open_with_rotation_bytes<S: Store>(
        store: &mut S,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        rotation_threshold_bytes: usize,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, LedgerRefusal> {
        Self::open_checked(
            store,
            world,
            cell,
            epoch,
            rotation_threshold_bytes,
            sink,
            |_, _| Ok(()),
        )
        .map(|(writer, ())| writer)
    }

    // A sequencer must check retained decisions under the exclusive lease,
    // before recovery discards even uncommitted evidence of a failed write.
    fn open_checked<S: Store, P>(
        store: &mut S,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        rotation_threshold_bytes: usize,
        sink: &mut dyn TraceSink,
        preflight: impl FnOnce(&mut S, &mut dyn TraceSink) -> Result<P, LedgerRefusal>,
    ) -> Result<(Self, P), LedgerRefusal> {
        Self::check_open(store, world, cell, epoch)?;
        let lease = store.acquire_writer_lease(world, cell, epoch)?;
        let checked = preflight(store, sink).and_then(|value| {
            recover_cell(store, world, cell, epoch, sink).map(|report| (value, report))
        });
        let (value, recovery) = match checked {
            Ok(rec) => rec,
            Err(err) => {
                let _ = store.release_writer_lease(lease);
                return Err(err);
            }
        };

        let (next_seq, last_digest, header_written, active_segment_index, active_segment_bytes) =
            match recovery.recovered_head {
                Some(head) if head.epoch == epoch => (
                    head.seq.saturating_add(1),
                    head.digest,
                    true,
                    recovery.last_committed_segment_index,
                    recovery.committed_end_offset,
                ),
                Some(head) => (head.seq.saturating_add(1), head.digest, false, 0, 0),
                None => (0, GENESIS_PREV, false, 0, 0),
            };

        sink.emit(LedgerTraceEvent {
            event: "writer_opened",
            world,
            cell,
            epoch,
            seq: recovery.recovered_head.map(|h| h.seq),
            digest: recovery.recovered_head.map(|h| h.digest),
            body: None,
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "next_seq={next_seq} active_seg={active_segment_index} rotation_bytes={rotation_threshold_bytes}"
            ),
        });

        Ok((
            Self {
                world,
                cell,
                epoch,
                lease,
                next_seq,
                last_digest,
                header_written,
                active_segment_index,
                active_segment_bytes,
                rotation_threshold_bytes: rotation_threshold_bytes.max(SEGMENT_HEADER_LEN + 1),
                head: recovery.recovered_head,
            },
            value,
        ))
    }

    /// Override segment rotation threshold in bytes (useful for bounded rotation tests).
    #[must_use]
    pub fn with_rotation_threshold(mut self, bytes: usize) -> Self {
        self.rotation_threshold_bytes = bytes.max(SEGMENT_HEADER_LEN + 1);
        self
    }

    #[must_use]
    pub const fn world(&self) -> WorldKind {
        self.world
    }

    #[must_use]
    pub const fn cell(&self) -> CellId {
        self.cell
    }

    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    #[must_use]
    pub const fn next_seq(&self) -> u64 {
        self.next_seq
    }

    #[must_use]
    pub const fn committed_head(&self) -> Option<CommittedHead> {
        self.head
    }

    #[must_use]
    pub const fn active_segment_index(&self) -> u64 {
        self.active_segment_index
    }

    #[must_use]
    pub const fn active_segment_bytes(&self) -> usize {
        self.active_segment_bytes
    }

    /// Append one record enforcing all ledger invariants, register-before-resolve (`INV-P4`),
    /// recovery quarantine (`INV-LEDGER-8`), segment rotation, and strict durability order:
    /// 1. CAS object durable (`put_cas_object` + `fsync_cas`)
    /// 2. Segment header (if first record or rotated segment) + frame bytes durable
    /// 3. Authenticated `CommittedHead` durable (`write_committed_head` + `fsync_head`)
    /// 4. Directory entries fsynced (`fsync_dir`)
    pub fn append<S: Store>(
        &mut self,
        store: &mut S,
        req: AppendRequest,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedRecord, LedgerRefusal> {
        self.append_internal(store, req, None, sink)
    }

    /// Append one record whose body has already been stored durably in CAS (e.g., a chunked
    /// `FMT-CAS-1` Merkle object created via [`crate::cas::put_cas_chunked`]).
    pub fn append_with_prestored_body<S: Store>(
        &mut self,
        store: &mut S,
        req: AppendRequest,
        prestored_body_digest: Digest32,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedRecord, LedgerRefusal> {
        self.append_internal(store, req, Some(prestored_body_digest), sink)
    }

    /// Check the same cell write authority for cross-cell publication that relies on
    /// an existing observation without appending another record to its source cell.
    pub(crate) fn check_write_authority<S: Store>(
        &self,
        store: &mut S,
        sink: &mut dyn TraceSink,
    ) -> Result<(), LedgerRefusal> {
        // 1. Writer lease, stale-fence epoch, corruption quarantine, and recovery quarantine checks.
        if !store.is_writer_lease_active(self.lease) {
            let err = LedgerRefusal::WriterConflict {
                cell: self.cell,
                epoch: self.epoch,
                detail: "writer lease is no longer active (fenced)".to_string(),
            };
            self.emit_refusal(sink, Some(self.next_seq), &err);
            return Err(err);
        }
        if let Some(active) = store.active_epoch(self.world, self.cell)?
            && active > self.epoch
        {
            let err = LedgerRefusal::WriterConflict {
                cell: self.cell,
                epoch: self.epoch,
                detail: format!(
                    "stale-fence writer epoch {} superseded by active epoch {active}",
                    self.epoch
                ),
            };
            self.emit_refusal(sink, Some(self.next_seq), &err);
            return Err(err);
        }
        if let Some(q) = store.quarantine_info(self.world, self.cell) {
            return Err(LedgerRefusal::DigestMismatch {
                cell: self.cell,
                detail: format!("cannot append to quarantined cell: {}", q.detail),
                quarantined: true,
            });
        }
        // HighWaterWitness recovery quarantine check (INV-LEDGER-8, refusal 233 StaleAnchor).
        guard_action_authority(store, self.world, self.cell, sink)?;

        Ok(())
    }

    fn append_internal<S: Store>(
        &mut self,
        store: &mut S,
        req: AppendRequest,
        prestored_body_digest: Option<Digest32>,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedRecord, LedgerRefusal> {
        self.check_write_authority(store, sink)?;

        // 2. World isolation check (INV-LEDGER-4, refusal 244 CrossWorldMerge).
        if req.world != self.world {
            let err = LedgerRefusal::CrossWorldMerge {
                target: self.world,
                source: req.world,
            };
            self.emit_refusal(sink, None, &err);
            return Err(err);
        }

        // 3. Monotonic contiguous sequence check (INV-LEDGER-1).
        if let Some(expected) = req.expected_seq
            && expected != self.next_seq
        {
            let err = LedgerRefusal::SequenceViolation {
                cell: self.cell,
                expected: self.next_seq,
                got: expected,
            };
            self.emit_refusal(sink, Some(expected), &err);
            return Err(err);
        }

        // 4. Direct-identifier guard (INV-P10 / INV-LEDGER-5, refusal 215 PiiInRegister).
        if let Some(detector) = scan_for_direct_identifiers(&req.body_bytes) {
            let err = LedgerRefusal::PiiInRegister {
                cell: self.cell,
                detector,
            };
            self.emit_refusal(sink, Some(self.next_seq), &err);
            return Err(err);
        }

        if let Err(err) = crate::registers::validate_contract_write(
            self.cell,
            None,
            &req.body_bytes,
            &req.metadata,
        ) {
            self.emit_refusal(sink, Some(self.next_seq), &err);
            return Err(err);
        }

        // 5. Protected pseudonymous metadata guard (ADR-LEDGER-06 / INV-ID-4, refusal 216).
        if let Err(reason) = validate_metadata_contract(&req.metadata, &req.body_bytes) {
            let err = LedgerRefusal::MetadataUnlabelled {
                cell: self.cell,
                reason,
            };
            self.emit_refusal(sink, Some(self.next_seq), &err);
            return Err(err);
        }

        // 6. CAS body size bound (for inline raw bodies) or pre-stored CAS verification.
        let body_digest = match prestored_body_digest {
            None => {
                if req.body_bytes.len() > MAX_CAS_OBJECT_BYTES {
                    let len = u32::try_from(req.body_bytes.len()).unwrap_or(u32::MAX);
                    let err = LedgerRefusal::OversizeFrame {
                        len,
                        max: MAX_FRAME_RECORD_LEN,
                    };
                    self.emit_refusal(sink, Some(self.next_seq), &err);
                    return Err(err);
                }
                compute_cas_digest(&req.body_bytes)
            }
            Some(digest) => {
                if let Err(err) = crate::registers::verify_stored_contract_write(
                    store,
                    self.world,
                    self.cell,
                    None,
                    digest,
                    &req.metadata,
                ) {
                    self.emit_refusal(sink, Some(self.next_seq), &err);
                    return Err(err);
                }
                digest
            }
        };

        // 7. Dependency closure pre-check (every dependency must already be committed in this world).
        for &(dep_cell, dep_seq) in &req.deps {
            let dep_ok = if dep_cell == self.cell {
                dep_seq < self.next_seq
            } else {
                match store.read_committed_head(self.world, dep_cell)? {
                    Some(dep_head) => {
                        let key_ok = store
                            .cell_mac_key(self.world, dep_cell)
                            .is_some_and(|k| dep_head.verify_mac(&k, self.world));
                        key_ok && dep_head.seq >= dep_seq
                    }
                    None => false,
                }
            };
            if !dep_ok {
                let anchor_label = match self.head {
                    Some(h) => format!("{}#{}({})", h.cell, h.seq, h.digest),
                    None => format!("{}#genesis", self.cell),
                };
                let err = LedgerRefusal::DanglingReference {
                    cell: dep_cell,
                    seq: dep_seq,
                    anchor_ref: anchor_label,
                    detail: "dependency is not yet committed in this world".to_string(),
                };
                self.emit_refusal(sink, Some(self.next_seq), &err);
                return Err(err);
            }
        }

        // 8. Register-before-resolve and forecast immutability enforcement (INV-P4: 220, 221, 230).
        if req.kind.needs_forecast_check()
            && let Err(err) = self.validate_forecast_rules(store, &req, prestored_body_digest)
        {
            self.emit_refusal(sink, Some(self.next_seq), &err);
            return Err(err);
        }

        // 9. Build canonical LedgerRecord, Frame, and authenticated CommittedHead before I/O.
        let record = LedgerRecord {
            cell: self.cell,
            epoch: self.epoch,
            seq: self.next_seq,
            prev: self.last_digest,
            body: body_digest,
            kind: req.kind,
            deps: req.deps,
            recorded: req.recorded,
        };
        let record_bytes = record.to_canonical_bytes()?;
        let frame = Frame::from_record_bytes(record_bytes)?;
        let record_digest = record_bytes_digest(&frame.record);
        let frame_wire = frame.to_canonical_bytes()?;

        let Some(mac_key) = store.cell_mac_key(self.world, self.cell) else {
            return Err(LedgerRefusal::StoreIo {
                op: "cell_mac_key",
                detail: "missing per-cell MAC key outside segment".to_string(),
            });
        };
        let new_head = CommittedHead::new_authenticated(
            &mac_key,
            self.world,
            self.cell,
            self.epoch,
            record.seq,
            record_digest,
        );

        // 10. Strict durability publish order (plan §12.4):
        //     (a) CAS object durable (if not already prestored as chunked FMT-CAS-1 object)
        if prestored_body_digest.is_none() {
            store.put_cas_object(self.world, body_digest, &req.body_bytes)?;
            store.fsync_cas(self.world, body_digest)?;
        }

        //     (b) Segment header (if first append in epoch or rotating to new segment) + frame durable
        let should_rotate = self.header_written
            && self.active_segment_bytes > SEGMENT_HEADER_LEN
            && self.active_segment_bytes.saturating_add(frame_wire.len())
                > self.rotation_threshold_bytes;

        let (target_seg_idx, need_header, next_seg_bytes) = if should_rotate {
            let next_idx = self.active_segment_index.saturating_add(1);
            (
                next_idx,
                true,
                SEGMENT_HEADER_LEN.saturating_add(frame_wire.len()),
            )
        } else {
            let need_hdr = !self.header_written;
            let added = frame_wire.len() + if need_hdr { SEGMENT_HEADER_LEN } else { 0 };
            (
                self.active_segment_index,
                need_hdr,
                self.active_segment_bytes.saturating_add(added),
            )
        };

        let mut segment_chunk =
            Vec::with_capacity(frame_wire.len() + if need_header { SEGMENT_HEADER_LEN } else { 0 });
        if need_header {
            SegmentHeader::new(self.cell, self.epoch).encode_canonical(&mut segment_chunk);
        }
        segment_chunk.extend_from_slice(&frame_wire);

        if target_seg_idx == 0 {
            store.append_segment_bytes(self.world, self.cell, self.epoch, &segment_chunk)?;
            store.fsync_segment(self.world, self.cell, self.epoch)?;
        } else {
            store.append_segment_part_bytes(
                self.world,
                self.cell,
                self.epoch,
                target_seg_idx,
                &segment_chunk,
            )?;
            store.fsync_segment_part(self.world, self.cell, self.epoch, target_seg_idx)?;
        }

        //     (c) Authenticated CommittedHead durable
        store.write_committed_head(self.world, new_head)?;
        store.fsync_head(self.world, self.cell)?;

        //     (d) Directory entries fsynced
        store.fsync_dir(self.world, self.cell)?;

        // 11. Advance in-memory writer state only after all durability barriers succeed.
        self.header_written = true;
        self.active_segment_index = target_seg_idx;
        self.active_segment_bytes = next_seg_bytes;
        self.next_seq = record.seq.saturating_add(1);
        self.last_digest = record_digest;
        self.head = Some(new_head);

        sink.emit(LedgerTraceEvent {
            event: "append_committed",
            world: self.world,
            cell: self.cell,
            epoch: self.epoch,
            seq: Some(record.seq),
            digest: Some(record_digest),
            body: Some(body_digest),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "kind={:?} deps={} seg={target_seg_idx}{}",
                record.kind,
                record.deps.len(),
                if should_rotate { " rotated=true" } else { "" }
            ),
        });

        Ok(CommittedRecord {
            record,
            digest: record_digest,
            head: new_head,
        })
    }

    fn validate_forecast_rules<S: Store>(
        &self,
        store: &mut S,
        req: &AppendRequest,
        prestored_body_digest: Option<Digest32>,
    ) -> Result<(), LedgerRefusal> {
        let mut quiet = NoopTraceSink;
        let (_, existing) =
            verify_committed_prefix_internal(store, self.world, self.cell, self.epoch, &mut quiet)?;

        let payload_bytes_owned;
        let payload_slice: &[u8] = if let Some(d) = prestored_body_digest {
            payload_bytes_owned = crate::cas::read_cas_verified(store, self.world, self.cell, d)?;
            &payload_bytes_owned
        } else {
            &req.body_bytes
        };

        Self::check_forecast_prefix(
            self.cell,
            req.kind,
            &req.deps,
            payload_slice,
            &existing,
            |record| {
                let bytes =
                    crate::cas::read_cas_verified(store, self.world, self.cell, record.body)?;
                Ok(RegistrationPayload::decode_canonical(&bytes).ok())
            },
        )
    }

    // The sequencer and a direct writer enforce the same forecast rules.
    // During planning, the prefix also includes earlier writes in this batch.
    fn check_forecast_prefix(
        cell: CellId,
        kind: RecordKind,
        deps: &[(CellId, u64)],
        payload_slice: &[u8],
        existing: &[(LedgerRecord, Digest32)],
        read_registration: impl Fn(&LedgerRecord) -> Result<Option<RegistrationPayload>, LedgerRefusal>,
    ) -> Result<(), LedgerRefusal> {
        match kind {
            RecordKind::Supersede => {
                // Registered forecasts may NEVER be edited or superseded (`230`).
                for &(dep_cell, dep_seq) in deps {
                    if dep_cell == cell
                        && let Some((target_rec, _)) = existing.get(dep_seq as usize)
                        && target_rec.kind == RecordKind::Registration
                    {
                        let (q_id, f_id) = match read_registration(target_rec) {
                            Ok(Some(reg)) => (reg.question_id, reg.forecast_id),
                            _ => (format!("seq:{dep_seq}"), format!("seq:{dep_seq}")),
                        };
                        return Err(LedgerRefusal::ForecastAmendmentForbidden {
                            question_id: q_id,
                            forecast_id: f_id,
                        });
                    }
                }
                Ok(())
            }
            RecordKind::Registration => {
                let reg = RegistrationPayload::decode_canonical(payload_slice)?;
                if let Some(prev_fid) = &reg.amends_forecast_id {
                    return Err(LedgerRefusal::ForecastAmendmentForbidden {
                        question_id: reg.question_id,
                        forecast_id: prev_fid.clone(),
                    });
                }
                // Reject duplicate forecast_id (editing/replacing an existing registered forecast -> 230).
                for (rec, _) in existing {
                    if rec.kind == RecordKind::Registration
                        && let Some(prior) = read_registration(rec)?
                        && prior.forecast_id == reg.forecast_id
                    {
                        return Err(LedgerRefusal::ForecastAmendmentForbidden {
                            question_id: reg.question_id,
                            forecast_id: reg.forecast_id,
                        });
                    }
                }
                Ok(())
            }
            RecordKind::Resolution => {
                let res = ResolutionPayload::decode_canonical(payload_slice)?;
                let mut found_any_for_question = false;
                let mut earliest_registered_upper: Option<i64> = None;
                let mut found_pre_cutoff_reg: Option<(u64, Digest32)> = None;

                for (rec, rec_digest) in existing {
                    if rec.kind != RecordKind::Registration {
                        continue;
                    }
                    let Some(reg) = read_registration(rec)? else {
                        continue;
                    };
                    if reg.question_id != res.question_id {
                        continue;
                    }
                    if let Some(want_fid) = &res.forecast_id
                        && reg.forecast_id != *want_fid
                    {
                        continue;
                    }
                    found_any_for_question = true;
                    // Conservative upper bound on when the registration was durably recorded:
                    // max(reg.registered_at_us, rec.recorded.instant_us + offset_bound_us).
                    let rec_upper = rec.recorded.instant_us.saturating_add(
                        i64::try_from(rec.recorded.evidence.offset_bound_us).unwrap_or(i64::MAX),
                    );
                    let effective_upper = rec_upper.max(reg.registered_at_us);
                    earliest_registered_upper = Some(match earliest_registered_upper {
                        Some(prev) => prev.min(effective_upper),
                        None => effective_upper,
                    });
                    if effective_upper < res.availability_cutoff_lo_us {
                        found_pre_cutoff_reg = Some((rec.seq, *rec_digest));
                        break;
                    }
                }

                if !found_any_for_question {
                    return Err(LedgerRefusal::UnregisteredForecast {
                        question_id: res.question_id,
                    });
                }

                let Some((reg_seq, _)) = found_pre_cutoff_reg else {
                    return Err(LedgerRefusal::RegisteredAfterAvailability {
                        question_id: res.question_id,
                        registered_upper_us: earliest_registered_upper.unwrap_or(i64::MAX),
                        cutoff_lower_us: res.availability_cutoff_lo_us,
                    });
                };

                // Check resolution_anchor cites a committed head covering `reg_seq`.
                let Some((anchor_seq, anchor_digest)) = res.resolution_anchor.hwm(cell) else {
                    return Err(LedgerRefusal::StaleAnchor {
                        detail: format!(
                            "resolution_anchor omits {} needed for pre-cutoff registration seq {reg_seq}",
                            cell.canonical_id()
                        ),
                    });
                };
                if anchor_seq < reg_seq {
                    return Err(LedgerRefusal::StaleAnchor {
                        detail: format!(
                            "resolution_anchor seq {anchor_seq} precedes registration seq {reg_seq}"
                        ),
                    });
                }
                let Some((_, chain_digest)) = existing.get(anchor_seq as usize) else {
                    return Err(LedgerRefusal::DanglingReference {
                        cell,
                        seq: anchor_seq,
                        anchor_ref: res
                            .resolution_anchor
                            .to_anchor_ref()
                            .map(|r| r.to_string())
                            .unwrap_or_else(|_| "invalid".to_string()),
                        detail: "resolution_anchor seq exceeds committed head".to_string(),
                    });
                };
                if *chain_digest != anchor_digest {
                    return Err(LedgerRefusal::StaleAnchor {
                        detail: format!("resolution_anchor digest mismatch at seq {anchor_seq}"),
                    });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Append a [`RecordKind::Supersede`] record referencing an earlier committed `superseded_seq`.
    ///
    /// Historic records are never modified or removed (`INV-LEDGER-1`). Attempting to supersede
    /// a `RecordKind::Registration` refuses `230 ForecastAmendmentForbidden`.
    pub fn append_supersede<S: Store>(
        &mut self,
        store: &mut S,
        superseded_seq: u64,
        mut req: AppendRequest,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedRecord, LedgerRefusal> {
        if superseded_seq >= self.next_seq {
            let anchor_label = match self.head {
                Some(h) => format!("{}#{}({})", h.cell, h.seq, h.digest),
                None => format!("{}#genesis", self.cell),
            };
            let err = LedgerRefusal::DanglingReference {
                cell: self.cell,
                seq: superseded_seq,
                anchor_ref: anchor_label,
                detail: "cannot supersede uncommitted or nonexistent seq".to_string(),
            };
            self.emit_refusal(sink, Some(superseded_seq), &err);
            return Err(err);
        }
        if !req.deps.contains(&(self.cell, superseded_seq)) {
            req.deps.push((self.cell, superseded_seq));
        }
        req.kind = RecordKind::Supersede;
        self.append(store, req, sink)
    }

    /// Perform a clean epoch handover from `self.epoch` to `next_epoch`, releasing this writer's
    /// lease and recording a MAC-authenticated [`EpochHandover`] fencing `self.epoch`.
    pub fn handover_to_next_epoch<S: Store>(
        self,
        store: &mut S,
        next_epoch: u64,
        sink: &mut dyn TraceSink,
    ) -> Result<EpochHandover, LedgerRefusal> {
        let world = self.world;
        let cell = self.cell;
        let from_epoch = self.epoch;
        self.close(store)?;
        handover_cell_epoch(store, world, cell, from_epoch, next_epoch, sink)
    }

    /// Guard against merging a segment originating from another world lane (`INV-LEDGER-4`).
    ///
    /// Any cross-world merge (especially `Sim`, `Replay`, or `Shadow` into `Real`) refuses
    /// with `244 CrossWorldMerge` (exit `3`, fix `"worlds never merge (INV-P3)"`).
    pub fn validate_segment_merge_source(
        &self,
        source_world: WorldKind,
        sink: &mut dyn TraceSink,
    ) -> Result<(), LedgerRefusal> {
        if source_world != self.world {
            let err = LedgerRefusal::CrossWorldMerge {
                target: self.world,
                source: source_world,
            };
            self.emit_refusal(sink, self.head.map(|h| h.seq), &err);
            return Err(err);
        }
        Ok(())
    }

    /// Release this writer's exclusive lease cleanly.
    pub fn close<S: Store>(self, store: &mut S) -> Result<(), LedgerRefusal> {
        store.release_writer_lease(self.lease)
    }

    fn emit_refusal(&self, sink: &mut dyn TraceSink, seq: Option<u64>, err: &LedgerRefusal) {
        sink.emit(LedgerTraceEvent {
            event: "append_refused",
            world: self.world,
            cell: self.cell,
            epoch: self.epoch,
            seq,
            digest: self.head.map(|h| h.digest),
            body: None,
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: format!("{} ({})", err.name(), err.fix()),
        });
    }
}

// ============================================================================
// Cross-Cell Commit Sequencer & Operation Journal (ADR-LEDGER-07, INV-LEDGER-7)
// ============================================================================

/// Cross-tenant / corporate budget sequencer leased BEFORE submitting to a tenant
/// [`CommitSequencer`] (canonical deadlock-free lock order, `ADR-LEDGER-07`).
#[derive(Clone, Debug)]
pub struct BudgetSequencer {
    limits: BTreeMap<String, i64>,
    leased: BTreeMap<String, i64>,
    active_leases: BTreeMap<BudgetLeaseId, (String, i64)>,
    next_nonce: u64,
}

impl Default for BudgetSequencer {
    fn default() -> Self {
        Self::new()
    }
}

impl BudgetSequencer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            limits: BTreeMap::new(),
            leased: BTreeMap::new(),
            active_leases: BTreeMap::new(),
            next_nonce: 1,
        }
    }

    /// Configure a hard ceiling for `account`.
    pub fn set_limit(&mut self, account: impl Into<String>, limit: i64) {
        self.limits.insert(account.into(), limit);
    }

    /// Acquire a budget lease for `amount` against `account` before calling [`CommitSequencer`].
    pub fn acquire_lease(
        &mut self,
        account: &str,
        amount: i64,
    ) -> Result<BudgetLeaseId, LedgerRefusal> {
        if amount < 0 {
            return Err(LedgerRefusal::InvalidInput {
                detail: format!("negative budget lease amount {amount}"),
            });
        }
        let limit =
            self.limits
                .get(account)
                .copied()
                .ok_or_else(|| LedgerRefusal::InvalidInput {
                    detail: format!("unknown budget account `{account}`"),
                })?;
        let used = self.leased.get(account).copied().unwrap_or(0);
        let next_used = used
            .checked_add(amount)
            .ok_or_else(|| LedgerRefusal::StaleBasis {
                cell: CellId::Trust,
                detail: format!("budget overflow for account `{account}`"),
            })?;
        if next_used > limit {
            return Err(LedgerRefusal::StaleBasis {
                cell: CellId::Trust,
                detail: format!(
                    "budget lease refused for `{account}`: used={used} + requested={amount} > limit={limit}"
                ),
            });
        }
        let nonce = self.next_nonce;
        self.next_nonce = self.next_nonce.saturating_add(1);
        let lease_id = BudgetLeaseId::derive(account, amount, nonce);
        self.leased.insert(account.to_string(), next_used);
        self.active_leases
            .insert(lease_id, (account.to_string(), amount));
        Ok(lease_id)
    }

    /// Release an unused or rolled-back budget lease.
    pub fn release_lease(&mut self, lease_id: BudgetLeaseId) {
        if let Some((account, amount)) = self.active_leases.remove(&lease_id)
            && let Some(used) = self.leased.get_mut(&account)
        {
            *used = used.saturating_sub(amount);
        }
    }

    #[must_use]
    pub fn leased_amount(&self, account: &str) -> i64 {
        self.leased.get(account).copied().unwrap_or(0)
    }
}

/// Request submitted to a per-`(world, tenant)` [`CommitSequencer`] (`ADR-LEDGER-07`).
#[derive(Clone, Debug)]
pub struct SequencedOperationRequest {
    pub op: OperationId,
    /// Whole read-version vector `(cell, seq_or_SEQ_EMPTY_CELL, digest)` validated against current heads.
    pub reads: Vec<(CellId, u64, Digest32)>,
    pub scopes: Vec<InvariantScopeId>,
    pub writes: Vec<PlannedCellWrite>,
    pub lease: Option<BudgetLeaseId>,
    pub recorded: RecordTime,
}

/// Receipt returned when [`CommitSequencer`] linearizes and publishes a cross-cell operation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SequencedCommitReceipt {
    pub journal_entry: OperationJournalEntry,
    pub opj_record: CommittedRecord,
    pub published_records: Vec<CommittedRecord>,
    pub closed_anchor: Anchor,
}

/// Summary returned by [`CommitSequencer::recover_and_republish`] after a crash between
/// sequencer decision (`CELL-OPJ` commit) and target cell publication.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OpjRecoveryReport {
    pub committed_entries: usize,
    pub republished_writes: usize,
    pub already_published_writes: usize,
    pub closed_anchor: Anchor,
}

const PARTITION_SCOPE: &str = "fdcare:op-owner:v1:";

fn partition_world<'s, S: Store>(
    store: &'s S,
    kind: WorldKind,
    tenant: &TenantId,
) -> Result<Option<&'s WorldRef>, LedgerRefusal> {
    let Some((world, partition_tenant)) = store.journal_partition() else {
        return Ok(None);
    };
    if world.kind() != kind {
        return Err(LedgerRefusal::CrossWorldMerge {
            target: world.kind(),
            source: kind,
        });
    }
    if partition_tenant != tenant {
        return Err(operation_conflict(
            "tenant differs from the store partition",
        ));
    }
    Ok(Some(world))
}

fn operation_owner<S: Store>(
    store: &S,
    kind: WorldKind,
    tenant: &TenantId,
) -> Result<InvariantScopeId, LedgerRefusal> {
    let mut binding = b"FDCARE-OPERATION-PARTITION-V1\0".to_vec();
    kind.encode_canonical(&mut binding);
    tenant.encode_canonical(&mut binding);
    if let Some(world) = partition_world(store, kind, tenant)? {
        world.encode_canonical(&mut binding);
    }
    // The existing invariant scope commits identity without changing FMT-OPJ-1.
    InvariantScopeId::new(format!(
        "{PARTITION_SCOPE}{}",
        Digest32::blake3(&binding).to_hex()
    ))
}

fn operation_conflict(detail: impl Into<String>) -> LedgerRefusal {
    LedgerRefusal::StaleBasis {
        cell: CellId::OperationJournal,
        detail: detail.into(),
    }
}

pub(crate) fn inconsistent_decision(seq: u64, reason: &str) -> LedgerRefusal {
    LedgerRefusal::DigestMismatch {
        cell: CellId::OperationJournal,
        detail: format!("inconsistent CELL-OPJ#{seq}: {reason}"),
        quarantined: false,
    }
}

impl PlannedWriteMeta {
    fn matches_intent(&self, write: &PlannedCellWrite) -> bool {
        self.cell == write.cell
            && self.kind == write.kind
            && self.body_digest == compute_cas_digest(&write.body_bytes)
            && self.extra_deps == write.extra_deps
            && self.recorded == write.recorded
            && self.metadata == write.metadata
    }

    fn publication_deps(&self, seq: u64) -> Vec<(CellId, u64)> {
        let mut deps = self.extra_deps.clone();
        if !deps.contains(&(CellId::OperationJournal, seq)) {
            deps.push((CellId::OperationJournal, seq));
        }
        deps
    }

    pub(crate) fn matches_publication(&self, record: &LedgerRecord, seq: u64) -> bool {
        record.cell == self.cell
            && record.body == self.body_digest
            && record.kind == self.kind
            && record.recorded == self.recorded
            && record.deps == self.publication_deps(seq)
    }
}

// Epoch and contiguous verified records, scoped to one preflight or receipt.
type PublicationPrefixes = BTreeMap<CellId, (u64, Vec<(LedgerRecord, Digest32)>)>;
type PublicationHeads = BTreeMap<CellId, (u64, Digest32)>;

/// Lower bounds established by earlier observations and publications, in
/// decision order. Direct writers can advance a head between decisions, so
/// equality to the last journal publication would be too strong.
#[derive(Default)]
pub(crate) struct DecisionOrder {
    observed: BTreeMap<CellId, u64>,
    pending: BTreeMap<CellId, u64>,
}

impl DecisionOrder {
    fn require(&mut self, cell: CellId, pos: u64) {
        let end = self.pending.entry(cell).or_default();
        *end = (*end).max(pos);
    }

    // Close each decision separately. The union of all the reads can be a
    // valid cut even when a single decision names contradictory versions.
    // Publications left pending by the preceding decision are now visible.
    pub(crate) fn observe<'a>(
        &mut self,
        entry: &OperationJournalEntry,
        version: impl Fn(CellId, u64) -> Result<Option<(&'a LedgerRecord, Digest32)>, LedgerRefusal>,
    ) -> Result<(), LedgerRefusal> {
        for &(cell, pos, digest) in &entry.reads {
            if pos == SEQ_EMPTY_CELL || cell == CellId::OperationJournal {
                // from_journal_record checks empty digests and the prior journal head.
                continue;
            }
            if version(cell, pos)?.is_some_and(|(_, actual)| actual != digest) {
                return Err(inconsistent_decision(
                    entry.seq,
                    "recorded read digest changed",
                ));
            }
            self.require(cell, pos);
        }

        // A cell prefix can contain dependencies absent from its last record.
        // Advance before visiting its edges so cycles terminate. Each visible
        // record is visited at most once during the entire journal walk.
        while let Some((cell, end)) = self.pending.pop_last() {
            if cell == CellId::OperationJournal {
                if end >= entry.seq {
                    return Err(inconsistent_decision(
                        entry.seq,
                        "read depends on its own or a later decision",
                    ));
                }
                continue;
            }
            let start = match self.observed.get(&cell) {
                Some(&prior) if prior >= end => continue,
                Some(&prior) => prior + 1,
                None => 0,
            };
            self.observed.insert(cell, end);
            for pos in start..=end {
                // Replay may have only a receipt's prefix of a read-only cell.
                // The sequencer authenticates all required prefixes up front.
                let Some((record, _)) = version(cell, pos)? else {
                    break;
                };
                for &(dependency, required) in &record.deps {
                    self.require(dependency, required);
                }
            }
        }
        // Check after closure so read-vector order cannot hide a contradiction.
        for &(cell, pos, _) in &entry.reads {
            if self
                .observed
                .get(&cell)
                .is_some_and(|&prior| pos == SEQ_EMPTY_CELL || pos < prior)
            {
                return Err(inconsistent_decision(
                    entry.seq,
                    &format!("read of {cell} precedes an established head"),
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn publish(
        &mut self,
        decision: u64,
        record: &LedgerRecord,
    ) -> Result<(), LedgerRefusal> {
        if self
            .pending
            .get(&record.cell)
            .or_else(|| self.observed.get(&record.cell))
            .is_some_and(|&prior| record.seq <= prior)
        {
            return Err(inconsistent_decision(
                decision,
                &format!(
                    "{}#{} already visible before publication",
                    record.cell, record.seq
                ),
            ));
        }
        self.pending.insert(record.cell, record.seq);
        Ok(())
    }
}

// Built from authenticated prefixes under the journal writer lease. Never cached
// across calls. The occurrence index is local to a (decision, target cell) pair.
struct VerifiedOperations {
    by_operation: BTreeMap<OperationId, u64>,
    decisions: BTreeMap<u64, LedgerRecord>,
    committed_plans: BTreeMap<u64, PlannedOpEnvelope>,
    published: BTreeMap<(u64, CellId), Vec<LedgerRecord>>,
    touched_cells: BTreeSet<CellId>,
    verified_heads: PublicationHeads,
    incomplete: Option<(u64, Vec<PlannedWriteMeta>)>,
}

impl VerifiedOperations {
    fn original_receipt<S: Store>(
        &self,
        store: &mut S,
        sequencer: &CommitSequencer,
        req: &SequencedOperationRequest,
        stale: Option<CellId>,
        sink: &mut dyn TraceSink,
    ) -> Result<Option<SequencedCommitReceipt>, LedgerRefusal> {
        let world = sequencer.world;
        if let Some((seq, _)) = &self.incomplete {
            return Err(operation_conflict(format!(
                "finish recovery of CELL-OPJ#{seq} before submitting an operation"
            )));
        }
        let Some(&seq) = self.by_operation.get(&req.op) else {
            return Ok(None);
        };
        let plan = &self.committed_plans[&seq];
        let entry = &plan.entry;
        let journal = &self.decisions[&seq];
        // An exact retransmission may cite its own original cut. A client that
        // recomputed the cut must present the same complete set of reads, all current.
        let same_cells = entry
            .reads
            .iter()
            .map(|r| r.0)
            .eq(req.reads.iter().map(|r| r.0));
        if !same_cells
            || (stale.is_some() && req.reads != entry.reads)
            || journal.recorded != req.recorded
            || entry.scopes != req.scopes
            || entry.lease != req.lease
            || plan.write_specs.len() != req.writes.len()
            || !plan
                .write_specs
                .iter()
                .zip(&req.writes)
                .all(|(spec, write)| spec.matches_intent(write))
        {
            return Err(operation_conflict(format!(
                "operation already committed at CELL-OPJ#{seq}. Retry its original terms or use a new identity for a distinct occurrence"
            )));
        }

        // Reconstruct the receipt at the decision's own cut, even if an unrelated
        // later decision advanced one of these cells. No head is written to storage.
        let receipt = |record: &LedgerRecord| -> Result<CommittedRecord, LedgerRefusal> {
            let key = store
                .cell_mac_key(world, record.cell)
                .ok_or_else(|| inconsistent_decision(seq, "missing cell key"))?;
            let digest = record.digest()?;
            let head = CommittedHead::new_authenticated(
                &key,
                world,
                record.cell,
                record.epoch,
                record.seq,
                digest,
            );
            Ok(CommittedRecord {
                record: record.clone(),
                digest,
                head,
            })
        };
        let opj_record = receipt(journal)?;
        let mut positions = BTreeMap::<CellId, usize>::new();
        let mut published_records = Vec::with_capacity(plan.write_specs.len());
        for spec in &plan.write_specs {
            let index = positions.entry(spec.cell).or_default();
            let record = self
                .published
                .get(&(seq, spec.cell))
                .and_then(|records| records.get(*index))
                .ok_or_else(|| inconsistent_decision(seq, "missing publication"))?;
            published_records.push(receipt(record)?);
            *index += 1;
        }
        sequencer
            .receipt(store, entry.clone(), opj_record, published_records, sink)
            .map(Some)
    }
}

/// One commit sequencer per `(world, tenant)` linearizing cross-cell operations through
/// `CELL-OPJ` (`FMT-OPJ-1`, `ADR-LEDGER-07`, `INV-LEDGER-7`).
#[derive(Clone, Debug)]
pub struct CommitSequencer {
    world: WorldKind,
    tenant: TenantId,
    opj_epoch: u64,
    cell_epochs: BTreeMap<CellId, u64>,
}

impl CommitSequencer {
    /// Construct a commit sequencer for `(world, tenant)`.
    #[must_use]
    pub fn new(world: WorldKind, tenant: TenantId, opj_epoch: u64) -> Self {
        Self {
            world,
            tenant,
            opj_epoch,
            cell_epochs: BTreeMap::new(),
        }
    }

    /// Pin the active epoch for a target cell (falls back to `store.active_epoch` or `1` if unset).
    #[must_use]
    pub fn with_cell_epoch(mut self, cell: CellId, epoch: u64) -> Self {
        self.cell_epochs.insert(cell, epoch);
        self
    }

    #[must_use]
    pub const fn world(&self) -> WorldKind {
        self.world
    }

    #[must_use]
    pub fn tenant(&self) -> &TenantId {
        &self.tenant
    }

    fn resolve_cell_epoch<S: Store>(&self, store: &S, cell: CellId) -> Result<u64, LedgerRefusal> {
        let epoch = match self.cell_epochs.get(&cell) {
            Some(&epoch) => epoch,
            None => store.active_epoch(self.world, cell)?.unwrap_or(1),
        };
        // A stale writer pin is a fence conflict. Reject it before a prefix
        // verifier could mistake the caller's epoch for corruption of a healthy cell.
        LedgerWriter::check_open(store, self.world, cell, epoch)?;
        Ok(epoch)
    }

    /// Snapshot the current verified read-version vector for `cells` (using `SEQ_EMPTY_CELL`
    /// and `GENESIS_PREV` for cells with no committed head yet).
    pub fn snapshot_read_vector<S: Store>(
        &self,
        store: &mut S,
        cells: &[CellId],
        sink: &mut dyn TraceSink,
    ) -> Result<Vec<(CellId, u64, Digest32)>, LedgerRefusal> {
        partition_world(store, self.world, &self.tenant)?;
        let mut out = Vec::with_capacity(cells.len());
        for &cell in cells {
            let ep = self.resolve_cell_epoch(store, cell)?;
            let rep = verify_cell(store, self.world, cell, ep, sink)?;
            match rep.head {
                Some(h) => out.push((cell, h.seq, h.digest)),
                None => out.push((cell, SEQ_EMPTY_CELL, GENESIS_PREV)),
            }
        }
        Ok(out)
    }

    /// Linearize and publish one operation atomically via `CELL-OPJ`.
    ///
    /// New operations validate the full read vector, run `invariant_check`, journal the
    /// decision, and publish each occurrence citing `(CellId::OperationJournal, opj_seq)`.
    /// An exact retry with the original or a fully refreshed cut returns the historical
    /// receipt. It does not run the invariant a second time. An interrupted publication
    /// requires [recovery](Self::recover_and_republish) before a retry can succeed.
    pub fn submit<S, F>(
        &mut self,
        store: &mut S,
        req: SequencedOperationRequest,
        invariant_check: F,
        sink: &mut dyn TraceSink,
    ) -> Result<SequencedCommitReceipt, LedgerRefusal>
    where
        S: Store,
        F: FnMut(&S, WorldKind) -> Result<(), u16>,
    {
        self.submit_with_crash_after_publishes(store, req, invariant_check, None, sink)
    }

    /// Same as [`Self::submit`], with an optional deterministic crash injector that aborts with
    /// `StoreIo` after publishing `limit` target cells (after `CELL-OPJ` has already durably
    /// committed) so crash-recovery suites can verify idempotent exactly-once republishing.
    pub fn submit_with_crash_after_publishes<S, F>(
        &mut self,
        store: &mut S,
        req: SequencedOperationRequest,
        mut invariant_check: F,
        max_cell_publishes_before_crash: Option<usize>,
        sink: &mut dyn TraceSink,
    ) -> Result<SequencedCommitReceipt, LedgerRefusal>
    where
        S: Store,
        F: FnMut(&S, WorldKind) -> Result<(), u16>,
    {
        self.submit_checked(
            store,
            req,
            max_cell_publishes_before_crash,
            sink,
            |store, _, _| Ok(invariant_check(store, self.world).err()),
        )
    }

    // Domain preview runs exactly once for a new current request, under the same
    // writer as the decision. An application refusal produces no journal entry.
    // A sequencer invariant refusal retains its historical refusal entry.
    pub(crate) fn submit_checked<S: Store, E: From<LedgerRefusal>>(
        &self,
        store: &mut S,
        mut req: SequencedOperationRequest,
        max_cell_publishes_before_crash: Option<usize>,
        sink: &mut dyn TraceSink,
        preview: impl FnOnce(
            &mut S,
            &SequencedOperationRequest,
            &mut dyn TraceSink,
        ) -> Result<Option<u16>, E>,
    ) -> Result<SequencedCommitReceipt, E> {
        guard_action_authority(store, self.world, CellId::OperationJournal, sink)?;
        let owner = operation_owner(store, self.world, &self.tenant)?;
        self.validate_terms(store, &req)?;
        req.scopes.push(owner.clone());

        // This observation is advisory. Another writer can still win the lease.
        let fresh = self.stale_read(store, &req)?.is_none();
        sink.emit(LedgerTraceEvent {
            event: "sequencer_basis_observed",
            world: self.world,
            cell: CellId::OperationJournal,
            epoch: self.opj_epoch,
            seq: None,
            digest: None,
            body: None,
            refusal_code: None,
            exit_code: None,
            detail: format!("current_before_lease={fresh}"),
        });
        let targets = req.writes.iter().map(|write| write.cell).collect();
        LedgerWriter::with_writer(
            store,
            self.world,
            CellId::OperationJournal,
            self.opj_epoch,
            sink,
            |store, sink| self.verified_operations(store, &owner, Some(targets), sink),
            |writer, store, sink, history| {
                writer.check_write_authority(store, sink)?;
                let stale = self.stale_read(store, &req)?;
                if let Some(original) = history.original_receipt(store, self, &req, stale, sink)? {
                    return Ok(original);
                }
                if let Some(cell) = stale {
                    let err = LedgerRefusal::StaleBasis {
                        cell,
                        detail: format!("read-version vector stale on {}", cell.canonical_id()),
                    };
                    let current = store.read_committed_head(self.world, cell)?;
                    sink.emit(LedgerTraceEvent {
                        event: "sequencer_stale_read",
                        world: self.world,
                        cell,
                        epoch: self.opj_epoch,
                        seq: current.map(|h| h.seq),
                        digest: current.map(|h| h.digest),
                        body: None,
                        refusal_code: Some(err.code()),
                        exit_code: Some(err.exit_code()),
                        detail: err.fix(),
                    });
                    return Err(err.into());
                }
                drop(history);
                let refusal = preview(store, &req, sink)?;
                // Preview may have re-entered a raw target writer. Recheck all
                // bases before staging CAS objects or issuing a decision.
                if let Some(cell) = self.stale_read(store, &req)? {
                    return Err(LedgerRefusal::StaleBasis {
                        cell,
                        detail: "a read changed during invariant validation".to_owned(),
                    }
                    .into());
                }
                self.publish_new(
                    store,
                    writer,
                    req,
                    refusal,
                    max_cell_publishes_before_crash,
                    sink,
                )
                .map_err(E::from)
            },
        )
    }

    fn validate_terms<S: Store>(
        &self,
        store: &S,
        req: &SequencedOperationRequest,
    ) -> Result<(), LedgerRefusal> {
        // Leave room for the owner scope. An undecodable durable plan would
        // block recovery of this operation and every later submission.
        if req.scopes.len() >= MAX_DEPS_PER_RECORD
            || req.writes.len() > MAX_DEPS_PER_RECORD
            || req
                .scopes
                .iter()
                .any(|s| s.0.len() > 256 || s.0.trim().is_empty())
        {
            return Err(LedgerRefusal::InvalidInput {
                detail: "scope or write plan outside FMT-OPJ-1 bounds".to_owned(),
            });
        }
        validate_time_source(&req.recorded.evidence.source)?;
        if req
            .scopes
            .iter()
            .any(|scope| scope.0.starts_with(PARTITION_SCOPE))
        {
            return Err(LedgerRefusal::InvalidInput {
                detail: "operation ownership is supplied only by the sequencer".to_owned(),
            });
        }
        let mut reads = BTreeSet::new();
        if req.reads.iter().any(|r| !reads.insert(r.0)) {
            return Err(operation_conflict("duplicate cell in read-version vector"));
        }
        if req.writes.is_empty() {
            return Err(LedgerRefusal::InvalidInput {
                detail: "SequencedOperationRequest requires at least one planned write".to_string(),
            });
        }

        // Pre-validate every write for PII/metadata/quarantine before linearizing.
        for w in &req.writes {
            if w.cell == CellId::OperationJournal {
                return Err(LedgerRefusal::InvalidInput {
                    detail: "planned write cannot directly target CELL-OPJ".to_string(),
                });
            }
            if let Some(q) = store.quarantine_info(self.world, w.cell) {
                return Err(LedgerRefusal::DigestMismatch {
                    cell: w.cell,
                    detail: format!("target cell quarantined: {}", q.detail),
                    quarantined: true,
                });
            }
            Self::check_body(w.cell, &w.body_bytes, &w.metadata)?;
            validate_time_source(&w.recorded.evidence.source)?;
            if w.metadata.purpose.len() > 256 || w.extra_deps.len() > MAX_DEPS_PER_RECORD {
                return Err(LedgerRefusal::InvalidInput {
                    detail: "publication metadata outside FMT-OPJ-1 bounds".to_owned(),
                });
            }
        }
        Ok(())
    }

    fn check_body(
        cell: CellId,
        bytes: &[u8],
        metadata: &MetadataContract,
    ) -> Result<(), LedgerRefusal> {
        if let Some(detector) = scan_for_direct_identifiers(bytes) {
            return Err(LedgerRefusal::PiiInRegister { cell, detector });
        }
        crate::registers::validate_contract_write(cell, None, bytes, metadata)?;
        validate_metadata_contract(metadata, bytes)
            .map_err(|reason| LedgerRefusal::MetadataUnlabelled { cell, reason })?;
        if bytes.len() > MAX_CAS_OBJECT_BYTES {
            return Err(LedgerRefusal::OversizeFrame {
                len: u32::try_from(bytes.len()).unwrap_or(u32::MAX),
                max: MAX_FRAME_RECORD_LEN,
            });
        }
        Ok(())
    }

    fn stale_read<S: Store>(
        &self,
        store: &S,
        req: &SequencedOperationRequest,
    ) -> Result<Option<CellId>, LedgerRefusal> {
        for &(read_cell, expected_seq, expected_digest) in &req.reads {
            let current = store.read_committed_head(self.world, read_cell)?;
            let matches = match (expected_seq, current) {
                (SEQ_EMPTY_CELL, None) => expected_digest == GENESIS_PREV,
                (SEQ_EMPTY_CELL, Some(_)) => false,
                (_, None) => false,
                (seq, Some(head)) => {
                    let key_ok = store
                        .cell_mac_key(self.world, read_cell)
                        .is_some_and(|k| head.verify_mac(&k, self.world));
                    key_ok && head.seq == seq && head.digest == expected_digest
                }
            };
            if !matches {
                return Ok(Some(read_cell));
            }
        }
        Ok(None)
    }

    /// Check the publication order against committed evidence plus exactly
    /// the earlier planned occurrences. No speculative record goes to storage.
    /// The real target writers repeat their checks under their own leases.
    fn check_publications<S: Store>(
        &self,
        store: &mut S,
        journal_seq: u64,
        specs: &[PlannedWriteMeta],
        submitted: Option<&[PlannedCellWrite]>,
        cover: impl IntoIterator<Item = CellId>,
        sink: &mut dyn TraceSink,
    ) -> Result<PublicationHeads, LedgerRefusal> {
        let mut targets = BTreeMap::new();
        for spec in specs {
            if spec.extra_deps.len() == MAX_DEPS_PER_RECORD
                && !spec
                    .extra_deps
                    .contains(&(CellId::OperationJournal, journal_seq))
            {
                return Err(LedgerRefusal::InvalidInput {
                    detail: "no room for the journal dependency in the publication".to_owned(),
                });
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = targets.entry(spec.cell) {
                entry.insert(self.resolve_cell_epoch(store, spec.cell)?);
                guard_action_authority(store, self.world, spec.cell, sink)?;
                if store.cell_mac_key(self.world, spec.cell).is_none() {
                    return Err(LedgerRefusal::StoreIo {
                        op: "cell_mac_key",
                        detail: "missing per-cell MAC key for publication".to_owned(),
                    });
                }
            }
        }

        // A MAC on the head alone does not establish that its bodies and
        // dependencies are still readable. Verify the prior cut before CAS
        // staging, or before extending any interrupted publication. Include
        // direct writers on targets that have never appeared in the journal.
        let mut prior = BTreeMap::new();
        for cell in cover
            .into_iter()
            .chain(targets.keys().copied())
            .chain([CellId::OperationJournal])
        {
            if let std::collections::btree_map::Entry::Vacant(entry) = prior.entry(cell)
                && let Some(head) = store.read_committed_head(self.world, cell)?
            {
                entry.insert((head.seq, head.digest));
            }
        }
        // External references are lower bounds. Another record in the cut
        // can require a later sequence of the same cell. Targets may also
        // cite earlier occurrences of this batch, checked in order below.
        let external = specs
            .iter()
            .flat_map(|spec| spec.extra_deps.iter().copied())
            .filter(|(cell, _)| *cell != CellId::OperationJournal && !targets.contains_key(cell));
        let mut prefixes = PublicationPrefixes::new();
        self.verify_publication_cut(store, &prior, external, &mut prefixes, sink)?;
        for (cell, epoch) in targets {
            prefixes.entry(cell).or_insert_with(|| (epoch, Vec::new()));
        }
        let mut planned = BTreeMap::<Digest32, RegistrationPayload>::new();
        for (index, spec) in specs.iter().enumerate() {
            let retained;
            let body = if let Some(writes) = submitted {
                writes[index].body_bytes.as_slice()
            } else {
                // Recovery checks the entire missing suffix before appending
                // its first occurrence. Keep at most one raw body in memory.
                retained =
                    crate::cas::read_cas_verified(store, self.world, spec.cell, spec.body_digest)?;
                Self::check_body(spec.cell, &retained, &spec.metadata)?;
                retained.as_slice()
            };
            for &(cell, seq) in &spec.extra_deps {
                let available = if cell == CellId::OperationJournal {
                    seq <= journal_seq
                } else {
                    prefixes[&cell]
                        .1
                        .last()
                        .is_some_and(|(record, _)| seq <= record.seq)
                };
                if !available {
                    return Err(LedgerRefusal::DanglingReference {
                        cell,
                        seq,
                        anchor_ref: format!("CELL-OPJ#{journal_seq}"),
                        detail: "dependency would be absent at publication".to_owned(),
                    });
                }
            }
            let (epoch, records) = prefixes
                .get_mut(&spec.cell)
                .ok_or_else(|| inconsistent_decision(journal_seq, "missing target prefix"))?;
            let deps = spec.publication_deps(journal_seq);
            if spec.kind.needs_forecast_check() {
                LedgerWriter::check_forecast_prefix(
                    spec.cell,
                    spec.kind,
                    &deps,
                    body,
                    records,
                    |record| {
                        if let Some(registration) = planned.get(&record.body) {
                            return Ok(Some(registration.clone()));
                        }
                        let bytes = crate::cas::read_cas_verified(
                            store,
                            self.world,
                            spec.cell,
                            record.body,
                        )?;
                        Ok(RegistrationPayload::decode_canonical(&bytes).ok())
                    },
                )?;
            }
            let record = LedgerRecord {
                cell: spec.cell,
                epoch: *epoch,
                seq: records.len() as u64,
                prev: records.last().map_or(GENESIS_PREV, |(_, digest)| *digest),
                body: spec.body_digest,
                kind: spec.kind,
                deps,
                recorded: spec.recorded.clone(),
            };
            let digest = record.digest()?;
            records.push((record, digest));
            if spec.kind == RecordKind::Registration {
                planned.insert(
                    spec.body_digest,
                    RegistrationPayload::decode_canonical(body)?,
                );
            }
        }
        Ok(prior)
    }

    fn publish_new<S: Store>(
        &self,
        store: &mut S,
        opj_writer: &mut LedgerWriter,
        req: SequencedOperationRequest,
        refusal: Option<u16>,
        max_cell_publishes_before_crash: Option<usize>,
        sink: &mut dyn TraceSink,
    ) -> Result<SequencedCommitReceipt, LedgerRefusal> {
        let opj_seq = opj_writer.next_seq();

        let planned_write_digests: Vec<(CellId, Digest32)> = req
            .writes
            .iter()
            .map(|w| (w.cell, compute_cas_digest(&w.body_bytes)))
            .collect();

        if let Some(refusal_code) = refusal {
            // A refusal records the read vector even though it publishes no
            // writes. Authenticate that same evidence now, before the journal
            // could acquire a decision that recovery cannot substantiate.
            let observed = req
                .reads
                .iter()
                .filter_map(|&(cell, seq, digest)| {
                    (seq != SEQ_EMPTY_CELL).then_some((cell, (seq, digest)))
                })
                .collect();
            self.close_publication_cut(store, &observed, sink)?;
            let refused_entry = OperationJournalEntry {
                op: req.op,
                seq: opj_seq,
                reads: req.reads,
                scopes: req.scopes,
                writes: planned_write_digests,
                lease: req.lease,
                decision: CommitDecision::Refused(refusal_code),
            };
            let envelope = PlannedOpEnvelope {
                entry: refused_entry,
                write_specs: Vec::new(),
            };
            let env_bytes = envelope.to_canonical_bytes()?;
            let _ = opj_writer.append(
                store,
                AppendRequest {
                    world: self.world,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: env_bytes,
                    deps: Vec::new(),
                    recorded: req.recorded,
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(opj_seq),
                },
                sink,
            )?;
            return Err(LedgerRefusal::StaleBasis {
                cell: CellId::OperationJournal,
                detail: format!(
                    "cross-cell invariant scope refused operation (refusal_code={refusal_code})"
                ),
            });
        }

        // A committed decision is irrevocable. No target may depend on a later
        // occurrence, or require publication that its own writer would refuse.
        let mut write_specs = Vec::with_capacity(req.writes.len());
        for (w, &(_, body_digest)) in req.writes.iter().zip(planned_write_digests.iter()) {
            write_specs.push(PlannedWriteMeta {
                cell: w.cell,
                kind: w.kind,
                body_digest,
                extra_deps: w.extra_deps.clone(),
                recorded: w.recorded.clone(),
                metadata: w.metadata.clone(),
            });
        }

        let mut heads = self.check_publications(
            store,
            opj_seq,
            &write_specs,
            Some(&req.writes),
            req.reads.iter().map(|read| read.0),
            sink,
        )?;
        // Stage every planned write's CAS payload durably BEFORE committing CELL-OPJ.
        for (w, spec) in req.writes.iter().zip(&write_specs) {
            store.put_cas_object(self.world, spec.body_digest, &w.body_bytes)?;
            store.fsync_cas(self.world, spec.body_digest)?;
        }

        // Linearize by committing `OperationJournalEntry { decision: Committed }` to `CELL-OPJ`.
        let journal_entry = OperationJournalEntry {
            op: req.op,
            seq: opj_seq,
            reads: req.reads,
            scopes: req.scopes,
            writes: planned_write_digests,
            lease: req.lease,
            decision: CommitDecision::Committed,
        };
        let envelope = PlannedOpEnvelope {
            entry: journal_entry,
            write_specs,
        };
        let env_bytes = envelope.to_canonical_bytes()?;
        let opj_record = opj_writer.append(
            store,
            AppendRequest {
                world: self.world,
                kind: RecordKind::ClaimCommit,
                body_bytes: env_bytes,
                deps: Vec::new(),
                recorded: req.recorded,
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(opj_seq),
            },
            sink,
        )?;

        // Publish journal-committed writes to every target cell (citing CELL-OPJ seq).
        let mut published_records = Vec::with_capacity(envelope.write_specs.len());

        for (idx, (w, spec)) in req
            .writes
            .into_iter()
            .zip(&envelope.write_specs)
            .enumerate()
        {
            if let Some(limit) = max_cell_publishes_before_crash
                && idx >= limit
            {
                return Err(LedgerRefusal::StoreIo {
                    op: "sequencer_publish_cell",
                    detail: format!(
                        "simulated crash after {idx}/{} cell publication(s) post-CELL-OPJ seq {opj_seq}",
                        envelope.write_specs.len()
                    ),
                });
            }
            let committed =
                self.publish_occurrence(store, opj_seq, spec, w.body_bytes, &mut heads, sink)?;
            published_records.push(committed);
        }

        self.receipt(store, envelope.entry, opj_record, published_records, sink)
    }

    fn receipt<S: Store>(
        &self,
        store: &mut S,
        journal_entry: OperationJournalEntry,
        opj_record: CommittedRecord,
        published_records: Vec<CommittedRecord>,
        sink: &mut dyn TraceSink,
    ) -> Result<SequencedCommitReceipt, LedgerRefusal> {
        // End each target at this decision's last occurrence, even if another
        // writer has advanced a cell by the time the receipt is reconstructed.
        let mut heads = BTreeMap::new();
        for committed in std::iter::once(&opj_record).chain(&published_records) {
            heads.insert(
                committed.record.cell,
                (committed.record.seq, committed.digest),
            );
        }
        let closed_anchor = self.close_publication_cut(store, &heads, sink)?;
        Ok(SequencedCommitReceipt {
            journal_entry,
            opj_record,
            published_records,
            closed_anchor,
        })
    }

    /// Cover dependencies of every visible prefix, including third cells
    /// absent from the operation's write set. Only the required sequence of
    /// such a cell can enter the receipt, never its potentially newer head.
    fn close_publication_cut<S: Store>(
        &self,
        store: &mut S,
        heads: &PublicationHeads,
        sink: &mut dyn TraceSink,
    ) -> Result<Anchor, LedgerRefusal> {
        self.verify_publication_cut(store, heads, [], &mut PublicationPrefixes::new(), sink)
    }

    fn verify_publication_cut<S: Store>(
        &self,
        store: &mut S,
        heads: &PublicationHeads,
        external: impl IntoIterator<Item = (CellId, u64)>,
        prefixes: &mut PublicationPrefixes,
        sink: &mut dyn TraceSink,
    ) -> Result<Anchor, LedgerRefusal> {
        // Repeated references to a cell only require its highest sequence.
        // Keep the work list bounded by the number of cells.
        let mut pending: BTreeMap<_, _> = heads.iter().map(|(&c, &(seq, _))| (c, seq)).collect();
        for (cell, seq) in external {
            pending
                .entry(cell)
                .and_modify(|n| *n = (*n).max(seq))
                .or_insert(seq);
        }
        let mut resolved = BTreeMap::<CellId, (u64, Digest32)>::new();
        while let Some((cell, seq)) = pending.pop_last() {
            if resolved.get(&cell).is_some_and(|&(done, _)| done >= seq) {
                continue;
            }
            let dangling = || LedgerRefusal::DanglingReference {
                cell,
                seq,
                anchor_ref: "operation receipt".to_owned(),
                detail: "publication dependency exceeds the verified cut".to_owned(),
            };
            if heads.get(&cell).is_some_and(|&(end, _)| end < seq) {
                return Err(dangling());
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = prefixes.entry(cell) {
                let epoch = if cell == CellId::OperationJournal {
                    self.opj_epoch
                } else {
                    self.resolve_cell_epoch(store, cell)?
                };
                let (_, records) =
                    verify_committed_prefix_internal(store, self.world, cell, epoch, sink)?;
                entry.insert((epoch, records));
            }
            let records = &prefixes[&cell].1;
            let end = usize::try_from(seq).map_err(|_| dangling())?;
            let (_, digest) = records.get(end).ok_or_else(dangling)?;
            if heads
                .get(&cell)
                .is_some_and(|&(last, expected)| seq == last && expected != *digest)
            {
                return Err(LedgerRefusal::DigestMismatch {
                    cell,
                    detail: format!("receipt differs from the committed record at {cell}#{seq}"),
                    quarantined: false,
                });
            }
            let start = resolved
                .insert(cell, (seq, *digest))
                .map_or(0, |(n, _)| n as usize + 1);
            for (record, _) in &records[start..=end] {
                for &(dependency, required) in &record.deps {
                    pending
                        .entry(dependency)
                        .and_modify(|n| *n = (*n).max(required))
                        .or_insert(required);
                }
            }
        }
        Ok(Anchor(
            resolved
                .into_iter()
                .map(|(cell, (seq, digest))| (cell, seq, digest))
                .collect(),
        ))
    }

    // A journal lease serializes sequencers, but not a direct cell writer.
    // Check the preflight position under the actual target lease, before
    // recovery can discard a tail or an append can duplicate an occurrence.
    fn check_target_head<S: Store>(
        &self,
        store: &mut S,
        cell: CellId,
        heads: &PublicationHeads,
        sink: &mut dyn TraceSink,
    ) -> Result<(), LedgerRefusal> {
        guard_action_authority(store, self.world, cell, sink)?;
        let current = store.read_committed_head(self.world, cell)?;
        if current.map(|head| (head.seq, head.digest)) != heads.get(&cell).copied() {
            return Err(LedgerRefusal::StaleBasis {
                cell,
                detail: "target changed after publication preflight".to_owned(),
            });
        }
        Ok(())
    }

    fn publish_occurrence<S: Store>(
        &self,
        store: &mut S,
        seq: u64,
        spec: &PlannedWriteMeta,
        body_bytes: Vec<u8>,
        heads: &mut PublicationHeads,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedRecord, LedgerRefusal> {
        let epoch = self.resolve_cell_epoch(store, spec.cell)?;
        let next = heads
            .get(&spec.cell)
            .map_or(0, |(seq, _)| seq.saturating_add(1));
        let committed = LedgerWriter::with_writer(
            store,
            self.world,
            spec.cell,
            epoch,
            sink,
            |store, sink| self.check_target_head(store, spec.cell, heads, sink),
            |writer, store, sink, ()| {
                writer.append(
                    store,
                    AppendRequest {
                        world: self.world,
                        kind: spec.kind,
                        body_bytes,
                        deps: spec.publication_deps(seq),
                        recorded: spec.recorded.clone(),
                        metadata: spec.metadata.clone(),
                        expected_seq: Some(next),
                    },
                    sink,
                )
            },
        )?;
        heads.insert(spec.cell, (committed.record.seq, committed.digest));
        Ok(committed)
    }

    /// Recover after a crash between sequencer decision (`CELL-OPJ` commit) and target cell
    /// publication, republishing every committed operation **exactly once** (idempotent skip
    /// for already-published cells, zero duplicate applies, zero uncommitted leak).
    pub fn recover_and_republish<S: Store>(
        &mut self,
        store: &mut S,
        sink: &mut dyn TraceSink,
    ) -> Result<OpjRecoveryReport, LedgerRefusal> {
        guard_action_authority(store, self.world, CellId::OperationJournal, sink)?;
        let owner = operation_owner(store, self.world, &self.tenant)?;
        LedgerWriter::with_writer(
            store,
            self.world,
            CellId::OperationJournal,
            self.opj_epoch,
            sink,
            |store, sink| self.verified_operations(store, &owner, None, sink),
            |writer, store, sink, history| {
                writer.check_write_authority(store, sink)?;
                self.republish_missing(store, history, sink)
            },
        )
    }

    // Read versions are the evidence used to make a decision, not necessarily
    // dependencies of its publications. A later head cannot replace an earlier
    // read. Verify the needed prefixes together and keep the receipt's cut intact.
    fn verify_decision_prefixes<S: Store>(
        &self,
        store: &mut S,
        plans: &BTreeMap<u64, PlannedOpEnvelope>,
        prefixes: &mut PublicationPrefixes,
        sink: &mut dyn TraceSink,
    ) -> Result<PublicationHeads, LedgerRefusal> {
        // Previously published records also establish lower bounds. Include
        // their transitive sources even when no read explicitly names them.
        let heads = prefixes
            .iter()
            .filter_map(|(&cell, (_, records))| {
                let (record, digest) = records.last()?;
                Some((cell, (record.seq, *digest)))
            })
            .collect();
        let reads = plans.values().flat_map(|plan| &plan.entry.reads);
        let required = reads.filter_map(|&(cell, seq, _)| {
            (cell != CellId::OperationJournal && seq != SEQ_EMPTY_CELL).then_some((cell, seq))
        });
        self.verify_publication_cut(store, &heads, required, prefixes, sink)?;
        Ok(heads)
    }

    // Submission and recovery use the very same verified decision index, ordered
    // occurrence check and publication ownership rules. Recovery may additionally
    // discard uncommitted tails under the target cell's own lease.
    fn verified_operations<S: Store>(
        &self,
        store: &mut S,
        owner: &InvariantScopeId,
        submit_targets: Option<BTreeSet<CellId>>,
        sink: &mut dyn TraceSink,
    ) -> Result<VerifiedOperations, LedgerRefusal> {
        guard_action_authority(store, self.world, CellId::OperationJournal, sink)?;
        let (_, opj_records) = verify_committed_prefix_internal(
            store,
            self.world,
            CellId::OperationJournal,
            self.opj_epoch,
            sink,
        )?;

        let mut by_operation = BTreeMap::new();
        let mut decisions = BTreeMap::new();
        let recovering = submit_targets.is_none();
        let mut inspect_cells = submit_targets.unwrap_or_default();
        let mut touched_cells = BTreeSet::new();
        if !opj_records.is_empty() {
            touched_cells.insert(CellId::OperationJournal);
        }

        let mut plans = BTreeMap::new();
        for (opj_rec, _) in &opj_records {
            let env_bytes = crate::cas::read_cas_verified(
                store,
                self.world,
                CellId::OperationJournal,
                opj_rec.body,
            )?;
            let envelope = PlannedOpEnvelope::from_journal_record(opj_rec, &env_bytes)?;
            let seq = opj_rec.seq;
            envelope.check_owner(owner)?;
            if by_operation.contains_key(&envelope.entry.op) {
                return Err(inconsistent_decision(
                    seq,
                    "more than one decision after commitment",
                ));
            }
            // A refusal can be the only mention of a target. No record in
            // that cell can claim the refusal as its publication authority.
            inspect_cells.extend(envelope.entry.writes.iter().map(|&(cell, _)| cell));
            // A refusal witnessed the read versions under the same lease. It
            // neither consumes the operation ID nor owns any publications.
            if envelope.entry.decision == CommitDecision::Committed {
                by_operation.insert(envelope.entry.op, seq);
                decisions.insert(seq, opj_rec.clone());
            }
            for spec in &envelope.write_specs {
                // Validate the whole historical contract plan before republishing any suffix.
                // Keep its authenticated source intact and attribute refusal to the journal.
                if spec.cell == CellId::Contract {
                    crate::registers::verify_stored_contract_write(
                        store,
                        self.world,
                        spec.cell,
                        Some((CellId::OperationJournal, opj_rec.seq)),
                        spec.body_digest,
                        &spec.metadata,
                    )?;
                }
                touched_cells.insert(spec.cell);
            }
            plans.insert(seq, envelope);
        }

        let mut verified = PublicationPrefixes::new();
        verified.insert(CellId::OperationJournal, (self.opj_epoch, opj_records));

        // An operation may depend on earlier CELL-OPJ entries. Attribute a record
        // to its unique matching write plan, not to every journal entry it cites.
        // Decode all plans first so a later operation's publications are recognised
        // while recovering an earlier one.
        let mut published: BTreeMap<(u64, CellId), Vec<LedgerRecord>> = BTreeMap::new();
        for cell in inspect_cells {
            // Check first-use targets before making their first decision
            // irrevocable. Inspection gives no right to discard a tail or
            // add a direct writer's head to the recovery anchor.
            let owned = touched_cells.contains(&cell);
            if !owned && store.read_committed_head(self.world, cell)?.is_none() {
                continue;
            }
            let target_epoch = self.resolve_cell_epoch(store, cell)?;
            let (_, records) =
                verify_committed_prefix_internal(store, self.world, cell, target_epoch, sink)?;
            let mut previous_owner = None;
            for (record, _) in &records {
                let journal_refs: BTreeSet<_> = record
                    .deps
                    .iter()
                    .filter(|(dependency, _)| *dependency == CellId::OperationJournal)
                    .map(|(_, seq)| *seq)
                    .collect();
                if journal_refs.is_empty() {
                    continue;
                }
                let owners: Vec<_> = journal_refs
                    .into_iter()
                    .filter(|seq| {
                        plans.get(seq).is_some_and(|plan| {
                            plan.write_specs
                                .iter()
                                .any(|spec| spec.matches_publication(record, *seq))
                        })
                    })
                    .collect();
                if owners.len() != 1 {
                    return Err(LedgerRefusal::DigestMismatch {
                        cell,
                        detail: format!(
                            "publication {}#{} has no unique matching committed recovery plan",
                            cell, record.seq
                        ),
                        quarantined: false,
                    });
                }
                if previous_owner.is_some_and(|prior| prior > owners[0]) {
                    return Err(inconsistent_decision(
                        owners[0],
                        "publication order reversed",
                    ));
                }
                previous_owner = Some(owners[0]);
                published
                    .entry((owners[0], cell))
                    .or_default()
                    .push(record.clone());
            }
            if owned {
                verified.insert(cell, (target_epoch, records));
            }
        }

        let verified_heads = self.verify_decision_prefixes(store, &plans, &mut verified, sink)?;
        let mut incomplete = None;
        let mut order = DecisionOrder::default();
        // Publication identity is a planned occurrence, not a body digest. Two
        // identical records in one cell must each be published once. Validate all
        // existing per-cell prefixes before appending any missing suffix.
        for (&seq, envelope) in &plans {
            if let Some(prior) = incomplete {
                return Err(inconsistent_decision(
                    prior,
                    "another decision follows an unfinished publication",
                ));
            }
            order.observe(&envelope.entry, |cell, pos| {
                let records = verified.get(&cell).map(|(_, records)| records);
                let (record, digest) = usize::try_from(pos)
                    .ok()
                    .and_then(|index| records?.get(index))
                    .ok_or_else(|| inconsistent_decision(seq, "missing read prefix"))?;
                Ok(Some((record, *digest)))
            })?;
            let mut planned_by_cell: BTreeMap<CellId, Vec<&PlannedWriteMeta>> = BTreeMap::new();
            for spec in &envelope.write_specs {
                planned_by_cell.entry(spec.cell).or_default().push(spec);
            }
            for (&cell, specs) in &planned_by_cell {
                let records = published.get(&(seq, cell)).map_or(&[][..], Vec::as_slice);
                let refusal = || LedgerRefusal::DigestMismatch {
                    cell,
                    detail: format!(
                        "published records do not match the ordered recovery plan for CELL-OPJ#{}",
                        seq
                    ),
                    quarantined: false,
                };
                if records.len() > specs.len() {
                    return Err(refusal());
                }
                if records.len() < specs.len() {
                    incomplete = Some(seq);
                }
                for (record, spec) in records.iter().zip(specs) {
                    if !spec.matches_publication(record, seq) {
                        return Err(refusal());
                    }
                    order.publish(seq, record)?;
                }
            }
        }

        plans.retain(|_, plan| plan.entry.decision == CommitDecision::Committed);
        // Only the final decision can be incomplete. Recover its outstanding
        // occurrences in original plan order, including repeated equal bodies.
        let incomplete = incomplete.map(|seq| {
            let mut occurrences = BTreeMap::<CellId, usize>::new();
            let mut missing = Vec::new();
            for spec in &plans[&seq].write_specs {
                let count = occurrences.entry(spec.cell).or_default();
                if *count >= published.get(&(seq, spec.cell)).map_or(0, Vec::len) {
                    missing.push(spec.clone());
                }
                *count += 1;
            }
            (seq, missing)
        });
        let history = VerifiedOperations {
            by_operation,
            decisions,
            committed_plans: plans,
            published,
            touched_cells,
            verified_heads,
            incomplete,
        };
        if recovering {
            self.prepare_recovery(store, &history, &verified, sink)?;
        }
        Ok(history)
    }

    fn prepare_recovery<S: Store>(
        &self,
        store: &mut S,
        history: &VerifiedOperations,
        verified: &PublicationPrefixes,
        sink: &mut dyn TraceSink,
    ) -> Result<(), LedgerRefusal> {
        if let Some((seq, missing)) = &history.incomplete {
            self.check_publications(
                store,
                *seq,
                missing,
                None,
                history.touched_cells.iter().copied(),
                sink,
            )?;
        }

        // Only now can we abandon tails. Recheck the verified head under
        // each target lease, including on a completely published decision.
        for &cell in &history.touched_cells {
            if cell == CellId::OperationJournal {
                continue;
            }
            let (epoch, _) = verified
                .get(&cell)
                .ok_or_else(|| LedgerRefusal::DigestMismatch {
                    cell,
                    detail: "missing verified recovery target".to_owned(),
                    quarantined: false,
                })?;
            LedgerWriter::with_writer(
                store,
                self.world,
                cell,
                *epoch,
                sink,
                |store, sink| self.check_target_head(store, cell, &history.verified_heads, sink),
                |_, _, _, ()| Ok::<_, LedgerRefusal>(()),
            )?;
        }
        Ok(())
    }

    fn republish_missing<S: Store>(
        &self,
        store: &mut S,
        history: VerifiedOperations,
        sink: &mut dyn TraceSink,
    ) -> Result<OpjRecoveryReport, LedgerRefusal> {
        let VerifiedOperations {
            committed_plans,
            published,
            touched_cells,
            mut verified_heads,
            incomplete,
            ..
        } = history;
        let mut republished_writes = 0usize;
        let already_published_writes = published.values().map(Vec::len).sum();
        if let Some((seq, missing)) = incomplete {
            for spec in &missing {
                // Republish idempotently from durable CAS body.
                let body_bytes =
                    crate::cas::read_cas_verified(store, self.world, spec.cell, spec.body_digest)?;
                self.publish_occurrence(store, seq, spec, body_bytes, &mut verified_heads, sink)?;
                republished_writes += 1;
            }
        }

        for cell in touched_cells {
            if !verified_heads.contains_key(&cell) {
                return Err(LedgerRefusal::DigestMismatch {
                    cell,
                    detail: "missing cell after operation recovery".to_owned(),
                    quarantined: false,
                });
            }
            self.check_target_head(store, cell, &verified_heads, sink)?;
        }
        let closed_anchor = self.close_publication_cut(store, &verified_heads, sink)?;

        Ok(OpjRecoveryReport {
            committed_entries: committed_plans.len(),
            republished_writes,
            already_published_writes,
            closed_anchor,
        })
    }
}

// ============================================================================
// Dependency-Closed LedgerReader (INV-LEDGER-6, refusal 232 DanglingReference)
// ============================================================================

#[derive(Clone, Copy)]
enum JournalRead {
    Heads,
    RecordsThrough(u64),
}

/// Read-only view enforcing committed-only, dependency-closed reads at [`Anchor`]s.
#[derive(Clone, Debug)]
pub struct LedgerReader {
    world: WorldKind,
    tenant: Option<TenantId>,
    cell_epochs: BTreeMap<CellId, u64>,
}

impl LedgerReader {
    /// Create a reader scoped to one [`WorldKind`] lane.
    #[must_use]
    pub fn new(world: WorldKind) -> Self {
        Self {
            world,
            tenant: None,
            cell_epochs: BTreeMap::new(),
        }
    }

    /// Require the given tenant on a register read. A named store also
    /// binds the world instance. Check only decisions visible at the cut.
    #[must_use]
    pub fn for_tenant(world: WorldKind, tenant: TenantId) -> Self {
        Self {
            tenant: Some(tenant),
            ..Self::new(world)
        }
    }

    /// Register the active epoch to inspect for `cell` (defaults to `store.active_epoch` or `0`).
    pub fn with_cell_epoch(mut self, cell: CellId, epoch: u64) -> Self {
        self.cell_epochs.insert(cell, epoch);
        self
    }

    fn resolve_epoch<S: Store>(&self, store: &S, cell: CellId) -> Result<u64, LedgerRefusal> {
        if let Some(tenant) = &self.tenant {
            partition_world(store, self.world, tenant)?;
        }
        if let Some(&ep) = self.cell_epochs.get(&cell) {
            return Ok(ep);
        }
        Ok(store.active_epoch(self.world, cell)?.unwrap_or(0))
    }

    fn verified_prefix<S: Store>(
        &self,
        store: &mut S,
        cell: CellId,
        epoch: u64,
        read: JournalRead,
        sink: &mut dyn TraceSink,
    ) -> Result<(VerifyReport, Vec<(LedgerRecord, Digest32)>), LedgerRefusal> {
        let (report, records) =
            verify_committed_prefix_internal(store, self.world, cell, epoch, sink)?;
        if cell == CellId::OperationJournal
            && let Some(tenant) = &self.tenant
        {
            let owner = operation_owner(store, self.world, tenant)?;
            for (record, _) in &records {
                if matches!(read, JournalRead::RecordsThrough(seq) if record.seq > seq) {
                    break;
                }
                let body = crate::cas::read_cas_verified(store, self.world, cell, record.body)?;
                match read {
                    // A damaged decision must remain locatable by its authenticated
                    // head. No record or projection can be returned on that basis.
                    JournalRead::Heads => {
                        if let Ok(plan) = PlannedOpEnvelope::decode_canonical(&body) {
                            plan.check_owner(&owner)?;
                        }
                    }
                    JournalRead::RecordsThrough(_) => {
                        PlannedOpEnvelope::from_journal_record(record, &body)?
                            .check_owner(&owner)?;
                    }
                }
            }
        }
        Ok((report, records))
    }

    // A selection of register heads or raw records can omit the journal.
    // A tenant-bound reader must still check who made the decisions.
    fn check_omitted_journal<S: Store>(
        &self,
        store: &mut S,
        cells: &[CellId],
        read: JournalRead,
        sink: &mut dyn TraceSink,
    ) -> Result<(), LedgerRefusal> {
        if self.tenant.is_some() && !cells.contains(&CellId::OperationJournal) {
            let cell = CellId::OperationJournal;
            let epoch = self.resolve_epoch(store, cell)?;
            self.verified_prefix(store, cell, epoch, read, sink)?;
        }
        Ok(())
    }

    /// Snapshot current verified committed heads for `cells` into a canonical [`Anchor`].
    pub fn snapshot_anchor<S: Store>(
        &self,
        store: &mut S,
        cells: &[CellId],
        sink: &mut dyn TraceSink,
    ) -> Result<Anchor, LedgerRefusal> {
        self.check_omitted_journal(store, cells, JournalRead::Heads, sink)?;
        let mut entries = Vec::with_capacity(cells.len());
        for &cell in cells {
            let ep = self.resolve_epoch(store, cell)?;
            let (report, _) = self.verified_prefix(store, cell, ep, JournalRead::Heads, sink)?;
            if let Some(head) = report.head {
                entries.push((cell, head.seq, head.digest));
            }
        }
        Ok(Anchor(entries))
    }

    /// Snapshot verified cell heads and check that every record dependency is inside
    /// the resulting cut (INV-LEDGER-6). The caller must hold a stable read snapshot
    /// across all requested cells. Each committed prefix is decoded once, including
    /// earlier epochs. Verification establishes contiguous sequences from zero, so
    /// one maximum required sequence per dependency cell is sufficient.
    pub fn snapshot_closed_anchor<S: Store>(
        &self,
        store: &mut S,
        cells: &[CellId],
        sink: &mut dyn TraceSink,
    ) -> Result<Anchor, LedgerRefusal> {
        self.snapshot_closed_anchor_with_availability(store, cells, sink)
            .map(|(anchor, _)| anchor)
    }

    /// Verify the same stable cut as [`Self::snapshot_closed_anchor`] and
    /// return the maximum [`RecordTime::upper_bound_us`] across its committed
    /// records. Empty cuts have no bound. A head alone cannot establish this
    /// value because older records can have greater clock uncertainty.
    pub fn snapshot_closed_anchor_with_availability<S: Store>(
        &self,
        store: &mut S,
        cells: &[CellId],
        sink: &mut dyn TraceSink,
    ) -> Result<(Anchor, Option<i128>), LedgerRefusal> {
        self.check_omitted_journal(store, cells, JournalRead::Heads, sink)?;
        let mut entries = Vec::new();
        let mut available_us = None;
        let mut required = BTreeMap::<CellId, u64>::new();
        for cell in cells.iter().copied().collect::<BTreeSet<_>>() {
            let epoch = self.resolve_epoch(store, cell)?;
            let (report, records) =
                self.verified_prefix(store, cell, epoch, JournalRead::Heads, sink)?;
            if let Some(head) = report.head {
                entries.push((cell, head.seq, head.digest));
            }
            for (record, _) in records {
                available_us = available_us.max(Some(record.recorded.upper_bound_us()));
                for (dependency, seq) in record.deps {
                    let max_seq = required.entry(dependency).or_default();
                    *max_seq = (*max_seq).max(seq);
                }
            }
        }
        let anchor = Anchor(entries);
        for (cell, seq) in required {
            if anchor.hwm(cell).is_none_or(|(head, _)| head < seq) {
                return Err(LedgerRefusal::DanglingReference {
                    cell,
                    seq,
                    anchor_ref: anchor.to_anchor_ref()?.to_string(),
                    detail: "committed record depends on a cell sequence outside the snapshot"
                        .into(),
                });
            }
        }
        Ok((anchor, available_us))
    }

    /// Read all verified committed records for `cell` (never exposes uncommitted tail bytes).
    pub fn read_committed_records<S: Store>(
        &self,
        store: &mut S,
        cell: CellId,
        sink: &mut dyn TraceSink,
    ) -> Result<Vec<LedgerRecord>, LedgerRefusal> {
        let read = JournalRead::RecordsThrough(u64::MAX);
        self.check_omitted_journal(store, &[cell], read, sink)?;
        let ep = self.resolve_epoch(store, cell)?;
        let (_, records) = self.verified_prefix(store, cell, ep, read, sink)?;
        Ok(records.into_iter().map(|(rec, _)| rec).collect())
    }

    /// Read committed records for `cell` up to `anchor`, verifying full dependency closure
    /// across all referenced `(dep_cell, dep_seq)` pairs (`INV-LEDGER-6`).
    ///
    /// Refuses `232 DanglingReference` (exit `6`) naming the unresolvable `(cell, seq)` and
    /// `anchor_ref` if any record visible at `anchor` depends on a record missing from
    /// `anchor` or not yet committed in the store.
    pub fn read_at_anchor<S: Store>(
        &self,
        store: &mut S,
        cell: CellId,
        anchor: &Anchor,
        sink: &mut dyn TraceSink,
    ) -> Result<Vec<LedgerRecord>, LedgerRefusal> {
        let anchor_ref = anchor.to_anchor_ref()?;
        let anchor_ref_str = anchor_ref.to_string();

        let Some((target_seq, target_digest)) = anchor.hwm(cell) else {
            return Err(LedgerRefusal::DanglingReference {
                cell,
                seq: 0,
                anchor_ref: anchor_ref_str,
                detail: "target cell absent from anchor".to_string(),
            });
        };

        let cell_epoch = self.resolve_epoch(store, cell)?;
        let (_, all_records) = self.verified_prefix(
            store,
            cell,
            cell_epoch,
            JournalRead::RecordsThrough(target_seq),
            sink,
        )?;

        let target_idx =
            usize::try_from(target_seq).map_err(|_| LedgerRefusal::DanglingReference {
                cell,
                seq: target_seq,
                anchor_ref: anchor_ref_str.clone(),
                detail: "anchor seq overflows usize".to_string(),
            })?;
        let Some((_, actual_digest)) = all_records.get(target_idx) else {
            return Err(LedgerRefusal::DanglingReference {
                cell,
                seq: target_seq,
                anchor_ref: anchor_ref_str,
                detail: "anchor seq exceeds verified committed head".to_string(),
            });
        };
        if *actual_digest != target_digest {
            return Err(LedgerRefusal::DigestMismatch {
                cell,
                detail: format!(
                    "anchor digest mismatch at seq {target_seq}: anchor={target_digest} chain={actual_digest}"
                ),
                quarantined: false,
            });
        }

        let visible = &all_records[..=target_idx];

        // Verify dependency closure over every visible record's dependencies.
        let mut verified_dep_heads: BTreeMap<CellId, u64> = BTreeMap::new();
        verified_dep_heads.insert(cell, target_seq);

        for (rec, _) in visible {
            for &(dep_cell, dep_seq) in &rec.deps {
                let Some((anchor_dep_seq, anchor_dep_digest)) = anchor.hwm(dep_cell) else {
                    return Err(LedgerRefusal::DanglingReference {
                        cell: dep_cell,
                        seq: dep_seq,
                        anchor_ref: anchor_ref_str,
                        detail: "dependency cell absent from anchor".to_string(),
                    });
                };
                if dep_seq > anchor_dep_seq {
                    return Err(LedgerRefusal::DanglingReference {
                        cell: dep_cell,
                        seq: dep_seq,
                        anchor_ref: anchor_ref_str,
                        detail: format!(
                            "dependency seq {dep_seq} exceeds anchor high-water mark {anchor_dep_seq}"
                        ),
                    });
                }
                if let std::collections::btree_map::Entry::Vacant(slot) =
                    verified_dep_heads.entry(dep_cell)
                {
                    let dep_epoch = self.resolve_epoch(store, dep_cell)?;
                    let (_, dep_records) = self.verified_prefix(
                        store,
                        dep_cell,
                        dep_epoch,
                        JournalRead::RecordsThrough(anchor_dep_seq),
                        sink,
                    )?;
                    let dep_hwm_idx = usize::try_from(anchor_dep_seq).map_err(|_| {
                        LedgerRefusal::DanglingReference {
                            cell: dep_cell,
                            seq: dep_seq,
                            anchor_ref: anchor_ref_str.clone(),
                            detail: "dependency anchor seq overflows usize".to_string(),
                        }
                    })?;
                    let Some((_, dep_actual_digest)) = dep_records.get(dep_hwm_idx) else {
                        return Err(LedgerRefusal::DanglingReference {
                            cell: dep_cell,
                            seq: dep_seq,
                            anchor_ref: anchor_ref_str,
                            detail:
                                "dependency cell has not committed up to anchor high-water mark"
                                    .to_string(),
                        });
                    };
                    if *dep_actual_digest != anchor_dep_digest {
                        return Err(LedgerRefusal::DigestMismatch {
                            cell: dep_cell,
                            detail: format!(
                                "dependency anchor digest mismatch at seq {anchor_dep_seq}"
                            ),
                            quarantined: false,
                        });
                    }
                    slot.insert(anchor_dep_seq);
                }
            }
        }

        sink.emit(LedgerTraceEvent {
            event: "read_at_anchor",
            world: self.world,
            cell,
            epoch: cell_epoch,
            seq: Some(target_seq),
            digest: Some(target_digest),
            body: None,
            refusal_code: None,
            exit_code: None,
            detail: format!("returned {} dependency-closed record(s)", visible.len()),
        });

        Ok(visible.iter().map(|(rec, _)| rec.clone()).collect())
    }
}

// ============================================================================
// Unit & Property Tests (`unit:fdcare-ledger::ledger`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::{ProtectionLabel, RetentionClass};
    use fdcare_core::ids::TenantDecedentKey;

    fn test_time(us: i64) -> RecordTime {
        RecordTime::new(us, "sim_virtual_clock", 0).expect("valid RecordTime")
    }

    #[test]
    fn journal_reads_distinguish_legacy_refusals_misplaced_owners_and_unreadable_plans() {
        let world = WorldKind::Sim;
        let cell = CellId::OperationJournal;
        let tenant = TenantId::mint("funding-sim").unwrap();
        let owner = operation_owner(&InMemoryFaultStore::default(), world, &tenant).unwrap();
        let scope = InvariantScopeId::new("register:trust").unwrap();
        let reader = LedgerReader::for_tenant(world, tenant).with_cell_epoch(cell, 1);
        for (scopes, truncated, error) in [
            (vec![scope.clone()], false, None),
            (vec![scope.clone(), owner.clone()], false, None),
            (vec![owner.clone(), scope], false, Some(231)),
            (vec![owner.clone(), owner.clone()], false, Some(231)),
            (vec![owner], true, Some(235)),
        ] {
            let plan = PlannedOpEnvelope {
                entry: OperationJournalEntry {
                    op: OperationId::from_label("refused-credit"),
                    seq: 0,
                    reads: vec![(CellId::Trust, SEQ_EMPTY_CELL, GENESIS_PREV)],
                    scopes,
                    writes: vec![(CellId::Trust, compute_cas_digest(b"proposed-credit"))],
                    lease: None,
                    decision: CommitDecision::Refused(140),
                },
                write_specs: vec![],
            };
            let mut body_bytes = plan.to_canonical_bytes().unwrap();
            if truncated {
                body_bytes.truncate(6);
            }
            let mut store = InMemoryFaultStore::default();
            let mut sink = NoopTraceSink;
            let mut writer = LedgerWriter::open(&mut store, world, cell, 1, &mut sink).unwrap();
            let posted = writer
                .append(
                    &mut store,
                    AppendRequest {
                        world,
                        kind: RecordKind::ClaimCommit,
                        body_bytes,
                        deps: vec![],
                        recorded: test_time(1),
                        metadata: MetadataContract::non_personal(),
                        expected_seq: Some(0),
                    },
                    &mut sink,
                )
                .unwrap();
            writer.close(&mut store).unwrap();
            store.simulate_restart();
            store.clear_op_log();
            let anchor = Anchor(vec![(cell, 0, posted.digest)]);
            let heads = reader.snapshot_anchor(&mut store, &[cell], &mut sink);
            let records = reader.read_at_anchor(&mut store, cell, &anchor, &mut sink);
            if error == Some(231) {
                assert_eq!(heads.unwrap_err().code(), 231);
            } else {
                assert_eq!(heads.unwrap(), anchor);
            }
            match error {
                None => assert_eq!(records.unwrap(), [posted.record]),
                Some(code) => assert_eq!(records.unwrap_err().code(), code),
            }
            assert!(store.op_log().is_empty());
        }
    }

    fn custody_req(body: &[u8]) -> AppendRequest {
        AppendRequest {
            world: WorldKind::Sim,
            kind: RecordKind::ClaimCommit,
            body_bytes: body.to_vec(),
            deps: Vec::new(),
            recorded: test_time(1_700_000_000_000_000),
            metadata: MetadataContract::protected(
                "custody_chain_of_possession",
                RetentionClass::StatutoryCustody,
            ),
            expected_seq: None,
        }
    }

    #[test]
    fn crc32c_matches_rfc3720_standard_vectors() {
        assert_eq!(crc32c(b""), 0x0000_0000);
        assert_eq!(crc32c(b"123456789"), 0xE306_9283);
        assert_eq!(crc32c(&[0x00u8; 32]), 0x8A91_36AA);
        assert_eq!(crc32c(&[0xFFu8; 32]), 0x62A8_AB43);
        let asc: Vec<u8> = (0u8..32u8).collect();
        assert_eq!(crc32c(&asc), 0x46DD_794E);
    }

    #[test]
    fn cell_id_parse_and_wire_refuse_cell_gym_inv_ledger_3() {
        assert_eq!(
            CellId::parse("CELL-CUST").expect("custody"),
            CellId::Custody
        );
        assert_eq!(CellId::parse("custody").expect("slug"), CellId::Custody);
        let err = CellId::parse("CELL-GYM").expect_err("CELL-GYM must be refused");
        assert!(matches!(err, LedgerRefusal::SealedCellForbidden { .. }));
        assert_eq!(err.exit_code(), 7);
        assert!(err.fix().contains("INV-LEDGER-3"));

        let wire_err = CellId::from_tag(SEALED_GYM_CELL_TAG).expect_err("sealed gym tag must fail");
        assert!(matches!(
            wire_err,
            LedgerRefusal::SealedCellForbidden { .. }
        ));
    }

    #[test]
    fn append_verify_chain_and_publish_durability_order() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open writer");

        store.clear_op_log();
        let c0 = writer
            .append(&mut store, custody_req(b"custody_intake:leg=0"), &mut sink)
            .expect("append seq 0");
        assert_eq!(c0.record.seq, 0);
        assert_eq!(c0.record.prev, GENESIS_PREV);

        // Verify exact publish order: CAS durable -> segment durable -> CommittedHead durable -> dir fsync.
        assert_eq!(
            store.op_log(),
            &[
                StoreOp::PutCas,
                StoreOp::FsyncCas,
                StoreOp::AppendSegment,
                StoreOp::FsyncSegment,
                StoreOp::WriteHead,
                StoreOp::FsyncHead,
                StoreOp::FsyncDir,
            ]
        );

        let c1 = writer
            .append(&mut store, custody_req(b"custody_cooler:leg=1"), &mut sink)
            .expect("append seq 1");
        assert_eq!(c1.record.seq, 1);
        assert_eq!(c1.record.prev, c0.digest);

        let c2 = writer
            .append(&mut store, custody_req(b"custody_release:leg=2"), &mut sink)
            .expect("append seq 2");
        assert_eq!(c2.record.seq, 2);
        assert_eq!(c2.record.prev, c1.digest);

        writer.close(&mut store).expect("close writer");

        let report =
            verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink).expect("verify");
        assert_eq!(report.record_count, 3);
        assert_eq!(report.uncommitted_tail_bytes, 0);
        assert_eq!(report.segment_version, Some(SEGMENT_VERSION_CURRENT));
        assert_eq!(report.head, Some(c2.head));
        assert!(
            store
                .quarantine_info(WorldKind::Sim, CellId::Custody)
                .is_none()
        );
    }

    #[test]
    fn flipped_byte_in_body_prev_crc_and_len_each_refuse_235_and_quarantine() {
        let mut base = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut base, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open");
        let c0 = writer
            .append(&mut base, custody_req(b"custody_event_zero"), &mut sink)
            .expect("append 0");
        let _c1 = writer
            .append(&mut base, custody_req(b"custody_event_one"), &mut sink)
            .expect("append 1");
        writer.close(&mut base).expect("close");

        // Layout: [SegmentHeader: 15B] [len0: 4B] [record0: len0 B] [crc0: 4B] [len1: 4B] ...
        let seg = base.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
        let len0 = u32::from_le_bytes([seg[15], seg[16], seg[17], seg[18]]) as usize;
        let frame0_rec_start = SEGMENT_HEADER_LEN + 4;
        // Inside LedgerRecord: cell(1) + epoch(8) + seq(8) = 17 bytes before `prev`(32 bytes).
        let prev_offset = frame0_rec_start + 17;
        let crc0_offset = frame0_rec_start + len0;
        let len0_offset = SEGMENT_HEADER_LEN;

        // 1. Flip byte in CAS body
        {
            let mut s = base.clone();
            assert!(s.flip_cas_byte(WorldKind::Sim, c0.record.body, 3, 0x01));
            let before = s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
            let err = verify_cell(&mut s, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect_err("body flip must refuse 235");
            assert_eq!(err.code(), 235);
            assert_eq!(err.exit_code(), 8);
            assert!(err.fix().contains("never repaired in place"));
            assert!(err.fix().contains("fdcare ledger verify --cell custody"));
            assert!(s.quarantine_info(WorldKind::Sim, CellId::Custody).is_some());
            assert_eq!(
                s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1),
                before
            );
        }

        // 2. Flip byte in `prev` (with CRC recomputed to prove hash-chain check catches it even
        //    if CRC were rewritten, AND raw flip caught by CRC/chain)
        {
            let mut s = base.clone();
            assert!(s.flip_segment_byte(WorldKind::Sim, CellId::Custody, 1, prev_offset, 0x80));
            // Also rewrite frame0's CRC so CRC passes and hash-chain `prev` check is directly hit!
            let mut raw = s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
            let new_crc = crc32c(&raw[frame0_rec_start..frame0_rec_start + len0]);
            raw[crc0_offset..crc0_offset + 4].copy_from_slice(&new_crc.to_le_bytes());
            s.set_raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1, raw.clone());
            let err = verify_cell(&mut s, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect_err("prev flip must refuse 235");
            assert_eq!(err.code(), 235);
            assert_eq!(err.exit_code(), 8);
            assert!(s.quarantine_info(WorldKind::Sim, CellId::Custody).is_some());
            assert_eq!(s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1), raw);
        }

        // 3. Flip byte in CRC-32C
        {
            let mut s = base.clone();
            assert!(s.flip_segment_byte(WorldKind::Sim, CellId::Custody, 1, crc0_offset, 0x01));
            let before = s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
            let err = verify_cell(&mut s, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect_err("CRC flip must refuse 235");
            assert_eq!(err.code(), 235);
            assert_eq!(err.exit_code(), 8);
            assert!(s.quarantine_info(WorldKind::Sim, CellId::Custody).is_some());
            assert_eq!(
                s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1),
                before
            );
        }

        // 4. Flip byte in frame `len`
        {
            let mut s = base.clone();
            assert!(s.flip_segment_byte(WorldKind::Sim, CellId::Custody, 1, len0_offset, 0x04));
            let before = s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
            let err = verify_cell(&mut s, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect_err("len flip must refuse 235");
            assert_eq!(err.code(), 235);
            assert_eq!(err.exit_code(), 8);
            assert!(s.quarantine_info(WorldKind::Sim, CellId::Custody).is_some());
            assert_eq!(
                s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1),
                before
            );
        }
    }

    #[test]
    fn torn_tail_beyond_head_is_abandoned_while_torn_prefix_quarantines() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open");
        let _c0 = writer
            .append(&mut store, custody_req(b"committed_0"), &mut sink)
            .expect("append 0");
        let c1 = writer
            .append(&mut store, custody_req(b"committed_1"), &mut sink)
            .expect("append 1");
        let committed_len = store
            .raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1)
            .len();

        // Inject a partial segment write crash on seq 2 (before CommittedHead advances).
        store.set_fault(Some(StoreFault::PartialSegmentWrite { max_bytes: 19 }));
        let io_err = writer
            .append(&mut store, custody_req(b"uncommitted_2_torn"), &mut sink)
            .expect_err("partial segment write must fail append");
        assert!(matches!(io_err, LedgerRefusal::StoreIo { .. }));
        assert_eq!(
            store
                .raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1)
                .len(),
            committed_len + 19
        );

        // Simulate restart -> recover abandons the 19 torn tail bytes beyond CommittedHead!
        let mut torn_tail_store = store.clone();
        torn_tail_store.simulate_restart();
        let rec = recover_cell(
            &mut torn_tail_store,
            WorldKind::Sim,
            CellId::Custody,
            1,
            &mut sink,
        )
        .expect("torn tail beyond verified head must recover cleanly");
        assert_eq!(rec.recovered_head, Some(c1.head));
        assert_eq!(rec.record_count, 2);
        assert_eq!(rec.abandoned_tail_bytes, 19);
        assert_eq!(
            torn_tail_store
                .raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1)
                .len(),
            committed_len
        );
        assert!(
            torn_tail_store
                .quarantine_info(WorldKind::Sim, CellId::Custody)
                .is_none()
        );

        // Now tear 1 byte INSIDE the committed prefix -> must quarantine (235) and keep bytes!
        let mut torn_prefix_store = torn_tail_store.clone();
        torn_prefix_store.truncate_segment_raw(
            WorldKind::Sim,
            CellId::Custody,
            1,
            committed_len - 1,
        );
        let preserved = torn_prefix_store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
        let err = recover_cell(
            &mut torn_prefix_store,
            WorldKind::Sim,
            CellId::Custody,
            1,
            &mut sink,
        )
        .expect_err("torn byte inside committed prefix must quarantine");
        assert_eq!(err.code(), 235);
        assert_eq!(err.exit_code(), 8);
        assert!(
            torn_prefix_store
                .quarantine_info(WorldKind::Sim, CellId::Custody)
                .is_some()
        );
        assert_eq!(
            torn_prefix_store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1),
            preserved
        );
    }

    #[test]
    fn forged_committed_head_mac_refuses_235_and_quarantines() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open");
        let c0 = writer
            .append(&mut store, custody_req(b"custody_mac_check"), &mut sink)
            .expect("append");
        writer.close(&mut store).expect("close");

        let mut forged = c0.head;
        let mut bad_mac = *forged.mac.as_bytes();
        bad_mac[0] ^= 0xFF;
        forged.mac = Tag::from_bytes(bad_mac);
        store.overwrite_committed_head_raw(WorldKind::Sim, forged);

        let err = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect_err("forged MAC must refuse 235");
        assert_eq!(err.code(), 235);
        assert_eq!(err.exit_code(), 8);
        assert!(
            store
                .quarantine_info(WorldKind::Sim, CellId::Custody)
                .is_some()
        );
    }

    #[test]
    fn second_writer_on_same_cell_epoch_is_refused() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let writer1 = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("first writer succeeds");
        let err = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect_err("second writer on same cell/epoch must be refused");
        assert!(matches!(err, LedgerRefusal::WriterConflict { .. }));
        assert_eq!(err.exit_code(), 6);

        writer1.close(&mut store).expect("close first writer");
        let writer2 = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("writer opens cleanly after first closes");
        writer2.close(&mut store).expect("close second writer");
    }

    #[test]
    fn seq_gap_and_seq_reuse_are_refused() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open");
        let _ = writer
            .append(&mut store, custody_req(b"seq_0"), &mut sink)
            .expect("seq 0");

        // Gap: expected_seq = 5 when next_seq = 1
        let mut gap_req = custody_req(b"seq_5_gap");
        gap_req.expected_seq = Some(5);
        let gap_err = writer
            .append(&mut store, gap_req, &mut sink)
            .expect_err("seq gap must be refused");
        assert_eq!(
            gap_err,
            LedgerRefusal::SequenceViolation {
                cell: CellId::Custody,
                expected: 1,
                got: 5,
            }
        );

        // Reuse: expected_seq = 0 when next_seq = 1
        let mut reuse_req = custody_req(b"seq_0_reuse");
        reuse_req.expected_seq = Some(0);
        let reuse_err = writer
            .append(&mut store, reuse_req, &mut sink)
            .expect_err("seq reuse must be refused");
        assert_eq!(
            reuse_err,
            LedgerRefusal::SequenceViolation {
                cell: CellId::Custody,
                expected: 1,
                got: 0,
            }
        );

        // Contiguous seq = 1 succeeds
        let mut ok_req = custody_req(b"seq_1_ok");
        ok_req.expected_seq = Some(1);
        let c1 = writer
            .append(&mut store, ok_req, &mut sink)
            .expect("contiguous seq 1 succeeds");
        assert_eq!(c1.record.seq, 1);
        writer.close(&mut store).expect("close");
    }

    #[test]
    fn supersede_keeps_original_record_intact() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open");
        let c0 = writer
            .append(&mut store, custody_req(b"orig_custody_bay_a"), &mut sink)
            .expect("append orig");
        let c1 = writer
            .append_supersede(
                &mut store,
                0,
                custody_req(b"corrected_custody_bay_b"),
                &mut sink,
            )
            .expect("append supersede");
        assert_eq!(c1.record.seq, 1);
        assert_eq!(c1.record.kind, RecordKind::Supersede);
        assert!(c1.record.deps.contains(&(CellId::Custody, 0)));
        writer.close(&mut store).expect("close");

        let reader = LedgerReader::new(WorldKind::Sim).with_cell_epoch(CellId::Custody, 1);
        let records = reader
            .read_committed_records(&mut store, CellId::Custody, &mut sink)
            .expect("read committed");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0], c0.record);
        assert_eq!(records[0].kind, RecordKind::ClaimCommit);
        assert_eq!(records[1], c1.record);
        assert_eq!(records[1].kind, RecordKind::Supersede);
    }

    #[test]
    fn record_upper_bound_preserves_negative_times_and_full_width_uncertainty() {
        assert_eq!(RecordTime::new(-7, "test", 3).unwrap().upper_bound_us(), -4);
        assert_eq!(test_time(i64::MIN).upper_bound_us(), i128::from(i64::MIN));
        let latest = RecordTime::new(i64::MAX, "test", u64::MAX).unwrap();
        assert_eq!(latest.upper_bound_us(), i128::from(i64::MAX) + i128::from(u64::MAX));
    }

    #[test]
    fn closed_anchor_availability_covers_non_heads_and_all_cells() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let reader = LedgerReader::new(WorldKind::Sim);
        let cells = [CellId::Custody, CellId::Case, CellId::Case];
        let (empty, bound) = reader
            .snapshot_closed_anchor_with_availability(&mut store, &cells, &mut sink)
            .unwrap();
        assert!(empty.0.is_empty());
        assert_eq!(bound, None);

        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Case, 1, &mut sink).unwrap();
        for (body, at, offset) in [(b"case A", 10, 91), (b"case B", 20, 0)] {
            let mut request = custody_req(body);
            request.recorded = RecordTime::new(at, "test", offset).unwrap();
            writer.append(&mut store, request, &mut sink).unwrap();
        }
        writer.close(&mut store).unwrap();
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink).unwrap();
        let mut request = custody_req(b"custody A");
        request.recorded = test_time(100);
        request.deps.push((CellId::Case, 0));
        writer.append(&mut store, request, &mut sink).unwrap();
        writer.close(&mut store).unwrap();

        let (anchor, bound) = reader
            .snapshot_closed_anchor_with_availability(&mut store, &cells, &mut sink)
            .unwrap();
        assert_eq!(bound, Some(101));
        assert_eq!(anchor.0.len(), 2);
        assert_eq!(anchor, reader.snapshot_closed_anchor(&mut store, &cells, &mut sink).unwrap());
        let err = reader
            .snapshot_closed_anchor_with_availability(&mut store, &[CellId::Custody], &mut sink)
            .unwrap_err();
        assert_eq!(err.code(), 232);
    }

    #[test]
    fn dependency_closed_reader_refuses_232_on_missing_or_stale_dep() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;

        // Commit seq 0 in CELL-CASE, then seq 0 in CELL-CUST depending on (CELL-CASE, 0).
        let mut case_w = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Case, 1, &mut sink)
            .expect("open case");
        let case0 = case_w
            .append(&mut store, custody_req(b"case_intake_0"), &mut sink)
            .expect("case 0");
        case_w.close(&mut store).expect("close case");

        let mut cust_w =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open custody");
        let mut dep_req = custody_req(b"custody_referencing_case_0");
        dep_req.deps = vec![(CellId::Case, 0)];
        let cust0 = cust_w
            .append(&mut store, dep_req, &mut sink)
            .expect("custody 0");

        // Writing a dependency on an uncommitted (CELL-CASE, 9) refuses 232 immediately.
        let mut bad_write_req = custody_req(b"custody_dangling_dep");
        bad_write_req.deps = vec![(CellId::Case, 9)];
        let write_err = cust_w
            .append(&mut store, bad_write_req, &mut sink)
            .expect_err("dangling dep on append must refuse 232");
        assert_eq!(write_err.code(), 232);
        assert_eq!(write_err.exit_code(), 6);
        assert!(write_err.fix().contains("CELL-CASE#9"));
        cust_w.close(&mut store).expect("close custody");

        let reader = LedgerReader::new(WorldKind::Sim)
            .with_cell_epoch(CellId::Case, 1)
            .with_cell_epoch(CellId::Custody, 1);

        assert_eq!(
            reader
                .snapshot_closed_anchor(&mut store, &[CellId::Custody], &mut sink)
                .expect_err("dependency cell missing from snapshot")
                .code(),
            232,
        );
        let verified = reader
            .snapshot_closed_anchor(
                &mut store,
                &[CellId::Case, CellId::Custody, CellId::Case],
                &mut sink,
            )
            .expect("all dependencies in snapshot");
        assert_eq!(verified.hwm(CellId::Case), Some((0, case0.digest)));
        assert_eq!(verified.hwm(CellId::Custody), Some((0, cust0.digest)));
        assert_eq!(verified.0.len(), 2);
        // Anchor containing ONLY Custody (missing Case dependency) -> 232 DanglingReference!
        let incomplete_anchor = Anchor(vec![(CellId::Custody, 0, cust0.digest)]);
        let read_err = reader
            .read_at_anchor(&mut store, CellId::Custody, &incomplete_anchor, &mut sink)
            .expect_err("anchor missing dependency cell must refuse 232");
        assert_eq!(read_err.code(), 232);
        assert_eq!(read_err.exit_code(), 6);
        assert!(read_err.fix().contains("CELL-CASE#0"));

        // Dependency-closed anchor containing both Case#0 and Custody#0 succeeds!
        let closed_anchor = Anchor(vec![
            (CellId::Case, 0, case0.digest),
            (CellId::Custody, 0, cust0.digest),
        ]);
        let visible = reader
            .read_at_anchor(&mut store, CellId::Custody, &closed_anchor, &mut sink)
            .expect("dependency-closed anchor read succeeds");
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0], cust0.record);
    }

    #[test]
    fn segment_header_accepts_n_and_n_minus_1_and_refuses_n_plus_1() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open");
        let _c0 = writer
            .append(&mut store, custody_req(b"version_check"), &mut sink)
            .expect("append");
        writer.close(&mut store).expect("close");

        // Current version N (= 2) passes
        let rep_n = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("version N accepted");
        assert_eq!(rep_n.segment_version, Some(SEGMENT_VERSION_CURRENT));

        // Rewrite header version bytes to N - 1 (= 1) -> accepted!
        let mut seg_prev = store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
        seg_prev[4..6].copy_from_slice(&SEGMENT_VERSION_PREV.to_le_bytes());
        let mut s_prev = store.clone();
        s_prev.set_raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1, seg_prev);
        let rep_prev = verify_cell(&mut s_prev, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("version N-1 must be accepted");
        assert_eq!(rep_prev.segment_version, Some(SEGMENT_VERSION_PREV));

        // Rewrite header version bytes to N + 1 (= 3) -> refused!
        let mut seg_future = store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
        let future_ver = SEGMENT_VERSION_CURRENT + 1;
        seg_future[4..6].copy_from_slice(&future_ver.to_le_bytes());
        let mut s_future = store.clone();
        s_future.set_raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1, seg_future);
        let err = verify_cell(&mut s_future, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect_err("version N+1 must be refused");
        assert_eq!(
            err,
            LedgerRefusal::UnsupportedSegmentVersion {
                found: future_ver,
                min_supported: SEGMENT_VERSION_PREV,
                max_supported: SEGMENT_VERSION_CURRENT,
            }
        );
    }

    #[test]
    fn oversize_frame_above_16_mib_is_refused() {
        // Test Frame::decode_next header guard without allocating 16 MiB
        let oversize_len: u32 = MAX_FRAME_RECORD_LEN + 1;
        let mut fake = Vec::with_capacity(8);
        fake.extend_from_slice(&oversize_len.to_le_bytes());
        fake.extend_from_slice(&[0u8; 4]);
        assert_eq!(
            Frame::decode_next(&fake),
            Err(FrameDecodeError::Oversize {
                len: oversize_len,
                max: MAX_FRAME_RECORD_LEN,
            })
        );

        // Also test Frame::from_record_bytes on empty and > 16 MiB
        assert!(matches!(
            Frame::from_record_bytes(Vec::new()),
            Err(LedgerRefusal::OversizeFrame { len: 0, .. })
        ));
        let oversize_buf = vec![0xAAu8; (MAX_FRAME_RECORD_LEN as usize) + 1];
        assert!(matches!(
            Frame::from_record_bytes(oversize_buf),
            Err(LedgerRefusal::OversizeFrame { .. })
        ));
    }

    #[test]
    fn cross_world_pii_and_unlabelled_metadata_refusals() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();

        // Cross-world merge: Sim -> Real refuses 244 CrossWorldMerge (exit 3).
        let mut real_w =
            LedgerWriter::open(&mut store, WorldKind::Real, CellId::Custody, 1, &mut sink)
                .expect("open real cell for cross-world test");
        let sim_err = real_w
            .append(&mut store, custody_req(b"sim_record"), &mut sink)
            .expect_err("Sim record into Real ledger must refuse 244");
        assert_eq!(sim_err.code(), 244);
        assert_eq!(sim_err.exit_code(), 3);
        assert_eq!(sim_err.fix(), "worlds never merge (INV-P3)");

        for src in [WorldKind::Sim, WorldKind::Replay, WorldKind::Shadow] {
            let merge_err = real_w
                .validate_segment_merge_source(src, &mut sink)
                .expect_err("non-Real merge into Real must refuse 244");
            assert_eq!(merge_err.code(), 244);
            assert_eq!(merge_err.exit_code(), 3);
        }
        real_w.close(&mut store).expect("close real");

        // Direct identifier -> 215 PiiInRegister (exit 7); unlabelled metadata -> 216 (exit 7).
        let mut sim_w =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open sim");
        let pii_err = sim_w
            .append(
                &mut store,
                custody_req(b"{\"decedent_name\":\"John Public\",\"ssn\":\"123-45-6789\"}"),
                &mut sink,
            )
            .expect_err("direct PII must refuse 215");
        assert_eq!(pii_err.code(), 215);
        assert_eq!(pii_err.exit_code(), 7);
        assert!(pii_err.fix().contains("TenantDecedentKey"));

        let key = TenantDecedentKey::derive_from_salt_and_nonce(&[0x11u8; 32], &[0x22u8; 32]);
        let mut bad_meta = MetadataContract::non_personal();
        bad_meta.bind_protected_key(&key);
        let unlabelled_req = AppendRequest {
            world: WorldKind::Sim,
            kind: RecordKind::ClaimCommit,
            body_bytes: b"custody_opaque_event".to_vec(),
            deps: Vec::new(),
            recorded: test_time(1_700_000_000_000_100),
            metadata: bad_meta,
            expected_seq: None,
        };
        let meta_err = sim_w
            .append(&mut store, unlabelled_req, &mut sink)
            .expect_err("unlabelled pseudonymous key must refuse 216");
        assert_eq!(meta_err.code(), 216);
        assert_eq!(meta_err.exit_code(), 7);
        assert!(meta_err.fix().contains("ADR-LEDGER-06"));
        assert_eq!(
            meta_err,
            LedgerRefusal::MetadataUnlabelled {
                cell: CellId::Custody,
                reason: MetadataLabelFailure::MissingProtectedLabel,
            }
        );

        // Labelled with ProtectedPseudonymous but missing retention also refuses 216.
        let mut missing_ret_req = custody_req(b"custody_opaque_event_2");
        missing_ret_req.metadata = MetadataContract {
            label: ProtectionLabel::ProtectedPseudonymous,
            purpose: "custody_chain".to_string(),
            retention: None,
            carries_pseudonymous_keys: true,
        };
        let ret_err = sim_w
            .append(&mut store, missing_ret_req, &mut sink)
            .expect_err("missing retention must refuse 216");
        assert_eq!(ret_err.code(), 216);
        assert_eq!(ret_err.exit_code(), 7);
        sim_w.close(&mut store).expect("close sim");
    }

    #[test]
    fn canonical_codecs_round_trip_and_reject_malformed_bytes() {
        let header = SegmentHeader::with_version(SEGMENT_VERSION_PREV, CellId::Custody, 7);
        let h_bytes = header.to_canonical_bytes();
        let (decoded_h, rem) = SegmentHeader::decode_canonical(&h_bytes).expect("decode v1 header");
        assert_eq!(decoded_h, header);
        assert!(rem.is_empty());

        let mut bad_magic = h_bytes;
        bad_magic[0] = b'X';
        assert!(SegmentHeader::decode_canonical(&bad_magic).is_err());

        let rec = LedgerRecord {
            cell: CellId::Custody,
            epoch: 7,
            seq: 0,
            prev: GENESIS_PREV,
            body: compute_cas_digest(b"codec_payload"),
            kind: RecordKind::HumanAct,
            deps: vec![(CellId::Case, 3)],
            recorded: test_time(1_700_000_000_000_555),
        };
        let rec_bytes = rec.to_canonical_bytes().expect("encode record");
        let rec_back = LedgerRecord::decode_canonical(&rec_bytes).expect("decode record");
        assert_eq!(rec_back, rec);
        assert_eq!(
            rec.digest().expect("digest"),
            record_bytes_digest(&rec_bytes)
        );

        let mut trailing = rec_bytes.clone();
        trailing.push(0x00);
        assert!(LedgerRecord::decode_canonical(&trailing).is_err());

        let key = CellMacKey::derive_for_test(b"codec-seed", WorldKind::Sim, CellId::Custody);
        assert_eq!(format!("{key:?}"), "CellMacKey([REDACTED])");
        let head = CommittedHead::new_authenticated(
            &key,
            WorldKind::Sim,
            CellId::Custody,
            7,
            0,
            rec.digest().expect("digest"),
        );
        assert!(head.verify_mac(&key, WorldKind::Sim));
        assert!(!head.verify_mac(&key, WorldKind::Real));
        let head_bytes = head.to_canonical_bytes();
        assert_eq!(
            CommittedHead::decode_canonical(&head_bytes).expect("decode head"),
            head
        );

        let anchor = Anchor(vec![(CellId::Custody, 0, head.digest)]);
        let a_ref = anchor.to_anchor_ref().expect("anchor_ref");
        assert_eq!(anchor.hwm(CellId::Custody), Some((0, head.digest)));
        assert_eq!(anchor.hwm(CellId::Case), None);
        assert_eq!(a_ref.as_digest().to_hex().len(), 64);

        // Trace JSONL rendering escapes special characters cleanly with zero PII.
        let ev = LedgerTraceEvent {
            event: "append_committed",
            world: WorldKind::Sim,
            cell: CellId::Custody,
            epoch: 7,
            seq: Some(0),
            digest: Some(head.digest),
            body: Some(rec.body),
            refusal_code: None,
            exit_code: None,
            detail: "quoted \"ok\"\nline".to_string(),
        };
        let line = ev.to_jsonl();
        assert!(!line.contains('\n'));
        assert!(line.contains("\"event\":\"append_committed\""));
        assert!(line.contains(&head.digest.to_hex()));
        assert!(line.contains("\\\"ok\\\"\\nline"));
    }

    #[test]
    fn fault_at_every_pre_head_durability_barrier_recovers_prior_committed_head() {
        let faults = [
            StoreFault::FailOn {
                op: StoreOp::PutCas,
                after_hits: 0,
            },
            StoreFault::FailOn {
                op: StoreOp::FsyncCas,
                after_hits: 0,
            },
            StoreFault::FailOn {
                op: StoreOp::AppendSegment,
                after_hits: 0,
            },
            StoreFault::FailOn {
                op: StoreOp::FsyncSegment,
                after_hits: 0,
            },
            StoreFault::FailOn {
                op: StoreOp::WriteHead,
                after_hits: 0,
            },
        ];

        for fault in faults {
            let mut store = InMemoryFaultStore::default();
            let mut sink = NoopTraceSink;
            let mut writer =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                    .expect("open");
            let c0 = writer
                .append(&mut store, custody_req(b"durable_seq_0"), &mut sink)
                .expect("seq 0");
            let len0 = store
                .raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1)
                .len();

            store.set_fault(Some(fault));
            let err = writer
                .append(&mut store, custody_req(b"interrupted_seq_1"), &mut sink)
                .expect_err("injected durability fault must fail append");
            assert!(matches!(err, LedgerRefusal::StoreIo { .. }));

            store.simulate_restart();
            let rec = recover_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("recovery after pre-head crash must succeed");
            assert_eq!(rec.recovered_head, Some(c0.head));
            assert_eq!(rec.record_count, 1);
            assert_eq!(
                store
                    .raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1)
                    .len(),
                len0
            );

            // Re-opening writer continues cleanly at seq 1.
            let mut writer2 =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                    .expect("reopen after recovery");
            assert_eq!(writer2.next_seq(), 1);
            let c1 = writer2
                .append(&mut store, custody_req(b"retried_seq_1"), &mut sink)
                .expect("retry seq 1");
            assert_eq!(c1.record.seq, 1);
            assert_eq!(c1.record.prev, c0.digest);
            writer2.close(&mut store).expect("close");
        }
    }

    #[test]
    fn quarantine_is_sticky_for_subsequent_writes_and_reads() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open");
        let _ = writer
            .append(&mut store, custody_req(b"sticky_q"), &mut sink)
            .expect("append");
        writer.close(&mut store).expect("close");

        assert!(store.flip_segment_byte(WorldKind::Sim, CellId::Custody, 1, 20, 0xFF));
        let corrupt_bytes = store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);

        let err1 = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect_err("first verify quarantines");
        assert_eq!(err1.code(), 235);

        let err2 = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect_err("open on quarantined cell must refuse 235");
        assert_eq!(err2.code(), 235);
        assert_eq!(err2.exit_code(), 8);

        let reader = LedgerReader::new(WorldKind::Sim).with_cell_epoch(CellId::Custody, 1);
        let err3 = reader
            .read_committed_records(&mut store, CellId::Custody, &mut sink)
            .expect_err("read on quarantined cell must refuse 235");
        assert_eq!(err3.code(), 235);
        assert_eq!(
            store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1),
            corrupt_bytes
        );
    }

    /// Deterministic SplitMix64 PRNG for zero-dependency property testing.
    struct SplitMix64(u64);

    impl SplitMix64 {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
    }

    #[test]
    fn proptest_random_appends_then_truncation_at_any_byte_offset_recovers_prefix_closed_chain() {
        let mut rng = SplitMix64(0xFDC0_B012_2026_1129);
        let mut sink = NoopTraceSink;

        for trial in 0..24u64 {
            let mut store = InMemoryFaultStore::new(&trial.to_le_bytes());
            let mut writer =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                    .expect("open writer");

            let count = ((rng.next_u64() % 10) + 2) as usize;
            // Record exact `(end_offset, head)` after each committed append.
            let mut checkpoints: Vec<(usize, CommittedHead)> = Vec::with_capacity(count);
            for i in 0..count {
                let body_len = ((rng.next_u64() % 64) + 8) as usize;
                let mut body = Vec::with_capacity(body_len);
                body.extend_from_slice(b"ev:");
                while body.len() < body_len {
                    let nib = (rng.next_u64() & 0x0F) as u8;
                    body.push(if nib < 10 {
                        b'0' + nib
                    } else {
                        b'a' + (nib - 10)
                    });
                }
                let committed = writer
                    .append(
                        &mut store,
                        AppendRequest {
                            world: WorldKind::Sim,
                            kind: if i > 0 && rng.next_u64().is_multiple_of(5) {
                                RecordKind::Supersede
                            } else {
                                RecordKind::ClaimCommit
                            },
                            body_bytes: body,
                            deps: if i > 0 && rng.next_u64().is_multiple_of(3) {
                                vec![(CellId::Custody, (i - 1) as u64)]
                            } else {
                                Vec::new()
                            },
                            recorded: test_time(1_700_000_000_000_000 + (i as i64) * 1_000),
                            metadata: MetadataContract::protected(
                                "custody_prop_test",
                                RetentionClass::StatutoryCustody,
                            ),
                            expected_seq: Some(i as u64),
                        },
                        &mut sink,
                    )
                    .expect("append succeeds");
                let seg_len = store
                    .raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1)
                    .len();
                checkpoints.push((seg_len, committed.head));
            }
            writer.close(&mut store).expect("close writer");

            let full_len = store
                .raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1)
                .len();

            // Sweep byte offsets across the entire segment:
            // - For every offset `cut` in `0..=full_len`, find the latest checkpoint whose
            //   committed bytes end at `<= cut`.
            //   1. If `CommittedHead` is at that checkpoint (crash during next append before
            //      head commit), recovery MUST succeed with exact prefix-closed chain and
            //      abandon strictly `cut - checkpoint_end` tail bytes.
            //   2. If `CommittedHead` is at the full final head while `cut < full_len`
            //      (truncation inside committed prefix), recovery MUST quarantine (235) and
            //      never silently drop committed records.
            let step = (full_len / 47).max(1);
            let mut offsets: Vec<usize> = (0..=full_len).step_by(step).collect();
            if *offsets.last().unwrap_or(&0) != full_len {
                offsets.push(full_len);
            }
            // Always include exact frame boundaries and +/-1 around every checkpoint.
            for &(end_off, _) in &checkpoints {
                if end_off > 0 {
                    offsets.push(end_off - 1);
                }
                offsets.push(end_off);
                if end_off < full_len {
                    offsets.push(end_off + 1);
                }
            }
            offsets.sort_unstable();
            offsets.dedup();

            for cut in offsets {
                // Case 1: Crash with CommittedHead lagging to the highest complete frame `<= cut`.
                let mut tail_crash = store.clone();
                tail_crash.simulate_restart();
                tail_crash.truncate_segment_raw(WorldKind::Sim, CellId::Custody, 1, cut);
                let matching_cp = checkpoints
                    .iter()
                    .rfind(|&&(end_off, _)| end_off <= cut)
                    .copied();
                match matching_cp {
                    Some((cp_end, cp_head)) => {
                        tail_crash.overwrite_committed_head_raw(WorldKind::Sim, cp_head);
                        let rec = recover_cell(
                            &mut tail_crash,
                            WorldKind::Sim,
                            CellId::Custody,
                            1,
                            &mut sink,
                        )
                        .unwrap_or_else(|e| {
                            panic!("trial={trial} cut={cut} cp_end={cp_end} failed recover: {e}")
                        });
                        assert_eq!(rec.recovered_head, Some(cp_head));
                        assert_eq!(rec.committed_end_offset, cp_end);
                        assert_eq!(rec.abandoned_tail_bytes, cut - cp_end);
                        let post = verify_cell(
                            &mut tail_crash,
                            WorldKind::Sim,
                            CellId::Custody,
                            1,
                            &mut sink,
                        )
                        .expect("post-recovery chain must verify clean");
                        assert_eq!(post.uncommitted_tail_bytes, 0);
                        assert_eq!(post.head, Some(cp_head));
                    }
                    None => {
                        // Cut before even frame 0 finished, with no CommittedHead yet.
                        let mut fresh = InMemoryFaultStore::new(&trial.to_le_bytes());
                        fresh.set_raw_segment_bytes(
                            WorldKind::Sim,
                            CellId::Custody,
                            1,
                            tail_crash.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1),
                        );
                        let rec =
                            recover_cell(&mut fresh, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                                .expect("uncommitted pre-genesis tail must recover to empty");
                        assert_eq!(rec.recovered_head, None);
                        assert_eq!(rec.abandoned_tail_bytes, cut);
                    }
                }

                // Case 2: Truncation strictly inside committed prefix MUST quarantine with 235.
                if cut < full_len {
                    let mut prefix_crash = store.clone();
                    prefix_crash.simulate_restart();
                    prefix_crash.truncate_segment_raw(WorldKind::Sim, CellId::Custody, 1, cut);
                    let kept = prefix_crash.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);
                    let err = recover_cell(
                        &mut prefix_crash,
                        WorldKind::Sim,
                        CellId::Custody,
                        1,
                        &mut sink,
                    )
                    .expect_err("truncation inside committed prefix must quarantine");
                    assert_eq!(err.code(), 235);
                    assert_eq!(err.exit_code(), 8);
                    assert!(
                        prefix_crash
                            .quarantine_info(WorldKind::Sim, CellId::Custody)
                            .is_some()
                    );
                    assert_eq!(
                        prefix_crash.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1),
                        kept
                    );
                }
            }
        }
    }

    #[test]
    fn segment_rotation_preserves_chain_continuity_and_recovers_mid_rotation_crash() {
        let mut store = InMemoryFaultStore::new(b"segment-rotation-v1");
        let mut sink = VecTraceSink::new();
        // Force rotation every ~180 bytes so 6 records span multiple segments.
        let mut writer = LedgerWriter::open_with_rotation_bytes(
            &mut store,
            WorldKind::Sim,
            CellId::Custody,
            1,
            180,
            &mut sink,
        )
        .expect("open rotated writer");

        let mut prev_digest = GENESIS_PREV;
        for seq in 0u64..6 {
            let committed = writer
                .append(
                    &mut store,
                    custody_req(format!("rotated_event_seq={seq}").as_bytes()),
                    &mut sink,
                )
                .expect("append rotated");
            assert_eq!(committed.record.seq, seq);
            assert_eq!(committed.record.prev, prev_digest);
            prev_digest = committed.digest;
        }
        assert!(
            writer.active_segment_index() >= 2,
            "expected at least 3 segments (0, 1, 2+), got {}",
            writer.active_segment_index()
        );
        let head_before_crash = writer.committed_head().expect("head");

        // Crash right after writing a rotated next segment (before CommittedHead advances).
        store.set_fault(Some(StoreFault::FailOn {
            op: StoreOp::WriteHead,
            after_hits: 0,
        }));
        let err = writer
            .append(
                &mut store,
                custody_req(b"uncommitted_post_rotation"),
                &mut sink,
            )
            .expect_err("crash on WriteHead during rotation");
        assert!(matches!(err, LedgerRefusal::StoreIo { .. }));

        store.simulate_restart();
        let rec = recover_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("recover after mid-rotation crash");
        assert_eq!(rec.recovered_head, Some(head_before_crash));
        assert_eq!(rec.record_count, 6);
        assert!(rec.abandoned_tail_bytes > 0);
        assert!(rec.segment_count >= 3);

        let verify = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("verify clean post-recovery");
        assert_eq!(verify.uncommitted_tail_bytes, 0);
        assert_eq!(verify.record_count, 6);
        assert_eq!(verify.head, Some(head_before_crash));

        // Flip a byte in rotated segment 1 -> must quarantine with 235!
        let mut bad_store = store.clone();
        assert!(bad_store.flip_segment_part_byte(
            WorldKind::Sim,
            CellId::Custody,
            1,
            1,
            SEGMENT_HEADER_LEN + 10,
            0x01
        ));
        let corrupt = verify_cell(
            &mut bad_store,
            WorldKind::Sim,
            CellId::Custody,
            1,
            &mut sink,
        )
        .expect_err("corrupted rotated segment 1 must refuse 235");
        assert_eq!(corrupt.code(), 235);
        assert_eq!(corrupt.exit_code(), 8);
        assert!(
            bad_store
                .quarantine_info(WorldKind::Sim, CellId::Custody)
                .is_some()
        );
    }

    #[test]
    fn epoch_handover_is_required_and_stale_fence_writer_is_refused_231() {
        let mut store = InMemoryFaultStore::new(b"epoch-handover-v1");
        let mut sink = VecTraceSink::new();

        let mut w1 = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("open epoch 1");
        let c0 = w1
            .append(&mut store, custody_req(b"epoch1_seq0"), &mut sink)
            .expect("append epoch 1 seq 0");

        // Attempting to open epoch 2 WITHOUT a recorded handover must refuse 231 (and not quarantine).
        let no_ho_err =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 2, &mut sink)
                .expect_err("epoch 2 without handover must fail");
        assert_eq!(no_ho_err.code(), 231);
        assert_eq!(no_ho_err.exit_code(), 6);
        assert!(
            store
                .quarantine_info(WorldKind::Sim, CellId::Custody)
                .is_none()
        );

        // Perform a valid MAC-authenticated handover 1 -> 2 (fencing stale epoch 1!).
        let ho = handover_cell_epoch(&mut store, WorldKind::Sim, CellId::Custody, 1, 2, &mut sink)
            .expect("handover 1 -> 2");
        assert_eq!(ho.from_epoch, 1);
        assert_eq!(ho.to_epoch, 2);
        assert_eq!(ho.handover_seq, Some(0));
        assert_eq!(ho.handover_digest, c0.digest);

        // Stale-fence competing writer `w1` (holding epoch 1) MUST be refused (231) and publish nothing!
        let stale_err = w1
            .append(&mut store, custody_req(b"stale_epoch1_write"), &mut sink)
            .expect_err("stale epoch 1 writer must be refused");
        assert_eq!(stale_err.code(), 231);
        assert_eq!(stale_err.exit_code(), 6);

        // Re-opening stale epoch 1 also refuses 231.
        let reopen_stale =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect_err("reopen stale epoch 1 must be refused");
        assert_eq!(reopen_stale.code(), 231);

        // Opening epoch 2 AFTER handover succeeds and chains `prev == c0.digest` across epochs!
        let mut w2 = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 2, &mut sink)
            .expect("open epoch 2 after handover");
        assert_eq!(w2.next_seq(), 1);
        let c1 = w2
            .append(&mut store, custody_req(b"epoch2_seq1"), &mut sink)
            .expect("append epoch 2 seq 1");
        assert_eq!(c1.record.epoch, 2);
        assert_eq!(c1.record.seq, 1);
        assert_eq!(c1.record.prev, c0.digest);
        w2.close(&mut store).expect("close w2");

        let report = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 2, &mut sink)
            .expect("verify across epoch 1 -> epoch 2 handover");
        assert_eq!(report.record_count, 2);
        assert_eq!(report.head, Some(c1.head));
        assert_eq!(report.segment_count, 2);
    }

    #[test]
    fn register_before_resolve_enforces_220_221_230_and_allows_valid_flow() {
        let mut store = InMemoryFaultStore::new(b"register-before-resolve-v1");
        let mut sink = VecTraceSink::new();
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
                .expect("open forecast writer");

        // 1. Planted negative: Resolution with NO prior Registration -> 220 UnregisteredForecast (exit 3)
        let early_res = ResolutionPayload {
            question_id: "tx.cremation_share.2026Q4".to_string(),
            forecast_id: None,
            availability_cutoff_lo_us: 5_000_000,
            outcome_digest: Digest32::blake3(b"outcome-q4"),
            resolution_anchor: Anchor(Vec::new()),
        };
        let err_220 = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Resolution,
                    body_bytes: early_res.to_canonical_bytes().expect("encode"),
                    deps: Vec::new(),
                    recorded: test_time(6_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                &mut sink,
            )
            .expect_err("resolution before registration must refuse 220");
        assert_eq!(err_220.code(), 220);
        assert_eq!(err_220.name(), "UnregisteredForecast");
        assert_eq!(err_220.exit_code(), 3);
        assert!(err_220.fix().contains("fdcare forecast register"));

        // 2. Register strictly before cutoff (t = 1_000_000 < cutoff 5_000_000) -> commits!
        let reg1 = RegistrationPayload {
            forecast_id: "fcst-tx-001".to_string(),
            question_id: "tx.cremation_share.2026Q4".to_string(),
            author_principal: "model:demand-v1".to_string(),
            registered_at_us: 1_000_000,
            availability_cutoff_lo_us: 5_000_000,
            prediction_digest: Digest32::blake3(b"pred-0.62"),
            amends_forecast_id: None,
        };
        let c_reg = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Registration,
                    body_bytes: reg1.to_canonical_bytes().expect("encode reg1"),
                    deps: Vec::new(),
                    recorded: test_time(1_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(0),
                },
                &mut sink,
            )
            .expect("commit registration");

        // 3. Planted negative: Supersede / amend a registered forecast -> 230 ForecastAmendmentForbidden (exit 6)
        let err_230_sup = writer
            .append_supersede(
                &mut store,
                0,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Supersede,
                    body_bytes: b"attempt_to_edit_forecast".to_vec(),
                    deps: Vec::new(),
                    recorded: test_time(1_500_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                &mut sink,
            )
            .expect_err("superseding Registration must refuse 230");
        assert_eq!(err_230_sup.code(), 230);
        assert_eq!(err_230_sup.name(), "ForecastAmendmentForbidden");
        assert_eq!(err_230_sup.exit_code(), 6);
        assert!(err_230_sup.fix().contains("register a separate record"));

        // Duplicate forecast_id or explicit amends_forecast_id -> also 230!
        let mut amend_reg = reg1.clone();
        amend_reg.forecast_id = "fcst-tx-001-edit".to_string();
        amend_reg.amends_forecast_id = Some("fcst-tx-001".to_string());
        let err_230_amend = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Registration,
                    body_bytes: amend_reg.to_canonical_bytes().expect("encode"),
                    deps: Vec::new(),
                    recorded: test_time(1_600_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                &mut sink,
            )
            .expect_err("amending forecast must refuse 230");
        assert_eq!(err_230_amend.code(), 230);

        // Separate record on the SAME question succeeds cleanly!
        let reg1_v2 = RegistrationPayload {
            forecast_id: "fcst-tx-002".to_string(),
            question_id: "tx.cremation_share.2026Q4".to_string(),
            author_principal: "model:demand-v2".to_string(),
            registered_at_us: 2_000_000,
            availability_cutoff_lo_us: 5_000_000,
            prediction_digest: Digest32::blake3(b"pred-0.63"),
            amends_forecast_id: None,
        };
        let _c_reg2 = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Registration,
                    body_bytes: reg1_v2.to_canonical_bytes().expect("encode reg2"),
                    deps: Vec::new(),
                    recorded: test_time(2_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(1),
                },
                &mut sink,
            )
            .expect("separate registration on same question succeeds");

        // 4. Planted negative: Registration AFTER availability cutoff -> 221 RegisteredAfterAvailability (exit 3)
        let late_reg = RegistrationPayload {
            forecast_id: "fcst-late-001".to_string(),
            question_id: "tx.burials.2026Q4".to_string(),
            author_principal: "model:late".to_string(),
            registered_at_us: 7_000_000,
            availability_cutoff_lo_us: 5_000_000,
            prediction_digest: Digest32::blake3(b"pred-late"),
            amends_forecast_id: None,
        };
        let c_late = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Registration,
                    body_bytes: late_reg.to_canonical_bytes().expect("encode late"),
                    deps: Vec::new(),
                    recorded: test_time(7_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(2),
                },
                &mut sink,
            )
            .expect("late registration record itself appends");
        let late_res = ResolutionPayload {
            question_id: "tx.burials.2026Q4".to_string(),
            forecast_id: Some("fcst-late-001".to_string()),
            availability_cutoff_lo_us: 5_000_000,
            outcome_digest: Digest32::blake3(b"outcome-burials"),
            resolution_anchor: Anchor(vec![(CellId::Forecast, c_late.record.seq, c_late.digest)]),
        };
        let err_221 = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Resolution,
                    body_bytes: late_res.to_canonical_bytes().expect("encode late res"),
                    deps: vec![(CellId::Forecast, c_late.record.seq)],
                    recorded: test_time(8_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                &mut sink,
            )
            .expect_err("resolution of post-cutoff registration must refuse 221");
        assert_eq!(err_221.code(), 221);
        assert_eq!(err_221.name(), "RegisteredAfterAvailability");
        assert_eq!(err_221.exit_code(), 3);
        assert!(err_221.fix().contains("register before the next release"));

        // 5. Valid Resolution citing pre-cutoff Registration anchor -> commits!
        let valid_res = ResolutionPayload {
            question_id: "tx.cremation_share.2026Q4".to_string(),
            forecast_id: Some("fcst-tx-001".to_string()),
            availability_cutoff_lo_us: 5_000_000,
            outcome_digest: Digest32::blake3(b"outcome-cremation-0.625"),
            resolution_anchor: Anchor(vec![(CellId::Forecast, c_reg.record.seq, c_reg.digest)]),
        };
        let c_res = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::Resolution,
                    body_bytes: valid_res.to_canonical_bytes().expect("encode valid res"),
                    deps: vec![(CellId::Forecast, c_reg.record.seq)],
                    recorded: test_time(9_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(3),
                },
                &mut sink,
            )
            .expect("valid pre-cutoff resolution must commit");
        assert_eq!(c_res.record.kind, RecordKind::Resolution);
        writer.close(&mut store).expect("close");
    }

    #[test]
    fn restore_below_high_water_witness_refuses_action_verbs_233_until_reconciled() {
        use fdcare_core::acts::HumanId;
        use fdcare_core::ids::RoleId;

        let mut store = InMemoryFaultStore::new(b"hww-quarantine-v1");
        let mut sink = VecTraceSink::new();
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Effect, 1, &mut sink)
                .expect("open effect");
        let _c0 = writer
            .append(&mut store, custody_req(b"effect_0"), &mut sink)
            .expect("seq 0");
        writer.close(&mut store).expect("close");

        // Take backup at seq 0 before advancing to seq 1.
        let backup_at_0 = store.clone();

        let mut writer2 =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Effect, 1, &mut sink)
                .expect("reopen");
        let c1 = writer2
            .append(&mut store, custody_req(b"effect_1_witnessed"), &mut sink)
            .expect("seq 1");
        writer2.close(&mut store).expect("close");

        let witness = HighWaterWitness {
            cell: CellId::Effect,
            kind: WitnessedState::EffectDedup,
            seq: c1.record.seq,
            digest: c1.digest,
            receipt: Digest32::blake3(b"witness-receipt-effect-1"),
        };
        // Round-trip canonical codec check
        assert_eq!(
            HighWaterWitness::decode_canonical(&witness.to_canonical_bytes()).expect("decode hww"),
            witness
        );
        store
            .put_high_water_witness(WorldKind::Sim, witness)
            .expect("persist witness outside restorable store");

        // Restore older backup (head seq 0 < witness seq 1) while keeping external witness log!
        store.restore_from_backup_keeping_witnesses(&backup_at_0);

        // Recovery quarantine MUST be active.
        let q = check_recovery_quarantine(&store, WorldKind::Sim)
            .expect("check")
            .expect("recovery quarantine active");
        assert_eq!(q.unmet_witnesses.len(), 1);

        // Reads MUST still work under recovery quarantine (ADR-LEDGER-08).
        let reader = LedgerReader::new(WorldKind::Sim).with_cell_epoch(CellId::Effect, 1);
        let recs = reader
            .read_committed_records(&mut store, CellId::Effect, &mut sink)
            .expect("reads must work under recovery quarantine");
        assert_eq!(recs.len(), 1);

        // Every action verb / write / sequencer submit MUST refuse 233 StaleAnchor (exit 6)!
        let guard_err = guard_action_authority(&store, WorldKind::Sim, CellId::Effect, &mut sink)
            .expect_err("action verb must refuse 233");
        assert_eq!(guard_err.code(), 233);
        assert_eq!(guard_err.exit_code(), 6);
        assert!(guard_err.fix().contains("fdcare ledger head"));

        let mut w_quar =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Effect, 1, &mut sink)
                .expect("open writer");
        let write_err = w_quar
            .append(&mut store, custody_req(b"blocked_action"), &mut sink)
            .expect_err("write under recovery quarantine must refuse 233");
        assert_eq!(write_err.code(), 233);
        assert_eq!(write_err.exit_code(), 6);
        w_quar.close(&mut store).expect("close");

        // Performed `RestoreReconciled` act by an enrolled human lifts recovery quarantine!
        let rec = RestoreReconciliation::from_performed_restore_act(
            HumanRoleKey {
                human: HumanId::mint(7001),
                role: RoleId::mint("ops-director").expect("role"),
                tenant: TenantId::mint("tenant-tx-01").expect("tenant"),
            },
            Digest32::blake3(b"performed-restore-reconciled-act"),
            vec![witness],
        )
        .expect("reconciliation");
        reconcile_restore(&mut store, WorldKind::Sim, rec, &mut sink).expect("reconcile");
        assert!(
            check_recovery_quarantine(&store, WorldKind::Sim)
                .expect("check post-reconcile")
                .is_none()
        );

        let mut w_ok = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Effect, 1, &mut sink)
            .expect("reopen");
        let after = w_ok
            .append(
                &mut store,
                custody_req(b"effect_after_reconcile"),
                &mut sink,
            )
            .expect("action succeeds after RestoreReconciled");
        assert_eq!(after.record.seq, 1);
        w_ok.close(&mut store).expect("close");
    }

    #[test]
    fn operation_journal_sequencer_republishes_exactly_once_after_crash_and_enforces_serializability()
     {
        let mut store = InMemoryFaultStore::new(b"opj-sequencer-v1");
        let mut sink = VecTraceSink::new();
        let tenant = TenantId::mint("tenant-tx-01").expect("tenant");
        let mut seq = CommitSequencer::new(WorldKind::Sim, tenant, 1)
            .with_cell_epoch(CellId::Reservation, 1)
            .with_cell_epoch(CellId::Trust, 1);

        // 1. Canonical deadlock-free budget lease acquired BEFORE tenant sequencer submission.
        let mut budget_seq = BudgetSequencer::new();
        budget_seq.set_limit("acct-ops", 100);
        let lease_70 = budget_seq
            .acquire_lease("acct-ops", 70)
            .expect("lease 70 <= 100");
        assert!(
            budget_seq.acquire_lease("acct-ops", 70).is_err(),
            "second 70-unit lease on 100 must refuse"
        );

        // Snapshot read-version vector for both Reservation and Trust (both empty at genesis).
        let read_vec = seq
            .snapshot_read_vector(&mut store, &[CellId::Reservation, CellId::Trust], &mut sink)
            .expect("snapshot read vec");

        // 2. Crash right after CELL-OPJ commits and after ONLY 1 of 2 cells publishes!
        let req = SequencedOperationRequest {
            op: OperationId::from_label("op-resv-and-debit-70"),
            reads: read_vec.clone(),
            scopes: vec![InvariantScopeId::new("budget:acct-ops").expect("scope")],
            writes: vec![
                PlannedCellWrite {
                    cell: CellId::Reservation,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: b"reserve:units=70".to_vec(),
                    extra_deps: Vec::new(),
                    recorded: test_time(1_700_000_000_000_000),
                    metadata: MetadataContract::non_personal(),
                },
                PlannedCellWrite {
                    cell: CellId::Trust,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: b"debit:units=70".to_vec(),
                    extra_deps: Vec::new(),
                    recorded: test_time(1_700_000_000_000_000),
                    metadata: MetadataContract::non_personal(),
                },
            ],
            lease: Some(lease_70),
            recorded: test_time(1_700_000_000_000_000),
        };
        let crash_err = seq
            .submit_with_crash_after_publishes(&mut store, req, |_, _| Ok(()), Some(1), &mut sink)
            .expect_err("simulated crash after 1/2 cell publishes");
        assert!(matches!(crash_err, LedgerRefusal::StoreIo { .. }));

        // Restart & recover -> Reservation already published (skip!), Trust republished ONCE!
        store.simulate_restart();
        let rec = seq
            .recover_and_republish(&mut store, &mut sink)
            .expect("recover_and_republish");
        assert_eq!(rec.committed_entries, 1);
        assert_eq!(rec.already_published_writes, 1);
        assert_eq!(rec.republished_writes, 1);

        // Calling recover_and_republish a second time is strictly idempotent (0 duplicates!).
        let rec2 = seq
            .recover_and_republish(&mut store, &mut sink)
            .expect("idempotent second recover");
        assert_eq!(rec2.already_published_writes, 2);
        assert_eq!(rec2.republished_writes, 0);

        let reader = LedgerReader::new(WorldKind::Sim);
        assert_eq!(
            reader
                .read_committed_records(&mut store, CellId::Reservation, &mut sink)
                .expect("read resv")
                .len(),
            1
        );
        assert_eq!(
            reader
                .read_committed_records(&mut store, CellId::Trust, &mut sink)
                .expect("read trust")
                .len(),
            1
        );

        // 3. Stale read-version vector (`read_vec` from before commit) MUST refuse 231 StaleBasis!
        let stale_req = SequencedOperationRequest {
            op: OperationId::from_label("op-stale-second-70"),
            reads: read_vec,
            scopes: vec![InvariantScopeId::new("budget:acct-ops").expect("scope")],
            writes: vec![PlannedCellWrite {
                cell: CellId::Reservation,
                kind: RecordKind::ClaimCommit,
                body_bytes: b"reserve:units=70:second".to_vec(),
                extra_deps: Vec::new(),
                recorded: test_time(1_700_000_000_001_000),
                metadata: MetadataContract::non_personal(),
            }],
            lease: None,
            recorded: test_time(1_700_000_000_001_000),
        };
        let stale_err = seq
            .submit(&mut store, stale_req, |_, _| Ok(()), &mut sink)
            .expect_err("stale read-version vector must refuse 231");
        assert_eq!(stale_err.code(), 231);
        assert_eq!(stale_err.exit_code(), 6);
    }

    #[test]
    fn proptest_philox_random_interleavings_two_cells_spanning_invariant_serializable_only() {
        use fdcare_core::lift::philox::philox4x32_10;

        let mut sink = NoopTraceSink;
        let tenant = TenantId::mint("tenant-prop-01").expect("tenant");

        // Test 128 deterministic Philox4x32-10 interleavings of two operations whose writes
        // land in DIFFERENT cells (CELL-RESV and CELL-TRUST) with spanning invariant:
        // `sum(CELL-RESV units) + sum(CELL-TRUST units) <= 100`.
        for seed in 0u32..128 {
            let mut store = InMemoryFaultStore::new(&seed.to_le_bytes());
            let mut seq = CommitSequencer::new(WorldKind::Sim, tenant.clone(), 1)
                .with_cell_epoch(CellId::Reservation, 1)
                .with_cell_epoch(CellId::Trust, 1);

            let blk = philox4x32_10([seed, 0x5241_4345, 0, 0], [0xFDC0_0031, seed]);
            let a_cost: i64 = 55 + i64::from(blk[0] % 35); // 55..=89
            let b_cost: i64 = 55 + i64::from(blk[1] % 35); // 55..=89 (a_cost + b_cost > 100 always!)
            let a_first = (blk[2] & 1) == 0;
            let retry_loser = (blk[3] & 1) == 0;

            // Both operations read the SAME initial cut (0 spent in both cells).
            let shared_cut = seq
                .snapshot_read_vector(&mut store, &[CellId::Reservation, CellId::Trust], &mut sink)
                .expect("shared cut");

            let sum_spent = |s: &InMemoryFaultStore, w: WorldKind| -> i64 {
                let mut total = 0i64;
                for cell in [CellId::Reservation, CellId::Trust] {
                    let mut tmp = s.clone();
                    let reader = LedgerReader::new(w).with_cell_epoch(cell, 1);
                    if let Ok(recs) =
                        reader.read_committed_records(&mut tmp, cell, &mut NoopTraceSink)
                    {
                        for rec in recs {
                            if let Ok(body) = crate::cas::read_cas_verified(s, w, cell, rec.body)
                                && let Ok(text) = std::str::from_utf8(&body)
                                && let Some(v) = text.strip_prefix("spend:")
                                && let Ok(n) = v.parse::<i64>()
                            {
                                total += n;
                            }
                        }
                    }
                }
                total
            };

            let make_op =
                |label: &str, cell: CellId, cost: i64, reads: Vec<(CellId, u64, Digest32)>| {
                    SequencedOperationRequest {
                        op: OperationId::from_label(label),
                        reads,
                        scopes: vec![InvariantScopeId::new("budget:spanning-100").expect("scope")],
                        writes: vec![PlannedCellWrite {
                            cell,
                            kind: RecordKind::ClaimCommit,
                            body_bytes: format!("spend:{cost}").into_bytes(),
                            extra_deps: Vec::new(),
                            recorded: test_time(1_700_000_000_000_000 + i64::from(seed)),
                            metadata: MetadataContract::non_personal(),
                        }],
                        lease: None,
                        recorded: test_time(1_700_000_000_000_000 + i64::from(seed)),
                    }
                };

            let (first_cell, first_cost, second_cell, second_cost) = if a_first {
                (CellId::Reservation, a_cost, CellId::Trust, b_cost)
            } else {
                (CellId::Trust, b_cost, CellId::Reservation, a_cost)
            };

            let r1 = seq.submit(
                &mut store,
                make_op("op-first", first_cell, first_cost, shared_cut.clone()),
                |s, w| {
                    if sum_spent(s, w) + first_cost <= 100 {
                        Ok(())
                    } else {
                        Err(191)
                    }
                },
                &mut sink,
            );
            assert!(r1.is_ok(), "first op seed={seed} must commit");

            // Second op using stale shared cut MUST refuse 231 StaleBasis!
            let r2 = seq.submit(
                &mut store,
                make_op("op-second-stale", second_cell, second_cost, shared_cut),
                |s, w| {
                    if sum_spent(s, w) + second_cost <= 100 {
                        Ok(())
                    } else {
                        Err(191)
                    }
                },
                &mut sink,
            );
            let err2 = r2.expect_err("second op at stale cut must refuse 231");
            assert_eq!(err2.code(), 231);

            // Even if second op retries at fresh anchor, spanning invariant MUST refuse it!
            if retry_loser {
                let fresh_cut = seq
                    .snapshot_read_vector(
                        &mut store,
                        &[CellId::Reservation, CellId::Trust],
                        &mut sink,
                    )
                    .expect("fresh cut");
                let r2_retry = seq.submit(
                    &mut store,
                    make_op("op-second-retry", second_cell, second_cost, fresh_cut),
                    |s, w| {
                        if sum_spent(s, w) + second_cost <= 100 {
                            Ok(())
                        } else {
                            Err(191)
                        }
                    },
                    &mut sink,
                );
                assert!(
                    r2_retry.is_err(),
                    "retried second op exceeding spanning limit 100 must refuse"
                );
            }

            let final_spent = sum_spent(&store, WorldKind::Sim);
            assert!(
                final_spent <= 100 && final_spent == first_cost,
                "seed={seed}: spanning invariant violated! spent={final_spent}, expected={first_cost}"
            );
        }
    }
}
