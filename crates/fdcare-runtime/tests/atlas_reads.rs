//! The read path uses actual filesystem ledger records, claim re-derivation and
//! the shared crossing codec. Every source and site here is explicitly synthetic.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::guards::RenderSink;
use fdcare_claim::lift::epistemic::KuKind;
use fdcare_claim::{
    Additivity, AoaStatus, Bound, Claim, ClaimConfidentiality, CodeClass, EpistemicStatus, ExtBy,
    IntervalKind, KnowledgeState, LeafClaimInput, LeafEvidenceSource, MeasurandFamily, Producer,
    ProvenanceNode, QtySpec, Representation, SensitivityTier, Support, SupportUnit,
    TemporalSupport, Validity,
};
use fdcare_core::ids::{
    Digest32, MeasurandId, RegisterRef, SiteId, SourceId, SubjectId, TenantId, VintageRef,
    WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::rights::assetbase::{
    ArtifactProvenance, AssetbaseCatalog, AssetbaseCore, AssetbaseOdbl, AttributeRef,
    CatalogSource, CoreSiteRecord, OdblGeom, OsmFeatureKind, SiteKindTag,
};
use fdcare_core::rights::{AccessState, InputRole, LineageNode, OdblClass, SourceRights};
use fdcare_core::time::{DcInstant, Interval, RecordRef, TemporalStamp};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::claims::commit_claim;
use fdcare_ledger::ledger::{
    AppendRequest, CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordKind, RecordTime,
    VecTraceSink,
};
use fdcare_runtime::atlas::{
    AtlasReadError, AtlasReadRequest, LoadedAtlas, MAX_ATLAS_MANIFEST_BYTES, load_atlas, open_core,
    open_odbl, recorded_lineage,
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::atlas::AttributeValue;

static NEXT: AtomicU64 = AtomicU64::new(1);
const CELLS: [CellId; 2] = [CellId::Site, CellId::Claim];
const AT_SECONDS: i64 = 1_700_000_000;

fn instant(seconds: i64) -> DcInstant {
    DcInstant::from_secs(seconds).unwrap()
}

fn world(instance: &str) -> WorldRef {
    WorldRef::new(WorldKind::Sim, WorldInstance::mint(instance).unwrap())
}

fn keys() -> BTreeMap<CellId, CellMacKey> {
    BTreeMap::from([
        (CellId::Site, CellMacKey::from_bytes([0x61; 32])),
        (CellId::Claim, CellMacKey::from_bytes([0x62; 32])),
    ])
}

fn scratch() -> PathBuf {
    loop {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp/atlas-runtime")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
        if !root.exists() {
            fs::create_dir_all(&root).unwrap();
            return root.canonicalize().unwrap();
        }
    }
}

fn leaf(
    site: SiteId,
    attribute: &str,
    source: &CatalogSource,
    claim_world: WorldRef,
    public_producer: bool,
) -> LeafClaimInput {
    let at = instant(AT_SECONDS);
    let mut site_bytes = Vec::new();
    site.encode_canonical(&mut site_bytes);
    LeafClaimInput {
        world: claim_world,
        subject: SubjectId::Manifest(Digest32::blake3(&site_bytes)),
        measurand: MeasurandId::mint(attribute).unwrap(),
        family: MeasurandFamily::World,
        qty: QtySpec::new(
            "capacity",
            "count",
            "synthetic-register",
            source.vintage.as_str(),
        ),
        support: Support::new(SupportUnit::Site(site), TemporalSupport::Instant, None),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(40.0),
            hi: Bound::Finite(40.0),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
        absence: None,
        uu: None,
        validity: Validity::new(
            at,
            instant(AT_SECONDS + 86400),
            AoaStatus::Inside,
            "synthetic-atlas",
        ),
        provenance: ProvenanceNode::leaf("synthetic.atlas.register", vec![], vec![]),
        confidentiality: ClaimConfidentiality::new(
            source.rights.clone(),
            BTreeSet::new(),
            SensitivityTier::Public,
            BTreeSet::new(),
        ),
        producer: if public_producer {
            Producer::Public {
                source: source.source.clone(),
                vintage: source.vintage.clone(),
            }
        } else {
            Producer::Register(RegisterRef::mint("CELL-SITE").unwrap())
        },
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(at, at).unwrap(),
            collected: Some(at),
            available: at,
            recorded: RecordRef::new("CELL-SITE", 0, at, None).unwrap(),
            vintage: Some(source.vintage.clone()),
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
    }
}

struct Fixture {
    root: PathBuf,
    identity: StoreIdentity,
    catalog: AssetbaseCatalog,
    source: CatalogSource,
    core: AssetbaseCore,
    vintage: VintageRef,
    producer: Digest32,
}

impl Fixture {
    fn new() -> Self {
        Self::with_inputs(true, world("atlas-read"), false)
    }

    fn with_inputs(commit_capacity: bool, claim_world: WorldRef, public_producer: bool) -> Self {
        let root = scratch();
        let identity = StoreIdentity::new(
            world("atlas-read"),
            TenantId::mint("atlas-operator").unwrap(),
        );
        let mut store =
            FilesystemStore::create(&root.join("ledger"), identity.clone(), keys()).unwrap();
        let vintage = VintageRef::mint("synthetic-atlas-v1").unwrap();
        let source_root = Digest32::blake3(b"synthetic-atlas-source");
        let source = CatalogSource {
            source: SourceId::mint("synthetic-atlas-catalog").unwrap(),
            vintage: vintage.clone(),
            manifest: Digest32::blake3(b"synthetic-atlas-manifest"),
            rights: SourceRights::public_core(
                source_root,
                Digest32::blake3(b"synthetic-atlas-terms"),
            ),
            access: AccessState::PublicOnRequest,
            lineage: LineageNode {
                inputs: vec![(source_root, InputRole::ValueSource)],
                transform: Digest32::blake3(b"synthetic-atlas-catalog-transform"),
                odbl: OdblClass::NotDerived,
            },
        };
        let catalog = AssetbaseCatalog::new(vec![source.clone()]).unwrap();
        let producer = Digest32::blake3(b"synthetic-admitted-atlas-closure");
        let mut writer = LedgerWriter::open(
            &mut store,
            WorldKind::Sim,
            CellId::Site,
            1,
            &mut NoopTraceSink,
        )
        .unwrap();
        let recorded =
            RecordTime::new(instant(AT_SECONDS).as_micros(), "synthetic-clock", 0).unwrap();
        let record = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    // A witnessed source snapshot is not a forecast registration.
                    kind: RecordKind::Witness,
                    body_bytes: b"synthetic site-register snapshot".to_vec(),
                    deps: Vec::new(),
                    recorded: recorded.clone(),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                &mut NoopTraceSink,
            )
            .unwrap();
        writer.close(&mut store).unwrap();
        let mut writer = LedgerWriter::open(
            &mut store,
            WorldKind::Sim,
            CellId::Claim,
            1,
            &mut NoopTraceSink,
        )
        .unwrap();
        let mut sites = Vec::new();
        for index in 1..=2 {
            let site = SiteId::mint(index);
            let mut location = leaf(
                site,
                "location",
                &source,
                claim_world.clone(),
                public_producer,
            );
            location.repr = Representation::Category(CodeClass::new(
                "synthetic-location",
                format!("site-{index}"),
            ));
            let location = Claim::derive_leaf(location).unwrap();
            let loc = location.id();
            let mut capacity = leaf(
                site,
                "capacity",
                &source,
                claim_world.clone(),
                public_producer,
            );
            if index == 2 {
                capacity.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
                capacity.repr = Representation::Interval {
                    lo: Bound::Finite(3_000.0),
                    hi: Bound::Finite(9_000.0),
                    kind: IntervalKind::Manski,
                };
            }
            let capacity = Claim::derive_leaf(capacity).unwrap();
            let capacity_id = capacity.id();
            let mut jurisdiction = leaf(
                site,
                "jurisdiction",
                &source,
                claim_world.clone(),
                public_producer,
            );
            jurisdiction.repr =
                Representation::Category(CodeClass::new("jurisdiction", "US-TX"));
            let jurisdiction = Claim::derive_leaf(jurisdiction).unwrap();
            let jurisdiction_id = jurisdiction.id();
            let mut committed = vec![location, jurisdiction];
            if commit_capacity {
                committed.push(capacity);
            }
            for claim in committed {
                commit_claim(
                    &mut store,
                    &mut writer,
                    &claim,
                    vec![(CellId::Site, record.record.seq)],
                    recorded.clone(),
                    &mut NoopTraceSink,
                )
                .unwrap();
            }
            sites.push(CoreSiteRecord {
                id: site,
                kind: SiteKindTag::FuneralEstablishment,
                loc,
                operator: None,
                attrs: BTreeMap::from([
                    (
                        "capacity".to_owned(),
                        AttributeRef {
                            claim: capacity_id,
                            source: source.source.clone(),
                        },
                    ),
                    (
                        "jurisdiction".to_owned(),
                        AttributeRef {
                            claim: jurisdiction_id,
                            source: source.source.clone(),
                        },
                    ),
                ]),
                source: source.source.clone(),
                source_vintage: vintage.clone(),
            });
        }
        writer.close(&mut store).unwrap();
        drop(store);
        let core = AssetbaseCore::build(sites, &catalog, producer).unwrap();
        let fixture = Self {
            root,
            identity,
            catalog,
            source,
            core,
            vintage,
            producer,
        };
        fixture.publish();
        fixture
    }

    fn artifact_root(&self) -> PathBuf {
        self.root.join("artifacts")
    }

    fn manifest_path(&self) -> PathBuf {
        self.artifact_root()
            .join("core/manifests")
            .join(format!("{}.json", self.core.digest().to_hex()))
    }

    fn content_path(&self) -> PathBuf {
        self.artifact_root().join("core/csv").join(format!(
            "{}.csv",
            Digest32::blake3(self.core.content()).to_hex()
        ))
    }

    fn publish(&self) {
        fs::create_dir_all(self.manifest_path().parent().unwrap()).unwrap();
        fs::create_dir_all(self.content_path().parent().unwrap()).unwrap();
        fs::write(self.manifest_path(), self.core.manifest_bytes()).unwrap();
        fs::write(self.content_path(), self.core.content()).unwrap();
    }

    fn read(&self) -> Result<LoadedAtlas, AtlasReadError> {
        self.read_at(
            &self.artifact_root(),
            self.core.digest(),
            self.producer,
            &self.catalog,
            &CELLS,
        )
    }

    fn read_at(
        &self,
        artifact_root: &Path,
        manifest: Digest32,
        producer: Digest32,
        catalog: &AssetbaseCatalog,
        cells: &[CellId],
    ) -> Result<LoadedAtlas, AtlasReadError> {
        let mut store = FilesystemStore::open_read_only(
            &self.root.join("ledger"),
            self.identity.clone(),
            keys(),
        )
        .unwrap();
        load_atlas(
            &mut store,
            cells,
            AtlasReadRequest {
                artifact_root,
                vintage: self.vintage.clone(),
                manifest,
                producer,
                catalog,
            },
            &mut NoopTraceSink,
        )
    }
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(path: &Path, output: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let metadata = fs::symlink_metadata(path).unwrap();
        if metadata.is_dir() {
            for child in fs::read_dir(path).unwrap() {
                visit(&child.unwrap().path(), output);
            }
        } else if metadata.is_file() {
            output.insert(path.to_path_buf(), fs::read(path).unwrap());
        }
    }
    let mut output = BTreeMap::new();
    visit(root, &mut output);
    output
}

#[test]
fn atlas_load_rederives_committed_claims_and_preserves_every_stored_byte() {
    let fixture = Fixture::new();
    let before = snapshot(&fixture.root);
    let loaded = fixture.read().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(loaded.manifest, fixture.core.digest());
    assert_eq!(loaded.content, Digest32::blake3(fixture.core.content()));
    assert_eq!(loaded.catalog, fixture.catalog.digest());
    assert_eq!(
        loaded.anchor.hwm(CellId::Claim).map(|(seq, _)| seq),
        Some(5)
    );
    assert_eq!(loaded.atlas.sites(&fixture.vintage).unwrap().len(), 2);
    assert_eq!(
        loaded
            .atlas
            .known_number(
                &fixture.vintage,
                SiteId::mint(1),
                "capacity",
                instant(AT_SECONDS),
                RenderSink::StaffConsole,
            )
            .unwrap(),
        40.0
    );
    let unknown = loaded
        .atlas
        .render_attribute(
            &fixture.vintage,
            SiteId::mint(2),
            "capacity",
            instant(AT_SECONDS),
            RenderSink::StaffConsole,
        )
        .unwrap();
    assert_eq!(unknown.state, KnowledgeState::Unknown);
    assert_eq!(unknown.value, AttributeValue::State(KnowledgeState::Unknown));
    let gaps = loaded
        .atlas
        .gaps(&fixture.vintage, instant(AT_SECONDS), &BTreeSet::new())
        .unwrap();
    let capacity = gaps
        .iter()
        .find(|cell| cell.attribute == "capacity")
        .unwrap();
    assert_eq!(capacity.jurisdiction.as_deref(), Some("US-TX"));
    assert_eq!(capacity.counts.known, 1);
    assert_eq!(capacity.counts.unknown, 1);
    assert_eq!(capacity.by_access.get(&AccessState::PublicOnRequest), Some(&1));
    let second = fixture.read().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(loaded.anchor, second.anchor);
    assert_eq!(snapshot(&fixture.root), before);
}

#[test]
fn manifest_content_and_catalog_tampering_fail_closed_without_writes() {
    let fixture = Fixture::new();
    let mut bytes = fixture.core.manifest_bytes();
    bytes.push(b' ');
    fs::write(fixture.manifest_path(), bytes).unwrap();
    let before = snapshot(&fixture.root);
    assert_eq!(fixture.read().err().unwrap().code(), 235);
    assert_eq!(snapshot(&fixture.root), before);

    let fixture = Fixture::new();
    let mut bytes = fixture.core.content().to_vec();
    bytes.push(b' ');
    fs::write(fixture.content_path(), bytes).unwrap();
    let before = snapshot(&fixture.root);
    assert_eq!(fixture.read().err().unwrap().code(), 235);
    assert_eq!(snapshot(&fixture.root), before);

    let fixture = Fixture::new();
    let mut source = fixture.source.clone();
    source.access = AccessState::OperatorControlled;
    let forged_catalog = AssetbaseCatalog::new(vec![source]).unwrap();
    let error = fixture
        .read_at(
            &fixture.artifact_root(),
            fixture.core.digest(),
            fixture.producer,
            &forged_catalog,
            &CELLS,
        )
        .err()
        .unwrap();
    assert_eq!(error.code(), 235);
}

/// Logging at the read's decision point: one `atlas_load` event per load, carrying the manifest
/// pin and what it opened, or the refusal.
#[test]
fn every_load_ends_in_one_atlas_load_event() {
    let traced = |fixture: &Fixture| {
        let mut store = FilesystemStore::open_read_only(
            &fixture.root.join("ledger"),
            fixture.identity.clone(),
            keys(),
        )
        .unwrap();
        let mut sink = VecTraceSink::new();
        let result = load_atlas(
            &mut store,
            &CELLS,
            AtlasReadRequest {
                artifact_root: &fixture.artifact_root(),
                vintage: fixture.vintage.clone(),
                manifest: fixture.core.digest(),
                producer: fixture.producer,
                catalog: &fixture.catalog,
            },
            &mut sink,
        );
        let loads: Vec<_> = sink
            .events
            .into_iter()
            .filter(|event| event.event == "atlas_load")
            .collect();
        (result, loads)
    };
    let fixture = Fixture::new();
    let (loaded, events) = traced(&fixture);
    let loaded = loaded.unwrap();
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.digest, Some(fixture.core.digest()));
    assert_eq!(event.body, Some(loaded.content));
    assert_eq!((event.refusal_code, event.exit_code), (None, None));
    assert!(event.seq.is_some());
    assert_eq!(event.seq, loaded.anchor.hwm(CellId::Claim).map(|(seq, _)| seq));
    assert!(event.detail.contains(&format!("sites={}", fixture.core.sites().len())));
    assert!(event.detail.contains(&loaded.catalog.to_hex()));
    assert!(event.to_jsonl().starts_with("{\"event\":\"atlas_load\""));

    let fixture = Fixture::new();
    let mut bytes = fixture.core.content().to_vec();
    bytes.push(b' ');
    fs::write(fixture.content_path(), bytes).unwrap();
    let (refused, events) = traced(&fixture);
    assert_eq!(refused.err().unwrap().code(), 235);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].digest, Some(fixture.core.digest()));
    assert_eq!((events[0].refusal_code, events[0].exit_code), (Some(235), Some(8)));
    assert_eq!((events[0].body, events[0].seq), (None, None));
}

#[test]
fn wrong_or_absent_producer_and_missing_manifests_are_not_admitted() {
    let fixture = Fixture::new();
    for producer in [
        Digest32::blake3(b"different-closure"),
        Digest32::from_bytes([0; 32]),
    ] {
        let error = fixture
            .read_at(
                &fixture.artifact_root(),
                fixture.core.digest(),
                producer,
                &fixture.catalog,
                &CELLS,
            )
            .err()
            .unwrap();
        assert_eq!(error.code(), 514);
        assert_eq!(error.exit_code(), 8);
    }
    let missing_manifest = fixture
        .read_at(
            &fixture.artifact_root(),
            Digest32::blake3(b"missing"),
            fixture.producer,
            &fixture.catalog,
            &CELLS,
        )
        .err()
        .unwrap();
    assert_eq!(missing_manifest.code(), 235);
    for (cells, code) in [([CellId::Site], 235), ([CellId::Claim], 232)] {
        let missing_cell = fixture
            .read_at(
                &fixture.artifact_root(),
                fixture.core.digest(),
                fixture.producer,
                &fixture.catalog,
                &cells,
            )
            .err()
            .unwrap();
        assert_eq!(missing_cell.code(), code);
    }
}

#[test]
fn corrupt_claim_bodies_and_ledger_prefixes_preserve_disk_evidence() {
    let fixture = Fixture::new();
    let claim = fixture.core.sites()[0].attrs["capacity"].claim;
    let suffix = format!("{}.obj", claim.as_digest().to_hex());
    let files = snapshot(&fixture.root);
    let (path, body) = files
        .iter()
        .find(|(path, _)| path.file_name().is_some_and(|name| name == suffix.as_str()))
        .unwrap();
    let mut corrupt_body = body.clone();
    *corrupt_body.last_mut().unwrap() ^= 1;
    fs::write(path, corrupt_body).unwrap();
    let before = snapshot(&fixture.root);
    assert_eq!(fixture.read().err().unwrap().code(), 235);
    assert_eq!(snapshot(&fixture.root), before);

    let fixture = Fixture::new();
    let files = snapshot(&fixture.root);
    let (path, bytes) = files
        .iter()
        .find(|(path, bytes)| path.extension().is_some_and(|ext| ext == "fdlg") && !bytes.is_empty())
        .unwrap();
    let mut corrupt_segment = bytes.clone();
    *corrupt_segment.last_mut().unwrap() ^= 1;
    fs::write(path, corrupt_segment).unwrap();
    let before = snapshot(&fixture.root);
    assert_eq!(fixture.read().err().unwrap().code(), 235);
    assert_eq!(snapshot(&fixture.root), before);
}

#[test]
fn uncommitted_cross_world_and_unverified_public_claims_refuse() {
    let fixture = Fixture::with_inputs(false, world("atlas-read"), false);
    assert_eq!(fixture.read().err().unwrap().code(), 235);
    let fixture = Fixture::with_inputs(true, world("another-world"), false);
    assert_eq!(fixture.read().err().unwrap().code(), 308);
    let fixture = Fixture::with_inputs(true, world("atlas-read"), true);
    let error = fixture.read().err().unwrap();
    assert_eq!(error.code(), 232);
    assert_eq!(error.exit_code(), 6);
}

#[test]
fn writable_store_and_lexical_escape_cannot_enter_the_read_path() {
    let fixture = Fixture::new();
    let mut store = FilesystemStore::open_read_write(
        &fixture.root.join("ledger"),
        fixture.identity.clone(),
        keys(),
    )
    .unwrap();
    let before = snapshot(&fixture.root);
    let error = load_atlas(
        &mut store,
        &CELLS,
        AtlasReadRequest {
            artifact_root: &fixture.artifact_root(),
            vintage: fixture.vintage.clone(),
            manifest: fixture.core.digest(),
            producer: fixture.producer,
            catalog: &fixture.catalog,
        },
        &mut NoopTraceSink,
    )
    .err()
    .unwrap();
    assert_eq!(error.code(), 346);
    assert_eq!(error.exit_code(), 2);
    assert_eq!(snapshot(&fixture.root), before);
    drop(store);
    for path in [PathBuf::from("relative"), fixture.artifact_root().join("../artifacts")] {
        let error = fixture
            .read_at(&path, fixture.core.digest(), fixture.producer, &fixture.catalog, &CELLS)
            .err()
            .unwrap();
        assert_eq!(error.code(), 346);
    }
}

#[test]
fn oversized_and_path_bearing_manifests_refuse_before_payload_lookup() {
    let fixture = Fixture::new();
    fs::write(
        fixture.manifest_path(),
        vec![b' '; MAX_ATLAS_MANIFEST_BYTES + 1],
    )
    .unwrap();
    assert_eq!(fixture.read().err().unwrap().code(), 251);

    let fixture = Fixture::new();
    let bytes = b"{\"content_blake3\":\"../../outside\"}\n";
    let digest = Digest32::blake3(bytes);
    let path = fixture
        .artifact_root()
        .join("core/manifests")
        .join(format!("{}.json", digest.to_hex()));
    fs::write(path, bytes).unwrap();
    let error = fixture
        .read_at(&fixture.artifact_root(), digest, fixture.producer, &fixture.catalog, &CELLS)
        .err()
        .unwrap();
    assert_eq!(error.code(), 251);
}

#[cfg(unix)]
#[test]
fn symlinked_roots_directories_and_manifests_are_refused() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let linked_root = fixture.root.join("linked-root");
    symlink(fixture.artifact_root(), &linked_root).unwrap();

    let linked_component = fixture.root.join("linked-component");
    fs::create_dir_all(&linked_component).unwrap();
    symlink(
        fixture.artifact_root().join("core"),
        linked_component.join("core"),
    )
    .unwrap();

    let linked_file = fixture.root.join("linked-file");
    fs::create_dir_all(linked_file.join("core/manifests")).unwrap();
    symlink(
        fixture.manifest_path(),
        linked_file
            .join("core/manifests")
            .join(format!("{}.json", fixture.core.digest().to_hex())),
    )
    .unwrap();
    for root in [linked_root, linked_component, linked_file] {
        let error = fixture
            .read_at(&root, fixture.core.digest(), fixture.producer, &fixture.catalog, &CELLS)
            .err()
            .unwrap();
        assert_eq!(error.code(), 235);
    }
}

/// No ledger is opened here: both layers and their nodes are read by the operator's pins alone.
#[test]
fn both_layers_and_their_lineage_nodes_open_by_their_pins() {
    let fixture = Fixture::new();
    let root = fixture.artifact_root();
    let mut source = fixture.source.clone();
    source.source = SourceId::mint("synthetic-geometry").unwrap();
    source.lineage.odbl = OdblClass::DerivativeDatabase;
    // A source's rights name the root of its own lineage (235 otherwise).
    source.rights = SourceRights::odbl_t1_sa(
        source.lineage.digest(),
        Digest32::blake3(b"terms"),
        Digest32::blake3(b"attribution"),
    );
    let geometry = OdblGeom {
        source: source.source.clone(),
        source_vintage: source.vintage.clone(),
        feature: OsmFeatureKind::Way,
        osm_id: 42,
        latitude_e7: 300_000_000,
        longitude_e7: -970_000_000,
    };
    let catalog = AssetbaseCatalog::new(vec![source]).unwrap();
    let rows = vec![(fixture.core.sites()[0].id, geometry)];
    let layer = AssetbaseOdbl::build(&fixture.core, rows, &catalog, fixture.producer).unwrap();
    let file = |path: String, bytes: &[u8]| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    };
    file(
        format!("odbl/manifests/{}.json", layer.digest()),
        &layer.manifest_bytes(),
    );
    let content = format!("odbl/jsonl/{}.jsonl", Digest32::blake3(layer.content()));
    file(content.clone(), layer.content());

    let core = open_core(
        &root,
        fixture.core.digest(),
        fixture.producer,
        &fixture.catalog,
    )
    .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(core, fixture.core);
    let open = |producer| open_odbl(&root, layer.digest(), producer, &catalog, &core);
    assert_eq!(open(fixture.producer).ok().as_ref(), Some(&layer));
    let stranger = Digest32::blake3(b"another closure");
    assert_eq!(open(stranger).err().unwrap().code(), 514);

    for (lane, provenance) in [("core", core.provenance()), ("odbl", layer.provenance())] {
        let read = |of: &ArtifactProvenance| recorded_lineage(&root, of);
        let node = provenance.lineage();
        let path = format!("{lane}/lineage/{}.bin", node.digest());
        assert!(matches!(read(provenance), Ok(None)), "nothing is on file yet");
        file(path.clone(), &node.to_canonical_bytes());
        assert_eq!(read(provenance).ok().flatten().as_ref(), Some(node));
        file(path, b"another node");
        assert_eq!(read(provenance).err().unwrap().code(), 235);
    }
    file(content, b"{}\n");
    assert_eq!(open(fixture.producer).err().unwrap().code(), 235);
}

#[test]
fn a_vintage_in_parts_loads_every_part_or_nothing() {
    let mut fixture = Fixture::new();
    let single = fixture.read().unwrap_or_else(|error| panic!("{error}"));
    let sites = fixture.core.sites().to_vec();
    let part = |site: &CoreSiteRecord, producer| {
        AssetbaseCore::build(vec![site.clone()], &fixture.catalog, producer).unwrap()
    };
    let parts = [&sites[0], &sites[1]].map(|site| part(site, fixture.producer));
    let stranger = part(&sites[1], Digest32::blake3(b"another closure"));
    let list = AssetbaseCore::join(parts.to_vec(), &fixture.catalog).unwrap();
    for core in [&parts[0], &parts[1], &stranger, &list] {
        fixture.core = core.clone();
        fixture.publish();
    }

    let before = snapshot(&fixture.root);
    let loaded = fixture.read().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(loaded.manifest, list.digest());
    assert_eq!(loaded.content, Digest32::blake3(list.content()));
    assert_eq!(loaded.anchor, single.anchor);
    assert_eq!(loaded.atlas.sites(&fixture.vintage).unwrap(), sites);
    let gaps = |loaded: &LoadedAtlas| {
        loaded
            .atlas
            .gaps(&fixture.vintage, instant(AT_SECONDS), &BTreeSet::new())
            .unwrap()
    };
    assert_eq!(gaps(&loaded), gaps(&single));
    let error = fixture
        .read_at(
            &fixture.artifact_root(),
            list.digest(),
            Digest32::blake3(b"another closure"),
            &fixture.catalog,
            &CELLS,
        )
        .err()
        .unwrap();
    assert_eq!(error.code(), 514, "the list is held to the admitted closure");
    assert_eq!(snapshot(&fixture.root), before);

    // Either file of the second part gone, then another's in its place.
    fixture.core = parts[1].clone();
    let (manifest, content) = (fixture.manifest_path(), fixture.content_path());
    fixture.core = list.clone();
    for (path, other) in [
        (manifest, stranger.manifest_bytes()),
        (content, parts[0].content().to_vec()),
    ] {
        let own = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(fixture.read().err().unwrap().code(), 235);
        fs::write(&path, other).unwrap();
        assert_eq!(fixture.read().err().unwrap().code(), 235);
        fs::write(&path, own).unwrap();
        assert!(fixture.read().is_ok());
    }

    // A list that names another build's part, and is sealed as if it were sound.
    let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).unwrap();
    let hex = |text: &str| Digest32::blake3(text.as_bytes()).to_hex();
    let sound = text(list.content());
    let mixed = sound.replace(&parts[1].digest().to_hex(), &stranger.digest().to_hex());
    let sealed = text(&list.manifest_bytes()).replace(&hex(&sound), &hex(&mixed));
    assert!(mixed != sound && sealed.contains(&hex(&mixed)));
    let folder = fixture.artifact_root().join("core");
    fs::write(folder.join(format!("csv/{}.csv", hex(&mixed))), &mixed).unwrap();
    let name = format!("manifests/{}.json", hex(&sealed));
    fs::write(folder.join(name), &sealed).unwrap();
    let error = fixture
        .read_at(
            &fixture.artifact_root(),
            Digest32::blake3(sealed.as_bytes()),
            fixture.producer,
            &fixture.catalog,
            &CELLS,
        )
        .err()
        .unwrap();
    assert_eq!(error.code(), 514, "two builds in one vintage");
}
