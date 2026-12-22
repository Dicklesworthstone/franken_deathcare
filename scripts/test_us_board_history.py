"""Portable tests without arguments. Real replays take these additional arguments.

extract RUN NEW_INSPECTIONS
build RUN SITES INSPECTIONS PIN PREVIOUS PIN CURRENT PIN NEW_OUTPUT
illinois IL_CAPTURE PIN L-ODBL/NEW_OUTPUT

The live assertions check the documented editions. Use fresh output names for each replay.
"""
from collections import Counter
from copy import deepcopy
import csv
import io
from itertools import combinations
from pathlib import Path
import sys
import unittest
from urllib.parse import parse_qs, urlsplit

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_board_history as history
import us_board_inspections as inspections
import us_board_timeline as timeline
import us_boards as board
import us_facilities as facilities
import us_sites as site
from test_us_boards import CT, CO, DAY, response
from test_us_license_review import control_rows
from planning_test_log import CommandLog

IL = dict(state="IL", row_id="a", license_type="CEMETERY OVERSIGHT", business="Y",
          description="LICENSED CEMETERY AUTHORITY", license_number="000000001",
          business_name="Example Company", businessdba="Example Cemetery", city="Example",
          license_status="ACTIVE", original_issue_date="02/01/2009", effective_date="01/01/2025",
          expiration_date="11/30/2026", lastmodifieddate="04/02/2026", ever_disciplined="N")
NY = dict(cemid="01000", cemetery_name="Example", county="Example", crematory="1",
          communitymausoleum="0", status="Active", activesince="1960-09-01T04:00:00.000")
OLD = {"CO": dict(counts={"FES": [1, 1]}, no_business_rows=["CRM"])}
EPA = {k: "" for k in (*facilities.FIELDS, *inspections.COUNTS, *inspections.DATES)}
EPA.update(REGISTRY_ID="012345678901", FAC_NAME="Example Funeral", FAC_STATE="DC",
           FAC_DATE_LAST_INSPECTION="10/16/1998", FAC_DATE_LAST_INSPECTION_STATE="10/16/1998",
           FAC_INSPECTION_COUNT="0", CAA_EVALUATION_COUNT="0", CWA_INSPECTION_COUNT="0")


def histories(state, *rows, day=DAY, **kw):
    groups = {}
    for kind in {r[board.KINDS[state]] for r in rows}:
        codes = [r[board.CODES[state]] for r in rows if r[board.KINDS[state]] == kind]
        groups[kind] = (len(codes), len(set(codes)))
    return board.histories(state, [response(state, rows)], groups, day, **kw)


def source_stream(*rows):
    stream = io.StringIO(newline="")
    writer = csv.writer(stream)
    writer.writerow(EPA.keys())
    writer.writerows(rows)
    stream.seek(0)
    return stream


class ProjectionTests(unittest.TestCase):
    def test_gap_priority_uses_any_numbered_funeral_class(self):
        cbp = history.review.reconcile(control_rows())
        catalog, _ = history.review.registry()
        co = dict(source="3.09", counts={"CM": (9, 9), "FH": (1, 1), "FES": (2, 1)},
                  numbered={"FES": 1, "CM": 9}, unnumbered={"FH": 1})
        states = history.review.priorities(cbp, catalog, {"CO": co})
        held = next(s for s in states if s["state"] == "CO")
        self.assertFalse(held["missing_funeral_roster"])
        self.assertIsNone(held["rank"])
        co["numbered"] = {"CM": 9}
        self.assertTrue(all(s["missing_funeral_roster"] for s in
                            history.review.priorities(cbp, catalog, {"CO": co})))

    def test_class_and_person_boundaries(self):
        where = {}
        for state in board.ISSUERS:
            opts = parse_qs(urlsplit(board.query(state, 0)).query)
            where[state] = opts["$where"][0]
            self.assertEqual(opts["$order"], [":id"])
            projected = set(opts["$select"][0].split(","))
            self.assertFalse(projected & {"first_name", "middle", "last_name", "firstname", "middlename",
                                          "lastname", "prefix", "suffix", "title", "discipline_reason"})
            self.assertIn(board.DETAIL[state], projected)
            for key, field in board._breakdowns(state, board.SCHEMA).items():
                census = parse_qs(urlsplit(board.query(state, census=key)).query)
                self.assertEqual(census["$where"], opts["$where"])
                self.assertIn("count(distinct", census["$select"][0])
                self.assertEqual(census["$group"][0], board.KINDS[state]+","+field)
            self.assertEqual("specialty" in projected, state == "CO")
        self.assertIn("'FES','FH','CM'", where["CO"])
        self.assertNotIn("CRM", where["CO"])
        for key in ("firstname", "middlename", "lastname", "suffix", "title", "degrees"):
            self.assertIn(key + " IS NULL", where["CO"])
        self.assertIn("business='Y'", where["IL"])
        for key in ("title", "first_name", "middle", "last_name", "prefix", "suffix"):
            self.assertIn(key + " IS NULL", where["IL"])
        for opts in [dict(schema=board.LEGACY), dict(census="specialty_counts"), dict(offset=1),
                     dict(offset=0, census="detail_counts"), dict(schema=board.STATUS_SCHEMA, census="detail_counts")]:
            with self.assertRaises(ValueError):
                board.query("IL", **opts)
        for bad in [dict(IL, business="N"), dict(IL, business_name="   "), dict(IL, first_name="x"),
                    dict(IL, description="FUNERAL DIRECTOR"), dict(IL, license_number="25"),
                    dict(IL, discipline_reason="x"), dict(IL, license_type="OTHER"),
                    dict(IL, action="free text"), dict(IL, ever_disciplined="1"), dict(IL, state="IN"),
                    dict(CO, licensetype="CRM"), dict(CO, programaction="unknown"),
                    dict(CT, statusreason="free text"), dict(CT, recordrefreshedon="2026-02-29")]:
            with self.subTest(state=bad["state"]), self.assertRaises(ValueError):
                board.observation(bad["state"] if bad["state"] in board.ISSUERS else "IL", bad, DAY)

    def test_independent_status_and_action_censuses(self):
        rows = [dict(CO, programaction="CLS Agreement", disciplineeffectivedate="11/20/2026"),
                dict(CO, row_id="b")]
        statuses = {("FES", "Active - With Conditions"): (2, 1)}
        details = {("FES", "CLS Agreement"): (1, 1), ("FES", None): (1, 1)}
        counts = dict(status_counts=statuses, detail_counts=details, specialty_counts={("FES", None): (2, 1)})
        histories("CO", *rows, censuses=counts)
        for opts in [dict(status_counts={}), dict(detail_counts={}), dict(detail_counts={("FES", None): (2, 1)}),
                     dict(specialty_counts={}), dict(status_counts={("FES", "Active - With Conditions"): (2, 2)})]:
            with self.assertRaisesRegex(ValueError, "census mismatch"):
                histories("CO", *rows, censuses=counts | opts)
        with self.assertRaisesRegex(ValueError, "incomplete censuses"):
            histories("CO", *rows, censuses={"status_counts": statuses})
        absent = dict(licensetype="FES", n="1", codes="1")
        for invalid in [[absent, absent], [dict(absent, programaction="Unknown")],
                        [dict(absent, licensetype="CRM")], [dict(absent, n="0")],
                        [dict(absent, codes="2")], [dict(absent, name="unexpected")]]:
            body = site.encoded(invalid)
            msg = dict(url=board.query("CO", census="detail_counts"), sha256=site.digest(body), body=body.decode())
            with self.assertRaises(ValueError):
                board._counts("CO", msg, census="detail_counts")

    def test_specialties_require_one_source_row_and_keep_missing_values(self):
        a, b = "Primary Lic Transporting", "Secondary Lic Cremating"
        first = dict(CO, specialty=a)
        second = dict(CO, row_id="b", specialty=b)
        paired = dict(CO, row_id="c", licensenumber="02", specialty=a + ", " + b)
        repeated = dict(paired, row_id="d")
        absent = dict(CO, row_id="e", licensenumber="03")
        rows = timeline.credentials(histories("CO", first, second, paired, repeated, absent))
        self.assertEqual(history.services(rows)["matches"]["credentials"], 3)
        self.assertEqual(history.services(rows)["missing"], 1)
        self.assertEqual(history.services(rows)["labels"][a]["credentials"], 2)
        self.assertEqual(history.services(rows, [a, b])["matches"]["credentials"], 1)
        self.assertEqual(history.services(rows, [b])["labels"][a]["credentials"], 1)
        self.assertEqual(list(history.select(rows, specialties=[a, b])), [rows[1]])
        self.assertIn("different_specialties", rows[0]["flags"])
        self.assertIn("missing_specialty", rows[2]["flags"])
        self.assertTrue(rows[2]["evidence"]["specialty_queried"])
        self.assertNotIn("specialties", rows[2]["evidence"]["versions"][0]["rows"][0])
        self.assertEqual(board.specialties(None), [])
        self.assertEqual(board.specialties(b + ", " + a), [b, a])
        for invalid in [a + ", " + a, "", "Unlisted", "Primary Lic Cremating,Phone"]:
            with self.assertRaises(ValueError):
                board.observation("CO", dict(CO, specialty=invalid), DAY)
        with self.assertRaises(ValueError):
            board.observation("CT", dict(CT, specialty=a), DAY)
        with self.assertRaises(ValueError):
            history.services(rows, ["unlisted"])
        with self.assertRaises(ValueError):
            list(history.select(rows, specialties=["unknown"]))
        with self.assertRaises(ValueError):
            history.services(timeline.credentials(histories("IL", IL)))

    def test_illinois_categories_and_marker_dates(self):
        exemptions = board.CLASSES["IL"][1:]
        partial = dict(IL, row_id="c", description=exemptions[1], license_status="PROBATION",
                       action="Probation", ever_disciplined="Y", discipline_start_date="01/01/2026")
        rows = histories("IL", IL, dict(IL, row_id="b", description=exemptions[0]), partial)
        groups = timeline.credentials(rows)
        self.assertEqual(len(groups), 3)
        self.assertIn("status_date_conflict", groups[0]["flags"])
        self.assertIn("full_exemption", groups[1]["flags"])
        self.assertNotIn("full_exemption", groups[2]["flags"])
        self.assertTrue({"conditional", "partial_exemption", "action_reported"} <= set(groups[2]["flags"]))
        self.assertTrue(all(len(r["related"]) == 2 for r in groups))
        self.assertTrue(all("trade_name" in r["flags"] for r in groups))
        self.assertEqual(len(list(history.select(groups, query="example cemetery"))), 3)
        self.assertIn("ownership_marker", timeline.credentials(histories("IL", dict(
            IL, license_status="CHANGE OF OWNERSHIP")))[0]["flags"])
        for field in ("original_issue_date", "effective_date", "expiration_date", "discipline_start_date"):
            with self.assertRaises(ValueError):
                board.observation("IL", dict(IL, **{field: "02/29/2025"}), DAY)
        self.assertEqual(board.observation("IL", dict(IL, expiration_date=""), DAY)["expires"], None)
        flags = board.observation("IL", dict(IL, discipline_start_date="04/02/2028",
                                  discipline_end_date="03/02/2028"), DAY)["context"]["flags"]
        self.assertEqual(set(flags), {"action_date_conflict", "future_action", "missing_action_label",
                                      "action_marker_conflict"})

    def test_storage_and_admission(self):
        path = HERE / "L-ODBL" / "sample"
        board.check_lane(path, True)
        board.check_lane(HERE, False)
        for directory, il in [(path, False), (HERE, True), (path.parent/"CURRENT", True),
                              (HERE/"L-INT"/"x", False), (path/"L-ODBL"/"x", True),
                              (HERE/"l-odbl"/"x", False), (HERE/"l-iNT"/"x", False),
                              (path.parent/"current", True), (HERE/"CuRRent"/"x", False),
                              (path/"nested", True), (HERE/".."/"x", False)]:
            with self.assertRaisesRegex(ValueError, "storage lane"):
                board.check_lane(directory, il)
        for key, values in [("3.02", ("NY DOH registered mortuary facilities", "T2", "ArcGIS REST")),
                            ("3.22", ("MN MDH Mortuary Science roster", "T1", "roster search")),
                            ("3.06", ("IL IDFPR Professional Licensing (pzzh-kp68)", "T0", "Socrata")),
                            ("1.12", ("IPUMS NHGIS", "T0", "bulk")),
                            ("6.01", ("EPA ECHO (REST, Exporter, ICIS-Air)", "T0", "lookup"))]:
            with self.assertRaisesRegex(ValueError, "not admitted"):
                board.admitted({key: values})
        self.assertEqual(board.admitted(history.CENSUS), board.admitted(timeline.NY_SOURCE))
        self.assertEqual(board.admitted(inspections.SOURCE), board._catalog(board.ILLINOIS))
        with self.assertRaisesRegex(ValueError, "storage lane"):
            history.illinois(path, "0"*64, HERE)
        with self.assertRaisesRegex(ValueError, "storage lane"):
            inspections.build(path, HERE)
        with self.assertRaisesRegex(ValueError, "storage lane"):
            history.build(HERE, HERE, HERE, "", HERE, "", path, "", HERE)
        with self.assertRaises(ValueError):
            board.replay({"schema": board.SCHEMA, "lane": "L-CORE", "boards": {},
                          "registry_sha256": board._catalog()}, illinois=True)


class HistoryTests(unittest.TestCase):
    def test_date_ranges_are_pairwise_and_do_not_replace_source_terms(self):
        second = dict(CT, row_id="b", fullcredentialcode="FH.02", businessname="Different",
                      expirationdate="2028-01-01")
        for changes, relation in [({"effectivedate": "2026-12-21"}, "apart"),
                                  ({"effectivedate": DAY}, "touch"),
                                  ({"effectivedate": "2026-04-01"}, "overlap"),
                                  ({"statusreason": "ISSUED IN ERROR"}, "unknown"),
                                  ({"effectivedate": "2029-01-01"}, "unknown"),
                                  ({"fullcredentialcode": "FH"}, "unknown")]:
            a, b = timeline.credentials(histories("CT", CT, dict(second, **changes)))
            forward, reverse = timeline.compare_terms(a, b), timeline.compare_terms(b, a)
            self.assertEqual(forward["relation"], relation)
            self.assertEqual(forward["selected"], reverse["related"])
            self.assertEqual(forward["related"], reverse["selected"])
            self.assertEqual(a["related"][0]["dates"], forward)
            self.assertIn("term_ranges_" + relation, b["flags"])
            self.assertEqual(history._summary([a, b], False)["term_pairs"]["CT"], {relation: 1})
            with self.assertRaisesRegex(ValueError, "reverse link"):
                history._summary([a, dict(b, related=[])], False)
            a["related"][0]["dates"]["relation"] = "unverified"
            with self.assertRaisesRegex(ValueError, "inconsistent term"):
                history._summary([a, b], False)
        # First issue remains visible, but is not substituted for a missing renewal here.
        no_renewal = {k: v for k, v in CO.items() if k != "licenselastreneweddate"}
        a, b = timeline.credentials(histories("CO", dict(no_renewal, city="X"),
                                dict(CO, row_id="b", licensenumber="2", city="X")))
        self.assertEqual(timeline.compare_terms(a, b)["relation"], "unknown")

    def test_repeated_terms_are_not_actions_or_renewals(self):
        a = dict(CO, programaction="CLS Agreement", disciplineeffectivedate="03/18/2021")
        b = dict(a, row_id="b", programaction="CLS Stipulation", disciplinecompletedate="05/29/2024")
        r, = timeline.credentials(histories("CO", a, b, dict(b, row_id="c")))
        self.assertEqual(len(r["evidence"]["versions"]), 1)
        self.assertEqual(len(r["evidence"]["versions"][0]["rows"]), 3)
        self.assertTrue({"action_reported", "action_end_reported", "distinct_action_fields", "repeated_term"}
                        <= set(r["flags"]))
        self.assertFalse({"later_term", "conflicting_versions", "multiple_versions"} & set(r["flags"]))
        self.assertEqual(history._summary([r], False)["action_rows"], 3)
        old = histories("CO", CO)
        pair, = timeline.credentials(histories("CO", a, b), old, OLD)
        self.assertEqual(pair["change"], "Same credential fields")
        self.assertIn("undated_action", board.observation("CO", dict(CO, programaction="CLS Suspension"),
                                                         DAY)["context"]["flags"])
        with self.assertRaises(ValueError):
            board.observation("CO", dict(a, disciplineeffectivedate="04/31/2025"), DAY)

    def test_later_term_earlier_expiration_changed_label_and_source_movement(self):
        old = histories("CO", dict(CO, entityname="Earlier & Co", city="Legacy Town"))
        current = histories("CO", dict(CO, row_id="changed", licenselastreneweddate="2026-01-01",
                                       licenseexpirationdate="2027-01-01"))
        r, = timeline.credentials(current, old, OLD)
        self.assertTrue({"later_term", "changed_fields", "name_changed"} <= set(r["flags"]))
        self.assertEqual(r["aliases"], ["A Co", "Earlier & Co"])
        for text in ("Earlier & CO", "Legacy Town", "Changed", "A co", "01"):
            self.assertEqual(list(history.select([r], query=text, state="CO", flag="later_term")), [r])
        self.assertFalse(list(history.select([r], source="3.08")))
        self.assertFalse(list(history.select([r], identifier="changed")))
        with self.assertRaisesRegex(ValueError, "empty search"):
            list(history.select([r], query="   "))
        reversed_term = histories("CO", dict(CO, licenseexpirationdate="2025-01-01"))
        shortened, = timeline.credentials(reversed_term, old, OLD)
        self.assertIn("expiration_moved_earlier", shortened["flags"])
        self.assertNotIn("later_term", shortened["flags"])
        with self.assertRaisesRegex(ValueError, "backward"):
            timeline.credentials(histories("CO", CO, day="2025-11-30"), old, OLD)

    def test_captured_once_changed_scope_lost_record_and_numberless_application(self):
        other = dict(CO, licensetype="CM", row_id="c")
        new = histories("CO", other, dict(CO, row_id="b", licensenumber="02"))
        result = timeline.credentials(new, histories("CO", CO), OLD)
        self.assertEqual([set(r["flags"]) & {"expanded_scope", "current_only", "prior_only"} for r in result],
                         [{"expanded_scope"}, {"current_only"}, {"prior_only"}])
        self.assertEqual(history._summary(result, False)["numbered"], 2)
        self.assertEqual(history._summary(result, False)["prior_only"], 1)
        pending = dict(CT, fullcredentialcode="FH", status="PENDING", active="0")
        first = histories("CT", pending)
        moved = histories("CT", dict(pending, row_id="moved"))
        pair, = timeline.credentials(moved, first, {"CT": dict(counts={"FH": [1, 1]})})
        self.assertIsNone(pair["code"])
        self.assertEqual(pair["previous"], first[0])
        with self.assertRaisesRegex(ValueError, "duplicate issuer"):
            timeline.credentials(first + first)
        with self.assertRaisesRegex(ValueError, "missing prior"):
            timeline.credentials(new, first)

    def test_conflicting_versions_and_local_date_change(self):
        a = dict(CT, statusreason="PRIOR DISCIPLINE", recordrefreshedon=DAY)
        b = dict(CT, row_id="b", statusreason="ISSUED IN ERROR", businessname="Other")
        current = histories("CT", a, b)
        one, = timeline.credentials(current)
        self.assertTrue({"multiple_versions", "conflicting_versions", "multiple_names", "error_marker",
                         "prior_discipline_marker"} <= set(one["flags"]))
        prior = histories("CT", CT)
        later = histories("CT", dict(CT, row_id="different"), day="2026-12-21")
        record, = timeline.credentials(later, prior, {"CT": dict(counts={"FH": [1, 1]})})
        self.assertIn("date_screen_changed", record["flags"])
        self.assertIn("past_expiration", record["flags"])
        self.assertNotIn("changed_fields", record["flags"])
        self.assertFalse(record["previous"]["versions"][0]["flags"])

    def test_corporations_keep_different_names_multiple_locations_and_explicit_takeovers(self):
        left = dict(NY, status="Abandoned to Cemetery", abandonedormergedon="2020-03-16T05:00:00.000",
                    takenoverbycemetery="01001")
        right = dict(NY, cemid="01001", cemetery_name="Other")
        loc = dict(cemid="01001", cemeteryname="Former location label", citytownname="Example Town")
        a, b = timeline.corporations([left, right], [loc, dict(loc, cemeteryname="Other")], DAY)
        self.assertTrue({"other_corporation_status", "crematory_marker", "takeover_reference",
                         "no_listed_location"} <= set(a["flags"]))
        self.assertEqual(a["related"][0]["id"], b["id"])
        self.assertEqual(b["related"][0]["id"], a["id"])
        self.assertIn("multiple_locations", b["flags"])
        self.assertEqual(b["aliases"], ["Former location label"])
        self.assertEqual(a["evidence"]["started"], "1960-09-01")
        self.assertEqual([p["row"] for p in b["evidence"]["locations"]], [1, 2])
        self.assertEqual(list(history.select([a, b], query="Former")), [b])
        for companies, locations in [([left], []), ([NY, NY], []), ([NY], [loc]),
                                      ([dict(NY, takenoverbycemetery=NY["cemid"])], []),
                                      ([dict(NY, activesince="1960-09-01T02:00:00.000")], []),
                                      ([dict(NY, status="other")], []), ([dict(NY, phone="no")], [])]:
            with self.assertRaises(ValueError):
                timeline.corporations(companies, locations, DAY)
        case, = timeline.corporations([dict(NY, abandonedormergedon="2030-01-01T00:00:00.000")], [], DAY)
        self.assertTrue({"status_date_conflict", "future_date"} <= set(case["flags"]))

    def test_separate_source_keys_and_no_cross_issuer_leads(self):
        a, = timeline.credentials(histories("CT", CT))
        b, = timeline.credentials(histories("IL", IL))
        self.assertEqual(history._summary([b], True)["numbered"], 1)
        for group in ([a, a], [dict(a, source="3.02")], [a, b], [dict(a, related=[{"id": b["id"]}])]):
            with self.assertRaises(ValueError):
                history._summary(group, False)
        with self.assertRaises(ValueError):
            history._summary([a, b], True)
        with self.assertRaisesRegex(ValueError, "unmatched address"):
            timeline.credentials(histories("CT", CT, dict(CT, row_id="b", fullcredentialcode="FH.02"))[:1])

    def test_embedded_data_and_policy_hash(self):
        payload = {"text": "</script><script>location='oops'</script> & <x> __CODE__ __HASH__"}
        page = history._render(payload)
        self.assertEqual(page.count(b"</script>"), 2)
        self.assertEqual(site.decode(page.split(b'id="data">', 1)[1].split(b"</script>", 1)[0]), payload)
        code = page.split(b"<script>", 1)[1].split(b"</script>")[0]
        self.assertEqual(code, (HERE/"us_board_history.js").read_bytes())
        self.assertIn(b"connect-src 'none'", page)
        self.assertIn(b"script-src 'sha256-", page)
        self.assertNotIn(b"innerHTML", code)


class EnvironmentalTests(unittest.TestCase):
    def test_historical_date_missing_counts_and_zero(self):
        event = inspections.observation(EPA)
        self.assertEqual((event["last"], event["total"], event["waste"]), ("1998-10-16", 0, None))
        self.assertEqual(event["flags"], ["date_with_zero_window"])
        missing = inspections.observation(dict(EPA, FAC_DATE_LAST_INSPECTION="", FAC_INSPECTION_COUNT="1"))
        self.assertEqual(set(missing["flags"]), {"count_without_date", "no_inspection_date", "agency_date_difference"})
        conflict = inspections.observation(dict(EPA, FAC_DATE_LAST_INSPECTION_EPA="05/01/2031",
                                                RCRA_INSPECTION_COUNT="20"))
        self.assertTrue({"future_date", "agency_date_difference", "program_count_difference"} <= set(conflict["flags"]))
        for field, value in [("FAC_DATE_LAST_INSPECTION", "02/29/2025"), ("FAC_INSPECTION_COUNT", "1.5"),
                             ("CAA_EVALUATION_COUNT", "-1"), ("CWA_INSPECTION_COUNT", " ")]:
            with self.assertRaises(ValueError):
                inspections.observation(dict(EPA, **{field: value}))

    def test_full_row_identity_before_inspection_join(self):
        row = list(EPA.values())
        selected = facilities.candidate(EPA, 2)
        n, records = inspections.extract(source_stream(row, row), {2: selected})
        self.assertEqual((n, len(records), records[0]["row"]), (2, 1, 2))
        evidence = dict(selected, inspection=records[0])
        record, = timeline.environmental([evidence])
        self.assertEqual(record["source"], "6.01")
        self.assertEqual(record["statuses"], [])
        self.assertEqual(list(history.select([record], query="example")), [record])
        for stream, expected in [(source_stream(row), {2: selected}), (source_stream(row[:-1]), {2: selected}),
                                 (source_stream(row, row), {2: dict(selected, city="different")}),
                                 (io.StringIO("one,two\n"), {2: selected})]:
            with self.assertRaises(ValueError):
                inspections.extract(stream, expected)


def replay(args):
    """Run the documented, real inputs through the same CLI that builds the reader."""
    action = args[0]
    inspect = action == "extract"
    il = action == "illinois"
    script = "us_board_inspections.py" if inspect else "us_board_history.py"
    log = CommandLog(HERE / script)
    output = Path(args[-1])
    name = "us-board-inspections" if inspect else "us-board-history-il" if il else "us-board-history"

    class Live(unittest.TestCase):
        def cli(self, label, params, count=1):
            expected = dict(exit=0, rows=count, stderr="")
            raw, actual, _ = log.run(label, list(map(str, params)), expected, 600)
            self.assertEqual(actual, expected)
            return [site.decode(line) for line in raw.splitlines()]

        def test_offline_replay(self):
            if inspect:
                receipt, = self.cli("Exporter re-extraction", args[1:])
                self.assertEqual((receipt["source_rows"], receipt["facilities"], receipt["dated"]),
                                 (3247913, 3642, 1398))
                self.assertEqual(receipt["inspections_sha256"],
                                 "748d42325adf1f694323faeb0ac56a57d1db956881713384d18edd94affa802c")
                rows, sources = inspections.read(Path(args[1]), output, receipt["inspections_sha256"])
                self.assertEqual(len(rows), sources["linked_in_scope"])
                self.assertEqual(sources["sha256"], inspections.EXPORT)
                self.assertEqual(sum(r["inspection"]["total"] for r in rows), 1123)
                self.assertEqual(sum(bool(r["inspection"]["federal"]) for r in rows), 14)
                self.assertEqual(sum(bool(r["inspection"]["state_agency"]) for r in rows), 1393)
                self.check_inspection_rejections(receipt["inspections_sha256"])
                return
            self.check_reader()

        def check_inspection_rejections(self, pin):
            original = site.decode(site.checked(output/inspections.FILE, pin))
            for key, value, failure in [("id", "epa:wrong-record", "wrong facility"),
                                        ("flags", ["unrecognized"], "unrecognized inspection"),
                                        ("outside_column", "extra", "unrecognized inspection")]:
                changed = deepcopy(original)
                changed["inspections"][0][key] = value
                folder = output.with_name(output.name+"-reject-"+key)
                site.new_output(folder, output)
                altered = site.write_new(folder/inspections.FILE, site.encoded(changed))
                with self.assertRaisesRegex(ValueError, failure):
                    inspections.read(Path(args[1]), folder, altered)

        def check_reader(self):
            receipt, = self.cli("offline board reader", args)
            repeat = output.with_name(output.name + "-repeat")
            self.assertEqual(self.cli("independent rebuild", [*args[:-1], repeat]), [receipt])
            pin = receipt["index_sha256"]
            self.assertEqual(self.cli("verify pinned files", ["verify", output, pin]), [receipt])
            for filename, checksum in [("index.json", pin), ("index.html", receipt["html_sha256"])]:
                self.assertEqual(site.checked(output/filename, checksum), site.checked(repeat/filename, checksum))
            payload, audit = history.read(output, pin)
            self.assertEqual(audit, receipt)
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                history.read(output, "0"*64)
            rows = payload["records"]
            self.assertEqual(len(rows), len({r["id"] for r in rows}))
            capture, cpin = Path(args[-3]), args[-2]
            bundle = site.decode(site.checked(capture/"capture.json", cpin))
            self.assertEqual(payload["provenance"]["current"]["sha256"], cpin)
            self.assertEqual(payload["rights"], history.IL_RIGHTS if il else history.CORE_RIGHTS)
            for state in board.ILLINOIS if il else board.BOARDS:
                self.check_raw(state, bundle["boards"][state], payload)
            self.check_rejections(bundle)
            if il:
                self.check_illinois(payload)
            else:
                self.check_core(payload, pin)
            for flag in (["full_exemption", "partial_exemption", "distinct_action_fields", "conditional"] if il
                         else ["status_date_conflict", "takeover_reference", "date_with_zero_window",
                               "distinct_action_fields", "conditional", "no_license_number"]):
                expected = [r for r in rows if flag in r["flags"]]
                self.assertTrue(expected)
                actual = self.cli("filter " + flag, ["show", output, pin, "--flag", flag], len(expected))
                self.assertTrue(actual == expected)
            # Avoid writing any real source identifier or business name into test logs.
            term = "cemetery" if il else "funeral"
            matches = list(history.select(rows, query=term))
            self.assertTrue(matches)
            found = self.cli("search business names", ["show", output, pin, "--query", term], len(matches))
            self.assertTrue(matches == found)
            self.assertEqual(self.cli("unknown source key", ["show", output, pin, "--id", "absent"], 0), [])

        def check_raw(self, state, raw_board, payload):
            groups = [r for r in payload["records"] if r["source"] == board.ISSUERS[state]]
            evidence = payload["provenance"]["current"]["sources"][state]
            pages = [site.decode(r["body"]) for r in raw_board["pages"]]
            self.assertEqual([len(page) for page in pages], evidence["page_rows"])
            self.assertTrue(all(len(page) == board.PAGE for page in pages[:-1]))
            actual = [row for page in pages for row in page]
            if state == "CO":
                self.check_all_service_choices(actual, groups, evidence["as_of"])
            keys = {(r[board.KINDS[state]], r[board.CODES[state]]) for r in actual
                    if r[board.CODES[state]] != r[board.KINDS[state]]}
            self.assertTrue(keys == {(r["license_class"], r["code"]) for r in groups if r["code"]})
            self.assertEqual(sum(bool(r["code"]) for r in groups), len(keys))
            seen = set()
            for group in groups:
                for v in group["evidence"]["versions"]:
                    for pos in v["rows"]:
                        ref = pages[pos["offset"]//board.PAGE][pos["position"] - 1]
                        self.assertTrue(pos["source_id"] == ref["row_id"] and pos["source_id"] not in seen)
                        seen.add(pos["source_id"])
                        self.assertEqual(group["license_class"], ref[board.KINDS[state]])
                        self.assertTrue(v["name"] == ref[board.NAMES[state]])
                        self.assertEqual(v["status"], ref[board.STATUSES[state]])
                        context = pos.get("context", {})
                        category = "status_reason" if state == "CT" else "action"
                        self.assertEqual(context.get(category), ref.get(board.DETAIL[state]))
                        if state == "CO":
                            self.assertTrue(group["evidence"]["specialty_queried"])
                            if "specialty" in ref:
                                self.assertEqual(pos["specialties"], ref["specialty"].split(", "))
                            else:
                                self.assertNotIn("specialties", pos)
                        if state != "CT":
                            start, end = (("disciplineeffectivedate", "disciplinecompletedate") if state == "CO"
                                          else ("discipline_start_date", "discipline_end_date"))
                            for k, raw in [("start", start), ("end", end)]:
                                d = ref.get(raw)
                                self.assertEqual(context.get(k), (d[6:]+"-"+d[:2]+"-"+d[3:5]) if d else None)
            self.assertEqual(len(seen), len(actual))
            expected_keys = ["counts", "status_counts", "detail_counts"]
            if state == "CO":
                expected_keys.append("specialty_counts")
            for key in expected_keys:
                counts = evidence[key]
                total = sum(row["rows"] for row in counts) if isinstance(counts, list) else sum(v[0] for v in counts.values())
                self.assertEqual(total, len(actual))

        def check_all_service_choices(self, raw, groups, day):
            # Invert the query. Enumerate the subsets of each original row before
            # deduplicating by number, so two rows cannot supply half a match each.
            def subsets(values):
                for size in range(len(values) + 1):
                    for choice in combinations(values, size):
                        yield frozenset(choice)

            by_choice = {}
            all_labels, reported, expired, conditions, conflicts = set(), set(), set(), set(), set()
            for r in raw:
                key = (r["licensetype"], r["licensenumber"])
                labels = r["specialty"].split(", ") if r.get("specialty") else []
                if labels:
                    reported.add(key)
                    all_labels.update(labels)
                for choice in subsets(labels):
                    by_choice.setdefault(choice, set()).add(key)
                status = r["licensestatusdescription"]
                if status == "Active - With Conditions":
                    conditions.add(key)
                if r["licenseexpirationdate"][:10] < day:
                    expired.add(key)
                    if status in {"Active", "Active - With Conditions"}:
                        conflicts.add(key)

            self.assertEqual(len(all_labels), 14)

            def counts(keys):
                return dict(credentials=len(keys), classes=Counter(k[0] for k in keys),
                            past_expiration=len(keys & expired), conditional=len(keys & conditions),
                            status_date_conflict=len(keys & conflicts))

            totals = {choice: counts(keys) for choice, keys in by_choice.items()}
            empty = counts(set())
            for choice in subsets(sorted(all_labels)):
                keys = by_choice.get(choice, set())
                selected = history.select(groups, specialties=choice)
                self.assertTrue({(r["license_class"], r["code"]) for r in selected} == keys, sorted(choice))
                result = history.services(groups, choice)
                self.assertEqual(result["required"], sorted(choice))
                self.assertEqual(result["missing"], len(keys - reported))
                self.assertEqual(result["matches"], totals.get(choice, empty), sorted(choice))
                self.assertEqual(result["labels"], {k: totals.get(choice | {k}, empty) for k in all_labels},
                                 sorted(choice))

        def check_rejections(self, bundle):
            state = "IL" if il else "CO"
            with self.assertRaises(ValueError):
                board.replay(bundle, illinois=not il)
            for key in board._breakdowns(state, bundle["schema"]):
                corrupt = deepcopy(bundle)
                census = corrupt["boards"][state][key]
                counts = site.decode(census["body"])
                counts[0]["n"] = str(int(counts[0]["n"]) + 1)
                census.update(body=site.encoded(counts).decode(), sha256=site.digest(site.encoded(counts)))
                with self.assertRaisesRegex(ValueError, "census mismatch"):
                    board.replay(corrupt, illinois=il)
            corrupt = deepcopy(bundle)
            corrupt["boards"][state]["pages"][0]["url"] = board.query(state, 0, schema=board.STATUS_SCHEMA)
            with self.assertRaisesRegex(ValueError, "query or response"):
                board.replay(corrupt, illinois=il)
            corrupt = deepcopy(bundle)
            corrupt["boards"][state]["first"]["license"] = "PUBLIC_DOMAIN" if il else "ODBL"
            with self.assertRaisesRegex(ValueError, "metadata"):
                board.replay(corrupt, illinois=il)

        def check_illinois(self, payload):
            self.assertIsNone(payload["national"])
            self.assertFalse(payload["states"])
            self.assertIsNone(payload["summary"]["environmental"])
            self.assertIsNone(payload["summary"]["colorado"])
            self.assertEqual(set(payload["provenance"]), {"current", "registry_sha256", "excluded_sha256"})
            rows = payload["records"]
            self.assertTrue(all(r["source"] == "3.06" and r["state"] == "IL" and r["code"] for r in rows))
            self.assertEqual({r["license_class"] for r in rows}, set(board.CLASSES["IL"]))
            for flag in ("conditional", "past_expiration", "ownership_marker", "full_exemption", "trade_name",
                         "partial_exemption", "distinct_action_fields", "label_review", "action_end_reported"):
                self.assertGreater(payload["summary"]["flags"][flag], 0)
            self.assertTrue(all(("full_exemption" in r["flags"]) == (r["license_class"] == board.CLASSES["IL"][1])
                                and ("partial_exemption" in r["flags"]) == (r["license_class"] == board.CLASSES["IL"][2])
                                for r in rows))
            self.assertTrue(all(r["previous"] is None for r in rows))
            self.assertTrue(all(r["related"] == [] or "label_review" in r["flags"] for r in rows))

        def check_core(self, payload, pin):
            states = self.cli("state and national controls", ["states", output, pin], 51)
            self.assertEqual(states, payload["states"])
            self.assertEqual([s["rank"] for s in states], list(range(1, 50)) + [None, None])
            self.assertEqual([s["state"] for s in states[:5]], ["NY", "TX", "PA", "CA", "OH"])
            self.assertEqual({s["state"] for s in states}, site.US)
            self.assertEqual({s["state"] for s in states if s["observations"] is not None}, {"CT", "CO"})
            self.assertTrue(all(s["observations"] is None and s["note"] for s in states[:49]))
            for code, total in [("812210", 15183), ("812220", 5049)]:
                self.assertEqual(sum(s["cbp"][code]["employers"] for s in states), total)
                self.assertEqual(payload["national"][code]["employers"], total)
            self.assertEqual(self.cli("DC evidence", ["states", output, pin, "--state", "DC"]),
                             [s for s in states if s["state"] == "DC"])
            rows, summary = payload["records"], payload["summary"]
            self.assertEqual(Counter(r["source"] for r in rows), {"3.08": 644, "3.09": 410, "3.01": 1945, "6.01": 3642})
            self.assertEqual((summary["numbered"], summary["unnumbered"], summary["prior_only"]), (1048, 6, 0))
            self.assertEqual((summary["action_rows"], summary["actions_with_start"], summary["actions_with_end"]),
                             (327, 327, 58))
            self.assertEqual(summary["term_pairs"], {"CT": dict(apart=265, overlap=133, unknown=18, touch=1),
                                                     "CO": dict(apart=20, overlap=19, touch=4)})
            scope = summary["colorado"]
            self.assertEqual((scope["missing"], len(scope["labels"])), (3, 14))
            self.assertEqual(scope["labels"]["Primary Lic Cremating"]["credentials"], 131)
            self.assertEqual(scope["labels"]["Primary Lic Cremating"]["past_expiration"], 45)
            labels = ["Primary Lic " + key for key in ("Transporting", "Refrigerating", "Cremating", "Embalming")]
            opts = [s for label in labels for s in ("--specialty", label)]
            proof, = self.cli("joint service controls", ["services", output, pin, *opts])
            self.assertEqual(proof["matches"], dict(credentials=84, classes=dict(FES=71, FH=10, CM=3),
                                                    past_expiration=19, status_date_conflict=6, conditional=4))
            result = self.cli("joint service and expiration", ["show", output, pin, *opts,
                                                               "--flag", "past_expiration"], 19)
            self.assertTrue(all(r["state"] == "CO" and any(set(labels) <= set(p.get("specialties", []))
                                for v in r["evidence"]["versions"] for p in v["rows"]) for r in result))
            self.assertEqual(summary["changes"]["Same credential fields"], 860)
            self.assertEqual(summary["changes"]["Class added to projection"], 194)
            self.assertEqual(summary["environmental"],
                             dict(candidates=3642, dated=1398, missing_date=2244,
                                  positive_window=612, zero_window=3030, unknown_window=0, animal_terms=385))
            self.assertEqual(sum(s["environmental"]["candidates"] for s in states), 3642)
            self.assertEqual(sum(s["records"] for s in states), len(rows))
            for key, expected in dict(status_date_conflict=18, address_review=390, expanded_scope=194,
                                      conditional=7, takeover_reference=18, multiple_locations=21,
                                      no_listed_location=213, date_with_zero_window=786, crematory_marker=48,
                                      distinct_action_fields=70, action_reported=131, past_expiration=533,
                                      no_license_number=6, error_marker=3, prior_discipline_marker=47).items():
                self.assertEqual(summary["flags"][key], expected)
            added = [r for r in rows if "expanded_scope" in r["flags"]]
            self.assertEqual(Counter(r["license_class"] for r in added), {"FH": 166, "CM": 28})
            self.assertTrue(all(r["previous"] is None and "not_active_marker" in r["flags"] for r in added))
            self.assertTrue(all("license_class" not in r and r["related"] == [] and r["statuses"] == []
                                for r in rows if r["source"] == "6.01"))
            ny = [r for r in rows if r["source"] == "3.01"]
            self.assertEqual(sum(len(r["evidence"]["locations"]) for r in ny), 1767)
            for r in ny:
                target = r["evidence"]["company"].get("takenoverbycemetery")
                if target:
                    self.assertIn("ny:"+target, [e["id"] for e in r["related"]])
            with self.assertRaisesRegex(ValueError, "overlap"):
                history._check_history(payload["provenance"]["current"], payload["provenance"]["previous"])
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                inspections.read(Path(args[1]), Path(args[3]), "0"*64)

    suite = unittest.TestSuite()
    for cls in ([EnvironmentalTests] if inspect else [ProjectionTests, HistoryTests]):
        suite.addTests(unittest.defaultTestLoader.loadTestsFromTestCase(cls))
    suite.addTests(unittest.defaultTestLoader.loadTestsFromTestCase(Live))
    return log.run_suite(suite, HERE.parent/"target/test-logs"/(name + ".jsonl"), action=action)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        unittest.main(verbosity=2)
    if {"extract": 4, "illinois": 5, "build": 11}.get(sys.argv[1]) != len(sys.argv):
        sys.exit(__doc__)
    sys.exit(replay(sys.argv[1:]))
