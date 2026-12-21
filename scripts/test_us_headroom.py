"""Portable tests or CURRENT INDEX_SHA256 to run the logged national and local sensitivity tests."""
import argparse
from collections import Counter
from itertools import product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_headroom as hr
from us_headroom import wx, site
from planning_test_log import CommandLog

LOG = CommandLog(HERE/"us_headroom.py")


class HeadroomTests(unittest.TestCase):
    def test_scenario_validation(self):
        self.assertEqual(hr._allowances([100, 0, 500]), [0, 100, 500])
        for values in ([], [0, 0], [-1], [501], [True], [1.0], list(range(11))):
            with self.assertRaises(ValueError):
                hr._allowances(values)
        parser = argparse.ArgumentParser()
        wx._options(parser)
        common = ["atlas", "digest", "2025-01-22"]
        with self.assertRaisesRegex(ValueError, "choose one trigger"):
            wx._experiment(parser.parse_args([*common, "--cold-days", "3", "--snow-mm", "50"]))
        self.assertEqual(wx._experiment(parser.parse_args([*common, "--snow-mm", "50", "--same-state"])),
                         wx.Experiment("2025-01-22", element="SNWD", threshold=50, local=True))

    def test_inconsistent_counts(self):
        with self.assertRaisesRegex(ValueError, "nearest population"):
            hr._evaluate(Counter({(1,): 5}), Counter({1: 4}), {1: 12}, [10])
        with self.assertRaisesRegex(ValueError, "inconsistent focus"):
            hr._evaluate(Counter({(1,): 4}), Counter({1: 4}), {1: 12}, [10], Counter({(2,): 1}))


def brute_force(units, room):
    """Enumerate every split or unserved choice one resident at a time, including tied optima."""
    best = -1
    counts = []
    for allocation in product(*[[None, *group] for group, _ in units]):
        loads = Counter(allocation)
        if any(loads[k] > limit for k, limit in room.items()):
            continue
        served = sum(k is not None for k in allocation)
        target = sum(in_area and k is not None for (_, in_area), k in zip(units, allocation, strict=True))
        if served > best:
            best, counts = served, []
        if served == best:
            counts.append(target)
    return best, dict(lower=min(counts), upper=max(counts))


def replay(folder, key):
    class LiveTests(unittest.TestCase):
        def test_allocation_and_bounds(self):
            for group in ((1,), (2,), (1, 2)):
                units = [((1,), True), ((2,), False), ((1, 2), True), (group, False), ((1, 2), False)]
                all_demand = Counter(g for g, _ in units)
                focus = Counter(g for g, local in units if local)
                nearest = Counter(g[0] for g, _ in units)
                for a, b in product(range(5), repeat=2):
                    room = {1: a, 2: b}
                    want, bounds = brute_force(units, room)
                    row, = hr._evaluate(all_demand, nearest, room, [100], focus)
                    self.assertEqual((row["recovered"], row["focus_recovered"]), (want, bounds))
                    self.assertEqual(row["min_cut"], want)
                    cut = row["bottleneck"]
                    self.assertEqual(cut["residents"]-cut["space"], len(units)-want)
            self.assertEqual(hr._solve({}, {})["recovered"], 0)
            self.assertEqual(hr._solve({(7,): 1}, {7: 0})["recovered"], 0)
            self.assertEqual(hr._solve({(7,): wx.lab.TOTAL}, {7: 5*wx.lab.TOTAL})["recovered"], wx.lab.TOTAL)
            for demands, room in [({(7,): 3}, {7: -1}), ({(7, 7): 2}, {7: 2}),
                                  ({(): 1}, {}), ({(7,): wx.lab.TOTAL+1}, {7: 1})]:
                with self.assertRaises(ValueError):
                    hr._solve(demands, room)

        def test_edges(self):
            catalog = [[str(k), "", state, "", [], [0, x]] for k, (state, x) in enumerate(
                [("NY", 179.99), ("NJ", -179.99), ("NY", -179.98), ("NY", -178)])]
            points = [["36001", 10, 0, 179.99], ["01001", 20, 0, 179.99]]
            network = wx._Network(catalog, [1, 2, 3], {0}, set(), Counter(), points, [])
            for local, expected in [(False, [[1, 2], [1, 2]]), (True, [[2], []])]:
                rule = wx.Experiment("2025-01-22", local=local)
                self.assertEqual(list(hr._alternatives(network, [0, 1], rule)), list(enumerate(expected)))

        def cli(self, name, *options, day="2025-01-22"):
            args = [str(folder), key, day, *options]
            expected = dict(exit=0, rows=1, stderr="")
            raw, observed, _ = LOG.run(name, args, expected, 300)
            self.assertEqual(observed, expected)
            r = site.decode(raw)
            self.assertEqual(r["network_sha256"], key)
            self.assertEqual(r["displaced"], r["unreachable"]+r["unlimited"])
            self.assertEqual(sum(r["unreachable_by_county"].values()), r["unreachable"])
            for row in r["curve"]:
                self.assertEqual(row["recovered"], row["min_cut"])
                self.assertEqual(row["capacity_shortfall"]+row["recovered"], r["unlimited"])
                self.assertEqual(row["within_after"]+row["newly_outside"], r["within_before"])
                self.assertEqual(row["additional_from_choice"]+row["nearest_only"], row["recovered"])
            return r

        def test_national_and_state(self):
            r = self.cli("national with IL focus", "--focus", "IL")
            self.assertEqual(r["residents"], wx.lab.TOTAL)
            self.assertEqual(r["unreachable"], 73381892)
            self.assertEqual(r["unlimited"], 42030650)
            self.assertEqual(r["edges"], 428207)
            self.assertEqual([row["recovered"] for row in r["curve"]], [0, 3677224, 8358588, 14949083, 23833266])
            row = r["curve"][2]
            self.assertEqual(row["focus_recovered"], dict(lower=114608, upper=175083))
            self.assertEqual(row["nearest_only"], 4340036)
            self.check_pressure(r)
            h = self.cli("withhold unknown", "--withhold-unknown", "--extra-pct", "25")
            self.assertEqual((h["unreachable"], h["curve"][0]["recovered"]), (88190442, 7831620))
            self.assertTrue(all(not item["weather_unknown"] for item in h["nearest_pressure"]))
            self.assertEqual(h["nearest_to_unknown"], 0)
            n = self.cli("NY with Albany focus", "--area", "NY", "--focus", "36001", "--level", "TR",
                         "--extra-pct", "25")
            self.assertEqual(n["focus"]["residents"], 314848)
            self.assertEqual(n["curve"][0]["focus_recovered"], dict(lower=0, upper=5266))
            s = self.cli("NY cemetery snow", "--area", "NY", "--level", "TR", "--role", "cemetery",
                         "--same-state", "--snow-mm", "150", "--extra-pct", "25")
            self.assertEqual((s["unreachable"], s["curve"][0]["recovered"]), (502400, 321738))
            self.assertTrue(all(x["state"] == "NY" for x in s["nearest_pressure"]))
            ct = self.cli("CT old county", "--area", "09001", "--role", "usgs_cemetery", "--level", "TR",
                          "--cold-days", "1", "--miles", "1")
            self.assertEqual((ct["displaced"], ct["unlimited"]), (732720, 0))
            self.assertNotIn("09001", ct["unreachable_by_county"])
            empty = self.cli("unaffected county", "--area", "36001", "--role", "ov_cremation", "--cold-days", "5")
            self.assertEqual(empty["displaced"], 0)
            self.assertEqual(empty["curve"][0]["within_after"], empty["within_before"])

        def check_pressure(self, report):
            """Use the winter nearest-neighbor solver, which allows destinations beyond the cutoff."""
            data = wx._read(folder, key)
            rule = wx.Experiment("2025-01-22")
            with self.assertRaisesRegex(ValueError, "focus outside selected origins"):
                hr.analyze(data, rule, [25], "99999")
            network = wx._network(data, rule)
            cut = rule.miles*wx.net.MILE_METRES
            affected = [i for i, p in enumerate(network.pairs) if p[0] in network.removed]
            routes = wx._reassign(network.catalog, network.surviving, affected, network.points, False)
            inside, all_dest = Counter(), Counter()
            for i, (j, m) in routes.items():
                all_dest[j] += network.points[i][1]
                if m <= cut:
                    inside[j] += network.points[i][1]
            top, gain = all_dest.most_common(1)[0]
            self.assertIn(top, network.unknown)
            self.assertEqual((network.catalog[top][2], gain, inside[top]), ("IL", 5183600, 155676))
            self.assertEqual(inside.total(), report["unlimited"])
            self.assertEqual(report["nearest_to_unknown"], 9172168)
            self.assertEqual(sum(n for j, n in inside.items() if j in network.unknown), report["nearest_to_unknown"])
            order = sorted(inside, key=lambda j: (-inside[j], network.catalog[j][0]))
            self.assertEqual([(r["id"], r["gain"], r["weather_unknown"]) for r in report["nearest_pressure"]],
                             [(network.catalog[j][0], inside[j], j in network.unknown) for j in order[:20]])
            first = report["nearest_pressure"][0]
            self.assertEqual((first["state"], first["gain"], first["weather_unknown"]), ("NJ", 3214253, False))

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveTests)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(HeadroomTests)
    if len(sys.argv) == 3:
        folder, key = Path(sys.argv[1]), sys.argv[2]
        suite.addTests(replay(folder, key))
        sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-headroom.jsonl", index_sha256=key))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
