"""Offline unit tests and optional full ECHO replay with ZIP NEW_DIRECTORY."""
import csv
import io
from pathlib import Path
import sys
import unittest
from collections import Counter

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_facilities as epa
import us_sites as site

LOG = CommandLog(HERE / "us_facilities.py")
PIN = "6604c4190c130e8a0bc3d9e28cbd9009f8bb2bc50f0a77a81d76dde568999f95"


def record(**extras):
    row = dict.fromkeys(epa.FIELDS, "")
    row.update(REGISTRY_ID="110000000001", FAC_STATE="NY", FAC_NAME="Memorial")
    row.update(extras)
    return row


class FacilityTests(unittest.TestCase):
    def test_reason_and_animal_terms(self):
        self.assertIsNone(epa.candidate(record(FAC_NAME="Funerality", FAC_NAICS_CODES="8122109"), 1))
        r = epa.candidate(record(FAC_NAME="PET CREMATORY", CAA_NAICS="812210 812220",
                                 FAC_SIC_CODES="7261", AIR_IDS="X"), 1)
        self.assertEqual(r["selected"], dict(naics=["812210", "812220"], sic=["7261"], words=["crematory"]))
        self.assertTrue(r["animal_term"])
        self.assertEqual(r["review"], "unreviewed")
        self.assertIn("missing_point", r["gaps"])
        self.assertFalse({"operating", "capacity", "retorts"} & set(r))
        self.assertEqual(r["programs"], {"AIR_IDS": "X"})
        for name in ("Cemeteries", "Funeral Home", "Mortuary", "Cremations", "Crematorium"):
            self.assertIsNotNone(epa.selection(record(FAC_NAME=name)))

    def test_invalid_rows(self):
        for extras in (dict(REGISTRY_ID="12"), dict(FAC_LAT="45"), dict(FAC_LONG="181", FAC_LAT="0")):
            with self.assertRaises(ValueError):
                epa.candidate(record(FAC_NAME="Cemetery", **extras), 1)
        for csv_text in ("", "a,b\n1,2\n", ",".join(epa.FIELDS) + "\n1,2\n"):
            with self.assertRaises(ValueError):
                epa.extract(io.StringIO(csv_text))

    def test_quarantine_and_duplicate(self):
        data = io.StringIO()
        writer = csv.DictWriter(data, fieldnames=epa.FIELDS)
        writer.writeheader()
        good = record(CAA_SICS="6553", FAC_LAT="40", FAC_LONG="-78")
        writer.writerows([good, record(FAC_NAME="Cemetery", REGISTRY_ID=""), record()])
        n, hits, gaps = epa.extract(io.StringIO(data.getvalue()))
        self.assertEqual((n, len(hits), len(gaps)), (3, 1, 1))
        self.assertEqual(gaps[0]["id"], "unlinked:2")
        self.assertEqual(hits[0]["lat_lon"], [40, -78])
        writer.writerow(good)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            epa.extract(io.StringIO(data.getvalue()))

def live_replay(archive, target):
    """Bind the explicit USB inputs to this replay without relying on module globals."""
    class LiveReplay(unittest.TestCase):
        def test_full_export(self):
            out, observed, _ = LOG.run("EPA", [str(archive), PIN, str(target)],
                                       dict(exit=0, rows=1, stderr=""), 600)
            self.assertEqual(observed, dict(exit=0, rows=1, stderr=""))
            pin = "cc7eaae02cae83ca7a6e6216ba499baa07ce4c435956ba0d199157a8196c29db"
            self.assertEqual(site.decode(out), dict(counts={"epa": 3651}, index_sha256=pin,
                                                   rows=3247913, unlinked=70))
            index = site.decode(site.checked(target / "index.json", pin))
            metadata = index["provenance"]
            quarantined = site.decode(site.checked(target / "unlinked.json", metadata["unlinked_sha256"]))
            self.assertEqual(sum(r["registry"] is None for r in quarantined), 9)
            self.assertEqual(sum("unresolved_state" in r["gaps"] for r in quarantined), 61)
            records = []
            for state in sorted(site.US):
                rows = list(site.read_region(target, index, state))
                totals = metadata["by_state"][state]
                self.assertEqual(len(rows), totals["candidates"])
                self.assertEqual(Counter(k for r in rows for k in r["programs"]), totals["programs"])
                records.extend(rows)
            self.assertEqual(len({r["registry"] for r in records}), 3642)
            self.assertEqual(sum("AIR_IDS" in r["programs"] for r in records), 2196)
            self.assertEqual(sum(r["animal_term"] for r in records), 385)
            self.assertTrue(all(r["review"] == "unreviewed" for r in records))

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(FacilityTests)
    if len(sys.argv) == 3:
        archive, target = map(Path, sys.argv[1:])
        suite.addTests(live_replay(archive, target))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-facilities.jsonl", archive=PIN))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
