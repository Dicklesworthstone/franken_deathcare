//! Discovery and count inspection through the real binary and retained source
//! layouts. All input documents are synthetic fixtures, never live captures.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::claim::Color;
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass, KnowledgeState};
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

const WORLD: &str = "sim:W-demand-inspect";
const RESIDENCE: &str = "wonder-provisional-residence";
const OCCURRENCE: &str = "wonder-provisional-occurrence";
static NEXT: AtomicU64 = AtomicU64::new(1);

fn scratch(label: &str) -> PathBuf {
    loop {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp")
            .join(format!("{label}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        if !root.exists() {
            fs::create_dir_all(&root).unwrap();
            return root.canonicalize().unwrap();
        }
    }
}

struct Capture { manifest: SourceManifest, content: Vec<u8>, terms: Vec<u8> }

impl Capture {
    fn new(source: DemandSource, vintage: &str, release: i64, rows: &[(&str, &str)]) -> Self {
        let mut text = format!("{OBSERVATION_HEADER}\n");
        for (region, value) in rows {
            text.push_str(&format!("q-deaths,2026-10,{},{region},30,{value}\n", source.measurand()));
        }
        let content = text.into_bytes();
        let terms = b"Synthetic confirmed WONDER terms for count inspection tests".to_vec();
        let content_digest = Digest32::blake3(&content);
        let terms_digest = Digest32::blake3(&terms);
        let policy = source_policy("1.02", source.lane()).unwrap();
        let manifest = SourceManifest {
            wire_version: ManifestVersion::V2, content_len: Some(content.len() as u64),
            source_id: "1.02".into(), resolver_lane: source.lane().into(), adapter: ADAPTER_ID.into(),
            endpoint_url: "https://wonder.cdc.gov/mcd-icd10-provisional.html".into(),
            fetched: DcInstant::from_secs(release + 1).unwrap(),
            release_available_lo: DcInstant::from_secs(release).unwrap(),
            pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(86_400)).unwrap(),
            data_vintage: vintage.into(), pop_vintage: Some("PEP-2025".into()),
            content_digest, terms_digest,
            content_sha256: Sha256::digest(&content), terms_sha256: Sha256::digest(&terms),
            rights: policy.rights(content_digest, terms_digest), lane: policy.licence_lane,
            edition: Some("source-edition-a".into()), access: AccessState::OperatorControlled,
            acquisition: None, pii_stripped_attestation: None, freshness: FreshnessState::Current,
            max_age_seconds: policy.max_age_seconds,
        };
        Self { manifest, content, terms }
    }

    fn fetched_at(&mut self, seconds: i64) {
        self.manifest.fetched = DcInstant::from_secs(seconds).unwrap();
        self.manifest.pull_date_utc = CivilDate::from_unix_days(seconds.div_euclid(86_400)).unwrap();
    }

    fn bytes(&self) -> Vec<u8> { self.manifest.to_canonical_bytes().unwrap() }
    fn digest(&self) -> Digest32 { Digest32::blake3(&self.bytes()) }
}

struct Fixture { root: PathBuf, captures: Vec<Capture>, archive: Digest32 }

impl Fixture {
    fn new(captures: Vec<Capture>) -> Self {
        let root = scratch("demand-inspect");
        fs::create_dir_all(root.join("captures/manifests")).unwrap();
        fs::create_dir_all(root.join("captures/objects")).unwrap();
        let mut archive = DemandArchive::new();
        for capture in &captures {
            fs::write(root.join("captures/manifests").join(format!("{}.jsonl", capture.digest())), capture.bytes()).unwrap();
            fs::write(root.join("captures/objects").join(capture.manifest.content_digest.to_hex()), &capture.content).unwrap();
            fs::write(root.join("captures/objects").join(capture.manifest.terms_digest.to_hex()), &capture.terms).unwrap();
            archive.import_aggregate(capture.digest(), &capture.bytes(), &capture.content, &capture.terms).unwrap();
        }
        let fixture = Self { root, captures, archive: archive.replay_digest() };
        fixture.write_world(Digest32::blake3(b"synthetic demand inspection world"));
        fixture.write_config(&fixture.captures.iter().map(Capture::digest).collect::<Vec<_>>(), fixture.archive);
        fixture
    }

    fn write_world(&self, pin: Digest32) {
        let catalog = WorldCatalog::new(vec![WorldDescriptor::new(WorldSelector::parse(WORLD).unwrap(), pin).unwrap()]).unwrap();
        fs::write(self.root.join("worlds.toml"), catalog.to_toml()).unwrap();
    }

    fn write_config(&self, pins: &[Digest32], archive: Digest32) {
        let manifests = pins.iter().map(|pin| format!("\"{pin}\"")).collect::<Vec<_>>().join(",");
        fs::write(self.root.join("demand.toml"), format!(
            "schema = \"fdcare.demand-read/1\"\nworld = \"{WORLD}\"\ningest_root = \"{}\"\narchive_digest = \"{archive}\"\nmanifests = [{manifests}]\n",
            self.root.join("captures").display(),
        )).unwrap();
    }

    fn call(&self, args: &[&str], exit: i32) -> (Output, Envelope) { self.call_at(args, exit, 1000, &[]) }

    fn call_at(&self, args: &[&str], exit: i32, seconds: i64, extra: &[(&str, &str)]) -> (Output, Envelope) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().current_dir(&self.root).args(args).arg("--json")
            .env("FDCARE_WORLD", WORLD).env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
            .env("FDCARE_DEMAND_CONFIG", self.root.join("demand.toml"))
            .env("SOURCE_DATE_EPOCH", seconds.to_string());
        for (key, value) in extra { command.env(key, value); }
        verified(command.output().unwrap(), exit)
    }
}

fn verified(output: Output, exit: i32) -> (Output, Envelope) {
    let text = std::str::from_utf8(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(exit), "{text}\n{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stdout.len() <= 32_769, "sealed output exceeded its envelope budget");
    let envelope = Envelope::decode_and_verify(text.trim(), &VerifyOptions {
        require_certificate: true, ..VerifyOptions::default()
    }).unwrap_or_else(|error| panic!("{error}: {text}\n{}", String::from_utf8_lossy(&output.stderr)));
    (output, envelope)
}

fn object(value: &JsonValue) -> &JsonObject { value.as_object().expect("object") }
fn text<'a>(value: &'a JsonObject, key: &str) -> &'a str { value.get(key).and_then(JsonValue::as_str).expect(key) }
fn demand(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("demand").unwrap()) }
fn rows(envelope: &Envelope) -> &[JsonValue] { demand(envelope).get("rows").and_then(JsonValue::as_array).unwrap() }
fn next(envelope: &Envelope) -> Option<String> { envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone() }
fn selected(envelope: &Envelope) -> &JsonObject { object(demand(envelope).get("selected_capture").unwrap()) }

fn recorded_count(envelope: &Envelope, row: &JsonValue) -> u64 {
    let id = text(object(row), "claim_ref");
    let claim = envelope.claims().iter().find(|claim| claim.id == id).expect("complete typed count claim");
    assert_eq!(claim.evidence_class, EvidenceClass::Assertion { source: AssertionSource::Extraction });
    assert_eq!(claim.color, Color::Red);
    assert_eq!(claim.state, KnowledgeState::Known);
    assert_eq!(claim.family, FamilyKind::World);
    assert_eq!(claim.unit, "count:deaths");
    assert_eq!(claim.calibration, "Uncalibrated");
    assert!(claim.provenance.synthetic);
    assert_eq!(claim.support, format!("recorded-source-selector:{}", text(object(row), "selector_digest")));
    assert_eq!(claim.as_of, text(demand(envelope), "as_of"));
    assert!(object(row).get("count").is_none(), "domain numbers must remain typed claims");
    let EnvelopeClaimRepr::Interval { lo: Some(lo), hi: Some(hi), kind } = &claim.repr else {
        panic!("recorded count lacks its exact typed interval");
    };
    assert_eq!(lo, hi);
    assert_eq!(kind, "Enclosure");
    assert!(*lo >= 0.0 && *lo <= (1_u64 << 53) as f64 && lo.fract() == 0.0);
    *lo as u64
}

fn refusal(envelope: &Envelope, code: u16) {
    assert_eq!(envelope.refusal().unwrap().code.as_u16(), code);
    assert!(envelope.refusal().unwrap().fix_cmd.is_some());
    assert!(envelope.claims().is_empty());
}

fn fingerprint(root: &Path) -> BTreeMap<PathBuf, Digest32> {
    fn visit(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Digest32>) {
        let meta = fs::symlink_metadata(path).unwrap();
        if meta.is_dir() {
            for entry in fs::read_dir(path).unwrap() { visit(root, &entry.unwrap().path(), out); }
        } else if meta.is_file() {
            out.insert(path.strip_prefix(root).unwrap().to_path_buf(), Digest32::blake3(&fs::read(path).unwrap()));
        }
    }
    let mut out = BTreeMap::new();
    visit(root, root, &mut out);
    out
}

#[test]
fn demand_rejects_overwritten_sources_and_pages_before_opening_inputs() {
    let fixture = Fixture::new(vec![Capture::new(
        DemandSource::WonderProvisionalResidence,
        "v1",
        200,
        &[("US-TX", "15000000,observed")],
    )]);
    let before = fingerprint(&fixture.root);
    for args in [
        vec!["demand", "lanes", "--source=1.02", "--source", RESIDENCE],
        vec!["demand", "vintage", "list", "--limit", "0", "--limit=1"],
        vec![
            "demand",
            "show",
            "--geo",
            "US-TX",
            "--basis",
            "Residence",
            "--source",
            OCCURRENCE,
            "--source",
            RESIDENCE,
        ],
        vec!["demand", "revisions", "--limit=10", "--limit", "10"],
        vec!["demand", "revisions", "--cursor=bad", "--cursor", "other"],
    ] {
        let (_, bad) = fixture.call(&args, 2);
        refusal(&bad, 346);
        let fix = bad.refusal().unwrap().fix_cmd.as_ref().unwrap();
        assert_eq!(fix.verb, bad.verb());
        assert_eq!(fix.argv, ["--help"]);
        assert!(bad.data().get("demand").is_none());
        let (_, no_archive) = fixture.call_at(
            &args,
            2,
            1000,
            &[("FDCARE_DEMAND_CONFIG", "/missing/never-open-this-archive")],
        );
        refusal(&no_archive, 346);
    }
    assert_eq!(fingerprint(&fixture.root), before);
}

#[test]
fn aggregate_discovery_and_counts_keep_basis_support_and_provenance() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v2", 200, &[("US-TX", "15000000,observed"), ("US-ZERO", "0,observed")]),
        Capture::new(Occurrence, "v3", 150, &[("US-TX", "21000000,observed")]),
        Capture::new(Residence, "v10", 100, &[("US-TX", "12000000,observed")]),
    ]);
    let before = fingerprint(&fixture.root);
    let (_, lanes) = fixture.call(&["demand", "lanes"], 0);
    assert_eq!(rows(&lanes).len(), 2);
    let lane = rows(&lanes).iter().map(object).find(|row| text(row, "basis") == "Residence").unwrap();
    assert_eq!(text(lane, "retained_vintages"), "2");
    assert_eq!(text(lane, "state"), "Unknown");
    assert_eq!(text(object(lane.get("latest").unwrap()), "vintage"), "v2");
    assert_eq!(lane.get("next_expected"), Some(&JsonValue::Null));
    assert_eq!(lane.get("cube_end"), Some(&JsonValue::Null));
    let (_, vintages) = fixture.call(&["demand", "vintage", "list", "--source", RESIDENCE], 0);
    let names: Vec<_> = rows(&vintages).iter().map(|row| text(object(object(row).get("capture").unwrap()), "vintage")).collect();
    assert_eq!(names, ["v10", "v2"], "release chronology must not sort opaque vintage names");
    let (_, counts) = fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Residence"], 0);
    assert_eq!(recorded_count(&counts, &rows(&counts)[0]), 15);
    assert_eq!(text(demand(&counts), "profile"), "aggregate");
    assert!(counts.anchor().heads.is_empty());
    assert_eq!(counts.anchor().freshness, AnchorFreshness::Unknown);
    let support = object(object(&rows(&counts)[0]).get("support").unwrap());
    assert_eq!(text(support, "region"), "US-TX");
    assert_eq!(text(support, "question"), "q-deaths");
    assert_eq!(text(support, "slot"), "2026-10");
    assert_eq!(text(support, "horizon_days"), "30");
    assert_eq!(text(support, "population_vintage"), "PEP-2025");
    assert_eq!(text(selected(&counts), "freshness_at_read"), "Unknown");
    let claim = &counts.claims()[0];
    assert_eq!(claim.provenance.edition.as_deref(), Some("source-edition-a"));
    for reference in [format!("archive:{}", fixture.archive), format!("manifest:{}", fixture.captures[0].digest()),
        format!("content:{}", fixture.captures[0].manifest.content_digest), format!("terms:{}", fixture.captures[0].manifest.terms_digest)] {
        assert!(claim.provenance.evidence_refs.contains(&reference));
    }
    let (_, occurrence) = fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Occurrence"], 0);
    assert_eq!(recorded_count(&occurrence, &rows(&occurrence)[0]), 21);
    let (_, zero) = fixture.call(&["demand", "show", "--geo", "US-ZERO", "--basis", "residence", "--source", "1.02"], 0);
    assert_eq!(recorded_count(&zero, &rows(&zero)[0]), 0);
    refusal(&fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Residence", "--source", OCCURRENCE], 3).1, 101);
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn historical_cut_checks_capture_availability_and_preserves_absence() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let mut later = Capture::new(Residence, "v-later", 200, &[("US-OTHER", "21000000,observed"), ("US-GONE", ",withdrawn")]);
    later.fetched_at(250);
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v-earlier", 100, &[("US-TX", "12000000,observed"), ("US-GONE", "18000000,observed")]), later,
    ]);
    let (_, old) = fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Residence", "--as-of", "249"], 0);
    assert_eq!(recorded_count(&old, &rows(&old)[0]), 12);
    assert_eq!(text(selected(&old), "vintage"), "v-earlier");
    assert_eq!(demand(&old).get("historical"), Some(&JsonValue::Bool(true)));
    assert_ne!(text(demand(&old), "as_of"), text(demand(&old), "observed_at"));
    let (_, absent) = fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Residence", "--as-of", "250"], 4);
    assert!(rows(&absent).is_empty() && absent.claims().is_empty());
    assert_eq!(text(demand(&absent), "selection_state"), "Absent");
    assert_eq!(text(selected(&absent), "vintage"), "v-later");
    let (_, missing) = fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Residence", "--as-of", "100"], 4);
    assert_eq!(text(demand(&missing), "selection_state"), "Missing");
    assert_eq!(demand(&missing).get("selected_capture"), Some(&JsonValue::Null));
    assert!(rows(&missing).is_empty() && missing.claims().is_empty());
    let (_, withdrawn) = fixture.call(&["demand", "show", "--geo", "US-GONE", "--basis", "Residence"], 4);
    assert_eq!(text(object(&rows(&withdrawn)[0]), "state"), "Withdrawn");
    assert!(withdrawn.claims().is_empty());
    let (_, lanes) = fixture.call(&["demand", "lanes"], 4);
    let missing_lane = rows(&lanes).iter().map(object).find(|row| text(row, "basis") == "Occurrence").unwrap();
    assert_eq!(text(missing_lane, "state"), "Missing");
    assert_eq!(missing_lane.get("latest"), Some(&JsonValue::Null));
    let (_, history) = fixture.call(&["demand", "vintage", "list", "--source", OCCURRENCE], 4);
    assert_eq!(text(demand(&history), "selection_state"), "Missing");
    assert!(rows(&history).is_empty());
    assert!(history.claims().is_empty());
    assert!(history.next_actions().is_empty());
    assert!(next(&history).is_none());
    refusal(&fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Residence", "--as-of", "1001"], 2).1, 346);
}

#[test]
fn suppressed_history_masks_all_counts_even_behind_geography_and_time_filters() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &[("US-TX", "12000000,observed")]),
        Capture::new(Residence, "v2", 200, &[("US-HIDDEN", ",suppressed")]),
        Capture::new(Residence, "v3", 300, &[("US-TX", "20000000,observed"), ("US-ZERO", "0,observed")]),
        Capture::new(Occurrence, "v3", 300, &[("US-TX", "61000000,observed")]),
    ]);
    let before = fingerprint(&fixture.root);
    for args in [
        vec!["demand", "show", "--geo", "US-TX", "--basis", "Residence"],
        vec!["demand", "show", "--geo", "US-TX", "--basis", "Residence", "--as-of", "150"],
        vec!["demand", "show", "--geo", "US-ZERO", "--basis", "Residence"],
    ] {
        let (_, protected) = fixture.call(&args, 4);
        assert!(protected.claims().is_empty());
        assert_eq!(text(object(&rows(&protected)[0]), "state"), "Protected");
        assert_eq!(object(&rows(&protected)[0]).get("claim_ref"), Some(&JsonValue::Null));
    }
    let (_, suppressed) = fixture.call(&["demand", "show", "--geo", "US-HIDDEN", "--basis", "Residence", "--as-of", "250"], 4);
    assert_eq!(text(object(&rows(&suppressed)[0]), "state"), "Suppressed");
    assert!(suppressed.claims().is_empty());
    let (_, vintages) = fixture.call(&["demand", "vintage", "list", "--source", RESIDENCE, "--limit", "1"], 0);
    assert_eq!(object(&rows(&vintages)[0]).get("numeric_counts_withheld"), Some(&JsonValue::Bool(true)));
    let (_, occurrence) = fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Occurrence"], 0);
    assert_eq!(recorded_count(&occurrence, &rows(&occurrence)[0]), 61);
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn continuation_binds_verb_source_tenant_world_archive_and_original_time() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &[("US-TX", "12000000,observed")]),
        Capture::new(Residence, "v2", 200, &[("US-TX", "15000000,observed")]),
        Capture::new(Residence, "v3", 300, &[("US-TX", "18000000,observed")]),
    ]);
    let (_, first) = fixture.call(&["demand", "vintage", "list", "--source", RESIDENCE, "--limit", "1"], 0);
    let cursor = next(&first).unwrap();
    let skip = format!("{}:2", cursor.strip_suffix(":1").unwrap());
    refusal(&fixture.call(&["demand", "vintage", "list", "--source", RESIDENCE, "--cursor", &skip], 2).1, 346);
    let continuation = ["demand", "vintage", "list", "--source", RESIDENCE, "--cursor", &cursor];
    let (_, later) = fixture.call_at(&continuation, 0, 20_000_000, &[]);
    assert_eq!(rows(&later).len(), 2);
    assert_eq!(text(demand(&later), "observed_at"), text(demand(&first), "observed_at"));
    assert_eq!(text(demand(&later), "as_of"), text(demand(&first), "as_of"));
    assert!(next(&later).is_none());
    for args in [
        vec!["demand", "vintage", "list", "--source", "1.02", "--cursor", &cursor],
        vec!["demand", "lanes", "--source", RESIDENCE, "--cursor", &cursor],
        vec!["demand", "show", "--geo", "US-TX", "--basis", "Residence", "--source", RESIDENCE, "--cursor", &cursor],
    ] { refusal(&fixture.call(&args, 2).1, 346); }
    refusal(&fixture.call_at(&continuation, 2, 1000, &[("FDCARE_TENANT", "other-tenant")]).1, 346);
    refusal(&fixture.call_at(&continuation, 2, 999, &[]).1, 346);
    fixture.write_world(Digest32::blake3(b"changed world data"));
    refusal(&fixture.call(&continuation, 2).1, 346);
    fixture.write_world(Digest32::blake3(b"synthetic demand inspection world"));
    let mut changed = DemandArchive::new();
    for capture in &fixture.captures[1..] {
        changed.import_aggregate(capture.digest(), &capture.bytes(), &capture.content, &capture.terms).unwrap();
    }
    fixture.write_config(&fixture.captures[1..].iter().map(Capture::digest).collect::<Vec<_>>(), changed.replay_digest());
    refusal(&fixture.call(&continuation, 2).1, 346);
}

#[test]
fn source_age_uses_release_not_recapture_and_old_cuts_cannot_hide_corruption() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let mut old = Capture::new(Residence, "old-release", 100, &[("US-TX", "12000000,observed")]);
    let fetched = 100 + i64::try_from(old.manifest.max_age_seconds).unwrap();
    old.fetched_at(fetched);
    let fixture = Fixture::new(vec![old]);
    let (_, stale) = fixture.call_at(&["demand", "show", "--geo", "US-TX", "--basis", "Residence"], 4, fetched + 2, &[]);
    assert_eq!(text(selected(&stale), "freshness_at_capture"), "Current");
    assert_eq!(text(selected(&stale), "freshness_at_read"), "Stale");
    assert_eq!(recorded_count(&stale, &rows(&stale)[0]), 12);
    let old_cut = ["demand", "show", "--geo", "US-TX", "--basis", "Residence", "--as-of", "150"];
    // Aggregate reads check the pinned manifest first (235), then the
    // manifest's binding to its content and terms (251). Exercise both
    // stages on fresh stores so one broken input cannot mask another.
    enum Damage { Manifest, Content, SubstitutedCount, SharedTerms }
    for part in [Damage::Manifest, Damage::Content, Damage::SubstitutedCount, Damage::SharedTerms] {
        let fixture = Fixture::new(vec![
            Capture::new(Residence, "v1", 100, &[("US-TX", "12000000,observed")]),
            Capture::new(Residence, "v2", 200, &[("US-TX", "15000000,observed")]),
        ]);
        let (_, valid) = fixture.call(&old_cut, 0);
        assert_eq!(text(selected(&valid), "vintage"), "v1");
        assert_eq!(recorded_count(&valid, &rows(&valid)[0]), 12);
        let later = &fixture.captures[1];
        let objects = fixture.root.join("captures/objects");
        let mut damaged = b"changed later capture bytes".to_vec();
        let (path, expected) = match part {
            Damage::Manifest => (fixture.root.join(format!("captures/manifests/{}.jsonl", later.digest())), 235),
            Damage::SharedTerms => (objects.join(later.manifest.terms_digest.to_hex()), 251),
            Damage::Content => (objects.join(later.manifest.content_digest.to_hex()), 251),
            Damage::SubstitutedCount => {
                damaged = Capture::new(Residence, "v2", 200, &[("US-TX", "16000000,observed")]).content;
                assert_eq!(damaged.len(), later.content.len());
                assert_ne!(damaged, later.content);
                (objects.join(later.manifest.content_digest.to_hex()), 251)
            }
        };
        fs::write(path, damaged).unwrap();
        let before = fingerprint(&fixture.root);
        let (_, rejected) = fixture.call(&old_cut, 8);
        refusal(&rejected, expected);
        assert!(rejected.data().get("demand").is_none());
        assert_eq!(before, fingerprint(&fixture.root));
    }
}

#[test]
fn dense_vintage_pages_fit_sealed_envelopes_and_resume_every_capture() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let fixture = Fixture::new((0..48).map(|index| Capture::new(Residence, &format!("v-{index:03}"), 100 + index,
        &[("US-TX", "12000000,observed")])).collect());
    let before = fingerprint(&fixture.root);
    let (_, mut page) = fixture.call(&["demand", "vintage", "list", "--source", RESIDENCE, "--limit", "1000"], 0);
    assert!(page.page().unwrap().list.as_ref().unwrap().truncated);
    let mut seen = BTreeSet::new();
    loop {
        for row in rows(&page) {
            assert!(seen.insert(text(object(object(row).get("capture").unwrap()), "manifest").to_owned()));
        }
        let Some(cursor) = next(&page) else { break; };
        page = fixture.call(&["demand", "vintage", "list", "--source", RESIDENCE, "--limit", "1000", "--cursor", &cursor], 0).1;
    }
    assert_eq!(seen, fixture.captures.iter().map(|capture| capture.digest().to_hex()).collect());
    assert_eq!(seen.len(), 48);
    assert_eq!(before, fingerprint(&fixture.root));
}


mod native {
    use super::*;
    use fdcare_core::rights::native_wonder::{SourceCount, WonderBasis, WonderMetadata, parse_export};
    use fdcare_core::rights::source_manifest::{CaptureStatus, SourceManifest, wire::parse_civil_date_iso};
    use fdcare_core::rights::{InputRole, LicenceLane, LineageNode, OdblClass, SourceEditionId, SourceRights};
    use fdcare_world::demand::{NativeCellKey, NativeDemandSeries, NativeWonderArchive, NativeWonderInput};

    const WORLD: &str = "sim:W-native-demand-inspect";
    const LANE: &str = RESIDENCE;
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
                let rate = if matches!(*count, "Suppressed" | "*") { "Suppressed" } else { "Unreliable" };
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

        fn call(&self, args: &[&str], exit: i32) -> (Output, Envelope) {
            self.call_at(args, exit, 1_800_000_000)
        }

        fn call_at(&self, args: &[&str], exit: i32, seconds: i64) -> (Output, Envelope) {
            let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
            command.env_clear().current_dir(&self.root).args(args).arg("--json")
                .env("FDCARE_WORLD", WORLD).env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
                .env("FDCARE_DEMAND_CONFIG", self.root.join("demand.toml"))
                .env("SOURCE_DATE_EPOCH", seconds.to_string());
            verified(command.output().unwrap(), exit)
        }
    }

    fn date(value: &str) -> CivilDate { parse_civil_date_iso(value, None).unwrap() }

    #[test]
    fn native_count_inspection_retains_exact_query_and_original_input_provenance() {
        let mut occurrence = Capture::new("2026-11-02", &[("01001", "2026-01", "61")]);
        occurrence.replace_metadata("\"residence\"", "\"occurrence\"");
        let mut latest = Capture::new("2026-11-02", &[
            ("01001", "2026-01", "11"), ("01001", "2026-02", "0"),
            ("01003", "2026-01", "Missing"), ("01005", "2026-01", "Not Applicable"),
        ]);
        // The real TSV parser uses Withheld for a population denominator, not
        // for a mortality count. Retain that distinction through the CLI read.
        latest.data = std::str::from_utf8(&latest.data).unwrap()
            .replace("11\t100000\tUnreliable\n", "11\tSuppressed\tUnreliable\n").into_bytes();
        latest.rebind();
        let fixture = Fixture::new(vec![
            Capture::new("2026-11-01", &[("01001", "2026-01", "12")]),
            latest, occurrence,
        ]);
        let before = fingerprint(&fixture.root);
        let (_, lanes) = fixture.call(&["demand", "lanes"], 0);
        assert_eq!(rows(&lanes).len(), 2);
        let lane = rows(&lanes).iter().map(object).find(|row| text(row, "basis") == "Residence").unwrap();
        assert_eq!(text(lane, "cube_end"), "2026-02");
        assert_eq!(lane.get("next_expected"), Some(&JsonValue::Null));
        assert_eq!(text(lane, "state"), "Unknown");
        let (_, vintages) = fixture.call(&["demand", "vintage", "list", "--source", RESIDENCE], 0);
        let names: Vec<_> = rows(&vintages).iter().map(|row| text(object(object(row).get("capture").unwrap()), "vintage")).collect();
        assert_eq!(names, ["2026-11-01", "2026-11-02"]);
        let (_, counts) = fixture.call(&["demand", "show", "--geo", "01001", "--basis", "Residence"], 0);
        assert_eq!(text(demand(&counts), "profile"), "native_wonder");
        assert_eq!(rows(&counts).len(), 2);
        assert_eq!(recorded_count(&counts, &rows(&counts)[0]), 11);
        assert_eq!(recorded_count(&counts, &rows(&counts)[1]), 0);
        let capture = &fixture.captures[1];
        let metadata = selected(&counts);
        assert_eq!(text(metadata, "vintage"), "2026-11-02");
        assert_eq!(text(metadata, "edition"), EDITION);
        assert_eq!(text(metadata, "population_vintage"), "PEP-2025");
        assert_eq!(metadata.get("release_available_lower_micros"), Some(&JsonValue::Null));
        assert_eq!(text(metadata, "freshness_at_read"), "Unknown");
        let native = object(metadata.get("native").unwrap());
        assert_eq!(text(native, "lineage_digest"), capture.lineage().digest().to_hex());
        let batch = parse_export(&capture.data, WonderMetadata::from_toml(&capture.metadata).unwrap(),
            &capture.counties, &capture.terms).unwrap();
        assert_eq!(batch.rows().iter().find(|row| row.county_fips == "01001" && row.month == "2026-01")
            .unwrap().population, SourceCount::Withheld);
        assert_eq!(text(object(counts.data().get("reliability").unwrap()), "state"), "Unavailable");
        assert_eq!(text(native, "normalized_digest"), batch.normalized_digest().to_hex());
        let inputs = native.get("inputs").and_then(JsonValue::as_array).unwrap();
        let roles = ["NativeTsv", "InterpretationSidecar", "CountyCatalog", "Terms", "CapturedSourceRegistry"];
        assert_eq!(inputs.len(), roles.len());
        for ((input, role), bytes) in inputs.iter().zip(roles).zip(capture.parts()) {
            assert_eq!(text(object(input), "role"), role);
            assert_eq!(text(object(input), "digest"), Digest32::blake3(bytes).to_hex());
        }
        for row in rows(&counts) {
            let support = object(object(row).get("support").unwrap());
            let series = capture.series("01001", text(support, "month"));
            assert_eq!(text(object(row), "selector_digest"), series.digest().to_hex());
            assert_eq!(text(support, "query_support_digest"), series.query_support.to_hex());
            assert_eq!(text(support, "county_catalog_sha256"), series.county_catalog_sha256.to_string());
            assert_eq!(text(support, "county_fips"), "01001");
            assert_eq!(text(support, "population_vintage"), "PEP-2025");
            assert_eq!(text(support, "edition"), EDITION);
            assert!(support.get("population").is_none() && support.get("crude_rate").is_none());
            assert!(object(row).get("population").is_none() && object(row).get("rate").is_none());
            let claim = counts.claims().iter().find(|claim| claim.id == text(object(row), "claim_ref")).unwrap();
            for bytes in capture.parts() {
                assert!(claim.provenance.evidence_refs.contains(&format!("source-input:{}", Digest32::blake3(bytes))));
            }
            assert!(claim.provenance.evidence_refs.contains(&format!("lineage:{}", capture.lineage().digest())));
            assert!(claim.provenance.evidence_refs.contains(&format!("archive:{}", fixture.archive)));
            assert_eq!(claim.provenance.edition.as_deref(), Some(EDITION));
        }
        for (geo, state) in [("01003", "Missing"), ("01005", "NotApplicable")] {
            let (_, missing) = fixture.call(&["demand", "show", "--geo", geo, "--basis", "Residence"], 4);
            assert_eq!(text(object(&rows(&missing)[0]), "state"), state);
            assert!(missing.claims().is_empty());
        }
        let (_, occurrence) = fixture.call(&["demand", "show", "--geo", "01001", "--basis", "Occurrence"], 0);
        assert_eq!(recorded_count(&occurrence, &rows(&occurrence)[0]), 61);
        refusal(&fixture.call(&["demand", "show", "--geo", "US-TX", "--basis", "Residence"], 2).1, 346);
        assert_eq!(before, fingerprint(&fixture.root));
    }

    #[test]
    fn native_historical_selection_keeps_later_protection_and_authenticates_every_capture() {
        for marker in ["Suppressed", "*"] {
            let fixture = Fixture::new(vec![
                Capture::new("2026-11-01", &[("01001", "2026-01", "12")]),
                Capture::new("2026-11-02", &[("01003", "2026-01", marker)]),
                Capture::new("2026-11-03", &[("01001", "2026-01", "20")]),
            ]);
            let cut = fixture.captures[0].manifest.fetched.as_micros().div_euclid(1_000_000);
            let earlier = (cut - 1).to_string();
            let cut = cut.to_string();
            let before = fingerprint(&fixture.root);
            let (_, missing) = fixture.call(&["demand", "show", "--geo", "01001", "--basis", "Residence", "--as-of", &earlier], 4);
            assert_eq!(text(demand(&missing), "selection_state"), "Missing");
            assert!(rows(&missing).is_empty() && missing.claims().is_empty());
            for args in [
                vec!["demand", "show", "--geo", "01001", "--basis", "Residence", "--as-of", &cut],
                vec!["demand", "show", "--geo", "01001", "--basis", "Residence"],
            ] {
                let (_, protected) = fixture.call(&args, 4);
                assert_eq!(text(object(&rows(&protected)[0]), "state"), "Protected");
                assert!(protected.claims().is_empty());
            }
            let (_, historical) = fixture.call(&["demand", "show", "--geo", "01001", "--basis", "Residence", "--as-of", &cut], 4);
            assert_eq!(text(selected(&historical), "vintage"), "2026-11-01");
            assert_eq!(before, fingerprint(&fixture.root));
            let sidecar = fixture.cas_path(Digest32::blake3(&fixture.captures[1].metadata));
            fs::write(sidecar, b"changed hidden later interpretation bytes").unwrap();
            let before = fingerprint(&fixture.root);
            refusal(&fixture.call(&["demand", "show", "--geo", "01001", "--basis", "Residence", "--as-of", &cut], 8).1, 235);
            assert_eq!(before, fingerprint(&fixture.root));
        }
    }

    #[test]
    fn native_count_pages_charge_claims_and_resume_each_complete_month() {
        let months: Vec<_> = (0..60).map(|index| format!("{}-{:02}", 2020 + index / 12, index % 12 + 1)).collect();
        let input: Vec<_> = months.iter().map(|month| ("01001", month.as_str(), "20")).collect();
        let fixture = Fixture::new(vec![Capture::new("2026-11-01", &input)]);
        let before = fingerprint(&fixture.root);
        let (_, mut page) = fixture.call(&["demand", "show", "--geo", "01001", "--basis", "Residence", "--limit", "1000"], 0);
        assert!(page.page().unwrap().list.as_ref().unwrap().truncated);
        assert!(rows(&page).len() < months.len());
        let observed = text(demand(&page), "observed_at").to_owned();
        let mut seen = BTreeSet::new();
        let mut claims = BTreeSet::new();
        loop {
            assert_eq!(rows(&page).len(), page.claims().len(), "a complete row must travel with its typed count");
            assert_eq!(text(demand(&page), "observed_at"), observed);
            for row in rows(&page) {
                assert_eq!(recorded_count(&page, row), 20);
                assert!(seen.insert(text(object(object(row).get("support").unwrap()), "month").to_owned()));
                assert!(claims.insert(text(object(row), "claim_ref").to_owned()));
            }
            let Some(cursor) = next(&page) else { break; };
            page = fixture.call_at(&["demand", "show", "--geo", "01001", "--basis", "Residence", "--limit", "1000", "--cursor", &cursor], 0, 1_900_000_000).1;
        }
        assert_eq!(seen, months.into_iter().collect());
        assert_eq!(claims.len(), 60);
        assert_eq!(before, fingerprint(&fixture.root));
    }
}
