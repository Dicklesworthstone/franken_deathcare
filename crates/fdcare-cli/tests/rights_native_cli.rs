//! Native rights inspection through the binary and the actual ingest layout.
//! All originals are synthetic mechanism fixtures, not publisher or gate evidence.

#[path = "doc_examples/parse.rs"]
mod documented;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::noclaim::NoClaimFlags;
use fdcare_cli::envelope::{AnchorFreshness, Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::native_statcan::{StatCanBatch, StatCanMetadata, parse_date};
use fdcare_core::rights::native_wonder::WonderMetadata;
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{
    AccessState, FreshnessState, InputRole, LicenceLane, LicenceObligation,
    LineageNode, OdblClass, SourceEditionId, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::demand::{NativeStatCanArchive, NativeStatCanInput, NativeWonderArchive, NativeWonderInput};

const WORLD: &str = "sim:W-native-rights";
const OTHER_WORLD: &str = "sim:W-other-native-rights";
const SHADOW: &str = "shadow:W-native-rights";
const TENANT: &str = "native-rights-reader";
const REGISTRY: &[u8] = include_bytes!("../../../registries/sources.toml");
const SOURCE_VALUE: &str = "731207";
const TERMS: &[u8] = b"Synthetic private terms canary. No publisher witness.";
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
struct Capture { manifest: SourceManifest, inputs: Vec<Vec<u8>> }

impl Capture {
    fn wonder(vintage: &str, basis: &str) -> Self {
        let data = format!("County\tCounty Code\tMonth\tMonth Code\tDeaths\tPopulation\tCrude Rate\nSynthetic Hidden County\t01001\t2026-01\t2026-01\t{SOURCE_VALUE}\t9876543\tUnreliable\n---\nQuery Parameters:\nGroup By: County; Month\nAge: All Ages\nSex: All\nCause: All Causes\n").into_bytes();
        let counties = b"01001\n".to_vec();
        let metadata = format!("basis = \"{basis}\"\nedition = \"synthetic-rights-edition\"\ndata_vintage = \"{vintage}\"\npop_vintage = \"PEP-2025\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
            Sha256::digest(TERMS), Sha256::digest(&counties)).into_bytes();
        let mut capture = Self {
            manifest: Self::base("1.02", "us-native-mortality-observation", vintage,
                DcInstant::from_secs(midnight(vintage) + 43_200).unwrap()),
            inputs: vec![data, metadata, counties, TERMS.to_vec(), REGISTRY.to_vec()],
        };
        capture.rebind(); capture
    }

    fn statcan(release: &str) -> Self {
        let metadata = format!(r#"[{{"status":"SUCCESS","object":{{"productId":"13100768","cubeStartDate":"2026-01-03","cubeEndDate":"2026-05-02","releaseTime":"{release}T12:30:00Z","frequencyCode":2}}}}]"#).into_bytes();
        let data = format!("REF_DATE,GEO,DGUID,Age group,Sex,UOM,UOM_ID,SCALAR_FACTOR,SCALAR_ID,VECTOR,COORDINATE,VALUE,STATUS,SYMBOL,TERMINATED,DECIMALS\n2026-05-02,Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v1,1.1.1,{SOURCE_VALUE},A,p,,0\n").into_bytes();
        let fetched = DcInstant::from_micros(StatCanMetadata::parse(&metadata).unwrap().release_at.as_micros() + 1_000_000);
        let mut capture = Self {
            manifest: Self::base("1.22", "ca-native-mortality-observation", release, fetched),
            inputs: vec![data, metadata, TERMS.to_vec(), REGISTRY.to_vec()],
        };
        capture.rebind(); capture
    }

    fn base(source: &str, domain: &str, vintage: &str, fetched: DcInstant) -> SourceManifest {
        let placeholder = Digest32::blake3(b"synthetic placeholder replaced by rebind");
        SourceManifest {
            wire_version: ManifestVersion::V2, resolver: None, source_id: source.into(),
            tape_lane: String::new(), domain: domain.into(), lane: LicenceLane::CoreT0T1,
            pull_date_utc: parse_date(vintage).unwrap(), fetched, data_vintage: vintage.into(),
            pop_vintage: Some("synthetic-pop-2025".into()), cas_blake3: placeholder,
            content_sha256: Sha256::digest(b""), terms_sha256: Sha256::digest(TERMS),
            rights: SourceRights::public_core(placeholder, placeholder),
            edition: None, access: AccessState::OperatorControlled, acquisition: None,
            pii_stripped_attestation: None, freshness: FreshnessState::Current,
            capture_status: CaptureStatus::OperatorProvided { byte_len: 0 },
        }
    }

    fn is_wonder(&self) -> bool { self.manifest.source_id == "1.02" }
    fn terms_index(&self) -> usize { if self.is_wonder() { 3 } else { 2 } }
    fn lineage(&self) -> LineageNode {
        LineageNode {
            inputs: self.inputs.iter().enumerate().map(|(index, bytes)|
                (Digest32::blake3(bytes), if index == 0 { InputRole::ValueSource } else { InputRole::Selection })).collect(),
            transform: Digest32::blake3(if self.is_wonder() {
                b"fdcare:wonder-native-capture:v1\0".as_slice()
            } else { b"fdcare:statcan-native-capture:v1\0".as_slice() }),
            odbl: OdblClass::NotDerived,
        }
    }

    /// Independently reproduce the existing producer formula; these tests never
    /// run an ingest or manufacture a measured-world crossing.
    fn rebind(&mut self) {
        let terms = self.terms_index();
        self.manifest.pull_date_utc = CivilDate::from_unix_days(
            self.manifest.fetched.as_micros().div_euclid(86_400_000_000)).unwrap();
        if self.is_wonder() {
            let metadata = WonderMetadata::from_toml(&self.inputs[1]).unwrap();
            self.inputs[1] = format!("basis = \"{}\"\nedition = \"{}\"\ndata_vintage = \"{}\"\npop_vintage = \"{}\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
                if metadata.basis.lane().ends_with("residence") { "residence" } else { "occurrence" },
                metadata.edition, metadata.data_vintage, metadata.population_vintage,
                Sha256::digest(&self.inputs[terms]), Sha256::digest(&self.inputs[2])).into_bytes();
            self.manifest.tape_lane = metadata.basis.lane().into();
            self.manifest.data_vintage = metadata.data_vintage.to_string();
            self.manifest.pop_vintage = Some(metadata.population_vintage);
            self.manifest.edition = Some(SourceEditionId::new("1.02", metadata.edition).unwrap());
            self.manifest.lane = LicenceLane::WonderSuppressed;
            self.manifest.freshness = FreshnessState::Current;
        } else {
            let batch = StatCanBatch::parse(StatCanMetadata::parse(&self.inputs[1]).unwrap(), &self.inputs[0]).unwrap();
            self.manifest.tape_lane = "statcan-13-10-0768".into();
            self.manifest.data_vintage = batch.metadata.vintage_key();
            self.manifest.freshness = batch.metadata.capture_freshness(self.manifest.fetched).unwrap();
        }
        let lineage = self.lineage().digest();
        let terms_pin = Digest32::blake3(&self.inputs[terms]);
        self.manifest.rights = if self.is_wonder() {
            SourceRights::wonder_suppressed(lineage, terms_pin, "NCHS-9")
        } else {
            let mut rights = SourceRights::public_core(lineage, terms_pin);
            rights.obligations.insert(LicenceObligation::Attribution { text: terms_pin }); rights
        };
        let mut declaration = if self.is_wonder() {
            b"fdcare:mortality:operator-pii-declaration:v1\0".to_vec()
        } else { b"fdcare:statcan:operator-pii-declaration:v1\0".to_vec() };
        declaration.extend_from_slice(lineage.as_bytes());
        self.manifest.pii_stripped_attestation = Some(Digest32::blake3(&declaration));
        self.manifest.cas_blake3 = Digest32::blake3(&self.inputs[0]);
        self.manifest.content_sha256 = Sha256::digest(&self.inputs[0]);
        self.manifest.terms_sha256 = Sha256::digest(&self.inputs[terms]);
        self.manifest.capture_status = CaptureStatus::OperatorProvided { byte_len: self.inputs[0].len() as u64 };
    }

    fn bytes(&self) -> Vec<u8> { format!("{}\n", self.manifest.to_canonical_json()).into_bytes() }
    fn digest(&self) -> Digest32 { Digest32::blake3(&self.bytes()) }
}

struct Fixture { root: PathBuf, captures: Vec<Capture>, archive: Digest32 }
impl Fixture {
    fn new(captures: Vec<Capture>) -> Self {
        let root = loop {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/native-rights")
                .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            if !path.exists() { fs::create_dir_all(&path).unwrap(); break path.canonicalize().unwrap(); }
        };
        let archive = if captures[0].is_wonder() {
            let mut archive = NativeWonderArchive::new(REGISTRY).unwrap();
            for capture in &captures {
                archive.import(capture.digest(), NativeWonderInput {
                    manifest: &capture.bytes(), data: &capture.inputs[0], metadata: &capture.inputs[1],
                    counties: &capture.inputs[2], terms: &capture.inputs[3], source_registry: &capture.inputs[4],
                }).unwrap();
            }
            archive.replay_digest()
        } else {
            let mut archive = NativeStatCanArchive::new(REGISTRY).unwrap();
            for capture in &captures {
                archive.import(capture.digest(), NativeStatCanInput {
                    manifest: &capture.bytes(), data: &capture.inputs[0], metadata: &capture.inputs[1],
                    terms: &capture.inputs[2], source_registry: &capture.inputs[3],
                }).unwrap();
            }
            archive.replay_digest()
        };
        let fixture = Self { root, captures, archive };
        for capture in &fixture.captures { fixture.stage(capture); }
        let world = Digest32::blake3(b"synthetic native rights world");
        let catalog = WorldCatalog::new([WORLD, OTHER_WORLD, SHADOW].into_iter().map(|selector|
            WorldDescriptor::new(WorldSelector::parse(selector).unwrap(), world).unwrap()).collect()).unwrap();
        fs::write(fixture.root.join("worlds.toml"), catalog.to_toml()).unwrap();
        fixture.config(&fixture.captures.iter().map(Capture::digest).collect::<Vec<_>>());
        fixture
    }
    fn cas(&self, pin: Digest32) -> PathBuf {
        let hex = pin.to_hex(); self.root.join("captures/cas/blake3").join(&hex[..2]).join(hex)
    }
    fn manifest_path(&self, pin: Digest32) -> PathBuf {
        self.root.join("captures/manifests").join(&self.captures[0].manifest.source_id).join(format!("{pin}.jsonl"))
    }
    fn blob(&self, bytes: &[u8]) {
        let path = self.cas(Digest32::blake3(bytes));
        fs::create_dir_all(path.parent().unwrap()).unwrap(); fs::write(path, bytes).unwrap();
    }
    fn stage(&self, capture: &Capture) {
        for bytes in &capture.inputs { self.blob(bytes); }
        self.blob(&capture.lineage().to_canonical_bytes());
        let path = self.manifest_path(capture.digest());
        fs::create_dir_all(path.parent().unwrap()).unwrap(); fs::write(path, capture.bytes()).unwrap();
    }
    fn config(&self, pins: &[Digest32]) {
        let schema = if self.captures[0].is_wonder() { "fdcare.native-demand-read/1" } else { "fdcare.native-statcan-read/1" };
        let pins = pins.iter().map(|pin| format!("\"{pin}\"")).collect::<Vec<_>>().join(",");
        fs::write(self.root.join("demand.toml"), format!("schema = \"{schema}\"\nworld = \"{WORLD}\"\ningest_root = \"{}\"\narchive_digest = \"{}\"\nmanifests = [{pins}]\n",
            self.root.join("captures").display(), self.archive)).unwrap();
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().current_dir(&self.root).args(args)
            .env("FDCARE_WORLD", WORLD).env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
            .env("FDCARE_TENANT", TENANT).env("FDCARE_DEMAND_CONFIG", self.root.join("demand.toml"))
            // These invalid paths deliberately prove native reads never open Tape.
            .env("FDCARE_STORE_ROOT", "not-an-absolute-store")
            .env("FDCARE_STORE_KEYS", "not-an-absolute-key-file")
            .env("SOURCE_DATE_EPOCH", midnight("2026-05-10").to_string());
        command
    }
    fn rights_command(&self, pin: Digest32) -> Command {
        self.command(&["data", "rights", "show", "--artifact", &format!("native:{pin}"), "--json"])
    }
    fn read(&self, index: usize) -> (Output, Envelope) {
        decoded(self.rights_command(self.captures[index].digest()).output().unwrap())
    }
}

fn midnight(date: &str) -> i64 { parse_date(date).unwrap().to_unix_days() * 86_400 }
fn decoded(output: Output) -> (Output, Envelope) {
    let raw = std::str::from_utf8(&output.stdout).unwrap();
    let envelope = Envelope::decode_and_verify(raw.trim(), &VerifyOptions {
        require_certificate: true, ..VerifyOptions::default()
    }).unwrap_or_else(|error| panic!("{error}: {raw}\n{}", String::from_utf8_lossy(&output.stderr)));
    assert!(raw.trim_end().len() <= 32 * 1024);
    assert_eq!(output.status.code(), Some(i32::from(envelope.exit())));
    assert_eq!(envelope.flags(), NoClaimFlags::new());
    (output, envelope)
}
fn object(value: &JsonValue) -> &JsonObject { value.as_object().expect("object") }
fn text<'a>(object: &'a JsonObject, key: &str) -> &'a str { object.get(key).and_then(JsonValue::as_str).expect(key) }
fn sources(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("sources").unwrap()) }
fn rights(envelope: &Envelope) -> &JsonObject {
    object(&sources(envelope).get("rights").and_then(JsonValue::as_array).unwrap()[0])
}
fn checks(envelope: &Envelope) -> &[JsonValue] { rights(envelope).get("flow_checks").and_then(JsonValue::as_array).unwrap() }
fn refused(result: (Output, Envelope), code: u16) {
    assert!(!result.0.status.success());
    assert_eq!(result.1.refusal().unwrap().code.as_u16(), code, "{}", String::from_utf8_lossy(&result.0.stdout));
}
fn fingerprint(root: &Path) -> BTreeMap<PathBuf, Digest32> {
    fn visit(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Digest32>) {
        if path.is_dir() { for child in fs::read_dir(path).unwrap() { visit(root, &child.unwrap().path(), out); } }
        else { out.insert(path.strip_prefix(root).unwrap().to_path_buf(), Digest32::blake3(&fs::read(path).unwrap())); }
    }
    let mut out = BTreeMap::new(); visit(root, root, &mut out); out
}

#[test]
fn both_native_profiles_expose_exact_lineage_without_source_observations_or_store_writes() {
    for capture in [Capture::wonder("2026-05-03", "residence"), Capture::statcan("2026-05-03")] {
        let fixture = Fixture::new(vec![capture]);
        let before = fingerprint(&fixture.root);
        let (output, envelope) = fixture.read(0);
        assert_eq!(output.status.code(), Some(0));
        assert!(envelope.anchor().heads.is_empty());
        assert_eq!(envelope.anchor().freshness, AnchorFreshness::Unknown);
        assert!(envelope.claims().is_empty());
        let capture = &fixture.captures[0];
        assert_eq!(text(sources(&envelope), "artifact"), format!("native:{}", capture.digest()));
        assert_eq!(text(sources(&envelope), "archive_digest"), fixture.archive.to_hex());
        assert_eq!(sources(&envelope).get("anchor_ref"), Some(&JsonValue::Null));
        assert_eq!(text(sources(&envelope), "terms_history"), "UnchangedInRetainedHistory");
        assert_eq!(text(rights(&envelope), "lane_class"), if capture.is_wonder() { "L-SUP" } else { "L-CORE" });
        assert_eq!(text(rights(&envelope), "odbl_class"), "NotDerived");
        let node = object(rights(&envelope).get("lineage_node").unwrap());
        assert_eq!(text(node, "digest"), capture.lineage().digest().to_hex());
        assert_eq!(text(node, "transform"), capture.lineage().transform.to_hex());
        let inputs = node.get("inputs").and_then(JsonValue::as_array).unwrap();
        assert_eq!(inputs.len(), capture.inputs.len());
        for (index, (input, bytes)) in inputs.iter().zip(&capture.inputs).enumerate() {
            assert_eq!(text(object(input), "digest"), Digest32::blake3(bytes).to_hex());
            assert_eq!(text(object(input), "position"), index.to_string());
            assert_eq!(text(object(input), "role"), if index == 0 { "ValueSource" } else { "Selection" });
        }
        assert_eq!(checks(&envelope).len(), 16);
        for check in checks(&envelope).iter().map(object) {
            for flag in ["payload_checked", "release_view_verified", "execution_authorized"] {
                assert_eq!(check.get(flag), Some(&JsonValue::Bool(false)));
            }
            if capture.is_wonder() && text(check, "encoding") == "raw" {
                assert_eq!(text(check, "refusal_code"), "255");
            }
        }
        let rendered = String::from_utf8(output.stdout.clone()).unwrap();
        for canary in [SOURCE_VALUE, "9876543", "Synthetic Hidden County", "Synthetic private terms canary", "2021A000235"] {
            assert!(!rendered.contains(canary), "source material leaked: {canary}");
        }
        assert_eq!(output.stdout, fixture.read(0).0.stdout);
        assert_eq!(before, fingerprint(&fixture.root));
    }
}

#[test]
fn native_sink_checks_are_label_only_and_public_distribution_remains_closed() {
    let fixture = Fixture::new(vec![Capture::statcan("2026-05-03")]);
    let (_, envelope) = decoded(fixture.rights_command(fixture.captures[0].digest())
        .args(["--sink", "public_release"]).output().unwrap());
    assert_eq!(envelope.exit(), 0);
    assert_eq!(checks(&envelope).len(), 2);
    assert!(checks(&envelope).iter().all(|check| text(object(check), "refusal_code") == "259"));
    assert!(envelope.next_actions().iter().any(|action| action.command.verb == "why" && action.command.argv == ["259"]));
}

#[test]
fn source_vintage_and_release_order_are_separate_from_acquisition_time_and_basis() {
    let mut old = Capture::wonder("2026-05-03", "residence");
    old.manifest.fetched = DcInstant::from_secs(midnight("2026-05-08")).unwrap(); old.rebind();
    let fixture = Fixture::new(vec![old, Capture::wonder("2026-05-04", "residence"), Capture::wonder("2026-05-05", "occurrence")]);
    assert_eq!(fixture.read(0).1.exit(), 4);
    let (_, latest) = fixture.read(1);
    assert_eq!(latest.exit(), 0);
    assert_eq!(text(sources(&latest), "latest_manifest"), fixture.captures[1].digest().to_hex());
    assert_eq!(text(sources(&latest), "retained_lane_captures"), "2");
    assert_eq!(text(object(sources(&latest).get("source_clock").unwrap()), "basis"), "Residence");

    let mut old = Capture::statcan("2026-05-03");
    old.manifest.fetched = DcInstant::from_secs(midnight("2026-05-08")).unwrap(); old.rebind();
    let fixture = Fixture::new(vec![old, Capture::statcan("2026-05-04")]);
    let (_, historical) = fixture.read(0);
    assert_eq!(historical.exit(), 4);
    assert_eq!(text(sources(&historical), "freshness_state"), "Historical");
    assert_eq!(text(sources(&historical), "latest_manifest"), fixture.captures[1].digest().to_hex());
    assert_eq!(fixture.read(1).1.exit(), 0);
}

#[test]
fn statcan_freshness_uses_cube_end_at_day_45_and_day_46_even_after_recapture() {
    let mut capture = Capture::statcan("2026-05-03");
    capture.manifest.fetched = DcInstant::from_secs(midnight("2026-06-15")).unwrap(); capture.rebind();
    let fixture = Fixture::new(vec![capture]);
    for (day, exit, freshness) in [(45, 0, "Current"), (46, 4, "Stale")] {
        let (_, envelope) = decoded(fixture.rights_command(fixture.captures[0].digest())
            .env("SOURCE_DATE_EPOCH", (midnight("2026-05-02") + day * 86_400).to_string()).output().unwrap());
        assert_eq!(envelope.exit(), exit);
        assert_eq!(text(sources(&envelope), "selected_capture_freshness"), freshness);
        assert_eq!(envelope.anchor().freshness, if day == 46 { AnchorFreshness::Stale } else { AnchorFreshness::Unknown });
    }
}

#[test]
fn every_retained_input_authenticates_before_selecting_an_unaffected_capture() {
    for captures in [vec![Capture::wonder("2026-05-03", "residence"), Capture::wonder("2026-05-04", "residence")],
        vec![Capture::statcan("2026-05-03"), Capture::statcan("2026-05-04")]]
    {
        for input in 0..captures[0].inputs.len() {
            let fixture = Fixture::new(captures.clone());
            let pin = Digest32::blake3(&fixture.captures[0].inputs[input]);
            fs::write(fixture.cas(pin), b"changed original").unwrap();
            refused(fixture.read(1), 235);
        }
        let fixture = Fixture::new(captures.clone());
        fs::write(fixture.cas(fixture.captures[0].lineage().digest()), b"changed lineage").unwrap();
        refused(fixture.read(1), 235);
        let fixture = Fixture::new(captures);
        fs::write(fixture.manifest_path(fixture.captures[0].digest()), b"changed manifest").unwrap();
        refused(fixture.read(1), 235);
    }
}

#[test]
fn rehashed_native_lineage_cannot_change_roles_transform_or_odbl_class() {
    for capture in [Capture::wonder("2026-05-03", "residence"), Capture::statcan("2026-05-03")] {
        for mutation in 0..3 {
            let fixture = Fixture::new(vec![capture.clone()]);
            let mut changed = capture.clone();
            let mut node = changed.lineage();
            match mutation {
                0 => node.inputs[1].1 = InputRole::Rendering,
                1 => node.transform = Digest32::blake3(b"unadmitted synthetic transform"),
                _ => node.odbl = OdblClass::DerivativeDatabase,
            }
            changed.manifest.rights.lineage = node.digest();
            fixture.stage(&changed); fixture.blob(&node.to_canonical_bytes());
            fixture.config(&[changed.digest()]);
            refused(decoded(fixture.rights_command(changed.digest()).output().unwrap()), 251);
        }
    }
}

#[test]
fn retained_terms_drift_refuses_even_when_the_selected_capture_is_unchanged() {
    for (original, mut changed) in [(Capture::wonder("2026-05-03", "residence"), Capture::wonder("2026-05-04", "residence")),
        (Capture::statcan("2026-05-03"), Capture::statcan("2026-05-04"))]
    {
        let fixture = Fixture::new(vec![original]);
        let terms = changed.terms_index();
        changed.inputs[terms] = b"Changed synthetic terms require readmission.".to_vec(); changed.rebind();
        fixture.stage(&changed);
        fixture.config(&[fixture.captures[0].digest(), changed.digest()]);
        refused(fixture.read(0), 260);
    }
}

#[test]
fn source_validation_refusals_propagate_without_attempting_to_open_tape() {
    let fixture = Fixture::new(vec![Capture::wonder("2026-05-03", "residence")]);
    let mut invalid = fixture.captures[0].clone();
    invalid.inputs[1] = String::from_utf8(invalid.inputs[1].clone()).unwrap()
        .replace("edition = \"synthetic-rights-edition\"", "edition = \"\"").into_bytes();
    // Keep every CAS/manifest digest coherent so the parser's precise edition
    // refusal, rather than an outer hash mismatch, is exercised.
    invalid.manifest.rights.lineage = invalid.lineage().digest();
    fixture.stage(&invalid); fixture.config(&[invalid.digest()]);
    refused(decoded(fixture.rights_command(invalid.digest()).output().unwrap()), 271);

    let mut unavailable = fixture.captures[0].clone();
    unavailable.manifest.fetched = DcInstant::from_secs(midnight("2026-05-02")).unwrap(); unavailable.rebind();
    fixture.stage(&unavailable); fixture.config(&[unavailable.digest()]);
    refused(decoded(fixture.rights_command(unavailable.digest()).output().unwrap()), 221);
}

#[test]
fn future_unselected_capture_and_wrong_archive_pin_cannot_be_ignored() {
    let fixture = Fixture::new(vec![Capture::statcan("2026-05-03"), Capture::statcan("2026-05-04")]);
    refused(decoded(fixture.rights_command(fixture.captures[0].digest())
        .env("SOURCE_DATE_EPOCH", (midnight("2026-05-04") + 3600).to_string()).output().unwrap()), 251);
    let config = fs::read_to_string(fixture.root.join("demand.toml")).unwrap();
    fs::write(fixture.root.join("demand.toml"), config.replace(&fixture.archive.to_hex(),
        &Digest32::blake3(b"wrong independent archive pin").to_hex())).unwrap();
    refused(fixture.read(0), 235);
}

#[test]
fn native_vintage_actions_are_runnable_and_follow_the_displayed_page() {
    for captures in [vec![Capture::wonder("2026-05-03", "residence"), Capture::wonder("2026-05-04", "residence")],
        vec![Capture::statcan("2026-05-03"), Capture::statcan("2026-05-04")]]
    {
        let fixture = Fixture::new(captures);
        let (_, page) = decoded(fixture.command(&["demand", "vintage", "list", "--limit", "1", "--json"]).output().unwrap());
        assert_eq!(page.next_actions()[0].command.verb, "demand vintage list");
        let action = page.next_actions().iter().find(|action| action.command.verb == "data rights show").unwrap();
        let args: Vec<_> = action.command.verb.split(' ').chain(action.command.argv.iter().map(String::as_str)).collect();
        let (_, envelope) = decoded(fixture.command(&args).output().unwrap());
        assert_eq!(text(sources(&envelope), "artifact"), format!("native:{}", fixture.captures[0].digest()));
        assert_eq!(envelope.exit(), 4, "first displayed capture is historical");
        let continuation = &page.next_actions()[0].command;
        let args: Vec<_> = continuation.verb.split(' ').chain(continuation.argv.iter().map(String::as_str)).collect();
        let (_, page) = decoded(fixture.command(&args).output().unwrap());
        let action = page.next_actions().iter().find(|action| action.command.verb == "data rights show").unwrap();
        let args: Vec<_> = action.command.verb.split(' ').chain(action.command.argv.iter().map(String::as_str)).collect();
        let (_, envelope) = decoded(fixture.command(&args).output().unwrap());
        assert_eq!(text(sources(&envelope), "artifact"), format!("native:{}", fixture.captures[1].digest()));
        assert_eq!(envelope.exit(), 0);
    }
}

#[test]
fn native_vintage_pages_link_the_first_visible_manifest_in_both_profiles() {
    let registry = fdcare_cli::verbs::VerbRegistry::embedded_m0();
    let row = registry.active_by_id("verb-demand-vintage-list").unwrap();
    let example = row
        .examples
        .iter()
        .find(|cmd| cmd.as_str() == "fdcare demand vintage list --json")
        .expect("documented native entry point must remain registered");
    let args: Vec<_> = example.split_whitespace().skip(1).collect();
    for wonder in [true, false] {
        let captures = ["2026-05-03", "2026-05-04", "2026-05-05", "2026-05-06"]
            .map(|date| {
                if wonder {
                    Capture::wonder(date, "residence")
                } else {
                    Capture::statcan(date)
                }
            })
            .to_vec();
        let fixture = Fixture::new(captures);
        let before = fingerprint(&fixture.root);
        let follow = |page: &Envelope, verb: &str| {
            let mut links = page
                .next_actions()
                .iter()
                .filter(|a| a.command.verb == verb);
            let command = &links.next().expect("missing page action").command;
            assert!(links.next().is_none());
            assert_eq!(command.program, "fdcare");
            let output = fixture
                .command(&[])
                .env_remove("FDCARE_WORLD")
                .args(command.verb.split_whitespace())
                .args(&command.argv)
                .output()
                .unwrap();
            decoded(output).1
        };
        let check = |page: &Envelope, start: usize, count: usize| {
            assert_eq!(page.exit(), 0);
            let world = page.world().unwrap();
            assert_eq!(world.tenant.as_deref(), Some(TENANT));
            assert_eq!(world.instance, "W-native-rights");
            let demand = object(page.data().get("demand").unwrap());
            assert_eq!(text(demand, "archive_digest"), fixture.archive.to_hex());
            let rows = demand.get("rows").and_then(JsonValue::as_array).unwrap();
            assert_eq!(rows.len(), count);
            for (i, row) in rows.iter().enumerate() {
                let capture = if wonder {
                    object(object(row).get("capture").unwrap())
                } else {
                    object(row)
                };
                assert_eq!(
                    text(capture, "manifest"),
                    fixture.captures[start + i].digest().to_hex()
                );
            }
            let rights_page = follow(page, "data rights show");
            assert_eq!(rights_page.exit(), 4, "first of several is historical");
            assert_eq!(rights_page.world(), page.world());
            let source = sources(&rights_page);
            assert_eq!(
                text(source, "artifact"),
                format!("native:{}", fixture.captures[start].digest())
            );
            for key in ["archive_digest", "world_data_digest", "observed_at"] {
                assert_eq!(text(source, key), text(demand, key));
            }
        };
        let (_, full) = decoded(fixture.command(&args).output().unwrap());
        check(&full, 0, 4);
        let (_, first) = decoded(
            fixture
                .command(&args)
                .args(["--limit", "2"])
                .output()
                .unwrap(),
        );
        assert_eq!(first.next_actions()[0].command.verb, row.name);
        check(&first, 0, 2);
        let last = follow(&first, &row.name);
        check(&last, 2, 2);
        assert!(
            last.next_actions()
                .iter()
                .all(|a| a.command.verb != row.name)
        );
        if wonder {
            let (_, missing) = decoded(
                fixture
                    .command(&args)
                    .args(["--source", "wonder-provisional-occurrence"])
                    .output()
                    .unwrap(),
            );
            assert_eq!(missing.exit(), 4);
            let demand = object(missing.data().get("demand").unwrap());
            assert_eq!(text(demand, "selection_state"), "Missing");
            assert!(
                demand
                    .get("rows")
                    .and_then(JsonValue::as_array)
                    .unwrap()
                    .is_empty()
            );
            assert!(missing.claims().is_empty());
            assert!(missing.next_actions().is_empty());
        }
        assert_eq!(fingerprint(&fixture.root), before);
    }
}

/// Runs the listing and then each command that a document shows for a native capture, with the digest
/// the listing gave in place of the placeholder. Returns how many there were.
fn follow_document(fixture: &Fixture, markdown: &str) -> Result<usize, String> {
    let shown = documented::examples(markdown, &BTreeSet::from(["data", "demand"]));
    let listing = ["demand", "vintage", "list"];
    if !shown.iter().any(|example| example.args.iter().take(3).eq(listing)) {
        return Err("the document does not show the listing".to_owned());
    }
    let (_, page) = decoded(fixture.command(&listing).arg("--json").output().unwrap());
    let offered = page
        .next_actions()
        .iter()
        .find(|action| action.command.verb == "data rights show")
        .and_then(|action| action.command.argv.iter().find(|arg| arg.starts_with("native:")))
        .ok_or("the listing offers no native capture")?;
    let digest = offered.trim_start_matches("native:");
    let mut followed = 0;
    for example in &shown {
        if !example.args.iter().any(|arg| arg.contains("<manifest-digest>")) {
            continue;
        }
        let args: Vec<String> = example
            .args
            .iter()
            .map(|arg| if arg == "S" { "public_release".to_owned() } else { arg.replace("<manifest-digest>", digest) })
            .collect();
        if !args.contains(offered) {
            return Err(format!("line {}: not the listed {offered}: {args:?}", example.line));
        }
        let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
        if !args.contains(&"--json") {
            args.push("--json");
        }
        let (_, envelope) = decoded(fixture.command(&args).output().unwrap());
        if envelope.exit() != 0 || text(sources(&envelope), "artifact") != offered.as_str() {
            return Err(format!("line {}: {args:?} left with {}", example.line, envelope.exit()));
        }
        followed += 1;
    }
    Ok(followed)
}

#[test]
fn the_documented_native_commands_show_the_listed_capture() {
    const README: &str = include_str!("../../../README.md");
    const CONTRACT: &str = include_str!("../CONTRACT.md");
    for capture in [Capture::wonder("2026-05-03", "residence"), Capture::statcan("2026-05-03")] {
        let fixture = Fixture::new(vec![capture]);
        assert_eq!(follow_document(&fixture, README), Ok(2));
        assert_eq!(follow_document(&fixture, CONTRACT), Ok(1));
        // A copy that links a Tape capture instead, and one without the listing.
        let linked = README.replace("native:<manifest-digest>", "tape:<manifest-digest>");
        assert!(follow_document(&fixture, &linked).unwrap_err().contains("not the listed"));
        let unlisted = README.replace("demand vintage list", "demand vintages");
        assert!(follow_document(&fixture, &unlisted).is_err());
    }
}

#[test]
fn native_selector_profile_world_and_trace_boundaries_are_explicit() {
    let fixture = Fixture::new(vec![Capture::statcan("2026-05-03")]);
    let pin = fixture.captures[0].digest();
    refused(decoded(fixture.rights_command(Digest32::blake3(b"absent native capture")).output().unwrap()), 235);
    for artifact in [pin.to_hex(), format!("native:{}", pin.to_hex().to_uppercase()), format!("native:{}", "0".repeat(64))] {
        refused(decoded(fixture.command(&["data", "rights", "show", "--artifact", &artifact, "--json"]).output().unwrap()), 346);
    }
    refused(decoded(fixture.rights_command(pin).args(["--artifact", &format!("native:{pin}")]).output().unwrap()), 346);
    refused(decoded(fixture.rights_command(pin).env_remove("FDCARE_DEMAND_CONFIG").output().unwrap()), 346);
    refused(decoded(fixture.rights_command(pin).args(["--world", SHADOW]).output().unwrap()), 524);
    refused(decoded(fixture.rights_command(pin).args(["--world", OTHER_WORLD]).output().unwrap()), 308);
    refused(decoded(fixture.rights_command(pin).args(["--world", "real:W-native-rights"]).output().unwrap()), 325);
    let (_, original) = fixture.read(0);
    let (_, other_tenant) = decoded(fixture.rights_command(pin).env("FDCARE_TENANT", "other-native-reader").output().unwrap());
    assert_ne!(text(sources(&original), "lane_isolation_digest"), text(sources(&other_tenant), "lane_isolation_digest"));
    let trace = fixture.root.join("trace.jsonl");
    let (_, envelope) = decoded(fixture.rights_command(pin).env("FDCARE_TRACE_LOG", &trace).output().unwrap());
    assert_eq!(envelope.exit(), 0);
    let trace = fs::read_to_string(trace).unwrap();
    assert!(trace.contains("native_data_rights_read"));
    assert!(!trace.contains(SOURCE_VALUE));
    assert!(!trace.contains("Synthetic private terms"));
    assert!(!trace.contains(&fixture.root.display().to_string()));
    let config = fs::read_to_string(fixture.root.join("demand.toml")).unwrap();
    fs::write(fixture.root.join("demand.toml"), config.replace("fdcare.native-statcan-read/1", "fdcare.demand-read/1")).unwrap();
    refused(fixture.read(0), 346);
}
