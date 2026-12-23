//! A commit belongs to one operation identity, including across lost replies.
//! These checks use the real WP-07 journal, CAS, cell writers and authenticated reads.
#![forbid(unsafe_code)]

use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_ledger::cas::{MetadataContract, RetentionClass, read_cas_verified};
use fdcare_ledger::ledger::{
    AppendRequest, BudgetLeaseId, CellId, CommitSequencer, HighWaterWitness, InMemoryFaultStore,
    InvariantScopeId, LedgerReader, LedgerRefusal, LedgerWriter, NoopTraceSink, OperationId,
    PlannedCellWrite, PlannedOpEnvelope, RecordKind, RecordTime, SequencedCommitReceipt,
    SequencedOperationRequest, Store, WitnessedState,
};

const SIM: WorldKind = WorldKind::Sim;
const JOURNAL: CellId = CellId::OperationJournal;
const READS: [CellId; 3] = [CellId::Trust, CellId::Reservation, CellId::Site];

fn sequencer() -> CommitSequencer {
    CommitSequencer::new(SIM, TenantId::mint("ledger-retry").unwrap(), 1)
}

fn request(store: &mut InMemoryFaultStore, id: &str) -> SequencedOperationRequest {
    let recorded = RecordTime::new(2000, "sim_retry", 0).unwrap();
    let write = |cell, body: &[u8]| PlannedCellWrite {
        cell,
        kind: RecordKind::ClaimCommit,
        body_bytes: body.to_vec(),
        recorded: recorded.clone(),
        metadata: MetadataContract::non_personal(),
        extra_deps: vec![],
    };
    SequencedOperationRequest {
        op: OperationId::from_label(id),
        reads: sequencer()
            .snapshot_read_vector(store, &READS, &mut NoopTraceSink)
            .unwrap(),
        scopes: vec![InvariantScopeId::new("sim:posting").unwrap()],
        writes: vec![
            write(CellId::Trust, b"gain:5000"),
            write(CellId::Reservation, b"allocated:2"),
            write(CellId::Trust, b"gain:5000"),
            write(CellId::Trust, b"gain:100"),
        ],
        lease: Some(BudgetLeaseId::derive("sim", 100, 1)),
        recorded,
    }
}

fn submit(
    store: &mut InMemoryFaultStore,
    req: SequencedOperationRequest,
) -> Result<SequencedCommitReceipt, LedgerRefusal> {
    sequencer().submit(store, req, |_, _| Ok(()), &mut NoopTraceSink)
}

#[test]
fn original_cut_and_current_cut_resolve_the_same_historical_receipt() {
    let mut store = InMemoryFaultStore::default();
    let initial = request(&mut store, "first");
    let first = submit(&mut store, initial.clone()).unwrap();
    let intermediate = request(&mut store, "first");
    let next = request(&mut store, "second");
    let second = submit(&mut store, next).unwrap();
    assert_ne!(second.opj_record.digest, first.opj_record.digest);
    assert_eq!(second.journal_entry.writes, first.journal_entry.writes);
    assert_eq!(second.journal_entry.seq, 1);
    assert_eq!(second.published_records[3].record.seq, 5);
    store.simulate_restart();
    store.clear_op_log();
    let current = request(&mut store, "first");
    for retry in [initial, current.clone()] {
        let repeated = sequencer()
            .submit(
                &mut store,
                retry,
                |_, _| panic!("a committed decision cannot consume budget again"),
                &mut NoopTraceSink,
            )
            .unwrap();
        assert_eq!(repeated, first);
    }
    let mut mixed = current;
    mixed.reads[1] = intermediate.reads[1];
    for stale in [intermediate, mixed] {
        assert_eq!(submit(&mut store, stale).unwrap_err().code(), 231);
    }
    let historical = LedgerReader::new(SIM)
        .read_at_anchor(
            &mut store,
            CellId::Trust,
            &first.closed_anchor,
            &mut NoopTraceSink,
        )
        .unwrap();
    assert_eq!(historical.len(), 3);
    for (record, i) in historical.iter().zip([0, 2, 3]) {
        assert_eq!(record, &first.published_records[i].record);
    }
    assert!(store.op_log().is_empty());
}

#[test]
fn fresh_read_versions_do_not_authorize_changed_terms_or_a_different_tenant() {
    let mut store = InMemoryFaultStore::default();
    let original = request(&mut store, "same");
    let receipt = submit(&mut store, original).unwrap();
    let current = request(&mut store, "same");
    store.clear_op_log();
    let changes: &[fn(&mut SequencedOperationRequest)] = &[
        |r| r.recorded = RecordTime::new(2001, "sim_retry", 0).unwrap(),
        |r| r.recorded = RecordTime::new(2000, "other", 0).unwrap(),
        |r| r.writes[1].recorded = RecordTime::new(2000, "sim_retry", 1).unwrap(),
        |r| r.writes[0].body_bytes = b"gain:5001".to_vec(),
        |r| r.writes[0].kind = RecordKind::Resolution,
        |r| r.writes[0].cell = CellId::Reservation,
        |r| r.writes.swap(1, 2),
        |r| r.writes.swap(0, 3),
        |r| r.writes.truncate(3),
        |r| r.writes[0].extra_deps.push((CellId::Reservation, 0)),
        |r| {
            r.writes[0].metadata =
                MetadataContract::protected("audit", RetentionClass::RegulatoryAudit)
        },
        |r| r.scopes.clear(),
        |r| r.lease = Some(BudgetLeaseId::derive("sim", 100, 2)),
        |r| r.reads[0].2 = Digest32::blake3(b"forged"),
        |r| r.reads[2].2 = Digest32::blake3(b"forged-empty"),
        |r| r.reads.truncate(2),
        |r| r.reads.swap(0, 1),
        |r| r.reads.push(r.reads[0]),
        |r| r.reads[2].0 = CellId::Effect,
    ];
    for (i, change) in changes.iter().enumerate() {
        let mut changed = current.clone();
        change(&mut changed);
        assert_eq!(
            submit(&mut store, changed).unwrap_err().code(),
            231,
            "change {i}"
        );
    }
    let mut forged = current.clone();
    forged.scopes = receipt.journal_entry.scopes.clone();
    assert_eq!(submit(&mut store, forged).unwrap_err().code(), 248);
    let mut wrong = CommitSequencer::new(SIM, TenantId::mint("different").unwrap(), 1);
    assert_eq!(
        wrong
            .submit(
                &mut store,
                current.clone(),
                |_, _| Ok(()),
                &mut NoopTraceSink
            )
            .unwrap_err()
            .code(),
        231
    );
    assert_eq!(
        wrong
            .recover_and_republish(&mut store, &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        231
    );
    assert_eq!(submit(&mut store, current).unwrap(), receipt);
    assert!(store.op_log().is_empty());
}

#[test]
fn refused_and_stale_attempts_do_not_consume_the_operation() {
    let mut store = InMemoryFaultStore::default();
    let req = request(&mut store, "rejected");
    let invariant =
        sequencer().submit(&mut store, req.clone(), |_, _| Err(191), &mut NoopTraceSink);
    assert_eq!(invariant.unwrap_err().code(), 231);
    let other = request(&mut store, "unrelated");
    submit(&mut store, other).unwrap();
    assert_eq!(submit(&mut store, req).unwrap_err().code(), 231);
    let fresh = request(&mut store, "rejected");
    let receipt = submit(&mut store, fresh.clone()).unwrap();
    assert_eq!(receipt.journal_entry.seq, 2);
    assert_eq!(submit(&mut store, fresh).unwrap(), receipt);
    let report = sequencer()
        .recover_and_republish(&mut store, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(
        (report.committed_entries, report.republished_writes),
        (2, 0)
    );
}

#[test]
fn every_publication_cut_recovers_one_ordered_multiset_and_one_decision() {
    let mut clean = InMemoryFaultStore::default();
    let req = request(&mut clean, "interrupted");
    let expected = submit(&mut clean, req.clone()).unwrap();
    for cut in 0..=req.writes.len() {
        let mut store = InMemoryFaultStore::default();
        let res = sequencer().submit_with_crash_after_publishes(
            &mut store,
            req.clone(),
            |_, _| Ok(()),
            Some(cut),
            &mut NoopTraceSink,
        );
        if cut < req.writes.len() {
            assert!(matches!(res, Err(LedgerRefusal::StoreIo { .. })));
            store.clear_op_log();
            assert_eq!(submit(&mut store, req.clone()).unwrap_err().code(), 231);
            let distinct = request(&mut store, "interloper");
            assert_eq!(submit(&mut store, distinct).unwrap_err().code(), 231);
            assert!(store.op_log().is_empty());
        } else {
            assert_eq!(res.unwrap(), expected);
        }
        store.simulate_restart();
        for count in [cut, req.writes.len()] {
            let report = sequencer()
                .recover_and_republish(&mut store, &mut NoopTraceSink)
                .unwrap();
            assert_eq!(report.committed_entries, 1);
            assert_eq!(report.already_published_writes, count);
            assert_eq!(report.republished_writes, req.writes.len() - count);
            assert_eq!(report.closed_anchor, expected.closed_anchor);
        }
        let retry = request(&mut store, "interrupted");
        assert_eq!(submit(&mut store, retry).unwrap(), expected);
        for cell in [JOURNAL, CellId::Trust, CellId::Reservation] {
            assert_eq!(
                store.raw_segment_bytes(SIM, cell, 1),
                clean.raw_segment_bytes(SIM, cell, 1)
            );
        }
    }
}

#[test]
fn ownership_and_publication_dependencies_must_fit_before_a_decision() {
    use fdcare_ledger::ledger::MAX_DEPS_PER_RECORD;
    let mut store = InMemoryFaultStore::default();
    let original = request(&mut store, "bounded");
    let mut scopes = original.clone();
    scopes
        .scopes
        .resize(MAX_DEPS_PER_RECORD, InvariantScopeId::new("scope").unwrap());
    let mut deps = original.clone();
    deps.writes[0]
        .extra_deps
        .resize(MAX_DEPS_PER_RECORD, (CellId::Site, 0));
    let mut invalid_time = original.clone();
    invalid_time.writes[1].recorded.evidence.source.clear();
    let mut purpose = original.clone();
    purpose.writes[0].metadata =
        MetadataContract::protected("p".repeat(257), RetentionClass::RegulatoryAudit);
    for invalid in [scopes, deps, invalid_time, purpose] {
        assert_eq!(submit(&mut store, invalid).unwrap_err().code(), 248);
        assert!(store.op_log().is_empty());
    }
    let receipt = submit(&mut store, original.clone()).unwrap();
    assert_eq!(receipt.journal_entry.seq, 0);
    assert_eq!(submit(&mut store, original).unwrap(), receipt);
}

#[test]
fn authenticated_duplicate_decisions_are_refused_without_repair() {
    let mut store = InMemoryFaultStore::default();
    let req = request(&mut store, "ambiguous");
    let first = submit(&mut store, req.clone()).unwrap();
    let bytes = read_cas_verified(&store, SIM, JOURNAL, first.opj_record.record.body).unwrap();
    let mut duplicate = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    duplicate.entry.seq = 1;
    let mut writer = LedgerWriter::open(&mut store, SIM, JOURNAL, 1, &mut NoopTraceSink).unwrap();
    writer
        .append(
            &mut store,
            AppendRequest {
                world: SIM,
                kind: RecordKind::ClaimCommit,
                body_bytes: duplicate.to_canonical_bytes().unwrap(),
                deps: vec![],
                recorded: req.recorded.clone(),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(1),
            },
            &mut NoopTraceSink,
        )
        .unwrap();
    writer.close(&mut store).unwrap();
    store.simulate_restart();
    let retained = store.raw_segment_bytes(SIM, JOURNAL, 1);
    store.clear_op_log();
    for error in [
        submit(&mut store, req).unwrap_err(),
        sequencer()
            .recover_and_republish(&mut store, &mut NoopTraceSink)
            .unwrap_err(),
    ] {
        assert!(matches!(
            error,
            LedgerRefusal::DigestMismatch { cell: JOURNAL, .. }
        ));
    }
    assert!(store.op_log().is_empty());
    assert_eq!(store.raw_segment_bytes(SIM, JOURNAL, 1), retained);
}

#[test]
fn witnessed_rollback_blocks_both_a_known_receipt_and_recovery() {
    let mut store = InMemoryFaultStore::default();
    let retained = request(&mut store, "retained");
    submit(&mut store, retained.clone()).unwrap();
    let backup = store.clone();
    let later = request(&mut store, "later");
    let head = submit(&mut store, later)
        .unwrap()
        .published_records
        .pop()
        .unwrap();
    store
        .put_high_water_witness(
            SIM,
            HighWaterWitness {
                cell: CellId::Trust,
                kind: WitnessedState::SpentAuthority,
                seq: head.record.seq,
                digest: head.digest,
                receipt: Digest32::blake3(b"later-trust-head"),
            },
        )
        .unwrap();
    store.restore_from_backup_keeping_witnesses(&backup);
    store.clear_op_log();
    assert_eq!(submit(&mut store, retained).unwrap_err().code(), 233);
    assert_eq!(
        sequencer()
            .recover_and_republish(&mut store, &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        233
    );
    assert!(store.op_log().is_empty());
}
