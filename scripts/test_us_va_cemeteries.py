"""Pass NEW_EXTERNAL_DIRECTORY for real CLI replay. Append --chrome for offline Playwright UI checks."""
from collections import Counter
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_sites as site
import us_va_cemeteries as va
from planning_test_log import CommandLog

LOG = CommandLog(HERE / "us_va_cemeteries.py")


def sample():
    names = ["North Lawn", "East Hills", "South Gardens"]
    inventory = [dict(state="New York", cemetery_name=name, latitude="41", longitude="-73", burial_space=space)
                 for name, space in zip(names, sorted(va.SPACE), strict=True)]
    spaces = [dict(burial_space=name, n="1") for name in sorted(va.SPACE)]
    states = [dict(state=code, n="3", named="3", labels="1", geo="1") for code in sorted(va.REGIONS - {"NY"})]
    states += [dict(state="NY", n="39", named="39", labels="4", geo="12"),
               dict(n="4", named="4", labels="1", geo="0")]
    groups = [dict(state="NY", cem_name=name, n="12", geo="4")
              for name in ["North-Lawn", "East Hills", "East Hills."]]
    total = [dict(n="196", named="196", labels="8", geo="63")]
    coverage = [dict(state="NY", n="36", geo="12", groups="3")]
    return dict(inventory=inventory, spaces=spaces, groups=groups, states=states, total=total, coverage=coverage)


class CemeteryTests(unittest.TestCase):
    def test_archival_scope_and_ambiguity(self):
        data = va.reconcile(**sample())
        first, second, third = data["inventory"]
        self.assertEqual(first["locator"], dict(records=12, geocoded=4))
        self.assertEqual([second["match"], third["match"]], ["ambiguous", "unmatched"])
        self.assertIsNone(second["locator"])
        self.assertIsNone(third["locator"])
        self.assertEqual(data["jurisdictions"]["NY"]["below_threshold"], 3)
        self.assertEqual(data["jurisdictions"]["PR"]["records"], 3)
        self.assertEqual(data["other_or_missing"], dict(records=4, geocoded=0, below_threshold=4))
        self.assertEqual(data["archive"]["below_threshold"], 160)
        self.assertNotIn(b"North-Lawn", site.encoded(data))
        self.assertEqual(set(va.STATE_CODES.values()), va.REGIONS)
        changed = sample()
        changed["inventory"][2]["cemetery_name"] = "NORTH LAWN"
        rows = va.reconcile(**changed)["inventory"]
        self.assertTrue(all(r["match"] == "ambiguous" and r["locator"] is None for r in rows))

    def test_bad_pages_and_duplicates(self):
        for key in ("states", "groups", "spaces", "inventory", "total", "coverage"):
            for duplicate in (True, False):
                bad = sample()
                if duplicate:
                    bad[key].append(bad[key][0])
                else:
                    bad[key].pop(0)
                with self.assertRaises(ValueError, msg=key):
                    va.reconcile(**bad)
        for key, limit in [("groups", va.GROUP_LIMIT), ("states", 500), ("coverage", 500)]:
            bad = sample()
            bad[key] = [bad[key][0]] * limit
            with self.assertRaisesRegex(ValueError, "capped"):
                va.reconcile(**bad)

    def test_control_and_field_drift(self):
        for key, edits in [
                ("total", dict(n="195", named="195")), ("total", dict(labels="999")),
                ("total", dict(geo="64")), ("states", dict(named="0")), ("states", dict(geo="4")),
                ("states", dict(n="-3")), ("groups", dict(geo="0")), ("groups", dict(n="9")),
                ("groups", dict(state="unknown")), ("groups", dict(geo="13")),
                ("groups", dict(extra="value")), ("inventory", dict(burial_space="active")),
                ("inventory", dict(contact="extra")), ("inventory", dict(state="XX")),
                ("inventory", dict(latitude="91")), ("inventory", dict(longitude="NaN"))]:
            bad = sample()
            bad[key][0].update(edits)
            with self.assertRaises(ValueError, msg=f"{key} {edits}"):
                va.reconcile(**bad)

    def test_source_versions_and_privacy(self):
        self.assertEqual(len(va._registry()), 64)
        for view, (key, name, updated, modified) in va.VIEWS.items():
            core = {"Publisher": "Department of Veterans Affairs", "License": va.CC0, "Public Access Level": "public"}
            if view == va.INVENTORY:
                core["Temporal Applicability"] = va.PERIOD
            meta = dict(id=view, name=name, rowsUpdatedAt=updated, viewLastModified=modified,
                        metadata=dict(custom_fields={"Common Core 3": core}))
            self.assertEqual(va._revision(view, meta)["source"], key)
            for change in (dict(id="other"), dict(rowsUpdatedAt=updated-1), dict(viewLastModified=modified+1)):
                with self.assertRaises(ValueError):
                    va._revision(view, dict(meta, **change))
            for field in core:
                with self.assertRaises(ValueError):
                    va._revision(view, dict(meta, metadata=dict(custom_fields={"Common Core 3":
                                                                              {**core, field: "changed"}})))
        for view, query in va.QUERIES.values():
            self.assertNotRegex(str(query), "contact|address|birth|death|decedent|section|site_num|phone|first|last")
            if view == va.LOCATOR:
                selection = query.get("$select") or query["$query"]
                self.assertIn("count(*)", selection)
                self.assertNotIn("location_point", selection.replace("count(location_point)", ""))
        self.assertEqual(va.QUERIES["groups"][1]["$having"], "count(*) >= 10")

    def test_markup_and_invalid_search(self):
        body = dict(name="</script><script>invalid()</script>")
        page = va._render(body)
        self.assertNotIn(b"<script>invalid()", page)
        self.assertEqual(read_payload(page), body)
        for state, query in [("ZZ", None), ("NY", "!!!")]:
            with self.assertRaisesRegex(ValueError, "invalid VA search"):
                va.find(HERE, "", state, query)


def read_payload(page):
    return site.decode(page.split(b'id="data" type="application/json">', 1)[1].split(b"</script>", 1)[0])


def live_replay(output, chrome):
    class LiveReplay(unittest.TestCase):
        def run_cli(self, step, args, error=False):
            expected = dict(exit=0, rows=1, stderr="")
            if error:
                expected = dict(exit=2, rows=0, stderr="usage: us_va_cemeteries.py [-h] {capture,find} ...\n"
                                "us_va_cemeteries.py: error: VA verification failed (ValueError)")
            out, observed, _ = LOG.run(step, list(map(str, args)), expected, 360)
            self.assertEqual(observed, expected)
            if error:
                self.assertEqual(out, b"")
            else:
                return site.decode(out)

        def test_va_capture_and_search(self):
            result = self.run_cli("VA capture", ["capture", output])
            pin = result["index_sha256"]
            self.assertEqual(result["matches"], {"candidate": 116, "unmatched": 54})
            receipt = site.decode(site.checked(output / "receipt.json", result["receipt_sha256"]))
            self.assertEqual(receipt["index_sha256"], pin)
            self.assertEqual(len(receipt["requests"]), 10)
            for key, request in receipt["requests"].items():
                self.assertEqual(set(request), {"url", "fetched", "sha256"})
                if key in va.PINS:
                    self.assertEqual(request["sha256"], va.PINS[key])
            data = site.decode(site.checked(output / "index.json", pin))
            self.assertEqual(data.pop("html_sha256"), result["html_sha256"])
            html = site.checked(output / "index.html", result["html_sha256"])
            self.assertIn(b"connect-src 'none'", html)
            self.assertEqual(read_payload(html), data)
            self.assertEqual(data["archive"], dict(records=8423164, labels=148139, geocoded=6820375,
                                                   groups_at_threshold=32521, below_threshold=403769))
            self.assertEqual(set(data["jurisdictions"]), va.REGIONS)
            self.assertEqual(data["other_or_missing"]["records"], 11673)
            for key in ("records", "geocoded", "below_threshold"):
                subtotal = sum(area[key] for area in data["jurisdictions"].values())
                self.assertEqual(subtotal + data["other_or_missing"][key], data["archive"][key])
            self.assertEqual(Counter(r["historical_space"] for r in data["inventory"]),
                             {"Open": 77, "Closed": 75, "Cremation Only": 18})
            self.assertTrue(all(set(r) == {"row", "state", "name", "lat_lon", "historical_space",
                                           "match", "locator"} for r in data["inventory"]))
            args = ["find", output, pin]
            ny = self.run_cli("New York candidate", [*args, "NY", "--name", "calverton"])
            self.assertEqual(ny["archive"]["records"], 837042)
            row, = ny["inventory"]
            self.assertEqual(row["locator"], {"records": 283877, "geocoded": 283877})
            row, = self.run_cli("Unmatched label", [*args, "NY", "--name", "Albany Rural"])["inventory"]
            self.assertIsNone(row["locator"])
            self.assertEqual(self.run_cli("Puerto Rico", [*args, "PR"])["archive"]["records"], 86952)
            self.assertEqual(self.run_cli("No inventory", [*args, "DE"])["inventory"], [])
            self.run_cli("Wrong digest", ["find", output, "0"*64, "NY"], True)
            damaged = output.with_name(output.name + "-incomplete")
            site.new_output(damaged, output)
            site.write_new(damaged / "index.json", site.encoded(data))
            self.run_cli("Incomplete index", ["find", damaged, pin, "PR"], True)
            if chrome:
                self.check_browser()

        def check_browser(self):
            from playwright.sync_api import sync_playwright

            profile = output.with_name(output.name + "-chrome")
            site.new_output(profile, output)
            errors, schemes = [], []
            with sync_playwright() as pw:
                browser = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True,
                                                               headless=True)
                try:
                    page = browser.pages[0]
                    page.set_default_timeout(5000)
                    page.on("pageerror", lambda exc: errors.append(str(exc)))
                    page.on("request", lambda req: schemes.append(req.url.split(":")[0]))
                    page.goto((output.resolve() / "index.html").as_uri())
                    rows = page.locator("#rows tr")
                    self.assertEqual(rows.count(), 170)
                    for label, count in (("Open", 77), ("Closed", 75), ("Cremation Only", 18), ("All labels", 170)):
                        page.select_option("#space", label=label)
                        self.assertEqual(rows.count(), count)
                    page.select_option("#state", "NY")
                    self.assertEqual(rows.count(), 7)
                    page.fill("#query", "Calverton")
                    self.assertEqual(rows.count(), 1)
                    self.assertIn("283,877", rows.first.inner_text())
                    page.select_option("#match", "unmatched")
                    self.assertTrue(page.locator("#empty").is_visible())
                    page.fill("#query", "Albany")
                    self.assertIn("Unknown", rows.first.inner_text())
                    page.click("#clear")
                    self.assertEqual(rows.count(), 170)
                    page.select_option("#match", "candidate")
                    self.assertEqual(rows.count(), 116)
                    page.click("#clear")
                    page.select_option("#state", "PR")
                    self.assertIn("86,952", page.locator("#context").inner_text())
                    page.select_option("#state", "DE")
                    self.assertEqual(rows.count(), 0)
                    page.select_option("#state", "NY")
                    for width in (1280, 800, 768, 375, 320):
                        page.set_viewport_size({"width": width, "height": 812})
                        self.assertLessEqual(page.evaluate("document.documentElement.scrollWidth"), width)
                    self.assertEqual(schemes, ["file"])
                    self.assertEqual(errors, [])
                finally:
                    browser.close()

    return unittest.defaultTestLoader.loadTestsFromTestCase(LiveReplay)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(CemeteryTests)
    if len(sys.argv) == 2 or (len(sys.argv) == 3 and sys.argv[2] == "--chrome"):
        chrome = len(sys.argv) == 3
        suite.addTests(live_replay(Path(sys.argv[1]), chrome))
        sys.exit(LOG.run_suite(suite, HERE.parent / "target/test-logs/us-va-cemeteries.jsonl",
                               sources=va.PINS, chrome=chrome))
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
