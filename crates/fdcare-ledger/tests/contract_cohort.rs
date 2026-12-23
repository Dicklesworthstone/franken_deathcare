//! Exercise existing authenticated history and every production register admission boundary.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CohortKey, ContractId, Digest32, EditionId, OperatorId, PriceListDigest, TenantId,
    TenantPartyKey, WorldKind,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::{
    CasManifest, MetadataContract, RetentionClass, compute_cas_digest, put_cas_chunked_with_size,
    read_cas_verified,
};
use fdcare_ledger::ledger::{
    AppendRequest, CellId, CommitDecision, CommitSequencer, CommittedHead, Frame, GENESIS_PREV,
    InMemoryFaultStore, LedgerRecord, LedgerRefusal, LedgerWriter, NoopTraceSink, OperationId,
    OperationJournalEntry, PlannedCellWrite, PlannedOpEnvelope, PlannedWriteMeta, RecordKind,
    RecordTime, SegmentHeader, SequencedOperationRequest, Store, VecTraceSink,
};
use fdcare_ledger::registers::{
    FiveRegisterReplayKernel, RegisterLedgerEngine, SingleCellRegisterKernel,
    metadata_for_register_payload,
};
use fdcare_ledger::replay::ReplayKernel;
use fdcare_world::registers::{ContractEvent, RegisterCellKind, RegisterPayload};

const SIM: WorldKind = WorldKind::Sim;
const CELL: CellId = CellId::Contract;
const VALID: &str = "2026Q1-65_74-F-TRUST";
const REJECT: &str = "Zzcohort Qqinvalid";

fn tenant() -> TenantId {
    TenantId::mint("cohort-sim").unwrap()
}

fn recorded() -> RecordTime {
    RecordTime::new(23, "sim_cohort_clock", 0).unwrap()
}

fn issue(key: &str) -> RegisterPayload {
    RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract: ContractId::mint(812),
        operator: OperatorId::mint(51),
        purchaser: TenantPartyKey::derive_from_salt_and_nonce(&[17; 32], &[1; 32]),
        beneficiary: TenantPartyKey::derive_from_salt_and_nonce(&[17; 32], &[2; 32]),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        price_list: PriceListDigest::from_digest(Digest32::blake3(b"sim prices")),
        contract_total: PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), 1200)).unwrap(),
        cohort: CohortKey::mint(key).unwrap(),
        act_ref: Digest32::blake3(b"sim contract execution"),
        at: DcInstant::from_micros(10),
    })
}

fn request(payload: &RegisterPayload) -> AppendRequest {
    AppendRequest {
        world: SIM,
        kind: RecordKind::ClaimCommit,
        body_bytes: payload.to_canonical_bytes(),
        deps: vec![],
        recorded: recorded(),
        metadata: metadata_for_register_payload(payload),
        expected_seq: Some(0),
    }
}

fn check_error(e: &LedgerRefusal, code: u16) {
    assert_eq!((e.code(), e.exit_code()), (code, 7));
    assert!(!format!("{e} {e:?}").contains(REJECT));
    if code == 175 {
        assert_eq!(e.name(), "CohortKeyPiiField");
    }
}

#[test]
fn writer_validates_the_body_and_its_protected_metadata_before_durability() {
    let mut store = InMemoryFaultStore::new(b"cohort-inline");
    let mut trace = VecTraceSink::new();
    let mut writer = LedgerWriter::open(&mut store, SIM, CELL, 1, &mut trace).unwrap();
    let valid = issue(VALID);
    let label = metadata_for_register_payload(&valid);
    assert_eq!(label.retention, Some(RetentionClass::ContractObligation));
    assert!(label.carries_pseudonymous_keys);
    assert_eq!(label, metadata_for_register_payload(&issue(REJECT)));
    for (key, metadata, code) in [
        (REJECT, label.clone(), 175),
        (REJECT, MetadataContract::non_personal(), 175),
        ("FULL_NAME=ZZ", label.clone(), 215),
        ("tier3_synthetic", label.clone(), 215),
        (VALID, MetadataContract::non_personal(), 216),
        (
            VALID,
            MetadataContract::protected(REJECT, RetentionClass::ContractObligation),
            216,
        ),
        (
            VALID,
            MetadataContract::protected("full_name=ZZ", RetentionClass::ContractObligation),
            215,
        ),
        (
            VALID,
            MetadataContract::protected(&label.purpose, RetentionClass::RegulatoryAudit),
            216,
        ),
    ] {
        let mut req = request(&issue(key));
        req.metadata = metadata;
        let digest = compute_cas_digest(&req.body_bytes);
        let err = writer.append(&mut store, req, &mut trace).unwrap_err();
        check_error(&err, code);
        assert!(!store.has_durable_cas_object(SIM, digest).unwrap());
        assert_eq!(store.read_committed_head(SIM, CELL).unwrap(), None);
        assert!(store.raw_segment_bytes(SIM, CELL, 1).is_empty());
    }
    assert!(trace.events.iter().all(|e| !e.to_jsonl().contains(REJECT)));
    let row = writer
        .append(&mut store, request(&valid), &mut trace)
        .unwrap();
    assert_eq!(row.record.seq, 0);
    writer.close(&mut store).unwrap();
    store.simulate_restart();
    let engine = RegisterLedgerEngine::new(SIM, tenant(), 1);
    let anchor = engine.snapshot_anchor(&mut store, &mut trace).unwrap();
    let (_, view) = engine
        .verify_bit_identical_replay(&mut store, &anchor, &mut trace)
        .unwrap();
    assert_eq!(
        view.state.contracts[&ContractId::mint(812)].cohort.as_str(),
        VALID
    );
}

fn persist(store: &mut InMemoryFaultStore, digest: Digest32, bytes: &[u8]) {
    store.put_cas_object(SIM, digest, bytes).unwrap();
    store.fsync_cas(SIM, digest).unwrap();
}

#[test]
fn stored_bodies_are_checked_even_with_empty_request_and_split_header() {
    let mut store = InMemoryFaultStore::new(b"cohort-stored");
    let mut trace = VecTraceSink::new();
    let bad = issue(REJECT).to_canonical_bytes();
    let err = put_cas_chunked_with_size(&mut store, SIM, CELL, &bad, 3).unwrap_err();
    check_error(&err, 175);
    assert!(store.op_log().is_empty());
    // Retain a synthetic pre-policy raw object and a real manifest with a split magic.
    let raw = compute_cas_digest(&bad);
    persist(&mut store, raw, &bad);
    let manifest = CasManifest::from_bytes_with_chunk_size(&bad, 3);
    for chunk in bad.chunks(3) {
        persist(&mut store, compute_cas_digest(chunk), chunk);
    }
    let root = manifest.object.root;
    persist(&mut store, root, &manifest.to_canonical_bytes().unwrap());
    let mut writer = LedgerWriter::open(&mut store, SIM, CELL, 1, &mut trace).unwrap();
    for digest in [raw, root] {
        let mut req = request(&issue(VALID));
        req.body_bytes.clear();
        let error = writer
            .append_with_prestored_body(&mut store, req, digest, &mut trace)
            .unwrap_err();
        check_error(&error, 175);
        assert_eq!(store.read_committed_head(SIM, CELL).unwrap(), None);
        assert_eq!(read_cas_verified(&store, SIM, CELL, digest).unwrap(), bad);
    }
    let mut req = request(&issue("age-70-79-v2026-preneed"));
    let ok = put_cas_chunked_with_size(&mut store, SIM, CELL, &req.body_bytes, 3).unwrap();
    req.body_bytes.clear();
    writer
        .append_with_prestored_body(&mut store, req, ok.manifest.object.root, &mut trace)
        .unwrap();
    writer.close(&mut store).unwrap();
    assert_eq!(
        store.read_committed_head(SIM, CELL).unwrap().unwrap().seq,
        0
    );
    assert!(!format!("{trace:?}").contains(REJECT));
}

fn planned(payload: &RegisterPayload) -> PlannedCellWrite {
    PlannedCellWrite {
        cell: CELL,
        kind: RecordKind::ClaimCommit,
        body_bytes: payload.to_canonical_bytes(),
        extra_deps: vec![],
        recorded: recorded(),
        metadata: metadata_for_register_payload(payload),
    }
}

#[test]
fn mixed_journal_admission_rejects_before_storing_the_first_body() {
    let mut store = InMemoryFaultStore::new(b"cohort-opj");
    let mut sequencer = CommitSequencer::new(SIM, tenant(), 1);
    let mut trace = VecTraceSink::new();
    let earlier = PlannedCellWrite {
        cell: CellId::Trust,
        kind: RecordKind::ClaimCommit,
        body_bytes: b"sim earlier write".to_vec(),
        extra_deps: vec![],
        recorded: recorded(),
        metadata: MetadataContract::non_personal(),
    };
    let op = OperationId::from_label("sim-mixed");
    for cell in [CELL, CellId::Case] {
        let mut invalid = planned(&issue(REJECT));
        invalid.cell = cell;
        let req = SequencedOperationRequest {
            op,
            reads: vec![],
            scopes: vec![],
            writes: vec![earlier.clone(), invalid.clone()],
            lease: None,
            recorded: recorded(),
        };
        let err = sequencer
            .submit(&mut store, req, |_, _| Ok(()), &mut trace)
            .unwrap_err();
        check_error(&err, 175);
        for w in [&earlier, &invalid] {
            assert!(
                !store
                    .has_durable_cas_object(SIM, compute_cas_digest(&w.body_bytes))
                    .unwrap()
            );
            assert!(store.read_committed_head(SIM, w.cell).unwrap().is_none());
        }
        assert!(
            store
                .read_committed_head(SIM, CellId::OperationJournal)
                .unwrap()
                .is_none()
        );
    }
    assert!(!format!("{trace:?}").contains(REJECT));
    let req = SequencedOperationRequest {
        op,
        reads: vec![],
        scopes: vec![],
        writes: vec![earlier, planned(&issue(VALID))],
        lease: None,
        recorded: recorded(),
    };
    let receipt = sequencer
        .submit(&mut store, req, |_, _| Ok(()), &mut trace)
        .unwrap();
    assert_eq!(receipt.journal_entry.seq, 0);
    assert_eq!(receipt.published_records.len(), 2);
}

// Build historical input with the real FMT-LEDGER-1 codecs and authenticated head.
// Going through today's writer would reject the obsolete row before it existed.
fn historical(store: &mut InMemoryFaultStore, cell: CellId, bytes: &[u8]) -> LedgerRecord {
    let body = compute_cas_digest(bytes);
    persist(store, body, bytes);
    let record = LedgerRecord {
        cell,
        epoch: 1,
        seq: 0,
        prev: GENESIS_PREV,
        body,
        kind: RecordKind::ClaimCommit,
        deps: vec![],
        recorded: recorded(),
    };
    let mut segment = SegmentHeader::new(cell, 1).to_canonical_bytes().to_vec();
    Frame::from_record_bytes(record.to_canonical_bytes().unwrap())
        .unwrap()
        .encode_canonical(&mut segment)
        .unwrap();
    store.append_segment_bytes(SIM, cell, 1, &segment).unwrap();
    store.fsync_segment(SIM, cell, 1).unwrap();
    let key = store.cell_mac_key(SIM, cell).unwrap();
    let head = CommittedHead::new_authenticated(&key, SIM, cell, 1, 0, record.digest().unwrap());
    store.write_committed_head(SIM, head).unwrap();
    store.fsync_head(SIM, cell).unwrap();
    store.fsync_dir(SIM, cell).unwrap();
    store.simulate_restart();
    record
}

#[test]
fn historical_record_is_attributable_without_rewriting_authenticated_source() {
    let mut store = InMemoryFaultStore::new(b"cohort-history");
    let bytes = issue(REJECT).to_canonical_bytes();
    let record = historical(&mut store, CELL, &bytes);
    let segment = store.raw_segment_bytes(SIM, CELL, 1);
    let engine = RegisterLedgerEngine::new(SIM, tenant(), 1);
    let mut trace = VecTraceSink::new();
    engine.verify_all_cells(&mut store, &mut trace).unwrap();
    let before = engine.snapshot_anchor(&mut store, &mut trace).unwrap();
    let mut single = SingleCellRegisterKernel::new(RegisterCellKind::Contract);
    let mut five = FiveRegisterReplayKernel::for_world(SIM);
    for err in [
        single.apply_record(&record, &bytes).unwrap_err(),
        five.apply_record(&record, &bytes).unwrap_err(),
    ] {
        check_error(&err, 175);
        assert!(err.to_string().contains("CELL-CONTRACT#0"));
    }
    assert_eq!(single.records_applied(), 0);
    assert_eq!(five.staged_count(), 0);
    for _ in 0..2 {
        let err = engine
            .replay_at_anchor(&mut store, &before, &mut trace)
            .unwrap_err();
        assert_eq!((err.code(), err.exit_code()), (175, 7));
        assert!(err.to_string().contains("CELL-CONTRACT#0"));
        assert!(!format!("{err:?} {trace:?}").contains(REJECT));
    }
    assert_eq!(store.raw_segment_bytes(SIM, CELL, 1), segment);
    assert_eq!(
        read_cas_verified(&store, SIM, CELL, record.body).unwrap(),
        bytes
    );
    assert_eq!(
        engine.snapshot_anchor(&mut store, &mut trace).unwrap(),
        before
    );
    engine.verify_all_cells(&mut store, &mut trace).unwrap();
}

#[test]
fn historical_journal_with_bad_second_payload_never_republishes_the_first() {
    let mut store = InMemoryFaultStore::new(b"cohort-recovery");
    let mut write_specs = Vec::new();
    for key in [VALID, REJECT] {
        let payload = issue(key);
        let bytes = payload.to_canonical_bytes();
        let digest = compute_cas_digest(&bytes);
        persist(&mut store, digest, &bytes);
        write_specs.push(PlannedWriteMeta {
            cell: CELL,
            kind: RecordKind::ClaimCommit,
            body_digest: digest,
            extra_deps: vec![],
            recorded: recorded(),
            metadata: metadata_for_register_payload(&payload),
        });
    }
    let plan = PlannedOpEnvelope {
        entry: OperationJournalEntry {
            op: OperationId::from_label("sim historical plan"),
            seq: 0,
            reads: vec![],
            scopes: vec![],
            writes: write_specs
                .iter()
                .map(|w| (w.cell, w.body_digest))
                .collect(),
            lease: None,
            decision: CommitDecision::Committed,
        },
        write_specs,
    };
    let opj = CellId::OperationJournal;
    let canonical = plan.to_canonical_bytes().unwrap();
    let record = historical(&mut store, opj, &canonical);
    let before = store.raw_segment_bytes(SIM, opj, 1);
    let mut engine = RegisterLedgerEngine::new(SIM, tenant(), 1);
    let mut trace = NoopTraceSink;
    for _ in 0..2 {
        let err = engine
            .recover_and_republish(&mut store, &mut trace)
            .unwrap_err();
        check_error(&err, 175);
        assert!(err.to_string().contains("CELL-OPJ#0"));
        assert_eq!(store.raw_segment_bytes(SIM, opj, 1), before);
        assert!(store.raw_segment_bytes(SIM, CELL, 1).is_empty());
        assert_eq!(
            read_cas_verified(&store, SIM, opj, record.body).unwrap(),
            canonical
        );
        assert_eq!(store.read_committed_head(SIM, CELL).unwrap(), None);
    }
}
