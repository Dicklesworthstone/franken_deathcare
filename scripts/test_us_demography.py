"""Portable checks, or pass RUN MAP MAP_SHA256 NEW_DIRECTORY [--chrome] for full logged replay."""
from collections import Counter
import csv
from fractions import Fraction
import os
from pathlib import Path
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_demography as demo
import us_network as net
import us_sites as site
from planning_test_log import CommandLog
from test_us_access import access_browser
from test_us_network import browser_check

LOG = CommandLog(HERE / "us_demography.py")


class DemographyTests(unittest.TestCase):
    def test_age_bands_and_overlap(self):
        row = dict(POPESTIMATE="18", POPEST_MALE="18", POPEST_FEM="0")
        for key in demo.BANDS + ("AGE65PLUS",):
            n = "5" if key == "AGE65PLUS" else "1"
            row.update({key+"_TOT": n, key+"_MALE": n, key+"_FEM": "0"})
        self.assertEqual(demo._age(row), dict(pop=18, age65=5, age75=3, age85=1))
        with self.assertRaisesRegex(ValueError, "age components"):
            demo._age(dict(row, AGE85PLUS_FEM="1"))
        with self.assertRaisesRegex(ValueError, "age total"):
            demo._age(dict(row, AGE65PLUS_TOT="6", AGE65PLUS_MALE="6"))

    def test_period_balance_and_rate(self):
        row = dict(POPESTIMATE2020=980, POPESTIMATE2021=1020, BIRTHS2021=20, DEATHS2021=10,
                   NATURALCHG2021=10, NETMIG2021=32, RESIDUAL2021=-2)
        self.assertEqual(demo._rate(demo._components(row, 2021)), 10)
        with self.assertRaisesRegex(ValueError, "complete"):
            demo._components(row, 2020)
        for key in row:
            with self.assertRaisesRegex(ValueError, "inconsistent"):
                demo._components(dict(row, **{key: row[key]+1}), 2021)

    def test_sharp_bounds(self):
        totals, deaths = dict(a=3, b=10, c=99), dict(a=8, b=23, c=5)
        self.assertEqual(demo._exposure(dict(a=3, b=5, c=0), totals, deaths),
                         dict(lower=8, upper=31, proportional=19.5))
        self.assertEqual(demo._exposure(totals, totals, deaths), dict(lower=36, upper=36, proportional=36))
        self.assertEqual(demo._exposure({}, totals, deaths), dict(lower=0, upper=0, proportional=0))
        for n in (-1, 4):
            with self.assertRaises(ValueError):
                demo._exposure(dict(a=n), totals, deaths)

    def test_profile_scope_and_missing_employers(self):
        def county(n, homes):
            return dict(state="NY", name="test", county_employers={"812210": n}, mapped={"funeral_home": homes})
        controls = {"36001": county(None, 0), "36003": county(1, 0), "36005": county(2, 1)}
        histories = {k: [dict.fromkeys(demo.FIELDS, 50) for _ in demo.YEARS] for k in controls}
        data = dict(counties=net._pack(controls), demography=dict(profiles=histories))
        result = demo.profile(data, gaps=True)
        self.assertEqual([r["fips"] for r in result["top"]], ["36003"])
        self.assertEqual(demo.profile(data, "36001", gaps=True)["annual"], [])
        self.assertEqual(demo.profile(data, "NY")["annual"][-1]["deaths"], 150)
        for key in ("09", "XX", "99999"):
            with self.assertRaises(ValueError):
                demo.profile(data, key)

    def test_vintage_and_storage(self):
        source = demo._provenance()
        self.assertEqual(source["files"]["ages"]["source_id"], "1.09")
        self.assertIsNone(source["files"]["county"]["source_id"])
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            site.checked(HERE/"test_us_demography.py", demo.FILES["nation"][1])
        with self.assertRaisesRegex(ValueError, "external disk"):
            demo.capture(HERE/"ineligible-local-capture")
        with self.assertRaisesRegex(ValueError, "L-ODBL"):
            demo._read(HERE, "")

    def test_reach_conditions(self):
        data = dict(catalog=net._pack([["osm:n:1", "home", "NY", "36001", ["funeral_home"], [1, 1], None, []]]),
                    demography=dict(ct={"BG": {}}, profiles={"36001": [{"deaths": 11}]*5}),
                    access={"BG": dict(points=net._pack([["360010001001", 27, 1, 1]]),
                                       funeral_home=net._pack([[0, 0, None, None, 0, 0, None, None]]))})
        result = demo.reach(data, "funeral_home", remove="osm:n:1", local=True)
        for key in ("no_match", "newly_outside", "exposed"):
            self.assertEqual(result["exposure"][key], dict(lower=11, upper=11, proportional=11))
        for options in (dict(miles=0), dict(miles=float("nan")), dict(level="CO"), dict(year=2020),
                        dict(remove="x")):
            with self.assertRaises(ValueError):
                demo.reach(data, "funeral_home", **options)



def browser(folder, reports):
    from playwright.sync_api import sync_playwright

    profile = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True) / ("pep-browser-"+uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], []
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1400, "height": 1040})
        try:
            page = ctx.pages[0]
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.on("request", lambda req: requests.append(req.url.split(":")[0]))
            page.goto((folder / "index.html").as_uri())
            page.click("#trends")
            yield "annual controls", page.inner_text("#popDeaths"), "3,101,603"
            yield "65 and over", page.inner_text("#popSeniors"), "64,617,088"
            yield "85 and over", page.inner_text("#popOldest"), "7,041,036"
            page.select_option("#popYear", "2021")
            yield "2021 full year", page.inner_text("#popDeaths"), "3,438,423"
            page.locator("#popSeries button").last.click()
            page.select_option("#popScreen", "gap")
            yield "gap screen", page.inner_text("#popDeaths"), f"{reports['gap']['annual'][-1]['deaths']:,}"
            yield "county count", page.locator("#popCounty option").count(), 374
            page.locator("#popRows button").first.click()
            yield "ranked county", page.inner_text("#rankTitle"), "Marion County, FL"
            page.click("#inspectCounty")
            yield "local evidence", page.input_value("#county"), reports["gap"]["top"][0]["fips"]
            page.click("#trends")
            yield "retained locality", page.inner_text("#rankTitle"), "Marion County, FL"
            page.click("#popReset")
            page.select_option("#popState", "09")
            page.select_option("#popMetric", "share")
            yield "planning regions", page.locator("#popCounty option").count(), 10
            yield "CT total", page.inner_text("#popDeaths"), "32,417"
            page.select_option("#popState", "36")
            page.select_option("#popCounty", "36001")
            yield "Albany rate", page.inner_text("#popRate"), "9.499"
            for width in (1080, 790, 375, 320):
                page.set_viewport_size({"width": width, "height": 860})
                yield f"county layout {width}", page.evaluate(
                    "document.documentElement.scrollWidth<=innerWidth && "
                    "document.getElementById('popLab').scrollWidth<=document.getElementById('popLab').clientWidth"), True
            page.set_viewport_size({"width": 1400, "height": 1040})
            page.click("#inspectCounty")
            page.select_option("#source", "location")
            page.fill("#query", "location:1")
            page.locator("#list button", has_text="Albany Rural Cemetery").first.click()
            yield "site context", "3,044" in page.inner_text(".pepSite"), True
            page.click(".pepSite button")
            yield "site to county", page.input_value("#popCounty"), "36001"
            page.click("#popExit")
            page.click("#access")
            page.locator("#rank button").first.click()
            page.click("#reachDetail summary")
            yield "newly outside", page.inner_text("#weight6"), "3,094"
            yield "unrestricted bounds", page.locator("#reachStats small").last.inner_text(), "0 – 35,538"
            page.select_option("#reachYear", "2021")
            yield "year change", page.inner_text("#weight0"), "3,438,423"
            page.select_option("#aLevel", "TR")
            # The offline page disallows string evaluation. Wait for the rendered tract count.
            status = page.locator("#labStatus", has_text="83,848 populated centers")
            status.wait_for()
            yield "populated tracts", status.inner_text().split(" · ")[1], "83,848 populated centers"
            yield "persistent period", page.input_value("#reachYear"), "2021"
            page.select_option("#reachYear", "2025")
            yield "tract sensitivity", page.inner_text("#weight6"), "3,146"
            page.select_option("#aRole", "crematorium")
            page.select_option("#aPolicy", "local")
            page.locator("#analysisBody").wait_for()
            yield "no eligible match", page.inner_text("#weight3"), "140,218"
            yield "offline", requests, ["file"]
            yield "page exceptions", errors, []
        finally:
            ctx.close()



def replay(root, mapping, pin, folder, chrome):
    class LiveReplay(unittest.TestCase):
        def cli(self, name, *args):
            expected = dict(exit=0, rows=1, stderr="")
            raw, observed, _ = LOG.run(name, list(map(str, args)), expected, 900)
            self.assertEqual(observed, expected)
            return site.decode(raw)

        def verify_panel(self, data):
            unit = data["demography"]
            self.assertEqual(set(unit["profiles"]), set(net._unpack(data["counties"])))
            self.assertEqual({k: len(v) for k, v in unit["ct"].items()}, dict(BG=2705, TR=876))
            self.assertEqual(len(set(unit["ct"]["BG"].values())), 9)
            self.assertEqual(len(set(unit["ct"]["TR"].values())), 9)
            with (root/"pep2025"/"co-est2025-alldata.csv").open(encoding="cp1252", newline="") as f:
                rows = list(csv.DictReader(f))
            self.assertEqual(len(rows), 3195)
            annual = Counter()
            for row in rows:
                if row["COUNTY"] == "000":
                    continue
                history = unit["profiles"][row["STATE"]+row["COUNTY"]]
                self.assertEqual(len(history), 5)
                for year, values in enumerate(history, 2021):
                    self.assertEqual(values["deaths"], int(row[f"DEATHS{year}"]))
                    self.assertEqual(values["pop"], int(row[f"POPESTIMATE{year}"]))
                    self.assertTrue(values["pop"] >= values["age65"] >= values["age75"] >= values["age85"] >= 0)
                    annual[year] += values["deaths"]
            self.assertEqual(list(annual.values()), [3438423, 3456354, 3154285, 3093940, 3101603])

        def check_removal(self, data, report):
            # Reconstruct affected shares as exact rationals from raw origin and rounded distance pairs.
            catalog = net._unpack(data["catalog"])
            marker = next(i for i, r in enumerate(catalog) if r[0] == report["remove"])
            group = data["access"][report["level"]]
            ct = data["demography"]["ct"][report["level"]]
            totals, newly = Counter(), Counter()
            for point, pair in zip(net._unpack(group["points"]), net._unpack(group["funeral_home"]), strict=True):
                k = ct.get(point[0], point[0][:5])
                totals[k] += point[1]
                if pair[0] == marker and pair[1] <= 16093 and pair[3] >= 16094:
                    newly[k] += point[1]
            self.assertEqual(len(totals), 3144)
            self.assertEqual(sum(totals.values()), 331449281)
            deaths = {k: h[-1]["deaths"] for k, h in data["demography"]["profiles"].items()}
            expected = sum(Fraction(n*deaths[k], totals[k]) for k, n in newly.items())
            value = report["exposure"]["newly_outside"]
            self.assertAlmostEqual(float(expected), value["proportional"], delta=.000501)
            self.assertEqual(value["upper"], sum(deaths[k] for k in newly))
            self.assertEqual(value["lower"], sum(deaths[k] for k in newly if totals[k] == newly[k]))

        def test_full_replay(self):
            receipt = self.cli("build demographic atlas", "build", root, mapping, pin, folder)
            index = receipt["index_sha256"]
            data = demo._read(folder, index)
            self.assertEqual(data["meta"]["summary"]["observations"], 400073)
            self.verify_panel(data)
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                demo._read(folder, "0"*64)
            gap = self.cli("rank gaps", "profile", folder, index, "--gaps")
            self.assertEqual((gap["counties"], gap["annual"][-1]["deaths"]), (373, 252077))
            self.assertEqual(gap["top"][0]["fips"], "12083")
            self.assertTrue(all(r["cbp_812210"] and not r["mapped_homes"] for r in gap["top"]))
            county = self.cli("Albany county", "profile", folder, index, "--area", "36001")
            self.assertEqual(county["annual"][-1]["rate"], 9.499)
            for level in ("BG", "TR"):
                record = self.cli("outage "+level, "reach", folder, index, "funeral_home", "--level", level,
                                  "--remove", "osm:w:220487817")
                self.check_removal(data, record)
            local = self.cli("state border", "reach", folder, index, "crematorium", "--same-state")
            self.assertEqual(local["exposure"]["no_match"], dict(proportional=140218, lower=140218, upper=140218))
            self.assertEqual(local["exposure"]["crossing"]["upper"], 0)
            ct = self.cli("Connecticut", "reach", folder, index, "cemetery", "--area", "09001", "--miles", "1")
            self.assertEqual(ct["exposure"]["selected"], dict(lower=2453, upper=11432, proportional=7405.337))
            for report in (ct, local, record):
                output = report["exposure"]
                self.assertAlmostEqual(output["selected"]["proportional"],
                                       sum(output[k]["proportional"] for k in ("within", "beyond", "no_match")),
                                       delta=.002)
                for value in output.values():
                    self.assertTrue(value["lower"] <= value["proportional"] <= value["upper"])
            for role in demo.lab.ROLES:
                for level in demo.lab.LEVELS:
                    result = demo.reach(data, role, level=level, year=2021)
                    self.assertEqual(result["exposure"]["selected"]["proportional"], 3438423)
            if chrome:
                def scenario(role, **options):
                    return demo.lab.scenario(folder, index, role, **options)
                reports = dict(gap=gap, nation=scenario("funeral_home"),
                               remove=scenario("funeral_home", remove="osm:w:220487817"),
                               same=scenario("crematorium", local=True),
                               tract=scenario("cemetery", level="TR", area="36001", miles=1),
                               usgs=scenario("usgs_cemetery", level="TR", area="36001", miles=1))
                for checks in (browser_check(folder, data["meta"]["summary"], 115), access_browser(folder, reports),
                               browser(folder, reports)):
                    for step, observed, expected in checks:
                        LOG.events.append(dict(step="Chrome "+step, expected=expected, observed=observed))
                        self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(DemographyTests)
    if len(sys.argv) == 5 or (len(sys.argv) == 6 and sys.argv[5] == "--chrome"):
        chrome = len(sys.argv) == 6
        suite.addTests(replay(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4]), chrome))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-demography.jsonl",
                               sources=net.PINS, map_sha256=sys.argv[3], pep=demo.FILES, chrome=chrome))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
