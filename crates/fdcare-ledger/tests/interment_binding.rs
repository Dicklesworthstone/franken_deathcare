//! Interment binds the exact custody unit and space occupancy in one authenticated
//! operation. Synthetic histories use the real CAS, ledger, sequencer, replay and
//! crash recovery paths; they do not construct or perform reserved human acts.

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, Digest32, OperatorId, RemainsUnitId, ResourceId, RightId, RoleId, SectionId, SiteId,
    SpaceId, TagDigest, TenantDecedentKey, TenantId, TenantPartyKey, WorldKind,
};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, CommitSequencer, InMemoryFaultStore, InvariantScopeId,
    LedgerRecord, LedgerWriter, NoopTraceSink, OperationId, PlannedCellWrite, RecordKind,
    RecordTime, SequencedOperationRequest,
};
use fdcare_ledger::registers::{
    FIVE_REGISTER_CELLS, RegisterLedgerEngine, cell_id_for_register, metadata_for_register_payload,
};
use fdcare_world::registers::{
    CaseChannel, CaseEvent, CustodyEvent, CustodyLocation, CustodyState, LineageEventId,
    ProviderCaseId, RegisterPayload, RemainsForm, SpaceEvent, WorldRegisterProjection,
};

fn tenant() -> TenantId {
    TenantId::mint("interment-binding-sim").expect("valid synthetic tenant")
}

fn engine() -> RegisterLedgerEngine {
    RegisterLedgerEngine::new(WorldKind::Sim, tenant(), 1)
}

fn time(hour: i64) -> DcInstant {
    DcInstant::from_micros(hour * 3_600_000_000)
}

fn recorded(hour: i64) -> RecordTime {
    RecordTime::new(time(hour).as_micros(), "sim_virtual_clock", 0).expect("valid Sim time")
}

fn space(id: u32) -> SpaceId {
    SpaceId::new(SiteId::mint(1), SectionId::mint(1), id)
}

fn provider_case(id: u64) -> ProviderCaseId {
    ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(id))
}

fn tag(id: u64) -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(&id.to_le_bytes()))
}

fn act_ref() -> Digest32 {
    Digest32::blake3(b"synthetic-interment-act")
}

fn setup_payloads() -> Vec<RegisterPayload> {
    let mut payloads = Vec::new();
    for id in 1_u64..=2 {
        let decedent = TenantDecedentKey::derive_from_salt_and_nonce(
            &[0x31; 32],
            Digest32::blake3(&id.to_le_bytes()).as_bytes(),
        );
        payloads.push(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: provider_case(id),
            site: SiteId::mint(1),
            decedent,
            channel: CaseChannel::AtNeed,
            authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
            opened_at: time(0),
        }));
        payloads.push(RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(id),
            unit: RemainsUnitId::mint(id),
            provider_case: provider_case(id),
            decedent,
            form: RemainsForm::Body,
            tag: tag(id),
            location: CustodyLocation {
                site: SiteId::mint(1),
                bay: ResourceId::mint(id),
                refrigerated: true,
            },
            holder: RoleId::mint("director").unwrap(),
            destination_digest: None,
            stage1_act_ref: act_ref(),
            at: time(0),
        }));
        payloads.push(RegisterPayload::Custody(
            CustodyEvent::RecordStage2Identity {
                unit: RemainsUnitId::mint(id),
                tag: tag(id),
                act_ref: act_ref(),
                at: time(1),
            },
        ));
    }
    for id in 1_u32..=2 {
        payloads.push(RegisterPayload::Space(SpaceEvent::DevelopSpace {
            space: space(id),
            capacity: 2,
            project_id: u64::from(id),
            at: time(0),
        }));
        payloads.push(RegisterPayload::Space(SpaceEvent::DesignateSaleable {
            space: space(id),
            act_ref: act_ref(),
            at: time(0),
        }));
        payloads.push(RegisterPayload::Space(SpaceEvent::IssueRight {
            right: RightId::mint(u64::from(id)),
            space: space(id),
            holder: TenantPartyKey::derive_from_salt_and_nonce(&[0x41; 32], &[0x52; 32]),
            contract: None,
            slots: 2,
            act_ref: act_ref(),
            at: time(0),
        }));
    }
    payloads
}

fn pair(id: u64, space_id: u32, slot_index: u8) -> [RegisterPayload; 2] {
    [
        RegisterPayload::Custody(CustodyEvent::InterUnit {
            unit: RemainsUnitId::mint(id),
            space: space(space_id),
            tag: tag(id),
            holding_limit_hours: 24,
            release_act_ref: act_ref(),
            at: time(2),
        }),
        RegisterPayload::Space(SpaceEvent::RecordInterment {
            right: RightId::mint(u64::from(space_id)),
            space: space(space_id),
            provider_case: provider_case(id),
            unit: RemainsUnitId::mint(id),
            slot_index,
            stage2_tag: tag(id),
            release_act_ref: act_ref(),
            at: time(2),
        }),
    ]
}

#[derive(Clone)]
struct Scenario {
    store: InMemoryFaultStore,
    engine: RegisterLedgerEngine,
}

impl Scenario {
    fn empty() -> Self {
        Self {
            store: InMemoryFaultStore::new(b"interment-binding-integration"),
            engine: engine(),
        }
    }

    fn ready() -> Self {
        let mut scenario = Self::empty();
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
            .expect("valid atomic operation commits");
    }

    fn anchor(&mut self) -> Anchor {
        self.engine
            .snapshot_anchor(&mut self.store, &mut NoopTraceSink)
            .expect("authenticated anchor")
    }

    fn replay(&mut self, anchor: &Anchor) -> WorldRegisterProjection {
        self.engine
            .verify_bit_identical_replay(&mut self.store, anchor, &mut NoopTraceSink)
            .expect("independent cold replays match")
            .1
            .state
    }

    fn segments(&self) -> Vec<Vec<u8>> {
        std::iter::once(CellId::OperationJournal)
            .chain(FIVE_REGISTER_CELLS)
            .map(|cell| self.store.raw_segment_bytes(WorldKind::Sim, cell, 1))
            .collect()
    }

    fn records(&mut self, cell: CellId) -> Vec<LedgerRecord> {
        self.engine
            .reader()
            .read_committed_records(&mut self.store, cell, &mut NoopTraceSink)
            .expect("authenticated committed records")
    }

    fn assert_refused_without_writes(&mut self, payloads: &[RegisterPayload], expected: u16) {
        let before_anchor = self.anchor();
        let before_state = self.replay(&before_anchor);
        let before_bytes = self.segments();
        self.store.clear_op_log();
        let error = self
            .engine
            .commit_batch(
                &mut self.store,
                OperationId::from_label("refused-interment"),
                payloads,
                recorded(2),
                &mut NoopTraceSink,
            )
            .expect_err("unbound interment must refuse before persistence");
        assert_eq!(error.code(), expected);
        assert_eq!(error.exit_code(), 3);
        assert!(
            self.store.op_log().is_empty(),
            "no CAS, segment, head or journal writes"
        );
        assert_eq!(self.segments(), before_bytes);
        assert_eq!(self.anchor(), before_anchor);
        assert_eq!(self.replay(&before_anchor), before_state);
    }

    /// Deliberately exercise the lower-level authenticated writer boundary without
    /// the register engine's domain preview, as an imported historical ledger could.
    fn raw_operation(
        &mut self,
        op: &str,
        payloads: &[RegisterPayload],
        extra_deps: &[(CellId, u64)],
    ) {
        let mut sequencer = CommitSequencer::new(WorldKind::Sim, tenant(), 1);
        for cell in FIVE_REGISTER_CELLS {
            sequencer = sequencer.with_cell_epoch(cell, 1);
        }
        let reads = sequencer
            .snapshot_read_vector(&mut self.store, &FIVE_REGISTER_CELLS, &mut NoopTraceSink)
            .expect("read version vector");
        let writes = payloads
            .iter()
            .map(|payload| PlannedCellWrite {
                cell: cell_id_for_register(payload.cell_kind()),
                kind: RecordKind::ClaimCommit,
                body_bytes: payload.to_canonical_bytes(),
                extra_deps: extra_deps.to_vec(),
                recorded: recorded(2),
                metadata: metadata_for_register_payload(payload),
            })
            .collect();
        sequencer
            .submit(
                &mut self.store,
                SequencedOperationRequest {
                    op: OperationId::from_label(op),
                    reads,
                    scopes: vec![InvariantScopeId::new("register:interment").unwrap()],
                    writes,
                    lease: None,
                    recorded: recorded(2),
                },
                |_, _| Ok(()),
                &mut NoopTraceSink,
            )
            .expect("lower-level sequencer authenticates the planted history");
    }

    fn raw_append(&mut self, payload: &RegisterPayload, deps: Vec<(CellId, u64)>) {
        let cell = cell_id_for_register(payload.cell_kind());
        let mut writer =
            LedgerWriter::open(&mut self.store, WorldKind::Sim, cell, 1, &mut NoopTraceSink)
                .expect("open actual cell writer");
        writer
            .append(
                &mut self.store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: payload.to_canonical_bytes(),
                    deps,
                    recorded: recorded(2),
                    metadata: metadata_for_register_payload(payload),
                    expected_seq: None,
                },
                &mut NoopTraceSink,
            )
            .expect("valid hash-chain append");
        writer
            .close(&mut self.store)
            .expect("close actual cell writer");
    }

    fn assert_authenticated_replay_refused(&mut self) {
        self.engine
            .verify_all_cells(&mut self.store, &mut NoopTraceSink)
            .expect("every MAC, CAS body and cell hash chain is valid");
        let anchor = self.anchor();
        let error = self
            .engine
            .replay_at_anchor(&mut self.store, &anchor, &mut NoopTraceSink)
            .expect_err("authenticated bytes cannot bypass domain binding");
        assert_eq!(error.code(), 121);
        assert_eq!(error.exit_code(), 3);
    }
}

#[test]
fn paired_interment_is_order_independent_and_historical_cuts_remain_valid() {
    let mut forward = Scenario::ready();
    let mut reverse = forward.clone();
    let historical = forward.anchor();
    let before = forward.replay(&historical);
    let payloads = pair(1, 1, 0);
    forward.commit("paired-interment", &payloads, 2);
    reverse.commit(
        "paired-interment",
        &[payloads[1].clone(), payloads[0].clone()],
        2,
    );
    let anchor = forward.anchor();
    assert_eq!(reverse.anchor(), anchor);
    assert_eq!(forward.segments(), reverse.segments());
    let state = forward.replay(&anchor);
    assert_eq!(state, reverse.replay(&anchor));
    assert_eq!(
        state.units[&RemainsUnitId::mint(1)].custody,
        CustodyState::Interred { space: space(1) }
    );
    assert_eq!(
        state.spaces[&space(1)].occupied_slots[&0],
        (RemainsUnitId::mint(1), tag(1))
    );
    assert_eq!(state.rights[&RightId::mint(1)].used_slots, 1);
    assert_eq!(forward.replay(&historical), before);
    assert!(before.spaces[&space(1)].occupied_slots.is_empty());
    assert!(matches!(
        before.units[&RemainsUnitId::mint(1)].custody,
        CustodyState::InCustody { .. }
    ));
}

#[test]
fn multiple_units_can_be_opened_verified_and_interred_in_one_batch() {
    let mut scenario = Scenario::empty();
    let mut batch = setup_payloads();
    for (id, slot) in [(1, 0), (2, 1)] {
        let payloads = pair(id, 1, slot);
        batch.extend([payloads[1].clone(), payloads[0].clone()]);
    }
    scenario.commit("complete-two-unit-interment", &batch, 2);
    let anchor = scenario.anchor();
    let state = scenario.replay(&anchor);
    assert_eq!(scenario.records(CellId::OperationJournal).len(), 1);
    assert_eq!(state.spaces[&space(1)].occupied_slots.len(), 2);
    assert_eq!(state.rights[&RightId::mint(1)].used_slots, 2);
    for id in 1..=2 {
        assert_eq!(
            state.units[&RemainsUnitId::mint(id)].custody,
            CustodyState::Interred { space: space(1) }
        );
    }
}

#[test]
fn neither_interment_half_can_commit_alone() {
    let baseline = Scenario::ready();
    for payload in pair(1, 1, 0) {
        baseline
            .clone()
            .assert_refused_without_writes(&[payload], 121);
    }
}

#[test]
fn case_tag_space_act_time_and_unit_mismatches_refuse_without_writes() {
    let baseline = Scenario::ready();
    for mismatch in 0..6 {
        let mut payloads = pair(1, 1, 0);
        let RegisterPayload::Space(SpaceEvent::RecordInterment {
            right,
            space: target_space,
            provider_case: target_case,
            unit,
            stage2_tag,
            release_act_ref,
            at,
            ..
        }) = &mut payloads[1]
        else {
            unreachable!()
        };
        match mismatch {
            0 => *target_case = provider_case(2),
            1 => *stage2_tag = tag(2),
            2 => {
                *target_space = space(2);
                *right = RightId::mint(2);
            }
            3 => *release_act_ref = Digest32::blake3(b"different-synthetic-act"),
            4 => *at = time(3),
            5 => *unit = RemainsUnitId::mint(2),
            _ => unreachable!(),
        }
        baseline
            .clone()
            .assert_refused_without_writes(&payloads, 121);
    }
}

#[test]
fn duplicate_space_and_custody_records_refuse_atomically() {
    let baseline = Scenario::ready();
    let payloads = pair(1, 1, 0);
    let mut second_space = payloads[1].clone();
    if let RegisterPayload::Space(SpaceEvent::RecordInterment { slot_index, .. }) =
        &mut second_space
    {
        *slot_index = 1;
    }
    baseline.clone().assert_refused_without_writes(
        &[payloads[0].clone(), payloads[1].clone(), second_space],
        121,
    );
    // The existing per-unit terminal-state guard detects the second custody act first.
    baseline.clone().assert_refused_without_writes(
        &[
            payloads[0].clone(),
            payloads[0].clone(),
            payloads[1].clone(),
        ],
        120,
    );
}

#[test]
fn valid_sequenced_interment_replays_with_custody_published_before_space() {
    let mut imported = Scenario::ready();
    let mut usual = imported.clone();
    let payloads = pair(1, 1, 0);
    // The lower-level sequencer preserves this publication order, whereas the
    // register engine plans space first. Both authenticate the complete pair.
    imported.raw_operation("paired-interment", &payloads, &[]);
    usual.commit("paired-interment", &payloads, 2);
    let imported_anchor = imported.anchor();
    let usual_anchor = usual.anchor();
    assert_eq!(
        imported.replay(&imported_anchor),
        usual.replay(&usual_anchor)
    );
}

#[test]
fn authenticated_unpaired_or_mismatched_operations_cannot_replay() {
    let baseline = Scenario::ready();
    for half in pair(1, 1, 0) {
        let mut scenario = baseline.clone();
        scenario.raw_operation("raw-unpaired-interment", &[half], &[]);
        scenario.assert_authenticated_replay_refused();
    }
    let mut scenario = baseline;
    let mut payloads = pair(1, 1, 0);
    if let RegisterPayload::Space(SpaceEvent::RecordInterment {
        provider_case: target,
        ..
    }) = &mut payloads[1]
    {
        *target = provider_case(2);
    }
    scenario.raw_operation("raw-mismatched-interment", &payloads, &[]);
    scenario.assert_authenticated_replay_refused();
}

#[test]
fn replay_does_not_pair_halves_from_separate_operations() {
    let mut scenario = Scenario::ready();
    let payloads = pair(1, 1, 0);
    scenario.raw_operation("raw-custody-half", &payloads[..1], &[]);
    scenario.raw_operation("raw-space-half", &payloads[1..], &[]);
    scenario.assert_authenticated_replay_refused();
}

#[test]
fn matching_halves_without_operation_dependencies_cannot_replay() {
    let mut scenario = Scenario::ready();
    for payload in pair(1, 1, 0) {
        scenario.raw_append(&payload, Vec::new());
    }
    scenario.assert_authenticated_replay_refused();
}

#[test]
fn transplanted_operation_dependencies_do_not_authenticate_unplanned_interments() {
    let mut scenario = Scenario::ready();
    let setup_seq = scenario.anchor().hwm(CellId::OperationJournal).unwrap().0;
    for payload in pair(1, 1, 0) {
        scenario.raw_append(&payload, vec![(CellId::OperationJournal, setup_seq)]);
    }
    scenario.assert_authenticated_replay_refused();
}

#[test]
fn interment_publications_cannot_claim_multiple_operation_dependencies() {
    let mut scenario = Scenario::ready();
    let setup_seq = scenario.anchor().hwm(CellId::OperationJournal).unwrap().0;
    scenario.raw_operation(
        "raw-ambiguous-interment",
        &pair(1, 1, 0),
        &[(CellId::OperationJournal, setup_seq)],
    );
    scenario.assert_authenticated_replay_refused();
}

#[test]
fn partial_publication_refuses_then_recovers_exactly_once() {
    for published_before_crash in [0, 1] {
        let mut crashed = Scenario::ready();
        let mut clean = crashed.clone();
        let historical = crashed.anchor();
        let before = crashed.replay(&historical);
        let space_records = crashed.records(CellId::Space).len();
        let custody_records = crashed.records(CellId::Custody).len();
        let payloads = pair(1, 1, 0);
        let error = crashed
            .engine
            .commit_batch_with_crash_after_publishes(
                &mut crashed.store,
                OperationId::from_label("recover-paired-interment"),
                &payloads,
                recorded(2),
                published_before_crash,
                &mut NoopTraceSink,
            )
            .expect_err("crash before the atomic operation finishes publishing");
        assert_eq!(error.code(), 235);
        crashed.store.simulate_restart();
        crashed.engine = engine();
        crashed.assert_authenticated_replay_refused();
        assert_eq!(crashed.replay(&historical), before);

        let recovery = crashed
            .engine
            .recover_and_republish(&mut crashed.store, &mut NoopTraceSink)
            .expect("journal publishes the missing half");
        assert_eq!(recovery.republished_writes, 2 - published_before_crash);
        assert_eq!(
            recovery.already_published_writes,
            setup_payloads().len() + published_before_crash
        );
        assert_eq!(recovery.committed_entries, 2);
        clean.commit("recover-paired-interment", &payloads, 2);
        let anchor = crashed.anchor();
        assert_eq!(anchor, clean.anchor());
        assert_eq!(crashed.segments(), clean.segments());
        assert_eq!(crashed.replay(&anchor), clean.replay(&anchor));
        assert_eq!(crashed.records(CellId::Space).len(), space_records + 1);
        assert_eq!(crashed.records(CellId::Custody).len(), custody_records + 1);

        let bytes = crashed.segments();
        let again = crashed
            .engine
            .recover_and_republish(&mut crashed.store, &mut NoopTraceSink)
            .expect("recovery is idempotent");
        assert_eq!(again.republished_writes, 0);
        assert_eq!(again.already_published_writes, setup_payloads().len() + 2);
        assert_eq!(crashed.segments(), bytes);
        assert_eq!(crashed.anchor(), anchor);
    }
}
