"""Deterministic synthetic B4 counterexamples. Standard library only."""

from dataclasses import dataclass
from itertools import product


def erlang_b(offered_load, slots):
    blocking = 1.0
    for occupied in range(1, slots + 1):
        blocking = offered_load * blocking / (occupied + offered_load * blocking)
    return blocking


def erlang_a(arrivals, service_rate, abandonment_rate, servers):
    weights = [1.0]
    for in_system in range(1, 151):
        departures = min(in_system, servers) * service_rate
        departures += max(0, in_system - servers) * abandonment_rate
        weights.append(weights[-1] * arrivals / departures)
    total = sum(weights)
    abandonments = sum(max(0, n - servers) * w for n, w in enumerate(weights))
    return sum(weights[servers:]) / total, abandonment_rate * abandonments / total / arrivals


def capacity_probe():
    for arrivals, servers in [(8, 2), (8, 3), (20, 3), (20, 4)]:
        wait, abandon = erlang_a(arrivals, 10, 60, servers)
        print(f"erlang_a arrivals={arrivals}/h staff={servers} wait={wait:.6f} abandon={abandon:.6f}")
    operating_days = 365
    for arrival_factor, stay in [(1.0, 3), (1.2, 4)]:
        load = 2500 / operating_days * arrival_factor * stay
        slots_needed = next(slots for slots in range(1, 120) if erlang_b(load, slots) <= 0.01)
        print(f"cooler a={load:.6f} blocking_32={erlang_b(load, 32):.6f} min_slots_1pct={slots_needed}")

    # Two arrivals need one slot each across the same window. Trade routing is cheaper for A.
    internal_cost = (25, 25)
    trade_cost = (55, 70)
    local = tuple(min(("I", "T"), key=lambda route: internal_cost[i] if route == "I" else trade_cost[i])
                  for i in range(2))
    assert local == ("I", "I")
    for internal_slots, trade_slots in [(1, 1), (0, 1)]:
        feasible = []
        for routes in product(("I", "T"), repeat=2):
            if routes.count("I") > internal_slots or routes.count("T") > trade_slots:
                continue
            cost = sum((internal_cost if route == "I" else trade_cost)[i] for i, route in enumerate(routes))
            feasible.append((cost, routes))
        expected = (80, ("T", "I")) if internal_slots else None
        result = min(feasible, default=None)
        assert result == expected
        print(f"reservations internal={internal_slots} trade={trade_slots} local={local} exact={result}")


@dataclass(frozen=True)
class Service:
    cases: int
    price: int
    variable_cost_excluding_retort: int


def income_and_cash_probe():
    services = (Service(900, 2100, 900), Service(700, 5100, 1850), Service(900, 8300, 3250))
    funeral_revenue = sum(s.cases * s.price for s in services)
    variable = sum(s.cases * s.variable_cost_excluding_retort for s in services)
    crematory_variable = 1300 * 145 + 300 * 420
    funeral_profit = funeral_revenue - variable - crematory_variable - 4_850_000
    cemetery_revenue = 320 * 5200 + 420 * 2100 + 154_000
    cemetery_profit = cemetery_revenue - 940_000 - 1_160_000
    combined = funeral_profit + cemetery_profit
    print(f"year_1 funeral_revenue={funeral_revenue} funeral_profit={funeral_profit} "
          f"cemetery_revenue={cemetery_revenue} cemetery_profit={cemetery_profit} combined={combined}")
    assert (funeral_profit, cemetery_profit, combined) == (2_735_500, 600_000, 3_335_500)

    items = ((1000, 100), (1500, 1000))
    statutory_deposit = (3500 * 70 + sum(max(price * 30, wholesale * 110) for price, wholesale in items)) // 100 + 500
    pooled_deposit = 2450 + max(2500 * 30, 1100 * 110) // 100 + 500
    assert (statutory_deposit, pooled_deposit) == (4350, 4160)
    production = 500 * 6500
    new_cohort_net_cash = 200 * (6500 - statutory_deposit - 1300) + 300 * (1300 - 1300)
    care_deposit = (320 * 5200) // 10
    available_cash_bridge = combined - care_deposit + new_cohort_net_cash - 620_000 - 400_000
    assert available_cash_bridge == 2_319_100
    print(f"year_1 production={production} deposit_per_trust_contract={statutory_deposit} "
          f"pooled_deposit_error_200={200 * (statutory_deposit - pooled_deposit)} "
          f"care_deposit={care_deposit} cohort_net_cash={new_cohort_net_cash} available_cash_bridge={available_cash_bridge}")


def ranking_and_staging_probe():
    for elasticity in (0.7, 2.4):
        delta = 900 * (1 - 0.05 * elasticity) * (2205 - 1100) - 900 * (2100 - 1100)
        print(f"price elasticity={elasticity:.1f} contribution_delta={delta:.2f}")
    for label, extra_travel, spare_cost, shiftable, contingency in (
        ("dense", 40_000, 60_000, 120, 0),
        ("sparse", 90_000, 75_000, 60, 45_000),
        ("outage", 40_000, 130_000, 20, 50_000),
    ):
        pooling = 120_000 - extra_travel - spare_cost
        scheduling = shiftable * (420 - 145) - contingency
        print(f"coupling world={label} pooling={pooling} scheduling={scheduling} combined={pooling + scheduling}")
    rate = 0.08
    annuity = sum((1 + rate) ** -year for year in range(1, 11))
    investment_cost = 1_500_000
    annual_savings = [(420 - 145) * cases - 100_000 for cases in (800, 1400)]
    low, high = [savings * annuity - investment_cost for savings in annual_savings]
    equal_prior_npv = (low + high) / 2
    delayed_perfect_information = 0.5 * max(0, high) / (1 + rate) - 20_000
    minimum_shiftable = (100_000 + investment_cost / annuity) / (420 - 145)
    assert low < 0 < high and equal_prior_npv < 0 < delayed_perfect_information
    print(f"capacity_option npv_low={low:.2f} npv_high={high:.2f} now_equal_prior={equal_prior_npv:.2f} "
          f"delayed_upper_bound={delayed_perfect_information:.2f} break_even_cases={minimum_shiftable:.2f}")


if __name__ == "__main__":
    capacity_probe()
    income_and_cash_probe()
    ranking_and_staging_probe()
