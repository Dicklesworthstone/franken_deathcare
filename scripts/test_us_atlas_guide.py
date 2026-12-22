"""Portable guide and bookmark checks, plus a logged, offline test of the rendered reader."""
from html.parser import HTMLParser
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import unittest
from urllib.parse import parse_qs, urlsplit
import uuid

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/"planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_atlas_guide as guide
import us_atlas_previews as previews
import us_sites as site


class GuideTests(unittest.TestCase):
    def test_preview_headers_and_destinations(self):
        self.assertEqual(previews.NAMES, ("preview", "trip", "loss", "journey", "closure", "radius", "impact",
                                         "calendar", "slots", "mix"))
        for wrong in (b"", b"not an image", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"):
            with self.assertRaises(ValueError):
                previews.dimensions(wrong)
        with self.assertRaisesRegex(previews.PreviewError, "original L-ODBL"):
            previews.inputs(HERE)

    def test_all_examples_are_edition_bound(self):
        cases = guide._cases()
        self.assertEqual(len(cases), 18)
        self.assertEqual(sum("timing" not in view for *_, view in cases), 13)
        self.assertEqual(len({case[0] for case in cases}), len(cases))
        self.assertEqual(sum(view["roads"] is not None for *_, view in cases if "timing" not in view), 4)
        self.assertEqual(sum(view["roads"] is not None for *_, view in cases), 5)
        version = guide.journeys._edition()
        for *_, view in cases:
            link = urlsplit(guide._case_link(view, version))
            self.assertEqual((link.scheme, link.netloc, link.path, link.query), ("", "", "journeys.html", ""))
            fields = parse_qs(link.fragment, strict_parsing=True)
            self.assertEqual(list(fields), ["edition", "view"])
            self.assertEqual(fields["edition"], [version])
            self.assertEqual(json.loads(fields["view"][0]), view)
            keys = ["v", "roads", "room", "area", "level", "year", "origin", "measure", "reach", "rule", "reference"]
            self.assertEqual(list(view), keys+(["timing"] if "timing" in view else []))
            self.assertEqual((view["v"], view["year"]), (3, 2025))
            if view["room"]:
                self.assertEqual(view["room"]["roads"], bool(view["roads"]))
            if view["roads"]:
                self.assertEqual(set(view["roads"]), {"ids", "code"})
                self.assertEqual(view["roads"]["code"], view["origin"])
        for bad in ([], ["5"], [True], [0], [2**32], [5, 5], [7, 6]):
            with self.assertRaises(ValueError):
                guide._view("1" if not bad else "391650319073", "shared", ways=bad)
        settings = dict(growth=25, reserve=0, focus="PA", roads=False)
        for bad in ({}, {"growth": 501}, {"reserve": True}, {"focus": "B"}, {"roads": True}, {"extra": 1}):
            with self.assertRaises(ValueError):
                guide._view("391650319073", "shared", room=settings | bad if bad else {})
        for key, reach in (("radiusExtra", None), ("shared", 5000)):
            with self.assertRaises(ValueError):
                guide._view("391650319073", key, reach=reach)

    def test_calendar_cases_and_refusals(self):
        views = [v for *_, v in guide._cases() if "timing" in v]
        self.assertEqual([v["area"] for v in views], ["US", "FL", "US", "PA", "US"])
        for v in views:
            x = v["timing"]
            self.assertEqual(list(x), ["arrival", "lag", "first_wait", "second_wait", "weekdays_only",
                                       "site_window", "road_window", "roads", "intake"]+(["mix"] if v is views[4] else []))
            self.assertEqual(list(x["intake"]), ["days", "seed", "growth", "reserve", "national", "replays"])
            self.assertEqual(bool(v["roads"]), x["roads"])
        self.assertEqual(views[1]["timing"]["road_window"], ["2025-01-25"]*2)
        self.assertEqual(views[1]["timing"]["site_window"], ["2025-01-23"]*2)
        self.assertEqual(views[2]["timing"]["intake"]["replays"], 3)
        self.assertTrue(views[3]["timing"]["intake"]["national"])
        self.assertEqual(views[4]["timing"]["mix"], dict(cremation="ov_explicit", cemetery="ov_cemetery",
                                                      shift=0, remainder=1000))
        d = "2025-01-23"
        for settings in (dict(area="CA"), dict(intake=guide.Intake()), dict(replays=3), dict(mix=guide.Mix()),
                         dict(schedule=guide.Schedule(d), mix=guide.Mix(cremation="crematorium")),
                         dict(schedule=guide.Schedule(d), mix={}),
                         dict(schedule=guide.Schedule(d, site_window=(d, d))),
                         dict(schedule=guide.Schedule(d, road_window=(d, d))),
                         dict(schedule=guide.Schedule("2025-12-26"), intake=guide.Intake(days=2)),
                         dict(schedule=guide.Schedule(d), intake=guide.Intake(seed=2**32-1), replays=2)):
            with self.assertRaises(ValueError):
                guide._view("420912010042", "covered", **settings)

    def test_edition_pin_table_and_refusals(self):
        edition, pin = "b"*20, "a"*64
        files = {name: (i+1, str(i)*64) for i, name in enumerate(
            ("index.json", "index.html", "journeys.html", "roads.fdc"))}
        header = f"CURRENT · {edition}\nindex={pin}\n"
        body = "".join(f"| `{name}` | {size} | `{sha}` |\n" for name, (size, sha) in files.items())
        data = (header+body).encode()
        guide._match(data, edition, pin, files)
        for bad in (data.replace(b"CURRENT", b"old"), data.replace(pin.encode(), b"x"),
                    data.replace(b"roads.fdc", b"other"), data+header.encode(), data.replace(b" 2 ", b" 4 ")):
            with self.assertRaises(ValueError):
                guide._match(bad, edition, pin, files)
        with self.assertRaises(ValueError):
            guide._render(data, "obsolete", pin)

    def test_references_keep_source_templates_out_of_navigation(self):
        def link(href):
            return guide._source_link(re.fullmatch(r'<a href="([^"]+)">(.*?)</a>', f'<a href="{href}">label</a>'))

        self.assertEqual(link("#test"), '<a href="#test">label</a>')
        self.assertIn('rel="noopener noreferrer"', link("https://example.org/"))
        for name in ("us_journeys.py", "us_journey_impact.js", "us_journeys.html"):
            self.assertIn("scripts/"+name, link(name))
            self.assertNotIn("href", link(name))
        for name in ("../README.md", "obsolete.html", "old/guide.html", "/atlas", "file:///"):
            with self.assertRaises(ValueError):
                link(name)


class _Reader(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = []
        self.links = []
        self.resources = []
        self.commands = 0
        self.studies = {}

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.append(attrs["id"])
        if "src" in attrs or tag in {"img", "iframe", "link", "object", "embed", "base"}:
            self.resources.append(tag)
        if tag == "pre":
            self.commands += 1
        if tag == "a":
            self.links.append(attrs["href"])
            if "data-case" in attrs:
                self.studies[attrs["data-case"]] = attrs["href"]


def _read_browser(folder, edition):
    from playwright.sync_api import sync_playwright
    scratch = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True)
    profile = scratch/("fdc-guide-"+uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], set()
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1440, "height": 980})
        try:
            ctx.set_default_timeout(150000)
            ctx.on("weberror", lambda exc: errors.append(str(exc.error)))
            ctx.on("request", lambda req: requests.add(req.url.split(":")[0]))
            p = ctx.pages[0]
            start = (folder/guide.FILE).as_uri()
            for what, query in (("obsolete", "old"), ("duplicate", edition+"&edition="+edition)):
                p.goto(start+"?edition="+query)
                yield what+" guide link refused", [p.is_visible("#obsolete"), p.locator("a").count()], [True, 0]
            p.goto(start+"?edition="+edition)
            live = folder == Path("/Volumes/USBNVME16TB/franken_deathcare/L-ODBL/CURRENT")
            # The browser renders this label in capitals. Check both the source text
            # and what the reader sees, including the treatment of archived copies.
            yield "edition marker", p.text_content("#mode"), "CURRENT" if live else "Research replay"
            yield "visible edition marker", [p.is_visible("#mode"), p.inner_text("#mode")], [
                True, "CURRENT" if live else "RESEARCH REPLAY"]
            yield "current edition style", p.locator("#mode").evaluate("el => el.classList.contains('live')"), live
            for width in (1440, 1050, 951, 950, 760, 701, 700, 390, 320):
                p.set_viewport_size({"width": width, "height": 844})
                sizes = p.evaluate("""()=>[document.documentElement.scrollWidth<=innerWidth,
                    ...[...document.querySelectorAll(".bar,.study,.action,main pre,#launch")]
                    .filter(e=>e.scrollWidth>e.clientWidth+1).map(e=>e.id||e.tagName)]""")
                yield f"reader width {width}", sizes, [True]
            p.click("#show")
            p.fill("#find", "371190059261")
            p.press("#find", "Enter")
            yield "narrow search result", "Mecklenburg County" in p.inner_text(".hit"), True
            yield "narrow search closed", p.is_visible("#side"), False
            p.set_viewport_size({"width": 1440, "height": 960})
            p.fill("#find", "unlisted phrase with zero matches")
            yield "no matches", p.inner_text("#amount"), "0 matches"
            p.press("#find", "Escape")
            yield "restore all chapters", p.is_visible("#toc"), True
            p.click('#toc a[href="#service-journeys"]')
            yield "read journey section", urlsplit(p.url).fragment, "service-journeys"
            for key in ("atlas", "journeys"):
                with ctx.expect_page() as popup:
                    p.click("#"+key)
                page = popup.value
                try:
                    selector = "#editionTag" if key == "atlas" else "#edition"
                    page.locator(selector).wait_for()
                    page.locator(selector, has_text=edition).wait_for()
                    yield key+" edition", edition in page.inner_text(selector), True
                    yield key+" return link", page.is_visible("#fieldGuide"), live
                    # Both chapters must identify themselves on narrow screens.
                    # Only the installed edition offers a route back to the guide.
                    for width in (1051, 1050, 791, 790, 621, 620, 410, 390, 320, 375):
                        page.set_viewport_size({"width": width, "height": 812})
                        visible = page.locator(selector).evaluate("""node=>{
                            const r=node.getBoundingClientRect();
                            return r.width>0 && r.height>0 && r.left>=0 && r.right<=innerWidth &&
                                node.scrollWidth<=node.clientWidth+1;
                        }""")
                        yield f"{key} navigation at {width}", [
                            page.is_visible(selector) and visible, page.is_visible("#fieldGuide")], [True, live]
                    if live:
                        for width in (375, 1440):
                            page.set_viewport_size({"width": width, "height": 960})
                            with ctx.expect_page() as returning:
                                page.click("#fieldGuide")
                            back = returning.value
                            try:
                                back.locator("#mode").wait_for()
                                yield f"{key} round trip at {width}", back.inner_text("#mode"), "CURRENT"
                                yield f"{key} chapter at {width}", urlsplit(back.url).fragment, (
                                    "service-journeys" if key == "journeys" else "")
                            finally:
                                back.close()
                finally:
                    page.close()
            for key, title, _, _, view in guide._cases():
                p.select_option("#examples", key)
                card = p.locator(f'[data-case="{key}"]')
                yield title+" section", urlsplit(p.url).fragment, key
                with ctx.expect_page() as popup:
                    card.click()
                page = popup.value
                try:
                    page.locator('#app[data-run="1"][aria-busy=false],#status.error').first.wait_for()
                    yield title+" restored", page.is_visible("#savedStatus"), True
                    yield title+" controls", [page.input_value("#"+k) for k in ("code", "scale", "measure")], [
                        view["origin"], view["level"], view["measure"]]
                    if view["roads"]:
                        # A newly opened study has never had a reader. A failed
                        # attachment, tested separately, deliberately sets it to null.
                        yield title+" awaiting local graph", [
                            page.input_value("#impactWays"), page.is_visible("#impactResult"),
                            page.evaluate("()=>street.current()===undefined"),
                            page.locator("#streetFile").evaluate("el => el.files.length"),
                            page.locator("#impactFile").evaluate("el => el.files.length")], [
                                ", ".join(str(i) for i in view["roads"]["ids"]), False, True, 0, 0]
                        page.click("#impactRun")
                        yield title+" refuses to calculate without file", [
                            page.inner_text("#impactStatus"), page.is_visible("#impactResult"),
                            page.get_attribute("#impactPanel", "data-run")], [
                                "Choose roads.fdc from this CURRENT directory first.", False, None]
                    if room := view["room"]:
                        yield title+" recovery settings", [
                            page.input_value("#"+k) for k in ("growth", "reserve", "allocationRegion", "allocationRoads")
                        ], [str(room["growth"]), str(room["reserve"]), room["focus"], "closed" if room["roads"] else "open"]
                        yield title+" no cached result", page.inner_text("#capacityResults"), ""
                    if timing := view.get("timing"):
                        yield title+" applied area", page.evaluate("world.r.area"), view["area"]
                        yield title+" calendar controls", page.evaluate("timingView.snapshot()"), timing
                        yield title+" awaiting replay", [
                            page.is_visible("#timeRun"), page.is_visible("#calendarResult"),
                            page.is_visible("#slotResult")], [True, False, False]
                        if "mix" in timing:
                            yield title+" service controls", [
                                page.is_visible("#mixRun"), page.input_value("#mixOther"),
                                page.input_value("#mixFile"), page.is_visible("#mixResult")], [True, "ov_cemetery", "", False]
                            page.click("#mixRun")
                            page.locator('#mixResult[data-run="1"], #mixStatus.tone').first.wait_for()
                            yield title+" joint schedule", page.evaluate("""() => {
                                const v=timingView.trial();
                                return v && [v.verification, v.fixed.recovered, v.both.recovered, v.both.upper,
                                  v.both.shared_dates, v.separate_overcount];
                            }"""), ["winter", 639, 2794, 2794, 135, [694, 694]]
                    initial = {"120570140071": 8, "391650319073": 6, "09001035400": 20, "420034090013": 33,
                               "081230021051": 6, "120570141192": 6, "371190059261": 4, "420912010042": 84,
                               "480291619021": 2, "550939603003": 4}
                    yield title+" intact pairs", page.locator("#centerDetail .pairs dd").first.inner_text(), str(
                        initial[view["origin"]])
                    # These are the main map totals before any optional road test runs.
                    residents = {"try-four-cases": 137585342, "what-qualifies": 207175452,
                                 "follow-the-same-residents-across-scenarios": 5309,
                                 "how-many-alternatives-are-independent": 33109062,
                                 "how-close-are-the-backups": 9194274, "try-a-single-fixed-circle": 110986,
                                 "what-if-a-county-loses-all-its-listings": 306349,
                                 "who-depends-on-the-same-roads": 214009524,
                                 "four-comparisons-for-one-closure": 54456,
                                 "what-changes-the-estimate": 33109062,
                                 "two-independent-pairs-share-a-road": 10563537,
                                 "when-two-stages-fail-together": 1076232,
                                 "how-much-can-both-stops-absorb": 88436462,
                                 "how-do-the-service-dates-change-access": 88436462,
                                 "when-outages-fall-on-different-days": 54456,
                                 "who-can-fit-into-the-same-dates": 39857606,
                                 "who-gets-the-available-room": 9879987,
                                 "how-many-appointments-can-both-services-share": 39857606}
                    yield title+" map residents", page.inner_text("#mapKey strong"), f"{residents[key]:,} residents"
                    if key == "follow-the-same-residents-across-scenarios":
                        yield title+" exclusive sets", page.inner_text("#mapKey strong"), "5,309 residents"
                    if view["measure"] == "radiusExtra":
                        yield title+" radius result", page.inner_text("#mapKey strong"), "9,194,274 residents"
                    page.click("#saveView")
                    saved = page.input_value("#savedUrl")
                    expected = (folder/"journeys.html").as_uri()+"#"+urlsplit(card.get_attribute("href")).fragment
                    yield title+" reserialized inputs", site.digest(saved.encode()), site.digest(expected.encode())
                finally:
                    page.close()
            yield "no network", sorted(requests), ["file"]
            yield "no page errors", errors, []
        finally:
            ctx.close()


def _national(folder, pin, log, chrome, capture=False):
    class VerifiedReader(unittest.TestCase):
        def test_bound_reader_and_studies(self):
            ok = dict(exit=0, rows=1, stderr="")
            raw, observed, _ = log.run("verify all four files and reproduce guide", ["verify", str(folder), pin],
                                       ok, 900)
            self.assertEqual(observed, ok)
            info = site.decode(raw)
            version = info["edition"]
            self.assertEqual((version, info["index_sha256"], info["source_sha256"]),
                             (guide.journeys._edition(), pin, site.digest(guide.SOURCE.read_bytes())))
            content = site.checked(folder/guide.FILE, info["guide_sha256"])
            identities = previews.inputs(folder)
            self.assertEqual(len(identities), 5)
            with self.assertRaisesRegex(previews.PreviewError, "inputs changed during verification"):
                previews.create(folder, version, {}, identities[:-1])
            reader = _Reader()
            reader.feed(content.decode())
            reader.close()
            self.assertFalse(reader.resources)
            self.assertEqual(len(reader.ids), len(set(reader.ids)))
            self.assertEqual(reader.commands, guide.SOURCE.read_text().count("\n```sh\n"))
            self.assertEqual(len(reader.studies), 18)
            self.assertEqual(reader.studies, {k: guide._case_link(v, version) for k, *_, v in guide._cases()})
            for url in reader.links:
                if url.startswith("#"):
                    self.assertIn(url[1:], reader.ids)
                elif not url.startswith(("http://", "https://")):
                    parts = urlsplit(url)
                    self.assertIn(parts.path, ("index.html", "journeys.html"))
                    self.assertEqual(parse_qs(parts.fragment)["edition"], [version])
            for cmd, key in [("verify", "0"*64), ("build", pin)]:
                attempt = subprocess.run([sys.executable, "-IB", "-Werror", log.script, cmd, str(folder), key],
                                         cwd=HERE.parent, capture_output=True, timeout=120)
                self.assertEqual((attempt.returncode, attempt.stdout), (2, b""))
                self.assertIn(b"guide verification failed (ValueError)", attempt.stderr)
                self.assertEqual(site.checked(folder/guide.FILE, info["guide_sha256"]), content)
            if chrome:
                for name, actual, expected in _read_browser(folder, version):
                    log.events.append(dict(step="Chrome guide "+name, observed=actual, expected=expected))
                    self.assertEqual(actual, expected, name)
            if capture:
                raw, observed, _ = log.run("capture fresh offline previews", ["previews", str(folder), pin], ok, 1800)
                self.assertEqual(observed, ok)
                report = site.decode(raw)
                self.assertEqual(report["edition"], version)
                images = report["previews"]
                self.assertEqual(set(images), {name+".png" for name in previews.NAMES})
                for name, row in images.items():
                    data = site.checked(folder/name, row["sha256"])
                    size = list(previews.dimensions(data))
                    expected = [row["width"], row["height"], row["bytes"]]
                    log.events.append(dict(step="preview "+name, observed=[*size, len(data)], expected=expected,
                                           result_sha256=row["sha256"]))
                    self.assertEqual([*size, len(data)], expected)
                with self.assertRaises(ValueError):
                    previews.destinations(folder)
                attempt = subprocess.run([sys.executable, "-IB", "-Werror", log.script, "previews", str(folder), pin],
                                         cwd=HERE.parent, capture_output=True, timeout=120)
                self.assertEqual((attempt.returncode, attempt.stdout), (2, b""))
                self.assertIn(b"preview.png already exists", attempt.stderr)
                self.assertEqual(previews.inputs(folder), identities)
                for name, row in images.items():
                    site.checked(folder/name, row["sha256"])

    return unittest.defaultTestLoader.loadTestsFromTestCase(VerifiedReader)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        unittest.main(verbosity=2)
    args = sys.argv[1:]
    capture = args[-1:] == ["--previews"]
    if capture:
        args.pop()
    with_browser = args[-1:] == ["--chrome"]
    if with_browser:
        args.pop()
    if len(args) != 3 or args[0] != "--verify":
        sys.exit("Use --verify DIRECTORY PIN [--chrome] [--previews]")
    runner = CommandLog(HERE/"us_atlas_guide.py")
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(GuideTests)
    suite.addTests(_national(Path(args[1]).resolve(strict=True), args[2], runner, with_browser, capture))
    sys.exit(runner.run_suite(suite, HERE.parent/"target/test-logs/us-atlas-guide.jsonl",
                              chrome=with_browser, previews=capture, index_sha256=args[2]))
