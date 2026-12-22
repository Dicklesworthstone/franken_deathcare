"""Portable capacity inputs and --flow exhaustive checks in the GIS environment."""
from collections import Counter
from itertools import product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/"planning/plan_parts/tools")]
from planning_test_log import CommandLog
import test_us_journeys as examples
import us_journey_capacity as capacity
from us_journey_model import Rule

LOG = CommandLog(HERE/"us_journeys.py")


class CapacityInputs(unittest.TestCase):
    def test_invalid_controls(self):
        s = examples._study()
        loss = Rule(remove=("h0",))
        for growth in ((), (1, 1), (-1,), (501,), (True,), tuple(range(11))):
            with self.assertRaisesRegex(ValueError, "growth"):
                capacity.analyze(s, loss, growth=growth)
        for reserve in (-1, True, 331449282):
            with self.assertRaisesRegex(ValueError, "allowance"):
                capacity.analyze(s, loss, reserve=reserve)
        for invalid in (Rule(), Rule(area="FR", remove=("e1",)), Rule(budget=30, remove=("e1",))):
            with self.assertRaises(ValueError):
                capacity.analyze(s, invalid)
        for focus in ("FR", "AK"):
            with self.assertRaisesRegex(ValueError, "focus"):
                capacity.analyze(s, loss, focus=focus)

    def test_intact_national_occupancy_before_scope(self):
        s = examples._study()
        p = capacity._problem(s, Rule(area="CT", remove=("e0",)), "09110")
        self.assertEqual(p.totals["residents"], 13)
        self.assertEqual(p.totals["displaced"], 13)
        self.assertEqual(p.demand, Counter({(0,): 13}))
        self.assertEqual(p.demand, p.focus)
        self.assertEqual(p.baseline["homes"], {0: 33, 1: 11})
        self.assertEqual(p.fixed["homes"], {1: 11})
        self.assertEqual(p.onward, {0: (2,)})
        self.assertEqual(p.fixed["ends"], {1: 11})

    def test_road_detour_preserves_a_feasible_incumbent(self):
        s = examples._study()
        # A detour now makes h1 preferable at the first center. Its old pair
        # still fits, so all 44 occupants retain their original room.
        revised = {0: [(1, 100), (0, 140), (2, 200)]}
        p = capacity._problem(s, Rule(), None, changes=(revised, {}))
        self.assertEqual(p.fixed, p.baseline)
        self.assertEqual(p.totals["displaced"], 0)
        # Removing the incumbent transfer displaces both centers using h0.
        # The center outside the selected area must also release its room.
        p = capacity._problem(s, Rule(area="CT"), "09110", changes=(revised, {0: [(2, 800)]}))
        self.assertEqual(p.fixed["homes"], {1: 11})
        self.assertEqual(p.fixed["ends"], {1: 11})
        self.assertEqual(p.totals["displaced"], 13)
        self.assertEqual(p.demand, Counter({(0,): 13}))
        self.assertEqual(p.onward, {0: (2,)})
        # Geographic loss, permission to reassign, and focus are distinct.
        p = capacity._problem(s, Rule(), "DC", changes=({3: []}, {0: []}))
        self.assertEqual(p.totals["geographic_loss"], 13)
        self.assertEqual(p.totals["focus_reachable"], 20)
        self.assertEqual(p.demand, Counter({(1,): 20}))
        with self.assertRaisesRegex(ValueError, "nonbinding"):
            capacity._problem(s, Rule(budget=31), None, changes=(revised, {}))


def _brute(demand, onward, first, second):
    """Enumerate serving or declining each unit, without an optimization library."""
    paths = []
    for homes, n in demand.items():
        options = [None]+[(h, j) for h in homes for j in onward[h]]
        paths.extend([options]*n)
    possible = 0
    for selection in product(*paths):
        homes = Counter(v[0] for v in selection if v)
        ends = Counter(v[1] for v in selection if v)
        if homes <= Counter(first) and ends <= Counter(second):
            possible = max(possible, sum(homes.values()))
    return possible


def flows():
    class FlowTests(unittest.TestCase):
        def test_first_sufficient_whole_percent_against_linear_scan(self):
            for original, end, n, reserve in ((100, 100, 37, 0), (2, 1, 3, 0), (1, 1, 5, 0),
                                               (1, 0, 6, 0), (0, 0, 3, 3), (0, 0, 0, 0),
                                               (9, 8, 6, 2), (33, 11, 6, 1)):
                baseline = {"homes": Counter({0: original}), "ends": Counter({0: end})}
                p = capacity.Problem(Counter({(0,): n}) if n else Counter(), Counter(), {0: (0,)},
                                     baseline, baseline, Counter(displaced=n))
                expected = next((pct for pct in range(501)
                                 if min(original*pct//100, end*pct//100)+reserve >= n), None)
                curve = capacity._curve(p, (50, 100), reserve, None)
                result = capacity._threshold(p, reserve, curve)
                self.assertEqual(result["growth_pct"], expected)
                if expected is not None:
                    self.assertEqual(result["attainable"]["recovered"], n)
                if expected != 0:
                    prior = result["last_insufficient"]
                    self.assertEqual(prior["growth_pct"], expected-1 if expected is not None else 500)
                    self.assertGreater(prior["shortfall"], 0)
                    self.assertEqual(prior["recovered"], prior["min_cut"])
                    self.assertEqual(prior["recovered"]+prior["shortfall"], n)
                else:
                    self.assertIsNone(result["last_insufficient"])

        def test_independent_allocation_oracle(self):
            choices = ((0,), (1,), (0, 1))
            demand = Counter({k: 1 for k in choices})
            for left, right in product(choices, repeat=2):
                onward = {0: left, 1: right}
                for a, b, x, y in product(range(3), repeat=4):
                    homes, ends = {0: a, 1: b}, {0: x, 1: y}
                    result = capacity._solve(demand, onward, homes, ends)
                    self.assertEqual(result["recovered"], _brute(demand, onward, homes, ends))
                    self.assertEqual(result["min_cut"], result["recovered"])
                    self.assertEqual(sum(result["cut"][k] for k in ("residents", "funeral_room", "endpoint_room")),
                                     result["min_cut"])

        def test_two_distinct_bottlenecks(self):
            # With either stage relaxed both units fit. Capping both removes every journey.
            p = capacity.Problem(Counter({(0, 1): 2}), Counter({(0, 1): 1}), {0: (0,), 1: (1,)},
                                 {"homes": Counter({0: 2}), "ends": Counter({1: 2})},
                                 {"homes": Counter(), "ends": Counter()}, Counter(displaced=2))
            row, = capacity._curve(p, [0], 0, "DC")
            self.assertEqual(row["coupling_gap"], 2)
            self.assertEqual(row["recovered"], 0)
            row, = capacity._curve(p, [0], 1, "DC")
            self.assertEqual(row["recovered"], 2)
            self.assertEqual(row["focus_recovered"], dict(lower=1, upper=1))

        def test_focus_contention_and_volume_limits(self):
            p = capacity.Problem(Counter({(0,): 9}), Counter({(0,): 6}), {0: (0,)},
                                 {"homes": Counter({0: 5}), "ends": Counter({0: 5})},
                                 {"homes": Counter(), "ends": Counter()}, Counter(displaced=9))
            partial, full = capacity._curve(p, [100, 0], 0, "DC")
            self.assertEqual(partial["focus_recovered"], dict(lower=2, upper=5))
            self.assertEqual(full["focus_recovered"], dict(lower=6, upper=6))
            n = capacity.lab.TOTAL
            self.assertEqual(capacity._solve(Counter({(0,): n}), {0: (0,)}, {0: 7*n}, {0: 7*n})["recovered"], n)
            for invalid in (Counter({(0,): n+1}), Counter({(0, 0): 1}), Counter({(): 1}),
                            Counter({(1,): 1}), Counter({(0,): 0})):
                with self.assertRaises(ValueError):
                    capacity._solve(invalid, {0: (0,)}, {0: 5}, {0: 5})

        def test_released_slots_new_sites_and_inaccessible(self):
            result = capacity.analyze(examples._study(), Rule(remove=("e0",)), [50, 0])
            self.assertEqual([v["recovered"] for v in result["scenarios"]], [0, 5])
            result = capacity.analyze(examples._study(), Rule(remove=("e0",)), [0], reserve=40)
            self.assertEqual(result["scenarios"][0]["recovered"], 33)
            result = capacity.analyze(examples._study(), Rule(remove=("h0", "e1")), [500], reserve=40)
            self.assertEqual(result["totals"]["geographic_loss"], 44)
            self.assertEqual(result["scenarios"][0]["recovered"], 0)

    return unittest.defaultTestLoader.loadTestsFromTestCase(FlowTests)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(CapacityInputs)
    if len(sys.argv) == 1:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    if sys.argv[1:] != ["--flow"]:
        sys.exit(__doc__)
    suite.addTests(flows())
    sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-journey-capacity.jsonl",
                           method=capacity.METHOD["schema"]))
