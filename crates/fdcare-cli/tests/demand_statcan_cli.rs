//! Process-level native StatCan inspection over the real four-input ingest layout.
//! All captures are synthetic mechanism fixtures, never publisher or gate evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::claim::Color;
use fdcare_claim::envelope::{EnvelopeClaim, EnvelopeClaimRepr};
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass, KnowledgeState};
use fdcare_cli::envelope::{AnchorFreshness, Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::native_statcan::{StatCanBatch, StatCanMetadata, parse_date};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{AccessState, InputRole, LicenceLane, LicenceObligation, LineageNode, OdblClass, SourceRights};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::demand::{NativeStatCanArchive, NativeStatCanInput};

const REGISTRY: &[u8] = include_bytes!("../../../registries/sources.toml");
const WORLD: &str = "sim:W-native-statcan-cli";
const OTHER_WORLD: &str = "sim:W-other-native-statcan-cli";
const SHADOW: &str = "shadow:W-native-statcan-cli";
const TENANT: &str = "native-statcan-reader";
const LANE: &str = "statcan-13-10-0768";
const WEEK: &str = "2026-05-02";
const HEADER: &str = "REF_DATE,GEO,DGUID,Age group,Sex,UOM,UOM_ID,SCALAR_FACTOR,SCALAR_ID,VECTOR,COORDINATE,VALUE,STATUS,SYMBOL,TERMINATED,DECIMALS\n";
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
struct Capture {
    manifest: SourceManifest,
    data: Vec<u8>, metadata: Vec<u8>, terms: Vec<u8>, registry: Vec<u8>,
}

impl Capture {
    fn new(release: &str, rows: &[(u32, &str, &str)]) -> Self {
        let metadata = format!(
            r#"[{{"status":"SUCCESS","object":{{"productId":"13100768","cubeStartDate":"2026-01-03","cubeEndDate":"2026-05-02","releaseTime":"{release}T12:30:00Z","frequencyCode":2}}}}]"#
        ).into_bytes();
        let mut data = HEADER.to_owned();
        for (vector, value, status) in rows {
            data.push_str(&format!("{WEEK},Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v{vector},1.1.{vector},{value},{status},p,,0\n"));
        }
        let data = data.into_bytes();
        let terms = b"Synthetic Canadian attribution terms; no publisher witness.".to_vec();
        let registry = REGISTRY.to_vec();
        let batch = StatCanBatch::parse(StatCanMetadata::parse(&metadata).unwrap(), &data).unwrap();
        let fetched = DcInstant::from_micros(batch.metadata.release_at.as_micros() + 1_000_000);
        let manifest = fixture_manifest(&batch, [&data, &metadata, &terms, &registry], "synthetic-pop-2025", fetched);
        Self { manifest, data, metadata, terms, registry }
    }

    fn parts(&self) -> [&[u8]; 4] { [&self.data, &self.metadata, &self.terms, &self.registry] }
    fn batch(&self) -> StatCanBatch {
        StatCanBatch::parse(StatCanMetadata::parse(&self.metadata).unwrap(), &self.data).unwrap()
    }
    fn lineage(&self) -> LineageNode { fixture_lineage(self.parts()) }
    fn rebind(&mut self) {
        self.manifest = fixture_manifest(&self.batch(), self.parts(),
            self.manifest.pop_vintage.as_deref().unwrap(), self.manifest.fetched);
    }
    fn relocate(mut self, geography: &str, dguid: &str) -> Self {
        self.data = String::from_utf8(self.data).unwrap().replace("Ontario", geography)
            .replace("2021A000235", dguid).into_bytes();
        self.rebind(); self
    }
    fn bytes(&self) -> Vec<u8> { format!("{}\n", self.manifest.to_canonical_json()).into_bytes() }
    fn digest(&self) -> Digest32 { Digest32::blake3(&self.bytes()) }
    fn import(&self, archive: &mut NativeStatCanArchive) {
        archive.import(self.digest(), NativeStatCanInput {
            manifest: &self.bytes(), data: &self.data, metadata: &self.metadata,
            terms: &self.terms, source_registry: &self.registry,
        }).unwrap();
    }
}

fn fixture_lineage(inputs: [&[u8]; 4]) -> LineageNode {
    LineageNode {
        inputs: inputs.map(Digest32::blake3).into_iter().zip([
            InputRole::ValueSource, InputRole::Selection, InputRole::Selection, InputRole::Selection,
        ]).collect(),
        transform: Digest32::blake3(b"fdcare:statcan-native-capture:v1\0"), odbl: OdblClass::NotDerived,
    }
}

/// Reproduce the producer formula independently; read-only tests never invoke ingestion.
fn fixture_manifest(batch: &StatCanBatch, inputs: [&[u8]; 4], population: &str, fetched: DcInstant) -> SourceManifest {
    let pins = inputs.map(Digest32::blake3);
    let lineage = fixture_lineage(inputs).digest();
    let mut declaration = b"fdcare:statcan:operator-pii-declaration:v1\0".to_vec();
    declaration.extend_from_slice(lineage.as_bytes());
    let mut rights = SourceRights::public_core(lineage, pins[2]);
    rights.obligations.insert(LicenceObligation::Attribution { text: pins[2] });
    SourceManifest {
        wire_version: ManifestVersion::V2, resolver: None, source_id: "1.22".into(),
        tape_lane: LANE.into(), domain: "ca-native-mortality-observation".into(), lane: LicenceLane::CoreT0T1,
        pull_date_utc: CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000)).unwrap(),
        fetched, data_vintage: batch.metadata.vintage_key(), pop_vintage: Some(population.into()),
        cas_blake3: pins[0], content_sha256: Sha256::digest(inputs[0]), terms_sha256: Sha256::digest(inputs[2]),
        rights, edition: None, access: AccessState::OperatorControlled, acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(&declaration)),
        freshness: batch.metadata.capture_freshness(fetched).unwrap(),
        capture_status: CaptureStatus::OperatorProvided { byte_len: inputs[0].len() as u64 },
    }
}

struct Fixture { root: PathBuf, captures: Vec<Capture>, archive: Digest32 }
impl Fixture {
    fn new(captures: Vec<Capture>) -> Self {
        let root = loop {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/native-statcan-cli")
                .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            if !path.exists() { fs::create_dir_all(&path).unwrap(); break path.canonicalize().unwrap(); }
        };
        fs::create_dir_all(root.join("captures/manifests/1.22")).unwrap();
        fs::create_dir_all(root.join("captures/cas/blake3")).unwrap();
        let mut archive = NativeStatCanArchive::new(REGISTRY).unwrap();
        for capture in &captures { capture.import(&mut archive); }
        let fixture = Self { root, captures, archive: archive.replay_digest() };
        for capture in &fixture.captures { fixture.stage_capture(capture); }
        fixture.write_world(Digest32::blake3(b"synthetic native StatCan world"));
        fixture.write_config(WORLD, &fixture.captures.iter().map(Capture::digest).collect::<Vec<_>>(), fixture.archive);
        fixture
    }
    fn cas_path(&self, pin: Digest32) -> PathBuf {
        let hex = pin.to_hex(); self.root.join("captures/cas/blake3").join(&hex[..2]).join(hex)
    }
    fn manifest_path(&self, pin: Digest32) -> PathBuf {
        self.root.join("captures/manifests/1.22").join(format!("{pin}.jsonl"))
    }
    fn stage_capture(&self, capture: &Capture) {
        for bytes in capture.parts().into_iter().map(Vec::from)
            .chain(std::iter::once(capture.lineage().to_canonical_bytes()))
        {
            let path = self.cas_path(Digest32::blake3(&bytes));
            fs::create_dir_all(path.parent().unwrap()).unwrap(); fs::write(path, bytes).unwrap();
        }
        fs::write(self.manifest_path(capture.digest()), capture.bytes()).unwrap();
    }
    fn write_world(&self, pin: Digest32) {
        let catalog = WorldCatalog::new([WORLD, OTHER_WORLD, SHADOW].into_iter().map(|world|
            WorldDescriptor::new(WorldSelector::parse(world).unwrap(), pin).unwrap()).collect()).unwrap();
        fs::write(self.root.join("worlds.toml"), catalog.to_toml()).unwrap();
    }
    fn write_config(&self, world: &str, pins: &[Digest32], archive: Digest32) {
        let pins = pins.iter().map(|pin| format!("\"{pin}\"")).collect::<Vec<_>>().join(",");
        fs::write(self.root.join("demand.toml"), format!(
            "schema = \"fdcare.native-statcan-read/1\"\nworld = \"{world}\"\ningest_root = \"{}\"\narchive_digest = \"{archive}\"\nmanifests = [{pins}]\n",
            self.root.join("captures").display(),
        )).unwrap();
    }
    fn command(&self, verb: &str, flags: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().current_dir(&self.root).arg("demand").args(verb.split(' ')).args(flags)
            .env("FDCARE_WORLD", WORLD).env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
            .env("FDCARE_TENANT", TENANT).env("FDCARE_DEMAND_CONFIG", self.root.join("demand.toml"))
            .env("SOURCE_DATE_EPOCH", midnight("2026-05-10").to_string());
        command
    }
    fn call(&self, verb: &str, flags: &[&str]) -> (Output, Envelope) {
        decoded(self.command(verb, flags).arg("--json").output().unwrap())
    }
    fn at(&self, verb: &str, flags: &[&str], seconds: i64) -> (Output, Envelope) {
        decoded(self.command(verb, flags).arg("--json").env("SOURCE_DATE_EPOCH", seconds.to_string()).output().unwrap())
    }
    fn plain(&self, verb: &str, flags: &[&str]) -> String {
        let output = self.command(verb, flags).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
        String::from_utf8(output.stdout).unwrap()
    }
}

fn midnight(date: &str) -> i64 { parse_date(date).unwrap().to_unix_days() * 86_400 }
fn decoded(output: Output) -> (Output, Envelope) {
    let raw = std::str::from_utf8(&output.stdout).unwrap();
    let envelope = Envelope::decode_and_verify(raw.trim(), &VerifyOptions { require_certificate: true, ..VerifyOptions::default() })
        .unwrap_or_else(|error| panic!("{error}: {raw}\n{}", String::from_utf8_lossy(&output.stderr)));
    assert!(raw.trim_end().len() <= 32 * 1024, "complete sealed envelope exceeds its byte limit");
    assert_eq!(output.status.code(), Some(i32::from(envelope.exit())));
    (output, envelope)
}
fn object(value: &JsonValue) -> &JsonObject { value.as_object().expect("object") }
fn text<'a>(value: &'a JsonObject, key: &str) -> &'a str { value.get(key).and_then(JsonValue::as_str).expect(key) }
fn demand(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("demand").unwrap()) }
fn rows(envelope: &Envelope) -> &[JsonValue] { demand(envelope).get("rows").and_then(JsonValue::as_array).unwrap() }
fn manifests(envelope: &Envelope) -> &[JsonValue] { demand(envelope).get("source_manifests").and_then(JsonValue::as_array).unwrap() }
fn support(row: &JsonValue) -> &JsonObject { object(object(row).get("support").unwrap()) }
fn next(envelope: &Envelope) -> Option<&str> { envelope.page().and_then(|page| page.list.as_ref()).and_then(|page| page.next_cursor.as_deref()) }
fn refused(result: &(Output, Envelope), code: u16) {
    assert!(!result.0.status.success());
    assert_eq!(result.1.refusal().unwrap().code.as_u16(), code, "{}", String::from_utf8_lossy(&result.0.stdout));
}
fn referenced<'a>(envelope: &'a Envelope, id: &str) -> &'a EnvelopeClaim {
    envelope.claims().iter().find(|claim| claim.id == id).expect("complete row claim")
}
fn row_claim<'a>(envelope: &'a Envelope, row: &JsonValue) -> &'a EnvelopeClaim {
    referenced(envelope, text(object(row), "claim_ref"))
}
fn number(claim: &EnvelopeClaim) -> u64 {
    let EnvelopeClaimRepr::Interval { lo: Some(lo), hi: Some(hi), .. } = &claim.repr else { panic!("exact typed count required") };
    assert_eq!(lo, hi); assert_eq!(claim.state, KnowledgeState::Known); *lo as u64
}
fn state_only(claim: &EnvelopeClaim) {
    assert_eq!(claim.state, KnowledgeState::Unknown);
    assert!(matches!(claim.repr, EnvelopeClaimRepr::StateOnly { .. }));
}
fn assert_provenance(claim: &EnvelopeClaim, fixture: &Fixture, captures: &[&Capture], derived: bool) {
    assert_eq!(claim.unit, "count"); assert_eq!(claim.color, Color::Red);
    assert_eq!(claim.evidence_class, if derived { EvidenceClass::Derived } else { EvidenceClass::Assertion { source: AssertionSource::Extraction } });
    assert_eq!(claim.calibration, "Uncalibrated"); assert!(claim.provenance.synthetic);
    assert!(claim.provenance.edition.is_none());
    let refs = &claim.provenance.evidence_refs;
    assert!(refs.contains(&format!("archive:{}", fixture.archive)));
    assert!(refs.contains(&format!("source-admission:{}", Digest32::blake3(REGISTRY))));
    assert!(refs.contains(&format!("world-data:{}", Digest32::blake3(b"synthetic native StatCan world"))));
    for capture in captures {
        assert!(refs.contains(&format!("manifest:{}", capture.digest())));
        assert!(refs.contains(&format!("lineage:{}", capture.lineage().digest())));
        for (role, bytes) in ["csv", "metadata", "terms", "source-registry"].into_iter().zip(capture.parts()) {
            assert!(refs.contains(&format!("{role}:{}", Digest32::blake3(bytes))));
        }
    }
}
fn fingerprint(root: &Path) -> BTreeMap<PathBuf, Digest32> {
    fn visit(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Digest32>) {
        if path.is_dir() { for child in fs::read_dir(path).unwrap() { visit(root, &child.unwrap().path(), out); } }
        else { out.insert(path.strip_prefix(root).unwrap().to_path_buf(), Digest32::blake3(&fs::read(path).unwrap())); }
    }
    let mut out = BTreeMap::new(); visit(root, root, &mut out); out
}
fn current() -> Fixture {
    Fixture::new(vec![Capture::new("2026-05-03", &[(1, "12", "A"), (2, "0", "")]),
        Capture::new("2026-05-04", &[(1, "11", "B"), (2, "0", "")])])
}

#[test]
fn four_native_commands_preserve_original_support_provenance_and_readable_counts() {
    let fixture = current(); let before = fingerprint(&fixture.root);
    let (output, lanes) = fixture.call("lanes", &["--source", "1.22"]);
    assert_eq!(output.status.code(), Some(0)); assert_eq!(rows(&lanes).len(), 1);
    assert_eq!(text(demand(&lanes), "profile"), "native_statcan");
    assert_eq!(text(demand(&lanes), "source_mode"), "pinned_archive");
    assert_eq!(text(object(lanes.data().get("reliability").unwrap()), "state"), "Unavailable");
    assert_eq!(lanes.anchor().freshness, AnchorFreshness::Unknown); assert!(lanes.anchor().heads.is_empty());
    let lane = object(&rows(&lanes)[0]); assert_eq!(text(lane, "lane"), LANE);
    assert_eq!(text(lane, "reference_frequency"), "Weekly"); assert_eq!(text(lane, "release_frequency"), "MonthlyBatch");
    assert_eq!(text(lane, "retained_captures"), "2"); assert_eq!(lane.get("basis"), Some(&JsonValue::Null));
    let (output, vintages) = fixture.call("vintage list", &["--source", LANE]);
    assert_eq!(output.status.code(), Some(0)); assert_eq!(rows(&vintages).len(), 2);
    for (row, capture) in rows(&vintages).iter().zip(&fixture.captures) {
        let row = object(row); assert_eq!(text(row, "manifest"), capture.digest().to_hex());
        assert_eq!(text(row, "cube_start"), "2026-01-03"); assert_eq!(text(row, "cube_end"), WEEK);
        assert_eq!(text(row, "population_vintage"), "synthetic-pop-2025");
        let pins = row.get("original_inputs").and_then(JsonValue::as_array).unwrap();
        assert_eq!(pins.iter().map(|pin| pin.as_str().unwrap().to_owned()).collect::<Vec<_>>(),
            capture.parts().map(|bytes| Digest32::blake3(bytes).to_hex()));
    }
    for geo in ["Ontario", "2021A000235"] {
        let (output, counts) = fixture.call("show", &["--source", "1.22", "--geo", geo]);
        assert_eq!(output.status.code(), Some(0)); assert_eq!(rows(&counts).len(), 2);
        assert_eq!(text(demand(&counts), "latest_manifest"), fixture.captures[1].digest().to_hex());
        assert_eq!(rows(&counts).iter().map(|row| number(row_claim(&counts, row))).collect::<Vec<_>>(), [11, 0]);
        for row in rows(&counts) {
            let support = support(row);
            for (key, value) in [("reference_week", WEEK), ("geography", "Ontario"), ("dguid", "2021A000235"),
                ("age_group", "All ages"), ("sex", "Both sexes")]
            { assert_eq!(text(support, key), value); }
            assert_eq!(support.get("basis"), Some(&JsonValue::Null));
            assert_provenance(row_claim(&counts, row), &fixture, &[&fixture.captures[1]], false);
        }
        assert_eq!(text(object(&rows(&counts)[0]), "quality"), "B");
    }
    let (output, revisions) = fixture.call("revisions", &["--lane", LANE, "--geo", "Ontario"]);
    assert_eq!(output.status.code(), Some(0)); assert_eq!(rows(&revisions).len(), 1);
    let revision = object(&rows(&revisions)[0]); assert_eq!(text(revision, "view_state"), "DerivedNet");
    let claims = object(revision.get("claim_refs").unwrap());
    for (name, expected) in [("added", 0), ("removed", 1)] {
        let claim = referenced(&revisions, text(claims, name)); assert_eq!(number(claim), expected);
        assert_provenance(claim, &fixture, &[&fixture.captures[0], &fixture.captures[1]], true);
    }
    assert_eq!(text(revision, "cause"), "Unattributed");
    assert!(fixture.plain("show", &["--geo", "Ontario"]).contains("recorded count=11"));
    let plain = fixture.plain("revisions", &["--lane", LANE, "--geo", "Ontario"]);
    assert!(plain.contains("added=0; removed=1"));
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn historical_source_and_capture_cut_never_resurrect_latest_absence() {
    let fixture = Fixture::new(vec![Capture::new("2026-05-03", &[(1, "12", "")]),
        Capture::new("2026-05-04", &[(2, "15", "")]).relocate("Quebec", "2021A000224")]);
    let fetched = fixture.captures[0].manifest.fetched.as_micros().div_euclid(1_000_000);
    let prior = (fetched - 1).to_string(); let cut = fetched.to_string();
    let (output, missing) = fixture.call("show", &["--geo", "Ontario", "--as-of", &prior]);
    assert_eq!(output.status.code(), Some(4)); assert!(rows(&missing).is_empty()); assert!(missing.claims().is_empty());
    assert_eq!(demand(&missing).get("latest_manifest"), Some(&JsonValue::Null));
    let (output, old) = fixture.call("show", &["--geo", "Ontario", "--as-of", &cut]);
    assert_eq!(output.status.code(), Some(0)); assert_eq!(number(row_claim(&old, &rows(&old)[0])), 12);
    assert_eq!(text(demand(&old), "latest_manifest"), fixture.captures[0].digest().to_hex());
    let (output, absent) = fixture.call("show", &["--geo", "Ontario"]);
    assert_eq!(output.status.code(), Some(4)); assert!(rows(&absent).is_empty()); assert!(absent.claims().is_empty());
    assert_eq!(text(demand(&absent), "latest_manifest"), fixture.captures[1].digest().to_hex());
    assert_eq!(old.anchor().as_of, absent.anchor().as_of);
    let (_, quebec) = fixture.call("show", &["--geo", "2021A000224"]);
    assert_eq!(number(row_claim(&quebec, &rows(&quebec)[0])), 15);
}

#[test]
fn all_retained_confidential_and_small_count_cells_protect_every_numeric_view() {
    for (value, marker, same_series) in [("", "x", false), ("1", "", false), ("9", "", false), ("", "x", true)] {
        let later = if same_series { Capture::new("2026-05-05", &[(1, value, marker)]) }
            else { Capture::new("2026-05-05", &[(9, value, marker)]).relocate("Quebec", "2021A000224") };
        let fixture = Fixture::new(vec![Capture::new("2026-05-03", &[(1, "12", "")]),
            Capture::new("2026-05-04", &[(1, "13", "")]), later]);
        let cut = fixture.captures[0].manifest.fetched.as_micros().div_euclid(1_000_000).to_string();
        let (output, old) = fixture.call("show", &["--geo", "Ontario", "--as-of", &cut, "--limit", "1"]);
        assert_eq!(output.status.code(), Some(4)); assert_eq!(rows(&old).len(), 1);
        assert_eq!(text(object(&rows(&old)[0]), "source_state"), "observed");
        assert_eq!(text(object(&rows(&old)[0]), "view_state"), "Protected");
        assert_eq!(demand(&old).get("numeric_protection"), Some(&JsonValue::Bool(true)));
        for claim in old.claims() { state_only(claim); }
        assert!(!String::from_utf8(output.stdout).unwrap().contains("\"lo\""));
        let since = &fixture.captures[0].manifest.data_vintage;
        let (output, revisions) = fixture.call("revisions", &["--lane", LANE, "--geo", "Ontario", "--since", since, "--limit", "1"]);
        assert_eq!(output.status.code(), Some(4)); assert_eq!(rows(&revisions).len(), 1);
        let row = object(&rows(&revisions)[0]); assert_eq!(text(row, "view_state"), "Protected");
        assert_eq!(text(row, "before_state"), "observed"); assert_eq!(text(row, "after_state"), "observed");
        assert!(object(row.get("claim_refs").unwrap()).is_empty()); assert!(revisions.claims().is_empty());
    }
}

#[test]
fn exact_zero_rounded_zero_and_missing_source_states_remain_distinct() {
    let fixture = Fixture::new(vec![Capture::new("2026-05-03", &[
        (1, "0", ""), (2, "0", "0s"), (3, "", "."), (4, "", ".."), (5, "", "..."), (6, "", "F"),
    ])]);
    let (output, envelope) = fixture.call("show", &["--geo", "Ontario"]);
    assert_eq!(output.status.code(), Some(4)); assert_eq!(rows(&envelope).len(), 6);
    assert_eq!(demand(&envelope).get("numeric_protection"), Some(&JsonValue::Bool(false)));
    let expected = ["observed", "rounded-zero", "not-available", "missing-period", "not-applicable", "too-unreliable"];
    for (index, (row, state)) in rows(&envelope).iter().zip(expected).enumerate() {
        assert_eq!(text(object(row), "source_state"), state); assert_eq!(text(object(row), "view_state"), state);
        let claim = row_claim(&envelope, row);
        if index == 0 { assert_eq!(number(claim), 0); } else { state_only(claim); }
    }
}

#[test]
fn cube_end_freshness_keeps_day_45_and_expires_day_46_despite_recapture() {
    let first = Capture::new("2026-05-03", &[(1, "12", "")]);
    let mut recaptured = first.clone();
    recaptured.manifest.fetched = DcInstant::from_secs(midnight("2026-06-16")).unwrap(); recaptured.rebind();
    let fixture = Fixture::new(vec![first, Capture::new("2026-05-04", &[(1, "13", "")]), recaptured]);
    let (output, fresh) = fixture.at("show", &["--geo", "Ontario"], midnight("2026-06-16"));
    assert_eq!(output.status.code(), Some(0)); assert_eq!(number(row_claim(&fresh, &rows(&fresh)[0])), 13);
    assert_eq!(text(demand(&fresh), "latest_manifest"), fixture.captures[1].digest().to_hex(), "recapturing an older release cannot reorder releases");
    let (output, stale) = fixture.at("show", &["--geo", "Ontario"], midnight("2026-06-17"));
    assert_eq!(output.status.code(), Some(4)); assert_eq!(stale.anchor().freshness, AnchorFreshness::Stale);
    assert_eq!(text(demand(&stale), "freshness_state"), "Stale"); assert_eq!(number(row_claim(&stale, &rows(&stale)[0])), 13);
    let (_, vintages) = fixture.at("vintage list", &[], midnight("2026-06-17"));
    let metadata = rows(&vintages).iter().map(object).find(|row| text(row, "manifest") == fixture.captures[2].digest().to_hex()).unwrap();
    assert_eq!(text(metadata, "cube_end"), WEEK); assert_eq!(text(metadata, "freshness_at_capture"), "Current");
    assert_eq!(text(metadata, "freshness_state"), "Stale");
    assert_eq!(text(metadata, "release_at_micros"), fixture.captures[0].batch().metadata.release_at.as_micros().to_string());
}

#[test]
fn every_original_and_manifest_authenticates_before_geography_history_or_page_filters() {
    for part in 0..6 {
        let fixture = current(); let hidden = &fixture.captures[1];
        let path = match part {
            0 => fixture.manifest_path(hidden.digest()),
            1 => fixture.cas_path(hidden.lineage().digest()),
            _ => fixture.cas_path(Digest32::blake3(hidden.parts()[part - 2])),
        };
        fs::write(path, b"changed original synthetic capture bytes").unwrap();
        let before = fingerprint(&fixture.root);
        let cut = fixture.captures[0].manifest.fetched.as_micros().div_euclid(1_000_000).to_string();
        refused(&fixture.call("show", &["--geo", "Quebec", "--as-of", &cut, "--limit", "1"]), 235);
        assert_eq!(before, fingerprint(&fixture.root));
    }
    let fixture = current();
    fixture.write_config(WORLD, &[fixture.captures[0].digest()], fixture.archive);
    refused(&fixture.call("lanes", &[]), 235);
    let future = Capture::new("2026-05-11", &[(1, "13", "")]);
    let fixture = Fixture::new(vec![Capture::new("2026-05-03", &[(1, "12", "")]), future]);
    let cut = fixture.captures[0].manifest.fetched.as_micros().div_euclid(1_000_000).to_string();
    refused(&fixture.call("show", &["--geo", "Quebec", "--as-of", &cut]), 251);
}

#[test]
fn complete_count_and_revision_pages_keep_claims_and_fixed_observation_time() {
    let old: Vec<_> = (1..=45).map(|vector| (vector, "12", "")).collect();
    let new: Vec<_> = (1..=45).map(|vector| (vector, "13", "")).collect();
    let fixture = Fixture::new(vec![Capture::new("2026-05-03", &old), Capture::new("2026-05-04", &new)]);
    let before = fingerprint(&fixture.root);
    for verb in ["show", "revisions"] {
        let mut cursor = None::<String>; let mut seen = BTreeSet::new(); let mut claims = BTreeSet::new();
        let mut observed = None::<String>; let mut pages = 0;
        loop {
            let mut flags = vec!["--geo", "Ontario", "--limit", "1000"];
            if verb == "revisions" { flags.extend(["--lane", LANE]); }
            if let Some(cursor) = &cursor { flags.extend(["--cursor", cursor]); }
            let (output, page) = fixture.at(verb, &flags,
                if pages == 0 { midnight("2026-05-10") } else { midnight("2027-01-01") });
            assert_eq!(output.status.code(), Some(0)); assert!(!rows(&page).is_empty());
            let at = text(demand(&page), "observed_at");
            if let Some(original) = &observed { assert_eq!(at, original); } else { observed = Some(at.to_owned()); }
            assert_eq!(page.claims().len(), rows(&page).len() * if verb == "show" { 1 } else { 2 });
            for row in rows(&page) {
                assert!(seen.insert(text(support(row), "vector").to_owned()));
                if verb == "show" { assert_eq!(number(row_claim(&page, row)), 13); }
                else {
                    let refs = object(object(row).get("claim_refs").unwrap());
                    assert_eq!(number(referenced(&page, text(refs, "added"))), 1);
                    assert_eq!(number(referenced(&page, text(refs, "removed"))), 0);
                }
            }
            for claim in page.claims() { assert!(claims.insert(claim.id.clone())); }
            pages += 1; cursor = next(&page).map(str::to_owned);
            if cursor.is_none() { break; }
            let action = page.next_actions().iter().find(|action| action.command.verb == format!("demand {verb}")).unwrap();
            assert!(action.command.argv.windows(2).any(|pair| pair == ["--geo", "Ontario"]));
            assert!(pages < 46);
        }
        assert!(pages > 1); assert_eq!(seen.len(), 45);
    }
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn live_archive_pages_keep_the_exact_read_clock_in_claims_and_cutoff() {
    use fdcare_claim::envelope::parse_dc_instant_rfc3339;
    use std::time::{SystemTime, UNIX_EPOCH};
    let fixture = current();
    let micros = || i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros()).unwrap();
    let before = micros();
    let (_, first) = decoded(fixture.command("show", &["--geo", "Ontario", "--limit", "1"])
        .arg("--json").env_remove("SOURCE_DATE_EPOCH").output().unwrap());
    let after = micros();
    let stamp = text(demand(&first), "observed_at");
    let at = parse_dc_instant_rfc3339(stamp, "observed_at").unwrap();
    assert!((before..=after).contains(&at.as_micros()));
    let (_, last) = fixture.at("show", &["--geo", "Ontario", "--cursor", next(&first).unwrap()],
        after.div_euclid(1_000_000) + 86_400);
    assert!(next(&last).is_none());
    assert_eq!(text(demand(&last), "query_digest"), text(demand(&first), "query_digest"));
    for page in [&first, &last] {
        assert_eq!(text(demand(page), "observed_at"), stamp);
        assert_eq!(text(demand(page), "cutoff"), stamp);
        assert_eq!(page.anchor().as_of.as_deref(), Some(stamp));
        assert_eq!(page.claims().len(), 1);
        assert_eq!(page.claims()[0].as_of, stamp);
    }
}

#[test]
fn cursors_bind_the_archive_world_tenant_query_and_original_observation() {
    let fixture = current();
    let (_, first) = fixture.call("vintage list", &["--limit", "1"]);
    let cursor = next(&first).unwrap().to_owned();
    let rewind = format!("{}:0", cursor.strip_suffix(":1").unwrap());
    refused(&fixture.call("vintage list", &["--cursor", &rewind]), 346);
    let bare = format!("statcan1:{}:{}:1", text(demand(&first), "query_digest"), midnight("2026-05-10"));
    refused(&fixture.call("vintage list", &["--cursor", &bare]), 346);
    for (verb, flags) in [("lanes", vec!["--cursor", cursor.as_str()]),
        ("vintage list", vec!["--source", "1.22", "--cursor", cursor.as_str()])]
    { refused(&fixture.call(verb, &flags), 346); }
    refused(&fixture.at("vintage list", &["--cursor", &cursor], midnight("2026-05-10") - 1), 346);
    refused(&decoded(fixture.command("vintage list", &["--cursor", &cursor]).arg("--json")
        .env("FDCARE_TENANT", "another-reader").output().unwrap()), 346);
    fixture.write_world(Digest32::blake3(b"changed StatCan world data"));
    refused(&fixture.call("vintage list", &["--cursor", &cursor]), 346);
    fixture.write_world(Digest32::blake3(b"synthetic native StatCan world"));
    let pins = fixture.captures.iter().map(Capture::digest).collect::<Vec<_>>();
    fixture.write_config(SHADOW, &pins, fixture.archive);
    refused(&decoded(fixture.command("vintage list", &["--cursor", &cursor]).arg("--json")
        .env("FDCARE_WORLD", SHADOW).output().unwrap()), 524);
    // Admission must succeed before the reader can check cursor identity.
    // Keep the data hash identical and verify a fresh query in the second Sim.
    fixture.write_config(OTHER_WORLD, &pins, fixture.archive);
    let (output, fresh) = decoded(fixture.command("vintage list", &["--limit", "1"]).arg("--json")
        .env("FDCARE_WORLD", OTHER_WORLD).output().unwrap());
    assert!(output.status.success());
    assert_ne!(next(&fresh).unwrap(), cursor);
    refused(&decoded(fixture.command("vintage list", &["--cursor", &cursor]).arg("--json")
        .env("FDCARE_WORLD", OTHER_WORLD).output().unwrap()), 346);
    fixture.write_config(WORLD, &pins, fixture.archive);
    let addition = Capture::new("2026-05-05", &[(1, "14", ""), (2, "0", "")]);
    fixture.stage_capture(&addition);
    let mut archive = NativeStatCanArchive::new(REGISTRY).unwrap();
    for capture in &fixture.captures { capture.import(&mut archive); } addition.import(&mut archive);
    let mut changed = pins; changed.push(addition.digest());
    fixture.write_config(WORLD, &changed, archive.replay_digest());
    refused(&fixture.call("vintage list", &["--cursor", &cursor]), 346);
}

#[test]
fn malformed_inputs_false_basis_and_inexact_numeric_counts_refuse() {
    let fixture = current();
    for (flags, code) in [(vec!["--geo", "Ontario", "--basis", "Residence"], 101),
        (vec!["--geo", "Ontario", "--source", "1.02"], 346), (vec![], 346),
        (vec!["--geo", "Ontario", "--geo", "Ontario"], 346),
        (vec!["--geo", "Ontario", "--as-of", "01777777777"], 346)]
    { refused(&fixture.call("show", &flags), code); }
    let bad_config = fs::read_to_string(fixture.root.join("demand.toml")).unwrap().replace("native-statcan-read/1", "unknown-read/1");
    fs::write(fixture.root.join("demand.toml"), bad_config).unwrap(); refused(&fixture.call("lanes", &[]), 251);
    let fixture = Fixture::new(vec![Capture::new("2026-05-03", &[(1, "9007199254740993", "")])]);
    refused(&fixture.call("show", &["--geo", "Ontario"]), 723);
    let fixture = current(); let mut bad = fixture.captures[0].clone(); let batch = bad.batch();
    bad.data = String::from_utf8(bad.data).unwrap().replace(",12,A,", ",12,invalid,").into_bytes();
    bad.manifest = fixture_manifest(&batch, bad.parts(), "synthetic-pop-2025", bad.manifest.fetched);
    fixture.stage_capture(&bad); fixture.write_config(WORLD, &[bad.digest()], fixture.archive);
    refused(&fixture.call("show", &["--geo", "Quebec"]), 251);
}

#[test]
fn absent_endpoints_remain_unavailable_and_changed_native_support_cannot_be_compared() {
    let fixture = Fixture::new(vec![Capture::new("2026-05-03", &[(1, "12", ""), (2, "15", ""), (3, "20", "")]),
        Capture::new("2026-05-04", &[(1, "", "."), (3, "20", ""), (4, "10", "")])]);
    let (output, report) = fixture.call("revisions", &["--lane", LANE, "--geo", "Ontario"]);
    assert_eq!(output.status.code(), Some(0)); assert_eq!(rows(&report).len(), 3); assert!(report.claims().is_empty());
    let mut kinds = BTreeSet::new();
    for row in rows(&report) {
        let row = object(row); kinds.insert(text(row, "change"));
        assert_eq!(text(row, "view_state"), "UnavailableNet"); assert!(object(row.get("claim_refs").unwrap()).is_empty());
        match text(row, "change") {
            "published" => assert_eq!(row.get("before_state"), Some(&JsonValue::Null)),
            "disappeared" => assert_eq!(row.get("after_state"), Some(&JsonValue::Null)),
            _ => assert_eq!(text(row, "after_state"), "not-available"),
        }
    }
    assert_eq!(kinds, BTreeSet::from(["published", "disappeared", "revised"]));
    for population in [false, true] {
        let mut second = Capture::new("2026-05-04", &[(1, "13", "")]);
        if population { second.manifest.pop_vintage = Some("synthetic-pop-2026".into()); second.rebind(); }
        else { second = second.relocate("Quebec", "2021A000224"); }
        let fixture = Fixture::new(vec![Capture::new("2026-05-03", &[(1, "12", "")]), second]);
        refused(&fixture.call("revisions", &["--lane", LANE, "--geo", "Ontario"]), if population { 726 } else { 251 });
    }
}

#[test]
fn unchanged_releases_and_recaptures_report_completed_comparisons_with_endpoint_freshness() {
    for recapture in [false, true] {
        let first = Capture::new("2026-05-03", &[(1, "12", ""), (2, "0", "")]);
        let second = if recapture {
            let mut repeated = first.clone();
            repeated.manifest.fetched = DcInstant::from_micros(first.manifest.fetched.as_micros() + 86_400_000_000);
            repeated.rebind(); repeated
        } else { Capture::new("2026-05-04", &[(1, "12", ""), (2, "0", "")]) };
        let fixture = Fixture::new(vec![first, second]);
        let (output, unchanged) = fixture.call("revisions", &["--lane", LANE, "--geo", "Ontario"]);
        assert_eq!(output.status.code(), Some(0)); assert_eq!(rows(&unchanged).len(), 1);
        assert!(unchanged.claims().is_empty(), "comparison counts are not fabricated mortality observations");
        let totals = object(demand(&unchanged).get("comparisons").unwrap());
        for (key, expected) in [("state", "Completed"), ("pairs", "1"), ("matching_pairs", "1"),
            ("compared_observations", "2"), ("unchanged_observations", "2"), ("changed_observations", "0")]
        { assert_eq!(text(totals, key), expected); }
        let comparison_digest = text(totals, "digest").to_owned();
        assert!(Digest32::from_hex(&comparison_digest).is_ok());
        let row = object(&rows(&unchanged)[0]);
        assert_eq!(text(row, "change"), "Unchanged"); assert_eq!(text(row, "view_state"), "Unchanged");
        assert_eq!(text(row, "from"), fixture.captures[0].digest().to_hex());
        assert_eq!(text(row, "to"), fixture.captures[1].digest().to_hex());
        assert_eq!(text(row, "changed_observations"), "0");
        let endpoints = manifests(&unchanged).iter().map(|row| text(object(row), "manifest").to_owned()).collect::<BTreeSet<_>>();
        assert_eq!(endpoints, fixture.captures.iter().map(|capture| capture.digest().to_hex()).collect());
        let (output, stale) = fixture.at("revisions", &["--lane", LANE, "--geo", "Ontario"], midnight("2026-06-17"));
        assert_eq!(output.status.code(), Some(4)); assert_eq!(stale.anchor().freshness, AnchorFreshness::Stale);
        assert_eq!(text(object(demand(&stale).get("comparisons").unwrap()), "state"), "Completed");
        assert_eq!(text(object(demand(&stale).get("comparisons").unwrap()), "digest"), comparison_digest);
        for metadata in manifests(&stale) { assert_eq!(text(object(metadata), "freshness_state"), "Stale"); }
        let (output, filtered) = fixture.call("revisions", &["--lane", LANE, "--geo", "Quebec"]);
        assert_eq!(output.status.code(), Some(4)); assert!(rows(&filtered).is_empty());
        assert_eq!(text(object(demand(&filtered).get("comparisons").unwrap()), "state"), "NoMatchingSupport");
    }
    let fixture = Fixture::new(vec![Capture::new("2026-05-03", &[(1, "12", "")])]);
    let (output, missing) = fixture.call("revisions", &["--lane", LANE, "--geo", "Ontario"]);
    assert_eq!(output.status.code(), Some(4)); assert!(rows(&missing).is_empty());
    assert_eq!(text(object(demand(&missing).get("comparisons").unwrap()), "state"), "MissingHistory");
}
