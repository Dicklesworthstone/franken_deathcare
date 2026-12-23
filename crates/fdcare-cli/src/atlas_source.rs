//! Operator-selected atlas inputs, authenticated by the crossing's catalog pin.
//!
//! The catalog is reconstructed from canonical FMT-VINTAGE-1 source manifests
//! using the ingest writer's lineage recipe. No CSV field can supply access,
//! rights, or an evidence class. This adapter performs bounded reads only; it
//! never captures sources, creates an artifact, or changes a ledger.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use fdcare_core::ids::{Digest32, VintageRef};
use fdcare_core::registry::{Milestone, SourceRow, canonical_digest, load_sources, parse_toml};
use fdcare_core::rights::assetbase::{AssetbaseCatalog, CatalogSource, MAX_SOURCES};
use fdcare_core::rights::source_manifest::{CaptureStatus, SourceManifest};
use fdcare_core::rights::{AccessState, ExportForm, LicenceLane, LicenceObligation, TermsStatus};
use fdcare_core::time::DcInstant;

use super::{CliEnv, store_read::ReadError};

const MAX_MANIFEST_BYTES: usize = 64 * 1024;
const MAX_CATALOG_BYTES: usize = 8 * 1024 * 1024;
const ZERO: Digest32 = Digest32::from_bytes([0; 32]);

pub(super) struct AtlasInputs {
    pub root: PathBuf,
    pub manifest: Digest32,
    pub vintage: VintageRef,
    pub producer: Digest32,
    pub catalog: AssetbaseCatalog,
    /// Fixture captures are explicit provenance, never claimed as live data.
    pub fixture_sources: usize,
    /// Latest capture time retained from the authenticated source manifests.
    pub latest_source_fetched: DcInstant,
}

/// One canonical list of source manifests, admitted to one layer of the atlas.
pub(super) struct SourceList {
    pub catalog: AssetbaseCatalog,
    pub fixture_sources: usize,
    pub latest_source_fetched: DcInstant,
}

fn corrupt() -> ReadError {
    ReadError(251, "atlas source manifests are malformed, ambiguous, or changed".into())
}

fn required<'a>(env: &'a CliEnv, key: &str) -> Result<&'a str, ReadError> {
    env.get(key)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ReadError(346, format!("set {key} to select a provisioned atlas snapshot")))
}

pub(super) fn absolute(raw: &str) -> Result<PathBuf, ReadError> {
    let path = PathBuf::from(raw);
    if !path.is_absolute()
        || path.components().any(|part| {
            !matches!(part, Component::RootDir | Component::Normal(_))
        })
    {
        return Err(ReadError(346, "input paths must be absolute without traversal".into()));
    }
    Ok(path)
}

/// Check every component, including the operator-selected root and its ancestors.
fn metadata(path: &Path, directory: bool) -> Result<fs::Metadata, ReadError> {
    let mut prefix = PathBuf::new();
    let parts: Vec<_> = path.components().collect();
    let mut result = None;
    for (index, part) in parts.iter().enumerate() {
        if !matches!(part, Component::RootDir | Component::Normal(_)) {
            return Err(corrupt());
        }
        prefix.push(part.as_os_str());
        let meta = fs::symlink_metadata(&prefix).map_err(|_| {
            ReadError(250, "a provisioned atlas input is unavailable".into())
        })?;
        let want_directory = directory || index + 1 != parts.len();
        if meta.file_type().is_symlink()
            || (want_directory && !meta.is_dir())
            || (!want_directory && !meta.is_file())
        {
            return Err(corrupt());
        }
        result = Some(meta);
    }
    result.ok_or_else(corrupt)
}

#[cfg(unix)]
fn same_file(first: &fs::Metadata, second: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    first.dev() == second.dev() && first.ino() == second.ino()
}

#[cfg(not(unix))]
fn same_file(first: &fs::Metadata, second: &fs::Metadata) -> bool {
    first.len() == second.len() && first.modified().ok() == second.modified().ok()
}

/// Read one operator-selected plain file of at most `limit` bytes that nobody changes meanwhile.
pub(super) fn read_file(path: &Path, limit: usize) -> Result<Vec<u8>, ReadError> {
    let before = metadata(path, false)?;
    if before.len() > limit as u64 {
        return Err(corrupt());
    }
    let file = File::open(path).map_err(|_| corrupt())?;
    let opened = file.metadata().map_err(|_| corrupt())?;
    if !opened.is_file() || !same_file(&before, &opened) {
        return Err(corrupt());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| corrupt())?;
    let after = metadata(path, false)?;
    if bytes.len() > limit
        || bytes.len() as u64 != after.len()
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
        || !same_file(&opened, &after)
    {
        return Err(corrupt());
    }
    Ok(bytes)
}

/// `lane` is the layer the list is for: `CoreT0T1`, or `OdblT1Sa` for share-alike geometry.
fn catalog_from_manifests(
    bytes: &[u8],
    admitted: &[SourceRow],
    lane: LicenceLane,
) -> Result<SourceList, ReadError> {
    let odbl = lane == LicenceLane::OdblT1Sa;
    if bytes.is_empty() || bytes.len() > MAX_CATALOG_BYTES || !bytes.ends_with(b"\n") {
        return Err(corrupt());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| corrupt())?;
    let mut seen = BTreeSet::new();
    let mut sources = Vec::new();
    let mut fixture_sources = 0;
    let mut latest_source_fetched: Option<DcInstant> = None;
    for line in text.strip_suffix('\n').ok_or_else(corrupt)?.split('\n') {
        if sources.len() == MAX_SOURCES || line.is_empty() || line.len() > MAX_MANIFEST_BYTES {
            return Err(corrupt());
        }
        let manifest = SourceManifest::from_json_line(line).map_err(|_| corrupt())?;
        latest_source_fetched = Some(latest_source_fetched.map_or(manifest.fetched, |at| at.max(manifest.fetched)));
        // The shared reader accepts surrounding whitespace for standalone records;
        // this catalog keeps the exact writer bytes and rejects alternate framing.
        if manifest.to_canonical_json() != line || !seen.insert(manifest.source_id.clone()) {
            return Err(corrupt());
        }
        let row = admitted
            .iter()
            .find(|row| row.id == manifest.source_id)
            .ok_or_else(|| ReadError(250, "atlas source is not in the active source registry".into()))?;
        if row.disposition != "Admitted" || manifest.rights.disposition.is_excluded()
            || matches!(manifest.access, AccessState::Forbidden { .. })
        {
            return Err(ReadError(257, "excluded sources cannot enter the atlas".into()));
        }
        let share_alike = row.tier == "T1-SA";
        if !odbl && (share_alike || manifest.lane == LicenceLane::OdblT1Sa) {
            return Err(ReadError(253, "ODbL sources require the separate atlas store".into()));
        }
        if manifest.lane != lane
            || !(if odbl { share_alike } else { matches!(row.tier.as_str(), "T0" | "T1") })
        {
            return Err(ReadError(265, "source rights do not admit this layer of the atlas".into()));
        }
        if manifest.capture_status.is_missing() {
            return Err(ReadError(250, "an uncaptured source cannot supply an atlas snapshot".into()));
        }
        if !matches!(manifest.rights.terms, TermsStatus::Confirmed(pin) if pin != ZERO) {
            return Err(ReadError(260, "atlas source terms are not confirmed".into()));
        }
        if manifest.cas_blake3 == ZERO || manifest.rights.lineage == ZERO {
            return Err(ReadError(235, "atlas source content or lineage pin is absent".into()));
        }
        if manifest.rights.export.is_empty()
            || (!odbl && !manifest.rights.export.contains(&ExportForm::Raw))
            || manifest.rights.purposes.is_empty()
            || matches!(manifest.access, AccessState::Licensed | AccessState::RestrictedPartner)
            || manifest.rights.obligations.iter().any(|obligation| {
                matches!(obligation,
                    LicenceObligation::AgreementTerms { .. }
                        | LicenceObligation::Suppression { .. }
                        | LicenceObligation::NoRedistribution)
            })
        {
            return Err(ReadError(265, "atlas source rights require a different data lane".into()));
        }
        if matches!(manifest.capture_status, CaptureStatus::Fixture { .. }) {
            fixture_sources += 1;
        }
        sources.push(CatalogSource::from_snapshot(&manifest).map_err(|_| corrupt())?);
    }
    let catalog = AssetbaseCatalog::new(sources)
        .map_err(|error| ReadError(error.code(), "atlas source catalog failed validation".into()))?;
    Ok(SourceList {
        catalog,
        fixture_sources,
        latest_source_fetched: latest_source_fetched.ok_or_else(corrupt)?,
    })
}

/// Read the list `key` names, against the compiled source registry.
fn source_list(env: &CliEnv, key: &str, lane: LicenceLane) -> Result<SourceList, ReadError> {
    let path = absolute(required(env, key)?)?;
    let sources = load_sources(
        &parse_toml(include_str!("../../../registries/sources.toml")).map_err(|_| corrupt())?,
        Milestone::M0,
    ).map_err(|_| corrupt())?;
    catalog_from_manifests(&read_file(&path, MAX_CATALOG_BYTES)?, &sources, lane)
}

/// The share-alike sources of the ODbL layer. No core read needs them.
pub(super) fn load_odbl(env: &CliEnv) -> Result<SourceList, ReadError> {
    source_list(env, "FDCARE_ATLAS_ODBL_SOURCES", LicenceLane::OdblT1Sa)
}

/// Only the compiled, admitted ingest closure may supply a new core crossing.
/// Registry overrides and environment variables cannot substitute a producer.
pub(super) fn admitted_producer() -> Result<Digest32, ReadError> {
    let denied = || ReadError(514, "the compiled ingest airlock admission is invalid".into());
    let doc = parse_toml(include_str!("../../../registries/airlocks.toml"))
        .map_err(|_| denied())?;
    let meta = doc.get("meta").ok_or_else(denied)?;
    if meta.get("digest").and_then(|value| value.as_str())
        != Some(canonical_digest(&doc).to_hex().as_str())
    {
        return Err(denied());
    }
    let rows = doc.get("airlock").and_then(|value| value.as_array()).ok_or_else(denied)?;
    let mut matches = rows.iter().filter(|row| {
        row.get("id").and_then(|value| value.as_str()) == Some("airlock-fdcare-ingest")
    });
    let row = matches.next().ok_or_else(denied)?;
    if matches.next().is_some()
        || row.get("status").and_then(|value| value.as_str()) != Some("active")
        || row.get("milestone").and_then(|value| value.as_str()) != Some("M0")
        || row.get("bin").and_then(|value| value.as_str()) != Some("fdcare-ingest")
        || row.get("lane").and_then(|value| value.as_str()) != Some("ingest")
        || row.get("producer") != row.get("closure")
    {
        return Err(denied());
    }
    let pin = Digest32::from_hex(row.get("producer").and_then(|value| value.as_str()).ok_or_else(denied)?)
        .map_err(|_| denied())?;
    if pin == ZERO {
        return Err(denied());
    }
    Ok(pin)
}

pub(super) fn load(env: &CliEnv) -> Result<AtlasInputs, ReadError> {
    let root = absolute(required(env, "FDCARE_ATLAS_ROOT")?)?;
    metadata(&root, true)?;
    let manifest = Digest32::from_hex(required(env, "FDCARE_ATLAS_MANIFEST")?)
        .map_err(|_| ReadError(346, "FDCARE_ATLAS_MANIFEST must be a BLAKE3 digest".into()))?;
    if manifest == ZERO {
        return Err(ReadError(235, "the atlas manifest pin is absent".into()));
    }
    let vintage = VintageRef::mint(required(env, "FDCARE_ATLAS_VINTAGE")?)
        .map_err(|_| ReadError(346, "FDCARE_ATLAS_VINTAGE must be a valid vintage identifier".into()))?;
    let SourceList { catalog, fixture_sources, latest_source_fetched } =
        source_list(env, "FDCARE_ATLAS_SOURCES", LicenceLane::CoreT0T1)?;
    Ok(AtlasInputs {
        root,
        manifest,
        vintage,
        producer: admitted_producer()?,
        catalog,
        fixture_sources,
        latest_source_fetched,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::ids::SourceId;
    use fdcare_core::rights::{InputRole, OdblClass, SourceDisposition, SourceRights};

    fn sources() -> Vec<SourceRow> {
        load_sources(
            &parse_toml(include_str!("../../../registries/sources.toml")).unwrap(),
            Milestone::M0,
        ).unwrap()
    }

    fn manifest() -> SourceManifest {
        let mut manifest = include_str!("../../../data/snapshots/week1/week1_manifest.jsonl")
            .lines()
            // The first line is the snapshot's FMT-CROSS-1 header.
            .skip(1)
            .map(|line| SourceManifest::from_json_line(line).unwrap())
            .find(|manifest| manifest.source_id == "2.04")
            .unwrap();
        manifest.lane = LicenceLane::CoreT0T1;
        manifest.rights = SourceRights::public_core(
            Digest32::blake3(b"synthetic-atlas-source"),
            Digest32::blake3(b"synthetic-atlas-terms"),
        );
        manifest.access = AccessState::BulkDownload;
        manifest.capture_status = CaptureStatus::Fixture {
            fixture_id: "atlas-source-test".into(),
            byte_len: 20,
        };
        manifest
    }

    fn bytes(manifest: &SourceManifest) -> Vec<u8> {
        format!("{}\n", manifest.to_canonical_json()).into_bytes()
    }

    fn refusal(bytes: &[u8]) -> u16 {
        catalog_from_manifests(bytes, &sources(), LicenceLane::CoreT0T1).err().unwrap().0
    }

    #[test]
    fn source_catalog_preserves_ingest_lineage_access_and_snapshot_pins() {
        let manifest = manifest();
        let read = || catalog_from_manifests(&bytes(&manifest), &sources(), LicenceLane::CoreT0T1).unwrap();
        let SourceList { catalog, fixture_sources: fixtures, latest_source_fetched: fetched } = read();
        let source = catalog.source(&SourceId::mint("2.04").unwrap()).unwrap();
        assert_eq!(fixtures, 1);
        assert_eq!(fetched, manifest.fetched);
        assert_eq!(source.manifest, manifest.canonical_digest());
        assert_eq!(source.access, manifest.access);
        assert_eq!(source.rights, manifest.rights);
        assert_eq!(source.lineage.odbl, OdblClass::NotDerived);
        assert!(source.lineage.inputs.contains(&(manifest.cas_blake3, InputRole::ValueSource)));
        assert!(source.lineage.inputs.contains(&(manifest.canonical_digest(), InputRole::Selection)));
        assert_eq!(catalog.digest(), read().catalog.digest());
        assert_ne!(admitted_producer().unwrap(), ZERO);
    }

    #[test]
    fn source_catalog_refuses_duplicates_truncation_whitespace_and_unknown_sources() {
        let mut manifest = manifest();
        let mut duplicate = bytes(&manifest);
        duplicate.extend(bytes(&manifest));
        assert_eq!(refusal(&duplicate), 251);
        assert_eq!(refusal(manifest.to_canonical_json().as_bytes()), 251);
        assert_eq!(refusal(format!(" {}\n", manifest.to_canonical_json()).as_bytes()), 251);
        assert_eq!(refusal(b"\n"), 251);
        manifest.source_id = "not-registered".into();
        assert_eq!(refusal(&bytes(&manifest)), 250);
    }

    #[test]
    fn source_catalog_refuses_missing_restricted_and_odbl_captures() {
        let mut missing = manifest();
        missing.capture_status = CaptureStatus::Missing { reason: "not captured".into(), operator_bead: None };
        assert_eq!(refusal(&bytes(&missing)), 250);
        let mut odbl = manifest();
        odbl.lane = LicenceLane::OdblT1Sa;
        assert_eq!(refusal(&bytes(&odbl)), 253);
        let mut restricted = manifest();
        restricted.access = AccessState::Licensed;
        assert_eq!(refusal(&bytes(&restricted)), 265);
        let mut unconfirmed = manifest();
        unconfirmed.rights.terms = TermsStatus::Unconfirmed;
        assert_eq!(refusal(&bytes(&unconfirmed)), 260);
        let mut absent = manifest();
        absent.rights.lineage = ZERO;
        assert_eq!(refusal(&bytes(&absent)), 235);
        let mut excluded = manifest();
        excluded.rights.disposition = SourceDisposition::Excluded {
            ground: fdcare_core::rights::ExclusionGround::PolicyForbidden { reason: "synthetic policy".into() },
        };
        assert_eq!(refusal(&bytes(&excluded)), 257);
    }

    #[test]
    fn the_share_alike_list_takes_share_alike_sources_and_no_others() {
        let read = |manifest: &SourceManifest|
            catalog_from_manifests(&bytes(manifest), &sources(), LicenceLane::OdblT1Sa);
        let mut osm = manifest();
        osm.source_id = "4.03".into();
        osm.lane = LicenceLane::OdblT1Sa;
        osm.rights = SourceRights::odbl_t1_sa(osm.cas_blake3,
            Digest32::blake3(b"synthetic-atlas-terms"), Digest32::blake3(b"synthetic-attribution"));
        let list = read(&osm).unwrap();
        let source = list.catalog.source(&SourceId::mint("4.03").unwrap()).unwrap();
        assert_eq!(source.lineage.odbl, OdblClass::DerivativeDatabase);
        assert_eq!(read(&manifest()).err().unwrap().0, 265, "a core source is no geometry source");
        // The label alone does not make a source share-alike, or a share-alike source core.
        osm.lane = LicenceLane::CoreT0T1;
        assert_eq!(read(&osm).err().unwrap().0, 265);
        assert_eq!(refusal(&bytes(&osm)), 253);
        let mut relabelled = manifest();
        relabelled.lane = LicenceLane::OdblT1Sa;
        assert_eq!(read(&relabelled).err().unwrap().0, 265);
        assert_eq!(load_odbl(&CliEnv::default()).err().unwrap().0, 346);
    }

    #[test]
    fn paths_and_sizes_are_bounded_before_source_decoding() {
        assert!(absolute("relative/catalog.jsonl").is_err());
        assert!(absolute("/atlas/../catalog.jsonl").is_err());
        assert_eq!(refusal(&vec![b'x'; MAX_CATALOG_BYTES + 1]), 251);
        assert_eq!(refusal(&vec![b'\n'; MAX_SOURCES + 1]), 251);
        assert_eq!(load(&CliEnv::default()).err().unwrap().0, 346);
    }
}
