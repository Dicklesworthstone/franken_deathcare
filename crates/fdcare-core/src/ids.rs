//! Opaque identifiers, pseudonymous keys, `AnchorRef`, `TransferReceipt`, and
//! `SubjectId` / `SubjectSpec` (plan §7.4, §9.4–§9.5, §12.4, §30.5).
//!
//! # Layer law (S0)
//!
//! `fdcare-core` is std-only, has zero Cargo dependencies, forbids `unsafe`, and
//! compiles on both `nightly-2026-08-31` and stable `1.100`.
//!
//! # BLAKE3 note
//!
//! Plain BLAKE3 hashing (`Digest32::blake3`) delegates directly to the lifted
//! `fs-blake3` implementation in `fdcare-core::lift::hash` (lift `L-01`,
//! `FD-FSIM-LIFT`). Because `fs-blake3` intentionally exposes plain and
//! derive-key modes without general-purpose `KEYED_HASH` mode,
//! `Digest32::blake3_keyed` uses the in-module pure-Rust `#![forbid(unsafe_code)]`
//! keyed BLAKE3 implementation (verified against official `b3sum --keyed`
//! test vectors).
//!
//! # Invariants enforced here
//!
//! - **INV-ID-1:** No key, id, or subject constructor accepts a decedent or family
//!   name, street address, or day-precision birth date.
//! - **INV-ID-2:** `TenantDecedentKey` crosses tenants only via a complete
//!   `TransferReceipt` (non-empty `UnitHandoff`s, both tag digests non-optional,
//!   distinct opposite-sided custody legs, distinct operators and keys);
//!   `TenantPartyKey` crosses no tenant (`246 KeySpaceMismatch`);
//!   `WorldDecedentKey` is sealer-only and implements none of `Display`, `Debug`,
//!   `Ord`, `PartialOrd`, or `Hash`.
//! - **INV-ID-3:** ODbL-lane joins use opaque `SiteId` / `OriginId` only; no
//!   `osm_id` field or type exists in S0.
//! - **INV-ID-4:** Persistent pseudonymous keys (`TenantDecedentKey`,
//!   `TenantPartyKey`, `RemainsUnitId`, `TagDigest`, `CaseId`) carry the
//!   `ProtectedLabel` marker trait.
//! - **INV-ID-5:** `SubjectSpec::validate` validates kind, cardinality, max bound,
//!   scope, duplicate-free member sets, and recomputed sorted BLAKE3 member digest
//!   (mapping every violation to refusal `341`, exit `7`).

use std::collections::BTreeSet;
use std::fmt;

mod sha256;

/// Maximum length in bytes of any canonical string-backed identifier.
pub const MAX_ID_STR_LEN: usize = 256;

/// Maximum count of entries decoded in one canonical vector (allocation bound, ADR-LEDGER-03).
pub const MAX_CANONICAL_VEC_LEN: usize = 65_536;

/// Canonical magic bytes for `FMT-ANCHOR-1` anchor encoding.
pub const FMT_ANCHOR_MAGIC: [u8; 4] = *b"FDAN";

/// Canonical format version for `FMT-ANCHOR-1`.
pub const FMT_ANCHOR_VERSION: u16 = 1;

const DECEDENT_KEY_DOMAIN: &[u8] = b"FDCARE-TENANT-DECEDENT-KEY-V1\0";
const PARTY_KEY_DOMAIN: &[u8] = b"FDCARE-TENANT-PARTY-KEY-V1\0";
const WORLD_KEY_DOMAIN: &[u8] = b"FDCARE-SEALER-WORLD-DECEDENT-KEY-V1\0";
const SUBJECT_SET_DOMAIN: &[u8] = b"FDCARE-SUBJECT-SET-V1\0";

// ============================================================================
// Pure-Rust, `#![forbid(unsafe_code)]`, spec-exact BLAKE3 (standard + keyed)
// ============================================================================

mod blake3_pure {
    const OUT_LEN: usize = 32;
    const BLOCK_LEN: usize = 64;
    const CHUNK_LEN: usize = 1024;

    const CHUNK_START: u32 = 1 << 0;
    const CHUNK_END: u32 = 1 << 1;
    const PARENT: u32 = 1 << 2;
    const ROOT: u32 = 1 << 3;
    const KEYED_HASH: u32 = 1 << 4;

    const IV: [u32; 8] = [
        0x6A09_E667,
        0xBB67_AE85,
        0x3C6E_F372,
        0xA54F_F53A,
        0x510E_527F,
        0x9B05_688C,
        0x1F83_D9AB,
        0x5BE0_CD19,
    ];

    const MSG_PERMUTATION: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];

    #[inline]
    fn g(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
        state[a] = state[a].wrapping_add(state[b]).wrapping_add(mx);
        state[d] = (state[d] ^ state[a]).rotate_right(16);
        state[c] = state[c].wrapping_add(state[d]);
        state[b] = (state[b] ^ state[c]).rotate_right(12);
        state[a] = state[a].wrapping_add(state[b]).wrapping_add(my);
        state[d] = (state[d] ^ state[a]).rotate_right(8);
        state[c] = state[c].wrapping_add(state[d]);
        state[b] = (state[b] ^ state[c]).rotate_right(7);
    }

    fn round(state: &mut [u32; 16], m: &[u32; 16]) {
        // Columns
        g(state, 0, 4, 8, 12, m[0], m[1]);
        g(state, 1, 5, 9, 13, m[2], m[3]);
        g(state, 2, 6, 10, 14, m[4], m[5]);
        g(state, 3, 7, 11, 15, m[6], m[7]);
        // Diagonals
        g(state, 0, 5, 10, 15, m[8], m[9]);
        g(state, 1, 6, 11, 12, m[10], m[11]);
        g(state, 2, 7, 8, 13, m[12], m[13]);
        g(state, 3, 4, 9, 14, m[14], m[15]);
    }

    fn permute(m: &mut [u32; 16]) {
        let mut permuted = [0u32; 16];
        for (dst, &src_idx) in permuted.iter_mut().zip(MSG_PERMUTATION.iter()) {
            *dst = m[src_idx];
        }
        *m = permuted;
    }

    fn compress(
        chaining_value: &[u32; 8],
        block_words: &[u32; 16],
        counter: u64,
        block_len: u32,
        flags: u32,
    ) -> [u32; 16] {
        let mut state = [
            chaining_value[0],
            chaining_value[1],
            chaining_value[2],
            chaining_value[3],
            chaining_value[4],
            chaining_value[5],
            chaining_value[6],
            chaining_value[7],
            IV[0],
            IV[1],
            IV[2],
            IV[3],
            counter as u32,
            (counter >> 32) as u32,
            block_len,
            flags,
        ];
        let mut block = *block_words;
        for r in 0..7 {
            round(&mut state, &block);
            if r < 6 {
                permute(&mut block);
            }
        }
        for i in 0..8 {
            state[i] ^= state[i + 8];
            state[i + 8] ^= chaining_value[i];
        }
        state
    }

    fn first_8_words(out: [u32; 16]) -> [u32; 8] {
        [
            out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
        ]
    }

    fn words_from_le_bytes_32(bytes: &[u8; 32]) -> [u32; 8] {
        let mut out = [0u32; 8];
        for (idx, word) in out.iter_mut().enumerate() {
            let base = idx * 4;
            *word = u32::from_le_bytes([
                bytes[base],
                bytes[base + 1],
                bytes[base + 2],
                bytes[base + 3],
            ]);
        }
        out
    }

    fn words_from_le_bytes_64(bytes: &[u8; 64]) -> [u32; 16] {
        let mut out = [0u32; 16];
        for (idx, word) in out.iter_mut().enumerate() {
            let base = idx * 4;
            *word = u32::from_le_bytes([
                bytes[base],
                bytes[base + 1],
                bytes[base + 2],
                bytes[base + 3],
            ]);
        }
        out
    }

    fn bytes_from_words_8(words: &[u32; 8]) -> [u8; OUT_LEN] {
        let mut out = [0u8; OUT_LEN];
        for (idx, &word) in words.iter().enumerate() {
            let le = word.to_le_bytes();
            let base = idx * 4;
            out[base] = le[0];
            out[base + 1] = le[1];
            out[base + 2] = le[2];
            out[base + 3] = le[3];
        }
        out
    }

    struct Output {
        input_chaining_value: [u32; 8],
        block_words: [u32; 16],
        counter: u64,
        block_len: u32,
        flags: u32,
    }

    impl Output {
        fn chaining_value(&self) -> [u32; 8] {
            first_8_words(compress(
                &self.input_chaining_value,
                &self.block_words,
                self.counter,
                self.block_len,
                self.flags,
            ))
        }

        fn root_bytes(&self) -> [u8; OUT_LEN] {
            let words = first_8_words(compress(
                &self.input_chaining_value,
                &self.block_words,
                0,
                self.block_len,
                self.flags | ROOT,
            ));
            bytes_from_words_8(&words)
        }
    }

    struct ChunkState {
        chaining_value: [u32; 8],
        chunk_counter: u64,
        block: [u8; BLOCK_LEN],
        block_len: usize,
        blocks_compressed: u8,
        flags: u32,
    }

    impl ChunkState {
        fn new(key_words: [u32; 8], chunk_counter: u64, flags: u32) -> Self {
            Self {
                chaining_value: key_words,
                chunk_counter,
                block: [0u8; BLOCK_LEN],
                block_len: 0,
                blocks_compressed: 0,
                flags,
            }
        }

        fn len(&self) -> usize {
            BLOCK_LEN * (self.blocks_compressed as usize) + self.block_len
        }

        fn start_flag(&self) -> u32 {
            if self.blocks_compressed == 0 {
                CHUNK_START
            } else {
                0
            }
        }

        fn update(&mut self, mut input: &[u8]) {
            while !input.is_empty() {
                if self.block_len == BLOCK_LEN {
                    let block_words = words_from_le_bytes_64(&self.block);
                    self.chaining_value = first_8_words(compress(
                        &self.chaining_value,
                        &block_words,
                        self.chunk_counter,
                        BLOCK_LEN as u32,
                        self.flags | self.start_flag(),
                    ));
                    self.blocks_compressed += 1;
                    self.block = [0u8; BLOCK_LEN];
                    self.block_len = 0;
                }
                let want = BLOCK_LEN - self.block_len;
                let take = want.min(input.len());
                self.block[self.block_len..self.block_len + take].copy_from_slice(&input[..take]);
                self.block_len += take;
                input = &input[take..];
            }
        }

        fn output(&self) -> Output {
            let block_words = words_from_le_bytes_64(&self.block);
            Output {
                input_chaining_value: self.chaining_value,
                block_words,
                counter: self.chunk_counter,
                block_len: self.block_len as u32,
                flags: self.flags | self.start_flag() | CHUNK_END,
            }
        }
    }

    fn parent_output(
        left_child_cv: [u32; 8],
        right_child_cv: [u32; 8],
        key_words: [u32; 8],
        flags: u32,
    ) -> Output {
        let mut block_words = [0u32; 16];
        block_words[..8].copy_from_slice(&left_child_cv);
        block_words[8..].copy_from_slice(&right_child_cv);
        Output {
            input_chaining_value: key_words,
            block_words,
            counter: 0,
            block_len: BLOCK_LEN as u32,
            flags: PARENT | flags,
        }
    }

    fn hash_with_key_and_flags(key_words: [u32; 8], flags: u32, mut input: &[u8]) -> [u8; OUT_LEN] {
        let mut chunk_state = ChunkState::new(key_words, 0, flags);
        let mut cv_stack: Vec<[u32; 8]> = Vec::new();

        while !input.is_empty() {
            if chunk_state.len() == CHUNK_LEN {
                let mut new_cv = chunk_state.output().chaining_value();
                let mut total_chunks = chunk_state.chunk_counter + 1;
                while total_chunks & 1 == 0 {
                    if let Some(left) = cv_stack.pop() {
                        new_cv = parent_output(left, new_cv, key_words, flags).chaining_value();
                    }
                    total_chunks >>= 1;
                }
                cv_stack.push(new_cv);
                chunk_state = ChunkState::new(key_words, chunk_state.chunk_counter + 1, flags);
            }
            let want = CHUNK_LEN - chunk_state.len();
            let take = want.min(input.len());
            chunk_state.update(&input[..take]);
            input = &input[take..];
        }

        let mut output = chunk_state.output();
        while let Some(left) = cv_stack.pop() {
            output = parent_output(left, output.chaining_value(), key_words, flags);
        }
        output.root_bytes()
    }

    pub(super) fn keyed_hash(key: &[u8; 32], input: &[u8]) -> [u8; OUT_LEN] {
        hash_with_key_and_flags(words_from_le_bytes_32(key), KEYED_HASH, input)
    }
}

// ============================================================================
// Errors & Refusal Mappings (246 KeySpaceMismatch, 341 SubjectSpec mismatch)
// ============================================================================

/// Key-space classification for `G-KEY` (`246 KeySpaceMismatch`, plan §9.5).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum KeySpace {
    /// Tenant-scoped pseudonymous decedent key (`TenantDecedentKey`).
    TenantDecedent(TenantId),
    /// Tenant-scoped pseudonymous party key (`TenantPartyKey`; crosses no tenant).
    TenantParty(TenantId),
    /// Sealer-only decedent key (`WorldDecedentKey`; never leaves sealer).
    WorldSealer,
    /// Atlas opaque identifier (`SiteId`, `OriginId`; T0/T1/ODbL join boundary).
    AtlasOpaque,
    /// Domain register identifier (`CaseId`, `RemainsUnitId`, `ContractId`, etc.).
    RegisterId,
}

/// Specific reason a `SubjectId` failed validation against a `SubjectSpec` (refusal `341`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SubjectViolationKind {
    KindMismatch {
        expected: SubjectKind,
        actual: SubjectKind,
    },
    CardinalityMismatch,
    CardinalityExceeded {
        count: usize,
        max: u16,
    },
    ScopeMismatch,
    MemberDigestMismatch,
    DuplicateMember,
    EmptyMemberSet,
}

/// Specific reason a `TransferReceipt` or `UnitHandoff` failed construction (`INV-ID-2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TransferReceiptError {
    EmptyUnits,
    TooManyUnits { count: usize, max: usize },
    SameOperator { operator: OperatorId },
    IdenticalCustodyLegs { leg: CustodyLegId },
    CrossTenantKeysIdentical,
    DuplicateFromUnit { unit: RemainsUnitId },
    DuplicateToUnit { unit: RemainsUnitId },
    DuplicateCustodyLeg { leg: CustodyLegId },
}

/// Errors produced by `fdcare-core::ids` constructors, decoders, and validators.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IdError {
    /// `FDCARE-REF-246` (`KeySpaceMismatch`, exit `3`).
    KeySpaceMismatch {
        left: KeySpace,
        right: KeySpace,
        reason: &'static str,
    },
    /// `FDCARE-REF-341` (`SubjectSpec` mismatch, exit `7`).
    SubjectSpecViolation {
        kind: SubjectViolationKind,
        detail: String,
    },
    /// Invalid `TransferReceipt` or `UnitHandoff` (`INV-ID-2`).
    TransferReceiptInvalid { reason: TransferReceiptError },
    /// Malformed identifier input (empty, over-length, control chars, or invalid hex).
    InvalidIdentifier {
        type_name: &'static str,
        detail: String,
    },
    /// Canonical binary decoding failure (truncated, bad tag, trailing bytes, overflow).
    CanonicalDecode {
        type_name: &'static str,
        detail: String,
    },
}

impl IdError {
    /// Returns the FDC refusal code associated with this error, if any.
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::KeySpaceMismatch { .. } => Some(246),
            Self::SubjectSpecViolation { .. } => Some(341),
            Self::TransferReceiptInvalid { .. } => Some(246),
            Self::InvalidIdentifier { .. } | Self::CanonicalDecode { .. } => None,
        }
    }

    /// Returns the CLI exit code associated with the refusal family, if any.
    pub fn exit_code(&self) -> Option<u8> {
        match self {
            Self::KeySpaceMismatch { .. } | Self::TransferReceiptInvalid { .. } => Some(3),
            Self::SubjectSpecViolation { .. } => Some(7),
            Self::InvalidIdentifier { .. } | Self::CanonicalDecode { .. } => None,
        }
    }

    /// Returns the non-empty fix hint from the refusal catalogue (plan §9.5 / App. I).
    pub fn fix_hint(&self) -> &'static str {
        match self {
            Self::KeySpaceMismatch { .. } | Self::TransferReceiptInvalid { .. } => {
                "fdcare key show <id> lists the key space and its registered bridges"
            }
            Self::SubjectSpecViolation { .. } => {
                "supply a SubjectId and member list matching the reserved-act row's SubjectSpec"
            }
            Self::InvalidIdentifier { .. } => "supply a valid canonical opaque identifier",
            Self::CanonicalDecode { .. } => {
                "provide valid canonical bytes matching the format version"
            }
        }
    }
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeySpaceMismatch {
                left,
                right,
                reason,
            } => write!(
                f,
                "FDCARE-REF-246 KeySpaceMismatch ({left:?} vs {right:?}): {reason}"
            ),
            Self::SubjectSpecViolation { kind, detail } => {
                write!(
                    f,
                    "FDCARE-REF-341 SubjectSpecViolation ({kind:?}): {detail}"
                )
            }
            Self::TransferReceiptInvalid { reason } => {
                write!(f, "invalid TransferReceipt/UnitHandoff: {reason:?}")
            }
            Self::InvalidIdentifier { type_name, detail } => {
                write!(f, "invalid {type_name}: {detail}")
            }
            Self::CanonicalDecode { type_name, detail } => {
                write!(f, "canonical decode failed for {type_name}: {detail}")
            }
        }
    }
}

impl std::error::Error for IdError {}

// ============================================================================
// Canonical Binary Helpers (hand-written little-endian, ADR-LEDGER-03)
// ============================================================================

fn encode_u16(v: u16, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_u32(v: u32, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_u64(v: u64, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn decode_u8<'a>(input: &'a [u8], type_name: &'static str) -> Result<(u8, &'a [u8]), IdError> {
    let (&first, rest) = input
        .split_first()
        .ok_or_else(|| IdError::CanonicalDecode {
            type_name,
            detail: "unexpected EOF reading u8".to_string(),
        })?;
    Ok((first, rest))
}

fn decode_u16<'a>(input: &'a [u8], type_name: &'static str) -> Result<(u16, &'a [u8]), IdError> {
    if input.len() < 2 {
        return Err(IdError::CanonicalDecode {
            type_name,
            detail: "unexpected EOF reading u16".to_string(),
        });
    }
    let val = u16::from_le_bytes([input[0], input[1]]);
    Ok((val, &input[2..]))
}

fn decode_u32<'a>(input: &'a [u8], type_name: &'static str) -> Result<(u32, &'a [u8]), IdError> {
    if input.len() < 4 {
        return Err(IdError::CanonicalDecode {
            type_name,
            detail: "unexpected EOF reading u32".to_string(),
        });
    }
    let val = u32::from_le_bytes([input[0], input[1], input[2], input[3]]);
    Ok((val, &input[4..]))
}

fn decode_u64<'a>(input: &'a [u8], type_name: &'static str) -> Result<(u64, &'a [u8]), IdError> {
    if input.len() < 8 {
        return Err(IdError::CanonicalDecode {
            type_name,
            detail: "unexpected EOF reading u64".to_string(),
        });
    }
    let val = u64::from_le_bytes([
        input[0], input[1], input[2], input[3], input[4], input[5], input[6], input[7],
    ]);
    Ok((val, &input[8..]))
}

fn decode_bytes_32<'a>(
    input: &'a [u8],
    type_name: &'static str,
) -> Result<([u8; 32], &'a [u8]), IdError> {
    if input.len() < 32 {
        return Err(IdError::CanonicalDecode {
            type_name,
            detail: "unexpected EOF reading 32-byte digest".to_string(),
        });
    }
    let mut buf = [0u8; 32];
    buf.copy_from_slice(&input[..32]);
    Ok((buf, &input[32..]))
}

fn validate_opaque_slug(raw: &str, type_name: &'static str) -> Result<(), IdError> {
    if raw.is_empty() {
        return Err(IdError::InvalidIdentifier {
            type_name,
            detail: "identifier cannot be empty".to_string(),
        });
    }
    if raw.len() > MAX_ID_STR_LEN {
        return Err(IdError::InvalidIdentifier {
            type_name,
            detail: format!(
                "identifier length {} exceeds max {MAX_ID_STR_LEN}",
                raw.len()
            ),
        });
    }
    if raw.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(IdError::InvalidIdentifier {
            type_name,
            detail: "identifier cannot contain ASCII control characters".to_string(),
        });
    }
    Ok(())
}

fn encode_str(s: &str, out: &mut Vec<u8>) {
    let len_u32 = u32::try_from(s.len()).unwrap_or(u32::MAX);
    encode_u32(len_u32, out);
    out.extend_from_slice(s.as_bytes());
}

fn decode_str<'a>(input: &'a [u8], type_name: &'static str) -> Result<(String, &'a [u8]), IdError> {
    let (len_u32, rest) = decode_u32(input, type_name)?;
    let len = len_u32 as usize;
    if len > MAX_ID_STR_LEN {
        return Err(IdError::CanonicalDecode {
            type_name,
            detail: format!("string length {len} exceeds max {MAX_ID_STR_LEN}"),
        });
    }
    if rest.len() < len {
        return Err(IdError::CanonicalDecode {
            type_name,
            detail: "unexpected EOF reading string payload".to_string(),
        });
    }
    let s = std::str::from_utf8(&rest[..len]).map_err(|_| IdError::CanonicalDecode {
        type_name,
        detail: "invalid UTF-8 in canonical string".to_string(),
    })?;
    validate_opaque_slug(s, type_name).map_err(|e| IdError::CanonicalDecode {
        type_name,
        detail: e.to_string(),
    })?;
    Ok((s.to_string(), &rest[len..]))
}

fn ensure_consumed(rest: &[u8], type_name: &'static str) -> Result<(), IdError> {
    if !rest.is_empty() {
        return Err(IdError::CanonicalDecode {
            type_name,
            detail: format!("{} unexpected trailing byte(s)", rest.len()),
        });
    }
    Ok(())
}

fn bytes_to_hex(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_to_bytes(hex: &str, type_name: &'static str) -> Result<[u8; 32], IdError> {
    if hex.len() != 64 {
        return Err(IdError::InvalidIdentifier {
            type_name,
            detail: format!("expected 64 hex chars, got {}", hex.len()),
        });
    }
    let mut out = [0u8; 32];
    let raw = hex.as_bytes();
    for i in 0..32 {
        let hi = hex_nibble(raw[i * 2]).ok_or_else(|| IdError::InvalidIdentifier {
            type_name,
            detail: "invalid hex digit".to_string(),
        })?;
        let lo = hex_nibble(raw[i * 2 + 1]).ok_or_else(|| IdError::InvalidIdentifier {
            type_name,
            detail: "invalid hex digit".to_string(),
        })?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

// ============================================================================
// Digest32 (BLAKE3) & Sha256
// ============================================================================

/// 32-byte BLAKE3 digest used for internal ids, CAS roots, and `AnchorRef` (plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest32([u8; 32]);

impl Digest32 {
    /// Wrap raw 32-byte digest bytes.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Borrow the underlying 32 bytes.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Consume into the underlying 32 bytes.
    pub const fn into_bytes(self) -> [u8; 32] {
        self.0
    }

    /// Compute the standard BLAKE3 digest of `input` via lifted `L-01` (`crate::lift::hash`).
    pub fn blake3(input: &[u8]) -> Self {
        Self(crate::lift::hash::hash_bytes(input).0)
    }

    /// Compute the keyed BLAKE3 MAC of `input` under a 32-byte key.
    pub fn blake3_keyed(key: &[u8; 32], input: &[u8]) -> Self {
        Self(blake3_pure::keyed_hash(key, input))
    }

    /// Format as 64 lowercase hexadecimal characters.
    pub fn to_hex(&self) -> String {
        bytes_to_hex(&self.0)
    }

    /// Parse a 64-character hexadecimal string into a `Digest32`.
    pub fn from_hex(hex: &str) -> Result<Self, IdError> {
        Ok(Self(hex_to_bytes(hex, "Digest32")?))
    }

    /// Append canonical 32-byte representation.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0);
    }

    /// Encode to a standalone canonical byte vector.
    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        self.0.to_vec()
    }

    /// Decode from a canonical byte slice, returning the value and unconsumed remainder.
    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (bytes, rest) = decode_bytes_32(input, "Digest32")?;
        Ok((Self(bytes), rest))
    }

    /// Decode an entire byte slice, rejecting trailing bytes.
    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "Digest32")?;
        Ok(val)
    }
}

impl fmt::Display for Digest32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Digest32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Digest32({})", self.to_hex())
    }
}

/// 32-byte SHA-256 digest of fetched external bytes only (plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha256([u8; 32]);

impl Sha256 {
    /// Compute SHA-256 of external publisher bytes (FIPS 180-4).
    /// CAS identities continue to use [`Digest32::blake3`].
    #[must_use]
    pub fn digest(input: &[u8]) -> Self {
        Self(sha256::digest(input))
    }

    /// Wrap raw 32-byte SHA-256 bytes.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Borrow the underlying 32 bytes.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Consume into the underlying 32 bytes.
    pub const fn into_bytes(self) -> [u8; 32] {
        self.0
    }

    /// Format as 64 lowercase hexadecimal characters.
    pub fn to_hex(&self) -> String {
        bytes_to_hex(&self.0)
    }

    /// Parse a 64-character hexadecimal string into a `Sha256`.
    pub fn from_hex(hex: &str) -> Result<Self, IdError> {
        Ok(Self(hex_to_bytes(hex, "Sha256")?))
    }

    /// Append canonical 32-byte representation.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0);
    }

    /// Encode to a standalone canonical byte vector.
    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        self.0.to_vec()
    }

    /// Decode from a canonical byte slice, returning the value and unconsumed remainder.
    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (bytes, rest) = decode_bytes_32(input, "Sha256")?;
        Ok((Self(bytes), rest))
    }

    /// Decode an entire byte slice, rejecting trailing bytes.
    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "Sha256")?;
        Ok(val)
    }
}

impl fmt::Display for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha256({})", self.to_hex())
    }
}

// ============================================================================
// ProtectedLabel marker trait (INV-ID-4, ADR-LEDGER-06)
// ============================================================================

/// Marker trait for persistent pseudonymous identifiers that remain personal
/// information wherever linkable and must carry a protected label, purpose, and
/// retention class in the ledger (`INV-ID-4`, refusal `216 MetadataUnlabelled`).
pub trait ProtectedLabel {
    /// The key space this identifier belongs to (`G-KEY`, refusal `246`).
    fn key_space_kind(&self) -> &'static str;

    /// Always `true` for protected pseudonymous identifiers.
    fn requires_protected_label(&self) -> bool {
        true
    }
}

// ============================================================================
// Macros for Opaque S0 Newtypes (no `From<u64>`, no `From<&str>` / `From<String>`)
// ============================================================================

macro_rules! define_digest_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Digest32);

        impl $name {
            /// Mint from an already-computed `Digest32`.
            pub const fn from_digest(digest: Digest32) -> Self {
                Self(digest)
            }

            /// Access the underlying `Digest32`.
            pub const fn as_digest(&self) -> Digest32 {
                self.0
            }

            /// Append canonical 32-byte encoding.
            pub fn encode_canonical(&self, out: &mut Vec<u8>) {
                self.0.encode_canonical(out);
            }

            /// Encode to a standalone canonical byte vector.
            pub fn to_canonical_bytes(&self) -> Vec<u8> {
                self.0.to_canonical_bytes()
            }

            /// Decode from a canonical byte slice.
            pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
                let (d, rest) = Digest32::decode_canonical(input).map_err(|e| match e {
                    IdError::CanonicalDecode { detail, .. } => IdError::CanonicalDecode {
                        type_name: stringify!($name),
                        detail,
                    },
                    other => other,
                })?;
                Ok((Self(d), rest))
            }

            /// Decode an entire byte slice, rejecting trailing bytes.
            pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
                let (val, rest) = Self::decode_canonical(input)?;
                ensure_consumed(rest, stringify!($name))?;
                Ok(val)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}:{}", stringify!($name), self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }
    };
}

macro_rules! define_u64_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(u64);

        impl $name {
            /// Mint an opaque numeric identifier (owning section controls minting).
            pub const fn mint(raw: u64) -> Self {
                Self(raw)
            }

            /// Read the raw numeric value.
            pub const fn as_u64(&self) -> u64 {
                self.0
            }

            /// Append canonical little-endian `u64` encoding.
            pub fn encode_canonical(&self, out: &mut Vec<u8>) {
                encode_u64(self.0, out);
            }

            /// Encode to a standalone canonical byte vector.
            pub fn to_canonical_bytes(&self) -> Vec<u8> {
                self.0.to_le_bytes().to_vec()
            }

            /// Decode from a canonical byte slice.
            pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
                let (v, rest) = decode_u64(input, stringify!($name))?;
                Ok((Self(v), rest))
            }

            /// Decode an entire byte slice, rejecting trailing bytes.
            pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
                let (val, rest) = Self::decode_canonical(input)?;
                ensure_consumed(rest, stringify!($name))?;
                Ok(val)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}:{}", stringify!($name), self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }
    };
}

macro_rules! define_slug_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Mint a validated non-empty opaque identifier without control characters.
            pub fn mint(raw: &str) -> Result<Self, IdError> {
                validate_opaque_slug(raw, stringify!($name))?;
                Ok(Self(raw.to_string()))
            }

            /// Borrow the canonical string slice.
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Append canonical length-prefixed UTF-8 encoding.
            pub fn encode_canonical(&self, out: &mut Vec<u8>) {
                encode_str(&self.0, out);
            }

            /// Encode to a standalone canonical byte vector.
            pub fn to_canonical_bytes(&self) -> Vec<u8> {
                let mut out = Vec::with_capacity(4 + self.0.len());
                self.encode_canonical(&mut out);
                out
            }

            /// Decode from a canonical byte slice.
            pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
                let (s, rest) = decode_str(input, stringify!($name))?;
                Ok((Self(s), rest))
            }

            /// Decode an entire byte slice, rejecting trailing bytes.
            pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
                let (val, rest) = Self::decode_canonical(input)?;
                ensure_consumed(rest, stringify!($name))?;
                Ok(val)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({:?})", stringify!($name), self.0)
            }
        }
    };
}

// ============================================================================
// AnchorRef (S0 digest of FMT-ANCHOR-1 Anchor, plan §7.4 & §12.4)
// ============================================================================

/// One cell high-water-mark entry inside a canonical `FMT-ANCHOR-1` Anchor.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AnchorEntry {
    pub cell_id: String,
    pub seq: u64,
    pub digest: Digest32,
}

impl AnchorEntry {
    /// Construct a validated anchor entry.
    pub fn new(cell_id: &str, seq: u64, digest: Digest32) -> Result<Self, IdError> {
        validate_opaque_slug(cell_id, "AnchorEntry")?;
        Ok(Self {
            cell_id: cell_id.to_string(),
            seq,
            digest,
        })
    }
}

/// Encode a slice of `AnchorEntry` values into canonical `FMT-ANCHOR-1` bytes:
/// `b"FDAN" || version(u16 LE = 1) || count(u32 LE) || [cell_id(len u32 LE + UTF-8) || seq(u64 LE) || digest(32B)]`.
pub fn encode_canonical_anchor_bytes(entries: &[AnchorEntry]) -> Result<Vec<u8>, IdError> {
    if entries.len() > MAX_CANONICAL_VEC_LEN {
        return Err(IdError::InvalidIdentifier {
            type_name: "AnchorRef",
            detail: format!("anchor entry count {} exceeds max", entries.len()),
        });
    }
    let count_u32 = u32::try_from(entries.len()).map_err(|_| IdError::InvalidIdentifier {
        type_name: "AnchorRef",
        detail: "anchor entry count exceeds u32::MAX".to_string(),
    })?;
    let mut out = Vec::with_capacity(10 + entries.len() * 56);
    out.extend_from_slice(&FMT_ANCHOR_MAGIC);
    encode_u16(FMT_ANCHOR_VERSION, &mut out);
    encode_u32(count_u32, &mut out);
    for entry in entries {
        validate_opaque_slug(&entry.cell_id, "AnchorEntry")?;
        encode_str(&entry.cell_id, &mut out);
        encode_u64(entry.seq, &mut out);
        entry.digest.encode_canonical(&mut out);
    }
    Ok(out)
}

/// Decode canonical `FMT-ANCHOR-1` bytes back into their `AnchorEntry` list,
/// verifying magic, version, bounded count, and zero trailing bytes.
pub fn decode_canonical_anchor_bytes(input: &[u8]) -> Result<Vec<AnchorEntry>, IdError> {
    if input.len() < 10 {
        return Err(IdError::CanonicalDecode {
            type_name: "AnchorRef",
            detail: "truncated FMT-ANCHOR-1 header".to_string(),
        });
    }
    if input[..4] != FMT_ANCHOR_MAGIC {
        return Err(IdError::CanonicalDecode {
            type_name: "AnchorRef",
            detail: "bad FMT-ANCHOR-1 magic bytes".to_string(),
        });
    }
    let (version, rest) = decode_u16(&input[4..], "AnchorRef")?;
    if version != FMT_ANCHOR_VERSION {
        return Err(IdError::CanonicalDecode {
            type_name: "AnchorRef",
            detail: format!("unsupported FMT-ANCHOR-1 version {version}"),
        });
    }
    let (count_u32, mut rest) = decode_u32(rest, "AnchorRef")?;
    let count = count_u32 as usize;
    if count > MAX_CANONICAL_VEC_LEN {
        return Err(IdError::CanonicalDecode {
            type_name: "AnchorRef",
            detail: format!("anchor entry count {count} exceeds max {MAX_CANONICAL_VEC_LEN}"),
        });
    }
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let (cell_id, next) = decode_str(rest, "AnchorEntry")?;
        let (seq, next) = decode_u64(next, "AnchorEntry")?;
        let (digest, next) = Digest32::decode_canonical(next)?;
        entries.push(AnchorEntry {
            cell_id,
            seq,
            digest,
        });
        rest = next;
    }
    ensure_consumed(rest, "AnchorRef")?;
    Ok(entries)
}

define_digest_id!(
    /// S0 digest of one canonical §12.4 `Anchor` (`FMT-ANCHOR-1`); carried by `ClaimView`
    /// so `fdcare-claim` never imports `fdcare-ledger::Anchor` (§7.4, §30.5).
    AnchorRef
);

impl AnchorRef {
    /// Compute an `AnchorRef` as the BLAKE3 digest of canonical `FMT-ANCHOR-1` bytes.
    pub fn from_canonical_anchor_bytes(canonical_anchor_bytes: &[u8]) -> Self {
        Self(Digest32::blake3(canonical_anchor_bytes))
    }

    /// Encode `entries` into canonical `FMT-ANCHOR-1` bytes and hash with BLAKE3.
    pub fn from_anchor_entries(entries: &[AnchorEntry]) -> Result<Self, IdError> {
        let bytes = encode_canonical_anchor_bytes(entries)?;
        Ok(Self::from_canonical_anchor_bytes(&bytes))
    }
}

// ============================================================================
// §7.4 Opaque Identifiers (complete list from plan §7.4)
// ============================================================================

define_digest_id!(
    /// Content-addressed BLAKE3 claim identifier (`FMT-CLAIM-1`, §7.4).
    ClaimId
);
define_slug_id!(
    /// Registered measurand identifier (§7.4).
    MeasurandId
);
define_slug_id!(
    /// Scenario overlay identifier (§7.4, §13.4).
    ScenarioId
);
define_slug_id!(
    /// Experimental trial design identifier (§7.4, §27.9).
    TrialDesignId
);
define_slug_id!(
    /// Ledger reference to a causal assignment record (§7.4).
    AssignmentRecordRef
);
define_slug_id!(
    /// Law pack edition identifier (`FMT-EDITION-1`, §7.4, §24).
    EditionId
);
define_slug_id!(
    /// Statutory or contract rule reference (§7.4, §24).
    RuleRef
);
define_slug_id!(
    /// Forecast registry identifier (`FMT-FCST-1`, §7.4, §10).
    ForecastId
);
define_slug_id!(
    /// Policy identifier (§7.4, §27).
    PolicyRef
);
define_slug_id!(
    /// Model family identifier (§7.4, §10).
    ModelFamilyId
);
define_slug_id!(
    /// Vintage snapshot reference (`FMT-VINTAGE-1`, §7.4, §32).
    VintageRef
);
define_slug_id!(
    /// Public or internal source catalog identifier (§7.4, §32).
    SourceId
);
define_slug_id!(
    /// Agent or operator session identifier (§7.4, §12.4).
    SessionId
);
define_slug_id!(
    /// Licensed human role identifier (§7.4, §12.4, §27).
    RoleId
);
define_slug_id!(
    /// Calibration assessment record identifier (§7.4, §10.6).
    CalibRecordId
);
define_slug_id!(
    /// Registered causal estimator reference (§7.4).
    EstimatorRef
);
define_slug_id!(
    /// Computing module reference for `Authority::Computed` (§7.4).
    ModuleRef
);
define_slug_id!(
    /// Projection policy identifier for `Representation::Projected` (§7.4).
    ProjectionPolicyId
);
define_slug_id!(
    /// Elicitation protocol identifier for `Authority::Elicited` (§7.4).
    ProtocolId
);
define_slug_id!(
    /// Realization space identifier for `Representation::Ensemble` (§7.4).
    RealizationSpaceId
);
define_slug_id!(
    /// Register reference for `Producer::Register` (§7.4).
    RegisterRef
);
define_slug_id!(
    /// Physical sensor identifier for `Producer::Instrument` (§7.4).
    SensorId
);
define_slug_id!(
    /// Extraction tool reference for `Producer::Extraction` (§7.4).
    ToolRef
);
define_slug_id!(
    /// Vintage hindcast split identifier for `CalibrationFlag::HindcastOnly` (§7.4).
    VintageSplitId
);
define_slug_id!(
    /// World instance identifier (`W-…` for Sim episodes or tenant key, §7.4).
    WorldInstance
);
define_slug_id!(
    /// Tenant identifier (§7.4, §12.4).
    TenantId
);
define_slug_id!(
    /// Corporate legal entity identifier (`SubjectScope::Corporate`, §9.4).
    EntityId
);

/// Execution world lane (plan §7.4, §27; `INV-P3` closes `Real`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum WorldKind {
    Sim,
    Replay,
    Shadow,
    Real,
}

impl WorldKind {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        let tag: u8 = match self {
            Self::Sim => 0,
            Self::Replay => 1,
            Self::Shadow => 2,
            Self::Real => 3,
        };
        out.push(tag);
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (tag, rest) = decode_u8(input, "WorldKind")?;
        let kind = match tag {
            0 => Self::Sim,
            1 => Self::Replay,
            2 => Self::Shadow,
            3 => Self::Real,
            other => {
                return Err(IdError::CanonicalDecode {
                    type_name: "WorldKind",
                    detail: format!("unknown WorldKind tag {other}"),
                });
            }
        };
        Ok((kind, rest))
    }
}

/// World identity carried on every `Claim` (§7.4, NL-10).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct WorldRef {
    kind: WorldKind,
    instance: WorldInstance,
}

impl WorldRef {
    pub fn new(kind: WorldKind, instance: WorldInstance) -> Self {
        Self { kind, instance }
    }

    pub const fn kind(&self) -> WorldKind {
        self.kind
    }

    pub fn instance(&self) -> &WorldInstance {
        &self.instance
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.kind.encode_canonical(out);
        self.instance.encode_canonical(out);
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode_canonical(&mut out);
        out
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (kind, rest) = WorldKind::decode_canonical(input)?;
        let (instance, rest) = WorldInstance::decode_canonical(rest)?;
        Ok((Self { kind, instance }, rest))
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "WorldRef")?;
        Ok(val)
    }
}

// ============================================================================
// §9.4 Domain, Register, Atlas & Support Identifiers (zero `osm_id`, INV-ID-3)
// ============================================================================

define_u64_id!(
    /// Opaque site identifier minted by the national atlas (`INV-ID-3`, §9.4).
    SiteId
);
define_u64_id!(
    /// Opaque demand-origin identifier minted by the atlas (`INV-ID-3`, §9.4).
    OriginId
);
define_u64_id!(
    /// Cemetery section identifier (§9.4, §18).
    SectionId
);
define_u64_id!(
    /// Opaque tenant-scoped physical remains unit identifier (`INV-ID-4`, §9.4).
    RemainsUnitId
);
define_u64_id!(
    /// Opaque case episode identifier (`INV-ID-4`, §9.4).
    CaseId
);
define_u64_id!(
    /// Preneed or at-need contract identifier (§9.4, §19).
    ContractId
);
define_u64_id!(
    /// Trust account identifier (§9.4, §20).
    TrustId
);
define_u64_id!(
    /// Interment right identifier (§9.4, §18).
    RightId
);
define_u64_id!(
    /// Right-to-control objection identifier (§9.4, §15).
    ObjectionId
);
define_u64_id!(
    /// Identity, custody, space, or trust discrepancy identifier (§9.4).
    DiscrepancyId
);
define_u64_id!(
    /// Safety interlock identifier (§9.4, §27.8).
    InterlockId
);
define_u64_id!(
    /// Cross-operator transfer identifier (§9.4).
    TransferId
);
define_u64_id!(
    /// Idempotent occurrence identifier (§9.4, §12.4).
    OccurrenceId
);
define_u64_id!(
    /// Custody leg identifier (`FMT-CUSTODY-1`, §9.4, §15.4).
    CustodyLegId
);
define_u64_id!(
    /// Deathcare operator identifier (§9.4).
    OperatorId
);
define_u64_id!(
    /// Physical resource identifier (cooler, retort, vehicle, §9.4).
    ResourceId
);
define_u64_id!(
    /// Market/site cluster identifier (§9.4).
    ClusterId
);
define_u64_id!(
    /// Capital decision card identifier (§9.4, §23).
    DecisionCardId
);
define_u64_id!(
    /// Preneed benefit claim identifier (§9.4, §19.4).
    BenefitClaimId
);
define_u64_id!(
    /// Simulation replicate draw identifier (§9.4).
    DrawId
);

define_digest_id!(
    /// Digest of a physical tag read — never the tag text (`INV-ID-4`, §9.4).
    TagDigest
);
define_digest_id!(
    /// Sealed world family digest (§9.4, §12.4).
    FamilyDigest
);
define_digest_id!(
    /// Content digest of a published price list (`GPL`/`CPL`/`OBCPL`, §9.4, §17).
    PriceListDigest
);
define_digest_id!(
    /// Catchment definition digest (§9.4, §13).
    CatchmentDefId
);
define_digest_id!(
    /// Market definition digest (§9.4, §13).
    MarketDefId
);
define_digest_id!(
    /// Published consumer document digest (§9.4, §17).
    PublishedDocId
);

define_slug_id!(
    /// US Census Block Group identifier (§9.4).
    BgId
);
define_slug_id!(
    /// Statistics Canada Dissemination Area identifier (§9.4).
    DaId
);
define_slug_id!(
    /// US County FIPS code (§9.4).
    Fips
);
define_slug_id!(
    /// Statistics Canada Census Division UID (§9.4).
    CdUid
);
define_slug_id!(
    /// US Core-Based Statistical Area identifier (§9.4).
    CbsaId
);
define_slug_id!(
    /// Statistics Canada Census Metropolitan Area identifier (§9.4).
    CmaId
);
define_slug_id!(
    /// US state code (e.g. `US-TX`, §9.4).
    StateCode
);
define_slug_id!(
    /// Canadian province code (e.g. `CA-ON`, §9.4).
    ProvCode
);
define_slug_id!(
    /// Site legal/operating calendar identifier (§9.4).
    SiteCalendarId
);
define_slug_id!(
    /// Public issuer identifier (e.g. SCI CIK, §9.4, §32).
    IssuerId
);
define_slug_id!(
    /// Fiscal reporting period identifier (§9.4).
    PeriodId
);
define_slug_id!(
    /// Preneed/contract cohort key (§9.4).
    CohortKey
);
define_slug_id!(
    /// Non-additive mix rule identifier (§9.4).
    MixRuleId
);

/// Country restricted to US and Canada (plan §0.1, §9.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Country {
    Us,
    Ca,
}

impl Country {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.push(match self {
            Self::Us => 0,
            Self::Ca => 1,
        });
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (tag, rest) = decode_u8(input, "Country")?;
        match tag {
            0 => Ok((Self::Us, rest)),
            1 => Ok((Self::Ca, rest)),
            other => Err(IdError::CanonicalDecode {
                type_name: "Country",
                detail: format!("unknown Country tag {other}"),
            }),
        }
    }
}

/// The one cemetery `SpaceId` (§9.4, §18); vendor plot codes are separate crosswalk claims.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SpaceId {
    site: SiteId,
    section: SectionId,
    local: u32,
}

impl SpaceId {
    pub const fn new(site: SiteId, section: SectionId, local: u32) -> Self {
        Self {
            site,
            section,
            local,
        }
    }

    pub const fn site(&self) -> SiteId {
        self.site
    }

    pub const fn section(&self) -> SectionId {
        self.section
    }

    pub const fn local(&self) -> u32 {
        self.local
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.site.encode_canonical(out);
        self.section.encode_canonical(out);
        encode_u32(self.local, out);
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(20);
        self.encode_canonical(&mut out);
        out
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (site, rest) = SiteId::decode_canonical(input)?;
        let (section, rest) = SectionId::decode_canonical(rest)?;
        let (local, rest) = decode_u32(rest, "SpaceId")?;
        Ok((
            Self {
                site,
                section,
                local,
            },
            rest,
        ))
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "SpaceId")?;
        Ok(val)
    }
}

impl fmt::Display for SpaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Space({}:{}:{})",
            self.site.as_u64(),
            self.section.as_u64(),
            self.local
        )
    }
}

impl ProtectedLabel for RemainsUnitId {
    fn key_space_kind(&self) -> &'static str {
        "RemainsUnitId"
    }
}

impl ProtectedLabel for CaseId {
    fn key_space_kind(&self) -> &'static str {
        "CaseId"
    }
}

impl ProtectedLabel for TagDigest {
    fn key_space_kind(&self) -> &'static str {
        "TagDigest"
    }
}

// ============================================================================
// Pseudonymous Keys (INV-ID-1, INV-ID-2, INV-ID-4)
// ============================================================================

/// Tenant-scoped pseudonymous decedent key (`HMAC`/`BLAKE3-keyed(tenant_salt, intake_nonce)`).
///
/// The tenant salt never leaves the tenant (`INV-ID-1`, `INV-ID-2`, `INV-ID-4`).
///
/// # Compile-fail guard (`INV-ID-1`: no constructor from name/address/DOB string)
///
/// ```compile_fail
/// use fdcare_core::ids::TenantDecedentKey;
/// let _k: TenantDecedentKey = TenantDecedentKey::from("Jane Doe, 123 Main St, 1945-04-12");
/// ```
///
/// ```compile_fail
/// use fdcare_core::ids::TenantDecedentKey;
/// let _k = TenantDecedentKey::from_name("Jane Doe");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TenantDecedentKey(Digest32);

impl TenantDecedentKey {
    /// Derive a tenant-scoped decedent key from a 32-byte tenant salt and a 32-byte intake nonce.
    pub fn derive_from_salt_and_nonce(tenant_salt: &[u8; 32], intake_nonce: &[u8; 32]) -> Self {
        let mut msg = Vec::with_capacity(DECEDENT_KEY_DOMAIN.len() + 32);
        msg.extend_from_slice(DECEDENT_KEY_DOMAIN);
        msg.extend_from_slice(intake_nonce);
        Self(Digest32::blake3_keyed(tenant_salt, &msg))
    }

    /// Borrow the underlying 32-byte digest.
    pub const fn as_digest(&self) -> Digest32 {
        self.0
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.0.encode_canonical(out);
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        self.0.to_canonical_bytes()
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (d, rest) = Digest32::decode_canonical(input).map_err(|e| match e {
            IdError::CanonicalDecode { detail, .. } => IdError::CanonicalDecode {
                type_name: "TenantDecedentKey",
                detail,
            },
            other => other,
        })?;
        Ok((Self(d), rest))
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "TenantDecedentKey")?;
        Ok(val)
    }
}

impl ProtectedLabel for TenantDecedentKey {
    fn key_space_kind(&self) -> &'static str {
        "TenantDecedentKey"
    }
}

impl fmt::Display for TenantDecedentKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TDK:{}", self.0)
    }
}

impl fmt::Debug for TenantDecedentKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TenantDecedentKey({})", self.0)
    }
}

/// Tenant-scoped pseudonymous living-party key (`INV-ID-1`, `INV-ID-2`, `INV-ID-4`).
///
/// A `TenantPartyKey` crosses no tenant (`246 KeySpaceMismatch`).
///
/// # Compile-fail guard (`INV-ID-1`)
///
/// ```compile_fail
/// use fdcare_core::ids::TenantPartyKey;
/// let _k: TenantPartyKey = TenantPartyKey::from("John Smith");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TenantPartyKey(Digest32);

impl TenantPartyKey {
    /// Derive a tenant-scoped party key from a 32-byte tenant salt and a 32-byte enrolment nonce.
    pub fn derive_from_salt_and_nonce(tenant_salt: &[u8; 32], enrolment_nonce: &[u8; 32]) -> Self {
        let mut msg = Vec::with_capacity(PARTY_KEY_DOMAIN.len() + 32);
        msg.extend_from_slice(PARTY_KEY_DOMAIN);
        msg.extend_from_slice(enrolment_nonce);
        Self(Digest32::blake3_keyed(tenant_salt, &msg))
    }

    /// Borrow the underlying 32-byte digest.
    pub const fn as_digest(&self) -> Digest32 {
        self.0
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.0.encode_canonical(out);
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        self.0.to_canonical_bytes()
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (d, rest) = Digest32::decode_canonical(input).map_err(|e| match e {
            IdError::CanonicalDecode { detail, .. } => IdError::CanonicalDecode {
                type_name: "TenantPartyKey",
                detail,
            },
            other => other,
        })?;
        Ok((Self(d), rest))
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "TenantPartyKey")?;
        Ok(val)
    }
}

impl ProtectedLabel for TenantPartyKey {
    fn key_space_kind(&self) -> &'static str {
        "TenantPartyKey"
    }
}

impl fmt::Display for TenantPartyKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TPK:{}", self.0)
    }
}

impl fmt::Debug for TenantPartyKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TenantPartyKey({})", self.0)
    }
}

/// Sealer-only synthetic decedent key (`INV-ID-2`, `INV-P1`).
///
/// Intentionally does **NOT** implement `Display`, `Debug`, `Ord`, `PartialOrd`,
/// or `Hash` so it cannot be printed into logs/envelopes or used as a map key
/// outside `fdcare-sealer`.
///
/// # Compile-fail guards (non-printable and non-indexable outside sealer)
///
/// ```compile_fail
/// use fdcare_core::ids::WorldDecedentKey;
/// let k = WorldDecedentKey::sealer_derive(&[1u8; 32], &[2u8; 32]);
/// let _ = format!("{k}");
/// ```
///
/// ```compile_fail
/// use fdcare_core::ids::WorldDecedentKey;
/// let k = WorldDecedentKey::sealer_derive(&[1u8; 32], &[2u8; 32]);
/// let _ = format!("{k:?}");
/// ```
///
/// ```compile_fail
/// use std::collections::HashMap;
/// use fdcare_core::ids::WorldDecedentKey;
/// let mut m: HashMap<WorldDecedentKey, u32> = HashMap::new();
/// m.insert(WorldDecedentKey::sealer_derive(&[1u8; 32], &[2u8; 32]), 1);
/// ```
///
/// ```compile_fail
/// use std::collections::BTreeMap;
/// use fdcare_core::ids::WorldDecedentKey;
/// let mut m: BTreeMap<WorldDecedentKey, u32> = BTreeMap::new();
/// m.insert(WorldDecedentKey::sealer_derive(&[1u8; 32], &[2u8; 32]), 1);
/// ```
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WorldDecedentKey(Digest32);

impl WorldDecedentKey {
    /// Derive a sealer-only decedent key from a world key and synthetic subject nonce.
    pub fn sealer_derive(world_secret: &[u8; 32], synthetic_nonce: &[u8; 32]) -> Self {
        let mut msg = Vec::with_capacity(WORLD_KEY_DOMAIN.len() + 32);
        msg.extend_from_slice(WORLD_KEY_DOMAIN);
        msg.extend_from_slice(synthetic_nonce);
        Self(Digest32::blake3_keyed(world_secret, &msg))
    }

    /// Access the raw digest inside sealer code only.
    pub const fn sealer_digest(&self) -> Digest32 {
        self.0
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.0.encode_canonical(out);
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        self.0.to_canonical_bytes()
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (d, rest) = Digest32::decode_canonical(input).map_err(|e| match e {
            IdError::CanonicalDecode { detail, .. } => IdError::CanonicalDecode {
                type_name: "WorldDecedentKey",
                detail,
            },
            other => other,
        })?;
        Ok((Self(d), rest))
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "WorldDecedentKey")?;
        Ok(val)
    }
}

// ============================================================================
// UnitHandoff & TransferReceipt (INV-ID-2: no partial constructor)
// ============================================================================

/// One physical remains unit's bilateral hand-off inside a `TransferReceipt` (§9.4).
///
/// Both `tag_at_release` and `tag_at_receipt` are non-optional `TagDigest`s and
/// `give` / `receive` must be distinct opposite-sided custody legs.
///
/// # Compile-fail guard (cannot construct with missing tag digest or struct literal)
///
/// ```compile_fail
/// use fdcare_core::ids::{CustodyLegId, Digest32, RemainsUnitId, TagDigest, UnitHandoff};
/// let _h = UnitHandoff::new(
///     RemainsUnitId::mint(1),
///     RemainsUnitId::mint(2),
///     Some(TagDigest::from_digest(Digest32::blake3(b"a"))),
///     None,
///     CustodyLegId::mint(10),
///     CustodyLegId::mint(11),
/// );
/// ```
///
/// ```compile_fail
/// use fdcare_core::ids::{CustodyLegId, Digest32, RemainsUnitId, TagDigest, UnitHandoff};
/// let _h = UnitHandoff {
///     from_unit: RemainsUnitId::mint(1),
///     to_unit: RemainsUnitId::mint(2),
///     tag_at_release: TagDigest::from_digest(Digest32::blake3(b"a")),
///     tag_at_receipt: TagDigest::from_digest(Digest32::blake3(b"b")),
///     give: CustodyLegId::mint(10),
///     receive: CustodyLegId::mint(11),
/// };
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct UnitHandoff {
    from_unit: RemainsUnitId,
    to_unit: RemainsUnitId,
    tag_at_release: TagDigest,
    tag_at_receipt: TagDigest,
    give: CustodyLegId,
    receive: CustodyLegId,
}

impl UnitHandoff {
    /// Construct a complete bilateral unit hand-off (no partial constructor).
    pub fn new(
        from_unit: RemainsUnitId,
        to_unit: RemainsUnitId,
        tag_at_release: TagDigest,
        tag_at_receipt: TagDigest,
        give: CustodyLegId,
        receive: CustodyLegId,
    ) -> Result<Self, IdError> {
        if give == receive {
            return Err(IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::IdenticalCustodyLegs { leg: give },
            });
        }
        Ok(Self {
            from_unit,
            to_unit,
            tag_at_release,
            tag_at_receipt,
            give,
            receive,
        })
    }

    pub const fn from_unit(&self) -> RemainsUnitId {
        self.from_unit
    }

    pub const fn to_unit(&self) -> RemainsUnitId {
        self.to_unit
    }

    pub const fn tag_at_release(&self) -> TagDigest {
        self.tag_at_release
    }

    pub const fn tag_at_receipt(&self) -> TagDigest {
        self.tag_at_receipt
    }

    pub const fn give(&self) -> CustodyLegId {
        self.give
    }

    pub const fn receive(&self) -> CustodyLegId {
        self.receive
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.from_unit.encode_canonical(out);
        self.to_unit.encode_canonical(out);
        self.tag_at_release.encode_canonical(out);
        self.tag_at_receipt.encode_canonical(out);
        self.give.encode_canonical(out);
        self.receive.encode_canonical(out);
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(96);
        self.encode_canonical(&mut out);
        out
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (from_unit, rest) = RemainsUnitId::decode_canonical(input)?;
        let (to_unit, rest) = RemainsUnitId::decode_canonical(rest)?;
        let (tag_at_release, rest) = TagDigest::decode_canonical(rest)?;
        let (tag_at_receipt, rest) = TagDigest::decode_canonical(rest)?;
        let (give, rest) = CustodyLegId::decode_canonical(rest)?;
        let (receive, rest) = CustodyLegId::decode_canonical(rest)?;
        let handoff = Self::new(
            from_unit,
            to_unit,
            tag_at_release,
            tag_at_receipt,
            give,
            receive,
        )?;
        Ok((handoff, rest))
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "UnitHandoff")?;
        Ok(val)
    }
}

/// Complete bilateral cross-operator transfer receipt (`INV-ID-2`, plan §9.4).
///
/// Every receipt names a non-empty list of `UnitHandoff`s across distinct operators
/// and distinct tenant-scoped decedent keys.
///
/// # Compile-fail guard (fields private, no partial constructor)
///
/// ```compile_fail
/// use fdcare_core::ids::{OccurrenceId, OperatorId, TenantDecedentKey, TransferId, TransferReceipt};
/// let _r = TransferReceipt {
///     id: TransferId::mint(1),
///     occurrence: OccurrenceId::mint(1),
///     from_op: OperatorId::mint(1),
///     to_op: OperatorId::mint(2),
///     from_key: TenantDecedentKey::derive_from_salt_and_nonce(&[1u8; 32], &[2u8; 32]),
///     to_key: TenantDecedentKey::derive_from_salt_and_nonce(&[3u8; 32], &[4u8; 32]),
///     units: vec![],
/// };
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TransferReceipt {
    id: TransferId,
    occurrence: OccurrenceId,
    from_op: OperatorId,
    to_op: OperatorId,
    from_key: TenantDecedentKey,
    to_key: TenantDecedentKey,
    units: Vec<UnitHandoff>,
}

impl TransferReceipt {
    /// Construct a complete, validated `TransferReceipt`.
    pub fn new(
        id: TransferId,
        occurrence: OccurrenceId,
        from_op: OperatorId,
        to_op: OperatorId,
        from_key: TenantDecedentKey,
        to_key: TenantDecedentKey,
        units: Vec<UnitHandoff>,
    ) -> Result<Self, IdError> {
        if units.is_empty() {
            return Err(IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::EmptyUnits,
            });
        }
        if units.len() > MAX_CANONICAL_VEC_LEN {
            return Err(IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::TooManyUnits {
                    count: units.len(),
                    max: MAX_CANONICAL_VEC_LEN,
                },
            });
        }
        if from_op == to_op {
            return Err(IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::SameOperator { operator: from_op },
            });
        }
        if from_key == to_key {
            return Err(IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::CrossTenantKeysIdentical,
            });
        }
        let mut seen_from_units = BTreeSet::new();
        let mut seen_to_units = BTreeSet::new();
        let mut seen_legs = BTreeSet::new();
        for h in &units {
            if h.give() == h.receive() {
                return Err(IdError::TransferReceiptInvalid {
                    reason: TransferReceiptError::IdenticalCustodyLegs { leg: h.give() },
                });
            }
            if !seen_from_units.insert(h.from_unit()) {
                return Err(IdError::TransferReceiptInvalid {
                    reason: TransferReceiptError::DuplicateFromUnit {
                        unit: h.from_unit(),
                    },
                });
            }
            if !seen_to_units.insert(h.to_unit()) {
                return Err(IdError::TransferReceiptInvalid {
                    reason: TransferReceiptError::DuplicateToUnit { unit: h.to_unit() },
                });
            }
            if !seen_legs.insert(h.give()) {
                return Err(IdError::TransferReceiptInvalid {
                    reason: TransferReceiptError::DuplicateCustodyLeg { leg: h.give() },
                });
            }
            if !seen_legs.insert(h.receive()) {
                return Err(IdError::TransferReceiptInvalid {
                    reason: TransferReceiptError::DuplicateCustodyLeg { leg: h.receive() },
                });
            }
        }
        Ok(Self {
            id,
            occurrence,
            from_op,
            to_op,
            from_key,
            to_key,
            units,
        })
    }

    pub const fn id(&self) -> TransferId {
        self.id
    }

    pub const fn occurrence(&self) -> OccurrenceId {
        self.occurrence
    }

    pub const fn from_op(&self) -> OperatorId {
        self.from_op
    }

    pub const fn to_op(&self) -> OperatorId {
        self.to_op
    }

    pub const fn from_key(&self) -> TenantDecedentKey {
        self.from_key
    }

    pub const fn to_key(&self) -> TenantDecedentKey {
        self.to_key
    }

    pub fn units(&self) -> &[UnitHandoff] {
        &self.units
    }

    /// Returns `true` if this receipt bridges the two decedent keys in either direction.
    pub fn bridges_decedent_keys(&self, a: TenantDecedentKey, b: TenantDecedentKey) -> bool {
        (self.from_key == a && self.to_key == b) || (self.from_key == b && self.to_key == a)
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.id.encode_canonical(out);
        self.occurrence.encode_canonical(out);
        self.from_op.encode_canonical(out);
        self.to_op.encode_canonical(out);
        self.from_key.encode_canonical(out);
        self.to_key.encode_canonical(out);
        let count_u32 = u32::try_from(self.units.len()).unwrap_or(u32::MAX);
        encode_u32(count_u32, out);
        for unit in &self.units {
            unit.encode_canonical(out);
        }
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(100 + self.units.len() * 96);
        self.encode_canonical(&mut out);
        out
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (id, rest) = TransferId::decode_canonical(input)?;
        let (occurrence, rest) = OccurrenceId::decode_canonical(rest)?;
        let (from_op, rest) = OperatorId::decode_canonical(rest)?;
        let (to_op, rest) = OperatorId::decode_canonical(rest)?;
        let (from_key, rest) = TenantDecedentKey::decode_canonical(rest)?;
        let (to_key, rest) = TenantDecedentKey::decode_canonical(rest)?;
        let (count_u32, mut rest) = decode_u32(rest, "TransferReceipt")?;
        let count = count_u32 as usize;
        if count > MAX_CANONICAL_VEC_LEN {
            return Err(IdError::CanonicalDecode {
                type_name: "TransferReceipt",
                detail: format!("unit count {count} exceeds max {MAX_CANONICAL_VEC_LEN}"),
            });
        }
        let mut units = Vec::with_capacity(count);
        for _ in 0..count {
            let (h, next) = UnitHandoff::decode_canonical(rest)?;
            units.push(h);
            rest = next;
        }
        let receipt = Self::new(id, occurrence, from_op, to_op, from_key, to_key, units)?;
        Ok((receipt, rest))
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "TransferReceipt")?;
        Ok(val)
    }
}

/// Guard `G-KEY` (`INV-ID-2`, refusal `246 KeySpaceMismatch`, exit `3`).
///
/// Validates whether two identifiers from `left` and `right` key spaces may be
/// joined. Cross-tenant `TenantDecedent` joins require a complete
/// `TransferReceipt`; `TenantParty` and `WorldSealer` never bridge across key
/// spaces.
pub fn validate_key_space_join(
    left: &KeySpace,
    right: &KeySpace,
    receipt: Option<&TransferReceipt>,
) -> Result<(), IdError> {
    if left == right {
        return Ok(());
    }
    match (left, right) {
        (KeySpace::TenantDecedent(_), KeySpace::TenantDecedent(_)) => {
            if receipt.is_some() {
                Ok(())
            } else {
                Err(IdError::KeySpaceMismatch {
                    left: left.clone(),
                    right: right.clone(),
                    reason: "cross-tenant TenantDecedentKey join requires a complete TransferReceipt",
                })
            }
        }
        (KeySpace::TenantParty(_), KeySpace::TenantParty(_)) => Err(IdError::KeySpaceMismatch {
            left: left.clone(),
            right: right.clone(),
            reason: "TenantPartyKey crosses no tenant; no party-key bridge is registered",
        }),
        (KeySpace::WorldSealer, _) | (_, KeySpace::WorldSealer) => Err(IdError::KeySpaceMismatch {
            left: left.clone(),
            right: right.clone(),
            reason: "WorldDecedentKey is sealer-only and never joins another key space",
        }),
        _ => Err(IdError::KeySpaceMismatch {
            left: left.clone(),
            right: right.clone(),
            reason: "key spaces have no registered bridge",
        }),
    }
}

/// Guard `G-KEY` specifically checking a cross-tenant join of two `TenantDecedentKey`s
/// against a `TransferReceipt` (refusal `246 KeySpaceMismatch`, exit `3`).
pub fn validate_decedent_key_bridge(
    left_tenant: &TenantId,
    left_key: TenantDecedentKey,
    right_tenant: &TenantId,
    right_key: TenantDecedentKey,
    receipt: Option<&TransferReceipt>,
) -> Result<(), IdError> {
    if left_tenant == right_tenant {
        return Ok(());
    }
    let left_space = KeySpace::TenantDecedent(left_tenant.clone());
    let right_space = KeySpace::TenantDecedent(right_tenant.clone());
    match receipt {
        Some(r) if r.bridges_decedent_keys(left_key, right_key) => Ok(()),
        Some(_) => Err(IdError::KeySpaceMismatch {
            left: left_space,
            right: right_space,
            reason: "TransferReceipt does not bridge the supplied TenantDecedentKeys",
        }),
        None => Err(IdError::KeySpaceMismatch {
            left: left_space,
            right: right_space,
            reason: "cross-tenant TenantDecedentKey join requires a complete TransferReceipt",
        }),
    }
}

// ============================================================================
// Subject Algebra: SubjectId, SubjectKind, SubjectSpec (INV-ID-5, Refusal 341)
// ============================================================================

/// Fieldless tag identifying the kind of a `SubjectId` (21 variants, plan §9.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SubjectKind {
    Case,
    Unit,
    Units,
    Batch,
    Space,
    Spaces,
    Right,
    Contract,
    Trust,
    Party,
    PriceList,
    Doc,
    Manifest,
    Policy,
    Card,
    Matter,
    Interlock,
    Discrepancy,
    Objection,
    BenefitClaim,
    Restore,
}

impl SubjectKind {
    /// Returns `true` for set-valued subject kinds whose digest is BLAKE3 over sorted members.
    pub const fn is_set_valued(&self) -> bool {
        matches!(
            self,
            Self::Units | Self::Batch | Self::Spaces | Self::Manifest
        )
    }

    pub const fn tag(&self) -> u8 {
        match self {
            Self::Case => 0,
            Self::Unit => 1,
            Self::Units => 2,
            Self::Batch => 3,
            Self::Space => 4,
            Self::Spaces => 5,
            Self::Right => 6,
            Self::Contract => 7,
            Self::Trust => 8,
            Self::Party => 9,
            Self::PriceList => 10,
            Self::Doc => 11,
            Self::Manifest => 12,
            Self::Policy => 13,
            Self::Card => 14,
            Self::Matter => 15,
            Self::Interlock => 16,
            Self::Discrepancy => 17,
            Self::Objection => 18,
            Self::BenefitClaim => 19,
            Self::Restore => 20,
        }
    }

    pub fn from_tag(tag: u8) -> Result<Self, IdError> {
        match tag {
            0 => Ok(Self::Case),
            1 => Ok(Self::Unit),
            2 => Ok(Self::Units),
            3 => Ok(Self::Batch),
            4 => Ok(Self::Space),
            5 => Ok(Self::Spaces),
            6 => Ok(Self::Right),
            7 => Ok(Self::Contract),
            8 => Ok(Self::Trust),
            9 => Ok(Self::Party),
            10 => Ok(Self::PriceList),
            11 => Ok(Self::Doc),
            12 => Ok(Self::Manifest),
            13 => Ok(Self::Policy),
            14 => Ok(Self::Card),
            15 => Ok(Self::Matter),
            16 => Ok(Self::Interlock),
            17 => Ok(Self::Discrepancy),
            18 => Ok(Self::Objection),
            19 => Ok(Self::BenefitClaim),
            20 => Ok(Self::Restore),
            other => Err(IdError::CanonicalDecode {
                type_name: "SubjectKind",
                detail: format!("unknown SubjectKind tag {other}"),
            }),
        }
    }
}

/// Concrete member list for a set-valued `SubjectId` (`Units`, `Batch`, `Spaces`, `Manifest`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SubjectMembers {
    Units(Vec<RemainsUnitId>),
    Batch(Vec<RemainsUnitId>),
    Spaces(Vec<SpaceId>),
    Manifest(Vec<Digest32>),
}

impl SubjectMembers {
    pub const fn kind(&self) -> SubjectKind {
        match self {
            Self::Units(_) => SubjectKind::Units,
            Self::Batch(_) => SubjectKind::Batch,
            Self::Spaces(_) => SubjectKind::Spaces,
            Self::Manifest(_) => SubjectKind::Manifest,
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Units(v) | Self::Batch(v) => v.len(),
            Self::Spaces(v) => v.len(),
            Self::Manifest(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Recompute the order-independent BLAKE3 digest of the sorted, duplicate-free member set.
    pub fn compute_digest(&self) -> Result<Digest32, IdError> {
        match self {
            Self::Units(v) => compute_sorted_set_digest(SubjectKind::Units, v, |u, buf| {
                u.encode_canonical(buf);
            }),
            Self::Batch(v) => compute_sorted_set_digest(SubjectKind::Batch, v, |u, buf| {
                u.encode_canonical(buf);
            }),
            Self::Spaces(v) => compute_sorted_set_digest(SubjectKind::Spaces, v, |s, buf| {
                s.encode_canonical(buf);
            }),
            Self::Manifest(v) => compute_sorted_set_digest(SubjectKind::Manifest, v, |d, buf| {
                d.encode_canonical(buf);
            }),
        }
    }
}

fn compute_sorted_set_digest<T, F>(
    kind: SubjectKind,
    members: &[T],
    encode_member: F,
) -> Result<Digest32, IdError>
where
    F: Fn(&T, &mut Vec<u8>),
{
    if members.is_empty() {
        return Err(IdError::SubjectSpecViolation {
            kind: SubjectViolationKind::EmptyMemberSet,
            detail: format!("set-valued subject {kind:?} requires at least one member"),
        });
    }
    if members.len() > usize::from(u16::MAX) {
        return Err(IdError::SubjectSpecViolation {
            kind: SubjectViolationKind::CardinalityExceeded {
                count: members.len(),
                max: u16::MAX,
            },
            detail: format!(
                "set-valued subject {kind:?} member count {} exceeds max {}",
                members.len(),
                u16::MAX
            ),
        });
    }
    let mut encoded: Vec<Vec<u8>> = Vec::with_capacity(members.len());
    for m in members {
        let mut buf = Vec::new();
        encode_member(m, &mut buf);
        encoded.push(buf);
    }
    encoded.sort();
    let has_dup = encoded.windows(2).any(|pair| pair[0] == pair[1]);
    if has_dup {
        return Err(IdError::SubjectSpecViolation {
            kind: SubjectViolationKind::DuplicateMember,
            detail: format!("duplicate member in set-valued subject {kind:?}"),
        });
    }
    let count_u32 = u32::try_from(encoded.len()).unwrap_or(u32::MAX);
    let mut payload = Vec::with_capacity(SUBJECT_SET_DOMAIN.len() + 5 + encoded.len() * 32);
    payload.extend_from_slice(SUBJECT_SET_DOMAIN);
    payload.push(kind.tag());
    encode_u32(count_u32, &mut payload);
    for item in &encoded {
        payload.extend_from_slice(item);
    }
    Ok(Digest32::blake3(&payload))
}

/// What a reserved act, interlock, or advisory is about (21 variants, plan §9.4, App. J.2).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SubjectId {
    Case(CaseId),
    Unit(RemainsUnitId),
    Units(Digest32),
    Batch(Digest32),
    Space(SpaceId),
    Spaces(Digest32),
    Right(RightId),
    Contract(ContractId),
    Trust(TrustId),
    Party(TenantPartyKey),
    PriceList(PriceListDigest),
    Doc(PublishedDocId),
    Manifest(Digest32),
    Policy(Digest32),
    Card(DecisionCardId),
    Matter(Digest32),
    Interlock(InterlockId),
    Discrepancy(DiscrepancyId),
    Objection(ObjectionId),
    BenefitClaim(BenefitClaimId),
    Restore(Digest32),
}

impl SubjectId {
    /// Return the fieldless `SubjectKind` tag of this subject.
    pub const fn kind(&self) -> SubjectKind {
        match self {
            Self::Case(_) => SubjectKind::Case,
            Self::Unit(_) => SubjectKind::Unit,
            Self::Units(_) => SubjectKind::Units,
            Self::Batch(_) => SubjectKind::Batch,
            Self::Space(_) => SubjectKind::Space,
            Self::Spaces(_) => SubjectKind::Spaces,
            Self::Right(_) => SubjectKind::Right,
            Self::Contract(_) => SubjectKind::Contract,
            Self::Trust(_) => SubjectKind::Trust,
            Self::Party(_) => SubjectKind::Party,
            Self::PriceList(_) => SubjectKind::PriceList,
            Self::Doc(_) => SubjectKind::Doc,
            Self::Manifest(_) => SubjectKind::Manifest,
            Self::Policy(_) => SubjectKind::Policy,
            Self::Card(_) => SubjectKind::Card,
            Self::Matter(_) => SubjectKind::Matter,
            Self::Interlock(_) => SubjectKind::Interlock,
            Self::Discrepancy(_) => SubjectKind::Discrepancy,
            Self::Objection(_) => SubjectKind::Objection,
            Self::BenefitClaim(_) => SubjectKind::BenefitClaim,
            Self::Restore(_) => SubjectKind::Restore,
        }
    }

    /// Build a `SubjectId::Units` from its sorted, duplicate-free member list.
    pub fn units_from_members(members: &[RemainsUnitId]) -> Result<Self, IdError> {
        Ok(Self::Units(compute_sorted_set_digest(
            SubjectKind::Units,
            members,
            |u, buf| u.encode_canonical(buf),
        )?))
    }

    /// Build a `SubjectId::Batch` from its sorted, duplicate-free member list.
    pub fn batch_from_members(members: &[RemainsUnitId]) -> Result<Self, IdError> {
        Ok(Self::Batch(compute_sorted_set_digest(
            SubjectKind::Batch,
            members,
            |u, buf| u.encode_canonical(buf),
        )?))
    }

    /// Build a `SubjectId::Spaces` from its sorted, duplicate-free member list.
    pub fn spaces_from_members(members: &[SpaceId]) -> Result<Self, IdError> {
        Ok(Self::Spaces(compute_sorted_set_digest(
            SubjectKind::Spaces,
            members,
            |s, buf| s.encode_canonical(buf),
        )?))
    }

    /// Build a `SubjectId::Manifest` from its sorted, duplicate-free member digest list.
    pub fn manifest_from_members(members: &[Digest32]) -> Result<Self, IdError> {
        Ok(Self::Manifest(compute_sorted_set_digest(
            SubjectKind::Manifest,
            members,
            |d, buf| d.encode_canonical(buf),
        )?))
    }

    /// Return the embedded set digest if this subject is set-valued.
    pub const fn set_digest(&self) -> Option<Digest32> {
        match self {
            Self::Units(d) | Self::Batch(d) | Self::Spaces(d) | Self::Manifest(d) => Some(*d),
            _ => None,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.push(self.kind().tag());
        match self {
            Self::Case(v) => v.encode_canonical(out),
            Self::Unit(v) => v.encode_canonical(out),
            Self::Units(d)
            | Self::Batch(d)
            | Self::Spaces(d)
            | Self::Manifest(d)
            | Self::Policy(d)
            | Self::Matter(d)
            | Self::Restore(d) => d.encode_canonical(out),
            Self::Space(v) => v.encode_canonical(out),
            Self::Right(v) => v.encode_canonical(out),
            Self::Contract(v) => v.encode_canonical(out),
            Self::Trust(v) => v.encode_canonical(out),
            Self::Party(v) => v.encode_canonical(out),
            Self::PriceList(v) => v.encode_canonical(out),
            Self::Doc(v) => v.encode_canonical(out),
            Self::Card(v) => v.encode_canonical(out),
            Self::Interlock(v) => v.encode_canonical(out),
            Self::Discrepancy(v) => v.encode_canonical(out),
            Self::Objection(v) => v.encode_canonical(out),
            Self::BenefitClaim(v) => v.encode_canonical(out),
        }
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(33);
        self.encode_canonical(&mut out);
        out
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), IdError> {
        let (tag, rest) = decode_u8(input, "SubjectId")?;
        let kind = SubjectKind::from_tag(tag)?;
        match kind {
            SubjectKind::Case => {
                let (v, r) = CaseId::decode_canonical(rest)?;
                Ok((Self::Case(v), r))
            }
            SubjectKind::Unit => {
                let (v, r) = RemainsUnitId::decode_canonical(rest)?;
                Ok((Self::Unit(v), r))
            }
            SubjectKind::Units => {
                let (d, r) = Digest32::decode_canonical(rest)?;
                Ok((Self::Units(d), r))
            }
            SubjectKind::Batch => {
                let (d, r) = Digest32::decode_canonical(rest)?;
                Ok((Self::Batch(d), r))
            }
            SubjectKind::Space => {
                let (v, r) = SpaceId::decode_canonical(rest)?;
                Ok((Self::Space(v), r))
            }
            SubjectKind::Spaces => {
                let (d, r) = Digest32::decode_canonical(rest)?;
                Ok((Self::Spaces(d), r))
            }
            SubjectKind::Right => {
                let (v, r) = RightId::decode_canonical(rest)?;
                Ok((Self::Right(v), r))
            }
            SubjectKind::Contract => {
                let (v, r) = ContractId::decode_canonical(rest)?;
                Ok((Self::Contract(v), r))
            }
            SubjectKind::Trust => {
                let (v, r) = TrustId::decode_canonical(rest)?;
                Ok((Self::Trust(v), r))
            }
            SubjectKind::Party => {
                let (v, r) = TenantPartyKey::decode_canonical(rest)?;
                Ok((Self::Party(v), r))
            }
            SubjectKind::PriceList => {
                let (v, r) = PriceListDigest::decode_canonical(rest)?;
                Ok((Self::PriceList(v), r))
            }
            SubjectKind::Doc => {
                let (v, r) = PublishedDocId::decode_canonical(rest)?;
                Ok((Self::Doc(v), r))
            }
            SubjectKind::Manifest => {
                let (d, r) = Digest32::decode_canonical(rest)?;
                Ok((Self::Manifest(d), r))
            }
            SubjectKind::Policy => {
                let (d, r) = Digest32::decode_canonical(rest)?;
                Ok((Self::Policy(d), r))
            }
            SubjectKind::Card => {
                let (v, r) = DecisionCardId::decode_canonical(rest)?;
                Ok((Self::Card(v), r))
            }
            SubjectKind::Matter => {
                let (d, r) = Digest32::decode_canonical(rest)?;
                Ok((Self::Matter(d), r))
            }
            SubjectKind::Interlock => {
                let (v, r) = InterlockId::decode_canonical(rest)?;
                Ok((Self::Interlock(v), r))
            }
            SubjectKind::Discrepancy => {
                let (v, r) = DiscrepancyId::decode_canonical(rest)?;
                Ok((Self::Discrepancy(v), r))
            }
            SubjectKind::Objection => {
                let (v, r) = ObjectionId::decode_canonical(rest)?;
                Ok((Self::Objection(v), r))
            }
            SubjectKind::BenefitClaim => {
                let (v, r) = BenefitClaimId::decode_canonical(rest)?;
                Ok((Self::BenefitClaim(v), r))
            }
            SubjectKind::Restore => {
                let (d, r) = Digest32::decode_canonical(rest)?;
                Ok((Self::Restore(d), r))
            }
        }
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, IdError> {
        let (val, rest) = Self::decode_canonical(input)?;
        ensure_consumed(rest, "SubjectId")?;
        Ok(val)
    }
}

/// Alias matching plan §7.4 `Claim.subject: SubjectRef`.
pub type SubjectRef = SubjectId;

/// Admissible cardinality for a reserved-act row's subject (plan §9.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SubjectCardinality {
    One,
    ExactSet { max: u16 },
}

/// Admissible scope for a reserved-act row's subject (plan §9.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SubjectScope {
    Tenant,
    TenantPair { via: TransferId },
    Corporate { entity: EntityId },
    Sealed,
}

/// Which digest each signature phase binds (plan §9.4, R3-M21).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BindTarget {
    SubjectOnly,
    SubjectAndMembers,
    SubjectAndPacket,
    SubjectMembersAndPacket,
}

/// Per-phase binding requirements for a reserved-act row (plan §9.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PhaseBinding {
    pub authorization: BindTarget,
    pub performance: BindTarget,
    pub observation: BindTarget,
}

/// Each reserved-act row's admissible subject contract (plan §9.4, INV-ID-5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SubjectSpec {
    pub kind: SubjectKind,
    pub cardinality: SubjectCardinality,
    pub scope: SubjectScope,
    pub binding: PhaseBinding,
}

impl SubjectSpec {
    /// Validate a `SubjectId`, optional member list, and runtime scope against this spec.
    ///
    /// Every failure returns `IdError::SubjectSpecViolation` (refusal `341`, exit `7`).
    pub fn validate(
        &self,
        subject: &SubjectId,
        members: Option<&SubjectMembers>,
        actual_scope: &SubjectScope,
    ) -> Result<(), IdError> {
        if subject.kind() != self.kind {
            return Err(IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::KindMismatch {
                    expected: self.kind,
                    actual: subject.kind(),
                },
                detail: format!(
                    "expected subject kind {:?}, got {:?}",
                    self.kind,
                    subject.kind()
                ),
            });
        }
        if actual_scope != &self.scope {
            return Err(IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::ScopeMismatch,
                detail: format!(
                    "expected subject scope {:?}, got {:?}",
                    self.scope, actual_scope
                ),
            });
        }
        match self.cardinality {
            SubjectCardinality::One => {
                if subject.kind().is_set_valued() || members.is_some() {
                    return Err(IdError::SubjectSpecViolation {
                        kind: SubjectViolationKind::CardinalityMismatch,
                        detail:
                            "SubjectCardinality::One rejects set-valued subjects or member lists"
                                .to_string(),
                    });
                }
            }
            SubjectCardinality::ExactSet { max } => {
                let expected_digest =
                    subject
                        .set_digest()
                        .ok_or_else(|| IdError::SubjectSpecViolation {
                            kind: SubjectViolationKind::CardinalityMismatch,
                            detail: format!(
                                "ExactSet requires a set-valued SubjectId, got {:?}",
                                subject.kind()
                            ),
                        })?;
                let member_list = members.ok_or_else(|| IdError::SubjectSpecViolation {
                    kind: SubjectViolationKind::CardinalityMismatch,
                    detail: "ExactSet requires the explicit member list for digest verification"
                        .to_string(),
                })?;
                if member_list.kind() != subject.kind() {
                    return Err(IdError::SubjectSpecViolation {
                        kind: SubjectViolationKind::KindMismatch {
                            expected: subject.kind(),
                            actual: member_list.kind(),
                        },
                        detail: format!(
                            "member list kind {:?} does not match subject kind {:?}",
                            member_list.kind(),
                            subject.kind()
                        ),
                    });
                }
                if member_list.is_empty() {
                    return Err(IdError::SubjectSpecViolation {
                        kind: SubjectViolationKind::EmptyMemberSet,
                        detail: "ExactSet member list cannot be empty".to_string(),
                    });
                }
                if member_list.len() > usize::from(max) {
                    return Err(IdError::SubjectSpecViolation {
                        kind: SubjectViolationKind::CardinalityExceeded {
                            count: member_list.len(),
                            max,
                        },
                        detail: format!(
                            "member count {} exceeds SubjectCardinality::ExactSet max {}",
                            member_list.len(),
                            max
                        ),
                    });
                }
                let recomputed = member_list.compute_digest()?;
                if recomputed != expected_digest {
                    return Err(IdError::SubjectSpecViolation {
                        kind: SubjectViolationKind::MemberDigestMismatch,
                        detail: format!(
                            "recomputed member digest {recomputed} disagrees with subject digest {expected_digest}"
                        ),
                    });
                }
            }
        }
        Ok(())
    }
}

// ============================================================================
// Unit tests (`unit:fdcare-core::ids`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blake3_matches_official_b3sum_vectors() {
        let vectors: &[(usize, &str)] = &[
            (
                0,
                "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
            ),
            (
                1,
                "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213",
            ),
            (
                64,
                "4eed7141ea4a5cd4b788606bd23f46e212af9cacebacdc7d1f4c6dc7f2511b98",
            ),
            (
                1023,
                "10108970eeda3eb932baac1428c7a2163b0e924c9a9e25b35bba72b28f70bd11",
            ),
            (
                1024,
                "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7",
            ),
            (
                1025,
                "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444",
            ),
            (
                2048,
                "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a",
            ),
            (
                4097,
                "9b4052b38f1c5fc8b1f9ff7ac7b27cd242487b3d890d15c96a1c25b8aa0fb995",
            ),
        ];
        for &(len, expected_hex) in vectors {
            let input: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            let digest = Digest32::blake3(&input);
            assert_eq!(
                digest.to_hex(),
                expected_hex,
                "BLAKE3 mismatch at len={len}"
            );
        }
    }

    #[test]
    fn blake3_keyed_matches_official_b3sum_vectors() {
        let mut key = [0u8; 32];
        for (i, b) in key.iter_mut().enumerate() {
            *b = i as u8;
        }
        assert_eq!(
            Digest32::blake3_keyed(&key, b"hello keyed blake3").to_hex(),
            "4a46ee42a3b244fa379a36b682f224770e1e318d51f4899458e8d250d4f1b8f7"
        );
        let long_input: Vec<u8> = (0..2049).map(|i| (i % 251) as u8).collect();
        assert_eq!(
            Digest32::blake3_keyed(&key, &long_input).to_hex(),
            "5442eec85e3fd173dcff07c39cd8cff9689f17224471e655618ed728cf03b056"
        );
    }

    #[test]
    fn anchor_ref_golden_equals_blake3_of_canonical_anchor_bytes() {
        let mut d1 = [0u8; 32];
        let mut d2 = [0u8; 32];
        for i in 0..32 {
            d1[i] = i as u8;
            d2[i] = (i + 32) as u8;
        }
        let entries = vec![
            AnchorEntry::new("CELL-CUSTODY", 42, Digest32::from_bytes(d1)).expect("valid entry"),
            AnchorEntry::new("CELL-CLAIM", 118, Digest32::from_bytes(d2)).expect("valid entry"),
        ];
        let canonical = encode_canonical_anchor_bytes(&entries).expect("encode anchor");
        assert_eq!(canonical.len(), 120);
        assert_eq!(
            decode_canonical_anchor_bytes(&canonical).expect("decode anchor"),
            entries
        );
        let anchor_ref = AnchorRef::from_anchor_entries(&entries).expect("anchor ref");
        let direct_ref = AnchorRef::from_canonical_anchor_bytes(&canonical);
        assert_eq!(anchor_ref, direct_ref);
        assert_eq!(
            anchor_ref.as_digest().to_hex(),
            "1f41cf2968f62eef47295bda6f62f6f7b7bb72fffb60c34810409e6e4b60b3ea"
        );
        let bytes = anchor_ref.to_canonical_bytes();
        assert_eq!(
            AnchorRef::from_canonical_bytes(&bytes).expect("round-trip"),
            anchor_ref
        );
    }

    #[test]
    fn set_subject_digest_is_order_independent_and_rejects_duplicates() {
        let u1 = RemainsUnitId::mint(10);
        let u2 = RemainsUnitId::mint(20);
        let u3 = RemainsUnitId::mint(30);

        let a = SubjectId::units_from_members(&[u1, u2, u3]).expect("units abc");
        let b = SubjectId::units_from_members(&[u3, u1, u2]).expect("units cab");
        let c = SubjectId::units_from_members(&[u2, u3, u1]).expect("units bca");
        assert_eq!(a, b);
        assert_eq!(b, c);

        // Batch domain separates from Units even with identical members.
        let batch = SubjectId::batch_from_members(&[u1, u2, u3]).expect("batch");
        assert_ne!(a.set_digest(), batch.set_digest());

        // Duplicate members refuse with 341.
        let dup = SubjectId::units_from_members(&[u1, u2, u1]).expect_err("dup refused");
        assert_eq!(dup.refusal_code(), Some(341));
        assert_eq!(dup.exit_code(), Some(7));
        assert!(matches!(
            dup,
            IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::DuplicateMember,
                ..
            }
        ));

        // Empty member set refuses with 341.
        let empty = SubjectId::units_from_members(&[]).expect_err("empty refused");
        assert_eq!(empty.refusal_code(), Some(341));
        assert!(matches!(
            empty,
            IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::EmptyMemberSet,
                ..
            }
        ));

        // Spaces and Manifest order independence.
        let s1 = SpaceId::new(SiteId::mint(1), SectionId::mint(2), 10);
        let s2 = SpaceId::new(SiteId::mint(1), SectionId::mint(2), 11);
        assert_eq!(
            SubjectId::spaces_from_members(&[s1, s2]).expect("spaces 12"),
            SubjectId::spaces_from_members(&[s2, s1]).expect("spaces 21")
        );
        let m1 = Digest32::blake3(b"summary-1");
        let m2 = Digest32::blake3(b"summary-2");
        assert_eq!(
            SubjectId::manifest_from_members(&[m1, m2]).expect("manifest 12"),
            SubjectId::manifest_from_members(&[m2, m1]).expect("manifest 21")
        );
    }

    #[test]
    fn subject_spec_validate_checks_kind_cardinality_max_scope_and_digest() {
        let binding = PhaseBinding {
            authorization: BindTarget::SubjectMembersAndPacket,
            performance: BindTarget::SubjectMembersAndPacket,
            observation: BindTarget::SubjectAndMembers,
        };
        let entity = EntityId::mint("CORP-SCI-01").expect("entity");
        let manifest_spec = SubjectSpec {
            kind: SubjectKind::Manifest,
            cardinality: SubjectCardinality::ExactSet { max: 2 },
            scope: SubjectScope::Corporate {
                entity: entity.clone(),
            },
            binding,
        };

        let m1 = Digest32::blake3(b"post-1");
        let m2 = Digest32::blake3(b"post-2");
        let m3 = Digest32::blake3(b"post-3");
        let subj = SubjectId::manifest_from_members(&[m1, m2]).expect("manifest");
        let members = SubjectMembers::Manifest(vec![m2, m1]);

        // Valid manifest passes.
        assert!(
            manifest_spec
                .validate(
                    &subj,
                    Some(&members),
                    &SubjectScope::Corporate {
                        entity: entity.clone()
                    }
                )
                .is_ok()
        );

        // 1. Wrong kind -> 341.
        let err = manifest_spec
            .validate(
                &SubjectId::Case(CaseId::mint(1)),
                None,
                &SubjectScope::Corporate {
                    entity: entity.clone(),
                },
            )
            .expect_err("wrong kind");
        assert_eq!(err.refusal_code(), Some(341));
        assert!(matches!(
            err,
            IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::KindMismatch { .. },
                ..
            }
        ));

        // 2. Scope mismatch -> 341.
        let err = manifest_spec
            .validate(&subj, Some(&members), &SubjectScope::Tenant)
            .expect_err("wrong scope");
        assert_eq!(err.refusal_code(), Some(341));
        assert!(matches!(
            err,
            IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::ScopeMismatch,
                ..
            }
        ));

        // 3. Cardinality mismatch (ExactSet missing members).
        let err = manifest_spec
            .validate(
                &subj,
                None,
                &SubjectScope::Corporate {
                    entity: entity.clone(),
                },
            )
            .expect_err("missing members");
        assert_eq!(err.refusal_code(), Some(341));
        assert!(matches!(
            err,
            IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::CardinalityMismatch,
                ..
            }
        ));

        // 4. Cardinality > max -> 341.
        let big_subj = SubjectId::manifest_from_members(&[m1, m2, m3]).expect("3 members");
        let big_members = SubjectMembers::Manifest(vec![m1, m2, m3]);
        let err = manifest_spec
            .validate(
                &big_subj,
                Some(&big_members),
                &SubjectScope::Corporate {
                    entity: entity.clone(),
                },
            )
            .expect_err("over max");
        assert_eq!(err.refusal_code(), Some(341));
        assert!(matches!(
            err,
            IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::CardinalityExceeded { count: 3, max: 2 },
                ..
            }
        ));

        // 5. Wrong member digest -> 341.
        let wrong_members = SubjectMembers::Manifest(vec![m1, m3]);
        let err = manifest_spec
            .validate(
                &subj,
                Some(&wrong_members),
                &SubjectScope::Corporate {
                    entity: entity.clone(),
                },
            )
            .expect_err("wrong digest");
        assert_eq!(err.refusal_code(), Some(341));
        assert!(matches!(
            err,
            IdError::SubjectSpecViolation {
                kind: SubjectViolationKind::MemberDigestMismatch,
                ..
            }
        ));

        // 6. SubjectCardinality::One rejects member list.
        let unit_spec = SubjectSpec {
            kind: SubjectKind::Unit,
            cardinality: SubjectCardinality::One,
            scope: SubjectScope::Tenant,
            binding,
        };
        assert!(
            unit_spec
                .validate(
                    &SubjectId::Unit(RemainsUnitId::mint(7)),
                    None,
                    &SubjectScope::Tenant
                )
                .is_ok()
        );
        let err = unit_spec
            .validate(
                &SubjectId::Unit(RemainsUnitId::mint(7)),
                Some(&SubjectMembers::Units(vec![RemainsUnitId::mint(7)])),
                &SubjectScope::Tenant,
            )
            .expect_err("One with members");
        assert_eq!(err.refusal_code(), Some(341));
    }

    #[test]
    fn transfer_receipt_enforces_complete_bilateral_invariants() {
        let tag_out = TagDigest::from_digest(Digest32::blake3(b"tag-release-1"));
        let tag_in = TagDigest::from_digest(Digest32::blake3(b"tag-receipt-1"));

        // Equal opposite-sided legs refuse.
        let bad_handoff = UnitHandoff::new(
            RemainsUnitId::mint(1),
            RemainsUnitId::mint(2),
            tag_out,
            tag_in,
            CustodyLegId::mint(99),
            CustodyLegId::mint(99),
        )
        .expect_err("identical legs");
        assert!(matches!(
            bad_handoff,
            IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::IdenticalCustodyLegs { .. }
            }
        ));

        let good_handoff = UnitHandoff::new(
            RemainsUnitId::mint(1),
            RemainsUnitId::mint(2),
            tag_out,
            tag_in,
            CustodyLegId::mint(100),
            CustodyLegId::mint(101),
        )
        .expect("good handoff");

        let from_key = TenantDecedentKey::derive_from_salt_and_nonce(&[1u8; 32], &[10u8; 32]);
        let to_key = TenantDecedentKey::derive_from_salt_and_nonce(&[2u8; 32], &[20u8; 32]);

        // Empty units refuse.
        let err = TransferReceipt::new(
            TransferId::mint(1),
            OccurrenceId::mint(5),
            OperatorId::mint(1),
            OperatorId::mint(2),
            from_key,
            to_key,
            vec![],
        )
        .expect_err("empty units");
        assert!(matches!(
            err,
            IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::EmptyUnits
            }
        ));

        // Same operator refuses.
        let err = TransferReceipt::new(
            TransferId::mint(1),
            OccurrenceId::mint(5),
            OperatorId::mint(1),
            OperatorId::mint(1),
            from_key,
            to_key,
            vec![good_handoff],
        )
        .expect_err("same op");
        assert!(matches!(
            err,
            IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::SameOperator { .. }
            }
        ));

        // Identical cross-tenant keys refuse.
        let err = TransferReceipt::new(
            TransferId::mint(1),
            OccurrenceId::mint(5),
            OperatorId::mint(1),
            OperatorId::mint(2),
            from_key,
            from_key,
            vec![good_handoff],
        )
        .expect_err("same key");
        assert!(matches!(
            err,
            IdError::TransferReceiptInvalid {
                reason: TransferReceiptError::CrossTenantKeysIdentical
            }
        ));

        // Complete valid receipt round-trips canonically.
        let receipt = TransferReceipt::new(
            TransferId::mint(7),
            OccurrenceId::mint(55),
            OperatorId::mint(1),
            OperatorId::mint(2),
            from_key,
            to_key,
            vec![good_handoff],
        )
        .expect("valid receipt");
        let bytes = receipt.to_canonical_bytes();
        let decoded = TransferReceipt::from_canonical_bytes(&bytes).expect("decode receipt");
        assert_eq!(decoded, receipt);
    }

    #[test]
    fn key_space_join_guard_refuses_246_without_registered_bridge() {
        let t1 = TenantId::mint("T-ALPHA").expect("t1");
        let t2 = TenantId::mint("T-BETA").expect("t2");
        let k1 = TenantDecedentKey::derive_from_salt_and_nonce(&[1u8; 32], &[11u8; 32]);
        let k2 = TenantDecedentKey::derive_from_salt_and_nonce(&[2u8; 32], &[22u8; 32]);
        let k3 = TenantDecedentKey::derive_from_salt_and_nonce(&[3u8; 32], &[33u8; 32]);

        // Cross-tenant decedent join without TransferReceipt -> 246 exit 3.
        let err =
            validate_decedent_key_bridge(&t1, k1, &t2, k2, None).expect_err("missing receipt");
        assert_eq!(err.refusal_code(), Some(246));
        assert_eq!(err.exit_code(), Some(3));
        assert!(err.fix_hint().contains("fdcare key show"));

        // With valid TransferReceipt -> Ok.
        let handoff = UnitHandoff::new(
            RemainsUnitId::mint(1),
            RemainsUnitId::mint(2),
            TagDigest::from_digest(Digest32::blake3(b"r")),
            TagDigest::from_digest(Digest32::blake3(b"i")),
            CustodyLegId::mint(1),
            CustodyLegId::mint(2),
        )
        .expect("handoff");
        let receipt = TransferReceipt::new(
            TransferId::mint(1),
            OccurrenceId::mint(1),
            OperatorId::mint(1),
            OperatorId::mint(2),
            k1,
            k2,
            vec![handoff],
        )
        .expect("receipt");
        assert!(validate_decedent_key_bridge(&t1, k1, &t2, k2, Some(&receipt)).is_ok());

        // Receipt for different decedent pair -> 246.
        let err = validate_decedent_key_bridge(&t1, k1, &t2, k3, Some(&receipt))
            .expect_err("wrong receipt");
        assert_eq!(err.refusal_code(), Some(246));

        // TenantPartyKey crosses no tenant even if a receipt is supplied -> 246.
        let err = validate_key_space_join(
            &KeySpace::TenantParty(t1.clone()),
            &KeySpace::TenantParty(t2.clone()),
            Some(&receipt),
        )
        .expect_err("party crosses no tenant");
        assert_eq!(err.refusal_code(), Some(246));

        // WorldSealer never joins TenantDecedent -> 246.
        let err = validate_key_space_join(
            &KeySpace::WorldSealer,
            &KeySpace::TenantDecedent(t1),
            Some(&receipt),
        )
        .expect_err("sealer never joins");
        assert_eq!(err.refusal_code(), Some(246));
    }

    #[test]
    fn protected_label_marker_implemented_on_pseudonymous_keys() {
        fn assert_protected<T: ProtectedLabel>(v: &T) {
            assert!(v.requires_protected_label());
            assert!(!v.key_space_kind().is_empty());
        }
        assert_protected(&TenantDecedentKey::derive_from_salt_and_nonce(
            &[1u8; 32], &[2u8; 32],
        ));
        assert_protected(&TenantPartyKey::derive_from_salt_and_nonce(
            &[1u8; 32], &[2u8; 32],
        ));
        assert_protected(&RemainsUnitId::mint(42));
        assert_protected(&TagDigest::from_digest(Digest32::blake3(b"tag")));
        assert_protected(&CaseId::mint(7));
    }

    #[test]
    fn canonical_round_trip_for_every_id_type() {
        let d = Digest32::blake3(b"canonical-id-roundtrip");
        assert_eq!(
            Digest32::from_canonical_bytes(&d.to_canonical_bytes()).expect("Digest32"),
            d
        );
        let s = Sha256::from_bytes(*d.as_bytes());
        assert_eq!(
            Sha256::from_canonical_bytes(&s.to_canonical_bytes()).expect("Sha256"),
            s
        );

        let claim = ClaimId::from_digest(d);
        assert_eq!(
            ClaimId::from_canonical_bytes(&claim.to_canonical_bytes()).expect("ClaimId"),
            claim
        );
        let meas = MeasurandId::mint("deaths.all_cause").expect("MeasurandId");
        assert_eq!(
            MeasurandId::from_canonical_bytes(&meas.to_canonical_bytes()).expect("MeasurandId"),
            meas
        );
        let ed = EditionId::mint("US-TX-2026-SYNTH").expect("EditionId");
        assert_eq!(
            EditionId::from_canonical_bytes(&ed.to_canonical_bytes()).expect("EditionId"),
            ed
        );
        let world = WorldRef::new(
            WorldKind::Sim,
            WorldInstance::mint("W-0001").expect("WorldInstance"),
        );
        assert_eq!(
            WorldRef::from_canonical_bytes(&world.to_canonical_bytes()).expect("WorldRef"),
            world
        );

        let space = SpaceId::new(SiteId::mint(101), SectionId::mint(4), 22);
        assert_eq!(
            SpaceId::from_canonical_bytes(&space.to_canonical_bytes()).expect("SpaceId"),
            space
        );

        let wdk = WorldDecedentKey::sealer_derive(&[9u8; 32], &[8u8; 32]);
        assert!(
            WorldDecedentKey::from_canonical_bytes(&wdk.to_canonical_bytes()).expect("WDK") == wdk
        );

        // Every SubjectId variant round-trips cleanly.
        let party = TenantPartyKey::derive_from_salt_and_nonce(&[4u8; 32], &[5u8; 32]);
        let subjects = [
            SubjectId::Case(CaseId::mint(1)),
            SubjectId::Unit(RemainsUnitId::mint(2)),
            SubjectId::Units(d),
            SubjectId::Batch(d),
            SubjectId::Space(space),
            SubjectId::Spaces(d),
            SubjectId::Right(RightId::mint(3)),
            SubjectId::Contract(ContractId::mint(4)),
            SubjectId::Trust(TrustId::mint(5)),
            SubjectId::Party(party),
            SubjectId::PriceList(PriceListDigest::from_digest(d)),
            SubjectId::Doc(PublishedDocId::from_digest(d)),
            SubjectId::Manifest(d),
            SubjectId::Policy(d),
            SubjectId::Card(DecisionCardId::mint(6)),
            SubjectId::Matter(d),
            SubjectId::Interlock(InterlockId::mint(7)),
            SubjectId::Discrepancy(DiscrepancyId::mint(8)),
            SubjectId::Objection(ObjectionId::mint(9)),
            SubjectId::BenefitClaim(BenefitClaimId::mint(10)),
            SubjectId::Restore(d),
        ];
        for subj in subjects {
            let bytes = subj.to_canonical_bytes();
            assert_eq!(
                SubjectId::from_canonical_bytes(&bytes).expect("SubjectId round-trip"),
                subj
            );
        }

        // Trailing bytes rejected.
        let mut bad = space.to_canonical_bytes();
        bad.push(0xFF);
        assert!(SpaceId::from_canonical_bytes(&bad).is_err());

        // Empty or control-char slug rejected.
        assert!(EditionId::mint("").is_err());
        assert!(EditionId::mint("TX\nBAD").is_err());
    }
}
