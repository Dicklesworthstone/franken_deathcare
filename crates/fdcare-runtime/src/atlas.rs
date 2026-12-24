//! Authenticated, read-only opening of an immutable core atlas (BD-043/BD-044).
//!
//! The artifact layout is the ingest writer's existing `core/manifests/<digest>.json`
//! and `core/csv/<digest>.csv`. The caller independently supplies the manifest pin,
//! source catalog, and admitted producer closure. Neither source rights nor claim
//! knowledge states are trusted from the CSV. Claim references must resolve through
//! a dependency-closed, MAC-verified `CELL-CLAIM` anchor in the bound world.
//! What an artifact was made from can be asked without its claims: [`open_core`] and
//! [`open_odbl`] authenticate the crossing alone, and [`recorded_lineage`] reads the
//! `FMT-LINEAGE-1` node filed beside it.
//!
//! This adapter requires an already read-only store. Even a corrupt ledger can
//! therefore produce only in-memory quarantine diagnostics, never disk mutations.
//! Paths reject symlinks and lexical escapes; as with the filesystem store, the
//! directory must be operator-controlled (this is not a hostile-owner sandbox).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use fdcare_claim::envelope::parse_json_bounded;
use fdcare_claim::{Claim, ClaimDecodeError, KnowledgeState, Producer, RefClassRegistry, UuTerm};
use fdcare_core::ids::{ClaimId, Digest32, VintageRef, WorldKind};
use fdcare_core::rights::assetbase::{
    ArtifactProvenance, AssetbaseCatalog, AssetbaseCore, AssetbaseError, AssetbaseOdbl, CorePart,
    CoreSiteRecord, MAX_CONTENT_BYTES,
};
use fdcare_core::rights::{LicenceLane, LineageNode};
use fdcare_ledger::cas::{BoundedCasReadError, read_cas_verified_bounded};
use fdcare_ledger::claims::{ClaimLedgerView, ClaimReadError};
use fdcare_ledger::ledger::{
    Anchor, CellId, LedgerReader, LedgerTraceEvent, RecordKind, TraceSink,
};
use fdcare_world::atlas::{Atlas, ClaimResolver};

use crate::filesystem::FilesystemStore;

/// Same bound as the shared assetbase manifest decoder.
pub const MAX_ATLAS_MANIFEST_BYTES: usize = 64 * 1024;
/// Canonical claim-body budget of one artifact, independent of the CSV's byte bound. A vintage in
/// parts has this budget for each of them.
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

impl From<AssetbaseError> for AtlasReadError {
    fn from(error: AssetbaseError) -> Self {
        Self::new(
            error.code(),
            error.exit_code(),
            "atlas crossing failed authentication or validation",
        )
    }
}

fn corrupt() -> AtlasReadError {
    AtlasReadError::new(235, 8, "atlas artifact is missing or failed authentication")
}

fn malformed() -> AtlasReadError {
    AtlasReadError::new(251, 8, "invalid or oversized atlas artifact")
}

/// Read a core atlas and all referenced, committed claims without writing any file.
///
/// A manifest pin authenticates the complete manifest before any path is derived.
/// The only path-bearing values recovered from it are validated 32-byte digests.
/// `AssetbaseCore::open_with` then verifies its entire canonical encoding, content,
/// source catalog, lanes and crossing contract before claims are read. When the
/// manifest is a vintage in parts, every part is held to the same checks first.
///
/// Every load ends in one `atlas_load` event on `sink`: the manifest pin, and either the content
/// digest, the claim cell's anchored sequence number, the vintage, site count and catalog digest,
/// or the refusal. No row is logged.
pub fn load_atlas(
    store: &mut FilesystemStore,
    cells: &[CellId],
    request: AtlasReadRequest<'_>,
    sink: &mut dyn TraceSink,
) -> Result<LoadedAtlas, AtlasReadError> {
    let world = store.identity().world().kind();
    let manifest = request.manifest;
    let vintage = request.vintage.clone();
    let result = load(store, cells, request, sink);
    let (detail, body) = match &result {
        Ok(loaded) => (
            format!(
                "vintage={} sites={} catalog={}",
                vintage.as_str(),
                loaded.atlas.sites(&vintage).map_or(0, <[_]>::len),
                loaded.catalog.to_hex()
            ),
            Some(loaded.content),
        ),
        Err(error) => (format!("vintage={} {error}", vintage.as_str()), None),
    };
    sink.emit(LedgerTraceEvent {
        event: "atlas_load",
        world,
        cell: CellId::Claim,
        epoch: 1,
        // The claim prefix the atlas was read at.
        seq: result
            .as_ref()
            .ok()
            .and_then(|loaded| loaded.anchor.hwm(CellId::Claim))
            .map(|(seq, _)| seq),
        digest: Some(manifest),
        body,
        refusal_code: result.as_ref().err().map(|error| error.code()),
        exit_code: result.as_ref().err().map(|error| error.exit_code()),
        detail,
    });
    result
}

fn load(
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
    let core = open_core(
        request.artifact_root,
        request.manifest,
        request.producer,
        request.catalog,
    )?;
    let content = Digest32::blake3(core.content());
    let world = store.identity().world().clone();
    let view = ClaimLedgerView::open(store, world.kind(), cells, sink).map_err(|error| {
        AtlasReadError::new(
            error.code(),
            error.exit_code(),
            "atlas claim ledger failed anchor verification",
        )
    })?;
    let mut counts: Vec<_> = core.parts().iter().map(CorePart::site_count).collect();
    if counts.is_empty() {
        counts.push(core.sites().len());
    }
    let claims = load_claims(core.sites(), &counts, MAX_ATLAS_CLAIM_BYTES, |id| {
        // A missing reference is a corrupt crossing, not an empty atlas.
        if view.record(id).is_none() {
            return Err(AtlasReadError::new(
                235,
                8,
                "an atlas claim is not committed at the selected anchor",
            ));
        }
        let claim = view.read(store, id).map_err(claim_error)?;
        let size = claim.canonical_body_bytes().len();
        Ok((claim, size))
    })?;
    let models = inventory_models(store, &view, core.sites(), &claims, sink)?;
    let mut atlas = Atlas::new(world).map_err(|error| {
        AtlasReadError::new(
            error.code(),
            error.exit_code(),
            "atlas world is not admitted",
        )
    })?;
    atlas
        .import_opened(
            request.vintage,
            core,
            request.catalog,
            &AtlasEvidence { claims, models },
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

struct AtlasEvidence {
    claims: BTreeMap<ClaimId, Claim>,
    models: BTreeMap<ClaimId, Arc<RefClassRegistry>>,
}

impl ClaimResolver for AtlasEvidence {
    fn resolve(&self, id: ClaimId) -> Option<&Claim> {
        self.claims.get(&id)
    }

    fn inventory_registry(&self, id: ClaimId) -> Option<&RefClassRegistry> {
        self.models.get(&id).map(Arc::as_ref)
    }
}

/// An interval can cite a Sim model only through its own CELL-SITE witness
/// at this anchor. Missing or unrelated evidence leaves the interval without
/// a model (706). Corrupt authenticated bytes fail the read itself.
fn inventory_models(
    store: &mut FilesystemStore,
    view: &ClaimLedgerView,
    sites: &[CoreSiteRecord],
    claims: &BTreeMap<ClaimId, Claim>,
    sink: &mut dyn TraceSink,
) -> Result<BTreeMap<ClaimId, Arc<RefClassRegistry>>, AtlasReadError> {
    let mut models = BTreeMap::new();
    let kind = store.identity().world().kind();
    if kind != WorldKind::Sim || !view.is_register(CellId::Site) {
        return Ok(models);
    }
    let mut cited = BTreeMap::<_, Vec<_>>::new();
    for reference in sites.iter().filter_map(|site| site.attrs.get("inventory")) {
        let id = reference.claim;
        let claim = &claims[&id];
        let at = &claim.time().recorded;
        if claim.state() == KnowledgeState::Estimated
            && matches!(claim.uu(), Some(UuTerm::ReferenceClass { .. }))
            && matches!(claim.producer(), Producer::Register(r) if r.as_str() == CellId::Site.canonical_id())
            && at.cell_id == CellId::Site.canonical_id()
            && let Some(digest) = claim.provenance().input_set_digest
            && view
                .record(id)
                .is_some_and(|r| r.deps.contains(&(CellId::Site, at.seq)))
        {
            cited
                .entry((at.seq, at.recorded_at.as_micros(), digest))
                .or_default()
                .push(id);
        }
    }
    if cited.is_empty() {
        return Ok(models);
    }
    let records = LedgerReader::new(kind)
        .read_at_anchor(store, CellId::Site, view.anchor(), sink)
        .map_err(|e| {
            AtlasReadError::new(
                e.code(),
                e.exit_code(),
                "atlas site witness failed verification",
            )
        })?;
    let mut remaining = MAX_ATLAS_CLAIM_BYTES;
    for row in records {
        let Some(ids) = cited.remove(&(row.seq, row.recorded.instant_us, row.body)) else {
            continue;
        };
        if row.kind != RecordKind::Witness {
            continue;
        }
        let bytes = read_cas_verified_bounded(store, kind, CellId::Site, row.body, 64 * 1024, 1)
            .map_err(|e| match e {
                BoundedCasReadError::LimitExceeded => malformed(),
                BoundedCasReadError::Ledger(_) => corrupt(),
            })?;
        remaining = remaining.checked_sub(bytes.len()).ok_or_else(malformed)?;
        if let Some(model) = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|s| RefClassRegistry::parse(s).ok())
        {
            let model = Arc::new(model);
            for id in ids {
                models.insert(id, Arc::clone(&model));
            }
        }
    }
    Ok(models)
}

/// Authenticate one core crossing, and every part of it, by the caller's own pins. No ledger is
/// opened, so nothing is said of the claims its rows name.
pub fn open_core(
    artifact_root: &Path,
    manifest: Digest32,
    producer: Digest32,
    catalog: &AssetbaseCatalog,
) -> Result<AssetbaseCore, AtlasReadError> {
    let lane = lane_folder(artifact_root, "core", producer)?;
    let core = AssetbaseCore::open_with(manifest, catalog, |digest| crossing(&lane, "csv", digest))?;
    admitted(core.contract().producer, producer)?;
    Ok(core)
}

/// Authenticate the ODbL layer of an opened core by the caller's own pins.
pub fn open_odbl(
    artifact_root: &Path,
    manifest: Digest32,
    producer: Digest32,
    catalog: &AssetbaseCatalog,
    core: &AssetbaseCore,
) -> Result<AssetbaseOdbl, AtlasReadError> {
    let lane = lane_folder(artifact_root, "odbl", producer)?;
    let (bytes, content) = crossing(&lane, "jsonl", manifest)?;
    let layer = AssetbaseOdbl::open(&bytes, manifest, &content, catalog, core)?;
    admitted(layer.contract().producer, producer)?;
    Ok(layer)
}

/// The lineage node filed for an opened artifact, or `None` when there is none under the digest its
/// contract states. Whether it is the right one is for [`ArtifactProvenance::check_recorded`].
pub fn recorded_lineage(
    artifact_root: &Path,
    provenance: &ArtifactProvenance,
) -> Result<Option<LineageNode>, AtlasReadError> {
    let lane = if provenance.lane() == LicenceLane::OdblT1Sa {
        "odbl"
    } else {
        "core"
    };
    let digest = provenance.lineage().digest();
    let path = artifact_root
        .join(lane)
        .join("lineage")
        .join(format!("{}.bin", digest.to_hex()));
    if matches!(fs::symlink_metadata(&path), Err(error) if error.kind() == ErrorKind::NotFound) {
        return Ok(None);
    }
    let bytes = read_bounded(&path, MAX_ATLAS_MANIFEST_BYTES)?;
    if Digest32::blake3(&bytes) != digest {
        return Err(corrupt());
    }
    LineageNode::decode_canonical(&bytes)
        .map(Some)
        .map_err(|_| malformed())
}

fn lane_folder(
    artifact_root: &Path,
    lane: &str,
    producer: Digest32,
) -> Result<PathBuf, AtlasReadError> {
    if producer == Digest32::from_bytes([0; 32]) {
        return Err(AtlasReadError::new(
            514,
            8,
            "an admitted atlas producer closure is required",
        ));
    }
    checked_directory(artifact_root)?;
    Ok(artifact_root.join(lane))
}

fn admitted(wrote: Digest32, producer: Digest32) -> Result<(), AtlasReadError> {
    if wrote == producer {
        Ok(())
    } else {
        Err(AtlasReadError::new(
            514,
            8,
            "atlas crossing producer differs from the admitted closure",
        ))
    }
}

/// The manifest filed under `digest`, and the content it names. Only the first is authenticated here.
fn crossing(
    lane: &Path,
    extension: &str,
    digest: Digest32,
) -> Result<(Vec<u8>, Vec<u8>), AtlasReadError> {
    let manifest = read_bounded(
        &lane
            .join("manifests")
            .join(format!("{}.json", digest.to_hex())),
        MAX_ATLAS_MANIFEST_BYTES,
    )?;
    if Digest32::blake3(&manifest) != digest {
        return Err(corrupt());
    }
    let content = content_digest(&manifest)?;
    let content = read_bounded(
        &lane
            .join(extension)
            .join(format!("{}.{extension}", content.to_hex())),
        MAX_CONTENT_BYTES,
    )?;
    Ok((manifest, content))
}

/// Read every claim the sites name once, with its size. The sites stand in artifacts of `counts`
/// sites each, and each artifact may name `most` bytes, those another has already named included.
fn load_claims<C>(
    sites: &[CoreSiteRecord],
    counts: &[usize],
    most: usize,
    mut read: impl FnMut(ClaimId) -> Result<(C, usize), AtlasReadError>,
) -> Result<BTreeMap<ClaimId, C>, AtlasReadError> {
    let mut claims = BTreeMap::new();
    let mut sizes = BTreeMap::new();
    let mut sites = sites.iter();
    for count in counts {
        let mut named = BTreeSet::new();
        let mut used = 0usize;
        for site in sites.by_ref().take(*count) {
            for id in std::iter::once(site.loc)
                .chain(site.operator)
                .chain(site.attrs.values().map(|reference| reference.claim))
                .filter(|id| named.insert(*id))
            {
                let size = match sizes.get(&id) {
                    Some(size) => *size,
                    None => {
                        let (claim, size) = read(id)?;
                        claims.insert(id, claim);
                        sizes.insert(id, size);
                        size
                    }
                };
                used = used
                    .checked_add(size)
                    .filter(|used| *used <= most)
                    .ok_or_else(malformed)?;
            }
        }
    }
    Ok(claims)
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

#[cfg(test)]
mod tests {
    use fdcare_core::ids::{SiteId, SourceId};
    use fdcare_core::rights::assetbase::SiteKindTag;

    use super::*;

    fn claim(name: u8) -> ClaimId {
        ClaimId::from_digest(Digest32::blake3(&[name]))
    }

    fn site(id: u64, name: u8) -> CoreSiteRecord {
        CoreSiteRecord {
            id: SiteId::mint(id),
            kind: SiteKindTag::Cemetery,
            loc: claim(name),
            operator: Some(claim(0)),
            attrs: BTreeMap::new(),
            source: SourceId::mint("synthetic").unwrap(),
            source_vintage: VintageRef::mint("synthetic-v1").unwrap(),
        }
    }

    /// One part cannot spend what another leaves over, and a claim two parts name is read once.
    #[test]
    fn each_part_has_the_claim_budget_of_one_artifact() {
        let sites = [site(1, 1), site(2, 2), site(3, 3)];
        // The claim all three share has 1 byte, the others 4, 5 and 9.
        let sizes =
            BTreeMap::from([(0, 1), (1, 4), (2, 5), (3, 9)].map(|(n, size)| (claim(n), size)));
        let load = |counts: &[usize], most| {
            let mut reads = Vec::new();
            let claims = load_claims(&sites, counts, most, |id| {
                reads.push(id);
                Ok((id, sizes[&id]))
            });
            claims.map(|claims| (claims.len(), reads.len()))
        };
        assert_eq!(load(&[2, 1], 10), Ok((4, 4)), "10 bytes each");
        assert_eq!(load(&[2, 1], 9).unwrap_err().code(), 251, "either is over");
        let second = load(&[1, 2], 10).unwrap_err();
        assert_eq!(second.code(), 251, "15 in the second");
        assert_eq!(load(&[3], 19), Ok((4, 4)));
        assert_eq!(load(&[3], 18).unwrap_err().code(), 251);
    }
}
