//! Interment binds the exact custody unit and space occupancy in one authenticated
//! operation. Synthetic histories use the real CAS, ledger, sequencer, replay and
//! crash recovery paths; they do not construct or perform reserved human acts.

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, Digest32, DiscrepancyId, OperatorId, RemainsUnitId, ResourceId, RightId, RoleId,
    SectionId, SiteId, SpaceId, TagDigest, TenantDecedentKey, TenantId, TenantPartyKey, WorldKind,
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
    CaseChannel, CaseEvent, CustodyEvent, CustodyLocation, CustodyState, DiscrepancyKind,
    LineageEventId, ProviderCaseId, RegisterPayload, RemainsForm, SpaceEvent,
    WorldRegisterProjection,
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

fn confirmation(id: u64, witness: u8, hour: i64) -> RegisterPayload {
    RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
        unit: RemainsUnitId::mint(id),
        tag: tag(id),
        act_ref: Digest32::blake3(&[b'V', witness]),
        at: time(hour),
    })
}

fn conflicting_observation(hour: i64) -> RegisterPayload {
    RegisterPayload::Custody(CustodyEvent::RecordObservation {
        unit: RemainsUnitId::mint(1),
        observed_tag: tag(2),
        observed_location: CustodyLocation {
            site: SiteId::mint(1),
            bay: ResourceId::mint(1),
            refrigerated: true,
        },
        reading_digest: Digest32::blake3(b"sim-bay-1"),
        at: time(hour),
    })
}

#[test]
fn all_tied_stage2_acts_are_spent_before_a_later_tag_conflict() {
    let unit = RemainsUnitId::mint(1);
    for hour in [1, 2] {
        let mut s = Scenario::ready();
        let confirmed = s.anchor();
        let prefix = s.replay(&confirmed);
        // Each unit already has its first witness at hour one. Repeating
        // a confirmation is harmless until it purports to resolve a hold.
        s.commit(
            "confirm",
            &[
                confirmation(1, 2, 1),
                confirmation(1, 3, 1),
                confirmation(1, 3, 1),
                confirmation(2, 4, 1),
                conflicting_observation(hour),
            ],
            2,
        );
        let held = s.anchor();
        let pending = s.replay(&held);
        assert!(pending.units[&unit].requires_tag_recheck());
        assert_eq!(pending.units[&unit].custody, prefix.units[&unit].custody);
        for witness in [2, 3] {
            for at in hour..=2 {
                let reused = confirmation(1, witness, at);
                s.assert_refused_without_writes(std::slice::from_ref(&reused), 121);
                let [burial, occupancy] = pair(1, 1, 0);
                s.assert_refused_without_writes(&[reused, burial, occupancy], 121);
            }
        }
        let mut named = s.clone();
        named.commit(
            "investigate",
            &[RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
                discrepancy_id: DiscrepancyId::mint(1),
                kind: DiscrepancyKind::IdentityMismatch,
                unit,
                at: time(hour),
            })],
            2,
        );
        named.assert_refused_without_writes(&[confirmation(1, 2, 2)], 129);

        // A reference used on another unit cannot suppress this unit's
        // first use. Retry the refused operation and read both older cuts.
        let [burial, occupancy] = pair(1, 1, 0);
        s.commit(
            "refused-interment",
            &[confirmation(1, 4, hour), burial, occupancy],
            2,
        );
        let end = s.anchor();
        let after = s.replay(&end);
        assert!(!after.units[&unit].requires_tag_recheck());
        assert_eq!(
            after.units[&unit].custody,
            CustodyState::Interred { space: space(1) }
        );
        assert_eq!(s.replay(&held), pending);
        assert_eq!(s.replay(&confirmed), prefix);
    }
}

#[test]
fn a_redundant_first_witness_can_still_be_recorded_without_clearing_the_hold() {
    let mut s = Scenario::ready();
    let unit = RemainsUnitId::mint(1);
    s.commit("observed", &[conflicting_observation(2)], 2);
    let held = s.anchor();
    let before = s.replay(&held);
    let repeat = RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
        unit,
        tag: tag(1),
        act_ref: act_ref(),
        at: time(2),
    });
    s.commit("repeat", &[repeat], 2);
    let repeated = s.anchor();
    let pending = s.replay(&repeated);
    assert_eq!(pending.total_applied(), before.total_applied() + 1);
    assert!(pending.units[&unit].requires_tag_recheck());
    s.assert_refused_without_writes(&pair(1, 1, 0), 121);

    let [burial, occupancy] = pair(1, 1, 0);
    s.commit(
        "refused-interment",
        &[confirmation(1, 5, 2), burial, occupancy],
        2,
    );
    let end = s.anchor();
    assert_eq!(
        s.replay(&end).units[&unit].custody,
        CustodyState::Interred { space: space(1) }
    );
    assert_eq!(s.replay(&repeated), pending);
    assert_eq!(s.replay(&held), before);
}

#[test]
fn a_tied_witness_cannot_be_recycled_within_one_operation_or_on_import() {
    let earlier = [confirmation(1, 2, 1), conflicting_observation(2)];
    for split in 0..=earlier.len() {
        let mut s = Scenario::ready();
        let (prefix, remaining) = earlier.split_at(split);
        if !prefix.is_empty() {
            s.commit("prefix", prefix, 2);
        }
        let operation = |witness| {
            remaining
                .iter()
                .cloned()
                .chain([confirmation(1, witness, 2)])
                .chain(pair(1, 1, 0))
                .collect::<Vec<_>>()
        };
        let cut = s.anchor();
        let before = s.replay(&cut);
        let recycled = operation(2);
        s.assert_refused_without_writes(&recycled, 121);
        let mut imported = s.clone();
        imported.raw_operation("import", &recycled, &[]);
        let segments = imported.segments();
        imported.assert_authenticated_replay_refused();
        assert_eq!(imported.segments(), segments);
        assert_eq!(imported.replay(&cut), before);

        s.commit("refused-interment", &operation(3), 2);
        let end = s.anchor();
        let after = s.replay(&end);
        assert_eq!(
            after.units[&RemainsUnitId::mint(1)].custody,
            CustodyState::Interred { space: space(1) }
        );
        assert_eq!(s.replay(&cut), before);
    }
}

#[test]
fn interment_and_credit_require_effective_rights_even_with_a_valid_sibling() {
    use fdcare_core::ids::{EditionId, TrustId};
    use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
    use fdcare_world::registers::{TrustEvent, TrustKindTag};

    let mut source = setup_payloads();
    let index = source.iter().position(|p| matches!(p,
        RegisterPayload::Space(SpaceEvent::IssueRight { right, .. }) if *right == RightId::mint(1)
    )).unwrap();
    let first_sale = source.remove(index);
    let trust = TrustId::mint(41);
    let edition = EditionId::mint("SIM-CARE").unwrap();
    source.push(RegisterPayload::Trust(TrustEvent::EstablishTrust {
        trust,
        kind: TrustKindTag::PerpetualCare,
        site: SiteId::mint(1),
        edition: edition.clone(),
        trustee_role: RoleId::mint("sim_trustee").unwrap(),
        currency: FaUnitRef::usd(),
        at: time(0),
    }));
    let mut scenario = Scenario::empty();
    scenario.commit("ready-with-one-right", &source, 1);
    let original = scenario.anchor();
    let before = scenario.replay(&original);
    let instant = time(2).as_micros();
    let complete = |issue, deposit| {
        let mut sale = first_sale.clone();
        let RegisterPayload::Space(SpaceEvent::IssueRight { at, .. }) = &mut sale else {
            panic!("missing sale");
        };
        *at = DcInstant::from_micros(issue);
        let mut batch = vec![sale];
        batch.extend(pair(2, 2, 0));
        batch.extend(pair(1, 1, 0));
        batch.push(RegisterPayload::Trust(TrustEvent::RecordDeposit {
            trust,
            source_contract: None,
            source_right: Some(RightId::mint(1)),
            amount: PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), 1250)).unwrap(),
            edition: edition.clone(),
            computed_digest: act_ref(),
            at: DcInstant::from_micros(deposit),
        }));
        batch
    };
    scenario.assert_refused_without_writes(&complete(instant + 1, instant + 1), 130);
    scenario.assert_refused_without_writes(&complete(instant, instant - 1), 140);
    assert_eq!(scenario.anchor(), original);
    assert_eq!(scenario.replay(&original), before);
    scenario.commit("refused-interment", &complete(instant, instant), 4);
    let settled = scenario.anchor();
    scenario.store.simulate_restart();
    scenario.engine = engine();
    assert_eq!(scenario.anchor(), settled);
    assert_eq!(scenario.replay(&original), before);
    let after = scenario.replay(&settled);
    assert_eq!(before.trusts[&trust].principal_minor, 0);
    assert_eq!(after.trusts[&trust].principal_minor, 1250);
    for n in [1_u32, 2] {
        let id = u64::from(n);
        assert_eq!(
            after.units[&RemainsUnitId::mint(id)].custody,
            CustodyState::Interred { space: space(n) }
        );
        assert_eq!(
            after.spaces[&space(n)].occupied_slots[&0],
            (RemainsUnitId::mint(id), tag(id))
        );
        assert_eq!(after.rights[&RightId::mint(id)].used_slots, 1);
    }
    assert_eq!(after.rights[&RightId::mint(1)].issued_at, time(2));
    assert_eq!(
        scenario.records(CellId::Space).last().unwrap().recorded,
        recorded(4)
    );
}

#[test]
fn an_authenticated_sale_cannot_borrow_a_later_designation() {
    let mut scenario = Scenario::empty();
    let mut history = setup_payloads();
    for payload in &mut history {
        if let RegisterPayload::Space(SpaceEvent::DesignateSaleable { at, .. }) = payload {
            *at = time(1);
        }
    }
    scenario.raw_operation("legacy-effective-calendar", &history, &[]);
    scenario.store.simulate_restart();
    let original = scenario.anchor();
    let bytes = scenario.segments();
    let valid_hash_chain = scenario
        .engine
        .verify_all_cells(&mut scenario.store, &mut NoopTraceSink)
        .unwrap();
    assert!(valid_hash_chain[&fdcare_world::registers::RegisterCellKind::Space].is_some());
    let bad = scenario.records(CellId::Space)[2].clone();
    for _ in 0..2 {
        let err = scenario
            .engine
            .replay_at_anchor(&mut scenario.store, &original, &mut NoopTraceSink)
            .unwrap_err();
        assert_eq!((err.code(), err.exit_code()), (130, 3));
        assert!(err.to_string().contains("CELL-SPACE#2"));
        assert!(err.to_string().contains(&bad.body.to_string()));
    }
    assert_eq!(scenario.anchor(), original);
    assert_eq!(scenario.segments(), bytes);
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
