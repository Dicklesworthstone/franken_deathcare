//! Rules CLI reads use persisted registries and authenticated immutable CAS inputs. These are
//! offline Synthetic test cases, including the published KAT-DC-08 and KAT-DC-09 inputs.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use fdcare_cli::envelope::{
    Envelope, EnvelopeClaimRepr, JsonObject, JsonValue, VerifyOptions, parse_json_bounded,
};
use fdcare_core::acts::HumanId;
use fdcare_core::ids::{Digest32, EditionId, TenantId, WorldKind};
use fdcare_core::kernelctl::KernelRegistry;
use fdcare_core::registry::Milestone;
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    CivilInterval, CoiDeclarationRef, CoverageGap, CoverageKey, CoverageMap, DistinctReview,
    Edition, EditionSet, EditionStatus,
    ExactParameters, Jurisdiction, LawTopic, NullLawTraceSink, ReservedLawRegistry,
    TxPreneedEvaluation, VERIFIER_ROUTE_FIX_TEXT, VecLawTraceSink, VerificationState, VerifierBasis,
    basis_kind_label, decode_fmt_edition_1, encode_fmt_edition_1,
    evaluate_tx_preneed, kat_dc_08_query,
};
use fdcare_ledger::cas::{
    BoundedCasReadError, BoundedCasReader, CasManifest, CasObject, compute_cas_digest,
    read_cas_verified_bounded,
};
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerRefusal, Store};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const TENANT: &str = "rules-offline-fixture";
const EDITION: &str = "US-TX-PRENEED-2026-SYNTH";
const EDITION_PATH: &str = "editions/US-TX/preneed/tx-preneed-2026-synth.toml";
const ASPECT: &str = "preneed_retention_deposit_cancellation";

struct Fixture {
    root: PathBuf,
    registry: PathBuf,
    selector: WorldSelector,
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() { copy_tree(&path, &target); } else { fs::copy(path, target).unwrap(); }
    }
}

impl Fixture {
    fn new() -> Self {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let root = repo.join("target/test-tmp").join(format!("rules-reads-{}-{}-{}",
            std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let registry = root.join("registries");
        copy_tree(&repo.join("registries"), &registry);
        let root = root.canonicalize().unwrap();
        let registry = root.join("registries");
        let selector = WorldSelector::parse("sim:W-rules").unwrap();
        let catalog = WorldCatalog::new(vec![
            WorldDescriptor::new(selector.clone(), Digest32::blake3(b"rules-synthetic-test-bundle")).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("shadow:W-rules").unwrap(), Digest32::blake3(b"shadow-test-bundle")).unwrap(),
            WorldDescriptor::new(WorldSelector::parse("replay:W-rules").unwrap(), Digest32::blake3(b"replay-test-bundle")).unwrap(),
        ]).unwrap();
        fs::write(root.join("catalog.toml"), catalog.to_toml()).unwrap();
        fs::write(root.join("keys.toml"), format!("case = \"{}\"\n", "39".repeat(32))).unwrap();
        let fixture = Self { root, registry, selector };
        drop(FilesystemStore::create(&fixture.root.join("ledger"), fixture.identity(), fixture.keys()).unwrap());
        fixture
    }

    fn identity(&self) -> StoreIdentity {
        StoreIdentity::new(self.selector.world().clone(), TenantId::mint(TENANT).unwrap())
    }

    fn keys(&self) -> BTreeMap<CellId, CellMacKey> {
        BTreeMap::from([(CellId::Case, CellMacKey::from_bytes([0x39; 32]))])
    }

    fn put(&self, text: &str) -> String {
        let digest = compute_cas_digest(text.as_bytes());
        let mut store = FilesystemStore::open_read_write(&self.root.join("ledger"), self.identity(), self.keys()).unwrap();
        store.put_cas_object(WorldKind::Sim, digest, text.as_bytes()).unwrap();
        store.fsync_cas(WorldKind::Sim, digest).unwrap();
        digest.to_hex()
    }

    fn retained_manifest(&self, chunks: Vec<Digest32>, total_bytes: u64) -> Digest32 {
        let manifest = CasManifest {
            total_bytes, object: CasObject::from_chunk_digests(chunks, total_bytes),
        };
        let store = FilesystemStore::open_read_write(&self.root.join("ledger"), self.identity(), self.keys()).unwrap();
        // Retain deliberately invalid FMT-CAS-1 fixtures to exercise the reader's own bounds.
        // The positive chunked-input case below publishes through the real Store API.
        fs::write(store.partition_path().join("cas").join(format!("{}.obj", manifest.object.root)),
            manifest.to_canonical_bytes().unwrap()).unwrap();
        manifest.object.root
    }

    fn verified_lifecycle_fixture(&self, status: EditionStatus) {
        let mut edition = self.edition();
        edition.status = status;
        edition.verification = VerificationState::Verified(DistinctReview::new(
            HumanId::mint(3001), HumanId::mint(3002), VerifierBasis::Counsel,
            CoiDeclarationRef::parse("COI-RULES-LIFECYCLE-OFFLINE").unwrap(),
            Digest32::blake3(b"offline distinct-review fixture; no human review asserted"),
            DcInstant::from_micros(1_800_000_000_000_000),
        ).unwrap());
        self.write_edition(&edition);
        self.sync_coverage();
    }

    fn coverage_aspect(&self, world: &str) -> (JsonObject, JsonObject) {
        let mut cursor: Option<String> = None;
        loop {
            let mut args = vec!["rules", "coverage", "--jur", "US-TX", "--world", world];
            if let Some(cursor) = &cursor { args.extend(["--cursor", cursor]); }
            let envelope = self.call(&args, 4);
            let data = rules(&envelope);
            if let Some(row) = array(data, "rows").iter().map(object).find(|row| text(row, "aspect") == ASPECT) {
                let topic = array(data, "topics").iter().map(object).find(|topic| text(topic, "topic") == "preneed").unwrap();
                return (row.clone(), topic.clone());
            }
            cursor = envelope.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
            assert!(cursor.is_some(), "coverage must retain the requested stored aspect");
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        command.env_clear().args(args).arg("--json")
            .env("FDCARE_WORLD", "sim:W-rules")
            .env("FDCARE_WORLD_CATALOG", self.root.join("catalog.toml"))
            .env("FDCARE_REGISTRIES_DIR", &self.registry)
            .env("FDCARE_STORE_ROOT", self.root.join("ledger"))
            .env("FDCARE_STORE_KEYS", self.root.join("keys.toml"))
            .env("FDCARE_TENANT", TENANT)
            .env("FDCARE_TRACE_LOG", self.root.join("rules.jsonl"))
            .env("SOURCE_DATE_EPOCH", (CivilDate::new(2026, 12, 1).unwrap().to_unix_days() * 86400).to_string());
        command
    }

    fn call(&self, args: &[&str], exit: i32) -> Envelope {
        checked(&self.command(args).output().unwrap(), exit)
    }

    fn evaluate(&self, input: &str, exit: i32) -> Envelope {
        self.call(&["rules", "evaluate", "--edition", EDITION, "--inputs", input], exit)
    }

    fn edition(&self) -> Edition {
        decode_fmt_edition_1(&fs::read_to_string(self.registry.join(EDITION_PATH)).unwrap()).unwrap()
    }

    fn write_edition(&self, edition: &Edition) {
        fs::write(self.registry.join(EDITION_PATH), encode_fmt_edition_1(edition).unwrap()).unwrap();
    }

    fn sync_coverage(&self) {
        let mut paths = vec![self.registry.join("editions")];
        let mut editions = Vec::new();
        while let Some(path) = paths.pop() {
            for entry in fs::read_dir(path).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() { paths.push(path); } else {
                    editions.push(decode_fmt_edition_1(&fs::read_to_string(path).unwrap()).unwrap());
                }
            }
        }
        let editions = EditionSet::from_editions(editions).unwrap();
        let reserved = ReservedLawRegistry::from_toml(
            &fs::read_to_string(self.registry.join("reserved_acts.toml")).unwrap(),
            &fs::read_to_string(self.registry.join("interlocks.toml")).unwrap(),
        ).unwrap();
        let coverage = CoverageMap::build_from_registries(&editions, &reserved, &mut NullLawTraceSink).unwrap();
        fs::write(self.registry.join("coverage.toml"), coverage.to_canonical_toml()).unwrap();
    }

    fn delete_coverage_row(&self) {
        let path = self.registry.join("coverage.toml");
        let map = CoverageMap::from_toml(&fs::read_to_string(&path).unwrap()).unwrap();
        let key = CoverageKey::new(Jurisdiction::parse("US-TX").unwrap(), LawTopic::parse("preneed").unwrap(), ASPECT).unwrap();
        assert!(map.get_exact(&key).is_some());
        fs::write(path, map.without_row(&key).to_canonical_toml()).unwrap();
    }
}

fn input(payments: &[&str], earnings: &str, cancellation: &str) -> String {
    let payments = payments.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ");
    format!("schema = \"fdcare.rules_inputs/1\"\nedition = \"{EDITION}\"\nas_of = \"2026-12-01\"\ncurrency = \"USD\"\ncontract_price_minor = \"1000000\"\npayments_minor = [{payments}]\nearnings_minor = \"{earnings}\"\ncancellation = \"{cancellation}\"\n")
}

fn checked(output: &Output, exit: i32) -> Envelope {
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(exit), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
    let envelope = Envelope::decode_and_verify(stdout.trim(), &VerifyOptions { require_certificate: true, ..VerifyOptions::default() })
        .unwrap_or_else(|error| panic!("{error}\nstdout:\n{stdout}\nstderr:\n{}", String::from_utf8_lossy(&output.stderr)));
    let flags = envelope.flags().to_canonical_json();
    assert_eq!(flags.matches(":false").count(), 12);
    assert!(!flags.contains(":true"));
    envelope
}

fn object(value: &JsonValue) -> &JsonObject { value.as_object().unwrap() }
fn text<'a>(object: &'a JsonObject, name: &str) -> &'a str { object.get(name).and_then(JsonValue::as_str).unwrap() }
fn array<'a>(object: &'a JsonObject, name: &str) -> &'a [JsonValue] { object.get(name).and_then(JsonValue::as_array).unwrap() }
fn rules(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("rules").unwrap()) }
fn refusal(envelope: &Envelope, code: u16) { assert_eq!(envelope.refusal().unwrap().code.as_u16(), code); }

fn partition_bytes(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut pending = vec![root.to_path_buf()];
    let mut out = BTreeMap::new();
    while let Some(path) = pending.pop() {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { pending.push(path); } else { out.insert(path.clone(), fs::read(path).unwrap()); }
        }
    }
    out
}

struct TracedFilesystemReader<'a> {
    store: &'a FilesystemStore,
    reads: std::cell::RefCell<Vec<(Digest32, usize)>>,
}

impl BoundedCasReader for TracedFilesystemReader<'_> {
    fn read_cas_object_bounded(
        &self,
        world: WorldKind,
        digest: Digest32,
        max_bytes: usize,
    ) -> Result<Option<Vec<u8>>, BoundedCasReadError> {
        self.reads.borrow_mut().push((digest, max_bytes));
        self.store.read_cas_object_bounded(world, digest, max_bytes)
    }
}

#[test]
fn bounded_rules_inputs_reject_manifest_and_actual_file_limits_before_traversal() {
    let fixture = Fixture::new();
    let raw = input(&["1000000"], "60000", "PurchaserStandard");
    let chunk = Digest32::from_hex(&fixture.put(&raw)).unwrap();
    let oversized = format!("{raw}{}", " ".repeat(65_537 - raw.len()));
    let oversized_chunk = Digest32::from_hex(&fixture.put(&oversized)).unwrap();
    let too_large = fixture.retained_manifest(vec![chunk], 65_537);
    let too_many = fixture.retained_manifest(vec![chunk, chunk], (2 * raw.len()) as u64);
    let dishonest_total = fixture.retained_manifest(vec![oversized_chunk], raw.len() as u64);
    let before = partition_bytes(&fixture.root.join("ledger"));
    let store = FilesystemStore::open_read_only(&fixture.root.join("ledger"), fixture.identity(), fixture.keys()).unwrap();
    let reader = TracedFilesystemReader { store: &store, reads: std::cell::RefCell::new(Vec::new()) };
    for digest in [oversized_chunk, too_large, too_many] {
        reader.reads.borrow_mut().clear();
        assert!(matches!(
            read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, digest, 65_536, 1),
            Err(BoundedCasReadError::LimitExceeded),
        ));
        assert_eq!(&*reader.reads.borrow(), &[(digest, 65_536)]);
        refusal(&fixture.evaluate(&digest.to_hex(), 2), 346);
    }
    reader.reads.borrow_mut().clear();
    assert!(matches!(
        read_cas_verified_bounded(&reader, WorldKind::Sim, CellId::Case, dishonest_total, 65_536, 1),
        Err(BoundedCasReadError::LimitExceeded),
    ));
    assert_eq!(&*reader.reads.borrow(), &[(dishonest_total, 65_536), (oversized_chunk, raw.len())]);
    refusal(&fixture.evaluate(&dishonest_total.to_hex(), 2), 346);
    assert!(matches!(
        store.read_cas_object_bounded(WorldKind::Shadow, chunk, 65_536),
        Err(BoundedCasReadError::Ledger(LedgerRefusal::CrossWorldMerge { .. })),
    ));
    // The old general read API keeps its existing larger allowance; only this caller's
    // bounded input path enforces 64 KiB. Neither path changes authenticated storage.
    assert_eq!(store.read_cas_object(WorldKind::Sim, oversized_chunk).unwrap().unwrap(), oversized.as_bytes());
    assert_eq!(before, partition_bytes(&fixture.root.join("ledger")));
}

#[test]
fn bounded_chunked_rules_inputs_compute_and_refuse_corruption_without_writes() {
    let fixture = Fixture::new();
    let raw = input(&["1000000"], "60000", "PurchaserStandard");
    let chunk = Digest32::from_hex(&fixture.put(&raw)).unwrap();
    let mut writer = FilesystemStore::open_read_write(
        &fixture.root.join("ledger"), fixture.identity(), fixture.keys(),
    ).unwrap();
    let published = fdcare_ledger::cas::put_cas_chunked(
        &mut writer, WorldKind::Sim, CellId::Case, raw.as_bytes(),
    ).unwrap();
    assert_eq!(published.manifest.object.chunks, vec![chunk]);
    assert!(!published.root_deduped);
    let root = published.manifest.object.root;
    drop(writer);
    let before = partition_bytes(&fixture.root.join("ledger"));
    let direct = fixture.evaluate(&chunk.to_hex(), 0);
    let chunked = fixture.evaluate(&root.to_hex(), 0);
    assert_eq!(text(rules(&direct), "output_digest"), text(rules(&chunked), "output_digest"));
    assert_eq!(text(rules(&chunked), "status"), "Computed");
    assert_eq!(text(rules(&chunked), "inputs_ref"), root.to_hex());
    assert_eq!(before, partition_bytes(&fixture.root.join("ledger")));
    let store = FilesystemStore::open_read_only(&fixture.root.join("ledger"), fixture.identity(), fixture.keys()).unwrap();
    let chunk_path = store.partition_path().join("cas").join(format!("{chunk}.obj"));
    drop(store);
    let mut damaged = raw.into_bytes();
    damaged[0] ^= 1;
    fs::write(chunk_path, damaged).unwrap();
    let corrupt_before = partition_bytes(&fixture.root.join("ledger"));
    refusal(&fixture.evaluate(&root.to_hex(), 8), 235);
    assert_eq!(corrupt_before, partition_bytes(&fixture.root.join("ledger")));
}

#[test]
fn coverage_draft_sim_scenario_preserves_gaps_and_later_world_admission_gates() {
    let fixture = Fixture::new();
    fixture.verified_lifecycle_fixture(EditionStatus::Draft);
    let before = partition_bytes(&fixture.root.join("ledger"));
    for world in ["shadow:W-rules", "replay:W-rules"] {
        refusal(&fixture.call(&["rules", "coverage", "--jur", "US-TX", "--world", world], 8), 524);
    }
    let (row, topic) = fixture.coverage_aspect("sim:W-rules");
    assert_eq!(text(object(row.get("rule").unwrap()), "classification"), "Computable");
    assert_eq!(text(&topic, "computable"), "1");
    fixture.delete_coverage_row();
    let (missing, _) = fixture.coverage_aspect("sim:W-rules");
    assert_eq!(text(object(missing.get("rule").unwrap()), "reason"), "RowMissing");
    assert_eq!(missing.get("coverage_row_present"), Some(&JsonValue::Bool(false)));
    assert_eq!(before, partition_bytes(&fixture.root.join("ledger")));
}

#[test]
fn coverage_superseded_sim_scenario_does_not_open_later_worlds() {
    let fixture = Fixture::new();
    fixture.verified_lifecycle_fixture(EditionStatus::Superseded {
        by: EditionId::mint("US-TX-PRENEED-SUCCESSOR-OFFLINE").unwrap(),
    });
    let before = partition_bytes(&fixture.root.join("ledger"));
    for world in ["shadow:W-rules", "replay:W-rules"] {
        refusal(&fixture.call(&["rules", "coverage", "--jur", "US-TX", "--world", world], 8), 524);
    }
    let (row, topic) = fixture.coverage_aspect("sim:W-rules");
    assert_eq!(text(object(row.get("rule").unwrap()), "classification"), "Computable");
    assert_eq!(text(&row, "verification"), "Verified");
    assert_eq!(text(&topic, "computable"), "1");
    assert_eq!(before, partition_bytes(&fixture.root.join("ledger")));
}

#[test]
fn coverage_checks_scheduled_commencement_beyond_the_stored_projection_interval() {
    let fixture = Fixture::new();
    let mut edition = fixture.edition();
    // Status commencement is checked by the authoritative edition guard even if an imported
    // edition's broader effective interval would let the stored projection offer computation.
    edition.status = EditionStatus::AdoptedScheduled {
        effective: CivilDate::new(2027, 1, 1).unwrap(),
    };
    fixture.write_edition(&edition);
    fixture.sync_coverage();
    refusal(&fixture.call(&["rules", "coverage", "--jur", "US-TX"], 3), 117);
}

#[test]
fn two_known_answers_use_exact_kernels_and_preserve_every_partition_byte() {
    let fixture = Fixture::new();
    let kat08 = fixture.put(&input(&["1000000"], "60000", "PurchaserStandard"));
    let kat09 = fixture.put(&input(&["100000", "50000", "50000"], "0", "PurchaserFirstYear"));
    let before = partition_bytes(&fixture.root.join("ledger"));
    let edition = fixture.edition();
    for (kat, digest, expected) in [("KAT-DC-08", &kat08, "930000"), ("KAT-DC-09", &kat09, "180000")] {
        let envelope = fixture.evaluate(digest, 0);
        let data = rules(&envelope);
        assert_eq!(text(data, "verification"), "Synthetic");
        assert_eq!(text(data, "status"), "Computed");
        assert_eq!(text(data, "inputs_ref"), digest);
        let totals = object(data.get("totals").unwrap());
        assert_eq!(text(object(totals.get("refund").unwrap()), "minor"), expected);
        assert_eq!(text(data, "output_digest"), edition.kats.iter().find(|reference| reference.kat_id == kat).unwrap().expected_digest.to_hex());
        let claim = envelope.claims().iter().find(|claim| claim.id.starts_with("rules-refund-")).unwrap();
        assert_eq!(claim.unit, "USD-cent");
        assert!(matches!(&claim.repr, EnvelopeClaimRepr::Interval { lo: Some(lo), hi: Some(hi), .. }
            if *lo == expected.parse::<f64>().unwrap() && lo == hi));
        assert!(envelope.anchor().heads.is_empty(), "an empty CASE cell must not acquire a fabricated head");
    }
    let page1 = fixture.call(&["rules", "evaluate", "--edition", EDITION, "--inputs", &kat09, "--limit", "1"], 0);
    let cursor = page1.page().unwrap().list.as_ref().unwrap().next_cursor.as_ref().unwrap();
    let page2 = fixture.call(&["rules", "evaluate", "--edition", EDITION, "--inputs", &kat09, "--limit", "1", "--cursor", cursor], 0);
    assert_eq!(text(rules(&page1), "output_digest"), text(rules(&page2), "output_digest"));
    assert_ne!(array(rules(&page1), "schedule"), array(rules(&page2), "schedule"));
    refusal(&fixture.call(&["rules", "evaluate", "--edition", EDITION, "--inputs", &kat08, "--cursor", cursor], 2), 346);
    assert_eq!(before, partition_bytes(&fixture.root.join("ledger")));
    let trace = fs::read_to_string(fixture.root.join("rules.jsonl")).unwrap();
    assert!(trace.contains("tx_preneed"));
    assert!(trace.contains("Synthetic"));
}

#[test]
fn show_exposes_persisted_citations_and_preserves_synthetic_and_assumed_labels() {
    let fixture = Fixture::new();
    let shown = fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneed-deposit"], 0);
    let data = rules(&shown);
    assert_eq!(text(data, "edition"), EDITION);
    assert_eq!(text(data, "topic"), "preneed");
    assert_eq!(text(data, "verification"), "Synthetic");
    assert_eq!(text(data, "status"), "InForce");
    assert!(!array(shown.untrusted(), "citations").is_empty());
    assert!(!JsonValue::Object(data.clone()).to_canonical_json().contains("Tex. Fin. Code"));
    assert!(array(data, "kats").contains(&JsonValue::Str("KAT-DC-08".into())));
    let assumed = fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "holding"], 0);
    assert_eq!(text(rules(&assumed), "verification"), "Assumed");
    let misspelt = fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneeed", "--date", "2026-12-01"], 2);
    refusal(&misspelt, 346);
    // The refusal's own command is the same read with the topic it meant.
    let fix = misspelt.refusal().unwrap().fix_cmd.as_ref().unwrap();
    assert_eq!((fix.verb.as_str(), fix.argv.join(" ").as_str()),
        ("rules show", "--jur US-TX --topic preneed --date 2026-12-01"));
    let mut argv = vec!["rules", "show"];
    argv.extend(fix.argv.iter().map(String::as_str));
    assert_eq!(text(rules(&fixture.call(&argv, 0)), "edition"), EDITION);
    for (named, topic) in [("preneed-refund", "preneed"), ("holding-clock", "holding"), ("waiting-period", "waiting")] {
        let named = fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", named], 0);
        assert_eq!(text(rules(&named), "topic"), topic);
    }
    // No edition of this jurisdiction could answer, so none is suggested.
    let elsewhere = fixture.call(&["rules", "show", "--jur", "US-OH", "--topic", "preneeed"], 2);
    refusal(&elsewhere, 346);
    let suggested = elsewhere.refusal().unwrap().fix_cmd.as_ref();
    assert!(suggested.is_none_or(|command| command.verb != "rules show"));
    refusal(&fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "ftc-civil-penalty"], 8), 524);
    refusal(&fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--date", "2027-01-01"], 6), 114);
    refusal(&fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--date", "2026-02-30"], 2), 346);
    refusal(&fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--topic", "holding"], 2), 346);
    refusal(&fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--made-up"], 2), 346);
}

#[test]
fn coverage_lists_all_reserved_acts_and_deleted_rows_stay_indeterminate() {
    let fixture = Fixture::new();
    let input = fixture.put(&input(&["1000000"], "60000", "PurchaserStandard"));
    let before = fixture.call(&["rules", "coverage", "--jur", "US-TX", "--limit", "1"], 4);
    let data = rules(&before);
    let reserved = ReservedLawRegistry::from_toml(
        &fs::read_to_string(fixture.registry.join("reserved_acts.toml")).unwrap(),
        &fs::read_to_string(fixture.registry.join("interlocks.toml")).unwrap(),
    ).unwrap();
    // Appendix J act IDs expand into jurisdiction-specific rows; retain each row's multiplicity.
    let mut expected_reserved: Vec<_> = reserved.rows().iter().map(|act| (
        act.id.as_str().to_owned(),
        act.jurisdiction.as_str().to_owned(),
        basis_kind_label(&act.basis).to_owned(),
        act.persona.as_str().to_owned(),
        format!("{:?}", act.legal_status),
        act.stages.clone(),
    )).collect();
    let mut actual_reserved: Vec<_> = array(data, "reserved_acts").iter().map(|act| {
        let act = object(act);
        assert!(!text(act, "basis").is_empty());
        assert!(!text(act, "persona").is_empty());
        assert!(array(act, "executing_verbs").is_empty());
        (
            text(act, "act").to_owned(),
            text(act, "jurisdiction").to_owned(),
            text(act, "basis").to_owned(),
            text(act, "persona").to_owned(),
            text(act, "legal_status").to_owned(),
            array(act, "stages").iter().map(|stage| stage.as_str().unwrap().to_owned()).collect::<Vec<_>>(),
        )
    }).collect();
    expected_reserved.sort();
    actual_reserved.sort();
    assert_eq!(actual_reserved, expected_reserved);
    assert_eq!(text(data, "reserved_act_count"), reserved.rows().len().to_string());
    assert_eq!(array(data, "reserved_acts").len(), reserved.rows().len());
    assert_eq!(text(data, "reserved_registry_digest"), reserved.digest().to_hex());
    for topic in array(data, "topics") { assert_eq!(text(object(topic), "verified_editions"), "0"); }
    let old_cursor = before.page().unwrap().list.as_ref().unwrap().next_cursor.clone().unwrap();
    fixture.delete_coverage_row();
    let mut seen = BTreeSet::new();
    let mut cursor: Option<String> = None;
    let mut missing = None;
    loop {
        let mut args = vec!["rules", "coverage", "--jur", "US-TX", "--limit", "3"];
        if let Some(cursor) = &cursor { args.extend(["--cursor", cursor]); }
        let page = fixture.call(&args, 4);
        for row in array(rules(&page), "rows") {
            let row = object(row);
            assert!(seen.insert(text(row, "id").to_owned()));
            if text(row, "aspect") == ASPECT { missing = Some(row.clone()); }
        }
        cursor = page.page().unwrap().list.as_ref().unwrap().next_cursor.clone();
        if cursor.is_none() { break; }
    }
    let missing = missing.unwrap();
    assert_eq!(missing.get("coverage_row_present"), Some(&JsonValue::Bool(false)));
    assert_eq!(text(object(missing.get("rule").unwrap()), "classification"), "Indeterminate");
    assert_eq!(text(object(missing.get("rule").unwrap()), "reason"), "RowMissing");
    let result = fixture.evaluate(&input, 4);
    assert_eq!(text(rules(&result), "reason"), "RowMissing");
    assert!(result.claims().is_empty());
    assert_eq!(rules(&result).get("result"), Some(&JsonValue::Null));
    refusal(&fixture.call(&["rules", "coverage", "--jur", "US-TX", "--cursor", &old_cursor], 2), 346);
    let unsupported = fixture.call(&["rules", "coverage", "--jur", "US-NY"], 4);
    assert!(array(rules(&unsupported), "gaps").contains(&JsonValue::Str("JurisdictionUnsupported".into())));
}

#[test]
fn stale_future_and_conflicting_editions_use_the_real_law_guards() {
    let fixture = Fixture::new();
    let stale = fixture.put(&input(&["1000000"], "60000", "PurchaserStandard").replace("2026-12-01", "2027-01-01"));
    refusal(&fixture.evaluate(&stale, 6), 114);
    let mut future = fixture.edition();
    let commencement = CivilDate::new(2027, 1, 1).unwrap();
    future.effective = CivilInterval::new(commencement, None).unwrap();
    future.verified_to = CivilDate::new(2027, 12, 31).unwrap();
    future.status = EditionStatus::AdoptedScheduled { effective: commencement };
    fixture.write_edition(&future);
    fixture.sync_coverage();
    refusal(&fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--date", "2026-12-01"], 3), 117);
    let other = Fixture::new();
    let mut conflict = other.edition();
    conflict.id = EditionId::mint("US-TX-PRENEED-CONFLICT-SYNTH").unwrap();
    fs::write(other.registry.join("editions/conflicting.toml"), encode_fmt_edition_1(&conflict).unwrap()).unwrap();
    refusal(&other.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneed"], 3), 116);
}

#[test]
fn missing_parameters_never_become_zero_or_known_numeric_claims() {
    let fixture = Fixture::new();
    let mut edition = fixture.edition();
    let mut parameters = ExactParameters::new();
    for parameter in edition.params.all_rows().filter(|p| p.name != "max_retention_rate") {
        parameters.insert(parameter.clone()).unwrap();
    }
    edition.params = parameters;
    fixture.write_edition(&edition);
    fixture.sync_coverage();
    let digest = fixture.put(&input(&["1000000"], "60000", "PurchaserStandard"));
    let envelope = fixture.evaluate(&digest, 4);
    assert_eq!(text(rules(&envelope), "status"), "Indeterminate");
    assert_eq!(text(rules(&envelope), "reason"), "EditionUnverified");
    assert_eq!(rules(&envelope).get("result"), Some(&JsonValue::Null));
    assert!(envelope.claims().is_empty());
    let trace = fs::read_to_string(fixture.root.join("rules.jsonl")).unwrap();
    let events: Vec<_> = trace.lines().map(|line| parse_json_bounded(line, 32_768).unwrap()).collect();
    let kernel_events: Vec<_> = events.iter().map(object).filter(|event| {
        event.get("step").and_then(JsonValue::as_str) == Some("evaluate_tx_preneed")
    }).collect();
    assert_eq!(kernel_events.len(), 1, "{trace}");
    let event = kernel_events[0];
    assert_eq!(text(event, "world_id"), "sim:W-rules");
    assert_eq!(text(event, "edition_id"), EDITION);
    assert_eq!(text(event, "digest"), text(rules(&envelope), "edition_digest"));
    assert_eq!(text(event, "verification"), "Synthetic");
    assert_eq!(text(event, "outcome"), "Indeterminate(EditionUnverified:missing:max_retention_rate)");
    assert_eq!(text(event, "fix"), format!(
        "Supply parameter 'max_retention_rate' in a cited edition or verify the edition ({VERIFIER_ROUTE_FIX_TEXT})"
    ));
    assert_eq!(event.get("refusal_code"), Some(&JsonValue::Null));
    assert_eq!(event.get("exit_code"), Some(&JsonValue::Null));
}

#[test]
fn immutable_inputs_refuse_missing_corrupt_float_incomplete_and_unbound_requests() {
    let fixture = Fixture::new();
    let valid = input(&["1000000"], "60000", "PurchaserStandard");
    let good = fixture.put(&valid);
    let malformed = [
        valid.replace("contract_price_minor = \"1000000\"", "contract_price_minor = 1000000.0"),
        valid.replace("earnings_minor = \"60000\"\n", ""),
        valid.replace("currency = \"USD\"", "currency = \"EUR\""),
        valid.replace("payments_minor = [\"1000000\"]", "payments_minor = []"),
        format!("{valid}family_name = \"DO-NOT-ECHO-PERSONAL-DETAIL\"\n"),
        valid.replace("contract_price_minor = \"1000000\"", "contract_price_minor = \"01\""),
        valid.replace(EDITION, "WRONG-EDITION"),
    ];
    for raw in malformed {
        let digest = fixture.put(&raw);
        let envelope = fixture.evaluate(&digest, 2);
        refusal(&envelope, 346);
        assert!(!envelope.to_canonical_json().contains("DO-NOT-ECHO-PERSONAL-DETAIL"));
    }
    refusal(&fixture.evaluate(&"0".repeat(64), 8), 235);
    refusal(&fixture.evaluate("/tmp/input.toml", 2), 346);
    let unbound = fixture.command(&["rules", "evaluate", "--edition", EDITION, "--inputs", &good])
        .env_remove("FDCARE_WORLD").output().unwrap();
    refusal(&checked(&unbound, 2), 345);
    refusal(&fixture.call(&["rules", "evaluate", "--edition", EDITION, "--inputs", &good, "--world", "real:production"], 7), 325);
    refusal(&fixture.call(&["rules", "evaluate", "--edition", EDITION, "--inputs", &good, "--world", "shadow:W-rules"], 8), 524);
    // Alter the fixture's actual CAS object after publication; the read must detect the digest.
    let bytes = partition_bytes(&fixture.root.join("ledger"));
    let (path, original) = bytes.iter().find(|(path, _)| path.file_name().unwrap() == format!("{good}.obj").as_str()).unwrap();
    let mut damaged = original.clone();
    damaged[0] ^= 1;
    fs::write(path, &damaged).unwrap();
    let before = partition_bytes(&fixture.root.join("ledger"));
    refusal(&fixture.evaluate(&good, 8), 235);
    assert_eq!(before, partition_bytes(&fixture.root.join("ledger")));
    assert!(!fs::read_to_string(fixture.root.join("rules.jsonl")).unwrap().contains("DO-NOT-ECHO-PERSONAL-DETAIL"));
}

#[test]
fn synthetic_shadow_query_is_indeterminate_inside_the_production_kernel_bridge() {
    let fixture = Fixture::new();
    let edition = fixture.edition();
    let kernels = KernelRegistry::from_toml(
        &fs::read_to_string(fixture.registry.join("kernels.toml")).unwrap(),
        &fs::read_to_string(fixture.registry.join("lifts.toml")).unwrap(), Milestone::M0,
    ).unwrap();
    let world = WorldSelector::parse("shadow:W-rules").unwrap();
    let mut sink = VecLawTraceSink::new();
    let query = kat_dc_08_query(CivilDate::new(2026, 12, 1).unwrap());
    let result = fdcare_runtime::regions::run_exact_read(
        kernels.lookup(fdcare_law::TX_PRENEED_KERNEL_ID).unwrap(), DcInstant::EPOCH, 100,
        |ctl| evaluate_tx_preneed(&edition, world.world(), &query, ctl, &mut sink),
    ).unwrap().unwrap();
    assert!(matches!(result, TxPreneedEvaluation::Indeterminate {
        verification_label: "Synthetic", reason: CoverageGap::WorldNotAdmitted { .. }, ..
    }));
    assert!(sink.events.iter().any(|event| event.outcome == "Indeterminate"));
}

#[test]
fn doctor_composes_real_kats_and_verifier_state_with_historical_source_checks() {
    let fixture = Fixture::new();
    let before = partition_bytes(&fixture.root.join("ledger"));
    let report = fixture.call(&["doctor", "--component", "law_pack"], 4);
    let doctor = object(report.data().get("doctor").unwrap());
    assert_eq!(text(doctor, "source_status"), "degraded");
    assert_eq!(text(doctor, "capture_origin"), "historical_tx_archive");
    assert!(!array(doctor, "sources").is_empty());
    let verification = object(doctor.get("verification").unwrap());
    assert_eq!(text(verification, "state"), "unverified_editions");
    let facts = object(verification.get("facts").unwrap());
    assert_eq!(text(facts, "verified_editions"), "0");
    assert_eq!(text(facts, "kats_passed"), "3");
    assert_eq!(text(facts, "coverage_missing_rows"), "0");
    assert_eq!(facts.get("coverage_complete"), Some(&JsonValue::Bool(true)));
    assert_eq!(array(facts, "kat_results").len(), 3);
    fixture.delete_coverage_row();
    let report = fixture.call(&["doctor", "--component", "law_pack"], 4);
    let verification = object(object(report.data().get("doctor").unwrap()).get("verification").unwrap());
    assert_eq!(text(verification, "state"), "coverage_incomplete");
    assert_eq!(text(object(verification.get("facts").unwrap()), "coverage_missing_rows"), "1");
    assert_eq!(before, partition_bytes(&fixture.root.join("ledger")));
}

#[test]
fn doctor_detects_restamped_wrong_known_answer_without_upgrading_source_health() {
    let fixture = Fixture::new();
    let mut edition = fixture.edition();
    edition.kats[0].expected_minor_units += 1;
    fixture.write_edition(&edition);
    fixture.sync_coverage();
    let report = fixture.call(&["doctor", "--component", "law_pack"], 4);
    let doctor = object(report.data().get("doctor").unwrap());
    let verification = object(doctor.get("verification").unwrap());
    assert_eq!(text(verification, "status"), "unhealthy");
    assert_eq!(text(verification, "state"), "kat_failed");
    assert_eq!(text(object(verification.get("facts").unwrap()), "kat_failed_editions"), "1");
    assert_eq!(text(doctor, "source_status"), "degraded");
}

#[test]
fn successor_coverage_cannot_authorize_arithmetic_on_an_older_edition() {
    let fixture = Fixture::new();
    let mut older = fixture.edition();
    older.effective = CivilInterval::new(
        CivilDate::new(2026, 1, 1).unwrap(), Some(CivilDate::new(2026, 12, 31).unwrap()),
    ).unwrap();
    fixture.write_edition(&older);
    // Write coverage for the later non-overlapping edition, while retaining both dated
    // editions in the law pack. The stored row's date guard must keep the older query unknown.
    let mut successor = older.clone();
    successor.id = EditionId::mint("US-TX-PRENEED-2027-SYNTH").unwrap();
    successor.effective = CivilInterval::new(CivilDate::new(2027, 1, 1).unwrap(), None).unwrap();
    successor.verified_to = CivilDate::new(2027, 12, 31).unwrap();
    let mut paths = vec![fixture.registry.join("editions")];
    let mut projected = vec![successor.clone()];
    while let Some(path) = paths.pop() {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { paths.push(path); } else {
                let edition = decode_fmt_edition_1(&fs::read_to_string(path).unwrap()).unwrap();
                if edition.id != older.id { projected.push(edition); }
            }
        }
    }
    fs::write(fixture.registry.join("editions/successor.toml"), encode_fmt_edition_1(&successor).unwrap()).unwrap();
    let reserved = ReservedLawRegistry::from_toml(
        &fs::read_to_string(fixture.registry.join("reserved_acts.toml")).unwrap(),
        &fs::read_to_string(fixture.registry.join("interlocks.toml")).unwrap(),
    ).unwrap();
    let coverage = CoverageMap::build_from_registries(
        &EditionSet::from_editions(projected).unwrap(), &reserved, &mut NullLawTraceSink,
    ).unwrap();
    fs::write(fixture.registry.join("coverage.toml"), coverage.to_canonical_toml()).unwrap();
    let input = fixture.put(&input(&["1000000"], "60000", "PurchaserStandard"));
    let shown = fixture.call(&["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--date", "2026-12-01"], 0);
    assert_eq!(text(rules(&shown), "edition"), EDITION);
    let evaluation = fixture.evaluate(&input, 4);
    assert_eq!(text(rules(&evaluation), "status"), "Indeterminate");
    assert_eq!(text(rules(&evaluation), "reason"), "EditionMissing");
    assert!(evaluation.claims().is_empty());
}


/// Generate review candidates from the real binary, never modify the published golden files.
/// This explicit exporter also prints each fixture envelope so native CI logs can preserve it.
#[test]
#[ignore = "opt-in native golden candidate exporter; does not bless expected envelopes"]
fn export_rule_envelope_candidates() {
    assert_eq!(std::env::var("FDCARE_RULES_EXPORT_GOLDENS").as_deref(), Ok("1"),
        "set FDCARE_RULES_EXPORT_GOLDENS=1 to export review candidates");
    let fixture = Fixture::new();
    let kat08 = fixture.put(&input(&["1000000"], "60000", "PurchaserStandard"));
    let kat09 = fixture.put(&input(&["100000", "50000", "50000"], "0", "PurchaserFirstYear"));
    let before = partition_bytes(&fixture.root.join("ledger"));
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output_dir = crate_dir.join("../../target/test-logs/rules-reads-goldens");
    fs::create_dir_all(&output_dir).unwrap();
    let cases = [
        ("rules_show.golden.json", vec!["rules", "show", "--jur", "US-TX", "--topic", "preneed-deposit"], 0),
        ("rules_coverage.golden.json", vec!["rules", "coverage", "--jur", "US-TX"], 4),
        ("rules_evaluate.golden.json", vec!["rules", "evaluate", "--edition", EDITION, "--inputs", &kat08], 0),
        ("rules_evaluate_09.golden.json", vec!["rules", "evaluate", "--edition", EDITION, "--inputs", &kat09], 0),
        ("rules_show_stale.golden.json", vec!["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--date", "2027-01-01"], 6),
    ];
    let mut report = String::new();
    for (name, args, exit) in cases {
        let output = fixture.command(&args).output().unwrap();
        let envelope = checked(&output, exit);
        assert_eq!(format!("{}\n", envelope.to_canonical_json()).as_bytes(), output.stdout);
        fs::write(output_dir.join(name), &output.stdout).unwrap();
        let expected_path = crate_dir.join("tests/goldens/envelopes").join(name);
        let comparison = match fs::read(&expected_path) {
            Ok(expected) if expected == output.stdout => "matches_published",
            Ok(expected) => {
                let at = expected.iter().zip(&output.stdout).position(|(a, b)| a != b)
                    .unwrap_or(expected.len().min(output.stdout.len()));
                let diff = format!(
                    "first differing byte: {at}\nexpected bytes: {}\nactual bytes: {}\nexpected BLAKE3: {}\nactual BLAKE3: {}\n--- published\n{}+++ candidate\n{}",
                    expected.len(), output.stdout.len(), Digest32::blake3(&expected),
                    Digest32::blake3(&output.stdout), String::from_utf8_lossy(&expected),
                    String::from_utf8_lossy(&output.stdout),
                );
                fs::write(output_dir.join(format!("{name}.diff.txt")), diff).unwrap();
                "differs_from_published"
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => "candidate_only",
            Err(error) => panic!("cannot read published golden {}: {error}", expected_path.display()),
        };
        report.push_str(&format!("{name}\t{comparison}\t{}\t{}\n",
            output.stdout.len(), Digest32::blake3(&output.stdout)));
        println!("RULES_GOLDEN_BEGIN {name}\n{}RULES_GOLDEN_END {name}",
            std::str::from_utf8(&output.stdout).unwrap());
    }
    fs::write(output_dir.join("comparison.tsv"), report).unwrap();
    assert_eq!(before, partition_bytes(&fixture.root.join("ledger")));
}


#[test]
fn exact_money_outside_the_envelope_integer_range_refuses_instead_of_rounding() {
    let fixture = Fixture::new();
    let raw = input(&["9007199254740993"], "0", "PurchaserStandard")
        .replace("contract_price_minor = \"1000000\"", "contract_price_minor = \"9007199254740993\"");
    let digest = fixture.put(&raw);
    let result = fixture.evaluate(&digest, 3);
    refusal(&result, 107);
    assert!(result.claims().is_empty());
}
