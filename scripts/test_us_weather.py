"""Portable cases or RUN MAP MAP_PIN PLACES PLACES_PIN NEW_OUTPUT [--chrome] for the logged national replay."""
from collections import Counter
import math
import os
from pathlib import Path
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_places as previous
import us_weather as wx
from us_weather import lab, net, site

LOG = previous.CommandLog(HERE / "us_weather.py")
STATION = b"USW00014735  42.7472  -73.7992   85.3 NY ALBANY INTL AP"


def daily(i, element="TMAX", value="0", measurement="", quality=""):
    stamp = wx.DATES[i].replace("-", "")
    return f"USW00014735,{stamp},{element},{value},{measurement},{quality},W,\n".encode()


class WeatherTests(unittest.TestCase):
    def test_fixed_width_and_quality(self):
        stations = wx._stations([STATION, STATION.replace(b" NY ", b" PR "), b"CA"])
        self.assertEqual(stations, {b"USW00014735": ["USW00014735", "ALBANY INTL AP", "NY", 42.7472,
                                                      -73.7992, 85.3]})
        rows = [daily(i, element) for i in range(59) for element in wx.ELEMENTS]
        rows.extend([daily(59, quality="D"), daily(60, value="-9999"), daily(61, "PRCP"),
                     daily(90), daily(303, "SNWD")])
        sources, _ = wx._daily(rows, stations)
        self.assertEqual(sources, {"TMAX": [], "SNWD": []})
        sources, meta = wx._daily(rows+[daily(304, "SNWD", "0", "T"), daily(364, "TMAX", "-21", "H")], stations)
        highs, depths = [sources[k][0] for k in wx.ELEMENTS]
        self.assertEqual(highs[-2], 60)
        self.assertEqual(highs[-1][58:61], [0, None, None])
        self.assertEqual(highs[-1][-1], -21)
        self.assertEqual(depths[-1][303:305], [0, "T"])
        self.assertEqual(meta["elements"]["TMAX"], dict(accepted=61, hourly_max=1, quality_flag=1,
                                                        missing=1, qualified=1, reporting=1))
        self.assertEqual(meta["elements"]["SNWD"]["trace"], 1)

    def test_invalid_source(self):
        for rows in ([STATION]*2, [STATION.replace(b"42.7472", b"91.0000")]):
            with self.assertRaises(ValueError):
                wx._stations(rows)
        for rows in ([daily(0, quality="D"), daily(0)], [daily(0, "SNWD", "1", "T")],
                     [daily(0, "SNWD", "-1")], [daily(0, measurement="X")],
                     [daily(0).replace(b"20250101", b"20250229")]):
            with self.assertRaises(ValueError):
                wx._daily(rows, wx._stations([STATION]))
        with self.assertRaises((ValueError, OSError)):
            wx.observations(HERE)
        with self.assertRaises((ValueError, OSError)):
            wx.capture(HERE)

    def test_incomplete_and_broken_runs(self):
        for highs, expected in (([-3, 0, -1], True), ([-1, None, 3], False),
                                ([None, 0, 0], None), ([0, -1], None), ([1], False)):
            self.assertIs(wx.signal(highs, wx.Experiment(wx.DATES[len(highs)-1])), expected)
        rule = wx.Experiment(wx.DATES[0], element="SNWD", threshold=150)
        for depth, expected in ((None, None), ("T", False), (0, False), (149, False), (150, True)):
            self.assertIs(wx.signal([depth], rule), expected)

    def test_experiment_bounds(self):
        for changes in (dict(day="2024-12-31"), dict(day="2025-02-29"), dict(role="ov_cluster"),
                        dict(level="CO"), dict(threshold=True), dict(threshold=2), dict(element="SNWD"),
                        dict(element="PRCP"), dict(miles=0), dict(miles=501), dict(miles=math.nan)):
            with self.assertRaises(ValueError):
                wx.Experiment(**dict({"day": wx.DATES[0]}, **changes))
        self.assertEqual(len(wx.ROLES), 8)

    def test_extra_distance_is_population_weighted(self):
        self.assertIsNone(wx._quantiles(Counter()))
        self.assertEqual(wx._quantiles(Counter({50: 9, 700: 1, 0: 89, 31: 1})),
                         dict(p50=0, p90=31, p99=50))


def exhaustive(test, data, report):
    """Rebuild a NY cold shock with all-pairs distances and raw daily observations, without stored pairs."""
    settings = report["settings"]
    test.assertEqual((settings["day"], settings["threshold"], settings["area"]), ("2025-01-22", 5, "NY"))
    catalog, links, stations = wx._layers(data)
    choices = []
    for i, r in enumerate(catalog):
        if (not r[0].startswith("ov:") or not r[3] or "ov_cremation" not in r[4] or r[7]
                or settings["local"] and r[2] != "NY"):
            continue
        station = links[i][0]
        values = stations["TMAX"][station][-1][17:22] if station is not None else [None]
        gone = all(v is not None and v <= 0 for v in values)
        choices.append((r[0], r[2], *map(math.radians, r[5]), gone))
    outside, gains, base, people = Counter(), Counter(), Counter(), Counter()
    displaced = crossing = past_second = 0
    for code, n, lat, lon in net._unpack(data["access"][settings["level"]]["points"]):
        if code[:2] != "36":
            continue
        people[code[:5]] += n
        y, x = map(math.radians, (lat, lon))
        def rank(choice):
            key, state, phi, lam, gone = choice
            a = math.sin((y-phi)/2)**2 + math.cos(y)*math.cos(phi)*math.sin((x-lam)/2)**2
            d = 2*net.EARTH_METRES*math.atan2(math.sqrt(a), math.sqrt(1-a))
            return round(d, 6), key, round(d), state, gone
        ranked = sorted(map(rank, choices))
        _, first, before, _, lost = ranked[0]
        _, dest, after, state, _ = next(v for v in ranked if not v[-1])
        base[first] += n
        if state != "NY":
            crossing += n
        if lost:
            gains[dest] += n
            displaced += n
            if dest != ranked[1][1]:
                past_second += n
        if before <= 10*net.MILE_METRES < after:
            outside[code[:5]] += n
    test.assertGreater(past_second, 0)
    test.assertEqual(report["residents_by_county"], outside)
    for key, n in dict(residents=people.total(), reassigned=gains.total(), displaced=displaced,
                       lost=0, crossing_after=crossing, beyond_backup=past_second).items():
        test.assertEqual(report["totals"][key], n, key)
    test.assertEqual([(r["id"], r["before"], r["gained"]) for r in report["receiving"]],
                     [(k, base[k], gains[k]) for k in sorted(gains, key=lambda k: (-gains[k], k))[:20]])
    deaths = {k: data["demography"]["profiles"][k][-1]["deaths"] for k in outside}
    test.assertEqual(report["deaths_2025"], dict(
        lower=sum(v for k, v in deaths.items() if outside[k] == people[k]), upper=sum(deaths.values()),
        proportional=round(math.fsum(deaths[k]*n/people[k] for k, n in outside.items()), 3)))


def winter_browser(folder, reports):
    from playwright.sync_api import sync_playwright
    profile = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True) / ("fdc-ice-"+uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], []
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1430, "height": 1100})
        try:
            page = ctx.pages[0]
            page.set_default_timeout(30000)
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.on("request", lambda r: requests.append(r.url.split(":")[0]))
            page.goto((folder / "index.html").as_uri())
            page.locator("#coverage:enabled").wait_for()
            page.click("#winter")

            def compare(name):
                page.locator("#iceBody").wait_for()
                r = reports[name]
                totals = r["totals"]
                keys = ("newly_outside", "reassigned", "within_after", "lost", "crossing_after")
                yield name+" totals", page.locator("#iceMetrics b").all_text_contents(), [
                    f"{totals[k]:,}" for k in keys]
                yield name+" uncertainty", page.inner_text("#iceUnknown").split()[0], f"{totals['reassigned_to_unknown']:,}"
                status = page.inner_text("#iceStatus")
                yield name+" excluded", f"{r['national']['unknown']:,} unknown · {r['removed']:,} removed" in status, True
                yield name+" deep losses", f"{totals['beyond_backup']:,} past first backup" in page.inner_text(
                    "#iceMetrics"), True
                w = r["deaths_2025"]
                yield name+" bounds", f"{w['lower']:,} – {w['upper']:,}" in page.inner_text("#iceNote"), True
                if r["extra_metres"]:
                    v = r["extra_metres"]["p90"]/net.MILE_METRES
                    yield name+" p90", f"90th {v:.2f} mi" in page.inner_text("#iceSpill"), True
                page.click("#iceLosses")
                first = page.locator("#iceRows button").first
                outside = r["residents_by_county"]
                if outside:
                    yield name+" first county", first.get_attribute("title"), min(outside, key=lambda k: (-outside[k], k))
                page.click("#iceReceivers")
                rows = page.locator("#iceRows tr")
                yield name+" gains", rows.evaluate_all(
                    "rows=>rows.slice(0,20).map(r=>[r.querySelector('button').title,r.cells[1].textContent])"), [
                        [v["id"], f"{v['gained']:,}"] for v in r["receiving"]]
                if r["receiving"]:
                    top = r["receiving"][0]
                    yield name+" first receiver", rows.first.locator("small").inner_text(), (
                        f"{top['before']:,} → {top['after']:,} residents" +
                        (" · weather unknown" if top["weather_unknown"] else ""))

            yield from compare("cold")
            yield "monthly peaks", page.locator("#iceDays button").count(), 12
            page.locator("#iceDays button").first.click()
            page.locator("#iceBody").wait_for()
            yield "January peak", page.inner_text("#iceDay"), "2025-01-23 · 9,364 triggered"
            page.fill("#iceDate", "2025-01-22")
            page.select_option("#iceMissing", "drop")
            yield from compare("withheld")
            page.select_option("#iceMissing", "keep")
            page.select_option("#iceRule", "T5")
            page.select_option("#iceRole", "ov_cremation")
            page.select_option("#iceArea", "NY")
            yield from compare("BG")
            page.select_option("#iceLevel", "TR")
            page.select_option("#iceBorder", "local")
            yield from compare("TR")
            page.select_option("#iceRole", "cemetery")
            page.select_option("#iceRule", "S150")
            yield from compare("snow")
            page.click("#iceAffected")
            yield "removed destinations", page.locator("#iceRows button").count(), 25
            page.click("#iceMap")
            yield "map inspection", page.locator("#iceDetail button").count(), 2
            for width in (1280, 780, 375, 320):
                page.set_viewport_size({"width": width, "height": 820})
                yield f"winter width {width}", page.evaluate(
                    "document.documentElement.scrollWidth<=innerWidth && "
                    "document.getElementById('ice').scrollWidth<=document.getElementById('ice').clientWidth"), True
            page.set_viewport_size({"width": 1350, "height": 1000})
            page.locator("#iceRows button").first.click()
            page.locator("#record .iceSite summary").click()
            page.locator("#record .iceSite button").click()
            yield "site to local simulation", len(page.input_value("#iceArea")), 5
            page.click("#iceExit")
            page.click("#clear")
            page.fill("#query", "location:1")
            page.select_option("#source", "location")
            page.locator("#list button", has_text="Albany Rural Cemetery").first.click()
            page.locator(".iceSite summary").click()
            page.locator(".iceSite .calendar").first.wait_for()
            yield "two daily histories", page.locator(".iceSite .calendar span").count(), 730
            for selector, value in (("first", "-7.7°C"), ("last", "Missing")):
                grid = getattr(page.locator(".iceSite .calendar"), selector)
                yield "Albany "+selector, grid.locator("span").nth(21).get_attribute("title"), "2025-01-22 · "+value
            yield "weather offline", requests, ["file"]
            yield "weather exceptions", errors, []
        finally:
            ctx.close()


def replay(folder, chrome):
    class LiveReplay(unittest.TestCase):
        def test_station_distances_and_routing(self):
            vectors = lab._vectors([(0, 0), (0, 10), (0, 179.99)])
            stations = [[key, "", "", 0, x] for key, x in [("b", 0), ("a", 0), ("c", -179.99)]]
            self.assertEqual(list(wx._nearest(vectors, stations)), [[1, 0], [None, None], [2, 2224]])
            radius = math.degrees(50000/net.EARTH_METRES)
            near = lab._vectors([(0, radius-.000001), (0, radius+.000001)])
            self.assertEqual(list(wx._nearest(near, stations[:1])), [[0, 50000], [None, None]])
            targets = [["b", "", "NY", "", [], [0, 1]], ["a", "", "NY", "", [], [0, 1]]]
            origins = [["36001", 3, 0, 0], ["01001", 4, 0, 0]]
            result = wx._reassign(targets, [0, 1], [0, 1], origins, True)
            self.assertEqual(result[1], [None, None])
            self.assertEqual(result[0][0], 1)
            self.assertEqual(wx._reassign(targets, [], [1], origins, False), {1: [None, None]})
            self.assertEqual(wx._reassign(targets, [], [], origins, False), {})

        def test_winter(self):
            key = site.digest((folder / "index.json").read_bytes())
            data = wx._read(folder, key)
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                wx._read(folder, "0"*64)
            with self.assertRaisesRegex(ValueError, "no clear marker"):
                wx.history(data, "location:0")
            with self.assertRaisesRegex(ValueError, "invalid origin area"):
                wx.stress(data, wx.Experiment(wx.DATES[0], area="99999"))

            def cli(name, command, *args):
                expected = dict(exit=0, rows=1, stderr="")
                raw, observed, _ = LOG.run(name, [command, str(folder), key, *args], expected, 300)
                self.assertEqual(expected, observed)
                report = site.decode(raw)
                self.assertEqual(report["network_sha256"], key)
                self.assertEqual(report["source"], data["meta"]["provenance"]["weather"])
                return report

            history = cli("Albany station history", "history", "location:1")
            meta = history["source"]
            self.assertEqual((meta["rows"], meta["markers"]), (36431093, 426719))
            for kind, counts in {"TMAX": (2603573, 4371, 7427, 425596), "SNWD": (2525876, 1366, 7693, 413354)}.items():
                row = meta["elements"][kind]
                self.assertEqual(tuple(row[k] for k in ("accepted", "quality_flag", "qualified", "linked")), counts)
            day = "2025-01-22"
            for kind, expected in {"TMAX": ("USW00014735", 6881, 365, -77),
                                   "SNWD": ("USC00308600", 6264, 269, None)}.items():
                row = history["series"][kind]
                self.assertEqual(list(row["values"]), wx.DATES)
                self.assertEqual((row["station"], row["distance_m"], row["observed_days"], row["values"][day]), expected)
            reports = {}
            def stress(name, *args, date=day):
                r = reports[name] = cli(name, "stress", date, *args)
                t = r["totals"]
                self.assertEqual(t["within_before"]-t["within_after"], t["newly_outside"])
                self.assertEqual(sum(r["residents_by_county"].values()), t["newly_outside"])
                self.assertEqual(t["lost"]+t["reassigned"], t["displaced"])
                self.assertEqual(t["unmatched_after"]-t["unmatched_before"], t["lost"])
                self.assertTrue(all(v["before"]+v["gained"] == v["after"] for v in r["receiving"]))
                return r
            cold = stress("cold")
            self.assertEqual(cold["national"], dict(clear=9715, triggered=9026, unknown=985))
            self.assertEqual(cold["extra_metres"], dict(p50=19397, p90=67679, p99=126925))
            self.assertEqual(cold["totals"]["newly_outside"], 73381892)
            self.assertEqual(cold["totals"]["reassigned_to_unknown"], 54570297)
            self.assertTrue(cold["receiving"][0]["weather_unknown"])
            withheld = stress("withheld", "--withhold-unknown")
            self.assertEqual(withheld["totals"]["newly_outside"], 88190442)
            self.assertEqual(withheld["totals"]["reassigned_to_unknown"], 0)
            early = stress("January edge", "--role", "ov_extended", "--level", "TR", "--same-state",
                           "--withhold-unknown", date="2025-01-01")
            self.assertEqual(early["national"]["triggered"], 0)
            self.assertEqual(early["totals"]["lost"], 779094)
            for level in lab.LEVELS:
                opts = ["--same-state"] if level == "TR" else []
                r = stress(level, "--level", level, "--role", "ov_cremation", "--area", "NY", "--cold-days", "5", *opts)
                exhaustive(self, data, r)
            snow = stress("snow", "--level", "TR", "--role", "cemetery", "--area", "NY", "--snow-mm", "150", "--same-state")
            self.assertEqual(snow["totals"]["newly_outside"], 502400)
            if chrome:
                for step, observed, expected in winter_browser(folder, reports):
                    LOG.events.append(dict(step="Chrome "+step, expected=expected, observed=observed))
                    self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(WeatherTests)
    if len(sys.argv) == 7 or (len(sys.argv) == 8 and sys.argv[7] == "--chrome"):
        chrome = len(sys.argv) == 8
        root, mapping, map_pin, source, pin, target = sys.argv[1:7]
        previous.LOG = LOG
        suite.addTests(previous.spatial_tests())
        suite.addTests(previous.replay(Path(root), (Path(mapping), map_pin), (Path(source), pin), Path(target),
                                       chrome, builder="us_weather"))
        suite.addTests(replay(Path(target), chrome))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-weather.jsonl",
                               weather=wx.VERSION, places_sha256=pin, map_sha256=map_pin, chrome=chrome))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
