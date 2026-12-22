"""Run with DIRECTORY INDEX_SHA256. Uses installed Chrome and Playwright, with the browser offline."""
import os
from pathlib import Path
import sys
import unittest
import uuid

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
import us_board_history as history
import us_headless_chrome as chrome
import us_sites as site
from planning_test_log import CommandLog


def _check_detail(page, r):
    detail = page.locator("#detail")
    yield "detail identifier", detail.get_attribute("data-id") == r["id"]
    yield "original name", detail.locator("h2").text_content() == r["name"]
    yield "source row references", site.decode(detail.locator("pre").text_content()) == r
    text = detail.inner_text()
    yield "dated observation", r["as_of"] in text
    if "license_class" in r:
        versions = r["evidence"]["versions"]
        yield "business states", all(v["status"] in text for v in versions)
        yield "capture comparison", r["change"] in text
        if r["previous"]:
            yield "earlier capture", r["previous"]["as_of"] in text
        expected = r["license_class"] + " / " + (r["code"] or "Unnumbered filing")
        yield "class and number", detail.locator(".term-id").first.inner_text() == expected
        if r["code"] is None:
            yield "filing has no number", "Unnumbered filing" in text and "No credential number" in text
        for v in versions:
            for k in ("issued", "effective", "renewed", "expires"):
                if v.get(k):
                    yield k + " date", v[k] in text
            if v.get("dba"):
                yield "trade name", v["dba"] in text
        if r["state"] == "CO":
            for specialty_set in r["specialty_sets"]:
                if not specialty_set:
                    yield "missing specialty", "Specialty field not reported" in text
                for label in specialty_set:
                    yield "exact specialty", label in text
        context = [p["context"] for v in versions for p in v["rows"] if "context" in p]
        actions = [c for c in context if c.get("action")]
        yield "separate action rows", len(actions) == detail.locator(".action").count()
        for c in actions:
            yield "action entry and dates", all(c[k] in text for k in ("action", "start", "end") if c[k])
        for c in context:
            if c.get("status_reason"):
                yield "status reason", c["status_reason"] in text
    elif r["source"] == "3.01":
        e = r["evidence"]
        yield "corporation status", e["company"]["status"] in text
        yield "one entry per listed location", len(e["locations"]) == detail.locator(".term").count()
        for entry in e["locations"]:
            loc = entry["location"]
            if loc.get("cemeteryname"):
                yield "listed label", loc["cemeteryname"] in text
    else:
        observed = detail.locator("dl").first.locator("dd").all_text_contents()
        fields = r["evidence"]["inspection"]
        yield "agency dates and counts", observed == [
            str(fields[k]) if fields[k] is not None else "Not reported"
            for k in ("last", "federal", "state_agency", "total", "air", "water", "waste")]
        yield "environmental limits", "20 completed quarters" in text and "off-site" in text


def _service_table(page, label, summary):
    rendered = page.locator("#serviceRows tr").evaluate_all(
        "tr => tr.map(row => Array.from(row.cells, c => c.textContent))")
    yield label + " label count", len(rendered) == len(summary["labels"])
    yield label + " exact labels", [r[0] for r in rendered] == sorted(summary["labels"])
    for row in rendered:
        expected = summary["labels"][row[0]]
        counts = [expected["credentials"], *(expected["classes"].get(k, 0) for k in ("FES", "FH", "CM")),
                  expected["past_expiration"], expected["conditional"]]
        yield label + " " + row[0], row[1:] == [str(n) for n in counts]
    m = summary["matches"]
    yield label + " counts", page.inner_text("#serviceCount") == (
        f'{m["credentials"]} matching numbers · {m["past_expiration"]} past expiration · '
        f'{m["status_date_conflict"]} with conflicting active markers · {m["conditional"]} conditional')
    yield label + " results available", page.is_enabled("#openServices") == bool(m["credentials"])


def _services(page, rows):
    page.click("#servicesTab")
    pair = ["Primary Lic Transporting", "Primary Lic Refrigerating"]
    four = [*pair, "Primary Lic Embalming", "Primary Lic Cremating"]
    for button, choices in [("clearServices", []), ("servicePair", pair), ("serviceFour", four)]:
        page.click("#"+button)
        for choice in ("servicePair", "serviceFour"):
            yield choice + " preset state", (page.get_attribute("#"+choice, "aria-pressed") == "true") == (button == choice)
        summary = history.services(rows, choices)
        yield from _service_table(page, button, summary)
        page.click("#openServices")
        yield button + " active filter", page.is_visible("#activeServices")
        yield button + " matching records", page.inner_text("#count").startswith(
            str(summary["matches"]["credentials"]) + " records")
        page.select_option("#flag", "past_expiration")
        yield button + " expiration intersection", page.inner_text("#count").startswith(
            str(summary["matches"]["past_expiration"]) + " records")
        active, *_ = history.select(rows, state="CO", source="3.09", flag="past_expiration", specialties=choices)
        yield from _check_detail(page, active)
        page.click("#reset")
        yield button + " clear", not page.is_visible("#activeServices")
        page.click("#servicesTab")
    for name in ("Human Remains Natural Reduction", "Primary Lic HR Natural Reduction"):
        page.get_by_role("checkbox", name=name, exact=True).check()
    yield "separate natural reduction categories", page.is_disabled("#openServices") and page.inner_text(
        "#serviceCount").startswith("0 matching numbers")
    page.click("#clearServices")
    yield "clear empty selection", page.is_enabled("#openServices")
    # Exercise the actual checkboxes in both directions, including the transition
    # from one published specialty list to another without resetting the picker.
    published = {tuple(sorted(labels)) for r in rows if r["source"] == "3.09"
                 for labels in r["specialty_sets"]}
    yield "all published specialty lists", len(published) == 61
    previous = set()
    for n, selection in enumerate(sorted(published), 1):
        selected = set(selection)
        for name in sorted(previous ^ selected):
            page.get_by_role("checkbox", name=name, exact=True).set_checked(name in selected)
        previous = selected
        yield from _service_table(page, f"published list {n}", history.services(rows, selected))
    page.click("#clearServices")


def _walk(page, payload, il):
    summary, rows = payload["summary"], payload["records"]
    by_id = {r["id"]: r for r in rows}
    yield "loaded reader", page.is_visible("#app") and not page.is_visible("#problem")
    yield "attribution", payload["rights"]["attribution"] in page.inner_text("#terms")
    yield "reader lane", payload["rights"]["lane"] in page.inner_text("#lane")
    yield "metrics", page.locator(".number").count() == 4
    yield "exact embedded data", site.decode(page.text_content("#data")) == payload
    yield "first result page", page.locator(".item").count() == 7 and page.is_disabled("#prev")
    yield "first match", page.get_attribute("#detail", "data-id") == rows[0]["id"]
    page.click("#next")
    yield "next page", page.get_attribute("#detail", "data-id") == rows[7]["id"]
    page.click("#prev")
    page.locator(".item").nth(1).focus()
    page.keyboard.press("Enter")
    yield "keyboard open", page.get_attribute("#detail", "data-id") == rows[1]["id"]
    yield "keyboard focus", page.evaluate("document.activeElement.id") == "detail"
    page.click("#back")
    yield "return focus", page.evaluate("document.activeElement.id") == "results"
    page.fill("#query", "no-such-credential-57-zzz")
    yield "empty selection", page.locator(".item").count() == 0 and page.is_disabled("#next")
    yield "missing example", "No matching records" in page.inner_text("#detail")
    page.click("#reset")
    for name, n in summary["categories"].items():
        page.select_option("#category", name)
        yield "category " + name, page.inner_text("#count").startswith(f"{n:,} record")
        yield "category selection", by_id[page.get_attribute("#detail", "data-id")]["category"] == name
    page.click("#reset")
    for f, n in summary["flags"].items():
        page.select_option("#flag", f)
        yield "flag " + f, page.inner_text("#count").startswith(f"{n:,} record")
        active = by_id[page.get_attribute("#detail", "data-id")]
        yield "first matching record", active == next(r for r in rows if f in r["flags"])
        if f in {"conditional", "ownership_marker", "no_license_number", "error_marker", "trade_name",
                 "date_with_zero_window", "no_inspection_date", "distinct_action_fields", "no_listed_location",
                 "missing_specialty"}:
            yield from _check_detail(page, active)
    for button in page.locator("#examples button").all():
        button.click()
        flag = button.get_attribute("data-flag")
        yield "example " + flag, page.input_value("#flag") == flag and button.get_attribute("aria-pressed") == "true"
        active = by_id[page.get_attribute("#detail", "data-id")]
        yield from _check_detail(page, active)
        if active["related"]:
            first = active["related"][0]
            dest = first["id"]
            if "dates" in first:
                dates = first["dates"]
                link = page.locator(".link").first
                for side in ("selected", "related"):
                    expected = " to ".join(dates[side]) if dates[side] else "Unresolved"
                    yield side + " published range", expected in link.inner_text()
                yield "one comparison per link", page.locator(".comparison").count() == len(active["related"])
            page.locator(".link").first.click()
            yield "follow review link", page.get_attribute("#detail", "data-id") == dest
            yield "no identity collapse", dest != active["id"] and page.input_value("#flag") == flag
    page.click("#reset")
    trade = next(r for r in rows if "trade_name" in r["flags"])
    dba = next(v["dba"] for v in trade["evidence"]["versions"] if v.get("dba"))
    terms = [trade["id"], dba, trade["evidence"]["versions"][0]["city"]]
    if not il:
        ny = [r for r in rows if r["source"] == "3.01"]
        for r in ny:
            names = {p["location"].get("cemeteryname") for p in r["evidence"]["locations"]}
            if set(r["aliases"]) != names - {r["name"], "", None}:
                raise AssertionError("location aliases differ from NY location labels")
        yield "all NY location aliases", len(ny) == 1945
        # The December file has no different location labels. Exercise the actual
        # predecessor, referenced corporation, municipality and any distinct labels.
        predecessor = next(r for r in ny if "takeover_reference" in r["flags"])
        target = by_id["ny:" + predecessor["evidence"]["company"]["takenoverbycemetery"]]
        terms.extend([predecessor["name"], target["name"],
                      next(p["location"]["citytownname"] for r in ny for p in r["evidence"]["locations"]
                           if p["location"].get("citytownname")),
                      next(r["code"] for r in rows if r["source"] == "6.01")])
        terms.extend(label for r in ny for label in r["aliases"])
    for term in terms:
        matches = list(history.select(rows, query=term))
        page.fill("#query", term)
        yield "CLI search count", page.inner_text("#count").startswith(f"{len(matches):,} record")
        yield "CLI search first", page.get_attribute("#detail", "data-id") == matches[0]["id"]
    page.click("#reset")
    yield "state view availability", page.is_visible("#statesTab") == (not il)
    yield "service view availability", page.is_visible("#servicesTab") == (not il)
    if il:
        yield "separate source", page.is_disabled("#state") and page.input_value("#state") == "IL"
        yield "share alike", payload["rights"]["license"] in page.inner_text("#terms")
        yield "no Census cells", not page.locator("#stateRows tr").count()
        yield "no Colorado rows", not page.locator("#serviceRows tr").count()
    else:
        page.click("#statesTab")
        rendered = page.locator("#stateRows tr").evaluate_all(
            "rows => rows.map(row=>Array.from(row.cells,cell=>cell.textContent))")
        yield "all jurisdictions", len(rendered) == 51
        for cells, state in zip(rendered, payload["states"], strict=True):
            expected = [str(state["rank"] or "—"), state["state"]]
            expected.extend(f'{state["cbp"][key]["employers"]:,}' for key in ("812210", "812220"))
            yield state["state"] + " controls and note", cells[:4] == expected and state["note"] in cells[5]
        for state in ("NY", "TX", "PA", "CT", "CO", "DC"):
            page.click("#statesTab")
            page.click('tr[data-state="' + state + '"] button')
            expected = sum(r["state"] == state for r in rows)
            yield state + " drilldown", page.input_value("#state") == state and page.inner_text(
                "#count").startswith(f"{expected:,} record")
        page.select_option("#category", "Public cemetery")
        yield "state and class intersection", not page.locator(".item").count()
        page.click("#reset")
        yield from _services(page, rows)
    page.click("#sourcesTab")
    for period in ("current", "previous"):
        if period not in payload["provenance"]:
            continue
        for src in payload["provenance"][period]["sources"].values():
            text = page.text_content("#sources")
            yield "board provenance", src["as_of"] in text and all(m["sha256"] in text for m in src["requests"])
            if src.get("page_rows"):
                yield "published page lengths", " + ".join(map(str, src["page_rows"])) in text
    page.locator("#sources summary").first.click()
    yield "source detail disclosure", page.locator("#sources pre").first.is_visible()
    for width, scheme in [(1320, "light"), (992, "dark"), (744, "light"), (385, "dark"), (320, "light")]:
        page.set_viewport_size({"width": width, "height": 800})
        page.emulate_media(color_scheme=scheme)
        for tab in (["sourcesTab", "browseTab"] if il else ["statesTab", "servicesTab", "sourcesTab", "browseTab"]):
            page.click("#"+tab)
            yield f"{width}px {tab} width", page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        page.locator("#examples button").first.click()
        page.locator(".item").first.click()
        yield f"{width}px selected record", page.evaluate("document.activeElement.id==='detail' && "
                                                         "document.documentElement.scrollWidth <= innerWidth")


class BrowserLaunchTests(unittest.TestCase):
    def test_dedicated_profile_and_pipe(self):
        # Validate paths only. This test must not open or launch a browser.
        root = HERE.parent.parent
        flags = ["--headless", "--remote-debugging-pipe"]
        profile = f"--user-data-dir={HERE}"
        self.assertEqual(chrome._profile([*flags, profile], root), HERE)
        for args in (flags, [flags[0], profile], [flags[1], profile], [*flags, profile, profile]):
            with self.assertRaisesRegex(ValueError, "headless Playwright"):
                chrome._profile(args, root)
        for path in (root, root.parent, HERE.parent, HERE/".."/HERE.name, Path(__file__)):
            with self.assertRaisesRegex(ValueError, "dedicated profile"):
                chrome._profile([*flags, f"--user-data-dir={path}"], root)


def run(folder, pin):
    from playwright.sync_api import sync_playwright

    payload, receipt = history.read(folder, pin)
    il = receipt["lane"] == "L-ODBL"
    log = CommandLog(HERE/"us_board_history.py")
    name = "us-board-history-il-browser" if il else "us-board-history-browser"

    class OfflineBrowser(unittest.TestCase):
        def check(self, label, result):
            # Only check outcomes enter the log, especially for the ODbL reader.
            log.events.append(dict(step="Chrome " + label, expected=True, observed=result))
            self.assertIs(result, True, label)

        def test_real_file(self):
            root = Path(os.environ["BIG_SCRATCH"]).resolve(strict=True) / ("fdc-boards-" + uuid.uuid4().hex)
            site.new_output(root)
            if il:
                root = root/"L-ODBL"
                site.new_output(root)
            profile = root/"profile"
            site.new_output(profile)
            launcher = HERE/"us_headless_chrome.py" if sys.platform == "darwin" else None
            errors, requests, closed = [], [], []
            url = (folder/"index.html").as_uri()
            with sync_playwright() as pw:
                ctx = pw.chromium.launch_persistent_context(
                    profile, channel="chrome", executable_path=launcher, offline=True, headless=True, color_scheme="light",
                    viewport={"width": 1320, "height": 960})
                ctx.on("close", lambda _: closed.append("context"))
                try:
                    page = ctx.pages[0]
                    page.on("close", lambda _: closed.append("page"))
                    page.set_default_timeout(60000)
                    page.on("pageerror", lambda exc: errors.append(type(exc).__name__))
                    page.on("console", lambda msg: errors.append(msg.type) if msg.type == "error" else None)
                    page.on("request", lambda req: requests.append(req.url))
                    page.goto(url)
                    for label, result in _walk(page, payload, il):
                        self.check(label, result)
                    self.check("single offline request", requests == [url])
                    self.check("no console or page errors", not errors)
                finally:
                    try:
                        for tab in ctx.pages:
                            tab.close(run_before_unload=False)
                    finally:
                        ctx.close()
            self.check("browser shutdown", sorted(closed) == ["context", "page"])
            if launcher:
                self.check("private browser diagnostics", (root/"chrome.stderr").stat().st_mode & 0o077 == 0)

    suite = unittest.defaultTestLoader.loadTestsFromTestCase(BrowserLaunchTests)
    suite.addTests(unittest.defaultTestLoader.loadTestsFromTestCase(OfflineBrowser))
    return log.run_suite(suite, HERE.parent/"target/test-logs"/(name + ".jsonl"),
                         index_sha256=pin, html_sha256=receipt["html_sha256"])


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(run(Path(sys.argv[1]), sys.argv[2]))
