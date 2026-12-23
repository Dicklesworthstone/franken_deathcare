"""Exercise the actual offline UI. All test input comes from the pinned local edition."""
import os
from pathlib import Path
from urllib.parse import parse_qs, urlencode, urlsplit
import uuid

import us_sites as site


def digest(value):
    return site.digest(site.encoded(value))


def saved_view(url):
    view, = parse_qs(urlsplit(url).fragment, strict_parsing=True)["view"]
    return site.decode(view)


def compare_calendar(p, expected):
    actual = p.evaluate("timingView.report()")
    yield "input area", p.evaluate("world.r.area"), expected["settings"]["area"]
    for k in ("totals", "delay", "peak", "resident_days", "selected"):
        yield k, actual[k], expected[k]
    for k in ("counties", "days"):
        yield "every "+k, digest(actual[k]), digest(expected[k])
    errors = [abs(n-expected["resident_death_weights"][k][field])
              for k, v in actual["resident_death_weights"].items() for field, n in v.items()]
    yield "death weight precision", len(errors) == 12 and max(errors) <= .0005001, True
    if not expected["origin"]:
        return
    detail = p.evaluate("""()=>{
      const v=timingView.detail();
      const path=q=>q&&({home:L.homes[q[0]][0],end:L.ends[q[2]][0],first_m:q[1],second_m:q[3],total_m:total(q)});
      const site=s=>({id:L[s.stage][s.k][0],day:s.day,suspended_by:s.suspended_by,station:s.station,
        removed:s.removed,road_loss_active:s.road_loss_active});
      const pair=z=>z&&({...path(z.path),first:site(z.first),second:site(z.second)});
      if(!v.intact)return {code:v.code,intact:null};
      const q=v.incumbent;
      return {code:v.code,county:v.county,residents:v.residents,arrival:v.arrival,intact:path(v.intact),
        same_day:pair(v.same_day),same_day_pairs:v.same_day_pairs,days:v.days,
        grid:v.grid.map(x=>({...x,best:path(x.best)})),
        earliest:v.earliest&&{...pair(v.earliest),delay:v.earliest.delay},
        incumbent:{first_m:q.first_m,second_m:q.second_m,roads_fit:q.roads_fit,first:site(q.first),second:site(q.second)}};
      }""")
    reference = expected["origin"]
    for k in detail:
        x, y = detail[k], reference[k]
        if y and k in ("same_day", "earliest", "incumbent"):
            y = dict(y)
            for stage in ("first", "second"):
                y[stage] = {key: y[stage].get(key) for key in ("id", "day", "suspended_by", "station",
                                                              "removed", "road_loss_active")}
        if k in ("days", "grid"):
            x, y = digest(x), digest(y)
        yield "origin "+k, x, y


def compare_slots(p, expected):
    import unittest
    from test_us_journey_timing_national import verify_slots
    actual = p.evaluate("timingView.allocation()")
    for k in ("totals", "days", "replays"):
        yield k, actual[k], expected[k]
    # The residual cut and optimum value are invariant. Individual flows can take
    # different augmenting paths. Check each timetable against its own balances.
    verify_slots(unittest.TestCase(), dict(actual, intake=expected["intake"], schedule=expected["schedule"]))
    yield "checked timetables", sorted(actual["scenarios"]), ["both", "first", "fixed", "second"]
    for label, v in actual["scenarios"].items():
        y = expected["scenarios"][label]
        for k in ("reachable", "recovered", "unrecovered", "geographic_loss", "no_room_path",
                  "competition_loss", "min_cut", "area", "graph", "cut", "cohorts", "largest_cut_slots"):
            if k in ("cohorts", "largest_cut_slots"):
                yield label+" "+k, digest(v[k]), digest(y[k])
            else:
                yield label+" "+k, v[k], y[k]
        yield label+" daily cuts", [[x["day"], x["first_cut"], x["second_cut"]] for x in v["service_days"]], [
            [x["day"], x["first_cut"], x["second_cut"]] for x in y["service_days"]]


def replay(folder, cases):
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        scratch = Path(os.environ["BIG_SCRATCH"]).resolve(strict=True)
        profile = scratch/("fdc-appointments-"+uuid.uuid4().hex)
        site.new_output(profile)
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", headless=True, offline=True,
                                                   viewport={"width": 1460, "height": 1150})
        try:
            p = ctx.pages[0]
            p.set_default_timeout(180000)
            errors, requests = [], set()
            p.on("pageerror", lambda e: errors.append(str(e)))
            p.on("request", lambda req: requests.add(urlsplit(req.url).scheme))
            yield from _exercise(p, folder, cases)
            yield "offline only", sorted(requests), ["file"]
            yield "no page errors", errors, []
        finally:
            ctx.close()


def _exercise(p, folder, cases):
    chapter = (folder/"journeys.html").as_uri()

    def open_page(url):
        p.goto("about:blank")
        p.goto(url)
        p.locator('#app[data-run="1"][aria-busy=false], #status.error').first.wait_for()
        if p.is_visible("#status.error"):
            raise AssertionError(p.inner_text("#status"))

    def apply(button="#apply"):
        n = int(p.get_attribute("#app", "data-run"))
        p.click(button)
        p.locator(f'#app[data-run="{n+1}"][aria-busy=false], #status.error').first.wait_for()
        if p.is_visible("#status.error"):
            raise AssertionError(p.inner_text("#status"))

    def open_panel(key="timingPanel"):
        if not p.locator("#"+key).evaluate("node=>node.open"):
            p.click("#"+key+">summary")

    def find(code):
        p.fill("#code", code)
        p.press("#code", "Enter")
        p.wait_for_function("code=>focus?.p[0]===code", arg=code)

    def set_dates(arrival, lag=2, first=1, second=2, weekdays=""):
        open_panel()
        for k, value in (("arrival", arrival), ("lag", lag), ("firstWait", first), ("secondWait", second)):
            p.fill("#"+k, str(value))
        p.select_option("#weekdays", weekdays)

    def run(label, kind="time", button=None):
        id_ = "calendarResult" if kind == "time" else "slotResult"
        n = int(p.get_attribute("#"+id_, "data-run") or 0)
        p.click(button or "#"+kind+"Run")
        p.locator(f'#{id_}[data-run="{n+1}"], #{kind}Status.tone, #status.error').first.wait_for()
        yield label+" visible", p.is_visible("#"+id_), True
        yield label+" status", p.inner_text("#"+kind+"Status"), ""
        check = compare_calendar if kind == "time" else compare_slots
        for name, x, y in check(p, cases[label]):
            yield label+" "+name, x, y

    def save(button):
        p.click("#"+button)
        url = p.input_value("#savedUrl")
        p.click("#savedClose")
        return url

    def width():
        return p.evaluate("document.documentElement.scrollWidth<=window.innerWidth")

    def refused(key, text):
        p.click("#"+key+"Run")
        p.locator("#"+key+"Status.tone").wait_for()
        return text in p.inner_text("#"+key+"Status") and not p.is_visible(
            "#calendarResult" if key == "time" else "#slotResult")

    def matrix(key, stage, metric):
        p.select_option("#slotStrategy", key)
        p.select_option("#slotStage", stage)
        if p.is_visible("#slotRegion"):
            p.select_option("#slotRegion", metric)
        data = p.evaluate("""([key,stage,metric])=>{
          const v=timingView.allocation().scenarios[key];
          const rows=Array.from(document.querySelectorAll("#slotMatrix tbody tr"));
          const n=td=>Number(td.textContent.replaceAll(",","").replace("·","0"));
          const dates=v.service_days.map(d=>d.day).filter(d=>v.timetable.some(z=>z[stage]===d&&z[metric]));
          const count=(t,d)=>v.timetable.filter(z=>(!t||z.arrival===t)&&(!d||z[stage]===d)).reduce((a,z)=>a+z[metric],0);
          const cohorts=v.cohorts.map(q=>q.day);
          const compare=(t,i)=>[...dates,null].every((d,j)=>n(rows[i].cells[j+1])===count(t,d));
          return [dates.length,rows.length===cohorts.length+1&&[...cohorts,null].every(compare)];
        }""", [key, stage, metric])
        return data[0] > 0 and data[1]

    open_page(chapter)
    open_panel()
    yield "high product uses all integer bits", p.evaluate("dailyRoom.offset(2197810935,10014009)"), 5124345
    yield from run("winter", button="#timingExample")
    yield "dated station evidence", all(x in p.inner_text("#timeCenter") for x in (
        "Jan 27", "USC00477226", "Jan 24", "missing", "Jan 23", "48 of 360")), True
    yield "December cutoff", p.get_attribute("#timeRange", "max"), "359"
    p.click("#timeCenter details>summary")
    yield "six date pairs", p.locator("#timeGrid tbody tr").count(), 6
    p.click("#timeMore>summary")
    p.fill("#timeSearch", "55093")
    yield "one reporting county", p.locator("#timeCountyTable tbody tr").count(), 1
    p.click("#peakScheduled")
    yield "peak date", p.input_value("#arrival"), cases["winter"]["peak"]["scheduled_lost"]
    p.click("#peakFlexible")
    yield "remaining peak", p.input_value("#arrival"), cases["winter"]["peak"]["lost"]
    p.press("#timeRange", "End")
    yield "last complete arrival", p.input_value("#arrival"), "2025-12-26"
    p.press("#timeRange", "Home")
    yield "first complete arrival", p.input_value("#arrival"), "2025-01-01"
    p.click("#timeMore>summary")
    set_dates("2025-12-31", 0, 0, 0)
    yield from run("instant")
    yield "late intake refused", refused("slot", "2025"), True
    set_dates("2025-12-27")
    yield "late arrival refused", refused("time", "complete window"), True
    set_dates("2025-01-21")
    p.fill("#slotRuns", "3")
    yield from run("cold", "slot")
    for key in ("fixed", "first", "second", "both"):
        for stage in ("first", "second"):
            yield "date grid "+key+" "+stage, matrix(key, stage, "recovered"), True
    p.fill("#slotRuns", "1")
    yield "no stale slot proof", p.is_visible("#slotResult"), False
    p.fill("#slotReserve", "1")
    yield from run("reserve", "slot")
    p.fill("#slotReserve", "0")
    p.select_option("#state", "PA")
    yield "editing main controls clears results", p.evaluate("!timingView.allocation()&&!timingView.report()"), True
    apply()
    yield from run("local", "slot")
    p.select_option("#slotPool", "national")
    yield from run("national", "slot")
    yield "area timetable", matrix("both", "first", "area"), True
    yield "area range visible", "394–410" in p.inner_text("#areaRange"), True
    p.set_viewport_size({"width": 390, "height": 844})
    yield "narrow trial layout", width(), True
    p.click("#slotProof details>summary")
    yield "narrow service ledger", width(), True
    link = save("slotSave")
    separate = saved_view(save("mixSave"))
    yield "two-service save includes both inventories", separate["timing"]["mix"], dict(
        cremation="ov_explicit", cemetery="ov_cemetery", shift=0, remainder=1000)
    yield "two-service save preserves main slot link", digest(save("saveView")), digest(link)
    trial = save('slotResult button:has-text("Save this trial")')
    yield "two-service save preserves visible slot trial", digest(trial), digest(link)
    open_page(link)
    yield "slot settings restored", p.evaluate("timingView.snapshot().intake"), dict(
        days=7, seed=1, growth=25, reserve=0, national=True, replays=1)
    yield "bookmark includes no allocations", p.is_visible("#slotResult"), False
    yield "canonical slot link", digest(save("saveView")), digest(link)
    p.fill("#slotRuns", "32")
    p.click("#slotRun")
    p.click("#slotCancel")
    yield "cancel discards partial trials", [p.is_visible("#slotResult"), "Canceled" in p.inner_text("#slotStatus")], [False, True]
    p.fill("#slotSeed", "4294967295")
    yield "overflow refused", refused("slot", "32 bits"), True
    p.fill("#slotRuns", "1")
    p.fill("#slotSeed", "1")
    p.select_option("#state", "WI")
    p.select_option("#unknown", "drop")
    apply()
    find("550939603003")
    set_dates("2025-01-23")
    yield from run("strict")
    yield "narrow calendar layout", width(), True
    yield "strict center cannot finish", "No pair within" in p.inner_text("#timeCenter"), True
    p.set_viewport_size({"width": 1460, "height": 1150})
    apply("#reset")
    for name, value in (("state", "CT"), ("scale", "TR")):
        p.select_option("#"+name, value)
    p.click("#more")
    for name, value in (("entry", "no-service"), ("cap", "250"), ("local", "local"),
                        ("priority", "total"), ("year", "2021")):
        p.select_option("#"+name, value)
    p.fill("#budget", "18")
    p.click("#stress")
    for name, value in (("trigger", "SNWD-150"), ("stages", "ends"), ("drop", "09110")):
        p.select_option("#"+name, value)
    apply()
    find("09001035400")
    set_dates("2025-01-23", 1, 2, 3, "ends")
    p.select_option("#siteSpan", "some")
    yield from run("snow")
    yield "calendar survives a binding budget", refused("slot", "combined limit"), True
    p.fill("#siteStop", "2025-01-21")
    yield "reversed closing dates refused", refused("time", "listing losses"), True
    p.select_option("#siteSpan", "all")
    p.fill("#budget", "45")
    apply("#recover")
    p.fill("#slotSeed", "4294967295")
    p.fill("#intakeDays", "14")
    p.fill("#slotGrowth", "0")
    p.fill("#slotReserve", "1")
    yield from run("tracts", "slot")
    apply("#reset")
    p.select_option("#state", "CO")
    p.click("#stress")
    p.fill("#dropAt", "ov:77ba4dfd-5c48-40df-ab55-3b31221bd067")
    apply()
    find("081230021051")
    set_dates("2025-12-26")
    p.select_option("#siteSpan", "some")
    p.fill("#siteStart", "2025-12-26")
    p.fill("#siteStop", "2025-12-26")
    yield from run("circle")
    open_panel("impactPanel")
    apply("#impactJoint")
    p.select_option("#state", "FL")
    apply()
    set_dates("2025-01-23")
    p.select_option("#timingRoads", "closed")
    yield "no unverified road calendar", refused("time", "road"), True
    p.click("#timeToRoads")

    def roads():
        p.locator("#impactFile").set_input_files(folder/"roads.fdc")
        p.locator("#impactStatus", has_text="Graph connected").wait_for()
        p.click("#impactRun")
        p.locator('#impactResult:visible,#impactStatus.error').first.wait_for()
        if p.is_visible("#impactStatus.error"):
            raise AssertionError(p.inner_text("#impactStatus"))

    roads()
    p.select_option("#siteSpan", "some")
    p.fill("#siteStop", "2025-01-23")
    p.select_option("#roadSpan", "some")
    p.fill("#roadStart", "2025-01-25")
    yield from run("closure")
    closure = save("timeSave")
    open_page(closure)
    yield "dates restore without access", [
        p.input_value("#siteStart"), p.input_value("#siteStop"), p.input_value("#roadStart"),
        p.input_value("#roadStop"), p.input_value("#impactWays"), p.evaluate("!street.current()"),
        p.is_visible("#calendarResult")], ["2025-01-23", "2025-01-23", "2025-01-25", "2025-01-25", "10978146", True, False]
    yield "canonical road calendar link", digest(save("timeSave")), digest(closure)
    yield "saved exclusions require replay", refused("time", "Reconnect"), True
    roads()
    yield from run("closure")
    p.fill("#arrival", "2025-01-21")
    p.fill("#slotReserve", "1")
    yield from run("road slots", "slot")
    p.fill("#impactWays", "")
    yield "editing ways clears dated work", [p.is_visible("#slotResult"), p.is_visible("#calendarResult"),
                                            p.evaluate("!timingView.allocation()")], [False, False, True]
    yield "road trial cannot silently reopen", refused("slot", "road"), True
    # The browser validates the canonical encoding before using any settings.
    # Make each altered link from the actual view the browser emitted.
    parts = urlsplit(closure)
    raw = parse_qs(parts.fragment)["view"][0]
    for name, source, target in (
            ("negative lag", '"lag":2', '"lag":-1'),
            ("fractional wait", '"first_wait":1', '"first_wait":1.1'),
            ("road window without test", '"roads":true', '"roads":false'),
            ("reversed date range", '"2025-01-25","2025-01-25"', '"2025-01-25","2025-01-24"'),
            ("duplicate timing key", '"lag":2', '"lag":2,"lag":2'),
            ("nonboolean scope", '"national":false', '"national":0'),
            ("unknown field", '"replays":1', '"replays":1,"cached":true')):
        wrong = raw.replace(source, target, 1)
        if wrong == raw:
            raise AssertionError("unchanged refusal input for "+name)
        fragment = urlencode(dict(edition=cases["winter"]["journeys"]["edition"], view=wrong))
        p.goto("about:blank")
        p.goto(chapter+"#"+fragment)
        p.locator("#status.error").wait_for()
        yield "invalid link "+name, p.is_visible("#app"), False
