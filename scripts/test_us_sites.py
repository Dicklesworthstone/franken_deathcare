"""Run unit tests, plus a logged live replay when given CAPTURE and NEW_USB_DIRECTORY."""
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_sites as sites
from planning_test_log import CommandLog

LOG = CommandLog(HERE / "us_sites.py")
CAPTURE = "4c9742d6797641a31fc8eb643316d4ac98c2fa7003b9c849e09252601965a098"
INDEX = "3cfa3924c8c0d418be78260245d22cdea77ad0428dd1c10f055782f37f32e0cd"


class RecordTests(unittest.TestCase):
    def test_shard_limits(self):
        rows = [{"id": "α"}] * 5
        size = len(sites.encoded(rows[0]))
        for bounds in ((2, 1000), (100, 2 * size)):
            parts = list(sites.chunks(rows, *bounds))
            self.assertEqual([n for n, _ in parts], [2, 2, 1])
            self.assertEqual(b"".join(data for _, data in parts), sites.encoded(rows[0]) * 5)
        with self.assertRaisesRegex(ValueError, "oversized"):
            list(sites.chunks(rows, 3, size - 1))
        self.assertEqual([n for n, _ in sites.chunks([{}] * 100001)], [100000, 1])

    def test_no_silent_coalescing(self):
        with self.assertRaisesRegex(ValueError, "duplicate JSON"):
            sites.decode('{"ok":true,"ok":false}')
        with self.assertRaisesRegex(ValueError, "invalid JSON"):
            sites.decode(b"[")
        record = dict(state="CO", licensetype="FES", licensenumber="5", entityname="A",
                      licensestatusdescription="Active - With Conditions",
                      licensefirstissuedate="2022", licenseexpirationdate="2027")
        row, = sites.credentials("CO", [record, record])
        self.assertEqual(row["rows"], [1, 2])
        self.assertEqual(row["status"], "Active - With Conditions")
        for bad in ({"entityname": "B"}, {"licensetype": "FD"}, {"state": "NY"},
                    {"licensestatusdescription": "Expired"}, {"licensefirstissuedate": "2021"}):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                sites.credentials("CO", [record, {**record, **bad}])
        with self.assertRaises(ValueError):
            sites.credentials("CT", [{"state": "CT", "type": "INDIVIDUAL"}])

    def test_candidates_are_many_to_many(self):
        corp = dict(cemid="0001", county="A", status="Active")
        loc = dict(cemid="0001", cemeteryname="S. Hill", latitude="43", longitude="-74")
        point = dict(id="nsd:1", name="s hill", lat_lon=[43, -74], state="NY", permanent_id_count=1)
        rows = sites.new_york([corp], [loc, loc, {"cemid": "0001"}],
                              [point, dict(point, id="nsd:2"), dict(point, id="nsd:3", lat_lon=[44,-74])])
        self.assertEqual(rows[1]["corporation"], rows[0]["id"])
        self.assertIsNone(rows[3]["lat_lon"])
        self.assertEqual(len(rows[4:]), 4)
        for row in rows[4:]:
            self.assertEqual((row["review"], row["location_matches"], row["point_matches"]),
                             ("unreviewed", 2, 2))
        for corps, location in [([], loc), ([corp, corp], loc), ([corp], dict(loc, latitude=None))]:
            with self.assertRaises(ValueError):
                sites.new_york(corps, [location], [])

    def test_coordinates_and_internal_disk(self):
        for lat, lon in ((True, 0), (0, 181), (float("nan"), 0), (-91, 42)):
            with self.assertRaises(ValueError):
                sites.coordinates(lat, lon)
        with self.assertRaisesRegex(ValueError, "external disk"):
            sites.new_output(HERE / "forbidden")
        for bad in ((True, "0"), ("", "-90"), ("NaN", "1")):
            with self.assertRaises(ValueError):
                sites.optional_point(*bad)

    def test_repeated_id_and_missing_rows(self):
        source = [{"id": "x", "state": "NY"}] * 2
        with self.assertRaisesRegex(ValueError, "duplicate"):
            sites.publish(HERE, source, {})
        with self.assertRaisesRegex(ValueError, "no observations"):
            sites.publish(HERE, [], {})


def live_replay(snapshot, target):
    """Bind the explicit USB inputs to this replay without relying on module globals."""
    class LiveReplay(unittest.TestCase):
        def test_build_search_and_damage(self):
            def run(step, args, count, error=None):
                expected = dict(exit=2 if error else 0, rows=count, stderr="")
                if error:
                    expected["stderr"] = ("usage: us_sites.py [-h] {build,find} ...\n"
                                          "us_sites.py: error: " + error)
                output, observed, _ = LOG.run(step, list(map(str, args)), expected, 360)
                if error:
                    self.assertEqual(output, b"")
                self.assertEqual(observed, expected)
                return [sites.decode(line) for line in output.splitlines()]

            run("wrong capture", ["build", snapshot, "0"*64, target], 0, "size or digest mismatch: SHA256SUMS")
            receipt, = run("national", ["build", snapshot, CAPTURE, target], 1)
            self.assertEqual(receipt, dict(index_sha256=INDEX, counts=dict(nsd=188205, candidate=1153,
                                                                         license=509, corp=1945, location=1767)))
            run("immutable", ["build", snapshot, CAPTURE, target], 0, f"[Errno 17] File exists: '{target}'")
            cmd = ["find", target, INDEX, "NY"]
            result, = run("point", [*cmd, "--id", "nsd:7009627"], 1)
            self.assertEqual(result["permanent_id_count"], 2)
            self.assertEqual([r["id"] for r in run("name", [*cmd, "--name", "Albany Rural"], 4)],
                             ["corp:01001", "location:1", "nsd:6648784", "nsd:6749532"])
            run("no match", [*cmd, "--id", "nsd:0"], 0)
            index = sites.decode(sites.checked(target / "index.json", INDEX))
            counts = {"nsd": 0, "territory": 0, "license_rows": 0, "no_coordinates": 0}
            for state in index["shards"]:
                for r in sites.read_region(target, index, state):
                    kind = r["id"].split(":")[0]
                    if kind == "nsd":
                        counts["nsd" if state in sites.US else "territory"] += 1
                    if kind == "license":
                        counts["license_rows"] += len(r["rows"])
                    if kind == "location" and not r["lat_lon"]:
                        counts["no_coordinates"] += 1
            self.assertEqual(counts, dict(nsd=187992, territory=213, license_rows=580, no_coordinates=2))
            damaged = target.with_name(target.name + "-negative")
            sites.new_output(damaged, snapshot)
            page = "raw/nsd-82010-count.json"
            evidence = sites.Capture(snapshot, CAPTURE)
            (damaged / "raw").mkdir()
            sites.write_new(damaged / "SHA256SUMS", sites.checked(snapshot / "SHA256SUMS", CAPTURE))
            sites.write_new(damaged / page, evidence.read(page) + b" ")
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                sites.Capture(damaged, CAPTURE).read(page)
            sites.write_new(damaged / "index.json", sites.checked(target / "index.json", INDEX))
            query = ["find", damaged, INDEX, "NY", "--id", "nsd:7009627"]
            run("missing shard", query, 0, f"[Errno 2] No such file or directory: '{damaged}/NY-0000.jsonl'")
            sites.write_new(damaged / "NY-0000.jsonl", sites.encoded(result))
            run("truncated shard", query, 0, "size or digest mismatch: NY-0000.jsonl")

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(RecordTests)
    if len(sys.argv) == 3:
        snapshot, target = map(Path, sys.argv[1:])
        suite.addTests(live_replay(snapshot, target))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-sites.jsonl", capture=CAPTURE))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
