//! Synthetic held captures traverse the real MAC-chained ledger and source codecs.

use super::*;
use fdcare_core::rights::AccessState;
use fdcare_core::rights::vintage::{ADAPTER_ID, ManifestVersion, OBSERVATION_HEADER};
use fdcare_core::time::CivilDate;
use crate::ledger::{Anchor, InMemoryFaultStore, VecTraceSink};

struct Fixture {
    store: InMemoryFaultStore,
    tape: TapeRegistry,
    id: TapeEntryId,
    before_capture: Anchor,
    manifest: SourceManifest,
    manifest_bytes: Vec<u8>,
    content: Vec<u8>,
    terms: Vec<u8>,
}

fn fixture(
    version: ManifestVersion,
    rows: &str,
    backed: bool,
    alter: Option<fn(&mut TapeEntry)>,
) -> Fixture {
    let content = format!("{OBSERVATION_HEADER}\n{rows}").into_bytes();
    let terms = b"Synthetic fixture of held NCHS aggregate use terms".to_vec();
    let policy = source_policy("1.02", "wonder-provisional-residence").unwrap();
    let fetched = DcInstant::from_secs(1_800_000_000).unwrap();
    let content_digest = Digest32::blake3(&content);
    let terms_digest = Digest32::blake3(&terms);
    let manifest = SourceManifest {
        wire_version: version,
        content_len: (version == ManifestVersion::V2).then_some(content.len() as u64),
        source_id: "1.02".into(),
        resolver_lane: "wonder-provisional-residence".into(),
        adapter: ADAPTER_ID.into(),
        endpoint_url: "https://wonder.cdc.gov/controller/datarequest/D176".into(),
        fetched,
        release_available_lo: DcInstant::from_micros(fetched.as_micros() - 1_000_000),
        pull_date_utc: CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000)).unwrap(),
        data_vintage: "2026-11".into(),
        pop_vintage: Some("population-2025".into()),
        content_digest,
        terms_digest,
        content_sha256: Sha256::digest(&content),
        terms_sha256: Sha256::digest(&terms),
        rights: policy.rights(content_digest, terms_digest),
        lane: policy.licence_lane,
        edition: Some("synthetic-wonder-2026-02".into()),
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        max_age_seconds: policy.max_age_seconds,
    };
    let manifest_bytes = manifest.to_canonical_bytes().unwrap();
    let mut store = InMemoryFaultStore::default();
    let mut sink = VecTraceSink::new();
    let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink).unwrap();
    let recorded = RecordTime::new(fetched.as_micros(), "synthetic-source-clock", 0).unwrap();
    let mut documents = DocumentIndex::new();
    let content_seq = append_document(&mut store, &mut writer, &mut documents, &content,
        Vec::new(), &recorded, &mut sink).unwrap();
    let terms_seq = append_document(&mut store, &mut writer, &mut documents, &terms,
        Vec::new(), &recorded, &mut sink).unwrap();
    let manifest_seq = append_document(&mut store, &mut writer, &mut documents, &manifest_bytes,
        vec![(CellId::Tape, content_seq), (CellId::Tape, terms_seq)], &recorded, &mut sink).unwrap();
    let before_capture = LedgerReader::new(WorldKind::Sim)
        .snapshot_closed_anchor(&mut store, &[CellId::Tape], &mut sink).unwrap();
    let mut tape = TapeRegistry::new(WorldKind::Sim);
    let mut entry = tape_entry_for_manifest(&manifest).unwrap();
    if let Some(alter) = alter { alter(&mut entry); }
    let deps = if backed { vec![(CellId::Tape, manifest_seq)] } else { Vec::new() };
    let id = tape.append_entry_with_dependencies(&mut store, &mut writer, entry, deps,
        recorded, &mut sink).unwrap().entry_id;
    let tape = TapeRegistry::open(&mut store, WorldKind::Sim, &mut sink).unwrap();
    Fixture { store, tape, id, before_capture, manifest, manifest_bytes, content, terms }
}

const RELEASED: &str = "synthetic-q,2026-01,deaths.provisional.residence,US-TX,30,12000000,observed\n";

fn total(fixture: &Fixture) -> usize {
    fixture.manifest_bytes.len() + fixture.content.len() + fixture.terms.len()
}

#[test]
fn reopens_current_and_archived_manifests_without_changing_store() {
    for version in [ManifestVersion::V1, ManifestVersion::V2] {
        let fixture = fixture(version, RELEASED, true, None);
        let operations = fixture.store.op_log().to_vec();
        assert!(fixture.tape.has_source_documents(fixture.id));
        let first = read_source_capture(&fixture.store, &fixture.tape, fixture.id, total(&fixture)).unwrap();
        assert_eq!(first.manifest, fixture.manifest);
        assert_eq!(first.manifest_bytes, fixture.manifest_bytes);
        assert_eq!(first.content, fixture.content);
        assert_eq!(first.terms, fixture.terms);
        assert_eq!(first.entry.entry_id, fixture.id);
        assert_eq!(first.verified_bytes, total(&fixture));
        assert_eq!(first.observations[0].value, ObservationValue::Observed(12_000_000));
        assert_eq!(first.observations[0].measurand, "deaths.provisional.residence");
        let replay = read_source_capture(&fixture.store, &fixture.tape, fixture.id, total(&fixture)).unwrap();
        assert_eq!(first.observations, replay.observations);
        assert_eq!(first.manifest_bytes, replay.manifest_bytes);
        assert_eq!(fixture.store.op_log(), operations.as_slice());
    }
}

#[test]
fn byte_budget_applies_to_the_sum_of_all_original_documents() {
    let fixture = fixture(ManifestVersion::V2, RELEASED, true, None);
    for limit in [0, fixture.manifest_bytes.len() - 1,
        fixture.manifest_bytes.len() + fixture.content.len() - 1, total(&fixture) - 1] {
        let error = read_source_capture(&fixture.store, &fixture.tape, fixture.id, limit).unwrap_err();
        assert_eq!(error.code(), 235);
        assert!(!error.to_string().contains("synthetic-q"));
    }
    assert!(read_source_capture(&fixture.store, &fixture.tape, fixture.id, total(&fixture)).is_ok());
    assert!(matches!(fixture.store.read_cas_object_bounded(WorldKind::Sim,
        fixture.manifest.content_digest, fixture.content.len() - 1),
        Err(BoundedCasReadError::LimitExceeded)));
    assert!(fixture.store.read_cas_object_bounded(WorldKind::Shadow,
        fixture.manifest.content_digest, fixture.content.len()).unwrap().is_none());
}

#[test]
fn every_original_document_is_rehashed_even_with_an_existing_tape_view() {
    for selected in 0..3 {
        let mut fixture = fixture(ManifestVersion::V2, RELEASED, true, None);
        let digest = [fixture.manifest.digest().unwrap(), fixture.manifest.content_digest,
            fixture.manifest.terms_digest][selected];
        assert!(fixture.store.flip_cas_byte(WorldKind::Sim, digest, 0, 1));
        assert_eq!(read_source_capture(&fixture.store, &fixture.tape, fixture.id,
            total(&fixture)).unwrap_err().code(), 235);
    }
}

#[test]
fn source_documents_must_be_dependencies_of_the_selected_committed_capture() {
    let fixture = fixture(ManifestVersion::V2, RELEASED, false, None);
    assert!(!fixture.tape.has_source_documents(fixture.id));
    assert_eq!(read_source_capture(&fixture.store, &fixture.tape, fixture.id,
        total(&fixture)).unwrap_err().code(), 235);
    let absent = TapeEntryId::from_digest(Digest32::blake3(b"not-committed"));
    assert!(!fixture.tape.has_source_documents(absent));
    assert_eq!(read_source_capture(&fixture.store, &fixture.tape, absent,
        total(&fixture)).unwrap_err().code(), 235);
    let real = read_source_capture(&fixture.store, &TapeRegistry::new(WorldKind::Real), absent,
        total(&fixture)).unwrap_err();
    assert_eq!(real.code(), 325);
    assert_eq!(real.exit_code(), 7);
}

#[test]
fn all_tape_metadata_must_match_the_held_manifest() {
    let changes: [fn(&mut TapeEntry); 5] = [
        |entry| entry.population_vintage = Some(VintageRef::mint("other-population").unwrap()),
        |entry| entry.vintage = VintageRef::mint("1.02:other-release").unwrap(),
        |entry| entry.snapshot = SnapshotId::parse("other-snapshot").unwrap(),
        |entry| entry.endpoint_url = "https://wonder.cdc.gov/other".into(),
        |entry| entry.lane_state = LaneState::Stale { since: entry.captured },
    ];
    for change in changes {
        let fixture = fixture(ManifestVersion::V2, RELEASED, true, Some(change));
        assert_eq!(read_source_capture(&fixture.store, &fixture.tape, fixture.id,
            total(&fixture)).unwrap_err().code(), 234);
    }
}

#[test]
fn a_closed_historical_cut_cannot_read_a_later_capture() {
    let mut fixture = fixture(ManifestVersion::V2, RELEASED, true, None);
    let historical = TapeRegistry::open_at_anchor(&mut fixture.store, WorldKind::Sim,
        &fixture.before_capture, &mut VecTraceSink::new()).unwrap();
    assert!(!historical.has_source_documents(fixture.id));
    assert!(fixture.tape.has_source_documents(fixture.id));
    assert_eq!(read_source_capture(&fixture.store, &historical, fixture.id,
        total(&fixture)).unwrap_err().code(), 235);
    assert!(read_source_capture(&fixture.store, &fixture.tape, fixture.id, total(&fixture)).is_ok());
}

#[test]
fn shared_source_policy_preserves_suppression_and_rejects_small_released_counts() {
    let protected = fixture(ManifestVersion::V2,
        "synthetic-q,2026-01,deaths.provisional.residence,US-TX,30,,suppressed\n", true, None);
    let read = read_source_capture(&protected.store, &protected.tape, protected.id, total(&protected)).unwrap();
    assert_eq!(read.observations[0].value, ObservationValue::Suppressed);
    let illegal = fixture(ManifestVersion::V2,
        "synthetic-q,2026-01,deaths.provisional.residence,US-TX,30,7000000,observed\n", true, None);
    assert_eq!(read_source_capture(&illegal.store, &illegal.tape, illegal.id,
        total(&illegal)).unwrap_err().code(), 255);
}
