//! Lineage operations preserve per-unit interlocks, physical accountability and
//! recipient/clock constraints. Synthetic event histories traverse the real register
//! decoder and replay; no fixture claims to perform a reserved human act.

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CustodyLegId, Digest32, DiscrepancyId, ObjectionId, OccurrenceId, OperatorId,
    RemainsUnitId, ResourceId, RoleId, SectionId, SiteId, SpaceId, TagDigest, TenantDecedentKey,
};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    CaseChannel, CaseEvent, CustodyEvent, CustodyLocation, CustodyState, DiscrepancyKind,
    LineageEventId, NoopRegisterTraceSink, ProviderCaseId, RegisterCellKind, RegisterPayload,
    RegisterRefusal, RemainsForm, SplitChildSpec, TransformOutputSpec, VecRegisterTraceSink,
    WorldRegisterProjection,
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

fn destination() -> Digest32 {
    Digest32::blake3(b"synthetic-recipient-a")
}

fn case(provider: u64) -> ProviderCaseId {
    ProviderCaseId::new(OperatorId::mint(provider), CaseId::mint(1))
}

fn decedent() -> TenantDecedentKey {
    TenantDecedentKey::derive_from_salt_and_nonce(&[0x31; 32], &[0x44; 32])
}

fn location(site: u64, bay: u64) -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(site),
        bay: ResourceId::mint(bay),
        refrigerated: false,
    }
}

fn intake(
    id: u64,
    provider_case: ProviderCaseId,
    form: RemainsForm,
    destination_digest: Option<Digest32>,
    hour: i64,
) -> CustodyEvent {
    CustodyEvent::IntakeUnit {
        event_id: LineageEventId::mint(id),
        unit: RemainsUnitId::mint(id),
        provider_case,
        decedent: decedent(),
        form,
        tag: tag(id),
        location: location(1, 1),
        holder: role("director"),
        destination_digest,
        stage1_act_ref: Digest32::blake3(b"synthetic-intake-act"),
        at: time(hour),
    }
}

fn release(id: u64, hour: i64) -> CustodyEvent {
    release_to(id, hour, destination())
}

fn release_to(id: u64, hour: i64, destination_digest: Digest32) -> CustodyEvent {
    CustodyEvent::ReleaseToDisposition {
        unit: RemainsUnitId::mint(id),
        tag: tag(id),
        to_role: role("recipient"),
        destination_digest,
        holding_limit_hours: 24,
        release_act_ref: Digest32::blake3(b"synthetic-release-act"),
        at: time(hour),
    }
}

#[derive(Clone, Copy, Debug)]
enum Operation {
    Transform,
    Reunite,
}

impl Operation {
    fn event(self, order: [u64; 2]) -> CustodyEvent {
        self.event_at(order, time(10))
    }

    fn event_at(self, order: [u64; 2], at: DcInstant) -> CustodyEvent {
        let inputs = order.into_iter().map(RemainsUnitId::mint).collect();
        match self {
            Self::Transform => CustodyEvent::TransformUnit {
                event_id: LineageEventId::mint(100),
                process_id: 1,
                inputs,
                outputs: vec![TransformOutputSpec {
                    unit: RemainsUnitId::mint(3),
                    form: RemainsForm::Cremated,
                    tag: tag(3),
                    destination_digest: Some(destination()),
                }],
                act_ref: Digest32::blake3(b"synthetic-transformation-act"),
                at,
            },
            Self::Reunite => CustodyEvent::ReuniteUnits {
                event_id: LineageEventId::mint(100),
                inputs,
                output: RemainsUnitId::mint(3),
                output_tag: tag(3),
                act_ref: Digest32::blake3(b"synthetic-reunion-act"),
                at,
            },
        }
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
            .expect("valid synthetic event must apply");
        self.events.push(payload);
    }

    fn record(&mut self, event: CustodyEvent) {
        self.apply(RegisterPayload::Custody(event));
    }

    fn open_case(&mut self, provider_case: ProviderCaseId) {
        self.apply(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case,
            site: SiteId::mint(1),
            decedent: decedent(),
            channel: CaseChannel::AtNeed,
            authorizing_role: role("authorizing_agent"),
            opened_at: time(0),
        }));
    }

    fn verify(&mut self, id: u64, hour: i64) {
        self.record(identity_scan(id, time(hour)));
    }

    fn refused(&mut self, event: CustodyEvent, expected_code: u16) {
        let before = self.state.clone();
        let payload = RegisterPayload::Custody(event);
        let typed = self
            .state
            .apply_payload(&payload, &mut NoopRegisterTraceSink)
            .unwrap_err();
        assert_eq!(self.state, before);
        let refusal = self
            .state
            .apply_canonical_bytes(
                payload.cell_kind(),
                &payload.to_canonical_bytes(),
                &mut self.trace,
            )
            .expect_err("unsafe lineage event must refuse");
        assert_eq!(typed, refusal);
        assert_eq!(refusal.code(), expected_code);
        assert_eq!(refusal.exit_code(), 3);
        assert_eq!(self.state, before, "no input, event id or edge may change");
        assert_eq!(self.state.state_digest(), before.state_digest());
        assert_eq!(self.state.state_digest_v2(), before.state_digest_v2());
        assert_eq!(
            self.trace.events.last().unwrap().refusal_code,
            Some(expected_code)
        );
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
                typed
                    .apply_payload(event, &mut NoopRegisterTraceSink)
                    .unwrap(),
                digest
            );
        }
        assert_eq!(typed, replay);
        assert_eq!(replay, self.state);
        assert_eq!(replay.state_digest(), self.state.state_digest());
        assert_eq!(replay.state_digest_v2(), self.state.state_digest_v2());
    }
}

fn open_hold(unit: u64, id: u64, kind: DiscrepancyKind) -> CustodyEvent {
    CustodyEvent::OpenDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(id),
        kind,
        unit: RemainsUnitId::mint(unit),
        at: time(7),
    }
}

fn close_hold(unit: u64, id: u64, hour: i64) -> CustodyEvent {
    CustodyEvent::CloseDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(id),
        unit: RemainsUnitId::mint(unit),
        restored_holder: None,
        restored_location: None,
        act_ref: Digest32::blake3(&id.to_le_bytes()),
        at: time(hour),
    }
}

fn irreversible_steps_at_hour_ten() -> [CustodyEvent; 7] {
    [
        release(1, 10),
        CustodyEvent::InterUnit {
            unit: RemainsUnitId::mint(1),
            space: SpaceId::new(SiteId::mint(1), SectionId::mint(1), 42),
            tag: tag(1),
            holding_limit_hours: 24,
            release_act_ref: Digest32::blake3(b"synthetic-interment"),
            at: time(10),
        },
        CustodyEvent::SplitUnit {
            event_id: LineageEventId::mint(100),
            parent: RemainsUnitId::mint(1),
            children: [11, 12]
                .map(|id| SplitChildSpec {
                    unit: RemainsUnitId::mint(id),
                    tag: tag(id),
                    destination_digest: destination(),
                })
                .to_vec(),
            act_ref: Digest32::blake3(b"synthetic-division"),
            at: time(10),
        },
        Operation::Transform.event([1, 2]),
        Operation::Transform.event([2, 1]),
        Operation::Reunite.event([1, 2]),
        Operation::Reunite.event([2, 1]),
    ]
}

#[test]
fn irreversible_steps_require_every_case_discrepancy_to_clear() {
    let mut base = two_inputs(case(1), RemainsForm::Cremated, None);
    base.record(intake(4, case(1), RemainsForm::Cremated, None, 5));
    base.verify(1, 6);
    base.verify(2, 6);
    let steps = irreversible_steps_at_hour_ten();
    for (kind, code) in [
        (DiscrepancyKind::IdentityMismatch, 129),
        (DiscrepancyKind::UnilateralLeg, 129),
        (DiscrepancyKind::RestoreGap, 129),
        (DiscrepancyKind::UnrecordedTransfer, 124),
        (DiscrepancyKind::ClockBreach, 124),
        (DiscrepancyKind::StorageExcursion, 124),
        (DiscrepancyKind::RecipientMismatch, 124),
    ] {
        for unit in [1, 4] {
            let mut blocked = base.fork();
            blocked.record(open_hold(unit, 20, kind));
            let expected = if unit == 1 && kind == DiscrepancyKind::RestoreGap {
                127 // The input itself is CustodyUnknown.
            } else {
                code
            };
            for step in &steps {
                let mut scenario = blocked.fork();
                scenario.refused(step.clone(), expected);
                scenario.record(close_hold(unit, 20, 8));
                scenario.record(step.clone());
                scenario.replay_matches();
            }
        }
    }
}

#[test]
fn objection_resolution_is_chronological_and_subject_bound() {
    let mut scenario = two_inputs(case(2), RemainsForm::Cremated, None);
    scenario.verify(1, 6);
    scenario.verify(2, 6);
    let open = |id, provider, at| CustodyEvent::OpenObjection {
        objection_id: ObjectionId::mint(id),
        provider_case: case(provider),
        at,
    };
    let resolve = |id: u64, provider, at| CustodyEvent::ResolveObjection {
        objection_id: ObjectionId::mint(id),
        provider_case: case(provider),
        act_ref: Digest32::blake3(&id.to_le_bytes()),
        at,
    };
    let start = time(7);
    let early = DcInstant::from_micros(start.as_micros() - 1);
    let mut earlier_start = scenario.fork();
    earlier_start.record(open(21, 1, early));
    scenario.record(open(21, 1, start));
    assert_ne!(
        scenario.state.state_digest(),
        earlier_start.state.state_digest()
    );
    scenario.refused(open(21, 1, early), 120);
    scenario.refused(open(21, 2, start), 120);
    scenario.refused(resolve(21, 2, start), 120);
    scenario.refused(resolve(21, 1, early), 120);
    scenario.refused(release(1, 6), 128);
    scenario.refused(release(1, 500), 128);
    scenario.record(open(22, 1, start));
    scenario.record(resolve(21, 1, start));
    assert_eq!(
        scenario.state.open_objection(case(1)),
        Some(ObjectionId::mint(22))
    );
    scenario.refused(resolve(21, 1, start), 120);
    scenario.refused(open(21, 1, time(8)), 120);
    scenario.refused(open(21, 2, time(8)), 120);
    scenario.refused(release(1, 10), 128);
    scenario.record(release(2, 10));
    let mut later = scenario.fork();
    later.record(resolve(22, 1, time(11)));
    let mut alternate = scenario.fork();
    alternate.record(CustodyEvent::ResolveObjection {
        objection_id: ObjectionId::mint(22),
        provider_case: case(1),
        act_ref: Digest32::blake3(b"alternate-resolution"),
        at: time(10),
    });
    scenario.record(resolve(22, 1, time(10)));
    assert_ne!(scenario.state.state_digest(), later.state.state_digest());
    assert_ne!(
        scenario.state.state_digest(),
        alternate.state.state_digest()
    );
    alternate.replay_matches();
    assert_eq!(scenario.state.open_objection(case(1)), None);
    later.refused(release(1, 7), 128);
    later.refused(release(1, 10), 128);
    later.record(release(1, 11));
    scenario.record(release(1, 10));
    scenario.replay_matches();
    later.replay_matches();
}

#[test]
fn later_clearance_never_licenses_an_act_inside_a_hold() {
    let mut base = two_inputs(case(1), RemainsForm::Cremated, None);
    base.record(intake(4, case(1), RemainsForm::Cremated, None, 5));
    base.verify(1, 6);
    let after = DcInstant::from_micros(time(10).as_micros() + 1);
    for (kind, code) in [
        (None, 128),
        (Some(DiscrepancyKind::IdentityMismatch), 129),
        (Some(DiscrepancyKind::StorageExcursion), 124),
    ] {
        let mut opened = base.fork();
        opened.record(match kind {
            None => CustodyEvent::OpenObjection {
                objection_id: ObjectionId::mint(30),
                provider_case: case(1),
                at: time(7),
            },
            Some(k) => open_hold(4, 30, k),
        });
        let cleared = |at| {
            let mut trial = opened.fork();
            trial.record(match kind {
                None => CustodyEvent::ResolveObjection {
                    objection_id: ObjectionId::mint(30),
                    provider_case: case(1),
                    act_ref: Digest32::blake3(b"synthetic-resolution"),
                    at,
                },
                Some(_) => CustodyEvent::CloseDiscrepancy {
                    discrepancy_id: DiscrepancyId::mint(30),
                    unit: RemainsUnitId::mint(4),
                    restored_holder: None,
                    restored_location: None,
                    act_ref: Digest32::blake3(b"synthetic-closure"),
                    at,
                },
            });
            trial
        };
        let exact = cleared(time(10));
        let mut late = cleared(after);
        assert_ne!(exact.state.state_digest(), late.state.state_digest());
        for step in irreversible_steps_at_hour_ten() {
            late.refused(step.clone(), code);
            let mut allowed = exact.fork();
            allowed.record(step);
            allowed.replay_matches();
        }
        late.record(release(1, 11));
        late.replay_matches();
    }
}

#[test]
fn holds_survive_terminal_siblings_partial_and_backdated_closure() {
    let mut scenario = two_inputs(case(1), RemainsForm::Cremated, None);
    scenario.verify(2, 5);
    scenario.record(release(2, 6));
    scenario.record(open_hold(2, 10, DiscrepancyKind::StorageExcursion));
    scenario.record(open_hold(2, 11, DiscrepancyKind::IdentityMismatch));
    // The sibling hold blocks disposition but still permits gathering evidence.
    scenario.verify(1, 8);
    scenario.record(CustodyEvent::OpenObjection {
        objection_id: ObjectionId::mint(1),
        provider_case: case(1),
        at: time(8),
    });
    scenario.refused(release(1, 10), 128);
    scenario.record(CustodyEvent::ResolveObjection {
        objection_id: ObjectionId::mint(1),
        provider_case: case(1),
        act_ref: Digest32::blake3(b"synthetic-resolution"),
        at: time(9),
    });
    scenario.refused(close_hold(2, 11, 6), 120);
    scenario.refused(close_hold(1, 11, 9), 120);
    let result = scenario.state.apply_payload(
        &RegisterPayload::Custody(release(1, 10)),
        &mut NoopRegisterTraceSink,
    );
    assert_eq!(
        result,
        Err(RegisterRefusal::OpenIdentityDiscrepancy {
            unit: RemainsUnitId::mint(2),
            discrepancy_id: DiscrepancyId::mint(11),
        })
    );
    scenario.record(close_hold(2, 11, 9));
    scenario.refused(release(1, 10), 124);
    scenario.record(close_hold(2, 10, 9));
    scenario.record(release(1, 10));
    scenario.replay_matches();
}

#[test]
fn identical_local_case_ids_and_decedent_keys_do_not_share_holds_across_providers() {
    let mut scenario = two_inputs(case(2), RemainsForm::Cremated, None);
    scenario.record(open_hold(2, 11, DiscrepancyKind::IdentityMismatch));
    scenario.verify(1, 8);
    scenario.record(release(1, 9));
    scenario.refused(release(2, 9), 129);
    scenario.record(close_hold(2, 11, 9));
    scenario.verify(2, 10);
    scenario.record(release(2, 11));
    scenario.replay_matches();
}

fn two_inputs(
    second_case: ProviderCaseId,
    second_form: RemainsForm,
    second_destination: Option<Digest32>,
) -> Scenario {
    let mut scenario = Scenario::default();
    scenario.open_case(case(1));
    if second_case != case(1) {
        scenario.open_case(second_case);
    }
    scenario.record(intake(
        1,
        case(1),
        RemainsForm::Cremated,
        Some(destination()),
        0,
    ));
    scenario.record(intake(2, second_case, second_form, second_destination, 5));
    scenario
}

fn identity_scan(id: u64, at: DcInstant) -> CustodyEvent {
    CustodyEvent::RecordStage2Identity {
        unit: RemainsUnitId::mint(id),
        tag: tag(id),
        act_ref: Digest32::blake3(b"synthetic-stage2-act"),
        at,
    }
}

fn observed(id: u64, token: u64, at: DcInstant) -> CustodyEvent {
    CustodyEvent::RecordObservation {
        unit: RemainsUnitId::mint(id),
        observed_tag: tag(token),
        observed_location: location(1, 1),
        reading_digest: Digest32::blake3(&token.to_le_bytes()),
        at,
    }
}

fn recheck(id: u64, token: u64, evidence: u8, at: DcInstant) -> CustodyEvent {
    CustodyEvent::RecordStage2Identity {
        unit: RemainsUnitId::mint(id),
        tag: tag(token),
        act_ref: Digest32::blake3(&[b'V', evidence]),
        at,
    }
}

#[test]
fn observed_swaps_block_every_irreversible_step_before_any_named_discrepancy() {
    let mut base = two_inputs(case(1), RemainsForm::Cremated, None);
    base.record(intake(4, case(1), RemainsForm::Cremated, None, 5));
    for id in [1, 2, 4] {
        base.verify(id, 6);
    }
    for id in [1, 4] {
        let mut blocked = base.fork();
        let uid = RemainsUnitId::mint(id);
        let before = &base.state.units[&uid];
        blocked.record(observed(id, 99, time(7)));
        blocked.record(observed(id, id, time(8)));
        blocked.record(CustodyEvent::RecordAuthorization {
            unit: uid,
            provider_case: case(1),
            scope_digest: destination(),
            at: time(8),
        });
        let after = &blocked.state.units[&uid];
        assert!(after.requires_tag_recheck());
        assert_eq!(after.custody, before.custody);
        assert_eq!(after.custody_since, before.custody_since);
        assert_eq!(after.tag, before.tag);
        assert_eq!(
            (after.observation_count, after.observation_mismatches),
            (2, 1)
        );
        assert!(blocked.state.discrepancies.is_empty());
        blocked.replay_matches();
        for step in irreversible_steps_at_hour_ten() {
            let mut scenario = blocked.fork();
            scenario.refused(step.clone(), 121);
            scenario.refused(recheck(id, 99, 1, time(9)), 121);
            scenario.record(recheck(id, id, 1, time(9)));
            assert!(!scenario.state.units[&uid].requires_tag_recheck());
            scenario.record(step);
            scenario.replay_matches();
        }
    }
}

#[test]
fn a_fresh_scan_must_cover_the_last_conflict_and_preserve_past_intervals() {
    let mut s = two_inputs(case(1), RemainsForm::Cremated, None);
    s.verify(1, 6);
    s.verify(2, 6);
    let first = time(7);
    let second = time(9);
    let before_second = DcInstant::from_micros(second.as_micros() - 1);
    s.record(observed(2, 91, second));
    s.record(observed(2, 92, first)); // an earlier reading arrives late
    s.record(recheck(2, 2, 1, before_second));
    s.refused(release(1, 10), 121);
    s.record(identity_scan(2, second)); // old act at a new time
    s.refused(release(1, 10), 121);
    s.record(recheck(2, 2, 2, second));
    s.refused(release(1, 7), 121);
    s.refused(release(1, 8), 121);
    let mut at_clearance = s.fork();
    at_clearance.record(release(1, 9));
    at_clearance.replay_matches();

    // Same instant, opposite append order. Neither the previous recheck nor
    // the older scan can discharge a newly received piece of evidence.
    s.record(observed(2, 93, second));
    s.record(recheck(2, 2, 2, second));
    s.refused(release(1, 10), 121);
    s.record(recheck(2, 2, 3, time(11)));
    s.refused(release(1, 9), 121);
    s.record(release(1, 11));
    s.replay_matches();
}

#[test]
fn frozen_scan_summaries_cannot_substitute_for_replaying_the_reader_evidence() {
    let mut held = two_inputs(case(1), RemainsForm::Cremated, None);
    held.verify(1, 6);
    let mut clear = held.fork();
    held.record(recheck(1, 1, 2, time(8)));
    held.record(observed(1, 99, time(8)));
    clear.record(observed(1, 99, time(8)));
    clear.record(recheck(1, 1, 2, time(8)));
    for summary in [
        WorldRegisterProjection::state_digest,
        WorldRegisterProjection::state_digest_v2,
        WorldRegisterProjection::state_digest_v3,
        WorldRegisterProjection::state_digest_v4,
        WorldRegisterProjection::state_digest_v5,
        WorldRegisterProjection::state_digest_v6,
    ] {
        assert_eq!(summary(&held.state), summary(&clear.state));
    }
    assert_eq!(
        held.state.compare_state(&clear.state),
        Err(RegisterCellKind::Custody)
    );
    held.refused(release(1, 8), 121);
    clear.record(release(1, 8));
    held.replay_matches();
    clear.replay_matches();
}

#[test]
fn detection_and_formal_discrepancy_have_independent_clearances() {
    let mut s = two_inputs(case(2), RemainsForm::Cremated, None);
    s.verify(1, 5);
    s.verify(2, 5);
    s.record(observed(1, 2, time(6)));
    s.record(release(2, 6)); // same decedent and local case number, different provider
    s.refused(release(1, 6), 121);
    s.record(open_hold(1, 25, DiscrepancyKind::IdentityMismatch));
    s.refused(release(1, 8), 129);
    s.refused(recheck(1, 1, 3, time(8)), 129);
    s.record(close_hold(1, 25, 9));
    s.refused(recheck(1, 1, 3, time(8)), 129);
    s.refused(release(1, 10), 121);
    s.record(recheck(1, 1, 3, time(9)));
    s.refused(release(1, 6), 121);
    s.refused(release(1, 8), 129);
    s.record(release(1, 9));
    s.replay_matches();
}

#[test]
fn storage_and_container_changes_neither_clear_nor_invent_a_tag_conflict() {
    let mut s = two_inputs(case(1), RemainsForm::Cremated, None);
    let uid = RemainsUnitId::mint(1);
    s.verify(1, 5);
    s.verify(2, 5);
    let replacement = CustodyEvent::ChangeContainer {
        event_id: LineageEventId::mint(25),
        unit: uid,
        from_container: None,
        to_container: 42,
        expected_tag: tag(1),
        new_tag: tag(13),
        act_ref: Digest32::blake3(b"replacement"),
        at: time(8),
    };
    let mut changed = s.fork();
    changed.record(replacement.clone());
    changed.record(observed(1, 1, time(7))); // original binding, reported late
    changed.record(observed(1, 13, time(8)));
    assert!(!changed.state.units[&uid].requires_tag_recheck());
    changed.record(release(2, 10));
    changed.replay_matches();

    let mut retroactive = s.fork();
    retroactive.record(observed(1, 1, time(9)));
    retroactive.record(replacement.clone());
    retroactive.refused(release(2, 10), 121);
    retroactive.record(recheck(1, 13, 1, time(9)));
    retroactive.record(release(2, 10));
    retroactive.replay_matches();

    s.record(observed(1, 99, time(6)));
    s.record(CustodyEvent::MoveStorage {
        unit: uid,
        holder: role("director"),
        tag: tag(1),
        to_location: CustodyLocation {
            refrigerated: true,
            ..location(1, 1)
        },
        holding_limit_hours: 24,
        at: time(7),
    });
    s.record(replacement);
    assert_eq!(s.state.refrigerated_occupancy(SiteId::mint(1)), 1);
    s.refused(release(2, 9), 121);
    s.refused(recheck(1, 1, 1, time(9)), 121);
    s.record(recheck(1, 13, 1, time(9)));
    s.record(release(2, 9));
    s.replay_matches();
}

#[test]
fn custody_v2_distinguishes_origin_and_optional_recipient() {
    let mut digests = std::collections::BTreeSet::new();
    let mut cells = std::collections::BTreeSet::new();
    let mut base = Scenario::default();
    base.open_case(case(1));
    base.record(CustodyEvent::RegisterCoolerCapacity {
        site: SiteId::mint(1),
        rated_bays: 1,
        at: time(0),
    });
    for offset in [0, 1] {
        for recipient in [
            None,
            Some(Digest32::from_bytes([0; 32])),
            Some(destination()),
        ] {
            let mut scenario = base.fork();
            let mut event = intake(1, case(1), RemainsForm::Body, recipient, 10);
            if let CustodyEvent::IntakeUnit { at, location, .. } = &mut event {
                *at = DcInstant::from_micros(at.as_micros() + offset);
                location.refrigerated = true;
            }
            scenario.record(event);
            scenario.replay_matches();
            let state = &scenario.state;
            assert!(digests.insert(state.state_digest_v2().to_hex()));
            assert!(
                cells.insert(
                    state
                        .cell_state_digest_v2(RegisterCellKind::Custody)
                        .to_hex()
                )
            );
            for cell in RegisterCellKind::ALL_FIVE {
                if cell != RegisterCellKind::Custody {
                    assert_eq!(
                        state.cell_state_digest_v2(cell),
                        base.state.cell_state_digest(cell)
                    );
                }
            }
            scenario.verify(1, 11);
            if let Some(dest) = recipient {
                scenario.refused(release_to(1, 12, Digest32::blake3(b"other")), 753);
                scenario.record(release_to(1, 12, dest));
            } else {
                scenario.record(release_to(1, 12, Digest32::blake3(b"other")));
            }
            scenario.replay_matches();
        }
    }
    assert_eq!((digests.len(), cells.len()), (6, 6));
}

#[test]
fn refrigerated_intake_and_return_require_current_unit_evidence() {
    let mut base = Scenario::default();
    base.open_case(case(1));
    base.record(CustodyEvent::RegisterCoolerCapacity {
        site: SiteId::mint(1),
        rated_bays: 2,
        at: time(0),
    });
    let at = time(10);
    let early = DcInstant::from_micros(at.as_micros() - 1);
    let cold = CustodyLocation {
        refrigerated: true,
        ..location(1, 1)
    };
    let unit = RemainsUnitId::mint(2);
    base.record(intake(1, case(1), RemainsForm::Body, None, 1));
    let change = |at| CustodyEvent::ChangeContainer {
        event_id: LineageEventId::mint(101),
        unit,
        from_container: None,
        to_container: 9,
        expected_tag: tag(2),
        new_tag: tag(2),
        act_ref: Digest32::blake3(b"container-change"),
        at,
    };
    let mut admitted = intake(2, case(1), RemainsForm::Body, Some(destination()), 10);
    if let CustodyEvent::IntakeUnit { location, .. } = &mut admitted {
        *location = cold;
    }
    let returned = CustodyEvent::ReturnUnit {
        event_id: LineageEventId::mint(2),
        unit,
        provider_case: case(1),
        decedent: decedent(),
        form: RemainsForm::Part,
        tag: tag(2),
        location: cold,
        holder: role("director"),
        transfer_receipt_digest: Digest32::blake3(b"return-receipt"),
        at,
    };
    for origin in [admitted, returned] {
        let mut scenario = base.fork();
        scenario.record(origin);
        assert_eq!(scenario.state.units[&unit].origin_at, at);
        assert!(matches!(
            scenario.state.units[&unit].custody,
            CustodyState::InCustody {
                ambient_since: None,
                ..
            }
        ));
        scenario.refused(identity_scan(2, time(8)), 124);
        scenario.refused(release(2, 9), 124);
        scenario.refused(identity_scan(2, early), 124);
        scenario.refused(change(early), 120);
        // The sibling existed before the second unit and keeps its own clock.
        scenario.verify(1, 8);
        scenario.record(release(1, 9));
        scenario.record(change(at));
        scenario.record(identity_scan(2, at));
        scenario.record(release(2, 10));
        scenario.replay_matches();
    }
}

#[test]
fn moves_and_handoffs_require_the_current_container_even_when_the_tag_is_retained() {
    let mut base = two_inputs(case(1), RemainsForm::Cremated, None);
    let unit = RemainsUnitId::mint(2);
    let give = |at| CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(20),
        occurrence: OccurrenceId::mint(20),
        unit,
        from_holder: role("director"),
        to_holder: role("other_director"),
        tag: tag(2),
        from_location: location(1, 1),
        countersign_by: time(9),
        at,
    };
    let relocate = |at| CustodyEvent::MoveStorage {
        unit,
        holder: role("director"),
        tag: tag(2),
        to_location: location(1, 2),
        holding_limit_hours: 24,
        at,
    };
    for at in [time(5), time(6)] {
        let early = DcInstant::from_micros(at.as_micros() - 1);
        if at == time(6) {
            base.record(CustodyEvent::ChangeContainer {
                event_id: LineageEventId::mint(102),
                unit,
                from_container: None,
                to_container: 9,
                expected_tag: tag(2),
                new_tag: tag(2),
                act_ref: Digest32::blake3(b"container-change"),
                at,
            });
        }
        let mut moved = base.fork();
        moved.refused(relocate(early), 120);
        moved.record(relocate(at));
        moved.replay_matches();
        let mut transferred = base.fork();
        transferred.refused(give(early), 126);
        transferred.record(give(at));
        transferred.record(CustodyEvent::RecordReceiveLeg {
            leg_id: CustodyLegId::mint(21),
            occurrence: OccurrenceId::mint(20),
            unit,
            receiver_holder: role("other_director"),
            tag: tag(2),
            to_location: location(1, 1),
            at,
        });
        transferred.replay_matches();
    }
}

#[test]
fn division_requires_its_own_parent_scan_on_the_current_container_by_the_exact_instant() {
    let mut base = two_inputs(case(1), RemainsForm::Cremated, None);
    let parent = RemainsUnitId::mint(1);
    let at = time(9);
    let early = DcInstant::from_micros(at.as_micros() - 1);
    let children = [3, 4].map(|id| SplitChildSpec {
        unit: RemainsUnitId::mint(id),
        tag: tag(id),
        destination_digest: Digest32::blake3(&id.to_le_bytes()),
    });
    let split = |at| CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(41),
        parent,
        children: children.to_vec(),
        act_ref: Digest32::blake3(b"sim-authorized-division"),
        at,
    };
    base.verify(2, 6);
    base.record(observed(1, 1, time(7)));
    base.record(CustodyEvent::RecordAuthorization {
        unit: parent,
        provider_case: case(1),
        scope_digest: destination(),
        at: time(8),
    });
    base.refused(split(at), 124);
    base.refused(recheck(1, 2, 1, at), 121);
    base.refused(split(at), 124);
    base.record(recheck(1, 1, 2, at));
    base.refused(split(early), 124);
    // A second, later check must not displace the first qualifying one.
    base.record(recheck(1, 1, 3, time(10)));
    let mut repacked = base.fork();
    repacked.record(CustodyEvent::ChangeContainer {
        event_id: LineageEventId::mint(40),
        unit: parent,
        from_container: None,
        to_container: 42,
        expected_tag: tag(1),
        new_tag: tag(1),
        act_ref: Digest32::blake3(b"new-container"),
        at,
    });
    repacked.refused(split(at), 124);
    repacked.refused(recheck(1, 1, 4, early), 124);
    repacked.record(recheck(1, 1, 5, at));
    for mut scenario in [base, repacked] {
        scenario.record(split(at));
        assert!(matches!(
            scenario.state.units[&parent].custody,
            CustodyState::Consumed { by } if by == LineageEventId::mint(41)
        ));
        for child in children {
            let unit = &scenario.state.units[&child.unit];
            assert_eq!(unit.destination_digest, Some(child.destination_digest));
            assert!(!unit.stage2_verified);
            assert!(scenario.state.lineage_reaches(parent, child.unit));
            scenario.refused(
                release_to(child.unit.as_u64(), 10, child.destination_digest),
                124,
            );
        }
        scenario.replay_matches();
    }
}

#[test]
fn lineage_waits_for_each_input_and_starts_a_fresh_identity_clock() {
    let base = two_inputs(case(1), RemainsForm::Cremated, None);
    let at = time(5);
    let early = DcInstant::from_micros(at.as_micros() - 1);
    let split = |at| CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(100),
        parent: RemainsUnitId::mint(2),
        children: vec![SplitChildSpec {
            unit: RemainsUnitId::mint(3),
            tag: tag(3),
            destination_digest: destination(),
        }],
        act_ref: Digest32::blake3(b"synthetic-division-act"),
        at,
    };
    let mut trials = vec![(split(early), split(at))];
    for operation in [Operation::Transform, Operation::Reunite] {
        for order in [[1, 2], [2, 1]] {
            trials.push((
                operation.event_at(order, early),
                operation.event_at(order, at),
            ));
        }
    }
    for (premature, timely) in trials {
        let mut held = base.fork();
        held.record(CustodyEvent::OpenObjection {
            objection_id: ObjectionId::mint(1),
            provider_case: case(1),
            at: time(3),
        });
        held.refused(premature.clone(), 128);
        let mut scenario = base.fork();
        scenario.refused(premature, 754);
        if matches!(timely, CustodyEvent::SplitUnit { .. }) {
            scenario.refused(timely.clone(), 124);
            scenario.record(identity_scan(2, at));
        }
        scenario.record(timely);
        assert_eq!(scenario.state.units[&RemainsUnitId::mint(3)].origin_at, at);
        scenario.refused(identity_scan(3, early), 124);
        scenario.record(identity_scan(3, at));
        scenario.record(release(3, 5));
        scenario.replay_matches();
    }
    for (from, to) in [(1, 2), (2, 1)] {
        let link = |at| CustodyEvent::RecordLineageEdge {
            event_id: LineageEventId::mint(101),
            parent: RemainsUnitId::mint(from),
            child: RemainsUnitId::mint(to),
            act_ref: Digest32::blake3(b"synthetic-link"),
            at,
        };
        let mut scenario = base.fork();
        scenario.refused(link(early), 754);
        scenario.record(link(at));
        scenario.replay_matches();
    }

    // An input can already exist while its current container does not.
    let mut replaced = base.fork();
    replaced.record(CustodyEvent::ChangeContainer {
        event_id: LineageEventId::mint(102),
        unit: RemainsUnitId::mint(1),
        from_container: None,
        to_container: 9,
        expected_tag: tag(1),
        new_tag: tag(1),
        act_ref: Digest32::blake3(b"container-change"),
        at: time(6),
    });
    replaced.refused(Operation::Transform.event_at([2, 1], at), 754);
    replaced.record(Operation::Transform.event_at([2, 1], time(6)));
    replaced.replay_matches();
}

#[test]
fn consumed_lineage_ids_distinguish_identical_units_and_edges() {
    let base = two_inputs(case(1), RemainsForm::Part, None);
    let event = |id, link| {
        let event_id = LineageEventId::mint(id);
        if link {
            CustodyEvent::RecordLineageEdge {
                event_id,
                parent: RemainsUnitId::mint(1),
                child: RemainsUnitId::mint(2),
                act_ref: Digest32::blake3(b"lineage-link"),
                at: time(7),
            }
        } else {
            CustodyEvent::ChangeContainer {
                event_id,
                unit: RemainsUnitId::mint(1),
                from_container: None,
                to_container: 9,
                expected_tag: tag(1),
                new_tag: tag(1),
                act_ref: Digest32::blake3(b"container-change"),
                at: time(7),
            }
        }
    };
    for link in [true, false] {
        let mut left = base.fork();
        let mut right = base.fork();
        left.record(event(101, link));
        right.record(event(102, link));
        assert_eq!(left.state.units, right.state.units);
        assert_eq!(left.state.lineage_children, right.state.lineage_children);
        assert_eq!(left.state.applied_per_cell, right.state.applied_per_cell);
        for cell in RegisterCellKind::ALL_FIVE {
            assert_eq!(
                left.state.cell_state_digest(cell) != right.state.cell_state_digest(cell),
                cell == RegisterCellKind::Custody
            );
        }
        assert_ne!(left.state.state_digest(), right.state.state_digest());
        assert_ne!(left.state.state_digest_v2(), right.state.state_digest_v2());
        left.replay_matches();
        right.replay_matches();
        // One and the same next operation has a different answer. Correcting
        // the ID on retry leaves both histories with the same spent set.
        left.refused(event(101, !link), 754);
        right.record(event(101, !link));
        left.record(event(102, !link));
        assert_eq!(left.state, right.state);
        assert_eq!(left.state.state_digest(), right.state.state_digest());
        assert_eq!(left.state.state_digest_v2(), right.state.state_digest_v2());
        left.replay_matches();
        right.replay_matches();
    }
}

#[test]
fn recorded_edges_preserve_decedent_identity_and_allow_a_corrected_retry() {
    // Two provider episodes for one decedent and another decedent at provider 1.
    let mut scenario = two_inputs(case(2), RemainsForm::Part, None);
    let unrelated = TenantDecedentKey::derive_from_salt_and_nonce(&[0x31; 32], &[0x45; 32]);
    let foreign_case = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(2));
    scenario.apply(RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: foreign_case,
        site: SiteId::mint(1),
        decedent: unrelated,
        channel: CaseChannel::AtNeed,
        authorizing_role: role("authorizing_agent"),
        opened_at: time(0),
    }));
    scenario.record(CustodyEvent::ReturnUnit {
        event_id: LineageEventId::mint(3),
        unit: RemainsUnitId::mint(3),
        provider_case: foreign_case,
        decedent: unrelated,
        form: RemainsForm::Part,
        tag: tag(3),
        location: location(1, 1),
        holder: role("director"),
        transfer_receipt_digest: Digest32::blake3(b"return-receipt"),
        at: time(6),
    });
    scenario.record(intake(4, case(2), RemainsForm::Part, None, 6));
    let edge = |id, from, to| CustodyEvent::RecordLineageEdge {
        event_id: LineageEventId::mint(id),
        parent: RemainsUnitId::mint(from),
        child: RemainsUnitId::mint(to),
        act_ref: Digest32::blake3(b"lineage-link"),
        at: time(7),
    };
    for (from, to) in [(1, 3), (3, 1), (2, 3), (3, 2)] {
        scenario.refused(edge(101, from, to), 752);
    }
    for (from, to) in [(1, 99), (99, 1), (2, 2)] {
        scenario.refused(edge(101, from, to), 754);
    }
    let units = scenario.state.units.clone();
    scenario.record(edge(101, 1, 2));
    scenario.refused(edge(101, 2, 4), 754);
    scenario.record(edge(102, 2, 4));
    scenario.refused(edge(103, 4, 1), 754);
    scenario.refused(edge(103, 4, 3), 752);
    let linked = |a, b| {
        scenario
            .state
            .lineage_reaches(RemainsUnitId::mint(a), RemainsUnitId::mint(b))
    };
    assert!(linked(1, 4));
    for id in [1, 2, 4] {
        assert!(!linked(3, id) && !linked(id, 3));
    }
    assert_eq!(scenario.state.units, units);
    scenario.replay_matches();
}

#[test]
fn split_then_reunion_requires_identity_verification_for_each_new_unit() {
    let mut original = Scenario::default();
    original.open_case(case(1));
    original.record(intake(
        1,
        case(1),
        RemainsForm::Cremated,
        Some(destination()),
        0,
    ));
    original.verify(1, 1);
    original.record(CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(10),
        parent: RemainsUnitId::mint(1),
        children: [11, 12]
            .into_iter()
            .map(|id| SplitChildSpec {
                unit: RemainsUnitId::mint(id),
                tag: tag(id),
                destination_digest: destination(),
            })
            .collect(),
        act_ref: Digest32::blake3(b"synthetic-division-act"),
        at: time(2),
    });
    for id in [11, 12] {
        assert!(!original.state.units[&RemainsUnitId::mint(id)].stage2_verified);
        original.refused(release(id, 3), 124);
        original.verify(id, 3);
    }

    let mut completed = Vec::new();
    for order in [[11, 12], [12, 11]] {
        let mut scenario = original.fork();
        scenario.record(Operation::Reunite.event(order));
        let output = &scenario.state.units[&RemainsUnitId::mint(3)];
        assert!(!output.stage2_verified);
        assert_eq!(output.destination_digest, Some(destination()));
        assert!(matches!(
            output.custody,
            CustodyState::InCustody { ambient_since: Some(since), .. } if since == time(0)
        ));
        for id in [1, 11, 12] {
            assert!(matches!(
                scenario.state.units[&RemainsUnitId::mint(id)].custody,
                CustodyState::Consumed { .. }
            ));
        }
        scenario.refused(release(3, 11), 124);
        scenario.verify(3, 11);
        scenario.record(release(3, 12));
        assert!(matches!(
            scenario.state.units[&RemainsUnitId::mint(3)].custody,
            CustodyState::Released { .. }
        ));
        scenario.replay_matches();
        completed.push(scenario.state);
    }
    assert_eq!(completed[0], completed[1]);
    assert_eq!(completed[0].state_digest(), completed[1].state_digest());
}

#[test]
fn every_input_identity_discrepancy_blocks_lineage_until_reconciled() {
    for operation in [Operation::Transform, Operation::Reunite] {
        for blocked in [1, 2] {
            for order in [[1, 2], [2, 1]] {
                let mut scenario = two_inputs(case(1), RemainsForm::Cremated, None);
                scenario.record(CustodyEvent::OpenDiscrepancy {
                    discrepancy_id: DiscrepancyId::mint(20),
                    kind: DiscrepancyKind::IdentityMismatch,
                    unit: RemainsUnitId::mint(blocked),
                    at: time(6),
                });
                scenario.refused(operation.event(order), 129);
                scenario.record(CustodyEvent::CloseDiscrepancy {
                    discrepancy_id: DiscrepancyId::mint(20),
                    unit: RemainsUnitId::mint(blocked),
                    restored_holder: None,
                    restored_location: None,
                    act_ref: Digest32::blake3(b"synthetic-identity-reconciliation"),
                    at: time(7),
                });
                // A refused operation did not consume its event id or any input.
                scenario.record(operation.event(order));
                scenario.replay_matches();
            }
        }
    }
}

#[test]
fn open_objection_blocks_lineage_until_its_performed_resolution() {
    for operation in [Operation::Transform, Operation::Reunite] {
        let mut scenario = two_inputs(case(1), RemainsForm::Cremated, None);
        scenario.record(CustodyEvent::OpenObjection {
            objection_id: ObjectionId::mint(20),
            provider_case: case(1),
            at: time(6),
        });
        scenario.refused(operation.event([1, 2]), 128);
        scenario.refused(operation.event([2, 1]), 128);
        scenario.record(CustodyEvent::ResolveObjection {
            objection_id: ObjectionId::mint(20),
            provider_case: case(1),
            act_ref: Digest32::blake3(b"synthetic-objection-resolution"),
            at: time(7),
        });
        scenario.record(operation.event([1, 2]));
        scenario.replay_matches();
    }
}

#[test]
fn lineage_cannot_move_units_between_provider_episodes_sites_or_bays() {
    for operation in [Operation::Transform, Operation::Reunite] {
        let mut different_case = two_inputs(case(2), RemainsForm::Cremated, None);
        for order in [[1, 2], [2, 1]] {
            different_case.refused(operation.event(order), 120);
        }
        different_case.replay_matches();
        for to_location in [location(2, 1), location(1, 2)] {
            let mut different_place = two_inputs(case(1), RemainsForm::Cremated, None);
            different_place.record(CustodyEvent::MoveStorage {
                unit: RemainsUnitId::mint(2),
                holder: role("director"),
                tag: tag(2),
                to_location,
                holding_limit_hours: 24,
                at: time(6),
            });
            for order in [[1, 2], [2, 1]] {
                different_place.refused(operation.event(order), 126);
            }
            different_place.replay_matches();
        }
    }
}

#[test]
fn lineage_cannot_consume_an_open_transfer_or_bypass_a_different_holder() {
    for operation in [Operation::Transform, Operation::Reunite] {
        let mut scenario = two_inputs(case(1), RemainsForm::Cremated, None);
        scenario.record(CustodyEvent::RecordGiveLeg {
            leg_id: CustodyLegId::mint(20),
            occurrence: OccurrenceId::mint(20),
            unit: RemainsUnitId::mint(2),
            from_holder: role("director"),
            to_holder: role("other_director"),
            tag: tag(2),
            from_location: location(1, 1),
            countersign_by: time(9),
            at: time(6),
        });
        scenario.refused(operation.event([1, 2]), 126);
        scenario.record(CustodyEvent::RecordReceiveLeg {
            leg_id: CustodyLegId::mint(21),
            occurrence: OccurrenceId::mint(20),
            unit: RemainsUnitId::mint(2),
            receiver_holder: role("other_director"),
            tag: tag(2),
            to_location: location(1, 1),
            at: time(7),
        });
        for order in [[1, 2], [2, 1]] {
            scenario.refused(operation.event(order), 126);
        }
        scenario.replay_matches();
    }
}

#[test]
fn lineage_preserves_the_oldest_clock_and_output_constraints_in_either_input_order() {
    for operation in [Operation::Transform, Operation::Reunite] {
        let mut original = two_inputs(case(1), RemainsForm::Cremated, None);
        original.verify(1, 6);
        original.verify(2, 6);
        let mut completed = Vec::new();
        for order in [[1, 2], [2, 1]] {
            let mut scenario = original.fork();
            scenario.record(operation.event(order));
            let output = &scenario.state.units[&RemainsUnitId::mint(3)];
            assert!(!output.stage2_verified);
            assert_eq!(output.destination_digest, Some(destination()));
            assert!(matches!(
                output.custody,
                CustodyState::InCustody { ambient_since: Some(since), .. } if since == time(0)
            ));
            scenario.refused(release(3, 11), 124);
            scenario.verify(3, 11);
            // Hour 26 exceeds the oldest input's 24-hour limit, but not the younger
            // input's hour-29 limit. Choosing the first input must not hide this breach.
            scenario.refused(release(3, 26), 122);
            scenario.replay_matches();
            completed.push(scenario.state);
        }
        assert_eq!(completed[0], completed[1]);
        assert_eq!(completed[0].state_digest(), completed[1].state_digest());
        assert_eq!(
            completed[0].state_digest_v2(),
            completed[1].state_digest_v2()
        );
    }
}

fn transform_two(order: [u64; 2], recipients: [Option<Digest32>; 2]) -> CustodyEvent {
    CustodyEvent::TransformUnit {
        event_id: LineageEventId::mint(100),
        process_id: 1,
        inputs: order.map(RemainsUnitId::mint).to_vec(),
        outputs: [3, 4]
            .into_iter()
            .zip(recipients)
            .map(|(id, recipient)| TransformOutputSpec {
                unit: RemainsUnitId::mint(id),
                form: RemainsForm::Cremated,
                tag: tag(id),
                destination_digest: recipient,
            })
            .collect(),
        act_ref: Digest32::blake3(b"synthetic-transform"),
        at: time(2),
    }
}

#[test]
fn transform_preserves_every_input_constraint_on_every_output() {
    let a = destination();
    let b = Digest32::blake3(b"synthetic-recipient-b");
    let choices = [None, Some(a), Some(b)];
    let pairs: Vec<_> = choices
        .into_iter()
        .flat_map(|x| choices.map(|y| [x, y]))
        .collect();
    let mut accepted = 0;
    let mut refused = 0;
    for &[left, right] in &pairs {
        let mut base = Scenario::default();
        base.open_case(case(1));
        base.record(intake(1, case(1), RemainsForm::Part, left, 0));
        base.record(intake(2, case(1), RemainsForm::Part, right, 1));
        let bound_a = [left, right].contains(&Some(a));
        let bound_b = [left, right].contains(&Some(b));
        for &proposed in &pairs {
            let conflict = (bound_a && bound_b)
                || (bound_a && proposed.contains(&Some(b)))
                || (bound_b && proposed.contains(&Some(a)));
            for order in [[1, 2], [2, 1]] {
                let mut scenario = base.fork();
                if conflict {
                    scenario.refused(transform_two(order, proposed), 753);
                    refused += 1;
                    if bound_a && bound_b {
                        // No retry can combine both recipients in a single process.
                        scenario.replay_matches();
                        continue;
                    }
                    // The bad output did not consume either input or the event ID.
                    scenario.record(transform_two(order, [None, None]));
                } else {
                    scenario.record(transform_two(order, proposed));
                    accepted += 1;
                }
                for (id, proposed_recipient) in [3, 4].into_iter().zip(proposed) {
                    let expected = if bound_a {
                        Some(a)
                    } else if bound_b {
                        Some(b)
                    } else {
                        proposed_recipient
                    };
                    let unit = &scenario.state.units[&RemainsUnitId::mint(id)];
                    assert_eq!(unit.destination_digest, expected);
                    assert!(!unit.stage2_verified);
                }
                scenario.replay_matches();
            }
        }
    }
    // Per order: 9 choices for two unbound inputs plus 6 compatible
    // nonempty input pairs with 4 valid output pairs each.
    assert_eq!((accepted, refused), (66, 96));
}

#[test]
fn transformed_split_children_cannot_swap_recipients_after_fresh_scans() {
    let a = destination();
    let b = Digest32::blake3(b"synthetic-recipient-b");
    let mut scenario = Scenario::default();
    scenario.open_case(case(1));
    scenario.record(intake(1, case(1), RemainsForm::Part, None, 0));
    let division = CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(10),
        parent: RemainsUnitId::mint(1),
        children: [(2, a), (3, b)]
            .map(|(id, destination_digest)| SplitChildSpec {
                unit: RemainsUnitId::mint(id),
                tag: tag(id),
                destination_digest,
            })
            .to_vec(),
        act_ref: Digest32::blake3(b"synthetic-division"),
        at: time(1),
    };
    scenario.refused(division.clone(), 124);
    scenario.verify(1, 1);
    scenario.record(division);
    for input in [2, 3] {
        scenario.verify(input, 2);
    }
    for (input, output) in [(2, 4), (3, 5)] {
        scenario.record(CustodyEvent::TransformUnit {
            event_id: LineageEventId::mint(10 + input),
            process_id: input,
            inputs: vec![RemainsUnitId::mint(input)],
            outputs: vec![TransformOutputSpec {
                unit: RemainsUnitId::mint(output),
                form: RemainsForm::Cremated,
                tag: tag(output),
                destination_digest: None,
            }],
            act_ref: Digest32::blake3(&input.to_le_bytes()),
            at: time(3),
        });
    }
    for (output, correct) in [(4, a), (5, b)] {
        scenario.refused(release_to(output, 4, correct), 124);
        scenario.verify(output, 4);
    }
    for (output, correct, wrong) in [(4, a, b), (5, b, a)] {
        scenario.refused(release_to(output, 5, wrong), 753);
        scenario.record(release_to(output, 5, correct));
        assert!(matches!(
            scenario.state.units[&RemainsUnitId::mint(output)].custody,
            CustodyState::Released { destination_digest, .. } if destination_digest == correct
        ));
    }
    scenario.replay_matches();
}

#[test]
fn reunion_refuses_conflicting_recipients_and_mixed_forms_atomically() {
    for (form, recipient, refusal) in [
        (
            RemainsForm::Cremated,
            Digest32::blake3(b"synthetic-recipient-b"),
            753,
        ),
        (RemainsForm::Hydrolyzed, destination(), 248),
    ] {
        let mut scenario = two_inputs(case(1), form, Some(recipient));
        scenario.refused(Operation::Reunite.event([1, 2]), refusal);
        scenario.refused(Operation::Reunite.event([2, 1]), refusal);
        scenario.replay_matches();
    }
}

#[test]
fn refrigerated_inputs_keep_their_clock_discharged_after_lineage() {
    for operation in [Operation::Transform, Operation::Reunite] {
        let mut scenario = two_inputs(case(1), RemainsForm::Cremated, None);
        scenario.record(CustodyEvent::RegisterCoolerCapacity {
            site: SiteId::mint(1),
            rated_bays: 2,
            at: time(6),
        });
        for id in [1, 2] {
            scenario.record(CustodyEvent::MoveStorage {
                unit: RemainsUnitId::mint(id),
                holder: role("director"),
                tag: tag(id),
                to_location: CustodyLocation {
                    refrigerated: true,
                    ..location(1, 1)
                },
                holding_limit_hours: 24,
                at: time(6),
            });
        }
        scenario.record(operation.event([2, 1]));
        assert!(matches!(
            scenario.state.units[&RemainsUnitId::mint(3)].custody,
            CustodyState::InCustody { ambient_since: None, .. }
        ));
        assert_eq!(scenario.state.refrigerated_occupancy(SiteId::mint(1)), 1);
        scenario.replay_matches();
    }
}
