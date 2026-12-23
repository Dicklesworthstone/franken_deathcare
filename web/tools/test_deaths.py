"""Offline checks on the issue-week reduction used by the site refresh."""
import datetime as dt
import unittest

from deaths import revision_table, snapshot, week_end


class RevisionTableTest(unittest.TestCase):
    def test_year_boundary_cutoff_and_missing_values(self):
        self.assertEqual(week_end(202452), dt.date(2024, 12, 28))
        self.assertEqual(week_end(202501), dt.date(2025, 1, 4))
        records = [
            {"time_value": 202452, "issue": 202501, "value": 0},
            {"time_value": 202452, "issue": 202525, "value": 41},
            {"time_value": 202502, "issue": 202503, "value": "Suppressed"},
            {"time_value": 202502, "issue": 202504, "value": None},
        ]
        early = revision_table(records)
        self.assertEqual(early["rows"][0][0], 0)
        self.assertEqual(early["rows"][1], [None] * 13)
        self.assertEqual(early["rows"][2][:2], ["suppressed", None])
        self.assertEqual(early["settled"], [None] * 3)
        records.append({"time_value": 202452, "issue": 202526, "value": 42})
        settled = revision_table(reversed(records))
        self.assertEqual(settled["settled"], [42, None, None])
        self.assertEqual(settled["settledIssues"], ["2025-06-28", None, None])
        self.assertEqual(settled["rows"], early["rows"])

    def test_refresh_dates_are_independent(self):
        first = {"time_value": 202501, "issue": 202502, "value": 12}
        older = snapshot(revision_table([first]), ("2025-02-01", {}))
        state = snapshot(revision_table([first]), ("2025-07-01", {}))
        national = snapshot(revision_table([first, dict(first, issue=202503, value=16)]), ("2025-02-01", {}))
        self.assertEqual(state["reports"], older["reports"])
        self.assertNotEqual(state["asOf"], older["asOf"])
        self.assertEqual(national["asOf"], older["asOf"])
        self.assertNotEqual(national["reports"], older["reports"])

    def test_conflicts_and_invalid_observations_fail_refresh(self):
        seen = {"time_value": 202501, "issue": 202502, "value": 4}
        self.assertEqual(revision_table([seen, seen]), revision_table([seen]))
        self.assertEqual(revision_table([dict(seen, value="4")]), revision_table([seen]))
        for value in (3, -1, 1.5, False, float("nan"), "unknown"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                revision_table([seen, dict(seen, value=value)])
        with self.assertRaises(ValueError):
            revision_table([dict(seen, issue=202452)])
        with self.assertRaises(ValueError):
            revision_table([dict(seen, value=None)])


if __name__ == "__main__":
    unittest.main()
