"""Offline, real-file interaction checks shared by both national journey replays."""
import os
from pathlib import Path
import sys
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from us_journey_compare import OUTCOMES
from us_journey_model import CATEGORIES, GEOGRAPHY, LOSSES, site


def _values(report):
    t = report["totals"]
    event = report["settings"]
    last = "lost" if event["day"] or event["remove"] or event["drop_county"] or event["drop_at"] else "total_saves"
    return [f"{n:,}" for n in (t["covered"], t["direct"]-t["covered"], t["exposed"], t[last])]


def verify_counties(page, report):
    """Compare every residential, service and flow row with the CLI, including zeroes."""
    import us_journey_counties as common
    keys = ["residents", "centers", "after", "ctySingle", "ctyLoss", "ctyAdditional",
            "ctyDouble", "ctyOut", "ctyFar", "ctyJoint"]
    rows = page.evaluate("""keys=>{
        const account=a=>keys.map(k=>a[k]);
        const c=world.countyLoss;
        return {total:account(world.stats.a),
                homes:Object.fromEntries(Array.from(world.stats.counties,([k,row])=>[k,account(row)])),
                sites:Object.fromEntries(c.sites),flows:Object.fromEntries(Array.from(c.flows,([k,from])=>[k,
                    Object.fromEntries(Array.from(from,([id,{size,rank,...stats}])=>[id,stats]))]))}
        }""", keys)
    yield "unique exposure", rows["total"], [report["totals"][k] for k in common.RESIDENCE]
    homes = {k: [row[t] for t in common.RESIDENCE] for k, row in report["counties"].items()}
    for label, truth in (("homes", homes), ("sites", report["service_counties"]), ("flows", report["flows"])):
        yield label, site.digest(site.encoded(rows[label])), site.digest(site.encoded(truth))


def verify_impacts(page, report):
    """Compare every centered result, flow, changed dependency, ledger and route witness with the CLI."""
    result = page.evaluate("""code=>{
      const r=roadTest.report();
      const name=(group,key)=>L[group][key][0];
      function path(p){
        return p?{home:name("homes",p[0]),end:name("ends",p[2]),first_m:p[1],second_m:p[3],total_m:total(p)}:null;
      }
      function center(v){
        const data={county:v.row.county,code:v.row.p[0],residents:v.row.p[1],effect:v.effect,
          loss:v.loss,road_stage:v.road_stage,newly_exposed:v.newly_exposed};
        for(const k of roadImpact.cases){
          const z=v[k];
          data[k]={pairs:z.pairs,first_stops:z.first,single:z.single,single_end:z.singleEnd,selected:path(z.p)};
        }
        return data;
      }
      function sites(group,keys){
        return Object.fromEntries(Object.entries(group).map(([key,rows])=>[key,rows.map(v=>{
          const [id,title,state,county]=L[key][v.key];
          return {id,name:title,state,county,...Object.fromEntries(keys.map(k=>[k,v[k]]))};
        })]));
      }
      const detail=code?r.inspect(world.stats.byCode.get(code)):null;
      const proof=detail?roadImpact.witness(world,detail,r.patch):null;
      return {totals:r.totals,exclusions:r.patch.exclusions,search:r.patch.search,
        counties:Object.fromEntries(r.counties),changed_centers:r.changed.map(center),
        movements:sites(r.movements,["left","arrived","lost","net"]),
        dependencies:sites(r.dependencies,["before","overlap","after","joint_only"]),
        resident_death_weights:r.weights,
        origin:detail?{...center(detail),best_by_first:proof.best.map(v=>({...path(v.p),choices:v.choices})),
          independent:proof.pairs.length,disjoint:proof.pairs.map(path),minimum_cut:proof.cut.map(v=>v[0])}:null};
      }""", report["origin"]["code"] if report["origin"] else None)
    for key, observed in result.items():
        expected = report[key]
        if key == "origin" and expected:
            expected = dict(expected)
            proof = expected.pop("proof")
            expected.update({k: proof[k] for k in ("independent", "disjoint", "minimum_cut")})
        if key in ("counties", "changed_centers", "movements", "dependencies"):
            yield "full "+key, site.digest(site.encoded(observed)), site.digest(site.encoded(expected))
        elif key == "resident_death_weights":
            for k, item in observed.items():
                yield k+" bounds", (item["lower"], item["upper"]), (expected[k]["lower"], expected[k]["upper"])
                yield k+" proportional weights", abs(item["proportional"]-expected[k]["proportional"]) <= .001001, True
        else:
            yield key, observed, expected


def impact_checks(p, folder, chapter, cases):
    """Exercise real road selection, scoped counts, alternative witnesses, allocation and bookmarks."""
    p.set_viewport_size({"width": 1440, "height": 1140})
    p.goto("about:blank")
    p.goto(chapter)
    p.locator('#app[data-run="1"][aria-busy=false]').wait_for()
    p.click("#impactPanel>summary")
    p.click("#impactFlorida")
    p.locator('#app[data-run="2"][aria-busy=false]').wait_for()
    yield "sample requires file", p.is_visible("#impactResult"), False
    p.locator("#impactFile").set_input_files(folder/"index.json")
    p.locator("#impactStatus.error").wait_for()
    yield "wrong road file blocked", p.evaluate("()=>street.current()===null"), True

    def connect():
        p.locator("#impactFile").set_input_files(folder/"roads.fdc")
        p.locator("#impactStatus", has_text="Graph connected").wait_for()

    def test(name, button="#impactRun"):
        n = int(p.get_attribute("#impactPanel", "data-run") or "0")
        p.click(button)
        p.locator(f'#impactPanel[data-run="{n+1}"][aria-busy=false],#impactStatus.error').first.wait_for()
        yield name+" verified", p.is_visible("#impactResult"), True
        for label, actual, expected in verify_impacts(p, cases[name]):
            yield name+" "+label, actual, expected

    def room(name):
        curve = cases[name+" room"]
        p.locator("#capacity").evaluate("node=>node.open=true")
        p.select_option("#allocationRegion", curve["focus"] or "")
        p.click("#impactRoom")
        p.locator("#roomThreshold").wait_for()
        yield name+" road limits active", p.input_value("#allocationRoads"), "closed"
        yield name+" smallest sufficient allowance", p.get_attribute("#roomThreshold", "data-pct"), str(
            curve["threshold"]["growth_pct"])
        expected = []
        for v in curve["scenarios"]:
            row = [str(v["growth_pct"])+"%"]+[f"{v[k]:,}" for k in (
                "recovered_if_only_homes_capped", "recovered_if_only_ends_capped", "recovered")]
            if curve["focus"]:
                f = v["focus_recovered"]
                row.append(f"{f['lower']:,}–{f['upper']:,}")
            expected.append(row)
        actual = p.locator("#capacityResults tbody tr").evaluate_all("rows=>rows.map(r=>Array.from(r.cells,c=>c.textContent))")
        yield name+" capacity by stage and focus bounds", actual, expected

    connect()
    for value in ("0", "10978146, 10978146", "4294967296", "10978146.5", "10978146, 4294967295"):
        p.fill("#impactWays", value)
        p.click("#impactRun")
        p.locator("#impactStatus.error").wait_for()
        yield "invalid exclusions "+value, p.is_visible("#impactResult"), False
    p.fill("#impactWays", "10978146")
    p.evaluate("()=>{$('impactRun').click();$('impactCancel').click()}")
    yield "canceled result absent", p.evaluate("()=>!roadTest.report()&&$('impactResult').hidden"), True
    yield from test("road Florida", "#impactFlorida")
    yield from room("road Florida")
    p.locator("#impactDetail button", has_text="Map selected alternative").click()
    p.locator('#streetLab[open][aria-busy=false]').wait_for()
    yield "road population to mapped alternative", p.get_attribute("#streetOutcome", "data-sum"), "39930"
    yield "road layer after transfer", p.input_value("#streetLayer"), "alternative"
    yield from test("road Florida", "#streetImpact")
    yield "road test clears prior allocation", p.inner_text("#capacityResults"), ""
    p.click("#impactDependencies summary")
    yield from test("road joint", "#dependency-homes tbody tr:first-child button")
    yield from room("road joint")
    p.select_option("#impactFilter", "joint_only")
    p.fill("#impactSearch", "120570141192")
    p.locator("#impactCenters button").first.click()
    yield "only together detail", "Neither loss alone" in p.inner_text("#impactDetail"), True
    p.fill("#growth", "501")
    p.click("#saveRoom")
    yield "reject invalid recovery input", p.is_visible("#savePanel"), False
    p.fill("#growth", "19")
    p.fill("#reserve", "7")
    p.select_option("#allocationRegion", "12057")
    p.click("#saveRoom")
    both = p.input_value("#savedUrl")
    yield "recovery in saved summary", "19% growth, 7 extra per listing, focus 12057" in p.inner_text("#savedSummary"), True
    p.click("#savedClose")
    p.click("#impactSave")
    url = p.input_value("#savedUrl")
    yield "both actions save the same settings", site.digest(url.encode()), site.digest(both.encode())
    p.click("#savedClose")
    p.goto("about:blank")
    p.goto(url)
    p.locator("#savedStatus:visible").wait_for()
    yield "restored road inputs require checking", [p.input_value("#impactWays"), p.is_visible("#impactResult"),
                                                    p.evaluate("()=>street.current()==null")], ["10978146", False, True]
    yield "saved recovery settings", [
        p.input_value("#"+k) for k in ("growth", "reserve", "allocationRegion", "allocationRoads")
    ], ["19", "7", "12057", "closed"]
    p.click("#allocate")
    yield "saved recovery requires the graph", "run Test roads" in p.inner_text("#capacityResults"), True
    p.locator("#impactFile").set_input_files(folder/"index.json")
    p.locator("#impactStatus.error").wait_for()
    yield "wrong file keeps the requested exclusions", p.input_value("#allocationRoads"), "closed"
    connect()
    yield from test("road joint")
    yield "restored road center", "120570141192" in p.inner_text("#impactDetail"), True
    yield "saved use of rerouted journeys", p.input_value("#allocationRoads"), "closed"
    p.click("#allocate")
    p.locator("#roomThreshold").wait_for()
    yield "recovery uses restored growth and reserve", [
        p.get_attribute("#roomThreshold", "data-pct"), "at 19% growth" in p.inner_text("#capacityResults"),
        "stays at 7" in p.inner_text("#roomThreshold"), p.is_visible("#savedStatus")], ["19", True, True, True]
    p.fill("#reserve", "0")
    yield "edited reserve clears result and saved link", [
        p.inner_text("#capacityResults"), p.is_visible("#savedStatus"), "view=" in p.url], ["", False, False]
    p.fill("#growth", "25")
    if p.locator("#options").is_hidden():
        p.click("#more")
    p.select_option("#priority", "total")
    yield "edits hide stale impact", p.is_visible("#impactResult"), False
    p.select_option("#scale", "TR")
    p.select_option("#state", "FL")
    p.select_option("#county", "12057")
    p.select_option("#local", "local")
    p.select_option("#entry", "no-service")
    p.fill("#budget", "25")
    p.click("#apply")
    p.locator('#app[data-run="2"][aria-busy=false]').wait_for()
    yield from test("road tracts")
    p.click("#impactRoom")
    yield "a binding total blocks finite room", "combined limit" in p.inner_text("#capacityResults"), True
    yield from test("road Ohio", "#impactOhio")
    yield from room("road Ohio")
    p.click("#impactNext")
    yield "page changed centers", "51–100" in p.inner_text("#impactRange"), True
    p.click("#impactPrev")
    for width in (1440, 1024, 688, 390, 320):
        p.set_viewport_size({"width": width, "height": 865})
        p.locator("#impactLedger details,#impactDetail details").evaluate_all(
            "rows=>rows.forEach(x=>x.open=true)")
        fits = p.evaluate("""()=>document.body.scrollWidth<=innerWidth&&[...document.querySelectorAll(
            "#impactPanel .impactTable,#impactPanel td,#impactPanel td a,#impactPanel td button"
            )].every(e=>!e.clientWidth||e.scrollWidth<=e.clientWidth+1)""")
        yield "road experiment and result tables at "+str(width), fits, True
    p.set_viewport_size({"width": 1340, "height": 1020})
    p.click("#stress")
    p.select_option("#trigger", "TMAX-3")
    n = int(p.get_attribute("#app", "data-run"))
    p.click("#apply")
    p.locator(f'#app[data-run="{n+1}"][aria-busy=false]').wait_for()
    yield from test("road cold")
    p.fill("#impactWays", "")
    yield "invalidated closed-road ledger", p.evaluate("()=>roadTest.report()===null"), True
    yield "invalidated capacity selector", p.is_visible("#allocationRoads"), False
    yield from test("road Carolinas", "#impactCarolinas")
    yield "cross-border center", "371190059261" in p.inner_text("#impactDetail"), True
    p.click("#impactRoom")
    p.locator("#roomThreshold").wait_for()
    yield "detours alone need no additional room", [
        p.get_attribute("#roomThreshold", "data-pct"), p.get_attribute("#capacityResults", "data-recovered")
    ], [str(cases["road Carolinas room"]["threshold"]["growth_pct"]), "0"]
    p.locator("#impactDetail button", has_text="Map selected alternative").click()
    p.locator('#streetLab[open][aria-busy=false]').wait_for()
    yield "replacement crosses the border", p.get_attribute("#streetOutcome", "data-sum"), "39420"
    p.click("#streetClose")
    if not p.locator("#impactDependencies").evaluate("e=>e.open"):
        p.click("#impactDependencies summary")
    yield from test("road Palmetto", "#dependency-homes tbody tr:first-child button")
    yield "road loss in addition to listing loss", [
        "7,069 lose coverage in all" in p.inner_text("#impactLabel"),
        "4,828 after adding road loss" in p.inner_text("#impactLabel"),
        "Neither loss alone" in p.inner_text("#impactDetail")], [True, True, True]
    yield from room("road Palmetto")
    for what, wrong in (("missing way", url.replace("10978146", "0")),
                        ("wrong road center", url.replace("120570141192", "999999999999")),
                        ("wrong version", url.replace("v%22%3A3", "v%22%3A2")),
                        ("excess growth", url.replace("growth%22%3A19", "growth%22%3A501")),
                        ("fractional reserve", url.replace("reserve%22%3A7", "reserve%22%3A0.1")),
                        ("unknown focus", url.replace("focus%22%3A%2212057", "focus%22%3A%2299999")),
                        ("road input type", url.replace("roads%22%3Atrue", "roads%22%3A1"))):
        if wrong == url:
            raise AssertionError("unchanged refusal input for "+what)
        p.goto("about:blank")
        p.goto(wrong)
        p.locator("#status.error").wait_for()
        yield "saved "+what+" refused", p.is_visible("#app"), False


def browser(folder, cases):
    from playwright.sync_api import sync_playwright
    scratch = Path(os.environ.get("BIG_SCRATCH", folder.parent)).resolve(strict=True)
    profile = scratch/("fdc-journeys-"+uuid.uuid4().hex)
    site.new_output(profile)
    errors, requests = [], []
    start = (folder/"index.html").as_uri()
    chapter = (folder/"journeys.html").as_uri()
    edition = cases["installed"]["journeys"]["edition"]
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                   viewport={"width": 1460, "height": 1180})
        try:
            p = ctx.pages[0]
            p.set_default_timeout(90000)
            p.on("pageerror", lambda e: errors.append(str(e)))
            p.on("request", lambda request: requests.append(request.url.split(":")[0]))
            p.goto(start)
            p.locator("#journeyOpen").wait_for()
            yield "edition tag", p.inner_text("#editionTag").endswith(edition), True
            live = folder == Path("/Volumes/USBNVME16TB/franken_deathcare/L-ODBL/CURRENT")
            yield "current marker", p.inner_text("#editionTag").startswith("CURRENT"), live
            yield "atlas guide visibility", p.is_visible("#fieldGuide"), live
            if live:
                yield "atlas guide link", p.get_attribute("#fieldGuide", "href"), "guide.html?edition="+edition
            yield "paired link", p.get_attribute("#journeyOpen", "href"), "journeys.html#edition="+edition
            p.click("#journeyOpen")
            p.locator('#app[data-run="1"][aria-busy=false]').wait_for()

            yield "journey marker", p.inner_text("#edition").endswith("CURRENT"), live
            yield "journey guide visibility", p.is_visible("#fieldGuide"), live
            if live:
                yield "journey guide link", p.get_attribute("#fieldGuide", "href"), (
                    "guide.html?edition="+edition+"#service-journeys")

            def run(target="#apply", choice=None):
                n = int(p.get_attribute("#app", "data-run"))
                if choice is not None:
                    p.select_option(target, choice)
                else:
                    p.click(target)
                p.locator(f'#app[data-run="{n+1}"][aria-busy=false]').wait_for()

            def find(code):
                p.fill("#code", code)
                p.press("#code", "Enter")

            def example(case):
                p.click("#sample")
                run("#exampleState", case)

            def width():
                return p.evaluate("()=>document.documentElement.scrollWidth<=innerWidth")

            def check(name, *, counties=False):
                reference = cases[name]
                yield name+" visible metrics", p.locator("#metrics .value").all_text_contents(), _values(reference)
                fields = [("geography", GEOGRAPHY), ("classes", CATEGORIES), ("disruption", LOSSES)]
                flat = [f"{reference[group][k]:,}" for group, keys in fields for k in keys]
                yield name+" complete partitions", p.locator("#breakdowns b").all_text_contents(), flat
                yield name+" resident scope", f"{reference['totals']['residents']:,} residents" in p.inner_text("#scope"), True
                for side in ("homes", "ends"):
                    ref = reference["inventory"][side]
                    actual = p.evaluate("k=>world[k].counts", side)
                    yield name+" "+side+" inventory", actual, {k: ref[k] for k in actual}
                if counties:
                    keys = ["residents", "centers", "covered", "exposed", "after", "rerouted", "lost"]
                    observed = p.evaluate("""keys=>Object.fromEntries(Array.from(world.stats.counties,
                        ([k,r])=>[k,keys.map(field=>r[field])]))""", keys)
                    expected = {k: [v["totals"][field] for field in keys] for k, v in reference["counties"].items()}
                    yield name+" all counties", site.digest(site.encoded(observed)), site.digest(site.encoded(expected))

            def paired(name):
                totals = cases[name]["totals"]
                yield name+" reference partition", p.locator("#pairTotals strong").all_text_contents(), [
                    f"{totals[k]:,}" for k in OUTCOMES]

            def annual(name):
                r = cases[name+" year"]
                values = p.evaluate("""()=>[season.lost,season.rerouted,season.joint,season.strict].map(v=>Array.from(v))""")
                days = [[d[k] for d in r["days"]] for k in ("lost", "rerouted", "joint_only", "lost_including_unknown")]
                yield name+" 4 series x 365 days", site.digest(site.encoded(values)), site.digest(site.encoded(days))
                yield name+" annual exposure", p.locator("#yearSummary strong").all_text_contents()[:3], [
                    f"{r['totals'][k]:,}" for k in ("ever_lost", "ever_including_unknown", "resident_days")]

            def wait_road(n):
                p.locator(f'#streetLab[open][data-run="{n}"][aria-busy=false]').wait_for()

            def road(name, n):
                r = cases[name]
                for phase in ("intact", "after"):
                    if phase == "after":
                        way = str(r["avoid"][0])
                        p.fill("#streetFilter", way)
                        p.locator("#streetWays button", has_text=way).first.click()
                        p.click("#streetFit")
                        p.locator(f'input[aria-label="Exclude way {way}"]').check()
                        wait_road(n)
                    current = r[phase]
                    for tag, k in (("sum", "total_m"), ("shared", "shared_um"), ("reverse", "opposite_direction_um")):
                        value = current[k]
                        yield name+" "+phase+" "+tag, p.get_attribute("#streetOutcome", "data-"+tag), (
                            "missing" if value is None else str(value))
                    yield name+" "+phase+" fits", p.get_attribute("#streetOutcome", "data-within"), str(current["within"]).lower()
                p.click("#streetReroute")
                options = r["alternatives"]["best_by_first"]
                p.locator(f'#streetChoices[data-count="{len(options)}"]').wait_for()
                actual = p.locator("#streetChoices tbody tr").evaluate_all("""rows=>rows.map(tr=>[
                    ...Array.from(tr.querySelectorAll("a"),a=>new URLSearchParams(a.hash.slice(1)).get("record")),
                    ...Array.from(tr.cells).slice(2).map(c=>Number(c.textContent.replaceAll(",","")))])""")
                expected = [[v[k] for k in ("home", "end", "first_m", "second_m", "total_m")] for v in options]
                yield name+" every first stop after road loss", actual, expected
                p.locator("#streetChoices button").first.click()
                p.locator("#streetLab[aria-busy=false]").wait_for()
                yield name+" alternative shown", p.input_value("#streetLayer"), "alternative"
                yield name+" new geometry", p.get_attribute("#streetOutcome", "data-sum"), str(options[0]["total_m"])

            def shared(name):
                for label, observed, expected in verify_counties(p, cases[name]):
                    yield name+" "+label, observed, expected

            def saved():
                p.click("#saveView")
                link = p.input_value("#savedUrl")
                expected = p.get_attribute("#savedOpen", "href")
                p.click("#savedClose")
                if expected != link or not link.startswith(chapter+"#edition="+edition+"&view="):
                    raise AssertionError("incorrect scenario link")
                return link

            def restore(link):
                p.goto(link, wait_until="commit")
                p.locator("#savedStatus:visible").wait_for()
                p.locator('#app[data-run="1"][aria-busy=false]').wait_for()

            def circles(name):
                result = cases[name]
                p.click("#radiusPanel>summary")
                p.locator("#radiusResults table").wait_for()
                p.locator('#app[aria-busy=false]').wait_for()
                cells = p.evaluate("""()=>Object.fromEntries(world.circles.counties)""")
                expected = {k: v["by_radius"] for k, v in result["counties"].items()}
                yield name+" every radius by residence", site.digest(site.encoded(cells)), site.digest(site.encoded(expected))
                yield name+" national or scoped losses", p.evaluate("world.circles.counts"), result["totals"]["by_radius"]
                yield name+" examples", p.evaluate("world.circles.examples.map(x=>x?.p[0]??null)"), [
                    v and v["code"] for v in result["additional_examples"]]

            yield from circles("circles")
            p.click("#radiusResults tbody tr:nth-child(3) td:nth-child(6) button")
            yield "local backups map layer", p.input_value("#measure"), "radiusExtra"
            yield "local backups map", p.inner_text("#mapKey strong"), "567,513 residents"
            p.select_option("#reachRadius", "5000")
            yield "wider outage", p.inner_text("#mapKey strong"), "9,194,274 residents"
            radius_link = saved()
            restore(radius_link)
            yield "restore local radius", p.input_value("#reachRadius"), "5000"
            yield "restore local exposure", p.inner_text("#mapKey strong"), "9,194,274 residents"
            p.click("#radiusPanel>summary")
            p.click("#radiusResults tbody tr:nth-child(3) td:last-child button")
            origin = cases["circles"]["origin"]
            yield "Colorado example", p.input_value("#code"), origin["code"]
            for k, proof in enumerate(origin["after"]["footprints"]):
                p.locator("#radiusProof .tabs button").nth(k).click()
                yield "failure threshold "+str(k), int(p.input_value("#trialMetres")), proof["radius_m"]
                yield "sweep from selected stop "+str(k), p.evaluate("""i=>{
                    const data=proof(focus,true), stop=i?L.ends[focus.after[2]]:L.homes[focus.after[0]];
                    const sample=circleRisk.profile(data,stop,world.r.total);
                    return world.circles.counts.map(x=>sample.remaining(x.radius_m));
                }""", k), proof["remaining"]
            p.locator("#radiusProof .tabs button").first.click()
            p.fill("#trialMetres", "-1")
            yield "negative radius refused", p.locator("#circleApply").is_disabled(), True
            p.click("#circleBefore")
            yield "one metre short", p.inner_text("#trialPairs"), "1 of 6 pairs remains at 249 m."
            run("#circleApply")
            yield from check("circle 249", counties=True)
            yield "last alternative", "1 pair remains" in p.inner_text("#interrupted"), True
            run("#hold")
            p.fill("#dropRadius", "250")
            run()
            yield from check("circle 250", counties=True)
            yield "selected center failed", "0 pairs remain" in p.inner_text("#interrupted"), True
            yield "two listings within circle", p.locator('#tripList [data-causes="circle"]').count(), 2
            yield "paired one metre change", p.evaluate("world.paired.reference_only"), 110986
            yield "prior radius unchanged", p.evaluate("comparison.reference().radius_m"), 249
            circle_link = saved()
            restore(circle_link)
            yield "saved circular reference", p.evaluate("comparison.reference().radius_m"), 249
            yield "saved circular current", p.input_value("#dropRadius"), "250"
            yield from check("circle 250")
            run("#circleChip")
            yield "independent circle reset", p.input_value("#dropAt"), ""
            run("#reset")
            find("120210104241")
            p.click("#radiusProof summary")
            yield "coincident threshold", p.input_value("#trialMetres"), "0"
            run("#circleApply")
            yield from check("circle zero")
            run("#tripList .stop:first-child > button")
            yield "two causes once", p.locator('#tripList [data-causes="manual circle"]').count(), 1
            yield "manual overlap", p.evaluate("[world.homes.counts.overlap,world.homes.counts.removed]"), [1, 2]
            run("#manual button:not(#circleChip)")
            run("#circleClear")
            p.click("#tripList .stop:first-child button.link")
            yield "select anchor from stop", p.input_value("#dropAt"), cases["circle zero"]["circle"]["id"]
            p.fill("#dropAt", "not-a-record")
            yield "unknown anchor refused", p.evaluate("document.querySelector('#dropAt').checkValidity()"), False
            p.click("#circleClear")
            run("#reset")

            yield from shared("counties")
            p.click("#countyPanel>summary")
            yield "county indicators", p.locator("#countyFigures strong").all_text_contents(), [
                "136,922,037", "92,864,272", "31,289,642", "4,661,699"]
            p.click("#countyFigures button:nth-child(2)")
            yield "county exposure on map", p.input_value("#measure"), "ctyAdditional"
            yield "county population on map", p.inner_text("#mapKey strong"), "92,864,272 residents"
            p.select_option("#countyOrder", "outside")
            first = p.locator("#countyRanking tbody tr").first
            yield "largest spillover", first.locator("td").all_text_contents()[:2], ["Harris County, TX", "1,727,939"]
            p.fill("#countySearch", "00000")
            yield "clear previous geography", p.locator("#countyImpact table").count(), 0
            p.fill("#countySearch", "42003")
            yield "joint service losses", "306,349" in p.inner_text("#countyImpact"), True
            p.locator("#countyImpact tbody button").first.click()
            yield "county origin witness", p.input_value("#code"), "420034090013"
            p.click("#countyStory button")
            run("#countyImpact button.primary")
            yield from check("loss 42003", counties=True)
            yield "county loss active", p.input_value("#drop"), "42003"
            yield "all 33 pairs broken", "1 loses only the first stop, 5 only the second, and 27 both" in p.inner_text("#interrupted"), True
            p.click("#countyPanel>summary")
            yield "additional loss keeps current county", p.locator("#countyImpact button.primary").count(), 0
            run("#reset")
            p.click("#more")
            p.select_option("#state", "TX")
            p.select_option("#scale", "TR")
            p.select_option("#priority", "total")
            p.select_option("#entry", "no-service")
            p.select_option("#end", "cemetery")
            p.fill("#budget", "20")
            run()
            yield from shared("counties budget")
            yield from circles("circles budget")
            run("#reset")

            yield from check("base", counties=True)
            yield "default measured example", p.input_value("#code"), "120570140071"
            yield "measured shapes", "Measured roads" in p.inner_text("#story"), True
            yield "case menu size", p.locator("#exampleState option").count(), 53
            p.locator("#whichTrip button", has_text="Shortest total").click()
            yield "shorter measured trip", p.locator("#story strong").inner_text(), "14.34 mi total"
            p.locator("#whichTrip button", has_text="Nearest first").click()
            p.click("#streetOpen")
            p.locator("#streetFile").set_input_files(folder/"index.json")
            p.locator("#streetNote", has_text="Unable to verify").wait_for()
            yield "mixed road inputs fail closed", p.locator("#streetResult").is_visible(), False
            p.locator("#streetFile").set_input_files(folder/"roads.fdc")
            wait_road(1)
            yield from road("detour", 2)
            p.click("#streetUndo")
            wait_road(3)
            yield "cleared closure hides previous results", p.locator("#streetAlternatives").is_visible(), False
            yield from road("both ways", 4)
            p.click("#streetClose")
            p.click("#rankTabs button[value=ends]")
            star = cases["base"]["ends"]["critical"][0]
            p.fill("#filter", star["id"])
            yield "sole endpoint", p.locator("#ranks tbody td").nth(2).inner_text(), f"{star['sole']:,}"
            run("#ranks tbody tr:first-child button")
            yield from check("single")
            yield "lost map", p.input_value("#measure"), "lost"
            run("#recover")
            p.click("#rankTabs button[value=counties]")
            p.fill("#filter", "39165")
            run("#ranks tbody tr:first-child button")
            yield "rank drill down", p.input_value("#county"), "39165"
            yield "center markers", p.evaluate("()=>dots.length"), cases["base"]["counties"]["39165"]["totals"]["centers"]
            run("#up")
            yield "widen to state", p.input_value("#state"), "OH"
            example("oh")
            yield "six first stops", p.locator("#centerDetail dd").all_text_contents(), ["6", "6", "1"]
            yield "examples close", p.get_attribute("#sample", "aria-expanded"), "false"
            p.click("#streetOpen")
            wait_road(5)
            yield from road("one end", 6)
            p.click("#streetClose")
            p.locator("#centerDetail summary", has_text="One minimum removal set").click()
            run('#centerDetail button:text-is("Test just this set")')
            yield "actual cut removes all options", "0 pairs remain" in p.inner_text("#interrupted"), True
            yield "one suspension", p.locator("#manual button").count(), 1
            run("#manual button")
            yield "restore recomputes", p.locator("#interrupted").count(), 0
            example("pa")
            yield from check("joint", counties=True)
            yield "PA full choice set", p.locator("#centerDetail dd").all_text_contents(), ["84", "16", "7"]
            yield "disjoint choices", "7 journeys can coexist" in p.inner_text("#centerDetail"), True
            yield "compound losses", "36 lose only the first stop, 6 only the second, and 42 both" in p.inner_text("#interrupted"), True
            p.click("#browsePairs summary")
            count = 0
            for value in p.locator("#browsePairs option").evaluate_all("items=>items.map(r=>r.value)"):
                p.select_option("#browsePairs select", value)
                count += p.locator("#browsePairs tbody tr").count()
            yield "all pairs can be inspected", count, 84
            p.locator("#browsePairs button").first.click()
            yield "observed temperature", "°C" in p.inner_text("#tripList"), True
            for stage in ("homes", "ends"):
                p.select_option("#stages", stage)
                run()
                yield from check("keep "+("ends" if stage == "homes" else "homes"))
            example("ct")
            yield "CT tract", p.input_value("#code"), "09001035400"
            yield "CT planning region", p.input_value("#county"), "09190"
            yield "CT search", p.locator("#centerDetail dd").all_text_contents(), ["20", "10", "2"]
            run("#reset")
            find("000000000000")
            yield "missing center", "absent" in p.inner_text("#findNote"), True
            for role in ("crematorium", "cemetery", "usgs_cemetery", "ov_cemetery", "ov_cremation"):
                p.select_option("#end", role)
                run()
                yield from check(role)
            p.select_option("#end", "ov_explicit")
            p.select_option("#start", "ov_extended")
            run()
            yield from check("wide")
            run("#reset")
            p.fill("#first", "15")
            p.fill("#second", "30")
            run()
            yield from check("full")
            run("#reset")
            run("#hold")
            p.click("#more")
            p.select_option("#priority", "total")
            run()
            yield from paired("vs total")
            p.select_option("#priority", "nearest")
            p.select_option("#entry", "no-service")
            run()
            yield from check("entry", counties=True)
            yield from paired("vs entry")
            p.select_option("#measure", "disjoint")
            yield "map changes", "5,309 residents" in p.inner_text("#mapKey"), True
            find("480291619021")
            yield "entry witness", "Both covered, no common pair" in p.inner_text("#pairStory"), True
            run("#unhold")
            yield "no stale comparison", p.locator("#comparison").is_visible(), False
            p.select_option("#entry", "nearest")
            p.select_option("#local", "local")
            run()
            yield from check("local")
            yield from shared("counties local")
            run("#hold")
            p.select_option("#cap", "250")
            p.select_option("#entry", "no-service")
            p.select_option("#local", "any")
            run()
            yield from paired("vs states")
            run("#unhold")
            p.select_option("#scale", "TR")
            run()
            yield from check("tract")
            run("#reset")
            p.click("#more")
            p.fill("#budget", "20")
            run()
            yield from check("budget")
            p.click("#capacity>summary")
            p.click("#allocate")
            yield "binding total refuses network flow", "combined limit" in p.inner_text("#capacityResults"), True
            run("#reset")
            run("#season")
            yield from check("cold", counties=True)
            yield from shared("counties cold")
            yield from circles("circles cold")
            p.click("#radiusPanel>summary")
            yield from annual("cold")
            p.click("#capacity>summary")
            p.select_option("#allocationRegion", "PA")
            p.click("#allocate")
            p.locator('#capacityResults[data-recovered="1691399"]').wait_for()
            rows = [[f"{s['growth_pct']}%", f"{s['recovered_if_only_homes_capped']:,}",
                     f"{s['recovered_if_only_ends_capped']:,}", f"{s['recovered']:,}",
                     f"{s['focus_recovered']['lower']:,}–{s['focus_recovered']['upper']:,}"]
                    for s in cases["allocation"]["scenarios"]]
            yield "two-stage flow and focus bounds", p.locator("#capacityResults tr").evaluate_all(
                "items=>items.slice(1).map(r=>Array.from(r.cells,c=>c.textContent))"), rows
            p.click("#capacityResults summary")
            yield "cut equal to allocation", "1,691,399 in total" in p.inner_text("#capacityResults"), True
            p.click("#compound")
            yield "joint peak day", p.input_value("#dayRange"), "24"
            run("#useDay")
            yield "mapped joint peak", p.input_value("#day"), "2025-01-25"
            yield "clear stale flow", p.inner_text("#capacityResults"), ""
            p.click("#peak")
            run("#useDay")
            p.select_option("#unknown", "drop")
            yield "invalidate stale year", p.locator("#yearPanel").is_visible(), False
            run()
            yield from check("strict")
            p.select_option("#unknown", "keep")
            p.select_option("#trigger", "SNWD-150")
            run("#season")
            yield from annual("snow")
            p.click("#peak")
            run("#useDay")
            yield from check("snow")
            yield "desktop fits", width(), True
            p.set_viewport_size({"width": 390, "height": 844})
            yield "mobile fits", width(), True
            for px in (390, 320):
                p.set_viewport_size({"width": px, "height": 844})
                p.click("#radiusPanel>summary")
                p.locator("#radiusResults table").wait_for()
                yield f"radius cells fit {px} px", p.evaluate("""()=>[...document.querySelectorAll(
                    '#radiusResults td,#radiusResults .table')].every(c=>c.scrollWidth<=c.clientWidth)"""), True
                p.click("#radiusPanel>summary")
            p.set_viewport_size({"width": 390, "height": 844})
            example("oh")
            p.click("#streetOpen")
            wait_road(7)
            yield "mobile street view", p.evaluate("()=>{const e=$('streetLab');return e.scrollWidth<=e.clientWidth}"), True
            p.click("#streetClose")
            expected = cases["base"]["origin"]["intact"]["selected"]["end"]
            p.locator("#tripList a").last.click()
            p.locator("#record h2").first.wait_for()
            yield "return to evidence", p.evaluate("()=>catalog[focus][0]"), expected
            p.goto(chapter)
            p.locator('#app[data-run="1"][aria-busy=false]').wait_for()
            example("pa")
            run("#hold")
            p.select_option("#stages", "ends")
            run()
            p.select_option("#measure", "gained")
            link = saved()
            original = [p.inner_text(k) for k in ("#metrics", "#pairTotals", "#centerDetail", "#scope")]
            restore(link)
            yield "restore reference and current settings", [p.inner_text(k) for k in (
                "#metrics", "#pairTotals", "#centerDetail", "#scope")], original
            yield "restore selected center", p.input_value("#code"), "420912010042"
            yield "restore map layer", p.input_value("#measure"), "gained"
            run("#reset")
            yield "edited view clears old fragment", "view=" in p.url, False
            p.click("#rankTabs button[value=ends]")
            p.fill("#filter", star["id"])
            run("#ranks tbody tr:first-child button")
            single_url = saved()
            restore(single_url)
            yield from check("single")
            yield "restored listing suspension", p.locator("#manual button").count(), 1
            p.set_viewport_size({"width": 390, "height": 844})
            p.click("#countyPanel>summary")
            yield "county view fits phone", width(), True
            p.click("#saveView")
            yield "save link fits phone", p.evaluate("()=>{const e=$('savePanel');return e.scrollWidth<=e.clientWidth}"), True
            p.click("#savedClose")
            yield from impact_checks(p, folder, chapter, cases)
            for label, bad in (("obsolete scenario", link.replace(edition, "obsolete", 1)),
                               ("no edition", link.replace("edition="+edition+"&", "", 1)),
                               ("removed record", single_url.replace(star["id"].split(":")[-1], "absent")),
                               ("wrong chapter", chapter+"#edition="+edition+"&record=missing"),
                               ("wrong radius", radius_link.replace("5000", "5001")),
                               ("unknown anchor", circle_link.replace("77ba4dfd", "missing")),
                               ("duplicate view", link+"&view=empty")):
                p.goto("about:blank")
                p.goto(bad)
                p.locator("#status.error").wait_for()
                yield label+" hidden", p.locator("#app").is_visible(), False
            p.goto("about:blank")
            p.goto(chapter+"#edition=obsolete")
            p.locator("#status", has_text="different editions").wait_for()
            yield "stale chapter blocked", p.locator("#app").is_visible(), False
            p.goto(start+"#edition=obsolete")
            p.locator("#loading", has_text="different editions").wait_for()
            yield "stale evidence blocked", p.locator("main").is_visible(), False
            for label, suffix in (("duplicate editions", "&edition=obsolete"),
                                  ("duplicate records", "&record=a&record=b"), ("scenario in source", "&view=empty")):
                p.goto("about:blank")
                p.goto(start+"#edition="+edition+suffix)
                p.locator("#loading", has_text="different editions").wait_for()
                yield label+" blocked", p.locator("main").is_visible(), False
            yield "only local files", sorted(set(requests)), ["file"]
            yield "no browser error", errors, []
        finally:
            ctx.close()
