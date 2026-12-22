"""Capture the ten owner-local previews through the verified reader, with networking off."""
import os
from pathlib import Path
from struct import unpack
import uuid

from us_sites import checked, new_output, write_new

NAMES = ("preview", "trip", "loss", "journey", "closure", "radius", "impact", "calendar", "slots", "mix")


class PreviewError(ValueError):
    """A controlled diagnostic that never includes a browser dump or a local URL."""


def _check(condition, message):
    if not condition:
        raise PreviewError(message)


def inputs(folder):
    """Check the same five regular files before verification, before capture and before writing."""
    _check(folder.parent.name == "L-ODBL" and folder.resolve(strict=True) == folder.absolute(),
           "use the original L-ODBL directory")
    dev = folder.stat().st_dev
    for root in (Path("/"), Path.home(), Path(__file__), Path("/System/Volumes/Data")):
        _check(not root.exists() or dev != root.stat().st_dev, "external disk required")
    result = []
    for name in ("index.json", "index.html", "journeys.html", "guide.html", "roads.fdc"):
        path = folder/name
        _check(not path.is_symlink() and path.is_file(), f"missing or invalid {name}")
        s = path.stat()
        _check(s.st_dev == dev, f"unexpected device for {name}")
        result.append((s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns))
    return tuple(result)


def destinations(folder):
    """Never replace an earlier image, including a dangling symbolic link."""
    paths = {name: folder/(name+".png") for name in NAMES}
    for name, path in paths.items():
        _check(not os.path.lexists(path), f"{name}.png already exists")
    return paths


def dimensions(data):
    _check(data[:16] == b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" and data[-8:] == b"IEND\xaeB\x60\x82"
           and len(data) > 24, "incomplete preview")
    return unpack(">II", data[16:24])


def _capture(page, folder, edition, studies, images):
    """Open each view through its usual controls, with no saved browser state."""

    def settle():
        page.mouse.move(1, 1)
        page.evaluate("() => new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)))")

    def capture(name, selector=None, *, dialog=False):
        box = page.locator(selector) if selector else None
        if dialog:
            box.evaluate("el=>el.scrollTo({top:0,behavior:'instant'})")
            height = box.evaluate("el=>el.scrollHeight")
            if box.evaluate("el=>el.clientHeight < el.scrollHeight"):
                page.set_viewport_size(dict(width=1540, height=int(1.1*height)+300))
        if not box:
            page.evaluate("window.scrollTo(0,0)")
        settle()
        _check(page.evaluate("document.documentElement.scrollWidth <= innerWidth"), f"{name}.png reader too wide")
        if box:
            _check(box.evaluate("el=>el.clientWidth>=el.scrollWidth"), f"{name}.png width clipped")
            if dialog:
                _check(box.evaluate("el=>el.clientHeight>=el.scrollHeight"), f"{name}.png dialog clipped")
        data = box.screenshot() if box else page.screenshot()
        w, h = dimensions(data)
        _check(name in NAMES and name not in images and name == NAMES[len(images)], "unexpected preview order")
        _check(w >= 1000 and h >= 640, f"{name}.png unexpectedly small")
        images[name] = data

    def look(code):
        page.fill("#roadCode", code)
        page.press("#roadCode", "Enter")
        page.locator("#roadCode").blur()

    def open_journey(link):
        page.goto("about:blank")
        page.goto(folder.as_uri()+"/"+link)
        page.locator('#app[data-run="1"][aria-busy=false]').wait_for()
        _check(edition in page.inner_text("#edition"), "journey edition differs")

    page.goto((folder/"index.html").as_uri())
    page.locator("#coverage:enabled").wait_for()
    _check(edition in page.inner_text("#editionTag"), "map edition differs")
    page.click("#roads")
    page.locator("#roadBody").wait_for()
    look("350539781001")
    capture("preview", "#roadLab", dialog=True)
    page.locator("#roadDetail button", has_text="Inspect shape").click()
    capture("trip", "#roadLab", dialog=True)
    page.click("#roadCenters")
    page.select_option("#roadRole", "cemetery")
    page.select_option("#roadMiles", "1")
    page.locator("#roadBody").wait_for()
    look("481130136302")
    page.locator("#roadDetail button", has_text="Remove nearest by road").click()
    page.click("#roadLossMap")
    capture("loss", "#roadLab", dialog=True)

    page.set_viewport_size(dict(width=1500, height=1550))
    open_journey("journeys.html#edition="+edition)
    _check(page.input_value("#code") == "120570140071", "unexpected initial center")
    page.set_viewport_size(dict(width=1500, height=page.evaluate("document.documentElement.scrollHeight")))
    capture("journey")
    page.click("#streetOpen")
    page.locator("#streetFile").set_input_files(folder/"roads.fdc")
    page.locator('#streetLab[data-run="1"][aria-busy=false]').wait_for()
    page.fill("#streetFilter", "10978146")
    page.locator("#streetWays input").first.check()
    page.locator('#streetLab[data-run="2"][aria-busy=false]').wait_for()
    page.click("#streetReroute")
    page.locator("#streetChoices button").first.wait_for()
    page.locator("#streetChoices button").last.click()
    page.locator('#streetLayer option[value="alternative"]').wait_for(state="attached")
    page.locator('#streetOutcome[data-sum="23074"]').wait_for()
    page.locator("#streetFilter").blur()
    capture("closure", "#streetLab", dialog=True)
    page.click("#streetClose")

    page.set_viewport_size(dict(width=1500, height=1900))
    page.click("#radiusPanel>summary")
    page.locator("#radiusResults table").wait_for()
    page.click("#radiusResults tbody tr:nth-child(3) td:nth-child(6) button")
    _check(page.inner_text("#mapKey strong") == "567,513 residents", "changed radius comparison")
    page.click("#radiusResults tbody tr:nth-child(3) td:last-child button")
    _check(page.input_value("#code") == "081230021051" and page.input_value("#trialMetres") == "250",
            "unexpected radius example")
    height = page.locator("#radiusProof").evaluate("el=>Math.ceil(el.getBoundingClientRect().bottom+scrollY)+40")
    page.set_viewport_size(dict(width=1500, height=height))
    capture("radius")

    page.set_viewport_size(dict(width=1460, height=1600))
    open_journey(studies["four-comparisons-for-one-closure"])
    page.locator("#impactFile").set_input_files(folder/"roads.fdc")
    page.locator("#impactStatus", has_text="Graph connected").wait_for()
    page.click("#impactRun")
    page.locator('#impactPanel[data-run="1"][aria-busy=false]').wait_for()
    _check("75,143 lose coverage" in page.inner_text("#impactLabel"), "unexpected Florida loss")
    capture("impact", "#impactPanel")

    open_journey(studies["how-do-the-service-dates-change-access"])
    page.click("#timeRun")
    page.locator('#calendarResult[data-run="1"]').wait_for()
    _check("44,592,122" in page.inner_text("#timeCards") and "Jan 27" in page.inner_text("#timeCenter"),
            "unexpected January calendar")
    page.click("#timeCenter details>summary")
    # Include the input controls and the gutter around the date slider. A
    # crop at the results alone would lose both context and part of the rail.
    capture("calendar", "#timingPanel")
    open_journey(studies["who-can-fit-into-the-same-dates"])
    page.click("#slotRun")
    page.locator('#slotResult[data-run="1"]').wait_for()
    _check("2,663" in page.inner_text("#slotCards") and page.locator("#slotMatrix tbody tr").count() == 8
            and page.locator("#slotSeeds tbody tr").count() == 3, "unexpected dated allocation")
    capture("slots", "#timingPanel")

    open_journey(studies["how-many-appointments-can-both-services-share"])
    page.click("#mixRun")
    page.locator('#mixResult[data-run="1"]').wait_for()
    _check("2,794" in page.inner_text("#mixCards") and "694" in page.inner_text("#mixCards")
           and page.locator("#mixShared tbody tr").count() == 12
           and page.evaluate("timingView.trial().verification") == "winter", "unexpected shared appointments")
    capture("mix", "#mixStudy")


def create(folder, edition, studies, before):
    """Capture in memory first. Fail closed if a source changes or an output exists."""
    _check(inputs(folder) == before, "preview inputs changed during verification")
    destinations(folder)
    from playwright.sync_api import Error, sync_playwright
    profile = Path(os.environ["BIG_SCRATCH"]).resolve(strict=True)/("fdc-previews-"+uuid.uuid4().hex)
    new_output(profile)
    errors, requests, images = [], set(), {}
    try:
        with sync_playwright() as pw:
            ctx = pw.chromium.launch_persistent_context(profile, channel="chrome", offline=True, headless=True,
                                                       viewport=dict(width=1540, height=2040))
            try:
                ctx.set_default_timeout(180000)
                ctx.on("weberror", lambda exc: errors.append(str(exc.error)))
                ctx.on("request", lambda req: requests.add(req.url.split(":")[0]))
                _capture(ctx.pages[0], folder, edition, studies, images)
                _check(not errors and requests == {"file"} and set(images) == set(NAMES), "preview replay failed")
            finally:
                ctx.close()
    except Error as exc:
        stage = NAMES[len(images)]+".png" if len(images) < len(NAMES) else "browser shutdown"
        raise PreviewError(f"{stage} failed in offline Chrome ({type(exc).__name__})") from exc
    _check(inputs(folder) == before, "preview inputs changed during capture")
    output = {}
    for name, path in destinations(folder).items():
        data = images[name]
        sha = write_new(path, data)
        _check(checked(path, sha) == data, "invalid preview write")
        w, h = dimensions(data)
        output[path.name] = dict(sha256=sha, bytes=len(data), width=w, height=h)
    _check(inputs(folder) == before, "preview inputs changed during write")
    return output
