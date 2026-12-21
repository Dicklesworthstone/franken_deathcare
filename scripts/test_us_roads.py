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
        for exclusion in (None, 1):
            intact, *_ = roads._account(rule, catalog, origins, choices, exclusion, None)
            self.assertEqual([intact[k] for k in intact if k.startswith("lost")], [0]*5)
            self.assertEqual(intact["exposed"], 6)
        for invalid in ([1, 800, None, None], [0, 800, 1, 900]):
            with self.assertRaisesRegex(ValueError, "impossible road alternative"):
                roads._account(rule, catalog, origins, choices[:2]+[invalid]+choices[3:], None, None)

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
                for key, phrase in (("within_1000", " residents"), ("within_250", " remain"),
                                    ("changed_within", " who switch"), ("lost_origin", " lose coverage"),
                                    ("lost_destination", " lose it")):
                    yield name+" "+key, f"{s[key]:,}"+phrase in page.locator("#roadCompare").text_content(), True
                yield name+" first county", page.locator("#roadRanks tbody tr").first.locator("td").nth(1).inner_text(), (
                    f"{report['counties'][report['top_counties'][0]]['detour']:,}")
                death = report["exposure"]["detour"]
                yield name+" death bounds", (f"{death['lower']:,} to {death['upper']:,} possible."
                                             in page.inner_text("#roadDeaths")), True

            for role in roads.ROLES:
                if page.input_value("#roadRole") != role:
                    change("Role", role)
                yield from compare(role)
            change("Role", roads.ROLES[0])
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
            self.assertEqual(header["graph_source"]["sha256"], roads.graph.osm.PBF_SHA256)
            self.assertEqual(header["graph_sha256"], roads.graph.CAPTURE)
            self.assertEqual(header["stats"]["projected_metres"], 9273814366)
            self.assertEqual(header["policy"], roads.graph.POLICY)
            self.assertIn("routing", data["meta"]["provenance"]["uses"]["roads"])
            self.assertIn("roads", data)
            self.assertEqual(set(header["files"]), {"connections", *roads.ROLES})
            self.assertEqual(set(data["roads"]), set(header["files"]))
            for name, block in data["roads"].items():
                self.assertEqual(site.digest(site.encoded(block)), header["files"][name])
            with self.assertRaisesRegex(ValueError, "manifest mismatch"):
                roads._verify_attachments(dict(header, graph_sha256=wrong.hex()), data["roads"])
            with self.assertRaisesRegex(ValueError, "inventory mismatch"):
                roads._verify_attachments(header, {k: v for k, v in data["roads"].items() if k != "cemetery"})
            with self.assertRaisesRegex(ValueError, "payload mismatch"):
                roads._verify_attachments(header, dict(data["roads"], ov_funeral=data["roads"]["ov_extended"]))
            with self.assertRaisesRegex(ValueError, "unknown area"):
                roads.analyze(data, roads.Rule(area="00000"))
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
                for metric in roads.METRICS:
                    self.assertEqual(totals[metric], sum(r[metric] for r in report["counties"].values()))
                caps = report["approach_comparison"]
                self.assertEqual(caps["totals"][f"within_{report['settings']['cap']}"], totals["within"])
                for k, v in caps["totals"].items():
                    self.assertEqual(v, sum(row[k] for row in caps["counties"].values()))
                for deaths in report["exposure"].values():
                    self.assertLessEqual(deaths["lower"], deaths["proportional"])
                    self.assertLessEqual(deaths["proportional"], deaths["upper"])
                curve = [report["within_by_miles"][str(m)] for m in roads.SWEEP]
                self.assertEqual(curve, sorted(curve))
                return report

            for role in roads.ROLES:
                report = cli(role, role)
                totals = report["totals"]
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
            tight = cli("tight", "--cap", "250")
            self.assertEqual(tight["approach_comparison"], default["approach_comparison"])
            self.assertEqual(tight["totals"]["direct"], default["totals"]["direct"])
            self.assertLess(tight["totals"]["within"], default["totals"]["within"])
            self.assertGreater(default["totals"]["isolated"], 0)
            self.assertGreater(default["totals"]["direction"], 0)
            self.assertGreater(default["totals"]["no_origin"], 0)
            self.assertGreater(default["totals"]["changed_within"], 0)
            self.assertGreater(default["totals"]["exposed"], 0)
            selected = default["examples"][0]
            example = cli("example", "--origin", selected)["origin"]
            self.assertEqual(example["code"], selected)
            self.assertGreater(len(example["example"]["line"]), 1)
            self.assertGreater(example["extra_m"], 0)
            self.assertGreaterEqual(example["destinations_ignoring_directions"], 1)
            self.assertAlmostEqual(example["road"]["metres"], example["example"]["road_m"]+
                                   example["approach"]["metres"]+example["road"]["approach"]["metres"], delta=1.002)
            first = default["top_losses"][0]
            loss = cli("loss", "--remove", first["id"])
            self.assertEqual(loss["totals"]["lost"], first["lost"])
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
            tracts = cli("tracts", "--level", "TR")
            self.assertEqual(tracts["totals"]["centers"], 83848)
            self.assertEqual(tracts["totals"]["residents"], 331449281)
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
