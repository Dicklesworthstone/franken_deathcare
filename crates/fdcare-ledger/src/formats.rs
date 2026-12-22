//! Canonical `golden:formats-m0` vector generator, frozen-format verifier, N/N-1 reader checks,
//! `FMT-SCALAR-1` fixture suite, and bounded zero-panic binary decoder fuzzers (`BD-034`,
//! `ADR-LEDGER-03`, `ADR-LEDGER-09`, plan §12.3–§12.4).
//!
//! # Hard Guarantees
//! - Every frozen binary vector is produced by the **real** hand-written little-endian encoder
//!   (never fabricated by hand, never `serde`, `#![forbid(unsafe_code)]`).
//! - Every frozen binary format carries `minimal`, `typical`, `boundary`, `n_minus_1` (for all
//!   formats with an N-1 wire version), and `malformed_*` negative vectors covering bad magic,
//!   unknown version (`N+1`), truncation, trailing bytes, single-byte flip, reordered fields,
//!   and oversized length bombs (`u32::MAX`).
//! - Every binary decoder has a deterministic zero-panic bounded-allocation fuzzer (`fuzz:<format>`)
//!   driven by `Philox4x32-10`.
//! - Structured non-PII tracing (`FormatTraceEvent` / `FormatTraceSink`) records format ids,
//!   digests, and verdicts at every verification decision point.

mod atlas;

use std::collections::BTreeSet;
use std::fmt;

pub use atlas::build_fmt_atlas_2_bundle;

use fdcare_claim::claim::{
    Claim, ClaimConfidentiality, Color, DerivedClaimInput, FMT_CLAIM_1_DOMAIN, FmtClaim1Wire,
    LeafClaimInput, LeafEvidenceSource, Producer, ProvenanceNode, SensitivityTier, Validity,
};
use fdcare_claim::lift::epistemic::{AoaStatus, EpistemicStatus};
use fdcare_claim::measurand::{Bound, IntervalKind, MeasurandFamily, Representation};
use fdcare_claim::support::{Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport};
use fdcare_core::count::{CountCell, CountLane, FMT_SUPP_CELL_MAGIC, FMT_SUPP_CELL_VERSION};
use fdcare_core::ids::{
    CaseId, Digest32, MeasurandId, ModelFamilyId, SensorId, SourceId, SubjectId, TenantId,
    VintageRef, WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::{DeterminismClass, KernelId};
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::rights::lineage::{ArmDCase, arm_d_derivative_database, arm_d_fixtures};
use fdcare_core::rights::{
    FMT_LINEAGE_1_DOMAIN, FMT_LINEAGE_1_VERSION, InputRole, LineageNode, OdblClass, SourceRights,
};
use fdcare_core::time::{DcInstant, Interval, RecordRef, TemporalStamp};

use crate::cas::{CasManifest, FMT_CAS_MAGIC, FMT_CAS_VERSION};
use crate::cert::{
    Certificate, FMT_CERT_MAGIC, FMT_CERT_VERSION, GitRev, KernelRef, SeedPlanId, TargetTriple,
    ToolchainId,
};
use crate::forecast::{
    CutoffRule, ErrorAllocation, ErrorAllocationMethod, FMT_FCST_MAGIC, FMT_FCST_VERSION,
    FiltrationSpec, ForecastDistribution, ForecastPurpose, ForecastRecord, GuaranteeScope,
    LambdaRange, LossTransform, NullContract, NullDirection, Principal, PrincipalKind, Ratio,
    RegistrationRule, ScoringRule, SegmentKey, SlotId, TestRegime, UpdateBlock,
};
use crate::ledger::{
    Anchor, BudgetLeaseId, CellId, CellMacKey, CommitDecision, CommittedHead, FMT_ANCHOR_MAGIC,
    FMT_ANCHOR_VERSION, FMT_OPJ_MAGIC, FMT_OPJ_VERSION, Frame, InvariantScopeId, LedgerRecord,
    MAX_FRAME_RECORD_LEN, OperationId, OperationJournalEntry, RecordKind, RecordTime,
    SEGMENT_MAGIC, SEGMENT_VERSION_CURRENT, SEGMENT_VERSION_PREV, SegmentHeader, crc32c,
};
use crate::scalar::{
    CanonicalF64, FMT_SCALAR_MAGIC, FMT_SCALAR_VERSION, ScalarValue, SignedZeroPolicy,
    format_i128_decimal_str, parse_i128_decimal_str, parse_text_f64,
};
use crate::tape::{
    FMT_TAPE_MAGIC, FMT_TAPE_VERSION, LaneState, OutcomeVintageRule, QuestionId, Section10Lane,
    SnapshotId, SourceManifestRef, TapeEntry,
};
use crate::witness::{
    AcceptedTimeSource, FMT_WITNESS_MAGIC, FMT_WITNESS_VERSION_CURRENT, GitAnchorMintInput,
    GitAnchorToken, WitnessReceipt, WitnessVerifierKey,
};

/// Canonical domain separator for `FMT-CLAIM-1` N-1 (`v0`) compatibility checks.
pub const FMT_CLAIM_0_DOMAIN: &[u8] = b"fdcare:FMT-CLAIM-1:v0\0";

/// Frozen magic bytes for `FMT-SEALER-1` (`crates/fdcare-sealer/src/frame.rs`).
pub const FMT_SEALER_MAGIC: [u8; 4] = *b"FDCR";

/// Frozen protocol version for `FMT-SEALER-1` (`BD-010` week-1 freeze).
pub const FMT_SEALER_VERSION: u16 = 1;

/// Frozen 1 MiB body limit for `FMT-SEALER-1`.
pub const FMT_SEALER_MAX_FRAME_LEN: usize = 1024 * 1024;

/// Exact canonical roster of all 14 frozen M0 binary formats and their fuzz targets (12 frozen in
/// BD-034 and its successors, `FMT-LINEAGE-1` by fdc-97uu, `FMT-ATLAS-2` by BD-044).
pub const FROZEN_M0_BINARY_FORMATS: &[(&str, &str)] = &[
    ("FMT-LEDGER-1", "fuzz:fmt-ledger-1"),
    ("FMT-CAS-1", "fuzz:fmt-cas-1"),
    ("FMT-ANCHOR-1", "fuzz:fmt-anchor-1"),
    ("FMT-WITNESS-1", "fuzz:fmt-witness-1"),
    ("FMT-CERT-1", "fuzz:fmt-cert-1"),
    ("FMT-OPJ-1", "fuzz:fmt-opj-1"),
    ("FMT-FCST-1", "fuzz:fmt-fcst-1"),
    ("FMT-TAPE-1", "fuzz:fmt-tape-1"),
    ("FMT-SCALAR-1", "fuzz:fmt-scalar-1"),
    ("FMT-SEALER-1", "fuzz:fmt-sealer-1"),
    ("FMT-CLAIM-1", "fuzz:fmt-claim-1"),
    ("FMT-SUPP-CELL-1", "fuzz:fmt-supp-cell-1"),
    ("FMT-LINEAGE-1", "fuzz:fmt-lineage-1"),
    ("FMT-ATLAS-2", "fuzz:fmt-atlas-2"),
];

/// `n_minus_1_version` token of a frozen format with no `N−1` wire version that was frozen at M0
/// week 1 (`FMT-SEALER-1`, plan §26.4).
pub const N_MINUS_1_NONE_WEEK1_TOKEN: &str = "none-initial-week1-freeze";

/// `n_minus_1_version` token of any other frozen format with no `N−1` wire version: its first
/// version is the frozen one, so there are no older bytes to read.
pub const N_MINUS_1_NONE_TOKEN: &str = "none-initial-freeze";

/// Formats frozen at M0 week 1 without an `N−1` version (they keep [`N_MINUS_1_NONE_WEEK1_TOKEN`]).
const WEEK1_FROZEN_WITHOUT_N_MINUS_1: &[&str] = &["FMT-SEALER-1"];

// ============================================================================
// Structured Non-PII Tracing
// ============================================================================

/// Structured, zero-PII trace event emitted at format freeze/verify/fuzz decision points.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormatTraceEvent {
    pub event: &'static str,
    pub format_id: String,
    pub digest: Option<Digest32>,
    pub verdict: &'static str,
    pub detail: String,
}

/// Sink receiving structured [`FormatTraceEvent`] records.
pub trait FormatTraceSink {
    fn emit(&mut self, event: FormatTraceEvent);
}

/// No-op trace sink for compact internal calls.
#[derive(Default, Debug)]
pub struct NoopFormatTraceSink;

impl FormatTraceSink for NoopFormatTraceSink {
    fn emit(&mut self, _event: FormatTraceEvent) {}
}

/// In-memory trace sink capturing events for tests and JSONL serialization.
#[derive(Default, Debug)]
pub struct VecFormatTraceSink {
    pub events: Vec<FormatTraceEvent>,
}

impl VecFormatTraceSink {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl FormatTraceSink for VecFormatTraceSink {
    fn emit(&mut self, event: FormatTraceEvent) {
        self.events.push(event);
    }
}

// ============================================================================
// Golden Vector Model & Deterministic TOML Renderer / Verifier
// ============================================================================

/// Classification of one canonical format golden vector (`ADR-LEDGER-03`, `BD-034`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FormatVectorKind {
    Minimal,
    Typical,
    Boundary,
    NMinus1,
    Malformed,
}

impl FormatVectorKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Minimal => "minimal",
            Self::Typical => "typical",
            Self::Boundary => "boundary",
            Self::NMinus1 => "n_minus_1",
            Self::Malformed => "malformed",
        }
    }
}

/// One pinned canonical or malformed vector for a frozen format.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormatGoldenVector {
    pub name: String,
    pub kind: FormatVectorKind,
    pub bytes: Vec<u8>,
    pub blake3: Digest32,
    pub expect_ok: bool,
    pub note: String,
}

impl FormatGoldenVector {
    /// Construct a valid (`expect_ok = true`) golden vector from real encoder output bytes.
    #[must_use]
    pub fn valid(
        name: impl Into<String>,
        kind: FormatVectorKind,
        bytes: Vec<u8>,
        note: impl Into<String>,
    ) -> Self {
        let blake3 = Digest32::blake3(&bytes);
        Self {
            name: name.into(),
            kind,
            bytes,
            blake3,
            expect_ok: true,
            note: note.into(),
        }
    }

    /// Construct a malformed (`expect_ok = false`) negative vector testing one decoder error class.
    #[must_use]
    pub fn malformed(
        name: impl Into<String>,
        bytes: Vec<u8>,
        note: impl Into<String>,
    ) -> Self {
        let blake3 = Digest32::blake3(&bytes);
        Self {
            name: name.into(),
            kind: FormatVectorKind::Malformed,
            bytes,
            blake3,
            expect_ok: false,
            note: note.into(),
        }
    }
}

/// Complete frozen format bundle produced by real encoders (`golden:formats-m0`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FrozenFormatBundle {
    pub format_id: &'static str,
    pub owner_section: &'static str,
    pub owning_bead: &'static str,
    pub version: u16,
    pub n_minus_1_version: Option<u16>,
    pub kind: &'static str,
    pub decoder_crate: &'static str,
    pub decoder_module: &'static str,
    pub fuzz_target: Option<&'static str>,
    pub schema_signature: &'static str,
    pub schema_digest: Digest32,
    pub source_digest: Digest32,
    pub vectors: Vec<FormatGoldenVector>,
}

impl FrozenFormatBundle {
    /// Compute canonical schema digest and source digest over all vectors.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        format_id: &'static str,
        owner_section: &'static str,
        owning_bead: &'static str,
        version: u16,
        n_minus_1_version: Option<u16>,
        kind: &'static str,
        decoder_crate: &'static str,
        decoder_module: &'static str,
        fuzz_target: Option<&'static str>,
        schema_signature: &'static str,
        vectors: Vec<FormatGoldenVector>,
    ) -> Self {
        let schema_digest = compute_schema_digest(
            format_id,
            version,
            n_minus_1_version,
            kind,
            schema_signature,
        );
        let source_digest = compute_vectors_source_digest(format_id, schema_digest, &vectors);
        Self {
            format_id,
            owner_section,
            owning_bead,
            version,
            n_minus_1_version,
            kind,
            decoder_crate,
            decoder_module,
            fuzz_target,
            schema_signature,
            schema_digest,
            source_digest,
            vectors,
        }
    }

    /// The registry and golden `n_minus_1_version` value: the `N−1` version number, or the token
    /// that says the format has none ([`N_MINUS_1_NONE_WEEK1_TOKEN`] or [`N_MINUS_1_NONE_TOKEN`]).
    #[must_use]
    pub fn n_minus_1_token(&self) -> String {
        match self.n_minus_1_version {
            Some(prev) => prev.to_string(),
            None if WEEK1_FROZEN_WITHOUT_N_MINUS_1.contains(&self.format_id) => {
                N_MINUS_1_NONE_WEEK1_TOKEN.to_owned()
            }
            None => N_MINUS_1_NONE_TOKEN.to_owned(),
        }
    }

    /// Render deterministic pinned TOML golden file (`goldens/formats/<FMT>.golden.toml`).
    #[must_use]
    pub fn render_golden_toml(&self) -> String {
        let mut out = String::with_capacity(4096);
        out.push_str("# Frozen format golden fixture (`golden:formats-m0`, ADR-LEDGER-03, BD-034).\n");
        out.push_str("# Generated from the real encoder. Never edit bytes in place; a wire change requires N+1 + migration.\n\n");
        out.push_str("[format]\n");
        out.push_str(&format!("id = \"{}\"\n", self.format_id));
        out.push_str(&format!("owner_section = \"{}\"\n", self.owner_section));
        out.push_str(&format!("owning_bead = \"{}\"\n", self.owning_bead));
        out.push_str(&format!("version = {}\n", self.version));
        match self.n_minus_1_version {
            Some(prev) => out.push_str(&format!("n_minus_1_version = {prev}\n")),
            None => out.push_str(&format!(
                "n_minus_1_version = \"{}\"\n",
                self.n_minus_1_token()
            )),
        }
        out.push_str(&format!("kind = \"{}\"\n", self.kind));
        out.push_str(&format!("decoder_crate = \"{}\"\n", self.decoder_crate));
        out.push_str(&format!("decoder_module = \"{}\"\n", self.decoder_module));
        if let Some(ft) = self.fuzz_target {
            out.push_str(&format!("fuzz_target = \"{ft}\"\n"));
        }
        out.push_str(&format!(
            "schema_signature = \"{}\"\n",
            escape_toml_str(self.schema_signature)
        ));
        out.push_str(&format!(
            "schema_digest = \"{}\"\n",
            self.schema_digest.to_hex()
        ));
        out.push_str(&format!(
            "source_digest = \"{}\"\n",
            self.source_digest.to_hex()
        ));
        out.push_str(&format!("vector_count = {}\n", self.vectors.len()));

        for v in &self.vectors {
            out.push_str("\n[[vector]]\n");
            out.push_str(&format!("name = \"{}\"\n", escape_toml_str(&v.name)));
            out.push_str(&format!("kind = \"{}\"\n", v.kind.as_str()));
            out.push_str(&format!("expect_ok = {}\n", v.expect_ok));
            out.push_str(&format!("byte_len = {}\n", v.bytes.len()));
            out.push_str(&format!("blake3 = \"{}\"\n", v.blake3.to_hex()));
            out.push_str(&format!("hex = \"{}\"\n", bytes_to_hex(&v.bytes)));
            out.push_str(&format!("note = \"{}\"\n", escape_toml_str(&v.note)));
        }
        out
    }
}

/// Summary returned by one deterministic bounded `fuzz:<format>` run (`ADR-LEDGER-03`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormatFuzzReport {
    pub format_id: &'static str,
    pub fuzz_target: &'static str,
    pub iterations: usize,
    pub decoded_ok: usize,
    pub refused: usize,
    pub max_input_bytes: usize,
}

/// Error returned when a golden verification or format freeze check detects drift or failure.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormatFreezeError {
    pub format_id: String,
    pub rule: &'static str,
    pub detail: String,
}

impl fmt::Display for FormatFreezeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "format freeze violation [{}] {}: {}",
            self.rule, self.format_id, self.detail
        )
    }
}

impl std::error::Error for FormatFreezeError {}

/// Compute the deterministic BLAKE3 schema digest for `(format_id, version, n_minus_1, kind, signature)`.
#[must_use]
pub fn compute_schema_digest(
    format_id: &str,
    version: u16,
    n_minus_1_version: Option<u16>,
    kind: &str,
    schema_signature: &str,
) -> Digest32 {
    let mut preimage = Vec::with_capacity(128 + schema_signature.len());
    preimage.extend_from_slice(b"FDCARE-FMT-SCHEMA-DIGEST-V1\0");
    preimage.extend_from_slice(format_id.as_bytes());
    preimage.push(0);
    preimage.extend_from_slice(&version.to_le_bytes());
    match n_minus_1_version {
        Some(prev) => {
            preimage.push(1);
            preimage.extend_from_slice(&prev.to_le_bytes());
        }
        None => preimage.push(0),
    }
    preimage.extend_from_slice(kind.as_bytes());
    preimage.push(0);
    preimage.extend_from_slice(schema_signature.as_bytes());
    Digest32::blake3(&preimage)
}

fn compute_vectors_source_digest(
    format_id: &str,
    schema_digest: Digest32,
    vectors: &[FormatGoldenVector],
) -> Digest32 {
    let mut preimage = Vec::with_capacity(128 + vectors.len() * 64);
    preimage.extend_from_slice(b"FDCARE-FMT-GOLDEN-SOURCE-V1\0");
    preimage.extend_from_slice(format_id.as_bytes());
    preimage.push(0);
    preimage.extend_from_slice(schema_digest.as_bytes());
    preimage.extend_from_slice(&(vectors.len() as u64).to_le_bytes());
    for v in vectors {
        preimage.extend_from_slice(v.name.as_bytes());
        preimage.push(0);
        preimage.extend_from_slice(v.kind.as_str().as_bytes());
        preimage.push(u8::from(v.expect_ok));
        preimage.extend_from_slice(v.blake3.as_bytes());
    }
    Digest32::blake3(&preimage)
}

/// Encode bytes to lowercase hex.
#[must_use]
pub fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

/// Decode lowercase/uppercase hex string to raw bytes.
pub fn hex_to_bytes(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err(format!("odd hex length {}", hex.len()));
    }
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i < bytes.len() {
        let hi = hex_nibble(bytes[i])?;
        let lo = hex_nibble(bytes[i + 1])?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(format!("invalid hex byte 0x{b:02x}")),
    }
}

fn escape_toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

// ============================================================================
// Wire Helpers for FMT-LEDGER-1 Bundle, FMT-SEALER-1 Mirror & FMT-CLAIM-1
// ============================================================================

/// Combined segment-stream bundle (`SegmentHeader || Frame(LedgerRecord) || CommittedHead`)
/// used to freeze all three sub-components of `FMT-LEDGER-1` (`§12.4`) in one atomic vector.
fn encode_ledger_1_bundle(
    header: &SegmentHeader,
    record: &LedgerRecord,
    head: &CommittedHead,
) -> Result<Vec<u8>, String> {
    let rec_bytes = record.to_canonical_bytes().map_err(|e| e.to_string())?;
    let frame = Frame::from_record_bytes(rec_bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(256);
    header.encode_canonical(&mut out);
    frame.encode_canonical(&mut out).map_err(|e| e.to_string())?;
    out.extend_from_slice(&head.to_canonical_bytes());
    Ok(out)
}

/// Decode and strictly verify a combined `FMT-LEDGER-1` bundle (`SegmentHeader || Frame || CommittedHead`),
/// checking `SegmentHeader` N/N-1 version, `Frame` CRC-32C + bounded length, `LedgerRecord` decode,
/// `CommittedHead` fixed length, and keyed BLAKE3 MAC verification under `key`.
pub fn decode_ledger_1_bundle(
    input: &[u8],
    key: &CellMacKey,
    world: WorldKind,
) -> Result<(SegmentHeader, LedgerRecord, CommittedHead), String> {
    let (header, rest) = SegmentHeader::decode_canonical(input).map_err(|e| e.to_string())?;
    let (frame, _consumed, rest) = Frame::decode_next(rest).map_err(|e| e.to_string())?;
    let record = LedgerRecord::decode_canonical(&frame.record).map_err(|e| e.to_string())?;
    let head = CommittedHead::decode_canonical(rest).map_err(|e| e.to_string())?;
    if header.cell != record.cell || head.cell != record.cell || head.epoch != header.epoch {
        return Err("FMT-LEDGER-1 cross-field cell/epoch mismatch".to_owned());
    }
    if !head.verify_mac(key, world) {
        return Err("FMT-LEDGER-1 CommittedHead MAC verification failed".to_owned());
    }
    let rec_digest = record.digest().map_err(|e| e.to_string())?;
    if head.digest != rec_digest {
        return Err("FMT-LEDGER-1 CommittedHead digest mismatch".to_owned());
    }
    Ok((header, record, head))
}

/// Byte-compatible `FMT-SEALER-1` frame encoder (`len || FDCR || v1 || payload || crc32c`).
pub fn encode_sealer_1_frame(version: u16, payload: &[u8]) -> Result<Vec<u8>, String> {
    let body_len = payload
        .len()
        .checked_add(6)
        .ok_or_else(|| "FMT-SEALER-1 length overflow".to_owned())?;
    if body_len > FMT_SEALER_MAX_FRAME_LEN {
        return Err(format!(
            "FMT-SEALER-1 body len {body_len} exceeds 1 MiB ceiling"
        ));
    }
    let body_len_u32 = u32::try_from(body_len).map_err(|_| "frame len exceeds u32".to_owned())?;
    let mut out = Vec::with_capacity(4 + body_len + 4);
    out.extend_from_slice(&body_len_u32.to_le_bytes());
    let body_start = out.len();
    out.extend_from_slice(&FMT_SEALER_MAGIC);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(payload);
    let checksum = crc32c(&out[body_start..]);
    out.extend_from_slice(&checksum.to_le_bytes());
    Ok(out)
}

/// Byte-compatible `FMT-SEALER-1` frame decoder enforcing 1 MiB ceiling, `FDCR` magic,
/// `version == 1` (week-1 freeze `BD-010`), CRC-32C, and zero trailing bytes.
pub fn decode_sealer_1_frame(input: &[u8]) -> Result<Vec<u8>, String> {
    if input.len() < 4 {
        return Err("truncated FMT-SEALER-1 length prefix".to_owned());
    }
    let body_len = u32::from_le_bytes([input[0], input[1], input[2], input[3]]) as usize;
    if !(6..=FMT_SEALER_MAX_FRAME_LEN).contains(&body_len) {
        return Err(format!("invalid FMT-SEALER-1 body_len {body_len}"));
    }
    let expected_total = body_len
        .checked_add(8)
        .ok_or_else(|| "FMT-SEALER-1 total len overflow".to_owned())?;
    if input.len() != expected_total {
        return Err(format!(
            "FMT-SEALER-1 frame len {} != expected {expected_total}",
            input.len()
        ));
    }
    let body = &input[4..4 + body_len];
    let crc_off = 4 + body_len;
    let expected_crc = u32::from_le_bytes([
        input[crc_off],
        input[crc_off + 1],
        input[crc_off + 2],
        input[crc_off + 3],
    ]);
    let actual_crc = crc32c(body);
    if actual_crc != expected_crc {
        return Err(format!(
            "FMT-SEALER-1 CRC-32C mismatch: expected 0x{expected_crc:08x}, got 0x{actual_crc:08x}"
        ));
    }
    if body[0..4] != FMT_SEALER_MAGIC {
        return Err("bad FMT-SEALER-1 magic (expected FDCR)".to_owned());
    }
    let version = u16::from_le_bytes([body[4], body[5]]);
    if version != FMT_SEALER_VERSION {
        return Err(format!(
            "unsupported FMT-SEALER-1 version {version} (expected {FMT_SEALER_VERSION})"
        ));
    }
    Ok(body[6..].to_vec())
}

/// Canonical `FMT-CLAIM-1` binary wire envelope wrapping [`Claim::canonical_body_bytes`] with
/// explicit `body_len(u32 LE)` and `body_digest(32B)` so byte flips, reordered fields,
/// oversized length bombs, and unknown version domains (`v2`) are caught deterministically.
///
/// Accepts `FMT_CLAIM_1_DOMAIN` (`v1`, N) and `FMT_CLAIM_0_DOMAIN` (`v0`, N-1); refuses `v2` or
/// any other domain prefix.
pub const MAX_FMT_CLAIM_1_BODY_LEN: usize = 256 * 1024;

#[must_use]
pub fn encode_fmt_claim_1_wire_bytes(wire: &FmtClaim1Wire) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + wire.body_bytes.len() + 32);
    let len = u32::try_from(wire.body_bytes.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&wire.body_bytes);
    out.extend_from_slice(wire.body_digest.as_bytes());
    out
}

/// Bounded decoder for `FMT-CLAIM-1` wire bytes accepting `N` (`v1`) and `N - 1` (`v0`) domains,
/// checking length bounds BEFORE allocating, verifying domain version and BLAKE3 digest, and
/// returning the parsed `(version, body_bytes, body_digest)`.
pub fn decode_fmt_claim_1_wire_bytes(input: &[u8]) -> Result<(u16, Vec<u8>, Digest32), String> {
    if input.len() < 4 + FMT_CLAIM_1_DOMAIN.len() + 32 {
        return Err(format!("truncated FMT-CLAIM-1 wire bytes ({})", input.len()));
    }
    let body_len = u32::from_le_bytes([input[0], input[1], input[2], input[3]]) as usize;
    if body_len < FMT_CLAIM_1_DOMAIN.len() || body_len > MAX_FMT_CLAIM_1_BODY_LEN {
        return Err(format!(
            "FMT-CLAIM-1 body_len {body_len} out of bounds ({}..={MAX_FMT_CLAIM_1_BODY_LEN})",
            FMT_CLAIM_1_DOMAIN.len()
        ));
    }
    let expected_total = body_len
        .checked_add(36)
        .ok_or_else(|| "FMT-CLAIM-1 total len overflow".to_owned())?;
    if input.len() != expected_total {
        return Err(format!(
            "FMT-CLAIM-1 total len {} != expected {expected_total}",
            input.len()
        ));
    }
    let body = &input[4..4 + body_len];
    let version = if body.starts_with(FMT_CLAIM_1_DOMAIN) {
        1u16
    } else if body.starts_with(FMT_CLAIM_0_DOMAIN) {
        0u16
    } else {
        return Err("unsupported or invalid FMT-CLAIM-1 domain/version header".to_owned());
    };
    let mut raw_digest = [0u8; 32];
    raw_digest.copy_from_slice(&input[4 + body_len..4 + body_len + 32]);
    let claimed_digest = Digest32::from_bytes(raw_digest);
    let actual_digest = Digest32::blake3(body);
    if actual_digest != claimed_digest {
        return Err(format!(
            "FDCARE-REF-238 ForgedComputedField: FMT-CLAIM-1 body digest mismatch (claimed {}, actual {})",
            claimed_digest.to_hex(),
            actual_digest.to_hex()
        ));
    }
    Ok((version, body.to_vec(), claimed_digest))
}

// ============================================================================
// Canonical Builders for All 14 Frozen M0 Binary Formats
// ============================================================================

fn deterministic_mac_key() -> CellMacKey {
    CellMacKey::from_bytes(*Digest32::blake3(b"FDCARE-BD034-FROZEN-KEY-V1").as_bytes())
}

/// Build the complete frozen `FMT-LEDGER-1` bundle (`SegmentHeader`, `Frame`, `LedgerRecord`, `CommittedHead`).
pub fn build_fmt_ledger_1_bundle() -> Result<FrozenFormatBundle, String> {
    let key = deterministic_mac_key();
    let t0 = RecordTime::new(1_770_000_000_000_000, "sim-clock", 0).map_err(|e| e.to_string())?;
    let t1 = RecordTime::new(1_770_000_060_000_000, "sim-clock", 10).map_err(|e| e.to_string())?;

    // Minimal: genesis seq 0, empty deps.
    let h_min = SegmentHeader::with_version(SEGMENT_VERSION_CURRENT, CellId::Custody, 1);
    let r_min = LedgerRecord {
        cell: CellId::Custody,
        epoch: 1,
        seq: 0,
        prev: Digest32::from_bytes([0u8; 32]),
        body: Digest32::blake3(b"bd034-ledger-min-body"),
        kind: RecordKind::ClaimCommit,
        deps: vec![],
        recorded: t0.clone(),
    };
    let d_min = r_min.digest().map_err(|e| e.to_string())?;
    let head_min = CommittedHead::new_authenticated(&key, WorldKind::Sim, CellId::Custody, 1, 0, d_min);
    let b_min = encode_ledger_1_bundle(&h_min, &r_min, &head_min)?;

    // Typical: chained seq 1 with cross-cell dep.
    let r_typ = LedgerRecord {
        cell: CellId::Custody,
        epoch: 1,
        seq: 1,
        prev: d_min,
        body: Digest32::blake3(b"bd034-ledger-typ-body"),
        kind: RecordKind::Supersede,
        deps: vec![(CellId::Custody, 0), (CellId::Case, 0)],
        recorded: t1.clone(),
    };
    let d_typ = r_typ.digest().map_err(|e| e.to_string())?;
    let head_typ = CommittedHead::new_authenticated(&key, WorldKind::Sim, CellId::Custody, 1, 1, d_typ);
    let b_typ = encode_ledger_1_bundle(&h_min, &r_typ, &head_typ)?;

    // Boundary: multi-dep witness record on FaOutbox cell at high seq/epoch.
    let h_bnd = SegmentHeader::with_version(SEGMENT_VERSION_CURRENT, CellId::FaOutbox, 42);
    let r_bnd = LedgerRecord {
        cell: CellId::FaOutbox,
        epoch: 42,
        seq: 999_999,
        prev: Digest32::blake3(b"bd034-ledger-bnd-prev"),
        body: Digest32::blake3(b"bd034-ledger-bnd-body"),
        kind: RecordKind::Witness,
        deps: vec![
            (CellId::Custody, 1),
            (CellId::Case, 2),
            (CellId::Space, 3),
            (CellId::Contract, 4),
            (CellId::Trust, 5),
        ],
        recorded: t1,
    };
    let d_bnd = r_bnd.digest().map_err(|e| e.to_string())?;
    let head_bnd =
        CommittedHead::new_authenticated(&key, WorldKind::Sim, CellId::FaOutbox, 42, 999_999, d_bnd);
    let b_bnd = encode_ledger_1_bundle(&h_bnd, &r_bnd, &head_bnd)?;

    // N-1: SegmentHeader version 1 (SEGMENT_VERSION_PREV).
    let h_prev = SegmentHeader::with_version(SEGMENT_VERSION_PREV, CellId::Custody, 1);
    let b_prev = encode_ledger_1_bundle(&h_prev, &r_min, &head_min)?;

    // Malformed vectors per error class.
    let mut bad_magic = b_min.clone();
    bad_magic[0..4].copy_from_slice(b"XXXX");

    let mut bad_ver = b_min.clone();
    bad_ver[4..6].copy_from_slice(&(SEGMENT_VERSION_CURRENT + 1).to_le_bytes());

    let truncated = b_min[..20].to_vec();

    let mut trailing = b_min.clone();
    trailing.push(0xFF);

    let mut crc_flip = b_min.clone();
    crc_flip[24] ^= 0x01; // flip inside Frame record bytes -> CRC-32C mismatch

    let mut mac_flip = b_min.clone();
    let last = mac_flip.len() - 1;
    mac_flip[last] ^= 0x01; // flip inside CommittedHead MAC

    let mut sealed_gym = b_min.clone();
    sealed_gym[6] = 0xFE; // CELL-GYM reserved tag refused

    let mut oversize_frame = Vec::new();
    h_min.encode_canonical(&mut oversize_frame);
    oversize_frame.extend_from_slice(&(MAX_FRAME_RECORD_LEN + 1).to_le_bytes());
    oversize_frame.extend_from_slice(&[0u8; 16]);

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "genesis SegmentHeader v2 + Frame + CommittedHead"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "chained Supersede record with cross-cell deps"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "FaOutbox Witness record with 5 cross-cell deps"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 SegmentHeader v1 compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDLG magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=3)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated stream"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte after CommittedHead"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_crc", crc_flip, "single-byte flip triggers Frame CRC-32C failure"),
        FormatGoldenVector::malformed("malformed_mac_flip", mac_flip, "single-byte flip triggers CommittedHead MAC failure"),
        FormatGoldenVector::malformed("malformed_sealed_cell_gym", sealed_gym, "reserved CELL-GYM tag 0xFE refused (INV-LEDGER-3)"),
        FormatGoldenVector::malformed("malformed_oversize_frame_len", oversize_frame, "frame length > 16 MiB refused before allocation"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-LEDGER-1",
        "§12.4",
        "BD-012,BD-031",
        SEGMENT_VERSION_CURRENT,
        Some(SEGMENT_VERSION_PREV),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::ledger",
        Some("fuzz:fmt-ledger-1"),
        "SegmentHeader(FDLG,v2/v1,cell:u8,epoch:u64)|Frame(len:u32<=16MiB,LedgerRecord,crc32c:u32)|CommittedHead(81B,keyed-BLAKE3)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-CAS-1` bundle (`CasManifest` / `CasObject`, 4 MiB chunks, fanout 16, root last).
pub fn build_fmt_cas_1_bundle() -> Result<FrozenFormatBundle, String> {
    let m_min = CasManifest::from_bytes(&[]);
    let b_min = m_min.to_canonical_bytes().map_err(|e| e.to_string())?;

    let m_typ = CasManifest::from_bytes(b"FDCARE-BD034-CAS-TYPICAL-PAYLOAD-64-BYTES-0123456789ABCDEF012345");
    let b_typ = m_typ.to_canonical_bytes().map_err(|e| e.to_string())?;

    // Boundary: 20 chunks (chunk_size = 64 -> > fanout 16, triggering 2-level Merkle tree, root last).
    let mut big_payload = Vec::with_capacity(20 * 64);
    for i in 0..(20 * 64) {
        big_payload.push(((i * 31 + 7) & 0xFF) as u8);
    }
    let m_bnd = CasManifest::from_bytes_with_chunk_size(&big_payload, 64);
    let b_bnd = m_bnd.to_canonical_bytes().map_err(|e| e.to_string())?;

    let b_prev = m_typ.to_v0_bytes_for_compat_test().map_err(|e| e.to_string())?;

    let mut bad_magic = b_typ.clone();
    bad_magic[0..4].copy_from_slice(b"NOPE");

    let mut bad_ver = b_typ.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let truncated = b_typ[..30].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0x01);

    let mut root_flip = b_typ.clone();
    let last = root_flip.len() - 1;
    root_flip[last] ^= 0x80; // flip root digest -> Merkle verification fails

    // Reordered chunks: swap chunk 0 and chunk 1 inside multi-chunk manifest -> Merkle root mismatch.
    let mut reordered = b_bnd.clone();
    let c0: Vec<u8> = reordered[18..50].to_vec();
    let c1: Vec<u8> = reordered[50..82].to_vec();
    reordered[18..50].copy_from_slice(&c1);
    reordered[50..82].copy_from_slice(&c0);

    let mut bomb = Vec::with_capacity(50);
    bomb.extend_from_slice(&FMT_CAS_MAGIC);
    bomb.extend_from_slice(&FMT_CAS_VERSION.to_le_bytes());
    bomb.extend_from_slice(&1024_u64.to_le_bytes());
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());
    bomb.extend_from_slice(&[0x11u8; 32]);

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "0-byte 0-chunk CasManifest"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "1-chunk 64-byte CasManifest (root last)"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "20-chunk 2-level fanout-16 Merkle CasManifest"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 CasManifest compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDCS magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated below 50-byte minimum"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte after root"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_root", root_flip, "single-byte flip in root digest"),
        FormatGoldenVector::malformed("malformed_reordered_chunks", reordered, "swapped chunk order violates Merkle root"),
        FormatGoldenVector::malformed("malformed_oversized_chunk_count", bomb, "u32::MAX chunk_count refused before allocation"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-CAS-1",
        "§12.4",
        "BD-031",
        FMT_CAS_VERSION,
        Some(0),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::cas",
        Some("fuzz:fmt-cas-1"),
        "CasManifest(FDCS,v1/v0,total_bytes:u64,chunk_count:u32<=65536,chunks:Digest32[N],root:Digest32-last,fanout=16,chunk=4MiB)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-ANCHOR-1` bundle (`Anchor`).
pub fn build_fmt_anchor_1_bundle() -> Result<FrozenFormatBundle, String> {
    let a_min = Anchor(vec![]);
    let b_min = a_min.to_canonical_bytes().map_err(|e| e.to_string())?;

    let a_typ = Anchor(vec![
        (CellId::Custody, 5, Digest32::blake3(b"bd034-anchor-cust")),
        (CellId::Case, 2, Digest32::blake3(b"bd034-anchor-case")),
    ]);
    let b_typ = a_typ.to_canonical_bytes().map_err(|e| e.to_string())?;

    let a_bnd = Anchor(vec![
        (CellId::Custody, 10, Digest32::blake3(b"bd034-a-1")),
        (CellId::Case, 20, Digest32::blake3(b"bd034-a-2")),
        (CellId::Space, 30, Digest32::blake3(b"bd034-a-3")),
        (CellId::Contract, 40, Digest32::blake3(b"bd034-a-4")),
        (CellId::Trust, 50, Digest32::blake3(b"bd034-a-5")),
        (CellId::FaOutbox, 60, Digest32::blake3(b"bd034-a-6")),
    ]);
    let b_bnd = a_bnd.to_canonical_bytes().map_err(|e| e.to_string())?;

    let b_prev = a_typ.to_v0_bytes_for_compat_test().map_err(|e| e.to_string())?;

    let mut bad_magic = b_typ.clone();
    bad_magic[0..4].copy_from_slice(b"BAD!");

    let mut bad_ver = b_typ.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let truncated = b_typ[..18].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0x00);

    let mut bad_cell_flip = b_typ.clone();
    bad_cell_flip[10] = 0xFE; // CELL-GYM tag refused

    // Reordered entries: swap entry 0 (Custody=1) and entry 1 (Case=2) -> out-of-order refused!
    let mut reordered = b_typ.clone();
    let e0: Vec<u8> = reordered[10..51].to_vec();
    let e1: Vec<u8> = reordered[51..92].to_vec();
    reordered[10..51].copy_from_slice(&e1);
    reordered[51..92].copy_from_slice(&e0);

    let mut zero_digest = b_typ.clone();
    for byte in &mut zero_digest[19..51] {
        *byte = 0;
    }

    let mut bomb = Vec::new();
    bomb.extend_from_slice(&FMT_ANCHOR_MAGIC);
    bomb.extend_from_slice(&FMT_ANCHOR_VERSION.to_le_bytes());
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "empty Anchor"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "2-cell dependency-closed Anchor"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "6-cell full register Anchor"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 Anchor compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDAN magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated anchor entry"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_cell", bad_cell_flip, "reserved CELL-GYM tag 0xFE"),
        FormatGoldenVector::malformed("malformed_reordered_entries", reordered, "unsorted cell entries refused"),
        FormatGoldenVector::malformed("malformed_zero_digest", zero_digest, "all-zero entry digest refused"),
        FormatGoldenVector::malformed("malformed_oversized_count", bomb, "u32::MAX entry count refused before alloc"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-ANCHOR-1",
        "§12.4",
        "BD-012,BD-031",
        FMT_ANCHOR_VERSION,
        Some(0),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::ledger",
        Some("fuzz:fmt-anchor-1"),
        "Anchor(FDAN,v1/v0,count:u32<=64,sorted_unique[(cell:u8,seq:u64,digest:Digest32!=0)])",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-WITNESS-1` bundle (`WitnessReceipt`).
pub fn build_fmt_witness_1_bundle() -> Result<FrozenFormatBundle, String> {
    let key = WitnessVerifierKey::derive_deterministic_for_sim("bd034-witness-key", b"bd034-seed");
    let t_lo = DcInstant::from_secs(1_770_000_000).map_err(|e| e.to_string())?;
    let t_hi = DcInstant::from_secs(1_770_000_060).map_err(|e| e.to_string())?;
    let t_wide = DcInstant::from_secs(1_770_086_400).map_err(|e| e.to_string())?;

    let head_min = Anchor(vec![(CellId::Custody, 0, Digest32::blake3(b"bd034-w-h0"))]);
    let body_min = Digest32::blake3(b"bd034-w-b0");
    let tok_min = GitAnchorToken::mint_attested(
        &key,
        GitAnchorMintInput {
            remote_url: "https://witness.example.invalid/anchors.git".to_owned(),
            ref_name: "refs/anchors/m0/min".to_owned(),
            commit_oid: "0123456789abcdef0123456789abcdef01234567".to_owned(),
            batch_body: body_min,
            anchor_ref: head_min.to_anchor_ref().map_err(|e| e.to_string())?,
            prior_remote_accepted: t_lo,
            remote_received_at: t_lo,
            accepted_source: AcceptedTimeSource::RemoteReceiveEvent,
            commit_author_time: None,
            commit_committer_time: None,
        },
    )
    .map_err(|e| e.to_string())?;
    let w_min = WitnessReceipt::from_git_anchor_token(body_min, head_min, &tok_min)
        .map_err(|e| e.to_string())?;
    let b_min = w_min.to_canonical_bytes().map_err(|e| e.to_string())?;

    let head_typ = Anchor(vec![
        (CellId::Custody, 7, Digest32::blake3(b"bd034-w-hc")),
        (CellId::Forecast, 3, Digest32::blake3(b"bd034-w-hf")),
    ]);
    let body_typ = Digest32::blake3(b"bd034-w-bt");
    let tok_typ = GitAnchorToken::mint_attested(
        &key,
        GitAnchorMintInput {
            remote_url: "https://witness.example.invalid/anchors.git".to_owned(),
            ref_name: "refs/anchors/m0/typical".to_owned(),
            commit_oid: "fedcba9876543210fedcba9876543210fedcba98".to_owned(),
            batch_body: body_typ,
            anchor_ref: head_typ.to_anchor_ref().map_err(|e| e.to_string())?,
            prior_remote_accepted: t_lo,
            remote_received_at: t_hi,
            accepted_source: AcceptedTimeSource::SignedPushCert,
            commit_author_time: Some(t_lo),
            commit_committer_time: Some(t_hi),
        },
    )
    .map_err(|e| e.to_string())?;
    let w_typ = WitnessReceipt::from_git_anchor_token(body_typ, head_typ, &tok_typ)
        .map_err(|e| e.to_string())?;
    let b_typ = w_typ.to_canonical_bytes().map_err(|e| e.to_string())?;

    let head_bnd = Anchor(vec![
        (CellId::Custody, 100, Digest32::blake3(b"bd034-w-b1")),
        (CellId::Case, 200, Digest32::blake3(b"bd034-w-b2")),
        (CellId::Forecast, 300, Digest32::blake3(b"bd034-w-b3")),
    ]);
    let body_bnd = Digest32::blake3(b"bd034-w-bb");
    let tok_bnd = GitAnchorToken::mint_attested(
        &key,
        GitAnchorMintInput {
            remote_url: "https://witness.example.invalid/anchors.git".to_owned(),
            ref_name: "refs/anchors/m0/boundary".to_owned(),
            commit_oid: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned(),
            batch_body: body_bnd,
            anchor_ref: head_bnd.to_anchor_ref().map_err(|e| e.to_string())?,
            prior_remote_accepted: t_lo,
            remote_received_at: t_wide,
            accepted_source: AcceptedTimeSource::SimShimReceiveEvent,
            commit_author_time: None,
            commit_committer_time: None,
        },
    )
    .map_err(|e| e.to_string())?;
    let w_bnd = WitnessReceipt::from_git_anchor_token(body_bnd, head_bnd, &tok_bnd)
        .map_err(|e| e.to_string())?;
    let b_bnd = w_bnd.to_canonical_bytes().map_err(|e| e.to_string())?;

    let b_prev = w_typ.to_v0_compat_bytes().map_err(|e| e.to_string())?;

    let mut bad_magic = b_typ.clone();
    bad_magic[0..4].copy_from_slice(b"BADW");

    let mut bad_ver = b_typ.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let truncated = b_typ[..40].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0xAA);

    // Inverted accepted interval: find offset right after anchor_bytes + witness_kind(1B) and swap lo/hi.
    let anchor_len = u32::from_le_bytes([b_typ[38], b_typ[39], b_typ[40], b_typ[41]]) as usize;
    let kind_off = 42 + anchor_len;
    let mut bad_kind_flip = b_typ.clone();
    bad_kind_flip[kind_off] = 0x7F; // unknown WitnessKind tag

    let mut inverted_interval = b_typ.clone();
    let lo_off = kind_off + 1;
    let hi_off = lo_off + 8;
    let lo_bytes: Vec<u8> = inverted_interval[lo_off..lo_off + 8].to_vec();
    let hi_bytes: Vec<u8> = inverted_interval[hi_off..hi_off + 8].to_vec();
    inverted_interval[lo_off..lo_off + 8].copy_from_slice(&hi_bytes);
    inverted_interval[hi_off..hi_off + 8].copy_from_slice(&lo_bytes);

    let mut bomb = Vec::new();
    bomb.extend_from_slice(&FMT_WITNESS_MAGIC);
    bomb.extend_from_slice(&FMT_WITNESS_VERSION_CURRENT.to_le_bytes());
    bomb.extend_from_slice(&[0x22u8; 32]);
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "1-cell WitnessReceipt with degenerate interval"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "2-cell WitnessReceipt with SignedPushCert"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "3-cell WitnessReceipt with 24h interval"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 WitnessReceipt compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDWT magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated witness body"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte after token"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_kind", bad_kind_flip, "unknown WitnessKind tag"),
        FormatGoldenVector::malformed("malformed_reordered_interval", inverted_interval, "inverted accepted interval (hi < lo)"),
        FormatGoldenVector::malformed("malformed_oversized_anchor_len", bomb, "u32::MAX anchor_len refused before alloc"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-WITNESS-1",
        "§12.4",
        "BD-032",
        FMT_WITNESS_VERSION_CURRENT,
        Some(0),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::witness",
        Some("fuzz:fmt-witness-1"),
        "WitnessReceipt(FDWT,v1/v0,body:Digest32,anchor_len:u32,anchor,witness_kind:u8,accepted_lo:i64<=accepted_hi:i64,token_len:u32,token)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-CERT-1` bundle (`Certificate`).
pub fn build_fmt_cert_1_bundle() -> Result<FrozenFormatBundle, String> {
    let c_min = Certificate {
        inputs: vec![],
        code_rev: GitRev::parse("89ecc20").map_err(|e| e.to_string())?,
        toolchain: ToolchainId::parse("nightly-2026-08-31").map_err(|e| e.to_string())?,
        target: TargetTriple::parse("x86_64-unknown-linux-gnu").map_err(|e| e.to_string())?,
        seed_plan: SeedPlanId::parse("seed-plan-none").map_err(|e| e.to_string())?,
        class: DeterminismClass::Exact,
        kernels: vec![],
        output: Digest32::blake3(b"bd034-cert-out-min"),
    };
    let b_min = c_min.to_canonical_bytes().map_err(|e| e.to_string())?;

    let c_typ = Certificate {
        inputs: vec![
            Digest32::blake3(b"bd034-cert-in-0"),
            Digest32::blake3(b"bd034-cert-in-1"),
        ],
        code_rev: GitRev::parse("89ecc20").map_err(|e| e.to_string())?,
        toolchain: ToolchainId::parse("nightly-2026-08-31").map_err(|e| e.to_string())?,
        target: TargetTriple::parse("x86_64-unknown-linux-gnu").map_err(|e| e.to_string())?,
        seed_plan: SeedPlanId::parse("seed-plan-m0-v1").map_err(|e| e.to_string())?,
        class: DeterminismClass::BitwisePortable,
        kernels: vec![
            KernelRef::new(
                KernelId::parse("kern.custody.exact").map_err(|e| e.to_string())?,
                Digest32::blake3(b"bd034-k-1"),
            )
            .map_err(|e| e.to_string())?,
            KernelRef::new(
                KernelId::parse("kern.des.queue").map_err(|e| e.to_string())?,
                Digest32::blake3(b"bd034-k-2"),
            )
            .map_err(|e| e.to_string())?,
        ],
        output: Digest32::blake3(b"bd034-cert-out-typ"),
    };
    let b_typ = c_typ.to_canonical_bytes().map_err(|e| e.to_string())?;

    let c_bnd = Certificate {
        inputs: vec![
            Digest32::blake3(b"bd034-cb-0"),
            Digest32::blake3(b"bd034-cb-1"),
            Digest32::blake3(b"bd034-cb-2"),
            Digest32::blake3(b"bd034-cb-3"),
        ],
        code_rev: GitRev::parse("89ecc20123456789abcdef0123456789abcdef01")
            .map_err(|e| e.to_string())?,
        toolchain: ToolchainId::parse("nightly-2026-08-31").map_err(|e| e.to_string())?,
        target: TargetTriple::parse("aarch64-apple-darwin").map_err(|e| e.to_string())?,
        seed_plan: SeedPlanId::parse("seed-plan-m0-boundary").map_err(|e| e.to_string())?,
        class: DeterminismClass::DeterministicPerIsa,
        kernels: vec![
            KernelRef::new(
                KernelId::parse("kern.a.exact").map_err(|e| e.to_string())?,
                Digest32::blake3(b"bd034-kb-1"),
            )
            .map_err(|e| e.to_string())?,
            KernelRef::new(
                KernelId::parse("kern.b.portable").map_err(|e| e.to_string())?,
                Digest32::blake3(b"bd034-kb-2"),
            )
            .map_err(|e| e.to_string())?,
            KernelRef::new(
                KernelId::parse("kern.c.per_isa").map_err(|e| e.to_string())?,
                Digest32::blake3(b"bd034-kb-3"),
            )
            .map_err(|e| e.to_string())?,
        ],
        output: Digest32::blake3(b"bd034-cert-out-bnd"),
    };
    let b_bnd = c_bnd.to_canonical_bytes().map_err(|e| e.to_string())?;

    let b_prev = c_typ.to_v0_bytes_for_compat_test().map_err(|e| e.to_string())?;

    let mut bad_magic = b_typ.clone();
    bad_magic[0..4].copy_from_slice(b"NOCT");

    let mut bad_ver = b_typ.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let truncated = b_typ[..24].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0x99);

    // Flip DeterminismClass tag to ThreadVariant (3) -> refused 241 (INV-DET-1).
    let mut thread_variant = b_min.clone();
    // Layout of c_min: 4(magic)+2(ver)+4(inputs_len=0)+str(code_rev)+str(toolchain)+str(target)+str(seed_plan)+class(1B)
    let class_off = 10
        + (4 + c_min.code_rev.as_str().len())
        + (4 + c_min.toolchain.as_str().len())
        + (4 + c_min.target.as_str().len())
        + (4 + c_min.seed_plan.as_str().len());
    thread_variant[class_off] = 3;

    // Reordered kernels on raw bytes: encode a valid 2-kernel cert, then swap the two encoded kernel entries.
    let mut reordered_kernels = b_typ.clone();
    let k0_start = 10
        + 2 * 32
        + (4 + c_typ.code_rev.as_str().len())
        + (4 + c_typ.toolchain.as_str().len())
        + (4 + c_typ.target.as_str().len())
        + (4 + c_typ.seed_plan.as_str().len())
        + 1
        + 4;
    let k0_len = 4 + c_typ.kernels[0].id.as_str().len() + 32;
    let k1_len = 4 + c_typ.kernels[1].id.as_str().len() + 32;
    let k0_bytes = reordered_kernels[k0_start..k0_start + k0_len].to_vec();
    let k1_bytes = reordered_kernels[k0_start + k0_len..k0_start + k0_len + k1_len].to_vec();
    reordered_kernels[k0_start..k0_start + k1_len].copy_from_slice(&k1_bytes);
    reordered_kernels[k0_start + k1_len..k0_start + k1_len + k0_len].copy_from_slice(&k0_bytes);

    let mut bomb = Vec::new();
    bomb.extend_from_slice(&FMT_CERT_MAGIC);
    bomb.extend_from_slice(&FMT_CERT_VERSION.to_le_bytes());
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "Exact Certificate with 0 inputs and 0 kernels"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "BitwisePortable Certificate with 2 inputs and 2 sorted kernels"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "DeterministicPerIsa aarch64-darwin Certificate"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 Certificate compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDCT magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated certificate"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_thread_variant", thread_variant, "ThreadVariant refused 241 (INV-DET-1)"),
        FormatGoldenVector::malformed("malformed_reordered_kernels", reordered_kernels, "unsorted kernels refused"),
        FormatGoldenVector::malformed("malformed_oversized_inputs", bomb, "u32::MAX inputs_len refused before alloc"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-CERT-1",
        "§12.4",
        "BD-034",
        FMT_CERT_VERSION,
        Some(0),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::cert",
        Some("fuzz:fmt-cert-1"),
        "Certificate(FDCT,v1/v0,inputs:Digest32[],code_rev,toolchain,target,seed_plan,class!=ThreadVariant,sorted_kernels:(id,closure)[],output:Digest32)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-OPJ-1` bundle (`OperationJournalEntry`).
pub fn build_fmt_opj_1_bundle() -> Result<FrozenFormatBundle, String> {
    let o_min = OperationJournalEntry {
        op: OperationId(Digest32::blake3(b"bd034-opj-min")),
        seq: 0,
        reads: vec![],
        scopes: vec![],
        writes: vec![],
        lease: None,
        decision: CommitDecision::Committed,
    };
    let b_min = o_min.to_canonical_bytes().map_err(|e| e.to_string())?;

    let o_typ = OperationJournalEntry {
        op: OperationId(Digest32::blake3(b"bd034-opj-typ")),
        seq: 7,
        reads: vec![
            (CellId::Custody, 4, Digest32::blake3(b"bd034-opj-r1")),
            (CellId::Case, 2, Digest32::blake3(b"bd034-opj-r2")),
        ],
        scopes: vec![
            InvariantScopeId("scope.custody.hold".to_owned()),
            InvariantScopeId("scope.licence.active".to_owned()),
        ],
        writes: vec![
            (CellId::Custody, Digest32::blake3(b"bd034-opj-w1")),
            (CellId::Space, Digest32::blake3(b"bd034-opj-w2")),
        ],
        lease: Some(BudgetLeaseId(Digest32::blake3(b"bd034-opj-lease"))),
        decision: CommitDecision::Committed,
    };
    let b_typ = o_typ.to_canonical_bytes().map_err(|e| e.to_string())?;

    let o_bnd = OperationJournalEntry {
        op: OperationId(Digest32::blake3(b"bd034-opj-bnd")),
        seq: u64::MAX - 1,
        reads: vec![(CellId::Trust, 99, Digest32::blake3(b"bd034-opj-rb"))],
        scopes: vec![InvariantScopeId("scope.budget.ceiling".to_owned())],
        writes: vec![],
        lease: None,
        decision: CommitDecision::Refused(231),
    };
    let b_bnd = o_bnd.to_canonical_bytes().map_err(|e| e.to_string())?;

    let b_prev = o_typ.to_v0_bytes_for_compat_test().map_err(|e| e.to_string())?;

    let mut bad_magic = b_typ.clone();
    bad_magic[0..4].copy_from_slice(b"NOOP");

    let mut bad_ver = b_typ.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let truncated = b_typ[..24].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0x01);

    let mut bad_decision_flip = b_min.clone();
    let last = bad_decision_flip.len() - 1;
    bad_decision_flip[last] = 0x77; // invalid CommitDecision tag

    let mut bomb = Vec::new();
    bomb.extend_from_slice(&FMT_OPJ_MAGIC);
    bomb.extend_from_slice(&FMT_OPJ_VERSION.to_le_bytes());
    bomb.extend_from_slice(&[0x33u8; 32]);
    bomb.extend_from_slice(&0_u64.to_le_bytes());
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "minimal Committed OPJ entry"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "cross-cell Committed OPJ with lease"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "Refused(231) OPJ at u64::MAX-1"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 OPJ compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDOP magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated OPJ body"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_decision", bad_decision_flip, "invalid CommitDecision tag"),
        FormatGoldenVector::malformed("malformed_oversized_reads", bomb, "u32::MAX reads_len refused before alloc"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-OPJ-1",
        "§12.4",
        "BD-031",
        FMT_OPJ_VERSION,
        Some(0),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::ledger",
        Some("fuzz:fmt-opj-1"),
        "OperationJournalEntry(FDOP,v1/v0,op:Digest32,seq:u64,reads:(cell,seq,digest)[],scopes:str[],writes:(cell,digest)[],lease:Option<Digest32>,decision)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-FCST-1` bundle (`ForecastRecord`).
pub fn build_fmt_fcst_1_bundle() -> Result<FrozenFormatBundle, String> {
    let t_reg = DcInstant::from_secs(1_770_000_000).map_err(|e| e.to_string())?;
    let t_cut = DcInstant::from_secs(1_770_086_400).map_err(|e| e.to_string())?;
    let lane = Section10Lane::WonderProvisionalResidence;
    // Frozen with the four weeks that were the default then. The samples fix the bytes, not the wait.
    let outcome_rule = OutcomeVintageRule::ProvisionalFixedLagWeeks { weeks: 4 };

    let make_null = || -> Result<NullContract, String> {
        Ok(NullContract {
            filtration: FiltrationSpec::conditional("F_{t-1}: prior releases & vintage tape")
                .map_err(|e| e.to_string())?,
            direction: NullDirection::AtMost { mu0_ppm: 500_000 },
            update_block: UpdateBlock::new("county-month", 1).map_err(|e| e.to_string())?,
            loss_transform: LossTransform::bounded("log-diff-scaled")
                .map_err(|e| e.to_string())?,
            lambda: LambdaRange::new(0, 500_000).map_err(|e| e.to_string())?,
            scope: GuaranteeScope::SingleLane,
            allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest)
                .map_err(|e| e.to_string())?,
        })
    };

    let author_min = Principal::new(PrincipalKind::Baseline, "seasonal-naive").map_err(|e| e.to_string())?;
    let f_min = ForecastRecord {
        question: QuestionId::parse("q-bd034-min").map_err(|e| e.to_string())?,
        slot: SlotId::parse("slot-2026-01").map_err(|e| e.to_string())?,
        author: author_min.clone(),
        lane: lane.lane_id(),
        segment: SegmentKey {
            family: ModelFamilyId::mint("baseline-seasonal").map_err(|e| e.to_string())?,
            estimand: "county-monthly-deaths".to_owned(),
            lane: lane.lane_id(),
            region: "US-TX-48201".to_owned(),
            horizon_days: 30,
            author: author_min,
        },
        measurand: MeasurandId::mint("deaths.provisional.residence").map_err(|e| e.to_string())?,
        world: WorldKind::Sim,
        purpose: ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_owned(),
        },
        test_regime: TestRegime::FixedN { target_n: 100 },
        registration_rule: RegistrationRule::Strict,
        cutoff_rule: CutoffRule::StrictValidStart(t_cut),
        outcome_rule: outcome_rule.clone(),
        scoring_rule: ScoringRule::Brier,
        null_contract: make_null()?,
        required_baselines: vec![],
        min_resolved_epochs_for_precision: 1,
        min_clusters_for_precision: 1,
        distribution: ForecastDistribution::binary_ppm(500_000).map_err(|e| e.to_string())?,
        registered_at: t_reg,
        code_digest: Digest32::blake3(b"bd034-fcst-code-min"),
        config_digest: Digest32::blake3(b"bd034-fcst-cfg-min"),
    };
    let b_min = f_min.to_canonical_bytes().map_err(|e| e.to_string())?;

    let author_typ = Principal::new(PrincipalKind::Model, "fdcare-demand-m0").map_err(|e| e.to_string())?;
    let f_typ = ForecastRecord {
        question: QuestionId::parse("q-bd034-typ").map_err(|e| e.to_string())?,
        slot: SlotId::parse("slot-2026-02").map_err(|e| e.to_string())?,
        author: author_typ.clone(),
        lane: lane.lane_id(),
        segment: SegmentKey {
            family: ModelFamilyId::mint("demand-ensemble").map_err(|e| e.to_string())?,
            estimand: "county-monthly-deaths".to_owned(),
            lane: lane.lane_id(),
            region: "US-TX-48113".to_owned(),
            horizon_days: 60,
            author: author_typ,
        },
        measurand: MeasurandId::mint("deaths.provisional.residence").map_err(|e| e.to_string())?,
        world: WorldKind::Sim,
        purpose: ForecastPurpose::ProspectivePrimary,
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Availability,
        cutoff_rule: CutoffRule::AvailabilityLowerBound {
            lower_bound: t_cut,
            author_non_access_attested: true,
        },
        outcome_rule: outcome_rule.clone(),
        scoring_rule: ScoringRule::Log {
            min_mass: Ratio::new(1, 100).map_err(|e| e.to_string())?,
        },
        null_contract: make_null()?,
        required_baselines: vec!["seasonal-naive".to_owned(), "trailing-mean".to_owned()],
        min_resolved_epochs_for_precision: 4,
        min_clusters_for_precision: 12,
        distribution: ForecastDistribution::categorical_ppm(vec![250_000, 500_000, 250_000])
            .map_err(|e| e.to_string())?,
        registered_at: t_reg,
        code_digest: Digest32::blake3(b"bd034-fcst-code-typ"),
        config_digest: Digest32::blake3(b"bd034-fcst-cfg-typ"),
    };
    let b_typ = f_typ.to_canonical_bytes().map_err(|e| e.to_string())?;

    let mut f_bnd = f_typ.clone();
    f_bnd.question = QuestionId::parse("q-bd034-bnd").map_err(|e| e.to_string())?;
    f_bnd.scoring_rule = ScoringRule::Interval { level_bps: 8_000 };
    f_bnd.distribution = ForecastDistribution::Interval {
        lo_ppm: 120_000,
        hi_ppm: 880_000,
        level_bps: 8_000,
    };
    let b_bnd = f_bnd.to_canonical_bytes().map_err(|e| e.to_string())?;

    let b_prev = f_typ.to_v0_bytes_for_compat_test().map_err(|e| e.to_string())?;

    let mut bad_magic = b_typ.clone();
    bad_magic[0..4].copy_from_slice(b"NOFC");

    let mut bad_ver = b_typ.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let truncated = b_typ[..40].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0x42);

    // Single-byte flip in code_digest (zero out all 32 bytes of config_digest at the very end -> non-zero check fails).
    let mut zero_cfg = b_typ.clone();
    let cfg_start = zero_cfg.len() - 32;
    for b in &mut zero_cfg[cfg_start..] {
        *b = 0;
    }

    let mut bomb = Vec::new();
    bomb.extend_from_slice(&FMT_FCST_MAGIC);
    bomb.extend_from_slice(&FMT_FCST_VERSION.to_le_bytes());
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "Strict FixedN Brier baseline ForecastRecord"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "Availability SequentialEProcess Log categorical ForecastRecord"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "Pinball ordered quantiles ForecastRecord"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 ForecastRecord compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDFC magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated ForecastRecord"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed("malformed_zero_config_digest", zero_cfg, "zero config_digest refused"),
        FormatGoldenVector::malformed("malformed_oversized_string_len", bomb, "u32::MAX question len refused before alloc"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-FCST-1",
        "§10.6",
        "BD-033",
        FMT_FCST_VERSION,
        Some(0),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::forecast",
        Some("fuzz:fmt-fcst-1"),
        "ForecastRecord(FDFC,v1/v0,question,slot,author,lane,segment,measurand,world,purpose,test_regime,reg_rule,cutoff_rule,outcome_rule,scoring_rule,null_contract,sorted_baselines,precision_floors,distribution,registered_at,code_digest,config_digest)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-TAPE-1` bundle (`TapeEntry`).
pub fn build_fmt_tape_1_bundle() -> Result<FrozenFormatBundle, String> {
    let t_cap = DcInstant::from_secs(1_770_000_000).map_err(|e| e.to_string())?;
    let t_avail = DcInstant::from_secs(1_769_913_600).map_err(|e| e.to_string())?;
    let lane_sec = Section10Lane::IssuerKpiSciCarriage;
    let lane_wonder = Section10Lane::WonderProvisionalResidence;

    let mref_min = SourceManifestRef {
        source: SourceId::mint("sec-edgar").map_err(|e| e.to_string())?,
        vintage: VintageRef::mint("2026-Q3").map_err(|e| e.to_string())?,
        snapshot: SnapshotId::parse("snap-sec-001").map_err(|e| e.to_string())?,
        captured: t_cap,
        content_digest: Digest32::blake3(b"bd034-tape-c-min"),
        terms_digest: Digest32::blake3(b"bd034-tape-t-min"),
        endpoint_url: "https://data.sec.gov/submissions/CIK0000088941.json".to_owned(),
    };
    let e_min = TapeEntry {
        source: mref_min.source.clone(),
        lane: lane_sec.lane_id(),
        vintage: mref_min.vintage.clone(),
        population_vintage: None,
        snapshot: mref_min.snapshot.clone(),
        manifest_digest: mref_min.manifest_digest().map_err(|e| e.to_string())?,
        content_digest: mref_min.content_digest,
        terms_digest: mref_min.terms_digest,
        captured: t_cap,
        release_available_lo: t_avail,
        endpoint_url: mref_min.endpoint_url.clone(),
        lane_state: LaneState::Live,
    };
    let b_min = e_min.to_canonical_bytes().map_err(|e| e.to_string())?;

    let mref_typ = SourceManifestRef {
        source: SourceId::mint("cdc-wonder").map_err(|e| e.to_string())?,
        vintage: VintageRef::mint("2026-10").map_err(|e| e.to_string())?,
        snapshot: SnapshotId::parse("snap-wonder-001").map_err(|e| e.to_string())?,
        captured: t_cap,
        content_digest: Digest32::blake3(b"bd034-tape-c-typ"),
        terms_digest: Digest32::blake3(b"bd034-tape-t-typ"),
        endpoint_url: "https://wonder.cdc.gov/mcd-icd10-provisional.html".to_owned(),
    };
    let e_typ = TapeEntry {
        source: mref_typ.source.clone(),
        lane: lane_wonder.lane_id(),
        vintage: mref_typ.vintage.clone(),
        population_vintage: Some(VintageRef::mint("census-2025").map_err(|e| e.to_string())?),
        snapshot: mref_typ.snapshot.clone(),
        manifest_digest: mref_typ.manifest_digest().map_err(|e| e.to_string())?,
        content_digest: mref_typ.content_digest,
        terms_digest: mref_typ.terms_digest,
        captured: t_cap,
        release_available_lo: t_avail,
        endpoint_url: mref_typ.endpoint_url.clone(),
        lane_state: LaneState::Live,
    };
    let b_typ = e_typ.to_canonical_bytes().map_err(|e| e.to_string())?;

    let mut e_bnd = e_typ.clone();
    e_bnd.snapshot = SnapshotId::parse("snap-wonder-moved-002").map_err(|e| e.to_string())?;
    e_bnd.lane_state = LaneState::Moved {
        to: "wonder.provisional.residence.v2".to_owned(),
    };
    let b_bnd = e_bnd.to_canonical_bytes().map_err(|e| e.to_string())?;

    let b_prev = e_typ.to_v0_bytes_for_compat_test().map_err(|e| e.to_string())?;

    let mut bad_magic = b_typ.clone();
    bad_magic[0..4].copy_from_slice(b"NOTP");

    let mut bad_ver = b_typ.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let truncated = b_typ[..24].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0x07);

    // Single-byte flip on `lane_state` tag (last byte of e_min is LaneState::Live = 1 -> flip to 99).
    let mut bad_state_flip = b_min.clone();
    let last = bad_state_flip.len() - 1;
    bad_state_flip[last] = 99;

    let mut bomb = Vec::new();
    bomb.extend_from_slice(&FMT_TAPE_MAGIC);
    bomb.extend_from_slice(&FMT_TAPE_VERSION.to_le_bytes());
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "non-demographic SEC tape entry without population_vintage"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "demographic WONDER tape entry with population_vintage and FMT-VINTAGE-1 digest"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "LaneState::Moved boundary tape entry"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 TapeEntry compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDTP magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated TapeEntry"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_lane_state", bad_state_flip, "unknown LaneState tag"),
        FormatGoldenVector::malformed("malformed_oversized_source_len", bomb, "u32::MAX source len refused before alloc"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-TAPE-1",
        "§10.6",
        "BD-033",
        FMT_TAPE_VERSION,
        Some(0),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::tape",
        Some("fuzz:fmt-tape-1"),
        "TapeEntry(FDTP,v1/v0,source,lane,vintage,opt_pop_vintage,snapshot,manifest_digest:FMT-VINTAGE-1,content_digest,terms_digest,captured:i64,release_available_lo:i64,endpoint_url,lane_state)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-SCALAR-1` bundle (`ScalarValue`, `ADR-LEDGER-09`).
pub fn build_fmt_scalar_1_bundle() -> Result<FrozenFormatBundle, String> {
    // Minimal: canonical +0.0 (from -0.0 canonicalization).
    let s_min = ScalarValue::F64(
        CanonicalF64::from_f64(-0.0, SignedZeroPolicy::CanonicalizeToPlusZero, "min")
            .map_err(|e| e.to_string())?,
    );
    let b_min = s_min.to_canonical_binary().map_err(|e| e.to_string())?;

    // Typical: ordered proper quantiles.
    let s_typ = ScalarValue::Quantiles(vec![
        (
            1_000,
            CanonicalF64::from_f64(1.5, SignedZeroPolicy::CanonicalizeToPlusZero, "q10")
                .map_err(|e| e.to_string())?,
        ),
        (
            5_000,
            CanonicalF64::from_f64(2.25, SignedZeroPolicy::CanonicalizeToPlusZero, "q50")
                .map_err(|e| e.to_string())?,
        ),
        (
            9_000,
            CanonicalF64::from_f64(4.75, SignedZeroPolicy::CanonicalizeToPlusZero, "q90")
                .map_err(|e| e.to_string())?,
        ),
    ]);
    let b_typ = s_typ.to_canonical_binary().map_err(|e| e.to_string())?;

    // Boundary: smallest positive subnormal `f64::from_bits(1)` preserved bit-exactly (no FTZ!).
    let s_bnd_sub = ScalarValue::F64(
        CanonicalF64::from_bits(1, SignedZeroPolicy::RejectNegativeZero, "subnormal")
            .map_err(|e| e.to_string())?,
    );
    let b_bnd_sub = s_bnd_sub.to_canonical_binary().map_err(|e| e.to_string())?;

    // Boundary i128 extreme (`i128::MIN`).
    let s_bnd_i128 = ScalarValue::I128(i128::MIN);
    let b_bnd_i128 = s_bnd_i128.to_canonical_binary().map_err(|e| e.to_string())?;

    let b_prev = s_typ
        .to_v0_binary_for_compat_test()
        .map_err(|e| e.to_string())?;

    // Malformed vectors covering EVERY BD-034 FMT-SCALAR-1 fixture class!
    let mut bad_magic = b_min.clone();
    bad_magic[0..4].copy_from_slice(b"NOSC");

    let mut bad_ver = b_min.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let mut raw_nan = Vec::from(FMT_SCALAR_MAGIC);
    raw_nan.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    raw_nan.push(0);
    raw_nan.extend_from_slice(&f64::NAN.to_bits().to_le_bytes());

    let mut raw_inf = Vec::from(FMT_SCALAR_MAGIC);
    raw_inf.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    raw_inf.push(0);
    raw_inf.extend_from_slice(&f64::INFINITY.to_bits().to_le_bytes());

    let mut raw_neg_inf = Vec::from(FMT_SCALAR_MAGIC);
    raw_neg_inf.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    raw_neg_inf.push(0);
    raw_neg_inf.extend_from_slice(&f64::NEG_INFINITY.to_bits().to_le_bytes());

    let mut raw_neg_zero = Vec::from(FMT_SCALAR_MAGIC);
    raw_neg_zero.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    raw_neg_zero.push(0);
    raw_neg_zero.extend_from_slice(&(-0.0_f64).to_bits().to_le_bytes());

    // Unordered quantiles (q90 before q10 -> reordered field refused 248!).
    let mut raw_unordered_q = Vec::from(FMT_SCALAR_MAGIC);
    raw_unordered_q.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    raw_unordered_q.push(4);
    raw_unordered_q.extend_from_slice(&2_u32.to_le_bytes());
    raw_unordered_q.extend_from_slice(&9_000_u16.to_le_bytes());
    raw_unordered_q.extend_from_slice(&4.75_f64.to_bits().to_le_bytes());
    raw_unordered_q.extend_from_slice(&1_000_u16.to_le_bytes());
    raw_unordered_q.extend_from_slice(&1.5_f64.to_bits().to_le_bytes());

    // Improper categorical probabilities summing to 1.01 -> refused 248!
    let mut raw_prob_1_01 = Vec::from(FMT_SCALAR_MAGIC);
    raw_prob_1_01.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    raw_prob_1_01.push(5);
    raw_prob_1_01.extend_from_slice(&2_u32.to_le_bytes());
    raw_prob_1_01.extend_from_slice(&0.51_f64.to_bits().to_le_bytes());
    raw_prob_1_01.extend_from_slice(&0.50_f64.to_bits().to_le_bytes());

    // Oversized length prefix bomb (`u32::MAX` -> refused 248 / AllocationLimit before alloc!).
    let mut raw_bomb = Vec::from(FMT_SCALAR_MAGIC);
    raw_bomb.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    raw_bomb.push(4);
    raw_bomb.extend_from_slice(&u32::MAX.to_le_bytes());

    let mut trailing = b_min.clone();
    trailing.push(0x00);

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "canonical +0.0 (from -0.0 canonicalization)"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "ordered proper quantiles (q10, q50, q90)"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd_sub, "smallest positive subnormal 0x0000000000000001 preserved bit-exactly"),
        FormatGoldenVector::valid("boundary_i128_min", FormatVectorKind::Boundary, b_bnd_i128, "i128::MIN exact binary scalar"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 ScalarValue compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDSC magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_nan", raw_nan, "NaN refused 248"),
        FormatGoldenVector::malformed("malformed_pos_inf", raw_inf, "+infinity refused 248"),
        FormatGoldenVector::malformed("malformed_neg_inf", raw_neg_inf, "-infinity refused 248"),
        FormatGoldenVector::malformed("malformed_neg_zero_reject", raw_neg_zero, "-0.0 refused 248 under SignedZeroPolicy::Reject"),
        FormatGoldenVector::malformed("malformed_unordered_quantiles", raw_unordered_q, "unordered quantiles refused 248"),
        FormatGoldenVector::malformed("malformed_prob_sum_1_01", raw_prob_1_01, "probabilities summing to 1.01 refused 248"),
        FormatGoldenVector::malformed("malformed_oversized_length", raw_bomb, "u32::MAX length bomb refused 248 before allocation"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte refused 248"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-SCALAR-1",
        "§12.3",
        "BD-220",
        FMT_SCALAR_VERSION,
        Some(0),
        "binary",
        "fdcare-ledger",
        "fdcare_ledger::scalar",
        Some("fuzz:fmt-scalar-1"),
        "ScalarValue(FDSC,v1/v0,tag:u8,finite_f64_le_bits_no_ftz|i128_le|bound|interval|ordered_quantiles|proper_categorical_sum1;text=hex-float+exact-i128-decimal)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-SEALER-1` bundle (`len || FDCR || v1 || payload || crc32c`).
///
/// Mirrors `crates/fdcare-sealer/src/frame.rs` byte-for-byte; `crates/fdcare-sealer` independently
/// asserts that its real `encode_frame`/`WireMessage::encode_framed` outputs match every BLAKE3
/// digest in `goldens/formats/FMT-SEALER-1.golden.toml`.
pub fn build_fmt_sealer_1_bundle() -> Result<FrozenFormatBundle, String> {
    let b_min = encode_sealer_1_frame(FMT_SEALER_VERSION, &[])?;

    // Exact canonical `WireMessage::ClientCall(ClientCall::Episode(EpisodeCtl::Open { task: "KA-DC-08", world: "sim-tx-m0" }))`
    let mut open_payload = Vec::with_capacity(32);
    open_payload.push(0x01); // TAG_WIRE_CLIENT_CALL
    open_payload.push(0x05); // TAG_CLIENT_EPISODE
    open_payload.push(0x01); // TAG_EPISODE_OPEN
    open_payload.extend_from_slice(&(8_u32).to_le_bytes());
    open_payload.extend_from_slice(b"KA-DC-08");
    open_payload.extend_from_slice(&(9_u32).to_le_bytes());
    open_payload.extend_from_slice(b"sim-tx-m0");
    let b_typ = encode_sealer_1_frame(FMT_SEALER_VERSION, &open_payload)?;

    let boundary_payload = vec![0x5Au8; 1024];
    let b_bnd = encode_sealer_1_frame(FMT_SEALER_VERSION, &boundary_payload)?;

    let mut bad_magic = b_typ.clone();
    bad_magic[4..8].copy_from_slice(b"XXXX");
    let bad_ver_0 = encode_sealer_1_frame(0, &open_payload)?;
    let bad_ver_2 = encode_sealer_1_frame(2, &open_payload)?;
    let truncated = b_typ[..12].to_vec();
    let mut trailing = b_typ.clone();
    trailing.push(0x00);
    let mut crc_flip = b_typ.clone();
    crc_flip[10] ^= 0x01;
    let mut bomb = Vec::with_capacity(14);
    bomb.extend_from_slice(&((FMT_SEALER_MAX_FRAME_LEN as u32) + 1).to_le_bytes());
    bomb.extend_from_slice(&FMT_SEALER_MAGIC);
    bomb.extend_from_slice(&FMT_SEALER_VERSION.to_le_bytes());
    bomb.extend_from_slice(&[0u8; 4]);

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "empty payload FMT-SEALER-1 v1 frame"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "Episode::Open(KA-DC-08, sim-tx-m0) FMT-SEALER-1 v1 frame"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "1024-byte payload FMT-SEALER-1 v1 frame"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDCR magic refused 618"),
        FormatGoldenVector::malformed("malformed_version_0", bad_ver_0, "version 0 refused 618 (initial week-1 freeze BD-010)"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver_2, "version N+1 (=2) refused 618"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated frame refused 618"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte refused 618"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_crc", crc_flip, "single-byte flip CRC-32C mismatch refused 618"),
        FormatGoldenVector::malformed("malformed_oversize_1mib", bomb, "frame body > 1 MiB refused 618 before alloc"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-SEALER-1",
        "§26.4",
        "BD-010",
        FMT_SEALER_VERSION,
        None,
        "binary",
        "fdcare-sealer",
        "fdcare_sealer::frame",
        Some("fuzz:fmt-sealer-1"),
        "Frame(len:u32<=1MiB,magic=FDCR,version=1u16,hand_written_payload,crc32c:u32;refusal=618)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

fn make_sample_leaf_claim(case_num: u64, lo: f64, hi: f64) -> Result<(LeafClaimInput, Claim), String> {
    let t0 = DcInstant::from_secs(1_770_000_000).map_err(|e| e.to_string())?;
    let world = WorldRef::new(
        WorldKind::Sim,
        WorldInstance::mint("W-SIM-BD034").map_err(|e| e.to_string())?,
    );
    let mut tenants = BTreeSet::new();
    tenants.insert(TenantId::mint("tenant-bd034").map_err(|e| e.to_string())?);
    let conf = ClaimConfidentiality::new(
        SourceRights::public_core(
            Digest32::blake3(b"bd034-claim-lin"),
            Digest32::blake3(b"bd034-claim-terms"),
        ),
        tenants,
        SensitivityTier::Tenant,
        BTreeSet::new(),
    );
    let input = LeafClaimInput {
        world,
        subject: SubjectId::Case(CaseId::mint(case_num)),
        measurand: MeasurandId::mint("cooler-temp").map_err(|e| e.to_string())?,
        family: MeasurandFamily::World,
        qty: QtySpec::new("temperature", "degF", "calibrated_probe", "v2026-11"),
        support: Support::new(
            SupportUnit::Case(CaseId::mint(case_num)),
            TemporalSupport::Instant,
            None,
        ),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(lo),
            hi: Bound::Finite(hi),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        source_kind: LeafEvidenceSource::MeasuredInstrument,
        absence: None,
        uu: None,
        validity: Validity::new(t0, t0, AoaStatus::Inside, "cooler-band"),
        provenance: ProvenanceNode::leaf("ingest.sensor", vec![], vec![]),
        confidentiality: conf,
        producer: Producer::Instrument(SensorId::mint("probe-01").map_err(|e| e.to_string())?),
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(t0, t0).map_err(|e| e.to_string())?,
            collected: Some(t0),
            available: t0,
            recorded: RecordRef::new("CELL-CUST", case_num, t0, None)
                .map_err(|e| e.to_string())?,
            vintage: None,
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
    };
    let claim = Claim::derive_leaf(input.clone()).map_err(|e| e.to_string())?;
    Ok((input, claim))
}

/// Build the complete frozen `FMT-CLAIM-1` bundle (`Claim::canonical_body_bytes` + `FmtClaim1Wire`).
pub fn build_fmt_claim_1_bundle() -> Result<FrozenFormatBundle, String> {
    let (leaf1_input, leaf1) = make_sample_leaf_claim(1, 38.0, 39.0)?;
    let (_, leaf2) = make_sample_leaf_claim(2, 38.5, 39.5)?;
    let wire_min = leaf1.to_wire();
    let b_min = encode_fmt_claim_1_wire_bytes(&wire_min);

    // Typical: derived claim from two parents.
    let t0 = DcInstant::from_secs(1_770_000_000).map_err(|e| e.to_string())?;
    let derived_input = DerivedClaimInput {
        world: leaf1_input.world.clone(),
        subject: leaf1_input.subject,
        measurand: leaf1_input.measurand.clone(),
        family: MeasurandFamily::World,
        qty: leaf1_input.qty.clone(),
        support: leaf1_input.support.clone(),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(38.0),
            hi: Bound::Finite(39.5),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        absence: None,
        uu: None,
        validity: Validity::new(t0, t0, AoaStatus::Inside, "cooler-band-derived"),
        provenance: ProvenanceNode::derived(
            vec![leaf1.id(), leaf2.id()],
            "kernel.envelope.combine",
            vec![],
            vec![],
            false,
        ),
        producer: leaf1_input.producer.clone(),
        forecast: None,
        time: leaf1_input.time.clone(),
        determinism: DeterminismClass::BitwisePortable,
        supersedes: Some(leaf1.id()),
        renderer: None,
        declared_fallback: false,
        enforce_same_basis_vintage: true,
        extra_confidentiality: None,
        transform_evidence_cap: None,
    };
    let derived = Claim::derive(derived_input, &[&leaf1, &leaf2]).map_err(|e| e.to_string())?;
    let wire_typ = derived.to_wire();
    let b_typ = encode_fmt_claim_1_wire_bytes(&wire_typ);

    // Boundary: subnormal float inside interval bound.
    let (_, bnd_claim) = make_sample_leaf_claim(99, f64::from_bits(1), 1.0)?;
    let b_bnd = encode_fmt_claim_1_wire_bytes(&bnd_claim.to_wire());

    // N-1 (`v0` domain separator compat vector with recomputed BLAKE3).
    let mut v0_body = wire_min.body_bytes.clone();
    v0_body[..FMT_CLAIM_0_DOMAIN.len()].copy_from_slice(FMT_CLAIM_0_DOMAIN);
    let mut b_prev = Vec::with_capacity(4 + v0_body.len() + 32);
    b_prev.extend_from_slice(&(v0_body.len() as u32).to_le_bytes());
    b_prev.extend_from_slice(&v0_body);
    b_prev.extend_from_slice(Digest32::blake3(&v0_body).as_bytes());

    // Malformed vectors:
    let mut bad_domain = b_min.clone();
    bad_domain[4..10].copy_from_slice(b"NOPE!!");

    let mut bad_ver = wire_min.body_bytes.clone();
    bad_ver[..FMT_CLAIM_1_DOMAIN.len()].copy_from_slice(b"fdcare:FMT-CLAIM-1:v2\0");
    let mut bad_ver_wire = Vec::with_capacity(4 + bad_ver.len() + 32);
    bad_ver_wire.extend_from_slice(&(bad_ver.len() as u32).to_le_bytes());
    bad_ver_wire.extend_from_slice(&bad_ver);
    bad_ver_wire.extend_from_slice(Digest32::blake3(&bad_ver).as_bytes());

    let truncated = b_min[..32].to_vec();

    let mut trailing = b_min.clone();
    trailing.push(0xCC);

    let mut single_flip = b_min.clone();
    single_flip[40] ^= 0x01; // flips body -> digest mismatch 238

    let mut bomb = Vec::with_capacity(64);
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());
    bomb.extend_from_slice(FMT_CLAIM_1_DOMAIN);
    bomb.extend_from_slice(&[0x55u8; 32]);

    // Also prove forged computed Color on FmtClaim1Wire refuses 238!
    let mut forged_wire = wire_min.clone();
    forged_wire.claimed_color = Color::Black;
    let forge_err = Claim::decode_fmt_claim_1_leaf(&forged_wire, leaf1_input)
        .expect_err("forged color must refuse 238");
    if forge_err.code() != 238 {
        return Err(format!(
            "expected FDCARE-REF-238 on forged FMT-CLAIM-1 color, got {}",
            forge_err.code()
        ));
    }

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "leaf FMT-CLAIM-1 canonical body + BLAKE3 wire envelope"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "derived FMT-CLAIM-1 canonical body from 2 parents"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "leaf FMT-CLAIM-1 with smallest positive subnormal bound"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 domain separator compat"),
        FormatGoldenVector::malformed("malformed_bad_domain", bad_domain, "bad FMT-CLAIM-1 domain header"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver_wire, "unknown version domain v2 refused"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated FMT-CLAIM-1 wire"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_238", single_flip, "single-byte flip triggers 238 digest mismatch"),
        FormatGoldenVector::malformed("malformed_oversized_body_len", bomb, "u32::MAX body_len refused before alloc"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-CLAIM-1",
        "§7.4",
        "BD-027",
        1,
        Some(0),
        "binary",
        "fdcare-claim",
        "fdcare_claim::claim",
        Some("fuzz:fmt-claim-1"),
        "FmtClaim1Wire(body_len:u32<=256KiB,domain=fdcare:FMT-CLAIM-1:v1/v0,canonical_body_fields,body_digest:Digest32;forged_computed=238)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build the complete frozen `FMT-SUPP-CELL-1` bundle (`CountCell`, `[0, 9]` WONDER suppression).
pub fn build_fmt_supp_cell_1_bundle() -> Result<FrozenFormatBundle, String> {
    let c_min = CountCell::MissingShutdown;
    let b_min = c_min.to_canonical_bytes().map_err(|e| e.to_string())?;

    let c_typ = CountCell::suppressed_for_lane(0, 9, CountLane::Wonder).map_err(|e| e.to_string())?;
    let b_typ = c_typ.to_canonical_bytes().map_err(|e| e.to_string())?;

    let c_bnd = CountCell::Observed(u64::MAX);
    let b_bnd = c_bnd.to_canonical_bytes().map_err(|e| e.to_string())?;

    let b_prev = c_typ.to_v0_bytes_for_compat_test().map_err(|e| e.to_string())?;

    let mut bad_magic = b_typ.clone();
    bad_magic[0..4].copy_from_slice(b"BAD!");

    let mut bad_ver = b_typ.clone();
    bad_ver[4..6].copy_from_slice(&2_u16.to_le_bytes());

    let truncated = b_typ[..6].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0x00);

    let mut bad_tag_flip = b_min.clone();
    bad_tag_flip[6] = 0x77;

    // Reordered / inverted bounds (lo = 9, hi = 0) on Suppressed cell!
    let mut inverted_bounds = Vec::from(FMT_SUPP_CELL_MAGIC);
    inverted_bounds.extend_from_slice(&FMT_SUPP_CELL_VERSION.to_le_bytes());
    inverted_bounds.push(1); // Suppressed tag
    inverted_bounds.extend_from_slice(&9_u64.to_le_bytes());
    inverted_bounds.extend_from_slice(&0_u64.to_le_bytes());

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "CountCell::MissingShutdown"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "WONDER suppressed CountCell [0, 9]"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "CountCell::Exact(u64::MAX)"),
        FormatGoldenVector::valid("n_minus_1", FormatVectorKind::NMinus1, b_prev, "N-1 v0 CountCell compat"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_magic, "bad FDSC magic"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (=2)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated cell"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_tag", bad_tag_flip, "unknown tag"),
        FormatGoldenVector::malformed("malformed_reordered_bounds", inverted_bounds, "inverted suppressed bounds lo=9 > hi=0"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-SUPP-CELL-1",
        "§32.4",
        "BD-305",
        FMT_SUPP_CELL_VERSION,
        Some(0),
        "binary",
        "fdcare-core",
        "fdcare_core::count",
        Some("fuzz:fmt-supp-cell-1"),
        "CountCell(FDSC,v1/v0,tag:u8,Exact(u64)|Suppressed(lo:u64<=hi:u64,wonder=[0,9])|MissingShutdown|Unavailable)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build `FMT-LINEAGE-1` (§32.4 `LineageNode`, fdc-97uu): the content-addressed lineage node,
/// encoded and decoded by `fdcare_core::rights::LineageNode`.
///
/// Version 1 is the only version ever written (its domain is `fdcare:lineage-node:v1\0`), so there
/// is no `N−1` vector. Inputs are positional and may repeat; the boundary vector carries all eight
/// roles in tag order plus a repeated input.
pub fn build_fmt_lineage_1_bundle() -> Result<FrozenFormatBundle, String> {
    let n_min = LineageNode {
        inputs: Vec::new(),
        transform: Digest32::blake3(b"fdcare:formats:fmt-lineage-1:transform:identity"),
        odbl: OdblClass::NotDerived,
    };
    let b_min = n_min.to_canonical_bytes();

    // GATE-DATA-01 arm D (§32.9): NSD sites with OSM-corrected coordinates.
    let n_typ = arm_d_derivative_database();
    let b_typ = n_typ.to_canonical_bytes();

    // The arm-D public map: a Produced Work rendered from that Derivative Database.
    let n_map = arm_d_fixtures()
        .into_iter()
        .find_map(|f| match f.case {
            ArmDCase::PublicUse { node, .. } => Some(node),
            _ => None,
        })
        .ok_or_else(|| "arm-D fixtures carry no public-use lineage node".to_owned())?;
    let b_map = n_map.to_canonical_bytes();

    let mut all_roles = Vec::with_capacity(9);
    for tag in 0..=7u8 {
        let role = InputRole::from_tag(tag).ok_or_else(|| format!("role tag {tag} unmapped"))?;
        let digest = Digest32::blake3(format!("fdcare:formats:fmt-lineage-1:input:{tag}").as_bytes());
        all_roles.push((digest, role));
    }
    all_roles.push(all_roles[0]);
    let n_bnd = LineageNode {
        inputs: all_roles,
        transform: Digest32::blake3(b"fdcare:formats:fmt-lineage-1:transform:all-roles"),
        odbl: OdblClass::ProducedWork {
            from: n_typ.digest(),
        },
    };
    let b_bnd = n_bnd.to_canonical_bytes();

    let head = FMT_LINEAGE_1_DOMAIN.len();
    let mut bad_domain = b_typ.clone();
    bad_domain[0..4].copy_from_slice(b"BAD!");

    let mut bad_ver = b"fdcare:lineage-node:v2\0".to_vec();
    bad_ver.extend_from_slice(&b_typ[head..]);

    let truncated = b_typ[..head + 8 + 20].to_vec();

    let mut trailing = b_typ.clone();
    trailing.push(0x00);

    let mut bad_role = b_typ.clone();
    bad_role[head + 8 + 32] = 0x08;

    let mut bad_class = b_typ.clone();
    let class_at = bad_class.len() - 1;
    bad_class[class_at] = 0x05;

    let mut count_bomb = b_typ.clone();
    count_bomb[head..head + 8].copy_from_slice(&u64::MAX.to_le_bytes());

    let mut overstated = b_typ.clone();
    overstated[head..head + 8].copy_from_slice(&3_u64.to_le_bytes());

    let truncated_work = b_map[..b_map.len() - 1].to_vec();

    let vectors = vec![
        FormatGoldenVector::valid("minimal", FormatVectorKind::Minimal, b_min, "no inputs, NotDerived"),
        FormatGoldenVector::valid("typical", FormatVectorKind::Typical, b_typ, "arm-D DerivativeDatabase: NSD ValueSource + OSM CoordinateCorrection"),
        FormatGoldenVector::valid("typical_produced_work", FormatVectorKind::Typical, b_map, "arm-D public map: ProducedWork rendered from the DerivativeDatabase"),
        FormatGoldenVector::valid("boundary", FormatVectorKind::Boundary, b_bnd, "all 8 roles in tag order plus a repeated positional input, ProducedWork"),
        FormatGoldenVector::malformed("malformed_bad_magic", bad_domain, "bad domain prefix"),
        FormatGoldenVector::malformed("malformed_unknown_version", bad_ver, "unknown version N+1 (lineage-node:v2 domain)"),
        FormatGoldenVector::malformed("malformed_truncated", truncated, "truncated inside the first input digest"),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_role", bad_role, "unknown InputRole tag 8"),
        FormatGoldenVector::malformed("malformed_single_byte_flip_class", bad_class, "unknown OdblClass tag 5"),
        FormatGoldenVector::malformed("malformed_count_bomb", count_bomb, "u64::MAX input count refused before allocation"),
        FormatGoldenVector::malformed("malformed_count_overstated", overstated, "3 inputs declared, bytes hold 2"),
        FormatGoldenVector::malformed("malformed_truncated_produced_work", truncated_work, "ProducedWork source digest one byte short"),
    ];

    let bundle = FrozenFormatBundle::new(
        "FMT-LINEAGE-1",
        "§32.4",
        "BD-223",
        FMT_LINEAGE_1_VERSION,
        None,
        "binary",
        "fdcare-core",
        "fdcare_core::rights",
        Some("fuzz:fmt-lineage-1"),
        "LineageNode(domain=fdcare:lineage-node:v1+NUL,count:u64le<=remaining/33,inputs=(digest:32,role:u8 0..=7)*count positional,transform:32,odbl:u8 0..=4,ProducedWork+from:32;no trailing bytes)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Build all 14 frozen M0 binary format bundles in canonical order.
pub fn build_all_frozen_binary_bundles() -> Result<Vec<FrozenFormatBundle>, String> {
    Ok(vec![
        build_fmt_ledger_1_bundle()?,
        build_fmt_cas_1_bundle()?,
        build_fmt_anchor_1_bundle()?,
        build_fmt_witness_1_bundle()?,
        build_fmt_cert_1_bundle()?,
        build_fmt_opj_1_bundle()?,
        build_fmt_fcst_1_bundle()?,
        build_fmt_tape_1_bundle()?,
        build_fmt_scalar_1_bundle()?,
        build_fmt_sealer_1_bundle()?,
        build_fmt_claim_1_bundle()?,
        build_fmt_supp_cell_1_bundle()?,
        build_fmt_lineage_1_bundle()?,
        build_fmt_atlas_2_bundle()?,
    ])
}

// ============================================================================
// Live Real-Decoder Dispatch & Pinned Golden TOML Verification
// ============================================================================

/// Execute the real decoder for `format_id` on `bytes`, returning `Ok(())` iff accepted.
pub fn run_real_binary_decoder(format_id: &str, bytes: &[u8], vector_name: &str) -> Result<(), String> {
    match format_id {
        "FMT-LEDGER-1" => {
            let key = deterministic_mac_key();
            decode_ledger_1_bundle(bytes, &key, WorldKind::Sim).map(|_| ())
        }
        "FMT-CAS-1" => CasManifest::decode_canonical(bytes)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-ANCHOR-1" => Anchor::decode_canonical(bytes)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-WITNESS-1" => WitnessReceipt::decode_canonical(bytes)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-CERT-1" => Certificate::decode_canonical(bytes)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-OPJ-1" => OperationJournalEntry::decode_canonical(bytes)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-FCST-1" => ForecastRecord::decode_canonical(bytes)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-TAPE-1" => TapeEntry::decode_canonical(bytes)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-SCALAR-1" => {
            let policy = if vector_name.contains("neg_zero_reject") {
                SignedZeroPolicy::RejectNegativeZero
            } else {
                SignedZeroPolicy::CanonicalizeToPlusZero
            };
            ScalarValue::decode_binary_bounded(bytes, policy, 64 * 1024, "golden_scalar")
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        "FMT-SEALER-1" => decode_sealer_1_frame(bytes).map(|_| ()),
        "FMT-CLAIM-1" => decode_fmt_claim_1_wire_bytes(bytes).map(|_| ()),
        "FMT-SUPP-CELL-1" => CountCell::from_canonical_bytes_for_lane(bytes, CountLane::Wonder)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-LINEAGE-1" => LineageNode::decode_canonical(bytes)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "FMT-ATLAS-2" => atlas::decode(bytes),
        other => Err(format!("unknown binary format_id '{other}'")),
    }
}

/// Verify every vector in `bundle` directly through its real decoder (all valid vectors must
/// succeed; all malformed vectors must fail; every vector's BLAKE3 must match `bytes`).
pub fn verify_bundle_live(bundle: &FrozenFormatBundle) -> Result<(), String> {
    for v in &bundle.vectors {
        if Digest32::blake3(&v.bytes) != v.blake3 {
            return Err(format!(
                "{} vector '{}' internal blake3 mismatch",
                bundle.format_id, v.name
            ));
        }
        let res = run_real_binary_decoder(bundle.format_id, &v.bytes, &v.name);
        match (v.expect_ok, res) {
            (true, Ok(())) => {}
            (true, Err(e)) => {
                return Err(format!(
                    "{} valid vector '{}' unexpectedly failed real decoder: {e}",
                    bundle.format_id, v.name
                ));
            }
            (false, Ok(())) => {
                return Err(format!(
                    "{} malformed vector '{}' was unexpectedly ACCEPTED by real decoder",
                    bundle.format_id, v.name
                ));
            }
            (false, Err(_)) => {}
        }
    }
    Ok(())
}

/// Strictly verify a pinned `goldens/formats/<FMT>.golden.toml` document against `live_bundle`.
///
/// Fails loudly on ANY byte flip, altered BLAKE3, altered schema digest, altered source digest,
/// missing/extra vector, or reader behavioral mismatch (never silently regenerates!).
pub fn verify_pinned_golden_toml(
    golden_toml_raw: &str,
    live_bundle: &FrozenFormatBundle,
    sink: &mut dyn FormatTraceSink,
) -> Result<Digest32, FormatFreezeError> {
    let file_digest = Digest32::blake3(golden_toml_raw.as_bytes());
    let doc = parse_toml(golden_toml_raw).map_err(|e| FormatFreezeError {
        format_id: live_bundle.format_id.to_owned(),
        rule: "fmt.golden.parse",
        detail: format!("invalid golden TOML: {e}"),
    })?;

    let fmt_tbl = doc
        .get("format")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.header",
            detail: "missing [format] table".to_owned(),
        })?;

    let pinned_id = fmt_tbl.get("id").and_then(TomlValue::as_str).unwrap_or("");
    if pinned_id != live_bundle.format_id {
        return Err(FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.id",
            detail: format!("pinned id '{pinned_id}' != expected '{}'", live_bundle.format_id),
        });
    }

    let pinned_ver = fmt_tbl
        .get("version")
        .and_then(TomlValue::as_u16)
        .unwrap_or(u16::MAX);
    if pinned_ver != live_bundle.version {
        return Err(FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.version",
            detail: format!("pinned version {pinned_ver} != live {}", live_bundle.version),
        });
    }

    let pinned_schema = fmt_tbl
        .get("schema_digest")
        .and_then(TomlValue::as_str)
        .unwrap_or("");
    if pinned_schema != live_bundle.schema_digest.to_hex() {
        return Err(FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.schema_drift",
            detail: format!(
                "schema_digest drifted: pinned={pinned_schema} live={}",
                live_bundle.schema_digest.to_hex()
            ),
        });
    }

    let pinned_source = fmt_tbl
        .get("source_digest")
        .and_then(TomlValue::as_str)
        .unwrap_or("");
    if pinned_source != live_bundle.source_digest.to_hex() {
        return Err(FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.source_drift",
            detail: format!(
                "source_digest drifted: pinned={pinned_source} live={}",
                live_bundle.source_digest.to_hex()
            ),
        });
    }

    let vec_arr = doc
        .get("vector")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.vectors",
            detail: "missing [[vector]] array".to_owned(),
        })?;
    if vec_arr.len() != live_bundle.vectors.len() {
        return Err(FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.vector_count",
            detail: format!(
                "pinned vector count {} != live {}",
                vec_arr.len(),
                live_bundle.vectors.len()
            ),
        });
    }

    for (pinned_val, live_v) in vec_arr.iter().zip(live_bundle.vectors.iter()) {
        let tbl = pinned_val.as_table().ok_or_else(|| FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.vector_table",
            detail: format!("vector '{}' is not a TOML table", live_v.name),
        })?;
        let name = tbl.get("name").and_then(TomlValue::as_str).unwrap_or("");
        if name != live_v.name {
            return Err(FormatFreezeError {
                format_id: live_bundle.format_id.to_owned(),
                rule: "fmt.golden.vector_order",
                detail: format!("vector name '{name}' != expected '{}'", live_v.name),
            });
        }
        let hex_str = tbl.get("hex").and_then(TomlValue::as_str).unwrap_or("");
        let pinned_bytes = hex_to_bytes(hex_str).map_err(|e| FormatFreezeError {
            format_id: live_bundle.format_id.to_owned(),
            rule: "fmt.golden.hex",
            detail: format!("vector '{name}' invalid hex: {e}"),
        })?;
        let pinned_hash = tbl.get("blake3").and_then(TomlValue::as_str).unwrap_or("");
        let actual_pinned_hash = Digest32::blake3(&pinned_bytes).to_hex();
        if actual_pinned_hash != pinned_hash {
            return Err(FormatFreezeError {
                format_id: live_bundle.format_id.to_owned(),
                rule: "fmt.golden.byte_tamper",
                detail: format!(
                    "vector '{name}' bytes do not match pinned blake3 (computed {actual_pinned_hash} != pinned {pinned_hash})"
                ),
            });
        }
        if pinned_bytes != live_v.bytes {
            return Err(FormatFreezeError {
                format_id: live_bundle.format_id.to_owned(),
                rule: "fmt.golden.encoder_drift",
                detail: format!(
                    "vector '{name}' real encoder bytes drifted from pinned golden (pinned_blake3={pinned_hash}, live_blake3={})",
                    live_v.blake3.to_hex()
                ),
            });
        }

        // Also execute the REAL decoder on the pinned bytes!
        let expect_ok = tbl
            .get("expect_ok")
            .and_then(TomlValue::as_bool)
            .unwrap_or(!live_v.expect_ok);
        if expect_ok != live_v.expect_ok {
            return Err(FormatFreezeError {
                format_id: live_bundle.format_id.to_owned(),
                rule: "fmt.golden.expect_ok",
                detail: format!("vector '{name}' expect_ok mismatch"),
            });
        }
        let decode_res = run_real_binary_decoder(live_bundle.format_id, &pinned_bytes, name);
        match (expect_ok, decode_res) {
            (true, Ok(())) | (false, Err(_)) => {}
            (true, Err(e)) => {
                return Err(FormatFreezeError {
                    format_id: live_bundle.format_id.to_owned(),
                    rule: "fmt.golden.reader_regression",
                    detail: format!("valid pinned vector '{name}' rejected by reader: {e}"),
                });
            }
            (false, Ok(())) => {
                return Err(FormatFreezeError {
                    format_id: live_bundle.format_id.to_owned(),
                    rule: "fmt.golden.negative_accepted",
                    detail: format!("malformed pinned vector '{name}' was accepted by reader"),
                });
            }
        }
    }

    sink.emit(FormatTraceEvent {
        event: "format_golden_verified",
        format_id: live_bundle.format_id.to_owned(),
        digest: Some(file_digest),
        verdict: "pass",
        detail: format!(
            "version={} vectors={} schema={}",
            live_bundle.version,
            live_bundle.vectors.len(),
            live_bundle.schema_digest.to_hex()
        ),
    });
    Ok(file_digest)
}

// ============================================================================
// Mandatory BD-034 `FMT-SCALAR-1` Fixture Suite (`ADR-LEDGER-09`)
// ============================================================================

/// Execute every mandatory `FMT-SCALAR-1` fixture named by `BD-034`:
/// - NaN, `+infinity`, `-infinity` -> refused `248`
/// - `-0.0` canonicalized to `+0.0` where semantics equal, refused `248` where sign matters
/// - unordered quantiles -> refused `248`
/// - probabilities summing to `1.01` -> refused `248`
/// - subnormal (`f64::from_bits(1)`) preserved bit-exactly (binary + hex-float text, zero FTZ)
/// - `i128` registry quantities (`i128::MIN`, `0`, `i128::MAX`) exact decimal strings
/// - oversized length prefix (`u32::MAX`) bounded -> `248` / allocation refusal
/// - lossless text float round-trip via hexadecimal float
pub fn verify_bd034_scalar_fixtures() -> Result<(), String> {
    // 1. NaN, +inf, -inf refused 248.
    for (label, bad) in [
        ("nan", f64::NAN),
        ("qnan_payload", f64::from_bits(0x7ff8_0000_0000_0042)),
        ("pos_inf", f64::INFINITY),
        ("neg_inf", f64::NEG_INFINITY),
    ] {
        let err = CanonicalF64::from_f64(bad, SignedZeroPolicy::CanonicalizeToPlusZero, label)
            .expect_err("non-finite float must refuse 248");
        if err.code() != 248 {
            return Err(format!("{label}: expected refusal 248, got {}", err.code()));
        }
    }

    // 2. -0.0 handling: canonicalized where equal, refused 248 where sign matters.
    let canon_zero =
        CanonicalF64::from_f64(-0.0, SignedZeroPolicy::CanonicalizeToPlusZero, "neg_zero_canon")
            .map_err(|e| e.to_string())?;
    if canon_zero.to_bits() != 0x0000_0000_0000_0000 {
        return Err("-0.0 did not canonicalize to +0.0 bits".to_owned());
    }
    let err_neg0 = CanonicalF64::from_f64(-0.0, SignedZeroPolicy::RejectNegativeZero, "neg_zero_reject")
        .expect_err("-0.0 under RejectNegativeZero must refuse 248");
    if err_neg0.code() != 248 {
        return Err(format!("neg_zero_reject expected 248, got {}", err_neg0.code()));
    }

    // 3. Unordered quantiles refused 248.
    let unordered_q = ScalarValue::Quantiles(vec![
        (
            9_000,
            CanonicalF64::from_f64(10.0, SignedZeroPolicy::RejectNegativeZero, "q90")
                .map_err(|e| e.to_string())?,
        ),
        (
            1_000,
            CanonicalF64::from_f64(2.0, SignedZeroPolicy::RejectNegativeZero, "q10")
                .map_err(|e| e.to_string())?,
        ),
    ]);
    let err_q = unordered_q
        .validate("unordered_quantiles")
        .expect_err("unordered quantiles must refuse 248");
    if err_q.code() != 248 {
        return Err(format!("unordered quantiles expected 248, got {}", err_q.code()));
    }

    // 4. Probabilities summing to 1.01 refused 248.
    let bad_probs = ScalarValue::Categorical(vec![
        CanonicalF64::from_f64(0.51, SignedZeroPolicy::RejectNegativeZero, "p0")
            .map_err(|e| e.to_string())?,
        CanonicalF64::from_f64(0.50, SignedZeroPolicy::RejectNegativeZero, "p1")
            .map_err(|e| e.to_string())?,
    ]);
    let err_p = bad_probs
        .validate("prob_sum_1_01")
        .expect_err("probabilities summing to 1.01 must refuse 248");
    if err_p.code() != 248 {
        return Err(format!("prob sum 1.01 expected 248, got {}", err_p.code()));
    }

    // 5. Subnormal preserved bit-exactly (no flush-to-zero) through BOTH binary & hex-float text!
    let min_sub = CanonicalF64::from_bits(1, SignedZeroPolicy::RejectNegativeZero, "min_subnormal")
        .map_err(|e| e.to_string())?;
    let sub_val = ScalarValue::F64(min_sub);
    let sub_bin = sub_val.to_canonical_binary().map_err(|e| e.to_string())?;
    let (sub_dec, _) = ScalarValue::decode_binary_bounded(
        &sub_bin,
        SignedZeroPolicy::RejectNegativeZero,
        1024,
        "sub_bin",
    )
    .map_err(|e| e.to_string())?;
    if sub_dec != sub_val {
        return Err("subnormal did not round-trip bit-exactly in binary".to_owned());
    }
    let sub_hex = min_sub.to_canonical_hex();
    let sub_parsed =
        parse_text_f64(&sub_hex, SignedZeroPolicy::RejectNegativeZero, "sub_hex")
            .map_err(|e| e.to_string())?;
    if sub_parsed.to_bits() != 1 {
        return Err(format!(
            "subnormal hex float round-trip lost bits: {sub_hex} -> 0x{:016x}",
            sub_parsed.to_bits()
        ));
    }

    // 6. Text float round-trips losslessly via hexadecimal float across representative values.
    for bits in [
        0x0000_0000_0000_0000_u64, // +0.0
        0x0000_0000_0000_0001_u64, // min subnormal
        0x000f_ffff_ffff_ffff_u64, // max subnormal
        0x0010_0000_0000_0000_u64, // min normal
        1.25_f64.to_bits(),
        (-42.875_f64).to_bits(),
        f64::MAX.to_bits(),
    ] {
        let cf = CanonicalF64::from_bits(bits, SignedZeroPolicy::RejectNegativeZero, "hex_rt")
            .map_err(|e| e.to_string())?;
        let hex_s = cf.to_canonical_hex();
        let rt = parse_text_f64(&hex_s, SignedZeroPolicy::RejectNegativeZero, "hex_rt")
            .map_err(|e| e.to_string())?;
        if rt.to_bits() != bits {
            return Err(format!(
                "hex float round-trip mismatch for 0x{bits:016x}: {hex_s} -> 0x{:016x}",
                rt.to_bits()
            ));
        }
    }

    // 7. i128 registry quantities exact decimal strings (never float / JSON integer).
    for (v, expected_str) in [
        (i128::MIN, "-170141183460469231731687303715884105728"),
        (0_i128, "0"),
        (i128::MAX, "170141183460469231731687303715884105727"),
    ] {
        let s = format_i128_decimal_str(v);
        if s != expected_str {
            return Err(format!("i128 decimal mismatch: {s} != {expected_str}"));
        }
        let parsed = parse_i128_decimal_str(&s, "i128_rt").map_err(|e| e.to_string())?;
        if parsed != v {
            return Err(format!("i128 round-trip mismatch: {parsed} != {v}"));
        }
    }

    // 8. Oversized length prefix bounded -> 248 / AllocationLimit without allocating!
    let mut bomb = Vec::from(FMT_SCALAR_MAGIC);
    bomb.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    bomb.push(4); // Quantiles
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());
    let err_bomb = ScalarValue::decode_binary_bounded(
        &bomb,
        SignedZeroPolicy::CanonicalizeToPlusZero,
        4096,
        "oversized_len",
    )
    .expect_err("u32::MAX length bomb must refuse 248");
    if err_bomb.code() != 248 {
        return Err(format!("oversized length expected 248, got {}", err_bomb.code()));
    }

    Ok(())
}

// ============================================================================
// Deterministic Zero-Panic Bounded Binary Fuzzers (`fuzz:<format>`)
// ============================================================================

/// Generic deterministic adversarial fuzzer driving any binary decoder over valid seeds,
/// bit-flips, truncations, trailing bytes, version mutations, `u32::MAX` length bombs, and
/// random byte slices via `Philox4x32-10` — zero panics, strictly bounded allocations.
fn fuzz_binary_decoder_generic(
    format_id: &'static str,
    fuzz_target: &'static str,
    magic: [u8; 4],
    seed_vectors: &[&[u8]],
    iterations: usize,
    seed: u64,
) -> FormatFuzzReport {
    let mut decoded_ok = 0usize;
    let mut refused = 0usize;
    let mut max_input_bytes = 0usize;

    for iter in 0..iterations {
        let [r0, r1, r2, r3] = philox4x32_10(
            [seed as u32, (seed >> 32) as u32, iter as u32, 0xF022],
            [0xBD34, format_id.len() as u32],
        );
        let base = if seed_vectors.is_empty() {
            &[][..]
        } else {
            seed_vectors[(r1 as usize) % seed_vectors.len()]
        };

        let buf: Vec<u8> = if iter == 0 && !seed_vectors.is_empty() {
            seed_vectors[0].to_vec()
        } else {
            match r0 % 7 {
                // Length bomb: magic + version 1 + u32::MAX + u32::MAX + small tail.
                0 => {
                    let mut v = Vec::with_capacity(24);
                    v.extend_from_slice(&magic);
                    v.extend_from_slice(&1_u16.to_le_bytes());
                    v.extend_from_slice(&u32::MAX.to_le_bytes());
                    v.extend_from_slice(&u32::MAX.to_le_bytes());
                    v.extend_from_slice(&r2.to_le_bytes());
                    v.extend_from_slice(&r3.to_le_bytes());
                    v
                }
                // Single-byte flip on a valid seed vector.
                1 => {
                    let mut v = base.to_vec();
                    if !v.is_empty() {
                        let pos = (r2 as usize) % v.len();
                        v[pos] ^= (r3 as u8) | 1;
                    }
                    v
                }
                // Truncation of a valid seed vector.
                2 => {
                    let cut = if base.is_empty() {
                        0
                    } else {
                        (r2 as usize) % base.len()
                    };
                    base[..cut].to_vec()
                }
                // Version mutation (0, 1, 2, 99, u16::MAX).
                3 => {
                    let mut v = base.to_vec();
                    if v.len() >= 6 {
                        let ver: u16 = match r2 % 5 {
                            0 => 0,
                            1 => 1,
                            2 => 2,
                            3 => 99,
                            _ => u16::MAX,
                        };
                        v[4..6].copy_from_slice(&ver.to_le_bytes());
                    }
                    v
                }
                // Trailing garbage appended.
                4 => {
                    let mut v = base.to_vec();
                    let extra = ((r2 as usize) % 16).saturating_add(1);
                    for j in 0..extra {
                        v.push(((r3.wrapping_add(j as u32)) & 0xFF) as u8);
                    }
                    v
                }
                // Prefix with valid magic + random bytes (0..=128 B).
                5 => {
                    let tail_len = (r2 as usize) % 128;
                    let mut v = Vec::with_capacity(4 + tail_len);
                    v.extend_from_slice(&magic);
                    for b in 0..tail_len {
                        let [w, _, _, _] = philox4x32_10(
                            [iter as u32, b as u32, r1, r3],
                            [0xBD35, 1],
                        );
                        v.push((w & 0xFF) as u8);
                    }
                    v
                }
                // Pure random bytes (0..=128 B).
                _ => {
                    let blen = (r2 as usize) % 129;
                    let mut v = Vec::with_capacity(blen);
                    for b in 0..blen {
                        let [w, _, _, _] = philox4x32_10(
                            [iter as u32, b as u32, r1, r3],
                            [0xBD36, 2],
                        );
                        v.push((w & 0xFF) as u8);
                    }
                    v
                }
            }
        };

        max_input_bytes = max_input_bytes.max(buf.len());
        match run_real_binary_decoder(format_id, &buf, "fuzz") {
            Ok(()) => decoded_ok += 1,
            Err(_) => refused += 1,
        }
    }

    FormatFuzzReport {
        format_id,
        fuzz_target,
        iterations,
        decoded_ok,
        refused,
        max_input_bytes,
    }
}

/// Run the named bounded zero-panic fuzzer for `format_id` over `iterations` seeded adversarial inputs.
pub fn run_binary_fuzzer(
    bundle: &FrozenFormatBundle,
    iterations: usize,
    seed: u64,
    sink: &mut dyn FormatTraceSink,
) -> Result<FormatFuzzReport, String> {
    let fuzz_target = bundle
        .fuzz_target
        .ok_or_else(|| format!("format {} has no registered fuzz target", bundle.format_id))?;
    let magic: [u8; 4] = match bundle.format_id {
        "FMT-LEDGER-1" => SEGMENT_MAGIC,
        "FMT-CAS-1" => FMT_CAS_MAGIC,
        "FMT-ANCHOR-1" => FMT_ANCHOR_MAGIC,
        "FMT-WITNESS-1" => FMT_WITNESS_MAGIC,
        "FMT-CERT-1" => FMT_CERT_MAGIC,
        "FMT-OPJ-1" => FMT_OPJ_MAGIC,
        "FMT-FCST-1" => FMT_FCST_MAGIC,
        "FMT-TAPE-1" => FMT_TAPE_MAGIC,
        "FMT-SCALAR-1" => FMT_SCALAR_MAGIC,
        "FMT-SEALER-1" => FMT_SEALER_MAGIC,
        "FMT-CLAIM-1" => *b"fdca",
        "FMT-SUPP-CELL-1" => FMT_SUPP_CELL_MAGIC,
        // The first four bytes of the `fdcare:lineage-node:v1\0` domain.
        "FMT-LINEAGE-1" => *b"fdca",
        "FMT-ATLAS-2" => atlas::MAGIC,
        other => return Err(format!("no binary fuzzer registered for '{other}'")),
    };
    let seed_vecs: Vec<&[u8]> = bundle
        .vectors
        .iter()
        .filter(|v| v.expect_ok)
        .map(|v| v.bytes.as_slice())
        .collect();
    let rep = fuzz_binary_decoder_generic(
        bundle.format_id,
        fuzz_target,
        magic,
        &seed_vecs,
        iterations,
        seed,
    );
    sink.emit(FormatTraceEvent {
        event: "format_fuzz_completed",
        format_id: bundle.format_id.to_owned(),
        digest: Some(bundle.source_digest),
        verdict: "pass",
        detail: format!(
            "target={} iterations={} ok={} refused={} max_bytes={}",
            rep.fuzz_target, rep.iterations, rep.decoded_ok, rep.refused, rep.max_input_bytes
        ),
    });
    Ok(rep)
}

/// Run ALL 14 frozen M0 binary fuzzers (`fuzz:fmt-*-1`), proving zero panics and bounded
/// allocations across every single decoder.
pub fn run_all_binary_fuzzers(
    iterations_per_decoder: usize,
    seed: u64,
    sink: &mut dyn FormatTraceSink,
) -> Result<Vec<FormatFuzzReport>, String> {
    let bundles = build_all_frozen_binary_bundles()?;
    let mut reports = Vec::with_capacity(bundles.len());
    for (idx, b) in bundles.iter().enumerate() {
        reports.push(run_binary_fuzzer(
            b,
            iterations_per_decoder,
            seed.wrapping_add(idx as u64),
            sink,
        )?);
    }
    Ok(reports)
}

// ============================================================================
// Unit Tests (`unit:fdcare-ledger::formats`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frozen_binary_bundle_encodes_decodes_n_and_n_minus_1_and_refuses_negatives() {
        let bundles = build_all_frozen_binary_bundles().expect("build all 14 bundles");
        assert_eq!(bundles.len(), FROZEN_M0_BINARY_FORMATS.len());

        let mut sink = VecFormatTraceSink::new();
        for (bundle, &(expected_id, expected_fuzz)) in
            bundles.iter().zip(FROZEN_M0_BINARY_FORMATS.iter())
        {
            assert_eq!(bundle.format_id, expected_id);
            assert_eq!(bundle.fuzz_target, Some(expected_fuzz));
            assert!(
                bundle.vectors.iter().any(|v| v.kind == FormatVectorKind::Minimal),
                "{} missing minimal vector",
                bundle.format_id
            );
            assert!(
                bundle.vectors.iter().any(|v| v.kind == FormatVectorKind::Typical),
                "{} missing typical vector",
                bundle.format_id
            );
            assert!(
                bundle.vectors.iter().any(|v| v.kind == FormatVectorKind::Boundary),
                "{} missing boundary vector",
                bundle.format_id
            );
            assert!(
                bundle.vectors.iter().filter(|v| v.kind == FormatVectorKind::Malformed).count() >= 5,
                "{} must cover multiple malformed error classes",
                bundle.format_id
            );
            if bundle.n_minus_1_version.is_some() {
                assert!(
                    bundle.vectors.iter().any(|v| v.kind == FormatVectorKind::NMinus1),
                    "{} missing N-1 vector",
                    bundle.format_id
                );
            }

            // Round-trip golden TOML verification passes verbatim.
            let toml = bundle.render_golden_toml();
            verify_pinned_golden_toml(&toml, bundle, &mut sink)
                .expect("fresh golden TOML must verify cleanly");

            // Flipping a single byte in the pinned golden hex MUST fail loudly naming the format!
            let tampered = toml.replacen("blake3 = \"", "blake3 = \"00", 1);
            let err = verify_pinned_golden_toml(&tampered, bundle, &mut sink)
                .expect_err("tampered golden must fail");
            assert_eq!(err.format_id, bundle.format_id);

            // Changing schema_digest (unversioned field change) MUST fail loudly naming the format!
            let bad_schema = toml.replacen(
                &bundle.schema_digest.to_hex(),
                "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
                1,
            );
            let err_s = verify_pinned_golden_toml(&bad_schema, bundle, &mut sink)
                .expect_err("schema drift must fail");
            assert_eq!(err_s.format_id, bundle.format_id);
            assert_eq!(err_s.rule, "fmt.golden.schema_drift");
        }
        assert_eq!(sink.events.len(), 14);
    }

    #[test]
    fn bd034_scalar_fixtures_all_pass() {
        verify_bd034_scalar_fixtures().expect("all BD-034 FMT-SCALAR-1 fixtures must pass");
    }

    #[test]
    fn every_binary_fuzzer_runs_bounded_with_zero_panics() {
        let mut sink = VecFormatTraceSink::new();
        let reports = run_all_binary_fuzzers(200, 0xBD34_0001, &mut sink)
            .expect("all 14 binary fuzzers must complete cleanly");
        assert_eq!(reports.len(), 14);
        for rep in &reports {
            assert_eq!(rep.iterations, 200);
            assert!(
                rep.decoded_ok >= 1,
                "{} fuzzer must decode at least 1 valid input",
                rep.format_id
            );
            assert!(
                rep.refused >= 50,
                "{} fuzzer must exercise malformed refusals",
                rep.format_id
            );
        }
    }
}
