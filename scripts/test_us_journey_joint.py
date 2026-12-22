"""Exact allocation examples and invalid primal/dual witnesses. --solve exercises the optimizer."""
from collections import Counter
from copy import deepcopy
from dataclasses import replace
from itertools import product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_journey_joint as joint
from us_journey_joint import Market, UNIT
from us_journey_slots import Network


def _trap():
    # Flexible group 0 needs slot 0 because group 1 needs endpoint 1.
    # Group 2 needs that very same first slot. Switching service at slot 1
    # makes all four appear to fit despite the collision.
    return Market([(0, 1, (0, 1)), (0, 1, (2,)), (1, 1, (0,)), (1, 1, (1, 3))],
                  [{0: (0,), 1: (1,), 2: (1,)}, {0: (2,), 1: (2,), 3: (2,)}],
                  dict.fromkeys(range(4), 1), {0: 1, 1: 1, 2: 2}, [])


def _enumerate(m):
    assignments = [[None]+[(h, j) for h in group for j in m.onward[k][h]]
                   for k, amount, group in m.groups for _ in range(amount)]
    best = 0
    for candidate in product(*assignments):
        pairs = [p for p in candidate if p]
        if len(pairs) <= best:
            continue
        if all(sum(e[i] == k for e in pairs) <= v for i, rooms in enumerate((m.first, m.second))
               for k, v in rooms.items()):
            best = len(pairs)
    return best


class Proofs(unittest.TestCase):
    def test_only_the_first_listing_date_is_shared(self):
        def graph(day, endpoint):
            first, second = (7, day), (endpoint, day+2)
            return Network(Counter({(first,): 1}), Counter({(first,): 1}), {(first,): [(day, True, 1)]},
                           {first: (second,)}, {first: 1}, {second: 1}, [dict(pool=1, area=1)], 5)

        a, b = graph(0, 0), graph(0, 1)
        m = joint.combine([a, b])
        self.assertEqual((len(m.groups), len(m.first), len(m.second), m.size), (2, 1, 2, 4))
        self.assertEqual(_enumerate(m), 1)
        self.assertEqual(_enumerate(joint.combine([a, graph(1, 1)])), 2)
        for pair in ([a], [a, b, b], [a, a], [a, replace(b, first={(7, 0): 2})],
                     [a, replace(b, edges=joint.MAX_EDGES-4)]):
            with self.assertRaises(ValueError):
                joint.combine(pair)
        self.assertEqual(joint.combine([a, replace(b, edges=joint.MAX_EDGES-5)]).groups, m.groups)

    def test_empty_service_and_limited_onward_room(self):
        m = Market([(0, 20, (0,)), (1, 2, (0, 1))], [{0: (0,)}, {0: (1,), 1: (1,)}],
                   {0: 4, 1: 5}, {0: 1, 1: 4}, [])
        self.assertEqual(joint._split(m), [{0: 1}, {0: 2, 1: 2}])
        self.assertEqual(joint._split(Market([], [{}, {}], {}, {}, [])), [{}, {}])

    def test_cover_and_transformation_trap(self):
        m = _trap()
        good = dict(unit=UNIT, paths=[[0, 0, 0, 1], [1, 2, 1, 1], [3, 3, 2, 1]],
                    prices=[[[3, UNIT]], [[0, UNIT]], [[1, UNIT]]])
        self.assertEqual(_enumerate(m), 3)
        self.assertEqual(joint.check(m, good), (3, 3))
        for extra in ([[2, 0, 2, 1]], [[0, 1, 1, 1]], [[1, 1, 1, 1]], [[6, 1, 1, 1]]):
            with self.assertRaises(ValueError):
                joint.check(m, dict(good, paths=good["paths"]+extra))
        with self.assertRaisesRegex(ValueError, "second slot"):
            joint.check(m, dict(good, paths=[[0, 1, 2, 1], [1, 2, 1, 1], [2, 0, 2, 1], [3, 3, 2, 1]]))

    def test_invalid_witness_and_undercharged_edges(self):
        m = _trap()
        proof = dict(unit=UNIT, paths=[], prices=[[[3, UNIT]], [[0, UNIT]], [[1, UNIT]]])
        self.assertEqual(joint.check(m, proof), (0, 3))
        for i in range(3):
            bad = deepcopy(proof)
            bad["prices"][i][0][1] -= 1
            with self.assertRaisesRegex(ValueError, "not covered"):
                joint.check(m, bad)
            for v in (False, 0, -1, 1.5, UNIT+1):
                bad["prices"][i][0][1] = v
                with self.assertRaises(ValueError):
                    joint.check(m, bad)
            bad = deepcopy(proof)
            bad["prices"][i] *= 2
            with self.assertRaises(ValueError):
                joint.check(m, bad)
        for path in ([0, 0, 0, 0], [-1, 0, 0, 1], [0, 0, 0, False], [0, 0, 0, 1.0],
                     [1, 2, 1, -2], [0, 1, 1], [0, 0, 0, 2]):
            with self.assertRaises(ValueError):
                joint.check(m, dict(proof, paths=[path]))
        for edit in (dict(unit=1), dict(unit=float(UNIT)), dict(extra=0), dict(prices=[]), dict(paths=None)):
            with self.assertRaises(ValueError):
                joint.check(m, proof | edit)

    def test_integer_cover_survives_an_inexact_lp_result(self):
        m = _trap()
        for values in ([0.0]*11, [-0.9999994]*11, [-1.5]*11, [-0.5]*11):
            prices = joint._make_cover(m, values)
            self.assertGreaterEqual(joint._cover(m, prices), _enumerate(m))


def solver_tests():
    class Programs(unittest.TestCase):
        def test_repair_preserves_fixed_flows_and_requires_the_full_bound(self):
            import numpy as np
            from scipy.optimize import LinearConstraint

            # One shared day, two arrivals. Only the first service's two
            # outgoing legs need a decision. Their signed balance must be -1.
            m = Market([(0, 1, (0,)), (1, 1, (0,))], [{0: (0, 1)}, {0: (2,)}],
                       {0: 2}, {0: 1, 1: 1, 2: 1}, [])
            objective, matrix, room = joint._problem(m)
            lower = np.r_[np.full(len(room), -np.inf), 0, 0]
            upper = np.r_[room, 0, 0]
            seed = np.array([1, 1, .5, .5, 1])
            free = seed != np.rint(seed)
            original = seed.copy()

            def repair(bound, target=2):
                return joint._repair(objective, LinearConstraint(matrix, lower, bound), seed, free, target)

            solution = repair(upper)
            # CSR stores column indices. The set of affected rows must be
            # identical regardless of the sparse input format.
            rows = LinearConstraint(matrix.tocsr(), lower, upper)
            np.testing.assert_array_equal(joint._repair(objective, rows, seed, free, 2), solution)
            np.testing.assert_array_equal(seed, original)
            np.testing.assert_array_equal(solution[~free], seed[~free])
            self.assertEqual(sorted(solution[free]), [0, 1])
            proof = dict(unit=UNIT, paths=joint._paths(m, solution), prices=[[], [[0, UNIT]], []])
            self.assertEqual(joint.check(m, proof), (2, 2))
            # A valid but loose cover could allow a better assignment if fixed
            # legs were reopened. A restricted result cannot certify that case.
            self.assertIsNone(repair(upper, 3))
            # The untouched shared slot is already overdrawn.
            no_shared = upper.copy()
            no_shared[2] = 1
            self.assertIsNone(repair(no_shared))
            # The two free endpoints cannot satisfy the fixed incoming flow.
            no_ends = upper.copy()
            no_ends[3:5] = 0
            self.assertIsNone(repair(no_ends))

        def test_two_upper_bounds_are_independent(self):
            # A switch to the second service can bypass the first service's
            # endpoint limit. Conversely, two alone runs can double-count h.
            one = Market([(0, 4, (0,)), (1, 1, (0,))], [{0: (0,)}, {0: (1,)}], {0: 5}, {0: 1, 1: 4}, [])
            two = replace(one, first={0: 1})
            for m, expected in ((one, (2, 5, 2)), (two, (2, 1, 1))):
                bounds, paths = joint.screen(m)
                self.assertEqual((sum(bounds["alone"]), bounds["switching"], bounds["upper"]), expected)
                self.assertEqual(_enumerate(m), expected[2])
                self.assertEqual(sum(p[3] for p in paths), expected[2])
                with self.assertRaisesRegex(ValueError, "relaxed"):
                    joint._flow(m, None, m.first, witness=True)

        def test_switching_and_fractional_traps(self):
            fractional = Market([(0, 1, (0, 1, 3)), (0, 1, (2,)), (1, 1, (0, 2, 3)), (1, 1, (0,))],
                                [{0: (0, 1), 1: (0,), 2: (0,), 3: (1,)},
                                 {0: (2, 3), 1: (2,), 2: (2,), 3: (2,)}],
                                dict.fromkeys(range(4), 1), dict.fromkeys(range(4), 1), [])
            for m in (_trap(), fractional):
                self.assertEqual(_enumerate(m), 3)
                self.assertEqual(joint.check(m, joint.optimize(m)), (3, 3))
            # Doubling this disconnected half-integral problem leaves a genuine cover gap of one.
            m = Market(fractional.groups+[(i, n, tuple(h+4 for h in hs)) for i, n, hs in fractional.groups],
                       [v | {k+4: tuple(j+4 for j in js) for k, js in v.items()} for v in fractional.onward],
                       dict.fromkeys(range(8), 1), dict.fromkeys(range(8), 1), [])
            self.assertEqual(joint.check(m, joint.optimize(m)), (6, 7))

        def test_every_nonempty_pair_of_home_and_endpoint_choices(self):
            choices = ((0,), (1,), (0, 1))
            for g0, g1, j0, j1, amount in product(choices, choices, choices, choices, (1, 2)):
                m = Market([(0, amount, g0), (1, 1, g1)],
                           [{h: j0 for h in g0}, {h: tuple(j+2 for j in j1) for h in g1}],
                           {0: 1, 1: 2}, {0: 1, 1: 1, 2: 1, 3: 1}, [])
                best = _enumerate(m)
                self.assertEqual(joint.check(m, joint.optimize(m)), (best, best))
                bounds, paths = joint.screen(m)
                self.assertLessEqual(sum(bounds["reserved"]), best)
                self.assertLessEqual(best, min(bounds["switching"], sum(bounds["alone"])))
                feasible = dict(unit=UNIT, paths=paths, prices=[[[0, UNIT], [1, UNIT]], [], []])
                self.assertEqual(joint.check(m, feasible), (sum(bounds["reserved"]), amount+1))
            m = Market([], [{}, {}], {}, {}, [])
            self.assertEqual(joint.check(m, joint.optimize(m)), (0, 0))

    return unittest.defaultTestLoader.loadTestsFromTestCase(Programs)


if __name__ == "__main__":
    if sys.argv[1:] == ["--solve"]:
        tests = unittest.TestSuite([unittest.defaultTestLoader.loadTestsFromTestCase(Proofs), solver_tests()])
        sys.exit(not unittest.TextTestRunner(verbosity=2).run(tests).wasSuccessful())
    unittest.main()
