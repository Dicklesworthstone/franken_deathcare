//! Recovery preserves the multiplicity and order of authenticated planned writes.
//! Repeated observations and capacity records use the real register engine; planted
//! publication conflicts use the actual ledger writer without altering stored bytes.

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CustodyLegId, Digest32, OccurrenceId, OperatorId, RemainsUnitId, ResourceId, RoleId,
    SiteId, TagDigest, TenantDecedentKey, TenantId, WorldKind,
};
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::{MetadataContract, read_cas_verified};
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, CommitDecision, CommitSequencer, InMemoryFaultStore,
    InvariantScopeId, LedgerRefusal, LedgerWriter, NoopTraceSink, OperationId, PlannedCellWrite,
    PlannedOpEnvelope, RecordKind, RecordTime, SequencedOperationRequest, Store,
};
use fdcare_ledger::registers::{
    FIVE_REGISTER_CELLS, RegisterLedgerEngine, RegisterLedgerError, cell_id_for_register,
    metadata_for_register_payload,
};
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CaseEvent, CustodyEvent, CustodyLocation, LineageEventId,
    ProviderCaseId, RegisterCellKind, RegisterPayload, RemainsForm, WorldRegisterProjection,
};

fn tenant() -> TenantId {
    TenantId::mint("recovery-multiplicity-sim").unwrap()
}

fn engine() -> RegisterLedgerEngine {
    RegisterLedgerEngine::new(WorldKind::Sim, tenant(), 1)
}

fn time(hour: i64) -> DcInstant {
    DcInstant::from_micros(hour * 3_600_000_000)
}

fn recorded(hour: i64) -> RecordTime {
    RecordTime::new(time(hour).as_micros(), "sim_virtual_clock", 0).unwrap()
}

fn provider_case() -> ProviderCaseId {
    ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(1))
}

fn tag() -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(b"synthetic-unit-tag"))
}

fn location() -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(1),
        bay: ResourceId::mint(1),
        refrigerated: true,
    }
}

fn observation(reading: u64) -> RegisterPayload {
    RegisterPayload::Custody(CustodyEvent::RecordObservation {
        unit: RemainsUnitId::mint(1),
        observed_tag: tag(),
        observed_location: location(),
        reading_digest: Digest32::blake3(&reading.to_le_bytes()),
        at: time(2),
    })
}

fn capacity(bays: u32) -> RegisterPayload {
    RegisterPayload::Custody(CustodyEvent::RegisterCoolerCapacity {
        site: SiteId::mint(1),
        rated_bays: bays,
        at: time(2),
    })
}

fn status() -> RegisterPayload {
    RegisterPayload::Case(CaseEvent::UpdateStatus {
        provider_case: provider_case(),
        status: CaseEpisodeStatus::DispositionScheduled,
        recorded_at: time(2),
    })
}

fn setup_payloads() -> Vec<RegisterPayload> {
    let decedent = TenantDecedentKey::derive_from_salt_and_nonce(&[0x31; 32], &[0x44; 32]);
    vec![
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: provider_case(),
            site: SiteId::mint(1),
            decedent,
            channel: CaseChannel::AtNeed,
            authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
            opened_at: time(0),
        }),
        RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(1),
            unit: RemainsUnitId::mint(1),
            provider_case: provider_case(),
            decedent,
            form: RemainsForm::Body,
            tag: tag(),
            location: location(),
            holder: RoleId::mint("director").unwrap(),
            destination_digest: None,
            stage1_act_ref: Digest32::blake3(b"synthetic-intake-act"),
            at: time(0),
        }),
    ]
}

#[derive(Clone)]
struct Scenario {
    store: InMemoryFaultStore,
    engine: RegisterLedgerEngine,
}

impl Scenario {
    fn ready() -> Self {
        let mut scenario = Self {
            store: InMemoryFaultStore::new(b"recovery-multiplicity-integration"),
            engine: engine(),
        };
        scenario.commit("setup", &setup_payloads(), 1);
        scenario
    }

    fn commit(&mut self, op: &str, payloads: &[RegisterPayload], hour: i64) {
        self.engine
            .commit_batch(
                &mut self.store,
                OperationId::from_label(op),
                payloads,
                recorded(hour),
                &mut NoopTraceSink,
            )
            .expect("valid register batch");
    }

    fn anchor(&mut self) -> Anchor {
        self.engine
            .snapshot_anchor(&mut self.store, &mut NoopTraceSink)
            .unwrap()
    }

    fn replay(&mut self) -> WorldRegisterProjection {
        let anchor = self.anchor();
        self.engine
            .verify_bit_identical_replay(&mut self.store, &anchor, &mut NoopTraceSink)
            .expect("complete authenticated register history replays")
            .1
            .state
    }

    fn segments(&self) -> Vec<Vec<u8>> {
        std::iter::once(CellId::OperationJournal)
            .chain(FIVE_REGISTER_CELLS)
            .map(|cell| self.store.raw_segment_bytes(WorldKind::Sim, cell, 1))
            .collect()
    }

    fn commit_plan_only(&mut self, batch: &[RegisterPayload]) -> u64 {
        let error = self
            .engine
            .commit_batch_with_crash_after_publishes(
                &mut self.store,
                OperationId::from_label("planned-only"),
                batch,
                recorded(2),
                0,
                &mut NoopTraceSink,
            )
            .expect_err("journal commits before the injected crash");
        assert_eq!(error.code(), 235);
        self.store.simulate_restart();
        self.anchor().hwm(CellId::OperationJournal).unwrap().0
    }

    fn append_publication(
        &mut self,
        payload: &RegisterPayload,
        kind: RecordKind,
        stamp: RecordTime,
        deps: Vec<(CellId, u64)>,
    ) {
        self.append_record(
            cell_id_for_register(payload.cell_kind()),
            AppendRequest {
                world: WorldKind::Sim,
                kind,
                body_bytes: payload.to_canonical_bytes(),
                deps,
                recorded: stamp,
                metadata: metadata_for_register_payload(payload),
                expected_seq: None,
            },
        );
    }

    fn append_record(&mut self, cell: CellId, request: AppendRequest) -> Digest32 {
        let mut writer =
            LedgerWriter::open(&mut self.store, WorldKind::Sim, cell, 1, &mut NoopTraceSink)
                .unwrap();
        let committed = writer
            .append(&mut self.store, request, &mut NoopTraceSink)
            .expect("actual writer authenticates the retained record");
        writer.close(&mut self.store).unwrap();
        committed.digest
    }

    fn append_journal(&mut self, seq: u64, body_bytes: Vec<u8>) {
        self.append_record(
            CellId::OperationJournal,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::ClaimCommit,
                body_bytes,
                deps: vec![],
                recorded: recorded(2),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(seq),
            },
        );
    }

    fn assert_recovery_conflict_preserves_bytes(&mut self) {
        self.engine
            .verify_all_cells(&mut self.store, &mut NoopTraceSink)
            .expect("planted records retain valid hashes, CAS and MACs");
        let bytes = self.segments();
        let anchor = self.anchor();
        self.store.clear_op_log();
        let error = self
            .engine
            .recover_and_republish(&mut self.store, &mut NoopTraceSink)
            .expect_err("conflicting publication cannot be skipped or repaired by appending");
        assert_eq!(error.code(), 235);
        assert_eq!(error.exit_code(), 8);
        assert!(
            self.store.op_log().is_empty(),
            "all prefixes are checked before publishing"
        );
        assert_eq!(self.segments(), bytes);
        assert_eq!(self.anchor(), anchor);
    }
}

#[test]
fn repeated_register_writes_recover_at_every_publication_boundary() {
    let baseline = Scenario::ready();
    let batch = vec![
        observation(1),
        status(),
        capacity(2),
        observation(1),
        observation(2),
        status(),
        capacity(2),
        observation(1),
    ];
    let mut clean = baseline.clone();
    clean.commit("repeated-records", &batch, 2);
    let expected = clean.replay();
    assert_eq!(expected.units[&RemainsUnitId::mint(1)].observation_count, 4);
    assert_eq!(expected.cooler_capacity[&SiteId::mint(1)], 2);
    assert_eq!(expected.applied_for(RegisterCellKind::Case), 3);
    assert_eq!(expected.applied_for(RegisterCellKind::Custody), 7);

    for published in 0..=batch.len() {
        let mut scenario = baseline.clone();
        let result = scenario.engine.commit_batch_with_crash_after_publishes(
            &mut scenario.store,
            OperationId::from_label("repeated-records"),
            &batch,
            recorded(2),
            published,
            &mut NoopTraceSink,
        );
        if published == batch.len() {
            result.expect("boundary after final publication is a complete commit");
        } else {
            assert_eq!(result.expect_err("injected publication crash").code(), 235);
        }
        scenario.store.simulate_restart();
        scenario.engine = engine();
        let recovered = scenario
            .engine
            .recover_and_republish(&mut scenario.store, &mut NoopTraceSink)
            .expect("each planned occurrence is recovered");
        assert_eq!(recovered.committed_entries, 2);
        assert_eq!(recovered.republished_writes, batch.len() - published);
        assert_eq!(
            recovered.already_published_writes,
            setup_payloads().len() + published
        );
        assert_eq!(
            scenario.segments(),
            clean.segments(),
            "boundary={published}"
        );
        assert_eq!(scenario.anchor(), clean.anchor());
        assert_eq!(scenario.replay(), expected, "boundary={published}");

        scenario.store.clear_op_log();
        let again = scenario
            .engine
            .recover_and_republish(&mut scenario.store, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(again.republished_writes, 0);
        assert_eq!(
            again.already_published_writes,
            setup_payloads().len() + batch.len()
        );
        assert!(scenario.store.op_log().is_empty());
        assert_eq!(scenario.segments(), clean.segments());
    }
}

#[test]
fn conflicting_published_body_kind_time_or_dependencies_refuse_before_any_append() {
    for conflict in 0..5 {
        let mut scenario = Scenario::ready();
        // A second cell is still entirely unpublished; a conflict must be found
        // before recovery starts filling any other missing part of the operation.
        let seq = scenario.commit_plan_only(&[status(), observation(1), observation(1)]);
        let payload = if conflict == 0 {
            observation(9)
        } else {
            observation(1)
        };
        let kind = if conflict == 1 {
            RecordKind::Witness
        } else {
            RecordKind::ClaimCommit
        };
        let stamp = match conflict {
            2 => recorded(3),
            3 => RecordTime::new(time(2).as_micros(), "different_sim_clock", 1).unwrap(),
            _ => recorded(2),
        };
        let mut deps = vec![(CellId::OperationJournal, seq)];
        if conflict == 4 {
            deps.push((CellId::Case, 0));
        }
        scenario.append_publication(&payload, kind, stamp, deps);
        scenario.assert_recovery_conflict_preserves_bytes();
    }
}

#[test]
fn valid_bodies_published_in_the_wrong_per_cell_order_refuse() {
    let mut scenario = Scenario::ready();
    let seq = scenario.commit_plan_only(&[observation(1), observation(2)]);
    for reading in [2, 1] {
        scenario.append_publication(
            &observation(reading),
            RecordKind::ClaimCommit,
            recorded(2),
            vec![(CellId::OperationJournal, seq)],
        );
    }
    scenario.assert_recovery_conflict_preserves_bytes();
}

#[test]
fn an_extra_identical_publication_is_not_mistaken_for_exactly_once_recovery() {
    let mut scenario = Scenario::ready();
    let seq = scenario.commit_plan_only(&[observation(1)]);
    for _ in 0..2 {
        scenario.append_publication(
            &observation(1),
            RecordKind::ClaimCommit,
            recorded(2),
            vec![(CellId::OperationJournal, seq)],
        );
    }
    scenario.assert_recovery_conflict_preserves_bytes();
}

fn raw_request(
    sequencer: &CommitSequencer,
    store: &mut InMemoryFaultStore,
    op: &str,
    payloads: &[RegisterPayload],
    extra_deps: &[(CellId, u64)],
) -> SequencedOperationRequest {
    SequencedOperationRequest {
        op: OperationId::from_label(op),
        reads: sequencer
            .snapshot_read_vector(store, &FIVE_REGISTER_CELLS, &mut NoopTraceSink)
            .unwrap(),
        scopes: vec![InvariantScopeId::new("register:recovery").unwrap()],
        writes: payloads
            .iter()
            .map(|payload| PlannedCellWrite {
                cell: cell_id_for_register(payload.cell_kind()),
                kind: RecordKind::ClaimCommit,
                body_bytes: payload.to_canonical_bytes(),
                extra_deps: extra_deps.to_vec(),
                recorded: recorded(2),
                metadata: metadata_for_register_payload(payload),
            })
            .collect(),
        lease: None,
        recorded: recorded(2),
    }
}

#[test]
fn retained_plan_metadata_has_one_encoding_for_each_key_flag() {
    for (payload, expected) in [(capacity(2), 0), (observation(1), 1)] {
        let mut scenario = Scenario::ready();
        let receipt = scenario
            .engine
            .commit_batch(
                &mut scenario.store,
                OperationId::from_label("flag"),
                &[payload],
                recorded(2),
                &mut NoopTraceSink,
            )
            .unwrap();
        let mut bytes = read_cas_verified(
            &scenario.store,
            WorldKind::Sim,
            CellId::OperationJournal,
            receipt.opj_record.record.body,
        )
        .unwrap();
        let plan = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
        assert_eq!(plan.to_canonical_bytes().unwrap(), bytes);
        assert_eq!(plan.write_specs.len(), 1);
        assert_eq!(
            plan.write_specs[0].metadata.carries_pseudonymous_keys,
            expected == 1
        );
        let previous = plan.entry.to_v0_bytes_for_compat_test().unwrap();
        assert_eq!(
            fdcare_ledger::ledger::OperationJournalEntry::decode_canonical(&previous).unwrap(),
            plan.entry
        );

        // The final field of a single-write plan is the key flag. No other
        // byte may acquire the same meaning as an authenticated true value.
        assert_eq!(bytes.last(), Some(&expected));
        for flag in 2..=u8::MAX {
            *bytes.last_mut().unwrap() = flag;
            assert!(matches!(
                PlannedOpEnvelope::decode_canonical(&bytes),
                Err(LedgerRefusal::InvalidInput { .. })
            ));
        }
    }
}

#[test]
fn replay_and_recovery_reject_unreadable_or_inconsistent_journal_evidence() {
    let mut baseline = Scenario::ready();
    let initial = baseline.anchor();
    let before = baseline.replay();
    let mut valid = baseline.clone();
    valid.commit("scan", &[observation(1)], 2);
    let journal = CellId::OperationJournal;
    let op = valid
        .engine
        .commit_batch(
            &mut valid.store,
            OperationId::from_label("scan"),
            &[observation(1)],
            recorded(2),
            &mut NoopTraceSink,
        )
        .unwrap();
    let bytes = read_cas_verified(
        &valid.store,
        WorldKind::Sim,
        journal,
        op.opj_record.record.body,
    )
    .unwrap();
    let mut wrong_digest = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    let case_read = wrong_digest
        .entry
        .reads
        .iter_mut()
        .find(|r| r.0 == CellId::Case)
        .unwrap();
    assert_eq!(case_read.1, 0);
    case_read.2 = Digest32::blake3(b"other case version");
    let mut stale = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    let custody = stale
        .entry
        .reads
        .iter_mut()
        .find(|r| r.0 == CellId::Custody)
        .unwrap();
    *custody = (
        CellId::Custody,
        fdcare_ledger::ledger::SEQ_EMPTY_CELL,
        fdcare_ledger::ledger::GENESIS_PREV,
    );

    let mut denied = wrong_digest.clone();
    denied.entry.decision = CommitDecision::Refused(191);
    denied.write_specs.clear();

    // A genuine refusal has no publication specs but still identifies
    // the attempted writes. Neither request could enter the sequencer.
    let mut recursive = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    recursive.entry.decision = CommitDecision::Refused(191);
    recursive.write_specs.clear();
    recursive.entry.writes[0].0 = journal;
    let mut empty = recursive.clone();
    empty.entry.writes.clear();

    // Retain all of the evidence needed to republish this exact observation.
    // Check the flag both before and after the dependent publication.
    let plan = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    let mut pending = baseline.clone();
    let digest = plan.write_specs[0].body_digest;
    pending
        .store
        .put_cas_object(WorldKind::Sim, digest, &observation(1).to_canonical_bytes())
        .unwrap();
    pending.store.fsync_cas(WorldKind::Sim, digest).unwrap();
    let mut aliased = bytes.clone();
    assert_eq!(aliased.last(), Some(&1));
    *aliased.last_mut().unwrap() = 2;
    let mut blank_scope = plan.clone();
    blank_scope.entry.scopes[0].0 = " ".into();
    let mut bad_clock = plan;
    bad_clock.write_specs[0].recorded.evidence.source.clear();

    // Both head digests are genuine. The new observation, however, already
    // depends on a case update that the older case head cannot include.
    let mut advanced = baseline.clone();
    advanced.append_publication(&status(), RecordKind::ClaimCommit, recorded(2), vec![]);
    advanced.append_publication(
        &observation(2),
        RecordKind::ClaimCommit,
        recorded(2),
        vec![(CellId::Case, 1)],
    );
    let (pos, digest) = advanced.anchor().hwm(CellId::Custody).unwrap();
    let mut mixed = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
    *mixed
        .entry
        .reads
        .iter_mut()
        .find(|r| r.0 == CellId::Custody)
        .unwrap() = (CellId::Custody, pos, digest);
    for (body_bytes, published, source) in [
        (bytes[..6].to_vec(), true, &baseline),
        (wrong_digest.to_canonical_bytes().unwrap(), true, &baseline),
        (stale.to_canonical_bytes().unwrap(), true, &baseline),
        (denied.to_canonical_bytes().unwrap(), false, &baseline),
        (recursive.to_canonical_bytes().unwrap(), false, &baseline),
        (empty.to_canonical_bytes().unwrap(), false, &baseline),
        (aliased.clone(), false, &pending),
        (aliased, true, &baseline),
        (blank_scope.to_canonical_bytes().unwrap(), true, &baseline),
        (bad_clock.to_canonical_bytes().unwrap(), false, &pending),
        (mixed.to_canonical_bytes().unwrap(), true, &advanced),
    ] {
        let mut scenario = source.clone();
        scenario.append_journal(1, body_bytes);
        if published {
            scenario.append_publication(
                &observation(1),
                RecordKind::ClaimCommit,
                recorded(2),
                vec![(journal, 1)],
            );
        }
        let anchor = scenario.anchor();
        let segments = scenario.segments();
        scenario.store.simulate_restart();
        scenario.store.clear_op_log();
        let mut cold = engine();
        for error in [
            cold.replay_at_anchor(&mut scenario.store, &anchor, &mut NoopTraceSink)
                .unwrap_err(),
            cold.commit_batch(
                &mut scenario.store,
                OperationId::from_label("scan"),
                &[observation(1)],
                recorded(2),
                &mut NoopTraceSink,
            )
            .unwrap_err(),
        ] {
            assert_eq!((error.code(), error.exit_code()), (235, 8));
            assert!(
                matches!(&error, RegisterLedgerError::Ledger(LedgerRefusal::DigestMismatch {
                cell: CellId::OperationJournal, detail, quarantined: false,
            }) if detail.contains("CELL-OPJ#1")),
                "{error:?}"
            );
        }
        assert_eq!(
            cold.replay_at_anchor(&mut scenario.store, &initial, &mut NoopTraceSink)
                .unwrap()
                .1
                .state,
            before
        );
        assert!(scenario.store.op_log().is_empty());
        assert_eq!(scenario.segments(), segments);
        scenario.assert_recovery_conflict_preserves_bytes();
    }
    pending.append_journal(1, bytes);
    pending.store.simulate_restart();
    let recovery = engine()
        .recover_and_republish(&mut pending.store, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(recovery.republished_writes, 1);
    assert_eq!(pending.segments(), valid.segments());
    assert_eq!(pending.replay(), valid.replay());
    assert_eq!(
        valid.replay().units[&RemainsUnitId::mint(1)].observation_count,
        1
    );
    advanced.commit("scan", &[observation(1)], 2);
    assert_eq!(
        advanced.replay().units[&RemainsUnitId::mint(1)].observation_count,
        2
    );
}

#[test]
fn register_replay_checks_visible_external_evidence_without_expanding_a_receipt() {
    let mut baseline = Scenario::ready();
    let (_, old_case) = baseline.anchor().hwm(CellId::Case).unwrap();
    baseline.append_publication(&status(), RecordKind::ClaimCommit, recorded(2), vec![]);
    let site = baseline.append_record(
        CellId::Site,
        AppendRequest {
            world: WorldKind::Sim,
            kind: RecordKind::ClaimCommit,
            body_bytes: b"site:observed-case-schedule".to_vec(),
            deps: vec![(CellId::Case, 1)],
            recorded: recorded(2),
            metadata: MetadataContract::non_personal(),
            expected_seq: Some(0),
        },
    );
    let mut valid = baseline.clone();
    let mut sequencer = CommitSequencer::new(WorldKind::Sim, tenant(), 1);
    let mut request = raw_request(&sequencer, &mut valid.store, "scan", &[observation(1)], &[]);
    request.reads.push((CellId::Site, 0, site));
    let receipt = sequencer
        .submit(&mut valid.store, request, |_, _| Ok(()), &mut NoopTraceSink)
        .unwrap();
    assert_eq!(receipt.closed_anchor.hwm(CellId::Site), None);
    let complete = |scenario: &mut Scenario| {
        let mut cells = FIVE_REGISTER_CELLS.to_vec();
        cells.extend([CellId::OperationJournal, CellId::Site]);
        engine()
            .reader()
            .snapshot_closed_anchor(&mut scenario.store, &cells, &mut NoopTraceSink)
            .unwrap()
    };
    let expected = valid.replay();
    assert_eq!(expected.units[&RemainsUnitId::mint(1)].observation_count, 1);
    let full = complete(&mut valid);
    assert_eq!(
        engine()
            .verify_bit_identical_replay(&mut valid.store, &full, &mut NoopTraceSink)
            .unwrap()
            .1
            .state,
        expected
    );

    let bytes = read_cas_verified(
        &valid.store,
        WorldKind::Sim,
        CellId::OperationJournal,
        receipt.opj_record.record.body,
    )
    .unwrap();
    for wrong_digest in [false, true] {
        let mut scenario = baseline.clone();
        let mut plan = PlannedOpEnvelope::decode_canonical(&bytes).unwrap();
        if wrong_digest {
            plan.entry.reads.last_mut().unwrap().2 = Digest32::blake3(b"wrong site");
        } else {
            *plan
                .entry
                .reads
                .iter_mut()
                .find(|r| r.0 == CellId::Case)
                .unwrap() = (CellId::Case, 0, old_case);
        }
        scenario.append_journal(1, plan.to_canonical_bytes().unwrap());
        scenario.append_publication(
            &observation(1),
            RecordKind::ClaimCommit,
            recorded(2),
            vec![(CellId::OperationJournal, 1)],
        );
        let anchor = complete(&mut scenario);
        scenario.store.clear_op_log();
        let error = engine()
            .replay_at_anchor(&mut scenario.store, &anchor, &mut NoopTraceSink)
            .unwrap_err();
        assert!(
            matches!(error, RegisterLedgerError::Ledger(LedgerRefusal::DigestMismatch {
            cell: CellId::OperationJournal, detail, quarantined: false,
        }) if detail.contains("CELL-OPJ#1"))
        );
        assert!(scenario.store.op_log().is_empty());
        scenario.assert_recovery_conflict_preserves_bytes();
    }
}

#[test]
fn historical_same_leg_transfer_identifies_the_receipt_and_preserves_the_prefix() {
    let unit = RemainsUnitId::mint(1);
    let occurrence = OccurrenceId::mint(6);
    let receiver = RoleId::mint("receiver").unwrap();
    let give = RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(60),
        occurrence,
        unit,
        from_holder: RoleId::mint("director").unwrap(),
        to_holder: receiver.clone(),
        tag: tag(),
        from_location: location(),
        countersign_by: time(3),
        at: time(1),
    });
    for id in [60, 61] {
        let receive = RegisterPayload::Custody(CustodyEvent::RecordReceiveLeg {
            leg_id: CustodyLegId::mint(id),
            occurrence,
            unit,
            receiver_holder: receiver.clone(),
            tag: tag(),
            to_location: location(),
            at: time(2),
        });
        let mut scenario = Scenario::ready();
        let initial = scenario.anchor();
        let before = scenario.replay();
        // Retain a pre-guard history through the real sequencer and cell writers.
        let mut sequencer = CommitSequencer::new(WorldKind::Sim, tenant(), 1);
        let request = raw_request(
            &sequencer,
            &mut scenario.store,
            "handoff",
            &[give.clone(), receive],
            &[],
        );
        let receipt = sequencer
            .submit(
                &mut scenario.store,
                request,
                |_, _| Ok(()),
                &mut NoopTraceSink,
            )
            .unwrap();
        let received = &receipt.published_records[1].record;
        assert_eq!(received.seq, 2);
        let anchor = scenario.anchor();
        let segments = scenario.segments();
        scenario.store.simulate_restart();
        scenario.store.clear_op_log();
        let reader = engine();
        reader
            .verify_all_cells(&mut scenario.store, &mut NoopTraceSink)
            .unwrap();
        let replay =
            reader.verify_bit_identical_replay(&mut scenario.store, &anchor, &mut NoopTraceSink);
        if id == 60 {
            let error = replay.unwrap_err();
            assert_eq!((error.code(), error.exit_code()), (126, 3));
            assert!(
                error
                    .to_string()
                    .contains(&format!("CELL-CUST#2 body={}", received.body))
            );
        } else {
            let view = replay.unwrap().1.state;
            assert_eq!(view.custody_legs.len(), 2);
            assert!(view.custody_legs.contains_key(&CustodyLegId::mint(61)));
        }
        assert_eq!(
            reader
                .replay_at_anchor(&mut scenario.store, &initial, &mut NoopTraceSink)
                .unwrap()
                .1
                .state,
            before
        );
        assert!(scenario.store.op_log().is_empty());
        assert_eq!(scenario.segments(), segments);
        assert_eq!(scenario.anchor(), anchor);
    }
}

#[test]
fn extra_dependencies_on_prior_operations_do_not_claim_later_publications() {
    let mut baseline = Scenario::ready();
    let mut sequencer = CommitSequencer::new(WorldKind::Sim, tenant(), 1);
    for cell in FIVE_REGISTER_CELLS {
        sequencer = sequencer.with_cell_epoch(cell, 1);
    }
    let first = raw_request(
        &sequencer,
        &mut baseline.store,
        "first-operation",
        &[observation(1)],
        &[],
    );
    let first_receipt = sequencer
        .submit(
            &mut baseline.store,
            first,
            |_, _| Ok(()),
            &mut NoopTraceSink,
        )
        .unwrap();
    let prior_seq = first_receipt.opj_record.record.seq;
    let mut clean = baseline.clone();
    let request = raw_request(
        &sequencer,
        &mut clean.store,
        "dependent-operation",
        &[observation(1), observation(1)],
        &[(CellId::OperationJournal, prior_seq)],
    );
    sequencer
        .submit(
            &mut clean.store,
            request.clone(),
            |_, _| Ok(()),
            &mut NoopTraceSink,
        )
        .unwrap();
    let expected = clean.replay();
    assert_eq!(expected.units[&RemainsUnitId::mint(1)].observation_count, 3);

    for published in 0..=2 {
        let mut scenario = baseline.clone();
        let mut recovering = sequencer.clone();
        let result = recovering.submit_with_crash_after_publishes(
            &mut scenario.store,
            request.clone(),
            |_, _| Ok(()),
            Some(published),
            &mut NoopTraceSink,
        );
        if published == 2 {
            result.unwrap();
        } else {
            assert_eq!(result.unwrap_err().code(), 235);
        }
        scenario.store.simulate_restart();
        let recovery = recovering
            .recover_and_republish(&mut scenario.store, &mut NoopTraceSink)
            .expect("prior journal is a dependency, not the publication owner");
        assert_eq!(recovery.republished_writes, 2 - published);
        assert_eq!(
            recovery.already_published_writes,
            setup_payloads().len() + 1 + published
        );
        assert_eq!(scenario.segments(), clean.segments());
        assert_eq!(scenario.anchor(), clean.anchor());
        assert_eq!(scenario.replay(), expected);
        scenario.store.clear_op_log();
        let again = recovering
            .recover_and_republish(&mut scenario.store, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(again.republished_writes, 0);
        assert_eq!(again.already_published_writes, setup_payloads().len() + 3);
        assert!(scenario.store.op_log().is_empty());
    }
}
