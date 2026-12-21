"""Portable tests or RUN MAP MAP_PIN PLACES PLACES_PIN NEW_OUTPUT [--chrome] for a full logged build."""
from collections import Counter
from pathlib import Path
import math
import os
import struct
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_access as lab
import us_demography as demo
import us_network as net
import us_places as ov
import us_sites as site
from planning_test_log import CommandLog
from test_us_access import access_browser
from test_us_demography import browser as trends_browser
from test_us_network import browser_check

LOG = CommandLog(HERE/"us_places.py")


def listing(**options):
    return dict(dict(id="ov:a", regions=["US-NY"], cities=["Albany"], postcodes=["12207"],
                     status="open", taxonomy={"primary": "funeral_service"}, confidence=.8,
                     name="Example Funeral Home", brand=None), **options)


class PlacesTests(unittest.TestCase):
    def test_composite_hash_and_length(self):
        import base64
        import hashlib
        pin = base64.b64encode(hashlib.sha256(hashlib.sha256(b"one").digest()).digest()).decode()+"-1"
        ov._verify([b"one"], 3, pin)
        with self.assertRaisesRegex(ValueError, "checksum"):
            ov._verify([b"two"], 3, pin)
        with self.assertRaisesRegex(ValueError, "length"):
            ov._verify([b"one"], 2, pin)
        with self.assertRaisesRegex(ValueError, "external disk"):
            ov.capture(HERE/"invalid-local-capture")

    def test_provider_and_release_drift(self):
        entry = dict(dataset="Foursquare", provider="foursquare", license="Apache-2.0")
        terms = ov._terms(entry)
        self.assertEqual(terms["region"], "US")
        for key in entry:
            with self.assertRaisesRegex(ValueError, "provider"):
                ov._terms(dict(entry, **{key: "other"}))
        files = {k: dict(size=n, checksum=pin, scanned=1, selected=0, retained=0, sha256="a"*64)
                 for k, n, pin in ov.FILES}
        index = dict(source=ov._source(), files=files, terms={"Foursquare": dict(
            terms, digest=site.digest(site.encoded(terms)))})
        ov._validate(index)
        for field in ("digest", "region", "release", "theme", "obligations"):
            altered = dict(index["terms"]["Foursquare"], **{field: "wrong"})
            with self.assertRaisesRegex(ValueError, "attribution"):
                ov._validate(dict(index, terms={"Foursquare": altered}))
        with self.assertRaisesRegex(ValueError, "release"):
            ov._validate(dict(index, source=dict(index["source"], release="unknown")))
        with self.assertRaisesRegex(ValueError, "release"):
            ov._validate(dict(index, files={}))

    def test_projection_and_contact_exclusion(self):
        addr = dict(region="NY", country="US", locality="Albany", postcode=None, freeform="omitted")
        src = dict(dataset="meta", provider="meta", license=ov.CDLA, update_time=None)
        row = dict(geometry=struct.pack("<BIdd", 1, 1, -73., 42.), addresses=[addr], sources=[src], id="abc",
                   version=2, names={"primary": "Example"}, brand=None, taxonomy=None, basic_category=None,
                   operating_status=None, confidence=None, emails=["omitted"], phones=["omitted"])
        value = ov._point(row, 1)
        self.assertEqual(value["lat_lon"], [42., -73.])
        self.assertNotIn(b"omitted", site.encoded(value))
        self.assertIsNone(ov._point(dict(row, addresses=[dict(addr, country="CA")]), 1))
        self.assertIsNone(ov._point(dict(row, addresses=[dict(addr, region="PR")]), 1))
        with self.assertRaisesRegex(ValueError, "WKB"):
            ov._point(dict(row, geometry=b""), 1)
        with self.assertRaisesRegex(ValueError, "missing provider"):
            ov._point(dict(row, sources=[]), 1)

    def test_status_confidence_and_taxonomy(self):
        for changes, narrow, broad in [
            ({}, True, True), (dict(confidence=.799), False, True), (dict(confidence=.5), False, True),
            (dict(confidence=.499), False, False), (dict(confidence=None), False, False),
            (dict(status=None), False, True), (dict(status="permanently_closed"), False, False),
            (dict(status="temporarily_closed"), False, False), (dict(name=""), False, False),
            (dict(name="Pet Funeral Home"), False, False), (dict(name="Monument Sales"), False, True),
            (dict(name="Funeraria San Jose"), True, True), (dict(taxonomy={"primary": "mortuary_service"}), False, False),
            (dict(taxonomy={"primary": "cremation_service"}), False, False),
            (dict(taxonomy={"primary": "pet_cemetery_and_crematorium_service"}), False, False),
            (dict(taxonomy={"primary": "new", "alternates": ["funeral_service"]}), False, False)]:
            row = ov._classify(listing(**changes))
            self.assertEqual(lab._place_target(row["roles"], row["review"], "ov_funeral"), narrow, changes)
            self.assertEqual(lab._place_target(row["roles"], row["review"], "ov_extended"), broad, changes)
        for score in (float("nan"), -1, 1.01, True):
            with self.assertRaisesRegex(ValueError, "confidence"):
                ov._classify(listing(confidence=score))

    def test_geography_and_uncertainty(self):
        for regions, expected in [(["US-NY"], "NY"), (["NY"], "NY"), ([], None), (["US-AA"], net.UNKNOWN),
                                  (["NY", "NJ"], net.UNKNOWN), (["US-NY", "NY"], "NY")]:
            self.assertEqual(ov._classify(listing(regions=regions))["state"], expected)
        self.assertIsNone(ov._classify(listing(regions=["US-PR"])))
        record = dict(ov._classify(listing()), county_fips=None, geography="boundary")
        with self.assertRaisesRegex(ValueError, "ineligible"):
            lab._removal([net._summary(record)], "ov_extended", record["id"])

    def test_independent_overlap_counts(self):
        centers = [[f"3600{i}", n, 40, -74] for i, n in enumerate([1, 2, 3, 4])]
        a = [0, 1, None, None]*2
        b = [None]*8
        osm, places = [a, a, b, b], [a, b, a, b]
        reference = lab.Comparison(osm, places, places=True)
        stats = lab.simulate(centers, places, [["id", "name", "NY"]], comparison=reference)
        self.assertEqual(stats["intact_places_comparison"], dict(both=1, osm_only=2, places_only=3, neither=4))
        self.assertEqual(stats["residents"], 10)
        with self.assertRaisesRegex(ValueError, "unaligned"):
            lab.simulate(centers, places, [], comparison=reference._replace(osm=osm[:-1]))
        with self.assertRaisesRegex(ValueError, "unaligned individual"):
            lab.simulate(centers, places, [], comparison=reference._replace(singles=places[:-1]))

    def test_gap_uses_positive_control_and_counts_each_county_once(self):
        counties = {}
        for i, (employers, mapped, count) in enumerate([(1, 0, 2), (1, 0, 0), (None, 0, 0), (1, 3, 0)]):
            counties[str(i)] = dict(name=str(i), state="NY", county_employers={"812210": employers},
                                    mapped={"funeral_home": mapped}, places={"ov_funeral": count}, broader_only={})
        data = dict(counties=net._pack(counties), demography=dict(profiles={
            k: [dict(deaths=5, pop=100)] for k in counties}), meta=dict(provenance=dict(places=ov._source()), rights={}))
        self.assertEqual(ov.audit(data, "NY", "found")["totals"]["deaths"], 5)
        self.assertEqual(ov.audit(data, screen="missing")["top"][0]["county"], "1")
        self.assertEqual(ov.audit(data, screen="gap")["totals"]["counties"], 2)
        self.assertEqual(ov.audit(data)["totals"]["employers_unknown"], 1)
        for options in (dict(area="XX"), dict(screen="other")):
            with self.assertRaises(ValueError):
                ov.audit(data, **options)

    def test_county_exclusions_partition_broader_listings(self):
        rows = [dict(ov._classify(listing(**change)), county_fips="36001", geography="interior")
                for change in ({}, {"status": None}, {"name": "Chapel", "confidence": .63},
                               {"name": "Pet Mortuary"}, {"status": "permanently_closed"})]
        rows.append(dict(rows[0], county_fips=None, geography="boundary"))
        county = dict(state="NY")
        ov.Inventory.count_listings({"36001": county}, rows)
        self.assertEqual(county["places"], dict(all=5, listings=5, ov_funeral=1, ov_extended=3))
        self.assertEqual(county["broader_only"], {"unknown_status": 1, "moderate_confidence+unclear_service_name": 1})
        with self.assertRaisesRegex(ValueError, "county conflict"):
            ov.Inventory.count_listings({"36001": dict(state="NJ")}, rows)


def spatial_tests():
    import pyarrow as pa

    class SourceAndSpatial(unittest.TestCase):
        def test_real_nested_column_selection(self):
            tax = [dict(primary="funeral_service", alternates=None, hierarchy=[]),
                   dict(primary="unrelated", alternates=["cemetery"], hierarchy=None),
                   None, dict(primary=None, alternates=None, hierarchy=["cremation_service"]),
                   dict(primary="unrelated", alternates=[], hierarchy=None), None]
            table = pa.table(dict(taxonomy=tax, basic_category=[None, None, "cemetery", None, None, None],
                                  seq=list(range(6))))
            self.assertEqual(ov._selected(table)["seq"].to_pylist(), [0, 1, 2, 3])

        def test_transitive_loss_across_border_and_tied_backups(self):
            rows = []
            for label, lon, state in [("x", 0, "NY"), ("z", .0008, "NY"), ("a", .0016, "NY"),
                                      ("n", .0008, "NJ"), ("q", .0032, "NY"), ("b", .0032, "NY")]:
                row = ov._classify(listing(id="ov:"+label, regions=[state]))
                rows.append(dict(row, geography="interior", county_fips="36001" if state=="NY" else "34001",
                                 lat_lon=[0, lon]))
            self.assertEqual(ov._clusters(rows)["multiple"], 2)
            self.assertEqual([r["anchor"] for r in rows], ["ov:a"]*3+["ov:n", "ov:b", "ov:b"])
            origins = [["36001", 10, 0, 0], ["34001", 20, 0, .0008], ["09001", 30, 0, 0]]
            groups, count = lab.connections(origins, rows, "ov_cluster")
            self.assertEqual(count, 3)
            self.assertEqual(groups[0], [2, 0, 3, 89, 2, 0, 5, 356])
            self.assertEqual(groups[1][4:], [3, 0, None, None])
            self.assertEqual(groups[2][4:], [None]*4)
            catalog = [net._summary(r) for r in rows]
            self.assertEqual(lab._removal(catalog, "ov_cluster", "ov:z"), 2)
            self.assertEqual(lab._removal(catalog, "ov_funeral", "ov:z"), 1)
            result = lab.simulate(origins, groups, catalog, outage=2, local=True, miles=.1)
            self.assertEqual((result["exposed"], result["newly_outside"], result["unassigned"]), (10, 10, 30))
            with self.assertRaisesRegex(ValueError, "group"):
                lab.connections(origins, [dict(rows[0], anchor="ov:n"), *rows[1:]], "ov_cluster")

    return unittest.defaultTestLoader.loadTestsFromTestCase(SourceAndSpatial)


def check_nearest(test, catalog, points, group, role):
    """Compare tree results to exhaustive independent haversine distances, both border rules."""
    targets = [(i, r) for i, r in enumerate(catalog) if r[0].startswith("ov:") and r[3]
               and lab._place_target(r[4], r[7], role)]
    positions = {r[0]: i for i, r in targets}
    pairs = net._unpack(group[role])
    test.assertEqual(len(pairs), len(points))
    for i in (0, len(points)//2, len(points)-1):
        code, _, lat, lon = points[i]
        ranks = []
        for j, row in targets:
            y, x = row[5]
            a = math.sin(math.radians(y-lat)/2)**2 + math.sin(math.radians(x-lon)/2)**2 * (
                math.cos(math.radians(lat))*math.cos(math.radians(y)))
            metres = 2*net.EARTH_METRES*math.atan2(math.sqrt(a), math.sqrt(1-a))
            unit = positions[row[13]] if role == "ov_cluster" else j
            ranks.append((round(metres, 6), row[0], unit, row[2], round(metres)))
        ranks.sort()
        for local in (False, True):
            best = {}
            for _, _, unit, state, metres in ranks:
                if not local or state == site.STATES[code[:2]]:
                    best.setdefault(unit, metres)
                if len(best) == 2:
                    break
            want = [x for pair in best.items() for x in pair]+[None]*(4-2*len(best))
            test.assertEqual(pairs[i][4:] if local else pairs[i][:4], want, (role, code, local))
    return pairs


ANCHOR = "ov:901eab97-77cf-4a78-acbd-fcbab7d78435"
MEMBER = "ov:ad7d4150-816e-4551-bcd3-9e19303181ea"


def places_browser(folder, reports):
    from playwright.sync_api import sync_playwright

    base = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True)
    profile = base / ("fdc-places-"+uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], []
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1450, "height": 1060})
        try:
            page = ctx.pages[0]
            page.set_default_timeout(25000)
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.on("request", lambda r: requests.append(r.url.split(":")[0]))
            page.goto((folder / "index.html").as_uri())
            page.locator("#coverage:enabled").wait_for()
            yield "edition", page.text_content("#edition"), "US · Facility networks"
            yield "rendered heading", page.inner_text("#edition"), "US · FACILITY NETWORKS"
            yield "initial screen", page.locator("#screen").input_value(), "ov_funeral"
            for role in ("ov_funeral", "ov_extended"):
                page.select_option("#screen", role)
                yield role+" filter", page.inner_text("#count").split()[0], f"{reports[role]['eligible']:,}"
            page.select_option("#screen", "ov_delta")
            extra = reports["ov_extended"]["eligible"] - reports["ov_funeral"]["eligible"]
            yield "broader only", page.inner_text("#count").split()[0], f"{extra:,}"
            page.click("#clear")
            page.locator("#placesIntro button").last.click()
            yield "gap with listing", page.inner_text("#popDeaths"), f"{reports['found']['totals']['deaths']:,}"
            page.select_option("#popScreen", "missing")
            yield "remaining gaps", page.locator("#popCounty option").count(), 3
            yield "unresolved deaths", page.inner_text("#popDeaths"), "1,255"
            page.select_option("#popCounty", "06101")
            page.click("#inspectCounty")
            yield "county exclusions", "3 with no service name cue" in page.inner_text("#controls"), True
            page.get_by_role("button", name="Inspect 6 broader only", exact=True).click()
            yield "local exclusions", page.inner_text("#count"), "6 records"
            page.click("#clear")
            page.locator("#placesIntro button").first.click()
            page.locator("#ovKeys b").first.wait_for()
            result = reports["ov_funeral"]
            overlap = result["intact_places_comparison"]
            yield "joint counts", page.locator("#ovKeys b").all_text_contents(), [
                f"{overlap[k]:,}" for k in ("both", "places_only", "osm_only", "neither")]
            yield "screened proximity", page.inner_text("#aWithin"), f"{result['within']:,}"
            page.select_option("#aRole", "ov_cluster")
            page.locator("#ovShared button").first.click()
            yield "shared loss", page.inner_text("#ovShared b"), "68,959 additional residents for the selected group"
            yield "removal includes all members", ANCHOR in page.inner_text("#outage"), True
            page.click("#inspectOutage")
            page.locator("#record h2").wait_for()
            yield "related listing", "Anderson Stevenson" in page.inner_text("#record"), True
            page.get_by_role("button", name="Remove listing", exact=True).click()
            page.locator("#analysisBody").wait_for()
            yield "individual removal", "· 0 newly outside" in page.inner_text("#delta"), True
            yield "group reset", page.locator("#ovShared").is_visible(), False
            page.select_option("#aRole", "ov_cremation")
            page.select_option("#aPolicy", "local")
            page.select_option("#aLevel", "TR")
            page.locator("#analysisBody").wait_for()
            yield "in-state cremation", page.inner_text("#aWithin"), f"{reports['cremation']['within']:,}"
            yield "border check", page.inner_text("#aCross"), "0"
            for width in (1280, 780, 375, 320):
                page.set_viewport_size({"width": width, "height": 800})
                yield f"places layout {width}", page.evaluate(
                    "document.documentElement.scrollWidth<=innerWidth && "
                    "document.getElementById('lab').scrollWidth<=document.getElementById('lab').clientWidth"), True
            yield "directory offline", requests, ["file"]
            yield "directory exceptions", errors, []
        finally:
            ctx.close()


def replay(root, osm, places, output, chrome, builder="us_places"):
    mapping, map_pin = osm
    folder, pin = places

    class LiveReplay(unittest.TestCase):
        def cli(self, script, name, *args):
            runner = CommandLog(HERE / (script+".py"))
            runner.events = LOG.events
            expected = dict(exit=0, rows=1, stderr="")
            raw, observed, _ = runner.run(name, list(map(str, args)), expected, 900)
            self.assertEqual(observed, expected)
            return site.decode(raw)

        def verify_sources(self, data):
            raw, index = ov._load(folder, pin)
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                ov._load(folder, "0"*64)
            self.assertEqual(len(index["files"]), 16)
            self.assertEqual(sum(f["size"] for f in index["files"].values()), 13038027426)
            meta = data["meta"]["provenance"]["places"]
            self.assertEqual(meta["terms"], index["terms"])
            self.assertEqual(meta["index_sha256"], pin)
            self.assertEqual(meta["verification"], "P")
            catalog = net._unpack(data["catalog"])
            places = [r for r in catalog if r[0].startswith("ov:")]
            self.assertEqual(len(places), meta["observations"])
            self.assertEqual(len(catalog)-len(places), 400073)
            self.assertEqual(len({r[0] for r in places}), len(places))
            self.assertEqual({r[2] for r in places if r[3]}, site.US)
            self.assertEqual(sum(meta["geography"].values()), len(places))
            self.assertTrue(all(not {"emails", "phones", "socials", "address", "freeform", "websites"} & r.keys()
                                for r in raw))
            self.assertEqual(len({r[13] for r in places if len(r)>13}), meta["groups"]["groups"])
            for level in lab.LEVELS:
                group = data["access"][level]
                points = net._unpack(group["points"])
                self.assertEqual(sum(x[1] for x in points), lab.TOTAL)
                narrow = check_nearest(self, catalog, points, group, "ov_funeral")
                for role in ("ov_extended", "ov_cluster", "ov_cremation", "ov_cemetery"):
                    pairs = check_nearest(self, catalog, points, group, role)
                    if role == "ov_cluster":
                        self.assertTrue(all(a[1::4] == b[1::4] for a, b in zip(narrow, pairs, strict=True)))
                    if role == "ov_extended":
                        self.assertTrue(all(b[1] <= a[1] for a, b in zip(narrow, pairs, strict=True)))
                    self.assertTrue(all(p[0] != p[2] and (p[4] is None or p[4] != p[6])
                                        for p in pairs))
                    self.assertTrue(all(p[4] is None or catalog[p[4]][2] == site.STATES[o[0][:2]]
                                        for o, p in zip(points, pairs, strict=True)))

        def test_full_release_and_atlas(self):
            result = self.cli(builder, "full atlas", "build", root, mapping, map_pin, folder, pin, output)
            key = result["index_sha256"]
            data = demo._read(output, key)
            self.verify_sources(data)
            args = (output, key)
            reports = {}
            for screen in ("all", "gap", "found", "missing"):
                reports[screen] = self.cli("us_places", "audit "+screen, "audit", *args, "--screen", screen)
            self.assertEqual(reports["all"]["totals"]["deaths"], 3101603)
            self.assertEqual(reports["gap"]["totals"]["counties"], 373)
            self.assertEqual(reports["found"]["totals"]["counties"], 371)
            self.assertEqual(sum(reports["missing"]["broader_only"].values()), 11)
            self.assertEqual(sum(reports["all"]["broader_only"].values()), 13062)
            self.assertEqual({r["county"] for r in reports["missing"]["top"]}, {"06101", "50019"})
            self.assertEqual(reports["found"]["totals"]["deaths"]+reports["missing"]["totals"]["deaths"], 252077)

            def scenario(name, role, *extra):
                report = self.cli("us_access", name, "scenario", *args, role, *extra)
                self.assertEqual(report["residents"], report["within"]+report["beyond"]+report["unassigned"])
                if role in lab.PLACES:
                    self.assertEqual(sum(report["intact_places_comparison"].values()), report["residents"])
                reports[name] = report
                return report

            base = scenario("ov_funeral", "ov_funeral")
            wide = scenario("ov_extended", "ov_extended")
            self.assertGreater(wide["within"], base["within"])
            group = scenario("group", "ov_cluster", "--remove", MEMBER)
            self.assertEqual(set(group["removed_members"]), {ANCHOR, MEMBER})
            self.assertEqual(group["removed"]["id"], ANCHOR)
            self.assertEqual(group["newly_outside"], 68959)
            self.assertEqual(group["shared_exposure"]["additional"], 68959)
            self.assertEqual(group["intact_places_comparison"], base["intact_places_comparison"])
            for marker in (ANCHOR, MEMBER):
                self.assertEqual(scenario(marker, "ov_funeral", "--remove", marker)["newly_outside"], 0)
            scenario("cremation", "ov_cremation", "--same-state", "--level", "TR")
            scenario("cemetery", "ov_cemetery", "--area", "NY")
            weights = self.cli("us_demography", "weighted group", "reach", *args, "ov_cluster", "--remove", MEMBER)
            self.assertEqual(weights["exposure"]["selected"]["proportional"], 3101603)
            self.assertGreater(weights["exposure"]["newly_outside"]["proportional"], 0)
            info = self.cli("us_network", "source details", "find", *args, "--id", MEMBER)
            self.assertEqual(info["record"]["anchor"], ANCHOR)
            self.assertEqual(info["record"]["group_size"], 2)
            albany = self.cli("us_network", "combined radius", "find", *args, "--id", "location:1", "--radius-miles", 5)
            self.assertEqual(len(albany["within_radius"]), 170)
            if chrome:
                scenario("nation", "funeral_home")
                scenario("remove", "funeral_home", "--remove", "osm:w:220487817")
                scenario("same", "crematorium", "--same-state")
                for label, role in (("tract", "cemetery"), ("usgs", "usgs_cemetery")):
                    scenario(label, role, "--level", "TR", "--area", "36001", "--miles", "1")
                reports["gap"] = demo.profile(data, gaps=True)
                for checks in (browser_check(output, data["meta"]["summary"], len(albany["within_radius"])),
                               access_browser(output, reports), trends_browser(output, reports),
                               places_browser(output, reports)):
                    for step, observed, expected in checks:
                        LOG.events.append(dict(step="Chrome "+step, expected=expected, observed=observed))
                        self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(PlacesTests)
    if len(sys.argv) == 7 or (len(sys.argv) == 8 and sys.argv[7] == "--chrome"):
        chrome = len(sys.argv) == 8
        root, mapping, map_pin, source, pin, target = sys.argv[1:7]
        suite.addTests(spatial_tests())
        suite.addTests(replay(Path(root), (Path(mapping), map_pin), (Path(source), pin), Path(target), chrome))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-places.jsonl",
                               release=ov.RELEASE, places_sha256=pin, map_sha256=map_pin, chrome=chrome))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
