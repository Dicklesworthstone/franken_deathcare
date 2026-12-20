"""County unit tests; supply COUNTY_DIRECTORY and NEW_BROWSER_DIRECTORY for a logged full replay."""
import base64
import gzip
from pathlib import Path
import sys
import unittest
from collections import Counter

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_counties as geo
import us_sites as site
from planning_test_log import CommandLog

LOG = CommandLog(HERE / "us_counties.py")


def square(lo, hi):
    return [(lo, lo), (lo, hi), (hi, hi), (hi, lo), (lo, lo)]


class GeographyTests(unittest.TestCase):
    def test_state_inference_is_explicit_and_requires_unique_interior(self):
        shapes = [("01001", "A", (0, 0, 2, 2), [square(0, 2)]),
                  ("01003", "B", (1, 1, 3, 3), [square(1, 3)])]
        rows = [dict(state=None, id=str(i), lat_lon=p) for i, p in
                enumerate([(0.5, 0.5), (0, 0), (1.5, 1.5), (4, 4), None, (0.5, 0.5)])]
        rows[-1]["state"] = "NY"
        default = rows[0].copy()
        geo.locate([default], shapes)
        self.assertEqual((default["state"], default["geography"]), (None, "state_conflict"))
        geo.locate(rows, shapes, infer_missing_state=True)
        self.assertEqual([r["state"] for r in rows], ["AL", None, None, None, None, "NY"])
        self.assertEqual([r["county_fips"] for r in rows], ["01001"] + [None] * 5)
        self.assertEqual([r["geography"] for r in rows],
                         ["interior", "boundary", "overlap", "outside", "unlocated", "state_conflict"])

    def test_outline_only(self):
        self.assertEqual(geo.outline(square(0, 1)), [0,0, 0,1000, 1000,1000, 1000,0, 0,0])
        self.assertEqual(geo.outline(square(0, 0.001)), [])

    def test_holes_disjoint_islands_and_edge_margin(self):
        bands = geo.edges([square(0, 3), square(1, 2), square(4, 5)])
        for x, y, result in [(0.5, 1, "inside"), (1.5, 1.5, "outside"), (3.5, 3.5, "outside"),
                             (4.5, 4.5, "inside"), (1, 1, "boundary"), (2, 1.5, "boundary"),
                             (1.5, 2.00005, "boundary"), (3.00005, 0.5, "boundary"),
                             (2, -0.00005, "boundary"), (1.5, 2.0002, "inside")]:
            self.assertEqual(geo.membership(bands, x, y), result)
        diagonal = geo.edges([[(0, 0), (1, 1), (1, 0), (0, 0)]])
        self.assertEqual(geo.membership(diagonal, 0.5, 0.50002), "boundary")

    def test_abstention(self):
        shapes = [("01001", "A", (0, 0, 2, 2), [square(0, 2)]),
                  ("01003", "B", (1, 1, 3, 3), [square(1, 3)])]
        records = [dict(state="AL", lat_lon=p, id=str(i)) for i, p in
                   enumerate([None, (0, 0), (2.5, 2.5), (1.5, 1.5), (4, 1), (0.5, 0.5)])]
        records[-1]["state"] = "NY"
        self.assertEqual(geo.locate(records, shapes), {"01001": "A", "01003": "B"})
        self.assertEqual([r["county_fips"] for r in records], [None, None, "01003", None, None, None])
        self.assertEqual([r["geography"] for r in records],
                         ["unlocated", "boundary", "interior", "overlap", "outside", "state_conflict"])
        self.assertEqual(records[3]["possible_counties"], ["01001", "01003"])
        with self.assertRaisesRegex(ValueError, "repeated"):
            geo.locate([], shapes * 2)

    def test_tamper_and_invalid_query(self):
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            list(geo.polygons(Path(__file__).resolve()))
        with self.assertRaisesRegex(ValueError, "invalid FIPS"):
            geo.lookup(HERE, "", "99999", None)

INDEX = "838648d70cbe4dd961afc08faf8716523245a83c26eaa0185984ed60442ab4dd"


def live_replay(folder, target):
    """Bind the explicit USB inputs to this replay without relying on module globals."""
    class LiveReplay(unittest.TestCase):
        def test_county_search(self):
            args = ["find", str(folder), INDEX, "36001", "--name", "Albany Rural"]
            output, observed, _ = LOG.run("Albany lookup", args, dict(exit=0, rows=5, stderr=""), 300)
            self.assertEqual(observed, dict(exit=0, rows=5, stderr=""))
            rows = [site.decode(line) for line in output.splitlines()]
            self.assertEqual([r["id"] for r in rows], ["county:36001", "location:1", "corp:01001",
                                                       "nsd:6648784", "nsd:6749532"])
            self.assertEqual(rows[0]["county_employers"], {"812210": 26, "812220": 6})
            self.assertEqual(rows[1]["parcel"], "44.3-1-1")
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                geo.lookup(folder, "0"*64, "36001", None)

        def test_all_counties_and_browser(self):
            index = site.decode(site.checked(folder / "index.json", INDEX))
            args = ["browser", str(folder), INDEX, str(target)]
            out, observed, _ = LOG.run("US offline browser", args, dict(exit=0, rows=1, stderr=""), 600)
            self.assertEqual(observed, dict(exit=0, rows=1, stderr=""))
            page = site.checked(target / "index.html", site.decode(out)["html_sha256"])
            payload = site.decode(page.split(b'id="data">', 1)[1].split(b'</script>', 1)[0])
            self.assertEqual(set(payload), site.US)
            self.assertIn(INDEX.encode(), page)
            counted = Counter()
            totals = Counter()
            states = Counter()
            for state, block in payload.items():
                records = site.decode(gzip.decompress(base64.b64decode(block, validate=True)))
                profile = {r["county_fips"]: r for r in records if r["id"].startswith("county:")}
                self.assertTrue(all(c["outlines"] for c in profile.values()))
                points = Counter()
                for row in records:
                    self.assertEqual(row["state"], state)
                    kind = row["id"].split(":")[0]
                    totals[kind] += 1
                    if "geography" in row:
                        counted[row["geography"]] += 1
                        if row["geography"] == "interior":
                            self.assertIn(row["county_fips"], profile)
                            points[row["county_fips"], kind] += 1
                        else:
                            self.assertIsNone(row["county_fips"])
                    if kind == "cbp" and len(row["geo"]) == 2:
                        code = row["naics"]
                        subtotal = sum(c["county_employers"][code] or 0 for c in profile.values())
                        self.assertEqual(subtotal + row["unallocated"], row["establishments"])
                        states[code] += row["establishments"]
                self.assertEqual(points, Counter({(fips, k): v for fips, c in profile.items()
                                                  for k, v in c["points"].items()}))
            self.assertEqual(totals, index["counts"])
            self.assertEqual((totals["county"], totals["nsd"], totals["epa"]), (3144, 187992, 3642))
            self.assertEqual(states, {"812210": 15183, "812220": 5049})
            self.assertEqual(counted, dict(boundary=186, interior=193178, outside=1, state_conflict=34,
                                           unlocated=2))

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(GeographyTests)
    if len(sys.argv) == 3:
        folder, target = map(Path, sys.argv[1:])
        suite.addTests(live_replay(folder, target))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-counties.jsonl", index_sha256=INDEX))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
