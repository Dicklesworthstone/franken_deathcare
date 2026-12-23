//! Core atlas producer (BD-043). Source pins are authenticated against the
//! immutable snapshot store before the shared S0 crossing can be published.
//! Core CSV and ODbL JSONL retain separate directories and typed join surfaces.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, OriginId, SiteId, SourceId};
use fdcare_core::rights::assetbase::{
    self, AssetbaseCatalog, AssetbaseCore, AssetbaseError, CatalogSource, CoreSiteRecord,
    MAX_CONTENT_BYTES, MAX_SITES, MAX_SOURCES,
};
use fdcare_core::rights::firewall::detect_personal_data;
use fdcare_core::rights::{
    AccessState, CrossingContract, ExportForm, LicenceLane, LicenceObligation, LineageNode,
    TermsStatus,
};

use crate::snapshot::{SnapshotStore, SourceCatalog, SourceManifest, validate_manifest_semantics};

const ZERO_DIGEST: Digest32 = Digest32::from_bytes([0; 32]);
const MAX_SOURCE_MANIFEST_BYTES: usize = 1024 * 1024;

/// Static writer diagnostics retain registered refusal codes without echoing
/// publisher rows, paths or potentially identifying keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtlasWriterError {
    code: u16,
    reason: &'static str,
}

impl AtlasWriterError {
    pub(crate) const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }

    pub const fn code(self) -> u16 {
        self.code
    }

    pub const fn reason(self) -> &'static str {
        self.reason
    }

    pub const fn exit_code(self) -> u8 {
        match self.code {
            235 | 251 | 514 => 8,
            212 | 253 | 254 | 257 | 258 | 260 | 265 => 7,
            _ => 3,
        }
    }
}

impl fmt::Display for AtlasWriterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for AtlasWriterError {}

impl From<AssetbaseError> for AtlasWriterError {
    fn from(error: AssetbaseError) -> Self {
        Self::new(error.code(), error.reason())
    }
}

/// Independently supplied catalog access classifications and source snapshots.
/// The producer receipt is supplied by the admitted caller; this writer does
/// not mint a closure receipt or claim an airlock is admitted.
pub struct AtlasWriterContext<'a> {
    pub snapshots: &'a SnapshotStore,
    pub catalog: &'a SourceCatalog,
    pub catalog_access: &'a BTreeMap<SourceId, AccessState>,
    pub manifests: &'a [SourceManifest],
    pub producer: Digest32,
}

impl AtlasWriterContext<'_> {
    /// The catalog of a core. The artifact pins the whole list, and main refuses a core whose list
    /// names an OpenStreetMap source, so a core sealed over one could never be read.
    pub fn core_catalog(&self) -> Result<AssetbaseCatalog, AtlasWriterError> {
        if self
            .manifests
            .iter()
            .any(|manifest| manifest.lane == LicenceLane::OdblT1Sa)
        {
            return Err(AtlasWriterError::new(
                253,
                "the source list of a core names an OpenStreetMap source",
            ));
        }
        self.verified_catalog()
    }

    /// Derive the shared S0 catalog from actual admitted manifests and CAS bytes.
    /// Callers cannot independently choose a source's rights, access or lineage.
    /// Keep this catalog alongside the crossing when invoking the main reader;
    /// its exact digest is authenticated by the shared artifact manifest.
    pub fn verified_catalog(&self) -> Result<AssetbaseCatalog, AtlasWriterError> {
        if self.producer == ZERO_DIGEST {
            return Err(AtlasWriterError::new(
                514,
                "atlas producer closure receipt is absent",
            ));
        }
        if self.manifests.is_empty() || self.manifests.len() > MAX_SOURCES {
            return Err(AtlasWriterError::new(
                251,
                "atlas catalog exceeds its bounds",
            ));
        }
        let mut sources = Vec::with_capacity(self.manifests.len());
        let mut seen = BTreeSet::new();
        for manifest in self.manifests {
            let source = SourceId::mint(&manifest.source_id)
                .map_err(|_| AtlasWriterError::new(251, "invalid atlas source identifier"))?;
            if !seen.insert(source.clone()) {
                return Err(AtlasWriterError::new(
                    235,
                    "the list names one source twice",
                ));
            }
            let row = self
                .catalog
                .require_admitted(&manifest.source_id)
                .map_err(|error| {
                    AtlasWriterError::new(
                        error.code_num,
                        "atlas source is not admitted by the catalog",
                    )
                })?;
            let core = match manifest.lane {
                LicenceLane::CoreT0T1 => true,
                LicenceLane::OdblT1Sa => false,
                _ => {
                    return Err(AtlasWriterError::new(
                        265,
                        "source lane is not admitted to the public atlas",
                    ));
                }
            };
            if (core && !matches!(row.tier.as_str(), "T0" | "T1")) || (!core && row.tier != "T1-SA")
            {
                return Err(AtlasWriterError::new(
                    if row.tier == "T1-SA" && core {
                        253
                    } else {
                        265
                    },
                    "catalog source tier cannot enter this atlas lane",
                ));
            }
            if self.catalog_access.get(&source) != Some(&manifest.access) {
                return Err(AtlasWriterError::new(
                    265,
                    "atlas access differs from the independently supplied catalog",
                ));
            }
            require_public_rights(manifest, core)?;
            if manifest.capture_status.is_missing() {
                return Err(AtlasWriterError::new(
                    250,
                    "missing snapshot cannot supply an atlas artifact",
                ));
            }
            let manifest_digest = manifest.canonical_digest();
            let mut canonical = manifest.to_canonical_json();
            canonical.push('\n');
            if canonical.len() > MAX_SOURCE_MANIFEST_BYTES {
                return Err(AtlasWriterError::new(
                    251,
                    "atlas source manifest exceeds its bound",
                ));
            }
            let stored = read_bounded(
                &self
                    .snapshots
                    .manifest_file_path(&manifest.source_id, manifest_digest),
                MAX_SOURCE_MANIFEST_BYTES,
            )
            .map_err(|_| {
                AtlasWriterError::new(235, "the store holds no such snapshot of a listed source")
            })?;
            if stored != canonical.as_bytes() {
                return Err(AtlasWriterError::new(
                    235,
                    "atlas source manifest is not the immutable admitted snapshot",
                ));
            }
            let content = read_bounded(
                &self.snapshots.cas_blob_path(manifest.cas_blake3),
                MAX_CONTENT_BYTES,
            )
            .map_err(|_| {
                AtlasWriterError::new(235, "the store lacks the bytes of a listed source")
            })?;
            validate_manifest_semantics(manifest, Some(self.catalog), Some(&content), false)
                .map_err(|error| {
                    AtlasWriterError::new(
                        error.code_num,
                        "atlas source snapshot failed verification",
                    )
                })?;
            if core {
                lint_core_source(&content)?;
            }
            sources.push(CatalogSource::from_snapshot(manifest)?);
        }
        AssetbaseCatalog::new(sources).map_err(Into::into)
    }
}

fn require_public_rights(manifest: &SourceManifest, core: bool) -> Result<(), AtlasWriterError> {
    if manifest.cas_blake3 == ZERO_DIGEST || manifest.rights.lineage == ZERO_DIGEST {
        return Err(AtlasWriterError::new(
            235,
            "atlas source provenance pin is absent",
        ));
    }
    if manifest.rights.disposition.is_excluded() {
        return Err(AtlasWriterError::new(
            257,
            "excluded source cannot enter an atlas crossing",
        ));
    }
    if !manifest.rights.respects_source_terms(&manifest.source_id)
        || manifest.rights.has_unconfirmed_export_terms()
        || !matches!(manifest.rights.terms, TermsStatus::Confirmed(digest) if digest != ZERO_DIGEST)
    {
        return Err(AtlasWriterError::new(
            260,
            "atlas source terms are unconfirmed or held",
        ));
    }
    if manifest.rights.purposes.is_empty()
        || manifest.rights.export.is_empty()
        || matches!(
            manifest.access,
            AccessState::Licensed | AccessState::RestrictedPartner | AccessState::Forbidden { .. }
        )
        || manifest.rights.obligations.iter().any(|obligation| {
            matches!(
                obligation,
                LicenceObligation::AgreementTerms { .. }
                    | LicenceObligation::Suppression { .. }
                    | LicenceObligation::NoRedistribution
            )
        })
        || (core && !manifest.rights.export.contains(&ExportForm::Raw))
    {
        return Err(AtlasWriterError::new(
            265,
            "atlas crossing requires admitted public-source rights",
        ));
    }
    Ok(())
}

/// Validated shared core artifact and the exact authenticated source catalog.
/// Values remain claim references, resolved by the main closure's claim algebra.
#[derive(Clone, Debug)]
pub struct CoreArtifact {
    assetbase: AssetbaseCore,
    catalog: AssetbaseCatalog,
}

impl CoreArtifact {
    pub fn build(
        sites: Vec<CoreSiteRecord>,
        context: &AtlasWriterContext<'_>,
    ) -> Result<Self, AtlasWriterError> {
        let catalog = context.core_catalog()?;
        for site in &sites {
            if site.id.as_u64() == 0
                || site.loc.as_digest() == ZERO_DIGEST
                || site
                    .operator
                    .is_some_and(|claim| claim.as_digest() == ZERO_DIGEST)
                || site
                    .attrs
                    .values()
                    .any(|reference| reference.claim.as_digest() == ZERO_DIGEST)
            {
                return Err(AtlasWriterError::new(
                    251,
                    "atlas site or claim reference is absent",
                ));
            }
        }
        let assetbase = AssetbaseCore::build_vintage(sites, &catalog, context.producer)?;
        Ok(Self { assetbase, catalog })
    }

    pub fn assetbase(&self) -> &AssetbaseCore {
        &self.assetbase
    }

    pub fn catalog(&self) -> &AssetbaseCatalog {
        &self.catalog
    }

    pub fn contract(&self) -> &CrossingContract {
        self.assetbase.contract()
    }

    /// Persist the shared codec's exact bytes; no second manifest dialect exists. The parts of a
    /// vintage come first, so that a list never names one that is not there.
    pub fn write(&self, root: &Path) -> Result<ArtifactReceipt, AtlasWriterError> {
        for part in self.assetbase.parts() {
            publish(
                root,
                "core",
                "csv",
                part.content(),
                &part.manifest_bytes(),
                part.digest(),
                part.provenance().lineage(),
            )?;
        }
        publish(
            root,
            "core",
            "csv",
            self.assetbase.content(),
            &self.assetbase.manifest_bytes(),
            self.assetbase.digest(),
            self.assetbase.provenance().lineage(),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactReceipt {
    /// The shared S0 artifact identity is the manifest digest, not the payload digest.
    pub artifact_digest: Digest32,
    pub content_digest: Digest32,
    pub content_path: PathBuf,
    pub manifest_path: PathBuf,
}

/// Reuse the shared, catalog-gated opaque identity mapping. Publisher keys are
/// only hash inputs; personal data and explicit OSM identifiers are refused.
pub fn mint_site_id(
    catalog: &AssetbaseCatalog,
    source: &SourceId,
    independent_key: &str,
) -> Result<SiteId, AtlasWriterError> {
    validate_identity_key(independent_key)?;
    let id = assetbase::mint_site_id(catalog, source, independent_key)?;
    if id.as_u64() == 0 {
        return Err(AtlasWriterError::new(
            251,
            "reserved zero atlas identity requires explicit resolution",
        ));
    }
    Ok(id)
}

pub fn mint_origin_id(
    catalog: &AssetbaseCatalog,
    source: &SourceId,
    independent_key: &str,
) -> Result<OriginId, AtlasWriterError> {
    validate_identity_key(independent_key)?;
    let id = assetbase::mint_origin_id(catalog, source, independent_key)?;
    if id.as_u64() == 0 {
        return Err(AtlasWriterError::new(
            251,
            "reserved zero atlas identity requires explicit resolution",
        ));
    }
    Ok(id)
}

/// Detect hash collisions and duplicate keys without merging sites or depending
/// on input order. Caller-supplied keys never become serialized identifiers.
pub fn mint_site_ids(
    catalog: &AssetbaseCatalog,
    source: &SourceId,
    independent_keys: &[String],
) -> Result<Vec<SiteId>, AtlasWriterError> {
    if independent_keys.len() > MAX_SITES {
        return Err(AtlasWriterError::new(
            251,
            "atlas identity batch exceeds its bound",
        ));
    }
    let mut seen = BTreeSet::new();
    independent_keys
        .iter()
        .map(|key| {
            let id = mint_site_id(catalog, source, key)?;
            if !seen.insert(id) {
                return Err(AtlasWriterError::new(
                    701,
                    "atlas identity collision or duplicate key requires explicit resolution",
                ));
            }
            Ok(id)
        })
        .collect()
}

fn validate_identity_key(key: &str) -> Result<(), AtlasWriterError> {
    if key.is_empty() || key.len() > 128 {
        return Err(AtlasWriterError::new(
            251,
            "atlas identity requires a bounded independent source key",
        ));
    }
    lint_core_source(key.as_bytes())?;
    if detect_personal_data(key).is_some() {
        return Err(AtlasWriterError::new(
            258,
            "personal data cannot mint an atlas identity",
        ));
    }
    Ok(())
}

fn lint_core_source(bytes: &[u8]) -> Result<(), AtlasWriterError> {
    assetbase::lint_core_artifact(bytes)?;
    let text = std::str::from_utf8(bytes)
        .map_err(|_| AtlasWriterError::new(251, "invalid core source text"))?;
    let lower = text.to_ascii_lowercase();
    if ["osm:node", "osm:way", "osm:relation"]
        .iter()
        .any(|marker| lower.contains(marker))
        || ["node:", "way:", "relation:"].iter().any(|prefix| {
            lower.match_indices(prefix).any(|(at, _)| {
                lower
                    .as_bytes()
                    .get(at + prefix.len())
                    .is_some_and(u8::is_ascii_digit)
            })
        })
    {
        return Err(AtlasWriterError::new(
            254,
            "non-opaque OSM identifier in core source",
        ));
    }
    Ok(())
}

pub(crate) fn publish(
    root: &Path,
    lane: &str,
    extension: &str,
    bytes: &[u8],
    manifest: &[u8],
    artifact_digest: Digest32,
    lineage: &LineageNode,
) -> Result<ArtifactReceipt, AtlasWriterError> {
    if bytes.len() > MAX_CONTENT_BYTES || Digest32::blake3(manifest) != artifact_digest {
        return Err(AtlasWriterError::new(
            235,
            "atlas publication bytes do not match the verified artifact",
        ));
    }
    let lane_root = root.join(lane);
    let content_dir = lane_root.join(extension);
    let lineage_dir = lane_root.join("lineage");
    let manifest_dir = lane_root.join("manifests");
    create_directory(&content_dir)?;
    create_directory(&lineage_dir)?;
    create_directory(&manifest_dir)?;
    let content_digest = Digest32::blake3(bytes);
    let content_path = content_dir.join(format!("{}.{}", content_digest.to_hex(), extension));
    write_immutable(&content_path, bytes)?;
    // The contract states this node only by its digest, so the node itself is kept beside it.
    let node = lineage.digest().to_hex();
    write_immutable(
        &lineage_dir.join(format!("{node}.bin")),
        &lineage.to_canonical_bytes(),
    )?;
    let manifest_path = manifest_dir.join(format!("{}.json", artifact_digest.to_hex()));
    // A manifest is published only after its payload and its lineage node have been synced.
    // Readers authenticate every digest, including when a concurrent write is incomplete.
    write_immutable(&manifest_path, manifest)?;
    tracing::info!(%artifact_digest, %content_digest, lane, "published immutable atlas crossing");
    Ok(ArtifactReceipt {
        artifact_digest,
        content_digest,
        content_path,
        manifest_path,
    })
}

fn io_error() -> AtlasWriterError {
    AtlasWriterError::new(
        235,
        "atlas artifact storage failed verification or durability",
    )
}

pub(crate) fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, AtlasWriterError> {
    if fs::symlink_metadata(path)
        .map_err(|_| io_error())?
        .file_type()
        .is_symlink()
    {
        return Err(io_error());
    }
    let file = File::open(path).map_err(|_| io_error())?;
    if !file.metadata().map_err(|_| io_error())?.is_file() {
        return Err(io_error());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| io_error())?;
    if bytes.len() > limit {
        return Err(io_error());
    }
    Ok(bytes)
}

fn create_directory(path: &Path) -> Result<(), AtlasWriterError> {
    for ancestor in path.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(AtlasWriterError::new(
                    235,
                    "the output folder or one above it is a link or not a folder",
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(io_error()),
        }
    }
    fs::create_dir_all(path).map_err(|_| io_error())
}

fn write_immutable(path: &Path, bytes: &[u8]) -> Result<(), AtlasWriterError> {
    let parent = path.parent().ok_or_else(io_error)?;
    create_directory(&parent.join(".pending"))?;
    crate::snapshot::aggregate::publish_immutable(parent, path, bytes, bytes.len())
        .map_err(|_| io_error())?;
    #[cfg(unix)]
    File::open(parent)
        .and_then(|file| file.sync_all())
        .map_err(|_| io_error())?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::snapshot::CaptureStatus;
    use fdcare_core::ids::{ClaimId, Sha256, VintageRef};
    use fdcare_core::rights::assetbase::{AttributeRef, SiteKindTag};
    use fdcare_core::rights::{FreshnessState, InputRole, SourceRights, VerificationStatus};
    use fdcare_core::time::{CivilDate, DcInstant};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn scratch(label: &str) -> PathBuf {
        let base = std::env::var_os("BUILD_SSD")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
        let path = base.join(format!(
            "atlas-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    pub(crate) fn captured_source(
        root: &Path,
        odbl: bool,
    ) -> (SnapshotStore, SourceCatalog, SourceManifest) {
        let catalog =
            SourceCatalog::parse_str(include_str!("../../../registries/sources.toml")).unwrap();
        let store = SnapshotStore::open(root.join("snapshots")).unwrap();
        let bytes = if odbl {
            b"synthetic ODbL geometry source".as_slice()
        } else {
            b"synthetic public atlas source".as_slice()
        };
        let content = Digest32::blake3(bytes);
        let terms = Digest32::blake3(b"synthetic terms");
        let rights = if odbl {
            SourceRights::odbl_t1_sa(content, terms, Digest32::blake3(b"attribution"))
        } else {
            SourceRights::public_core(content, terms)
        };
        let manifest = SourceManifest {
            wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
            resolver: None,
            source_id: if odbl { "4.03" } else { "4.01" }.into(),
            tape_lane: "atlas-synthetic".into(),
            domain: "US".into(),
            lane: if odbl {
                LicenceLane::OdblT1Sa
            } else {
                LicenceLane::CoreT0T1
            },
            pull_date_utc: CivilDate::new(2026, 12, 1).unwrap(),
            fetched: DcInstant::from_micros(1_796_083_200_000_000),
            data_vintage: "synthetic-2026".into(),
            pop_vintage: None,
            cas_blake3: content,
            content_sha256: Sha256::digest(bytes),
            terms_sha256: Sha256::digest(b"synthetic terms"),
            rights,
            edition: None,
            access: AccessState::BulkDownload,
            acquisition: None,
            pii_stripped_attestation: None,
            freshness: FreshnessState::Current,
            capture_status: CaptureStatus::Fixture {
                fixture_id: "atlas-synthetic".into(),
                byte_len: bytes.len() as u64,
            },
        };
        store
            .admit_snapshot(&manifest, Some(bytes), Some(&catalog), false)
            .unwrap();
        (store, catalog, manifest)
    }

    pub(crate) fn site(source: &str) -> CoreSiteRecord {
        let source = SourceId::mint(source).unwrap();
        CoreSiteRecord {
            id: SiteId::mint(17),
            kind: SiteKindTag::Cemetery,
            source_vintage: VintageRef::mint("synthetic-2026").unwrap(),
            source: source.clone(),
            loc: ClaimId::from_digest(Digest32::blake3(b"location-unknown-claim")),
            operator: None,
            attrs: BTreeMap::from([(
                "capacity".into(),
                AttributeRef {
                    claim: ClaimId::from_digest(Digest32::blake3(b"capacity-unknown-claim")),
                    source,
                },
            )]),
        }
    }

    #[test]
    fn captures_produce_shared_content_addressed_crossings_and_never_overwrite() {
        let root = scratch("publish");
        let (store, catalog, manifest) = captured_source(&root, false);
        let source = SourceId::mint(&manifest.source_id).unwrap();
        let access = BTreeMap::from([(source.clone(), manifest.access.clone())]);
        let manifests = [manifest];
        let context = AtlasWriterContext {
            snapshots: &store,
            catalog: &catalog,
            catalog_access: &access,
            manifests: &manifests,
            producer: Digest32::blake3(b"synthetic-admitted-build"),
        };
        let artifact = CoreArtifact::build(vec![site(source.as_str())], &context).unwrap();
        let receipt = artifact.write(&root.join("atlas")).unwrap();
        assert_eq!(receipt, artifact.write(&root.join("atlas")).unwrap());
        let content = fs::read(&receipt.content_path).unwrap();
        let manifest_bytes = fs::read(&receipt.manifest_path).unwrap();
        let reopened = AssetbaseCore::open(
            &manifest_bytes,
            receipt.artifact_digest,
            &content,
            artifact.catalog(),
        )
        .unwrap();
        assert_eq!(reopened, *artifact.assetbase());
        assert_eq!(Digest32::blake3(&content), receipt.content_digest);
        assert_eq!(Digest32::blake3(&manifest_bytes), receipt.artifact_digest);
        assert!(
            receipt
                .content_path
                .starts_with(root.join("atlas/core/csv"))
        );
        assert!(!root.join("atlas/odbl").exists());
        assert_eq!(
            artifact.contract().status,
            VerificationStatus::SourceInspected
        );
        let admitted = artifact.catalog().source(&source).unwrap();
        assert_eq!(admitted.manifest, manifests[0].canonical_digest());
        assert_eq!(admitted.rights, manifests[0].rights);
        assert!(
            admitted
                .lineage
                .inputs
                .contains(&(manifests[0].cas_blake3, InputRole::ValueSource))
        );
        fs::write(&receipt.content_path, b"planted-corruption").unwrap();
        assert_eq!(artifact.write(&root.join("atlas")).unwrap_err().code(), 235);
        assert_eq!(
            fs::read(receipt.content_path).unwrap(),
            b"planted-corruption"
        );
    }

    #[test]
    fn failed_staging_and_abandoned_partial_bytes_leave_the_same_artifact_retryable() {
        let root = scratch("publication-retry");
        let (store, catalog, manifest) = captured_source(&root, false);
        let source = SourceId::mint(&manifest.source_id).unwrap();
        let access = BTreeMap::from([(source.clone(), manifest.access.clone())]);
        let manifests = [manifest];
        let context = AtlasWriterContext {
            snapshots: &store,
            catalog: &catalog,
            catalog_access: &access,
            manifests: &manifests,
            producer: Digest32::blake3(b"synthetic-build"),
        };
        let artifact = CoreArtifact::build(vec![site(source.as_str())], &context).unwrap();
        let output = root.join("atlas");
        let content_directory = output.join("core/csv");
        fs::create_dir_all(&content_directory).unwrap();
        let pending = content_directory.join(".pending");
        fs::write(&pending, b"staging directory is temporarily unavailable").unwrap();
        assert_eq!(artifact.write(&output).unwrap_err().code(), 235);
        let expected_content = content_directory.join(format!(
            "{}.csv",
            Digest32::blake3(artifact.assetbase().content()).to_hex()
        ));
        let expected_manifest = output
            .join("core/manifests")
            .join(format!("{}.json", artifact.assetbase().digest().to_hex()));
        assert!(!expected_content.exists());
        assert!(!expected_manifest.exists());

        fs::rename(&pending, content_directory.join("staging-blocker")).unwrap();
        fs::create_dir(&pending).unwrap();
        let abandoned = pending.join("interrupted-write");
        fs::write(&abandoned, b"incomplete staged bytes").unwrap();
        let receipt = artifact.write(&output).unwrap();
        assert_eq!(receipt.content_path, expected_content);
        assert_eq!(receipt.manifest_path, expected_manifest);
        assert_eq!(artifact.write(&output).unwrap(), receipt);
        assert_eq!(fs::read(&abandoned).unwrap(), b"incomplete staged bytes");
        let reopened = AssetbaseCore::open(
            &fs::read(&receipt.manifest_path).unwrap(),
            receipt.artifact_digest,
            &fs::read(&receipt.content_path).unwrap(),
            artifact.catalog(),
        )
        .unwrap();
        assert_eq!(reopened, *artifact.assetbase());

        fs::write(&receipt.manifest_path, b"conflicting final bytes").unwrap();
        assert_eq!(artifact.write(&output).unwrap_err().code(), 235);
        assert_eq!(
            fs::read(&receipt.manifest_path).unwrap(),
            b"conflicting final bytes"
        );
    }

    #[test]
    fn forged_manifest_access_vintage_and_cas_bytes_refuse_before_publication() {
        let root = scratch("refusals");
        let (store, catalog, manifest) = captured_source(&root, false);
        let source = SourceId::mint(&manifest.source_id).unwrap();
        let access = BTreeMap::from([(source.clone(), manifest.access.clone())]);
        let manifests = [manifest.clone()];
        let context = AtlasWriterContext {
            snapshots: &store,
            catalog: &catalog,
            catalog_access: &access,
            manifests: &manifests,
            producer: Digest32::blake3(b"synthetic-build"),
        };
        let mut forged = manifest.clone();
        forged.rights.lineage = Digest32::blake3(b"forged-lineage");
        let forged_manifests = [forged];
        let forged_context = AtlasWriterContext {
            manifests: &forged_manifests,
            ..context
        };
        assert_eq!(
            CoreArtifact::build(vec![site(source.as_str())], &forged_context)
                .unwrap_err()
                .code(),
            235
        );
        let mut record = site(source.as_str());
        record.source_vintage = VintageRef::mint("other-vintage").unwrap();
        assert_eq!(
            CoreArtifact::build(vec![record], &context)
                .unwrap_err()
                .code(),
            252
        );
        let empty_access = BTreeMap::new();
        let no_access = AtlasWriterContext {
            catalog_access: &empty_access,
            ..context
        };
        assert_eq!(
            CoreArtifact::build(vec![site(source.as_str())], &no_access)
                .unwrap_err()
                .code(),
            265
        );
        let unadmitted = AtlasWriterContext {
            producer: ZERO_DIGEST,
            ..context
        };
        let error = CoreArtifact::build(vec![site(source.as_str())], &unadmitted).unwrap_err();
        assert_eq!(error.code(), 514);
        assert_eq!(error.exit_code(), 8);
        fs::write(store.cas_blob_path(manifest.cas_blake3), b"tampered source").unwrap();
        assert_eq!(
            CoreArtifact::build(vec![site(source.as_str())], &context)
                .unwrap_err()
                .code(),
            251
        );
        assert!(!root.join("atlas").exists());
    }

    #[test]
    fn public_source_rights_cannot_be_weakened_or_missing_captures_published() {
        let root = scratch("public-rights");
        let (store, catalog, manifest) = captured_source(&root, false);
        let source = SourceId::mint(&manifest.source_id).unwrap();
        for (mut changed, expected) in [
            (manifest.clone(), 265),
            (manifest.clone(), 260),
            (manifest.clone(), 250),
        ] {
            match expected {
                265 => {
                    changed
                        .rights
                        .obligations
                        .insert(LicenceObligation::NoRedistribution);
                }
                260 => {
                    changed.rights.terms = TermsStatus::Unconfirmed;
                }
                _ => {
                    changed.capture_status = CaptureStatus::Missing {
                        reason: "synthetic missing capture".into(),
                        operator_bead: None,
                    };
                }
            }
            let access = BTreeMap::from([(source.clone(), changed.access.clone())]);
            let manifests = [changed];
            let context = AtlasWriterContext {
                snapshots: &store,
                catalog: &catalog,
                catalog_access: &access,
                manifests: &manifests,
                producer: Digest32::blake3(b"synthetic-build"),
            };
            assert_eq!(
                CoreArtifact::build(vec![site(source.as_str())], &context)
                    .unwrap_err()
                    .code(),
                expected
            );
        }
        assert!(!root.join("atlas").exists());
    }

    #[test]
    fn opaque_minting_reuses_shared_identity_and_detects_collisions_over_one_hundred_thousand_sites()
     {
        let root = scratch("identity");
        let (store, catalog, manifest) = captured_source(&root, false);
        let source = SourceId::mint(&manifest.source_id).unwrap();
        let access = BTreeMap::from([(source.clone(), manifest.access.clone())]);
        let manifests = [manifest];
        let context = AtlasWriterContext {
            snapshots: &store,
            catalog: &catalog,
            catalog_access: &access,
            manifests: &manifests,
            producer: Digest32::blake3(b"synthetic-build"),
        };
        let verified = context.verified_catalog().unwrap();
        let keys: Vec<_> = (0..100_000).map(|n| format!("registry-{n}")).collect();
        let ids = mint_site_ids(&verified, &source, &keys).unwrap();
        assert_eq!(ids.len(), 100_000);
        for (key, id) in keys.iter().zip(ids) {
            assert_eq!(
                assetbase::mint_site_id(&verified, &source, key).unwrap(),
                id
            );
            assert_ne!(
                mint_origin_id(&verified, &source, key).unwrap().as_u64(),
                id.as_u64()
            );
        }
        assert_eq!(
            mint_site_ids(&verified, &source, &["same".into(), "same".into()])
                .unwrap_err()
                .code(),
            701
        );
        assert_eq!(
            mint_site_id(&verified, &source, "osm:node:123")
                .unwrap_err()
                .code(),
            254
        );
        assert_eq!(
            mint_site_id(&verified, &source, "ssn:123-45-6789")
                .unwrap_err()
                .code(),
            258
        );
        assert_eq!(AtlasWriterError::new(262, "test").exit_code(), 3);
        assert_eq!(AtlasWriterError::new(212, "test").exit_code(), 7);
    }
}
