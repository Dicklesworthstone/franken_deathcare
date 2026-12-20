"""Portable controls or full replay with RUN MAP MAP_SHA256 NEW_DIRECTORY [--chrome]."""
from collections import Counter
import heapq
import math
import os
from pathlib import Path
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_access as lab
import us_network as net
import us_sites as site
from test_us_network import browser_check, mapped
from planning_test_log import CommandLog

LOG = CommandLog(HERE / "us_access.py")


class AccessTests(unittest.TestCase):
    def test_population_schema_and_zero_controls(self):
        head = b"STATEFP,COUNTYFP,TRACTCE,BLKGRPCE,POPULATION,LATITUDE,LONGITUDE\n"
        raw = b"01,001,020100,1,575,+32.464466,-086.486302\n"
        self.assertEqual(list(lab._parse("BG", head+raw)),
                         [("010010201001", 575, 32.464466, -86.486302, None)])
        for invalid in [raw+raw, raw[1:], raw.replace(b"575", b"-1"), raw.replace(b"+32.464466", b"nan"),
                        raw.replace(b"-086", b"-200"), raw.replace(b"01,", b"99,"), b",,\n"]:
            with self.assertRaises(ValueError):
                list(lab._parse("BG", head+invalid))
        with self.assertRaisesRegex(ValueError, "schema"):
            list(lab._parse("TR", head+raw))
        lab._reconcile({"01": 1, "02": 0}, {"01001": 1, "02010": 0}, 2)
        for child in [{"01001": 1}, {"01001": 2, "02010": 0}, {"01001": 1, "02010": 0, "03001": 0}]:
            with self.assertRaisesRegex(ValueError, "disagree"):
                lab._reconcile({"01": 1, "02": 0}, child, 2)

    def setUp(self):
        self.points = [["360010001001", 90, 40, -74], ["340030001001", 10, 41, -74]]
        self.catalog = [["osm:w:1", "A", "NY"], ["osm:w:2", "B", "NJ"]]
        self.pairs = [[1, 100, 0, 2000, 0, 2000, None, None], [1, 1000, 0, 1500, 1, 1000, None, None]]

    def run_case(self, **kwargs):
        return lab.simulate(self.points, self.pairs, self.catalog, miles=1, **kwargs)

    def test_weighted_distance_and_switches(self):
        intact = self.run_case()
        self.assertEqual(intact["interstate"], 90)
        self.assertEqual(intact["before"], dict(mean_m=190, p90_m=100))
        self.assertEqual(intact["single_removals"][0]["newly_outside"], 90)
        out = self.run_case(outage=1)
        self.assertEqual(out["after"], dict(mean_m=1950, p90_m=2000))
        self.assertEqual((out["switched"], out["newly_outside"], out["within"], out["interstate"]),
                         (100, 90, 10, 10))
        self.assertEqual(out["alternatives"], [dict(id="osm:w:1", name="A", state="NY", residents=100)])

    def test_no_fallback_and_origin_scope(self):
        for area in ("NY", "36001", "360010001001"):
            out = self.run_case(local=True, area=area, outage=0)
            self.assertEqual((out["residents"], out["lost_assignment"], out["constrained"]), (90, 90, 90))
            self.assertEqual(out["newly_outside"], 0)
            self.assertEqual(out["after"], dict(mean_m=None, p90_m=None))
        self.pairs[0][4:] = [None] * 4
        out = self.run_case(local=True, outage=1)
        self.assertEqual((out["unassigned"], out["lost_assignment"], out["newly_outside"]), (100, 10, 10))
        self.assertEqual(out["before"]["mean_m"], 1000)

    def test_invalid_area_threshold_and_alignment(self):
        for area in ("09", "00000", "XX", "3600", "36001x"):
            with self.assertRaises(ValueError):
                self.run_case(area=area)
        for miles in (True, 0, -1, 501, float("nan")):
            with self.assertRaises(ValueError):
                lab.simulate([], [], [], miles=miles)
        with self.assertRaises(ValueError):
            lab.simulate(self.points, self.pairs[:1], self.catalog)

    def test_two_inventory_sensitivity(self):
        other = [[None]*8, [0, 2000, 1, 2100, 1, 2100, None, None]]
        report = self.run_case(outage=1, comparison=(self.pairs, other))
        self.assertEqual(report["intact_cemetery_comparison"],
                         dict(both=0, osm_only=100, usgs_only=0, neither=0))
        with self.assertRaisesRegex(ValueError, "unaligned"):
            self.run_case(comparison=(self.pairs, other[:1]))

    def test_digest_and_source(self):
        self.assertEqual(lab._registry()["verification"], "P")
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            site.checked(HERE / "test_us_access.py", lab.FILES["BG"][1])
        with self.assertRaisesRegex(ValueError, "L-ODBL"):
            lab.scenario(HERE, "", "cemetery")


def direct(point, catalog, eligible, local):
    """Independent haversine scan without a spatial index or Cartesian projection."""
    code, _, y, x = point
    state = site.STATES[code[:2]]
    y, x = map(math.radians, (y, x))

    def distances():
        for j in eligible:
            row = catalog[j]
            if local and row[2] != state:
                continue
            v, u = map(math.radians, row[5])
            h = math.sin((y-v)/2)**2 + math.cos(v)*math.cos(y)*math.sin((x-u)/2)**2
            m = 2 * net.EARTH_METRES * math.asin(math.sqrt(min(h, 1)))
            yield round(m, 6), row[0], j, round(m)

    result = []
    for _, _, j, d in heapq.nsmallest(2, distances()):
        result.extend((j, d))
    return result + [None] * (4-len(result))



def access_browser(folder, reports):
    from playwright.sync_api import sync_playwright

    profile = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True) / ("fdc-lab-" + uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], []
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1350, "height": 980})
        try:
            page = ctx.pages[0]
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.on("request", lambda req: requests.append(req.url.split(":")[0]))
            page.goto((folder.resolve() / "index.html").as_uri())
            page.click("#access")

            def check(step, report):
                page.locator("#analysisBody").wait_for()
                want = [f"{report[k]:,}" for k in ("within", "beyond", "unassigned", "interstate")]
                want.append(f"{report['after']['mean_m']/net.MILE_METRES:.2f} mi")
                yield step, page.locator("#measures b").all_text_contents(), want

            yield from check("nationwide", reports["nation"])
            yield "county vintage", page.locator("#aCounty option").count(), 3144
            yield "top removal", page.locator("#rank small").first.inner_text(), reports["remove"]["removed"]["id"]
            page.locator("#rank button").first.click()
            yield from check("single removal", reports["remove"])
            yield "newly outside", "538,063 newly outside" in page.inner_text("#delta"), True
            yield "fallback profiles", page.locator("#flow button").count(), len(reports["remove"]["alternatives"])
            page.click("#inspectOutage")
            page.locator("#record h2").wait_for()
            page.get_by_role("button", name="Test removal · Funeral home").click()
            yield from check("profile removal", reports["remove"])
            page.click("#restore")
            yield from check("undo", reports["nation"])
            page.select_option("#aPolicy", "local")
            page.select_option("#aRole", "crematorium")
            yield from check("same-state absent", reports["same"])
            page.select_option("#aPolicy", "all")
            page.select_option("#aState", "36")
            page.select_option("#aCounty", "36001")
            page.select_option("#aMiles", "1")
            page.select_option("#aLevel", "TR")
            page.select_option("#aRole", "cemetery")
            yield from check("tracts", reports["tract"])
            overlap = reports["tract"]["intact_cemetery_comparison"]
            text = page.inner_text("#inventory")
            yield "county inventories", all(f"{n:,}" in text for n in overlap.values()), True
            page.select_option("#aRole", "usgs_cemetery")
            yield from check("government inventory", reports["usgs"])
            yield "consistent inventory labels", page.inner_text("#inventory"), text
            page.click("#residents", position={"x": 160, "y": 100})
            yield "origin drill", "36001" in page.inner_text("#origin"), True
            for width in (1280, 800, 375, 320):
                page.set_viewport_size({"width": width, "height": 810})
                yield f"lab layout {width}", page.evaluate(
                    "document.documentElement.scrollWidth<=innerWidth && "
                    "document.getElementById('lab').scrollWidth<=document.getElementById('lab').clientWidth"), True
            yield "offline lab", requests, ["file"]
            yield "lab exceptions", errors, []
        finally:
            ctx.close()


def live_replay(root, source, pin, folder, chrome):
    class LiveReplay(unittest.TestCase):
        def test_border_ties_antimeridian_and_missing(self):
            points = [["360010001001", 20, 0, 179.9]]
            rows = [mapped(k, "funeral_home", [0, -179.9]) for k in ("d", "c", "b", "a")]
            for row in rows:
                row["state"] = "NJ"
            rows.extend([mapped("own", "funeral_home", [0, 179]),
                         mapped("old", "funeral_home", [0, 179.9], ["lifecycle"]),
                         mapped("border", "funeral_home", [0, 179.9], county=None)])
            pairs, count = lab.connections(points, rows, "funeral_home")
            self.assertEqual(count, 5)
            self.assertEqual(pairs, [[3, 22239, 2, 22239, 4, 100076, None, None]])
            self.assertEqual(lab.connections(points, rows[:4], "funeral_home")[0][0][4:], [None]*4)
            self.assertEqual(lab.connections(points, rows, "cemetery"), ([[None]*8], 0))
            for row in rows[:4]:
                row["lat_lon"] = [0, 179.9]
            self.assertEqual(lab.connections(points, rows, "funeral_home")[0][0][:4], [3, 0, 2, 0])

        def cli(self, step, *args):
            expected = dict(exit=0, rows=1, stderr="")
            output, observed, _ = LOG.run(step, list(map(str, args)), expected, 900)
            self.assertEqual(observed, expected)
            return site.decode(output)

        def verify_graph(self, data):
            catalog = net._unpack(data["catalog"])
            counts = data["meta"]["access"]["eligible"]
            self.assertEqual(counts, dict(funeral_home=5813, cemetery=186786, crematorium=199,
                                          usgs_cemetery=187790))
            for level, size in [("BG", 238437), ("TR", 83848)]:
                group = data["access"][level]
                points = net._unpack(group["points"])
                self.assertEqual(len(points), size)
                self.assertEqual(sum(r[1] for r in points), lab.TOTAL)
                for role in lab.ROLES:
                    eligible = {j for j, row in enumerate(catalog) if row[3] and (
                        row[0].startswith("nsd:") if role == lab.USGS else
                        row[0].startswith("osm:") and not row[7] and role in row[4])}
                    self.assertEqual(len(eligible), counts[role])
                    pairs = net._unpack(group[role])
                    self.assertEqual(len(pairs), size)
                    for point, edge in zip(points, pairs, strict=True):
                        state = site.STATES[point[0][:2]]
                        a, d, b, e, left, x, right, y = edge
                        if not (a in eligible and b in eligible and a != b and 0 <= d <= e):
                            self.fail(f"invalid global pair at {point[0]}")
                        if left is None:
                            self.assertEqual(edge[4:], [None]*4)
                        elif left not in eligible or catalog[left][2] != state or x < d:
                            self.fail(f"invalid state choice at {point[0]}")
                        if right is None:
                            self.assertIsNone(y)
                        elif right not in eligible or catalog[right][2] != state or right == left or y < x:
                            self.fail(f"invalid state backup at {point[0]}")
                    # Compare actual origins against an exhaustive independent scan, including a border case.
                    border = next(i for i, r in enumerate(pairs) if r[0] != r[4])
                    for i in (0, border, len(points)//2, len(points)-1):
                        want = direct(points[i], catalog, eligible, False) + direct(points[i], catalog, eligible, True)
                        self.assertEqual(pairs[i], want)
                    if role == "funeral_home":
                        # Recompute the TX removal without the stored runner-up for every affected origin.
                        removed = next(j for j in eligible if catalog[j][0] == "osm:w:220487817")
                        candidates = eligible - {removed}
                        impact = Counter()
                        for point, edge in zip(points, pairs, strict=True):
                            if edge[0] == removed:
                                replacement = direct(point, catalog, candidates, False)
                                self.assertEqual(replacement[:2], edge[2:4])
                                if edge[1] <= 10*net.MILE_METRES < replacement[1]:
                                    impact["newly_outside"] += point[1]
                        self.assertEqual(impact["newly_outside"], 538063 if level == "BG" else 546915)

        def test_national_access(self):
            receipt = self.cli("national access build", "build", root, source, pin, folder)
            index = receipt["index_sha256"]
            data = net.read(folder, index)
            self.assertEqual(len(data["access"]["counties"]), 3143)
            self.assertEqual(data["meta"]["provenance"]["population"]["verification"], "P")
            self.verify_graph(data)
            args = ("scenario", folder, index)
            area = ("--area", "36001", "--miles", "1", "--level", "TR")
            reports = dict(nation=self.cli("nationwide", *args, "funeral_home"),
                           remove=self.cli("remove", *args, "funeral_home", "--remove", "osm:w:220487817"),
                           same=self.cli("same state", *args, "crematorium", "--same-state"),
                           tract=self.cli("county tract", *args, "cemetery", *area),
                           usgs=self.cli("USGS sensitivity", *args, lab.USGS, *area))
            self.assertEqual(reports["nation"]["within"], 270613384)
            self.assertEqual(reports["nation"]["interstate"], 9782758)
            self.assertEqual(reports["remove"]["exposed"], 1457200)
            self.assertEqual(reports["remove"]["newly_outside"], 538063)
            self.assertEqual(sum(r["residents"] for r in reports["remove"]["alternatives"]), 1457200)
            self.assertEqual(reports["same"]["unassigned"], 14349147)
            self.assertEqual(reports["same"]["interstate"], 0)
            self.assertEqual(reports["tract"]["residents"], 314848)
            overlap = reports["tract"]["intact_cemetery_comparison"]
            self.assertEqual(reports["usgs"]["intact_cemetery_comparison"], overlap)
            self.assertEqual(overlap["both"] + overlap["osm_only"], reports["tract"]["within"])
            self.assertEqual(overlap["both"] + overlap["usgs_only"], reports["usgs"]["within"])
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                lab.scenario(folder, "0"*64, "cemetery")
            with self.assertRaisesRegex(ValueError, "ineligible"):
                lab.scenario(folder, index, "cemetery", remove="location:1")
            if chrome:
                for checks in (browser_check(folder, data["meta"]["summary"], 115), access_browser(folder, reports)):
                    for step, observed, expected in checks:
                        LOG.events.append(dict(step="Chrome " + step, expected=expected, observed=observed))
                        self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(AccessTests)
    if len(sys.argv) == 5 or (len(sys.argv) == 6 and sys.argv[5] == "--chrome"):
        chrome = len(sys.argv) == 6
        suite.addTests(live_replay(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4]), chrome))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-access.jsonl",
                               sources=net.PINS, map_sha256=sys.argv[3], census=lab.FILES, chrome=chrome))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
