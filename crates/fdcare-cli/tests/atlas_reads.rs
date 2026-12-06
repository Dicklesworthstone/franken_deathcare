//! Atlas gaps through the real binary, immutable crossing and authenticated claim ledger.
//! All source bytes and site claims are labelled synthetic fixtures; no live capture is claimed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::lift::epistemic::KuKind;
use fdcare_claim::{
    Additivity, AoaStatus, Bound, Claim, ClaimConfidentiality, CodeClass, EpistemicStatus,
    ExtBy, IntervalKind, LeafClaimInput, LeafEvidenceSource, MeasurandFamily, Producer,
    ProvenanceNode, QtySpec, Representation, SensitivityTier, Support, SupportUnit,
    TemporalSupport, Validity,
};
use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{
    Digest32, MeasurandId, RegisterRef, Sha256, SiteId, SourceId, SubjectId, TenantId,
    VintageRef, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::registry::parse_toml;
use fdcare_core::rights::assetbase::{
    AssetbaseCatalog, AssetbaseCore, AttributeRef, CatalogSource, CoreSiteRecord, SiteKindTag,
};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{AccessState, FreshnessState, InputRole, LicenceLane, LineageNode, OdblClass, SourceRights};
use fdcare_core::time::{CivilDate, DcInstant, Interval, RecordRef, TemporalStamp};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::claims::commit_claim;
use fdcare_ledger::ledger::{AppendRequest, CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordKind, RecordTime};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const SECONDS: i64 = 1_700_000_000;
const WORLD: &str = "sim:W-atlas";
const TENANT: &str = "atlas-operator";
static NEXT: AtomicU64 = AtomicU64::new(1);

fn instant(seconds: i64) -> DcInstant { DcInstant::from_secs(seconds).unwrap() }

fn scratch() -> PathBuf {
    loop {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/atlas-cli")
            .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        if !root.exists() {
            fs::create_dir_all(&root).unwrap();
            return root.canonicalize().unwrap();
        }
    }
}

fn source() -> (SourceManifest, CatalogSource) {
    let bytes = b"synthetic public atlas source; test only";
    let terms = b"synthetic terms; test only";
    let content = Digest32::blake3(bytes);
    let manifest = SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: "2.04".to_owned(),
        tape_lane: "synthetic-atlas".to_owned(),
        domain: "synthetic".to_owned(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: CivilDate::new(2023, 11, 14).unwrap(),
        fetched: instant(SECONDS),
        data_vintage: "synthetic-atlas-v1".to_owned(),
        pop_vintage: None,
        cas_blake3: content,
        content_sha256: Sha256::digest(bytes),
        terms_sha256: Sha256::digest(terms),
        rights: SourceRights::public_core(content, Digest32::blake3(terms)),
        edition: None,
        access: AccessState::PublicOnRequest,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::Fixture { fixture_id: "atlas-cli-source".to_owned(), byte_len: bytes.len() as u64 },
    };
    let pin = manifest.canonical_digest();
    let mut inputs = vec![
        (manifest.rights.lineage, InputRole::ValueSource),
        (manifest.cas_blake3, InputRole::ValueSource),
        (pin, InputRole::Selection),
    ];
    inputs.sort();
    inputs.dedup();
    let source = CatalogSource {
        source: SourceId::mint(&manifest.source_id).unwrap(),
        vintage: VintageRef::mint(&manifest.data_vintage).unwrap(),
        manifest: pin,
        access: manifest.access.clone(),
        rights: manifest.rights.clone(),
        lineage: LineageNode {
            inputs,
            transform: Digest32::blake3(b"fdcare:atlas:verified-source-snapshot:v1\0"),
            odbl: OdblClass::NotDerived,
        },
    };
    (manifest, source)
}

fn leaf(site: SiteId, attribute: &str, source: &CatalogSource, world: &WorldRef) -> LeafClaimInput {
    let at = instant(SECONDS);
    let mut bytes = Vec::new();
    site.encode_canonical(&mut bytes);
    LeafClaimInput {
        world: world.clone(),
        subject: SubjectId::Manifest(Digest32::blake3(&bytes)),
        measurand: MeasurandId::mint(attribute).unwrap(),
        family: MeasurandFamily::World,
        qty: QtySpec::new("capacity", "count", "synthetic-register", source.vintage.as_str()),
        support: Support::new(SupportUnit::Site(site), TemporalSupport::Instant, None),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval { lo: Bound::Finite(40.0), hi: Bound::Finite(40.0), kind: IntervalKind::Enclosure },
        epistemic: EpistemicStatus::KnownKnown,
        source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
        absence: None,
        uu: None,
        validity: Validity::new(at, instant(SECONDS + 86400), AoaStatus::Inside, "synthetic-atlas"),
        provenance: ProvenanceNode::leaf("synthetic.atlas.register", vec![], vec![]),
        confidentiality: ClaimConfidentiality::new(source.rights.clone(), BTreeSet::new(), SensitivityTier::Public, BTreeSet::new()),
        producer: Producer::Register(RegisterRef::mint("CELL-SITE").unwrap()),
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(at, at).unwrap(), collected: Some(at), available: at,
            recorded: RecordRef::new("CELL-SITE", 0, at, None).unwrap(),
            vintage: Some(source.vintage.clone()),
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
    }
}

struct Fixture { root: PathBuf, core: AssetbaseCore, vintage: VintageRef }

impl Fixture {
    fn new() -> Self {
        let root = scratch();
        let selector = WorldSelector::parse(WORLD).unwrap();
        let (manifest, source) = source();
        fs::write(root.join("sources.jsonl"), format!("{}\n", manifest.to_canonical_json())).unwrap();
        let catalog = AssetbaseCatalog::new(vec![source.clone()]).unwrap();
        let airlocks = parse_toml(include_str!("../../../registries/airlocks.toml")).unwrap();
        let producer = airlocks.get("airlock").unwrap().as_array().unwrap().iter()
            .find(|row| row.get("id").and_then(|v| v.as_str()) == Some("airlock-fdcare-ingest"))
            .and_then(|row| row.get("producer")).and_then(|v| v.as_str()).unwrap();
        let producer = Digest32::from_hex(producer).unwrap();
        let keys = BTreeMap::from([
            (CellId::Site, CellMacKey::from_bytes([0x61; 32])),
            (CellId::Claim, CellMacKey::from_bytes([0x62; 32])),
        ]);
        fs::write(root.join("keys.toml"), format!("site = \"{}\"\nclaim = \"{}\"\n", "61".repeat(32), "62".repeat(32))).unwrap();
        let mut store = FilesystemStore::create(&root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), keys).unwrap();
        let at = RecordTime::new(instant(SECONDS).as_micros(), "synthetic-clock", 0).unwrap();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Site, 1, &mut NoopTraceSink).unwrap();
        let registration = writer.append(&mut store, AppendRequest {
            world: WorldKind::Sim, kind: RecordKind::Witness,
            body_bytes: b"synthetic site-register evidence".to_vec(), deps: vec![],
            recorded: at.clone(), metadata: MetadataContract::non_personal(), expected_seq: None,
        }, &mut NoopTraceSink).unwrap();
        writer.close(&mut store).unwrap();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Claim, 1, &mut NoopTraceSink).unwrap();
        let mut sites = Vec::new();
        for index in 1..=3 {
            let site = SiteId::mint(index);
            let mut location = leaf(site, "location", &source, selector.world());
            location.repr = Representation::Category(CodeClass::new("synthetic-location", format!("site-{index}")));
            let location = Claim::derive_leaf(location).unwrap();
            let mut capacity = leaf(site, "capacity", &source, selector.world());
            if index == 2 {
                capacity.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
                capacity.repr = Representation::Interval { lo: Bound::Finite(3_000.0), hi: Bound::Finite(9_000.0), kind: IntervalKind::Manski };
            }
            let capacity = Claim::derive_leaf(capacity).unwrap();
            let mut jurisdiction = leaf(site, "jurisdiction", &source, selector.world());
            jurisdiction.repr = Representation::Category(CodeClass::new("jurisdiction", if index == 3 { "CA-ON" } else { "US-TX" }));
            let jurisdiction = Claim::derive_leaf(jurisdiction).unwrap();
            let attrs = BTreeMap::from([
                ("capacity".to_owned(), AttributeRef { claim: capacity.id(), source: source.source.clone() }),
                ("jurisdiction".to_owned(), AttributeRef { claim: jurisdiction.id(), source: source.source.clone() }),
            ]);
            let loc = location.id();
            for claim in [location, capacity, jurisdiction] {
                commit_claim(&mut store, &mut writer, &claim, vec![(CellId::Site, registration.record.seq)], at.clone(), &mut NoopTraceSink).unwrap();
            }
            sites.push(CoreSiteRecord { id: site, kind: SiteKindTag::FuneralEstablishment, loc, operator: None,
                attrs, source: source.source.clone(), source_vintage: source.vintage.clone() });
        }
        writer.close(&mut store).unwrap();
        drop(store);
        let core = AssetbaseCore::build(sites, &catalog, producer).unwrap();
        let world_catalog = WorldCatalog::new(vec![WorldDescriptor::new(selector, core.digest()).unwrap()]).unwrap();
        fs::write(root.join("worlds.toml"), world_catalog.to_toml()).unwrap();
        fs::create_dir_all(root.join("artifacts/core/manifests")).unwrap();
        fs::create_dir_all(root.join("artifacts/core/csv")).unwrap();
        fs::write(root.join("artifacts/core/manifests").join(format!("{}.json", core.digest().to_hex())), core.manifest_bytes()).unwrap();
        fs::write(root.join("artifacts/core/csv").join(format!("{}.csv", Digest32::blake3(core.content()).to_hex())), core.content()).unwrap();
        Self { root, core, vintage: source.vintage }
    }

    fn call(&self, args: &[&str], exit: i32) -> (Vec<u8>, Envelope) {
        self.call_at(args, exit, SECONDS + 1, &[])
    }

    fn call_at(&self, args: &[&str], exit: i32, seconds: i64, extra_env: &[(&str, &str)]) -> (Vec<u8>, Envelope) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().args(args).arg("--json")
            .env("FDCARE_WORLD", WORLD).env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
            .env("FDCARE_STORE_ROOT", self.root.join("ledger")).env("FDCARE_STORE_KEYS", self.root.join("keys.toml"))
            .env("FDCARE_TENANT", TENANT).env("FDCARE_ATLAS_ROOT", self.root.join("artifacts"))
            .env("FDCARE_ATLAS_MANIFEST", self.core.digest().to_hex())
            .env("FDCARE_ATLAS_VINTAGE", self.vintage.as_str()).env("FDCARE_ATLAS_SOURCES", self.root.join("sources.jsonl"))
            .env("SOURCE_DATE_EPOCH", seconds.to_string());
        for (key, value) in extra_env { command.env(key, value); }
        let out = command.output().unwrap();
        let stdout = std::str::from_utf8(&out.stdout).unwrap();
        assert_eq!(out.status.code(), Some(exit), "{args:?}: {stdout}\n{}", String::from_utf8_lossy(&out.stderr));
        assert!(out.stdout.len() <= 32769);
        let env = Envelope::decode_and_verify(stdout.trim(), &VerifyOptions { require_certificate: true, ..VerifyOptions::default() })
            .unwrap_or_else(|error| panic!("{args:?}: {error}\n{stdout}"));
        assert!(env.claims().is_empty(), "census counts are not individual attribute estimates");
        (out.stdout, env)
    }
}

fn obj<'a>(value: &'a JsonObject, key: &str) -> &'a JsonObject { value.get(key).and_then(JsonValue::as_object).unwrap() }
fn text<'a>(value: &'a JsonObject, key: &str) -> &'a str { value.get(key).and_then(JsonValue::as_str).unwrap() }
fn rows(env: &Envelope) -> &[JsonValue] { obj(env.data(), "atlas").get("rows").and_then(JsonValue::as_array).unwrap() }

fn bytes(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut result = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { pending.push(path); } else { result.insert(path.clone(), fs::read(path).unwrap()); }
        }
    }
    result
}

#[test]
fn atlas_gaps_reads_real_claims_preserves_denominators_and_never_writes() {
    let fixture = Fixture::new();
    let before = bytes(&fixture.root);
    let (raw, all) = fixture.call(&["atlas", "gaps"], 0);
    assert_eq!(rows(&all).len(), 4);
    assert_eq!(text(obj(all.data(), "atlas"), "fixture_sources"), "1");
    assert!(!String::from_utf8_lossy(&raw).contains("\"3000\""));
    assert!(!String::from_utf8_lossy(&raw).contains("\"9000\""));
    let (_, filtered) = fixture.call(&["atlas", "gaps", "--state", "US-TX", "--attr", "capacity", "--access", "PublicOnRequest"], 0);
    assert_eq!(rows(&filtered).len(), 1);
    let cell = rows(&filtered)[0].as_object().unwrap();
    assert_eq!(text(obj(cell, "counts"), "known"), "1");
    assert_eq!(text(obj(cell, "counts"), "unknown"), "1");
    assert_eq!(text(obj(cell, "unknown_fraction"), "numerator"), "1");
    assert_eq!(text(obj(cell, "unknown_fraction"), "denominator"), "2");
    assert_eq!(text(cell, "decision_linked"), "0");
    assert_eq!(fixture.call(&["atlas", "gaps", "--attr", "capacity"], 0).1.anchor().heads, all.anchor().heads);
    assert!(rows(&fixture.call(&["atlas", "gaps", "--state", "US-NY"], 0).1).is_empty());
    let (_, stale) = fixture.call_at(&["atlas", "gaps", "--state", "Unknown", "--attr", "capacity"], 0, SECONDS + 86401, &[]);
    let stale_row = rows(&stale)[0].as_object().unwrap();
    assert_eq!(text(obj(stale_row, "counts"), "stale"), "2");
    assert_eq!(text(obj(stale_row, "counts"), "unknown"), "1");
    assert_eq!(before, bytes(&fixture.root));
}

#[test]
fn atlas_pages_pin_time_filters_and_full_census_without_duplicates() {
    let fixture = Fixture::new();
    let (_, first) = fixture.call(&["atlas", "gaps", "--limit", "1"], 0);
    let census = text(obj(first.data(), "atlas"), "census_digest").to_owned();
    let mut next = first.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
    let mut seen = BTreeSet::new();
    for row in rows(&first) { assert!(seen.insert(row.to_canonical_json())); }
    while let Some(cursor) = next {
        let (_, page) = fixture.call_at(&["atlas", "gaps", "--limit", "1", "--cursor", &cursor], 0, SECONDS + 10, &[]);
        assert_eq!(text(obj(page.data(), "atlas"), "census_digest"), census);
        for row in rows(&page) { assert!(seen.insert(row.to_canonical_json())); }
        next = page.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
    }
    assert_eq!(seen.len(), 4);
    let cursor = first.page().unwrap().list.as_ref().unwrap().next_cursor.as_deref().unwrap();
    let (_, changed) = fixture.call(&["atlas", "gaps", "--cursor", cursor, "--attr", "capacity"], 2);
    assert_eq!(changed.refusal().unwrap().code.as_u16(), 346);
}

#[test]
fn atlas_refuses_missing_tampered_inputs_invalid_filters_and_real_world() {
    let fixture = Fixture::new();
    for args in [vec!["atlas", "gaps", "--access", "bulk"], vec!["atlas", "gaps", "--state", "us-tx"], vec!["atlas", "gaps", "extra"], vec!["atlas", "gaps", "--attr", "capacity", "--attr", "capacity"]] {
        let (_, refusal) = fixture.call(&args, 2);
        assert_eq!(refusal.refusal().unwrap().code.as_u16(), 346);
    }
    let (_, real) = fixture.call(&["atlas", "gaps", "--world", "real:production"], 7);
    assert_eq!(real.refusal().unwrap().code.as_u16(), 325);
    let missing = fixture.root.join("missing.sources");
    let (_, refused) = fixture.call_at(&["atlas", "gaps"], 3, SECONDS + 1, &[("FDCARE_ATLAS_SOURCES", missing.to_str().unwrap())]);
    assert_eq!(refused.refusal().unwrap().code.as_u16(), 250);
    let path = fixture.root.join("artifacts/core/csv").join(format!("{}.csv", Digest32::blake3(fixture.core.content()).to_hex()));
    let mut corrupt = fixture.core.content().to_vec();
    corrupt.push(b'X');
    fs::write(path, corrupt).unwrap();
    let (_, refused) = fixture.call(&["atlas", "gaps"], 8);
    assert_eq!(refused.refusal().unwrap().code.as_u16(), 235);
}
