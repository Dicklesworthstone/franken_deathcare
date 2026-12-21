"""Portable cases or RUN MAP MAP_PIN PLACES PLACES_PIN NEW_OUTPUT [--chrome] for the logged national replay."""
from collections import Counter
import os
from pathlib import Path
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_weather as winter
from test_us_weather import LOG, previous
import us_workforce as labor
from us_workforce import net, site


class WorkforceTests(unittest.TestCase):
    def test_areas_and_vintages(self):
        for key, level, area, kind in [
            ("US000", "18", "US", "national"), ("C1234", "48", None, "metro"),
            ("36000", "58", "NY", "state"), ("36001", "78", "36001", "county"),
            ("09999", "78", None, "unallocated"), ("72001", "78", None, "territory"),
            ("09110", "78", "09110", "county")]:
            self.assertEqual(labor._area(key, level, "2024"), (area, kind))
        self.assertEqual(labor._area("09001", "78", "2023"), ("09001", "former_ct"))
        for key, level, year in [("09001", "78", "2024"), ("09110", "78", "2023"),
                                 ("36001", "18", "2024"), ("36000", "78", "2024"),
                                 ("99001", "78", "2024"), ("36001", "58", "2024")]:
            with self.assertRaises(ValueError):
                labor._area(key, level, year)

    def test_disclosure(self):
        hidden = labor._cell("N", ["3"]+["0"]*6, True)
        self.assertEqual(hidden, dict(status="withheld", establishments=3, jobs=None, payroll=None,
                                      weekly=None, pay=None))
        missing = labor._cell("-", ["0"]*8, False)
        self.assertEqual(missing["months"], [None]*3)
        self.assertIsNone(missing["establishments"])
        self.assertEqual(labor._cell("", ["0"]*8, False)["months"], [0, 0, 0])
        for flag, fields in [("X", ["0"]*7), ("N", ["1"]*7), ("-", ["1"]+["0"]*6),
                             ("", ["0"]*6), ("", ["-1"]*7)]:
            with self.assertRaises(ValueError):
                labor._cell(flag, fields, True)
        with self.assertRaises((ValueError, OSError)):
            labor.capture(HERE)
        with self.assertRaises((ValueError, OSError)):
            labor.load_capture(HERE)

    def test_reconciliation(self):
        cells = {q: labor._cell("", "2 9 10 11 100 0 0 1".split(), False) for q in "1234"}
        cells["A"] = labor._cell("", "2 10 400 0 0 1 40".split(), True)
        self.assertTrue(labor._reconcile(cells))
        for key in ("establishments", "payroll", "jobs"):
            with self.assertRaisesRegex(ValueError, "differs"):
                labor._reconcile(dict(cells, A=dict(cells["A"], **{key: 0})))
        with self.assertRaisesRegex(ValueError, "missing"):
            labor._reconcile({"A": cells["A"]})
        cells["4"] = labor._cell("N", ["2"]+["0"]*7, False)
        self.assertFalse(labor._reconcile(cells))

    def test_no_imputation(self):
        data = dict(demography=dict(profiles={"09110": [], "36001": []}),
                    workforce=net._pack({"812210": {"5": {"09110": {"2025": {
                        q: labor._cell("N", ["2"]+["0"]*(6 if q == "A" else 7), q == "A")
                        for q in "A1234"}}}}}))
        report = labor.profile(data, "09110")
        self.assertEqual(report["history"]["2023"]["A"]["status"], "boundary")
        self.assertEqual(report["history"]["2024"]["A"]["status"], "absent")
        self.assertEqual(report["history"]["2025"]["A"]["status"], "withheld")
        self.assertEqual(report["us_county_disclosure"], {"withheld": 1, "absent": 1})
        self.assertIsNone(report["monthly_extremes"])
        self.assertIsNone(report["change_since"]["2019"]["jobs"])
        self.assertEqual(labor.profile(data, "09001", year="2019")["change_since"], {})
        for args in (("XX",), ("US", "812"), ("US", "812210", "4"), ("US", "812210", "5", "2026")):
            with self.assertRaises(ValueError):
                labor.profile(data, *args)

    def test_inventory_comparison(self):
        counties = {k: dict(state="NY", name=k, places=p, mapped=m)
                    for k, p, m in [("36001", {"ov_extended": 2}, {"cemetery": 1}),
                                    ("36003", {"ov_funeral": 1, "ov_cremation": 1}, {}),
                                    ("36005", {}, {"funeral_home": 2})]}
        profiles = {k: [{"deaths": 5}] for k in counties}
        histories = {k: {"2025": {"A": {"establishments": n}}}
                     for k, n in zip(counties, [1, 3, 0], strict=True)}
        accounts = {code: {"5": histories} for code in labor.INDUSTRIES}
        data = dict(labor_gaps=net._pack(labor._compare(counties, profiles, accounts)),
                    demography=dict(profiles=profiles))
        report = labor.gaps(data, screen="neither")
        self.assertEqual(report["totals"], dict(positive_counties=2, matched=1, deaths=5, all_seven_years=0,
                                                establishment_sum=1))
        self.assertEqual(report["rows"][0]["broader_funeral"], 2)
        self.assertFalse(labor.gaps(data, "812220", screen="neither")["rows"])
        self.assertEqual(labor.gaps(data, "812220", "NY", "unmapped")["rows"][0]["county"], "36003")
        self.assertEqual(labor.gaps(data, area="36005", screen="all")["rows"], [])
        for args in (("812210", "CT", "unknown"), ("000000",), ("812210", "09001")):
            with self.assertRaises(ValueError):
                labor.gaps(data, *args)


def browser(folder):
    from playwright.sync_api import sync_playwright
    profile = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True) / ("fdc-work-"+uuid.uuid4().hex)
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
            page.click("#workforce")
            page.locator("#laborPanels").wait_for()

            def stats():
                return page.locator("#laborStats b").all_text_contents()

            yield "national jobs", stats(), ["102,204", "13,813", "$49,533", "$5,062,420,946"]
            yield "monthly jobs", page.locator("#laborHeat tbody tr:last-child td").last.inner_text(), "103,042"
            yield "quarter wages", "$1,269,542,183" in page.inner_text("#laborQuarters"), True
            yield "state controls", "47 of 51" in page.inner_text("#laborCoverage"), True
            page.click("#laborReview")
            yield "two inventory gap", page.locator("#laborGapRows tbody tr").count(), 32
            yield "resident deaths", "5,365 resident deaths" in page.inner_text("#laborGapCount"), True
            page.select_option("#laborScreen", "unscreened")
            yield "Places gap", page.locator("#laborGapRows tbody tr").count(), 45
            page.select_option("#laborIndustry", "812220")
            yield "cemetery gap", page.locator("#laborGapRows tbody tr").count(), 863
            page.select_option("#laborScreen", "neither")
            yield "zero rows", page.locator("#laborGapRows tbody tr").count(), 0
            page.select_option("#laborIndustry", "812210")
            page.locator("#laborGapRows button").first.click()
            yield "Sutter review", page.input_value("#laborCounty"), "06101"
            yield "Sutter establishment", stats()[1], "1"
            page.select_option("#laborState", "US")
            page.select_option("#laborRank", "down")
            first = page.locator("#laborPeers button").first
            yield "largest decline", first.inner_text(), "NY"
            first.click()
            yield "NY jobs", stats()[0], "4,267"
            page.select_option("#laborCounty", "36001")
            yield "Albany", stats(), ["80", "18", "$47,603", "$3,812,214"]
            yield "benchmarks", page.locator("#laborCompare tbody tr").count(), 3
            page.select_option("#laborState", "AL")
            page.select_option("#laborCounty", "01001")
            yield "withheld", stats()[::2], ["Withheld", "Withheld"]
            page.select_option("#laborState", "CT")
            page.select_option("#laborCounty", "09001")
            yield "former CT", stats()[0], "Other geography"
            page.locator("#laborAnnual button").first.click()
            yield "historical CT", stats()[0], "226"
            page.select_option("#laborCounty", "09110")
            yield "new CT", stats()[0], "Other geography"
            page.select_option("#laborYear", "2025")
            yield "planning region", stats()[0], "362"
            page.select_option("#laborState", "US")
            page.select_option("#laborIndustry", "812220")
            page.select_option("#laborOwner", "3")
            yield "local government", stats()[0], "2,525"
            page.select_option("#laborOwner", "2")
            yield "partial disclosure", stats()[:2], ["Withheld", "8"]
            page.select_option("#laborIndustry", "812210")
            page.select_option("#laborOwner", "1")
            yield "absent", stats()[0], "No row"
            page.click("#laborExit")
            page.click("#clear")
            page.fill("#query", "location:1")
            page.select_option("#source", "location")
            page.locator("#list button", has_text="Albany Rural Cemetery").first.click()
            page.locator("#record button", has_text="Explore county workforce").click()
            yield "site industry", page.input_value("#laborIndustry"), "812220"
            yield "site county", stats()[:2], ["67", "4"]
            for width in (320, 768, 1450):
                page.set_viewport_size({"width": width, "height": 820})
                yield str(width)+" layout", page.evaluate("""() => {
                    const d = document.getElementById("labor");
                    return d.scrollWidth <= d.clientWidth && document.documentElement.scrollWidth <= innerWidth;
                }"""), True
            page.click("#laborSites")
            yield "county navigation", page.input_value("#county"), "36001"
            yield "workforce errors", errors, []
            yield "workforce offline", sorted(set(requests)), ["file"]
        finally:
            ctx.close()


def replay(folder, chrome):
    class LiveReplay(unittest.TestCase):
        def test_history_and_disclosure(self):
            key = site.digest((folder/"index.json").read_bytes())
            data = labor._read(folder, key)
            source = data["meta"]["provenance"]["workforce"]
            self.assertEqual((source["rows"], source["series_years"], source["fully_disclosed"]),
                             (197865, 33425, 8966))
            self.assertEqual(source["disclosure"], dict(published=49303, withheld=117228, unavailable=594))
            self.assertEqual(sum(f["size"] for f in source["files"].values()), 28059995)
            self.assertEqual(len(source["files"]), 70)
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                labor._read(folder, "0"*64)
            accounts = net._unpack(data["workforce"])
            counted = Counter()
            full = 0
            for owners in accounts.values():
                for areas in owners.values():
                    for history in areas.values():
                        for cells in history.values():
                            full += labor._reconcile(cells)
                            for q, cell in cells.items():
                                counted[cell["status"]] += 1
                                if cell["status"] != "published":
                                    self.assertIsNone(cell["payroll"])
                                    self.assertEqual(cell.get("jobs") if q == "A" else cell["months"],
                                                     None if q == "A" else [None]*3)
            self.assertEqual(full, source["fully_disclosed"])
            self.assertEqual(counted, source["disclosure"])
            runner = previous.CommandLog(HERE/"us_workforce.py")
            runner.events = LOG.events

            def cli(label, *args, command="profile"):
                expected = dict(exit=0, rows=1, stderr="")
                raw, observed, _ = runner.run(label, [command, str(folder), key, *args], expected, 300)
                self.assertEqual(observed, expected)
                r = site.decode(raw)
                self.assertEqual(r["network_sha256"], key)
                self.assertEqual(r["source"], source)
                return r

            us = cli("US funeral jobs")
            self.assertEqual(us["monthly_extremes"], dict(peak=dict(jobs=103042, months=[12]),
                                                          low=dict(jobs=100941, months=[9])))
            self.assertEqual(us["change_since"]["2019"]["jobs"], -3745)
            self.assertEqual(us["us_county_disclosure"], dict(published=489, withheld=2178, absent=477))
            albany = cli("Albany cemeteries", "--area", "36001", "--industry", "812220")
            self.assertEqual(albany["history"]["2025"]["A"]["jobs"], 67)
            self.assertEqual(albany["benchmarks"]["NY"]["jobs"], 3158)
            self.assertEqual(albany["benchmarks"]["US"]["jobs"], 31578)
            self.assertEqual(albany["us_county_disclosure"], dict(published=322, withheld=1074, absent=1748))
            ct = cli("Former CT", "--area", "09001", "--year", "2019")
            self.assertEqual(ct["history"]["2019"]["A"]["jobs"], 226)
            self.assertEqual(ct["history"]["2024"]["A"]["status"], "boundary")
            self.assertEqual(sum(ct["us_county_disclosure"].values()), 3143)
            gaps = cli("Missing funeral markers", "--screen", "neither", command="gaps")
            self.assertEqual(gaps["totals"], dict(positive_counties=2656, matched=32, deaths=5365,
                                                  all_seven_years=29, establishment_sum=36))
            self.assertEqual(gaps["rows"][0]["county"], "06101")
            self.assertEqual(gaps["rows"][0]["broader_funeral"], 6)
            cem = cli("Missing cemetery listings", "--industry", "812220", command="gaps")
            self.assertEqual(cem["totals"], dict(positive_counties=1387, matched=863, deaths=703099,
                                                 all_seven_years=784, establishment_sum=1638))
            self.assertTrue(all(r["mapped"] for r in cem["rows"]))
            counties = net._unpack(data["counties"])
            for industry in labor.INDUSTRIES:
                rows = labor.gaps(data, industry, screen="all")["rows"]
                self.assertEqual({r["county"] for r in rows}, {
                    k for k, series in accounts[industry]["5"].items()
                    if k in counties and series.get("2025", {}).get("A", {}).get("establishments")})
                for row in rows:
                    c = counties[row["county"]]
                    roles = ["ov_funeral"] if industry == "812210" else ["ov_cemetery", "ov_cremation"]
                    self.assertEqual(row["screened"], sum(c["places"].get(k, 0) for k in roles))
                    self.assertEqual(row["deaths"], data["demography"]["profiles"][row["county"]][-1]["deaths"])
            if chrome:
                for step, observed, expected in browser(folder):
                    LOG.events.append(dict(step="Chrome "+step, expected=expected, observed=observed))
                    self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(WorkforceTests)
    if len(sys.argv) == 7 or (len(sys.argv) == 8 and sys.argv[7] == "--chrome"):
        chrome = len(sys.argv) == 8
        root, mapping, map_pin, source, pin, target = sys.argv[1:7]
        previous.LOG = LOG
        suite.addTests(previous.spatial_tests())
        suite.addTests(previous.replay(Path(root), (Path(mapping), map_pin), (Path(source), pin), Path(target),
                                       chrome, builder="us_workforce"))
        suite.addTests(winter.replay(Path(target), chrome))
        suite.addTests(replay(Path(target), chrome))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-workforce.jsonl",
                               workforce=labor.CAPTURE, places_sha256=pin, map_sha256=map_pin, chrome=chrome))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
