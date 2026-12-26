//! Physical changes preserve cooler capacity and invalidate scans of old containers.
//! These synthetic histories exercise canonical event decoding, transactional refusal
//! and replay without constructing or performing any reserved human act.

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CustodyLegId, Digest32, DiscrepancyId, OccurrenceId, OperatorId, RemainsUnitId,
    ResourceId, RoleId, SectionId, SiteId, SpaceId, TagDigest, TenantDecedentKey,
};
use fdcare_core::time::DcInstant;
use fdcare_world::custody::{
    BilateralCustodyLedger, BilateralLegPair, CustodyRefusal, GiveLegEvidence,
    NoopCustodyTraceSink, ReceiveLegEvidence,
};
use fdcare_world::registers::{
    CaseChannel, CaseEvent, CustodyEvent, CustodyLocation, CustodyState, DiscrepancyKind,
    LineageEventId, NoopRegisterTraceSink, ProjectedCustodyLeg, ProviderCaseId, RegisterCellKind,
    RegisterPayload, RemainsForm, SplitChildSpec, TransformOutputSpec, VecRegisterTraceSink,
    WorldRegisterProjection,
};

fn time(hours: i64) -> DcInstant {
    DcInstant::from_micros(hours * 3_600_000_000)
}

fn tag(id: u64) -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(&id.to_le_bytes()))
}

fn role(name: &str) -> RoleId {
    RoleId::mint(name).expect("valid opaque role")
}

fn location(refrigerated: bool) -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(1),
        bay: ResourceId::mint(1),
        refrigerated,
    }
}

fn act_ref() -> Digest32 {
    Digest32::blake3(b"synthetic-capacity-identity-act")
}

fn split() -> CustodyEvent {
    CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(100),
        parent: RemainsUnitId::mint(1),
        children: [2, 3]
            .into_iter()
            .map(|id| SplitChildSpec {
                unit: RemainsUnitId::mint(id),
                tag: tag(id),
                destination_digest: Digest32::blake3(&id.to_le_bytes()),
            })
            .collect(),
        act_ref: act_ref(),
        at: time(3),
    }
}

fn transform(inputs: &[u64], outputs: &[u64]) -> CustodyEvent {
    CustodyEvent::TransformUnit {
        event_id: LineageEventId::mint(100),
        process_id: 1,
        inputs: inputs.iter().copied().map(RemainsUnitId::mint).collect(),
        outputs: outputs
            .iter()
            .copied()
            .map(|id| TransformOutputSpec {
                unit: RemainsUnitId::mint(id),
                form: RemainsForm::Cremated,
                tag: tag(id),
                destination_digest: None,
            })
            .collect(),
        act_ref: act_ref(),
        at: time(3),
    }
}

fn change_container(from: Option<u64>, new_tag: TagDigest) -> CustodyEvent {
    CustodyEvent::ChangeContainer {
        event_id: LineageEventId::mint(100),
        unit: RemainsUnitId::mint(1),
        from_container: from,
        to_container: 9,
        expected_tag: tag(1),
        new_tag,
        act_ref: act_ref(),
        at: time(3),
    }
}

fn release(current_tag: TagDigest) -> CustodyEvent {
    CustodyEvent::ReleaseToDisposition {
        unit: RemainsUnitId::mint(1),
        tag: current_tag,
        to_role: role("recipient"),
        destination_digest: Digest32::blake3(b"synthetic-recipient"),
        holding_limit_hours: 24,
        release_act_ref: act_ref(),
        at: time(4),
    }
}

#[derive(Clone, Default)]
struct Scenario {
    state: WorldRegisterProjection,
    events: Vec<RegisterPayload>,
}

impl Scenario {
    fn new() -> Self {
        let mut scenario = Self::default();
        scenario.open_case(1);
        scenario
    }

    fn open_case(&mut self, provider: u64) {
        self.apply(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: ProviderCaseId::new(OperatorId::mint(provider), CaseId::mint(1)),
            site: SiteId::mint(1),
            decedent: TenantDecedentKey::derive_from_salt_and_nonce(&[0x31; 32], &[0x44; 32]),
            channel: CaseChannel::AtNeed,
            authorizing_role: role("authorizing_agent"),
            opened_at: time(0),
        }));
    }

    fn apply(&mut self, payload: RegisterPayload) {
        let bytes = payload.to_canonical_bytes();
        assert_eq!(RegisterPayload::decode_canonical(&bytes).unwrap(), payload);
        self.state
            .apply_canonical_bytes(payload.cell_kind(), &bytes, &mut NoopRegisterTraceSink)
            .expect("valid synthetic event applies");
        self.events.push(payload);
    }

    fn record(&mut self, event: CustodyEvent) {
        self.apply(RegisterPayload::Custody(event));
    }

    fn capacity(&mut self, rated_bays: u32, hour: i64) {
        self.record(CustodyEvent::RegisterCoolerCapacity {
            site: SiteId::mint(1),
            rated_bays,
            at: time(hour),
        });
    }

    fn intake(&mut self, id: u64, refrigerated: bool) {
        self.intake_for(1, id, refrigerated);
    }

    fn intake_for(&mut self, provider: u64, id: u64, refrigerated: bool) {
        self.record(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(id),
            unit: RemainsUnitId::mint(id),
            provider_case: ProviderCaseId::new(OperatorId::mint(provider), CaseId::mint(1)),
            decedent: TenantDecedentKey::derive_from_salt_and_nonce(&[0x31; 32], &[0x44; 32]),
            form: RemainsForm::Body,
            tag: tag(id),
            location: location(refrigerated),
            holder: role("director"),
            destination_digest: None,
            stage1_act_ref: act_ref(),
            at: time(0),
        });
    }

    fn verify(&mut self, current_tag: TagDigest, hour: i64) {
        self.record(CustodyEvent::RecordStage2Identity {
            unit: RemainsUnitId::mint(1),
            tag: current_tag,
            act_ref: act_ref(),
            at: time(hour),
        });
    }

    fn refused(&mut self, event: CustodyEvent, code: u16) {
        let before = self.state.clone();
        let payload = RegisterPayload::Custody(event);
        let direct = self
            .state
            .apply_payload(&payload, &mut NoopRegisterTraceSink)
            .expect_err("typed transition must refuse");
        assert_eq!(self.state, before);
        let mut trace = VecRegisterTraceSink::default();
        let refusal = self
            .state
            .apply_canonical_bytes(
                payload.cell_kind(),
                &payload.to_canonical_bytes(),
                &mut trace,
            )
            .expect_err("unsafe transition refuses");
        assert_eq!(direct, refusal);
        assert_eq!(refusal.code(), code);
        assert_eq!(refusal.exit_code(), 3);
        assert_eq!(
            self.state, before,
            "refusal cannot consume inputs or event IDs"
        );
        assert_eq!(self.state.state_digest(), before.state_digest());
        assert_eq!(trace.events.last().unwrap().refusal_code, Some(code));
    }

    fn replay_matches(&self) {
        let mut replay = WorldRegisterProjection::new();
        let mut typed = WorldRegisterProjection::new();
        for event in &self.events {
            let digest = replay
                .apply_canonical_bytes(
                    event.cell_kind(),
                    &event.to_canonical_bytes(),
                    &mut NoopRegisterTraceSink,
                )
                .expect("accepted canonical history replays");
            assert_eq!(
                typed.apply_payload(event, &mut NoopRegisterTraceSink),
                Ok(digest)
            );
            assert_eq!(typed, replay);
        }
        assert_eq!(replay, self.state);
        assert_eq!(replay.state_digest(), self.state.state_digest());
    }
}

#[test]
fn split_cannot_mint_more_refrigerated_units_than_available_bays() {
    let mut scenario = Scenario::new();
    scenario.capacity(1, 0);
    scenario.intake(1, true);
    scenario.refused(split(), 123);
    assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(1)), 1);

    // The same event ID remains usable after a real capacity increase.
    scenario.capacity(2, 2);
    scenario.refused(split(), 124);
    scenario.verify(tag(1), 2);
    scenario.record(split());
    assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(1)), 2);
    assert!(matches!(
        scenario.state.units[&RemainsUnitId::mint(1)].custody,
        CustodyState::Consumed { .. }
    ));
    scenario.replay_matches();
}

#[test]
fn transform_counts_unresolved_units_and_only_frees_its_own_inputs() {
    let mut scenario = Scenario::new();
    scenario.capacity(3, 0);
    scenario.intake(1, true);
    scenario.intake(2, true);
    let gap = CustodyEvent::OpenDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(1),
        kind: DiscrepancyKind::RestoreGap,
        unit: RemainsUnitId::mint(3),
        at: time(1),
    };
    // The same case needs reconciliation even when a fourth bay opens.
    let mut same_case = scenario.clone();
    same_case.intake(3, true);
    same_case.record(gap.clone());
    same_case.refused(transform(&[1, 2], &[4, 5, 6]), 129);
    same_case.capacity(4, 2);
    same_case.refused(transform(&[1, 2], &[4, 5, 6]), 129);
    same_case.record(CustodyEvent::CloseDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(1),
        unit: RemainsUnitId::mint(3),
        restored_holder: None,
        restored_location: None,
        act_ref: act_ref(),
        at: time(2),
    });
    same_case.record(transform(&[1, 2], &[4, 5, 6]));
    assert_eq!(same_case.state.refrigerated_occupancy(SiteId::mint(1)), 4);
    same_case.replay_matches();

    // An independent provider episode shares the physical capacity only.
    scenario.open_case(2);
    scenario.intake_for(2, 3, true);
    scenario.record(gap);
    assert!(matches!(
        scenario.state.units[&RemainsUnitId::mint(3)].custody,
        CustodyState::CustodyUnknown { .. }
    ));
    scenario.refused(transform(&[1, 2], &[4, 5, 6]), 123);
    scenario.capacity(4, 2);
    scenario.record(transform(&[1, 2], &[4, 5, 6]));
    assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(1)), 4);
    scenario.replay_matches();
}

#[test]
fn transform_replaces_inputs_at_capacity_without_double_counting() {
    let mut scenario = Scenario::new();
    scenario.capacity(2, 0);
    scenario.intake(1, true);
    scenario.intake(2, true);
    scenario.record(transform(&[1, 2], &[3, 4]));
    assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(1)), 2);
    scenario.replay_matches();
}

#[test]
fn reducing_occupancy_remains_admissible_after_a_capacity_loss() {
    let mut scenario = Scenario::new();
    scenario.capacity(3, 0);
    for id in 1..=3 {
        scenario.intake(id, true);
    }
    scenario.capacity(1, 2);
    scenario.record(transform(&[1, 2], &[4]));
    assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(1)), 2);
    scenario.replay_matches();
}

#[test]
fn ambient_lineage_does_not_take_bays_from_a_full_cooler() {
    let mut scenario = Scenario::new();
    scenario.capacity(1, 0);
    scenario.intake(4, true);
    scenario.intake(1, false);
    scenario.refused(split(), 124);
    scenario.verify(tag(1), 2);
    scenario.record(split());
    assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(1)), 1);
    scenario.replay_matches();
}

fn scan(at: DcInstant, act_ref: Digest32) -> CustodyEvent {
    CustodyEvent::RecordStage2Identity {
        unit: RemainsUnitId::mint(1),
        tag: tag(1),
        act_ref,
        at,
    }
}

fn dispositions(at: DcInstant) -> [CustodyEvent; 2] {
    let unit = RemainsUnitId::mint(1);
    [
        CustodyEvent::ReleaseToDisposition {
            unit,
            tag: tag(1),
            to_role: role("recipient"),
            destination_digest: Digest32::blake3(b"synthetic-recipient"),
            holding_limit_hours: 24,
            release_act_ref: act_ref(),
            at,
        },
        CustodyEvent::InterUnit {
            unit,
            space: SpaceId::new(SiteId::mint(1), SectionId::mint(1), 1),
            tag: tag(1),
            holding_limit_hours: 24,
            release_act_ref: act_ref(),
            at,
        },
    ]
}

#[test]
fn disposition_requires_a_recorded_scan_by_the_exact_instant() {
    let mut base = Scenario::new();
    base.capacity(1, 0);
    base.intake(1, true);
    let at = DcInstant::from_micros(time(4).as_micros() + 127);
    let before = DcInstant::from_micros(at.as_micros() - 1);
    let after = DcInstant::from_micros(at.as_micros() + 1);
    for event in dispositions(at) {
        base.refused(event, 124);
    }
    let mut verified = base.clone();
    verified.record(scan(at, act_ref()));
    for (instant, evidence) in [(after, act_ref()), (at, Digest32::blake3(b"other-act"))] {
        let mut other = base.clone();
        other.record(scan(instant, evidence));
        assert_ne!(verified.state.state_digest(), other.state.state_digest());
        for cell in RegisterCellKind::ALL_FIVE {
            assert_eq!(
                verified.state.cell_state_digest(cell) != other.state.cell_state_digest(cell),
                cell == RegisterCellKind::Custody
            );
        }
    }
    // An equal-time repeat cannot replace the original act reference.
    let mut repeated = verified.clone();
    repeated.record(scan(at, Digest32::blake3(b"repeat")));
    let mut same = verified.clone();
    same.record(scan(at, act_ref()));
    assert_eq!(repeated.state, same.state);
    repeated.replay_matches();
    for times in [[at, after], [after, at]] {
        let mut repeated = base.clone();
        for instant in times {
            repeated.record(scan(instant, act_ref()));
        }
        for early in dispositions(before) {
            repeated.refused(early, 124);
        }
        for instant in [at, after] {
            for event in dispositions(instant) {
                let mut retry = repeated.clone();
                retry.record(event);
                retry.replay_matches();
            }
        }
    }
}

#[test]
fn retained_tag_cannot_reuse_a_scan_from_before_container_replacement() {
    let mut scenario = Scenario::new();
    scenario.intake(1, false);
    scenario.verify(tag(1), 1);
    scenario.record(change_container(None, tag(1)));
    let at = time(3);
    let before = DcInstant::from_micros(at.as_micros() - 1);
    scenario.refused(scan(before, act_ref()), 124);
    scenario.refused(release(tag(1)), 124);
    scenario.record(scan(at, act_ref()));
    for early in dispositions(before) {
        scenario.refused(early, 124);
    }
    let replace = |at, to_container| CustodyEvent::ChangeContainer {
        event_id: LineageEventId::mint(101),
        unit: RemainsUnitId::mint(1),
        from_container: Some(9),
        to_container,
        expected_tag: tag(1),
        new_tag: tag(1),
        act_ref: act_ref(),
        at,
    };
    scenario.refused(replace(before, 10), 120);
    let mut retry = scenario.clone();
    retry.record(replace(at, 10));
    retry.refused(release(tag(1)), 124);
    for change in [replace(time(4), 10), replace(at, 11)] {
        let mut other = scenario.clone();
        other.record(change);
        assert_ne!(retry.state.state_digest(), other.state.state_digest());
    }
    retry.record(scan(at, act_ref()));
    for event in dispositions(at) {
        let mut completed = retry.clone();
        completed.record(event);
        completed.replay_matches();
    }
}

#[test]
fn replacement_container_requires_a_current_scan_before_release_or_interment() {
    let mut scenario = Scenario::new();
    scenario.intake(1, false);
    scenario.verify(tag(1), 1);
    let original_custody = scenario.state.units[&RemainsUnitId::mint(1)]
        .custody
        .clone();
    scenario.record(change_container(None, tag(9)));
    let unit = &scenario.state.units[&RemainsUnitId::mint(1)];
    assert!(!unit.stage2_verified);
    assert_eq!(unit.container_id, Some(9));
    assert_eq!(unit.tag, tag(9));
    assert_eq!(unit.custody, original_custody);
    assert_eq!(scenario.state.units.len(), 1);
    scenario.refused(release(tag(9)), 124);
    let interment = CustodyEvent::InterUnit {
        unit: RemainsUnitId::mint(1),
        space: SpaceId::new(SiteId::mint(1), SectionId::mint(1), 1),
        tag: tag(9),
        holding_limit_hours: 24,
        release_act_ref: act_ref(),
        at: time(4),
    };
    scenario.refused(interment.clone(), 124);
    scenario.refused(
        CustodyEvent::RecordStage2Identity {
            unit: RemainsUnitId::mint(1),
            tag: tag(1),
            act_ref: act_ref(),
            at: time(3),
        },
        121,
    );
    scenario.verify(tag(9), 3);
    let mut interred = scenario.clone();
    interred.record(interment);
    interred.replay_matches();
    scenario.record(release(tag(9)));
    scenario.replay_matches();
}

#[test]
fn changing_the_container_requires_a_new_scan_even_if_tag_is_retained() {
    let mut scenario = Scenario::new();
    scenario.intake(1, false);
    scenario.verify(tag(1), 1);
    scenario.refused(change_container(Some(7), tag(1)), 120);
    assert!(scenario.state.units[&RemainsUnitId::mint(1)].stage2_verified);
    scenario.record(change_container(None, tag(1)));
    scenario.refused(release(tag(1)), 124);
    scenario.verify(tag(1), 3);
    scenario.record(release(tag(1)));
    scenario.replay_matches();
}

#[test]
fn receive_window_matches_signed_legs_without_spending_a_failed_handoff() {
    let unit = RemainsUnitId::mint(1);
    let occurrence = OccurrenceId::mint(11);
    let site = SiteId::mint(1);
    let start = time(2).as_micros() + 121;
    let end = start + 4;
    let given_at = DcInstant::from_micros(start);
    let due = DcInstant::from_micros(end);
    let open = |at, full: bool| {
        let mut scenario = Scenario::new();
        scenario.capacity(1, 0);
        scenario.intake(1, false);
        if full {
            scenario.intake(2, true);
        }
        scenario.record(CustodyEvent::RecordGiveLeg {
            leg_id: CustodyLegId::mint(10),
            occurrence,
            unit,
            from_holder: role("director"),
            to_holder: role("receiver"),
            tag: tag(1),
            from_location: location(false),
            countersign_by: due,
            at,
        });
        scenario
    };
    let leg = |at, occurrence, receiver_holder, tag| CustodyEvent::RecordReceiveLeg {
        leg_id: CustodyLegId::mint(12),
        occurrence,
        unit,
        receiver_holder,
        tag,
        to_location: location(true),
        at,
    };
    let receive = |at| leg(at, occurrence, role("receiver"), tag(1));
    let pending = open(given_at, false);
    pending.replay_matches();
    let mut shifted = open(DcInstant::from_micros(start + 1), false);
    assert_ne!(pending.state.state_digest(), shifted.state.state_digest());
    shifted.refused(receive(given_at), 126);
    let mut full = open(given_at, true);
    full.refused(receive(DcInstant::from_micros(start - 1)), 126);
    full.refused(receive(given_at), 123);
    full.refused(leg(given_at, occurrence, role("receiver"), tag(2)), 121);
    full.refused(
        leg(given_at, OccurrenceId::mint(12), role("receiver"), tag(1)),
        126,
    );
    full.refused(leg(given_at, occurrence, role("other"), tag(1)), 126);
    full.replay_matches();
    let give = GiveLegEvidence::new_signed(
        unit,
        occurrence,
        role("director"),
        role("receiver"),
        tag(1),
        location(false),
        given_at,
        due,
    );
    for micros in (start - 1)..=(end + 1) {
        let at = DcInstant::from_micros(micros);
        let signed = ReceiveLegEvidence::new_signed(
            unit,
            occurrence,
            role("director"),
            role("receiver"),
            tag(1),
            location(true),
            at,
            give.leg_digest,
        );
        let pair = BilateralLegPair::pair(give.clone(), signed);
        let mut scenario = pending.clone();
        let mut direct = scenario.state.clone();
        let result = direct.apply_payload(
            &RegisterPayload::Custody(receive(at)),
            &mut NoopRegisterTraceSink,
        );
        if (start..=end).contains(&micros) {
            pair.expect("both endpoints are admissible");
            result.expect("in-window Receive");
            scenario.record(receive(at));
            assert_eq!(direct, scenario.state);
        } else {
            let signed_error = pair.expect_err("out of order signed legs");
            let error = result.expect_err("out of order register events");
            assert_eq!((signed_error.code(), signed_error.exit_code()), (126, 3));
            assert_eq!((error.code(), error.exit_code()), (126, 3));
            assert_eq!(direct, pending.state);
            scenario.refused(receive(at), 126);
            assert_eq!(scenario.state.refrigerated_occupancy(site), 0);
            assert!(matches!(
                &scenario.state.units[&unit].custody,
                CustodyState::InTransfer { from_holder, ambient_since: Some(since), .. }
                    if from_holder == &role("director") && *since == time(0)
            ));
            scenario.record(receive(due));
        }
        assert_eq!(scenario.state.refrigerated_occupancy(site), 1);
        assert!(matches!(
            &scenario.state.units[&unit].custody,
            CustodyState::InCustody { holder, ambient_since: None, .. } if holder == &role("receiver")
        ));
        scenario.replay_matches();
    }
}

#[test]
fn physical_changes_wait_for_the_receiver_even_when_the_container_is_unchanged() {
    let unit = RemainsUnitId::mint(1);
    let at = DcInstant::from_micros;
    let scenario = handed_off(10);
    assert_eq!(scenario.state.units[&unit].custody_since, at(10));
    let mut pending = scenario.clone();
    pending.refused(next_give(location(true), at(7)), 126);
    pending.refused(storage(1, "receiver", false, at(7)), 120);

    // Evidence received out of order does not change the time control passed.
    pending.record(CustodyEvent::RecordObservation {
        unit,
        observed_tag: tag(1),
        observed_location: location(false),
        reading_digest: act_ref(),
        at: at(4),
    });
    pending.record(scan(at(3), act_ref()));
    pending.record(storage(4, "director", false, at(2)));
    assert_eq!(pending.state.units[&unit].custody_since, at(10));
    assert_eq!(
        pending.state.units[&RemainsUnitId::mint(4)].custody_since,
        at(2)
    );

    for t in [9, 10, 11] {
        let mut split_event = split();
        let mut change = change_container(None, tag(9));
        let mut transform_event = transform(&[1], &[2]);
        for event in [&mut split_event, &mut change, &mut transform_event] {
            match event {
                CustodyEvent::SplitUnit { at: time, .. }
                | CustodyEvent::ChangeContainer { at: time, .. }
                | CustodyEvent::TransformUnit { at: time, .. } => *time = at(t),
                _ => unreachable!(),
            }
        }
        let [release, inter] = dispositions(at(t));
        for (action, code) in [
            (next_give(location(true), at(t)), 126),
            (storage(1, "receiver", false, at(t)), 120),
            (release, 120),
            (inter, 120),
            (change, 120),
            (split_event, 754),
            (transform_event, 754),
        ] {
            let mut trial = pending.clone();
            if t < 10 {
                trial.refused(action, code);
                // ID 100 was not spent by an invalid derivation or container change.
                trial.record(split());
            } else {
                trial.record(action);
            }
            trial.replay_matches();
        }
    }
    pending.record(storage(1, "receiver", false, at(20)));
    pending.refused(next_give(location(false), at(19)), 126);
    pending.refused(storage(1, "receiver", true, at(19)), 120);
    for instant in [20, 21] {
        let mut moved = pending.clone();
        moved.record(next_give(location(false), at(instant)));
        assert_eq!(moved.state.units[&unit].custody_since, at(instant));
        assert!(matches!(moved.state.units[&unit].custody,
            CustodyState::InTransfer { ambient_since: Some(since), .. } if since == at(20)));
        moved.replay_matches();
    }
}

fn storage(id: u64, holder: &str, cooled: bool, at: DcInstant) -> CustodyEvent {
    CustodyEvent::MoveStorage {
        unit: RemainsUnitId::mint(id),
        holder: role(holder),
        tag: tag(id),
        to_location: location(cooled),
        holding_limit_hours: 24,
        at,
    }
}

fn next_give(from_location: CustodyLocation, at: DcInstant) -> CustodyEvent {
    CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(3),
        occurrence: OccurrenceId::mint(3),
        unit: RemainsUnitId::mint(1),
        from_holder: role("receiver"),
        to_holder: role("courier"),
        tag: tag(1),
        from_location,
        countersign_by: time(1),
        at,
    }
}

fn handed_off(received: i64) -> Scenario {
    let mut scenario = Scenario::new();
    scenario.capacity(3, 0);
    scenario.intake(1, false);
    scenario.intake(4, false);
    let unit = RemainsUnitId::mint(1);
    scenario.record(CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(1),
        occurrence: OccurrenceId::mint(1),
        unit,
        from_holder: role("director"),
        to_holder: role("receiver"),
        tag: tag(1),
        from_location: location(false),
        countersign_by: time(1),
        at: DcInstant::from_micros(5),
    });
    assert_eq!(
        scenario.state.units[&unit].custody_since,
        DcInstant::from_micros(5)
    );
    scenario.record(CustodyEvent::RecordReceiveLeg {
        leg_id: CustodyLegId::mint(2),
        occurrence: OccurrenceId::mint(1),
        unit,
        receiver_holder: role("receiver"),
        tag: tag(1),
        to_location: location(true),
        at: DcInstant::from_micros(received),
    });
    scenario
}

#[test]
fn signed_and_registered_gives_require_a_positive_window() -> Result<(), CustodyRefusal> {
    let mut scenario = handed_off(10);
    let unit = RemainsUnitId::mint(1);
    let current = &scenario.state.units[&unit];
    let mut signed = BilateralCustodyLedger::new();
    let mut sink = NoopCustodyTraceSink;
    signed.intake_unit(
        unit,
        current.decedent,
        current.provider_case,
        current.form,
        current.tag,
        role("receiver"),
        location(true),
        current.custody_since,
        &mut sink,
    )?;
    let before = signed.clone();
    let deadline = time(1);
    let occurrence = OccurrenceId::mint(3);
    for delta in [1, 0, -1] {
        let at = DcInstant::from_micros(deadline.as_micros() + delta);
        let give = GiveLegEvidence::new_signed(
            unit,
            occurrence,
            role("receiver"),
            role("courier"),
            tag(1),
            location(true),
            at,
            deadline,
        );
        // An immediate Receive isolates the Give check. When delta is zero
        // neither of the two inclusive Receive bounds would reject this pair.
        let receive = ReceiveLegEvidence::new_signed(
            unit,
            occurrence,
            role("receiver"),
            role("courier"),
            tag(1),
            location(false),
            at,
            give.leg_digest,
        );
        let receipt = receive.leg_digest;
        let pair = BilateralLegPair::pair(give.clone(), receive);
        let event = next_give(location(true), at);
        if delta >= 0 {
            let given = signed.record_give_leg(give, &mut sink);
            for error in [given.unwrap_err(), pair.unwrap_err()] {
                assert_eq!((error.code(), error.exit_code()), (126, 3));
            }
            assert_eq!(signed, before);
            scenario.refused(event, 126);
            continue;
        }
        signed.apply_two_leg_transfer(pair?, &mut sink)?;
        assert_eq!(signed.signed_receipt(give.leg_digest), Some(receipt));
        scenario.record(event);
        scenario.record(CustodyEvent::RecordReceiveLeg {
            leg_id: CustodyLegId::mint(4),
            occurrence,
            unit,
            receiver_holder: role("courier"),
            tag: tag(1),
            to_location: location(false),
            at,
        });
        assert_eq!(scenario.state.units[&unit].custody_since, at);
        assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(1)), 0);
        scenario.replay_matches();
    }
    Ok(())
}

#[test]
fn recovery_preserves_the_effective_time_of_each_attested_location() {
    let unit = RemainsUnitId::mint(1);
    let at = DcInstant::from_micros;
    let gap = |id, t| CustodyEvent::OpenDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(id),
        kind: DiscrepancyKind::RestoreGap,
        unit,
        at: at(t),
    };
    let close = |id, t| CustodyEvent::CloseDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(id),
        unit,
        restored_holder: Some(role("receiver")),
        restored_location: Some(location(false)),
        act_ref: act_ref(),
        at: at(t),
    };
    let mut scenario = handed_off(10);
    scenario.refused(gap(1, 9), 120);
    scenario.record(gap(1, 10));
    scenario.record(gap(2, 11));
    scenario.record(close(1, 15));
    assert_eq!(scenario.state.units[&unit].custody_since, at(15));
    scenario.refused(close(2, 14), 120);
    for t in [15, 16] {
        let mut recovered = scenario.clone();
        recovered.record(close(2, t));
        assert_eq!(recovered.state.units[&unit].custody_since, at(t));
        recovered.refused(next_give(location(false), at(t - 1)), 126);
        recovered.record(next_give(location(false), at(t)));
        recovered.refused(gap(3, t - 1), 120);
        recovered.record(gap(3, t + 1));
        recovered.record(close(3, t + 2));
        recovered.refused(storage(1, "receiver", true, at(t + 1)), 120);
        recovered.record(storage(1, "receiver", true, at(t + 2)));
        recovered.replay_matches();
    }
}

#[test]
fn custody_v3_distinguishes_receipt_boundaries_while_older_reads_remain_equal() {
    let mut earlier = handed_off(10);
    let mut later = handed_off(11);
    assert_eq!(earlier.state.state_digest(), later.state.state_digest());
    assert_eq!(
        earlier.state.state_digest_v2(),
        later.state.state_digest_v2()
    );
    assert_ne!(
        earlier.state.state_digest_v3(),
        later.state.state_digest_v3()
    );
    for cell in RegisterCellKind::ALL_FIVE {
        assert_eq!(
            earlier.state.cell_state_digest_v3(cell) == later.state.cell_state_digest_v3(cell),
            cell != RegisterCellKind::Custody
        );
        if cell != RegisterCellKind::Custody {
            assert_eq!(
                earlier.state.cell_state_digest_v3(cell),
                earlier.state.cell_state_digest_v2(cell)
            );
        }
    }
    let give = next_give(location(true), DcInstant::from_micros(10));
    earlier.record(give.clone());
    later.refused(give, 126);
    earlier.replay_matches();
    later.replay_matches();
}

#[test]
fn distinct_legs_survive_replay_and_cannot_be_spent_on_another_unit() -> Result<(), &'static str> {
    let mut s = Scenario::new();
    s.capacity(1, 0);
    s.intake(1, false);
    s.intake(2, false);
    let give = |id, leg| CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(leg),
        occurrence: OccurrenceId::mint(10 + id),
        unit: RemainsUnitId::mint(id),
        from_holder: role("director"),
        to_holder: role("receiver"),
        tag: tag(id),
        from_location: location(false),
        countersign_by: time(4),
        at: time(2),
    };
    let receive = |id, leg, occurrence, receipt_tag| CustodyEvent::RecordReceiveLeg {
        leg_id: CustodyLegId::mint(leg),
        occurrence: OccurrenceId::mint(occurrence),
        unit: RemainsUnitId::mint(id),
        receiver_holder: role("receiver"),
        tag: receipt_tag,
        to_location: location(id == 1),
        at: time(4),
    };
    s.record(give(1, 10));
    s.refused(give(2, 10), 126);
    s.refused(receive(1, 10, 11, tag(1)), 126);
    s.refused(receive(1, 11, 12, tag(1)), 126);
    s.refused(receive(1, 11, 11, tag(2)), 121);
    assert_eq!(s.state.custody_legs.len(), 1);
    let mut missing_give = s.clone();
    missing_give.state.custody_legs.clear();
    missing_give.refused(receive(1, 11, 11, tag(1)), 126);
    let mut alternate = s.clone();
    alternate.record(receive(1, 99, 11, tag(1)));
    s.record(receive(1, 11, 11, tag(1)));

    let first = RemainsUnitId::mint(1);
    let ProjectedCustodyLeg::Receive {
        case,
        occurrence,
        handoff,
        at,
    } = s.state.custody_legs[&CustodyLegId::mint(11)]
    else {
        return Err("a successful Receive must retain the completed pair");
    };
    assert_eq!(case, s.state.units[&first].provider_case);
    assert_eq!(occurrence, OccurrenceId::mint(11));
    assert_eq!(at, time(4));
    assert_eq!(handoff.give(), CustodyLegId::mint(10));
    assert_eq!(handoff.receive(), CustodyLegId::mint(11));
    assert_eq!((handoff.from_unit(), handoff.to_unit()), (first, first));
    assert_eq!(
        (handoff.tag_at_release(), handoff.tag_at_receipt()),
        (tag(1), tag(1))
    );
    // Old read summaries do not attest which leg was spent. Replay compares
    // complete states and must keep these otherwise identical histories apart.
    assert_ne!(s.state, alternate.state);
    assert_eq!(s.state.state_digest(), alternate.state.state_digest());
    assert_eq!(s.state.state_digest_v2(), alternate.state.state_digest_v2());
    assert_eq!(s.state.state_digest_v3(), alternate.state.state_digest_v3());
    assert_eq!(s.state.state_digest_v4(), alternate.state.state_digest_v4());
    assert_eq!(s.state.state_digest_v5(), alternate.state.state_digest_v5());
    let later = |leg| CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(leg),
        occurrence: OccurrenceId::mint(13),
        unit: first,
        from_holder: role("receiver"),
        to_holder: role("courier"),
        tag: tag(1),
        from_location: location(true),
        countersign_by: time(7),
        at: time(5),
    };
    for spent in [10, 11] {
        s.refused(give(2, spent), 126);
        s.refused(later(spent), 126);
    }
    alternate.record(give(2, 11));
    s.record(give(2, 20));
    for spent in [10, 11, 20] {
        s.refused(receive(2, spent, 12, tag(2)), 126);
    }
    s.record(receive(2, 21, 12, tag(2)));
    s.record(later(30));
    assert_eq!(s.state.custody_legs.len(), 5);
    s.replay_matches();
    alternate.replay_matches();
    Ok(())
}

#[test]
fn open_handoff_preserves_the_container_and_tag_until_both_legs_match() {
    let mut scenario = Scenario::new();
    scenario.intake(1, false);
    scenario.verify(tag(1), 1);
    scenario.record(CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(1),
        occurrence: OccurrenceId::mint(1),
        unit: RemainsUnitId::mint(1),
        from_holder: role("director"),
        to_holder: role("receiver"),
        tag: tag(1),
        from_location: location(false),
        countersign_by: time(4),
        at: time(2),
    });
    scenario.refused(change_container(None, tag(9)), 126);
    assert!(scenario.state.units[&RemainsUnitId::mint(1)].stage2_verified);
    scenario.record(CustodyEvent::RecordReceiveLeg {
        leg_id: CustodyLegId::mint(2),
        occurrence: OccurrenceId::mint(1),
        unit: RemainsUnitId::mint(1),
        receiver_holder: role("receiver"),
        tag: tag(1),
        to_location: location(false),
        at: time(3),
    });
    scenario.record(change_container(None, tag(9)));
    scenario.refused(release(tag(9)), 124);
    scenario.verify(tag(9), 3);
    scenario.record(release(tag(9)));
    scenario.replay_matches();
}
