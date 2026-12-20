"""Run with CBP_DIRECTORY CAPTURE CAPTURE_PIN NEW_OUTPUT for logged real CLI replays."""
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_license_review as review
import us_sites as site
from planning_test_log import CommandLog

LOG = CommandLog(HERE / "us_license_review.py")


def control_rows():
    for code, count in [("812210", 5), ("812220", 2)]:
        yield dict(geo="US", state="US", naics=code, establishments=51 * count, row=1)
        for i, (fips, state) in enumerate(site.STATES.items(), 1):
            yield dict(geo=fips, state=state, naics=code, establishments=count, row=i)


class ReviewTests(unittest.TestCase):
    def test_controls_reject_duplicate_missing_wrong_grain_and_offsetting_changes(self):
        rows = list(control_rows())
        for bad in [rows[1:], rows + rows[-1:], [*rows[:-1], dict(rows[-1], geo="56001")],
                    [dict(rows[0], establishments=256), *rows[1:52],
                     dict(rows[52], establishments=101), *rows[53:]],
                    [*rows[:-1], dict(rows[-1], state="DC")],
                    [*rows[:-1], dict(rows[-1], establishments=True)]]:
            with self.assertRaises(ValueError):
                review.reconcile(bad)

    def test_unknown_and_access_constraints(self):
        states = review.priorities(review.reconcile(control_rows()), review.registry()[0], {})
        self.assertEqual([s["rank"] for s in states], list(range(1, 52)))
        self.assertEqual([s["state"] for s in states], sorted(site.US))
        self.assertTrue(all(s["observations"] is None for s in states))
        lanes = {s["state"]: s["lanes"] for s in states}
        self.assertEqual(lanes["NY"][0]["policy"], "Aggregate only")
        self.assertEqual(lanes["MN"][0]["policy"], "Manual roster check")
        self.assertEqual(lanes["IL"][0]["policy"], "Separate ODbL store")
        self.assertIn("request", lanes["FL"][0]["access"])
        self.assertEqual(lanes["DC"], [])

    def test_no_priority_credit_for_unnumbered_or_other_class(self):
        cbp, catalog = review.reconcile(control_rows()), review.registry()[0]
        ct = dict(source="3.08", counts={"FH": (2, 1), "CREM": (1, 1)},
                  numbered={"CREM": 1}, unnumbered={"FH": 2})
        states = review.priorities(cbp, catalog, {"CT": ct})
        self.assertTrue(all(s["missing_funeral_roster"] for s in states))
        with self.assertRaisesRegex(ValueError, "outside roster"):
            review.priorities(cbp, catalog, {"NY": ct})
        with self.assertRaisesRegex(ValueError, "together"):
            review.build(HERE, HERE, HERE)

    def test_reject_wrong_archive(self):
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            site.checked(Path(__file__).resolve(), review.PINS["st"])

    def test_embedded_names_are_text(self):
        payload = {"name": "A </script><script> & B\nC"}
        page = review._render(payload)
        self.assertEqual(page.count(b"</script>"), 2)
        self.assertEqual(site.decode(page.split(b'application/json">', 1)[1].split(b"</script>", 1)[0]),
                         payload)


def live_replay(directory, capture, pin, output):
    class LiveReplay(unittest.TestCase):
        def run_build(self, step, destination, include_boards):
            args = [str(directory), str(destination)]
            if include_boards:
                args += ["--boards", str(capture), pin]
            expected = dict(exit=0, rows=1, stderr="")
            raw, observed, _ = LOG.run(step, args, expected, 600)
            self.assertEqual(observed, expected)
            receipt = site.decode(raw)
            index = site.decode(site.checked(destination / "states.json", receipt["states_sha256"]))
            self.assertEqual(index["html_sha256"], receipt["html_sha256"])
            html = site.checked(destination / "index.html", receipt["html_sha256"])
            self.assertIn(b"connect-src 'none'", html)
            payload = site.decode(html.split(b'id="data" type="application/json">', 1)[1].split(b"</script>", 1)[0])
            for key in ("states", "national", "provenance"):
                self.assertEqual(payload[key], index[key])
            return receipt, payload

        def test_all_states_without_capture(self):
            target = output.with_name(output.name + "-census")
            receipt, data = self.run_build("Census only", target, False)
            self.assertEqual((receipt["jurisdictions"], receipt["gaps"]), (51, 51))
            self.assertEqual(data["records"], [])
            self.assertTrue(all(s["observations"] is None for s in data["states"]))
            self.assertEqual({s["state"] for s in data["states"]}, site.US)
            self.assertEqual([(s["state"], s["cbp"]["812210"]["employers"]) for s in data["states"][:3]],
                             [("NY", 1027), ("TX", 982), ("PA", 966)])
            for code, n in [("812210", 15183), ("812220", 5049)]:
                self.assertEqual(sum(s["cbp"][code]["employers"] for s in data["states"]), n)
                self.assertEqual(data["national"][code]["employers"], n)

        def test_review_with_board_evidence(self):
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                review.build(directory, output, capture, "0" * 64)
            self.assertFalse(output.exists())
            receipt, data = self.run_build("Business review", output, True)
            other = output.with_name(output.name + "-repeat")
            self.assertEqual(self.run_build("Review replay", other, True), (receipt, data))
            self.assertEqual(data["provenance"]["capture_sha256"], pin)
            self.assertEqual(receipt["gaps"], 49)
            self.assertEqual([s["rank"] for s in data["states"]], list(range(1, 50)) + [None, None])
            scopes = {s["state"]: s["observations"] for s in data["states"]}
            self.assertEqual({k for k, v in scopes.items() if v is not None}, {"CT", "CO"})
            records = {r["id"]: r for r in data["records"]}
            self.assertEqual(len(records), len(data["records"]))
            self.assertEqual(sum(r["code"] is not None for r in records.values()), receipt["numbered"])
            self.assertEqual(sum(r["code"] is None for r in records.values()), receipt["unnumbered"])
            for state in ("CT", "CO"):
                for kind, counts in scopes[state].items():
                    group = [r for r in records.values() if r["state"] == state and r["license_class"] == kind]
                    if counts is None:
                        self.assertEqual(group, [])
                        continue
                    self.assertEqual(sum(len(v["rows"]) for r in group for v in r["versions"]), counts["rows"])
                    self.assertEqual(sum(bool(r["code"]) for r in group), counts["numbered"])
            for r in records.values():
                for v in r["versions"]:
                    for key in v.get("same_address_review", []):
                        self.assertNotEqual(key, r["id"])
                        self.assertTrue(any(r["id"] in peer["same_address_review"]
                                            for peer in records[key]["versions"]))

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(ReviewTests)
    if len(sys.argv) == 5:
        suite.addTests(live_replay(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4])))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-license-review.jsonl",
                               census=review.PINS, capture=sys.argv[3]))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
