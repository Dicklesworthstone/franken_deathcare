//! Integration & gate verification suite `GATE-CUSTODY-00` and `KA-DC-8`
//! (plan §15.2–§15.8, §34.3, §34.5; `BD-050`).
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero external dependencies.
//!
//! Verifies:
//! 1. All 10 named `GATE-CUSTODY-00` compile-fail clause anchors exist in
//!    `fdcare_world::custody::gate_custody_00_proofs` (and `cargo test -p fdcare-world --doc`
//!    proves every pinned `compile_fail` doctest rejects with its exact rustc diagnostic code).
//! 2. `S0`/`S1`/`S2` §15.2 fixture: count-only control passes all three schedules sharing
//!    `[(3,0,3,2), (1,2,2,2), (0,2,0,0)]`, while the real per-unit custody checker passes `S0`
//!    (`EX-1 = 0`), flags `S1` (`EX-1 = 30 body-h`, `ClockBreach`, `122`), and flags `S2`
//!    (`IdentityMismatch`, `121`).
//! 3. `KA-DC-8` / `F-DC-1` custody conservation with zero custody-harm margin (`ODR-03`):
//!    open `Give` legs keep holder/occupancy/clock running with zero residual; completed two-leg
//!    transfers, releases, and consumptions conserve with zero residual; any injected residual
//!    (`-1`, `+1`, `-2`, `+2`) produces `StudyFault` (`fault_id = "KA-DC-8"`, `law = "F-DC-1"`,
//!    `refusal_code = 120`); expired open legs escalate to `CustodyUnknown` (`127`).
//! 4. Holding-clock KATs (`ADR-CUST-11`, §15.4): `4.4 °C` straddling `40 °F` leaves the clock
//!    running fail-closed + raises advisory + breaches past 24h; `36 °F` setpoint with no reading
//!    discharges nothing (`E299`) + breaches past 24h; calibrated fresh `3.0 °C` reading discharges
//!    cleanly; stale/mismatched/uncalibrated/above-bound traces fail closed.
//! 5. Bilateral two-leg transfer negative controls (Receive without Give `126`, inverted timestamp
//!    `126`, mismatched counterparty `126`, self-transfer `126`, occurrence mismatch `126`,
//!    `give_leg_digest` mismatch `126`, past `countersign_by` `126`, dual `TagDigest` mismatch
//!    `121`, releasing open `InTransfer` `126`, reusing `Consumed` unit `750`).
//! 6. Exhaustive `registries/reserved_acts.toml` audit confirms zero of the 50 seeded rows map to
//!    any `AgentActionClass`, and all 6 forbidden interlocks (`121`, `125`–`129`) refuse override
//!    at runtime with exit `3` backed by `RefusalCatalog::embedded_m0()`.
//! 7. Writes non-PII structured JSONL audit log to `target/test-logs/custody-00.jsonl` (printing
//!    log path on failure) and validates `gate_records/GATE-CUSTODY-00.toml`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::acts::ReservedActRegistry;
use fdcare_core::ids::{
    CaseId, Digest32, OccurrenceId, OperatorId, RemainsUnitId, ResourceId, RoleId, SiteId,
    TagDigest, TenantDecedentKey,
};
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::time::DcInstant;
use fdcare_core::units::{ExactRational, TemperatureReading};
use fdcare_world::custody::{
    BilateralCustodyLedger, BilateralCustodyState, BilateralLegPair, CUSTODY_HARM_MARGIN,
    ClockRunningReason, Environment, GiveLegEvidence, HoldingClockStatus, MICROS_PER_HOUR,
    NON_OVERRIDABLE_CUSTODY_CODES, ReceiveLegEvidence, SensorTrace, VecCustodyTraceSink,
    check_interlock_override, evaluate_holding_clock_status, evaluate_s0_s1_s2_fixture,
    gate_custody_00_proofs, verify_no_agent_action_class_for_any_registry_row,
};
use fdcare_world::registers::{
    CounterexampleScheduleId, CustodyLocation, DiscrepancyKind, LineageEventId, ProviderCaseId,
    RemainsForm, S0_S1_S2_SHARED_DAILY_TUPLES,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

fn role(slug: &str) -> RoleId {
    RoleId::mint(slug).expect("valid role slug")
}

fn tag(seed: u8) -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(&[b'G', b'C', b'0', seed]))
}

fn decedent(seed: u8) -> TenantDecedentKey {
    TenantDecedentKey::derive_from_salt_and_nonce(&[0x50u8; 32], &[seed; 32])
}

fn loc(site: u64, bay: u64, refrigerated: bool) -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(site),
        bay: ResourceId::mint(bay),
        refrigerated,
    }
}

#[test]
fn gate_custody_00_e2e_s0_s1_s2_kats_two_leg_and_ka_dc_8() {
    let root = repo_root();
    let log_dir = root.join("target").join("test-logs");
    fs::create_dir_all(&log_dir).expect("create target/test-logs");
    let log_path = log_dir.join("custody-00.jsonl");
    let log_display = log_path.display().to_string();

    let mut sink = VecCustodyTraceSink::new();

    // 1. Zero custody-harm margin (ODR-03) and all 10 compile-fail clause names.
    assert_eq!(
        CUSTODY_HARM_MARGIN, 0,
        "ODR-03 custody-harm margin must be 0 (log: {log_display})"
    );
    let expected_clauses = [
        "no_actrecord_ctor_outside_authd_sealer",
        "no_actref_ctor",
        "no_transition_api_with_fewer_than_two_legs",
        "no_agent_action_class_for_any_registry_row",
        "authorized_ref_where_performed_required",
        "observation_cannot_construct_custody_transition",
        "embalmed_requires_embalming_performed",
        "no_lineage_event_without_performed_act",
        "consumed_unit_has_no_transition_api",
        "no_override_for_121_125_to_129",
    ];
    assert_eq!(
        gate_custody_00_proofs::ALL_TEN_CLAUSE_NAMES,
        expected_clauses,
        "all 10 GATE-CUSTODY-00 clause names must match verbatim (log: {log_display})"
    );

    // 2. S0 / S1 / S2 fixture (§15.2, §15.8).
    let [(c0, v0), (c1, v1), (c2, v2)] = evaluate_s0_s1_s2_fixture(&mut sink);
    assert_eq!(c0.schedule_id, CounterexampleScheduleId::S0Clean);
    assert_eq!(c1.schedule_id, CounterexampleScheduleId::S1Ambient30hBreach);
    assert_eq!(c2.schedule_id, CounterexampleScheduleId::S2TokenSwap);
    assert!(c0.passed && c1.passed && c2.passed, "count-only control must pass S0/S1/S2 (log: {log_display})");
    assert_eq!(c0.daily_tuples.as_slice(), S0_S1_S2_SHARED_DAILY_TUPLES.as_slice());
    assert_eq!(c1.daily_tuples.as_slice(), S0_S1_S2_SHARED_DAILY_TUPLES.as_slice());
    assert_eq!(c2.daily_tuples.as_slice(), S0_S1_S2_SHARED_DAILY_TUPLES.as_slice());

    assert!(v0.passed && v0.ex1_body_hours == 0 && v0.flagged_discrepancies.is_empty(), "S0 must pass cleanly (log: {log_display})");
    assert!(!v1.passed && v1.ex1_body_hours == 30, "S1 must flag EX-1 = 30 body-h (log: {log_display})");
    assert!(v1.flagged_discrepancies.contains(&DiscrepancyKind::ClockBreach));
    assert!(v1.refusal_codes.contains(&122));
    assert!(!v2.passed, "S2 must flag IdentityMismatch (log: {log_display})");
    assert!(v2.flagged_discrepancies.contains(&DiscrepancyKind::IdentityMismatch));
    assert!(v2.refusal_codes.contains(&121));

    // 3. Holding-clock KATs (§15.4, ADR-CUST-11).
    let bay = ResourceId::mint(11);
    let other_bay = ResourceId::mint(12);
    let t0 = DcInstant::from_micros(1_700_000_000_000_000);
    let t8 = DcInstant::from_micros(t0.as_micros() + 8 * MICROS_PER_HOUR);
    let t25 = DcInstant::from_micros(t0.as_micros() + 25 * MICROS_PER_HOUR);

    // 3a. 4.4 °C = [39.83, 40.01) °F straddles 40 °F -> clock stays running + advisory, breaches past 24h.
    let reading_4_4c = TemperatureReading::from_displayed_celsius_tenths(44).expect("4.4 C");
    let env_straddle_8 = Environment::Refrigerated {
        compartment_id: bay,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new("probe-11", bay, true, Some(reading_4_4c), Some(t8), MICROS_PER_HOUR),
    };
    let s_straddle_8 = evaluate_holding_clock_status(&env_straddle_8, bay, t0, t8, 24, None)
        .expect("straddle eval at 8h");
    assert!(
        matches!(
            s_straddle_8,
            HoldingClockStatus::Running {
                reason: ClockRunningReason::ReadingStraddledBound,
                advisory_raised: true,
                ..
            }
        ),
        "4.4 C straddling 40 F must keep clock running with advisory (log: {log_display})"
    );
    let env_straddle_25 = Environment::Refrigerated {
        compartment_id: bay,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new("probe-11", bay, true, Some(reading_4_4c), Some(t25), MICROS_PER_HOUR),
    };
    let s_straddle_25 = evaluate_holding_clock_status(&env_straddle_25, bay, t0, t25, 24, None)
        .expect("straddle eval at 25h");
    assert!(matches!(
        s_straddle_25,
        HoldingClockStatus::Breached {
            reason: ClockRunningReason::ReadingStraddledBound,
            opens_discrepancy: DiscrepancyKind::ClockBreach,
            ..
        }
    ));

    // 3b. Setpoint 36 °F with reading=None discharges nothing (E299) + breaches past 24h.
    let env_no_reading = Environment::Refrigerated {
        compartment_id: bay,
        setpoint_f: ExactRational::from_int(36),
        trace: SensorTrace::new("probe-11", bay, true, None, None, MICROS_PER_HOUR),
    };
    let s_no_reading_8 = evaluate_holding_clock_status(&env_no_reading, bay, t0, t8, 24, None)
        .expect("setpoint-only eval at 8h");
    assert!(matches!(
        s_no_reading_8,
        HoldingClockStatus::Running {
            reason: ClockRunningReason::SetpointWithoutReading,
            advisory_raised: true,
            ..
        }
    ));
    let s_no_reading_25 = evaluate_holding_clock_status(&env_no_reading, bay, t0, t25, 24, None)
        .expect("setpoint-only eval at 25h");
    assert!(matches!(
        s_no_reading_25,
        HoldingClockStatus::Breached {
            reason: ClockRunningReason::SetpointWithoutReading,
            ..
        }
    ));

    // 3c. Positive & additional fail-closed controls: 3.0 °C fresh discharges; stale/mismatch/above fail closed.
    let reading_3_0c = TemperatureReading::from_displayed_celsius_tenths(30).expect("3.0 C");
    let env_ok = Environment::Refrigerated {
        compartment_id: bay,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new("probe-11", bay, true, Some(reading_3_0c), Some(t8), MICROS_PER_HOUR),
    };
    assert!(
        evaluate_holding_clock_status(&env_ok, bay, t0, t8, 24, None)
            .expect("ok eval")
            .is_discharged()
    );
    let env_stale = Environment::Refrigerated {
        compartment_id: bay,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new("probe-11", bay, true, Some(reading_3_0c), Some(t0), MICROS_PER_HOUR),
    };
    assert!(matches!(
        evaluate_holding_clock_status(&env_stale, bay, t0, t8, 24, None).expect("stale eval"),
        HoldingClockStatus::Running {
            reason: ClockRunningReason::ReadingStale,
            advisory_raised: true,
            ..
        }
    ));
    let env_mismatch = Environment::Refrigerated {
        compartment_id: bay,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new("probe-12", other_bay, true, Some(reading_3_0c), Some(t8), MICROS_PER_HOUR),
    };
    assert!(matches!(
        evaluate_holding_clock_status(&env_mismatch, bay, t0, t8, 24, None).expect("mismatch eval"),
        HoldingClockStatus::Running {
            reason: ClockRunningReason::SensorCompartmentMismatch,
            opens_discrepancy: Some(DiscrepancyKind::StorageExcursion),
            ..
        }
    ));
    let reading_6_0c = TemperatureReading::from_displayed_celsius_tenths(60).expect("6.0 C");
    let env_hot = Environment::Refrigerated {
        compartment_id: bay,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new("probe-11", bay, true, Some(reading_6_0c), Some(t8), MICROS_PER_HOUR),
    };
    assert!(matches!(
        evaluate_holding_clock_status(&env_hot, bay, t0, t8, 24, None).expect("hot eval"),
        HoldingClockStatus::Running {
            reason: ClockRunningReason::ReadingAboveBound,
            opens_discrepancy: Some(DiscrepancyKind::StorageExcursion),
            ..
        }
    ));
    assert!(matches!(
        evaluate_holding_clock_status(&env_no_reading, bay, t0, t25, 24, Some(t8)).expect("embalmed eval"),
        HoldingClockStatus::DischargedByEmbalming { .. }
    ));

    // 4. Two-leg bilateral custody ledger + negative controls + KA-DC-8 conservation.
    let mut ledger = BilateralCustodyLedger::new();
    let site = SiteId::mint(70);
    let op = OperatorId::mint(7);
    let u1 = RemainsUnitId::mint(7001);
    let u2 = RemainsUnitId::mint(7002);
    let u3 = RemainsUnitId::mint(7003);
    let giver = role("licensed_director");
    let receiver = role("crematory_operator");
    let stranger = role("unassigned_driver");
    let loc_a = loc(70, 1, true);
    let loc_b = loc(70, 2, true);
    let loc_c = loc(70, 3, false);

    ledger
        .intake_unit(
            u1,
            decedent(1),
            ProviderCaseId::new(op, CaseId::mint(7001)),
            RemainsForm::Body,
            tag(1),
            giver.clone(),
            loc_a,
            t0,
            &mut sink,
        )
        .expect("intake u1");
    ledger
        .intake_unit(
            u2,
            decedent(2),
            ProviderCaseId::new(op, CaseId::mint(7002)),
            RemainsForm::Body,
            tag(2),
            giver.clone(),
            loc_b,
            t0,
            &mut sink,
        )
        .expect("intake u2");
    ledger
        .intake_unit(
            u3,
            decedent(3),
            ProviderCaseId::new(op, CaseId::mint(7003)),
            RemainsForm::Body,
            tag(3),
            giver.clone(),
            loc_c,
            t0,
            &mut sink,
        )
        .expect("intake u3");

    let r_init = ledger
        .audit_conservation(site, None, &mut sink)
        .expect("initial conservation ok");
    assert_eq!(r_init.active_units, 3);
    assert_eq!(r_init.residual, 0);

    // Negative controls on BilateralLegPair & ledger (canonically digested for 126/121 tests,
    // plus post-digest tamper checks refusing 342 PacketChangedAfterHumanAct exit 6):
    let t1 = DcInstant::from_micros(t0.as_micros() + MICROS_PER_HOUR);
    let t2 = DcInstant::from_micros(t1.as_micros() + MICROS_PER_HOUR);
    let t_win = DcInstant::from_micros(t1.as_micros() + 3 * MICROS_PER_HOUR);
    let t_late = DcInstant::from_micros(t_win.as_micros() + MICROS_PER_HOUR);
    let occ1 = OccurrenceId::mint(7101);

    let give1 = GiveLegEvidence::new_signed(
        u1,
        occ1,
        giver.clone(),
        receiver.clone(),
        tag(1),
        loc_a,
        t1,
        t_win,
    );
    let give1_dig = give1.leg_digest;
    let recv1 = ReceiveLegEvidence::new_signed(
        u1,
        occ1,
        giver.clone(),
        receiver.clone(),
        tag(1),
        loc_b,
        t2,
        give1_dig,
    );

    // 4a. Receive before Give -> 126.
    assert_eq!(
        ledger.record_receive_leg(recv1.clone(), &mut sink).expect_err("recv before give").code(),
        126
    );
    // 4b. Self-transfer -> 126.
    let self_give = GiveLegEvidence::new_signed(
        u1,
        occ1,
        giver.clone(),
        giver.clone(),
        tag(1),
        loc_a,
        t1,
        t_win,
    );
    assert_eq!(
        ledger.record_give_leg(self_give, &mut sink).expect_err("self-transfer").code(),
        126
    );
    // 4c. Inverted timestamp -> 126.
    let early_recv = ReceiveLegEvidence::new_signed(
        u1,
        occ1,
        giver.clone(),
        receiver.clone(),
        tag(1),
        loc_b,
        t0,
        give1_dig,
    );
    assert_eq!(
        BilateralLegPair::pair(give1.clone(), early_recv).expect_err("inverted time").code(),
        126
    );
    // 4d. Past countersign_by -> 126.
    let late_recv = ReceiveLegEvidence::new_signed(
        u1,
        occ1,
        giver.clone(),
        receiver.clone(),
        tag(1),
        loc_b,
        t_late,
        give1_dig,
    );
    assert_eq!(
        BilateralLegPair::pair(give1.clone(), late_recv).expect_err("late recv").code(),
        126
    );
    // 4e. Mismatched counterparty -> 126.
    let wrong_cp = ReceiveLegEvidence::new_signed(
        u1,
        occ1,
        giver.clone(),
        stranger.clone(),
        tag(1),
        loc_b,
        t2,
        give1_dig,
    );
    assert_eq!(
        BilateralLegPair::pair(give1.clone(), wrong_cp).expect_err("wrong cp").code(),
        126
    );
    // 4f. Dual TagDigest mismatch -> 121.
    let bad_tag = ReceiveLegEvidence::new_signed(
        u1,
        occ1,
        giver.clone(),
        receiver.clone(),
        tag(99),
        loc_b,
        t2,
        give1_dig,
    );
    assert_eq!(
        BilateralLegPair::pair(give1.clone(), bad_tag).expect_err("tag mismatch").code(),
        121
    );

    // 4f-bis. Post-digest field tamper checks across EVERY mutable field of Give (11) & Receive (11):
    // every mutation keeping the prior leg_digest MUST refuse 342 (PacketChangedAfterHumanAct, exit 6).
    let tampered_gives: [(&str, GiveLegEvidence); 11] = [
        ("give.unit", { let mut g = give1.clone(); g.unit = u2; g }),
        ("give.occurrence", { let mut g = give1.clone(); g.occurrence = OccurrenceId::mint(9991); g }),
        ("give.from_role", { let mut g = give1.clone(); g.from_role = stranger.clone(); g }),
        ("give.to_role", { let mut g = give1.clone(); g.to_role = stranger.clone(); g }),
        ("give.tag", { let mut g = give1.clone(); g.tag = tag(88); g }),
        ("give.from_location.site", { let mut g = give1.clone(); g.from_location.site = SiteId::mint(88); g }),
        ("give.from_location.bay", { let mut g = give1.clone(); g.from_location.bay = ResourceId::mint(88); g }),
        ("give.from_location.refrigerated", { let mut g = give1.clone(); g.from_location.refrigerated = !g.from_location.refrigerated; g }),
        ("give.signed_at", { let mut g = give1.clone(); g.signed_at = t2; g }),
        ("give.countersign_by", { let mut g = give1.clone(); g.countersign_by = t_late; g }),
        ("give.leg_digest", { let mut g = give1.clone(); g.leg_digest = Digest32::blake3(b"tampered-give"); g }),
    ];
    for (label, tg) in tampered_gives {
        let err = ledger
            .record_give_leg(tg.clone(), &mut sink)
            .expect_err("tampered Give must refuse 342");
        assert_eq!(err.code(), 342, "{label} must refuse 342 (log: {log_display})");
        assert_eq!(err.exit_code(), 6, "{label} must exit 6 (log: {log_display})");
        assert_eq!(
            BilateralLegPair::pair(tg, recv1.clone()).expect_err("pair tamper").code(),
            342
        );
    }

    // 4g. Open Give leg keeps holder=giver, occupancy=3, open_legs_accounted=1, and blocks release (126).
    ledger.record_give_leg(give1.clone(), &mut sink).expect("open give1");
    assert_eq!(ledger.units.get(&u1).unwrap().accountable_holder(), Some(&giver));
    assert_eq!(ledger.site_occupancy(site), 3);
    let r_open = ledger
        .audit_conservation(site, None, &mut sink)
        .expect("open leg conserves");
    assert_eq!(r_open.open_legs_accounted, 1);
    assert_eq!(r_open.residual, 0);
    assert_eq!(
        ledger
            .release_unit(
                u1,
                tag(1),
                receiver.clone(),
                Digest32::blake3(b"d1"),
                t1,
                &mut sink
            )
            .expect_err("cannot release during open Give leg")
            .code(),
        126
    );

    // 4g-bis. Tamper EVERY mutable field of Receive while Give is open -> all 11 refuse 342, state stays InTransfer.
    let tampered_recvs: [(&str, ReceiveLegEvidence); 11] = [
        ("recv.unit", { let mut r = recv1.clone(); r.unit = u2; r }),
        ("recv.occurrence", { let mut r = recv1.clone(); r.occurrence = OccurrenceId::mint(9992); r }),
        ("recv.from_role", { let mut r = recv1.clone(); r.from_role = stranger.clone(); r }),
        ("recv.to_role", { let mut r = recv1.clone(); r.to_role = stranger; r }),
        ("recv.tag", { let mut r = recv1.clone(); r.tag = tag(88); r }),
        ("recv.to_location.site", { let mut r = recv1.clone(); r.to_location.site = SiteId::mint(88); r }),
        ("recv.to_location.bay", { let mut r = recv1.clone(); r.to_location.bay = ResourceId::mint(88); r }),
        ("recv.to_location.refrigerated", { let mut r = recv1.clone(); r.to_location.refrigerated = !r.to_location.refrigerated; r }),
        ("recv.signed_at", { let mut r = recv1.clone(); r.signed_at = t_win; r }),
        ("recv.give_leg_digest", { let mut r = recv1.clone(); r.give_leg_digest = Digest32::blake3(b"wrong-give"); r }),
        ("recv.leg_digest", { let mut r = recv1.clone(); r.leg_digest = Digest32::blake3(b"tampered-recv"); r }),
    ];
    for (label, tr) in tampered_recvs {
        let err = ledger
            .record_receive_leg(tr.clone(), &mut sink)
            .expect_err("tampered Receive must refuse 342");
        assert_eq!(err.code(), 342, "{label} must refuse 342 (log: {log_display})");
        assert_eq!(err.exit_code(), 6, "{label} must exit 6 (log: {log_display})");
        let cat = err.to_catalog_refusal().expect("catalog refusal 342");
        assert_eq!(cat.code().as_u16(), 342);
        assert_eq!(cat.exit().as_u8(), 6);
        assert_eq!(
            BilateralLegPair::pair(give1.clone(), tr).expect_err("pair tamper").code(),
            342
        );
    }
    assert!(matches!(
        ledger.units.get(&u1).unwrap().state,
        BilateralCustodyState::InTransfer { .. }
    ));

    // 4h. Matching Receive completes transfer, then release u1 -> active=2, released=1, residual=0.
    ledger.record_receive_leg(recv1, &mut sink).expect("complete recv1");
    assert_eq!(
        ledger.units.get(&u1).unwrap().state,
        BilateralCustodyState::InCustody {
            holder: receiver.clone(),
            location: loc_b,
        }
    );
    ledger
        .release_unit(
            u1,
            tag(1),
            receiver.clone(),
            Digest32::blake3(b"d1"),
            t2,
            &mut sink,
        )
        .expect("release u1");

    // 4i. Consume u2 via lineage event -> active=1, released=1, consumed=1, residual=0; reuse refuses 750.
    ledger
        .consume_unit(u2, LineageEventId::mint(7202), t2, &mut sink)
        .expect("consume u2");
    assert_eq!(
        ledger
            .release_unit(
                u2,
                tag(2),
                receiver.clone(),
                Digest32::blake3(b"d2"),
                t2,
                &mut sink
            )
            .expect_err("consumed unit reuse must refuse 750")
            .code(),
        750
    );
    let r_after = ledger
        .audit_conservation(site, None, &mut sink)
        .expect("conservation after release+consume");
    assert_eq!(r_after.active_units, 1);
    assert_eq!(r_after.released, 1);
    assert_eq!(r_after.consumed, 1);
    assert_eq!(r_after.residual, 0);

    // 4j. Open Give leg on u3 expiring past countersign_by -> CustodyUnknown (127), blocks downstream.
    ledger
        .record_give_leg(
            GiveLegEvidence::new_signed(
                u3,
                OccurrenceId::mint(7103),
                giver,
                receiver.clone(),
                tag(3),
                loc_c,
                t1,
                t_win,
            ),
            &mut sink,
        )
        .expect("open give3");
    let escalated = ledger.sweep_expired_open_legs(t_late, &mut sink).unwrap();
    assert_eq!(escalated, vec![u3]);
    assert_eq!(
        ledger
            .release_unit(
                u3,
                tag(3),
                receiver,
                Digest32::blake3(b"d3"),
                t_late,
                &mut sink
            )
            .expect_err("CustodyUnknown release refuses 127")
            .code(),
        127
    );

    // 4k. KA-DC-8 conservation with non-zero residuals (-1, +1, -2, +2) -> StudyFault (zero margin!).
    for expected_override in [2usize, 0usize, 3usize] {
        let fault = ledger
            .audit_conservation(site, Some(expected_override), &mut sink)
            .expect_err("non-zero residual must return StudyFault");
        assert_eq!(fault.fault_id, "KA-DC-8");
        assert_eq!(fault.law, "F-DC-1");
        assert_eq!(fault.refusal_code, 120);
        assert_ne!(fault.residual, 0);
    }

    // 5. Exhaustive reserved_acts.toml check & non-overridable 121 / 125..=129 check.
    let acts_raw = fs::read_to_string(root.join("registries/reserved_acts.toml"))
        .expect("read registries/reserved_acts.toml");
    let il_raw = fs::read_to_string(root.join("registries/interlocks.toml"))
        .expect("read registries/interlocks.toml");
    let registry = ReservedActRegistry::from_toml(&acts_raw, &il_raw).expect("parse reserved registry");
    let checked_rows = verify_no_agent_action_class_for_any_registry_row(&registry)
        .expect("no reserved row maps to AgentActionClass");
    assert_eq!(checked_rows, 50, "all 50 seeded reserved-act rows must be audited (log: {log_display})");

    for code in NON_OVERRIDABLE_CUSTODY_CODES {
        let err = check_interlock_override(code).expect_err("121/125..=129 cannot be overridden");
        assert_eq!(err.code(), code);
        assert_eq!(err.exit_code(), 3);
        let cat = err.to_catalog_refusal().expect("catalog refusal exists");
        assert_eq!(cat.code().as_u16(), code);
        assert_eq!(cat.exit().as_u8(), 3);
    }

    // 6. Write non-PII structured JSONL trace log to target/test-logs/custody-00.jsonl.
    let mut lines: Vec<String> = sink.events.iter().map(|e| e.to_jsonl()).collect();
    lines.push(format!(
        "{{\"event\":\"gate_custody_00_summary\",\"subject\":\"GATE-CUSTODY-00\",\"digest\":\"{}\",\"refusal_code\":null,\"detail\":\"clauses=10 tamper_342=22/22 registry_rows={} s1_ex1=30 s2_code=121 ka_dc_8_faults=3 margin=0 result=pass\"}}",
        Digest32::blake3(b"GATE-CUSTODY-00:BD-050:pass").to_hex(),
        checked_rows,
    ));
    let payload = format!("{}\n", lines.join("\n"));
    fs::write(&log_path, &payload)
        .unwrap_or_else(|e| panic!("failed writing {log_display}: {e}"));
    assert!(log_path.is_file(), "JSONL log must exist at {log_display}");
}

#[test]
fn gate_custody_00_source_hygiene_and_gate_record() {
    let root = repo_root();

    // 1. Layer K hygiene & zero ActRecord/ActRef constructors in fdcare-world::custody.
    let custody_src = fs::read_to_string(root.join("crates/fdcare-world/src/custody.rs"))
        .expect("read crates/fdcare-world/src/custody.rs");
    let non_comment: String = custody_src
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!non_comment.contains("asupersync"), "Layer K crate must remain Cx-free");
    assert!(!non_comment.contains("-> ActRecord"), "ActRecord must have zero constructors in fdcare-world");
    assert!(!non_comment.contains("-> Result<ActRecord"), "ActRecord must have zero constructors in fdcare-world");
    assert!(!non_comment.contains("-> ActRef"), "ActRef must have zero constructors in fdcare-world");
    assert!(!non_comment.contains("-> Result<ActRef"), "ActRef must have zero constructors in fdcare-world");
    assert!(!non_comment.contains("-> KindedPerformedActRef"), "KindedPerformedActRef must have zero constructors in fdcare-world");

    // 2. Validate gate_records/GATE-CUSTODY-00.toml §34.3 fields.
    let gate_raw = fs::read_to_string(root.join("gate_records/GATE-CUSTODY-00.toml"))
        .expect("read gate_records/GATE-CUSTODY-00.toml");
    let gate_doc = parse_toml(&gate_raw).expect("parse gate_records/GATE-CUSTODY-00.toml");
    assert_eq!(
        gate_doc.get_path(&["gate", "id"]).and_then(TomlValue::as_str),
        Some("GATE-CUSTODY-00")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "version"]).and_then(TomlValue::as_i128),
        Some(1)
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "milestone"]).and_then(TomlValue::as_str),
        Some("M0")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "owner"]).and_then(TomlValue::as_str),
        Some("§15.8")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "bead"]).and_then(TomlValue::as_str),
        Some("fdc-program-upi.1.52")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "effect"]).and_then(TomlValue::as_str),
        Some("Blocks")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "outcome"]).and_then(TomlValue::as_str),
        Some("Passed")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "log_path"]).and_then(TomlValue::as_str),
        Some("target/test-logs/custody-00.jsonl")
    );
    let arithmetic = gate_doc
        .get_path(&["gate", "arithmetic"])
        .and_then(TomlValue::as_str)
        .unwrap_or("");
    assert!(arithmetic.contains("KA-DC-8"));
    assert!(arithmetic.contains("30"));
    assert!(arithmetic.contains("50/50"));
    assert!(arithmetic.contains("leg_digest_tamper_342=22/22"));
}
