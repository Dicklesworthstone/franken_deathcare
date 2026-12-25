//! One checked source-of-funds rule governs every withdrawal, distribution and refund. Perpetual-care
//! principal backs no draw of any kind at M0; other accounts draw on their balance.
#![forbid(unsafe_code)]

use TrustKindTag::{PerpetualCare, PreneedFuneral};
use fdcare_core::ids::{
    CohortKey, ContractId, Digest32, EditionId, OperatorId, PriceListDigest, RoleId, SiteId,
    TenantPartyKey, TrustId,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    ContractEvent, NoopRegisterTraceSink, RegisterCellKind, RegisterPayload as P, TrustEvent,
    TrustKindTag, WorldRegisterProjection as View,
};

const PRINCIPAL: i128 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Draw {
    Withdrawal,
    Distribution,
    Refund,
}

const DRAWS: [Draw; 3] = [Draw::Withdrawal, Draw::Distribution, Draw::Refund];

fn at(tick: i64) -> DcInstant {
    DcInstant::from_micros(tick)
}

fn trust() -> TrustId {
    TrustId::mint(1)
}

fn money(unit: FaUnitRef, amount: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(unit, amount)).unwrap()
}

fn edition() -> EditionId {
    EditionId::mint("ED-US-TX-2026-V1").unwrap()
}

fn establish(kind: TrustKindTag) -> TrustEvent {
    TrustEvent::EstablishTrust {
        trust: trust(),
        kind,
        site: SiteId::mint(1),
        edition: edition(),
        trustee_role: RoleId::mint("trustee").unwrap(),
        currency: FaUnitRef::usd(),
        at: at(1),
    }
}

fn debit(kind: Draw, account: TrustId, unit: FaUnitRef, amount: i128, tick: i64) -> P {
    let (amount, when, act_ref) = (
        money(unit, amount),
        at(tick),
        Digest32::blake3(&tick.to_le_bytes()),
    );
    P::Trust(match kind {
        Draw::Withdrawal => TrustEvent::RecordWithdrawal {
            trust: account,
            amount,
            act_ref,
            at: when,
        },
        Draw::Distribution => TrustEvent::RecordDistribution {
            trust: account,
            amount,
            act_ref,
            at: when,
        },
        Draw::Refund => TrustEvent::RecordRefund {
            trust: account,
            contract: ContractId::mint(1),
            amount,
            act_ref,
            at: when,
        },
    })
}

fn draw(kind: Draw, amount: i128, tick: i64) -> P {
    debit(kind, trust(), FaUnitRef::usd(), amount, tick)
}

fn income(signed: i128, tick: i64) -> P {
    P::Trust(TrustEvent::RecordIncomeOrGain {
        trust: trust(),
        signed_amount: Money::from_minor(FaUnitRef::usd(), signed),
        flow_source_digest: Digest32::blake3(b"synthetic trustee statement"),
        at: at(tick),
    })
}

/// The oracle: principal carried apart from cumulative signed income less every charge against that
/// income, kept without the projection or its arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Funds {
    care: bool,
    principal: i128,
    income_left: i128,
}

impl Funds {
    const fn spendable(self) -> i128 {
        if self.care {
            self.income_left
        } else {
            self.principal + self.income_left
        }
    }

    /// Whether the draw is lawful, charging it if so.
    fn draw(&mut self, amount: i128) -> bool {
        let lawful = amount <= self.spendable();
        if lawful {
            self.income_left -= amount;
        }
        lawful
    }
}

/// Apply on the typed and canonical paths together. A refusal must leave every balance, applied count
/// and state digest as it was; it returns the refusal's code and exit.
fn apply(view: &mut View, payload: &P) -> Result<(), (u16, u8)> {
    let before = view.clone();
    let bytes = payload.to_canonical_bytes();
    assert_eq!(&P::decode_canonical(&bytes).unwrap(), payload);
    let mut decoded = before.clone();
    let typed = view.apply_payload(payload, &mut NoopRegisterTraceSink);
    let canonical =
        decoded.apply_canonical_bytes(payload.cell_kind(), &bytes, &mut NoopRegisterTraceSink);
    assert_eq!(typed, canonical);
    assert_eq!(*view, decoded);
    match typed {
        Ok(_) => {
            assert_eq!(view.total_applied(), before.total_applied() + 1);
            Ok(())
        }
        Err(err) => {
            assert_eq!(*view, before);
            assert_eq!(view.state_digest(), before.state_digest());
            assert_eq!(
                view.applied_for(RegisterCellKind::Trust),
                before.applied_for(RegisterCellKind::Trust)
            );
            Err((err.code(), err.exit_code()))
        }
    }
}

/// An account holding `principal`, then the given signed income. A care account opens with its single
/// observed Sim balance; a preneed account is funded by one sale.
fn account(kind: TrustKindTag, principal: i128, incomes: &[i128]) -> (View, Funds) {
    let mut view = View::new();
    let terms = establish(kind);
    let opening = (kind == PerpetualCare).then(|| {
        terms
            .opening_care_principal(money(FaUnitRef::usd(), principal), at(2))
            .unwrap()
    });
    apply(&mut view, &P::Trust(terms)).unwrap();
    if let Some(opening) = opening {
        apply(&mut view, &P::Trust(opening)).unwrap();
    } else {
        let party = |n| TenantPartyKey::derive_from_salt_and_nonce(&[1; 32], &[n; 32]);
        let sale = ContractEvent::ExecuteContract {
            contract: ContractId::mint(1),
            operator: OperatorId::mint(1),
            purchaser: party(1),
            beneficiary: party(2),
            edition: edition(),
            price_list: PriceListDigest::from_digest(Digest32::blake3(b"price list")),
            contract_total: money(FaUnitRef::usd(), principal),
            cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
            act_ref: Digest32::blake3(b"sale"),
            at: at(2),
        };
        apply(&mut view, &P::Contract(sale)).unwrap();
        let deposit = TrustEvent::RecordDeposit {
            trust: trust(),
            source_contract: Some(ContractId::mint(1)),
            source_right: None,
            amount: money(FaUnitRef::usd(), principal),
            edition: edition(),
            computed_digest: Digest32::blake3(b"deposit computation"),
            at: at(2),
        };
        apply(&mut view, &P::Trust(deposit)).unwrap();
    }
    let mut funds = Funds {
        care: kind == PerpetualCare,
        principal,
        income_left: 0,
    };
    for &signed in incomes {
        apply(&mut view, &income(signed, 3)).unwrap();
        funds.income_left += signed;
    }
    check(&view, funds);
    (view, funds)
}

fn care(incomes: &[i128]) -> (View, Funds) {
    account(PerpetualCare, PRINCIPAL, incomes)
}

/// The projection agrees with the oracle, and its unchecked balance with its checked one.
fn check(view: &View, funds: Funds) {
    let t = &view.trusts[&trust()];
    assert_eq!(t.principal_minor, funds.principal);
    let debits = t.checked_debits_minor().unwrap();
    assert_eq!(t.income_minor - debits, funds.income_left);
    assert_eq!(t.checked_spendable_minor(), Some(funds.spendable()));
    assert_eq!(
        t.checked_balance_minor(),
        Some(funds.principal + funds.income_left)
    );
    assert_eq!(t.checked_balance_minor(), Some(t.balance_minor()));
}

#[test]
fn care_principal_backs_no_draw_of_any_kind() {
    for kind in DRAWS {
        // Without income, one minor unit would come out of principal.
        let (mut view, funds) = care(&[]);
        assert_eq!(apply(&mut view, &draw(kind, 1, 10)), Err((142, 3)), "{kind:?}");
        check(&view, funds);

        // A loss authorizes nothing and leaves principal whole.
        let (mut view, funds) = care(&[-3_000]);
        assert_eq!(apply(&mut view, &draw(kind, 1, 10)), Err((142, 3)), "{kind:?}");
        check(&view, funds);
        assert_eq!(view.trusts[&trust()].principal_minor, PRINCIPAL);

        // Income bounds every kind of draw, and the lawful draw leaves the principal.
        let (mut view, mut funds) = care(&[5_000]);
        assert_eq!(
            apply(&mut view, &draw(kind, 5_001, 10)),
            Err((142, 3)),
            "{kind:?}"
        );
        apply(&mut view, &draw(kind, 5_000, 11)).unwrap();
        assert!(funds.draw(5_000));
        check(&view, funds);
        assert_eq!(view.trusts[&trust()].balance_minor(), PRINCIPAL);

        // The income is spent; no kind of debit can draw on it again.
        for next in DRAWS {
            assert_eq!(
                apply(&mut view, &draw(next, 1, 12)),
                Err((142, 3)),
                "{kind:?} then {next:?}"
            );
        }
        check(&view, funds);
    }
}

#[test]
fn every_ordered_pair_of_draws_meets_the_oracle_at_the_remainder() {
    for (kind, first) in [(PerpetualCare, 2_000), (PreneedFuneral, 40_000)] {
        for a in DRAWS {
            for b in DRAWS {
                for delta in [-1, 0, 1] {
                    let (mut view, mut funds) = account(kind, PRINCIPAL, &[5_000, -1_500, 2_500]);
                    apply(&mut view, &draw(a, first, 10)).unwrap();
                    assert!(funds.draw(first));
                    let amount = funds.spendable() + delta;
                    let lawful = funds.draw(amount);
                    assert_eq!(lawful, delta <= 0);
                    let got = apply(&mut view, &draw(b, amount, 11));
                    let expected = if lawful { Ok(()) } else { Err((142, 3)) };
                    assert_eq!(got, expected, "{kind:?}: {a:?} then {b:?} at remainder{delta:+}");
                    check(&view, funds);
                }
            }
        }
    }
}

#[test]
fn a_larger_earlier_charge_never_raises_a_later_spendable_amount() {
    for kind in [PerpetualCare, PreneedFuneral] {
        for a in DRAWS {
            for b in DRAWS {
                let mut last = i128::MAX;
                for charge in (500..=6_000).step_by(500) {
                    let (mut view, mut funds) = account(kind, PRINCIPAL, &[6_000]);
                    apply(&mut view, &draw(a, charge, 10)).unwrap();
                    assert!(funds.draw(charge));
                    let spendable = view.trusts[&trust()].checked_spendable_minor().unwrap();
                    assert_eq!(spendable, funds.spendable());
                    assert!(spendable < last, "{kind:?}: {a:?} {charge} left {spendable}");
                    last = spendable;
                    // A refused draw leaves the available funds exactly as they read before it.
                    assert_eq!(
                        apply(&mut view, &draw(b, spendable + 1, 11)),
                        Err((142, 3))
                    );
                    assert_eq!(
                        view.trusts[&trust()].checked_spendable_minor(),
                        Some(spendable)
                    );
                    if spendable > 0 {
                        apply(&mut view, &draw(b, spendable, 12)).unwrap();
                        assert!(funds.draw(spendable));
                    }
                    check(&view, funds);
                }
            }
        }
    }
}

#[test]
fn a_loss_after_a_payout_stays_a_loss_until_income_recovers() {
    for kind in DRAWS {
        let (mut view, mut funds) = care(&[5_000]);
        apply(&mut view, &draw(Draw::Distribution, 5_000, 10)).unwrap();
        assert!(funds.draw(5_000));
        apply(&mut view, &income(-2_000, 11)).unwrap();
        funds.income_left -= 2_000;
        check(&view, funds);
        // The loss reduces the account. It does not let a later draw reach principal.
        assert_eq!(view.trusts[&trust()].balance_minor(), PRINCIPAL - 2_000);
        assert_eq!(view.trusts[&trust()].principal_minor, PRINCIPAL);
        assert_eq!(apply(&mut view, &draw(kind, 1, 12)), Err((142, 3)));

        // Recovery first makes the loss good; only income beyond it can be drawn.
        apply(&mut view, &income(2_000, 13)).unwrap();
        funds.income_left += 2_000;
        assert_eq!(apply(&mut view, &draw(kind, 1, 14)), Err((142, 3)));
        apply(&mut view, &income(1_000, 15)).unwrap();
        funds.income_left += 1_000;
        assert_eq!(apply(&mut view, &draw(kind, 1_001, 16)), Err((142, 3)));
        apply(&mut view, &draw(kind, 1_000, 17)).unwrap();
        assert!(funds.draw(1_000));
        check(&view, funds);
        assert_eq!(view.trusts[&trust()].balance_minor(), PRINCIPAL);
    }
}

#[test]
fn currency_account_and_non_care_flows_keep_their_rules() {
    for kind in DRAWS {
        for account_kind in [PerpetualCare, PreneedFuneral] {
            let (mut view, mut funds) = account(account_kind, PRINCIPAL, &[5_000]);
            let cad = debit(kind, trust(), FaUnitRef::cad(), 1, 10);
            assert_eq!(apply(&mut view, &cad), Err((142, 3)), "{kind:?}");
            let elsewhere = debit(kind, TrustId::mint(2), FaUnitRef::usd(), 1, 10);
            assert_eq!(apply(&mut view, &elsewhere), Err((142, 3)), "{kind:?}");
            check(&view, funds);
            if account_kind == PreneedFuneral {
                // A preneed account may return its principal: one draw of the whole balance.
                assert_eq!(
                    apply(&mut view, &draw(kind, PRINCIPAL + 5_001, 11)),
                    Err((142, 3))
                );
                apply(&mut view, &draw(kind, PRINCIPAL + 5_000, 12)).unwrap();
                assert!(funds.draw(PRINCIPAL + 5_000));
                check(&view, funds);
                assert_eq!(view.trusts[&trust()].balance_minor(), 0);
            }
        }
    }
}

#[test]
fn amounts_near_the_i128_limits_refuse_with_typed_codes() {
    // A balance past i128::MAX refuses at the credit that would carry it over.
    let (plain, _) = care(&[]);
    let mut big = View::new();
    let terms = establish(PerpetualCare);
    let opening = terms
        .opening_care_principal(money(FaUnitRef::usd(), i128::MAX - 10), at(2))
        .unwrap();
    apply(&mut big, &P::Trust(terms)).unwrap();
    apply(&mut big, &P::Trust(opening)).unwrap();
    assert_eq!(apply(&mut big, &income(11, 3)), Err((140, 3)));
    apply(&mut big, &income(10, 3)).unwrap();
    assert_eq!(big.trusts[&trust()].balance_minor(), i128::MAX);
    assert_eq!(apply(&mut big, &income(1, 4)), Err((140, 3)));
    for kind in DRAWS {
        assert_eq!(apply(&mut big, &draw(kind, 11, 5)), Err((142, 3)));
    }
    apply(&mut big, &draw(Draw::Refund, 10, 5)).unwrap();
    assert_eq!(big.trusts[&trust()].checked_spendable_minor(), Some(0));

    // A loss to the bottom of i128 after that payout. The refusal is typed and leaves the state whole
    // at the credit that would take income left after debits past i128::MIN.
    apply(&mut big, &income(i128::MIN + 1, 6)).unwrap();
    assert_eq!(
        big.trusts[&trust()].checked_spendable_minor(),
        Some(i128::MIN + 1)
    );
    assert_eq!(apply(&mut big, &income(-2, 7)), Err((140, 3)));
    apply(&mut big, &income(-1, 7)).unwrap();
    assert_eq!(
        big.trusts[&trust()].checked_spendable_minor(),
        Some(i128::MIN)
    );
    assert_eq!(apply(&mut big, &income(-1, 8)), Err((140, 3)));
    assert_eq!(apply(&mut big, &income(i128::MIN, 8)), Err((140, 3)));
    for kind in DRAWS {
        assert_eq!(apply(&mut big, &draw(kind, 1, 9)), Err((142, 3)));
        assert_eq!(apply(&mut big, &draw(kind, i128::MAX, 9)), Err((142, 3)));
    }
    let t = &big.trusts[&trust()];
    assert_eq!(t.checked_balance_minor(), Some(t.balance_minor()));
    assert_eq!(t.principal_minor, i128::MAX - 10);

    // The later recovery makes the loss good; one unit of income beyond it can be drawn, and the
    // balance, which never needed principal plus gross income to fit, stays representable.
    apply(&mut big, &income(i128::MAX, 10)).unwrap();
    assert_eq!(big.trusts[&trust()].checked_spendable_minor(), Some(-1));
    apply(&mut big, &income(2, 11)).unwrap();
    assert_eq!(apply(&mut big, &draw(Draw::Withdrawal, 2, 12)), Err((142, 3)));
    apply(&mut big, &draw(Draw::Withdrawal, 1, 12)).unwrap();
    let t = &big.trusts[&trust()];
    assert_eq!(t.checked_spendable_minor(), Some(0));
    assert_eq!(t.checked_balance_minor(), Some(i128::MAX - 10));

    // A preneed account funded at the top of i128 can be drawn to zero and credited again.
    let (mut top, mut funds) = account(PreneedFuneral, i128::MAX, &[]);
    assert_eq!(apply(&mut top, &income(1, 4)), Err((140, 3)));
    apply(&mut top, &draw(Draw::Refund, i128::MAX, 5)).unwrap();
    assert!(funds.draw(i128::MAX));
    apply(&mut top, &income(1, 6)).unwrap();
    funds.income_left += 1;
    check(&top, funds);
    assert_eq!(top.trusts[&trust()].balance_minor(), 1);

    // The checked reads report an unrepresentable term instead of wrapping or panicking.
    let mut forged = plain.trusts[&trust()].clone();
    forged.withdrawals_minor = i128::MAX;
    forged.refunds_minor = 1;
    assert_eq!(forged.checked_debits_minor(), None);
    assert_eq!(forged.checked_balance_minor(), None);
    assert_eq!(forged.checked_spendable_minor(), None);
    let mut forged = plain.trusts[&trust()].clone();
    forged.income_minor = i128::MAX;
    assert_eq!(forged.checked_balance_minor(), None);
    assert_eq!(forged.checked_spendable_minor(), Some(i128::MAX));
}

/// A second oracle that knows when each posting takes effect: (tick, signed change to what a debit may draw,
/// whether it is a debit). Principal counts only outside perpetual care. A debit is lawful when, with it, the
/// account ends with something left, and what it holds by every debit's instant from the new one's onward
/// stays covered.
#[derive(Clone, Debug, Default)]
struct Timeline(Vec<(i64, i128, bool)>);

impl Timeline {
    fn lawful(&self, amount: i128, tick: i64) -> bool {
        let mut all = self.0.clone();
        all.push((tick, -amount, true));
        let held = |t: i64| all.iter().filter(|p| p.0 <= t).map(|p| p.1).sum::<i128>();
        held(i64::MAX) >= 0
            && all
                .iter()
                .filter(|p| p.2 && p.0 >= tick)
                .all(|p| held(p.0) >= 0)
    }

    /// The largest lawful debit at `tick`; zero when none is.
    fn most(&self, tick: i64) -> i128 {
        let (mut lawful, mut refused) = (0, 1_000_000);
        while refused - lawful > 1 {
            let mid = i128::midpoint(lawful, refused);
            if self.lawful(mid, tick) {
                lawful = mid;
            } else {
                refused = mid;
            }
        }
        lawful
    }
}

/// An account with the given signed income, each at its own tick, and its timeline.
fn timed(kind: TrustKindTag, incomes: &[(i128, i64)]) -> (View, Timeline) {
    let (mut view, _) = account(kind, PRINCIPAL, &[]);
    let mut line = Timeline::default();
    if kind != PerpetualCare {
        line.0.push((2, PRINCIPAL, false));
    }
    for &(signed, tick) in incomes {
        apply(&mut view, &income(signed, tick)).unwrap();
        line.0.push((tick, signed, false));
    }
    (view, line)
}

#[test]
fn income_that_takes_effect_after_a_debit_funds_none_of_it() {
    for kind in DRAWS {
        // The 4000 arrives first, effective at tick 8. The 2500 debit at tick 7 finds nothing.
        let (mut view, line) = timed(PerpetualCare, &[(4_000, 8)]);
        assert!(!line.lawful(2_500, 7));
        assert_eq!(apply(&mut view, &draw(kind, 2_500, 7)), Err((142, 3)), "{kind:?}");
        let t = &view.trusts[&trust()];
        assert_eq!(t.checked_spendable_minor(), Some(4_000));
        assert_eq!(t.checked_spendable_at(at(7)), Some(0));
        // At or after the receipt's own instant the same debit is funded.
        apply(&mut view, &draw(kind, 2_500, 8)).unwrap();
        assert_eq!(view.trusts[&trust()].checked_spendable_minor(), Some(1_500));
    }
    // Outside perpetual care the principal is there from its deposit; later income still is not.
    let (mut view, line) = timed(PreneedFuneral, &[(4_000, 8)]);
    assert_eq!(line.most(7), PRINCIPAL);
    assert_eq!(apply(&mut view, &draw(Draw::Refund, PRINCIPAL + 1, 7)), Err((142, 3)));
    apply(&mut view, &draw(Draw::Refund, PRINCIPAL, 7)).unwrap();
}

#[test]
fn a_back_dated_debit_cannot_take_what_a_later_debit_drew() {
    for kind in DRAWS {
        let (mut view, mut line) = timed(PerpetualCare, &[(3_000, 3), (2_000, 15)]);
        apply(&mut view, &draw(Draw::Distribution, 3_000, 10)).unwrap();
        line.0.push((10, -3_000, true));
        // 2000 of income is unspent in total, but the debit at tick 10 used all that existed by then.
        assert_eq!(line.most(5), 0);
        assert_eq!(apply(&mut view, &draw(kind, 2_000, 5)), Err((142, 3)), "{kind:?}");
        assert_eq!(apply(&mut view, &draw(kind, 1, 12)), Err((142, 3)), "{kind:?}");
        assert_eq!(line.most(15), 2_000);
        apply(&mut view, &draw(kind, 2_000, 15)).unwrap();
        assert_eq!(view.trusts[&trust()].checked_spendable_minor(), Some(0));

        // A back-dated debit that leaves the later one funded is lawful, and the account it leaves is the
        // one the same postings make in effective order.
        let (mut view, mut line) = timed(PerpetualCare, &[(3_000, 3), (2_000, 15)]);
        apply(&mut view, &draw(Draw::Distribution, 1_000, 10)).unwrap();
        line.0.push((10, -1_000, true));
        assert_eq!(line.most(5), 2_000);
        assert_eq!(apply(&mut view, &draw(kind, 2_001, 5)), Err((142, 3)));
        apply(&mut view, &draw(kind, 2_000, 5)).unwrap();
        let (mut ordered, _) = timed(PerpetualCare, &[(3_000, 3)]);
        apply(&mut ordered, &draw(kind, 2_000, 5)).unwrap();
        apply(&mut ordered, &draw(Draw::Distribution, 1_000, 10)).unwrap();
        apply(&mut ordered, &income(2_000, 15)).unwrap();
        assert_eq!(view.trusts[&trust()], ordered.trusts[&trust()], "{kind:?}");
        assert_eq!(
            view.cell_state_digest_v6(RegisterCellKind::Trust),
            ordered.cell_state_digest_v6(RegisterCellKind::Trust)
        );
    }
}

#[test]
fn a_recorded_loss_bounds_every_new_debit_whatever_its_instant() {
    for kind in DRAWS {
        // Funded at its own instant, but the account already holds a later loss of all its income.
        let (mut view, line) = timed(PerpetualCare, &[(5_000, 3), (-5_000, 20)]);
        assert!(!line.lawful(1, 10));
        assert_eq!(apply(&mut view, &draw(kind, 1, 10)), Err((142, 3)), "{kind:?}");
        // A loss after a payout counts from its own instant: the payout stands, and nothing more is drawn.
        let (mut view, _) = timed(PerpetualCare, &[(5_000, 3)]);
        apply(&mut view, &draw(kind, 3_000, 10)).unwrap();
        apply(&mut view, &income(-5_000, 20)).unwrap();
        let t = &view.trusts[&trust()];
        assert_eq!(t.checked_spendable_at(at(10)), Some(2_000));
        assert_eq!(t.checked_spendable_minor(), Some(-3_000));
        assert_eq!(apply(&mut view, &draw(kind, 1, 11)), Err((142, 3)));
    }
}

#[test]
fn every_ordered_pair_of_draws_meets_the_timed_oracle_at_the_remainder() {
    for (kind, first) in [(PerpetualCare, 2_000), (PreneedFuneral, 40_000)] {
        for a in DRAWS {
            for b in DRAWS {
                for tick in [4, 9, 10, 11, 13] {
                    for delta in [-1, 0, 1] {
                        let incomes = [(5_000, 3), (-1_500, 6), (2_500, 8), (1_000, 12)];
                        let (mut view, mut line) = timed(kind, &incomes);
                        assert!(line.lawful(first, 10));
                        apply(&mut view, &draw(a, first, 10)).unwrap();
                        line.0.push((10, -first, true));
                        let amount = line.most(tick) + delta;
                        if amount < 1 {
                            continue;
                        }
                        let lawful = line.lawful(amount, tick);
                        assert_eq!(lawful, delta <= 0);
                        let got = apply(&mut view, &draw(b, amount, tick));
                        let expected = if lawful { Ok(()) } else { Err((142, 3)) };
                        assert_eq!(
                            got, expected,
                            "{kind:?}: {a:?} at 10 then {b:?} at {tick}, remainder{delta:+}"
                        );
                        if lawful {
                            line.0.push((tick, -amount, true));
                        }
                        let t = &view.trusts[&trust()];
                        for probe in [3, 5, 9, 10, 11, 12, 13, i64::MAX] {
                            let held = line
                                .0
                                .iter()
                                .filter(|p| p.0 <= probe)
                                .map(|p| p.1)
                                .sum::<i128>();
                            assert_eq!(t.checked_spendable_at(at(probe)), Some(held));
                        }
                    }
                }
            }
        }
    }
}
