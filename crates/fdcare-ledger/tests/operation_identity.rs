//! A commit belongs to one operation identity, including across lost replies.
//! These checks use the real WP-07 journal, CAS, cell writers and authenticated reads.
#![forbid(unsafe_code)]

use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_ledger::cas::{MetadataContract, RetentionClass, read_cas_verified};
use fdcare_ledger::ledger::{
    AppendRequest, BudgetLeaseId, CellId, CommitSequencer, GENESIS_PREV, HighWaterWitness,
    InMemoryFaultStore, InvariantScopeId, LedgerReader, LedgerRefusal, LedgerWriter, NoopTraceSink,
    OperationId, PlannedCellWrite, PlannedOpEnvelope, RecordKind, RecordTime, SEQ_EMPTY_CELL,
    SequencedCommitReceipt, SequencedOperationRequest, Store, WitnessedState,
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

fn rejected_first_credit(target: CellId) -> InMemoryFaultStore {
    let mut store = InMemoryFaultStore::default();
    let mut denied = request(&mut store, "first-credit");
    denied.writes.truncate(1);
    denied.writes[0].cell = target;
    let refusal = sequencer()
        .submit(&mut store, denied, |_, _| Err(191), &mut NoopTraceSink)
        .unwrap_err();
    assert_eq!(refusal.code(), 231);
    store
}

#[test]
fn a_refusal_cannot_own_the_first_trust_posting() {
    // Recovery sees the refusal's proposed cells. A new target has
    // to be checked at first use, before the corrected decision.
    for (target, recover) in [
        (CellId::Trust, true),
        (CellId::Trust, false),
        (CellId::Reservation, false),
    ] {
        let mut store = rejected_first_credit(target);
        let credit = request(&mut store, "first-credit").writes.remove(0);
        // A real writer can cite the decision because it exists. Its MAC,
        // body and time are all authentic, but no decision issued the gain.
        let mut writer =
            LedgerWriter::open(&mut store, SIM, CellId::Trust, 1, &mut NoopTraceSink).unwrap();
        writer
            .append(
                &mut store,
                AppendRequest {
                    world: SIM,
                    kind: credit.kind,
                    body_bytes: credit.body_bytes,
                    deps: vec![(JOURNAL, 0)],
                    recorded: credit.recorded,
                    metadata: credit.metadata,
                    expected_seq: Some(0),
                },
                &mut NoopTraceSink,
            )
            .unwrap();
        writer.close(&mut store).unwrap();
        let mut corrected = request(&mut store, "first-credit");
        corrected.writes.truncate(1);
        store.append_raw_tail(SIM, JOURNAL, 1, &[1, 2, 3]);
        let segments = |s: &InMemoryFaultStore| {
            [JOURNAL, CellId::Trust].map(|cell| s.raw_segment_bytes(SIM, cell, 1))
        };
        let before = segments(&store);
        store.simulate_restart();
        store.clear_op_log();
        let error = if recover {
            sequencer()
                .recover_and_republish(&mut store, &mut NoopTraceSink)
                .unwrap_err()
        } else {
            submit(&mut store, corrected).unwrap_err()
        };
        assert_eq!((error.code(), error.exit_code()), (235, 8));
        assert!(matches!(
            error,
            LedgerRefusal::DigestMismatch {
                cell: CellId::Trust,
                ..
            }
        ));
        assert!(store.op_log().is_empty());
        assert_eq!(segments(&store), before);
    }
}

#[test]
fn a_refused_target_stays_outside_recovery_until_a_real_commit() {
    let mut store = rejected_first_credit(CellId::Trust);
    post_evidence(&mut store, CellId::Trust, vec![], 0);
    store.append_raw_tail(SIM, CellId::Trust, 1, &[1, 2, 3]);
    let retained = store.raw_segment_bytes(SIM, CellId::Trust, 1);
    for _ in 0..2 {
        store.simulate_restart();
        let report = sequencer()
            .recover_and_republish(&mut store, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(report.committed_entries, 0);
        assert_eq!(report.already_published_writes, 0);
        assert_eq!(report.republished_writes, 0);
        assert_eq!(report.closed_anchor.hwm(CellId::Trust), None);
        assert_eq!(store.raw_segment_bytes(SIM, CellId::Trust, 1), retained);
    }
    let mut corrected = request(&mut store, "first-credit");
    corrected.writes.truncate(1);
    corrected.writes[0].extra_deps.push((JOURNAL, 0));
    let accepted = submit(&mut store, corrected.clone()).unwrap();
    assert_eq!(accepted.journal_entry.seq, 1);
    assert_eq!(accepted.published_records[0].record.seq, 1);
    store.simulate_restart();
    let report = sequencer()
        .recover_and_republish(&mut store, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(report.already_published_writes, 1);
    assert_eq!(report.republished_writes, 0);
    assert_eq!(submit(&mut store, corrected).unwrap(), accepted);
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
fn impossible_publications_leave_no_decision_or_partial_transfer() {
    let mut store = InMemoryFaultStore::default();
    let mut good = request(&mut store, "dependency-order");
    // The same batch may depend on the journal and earlier published occurrences.
    good.writes[1].extra_deps = vec![(CellId::Trust, 0), (JOURNAL, 0)];
    good.writes[2].extra_deps = vec![(CellId::Reservation, 0)];
    good.writes[3].extra_deps = vec![(CellId::Trust, 1)];
    for (index, cell, sequence) in [
        (0, CellId::Trust, 0),       // itself
        (0, CellId::Reservation, 0), // later occurrence
        (1, CellId::Trust, 1),       // not the first occurrence
        (2, JOURNAL, 1),             // future decision
        (3, CellId::Site, 0),        // absent cell after three otherwise legal writes
        (3, CellId::Trust, u64::MAX),
    ] {
        let mut bad = good.clone();
        bad.writes[index].extra_deps.push((cell, sequence));
        let err = submit(&mut store, bad).unwrap_err();
        assert_eq!(err.code(), 232, "{err:?}");
        assert!(
            matches!(err, LedgerRefusal::DanglingReference {cell: c, seq, ..}
            if c == cell && seq == sequence)
        );
        assert!(
            store.op_log().is_empty(),
            "wrote before {cell}#{sequence} check"
        );
        store.simulate_restart();
        assert_eq!(
            sequencer()
                .recover_and_republish(&mut store, &mut NoopTraceSink)
                .unwrap()
                .committed_entries,
            0
        );
    }
    let accepted = submit(&mut store, good.clone()).unwrap();
    assert_eq!(accepted.journal_entry.seq, 0);
    assert_eq!(accepted.published_records.len(), 4);
    store.simulate_restart();
    assert_eq!(submit(&mut store, good).unwrap(), accepted);
}

#[test]
fn stale_or_unwitnessed_target_epoch_refuses_before_the_journal() {
    let mut store = InMemoryFaultStore::default();
    let initial = request(&mut store, "first-epoch");
    submit(&mut store, initial).unwrap();
    let next = request(&mut store, "requires-epoch");
    store.clear_op_log();
    for epoch in [0, 2] {
        let pinned = sequencer().with_cell_epoch(CellId::Reservation, epoch);
        assert_eq!(
            pinned
                .snapshot_read_vector(&mut store, &READS, &mut NoopTraceSink)
                .unwrap_err()
                .code(),
            231
        );
        let err = sequencer()
            .with_cell_epoch(CellId::Reservation, epoch)
            .submit(&mut store, next.clone(), |_, _| Ok(()), &mut NoopTraceSink)
            .unwrap_err();
        assert!(matches!(
            err,
            LedgerRefusal::WriterConflict {
                cell: CellId::Reservation,
                ..
            }
        ));
        assert!(store.quarantine_info(SIM, CellId::Reservation).is_none());
        assert!(store.op_log().is_empty());
    }
    let accepted = submit(&mut store, next.clone()).unwrap();
    assert_eq!(accepted.journal_entry.seq, 1);
    assert_eq!(submit(&mut store, next).unwrap(), accepted);
}

fn post_evidence(
    store: &mut InMemoryFaultStore,
    cell: CellId,
    deps: Vec<(CellId, u64)>,
    seq: u64,
) -> fdcare_ledger::ledger::CommittedRecord {
    let mut writer = LedgerWriter::open(store, SIM, cell, 1, &mut NoopTraceSink).unwrap();
    let record = writer
        .append(
            store,
            AppendRequest {
                world: SIM,
                kind: RecordKind::ClaimCommit,
                body_bytes: format!("evidence:{cell}:{seq}").into_bytes(),
                deps,
                recorded: RecordTime::new(1000, "sim_retry", 0).unwrap(),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(seq),
            },
            &mut NoopTraceSink,
        )
        .unwrap();
    writer.close(store).unwrap();
    record
}

#[test]
fn a_receipt_closes_transitive_reads_at_their_required_sequences() {
    let mut store = InMemoryFaultStore::default();
    let source = post_evidence(&mut store, CellId::Market, vec![], 0);
    let site = post_evidence(&mut store, CellId::Site, vec![(CellId::Market, 0)], 0);
    post_evidence(&mut store, CellId::Site, vec![], 1);
    let mut req = request(&mut store, "external-prefix");
    req.writes[1].extra_deps.push((CellId::Site, 0));
    let receipt = submit(&mut store, req.clone()).unwrap();
    let anchor = &receipt.closed_anchor;
    assert_eq!(anchor.hwm(CellId::Site), Some((0, site.digest)));
    assert_eq!(anchor.hwm(CellId::Market), Some((0, source.digest)));
    for cell in [CellId::Reservation, CellId::Site, CellId::Market] {
        let view = LedgerReader::new(SIM)
            .read_at_anchor(&mut store, cell, anchor, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(view.len(), 1);
    }
    post_evidence(&mut store, CellId::Market, vec![], 1);
    store.simulate_restart();
    let recovered = sequencer()
        .recover_and_republish(&mut store, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(&recovered.closed_anchor, anchor);
    assert_eq!(submit(&mut store, req).unwrap(), receipt);
}

#[test]
fn a_transitive_cut_may_need_more_than_the_direct_reference() {
    let mut store = InMemoryFaultStore::default();
    post_evidence(&mut store, CellId::Market, vec![], 0);
    let cited = post_evidence(&mut store, CellId::Market, vec![], 1);
    post_evidence(&mut store, CellId::Market, vec![], 2);
    let site = post_evidence(&mut store, CellId::Site, vec![(CellId::Market, 1)], 0);
    let mut req = request(&mut store, "two-boundaries");
    req.writes[0].extra_deps = vec![(CellId::Market, 0), (CellId::Site, 0)];
    let original = submit(&mut store, req.clone()).unwrap();
    assert_eq!(
        original.closed_anchor.hwm(CellId::Market),
        Some((1, cited.digest))
    );
    assert_eq!(
        original.closed_anchor.hwm(CellId::Site),
        Some((0, site.digest))
    );
    store.simulate_restart();
    assert_eq!(submit(&mut store, req).unwrap(), original);
}

#[test]
fn damage_to_a_read_target_or_transitive_source_precedes_the_journal() {
    // A raw target need not appear in this request's reads, nor have been
    // published through any earlier decision. A valid head authenticates
    // its position, but a missing body still makes the cut unusable.
    for damaged in [CellId::Site, CellId::Reservation, CellId::Market] {
        let mut store = InMemoryFaultStore::default();
        let prior = post_evidence(&mut store, damaged, vec![], 0);
        if damaged == CellId::Market {
            post_evidence(&mut store, CellId::Site, vec![(damaged, 0)], 0);
        }
        let mut req = request(&mut store, "damaged-prefix");
        if damaged == CellId::Reservation {
            req.reads.retain(|r| r.0 != damaged);
        }
        if damaged == CellId::Market {
            req.reads.clear();
            req.writes[2].extra_deps.push((CellId::Site, 0));
        }
        let mut intact = store.clone();
        assert!(store.flip_cas_byte(SIM, prior.record.body, 0, 1));
        store.clear_op_log();
        let error = submit(&mut store, req.clone()).unwrap_err();
        assert!(matches!(error, LedgerRefusal::DigestMismatch {
            cell, quarantined: true, ..
        } if cell == damaged));
        assert_eq!(
            store.op_log(),
            &[fdcare_ledger::ledger::StoreOp::Quarantine]
        );
        for untouched in [
            JOURNAL,
            CellId::Trust,
            CellId::Reservation,
            CellId::Site,
            CellId::Market,
        ] {
            assert_eq!(
                store.read_committed_head(SIM, untouched).unwrap(),
                intact.read_committed_head(SIM, untouched).unwrap()
            );
            assert_eq!(
                store.raw_segment_bytes(SIM, untouched, 1),
                intact.raw_segment_bytes(SIM, untouched, 1)
            );
            assert_eq!(
                store.quarantine_info(SIM, untouched).is_some(),
                untouched == damaged
            );
        }
        let accepted = submit(&mut intact, req.clone()).unwrap();
        assert_eq!(accepted.journal_entry.seq, 0);
        assert_eq!(submit(&mut intact, req).unwrap(), accepted);
    }
}

#[test]
fn retry_and_recovery_recheck_the_original_read_only_basis() {
    for cut in [0, 1, 4] {
        let mut store = InMemoryFaultStore::default();
        let market = post_evidence(&mut store, CellId::Market, vec![], 0);
        let site = post_evidence(&mut store, CellId::Site, vec![(CellId::Market, 0)], 0);
        let req = request(&mut store, "read-only-basis");
        assert!(req.reads.contains(&(CellId::Site, 0, site.digest)));
        assert!(req.writes.iter().all(|w| w.extra_deps.is_empty()));
        let result = sequencer().submit_with_crash_after_publishes(
            &mut store,
            req.clone(),
            |_, _| Ok(()),
            Some(cut),
            &mut NoopTraceSink,
        );
        let complete = cut == req.writes.len();
        if !complete {
            assert!(matches!(result, Err(LedgerRefusal::StoreIo { .. })));
        }
        // The decision used Site#0. A later independent update does not
        // change that evidence or make either cell a publication target.
        post_evidence(&mut store, CellId::Site, vec![], 1);
        store.simulate_restart();
        let current = request(&mut store, "read-only-basis");
        assert_ne!(current.reads, req.reads);
        for source in [&site, &market] {
            for retry in [false, true] {
                if retry && !complete {
                    continue;
                }
                let mut damaged = store.clone();
                assert!(damaged.flip_cas_byte(SIM, source.record.body, 0, 1));
                damaged.clear_op_log();
                let error = if retry {
                    submit(&mut damaged, current.clone()).unwrap_err()
                } else {
                    sequencer()
                        .recover_and_republish(&mut damaged, &mut NoopTraceSink)
                        .unwrap_err()
                };
                assert!(matches!(error, LedgerRefusal::DigestMismatch {
                    cell, quarantined: true, ..
                } if cell == source.record.cell));
                assert_eq!(
                    damaged.op_log(),
                    &[fdcare_ledger::ledger::StoreOp::Quarantine]
                );
                for cell in [JOURNAL, CellId::Trust, CellId::Reservation] {
                    assert_eq!(
                        damaged.read_committed_head(SIM, cell).unwrap(),
                        store.read_committed_head(SIM, cell).unwrap()
                    );
                    assert_eq!(
                        damaged.raw_segment_bytes(SIM, cell, 1),
                        store.raw_segment_bytes(SIM, cell, 1)
                    );
                }
            }
        }
        let recovered = sequencer()
            .recover_and_republish(&mut store, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(recovered.republished_writes, req.writes.len() - cut);
        let receipt = submit(&mut store, req).unwrap();
        assert_eq!(receipt.closed_anchor.hwm(CellId::Site), None);
        assert_eq!(receipt.closed_anchor, recovered.closed_anchor);
        if complete {
            assert_eq!(receipt, result.unwrap());
            assert_eq!(submit(&mut store, current).unwrap(), receipt);
        }
    }
}

#[test]
fn recovery_checks_both_sides_of_the_publication_cut_before_extending_it() {
    for dep_index in [0, 2] {
        let mut store = InMemoryFaultStore::default();
        let source = post_evidence(&mut store, CellId::Market, vec![], 0);
        post_evidence(&mut store, CellId::Site, vec![(CellId::Market, 0)], 0);
        let mut req = request(&mut store, "interrupted-evidence");
        req.reads.clear();
        req.writes[dep_index].extra_deps.push((CellId::Site, 0));
        let result = sequencer().submit_with_crash_after_publishes(
            &mut store,
            req.clone(),
            |_, _| Ok(()),
            Some(1),
            &mut NoopTraceSink,
        );
        assert!(matches!(result, Err(LedgerRefusal::StoreIo { .. })));
        store.simulate_restart();
        let mut intact = store.clone();
        assert!(store.flip_cas_byte(SIM, source.record.body, 0, 1));
        store.clear_op_log();
        let err = sequencer()
            .recover_and_republish(&mut store, &mut NoopTraceSink)
            .unwrap_err();
        assert!(matches!(
            err,
            LedgerRefusal::DigestMismatch {
                cell: CellId::Market,
                quarantined: true,
                ..
            }
        ));
        assert_eq!(
            store.op_log(),
            &[fdcare_ledger::ledger::StoreOp::Quarantine]
        );
        for cell in [JOURNAL, CellId::Trust, CellId::Reservation] {
            assert_eq!(
                store.read_committed_head(SIM, cell).unwrap(),
                intact.read_committed_head(SIM, cell).unwrap()
            );
            assert_eq!(
                store.raw_segment_bytes(SIM, cell, 1),
                intact.raw_segment_bytes(SIM, cell, 1)
            );
        }
        let recovered = sequencer()
            .recover_and_republish(&mut intact, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(recovered.republished_writes, 3);
        assert_eq!(recovered.already_published_writes, 1);
        let retry = submit(&mut intact, req).unwrap();
        assert_eq!(retry.closed_anchor, recovered.closed_anchor);
        assert_eq!(
            retry.closed_anchor.hwm(CellId::Market),
            Some((0, source.digest))
        );
    }
}

#[test]
fn forecast_guards_run_on_the_ordered_plan_before_any_journal_effect() {
    use fdcare_ledger::ledger::{Anchor, RegistrationPayload, ResolutionPayload};
    let mut store = InMemoryFaultStore::default();
    let mut batch = request(&mut store, "planned-forecast");
    let reg = RegistrationPayload {
        forecast_id: "F-plan".into(),
        question_id: "Q-plan".into(),
        author_principal: "model:sim".into(),
        registered_at_us: 1500,
        availability_cutoff_lo_us: 5000,
        prediction_digest: Digest32::blake3(b"estimate"),
        amends_forecast_id: None,
    };
    let forecast = &mut batch.writes[1];
    forecast.cell = CellId::Forecast;
    forecast.kind = RecordKind::Registration;
    forecast.body_bytes = reg.to_canonical_bytes().unwrap();
    let mut duplicate = batch.clone();
    duplicate.writes.push(batch.writes[1].clone());
    assert_eq!(submit(&mut store, duplicate).unwrap_err().code(), 230);
    let mut supersede = batch.clone();
    let change = supersede.writes.last_mut().unwrap();
    change.cell = CellId::Forecast;
    change.kind = RecordKind::Supersede;
    change.extra_deps.push((CellId::Forecast, 0));
    assert_eq!(submit(&mut store, supersede).unwrap_err().code(), 230);

    let resolution = |question: &str, cutoff, anchor| PlannedCellWrite {
        cell: CellId::Forecast,
        kind: RecordKind::Resolution,
        body_bytes: ResolutionPayload {
            question_id: question.into(),
            forecast_id: None,
            availability_cutoff_lo_us: cutoff,
            outcome_digest: Digest32::blake3(b"outcome"),
            resolution_anchor: anchor,
        }
        .to_canonical_bytes()
        .unwrap(),
        extra_deps: vec![],
        recorded: RecordTime::new(6000, "sim_retry", 0).unwrap(),
        metadata: MetadataContract::non_personal(),
    };
    for (question, cutoff, code) in [
        ("Q-other", 5000, 220),
        ("Q-plan", 2000, 221),
        ("Q-plan", 5000, 233),
    ] {
        let mut bad = batch.clone();
        bad.writes
            .push(resolution(question, cutoff, Anchor(Vec::new())));
        assert_eq!(submit(&mut store, bad).unwrap_err().code(), code);
    }
    assert!(store.op_log().is_empty());
    let receipt = submit(&mut store, batch.clone()).unwrap();
    assert_eq!(receipt.journal_entry.seq, 0);
    let mut settle = request(&mut store, "resolve-forecast");
    settle.writes = vec![batch.writes[1].clone()];
    store.clear_op_log();
    assert_eq!(submit(&mut store, settle.clone()).unwrap_err().code(), 230);
    assert!(store.op_log().is_empty());
    settle.writes = vec![resolution("Q-plan", 5000, receipt.closed_anchor)];
    let settled = submit(&mut store, settle.clone()).unwrap();
    assert_eq!(settled.journal_entry.seq, 1);
    store.simulate_restart();
    assert_eq!(submit(&mut store, settle).unwrap(), settled);
}

fn append_retained_decision(
    store: &mut InMemoryFaultStore,
    plan: &PlannedOpEnvelope,
    recorded: RecordTime,
) {
    let mut writer = LedgerWriter::open(store, SIM, JOURNAL, 1, &mut NoopTraceSink).unwrap();
    writer
        .append(
            store,
            AppendRequest {
                world: SIM,
                kind: RecordKind::ClaimCommit,
                body_bytes: plan.to_canonical_bytes().unwrap(),
                deps: vec![],
                recorded,
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(plan.entry.seq),
            },
            &mut NoopTraceSink,
        )
        .unwrap();
    writer.close(store).unwrap();
}

#[test]
fn a_signed_decision_cannot_substitute_a_read_version_or_a_fictitious_empty_cut() {
    let mut store = InMemoryFaultStore::default();
    let site = post_evidence(&mut store, CellId::Site, vec![], 0);
    let req = request(&mut store, "known");
    let first = submit(&mut store, req.clone()).unwrap();
    let body = read_cas_verified(&store, SIM, JOURNAL, first.opj_record.record.body).unwrap();
    let mut plan = PlannedOpEnvelope::decode_canonical(&body).unwrap();
    plan.entry.seq = 1;
    plan.entry.op = OperationId::from_label("pending");
    plan.entry.reads = request(&mut store, "pending").reads;
    let valid = (CellId::Site, 0, site.digest);
    assert!(plan.entry.reads.contains(&valid));
    post_evidence(&mut store, CellId::Site, vec![], 1);
    for bad in [
        (CellId::Site, 1, site.digest),
        (
            CellId::Site,
            fdcare_ledger::ledger::SEQ_EMPTY_CELL,
            site.digest,
        ),
        (JOURNAL, 1, first.opj_record.digest),
        plan.entry.reads[0],
    ] {
        let mut retained = store.clone();
        let mut invalid = plan.clone();
        *invalid
            .entry
            .reads
            .iter_mut()
            .find(|r| **r == valid)
            .unwrap() = bad;
        append_retained_decision(&mut retained, &invalid, req.recorded.clone());
        for _ in 0..2 {
            retained.simulate_restart();
            retained.clear_op_log();
            let err = sequencer()
                .recover_and_republish(&mut retained, &mut NoopTraceSink)
                .unwrap_err();
            assert!(matches!(
                err,
                LedgerRefusal::DigestMismatch {
                    cell: JOURNAL,
                    quarantined: false,
                    ..
                }
            ));
            assert!(retained.op_log().is_empty());
        }
    }
    append_retained_decision(&mut store, &plan, req.recorded);
    let recovered = sequencer()
        .recover_and_republish(&mut store, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(recovered.committed_entries, 2);
    assert_eq!(recovered.republished_writes, plan.write_specs.len());
}

#[test]
fn authentic_reads_must_describe_one_dependency_closed_cut() {
    let mut store = InMemoryFaultStore::default();
    let initial = request(&mut store, "first");
    let first = submit(&mut store, initial.clone()).unwrap();
    let old = post_evidence(&mut store, CellId::Market, vec![], 0);
    let required = post_evidence(&mut store, CellId::Market, vec![], 1);
    post_evidence(&mut store, CellId::Claim, vec![(CellId::Market, 1)], 0);
    post_evidence(&mut store, CellId::Site, vec![(CellId::Claim, 0)], 0);
    // Neither the head itself nor the new decision names the intermediate claim.
    post_evidence(&mut store, CellId::Site, vec![], 1);
    let mut req = request(&mut store, "pending");
    req.reads.push((CellId::Market, 1, required.digest));
    let mut reference = store.clone();
    let valid = submit(&mut reference, req.clone()).unwrap();
    let bytes = read_cas_verified(&reference, SIM, JOURNAL, valid.opj_record.record.body).unwrap();
    let plan = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    // Advancing the independent market must neither rescue the wrong cut nor
    // invalidate the earlier, correct one.
    post_evidence(&mut store, CellId::Market, vec![], 2);
    for (pos, digest) in [(0, old.digest), (SEQ_EMPTY_CELL, GENESIS_PREV)] {
        for refused in [false, true] {
            let mut retained = store.clone();
            let mut invalid = plan.clone();
            *invalid.entry.reads.last_mut().unwrap() = (CellId::Market, pos, digest);
            invalid.entry.reads.reverse();
            if refused {
                invalid.entry.decision = fdcare_ledger::ledger::CommitDecision::Refused(191);
                invalid.write_specs.clear();
            }
            append_retained_decision(&mut retained, &invalid, req.recorded.clone());
            assert_inconsistent_history(&mut retained, &initial, 1);
        }
    }
    append_retained_decision(&mut store, &plan, req.recorded.clone());
    for count in [req.writes.len(), 0] {
        store.simulate_restart();
        let recovered = sequencer()
            .recover_and_republish(&mut store, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(recovered.republished_writes, count);
        assert_eq!(submit(&mut store, req.clone()).unwrap(), valid);
        assert_eq!(submit(&mut store, initial.clone()).unwrap(), first);
    }
}

#[test]
fn implied_versions_survive_a_refusal_or_a_publication_without_an_explicit_read() {
    for refusal in [true, false] {
        let mut store = InMemoryFaultStore::default();
        let old = post_evidence(&mut store, CellId::Market, vec![], 0);
        let current = post_evidence(&mut store, CellId::Market, vec![], 1);
        post_evidence(&mut store, CellId::Claim, vec![(CellId::Market, 1)], 0);
        post_evidence(&mut store, CellId::Site, vec![(CellId::Claim, 0)], 0);
        let mut prior = request(&mut store, "first");
        if refusal {
            let error = sequencer()
                .submit(&mut store, prior, |_, _| Err(191), &mut NoopTraceSink)
                .unwrap_err();
            assert_eq!(error.code(), 231);
        } else {
            prior.reads.clear();
            prior.writes[0].extra_deps.push((CellId::Site, 0));
            submit(&mut store, prior).unwrap();
        }

        // The only link between the two decisions is Market#1, reached
        // indirectly from Site#0 via Claim#0. Neither was a Market write.
        let mut next = request(&mut store, "next");
        next.reads = vec![(CellId::Market, 1, current.digest)];
        let mut valid = store.clone();
        let receipt = submit(&mut valid, next.clone()).unwrap();
        let bytes =
            read_cas_verified(&valid, SIM, JOURNAL, receipt.opj_record.record.body).unwrap();
        let mut plan = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
        plan.entry.reads[0] = (CellId::Market, 0, old.digest);
        append_retained_decision(&mut store, &plan, next.recorded.clone());
        assert_inconsistent_history(&mut store, &next, 1);

        valid.simulate_restart();
        let recovered = sequencer()
            .recover_and_republish(&mut valid, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(recovered.republished_writes, 0);
        assert_eq!(submit(&mut valid, next).unwrap(), receipt);
    }
}

#[test]
fn a_read_cannot_depend_indirectly_on_the_decision_that_observed_it() {
    let mut store = InMemoryFaultStore::default();
    let req = request(&mut store, "first");
    let mut valid = store.clone();
    let first = submit(&mut valid, req.clone()).unwrap();
    let bytes = read_cas_verified(&valid, SIM, JOURNAL, first.opj_record.record.body).unwrap();
    let mut plan = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    post_evidence(&mut valid, CellId::Claim, vec![(JOURNAL, 0)], 0);
    let site = post_evidence(&mut valid, CellId::Site, vec![(CellId::Claim, 0)], 0);
    plan.entry.reads[2] = (CellId::Site, 0, site.digest);
    append_retained_decision(&mut store, &plan, req.recorded.clone());
    post_evidence(&mut store, CellId::Claim, vec![(JOURNAL, 0)], 0);
    let retained = post_evidence(&mut store, CellId::Site, vec![(CellId::Claim, 0)], 0);
    assert_eq!(retained.digest, site.digest);
    assert_inconsistent_history(&mut store, &req, 0);

    // The very same evidence can be used once the decision really is prior.
    let next = request(&mut valid, "next");
    let receipt = submit(&mut valid, next.clone()).unwrap();
    assert_eq!(receipt.journal_entry.seq, 1);
    valid.simulate_restart();
    assert_eq!(submit(&mut valid, next).unwrap(), receipt);
    assert_eq!(submit(&mut valid, req).unwrap(), first);
}

#[test]
fn a_real_older_version_cannot_undo_an_earlier_decision_or_publication() {
    let mut store = InMemoryFaultStore::default();
    let old_site = post_evidence(&mut store, CellId::Site, vec![], 0);
    post_evidence(&mut store, CellId::Site, vec![], 1);
    let mut original = request(&mut store, "first");
    original.reads.push((JOURNAL, SEQ_EMPTY_CELL, GENESIS_PREV));
    let first = submit(&mut store, original.clone()).unwrap();
    let refused = request(&mut store, "denied");
    let error = sequencer()
        .submit(&mut store, refused, |_, _| Err(191), &mut NoopTraceSink)
        .unwrap_err();
    assert_eq!(error.code(), 231);
    let mut current = request(&mut store, "next");
    let journal = sequencer()
        .snapshot_read_vector(&mut store, &[JOURNAL], &mut NoopTraceSink)
        .unwrap();
    assert_eq!(journal[0].1, 1);
    current.reads.extend(journal);

    let body = read_cas_verified(&store, SIM, JOURNAL, first.opj_record.record.body).unwrap();
    let mut plan = PlannedOpEnvelope::decode_canonical(&body).unwrap();
    plan.entry.seq = 2;
    plan.entry.op = current.op;
    plan.entry.reads.clone_from(&current.reads);
    for stale in [
        (CellId::Trust, 0, first.published_records[0].digest),
        (CellId::Trust, SEQ_EMPTY_CELL, GENESIS_PREV),
        (CellId::Site, 0, old_site.digest),
        (CellId::Site, SEQ_EMPTY_CELL, GENESIS_PREV),
        (JOURNAL, 0, first.opj_record.digest),
        (JOURNAL, SEQ_EMPTY_CELL, GENESIS_PREV),
    ] {
        let mut retained = store.clone();
        let mut invalid = plan.clone();
        *invalid
            .entry
            .reads
            .iter_mut()
            .find(|r| r.0 == stale.0)
            .unwrap() = stale;
        append_retained_decision(&mut retained, &invalid, original.recorded.clone());
        assert_inconsistent_history(&mut retained, &original, 2);
    }

    // A direct publication can legitimately advance a read-only cell.
    post_evidence(&mut store, CellId::Site, vec![], 2);
    current.reads = sequencer()
        .snapshot_read_vector(
            &mut store,
            &[READS[0], READS[1], READS[2], JOURNAL],
            &mut NoopTraceSink,
        )
        .unwrap();
    let next = submit(&mut store, current.clone()).unwrap();
    assert_eq!(next.journal_entry.seq, 2);
    store.simulate_restart();
    assert_eq!(submit(&mut store, original).unwrap(), first);
    assert_eq!(submit(&mut store, current).unwrap(), next);
}

fn assert_inconsistent_history(
    store: &mut InMemoryFaultStore,
    original: &SequencedOperationRequest,
    decision: u64,
) {
    // Even an otherwise disposable tail is evidence when the committed
    // decisions disagree. Opening a writer must not clean it up first.
    append_crash_tails(store);
    let segments = |s: &InMemoryFaultStore| {
        READS
            .into_iter()
            .chain([JOURNAL])
            .map(|cell| s.raw_segment_bytes(SIM, cell, 1))
            .collect::<Vec<_>>()
    };
    let before = segments(store);
    for retry in [true, false] {
        store.simulate_restart();
        store.clear_op_log();
        let err = if retry {
            submit(store, original.clone()).unwrap_err()
        } else {
            sequencer()
                .recover_and_republish(store, &mut NoopTraceSink)
                .unwrap_err()
        };
        assert_eq!((err.code(), err.exit_code()), (235, 8));
        assert!(
            matches!(
                &err,
                LedgerRefusal::DigestMismatch { cell: JOURNAL, detail, quarantined: false }
                    if detail.contains(&format!("CELL-OPJ#{decision}"))
            ),
            "{err:?}"
        );
        assert!(store.op_log().is_empty());
        assert_eq!(segments(store), before);
    }
}

fn append_crash_tails(store: &mut InMemoryFaultStore) {
    for cell in [JOURNAL, CellId::Trust, CellId::Reservation] {
        store.append_raw_tail(SIM, cell, 1, &[0, 0, 0, 17, 9]);
    }
}

#[test]
fn validated_recovery_cleans_only_the_uncommitted_tails_and_preserves_receipts() {
    let mut store = InMemoryFaultStore::default();
    let original = request(&mut store, "torn-tail");
    let first = submit(&mut store, original.clone()).unwrap();
    let intact = store.clone();
    append_crash_tails(&mut store);
    store.simulate_restart();
    let report = sequencer()
        .recover_and_republish(&mut store, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(report.republished_writes, 0);
    assert_eq!(report.already_published_writes, original.writes.len());
    assert_eq!(report.closed_anchor, first.closed_anchor);
    for cell in [JOURNAL, CellId::Trust, CellId::Reservation] {
        assert_eq!(
            store.raw_segment_bytes(SIM, cell, 1),
            intact.raw_segment_bytes(SIM, cell, 1)
        );
    }
    store.clear_op_log();
    assert_eq!(submit(&mut store, original).unwrap(), first);
    assert!(store.op_log().is_empty());
}

#[test]
fn an_invariant_refusal_cannot_journal_an_unreadable_basis() {
    let mut intact = InMemoryFaultStore::default();
    let market = post_evidence(&mut intact, CellId::Market, vec![], 0);
    let site = post_evidence(&mut intact, CellId::Site, vec![(CellId::Market, 0)], 0);
    let req = request(&mut intact, "refused-with-evidence");
    let refuse = |store: &mut InMemoryFaultStore| {
        sequencer()
            .submit(store, req.clone(), |_, _| Err(191), &mut NoopTraceSink)
            .unwrap_err()
    };
    for source in [&site, &market] {
        // The direct read and its transitive source still have valid heads.
        // Only opening the retained body can distinguish this case.
        let mut damaged = intact.clone();
        assert!(damaged.flip_cas_byte(SIM, source.record.body, 0, 1));
        damaged.clear_op_log();
        let error = refuse(&mut damaged);
        assert_eq!((error.code(), error.exit_code()), (235, 8));
        assert!(matches!(error, LedgerRefusal::DigestMismatch {
            cell, quarantined: true, ..
        } if cell == source.record.cell));
        assert_eq!(
            damaged.op_log(),
            &[fdcare_ledger::ledger::StoreOp::Quarantine]
        );
        assert!(damaged.read_committed_head(SIM, JOURNAL).unwrap().is_none());
        assert_eq!(
            damaged.raw_segment_bytes(SIM, JOURNAL, 1),
            intact.raw_segment_bytes(SIM, JOURNAL, 1)
        );
    }

    assert_eq!(refuse(&mut intact).code(), 231);
    assert_eq!(
        intact
            .read_committed_head(SIM, JOURNAL)
            .unwrap()
            .unwrap()
            .seq,
        0
    );
    intact.simulate_restart();
    let corrected = submit(&mut intact, req.clone()).unwrap();
    assert_eq!(corrected.journal_entry.seq, 1);
    assert_eq!(submit(&mut intact, req).unwrap(), corrected);
}

#[test]
fn refused_reads_establish_a_lower_bound_without_spending_the_operation() {
    let mut store = InMemoryFaultStore::default();
    post_evidence(&mut store, CellId::Site, vec![], 0);
    let earlier = request(&mut store, "correctable");
    post_evidence(&mut store, CellId::Site, vec![], 1);
    let current = request(&mut store, "correctable");
    let err = sequencer()
        .submit(
            &mut store,
            current.clone(),
            |_, _| Err(191),
            &mut NoopTraceSink,
        )
        .unwrap_err();
    assert_eq!(err.code(), 231);
    store.simulate_restart();
    let report = sequencer()
        .recover_and_republish(&mut store, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(
        (report.committed_entries, report.republished_writes),
        (0, 0)
    );
    assert_eq!(submit(&mut store, earlier.clone()).unwrap_err().code(), 231);

    // Both versions authenticate. Only the refusal establishes that the
    // read-only cell already stood at #1 before the subsequent decision.
    let mut inconsistent = store.clone();
    let corrected = submit(&mut store, current.clone()).unwrap();
    assert_eq!(corrected.journal_entry.seq, 1);
    let body = read_cas_verified(&store, SIM, JOURNAL, corrected.opj_record.record.body).unwrap();
    let mut plan = PlannedOpEnvelope::decode_canonical(&body).unwrap();
    plan.entry.reads = earlier.reads;
    append_retained_decision(&mut inconsistent, &plan, current.recorded.clone());
    assert_inconsistent_history(&mut inconsistent, &current, 1);

    store.simulate_restart();
    let report = sequencer()
        .recover_and_republish(&mut store, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(
        (report.committed_entries, report.republished_writes),
        (1, 0)
    );
    assert_eq!(submit(&mut store, current).unwrap(), corrected);
}

#[test]
fn a_decision_cannot_observe_its_own_first_publication() {
    let mut store = InMemoryFaultStore::default();
    let req = request(&mut store, "first");
    let mut reference = store.clone();
    let valid = submit(&mut reference, req.clone()).unwrap();
    let bytes = read_cas_verified(&reference, SIM, JOURNAL, valid.opj_record.record.body).unwrap();
    let mut plan = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    let first = &valid.published_records[0];
    plan.entry.reads[0] = (CellId::Trust, first.record.seq, first.digest);
    append_retained_decision(&mut store, &plan, req.recorded.clone());
    let mut writer =
        LedgerWriter::open(&mut store, SIM, CellId::Trust, 1, &mut NoopTraceSink).unwrap();
    let published = writer
        .append(
            &mut store,
            AppendRequest {
                world: SIM,
                kind: first.record.kind,
                body_bytes: req.writes[0].body_bytes.clone(),
                deps: first.record.deps.clone(),
                recorded: first.record.recorded.clone(),
                metadata: req.writes[0].metadata.clone(),
                expected_seq: Some(0),
            },
            &mut NoopTraceSink,
        )
        .unwrap();
    writer.close(&mut store).unwrap();
    assert_eq!(published.digest, first.digest);
    assert_inconsistent_history(&mut store, &req, 0);
}

#[test]
fn recovery_refuses_a_broken_suffix_before_publishing_its_valid_first_write() {
    let mut store = InMemoryFaultStore::default();
    let req = request(&mut store, "earlier");
    let first = submit(&mut store, req.clone()).unwrap();
    let bytes = read_cas_verified(&store, SIM, JOURNAL, first.opj_record.record.body).unwrap();
    let mut later = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    later.entry.seq = 1;
    later.entry.op = OperationId::from_label("incomplete");
    later.entry.reads = request(&mut store, "incomplete").reads;
    later
        .write_specs
        .last_mut()
        .unwrap()
        .extra_deps
        .push((CellId::Site, 0));
    // A real authenticated prior-format decision whose last write cannot be published.
    append_retained_decision(&mut store, &later, req.recorded);
    append_crash_tails(&mut store);
    let cut = |s: &mut InMemoryFaultStore| {
        LedgerReader::new(SIM)
            .snapshot_anchor(
                s,
                &[JOURNAL, CellId::Trust, CellId::Reservation],
                &mut NoopTraceSink,
            )
            .unwrap()
    };
    let retained = cut(&mut store);
    for _ in 0..2 {
        store.simulate_restart();
        store.clear_op_log();
        let err = sequencer()
            .recover_and_republish(&mut store, &mut NoopTraceSink)
            .unwrap_err();
        assert!(matches!(
            err,
            LedgerRefusal::DanglingReference {
                cell: CellId::Site,
                seq: 0,
                ..
            }
        ));
        assert_eq!(cut(&mut store), retained);
        assert!(store.op_log().is_empty());
    }
}

#[test]
fn authenticated_duplicate_decisions_are_refused_without_repair() {
    let mut store = InMemoryFaultStore::default();
    let req = request(&mut store, "ambiguous");
    let first = submit(&mut store, req.clone()).unwrap();
    let bytes = read_cas_verified(&store, SIM, JOURNAL, first.opj_record.record.body).unwrap();
    let mut duplicate = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    duplicate.entry.seq = 1;
    append_retained_decision(&mut store, &duplicate, req.recorded.clone());
    append_crash_tails(&mut store);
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
