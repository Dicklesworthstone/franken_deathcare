"""No arguments for portable tests, --verify DIRECTORY PIN [--chrome] for an installed atlas,
or RUN MAP MAP_PIN PLACES PLACES_PIN NEW_OUTPUT [--chrome] for full logged replay."""
from collections import Counter
import itertools
import os
from pathlib import Path
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_workforce as payroll
from test_us_workforce import LOG, previous, winter
import us_paths as paths
from us_paths import net, site


class PathTests(unittest.TestCase):
    def test_paired_losses(self):
        primary = (0, 5, 10, 9)
        other = (1, 7, 10, 8)
        left = {0: (primary, other, None), 1: (primary, None, None), 3: (primary, None, None)}
        right = {0: (other, primary, None), 1: (primary, None, (0, 5, 11, 10)), 2: (other, None, None)}
        points = [(str(i), 1 << i) for i in range(6)]
        report = paths._compare(points, dict.fromkeys(range(6), "36001"), range(5), left, right, 10)
        self.assertEqual(report["totals"], dict(neither=48, left_only=8, right_only=4, both=3,
                                                same_dependency=3, different_provider=1,
                                                lost_both=1, lost_left_only=10, lost_right_only=4))
        matrix = report["transitions"]
        self.assertEqual(matrix["no_home"]["no_home"], 32)
        self.assertEqual(matrix["no_end"]["no_end"], 16)
        self.assertEqual(matrix["both_single"]["home_single"], 2)
        self.assertEqual(matrix["end_single"]["end_single"], 1)

    def test_single_marker_removals(self):
        # Every possible bipartite graph on three providers and three endpoints.
        for bits in itertools.product([False, True], repeat=9):
            routes = [(i, 10+i, j+3, j+23) for i in range(3) for j in range(3) if bits[i*3+j]]
            choices = {i: [r[2:] for r in routes if r[0] == i][:2] for i in range(3)}
            picks = paths._choose([(i, 10+i) for i in choices if choices[i]], choices)
            base = next(iter(routes), None)
            self.assertEqual(picks[0], base)
            for field, slot in ((0, 1), (2, 2)):
                self.assertEqual(picks[slot], next((r for r in routes if r[field] != base[field]), None))

    def test_limits_and_borders(self):
        links = [[2, 1609, 3, 1610, 3, 1610, None, None], [2, 42, 3, 100, None, None, None, None]]
        homes = [[0, True], [1, False]]
        self.assertEqual(paths._viable(homes, links, paths.Rule(second=1)), {0: [(2, 1609)]})
        self.assertEqual(paths._viable(homes, links, paths.Rule(second=1, local=True)), {})
        broad = paths.Rule(start="ov_extended", second=1)
        self.assertEqual(paths._viable(homes, links, broad)[1], [(2, 42), (3, 100)])
        with self.assertRaises(ValueError):
            paths._viable(homes, links[:1], broad)
        for args in [dict(first=0), dict(second=float("nan")), dict(first=True), dict(second=501),
                     dict(end="ov_funeral"), dict(start="ov_cemetery"), dict(level="ST"), dict(local=1)]:
            with self.assertRaises(ValueError):
                paths.Rule(**args)

    def test_screens_and_exclusions(self):
        row = ["ov:x", "Example CREMATION", "IL", "17001", ["ov_cremation"], [40, -91], None, []]
        self.assertTrue(paths._eligible(row, "ov_explicit"))
        row[1] = "Example Society"
        self.assertFalse(paths._eligible(row, "ov_explicit"))
        self.assertTrue(paths._eligible(row, "ov_cremation"))
        row[7] = ["unknown_status"]
        self.assertFalse(paths._eligible(row, "ov_cremation"))
        row[4] = ["ov_funeral"]
        self.assertTrue(paths._eligible(row, "ov_extended"))
        row[3] = None
        self.assertFalse(paths._eligible(row, "ov_extended"))


def exhaustive(test, data, report):
    """Independently enumerate all feasible pairs for each Albany origin using haversine distances."""
    import numpy as np
    catalog = net._unpack(data["catalog"])
    homes = [j for j, r in enumerate(catalog) if r[0].startswith("ov:") and r[3] and not r[7]
             and r[4] == ["ov_funeral"]]
    ends = [j for j, r in enumerate(catalog) if r[0].startswith("ov:") and r[3] and not r[7]
            and r[4] == ["ov_cremation"] and "cremat" in r[1].lower()]
    test.assertEqual((len(homes), len(ends)), (19726, 591))
    coords = [np.radians([catalog[j][5] for j in ids]).T for ids in (homes, ends)]

    def within(point, level, miles):
        y, x = np.radians(point)
        lat, lon = coords[level]
        a = np.sin((lat-y)/2)**2 + np.cos(lat)*np.cos(y)*np.sin((lon-x)/2)**2
        distances = 2*6371008.8*np.arcsin(np.sqrt(np.clip(a, 0, 1)))
        ids = (homes, ends)[level]
        return sorted((round(float(distances[k]), 6), catalog[ids[k]][0], ids[k])
                      for k in np.flatnonzero(np.rint(distances) <= miles*1609.344))

    totals = Counter()
    losses, assigned, downstream = Counter(), Counter(), {}
    points = net._unpack(data["access"]["BG"]["points"])
    for code, n, lat, lon in points:
        if not code.startswith("36001"):
            continue
        listings = within([lat, lon], 0, 10)
        pairs = []
        for _, _, j in listings:
            if j not in downstream:
                downstream[j] = within(catalog[j][5], 1, 25)
            pairs.extend((j, k) for _, _, k in downstream[j])
        if not pairs:
            totals["no_end" if listings else "no_home"] += n
            continue
        first, last = pairs[0]
        home = any(j != first for j, _ in pairs)
        end = any(k != last for _, k in pairs)
        totals[{(False, False): "both_single", (True, True): "both_backed",
                (True, False): "end_single", (False, True): "home_single"}[home, end]] += n
        for j, alt in ((first, home), (last, end)):
            assigned[catalog[j][0]] += n
            if not alt:
                losses[catalog[j][0]] += n
    test.assertEqual(totals, Counter(report["classes"]))
    test.assertEqual(totals.total(), 314848)
    for row in report["homes"] + report["ends"]:
        test.assertEqual((row["assigned"], row["lost"]), (assigned[row["id"]], losses[row["id"]]))


def browser(folder, reports):
    from playwright.sync_api import sync_playwright
    profile = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True) / ("fdc-pairs-"+uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], []
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1430, "height": 1200})
        try:
            page = ctx.pages[0]
            page.set_default_timeout(45000)
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.on("request", lambda r: requests.append(r.url.split(":")[0]))
            page.goto((folder / "index.html").as_uri())
            page.locator("#coverage:enabled").wait_for()
            page.click("#paths")

            def compare(name):
                page.locator("#pathBody").wait_for()
                r = reports[name]
                t = r["totals"]
                yield name+" partition", page.locator("#pathLegend b").all_text_contents(), [
                    f"{r['classes'][k]:,}" for k in paths.CLASSES]
                yield name+" coverage", page.locator("#pathTotals b").first.inner_text(), f"{t['covered']:,}"
                yield name+" crossings", f"{t['interstate']:,} use" in page.inner_text("#pathStatus"), True
                yield name+" bypass", f"{t['bypass']:,} bypass" in page.inner_text("#pathStatus"), True
                yield name+" risk", page.locator("#pathTotals b").last.inner_text(), f"{t['at_risk']:,}"
                if r["ends"]:
                    yield name+" leading loss", page.locator("#pathRanks tbody tr").first.locator("td").last.inner_text(), f"{r['ends'][0]['lost']:,}"

            yield from compare("national")
            page.fill("#pathCode", "010730111141")
            page.click("#pathLocate")
            yield "specific center", "Jefferson County" in page.inner_text("#pathDetail"), True
            page.fill("#pathCode", "000")
            page.click("#pathLocate")
            yield "missing center", page.inner_text("#pathHint"), "Center outside this view"
            for tab, key in (("pathBack", "endpoint loss"), ("pathFront", "provider loss")):
                page.click("#"+tab)
                page.locator("#pathRanks button").first.click()
                t = reports[key]["totals"]
                yield key+" rerouted", f"{t['rerouted']:,} rerouted" in page.inner_text("#pathLoss"), True
                yield key+" lost", f"{t['lost']:,} lose" in page.inner_text("#pathLoss"), True
                yield key+" after", page.locator("#pathTotals b").last.inner_text(), f"{t['after']:,}"
                page.locator("#pathLoss button", has_text="Restore").click()
            page.click("#pathBack")
            page.select_option("#pathEnd", "ov_cremation")
            yield from compare("category")
            page.select_option("#pathEnd", "crematorium")
            page.select_option("#pathBorder", "local")
            page.select_option("#pathLevel", "TR")
            yield from compare("mapped local")
            page.select_option("#pathBorder", "all")
            page.select_option("#pathEnd", "cemetery")
            yield from compare("burial")
            page.select_option("#pathLevel", "BG")
            page.select_option("#pathArea", "36001")
            page.select_option("#pathEnd", "usgs_cemetery")
            yield from compare("USGS Albany")
            page.select_option("#pathArea", "NY")
            page.select_option("#pathStart", "ov_extended")
            page.select_option("#pathEnd", "ov_cemetery")
            page.select_option("#pathBorder", "local")
            yield from compare("NY broader")
            page.select_option("#pathFirst", "1")
            page.select_option("#pathSecond", "5")
            yield from compare("short")
            page.click("#pathCounties")
            page.locator("#pathRanks button").first.click()
            page.locator("#pathBody").wait_for()
            yield "county selection", len(page.input_value("#pathArea")), 5
            for width in (320, 800, 1440):
                page.set_viewport_size({"width": width, "height": 810})
                yield str(width)+" path layout", page.evaluate("""() => {
                    const d = document.getElementById("pathLab");
                    return d.scrollWidth <= d.clientWidth && document.documentElement.scrollWidth <= innerWidth;
                }"""), True
            page.click("#pathExit")
            page.click("#clear")
            page.fill("#query", reports["national"]["ends"][0]["id"])
            page.locator("#list button").first.click()
            page.locator("#record button", has_text="Test loss in service paths").click()
            page.locator("#pathBody").wait_for()
            yield "profile opens endpoint", page.input_value("#pathEnd"), "ov_explicit"
            yield "profile loss", reports["national"]["ends"][0]["name"] in page.inner_text("#pathLoss"), True
            page.locator("#pathLoss button", has_text="Open profile").click()
            yield "back to record", page.locator("#pathLab").is_visible(), False
            yield "paths offline", sorted(set(requests)), ["file"]
            yield "paths errors", errors, []
        finally:
            ctx.close()


def replay(folder, chrome, pin=None):
    class LiveReplay(unittest.TestCase):
        def test_ties_and_expansion(self):
            catalog = [[f"ov:{9-i}", "", "NY", None, [], [42, -74]] for i in range(10)]
            options = {j: [(11 if j == 0 else 10, 500)] for j in range(10)}
            points = [["360010000001", 1, 42, -74], ["250010000001", 2, 42, -74]]
            result = paths._alternatives(catalog, points, [0, 1], options, paths.Rule(local=True))
            self.assertEqual(result, {0: ((9, 0, 10, 500), (8, 0, 10, 500), (0, 0, 11, 500))})

        def test_two_stage_access(self):
            key = site.digest((folder/"index.json").read_bytes()) if pin is None else pin
            with self.assertRaises(ValueError):
                paths._read(folder, "0"*64)
            data = paths._read(folder, key)
            with self.assertRaisesRegex(ValueError, "unknown area"):
                paths.analyze(data, paths.Rule(area="99999"))
            with self.assertRaisesRegex(ValueError, "different endpoint"):
                paths.analyze(data, paths.Rule(), compare_end="ov_explicit")
            with self.assertRaisesRegex(ValueError, "ineligible removal"):
                paths.analyze(data, paths.Rule(), "nsd:6648784")
            with self.assertRaisesRegex(ValueError, "unknown origin"):
                paths.analyze(data, paths.Rule(area="NY"), origin="010730111141")
            catalog = net._unpack(data["catalog"])
            homes = net._unpack(data["paths"]["homes"])
            self.assertEqual(len(homes), 32788)
            for role in paths.ENDS:
                rows = net._unpack(data["paths"][role])
                valid = {i for i, r in enumerate(catalog) if paths._eligible(r, role)}
                for (j, _), row in zip(homes, rows, strict=True):
                    self.assertEqual(len(row), 8)
                    for offset in (0, 4):
                        a, d, b, e = row[offset:offset+4]
                        if a is None:
                            self.assertEqual((d, b, e), (None, None, None))
                            self.assertTrue(offset)
                            continue
                        self.assertIn(a, valid)
                        self.assertGreaterEqual(d, 0)
                        if b is not None:
                            self.assertIn(b, valid)
                            self.assertNotEqual(a, b)
                            self.assertGreaterEqual(e, d)
                        else:
                            self.assertIsNone(e)
                        if offset:
                            self.assertGreaterEqual(d, row[1])
                            for i in (a, b):
                                if i is not None:
                                    self.assertEqual(catalog[i][2], catalog[j][2])
            runner = previous.CommandLog(HERE/"us_paths.py")
            runner.events = LOG.events
            reports = {}

            def cli(label, *args):
                expected = dict(exit=0, rows=1, stderr="")
                raw, observed, _ = runner.run(label, ["analyze", str(folder), key, *args], expected, 300)
                self.assertEqual(observed, expected)
                r = reports[label] = site.decode(raw)
                self.assertEqual(r["network_sha256"], key)
                self.assertEqual(r["method"], paths.METHOD)
                t, c = r["totals"], r["classes"]
                self.assertEqual(t["residents"], sum(c.values()))
                self.assertEqual(t["covered"], c["both_backed"]+t["at_risk"])
                self.assertEqual(t["after"]+t["lost"], t["covered"])
                self.assertEqual(t["exposed"], t["lost"]+t["rerouted"])
                for k in ("residents", "at_risk", "lost", "missing"):
                    self.assertEqual(sum(x[k] for x in r["counties"].values()),
                                     c["no_home"]+c["no_end"] if k == "missing" else t[k])
                for v in r["deaths_2025"].values():
                    self.assertLessEqual(v["lower"], v["proportional"])
                    self.assertLessEqual(v["proportional"], v["upper"])
                return r

            national = cli("national")
            self.assertEqual(national["classes"], dict(no_home=9851040, no_end=83160326, both_single=5395418,
                                                       home_single=2917974, end_single=34413492, both_backed=195711031))
            self.assertEqual(national["deaths_2025"]["at_risk"], dict(proportional=437715.073, lower=65058, upper=1656826))
            self.assertEqual(len(national["counties"]), 3144)
            for label, role, n in (("endpoint loss", "ends", 1750510), ("provider loss", "homes", 152427)):
                row = national[role][0]
                r = cli(label, "--remove", row["id"], "--origin", "391650319073", "--compare-end", "ov_cremation")
                t = r["totals"]
                self.assertEqual(t["lost"], n)
                self.assertEqual((t["exposed"], t["rerouted"]), (row["assigned"], row["rerouted"]))
                self.assertEqual(r["classes"], national["classes"])
                o = r["origin"]
                self.assertEqual(o["after"], o["replace_end"] if role == "ends" else o["intact"])
                self.assertNotIn(row["id"], [m["id"] for m in o["after"]])
                result = r["comparison"]
                paired = result["totals"]
                self.assertEqual((paired["both"], paired["right_only"], paired["left_only"]), (238437915, 15153125, 0))
                self.assertEqual(result["transitions"]["end_single"]["both_backed"], 15664078)
                if role == "ends":
                    self.assertEqual((paired["lost_left_only"], paired["lost_both"], paired["lost_right_only"]),
                                     (1721572, 28938, 0))
                    category_loss = cli("category loss", "--end", "ov_cremation", "--remove", row["id"])
                    self.assertEqual(category_loss["totals"]["lost"], paired["lost_both"]+paired["lost_right_only"])
            cem = cli("cemetery inventories", "--end", "cemetery", "--compare-end", "usgs_cemetery", "--second", "5")
            matched = cem["comparison"]
            self.assertEqual(matched["totals"], dict(both=321013789, left_only=195739, right_only=225379,
                                                     neither=10014374, different_provider=2704713, same_dependency=14574407,
                                                     lost_both=0, lost_left_only=0, lost_right_only=0))
            self.assertEqual(matched["counties"]["06073"]["right_only"], 46986)
            reverse = cli("reverse comparison", "--end", "usgs_cemetery", "--compare-end", "cemetery", "--second", "5")
            for left, counts in matched["transitions"].items():
                for right, residents in counts.items():
                    self.assertEqual(residents, reverse["comparison"]["transitions"][right][left])
            self.assertEqual(cli("category", "--end", "ov_cremation")["totals"]["covered"], 253591040)
            mapped = cli("mapped local", "--end", "crematorium", "--same-state", "--level", "TR")
            self.assertEqual((mapped["totals"]["covered"], mapped["totals"]["interstate"]), (175409967, 0))
            self.assertEqual(cli("burial", "--end", "cemetery", "--level", "TR")["totals"]["covered"], 322278637)
            albany = cli("USGS Albany", "--area", "36001", "--end", "usgs_cemetery")
            self.assertEqual((albany["totals"]["covered"], albany["totals"]["at_risk"]), (314848, 4176))
            wider = ["--area", "NY", "--end", "ov_cemetery", "--start", "ov_extended", "--same-state"]
            self.assertEqual(cli("NY broader", *wider)["totals"]["covered"], 19091784)
            cli("short", *wider, "--first", "1", "--second", "5")
            exhaustive(self, data, cli("Albany", "--area", "36001"))
            if chrome:
                for step, observed, expected in browser(folder, reports):
                    LOG.events.append(dict(step="Chrome "+step, expected=expected, observed=observed))
                    self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(PathTests)
    if len(sys.argv) in (4, 5) and sys.argv[1] == "--verify" and sys.argv[4:] in ([], ["--chrome"]):
        chrome = len(sys.argv) == 5
        suite.addTests(replay(Path(sys.argv[2]), chrome, sys.argv[3]))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-paths-verify.jsonl",
                               paths_schema=paths.METHOD["schema"], index_sha256=sys.argv[3], chrome=chrome))
    if len(sys.argv) == 7 or (len(sys.argv) == 8 and sys.argv[7] == "--chrome"):
        chrome = len(sys.argv) == 8
        root, mapping, map_pin, source, pin, target = sys.argv[1:7]
        previous.LOG = LOG
        suite.addTests(previous.spatial_tests())
        suite.addTests(previous.replay(Path(root), (Path(mapping), map_pin), (Path(source), pin), Path(target),
                                       chrome, builder="us_paths"))
        suite.addTests(winter.replay(Path(target), chrome))
        suite.addTests(payroll.replay(Path(target), chrome))
        suite.addTests(replay(Path(target), chrome))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-paths.jsonl",
                               paths_schema=paths.METHOD["schema"], workforce=payroll.labor.CAPTURE,
                               places_sha256=pin, map_sha256=map_pin, chrome=chrome))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
