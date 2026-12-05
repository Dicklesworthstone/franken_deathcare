//! Authenticated, read-only opening of an immutable core atlas (BD-043/BD-044).
//!
//! The artifact layout is the ingest writer's existing `core/manifests/<digest>.json`
//! and `core/csv/<digest>.csv`. The caller independently supplies the manifest pin,
//! source catalog, and admitted producer closure. Neither source rights nor claim
//! knowledge states are trusted from the CSV. Claim references must resolve through
//! a dependency-closed, MAC-verified `CELL-CLAIM` anchor in the bound world.
//!
//! This adapter requires an already read-only store. Even a corrupt ledger can
//! therefore produce only in-memory quarantine diagnostics, never disk mutations.
//! Paths reject symlinks and lexical escapes; as with the filesystem store, the
//! directory must be operator-controlled (this is not a hostile-owner sandbox).

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use fdcare_claim::envelope::parse_json_bounded;
use fdcare_claim::ClaimDecodeError;
use fdcare_core::ids::{Digest32, VintageRef};
use fdcare_core::rights::assetbase::{AssetbaseCatalog, AssetbaseCore, MAX_CONTENT_BYTES};
use fdcare_ledger::claims::{ClaimLedgerView, ClaimReadError};
use fdcare_ledger::ledger::{Anchor, CellId, TraceSink};
use fdcare_world::atlas::Atlas;

use crate::filesystem::FilesystemStore;

/// Same bound as the shared assetbase manifest decoder.
pub const MAX_ATLAS_MANIFEST_BYTES: usize = 64 * 1024;
/// Aggregate canonical claim-body budget, independent of the CSV's byte bound.
pub const MAX_ATLAS_CLAIM_BYTES: usize = 256 * 1024 * 1024;

/// Independent operator inputs, not assertions recovered from the artifact being opened.
pub struct AtlasReadRequest<'a> {
    pub artifact_root: &'a Path,
    pub vintage: VintageRef,
    pub manifest: Digest32,
    pub producer: Digest32,
    pub catalog: &'a AssetbaseCatalog,
}

/// A fully authenticated atlas with the exact ledger and artifact identities used.
pub struct LoadedAtlas {
    pub atlas: Atlas,
    pub anchor: Anchor,
    pub manifest: Digest32,
    pub content: Digest32,
    pub catalog: Digest32,
}

/// Diagnostics are fixed text: paths, source text, and private claim values never escape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtlasReadError {
    code: u16,
    exit_code: u8,
    detail: &'static str,
}

impl AtlasReadError {
    const fn new(code: u16, exit_code: u8, detail: &'static str) -> Self {
        Self {
            code,
            exit_code,
            detail,
        }
    }

    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn exit_code(self) -> u8 {
        self.exit_code
    }
}

impl fmt::Display for AtlasReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for AtlasReadError {}

fn corrupt() -> AtlasReadError {
    AtlasReadError::new(235, 8, "atlas artifact is missing or failed authentication")
}

fn malformed() -> AtlasReadError {
    AtlasReadError::new(251, 8, "invalid or oversized atlas artifact")
}

/// Read a core atlas and all referenced, committed claims without writing any file.
///
/// A manifest pin authenticates the complete manifest before any path is derived.
/// The only path-bearing value recovered from it is a validated 32-byte digest.
/// `AssetbaseCore::open` then verifies its entire canonical encoding, content,
/// source catalog, lanes and crossing contract before claims are read.
pub fn load_atlas(
    store: &mut FilesystemStore,
    cells: &[CellId],
    request: AtlasReadRequest<'_>,
    sink: &mut dyn TraceSink,
) -> Result<LoadedAtlas, AtlasReadError> {
    if !store.is_read_only() {
        return Err(AtlasReadError::new(
            346,
            2,
            "atlas reads require a store opened read-only",
        ));
    }
    if !cells.contains(&CellId::Claim) {
        return Err(AtlasReadError::new(
            235,
            8,
            "atlas reads require an authenticated claim cell",
        ));
    }
    if request.producer == Digest32::from_bytes([0; 32]) {
        return Err(AtlasReadError::new(
            514,
            8,
            "an admitted atlas producer closure is required",
        ));
    }
    checked_directory(request.artifact_root)?;
    let manifest_path = request
        .artifact_root
        .join("core/manifests")
        .join(format!("{}.json", request.manifest.to_hex()));
    let manifest_bytes = read_bounded(&manifest_path, MAX_ATLAS_MANIFEST_BYTES)?;
    if Digest32::blake3(&manifest_bytes) != request.manifest {
        return Err(corrupt());
    }
    let content = content_digest(&manifest_bytes)?;
    let content_path = request
        .artifact_root
        .join("core/csv")
        .join(format!("{}.csv", content.to_hex()));
    let content_bytes = read_bounded(&content_path, MAX_CONTENT_BYTES)?;
    let core = AssetbaseCore::open(
        &manifest_bytes,
        request.manifest,
        &content_bytes,
        request.catalog,
    )
    .map_err(|error| {
        AtlasReadError::new(
            error.code(),
            error.exit_code(),
            "atlas crossing failed authentication or validation",
        )
    })?;
    if core.contract().producer != request.producer {
        return Err(AtlasReadError::new(
            514,
            8,
            "atlas crossing producer differs from the admitted closure",
        ));
    }
    let world = store.identity().world().clone();
    let view = ClaimLedgerView::open(store, world.kind(), cells, sink).map_err(|error| {
        AtlasReadError::new(
            error.code(),
            error.exit_code(),
            "atlas claim ledger failed anchor verification",
        )
    })?;
    let mut claims = BTreeMap::new();
    let mut claim_bytes = 0usize;
    for site in core.sites() {
        for id in std::iter::once(site.loc)
            .chain(site.operator)
            .chain(site.attrs.values().map(|reference| reference.claim))
        {
            if claims.contains_key(&id) {
                continue;
            }
            // A missing reference is a corrupt crossing, not an empty atlas.
            if view.record(id).is_none() {
                return Err(AtlasReadError::new(
                    235,
                    8,
                    "an atlas claim is not committed at the selected anchor",
                ));
            }
            let claim = view.read(store, id).map_err(claim_error)?;
            claim_bytes = claim_bytes
                .checked_add(claim.canonical_body_bytes().len())
                .filter(|total| *total <= MAX_ATLAS_CLAIM_BYTES)
                .ok_or_else(malformed)?;
            claims.insert(id, claim);
        }
    }
    let mut atlas = Atlas::new(world).map_err(|error| {
        AtlasReadError::new(error.code(), error.exit_code(), "atlas world is not admitted")
    })?;
    atlas
        .import_core(
            request.vintage,
            &manifest_bytes,
            request.manifest,
            &content_bytes,
            request.catalog,
            &claims,
        )
        .map_err(|error| {
            AtlasReadError::new(
                error.code(),
                error.exit_code(),
                "atlas claims failed support, world, rights or evidence validation",
            )
        })?;
    Ok(LoadedAtlas {
        atlas,
        anchor: view.anchor().clone(),
        manifest: request.manifest,
        content,
        catalog: request.catalog.digest(),
    })
}

fn claim_error(error: ClaimReadError) -> AtlasReadError {
    let exit_code = match &error {
        ClaimReadError::NotCommitted(_) => 2,
        ClaimReadError::Body { .. } => 8,
        ClaimReadError::Decode { error, .. } => match error {
            ClaimDecodeError::Refused(refusal) => refusal.exit_code(),
            ClaimDecodeError::Unresolved { .. } => 6,
            ClaimDecodeError::NotInvertible { .. } => 8,
        },
    };
    AtlasReadError::new(
        error.code(),
        exit_code,
        "an atlas claim could not be authenticated and re-derived",
    )
}

fn content_digest(bytes: &[u8]) -> Result<Digest32, AtlasReadError> {
    let text = std::str::from_utf8(bytes).map_err(|_| malformed())?;
    let value = parse_json_bounded(text, MAX_ATLAS_MANIFEST_BYTES).map_err(|_| malformed())?;
    let raw = value
        .as_object()
        .and_then(|object| object.get("content_blake3"))
        .and_then(|digest| digest.as_str())
        .ok_or_else(malformed)?;
    // The canonical shared codec allows lowercase hex only. Reject aliases here,
    // before turning even a content-addressed value into a filesystem name.
    if raw.len() != 64
        || !raw
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(malformed());
    }
    Digest32::from_hex(raw).map_err(|_| malformed())
}

fn checked_directory(path: &Path) -> Result<(), AtlasReadError> {
    if !path.is_absolute() {
        return Err(AtlasReadError::new(
            346,
            2,
            "atlas artifact root must be an absolute directory",
        ));
    }
    let mut prefix = PathBuf::new();
    for component in path.components() {
        if matches!(component, Component::ParentDir | Component::CurDir) {
            return Err(AtlasReadError::new(
                346,
                2,
                "relative atlas path components are refused",
            ));
        }
        prefix.push(component.as_os_str());
        if !fs::symlink_metadata(&prefix)
            .map_err(|_| corrupt())?
            .file_type()
            .is_dir()
        {
            return Err(corrupt());
        }
    }
    Ok(())
}

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, AtlasReadError> {
    let parent = path.parent().ok_or_else(corrupt)?;
    checked_directory(parent)?;
    let before = fs::symlink_metadata(path).map_err(|_| corrupt())?;
    if !before.file_type().is_file() {
        return Err(corrupt());
    }
    if before.len() > limit as u64 {
        return Err(malformed());
    }
    let file = File::open(path).map_err(|_| corrupt())?;
    let opened = file.metadata().map_err(|_| corrupt())?;
    if !same_file(&before, &opened) || opened.len() > limit as u64 {
        return Err(corrupt());
    }
    let after_open = fs::symlink_metadata(path).map_err(|_| corrupt())?;
    if !same_file(&opened, &after_open) {
        return Err(corrupt());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| corrupt())?;
    if bytes.len() > limit {
        return Err(malformed());
    }
    checked_directory(parent)?;
    let after_read = fs::symlink_metadata(path).map_err(|_| corrupt())?;
    if !same_file(&opened, &after_read) || opened.len() != bytes.len() as u64 {
        return Err(corrupt());
    }
    Ok(bytes)
}

fn same_file(before: &fs::Metadata, after: &fs::Metadata) -> bool {
    if !before.file_type().is_file()
        || !after.file_type().is_file()
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
    {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        before.dev() == after.dev() && before.ino() == after.ino()
    }
    #[cfg(not(unix))]
    {
        true
    }
}
