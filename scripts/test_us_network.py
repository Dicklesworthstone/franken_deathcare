"""For live replay pass RUN MAP MAP_SHA256 NEW_DIRECTORY [--chrome]."""
from collections import Counter
import os
from pathlib import Path
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_network as net
import us_sites as site
from planning_test_log import CommandLog

LOG = CommandLog(HERE / "us_network.py")


def mapped(key, role, point, flags=(), county="36001"):
    return dict(id=key, kind="osm", state="NY", roles=[role], fields={}, name="North Lawn", review=list(flags),
                lat_lon=point, geography="interior" if county else "boundary", county_fips=county,
                geometry="point", polygons=None)


class NetworkTests(unittest.TestCase):
    def test_packed_rows_and_unknown_fields(self):
        row = net._map_row(dict(id="w:45", fields={"addr:street": "Hill Road", "addr:state": "New York"},
                                roles=["funeral_home"], review=["lifecycle"], lat_lon=None, geography="unlocated"))
        self.assertIsNone(row["state"])
        self.assertEqual(row["address"], "Hill Road")
        self.assertEqual(row["id"], "osm:w:45")
        summary = net._summary(row)
        self.assertIsNone(summary[1])
        self.assertIsNone(summary[6])
        self.assertEqual(summary[7], ["lifecycle", "unlocated"])
        packed = net._pack([summary, "</script>"])
        self.assertNotIn("<", packed)
        self.assertEqual(net._unpack(packed), [summary, "</script>"])
        self.assertEqual(packed, net._pack([summary, "</script>"]))

    def test_county_gaps_and_evidence_units(self):
        controls = {code: dict(county_employers={"812210": n}) for code, n in
                    [("36001", 5), ("36003", 2), ("36005", None), ("36007", 0)]}
        rows = [mapped("a", "funeral_home", [1, 2]), mapped("b", "cemetery", [1, 2]),
                mapped("c", "funeral_home", [3, 2], county=None)]
        rows[0]["roles"].append("crematorium")
        rows[0]["name"] = None
        counts = net._coverage(rows, controls)
        self.assertEqual(counts["sources"]["osm"], 3)
        self.assertEqual(counts["mapped_roles"], {"funeral_home": 1, "crematorium": 1, "cemetery": 1})
        self.assertEqual(counts["named_roles"], {"cemetery": 1})
        self.assertEqual(counts["positive_cbp_no_mapped_home"], 1)
        self.assertEqual(counts["states_with_homes"], 1)
        self.assertEqual(counts["geometry_by_role"]["crematorium"], {"point": 1})
        self.assertEqual(controls["36001"]["named_map_roles"], {"cemetery": 1})
        self.assertEqual(counts["geography_by_source"]["osm"], {"interior": 2, "boundary": 1})

    def test_identifier_and_query(self):
        self.assertEqual(net._gnis(" 002326 "), "2326")
        for bad in [None, "0", "2,326", "34/2", "٣٤"]:
            self.assertIsNone(net._gnis(bad))
        for criteria in [{}, dict(name="!"), dict(state="ZZ", identifier="test"), dict(name="A", identifier="B")]:
            with self.assertRaisesRegex(ValueError, "query"):
                list(net.find(HERE, "", **criteria))
        with self.assertRaisesRegex(ValueError, "L-ODBL"):
            net.read(HERE, "")

    def test_address_scope(self):
        def keys(city, address):
            return list(net._addresses(dict(kind="osm", state="CT", city=city, address=address)))
        self.assertEqual(keys("North Haven", "12 South Main St."), keys("North Haven", "12 SOUTH MAIN STREET"))
        for city, address in [("", "12 Main St"), ("City", "Post Office Box 1"), ("City", "Main St"),
                              ("City", "0 Main St"), ("City", None)]:
            self.assertFalse(keys(city, address))
        reference = keys("Town", "12 Main St")
        for city, address in [("Town", "12 Main St Unit 2"), ("Town", "12 North Main St"),
                              ("Town", "13 Main St"), ("Other", "12 Main St")]:
            self.assertNotEqual(reference, keys(city, address))

    def test_address_state_conflicts(self):
        states = ["NY", " new york ", "Alabama", "Ontario", "PR", ""]
        rows = [net._map_row(dict(id=f"n:{i}", fields={"addr:state": value}, lat_lon=[1, 1]))
                for i, value in enumerate(states)]
        net._map_states(rows)
        self.assertEqual([row["state"] for row in rows], ["NY", "NY", "AL", net.UNKNOWN, net.UNKNOWN, None])
        shape = ("01001", "A", (0, 0, 2, 2), [[(0, 0), (2, 0), (2, 2), (0, 2), (0, 0)]])
        net.geo.locate(rows, [shape], infer_missing_state=True)
        self.assertEqual([row["county_fips"] for row in rows], [None, None, "01001", None, None, "01001"])
        self.assertEqual(rows[3]["state_basis"], "unrecognized tag")

    def test_radius_includes_other_states_and_flagged_rows_separately(self):
        records = [mapped("a", "cemetery", [0, 179.99]), mapped("b", "funeral_home", [0, -179.99]),
                   mapped("c", "cemetery", [0, 179.99], ["lifecycle"]),
                   mapped("d", "cemetery", [0, 179.99], county=None)]
        records[1]["state"] = "NJ"
        catalog = [net._summary(r) for r in records]
        self.assertEqual(net.neighborhood(catalog, 0, 1), [(0, 2)])
        self.assertEqual(net.neighborhood(catalog, 0, 5), [(0, 2), (2224, 1)])
        for bad in (0, -1, 51, float("nan"), True):
            with self.assertRaisesRegex(ValueError, "radius"):
                net.neighborhood(catalog, 0, bad)
        with self.assertRaisesRegex(ValueError, "county"):
            net.neighborhood(catalog, 3, 1)


def spatial_tests():
    class SpatialTests(unittest.TestCase):
        def test_address_and_historical_name_leads_keep_distinct_credentials(self):
            home = mapped("osm:w:2", "funeral_home", [41, -72], county="09001")
            home.update(city="Milford", address="21 Oak Street", state="CT")
            prior = dict(city="Milford", name="A Company", dba="North Lawn", address="21 OAK ST", status="expired")
            other = dict(prior, name="B Company", dba=None)
            board = dict(id="board:1", kind="board", state="CT", versions=[prior, dict(prior, address="25 Oak St")])
            rows = [home, board, dict(board, id="board:2", versions=[other]),
                    dict(board, id="board:3", state="CO"),
                    dict(id="epa:1", kind="epa", address="21 Oak St.", city="Milford", state="CT")]
            net.link_evidence(rows, [])
            self.assertEqual(home["links"], [[1, ["name_city", "street_city"]], [2, ["street_city"]],
                                              [4, ["street_city"]]])
            counts = net._coverage(rows, {})
            self.assertEqual(net._summary(home)[12], ["board", "epa"])
            self.assertEqual(counts["mapped_home_leads"], {"board": 1, "epa": 1, "any": 1})
            self.assertEqual(rows[1]["versions"][0]["status"], "expired")
            self.assertNotIn("links", rows[3])

        def test_nearest_across_borders_and_dateline(self):
            rows = [mapped("origin", "cemetery", [0, 179.9]),
                    mapped("west", "funeral_home", [0, -179.9]),
                    mapped("east", "funeral_home", [0, 177]),
                    mapped("old", "crematorium", [0, 179.9], ["lifecycle"]),
                    mapped("pet", "crematorium", [0, 179.9], ["animal_term"]),
                    mapped("edge", "funeral_home", [0, 179.8], county=None)]
            rows[1]["state"] = "NJ"
            net.nearest(rows)
            self.assertEqual(rows[0]["nearest"], {"funeral_home": [1, 22239]})
            self.assertEqual(rows[1]["nearest"]["funeral_home"][0], 2)
            self.assertNotIn("nearest", rows[-1])
            self.assertNotIn("crematorium", rows[2]["nearest"])

        def test_zero_distance_and_ties(self):
            rows = [mapped(i, "funeral_home", [0, 0]) for i in ("d", "c", "b", "a")]
            net.nearest(rows)
            self.assertEqual([r["nearest"]["funeral_home"] for r in rows], [[3, 0], [3, 0], [3, 0], [2, 0]])
            only = mapped("only", "cemetery", [0, 0])
            net.nearest([only])
            self.assertNotIn("nearest", only)
            net.nearest([])

        def test_containment_hole_boundary_and_competing_links(self):
            shell = [[0, 0], [3, 0], [3, 3], [0, 3], [0, 0]]
            hole = [[1, 1], [2, 1], [2, 2], [1, 2], [1, 1]]
            shape = mapped("osm:r:43", "cemetery", [.5, .5])
            shape.update(fields={"gnis:feature_id": "0123"}, city="Town", polygons=[[shell, hole]],
                         geometry="footprint")
            points = [dict(id=f"nsd:{i}", kind="nsd", name="North-Lawn", state="NY", lat_lon=p,
                           roles=["cemetery"]) for i, p
                      in enumerate([[.5, .5], [1.5, 1.5], [1.5, 1], [1, 3], [2.5, 2.5]])]
            points[0].update(gnis="123", city="town")
            points[1].update(gnis="123")
            rows = [shape, *points]
            result = net.link_evidence(rows, [])
            self.assertEqual(result, dict(pairs=3, reasons={"inside": 2, "gnis": 2, "name_city": 1}))
            self.assertEqual(points[0]["links"], [[0, ["gnis", "inside", "name_city"]]])
            self.assertEqual(points[1]["links"], [[0, ["gnis"]]])
            self.assertTrue(all("links" not in row for row in points[2:4]))
            points[0].update(geography="interior", county_fips="36001")
            controls = {"36001": dict(county_employers={"812210": None})}
            counts = net._coverage(rows, controls)
            self.assertEqual(counts["usgs_cemetery_outlines"], {"none": 3, "one": 2, "gnis_match": 2,
                                                                 "gnis_outside": 1})
            self.assertEqual(controls["36001"]["usgs_outlines"], {"one": 1})
            self.assertEqual(points[1]["gnis_outside"], ["osm:r:43"])
            self.assertEqual(net._summary(points[1])[7], ["gnis_outside"])
            self.assertEqual(net._summary(points[1])[11], "none")
            self.assertNotIn("gnis_outside", points[0])
            with self.assertRaisesRegex(ValueError, "repeated"):
                net.link_evidence([shape, shape], [])

        def test_competing_outlines_and_untested_markers(self):
            shell = [[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]]
            shapes = [mapped(f"osm:w:{i}", "cemetery", [.5, .5]) for i in range(4)]
            for i, shape in enumerate(shapes):
                shape["fields"]["gnis:feature_id"] = "987"
                if i != 3:
                    shape.update(polygons=[[shell]], geometry="footprint")
            shapes[2].update(geography="boundary", county_fips=None)
            point = dict(id="nsd:1", kind="nsd", state="NY", lat_lon=[.5, .5], gnis="987", roles=["cemetery"])
            rows = [point, *shapes]
            result = net.link_evidence(rows, [])
            self.assertEqual(result["reasons"], {"inside": 2, "gnis": 4})
            self.assertEqual(net._coverage(rows, {})["usgs_cemetery_outlines"], {"multiple": 1, "gnis_match": 1})
            self.assertEqual(net._summary(point)[7], ["multiple_outlines"])
            self.assertNotIn("gnis_outside", point)

    return unittest.defaultTestLoader.loadTestsFromTestCase(SpatialTests)


def browser_check(folder, counts, radius_count):
    from playwright.sync_api import sync_playwright
    profile = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True) / ("fdc-chrome-" + uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], []
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1350, "height": 925})
        try:
            page = ctx.pages[0]
            page.set_default_timeout(30000)
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.on("request", lambda req: requests.append(req.url.split(":")[0]))
            page.goto((folder.resolve() / "index.html").as_uri())
            page.locator("#coverage:enabled").wait_for()
            yield "network scope", page.locator("#state option").count(), 53
            yield "county scope", page.locator("#county option").count(), 3145
            page.click("#next")
            yield "pagination", page.locator("#previous").is_enabled(), True
            page.click("#previous")
            page.select_option("#state", "NY")
            page.select_option("#county", "36001")
            page.click('button[value="cemetery"]')
            page.select_option("#screen", "footprint")
            page.locator("#list button").first.click()
            page.locator("#record h2").wait_for()
            yield "footprint", " ac" in page.locator("#record .facts").inner_text(), True
            page.click("#networkView")
            yield "links", "Straight-line" in page.locator("#mapcount").inner_text(), True
            page.click("#plus")
            page.click("#fit")
            page.click("#siteView")
            page.click("#circleView")
            page.select_option("#miles", "15")
            yield "radius", "15 mi radius" in page.locator("#mapcount").inner_text(), True
            yield "nearby evidence", page.locator("#radiusList button").count() > 0, True
            page.select_option("#role", "cemetery")
            yield "nearby cemeteries", "Cemetery" in page.locator("#radiusList").inner_text(), True
            page.click("#siteView")
            page.locator("#record .record").last.click()
            page.locator("#record h2").wait_for()
            page.click("#back")
            page.locator("#record h2").wait_for()
            page.click("#return")
            page.click("#coverage")
            yield "coverage table", page.locator("#states tr").count(), 51
            page.click("#gaps")
            yield "gaps", page.locator("#list button").count() > 0, True
            yield "employer gap total", page.locator("#count").inner_text().split()[0], f'{counts["positive_cbp_no_mapped_home"]:,}'
            page.click("#list button:first-child")
            yield "inspect gap", page.locator("#county").input_value().isdigit(), True
            page.click("#clear")
            matches = counts["usgs_cemetery_outlines"]
            for screen in ("none", "one", "multiple", "gnis"):
                page.select_option("#screen", screen)
                expected = matches.get("gnis_outside" if screen == "gnis" else screen, 0)
                yield "USGS " + screen, page.locator("#count").inner_text().split()[0], f"{expected:,}"
            page.select_option("#screen", "uncertain")
            unresolved = sum(n for group in counts["geography_by_source"].values()
                             for k, n in group.items() if k != "interior")
            yield "unresolved counties", page.locator("#count").inner_text().split()[0], f"{unresolved:,}"
            for screen, key in (("board", "board"), ("epa", "epa"), ("unlinked", "none")):
                page.select_option("#screen", screen)
                expected = counts["mapped_home_leads"].get(key, 0)
                yield "home leads " + screen, page.locator("#count").inner_text().split()[0], f"{expected:,}"
            page.select_option("#screen", "")
            yield "remove lead filter", page.locator("#count").inner_text().split()[0], f'{counts["observations"]:,}'
            page.click("#clear")
            page.fill("#query", "location:1")
            page.select_option("#source", "location")
            page.locator("#list button", has_text="Albany Rural Cemetery").first.click()
            page.locator("#record h2").wait_for()
            yield "parcel", "44.3-1-1" in page.locator("#record").inner_text(), True
            page.click("#circleView")
            yield "reset previous radius filter", page.locator("#role").input_value(), ""
            yield "reset previous distance", page.locator("#miles").input_value(), "5"
            page.select_option("#miles", "5")
            yield "CLI and browser radius", page.locator("#radiusCount").inner_text().split()[0], f"{radius_count:,}"
            page.click("#return")
            page.fill("#query", "ZZZ--unlikely--missing")
            page.locator("#list p").wait_for()
            yield "empty", page.locator("#list button").count(), 0
            page.click("#clear")
            for width in (1280, 1024, 790, 375, 320):
                page.set_viewport_size({"width": width, "height": 800})
                yield f"layout {width}", page.evaluate("document.documentElement.scrollWidth<=innerWidth"), True
            yield "offline", requests, ["file"]
            yield "page errors", errors, []
        finally:
            ctx.close()


def live_replay(root, source, pin, folder, chrome):
    class LiveReplay(unittest.TestCase):
        def run_cli(self, step, args, rows):
            expected = dict(exit=0, rows=rows, stderr="")
            output, observed, _ = LOG.run(step, list(map(str, args)), expected, 900)
            self.assertEqual(observed, expected)
            return [site.decode(line) for line in output.splitlines()]

        def test_whole_network(self):
            receipt, = self.run_cli("Build all jurisdictions", ["build", root, source, pin, folder], 1)
            maps = site.decode(site.checked(source / "index.json", pin))
            data = net.read(folder, receipt["index_sha256"])
            meta = data["meta"]
            self.assertEqual(meta["provenance"]["inputs"]["osm"], pin)
            self.assertEqual(meta["rights"]["lane"], "L-ODBL")
            catalog = net._unpack(data["catalog"])
            self.assertEqual(len(catalog), 206207 + maps["totals"]["features"])
            self.assertEqual(len(set(row[0] for row in catalog)), len(catalog))
            counts = meta["summary"]
            self.assertEqual(counts["observations"], len(catalog))
            self.assertEqual(counts["sources"]["nsd"], 187992)
            self.assertEqual(counts["sources"]["epa"], 3642)
            self.assertEqual(counts["sources"]["board"], 860)
            self.assertEqual(counts["sources"]["va"], 169)
            self.assertEqual(sum(counts["mapped_home_leads"].get(k, 0) for k in ("any", "none")),
                             maps["totals"]["roles"]["funeral_home"])
            controls = net._unpack(data["counties"])
            self.assertEqual(len(controls), 3144)
            for county in controls.values():
                self.assertEqual(sum(county["usgs_outlines"].values()), county["points"].get("nsd", 0))
                for role, number in county["named_map_roles"].items():
                    self.assertLessEqual(number, county["mapped"][role])
            for role, number in counts["mapped_roles"].items():
                self.assertEqual(sum(counts["geometry_by_role"][role].values()), number)
            for kind, breakdown in counts["geography_by_source"].items():
                self.assertEqual(sum(breakdown.values()), counts["sources"][kind])
            self.assertEqual(len(net._unpack(data["outlines"])), 3144)
            self.assertEqual(counts["links"]["reasons"]["registration"], 1767)
            self.assertEqual(counts["links"]["reasons"]["ny_candidate"], 1153)
            self.assertGreater(counts["links"]["reasons"]["inside"], 0)
            self.assertGreater(counts["links"]["reasons"]["gnis"], 0)
            evidence = counts["usgs_cemetery_outlines"]
            self.assertEqual(sum(evidence.get(k, 0) for k in ("none", "one", "multiple")), 187992)
            assigned = set()
            links = Counter()
            distances = 0
            for area, block in data["areas"].items():
                for key, row in net._unpack(block).items():
                    i = int(key)
                    self.assertNotIn(i, assigned)
                    assigned.add(i)
                    self.assertEqual(row["state"], area)
                    self.assertEqual(net._summary(row), catalog[i])
                    for j, reasons in row.get("links", ()):
                        self.assertNotEqual(i, j)
                        links[min(i, j), max(i, j), tuple(reasons)] += 1
                    for role, (j, metres) in row.get("nearest", {}).items():
                        self.assertNotEqual(i, j)
                        self.assertGreaterEqual(metres, 0)
                        self.assertIn(role, catalog[j][4])
                        self.assertTrue(catalog[j][0].startswith("osm:"))
                        self.assertTrue(catalog[j][3])
                        self.assertFalse(catalog[j][7])
                        distances += 1
            self.assertEqual(len(assigned), len(catalog))
            self.assertEqual(len(links), counts["links"]["pairs"])
            self.assertEqual(set(links.values()), {2})
            self.assertEqual(distances, counts["proximity_edges"])
            args = ["find", folder, receipt["index_sha256"]]
            ny, = self.run_cli("Parcel to corporation and map", [*args, "--id", "location:1", "--radius-miles", "5"], 1)
            self.assertEqual(ny["record"]["parcel"], "44.3-1-1")
            self.assertEqual(ny["county"]["county_fips"], "36001")
            self.assertIn("corp:01001", [e["id"] for e in ny["evidence"]])
            self.assertEqual(set(ny["nearby"]), set(net.TARGETS))
            self.assertTrue(ny["within_radius"])
            self.assertTrue(all(r["id"] != "location:1" and r["metres"] <= 8047 for r in ny["within_radius"]))
            self.run_cli("No such ID", [*args, "--id", "osm:w:0"], 0)
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                net.read(folder, "0"*64)
            if chrome:
                for step, observed, expected in browser_check(folder, counts, len(ny["within_radius"])):
                    LOG.events.append(dict(step="Chrome " + step, expected=expected, observed=observed))
                    self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(NetworkTests)
    if len(sys.argv) == 5 or (len(sys.argv) == 6 and sys.argv[5] == "--chrome"):
        chrome = len(sys.argv) == 6
        suite.addTests(spatial_tests())
        suite.addTests(live_replay(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4]), chrome))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-network.jsonl",
                               sources=net.PINS, map_sha256=sys.argv[3], chrome=chrome))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
