//! Real binary reads over retained synthetic captures in a MAC-chained tape.
//! These fixtures are format and mechanism tests, never live captures or gate evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::claim::Color;
use fdcare_claim::envelope::EnvelopeClaimRepr;
use fdcare_claim::lift::epistemic::EvidenceClass;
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
use fdcare_world::demand::DemandSource;

const WORLD: &str = "sim:W-demand-tape";
const TENANT: &str = "demand-tape-operator";
static NEXT: AtomicU64 = AtomicU64::new(1);

struct Capture {
    manifest: SourceManifest,
    content: Vec<u8>,
    terms: Vec<u8>,
    backed: bool,
}

impl Capture {
    fn new(source: DemandSource, vintage: &str, release: i64, rows: &[(&str, &str)]) -> Self {
        let mut text = format!("{OBSERVATION_HEADER}\n");
        for (region, value) in rows {
            text.push_str(&format!("q-deaths,2026-10,{},{region},30,{value}\n", source.measurand()));
        }
        let content = text.into_bytes();
        let terms = b"Synthetic confirmed WONDER terms; binary integration fixture only".to_vec();
        let content_digest = Digest32::blake3(&content);
        let terms_digest = Digest32::blake3(&terms);
        let policy = source_policy("1.02", source.lane()).unwrap();
        let manifest = SourceManifest {
            wire_version: ManifestVersion::V2,
            content_len: Some(content.len() as u64),
            source_id: "1.02".into(), resolver_lane: source.lane().into(), adapter: ADAPTER_ID.into(),
            endpoint_url: "https://wonder.cdc.gov/mcd-icd10-provisional.html".into(),
            fetched: DcInstant::from_secs(release + 1).unwrap(),
            release_available_lo: DcInstant::from_secs(release).unwrap(),
            pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(86_400)).unwrap(),
            data_vintage: vintage.into(), pop_vintage: Some("PEP-2025".into()),
            content_digest, terms_digest,
            content_sha256: Sha256::digest(&content), terms_sha256: Sha256::digest(&terms),
            rights: policy.rights(content_digest, terms_digest), lane: policy.licence_lane,
            edition: Some("synthetic-edition-a".into()), access: AccessState::OperatorControlled,
            acquisition: None, pii_stripped_attestation: None,
            freshness: FreshnessState::Current, max_age_seconds: policy.max_age_seconds,
        };
        Self { manifest, content, terms, backed: true }
    }

    fn bytes(&self) -> Vec<u8> { self.manifest.to_canonical_bytes().unwrap() }

    fn entry(&self) -> TapeEntry {
        let digest = self.manifest.digest().unwrap();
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

struct Fixture { root: PathBuf, captures: Vec<Capture>, ids: Vec<TapeEntryId>, partition: PathBuf }

impl Fixture {
    fn new(captures: Vec<Capture>) -> Self {
        let root = loop {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/demand-tape-cli")
                .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            if !path.exists() {
                fs::create_dir_all(&path).unwrap();
                break path.canonicalize().unwrap();
            }
        };
        let selector = WorldSelector::parse(WORLD).unwrap();
        let catalog = WorldCatalog::new(vec![WorldDescriptor::new(selector.clone(),
            Digest32::blake3(b"synthetic demand tape world")).unwrap()]).unwrap();
        fs::write(root.join("worlds.toml"), catalog.to_toml()).unwrap();
        fs::write(root.join("keys.toml"), format!("tape = \"{}\"\ncase = \"{}\"\n",
            "71".repeat(32), "72".repeat(32))).unwrap();
        let mut store = FilesystemStore::create(&root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), Self::keys()).unwrap();
        let partition = store.partition_path().to_owned();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink).unwrap();
        let mut ids = Vec::new();
        for capture in &captures {
            let mut append = |kind, bytes, deps| {
                writer.append(&mut store, AppendRequest {
                    world: WorldKind::Sim, kind, body_bytes: bytes, deps,
                    recorded: RecordTime::new(capture.manifest.fetched.as_micros(), "synthetic-source-clock", 0).unwrap(),
                    metadata: MetadataContract::non_personal(), expected_seq: None,
                }, &mut NoopTraceSink).unwrap().record.seq
            };
            let content = append(RecordKind::ClaimCommit, capture.content.clone(), vec![]);
            let terms = append(RecordKind::ClaimCommit, capture.terms.clone(), vec![]);
            let manifest = append(RecordKind::ClaimCommit, capture.bytes(),
                vec![(CellId::Tape, content), (CellId::Tape, terms)]);
            let entry = capture.entry();
            let deps = if capture.backed { vec![(CellId::Tape, manifest)] } else { vec![] };
            append(RecordKind::TapeEntry, entry.to_canonical_bytes().unwrap(), deps);
            ids.push(entry.entry_id().unwrap());
        }
        writer.close(&mut store).unwrap();
        drop(store);
        Self { root, captures, ids, partition }
    }

    fn keys() -> BTreeMap<CellId, CellMacKey> {
        BTreeMap::from([(CellId::Tape, CellMacKey::from_bytes([0x71; 32])),
            (CellId::Case, CellMacKey::from_bytes([0x72; 32]))])
    }

    fn plain_command(&self, from: usize, to: usize, extra: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().current_dir(&self.root)
            .args(["demand", "revisions", "--from", &self.ids[from].to_string(), "--to", &self.ids[to].to_string()])
            .args(extra)
            .env("FDCARE_WORLD", WORLD).env("FDCARE_WORLD_CATALOG", self.root.join("worlds.toml"))
            .env("FDCARE_STORE_ROOT", self.root.join("ledger")).env("FDCARE_STORE_KEYS", self.root.join("keys.toml"))
            .env("FDCARE_TENANT", TENANT).env("SOURCE_DATE_EPOCH", "1000");
        command
    }

    fn command(&self, from: usize, to: usize, extra: &[&str]) -> Command {
        let mut command = self.plain_command(from, to, extra);
        command.arg("--json");
        command
    }

    fn call(&self, from: usize, to: usize, extra: &[&str]) -> (Output, Envelope) {
        verified(self.command(from, to, extra).output().unwrap())
    }

    fn advance_unrelated_anchor(&self) {
        let selector = WorldSelector::parse(WORLD).unwrap();
        let mut store = FilesystemStore::open_read_write(&self.root.join("ledger"),
            StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()), Self::keys()).unwrap();
        let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Case, 1, &mut NoopTraceSink).unwrap();
        writer.append(&mut store, AppendRequest {
            world: WorldKind::Sim, kind: RecordKind::Witness,
            body_bytes: b"synthetic unrelated case metadata".to_vec(), deps: vec![],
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
    assert!(output.stdout.len() <= 32 * 1024, "unbounded output");
    (output, envelope)
}

fn object(value: &JsonValue) -> &JsonObject { value.as_object().expect("object") }
fn text<'a>(value: &'a JsonObject, key: &str) -> &'a str { value.get(key).and_then(JsonValue::as_str).expect(key) }
fn demand(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("demand").unwrap()) }
fn rows(envelope: &Envelope) -> &[JsonValue] { demand(envelope).get("rows").and_then(JsonValue::as_array).unwrap() }
fn region(row: &JsonValue) -> &str { text(object(object(row).get("selector").unwrap()), "region") }

fn number(envelope: &Envelope, row: &JsonValue, name: &str) -> f64 {
    let id = text(object(object(row).get("claim_refs").unwrap()), name);
    let claim = envelope.claims().iter().find(|claim| claim.id == id).unwrap();
    assert_eq!(claim.unit, "count:deaths");
    assert_eq!(claim.evidence_class, EvidenceClass::Derived);
    assert_eq!(claim.color, Color::Amber);
    assert_eq!(claim.calibration, "Uncalibrated");
    assert!(claim.provenance.synthetic, "Sim observations must remain synthetic");
    let EnvelopeClaimRepr::Interval { lo: Some(lo), hi: Some(hi), kind } = &claim.repr else {
        panic!("count was not encoded as a typed interval")
    };
    assert_eq!(lo, hi);
    assert_eq!(kind, "Enclosure");
    *lo
}

fn refusal(output: &Output, envelope: &Envelope, code: u16) {
    assert!(!output.status.success());
    assert_eq!(envelope.refusal().unwrap().code.as_u16(), code,
        "{}", String::from_utf8_lossy(&output.stdout));
}

fn fingerprint(path: &Path) -> BTreeMap<PathBuf, Digest32> {
    fn visit(root: &Path, path: &Path, entries: &mut BTreeMap<PathBuf, Digest32>) {
        if path.is_dir() {
            for entry in fs::read_dir(path).unwrap() { visit(root, &entry.unwrap().path(), entries); }
        } else {
            entries.insert(path.strip_prefix(root).unwrap().to_path_buf(), Digest32::blake3(&fs::read(path).unwrap()));
        }
    }
    let mut result = BTreeMap::new();
    visit(path, path, &mut result);
    result
}

fn observed() -> Fixture {
    use DemandSource::WonderProvisionalResidence as Residence;
    Fixture::new(vec![
        Capture::new(Residence, "v10", 100, &[("A", "12000000,observed"), ("B", "20000000,observed"), ("C", "0,observed")]),
        Capture::new(Residence, "v2", 200, &[("A", "11000000,observed"), ("B", "25000000,observed"), ("C", "0,observed")]),
    ])
}

#[test]
fn authenticated_signed_counts_and_zero_page_exactly_without_store_writes() {
    let fixture = observed();
    let before = fingerprint(&fixture.root);
    let mut cursor = None;
    let mut seen = BTreeSet::new();
    loop {
        let mut extra = vec!["--limit", "1"];
        if let Some(value) = cursor.as_deref() { extra.extend(["--cursor", value]); }
        let (output, envelope) = fixture.call(0, 1, &extra);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(envelope.anchor().freshness, AnchorFreshness::Current);
        assert_eq!(envelope.anchor().heads.len(), 1);
        assert_eq!(envelope.anchor().heads[0].cell, "CELL-TAPE");
        assert_eq!(envelope.anchor().heads[0].seq, 7);
        assert_eq!(text(demand(&envelope), "source_mode"), "authenticated_tape");
        assert_eq!(text(demand(&envelope), "history_captures"), "2");
        assert_eq!(text(object(envelope.data().get("reliability").unwrap()), "state"), "Unavailable");
        assert_eq!(text(object(envelope.data().get("world_support").unwrap()), "state"), "Unavailable");
        assert_eq!(envelope.claims().len(), 4);
        let row = &rows(&envelope)[0];
        assert_eq!(text(object(row), "change"), "DerivedNet");
        assert_eq!(text(object(row), "cause"), "Unattributed");
        let expected = match region(row) { "A" => [12.0, 11.0, 0.0, 1.0], "B" => [20.0, 25.0, 5.0, 0.0], "C" => [0.0; 4], _ => panic!("unexpected selector") };
        for (name, expected) in ["before", "after", "added", "removed"].into_iter().zip(expected) {
            assert_eq!(number(&envelope, row, name), expected);
        }
        assert!(seen.insert(region(row).to_owned()));
        cursor = envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        if cursor.is_none() { break; }
        assert!(seen.len() < 4, "cursor failed to advance");
    }
    assert_eq!(seen, BTreeSet::from(["A".to_owned(), "B".to_owned(), "C".to_owned()]));
    assert_eq!(before, fingerprint(&fixture.root));
}

#[test]
fn protection_outside_the_pair_withholds_other_selectors_without_turning_missing_into_zero() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &[("A", "12000000,observed"), ("B", "20000000,observed"), ("D", ",withdrawn")]),
        // Keep the raw scan below disjoint from release timestamps. The
        // paged test separately covers the 200 s / 20000000 collision.
        Capture::new(Residence, "v2", 217, &[("A", "11000000,observed"), ("C", "20000000,observed"), ("D", ",source-gone")]),
        Capture::new(Residence, "v3", 300, &[("unrelated-protected-selector", ",suppressed")]),
    ]);
    let (output, envelope) = fixture.call(0, 1, &[]);
    assert_eq!(output.status.code(), Some(4));
    assert!(envelope.claims().is_empty());
    assert_eq!(text(demand(&envelope), "history_captures"), "3");
    let states: BTreeMap<_, _> = rows(&envelope).iter().map(|row| (region(row), text(object(row), "change"))).collect();
    assert_eq!(states, BTreeMap::from([("A", "Protected"), ("B", "NoLongerPublished"), ("C", "NewlyPublished"), ("D", "Unavailable")]));
    let raw = String::from_utf8(output.stdout).unwrap();
    for secret in ["12000000", "11000000", "20000000", "\"lo\"", "\"hi\"", "net added="] {
        assert!(!raw.contains(secret), "protected payload leaked {secret}");
    }
}

#[test]
fn whole_history_protects_every_revision_page_in_json_and_text() {
    use DemandSource::WonderProvisionalResidence as Residence;

    // Only the state of an unrelated capture changes. A reader that looks
    // just at the selected pair, or only backwards, would publish counts.
    for (earlier, protected) in [(true, true), (false, true), (false, false)] {
        let mut captures = vec![
            Capture::new(
                Residence,
                "v1",
                100,
                &[("A", "12000000,observed"), ("B", "20000000,observed")],
            ),
            Capture::new(
                Residence,
                "v2",
                200,
                &[("A", "11000000,observed"), ("B", "25000000,observed")],
            ),
        ];
        let state = if protected {
            ",suppressed"
        } else {
            "30000000,observed"
        };
        let (position, vintage, release) = if earlier {
            (0, "v0", 50)
        } else {
            (2, "v3", 300)
        };
        captures.insert(
            position,
            Capture::new(Residence, vintage, release, &[("C", state)]),
        );
        let fixture = Fixture::new(captures);
        let before = fingerprint(&fixture.root);
        let from = usize::from(earlier);
        let mut cursor = None;
        let mut seen = BTreeSet::new();
        for page in 0..2 {
            let mut extra = vec!["--limit", "1"];
            if let Some(token) = cursor.as_deref() {
                extra.extend(["--cursor", token]);
            }
            let (output, envelope) = fixture.call(from, from + 1, &extra);
            let plain = fixture
                .plain_command(from, from + 1, &extra)
                .output()
                .unwrap();
            let rendered = std::str::from_utf8(&plain.stdout).unwrap();
            let expected_exit = Some(if protected { 4 } else { 0 });
            assert_eq!(output.status.code(), expected_exit);
            assert_eq!(plain.status.code(), expected_exit);
            assert!(output.stderr.is_empty() && plain.stderr.is_empty());
            let data = demand(&envelope);
            assert_eq!(
                text(object(data.get("to").unwrap()), "release_available_lo_us"),
                "200000000"
            );
            assert_eq!(
                data.get("numeric_revisions_withheld").unwrap().as_bool(),
                Some(protected)
            );
            assert_eq!(text(data, "history_captures"), "3");
            assert_eq!(text(data, "total_rows"), "2");
            let [row] = rows(&envelope) else {
                panic!("expected one revision per page")
            };
            assert!(seen.insert(region(row).to_owned()));
            let fields = object(row);
            assert!(rendered.contains(text(fields, "selector_id")));
            assert_eq!(text(fields, "before_state"), "Observed");
            assert_eq!(text(fields, "after_state"), "Observed");
            if protected {
                assert_eq!(text(fields, "change"), "Protected");
                assert!(envelope.claims().is_empty());
                assert!(object(fields.get("claim_refs").unwrap()).is_empty());
                assert_eq!(
                    fields.keys(),
                    [
                        "selector_id",
                        "selector",
                        "before_state",
                        "after_state",
                        "change",
                        "reason",
                        "claim_refs"
                    ]
                );
                assert!(rendered.contains("Protected"));
                for marker in [
                    "reported ",
                    "net added=",
                    "net removed=",
                    "12000000",
                    "11000000",
                    "20000000",
                    "25000000",
                ] {
                    assert!(
                        !rendered.contains(marker),
                        "protected revision exposed in text"
                    );
                }
            } else {
                let expected = match region(row) {
                    "A" => [12.0, 11.0, 0.0, 1.0],
                    "B" => [20.0, 25.0, 5.0, 0.0],
                    _ => panic!("unexpected region"),
                };
                assert_eq!(envelope.claims().len(), 4);
                for (name, value) in ["before", "after", "added", "removed"]
                    .into_iter()
                    .zip(expected)
                {
                    assert_eq!(number(&envelope, row, name), value);
                }
                let [old, new, added, removed] = expected;
                assert!(rendered.contains(&format!(
                    "reported {old} -> {new}; net added={added}; net removed={removed}"
                )));
            }
            cursor = envelope
                .page()
                .unwrap()
                .list
                .as_ref()
                .unwrap()
                .next_cursor
                .clone();
            assert_eq!(cursor.is_some(), page == 0);
            if let Some(token) = cursor.as_deref() {
                assert!(rendered.contains(token));
            }
        }
        assert_eq!(seen, BTreeSet::from(["A".to_owned(), "B".to_owned()]));
        assert_eq!(before, fingerprint(&fixture.root));
    }
}

#[test]
fn cursor_binds_the_pair_entire_closed_anchor_world_data_and_original_time() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &[("A", "12000000,observed"), ("B", "20000000,observed")]),
        Capture::new(Residence, "v2", 200, &[("A", "11000000,observed"), ("B", "25000000,observed")]),
        Capture::new(Residence, "v3", 300, &[("A", "10000000,observed"), ("B", "26000000,observed")]),
    ]);
    let (_, first) = fixture.call(0, 1, &["--limit", "1"]);
    let cursor = first.page().unwrap().list.as_ref().unwrap().next_cursor.clone().unwrap();
    let (prefix, position) = cursor.rsplit_once(':').unwrap();
    assert_eq!(position, "1");
    for changed in [format!("{prefix}:0"), format!("{prefix}:2")] {
        let (out, result) = fixture.call(0, 1, &["--cursor", &changed]);
        refusal(&out, &result, 346);
    }
    let (later, continued) = verified(fixture.command(0, 1, &["--limit", "1", "--cursor", &cursor])
        .env("SOURCE_DATE_EPOCH", "2000").output().unwrap());
    assert_eq!(later.status.code(), Some(0));
    assert_eq!(first.anchor().as_of, continued.anchor().as_of);
    assert_ne!(region(&rows(&first)[0]), region(&rows(&continued)[0]));
    let (output, envelope) = fixture.call(1, 2, &["--cursor", &cursor]);
    refusal(&output, &envelope, 346);
    let original_worlds = fs::read(fixture.root.join("worlds.toml")).unwrap();
    let changed = WorldCatalog::new(vec![WorldDescriptor::new(WorldSelector::parse(WORLD).unwrap(),
        Digest32::blake3(b"changed world data")).unwrap()]).unwrap();
    fs::write(fixture.root.join("worlds.toml"), changed.to_toml()).unwrap();
    let (output, envelope) = fixture.call(0, 1, &["--cursor", &cursor]);
    refusal(&output, &envelope, 346);
    fs::write(fixture.root.join("worlds.toml"), original_worlds).unwrap();
    fixture.advance_unrelated_anchor();
    let (output, envelope) = fixture.call(0, 1, &["--cursor", &cursor]);
    refusal(&output, &envelope, 346);
}

#[test]
fn byte_budget_includes_all_typed_claims_and_continuation_keeps_every_row() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let names: Vec<_> = (0..17).map(|index| format!("synthetic-region-{index:03}")).collect();
    let before: Vec<_> = names.iter().map(|name| (name.as_str(), "12000000,observed")).collect();
    let after: Vec<_> = names.iter().map(|name| (name.as_str(), "11000000,observed")).collect();
    let fixture = Fixture::new(vec![Capture::new(Residence, "v1", 100, &before), Capture::new(Residence, "v2", 200, &after)]);
    let mut cursor = None;
    let mut seen = BTreeSet::new();
    let mut pages = 0;
    loop {
        let mut args = vec!["--limit", "1000"];
        if let Some(value) = cursor.as_deref() { args.extend(["--cursor", value]); }
        let (output, envelope) = fixture.call(0, 1, &args);
        assert_eq!(output.status.code(), Some(0));
        assert!(!rows(&envelope).is_empty());
        assert_eq!(envelope.claims().len(), rows(&envelope).len() * 4);
        for row in rows(&envelope) { assert!(seen.insert(region(row).to_owned())); }
        cursor = envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        pages += 1;
        if cursor.is_none() { break; }
        assert!(pages < 18, "cursor did not advance");
    }
    assert_eq!(seen.len(), 17);
    assert!(pages > 1, "claim bytes did not contribute to page budget");
}

#[test]
fn missing_history_documents_and_changed_cas_bytes_refuse_instead_of_skipping() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let mut absent = Capture::new(Residence, "v3", 300, &[("A", "14000000,observed")]);
    absent.backed = false;
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &[("A", "12000000,observed")]),
        Capture::new(Residence, "v2", 200, &[("A", "11000000,observed")]), absent,
    ]);
    let (output, envelope) = fixture.call(0, 1, &[]);
    refusal(&output, &envelope, 235);
    for terms in [false, true] {
        let fixture = observed();
        let digest = if terms { fixture.captures[0].manifest.terms_digest } else { fixture.captures[0].manifest.content_digest };
        let object = fixture.partition.join("cas").join(format!("{digest}.obj"));
        let mut bytes = fs::read(&object).unwrap();
        bytes[0] ^= 1;
        fs::write(object, bytes).unwrap();
        let (output, envelope) = fixture.call(0, 1, &[]);
        refusal(&output, &envelope, 235);
    }
}

#[test]
fn adjacent_same_lane_and_population_context_is_required() {
    use DemandSource::{WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence};
    let fixture = Fixture::new(vec![
        Capture::new(Residence, "v1", 100, &[("A", "12000000,observed")]),
        Capture::new(Residence, "v2", 200, &[("A", "11000000,observed")]),
        Capture::new(Residence, "v3", 300, &[("A", "14000000,observed")]),
        Capture::new(Occurrence, "v4", 400, &[("A", "16000000,observed")]),
    ]);
    let (output, envelope) = fixture.call(0, 2, &[]);
    refusal(&output, &envelope, 251);
    let (output, envelope) = fixture.call(0, 3, &[]);
    refusal(&output, &envelope, 101);
    let (output, envelope) = fixture.call(1, 0, &[]);
    refusal(&output, &envelope, 234);
    let mut changed = Capture::new(Residence, "v2", 200, &[("A", "11000000,observed")]);
    changed.manifest.pop_vintage = Some("PEP-2024".into());
    let fixture = Fixture::new(vec![Capture::new(Residence, "v1", 100, &[("A", "12000000,observed")]), changed]);
    let (output, envelope) = fixture.call(0, 1, &[]);
    refusal(&output, &envelope, 726);
}

#[test]
fn mixed_modes_invalid_flags_real_world_and_wrong_tenant_cannot_read() {
    let fixture = observed();
    for flags in [vec!["--geo", "A"], vec!["--since", "v10"], vec!["--lane", "wonder-provisional-residence"],
        vec!["--limit", "0"], vec!["--to", "tape:bad"], vec!["--cursor", "drev1:bad"]] {
        let (output, envelope) = fixture.call(0, 1, &flags);
        refusal(&output, &envelope, 346);
    }
    let (output, envelope) = fixture.call(0, 1, &["--world", "real:closed"]);
    refusal(&output, &envelope, 325);
    let (output, envelope) = verified(fixture.command(0, 1, &[]).env("FDCARE_TENANT", "another-tenant").output().unwrap());
    refusal(&output, &envelope, 235);
}

#[test]
fn fresh_recapture_of_an_old_release_stays_stale_and_never_claims_source_reliability() {
    use DemandSource::WonderProvisionalResidence as Residence;
    let mut recent = Capture::new(Residence, "v2", 200, &[("A", "11000000,observed")]);
    let recaptured = 200 + recent.manifest.max_age_seconds as i64 - 1;
    recent.manifest.fetched = DcInstant::from_secs(recaptured).unwrap();
    recent.manifest.pull_date_utc = CivilDate::from_unix_days(recaptured.div_euclid(86_400)).unwrap();
    let fixture = Fixture::new(vec![Capture::new(Residence, "v1", 100, &[("A", "12000000,observed")]), recent]);
    let (output, envelope) = verified(fixture.command(0, 1, &[]).env("SOURCE_DATE_EPOCH", (recaptured + 2).to_string()).output().unwrap());
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(text(demand(&envelope), "freshness"), "Stale");
    assert_eq!(text(demand(&envelope), "source_reliability"), "UnavailableInAggregateProfile");
    assert_eq!(number(&envelope, &rows(&envelope)[0], "removed"), 1.0);
}
