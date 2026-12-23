//! A custody investigation cannot restart a running holding clock. These synthetic
//! histories use the existing fixture limit and canonical register events; no event
//! format or performed-act authority is introduced by recovery.

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CustodyLegId, Digest32, DiscrepancyId, OccurrenceId, OperatorId, RemainsUnitId,
    ResourceId, RoleId, SectionId, SiteId, SpaceId, TagDigest, TenantDecedentKey,
};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    CaseChannel, CaseEvent, CustodyEvent, CustodyLocation, CustodyState,
    DEFAULT_HOLDING_CLOCK_LIMIT_HOURS, DiscrepancyKind, LineageEventId, NoopRegisterTraceSink,
    ProviderCaseId, RegisterCellKind, RegisterPayload, RemainsForm, SplitChildSpec,
    VecRegisterTraceSink, WorldRegisterProjection,
};

fn time(hours: i64) -> DcInstant {
    DcInstant::from_micros(hours * 3_600_000_000)
}

fn role(name: &str) -> RoleId {
    RoleId::mint(name).expect("valid opaque role")
}

fn tag(id: u64) -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(&id.to_le_bytes()))
}

fn location(site: u64, refrigerated: bool) -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(site),
        bay: ResourceId::mint(site),
        refrigerated,
    }
}

fn close(id: u64, discrepancy: u64, restored: Option<CustodyLocation>, hour: i64) -> CustodyEvent {
    CustodyEvent::CloseDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(discrepancy),
        unit: RemainsUnitId::mint(id),
        restored_holder: None,
        restored_location: restored,
        act_ref: Digest32::blake3(b"synthetic-recovery-clock-act"),
        at: time(hour),
    }
}

fn release(id: u64, hour: i64) -> CustodyEvent {
    CustodyEvent::ReleaseToDisposition {
        unit: RemainsUnitId::mint(id),
        tag: tag(id),
        to_role: role("recipient"),
        destination_digest: Digest32::blake3(b"synthetic-recipient"),
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: Digest32::blake3(b"synthetic-release-act"),
        at: time(hour),
    }
}

fn storage_move(id: u64, to_location: CustodyLocation, hour: i64) -> CustodyEvent {
    CustodyEvent::MoveStorage {
        unit: RemainsUnitId::mint(id),
        holder: role("director"),
        tag: tag(id),
        to_location,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        at: time(hour),
    }
}

#[derive(Default)]
struct Scenario {
    state: WorldRegisterProjection,
    events: Vec<RegisterPayload>,
    trace: VecRegisterTraceSink,
}

impl Scenario {
    fn fork(&self) -> Self {
        Self {
            state: self.state.clone(),
            events: self.events.clone(),
            trace: VecRegisterTraceSink::default(),
        }
    }

    fn apply(&mut self, payload: RegisterPayload) {
        let bytes = payload.to_canonical_bytes();
        assert_eq!(RegisterPayload::decode_canonical(&bytes).unwrap(), payload);
        self.state
            .apply_canonical_bytes(payload.cell_kind(), &bytes, &mut self.trace)
            .expect("valid canonical event must apply");
        self.events.push(payload);
    }

    fn record(&mut self, event: CustodyEvent) {
        self.apply(RegisterPayload::Custody(event));
    }

    fn intake(&mut self, id: u64, location: CustodyLocation, hour: i64) {
        let provider_case = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(id));
        let decedent = TenantDecedentKey::derive_from_salt_and_nonce(
            &[0x31; 32], Digest32::blake3(&id.to_le_bytes()).as_bytes(),
        );
        self.apply(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case,
            site: location.site,
            decedent,
            channel: CaseChannel::AtNeed,
            authorizing_role: role("authorizing_agent"),
            opened_at: time(0),
        }));
        self.record(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(id),
            unit: RemainsUnitId::mint(id),
            provider_case,
            decedent,
            form: RemainsForm::Body,
            tag: tag(id),
            location,
            holder: role("director"),
            destination_digest: None,
            stage1_act_ref: Digest32::blake3(b"synthetic-intake-act"),
            at: time(hour),
        });
        self.record(CustodyEvent::RecordStage2Identity {
            unit: RemainsUnitId::mint(id),
            tag: tag(id),
            act_ref: Digest32::blake3(b"synthetic-identity-act"),
            at: time(hour + 1),
        });
    }

    fn gap(&mut self, id: u64, discrepancy: u64, hour: i64) {
        self.record(CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(discrepancy),
            kind: DiscrepancyKind::RestoreGap,
            unit: RemainsUnitId::mint(id),
            at: time(hour),
        });
    }

    fn assert_unknown(&self, id: u64, lost_at: i64, ambient: Option<i64>) {
        assert!(matches!(
            &self.state.units[&RemainsUnitId::mint(id)].custody,
            CustodyState::CustodyUnknown { since, last_ambient_since, .. }
                if *since == time(lost_at) && *last_ambient_since == ambient.map(time)
        ));
    }

    fn assert_clock(&self, id: u64, ambient: Option<i64>) {
        assert!(matches!(
            &self.state.units[&RemainsUnitId::mint(id)].custody,
            CustodyState::InCustody { ambient_since, .. }
                if *ambient_since == ambient.map(time)
        ));
    }

    fn refused(&mut self, event: CustodyEvent, expected: u16) {
        let before = self.state.clone();
        let payload = RegisterPayload::Custody(event);
        let error = self.state.apply_canonical_bytes(
            payload.cell_kind(), &payload.to_canonical_bytes(), &mut self.trace,
        ).expect_err("unsafe transition must refuse");
        assert_eq!(error.code(), expected);
        if expected == 122 {
            assert_eq!(error.exit_code(), 3);
        }
        assert_eq!(self.state, before, "refusal must retain custody and its clock");
        assert_eq!(self.state.state_digest(), before.state_digest());
        assert_eq!(self.trace.events.last().unwrap().refusal_code, Some(expected));
    }

    fn replay_matches(&self) {
        let mut replay = WorldRegisterProjection::new();
        for event in &self.events {
            replay.apply_canonical_bytes(
                event.cell_kind(), &event.to_canonical_bytes(), &mut NoopRegisterTraceSink,
            ).expect("accepted canonical history must replay");
        }
        assert_eq!(replay, self.state);
        assert_eq!(replay.state_digest(), self.state.state_digest());
        assert_eq!(replay.state_digest_v3(), self.state.state_digest_v3());
    }
}

fn boundary(offset: i64) -> DcInstant {
    DcInstant::from_micros(time(24).as_micros() + offset)
}

fn give() -> CustodyEvent {
    CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(60),
        occurrence: OccurrenceId::mint(6),
        unit: RemainsUnitId::mint(1),
        from_holder: role("director"),
        to_holder: role("receiver"),
        tag: tag(1),
        from_location: location(1, false),
        countersign_by: time(25),
        at: time(23),
    }
}

fn receive(refrigerated: bool, at: DcInstant) -> CustodyEvent {
    CustodyEvent::RecordReceiveLeg {
        leg_id: CustodyLegId::mint(61),
        occurrence: OccurrenceId::mint(6),
        unit: RemainsUnitId::mint(1),
        receiver_holder: role("receiver"),
        tag: tag(1),
        to_location: location(2, refrigerated),
        at,
    }
}

fn proposals(at: DcInstant, limit: u32) -> [CustodyEvent; 3] {
    let unit = RemainsUnitId::mint(1);
    let release_act_ref = Digest32::blake3(b"sim-release");
    [
        CustodyEvent::MoveStorage {
            unit,
            holder: role("director"),
            tag: tag(1),
            to_location: location(2, true),
            holding_limit_hours: limit,
            at,
        },
        CustodyEvent::ReleaseToDisposition {
            unit,
            tag: tag(1),
            to_role: role("recipient"),
            destination_digest: Digest32::blake3(b"synthetic-recipient"),
            holding_limit_hours: limit,
            release_act_ref,
            at,
        },
        CustodyEvent::InterUnit {
            unit,
            tag: tag(1),
            space: SpaceId::new(SiteId::mint(1), SectionId::mint(1), 5),
            holding_limit_hours: limit,
            release_act_ref,
            at,
        },
    ]
}

#[test]
fn physical_evidence_preserves_the_first_missed_deadline_through_cold_recovery() {
    let unit = RemainsUnitId::mint(1);
    for offset in [-1, 0, 1] {
        for cold in [false, true] {
            for route in ["receive", "recovery", "partial"] {
                let mut s = Scenario::default();
                s.intake(1, location(1, false), 0);
                let at = boundary(offset);
                if route == "receive" {
                    s.record(give());
                    s.refused(release(1, 24), 126);
                    s.record(receive(cold, at));
                } else {
                    s.gap(1, 10, 22);
                    if route == "partial" {
                        s.gap(1, 11, 23);
                        s.record(close(1, 11, Some(location(2, true)), 23));
                        s.assert_unknown(1, 22, Some(0));
                    }
                    s.record(CustodyEvent::CloseDiscrepancy {
                        discrepancy_id: DiscrepancyId::mint(10),
                        unit,
                        restored_holder: Some(role("receiver")),
                        restored_location: Some(location(2, cold)),
                        act_ref: Digest32::blake3(b"sim-evidence"),
                        at,
                    });
                }
                let current = &s.state.units[&unit];
                assert_eq!(current.custody_since, at);
                assert!(
                    matches!(&current.custody, CustodyState::InCustody { holder, .. }
                    if holder == &role("receiver"))
                );
                assert_eq!(
                    s.state.refrigerated_occupancy(SiteId::mint(2)),
                    u32::from(cold)
                );
                s.assert_clock(1, (!cold).then_some(0));
                if offset == 1 {
                    let breach = current
                        .holding_breach
                        .expect("late evidence must survive cooling");
                    assert_eq!(
                        (breach.started_at, breach.due_at, breach.observed_at),
                        (time(0), time(24), at)
                    );
                    s.refused(release(1, 26), 122);
                    let mut move_again = storage_move(1, location(2, false), 26);
                    if let CustodyEvent::MoveStorage { holder, .. } = &mut move_again {
                        *holder = role("receiver");
                    }
                    s.refused(move_again, 122);
                    s.gap(1, 40, 27);
                    s.record(close(1, 40, Some(location(2, true)), 28));
                    assert_eq!(s.state.units[&unit].holding_breach, Some(breach));
                    s.refused(release(1, 29), 122);
                    let mut missing = s.state.clone();
                    missing.units.get_mut(&unit).unwrap().holding_breach = None;
                    assert_eq!(missing.state_digest_v2(), s.state.state_digest_v2());
                    assert_ne!(missing.state_digest_v3(), s.state.state_digest_v3());
                } else {
                    assert!(current.holding_breach.is_none());
                    s.record(release(1, if cold { 26 } else { 24 }));
                }
                s.replay_matches();
            }
        }
    }
}

#[test]
fn the_sim_intake_limit_can_only_be_tightened_by_a_proposal() {
    let mut original = Scenario::default();
    original.intake(1, location(1, false), 0);
    for limit in [24, 25, u32::MAX] {
        for proposal in proposals(boundary(1), limit) {
            original.refused(proposal, 122);
        }
    }
    for proposal in proposals(boundary(-1), 25) {
        original.refused(proposal, 120);
    }
    for proposal in proposals(boundary(-1), 23) {
        original.refused(proposal, 122);
    }
    for (at, limit) in [(boundary(0), 24), (boundary(-1), 24), (time(23), 23)] {
        for proposal in proposals(at, limit) {
            let mut accepted = original.fork();
            accepted.record(proposal);
            accepted.replay_matches();
        }
    }
    let mut late_give = give();
    if let CustodyEvent::RecordGiveLeg { at, .. } = &mut late_give {
        *at = boundary(1);
    }
    original.refused(late_give, 122);
    original.record(give());
    original.refused(receive(true, time(26)), 126);
    original.record(CustodyEvent::MarkTransferExpired {
        unit: RemainsUnitId::mint(1),
        discrepancy_id: DiscrepancyId::mint(5),
        at: time(26),
    });
    original.refused(release(1, 27), 127);
    original.record(close(1, 5, Some(location(2, true)), 27));
    assert_eq!(
        original.state.units[&RemainsUnitId::mint(1)]
            .holding_breach
            .unwrap()
            .observed_at,
        time(26)
    );
    original.refused(release(1, 28), 122);
    original.replay_matches();
}

#[test]
fn an_expired_give_stays_spent_after_reconciliation() {
    let mut s = Scenario::default();
    s.intake(1, location(1, false), 0);
    let mut initial = give();
    if let CustodyEvent::RecordGiveLeg {
        at,
        countersign_by,
        occurrence,
        ..
    } = &mut initial
    {
        *at = time(2);
        *countersign_by = time(3);
        *occurrence = OccurrenceId::mint(5);
    }
    s.record(initial);
    s.record(CustodyEvent::MarkTransferExpired {
        unit: RemainsUnitId::mint(1),
        discrepancy_id: DiscrepancyId::mint(5),
        at: time(4),
    });
    s.record(close(1, 5, Some(location(1, false)), 5));
    s.refused(give(), 126);
    let mut fresh = give();
    if let CustodyEvent::RecordGiveLeg { leg_id, .. } = &mut fresh {
        *leg_id = CustodyLegId::mint(62);
    }
    s.record(fresh);
    s.record(receive(false, time(24)));
    assert_eq!(s.state.custody_legs.len(), 3);
    s.replay_matches();
}

#[test]
fn a_full_cooler_does_not_spend_the_receipt_or_create_a_breach() {
    let mut s = Scenario::default();
    s.record(CustodyEvent::RegisterCoolerCapacity {
        site: SiteId::mint(2),
        rated_bays: 1,
        at: time(0),
    });
    s.intake(1, location(1, false), 0);
    s.intake(2, location(2, true), 0);
    s.record(give());
    let mut same_leg = receive(true, boundary(1));
    if let CustodyEvent::RecordReceiveLeg { leg_id, .. } = &mut same_leg {
        *leg_id = CustodyLegId::mint(60);
    }
    s.refused(same_leg, 126);
    s.refused(receive(true, boundary(1)), 123);
    s.record(release(2, 24));
    s.record(receive(true, boundary(1)));
    assert_eq!(s.state.refrigerated_occupancy(SiteId::mint(2)), 1);
    s.refused(release(1, 25), 122);
    s.replay_matches();
}

#[test]
fn split_and_reunion_neither_restart_nor_hide_the_obligation() {
    let mut s = Scenario::default();
    s.intake(1, location(1, false), 0);
    let split = |at| CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(10),
        parent: RemainsUnitId::mint(1),
        children: [2, 3]
            .into_iter()
            .map(|id| SplitChildSpec {
                unit: RemainsUnitId::mint(id),
                tag: tag(id),
                destination_digest: Digest32::blake3(b"shared-destination"),
            })
            .collect(),
        act_ref: Digest32::blake3(b"sim-split"),
        at,
    };
    s.refused(split(boundary(1)), 122);
    s.record(split(time(23)));
    for id in [2, 3] {
        s.assert_clock(id, Some(0));
    }
    let reunion = |at| CustodyEvent::ReuniteUnits {
        event_id: LineageEventId::mint(11),
        inputs: vec![RemainsUnitId::mint(2), RemainsUnitId::mint(3)],
        output: RemainsUnitId::mint(4),
        output_tag: tag(4),
        act_ref: Digest32::blake3(b"sim-reunion"),
        at,
    };
    s.refused(reunion(boundary(1)), 122);
    s.record(reunion(boundary(0)));
    s.assert_clock(4, Some(0));
    s.refused(storage_move(4, location(2, true), 25), 122);
    s.replay_matches();
}

#[test]
fn ambient_recovery_cannot_restart_a_clock_after_either_kind_of_custody_loss() {
    for path in ["restore-gap", "restore-during-transfer", "expired-transfer"] {
        let mut scenario = Scenario::default();
        scenario.intake(1, location(1, false), 0);
        if path != "restore-gap" {
            scenario.record(CustodyEvent::RecordGiveLeg {
                leg_id: CustodyLegId::mint(1),
                occurrence: OccurrenceId::mint(1),
                unit: RemainsUnitId::mint(1),
                from_holder: role("director"),
                to_holder: role("receiving_director"),
                tag: tag(1),
                from_location: location(1, false),
                countersign_by: time(22),
                at: time(21),
            });
        }
        if path == "expired-transfer" {
            scenario.record(CustodyEvent::MarkTransferExpired {
                unit: RemainsUnitId::mint(1),
                discrepancy_id: DiscrepancyId::mint(100),
                at: time(23),
            });
        } else {
            scenario.gap(1, 100, 23);
        }
        scenario.assert_unknown(1, 23, Some(0));
        scenario.refused(release(1, 26), 127);

        // Positive control: reconciliation and release at the existing limit
        // remain possible, so recovery is not simply disabled.
        let mut timely = scenario.fork();
        timely.record(close(1, 100, None, 23));
        timely.assert_clock(1, Some(0));
        timely.record(release(1, 24));
        timely.replay_matches();

        // Previously this set ambient_since=25, admitting release at hour 26.
        scenario.record(close(1, 100, None, 25));
        scenario.assert_clock(1, Some(0));
        scenario.refused(release(1, 26), 122);
        scenario.refused(storage_move(1, location(1, false), 26), 122);
        scenario.replay_matches();
    }
}

#[test]
fn repeated_gaps_and_both_partial_closure_orders_keep_the_original_clock() {
    for order in [[100, 101], [101, 100]] {
        let mut scenario = Scenario::default();
        scenario.intake(1, location(1, false), 0);
        scenario.gap(1, 100, 10);
        scenario.gap(1, 101, 11);
        scenario.assert_unknown(1, 10, Some(0));
        scenario.record(close(1, order[0], None, 12));
        scenario.assert_unknown(1, 10, Some(0));
        scenario.gap(1, 102, 13);
        scenario.assert_unknown(1, 10, Some(0));
        scenario.record(close(1, order[1], None, 25));
        scenario.assert_unknown(1, 10, Some(0));
        scenario.record(close(1, 102, None, 26));
        scenario.assert_clock(1, Some(0));
        scenario.refused(release(1, 27), 122);
        scenario.replay_matches();
    }
}

#[test]
fn partial_refrigerated_reconciliation_cannot_erase_an_ambient_clock() {
    let mut scenario = Scenario::default();
    scenario.intake(1, location(1, false), 0);
    scenario.record(CustodyEvent::RegisterCoolerCapacity {
        site: SiteId::mint(2), rated_bays: 1, at: time(0),
    });
    scenario.gap(1, 100, 10);
    scenario.gap(1, 101, 11);
    scenario.record(close(1, 100, Some(location(2, true)), 12));
    scenario.assert_unknown(1, 10, Some(0));
    assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(2)), 1);
    scenario.gap(1, 102, 13);
    scenario.record(close(1, 101, None, 20));
    scenario.assert_unknown(1, 10, Some(0));

    // Completed restoration to the evidenced cooler can discharge the clock.
    let mut refrigerated = scenario.fork();
    refrigerated.record(close(1, 102, Some(location(2, true)), 21));
    refrigerated.assert_clock(1, None);
    refrigerated.record(release(1, 26));
    refrigerated.replay_matches();

    // A final ambient restoration must still account for the original interval.
    scenario.record(close(1, 102, Some(location(2, false)), 25));
    scenario.assert_clock(1, Some(0));
    scenario.refused(release(1, 26), 122);
    scenario.replay_matches();
}

#[test]
fn invalid_or_capacity_refused_recovery_cannot_discharge_the_clock() {
    for order in [[100, 101], [101, 100]] {
        let mut scenario = Scenario::default();
        scenario.record(CustodyEvent::RegisterCoolerCapacity {
            site: SiteId::mint(2), rated_bays: 1, at: time(0),
        });
        scenario.intake(1, location(1, false), 0);
        scenario.intake(2, location(2, true), 0);
        scenario.gap(1, 100, 10);
        scenario.gap(1, 101, 11);
        scenario.refused(close(2, order[0], None, 12), 120);
        let refrigerated_recovery = close(1, order[0], Some(location(2, true)), 12);
        scenario.refused(refrigerated_recovery.clone(), 123);
        scenario.assert_unknown(1, 10, Some(0));

        // The exact refused reconciliation succeeds once a real storage move frees
        // the destination, even when it closes the non-primary custody gap first.
        let mut available = scenario.fork();
        available.record(storage_move(2, location(2, false), 11));
        available.record(refrigerated_recovery);
        available.assert_unknown(1, 10, Some(0));
        available.record(close(1, order[1], None, 13));
        available.assert_clock(1, None);
        available.record(release(1, 26));
        available.replay_matches();

        scenario.record(close(1, order[0], None, 25));
        scenario.assert_unknown(1, 10, Some(0));
        scenario.record(close(1, order[1], None, 26));
        scenario.assert_clock(1, Some(0));
        scenario.refused(release(1, 27), 122);
        scenario.replay_matches();
    }
}

#[test]
fn completed_refrigerated_restoration_allows_a_later_new_ambient_interval() {
    let mut scenario = Scenario::default();
    scenario.intake(1, location(1, false), 0);
    scenario.gap(1, 100, 10);
    scenario.record(close(1, 100, Some(location(1, true)), 12));
    scenario.assert_clock(1, None);
    scenario.record(storage_move(1, location(1, false), 40));
    scenario.assert_clock(1, Some(40));
    scenario.gap(1, 101, 41);
    scenario.assert_unknown(1, 41, Some(40));
    scenario.record(close(1, 101, None, 42));
    scenario.assert_clock(1, Some(40));
    scenario.refused(release(1, 65), 122);
    scenario.record(release(1, 63));
    scenario.replay_matches();
}

#[test]
fn partial_ambient_evidence_starts_a_clock_before_full_reconciliation() {
    for order in [[100, 101], [101, 100]] {
        let mut scenario = Scenario::default();
        scenario.intake(1, location(1, true), 0);
        scenario.gap(1, 100, 10);
        scenario.gap(1, 101, 11);
        scenario.assert_unknown(1, 10, None);

        // Closing an identity-only discrepancy does not attest a custody move,
        // even when its event happens to carry restoration fields.
        scenario.record(CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(200),
            kind: DiscrepancyKind::IdentityMismatch,
            unit: RemainsUnitId::mint(1),
            at: time(11),
        });
        let custody = scenario.state.units[&RemainsUnitId::mint(1)].custody.clone();
        scenario.record(close(1, 200, Some(location(1, false)), 11));
        assert_eq!(scenario.state.units[&RemainsUnitId::mint(1)].custody, custody);

        scenario.record(close(1, order[0], Some(location(1, false)), 12));
        scenario.assert_unknown(1, 10, Some(12));

        let mut timely = scenario.fork();
        timely.record(close(1, order[1], None, 34));
        timely.assert_clock(1, Some(12));
        timely.record(release(1, 35));
        timely.replay_matches();

        scenario.record(close(1, order[1], None, 40));
        scenario.assert_clock(1, Some(12));
        scenario.refused(release(1, 63), 122);
        scenario.replay_matches();
    }
}

#[test]
fn distinct_retained_clocks_are_bound_into_derived_state_digests() {
    let mut early = Scenario::default();
    let mut later = Scenario::default();
    early.intake(1, location(1, false), 0);
    later.intake(1, location(1, false), 5);
    early.gap(1, 100, 23);
    later.gap(1, 100, 23);
    early.assert_unknown(1, 23, Some(0));
    later.assert_unknown(1, 23, Some(5));
    assert_eq!(early.state.total_applied(), later.state.total_applied());
    assert_ne!(early.state.state_digest(), later.state.state_digest());
    assert_ne!(
        early.state.cell_state_digest(RegisterCellKind::Custody),
        later.state.cell_state_digest(RegisterCellKind::Custody),
    );
    assert_eq!(
        early.state.cell_state_digest(RegisterCellKind::Case),
        later.state.cell_state_digest(RegisterCellKind::Case),
    );
    early.replay_matches();
    later.replay_matches();
}
