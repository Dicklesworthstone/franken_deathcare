//! Bounded assetbase crossings shared by ingest and the pure atlas reader.
//!
//! Core CSV contains opaque site identifiers and actual `FMT-CLAIM-1` references,
//! never caller-supplied knowledge states or imputed observations. The world reader
//! resolves references through the claim algebra. Source access and rights come from
//! a pinned catalog. ODbL point geometry lives in a separate JSONL artifact pinned to
//! one exact core artifact. A vintage too large for one core artifact is a list of its
//! parts ([`AssetbaseCore::build_vintage`]). Version 1 is the first frozen version of both
//! formats, so there are no older bytes and version 0 is refused. No CLI admission is
//! implied by these library types.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::ids::{ClaimId, Digest32, OriginId, SiteId, SourceId, VintageRef};
use crate::kernelctl::DeterminismClass;

use super::source_manifest::SourceManifest;
use super::{
    AccessState, CrossingContract, InputRole, LicenceLane, LicenceObligation, LineageNode,
    OdblClass, SourceRights, TermsStatus, UncertaintyForm, VerificationStatus,
};

mod codec;
mod parts;

pub use parts::{CorePart, MAX_PARTS, PARTS_HEADER};

pub const CORE_FORMAT: &str = "FMT-ASSETBASE-CORE-1";
pub const ODBL_FORMAT: &str = "FMT-ASSETBASE-ODBL-1";
pub const MAX_CONTENT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_SITES: usize = 100_000;
pub const MAX_ATTRIBUTES: usize = 64;
pub const MAX_SOURCES: usize = 512;
pub const CORE_HEADER: &str =
    "record,site_id,kind,location_claim,operator_claim,attribute,claim,source_id,source_vintage";
/// Frozen schema signature of `FMT-ASSETBASE-CORE-1`; its BLAKE3 is the registry's `schema_digest`.
pub const CORE_SCHEMA_SIGNATURE: &str = "FMT-ASSETBASE-CORE-1|v1|text-csv-strict\
|manifest=json-line:format,version,lane,content_blake3,catalog_blake3,core_blake3(null),row_count,producer,contract\
|header=record,site_id,kind,location_claim,operator_claim,attribute,claim,source_id,source_vintage\
|rows=site(attribute,claim empty);attribute(kind,location_claim,operator_claim empty)\
|order=site_id asc,site row first,attribute asc|ids=SiteId:<u64>|claims=lower-hex blake3\
|or header=part_manifest,site_rows|rows=lower-hex blake3 of a manifest,sites in it\
|parts=2..=16,none itself a list,same catalog and producer,site ranges asc and disjoint\
|text=ascii,lf-terminated,no quoting";
/// Frozen schema signature of `FMT-ASSETBASE-ODBL-1`; its BLAKE3 is the registry's `schema_digest`.
pub const ODBL_SCHEMA_SIGNATURE: &str = "FMT-ASSETBASE-ODBL-1|v1|text-jsonl-strict\
|manifest=json-line:format,version,lane,content_blake3,catalog_blake3,core_blake3,row_count,producer,contract\
|row=site_id,source_id,source_vintage,feature(Node|Way|Relation),osm_id:u64>0,latitude_e7:i32,longitude_e7:i32\
|order=site_id asc,unique|join=core site ids|text=ascii,lf-terminated,no whitespace,no escapes";

/// Static diagnostics never echo source rows or potentially sensitive external identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetbaseError {
    code: u16,
    reason: &'static str,
}

impl AssetbaseError {
    const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }

    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn refusal_code(self) -> u16 {
        self.code
    }

    /// What did not hold, in fixed words that repeat nothing from a row.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        self.reason
    }

    #[must_use]
    pub const fn exit_code(self) -> u8 {
        match self.code {
            235 | 251 | 514 => 8,
            250 | 252 | 701 => 3,
            _ => 7,
        }
    }
}

impl fmt::Display for AssetbaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for AssetbaseError {}

fn invalid() -> AssetbaseError {
    AssetbaseError::new(
        251,
        "invalid, oversized, or noncanonical assetbase crossing",
    )
}

fn digest_mismatch() -> AssetbaseError {
    AssetbaseError::new(
        235,
        "assetbase manifest, content, or catalog digest mismatch",
    )
}

/// Primitive site-kind vocabulary; claim and domain behavior stay in the world layer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SiteKindTag {
    Cemetery,
    FuneralEstablishment,
    Crematory,
    HydrolysisFacility,
    NorFacility,
    CareCentre,
    TransferService,
    Combination(BTreeSet<SiteKindTag>),
}

impl SiteKindTag {
    pub fn validate(&self) -> Result<(), AssetbaseError> {
        if let Self::Combination(kinds) = self
            && (kinds.len() < 2
                || kinds.len() > 7
                || kinds
                    .iter()
                    .any(|kind| matches!(kind, Self::Combination(_))))
        {
            return Err(invalid());
        }
        Ok(())
    }

    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Cemetery => "Cemetery",
            Self::FuneralEstablishment => "FuneralEstablishment",
            Self::Crematory => "Crematory",
            Self::HydrolysisFacility => "HydrolysisFacility",
            Self::NorFacility => "NorFacility",
            Self::CareCentre => "CareCentre",
            Self::TransferService => "TransferService",
            Self::Combination(_) => "Combination",
        }
    }
}

/// No value, knowledge-state, evidence-class, or access-state setter exists on a reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttributeRef {
    pub claim: ClaimId,
    pub source: SourceId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreSiteRecord {
    pub id: SiteId,
    pub kind: SiteKindTag,
    pub loc: ClaimId,
    pub operator: Option<ClaimId>,
    pub attrs: BTreeMap<String, AttributeRef>,
    pub source: SourceId,
    pub source_vintage: VintageRef,
}

/// Ingest derives this entry from an admitted, content-verified source manifest.
/// The catalog digest binds every field, including access, terms, and lineage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogSource {
    pub source: SourceId,
    pub vintage: VintageRef,
    pub manifest: Digest32,
    pub access: AccessState,
    pub rights: SourceRights,
    pub lineage: LineageNode,
}

impl CatalogSource {
    /// The entry a source snapshot takes in an atlas catalog. Writer and readers share this recipe,
    /// because the catalog digest pinned by every artifact covers it. It grants nothing: whether the
    /// source may enter a lane is for the caller and [`AssetbaseCatalog::new`] to decide.
    pub fn from_snapshot(manifest: &SourceManifest) -> Result<Self, AssetbaseError> {
        let pin = manifest.canonical_digest();
        let mut inputs = vec![
            (manifest.rights.lineage, InputRole::ValueSource),
            (manifest.cas_blake3, InputRole::ValueSource),
            (pin, InputRole::Selection),
        ];
        inputs.sort();
        inputs.dedup();
        Ok(Self {
            source: SourceId::mint(&manifest.source_id)
                .map_err(|_| AssetbaseError::new(251, "invalid atlas source identifier"))?,
            vintage: VintageRef::mint(&manifest.data_vintage)
                .map_err(|_| AssetbaseError::new(252, "invalid atlas source vintage"))?,
            manifest: pin,
            access: manifest.access.clone(),
            rights: manifest.rights.clone(),
            lineage: LineageNode {
                inputs,
                transform: Digest32::blake3(b"fdcare:atlas:verified-source-snapshot:v1\0"),
                odbl: if manifest.lane == LicenceLane::OdblT1Sa {
                    OdblClass::DerivativeDatabase
                } else {
                    OdblClass::NotDerived
                },
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetbaseCatalog {
    sources: BTreeMap<SourceId, CatalogSource>,
    provenance_checks: BTreeMap<SourceId, Result<(), AssetbaseError>>,
    digest: Digest32,
}

impl AssetbaseCatalog {
    /// Canonicalize explicit source records. No access state is inferred or defaulted.
    pub fn new(sources: Vec<CatalogSource>) -> Result<Self, AssetbaseError> {
        if sources.is_empty() || sources.len() > MAX_SOURCES {
            return Err(invalid());
        }
        let mut indexed = BTreeMap::new();
        for source in sources {
            validate_token(source.source.as_str())?;
            validate_token(source.vintage.as_str())?;
            if source.rights.disposition.is_excluded()
                || matches!(source.access, AccessState::Forbidden { .. })
            {
                return Err(AssetbaseError::new(257, "excluded assetbase source"));
            }
            if !source.rights.respects_source_terms(source.source.as_str())
                || source.rights.has_unconfirmed_export_terms()
                || !matches!(source.rights.terms, TermsStatus::Confirmed(_))
            {
                return Err(AssetbaseError::new(
                    260,
                    "assetbase source terms are not confirmed",
                ));
            }
            if source.rights.purposes.is_empty() || source.lineage.inputs.is_empty() {
                return Err(AssetbaseError::new(
                    265,
                    "assetbase source lacks rights or lineage",
                ));
            }
            if source.lineage.inputs.len() > MAX_SOURCES
                || source
                    .lineage
                    .inputs
                    .windows(2)
                    .any(|pair| pair[0] >= pair[1])
            {
                return Err(invalid());
            }
            if source.rights.lineage != source.lineage.digest()
                && !source
                    .lineage
                    .inputs
                    .iter()
                    .any(|(digest, _)| *digest == source.rights.lineage)
            {
                return Err(AssetbaseError::new(
                    235,
                    "source lineage root is not bound to its supplied provenance",
                ));
            }
            if indexed.insert(source.source.clone(), source).is_some() {
                return Err(invalid());
            }
        }
        // Catalog metadata is immutable: hash and classify provenance once, not once
        // per site or attribute. Cached results never enter the canonical wire digest.
        let odbl_roots: BTreeSet<Digest32> = indexed
            .values()
            .filter(|source| source.rights.derived_lane(false, true) == Some(LicenceLane::OdblT1Sa))
            .flat_map(|source| {
                [
                    source.manifest,
                    source.lineage.digest(),
                    source.rights.lineage,
                ]
            })
            .collect();
        let provenance_checks = indexed
            .iter()
            .map(|(id, source)| (id.clone(), check_source_provenance(source, &odbl_roots)))
            .collect();
        let mut bytes = b"fdcare:assetbase-source-catalog:v1\0".to_vec();
        for source in indexed.values() {
            encode_str(source.source.as_str(), &mut bytes);
            encode_str(source.vintage.as_str(), &mut bytes);
            bytes.extend_from_slice(source.manifest.as_bytes());
            source.access.encode_canonical(&mut bytes);
            source.rights.encode_canonical(&mut bytes);
            source.lineage.encode_canonical(&mut bytes);
        }
        Ok(Self {
            sources: indexed,
            provenance_checks,
            digest: Digest32::blake3(&bytes),
        })
    }

    pub fn source(&self, source: &SourceId) -> Result<&CatalogSource, AssetbaseError> {
        self.sources.get(source).ok_or_else(|| {
            AssetbaseError::new(250, "source is absent from the pinned assetbase catalog")
        })
    }

    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }

    #[must_use]
    pub fn sources(&self) -> &BTreeMap<SourceId, CatalogSource> {
        &self.sources
    }

    fn require_lane(
        &self,
        source_id: &SourceId,
        lane: LicenceLane,
    ) -> Result<&CatalogSource, AssetbaseError> {
        let source = self.source(source_id)?;
        let derived = source.rights.derived_lane(false, true);
        if derived != Some(lane) {
            return Err(AssetbaseError::new(
                if derived == Some(LicenceLane::OdblT1Sa) {
                    253
                } else {
                    265
                },
                "assetbase source rights do not admit the requested lane",
            ));
        }
        (*self.provenance_checks.get(source_id).ok_or_else(invalid)?)?;
        Ok(source)
    }
}

fn check_source_provenance(
    source: &CatalogSource,
    odbl_roots: &BTreeSet<Digest32>,
) -> Result<(), AssetbaseError> {
    match source.rights.derived_lane(false, true) {
        Some(LicenceLane::CoreT0T1) => {
            if source.lineage.odbl != OdblClass::NotDerived {
                return Err(AssetbaseError::new(
                    253,
                    "ODbL-derived lineage in core assetbase",
                ));
            }
            lint_core_artifact(source.source.as_str().as_bytes())?;
            lint_core_artifact(source.vintage.as_str().as_bytes())?;
            if source
                .lineage
                .inputs
                .iter()
                .any(|(digest, _)| odbl_roots.contains(digest))
            {
                return Err(AssetbaseError::new(253, "core lineage uses an ODbL source"));
            }
        }
        Some(LicenceLane::OdblT1Sa) if source.lineage.odbl == OdblClass::NotDerived => {
            return Err(AssetbaseError::new(
                265,
                "ODbL source lineage omits derivation classification",
            ));
        }
        _ => {}
    }
    Ok(())
}

fn encode_str(value: &str, bytes: &mut Vec<u8>) {
    bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
    bytes.extend_from_slice(value.as_bytes());
}

fn validate_token(value: &str) -> Result<(), AssetbaseError> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte))
    {
        return Err(invalid());
    }
    Ok(())
}

/// Scan every core artifact before parsing or persistence (INV-ATLAS-4).
/// Geometry provenance is additionally checked through catalog rights and lineage.
pub fn lint_core_artifact(bytes: &[u8]) -> Result<(), AssetbaseError> {
    if bytes.len() > MAX_CONTENT_BYTES {
        return Err(invalid());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let lower = text.to_ascii_lowercase();
    if [
        "osm_id",
        "osm:id",
        "osm-id",
        "osm/node",
        "osm/way",
        "osm/relation",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
        || ["node/", "way/", "relation/"].iter().any(|prefix| {
            lower.match_indices(prefix).any(|(at, _)| {
                lower
                    .as_bytes()
                    .get(at + prefix.len())
                    .is_some_and(u8::is_ascii_digit)
            })
        })
    {
        return Err(AssetbaseError::new(
            254,
            "non-opaque OSM identifier in core assetbase",
        ));
    }
    if ["openstreetmap", "odbl", "osrm"]
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return Err(AssetbaseError::new(
            253,
            "ODbL-derived value or provenance in core assetbase",
        ));
    }
    Ok(())
}

/// Proposed rows in the shared CSV, without a manifest. They are no crossing until
/// [`AssetbaseCore::build`] has checked and sealed them.
pub fn read_core_rows(
    csv: &[u8],
    catalog: &AssetbaseCatalog,
) -> Result<Vec<CoreSiteRecord>, AssetbaseError> {
    lint_core_artifact(csv)?;
    codec::decode_core(csv, catalog)
}

/// Proposed geometry rows in the shared JSONL; [`AssetbaseOdbl::build`] checks them against a core.
pub fn read_odbl_rows(jsonl: &[u8]) -> Result<Vec<(SiteId, OdblGeom)>, AssetbaseError> {
    codec::decode_odbl(jsonl)
}

/// Mint from a core source's stable key. Vintage is excluded; build rejects duplicate IDs.
pub fn mint_site_id(
    catalog: &AssetbaseCatalog,
    source: &SourceId,
    stable_key: &str,
) -> Result<SiteId, AssetbaseError> {
    Ok(SiteId::mint(mint_id(catalog, source, stable_key, b"site")?))
}

/// Origins use a distinct hash domain from sites.
pub fn mint_origin_id(
    catalog: &AssetbaseCatalog,
    source: &SourceId,
    stable_key: &str,
) -> Result<OriginId, AssetbaseError> {
    Ok(OriginId::mint(mint_id(
        catalog, source, stable_key, b"origin",
    )?))
}

fn mint_id(
    catalog: &AssetbaseCatalog,
    source: &SourceId,
    stable_key: &str,
    domain: &[u8],
) -> Result<u64, AssetbaseError> {
    catalog.require_lane(source, LicenceLane::CoreT0T1)?;
    validate_token(stable_key)?;
    lint_core_artifact(stable_key.as_bytes())?;
    let mut bytes = b"fdcare:atlas:opaque-id:v1\0".to_vec();
    bytes.extend_from_slice(domain);
    encode_str(source.as_str(), &mut bytes);
    encode_str(stable_key, &mut bytes);
    let digest = Digest32::blake3(&bytes);
    let mut id = [0; 8];
    id.copy_from_slice(&digest.as_bytes()[..8]);
    Ok(u64::from_le_bytes(id))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ArtifactManifest {
    format: &'static str,
    content: Digest32,
    catalog: Digest32,
    core: Option<Digest32>,
    count: usize,
    contract: CrossingContract,
}

fn make_manifest(
    format: &'static str,
    content: &[u8],
    catalog: &AssetbaseCatalog,
    core: Option<Digest32>,
    count: usize,
    producer: Digest32,
    source_ids: BTreeSet<SourceId>,
) -> Result<ArtifactManifest, AssetbaseError> {
    let mut rights: Option<SourceRights> = None;
    let mut manifests = BTreeSet::new();
    for source_id in source_ids {
        let source = catalog.source(&source_id)?;
        rights = Some(match rights {
            Some(previous) => previous.join(&source.rights),
            None => source.rights.clone(),
        });
        manifests.insert(source.manifest);
    }
    let rights = rights.ok_or_else(invalid)?;
    let mut rights_bytes = Vec::new();
    rights.encode_canonical(&mut rights_bytes);
    let manifests: Vec<_> = manifests.into_iter().collect();
    let content_digest = Digest32::blake3(content);
    let mut inputs: Vec<_> = manifests
        .iter()
        .map(|digest| (*digest, InputRole::ValueSource))
        .collect();
    inputs.push((content_digest, InputRole::Rendering));
    if let Some(core_digest) = core {
        inputs.push((core_digest, InputRole::KeyOnlyJoin));
    }
    inputs.sort();
    inputs.dedup();
    let lineage = LineageNode {
        inputs,
        transform: Digest32::blake3(format.as_bytes()),
        odbl: if core.is_none() {
            OdblClass::NotDerived
        } else {
            OdblClass::DerivativeDatabase
        },
    };
    let contract = CrossingContract {
        schema: Digest32::blake3(format.as_bytes()),
        rights: Digest32::blake3(&rights_bytes),
        lineage: lineage.digest(),
        manifests,
        determinism: DeterminismClass::Exact,
        producer,
        uncertainty: UncertaintyForm::Mixed,
        status: VerificationStatus::SourceInspected,
    };
    Ok(ArtifactManifest {
        format,
        content: content_digest,
        catalog: catalog.digest(),
        core,
        count,
        contract,
    })
}

/// Immutable verified core artifact. Refresh creates another artifact; no mutation API exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetbaseCore {
    manifest: ArtifactManifest,
    /// Ascending by site id, across every part.
    sites: Vec<CoreSiteRecord>,
    content: Vec<u8>,
    /// Empty when the content holds the site rows itself.
    parts: Vec<CorePart>,
}

impl AssetbaseCore {
    pub fn build(
        mut sites: Vec<CoreSiteRecord>,
        catalog: &AssetbaseCatalog,
        producer: Digest32,
    ) -> Result<Self, AssetbaseError> {
        if sites.is_empty() || sites.len() > MAX_SITES {
            return Err(invalid());
        }
        sites.sort_by_key(|site| site.id);
        if sites.windows(2).any(|pair| pair[0].id == pair[1].id) {
            return Err(AssetbaseError::new(
                701,
                "duplicate site identity requires a recorded merge",
            ));
        }
        let mut sources = BTreeSet::new();
        for site in &sites {
            site.kind.validate()?;
            let source = catalog.require_lane(&site.source, LicenceLane::CoreT0T1)?;
            if source.vintage != site.source_vintage {
                return Err(AssetbaseError::new(
                    252,
                    "site vintage disagrees with its source catalog",
                ));
            }
            sources.insert(site.source.clone());
            if site.attrs.len() > MAX_ATTRIBUTES {
                return Err(invalid());
            }
            for (attribute, reference) in &site.attrs {
                lint_core_artifact(attribute.as_bytes())?;
                validate_token(attribute)?;
                catalog.require_lane(&reference.source, LicenceLane::CoreT0T1)?;
                sources.insert(reference.source.clone());
            }
        }
        let content = codec::encode_core(&sites, catalog)?;
        lint_core_artifact(&content)?;
        let manifest = make_manifest(
            CORE_FORMAT,
            &content,
            catalog,
            None,
            sites.len(),
            producer,
            sources,
        )?;
        Ok(Self {
            manifest,
            sites,
            content,
            parts: Vec::new(),
        })
    }

    /// Verify the exact manifest, catalog, and CSV digests before exposing records. A list of parts is
    /// refused, because it says nothing without them: [`Self::open_with`] opens it.
    pub fn open(
        manifest_bytes: &[u8],
        expected_manifest: Digest32,
        csv: &[u8],
        catalog: &AssetbaseCatalog,
    ) -> Result<Self, AssetbaseError> {
        let producer = codec::verify_manifest(
            manifest_bytes,
            expected_manifest,
            csv,
            catalog,
            None,
            CORE_FORMAT,
        )?;
        lint_core_artifact(csv)?;
        let sites = codec::decode_core(csv, catalog)?;
        let artifact = Self::build(sites, catalog, producer)?;
        if artifact.manifest_bytes() != manifest_bytes || artifact.content != csv {
            return Err(invalid());
        }
        Ok(artifact)
    }

    #[must_use]
    pub fn sites(&self) -> &[CoreSiteRecord] {
        &self.sites
    }
    /// The source catalog this artifact was sealed over.
    #[must_use]
    pub fn catalog_digest(&self) -> Digest32 {
        self.manifest.catalog
    }
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        Digest32::blake3(&self.manifest_bytes())
    }
    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }
    #[must_use]
    pub fn manifest_bytes(&self) -> Vec<u8> {
        codec::encode_manifest(&self.manifest)
    }
    #[must_use]
    pub fn contract(&self) -> &CrossingContract {
        &self.manifest.contract
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsmFeatureKind {
    Node,
    Way,
    Relation,
}

/// Point geometry only; no routing, drive time, catchment, or operational use is inferred.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OdblGeom {
    pub source: SourceId,
    pub source_vintage: VintageRef,
    pub feature: OsmFeatureKind,
    pub osm_id: u64,
    pub latitude_e7: i32,
    pub longitude_e7: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetbaseOdbl {
    manifest: ArtifactManifest,
    by_site: Vec<(SiteId, OdblGeom)>,
    content: Vec<u8>,
}

impl AssetbaseOdbl {
    pub fn build(
        core: &AssetbaseCore,
        mut by_site: Vec<(SiteId, OdblGeom)>,
        catalog: &AssetbaseCatalog,
        producer: Digest32,
    ) -> Result<Self, AssetbaseError> {
        if by_site.is_empty() || by_site.len() > MAX_SITES {
            return Err(invalid());
        }
        by_site.sort_by_key(|(site, _)| *site);
        if by_site.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err(invalid());
        }
        let mut sources = BTreeSet::new();
        for (site, geometry) in &by_site {
            if core.sites.binary_search_by_key(site, |row| row.id).is_err() {
                return Err(AssetbaseError::new(
                    254,
                    "ODbL join does not name a core opaque site",
                ));
            }
            if !(-900_000_000..=900_000_000).contains(&geometry.latitude_e7)
                || !(-1_800_000_000..=1_800_000_000).contains(&geometry.longitude_e7)
                || geometry.osm_id == 0
            {
                return Err(invalid());
            }
            let source = catalog.require_lane(&geometry.source, LicenceLane::OdblT1Sa)?;
            if geometry.source_vintage != source.vintage {
                return Err(AssetbaseError::new(
                    252,
                    "geometry vintage disagrees with its source catalog",
                ));
            }
            if !source
                .rights
                .obligations
                .iter()
                .any(|right| matches!(right, LicenceObligation::Attribution { .. }))
            {
                return Err(AssetbaseError::new(
                    265,
                    "ODbL source attribution is missing",
                ));
            }
            sources.insert(geometry.source.clone());
        }
        let content = codec::encode_odbl(&by_site)?;
        let manifest = make_manifest(
            ODBL_FORMAT,
            &content,
            catalog,
            Some(core.digest()),
            by_site.len(),
            producer,
            sources,
        )?;
        Ok(Self {
            manifest,
            by_site,
            content,
        })
    }

    pub fn open(
        manifest_bytes: &[u8],
        expected_manifest: Digest32,
        jsonl: &[u8],
        catalog: &AssetbaseCatalog,
        core: &AssetbaseCore,
    ) -> Result<Self, AssetbaseError> {
        let producer = codec::verify_manifest(
            manifest_bytes,
            expected_manifest,
            jsonl,
            catalog,
            Some(core.digest()),
            ODBL_FORMAT,
        )?;
        let rows = codec::decode_odbl(jsonl)?;
        let artifact = Self::build(core, rows, catalog, producer)?;
        if artifact.manifest_bytes() != manifest_bytes || artifact.content != jsonl {
            return Err(invalid());
        }
        Ok(artifact)
    }

    #[must_use]
    pub fn by_site(&self) -> &[(SiteId, OdblGeom)] {
        &self.by_site
    }
    #[must_use]
    pub fn core_digest(&self) -> Digest32 {
        self.manifest
            .core
            .expect("ODbL manifests always pin a core artifact")
    }
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        Digest32::blake3(&self.manifest_bytes())
    }
    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }
    #[must_use]
    pub fn manifest_bytes(&self) -> Vec<u8> {
        codec::encode_manifest(&self.manifest)
    }
    #[must_use]
    pub fn contract(&self) -> &CrossingContract {
        &self.manifest.contract
    }
}

#[cfg(test)]
mod tests;
