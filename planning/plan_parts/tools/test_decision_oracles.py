"""Known answers and logged command replay for the finite decision examples."""

import json
import sys
import unittest
from fractions import Fraction as F
from itertools import product
from math import comb
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parents[2]
sys.path[:0] = [str(TOOLS), str(ROOT / "scripts")]
import decision_oracles as oracle  # noqa: E402
from planning_test_log import CommandLog  # noqa: E402

LOG = ROOT / "target/test-logs/decision-oracles.jsonl"
COMMAND = CommandLog(TOOLS / "decision_oracles.py")


class DecisionTests(unittest.TestCase):
    def test_fixed_tape(self):
        result = oracle.visibility()
        self.assertEqual(result, dict(cost=77900, perfect=73500, ties=10 * 10,
                                      before_review=0, after_review=1))
        self.assertEqual(result["cost"] - result["perfect"], 4400)

    def test_irrevocable_slot(self):
        self.assertEqual(oracle.routing(), dict(known_pair=80, commit=60, hindsight=F(105, 2),
                                               tied=False, feasible_leaves=2, common_actions=0))
        for p in (0, F(65, 100), F(2, 3), F(67, 100), 1):
            with self.subTest(p=p):
                result = oracle.routing(p)
                self.assertEqual(result["commit"], 25 + 70 * p if p <= F(2, 3) else 55 + 25 * p)
                self.assertEqual(result["tied"], p == F(2, 3))
                self.assertLessEqual(result["hindsight"], result["commit"])
        for p in (-1, F(11, 10), 0.5, True):
            with self.assertRaises(ValueError):
                oracle.routing(p)

    def test_reservation_witnesses(self):
        # Cardinalities alone cannot distinguish leaving B its only slot
        # from assigning A to that same slot in both hidden continuations.
        both = {0, 1}
        menus = (set(), {0}, {1}, both)
        for a, b in product(menus, repeat=2):
            with self.subTest(a=a, b=b):
                expected = [(s, 1 - s) for s in (0, 1) if s in a and 1 - s in b]
                self.assertEqual(oracle._slot_pairs(a, b), expected)
        # KA-DC-31 and its infeasible twin. Equal weight on the two
        # arrival orders here is separate from the probability B appears.
        self.assertEqual(oracle._slot_pairs({1}, {1}), [])
        fifo = [(25, 55)[a] + (25, 70)[b] for a, b in oracle._slot_pairs(both, both)]
        self.assertEqual(fifo, [95, 80])
        self.assertEqual(F(sum(fifo), len(fifo)), F(175, 2))
        first = [{a for a, _ in oracle._slot_pairs(both, b)} for b in ({0}, {1}, both)]
        self.assertEqual(first, [{1}, {0}, both])
        self.assertFalse(first[0] & first[1])
        self.assertEqual(first[0] & first[2], {1})  # One branch gains an eligible backup.
        for invalid in (-1, 2, True, 1.0):
            for a, b in (({invalid}, both), (both, {invalid})):
                with self.assertRaisesRegex(ValueError, "unknown slot"):
                    oracle._slot_pairs(a, b)

    def test_two_reports(self):
        self.assertEqual(oracle.reports(), dict(single=17100, duplicate=0, independent=90,
                                              best=2250, guaranteed=0))
        grid = [F(i, 100) for i in range(11)]
        for x, y in [*product(grid, repeat=2), (F(1, 23), F(1, 11))]:
            with self.subTest(x=x, y=y):
                gains = oracle._pair_gains(x, y)
                # Each discordance transfers this much gain from *each*
                # diagonal. The high bit trades on ++, the low bit on --.
                shift = (43000 * x - 45000 * y) / 2
                cells = (17100 - shift, shift, shift, -18100 - shift)
                by_mask = tuple(sum(g for bit, g in enumerate(reversed(cells)) if mask & (1 << bit))
                                for mask in range(16))
                self.assertEqual(gains, by_mask)
                self.assertEqual(max(gains) - 17100, abs(shift))

    def test_guarantee_commits_to_one_rule(self):
        # The duplicate corner masks a max/min swap on the full rectangle.
        # On these two laws the optimal responses to discordance conflict.
        laws = [oracle._pair_gains(F(1, 10), 0), oracle._pair_gains(0, F(1, 10))]
        self.assertEqual([row.index(max(row)) for row in laws], [0b1110, 0b1000])
        self.assertEqual(min(map(max, laws)) - 17100, 2150)
        self.assertEqual(oracle._guaranteed_gain(laws) - 17100, 0)
        for row in laws:
            self.assertEqual(row[0b1100], 17100)  # Use only report one.
            self.assertEqual(row[0b1010], 17100)  # Use only report two.
        with self.assertRaises(ValueError):
            oracle._guaranteed_gain([laws[0], laws[1][:-1]])

    def test_impossible_laws(self):
        for bad in (-1, F(101, 1000), 0.1, False, None):
            for args in ((bad, 0), (0, bad)):
                with self.subTest(args=args), self.assertRaises(ValueError):
                    oracle._pair_gains(*args)
        # Counts outside support, the wrong conditional margins, and
        # non-integers must never be priced as an admissible law.
        for cells in ((1, 0, 1), (0, -1, 2, 9), (3, 2, -1, 6), (0, 0, 0, 0),
                      (1, 1, 1, 7), (2, 0, 1, 7), (True, 0, 1, 8), (2, 1, 0, 7.0)):
            with self.subTest(cells=cells), self.assertRaises(ValueError):
                oracle._timely_rules(cells)

    def test_matched_summaries(self):
        result = oracle.deadlines()
        self.assertEqual(result["laws"], [
            dict(timely=[1, 0, 1, 8], assignments=9 * 9,
                 gross_by_rule=(0, -18000, -100, -18100), best_net=-3000),
            dict(timely=[2, 1, 0, 7], assignments=comb(9, 2) * comb(9, 7),
                 gross_by_rule=(0, -13600, 4300, -9300), best_net=1300),
        ])
        self.assertEqual(result["request_guarantee_net"], -3000)
        self.assertEqual(result["with_decline"], 0)
        self.assertEqual(result["buy_below"], F(13, 88))
        # t is the weight of the second timing law, independent of counts.
        for t in (0, F(1, 44), F(1, 2), F(31, 44), F(71, 100), 1):
            gains = [row["gross_by_rule"] for row in result["laws"]]
            best = max((1 - t) * a + t * b for a, b in zip(*gains))
            self.assertEqual(best > 0, t > F(1, 44))
            self.assertEqual(best > 3000, (1 - t) * F(1, 2) < result["buy_below"])
            if t == F(31, 44):
                self.assertEqual(best, 3000)

    def test_audit_price_and_sample(self):
        result = oracle.deadlines()
        self.assertEqual(result["fixed_iid_zero_event_n_at_5pct"], 19)
        self.assertGreater(F(75, 88) ** 18, F(1, 20))
        self.assertLess(F(75, 88) ** 19, F(1, 20))
        self.assertEqual(result["perfect_audit_ceiling_equal_prior"], 650)
        for i in range(89):
            q = F(i, 88)
            self.assertEqual(oracle.audit_ceiling(q), 1300 * q - max(0, 4400 * q - 3100))
        for q in (None, 0.5, True, -1, F(89, 88)):
            with self.subTest(q=q), self.assertRaises(ValueError):
                oracle.audit_ceiling(q)

    def test_audit_null_support(self):
        result = oracle.deadlines()
        self.assertEqual(result["zero_event_null_floor"], F(13, 88))
        self.assertEqual(result["two_regimes_only_at_5pct"], {
            "null_floor": F(1, 2), "minimum_labels": 5, "best_net_with_decline": F(5625, 16),
        })
        self.assertGreater(F(1, 2) ** 4, F(1, 20))
        self.assertLess(F(1, 2) ** 5, F(1, 20))
        self.assertGreater(F(75, 88) ** 5, F(1, 20))
        with self.assertRaisesRegex(ValueError, "no qualifying"):
            oracle._zero_event_design(F(13, 88), {0: 0, 18: -250})

    def test_noisy_audit(self):
        for n in range(21):
            with self.subTest(n=n):
                # Any full label identifies the adverse regime. Only the
                # all-spare outcome can justify a purchase in this example.
                gross = max(0, 650 - F(1550, 2 ** n))
                self.assertEqual(oracle.audit_net(n), gross - 50 * n)
        self.assertEqual(oracle.audit_net(5), F(5625, 16))
        result = oracle.deadlines()
        self.assertEqual(result["unconstrained_audit_at_50"], {"labels": 4, "net": F(2825, 8)})
        self.assertEqual(result["best_net_with_5pct_rule_and_decline"], 0)
        for n in (-1, 21, True, 1.5):
            with self.assertRaises(ValueError):
                oracle.audit_net(n)


class CommandTests(unittest.TestCase):
    def _run(self, step, args, expected, timeout=30):
        stdout, observed, digest = COMMAND.run(step, args, expected, timeout)
        if "digest" in expected:
            observed["digest"] = digest
        if "answers" in expected:
            try:
                observed["answers"] = json.loads(stdout)
                # Exact JSON also distinguishes booleans from 0/1, floats
                # from integers and repeated keys from canonical objects.
                observed["canonical"] = stdout == (json.dumps(expected["answers"], sort_keys=True) + "\n").encode()
            except ValueError as exc:
                observed["parse_error"] = str(exc)
        self.assertEqual(observed, expected)
        return digest

    def test_replay(self):
        expected = {"exit": 0, "stderr": "", "rows": 1, "canonical": True, "answers": {
            "scope": "assumed_sim_only",
            "visibility": dict(cost=77900, perfect=73500, ties=100, before_review=0, after_review=1),
            "routing": dict(known_pair=80, commit=60, hindsight="105/2", tied=False,
                            feasible_leaves=2, common_actions=0),
            "reports": dict(single=17100, duplicate=0, independent=90, best=2250, guaranteed=0),
            "deadlines": {
                "laws": [
                    dict(timely=[1, 0, 1, 8], assignments=81,
                         gross_by_rule=[0, -18000, -100, -18100], best_net=-3000),
                    dict(timely=[2, 1, 0, 7], assignments=1296,
                         gross_by_rule=[0, -13600, 4300, -9300], best_net=1300),
                ],
                "buy_below": "13/88", "request_guarantee_net": -3000, "with_decline": 0,
                "perfect_audit_ceiling_equal_prior": 650, "zero_event_null_floor": "13/88",
                "fixed_iid_zero_event_n_at_5pct": 19, "best_net_with_5pct_rule_and_decline": 0,
                "two_regimes_only_at_5pct": dict(null_floor="1/2", minimum_labels=5,
                                                best_net_with_decline="5625/16"),
                "unconstrained_audit_at_50": dict(labels=4, net="2825/8"),
            },
        }}
        digest = self._run("evaluate", [], expected)
        self._run("replay", [], {**expected, "digest": digest})

    def test_invalid_invocation(self):
        self._run("reject", ["--live"], {"exit": 1, "rows": 0,
                                         "stderr": "decision_oracles.py takes no arguments"})


if __name__ == "__main__":
    raise SystemExit(COMMAND.run_suite(unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__]), LOG))
