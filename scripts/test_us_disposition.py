"""Source and table checks. Pass --verify SOURCE_DIRECTORY for a real offline extraction."""
import csv
from pathlib import Path
import sys
import tomllib
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/"planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_disposition as source
from us_disposition import site

LOG = CommandLog(HERE/"us_disposition.py")


def _formats():
    # Distinct cells let the test detect shifts between columns, including around DC.
    labels = sorted(source.NAMES)
    rows = [(name, f"{i+20}.5%") for i, name in enumerate(labels)]
    linear = [source.PAGE, source.HEADING, source.COLUMNS]+[" ".join(r) for r in rows]
    split = [("State", "Cremation Rate"), *rows[:26]]
    layout = [source.HEADING]+["   ".join(row+(rows[26+i] if i < 25 else ()))
                              for i, row in enumerate(split)]+[source.PAGE]
    return linear, layout, {source.NAMES[v]: 205+10*k for k, v in enumerate(labels)}


class Tables(unittest.TestCase):
    def test_independent_columns_and_state_order(self):
        linear, layout, expected = _formats()
        self.assertEqual(source._page("\n".join(linear)), expected)
        self.assertEqual(source._columns("\n".join(layout)), expected)
        self.assertEqual(len(expected), 51)
        self.assertEqual(expected["DC"], 285)
        self.assertEqual(expected["WY"], 705)
        with self.assertRaisesRegex(ValueError, "historical"):
            source.evidence(expected)

    def test_bad_labels_order_truncation_and_percent(self):
        linear, layout, _ = _formats()
        for lines, parse in ((linear, source._page), (layout, source._columns)):
            text = "\n".join(lines)
            for bad in ("Texas", "Puerto Rico", "District"):
                with self.assertRaises(ValueError):
                    parse(text.replace("District of Columbia", bad))
            for bad in ("-20%", "1.15%", "25", "101%", "0.33", "20%*"):
                with self.assertRaises(ValueError):
                    parse(text.replace("20.5%", bad))
            for rows in (lines[:-1], lines[:4]+lines[5:], lines[:5]+lines[4:],
                         lines[:6]+lines[6:8][::-1]+lines[8:], ["other", *lines]):
                with self.assertRaises(ValueError):
                    parse("\n".join(rows))

    def test_admission_and_source_changes(self):
        self.assertEqual(source._registry()["exclusions"], source.EXCLUSIONS)
        common = dict(id="6.04", tier="T0", publisher="US EPA", access="PDF")
        registry = dict(common, name=source.TITLE, verification="V", status="active", fact=True,
                        milestone="M0", disposition="Admitted")
        row = dict(common, source=source.TITLE, url=source.URL, format="PDF", status="V",
                   licence="public domain (NFDA-derived rates cite)", role="CAL")
        for r, c, e in (([], [row], []), ([registry], [], []), ([registry]*2, [row], []),
                        ([dict(registry, fact=False)], [row], []), ([registry], [dict(row, url="")], []),
                        ([dict(registry, tier="T2")], [row], []), ([registry], [dict(row, role="VAL")], []),
                        ([registry], [row], [dict(source_id="6.04")])):
            with self.assertRaises(ValueError):
                source._admitted(r, c, e)
        for rates in (None, {}, {"TX": 491}, {k: True for k in site.US}):
            with self.assertRaises(ValueError):
                source.evidence(rates)

    def test_untouched_row_identity_even_when_approval_fields_match(self):
        with (HERE.parent/"registries/sources.toml").open("rb") as handle:
            registry = next(v for v in tomllib.load(handle)["source"] if v["id"] == source.SOURCE)
        catalog = HERE.parent/"planning/research/R6_public_data_catalog.csv"
        with catalog.open(encoding="utf-8", newline="") as handle:
            row = next(v for v in csv.DictReader(handle) if v["id"] == source.SOURCE)
        self.assertEqual(source._admitted([registry], [row], []), source._registry())
        for changed, data in ((dict(registry, fact=1), row), (dict(registry, anchors=[]), row),
                              (registry, dict(row, temporal_cadence="1999")),
                              (registry, dict(row, geo_granularity="company bookings"))):
            with self.assertRaisesRegex(ValueError, "scope"):
                source._admitted([changed], [data], [])


def _live(directory):
    class Live(unittest.TestCase):
        def test_independent_pdf_and_command(self):
            result, receipt, _ = LOG.run("EPA 6.04", ["verify", str(directory)],
                                          dict(exit=0, rows=1, stderr=""), 60, source_sha256=source.PDF)
            self.assertEqual(receipt, LOG.events[-1]["expected"])
            parsed = site.decode(result)
            self.assertEqual(parsed, source.read(directory))
            rates = parsed["per_thousand"]
            self.assertEqual(set(rates), site.US)
            self.assertEqual({k: rates[k] for k in ("AL", "DC", "MS", "NV", "TX", "WA", "WY")},
                             dict(AL=350, DC=533, MS=295, NV=807, TX=491, WA=804, WY=730))
            self.assertEqual((min(rates.values()), max(rates.values())), (295, 807))
            with self.assertRaisesRegex(ValueError, "historical"):
                source.evidence(dict(rates, TX=492))
            with self.assertRaisesRegex(ValueError, "digest"):
                source._extract((directory/"section29.pdf").read_bytes()[:-1])

        def test_capture_cannot_overwrite(self):
            with self.assertRaisesRegex(ValueError, "fresh"):
                source.capture(directory)

    return Live


if __name__ == "__main__":
    if sys.argv[1:2] == ["--verify"] and len(sys.argv) == 3:
        capture = Path(sys.argv[2])
        suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromTestCase(c)
                                   for c in (Tables, _live(capture)))
        sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-disposition.jsonl",
                               pdf_sha256=source.PDF, table_sha256=source.TABLE))
    unittest.main()
