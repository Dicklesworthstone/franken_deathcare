//! Synthetic capture fixtures exercise the real native archive and original
//! durable CAS layout. No fixture represents a live capture or source witness.

use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Sha256;
use fdcare_core::rights::source_manifest::{CaptureStatus, wire::parse_civil_date_iso};
use fdcare_core::rights::{AccessState, FreshnessState, LicenceLane, SourceEditionId, SourceRights};

use super::*;
use super::super::{CliEnv, demand_source::MAX_INPUT_BYTES};

const WORLD: &str = "sim:W-native-loader";
const CONFIG_SCHEMA: &str = "fdcare.native-demand-read/1";
static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn configuration(bytes: &[u8], world: &str) -> Result<Configuration, ReadError> {
    demand_source::configuration(bytes, world)?.require(DemandReadProfile::NativeWonder)
}

fn load_configured(env: &CliEnv, at: DcInstant) -> Result<LoadedNativeArchive, ReadError> {
    load(demand_source::select(env, WORLD)?, at)
}

fn root() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!("native-demand-source-{}-{}", std::process::id(), NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir_all(&root).unwrap();
    fs::canonicalize(root).unwrap()
}

fn config_text(root: &Path, archive: Digest32, manifests: &[Digest32]) -> String {
    let pins = manifests.iter().map(|pin| format!("\"{pin}\"")).collect::<Vec<_>>().join(", ");
    format!(
        "schema = \"{CONFIG_SCHEMA}\"\nworld = \"{WORLD}\"\ningest_root = \"{}\"\narchive_digest = \"{archive}\"\nmanifests = [{pins}]\n",
        root.display(),
    )
}

fn environment(root: &Path, text: &str) -> CliEnv {
    let path = root.join("native-demand.toml");
    fs::write(&path, text).unwrap();
    CliEnv::from_lookup(|key| {
        (key == "FDCARE_DEMAND_CONFIG").then(|| path.clone().into_os_string())
    })
}

fn node(pins: [Digest32; 5]) -> LineageNode {
    LineageNode {
        inputs: pins.into_iter().zip([
            InputRole::ValueSource,
            InputRole::Selection,
            InputRole::Selection,
            InputRole::Selection,
            InputRole::Selection,
        ]).collect(),
        transform: Digest32::blake3(b"fdcare:wonder-native-capture:v1\0"),
        odbl: OdblClass::NotDerived,
    }
}

struct Capture {
    manifest: SourceManifest,
    originals: [Vec<u8>; 5],
}

impl Capture {
    fn new(vintage: &str, deaths: &str) -> Self {
        let data = format!(
            "County\tCounty Code\tMonth\tMonth Code\tDeaths\tPopulation\tCrude Rate\nSynthetic County\t01001\t2026-01\t2026-01\t{deaths}\t100000\tUnreliable\n---\nQuery Parameters:\nGroup By: County; Month\nAge: All Ages\nSex: All\nCause: All Causes\n"
        ).into_bytes();
        let counties = b"01001\n01003\n".to_vec();
        let terms = b"Synthetic native loader test terms, not a live source capture".to_vec();
        let date = parse_civil_date_iso(vintage, None).unwrap();
        let mut fixture = Self {
            manifest: SourceManifest {
                wire_version: ManifestVersion::V2,
                resolver: None,
                source_id: "1.02".into(),
                tape_lane: "wonder-provisional-residence".into(),
                domain: "us-native-mortality-observation".into(),
                lane: LicenceLane::WonderSuppressed,
                pull_date_utc: date,
                fetched: DcInstant::from_secs(date.to_unix_days() * 86_400 + 43_200).unwrap(),
                data_vintage: vintage.into(),
                pop_vintage: Some("PEP-2025".into()),
                cas_blake3: ZERO,
                content_sha256: Sha256::digest(&data),
                terms_sha256: Sha256::digest(&terms),
                rights: SourceRights::wonder_suppressed(ZERO, Digest32::blake3(&terms), "NCHS-9"),
                edition: Some(SourceEditionId::new("1.02", "synthetic-native-2026").unwrap()),
                access: AccessState::OperatorControlled,
                acquisition: None,
                pii_stripped_attestation: None,
                freshness: FreshnessState::Current,
                capture_status: CaptureStatus::OperatorProvided { byte_len: data.len() as u64 },
            },
            originals: [data, Vec::new(), counties, terms, ADMISSION_SOURCES.to_vec()],
        };
        fixture.rebind();
        fixture
    }

    fn rebind(&mut self) {
        self.originals[1] = format!(
            "basis = \"residence\"\nedition = \"synthetic-native-2026\"\ndata_vintage = \"{}\"\npop_vintage = \"PEP-2025\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
            self.manifest.data_vintage, Sha256::digest(&self.originals[3]), Sha256::digest(&self.originals[2]),
        ).into_bytes();
        let pins = self.pins();
        let lineage = node(pins).digest();
        let mut declaration = b"fdcare:mortality:operator-pii-declaration:v1\0".to_vec();
        declaration.extend_from_slice(lineage.as_bytes());
        self.manifest.cas_blake3 = pins[0];
        self.manifest.content_sha256 = Sha256::digest(&self.originals[0]);
        self.manifest.terms_sha256 = Sha256::digest(&self.originals[3]);
        self.manifest.rights = SourceRights::wonder_suppressed(lineage, pins[3], "NCHS-9");
        self.manifest.pii_stripped_attestation = Some(Digest32::blake3(&declaration));
        self.manifest.capture_status = CaptureStatus::OperatorProvided { byte_len: self.originals[0].len() as u64 };
    }

    fn pins(&self) -> [Digest32; 5] {
        std::array::from_fn(|index| Digest32::blake3(&self.originals[index]))
    }

    fn bytes(&self) -> Vec<u8> {
        format!("{}\n", self.manifest.to_canonical_json()).into_bytes()
    }

    fn pin(&self) -> Digest32 {
        Digest32::blake3(&self.bytes())
    }

    fn input<'a>(&'a self, manifest: &'a [u8]) -> NativeWonderInput<'a> {
        NativeWonderInput {
            manifest,
            data: &self.originals[0],
            metadata: &self.originals[1],
            counties: &self.originals[2],
            terms: &self.originals[3],
            source_registry: &self.originals[4],
        }
    }

    fn persist(&self, root: &Path) {
        write_manifest(root, self.pin(), &self.bytes());
        write_cas(root, self.manifest.rights.lineage, &node(self.pins()).to_canonical_bytes());
        for (pin, bytes) in self.pins().into_iter().zip(&self.originals) {
            write_cas(root, pin, bytes);
        }
    }
}

fn write_manifest(root: &Path, pin: Digest32, bytes: &[u8]) {
    let directory = root.join("manifests").join("1.02");
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join(format!("{pin}.jsonl")), bytes).unwrap();
}

fn write_cas(root: &Path, pin: Digest32, bytes: &[u8]) {
    let path = cas_path(root, pin);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn replay(captures: &[&Capture]) -> Digest32 {
    let mut archive = NativeWonderArchive::new(ADMISSION_SOURCES).unwrap();
    for capture in captures {
        archive.import(capture.pin(), capture.input(&capture.bytes())).unwrap();
    }
    archive.replay_digest()
}

fn at() -> DcInstant {
    let date = parse_civil_date_iso("2026-12-01", None).unwrap();
    DcInstant::from_secs(date.to_unix_days() * 86_400).unwrap()
}

#[test]
fn exact_config_rejects_overrides_ambiguous_pins_and_wrong_world() {
    let pins = [Digest32::blake3(b"first"), Digest32::blake3(b"second")];
    let text = config_text(Path::new("/operator/captures"), Digest32::blake3(b"archive"), &pins);
    let parsed = configuration(text.as_bytes(), WORLD).unwrap();
    assert_eq!(parsed.manifests.len(), 2);
    assert_eq!(configuration(text.as_bytes(), "sim:another").err().unwrap().0, 308);
    for invalid in [
        text.replace(CONFIG_SCHEMA, "fdcare.demand-read/1"),
        text.replace(&pins[0].to_hex(), &pins[0].to_hex().to_uppercase()),
        text.replace(&pins[0].to_hex(), &ZERO.to_hex()),
        text.replace(&pins[1].to_hex(), &pins[0].to_hex()),
        text.replace(&format!("\"{}\", \"{}\"", pins[0], pins[1]), ""),
        format!("{text}admission_registry = \"/override/sources.toml\"\n"),
        format!("{text}schema = \"{CONFIG_SCHEMA}\"\n"),
    ] {
        assert_eq!(configuration(invalid.as_bytes(), WORLD).err().unwrap().0, 251);
    }
    assert_eq!(configuration(text.replace("/operator/captures", "../captures").as_bytes(), WORLD).err().unwrap().0, 346);
}

#[test]
fn profile_dispatch_keeps_aggregate_and_native_inputs_distinct() {
    let root = root();
    let native = config_text(&root, Digest32::blake3(b"archive"), &[Digest32::blake3(b"capture")]);
    for (text, expected) in [
        (native.clone(), demand_source::DemandReadProfile::NativeWonder),
        (native.replace(CONFIG_SCHEMA, "fdcare.demand-read/1"), demand_source::DemandReadProfile::Aggregate),
        (native.replace(CONFIG_SCHEMA, "fdcare.native-statcan-read/1"), demand_source::DemandReadProfile::NativeStatCan),
    ] {
        let env = environment(&root, &text);
        let selected = demand_source::select(&env, WORLD).unwrap();
        assert_eq!(selected.profile(), expected);
        if expected != DemandReadProfile::NativeWonder {
            assert_eq!(load(selected, at()).err().unwrap().0, 251);
        }
    }
    let env = environment(&root, &native.replace(CONFIG_SCHEMA, "unknown"));
    assert_eq!(demand_source::select(&env, WORLD).err().unwrap().0, 251);
}

#[test]
fn replacing_the_configuration_only_changes_the_next_request() {
    let first_root = root();
    let second_root = root();
    let first = Capture::new("2026-10-01", "12");
    let second = Capture::new("2026-11-01", "15");
    first.persist(&first_root);
    second.persist(&second_root);
    let before = replay(&[&first]);
    let after = replay(&[&second]);
    assert_ne!(before, after);
    let env = environment(&first_root, &config_text(&first_root, before, &[first.pin()]));
    let selected = demand_source::select(&env, WORLD).unwrap();
    assert_eq!(selected.profile(), DemandReadProfile::NativeWonder);
    let _replacement = environment(&first_root, &config_text(&second_root, after, &[second.pin()]));
    let current = load(selected, at()).unwrap();
    assert_eq!(current.archive.replay_digest(), before);
    assert_eq!(current.archive.manifest_index(), [first.pin()]);
    let next = load_configured(&env, at()).unwrap();
    assert_eq!(next.archive.replay_digest(), after);
    assert_eq!(next.archive.manifest_index(), [second.pin()]);
}

#[test]
fn lineage_requires_exact_order_roles_transform_class_and_canonical_bytes() {
    let pins = std::array::from_fn(|index| Digest32::blake3(&[index as u8]));
    let expected = node(pins);
    let bytes = expected.to_canonical_bytes();
    assert_eq!(lineage_inputs(&bytes, pins[0]).unwrap(), pins);
    assert_eq!(LineageNode::decode_canonical(&bytes).unwrap().to_canonical_bytes(), bytes);
    let mut mutations = Vec::new();
    let mut changed = expected.clone();
    changed.inputs.swap(0, 1);
    mutations.push(changed);
    let mut changed = expected.clone();
    changed.inputs[1].1 = InputRole::ValueSource;
    mutations.push(changed);
    let mut changed = expected.clone();
    changed.inputs.pop();
    mutations.push(changed);
    let mut changed = expected.clone();
    changed.inputs.push((pins[0], InputRole::Selection));
    mutations.push(changed);
    let mut changed = expected.clone();
    changed.transform = Digest32::blake3(b"another transform");
    mutations.push(changed);
    let mut changed = expected;
    changed.odbl = OdblClass::CollectiveComponent;
    mutations.push(changed);
    for changed in mutations {
        assert_eq!(lineage_inputs(&changed.to_canonical_bytes(), pins[0]).err().unwrap().0, 251);
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    for invalid in [&trailing[..], &bytes[..bytes.len() - 1]] {
        assert_eq!(lineage_inputs(invalid, pins[0]).err().unwrap().0, 251);
    }
    assert_eq!(lineage_inputs(&bytes, pins[1]).err().unwrap().0, 251);
}

#[test]
fn loader_replays_original_inputs_and_binds_compiled_admission_for_the_whole_set() {
    let root = root();
    let first = Capture::new("2026-10-01", "12");
    let second = Capture::new("2026-11-01", "15");
    first.persist(&root);
    second.persist(&root);
    let expected = replay(&[&first, &second]);
    let env = environment(&root, &config_text(&root, expected, &[second.pin(), first.pin()]));
    let loaded = load_configured(&env, at()).unwrap();
    assert_eq!(loaded.archive.replay_digest(), expected);
    assert_eq!(loaded.archive.manifest_index(), [first.pin(), second.pin()]);
    assert_eq!(loaded.admission_registry, Digest32::blake3(ADMISSION_SOURCES));
    for capture in [&first, &second] {
        assert_eq!(loaded.captures[&capture.pin()], NativeCaptureInputs {
            lineage: capture.manifest.rights.lineage,
            inputs: capture.pins(),
        });
        assert_eq!(loaded.archive.snapshot(capture.pin()).unwrap().manifest(), &capture.manifest);
    }
    let expected_bytes = ADMISSION_SOURCES.len() + [&first, &second].into_iter().map(|capture| {
        capture.bytes().len() + node(capture.pins()).to_canonical_bytes().len()
            + capture.originals.iter().map(Vec::len).sum::<usize>()
    }).sum::<usize>();
    assert_eq!(loaded.verified_bytes, expected_bytes);
    let env = environment(&root, &config_text(&root, expected, &[first.pin()]));
    assert_eq!(load_configured(&env, at()).err().unwrap().0, 235);
}

#[test]
fn loader_authenticates_manifest_lineage_and_every_original_cas_input() {
    let capture = Capture::new("2026-11-01", "12");
    let expected = replay(&[&capture]);
    for changed in 0..7 {
        let root = root();
        capture.persist(&root);
        if changed == 0 {
            write_manifest(&root, capture.pin(), b"tampered manifest\n");
        } else if changed == 1 {
            write_cas(&root, capture.manifest.rights.lineage, b"tampered lineage");
        } else {
            write_cas(&root, capture.pins()[changed - 2], b"tampered original input");
        }
        let env = environment(&root, &config_text(&root, expected, &[capture.pin()]));
        assert_eq!(load_configured(&env, at()).err().unwrap().0, 235, "input {changed}");
    }
}

#[test]
fn missing_inputs_noncanonical_manifests_and_future_captures_refuse() {
    let root = root();
    let capture = Capture::new("2026-11-01", "12");
    let expected = replay(&[&capture]);
    let env = environment(&root, &config_text(&root, expected, &[capture.pin()]));
    assert_eq!(load_configured(&env, at()).err().unwrap().0, 250);
    write_manifest(&root, capture.pin(), &capture.bytes());
    assert_eq!(load_configured(&env, at()).err().unwrap().0, 250);
    capture.persist(&root);
    let before = DcInstant::from_micros(capture.manifest.fetched.as_micros() - 1);
    assert_eq!(load_configured(&env, before).err().unwrap().0, 251);
    let no_newline = capture.manifest.to_canonical_json().into_bytes();
    let pin = Digest32::blake3(&no_newline);
    write_manifest(&root, pin, &no_newline);
    let env = environment(&root, &config_text(&root, expected, &[pin]));
    assert_eq!(load_configured(&env, at()).err().unwrap().0, 251);
}

#[test]
fn loader_preserves_source_identity_and_terms_drift_refusals() {
    let root = root();
    let mut changed = Capture::new("2026-11-01", "12");
    changed.originals[4] = String::from_utf8(changed.originals[4].clone()).unwrap()
        .replace("publisher = \"CDC NCHS\"", "publisher = \"Different Publisher\"").into_bytes();
    changed.rebind();
    changed.persist(&root);
    let env = environment(&root, &config_text(&root, Digest32::blake3(b"invalid archive"), &[changed.pin()]));
    assert_eq!(load_configured(&env, at()).err().unwrap().0, 250);

    let first = Capture::new("2026-10-01", "12");
    let mut second = Capture::new("2026-11-01", "15");
    second.originals[3].extend_from_slice(b"; changed terms");
    second.rebind();
    first.persist(&root);
    second.persist(&root);
    let env = environment(&root, &config_text(&root, Digest32::blake3(b"invalid archive"), &[first.pin(), second.pin()]));
    assert_eq!(load_configured(&env, at()).err().unwrap().0, 260);
}

#[test]
fn byte_budget_is_checked_before_reading_or_creating_anything() {
    let root = root();
    let file = root.join("bounded-input");
    fs::write(&file, b"12345").unwrap();
    let mut total = MAX_INPUT_BYTES - 4;
    assert_eq!(read_counted(&file, 100, &mut total).err().unwrap().0, 251);
    assert_eq!(total, MAX_INPUT_BYTES - 4);
    assert_eq!(fs::read(&file).unwrap(), b"12345");
    let absent = root.join("not-created").join("cas");
    assert_eq!(read_counted(&absent, 10, &mut total).err().unwrap().0, 250);
    assert!(!root.join("not-created").exists());
}

#[cfg(unix)]
#[test]
fn symlinked_cas_inputs_are_refused_without_following_them() {
    use std::os::unix::fs::symlink;

    let root = root();
    let original = root.join("original");
    let link = root.join("link");
    fs::write(&original, b"retained bytes").unwrap();
    symlink(&original, &link).unwrap();
    let mut total = 0;
    assert_eq!(read_counted(&link, 100, &mut total).err().unwrap().0, 251);
    assert_eq!(total, 0);
    assert_eq!(fs::read(original).unwrap(), b"retained bytes");
}
