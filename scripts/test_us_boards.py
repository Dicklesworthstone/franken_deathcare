"""Portable tests. Append CAPTURE CAPTURE_SHA256 NEW_INDEX for logged offline replay."""
from collections import Counter
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from urllib.parse import parse_qs, urlsplit

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_boards as board
import us_sites as site
from planning_test_log import CommandLog

LOG = CommandLog(HERE / "us_boards.py")
DAY = "2026-12-20"
CT = dict(state="CT", type="BUSINESS", credentialid="1", row_id="a", businessname="A Co",
          credentialtype="FH", fullcredentialcode="FH.01", active="1", status="ACTIVE",
          address="12 Example St.", city="Example", issuedate="2020-01-01",
          effectivedate="2026-01-01", expirationdate=DAY)
CO = dict(state="CO", row_id="a", entityname="A Co", licensetype="FES", licensenumber="01",
          licensestatusdescription="Active - With Conditions", mailzipcode="80000",
          licensefirstissuedate="2018-01-01", licenselastreneweddate="2024-12-01",
          licenseexpirationdate="2025-11-30T00:00:00.000")


def response(state, rows, offset=0):
    raw = site.encoded(rows)
    return dict(url=board.query(state, offset), body=raw.decode(), sha256=site.digest(raw))


class BoardTests(unittest.TestCase):
    def test_business_fields_and_filters(self):
        for state in board.BOARDS:
            args = parse_qs(urlsplit(board.query(state, 500)).query)
            self.assertEqual(args["$order"], [":id"])
            self.assertEqual(args["$offset"], ["500"])
            self.assertIn("state='" + state + "'", args["$where"][0])
            self.assertFalse({"name", "firstname", "lastname", "email", "phone"}
                             & set(args["$select"][0].split(",")))
        for row in [dict(CT, type="INDIVIDUAL"), dict(CT, credentialtype="FD"),
                    dict(CT, state="NY"), dict(CT, businessname=" "), dict(CT, name="unexpected"),
                    dict(CT, fullcredentialcode="CREM.5"), dict(CO, licensenumber="FES"),
                    dict(CO, firstname="unexpected"), dict(CO, licensetype="FD"),
                    dict(CO, licensenumber=""), dict(CO, entityname=None)]:
            with self.subTest(keys=row.keys()), self.assertRaises(ValueError):
                board.observation("CT" if "type" in row else "CO", row, DAY)
        with self.assertRaisesRegex(ValueError, "external disk"):
            board.capture(HERE / "internal-output")

    def test_date_screen_preserves_board_status(self):
        self.assertEqual(board.observation("CT", CT, DAY)["flags"], [])
        value = board.observation("CO", CO, DAY)
        self.assertEqual(value["status"], CO["licensestatusdescription"])
        self.assertEqual(value["flags"], ["conditional", "past_expiration", "status_date_conflict"])
        expired = board.observation("CO", dict(CO, licensestatusdescription="Expired"), DAY)
        self.assertEqual(expired["flags"], ["not_active_marker", "past_expiration"])
        future = board.observation("CT", dict(CT, effectivedate="2027-01-01"), DAY)
        self.assertEqual(future["flags"], ["future_date", "date_order_conflict"])
        undated = CT.copy()
        del undated["expirationdate"]
        self.assertEqual(board.observation("CT", undated, DAY)["flags"], ["incomplete_dates"])
        for bad in ("2026", "2026-02-29", "2026-01-01T12:00:00"):
            with self.assertRaises(ValueError):
                board.observation("CT", dict(CT, expirationdate=bad), DAY)

    def test_duplicate_renewal_and_conflicting_name(self):
        renewal = dict(CO, row_id="c", licenselastreneweddate="2026-12-01",
                       licenseexpirationdate="2027-11-30", entityname="B Co")
        rows = [CO, dict(CO, row_id="b"), renewal, dict(CO, row_id="d", licensenumber="02")]
        first, second = board.histories("CO", [response("CO", rows)], {"FES": (4, 2)}, DAY)
        self.assertEqual(first["names"], ["A Co", "B Co"])
        self.assertFalse(first["conflicting_versions"])
        self.assertEqual([len(v["rows"]) for v in first["versions"]], [2, 1])
        self.assertEqual(first["versions"][0]["rows"][1], dict(offset=0, position=2, source_id="b"))
        self.assertNotIn("same_address_review", second["versions"][0])
        rows.append(dict(renewal, row_id="e", entityname="C Co"))
        first, _ = board.histories("CO", [response("CO", rows)], {"FES": (5, 2)}, DAY)
        self.assertTrue(first["conflicting_versions"])
        self.assertEqual(len(first["versions"]), 3)

    def test_class_scope_and_address_review(self):
        rows = [CT, dict(CT, credentialtype="CREM", fullcredentialcode="CREM.01",
                         row_id="b", address="12 EXAMPLE ST"),
                dict(CT, fullcredentialcode="FH.02", row_id="c", city="Elsewhere")]
        a, b, c = board.histories("CT", [response("CT", rows)], {"CREM": (1, 1), "FH": (2, 2)}, DAY)
        self.assertEqual([a["id"], b["id"]], ["board:CT:CREM:CREM.01", "board:CT:FH:FH.01"])
        self.assertEqual(a["versions"][0]["same_address_review"], [b["id"]])
        self.assertEqual(b["versions"][0]["same_address_review"], [a["id"]])
        self.assertEqual(c["versions"][0]["same_address_review"], [])

    def test_unnumbered_applications_stay_separate(self):
        pending = dict(CT, status="PENDING", active="0", fullcredentialcode="FH")
        rows = [pending, dict(pending, row_id="b", credentialid="2"), CT | {"row_id": "c"}]
        records = board.histories("CT", [response("CT", rows)], {"FH": (3, 2)}, DAY)
        self.assertEqual(len({r["id"] for r in records}), 3)
        self.assertEqual([r["code"] for r in records], ["FH.01", None, None])
        for r in records[1:]:
            self.assertIn("no_license_number", r["versions"][0]["flags"])
            self.assertFalse(r["conflicting_versions"])

    def test_corrupt_incomplete_or_repeated_pages(self):
        page = response("CT", [CT])
        for pages, n, codes, reason in [
                ([], 1, 1, "missing"), ([page], 2, 1, "truncated"),
                ([response("CT", [CT, CT])], 2, 1, "repeated"), ([page], 1, 0, "census"),
                ([response("CT", [CT], 500)], 1, 1, "query"),
                ([dict(page, body=page["body"] + " ")], 1, 1, "digest")]:
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                board.histories("CT", pages, {"FH": (n, codes)}, DAY)
        with self.assertRaisesRegex(ValueError, "invalid search"):
            board.find(HERE, "", "CO", "   ")


def live_replay(snapshot, pin, destination):
    class LiveReplay(unittest.TestCase):
        def test_source_drift(self):
            bundle = site.decode(site.checked(snapshot / "capture.json", pin))
            for field, value, reason in [("license", "changed", "metadata"), ("updated", 1, "revision"),
                                         ("fetched", "2020-12-01T00:00:00+00:00", "clock")]:
                changed = deepcopy(bundle)
                changed["boards"]["CT"]["last"][field] = value
                with self.assertRaisesRegex(ValueError, reason):
                    board.replay(changed)
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                board.build(snapshot, "0" * 64, destination)

        def test_offline_build_and_search(self):
            def run(step, args, count):
                expected = dict(exit=0, rows=count, stderr="")
                output, observed, _ = LOG.run(step, list(map(str, args)), expected, 600)
                self.assertEqual(observed, expected)
                return [site.decode(line) for line in output.splitlines()]

            receipt, = run("business credentials", ["build", snapshot, pin, destination], 1)
            repeat = destination.with_name(destination.name + "-repeat")
            self.assertEqual(run("reproducibility", ["build", snapshot, pin, repeat], 1), [receipt])
            index = site.decode(site.checked(destination / "index.json", receipt["index_sha256"]))
            self.assertEqual(index["provenance"]["capture_sha256"], pin)
            tally = Counter()
            for state in board.BOARDS:
                rows = list(site.read_region(destination, index, state))
                self.assertEqual(rows, list(site.read_region(repeat, index, state)))
                source = index["provenance"]["sources"][state]
                counts = source["counts"]
                for kind, (entries, codes) in counts.items():
                    records = [r for r in rows if r["license_class"] == kind]
                    refs = [pos["source_id"] for r in records for v in r["versions"] for pos in v["rows"]]
                    self.assertEqual((len(refs), len(set(refs))), (entries, entries))
                    self.assertEqual(len({r["code"] for r in records}), codes)
                    numbered = sum(r["code"] is not None for r in records)
                    self.assertEqual(numbered, source["numbered"].get(kind, 0))
                    self.assertEqual(len(records) - numbered, source["unnumbered"].get(kind, 0))
                    tally[state, kind] = len(records)
                term = "funeral"
                matches = [r for r in rows if any(term in site.normalized(v.get(k))
                           for v in r["versions"] for k in ("name", "dba"))]
                self.assertTrue(matches)
                self.assertEqual(run(state + " name", ["find", destination, receipt["index_sha256"],
                                                       state, "--name", term], len(matches)), matches)
            self.assertEqual(sum(tally.values()), receipt["counts"]["board"])
            self.assertTrue(all(tally[key] for key in [("CT", "FH"), ("CT", "CREM"), ("CO", "FES")]))

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(BoardTests)
    if len(sys.argv) == 4:
        suite.addTests(live_replay(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-boards.jsonl", capture=sys.argv[2]))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
