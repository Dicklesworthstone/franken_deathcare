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
