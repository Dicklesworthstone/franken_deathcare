//! Exercise the actual demand revisions binary over authenticated synthetic
//! aggregate captures. These fixtures are not live pulls or gate evidence.

use std::collections::BTreeMap;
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
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER, SourceManifest, source_policy};
use fdcare_core::rights::{AccessState, FreshnessState};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::demand::{DemandArchive, DemandSource};

const WORLD: &str = "sim:W-demand";
const LANE: &str = "wonder-provisional-residence";

struct Capture {
    manifest: SourceManifest,
    content: Vec<u8>,
    terms: Vec<u8>,
}

impl Capture {
    fn new(source: DemandSource, vintage: &str, release: i64, rows: &[(&str, &str)]) -> Self {
        let mut text = format!("{OBSERVATION_HEADER}\n");
        for (region, value) in rows {
            text.push_str(&format!("q-deaths,2026-10,{},{region},30,{value}\n", source.measurand()));
        }
        let content = text.into_bytes();
        let terms = b"Synthetic confirmed WONDER terms for CLI tests".to_vec();
        let content_digest = Digest32::blake3(&content);
        let terms_digest = Digest32::blake3(&terms);
        let policy = source_policy("1.02", source.lane()).unwrap();
        let manifest = SourceManifest {
            wire_version: ManifestVersion::V2,
            content_len: Some(content.len() as u64),
            source_id: "1.02".into(),
            resolver_lane: source.lane().into(),
            adapter: ADAPTER_ID.into(),
            endpoint_url: "https://wonder.cdc.gov/mcd-icd10-provisional.html".into(),
            fetched: DcInstant::from_secs(release + 1).unwrap(),
            release_available_lo: DcInstant::from_secs(release).unwrap(),
            pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(86_400)).unwrap(),
            data_vintage: vintage.into(),
            pop_vintage: Some("PEP-2025".into()),
            content_digest,
            terms_digest,
            content_sha256: Sha256::digest(&content),
            terms_sha256: Sha256::digest(&terms),
            rights: policy.rights(content_digest, terms_digest),
            lane: policy.licence_lane,
            edition: Some("source-edition-a".into()),
            access: AccessState::OperatorControlled,
            acquisition: None,
            pii_stripped_attestation: None,
            freshness: FreshnessState::Current,
            max_age_seconds: policy.max_age_seconds,
        };
        Self { manifest, content, terms }
    }

    fn bytes(&self) -> Vec<u8> { self.manifest.to_canonical_bytes().unwrap() }
    fn digest(&self) -> Digest32 { Digest32::blake3(&self.bytes()) }
}

struct Fixture {
    root: PathBuf,
    captures: Vec<Capture>,
    archive: Digest32,
}

impl Fixture {
    fn new(captures: Vec<Capture>) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("demand-reads-{}-{}", std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(root.join("captures/manifests")).unwrap();
        fs::create_dir_all(root.join("captures/objects")).unwrap();
        let root = root.canonicalize().unwrap();
        let mut archive = DemandArchive::new();
        for capture in &captures {
            fs::write(root.join("captures/manifests").join(format!("{}.jsonl", capture.digest())), capture.bytes()).unwrap();
            fs::write(root.join("captures/objects").join(capture.manifest.content_digest.to_hex()), &capture.content).unwrap();
            fs::write(root.join("captures/objects").join(capture.manifest.terms_digest.to_hex()), &capture.terms).unwrap();
            archive.import_aggregate(capture.digest(), &capture.bytes(), &capture.content, &capture.terms).unwrap();
        }
        let fixture = Self { root, captures, archive: archive.replay_digest() };
        fixture.write_world(Digest32::blake3(b"synthetic demand world"));
        fixture.write_config(&fixture.captures.iter().map(Capture::digest).collect::<Vec<_>>());
        fixture
    }

    fn write_world(&self, pin: Digest32) {
        let catalog = WorldCatalog::new(vec![
            WorldDescriptor::new(WorldSelector::parse(WORLD).unwrap(), pin).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("shadow:W-demand").unwrap(), pin).unwrap(),
        ]).unwrap();
        fs::write(self.root.join("worlds.toml"), catalog.to_toml()).unwrap();
    }

    fn write_config(&self, pins: &[Digest32]) {
        let manifests = pins.iter().map(|pin| format!("\"{pin}\"")).collect::<Vec<_>>().join(",");
        fs::write(self.root.join("demand.toml"), format!(
            "schema = \"fdcare.demand-read/1\"\nworld = \"{WORLD}\"\ningest_root = \"{}\"\narchive_digest = \"{}\"\nmanifests = [{manifests}]\n",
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
            .env("SOURCE_DATE_EPOCH", "1000");
        command
    }

    fn call(&self, args: &[&str]) -> (Output, Envelope) { verified(self.command(args).output().unwrap()) }
}

fn fixture() -> Fixture {
    use DemandSource::WonderProvisionalResidence as Residence;
    Fixture::new(vec![
        Capture::new(Residence, "v10", 100, &[
            ("A", "12000000,observed"), ("B", "0,observed"), ("C", ",suppressed"),
            ("D", "25000000,observed"), ("E", "20000000,observed"),
        ]),
        Capture::new(Residence, "v2", 200, &[
            ("A", "11000000,observed"), ("B", "0,observed"), ("C", "26000000,observed"),
            ("D", "26000000,observed"), ("F", "30000000,observed"),
        ]),
        Capture::new(Residence, "v1", 300, &[
            ("A", "15000000,observed"), ("B", "0,observed"), ("C", "27000000,observed"),
            ("D", ",suppressed"), ("F", "30000000,observed"),
        ]),
    ])
}

fn exact_fixture() -> Fixture {
    use DemandSource::WonderProvisionalResidence as Residence;
    Fixture::new(vec![
        Capture::new(Residence, "v10", 100, &[("A", "12000000,observed"), ("B", "0,observed")]),
        Capture::new(Residence, "v2", 200, &[("A", "11000000,observed"), ("B", "0,observed")]),
        Capture::new(Residence, "v1", 300, &[("A", "15000000,observed"), ("B", "0,observed")]),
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
    let refs = object(change(step).get("claim_refs").expect("typed count references"));
    let id = text(refs, direction);
    let claim = envelope.claims().iter().find(|claim| claim.id == id).expect("referenced typed claim");
    assert_eq!(claim.evidence_class, EvidenceClass::Derived);
    assert_eq!(claim.color, Color::Amber);
    assert_eq!(claim.state, KnowledgeState::Known);
    assert_eq!(claim.family, FamilyKind::World);
    assert_eq!(claim.unit, "count:deaths");
    assert_eq!(claim.calibration, "Uncalibrated");
    assert!(claim.provenance.synthetic, "Sim claim provenance must retain its world marker");
    assert_eq!(claim.support, format!("declared-source-selector:{}", text(object(step), "selector_digest")));
    assert!(change(step).get(direction).is_none(), "domain counts must live in typed claims");
    let EnvelopeClaimRepr::Interval { lo: Some(lo), hi: Some(hi), kind } = &claim.repr else {
        panic!("revision count is not a complete exact interval");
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
fn signed_revisions_follow_release_time_and_replay_without_writes() {
    let fixture = exact_fixture();
    let before = fingerprint(&fixture.root.join("captures"));
    let (out, envelope) = fixture.call(&["--geo", "A"]);
    assert!(out.status.success());
    assert!(envelope.anchor().heads.is_empty());
    assert_eq!(envelope.anchor().freshness, AnchorFreshness::Unknown);
    assert_eq!(text(demand(&envelope), "archive_digest"), fixture.archive.to_hex());
    assert_eq!(text(demand(&envelope), "matching_steps"), "2");
    let rows = steps(&envelope);
    assert_eq!(text(object(object(&rows[0]).get("from").unwrap()), "vintage"), "v10");
    assert_eq!(text(object(object(&rows[0]).get("to").unwrap()), "vintage"), "v2");
    assert_eq!(revision_count(&envelope, &rows[0], "added"), 0);
    assert_eq!(revision_count(&envelope, &rows[0], "removed"), 1);
    assert_eq!(text(change(&rows[0]), "cause"), "Unattributed");
    assert_eq!(revision_count(&envelope, &rows[1], "added"), 4);
    assert_eq!(revision_count(&envelope, &rows[1], "removed"), 0);
    assert_eq!(envelope.claims().len(), 4);
    assert_eq!(envelope.epistemic().weakest_class.as_deref(), Some("Derived"));
    assert_eq!(envelope.epistemic().weakest_color.as_deref(), Some("Amber"));
    for claim in envelope.claims() {
        assert_eq!(claim.as_of, "1970-01-01T00:16:40Z");
        assert_eq!(claim.provenance.edition.as_deref(), Some("source-edition-a"));
        assert!(claim.provenance.lanes.iter().any(|lane| lane == LANE));
        assert!(claim.provenance.evidence_refs.contains(&format!("archive:{}", fixture.archive)));
        let index = if claim.id == text(object(change(&rows[0]).get("claim_refs").unwrap()), "added")
            || claim.id == text(object(change(&rows[0]).get("claim_refs").unwrap()), "removed") { 0 } else { 1 };
        for capture in &fixture.captures[index..=index + 1] {
            for pin in [format!("manifest:{}", capture.digest()),
                format!("content:{}", capture.manifest.content_digest),
                format!("terms:{}", capture.manifest.terms_digest)]
            {
                assert!(claim.provenance.evidence_refs.contains(&pin), "missing evidence {pin}");
            }
        }
    }
    assert_eq!(text(demand(&envelope), "source_mode"), "pinned_archive");
    assert_eq!(text(object(envelope.data().get("reliability").unwrap()), "state"), "Unavailable");
    let support = object(envelope.data().get("world_support").unwrap());
    assert_eq!(text(support, "state"), "Unavailable");
    assert_eq!(text(support, "world"), WORLD);
    assert_eq!(text(support, "world_data_digest"), text(demand(&envelope), "world_data_digest"));
    assert_eq!(out.stdout, fixture.call(&["--geo", "A"]).0.stdout);
    assert_eq!(before, fingerprint(&fixture.root.join("captures")));
    let mut reverse: Vec<_> = fixture.captures.iter().map(Capture::digest).collect();
    reverse.reverse();
    fixture.write_config(&reverse);
    assert_eq!(out.stdout, fixture.call(&["--geo", "A"]).0.stdout);
}

#[test]
fn protected_keys_remain_opaque_before_and_after_since_filters() {
    let fixture = fixture();
    let (_, future_protected) = fixture.call(&["--geo", "D"]);
    assert_eq!(steps(&future_protected).len(), 2);
    // The first endpoints are both released (25 -> 26); a later protected
    // capture still masks this earlier comparison throughout the archive.
    assert!(steps(&future_protected).iter().all(|row| text(change(row), "state") == "Protected"));
    for geo in ["C", "D"] {
        let (out, envelope) = fixture.call(&["--lane", LANE, "--since", "v2", "--geo", geo]);
        assert!(out.status.success());
        assert_eq!(steps(&envelope).len(), 1);
        assert_eq!(text(change(&steps(&envelope)[0]), "state"), "Protected");
        assert_eq!(change(&steps(&envelope)[0]).len(), 1);
        assert!(envelope.claims().is_empty());
        let rendered = String::from_utf8(out.stdout).unwrap();
        for secret in ["25000000", "26000000", "27000000", "\"added\"", "\"removed\"", "\"lower\"", "\"upper\""] {
            assert!(!rendered.contains(secret), "protected payload leaked {secret}");
        }
    }
    let (_, protected_zero) = fixture.call(&["--geo", "B"]);
    assert!(steps(&protected_zero).iter().all(|row| text(change(row), "state") == "Protected"));
    assert!(protected_zero.claims().is_empty());
    let (_, zero) = exact_fixture().call(&["--geo", "B"]);
    assert!(steps(&zero).iter().all(|row| text(change(row), "state") == "DerivedNet"
        && revision_count(&zero, row, "added") == 0 && revision_count(&zero, row, "removed") == 0));
    let (_, lost) = fixture.call(&["--geo", "E"]);
    assert_eq!(text(change(&steps(&lost)[0]), "state"), "NoLongerPublished");
    assert_eq!(change(&steps(&lost)[0]).len(), 1);
    let (_, new) = fixture.call(&["--geo", "F"]);
    assert_eq!(text(change(&steps(&new)[0]), "state"), "NewlyPublished");
    assert_eq!(change(&steps(&new)[0]).len(), 1);
}

#[test]
fn history_protection_covers_totals_and_complements_before_every_display_filter() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "old-protected", 100, &[
            ("A-total", "100000000,observed"), ("B-rest", "95000000,observed"),
            ("C-protected", ",suppressed"),
        ]),
        Capture::new(Residence, "later", 200, &[
            ("A-total", "120000000,observed"), ("B-rest", "100000000,observed"),
            ("C-protected", "20000000,observed"),
        ]),
        Capture::new(Residence, "latest", 300, &[
            ("A-total", "122000000,observed"), ("B-rest", "101000000,observed"),
            ("C-protected", "21000000,observed"),
        ]),
    ]);
    // Neither selected endpoint contains suppression. The unseen old vintage
    // still prevents revealing a protected revision by subtracting two other
    // selectors, because the aggregate adapter has no verified overlap model.
    for geo in ["A-total", "B-rest", "C-protected"] {
        let (_, envelope) = fixture.call(&["--lane", LANE, "--since", "later", "--geo", geo]);
        assert_eq!(steps(&envelope).len(), 1);
        assert_eq!(text(change(&steps(&envelope)[0]), "state"), "Protected");
        assert_eq!(change(&steps(&envelope)[0]).len(), 1);
        assert!(envelope.claims().is_empty());
    }
    let mut cursor = None;
    let mut seen = std::collections::BTreeSet::new();
    loop {
        let mut args = vec!["--lane", LANE, "--since", "later", "--limit", "1"];
        if let Some(cursor) = cursor.as_deref() { args.extend(["--cursor", cursor]); }
        let (_, envelope) = fixture.call(&args);
        assert_eq!(steps(&envelope).len(), 1);
        let step = &steps(&envelope)[0];
        assert_eq!(text(change(step), "state"), "Protected");
        assert!(envelope.claims().is_empty());
        assert!(seen.insert(text(object(step), "region").to_owned()));
        cursor = envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        if cursor.is_none() { break; }
        assert!(seen.len() < 3, "protected continuation failed to advance");
    }
    assert_eq!(seen.len(), 3);
}

#[test]
fn protected_lane_cannot_hide_or_poison_the_other_count_basis() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &[("A", "12000000,observed"), ("P", ",suppressed")]),
        Capture::new(Occurrence, "v1", 150, &[("A", "50000000,observed")]),
        Capture::new(Residence, "v2", 200, &[("A", "11000000,observed"), ("P", "20000000,observed")]),
        Capture::new(Occurrence, "v2", 250, &[("A", "60000000,observed")]),
    ]);
    let (_, residence) = fixture.call(&["--lane", LANE, "--geo", "A"]);
    assert_eq!(text(change(&steps(&residence)[0]), "state"), "Protected");
    assert!(residence.claims().is_empty());
    let (_, occurrence) = fixture.call(&["--lane", Occurrence.lane(), "--geo", "A"]);
    assert_eq!(revision_count(&occurrence, &steps(&occurrence)[0], "added"), 10);
    assert_eq!(revision_count(&occurrence, &steps(&occurrence)[0], "removed"), 0);
    let (_, all) = fixture.call(&[]);
    assert_eq!(steps(&all).len(), 3);
    assert_eq!(all.claims().len(), 2);
    for step in steps(&all) {
        if text(object(step), "lane") == LANE {
            assert_eq!(text(change(step), "state"), "Protected");
        } else {
            assert_eq!(revision_count(&all, step, "added"), 10);
        }
    }
}

#[test]
fn different_source_editions_remain_separate_in_claim_evidence() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let first = Capture::new(Residence, "v1", 100, &[("A", "12000000,observed")]);
    let mut last = Capture::new(Residence, "v2", 200, &[("A", "11000000,observed")]);
    last.manifest.edition = Some("source-edition-b".into());
    let fixture = Fixture::new(vec![first, last]);
    let (_, envelope) = fixture.call(&[]);
    let step = &steps(&envelope)[0];
    assert_eq!(revision_count(&envelope, step, "removed"), 1);
    assert_eq!(text(object(object(step).get("from").unwrap()), "edition"), "source-edition-a");
    assert_eq!(text(object(object(step).get("to").unwrap()), "edition"), "source-edition-b");
    for claim in envelope.claims() {
        assert!(claim.provenance.edition.is_none(), "a comparison must not fabricate a common edition");
        for capture in &fixture.captures {
            assert!(claim.provenance.evidence_refs.contains(&format!("manifest:{}", capture.digest())));
        }
    }
}

#[test]
fn continuation_is_complete_bounded_and_keeps_original_observation_time() {
    let fixture = fixture();
    let mut cursor = None;
    let mut collected = Vec::new();
    let mut pages = 0;
    loop {
        let mut args = vec!["--limit", "2"];
        if let Some(cursor) = cursor.as_deref() { args.extend(["--cursor", cursor]); }
        let mut command = fixture.command(&args);
        if pages > 0 { command.env("SOURCE_DATE_EPOCH", "2000"); }
        let (out, envelope) = verified(command.output().unwrap());
        assert!(out.status.success());
        assert!(out.stdout.len() <= 32 * 1024);
        assert_eq!(text(demand(&envelope), "as_of"), "1970-01-01T00:16:40Z");
        assert_eq!(text(demand(&envelope), "matching_steps"), "11");
        collected.extend(steps(&envelope).iter().map(JsonValue::to_canonical_json));
        cursor = envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        pages += 1;
        if cursor.is_none() { break; }
        assert!(pages <= 11, "continuation failed to advance");
    }
    assert_eq!(collected.len(), 11);
    let unique: std::collections::BTreeSet<_> = collected.iter().collect();
    assert_eq!(unique.len(), collected.len());
    assert_eq!(pages, 6);
}

#[test]
fn revision_position_is_checked_without_changing_claims_across_page_sizes() {
    let fixture = exact_fixture();
    let (_, all) = fixture.call(&["--geo", "A"]);
    let (_, first) = fixture.call(&["--geo", "A", "--limit", "1"]);
    let token = first.page().unwrap().list.as_ref().unwrap().next_cursor.as_deref().unwrap();
    let skip = format!("{}:2", token.strip_suffix(":1").unwrap());
    let (out, refused) = fixture.call(&["--geo", "A", "--cursor", &skip]);
    expect_refusal(&out, &refused, 346);
    let (out, last) = fixture.call(&["--geo", "A", "--cursor", token, "--limit", "10"]);
    assert!(out.status.success());
    assert_eq!(steps(&first).len(), 1);
    assert_eq!(steps(&last).len(), 1);
    assert_eq!(all.claims().len(), 4);
    let mut paged: Vec<_> = first.claims().iter().chain(last.claims()).map(|c| &c.id).collect();
    let mut complete: Vec<_> = all.claims().iter().map(|c| &c.id).collect();
    paged.sort_unstable();
    complete.sort_unstable();
    assert_eq!(paged, complete);
}

#[test]
fn cursor_refuses_changed_query_archive_world_data_or_tenant() {
    let fixture = fixture();
    let (_, first) = fixture.call(&["--limit", "1"]);
    let cursor = first.page().unwrap().list.as_ref().unwrap().next_cursor.clone().unwrap();
    for extra in [["--geo", "A"], ["--lane", LANE]] {
        let (out, envelope) = fixture.call(&["--cursor", &cursor, extra[0], extra[1]]);
        expect_refusal(&out, &envelope, 346);
    }
    let (out, envelope) = verified(fixture.command(&["--cursor", &cursor]).env("FDCARE_TENANT", "other-tenant").output().unwrap());
    expect_refusal(&out, &envelope, 346);
    fixture.write_world(Digest32::blake3(b"different world data"));
    let (out, envelope) = fixture.call(&["--cursor", &cursor]);
    expect_refusal(&out, &envelope, 346);
    fixture.write_world(Digest32::blake3(b"synthetic demand world"));
    let config_path = fixture.root.join("demand.toml");
    let config = fs::read_to_string(&config_path).unwrap();
    fs::write(&config_path, config.replace(&fixture.archive.to_hex(), &Digest32::blake3(b"wrong archive").to_hex())).unwrap();
    let (out, envelope) = fixture.call(&["--cursor", &cursor]);
    expect_refusal(&out, &envelope, 235);
}

#[test]
fn changed_manifest_content_or_terms_refuse_without_recovery_writes() {
    for part in ["manifest", "content", "terms"] {
        let fixture = fixture();
        let capture = &fixture.captures[0];
        let path = match part {
            "manifest" => fixture.root.join("captures/manifests").join(format!("{}.jsonl", capture.digest())),
            "content" => fixture.root.join("captures/objects").join(capture.manifest.content_digest.to_hex()),
            _ => fixture.root.join("captures/objects").join(capture.manifest.terms_digest.to_hex()),
        };
        let mut bytes = fs::read(&path).unwrap();
        bytes[0] ^= 1;
        fs::write(&path, bytes).unwrap();
        let before = fingerprint(&fixture.root.join("captures"));
        let (out, envelope) = fixture.call(&[]);
        expect_refusal(&out, &envelope, if part == "manifest" { 235 } else { 251 });
        assert_eq!(before, fingerprint(&fixture.root.join("captures")));
    }
}

#[test]
fn missing_pins_bad_configuration_and_future_captures_fail_closed() {
    let fixture = fixture();
    let config_path = fixture.root.join("demand.toml");
    let original = fs::read_to_string(&config_path).unwrap();
    for config in [format!("{original}unexpected = true\n"), original.replace(WORLD, "shadow:W-demand")] {
        fs::write(&config_path, &config).unwrap();
        let (out, envelope) = fixture.call(&[]);
        expect_refusal(&out, &envelope, if config.contains("unexpected") { 251 } else { 308 });
    }
    fs::write(&config_path, &original).unwrap();
    fixture.write_config(&[fixture.captures[0].digest(), fixture.captures[0].digest()]);
    let (out, envelope) = fixture.call(&[]);
    expect_refusal(&out, &envelope, 251);
    fixture.write_config(&[Digest32::blake3(b"missing capture")]);
    let (out, envelope) = fixture.call(&[]);
    expect_refusal(&out, &envelope, 250);
    fs::write(&config_path, &original).unwrap();
    let (out, envelope) = verified(fixture.command(&[]).env("SOURCE_DATE_EPOCH", "250").output().unwrap());
    expect_refusal(&out, &envelope, 251);
    let (out, envelope) = verified(fixture.command(&[]).env_remove("FDCARE_DEMAND_CONFIG").output().unwrap());
    expect_refusal(&out, &envelope, 346);
}

#[test]
fn exposure_changes_refuse_and_count_bases_remain_separate() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    let first = Capture::new(Residence, "v1", 100, &[("A", "12000000,observed")]);
    let mut changed = Capture::new(Residence, "v2", 200, &[("A", "11000000,observed")]);
    changed.manifest.pop_vintage = Some("PEP-2026".into());
    let fixture = Fixture::new(vec![first, changed]);
    let (out, envelope) = fixture.call(&[]);
    expect_refusal(&out, &envelope, 726);
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &[("A", "12000000,observed")]),
        Capture::new(Occurrence, "v1", 150, &[("A", "50000000,observed")]),
        Capture::new(Residence, "v2", 200, &[("A", "11000000,observed")]),
        Capture::new(Occurrence, "v2", 250, &[("A", "60000000,observed")]),
    ]);
    let (out, envelope) = fixture.call(&[]);
    assert!(out.status.success());
    assert_eq!(steps(&envelope).len(), 2);
    let states: BTreeMap<_, _> = steps(&envelope).iter().map(|row| (text(object(row), "basis"), row)).collect();
    assert_eq!(revision_count(&envelope, states["Residence"], "removed"), 1);
    assert_eq!(revision_count(&envelope, states["Occurrence"], "added"), 10);
}

#[test]
fn usage_refusals_and_empty_queries_are_explicit() {
    let fixture = fixture();
    for args in [vec!["--since", "v2"], vec!["--lane", LANE, "--since", "absent"],
        vec!["--lane", "statcan-13-10-0768"], vec!["--geo", "not a region"],
        vec!["--limit", "0"], vec!["--cursor", "not-a-cursor"], vec!["unexpected"]]
    {
        let (out, envelope) = fixture.call(&args);
        expect_refusal(&out, &envelope, 346);
    }
    let (out, envelope) = fixture.call(&["--geo", "absent"]);
    assert!(out.status.success());
    assert!(steps(&envelope).is_empty());
    assert_eq!(text(demand(&envelope), "matching_steps"), "0");
    assert!(!envelope.page().unwrap().list.as_ref().unwrap().truncated);
}

#[cfg(unix)]
#[test]
fn symlinked_capture_tree_or_config_is_never_followed() {
    let fixture = fixture();
    let alias = fixture.root.join("alias.toml");
    std::os::unix::fs::symlink(fixture.root.join("demand.toml"), &alias).unwrap();
    let (out, envelope) = verified(fixture.command(&[]).env("FDCARE_DEMAND_CONFIG", &alias).output().unwrap());
    expect_refusal(&out, &envelope, 251);
    let alias = fixture.root.join("linked-captures");
    std::os::unix::fs::symlink(fixture.root.join("captures"), &alias).unwrap();
    let path = fixture.root.join("demand.toml");
    let config = fs::read_to_string(&path).unwrap();
    fs::write(&path, config.replace(&fixture.root.join("captures").display().to_string(), &alias.display().to_string())).unwrap();
    let (out, envelope) = fixture.call(&[]);
    expect_refusal(&out, &envelope, 251);
}

#[test]
fn byte_bounded_pages_return_every_complete_revision() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let regions: Vec<_> = (0..80).map(|n| format!("R{n:03}")).collect();
    let before: Vec<_> = regions.iter().map(|region| (region.as_str(), "12000000,observed")).collect();
    let after: Vec<_> = regions.iter().map(|region| (region.as_str(), "11000000,observed")).collect();
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &before),
        Capture::new(Residence, "v2", 200, &after),
    ]);
    let mut cursor = None;
    let mut seen = std::collections::BTreeSet::new();
    let mut pages = 0;
    loop {
        let mut args = vec!["--limit", "1000"];
        if let Some(cursor) = cursor.as_deref() { args.extend(["--cursor", cursor]); }
        let (out, envelope) = fixture.call(&args);
        assert!(out.status.success());
        assert!(out.stdout.len() <= 32 * 1024);
        assert_eq!(text(demand(&envelope), "matching_steps"), "80");
        assert_eq!(text(demand(&envelope), "returned_steps"), steps(&envelope).len().to_string());
        assert!(!steps(&envelope).is_empty(), "continuation made no progress");
        assert_eq!(envelope.claims().len(), steps(&envelope).len() * 2);
        for row in steps(&envelope) {
            assert!(seen.insert(text(object(row), "region").to_owned()), "duplicate revision");
            assert_eq!(revision_count(&envelope, row, "added"), 0);
            assert_eq!(revision_count(&envelope, row, "removed"), 1);
        }
        cursor = envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        pages += 1;
        if cursor.is_none() { break; }
        assert!(pages <= 80, "continuation failed to terminate");
    }
    assert!(pages > 1, "large page never exercised its byte bound");
    assert_eq!(seen, regions.into_iter().collect());
}

#[test]
fn authenticated_small_counts_rates_and_native_profiles_are_refused() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let fixture = fixture();
    let mut invalid_values: Vec<_> = (1..=9).map(|n| format!("{}000000,observed", n)).collect();
    invalid_values.extend(["-1000000,observed".to_owned(), "1500000,observed".to_owned()]);
    for value in invalid_values {
        // Stage exact hashes without invoking the importer in fixture setup:
        // the binary must independently reject the authenticated observation.
        let capture = Capture::new(Residence, "invalid-count", 400, &[("A", &value)]);
        fs::write(fixture.root.join("captures/manifests").join(format!("{}.jsonl", capture.digest())), capture.bytes()).unwrap();
        fs::write(fixture.root.join("captures/objects").join(capture.manifest.content_digest.to_hex()), &capture.content).unwrap();
        fs::write(fixture.root.join("captures/objects").join(capture.manifest.terms_digest.to_hex()), &capture.terms).unwrap();
        fixture.write_config(&[capture.digest()]);
        let (out, envelope) = fixture.call(&[]);
        expect_refusal(&out, &envelope, 255);
        assert!(!String::from_utf8(out.stdout).unwrap().contains(&value));
    }
    // A generic native capture has no aggregate resolver contract. No inferred
    // basis, adapter, source rule or observation schema may be supplied here.
    let capture = &fixture.captures[0];
    let mut native = fdcare_core::rights::source_manifest::SourceManifest::from_json_line(
        std::str::from_utf8(&capture.bytes()).unwrap(),
    ).unwrap();
    native.resolver = None;
    let bytes = format!("{}\n", native.to_canonical_json()).into_bytes();
    let pin = Digest32::blake3(&bytes);
    fs::write(fixture.root.join("captures/manifests").join(format!("{pin}.jsonl")), bytes).unwrap();
    fixture.write_config(&[pin]);
    let (out, envelope) = fixture.call(&[]);
    expect_refusal(&out, &envelope, 250);
}
