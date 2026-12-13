//! Exercise native demand revisions through the actual binary and the retained
//! wonder-snapshot layout. Synthetic source documents are not live captures,
//! release authority, witnesses, or eligible forecasts.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use fdcare_claim::claim::Color;
use fdcare_claim::lift::epistemic::{EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_cli::envelope::{
    AnchorFreshness, Envelope, EnvelopeClaimRepr, JsonObject, JsonValue, VerifyOptions,
};
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::native_wonder::{WonderBasis, WonderMetadata, parse_export};
use fdcare_core::rights::source_manifest::{
    CaptureStatus, ManifestVersion, SourceManifest, wire::parse_civil_date_iso,
};
use fdcare_core::rights::{
    AccessState, FreshnessState, InputRole, LicenceLane, LineageNode, OdblClass,
    SourceEditionId, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::demand::{
    DemandSource, NativeCellKey, NativeDemandSeries, NativeWonderArchive, NativeWonderInput,
};

const WORLD: &str = "sim:W-native-demand";
const LANE: &str = "wonder-provisional-residence";
const EDITION: &str = "synthetic-native-2026-02";
const REGISTRY: &[u8] = include_bytes!("../../../registries/sources.toml");
const HEADER: &str = "County\tCounty Code\tMonth\tMonth Code\tDeaths\tPopulation\tCrude Rate\n";
const QUERY: &str =
    "---\nQuery Parameters:\nGroup By: County; Month\nAge: All Ages\nSex: All\nCause: All Causes\n";

#[derive(Clone)]
struct Capture {
    manifest: SourceManifest,
    data: Vec<u8>,
    metadata: Vec<u8>,
    counties: Vec<u8>,
    terms: Vec<u8>,
    registry: Vec<u8>,
}

impl Capture {
    fn new(vintage: &str, rows: &[(&str, &str, &str)]) -> Self {
        let mut counties: BTreeSet<_> = rows.iter().map(|row| row.0).collect();
        // Every fixture shares the same declared support for these counties,
        // including cells absent from one individual source release.
        counties.extend(["01001", "01003", "01005", "01007", "01009"]);
        let counties = format!("{}\n", counties.into_iter().collect::<Vec<_>>().join("\n")).into_bytes();
        let terms = b"Synthetic native WONDER CLI-test terms, not a live capture".to_vec();
        let mut data = HEADER.to_owned();
        for (county, month, count) in rows {
            let rate = if *count == "Suppressed" { "Suppressed" } else { "Unreliable" };
            data.push_str(&format!(
                "Synthetic County\t{county}\t{month}\t{month}\t{count}\t100000\t{rate}\n"
            ));
        }
        data.push_str(QUERY);
        let data = data.into_bytes();
        let metadata = format!(
            "basis = \"residence\"\nedition = \"{EDITION}\"\ndata_vintage = \"{vintage}\"\npop_vintage = \"PEP-2025\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
            Sha256::digest(&terms), Sha256::digest(&counties),
        ).into_bytes();
        let fetched = DcInstant::from_secs(date(vintage).to_unix_days() * 86_400 + 43_200).unwrap();
        let mut capture = Self {
            manifest: SourceManifest {
                wire_version: ManifestVersion::V2,
                resolver: None,
                source_id: "1.02".into(),
                tape_lane: LANE.into(),
                domain: "us-native-mortality-observation".into(),
                lane: LicenceLane::WonderSuppressed,
                pull_date_utc: date(vintage),
                fetched,
                data_vintage: vintage.into(),
                pop_vintage: Some("PEP-2025".into()),
                cas_blake3: Digest32::blake3(&data),
                content_sha256: Sha256::digest(&data),
                terms_sha256: Sha256::digest(&terms),
                rights: SourceRights::wonder_suppressed(
                    Digest32::blake3(b"pending"), Digest32::blake3(&terms), "NCHS-9",
                ),
                edition: Some(SourceEditionId::new("1.02", EDITION).unwrap()),
                access: AccessState::OperatorControlled,
                acquisition: None,
                pii_stripped_attestation: None,
                freshness: FreshnessState::Current,
                capture_status: CaptureStatus::OperatorProvided { byte_len: data.len() as u64 },
            },
            data,
            metadata,
            counties,
            terms,
            registry: REGISTRY.to_vec(),
        };
        capture.rebind();
        capture
    }

    fn parts(&self) -> [&[u8]; 5] {
        [&self.data, &self.metadata, &self.counties, &self.terms, &self.registry]
    }

    fn lineage(&self) -> LineageNode {
        LineageNode {
            inputs: self.parts().map(Digest32::blake3).into_iter().zip([
                InputRole::ValueSource, InputRole::Selection, InputRole::Selection,
                InputRole::Selection, InputRole::Selection,
            ]).collect(),
            transform: Digest32::blake3(b"fdcare:wonder-native-capture:v1\0"),
            odbl: OdblClass::NotDerived,
        }
    }

    fn rebind(&mut self) {
        let old = WonderMetadata::from_toml(&self.metadata).unwrap();
        let basis = match old.basis {
            WonderBasis::Residence => "residence",
            WonderBasis::Occurrence => "occurrence",
        };
        self.metadata = format!(
            "basis = \"{basis}\"\nedition = \"{}\"\ndata_vintage = \"{}\"\npop_vintage = \"{}\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
            old.edition, old.data_vintage, old.population_vintage,
            Sha256::digest(&self.terms), Sha256::digest(&self.counties),
        ).into_bytes();
        let metadata = WonderMetadata::from_toml(&self.metadata).unwrap();
        let lineage = self.lineage().digest();
        let mut declaration = b"fdcare:mortality:operator-pii-declaration:v1\0".to_vec();
        declaration.extend_from_slice(lineage.as_bytes());
        self.manifest.tape_lane = metadata.basis.lane().into();
        self.manifest.data_vintage = metadata.data_vintage.to_string();
        self.manifest.pop_vintage = Some(metadata.population_vintage);
        self.manifest.cas_blake3 = Digest32::blake3(&self.data);
        self.manifest.content_sha256 = Sha256::digest(&self.data);
        self.manifest.terms_sha256 = metadata.terms_sha256;
        self.manifest.rights = SourceRights::wonder_suppressed(
            lineage, Digest32::blake3(&self.terms), "NCHS-9",
        );
        self.manifest.edition = Some(SourceEditionId::new("1.02", metadata.edition).unwrap());
        self.manifest.pii_stripped_attestation = Some(Digest32::blake3(&declaration));
        self.manifest.capture_status = CaptureStatus::OperatorProvided { byte_len: self.data.len() as u64 };
    }

    fn replace_metadata(&mut self, from: &str, to: &str) {
        self.metadata = std::str::from_utf8(&self.metadata).unwrap().replace(from, to).into_bytes();
        self.rebind();
    }

    fn bytes(&self) -> Vec<u8> { format!("{}\n", self.manifest.to_canonical_json()).into_bytes() }
    fn digest(&self) -> Digest32 { Digest32::blake3(&self.bytes()) }

    fn import(&self, archive: &mut NativeWonderArchive) {
        archive.import(self.digest(), NativeWonderInput {
            manifest: &self.bytes(), data: &self.data, metadata: &self.metadata,
            counties: &self.counties, terms: &self.terms, source_registry: &self.registry,
        }).unwrap();
    }

    fn series(&self, county: &str, month: &str) -> NativeDemandSeries {
        let metadata = WonderMetadata::from_toml(&self.metadata).unwrap();
        let batch = parse_export(&self.data, metadata.clone(), &self.counties, &self.terms).unwrap();
        NativeDemandSeries {
            source: match metadata.basis {
                WonderBasis::Residence => DemandSource::WonderProvisionalResidence,
                WonderBasis::Occurrence => DemandSource::WonderProvisionalOccurrence,
            },
            cell: NativeCellKey { county_fips: county.into(), month: month.into() },
            query_support: batch.query_support_digest().unwrap(),
            county_catalog_sha256: metadata.county_catalog_sha256,
            population_vintage: metadata.population_vintage,
            edition: metadata.edition,
        }
    }
}

struct Fixture {
    root: PathBuf,
    captures: Vec<Capture>,
    archive: Digest32,
}

impl Fixture {
    fn new(captures: Vec<Capture>) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp").join(format!(
            "demand-native-reads-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
        ));
        fs::create_dir_all(root.join("captures/manifests/1.02")).unwrap();
        fs::create_dir_all(root.join("captures/cas/blake3")).unwrap();
        let root = root.canonicalize().unwrap();
        let mut archive = NativeWonderArchive::new(REGISTRY).unwrap();
        for capture in &captures { capture.import(&mut archive); }
        let fixture = Self { root, captures, archive: archive.replay_digest() };
        for capture in &fixture.captures { fixture.stage_capture(capture); }
        fixture.write_world(Digest32::blake3(b"synthetic native demand world"));
        fixture.write_config(&fixture.captures.iter().map(Capture::digest).collect::<Vec<_>>());
        fixture
    }

    fn cas_path(&self, pin: Digest32) -> PathBuf {
        let hex = pin.to_hex();
        self.root.join("captures/cas/blake3").join(&hex[..2]).join(hex)
    }

    fn stage_blob(&self, bytes: &[u8]) {
        let path = self.cas_path(Digest32::blake3(bytes));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn manifest_path(&self, pin: Digest32) -> PathBuf {
        self.root.join("captures/manifests/1.02").join(format!("{pin}.jsonl"))
    }

    fn stage_manifest(&self, bytes: &[u8]) -> Digest32 {
        let pin = Digest32::blake3(bytes);
        fs::write(self.manifest_path(pin), bytes).unwrap();
        pin
    }

    fn stage_capture(&self, capture: &Capture) {
        for bytes in capture.parts() { self.stage_blob(bytes); }
        self.stage_blob(&capture.lineage().to_canonical_bytes());
        self.stage_manifest(&capture.bytes());
    }

    fn write_world(&self, pin: Digest32) {
        let catalog = WorldCatalog::new(vec![
            WorldDescriptor::new(WorldSelector::parse(WORLD).unwrap(), pin).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("shadow:W-native-demand").unwrap(), pin).unwrap(),
        ]).unwrap();
        fs::write(self.root.join("worlds.toml"), catalog.to_toml()).unwrap();
    }

    fn write_config(&self, pins: &[Digest32]) {
        let pins = pins.iter().map(|pin| format!("\"{pin}\"")).collect::<Vec<_>>().join(",");
        fs::write(self.root.join("demand.toml"), format!(
            "schema = \"fdcare.native-demand-read/1\"\nworld = \"{WORLD}\"\ningest_root = \"{}\"\narchive_digest = \"{}\"\nmanifests = [{pins}]\n",
            self.root.join("captures").display(), self.archive,
        )).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().current_dir(&self.root)
            .args(["demand", "revisions"]).args(args).arg("--json")
            .env("FDCARE_WORLD", WORLD)
            .env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
            .env("FDCARE_DEMAND_CONFIG", self.root.join("demand.toml"))
            .env("FDCARE_TRACE_LOG", self.root.join("trace.jsonl"))
            .env("SOURCE_DATE_EPOCH", "1800000000");
        command
    }

    fn call(&self, args: &[&str]) -> (Output, Envelope) { verified(self.command(args).output().unwrap()) }
}

fn date(value: &str) -> CivilDate { parse_civil_date_iso(value, None).unwrap() }

fn exact_fixture() -> Fixture {
    Fixture::new(vec![
        Capture::new("2026-11-01", &[("01001", "2026-01", "12"), ("01003", "2026-01", "0")]),
        Capture::new("2026-11-02", &[("01001", "2026-01", "11"), ("01003", "2026-01", "0")]),
        Capture::new("2026-11-03", &[("01001", "2026-01", "15"), ("01003", "2026-01", "0")]),
    ])
}

fn verified(output: Output) -> (Output, Envelope) {
    let text = std::str::from_utf8(&output.stdout).unwrap();
    let envelope = Envelope::decode_and_verify(text.trim(), &VerifyOptions {
        require_certificate: true, ..VerifyOptions::default()
    }).unwrap_or_else(|error| panic!("{error}: {text}\n{}", String::from_utf8_lossy(&output.stderr)));
    (output, envelope)
}

fn object(value: &JsonValue) -> &JsonObject { value.as_object().expect("object") }
fn text<'a>(value: &'a JsonObject, key: &str) -> &'a str { value.get(key).and_then(JsonValue::as_str).expect(key) }
fn demand(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("demand").unwrap()) }
fn steps(envelope: &Envelope) -> &[JsonValue] { demand(envelope).get("steps").and_then(JsonValue::as_array).unwrap() }
fn change(step: &JsonValue) -> &JsonObject { object(object(step).get("change").unwrap()) }

fn revision_count(envelope: &Envelope, step: &JsonValue, direction: &str) -> u64 {
    let refs = object(change(step).get("claim_refs").expect("typed revision references"));
    let id = text(refs, direction);
    let claim = envelope.claims().iter().find(|claim| claim.id == id).expect("referenced typed claim");
    assert_eq!(claim.evidence_class, EvidenceClass::Derived);
    assert_eq!(claim.color, Color::Amber);
    assert_eq!(claim.state, KnowledgeState::Known);
    assert_eq!(claim.family, FamilyKind::World);
    assert_eq!(claim.unit, "count:deaths");
    assert_eq!(claim.calibration, "Uncalibrated");
    assert!(claim.provenance.synthetic);
    assert_eq!(claim.support, format!("native-source-selector:{}", text(object(step), "selector_digest")));
    assert!(change(step).get(direction).is_none(), "domain counts must live in typed claims");
    let EnvelopeClaimRepr::Interval { lo: Some(lo), hi: Some(hi), kind } = &claim.repr else {
        panic!("revision count lacks its exact typed interval");
    };
    assert_eq!(lo, hi);
    assert_eq!(kind, "Enclosure");
    assert!(*lo >= 0.0 && *lo <= (1_u64 << 53) as f64 && lo.fract() == 0.0);
    *lo as u64
}

fn expect_refusal(output: &Output, envelope: &Envelope, code: u16) {
    assert!(!output.status.success(), "unexpected success");
    assert_eq!(envelope.refusal().unwrap().code.as_u16(), code, "{}", String::from_utf8_lossy(&output.stdout));
    assert!(envelope.refusal().unwrap().fix_cmd.is_some());
    assert!(envelope.claims().is_empty());
}

fn fingerprint(path: &Path) -> BTreeMap<PathBuf, Digest32> {
    fn visit(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Digest32>) {
        let metadata = fs::symlink_metadata(path).unwrap();
        if metadata.is_dir() {
            for entry in fs::read_dir(path).unwrap() { visit(root, &entry.unwrap().path(), out); }
        } else if metadata.is_file() {
            out.insert(path.strip_prefix(root).unwrap().to_path_buf(), Digest32::blake3(&fs::read(path).unwrap()));
        }
    }
    let mut out = BTreeMap::new();
    visit(path, path, &mut out);
    out
}

#[test]
fn original_native_inputs_produce_typed_revisions_and_preserve_complete_support() {
    let fixture = exact_fixture();
    let before = fingerprint(&fixture.root.join("captures"));
    let (output, envelope) = fixture.call(&["--geo", "01001"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    assert!(envelope.anchor().heads.is_empty());
    assert_eq!(envelope.anchor().freshness, AnchorFreshness::Unknown);
    assert_eq!(text(demand(&envelope), "source_mode"), "native_wonder_archive");
    assert_eq!(text(demand(&envelope), "archive_digest"), fixture.archive.to_hex());
    assert_eq!(text(demand(&envelope), "admission_registry_digest"), Digest32::blake3(REGISTRY).to_hex());
    assert_eq!(text(demand(&envelope), "configured_snapshots"), "3");
    assert_eq!(text(demand(&envelope), "matching_steps"), "2");
    assert_eq!(steps(&envelope).len(), 2);
    assert_eq!(revision_count(&envelope, &steps(&envelope)[0], "added"), 0);
    assert_eq!(revision_count(&envelope, &steps(&envelope)[0], "removed"), 1);
    assert_eq!(revision_count(&envelope, &steps(&envelope)[1], "added"), 4);
    assert_eq!(revision_count(&envelope, &steps(&envelope)[1], "removed"), 0);
    for (index, step) in steps(&envelope).iter().enumerate() {
        let series = fixture.captures[index].series("01001", "2026-01");
        assert_eq!(text(object(step), "selector_digest"), series.digest().to_hex());
        assert_eq!(text(object(step), "county_fips"), "01001");
        assert_eq!(text(object(step), "month"), "2026-01");
        assert_eq!(text(object(step), "query_support_digest"), series.query_support.to_hex());
        assert_eq!(text(object(step), "county_catalog_sha256"), series.county_catalog_sha256.to_string());
        assert_eq!(text(object(step), "population_vintage"), "PEP-2025");
        assert_eq!(text(object(step), "edition"), EDITION);
        assert_eq!(text(object(step), "lane"), LANE);
        assert_eq!(text(object(step), "basis"), "Residence");
        assert_eq!(text(change(step), "cause"), "Unattributed");
        for (name, capture) in [
            ("from", &fixture.captures[index]), ("to", &fixture.captures[index + 1]),
        ] {
            let endpoint = object(object(step).get(name).unwrap());
            assert_eq!(text(endpoint, "manifest"), capture.digest().to_hex());
            assert_eq!(text(endpoint, "vintage"), capture.manifest.data_vintage);
            assert_eq!(text(endpoint, "edition"), EDITION);
            assert_eq!(text(endpoint, "population_vintage"), "PEP-2025");
            assert_eq!(text(endpoint, "fetched_micros"), capture.manifest.fetched.as_micros().to_string());
            assert_eq!(text(endpoint, "lineage_digest"), capture.lineage().digest().to_hex());
            assert_eq!(text(endpoint, "capture_status"), "OperatorProvided");
            assert_eq!(endpoint.get("release_time"), Some(&JsonValue::Null));
            let batch = parse_export(&capture.data, WonderMetadata::from_toml(&capture.metadata).unwrap(),
                &capture.counties, &capture.terms).unwrap();
            assert_eq!(text(endpoint, "normalized_digest"), batch.normalized_digest().to_hex());
            let inputs = endpoint.get("input_digests").and_then(JsonValue::as_array).unwrap();
            let roles = ["NativeTsv", "InterpretationSidecar", "CountyCatalog", "Terms", "CapturedSourceRegistry"];
            assert_eq!(inputs.len(), roles.len());
            for ((input, role), bytes) in inputs.iter().zip(roles).zip(capture.parts()) {
                assert_eq!(text(object(input), "role"), role);
                assert_eq!(text(object(input), "digest"), Digest32::blake3(bytes).to_hex());
            }
        }
        let refs = object(change(step).get("claim_refs").unwrap());
        for direction in ["added", "removed"] {
            let claim = envelope.claims().iter().find(|claim| claim.id == text(refs, direction)).unwrap();
            assert_eq!(claim.as_of, text(demand(&envelope), "as_of"));
            assert_eq!(claim.provenance.edition.as_deref(), Some(EDITION));
            assert!(claim.provenance.evidence_refs.contains(&format!("archive:{}", fixture.archive)));
            for capture in &fixture.captures[index..=index + 1] {
                assert!(claim.provenance.evidence_refs.contains(&format!("manifest:{}", capture.digest())));
                assert!(claim.provenance.evidence_refs.contains(&format!("lineage:{}", capture.lineage().digest())));
                for pin in capture.parts().map(Digest32::blake3) {
                    assert!(claim.provenance.evidence_refs.iter().any(|reference| reference.ends_with(&pin.to_hex())),
                        "typed claim lost native input {pin}");
                }
            }
        }
    }
    assert_eq!(envelope.claims().len(), 4);
    assert_eq!(text(object(envelope.data().get("reliability").unwrap()), "state"), "Unavailable");
    assert_eq!(text(object(envelope.data().get("world_support").unwrap()), "state"), "Unavailable");
    let (_, zero) = fixture.call(&["--geo", "01003"]);
    assert!(steps(&zero).iter().all(|step| revision_count(&zero, step, "added") == 0
        && revision_count(&zero, step, "removed") == 0));
    assert_eq!(output.stdout, fixture.call(&["--geo", "01001"]).0.stdout);
    let mut pins: Vec<_> = fixture.captures.iter().map(Capture::digest).collect();
    pins.reverse();
    fixture.write_config(&pins);
    assert_eq!(output.stdout, fixture.call(&["--geo", "01001"]).0.stdout);
    assert_eq!(before, fingerprint(&fixture.root.join("captures")));
}

#[test]
fn old_suppression_masks_entire_native_lane_before_geography_since_and_cursor_filters() {
    let fixture = Fixture::new(vec![
        Capture::new("2026-11-01", &[
            ("01001", "2026-01", "Suppressed"), ("01003", "2026-01", "50"), ("01005", "2026-02", "0"),
        ]),
        Capture::new("2026-11-02", &[
            ("01001", "2026-01", "20"), ("01003", "2026-01", "60"), ("01005", "2026-02", "0"),
        ]),
        Capture::new("2026-11-03", &[
            ("01001", "2026-01", "21"), ("01003", "2026-01", "70"), ("01005", "2026-02", "0"),
        ]),
    ]);
    for county in ["01001", "01003", "01005"] {
        let (output, envelope) = fixture.call(&["--lane", LANE, "--since", "2026-11-02", "--geo", county]);
        assert!(output.status.success());
        assert_eq!(steps(&envelope).len(), 1);
        assert_eq!(text(change(&steps(&envelope)[0]), "state"), "Protected");
        assert_eq!(change(&steps(&envelope)[0]).len(), 1);
        assert!(envelope.claims().is_empty());
        let rendered = String::from_utf8(output.stdout).unwrap();
        for secret in ["\"added\"", "\"removed\"", "\"lower\"", "\"upper\"", "Synthetic County"] {
            assert!(!rendered.contains(secret), "protected view disclosed {secret}");
        }
    }
    let mut cursor = None;
    let mut seen = BTreeSet::new();
    loop {
        let mut args = vec!["--lane", LANE, "--since", "2026-11-02", "--limit", "1"];
        if let Some(cursor) = cursor.as_deref() { args.extend(["--cursor", cursor]); }
        let (output, envelope) = fixture.call(&args);
        assert!(output.status.success());
        assert_eq!(steps(&envelope).len(), 1);
        assert!(envelope.claims().is_empty());
        let step = &steps(&envelope)[0];
        assert_eq!(text(change(step), "state"), "Protected");
        assert!(seen.insert(text(object(step), "county_fips").to_owned()));
        cursor = envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        if cursor.is_none() { break; }
        assert!(seen.len() < 3, "native protected continuation did not advance");
    }
    assert_eq!(seen.len(), 3);
}

#[test]
fn protected_residence_history_does_not_poison_occurrence_or_turn_missing_cells_into_zero() {
    let mut first_occurrence = Capture::new("2026-11-01", &[("01001", "2026-01", "50")]);
    first_occurrence.replace_metadata("residence", "occurrence");
    let mut last_occurrence = Capture::new("2026-11-02", &[("01001", "2026-01", "60")]);
    last_occurrence.replace_metadata("residence", "occurrence");
    let fixture = Fixture::new(vec![
        Capture::new("2026-11-01", &[("01001", "2026-01", "12"), ("01003", "2026-01", "Suppressed")]),
        first_occurrence,
        Capture::new("2026-11-02", &[("01001", "2026-01", "11"), ("01003", "2026-01", "20")]),
        last_occurrence,
    ]);
    let (_, residence) = fixture.call(&["--lane", LANE, "--geo", "01001"]);
    assert_eq!(text(change(&steps(&residence)[0]), "state"), "Protected");
    assert!(residence.claims().is_empty());
    let (_, occurrence) = fixture.call(&["--lane", "wonder-provisional-occurrence", "--geo", "01001"]);
    assert_eq!(text(object(&steps(&occurrence)[0]), "basis"), "Occurrence");
    assert_eq!(revision_count(&occurrence, &steps(&occurrence)[0], "added"), 10);
    assert_eq!(revision_count(&occurrence, &steps(&occurrence)[0], "removed"), 0);

    let fixture = Fixture::new(vec![
        Capture::new("2026-11-01", &[
            ("01001", "2026-01", "12"), ("01003", "2026-01", "Missing"),
            ("01005", "2026-01", "Not Applicable"), ("01007", "2026-01", "12"),
        ]),
        Capture::new("2026-11-02", &[
            ("01001", "2026-01", "Missing"), ("01003", "2026-01", "11"),
            ("01005", "2026-01", "Not Applicable"), ("01009", "2026-01", "0"),
        ]),
    ]);
    for (county, state, before, after) in [
        ("01001", "NoLongerPublished", "Observed", "Missing"),
        ("01003", "NewlyPublished", "Missing", "Observed"),
        ("01005", "Unavailable", "NotApplicable", "NotApplicable"),
        ("01007", "NoLongerPublished", "Observed", "Absent"),
        ("01009", "NewlyPublished", "Absent", "Observed"),
    ] {
        let (output, envelope) = fixture.call(&["--geo", county]);
        assert!(output.status.success());
        assert!(envelope.claims().is_empty());
        assert_eq!(steps(&envelope).len(), 1);
        let step = &steps(&envelope)[0];
        assert_eq!(text(change(step), "state"), state);
        assert_eq!(text(object(step), "before_state"), before);
        assert_eq!(text(object(step), "after_state"), after);
    }
}

#[test]
fn unknown_query_and_changed_native_support_are_refused_before_display_filters() {
    for part in ["unknown_query", "query", "counties", "population", "edition"] {
        let mut first = Capture::new("2026-11-01", &[("01001", "2026-01", "12")]);
        let mut last = Capture::new("2026-11-02", &[("01001", "2026-01", "11")]);
        let expected = match part {
            "unknown_query" => {
                first.data.truncate(first.data.len() - QUERY.len());
                first.rebind();
                725
            }
            "query" => {
                last.data = std::str::from_utf8(&last.data).unwrap()
                    .replace("Age: All Ages", "Age: Under 1 year").into_bytes();
                last.rebind();
                251
            }
            "counties" => { last.counties.extend_from_slice(b"01099\n"); last.rebind(); 251 }
            "population" => { last.replace_metadata("PEP-2025", "PEP-2026"); 726 }
            "edition" => { last.replace_metadata(EDITION, "synthetic-native-2026-03"); 271 }
            _ => unreachable!(),
        };
        let fixture = Fixture::new(vec![first, last]);
        // An absent display geography cannot hide a malformed comparison.
        let (output, envelope) = fixture.call(&["--geo", "99999"]);
        expect_refusal(&output, &envelope, expected);
    }
}

#[test]
fn every_retained_input_lineage_and_manifest_is_authenticated_before_reading() {
    for part in 0..7 {
        let fixture = exact_fixture();
        let capture = &fixture.captures[0];
        let path = match part {
            0..=4 => fixture.cas_path(Digest32::blake3(capture.parts()[part])),
            5 => fixture.cas_path(capture.lineage().digest()),
            6 => fixture.manifest_path(capture.digest()),
            _ => unreachable!(),
        };
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend_from_slice(b"private-tampered-input-never-render");
        fs::write(&path, bytes).unwrap();
        let before = fingerprint(&fixture.root.join("captures"));
        let (output, envelope) = fixture.call(&["--lane", LANE, "--since", "2026-11-02", "--geo", "01003"]);
        expect_refusal(&output, &envelope, 235);
        assert!(!String::from_utf8_lossy(&output.stdout).contains("private-tampered-input-never-render"));
        assert_eq!(before, fingerprint(&fixture.root.join("captures")));
    }
}

#[test]
fn rehashed_noncanonical_manifest_or_wrong_lineage_profile_cannot_change_interpretation() {
    let fixture = exact_fixture();
    let mut noncanonical = fixture.captures[0].bytes();
    assert_eq!(noncanonical.pop(), Some(b'\n'));
    let pin = fixture.stage_manifest(&noncanonical);
    fixture.write_config(&[pin]);
    let (output, envelope) = fixture.call(&[]);
    expect_refusal(&output, &envelope, 251);

    for mutation in 0..5 {
        let fixture = exact_fixture();
        let mut capture = fixture.captures[0].clone();
        let mut lineage = capture.lineage();
        match mutation {
            0 => lineage.inputs[0].1 = InputRole::Selection,
            1 => lineage.inputs.swap(1, 2),
            2 => lineage.transform = Digest32::blake3(b"different native interpretation"),
            3 => lineage.odbl = OdblClass::DerivativeDatabase,
            4 => lineage.inputs[0].0 = lineage.inputs[1].0,
            _ => unreachable!(),
        }
        capture.manifest.rights.lineage = lineage.digest();
        fixture.stage_blob(&lineage.to_canonical_bytes());
        let pin = fixture.stage_manifest(&capture.bytes());
        fixture.write_config(&[pin]);
        let (output, envelope) = fixture.call(&[]);
        expect_refusal(&output, &envelope, 251);
    }
}

#[test]
fn missing_inputs_changed_admission_and_bad_world_or_archive_configuration_fail_closed() {
    let fixture = exact_fixture();
    let config_path = fixture.root.join("demand.toml");
    let original = fs::read_to_string(&config_path).unwrap();
    for (config, code) in [
        (format!("{original}unexpected = true\n"), 251),
        (original.replace("fdcare.native-demand-read/1", "fdcare.native-demand-read/2"), 251),
        (original.replace(WORLD, "shadow:W-native-demand"), 308),
        (original.replace(&fixture.archive.to_hex(), &Digest32::blake3(b"wrong native archive").to_hex()), 235),
    ] {
        fs::write(&config_path, config).unwrap();
        let (output, envelope) = fixture.call(&[]);
        expect_refusal(&output, &envelope, code);
    }
    for pins in [
        vec![fixture.captures[0].digest(), fixture.captures[0].digest()],
        vec![Digest32::from_bytes([0; 32])],
    ] {
        fixture.write_config(&pins);
        let (output, envelope) = fixture.call(&[]);
        expect_refusal(&output, &envelope, 251);
    }
    fixture.write_config(&[Digest32::blake3(b"missing native manifest")]);
    let (output, envelope) = fixture.call(&[]);
    expect_refusal(&output, &envelope, 250);
    fs::write(&config_path, &original).unwrap();
    let (output, envelope) = verified(fixture.command(&[]).env_remove("FDCARE_DEMAND_CONFIG").output().unwrap());
    expect_refusal(&output, &envelope, 346);
    let (output, envelope) = verified(fixture.command(&[]).env("SOURCE_DATE_EPOCH", "1000").output().unwrap());
    expect_refusal(&output, &envelope, 251);

    let mut capture = fixture.captures[0].clone();
    let mut lineage = capture.lineage();
    lineage.inputs[1].0 = Digest32::blake3(b"missing retained sidecar");
    capture.manifest.rights.lineage = lineage.digest();
    fixture.stage_blob(&lineage.to_canonical_bytes());
    let pin = fixture.stage_manifest(&capture.bytes());
    fixture.write_config(&[pin]);
    let (output, envelope) = fixture.call(&[]);
    expect_refusal(&output, &envelope, 250);

    let mut capture = fixture.captures[0].clone();
    capture.registry = std::str::from_utf8(&capture.registry).unwrap().replace(
        "name = \"CDC WONDER Provisional Mortality\"\npublisher = \"CDC NCHS\"",
        "name = \"CDC WONDER Provisional Mortality\"\npublisher = \"Synthetic different publisher\"",
    ).into_bytes();
    assert_ne!(capture.registry.as_slice(), REGISTRY);
    capture.rebind();
    fixture.stage_capture(&capture);
    fixture.write_config(&[capture.digest()]);
    let (output, envelope) = fixture.call(&[]);
    expect_refusal(&output, &envelope, 250);
}

#[test]
fn native_continuations_are_complete_byte_bounded_and_preserve_the_observation_clock() {
    let counties: Vec<_> = (0..80).map(|n| format!("01{n:03}")).collect();
    let before: Vec<_> = counties.iter().map(|county| (county.as_str(), "2026-01", "12")).collect();
    let after: Vec<_> = counties.iter().map(|county| (county.as_str(), "2026-01", "11")).collect();
    let fixture = Fixture::new(vec![Capture::new("2026-11-01", &before), Capture::new("2026-11-02", &after)]);
    let files = fingerprint(&fixture.root.join("captures"));
    let mut cursor = None;
    let mut as_of = None;
    let mut seen = BTreeSet::new();
    let mut pages = 0;
    loop {
        let mut args = vec!["--limit", "1000"];
        if let Some(cursor) = cursor.as_deref() { args.extend(["--cursor", cursor]); }
        let mut command = fixture.command(&args);
        if pages > 0 { command.env("SOURCE_DATE_EPOCH", "1800001000"); }
        let (output, envelope) = verified(command.output().unwrap());
        assert!(output.status.success());
        assert!(output.stdout.len() <= 32 * 1024);
        assert_eq!(text(demand(&envelope), "matching_steps"), "80");
        assert_eq!(text(demand(&envelope), "returned_steps"), steps(&envelope).len().to_string());
        assert!(!steps(&envelope).is_empty(), "native continuation made no progress");
        if let Some(as_of) = as_of.as_deref() {
            assert_eq!(text(demand(&envelope), "as_of"), as_of);
        } else { as_of = Some(text(demand(&envelope), "as_of").to_owned()); }
        assert_eq!(envelope.claims().len(), steps(&envelope).len() * 2);
        for step in steps(&envelope) {
            assert!(seen.insert(text(object(step), "county_fips").to_owned()), "duplicate native revision");
            assert_eq!(revision_count(&envelope, step, "added"), 0);
            assert_eq!(revision_count(&envelope, step, "removed"), 1);
        }
        cursor = envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        pages += 1;
        if cursor.is_none() { break; }
        assert!(pages <= 80, "native continuation failed to terminate");
    }
    assert!(pages > 1, "native input provenance never exercised the byte bound");
    assert_eq!(seen, counties.into_iter().collect());
    assert_eq!(files, fingerprint(&fixture.root.join("captures")));
}

#[test]
fn native_cursors_refuse_changed_query_world_data_tenant_and_invalid_filter_identifiers() {
    let fixture = exact_fixture();
    let (_, first) = fixture.call(&["--limit", "1"]);
    let cursor = first.page().unwrap().list.as_ref().unwrap().next_cursor.clone().unwrap();
    assert!(cursor.starts_with("native1:"));
    let replay = format!("{}:0", cursor.strip_suffix(":1").unwrap());
    let (output, envelope) = fixture.call(&["--cursor", &replay]);
    expect_refusal(&output, &envelope, 346);
    for extra in [["--geo", "01001"], ["--lane", LANE]] {
        let (output, envelope) = fixture.call(&["--cursor", &cursor, extra[0], extra[1]]);
        expect_refusal(&output, &envelope, 346);
    }
    let (output, envelope) = verified(fixture.command(&["--cursor", &cursor])
        .env("FDCARE_TENANT", "another-tenant").output().unwrap());
    expect_refusal(&output, &envelope, 346);
    fixture.write_world(Digest32::blake3(b"changed native world data"));
    let (output, envelope) = fixture.call(&["--cursor", &cursor]);
    expect_refusal(&output, &envelope, 346);
    for args in [
        vec!["--geo", "1001"], vec!["--geo", "A1001"],
        vec!["--since", "2026-11-02"], vec!["--lane", LANE, "--since", "2026-11-09"],
        vec!["--lane", LANE, "--since", "2026-1-2"], vec!["--limit", "0"],
        vec!["--cursor", "demand1:aggregate-cursor"],
    ] {
        let (output, envelope) = fixture.call(&args);
        expect_refusal(&output, &envelope, 346);
    }
    let (output, envelope) = fixture.call(&["--geo", "99999"]);
    assert!(output.status.success());
    assert!(steps(&envelope).is_empty());
    assert_eq!(text(demand(&envelope), "matching_steps"), "0");
    assert!(!envelope.page().unwrap().list.as_ref().unwrap().truncated);
}

#[cfg(unix)]
#[test]
fn native_config_and_capture_directory_symlinks_are_not_followed() {
    let fixture = exact_fixture();
    let alias = fixture.root.join("alias.toml");
    std::os::unix::fs::symlink(fixture.root.join("demand.toml"), &alias).unwrap();
    let (output, envelope) = verified(fixture.command(&[]).env("FDCARE_DEMAND_CONFIG", &alias).output().unwrap());
    expect_refusal(&output, &envelope, 251);
    let alias = fixture.root.join("linked-captures");
    std::os::unix::fs::symlink(fixture.root.join("captures"), &alias).unwrap();
    let path = fixture.root.join("demand.toml");
    let config = fs::read_to_string(&path).unwrap();
    fs::write(&path, config.replace(&fixture.root.join("captures").display().to_string(), &alias.display().to_string())).unwrap();
    let (output, envelope) = fixture.call(&[]);
    expect_refusal(&output, &envelope, 251);
}
