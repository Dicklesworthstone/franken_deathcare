"""Render the US atlas field guide with offline links tied to the verified journey edition."""
import argparse
from html import escape, unescape
import json
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import urlencode

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_atlas_previews as previews
import us_journeys as journeys
from us_journey_mix import Mix
from us_journey_slots import Intake
from us_journey_timing import Schedule
from us_sites import STATES, checked, decode, digest, encoded, require, write_new

FILE = "guide.html"
SOURCE = HERE / "US_ATLAS.md"
TEMPLATE = HERE / "us_atlas_guide.html"
CIRCLE = "ov:77ba4dfd-5c48-40df-ab55-3b31221bd067"
LEWERS = "ov:8d48a802-d74a-4c2e-a385-9c8ad40c93a2"
CHAPTER = re.compile(r'<section id="([^"]+)" class="level([1-4])">\s*<h\2>(.*?)</h\2>', re.S)


def _rule(*, entry="nearest", cap=1000, county=None, radius=None, day=None, removed=None):
    # Preserve the key order of comparison.capture. The browser requires a canonical bookmark.
    recipe = dict(start="ov_funeral", end="ov_explicit", first=10, second=25, budget=45,
                  priority="nearest", cap=cap, entry=entry, local=False)
    if county:
        recipe.update(drop_county=county)
    if radius is not None:
        recipe.update(drop_at=CIRCLE, radius_m=radius)
    if day:
        recipe.update(day=day, element="TMAX", threshold=3, withhold_unknown=False)
    if county or radius is not None or day:
        recipe.update(stages="both")
    if removed:
        recipe.update(remove=[removed])
    return recipe


def _view(code, measure, *, rule=None, reference=None, reach=None, ways=(), room=None,
          area="US", schedule=None, intake=None, replays=1, mix=None):
    level = "TR" if len(code) == 11 else "BG"
    require(len(code) in (11, 12) and code.isascii() and code.isdigit()
            and (measure == "radiusExtra") == (reach is not None), "invalid example center or radius")
    require(list(ways) == sorted(set(ways)) and all(type(i) is int and 0 < i < 2**32 for i in ways),
            "invalid example way IDs")
    roads = dict(ids=list(ways), code=code) if ways else None
    if room is not None:
        require(isinstance(room, dict) and list(room) == ["growth", "reserve", "focus", "roads"]
                and type(room["growth"]) is int and 0 <= room["growth"] <= 500
                and type(room["reserve"]) is int and 0 <= room["reserve"] <= 331449281
                and type(room["roads"]) is bool and (not room["roads"] or ways)
                and isinstance(room["focus"], str) and re.fullmatch(r"(?:[A-Z]{2}|[0-9]{5})?", room["focus"]),
                "invalid example recovery inputs")
    require(area == "US" or area == STATES.get(code[:2]), "center outside study state")
    view = dict(v=3, roads=roads, room=room, area=area, level=level, year=2025, origin=code, measure=measure,
                reach=reach, rule=_rule() if rule is None else rule, reference=reference)
    if schedule is None:
        require(intake is None and replays == 1 and mix is None, "dated trial needs a schedule")
        return view
    settings = dict(view["rule"])
    settings["remove"] = tuple(settings.get("remove", ()))
    applied = journeys.model.Rule(area=area, level=level, **settings)
    schedule.validate(applied, bool(roads))
    trial = intake if intake is not None else Intake()
    trial.validate(schedule, applied, replays)
    view["timing"] = dict(arrival=schedule.arrival, lag=schedule.lag, first_wait=schedule.first_wait,
                          second_wait=schedule.second_wait, weekdays_only=schedule.weekdays_only,
                          site_window=list(schedule.site_window) if schedule.site_window else None,
                          road_window=list(schedule.road_window) if schedule.road_window else None,
                          roads=bool(roads), intake=dict(**vars(trial), replays=replays))
    if mix is not None:
        require(isinstance(mix, Mix) and applied.end in (mix.cremation, mix.cemetery),
                "mixed study needs both compatible inventories")
        view["timing"]["mix"] = vars(mix).copy()
    return view


def _cases():
    # Each card lives with its derivation in the guide. No road result or permission is serialized.
    return [
        ("try-four-cases", "Hillsborough County, Florida", "8 qualifying pairs",
         "Compare the nearest first listing with the shortest complete trip.",
         _view("120570140071", "saved")),
        ("what-qualifies", "Connecticut tracts", "20 pairs at one tract",
         "Inspect a tract with the 250 m approach limit and the alternate road entry.",
         _view("09001035400", "covered", rule=_rule(entry="no-service", cap=250))),
        ("follow-the-same-residents-across-scenarios", "Bexar County, Texas", "No pair in common",
         "Compare the two center entry rules at the very same block group.",
         _view("480291619021", "disjoint", rule=_rule(entry="no-service"), reference=_rule())),
        ("how-many-alternatives-are-independent", "Warren County, Ohio", "6 first stops, 1 end",
         "Find the single listing needed by all six alternatives.",
         _view("391650319073", "shared")),
        ("how-close-are-the-backups", "Local losses across the US", "5 km around either stop",
         "Map residents whose separate listings could still be lost together.",
         _view("081230021051", "radiusExtra", reach=5000)),
        ("try-a-single-fixed-circle", "Weld County, Colorado", "249 m versus 250 m",
         "Compare one fixed circle with a circle one metre wider.",
         _view("081230021051", "forgone", rule=_rule(radius=250), reference=_rule(radius=249))),
        ("what-if-a-county-loses-all-its-listings", "Allegheny County, Pennsylvania", "33 initial pairs",
         "Suspend the county’s listings at both stages and inspect which pairs break.",
         _view("420034090013", "compound", rule=_rule(county="42003"))),
        ("who-depends-on-the-same-roads", "Florida road loss", "70,228 lose a backup",
         "Check dependence on a single listing. Test recovery at 25% with Hillsborough County in focus.",
         _view("120570140071", "covered", ways=(10978146,),
               room=dict(growth=25, reserve=0, focus="12057", roads=True))),
        ("four-comparisons-for-one-closure", "Florida road and listing loss", "6 pairs fall to zero",
         "Compare both losses with each one alone at a center with 5,766 residents.",
         _view("120570141192", "rerouted", rule=_rule(removed=LEWERS), ways=(10978146,))),
        ("what-changes-the-estimate", "Ohio detours", "2 mapped ways",
         "Measure how travel can increase even when every covered center keeps a pair.",
         _view("391650319073", "shared", ways=(542874375, 702324593))),
        ("two-independent-pairs-share-a-road", "The Carolina border", "4 pairs fall to 2",
         "See why the alternate listing still relies on the same road.",
         _view("371190059261", "interstate", ways=(16676785,))),
        ("when-two-stages-fail-together", "Montgomery County, Pennsylvania", "January 25, 2025",
         "Test when suspensions at both stages matter during a cold spell.",
         _view("420912010042", "compound", rule=_rule(day="2025-01-25"))),
        ("how-much-can-both-stops-absorb", "Limited room in a cold spell", "January 23, 2025",
         "Run Test recovery with 25% growth and Pennsylvania in focus.",
         _view("420912010042", "lost", rule=_rule(day="2025-01-23"),
               room=dict(growth=25, reserve=0, focus="PA", roads=False))),
        ("how-do-the-service-dates-change-access", "Pierce County, Wisconsin", "Both waits required",
         "Replay the calendar for January 23. Inspect the January 24 and 27 readings, then withhold unknowns.",
         _view("550939603003", "lost", rule=_rule(day="2025-01-23"), schedule=Schedule("2025-01-23"))),
        ("when-outages-fall-on-different-days", "Hillsborough County, Florida", "Two separate one-day losses",
         "Compare a January 23 listing loss with a January 25 road loss. Replay the calendar after testing the road.",
         _view("120570141192", "rerouted", area="FL", rule=_rule(removed=LEWERS), ways=(10978146,),
               schedule=Schedule("2025-01-23", site_window=("2025-01-23", "2025-01-23"),
                                 road_window=("2025-01-25", "2025-01-25")))),
        ("who-can-fit-into-the-same-dates", "Seven US arrival cohorts", "Three seed replays",
         "Select Test daily slots. Compare fixed dates with both waits, then inspect the timetable.",
         _view("420912010042", "lost", rule=_rule(day="2025-01-21"), schedule=Schedule("2025-01-21"), replays=3)),
        ("who-gets-the-available-room", "Pennsylvania in the national pool", "394 to 410 recover",
         "Test daily slots with the entire US competing. Switch to the selected area and run the trial again.",
         _view("420912010042", "covered", area="PA", rule=_rule(day="2025-01-21"),
               schedule=Schedule("2025-01-21"), intake=Intake(national=True))),
        ("how-many-appointments-can-both-services-share", "Two services in the January cold spell",
         "694 fewer recover together",
         "Select Test both services. Inspect a shared funeral date, then vary the share assigned to cemeteries.",
         _view("420912010042", "lost", rule=_rule(day="2025-01-21"), schedule=Schedule("2025-01-21"), mix=Mix())),
    ]


def _case_link(view, edition):
    data = json.dumps(view, ensure_ascii=False, separators=(",", ":"))
    return "journeys.html#"+urlencode(dict(edition=edition, view=data))


def _source_link(m):
    href, label = unescape(m[1]), m[2]
    if href.startswith("#"):
        return m[0]
    if href.startswith(("http://", "https://")):
        return f'<a class="web" target="_blank" rel="noopener noreferrer" href="{escape(href)}">{label}</a>'
    require(re.fullmatch(r"[a-z0-9_]+\.(py|js|html)", href) and (HERE/href).is_file(), "unknown source reference")
    # These are source references, including HTML templates which cannot run on their own.
    name = f"<code>scripts/{href}</code>"
    return name if label == href else f'{label} <span class="source">({name})</span>'


def _body(markdown):
    cmd = ["pandoc", "--sandbox", "--from=gfm-raw_html", "--to=html5", "--section-divs",
           "--wrap=none", "--syntax-highlighting=none", "--fail-if-warnings"]
    result = subprocess.run(cmd, input=markdown, capture_output=True, check=True, timeout=60)
    body = result.stdout.decode("utf-8")
    require(not re.search(r"<(?:img|script|iframe|object|embed|link|style)\b", body, re.I),
            "guide requires an external resource")
    body = re.sub(r'<a href="([^"]+)">(.*?)</a>', _source_link, body, flags=re.S)
    body = body.replace("<table>", '<div class="wide" tabindex="0"><table>').replace("</table>", "</table></div>")
    return body


def _render(markdown, edition, pin):
    require(re.fullmatch("[0-9a-f]{20}", edition) and re.fullmatch("[0-9a-f]{64}", pin),
            "missing edition or index pin")
    body = _body(markdown)
    anchors = [m[1] for m in CHAPTER.finditer(body)]
    refs = set(re.findall(r'href="#([^"]+)"', body))
    require(len(anchors) == len(set(anchors)) and refs <= set(anchors), "duplicate or broken guide anchor")
    cases = _cases()
    cards, menu = {}, []
    for key, title, number, advice, view in cases:
        require(key in anchors and key not in cards, "missing or duplicate example chapter")
        url = escape(_case_link(view, edition))
        caption = " Choose roads.fdc and select Test roads." if view["roads"] else ""
        cards[key] = (
            f'<aside class="study"><div><span class="eyebrow">{escape(title)}</span>'
            f'<strong>{escape(number)}</strong><p>{escape(advice+caption)}</p></div>'
            f'<a class="action" data-case="{key}" href="{url}" target="_blank" rel="noopener">'
            f'Open study <span aria-hidden="true">↗</span></a></aside>')
        menu.append(f'<option value="{key}">{escape(title)}</option>')

    nav = []

    def insert(m):
        key, depth, title = m.groups()
        if depth == "2":
            nav.append(f'<a href="#{key}">{title}</a>')
        return m[0]+cards.get(key, "")

    body = CHAPTER.sub(insert, body)
    template = TEMPLATE.read_text(encoding="utf-8")
    parts = dict(EDITION=edition, INDEX=pin, SOURCE=digest(markdown), MENU="".join(menu),
                 TOPICS="".join(nav), GUIDE=body)
    require(set(re.findall(r"@@([A-Z]+)@@", template)) == set(parts), "wrong guide template")
    return re.sub(r"@@([A-Z]+)@@", lambda m: parts[m[1]], template).encode("utf-8")


def _match(markdown, edition, pin, files):
    lines = markdown.decode("utf-8").splitlines()
    require(lines.count("index="+pin) == 1 and any("CURRENT · "+edition in line for line in lines[:10]),
            "field guide names another edition")
    require(len(files) == 4 and all(lines.count(f"| `{name}` | {size:,} | `{sha}` |") == 1
                                    for name, (size, sha) in files.items()), "incorrect guide file table")


def _verified(directory, pin):
    require(directory.is_dir() and directory.resolve(strict=True) == directory.absolute(), "unsafe atlas directory")
    journeys.graph.osm._lane(directory)
    for internal in (Path("/"), Path.home(), HERE):
        require(directory.stat().st_dev != internal.stat().st_dev, "external disk required")
    index = decode(checked(directory/"index.json", pin))
    _, _, meta, detail, _ = journeys._read_all(directory, pin)
    journeys.trace.verify(directory/journeys.trace.FILE, detail)
    sources = {"index.json": pin, "index.html": index["html_sha256"], "journeys.html": meta["html_sha256"],
               journeys.trace.FILE: meta["road_file_sha256"]}
    md = SOURCE.read_bytes()
    _match(md, meta["edition"], pin, {k: ((directory/k).stat().st_size, h) for k, h in sources.items()})
    output = _render(md, meta["edition"], pin)
    return output, dict(edition=meta["edition"], index_sha256=pin, source_sha256=digest(md),
                        guide_sha256=digest(output), guide_bytes=len(output), examples=len(_cases()))


def _main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("build", "verify", "previews"))
    parser.add_argument("directory", type=Path)
    parser.add_argument("pin", help="verified SHA-256 of index.json")
    args = parser.parse_args()
    try:
        path = args.directory/FILE
        if args.command == "build":
            require(not path.exists() and not path.is_symlink(), "guide already present")
        if args.command == "previews":
            previews.destinations(args.directory)
            before = previews.inputs(args.directory)
        rendered, report = _verified(args.directory, args.pin)
        if args.command == "build":
            write_new(path, rendered)
        require(checked(path, report["guide_sha256"]) == rendered, "guide differs from source")
        if args.command == "previews":
            studies = {k: _case_link(view, report["edition"]) for k, *_, view in _cases()}
            report["previews"] = previews.create(args.directory, report["edition"], studies, before)
    except previews.PreviewError as exc:
        parser.error(f"preview verification failed ({exc})")
    except (ValueError, OSError, KeyError, TypeError, IndexError, ImportError, subprocess.SubprocessError) as exc:
        parser.error(f"guide verification failed ({type(exc).__name__})")
    sys.stdout.buffer.write(encoded(report))


if __name__ == "__main__":
    _main()
