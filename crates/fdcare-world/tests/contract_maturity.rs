//! Sim evidence is an input to the append-only register, never an agent act.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, Digest32, EditionId, OccurrenceId, OperatorId, PriceListDigest,
    RoleId, SiteId, TenantDecedentKey, TenantPartyKey,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CaseEvent, ContractEvent, ContractStatusTag as Status,
    NoopRegisterTraceSink, ProviderCaseId, RegisterCellKind, RegisterPayload, SimMaturityEvidence,
    WorldRegisterProjection,
};

fn at(t: i64) -> DcInstant {
    DcInstant::from_micros(t)
}

fn party(i: u8) -> TenantPartyKey {
    TenantPartyKey::derive_from_salt_and_nonce(&[19; 32], &[i; 32])
}

fn person(i: u8) -> TenantDecedentKey {
    TenantDecedentKey::derive_from_salt_and_nonce(&[20; 32], &[i; 32])
}

fn amount(n: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), n)).unwrap()
}

fn issue() -> RegisterPayload {
    RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract: ContractId::mint(9),
        operator: OperatorId::mint(1),
        purchaser: party(1),
        beneficiary: party(2),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        price_list: PriceListDigest::from_digest(Digest32::blake3(b"prices")),
        contract_total: amount(10_000),
        cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
        act_ref: Digest32::blake3(b"sim issue"),
        at: at(10),
    })
}

fn proof() -> SimMaturityEvidence {
    SimMaturityEvidence {
        contract: ContractId::mint(9),
        beneficiary: party(2),
        provider_case: ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(17)),
        decedent: person(3),
        occurrence: OccurrenceId::mint(41),
        evidence_ref: Digest32::blake3(b"sim supporting evidence"),
        act_ref: Digest32::blake3(b"sim performed attestation"),
        performed_at: at(30),
    }
}

fn open(p: SimMaturityEvidence) -> RegisterPayload {
    RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: p.provider_case,
        decedent: p.decedent,
        site: SiteId::mint(1),
        channel: CaseChannel::MaturedPreneed {
            contract: p.contract,
        },
        authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
        opened_at: at(20),
    })
}

fn case_status(p: SimMaturityEvidence, status: CaseEpisodeStatus, t: i64) -> RegisterPayload {
    RegisterPayload::Case(CaseEvent::UpdateStatus {
        provider_case: p.provider_case,
        status,
        recorded_at: at(t),
    })
}

fn observe(p: SimMaturityEvidence) -> RegisterPayload {
    RegisterPayload::Contract(ContractEvent::ObserveSimMaturity(p))
}

fn mature(p: SimMaturityEvidence, t: i64) -> RegisterPayload {
    RegisterPayload::Contract(ContractEvent::RecordMaturityMatch {
        contract: p.contract,
        provider_case: p.provider_case,
        decedent: p.decedent,
        occurrence: p.occurrence,
        attested_act_ref: Some(p.act_ref),
        at: at(t),
    })
}

fn update(status: Status, t: i64) -> RegisterPayload {
    RegisterPayload::Contract(ContractEvent::UpdateStatus {
        contract: proof().contract,
        status,
        act_ref: proof().act_ref,
        at: at(t),
    })
}

fn payment(id: u64, t: i64) -> RegisterPayload {
    RegisterPayload::Contract(ContractEvent::RecordPayment {
        contract: proof().contract,
        payment_id: id,
        amount: amount(500),
        deposit_due_at: at(t + 48),
        at: at(t),
    })
}

// All successful paths must survive the actual codec as well as typed application.
fn apply(state: &mut WorldRegisterProjection, p: &RegisterPayload) {
    let bytes = p.to_canonical_bytes();
    assert_eq!(&RegisterPayload::decode_canonical(&bytes).unwrap(), p);
    let mut direct = state.clone();
    direct.apply_payload(p, &mut NoopRegisterTraceSink).unwrap();
    state
        .apply_canonical_bytes(p.cell_kind(), &bytes, &mut NoopRegisterTraceSink)
        .unwrap();
    assert_eq!(*state, direct);
}

fn refuse(state: &mut WorldRegisterProjection, p: RegisterPayload, code: u16) {
    let before = state.clone();
    let err = state
        .apply_canonical_bytes(
            p.cell_kind(),
            &p.to_canonical_bytes(),
            &mut NoopRegisterTraceSink,
        )
        .expect_err("invalid event must not alter contract or counters");
    assert_eq!((err.code(), err.exit_code()), (code, 3), "{p:?}");
    assert_eq!(*state, before);
    assert_eq!(state.state_digest_v4(), before.state_digest_v4());
}

fn with_status(status: Status) -> WorldRegisterProjection {
    let mut state = WorldRegisterProjection::new();
    apply(&mut state, &issue());
    if matches!(status, Status::Matured | Status::Fulfilled) {
        for event in [open(proof()), observe(proof()), mature(proof(), 40)] {
            apply(&mut state, &event);
        }
    }
    if !matches!(status, Status::Open | Status::Matured) {
        apply(&mut state, &update(status, 50));
    }
    assert_eq!(state.contracts[&proof().contract].status, status);
    state
}

#[test]
fn all_status_pairs_and_terminal_payment_guards() {
    use Status::{Cancelled, Defaulted, Dormant, Fulfilled, Matured, Open, PaidUp, Transferred};
    let rows: &[(Status, &[Status])] = &[
        (Open, &[PaidUp, Defaulted, Dormant, Cancelled, Transferred]),
        (PaidUp, &[Dormant, Cancelled, Transferred]),
        (Cancelled, &[]),
        (Defaulted, &[Open, PaidUp, Dormant, Cancelled, Transferred]),
        (Dormant, &[Open, PaidUp, Defaulted, Cancelled, Transferred]),
        (Transferred, &[]),
        (Matured, &[Fulfilled]),
        (Fulfilled, &[]),
    ];
    for &(from, allowed) in rows {
        let initial = with_status(from);
        for &(to, _) in rows {
            let mut state = initial.clone();
            let event = update(to, 60);
            if allowed.contains(&to) {
                apply(&mut state, &event);
                let c = &state.contracts[&proof().contract];
                assert_eq!((c.status, c.status_at), (to, at(60)));
                refuse(&mut state, event.clone(), 176);
                refuse(&mut state, event, 176);
                refuse(&mut state, update(to, 61), 176);
            } else {
                refuse(&mut state, event, if to == Matured { 179 } else { 176 });
            }
        }
        let mut state = initial;
        if matches!(from, Cancelled | Transferred | Fulfilled) {
            refuse(&mut state, update(Open, 70), 176);
            refuse(&mut state, payment(7, 71), 176);
            refuse(&mut state, mature(proof(), 72), 176);
            assert!(state.contracts[&proof().contract].payment_ids.is_empty());
        }
    }
}

#[test]
fn provider_case_decedent_party_and_time_are_independent() {
    let p = proof();
    let mut state = with_status(Status::Open);
    refuse(&mut state, observe(p), 179);
    refuse(&mut state, mature(p, 40), 179);
    let other = SimMaturityEvidence {
        provider_case: ProviderCaseId::new(OperatorId::mint(2), p.provider_case.case_id),
        ..p
    };
    apply(&mut state, &open(other));
    refuse(&mut state, observe(p), 179);
    refuse(&mut state, observe(other), 179);
    apply(&mut state, &open(p));
    let wrong_person = SimMaturityEvidence {
        decedent: person(1),
        ..p
    };
    for e in [
        SimMaturityEvidence {
            beneficiary: party(1),
            ..p
        },
        wrong_person,
        SimMaturityEvidence {
            performed_at: at(19),
            ..p
        },
        SimMaturityEvidence {
            evidence_ref: Digest32::from_bytes([0; 32]),
            ..p
        },
        SimMaturityEvidence {
            act_ref: Digest32::from_bytes([0; 32]),
            ..p
        },
    ] {
        refuse(&mut state, observe(e), 179);
    }
    apply(&mut state, &observe(p));
    assert_eq!(state.contracts[&p.contract].matched_case, None);
    refuse(&mut state, update(Status::Matured, 40), 179);
    refuse(&mut state, mature(p, 29), 179);
    for e in [
        other,
        wrong_person,
        SimMaturityEvidence {
            occurrence: OccurrenceId::mint(42),
            ..p
        },
        SimMaturityEvidence {
            act_ref: Digest32::blake3(b"different match"),
            ..p
        },
    ] {
        refuse(&mut state, mature(e, 40), 179);
    }
    let mut disputed = state.clone();
    apply(
        &mut disputed,
        &RegisterPayload::Case(CaseEvent::UpdateStatus {
            provider_case: p.provider_case,
            status: CaseEpisodeStatus::Disputed,
            recorded_at: at(37),
        }),
    );
    refuse(&mut disputed, mature(p, 40), 179);
    apply(&mut state, &mature(p, 40));
    let second = SimMaturityEvidence {
        provider_case: ProviderCaseId::new(p.provider_case.provider, CaseId::mint(18)),
        decedent: person(5),
        occurrence: OccurrenceId::mint(43),
        act_ref: Digest32::blake3(b"replacement"),
        ..p
    };
    apply(&mut state, &open(second));
    refuse(&mut state, observe(second), 176);
    for item in [p, p, second] {
        refuse(&mut state, mature(item, 41), 176);
    }
    refuse(&mut state, update(Status::Fulfilled, 39), 176);
    apply(&mut state, &update(Status::Fulfilled, 50));
    let c = &state.contracts[&p.contract];
    assert_eq!(c.maturity_evidence, Some(p));
    assert_eq!(
        (c.matched_case, c.matched_at),
        (Some(p.provider_case), Some(at(40)))
    );
    assert_eq!((c.executed_at, c.status_at), (at(10), at(50)));
}

#[test]
fn reopening_preserves_each_dispute_interval_on_the_right_provider_case() {
    use CaseEpisodeStatus::{Disputed, Open};
    let p = proof();
    let other = SimMaturityEvidence {
        provider_case: ProviderCaseId::new(OperatorId::mint(2), p.provider_case.case_id),
        ..p
    };
    let mut state = with_status(Status::Open);
    apply(&mut state, &open(p));
    apply(&mut state, &open(other));
    apply(&mut state, &case_status(other, Disputed, 20));
    refuse(&mut state, case_status(p, Disputed, 19), 120);
    for t in [22, 29] {
        apply(&mut state, &case_status(p, Disputed, t));
        refuse(&mut state, case_status(p, Open, t - 1), 120);
        apply(&mut state, &case_status(p, Open, t + 3));
    }
    for t in [22, 23, 24, 29, 30, 31] {
        let e = SimMaturityEvidence {
            performed_at: at(t),
            ..p
        };
        refuse(&mut state, observe(e), 179);
    }
    for t in [20, 21, 25, 28, 32, 33] {
        let mut valid = state.clone();
        let e = SimMaturityEvidence {
            performed_at: at(t),
            ..p
        };
        apply(&mut valid, &observe(e));
        apply(&mut valid, &mature(e, 40));
        apply(&mut valid, &update(Status::Fulfilled, 50));
    }
}

#[test]
fn match_and_fulfilment_use_their_effective_instant_and_current_status() {
    use CaseEpisodeStatus::{Disputed, Open};
    let p = proof();
    let mut state = with_status(Status::Open);
    apply(&mut state, &open(p));
    for status in [Disputed, Disputed, Open] {
        apply(&mut state, &case_status(p, status, 30));
    }
    apply(&mut state, &observe(p));
    apply(&mut state, &case_status(p, Disputed, 35));
    refuse(&mut state, mature(p, 34), 179);
    apply(&mut state, &case_status(p, Open, 40));
    for t in [35, 39] {
        refuse(&mut state, mature(p, t), 179);
    }
    apply(&mut state, &mature(p, 40));
    apply(&mut state, &case_status(p, Disputed, 45));
    refuse(&mut state, update(Status::Fulfilled, 44), 179);
    apply(&mut state, &case_status(p, Open, 50));
    for t in [45, 49] {
        refuse(&mut state, update(Status::Fulfilled, t), 179);
    }
    apply(&mut state, &update(Status::Fulfilled, 50));
}

#[test]
fn settlement_rechecks_disputes_recorded_since_the_original_match() {
    use CaseEpisodeStatus::{Disputed, Open};
    for start in [30, 40] {
        let mut state = with_status(Status::Matured);
        apply(&mut state, &case_status(proof(), Disputed, start));
        apply(&mut state, &case_status(proof(), Open, start + 1));
        refuse(&mut state, update(Status::Fulfilled, 50), 179);
        assert_eq!(state.contracts[&proof().contract].matched_at, Some(at(40)));
    }
}

#[test]
fn a_failed_payment_never_reserves_its_id_or_allocates_twice() {
    let mut state = with_status(Status::Open);
    refuse(&mut state, payment(3, 9), 176);
    apply(&mut state, &payment(3, 15));
    for duplicate in [payment(3, 15), payment(3, 15), payment(3, 16)] {
        refuse(&mut state, duplicate, 176);
    }
    refuse(&mut state, update(Status::PaidUp, 14), 176);
    apply(&mut state, &update(Status::PaidUp, 18));
    refuse(&mut state, payment(4, 19), 176);
    refuse(&mut state, update(Status::Matured, 35), 179);
    for event in [open(proof()), observe(proof()), mature(proof(), 40)] {
        apply(&mut state, &event);
    }
    let c = &state.contracts[&proof().contract];
    assert_eq!(c.payment_ids.len(), 1);
    assert_eq!(c.payments_minor_total, 500);
}

#[test]
fn match_occurrence_changes_the_new_digest_and_truncated_evidence_never_decodes() {
    let p = proof();
    let bytes = observe(p).to_canonical_bytes();
    for length in 0..bytes.len() {
        assert!(RegisterPayload::decode_canonical(&bytes[..length]).is_err());
    }
    let mut extra = bytes;
    extra.push(0);
    assert!(RegisterPayload::decode_canonical(&extra).is_err());
    let projection = |proof: SimMaturityEvidence| {
        let mut state = with_status(Status::Open);
        for event in [open(proof), observe(proof), mature(proof, 40)] {
            apply(&mut state, &event);
        }
        state
    };
    let a = projection(p);
    let b = projection(SimMaturityEvidence {
        occurrence: OccurrenceId::mint(72),
        ..p
    });
    assert_eq!(a.state_digest_v3(), b.state_digest_v3());
    assert_ne!(a.state_digest_v4(), b.state_digest_v4());
    assert_ne!(
        a.cell_state_digest_v4(RegisterCellKind::Contract),
        b.cell_state_digest_v4(RegisterCellKind::Contract)
    );
    assert_eq!(
        a.cell_state_digest_v4(RegisterCellKind::Case),
        a.cell_state_digest_v3(RegisterCellKind::Case)
    );
}
