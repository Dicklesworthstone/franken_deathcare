//! Source status through the real CLI, authenticated filesystem store and source
//! capture decoder. Every input is synthetic; no live-source or release gate is claimed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::claim::Color;
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass, KnowledgeState};
use fdcare_cli::envelope::{AnchorFreshness, Envelope, EnvelopeClaimRepr, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, Sha256, SourceId, TenantId, VintageRef, WorldKind};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER, SourceManifest, source_policy};
use fdcare_core::rights::{AccessState, FreshnessState, LicenceLane};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{AppendRequest, CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordKind, RecordTime};
use fdcare_ledger::tape::{LaneId, LaneState, Section10Lane, SnapshotId, TapeEntry, TapeEntryId};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const WORLD: &str = "sim:W-source-status";
const TENANT: &str = "source-status-operator";
const PRIVATE_VALUE: &str = "654321987000";
const DAY: i64 = 86_400;
static NEXT: AtomicU64 = AtomicU64::new(1);

struct Capture {
    manifest: SourceManifest,
    content: Vec<u8>,
    terms: Vec<u8>,
    backed: bool,
    recorded: Option<i64>,
    offset_bound_us: u64,
}

impl Capture {
    fn new(source_id: &str, lane: &str, vintage: &str, release: i64) -> Self {
        let policy = source_policy(source_id, lane).unwrap();
        let wonder = policy.licence_lane == LicenceLane::WonderSuppressed;
        let measurand = match lane {
            "wonder-provisional-residence" => "deaths.provisional.residence",
            "wonder-provisional-occurrence" => "deaths.provisional.occurrence",
            "wonder-final-annual" => "deaths.annual",
            "statcan-13-10-0768" => "deaths.canada",
            "issuer-kpi-sci-carriage" => "issuer.revenue",
            _ => "cpi.price-index",
        };
        let value = if wonder { "12000000" } else { PRIVATE_VALUE };
        let content = format!("{OBSERVATION_HEADER}\nq-source-status,synthetic-period,{measurand},US,30,{value},observed\n").into_bytes();
        let terms = b"Synthetic retained terms. Private fixture terms must never be displayed.".to_vec();
        let content_digest = Digest32::blake3(&content);
        let terms_digest = Digest32::blake3(&terms);
        let endpoint = match source_id {
            "1.01" | "1.02" => "https://wonder.cdc.gov/synthetic-source",
            "1.22" => "https://www150.statcan.gc.ca/synthetic-source",
            "7.02" | "7.03" => "https://www.sec.gov/synthetic-source",
            _ => "https://api.bls.gov/publicAPI/v2/timeseries/data/SEGD02",
        };
        Self {
            manifest: SourceManifest {
                wire_version: ManifestVersion::V2, content_len: Some(content.len() as u64),
                source_id: source_id.into(), resolver_lane: lane.into(), adapter: ADAPTER_ID.into(),
                endpoint_url: endpoint.into(),
                fetched: DcInstant::from_secs(release + 1).unwrap(),
                release_available_lo: DcInstant::from_secs(release).unwrap(),
                pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(DAY)).unwrap(),
                data_vintage: vintage.into(),
                pop_vintage: policy.population_required.then(|| "synthetic-population".into()),
                content_digest, terms_digest,
                content_sha256: Sha256::digest(&content), terms_sha256: Sha256::digest(&terms),
                rights: policy.rights(content_digest, terms_digest), lane: policy.licence_lane,
                edition: policy.edition_required.then(|| "synthetic-wonder-edition".into()),
                access: AccessState::OperatorControlled, acquisition: None, pii_stripped_attestation: None,
                freshness: FreshnessState::Current, max_age_seconds: policy.max_age_seconds,
            },
            content, terms, backed: true, recorded: None, offset_bound_us: 0,
        }
    }

    fn cpi(vintage: &str, release: i64) -> Self {
        Self::new("2.04", "cpi-segd02", vintage, release)
    }

    fn captured_at(mut self, seconds: i64) -> Self {
        self.manifest.fetched = DcInstant::from_secs(seconds).unwrap();
        self.manifest.pull_date_utc = CivilDate::from_unix_days(seconds.div_euclid(DAY)).unwrap();
        self
    }

    fn terms(mut self, bytes: &[u8]) -> Self {
        self.terms = bytes.to_vec();
        self.manifest.terms_digest = Digest32::blake3(bytes);
        self.manifest.terms_sha256 = Sha256::digest(bytes);
        self.manifest.rights = source_policy(&self.manifest.source_id, &self.manifest.resolver_lane).unwrap()
            .rights(self.manifest.content_digest, self.manifest.terms_digest);
        self
    }

    fn bytes(&self) -> Vec<u8> { self.manifest.to_canonical_bytes().unwrap() }

    fn entry(&self) -> TapeEntry {
        let digest = Digest32::blake3(&self.bytes());
        TapeEntry {
            source: SourceId::mint(self.manifest.source_slug().unwrap()).unwrap(),
            lane: LaneId::parse(&self.manifest.resolver_lane).unwrap(),
            vintage: VintageRef::mint(&format!("{}:{}", self.manifest.source_id, self.manifest.data_vintage)).unwrap(),
            population_vintage: self.manifest.pop_vintage.as_deref().map(VintageRef::mint).transpose().unwrap(),
            snapshot: SnapshotId::parse(format!("source-{digest}")).unwrap(),
            manifest_digest: digest, content_digest: self.manifest.content_digest,
            terms_digest: self.manifest.terms_digest, captured: self.manifest.fetched,
            release_available_lo: self.manifest.release_available_lo,
            endpoint_url: self.manifest.endpoint_url.clone(),
            lane_state: if self.manifest.freshness == FreshnessState::Current {
                LaneState::Live
            } else { LaneState::Stale { since: self.manifest.fetched } },
        }
    }
}

struct Fixture { root: PathBuf, partition: PathBuf, captures: Vec<Capture>, ids: Vec<TapeEntryId> }

impl Fixture {
    fn new(captures: Vec<Capture>) -> Self { Self::provision(captures, true) }

    fn provision(captures: Vec<Capture>, tape: bool) -> Self {
        let root = loop {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/data-status-cli")
                .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            if !root.exists() { fs::create_dir_all(&root).unwrap(); break root.canonicalize().unwrap(); }
        };
        Self::catalog(&root, Digest32::blake3(b"synthetic source-status world"));
        fs::write(root.join("keys.toml"), format!("{}case = \"{}\"\n",
            if tape { format!("tape = \"{}\"\n", "81".repeat(32)) } else { String::new() }, "82".repeat(32))).unwrap();
        let selector = WorldSelector::parse(WORLD).unwrap();
        let mut keys = Self::keys();
        if !tape { keys.remove(&CellId::Tape); }
        let mut store = FilesystemStore::create(&root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), keys).unwrap();
        let partition = store.partition_path().to_owned();
        let mut ids = Vec::new();
        if !captures.is_empty() {
            let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink).unwrap();
            for capture in &captures {
                let mut append = |kind, bytes, deps| {
                    writer.append(&mut store, AppendRequest {
                        world: WorldKind::Sim, kind, body_bytes: bytes, deps,
                        recorded: RecordTime::new(capture.recorded.map_or(capture.manifest.fetched.as_micros(), |seconds| seconds * 1_000_000),
                            "synthetic-source-clock", capture.offset_bound_us).unwrap(),
                        metadata: MetadataContract::non_personal(), expected_seq: None,
                    }, &mut NoopTraceSink).unwrap().record.seq
                };
                let content = append(RecordKind::ClaimCommit, capture.content.clone(), vec![]);
                let terms = append(RecordKind::ClaimCommit, capture.terms.clone(), vec![]);
                let manifest = append(RecordKind::ClaimCommit, capture.bytes(), vec![(CellId::Tape, content), (CellId::Tape, terms)]);
                let entry = capture.entry();
                append(RecordKind::TapeEntry, entry.to_canonical_bytes().unwrap(),
                    if capture.backed { vec![(CellId::Tape, manifest)] } else { vec![] });
                ids.push(entry.entry_id().unwrap());
            }
            writer.close(&mut store).unwrap();
        }
        drop(store);
        Self { root, partition, captures, ids }
    }

    fn catalog(root: &Path, pin: Digest32) {
        let catalog = WorldCatalog::new(vec![
            WorldDescriptor::new(WorldSelector::parse(WORLD).unwrap(), pin).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("sim:W-other-status").unwrap(), pin).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("shadow:W-source-status").unwrap(), pin).unwrap(),
        ]).unwrap();
        fs::write(root.join("worlds.toml"), catalog.to_toml()).unwrap();
    }

    fn keys() -> BTreeMap<CellId, CellMacKey> {
        BTreeMap::from([(CellId::Tape, CellMacKey::from_bytes([0x81; 32])),
            (CellId::Case, CellMacKey::from_bytes([0x82; 32]))])
    }

    fn trace_log(&self) -> PathBuf {
        let run = self.root.file_name().unwrap().to_str().unwrap();
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs")
            .join(format!("data-status-rights-{run}.jsonl"))
    }

    fn process(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().current_dir(&self.root)
            .env("FDCARE_WORLD", WORLD).env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
            .env("FDCARE_STORE_ROOT", self.root.join("ledger")).env("FDCARE_STORE_KEYS", self.root.join("keys.toml"))
            .env("FDCARE_TRACE_LOG", self.trace_log())
            .env("FDCARE_TENANT", TENANT).env("SOURCE_DATE_EPOCH", "1000");
        command
    }

    fn command(&self, extra: &[&str]) -> Command {
        let mut command = self.process();
        command.args(["data", "status"]).args(extra).arg("--json");
        command
    }

    fn follow_rights(&self, status: &Envelope, extra: &[&str]) -> (Output, Envelope) {
        let action = &status.next_actions().iter()
            .find(|a| a.command.verb == "data rights show").expect("rights inspection action").command;
        assert_eq!(action.program, "fdcare");
        verified(self.process().args(action.verb.split_whitespace()).args(&action.argv)
            .args(extra).output().unwrap())
    }

    fn call(&self, extra: &[&str]) -> (Output, Envelope) { verified(self.command(extra).output().unwrap()) }

    fn at(&self, seconds: i64, extra: &[&str]) -> (Output, Envelope) {
        verified(self.command(extra).env("SOURCE_DATE_EPOCH", seconds.to_string()).output().unwrap())
    }

    fn append_unrelated(&self, seconds: i64, offset: u64) {
        let selector = WorldSelector::parse(WORLD).unwrap();
        let mut store = FilesystemStore::open_read_write(&self.root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), Self::keys()).unwrap();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Case, 1, &mut NoopTraceSink).unwrap();
        writer.append(&mut store, AppendRequest {
            world: WorldKind::Sim, kind: RecordKind::Witness,
            body_bytes: b"synthetic unrelated register metadata".to_vec(), deps: vec![],
            recorded: RecordTime::new(seconds * 1_000_000, "synthetic-case-clock", offset).unwrap(),
            metadata: MetadataContract::non_personal(), expected_seq: None,
        }, &mut NoopTraceSink).unwrap();
        writer.close(&mut store).unwrap();
    }
}

fn verified(output: Output) -> (Output, Envelope) {
    let raw = std::str::from_utf8(&output.stdout).unwrap();
    let envelope = Envelope::decode_and_verify(raw.trim(), &VerifyOptions {
        require_certificate: true, ..VerifyOptions::default()
    }).unwrap_or_else(|error| panic!("{error}: {raw}\n{}", String::from_utf8_lossy(&output.stderr)));
    assert!(raw.trim_end().len() <= 32 * 1024, "source status exceeded the complete envelope bound");
    (output, envelope)
}

fn object(value: &JsonValue) -> &JsonObject { value.as_object().expect("object") }
fn text<'a>(value: &'a JsonObject, key: &str) -> &'a str { value.get(key).and_then(JsonValue::as_str).expect(key) }
fn array<'a>(value: &'a JsonObject, key: &str) -> &'a [JsonValue] { value.get(key).and_then(JsonValue::as_array).expect(key) }
fn sources(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("sources").unwrap()) }
fn first_rights(envelope: &Envelope) -> &JsonObject { object(&array(sources(envelope), "rights")[0]) }
fn rows(envelope: &Envelope) -> &[JsonValue] { array(sources(envelope), "lanes") }
fn first(envelope: &Envelope) -> &JsonObject { object(&rows(envelope)[0]) }
fn next(envelope: &Envelope) -> Option<&str> {
    envelope.page().and_then(|page| page.list.as_ref()).and_then(|page| page.next_cursor.as_deref())
}
fn refusal(output: &Output, envelope: &Envelope, code: u16) {
    assert!(!output.status.success());
    assert_eq!(envelope.refusal().unwrap().code.as_u16(), code, "{}", String::from_utf8_lossy(&output.stdout));
    assert!(envelope.refusal().unwrap().fix_cmd.is_some());
}
fn fingerprint(path: &Path) -> BTreeMap<PathBuf, Digest32> {
    fn visit(root: &Path, path: &Path, result: &mut BTreeMap<PathBuf, Digest32>) {
        if path.is_dir() {
            for child in fs::read_dir(path).unwrap() { visit(root, &child.unwrap().path(), result); }
        } else {
            result.insert(path.strip_prefix(root).unwrap().to_path_buf(), Digest32::blake3(&fs::read(path).unwrap()));
        }
    }
    let mut result = BTreeMap::new();
    visit(path, path, &mut result);
    result
}

#[test]
fn retained_tape_walks_from_status_to_each_displayed_capture_and_its_actual_rights() {
    let fixture = Fixture::new(vec![
        Capture::cpi("price-v1", 100),
        Capture::new("1.22", "statcan-13-10-0768", "canada-v1", 150),
        Capture::cpi("price-v2", 200),
    ]);
    fixture.append_unrelated(999, 1_000_000);
    let before = fingerprint(&fixture.partition);
    let (output, status) = verified(fixture.process()
        .args(["tape", "status", "--source", "bls-cpi-segd02", "--json"]).output().unwrap());
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(status.anchor().heads.len(), 2);
    assert_eq!(status.next_actions().len(), 1);
    let show = |from: &Envelope, extra: &[&str]| {
        let command = &from.next_actions().first().unwrap().command;
        assert_eq!(command.program, "fdcare");
        assert_eq!(command.verb, "tape show");
        assert!(command.argv.iter().any(|arg| arg == "--json"));
        assert!(command.argv.windows(2).any(|args| args == ["--world", WORLD]));
        assert!(command.argv.windows(2).any(|args| args == ["--source", "bls-cpi-segd02"]));
        let (out, envelope) = verified(fixture.process().args(command.verb.split_whitespace())
            .args(&command.argv).args(extra).output().unwrap());
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(envelope.anchor(), status.anchor());
        envelope
    };
    let all = show(&status, &[]);
    assert_eq!(array(all.data(), "captures").len(), 2);
    let earlier = show(&status, &["--limit", "1"]);
    let latest = show(&earlier, &[]);
    assert_eq!(earlier.next_actions().len(), 2);
    assert_eq!(latest.next_actions().len(), 1);
    assert_eq!(latest.page().unwrap().list.as_ref().unwrap().cursor.as_deref(), next(&earlier));
    assert!(next(&latest).is_none());
    for (page, id, exit) in [(&earlier, fixture.ids[0], 4), (&latest, fixture.ids[2], 0)] {
        let captures = array(page.data(), "captures");
        assert_eq!(captures.len(), 1);
        assert_eq!(text(object(&captures[0]), "entry_id"), id.to_string());
        let (out, details) = fixture.follow_rights(page, &[]);
        assert_eq!(out.status.code(), Some(exit));
        assert_eq!(details.anchor(), page.anchor());
        assert_eq!(text(sources(&details), "artifact"), id.to_string());
        assert!(array(first_rights(&details), "flow_checks").iter()
            .all(|check| object(check).get("execution_authorized") == Some(&JsonValue::Bool(false))));
        for envelope in [page, &details] {
            let wire = envelope.to_canonical_json();
            for private in [PRIVATE_VALUE, "q-source-status", "Private fixture terms", "https://"] {
                assert!(!wire.contains(private));
            }
        }
    }
    // A manifest or an entry in a different source is not a capture cursor for CPI.
    for cursor in ["2", "7"] {
        let (out, result) = verified(fixture.process().args(["tape", "show", "--source",
            "bls-cpi-segd02", "--cursor", cursor, "--json"]).output().unwrap());
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(result.refusal().unwrap().code.as_u16(), 346);
    }
    assert_eq!(fingerprint(&fixture.partition), before);
}

#[test]
fn tape_reads_check_all_evidence_times_before_filtering_and_distinguish_empty_tape() {
    let mut future = Capture::cpi("future", 800).captured_at(1001);
    future.recorded = Some(900);
    let captured_late = Fixture::new(vec![
        Capture::new("1.22", "statcan-13-10-0768", "canada-v1", 200), future,
    ]);
    let uncertain = Fixture::new(vec![]);
    uncertain.append_unrelated(1000, 1);
    for fixture in [&captured_late, &uncertain] {
        for verb in ["show", "status"] {
            let query = |epoch: &str| verified(fixture.process()
                .args(["tape", verb, "--source", "statcan-13-10-0768", "--json"])
                .env("SOURCE_DATE_EPOCH", epoch).output().unwrap());
            let (out, denied) = query("1000");
            assert_eq!(out.status.code(), Some(3));
            assert_eq!(denied.refusal().unwrap().code.as_u16(), 248);
            assert!(denied.data().get("captures").is_none());
            assert!(denied.data().get("lanes").is_none());
            let (out, view) = query("1001");
            assert_eq!(out.status.code(), Some(if fixture.ids.is_empty() { 4 } else { 0 }));
            assert_eq!(view.anchor().heads.len(), 1);
            assert!(view.refusal().is_none());
        }
    }
}

#[test]
fn mixed_document_coverage_never_offers_unsupported_rights_across_wonder_lanes() {
    let mut other = Capture::new("1.02", "wonder-provisional-occurrence", "occurrence-v1", 100);
    other.backed = false;
    let fixture = Fixture::new(vec![
        Capture::new("1.02", "wonder-provisional-residence", "residence-v1", 100), other,
        Capture::cpi("price-v1", 101),
    ]);
    let (out, show) = verified(fixture.process().args(["tape", "show", "--source",
        "cdc-wonder-1.02", "--limit", "1", "--json"]).output().unwrap());
    assert_eq!(out.status.code(), Some(0));
    assert!(next(&show).is_some());
    assert!(!show.next_actions().iter().any(|a| a.command.verb == "data rights show"));
    let (_, independent) = verified(fixture.process().args(["tape", "show", "--source",
        "bls-cpi-segd02", "--json"]).output().unwrap());
    let (out, rights) = fixture.follow_rights(&independent, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(sources(&rights), "artifact"), fixture.ids[2].to_string());
}

fn supported_captures() -> Vec<Capture> {
    vec![
        Capture::new("1.02", "wonder-provisional-residence", "residence-v1", 100),
        Capture::new("1.02", "wonder-provisional-occurrence", "occurrence-v1", 100),
        Capture::new("1.22", "statcan-13-10-0768", "statcan-v1", 100),
        Capture::new("7.02", "issuer-kpi-sci-carriage", "issuer-v1", 100),
        Capture::cpi("cpi-v1", 100),
        Capture::new("1.01", "wonder-final-annual", "final-v1", 100),
    ]
}

#[test]
fn seven_lane_status_preserves_authenticated_metadata_and_claims_without_exposing_observations() {
    let fixture = Fixture::new(supported_captures());
    let before = fingerprint(&fixture.root);
    let mut seen = BTreeSet::new();
    let mut manifests = 0;
    let mut rights = 0;
    let mut continuation = None::<String>;
    loop {
        let mut args = vec!["--limit", "2"];
        if let Some(cursor) = continuation.as_deref() { args.extend(["--cursor", cursor]); }
        let (output, envelope) = fixture.call(&args);
        assert_eq!(output.status.code(), Some(4), "the missing Texas capture degrades the complete query");
        assert_eq!(envelope.anchor().freshness, AnchorFreshness::Current);
        assert_eq!(text(sources(&envelope), "registered_lane_count"), "7");
        assert_eq!(text(sources(&envelope), "authenticated_captures"), "6");
        assert_eq!(text(sources(&envelope), "profile"), "AuthenticatedAggregateTape");
        assert!(text(sources(&envelope), "scope").contains("FDCARE_DEMAND_CONFIG"));
        assert_eq!(envelope.claims().len(), rows(&envelope).len());
        for row in rows(&envelope).iter().map(object) {
            assert!(seen.insert(text(row, "lane").to_owned()), "a page duplicated a lane");
            let claim = envelope.claims().iter().find(|claim| claim.id == text(row, "claim_ref")).unwrap();
            assert_eq!(claim.color, Color::Red);
            assert_eq!(claim.evidence_class, EvidenceClass::Assertion { source: AssertionSource::Extraction });
            assert_eq!(claim.calibration, "Uncalibrated");
            assert!(claim.provenance.synthetic);
            assert!(claim.provenance.evidence_refs.iter().any(|reference| reference.starts_with("anchor:")));
            if text(row, "lane") == "tx-crematory-annual" {
                assert_eq!(text(row, "freshness_state"), "Missing");
                assert_eq!(text(row, "availability"), "MissingAtAnchor");
                assert_eq!(row.get("domain"), Some(&JsonValue::Null));
                assert_eq!(claim.state, KnowledgeState::Unknown);
                assert!(matches!(claim.repr, EnvelopeClaimRepr::StateOnly { .. }));
            } else {
                assert_eq!(text(row, "freshness_state"), "Current");
                assert_eq!(claim.state, KnowledgeState::Known);
                let artifact = text(row, "latest_artifact");
                let manifest = array(sources(&envelope), "source_manifests").iter().map(object)
                    .find(|manifest| text(manifest, "artifact") == artifact).unwrap();
                let rights = array(sources(&envelope), "rights").iter().map(object)
                    .find(|rights| text(rights, "artifact") == artifact).unwrap();
                assert_eq!(text(manifest, "access"), "OperatorControlled");
                assert_eq!(text(manifest, "freshness_at_capture"), "Current");
                assert!(text(manifest, "snapshot").starts_with("source-"));
                assert_eq!(rights.get("odbl_class"), Some(&JsonValue::Null));
                assert_eq!(rights.get("release_authority"), Some(&JsonValue::Bool(false)));
                assert!(claim.provenance.evidence_refs.contains(&format!("manifest:{}", text(manifest, "manifest_digest"))));
                assert!(claim.provenance.evidence_refs.contains(&format!("content:{}", text(manifest, "content_digest"))));
                assert!(claim.provenance.evidence_refs.contains(&format!("terms:{}", text(manifest, "terms_digest"))));
                if text(row, "lane").starts_with("wonder-") {
                    assert_eq!(text(rights, "lane_class"), "L-SUP");
                    assert_eq!(text(manifest, "population_vintage"), "synthetic-population");
                }
            }
        }
        manifests += array(sources(&envelope), "source_manifests").len();
        rights += array(sources(&envelope), "rights").len();
        let raw = String::from_utf8(output.stdout.clone()).unwrap();
        for private in [PRIVATE_VALUE, "12000000", "q-source-status", "Private fixture terms", "https://"] {
            assert!(!raw.contains(private), "source payload leaked: {private}");
        }
        assert!(!envelope.epistemic().decision_grade);
        assert_eq!(output.stdout, fixture.call(&args).0.stdout);
        continuation = next(&envelope).map(str::to_owned);
        if continuation.is_none() { break; }
    }
    assert_eq!(seen, Section10Lane::ALL.into_iter().map(|lane| lane.slug().to_owned()).collect());
    assert_eq!((manifests, rights), (6, 6));
    let (output, current) = fixture.call(&["--source", "bls-cpi-segd02", "--domain", "prices-labour"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(rows(&current).len(), 1);
    assert_eq!(text(first(&current), "lane"), "cpi-segd02");
    assert_eq!(text(sources(&current), "authenticated_captures"), "6", "filters do not narrow authentication");
    let (_, wonder) = fixture.call(&["--source", "cdc-wonder-1.02"]);
    assert_eq!(rows(&wonder).len(), 2, "residence and occurrence remain separate lanes");
    let (_, unknown) = fixture.call(&["--domain", "Unknown"]);
    assert_eq!(rows(&unknown).len(), 1);
    assert_eq!(text(first(&unknown), "lane"), "tx-crematory-annual");
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn empty_provisioned_tape_is_missing_but_unprovisioned_or_corrupt_tape_refuses() {
    let fixture = Fixture::new(vec![]);
    let before = fingerprint(&fixture.root);
    let (output, empty) = fixture.call(&[]);
    assert_eq!(output.status.code(), Some(4));
    assert!(empty.anchor().heads.is_empty());
    assert_eq!(rows(&empty).len(), 7);
    assert_eq!(text(sources(&empty), "freshness_state"), "Missing");
    assert_eq!(text(sources(&empty), "authenticated_captures"), "0");
    assert!(array(sources(&empty), "source_manifests").is_empty());
    assert!(array(sources(&empty), "rights").is_empty());
    for row in rows(&empty).iter().map(object) {
        assert_eq!(text(row, "availability"), "MissingAtAnchor");
        assert_eq!(text(row, "freshness_state"), "Missing");
        assert_eq!(row.get("domain"), Some(&JsonValue::Null));
        assert_eq!(row.get("original_release_age_us"), Some(&JsonValue::Null));
    }
    assert!(empty.claims().iter().all(|claim| claim.state == KnowledgeState::Unknown));
    assert!(empty.next_actions().iter().any(|action| action.command.verb == "ledger head"
        && action.command.argv.starts_with(&["--cell".to_owned(), "CELL-TAPE".to_owned()])));
    assert_eq!(before, fingerprint(&fixture.root));

    let fixture = Fixture::provision(vec![], false);
    let (output, envelope) = fixture.call(&[]);
    refusal(&output, &envelope, 235);
    let fixture = Fixture::new(vec![Capture::cpi("cpi-v1", 100)]);
    fs::write(fixture.partition.join("cells/tape/head"), b"synthetic corrupted head").unwrap();
    let before = fingerprint(&fixture.root);
    let (output, envelope) = fixture.call(&[]);
    refusal(&output, &envelope, 235);
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn freshness_uses_original_release_age_and_the_registered_statcan_boundaries() {
    let fixture = Fixture::new(vec![Capture::cpi("recaptured", 100).captured_at(100 + 44 * DAY)]);
    let (output, envelope) = fixture.at(100 + 46 * DAY, &["--source", "bls-cpi-segd02"]);
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(text(first(&envelope), "freshness_state"), "Stale");
    assert_eq!(text(first(&envelope), "release_age_state"), "Stale");
    assert_eq!(text(first(&envelope), "original_release_age_us"), (46 * DAY * 1_000_000).to_string());
    assert_eq!(text(object(&array(sources(&envelope), "source_manifests")[0]), "freshness_at_capture"), "Current");
    assert_eq!(envelope.claims()[0].state, KnowledgeState::Stale);
    assert!(matches!(envelope.claims()[0].repr, EnvelopeClaimRepr::StateOnly { .. }));

    let fixture = Fixture::new(vec![Capture::new("1.22", "statcan-13-10-0768", "statcan-v1", 100)]);
    let (output, current) = fixture.at(100 + 45 * DAY, &["--source", "statcan-13-10-0768"]);
    assert_eq!(output.status.code(), Some(0), "the registered 45-day StatCan bound is strict");
    assert_eq!(text(first(&current), "freshness_state"), "Current");
    let (output, stale) = fixture.at(101 + 45 * DAY, &["--source", "statcan-13-10-0768"]);
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(text(first(&stale), "freshness_state"), "Stale");

    let mut capture = Capture::new("1.22", "statcan-13-10-0768", "historical-35-day", 100);
    capture.manifest.max_age_seconds = (35 * DAY) as u64;
    let fixture = Fixture::new(vec![capture]);
    let (_, stale) = fixture.at(100 + 35 * DAY, &["--source", "statcan-13-10-0768"]);
    assert_eq!(text(first(&stale), "max_age_seconds"), (35 * DAY).to_string());
    assert_eq!(text(first(&stale), "freshness_state"), "Stale", "a tighter historical bound is inclusive");
}

#[test]
fn pending_capture_remains_explicit_until_original_release_expiry_and_recorded_stale_never_refreshes() {
    let mut capture = Capture::cpi("pending", 100);
    capture.manifest.freshness = FreshnessState::MonthlyBatchPending;
    let fixture = Fixture::new(vec![capture]);
    let (_, pending) = fixture.at(99 + 45 * DAY, &["--source", "bls-cpi-segd02"]);
    assert_eq!(text(first(&pending), "freshness_state"), "MonthlyBatchPending");
    assert_eq!(text(first(&pending), "release_age_state"), "WithinAvailabilityBound");
    assert_eq!(text(first(&pending), "recorded_state"), "Stale");
    assert_eq!(pending.claims()[0].state, KnowledgeState::Stale);
    let (_, expired) = fixture.at(100 + 45 * DAY, &["--source", "bls-cpi-segd02"]);
    assert_eq!(text(first(&expired), "freshness_state"), "Stale");
    assert_eq!(text(first(&expired), "release_age_state"), "Stale");
    assert_eq!(text(object(&array(sources(&expired), "source_manifests")[0]), "freshness_at_capture"), "MonthlyBatchPending");

    let mut capture = Capture::cpi("recorded-stale", 100);
    capture.manifest.freshness = FreshnessState::Stale { silent_days: 0 };
    let fixture = Fixture::new(vec![capture]);
    let (_, stale) = fixture.call(&["--source", "bls-cpi-segd02"]);
    assert_eq!(text(first(&stale), "freshness_state"), "Stale");
    assert_eq!(text(first(&stale), "release_age_state"), "WithinAvailabilityBound");
}

#[test]
fn complete_pages_keep_claims_rights_and_manifests_together_at_one_observation_time() {
    let fixture = Fixture::new(supported_captures());
    let (_, initial) = fixture.call(&["--limit", "1"]);
    let at = text(sources(&initial), "observed_at").to_owned();
    let anchor = text(sources(&initial), "anchor_ref").to_owned();
    let pin = text(sources(&initial), "lane_isolation_digest").to_owned();
    let mut seen = BTreeSet::new();
    let mut page = initial;
    loop {
        assert_eq!(text(sources(&page), "observed_at"), at);
        assert_eq!(text(sources(&page), "anchor_ref"), anchor);
        assert_eq!(text(sources(&page), "lane_isolation_digest"), pin);
        assert!(page.to_canonical_json().len() <= 32 * 1024);
        assert_eq!(rows(&page).len(), page.claims().len());
        for row in rows(&page).iter().map(object) {
            let lane = text(row, "lane");
            assert!(seen.insert(lane.to_owned()));
            let claim = page.claims().iter().find(|claim| claim.id == text(row, "claim_ref")).unwrap();
            assert_eq!(claim.as_of, at);
            if lane != "tx-crematory-annual" {
                assert_eq!(text(row, "freshness_state"), "Current", "continuation must retain its original time");
                let artifact = text(row, "latest_artifact");
                for field in ["source_manifests", "rights"] {
                    assert!(array(sources(&page), field).iter().map(object)
                        .any(|value| text(value, "artifact") == artifact));
                }
            }
        }
        let Some(cursor) = next(&page).map(str::to_owned) else { break; };
        // A caller may resize its next page, but may not silently advance its clock.
        page = fixture.at(100 + 500 * DAY, &["--limit", "3", "--cursor", &cursor]).1;
    }
    assert_eq!(seen.len(), 7);
    let (_, fresh_read) = fixture.at(100 + 500 * DAY, &["--source", "bls-cpi-segd02"]);
    assert_eq!(text(first(&fresh_read), "freshness_state"), "Stale", "a new read samples a new observation time");
}

#[test]
fn live_status_preserves_the_exact_observation_when_resuming_on_a_later_clock() {
    use fdcare_claim::envelope::parse_dc_instant_rfc3339;
    use std::time::{SystemTime, UNIX_EPOCH};
    let fixture = Fixture::new(supported_captures());
    let micros = || i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros()).unwrap();
    let before = micros();
    let (_, first) = verified(fixture.command(&["--limit", "1"])
        .env_remove("SOURCE_DATE_EPOCH").output().unwrap());
    let after = micros();
    let stamp = text(sources(&first), "observed_at");
    let instant = parse_dc_instant_rfc3339(stamp, "observed_at").unwrap();
    assert!((before..=after).contains(&instant.as_micros()));
    let cursor = next(&first).unwrap();
    let (_, second) = fixture.at(4_102_444_800, &["--limit", "2", "--cursor", cursor]);
    assert_eq!(second.anchor(), first.anchor());
    assert_eq!(second.anchor().as_of.as_deref(), Some(stamp));
    assert_eq!(text(sources(&second), "observed_at"), stamp);
    assert_eq!(rows(&second).len(), 2);
    assert_eq!(second.claims().len(), 2);
    assert!(second.claims().iter().all(|claim| claim.as_of == stamp));
    assert_eq!(text(sources(&first), "lane_isolation_digest"), text(sources(&second), "lane_isolation_digest"));
}

#[test]
fn continuations_reject_filter_world_data_anchor_and_time_changes() {
    let fixture = Fixture::new(supported_captures());
    let (_, initial) = fixture.call(&["--limit", "1"]);
    let cursor = next(&initial).unwrap().to_owned();
    for filters in [vec!["--source", "bls-cpi-segd02"], vec!["--domain", "Unknown"]] {
        let mut args = vec!["--cursor", cursor.as_str()];
        args.extend(filters);
        let (output, envelope) = fixture.call(&args);
        refusal(&output, &envelope, 346);
    }
    let fields: Vec<_> = cursor.split(':').collect();
    // Both offsets are inside the seven-lane list. Neither is the issued page.
    for offset in [0, 2] {
        let changed = format!("sources1:{}:1000:{offset}", fields[1]);
        let (output, envelope) = fixture.call(&["--cursor", &changed]);
        refusal(&output, &envelope, 346);
    }
    let old = format!("sources1:{}:1000:1", text(sources(&initial), "lane_isolation_digest"));
    let (output, envelope) = fixture.call(&["--cursor", &old]);
    refusal(&output, &envelope, 346);
    for changed in [format!("sources1:{}:1001:1", fields[1]), format!("sources1:{}:1000:99", fields[1])] {
        let (output, envelope) = fixture.call(&["--cursor", &changed]);
        refusal(&output, &envelope, 346);
    }
    let (output, envelope) = fixture.at(999, &["--cursor", &cursor]);
    refusal(&output, &envelope, 346);
    Fixture::catalog(&fixture.root, Digest32::blake3(b"different source-status world data"));
    let (output, envelope) = fixture.call(&["--cursor", &cursor]);
    refusal(&output, &envelope, 346);
    Fixture::catalog(&fixture.root, Digest32::blake3(b"synthetic source-status world"));
    fixture.append_unrelated(900, 0);
    let (output, envelope) = fixture.call(&["--cursor", &cursor]);
    refusal(&output, &envelope, 346);
}

#[test]
fn every_retained_capture_is_authenticated_before_source_domain_or_page_filters() {
    let mut unbacked = Capture::new("1.02", "wonder-provisional-residence", "unbacked", 100);
    unbacked.backed = false;
    let fixture = Fixture::new(vec![unbacked, Capture::cpi("valid", 200)]);
    let before = fingerprint(&fixture.root);
    let (output, envelope) = fixture.call(&["--source", "bls-cpi-segd02", "--domain", "prices-labour", "--limit", "1"]);
    refusal(&output, &envelope, 235);
    assert!(envelope.claims().is_empty());
    assert_eq!(before, fingerprint(&fixture.root));

    for document in ["manifest", "content", "terms"] {
        let fixture = Fixture::new(vec![Capture::cpi("old", 100), Capture::cpi("latest", 200)]);
        let old = &fixture.captures[0];
        let digest = match document {
            "manifest" => Digest32::blake3(&old.bytes()),
            "content" => old.manifest.content_digest,
            _ => old.manifest.terms_digest,
        };
        fs::write(fixture.partition.join("cas").join(format!("{digest}.obj")), b"synthetic tampering").unwrap();
        let before = fingerprint(&fixture.root);
        let (output, envelope) = fixture.call(&["--source", "bls-cpi-segd02", "--limit", "1"]);
        refusal(&output, &envelope, 235);
        assert_eq!(before, fingerprint(&fixture.root));
    }
}

#[test]
fn source_availability_and_every_record_time_upper_bound_must_precede_the_read() {
    let mut future_capture = Capture::cpi("future-capture", 100).captured_at(2000);
    future_capture.recorded = Some(90);
    let fixture = Fixture::new(vec![future_capture]);
    let (output, envelope) = fixture.call(&["--domain", "Unknown"]);
    refusal(&output, &envelope, 108);

    let mut future_release = Capture::cpi("future-release", 1100);
    future_release.recorded = Some(90);
    let fixture = Fixture::new(vec![future_release]);
    let (output, envelope) = fixture.call(&["--source", "tx-tfsc-crematory-annual"]);
    refusal(&output, &envelope, 108);

    for (seconds, offset, expected) in [(1001, 0, Some(108)), (999, 1_000_001, Some(108)), (999, 1_000_000, None)] {
        let fixture = Fixture::new(vec![Capture::cpi("current", 100)]);
        let (_, original) = fixture.call(&["--source", "bls-cpi-segd02"]);
        fixture.append_unrelated(seconds, offset);
        let before = fingerprint(&fixture.root);
        let (output, envelope) = fixture.call(&["--source", "bls-cpi-segd02"]);
        let (followed, rights) = fixture.follow_rights(&original, &[]);
        if let Some(code) = expected {
            refusal(&output, &envelope, code);
            refusal(&followed, &rights, 234);
            assert!(rights.data().get("sources").is_none());
            assert!(rights.claims().is_empty());
        } else {
            assert_eq!(output.status.code(), Some(0), "the inclusive committed-evidence time boundary is valid");
            assert_eq!(followed.status.code(), Some(0));
            assert_eq!(text(sources(&rights), "anchor_ref"), text(sources(&envelope), "anchor_ref"));
            assert_ne!(text(sources(&rights), "anchor_ref"), text(sources(&original), "anchor_ref"));
        }
        assert_eq!(before, fingerprint(&fixture.root));
    }
}

#[test]
fn rights_rechecks_non_head_evidence_before_revealing_the_latest_label() {
    let mut old = Capture::cpi("old", 100);
    old.recorded = Some(999);
    old.offset_bound_us = 1_000_001;
    let fixture = Fixture::new(vec![old, Capture::cpi("latest", 200)]);
    let before = fingerprint(&fixture.root);
    let inspect = |when: &str| verified(fixture.process()
        .args(["data", "rights", "show", "--artifact"]).arg(fixture.ids[1].to_string())
        .arg("--json").env("SOURCE_DATE_EPOCH", when).output().unwrap());
    let (early, denied) = inspect("1000");
    refusal(&early, &denied, 234);
    assert!(denied.data().get("sources").is_none());
    let (ready, view) = inspect("1001");
    assert_eq!(ready.status.code(), Some(0));
    assert_eq!(text(sources(&view), "artifact"), fixture.ids[1].to_string());
    assert_eq!(ready.stdout, inspect("1001").0.stdout);
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn legacy_capture_domain_stays_unknown_and_is_not_inferred_from_its_source() {
    let mut legacy = Capture::cpi("legacy", 100);
    legacy.manifest.wire_version = ManifestVersion::V1;
    legacy.manifest.content_len = None;
    let fixture = Fixture::new(vec![legacy]);
    let (output, envelope) = fixture.call(&["--source", "bls-cpi-segd02", "--domain", "Unknown"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(rows(&envelope).len(), 1);
    assert_eq!(first(&envelope).get("domain"), Some(&JsonValue::Null));
    let manifest = object(&array(sources(&envelope), "source_manifests")[0]);
    assert_eq!(text(manifest, "wire_version"), "V1");
    assert_eq!(manifest.get("domain"), Some(&JsonValue::Null));
    let (output, no_matches) = fixture.call(&["--source", "bls-cpi-segd02", "--domain", "prices-labour"]);
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(text(sources(&no_matches), "freshness_state"), "NoMatches");
    assert!(rows(&no_matches).is_empty());
    assert!(no_matches.claims().is_empty());
}

#[test]
fn following_status_preserves_changed_terms_without_changing_freshness_or_original_rights() {
    let fixture = Fixture::new(vec![
        Capture::cpi("old", 100),
        Capture::cpi("new", 200).terms(b"Changed CPI terms for test only"),
    ]);
    let before = fingerprint(&fixture.root);
    let (_, status) = fixture.call(&["--source", "bls-cpi-segd02"]);
    let (out, view) = fixture.follow_rights(&status, &[]);
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(text(sources(&view), "artifact"), text(first(&status), "latest_artifact"));
    assert_eq!(text(sources(&view), "anchor_ref"), text(sources(&status), "anchor_ref"));
    assert_eq!(text(sources(&view), "terms_history"), "ChangedForSource");
    assert_eq!(text(sources(&view), "terms_refusal_code"), "260");
    assert_eq!(text(sources(&view), "freshness_state"), "WithinAvailabilityBound");
    assert_eq!(text(sources(&view), "selected_capture_freshness"), "Live");
    let inspected = first_rights(&view);
    for key in ["components", "rights_digest", "stored_lane", "derived_storage"] {
        assert_eq!(first_rights(&status).get(key).unwrap(), inspected.get(key).unwrap());
    }
    let checks = array(inspected, "flow_checks");
    assert_eq!(checks.len(), 16);
    let raw = checks.iter().map(object).find(|r|
        text(r, "sink") == "fixture" && text(r, "encoding") == "raw").unwrap();
    assert_eq!(text(raw, "refusal_code"), "260");
    assert_eq!(text(raw, "label_verdict"), "Refuse");
    assert!(checks.iter().all(|r| object(r).get("execution_authorized") == Some(&JsonValue::Bool(false))));
    let (filtered, public) = fixture.follow_rights(&status, &["--sink", "public_release"]);
    assert_eq!(filtered.status.code(), Some(4));
    let public_checks = array(first_rights(&public), "flow_checks");
    assert_eq!(public_checks.len(), 2);
    assert!(public_checks.iter().all(|v| text(object(v), "refusal_code") == "259"));
    for code in ["259", "260"] {
        assert!(public.next_actions().iter().any(|a| a.command.verb == "why" && a.command.argv == [code]));
    }
    assert_eq!(out.stdout, fixture.follow_rights(&status, &[]).0.stdout);
    let rendered = String::from_utf8_lossy(&out.stdout);
    let log = fs::read_to_string(fixture.trace_log()).unwrap();
    assert_eq!(log.matches(r#""event":"data_status_read""#).count(), 1);
    assert_eq!(log.matches(r#""event":"data_rights_read""#).count(), 3);
    for private in [PRIVATE_VALUE, "Changed CPI terms", "Private fixture terms", "https://api.bls.gov"] {
        assert!(!rendered.contains(private));
        assert!(!log.contains(private));
    }
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn reverting_to_earlier_terms_does_not_establish_readmission() {
    let fixture = Fixture::new(vec![
        Capture::cpi("first", 100),
        Capture::cpi("intermediate", 200).terms(b"Different terms in the middle"),
        Capture::cpi("restored", 300),
    ]);
    let (_, status) = fixture.call(&["--source", "bls-cpi-segd02"]);
    let (out, view) = fixture.follow_rights(&status, &["--sink", "fixture"]);
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(text(sources(&view), "artifact"), fixture.ids[2].to_string());
    assert_eq!(text(sources(&view), "terms_history"), "ChangedForSource");
    assert_eq!(text(sources(&view), "terms_refusal_code"), "260");
    let checks = array(first_rights(&view), "flow_checks");
    assert_eq!(checks.len(), 2);
    assert!(checks.iter().all(|row| text(object(row), "refusal_code") == "260"));
}

#[test]
fn rights_history_cannot_skip_damaged_prior_terms_or_borrow_another_source() {
    let old = Capture::cpi("old", 100).terms(b"Separate old terms");
    let old_terms = old.manifest.terms_digest;
    let fixture = Fixture::new(vec![old, Capture::cpi("current", 200)]);
    let (_, status) = fixture.call(&["--source", "bls-cpi-segd02"]);
    fs::write(fixture.partition.join("cas").join(format!("{old_terms}.obj")), b"corrupt").unwrap();
    let before = fingerprint(&fixture.root);
    let (out, refused) = fixture.follow_rights(&status, &["--sink", "fixture"]);
    refusal(&out, &refused, 235);
    assert!(refused.data().get("sources").is_none());
    assert_eq!(before, fingerprint(&fixture.root));

    let mut unrelated = Capture::new("1.02", "wonder-provisional-residence", "other", 100);
    unrelated.backed = false;
    let fixture = Fixture::new(vec![unrelated, Capture::cpi("current", 200)]);
    let (out, view) = verified(fixture.process().args(["data", "rights", "show", "--artifact"])
        .arg(fixture.ids[1].to_string()).args(["--sink", "fixture", "--json"]).output().unwrap());
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(sources(&view), "terms_history"), "UnchangedInRetainedHistory");
    assert_eq!(sources(&view).get("terms_refusal_code"), Some(&JsonValue::Null));
}

#[test]
fn status_action_selects_the_conflicted_issuer_even_when_another_issuer_is_latest() {
    let lane = "issuer-kpi-sci-carriage";
    let fixture = Fixture::new(vec![
        Capture::new("1.22", "statcan-13-10-0768", "earlier-lane", 50),
        Capture::new("7.02", lane, "first", 100),
        Capture::new("7.02", lane, "changed", 200).terms(b"Revised terms for one issuer"),
        Capture::new("7.03", lane, "other-issuer", 300),
    ]);
    let (_, status) = fixture.call(&[]);
    let row = rows(&status).iter().map(object).find(|row| text(row, "lane") == lane).unwrap();
    assert_eq!(text(row, "latest_artifact"), fixture.ids[3].to_string());
    assert_eq!(text(row, "terms_conflict_artifact"), fixture.ids[2].to_string());
    let (out, affected) = fixture.follow_rights(&status, &[]);
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(text(sources(&affected), "artifact"), fixture.ids[2].to_string());
    assert_eq!(text(sources(&affected), "terms_refusal_code"), "260");
    let (out, other) = verified(fixture.process().args(["data", "rights", "show", "--artifact"])
        .arg(fixture.ids[3].to_string()).arg("--json").output().unwrap());
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(sources(&other), "terms_history"), "UnchangedInRetainedHistory");
}

#[test]
fn terms_changes_are_scoped_to_the_same_original_source_and_never_grant_readmission() {
    let fixture = Fixture::new(vec![Capture::cpi("old", 100),
        Capture::cpi("changed", 200).terms(b"Synthetic changed source terms; no readmission is implied.")]);
    let (output, envelope) = fixture.call(&["--source", "bls-cpi-segd02"]);
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(text(first(&envelope), "retained_captures"), "2");
    assert_eq!(text(first(&envelope), "latest_artifact"), fixture.ids[1].to_string());
    assert_eq!(text(first(&envelope), "freshness_state"), "Current", "terms uncertainty does not rewrite release age");
    assert_eq!(text(first(&envelope), "terms_history"), "ChangedForSource");
    assert_eq!(envelope.claims()[0].state, KnowledgeState::Conflicted);
    assert!(matches!(envelope.claims()[0].repr, EnvelopeClaimRepr::StateOnly { .. }));
    assert!(envelope.next_actions().iter().any(|action| action.command.verb == "why" && action.command.argv == ["260"]));

    let mut occurrence = Capture::new("1.02", "wonder-provisional-occurrence", "occurrence", 200)
        .terms(b"Synthetic changed terms for the same source in the other lane.");
    occurrence.manifest.wire_version = ManifestVersion::V1;
    occurrence.manifest.content_len = None;
    let fixture = Fixture::new(vec![
        Capture::new("1.02", "wonder-provisional-residence", "residence", 100), occurrence,
    ]);
    // The V1 occurrence capture has no authenticated domain and is filtered out.
    // Its different terms still affect the same original source's V2 residence lane.
    let (output, envelope) = fixture.call(&["--source", "cdc-wonder-1.02", "--domain", "us-mortality-live"]);
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(rows(&envelope).len(), 1);
    assert_eq!(text(sources(&envelope), "authenticated_captures"), "2");
    assert_eq!(text(first(&envelope), "lane"), "wonder-provisional-residence");
    assert_eq!(text(first(&envelope), "terms_history"), "ChangedForSource");
    assert_eq!(envelope.claims()[0].state, KnowledgeState::Conflicted);
    let (out, rights) = fixture.follow_rights(&envelope, &[]);
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(text(sources(&rights), "terms_history"), "ChangedForSource");
    assert_eq!(text(sources(&rights), "terms_refusal_code"), "260");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("12000000"));

    let fixture = Fixture::new(vec![Capture::new("7.02", "issuer-kpi-sci-carriage", "sci", 100),
        Capture::new("7.03", "issuer-kpi-sci-carriage", "carriage", 200).terms(b"Synthetic terms for a different issuer source.")]);
    let (output, envelope) = fixture.call(&["--source", "sec-edgar-ex99-1"]);
    assert_eq!(output.status.code(), Some(0), "different issuers are not a same-source terms change");
    assert_eq!(text(first(&envelope), "terms_history"), "UnchangedInRetainedHistory");
    assert_eq!(array(first(&envelope), "retained_source_ids"), &[JsonValue::Str("7.02".into()), JsonValue::Str("7.03".into())]);
    assert_eq!(text(object(&array(sources(&envelope), "source_manifests")[0]), "source_id"), "7.03");
    let (out, rights) = fixture.follow_rights(&envelope, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(sources(&rights), "terms_history"), "UnchangedInRetainedHistory");
    assert_eq!(sources(&rights).get("terms_refusal_code"), Some(&JsonValue::Null));
}

#[test]
fn invalid_queries_and_partition_identity_cannot_borrow_a_status_view() {
    let fixture = Fixture::new(vec![Capture::cpi("current", 100)]);
    for args in [vec!["unexpected"], vec!["--source", "2.04"], vec!["--domain", "../private"],
        vec!["--limit", "0"], vec!["--limit", "1001"], vec!["--source", "bls-cpi-segd02", "--source", "bls-cpi-segd02"]]
    {
        let (output, envelope) = fixture.call(&args);
        refusal(&output, &envelope, 346);
    }
    for (name, value, expected) in [("FDCARE_TENANT", "other-tenant", 235),
        ("FDCARE_WORLD", "sim:W-other-status", 235), ("FDCARE_WORLD", "shadow:W-source-status", 524),
        ("FDCARE_WORLD", "real:W-source-status", 308)]
    {
        let (output, envelope) = verified(fixture.command(&[]).env(name, value).output().unwrap());
        refusal(&output, &envelope, expected);
    }
    // Explicit Real is closed even when an admitted default is configured.
    let (output, envelope) = fixture.call(&["--world", "real:W-source-status"]);
    refusal(&output, &envelope, 325);
    let (output, envelope) = verified(fixture.command(&[]).env_remove("FDCARE_WORLD").output().unwrap());
    refusal(&output, &envelope, 345);
    let (output, envelope) = verified(fixture.command(&[]).env_remove("FDCARE_TENANT").output().unwrap());
    refusal(&output, &envelope, 346);
}
