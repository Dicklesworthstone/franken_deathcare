//! `fdcare-lab --atlas-seed <dir> <registries> <sites|places>` and
//! `--atlas-renders <dir> <registries> <count> <seed>`: the synthetic national skeleton
//! `GATE-ATLAS-00` reads (BD-043, BD-044, plan §13.8).
//!
//! The seed writes `truth.tsv` from the generating rule before any claim exists, then commits the
//! claims to a real Sim ledger and publishes the core crossing the shipped reader opens, with a small
//! share-alike layer of made-up coordinates beside it. The render
//! pass opens that crossing through `fdcare_runtime::atlas::load_atlas`, plants scenario values and
//! records what the real renderer returned. It judges nothing: `xtask` compares the two files.
//! Every source, site and value here is synthetic and labelled as a fixture.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use fdcare_claim::guards::RenderSink;
use fdcare_claim::lift::epistemic::KuKind;
use fdcare_claim::{
    AbsenceClass, Additivity, AoaStatus, Bound, Claim, ClaimConfidentiality, CodeClass,
    EpistemicStatus, ExtBy, IntervalKind, KnowledgeState, LeafClaimInput, LeafEvidenceSource,
    MeasurandFamily, Producer, ProvenanceNode, QtySpec, RefClassId, Representation,
    SensitivityTier, Support, SupportUnit, TemporalSupport, UuTerm, Validity,
};
use fdcare_core::ids::{
    Digest32, MeasurandId, RegisterRef, ScenarioId, Sha256, SiteId, SourceId, SubjectId, TenantId,
    VintageRef, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::registry::parse_toml;
use fdcare_core::rights::assetbase::{
    ArtifactProvenance, AssetbaseCatalog, AssetbaseCore, AssetbaseOdbl, AttributeRef,
    CatalogSource, CoreSiteRecord, OdblGeom, OsmFeatureKind, SiteKindTag,
};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{
    AccessState, FreshnessState, LicenceLane, LineageNode, OdblClass, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant, Interval, RecordRef, TemporalStamp};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::claims::commit_claim;
use fdcare_ledger::ledger::{
    AppendRequest, CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordKind, RecordTime,
};
use fdcare_runtime::atlas::{AtlasReadRequest, load_atlas};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::atlas::{Atlas, AttributeValue};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const WORLD: &str = "sim:W-atlas-skeleton";
const TENANT: &str = "operator-atlas";
const VINTAGE: &str = "synthetic-skeleton-v1";
const SITE_WITNESS: &[u8] = b"synthetic site-register evidence";
// This model is scoped to the seven-site Sim example. It is never a live registry.
const PLACES_WITNESS: &[u8] = include_bytes!("atlas_inventory.toml");
const TERMS: &[u8] = b"synthetic atlas terms";
/// Capture and evidence instant. Reads observe one hour later, after the short validities expire.
const CAPTURED: i64 = 1_700_000_000;
const OBSERVED: i64 = CAPTURED + 3_600;
/// The first unknown capacities each carry a planted scenario value.
const PLANTED_SCENARIOS: usize = 40;
const KEYS: [(CellId, &str, u8); 2] =
    [(CellId::Site, "site", 0x61), (CellId::Claim, "claim", 0x62)];

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn instant(seconds: i64) -> Result<DcInstant, String> {
    DcInstant::from_secs(seconds).map_err(err)
}

/// Three admitted public source rows with different catalog access states.
fn manifests() -> Result<Vec<SourceManifest>, String> {
    [
        ("2.01", AccessState::BulkDownload),
        ("2.04", AccessState::PublicOnRequest),
        ("2.08", AccessState::OperatorControlled),
    ]
    .into_iter()
    .map(|(id, access)| manifest(id, access))
    .collect()
}

fn manifest(id: &str, access: AccessState) -> Result<SourceManifest, String> {
    let bytes = format!("synthetic atlas source {id}; no publisher bytes");
    let content = Digest32::blake3(bytes.as_bytes());
    Ok(SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: id.to_owned(),
        tape_lane: "synthetic-atlas".to_owned(),
        domain: "synthetic".to_owned(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: CivilDate::new(2023, 11, 14).map_err(err)?,
        fetched: instant(CAPTURED)?,
        data_vintage: format!("synthetic-atlas-{}-v1", id.replace('.', "-")),
        pop_vintage: None,
        cas_blake3: content,
        content_sha256: Sha256::digest(bytes.as_bytes()),
        terms_sha256: Sha256::digest(TERMS),
        rights: SourceRights::public_core(content, Digest32::blake3(TERMS)),
        edition: None,
        access,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::Fixture {
            fixture_id: format!("atlas-skeleton-{id}"),
            byte_len: bytes.len() as u64,
        },
    })
}

/// What the generating rule says about one declared attribute.
enum Truth {
    Known(f64),
    Code(&'static str, &'static str),
    /// The bounds are unsupported and must never leave the claim.
    Unknown(f64, f64),
    Estimated(f64, f64),
    /// An estimate taken from a synthetic reference class.
    Classed(f64, f64),
    NotObservable(f64, f64),
    /// Known at capture, expired before the observation instant.
    Expired(f64),
}

impl Truth {
    /// State at the observation instant, and the planted number text (`-` when there is none).
    fn columns(&self) -> (&'static str, String) {
        match self {
            Self::Known(value) => ("Known", value.to_string()),
            Self::Code(scheme, code) => ("Known", format!("{scheme}:{code}")),
            Self::Unknown(lo, hi) => ("Unknown", format!("{lo}..{hi}")),
            Self::Estimated(lo, hi) | Self::Classed(lo, hi) => ("Estimated", format!("{lo}..{hi}")),
            Self::NotObservable(lo, hi) => ("NotObservable", format!("{lo}..{hi}")),
            Self::Expired(value) => ("Stale", value.to_string()),
        }
    }
}

fn jurisdiction(index: u64) -> Option<Truth> {
    Some(match index % 8 {
        0 | 4 => Truth::Code("jurisdiction", "US-TX"),
        1 | 5 => Truth::Code("jurisdiction", "CA-ON"),
        2 => Truth::Code("jurisdiction", "US-NY"),
        3 => Truth::Unknown(1.0, 9.0),
        _ => return None,
    })
}

fn declared(index: u64) -> Vec<(&'static str, Truth)> {
    let offset = index as f64;
    let mut out = vec![(
        "capacity",
        match index % 7 {
            0 | 5 => Truth::Known(40.0 + offset),
            2 => Truth::Estimated(35.0 + offset, 45.0 + offset),
            3 => Truth::NotObservable(7_000_000.0 + offset, 7_500_000.0 + offset),
            4 => Truth::Expired(5_000_000.0 + offset),
            _ => Truth::Unknown(3_000_000.0 + offset, 9_000_000.0 + offset),
        },
    )];
    out.extend(jurisdiction(index).map(|truth| ("jurisdiction", truth)));
    match index % 12 {
        0 => out.push((
            "operating-status",
            Truth::Code("operating-status", "active"),
        )),
        4 => out.push((
            "operating-status",
            Truth::Code("operating-status", "inactive"),
        )),
        8 => out.push(("operating-status", Truth::Unknown(0.0, 1.0))),
        _ => {}
    }
    out
}

fn kind(index: u64) -> SiteKindTag {
    match index % 4 {
        0 => SiteKindTag::Cemetery,
        1 => SiteKindTag::FuneralEstablishment,
        2 => SiteKindTag::Crematory,
        _ => SiteKindTag::Combination(BTreeSet::from([
            SiteKindTag::FuneralEstablishment,
            SiteKindTag::Crematory,
        ])),
    }
}

/// One site as its table or rule defines it.
struct Planned {
    kind: SiteKindTag,
    attributes: Vec<(&'static str, Truth)>,
}

/// The first `count` sites of the national rule.
fn national(count: u64) -> Vec<Planned> {
    (0..count)
        .map(|index| Planned {
            kind: kind(index),
            attributes: declared(index),
        })
        .collect()
}

/// Seven sites whose places overlap those of the synthetic demand releases (`e2e:wp-09-m0`). The
/// bounds nobody may print run into the millions, so that one is recognised wherever it appears.
fn places() -> Vec<Planned> {
    let place = |code| ("jurisdiction", Truth::Code("jurisdiction", code));
    let unseen = |site: f64| Truth::Unknown(3_000_000.0 + site, 9_000_000.0 + site);
    let hidden = |site: f64| Truth::NotObservable(4_000_000.0 + site, 4_500_000.0 + site);
    let site = |kind, attributes| Planned { kind, attributes };
    vec![
        site(
            SiteKindTag::Cemetery,
            vec![
                ("capacity", Truth::Known(40.0)),
                ("inventory", unseen(1.0)),
                place("US-TX"),
            ],
        ),
        site(
            SiteKindTag::Cemetery,
            vec![
                ("archetype", Truth::Code("archetype", "lawn")),
                ("inventory", Truth::Classed(500.0, 1_500.0)),
                place("US-TX"),
            ],
        ),
        site(
            SiteKindTag::Cemetery,
            vec![
                ("capacity", unseen(3.0)),
                ("columbarium-capacity", hidden(3.0)),
                ("inventory", unseen(33.0)),
                place("US-NM"),
            ],
        ),
        site(
            SiteKindTag::Cemetery,
            vec![
                ("inventory", unseen(4.0)),
                place("US-NV"),
                ("mausoleum-capacity", hidden(4.0)),
            ],
        ),
        site(
            SiteKindTag::FuneralEstablishment,
            vec![
                ("capacity", Truth::Estimated(35.0, 45.0)),
                place("US-NY"),
                (
                    "operating-status",
                    Truth::Code("operating-status", "active"),
                ),
            ],
        ),
        site(
            SiteKindTag::Crematory,
            vec![
                ("capacity", Truth::Expired(5_000_006.0)),
                ("jurisdiction", unseen(6.0)),
            ],
        ),
        site(SiteKindTag::Crematory, vec![("capacity", unseen(7.0))]),
    ]
}

/// One attribute of `places` that its evidence does not support: the case, the site's place in the
/// table, and what an ingest writer would have to be stopped from filing.
static REFUSED: [(&str, usize, &str, Truth); 4] = [
    (
        "status-probability",
        0,
        "operating-status",
        Truth::Estimated(0.6, 0.9),
    ),
    (
        "unclassed-inventory",
        0,
        "inventory",
        Truth::Classed(500.0, 1_500.0),
    ),
    ("known-inventory", 1, "inventory", Truth::Known(950.0)),
    (
        "mausoleum-number",
        3,
        "mausoleum-capacity",
        Truth::Estimated(60.0, 90.0),
    ),
];

fn leaf(
    site: SiteId,
    attribute: &str,
    truth: &Truth,
    source: &CatalogSource,
    world: &WorldRef,
) -> Result<LeafClaimInput, String> {
    let at = instant(CAPTURED)?;
    let interval = |lo, hi, kind| Representation::Interval {
        lo: Bound::Finite(lo),
        hi: Bound::Finite(hi),
        kind,
    };
    let mut epistemic = EpistemicStatus::KnownKnown;
    let mut absence = None;
    let mut uu = None;
    let mut until = CAPTURED + 365 * 86_400;
    let repr = match *truth {
        Truth::Known(value) => interval(value, value, IntervalKind::Enclosure),
        Truth::Code(scheme, code) => Representation::Category(CodeClass::new(scheme, code)),
        Truth::Unknown(lo, hi) => {
            epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
            interval(lo, hi, IntervalKind::Manski)
        }
        Truth::Estimated(lo, hi) => interval(lo, hi, IntervalKind::Credible { level_bps: 9_000 }),
        Truth::Classed(lo, hi) => {
            uu = Some(UuTerm::ReferenceClass {
                refclass: RefClassId::parse("REFCLASS-SYNTHETIC-DENSITY")
                    .map_err(|e| format!("{e:?}"))?,
                epsilon_bps: 500,
            });
            interval(lo, hi, IntervalKind::Credible { level_bps: 9_000 })
        }
        Truth::NotObservable(lo, hi) => {
            absence = Some(AbsenceClass::A0NotLooked);
            interval(lo, hi, IntervalKind::Manski)
        }
        Truth::Expired(value) => {
            until = CAPTURED + 60;
            interval(value, value, IntervalKind::Enclosure)
        }
    };
    let mut subject = Vec::new();
    site.encode_canonical(&mut subject);
    Ok(LeafClaimInput {
        world: world.clone(),
        subject: SubjectId::Manifest(Digest32::blake3(&subject)),
        measurand: MeasurandId::mint(attribute).map_err(err)?,
        family: MeasurandFamily::World,
        qty: QtySpec::new(
            attribute,
            "count",
            "synthetic-register",
            source.vintage.as_str(),
        ),
        support: Support::new(SupportUnit::Site(site), TemporalSupport::Instant, None),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr,
        epistemic,
        // At M0 every ledger leaf is read back as a register entry; any other class refuses 238.
        source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
        absence,
        uu,
        validity: Validity::new(at, instant(until)?, AoaStatus::Inside, "synthetic-atlas"),
        provenance: ProvenanceNode::leaf("synthetic.atlas.skeleton", vec![], vec![]),
        confidentiality: ClaimConfidentiality::new(
            source.rights.clone(),
            BTreeSet::new(),
            SensitivityTier::Public,
            BTreeSet::new(),
        ),
        producer: Producer::Register(RegisterRef::mint("CELL-SITE").map_err(err)?),
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(at, at).map_err(err)?,
            collected: Some(at),
            available: at,
            recorded: RecordRef::new("CELL-SITE", 0, at, None).map_err(err)?,
            vintage: Some(source.vintage.clone()),
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
    })
}

/// The compiled-in reader accepts only the admitted ingest producer.
fn admitted_producer(registries: &Path) -> Result<Digest32, String> {
    let doc = parse_toml(&fs::read_to_string(registries.join("airlocks.toml")).map_err(err)?)
        .map_err(err)?;
    doc.get("airlock")
        .and_then(|rows| rows.as_array())
        .into_iter()
        .flatten()
        .find(|row| row.get("id").and_then(|v| v.as_str()) == Some("airlock-fdcare-ingest"))
        .and_then(|row| row.get("producer"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "airlocks.toml has no ingest producer".to_owned())
        .and_then(|hex| Digest32::from_hex(hex).map_err(err))
}

fn keys() -> BTreeMap<CellId, CellMacKey> {
    KEYS.iter()
        .map(|&(cell, _, byte)| (cell, CellMacKey::from_bytes([byte; 32])))
        .collect()
}

fn identity(selector: &WorldSelector) -> Result<StoreIdentity, String> {
    Ok(StoreIdentity::new(
        selector.world().clone(),
        TenantId::mint(TENANT).map_err(err)?,
    ))
}

/// File an artifact and its lineage node in the folder `lane`, as the writer does.
fn file(
    lane: &Path,
    rows: &str,
    manifest: &[u8],
    content: &[u8],
    provenance: &ArtifactProvenance,
) -> Result<(), String> {
    let node = provenance.lineage().to_canonical_bytes();
    for (folder, extension, bytes) in [
        (rows, rows, content),
        ("lineage", "bin", node.as_slice()),
        ("manifests", "json", manifest),
    ] {
        fs::create_dir_all(lane.join(folder)).map_err(err)?;
        let name = format!("{}.{extension}", Digest32::blake3(bytes));
        fs::write(lane.join(folder).join(name), bytes).map_err(err)?;
    }
    Ok(())
}

/// File `core` where the shipped reader looks for it under `root`, and return its pin.
fn publish(root: &Path, core: &AssetbaseCore) -> Result<String, String> {
    file(
        &root.join("core"),
        "csv",
        &core.manifest_bytes(),
        core.content(),
        core.provenance(),
    )?;
    Ok(core.digest().to_hex())
}

/// The share-alike layer of `core`: made-up coordinates for its first three sites, from a source of
/// its own. `odbl-sources.jsonl` lists that source and `odbl-manifest.txt` names the layer.
fn publish_layer(dir: &Path, core: &AssetbaseCore, producer: Digest32) -> Result<(), String> {
    let mut source = manifest("4.03", AccessState::BulkDownload)?;
    source.lane = LicenceLane::OdblT1Sa;
    source.rights = SourceRights::odbl_t1_sa(
        source.cas_blake3,
        Digest32::blake3(TERMS),
        Digest32::blake3(b"synthetic attribution"),
    );
    let listed = CatalogSource::from_snapshot(&source).map_err(err)?;
    let mut rows = Vec::new();
    for (site, step) in core.sites().iter().zip(0..3_i32) {
        let geometry = OdblGeom {
            source: listed.source.clone(),
            source_vintage: listed.vintage.clone(),
            feature: OsmFeatureKind::Way,
            osm_id: 900_000_001 + u64::from(step.unsigned_abs()),
            latitude_e7: 300_000_000 + step * 1_000,
            longitude_e7: -970_000_000 - step * 1_000,
        };
        rows.push((site.id, geometry));
    }
    let catalog = AssetbaseCatalog::new(vec![listed]).map_err(err)?;
    let layer = AssetbaseOdbl::build(core, rows, &catalog, producer).map_err(err)?;
    file(
        &dir.join("artifacts/odbl"),
        "jsonl",
        &layer.manifest_bytes(),
        layer.content(),
        layer.provenance(),
    )?;
    let line = format!("{}\n", source.to_canonical_json());
    fs::write(dir.join("odbl-sources.jsonl"), line).map_err(err)?;
    fs::write(dir.join("odbl-manifest.txt"), layer.digest().to_hex()).map_err(err)
}

/// Provision `dir` with the `planned` sites and return the one-line JSON summary. Beside them, each
/// of the `refused` attributes gets a copy of the crossing that differs in nothing else.
fn seed(
    dir: &Path,
    registries: &Path,
    planned: &[Planned],
    refused: &[(&str, usize, &str, Truth)],
    witness: &[u8],
) -> Result<String, String> {
    if dir.join("ledger").exists() {
        return Err("partition already provisioned in this directory".into());
    }
    fs::create_dir_all(dir).map_err(err)?;
    let selector = WorldSelector::parse(WORLD).map_err(err)?;
    let world = selector.world().clone();
    let manifests = manifests()?;
    let sources: Vec<_> = manifests
        .iter()
        .map(CatalogSource::from_snapshot)
        .collect::<Result<_, _>>()
        .map_err(err)?;

    let mut truth =
        String::from("site\tkind\tjurisdiction\tattribute\tstate\taccess\tsource\tplanted\n");
    let mut rows = 0_u64;
    for (index, site) in planned.iter().enumerate() {
        let code = site
            .attributes
            .iter()
            .find_map(|(attribute, value)| match value {
                Truth::Code(_, code) if *attribute == "jurisdiction" => Some(*code),
                _ => None,
            })
            .unwrap_or("-");
        for (position, (attribute, value)) in site.attributes.iter().enumerate() {
            let source = &sources[(index + position) % sources.len()];
            let (state, planted) = value.columns();
            writeln!(
                truth,
                "S-{}\t{}\t{code}\t{attribute}\t{state}\t{}\t{}\t{planted}",
                index + 1,
                site.kind.as_str(),
                source.access.as_str(),
                source.source.as_str(),
            )
            .map_err(err)?;
            rows += 1;
        }
    }
    fs::write(dir.join("truth.tsv"), &truth).map_err(err)?;

    let mut lines = String::new();
    for manifest in &manifests {
        lines.push_str(&manifest.to_canonical_json());
        lines.push('\n');
    }
    fs::write(dir.join("sources.jsonl"), lines).map_err(err)?;
    let key_file: String = KEYS
        .iter()
        .map(|&(_, name, byte)| format!("{name} = \"{}\"\n", format!("{byte:02x}").repeat(32)))
        .collect();
    fs::write(dir.join("keys.toml"), key_file).map_err(err)?;

    let mut store =
        FilesystemStore::create(&dir.join("ledger"), identity(&selector)?, keys()).map_err(err)?;
    let recorded =
        RecordTime::new(instant(CAPTURED)?.as_micros(), "synthetic-clock", 0).map_err(err)?;
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Site,
        1,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let evidence = writer
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Witness,
                body_bytes: witness.to_vec(),
                deps: vec![],
                recorded: recorded.clone(),
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            &mut NoopTraceSink,
        )
        .map_err(err)?
        .record;
    writer.close(&mut store).map_err(err)?;
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Claim,
        1,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let mut sites = Vec::new();
    let mut claims = 0_u64;
    let mut commit = |id: SiteId, attribute: &str, truth: &Truth, source: &CatalogSource| {
        let mut input = leaf(id, attribute, truth, source, &world)?;
        if matches!(truth, Truth::Classed(..)) {
            input.provenance.input_set_digest = Some(evidence.body);
        }
        let claim = Claim::derive_leaf(input).map_err(err)?;
        commit_claim(
            &mut store,
            &mut writer,
            &claim,
            vec![(CellId::Site, evidence.seq)],
            recorded.clone(),
            &mut NoopTraceSink,
        )
        .map_err(err)?;
        claims += 1;
        Ok::<_, String>(AttributeRef {
            claim: claim.id(),
            source: source.source.clone(),
        })
    };
    for (index, site) in planned.iter().enumerate() {
        let id = SiteId::mint(index as u64 + 1);
        let home = &sources[index % sources.len()];
        let loc = commit(
            id,
            "location",
            &Truth::Code("synthetic-location", "declared"),
            home,
        )?
        .claim;
        let mut attrs = BTreeMap::new();
        for (position, (attribute, value)) in site.attributes.iter().enumerate() {
            let source = &sources[(index + position) % sources.len()];
            attrs.insert(
                (*attribute).to_owned(),
                commit(id, attribute, value, source)?,
            );
        }
        sites.push(CoreSiteRecord {
            id,
            kind: site.kind.clone(),
            source_vintage: home.vintage.clone(),
            source: home.source.clone(),
            loc,
            operator: None,
            attrs,
        });
    }
    let mut altered = Vec::new();
    for (case, site, attribute, value) in refused {
        let mut copy: Vec<CoreSiteRecord> = sites.clone();
        let record = &mut copy[*site];
        let reference = commit(record.id, attribute, value, &sources[0])?;
        record.attrs.insert((*attribute).to_owned(), reference);
        altered.push((*case, copy));
    }
    writer.close(&mut store).map_err(err)?;
    drop(store);

    let catalog = AssetbaseCatalog::new(sources).map_err(err)?;
    let producer = admitted_producer(registries)?;
    for (case, sites) in altered {
        let core = AssetbaseCore::build(sites, &catalog, producer).map_err(err)?;
        let root = dir.join("refused").join(case);
        let pin = publish(&root, &core)?;
        fs::write(root.join("manifest.txt"), pin).map_err(err)?;
    }
    let count = sites.len();
    let core = AssetbaseCore::build(sites, &catalog, producer).map_err(err)?;
    let worlds = WorldCatalog::new(vec![
        WorldDescriptor::new(selector, core.digest()).map_err(err)?,
    ])
    .map_err(err)?;
    fs::write(dir.join("catalog.toml"), worlds.to_toml()).map_err(err)?;
    let manifest = publish(&dir.join("artifacts"), &core)?;
    fs::write(dir.join("manifest.txt"), &manifest).map_err(err)?;
    publish_layer(dir, &core, producer)?;
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"seed\",\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"sites\":{count},\"attributes\":{rows},\"claims\":{claims},\"sources\":{},\"lane\":\"CoreT0T1\"}}",
        manifests.len()
    ))
}

/// Open the crossing below `root` that the file `pin` names, on the seeded partition and
/// read-only, exactly as a shipped read does.
fn open(
    dir: &Path,
    registries: &Path,
    root: &Path,
    pin: &Path,
) -> Result<(Atlas, VintageRef), String> {
    let selector = WorldSelector::parse(WORLD).map_err(err)?;
    let mut store =
        FilesystemStore::open_read_only(&dir.join("ledger"), identity(&selector)?, keys())
            .map_err(err)?;
    let sources = manifests()?
        .iter()
        .map(CatalogSource::from_snapshot)
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let catalog = AssetbaseCatalog::new(sources).map_err(err)?;
    let vintage = VintageRef::mint(VINTAGE).map_err(err)?;
    let manifest = fs::read_to_string(pin).map_err(err)?;
    let loaded = load_atlas(
        &mut store,
        &[CellId::Site, CellId::Claim],
        AtlasReadRequest {
            artifact_root: root,
            vintage: vintage.clone(),
            manifest: Digest32::from_hex(manifest.trim()).map_err(err)?,
            producer: admitted_producer(registries)?,
            catalog: &catalog,
        },
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    Ok((loaded.atlas, vintage))
}

fn form(value: &AttributeValue) -> (&'static str, String) {
    let bound = |bound: &Bound| match bound {
        Bound::Finite(value) => value.to_string(),
        Bound::Unbounded => "unbounded".to_owned(),
    };
    match value {
        AttributeValue::Point(value) => ("point", value.to_string()),
        AttributeValue::Exact(value) => {
            ("exact", format!("{}e-{}", value.mantissa(), value.scale()))
        }
        AttributeValue::Interval { lo, hi, .. } => {
            ("interval", format!("{}..{}", bound(lo), bound(hi)))
        }
        AttributeValue::Category(code) => ("category", format!("{}:{}", code.scheme, code.code)),
        AttributeValue::State(state) => ("state", format!("{state:?}")),
    }
}

/// Plant one scenario value over each of the first unknown capacities. The factual renders that
/// follow run with these overlays present, so a leak would appear in `renders.tsv`.
fn plant_scenarios(atlas: &mut Atlas, vintage: &VintageRef) -> Result<String, String> {
    let overlay = ScenarioId::mint("synthetic-capacity-overlay").map_err(err)?;
    let observed = instant(OBSERVED)?;
    let mut targets = Vec::new();
    for site in atlas.sites(vintage).map_err(err)? {
        let Some(capacity) = site.attrs.get("capacity") else {
            continue;
        };
        let claim = atlas
            .site_claim(vintage, site.id, capacity.claim)
            .map_err(err)?;
        if claim.state() == KnowledgeState::Unknown {
            targets.push((site.id, claim.clone()));
        }
        if targets.len() == PLANTED_SCENARIOS {
            break;
        }
    }
    let mut out = String::from("site\tfactual_form\tfactual\tscenario_form\tscenario\n");
    for (position, (site, factual)) in targets.into_iter().enumerate() {
        let planted = 777_000.0 + position as f64;
        let mut input = leaf(
            site,
            "capacity",
            &Truth::Estimated(planted, planted + 0.5),
            &CatalogSource {
                source: SourceId::mint("synthetic-overlay").map_err(err)?,
                vintage: factual
                    .time()
                    .vintage
                    .clone()
                    .ok_or("factual claim has no vintage")?,
                manifest: Digest32::blake3(b"synthetic-overlay"),
                access: AccessState::NotCollected,
                rights: factual.confidentiality().rights.clone(),
                lineage: LineageNode {
                    inputs: vec![],
                    transform: Digest32::blake3(b"synthetic-overlay"),
                    odbl: OdblClass::NotDerived,
                },
            },
            factual.world(),
        )?;
        input.family = MeasurandFamily::Scenario {
            overlay: overlay.clone(),
            of: Some(factual.id()),
        };
        input.source_kind = LeafEvidenceSource::DeclaredAssumption;
        let scenario = Claim::derive_leaf(input).map_err(err)?;
        atlas
            .add_scenario(
                overlay.clone(),
                vintage.clone(),
                site,
                "capacity".into(),
                scenario,
            )
            .map_err(err)?;
        let view = atlas
            .render_scenario(
                &overlay,
                vintage,
                site,
                "capacity",
                observed,
                RenderSink::AgentEnvelope,
            )
            .map_err(err)?;
        let (factual_form, factual) = form(&view.factual.value);
        let (scenario_form, scenario) = form(&view.scenario.value);
        writeln!(
            out,
            "S-{}\t{factual_form}\t{factual}\t{scenario_form}\t{scenario}",
            site.as_u64()
        )
        .map_err(err)?;
    }
    Ok(out)
}

/// Render `count` seeded (site, attribute) picks through the real renderer and record each result.
fn renders(dir: &Path, registries: &Path, count: u64, seed: u64) -> Result<String, String> {
    let (mut atlas, vintage) = open(
        dir,
        registries,
        &dir.join("artifacts"),
        &dir.join("manifest.txt"),
    )?;
    let scenarios = plant_scenarios(&mut atlas, &vintage)?;
    fs::write(dir.join("scenarios.tsv"), &scenarios).map_err(err)?;
    let observed = instant(OBSERVED)?;
    let targets: Vec<(SiteId, String)> = atlas
        .sites(&vintage)
        .map_err(err)?
        .iter()
        .flat_map(|site| {
            site.attrs
                .keys()
                .map(|attribute| (site.id, attribute.clone()))
        })
        .collect();
    // xorshift64: the pick sequence depends only on the recorded seed.
    let mut state = seed.max(1);
    let mut out = String::from("render\tsite\tattribute\tstate\taccess\tform\trendered\tscalar\n");
    for render in 0..count {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let (site, attribute) = &targets[(state % targets.len() as u64) as usize];
        let view = atlas
            .render_attribute(
                &vintage,
                *site,
                attribute,
                observed,
                RenderSink::AgentEnvelope,
            )
            .map_err(err)?;
        let scalar = match atlas.known_number(
            &vintage,
            *site,
            attribute,
            observed,
            RenderSink::AgentEnvelope,
        ) {
            Ok(value) => value.to_string(),
            Err(refusal) => format!("refused:{}", refusal.code()),
        };
        let (form, rendered) = form(&view.value);
        writeln!(
            out,
            "{render}\tS-{}\t{attribute}\t{:?}\t{}\t{form}\t{rendered}\t{scalar}",
            site.as_u64(),
            view.state,
            view.access.as_str(),
        )
        .map_err(err)?;
    }
    fs::write(dir.join("renders.tsv"), out).map_err(err)?;
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"renders\",\"renders\":{count},\"declared_attributes\":{},\"scenarios\":{}}}",
        targets.len(),
        scenarios.lines().count() - 1
    ))
}

fn report(result: Result<String, String>) -> i32 {
    match result {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(e) => {
            eprintln!("atlas lab mode failed: {e}");
            5
        }
    }
}

/// Entry point for `--atlas-seed <dir> <registries> <sites|places>`.
///
/// The generating rule's periods 7, 8 and 12 come round together at 168 sites. The attributes follow
/// from those three, so some combinations never occur; every cemetery, for one, is in Texas.
pub fn run_seed(args: &[String]) -> i32 {
    let parsed = match args {
        [dir, registries, sites] if sites == "places" => {
            Some((dir, registries, places(), &REFUSED[..], PLACES_WITNESS))
        }
        [dir, registries, sites] => sites.parse().ok().map(|sites| {
            (
                dir,
                registries,
                national(sites),
                &REFUSED[..0],
                SITE_WITNESS,
            )
        }),
        _ => None,
    };
    let Some((dir, registries, planned, refused, witness)) = parsed else {
        eprintln!("Usage: fdcare-lab --atlas-seed <dir> <registries> <sites|places>");
        return 2;
    };
    report(seed(
        Path::new(dir),
        Path::new(registries),
        &planned,
        refused,
        witness,
    ))
}

/// Entry point for `--atlas-renders <dir> <registries> <count> <seed>`.
pub fn run_renders(args: &[String]) -> i32 {
    let parsed = match args {
        [dir, registries, count, seed] => count
            .parse::<u64>()
            .ok()
            .zip(seed.parse::<u64>().ok())
            .map(|numbers| (dir, registries, numbers)),
        _ => None,
    };
    let Some((dir, registries, (count, seed))) = parsed else {
        eprintln!("Usage: fdcare-lab --atlas-renders <dir> <registries> <count> <seed>");
        return 2;
    };
    report(renders(Path::new(dir), Path::new(registries), count, seed))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// A directory of this run's own, and the repository's registries.
    fn scratch(name: &str) -> (PathBuf, PathBuf) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let dir = root.join("target/test-tmp").join(format!(
            "lab-atlas-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        (dir, root.join("registries"))
    }

    #[test]
    fn the_places_open_and_each_altered_copy_is_refused_for_its_own_reason() {
        let (dir, registries) = scratch("places");
        seed(&dir, &registries, &places(), &REFUSED, PLACES_WITNESS)
            .unwrap_or_else(|e| panic!("seed: {e}"));
        let open = |root: &Path, pin: &Path| open(&dir, &registries, root, pin);
        let (atlas, vintage) = open(&dir.join("artifacts"), &dir.join("manifest.txt")).unwrap();
        assert_eq!(atlas.sites(&vintage).unwrap().len(), places().len());
        let report = atlas
            .render_attribute(
                &vintage,
                SiteId::mint(2),
                "inventory",
                instant(CAPTURED).unwrap(),
                RenderSink::AgentEnvelope,
            )
            .unwrap();
        assert_eq!(
            report.value,
            AttributeValue::Interval {
                lo: Bound::Finite(500.0),
                hi: Bound::Finite(1_500.0),
                kind: IntervalKind::Credible { level_bps: 9_000 },
            }
        );
        for ((case, ..), code) in REFUSED.iter().zip([262, 706, 262, 262]) {
            let root = dir.join("refused").join(case);
            let Err(refusal) = open(&root, &root.join("manifest.txt")) else {
                panic!("{case} was admitted");
            };
            assert!(
                refusal.starts_with(&format!("FDCARE-REF-{code}:")),
                "{case}: {refusal}"
            );
        }
    }

    #[test]
    fn a_witness_without_the_cited_inventory_model_cannot_back_the_interval() {
        let unrelated = std::str::from_utf8(PLACES_WITNESS)
            .unwrap()
            .replace("REFCLASS-SYNTHETIC-DENSITY", "REFCLASS-UNRELATED");
        for (name, witness) in [
            ("no-model", SITE_WITNESS),
            ("unrelated", unrelated.as_bytes()),
        ] {
            let (dir, registries) = scratch(name);
            seed(&dir, &registries, &places(), &[], witness).unwrap();
            let Err(error) = open(
                &dir,
                &registries,
                &dir.join("artifacts"),
                &dir.join("manifest.txt"),
            ) else {
                panic!("{name} authorized an interval");
            };
            assert!(error.starts_with("FDCARE-REF-706:"), "{error}");
        }
    }

    #[test]
    fn a_small_skeleton_seeds_loads_and_renders_through_the_shipped_reader() {
        let (dir, registries) = scratch("national");
        let seed = || seed(&dir, &registries, &national(56), &[], SITE_WITNESS);
        let summary = seed().unwrap_or_else(|e| panic!("seed: {e}"));
        assert!(summary.contains("\"sites\":56"), "{summary}");
        assert!(seed().is_err(), "a second seed refuses");

        let summary =
            renders(&dir, &registries, 500, 43).unwrap_or_else(|e| panic!("renders: {e}"));
        assert!(summary.contains("\"renders\":500"), "{summary}");
        let first = fs::read_to_string(dir.join("renders.tsv")).unwrap();
        for state in [
            "\tKnown\t",
            "\tUnknown\t",
            "\tEstimated\t",
            "\tNotObservable\t",
            "\tStale\t",
        ] {
            assert!(first.contains(state), "no {state:?} render");
        }
        assert!(first.contains("refused:700"));
        renders(&dir, &registries, 500, 43).unwrap();
        assert_eq!(first, fs::read_to_string(dir.join("renders.tsv")).unwrap());
        let scenarios = fs::read_to_string(dir.join("scenarios.tsv")).unwrap();
        assert!(
            scenarios.contains("\tstate\tUnknown\tinterval\t777000.."),
            "{scenarios}"
        );
        assert_eq!(run_seed(&[]), 2);
        assert_eq!(run_renders(&[]), 2);
    }
}
