//! Recorded mortality inspection through the binary and real authenticated Tape.
//! Inputs are synthetic mechanism fixtures, never publisher or release evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::claim::Color;
use fdcare_claim::envelope::EnvelopeClaimRepr;
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass};
use fdcare_cli::envelope::{AnchorFreshness, Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, Sha256, SourceId, TenantId, VintageRef, WorldKind};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER, SourceManifest, source_policy};
use fdcare_core::rights::{AccessState, FreshnessState};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{AppendRequest, CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordKind, RecordTime};
use fdcare_ledger::tape::{LaneId, LaneState, SnapshotId, TapeEntry, TapeEntryId};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::demand::{DemandArchive, DemandSource};

const WORLD: &str = "sim:W-demand-tape-inspect";
const TENANT: &str = "demand-tape-reader";
static NEXT: AtomicU64 = AtomicU64::new(1);

struct Capture {
    manifest: SourceManifest, content: Vec<u8>, terms: Vec<u8>,
    backed: bool, recorded: Option<i64>, entry_recorded: Option<i64>, offset_bound_us: u64,
}

impl Capture {
    fn new(source: DemandSource, vintage: &str, release: i64, rows: &[(&str, &str, &str)]) -> Self {
        Self::for_lane("1.02", source.lane(), source.measurand(), vintage, release, rows)
    }

    fn for_lane(source_id: &str, lane: &str, measurand: &str, vintage: &str, release: i64, rows: &[(&str, &str, &str)]) -> Self {
        let mut text = format!("{OBSERVATION_HEADER}\n");
        for (slot, region, value) in rows { text.push_str(&format!("q-deaths,{slot},{measurand},{region},30,{value}\n")); }
        let content = text.into_bytes();
        let terms = b"Synthetic confirmed source terms; no publisher evidence".to_vec();
        let content_digest = Digest32::blake3(&content);
        let terms_digest = Digest32::blake3(&terms);
        let policy = source_policy(source_id, lane).unwrap();
        let manifest = SourceManifest {
            wire_version: ManifestVersion::V2, content_len: Some(content.len() as u64),
            source_id: source_id.into(), resolver_lane: lane.into(), adapter: ADAPTER_ID.into(),
            endpoint_url: if source_id == "1.02" { "https://wonder.cdc.gov/synthetic".into() }
                else { "https://api.bls.gov/publicAPI/v2/timeseries/data/SEGD02".into() },
            fetched: DcInstant::from_secs(release + 1).unwrap(), release_available_lo: DcInstant::from_secs(release).unwrap(),
            pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(86_400)).unwrap(),
            data_vintage: vintage.into(), pop_vintage: policy.population_required.then(|| "PEP-2025".into()),
            content_digest, terms_digest, content_sha256: Sha256::digest(&content), terms_sha256: Sha256::digest(&terms),
            rights: policy.rights(content_digest, terms_digest), lane: policy.licence_lane,
            edition: policy.edition_required.then(|| "synthetic-edition-a".into()), access: AccessState::OperatorControlled,
            acquisition: None, pii_stripped_attestation: None, freshness: FreshnessState::Current, max_age_seconds: policy.max_age_seconds,
        };
        Self { manifest, content, terms, backed: true, recorded: None, entry_recorded: None, offset_bound_us: 0 }
    }

    fn fetched(mut self, seconds: i64) -> Self {
        self.manifest.fetched = DcInstant::from_secs(seconds).unwrap();
        self.manifest.pull_date_utc = CivilDate::from_unix_days(seconds.div_euclid(86_400)).unwrap();
        self
    }

    fn bytes(&self) -> Vec<u8> { self.manifest.to_canonical_bytes().unwrap() }
    fn entry(&self) -> TapeEntry {
        let digest = self.manifest.digest().unwrap();
        TapeEntry {
            source: SourceId::mint(self.manifest.source_slug().unwrap()).unwrap(), lane: LaneId::parse(&self.manifest.resolver_lane).unwrap(),
            vintage: VintageRef::mint(&format!("{}:{}", self.manifest.source_id, self.manifest.data_vintage)).unwrap(),
            population_vintage: self.manifest.pop_vintage.as_deref().map(VintageRef::mint).transpose().unwrap(),
            snapshot: SnapshotId::parse(format!("source-{digest}")).unwrap(), manifest_digest: digest,
            content_digest: self.manifest.content_digest, terms_digest: self.manifest.terms_digest,
            captured: self.manifest.fetched, release_available_lo: self.manifest.release_available_lo,
            endpoint_url: self.manifest.endpoint_url.clone(), lane_state: if self.manifest.freshness == FreshnessState::Current {
                LaneState::Live
            } else { LaneState::Stale { since: self.manifest.fetched } },
        }
    }
}

struct Fixture { root: PathBuf, captures: Vec<Capture>, ids: Vec<TapeEntryId>, partition: PathBuf }
impl Fixture {
    fn new(captures: Vec<Capture>) -> Self { Self::provision(captures, true) }

    fn provision(captures: Vec<Capture>, tape: bool) -> Self {
        let root = loop {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/demand-tape-inspect")
                .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            if !path.exists() { fs::create_dir_all(&path).unwrap(); break path.canonicalize().unwrap(); }
        };
        Self::catalog(&root, Digest32::blake3(b"synthetic Tape inspection world"));
        fs::write(root.join("keys.toml"), format!("{}case = \"{}\"\n",
            if tape { format!("tape = \"{}\"\n", "91".repeat(32)) } else { String::new() }, "92".repeat(32))).unwrap();
        let selector = WorldSelector::parse(WORLD).unwrap();
        let mut keys = Self::keys(); if !tape { keys.remove(&CellId::Tape); }
        let mut store = FilesystemStore::create(&root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), keys).unwrap();
        let partition = store.partition_path().to_owned();
        let mut ids = Vec::new();
        if !captures.is_empty() {
            let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink).unwrap();
            for capture in &captures {
                let mut append = |kind, bytes, deps| {
                    let recorded = if kind == RecordKind::TapeEntry {
                        capture.entry_recorded.or(capture.recorded)
                    } else { capture.recorded };
                    writer.append(&mut store, AppendRequest {
                        world: WorldKind::Sim, kind, body_bytes: bytes, deps,
                        recorded: RecordTime::new(recorded.map_or(capture.manifest.fetched.as_micros(), |seconds| seconds * 1_000_000),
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
        Self { root, captures, ids, partition }
    }

    fn catalog(root: &Path, pin: Digest32) {
        let catalog = WorldCatalog::new(vec![WorldDescriptor::new(WorldSelector::parse(WORLD).unwrap(), pin).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("sim:W-other-tape").unwrap(), pin).unwrap()]).unwrap();
        fs::write(root.join("worlds.toml"), catalog.to_toml()).unwrap();
    }
    fn keys() -> BTreeMap<CellId, CellMacKey> {
        BTreeMap::from([(CellId::Tape, CellMacKey::from_bytes([0x91; 32])), (CellId::Case, CellMacKey::from_bytes([0x92; 32]))])
    }
    fn trace_log(&self) -> PathBuf {
        let run = self.root.file_name().unwrap().to_str().unwrap();
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs")
            .join(format!("demand-tape-inspection-{run}.jsonl"))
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
    fn command(&self, verb: &str, extra: &[&str]) -> Command {
        let mut command = self.process();
        command.arg("demand").args(verb.split(' ')).args(extra).arg("--json");
        command
    }
    fn follow(&self, envelope: &Envelope, verb: &str) -> (Output, Envelope) {
        let action = &envelope.next_actions().iter().find(|a| a.command.verb == verb).expect(verb).command;
        assert_eq!(action.program, "fdcare");
        verified(self.process().args(action.verb.split_whitespace()).args(&action.argv).output().unwrap())
    }
    fn call(&self, verb: &str, extra: &[&str]) -> (Output, Envelope) { verified(self.command(verb, extra).output().unwrap()) }
    fn at(&self, seconds: i64, verb: &str, extra: &[&str]) -> (Output, Envelope) {
        verified(self.command(verb, extra).env("SOURCE_DATE_EPOCH", seconds.to_string()).output().unwrap())
    }
    fn unrelated(&self, seconds: i64, offset: u64) {
        let selector = WorldSelector::parse(WORLD).unwrap();
        let mut store = FilesystemStore::open_read_write(&self.root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), Self::keys()).unwrap();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Case, 1, &mut NoopTraceSink).unwrap();
        writer.append(&mut store, AppendRequest {
            world: WorldKind::Sim, kind: RecordKind::Witness, body_bytes: b"unrelated synthetic case record".to_vec(), deps: vec![],
            recorded: RecordTime::new(seconds * 1_000_000, "synthetic-case-clock", offset).unwrap(),
            metadata: MetadataContract::non_personal(), expected_seq: None,
        }, &mut NoopTraceSink).unwrap();
        writer.close(&mut store).unwrap();
    }
}

fn verified(output: Output) -> (Output, Envelope) {
    let raw = std::str::from_utf8(&output.stdout).unwrap();
    let envelope = Envelope::decode_and_verify(raw.trim(), &VerifyOptions { require_certificate: true, ..VerifyOptions::default() })
        .unwrap_or_else(|error| panic!("{error}: {raw}\n{}", String::from_utf8_lossy(&output.stderr)));
    assert!(raw.trim_end().len() <= 32 * 1024, "complete sealed envelope exceeds byte bound");
    (output, envelope)
}
fn object(value: &JsonValue) -> &JsonObject { value.as_object().expect("object") }
fn text<'a>(value: &'a JsonObject, key: &str) -> &'a str { value.get(key).and_then(JsonValue::as_str).expect(key) }
fn demand(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("demand").unwrap()) }
fn rows(envelope: &Envelope) -> &[JsonValue] { demand(envelope).get("rows").and_then(JsonValue::as_array).unwrap() }
fn selected(envelope: &Envelope) -> &JsonObject { object(demand(envelope).get("selected_capture").unwrap()) }
fn next(envelope: &Envelope) -> Option<&str> { envelope.page().and_then(|page| page.list.as_ref()).and_then(|page| page.next_cursor.as_deref()) }
fn refusal(output: &Output, envelope: &Envelope, code: u16) {
    assert!(!output.status.success());
    assert_eq!(envelope.refusal().unwrap().code.as_u16(), code, "{}", String::from_utf8_lossy(&output.stdout));
}
fn count(envelope: &Envelope, row: &JsonValue) -> u64 {
    let id = text(object(row), "claim_ref");
    let claim = envelope.claims().iter().find(|claim| claim.id == id).unwrap();
    assert_eq!(claim.unit, "count:deaths"); assert_eq!(claim.color, Color::Red);
    assert_eq!(claim.evidence_class, EvidenceClass::Assertion { source: AssertionSource::Extraction });
    assert!(claim.provenance.synthetic); assert_eq!(claim.calibration, "Uncalibrated");
    for prefix in ["anchor:", "archive:", "world-data:", "tape-record:", "manifest:", "content:", "terms:"] {
        assert!(claim.provenance.evidence_refs.iter().any(|reference| reference.starts_with(prefix)));
    }
    let EnvelopeClaimRepr::Interval { lo: Some(lo), hi: Some(hi), kind } = &claim.repr else { panic!("typed exact count absent") };
    assert_eq!(lo, hi); assert_eq!(kind, "Enclosure"); *lo as u64
}
fn fingerprint(root: &Path) -> BTreeMap<PathBuf, Digest32> {
    fn visit(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Digest32>) {
        if path.is_dir() { for child in fs::read_dir(path).unwrap() { visit(root, &child.unwrap().path(), out); } }
        else { out.insert(path.strip_prefix(root).unwrap().to_path_buf(), Digest32::blake3(&fs::read(path).unwrap())); }
    }
    let mut out = BTreeMap::new(); visit(root, root, &mut out); out
}
fn current() -> Fixture {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    Fixture::new(vec![
        Capture::new(Residence, "v10", 100, &[("month-a", "US-TX", "12000000,observed"), ("month-b", "US-TX", "20000000,observed")]),
        Capture::new(Occurrence, "occurrence", 150, &[("month-a", "US-TX", "50000000,observed")]),
        Capture::new(Residence, "v2", 200, &[("month-a", "US-TX", "11000000,observed"), ("month-b", "US-TX", "0,observed")]),
    ])
}

const SELECTOR: &str = "FDCARE_DEMAND_CONFIG";
const READS: [(&str, &[&str]); 3] = [
    ("lanes", &[]),
    ("vintage list", &["--source", "wonder-provisional-residence"]),
    ("show", &["--geo", "US-TX", "--basis", "Residence"]),
];

// Present a second genuine aggregate capture alongside the authenticated Tape.
// The same query must resolve to different evidence and a different count.
fn alternative_archive(root: &Path) -> (PathBuf, Digest32) {
    let capture = Capture::new(DemandSource::WonderProvisionalResidence, "archive-only", 300,
        &[("month-a", "US-TX", "37000000,observed")]);
    let manifest = capture.bytes();
    let pin = Digest32::blake3(&manifest);
    let mut archive = DemandArchive::new();
    archive.import_aggregate(pin, &manifest, &capture.content, &capture.terms).unwrap();
    let digest = archive.replay_digest();
    let captures = root.join("captures");
    fs::create_dir_all(captures.join("manifests")).unwrap();
    fs::create_dir_all(captures.join("objects")).unwrap();
    fs::write(captures.join(format!("manifests/{pin}.jsonl")), manifest).unwrap();
    for bytes in [&capture.content, &capture.terms] {
        fs::write(captures.join("objects").join(Digest32::blake3(bytes).to_hex()), bytes).unwrap();
    }
    let config = root.join("alternative.toml");
    fs::write(&config, format!(
        "schema = \"fdcare.demand-read/1\"\nworld = \"{WORLD}\"\ningest_root = \"{}\"\narchive_digest = \"{digest}\"\nmanifests = [\"{pin}\"]\n",
        captures.display(),
    )).unwrap();
    (config, digest)
}

#[test]
fn only_absence_selects_tape_and_continuations_cannot_switch_to_an_archive() {
    let fixture = current();
    let (path, digest) = alternative_archive(&fixture.root);
    let before = fingerprint(&fixture.root);
    for (verb, args) in READS {
        let (output, tape) = fixture.call(verb, args);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(text(demand(&tape), "source_mode"), "authenticated_tape");
        assert_eq!(rows(&tape).len(), 2);
        let archived = |query: &[&str]| {
            verified(fixture.command(verb, query).env(SELECTOR, &path)
                .env("FDCARE_STORE_ROOT", fixture.root.join("no-ledger")).output().unwrap())
        };
        let (output, archive) = if verb == "lanes" {
            // Unfiltered discovery must report the missing basis even though
            // the Tape has an occurrence capture it could mistakenly borrow.
            let (output, inventory) = archived(args);
            assert_eq!(output.status.code(), Some(4));
            assert_eq!(text(demand(&inventory), "source_mode"), "pinned_archive");
            assert_eq!(text(demand(&inventory), "archive_digest"), digest.to_hex());
            assert!(inventory.anchor().heads.is_empty() && inventory.claims().is_empty());
            assert_eq!(rows(&inventory).len(), 2);
            let missing = rows(&inventory).iter().map(object)
                .find(|row| text(row, "basis") == "Occurrence").unwrap();
            assert_eq!(text(missing, "state"), "Missing");
            assert_eq!(text(missing, "retained_vintages"), "0");
            assert_eq!(missing.get("latest"), Some(&JsonValue::Null));
            let present = rows(&inventory).iter()
                .find(|row| text(object(row), "basis") == "Residence").unwrap();
            let filtered = archived(&["--source", "wonder-provisional-residence"]);
            assert_eq!(rows(&filtered.1), std::slice::from_ref(present));
            filtered
        } else {
            archived(args)
        };
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(text(demand(&archive), "source_mode"), "pinned_archive");
        assert_eq!(text(demand(&archive), "archive_digest"), digest.to_hex());
        assert!(archive.anchor().heads.is_empty());
        assert_eq!(rows(&archive).len(), 1);
        if verb == "show" {
            assert_eq!(count(&tape, &rows(&tape)[0]), 11);
            let id = text(object(&rows(&archive)[0]), "claim_ref");
            let claim = archive.claims().iter().find(|c| c.id == id).unwrap();
            assert_eq!(claim.unit, "count:deaths");
            let EnvelopeClaimRepr::Interval { lo, hi, kind } = &claim.repr else { panic!("untyped archive count") };
            assert_eq!((*lo, *hi, kind.as_str()), (Some(37.0), Some(37.0), "Enclosure"));
        }
        let mut page = args.to_vec();
        page.extend(["--limit", "1"]);
        let (_, first) = fixture.call(verb, &page);
        page.extend(["--cursor", next(&first).unwrap()]);
        assert_eq!(fixture.call(verb, &page).0.status.code(), Some(0));
        for selector in [path.as_os_str(), std::ffi::OsStr::new("")] {
            let (out, rejected) = verified(fixture.command(verb, &page).env(SELECTOR, selector).output().unwrap());
            refusal(&out, &rejected, 346);
            assert!(rejected.data().get("demand").is_none());
        }
    }
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn malformed_explicit_sources_refuse_before_store_access_for_every_inspection() {
    use std::ffi::OsString;
    let fixture = current();
    let bad = fixture.root.join("bad-profile.toml");
    fs::write(&bad, "schema = \"private-sentinel/1\"\n").unwrap();
    let mut cases: Vec<(OsString, u16, i32)> = vec![
        ("".into(), 346, 2), (" \t\n".into(), 346, 2), ("relative".into(), 346, 2),
        (fixture.root.join("missing.toml").into_os_string(), 250, 3),
        (bad.into_os_string(), 251, 8),
    ];
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        cases.push((OsString::from_vec(b"/private-sentinel-\xff".to_vec()), 346, 2));
    }
    let before = fingerprint(&fixture.root);
    for (verb, args) in READS {
        for (value, code, exit) in &cases {
            let (output, envelope) = verified(fixture.command(verb, args).env(SELECTOR, value).output().unwrap());
            refusal(&output, &envelope, *code);
            assert_eq!(output.status.code(), Some(*exit));
            assert!(envelope.data().get("demand").is_none());
            assert!(envelope.claims().is_empty());
            assert_eq!(envelope.anchor().heads.len(), 1);
            assert_eq!(envelope.anchor().heads[0].cell, "CELL-REG");
            for bytes in [&output.stdout, &output.stderr] {
                assert!(!String::from_utf8_lossy(bytes).contains("private-sentinel"));
            }
            // A broken ledger would independently refuse. It must be irrelevant here.
            let broken = fixture.command(verb, args).env(SELECTOR, value)
                .env("FDCARE_STORE_KEYS", fixture.root.join("missing.keys")).output().unwrap();
            assert_eq!(output.stdout, broken.stdout);
            assert_eq!(output.status.code(), broken.status.code());
        }
    }
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn committed_capture_discovery_and_counts_share_real_anchor_and_complete_source_provenance() {
    let fixture = current(); let before = fingerprint(&fixture.root);
    let (output, lanes) = fixture.call("lanes", &[]);
    assert_eq!(output.status.code(), Some(0)); assert_eq!(rows(&lanes).len(), 2);
    assert_eq!(lanes.anchor().freshness, AnchorFreshness::Current);
    assert_eq!(text(demand(&lanes), "source_mode"), "authenticated_tape");
    assert_eq!(text(demand(&lanes), "authenticated_captures"), "3");
    let bases: BTreeSet<_> = rows(&lanes).iter().map(|row| text(object(row), "basis")).collect();
    assert_eq!(bases, BTreeSet::from(["Residence", "Occurrence"]));
    let (output, vintages) = fixture.call("vintage list", &["--source", "wonder-provisional-residence"]);
    assert_eq!(output.status.code(), Some(0));
    let versions: Vec<_> = rows(&vintages).iter().map(|row| text(object(object(row).get("capture").unwrap()), "vintage")).collect();
    assert_eq!(versions, ["v10", "v2"], "release ordering is not lexical vintage ordering");
    let (output, counts) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence"]);
    assert_eq!(output.status.code(), Some(0)); assert_eq!(text(selected(&counts), "entry_id"), fixture.ids[2].to_string());
    assert_eq!(text(selected(&counts), "edition"), "synthetic-edition-a");
    assert_eq!(text(selected(&counts), "population_vintage"), "PEP-2025");
    assert_eq!(rows(&counts).iter().map(|row| count(&counts, row)).collect::<Vec<_>>(), [11, 0]);
    let (_, occurrence) = fixture.call("show", &["--geo", "US-TX", "--basis", "Occurrence"]);
    assert_eq!(count(&occurrence, &rows(&occurrence)[0]), 50);
    assert_eq!(lanes.anchor().heads, counts.anchor().heads);
    assert_eq!(output.stdout, fixture.call("show", &["--geo", "US-TX", "--basis", "Residence"]).0.stdout);
    assert!(!String::from_utf8(output.stdout).unwrap().contains("https://"));
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn status_and_lane_actions_open_only_the_displayed_basis_at_the_original_snapshot() {
    let fixture = current();
    let before = fingerprint(&fixture.root);
    let status_args = ["data", "status", "--source", "cdc-wonder-1.02", "--limit", "1"];
    let (out, first) = verified(fixture.process().args(status_args).arg("--json").output().unwrap());
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(first.next_actions()[0].command.verb, "data status");
    let (_, second) = fixture.follow(&first, "data status");
    let (_, lanes) = fixture.call("lanes", &[]);
    let links: Vec<_> = lanes.next_actions().iter().filter(|a| a.command.verb == "demand vintage list").collect();
    assert_eq!(links.len(), 2);
    for (index, status) in [&first, &second].into_iter().enumerate() {
        let sources = object(status.data().get("sources").unwrap());
        let visible = sources.get("lanes").unwrap().as_array().unwrap();
        assert_eq!(visible.len(), 1);
        let lane = text(object(&visible[0]), "lane");
        let actions: Vec<_> = status.next_actions().iter().filter(|a| a.command.verb == "demand vintage list").collect();
        assert_eq!(actions.len(), 1);
        let command = &actions[0].command;
        assert_eq!(command, &links[index].command);
        assert!(command.argv.windows(2).any(|args| args == ["--source", lane]));
        assert!(command.argv.windows(2).any(|args| args == ["--world", WORLD]));
        assert!(command.argv.iter().any(|value| value == "--json"));
        let (out, list) = fixture.follow(status, "demand vintage list");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(list.anchor(), status.anchor());
        assert_eq!(text(demand(&list), "observed_at"), text(sources, "observed_at"));
        assert_eq!(text(demand(&list), "authenticated_captures"), "3");
        let ids: Vec<_> = rows(&list).iter().map(|row| {
            let capture = object(object(row).get("capture").unwrap());
            assert_eq!(text(capture, "lane"), lane);
            text(capture, "entry_id")
        }).collect();
        let expected = if index == 0 { vec![fixture.ids[0], fixture.ids[2]] } else { vec![fixture.ids[1]] };
        assert_eq!(ids, expected.iter().map(ToString::to_string).collect::<Vec<_>>());
        let (out, rights) = fixture.follow(&list, "data rights show");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(text(object(rights.data().get("sources").unwrap()), "artifact"), text(object(&visible[0]), "latest_artifact"));
    }
    for args in [&status_args[..], &["demand", "lanes", "--limit", "1"]] {
        let human = fixture.process().args(args).output().unwrap();
        assert_eq!(human.status.code(), Some(0));
        let display = String::from_utf8(human.stdout).unwrap();
        assert!(display.lines().any(|line| line == links[0].command.render_display()));
        assert!(!display.contains(&links[1].command.render_display()));
    }
    let cmd = &links[0].command;
    let (out, page) = verified(fixture.process().args(cmd.verb.split_whitespace()).args(&cmd.argv)
        .args(["--limit", "1"]).env("SOURCE_DATE_EPOCH", "9000000").output().unwrap());
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(page.anchor(), first.anchor());
    assert_eq!(page.next_actions()[0].command.verb, "demand vintage list");
    let (_, last) = fixture.follow(&page, "demand vintage list");
    assert_eq!(last.anchor(), first.anchor());
    assert_eq!(rows(&last).len(), 1);
    assert!(next(&last).is_none());
    let (out, comparison) = fixture.follow(&last, "demand revisions");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(comparison.claims().len(), 8);
    assert_eq!(before, fingerprint(&fixture.root));
    let trace = fs::read_to_string(fixture.trace_log()).unwrap();
    for event in ["data_status_read", "demand_tape_inspection_read"] { assert!(trace.contains(event)); }
    for raw in ["12000000,observed", "50000000,observed", "https://wonder.cdc.gov"] {
        assert!(!trace.contains(raw));
    }
}

#[test]
fn a_saved_vintage_start_refuses_scope_clock_archive_and_anchor_changes() {
    let fixture = current();
    let (path, _) = alternative_archive(&fixture.root);
    let (_, lanes) = fixture.call("lanes", &["--source", "wonder-provisional-residence"]);
    let cmd = &lanes.next_actions().iter().find(|a| a.command.verb == "demand vintage list").unwrap().command;
    let token = &cmd.argv.windows(2).find(|a| a[0] == "--cursor").unwrap()[1];
    for (verb, source) in [
        ("lanes", "wonder-provisional-residence"),
        ("vintage list", "wonder-provisional-occurrence"),
        ("vintage list", "1.02"),
    ] {
        let (output, response) = fixture.call(verb, &["--source", source, "--cursor", token]);
        refusal(&output, &response, 346);
    }
    let saved = || {
        let mut run = fixture.process();
        run.args(cmd.verb.split_whitespace()).args(&cmd.argv);
        run
    };
    for output in [
        saved().env("SOURCE_DATE_EPOCH", "999").output().unwrap(),
        saved().env(SELECTOR, path).output().unwrap(),
    ] {
        let (output, response) = verified(output);
        refusal(&output, &response, 346);
        assert!(response.data().get("demand").is_none());
    }
    fixture.unrelated(900, 0);
    let (output, response) = verified(saved().output().unwrap());
    refusal(&output, &response, 346);
    assert!(response.claims().is_empty());
}

#[test]
fn status_omits_unavailable_or_broader_vintage_routes() {
    let fixture = current();
    let (path, _) = alternative_archive(&fixture.root);
    let status = |fixture: &Fixture| {
        let mut run = fixture.process();
        run.args(["data", "status", "--json"]);
        run
    };
    let empty = Fixture::new(Vec::new());
    for output in [
        status(&fixture).env(SELECTOR, path).output().unwrap(),
        status(&fixture).env(SELECTOR, "").output().unwrap(),
        status(&fixture).args(["--domain", "us-mortality-live"]).output().unwrap(),
        status(&empty).output().unwrap(),
    ] {
        let (_, page) = verified(output);
        assert!(page.data().get("sources").is_some());
        assert!(!page.next_actions().iter().any(|a| a.command.verb == "demand vintage list"));
    }
    let (_, page) = empty.call("lanes", &[]);
    assert!(!page.next_actions().iter().any(|a| a.command.verb == "demand vintage list"));
}

#[test]
fn discovery_actions_replay_the_verified_pair_across_pages_and_inspect_its_rights() {
    let fixture = current();
    let before = fingerprint(&fixture.root);
    let (_, first) = fixture.call("vintage list", &["--source", "wonder-provisional-residence", "--limit", "1"]);
    assert_eq!(first.next_actions().first().unwrap().command.verb, "demand vintage list");
    assert!(!first.next_actions().iter().any(|a| a.command.verb == "demand revisions"));
    let (_, second) = fixture.follow(&first, "demand vintage list");
    assert_eq!(rows(&second).len(), 1);
    let (output, comparison) = fixture.follow(&second, "demand revisions");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(demand(&comparison), "anchor_ref"), text(demand(&second), "anchor_ref"));
    for (side, index) in [("from", 0), ("to", 2)] {
        let capture = object(demand(&comparison).get(side).unwrap());
        assert_eq!(text(capture, "entry_id"), fixture.ids[index].to_string());
    }
    assert_eq!(text(demand(&comparison), "history_captures"), "2");
    assert_eq!(text(demand(&comparison), "terms_history_captures"), "3");
    assert_eq!(rows(&comparison).len(), 2);
    assert_eq!(comparison.claims().len(), 8);
    let (output_rights, rights) = fixture.follow(&second, "data rights show");
    assert_eq!(output_rights.status.code(), Some(0));
    let sources = object(rights.data().get("sources").unwrap());
    assert_eq!(text(sources, "artifact"), fixture.ids[2].to_string());
    assert_eq!(text(sources, "anchor_ref"), text(demand(&second), "anchor_ref"));
    let (_, lanes) = fixture.call("lanes", &[]);
    assert_eq!(output.stdout, fixture.follow(&lanes, "demand revisions").0.stdout);
    assert_eq!(output_rights.stdout, fixture.follow(&lanes, "data rights show").0.stdout);
    let human = fixture.process().args(["demand", "lanes"]).output().unwrap();
    assert_eq!(human.status.code(), Some(0));
    let display = String::from_utf8(human.stdout).unwrap();
    for action in lanes.next_actions() {
        if matches!(action.command.verb.as_str(), "demand revisions" | "data rights show") {
            assert!(display.lines().any(|line| line == action.command.render_display()));
        }
    }
    let (_, historical) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", "150"]);
    assert!(!historical.next_actions().iter().any(|a|
        matches!(a.command.verb.as_str(), "data rights show" | "demand revisions")));
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn saved_pair_cannot_avoid_terms_drift_or_missing_evidence_on_the_other_basis() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    for (source, other) in [(Residence, Occurrence), (Occurrence, Residence)] {
        let pair = || vec![
            Capture::new(source, "old", 100, &[("month", "US-TX", "12000000,observed")]),
            Capture::new(source, "new", 200, &[("month", "US-TX", "11000000,observed")]),
        ];
        let original = Fixture::new(pair());
        let (_, discovered) = original.call("vintage list", &["--source", source.lane()]);
        let (output, initial) = original.follow(&discovered, "demand revisions");
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(initial.claims().len(), 4);
        for code in [260, 235] {
            let mut additional = Capture::new(other, "another", 300, &[("month", "US-TX", "50000000,observed")]);
            if code == 260 {
                additional.manifest.wire_version = ManifestVersion::V1;
                additional.manifest.content_len = None;
                additional.terms = b"Revised terms for the same underlying publisher source".to_vec();
                let m = &mut additional.manifest;
                m.terms_digest = Digest32::blake3(&additional.terms);
                m.terms_sha256 = Sha256::digest(&additional.terms);
                m.rights = source_policy(&m.source_id, &m.resolver_lane).unwrap().rights(m.content_digest, m.terms_digest);
            } else {
                additional.backed = false;
            }
            let mut retained = pair();
            retained.push(additional);
            let fixture = Fixture::new(retained);
            assert_eq!(&fixture.ids[..2], original.ids.as_slice());
            let before = fingerprint(&fixture.root);
            let (output, refused) = fixture.follow(&discovered, "demand revisions");
            refusal(&output, &refused, code);
            assert!(refused.claims().is_empty());
            assert!(refused.data().get("demand").is_none());
            let (output_list, refused_list) = fixture.call("vintage list", &["--source", source.lane()]);
            refusal(&output_list, &refused_list, code);
            if code == 260 {
                let (out, status) = verified(fixture.process().args(["data", "status", "--json",
                    "--source", "cdc-wonder-1.02"]).output().unwrap());
                assert_eq!(out.status.code(), Some(4));
                assert!(status.next_actions().iter().any(|a| a.command.verb == "why" && a.command.argv == ["260"]));
                assert!(!status.next_actions().iter().any(|a| a.command.verb == "demand vintage list"));
            }
            let trace = fs::read_to_string(fixture.trace_log()).unwrap();
            for withheld in ["Revised terms", "50000000,observed", "12000000,observed"] {
                assert!(!String::from_utf8_lossy(&output.stdout).contains(withheld));
                assert!(!trace.contains(withheld));
            }
            assert_eq!(before, fingerprint(&fixture.root));
        }
    }
}

#[test]
fn comparison_actions_recheck_protection_without_combining_counts_across_bases() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    let pair = || vec![
        Capture::new(Residence, "old", 100, &[("month", "US-TX", "12000000,observed")]),
        Capture::new(Residence, "new", 200, &[("month", "US-TX", "11000000,observed")]),
    ];
    let (_, saved) = Fixture::new(pair()).call("lanes", &["--source", Residence.lane()]);
    for (basis, protected) in [(Residence, true), (Occurrence, false)] {
        let mut captures = pair();
        captures.push(Capture::new(basis, "protected", 300, &[("month", "US-CA", ",suppressed")]));
        let fixture = Fixture::new(captures);
        let (output, view) = fixture.follow(&saved, "demand revisions");
        assert_eq!(demand(&view).get("numeric_revisions_withheld"), Some(&JsonValue::Bool(protected)));
        assert_eq!(rows(&view).len(), 1);
        if protected {
            assert_eq!(output.status.code(), Some(4));
            assert!(view.claims().is_empty());
            let raw = String::from_utf8(output.stdout).unwrap();
            for field in ["12000000", "11000000", "\"lo\"", "\"hi\""] {
                assert!(!raw.contains(field));
            }
        } else {
            assert_eq!(output.status.code(), Some(0));
            assert_eq!(view.claims().len(), 4);
        }
    }
    let mut captures = pair();
    let mut unrelated = Capture::for_lane("2.04", "cpi-segd02", "cpi.price-index", "cpi", 300,
        &[("month", "US", "300000000,observed")]);
    unrelated.backed = false;
    captures.push(unrelated);
    let (output, comparison) = Fixture::new(captures).follow(&saved, "demand revisions");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(demand(&comparison), "terms_history_captures"), "2");
}

#[test]
fn incompatible_or_out_of_order_neighbors_never_generate_a_comparison() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let capture = |vintage, release| Capture::new(Residence, vintage, release, &[("month", "US-TX", "12000000,observed")]);
    let mut other_population = capture("middle", 200);
    other_population.manifest.pop_vintage = Some("PEP-2024".into());
    for retained in [
        vec![capture("first", 100), other_population, capture("last", 300)],
        vec![capture("late-fetch", 100).fetched(301), capture("early-fetch", 200)],
        vec![capture("later-release", 200), capture("prior-release", 100).fetched(301)],
    ] {
        let fixture = Fixture::new(retained);
        let (output, view) = fixture.call("vintage list", &[]);
        assert_eq!(output.status.code(), Some(0));
        assert!(!view.next_actions().iter().any(|a| a.command.verb == "demand revisions"));
        assert!(view.next_actions().iter().any(|a| a.command.verb == "data rights show"));
    }
}

#[test]
fn discovery_respects_the_revision_limit_before_truncating_a_page() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let fixture = Fixture::new((1..=65).map(|release| {
        Capture::new(Residence, &format!("v{release}"), release, &[("month", "US-TX", "12000000,observed")])
    }).collect());
    let (output, view) = fixture.call("vintage list", &["--limit", "2"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(rows(&view).len(), 2);
    assert!(next(&view).is_some());
    assert!(view.next_actions().iter().any(|a| a.command.verb == "data rights show"));
    assert!(!view.next_actions().iter().any(|a| a.command.verb == "demand revisions"));
    let (out, refused) = fixture.call("revisions", &[
        "--from", &fixture.ids[0].to_string(), "--to", &fixture.ids[1].to_string(),
    ]);
    refusal(&out, &refused, 235);
}

#[test]
fn historical_cut_requires_source_capture_release_and_committed_evidence_availability() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let mut old = Capture::new(Residence, "old", 100, &[("month", "US-TX", "12000000,observed")]); old.recorded = Some(350);
    let mut new = Capture::new(Residence, "new", 200, &[("month", "US-TX", "14000000,observed")]); new.recorded = Some(400);
    let fixture = Fixture::new(vec![old, new]);
    let (output, missing) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", "300"]);
    assert_eq!(output.status.code(), Some(4)); assert_eq!(text(demand(&missing), "selection_state"), "Missing");
    assert!(rows(&missing).is_empty());
    let (_, old) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", "350"]);
    assert_eq!(count(&old, &rows(&old)[0]), 12);
    assert_eq!(text(selected(&old), "committed_available_upper_micros"), "350000000");
    let (_, new) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", "400"]);
    assert_eq!(count(&new, &rows(&new)[0]), 14);
    assert_eq!(old.anchor().as_of, new.anchor().as_of, "historical cut does not replace the observation anchor");
    assert_ne!(text(demand(&old), "as_of"), text(demand(&new), "as_of"));
}

#[test]
fn backdated_entry_cannot_make_later_committed_source_dependencies_historically_available() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let mut capture = Capture::new(Residence, "late-documents", 100, &[("month", "US-TX", "12000000,observed")]);
    capture.recorded = Some(400);
    capture.entry_recorded = Some(200);
    capture.offset_bound_us = 1_000_000;
    let fixture = Fixture::new(vec![capture]);
    for cut in ["300", "400"] {
        let (output, missing) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", cut]);
        assert_eq!(output.status.code(), Some(4));
        assert_eq!(text(demand(&missing), "selection_state"), "Missing");
        assert!(rows(&missing).is_empty()); assert!(missing.claims().is_empty());
    }
    let (output, available) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", "401"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(selected(&available), "committed_available_upper_micros"), "401000000");
    assert_eq!(count(&available, &rows(&available)[0]), 12);
}

#[test]
fn latest_absence_and_withdrawal_never_resurrect_older_counts_or_become_zero() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let fixture = Fixture::new(vec![Capture::new(Residence, "old", 100, &[("month", "US-TX", "12000000,observed")]),
        Capture::new(Residence, "new", 200, &[("month", "US-CA", "14000000,observed")])]);
    let (output, missing) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence"]);
    assert_eq!(output.status.code(), Some(4)); assert_eq!(text(demand(&missing), "selection_state"), "Absent");
    assert_eq!(text(selected(&missing), "vintage"), "new"); assert!(missing.claims().is_empty());
    for marker in ["withdrawn", "source-gone"] {
        let value = format!(",{marker}");
        let fixture = Fixture::new(vec![Capture::new(Residence, "old", 100, &[("month", "US-TX", "12000000,observed")]),
            Capture::new(Residence, "new", 200, &[("month", "US-TX", &value)])]);
        let (output, state) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence"]);
        assert_eq!(output.status.code(), Some(4)); assert_eq!(rows(&state).len(), 1); assert!(state.claims().is_empty());
        assert_eq!(object(&rows(&state)[0]).get("claim_ref"), Some(&JsonValue::Null));
    }
}

#[test]
fn later_suppression_protects_historical_and_other_geography_reads_without_combining_bases() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    let fixture = Fixture::new(vec![Capture::new(Residence, "old", 100, &[("month", "US-TX", "12000000,observed")]),
        Capture::new(Occurrence, "occurrence", 150, &[("month", "US-TX", "20000000,observed")]),
        Capture::new(Residence, "protected", 300, &[("month", "US-CA", ",suppressed")])]);
    let (output, protected) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", "200", "--limit", "1"]);
    assert_eq!(output.status.code(), Some(4)); assert_eq!(text(object(&rows(&protected)[0]), "state"), "Protected");
    assert!(protected.claims().is_empty());
    let raw = String::from_utf8(output.stdout).unwrap();
    for secret in ["12000000", "recorded deaths=", "\"lo\"", "\"hi\""] { assert!(!raw.contains(secret)); }
    let (_, occurrence) = fixture.call("show", &["--geo", "US-TX", "--basis", "Occurrence"]);
    assert_eq!(count(&occurrence, &rows(&occurrence)[0]), 20);
}

#[test]
fn old_or_filtered_capture_documents_must_authenticate_before_any_display_selection() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    let mut bad = Capture::new(Occurrence, "unbacked", 300, &[("month", "US-CA", "11000000,observed")]); bad.backed = false;
    let fixture = Fixture::new(vec![Capture::new(Residence, "valid", 100, &[("month", "US-TX", "12000000,observed")]), bad]);
    let before = fingerprint(&fixture.root);
    let (output, envelope) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", "200"]);
    refusal(&output, &envelope, 235); assert_eq!(before, fingerprint(&fixture.root));
    for document in ["manifest", "content", "terms"] {
        let fixture = current(); let old = &fixture.captures[0];
        let digest = match document { "manifest" => Digest32::blake3(&old.bytes()), "content" => old.manifest.content_digest, _ => old.manifest.terms_digest };
        fs::write(fixture.partition.join("cas").join(format!("{digest}.obj")), b"synthetic corruption").unwrap();
        let (output, envelope) = fixture.call("lanes", &["--source", "wonder-provisional-occurrence", "--limit", "1"]);
        refusal(&output, &envelope, 235);
    }
    let mut cpi = Capture::for_lane("2.04", "cpi-segd02", "cpi.price-index", "cpi", 200, &[("month", "US", "300000000,observed")]);
    cpi.backed = false;
    let fixture = Fixture::new(vec![Capture::new(Residence, "valid", 100, &[("month", "US-TX", "12000000,observed")]), cpi]);
    let (output, envelope) = fixture.call("lanes", &[]); refusal(&output, &envelope, 235);
}

#[test]
fn release_age_and_pending_expiry_are_not_refreshed_by_recapture() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let bound = source_policy("1.02", Residence.lane()).unwrap().max_age_seconds as i64;
    let fixture = Fixture::new(vec![Capture::new(Residence, "recaptured", 100, &[("month", "US-TX", "12000000,observed")]).fetched(100 + bound - 1)]);
    let (output, stale) = fixture.at(101 + bound, "show", &["--geo", "US-TX", "--basis", "Residence"]);
    assert_eq!(output.status.code(), Some(4)); assert_eq!(text(selected(&stale), "freshness_at_read"), "Stale");
    assert_eq!(count(&stale, &rows(&stale)[0]), 12, "stale retained counts remain labelled readable");
    let mut pending = Capture::new(Residence, "pending", 100, &[("month", "US-TX", "12000000,observed")]);
    pending.manifest.freshness = FreshnessState::MonthlyBatchPending;
    let fixture = Fixture::new(vec![pending]);
    let (output, pending) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence"]);
    assert_eq!(output.status.code(), Some(4)); assert_eq!(text(selected(&pending), "freshness_at_read"), "MonthlyBatchPending");
    let (_, expired) = fixture.at(100 + bound, "show", &["--geo", "US-TX", "--basis", "Residence"]);
    assert_eq!(text(selected(&expired), "freshness_at_read"), "Stale");
    assert_eq!(text(selected(&expired), "freshness_at_capture"), "MonthlyBatchPending");
}

#[test]
fn empty_provisioned_tape_is_missing_but_missing_cells_and_bad_heads_refuse() {
    let fixture = Fixture::new(vec![]); let before = fingerprint(&fixture.root);
    let (output, lanes) = fixture.call("lanes", &[]);
    assert_eq!(output.status.code(), Some(4)); assert_eq!(rows(&lanes).len(), 2); assert!(lanes.anchor().heads.is_empty());
    for row in rows(&lanes) { assert_eq!(text(object(row), "state"), "Missing"); }
    let (output, absent) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence"]);
    assert_eq!(output.status.code(), Some(4)); assert_eq!(text(demand(&absent), "selection_state"), "Missing");
    assert!(absent.claims().is_empty()); assert_eq!(before, fingerprint(&fixture.root));
    let fixture = Fixture::provision(vec![], false);
    let (output, envelope) = fixture.call("lanes", &[]); refusal(&output, &envelope, 235);
    let fixture = current(); fs::write(fixture.partition.join("cells/tape/head"), b"bad authenticated head").unwrap();
    let (output, envelope) = fixture.call("lanes", &[]); refusal(&output, &envelope, 235);
}

#[test]
fn complete_dense_pages_keep_every_claim_at_the_original_observation_time() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let slots: Vec<_> = (0..45).map(|index| format!("period-{index:03}")).collect();
    let input: Vec<_> = slots.iter().map(|slot| (slot.as_str(), "US-TX", "12000000,observed")).collect();
    let fixture = Fixture::new(vec![Capture::new(Residence, "dense", 100, &input)]);
    let mut continuation = None::<String>; let mut seen = BTreeSet::new(); let mut pages = 0; let mut observation = None;
    loop {
        let mut args = vec!["--geo", "US-TX", "--basis", "Residence", "--limit", "1000"];
        if let Some(cursor) = continuation.as_deref() { args.extend(["--cursor", cursor]); }
        let (output, envelope) = fixture.at(if pages == 0 { 1000 } else { 50_000_000 }, "show", &args);
        assert_eq!(output.status.code(), Some(0)); assert!(!rows(&envelope).is_empty());
        assert_eq!(rows(&envelope).len(), envelope.claims().len());
        let at = text(demand(&envelope), "observed_at").to_owned();
        if let Some(original) = &observation { assert_eq!(&at, original); } else { observation = Some(at); }
        for row in rows(&envelope) {
            assert_eq!(count(&envelope, row), 12);
            let slot = text(object(object(row).get("support").unwrap()), "slot"); assert!(seen.insert(slot.to_owned()));
        }
        continuation = next(&envelope).map(str::to_owned); pages += 1;
        if continuation.is_none() { break; } assert!(pages < 46);
        let next = envelope.next_actions().iter().find(|action| action.command.verb == "demand show").unwrap();
        assert!(next.command.argv.windows(2).any(|pair| pair == ["--geo", "US-TX"]));
    }
    assert_eq!(seen.len(), 45); assert!(pages > 1, "full envelope budget must constrain large pages");
}

#[test]
fn continuation_rejects_changed_authority_context_filters_world_data_anchor_and_time() {
    let fixture = current();
    let (_, first) = fixture.call("lanes", &["--limit", "1"]); let cursor = next(&first).unwrap().to_owned();
    let (prefix, position) = cursor.rsplit_once(':').unwrap();
    assert_eq!(position, "1");
    let replay = format!("{prefix}:0");
    let (output, envelope) = fixture.call("lanes", &["--cursor", &replay]);
    refusal(&output, &envelope, 346);
    for args in [vec!["--cursor", cursor.as_str(), "--source", "wonder-provisional-residence"], vec!["--cursor", cursor.as_str(), "--source", "1.02"]] {
        let (output, envelope) = fixture.call("lanes", &args); refusal(&output, &envelope, 346);
    }
    let (output, envelope) = fixture.call("vintage list", &["--cursor", &cursor]); refusal(&output, &envelope, 346);
    let (output, envelope) = fixture.at(999, "lanes", &["--cursor", &cursor]); refusal(&output, &envelope, 346);
    Fixture::catalog(&fixture.root, Digest32::blake3(b"changed world data"));
    let (output, envelope) = fixture.call("lanes", &["--cursor", &cursor]); refusal(&output, &envelope, 346);
    Fixture::catalog(&fixture.root, Digest32::blake3(b"synthetic Tape inspection world"));
    fixture.unrelated(900, 0);
    let (output, envelope) = fixture.call("lanes", &["--cursor", &cursor]); refusal(&output, &envelope, 346);
}

#[test]
fn comparisons_wait_for_every_dependency_even_when_the_entry_is_earlier() {
    use DemandSource::WonderProvisionalResidence as Residence;
    for (offset, too_early) in [(1_000_000, false), (1_000_001, true)] {
        let first = Capture::new(Residence, "first", 100, &[("month", "US-TX", "12000000,observed")]);
        let mut second = Capture::new(Residence, "second", 200, &[("month", "US-TX", "11000000,observed")]);
        second.recorded = Some(999);
        second.entry_recorded = Some(201);
        second.offset_bound_us = offset;
        let fixture = Fixture::new(vec![first, second]);
        let before = fingerprint(&fixture.root);
        let from = fixture.ids[0].to_string();
        let to = fixture.ids[1].to_string();
        let pair = ["--from", from.as_str(), "--to", to.as_str()];
        let (discovery, list) = fixture.call("vintage list", &[]);
        let (output, comparison) = fixture.call("revisions", &pair);
        if too_early {
            refusal(&discovery, &list, 108);
            refusal(&output, &comparison, 234);
            assert!(comparison.data().get("demand").is_none());
            assert!(comparison.claims().is_empty());
            assert!(comparison.page().is_none());
        } else {
            assert_eq!(discovery.status.code(), Some(0));
            assert_eq!(output.status.code(), Some(0));
            assert_eq!(text(demand(&comparison), "anchor_ref"), text(demand(&list), "anchor_ref"));
        }
        let (ready, envelope) = fixture.at(1001, "revisions", &pair);
        assert_eq!(ready.status.code(), Some(0));
        assert_eq!(rows(&envelope).len(), 1);
        assert_eq!(ready.stdout, fixture.at(1001, "revisions", &pair).0.stdout);
        let log = fs::read_to_string(fixture.trace_log()).unwrap();
        assert!(log.contains(r#""event":"demand_revisions_read""#));
        for secret in ["12000000,observed", "Synthetic confirmed source terms", "https://wonder.cdc.gov"] {
            assert!(!log.contains(secret));
        }
        assert_eq!(before, fingerprint(&fixture.root));
    }
}

#[test]
fn comparison_continuation_cannot_borrow_a_later_observation_clock() {
    let fixture = current();
    let from = fixture.ids[0].to_string();
    let to = fixture.ids[2].to_string();
    let pair = ["--from", from.as_str(), "--to", to.as_str(), "--limit", "1"];
    let (output, initial) = fixture.call("revisions", &pair);
    assert_eq!(output.status.code(), Some(0));
    let mut continuation = pair.to_vec();
    continuation.extend(["--cursor", next(&initial).unwrap()]);
    fixture.unrelated(1000, 1);
    let before = fingerprint(&fixture.root);
    let (output, refused) = fixture.at(1001, "revisions", &continuation);
    refusal(&output, &refused, 234);
    assert!(refused.claims().is_empty());
    let (output, restarted) = fixture.at(1001, "revisions", &pair);
    assert_eq!(output.status.code(), Some(0));
    assert_ne!(text(demand(&initial), "anchor_ref"), text(demand(&restarted), "anchor_ref"));
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn future_source_and_all_record_uncertainty_bounds_are_rejected_before_filters() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let mut future = Capture::new(Residence, "future", 1100, &[("month", "US-TX", "12000000,observed")]); future.recorded = Some(90);
    let fixture = Fixture::new(vec![future]);
    let (output, envelope) = fixture.call("lanes", &["--source", "wonder-provisional-occurrence"]); refusal(&output, &envelope, 108);
    for (seconds, offset, valid) in [(1001, 0, false), (999, 1_000_001, false), (999, 1_000_000, true)] {
        let fixture = current(); fixture.unrelated(seconds, offset);
        let (output, envelope) = fixture.call("lanes", &[]);
        if valid { assert_eq!(output.status.code(), Some(0)); } else { refusal(&output, &envelope, 108); }
    }
}

#[test]
fn explicit_bad_archive_configuration_does_not_fall_back_and_partition_identity_is_required() {
    let fixture = current();
    for config in ["", "relative.json"] {
        let (output, envelope) = verified(fixture.command("lanes", &[]).env("FDCARE_DEMAND_CONFIG", config).output().unwrap());
        refusal(&output, &envelope, 346);
        assert!(envelope.data().get("demand").is_none(), "an explicit invalid archive must not expose Tape data");
    }
    for (name, value, code) in [("FDCARE_TENANT", "other-tenant", 235), ("FDCARE_WORLD", "sim:W-other-tape", 235), ("FDCARE_WORLD", "real:W-demand-tape-inspect", 308)] {
        let (output, envelope) = verified(fixture.command("lanes", &[]).env(name, value).output().unwrap()); refusal(&output, &envelope, code);
    }
    let (output, envelope) = fixture.call("lanes", &["--world", "real:W-demand-tape-inspect"]);
    refusal(&output, &envelope, 325);
    let (output, envelope) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--source", "wonder-provisional-occurrence"]);
    refusal(&output, &envelope, 101);
    let (output, envelope) = fixture.call("show", &["--geo", "US-TX", "--basis", "Residence", "--as-of", "0100"]);
    refusal(&output, &envelope, 346);
}
