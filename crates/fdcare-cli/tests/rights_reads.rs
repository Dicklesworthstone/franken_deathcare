//! Actual CLI reads over synthetic, committed source captures. No live source,
//! witness, release authorization or milestone gate is claimed by these fixtures.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_cli::envelope::{AnchorFreshness, Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, Sha256, SourceId, TenantId, VintageRef, WorldKind};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER, SourceManifest, source_policy};
use fdcare_core::rights::{AccessState, FreshnessState, LicenceLane, SourceRights};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{AppendRequest, CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordKind, RecordTime};
use fdcare_ledger::tape::{LaneId, LaneState, SnapshotId, TapeEntry, TapeEntryId};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const WORLD: &str = "sim:W-rights";
const TENANT: &str = "rights-operator";
const PRIVATE_VALUE: &str = "654321987000";
static NEXT: AtomicU64 = AtomicU64::new(1);

struct Capture {
    manifest: SourceManifest,
    content: Vec<u8>,
    terms: Vec<u8>,
    backed: bool,
    manifest_override: Option<Vec<u8>>,
}

impl Capture {
    fn new(source_id: &str, lane: &str, vintage: &str, release: i64, status: &str) -> Self {
        let policy = source_policy(source_id, lane).unwrap();
        let wonder = policy.licence_lane == LicenceLane::WonderSuppressed;
        let measurand = if wonder { "deaths.provisional.residence" } else { "cpi.price-index" };
        let value = if status == "suppressed" { "" } else if wonder { "12000000" } else { PRIVATE_VALUE };
        let content = format!("{OBSERVATION_HEADER}\nq-rights,synthetic-period,{measurand},US,30,{value},{status}\n").into_bytes();
        let terms = b"Synthetic retained terms. Never display these raw terms in the rights report.".to_vec();
        let content_digest = Digest32::blake3(&content);
        let terms_digest = Digest32::blake3(&terms);
        let manifest = SourceManifest {
            wire_version: ManifestVersion::V2,
            content_len: Some(content.len() as u64),
            source_id: source_id.into(), resolver_lane: lane.into(), adapter: ADAPTER_ID.into(),
            endpoint_url: if wonder {
                "https://wonder.cdc.gov/mcd-icd10-provisional.html".into()
            } else { "https://api.bls.gov/publicAPI/v2/timeseries/data/SEGD02".into() },
            fetched: DcInstant::from_secs(release + 1).unwrap(),
            release_available_lo: DcInstant::from_secs(release).unwrap(),
            pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(86_400)).unwrap(),
            data_vintage: vintage.into(),
            pop_vintage: wonder.then(|| "synthetic-population".into()),
            content_digest, terms_digest,
            content_sha256: Sha256::digest(&content), terms_sha256: Sha256::digest(&terms),
            rights: policy.rights(content_digest, terms_digest), lane: policy.licence_lane,
            edition: wonder.then(|| "synthetic-wonder-edition".into()),
            access: AccessState::OperatorControlled,
            acquisition: None, pii_stripped_attestation: None,
            freshness: FreshnessState::Current, max_age_seconds: policy.max_age_seconds,
        };
        Self { manifest, content, terms, backed: true, manifest_override: None }
    }

    fn core(vintage: &str, release: i64) -> Self {
        Self::new("2.04", "cpi-segd02", vintage, release, "observed")
    }

    fn wonder(status: &str) -> Self {
        Self::new("1.02", "wonder-provisional-residence", "wonder-v1", 100, status)
    }

    fn bytes(&self) -> Vec<u8> {
        self.manifest_override.clone().unwrap_or_else(|| self.manifest.to_canonical_bytes().unwrap())
    }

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
            lane_state: if matches!(self.manifest.freshness, FreshnessState::Current) {
                LaneState::Live
            } else { LaneState::Stale { since: self.manifest.fetched } },
        }
    }
}

struct Fixture { root: PathBuf, partition: PathBuf, captures: Vec<Capture>, ids: Vec<TapeEntryId> }

impl Fixture {
    fn new(captures: Vec<Capture>) -> Self {
        let root = loop {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/rights-cli")
                .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            if !path.exists() {
                fs::create_dir_all(&path).unwrap();
                break path.canonicalize().unwrap();
            }
        };
        let selector = WorldSelector::parse(WORLD).unwrap();
        let pin = Digest32::blake3(b"synthetic rights world");
        let catalog = WorldCatalog::new(vec![
            WorldDescriptor::new(selector.clone(), pin).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("sim:W-other-rights").unwrap(), pin).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("shadow:W-rights").unwrap(), pin).unwrap(),
        ]).unwrap();
        fs::write(root.join("worlds.toml"), catalog.to_toml()).unwrap();
        fs::write(root.join("keys.toml"), format!("tape = \"{}\"\ncase = \"{}\"\n",
            "81".repeat(32), "82".repeat(32))).unwrap();
        let mut store = FilesystemStore::create(&root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), Self::keys()).unwrap();
        let partition = store.partition_path().to_owned();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink).unwrap();
        let mut ids = Vec::new();
        for capture in &captures {
            let mut append = |kind, bytes, deps| {
                writer.append(&mut store, AppendRequest {
                    world: WorldKind::Sim, kind, body_bytes: bytes, deps,
                    recorded: RecordTime::new(capture.manifest.fetched.as_micros(), "synthetic-rights-clock", 0).unwrap(),
                    metadata: MetadataContract::non_personal(), expected_seq: None,
                }, &mut NoopTraceSink).unwrap().record.seq
            };
            let content = append(RecordKind::ClaimCommit, capture.content.clone(), vec![]);
            let terms = append(RecordKind::ClaimCommit, capture.terms.clone(), vec![]);
            let manifest = append(RecordKind::ClaimCommit, capture.bytes(),
                vec![(CellId::Tape, content), (CellId::Tape, terms)]);
            let entry = capture.entry();
            append(RecordKind::TapeEntry, entry.to_canonical_bytes().unwrap(),
                if capture.backed { vec![(CellId::Tape, manifest)] } else { vec![] });
            ids.push(entry.entry_id().unwrap());
        }
        writer.close(&mut store).unwrap();
        drop(store);
        Self { root, partition, captures, ids }
    }

    fn keys() -> BTreeMap<CellId, CellMacKey> {
        BTreeMap::from([(CellId::Tape, CellMacKey::from_bytes([0x81; 32])),
            (CellId::Case, CellMacKey::from_bytes([0x82; 32]))])
    }

    fn command(&self, artifact: &str, extra: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().current_dir(&self.root)
            .args(["data", "rights", "show", "--artifact", artifact]).args(extra).arg("--json")
            .env("FDCARE_WORLD", WORLD).env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
            .env("FDCARE_STORE_ROOT", self.root.join("ledger")).env("FDCARE_STORE_KEYS", self.root.join("keys.toml"))
            .env("FDCARE_TENANT", TENANT).env("SOURCE_DATE_EPOCH", "1000");
        command
    }

    fn call(&self, index: usize, extra: &[&str]) -> (Output, Envelope) {
        verified(self.command(&self.ids[index].to_string(), extra).output().unwrap())
    }

    fn advance_unrelated_anchor(&self) {
        let selector = WorldSelector::parse(WORLD).unwrap();
        let mut store = FilesystemStore::open_read_write(&self.root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), Self::keys()).unwrap();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Case, 1, &mut NoopTraceSink).unwrap();
        writer.append(&mut store, AppendRequest {
            world: WorldKind::Sim, kind: RecordKind::Witness,
            body_bytes: b"synthetic unrelated register metadata".to_vec(), deps: vec![],
            recorded: RecordTime::new(900_000_000, "synthetic-case-clock", 0).unwrap(),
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
    assert!(output.stdout.len() <= 32 * 1024, "rights report exceeded the envelope bound");
    (output, envelope)
}

fn object(value: &JsonValue) -> &JsonObject { value.as_object().expect("object") }
fn text<'a>(value: &'a JsonObject, key: &str) -> &'a str { value.get(key).and_then(JsonValue::as_str).expect(key) }
fn sources(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("sources").unwrap()) }
fn rights(envelope: &Envelope) -> &JsonObject {
    object(&sources(envelope).get("rights").and_then(JsonValue::as_array).unwrap()[0])
}
fn checks(envelope: &Envelope) -> &[JsonValue] { rights(envelope).get("flow_checks").and_then(JsonValue::as_array).unwrap() }
fn check<'a>(envelope: &'a Envelope, sink: &str, encoding: &str) -> &'a JsonObject {
    checks(envelope).iter().map(object).find(|row| text(row, "sink") == sink && text(row, "encoding") == encoding).unwrap()
}
fn refusal(output: &Output, envelope: &Envelope, code: u16) {
    assert!(!output.status.success());
    assert_eq!(envelope.refusal().unwrap().code.as_u16(), code,
        "{}", String::from_utf8_lossy(&output.stdout));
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
fn public_capture_reports_real_label_dependencies_and_closed_distribution_without_writes() {
    let fixture = Fixture::new(vec![Capture::core("cpi-v1", 100)]);
    let before = fingerprint(&fixture.root);
    let (output, envelope) = fixture.call(0, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(envelope.anchor().freshness, AnchorFreshness::Current);
    assert_eq!(envelope.anchor().heads.len(), 1);
    assert_eq!(envelope.anchor().heads[0].cell, "CELL-TAPE");
    assert_eq!(text(sources(&envelope), "artifact"), fixture.ids[0].to_string());
    assert_eq!(text(rights(&envelope), "lane_class"), "L-CORE");
    assert_eq!(text(rights(&envelope), "sensitivity"), "Public");
    assert_eq!(rights(&envelope).get("odbl_class"), Some(&JsonValue::Null));
    assert_eq!(rights(&envelope).get("lineage_node"), Some(&JsonValue::Null));
    let components = object(rights(&envelope).get("components").unwrap());
    assert_eq!(text(components, "lineage"), fixture.captures[0].manifest.content_digest.to_hex());
    let dependencies = sources(&envelope).get("authenticated_dependencies").and_then(JsonValue::as_array).unwrap();
    assert_eq!(dependencies.len(), 3);
    assert!(dependencies.iter().all(|value| text(object(value), "verification") == "DigestAndCommittedDependency"));
    assert_eq!(checks(&envelope).len(), 16);
    assert_eq!(text(check(&envelope, "fixture", "raw"), "label_verdict"), "Allow");
    assert_eq!(text(check(&envelope, "log", "raw"), "refusal_code"), "265");
    for encoding in ["raw", "derived"] {
        assert_eq!(text(check(&envelope, "public_release", encoding), "refusal_code"), "259");
    }
    let rendered = String::from_utf8(output.stdout.clone()).unwrap();
    for private in [PRIVATE_VALUE, "q-rights", "Never display these raw terms", "https://api.bls.gov"] {
        assert!(!rendered.contains(private), "raw source material leaked: {private}");
    }
    assert_eq!(output.stdout, fixture.call(0, &[]).0.stdout);
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn sink_filter_keeps_hypothetical_derived_checks_separate_from_release_authority() {
    let fixture = Fixture::new(vec![Capture::core("cpi-v1", 100)]);
    let (output, envelope) = fixture.call(0, &["--sink", "agent_context"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(checks(&envelope).len(), 2);
    for value in checks(&envelope) {
        let value = object(value);
        assert_eq!(text(value, "sink"), "agent_context");
        assert_eq!(text(value, "path"), "read");
        assert_eq!(text(value, "label_verdict"), "Allow");
        for flag in ["payload_checked", "release_view_verified", "execution_authorized"] {
            assert_eq!(value.get(flag), Some(&JsonValue::Bool(false)));
        }
    }
    let (output, envelope) = fixture.call(0, &["--sink", "public_release"]);
    assert_eq!(output.status.code(), Some(0), "inspection succeeds even when the destination refuses");
    assert!(checks(&envelope).iter().all(|row| text(object(row), "refusal_code") == "259"));
}

#[test]
fn wonder_capture_preserves_its_suppression_lane_without_rendering_counts() {
    let fixture = Fixture::new(vec![Capture::wonder("suppressed")]);
    let (output, envelope) = fixture.call(0, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(rights(&envelope), "lane_class"), "L-SUP");
    assert_eq!(text(rights(&envelope), "shape"), "CountTable");
    assert_eq!(text(check(&envelope, "fixture", "derived"), "refusal_code"), "255");
    for value in checks(&envelope).iter().map(object).filter(|row| text(row, "encoding") == "raw") {
        assert_eq!(text(value, "refusal_code"), "255");
    }
    let components = object(rights(&envelope).get("components").unwrap());
    let obligations = components.get("obligations").and_then(JsonValue::as_array).unwrap();
    assert!(obligations.iter().any(|value| text(object(value), "kind") == "Suppression"));
    assert!(obligations.iter().any(|value| text(object(value), "kind") == "NoReidentification"));
    let rendered = String::from_utf8(output.stdout).unwrap();
    assert!(!rendered.contains("12000000"));
    assert!(!rendered.contains("q-rights"));
    assert_eq!(check(&envelope, "agent_context", "derived").get("release_view_verified"), Some(&JsonValue::Bool(false)));
}

#[test]
fn historical_and_stale_captures_keep_rights_visible_but_degrade_freshness() {
    let fixture = Fixture::new(vec![Capture::core("cpi-v1", 100), Capture::core("cpi-v2", 200)]);
    let (old, envelope) = fixture.call(0, &[]);
    assert_eq!(old.status.code(), Some(4));
    assert_eq!(sources(&envelope).get("selected_is_latest"), Some(&JsonValue::Bool(false)));
    assert_eq!(text(sources(&envelope), "freshness_state"), "HistoricalOrStale");
    assert_eq!(fixture.call(1, &[]).0.status.code(), Some(0));
    let (stale, envelope) = verified(fixture.command(&fixture.ids[1].to_string(), &[])
        .env("SOURCE_DATE_EPOCH", "999999999").output().unwrap());
    assert_eq!(stale.status.code(), Some(4));
    assert_eq!(text(sources(&envelope), "selected_capture_freshness"), "Stale");
    assert_eq!(envelope.anchor().freshness, AnchorFreshness::Current, "local anchor freshness is distinct from source freshness");
}

#[test]
fn recapturing_an_old_release_does_not_refresh_source_availability() {
    let mut capture = Capture::core("old-cpi-release", 100);
    let expires = 100 + capture.manifest.max_age_seconds as i64;
    capture.manifest.fetched = DcInstant::from_secs(expires - 1).unwrap();
    capture.manifest.pull_date_utc = CivilDate::from_unix_days((expires - 1).div_euclid(86_400)).unwrap();
    let fixture = Fixture::new(vec![capture]);
    let (output, envelope) = verified(fixture.command(&fixture.ids[0].to_string(), &[])
        .env("SOURCE_DATE_EPOCH", (expires + 1).to_string()).output().unwrap());
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(text(sources(&envelope), "selected_capture_freshness"), "Stale");
    assert_eq!(text(sources(&envelope), "lane_freshness"), "Live");
}

#[test]
fn existing_cas_documents_without_committed_capture_dependencies_do_not_authenticate() {
    let mut capture = Capture::core("unbacked", 100);
    capture.backed = false;
    let fixture = Fixture::new(vec![capture]);
    let before = fingerprint(&fixture.root);
    let (output, envelope) = fixture.call(0, &[]);
    refusal(&output, &envelope, 235);
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn every_original_document_is_authenticated_and_corruption_is_not_repaired() {
    for role in ["manifest", "content", "terms"] {
        let fixture = Fixture::new(vec![Capture::core("cpi-v1", 100)]);
        let capture = &fixture.captures[0];
        let digest = match role {
            "manifest" => Digest32::blake3(&capture.bytes()),
            "content" => capture.manifest.content_digest,
            _ => capture.manifest.terms_digest,
        };
        fs::write(fixture.partition.join("cas").join(format!("{digest}.obj")), b"synthetic tampering").unwrap();
        let before = fingerprint(&fixture.root);
        let (output, envelope) = fixture.call(0, &[]);
        refusal(&output, &envelope, 235);
        assert_eq!(before, fingerprint(&fixture.root));
    }
}

#[test]
fn a_new_digest_cannot_legitimize_weakened_rights_or_a_relabelled_suppression_lane() {
    for weaken_rights in [true, false] {
        let mut capture = Capture::wonder("observed");
        let mut wire = capture.manifest.to_capture_manifest().unwrap();
        if weaken_rights {
            wire.rights = SourceRights::public_core(capture.manifest.content_digest, capture.manifest.terms_digest);
        } else {
            wire.lane = LicenceLane::CoreT0T1;
        }
        capture.manifest_override = Some(format!("{}\n", wire.to_canonical_json()).into_bytes());
        let fixture = Fixture::new(vec![capture]);
        let (output, envelope) = fixture.call(0, &[]);
        refusal(&output, &envelope, 265);
    }
}

#[test]
fn unbound_wrong_tenant_wrong_world_and_real_cannot_borrow_the_capture() {
    let fixture = Fixture::new(vec![Capture::core("cpi-v1", 100)]);
    let artifact = fixture.ids[0].to_string();
    let (output, envelope) = verified(fixture.command(&artifact, &[]).env_remove("FDCARE_TENANT").output().unwrap());
    refusal(&output, &envelope, 346);
    let (output, envelope) = verified(fixture.command(&artifact, &[]).env("FDCARE_TENANT", "other-tenant").output().unwrap());
    refusal(&output, &envelope, 235);
    let (output, envelope) = verified(fixture.command(&artifact, &["--world", "sim:W-other-rights"]).output().unwrap());
    refusal(&output, &envelope, 235);
    let (output, envelope) = verified(fixture.command(&artifact, &["--world", "shadow:W-rights"]).output().unwrap());
    refusal(&output, &envelope, 524);
    let (output, envelope) = verified(fixture.command(&artifact, &[]).env_remove("FDCARE_WORLD").output().unwrap());
    refusal(&output, &envelope, 345);
    let (output, envelope) = verified(fixture.command(&artifact, &["--world", "real:W-rights"]).output().unwrap());
    refusal(&output, &envelope, 325);
}

#[test]
fn missing_capture_ambiguous_artifact_and_unknown_sink_are_explicit_refusals() {
    let fixture = Fixture::new(vec![Capture::core("cpi-v1", 100)]);
    let missing = format!("tape:{}", Digest32::blake3(b"not in this tape"));
    let (output, envelope) = verified(fixture.command(&missing, &[]).output().unwrap());
    refusal(&output, &envelope, 235);
    for bad in [fixture.ids[0].as_digest().to_hex(),
        format!("tape:{}", fixture.ids[0].as_digest().to_hex().to_uppercase()),
        format!("tape:{}", "0".repeat(64))] {
        let (output, envelope) = verified(fixture.command(&bad, &[]).output().unwrap());
        refusal(&output, &envelope, 346);
    }
    let (output, envelope) = fixture.call(0, &["--sink", "publish-anywhere"]);
    refusal(&output, &envelope, 346);
    let (output, envelope) = fixture.call(0, &["unexpected-positional"]);
    refusal(&output, &envelope, 346);
}

#[test]
fn identity_uses_the_complete_authenticated_anchor() {
    let fixture = Fixture::new(vec![Capture::core("cpi-v1", 100)]);
    let (_, before) = fixture.call(0, &[]);
    fixture.advance_unrelated_anchor();
    let (_, after) = fixture.call(0, &[]);
    assert_eq!(before.anchor().heads.len(), 1);
    assert_eq!(after.anchor().heads.len(), 2);
    assert_ne!(text(sources(&before), "anchor_ref"), text(sources(&after), "anchor_ref"));
    assert_ne!(text(sources(&before), "lane_isolation_digest"), text(sources(&after), "lane_isolation_digest"));
    assert_eq!(text(rights(&before), "rights_digest"), text(rights(&after), "rights_digest"));
}

#[test]
fn future_capture_clock_refuses_instead_of_asserting_current_rights() {
    let fixture = Fixture::new(vec![Capture::core("cpi-v1", 100)]);
    let (output, envelope) = verified(fixture.command(&fixture.ids[0].to_string(), &[])
        .env("SOURCE_DATE_EPOCH", "100").output().unwrap());
    refusal(&output, &envelope, 234);
}
