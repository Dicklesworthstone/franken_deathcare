//! Principal can only use sources visible to its own authenticated operation.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CohortKey, ContractId, Digest32, EditionId, OperatorId, PriceListDigest, RightId, RoleId,
    SectionId, SiteId, SpaceId, TenantId, TenantPartyKey, TrustId, WorldKind,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, CommitSequencer, InMemoryFaultStore, InvariantScopeId,
    LedgerWriter, NoopTraceSink, OperationId, PlannedCellWrite, RecordKind, RecordTime,
    SequencedOperationRequest,
};
use fdcare_ledger::registers::{
    FIVE_REGISTER_CELLS, FiveRegisterReplayKernel, RegisterLedgerEngine, cell_id_for_register,
    metadata_for_register_payload,
};
use fdcare_world::registers::{
    ContractEvent, NoopRegisterTraceSink, RegisterPayload as P, SpaceEvent, TrustEvent,
    TrustKindTag, WorldRegisterProjection as View,
};

const SIM: WorldKind = WorldKind::Sim;

fn store() -> InMemoryFaultStore {
    InMemoryFaultStore::new(b"sim-funding-cut")
}

fn tenant() -> TenantId {
    TenantId::mint("sim-funding").unwrap()
}

fn engine() -> RegisterLedgerEngine {
    RegisterLedgerEngine::new(SIM, tenant(), 1)
}

fn recorded() -> RecordTime {
    RecordTime::new(20, "sim_funding", 0).unwrap()
}

fn at(tick: i64) -> DcInstant {
    DcInstant::from_micros(tick)
}

fn usd(amount: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), amount)).unwrap()
}

fn evidence() -> Digest32 {
    Digest32::blake3(b"observed synthetic sale")
}

fn edition() -> EditionId {
    EditionId::mint("ED-US-TX-2026-V1").unwrap()
}

fn terms() -> TrustEvent {
    TrustEvent::EstablishTrust {
        trust: TrustId::mint(1),
        kind: TrustKindTag::PerpetualCare,
        site: SiteId::mint(1),
        edition: edition(),
        trustee_role: RoleId::mint("care_trustee").unwrap(),
        currency: FaUnitRef::usd(),
        at: at(0),
    }
}

fn sources(issue: i64) -> Vec<P> {
    let contract = ContractId::mint(1);
    let party = |n| TenantPartyKey::derive_from_salt_and_nonce(&[5; 32], &[n; 32]);
    let mut events = Vec::new();
    // Right 2 is always available. It cannot repair a credit citing right 1.
    for (n, t) in [(1_u32, issue), (2, 2)] {
        let space = SpaceId::new(SiteId::mint(1), SectionId::mint(3), n);
        events.extend([
            P::Space(SpaceEvent::DevelopSpace {
                space,
                capacity: 1,
                project_id: 1,
                at: at(0),
            }),
            P::Space(SpaceEvent::DesignateSaleable {
                space,
                act_ref: evidence(),
                at: at(1),
            }),
            P::Space(SpaceEvent::IssueRight {
                right: RightId::mint(u64::from(n)),
                space,
                holder: party(1),
                contract: (n == 1).then_some(contract),
                slots: 1,
                act_ref: evidence(),
                at: at(t),
            }),
        ]);
    }
    events.push(P::Contract(ContractEvent::ExecuteContract {
        contract,
        operator: OperatorId::mint(1),
        purchaser: party(1),
        beneficiary: party(2),
        edition: edition(),
        price_list: PriceListDigest::from_digest(evidence()),
        contract_total: usd(100_000),
        cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
        act_ref: evidence(),
        at: at(2),
    }));
    events.push(P::Trust(terms()));
    events
}

fn deposit(contract: Option<u64>, amount: i128) -> P {
    P::Trust(TrustEvent::RecordDeposit {
        trust: TrustId::mint(1),
        source_contract: contract.map(ContractId::mint),
        source_right: Some(RightId::mint(1)),
        amount: usd(amount),
        edition: edition(),
        computed_digest: evidence(),
        at: at(10),
    })
}

fn segments(store: &InMemoryFaultStore) -> Vec<Vec<u8>> {
    std::iter::once(CellId::OperationJournal)
        .chain(FIVE_REGISTER_CELLS)
        .map(|cell| store.raw_segment_bytes(SIM, cell, 1))
        .collect()
}

fn snapshot(store: &mut InMemoryFaultStore) -> (Anchor, View) {
    let anchor = engine().snapshot_anchor(store, &mut NoopTraceSink).unwrap();
    let (_, view) = engine()
        .verify_bit_identical_replay(store, &anchor, &mut NoopTraceSink)
        .unwrap();
    (anchor, view.state)
}

fn fold(events: &[P]) -> View {
    let mut typed = View::new();
    let mut decoded = View::new();
    for p in events {
        let digest = typed.apply_payload(p, &mut NoopRegisterTraceSink).unwrap();
        assert_eq!(
            decoded
                .apply_canonical_bytes(
                    p.cell_kind(),
                    &p.to_canonical_bytes(),
                    &mut NoopRegisterTraceSink
                )
                .unwrap(),
            digest
        );
        assert_eq!(typed, decoded);
    }
    typed
}

fn run(probe: bool) -> (Anchor, View, Vec<Vec<u8>>) {
    let mut s = store();
    let op = OperationId::from_label("sale-and-funding");
    let batch = |tick, amount| {
        let mut events = sources(tick);
        events.push(deposit(Some(1), amount));
        events
    };
    let empty = snapshot(&mut s);
    if probe {
        let bytes = segments(&s);
        for (tick, clock) in [
            (11, recorded()),
            (9, RecordTime::new(10, "sim_funding", 1).unwrap()),
        ] {
            s.clear_op_log();
            let err = engine()
                .commit_batch(&mut s, op, &batch(tick, 1250), clock, &mut NoopTraceSink)
                .expect_err("ineffective right or future deposit");
            assert_eq!((err.code(), err.exit_code()), (140, 3));
            assert!(s.op_log().is_empty());
            assert_eq!(segments(&s), bytes);
            assert_eq!(snapshot(&mut s), empty);
        }
    }
    let mut events = batch(9, 1250);
    let expected = fold(&events);
    // Pass TRUST first to exercise the register's actual cross-cell order.
    let mut input = events.clone();
    input.rotate_right(2);
    let receipt = engine()
        .commit_batch(&mut s, op, &input, recorded(), &mut NoopTraceSink)
        .unwrap();
    assert_eq!(receipt.published_records.len(), events.len());
    let first = snapshot(&mut s);
    assert_eq!(first.1, expected);
    let credit = deposit(None, 750);
    engine()
        .commit_event(
            &mut s,
            OperationId::from_label("later-credit"),
            &credit,
            recorded(),
            &mut NoopTraceSink,
        )
        .unwrap();
    events.push(credit);
    s.simulate_restart();
    let (anchor, replay) = snapshot(&mut s);
    assert_eq!(replay, fold(&events));
    assert_eq!(replay.trusts[&TrustId::mint(1)].principal_minor, 2_000);
    let bytes = segments(&s);
    s.clear_op_log();
    assert_eq!(
        engine()
            .commit_batch(&mut s, op, &input, recorded(), &mut NoopTraceSink)
            .unwrap(),
        receipt
    );
    let err = engine()
        .commit_batch(&mut s, op, &batch(9, 1251), recorded(), &mut NoopTraceSink)
        .expect_err("changed amount under the committed id");
    assert_eq!((err.code(), err.exit_code()), (231, 6));
    assert!(s.op_log().is_empty());
    assert_eq!(bytes, segments(&s));
    assert_eq!(
        engine()
            .verify_bit_identical_replay(&mut s, &first.0, &mut NoopTraceSink)
            .unwrap()
            .1
            .state,
        expected
    );
    assert_eq!(snapshot(&mut s), (anchor.clone(), replay.clone()));
    (anchor, replay, bytes)
}

#[test]
fn corrected_sale_and_credit_match_a_blank_run_at_every_cell_after_restart() {
    assert_eq!(run(true), run(false));
}

#[test]
fn care_opening_is_a_single_sim_posting_and_cannot_be_reissued() {
    let mut s = store();
    let opening = P::Trust(
        terms()
            .opening_care_principal(usd(41_200_000), at(1))
            .unwrap(),
    );
    let events = [P::Trust(terms()), opening.clone()];
    let id = OperationId::from_label("care-opening");
    let receipt = engine()
        .commit_batch(&mut s, id, &events, recorded(), &mut NoopTraceSink)
        .unwrap();
    s.simulate_restart();
    let before = snapshot(&mut s);
    assert_eq!(before.1, fold(&events));
    assert_eq!(
        engine()
            .commit_batch(&mut s, id, &events, recorded(), &mut NoopTraceSink)
            .unwrap(),
        receipt
    );
    let err = engine()
        .commit_event(
            &mut s,
            OperationId::from_label("reopen"),
            &opening,
            recorded(),
            &mut NoopTraceSink,
        )
        .expect_err("same opening under another operation");
    assert_eq!((err.code(), err.exit_code()), (140, 3));
    assert_eq!(snapshot(&mut s), before);
}

#[test]
fn a_care_opening_is_sim_only_at_intake_and_on_cold_replay() {
    let events = [
        P::Trust(terms()),
        P::Trust(
            terms()
                .opening_care_principal(usd(41_200_000), at(1))
                .unwrap(),
        ),
    ];
    let id = OperationId::from_label("sim-observation");
    let mut s = store();
    let mut shadow = RegisterLedgerEngine::new(WorldKind::Shadow, tenant(), 1);
    let empty = shadow.snapshot_anchor(&mut s, &mut NoopTraceSink).unwrap();
    s.clear_op_log();
    let err = shadow
        .commit_batch(&mut s, id, &events, recorded(), &mut NoopTraceSink)
        .unwrap_err();
    assert_eq!((err.code(), err.exit_code()), (140, 3));
    assert!(s.op_log().is_empty());
    assert_eq!(
        shadow.snapshot_anchor(&mut s, &mut NoopTraceSink).unwrap(),
        empty
    );

    engine()
        .commit_batch(&mut s, id, &events, recorded(), &mut NoopTraceSink)
        .unwrap();
    s.simulate_restart();
    let (anchor, projected) = snapshot(&mut s);
    assert_eq!(projected, fold(&events));
    assert_eq!(
        projected.trusts[&TrustId::mint(1)].principal_minor,
        41_200_000
    );
    let before = segments(&s);
    for mut kernel in [
        FiveRegisterReplayKernel::new(),
        FiveRegisterReplayKernel::for_world(WorldKind::Shadow),
    ] {
        fdcare_ledger::replay::replay_at_anchor(
            &mut s,
            SIM,
            &anchor,
            &engine().reader(),
            &mut [&mut kernel],
            &mut NoopTraceSink,
        )
        .unwrap();
        assert_eq!(kernel.staged_count(), events.len());
        let err = kernel.rebuild_projection().unwrap_err();
        assert_eq!((err.code(), err.exit_code()), (140, 3));
    }
    assert_eq!(segments(&s), before);
    assert_eq!(snapshot(&mut s), (anchor, projected));
}

#[test]
fn a_foreign_tenant_cannot_read_a_committed_sale_or_its_credit() {
    let mut s = store();
    let mut batch = sources(9);
    batch.push(deposit(Some(1), 1250));
    engine()
        .commit_batch(
            &mut s,
            OperationId::from_label("scoped-sale"),
            &batch,
            recorded(),
            &mut NoopTraceSink,
        )
        .unwrap();
    s.simulate_restart();
    let (anchor, projected) = snapshot(&mut s);
    assert_eq!(projected, fold(&batch));
    let before = segments(&s);
    s.clear_op_log();
    // This store has no named partition. The authenticated journal is the only
    // evidence that the reader and the recorded decision have different owners.
    let other = RegisterLedgerEngine::new(SIM, TenantId::mint("other-fund").unwrap(), 1);
    let reader = other.reader();
    let mut sink = NoopTraceSink;
    for err in [
        other.snapshot_anchor(&mut s, &mut sink).unwrap_err(),
        other.verify_all_cells(&mut s, &mut sink).unwrap_err(),
        reader
            .snapshot_anchor(&mut s, &[CellId::Space], &mut sink)
            .unwrap_err(),
        reader
            .snapshot_closed_anchor(&mut s, &[CellId::Trust], &mut sink)
            .unwrap_err(),
        reader
            .read_committed_records(&mut s, CellId::Contract, &mut sink)
            .unwrap_err(),
        reader
            .read_at_anchor(&mut s, CellId::Trust, &anchor, &mut sink)
            .unwrap_err(),
        reader
            .read_at_anchor(&mut s, CellId::OperationJournal, &anchor, &mut sink)
            .unwrap_err(),
    ] {
        assert_eq!((err.code(), err.exit_code()), (231, 6));
        assert!(!err.to_string().contains("other-fund"));
        assert!(!err.to_string().contains("sim-funding"));
    }
    let err = other
        .verify_bit_identical_replay(&mut s, &anchor, &mut sink)
        .unwrap_err();
    assert_eq!((err.code(), err.exit_code()), (231, 6));
    assert!(s.op_log().is_empty());
    assert_eq!(segments(&s), before);
    assert_eq!(snapshot(&mut s), (anchor, projected));
}

fn planted(s: &mut InMemoryFaultStore, p: &P, omit: Option<CellId>) {
    let mut seq = CommitSequencer::new(SIM, tenant(), 1);
    for cell in FIVE_REGISTER_CELLS {
        seq = seq.with_cell_epoch(cell, 1);
    }
    let mut reads = seq
        .snapshot_read_vector(s, &FIVE_REGISTER_CELLS, &mut NoopTraceSink)
        .unwrap();
    reads.retain(|r| Some(r.0) != omit);
    let request = SequencedOperationRequest {
        op: OperationId::from_label("imported-deposit"),
        reads,
        scopes: vec![InvariantScopeId::new("register:trust").unwrap()],
        writes: vec![PlannedCellWrite {
            cell: cell_id_for_register(p.cell_kind()),
            kind: RecordKind::ClaimCommit,
            body_bytes: p.to_canonical_bytes(),
            extra_deps: Vec::new(),
            recorded: recorded(),
            metadata: metadata_for_register_payload(p),
        }],
        lease: None,
        recorded: recorded(),
    };
    seq.submit(s, request, |_, _| Ok(()), &mut NoopTraceSink)
        .unwrap();
}

#[test]
fn authenticated_import_needs_an_owner_and_the_exact_source_cut() {
    let mut base = store();
    engine()
        .commit_batch(
            &mut base,
            OperationId::from_label("sources"),
            &sources(9),
            recorded(),
            &mut NoopTraceSink,
        )
        .unwrap();
    let prefix = snapshot(&mut base);
    let p = deposit(None, 1250);
    let mut valid = base.clone();
    planted(&mut valid, &p, None);
    let mut expected = sources(9);
    expected.push(p.clone());
    assert_eq!(snapshot(&mut valid).1, fold(&expected));
    for mode in 0..5 {
        let mut s = base.clone();
        match mode {
            0 => {
                let mut writer =
                    LedgerWriter::open(&mut s, SIM, CellId::Trust, 1, &mut NoopTraceSink).unwrap();
                writer
                    .append(
                        &mut s,
                        AppendRequest {
                            world: SIM,
                            kind: RecordKind::ClaimCommit,
                            body_bytes: p.to_canonical_bytes(),
                            deps: Vec::new(),
                            recorded: recorded(),
                            metadata: metadata_for_register_payload(&p),
                            expected_seq: None,
                        },
                        &mut NoopTraceSink,
                    )
                    .unwrap();
                writer.close(&mut s).unwrap();
            }
            1 => planted(&mut s, &p, Some(CellId::Contract)),
            2 => planted(&mut s, &p, Some(CellId::Space)),
            3 => planted(&mut s, &p, Some(CellId::Trust)),
            _ => planted(&mut s, &deposit(Some(9), 1250), None),
        }
        s.simulate_restart();
        engine()
            .verify_all_cells(&mut s, &mut NoopTraceSink)
            .unwrap();
        let anchor = engine()
            .snapshot_anchor(&mut s, &mut NoopTraceSink)
            .unwrap();
        let err = engine()
            .replay_at_anchor(&mut s, &anchor, &mut NoopTraceSink)
            .expect_err("a valid cell hash chain cannot authorize this deposit");
        assert_eq!((err.code(), err.exit_code()), (140, 3), "mode={mode}");
        assert_eq!(
            engine()
                .verify_bit_identical_replay(&mut s, &prefix.0, &mut NoopTraceSink)
                .unwrap()
                .1
                .state,
            prefix.1
        );
    }
}
