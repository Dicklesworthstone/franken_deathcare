//! Node inspection and discovery through the real binary and authenticated atlas crossing.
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
use fdcare_cli::envelope::{Envelope, EnvelopeClaimRepr, JsonObject, JsonValue, VerifyOptions};
use fdcare_claim::KnowledgeState;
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
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/atlas-nodes-cli")
            .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        if !root.exists() {
            fs::create_dir_all(&root).unwrap();
            return root.canonicalize().unwrap();
        }
    }
}

fn source(capture_offset: i64) -> (SourceManifest, CatalogSource) {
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
        fetched: instant(SECONDS + capture_offset),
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
    fn new() -> Self { Self::with_options(3, 0, 0, 0) }

    fn with_options(count: u64, extra_attributes: u32, commit_offset: u64, semantic_offset: i64) -> Self {
        Self::with_capture_options(count, extra_attributes, commit_offset, semantic_offset, 0)
    }

    fn with_capture_options(count: u64, extra_attributes: u32, commit_offset: u64, semantic_offset: i64, capture_offset: i64) -> Self {
        let root = scratch();
        let selector = WorldSelector::parse(WORLD).unwrap();
        let (manifest, source) = source(capture_offset);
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
        let at = RecordTime::new(instant(SECONDS).as_micros(), "synthetic-clock", commit_offset).unwrap();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Site, 1, &mut NoopTraceSink).unwrap();
        let registration = writer.append(&mut store, AppendRequest {
            world: WorldKind::Sim, kind: RecordKind::Witness,
            body_bytes: b"synthetic site-register evidence".to_vec(), deps: vec![],
            recorded: at.clone(), metadata: MetadataContract::non_personal(), expected_seq: None,
        }, &mut NoopTraceSink).unwrap();
        writer.close(&mut store).unwrap();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Claim, 1, &mut NoopTraceSink).unwrap();
        let mut sites = Vec::new();
        for index in 1..=count {
            let site = SiteId::mint(index);
            let mut location = leaf(site, "location", &source, selector.world());
            location.repr = Representation::Category(CodeClass::new("synthetic-location", format!("site-{index}")));
            location.time.available = instant(SECONDS + semantic_offset);
            let location = Claim::derive_leaf(location).unwrap();
            let mut capacity = leaf(site, "capacity", &source, selector.world());
            if index == 2 {
                capacity.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
                capacity.repr = Representation::Interval { lo: Bound::Finite(3_000.0), hi: Bound::Finite(9_000.0), kind: IntervalKind::Manski };
            }
            if index == 3 {
                capacity.repr = Representation::Interval { lo: Bound::Finite(35.0), hi: Bound::Finite(45.0), kind: IntervalKind::Credible { level_bps: 9000 } };
            }
            capacity.time.available = instant(SECONDS + semantic_offset);
            let capacity = Claim::derive_leaf(capacity).unwrap();
            let mut jurisdiction = leaf(site, "jurisdiction", &source, selector.world());
            jurisdiction.repr = Representation::Category(CodeClass::new("jurisdiction", if index == 3 { "CA-ON" } else { "US-TX" }));
            jurisdiction.time.available = instant(SECONDS + semantic_offset);
            let jurisdiction = Claim::derive_leaf(jurisdiction).unwrap();
            let mut attrs = BTreeMap::from([
                ("capacity".to_owned(), AttributeRef { claim: capacity.id(), source: source.source.clone() }),
                ("jurisdiction".to_owned(), AttributeRef { claim: jurisdiction.id(), source: source.source.clone() }),
            ]);
            let loc = location.id();
            let mut claims = vec![location, capacity, jurisdiction];
            for number in 0..extra_attributes {
                let attribute = format!("metric-{number:03}");
                let mut input = leaf(site, &attribute, &source, selector.world());
                input.qty.basis = "synthetic-attribute-basis".repeat(24);
                let claim = Claim::derive_leaf(input).unwrap();
                attrs.insert(attribute, AttributeRef { claim: claim.id(), source: source.source.clone() });
                claims.push(claim);
            }
            for claim in claims {
                commit_claim(&mut store, &mut writer, &claim, vec![(CellId::Site, registration.record.seq)], at.clone(), &mut NoopTraceSink).unwrap();
            }
            sites.push(CoreSiteRecord { id: site, kind: if index == 2 { SiteKindTag::Crematory } else if index == 3 { SiteKindTag::Combination(BTreeSet::from([SiteKindTag::FuneralEstablishment, SiteKindTag::Crematory])) } else { SiteKindTag::FuneralEstablishment }, loc, operator: None,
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

/// The fixture's vintage once more, beside the single artifact, as a list of parts of two sites and one.
fn in_parts(fixture: &Fixture) -> AssetbaseCore {
    let catalog = AssetbaseCatalog::new(vec![source(0).1]).unwrap();
    let producer = fixture.core.contract().producer;
    let parts = fixture.core.sites().chunks(2)
        .map(|sites| AssetbaseCore::build(sites.to_vec(), &catalog, producer).unwrap()).collect();
    let list = AssetbaseCore::join(parts, &catalog).unwrap();
    for part in list.parts() { publish(&fixture.root, &part.manifest_bytes(), part.content()); }
    publish(&fixture.root, &list.manifest_bytes(), list.content());
    list
}

fn publish(root: &Path, manifest: &[u8], content: &[u8]) {
    let name = |bytes: &[u8]| Digest32::blake3(bytes).to_hex();
    fs::write(root.join("artifacts/core/manifests").join(format!("{}.json", name(manifest))), manifest).unwrap();
    fs::write(root.join("artifacts/core/csv").join(format!("{}.csv", name(content))), content).unwrap();
}

#[test]
fn a_vintage_in_parts_answers_like_one_artifact_or_not_at_all() {
    let fixture = Fixture::new();
    let list = in_parts(&fixture);
    let pin = list.digest().to_hex();
    let env = [("FDCARE_ATLAS_MANIFEST", pin.as_str())];
    let whole = |args: &[&str], exit| fixture.call(args, exit).1;
    let parted = |args: &[&str], exit| fixture.call_at(args, exit, SECONDS + 1, &env).1;
    for args in [
        vec!["atlas", "search"],
        vec!["atlas", "search", "--state", "US-TX"],
        vec!["atlas", "search", "--kind", "Combination"],
        vec!["atlas", "node", "show", "S-2"],
        vec!["atlas", "node", "show", "S-3", "--attr", "capacity"],
        vec!["atlas", "gaps"],
    ] {
        let (one, many) = (whole(&args, 0), parted(&args, 0));
        assert!(!rows(&one).is_empty(), "{args:?}");
        assert_eq!(rows(&one), rows(&many), "{args:?}");
        let digest = |env: &Envelope| text(obj(env.data(), "atlas"), "core_manifest_digest").to_owned();
        assert_eq!((digest(&one), digest(&many)), (fixture.core.digest().to_hex(), pin.clone()));
    }
    let (raw, _) = fixture.call_at(&["atlas", "node", "show", "S-2"], 0, SECONDS + 1, &env);
    let raw = String::from_utf8(raw).unwrap();
    assert!(raw.contains("\"unknown\"") && !raw.contains("3000") && !raw.contains("9000"));

    // Page by page over the seam between the parts, then refusals.
    let pages = |call: &dyn Fn(&[&str], i32) -> Envelope| {
        let mut seen = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut args = vec!["atlas", "search", "--limit", "1"];
            if let Some(cursor) = &cursor { args.extend(["--cursor", cursor]); }
            let page = call(&args, 0);
            seen.extend(rows(&page).iter().map(JsonValue::to_canonical_json));
            cursor = page.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
            if cursor.is_none() { return seen; }
        }
    };
    assert_eq!(pages(&whole).len(), 3);
    assert_eq!(pages(&whole), pages(&parted));
    let first = whole(&["atlas", "search", "--limit", "1"], 0);
    let cursor = first.page().unwrap().list.as_ref().unwrap().next_cursor.clone().unwrap();
    let code = |env: Envelope| env.refusal().unwrap().code.as_u16();
    assert_eq!(code(parted(&["atlas", "search", "--cursor", &cursor], 2)), 346);
    for (args, exit, refusal) in [
        (vec!["atlas", "node", "show", "S-999"], 3, 248),
        (vec!["atlas", "node", "show", "S-3", "--attr", "inventory"], 3, 700),
    ] {
        assert_eq!(code(whole(&args, exit)), refusal);
        assert_eq!(code(parted(&args, exit)), refusal);
    }

    // The second part holds S-3 alone. Without it, or with it changed, S-1 is not shown either.
    let second = &list.parts()[1];
    let manifest = fixture.root.join("artifacts/core/manifests").join(format!("{}.json", second.digest().to_hex()));
    let content = fixture.root.join("artifacts/core/csv").join(format!("{}.csv", Digest32::blake3(second.content()).to_hex()));
    for path in [content, manifest] {
        let kept = fs::read(&path).unwrap();
        let mut changed = kept.clone();
        changed[20] ^= 1;
        fs::write(&path, changed).unwrap();
        for args in [vec!["atlas", "node", "show", "S-1"], vec!["atlas", "search"], vec!["atlas", "gaps"]] {
            assert_eq!(code(parted(&args, 8)), 235, "{args:?}");
        }
        fs::remove_file(&path).unwrap();
        assert_eq!(code(parted(&["atlas", "node", "show", "S-1"], 8)), 235);
        assert!(!rows(&whole(&["atlas", "node", "show", "S-1"], 0)).is_empty());
        fs::write(&path, kept).unwrap();
    }
    assert!(!rows(&parted(&["atlas", "node", "show", "S-1"], 0)).is_empty());
}

#[test]
fn node_reads_real_claims_keeps_unknowns_and_estimates_and_never_writes() {
    let fixture = Fixture::new();
    let before = bytes(&fixture.root);
    let (raw, known) = fixture.call(&["atlas", "node", "show", "S-1"], 0);
    assert_eq!(rows(&known).len(), 2);
    assert_eq!(known.claims().len(), 2);
    let capacity = rows(&known).iter().find(|row| text(row.as_object().unwrap(), "attribute") == "capacity").unwrap().as_object().unwrap();
    let claim = known.claims().iter().find(|claim| claim.id == text(capacity, "claim_ref")).unwrap();
    assert_eq!(claim.state, KnowledgeState::Known);
    assert!(matches!(claim.repr, EnvelopeClaimRepr::Interval { lo: Some(40.0), hi: Some(40.0), .. }));
    assert_eq!(text(capacity, "access"), "PublicOnRequest");
    assert!(claim.provenance.synthetic);
    assert!(!claim.provenance.evidence_refs.is_empty());
    assert!(claim.support.contains("Site"));
    assert_eq!(text(obj(known.data(), "atlas"), "fixture_sources"), "1");
    assert_eq!(raw, fixture.call(&["atlas", "node", "show", "S-1"], 0).0);

    let (raw, unknown) = fixture.call(&["atlas", "node", "show", "S-2", "--attr", "capacity"], 0);
    assert_eq!(unknown.claims().len(), 1);
    assert_eq!(unknown.claims()[0].state, KnowledgeState::Unknown);
    assert!(matches!(unknown.claims()[0].repr, EnvelopeClaimRepr::StateOnly { .. }));
    let text = String::from_utf8_lossy(&raw);
    assert!(!text.contains("\"lo\":3000") && !text.contains("\"hi\":9000"), "unknown bounds leaked");
    let (_, estimated) = fixture.call(&["atlas", "node", "show", "S-3", "--attr", "capacity"], 0);
    assert_eq!(estimated.claims()[0].state, KnowledgeState::Estimated);
    assert!(matches!(estimated.claims()[0].repr, EnvelopeClaimRepr::Interval { lo: Some(35.0), hi: Some(45.0), .. }));

    let (_, stale) = fixture.call_at(&["atlas", "node", "show", "S-1"], 4, SECONDS + 86401, &[]);
    assert!(stale.claims().iter().all(|claim| claim.state == KnowledgeState::Stale));
    assert!(stale.claims().iter().all(|claim| matches!(claim.repr, EnvelopeClaimRepr::StateOnly { .. })));
    assert_eq!(before, bytes(&fixture.root));
}

#[test]
fn search_filters_exact_types_and_evidenced_jurisdictions_without_distance_inference() {
    let fixture = Fixture::new();
    let (_, all) = fixture.call(&["atlas", "search"], 0);
    let ids: Vec<_> = rows(&all).iter().map(|row| text(obj(row.as_object().unwrap(), "node"), "site_id")).collect();
    assert_eq!(ids, ["S-1", "S-2", "S-3"]);
    let (_, result) = fixture.call(&["atlas", "search", "--kind", "Crematory", "--state", "US-TX"], 0);
    assert_eq!(rows(&result).len(), 1);
    assert_eq!(text(obj(rows(&result)[0].as_object().unwrap(), "node"), "site_id"), "S-2");
    let (_, result) = fixture.call(&["atlas", "search", "--kind", "Combination"], 0);
    let node = obj(rows(&result)[0].as_object().unwrap(), "node");
    assert_eq!(text(node, "site_id"), "S-3");
    assert_eq!(node.get("kind_components").and_then(JsonValue::as_array).unwrap().len(), 2);
    assert!(rows(&fixture.call(&["atlas", "search", "--state", "US-NY"], 0).1).is_empty());
    let (_, stale) = fixture.call_at(&["atlas", "search", "--state", "Unknown"], 4, SECONDS + 86401, &[]);
    assert_eq!(rows(&stale).len(), 3);
    assert!(rows(&stale).iter().all(|row| row.as_object().unwrap().get("jurisdiction") == Some(&JsonValue::Null)));
    assert!(text(obj(all.data(), "atlas"), "ordering").contains("no proximity ranking"));
}

#[test]
fn node_and_search_pages_keep_complete_claims_and_original_time() {
    let fixture = Fixture::new();
    for args in [vec!["atlas", "node", "show", "S-1"], vec!["atlas", "search"]] {
        let mut first_args = args.clone();
        first_args.extend(["--limit", "1"]);
        let (_, first) = fixture.call(&first_args, 0);
        let mut next = first.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        let original_time = text(obj(first.data(), "atlas"), "observed_at").to_owned();
        let original_query = text(obj(first.data(), "atlas"), "query_digest").to_owned();
        let mut seen = BTreeSet::new();
        for row in rows(&first) { assert!(seen.insert(row.to_canonical_json())); }
        while let Some(cursor) = next {
            let mut argv = args.clone();
            argv.extend(["--limit", "1", "--cursor", &cursor]);
            let (_, page) = fixture.call_at(&argv, 0, SECONDS + 86401, &[]);
            assert_eq!(text(obj(page.data(), "atlas"), "observed_at"), original_time);
            assert_eq!(text(obj(page.data(), "atlas"), "query_digest"), original_query);
            for row in rows(&page) { assert!(seen.insert(row.to_canonical_json())); }
            next = page.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        }
        assert_eq!(seen.len().to_string(), text(obj(first.data(), "atlas"), "matching_rows"));
    }
}

#[test]
fn continuations_refuse_changed_filters_site_world_snapshot_and_time() {
    let fixture = Fixture::new();
    let (_, first) = fixture.call(&["atlas", "search", "--limit", "1"], 0);
    let cursor = first.page().unwrap().list.as_ref().unwrap().next_cursor.as_deref().unwrap();
    for args in [
        vec!["atlas", "search", "--cursor", cursor, "--state", "US-TX"],
        vec!["atlas", "search", "--cursor", cursor, "--kind", "Crematory"],
        vec!["atlas", "node", "show", "S-1", "--cursor", cursor],
    ] {
        assert_eq!(fixture.call(&args, 2).1.refusal().unwrap().code.as_u16(), 346);
    }
    let mut fields: Vec<_> = cursor.split(':').map(str::to_owned).collect();
    fields[2] = (SECONDS + 2).to_string();
    let edited = fields.join(":");
    assert_eq!(fixture.call_at(&["atlas", "search", "--cursor", &edited], 2, SECONDS + 3, &[]).1.refusal().unwrap().code.as_u16(), 346);
    assert_eq!(fixture.call_at(&["atlas", "search", "--cursor", cursor], 2, SECONDS, &[]).1.refusal().unwrap().code.as_u16(), 346);
    let changed_world = WorldCatalog::new(vec![WorldDescriptor::new(
        WorldSelector::parse(WORLD).unwrap(), Digest32::blake3(b"changed-world-data"),
    ).unwrap()]).unwrap();
    fs::write(fixture.root.join("worlds.toml"), changed_world.to_toml()).unwrap();
    assert_eq!(fixture.call(&["atlas", "search", "--cursor", cursor], 2).1.refusal().unwrap().code.as_u16(), 346);

    let fixture = Fixture::new();
    let (_, first) = fixture.call(&["atlas", "node", "show", "S-1", "--limit", "1"], 0);
    let cursor = first.page().unwrap().list.as_ref().unwrap().next_cursor.as_deref().unwrap();
    assert_eq!(fixture.call(&["atlas", "node", "show", "S-2", "--cursor", cursor], 2).1.refusal().unwrap().code.as_u16(), 346);
    assert_eq!(fixture.call(&["atlas", "node", "show", "S-1", "--attr", "capacity", "--cursor", cursor], 2).1.refusal().unwrap().code.as_u16(), 346);
}

#[test]
fn dense_node_and_search_pages_obey_real_envelope_budget_without_losing_rows() {
    for (count, extra, args, expected) in [
        (1, 60, vec!["atlas", "node", "show", "S-1"], 62),
        (80, 0, vec!["atlas", "search"], 80),
    ] {
        let fixture = Fixture::with_options(count, extra, 0, 0);
        let mut argv = args.clone();
        argv.extend(["--limit", "1000"]);
        let (_, first) = fixture.call(&argv, 0);
        assert!(first.page().unwrap().list.as_ref().unwrap().truncated);
        assert!(rows(&first).len() < expected);
        let mut seen = BTreeSet::new();
        let mut page = first;
        loop {
            for row in rows(&page) {
                assert!(seen.insert(row.to_canonical_json()));
                let row = row.as_object().unwrap();
                let claim_ref = row.get("claim_ref").or_else(|| row.get("jurisdiction_claim_ref")).and_then(JsonValue::as_str).unwrap();
                assert!(page.claims().iter().any(|claim| claim.id == claim_ref), "row lost its claim");
            }
            let next = page.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
            let Some(cursor) = next else { break; };
            let mut argv = args.clone();
            argv.extend(["--limit", "1000", "--cursor", &cursor]);
            page = fixture.call(&argv, 0).1;
        }
        assert_eq!(seen.len(), expected);
    }
}

#[test]
fn reads_refuse_future_semantic_and_committed_evidence_at_microsecond_boundaries() {
    let semantic = Fixture::with_options(3, 0, 0, 2);
    let before = bytes(&semantic.root);
    assert_eq!(semantic.call(&["atlas", "search"], 3).1.refusal().unwrap().code.as_u16(), 108);
    semantic.call_at(&["atlas", "node", "show", "S-1"], 0, SECONDS + 2, &[]);
    assert_eq!(before, bytes(&semantic.root));

    let committed = Fixture::with_options(3, 0, 1_000_001, 0);
    assert_eq!(committed.call(&["atlas", "search"], 3).1.refusal().unwrap().code.as_u16(), 108);
    committed.call_at(&["atlas", "search"], 0, SECONDS + 2, &[]);
    let boundary = Fixture::with_options(3, 0, 1_000_000, 0);
    boundary.call(&["atlas", "search"], 0);
}

#[test]
fn reads_refuse_authenticated_source_captures_after_the_observation_time() {
    let fixture = Fixture::with_capture_options(3, 0, 0, 0, 2);
    let before = bytes(&fixture.root);
    for args in [vec!["atlas", "search"], vec!["atlas", "node", "show", "S-1"]] {
        let refusal = fixture.call(&args, 3).1;
        assert_eq!(refusal.refusal().unwrap().code.as_u16(), 108);
        fixture.call_at(&args, 0, SECONDS + 2, &[]);
    }
    assert_eq!(before, bytes(&fixture.root));
}

#[test]
fn reads_refuse_invalid_selectors_missing_evidence_and_corrupt_crossings() {
    let fixture = Fixture::new();
    for args in [
        vec!["atlas", "node", "show", "S-01"],
        vec!["atlas", "node", "show", "S-1", "extra"],
        vec!["atlas", "search", "extra"],
        vec!["atlas", "search", "--kind", "crematory"],
        vec!["atlas", "search", "--state", "us-tx"],
        vec!["atlas", "search", "--near", "origin"],
        vec!["atlas", "search", "--kind", "Crematory", "--kind", "Cemetery"],
    ] {
        assert_eq!(fixture.call(&args, 2).1.refusal().unwrap().code.as_u16(), 346);
    }
    assert_eq!(fixture.call(&["atlas", "node", "show", "S-999"], 3).1.refusal().unwrap().code.as_u16(), 248);
    assert_eq!(fixture.call(&["atlas", "node", "show", "S-1", "--attr", "inventory"], 3).1.refusal().unwrap().code.as_u16(), 700);
    assert_eq!(fixture.call(&["atlas", "search", "--world", "real:production"], 7).1.refusal().unwrap().code.as_u16(), 325);
    let path = fixture.root.join("artifacts/core/csv").join(format!("{}.csv", Digest32::blake3(fixture.core.content()).to_hex()));
    let mut corrupt = fixture.core.content().to_vec();
    corrupt.push(b'X');
    fs::write(path, corrupt).unwrap();
    let before = bytes(&fixture.root);
    assert_eq!(fixture.call(&["atlas", "node", "show", "S-1"], 8).1.refusal().unwrap().code.as_u16(), 235);
    assert_eq!(before, bytes(&fixture.root));
}
