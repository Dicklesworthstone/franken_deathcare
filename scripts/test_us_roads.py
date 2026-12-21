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


def _nearest_digest(blocks):
    """Compare both ranks and both caps with a solve before inserting alternate entry vertices."""
    outcomes = {role: {level: [blocks[role][level][k] for k in ("nearest", "tight")]
                       for level in roads.lab.LEVELS} for role in roads.ROLES}
    # Extra split points can renumber weak components. The segment choices,
    # connector lengths, directions and classes themselves must be identical.
    for key in ("markers", *roads.lab.LEVELS):
        rows = net._unpack(blocks["connections"][key])
        outcomes[key] = site.digest(site.encoded([r[:4] if r else None for r in rows]))
    return site.digest(site.encoded(outcomes))


class RoadTests(unittest.TestCase):
    def test_projection_gate(self):
        # Reject a different vintage before assembling any base layers or opening a destination.
        with self.assertRaisesRegex(ValueError, "wrong road projection edition"):
            roads.build(HERE, (HERE/"map", "0"*64), (HERE, "0"*64), HERE, (HERE/"roads", "0"*64))
        with self.assertRaisesRegex(ValueError, "different research lane"):
            roads.build(HERE, (HERE/"map", "0"*64), (HERE, "0"*64), HERE, (HERE, roads.CAPTURE))
        with self.assertRaisesRegex(ValueError, "separate L-ODBL"):
            roads._read_projection(HERE, roads.CAPTURE, {})

    def test_selection_and_distance_boundary(self):
        rule = roads.Rule(miles=10)
        self.assertAlmostEqual(rule.metres, 16093.44)
        for bad in ({"miles": float("nan")}, {"miles": float("inf")}, {"miles": 0}, {"miles": -1},
                    {"miles": 500.01}, {"miles": True}, {"cap": 249}, {"cap": 1000.0}, {"level": "block"},
                    {"role": "ov_cluster"}, {"role": "home"}, {"year": 2026}, {"entry": "best"}):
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
        args = (catalog, roads.Origins(points, approaches, direct, {4: 2}, scope, [link, link]), choices, 0)
        totals, by_area, markers, delta, hist, picked = roads._account(roads.Rule(miles=1), *args, points[6][0])
        self.assertEqual([totals[k] for k in roads.CLASSES], [65, 2, 4, 8, 16, 32])
        self.assertEqual(totals["residents"], 127)
        self.assertEqual(totals["detour_same"], 2)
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

    def test_paired_direct_and_road_losses(self):
        # All five centers have the same nearest direct marker. One can still
        # reach a backup by road, one only directly, one in neither network.
        points = [[f"3600100000{i}1", 2**i] for i in range(5)]
        links = [[100, 9, 2, 3, 4]]*4+[None]
        catalog = [["a", "", "NY"], ["b", "", "NY"]]
        direct = [[0, 500, 1, d] for d in (700, 700, 2000, 2000, 2000)]
        choices = [[0, 800, 1, 900], [0, 800, 1, 3000], [0, 800, None, None],
                   [0, 1900, 1, 3000], [None]*4]
        origins = roads.Origins(points, links, direct, {4: 2}, {}, links[:2])
        rule = roads.Rule(miles=1)
        t, areas, *_ = roads._account(rule, catalog, origins, choices, 0, None)
        self.assertEqual(t, areas["36001"])
        self.assertEqual((t["lost"], t["lost_direct"], t["retained"]), (6, 28, 1))
        self.assertEqual((t["lost_both"], t["lost_road_only"], t["lost_direct_only"]), (4, 2, 24))
        self.assertEqual((t["exposed"], t["exposed_direct"], t["exposed_both"]), (6, 28, 4))
        self.assertEqual((t["lost_beyond"], t["lost_isolated"], t["lost_direction"]), (2, 0, 4))
        for exclusion in (None, 1):
            intact, *_ = roads._account(rule, catalog, origins, choices, exclusion, None)
            self.assertEqual({k: v for k, v in intact.items() if k.startswith("lost")},
                             dict(lost=0, lost_both=0, lost_road_only=0, lost_direct=0, lost_direct_only=0,
                                  lost_beyond=0, lost_isolated=0, lost_direction=0))
            self.assertEqual(intact["exposed"], 6)
        for invalid in ([1, 800, None, None], [0, 800, 1, 900]):
            with self.assertRaisesRegex(ValueError, "impossible road alternative"):
                roads._account(rule, catalog, origins, choices[:2]+[invalid]+choices[3:], None, None)

    def test_backup_distance_and_component_boundary(self):
        self.assertIsNone(roads._backup_gap(100, 2, 100))
        self.assertEqual(roads._backup_gap(101, 2, 100), "beyond")
        self.assertEqual(roads._backup_gap(None, 1, 100), "isolated")
        self.assertEqual(roads._backup_gap(None, 2, 100), "direction")
        for alternative, count in ((None, 0), (0, 0), (0, 1), (101, 1)):
            with self.assertRaisesRegex(ValueError, "component"):
                roads._backup_gap(alternative, count, 100)

    def test_backup_reasons_partition_losses_by_county(self):
        # The first two centers use the same ID. Only one has a measured backup.
        # A third center has a different primary on its own isolated network.
        points = [["360010000001", 1], ["360010000002", 2], ["360030000001", 4],
                  ["360030000002", 8], ["360030000003", 16]]
        main, island = [100, 9, 2, 3, 0], [100, 8, 2, 3, 1]
        markers = [main, main, island]
        catalog = [[name, "", "NY"] for name in ("a", "b", "c")]
        approaches = [main, main, island, main, main]
        direct = [[0, 200, 1, 500], [0, 200, 1, 600], [2, 300, 1, 400],
                  [0, 200, 1, 800], [0, 200, 1, 900]]
        choices = [[0, 250, 1, 1610], [0, 300, None, None], [2, 500, None, None],
                   [0, 700, 1, 1609], [0, 2000, None, None]]
        origins = roads.Origins(points, approaches, direct, {0: 2, 1: 1}, {}, markers)
        for removed, lost in ((None, (0, 0, 0)), (0, (1, 0, 2)), (2, (0, 4, 0))):
            totals, counties, *_ = roads._account(roads.Rule(miles=1), catalog, origins, choices, removed, None)
            self.assertEqual((totals["exposed_beyond"], totals["exposed_isolated"],
                              totals["exposed_direction"]), (1, 4, 2))
            self.assertEqual((totals["lost_beyond"], totals["lost_isolated"], totals["lost_direction"]), lost)
            self.assertEqual(totals["lost"], sum(lost))
            self.assertEqual(counties["36001"]["lost"], lost[0]+lost[2])
            self.assertEqual(counties["36003"]["lost"], lost[1])
            self.assertEqual(totals["retained"], 8 if removed == 0 else 0)
            self.assertEqual(totals["exposed"], 7)

    def test_detour_evidence(self):
        road = [2, 2600, 3, 3800]
        link = [100, 20, 0, 3, 7]
        remote = [251000, 30, 1, 1, 7]
        split = [100, 30, 1, 1, 9]
        self.assertEqual(roads._detour(road, 2, link, link, 250), "detour_same")
        self.assertEqual(roads._detour(road, 3, link, link, 250), "detour_backup")
        self.assertEqual(roads._detour(road, 0, link, None, 250), "detour_unattached")
        self.assertEqual(roads._detour(road, 0, link, remote, 250), "detour_unattached")
        self.assertEqual(roads._detour(road, 0, link, remote, 1000), "detour_other")
        self.assertEqual(roads._detour(road, 0, link, split, 250), "detour_separate")

    def test_inventory_transitions(self):
        points = [[f"0900100000{i}1", 2**i] for i in range(8)]
        bridge = {p[0]: "09110" if i < 4 else "09120" for i, p in enumerate(points)}
        bridge[points[-1][0]] = "09190"
        one, two, far, gap = [0, 100, None, None], [1, 80, 0, 90], [2, 101, None, None], [None]*4
        a = [one, one, gap, one, far, far, one, two]
        b = [gap, one, one, two, far, one, far, gap]
        direct = [[0, n] for n in (90, 80, 90, 50, 80, 101, 30, 40)]
        other = [[2, n] for n in (70, 80, 90, 70, 101, 80, 101, 40)]
        origins = roads.Origins(points, [], direct, {}, bridge, [])
        selection = {"09110", "09120"}
        result = roads._compare(origins, selection, a, b, other, 100, 0)
        self.assertEqual(result["totals"], dict(
            neither=16, left_only=65, right_only=36, both=10, direct_neither=0,
            direct_left_only=80, direct_right_only=32, direct_both=15, left_only_missing_right=1,
            right_only_missing_left=4, same_first=2, same_sole=2, lost_both=2, lost_left_only=73,
            lost_right_only=36))
        self.assertEqual(result["top_disagreements"], ["09120", "09110"])
        self.assertEqual(result["direct_to_road"]["both"], dict(neither=0, left_only=1, right_only=4, both=10))
        self.assertEqual(result["counties"]["09120"]["left_only"], 64)
        with self.assertRaisesRegex(ValueError, "outside direct"):
            roads._compare(origins, selection, a, b, [[2, 110]]*8, 100, 0)
        with self.assertRaises(ValueError):
            roads._compare(origins, selection, a, b[:-1], other, 100, 0)

    def test_validate_links_and_stricter_choices(self):
        nearby = [2000, 9, 0, 2, 5]
        far = [250001, 201, 0, 1, 5]
        links = [far, nearby, nearby, None, [5, 81, 0, 3, 6]]
        roads._validate_links(links, 7)
        evidence = roads._connector(nearby)
        self.assertEqual((evidence["metres"], evidence["way"], evidence["direction"]), (2, 9, "reverse"))
        for kind, bits in ((-1, 1), (len(roads.graph.LOCAL), 1), (0, 0), (0, 4), (0, True)):
            with self.assertRaisesRegex(ValueError, "invalid approach road"):
                roads._connector([20, 1, kind, bits, 0])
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
                    [True, 680, 2, 1000], [1, 680, 2.0, 1000],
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

    def test_street_indices_and_caps(self):
        street = [5000, 20, 0, 3, 0]
        service = [3000, 10, 6, 3, 1]
        baseline = [service, street, None, service]
        indices, alternate = roads._street_links(baseline, net._pack([[0, street], [3, None]]))
        self.assertEqual(indices, [0, 3])
        self.assertEqual(alternate, [street, street, None, None])
        self.assertIs(baseline[0], service)
        for bad in ([], [[3, street], [0, street]], [[0, street], [0, None]], [[0, service], [3, None]],
                    [[0, [2999, 7, 0, 3, 8]], [3, None]], [[0, street], [3, None], [3, None]]):
            with self.assertRaises(ValueError):
                roads._street_links(baseline, net._pack(bad))
        a, b, empty = [1, 30, 2, 50], [2, 31, None, None], [None]*4
        block = dict(nearest=net._pack([a, b, empty, a]), tight=net._pack([[1, *empty]]),
                     streets=dict(nearest=net._pack([b, empty]), tight=net._pack([[0, *empty]])))
        self.assertEqual(roads._variants(block, 1000, indices), ([a, b, empty, a], [b, b, empty, empty]))
        self.assertEqual(roads._variants(block, 250, indices), ([a, empty, empty, a], [empty]*4))
        with self.assertRaises(ValueError):
            roads._variants(block, 250, [0])

    def test_eight_screen_sensitivity(self):
        from itertools import product
        # At fixed inventory and entry there are three possible states. A
        # shorter connector allowance cannot create an extra trip in range.
        cases = list(product(range(3), repeat=4))
        near, far, gap = [0, 100, None, None], [1, 101, None, None], [None]*4
        choices = []
        for left, right in ((0, 1), (2, 3)):
            primary = near if left == 0 else [2, 100, None, None]
            for need in (1, 2):
                for column in (left, right):
                    choices.append([primary if row[column] >= need else far for row in cases])
        points = [[f"36001{i:07d}", 1] for i in range(len(cases))]
        origins = roads.Origins(points, [], [near]*len(cases), {}, {}, [])
        roles = ("cemetery", "usgs_cemetery")

        def cross(rows, other):
            return roads._eight_tests(origins, {"36001": {"residents": len(cases)}}, rows, other, roles, 100)

        report = cross(choices, origins.direct)
        self.assertEqual(report["residents_by_tests_passed"], [1, 4, 10, 16, 19, 16, 10, 4, 1])
        self.assertEqual(report["totals"], dict(none_gap=0, none_distance=1, all=1, some=79,
                                                by_inventory=72, by_entry=72, by_cap=65,
                                                backed_all=0, backed_some=0, backed_none=1, same_sole=0))
        self.assertEqual(report["totals"], report["counties"]["36001"])
        self.assertEqual([s["within"] for s in report["scenarios"]], [54, 54, 27, 27]*2)
        self.assertEqual(report["scenarios"][6], dict(role=roles[1], entry="nearest", cap=250, within=27))
        choices[6][0] = gap
        self.assertEqual(cross(choices, origins.direct)["totals"]["none_gap"], 0)
        choices[4][0] = gap
        self.assertEqual(cross(choices, origins.direct)["totals"]["none_gap"], 1)
        self.assertEqual(cross(choices, [far, *origins.direct[1:]])["totals"]["none_gap"], 0)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            cross(choices[:-1], origins.direct)
        with self.assertRaisesRegex(ValueError, "inconsistent"):
            cross(choices, [far]*len(cases))
        choices[6][0] = near
        with self.assertRaisesRegex(ValueError, "inconsistent"):
            cross(choices, origins.direct)

    def test_eight_screen_backups(self):
        from itertools import product
        # Every setting has a primary trip. Independently vary whether a
        # second ID fits at neither, one or both approach limits.
        cases = list(product(range(3), repeat=4))
        one, two, long_trip = [0, 80, None, None], [0, 80, 1, 100], [0, 80, 1, 101]
        rows = [[two if case[i] >= threshold else one if threshold == 2 else long_trip for case in cases]
                for x in (0, 2) for threshold in (1, 2) for i in (x, x+1)]
        points = [[f"01001{i:07d}", 1] for i in range(len(cases))]
        origins = roads.Origins(points, [], [one]*len(cases), {}, {}, [])

        def compare():
            return roads._eight_tests(origins, {"01001": {"residents": len(cases)}}, rows, origins.direct,
                                      ("ov_funeral", "ov_extended"), 100)

        report = compare()
        totals = report["totals"]
        self.assertEqual(totals["all"], 81)
        self.assertEqual([totals[k] for k in roads.BACKUPS], [1, 79, 1])
        self.assertEqual(totals["same_sole"], 1)
        self.assertEqual(report["counties"]["01001"], totals)
        # A different sole marker under the second screen defeats a claim
        # that the same loss would remove coverage under every assumption.
        for other in rows[4:]:
            other[0] = [7, 79, None, None]
        changed = compare()["totals"]
        self.assertEqual(changed["backed_none"], 1)
        self.assertEqual(changed["same_sole"], 0)
        rows[2][0] = two
        with self.assertRaisesRegex(ValueError, "created a backup"):
            compare()

    def test_cemetery_evidence_is_direction_independent(self):
        # Two records recurring throughout a comparison can still have no link.
        # Names, a third-party link and links from a different OSM role must not count.
        catalog = [["osm:w:10"], ["nsd:1"], ["nsd:2"], ["nsd:3"], ["nsd:4"], ["location:1"]]
        records = {"0": dict(kind="osm", roles=["cemetery"], links=[
            [1, ["name_city"]], [3, ["inside"]], [4, ["inside", "gnis"]], [2, ["gnis"]], [5, ["inside"]]]),
            "6": dict(kind="osm", roles=["funeral_home"], links=[[1, ["inside"]]]),
            "1": dict(kind="nsd", links=[[2, ["gnis"]]])}
        edges = roads._cemetery_edges({"NY": net._pack(records)}, catalog)
        self.assertEqual(edges, [[0, 2, 1], [0, 3, 2], [0, 4, 3]])
        with self.assertRaisesRegex(ValueError, "cemetery link evidence changed"):
            roads._verify_cemetery_edges(edges)
        links = {(a, b): flag for a, b, flag in edges}
        points = [[f"36001{i:07d}", 1 << i] for i in range(8)]
        # Bridge one origin to another reporting area and leave the last outside the selection.
        changed = {points[4][0]: "36003", points[7][0]: "36005"}
        counties = {"36001": dict(residents=111), "36003": dict(residents=16)}
        near, far, two = [0, 100, None, None], [0, 101, None, None], [0, 100, 6, 100]
        origins = roads.Origins(points, [], [near]*8, {}, changed, [])
        left = [[near]*5+[two, far, near] for _ in range(4)]
        right = [[[i, 100, None, None] for i in (1, 2, 3, 4, 1, 2, 3, 4)] for _ in range(4)]
        for i in (1, 3):
            right[i][4] = [2, 100, None, None]
        roles = ("cemetery", "usgs_cemetery")
        for i, name in enumerate((*roads.SOLE_EVIDENCE, None, None, None)):
            for sequence, order in ((left+right, roles), (right+left, roles[::-1])):
                grid = roads._eight_tests(origins, counties, sequence, origins.direct, order, 100,
                                          links=links, origin=points[i][0])
                self.assertEqual(grid["totals"]["backed_none"], 31)
                self.assertEqual(grid["totals"]["same_sole"], 0)
                evidence = grid["sole_evidence"]
                self.assertEqual(evidence["totals"], dict(no_link=1, gnis_only=2, inside_only=4,
                                                          both_links=8, pair_changes=16))
                self.assertEqual(evidence["counties"]["36003"]["pair_changes"], 16)
                self.assertEqual(evidence["origin"], name)
        with self.assertRaisesRegex(ValueError, "wrong cemetery"):
            roads._eight_tests(origins, counties, left+right, origins.direct, ("cemetery", "ov_cemetery"),
                               100, links=links)
        with self.assertRaisesRegex(ValueError, "unbalanced sole"):
            roads._eight_tests(origins, counties, left+left, origins.direct, roles, 100, links=links)

    def test_street_gains_losses_and_switches(self):
        points = [[f"3600100000{i}1", 2**i] for i in range(8)]
        bridge = {points[-1][0]: "36003"}
        one, two, far, gap = [0, 100, None, None], [1, 80, 0, 90], [2, 1800, None, None], [None]*4
        a = [one, one, gap, one, far, far, one, two]
        b = [gap, one, one, two, far, one, far, gap]
        link = [0, 50, 0, 3, 1]
        old = [link, link, [10, 70, 6, 3, 0], link, link, link, link, link]
        new = [None]+[link]*7
        origins = roads.Origins(points, old, [[0, 50]]*8, {1: 2}, bridge, [])
        result = roads._entry_comparison(origins, {"36001": {"residents": 127}}, (old, new), (a, b),
                                         roads.Rule(miles=1), 0)
        self.assertEqual(result["totals"], dict(
            neither=16, nearest_only=65, street_only=36, both=10, changed_within=8,
            from_gap=4, to_gap=1, lost_both=2, lost_nearest_only=73, lost_street_only=36))
        self.assertEqual(result["totals"], result["counties"]["36001"])
        self.assertEqual(result["transitions"]["isolated"]["within"], 4)
        self.assertEqual(result["transitions"]["within"]["detour"], 64)
        self.assertEqual(result["transitions"]["within"]["no_origin"], 1)
        with self.assertRaisesRegex(ValueError, "unbalanced street"):
            roads._entry_comparison(origins, {"36001": {"residents": 200}}, (old, new), (a, b), roads.Rule(), None)

    def test_paired_approaches(self):
        points = [[f"0100100000{i}1", 1 << i] for i in range(6)]
        wide = [[1, 250] for _ in points]
        tight = [[None, None], [None, None], [2, 300], [3, 1100], [1, 250], [1, 250]]
        approaches = [[250001], [250000], [5], [10], [10], [10]]
        bridge = {points[-1][0]: "01003"}
        origins = roads.Origins(points, approaches, [], {}, bridge, [])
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


def browser(folder, reports):
    from playwright.sync_api import sync_playwright
    profile = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True) / ("fdc-road-"+uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], []
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1460, "height": 1180})
        try:
            page = ctx.pages[0]
            page.set_default_timeout(60000)
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.on("request", lambda r: requests.append(r.url.split(":")[0]))
            page.goto((folder / "index.html").as_uri())
            page.locator("#coverage:enabled").wait_for()
            page.click("#roads")

            def change(control, value):
                page.select_option("#road"+control, str(value))
                page.locator("#roadBody").wait_for()

            def readable(selector):
                # Selected controls can inherit white text over a light hover background.
                return page.locator(selector).evaluate(r"""button=>{
                    const s=getComputedStyle(button);
                    function luminance(rgb){
                        const channels=rgb.match(/\d+/g).map(n=>n/255);
                        if(channels.length!==3)throw Error("expected an opaque button");
                        const [r,g,b]=channels.map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);
                        return .2126*r+.7152*g+.0722*b;
                    }
                    const fg=luminance(s.color),bg=luminance(s.backgroundColor);
                    return (Math.max(fg,bg)+.05)/(Math.min(fg,bg)+.05)>=4.5;
                }""")

            def wrong_resolution(control, role):
                # Exercise a real, decodable tract table paired with block group distances.
                # Restore the original bytes as soon as the change event starts the read.
                page.evaluate("""([control,role])=>{
                    const field=document.getElementById(control),layer=data.roads[role];
                    const original=layer.BG.nearest;
                    try{
                        layer.BG.nearest=layer.TR.nearest;
                        field.value=role;
                        field.dispatchEvent(new Event("change",{bubbles:true}));
                    }finally{layer.BG.nearest=original}
                }""", [control, role])

            def compare(name):
                page.locator("#roadBody").wait_for()
                report = reports[name]
                t, s = report["totals"], report["approach_comparison"]["totals"]
                yield name+" map partition", page.locator("#roadLegend b").all_text_contents(), [
                    f"{t[k]:,}" for k in roads.CLASSES]
                yield name+" detour evidence", page.locator("#roadDiagnosis b").all_text_contents(), [
                    f"{t[k]:,}" for k in roads.DETOURS]
                yield name+" summary", page.locator("#roadTotals b").all_text_contents(), [
                    f"{t[k]:,}" for k in ("within", "direct", "detour", "uncertain_inside", "exposed")]
                status = page.inner_text("#roadStatus")
                yield name+" cross state", f"{t['cross_state']:,} cross state" in status, True
                yield name+" changed", f"{t['changed']:,} residents change" in status, True
                overlap = page.locator("#roadOverlap").text_content()
                yield name+" direct backup only", f"{t['exposed']-t['exposed_both']:,} of them" in overlap, True
                yield name+" same lone choice", f"{t['exposed_both']:,} have the same" in overlap, True
                yield name+" direct alone", f"{t['exposed_direct']-t['exposed_both']:,} have a single" in overlap, True
                yield name+" sole map enabled", page.locator("#roadSoleMap").is_enabled(), bool(t["exposed"])
                if t["exposed"]:
                    raw = page.locator("#roadBackupGaps").text_content()
                    for k, phrase in (("beyond", "have a backup beyond"), ("isolated", "have no other marker"),
                                      ("direction", "lack a second path")):
                        yield name+" exposed "+k, f" {t['exposed_'+k]:,} {phrase}" in raw, True
                for key, phrase in (("within_1000", " residents"), ("within_250", " remain"),
                                    ("changed_within", " who switch"), ("lost_origin", " lose coverage"),
                                    ("lost_destination", " lose it")):
                    yield name+" "+key, f"{s[key]:,}"+phrase in page.locator("#roadCompare").text_content(), True
                entry = report["entry_comparison"]["totals"]
                content = page.locator("#roadEntrySummary").text_content()
                for key, phrase in (("both", " residents"), ("street_only", " gain coverage"),
                                    ("nearest_only", " lose coverage"), ("changed_within", " who change"),
                                    ("from_gap", " of them originally"), ("to_gap", " left without")):
                    yield name+" entry "+key, f"{entry[key]:,}"+phrase in content, True
                yield name+" first county", page.locator("#roadRanks tbody tr").first.locator("td").nth(1).inner_text(), (
                    f"{report['counties'][report['top_counties'][0]]['detour']:,}")
                death = report["exposure"]["detour"]
                yield name+" death bounds", (f"{death['lower']:,} to {death['upper']:,} possible."
                                             in page.inner_text("#roadDeaths")), True

            for role in roads.ROLES:
                if page.input_value("#roadRole") != role:
                    change("Role", role)
                yield from compare(role)
            yield "rank column headers", page.locator("#roadRanks th[scope=col]").count(), 3
            wrong_resolution("roadRole", "ov_funeral")
            page.locator("#roadStatus", has_text="Could not read Funeral · Places screened").wait_for()
            yield "inconsistent centers hide results", page.locator("#roadBody").is_visible(), False
            page.dispatch_event("#roadRole", "change")
            page.locator("#roadBody").wait_for()
            yield "intact primary can retry", page.locator("#roadTotals b").first.inner_text(), (
                f"{reports['ov_funeral']['totals']['within']:,}")
            change("Role", roads.ROLES[-1])
            # Native dialogs queue close events. A previous close must not
            # discard the tables of a view reopened before that event runs.
            page.evaluate("""() => {
                const dialog=document.getElementById("roadLab");
                dialog.addEventListener("close",()=>dialog.dataset.sawClose="yes",{once:true});
                document.getElementById("roadExit").click();
                document.getElementById("roads").click();
            }""")
            page.locator('#roadLab[open][data-saw-close="yes"]').wait_for()
            page.locator("#roadBody").wait_for()
            yield "reopened inventory", page.input_value("#roadRole"), roads.ROLES[-1]
            yield from compare(roads.ROLES[-1])
            change("Role", "ov_funeral")
            page.click("#roadSole summary")
            page.click("#roadSoleMap")
            yield "sole map button contrast", readable("#roadSoleMap"), True
            base = reports["ov_funeral"]["totals"]
            yield "single choice funeral map", page.locator("#roadLegend b").all_text_contents(), [
                f"{base['residents']-base['exposed']:,}", "21,693,311", "47,551", "0"]
            yield "no directional funeral losses", page.locator("#roadLegend button").nth(3).is_disabled(), True
            page.locator("#roadLegend button").nth(2).click()
            yield "isolated funeral center", page.input_value("#roadCode"), reports["Dukes"]["origin"]["code"]
            yield "isolated funeral explanation", "No other marker attaches" in page.inner_text("#roadDetail"), True
            yield "primary still reachable", page.locator("#roadDetail .rd-choice").nth(2).locator(
                "button").get_attribute("title"), reports["Dukes"]["origin"]["road"]["id"]
            yield "missing backup not primary", page.locator("#roadDetail .rd-choice").nth(3).locator(
                "span").inner_text(), "No second reachable marker"
            page.locator("#roadLegend button").nth(1).click()
            yield "measured funeral backup", page.input_value("#roadCode"), reports["Bexar"]["origin"]["code"]
            yield "longer trip explanation", "second trip exceeds" in page.inner_text("#roadDetail"), True
            page.click("#roadCenters")
            page.click("#roadSole summary")
            page.click("#roadStreetTest summary")
            page.locator("#roadEntrySummary button", has_text="Map entry rules").click()
            entry = reports["ov_funeral"]["entry_comparison"]["totals"]
            yield "entry map", page.locator("#roadLegend b").all_text_contents(), [
                f"{entry[k]:,}" for k in ("neither", "nearest_only", "street_only", "both")]
            for caption, inside in (("gain", False), ("loss", True)):
                page.locator("#roadEntrySummary button", has_text="Inspect a "+caption).click()
                yield "entry "+caption, "Within limit" in page.inner_text("#roadDetail"), inside
            page.click("#roadCenters")
            change("Area", "DC")
            yield from compare("district")
            code = reports["district"]["origin"]["code"]
            page.fill("#roadCode", code)
            page.press("#roadCode", "Enter")
            info = page.inner_text("#roadDetail")
            yield "District direction", "Direction" in info and "11.364 m to service" in info, True
            change("Entry", "no-service")
            yield from compare("district street")
            yield "same center after entry change", page.input_value("#roadCode"), code
            info = page.inner_text("#roadDetail")
            yield "District gain", "26.1 m to primary" in info and "Within limit" in info, True
            yield "District new listing", page.locator("#roadDetail .rd-choice").nth(2).locator("button").get_attribute(
                "title"), reports["district street"]["origin"]["road"]["id"]
            change("Cap", 250)
            yield from compare("district tight")
            page.click("#roadStreetTest summary")
            change("Cap", 1000)
            change("Entry", "nearest")
            change("Area", "US")
            page.click("#roadPair summary")
            page.select_option("#roadOther", "ov_extended")
            page.locator("#roadPairOutput button", has_text="Map backups").click()
            funeral = reports["loss"]["comparison"]["eight_tests"]["totals"]
            yield "same sole across funeral screens", f"{funeral['same_sole']:,} rely on the same" in (
                page.inner_text("#roadPairOutput")), True
            for county, expected in (("Bexar", 0), ("Clark", 4)):
                visit = reports[county]["origin"]
                page.fill("#roadCode", visit["code"])
                page.press("#roadCode", "Enter")
                yield county+" all in range", page.locator("#roadTests .rd-yes").count(), 8
                yield county+" with backups", page.locator("#roadTests .rd-backup").count(), expected
                yield county+" sole marker", page.locator("#roadTests .rd-single").count(), 8-expected
                yield county+" primary marker", page.locator("#roadTests tbody tr").first.locator(
                    "td").nth(1).locator("button").first.get_attribute("title"), (
                    visit["road"]["name"]+" · "+visit["road"]["state"])
            page.click("#roadPair summary")
            page.locator("#roadLegend b").nth(5).wait_for()
            change("Role", "cemetery")
            change("Miles", 1)
            page.click("#roadSole summary")
            page.click("#roadSoleMap")
            cemetery = reports["paired"]["totals"]
            yield "sole cemetery map", page.locator("#roadLegend b").all_text_contents(), [
                f"{cemetery['residents']-cemetery['exposed']:,}", "41,089,424", "121,244", "4,163"]
            page.locator("#roadLegend button").nth(3).click()
            yield "one-way cemetery center", page.input_value("#roadCode"), "450450027012"
            yield "one-way cemetery detail", "mapped directions leave no path" in page.inner_text("#roadDetail"), True
            dallas = reports["Dallas"]
            page.fill("#roadCode", dallas["origin"]["code"])
            page.press("#roadCode", "Enter")
            page.locator("#roadDetail button", has_text="Remove nearest by road").click()
            yield "Dallas loss split", "6,606 have a backup beyond" in page.inner_text("#roadLoss") and (
                "1,271 lack a second path" in page.inner_text("#roadLoss")), True
            page.click("#roadLossMap")
            yield "reasons pressed", page.get_attribute("#roadLossMap", "aria-pressed"), "true"
            page.hover("#roadLossMap")
            yield "selected reasons hover contrast", readable("#roadLossMap"), True
            page.hover("#roadCurve button[aria-pressed=true]")
            yield "selected distance hover contrast", readable("#roadCurve button[aria-pressed=true]"), True
            yield "selected reasons contrast", readable("#roadLossMap"), True
            yield "reasons after loss", page.locator("#roadLegend b").all_text_contents(), [
                "0", "6,606", "0", "1,271", f"{dallas['totals']['affected']-7877:,}"]
            yield "after loss selected center", page.input_value("#roadCode"), dallas["origin"]["code"]
            yield "no reachable marker after loss", page.locator("#roadDetail .rd-choice", has_text="Road after loss"
                ).locator("span").inner_text(), "No reachable marker remains"
            page.locator("#roadLegend button").nth(1).click()
            yield "Dallas long backup", "After loss · The second trip exceeds" in page.inner_text("#roadDetail"), True
            yield "Dallas measured after loss", page.locator("#roadDetail .rd-choice",
                has_text="Road after loss").locator("button").count(), 1
            page.locator("#roadLegend button").nth(3).click()
            yield "Dallas direction after loss", page.input_value("#roadCode"), dallas["origin"]["code"]
            page.set_viewport_size({"width": 320, "height": 824})
            yield "loss reason mobile layout", page.locator("#roadLab").evaluate("d=>d.scrollWidth<=d.clientWidth"), True
            page.set_viewport_size({"width": 1460, "height": 1180})
            page.click("#roadLossMap")
            yield "reasons released", page.get_attribute("#roadLossMap", "aria-pressed"), "false"
            yield "unselected reasons contrast", readable("#roadLossMap"), True
            yield "return to affected centers", page.locator("#roadLegend b").count(), 3
            page.click("#roadSoleMap")
            yield "sole map restores marker", page.locator("#roadLoss").is_visible(), False
            page.click("#roadSole summary")
            page.click("#roadCenters")
            page.click("#roadPair summary")
            wrong_resolution("roadOther", "usgs_cemetery")
            page.locator("#roadPairOutput", has_text="Could not read Cemetery · USGS").wait_for()
            yield "inconsistent comparison withheld", page.locator("#roadPairOutput table").count(), 0
            yield "primary survives bad comparison", page.locator("#roadTotals b").first.inner_text(), (
                f"{cemetery['within']:,}")
            page.select_option("#roadOther", "usgs_cemetery")
            results = page.locator("#roadPairOutput tbody tr")
            results.first.wait_for()
            yield "comparison column headers", page.locator("#roadPairOutput th[scope=col]").count(), 3
            paired = reports["paired"]["comparison"]
            amounts = paired["totals"]
            for i, category in enumerate(roads.PAIR):
                yield "paired "+category, results.nth(i).locator("td").all_text_contents()[1:], [
                    f"{amounts[k]:,}" for k in ("direct_"+category, category)]
            unknown = amounts["left_only_missing_right"]+amounts["right_only_missing_left"]
            yield "paired unresolved", f"{unknown:,} of those" in page.inner_text("#roadPairOutput"), True
            page.locator("#roadPairOutput button", has_text="Map inventories").click()
            yield "paired map", page.locator("#roadLegend b").all_text_contents(), [
                f"{amounts[k]:,}" for k in roads.PAIR]
            for caption in ("OSM", "USGS"):
                page.locator("#roadPairOutput button", has_text=caption).click()
                yield "inspect "+caption+" only", "Cemetery · USGS · intact" in page.inner_text("#roadDetail"), True
                yield "inspect "+caption+" outcome", ("Within limit" in page.inner_text("#roadDetail")), caption=="OSM"
            grid = paired["eight_tests"]
            page.locator("#roadPairOutput button", has_text="Map all eight tests").click()
            yield "eight combinations", page.locator("#roadLegend b").all_text_contents(), [
                f"{grid['totals'][k]:,}" for k in roads.CONSENSUS]
            for name, text in (("by_inventory", " residents, entry"), ("by_entry", " and the approach"),
                               ("by_cap", ". These groups")):
                yield name+" sensitivity", f"{grid['totals'][name]:,}"+text in page.inner_text("#roadPairOutput"), True
            page.fill("#roadCode", paired["origin"]["code"])
            page.press("#roadCode", "Enter")
            cells = page.locator("#roadTests tbody tr")
            yield "eight test rows", cells.count(), 4
            yield "scenario column headers", page.locator("#roadTests th[scope=col]").count(), 3
            for n, ix in enumerate((0, 2, 1, 3)):
                for column in range(2):
                    case = grid["origin"][ix+4*column]
                    cell = cells.nth(n).locator("td").nth(1+column)
                    expected = "Unresolved" if case["road"] is None else "In" if case["within"] else "Out"
                    yield f"entry cell {n} {column}", cell.inner_text().split(" · ")[0], expected
                    yield f"backup cell {n} {column}", cell.locator(".rd-backup").count(), int(case["backed"])
            page.locator("#roadLegend button").nth(2).click()
            hits = page.locator("#roadTests .rd-yes").count()
            yield "partial coverage", 0 < hits < 8, True
            page.locator("#roadLegend button").nth(3).click()
            yield "in range under every combination", page.locator("#roadTests .rd-yes").count(), 8
            page.locator("#roadPairOutput button", has_text="Map backups").click()
            counts = grid["totals"]
            yield "backup map", page.locator("#roadLegend b").all_text_contents(), [
                f"{reports['paired']['totals']['residents']-counts['all']:,}",
                *(f"{counts[k]:,}" for k in roads.BACKUPS)]
            yield "common sole marker", f"{counts['same_sole']:,} rely on the same" in page.inner_text(
                "#roadPairOutput"), True
            for i, name in enumerate(roads.BACKUPS, start=1):
                page.locator("#roadLegend button").nth(i).click()
                backed = page.locator("#roadTests .rd-backup").count()
                yield "coverage "+name, page.locator("#roadTests .rd-single").count()+backed, 8
                yield "backups "+name, ("backed_none" if not backed else "backed_all" if backed == 8
                                       else "backed_some"), name
            page.set_viewport_size({"width": 320, "height": 824})
            yield "paired mobile layout", page.locator("#roadLab").evaluate("d=>d.scrollWidth<=d.clientWidth"), True
            page.locator("#roadPairOutput button", has_text="Map cemetery links").click()
            evidence = grid["sole_evidence"]["totals"]
            yield "sole cemetery evidence", page.locator("#roadLegend b").all_text_contents(), [
                f"{reports['paired']['totals']['residents']-counts['backed_none']:,}",
                *(f"{evidence[k]:,}" for k in roads.SOLE_EVIDENCE)]
            linked = evidence["gnis_only"]+evidence["inside_only"]+evidence["both_links"]
            yield "linked records", f"{linked:,} have a stable pair" in page.inner_text("#roadPairOutput"), True
            for i, (code, note) in enumerate((("480291720062", "No link"), ("391650319073", "GNIS only"),
                                              ("511076110262", "Inside only"), ("250158204001", "Both links"),
                                              ("181410112032", "Pair changes")), start=1):
                page.locator("#roadLegend button").nth(i).click()
                yield "cemetery "+note, page.input_value("#roadCode"), code
                yield "link detail "+code, page.inner_text("#roadLinkDetail").startswith(note+" ·"), True
                yield "sole markers "+code, page.locator("#roadTests .rd-single").count(), 8
                yield "link layout "+code, page.locator("#roadLab").evaluate("d=>d.scrollWidth<=d.clientWidth"), True
            page.set_viewport_size({"width": 1460, "height": 1180})
            change("Entry", "no-service")
            results.first.wait_for()
            page.locator("#roadPairOutput button", has_text="Map inventories").click()
            amounts = reports["paired street"]["comparison"]["totals"]
            yield "paired map without service entrances", page.locator("#roadLegend b").all_text_contents(), [
                f"{amounts[k]:,}" for k in roads.PAIR]
            page.click("#roadPair summary")
            page.locator("#roadLegend b").nth(5).wait_for()
            yield "paired map closes", page.locator("#roadLegend b").count(), len(roads.CLASSES)
            page.click("#roadPair summary")
            change("Entry", "nearest")
            change("Role", roads.ROLES[0])
            yield "clear ineligible comparison", page.input_value("#roadOther"), ""
            yield "clear stale inventory", results.count(), 0
            yield "clear cemetery evidence", page.locator("#roadLinkDetail").count(), 0
            page.click("#roadPair summary")
            change("Miles", 10)
            page.click("#roadExample")
            origin = reports["example"]["origin"]
            yield "road example", page.input_value("#roadCode"), origin["code"]
            yield "road geometry", "Simplified shape" in page.inner_text("#roadHint"), True
            yield "road vs direct", "dashed line" in page.inner_text("#roadLegend"), True
            yield "accessible trip", origin["code"] in page.locator("#roadMap").get_attribute("aria-label"), True
            yield "direct backup ID", page.locator("#roadDetail .rd-choice").nth(1).locator("button").get_attribute("title"), (
                origin["direct_backup"]["id"])
            yield "approach evidence", str(origin["approach"]["way"]) in page.inner_text("#roadDetail"), True
            page.click("#roadExample")
            yield "next example", page.input_value("#roadCode") != origin["code"], True
            page.click("#roadCenters")
            page.fill("#roadCode", origin["code"])
            page.press("#roadCode", "Enter")
            yield "search by GEOID", "OSM way "+str(origin["approach"]["way"]) in page.inner_text("#roadDetail"), True
            change("Cap", 250)
            yield "same origin after tighter approach", page.input_value("#roadCode"), origin["code"]
            change("Role", "cemetery")
            yield "same origin for cemetery", page.input_value("#roadCode"), origin["code"]
            change("Role", "ov_funeral")
            change("Cap", 1000)
            page.locator("#roadDetail button", has_text="Remove nearest by road").click()
            yield "same origin after removal", page.input_value("#roadCode"), origin["code"]
            for caption, key in (("Direct after loss", "direct_after"), ("Road after loss", "after")):
                replacement = reports["switch"]["origin"][key]
                group = page.locator("#roadDetail .rd-choice", has_text=caption)
                yield caption, group.locator("button").get_attribute("title") if group.locator("button").count() else None, (
                    replacement["id"] if replacement else None)
            page.locator("#roadLoss button", has_text="Restore").click()
            yield "same origin after restore", page.input_value("#roadCode"), origin["code"]
            page.fill("#roadCode", "invalid")
            page.click("#roadLocate")
            yield "missing origin", page.inner_text("#roadHint"), "Center outside this view"
            for index, status in ((4, "Isolated"), (5, "Direction")):
                page.locator("#roadLegend button").nth(index).click()
                yield status+" filter", status in page.inner_text("#roadDetail"), True
                page.click("#roadCenters")
            page.click("#roadSites")
            page.locator("#roadRanks button").first.click()
            result = reports["loss"]
            t = result["totals"]
            yield "leading loss", f"{t['lost']:,} lose coverage" in page.inner_text("#roadLoss"), True
            for k, phrase in (("lost_both", " lose it under both"), ("lost_road_only", " lose coverage only by road"),
                              ("lost_direct_only", " lose only direct")):
                yield "loss "+k, f"{t[k]:,}"+phrase in page.inner_text("#roadLoss"), True
            yield "after loss", page.locator("#roadTotals b").last.inner_text(), f"{result['after_within']:,}"
            yield "affected partition", page.locator("#roadLegend b").all_text_contents(), [
                f"{n:,}" for n in (t["retained"], t["lost"], t["affected"]-t["retained"]-t["lost"])]
            page.locator("#roadLoss button", has_text="Restore").click()
            yield "restore", page.locator("#roadLoss").is_visible(), False
            page.click("#roadCounties")
            page.locator("#roadRanks button").first.click()
            page.locator("#roadBody").wait_for()
            yield "county selection", page.input_value("#roadArea"), reports[roads.ROLES[0]]["top_counties"][0]
            change("Area", "US")
            change("Cap", 250)
            yield from compare("tight")
            change("Level", "TR")
            change("Area", "CT")
            change("Year", 2021)
            page.locator("#roadCurve button").first.click()
            yield from compare("ct")
            yield "year selected", "2021" in page.inner_text("#roadDeathTitle"), True
            # Change inventory before the first decompression resolves. A stale load must not win.
            page.evaluate("""() => {
                const s=document.getElementById("roadRole");
                for (const v of ["cemetery","ov_cremation","usgs_cemetery"]){
                    s.value=v; s.dispatchEvent(new Event("change",{bubbles:true}));
                }
            }""")
            yield from compare("ct_usgs")
            for width in (320, 390, 800, 1440):
                page.set_viewport_size({"width": width, "height": 824})
                yield str(width)+" road layout", page.evaluate("""() => {
                    const d=document.getElementById("roadLab");
                    return d.scrollWidth<=d.clientWidth && document.documentElement.scrollWidth<=innerWidth;
                }"""), True
            for key, value in (("Area", "US"), ("Level", "BG"), ("Cap", 1000), ("Miles", 10), ("Role", "ov_explicit")):
                change(key, value)
            page.click("#roadSites")
            page.locator("#roadRanks button").first.click()
            page.locator("#roadLoss button", has_text="Open profile").click()
            page.locator("#record button", has_text="Test loss by road").click()
            page.locator("#roadBody").wait_for()
            yield "name screen retained from profile", page.input_value("#roadRole"), "ov_explicit"
            explicit = reports["ov_explicit"]["top_losses"][0]
            yield "same name screen loss", f"{explicit['lost']:,} lose coverage" in page.inner_text("#roadLoss"), True
            page.click("#roadExit")
            page.click("#clear")
            page.fill("#query", result["remove"])
            page.locator("#list button").first.click()
            page.locator("#record button", has_text="Test loss by road").click()
            page.locator("#roadBody").wait_for()
            yield "site role", page.input_value("#roadRole"), "ov_funeral"
            yield "site scope", page.input_value("#roadArea"), "US"
            yield "selected site", reports[roads.ROLES[0]]["top_losses"][0]["name"] in page.inner_text("#roadLoss"), True
            page.locator("#roadLoss button", has_text="Open profile").click()
            yield "return to profile", page.locator("#roadLab").is_visible(), False
            yield "roads offline", sorted(set(requests)), ["file"]
            yield "roads browser errors", errors, []
        finally:
            ctx.close()


def replay(folder, chrome, pin=None):
    class NationalRoads(unittest.TestCase):
        def test_road_access(self):
            key = pin if pin is not None else site.digest((folder / "index.json").read_bytes())
            wrong = bytearray.fromhex(key)
            wrong[0] ^= 1
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                roads._read(folder, wrong.hex())
            data = roads._read(folder, key)
            header = data["meta"]["provenance"]["roads"]
            self.assertEqual(header["method"], roads.METHOD)
            self.assertEqual(header["index_sha256"], roads.CAPTURE)
            self.assertEqual(header["graph_source"]["sha256"], roads.graph.osm.PBF_SHA256)
            self.assertEqual(header["graph_sha256"], roads.graph.CAPTURE)
            self.assertEqual(header["stats"]["projected_metres"], 9273814366)
            self.assertEqual(header["stats"]["vertices"], 36941939)
            self.assertEqual(header["stats"]["directed_arcs"], 88130318)
            self.assertEqual(header["stats"]["components_with_locations"], 11740)
            links = data["roads"]["connections"]
            self.assertEqual(_nearest_digest(data["roads"]),
                             "7d894d05c78fd280324a9ee0ffc9b1d9b3f2ebca6141b9e42364a9f2a562e570")
            self.assertEqual(header["stats"]["service_origins"], {"BG": 38829, "TR": 14389})
            self.assertEqual(header["files"]["connections"],
                             "8ed8705a6fd15b5e4ae5bfd2f2f599d3128ee6e700d50abb38c93d3af65ab248")
            self.assertEqual(max(net._unpack(links["sizes"])), 35219445)
            inventory = net._unpack(links["markers"])
            self.assertEqual(len(inventory), 440011)
            self.assertEqual([sum(r is not None and r[0] <= cap for r in inventory)
                              for cap in (1000000, 250000)], [412029, 384660])
            for level, expected in (("BG", [(1671, 1839680), (21832, 27538920)]),
                                    ("TR", [(843, 2374095), (8882, 31008078)])):
                centers = net._unpack(data["access"][level]["points"])
                attachments = net._unpack(links[level])
                for cap, counts in zip((1000000, 250000), expected, strict=True):
                    missing = [p[1] for p, link in zip(centers, attachments, strict=True)
                               if link is None or link[0] > cap]
                    self.assertEqual((len(missing), sum(missing)), counts)
            self.assertEqual(header["policy"], roads.graph.POLICY)
            self.assertIn("routing", data["meta"]["provenance"]["uses"]["roads"])
            self.assertEqual(data["meta"]["provenance"]["road_links"], roads.CEMETERY_LINKS)
            # The builder takes OSM -> USGS edges. Check the reverse direction
            # independently in the full record shards, not just the catalog.
            catalog = net._unpack(data["catalog"])
            reverse_edges = []
            for area in data["areas"].values():
                for i, record in net._unpack(area).items():
                    if record["kind"] != "nsd":
                        continue
                    for j, reasons in record.get("links", []):
                        if catalog[j][0].startswith("osm:") and "cemetery" in catalog[j][4]:
                            mask = sum(bit for bit, reason in ((1, "gnis"), (2, "inside")) if reason in reasons)
                            if mask:
                                reverse_edges.append([j, int(i), mask])
            self.assertEqual(Counter(x[2] for x in reverse_edges), {1: 31403, 2: 43756, 3: 77776})
            reverse_edges.sort()
            self.assertEqual(reverse_edges, net._unpack(data["road_links"]))
            self.assertEqual(len({(a, b) for a, b, _ in reverse_edges}), 152935)
            roads._verify_cemetery_edges(reverse_edges)
            a, b, flags = reverse_edges[0]
            with self.assertRaisesRegex(ValueError, "cemetery link evidence changed"):
                roads._verify_cemetery_edges([[a, b, 1 if flags == 2 else 2], *reverse_edges[1:]])
            self.assertIn("roads", data)
            self.assertEqual(set(header["files"]), {"connections", *roads.ROLES})
            self.assertEqual(set(data["roads"]), set(header["files"]))
            for name, block in data["roads"].items():
                self.assertEqual(site.digest(site.encoded(block)), header["files"][name])
            with self.assertRaisesRegex(ValueError, "manifest mismatch"):
                roads._verify_attachments(dict(header, graph_sha256=wrong.hex()), data["roads"])
            altered = {k: v for k, v in header.items() if k != "index_sha256"}
            altered["stats"] = dict(altered["stats"], vertices=0)
            altered["index_sha256"] = site.digest(site.encoded(altered))
            with self.assertRaisesRegex(ValueError, "wrong road projection edition"):
                roads._verify_attachments(altered, data["roads"])
            with self.assertRaisesRegex(ValueError, "inventory mismatch"):
                roads._verify_attachments(header, {k: v for k, v in data["roads"].items() if k != "cemetery"})
            with self.assertRaisesRegex(ValueError, "payload mismatch"):
                roads._verify_attachments(header, dict(data["roads"], ov_funeral=data["roads"]["ov_extended"]))
            with self.assertRaisesRegex(ValueError, "unknown area"):
                roads.analyze(data, roads.Rule(area="00000"))
            for role in ("ov_funeral", "cemetery", "ov_explicit", "unknown"):
                with self.assertRaisesRegex(ValueError, "same service"):
                    roads.analyze(data, roads.Rule(), compare_role=role)
            with self.assertRaisesRegex(ValueError, "ineligible removal"):
                roads.analyze(data, roads.Rule(), "nsd:6648784")
            with self.assertRaisesRegex(ValueError, "unknown area or origin"):
                roads.analyze(data, roads.Rule(area="NY"), origin="010730111141")
            self.assertLessEqual((folder / "index.html").stat().st_size, 256*1024**2)
            cases = {}
            runner = previous.CommandLog(HERE / "us_roads.py")
            runner.events = LOG.events

            def cli(label, *options):
                expected = dict(exit=0, rows=1, stderr="")
                command = ["analyze", str(folder), key, *options]
                raw, observed, _ = runner.run("roads "+label, command, expected, 300)
                self.assertEqual(observed, expected)
                report = cases[label] = site.decode(raw)
                self.assertEqual(report["method"], roads.METHOD)
                self.assertEqual(report["network_sha256"], key)
                self.assertEqual(report["roads_sha256"], header["index_sha256"])
                self.assertEqual(report["graph_sha256"], header["graph_sha256"])
                self.assertEqual(report["rights"], roads.graph.osm.RIGHTS)
                totals = report["totals"]
                self.assertEqual(totals["direct"], totals["within"]+totals["detour"]+totals["uncertain_inside"])
                self.assertEqual(totals["residents"], sum(totals[k] for k in roads.CLASSES))
                self.assertEqual(totals["detour"], sum(totals[k] for k in roads.DETOURS))
                self.assertEqual(totals["within"], totals["lost"]+report["after_within"])
                self.assertEqual(totals["direct"], totals["lost_direct"]+report["after_direct"])
                self.assertEqual(totals["lost"], totals["lost_both"]+totals["lost_road_only"])
                self.assertEqual(totals["lost_direct"], totals["lost_both"]+totals["lost_direct_only"])
                self.assertEqual(totals["routed"], totals["within"]+totals["detour"]+totals["far"])
                self.assertLessEqual(totals["lost"], totals["exposed"])
                for row in (totals, *report["counties"].values()):
                    for prefix in ("exposed", "lost"):
                        self.assertEqual(row[prefix], sum(row[prefix+"_"+k] for k in roads.NO_BACKUP))
                    for reason in roads.NO_BACKUP:
                        self.assertLessEqual(row["lost_"+reason], row["exposed_"+reason])
                for metric in roads.METRICS:
                    self.assertEqual(totals[metric], sum(r[metric] for r in report["counties"].values()))
                caps = report["approach_comparison"]
                self.assertEqual(caps["totals"][f"within_{report['settings']['cap']}"], totals["within"])
                for k, v in caps["totals"].items():
                    self.assertEqual(v, sum(row[k] for row in caps["counties"].values()))
                test = report["entry_comparison"]
                entries = test["totals"]
                for k, v in entries.items():
                    self.assertEqual(v, sum(row[k] for row in test["counties"].values()))
                nearest = report["settings"]["entry"] == "nearest"
                side = "nearest_only" if nearest else "street_only"
                self.assertEqual(entries["both"]+entries[side], totals["within"])
                self.assertEqual(entries["lost_both"]+entries["lost_"+side], totals["lost"])
                for k, counts in test["transitions"].items():
                    value = sum(counts.values()) if nearest else sum(r[k] for r in test["transitions"].values())
                    self.assertEqual(value, totals[k])
                if report["comparison"] is not None:
                    grid = report["comparison"]["eight_tests"]
                    hist, counts = grid["residents_by_tests_passed"], grid["totals"]
                    self.assertEqual(sum(hist), totals["residents"])
                    self.assertEqual([hist[0], sum(hist[1:8]), hist[8]],
                                     [counts["none_gap"]+counts["none_distance"], counts["some"], counts["all"]])
                    self.assertEqual(len(grid["scenarios"]), 8)
                    self.assertEqual(sum(counts[k] for k in roads.BACKUPS), counts["all"])
                    self.assertLessEqual(counts["same_sole"], counts["backed_none"])
                    for scenario in grid.get("origin", []):
                        option = scenario["backup"]
                        self.assertEqual(scenario["backed"], option is not None and
                                         option["metres"] <= report["settings"]["miles"]*net.MILE_METRES)
                        if option is not None:
                            self.assertNotEqual(option["id"], scenario["road"]["id"])
                            self.assertGreaterEqual(option["metres"], scenario["road"]["metres"])
                    for name, n in counts.items():
                        self.assertEqual(n, sum(c[name] for c in grid["counties"].values()))
                        if name.startswith("by_"):
                            self.assertLessEqual(n, counts["some"])
                    if {report["comparison"]["left"], report["comparison"]["right"]} == roads.CEMETERIES:
                        pairs = grid["sole_evidence"]
                        self.assertEqual(sum(pairs["totals"].values()), counts["backed_none"])
                        self.assertEqual(set(pairs["counties"]), set(grid["counties"]))
                        for code, evidence in pairs["counties"].items():
                            self.assertEqual(sum(evidence.values()), grid["counties"][code]["backed_none"])
                        for category in roads.SOLE_EVIDENCE:
                            self.assertEqual(pairs["totals"][category],
                                             sum(row[category] for row in pairs["counties"].values()))
                    else:
                        self.assertNotIn("sole_evidence", grid)
                    scoped = {(s["role"], s["entry"], s["cap"]): s["within"] for s in grid["scenarios"]}
                    self.assertEqual(len(scoped), 8)
                    for role in (report["comparison"]["left"], report["comparison"]["right"]):
                        for entry in roads.ENTRIES:
                            self.assertLessEqual(scoped[role, entry, 250], scoped[role, entry, 1000])
                for deaths in report["exposure"].values():
                    self.assertLessEqual(deaths["lower"], deaths["proportional"])
                    self.assertLessEqual(deaths["proportional"], deaths["upper"])
                curve = [report["within_by_miles"][str(m)] for m in roads.SWEEP]
                self.assertEqual(curve, sorted(curve))
                return report

            # Direct, road, detour, nearby gap, sole road option, stricter road, example count.
            expected = {
                "ov_funeral": (321598241, 302705700, 8980322, 9912219, 21740862, 284255116, 51),
                "ov_extended": (325384444, 308352823, 6907435, 10124186, 13044114, 288628222, 51),
                "funeral_home": (270613384, 240580707, 22085991, 7946686, 50017047, 230640485, 51),
                "ov_explicit": (150462449, 124285251, 21335919, 4841279, 53045123, 122415083, 49),
                "ov_cremation": (169354680, 140728056, 23220367, 5406257, 56418473, 138380752, 50),
                "crematorium": (77966149, 49377365, 26471471, 2117313, 37619690, 48633059, 43),
                "cemetery": (330645476, 317886940, 2082114, 10676422, 6840343, 294127141, 51),
                "usgs_cemetery": (330833547, 318281158, 1819624, 10732765, 5003332, 294492120, 51),
                "ov_cemetery": (149839478, 114801403, 30823896, 4214179, 62880223, 112577155, 49),
            }
            self.assertEqual(set(expected), set(roads.ROLES))
            for role in roads.ROLES:
                report = cli(role, role)
                totals = report["totals"]
                observed = tuple(totals[k] for k in ("direct", "within", "detour", "uncertain_inside", "exposed"))
                self.assertEqual((*observed, report["approach_comparison"]["totals"]["within_250"],
                                  len(report["examples"])), expected[role], role)
                self.assertEqual(totals["residents"], 331449281)
                self.assertEqual(totals["centers"], 238437)
                self.assertEqual(len(report["counties"]), 3144)
                self.assertGreater(totals["detour"], 0)
                self.assertGreater(totals["within"], 0)
                self.assertEqual(report["within_by_miles"]["10"], totals["within"])
                self.assertEqual(report["settings"]["role"], role)
                self.assertGreaterEqual(header["stats"]["attached"][role]["1000"],
                                        header["stats"]["attached"][role]["250"])
            default = cases["ov_funeral"]
            self.assertEqual([default["totals"][k] for k in roads.CLASSES],
                             [302705700, 8980322, 8527969, 1839680, 8997642, 397968])
            self.assertEqual([default["totals"][k] for k in roads.DETOURS],
                             [5929780, 1291881, 0, 534323, 1224338])
            self.assertEqual(default["totals"]["uncertain_inside"], 9912219)
            self.assertEqual(default["totals"]["exposed"]-default["totals"]["exposed_both"], 11094979)
            self.assertEqual([default["totals"]["exposed_"+k] for k in roads.NO_BACKUP], [21693311, 47551, 0])
            island = cli("Dukes", "--area", "25007", "--origin", "250072003004",
                         "--remove", "ov:bf8befe4-26f5-4332-845c-87f9681ec929")
            self.assertEqual(island["origin"]["backup_gap"], "isolated")
            self.assertEqual(island["origin"]["destinations_ignoring_directions"], 1)
            self.assertEqual(island["origin"]["road"]["metres"], 3787)
            self.assertIsNone(island["origin"]["after"])
            self.assertEqual(island["totals"]["lost"], island["totals"]["lost_isolated"])
            self.assertGreaterEqual(island["totals"]["lost"], 2514)
            self.assertEqual(default["totals"]["changed"], 56335155)
            self.assertEqual(default["approach_comparison"]["totals"],
                             dict(within_1000=302705700, within_250=284255116, lost_origin=18414486,
                                  lost_destination=36098, changed=109676, changed_within=58152))
            self.assertEqual(default["entry_comparison"]["totals"], dict(
                both=302295293, nearest_only=410407, street_only=5438062, neither=23305519, from_gap=5354622,
                to_gap=366140, changed_within=1455303, lost_both=0, lost_nearest_only=0, lost_street_only=0))
            changes = default["entry_comparison"]["transitions"]
            self.assertEqual((changes["within"]["detour"], changes["detour"]["within"]), (44267, 83440))
            # Changing only the entry road can also remove a trip, either by a
            # small measured detour to the same site or a loss of connectivity.
            same = cli("Etowah", "--area", "01055", "--origin", "010550106023")["origin"]
            self.assertEqual(same["residents"], 1007)
            self.assertEqual(same["road"]["id"], same["other_entry"]["road"]["id"])
            self.assertEqual((same["road"]["metres"], same["other_entry"]["road"]["metres"]), (16044, 16263))
            self.assertEqual((same["status"], same["other_entry"]["status"]), ("within", "detour"))
            gap = cli("Mobile", "--area", "01097", "--origin", "010970037111")["origin"]
            self.assertEqual((gap["residents"], gap["road"]["metres"]), (1549, 4371))
            self.assertNotEqual(gap["approach"]["component"], gap["other_entry"]["approach"]["component"])
            self.assertIsNone(gap["other_entry"]["road"])
            district = ["--area", "DC", "--origin", "110010056022"]
            dc = cli("district", *district)
            street = cli("district street", *district, "--entry", "no-service")
            self.assertEqual(dc["entry_comparison"], street["entry_comparison"])
            self.assertEqual(dc["entry_comparison"]["totals"], dict(
                both=670859, nearest_only=0, street_only=15915, neither=2771, from_gap=15915, to_gap=0,
                changed_within=12291, lost_nearest_only=0, lost_street_only=0, lost_both=0))
            self.assertEqual(dc["origin"]["status"], "direction")
            self.assertIsNone(dc["origin"]["road"])
            self.assertNotIn("backup_gap", dc["origin"])
            self.assertEqual(street["origin"]["status"], "within")
            self.assertEqual(street["origin"]["road"]["metres"], 4149)
            for k in ("approach", "status", "road", "backup"):
                self.assertEqual(dc["origin"]["other_entry"][k], street["origin"][k])
                self.assertEqual(street["origin"]["other_entry"][k], dc["origin"][k])
            change = cli("district tight", *district, "--entry", "no-service", "--cap", "250")
            self.assertEqual(change["entry_comparison"]["totals"]["street_only"], 13736)
            tight = cli("tight", "--cap", "250")
            self.assertEqual(tight["approach_comparison"], default["approach_comparison"])
            self.assertEqual(tight["entry_comparison"]["totals"], dict(
                both=280674984, nearest_only=3580132, street_only=3760454, neither=43433711, from_gap=3727643,
                to_gap=3572005, changed_within=1067555, lost_both=0, lost_nearest_only=0, lost_street_only=0))
            self.assertEqual(tight["totals"]["direct"], default["totals"]["direct"])
            self.assertLess(tight["totals"]["within"], default["totals"]["within"])
            self.assertGreater(default["totals"]["isolated"], 0)
            self.assertGreater(default["totals"]["direction"], 0)
            self.assertGreater(default["totals"]["no_origin"], 0)
            self.assertGreater(default["totals"]["changed_within"], 0)
            self.assertGreater(default["totals"]["exposed"], 0)
            selected = default["examples"][0]
            self.assertEqual(selected, "350539781001")
            example = cli("example", "--origin", selected)["origin"]
            self.assertEqual(example["code"], selected)
            self.assertGreater(len(example["example"]["line"]), 1)
            self.assertGreater(example["extra_m"], 0)
            self.assertEqual((example["direct"]["metres"], example["road"]["metres"]), (8626, 89485))
            self.assertEqual(example["detour_evidence"], "detour_same")
            self.assertIsNone(example["trip_250"])
            self.assertGreaterEqual(example["destinations_ignoring_directions"], 1)
            self.assertAlmostEqual(example["road"]["metres"], example["example"]["road_m"]+
                                   example["approach"]["metres"]+example["road"]["approach"]["metres"], delta=1.002)
            first = default["top_losses"][0]
            self.assertEqual(first["id"], "ov:0b0db69b-b8e5-4577-b8e0-d7ba8cc13e8d")
            loss = cli("loss", "--remove", first["id"], "--compare-role", "ov_extended", "--origin", selected)
            self.assertEqual(loss["totals"]["lost"], first["lost"])
            self.assertEqual([loss["totals"][k] for k in ("lost", "lost_both", "lost_road_only", "lost_direct_only")],
                             [153959, 27160, 126799, 42472])
            self.assertEqual([loss["entry_comparison"]["totals"][k] for k in (
                "lost_both", "lost_nearest_only", "lost_street_only")], [153959, 0, 3701])
            extended = loss["comparison"]
            screens = extended["eight_tests"]
            self.assertEqual(screens["totals"], dict(
                all=280674984, some=33190288, none_gap=4785216, none_distance=12798793,
                by_inventory=5804813, by_cap=24952877, by_entry=9463131,
                backed_all=263851616, backed_some=10019435, backed_none=6803933, same_sole=6803933))
            self.assertEqual(screens["residents_by_tests_passed"],
                             [17584009, 88792, 3174934, 120496, 26385238, 8653, 3412175, 0, 280674984])
            self.assertEqual([s["within"] for s in screens["scenarios"]],
                             [302705700, 307733355, 284255116, 284435438, 308352823, 313434593, 288628222, 288712040])
            self.assertTrue(extended["removal_applies_right"])
            self.assertEqual(extended["origin"]["code"], selected)
            self.assertEqual(extended["totals"]["left_only"], 0)
            self.assertEqual(extended["totals"]["both"]+extended["totals"]["right_only"],
                             cases["ov_extended"]["totals"]["within"])
            wider = cli("wider", "ov_extended", "--remove", first["id"], "--origin", selected)
            self.assertEqual(extended["origin"]["after"], wider["origin"]["after"])
            self.assertEqual(extended["totals"]["lost_both"]+extended["totals"]["lost_right_only"],
                             wider["totals"]["lost"])
            west = "ov:659e01ef-c8da-472a-8c00-a9896180002e"
            local = cli("Bexar", "--origin", "480291821051", "--compare-role", "ov_extended", "--remove", west)
            self.assertEqual(local["origin"]["residents"], 12469)
            self.assertEqual(local["origin"]["backup_gap"], "beyond")
            self.assertEqual(local["origin"]["after"]["metres"], 17996)
            self.assertEqual(local["comparison"]["origin"]["after"], local["origin"]["after"])
            self.assertEqual(local["comparison"]["eight_tests"]["totals"], screens["totals"])
            for result in local["comparison"]["eight_tests"]["origin"]:
                self.assertEqual(result["road"]["id"], west)
                self.assertEqual((result["road"]["metres"], result["backup"]["metres"]), (15268, 17996))
                self.assertTrue(result["within"] and not result["backed"])
            mixed = cli("Clark", "--origin", "320030058281", "--compare-role", "ov_extended")
            self.assertEqual(mixed["origin"]["residents"], 9551)
            for i, result in enumerate(mixed["comparison"]["eight_tests"]["origin"]):
                self.assertEqual((result["road"]["metres"], result["backup"]["metres"]),
                                 (13527, 16438) if i < 4 else (1760, 13527))
                self.assertEqual(result["backed"], i >= 4)
                if i >= 4:
                    self.assertEqual(result["backup"], mixed["origin"]["road"])
            self.assertEqual(loss["totals"]["affected"], first["assigned"])
            self.assertEqual(loss["totals"]["retained"]+first["lost"], first["within"])
            replacement = cli("switch", "--origin", selected, "--remove", example["road"]["id"])["origin"]
            self.assertEqual(replacement["after"], example["backup"])
            self.assertEqual(replacement["direct_after"], example["direct_backup"] if
                             example["road"]["id"] == example["direct"]["id"] else example["direct"])
            ct = ["--level", "TR", "--area", "CT", "--miles", "1", "--cap", "250", "--year", "2021"]
            result = cli("ct", *ct)
            self.assertEqual(result["totals"]["residents"], 3605944)
            self.assertEqual(len(result["counties"]), 9)
            self.assertTrue(all(k.startswith("091") for k in result["counties"]))
            usgs = cli("ct_usgs", "usgs_cemetery", *ct)
            self.assertEqual(usgs["totals"]["centers"], result["totals"]["centers"])
            tracts = cli("tracts", "--level", "TR", "--compare-role", "ov_extended")
            self.assertEqual(tracts["comparison"]["eight_tests"]["totals"], dict(
                all=278730340, some=35894364, none_gap=5034122, none_distance=11790455,
                by_inventory=5830521, by_cap=28149521, by_entry=9706777,
                backed_all=262735565, backed_some=9631990, backed_none=6362785, same_sole=6362785))
            self.assertEqual(tracts["totals"]["centers"], 83848)
            self.assertEqual(tracts["totals"]["residents"], 331449281)
            tracts_tight = cli("tracts tight", "--level", "TR", "--entry", "no-service", "--cap", "250")
            for r, counts in ((tracts, [303109670, 489563, 5326263, 22523785]),
                              (tracts_tight, [278730340, 3827905, 3566772, 45324264])):
                self.assertEqual([r["entry_comparison"]["totals"][k] for k in (
                    "both", "nearest_only", "street_only", "neither")], counts)
            paired = cli("paired", "cemetery", "--miles", "1", "--compare-role", "usgs_cemetery",
                         "--origin", "110010056022")["comparison"]
            self.assertEqual([cases["paired"]["totals"]["exposed_"+k] for k in roads.NO_BACKUP],
                             [41089424, 121244, 4163])
            dallas = cli("Dallas", "cemetery", "--miles", "1", "--origin", "481130136302",
                         "--remove", "osm:w:606479073")
            self.assertEqual(dallas["origin"]["road"]["id"], dallas["remove"])
            self.assertGreater(dallas["origin"]["destinations_ignoring_directions"], 1)
            self.assertEqual(dallas["origin"]["backup_gap"], "direction")
            self.assertIsNone(dallas["origin"]["backup"])
            self.assertIsNone(dallas["origin"]["after"])
            self.assertEqual([dallas["totals"][k] for k in ("lost", "retained", "lost_beyond",
                                                            "lost_isolated", "lost_direction")],
                             [7877, 0, 6606, 0, 1271])
            alternate = cli("paired street", "cemetery", "--miles", "1", "--compare-role", "usgs_cemetery",
                            "--entry", "no-service", "--origin", "110010056022")["comparison"]
            self.assertEqual(paired["eight_tests"], alternate["eight_tests"])
            self.assertEqual(paired["eight_tests"]["origin"][0]["road"], cases["paired"]["origin"]["road"])
            self.assertEqual(paired["eight_tests"]["origin"][5]["road"], alternate["origin"]["road"])
            self.assertEqual(paired["eight_tests"]["origin"][0]["backup"], cases["paired"]["origin"]["backup"])
            self.assertEqual(paired["eight_tests"]["origin"][5]["backup"], alternate["origin"]["backup"])
            self.assertEqual(paired["eight_tests"]["totals"]["same_sole"], 0)
            self.assertEqual(paired["eight_tests"]["totals"], dict(
                all=45660740, some=27065738, none_gap=2377584, none_distance=256345219,
                by_inventory=23332438, by_cap=3815319, by_entry=3459111,
                backed_all=11559309, backed_some=7386312, backed_none=26715119, same_sole=0))
            self.assertEqual(paired["eight_tests"]["sole_evidence"]["totals"], dict(
                no_link=818961, gnis_only=1577035, inside_only=11178765, both_links=13116354, pair_changes=24004))
            self.assertEqual([paired["totals"]["direct_"+k] for k in roads.PAIR],
                             [alternate["totals"]["direct_"+k] for k in roads.PAIR])
            reverse = cli("reverse", "usgs_cemetery", "--miles", "1", "--compare-role", "cemetery")["comparison"]
            for field in ("totals", "counties"):
                self.assertEqual(paired["eight_tests"]["sole_evidence"][field],
                                 reverse["eight_tests"]["sole_evidence"][field])
            for field in ("totals", "counties", "residents_by_tests_passed"):
                self.assertEqual(paired["eight_tests"][field], reverse["eight_tests"][field])
            grid = paired["eight_tests"]["scenarios"]
            self.assertEqual(grid[4:]+grid[:4], reverse["eight_tests"]["scenarios"])
            self.assertEqual([paired["totals"]["direct_"+k] for k in roads.PAIR],
                             [182293512, 15421530, 18865352, 114868887])
            self.assertEqual([paired["totals"][k] for k in roads.PAIR], [260429843, 9333751, 13085964, 48599723])
            self.assertEqual([paired["direct_to_road"]["both"][k] for k in roads.PAIR],
                             [57055304, 3741866, 5471994, 48599723])
            self.assertEqual(paired["top_disagreements"][:3], ["06037", "36081", "04013"])
            self.assertEqual(paired["top_disagreements"], reverse["top_disagreements"])
            mirror = dict(zip(roads.PAIR, ("neither", "right_only", "left_only", "both"), strict=True))
            for first_test, counts in paired["direct_to_road"].items():
                for second_test, value in counts.items():
                    self.assertEqual(value, reverse["direct_to_road"][mirror[first_test]][mirror[second_test]])
            for county, values in paired["counties"].items():
                flip = reverse["counties"][county]
                self.assertEqual(values["left_only"], flip["right_only"])
                self.assertEqual(values["left_only_missing_right"], flip["right_only_missing_left"])
            west = cli("West Cemetery", "cemetery", "--miles", "1", "--compare-role", "usgs_cemetery",
                       "--area", "25015", "--origin", "250158204001", "--remove", "osm:w:29908842")
            self.assertEqual(west["comparison"]["eight_tests"]["sole_evidence"]["origin"], "both_links")
            self.assertEqual(west["origin"]["residents"], 13131)
            self.assertEqual(west["origin"]["road"]["id"], "osm:w:29908842")
            self.assertGreater(west["origin"]["after"]["metres"], net.MILE_METRES)
            self.assertFalse(west["comparison"]["removal_applies_right"])
            self.assertEqual(west["comparison"]["origin"]["road"]["id"], "nsd:6447738")
            self.assertEqual(west["comparison"]["origin"]["after"], west["comparison"]["origin"]["road"])
            tr = cli("tract evidence", "usgs_cemetery", "--miles", "1", "--compare-role", "cemetery",
                     "--level", "TR", "--origin", "09001035400")["comparison"]["eight_tests"]
            self.assertEqual(tr["sole_evidence"]["origin"], "pair_changes")
            self.assertEqual(tr["sole_evidence"]["totals"], dict(
                no_link=824093, gnis_only=1534885, inside_only=11419195, both_links=13313722, pair_changes=20657))
            self.assertEqual([tr["totals"][k] for k in ("all", *roads.BACKUPS)], [46747275, 27112552, 7447688, 12187035])
            cremation = cli("cremation screens", "ov_explicit", "--compare-role", "ov_cremation",
                            "--origin", "060372653011")["comparison"]["eight_tests"]
            self.assertEqual(cremation["totals"], dict(
                all=121614616, some=22127388, none_gap=2565371, none_distance=185141906,
                by_inventory=16842295, by_cap=3719289, by_entry=4005711,
                backed_all=70349574, backed_some=11805936, backed_none=39459106, same_sole=39459106))
            self.assertEqual({s["road"]["id"] for s in cremation["origin"]},
                             {"ov:cd44efb9-8021-489b-9c1d-4fffd8e149d7"})
            if chrome:
                for step, observed, expected in browser(folder, cases):
                    LOG.events.append(dict(step="Chrome roads "+step, observed=observed, expected=expected))
                    self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalRoads)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(RoadTests)
    args = sys.argv[1:]
    if not args:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    chrome = args[-1] == "--chrome"
    if chrome:
        args = args[:-1]
    if len(args) == 3 and args[0] == "--verify":
        suite.addTests(replay(Path(args[1]), chrome, args[2]))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-roads-verify.jsonl",
                               roads_schema=roads.METHOD["schema"], index_sha256=args[2], chrome=chrome))
    if len(args) != 6:
        sys.exit(__doc__)
    root, mapping, map_pin, source, pin, output = args
    target = Path(output)
    previous.LOG = LOG
    suite.addTests(previous.spatial_tests())
    suite.addTests(previous.replay(Path(root), (Path(mapping), map_pin), (Path(source), pin), target,
                                   chrome, builder="us_roads"))
    suite.addTests(winter.replay(target, chrome))
    suite.addTests(payroll.replay(target, chrome))
    suite.addTests(service.replay(target, chrome))
    suite.addTests(replay(target, chrome))
    sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-roads.jsonl",
                           roads_schema=roads.METHOD["schema"], workforce=payroll.labor.CAPTURE,
                           places_sha256=pin, map_sha256=map_pin, chrome=chrome))
