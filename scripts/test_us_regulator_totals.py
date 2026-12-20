"""Pass NEW_EXTERNAL_DIRECTORY for logged CLI replays on the six official endpoints."""
from pathlib import Path
import sys
import tomllib
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_regulator_totals as totals
import us_sites as site
from planning_test_log import CommandLog

LOG = CommandLog(HERE / "us_regulator_totals.py")


def layer_inputs():
    fields = [dict(name=k, type="esriFieldTypeOID" if k == "FID" else "esriFieldTypeString")
              for k in totals.FIELDS]
    layer = dict(id=0, name="mortuaries", type="Feature Layer", description="Updated 07/20/2026.",
                 fields=fields, maxRecordCount=2000)
    ids = dict(objectIdFieldName="FID", objectIds=list(range(62)))
    features = [dict(attributes=dict(FID=i, State="NY", Fac_Type="mortuary", FIPS=code,
                                     Capacity=["0", "2", None, ""][i] if i < 4 else "-"))
                for i, code in enumerate(sorted(totals.COUNTIES))]
    return layer, 62, ids, dict(fields=fields, features=features)


def transcript(last="--"):
    rows = [f"{j + 1000} Unit {last}" for j in range(214)]
    pages = [rows[:43], rows[43:87], rows[87:131], rows[131:175], rows[175:]]
    pages[0].insert(0, "License # Name #")
    return ["\n".join(page) for page in pages]


class RegulatorTests(unittest.TestCase):
    def test_source_eligibility_and_projection(self):
        path = HERE.parent / "registries/sources.toml"
        rows = [r for r in tomllib.loads(path.read_text())["source"] if r["id"] in totals.SOURCES]
        for key, value in [("publisher", "other"), ("tier", "T0"), ("access", "lookup"),
                           ("status", "retired"), ("disposition", "Excluded"), ("verification", "P")]:
            with self.assertRaises(ValueError):
                totals._check_sources([dict(rows[0], **{key: value}), rows[1]], [])
        for bad in [rows[:1], rows + rows]:
            with self.assertRaises(ValueError):
                totals._check_sources(bad, [])
        with self.assertRaisesRegex(ValueError, "excluded"):
            totals._check_sources(rows, [{"source_id": "3.03"}])
        sources = totals._provenance()["inputs"]
        self.assertEqual(set(sources), set(totals.PINS))
        self.assertEqual(sources["features"]["url"], totals.NY + "/query?where=1%3D1&returnGeometry=false"
                         "&outFields=FID%2CFac_Type%2CState%2CFIPS%2CCapacity&f=json")
        for response in (b"invalid200", b"301", b""):
            with self.assertRaisesRegex(ValueError, "source drift"):
                totals._verified("2024", response)

    def test_feature_coverage_and_unknowns(self):
        ny = totals.new_york(*layer_inputs())
        self.assertEqual(ny["state"], dict(features=62, capacity_missing=60, capacity_numeric=2, capacity_zero=1))
        self.assertEqual(ny["counties"]["36001"]["capacity_zero"], 1)
        self.assertIsNone(ny["capacity_estimate"])
        with self.assertRaisesRegex(ValueError, "county FIPS"):
            totals.show(HERE, "", "36002")

    def test_layer_drift_and_truncation(self):
        layer, count, ids, page = layer_inputs()
        for bad in (dict(layer, description="Updated 02/30/2026."), dict(layer, name="other"),
                    dict(layer, description="Updated 07/21/2026."), dict(layer, maxRecordCount=61)):
            with self.assertRaises(ValueError):
                totals.new_york(bad, count, ids, page)
        for bad in (True, 61, -1, 62.0):
            with self.assertRaises(ValueError):
                totals.new_york(layer, bad, ids, page)
        for bad in (dict(page, fields=page["fields"][:-1]), dict(page, features=page["features"][:-1]),
                    dict(page, exceededTransferLimit=True), dict(page, fields=page["fields"] * 2)):
            with self.assertRaises(ValueError):
                totals.new_york(layer, count, ids, bad)
        for bad in ([0] * count, list(range(1, 63)), [False, *range(1, 62)]):
            with self.assertRaises(ValueError):
                totals.new_york(layer, count, dict(ids, objectIds=bad), page)

    def test_invalid_features(self):
        for edit in (dict(FID=1), dict(FID=False), dict(State="NJ"), dict(FIPS="36002"),
                     dict(FIPS="36003"), dict(Fac_Type="other"), dict(Capacity="-1"),
                     dict(Capacity="Unknown"), dict(Capacity=0), dict(extra=True)):
            layer, count, ids, page = layer_inputs()
            page["features"][0]["attributes"].update(edit)
            with self.assertRaises(ValueError):
                totals.new_york(layer, count, ids, page)

    def test_texas_missing_zero_and_conflict(self):
        for token, expected in [("--", None), ("0", 0), ("4", 856)]:
            pages = transcript(token)
            result = totals.texas(2024, pages, pages)
            self.assertEqual(result["measured"]["reported_episodes"], expected)
            self.assertEqual(result["measured"]["zero"], 214 if token == "0" else 0)
            self.assertEqual(result["measured"]["missing"], 214 if token == "--" else 0)
            self.assertEqual(result["r6"]["status"], "conflict")
            self.assertIsNone(result["calibration_estimate"])

    def test_report_drift_duplicates_counts_and_decoder_disagreement(self):
        good = transcript("5")
        for year in (2022, 2023, 2024.0, "2024"):
            with self.assertRaises(ValueError):
                totals.texas(year, good, good)
        for bad in (good[1:], good + [""], [good[0].replace("License", "Number"), *good[1:]]):
            with self.assertRaises(ValueError):
                totals.texas(2024, bad, bad)
        for change in ("1001 Unit 5", "1000 Unit -1", "1000 Unit 1.5", "1000 Unit", "1000 Unit Not Reported"):
            bad = [good[0].replace("1000 Unit 5", change), *good[1:]]
            with self.assertRaises(ValueError):
                totals.texas(2024, bad, bad)
        for change in ("1000 Unit 6", "9999 Unit 5"):
            bad = [good[0].replace("1000 Unit 5", change), *good[1:]]
            with self.assertRaisesRegex(ValueError, "decoders disagree"):
                totals.texas(2024, good, bad)
        for args in [(210, 211, 10, 214), (1, 0, None, 214), (1, 0, 0, 214), (0, 0, 0, 214)]:
            with self.assertRaises(ValueError):
                totals._tx_summary(2024, *args)


def live_replay(output):
    class LiveReplay(unittest.TestCase):
        def command(self, step, args, error=False):
            expected = dict(exit=2 if error else 0, rows=0 if error else 1, stderr="")
            if error:
                expected["stderr"] = ("usage: us_regulator_totals.py [-h] {capture,show} ...\n"
                                      "us_regulator_totals.py: error: regulator verification failed (ValueError)")
            out, observed, _ = LOG.run(step, list(map(str, args)), expected, 240)
            self.assertEqual(observed, expected)
            if error:
                self.assertEqual(out, b"")
            else:
                return site.decode(out)

        def test_both_regulators_twice_and_offline_queries(self):
            first = self.command("Internal capture", ["capture", output])
            other = output.with_name(output.name + "-repeat")
            repeat = self.command("Independent recapture", ["capture", other])
            self.assertEqual(first["moments_sha256"], repeat["moments_sha256"])
            self.assertNotEqual(first["receipt_sha256"], repeat["receipt_sha256"])
            for folder in (output, other):
                self.assertEqual({p.name for p in folder.iterdir()}, {"moments.json", "receipt.json"})
            args = ["show", output, first["receipt_sha256"]]
            self.command("Wrong receipt", ["show", output, "0" * 64], True)
            data = self.command("Offline aggregate", args)
            self.assertEqual(data, site.decode(site.checked(other / "moments.json", first["moments_sha256"])))
            self.assertEqual(data["rights"]["obligations"], ["NoRedistribution"])
            self.assertFalse(data["rights"]["public"])
            self.assertEqual(data["NY"]["state"], dict(features=1544, capacity_numeric=0,
                                                       capacity_zero=0, capacity_missing=1544))
            self.assertEqual(len(data["NY"]["counties"]), 62)
            county = self.command("County 36001", [*args, "--county", "36001"])
            self.assertEqual(county["observed"], data["NY"]["counties"]["36001"])
            self.assertEqual(county["observed"]["features"], 37)
            tx = data["TX"]
            for year, rows, known, zero, total in [("2023", 205, 204, 5, 131944), ("2024", 214, 211, 6, 132499)]:
                self.assertEqual(tx[year]["measured"], dict(rows=rows, numeric=known, missing=rows-known,
                                                           zero=zero, reported_episodes=total))
                self.assertEqual((tx[year]["unit"], tx[year]["stage"]), ("ServiceEpisodes", "Cremation"))
                self.assertIsNone(tx[year]["calibration_estimate"])
            self.assertIsNone(tx["2023"]["r6"])
            self.assertEqual(tx["2024"]["r6"]["status"], "conflict")
            self.assertEqual(tx["2024"]["r6"]["observed_minus_reference"], dict(rows=4, numeric=3,
                                                                                reported_episodes=1474))
            receipt = site.decode(site.checked(output / "receipt.json", first["receipt_sha256"]))
            for key in ("extra", "decision", "rights", "date", "damage"):
                target = output.with_name(output.name + "-" + key)
                site.new_output(target, output)
                target.chmod(0o700)
                changed = site.decode(site.encoded(data))
                evidence = site.decode(site.encoded(receipt))
                if key == "extra":
                    changed["NY"]["counties"]["36001"]["extra"] = 1
                elif key == "decision":
                    changed["TX"]["2024"]["r6"]["status"] = "matched"
                elif key == "rights":
                    changed["rights"]["public"] = True
                elif key == "date":
                    evidence["fetched_utc"]["ids"] = "2026-02-30T12:00:00+00:00"
                raw = site.encoded(changed)
                site.write_new(target / "moments.json", raw[:-1] if key == "damage" else raw)
                evidence["moments_sha256"] = site.digest(raw)
                pin = site.write_new(target / "receipt.json", site.encoded(evidence))
                self.command("Reject " + key, ["show", target, pin], True)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(RegulatorTests)
    if len(sys.argv) == 2:
        suite.addTests(live_replay(Path(sys.argv[1])))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-regulator-totals.jsonl",
                               sources=totals.PINS))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
