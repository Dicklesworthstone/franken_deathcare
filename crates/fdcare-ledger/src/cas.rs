//! Content-addressed object store (`FMT-CAS-1`, 4 MiB fanout-16 Merkle tree, root last),
//! `DocRef` derived-lane construction, pinning/GC, digest verification, and direct-identifier
//! ingress guard for `fdcare-ledger` (plan §12.3–§12.5, `BD-012`, `BD-031`).
//!
//! # Layer law (S1)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero `serde`, zero `asupersync`, zero direct
//! OS I/O. All persistence flows through [`crate::ledger::Store`].
//!
//! # Derived lane compile-fail guard (`DocRef`, plan §12.4, §32.4)
//!
//! Writers cannot forge a [`DerivedLane`] directly; every `DocRef` lane is derived strictly
//! through [`storage_lane`]:
//!
//! ```compile_fail,E0423
//! use fdcare_core::rights::LicenceLane;
//! use fdcare_ledger::cas::DerivedLane;
//! let _forged = DerivedLane(LicenceLane::CoreT0T1);
//! ```

use std::fmt;

use fdcare_core::ids::{Digest32, ProtectedLabel, Sha256, TenantId};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::rights::{LicenceLane, SourceRights};

/// Maximum single raw CAS body size accepted at BD-012 (matches 16 MiB frame ceiling).
pub const MAX_CAS_OBJECT_BYTES: usize = 16 * 1024 * 1024;

/// Normative `FMT-CAS-1` chunk size (4 MiB, plan §12.4).
pub const CAS_CHUNK_SIZE: usize = 4 * 1024 * 1024;

/// Normative `FMT-CAS-1` Merkle tree branching factor (fanout 16, plan §12.4).
pub const CAS_MERKLE_FANOUT: usize = 16;

/// Canonical magic bytes for `FMT-CAS-1` persisted chunked object manifests.
pub const FMT_CAS_MAGIC: [u8; 4] = *b"FDCS";

/// Canonical format version for `FMT-CAS-1` manifests (`N = 1`).
pub const FMT_CAS_VERSION: u16 = 1;

/// Previous canonical format version `N - 1` accepted by the `FMT-CAS-1` reader (ADR-LEDGER-03).
pub const FMT_CAS_VERSION_PREV: u16 = 0;

/// Maximum chunk count decoded from one `FMT-CAS-1` manifest (allocation bound, ADR-LEDGER-03).
pub const MAX_CAS_CHUNKS: usize = 65_536;

/// Maximum byte length of a validated [`Url`] locator.
pub const MAX_URL_LEN: usize = 2_048;

const CAS_MERKLE_NODE_DOMAIN: &[u8] = b"FDCARE-FMT-CAS-1-NODE\0";
const CAS_MERKLE_ROOT_DOMAIN: &[u8] = b"FDCARE-FMT-CAS-1-ROOT\0";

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

// ============================================================================
// FMT-CAS-1: 4 MiB Chunks, Fanout-16 Merkle Tree, Root Last (plan §12.4, BD-031)
// ============================================================================

/// Error produced by pure `FMT-CAS-1` encoding, decoding, or `DocRef` lane derivation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CasError {
    /// `FMT-CAS-1` manifest bytes are truncated, malformed, oversize, or fail root verification (`235`).
    MalformedManifest { detail: String },
    /// Invalid or control-character-bearing [`Url`] locator (`248`).
    InvalidUrl { detail: String },
    /// T3 / policy-excluded source rights cannot be assigned a storage lane (`257`).
    ExcludedSourceLane { detail: String },
}

impl CasError {
    /// Catalogue refusal code (`235`, `248`, `257`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::MalformedManifest { .. } => 235,
            Self::InvalidUrl { .. } => 248,
            Self::ExcludedSourceLane { .. } => 257,
        }
    }

    /// CLI exit code (`8`, `3`, `7`).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::MalformedManifest { .. } => 8,
            Self::InvalidUrl { .. } => 3,
            Self::ExcludedSourceLane { .. } => 7,
        }
    }
}

impl fmt::Display for CasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedManifest { detail } => {
                write!(f, "FDCARE-REF-235 DigestMismatch (FMT-CAS-1): {detail}")
            }
            Self::InvalidUrl { detail } => {
                write!(f, "FDCARE-REF-248 invalid DocRef locator URL: {detail}")
            }
            Self::ExcludedSourceLane { detail } => {
                write!(
                    f,
                    "FDCARE-REF-257 excluded T3 source cannot enter storage lane: {detail}"
                )
            }
        }
    }
}

impl std::error::Error for CasError {}

/// Content-addressed chunked object descriptor (`FMT-CAS-1`, plan §12.4).
///
/// Payloads are split into [`CAS_CHUNK_SIZE`] (4 MiB) chunks addressed by `L-01` BLAKE3,
/// reduced by a fanout-16 Merkle tree ([`CAS_MERKLE_FANOUT`]), with `root` committed last.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CasObject {
    pub root: Digest32,
    pub chunks: Vec<Digest32>,
}

/// Persisted `FMT-CAS-1` manifest binding total byte length to a [`CasObject`] (root encoded last).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CasManifest {
    pub total_bytes: u64,
    pub object: CasObject,
}

/// Receipt returned when writing a chunked `FMT-CAS-1` object into a [`crate::ledger::Store`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CasPutReceipt {
    pub manifest: CasManifest,
    pub chunks_written: usize,
    pub chunks_deduped: usize,
    pub root_deduped: bool,
}

/// Summary of an unpinned CAS garbage-collection sweep.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CasGcReport {
    pub pinned_objects: usize,
    pub reclaimed_objects: usize,
    pub reclaimed_bytes: u64,
}

/// Compute the height (number of fanout-16 internal reduction levels) for `chunk_count` leaves.
///
/// - `0` or `1` chunk -> height `0` (direct root commitment)
/// - `2..=16` chunks -> height `1` (one fanout-16 internal node)
/// - `17..=256` chunks -> height `2` (two levels, e.g. `17` chunks -> `[node(0..16), node(16..17)] -> root`)
#[must_use]
pub fn merkle_tree_height(chunk_count: usize) -> u8 {
    if chunk_count <= 1 {
        return 0;
    }
    let mut n = chunk_count;
    let mut height = 0u8;
    while n > 1 {
        n = n.div_ceil(CAS_MERKLE_FANOUT);
        height = height.saturating_add(1);
    }
    height
}

/// Compute the canonical `FMT-CAS-1` fanout-16 Merkle root over `chunks` and `total_bytes`
/// using lifted `L-01` BLAKE3 (`fdcare_core::lift::hash::Blake3`).
#[must_use]
pub fn compute_merkle_root(chunks: &[Digest32], total_bytes: u64) -> Digest32 {
    if chunks.is_empty() {
        let mut h = Blake3::new();
        h.update(CAS_MERKLE_ROOT_DOMAIN);
        h.update(&0u64.to_le_bytes());
        h.update(&total_bytes.to_le_bytes());
        return Digest32::from_bytes(h.finalize().0);
    }

    let mut level: Vec<Digest32> = chunks.to_vec();
    let mut level_idx: u8 = 1;
    while level.len() > 1 {
        let mut next_level = Vec::with_capacity(level.len().div_ceil(CAS_MERKLE_FANOUT));
        for group in level.chunks(CAS_MERKLE_FANOUT) {
            let mut h = Blake3::new();
            h.update(CAS_MERKLE_NODE_DOMAIN);
            h.update(&[level_idx, group.len() as u8]);
            for child in group {
                h.update(child.as_bytes());
            }
            next_level.push(Digest32::from_bytes(h.finalize().0));
        }
        level = next_level;
        level_idx = level_idx.saturating_add(1);
    }

    let top = level[0];
    let mut root_h = Blake3::new();
    root_h.update(CAS_MERKLE_ROOT_DOMAIN);
    root_h.update(&(chunks.len() as u64).to_le_bytes());
    root_h.update(&total_bytes.to_le_bytes());
    root_h.update(top.as_bytes());
    Digest32::from_bytes(root_h.finalize().0)
}

impl CasObject {
    /// Build a [`CasObject`] from ordered chunk digests and exact `total_bytes`.
    #[must_use]
    pub fn from_chunk_digests(chunks: Vec<Digest32>, total_bytes: u64) -> Self {
        let root = compute_merkle_root(&chunks, total_bytes);
        Self { root, chunks }
    }

    /// Build a [`CasObject`] from raw bytes using the normative 4 MiB [`CAS_CHUNK_SIZE`].
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::from_bytes_with_chunk_size(bytes, CAS_CHUNK_SIZE)
    }

    /// Build a [`CasObject`] from raw bytes using an explicit non-zero chunk size.
    #[must_use]
    pub fn from_bytes_with_chunk_size(bytes: &[u8], chunk_size: usize) -> Self {
        let effective = chunk_size.max(1);
        let chunks: Vec<Digest32> = if bytes.is_empty() {
            Vec::new()
        } else {
            bytes.chunks(effective).map(compute_cas_digest).collect()
        };
        Self::from_chunk_digests(chunks, bytes.len() as u64)
    }

    /// Number of fanout-16 reduction levels in this object's Merkle tree.
    #[must_use]
    pub fn merkle_height(&self) -> u8 {
        merkle_tree_height(self.chunks.len())
    }
}

impl CasManifest {
    /// Construct a manifest from raw bytes using [`CAS_CHUNK_SIZE`] (4 MiB).
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::from_bytes_with_chunk_size(bytes, CAS_CHUNK_SIZE)
    }

    /// Construct a manifest from raw bytes using an explicit non-zero chunk size.
    #[must_use]
    pub fn from_bytes_with_chunk_size(bytes: &[u8], chunk_size: usize) -> Self {
        Self {
            total_bytes: bytes.len() as u64,
            object: CasObject::from_bytes_with_chunk_size(bytes, chunk_size),
        }
    }

    /// Encode canonical `FMT-CAS-1` manifest bytes (little-endian, **root last**):
    /// `b"FDCS" || version(u16 LE) || total_bytes(u64 LE) || chunk_count(u32 LE) || chunks[0..N] || root(32B)`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), CasError> {
        if self.object.chunks.len() > MAX_CAS_CHUNKS {
            return Err(CasError::MalformedManifest {
                detail: format!(
                    "chunk count {} exceeds max {MAX_CAS_CHUNKS}",
                    self.object.chunks.len()
                ),
            });
        }
        if self.object.chunks.is_empty() && self.total_bytes != 0 {
            return Err(CasError::MalformedManifest {
                detail: format!(
                    "zero chunks cannot represent non-zero total_bytes={}",
                    self.total_bytes
                ),
            });
        }
        let expected_root = compute_merkle_root(&self.object.chunks, self.total_bytes);
        if expected_root != self.object.root {
            return Err(CasError::MalformedManifest {
                detail: format!(
                    "CasObject root {} does not match recomputed fanout-16 Merkle root {expected_root}",
                    self.object.root
                ),
            });
        }
        let count_u32 =
            u32::try_from(self.object.chunks.len()).map_err(|_| CasError::MalformedManifest {
                detail: "chunk count exceeds u32::MAX".to_string(),
            })?;
        out.extend_from_slice(&FMT_CAS_MAGIC);
        out.extend_from_slice(&FMT_CAS_VERSION.to_le_bytes());
        out.extend_from_slice(&self.total_bytes.to_le_bytes());
        out.extend_from_slice(&count_u32.to_le_bytes());
        for chunk in &self.object.chunks {
            chunk.encode_canonical(out);
        }
        // Root encoded strictly last (FMT-CAS-1, plan §12.4).
        self.object.root.encode_canonical(out);
        Ok(())
    }

    /// Encode to a standalone canonical `FMT-CAS-1` byte vector.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, CasError> {
        let mut out = Vec::with_capacity(50 + self.object.chunks.len() * 32);
        self.encode_canonical(&mut out)?;
        Ok(out)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_bytes_for_compat_test(&self) -> Result<Vec<u8>, CasError> {
        let mut bytes = self.to_canonical_bytes()?;
        bytes[4..6].copy_from_slice(&FMT_CAS_VERSION_PREV.to_le_bytes());
        Ok(bytes)
    }

    /// Decode canonical `FMT-CAS-1` manifest bytes (accepting versions `N = 1` and `N - 1 = 0`),
    /// verifying magic, version, bounds, zero trailing bytes, and recomputed fanout-16 Merkle root.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, CasError> {
        // Header: 4 (magic) + 2 (version) + 8 (total_bytes) + 4 (chunk_count) + 32 (root) = 50 bytes min.
        if input.len() < 50 {
            return Err(CasError::MalformedManifest {
                detail: format!("truncated FMT-CAS-1 manifest: {} bytes (< 50)", input.len()),
            });
        }
        if input[0..4] != FMT_CAS_MAGIC {
            return Err(CasError::MalformedManifest {
                detail: "invalid FMT-CAS-1 magic bytes (expected FDCS)".to_string(),
            });
        }
        let version = u16::from_le_bytes([input[4], input[5]]);
        if version != FMT_CAS_VERSION && version != FMT_CAS_VERSION_PREV {
            return Err(CasError::MalformedManifest {
                detail: format!(
                    "unsupported FMT-CAS-1 version {version} (supported: {FMT_CAS_VERSION_PREV}..={FMT_CAS_VERSION})"
                ),
            });
        }
        let total_bytes = u64::from_le_bytes([
            input[6], input[7], input[8], input[9], input[10], input[11], input[12], input[13],
        ]);
        let count_u32 = u32::from_le_bytes([input[14], input[15], input[16], input[17]]);
        let chunk_count = usize::try_from(count_u32).map_err(|_| CasError::MalformedManifest {
            detail: "chunk_count overflows usize".to_string(),
        })?;
        if chunk_count > MAX_CAS_CHUNKS {
            return Err(CasError::MalformedManifest {
                detail: format!("chunk_count {chunk_count} exceeds max {MAX_CAS_CHUNKS}"),
            });
        }
        if chunk_count == 0 && total_bytes != 0 {
            return Err(CasError::MalformedManifest {
                detail: format!("zero chunks with non-zero total_bytes={total_bytes}"),
            });
        }
        let expected_len = 18usize
            .checked_add(chunk_count.checked_mul(32).ok_or_else(|| {
                CasError::MalformedManifest {
                    detail: "chunk_count * 32 overflow".to_string(),
                }
            })?)
            .and_then(|n| n.checked_add(32))
            .ok_or_else(|| CasError::MalformedManifest {
                detail: "manifest length overflow".to_string(),
            })?;
        if input.len() != expected_len {
            return Err(CasError::MalformedManifest {
                detail: format!(
                    "manifest byte length {} != expected {expected_len} for {chunk_count} chunk(s)",
                    input.len()
                ),
            });
        }

        let mut chunks = Vec::with_capacity(chunk_count);
        let mut cursor = 18usize;
        for _ in 0..chunk_count {
            let mut raw = [0u8; 32];
            raw.copy_from_slice(&input[cursor..cursor + 32]);
            chunks.push(Digest32::from_bytes(raw));
            cursor += 32;
        }
        let mut root_raw = [0u8; 32];
        root_raw.copy_from_slice(&input[cursor..cursor + 32]);
        let root = Digest32::from_bytes(root_raw);

        let recomputed = compute_merkle_root(&chunks, total_bytes);
        if recomputed != root {
            return Err(CasError::MalformedManifest {
                detail: format!("manifest root mismatch: stored {root} != recomputed {recomputed}"),
            });
        }

        Ok(Self {
            total_bytes,
            object: CasObject { root, chunks },
        })
    }
}

// ============================================================================
// DocRef & Derived Storage Lane (plan §12.4, §32.4, ADR-LEDGER-06)
// ============================================================================

/// Validated non-empty locator URL carried by [`DocRef::Stored`] and [`DocRef::ReferenceOnly`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Url(String);

impl Url {
    /// Validate and wrap a locator URL (`1..=2048` bytes, scheme prefix, no whitespace/controls).
    pub fn parse(raw: &str) -> Result<Self, CasError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_URL_LEN {
            return Err(CasError::InvalidUrl {
                detail: format!("URL length {} outside 1..={MAX_URL_LEN}", trimmed.len()),
            });
        }
        if !trimmed.contains("://") {
            return Err(CasError::InvalidUrl {
                detail: "URL must include a scheme separator `://`".to_string(),
            });
        }
        if trimmed
            .bytes()
            .any(|b| b <= 0x20 || b == 0x7F || b.is_ascii_whitespace())
        {
            return Err(CasError::InvalidUrl {
                detail: "URL cannot contain whitespace or ASCII control characters".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the canonical URL string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Append canonical length-prefixed encoding.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        let len = u32::try_from(self.0.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(self.0.as_bytes());
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Structural shape of an ingested or referenced artifact used to derive its storage lane
/// via [`storage_lane`] (plan §12.4, §32.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DataShape {
    /// Standard document, scan, manifest, or public table.
    Document,
    /// Sub-national or small-cell count table (subject to WONDER suppression rules).
    CountTable,
    /// Internal/partner T2 dataset or confidential operational document.
    InternalRecord,
}

/// Opaque derived [`LicenceLane`] minted solely by [`storage_lane`].
///
/// Its inner field is private so no writer can set or forge a storage lane directly.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DerivedLane(LicenceLane);

impl DerivedLane {
    /// Inspect the derived [`LicenceLane`].
    #[must_use]
    pub const fn lane(self) -> LicenceLane {
        self.0
    }
}

/// Derive a [`DerivedLane`] strictly from composite [`SourceRights`] and [`DataShape`]
/// (plan §12.4, §32.4).
///
/// T3 / policy-excluded sources refuse with [`CasError::ExcludedSourceLane`] (`257`).
pub fn storage_lane(rights: &SourceRights, shape: DataShape) -> Result<DerivedLane, CasError> {
    let is_internal = matches!(shape, DataShape::InternalRecord);
    let is_count_table = matches!(shape, DataShape::CountTable);
    rights
        .derived_lane(is_internal, is_count_table)
        .map(DerivedLane)
        .ok_or_else(|| CasError::ExcludedSourceLane {
            detail: "source disposition is Excluded (T3 forbidden from all storage lanes)"
                .to_string(),
        })
}

/// Content-addressed document reference (`FMT-CAS-1` / §12.4):
/// - `Stored`: bytes held in CAS under `cas: Digest32`, lane derived via [`storage_lane`].
/// - `ReferenceOnly`: terms forbid a local copy; identified by external `sha256: Sha256`.
/// - `TenantVault`: direct-identifier document stored encrypted in the erasable per-tenant vault
///   (`ADR-LEDGER-06`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DocRef {
    Stored {
        cas: Digest32,
        locator: Url,
        lane: DerivedLane,
    },
    ReferenceOnly {
        sha256: Sha256,
        locator: Url,
        lane: DerivedLane,
    },
    TenantVault {
        ciphertext: Digest32,
        tenant: TenantId,
    },
}

impl DocRef {
    /// Construct a [`DocRef::Stored`] with its lane derived strictly via [`storage_lane`].
    pub fn stored(
        cas: Digest32,
        locator: Url,
        rights: &SourceRights,
        shape: DataShape,
    ) -> Result<Self, CasError> {
        let lane = storage_lane(rights, shape)?;
        Ok(Self::Stored { cas, locator, lane })
    }

    /// Construct a [`DocRef::ReferenceOnly`] (when terms forbid a local copy) with derived lane.
    pub fn reference_only(
        sha256: Sha256,
        locator: Url,
        rights: &SourceRights,
        shape: DataShape,
    ) -> Result<Self, CasError> {
        let lane = storage_lane(rights, shape)?;
        Ok(Self::ReferenceOnly {
            sha256,
            locator,
            lane,
        })
    }

    /// Construct a [`DocRef::TenantVault`] pointing to encrypted per-tenant vault bytes (`ADR-LEDGER-06`).
    #[must_use]
    pub fn tenant_vault(ciphertext: Digest32, tenant: TenantId) -> Self {
        Self::TenantVault { ciphertext, tenant }
    }

    /// Return the derived [`LicenceLane`] for non-vault document references.
    #[must_use]
    pub const fn lane(&self) -> Option<LicenceLane> {
        match self {
            Self::Stored { lane, .. } | Self::ReferenceOnly { lane, .. } => Some(lane.lane()),
            Self::TenantVault { .. } => None,
        }
    }

    /// Encode canonical little-endian bytes for hashing inside ledger/provenance records.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Stored { cas, locator, lane } => {
                out.push(1);
                cas.encode_canonical(out);
                locator.encode_canonical(out);
                out.push(lane.lane().tag());
            }
            Self::ReferenceOnly {
                sha256,
                locator,
                lane,
            } => {
                out.push(2);
                sha256.encode_canonical(out);
                locator.encode_canonical(out);
                out.push(lane.lane().tag());
            }
            Self::TenantVault { ciphertext, tenant } => {
                out.push(3);
                ciphertext.encode_canonical(out);
                tenant.encode_canonical(out);
            }
        }
    }
}

// ============================================================================
// Sans-I/O Chunked CAS Operations (put / dedup / read-verify / pinning GC)
// ============================================================================

/// Store `bytes` in `store` as a chunked `FMT-CAS-1` object using [`CAS_CHUNK_SIZE`] (4 MiB),
/// deduplicating chunks by BLAKE3 digest and persisting the root manifest **last**.
pub fn put_cas_chunked<S: crate::ledger::Store>(
    store: &mut S,
    world: fdcare_core::ids::WorldKind,
    cell_for_errors: crate::ledger::CellId,
    bytes: &[u8],
) -> Result<CasPutReceipt, crate::ledger::LedgerRefusal> {
    put_cas_chunked_with_size(store, world, cell_for_errors, bytes, CAS_CHUNK_SIZE)
}

/// Store `bytes` in `store` as a chunked `FMT-CAS-1` object with an explicit `chunk_size`,
/// deduplicating durable chunks by digest and writing the root manifest strictly **last**.
pub fn put_cas_chunked_with_size<S: crate::ledger::Store>(
    store: &mut S,
    world: fdcare_core::ids::WorldKind,
    cell_for_errors: crate::ledger::CellId,
    bytes: &[u8],
    chunk_size: usize,
) -> Result<CasPutReceipt, crate::ledger::LedgerRefusal> {
    if chunk_size == 0 {
        return Err(crate::ledger::LedgerRefusal::InvalidInput {
            detail: "CAS chunk_size must be > 0".to_string(),
        });
    }

    // Inspect the complete register frame before the first durable chunk. A field
    // or even its framing may straddle chunk boundaries.
    crate::registers::validate_contract_cas(cell_for_errors, bytes)?;
    let mut chunk_digests = Vec::new();
    let mut chunks_written = 0usize;
    let mut chunks_deduped = 0usize;

    if !bytes.is_empty() {
        for chunk in bytes.chunks(chunk_size) {
            let chunk_digest = compute_cas_digest(chunk);
            if store.has_durable_cas_object(world, chunk_digest)? {
                // Re-verify existing stored chunk before relying on deduplication.
                let existing = store.read_cas_object(world, chunk_digest)?.ok_or_else(|| {
                    crate::ledger::LedgerRefusal::DigestMismatch {
                        cell: cell_for_errors,
                        detail: format!(
                            "CAS chunk {chunk_digest} reported durable but missing on read"
                        ),
                        quarantined: false,
                    }
                })?;
                if existing.len() != chunk.len()
                    || verify_cas_bytes(chunk_digest, &existing).is_err()
                {
                    return Err(crate::ledger::LedgerRefusal::DigestMismatch {
                        cell: cell_for_errors,
                        detail: format!(
                            "corrupted existing CAS chunk {chunk_digest} during dedup check"
                        ),
                        quarantined: false,
                    });
                }
                chunks_deduped += 1;
            } else {
                store.put_cas_object(world, chunk_digest, chunk)?;
                store.fsync_cas(world, chunk_digest)?;
                chunks_written += 1;
            }
            chunk_digests.push(chunk_digest);
        }
    }

    let manifest = CasManifest {
        total_bytes: bytes.len() as u64,
        object: CasObject::from_chunk_digests(chunk_digests, bytes.len() as u64),
    };
    let root = manifest.object.root;
    let manifest_bytes =
        manifest
            .to_canonical_bytes()
            .map_err(|e| crate::ledger::LedgerRefusal::InvalidInput {
                detail: e.to_string(),
            })?;

    // Write root manifest strictly last, after every chunk is durable.
    let root_deduped = if store.has_durable_cas_object(world, root)? {
        let existing = store.read_cas_object(world, root)?.ok_or_else(|| {
            crate::ledger::LedgerRefusal::DigestMismatch {
                cell: cell_for_errors,
                detail: format!("CAS root {root} reported durable but missing on read"),
                quarantined: false,
            }
        })?;
        if existing != manifest_bytes {
            return Err(crate::ledger::LedgerRefusal::DigestMismatch {
                cell: cell_for_errors,
                detail: format!("existing CAS root manifest {root} diverges from canonical bytes"),
                quarantined: false,
            });
        }
        // A prior process may have died after root rename but before its directory barrier.
        // Duplicate publication must reestablish durability before returning its receipt.
        store.fsync_cas(world, root)?;
        true
    } else {
        store.put_cas_object(world, root, &manifest_bytes)?;
        store.fsync_cas(world, root)?;
        false
    };

    Ok(CasPutReceipt {
        manifest,
        chunks_written,
        chunks_deduped,
        root_deduped,
    })
}

/// A bounded CAS read either exceeds its caller's resource limit or preserves a ledger refusal.
#[derive(Debug)]
pub enum BoundedCasReadError {
    LimitExceeded,
    Ledger(crate::ledger::LedgerRefusal),
}

impl From<crate::ledger::LedgerRefusal> for BoundedCasReadError {
    fn from(error: crate::ledger::LedgerRefusal) -> Self {
        Self::Ledger(error)
    }
}

impl fmt::Display for BoundedCasReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LimitExceeded => f.write_str("CAS input exceeds its bounded read limit"),
            Self::Ledger(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for BoundedCasReadError {}

/// Storage boundary for readers that must enforce a byte limit before materializing an object.
///
/// Implementations retain the store's authenticated world/tenant scope and read-only behavior.
/// They must refuse a known oversized object before reading or allocating its body and cap
/// reads/allocation even if the object grows. One extra probe byte may detect concurrent growth.
/// There is deliberately no fallback to the unbounded [`crate::ledger::Store::read_cas_object`].
pub trait BoundedCasReader {
    fn read_cas_object_bounded(
        &self,
        world: fdcare_core::ids::WorldKind,
        digest: Digest32,
        max_bytes: usize,
    ) -> Result<Option<Vec<u8>>, BoundedCasReadError>;
}

/// Read a raw or `FMT-CAS-1` object within explicit payload and chunk-count budgets.
///
/// The root read is bounded by the larger of the raw payload allowance (at most the raw format
/// ceiling) and the manifest encoding allowance. Declared totals/counts are checked before
/// traversing chunks. Each chunk receives only the remaining authenticated total as its read
/// allowance, before allocation or hashing; actual size, every digest, and the root must agree.
/// Existing general CAS readers retain their compatibility behavior.
pub fn read_cas_verified_bounded<S: BoundedCasReader>(
    store: &S,
    world: fdcare_core::ids::WorldKind,
    cell: crate::ledger::CellId,
    expected_digest: Digest32,
    max_bytes: usize,
    max_chunks: usize,
) -> Result<Vec<u8>, BoundedCasReadError> {
    if max_chunks > MAX_CAS_CHUNKS {
        return Err(BoundedCasReadError::LimitExceeded);
    }
    // FMT-CAS-1 is 50 fixed bytes plus 32 bytes per chunk digest.
    let manifest_limit = 50 + 32 * max_chunks;
    let root_limit = max_bytes.min(MAX_CAS_OBJECT_BYTES).max(manifest_limit);
    let mismatch = |detail| crate::ledger::LedgerRefusal::DigestMismatch {
        cell,
        detail,
        quarantined: false,
    };
    let raw = store
        .read_cas_object_bounded(world, expected_digest, root_limit)?
        .ok_or_else(|| mismatch(format!("missing CAS root/object {expected_digest}")))?;
    if raw.len() > root_limit {
        return Err(BoundedCasReadError::LimitExceeded);
    }
    if verify_cas_bytes(expected_digest, &raw).is_ok() {
        if raw.len() > max_bytes {
            return Err(BoundedCasReadError::LimitExceeded);
        }
        return Ok(raw);
    }
    let manifest = CasManifest::decode_canonical(&raw)
        .map_err(|error| mismatch(format!("bounded FMT-CAS-1 verification failed: {error}")))?;
    if manifest.object.root != expected_digest {
        return Err(mismatch("bounded FMT-CAS-1 root does not match the requested digest".into()).into());
    }
    if manifest.total_bytes > max_bytes as u64 || manifest.object.chunks.len() > max_chunks {
        return Err(BoundedCasReadError::LimitExceeded);
    }
    let capacity = usize::try_from(manifest.total_bytes)
        .map_err(|_| BoundedCasReadError::LimitExceeded)?;
    let mut assembled = Vec::with_capacity(capacity);
    for (index, &digest) in manifest.object.chunks.iter().enumerate() {
        let remaining = capacity - assembled.len();
        let limit = remaining.min(MAX_CAS_OBJECT_BYTES);
        let bytes = store
            .read_cas_object_bounded(world, digest, limit)?
            .ok_or_else(|| mismatch(format!("missing bounded CAS chunk[{index}] {digest}")))?;
        if bytes.len() > limit {
            return Err(BoundedCasReadError::LimitExceeded);
        }
        if verify_cas_bytes(digest, &bytes).is_err() {
            return Err(mismatch(format!("bounded CAS chunk[{index}] digest mismatch")).into());
        }
        assembled.extend_from_slice(&bytes);
    }
    if assembled.len() != capacity {
        return Err(mismatch("bounded CAS chunks do not match the declared total".into()).into());
    }
    Ok(assembled)
}

/// Read and re-verify a CAS object (either a single-blob raw object or a chunked `FMT-CAS-1`
/// Merkle object), checking every chunk digest, total byte length, and Merkle root.
///
/// Any missing root, missing chunk, flipped byte, or size mismatch refuses `235 DigestMismatch`.
pub fn read_cas_verified<S: crate::ledger::Store>(
    store: &S,
    world: fdcare_core::ids::WorldKind,
    cell: crate::ledger::CellId,
    expected_digest: Digest32,
) -> Result<Vec<u8>, crate::ledger::LedgerRefusal> {
    let raw = store
        .read_cas_object(world, expected_digest)?
        .ok_or_else(|| crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!("missing CAS root/object {expected_digest}"),
            quarantined: false,
        })?;

    // Fast path: raw single-blob CAS object (BD-012 compatibility).
    if verify_cas_bytes(expected_digest, &raw).is_ok() {
        return Ok(raw);
    }

    // Chunked FMT-CAS-1 manifest path: decode + re-verify every chunk digest + total size.
    let manifest = CasManifest::decode_canonical(&raw).map_err(|e| {
        crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!(
                "CAS object {expected_digest} failed both raw digest and FMT-CAS-1 manifest verify: {e}"
            ),
            quarantined: false,
        }
    })?;
    if manifest.object.root != expected_digest {
        return Err(crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!(
                "FMT-CAS-1 root mismatch: requested {expected_digest}, manifest root {}",
                manifest.object.root
            ),
            quarantined: false,
        });
    }

    let capacity = usize::try_from(manifest.total_bytes).map_err(|_| {
        crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!("CAS object size {} overflows usize", manifest.total_bytes),
            quarantined: false,
        }
    })?;
    let mut assembled = Vec::with_capacity(capacity);
    for (idx, &chunk_digest) in manifest.object.chunks.iter().enumerate() {
        let chunk_bytes = store.read_cas_object(world, chunk_digest)?.ok_or_else(|| {
            crate::ledger::LedgerRefusal::DigestMismatch {
                cell,
                detail: format!(
                    "missing CAS chunk[{idx}] {chunk_digest} for root {expected_digest}"
                ),
                quarantined: false,
            }
        })?;
        if let Err(actual) = verify_cas_bytes(chunk_digest, &chunk_bytes) {
            return Err(crate::ledger::LedgerRefusal::DigestMismatch {
                cell,
                detail: format!(
                    "CAS chunk[{idx}] digest mismatch for root {expected_digest}: expected {chunk_digest}, actual {actual}"
                ),
                quarantined: false,
            });
        }
        assembled.extend_from_slice(&chunk_bytes);
    }

    if assembled.len() as u64 != manifest.total_bytes {
        return Err(crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!(
                "CAS total size mismatch for root {expected_digest}: manifest declared {} bytes, chunks summed to {} bytes",
                manifest.total_bytes,
                assembled.len()
            ),
            quarantined: false,
        });
    }

    Ok(assembled)
}

/// Stream-verify a stored CAS object (raw or chunked `FMT-CAS-1`) without assembling the full
/// payload in memory, returning the verified total byte length or `235 DigestMismatch`.
pub fn verify_stored_cas_body<S: crate::ledger::Store>(
    store: &S,
    world: fdcare_core::ids::WorldKind,
    cell: crate::ledger::CellId,
    expected_digest: Digest32,
) -> Result<u64, crate::ledger::LedgerRefusal> {
    verify_stored_cas_chunks(store, world, cell, expected_digest, |_| {})
}

/// Observe verified chunks in order without a second read. Consumers must discard
/// any buffered data if final length or integrity verification fails.
pub(crate) fn verify_stored_cas_chunks<S: crate::ledger::Store>(
    store: &S,
    world: fdcare_core::ids::WorldKind,
    cell: crate::ledger::CellId,
    expected_digest: Digest32,
    mut observe: impl FnMut(&[u8]),
) -> Result<u64, crate::ledger::LedgerRefusal> {
    let raw = store
        .read_cas_object(world, expected_digest)?
        .ok_or_else(|| crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!("missing CAS root/object {expected_digest}"),
            quarantined: false,
        })?;

    if verify_cas_bytes(expected_digest, &raw).is_ok() {
        observe(&raw);
        return Ok(raw.len() as u64);
    }

    let manifest = CasManifest::decode_canonical(&raw).map_err(|e| {
        crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!(
                "CAS object {expected_digest} failed raw digest and FMT-CAS-1 verify: {e}"
            ),
            quarantined: false,
        }
    })?;
    if manifest.object.root != expected_digest {
        return Err(crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!(
                "FMT-CAS-1 root mismatch: requested {expected_digest}, manifest root {}",
                manifest.object.root
            ),
            quarantined: false,
        });
    }

    let mut observed_bytes: u64 = 0;
    for (idx, &chunk_digest) in manifest.object.chunks.iter().enumerate() {
        let chunk_bytes = store.read_cas_object(world, chunk_digest)?.ok_or_else(|| {
            crate::ledger::LedgerRefusal::DigestMismatch {
                cell,
                detail: format!(
                    "missing CAS chunk[{idx}] {chunk_digest} for root {expected_digest}"
                ),
                quarantined: false,
            }
        })?;
        if let Err(actual) = verify_cas_bytes(chunk_digest, &chunk_bytes) {
            return Err(crate::ledger::LedgerRefusal::DigestMismatch {
                cell,
                detail: format!(
                    "CAS chunk[{idx}] digest mismatch for root {expected_digest}: expected {chunk_digest}, actual {actual}"
                ),
                quarantined: false,
            });
        }
        observe(&chunk_bytes);
        observed_bytes = observed_bytes
            .checked_add(chunk_bytes.len() as u64)
            .ok_or_else(|| crate::ledger::LedgerRefusal::DigestMismatch {
                cell,
                detail: format!("CAS byte length overflow for root {expected_digest}"),
                quarantined: false,
            })?;
    }

    if observed_bytes != manifest.total_bytes {
        return Err(crate::ledger::LedgerRefusal::DigestMismatch {
            cell,
            detail: format!(
                "CAS size mismatch for root {expected_digest}: declared {}, observed {observed_bytes}",
                manifest.total_bytes
            ),
            quarantined: false,
        });
    }

    Ok(observed_bytes)
}

/// Expand `roots` into the complete pinned CAS digest set (every root plus every chunk
/// referenced by any `FMT-CAS-1` manifest).
pub fn expand_pinned_cas_closure<S: crate::ledger::Store>(
    store: &S,
    world: fdcare_core::ids::WorldKind,
    roots: &[Digest32],
) -> Result<std::collections::BTreeSet<Digest32>, crate::ledger::LedgerRefusal> {
    let mut pinned = std::collections::BTreeSet::new();
    for &root in roots {
        pinned.insert(root);
        if let Some(raw) = store.read_cas_object(world, root)?
            && verify_cas_bytes(root, &raw).is_err()
            && let Ok(manifest) = CasManifest::decode_canonical(&raw)
            && manifest.object.root == root
        {
            for &chunk in &manifest.object.chunks {
                pinned.insert(chunk);
            }
        }
    }
    Ok(pinned)
}

/// Garbage-collect ONLY unpinned CAS objects in `world`, preserving every root and chunk
/// reachable from committed heads across `committed_cells`.
pub fn gc_unpinned_cas<S: crate::ledger::Store>(
    store: &mut S,
    world: fdcare_core::ids::WorldKind,
    committed_cells: &[(crate::ledger::CellId, u64)],
    sink: &mut dyn crate::ledger::TraceSink,
) -> Result<CasGcReport, crate::ledger::LedgerRefusal> {
    let mut roots = Vec::new();
    let mut reader = crate::ledger::LedgerReader::new(world);
    for &(cell, epoch) in committed_cells {
        reader = reader.with_cell_epoch(cell, epoch);
    }
    for &(cell, _) in committed_cells {
        let records = reader.read_committed_records(store, cell, sink)?;
        for rec in records {
            roots.push(rec.body);
        }
    }

    let pinned = expand_pinned_cas_closure(store, world, &roots)?;
    let all_digests = store.list_cas_digests(world)?;
    let mut reclaimed_objects = 0usize;
    let mut reclaimed_bytes = 0u64;

    for digest in all_digests {
        if !pinned.contains(&digest) {
            if let Some(bytes) = store.read_cas_object(world, digest)? {
                reclaimed_bytes = reclaimed_bytes.saturating_add(bytes.len() as u64);
            }
            if store.delete_cas_object(world, digest)? {
                reclaimed_objects += 1;
            }
        }
    }

    Ok(CasGcReport {
        pinned_objects: pinned.len(),
        reclaimed_objects,
        reclaimed_bytes,
    })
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
    fn duplicate_cas_root_requires_a_successful_durability_barrier() {
        use crate::ledger::{CellId, InMemoryFaultStore, LedgerRefusal, StoreFault, StoreOp};
        use fdcare_core::ids::WorldKind;

        let mut store = InMemoryFaultStore::new(b"duplicate-root-barrier");
        let payload = b"retained payload";
        let original = put_cas_chunked(&mut store, WorldKind::Sim, CellId::Case, payload).unwrap();
        store.clear_op_log();
        store.set_fault(Some(StoreFault::FailOn {
            op: StoreOp::FsyncCas,
            after_hits: 0,
        }));
        let error = put_cas_chunked(&mut store, WorldKind::Sim, CellId::Case, payload)
            .expect_err("deduplication must not hide a failed publication barrier");
        assert!(matches!(error, LedgerRefusal::StoreIo { op: "fsync_cas", .. }));
        assert_eq!(
            read_cas_verified(&store, WorldKind::Sim, CellId::Case, original.manifest.object.root).unwrap(),
            payload,
        );

        store.clear_op_log();
        let repeated = put_cas_chunked(&mut store, WorldKind::Sim, CellId::Case, payload).unwrap();
        assert_eq!(repeated.manifest, original.manifest);
        assert_eq!(repeated.chunks_written, 0);
        assert!(repeated.root_deduped);
        assert_eq!(store.op_log(), &[StoreOp::FsyncCas]);
    }

    #[derive(Default)]
    struct CountingBoundedReader {
        objects: std::collections::BTreeMap<Digest32, Vec<u8>>,
        reads: std::cell::RefCell<Vec<(Digest32, usize)>>,
        materialized_bytes: std::cell::Cell<usize>,
    }

    impl CountingBoundedReader {
        fn insert(&mut self, bytes: &[u8]) -> Digest32 {
            let digest = compute_cas_digest(bytes);
            self.objects.insert(digest, bytes.to_vec());
            digest
        }

        fn manifest(&mut self, chunks: Vec<Digest32>, total_bytes: u64) -> Digest32 {
            let manifest = CasManifest {
                total_bytes,
                object: CasObject::from_chunk_digests(chunks, total_bytes),
            };
            self.objects.insert(manifest.object.root, manifest.to_canonical_bytes().unwrap());
            manifest.object.root
        }
    }

    impl BoundedCasReader for CountingBoundedReader {
        fn read_cas_object_bounded(
            &self,
            world: fdcare_core::ids::WorldKind,
            digest: Digest32,
            max_bytes: usize,
        ) -> Result<Option<Vec<u8>>, BoundedCasReadError> {
            if world != fdcare_core::ids::WorldKind::Sim {
                return Err(crate::ledger::LedgerRefusal::CrossWorldMerge {
                    target: fdcare_core::ids::WorldKind::Sim,
                    source: world,
                }.into());
            }
            self.reads.borrow_mut().push((digest, max_bytes));
            let Some(bytes) = self.objects.get(&digest) else { return Ok(None); };
            if bytes.len() > max_bytes {
                return Err(BoundedCasReadError::LimitExceeded);
            }
            self.materialized_bytes.set(self.materialized_bytes.get() + bytes.len());
            Ok(Some(bytes.clone()))
        }
    }

    #[test]
    fn bounded_cas_reads_raw_and_chunked_payloads_and_detects_corruption() {
        use crate::ledger::{CellId, LedgerRefusal};
        use fdcare_core::ids::WorldKind;
        let mut reader = CountingBoundedReader::default();
        let raw = reader.insert(b"firstsecond");
        let first = reader.insert(b"first");
        let second = reader.insert(b"second");
        let root = reader.manifest(vec![first, second], 11);
        for digest in [raw, root] {
            assert_eq!(
                read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, digest, 11, 2).unwrap(),
                b"firstsecond",
            );
        }
        reader.objects.get_mut(&second).unwrap()[0] ^= 1;
        assert!(matches!(
            read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, root, 11, 2),
            Err(BoundedCasReadError::Ledger(LedgerRefusal::DigestMismatch { .. })),
        ));
    }

    #[test]
    fn bounded_cas_refuses_declared_total_and_chunk_count_before_traversal() {
        use crate::ledger::CellId;
        use fdcare_core::ids::WorldKind;
        for (total, chunks, max_chunks) in [(1025, 1, 1), (2, 2, 1)] {
            let mut reader = CountingBoundedReader::default();
            let chunk = reader.insert(b"x");
            let root = reader.manifest(vec![chunk; chunks], total);
            assert!(matches!(
                read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, root, 1024, max_chunks),
                Err(BoundedCasReadError::LimitExceeded),
            ));
            assert_eq!(&*reader.reads.borrow(), &[(root, 1024)]);
            assert_eq!(reader.materialized_bytes.get(), reader.objects[&root].len());
        }
        // The maximum repeated-chunk manifest cannot force even its own oversized root body
        // through the 64 KiB input boundary, let alone hundreds of GiB of repeated reads.
        let mut reader = CountingBoundedReader::default();
        let chunk = reader.insert(b"x");
        let root = reader.manifest(vec![chunk; MAX_CAS_CHUNKS], MAX_CAS_CHUNKS as u64);
        assert!(matches!(
            read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, root, 65_536, 1),
            Err(BoundedCasReadError::LimitExceeded),
        ));
        assert_eq!(&*reader.reads.borrow(), &[(root, 65_536)]);
        assert_eq!(reader.materialized_bytes.get(), 0);
    }

    #[test]
    fn bounded_cas_caps_actual_chunk_bytes_at_the_remaining_declared_total() {
        use crate::ledger::CellId;
        use fdcare_core::ids::WorldKind;
        let mut reader = CountingBoundedReader::default();
        let first = reader.insert(b"1234");
        let second = reader.insert(b"5678");
        let root = reader.manifest(vec![first, second], 6);
        assert!(matches!(
            read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, root, 1024, 2),
            Err(BoundedCasReadError::LimitExceeded),
        ));
        assert_eq!(&*reader.reads.borrow(), &[(root, 1024), (first, 6), (second, 2)]);
        assert_eq!(reader.materialized_bytes.get(), reader.objects[&root].len() + 4);
    }

    #[test]
    fn bounded_cas_retains_world_missing_root_and_actual_total_guards() {
        use crate::ledger::{CellId, LedgerRefusal};
        use fdcare_core::ids::WorldKind;
        let mut reader = CountingBoundedReader::default();
        let missing = compute_cas_digest(b"missing");
        assert!(matches!(
            read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, missing, 1024, 1),
            Err(BoundedCasReadError::Ledger(LedgerRefusal::DigestMismatch { .. })),
        ));
        let chunk = reader.insert(b"one");
        let root = reader.manifest(vec![chunk], 4);
        assert!(matches!(
            read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, root, 1024, 1),
            Err(BoundedCasReadError::Ledger(LedgerRefusal::DigestMismatch { .. })),
        ));
        assert!(matches!(
            read_cas_verified_bounded(&reader, WorldKind::Shadow, CellId::Case, chunk, 1024, 1),
            Err(BoundedCasReadError::Ledger(LedgerRefusal::CrossWorldMerge { .. })),
        ));
        let other = reader.manifest(vec![chunk], 3);
        reader.objects.insert(missing, reader.objects[&other].clone());
        assert!(matches!(
            read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, missing, 1024, 1),
            Err(BoundedCasReadError::Ledger(LedgerRefusal::DigestMismatch { .. })),
        ));
    }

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

    #[test]
    fn cas_chunk_boundaries_0_1_4mib_4mib_plus_1_and_fanout_16_to_17_chunks() {
        use crate::ledger::{CellId, InMemoryFaultStore};
        use fdcare_core::ids::WorldKind;

        let mut store = InMemoryFaultStore::new(b"cas-chunk-boundaries-v1");

        // 0 bytes -> 0 chunks, height 0
        let r0 =
            put_cas_chunked(&mut store, WorldKind::Sim, CellId::Custody, b"").expect("put 0 bytes");
        assert_eq!(r0.manifest.total_bytes, 0);
        assert_eq!(r0.manifest.object.chunks.len(), 0);
        assert_eq!(r0.manifest.object.merkle_height(), 0);
        assert_eq!(r0.chunks_written, 0);
        assert_eq!(
            read_cas_verified(
                &store,
                WorldKind::Sim,
                CellId::Custody,
                r0.manifest.object.root
            )
            .expect("read 0 bytes"),
            Vec::<u8>::new()
        );

        // 1 byte -> 1 chunk, height 0
        let r1 =
            put_cas_chunked(&mut store, WorldKind::Sim, CellId::Custody, b"x").expect("put 1 byte");
        assert_eq!(r1.manifest.total_bytes, 1);
        assert_eq!(r1.manifest.object.chunks.len(), 1);
        assert_eq!(r1.manifest.object.merkle_height(), 0);
        assert_eq!(
            read_cas_verified(
                &store,
                WorldKind::Sim,
                CellId::Custody,
                r1.manifest.object.root
            )
            .expect("read 1 byte"),
            b"x"
        );

        // Exact 4 MiB boundary (CAS_CHUNK_SIZE) -> 1 chunk, height 0
        let mut exact_4mib = vec![0x42u8; CAS_CHUNK_SIZE];
        exact_4mib[0] = 0x01;
        exact_4mib[CAS_CHUNK_SIZE - 1] = 0xFE;
        let r_4m = put_cas_chunked(&mut store, WorldKind::Sim, CellId::Custody, &exact_4mib)
            .expect("put exact 4 MiB");
        assert_eq!(r_4m.manifest.total_bytes, CAS_CHUNK_SIZE as u64);
        assert_eq!(r_4m.manifest.object.chunks.len(), 1);
        assert_eq!(r_4m.manifest.object.merkle_height(), 0);
        assert_eq!(
            verify_stored_cas_body(
                &store,
                WorldKind::Sim,
                CellId::Custody,
                r_4m.manifest.object.root
            )
            .expect("verify 4 MiB"),
            CAS_CHUNK_SIZE as u64
        );

        // 4 MiB + 1 byte boundary -> 2 chunks (chunk 0 dedups with exact_4mib!), height 1
        let mut plus_one = exact_4mib.clone();
        plus_one.push(0x99);
        let r_4m1 = put_cas_chunked(&mut store, WorldKind::Sim, CellId::Custody, &plus_one)
            .expect("put 4 MiB + 1");
        assert_eq!(r_4m1.manifest.total_bytes, (CAS_CHUNK_SIZE + 1) as u64);
        assert_eq!(r_4m1.manifest.object.chunks.len(), 2);
        assert_eq!(r_4m1.manifest.object.merkle_height(), 1);
        assert_eq!(
            r_4m1.chunks_deduped, 1,
            "first 4 MiB chunk must deduplicate"
        );
        assert_eq!(
            r_4m1.chunks_written, 1,
            "only the 1-byte trailing chunk is new"
        );
        let back_4m1 = read_cas_verified(
            &store,
            WorldKind::Sim,
            CellId::Custody,
            r_4m1.manifest.object.root,
        )
        .expect("read 4 MiB + 1");
        assert_eq!(back_4m1.len(), CAS_CHUNK_SIZE + 1);
        assert_eq!(back_4m1[CAS_CHUNK_SIZE], 0x99);

        // Fanout-16 Merkle tree height boundary: 16 chunks (height 1) vs 17 chunks (height 2)
        let chunk_sz = 1024usize;
        let payload_16: Vec<u8> = (0..(16 * chunk_sz))
            .map(|i| ((i.wrapping_mul(31) ^ (i >> 8)) & 0xFF) as u8)
            .collect();
        let r16 = put_cas_chunked_with_size(
            &mut store,
            WorldKind::Sim,
            CellId::Custody,
            &payload_16,
            chunk_sz,
        )
        .expect("put 16 chunks");
        assert_eq!(r16.manifest.object.chunks.len(), 16);
        assert_eq!(r16.manifest.object.merkle_height(), 1);
        assert_eq!(merkle_tree_height(16), 1);

        let mut payload_17 = payload_16.clone();
        payload_17.extend((0..chunk_sz).map(|i| ((i + 77) & 0xFF) as u8));
        let r17 = put_cas_chunked_with_size(
            &mut store,
            WorldKind::Sim,
            CellId::Custody,
            &payload_17,
            chunk_sz,
        )
        .expect("put 17 chunks");
        assert_eq!(r17.manifest.object.chunks.len(), 17);
        assert_eq!(r17.manifest.object.merkle_height(), 2);
        assert_eq!(merkle_tree_height(17), 2);
        assert_eq!(r17.chunks_deduped, 16, "first 16 chunks must deduplicate");
        assert_eq!(r17.chunks_written, 1, "only 17th chunk is written");
        assert_ne!(r16.manifest.object.root, r17.manifest.object.root);
        let back_17 = read_cas_verified(
            &store,
            WorldKind::Sim,
            CellId::Custody,
            r17.manifest.object.root,
        )
        .expect("read 17 chunks");
        assert_eq!(back_17, payload_17);

        // Verify manifest wire layout places root strictly in the final 32 bytes.
        let encoded = r17.manifest.to_canonical_bytes().expect("encode manifest");
        assert_eq!(
            &encoded[encoded.len() - 32..],
            r17.manifest.object.root.as_bytes()
        );
        assert_eq!(
            CasManifest::decode_canonical(&encoded).expect("decode manifest"),
            r17.manifest
        );
    }

    #[test]
    fn cas_flipped_chunk_byte_size_mismatch_and_missing_root_refuse_235_and_quarantine() {
        use crate::ledger::{
            AppendRequest, CellId, InMemoryFaultStore, LedgerWriter, NoopTraceSink, RecordKind,
            RecordTime, Store, verify_cell,
        };
        use fdcare_core::ids::WorldKind;

        let mut store = InMemoryFaultStore::new(b"cas-corrupt-v1");
        let payload: Vec<u8> = (0..(17 * 256)).map(|i| (i % 251) as u8).collect();
        let put =
            put_cas_chunked_with_size(&mut store, WorldKind::Sim, CellId::Custody, &payload, 256)
                .expect("put 17 chunks");
        let root = put.manifest.object.root;
        let chunk_7 = put.manifest.object.chunks[7];

        // 1. Flipped byte inside chunk 7 -> 235 DigestMismatch (exit 8) on read and stream verify
        {
            let mut corrupted = store.clone();
            assert!(corrupted.flip_cas_byte(WorldKind::Sim, chunk_7, 13, 0x01));
            let err = read_cas_verified(&corrupted, WorldKind::Sim, CellId::Custody, root)
                .expect_err("flipped chunk byte must refuse 235");
            assert_eq!(err.code(), 235);
            assert_eq!(err.exit_code(), 8);
            let err_stream =
                verify_stored_cas_body(&corrupted, WorldKind::Sim, CellId::Custody, root)
                    .expect_err("stream verify must refuse 235 on flipped chunk");
            assert_eq!(err_stream.code(), 235);
        }

        // 2. Size mismatch in stored chunk (even if manifest root existed) -> 235 DigestMismatch
        {
            let mut bad_size = store.clone();
            let mut shorter = bad_size
                .read_cas_object(WorldKind::Sim, chunk_7)
                .expect("read")
                .expect("chunk exists");
            shorter.pop();
            bad_size
                .put_cas_object(WorldKind::Sim, chunk_7, &shorter)
                .expect("overwrite shorter");
            let err = read_cas_verified(&bad_size, WorldKind::Sim, CellId::Custody, root)
                .expect_err("size mismatch must refuse 235");
            assert_eq!(err.code(), 235);
            assert_eq!(err.exit_code(), 8);
        }

        // 3. Missing CAS root at restart quarantines the cell (235, never recreates)
        let mut sink = NoopTraceSink;
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open writer");
        let committed = writer
            .append_with_prestored_body(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: Vec::new(),
                    deps: Vec::new(),
                    recorded: RecordTime::new(1_700_000_000_000_000, "sim_virtual_clock", 0)
                        .expect("time"),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(0),
                },
                root,
                &mut sink,
            )
            .expect("append chunked CAS body");
        assert_eq!(committed.record.body, root);
        writer.close(&mut store).expect("close");

        assert!(
            store
                .delete_cas_object(WorldKind::Sim, root)
                .expect("delete root")
        );
        store.simulate_restart();

        let err = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect_err("missing CAS root at restart must quarantine with 235");
        assert_eq!(err.code(), 235);
        assert_eq!(err.exit_code(), 8);
        assert!(
            store
                .quarantine_info(WorldKind::Sim, CellId::Custody)
                .is_some()
        );
        assert!(
            store
                .read_cas_object(WorldKind::Sim, root)
                .expect("read")
                .is_none(),
            "missing CAS root must NEVER be recreated on restart"
        );
    }

    #[test]
    fn cas_pinned_objects_survive_gc_and_unpinned_are_reclaimed() {
        use crate::ledger::{
            AppendRequest, CellId, InMemoryFaultStore, LedgerWriter, NoopTraceSink, RecordKind,
            RecordTime, Store, verify_cell,
        };
        use fdcare_core::ids::WorldKind;

        let mut store = InMemoryFaultStore::new(b"cas-pin-gc-v1");
        let mut sink = NoopTraceSink;

        // Store a chunked object (5 chunks) and pin it via a committed ledger record.
        let pinned_payload: Vec<u8> = (0..(5 * 200)).map(|i| ((i * 7) & 0xFF) as u8).collect();
        let pinned_put = put_cas_chunked_with_size(
            &mut store,
            WorldKind::Sim,
            CellId::Custody,
            &pinned_payload,
            200,
        )
        .expect("put pinned");

        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("open");
        writer
            .append_with_prestored_body(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: Vec::new(),
                    deps: Vec::new(),
                    recorded: RecordTime::new(1_700_000_000_000_000, "sim_virtual_clock", 0)
                        .expect("time"),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(0),
                },
                pinned_put.manifest.object.root,
                &mut sink,
            )
            .expect("commit pinned");
        writer.close(&mut store).expect("close");

        // Store an unpinned chunked orphan object (3 chunks + 1 root = 4 CAS entries).
        let orphan_payload: Vec<u8> = (0..(3 * 200))
            .map(|i| ((i * 13 + 5) & 0xFF) as u8)
            .collect();
        let orphan_put = put_cas_chunked_with_size(
            &mut store,
            WorldKind::Sim,
            CellId::Custody,
            &orphan_payload,
            200,
        )
        .expect("put orphan");

        let gc = gc_unpinned_cas(
            &mut store,
            WorldKind::Sim,
            &[(CellId::Custody, 1)],
            &mut sink,
        )
        .expect("gc");
        assert_eq!(gc.pinned_objects, 6, "1 root + 5 chunks must stay pinned");
        assert_eq!(
            gc.reclaimed_objects, 4,
            "1 orphan root + 3 orphan chunks reclaimed"
        );
        assert!(gc.reclaimed_bytes > 0);

        // Orphan is gone; pinned object and all 5 chunks survive and verify clean!
        assert!(
            store
                .read_cas_object(WorldKind::Sim, orphan_put.manifest.object.root)
                .expect("read orphan")
                .is_none()
        );
        assert_eq!(
            read_cas_verified(
                &store,
                WorldKind::Sim,
                CellId::Custody,
                pinned_put.manifest.object.root
            )
            .expect("pinned object survives GC"),
            pinned_payload
        );
        verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("committed cell verifies clean after GC");
    }

    #[test]
    fn doc_ref_derives_storage_lane_from_rights_and_refuses_excluded_t3() {
        let lin = Digest32::blake3(b"docref-lin");
        let terms = Digest32::blake3(b"docref-terms");
        let attr = Digest32::blake3(b"docref-odbl-attr");
        let url = Url::parse("https://data.texas.gov/vital/stats-2026.csv").expect("valid url");
        assert!(Url::parse("no-scheme-url").is_err());
        assert!(Url::parse("https://example.com/bad space").is_err());

        let core_rights = SourceRights::public_core(lin, terms);
        let odbl_rights = SourceRights::odbl_t1_sa(lin, terms, attr);
        let wonder_rights = SourceRights::wonder_suppressed(lin, terms, "NCHS-9");
        let t3_rights = SourceRights::excluded_t3(lin, "T3 forbidden");

        let stored_core = DocRef::stored(
            Digest32::blake3(b"blob-core"),
            url.clone(),
            &core_rights,
            DataShape::Document,
        )
        .expect("core doc");
        assert_eq!(stored_core.lane(), Some(LicenceLane::CoreT0T1));

        let stored_odbl = DocRef::stored(
            Digest32::blake3(b"blob-odbl"),
            url.clone(),
            &odbl_rights,
            DataShape::Document,
        )
        .expect("odbl doc");
        assert_eq!(stored_odbl.lane(), Some(LicenceLane::OdblT1Sa));

        let stored_wonder = DocRef::stored(
            Digest32::blake3(b"blob-wonder"),
            url.clone(),
            &wonder_rights,
            DataShape::CountTable,
        )
        .expect("wonder count table");
        assert_eq!(stored_wonder.lane(), Some(LicenceLane::WonderSuppressed));

        let ref_only_internal = DocRef::reference_only(
            Sha256::from_bytes([0xABu8; 32]),
            url.clone(),
            &core_rights,
            DataShape::InternalRecord,
        )
        .expect("internal reference-only");
        assert_eq!(ref_only_internal.lane(), Some(LicenceLane::InternalT2));

        let tenant_doc = DocRef::tenant_vault(
            Digest32::blake3(b"vault-ct"),
            TenantId::mint("tenant-tx-01").expect("tenant"),
        );
        assert_eq!(tenant_doc.lane(), None);

        let t3_err = DocRef::stored(
            Digest32::blake3(b"t3-blob"),
            url,
            &t3_rights,
            DataShape::Document,
        )
        .expect_err("T3 excluded source must be refused");
        assert_eq!(t3_err.code(), 257);
        assert_eq!(t3_err.exit_code(), 7);
    }
}
