"""Finite Sim decision examples, independent of the implementation under test.

Run with no arguments. Annual costs are USD from D.26, slot costs are USD
from KA-DC-31. Additional timing, dependence and eligibility assumptions
are synthetic. Counts of compatible assignments are never prior odds.
"""

import json
import sys
from collections import Counter
from collections.abc import Iterator
from fractions import Fraction
from itertools import combinations, product
from math import comb


BUILD = 95_000
SPARE = BUILD - 52_000
FULL = BUILD - 140_000
FEE = 3_000  # One payment for one undiscounted year.
HALF = Fraction(1, 2)
ERROR = Fraction(1, 10)
Amount = int | Fraction
Counts = tuple[int, int, int, int]
ADVERSE = (1, 0, 1, 8)
FAVORABLE = (2, 1, 0, 7)


def visibility() -> dict[str, Amount]:
    """One bit per atom. Trade on 1, build on 0. Fixed policy and tape."""
    ten = (1 << 10) - 1
    all_bits = (1 << 20) - 1
    positive = (ten >> 1) | (1 << 10)  # Nine spare, one full.
    before = {0, all_bits}
    after = before | {positive, all_bits ^ positive}

    def savings(table: int) -> int:
        return (table & ten).bit_count() * SPARE + (table >> 10).bit_count() * FULL

    best = max(map(savings, after))
    matches = [mask for mask in range(1 << 20) if savings(mask) == best]
    return {
        "cost": BUILD - Fraction(best, 20),
        "perfect": BUILD - Fraction(savings(ten), 20),
        "ties": len(matches),
        "before_review": len(before.intersection(matches)),
        "after_review": len(after.intersection(matches)),
    }


def _probability(p: Amount) -> None:
    if isinstance(p, bool) or not isinstance(p, (int, Fraction)) or not 0 <= p <= 1:
        raise ValueError("probability must be exact and in [0,1]")


def routing(p: Amount = HALF) -> dict[str, Amount]:
    """A must commit now. The later B can only use a remaining slot."""
    _probability(p)
    a, b = (25, 55), (25, 70)
    schedules = [(a[first], a[first] + b[1 - first]) for first in range(2)]
    costs = [(1 - p) * alone + p * together for alone, together in schedules]
    # In the stress variant B arrives for sure and has a hidden eligibility set.
    slots = {0, 1}
    allowed = [{i for i in slots if options - {i}} for options in ({0}, {1})]
    return {
        "known_pair": min(pair for _, pair in schedules),
        "commit": min(costs),
        "hindsight": (1 - p) * min(a) + p * min(pair for _, pair in schedules),
        "tied": costs[0] == costs[1],
        "feasible_leaves": sum(bool(s) for s in allowed),
        "common_actions": len(set.intersection(*allowed)),
    }


def _rules(benefits: list[Amount]) -> tuple[Amount, ...]:
    """All fixed policies in the same bit order for every possible law."""
    return tuple(sum(gain for gain, use in zip(benefits, rule) if use)
                 for rule in product((0, 1), repeat=len(benefits)))


def _pair_gains(x: Amount, y: Amount) -> tuple[Amount, ...]:
    # Equal conditional accuracies fix the diagonal given either discordance.
    # Joint signs in the order ++, +-, -+, --.
    spare = (1 - ERROR - x, x, x, ERROR - x)
    full = (ERROR - y, y, y, 1 - ERROR - y)
    return _rules([HALF * (SPARE * s + FULL * f) for s, f in zip(spare, full)])


def reports() -> dict[str, Amount]:
    """Every fixed rule is affine, so its extrema occur at corners."""
    corners = [_pair_gains(x, y) for x, y in product((0, ERROR), repeat=2)]
    single = HALF * ((1 - ERROR) * SPARE + ERROR * FULL)
    independent = ERROR * (1 - ERROR)
    return {
        "single": single,
        "duplicate": max(_pair_gains(0, 0)) - single,
        "independent": max(_pair_gains(independent, independent)) - single,
        "best": max(map(max, corners)) - single,
        "guaranteed": max(map(min, zip(*corners))) - single,
    }


def _timely_subsets() -> Iterator[Counts]:
    # Same twenty atoms as visibility(), with cell order S+, S-, F+, F-.
    cells = (0,) * 9 + (1, 2) + (3,) * 9
    for subset in combinations(range(len(cells)), 10):
        counts = [0] * 4
        for i in subset:
            counts[cells[i]] += 1
        a, _, c, d = counts
        if a + d == 9 and a + c == 2:
            yield a, counts[1], c, d


def _timely_rules(counts: Counts) -> tuple[Amount, ...]:
    a, b, c, d = counts
    return _rules([Fraction(a * SPARE + c * FULL, 20),
                   Fraction(b * SPARE + d * FULL, 20)])


def _purchase_value(q: Amount) -> Amount:
    # The decision maker must select one rule under the current belief.
    gains = zip(_timely_rules(ADVERSE), _timely_rules(FAVORABLE))
    return max(0, max((1 - q) * a + q * b for a, b in gains) - FEE)


def audit_ceiling(q: Amount) -> Amount:
    """USD for learning a persistent timing regime perfectly before purchase.

    The caller supplies a prior probability independently of subset counts.
    """
    _probability(q)
    return (1 - q) * _purchase_value(0) + q * _purchase_value(1) - _purchase_value(q)


def audit_net(n: int) -> Amount:
    """Value a fixed IID audit at equal prior, USD 50 per timely positive.

    The regime persists through the purchase. Labels are exact. Conditional
    on a timely positive, the chance of full capacity is 1/2 or zero.
    """
    if type(n) is not int or not 0 <= n <= 20:
        raise ValueError("the finite audit example covers 0 to 20 labels")
    value = -_purchase_value(HALF) - 50 * n
    for full in range(n + 1):
        adverse = HALF * Fraction(comb(n, full), 2 ** n)
        favorable = HALF if full == 0 else 0
        mass = adverse + favorable
        value += mass * _purchase_value(favorable / mass)
    return value


def deadlines() -> dict[str, object]:
    """No update on silence. Build is precommitted for unavailable reports."""
    laws = Counter(_timely_subsets())
    outcomes = []
    for cells, count in sorted(laws.items()):
        gains = _timely_rules(cells)
        outcomes.append({"timely": list(cells), "assignments": count,
                         "gross_by_rule": gains, "best_net": max(gains) - FEE})
    # For two timely positives, r is the fraction full among those positives.
    # Indifference when (2/20) * ((1-r) * SPARE + r * FULL) equals the fee.
    guarantee = max(map(min, zip(*(row["gross_by_rule"] for row in outcomes))))
    cutoff = Fraction(SPARE - 10 * FEE, SPARE - FULL)
    # Fixed IID design only, with perfect labels and a single prespecified look.
    zero_event_n = next(n for n in range(1, 101) if (1 - cutoff) ** n <= Fraction(1, 20))
    net = {n: audit_net(n) for n in range(21)}
    best_n = max(net, key=net.__getitem__)
    return {
        "laws": outcomes,
        "buy_below": cutoff,
        "fixed_iid_zero_event_n_at_5pct": zero_event_n,
        "perfect_audit_ceiling_equal_prior": audit_ceiling(HALF),
        "unconstrained_audit_at_50": {"labels": best_n, "net": net[best_n]},
        "best_net_with_5pct_rule_and_decline": max(v for n, v in net.items() if n == 0 or n >= zero_event_n),
        "request_guarantee_net": guarantee - FEE,
        "with_decline": max(0, guarantee - FEE),
    }


def _exact(value: object) -> int | str:
    if isinstance(value, Fraction):
        return int(value) if value.denominator == 1 else str(value)
    raise TypeError(type(value).__name__)


if __name__ == "__main__":
    if len(sys.argv) != 1:
        raise SystemExit("decision_oracles.py takes no arguments")
    print(json.dumps({"scope": "assumed_sim_only", "visibility": visibility(),
                      "routing": routing(), "reports": reports(), "deadlines": deadlines()},
                     default=_exact, sort_keys=True))
