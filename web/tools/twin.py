"""Build the national twin the page runs: web/data/twin.bin, web/data/twin.json and the answers its tests check.

Every input is read through the atlas's own pinned readers in scripts/, and none of them is OpenStreetMap
or the owner-only atlas that joins it:

  cenpop2020/      2020 Census centers of population (public domain)            scripts/us_access.py
  places-261216/   Overture Places 2026-12-16.0 (CDLA-Permissive-2.0, Apache-2.0)  scripts/us_places.py
  ghcn-2025/       NOAA GHCN-Daily 2025, doi:10.7289/V5D21VHZ (public domain)    scripts/us_weather.py
  bulk/            TIGER/Line 2023 counties, to place listings (public domain)

The page gets census tracts, and listings only as counts per hundredth of a degree. No name, address,
identifier or exact position leaves this machine. Before writing anything, the same solvers run at full
detail, block groups and single listings, and have to land on the results US_ATLAS.md publishes.

Run: python3 -I tools/twin.py PLACES_INDEX_SHA256 [RUN_DIR]     (needs NumPy and SciPy)
"""

import gzip
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
WEB = HERE.parent
sys.path.insert(0, str(WEB.parent / "scripts"))
import numpy as np  # noqa: E402
import us_access as lab  # noqa: E402
import us_headroom as headroom  # noqa: E402
import us_places as places  # noqa: E402
import us_weather as wx  # noqa: E402

DAYS = 90  # January 1 to March 31, 2025
MILES = 10
GRID = 100  # listings per hundredth of a degree
FINE = 1000  # tract centers to a thousandth
EXTRA = (0, 10, 25, 50, 100)
MISSING = -128
# US_ATLAS.md, Winter lab and capacity tables: three days with highs at or below 0 C, January 22, 2025.
PUBLISHED = dict(triggered=9026, unknown=985, reassigned=117935113, newly_outside=73381892, within_after=248216349,
                 displaced=115412542, best={0: 0, 10: 3677224, 25: 8358588, 50: 14949083, 100: 23833266},
                 nearest={25: 4340036, 50: 7394292, 100: 11935493})


def require(ok, message):
    if not ok:
        raise SystemExit(f"twin: {message}")


def network(points, sites, removed):
    """The shape us_headroom and us_weather solve: sites as catalog rows, points as [code, residents, lat, lon]."""
    catalog = [[f"s{j:05}", None, "US", None, None, [lat, lon]] for j, (lat, lon) in enumerate(sites)]
    return SimpleNamespace(catalog=catalog, points=points, removed=removed,
                           surviving=[j for j in range(len(sites)) if j not in removed])


def evaluate(points, sites, first, removed, percentages=EXTRA):
    """The atlas's own reassignment and capacity bound, on whichever points and sites are given."""
    limit = MILES * lab.net.MILE_METRES
    net = network(points, sites, removed)
    base, affected, within = Counter(), [], 0
    for i, (j, metres) in enumerate(first):
        if metres > limit:
            continue
        base[j] += points[i][1]
        within += points[i][1]
        if j in removed:
            affected.append(i)
    rule = SimpleNamespace(local=False, miles=MILES)
    demands, nearest, outside = Counter(), Counter(), 0
    for i, choices in headroom._alternatives(net, affected, rule):
        n = points[i][1]
        if choices:
            nearest[choices[0]] += n
            demands[tuple(sorted(choices))] += n
        else:
            outside += n
    room = {j: base[j] for group in demands for j in group}
    curve = headroom._evaluate(demands, nearest, room, list(percentages)) if demands else []
    return dict(within=within, displaced=sum(points[i][1] for i in affected), outside=outside, reachable=demands.total(),
                sites=len(removed), groups=len(demands),
                curve=[[r["extra_pct"], r["recovered"], r["nearest_only"]] for r in curve])


def nearest_sites(points, sites):
    """The atlas's pair search, so equal distances break the same way."""
    rows = {j: dict(id=f"s{j:05}") for j in range(len(sites))}
    markers = dict(enumerate(lab._vectors(sites)))
    pairs = lab._pairs(lab._vectors([p[2:4] for p in points]), markers, list(rows), rows)
    return [(p[0], p[1]) for p in pairs]


def planes(values, width, delta=False):
    """Integers as byte planes, low byte first. Deltas fold their sign into the low bit. Both help gzip."""
    v = np.asarray(values, dtype=np.int64)
    if delta:
        v = np.diff(v, prepend=0)
        v = np.where(v >= 0, v * 2, -v * 2 - 1)
    require(v.min() >= 0 and v.max() < 1 << (8 * width), "a value does not fit its planes")
    return b"".join(((v >> (8 * k)) & 255).astype(np.uint8).tobytes() for k in range(width))


def main():
    require(len(sys.argv) >= 2, "name the places index digest (US_ATLAS.md, Places provenance)")
    run = Path(sys.argv[2]) if len(sys.argv) > 2 else Path("/Volumes/USBNVME16TB/franken_deathcare/run-20261220082150")
    origins, _, _ = lab.population(run / "cenpop2020")
    inventory = places.Inventory(run, run / "places-261216", sys.argv[1])
    listings = sorted((r for r in inventory.rows if r["geography"] == "interior"
                       and lab._place_target(r["roles"], r["review"], "ov_funeral")), key=lambda r: r["id"])
    stations, weather = wx.observations(run / "ghcn-2025")
    require(len(listings) == 19726, f"{len(listings)} listings")
    print(f"twin: {len(listings)} listings, {[len(stations[k]) for k in wx.ELEMENTS]} stations", flush=True)

    spots = [r["lat_lon"] for r in listings]
    vectors = lab._vectors(spots)
    link = {k: [j for j, _ in wx._nearest(vectors, stations[k])] for k in wx.ELEMENTS}

    # Full detail first: block groups and single listings, against the published storm.
    storm = wx.Experiment("2025-01-22")
    flags = [wx.signal(s[-1], storm) for s in stations["TMAX"]]
    state = [None if k is None else flags[k] for k in link["TMAX"]]
    removed = {j for j, hit in enumerate(state) if hit}
    require((len(removed), state.count(None)) == (PUBLISHED["triggered"], PUBLISHED["unknown"]), "the storm differs")
    fine = origins["BG"]
    full = evaluate(fine, spots, nearest_sites(fine, spots), removed)
    require(full["outside"] == PUBLISHED["newly_outside"] and full["displaced"] == PUBLISHED["displaced"]
            and full["within"] - full["outside"] == PUBLISHED["within_after"], f"full run differs: {full}")
    for pct, best, near in full["curve"]:
        require(best == PUBLISHED["best"][pct] and near == PUBLISHED["nearest"].get(pct, near), f"recovery differs at {pct}%")
    print("twin: the full run matches US_ATLAS.md", full, flush=True)

    # What the page carries.
    counties = json.loads((WEB / "data/counties.json").read_text())
    at = {c[counties["fields"].index("fips")]: i for i, c in enumerate(counties["counties"])}
    cells = Counter()
    for r, a, b in zip(listings, link["TMAX"], link["SNWD"], strict=True):
        lat, lon = r["lat_lon"]
        cells[round(lat * GRID), round(lon * GRID), at[r["county_fips"]], -1 if a is None else a, -1 if b is None else b] += 1
    rows = sorted(cells, key=lambda c: (c[2], c[0], c[1], c[3], c[4]))
    tracts = [[code, n, round(lat * FINE), round(lon * FINE)] for code, n, lat, lon in origins["TR"]]
    require(sum(t[1] for t in tracts) == lab.TOTAL, "residents lost")

    used = {k: sorted({c[3 + i] for c in rows if c[3 + i] >= 0}) for i, k in enumerate(wx.ELEMENTS)}
    order = {k: {s: i for i, s in enumerate(used[k])} for k in used}

    def readings(kind):
        """Whole units that keep every threshold: Celsius rounded up, snow in centimeters rounded down."""
        out = np.full((len(used[kind]), DAYS), MISSING, dtype=np.int64)
        for i, s in enumerate(used[kind]):
            for d, v in enumerate(stations[kind][s][-1][:DAYS]):
                if v is not None:
                    out[i, d] = max(-99, -(-v // 10)) if kind == "TMAX" else 0 if v == "T" else min(127, v // 10)
        return out

    cold, snow = readings("TMAX"), readings("SNWD")
    parts = []

    def put(name, count, width, values, delta=False):
        data = planes(values, width, delta)
        parts.append((dict(name=name, count=count, width=width, delta=delta), data))

    for name, i, width in (("tractLat", 2, 3), ("tractLon", 3, 3)):
        put(name, len(tracts), width, [t[i] for t in tracts], True)
    put("residents", len(tracts), 3, [t[1] for t in tracts])
    for name, i, width in (("cellLat", 0, 2), ("cellLon", 1, 3), ("cellCounty", 2, 2)):
        put(name, len(rows), width, [c[i] for c in rows], True)
    put("listings", len(rows), 1, [cells[c] for c in rows])
    for name, kind, i in (("cellCold", "TMAX", 3), ("cellSnow", "SNWD", 4)):
        put(name, len(rows), 2, [order[kind].get(c[i], -1) + 1 for c in rows])
    for name, kind, i in (("coldLat", "TMAX", 3), ("coldLon", "TMAX", 4), ("snowLat", "SNWD", 3), ("snowLon", "SNWD", 4)):
        put(name, len(used[kind]), 3, [round(stations[kind][s][i] * GRID) for s in used[kind]], True)
    # Day by day down each station: a reading is close to the one before it.
    put("cold", cold.size, 2, cold.ravel(), True)
    put("snow", snow.size, 2, snow.ravel(), True)
    raw = b"".join(data for _, data in parts)
    packed = gzip.compress(raw, 9, mtime=0)
    (WEB / "data/twin.bin").write_bytes(packed)
    for head, data in parts:
        print(f"  {head['name']:<12}{len(data):>9} -> {len(gzip.compress(data, 9)):>8}")

    # The same solvers on the slim network, for the page's tests to match to the resident.
    slim = [[code, n, lat / FINE, lon / FINE] for code, n, lat, lon in tracts]
    sites = [(c[0] / GRID, c[1] / GRID) for c in rows]
    first = nearest_sites(slim, sites)

    def closed(kind, threshold, day):
        table, column = (cold, 3) if kind == "cold" else (snow, 4)
        out = set()
        for j, c in enumerate(rows):
            if c[column] < 0:
                continue
            series = table[order["TMAX" if kind == "cold" else "SNWD"][c[column]]]
            if kind == "snow":
                hit = series[day] != MISSING and series[day] >= threshold
            else:
                window = series[max(0, day + 1 - threshold):day + 1]
                hit = len(window) == threshold and all(v != MISSING and v <= 0 for v in window)
            if hit:
                out.add(j)
        return out

    def circle(lat, lon, km):
        center = lab._vectors([(lat, lon)])[0]
        chord = np.linalg.norm(lab._vectors(sites) - center, axis=1)
        return set(np.flatnonzero(2 * lab.net.EARTH_METRES * np.arcsin(np.minimum(1, chord / 2)) <= km * 1000).tolist())

    by_county = defaultdict(set)
    for j, c in enumerate(rows):
        by_county[c[2]].add(j)
    fips = {v: k for k, v in at.items()}
    questions = [
        dict(ask=dict(kind="cold", threshold=3, day=21), removed=closed("cold", 3, 21)),
        dict(ask=dict(kind="cold", threshold=1, day=8), removed=closed("cold", 1, 8)),
        dict(ask=dict(kind="cold", threshold=5, day=51), removed=closed("cold", 5, 51)),
        dict(ask=dict(kind="snow", threshold=15, day=8), removed=closed("snow", 15, 8)),
        dict(ask=dict(kind="circle", lat=29.76, lon=-95.37, km=60), removed=circle(29.76, -95.37, 60)),
        dict(ask=dict(kind="circle", lat=40.71, lon=-74.01, km=25), removed=circle(40.71, -74.01, 25)),
        *(dict(ask=dict(kind="county", county=at[f]), removed=by_county[at[f]]) for f in ("48201", "42003", "06037")),
    ]
    answers = [dict(ask=q["ask"], **evaluate(slim, sites, first, q["removed"])) for q in questions]
    days = [dict(day=d, sites=len(gone), outside=evaluate(slim, sites, first, gone, (0,))["outside"] if gone else 0)
            for d in range(0, DAYS, 9) for gone in [closed("cold", 3, d)]]
    require(fips[at["48201"]] == "48201", "county index")
    (WEB / "data/twin-check.json").write_text(json.dumps(dict(answers=answers, days=days), indent=1) + "\n")
    meta = dict(
        source="scripts/us_weather.py and scripts/us_headroom.py rules on 2020 Census tracts, Overture Places "
               f"{places.RELEASE} counts and NOAA GHCN-Daily {weather['release']}",
        layout=[head for head, _ in parts], bytes=len(raw), days=DAYS, start="2025-01-01", miles=MILES, grid=GRID, fine=FINE,
        missing=MISSING, residents=lab.TOTAL, tracts=len(tracts), cells=len(rows), listings=len(listings),
        stations=len(used["TMAX"]), blockGroups=len(fine),
        full=dict(storm="2025-01-22", listings=len(removed), **{k: v for k, v in full.items() if k != "sites"}))
    (WEB / "data/twin.json").write_text(json.dumps(meta, indent=1) + "\n")
    print(f"twin: {len(raw)} bytes, {len(packed)} packed; {len(tracts)} tracts, {len(rows)} cells")
    for a in answers:
        print(" ", a)
    print("  days", [(d["day"], d["sites"], d["outside"]) for d in days])


if __name__ == "__main__":
    main()
