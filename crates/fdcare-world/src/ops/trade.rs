//! Exact `i128` minor-unit trade routing (`KA-DC-31`) and Florida statutory preneed
//! trust deposit arithmetic (`GATE-OPS-01`, `B4-G01`, `Fla. Stat. §497.458(1)(a)`).
//!
//! Pure, Cx-free, `#![forbid(unsafe_code)]`, strictly `fdcare_core::money::Money`
//! (`i128` minor units, zero floating point; `INV-MONEY-1`).

#![forbid(unsafe_code)]

use fdcare_core::money::{FaUnitRef, Money};

use crate::ops::{OpsError, OpsRefusal};

/// Route chosen for a single cremation case in the trade-routing kernel (`KA-DC-31`).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TradeRoute {
    Internal,
    Trade,
}

/// Marginal consolidated cost inputs for one case (`INV-OPS-3`, `KA-DC-31`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TradeCase {
    pub case_id: String,
    pub internal_cost: Money,
    pub trade_cost: Money,
}

impl TradeCase {
    /// Construct a validated [`TradeCase`] requiring matching currencies.
    pub fn new(
        case_id: impl Into<String>,
        internal_cost: Money,
        trade_cost: Money,
    ) -> Result<Self, OpsError> {
        let _ = trade_cost
            .checked_sub(&internal_cost)
            .map_err(OpsError::from)?;
        Ok(Self {
            case_id: case_id.into(),
            internal_cost,
            trade_cost,
        })
    }

    /// Regret (`trade_cost - internal_cost`) of sending this case to trade instead of internal.
    pub fn trade_regret(&self) -> Result<Money, OpsError> {
        self.trade_cost
            .checked_sub(&self.internal_cost)
            .map_err(OpsError::from)
    }

    /// Cost of executing this case under `route`.
    #[must_use]
    pub fn cost_for(&self, route: TradeRoute) -> &Money {
        match route {
            TradeRoute::Internal => &self.internal_cost,
            TradeRoute::Trade => &self.trade_cost,
        }
    }
}

/// Available internal retort and external trade slots in one planning window (`KA-DC-31`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct TradeCapacity {
    pub internal_slots: usize,
    pub trade_slots: usize,
}

/// Feasible trade-routing assignment with exact `i128` total cost.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TradeAllocation {
    pub total_cost: Money,
    pub routes: Vec<(String, TradeRoute)>,
    pub internal_used: usize,
    pub trade_used: usize,
}

/// Structured infeasibility witness returned whenever capacity cannot cover demand
/// (`INV-OPS-4`, `FDCARE-REF-153 InfeasibleItinerary`, exit `3`).
///
/// Never collapses an infeasible instance into a synthetic cost or penalty number.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InfeasibilityWitness {
    pub refusal: OpsRefusal,
    pub cases_demanded: usize,
    pub internal_slots_available: usize,
    pub trade_slots_available: usize,
    pub slot_deficit: usize,
    pub affected_case_ids: Vec<String>,
}

/// Outcome of a trade-routing optimization (`KA-DC-31`): either a feasible exact
/// allocation or an explicit [`InfeasibilityWitness`] (never a number on infeasibility).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TradeOutcome {
    Feasible(TradeAllocation),
    Infeasible(InfeasibilityWitness),
}

/// Uncoordinated local greedy choice per case (`min(internal, trade)` ignoring shared capacity).
///
/// Demonstrates the `KA-DC-31` coordination trap (`b4_fs1_probe.py:38-40`): both cases prefer
/// `Internal`, which conflicts when `internal_slots == 1`.
#[must_use]
pub fn local_uncoordinated_routes(cases: &[TradeCase]) -> Vec<(String, TradeRoute)> {
    cases
        .iter()
        .map(|c| {
            let route = if c.internal_cost.mantissa() <= c.trade_cost.mantissa() {
                TradeRoute::Internal
            } else {
                TradeRoute::Trade
            };
            (c.case_id.clone(), route)
        })
        .collect()
}

/// Exact capacity-constrained trade-routing optimizer (`KA-DC-31`, §16.8, `B4-G01`).
///
/// - If `cases.len() > capacity.internal_slots + capacity.trade_slots`, returns
///   [`TradeOutcome::Infeasible`] carrying a structured [`InfeasibilityWitness`] (`FDCARE-REF-153`).
/// - Otherwise finds the globally minimum exact `i128` [`Money`] total cost by assigning the
///   cases with the largest positive regret (`trade_cost - internal_cost`) to internal slots
///   (exact because internal vs trade routing with uniform slot consumption is a 1-constraint
///   selection problem; cross-checked by exhaustive `2^n` enumeration for `n <= 16`).
pub fn solve_trade_routing_exact(
    cases: &[TradeCase],
    capacity: TradeCapacity,
) -> Result<TradeOutcome, OpsError> {
    let total_cap = capacity.internal_slots.saturating_add(capacity.trade_slots);
    if cases.len() > total_cap {
        let deficit = cases.len() - total_cap;
        let witness = InfeasibilityWitness {
            refusal: OpsRefusal::infeasible_itinerary(format!(
                "demand of {} cases exceeds total capacity {} (internal={} + trade={}); deficit={} slot(s)",
                cases.len(),
                total_cap,
                capacity.internal_slots,
                capacity.trade_slots,
                deficit
            )),
            cases_demanded: cases.len(),
            internal_slots_available: capacity.internal_slots,
            trade_slots_available: capacity.trade_slots,
            slot_deficit: deficit,
            affected_case_ids: cases.iter().map(|c| c.case_id.clone()).collect(),
        };
        return Ok(TradeOutcome::Infeasible(witness));
    }
    let Some(first) = cases.first() else {
        return Ok(TradeOutcome::Feasible(TradeAllocation {
            total_cost: Money::zero(FaUnitRef::usd()),
            routes: Vec::new(),
            internal_used: 0,
            trade_used: 0,
        }));
    };
    let unit = first.internal_cost.unit().clone();
    for c in cases {
        let _ = c.internal_cost.checked_add(&Money::zero(unit.clone()))?;
        let _ = c.trade_cost.checked_add(&Money::zero(unit.clone()))?;
    }

    // Sort case indices by descending regret `(trade - internal)`, breaking ties deterministically
    // by case index. Minimum number of internal slots we MUST use is `cases.len().saturating_sub(trade_slots)`;
    // maximum is `capacity.internal_slots.min(cases.len())`.
    let mut ranked: Vec<(usize, i128)> = Vec::with_capacity(cases.len());
    for (idx, c) in cases.iter().enumerate() {
        let regret = c.trade_regret()?.mantissa();
        ranked.push((idx, regret));
    }
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let min_internal = cases.len().saturating_sub(capacity.trade_slots);
    let max_internal = capacity.internal_slots.min(cases.len());

    let mut chosen_internal = min_internal;
    for &(_, regret) in ranked.iter().take(max_internal).skip(min_internal) {
        if regret > 0 {
            chosen_internal += 1;
        }
    }

    let mut routes_by_idx = vec![TradeRoute::Trade; cases.len()];
    for &(idx, _) in ranked.iter().take(chosen_internal) {
        routes_by_idx[idx] = TradeRoute::Internal;
    }

    let mut total_cost = Money::zero(unit);
    let mut routes = Vec::with_capacity(cases.len());
    let mut internal_used = 0_usize;
    let mut trade_used = 0_usize;
    for (idx, c) in cases.iter().enumerate() {
        let r = routes_by_idx[idx];
        total_cost = total_cost.checked_add(c.cost_for(r))?;
        match r {
            TradeRoute::Internal => internal_used += 1,
            TradeRoute::Trade => trade_used += 1,
        }
        routes.push((c.case_id.clone(), r));
    }

    Ok(TradeOutcome::Feasible(TradeAllocation {
        total_cost,
        routes,
        internal_used,
        trade_used,
    }))
}

/// Evaluate a fixed ordered FIFO-with-lock arrival sequence: each arriving case takes
/// the cheaper available route (`Internal` if `internal_cost <= trade_cost` and an internal
/// slot remains, otherwise `Trade` if available), locking its slot (`KA-DC-31`, §16.8).
pub fn evaluate_trade_fifo_order(
    cases: &[TradeCase],
    arrival_order: &[usize],
    capacity: TradeCapacity,
) -> Result<TradeOutcome, OpsError> {
    if arrival_order.len() != cases.len() {
        return Err(OpsError::invalid_input(
            "arrival_order",
            "arrival_order length must match cases length",
        ));
    }
    let mut seen = vec![false; cases.len()];
    for &idx in arrival_order {
        let Some(slot) = seen.get_mut(idx) else {
            return Err(OpsError::invalid_input(
                "arrival_order",
                "case index out of bounds",
            ));
        };
        if *slot {
            return Err(OpsError::invalid_input(
                "arrival_order",
                format!("duplicate case index {idx} in arrival_order"),
            ));
        }
        *slot = true;
    }
    let Some(first) = cases.first() else {
        return Ok(TradeOutcome::Feasible(TradeAllocation {
            total_cost: Money::zero(FaUnitRef::usd()),
            routes: Vec::new(),
            internal_used: 0,
            trade_used: 0,
        }));
    };
    let unit = first.internal_cost.unit().clone();
    for c in cases {
        let _ = c.internal_cost.checked_add(&Money::zero(unit.clone()))?;
        let _ = c.trade_cost.checked_add(&Money::zero(unit.clone()))?;
    }
    let total_cap = capacity.internal_slots.saturating_add(capacity.trade_slots);
    if cases.len() > total_cap {
        return solve_trade_routing_exact(cases, capacity);
    }
    let mut rem_internal = capacity.internal_slots;
    let mut rem_trade = capacity.trade_slots;
    let mut assigned = vec![TradeRoute::Trade; cases.len()];
    let mut total_cost = Money::zero(unit);

    for &idx in arrival_order {
        let c = &cases[idx];
        let prefer_internal = c.internal_cost.mantissa() <= c.trade_cost.mantissa();
        let route = if prefer_internal && rem_internal > 0 {
            rem_internal -= 1;
            TradeRoute::Internal
        } else if !prefer_internal && rem_trade > 0 {
            rem_trade -= 1;
            TradeRoute::Trade
        } else if rem_internal > 0 {
            rem_internal -= 1;
            TradeRoute::Internal
        } else {
            rem_trade -= 1;
            TradeRoute::Trade
        };
        assigned[idx] = route;
        total_cost = total_cost.checked_add(c.cost_for(route))?;
    }

    let routes: Vec<(String, TradeRoute)> = cases
        .iter()
        .enumerate()
        .map(|(i, c)| (c.case_id.clone(), assigned[i]))
        .collect();
    let internal_used = capacity.internal_slots - rem_internal;
    let trade_used = capacity.trade_slots - rem_trade;

    Ok(TradeOutcome::Feasible(TradeAllocation {
        total_cost,
        routes,
        internal_used,
        trade_used,
    }))
}

// ============================================================================
// Florida Preneed Trust Deposit Arithmetic (Fla. Stat. §497.458(1)(a), B4 §6.8)
// ============================================================================

/// Single merchandise line item on a Florida preneed contract (exact `i128` [`Money`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlPreneedMerchandiseItem {
    pub sku: String,
    pub retail_price: Money,
    pub wholesale_cost: Money,
}

/// Florida preneed contract inputs for `Fla. Stat. §497.458(1)(a)` trust-deposit calculation
/// (`GATE-OPS-01`, B4 §6.8 line 209, App. D.3, `b4_fs1_probe.py:74-77`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlPreneedContract {
    pub services_price: Money,
    pub merchandise: Vec<FlPreneedMerchandiseItem>,
    pub cash_advances: Money,
}

/// Exact integer percentage `amount * pct / 100` in minor units (refuses remainder unless exact,
/// or uses exact rational division with zero float).
fn exact_percent_money(money: &Money, pct: i128) -> Result<Money, OpsError> {
    let scaled = money.checked_mul_int(pct)?;
    let minor = scaled.mantissa();
    if minor % 100 != 0 {
        return Err(OpsError::invalid_input(
            "exact_percent_money",
            format!("{} * {pct}% is not an exact minor-unit integer", money),
        ));
    }
    Ok(Money::from_minor(money.unit().clone(), minor / 100))
}

/// Statutory Florida per-item preneed trust deposit (`Fla. Stat. §497.458(1)(a)`, B4 §6.8):
///
/// `Deposit = 70% · Services + Σ_i max(30% · price_i, 110% · wholesale_i) + 100% · CashAdvances`
///
/// Computed strictly in `i128` minor units (`Money`), zero floats.
pub fn fl_preneed_deposit_per_item(contract: &FlPreneedContract) -> Result<Money, OpsError> {
    let unit = contract.services_price.unit().clone();
    let services_dep = exact_percent_money(&contract.services_price, 70)?;
    let mut merch_dep = Money::zero(unit);
    for item in &contract.merchandise {
        let retail_30 = exact_percent_money(&item.retail_price, 30)?;
        let wholesale_110 = exact_percent_money(&item.wholesale_cost, 110)?;
        // Check same currency via checked_sub before choosing the larger minor-unit floor.
        let _ = retail_30.checked_sub(&wholesale_110)?;
        let item_floor = if retail_30.mantissa() >= wholesale_110.mantissa() {
            retail_30
        } else {
            wholesale_110
        };
        merch_dep = merch_dep.checked_add(&item_floor)?;
    }
    let total = services_dep
        .checked_add(&merch_dep)?
        .checked_add(&contract.cash_advances)?;
    Ok(total)
}

/// Incorrect pooled/aggregate merchandise trust-deposit formula (documented counterexample
/// in B4 §6.8 line 209 & App. D.3):
///
/// `Deposit_pooled = 70% · Services + max(30% · Σ price_i, 110% · Σ wholesale_i) + 100% · CashAdvances`
///
/// Understates the statutory per-item deposit whenever one merchandise item is retail-bound
/// (`30% · p > 110% · w`) while another is wholesale-bound (`110% · w > 30% · p`).
pub fn fl_preneed_deposit_pooled_aggregate(
    contract: &FlPreneedContract,
) -> Result<Money, OpsError> {
    let unit = contract.services_price.unit().clone();
    let services_dep = exact_percent_money(&contract.services_price, 70)?;
    let mut total_retail = Money::zero(unit.clone());
    let mut total_wholesale = Money::zero(unit);
    for item in &contract.merchandise {
        total_retail = total_retail.checked_add(&item.retail_price)?;
        total_wholesale = total_wholesale.checked_add(&item.wholesale_cost)?;
    }
    let retail_30 = exact_percent_money(&total_retail, 30)?;
    let wholesale_110 = exact_percent_money(&total_wholesale, 110)?;
    let merch_dep = if retail_30.mantissa() >= wholesale_110.mantissa() {
        retail_30
    } else {
        wholesale_110
    };
    let total = services_dep
        .checked_add(&merch_dep)?
        .checked_add(&contract.cash_advances)?;
    Ok(total)
}

/// Cohort comparison between the statutory per-item FL trust deposit and the pooled aggregate
/// path across `contract_count` identical trust contracts (exact `i128` [`Money`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlTrustComparison {
    pub per_item_deposit: Money,
    pub pooled_aggregate_deposit: Money,
    pub per_contract_delta: Money,
    pub contract_count: i128,
    pub cohort_delta: Money,
}

/// Compute exact per-contract and cohort deltas between statutory per-item and pooled aggregate
/// FL preneed deposits (`GATE-OPS-01`, `B4-G01`).
pub fn compare_fl_trust_paths(
    contract: &FlPreneedContract,
    contract_count: i128,
) -> Result<FlTrustComparison, OpsError> {
    if contract_count < 0 {
        return Err(OpsError::invalid_input(
            "contract_count",
            format!("contract_count must be >= 0, got {contract_count}"),
        ));
    }
    let per_item_deposit = fl_preneed_deposit_per_item(contract)?;
    let pooled_aggregate_deposit = fl_preneed_deposit_pooled_aggregate(contract)?;
    let per_contract_delta = per_item_deposit.checked_sub(&pooled_aggregate_deposit)?;
    let cohort_delta = per_contract_delta.checked_mul_int(contract_count)?;
    Ok(FlTrustComparison {
        per_item_deposit,
        pooled_aggregate_deposit,
        per_contract_delta,
        contract_count,
        cohort_delta,
    })
}

// ============================================================================
// Unit Tests (`GATE-OPS-01`: KA-DC-31 + Infeasible twin, FL trust arithmetic)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn usd(dollars: i128) -> Money {
        Money::from_minor(FaUnitRef::usd(), dollars * 100)
    }

    #[test]
    fn ka_dc_31_80_dollars() {
        // §16.8 & `b4_fs1_probe.py:35-52`:
        // One internal slot at $25; trade at $55 (case A) and $70 (case B).
        let cases = [
            TradeCase::new("A", usd(25), usd(55)).unwrap(),
            TradeCase::new("B", usd(25), usd(70)).unwrap(),
        ];

        // Uncoordinated local choice prefers Internal for both -> capacity conflict.
        assert_eq!(
            local_uncoordinated_routes(&cases),
            vec![
                ("A".to_string(), TradeRoute::Internal),
                ("B".to_string(), TradeRoute::Internal),
            ]
        );

        // Regrets: B has $45 regret vs A's $30 regret.
        assert_eq!(cases[0].trade_regret().unwrap(), usd(30));
        assert_eq!(cases[1].trade_regret().unwrap(), usd(45));

        // Feasible instance (1 internal, 1 trade): optimum keeps B internal, A trade -> $80.00.
        let feasible = solve_trade_routing_exact(
            &cases,
            TradeCapacity {
                internal_slots: 1,
                trade_slots: 1,
            },
        )
        .unwrap();
        match feasible {
            TradeOutcome::Feasible(alloc) => {
                assert_eq!(alloc.total_cost, usd(80));
                assert_eq!(alloc.internal_used, 1);
                assert_eq!(alloc.trade_used, 1);
                assert_eq!(
                    alloc.routes,
                    vec![
                        ("A".to_string(), TradeRoute::Trade),
                        ("B".to_string(), TradeRoute::Internal),
                    ]
                );
            }
            TradeOutcome::Infeasible(w) => panic!("expected feasible $80, got witness {w:?}"),
        }

        // Order independence: reversing input order [B, A] still yields exact $80.00!
        let reversed = [cases[1].clone(), cases[0].clone()];
        match solve_trade_routing_exact(
            &reversed,
            TradeCapacity {
                internal_slots: 1,
                trade_slots: 1,
            },
        )
        .unwrap()
        {
            TradeOutcome::Feasible(alloc) => assert_eq!(alloc.total_cost, usd(80)),
            TradeOutcome::Infeasible(w) => panic!("expected feasible $80, got {w:?}"),
        }

        // FIFO with lock: A-first gives $95.00 (opposite assignment); B-first gives $80.00;
        // exact average = ($95.00 + $80.00) / 2 = $87.50 (8,750 cents, no float!).
        let cap = TradeCapacity {
            internal_slots: 1,
            trade_slots: 1,
        };
        let fifo_ab = match evaluate_trade_fifo_order(&cases, &[0, 1], cap).unwrap() {
            TradeOutcome::Feasible(a) => a.total_cost,
            TradeOutcome::Infeasible(_) => panic!("expected feasible"),
        };
        let fifo_ba = match evaluate_trade_fifo_order(&cases, &[1, 0], cap).unwrap() {
            TradeOutcome::Feasible(a) => a.total_cost,
            TradeOutcome::Infeasible(_) => panic!("expected feasible"),
        };
        assert_eq!(fifo_ab, usd(95));
        assert_eq!(fifo_ba, usd(80));
        let avg_cents = fifo_ab.checked_add(&fifo_ba).unwrap().mantissa() / 2;
        assert_eq!(avg_cents, 8_750); // $87.50 exact

        // Infeasible twin (0 internal, 1 trade): MUST return InfeasibilityWitness (FDCARE-REF-153),
        // never a numeric cost!
        let infeasible = solve_trade_routing_exact(
            &cases,
            TradeCapacity {
                internal_slots: 0,
                trade_slots: 1,
            },
        )
        .unwrap();
        match infeasible {
            TradeOutcome::Infeasible(witness) => {
                assert_eq!(witness.refusal.code, 153);
                assert_eq!(witness.refusal.exit_code, 3);
                assert_eq!(witness.refusal.fix, "fdcare ops card <cand> --witness");
                assert_eq!(witness.cases_demanded, 2);
                assert_eq!(witness.internal_slots_available, 0);
                assert_eq!(witness.trade_slots_available, 1);
                assert_eq!(witness.slot_deficit, 1);
                assert_eq!(witness.affected_case_ids, vec!["A", "B"]);
            }
            TradeOutcome::Feasible(a) => {
                panic!("zero internal + one trade for 2 cases must be Infeasible, got {a:?}")
            }
        }
    }

    #[test]
    fn fl_trust_arithmetic() {
        // B4 §6.8 line 209 & `b4_fs1_probe.py:74-77`:
        // $6,500 contract = $3,500 services + merch ($1,000/$100 and $1,500/$1,000) + $500 cash advances.
        // Statutory per-item floor: $2,450 + ($300 + $1,100) + $500 = $4,350.
        // Pooled aggregate path:    $2,450 + max($750, $1,210) + $500 = $4,160.
        // Delta = $190 per contract; $38,000 across 200 trust contracts (strictly i128 Money).
        let b4_contract = FlPreneedContract {
            services_price: usd(3_500),
            merchandise: vec![
                FlPreneedMerchandiseItem {
                    sku: "MERCH-1".to_string(),
                    retail_price: usd(1_000),
                    wholesale_cost: usd(100),
                },
                FlPreneedMerchandiseItem {
                    sku: "MERCH-2".to_string(),
                    retail_price: usd(1_500),
                    wholesale_cost: usd(1_000),
                },
            ],
            cash_advances: usd(500),
        };

        let cmp = compare_fl_trust_paths(&b4_contract, 200).unwrap();
        assert_eq!(cmp.per_item_deposit, usd(4_350));
        assert_eq!(cmp.pooled_aggregate_deposit, usd(4_160));
        assert_eq!(cmp.per_contract_delta, usd(190));
        assert_eq!(cmp.cohort_delta, usd(38_000));
        assert_eq!(cmp.per_item_deposit.to_decimal_string(), "4350.00");
        assert_eq!(cmp.pooled_aggregate_deposit.to_decimal_string(), "4160.00");
        assert_eq!(cmp.per_contract_delta.to_decimal_string(), "190.00");
        assert_eq!(cmp.cohort_delta.to_decimal_string(), "38000.00");

        // Cross-check App. D.3 worked $10,000 contract ($6,000 services, ($2,000/$1,000) & ($1,000/$200)
        // merchandise, $1,000 cash advance): per-item $6,600 vs aggregate $6,520 ($80 short).
        let d3_contract = FlPreneedContract {
            services_price: usd(6_000),
            merchandise: vec![
                FlPreneedMerchandiseItem {
                    sku: "D3-1".to_string(),
                    retail_price: usd(2_000),
                    wholesale_cost: usd(1_000),
                },
                FlPreneedMerchandiseItem {
                    sku: "D3-2".to_string(),
                    retail_price: usd(1_000),
                    wholesale_cost: usd(200),
                },
            ],
            cash_advances: usd(1_000),
        };
        let d3_cmp = compare_fl_trust_paths(&d3_contract, 1).unwrap();
        assert_eq!(d3_cmp.per_item_deposit, usd(6_600));
        assert_eq!(d3_cmp.pooled_aggregate_deposit, usd(6_520));
        assert_eq!(d3_cmp.per_contract_delta, usd(80));
    }

    #[test]
    fn trade_fifo_rejects_duplicate_indices_and_cross_currency_literals() {
        let cases = [
            TradeCase::new("A", usd(25), usd(55)).unwrap(),
            TradeCase::new("B", usd(25), usd(70)).unwrap(),
        ];
        let cap = TradeCapacity {
            internal_slots: 1,
            trade_slots: 1,
        };

        // Duplicate index in arrival_order must be rejected instead of double-charging A and
        // leaving B unrouted.
        assert!(evaluate_trade_fifo_order(&cases, &[0, 0], cap).is_err());

        // Even when capacity is insufficient, malformed arrival_order must still return Err.
        let tight = TradeCapacity {
            internal_slots: 0,
            trade_slots: 1,
        };
        assert!(evaluate_trade_fifo_order(&cases, &[0, 0], tight).is_err());

        // Struct literal with USD internal_cost and CAD trade_cost must fail currency check
        // even when Internal is cheaper and would be chosen.
        let mixed = [TradeCase {
            case_id: "MIXED".to_string(),
            internal_cost: Money::from_minor(FaUnitRef::usd(), 2_500),
            trade_cost: Money::from_minor(FaUnitRef::cad(), 5_500),
        }];
        let err = evaluate_trade_fifo_order(&mixed, &[0], cap).unwrap_err();
        assert_eq!(err.code(), 105);
    }
}
