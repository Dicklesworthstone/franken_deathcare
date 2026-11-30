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

use std::collections::BTreeMap;
use std::fmt;

use fdcare_core::ids::{AnchorEntry, AnchorRef, Digest32, WorldKind};
use fdcare_core::lift::hash::Blake3;

use crate::cas::{
    MAX_CAS_OBJECT_BYTES, MetadataContract, MetadataLabelFailure, compute_cas_digest,
    scan_for_direct_identifiers, validate_metadata_contract, verify_cas_bytes,
};

/// Magic bytes for `FMT-LEDGER-1` segment headers (plan §12.4).
pub const SEGMENT_MAGIC: [u8; 4] = *b"FDLG";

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
// Refusals (catalogue codes 215, 216, 232, 235, 244 + operational guards)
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
    /// Catalogue numeric refusal code (`215`, `216`, `231`, `232`, `235`, `244`, `248`, `618`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::DigestMismatch { .. }
            | Self::UnsupportedSegmentVersion { .. }
            | Self::StoreIo { .. } => 235,
            Self::DanglingReference { .. } => 232,
            Self::CrossWorldMerge { .. } => 244,
            Self::PiiInRegister { .. } => 215,
            Self::MetadataUnlabelled { .. } => 216,
            Self::WriterConflict { .. } | Self::SequenceViolation { .. } => 231,
            Self::OversizeFrame { .. } | Self::InvalidInput { .. } => 248,
            Self::SealedCellForbidden { .. } => 618,
        }
    }

    /// Canonical refusal name matching plan §11.4 / §12.5 / App. I.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::DigestMismatch { .. } => "DigestMismatch",
            Self::DanglingReference { .. } => "DanglingReference",
            Self::CrossWorldMerge { .. } => "CrossWorldMerge",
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
            | Self::UnsupportedSegmentVersion { .. }
            | Self::SealedCellForbidden { .. }
            | Self::StoreIo { .. } => 8,
            Self::DanglingReference { .. }
            | Self::WriterConflict { .. }
            | Self::SequenceViolation { .. } => 6,
            Self::CrossWorldMerge { .. }
            | Self::OversizeFrame { .. }
            | Self::InvalidInput { .. } => 3,
            Self::PiiInRegister { .. } | Self::MetadataUnlabelled { .. } => 7,
        }
    }

    /// Actionable catalogue fix text (never empty, never contains personal data).
    #[must_use]
    pub fn fix(&self) -> String {
        match self {
            Self::DigestMismatch { cell, .. } => {
                format!("never repaired in place; fdcare ledger verify --cell {}", cell.cli_slug())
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
        let deps_len =
            usize::try_from(deps_len_u32).map_err(|_| LedgerRefusal::InvalidInput {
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
                detail: format!("TimeEvidence.source length {src_len} outside 1..={MAX_TIME_SOURCE_LEN}"),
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
        let needed_after_len = len_usize
            .checked_add(4)
            .ok_or(FrameDecodeError::Oversize {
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
        let expected =
            Self::compute_mac(key, world, self.cell, self.epoch, self.seq, self.digest);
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
    segments: BTreeMap<(WorldKind, CellId, u64), Vec<u8>>,
    heads: BTreeMap<(WorldKind, CellId), CommittedHead>,
    mac_keys: BTreeMap<(WorldKind, CellId), CellMacKey>,
    leases: BTreeMap<(WorldKind, CellId, u64), u64>,
    quarantines: BTreeMap<(WorldKind, CellId), QuarantineInfo>,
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
            quarantines: BTreeMap::new(),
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

    /// Inspect raw segment bytes without triggering verification or modification.
    #[must_use]
    pub fn raw_segment_bytes(&self, world: WorldKind, cell: CellId, epoch: u64) -> Vec<u8> {
        self.segments
            .get(&(world, cell, epoch))
            .cloned()
            .unwrap_or_default()
    }

    /// Replace raw segment bytes directly (for planting format/version/tail/corruption fixtures).
    pub fn set_raw_segment_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        bytes: Vec<u8>,
    ) {
        self.segments.insert((world, cell, epoch), bytes);
    }

    /// Flip one bit at `byte_offset` in a segment (planted corruption test helper).
    pub fn flip_segment_byte(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        byte_offset: usize,
        xor_mask: u8,
    ) -> bool {
        if let Some(seg) = self.segments.get_mut(&(world, cell, epoch))
            && byte_offset < seg.len()
        {
            seg[byte_offset] ^= xor_mask;
            return true;
        }
        false
    }

    /// Append arbitrary raw tail bytes directly (for torn-tail recovery tests).
    pub fn append_raw_tail(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        tail: &[u8],
    ) {
        self.segments
            .entry((world, cell, epoch))
            .or_default()
            .extend_from_slice(tail);
    }

    /// Truncate raw segment bytes directly (simulating storage truncation/crash).
    pub fn truncate_segment_raw(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        new_len: usize,
    ) {
        if let Some(seg) = self.segments.get_mut(&(world, cell, epoch))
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

    /// Clear active leases (simulating process restart after crash).
    pub fn simulate_restart(&mut self) {
        self.leases.clear();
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
        Ok(self
            .cas
            .get(&(world, digest))
            .is_some_and(|e| e.durable))
    }

    fn append_segment_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        if let Some(StoreFault::PartialSegmentWrite { max_bytes }) = self.fault {
            self.fault = None;
            self.op_log.push(StoreOp::AppendSegment);
            let take = max_bytes.min(bytes.len());
            self.segments
                .entry((world, cell, epoch))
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
            .entry((world, cell, epoch))
            .or_default()
            .extend_from_slice(bytes);
        Ok(())
    }

    fn fsync_segment(
        &mut self,
        _world: WorldKind,
        _cell: CellId,
        _epoch: u64,
    ) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::FsyncSegment)?;
        self.op_log.push(StoreOp::FsyncSegment);
        Ok(())
    }

    fn read_segment_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        Ok(self
            .segments
            .get(&(world, cell, epoch))
            .cloned()
            .unwrap_or_default())
    }

    fn truncate_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        self.check_fault(StoreOp::TruncateSegment)?;
        self.op_log.push(StoreOp::TruncateSegment);
        if let Some(seg) = self.segments.get_mut(&(world, cell, epoch))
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
        self.leases
            .get(&(lease.world, lease.cell, lease.epoch))
            .copied()
            == Some(lease.token)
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
// Verification & Recovery (INV-LEDGER-6: quarantine prefix, abandon only tail)
// ============================================================================

/// Read-only verification summary returned by [`verify_cell`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VerifyReport {
    pub head: Option<CommittedHead>,
    pub record_count: u64,
    pub committed_end_offset: usize,
    pub uncommitted_tail_bytes: usize,
    pub segment_version: Option<u16>,
}

/// Recovery summary returned by [`recover_cell`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecoveryReport {
    pub recovered_head: Option<CommittedHead>,
    pub record_count: u64,
    pub committed_end_offset: usize,
    pub abandoned_tail_bytes: usize,
    pub segment_version: Option<u16>,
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

/// Internal prefix verifier that returns both the verified report and decoded committed records.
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
    let segment = store.read_segment_bytes(world, cell, epoch)?;

    let Some(head) = head_opt else {
        // No durable CommittedHead exists yet; any bytes present in the segment are
        // uncommitted tail (offset 0 is the committed boundary).
        let report = VerifyReport {
            head: None,
            record_count: 0,
            committed_end_offset: 0,
            uncommitted_tail_bytes: segment.len(),
            segment_version: None,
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
            detail: format!(
                "empty committed prefix; uncommitted_tail_bytes={}",
                segment.len()
            ),
        });
        return Ok((report, Vec::new()));
    };

    // 1. Independently verify CommittedHead MAC under the per-cell key kept outside every segment.
    let Some(mac_key) = store.cell_mac_key(world, cell) else {
        return Err(quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            segment.len(),
            "missing per-cell MAC key for CommittedHead verification".to_string(),
            sink,
        ));
    };
    if !head.verify_mac(&mac_key, world) {
        return Err(quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            segment.len(),
            "CommittedHead MAC verification failed (forged or corrupted head)".to_string(),
            sink,
        ));
    }
    if head.cell != cell || head.epoch != epoch {
        return Err(quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            segment.len(),
            format!(
                "CommittedHead cell/epoch mismatch: head=({}, {}) expected=({cell}, {epoch})",
                head.cell, head.epoch
            ),
            sink,
        ));
    }

    // 2. Verify SegmentHeader (N and N-1 accepted; N+1 or < N-1 refused without false repair).
    let (header, mut rest) = match SegmentHeader::decode_canonical(&segment) {
        Ok(parsed) => parsed,
        Err(err @ LedgerRefusal::UnsupportedSegmentVersion { .. }) => {
            sink.emit(LedgerTraceEvent {
                event: "verify_refused",
                world,
                cell,
                epoch,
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
                Some(head.seq),
                segment.len(),
                format!("corrupt SegmentHeader inside committed prefix: {other}"),
                sink,
            ));
        }
    };
    if header.cell != cell || header.epoch != epoch {
        return Err(quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            segment.len(),
            format!(
                "SegmentHeader cell/epoch mismatch: header=({}, {}) expected=({cell}, {epoch})",
                header.cell, header.epoch
            ),
            sink,
        ));
    }

    // 3. Walk every committed frame 0..=head.seq and verify length, CRC-32C, record decode,
    //    contiguous seq, prev hash chain, and CAS body digest.
    let mut expected_prev = GENESIS_PREV;
    let mut committed_end_offset = SEGMENT_HEADER_LEN;
    let mut records = Vec::new();

    for expected_seq in 0..=head.seq {
        let (frame, consumed, next_rest) = match Frame::decode_next(rest) {
            Ok(parsed) => parsed,
            Err(frame_err) => {
                return Err(quarantine_and_err(
                    store,
                    coord,
                    Some(expected_seq),
                    segment.len(),
                    format!("frame failure inside committed prefix at seq {expected_seq}: {frame_err}"),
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
                    format!("record decode failure inside committed prefix at seq {expected_seq}: {err}"),
                    sink,
                ));
            }
        };

        if record.cell != cell || record.epoch != epoch || record.seq != expected_seq {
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

        // Verify referenced CAS body exists and hashes byte-exact to `record.body`.
        let cas_bytes = match store.read_cas_object(world, record.body)? {
            Some(bytes) => bytes,
            None => {
                return Err(quarantine_and_err(
                    store,
                    coord,
                    Some(expected_seq),
                    segment.len(),
                    format!("missing CAS body {} at seq {expected_seq}", record.body),
                    sink,
                ));
            }
        };
        if let Err(actual_body) = verify_cas_bytes(record.body, &cas_bytes) {
            return Err(quarantine_and_err(
                store,
                coord,
                Some(expected_seq),
                segment.len(),
                format!(
                    "CAS body digest mismatch at seq {expected_seq}: expected {} actual {actual_body}",
                    record.body
                ),
                sink,
            ));
        }

        let rec_digest = record_bytes_digest(&frame.record);
        expected_prev = rec_digest;
        committed_end_offset += consumed;
        rest = next_rest;
        records.push((record, rec_digest));
    }

    // 4. Final chain tip must equal the authenticated CommittedHead digest.
    if expected_prev != head.digest {
        return Err(quarantine_and_err(
            store,
            coord,
            Some(head.seq),
            segment.len(),
            format!(
                "CommittedHead digest mismatch at seq {}: expected {} computed {expected_prev}",
                head.seq, head.digest
            ),
            sink,
        ));
    }

    let uncommitted_tail_bytes = segment.len().saturating_sub(committed_end_offset);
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
            "verified {record_count} record(s), header v{}, tail={uncommitted_tail_bytes}B",
            header.version
        ),
    });

    Ok((
        VerifyReport {
            head: Some(head),
            record_count,
            committed_end_offset,
            uncommitted_tail_bytes,
            segment_version: Some(header.version),
        },
        records,
    ))
}

/// Verify a cell's committed prefix without modifying or repairing any bytes in place.
///
/// Any length, CRC-32C, hash-chain, CAS body, or `CommittedHead` MAC mismatch inside the
/// committed prefix quarantines the cell (`235 DigestMismatch`, exit `8`) while keeping
/// raw bytes intact for diagnosis.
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
/// Only bytes strictly beyond the independently verified [`CommittedHead`] may be
/// abandoned as an incomplete tail. Any corruption or truncation inside the committed
/// prefix quarantines the cell (`235 DigestMismatch`, exit `8`) and preserves all bytes
/// untouched.
pub fn recover_cell<S: Store>(
    store: &mut S,
    world: WorldKind,
    cell: CellId,
    epoch: u64,
    sink: &mut dyn TraceSink,
) -> Result<RecoveryReport, LedgerRefusal> {
    let report = verify_cell(store, world, cell, epoch, sink)?;
    if report.uncommitted_tail_bytes > 0 {
        store.truncate_segment(world, cell, epoch, report.committed_end_offset)?;
        store.fsync_segment(world, cell, epoch)?;
        store.fsync_dir(world, cell)?;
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
                "abandoned {} uncommitted tail byte(s) beyond offset {}",
                report.uncommitted_tail_bytes, report.committed_end_offset
            ),
        });
    }
    Ok(RecoveryReport {
        recovered_head: report.head,
        record_count: report.record_count,
        committed_end_offset: report.committed_end_offset,
        abandoned_tail_bytes: report.uncommitted_tail_bytes,
        segment_version: report.segment_version,
    })
}

// ============================================================================
// Single-Writer LedgerWriter (INV-LEDGER-1, INV-LEDGER-4, INV-LEDGER-5, INV-LEDGER-6)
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
    head: Option<CommittedHead>,
}

impl LedgerWriter {
    /// Open an exclusive writer for `(world, cell, epoch)`.
    ///
    /// Acquires the writer lease (refusing a competing second writer), then recovers any
    /// uncommitted tail strictly beyond the independently verified `CommittedHead`.
    pub fn open<S: Store>(
        store: &mut S,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, LedgerRefusal> {
        if let Some(q) = store.quarantine_info(world, cell) {
            return Err(LedgerRefusal::DigestMismatch {
                cell,
                detail: format!("cannot open writer on quarantined cell: {}", q.detail),
                quarantined: true,
            });
        }
        let lease = store.acquire_writer_lease(world, cell, epoch)?;
        let recovery = match recover_cell(store, world, cell, epoch, sink) {
            Ok(rec) => rec,
            Err(err) => {
                let _ = store.release_writer_lease(lease);
                return Err(err);
            }
        };

        let (next_seq, last_digest, header_written) = match recovery.recovered_head {
            Some(head) => (head.seq.saturating_add(1), head.digest, true),
            None => (0, GENESIS_PREV, false),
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
            detail: format!("next_seq={next_seq}"),
        });

        Ok(Self {
            world,
            cell,
            epoch,
            lease,
            next_seq,
            last_digest,
            header_written,
            head: recovery.recovered_head,
        })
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

    /// Append one record enforcing all ledger invariants and strict durability publish order:
    /// 1. CAS object durable (`put_cas_object` + `fsync_cas`)
    /// 2. Segment header (if first record) + frame bytes durable (`append_segment_bytes` + `fsync_segment`)
    /// 3. Authenticated `CommittedHead` durable (`write_committed_head` + `fsync_head`)
    /// 4. Directory entries fsynced (`fsync_dir`)
    pub fn append<S: Store>(
        &mut self,
        store: &mut S,
        req: AppendRequest,
        sink: &mut dyn TraceSink,
    ) -> Result<CommittedRecord, LedgerRefusal> {
        // 1. Writer lease and quarantine checks.
        if !store.is_writer_lease_active(self.lease) {
            return Err(LedgerRefusal::WriterConflict {
                cell: self.cell,
                epoch: self.epoch,
                detail: "writer lease is no longer active (fenced)".to_string(),
            });
        }
        if let Some(q) = store.quarantine_info(self.world, self.cell) {
            return Err(LedgerRefusal::DigestMismatch {
                cell: self.cell,
                detail: format!("cannot append to quarantined cell: {}", q.detail),
                quarantined: true,
            });
        }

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

        // 5. Protected pseudonymous metadata guard (ADR-LEDGER-06 / INV-ID-4, refusal 216).
        if let Err(reason) = validate_metadata_contract(&req.metadata, &req.body_bytes) {
            let err = LedgerRefusal::MetadataUnlabelled {
                cell: self.cell,
                reason,
            };
            self.emit_refusal(sink, Some(self.next_seq), &err);
            return Err(err);
        }

        // 6. CAS body size bound.
        if req.body_bytes.len() > MAX_CAS_OBJECT_BYTES {
            let len = u32::try_from(req.body_bytes.len()).unwrap_or(u32::MAX);
            let err = LedgerRefusal::OversizeFrame {
                len,
                max: MAX_FRAME_RECORD_LEN,
            };
            self.emit_refusal(sink, Some(self.next_seq), &err);
            return Err(err);
        }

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

        // 8. Build canonical LedgerRecord, Frame, and authenticated CommittedHead before I/O.
        let body_digest = compute_cas_digest(&req.body_bytes);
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

        // 9. Strict durability publish order (plan §12.4):
        //    (a) CAS object durable
        store.put_cas_object(self.world, body_digest, &req.body_bytes)?;
        store.fsync_cas(self.world, body_digest)?;

        //    (b) Segment header (if first append in epoch) + frame bytes durable
        let mut segment_chunk = Vec::with_capacity(
            frame_wire.len() + if self.header_written { 0 } else { SEGMENT_HEADER_LEN },
        );
        if !self.header_written {
            SegmentHeader::new(self.cell, self.epoch).encode_canonical(&mut segment_chunk);
        }
        segment_chunk.extend_from_slice(&frame_wire);
        store.append_segment_bytes(self.world, self.cell, self.epoch, &segment_chunk)?;
        store.fsync_segment(self.world, self.cell, self.epoch)?;

        //    (c) Authenticated CommittedHead durable
        store.write_committed_head(self.world, new_head)?;
        store.fsync_head(self.world, self.cell)?;

        //    (d) Directory entries fsynced
        store.fsync_dir(self.world, self.cell)?;

        // 10. Advance in-memory writer state only after all durability barriers succeed.
        self.header_written = true;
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
            detail: format!("kind={:?} deps={}", record.kind, record.deps.len()),
        });

        Ok(CommittedRecord {
            record,
            digest: record_digest,
            head: new_head,
        })
    }

    /// Append a [`RecordKind::Supersede`] record referencing an earlier committed `superseded_seq`.
    ///
    /// Historic records are never modified or removed (`INV-LEDGER-1`).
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
// Dependency-Closed LedgerReader (INV-LEDGER-6, refusal 232 DanglingReference)
// ============================================================================

/// Read-only view enforcing committed-only, dependency-closed reads at [`Anchor`]s.
#[derive(Clone, Debug)]
pub struct LedgerReader {
    world: WorldKind,
    cell_epochs: BTreeMap<CellId, u64>,
}

impl LedgerReader {
    /// Create a reader scoped to one [`WorldKind`] lane.
    #[must_use]
    pub fn new(world: WorldKind) -> Self {
        Self {
            world,
            cell_epochs: BTreeMap::new(),
        }
    }

    /// Register the active epoch to inspect for `cell` (defaults to epoch `0` if unset).
    pub fn with_cell_epoch(mut self, cell: CellId, epoch: u64) -> Self {
        self.cell_epochs.insert(cell, epoch);
        self
    }

    fn epoch_of(&self, cell: CellId) -> u64 {
        self.cell_epochs.get(&cell).copied().unwrap_or(0)
    }

    /// Snapshot current verified committed heads for `cells` into a canonical [`Anchor`].
    pub fn snapshot_anchor<S: Store>(
        &self,
        store: &mut S,
        cells: &[CellId],
        sink: &mut dyn TraceSink,
    ) -> Result<Anchor, LedgerRefusal> {
        let mut entries = Vec::with_capacity(cells.len());
        for &cell in cells {
            let report = verify_cell(store, self.world, cell, self.epoch_of(cell), sink)?;
            if let Some(head) = report.head {
                entries.push((cell, head.seq, head.digest));
            }
        }
        Ok(Anchor(entries))
    }

    /// Read all verified committed records for `cell` (never exposes uncommitted tail bytes).
    pub fn read_committed_records<S: Store>(
        &self,
        store: &mut S,
        cell: CellId,
        sink: &mut dyn TraceSink,
    ) -> Result<Vec<LedgerRecord>, LedgerRefusal> {
        let (_, records) = verify_committed_prefix_internal(
            store,
            self.world,
            cell,
            self.epoch_of(cell),
            sink,
        )?;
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

        let (_, all_records) = verify_committed_prefix_internal(
            store,
            self.world,
            cell,
            self.epoch_of(cell),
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
                    let (_, dep_records) = verify_committed_prefix_internal(
                        store,
                        self.world,
                        dep_cell,
                        self.epoch_of(dep_cell),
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
                            detail: "dependency cell has not committed up to anchor high-water mark"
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
            epoch: self.epoch_of(cell),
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
        assert_eq!(CellId::parse("CELL-CUST").expect("custody"), CellId::Custody);
        assert_eq!(CellId::parse("custody").expect("slug"), CellId::Custody);
        let err = CellId::parse("CELL-GYM").expect_err("CELL-GYM must be refused");
        assert!(matches!(err, LedgerRefusal::SealedCellForbidden { .. }));
        assert_eq!(err.exit_code(), 8);
        assert!(err.fix().contains("INV-LEDGER-3"));

        let wire_err =
            CellId::from_tag(SEALED_GYM_CELL_TAG).expect_err("sealed gym tag must fail");
        assert!(matches!(wire_err, LedgerRefusal::SealedCellForbidden { .. }));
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
        assert!(store.quarantine_info(WorldKind::Sim, CellId::Custody).is_none());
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
            assert_eq!(s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1), before);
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
            assert_eq!(s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1), before);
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
            assert_eq!(s.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1), before);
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
        assert!(store.quarantine_info(WorldKind::Sim, CellId::Custody).is_some());
    }

    #[test]
    fn second_writer_on_same_cell_epoch_is_refused() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;
        let writer1 =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("first writer succeeds");
        let err = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect_err("second writer on same cell/epoch must be refused");
        assert!(matches!(err, LedgerRefusal::WriterConflict { .. }));
        assert_eq!(err.exit_code(), 6);

        writer1.close(&mut store).expect("close first writer");
        let writer2 =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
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
    fn dependency_closed_reader_refuses_232_on_missing_or_stale_dep() {
        let mut store = InMemoryFaultStore::default();
        let mut sink = NoopTraceSink;

        // Commit seq 0 in CELL-CASE, then seq 0 in CELL-CUST depending on (CELL-CASE, 0).
        let mut case_w =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Case, 1, &mut sink)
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
        assert_eq!(rec.digest().expect("digest"), record_bytes_digest(&rec_bytes));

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
                    body.push(if nib < 10 { b'0' + nib } else { b'a' + (nib - 10) });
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
                        let rec = recover_cell(
                            &mut fresh,
                            WorldKind::Sim,
                            CellId::Custody,
                            1,
                            &mut sink,
                        )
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
}
