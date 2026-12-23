//! Sim evidence times are in microseconds. An observed temperature, a change
//! of custodian and the applicable origin are independent facts.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, Digest32, OccurrenceId, OperatorId, RemainsUnitId, ResourceId, RoleId, SiteId,
    TagDigest, TenantDecedentKey,
};
use fdcare_core::time::DcInstant;
use fdcare_core::units::{ExactRational, TemperatureReading};
use fdcare_world::custody::{
    BilateralCustodyLedger, BilateralCustodyState, BilateralLegPair, ClockRunningReason,
    Environment, GiveLegEvidence, HoldingClockStatus, HoldingOccupancy, HoldingOrigin,
    MICROS_PER_HOUR as H, NoopCustodyTraceSink, ReceiveLegEvidence, SensorTrace,
    VecCustodyTraceSink, check_custody_schedule, evaluate_holding_clock_status,
    evaluate_occupied_holding_clock,
};
use fdcare_world::registers::{
    CustodyEvent, CustodyLocation, LineageEventId, ProviderCaseId, RegisterPayload, RemainsForm,
    build_s0_s1_s2_schedules,
};

fn at(us: i64) -> DcInstant {
    DcInstant::from_micros(us)
}

fn occupancy(vehicle: bool) -> HoldingOccupancy {
    HoldingOccupancy {
        origin: HoldingOrigin::ProvisionalIntake,
        intake_at: at(0),
        occupied_since: at(23 * H),
        compartment: ResourceId::mint(1),
        vehicle: vehicle.then(|| ResourceId::mint(8)),
    }
}

fn environment(vehicle: bool, trace: SensorTrace) -> Environment {
    if vehicle {
        Environment::InVehicle {
            vehicle_id: ResourceId::mint(8),
            refrigerated: true,
            trace: Some(trace),
        }
    } else {
        Environment::Refrigerated {
            compartment_id: ResourceId::mint(1),
            setpoint_f: ExactRational::from_int(38),
            trace,
        }
    }
}

fn reading(when: i64, tenths: i128) -> SensorTrace {
    SensorTrace::new(
        "Sim-1",
        ResourceId::mint(1),
        true,
        Some(TemperatureReading::from_displayed_celsius_tenths(tenths).unwrap()),
        Some(at(when)),
        30 * H,
    )
}

#[test]
fn preservation_uses_occupied_compartment_and_reading_time_on_both_routes() {
    for vehicle in [false, true] {
        let occupied = occupancy(vehicle);
        let evaluate = |trace| {
            evaluate_occupied_holding_clock(
                &environment(vehicle, trace),
                occupied,
                at(25 * H),
                24,
                None,
            )
            .unwrap()
        };
        for t in [24 * H - 1, 24 * H] {
            assert_eq!(
                evaluate(reading(t, 30)),
                HoldingClockStatus::DischargedByRefrigeration { read_at: at(t) }
            );
        }
        assert!(matches!(evaluate(reading(24 * H + 1, 30)),
            HoldingClockStatus::Breached {
                reason: ClockRunningReason::PreservationAfterDeadline,
                elapsed_micros, ..
            } if elapsed_micros == 24 * H + 1));
        let valid = reading(24 * H, 30);
        for (trace, expected) in [
            (reading(-1, 30), ClockRunningReason::ReadingOutsideOccupancy),
            (
                reading(23 * H - 1, 30),
                ClockRunningReason::ReadingOutsideOccupancy,
            ),
            (reading(25 * H + 1, 30), ClockRunningReason::ReadingStale),
            (
                reading(24 * H, 44),
                ClockRunningReason::ReadingStraddledBound,
            ),
            (reading(24 * H, 60), ClockRunningReason::ReadingAboveBound),
            (
                SensorTrace {
                    calibrated: false,
                    ..valid.clone()
                },
                ClockRunningReason::SensorUncalibrated,
            ),
            (
                SensorTrace {
                    reading: None,
                    ..valid.clone()
                },
                ClockRunningReason::SetpointWithoutReading,
            ),
            (
                SensorTrace {
                    max_age_micros: H - 1,
                    ..valid.clone()
                },
                ClockRunningReason::ReadingStale,
            ),
            (
                SensorTrace {
                    compartment_id: ResourceId::mint(9),
                    ..valid.clone()
                },
                ClockRunningReason::SensorCompartmentMismatch,
            ),
        ] {
            assert!(
                matches!(evaluate(trace), HoldingClockStatus::Breached { reason, elapsed_micros, .. }
                if reason == expected && elapsed_micros == 25 * H),
                "{vehicle} {expected:?}"
            );
        }
        let wrong = HoldingOccupancy {
            vehicle: Some(ResourceId::mint(2)),
            ..occupied
        };
        assert!(matches!(
            evaluate_occupied_holding_clock(
                &environment(vehicle, valid),
                wrong,
                at(24 * H),
                24,
                None
            )
            .unwrap(),
            HoldingClockStatus::Running {
                reason: ClockRunningReason::SensorCompartmentMismatch,
                ..
            }
        ));
    }
}

#[test]
fn a_provisional_intake_does_not_certify_an_unknown_or_earlier_origin() {
    let intake = HoldingOccupancy {
        intake_at: at(2 * H),
        ..occupancy(false)
    };
    let env = environment(false, reading(25 * H, 30));
    let evaluate = |origin, limit| {
        evaluate_occupied_holding_clock(
            &env,
            HoldingOccupancy { origin, ..intake },
            at(26 * H),
            limit,
            None,
        )
    };
    assert!(
        evaluate(HoldingOrigin::ProvisionalIntake, 24)
            .unwrap()
            .is_discharged()
    );
    assert!(
        matches!(evaluate(HoldingOrigin::Supported(at(0)), 24).unwrap(),
        HoldingClockStatus::Breached { elapsed_micros, .. } if elapsed_micros == 25 * H)
    );
    assert!(
        matches!(evaluate(HoldingOrigin::ProvisionalIntake, 22).unwrap(),
        HoldingClockStatus::Breached { limit_micros, .. } if limit_micros == 22 * H)
    );
    for origin in [
        HoldingOrigin::Unknown,
        HoldingOrigin::Supported(at(2 * H + 1)),
    ] {
        assert!(evaluate(origin, 24).is_err());
    }
    for limit in [25, u64::MAX] {
        assert!(evaluate(HoldingOrigin::ProvisionalIntake, limit).is_err());
    }
    for (start, end) in [(i64::MIN, i64::MAX), (i64::MAX - 1, i64::MAX), (1, 0)] {
        let env = Environment::Ambient {
            since: at(start),
            trace: None,
        };
        assert!(
            evaluate_holding_clock_status(&env, intake.compartment, at(start), at(end), 24, None)
                .is_err()
        );
    }
}

#[test]
fn a_future_or_late_act_cannot_cancel_exposure() {
    let env = Environment::InVehicle {
        vehicle_id: ResourceId::mint(8),
        refrigerated: true,
        trace: None,
    };
    let evaluate = |performed| {
        evaluate_holding_clock_status(&env, ResourceId::mint(1), at(0), at(25 * H), 24, performed)
            .unwrap()
    };
    for performed in [None, Some(at(-1)), Some(at(25 * H + 1))] {
        assert!(matches!(evaluate(performed), HoldingClockStatus::Breached {
            reason: ClockRunningReason::SetpointWithoutReading, elapsed_micros, ..
        } if elapsed_micros == 25 * H));
    }
    assert!(
        matches!(evaluate(Some(at(24 * H + 1))), HoldingClockStatus::Breached {
        reason: ClockRunningReason::PreservationAfterDeadline, elapsed_micros, ..
    } if elapsed_micros == 24 * H + 1)
    );
    assert_eq!(
        evaluate(Some(at(24 * H))),
        HoldingClockStatus::DischargedByEmbalming {
            performed_at: at(24 * H)
        }
    );
    let earlier_reading = environment(false, reading(23 * H, 30));
    assert_eq!(
        evaluate_occupied_holding_clock(
            &earlier_reading,
            occupancy(false),
            at(25 * H),
            24,
            Some(at(25 * H))
        )
        .unwrap(),
        HoldingClockStatus::DischargedByRefrigeration {
            read_at: at(23 * H)
        }
    );
}

#[test]
fn the_schedule_counts_the_same_exposure_even_with_an_inflated_event_limit() {
    let [s0, mut s1, s2] = build_s0_s1_s2_schedules();
    let mut sink = NoopCustodyTraceSink;
    let clean = check_custody_schedule(&s0, &mut sink);
    assert!(clean.passed);
    assert_eq!(clean.ex1_body_hours, 0);
    let swap = check_custody_schedule(&s2, &mut sink);
    assert!(!swap.passed && swap.refusal_codes.contains(&121));
    let baseline = check_custody_schedule(&s1, &mut sink);
    assert_eq!(baseline.ex1_body_hours, 30);
    assert!(baseline.refusal_codes.contains(&122));
    let movement = s1
        .days
        .iter_mut()
        .flat_map(|d| &mut d.events)
        .find_map(|p| {
            if let RegisterPayload::Custody(CustodyEvent::MoveStorage {
                holding_limit_hours,
                ..
            }) = p
            {
                Some(holding_limit_hours)
            } else {
                None
            }
        })
        .unwrap();
    *movement = u32::MAX;
    let forged = check_custody_schedule(&s1, &mut sink);
    assert!(!forged.passed && forged.refusal_codes.contains(&122));
    assert_eq!(forged.ex1_body_hours, 30);
    assert_eq!(forged.daily_tuples, clean.daily_tuples);
}

fn ambient_ledger<const N: usize>() -> (BilateralCustodyLedger, [GiveLegEvidence; N]) {
    let mut book = BilateralCustodyLedger::new();
    let legs = std::array::from_fn(|index| {
        let id = u64::try_from(index + 1).unwrap();
        let unit = RemainsUnitId::mint(id);
        let tag = TagDigest::from_digest(Digest32::blake3(&id.to_le_bytes()));
        let location = CustodyLocation {
            site: SiteId::mint(1),
            bay: ResourceId::mint(id),
            refrigerated: false,
        };
        let holder = RoleId::mint("director").unwrap();
        book.intake_unit(
            unit,
            TenantDecedentKey::derive_from_salt_and_nonce(
                &[1; 32],
                &[u8::try_from(id).unwrap(); 32],
            ),
            ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(id)),
            RemainsForm::Body,
            tag,
            holder.clone(),
            location,
            at(0),
            &mut NoopCustodyTraceSink,
        )
        .unwrap();
        GiveLegEvidence::new_signed(
            unit,
            OccurrenceId::mint(id),
            holder,
            RoleId::mint("driver").unwrap(),
            tag,
            location,
            at(23 * H),
            at(25 * H),
        )
    });
    (book, legs)
}

#[test]
fn terminal_actions_use_their_own_times_and_the_original_ambient_interval() {
    let (mut book, [give, sibling]) = ambient_ledger::<2>();
    let unit = give.unit;
    let receive_at = 23 * H + H / 2;
    let location = CustodyLocation {
        site: SiteId::mint(2),
        bay: ResourceId::mint(3),
        refrigerated: false,
    };
    let receipt = ReceiveLegEvidence::new_signed(
        unit,
        give.occurrence,
        give.from_role.clone(),
        give.to_role.clone(),
        give.tag,
        location,
        at(receive_at),
        give.leg_digest,
    );
    let mut sink = NoopCustodyTraceSink;
    book.apply_two_leg_transfer(
        BilateralLegPair::pair(give.clone(), receipt).unwrap(),
        &mut sink,
    )
    .unwrap();
    assert_eq!(book.units[&unit].ambient_since, Some(at(0)));
    for consume in [false, true] {
        let terminal = |trial: &mut BilateralCustodyLedger, t| {
            if consume {
                trial.consume_unit(
                    unit,
                    LineageEventId::mint(88),
                    at(t),
                    &mut NoopCustodyTraceSink,
                )
            } else {
                trial.release_unit(
                    unit,
                    give.tag,
                    RoleId::mint("recipient").unwrap(),
                    Digest32::blake3(b"end"),
                    at(t),
                    &mut NoopCustodyTraceSink,
                )
            }
        };
        let mut trial = book.clone();
        for (t, expected) in [(receive_at - 1, 120), (24 * H + 1, 122), (30 * H, 122)] {
            let err = terminal(&mut trial, t).unwrap_err();
            assert_eq!((err.code(), err.exit_code()), (expected, 3));
            assert_eq!(trial, book);
        }
        for t in [receive_at, receive_at + 1, 24 * H - 1, 24 * H] {
            let mut success = trial.clone();
            terminal(&mut success, t).unwrap();
            assert_eq!(success.units[&unit].custody_since, at(t));
            assert_eq!(success.units[&unit].ambient_since, None);
            assert_eq!(success.units[&sibling.unit], book.units[&sibling.unit]);
            assert_eq!(success.site_occupancy(location.site), 0);
            for site in [give.from_location.site, location.site] {
                assert_eq!(
                    success
                        .audit_conservation(site, None, &mut sink)
                        .unwrap()
                        .residual,
                    0
                );
            }
        }
    }
}

#[test]
fn a_missing_countersignature_retains_the_separate_holding_breach() {
    let (mut book, [first, second, untouched]) = ambient_ledger::<3>();
    let mut sink = VecCustodyTraceSink::new();
    for give in [&first, &second] {
        book.record_give_leg(give.clone(), &mut sink).unwrap();
    }
    let before = book.clone();
    assert!(
        book.sweep_expired_open_legs(at(25 * H), &mut sink)
            .unwrap()
            .is_empty()
    );
    assert_eq!(book, before);
    let late = at(25 * H + 1);
    let mut exhausted = before.clone();
    exhausted.next_discrepancy_id = u64::MAX - 1;
    let stopped = exhausted.clone();
    let events = sink.events.len();
    assert_eq!(
        exhausted
            .sweep_expired_open_legs(late, &mut sink)
            .unwrap_err()
            .code(),
        120
    );
    assert_eq!(stopped, exhausted);
    assert_eq!(sink.events.len(), events);

    assert_eq!(
        book.sweep_expired_open_legs(late, &mut sink).unwrap(),
        [first.unit, second.unit]
    );
    assert_eq!(book.units[&untouched.unit], before.units[&untouched.unit]);
    for leg in [&first, &second] {
        let rec = &book.units[&leg.unit];
        assert!(matches!(
            rec.state,
            BilateralCustodyState::CustodyUnknown { .. }
        ));
        let breach = rec.holding_breach.unwrap();
        assert_eq!(
            (breach.started_at, breach.due_at, breach.observed_at),
            (at(0), at(24 * H), late)
        );
        assert_eq!(rec.occupied_location(), Some(leg.from_location));
        assert_eq!(rec.ambient_since, Some(at(0)));
        assert_eq!(
            book.consume_unit(leg.unit, LineageEventId::mint(1), late, &mut sink)
                .unwrap_err()
                .code(),
            127
        );
    }
    let escalated = book.clone();
    assert!(
        book.sweep_expired_open_legs(at(26 * H), &mut sink)
            .unwrap()
            .is_empty()
    );
    assert_eq!(escalated, book);
}

#[test]
fn lineage_cannot_bypass_a_signed_identity_mismatch() {
    let (mut book, [leg]) = ambient_ledger::<1>();
    let swapped = GiveLegEvidence::new_signed(
        leg.unit,
        leg.occurrence,
        leg.from_role.clone(),
        leg.to_role.clone(),
        TagDigest::from_digest(Digest32::blake3(b"other-unit")),
        leg.from_location,
        leg.signed_at,
        leg.countersign_by,
    );
    let mut sink = NoopCustodyTraceSink;
    assert_eq!(
        book.record_give_leg(swapped, &mut sink).unwrap_err().code(),
        121
    );
    let blocked = book.clone();
    let error = book
        .consume_unit(leg.unit, LineageEventId::mint(7), at(23 * H), &mut sink)
        .unwrap_err();
    assert_eq!((error.code(), error.exit_code()), (129, 3));
    assert_eq!(book, blocked);
    let release = book
        .release_unit(
            leg.unit,
            leg.tag,
            leg.to_role,
            Digest32::blake3(b"release"),
            at(23 * H),
            &mut sink,
        )
        .unwrap_err();
    assert_eq!((release.code(), release.exit_code()), (129, 3));
    assert_eq!(book, blocked);
}

#[test]
fn a_signed_late_receipt_records_the_new_holder_without_clearing_the_breach() {
    let mut sink = NoopCustodyTraceSink;
    let role = |name: &str| RoleId::mint(name).unwrap();
    let unit = RemainsUnitId::mint(41);
    let occurrence = OccurrenceId::mint(9);
    let tag = TagDigest::from_digest(Digest32::blake3(b"test-41"));
    let from = CustodyLocation {
        site: SiteId::mint(1),
        bay: ResourceId::mint(1),
        refrigerated: false,
    };
    let to = CustodyLocation {
        site: SiteId::mint(2),
        bay: ResourceId::mint(2),
        refrigerated: true,
    };
    for t in [24 * H - 1, 24 * H, 24 * H + 1] {
        let mut book = BilateralCustodyLedger::new();
        book.intake_unit(
            unit,
            TenantDecedentKey::derive_from_salt_and_nonce(&[1; 32], &[2; 32]),
            ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(41)),
            RemainsForm::Body,
            tag,
            role("director"),
            from,
            at(0),
            &mut sink,
        )
        .unwrap();
        let give = GiveLegEvidence::new_signed(
            unit,
            occurrence,
            role("director"),
            role("driver"),
            tag,
            from,
            at(23 * H),
            at(25 * H),
        );
        let receive = ReceiveLegEvidence::new_signed(
            unit,
            occurrence,
            role("director"),
            role("driver"),
            tag,
            to,
            at(t),
            give.leg_digest,
        );
        book.apply_two_leg_transfer(BilateralLegPair::pair(give, receive).unwrap(), &mut sink)
            .unwrap();
        let record = &book.units[&unit];
        assert_eq!(record.accountable_holder(), Some(&role("driver")));
        assert_eq!(record.occupied_location(), Some(to));
        assert_eq!(record.ambient_since, None);
        assert_eq!(
            record.holding_breach.map(|b| b.observed_at),
            (t > 24 * H).then_some(at(t))
        );
        for site in [from.site, to.site] {
            assert_eq!(
                book.audit_conservation(site, None, &mut sink)
                    .unwrap()
                    .residual,
                0
            );
        }
        let before = book.clone();
        let result = book.release_unit(
            unit,
            tag,
            role("recipient"),
            Digest32::blake3(b"dest"),
            at(t),
            &mut sink,
        );
        if t > 24 * H {
            let err = result.unwrap_err();
            assert_eq!((err.code(), err.exit_code()), (122, 3));
            assert_eq!(book, before);
        } else {
            result.unwrap();
        }
    }
}
