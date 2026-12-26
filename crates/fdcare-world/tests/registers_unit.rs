//! Unit tests for `fdcare-world::registers` (`BD-049`: Register cells: custody, case, space,
//! contract, trust).
//!
//! Covers every named BD-049 unit requirement:
//! - `second_case_episode_same_provider_decedent_refused`
//! - `caseid_is_provider_scoped`
//! - `lineage_dag_acyclic`
//! - `s0_s1_s2_schedules_representable`
//! - Schema audit (canonical 5 cells pass; planted name, calendar date, and T3 fields fail `215`)
//! - Zero-margin custody-harm planted negatives (`120`..`129`, `750`..`754`)
//! - Space, contract, and trust invariants + canonical `FMT-REG-CELL-1` codec roundtrips.

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, CustodyLegId, Digest32, DiscrepancyId, EditionId, ObjectionId,
    OccurrenceId, OperatorId, PriceListDigest, RemainsUnitId, ResourceId, RightId, RoleId,
    SectionId, SiteId, SpaceId, TagDigest, TenantDecedentKey, TenantPartyKey, TransferId, TrustId,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::refusal::{RecoveryClass, RefusalCatalog};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CaseEvent, ContractEvent, ContractStatusTag,
    CounterexampleScheduleId, CustodyEvent, CustodyLocation, CustodyState,
    DEFAULT_HOLDING_CLOCK_LIMIT_HOURS, DiscrepancyKind, FieldDescriptor, FieldSensitivity,
    LineageEventId, NoopRegisterTraceSink, ProviderCaseId, RegisterCellKind, RegisterPayload,
    RegisterRefusal, RemainsForm, S0_S1_S2_SHARED_DAILY_TUPLES, SimMaturityEvidence, SpaceEvent,
    SplitChildSpec, TransformOutputSpec, TrustEvent, TrustKindTag, VecRegisterTraceSink,
    WorldRegisterProjection, audit_payload_bytes_for_pii, audit_register_schemas,
    build_s0_s1_s2_schedules, canonical_register_schemas,
};

const HOUR_US: i64 = 3_600_000_000;
const BASE_US: i64 = 1_700_000_000_000_000;

fn t_h(hours: i64) -> DcInstant {
    DcInstant::from_micros(BASE_US + hours * HOUR_US)
}

fn dkey(seed: u8) -> TenantDecedentKey {
    TenantDecedentKey::derive_from_salt_and_nonce(&[0x31u8; 32], &[seed; 32])
}

fn pkey(seed: u8) -> TenantPartyKey {
    TenantPartyKey::derive_from_salt_and_nonce(&[0x32u8; 32], &[seed; 32])
}

fn tag(seed: u8) -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(&[b'T', b'G', seed]))
}

fn digest(label: &[u8]) -> Digest32 {
    Digest32::blake3(label)
}

fn role(s: &str) -> RoleId {
    RoleId::mint(s).expect("valid role slug")
}

fn loc(site: u64, bay: u64, refrigerated: bool) -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(site),
        bay: ResourceId::mint(bay),
        refrigerated,
    }
}

#[test]
fn second_case_episode_same_provider_decedent_refused() {
    let mut proj = WorldRegisterProjection::new();
    let mut sink = VecRegisterTraceSink::default();
    let op = OperatorId::mint(7);
    let dec = dkey(1);

    let first = RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: ProviderCaseId::new(op, CaseId::mint(100)),
        site: SiteId::mint(1),
        decedent: dec,
        channel: CaseChannel::AtNeed,
        authorizing_role: role("authorizing_agent"),
        opened_at: t_h(0),
    });
    let digest_after_first = proj
        .apply_payload(&first, &mut sink)
        .expect("first case episode succeeds");

    // Second episode for the SAME provider and SAME decedent (even with a fresh CaseId) MUST refuse.
    let second = RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: ProviderCaseId::new(op, CaseId::mint(101)),
        site: SiteId::mint(1),
        decedent: dec,
        channel: CaseChannel::DirectBrand,
        authorizing_role: role("authorizing_agent"),
        opened_at: t_h(1),
    });
    let err = proj
        .apply_payload(&second, &mut sink)
        .expect_err("second case episode for same (provider, decedent) must be refused");
    assert_eq!(err.code(), 120);
    assert_eq!(err.exit_code(), 3);
    assert_eq!(err.to_refusal().code().as_u16(), 120);
    // Projection state is unchanged on refusal.
    assert_eq!(proj.state_digest(), digest_after_first);
    assert_eq!(proj.cases.len(), 1);
    assert!(sink.events.iter().any(|e| e.refusal_code == Some(120)));
}

#[test]
fn caseid_is_provider_scoped() {
    let mut proj = WorldRegisterProjection::new();
    let mut sink = NoopRegisterTraceSink;

    let op_a = OperatorId::mint(10);
    let op_b = OperatorId::mint(20);
    let shared_case_num = CaseId::mint(1);
    let dec = dkey(42);

    // Provider A opens CaseId(1) for decedent 42.
    let ev_a = RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: ProviderCaseId::new(op_a, shared_case_num),
        site: SiteId::mint(101),
        decedent: dec,
        channel: CaseChannel::AtNeed,
        authorizing_role: role("authorizing_agent"),
        opened_at: t_h(0),
    });
    proj.apply_payload(&ev_a, &mut sink)
        .expect("provider A opens CaseId(1)");

    // Provider B independently opens CaseId(1) (same numeric CaseId!) for the transferred decedent
    // — must succeed because CaseId is provider-scoped (`(OperatorId, CaseId)`).
    let ev_b = RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: ProviderCaseId::new(op_b, shared_case_num),
        site: SiteId::mint(202),
        decedent: dec,
        channel: CaseChannel::AtNeed,
        authorizing_role: role("receiving_director"),
        opened_at: t_h(4),
    });
    proj.apply_payload(&ev_b, &mut sink)
        .expect("provider B opens its own CaseId(1) without colliding with provider A");

    // Link them via §9.4 TransferReceipt digest.
    let link = RegisterPayload::Case(CaseEvent::LinkTransferReceipt {
        provider_case: ProviderCaseId::new(op_b, shared_case_num),
        transfer_id: TransferId::mint(500),
        receipt_digest: digest(b"transfer-receipt-a-to-b"),
        linked_at: t_h(5),
    });
    proj.apply_payload(&link, &mut sink)
        .expect("link transfer receipt");

    assert_eq!(proj.cases.len(), 2);
    assert_ne!(
        ProviderCaseId::new(op_a, shared_case_num),
        ProviderCaseId::new(op_b, shared_case_num)
    );
    assert_eq!(
        proj.cases[&ProviderCaseId::new(op_a, shared_case_num)].site,
        SiteId::mint(101)
    );
    assert_eq!(
        proj.cases[&ProviderCaseId::new(op_b, shared_case_num)].site,
        SiteId::mint(202)
    );
    assert_eq!(
        proj.cases[&ProviderCaseId::new(op_b, shared_case_num)]
            .linked_transfers
            .len(),
        1
    );

    // Same provider trying to reuse its own CaseId(1) for a different decedent still refuses.
    let dup_same_provider = RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: ProviderCaseId::new(op_a, shared_case_num),
        site: SiteId::mint(101),
        decedent: dkey(99),
        channel: CaseChannel::AtNeed,
        authorizing_role: role("authorizing_agent"),
        opened_at: t_h(6),
    });
    assert_eq!(
        proj.apply_payload(&dup_same_provider, &mut sink)
            .expect_err("duplicate ProviderCaseId must refuse")
            .code(),
        120
    );
}

#[test]
fn lineage_dag_acyclic() {
    let mut proj = WorldRegisterProjection::new();
    let mut sink = NoopRegisterTraceSink;
    let pc = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(1));
    let dec = dkey(5);

    proj.apply_payload(
        &RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: pc,
            site: SiteId::mint(1),
            decedent: dec,
            channel: CaseChannel::AtNeed,
            authorizing_role: role("authorizing_agent"),
            opened_at: t_h(0),
        }),
        &mut sink,
    )
    .expect("open case");

    let u1 = RemainsUnitId::mint(1);
    let u2 = RemainsUnitId::mint(2);
    let u3 = RemainsUnitId::mint(3);
    let u4 = RemainsUnitId::mint(4);

    // Intake u1 (root) -> Transform u1 => u2 -> Split u2 => (u3, u4): acyclic chain u1 -> u2 -> {u3, u4}.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(1),
            unit: u1,
            provider_case: pc,
            decedent: dec,
            form: RemainsForm::Body,
            tag: tag(1),
            location: loc(1, 1, true),
            holder: role("director"),
            destination_digest: None,
            stage1_act_ref: digest(b"act-intake-1"),
            at: t_h(1),
        }),
        &mut sink,
    )
    .expect("intake u1");

    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::TransformUnit {
            event_id: LineageEventId::mint(2),
            process_id: 77,
            inputs: vec![u1],
            outputs: vec![TransformOutputSpec {
                unit: u2,
                form: RemainsForm::Cremated,
                tag: tag(2),
                destination_digest: None,
            }],
            act_ref: digest(b"act-transform-1"),
            at: t_h(2),
        }),
        &mut sink,
    )
    .expect("transform u1 -> u2");

    let split = RegisterPayload::Custody(CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(3),
        parent: u2,
        children: vec![
            SplitChildSpec {
                unit: u3,
                tag: tag(3),
                destination_digest: digest(b"urn-a"),
            },
            SplitChildSpec {
                unit: u4,
                tag: tag(4),
                destination_digest: digest(b"urn-b"),
            },
        ],
        act_ref: digest(b"act-split-1"),
        at: t_h(3),
    });
    let before = proj.clone();
    let missing = proj
        .apply_payload(&split, &mut sink)
        .expect_err("transformation does not verify its output for division");
    assert_eq!((missing.code(), missing.exit_code()), (124, 3));
    assert_eq!(proj, before);
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
            unit: u2,
            tag: tag(2),
            act_ref: digest(b"act-parent-stage2"),
            at: t_h(3),
        }),
        &mut sink,
    )
    .expect("verify u2 before division");
    proj.apply_payload(&split, &mut sink)
        .expect("split u2 -> u3, u4");

    assert!(proj.lineage_reaches(u1, u3));
    assert!(proj.lineage_reaches(u1, u4));
    assert!(!proj.lineage_reaches(u3, u1));
    assert!(matches!(
        proj.units[&u1].custody,
        CustodyState::Consumed { .. }
    ));
    assert!(matches!(
        proj.units[&u2].custody,
        CustodyState::Consumed { .. }
    ));

    // Negative 1: self-loop edge u3 -> u3 refused (`754 LineageIncomplete`).
    let self_loop = RegisterPayload::Custody(CustodyEvent::RecordLineageEdge {
        event_id: LineageEventId::mint(10),
        parent: u3,
        child: u3,
        act_ref: digest(b"act-loop"),
        at: t_h(4),
    });
    let err_self = proj
        .apply_payload(&self_loop, &mut sink)
        .expect_err("self-loop must refuse");
    assert_eq!(err_self.code(), 754);
    assert_eq!(err_self.to_refusal().code().as_u16(), 754);

    // Negative 2: 3-hop cycle u3 -> u1 (since u1 -> u2 -> u3 already exists) refused (`754`).
    let cycle_3 = RegisterPayload::Custody(CustodyEvent::RecordLineageEdge {
        event_id: LineageEventId::mint(11),
        parent: u3,
        child: u1,
        act_ref: digest(b"act-cycle"),
        at: t_h(5),
    });
    let err_cyc = proj
        .apply_payload(&cycle_3, &mut sink)
        .expect_err("3-hop lineage cycle must refuse");
    assert_eq!(err_cyc.code(), 754);

    // Negative 3: 2-hop cycle u4 -> u2 refused (`754`).
    let cycle_2 = RegisterPayload::Custody(CustodyEvent::RecordLineageEdge {
        event_id: LineageEventId::mint(12),
        parent: u4,
        child: u2,
        act_ref: digest(b"act-cycle-2"),
        at: t_h(6),
    });
    assert_eq!(
        proj.apply_payload(&cycle_2, &mut sink)
            .expect_err("2-hop cycle must refuse")
            .code(),
        754
    );

    // Negative 4: reusing consumed u1 as split input refused (`750 ConsumedUnitReused`).
    let reuse_consumed = RegisterPayload::Custody(CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(13),
        parent: u1,
        children: vec![SplitChildSpec {
            unit: RemainsUnitId::mint(99),
            tag: tag(99),
            destination_digest: digest(b"urn-dup"),
        }],
        act_ref: digest(b"act-reuse"),
        at: t_h(7),
    });
    let err_consumed = proj
        .apply_payload(&reuse_consumed, &mut sink)
        .expect_err("reusing consumed unit must refuse 750");
    assert_eq!(err_consumed.code(), 750);
    assert_eq!(err_consumed.to_refusal().code().as_u16(), 750);

    // Verify DAG remained untouched and acyclic after all rejected inserts.
    assert!(!proj.lineage_reaches(u3, u1));
    assert!(!proj.lineage_reaches(u4, u2));
}

#[test]
fn s0_s1_s2_schedules_representable() {
    let schedules = build_s0_s1_s2_schedules();
    assert_eq!(schedules.len(), 3);
    assert_eq!(schedules[0].id, CounterexampleScheduleId::S0Clean);
    assert_eq!(schedules[1].id, CounterexampleScheduleId::S1Ambient30hBreach);
    assert_eq!(schedules[2].id, CounterexampleScheduleId::S2TokenSwap);

    // All three schedules load as real Case + Custody registers and share the EXACT §15.2
    // daily (intake, disposed, occupancy, refrigerated) tuples:
    // [(3, 0, 3, 2), (1, 2, 2, 2), (0, 2, 0, 0)].
    for sched in &schedules {
        let tuples = sched.count_only_daily_tuples();
        assert_eq!(
            tuples.as_slice(),
            &S0_S1_S2_SHARED_DAILY_TUPLES,
            "schedule {:?} daily count tuples must match §15.2 exactly",
            sched.id
        );
        // Every event in every schedule roundtrips canonically and passes PII byte audit.
        for ev in sched.all_events() {
            let bytes = ev.to_canonical_bytes();
            audit_payload_bytes_for_pii(ev.cell_kind(), &bytes).expect("zero PII in schedule");
            let decoded = RegisterPayload::decode_canonical(&bytes).expect("canonical roundtrip");
            assert_eq!(decoded, ev);
        }
    }

    // S0 applies completely cleanly to per-unit WorldRegisterProjection.
    let mut proj_s0 = WorldRegisterProjection::new();
    let mut sink = NoopRegisterTraceSink;
    for ev in schedules[0].all_events() {
        proj_s0
            .apply_payload(&ev, &mut sink)
            .expect("S0 clean schedule must pass every per-unit custody check");
    }
    assert_eq!(proj_s0.cases.len(), 4);
    assert_eq!(proj_s0.units.len(), 4);
    assert!(
        proj_s0
            .units
            .values()
            .all(|u| matches!(u.custody, CustodyState::Released { .. }))
    );

    // S1 (30 h unrefrigerated breach on unit 3) fails per-unit custody check with 122 HoldingClockExceeded!
    let mut proj_s1 = WorldRegisterProjection::new();
    let mut s1_err: Option<RegisterRefusal> = None;
    for ev in schedules[1].all_events() {
        if let Err(err) = proj_s1.apply_payload(&ev, &mut sink) {
            s1_err = Some(err);
            break;
        }
    }
    let s1_refusal = s1_err.expect("S1 must be rejected by per-unit holding clock");
    assert_eq!(s1_refusal.code(), 122);
    assert_eq!(s1_refusal.to_refusal().code().as_u16(), 122);

    // S2 (token swap between units 1 and 2 on Day 1) fails per-unit custody check with 121 IdentityChainBroken!
    let mut proj_s2 = WorldRegisterProjection::new();
    let mut s2_err: Option<RegisterRefusal> = None;
    for ev in schedules[2].all_events() {
        if let Err(err) = proj_s2.apply_payload(&ev, &mut sink) {
            s2_err = Some(err);
            break;
        }
    }
    let s2_refusal = s2_err.expect("S2 must be rejected by per-unit tag identity check");
    assert_eq!(s2_refusal.code(), 121);
    assert_eq!(s2_refusal.to_refusal().code().as_u16(), 121);
}

#[test]
fn schema_audit_forbids_name_date_and_t3_fields() {
    let canonical = canonical_register_schemas();
    let receipt =
        audit_register_schemas(&canonical).expect("canonical 5-cell schemas must pass audit");
    assert_eq!(receipt.cells_audited, 5);
    assert!(receipt.fields_audited >= 60);

    // Negative 1: add a decedent name field -> fails 215 PiiInRegister (exit 7).
    let mut with_name = canonical.clone();
    with_name[0].fields.push(FieldDescriptor::new(
        "decedent_name",
        "Text",
        FieldSensitivity::OpaqueId,
    ));
    let err_name = audit_register_schemas(&with_name).expect_err("name field must fail audit");
    assert_eq!(err_name.code(), 215);
    assert_eq!(err_name.exit_code(), 7);
    assert_eq!(err_name.to_refusal().code().as_u16(), 215);

    // Negative 2: add a calendar birth_date / CivilDate field -> fails 215 PiiInRegister.
    let mut with_date = canonical.clone();
    with_date[1].fields.push(FieldDescriptor::new(
        "birth_date",
        "CivilDate",
        FieldSensitivity::MonotonicInstant,
    ));
    let err_date = audit_register_schemas(&with_date).expect_err("date field must fail audit");
    assert_eq!(err_date.code(), 215);

    // Negative 3: add a T3-excluded field -> fails 215 PiiInRegister.
    let mut with_t3 = canonical.clone();
    with_t3[2].fields.push(FieldDescriptor::new(
        "t3_enrichment_score",
        "T3VendorMetric",
        FieldSensitivity::QuantifiedMoneyOrCount,
    ));
    let err_t3 = audit_register_schemas(&with_t3).expect_err("T3 field must fail audit");
    assert_eq!(err_t3.code(), 215);

    // Negative 4: add an ActRecord field in registers -> fails 215.
    let mut with_act_rec = canonical.clone();
    with_act_rec[1].fields.push(FieldDescriptor::new(
        "performed_record",
        "ActRecord",
        FieldSensitivity::OpaqueId,
    ));
    assert_eq!(
        audit_register_schemas(&with_act_rec)
            .expect_err("ActRecord in registers must fail audit")
            .code(),
        215
    );

    // Negative 5: raw payload bytes containing PII marker fail byte audit -> 215.
    assert_eq!(
        audit_payload_bytes_for_pii(RegisterCellKind::Case, b"FDRC..decedent_name=Jane")
            .expect_err("PII byte marker must fail")
            .code(),
        215
    );
}

#[test]
fn zero_margin_custody_harm_planted_negatives() {
    let mut proj = WorldRegisterProjection::new();
    let mut sink = NoopRegisterTraceSink;

    let op = OperatorId::mint(1);
    let pc1 = ProviderCaseId::new(op, CaseId::mint(1));
    let pc2 = ProviderCaseId::new(op, CaseId::mint(2));
    let dec1 = dkey(1);
    let dec2 = dkey(2);
    let u1 = RemainsUnitId::mint(11);
    let u2 = RemainsUnitId::mint(22);

    // Register cooler with 1 bay at site 1.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::RegisterCoolerCapacity {
            site: SiteId::mint(1),
            rated_bays: 1,
            at: t_h(0),
        }),
        &mut sink,
    )
    .expect("register cooler");

    // Planted negative 1: intake into nonexistent case -> 120 CustodyConservation.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                event_id: LineageEventId::mint(900),
                unit: u1,
                provider_case: pc1,
                decedent: dec1,
                form: RemainsForm::Body,
                tag: tag(1),
                location: loc(1, 1, true),
                holder: role("director"),
                destination_digest: Some(digest(b"dest-1")),
                stage1_act_ref: digest(b"s1"),
                at: t_h(1),
            }),
            &mut sink,
        )
        .expect_err("intake without open case must refuse 120")
        .code(),
        120
    );

    // Open pc1 (dec1) and pc2 (dec2).
    for (pc, dec) in [(pc1, dec1), (pc2, dec2)] {
        proj.apply_payload(
            &RegisterPayload::Case(CaseEvent::OpenEpisode {
                provider_case: pc,
                site: SiteId::mint(1),
                decedent: dec,
                channel: CaseChannel::AtNeed,
                authorizing_role: role("authorizing_agent"),
                opened_at: t_h(1),
            }),
            &mut sink,
        )
        .expect("open case");
    }

    // Planted negative 2: intake with wrong decedent key for pc1 -> 121 IdentityChainBroken.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                event_id: LineageEventId::mint(901),
                unit: u1,
                provider_case: pc1,
                decedent: dec2,
                form: RemainsForm::Body,
                tag: tag(1),
                location: loc(1, 1, true),
                holder: role("director"),
                destination_digest: Some(digest(b"dest-1")),
                stage1_act_ref: digest(b"s1"),
                at: t_h(1),
            }),
            &mut sink,
        )
        .expect_err("wrong decedent on intake must refuse 121")
        .code(),
        121
    );

    // Valid intake of u1 into refrigerated bay 1 (fills the 1 rated bay).
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(1),
            unit: u1,
            provider_case: pc1,
            decedent: dec1,
            form: RemainsForm::Body,
            tag: tag(1),
            location: loc(1, 1, true),
            holder: role("director"),
            destination_digest: Some(digest(b"dest-1")),
            stage1_act_ref: digest(b"s1"),
            at: t_h(1),
        }),
        &mut sink,
    )
    .expect("intake u1");

    // Planted negative 3: second refrigerated intake exceeds cooler rated_bays=1 -> 123 CoolerOverCapacity.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                event_id: LineageEventId::mint(902),
                unit: u2,
                provider_case: pc2,
                decedent: dec2,
                form: RemainsForm::Body,
                tag: tag(2),
                location: loc(1, 2, true),
                holder: role("director"),
                destination_digest: Some(digest(b"dest-2")),
                stage1_act_ref: digest(b"s2"),
                at: t_h(1),
            }),
            &mut sink,
        )
        .expect_err("cooler overcapacity must refuse 123")
        .code(),
        123
    );

    // Intake u2 ambient so both u1 and u2 exist.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(2),
            unit: u2,
            provider_case: pc2,
            decedent: dec2,
            form: RemainsForm::Body,
            tag: tag(2),
            location: loc(1, 9, false),
            holder: role("director"),
            destination_digest: Some(digest(b"dest-2")),
            stage1_act_ref: digest(b"s2"),
            at: t_h(1),
        }),
        &mut sink,
    )
    .expect("intake u2 ambient");

    // Planted negative 4: observation and authorization NEVER advance custody state (`ADR-CUST-01`).
    let custody_before = proj.units[&u1].custody.clone();
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::RecordObservation {
            unit: u1,
            observed_tag: tag(99), // mismatch logged as observation mismatch, custody untouched!
            observed_location: loc(1, 1, true),
            reading_digest: digest(b"obs-1"),
            at: t_h(2),
        }),
        &mut sink,
    )
    .expect("observation records");
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::RecordAuthorization {
            provider_case: pc1,
            unit: u1,
            scope_digest: digest(b"auth-cremation"),
            at: t_h(2),
        }),
        &mut sink,
    )
    .expect("authorization records");
    assert_eq!(proj.units[&u1].custody, custody_before);
    assert_eq!(proj.units[&u1].observation_mismatches, 1);
    assert_eq!(proj.units[&u1].authorization_count, 1);

    // Planted negative 5: cross-decedent Reunite -> 752 UnauthorizedCommingling.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::ReuniteUnits {
                event_id: LineageEventId::mint(903),
                inputs: vec![u1, u2],
                output: RemainsUnitId::mint(33),
                output_tag: tag(33),
                act_ref: digest(b"act-bad-reunite"),
                at: t_h(3),
            }),
            &mut sink,
        )
        .expect_err("cross-decedent reunite must refuse 752")
        .code(),
        752
    );

    // Planted negative 6: Receive leg without matching Give leg -> 126 UnilateralCustodyLeg.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::RecordReceiveLeg {
                leg_id: CustodyLegId::mint(50),
                occurrence: OccurrenceId::mint(50),
                unit: u1,
                receiver_holder: role("crematory_op"),
                tag: tag(1),
                to_location: loc(2, 1, false),
                at: t_h(3),
            }),
            &mut sink,
        )
        .expect_err("orphan Receive leg must refuse 126")
        .code(),
        126
    );

    // Planted negative 7: Give leg with swapped tag -> 121 IdentityChainBroken.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
                leg_id: CustodyLegId::mint(51),
                occurrence: OccurrenceId::mint(51),
                unit: u1,
                from_holder: role("director"),
                to_holder: role("crematory_op"),
                tag: tag(2), // u2's tag!
                from_location: loc(1, 1, true),
                countersign_by: t_h(5),
                at: t_h(3),
            }),
            &mut sink,
        )
        .expect_err("swapped tag on Give leg must refuse 121")
        .code(),
        121
    );

    // Valid Give leg on u1 -> u1 enters InTransfer.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
            leg_id: CustodyLegId::mint(52),
            occurrence: OccurrenceId::mint(52),
            unit: u1,
            from_holder: role("director"),
            to_holder: role("crematory_op"),
            tag: tag(1),
            from_location: loc(1, 1, true),
            countersign_by: t_h(5),
            at: t_h(3),
        }),
        &mut sink,
    )
    .expect("valid Give leg");

    // Planted negative 8: release while InTransfer -> 126 UnilateralCustodyLeg.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
                unit: u1,
                tag: tag(1),
                to_role: role("crematory_op"),
                destination_digest: digest(b"dest-1"),
                holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                release_act_ref: digest(b"rel"),
                at: t_h(4),
            }),
            &mut sink,
        )
        .expect_err("release while InTransfer must refuse 126")
        .code(),
        126
    );

    // Expire transfer window -> u1 becomes CustodyUnknown.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::MarkTransferExpired {
            unit: u1,
            discrepancy_id: DiscrepancyId::mint(700),
            at: t_h(6),
        }),
        &mut sink,
    )
    .expect("transfer expires to CustodyUnknown");
    assert!(matches!(
        proj.units[&u1].custody,
        CustodyState::CustodyUnknown { .. }
    ));

    // Planted negative 9: downstream move/release while CustodyUnknown -> 127 DecedentCustodyUnknown.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::MoveStorage {
                unit: u1,
                holder: role("director"),
                tag: tag(1),
                to_location: loc(1, 1, true),
                holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                at: t_h(7),
            }),
            &mut sink,
        )
        .expect_err("move while CustodyUnknown must refuse 127")
        .code(),
        127
    );

    // Licensed human closes discrepancy 700 -> restores InCustody.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::CloseDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(700),
            unit: u1,
            restored_holder: Some(role("director")),
            restored_location: Some(loc(1, 1, true)),
            act_ref: digest(b"act-close-700"),
            at: t_h(8),
        }),
        &mut sink,
    )
    .expect("close discrepancy restores custody");

    // Planted negative 10: release without stage-2 identity verification -> 124.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
                unit: u1,
                tag: tag(1),
                to_role: role("crematory_op"),
                destination_digest: digest(b"dest-1"),
                holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                release_act_ref: digest(b"rel"),
                at: t_h(9),
            }),
            &mut sink,
        )
        .expect_err("release without stage-2 must refuse 124")
        .code(),
        124
    );

    // Record stage-2 identity on u1.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
            unit: u1,
            tag: tag(1),
            act_ref: digest(b"act-s2"),
            at: t_h(9),
        }),
        &mut sink,
    )
    .expect("stage-2 verified");

    // Planted negative 11: open identity discrepancy blocks release -> 129 OpenIdentityDiscrepancy.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(701),
            kind: DiscrepancyKind::IdentityMismatch,
            unit: u1,
            at: t_h(10),
        }),
        &mut sink,
    )
    .expect("open identity discrepancy");
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
                unit: u1,
                tag: tag(1),
                to_role: role("crematory_op"),
                destination_digest: digest(b"dest-1"),
                holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                release_act_ref: digest(b"rel"),
                at: t_h(11),
            }),
            &mut sink,
        )
        .expect_err("open identity discrepancy must refuse 129")
        .code(),
        129
    );
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::CloseDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(701),
            unit: u1,
            restored_holder: None,
            restored_location: None,
            act_ref: digest(b"act-close-701"),
            at: t_h(11),
        }),
        &mut sink,
    )
    .expect("close 701");

    // Planted negative 12: open right-to-control objection (`G-OBJECTION`, never expires!) blocks release -> 128.
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::OpenObjection {
            objection_id: ObjectionId::mint(801),
            provider_case: pc1,
            at: t_h(12),
        }),
        &mut sink,
    )
    .expect("open objection");
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
                unit: u1,
                tag: tag(1),
                to_role: role("crematory_op"),
                destination_digest: digest(b"dest-1"),
                holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                release_act_ref: digest(b"rel"),
                at: t_h(500), // even 500 hours later, objection never expires!
            }),
            &mut sink,
        )
        .expect_err("open objection must refuse 128 regardless of elapsed time")
        .code(),
        128
    );
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::ResolveObjection {
            objection_id: ObjectionId::mint(801),
            provider_case: pc1,
            act_ref: digest(b"act-resolve-801"),
            at: t_h(13),
        }),
        &mut sink,
    )
    .expect("resolve objection");

    // Planted negative 13: release to wrong destination -> 753 UnitRecipientMismatch.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
                unit: u1,
                tag: tag(1),
                to_role: role("crematory_op"),
                destination_digest: digest(b"wrong-recipient"),
                holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                release_act_ref: digest(b"rel"),
                at: t_h(14),
            }),
            &mut sink,
        )
        .expect_err("wrong recipient must refuse 753")
        .code(),
        753
    );

    // Valid release succeeds, and second release of already-released u1 refuses 120!
    proj.apply_payload(
        &RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
            unit: u1,
            tag: tag(1),
            to_role: role("crematory_op"),
            destination_digest: digest(b"dest-1"),
            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
            release_act_ref: digest(b"rel-ok"),
            at: t_h(14),
        }),
        &mut sink,
    )
    .expect("valid release");
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
                unit: u1,
                tag: tag(1),
                to_role: role("crematory_op"),
                destination_digest: digest(b"dest-1"),
                holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                release_act_ref: digest(b"rel-dup"),
                at: t_h(15),
            }),
            &mut sink,
        )
        .expect_err("double release must refuse 120")
        .code(),
        120
    );

    // Planted negative 14: ambient holding clock exceeded on u2 (> 24h) -> 122 HoldingClockExceeded.
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Custody(CustodyEvent::MoveStorage {
                unit: u2,
                holder: role("director"),
                tag: tag(2),
                to_location: loc(1, 1, true),
                holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                at: t_h(31), // 30 hours since intake at t_h(1)
            }),
            &mut sink,
        )
        .expect_err("30h ambient must refuse 122")
        .code(),
        122
    );
}

#[test]
fn space_contract_and_trust_register_invariants_and_roundtrips() {
    let mut proj = WorldRegisterProjection::new();
    let mut sink = NoopRegisterTraceSink;

    let space = SpaceId::new(SiteId::mint(1), SectionId::mint(2), 14);
    let right1 = RightId::mint(10);
    let right2 = RightId::mint(11);
    let contract = ContractId::mint(500);
    let trust = TrustId::mint(900);
    let pc = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(1));
    let usd = FaUnitRef::usd();
    let pm = |cents: i128| PositiveMoney::new(Money::from_minor(usd.clone(), cents)).unwrap();

    // Space: develop -> cannot sell before DesignateSaleable (130) -> designate -> sell -> double-issue (134) -> inter -> over-capacity (135).
    let dev = RegisterPayload::Space(SpaceEvent::DevelopSpace {
        space,
        capacity: 1,
        project_id: 7,
        at: t_h(0),
    });
    assert_eq!(
        RegisterPayload::decode_canonical(&dev.to_canonical_bytes()).unwrap(),
        dev
    );
    proj.apply_payload(&dev, &mut sink).expect("develop space");

    let sell_early = RegisterPayload::Space(SpaceEvent::IssueRight {
        right: right1,
        space,
        holder: pkey(1),
        contract: Some(contract),
        slots: 1,
        act_ref: digest(b"act-sell"),
        at: t_h(1),
    });
    assert_eq!(
        proj.apply_payload(&sell_early, &mut sink)
            .expect_err("undesignated space must refuse 130")
            .code(),
        130
    );

    proj.apply_payload(
        &RegisterPayload::Space(SpaceEvent::DesignateSaleable {
            space,
            act_ref: digest(b"act-saleable"),
            at: t_h(2),
        }),
        &mut sink,
    )
    .expect("designate saleable");
    let before = proj.clone();
    let backdated = proj
        .apply_payload(&sell_early, &mut sink)
        .expect_err("a designation at hour 2 cannot permit a sale at hour 1");
    assert_eq!((backdated.code(), backdated.exit_code()), (130, 3));
    let catalog = RefusalCatalog::embedded_m0();
    let entry = &catalog.active_entries()[&backdated.code()];
    assert_eq!(
        entry.fix_hint,
        "`fdcare space propose-saleable`; a human designates"
    );
    let refusal = backdated.to_refusal();
    assert!(refusal.fix_cmd().is_none());
    assert!(matches!(
        refusal.recovery().class(),
        RecoveryClass::RequestHumanAct { .. }
    ));
    assert_eq!(
        refusal.fix_hint(),
        format!(
            "{} (planned command `fdcare space propose-saleable` unlocks post-M0)",
            entry.fix_hint
        )
    );
    assert_eq!(proj, before);
    let mut first_legal = sell_early.clone();
    let RegisterPayload::Space(SpaceEvent::IssueRight { at, .. }) = &mut first_legal else {
        panic!("expected a sale");
    };
    *at = t_h(2);
    proj.apply_payload(&first_legal, &mut sink)
        .expect("issue right1");
    assert_eq!(proj.rights[&right1].issued_at, t_h(2));
    assert_eq!(proj.applied_for(RegisterCellKind::Space), 3);
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Space(SpaceEvent::IssueRight {
                right: right2,
                space,
                holder: pkey(2),
                contract: None,
                slots: 1,
                act_ref: digest(b"act-double-sell"),
                at: t_h(3),
            }),
            &mut sink,
        )
        .expect_err("double-issue right must refuse 134")
        .code(),
        134
    );

    proj.apply_payload(
        &RegisterPayload::Space(SpaceEvent::RecordInterment {
            right: right1,
            space,
            provider_case: pc,
            unit: RemainsUnitId::mint(1),
            slot_index: 0,
            stage2_tag: tag(1),
            release_act_ref: digest(b"act-inter"),
            at: t_h(4),
        }),
        &mut sink,
    )
    .expect("inter slot 0");
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Space(SpaceEvent::RecordInterment {
                right: right1,
                space,
                provider_case: pc,
                unit: RemainsUnitId::mint(2),
                slot_index: 0,
                stage2_tag: tag(2),
                release_act_ref: digest(b"act-inter-2"),
                at: t_h(5),
            }),
            &mut sink,
        )
        .expect_err("over-capacity interment must refuse 135")
        .code(),
        135
    );

    // Contract: PII in cohort key refuses 175; unattested maturity refuses 179; valid lifecycle succeeds.
    let bad_cohort = RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract,
        operator: OperatorId::mint(1),
        purchaser: pkey(1),
        beneficiary: pkey(2),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        price_list: PriceListDigest::from_digest(digest(b"gpl-1")),
        contract_total: pm(500_000),
        cohort: CohortKey::mint("name=JaneDoe").unwrap(),
        act_ref: digest(b"act-exec"),
        at: t_h(1),
    });
    assert_eq!(
        proj.apply_payload(&bad_cohort, &mut sink)
            .expect_err("PII in cohort key must refuse 175")
            .code(),
        175
    );

    let exec_ok = RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract,
        operator: OperatorId::mint(1),
        purchaser: pkey(1),
        beneficiary: pkey(2),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        price_list: PriceListDigest::from_digest(digest(b"gpl-1")),
        contract_total: pm(500_000),
        cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
        act_ref: digest(b"act-exec"),
        at: t_h(1),
    });
    assert_eq!(
        RegisterPayload::decode_canonical(&exec_ok.to_canonical_bytes()).unwrap(),
        exec_ok
    );
    proj.apply_payload(&exec_ok, &mut sink)
        .expect("execute contract");
    proj.apply_payload(
        &RegisterPayload::Contract(ContractEvent::RecordPayment {
            contract,
            payment_id: 1,
            amount: pm(100_000),
            deposit_due_at: t_h(720),
            at: t_h(2),
        }),
        &mut sink,
    )
    .expect("record payment");
    assert_eq!(proj.applied_for(RegisterCellKind::Contract), 2);
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Contract(ContractEvent::RecordMaturityMatch {
                contract,
                provider_case: pc,
                decedent: dkey(1),
                occurrence: OccurrenceId::mint(1),
                attested_act_ref: None,
                at: t_h(3),
            }),
            &mut sink,
        )
        .expect_err("unattested maturity must refuse 179")
        .code(),
        179
    );
    let detached = RegisterPayload::Contract(ContractEvent::RecordMaturityMatch {
        contract,
        provider_case: pc,
        decedent: dkey(1),
        occurrence: OccurrenceId::mint(1),
        attested_act_ref: Some(digest(b"act-maturity-attested")),
        at: t_h(4),
    });
    let before = proj.clone();
    assert_eq!(
        proj.apply_payload(&detached, &mut sink)
            .expect_err("an opaque reference without a case cannot mature a contract")
            .code(),
        179
    );
    assert_eq!(proj, before);
    proj.apply_payload(
        &RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: pc,
            site: SiteId::mint(1),
            decedent: dkey(1),
            channel: CaseChannel::MaturedPreneed { contract },
            authorizing_role: role("authorizing_agent"),
            opened_at: t_h(2),
        }),
        &mut sink,
    )
    .expect("open the actual provider case");
    assert_eq!(
        proj.apply_payload(&detached, &mut sink)
            .expect_err("a known case still needs performed evidence")
            .code(),
        179
    );
    proj.apply_payload(
        &RegisterPayload::Contract(ContractEvent::ObserveSimMaturity(SimMaturityEvidence {
            contract,
            beneficiary: pkey(2),
            provider_case: pc,
            decedent: dkey(1),
            occurrence: OccurrenceId::mint(1),
            evidence_ref: digest(b"sim-beneficiary-evidence"),
            act_ref: digest(b"act-maturity-attested"),
            performed_at: t_h(3),
        })),
        &mut sink,
    )
    .expect("observe the completed Sim match");
    // The observation is a separate contract event. Only the subsequent
    // match can bind the case and change the status.
    assert_eq!(proj.applied_for(RegisterCellKind::Contract), 3);
    assert_eq!(proj.contracts[&contract].status, ContractStatusTag::Open);
    assert_eq!(proj.contracts[&contract].matched_case, None);
    proj.apply_payload(
        &RegisterPayload::Contract(ContractEvent::RecordMaturityMatch {
            contract,
            provider_case: pc,
            decedent: dkey(1),
            occurrence: OccurrenceId::mint(1),
            attested_act_ref: Some(digest(b"act-maturity-attested")),
            at: t_h(4),
        }),
        &mut sink,
    )
    .expect("attested maturity succeeds");
    assert_eq!(proj.contracts[&contract].status, ContractStatusTag::Matured);
    assert_eq!(proj.contracts[&contract].matched_case, Some(pc));
    assert_eq!(proj.contracts[&contract].matched_at, Some(t_h(4)));

    // Trust: PerpetualCare principal inviolable -> distribution exceeding net income refuses 142.
    let est_trust = RegisterPayload::Trust(TrustEvent::EstablishTrust {
        trust,
        kind: TrustKindTag::PerpetualCare,
        site: SiteId::mint(1),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        trustee_role: role("corporate_trustee"),
        currency: usd.clone(),
        at: t_h(0),
    });
    assert_eq!(
        RegisterPayload::decode_canonical(&est_trust.to_canonical_bytes()).unwrap(),
        est_trust
    );
    proj.apply_payload(&est_trust, &mut sink)
        .expect("establish trust");
    let deposit = |at| {
        RegisterPayload::Trust(TrustEvent::RecordDeposit {
            trust,
            source_contract: Some(contract),
            source_right: Some(right1),
            amount: pm(100_000),
            edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
            computed_digest: digest(b"deposit-calc-1"),
            at,
        })
    };
    let before = proj.clone();
    let early = proj
        .apply_payload(&deposit(t_h(1)), &mut sink)
        .expect_err("the original deposit precedes its right");
    assert_eq!((early.code(), early.exit_code()), (140, 3));
    assert_eq!(proj, before);
    proj.apply_payload(&deposit(t_h(2)), &mut sink)
    .expect("record principal deposit");
    proj.apply_payload(
        &RegisterPayload::Trust(TrustEvent::RecordIncomeOrGain {
            trust,
            signed_amount: Money::from_minor(usd.clone(), 5_000),
            flow_source_digest: digest(b"trustee-stmt-1"),
            at: t_h(2),
        }),
        &mut sink,
    )
    .expect("record income");
    assert_eq!(
        proj.apply_payload(
            &RegisterPayload::Trust(TrustEvent::RecordDistribution {
                trust,
                amount: pm(6_000), // exceeds 5_000 net income -> invades perpetual-care principal!
                act_ref: digest(b"act-dist-over"),
                at: t_h(3),
            }),
            &mut sink,
        )
        .expect_err("invading perpetual care principal must refuse 142")
        .code(),
        142
    );
    proj.apply_payload(
        &RegisterPayload::Trust(TrustEvent::RecordDistribution {
            trust,
            amount: pm(4_000),
            act_ref: digest(b"act-dist-ok"),
            at: t_h(3),
        }),
        &mut sink,
    )
    .expect("distribution within net income succeeds");
    assert_eq!(proj.trusts[&trust].balance_minor(), 101_000);

    // Verify all 5 register cell kinds are distinct and accounted for.
    assert_eq!(proj.applied_for(RegisterCellKind::Case), 1);
    assert_eq!(proj.applied_for(RegisterCellKind::Custody), 0);
    assert_eq!(proj.applied_for(RegisterCellKind::Space), 4);
    assert_eq!(proj.applied_for(RegisterCellKind::Contract), 4);
    assert_eq!(proj.applied_for(RegisterCellKind::Trust), 4);
    // Unused status variant roundtrip check.
    let st = RegisterPayload::Case(CaseEvent::UpdateStatus {
        provider_case: pc,
        status: CaseEpisodeStatus::Closed,
        recorded_at: t_h(10),
    });
    assert_eq!(
        RegisterPayload::decode_canonical(&st.to_canonical_bytes()).unwrap(),
        st
    );
}
