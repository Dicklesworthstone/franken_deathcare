"""Portable cases, --verify DIRECTORY PIN [--chrome], or RUN MAP MAP_PIN PLACES PLACES_PIN NEW [--chrome]."""
from collections import Counter
import os
from pathlib import Path
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_roads as roads
import test_us_paths as service
from us_roads import net, site
from test_us_paths import previous, payroll, winter, LOG


class RoadTests(unittest.TestCase):
    def test_selection_and_distance_boundary(self):
        rule = roads.Rule(miles=10)
        self.assertAlmostEqual(rule.metres, 16093.44)
        for bad in ({"miles": float("nan")}, {"miles": float("inf")}, {"miles": 0}, {"miles": -1},
                    {"miles": 500.01}, {"miles": True}, {"cap": 249}, {"cap": 1000.0}, {"level": "block"},
                    {"role": "ov_cluster"}, {"role": "home"}, {"year": 2026}):
            with self.assertRaises(ValueError):
                roads.Rule(**bad)
        self.assertTrue(roads._attachable([250000], 250))
        self.assertFalse(roads._attachable([250001], 250))
        self.assertFalse(roads._attachable(None, 1000))
        self.assertEqual(roads._class(True, True, 123, 123, True), "within")
        self.assertEqual(roads._class(True, True, 124, 123, True), "detour")
        self.assertEqual(roads._class(False, True, 124, 123, True), "far")
        self.assertEqual(roads._class(False, False, None, 123, False), "no_origin")
        self.assertEqual(roads._class(True, True, None, 123, False), "isolated")
        self.assertEqual(roads._class(True, True, None, 123, True), "direction")
        for values in ((False, True, 123, 123, True), (True, False, 99, 123, False), (True, True, 80, 123, False)):
            with self.assertRaises(ValueError):
                roads._class(*values)

    def test_gaps_reroutes_and_loss(self):
        # Powers of two make every subset identifiable. Index zero is a valid destination.
        points = [[f"0900100000{i}1", 2**i] for i in range(7)]
        link = [250000, 5, 0, 3, 4]
        approaches = [link, link, link, None, [300, 3, 5, 2, 2], link, link]
        direct = [[1, 500, 0, 900] for _ in points]
        direct[0] = [1, 500, 0, 750]
        direct[2] = [1, 1800, 0, 1900]
        direct[6] = [0, 0, 1, 3000]
        catalog = [["home", "", "NY"], ["home2", "", "CT"]]
        empty = [None]*4
        choices = [[0, 800, 1, 900], [1, 2000, 0, 3000], [1, 2000, None, None],
                   empty, empty, empty, [0, 0, 1, 3000]]
        scope = {p[0]: "09190" if i < 5 else "09140" for i, p in enumerate(points)}
        args = (catalog, roads.Origins(points, approaches, direct, {4: 2}, scope), choices, 0)
        totals, by_area, markers, delta, hist, picked = roads._account(roads.Rule(miles=1), *args, points[6][0])
        self.assertEqual([totals[k] for k in roads.CLASSES], [65, 2, 4, 8, 16, 32])
        self.assertEqual(totals["residents"], 127)
        self.assertEqual(totals["direct"], 123)
        self.assertEqual(totals["routed"], 71)
        self.assertEqual(totals["uncertain_inside"], 56)
        self.assertEqual(totals["changed_within"], 1)
        self.assertEqual(totals["cross_state"], 65)
        self.assertEqual(totals["lost_direct"], 64)
        self.assertEqual((totals["affected"], totals["retained"], totals["lost"]), (65, 1, 64))
        self.assertEqual(markers[0], dict(assigned=65, within=65, lost=64))
        self.assertEqual(by_area["09190"]["uncertain_inside"], 24)
        self.assertEqual(picked, (6, "09140", "within"))
        self.assertEqual(roads._histogram(hist)["p90_m"], 0)
        self.assertEqual(roads._histogram(hist)["p99_m"], 2000)
        self.assertEqual(roads._histogram(delta)["p50_m"], 0)
        self.assertIsNone(roads._histogram(Counter())["p50_m"])
        selected = roads._account(roads.Rule(miles=1, area="09140"), *args, None)
        self.assertEqual(selected[0]["residents"], 96)
        for area in ("09001", "NY", "ZZ"):
            with self.assertRaisesRegex(ValueError, "unknown"):
                roads._account(roads.Rule(area=area), *args, None)
        with self.assertRaisesRegex(ValueError, "unknown"):
            roads._account(roads.Rule(area="09190"), *args, points[6][0])

    def test_validate_links_and_stricter_choices(self):
        nearby = [2000, 9, 0, 2, 5]
        far = [250001, 201, 0, 1, 5]
        links = [far, nearby, nearby, None, [5, 81, 0, 3, 6]]
        roads._validate_links(links, 7)
        evidence = roads._connector(nearby)
        self.assertEqual((evidence["metres"], evidence["way"], evidence["direction"]), (2, 9, "reverse"))
        for bad in ([0, 0, 0, 2, 5], [1000001, 1, 2, 3, 1], [3, 1, 25, 3, 3], [8, 8, 4, 0, 1], [4, 3, 1, 3, 7]):
            with self.assertRaises(ValueError):
                roads._validate_links([bad], 7)
        base = [0, 600, 1, 680]
        tight = [1, 680, 2, 1000]
        direct = [[0, 300, 2, 530]]
        block = dict(nearest=net._pack([base]), tight=net._pack([[0, *tight]]))
        self.assertEqual(roads._pairs(block, 250), [tight])
        self.assertEqual(roads._pairs(block, 1000), [base])

        def verify(a, b):
            roads._validate_rows([a], [b], direct, [nearby], links, {0, 1, 2, 3, 4})

        verify(base, tight)
        verify(base, [1, 680, None, None])
        for bad in ([2, 710, None, None], [1, 680, 1, 850], [1, 680, 3, 710], [1, 680, 2, 679],
                    [None, 200, None, None], [None, None, 1, 680], [1, 680, 4, 700], [1, 680, 0, 900],
                    [1, 680, 5, 700], [1, 679, None, None]):
            with self.assertRaises(ValueError):
                verify(base, bad)
        with self.assertRaises(ValueError):
            verify([0, 150, None, None], [None]*4)
        with self.assertRaises(ValueError):
            verify([None]*4, tight)
        with self.assertRaisesRegex(ValueError, "L-ODBL"):
            roads._read_projection(HERE, "f"*64, {})

    def test_radius_distribution(self):
        hist = Counter({0: 10, 71: 40, 500: 40, 1403: 10})
        self.assertEqual(roads._histogram(hist), dict(p50_m=71, p90_m=500, p99_m=1403, mean_m=368.7))

    def test_paired_approaches(self):
        points = [[f"0100100000{i}1", 1 << i] for i in range(6)]
        wide = [[1, 250] for _ in points]
        tight = [[None, None], [None, None], [2, 300], [3, 1100], [1, 250], [1, 250]]
        approaches = [[250001], [250000], [5], [10], [10], [10]]
        bridge = {points[-1][0]: "01003"}
        origins = roads.Origins(points, approaches, [], {}, bridge)
        s = roads._sensitivity(origins, wide, tight, {"01001"}, 1000)
        self.assertEqual(s["totals"], dict(within_1000=31, within_250=20, lost_origin=1,
                                          lost_destination=10, changed=12, changed_within=4))
        self.assertEqual(s["counties"]["01001"], s["totals"])
        wide[4] = [None, None]
        with self.assertRaisesRegex(ValueError, "created coverage"):
            roads._sensitivity(origins, wide, tight, {"01001"}, 1000)
        for changes in ([[1, 3, 5, 6, 7]], [[-1, 3, 5, 6, 7]], [[0, 1, 2, 3, 4]], [[0, 1, 100]]):
            with self.assertRaisesRegex(ValueError, "invalid connector delta"):
                roads._pairs(dict(nearest=net._pack([[1, 2, 3, 4]]), tight=net._pack(changes)), 250)
