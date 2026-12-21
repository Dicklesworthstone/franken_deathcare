"""Paired reach and witness tests on fully enumerated service networks."""
from dataclasses import replace
from itertools import product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as fixtures
import us_journey_compare as paired
from us_journey_model import Rule


class PairedReach(unittest.TestCase):
    def test_reference_schema_evidence_and_scope(self):
        current = Rule(area="DC", level="TR", priority="total", year=2021, day="2025-11-30")
        self.assertEqual(paired.reference_rule(current, '{"remove":["e0"],"cap":250}'),
                         Rule(area="DC", level="TR", year=2021, cap=250, remove=("e0",)))
        for text in ('null', '[]', '{', '{"remove":"e0"}', '{"cap":250,"cap":1000}', '{"area":"DC"}',
                     '{"level":"TR"}', '{"unknown":true}', '{"first":NaN}', '{"local":1}', ' '*65537):
            with self.subTest(reference=text[:30]), self.assertRaises(ValueError):
                paired.reference_rule(current, text)
        study = fixtures._study()
        for other in (replace(study, points=study.points[::-1]), fixtures._study(), replace(study, offset=7)):
            with self.assertRaisesRegex(ValueError, "identical"):
                paired.compare(other, Rule(), study, Rule())
        with self.assertRaisesRegex(ValueError, "identical"):
            paired.compare(study, Rule(), study, current)
        with self.assertRaisesRegex(ValueError, "outside scope"):
            paired.compare(study, Rule(), study, Rule(), "000000000000")

    def test_common_pair_requires_both_first_costs_and_both_budgets(self):
        study = fixtures._study()
        before = Rule()
        after = Rule(entry="no-service")
        code = study.points[0][0]
        report = paired.compare(study, before, study, after, code)
        self.assertEqual(report["origin"]["outcome"], "switched_common")
        self.assertEqual([x["first_m"] for x in report["origin"]["common"]], [100, 600])
        self.assertEqual(paired.compare(study, before, study, replace(after, budget=699.5/1609.344), code)
                         ["origin"]["outcome"], "reference_only")
        self.assertEqual(paired.compare(study, before, study, replace(after, budget=700.5/1609.344), code)
                         ["origin"]["outcome"], "switched_common")
        reverse = paired.compare(study, after, study, before)
        for a, b in (("reference", "current"), ("reference_only", "current_only"), ("longer", "shorter"),
                     ("both", "both"), ("same_pair", "same_pair"), ("switched_common", "switched_common")):
            self.assertEqual(reverse["totals"][a], report["totals"][b])
        study.first = fixtures._table([[(0, 50), (1, 100)], [(0, 120)], [], [(0, 110)], [(0, 70), (1, 110)]])
        r = paired.compare(study, before, study, after, code)
        self.assertEqual(r["origin"]["outcome"], "same_pair")
        self.assertEqual(r["totals"]["longer"], 20)
        self.assertEqual(r["counties"]["09110"]["both"], 13)

    def test_all_paired_loss_sets_against_explicit_routes(self):
        study = fixtures._study()
        code = study.points[0][0]
        # Explicit first -> last combinations for this center, independent of the two minima.
        routes = [("h0", "e0"), ("h0", "e2"), ("h1", "e1")]
        masks = list(fixtures._all_sets(["h0", "h1", "e0", "e1", "e2"]))
        seen = set()
        for left, right in product(masks, repeat=2):
            a, b = ([p for p in routes if not set(p) & excluded] for excluded in (left, right))
            both = set(a) & set(b)
            if a and b:
                expected = "same_pair" if a[0] == b[0] else "switched_common" if both else "no_common_pair"
            else:
                expected = "reference_only" if a else "current_only" if b else "neither"
            report = paired.compare(study, Rule(remove=tuple(sorted(left))),
                                    study, Rule(remove=tuple(sorted(right))), code)
            origin = report["origin"]
            self.assertEqual(origin["outcome"], expected, (left, right))
            self.assertEqual(bool(origin["common"]), bool(both))
            if both:
                for p in origin["common"]:
                    self.assertIn((p["home"], p["end"]), both)
            self.assertGreaterEqual(report["totals"][expected], 20)
            seen.add(expected)
        self.assertEqual(seen, set(paired.OUTCOMES))


if __name__ == "__main__":
    unittest.main(verbosity=2)
