"""Use DIRECTORY INDEX_SHA256 for the national replay, DC capture and spatial library tests."""
from pathlib import Path
import sys
import unittest
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_sites as site
import us_osm as osm

LOG = CommandLog(HERE / "us_osm.py")
DC = "https://download.geofabrik.de/north-america/us/district-of-columbia/district-of-columbia-261219.osm.pbf"
DC_PIN = "f4fcc878323209ef48fe354338dea78398eb329764c248c97f8d44abb1f51f0b"


class ProjectionTests(unittest.TestCase):
    def test_block_boundaries_and_truncation(self):
        # Real GeoFabrik DC framing. Short and unfamiliar blobs must fail closed
        # or retain all tag candidates for the native parser.
        header = b"\x00\x00\x00\x0e\n\tOSMHeader\x18\xc3\x01"
        with self.assertRaisesRegex(ValueError, "payload"):
            osm._block_end(header, 0, b"OSMHeader")
        with self.assertRaisesRegex(ValueError, "unexpected block"):
            osm._block_end(header, 0, b"OSMData")
        for body in (b"", b"\0\0\0", b"\0\0\0\1X", header[:-1] + b"\x80"):
            with self.assertRaises(ValueError):
                list(osm._batches(body))
        self.assertEqual(osm._varint(b"\xc3\x01", 0), (195, 2))
        self.assertEqual(osm._possible_tags(b"\x0a"), osm.CLASSIFIERS)
        for bad in (b"\x80", b"\xff"*6):
            with self.assertRaises(ValueError):
                osm._varint(bad, 0)

    def test_roles_and_review(self):
        row = osm.classify({"building": "funeral_home", "amenity": "crematorium", "disused": "yes",
                            "name": "Pet Care", "gnis:feature_id": "31", "religion": "christian"})
        self.assertEqual(row["roles"], ["crematorium", "funeral_home"])
        self.assertEqual(row["review"], ["lifecycle", "animal_term"])
        self.assertEqual(row["fields"]["gnis:feature_id"], "31")
        self.assertEqual(osm.classify({"proposed:shop": "funeral_directors"})["review"], ["lifecycle"])
        self.assertEqual(osm.classify({"amenity": "pet_cemetery"})["review"], ["animal_term"])
        self.assertIsNone(osm.classify({"shop": "florist"}))
        self.assertIsNone(osm.classify({"landuse": "cemetery", "cemetery": "grave"}))

    def test_positive_allowlist_and_provenance(self):
        row = osm.classify({"amenity": "grave_yard", "start_date": "1891", "operator": "private",
                            "contact:email": "private", "inscription": "private", "end_date": "private",
                            "name": "private@example.org", "website": "https://invalid.example"})
        self.assertEqual(row["fields"], {"start_date": "1891"})
        self.assertEqual(len(osm._registry()), 64)
        self.assertEqual(osm.RIGHTS["lane"], "L-ODBL")
        self.assertIn("ShareAlike", osm.RIGHTS["obligations"])
        with self.assertRaisesRegex(ValueError, "L-ODBL"):
            osm.capture(HERE / "forbidden", b"")
        with self.assertRaisesRegex(ValueError, "checksum"):
            osm._verify(b"truncated")

    def test_reject_unverified_values(self):
        row = dict(osm.classify({"landuse": "cemetery"}), id="n:33", version=1, edited="2026-01-01T00:00:00Z",
                   geometry="point", lat_lon=[25, -80], acres=None, polygons=None)
        osm._validate(row, True)
        for change in (dict(id="33"), dict(geometry="missing"), dict(version=False), dict(acres=2.5),
                       dict(review=["lifecycle"]), dict(roles=["funeral_home"]), dict(edited="2026-01-01"),
                       dict(fields={"note": "extra"}), dict(extra=True), dict(lat_lon=[100, -80])):
            with self.assertRaises(ValueError):
                osm._validate(dict(row, **change), True)

    def test_unusable_members(self):
        row = dict(id="r:1", fields={"type": "multipolygon"})
        for members, reason in [([], "missing_outer"), ([("w", "outer", 5)], "missing_member"),
                                ([("w", "", 5)], "unsupported_member"), ([("r", "inner", 5)], "unsupported_member")]:
            result = osm._geometry(row, {}, {1: members}, {})
            self.assertEqual(result["geometry"], reason)
            self.assertIsNone(result["acres"])
            self.assertIsNone(result["lat_lon"])
        way = dict(id="w:1", fields={})
        self.assertEqual(osm._geometry(way, {1: [4, 5]}, {}, {})["geometry"], "open_way")
        way["fields"]["area"] = "no"
        self.assertEqual(osm._geometry(way, {}, {}, {})["geometry"], "non_area")


def square(low, high):
    return [(low, low), (high, low), (high, high), (low, high), (low, low)]


def spatial_tests():
    class GeometryTests(unittest.TestCase):
        def test_holes_islands_and_split_rings(self):
            from shapely.geometry import Point, Polygon
            shell, hole, island = square(0, .003), square(.001, .002), square(.005, .006)
            result = osm.footprint([shell[:3], shell[2:][::-1], island[::-1]], [hole])
            self.assertEqual(result["geometry"], "footprint")
            self.assertEqual(len(result["polygons"]), 2)
            self.assertEqual(sorted(map(len, result["polygons"])), [1, 2])
            self.assertEqual(result["dimensions"]["parts"], 2)
            self.assertEqual(result["dimensions"]["holes"], 1)
            self.assertEqual(result["dimensions"]["bounds"], [0, 0, .006, .006])
            self.assertAlmostEqual(result["dimensions"]["excluded_acres"], 3.0416, places=3)
            self.assertAlmostEqual(result["dimensions"]["outer_metres"], 1775.15, places=1)
            marker = Point(*reversed(result["lat_lon"]))
            self.assertTrue(Polygon(shell, [hole]).contains(marker))
            self.assertAlmostEqual(result["acres"], osm.footprint([shell], [])["acres"]
                                   - osm.footprint([hole], [])["acres"] + osm.footprint([island], [])["acres"], 6)
            self.assertAlmostEqual(osm.footprint([square(0, .001)], [])["acres"], 3.0416, places=3)
            row = dict(osm.classify({"landuse": "cemetery"}), id="r:1", version=2, edited="2026-01-01T00:00:00Z",
                       **result)
            osm._validate(row, True)
            with self.assertRaisesRegex(ValueError, "measurement"):
                osm._validate(dict(row, acres=0.1), True)

        def test_no_invented_footprint(self):
            for outer, inner in [([square(0, 1)[:-1]], []), ([square(0, 1)], [square(2, 3)]),
                                 ([square(0, 1), square(.5, 2)], []), ([[(0, 0)]], []),
                                 ([[(0, 0), (1, 1), (1, 0), (0, 1), (0, 0)]], []),
                                 ([[(179, 1), (-179, 1), (178, 0), (179, 1)]], [])]:
                result = osm.footprint(outer, inner)
                self.assertIsNone(result["acres"])
                self.assertIsNone(result["polygons"])

    return unittest.defaultTestLoader.loadTestsFromTestCase(GeometryTests)


def live_replay(folder, pin):
    class LiveReplay(unittest.TestCase):
        def test_district_extract(self):
            with urlopen(DC, timeout=60) as response:
                self.assertEqual(response.url, DC)
                data = response.read(24 * 1024**2)
            self.assertEqual(site.digest(data), DC_PIN)
            first = osm._block_end(data, 0, b"OSMHeader")
            batches = list(osm._batches(data))
            self.assertGreater(len(batches), 1)
            self.assertTrue(all(block[:first] == data[:first] and not tags for block, tags in batches))
            self.assertEqual(data[:first] + b"".join(block[first:] for block, _ in batches), data)
            with self.assertRaisesRegex(ValueError, "payload"):
                list(osm._batches(data[:-1]))
            vintage, features = osm.project(data)
            self.assertEqual(vintage, "2026-12-19T21:20:56Z")
            # Baseline from the unbatched native reader with every classifier enabled.
            self.assertEqual(site.digest(site.encoded(features)),
                             "ab45e994b7c5814a723b7b43101dfbebd2900d543b8b678cf9de3232e9cf58f7")
            for row in features.values():
                osm._validate(row, True)
            self.assertGreaterEqual(osm._counts(features.values())["roles"]["funeral_home"], 15)
            self.assertAlmostEqual(features["r:13327238"]["acres"], 181.31638, places=4)

        def test_national_replay_and_tamper(self):
            index = site.decode(site.checked(folder / "index.json", pin))
            expected = dict(exit=0, rows=1, stderr="")
            out, observed, _ = LOG.run("Recalculate all mapped extents", ["check", str(folder), pin], expected, 600)
            self.assertEqual(observed, expected)
            counts = site.decode(out)
            self.assertEqual(counts, index["totals"])
            self.assertGreater(counts["roles"]["cemetery"], 100000)
            self.assertGreater(counts["roles"]["funeral_home"], 1000)
            self.assertEqual(sum(counts["geometry"].values()), counts["features"])
            self.assertEqual(sum(p["rows"] for p in index["shards"]), counts["features"])
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                osm.check(folder, "0"*64)
            for issue in ("truncated", "rights", "source"):
                damaged = folder.with_name(folder.name + "-" + issue)
                if damaged.exists():
                    import tempfile
                    damaged = Path(tempfile.mkdtemp(prefix="negative-", dir=folder.parent))
                else:
                    site.new_output(damaged, folder)
                bad = site.decode(site.encoded(index))
                if issue == "rights":
                    bad["rights"]["obligations"] = []
                elif issue == "source":
                    bad["source"]["sha256"] = "0"*64
                else:
                    site.write_new(damaged / "part-0000.jsonl", b"{}\n")
                other_pin = site.write_new(damaged / "index.json", site.encoded(bad))
                error = dict(exit=2, rows=0, stderr="usage: us_osm.py [-h] {capture,check} ...\n"
                             "us_osm.py: error: map verification failed (ValueError)")
                output, observed, _ = LOG.run(issue, ["check", str(damaged), other_pin], error, 60)
                self.assertEqual(observed, error)
                self.assertEqual(output, b"")

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(ProjectionTests)
    if len(sys.argv) == 3:
        suite.addTests(spatial_tests())
        suite.addTests(live_replay(Path(sys.argv[1]), sys.argv[2]))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-osm.jsonl", index_sha256=sys.argv[2]))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
