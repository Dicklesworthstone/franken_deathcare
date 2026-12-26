//! Custody recovery preserves occupancy, last attested evidence and terminal lineage
//! (`INV-CUST-1`, `INV-CUST-9`, `INV-CUST-13`, `G-HOLD`). Every event traverses the
//! canonical register decoder, and accepted histories rebuild the same projection.

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CustodyLegId, Digest32, DiscrepancyId, OccurrenceId, OperatorId, RemainsUnitId,
    ResourceId, RoleId, SectionId, SiteId, SpaceId, TagDigest, TenantDecedentKey,
};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    CaseChannel, CaseEvent, CustodyEvent, CustodyLocation, CustodyState, DiscrepancyKind,
    LineageEventId, NoopRegisterTraceSink, ProviderCaseId, RegisterPayload, RemainsForm,
    SplitChildSpec, VecRegisterTraceSink, WorldRegisterProjection,
};

fn time(hours: i64) -> DcInstant {
    DcInstant::from_micros(hours * 3_600_000_000)
}

fn role(name: &str) -> RoleId {
    RoleId::mint(name).expect("valid role slug")
}

fn tag(id: u64) -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(&id.to_le_bytes()))
}

fn decedent(id: u64) -> TenantDecedentKey {
    TenantDecedentKey::derive_from_salt_and_nonce(
        &[0x31; 32],
        Digest32::blake3(&id.to_le_bytes()).as_bytes(),
    )
}

fn location(site: u64, refrigerated: bool) -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(site),
        bay: ResourceId::mint(site),
        refrigerated,
    }
}

fn provider_case(id: u64) -> ProviderCaseId {
    ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(id))
}

fn intake_event(id: u64, location: CustodyLocation) -> CustodyEvent {
    CustodyEvent::IntakeUnit {
        event_id: LineageEventId::mint(id),
        unit: RemainsUnitId::mint(id),
        provider_case: provider_case(id),
        decedent: decedent(id),
        form: RemainsForm::Body,
        tag: tag(id),
        location,
        holder: role("director"),
        destination_digest: None,
        stage1_act_ref: Digest32::blake3(b"synthetic-stage1-act"),
        at: time(0),
    }
}

fn close_event(id: u64, discrepancy: u64) -> CustodyEvent {
    CustodyEvent::CloseDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(discrepancy),
        unit: RemainsUnitId::mint(id),
        restored_holder: None,
        restored_location: None,
        act_ref: Digest32::blake3(b"synthetic-discrepancy-closed-act"),
        at: time(5),
    }
}

#[derive(Default)]
struct Fixture {
    projection: WorldRegisterProjection,
    events: Vec<RegisterPayload>,
    trace: VecRegisterTraceSink,
}

impl Fixture {
    fn apply(&mut self, payload: RegisterPayload) {
        let bytes = payload.to_canonical_bytes();
        assert_eq!(RegisterPayload::decode_canonical(&bytes).unwrap(), payload);
        self.projection
            .apply_canonical_bytes(payload.cell_kind(), &bytes, &mut self.trace)
            .expect("valid canonical register event");
        self.events.push(payload);
    }

    fn record(&mut self, event: CustodyEvent) {
        self.apply(RegisterPayload::Custody(event));
    }

    fn cooler(&mut self, site: u64) {
        self.record(CustodyEvent::RegisterCoolerCapacity {
            site: SiteId::mint(site),
            rated_bays: 1,
            at: time(0),
        });
    }

    fn open_case(&mut self, id: u64, site: SiteId) {
        self.apply(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: provider_case(id),
            site,
            decedent: decedent(id),
            channel: CaseChannel::AtNeed,
            authorizing_role: role("authorizing_agent"),
            opened_at: time(0),
        }));
    }

    fn intake(&mut self, id: u64, location: CustodyLocation) {
        self.open_case(id, location.site);
        self.record(intake_event(id, location));
    }

    fn restore_gap(&mut self, id: u64, discrepancy: u64) {
        self.record(CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(discrepancy),
            kind: DiscrepancyKind::RestoreGap,
            unit: RemainsUnitId::mint(id),
            at: time(4),
        });
    }

    fn expire_transfer(&mut self, id: u64, location: CustodyLocation, discrepancy: u64) {
        self.record(CustodyEvent::RecordGiveLeg {
            leg_id: CustodyLegId::mint(100 + id),
            occurrence: OccurrenceId::mint(100 + id),
            unit: RemainsUnitId::mint(id),
            from_holder: role("director"),
            to_holder: role("receiving_director"),
            tag: tag(id),
            from_location: location,
            countersign_by: time(2),
            at: time(1),
        });
        self.record(CustodyEvent::MarkTransferExpired {
            unit: RemainsUnitId::mint(id),
            discrepancy_id: DiscrepancyId::mint(discrepancy),
            at: time(3),
        });
    }

    fn refused(&mut self, event: CustodyEvent, expected_code: u16) {
        let before = self.projection.clone();
        let payload = RegisterPayload::Custody(event);
        let refusal = self
            .projection
            .apply_canonical_bytes(
                payload.cell_kind(),
                &payload.to_canonical_bytes(),
                &mut self.trace,
            )
            .expect_err("unsafe custody event must refuse");
        assert_eq!(refusal.code(), expected_code);
        assert_eq!(refusal.exit_code(), 3);
        assert_eq!(self.projection, before, "refusal must be atomic");
        assert_eq!(self.projection.state_digest(), before.state_digest());
        assert_eq!(
            self.trace.events.last().unwrap().refusal_code,
            Some(expected_code)
        );
    }

    fn replay_matches(&self) {
        let mut replay = WorldRegisterProjection::new();
        for event in &self.events {
            replay
                .apply_canonical_bytes(
                    event.cell_kind(),
                    &event.to_canonical_bytes(),
                    &mut NoopRegisterTraceSink,
                )
                .expect("accepted history must replay");
        }
        assert_eq!(replay, self.projection);
        assert_eq!(replay.state_digest(), self.projection.state_digest());
    }
}

#[test]
fn expired_leg_keeps_its_bay_and_same_site_recovery_does_not_double_count() {
    let mut fixture = Fixture::default();
    fixture.cooler(7);
    fixture.intake(1, location(7, true));
    fixture.open_case(2, SiteId::mint(7));
    fixture.expire_transfer(1, location(7, true), 10);

    assert_eq!(fixture.projection.refrigerated_occupancy(SiteId::mint(7)), 1);
    fixture.refused(intake_event(2, location(7, true)), 123);

    // The unit already occupies this full cooler. Closing its discrepancy does not
    // require a second bay and does not silently transfer it to the intended receiver.
    fixture.record(close_event(1, 10));
    assert_eq!(
        fixture.projection.units[&RemainsUnitId::mint(1)].custody,
        CustodyState::InCustody {
            holder: role("director"),
            location: location(7, true),
            ambient_since: None,
        }
    );
    assert_eq!(fixture.projection.refrigerated_occupancy(SiteId::mint(7)), 1);
    fixture.refused(intake_event(2, location(7, true)), 123);
    fixture.replay_matches();
}

#[test]
fn recovery_to_full_destination_refuses_atomically_then_succeeds_when_space_is_available() {
    let mut fixture = Fixture::default();
    fixture.cooler(1);
    fixture.cooler(2);
    fixture.intake(1, location(1, true));
    fixture.intake(2, location(2, true));
    fixture.restore_gap(1, 10);
    let recovery = CustodyEvent::CloseDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(10),
        unit: RemainsUnitId::mint(1),
        restored_holder: Some(role("receiving_director")),
        restored_location: Some(location(2, true)),
        act_ref: Digest32::blake3(b"synthetic-reconciled-location"),
        at: time(5),
    };

    fixture.refused(recovery.clone(), 123);
    assert!(
        fixture.projection.discrepancies[&DiscrepancyId::mint(10)]
            .closed_by_act
            .is_none()
    );
    assert_eq!(fixture.projection.refrigerated_occupancy(SiteId::mint(1)), 1);
    assert_eq!(fixture.projection.refrigerated_occupancy(SiteId::mint(2)), 1);

    fixture.record(CustodyEvent::MoveStorage {
        unit: RemainsUnitId::mint(2),
        holder: role("director"),
        tag: tag(2),
        to_location: location(2, false),
        holding_limit_hours: 24,
        at: time(4),
    });
    fixture.record(recovery);
    assert_eq!(fixture.projection.refrigerated_occupancy(SiteId::mint(1)), 0);
    assert_eq!(fixture.projection.refrigerated_occupancy(SiteId::mint(2)), 1);
    assert_eq!(
        fixture.projection.units[&RemainsUnitId::mint(1)].custody,
        CustodyState::InCustody {
            holder: role("receiving_director"),
            location: location(2, true),
            ambient_since: None,
        }
    );
    fixture.replay_matches();
}

#[test]
fn ambient_recovery_needs_a_free_bay_even_when_the_site_is_unchanged() {
    let mut fixture = Fixture::default();
    fixture.cooler(1);
    fixture.intake(1, location(1, false));
    fixture.intake(2, location(1, true));
    fixture.restore_gap(1, 10);
    fixture.refused(
        CustodyEvent::CloseDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(10),
            unit: RemainsUnitId::mint(1),
            restored_holder: None,
            restored_location: Some(location(1, true)),
            act_ref: Digest32::blake3(b"synthetic-ambient-to-cooler"),
            at: time(5),
        },
        123,
    );
    fixture.record(close_event(1, 10));
    assert_eq!(fixture.projection.refrigerated_occupancy(SiteId::mint(1)), 1);
    assert!(matches!(
        fixture.projection.units[&RemainsUnitId::mint(1)].custody,
        CustodyState::InCustody { location, .. } if !location.refrigerated
    ));
    fixture.replay_matches();
}

#[test]
fn repeated_restore_gaps_keep_last_evidence_and_require_each_closure_in_either_order() {
    for closing_order in [[10, 11], [11, 10]] {
        let mut fixture = Fixture::default();
        fixture.cooler(7);
        fixture.intake(1, location(7, true));
        fixture.expire_transfer(1, location(7, true), 10);
        let unknown = fixture.projection.units[&RemainsUnitId::mint(1)]
            .custody
            .clone();
        fixture.restore_gap(1, 11);
        assert_eq!(
            fixture.projection.units[&RemainsUnitId::mint(1)].custody,
            unknown,
            "new evidence must not erase the original last holder, location or give leg"
        );

        fixture.record(close_event(1, closing_order[0]));
        assert!(matches!(
            &fixture.projection.units[&RemainsUnitId::mint(1)].custody,
            CustodyState::CustodyUnknown { last_holder, last_location, investigation, .. }
                if *last_holder == role("director")
                    && *last_location == location(7, true)
                    && *investigation == DiscrepancyId::mint(closing_order[1])
        ));
        assert_eq!(fixture.projection.refrigerated_occupancy(SiteId::mint(7)), 1);
        fixture.record(close_event(1, closing_order[1]));
        assert_eq!(
            fixture.projection.units[&RemainsUnitId::mint(1)].custody,
            CustodyState::InCustody {
                holder: role("director"),
                location: location(7, true),
                ambient_since: None,
            }
        );
        assert!(
            fixture
                .projection
                .open_blocking_discrepancy(RemainsUnitId::mint(1))
                .is_none()
        );
        fixture.replay_matches();
    }
}

#[test]
fn restore_gap_evidence_cannot_resurrect_consumed_released_or_interred_units() {
    let mut fixture = Fixture::default();
    for id in 1..=3 {
        fixture.intake(id, location(1, false));
    }
    let division = CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(100),
        parent: RemainsUnitId::mint(1),
        children: vec![SplitChildSpec {
            unit: RemainsUnitId::mint(100),
            tag: tag(100),
            destination_digest: Digest32::blake3(b"synthetic-child-destination"),
        }],
        act_ref: Digest32::blake3(b"synthetic-division-act"),
        at: time(1),
    };
    fixture.refused(division.clone(), 124);
    fixture.record(CustodyEvent::RecordStage2Identity {
        unit: RemainsUnitId::mint(1),
        tag: tag(1),
        act_ref: Digest32::blake3(b"synthetic-parent-scan"),
        at: time(1),
    });
    fixture.record(division);
    for id in [2, 3] {
        fixture.record(CustodyEvent::RecordStage2Identity {
            unit: RemainsUnitId::mint(id),
            tag: tag(id),
            act_ref: Digest32::blake3(b"synthetic-stage2-act"),
            at: time(1),
        });
    }
    fixture.record(CustodyEvent::ReleaseToDisposition {
        unit: RemainsUnitId::mint(2),
        tag: tag(2),
        to_role: role("recipient"),
        destination_digest: Digest32::blake3(b"synthetic-release-destination"),
        holding_limit_hours: 24,
        release_act_ref: Digest32::blake3(b"synthetic-release-act"),
        at: time(2),
    });
    fixture.record(CustodyEvent::InterUnit {
        unit: RemainsUnitId::mint(3),
        space: SpaceId::new(SiteId::mint(1), SectionId::mint(1), 1),
        tag: tag(3),
        holding_limit_hours: 24,
        release_act_ref: Digest32::blake3(b"synthetic-interment-act"),
        at: time(2),
    });

    for (id, refusal) in [(1, 750), (2, 120), (3, 120)] {
        let terminal = fixture.projection.units[&RemainsUnitId::mint(id)]
            .custody
            .clone();
        fixture.restore_gap(id, 10 + id);
        assert_eq!(
            fixture.projection.units[&RemainsUnitId::mint(id)].custody,
            terminal
        );
        // Even supplying a new holder and location cannot turn evidence closure into intake.
        fixture.record(CustodyEvent::CloseDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(10 + id),
            unit: RemainsUnitId::mint(id),
            restored_holder: Some(role("receiving_director")),
            restored_location: Some(location(7, false)),
            act_ref: Digest32::blake3(b"synthetic-terminal-discrepancy-closure"),
            at: time(5),
        });
        assert_eq!(
            fixture.projection.units[&RemainsUnitId::mint(id)].custody,
            terminal
        );
        fixture.refused(
            CustodyEvent::ReleaseToDisposition {
                unit: RemainsUnitId::mint(id),
                tag: tag(id),
                to_role: role("recipient"),
                destination_digest: Digest32::blake3(b"synthetic-second-release"),
                holding_limit_hours: 24,
                release_act_ref: Digest32::blake3(b"synthetic-second-release-act"),
                at: time(6),
            },
            refusal,
        );
    }
    assert_eq!(fixture.projection.units.len(), 4);
    assert_eq!(fixture.projection.lineage_children.len(), 1);
    fixture.replay_matches();
}
