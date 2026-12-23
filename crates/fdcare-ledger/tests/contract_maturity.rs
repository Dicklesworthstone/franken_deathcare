//! M0 Sim maturity crosses the actual CELL-OPJ, CELL-CASE and CELL-CONTRACT paths.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, Digest32, EditionId, OccurrenceId, OperatorId, PriceListDigest,
    RoleId, SiteId, TenantDecedentKey, TenantId, TenantPartyKey, WorldKind,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::RetentionClass;
use fdcare_ledger::ledger::{
    Anchor, CellId, InMemoryFaultStore, NoopTraceSink, OperationId, RecordTime,
    SequencedCommitReceipt,
};
use fdcare_ledger::registers::{
    FiveRegisterReplayKernel, RegisterLedgerEngine, RegisterLedgerError,
    metadata_for_register_payload,
};
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CaseEvent, ContractEvent, ContractStatusTag, ProviderCaseId,
    RegisterPayload, SimMaturityEvidence, WorldRegisterProjection,
};

fn engine(world: WorldKind) -> RegisterLedgerEngine {
    RegisterLedgerEngine::new(world, TenantId::mint("maturity-sim").unwrap(), 1)
}

fn recorded(us: i64) -> RecordTime {
    RecordTime::new(us, "sim_contract_clock", 0).unwrap()
}

fn proof() -> SimMaturityEvidence {
    SimMaturityEvidence {
        contract: ContractId::mint(81),
        beneficiary: TenantPartyKey::derive_from_salt_and_nonce(&[4; 32], &[2; 32]),
        provider_case: ProviderCaseId::new(OperatorId::mint(8), CaseId::mint(1)),
        decedent: TenantDecedentKey::derive_from_salt_and_nonce(&[5; 32], &[3; 32]),
        occurrence: OccurrenceId::mint(7),
        evidence_ref: Digest32::blake3(b"sim supporting record"),
        act_ref: Digest32::blake3(b"sim attestation"),
        performed_at: DcInstant::from_micros(30),
    }
}

fn money(n: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), n)).unwrap()
}

fn issue() -> RegisterPayload {
    let e = proof();
    RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract: e.contract,
        operator: e.provider_case.provider,
        purchaser: TenantPartyKey::derive_from_salt_and_nonce(&[4; 32], &[1; 32]),
        beneficiary: e.beneficiary,
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        price_list: PriceListDigest::from_digest(Digest32::blake3(b"list")),
        contract_total: money(25_000),
        cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
        act_ref: Digest32::blake3(b"executed"),
        at: DcInstant::from_micros(10),
    })
}

fn batch(occurrence: OccurrenceId) -> Vec<RegisterPayload> {
    let e = proof();
    // Supply the case last. Its cell must be applied before the contract cell on both paths.
    vec![
        RegisterPayload::Contract(ContractEvent::RecordPayment {
            contract: e.contract,
            payment_id: 27,
            amount: money(500),
            deposit_due_at: DcInstant::from_micros(50),
            at: DcInstant::from_micros(15),
        }),
        RegisterPayload::Contract(ContractEvent::ObserveSimMaturity(e)),
        RegisterPayload::Contract(ContractEvent::RecordMaturityMatch {
            contract: e.contract,
            provider_case: e.provider_case,
            decedent: e.decedent,
            occurrence,
            attested_act_ref: Some(e.act_ref),
            at: DcInstant::from_micros(40),
        }),
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: e.provider_case,
            site: SiteId::mint(8),
            decedent: e.decedent,
            channel: CaseChannel::MaturedPreneed {
                contract: e.contract,
            },
            authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
            opened_at: DcInstant::from_micros(20),
        }),
    ]
}

fn commit(
    store: &mut InMemoryFaultStore,
    id: &str,
    events: &[RegisterPayload],
    time: RecordTime,
) -> Result<SequencedCommitReceipt, RegisterLedgerError> {
    engine(WorldKind::Sim).commit_batch(
        store,
        OperationId::from_label(id),
        events,
        time,
        &mut NoopTraceSink,
    )
}

fn anchor(store: &mut InMemoryFaultStore) -> Anchor {
    engine(WorldKind::Sim)
        .snapshot_anchor(store, &mut NoopTraceSink)
        .unwrap()
}

fn read(store: &mut InMemoryFaultStore, point: &Anchor) -> WorldRegisterProjection {
    engine(WorldKind::Sim)
        .verify_bit_identical_replay(store, point, &mut NoopTraceSink)
        .unwrap()
        .1
        .state
}

fn initial() -> InMemoryFaultStore {
    let mut store = InMemoryFaultStore::new(b"maturity-integration-sim");
    commit(&mut store, "issue", &[issue()], recorded(11)).unwrap();
    store
}

#[test]
fn atomic_case_and_contract_match_or_reject_without_consuming_payment() {
    let mut store = initial();
    let before = anchor(&mut store);
    let initial = read(&mut store, &before);
    let expected = proof();
    let good = batch(expected.occurrence);
    let label = metadata_for_register_payload(&good[1]);
    assert!(label.carries_pseudonymous_keys);
    assert_eq!(label.retention, Some(RetentionClass::ContractObligation));
    assert!(!label.purpose.is_empty());
    let mut early = good.clone();
    early.swap(1, 2);
    for (bad, time) in [
        (batch(OccurrenceId::mint(8)), recorded(42)),
        (early, recorded(42)),
        (good[..3].to_vec(), recorded(42)),
        (good.clone(), recorded(39)),
        (good.clone(), RecordTime::new(41, "bounded", 2).unwrap()),
    ] {
        let refusal = commit(&mut store, "match", &bad, time).unwrap_err();
        assert_eq!((refusal.code(), refusal.exit_code()), (179, 3));
        assert_eq!(anchor(&mut store), before);
        assert_eq!(read(&mut store, &before), initial);
    }
    let receipt = commit(&mut store, "match", &good, recorded(42)).unwrap();
    assert_eq!(receipt.published_records.len(), 4);
    let after = anchor(&mut store);
    // Heads identify the final zero-based sequence, not the number of records.
    assert_eq!(after.hwm(CellId::OperationJournal).unwrap().0, 1);
    assert_eq!(after.hwm(CellId::Case).unwrap().0, 0);
    assert_eq!(after.hwm(CellId::Contract).unwrap().0, 3);
    let observed = read(&mut store, &after);
    let c = &observed.contracts[&expected.contract];
    assert_eq!(c.maturity_evidence, Some(expected));
    assert_eq!(c.matched_case, Some(expected.provider_case));
    assert_eq!(c.status, ContractStatusTag::Matured);
    assert_eq!(c.payments_minor_total, 500);
    assert_eq!(c.payment_ids.iter().copied().collect::<Vec<_>>(), vec![27]);
    assert_eq!(c.status_at.as_micros(), 40);
    assert_eq!(read(&mut store, &before), initial);
    for _ in 0..2 {
        let original = commit(&mut store, "match", &good, recorded(42)).unwrap();
        assert_eq!(original, receipt);
    }
    let duplicate_case = commit(&mut store, "different-match", &good, recorded(42)).unwrap_err();
    assert_eq!(
        (duplicate_case.code(), duplicate_case.exit_code()),
        (120, 3)
    );
    let duplicate = RegisterPayload::Contract(ContractEvent::RecordPayment {
        contract: expected.contract,
        payment_id: 27,
        amount: money(500),
        deposit_due_at: DcInstant::from_micros(55),
        at: DcInstant::from_micros(43),
    });
    let err = commit(&mut store, "duplicate-payment", &[duplicate], recorded(44)).unwrap_err();
    assert_eq!((err.code(), err.exit_code()), (176, 3));
    let conflicting = commit(
        &mut store,
        "another-match",
        &batch(OccurrenceId::mint(11))[2..3],
        recorded(43),
    )
    .unwrap_err();
    assert_eq!((conflicting.code(), conflicting.exit_code()), (176, 3));
    assert_eq!(anchor(&mut store), after);
    assert_eq!(read(&mut store, &after), observed);
}

#[test]
fn disputed_intervals_survive_atomic_retry_and_later_registration() {
    use CaseEpisodeStatus::{Disputed, Open};
    let mut store = initial();
    let before = anchor(&mut store);
    let proof = proof();
    let status = |status, t| {
        RegisterPayload::Case(CaseEvent::UpdateStatus {
            provider_case: proof.provider_case,
            status,
            recorded_at: DcInstant::from_micros(t),
        })
    };
    let events = |start, end| {
        let mut events = batch(proof.occurrence);
        events.extend([status(Disputed, start), status(Open, end)]);
        events
    };
    let bounded = || RecordTime::new(44, "bounded", 2).unwrap();
    for (start, end, code) in [
        (19, 25, 120),
        (25, 24, 120),
        (29, 31, 179),
        (39, 41, 179),
        (41, 43, 120),
    ] {
        let err = commit(&mut store, "match", &events(start, end), bounded()).unwrap_err();
        assert_eq!((err.code(), err.exit_code()), (code, 3));
        assert_eq!(anchor(&mut store), before);
    }
    let good = events(41, 42);
    let receipt = commit(&mut store, "match", &good, bounded()).unwrap();
    let after = anchor(&mut store);
    let matched = read(&mut store, &after);
    assert_eq!(matched.cases[&proof.provider_case].status, Open);
    assert_eq!(matched.contracts[&proof.contract].payments_minor_total, 500);
    let settle = |t| {
        [RegisterPayload::Contract(ContractEvent::UpdateStatus {
            contract: proof.contract,
            status: ContractStatusTag::Fulfilled,
            act_ref: proof.act_ref,
            at: DcInstant::from_micros(t),
        })]
    };
    let err = commit(&mut store, "settle", &settle(41), recorded(50)).unwrap_err();
    assert_eq!((err.code(), err.exit_code()), (179, 3));
    assert_eq!(anchor(&mut store), after);
    let paid = commit(&mut store, "settle", &settle(42), recorded(50)).unwrap();
    let final_point = anchor(&mut store);
    for _ in 0..2 {
        assert_eq!(
            commit(&mut store, "match", &good, bounded()).unwrap(),
            receipt
        );
        assert_eq!(
            commit(&mut store, "settle", &settle(42), recorded(50)).unwrap(),
            paid
        );
    }
    assert_eq!(read(&mut store, &after), matched);
    assert_eq!(anchor(&mut store), final_point);
    let final_state = read(&mut store, &final_point);
    let c = &final_state.contracts[&proof.contract];
    assert_eq!(c.status, ContractStatusTag::Fulfilled);
    assert_eq!(c.payments_minor_total, 500);
    assert_eq!(c.payment_ids.len(), 1);
}

#[test]
fn a_sim_observation_is_never_shadow_authority() {
    let mut store = InMemoryFaultStore::new(b"maturity-shadow");
    let refusal = engine(WorldKind::Shadow)
        .commit_event(
            &mut store,
            OperationId::from_label("shadow-proof"),
            &RegisterPayload::Contract(ContractEvent::ObserveSimMaturity(proof())),
            recorded(31),
            &mut NoopTraceSink,
        )
        .unwrap_err();
    assert_eq!((refusal.code(), refusal.exit_code()), (179, 3));
    let mut committed = initial();
    commit(
        &mut committed,
        "accepted",
        &batch(proof().occurrence),
        recorded(42),
    )
    .unwrap();
    let point = anchor(&mut committed);
    let reader = engine(WorldKind::Sim).reader();
    for mut kernel in [
        FiveRegisterReplayKernel::new(),
        FiveRegisterReplayKernel::for_world(WorldKind::Shadow),
    ] {
        fdcare_ledger::replay::replay_at_anchor(
            &mut committed,
            WorldKind::Sim,
            &point,
            &reader,
            &mut [&mut kernel],
            &mut NoopTraceSink,
        )
        .unwrap();
        assert_eq!(kernel.staged_count(), 5);
        let err = kernel.rebuild_projection().unwrap_err();
        assert_eq!((err.code(), err.exit_code()), (179, 3));
    }
}

#[test]
fn recovery_after_every_partial_publication_preserves_one_effective_match() {
    let mut clean = initial();
    let events = batch(proof().occurrence);
    commit(&mut clean, "apply", &events, recorded(42)).unwrap();
    let expected = anchor(&mut clean);
    let state = read(&mut clean, &expected);
    for cut in 0..events.len() {
        let mut store = initial();
        let crash = engine(WorldKind::Sim)
            .commit_batch_with_crash_after_publishes(
                &mut store,
                OperationId::from_label("apply"),
                &events,
                recorded(42),
                cut,
                &mut NoopTraceSink,
            )
            .unwrap_err();
        assert_eq!(crash.code(), 235);
        store.simulate_restart();
        let partial = anchor(&mut store);
        engine(WorldKind::Sim)
            .verify_all_cells(&mut store, &mut NoopTraceSink)
            .unwrap();
        let err = engine(WorldKind::Sim)
            .replay_at_anchor(&mut store, &partial, &mut NoopTraceSink)
            .unwrap_err();
        assert_eq!((err.code(), err.exit_code()), (121, 3));
        for todo in [events.len() - cut, 0] {
            let report = engine(WorldKind::Sim)
                .recover_and_republish(&mut store, &mut NoopTraceSink)
                .unwrap();
            assert_eq!(report.republished_writes, todo);
            assert_eq!(anchor(&mut store), expected);
            assert_eq!(read(&mut store, &expected), state);
        }
    }
}
