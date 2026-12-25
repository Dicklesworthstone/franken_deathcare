//! A refused care draw changes no persisted cell; the replayed account matches an independent sum of
//! the committed credits and debits after restart.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    ContractId, Digest32, EditionId, RoleId, SiteId, TenantId, TrustId, WorldKind,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{
    Anchor, CellId, InMemoryFaultStore, NoopTraceSink, OperationId, RecordTime,
};
use fdcare_ledger::registers::{FIVE_REGISTER_CELLS, RegisterLedgerEngine};
use fdcare_world::registers::{
    NoopRegisterTraceSink, RegisterPayload as P, TrustEvent, TrustKindTag,
    WorldRegisterProjection as View,
};

const SIM: WorldKind = WorldKind::Sim;
const PRINCIPAL: i128 = 100_000;

fn store() -> InMemoryFaultStore {
    InMemoryFaultStore::new(b"sim-care-debits")
}

fn engine() -> RegisterLedgerEngine {
    RegisterLedgerEngine::new(SIM, TenantId::mint("sim-care").unwrap(), 1)
}

fn recorded() -> RecordTime {
    RecordTime::new(20, "sim_care", 0).unwrap()
}

fn at(tick: i64) -> DcInstant {
    DcInstant::from_micros(tick)
}

fn usd(amount: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), amount)).unwrap()
}

fn trust() -> TrustId {
    TrustId::mint(1)
}

fn terms() -> TrustEvent {
    TrustEvent::EstablishTrust {
        trust: trust(),
        kind: TrustKindTag::PerpetualCare,
        site: SiteId::mint(1),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        trustee_role: RoleId::mint("care_trustee").unwrap(),
        currency: FaUnitRef::usd(),
        at: at(0),
    }
}

fn income(amount: i128, tick: i64) -> P {
    P::Trust(TrustEvent::RecordIncomeOrGain {
        trust: trust(),
        signed_amount: Money::from_minor(FaUnitRef::usd(), amount),
        flow_source_digest: Digest32::blake3(b"synthetic trustee statement"),
        at: at(tick),
    })
}

fn draws(amount: i128, tick: i64) -> [P; 3] {
    let (account, act_ref, when) = (trust(), Digest32::blake3(b"act"), at(tick));
    [
        P::Trust(TrustEvent::RecordWithdrawal {
            trust: account,
            amount: usd(amount),
            act_ref,
            at: when,
        }),
        P::Trust(TrustEvent::RecordDistribution {
            trust: account,
            amount: usd(amount),
            act_ref,
            at: when,
        }),
        P::Trust(TrustEvent::RecordRefund {
            trust: account,
            contract: ContractId::mint(1),
            amount: usd(amount),
            act_ref,
            at: when,
        }),
    ]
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
    let mut view = View::new();
    for p in events {
        view.apply_payload(p, &mut NoopRegisterTraceSink).unwrap();
    }
    view
}

/// Sums the committed events themselves, never the projection: principal from deposits, and signed
/// income less every withdrawal, distribution and refund.
fn sums(events: &[P]) -> (i128, i128) {
    let (mut principal, mut income_left) = (0, 0);
    for p in events {
        match p {
            P::Trust(TrustEvent::RecordDeposit { amount, .. }) => principal += amount.mantissa(),
            P::Trust(TrustEvent::RecordIncomeOrGain { signed_amount, .. }) => {
                income_left += signed_amount.mantissa();
            }
            P::Trust(
                TrustEvent::RecordWithdrawal { amount, .. }
                | TrustEvent::RecordDistribution { amount, .. }
                | TrustEvent::RecordRefund { amount, .. },
            ) => income_left -= amount.mantissa(),
            _ => {}
        }
    }
    (principal, income_left)
}

#[test]
fn a_refused_care_draw_changes_no_cell_and_a_later_eligible_draw_replays() {
    let mut s = store();
    let opening = terms()
        .opening_care_principal(usd(PRINCIPAL), at(1))
        .unwrap();
    let [_, paid, _] = draws(5_000, 3);
    let mut events = vec![P::Trust(terms()), P::Trust(opening), income(5_000, 2), paid];
    engine()
        .commit_batch(
            &mut s,
            OperationId::from_label("care-history"),
            &events,
            recorded(),
            &mut NoopTraceSink,
        )
        .unwrap();
    s.simulate_restart();
    let before = snapshot(&mut s);
    assert_eq!(before.1, fold(&events));
    let bytes = segments(&s);

    // The 5000 of income is already distributed. No debit of any kind may now take one unit.
    for (n, draw) in draws(1, 4).into_iter().enumerate() {
        s.clear_op_log();
        let err = engine()
            .commit_event(
                &mut s,
                OperationId::from_label(&format!("invade-{n}")),
                &draw,
                recorded(),
                &mut NoopTraceSink,
            )
            .expect_err("care principal backs no draw");
        assert_eq!((err.code(), err.exit_code()), (142, 3), "draw {n}");
        assert!(s.op_log().is_empty());
        assert_eq!(segments(&s), bytes);
        assert_eq!(snapshot(&mut s), before);
    }

    // New income can be drawn, exactly once and by any kind.
    let [withdrawal, _, refund] = draws(1_200, 6);
    let later = [income(1_200, 5), withdrawal];
    engine()
        .commit_batch(
            &mut s,
            OperationId::from_label("eligible"),
            &later,
            recorded(),
            &mut NoopTraceSink,
        )
        .unwrap();
    events.extend(later);
    s.simulate_restart();
    let after = snapshot(&mut s);
    let err = engine()
        .commit_event(
            &mut s,
            OperationId::from_label("reuse"),
            &refund,
            recorded(),
            &mut NoopTraceSink,
        )
        .expect_err("income already withdrawn");
    assert_eq!((err.code(), err.exit_code()), (142, 3));
    s.simulate_restart();
    let (anchor, replay) = snapshot(&mut s);
    assert_eq!((anchor, replay.clone()), after);
    assert_eq!(replay, fold(&events));
    let t = &replay.trusts[&trust()];
    assert_eq!(sums(&events), (PRINCIPAL, 0));
    assert_eq!(
        (t.principal_minor, t.checked_spendable_minor()),
        (PRINCIPAL, Some(0))
    );
    assert_eq!(t.balance_minor(), PRINCIPAL);
}

#[test]
fn income_and_debits_take_effect_by_their_own_instant_and_by_registration() {
    let mut s = store();
    let opening = terms()
        .opening_care_principal(usd(PRINCIPAL), at(1))
        .unwrap();
    let mut events = vec![P::Trust(terms()), P::Trust(opening)];
    engine()
        .commit_batch(
            &mut s,
            OperationId::from_label("care-opening"),
            &events,
            recorded(),
            &mut NoopTraceSink,
        )
        .unwrap();
    s.simulate_restart();
    let before = snapshot(&mut s);
    let bytes = segments(&s);
    let refused = |s: &mut InMemoryFaultStore, label: &str, batch: &[P], code: u16| {
        s.clear_op_log();
        let err = engine()
            .commit_batch(
                s,
                OperationId::from_label(label),
                batch,
                recorded(),
                &mut NoopTraceSink,
            )
            .expect_err(label);
        assert_eq!((err.code(), err.exit_code()), (code, 3), "{label}");
        assert!(s.op_log().is_empty(), "{label}");
        assert_eq!(segments(s), bytes, "{label}");
        assert_eq!(snapshot(s), before, "{label}");
    };

    // Income that takes effect after the debit funds none of it, though it arrives first in the batch.
    for (n, draw) in draws(2_500, 7).into_iter().enumerate() {
        refused(&mut s, &format!("early-{n}"), &[income(4_000, 8), draw], 142);
    }
    // Neither income nor a debit may take effect after registration at instant 20.
    refused(&mut s, "future-income", &[income(4_000, 21)], 140);
    for (n, draw) in draws(1, 21).into_iter().enumerate() {
        refused(&mut s, &format!("future-{n}"), &[income(4_000, 8), draw], 142);
    }

    // The same income effective by the debit funds it, and the replay agrees with the events' own sums.
    let [_, distribution, _] = draws(2_500, 8);
    let later = [income(4_000, 8), distribution];
    engine()
        .commit_batch(
            &mut s,
            OperationId::from_label("on-time"),
            &later,
            recorded(),
            &mut NoopTraceSink,
        )
        .unwrap();
    events.extend(later);
    s.simulate_restart();
    let (_, replay) = snapshot(&mut s);
    assert_eq!(replay, fold(&events));
    assert_eq!(sums(&events), (PRINCIPAL, 1_500));
    let t = &replay.trusts[&trust()];
    assert_eq!(t.checked_spendable_minor(), Some(1_500));
    assert_eq!(t.checked_spendable_at(at(7)), Some(0));
}
