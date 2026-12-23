"""Actual file-only Chrome replay of the two-service chapter and its saved views."""
from copy import deepcopy
import json
import os
from pathlib import Path
import unittest
from urllib.parse import urlencode, urlsplit
import uuid

import us_sites as site
from test_us_journey_timing_browser import digest, saved_view


def replay(folder, cases):
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        profile = Path(os.environ["BIG_SCRATCH"]).resolve(strict=True)/("fdc-competition-"+uuid.uuid4().hex)
        site.new_output(profile)
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", headless=True, offline=True,
                                                   viewport={"width": 1460, "height": 1150})
        try:
            page = ctx.pages[0]
            page.set_default_timeout(180000)
            errors, requests = [], []
            page.on("pageerror", lambda exc: errors.append(str(exc)))
            page.on("request", lambda req: requests.append(req.url))
            yield from _exercise(page, folder, cases)
            yield "local reads only", sorted({urlsplit(url).scheme for url in requests}), ["file"]
            yield "no browser exceptions", errors, []
        finally:
            ctx.close()


def _compare(actual, expected):
    from test_us_journey_mix_national import verify
    verify(unittest.TestCase(), expected | actual)
    for k in ("binding", "distribution", "services"):
        yield k, digest(actual[k]), digest(expected[k])
    for key in ("fixed", "both"):
        v, y = actual[key], expected[key]
        for k in ("groups", "first_slots", "second_slots", "legs", "switching", "alone", "reserved"):
            yield key+" "+k, v[k], y[k]
        for k in ("cremation", "cemetery"):
            for field in ("displaced", "reachable", "geographic_loss", "no_room_path", "alone", "reserved"):
                yield key+" "+k+" "+field, v["services"][k][field], y["services"][k][field]
        if actual["verification"] != "split":
            # The entire reported timetable, including the focus subset, must
            # be reproduced from just the assignment and dual, never from counts.
            yield key+" schedule", digest(v), digest({k: value for k, value in y.items() if k != "proof"})
        elif y["method"] == "optimized":
            yield key+" contains optimum", v["recovered"] <= y["recovered"] <= v["upper"], True
        else:
            for k in ("recovered", "upper", "gap", "method"):
                yield key+" "+k, v[k], y[k]
    yield "replay count", len(actual["replays"]), len(expected["replays"])
    for trial, answer in zip(actual["replays"], expected["replays"], strict=True):
        for k in ("total", "cremation", "cemetery", "unassigned", "displaced", "seed"):
            yield str(trial["seed"])+" "+k, trial[k], answer[k]
        for k, top in (("fixed", "fixed_upper"), ("recovered", "upper")):
            yield str(trial["seed"])+" compatible "+k, trial[k] <= answer[k] <= trial[top], True


def _exercise(p, folder, cases):
    chapter = (folder/"journeys.html").as_uri()

    def open_page(url, *, invalid=False):
        p.goto("about:blank")
        p.goto(url)
        p.locator('#app[data-run="1"][aria-busy=false], #status.error').first.wait_for()
        if not invalid and p.is_visible("#status.error"):
            raise AssertionError(p.inner_text("#status"))

    def apply(button="#apply"):
        n = int(p.get_attribute("#app", "data-run"))
        p.click(button)
        p.locator(f'#app[data-run="{n+1}"][aria-busy=false], #status.error').first.wait_for()
        if p.is_visible("#status.error"):
            raise AssertionError(p.inner_text("#status"))

    def panel(key="timingPanel"):
        if not p.locator("#"+key).evaluate("node=>node.open"):
            p.click("#"+key+">summary")

    def execute(button):
        n = int(p.get_attribute("#mixResult", "data-run") or 0)
        p.click(button)
        p.locator(f'#mixResult[data-run="{n+1}"], #mixStatus.tone, #status.error').first.wait_for()

    def run(label, verification="split", button="#mixRun"):
        execute(button)
        yield label+" status", p.inner_text("#mixStatus"), ""
        yield label+" visible", p.is_visible("#mixResult"), True
        result = p.evaluate("timingView.trial()")
        yield label+" solution", result["verification"], verification
        for name, actual, expected in _compare(result, cases[label]):
            yield label+" "+name, actual, expected

    def save(button="#mixSave"):
        p.click(button)
        url = p.input_value("#savedUrl")
        p.click("#savedClose")
        return url

    def upload(report):
        panel("mixFileHelp")
        p.set_input_files("#mixFile", {"name": "trial.json", "mimeType": "application/json",
                                       "buffer": site.encoded(report)})

    def refused(fragment):
        p.click("#mixRun")
        p.locator("#mixStatus.tone, #mixResult:visible").first.wait_for()
        return (fragment in p.inner_text("#mixStatus") and not p.is_visible("#mixResult")
                and p.evaluate("timingView.trial()===null"))

    def fits():
        return p.evaluate("""() => document.documentElement.scrollWidth<=window.innerWidth &&
            [...document.querySelectorAll("#mixCards section, #mixStudy label, #mixBreakdown section")]
            .every(e=>e.scrollWidth<=e.clientWidth+1)""")

    open_page(chapter)
    panel()
    first = saved_view(save())
    main = saved_view(save("#saveView"))
    yield "explicit save leaves untouched main view alone", [
        first["timing"]["mix"], "timing" in main], [cases["winter"]["mix"], False]
    yield from run("winter", "winter", "#mixExample")
    yield "historical source", "29-2" in p.text_content("#mixSource"), True
    yield "joint and solo counts", all(k in p.inner_text("#mixCards") for k in ("2,794", "3,488", "694")), True
    yield "desktop", fits(), True
    p.set_viewport_size({"width": 375, "height": 812})
    p.click("#mixResult details:has(#mixShared)>summary")
    version = cases["winter"]["journeys"]["edition"]
    for arm in ("both", "fixed"):
        p.select_option("#mixCalendar", arm)
        yield arm+" shared dates", p.locator("#mixShared tbody tr").count(), min(12, cases["winter"][arm]["shared_dates"])
        yield arm+" timetable", p.locator("#mixTimetable tbody tr").count(), len(cases["winter"][arm]["timetable"])
        links = p.locator("#mixShared a").evaluate_all("""nodes=>nodes.map(a=>{
            const url=new URL(a.href), q=new URLSearchParams(url.hash.slice(1));
            return [url.protocol,url.pathname.endsWith('/index.html'),q.get('edition'),q.get('record')];
        })""")
        yield arm+" source links", links, [
            ["file:", True, version, s["listing"]] for s in cases["winter"][arm]["shared"]]
    p.select_option("#mixCalendar", "both")
    p.click("#mixResult details:has(#mixStates)>summary")
    yield "state rows", p.locator("#mixStates tbody tr").count(), 51
    yield "phone with tables", fits(), True
    for name in ("mixServices", "mixBounds", "mixShared", "mixTimetable", "mixStates"):
        accessible = p.locator("#"+name).evaluate("""table=>{
            const box=table.parentElement, cell=table.querySelector("tbody tr:last-child td:last-child");
            box.scrollTo({left:box.scrollWidth,top:box.scrollHeight,behavior:"instant"});
            const r=cell.getBoundingClientRect(), b=box.getBoundingClientRect();
            box.scrollTo({left:0,top:0,behavior:"instant"});
            return box.tabIndex===0 && getComputedStyle(box).overflowX==="auto" &&
                r.width>0 && r.height>0 && r.left>=b.left-1 && r.top>=b.top-1 &&
                r.right<=b.right+1 && r.bottom<=b.bottom+1;
        }""")
        yield name+" last cell reachable", accessible, True
    saved = save()
    obj = saved_view(saved)
    yield "only rules travel", obj["timing"]["mix"], cases["winter"]["mix"]
    yield "no results in link", set(obj["timing"]).isdisjoint({"proof", "file", "counts", "paths", "prices"}), True
    for button in ("timeSave", "slotSave"):
        other = saved_view(save("#"+button))
        yield button+" keeps only the single-service settings", other["timing"], {
            k: v for k, v in obj["timing"].items() if k != "mix"}
        yield button+" preserves the main two-service link", digest(save("#saveView")), digest(saved)
        trial = save('#mixResult button:has-text("Save this trial")')
        yield button+" preserves the visible trial link", digest(trial), digest(saved)
    p.locator("#mixShared a").first.click()
    p.locator("#record h2").first.wait_for()
    yield "shared date opens its source", p.evaluate("()=>catalog[focus][0]"), (
        cases["winter"]["both"]["shared"][0]["listing"])
    yield "source shows edition on phone", [
        p.is_visible("#editionTag"), version in p.text_content("#editionTag")], [True, True]
    open_page(saved)
    yield "restore inputs without results", [p.is_visible("#mixResult"), p.input_value("#arrival"),
        p.input_value("#mixOther"), p.input_value("#mixFile")], [False, "2025-01-21", "ov_cemetery", ""]
    yield "canonical saved link", digest(save()), digest(saved)
    yield from run("winter", "winter")
    # Dispatch both clicks before the next animation frame resumes the experiment.
    busy, opened, url = p.evaluate("""()=>{
        $("mixRun").click();
        $("timeSave").click();
        const state=[$("timingPanel").getAttribute("aria-busy"),$("savePanel").open,$("savedUrl").value];
        $("savedClose").click();
        return state;
    }""")
    yield "save calendar while computing both services", [
        busy, opened, "mix" in saved_view(url)["timing"]], ["true", True, False]
    p.locator('#timingPanel[aria-busy=false]').wait_for()
    yield "save leaves the running calculation unchanged", p.evaluate("""()=>[
        !$("mixResult").hidden, $("slotResult").hidden, $("mixStatus").textContent,
        timingView.trial()?.both.recovered, timingView.allocation()===null
    ]"""), [True, True, "", cases["winter"]["both"]["recovered"], True]
    # The same valid journeys can come with a weaker certificate. Charging
    # every group covers all paths but does not prove the reported maximum.
    loose = deepcopy(cases["winter"])
    proof = loose["both"]["proof"]
    proof["prices"] = [[[i, proof["unit"]] for i in range(loose["both"]["groups"])], [], []]
    upload(loose)
    execute("#mixRun")
    yield "valid loose bound", p.inner_text("#mixStatus"), ""
    yield "recompute ranges from the uploaded bound", p.evaluate("""()=>{
        const v=timingView.trial();
        return [v.verification,v.both.recovered,v.both.upper,v.both.gap,v.waiting_gain,v.separate_overcount];
    }"""), ["file", 2794, 2808, 14, [2155, 2169], [680, 694]]
    cards = p.inner_text("#mixCards")
    yield "open gap is not a maximum", [
        "2,794–2,808" in cards, "Verified maximum" in cards, "14 more" in p.inner_text("#mixBound")], [True, False, True]
    p.click("#mixForget")
    p.fill("#slotRuns", "32")
    p.click("#mixRun")
    p.click("#mixCancel")
    yield "cancel", ["Canceled" in p.inner_text("#mixStatus"), p.evaluate("timingView.trial()===null")], [True, True]
    p.fill("#slotRuns", "1")
    p.fill("#arrival", "2025-12-26")
    yield "refuse incomplete year", refused("both service windows"), True
    p.fill("#arrival", "2025-01-21")
    p.fill("#mixRemainder", "-1")
    yield "invalid remainder", p.evaluate("!$('mixForm').checkValidity()"), True
    p.fill("#mixRemainder", "1000")
    p.select_option("#state", "WI")
    apply()
    panel()
    p.fill("#slotRuns", "2")
    yield from run("local")
    yield "two seeds", p.locator("#mixSeeds tbody tr").count(), 2
    yield "separate focus", "WI" in p.inner_text("#mixArea"), True
    p.fill("#slotRuns", "1")
    p.fill("#mixShift", "100")
    p.fill("#mixRemainder", "800")
    p.select_option("#slotPool", "national")
    yield "edits clear all prior allocations", p.is_visible("#mixResult"), False
    yield from run("partial")
    yield "unassigned visible", "4,011 unassigned" in p.inner_text("#mixBreakdown"), True
    original = cases["partial"]
    custom = save()
    upload(cases["winter"])
    yield "foreign settings", refused("different edition or experiment"), True
    altered = deepcopy(original)
    altered["both"]["recovered"] = -1
    altered["both"]["timetable"] = []
    upload(altered)
    yield from run("partial", "file")
    yield "link omits selected file", "trial.json" not in save(), True
    save("#timeSave")
    trial = save('#mixResult button:has-text("Save this trial")')
    yield "trial retains custom shares", saved_view(trial)["timing"]["mix"], original["mix"]
    yield "local report leaves trial link unchanged", digest(trial), digest(custom)
    p.set_viewport_size({"width": 1460, "height": 1150})
    for label, fragment in (("changed quantity", "available room"), ("wrong endpoint", "group or service"),
                            ("incomplete upper bound", "missing from the upper bound")):
        bad = deepcopy(original)
        proof = bad["both"]["proof"]
        if label == "changed quantity":
            proof["paths"][0][3] = 2**30
        elif label == "wrong endpoint":
            proof["paths"][0][2] = proof["paths"][-1][2]
        else:
            proof["prices"] = [[], [], []]
        upload(bad)
        yield label, refused(fragment), True
    p.click("#mixForget")
    p.fill("#mixShift", "-1000")
    p.fill("#mixRemainder", "0")
    p.select_option("#state", "US")
    apply()
    p.select_option("#slotPool", "area")
    yield from run("outside")
    p.click("#timingReset")
    yield "reset", [p.input_value("#mixShift"), p.input_value("#mixRemainder"), p.input_value("#mixFile"),
                    p.is_visible("#mixResult")], ["0", "1000", "", False]
    p.select_option("#end", "cemetery")
    apply()
    panel()
    p.fill("#arrival", "2025-01-21")
    yield "complementary inventories", p.evaluate("[...$('mixOther').options].map(x=>x.value)"), [
        "ov_explicit", "ov_cremation", "crematorium"]
    yield from run("other")
    apply("#reset")
    panel()
    p.fill("#arrival", "2025-01-21")
    yield from run("intact")
    p.select_option("#state", "CT")
    p.select_option("#scale", "TR")
    p.click("#more")
    for k, v in (("entry", "no-service"), ("cap", "250"), ("local", "local"), ("priority", "total"), ("year", "2021")):
        p.select_option("#"+k, v)
    p.select_option("#end", "usgs_cemetery")
    p.click("#stress")
    for k, v in (("trigger", "SNWD-150"), ("stages", "ends"), ("drop", "09110"), ("unknown", "drop")):
        p.select_option("#"+k, v)
    apply()
    panel()
    for k, v in (("arrival", "2025-01-23"), ("lag", "1"), ("slotSeed", "4294967295"),
                 ("slotGrowth", "0"), ("slotReserve", "1"), ("intakeDays", "14")):
        p.fill("#"+k, v)
    p.select_option("#weekdays", "ends")
    p.select_option("#siteSpan", "some")
    yield from run("snow")
    apply("#reset")
    panel("impactPanel")
    apply("#impactJoint")
    p.select_option("#state", "FL")
    apply()
    panel()
    p.fill("#arrival", "2025-01-21")
    p.fill("#slotReserve", "1")
    p.fill("#mixShift", "1000")
    p.select_option("#timingRoads", "closed")
    yield "no untested roads", refused("Test the road exclusions"), True
    panel("impactPanel")
    p.set_input_files("#impactFile", folder/"roads.fdc")
    p.locator("#impactStatus", has_text="Graph connected").wait_for()
    p.click("#impactRun")
    p.locator('#impactResult:visible,#impactStatus.error').first.wait_for()
    yield "directed road experiment", p.is_visible("#impactResult"), True
    for k, v in (("siteSpan", "some"), ("roadSpan", "some")):
        p.select_option("#"+k, v)
    p.fill("#siteStop", "2025-01-23")
    p.fill("#roadStart", "2025-01-25")
    yield from run("roads")
    link = save()
    open_page(link)
    yield "road replay requires local access", p.evaluate("!street.current() && !timingView.trial()"), True
    yield "no inherited road file", refused("Reconnect"), True
    for field, value in (("remainder", 1001), ("cremation", "cemetery"), ("proof", "unexpected")):
        changed = deepcopy(obj)
        changed["timing"]["mix"][field] = value
        fragment = urlencode(dict(edition=cases["winter"]["journeys"]["edition"], view=json.dumps(changed, separators=(",", ":"))))
        open_page(chapter+"#"+fragment, invalid=True)
        yield "reject link "+field, p.is_visible("#status.error") and p.is_hidden("#app"), True
