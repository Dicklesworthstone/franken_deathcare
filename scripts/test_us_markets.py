"""Unit tests and pinned offline live CLI replay with SNAPSHOT BULK PROJECTION NEW_DIRECTORY."""
import io
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_markets as market
import us_sites as site

LOG = CommandLog(HERE / "us_markets.py")
CAPTURE = "4c9742d6797641a31fc8eb643316d4ac98c2fa7003b9c849e09252601965a098"
ZIP = "e9539e96ceb91608ad44ab1cfc651d7c1ff9b88bddfe7a8ff64134ccde6e9603"


INDEX = "63ae8420bc3da5a34785850affe4017f93118d58b7f06af542be0adac77d7fb6"
PROJECTION = "2b582bc2ccd2b7a5f76853da5f573a2e6260a8be7e2eea80722e79f4c469a749"


class MarketTests(unittest.TestCase):
    def test_missing_is_not_zero(self):
        row = dict(zip(("est", *market.BANDS), ("11", "0", "4", "3")), naics="812210")
        self.assertEqual(market.establishment(row, "US")["size_20_plus"], 4)
        row["n<5"] = "N"
        self.assertIsNone(market.establishment(row, "12")["size_20_plus"])
        for val in ("3.5", "5", "-1", "a"):
            with self.assertRaises(ValueError):
                market.establishment({**row, "n<5": val}, "US")
        self.assertIsNone(market.amount(""))
        self.assertEqual(market.amount("0"), 0)
        self.assertEqual(market.amount("-2"), -2)
        with self.assertRaises(ValueError):
            market.amount("2.2")

    def test_control_failures(self):
        rows = [dict(geo=geo, naics=code, establishments=51 if geo == "US" else 1)
                for geo in ["US", *site.STATES] for code in market.CODES]
        county = dict(geo="01001", naics="812210", establishments=1)
        control = market.reconcile([*rows, county])
        self.assertEqual(control[2]["unallocated"], 0)
        self.assertEqual(control[3]["unallocated"], 1)
        for broken in (rows[1:], rows[:-1], [*rows, rows[0]], [*rows, dict(county, establishments=2)],
                       [*rows[1:], dict(rows[0], establishments=50)]):
            with self.assertRaises(ValueError):
                market.reconcile(broken)

    def test_bad_schema(self):
        for data in ("a,b\n1,2", "a,a\n1,2", "a,c\n1", "a,c\n1,2,3"):
            with self.assertRaises(ValueError):
                list(market.table(io.StringIO(data), ("a", "c")))

def live_replay(snapshot, bulk, irs, target):
    """Bind the explicit USB inputs to this replay without relying on module globals."""
    class LiveReplay(unittest.TestCase):
        def test_reconcile_live(self):
            args = ["build", str(snapshot), CAPTURE, str(bulk / "cbp23co.zip"), ZIP, str(irs),
                    PROJECTION, str(target)]
            out, observed, _ = LOG.run("offline build", args, dict(exit=0, rows=1, stderr=""), 600)
            self.assertEqual(observed, dict(exit=0, rows=1, stderr=""))
            self.assertEqual(site.decode(out), dict(counts={"cbp": 2122, "org": 9832}, index_sha256=INDEX))
            index = site.decode(site.checked(target / "index.json", INDEX))
            usa = list(site.read_region(target, index, "US"))
            self.assertEqual([(r["establishments"], r["size_20_plus"]) for r in usa],
                             [(15183, 854), (5049, 293)])
            ny = list(site.read_region(target, index, "NY"))
            self.assertEqual([r["establishments"] for r in ny if r.get("geo") == "36001"], [26, 6])
            orgs, controls = [], []
            for state in sorted(site.US):
                for r in site.read_region(target, index, state):
                    if "usd" in r:
                        orgs.append(r)
                    elif len(r["geo"]) == 2:
                        controls.append(r)
            self.assertEqual([sum(r["unallocated"] for r in controls if r["naics"] == c)
                              for c in market.CODES], [1795, 1193])
            self.assertEqual(len({org["id"] for org in orgs}), 9832)
            self.assertFalse(any(set(org) & {"ICO", "STREET", "address"} for org in orgs))
            self.assertEqual(sum(org["usd"]["REVENUE_AMT"] is None for org in orgs), 202)
            self.assertEqual(sum(org["usd"]["REVENUE_AMT"] == 0 for org in orgs), 6767)
            self.assertTrue(any(org["usd"]["ASSET_AMT"] for org in orgs))
            capture = site.Capture(snapshot, CAPTURE)
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                list(market.organizations(capture, irs, "0" * 64))
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                site.checked(bulk / "cbp23co.zip", "0" * 64)

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(MarketTests)
    if len(sys.argv) == 5:
        snapshot, bulk, irs, target = map(Path, sys.argv[1:])
        suite.addTests(live_replay(snapshot, bulk, irs, target))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-markets.jsonl", capture=CAPTURE))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
