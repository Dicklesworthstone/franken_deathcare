#!/usr/bin/env python3
"""Offline winter exposure and simultaneous reassignment. See US_ATLAS.md."""
import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass
from datetime import date, timedelta
import gzip
from hmac import compare_digest
import io
import math
from pathlib import Path
import sys
import tomllib
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_access as lab
import us_demography as demo
import us_network as net
import us_places as ov
import us_sites as site
from us_sites import require

BASE = "https://www.ncei.noaa.gov/pub/data/ghcn/daily/"
FILES = {
    "by_year/2025.csv.gz": (167965821, "9544589fcf489159cda77dbbae217a52c1932ce4a2d743e036335f23fec64f3d"),
    "ghcnd-stations.txt": (11441526, "c0269123866a93632092b211a78aa8263a48ebcf8636e361b80351d1b6822056"),
    "ghcnd-version.txt": (270, "b1d8b3947fa19dbe2fc77a52d941f479ee46ba8053d8a4866f1dc41d0b400928"),
    "by_year/readme-by_year.txt": (1106, "645e3d8a7573f734e595187d24287551ad5a58b6f4719a444b1a0d1a1d0af1a5"),
    "readme.txt": (29587, "0e4e6f0e6947cf1add884c328a01760f31c56ef5fb86b85ed57dd5dc4c4aeaa6"),
}
VERSION = "3.35-upd-2026121918"
DATES = [(date(2025, 1, 1) + timedelta(days=i)).isoformat() for i in range(365)]
DAY = {d.replace("-", "").encode(): i for i, d in enumerate(DATES)}
ELEMENTS = ("TMAX", "SNWD")
ROLES = tuple(k for k in lab.SCENARIOS if k != "ov_cluster")
LIMITS = ("2025 station observations on a fixed facility inventory. Hypothetical simultaneous losses. "
          "No soil, road, closure, capacity or case-volume inference.")


def _source():
    raw = (HERE.parent / "registries/sources.toml").read_bytes()
    records = [r for r in tomllib.loads(raw.decode())["source"] if r["id"] == "5.06"]
    expected = dict(name="GHCN-Daily frozen-ground elements", tier="T0", verification="P", status="active",
                    publisher="NOAA NCEI", access="bulk", disposition="Admitted")
    excluded = site.checked(HERE.parent / "registries/excluded_sources.toml",
                            "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab")
    require(len(records) == 1 and expected.items() <= records[0].items() and
            all(r["source_id"] != "5.06" for r in tomllib.loads(excluded.decode())["excluded"]),
            "weather registry changed")
    return dict(id="5.06", verification="P", release=VERSION, registry=site.digest(raw), base=BASE,
                files={k: v for k, (_, v) in FILES.items()}, doi="10.7289/V5D21VHZ", year=2025,
                field_order=list(ELEMENTS), winter_days_required=60, max_station_m=50000, limits=LIMITS)


def capture(folder):
    """NOAA revises the archive daily. Refuse changed upstream bytes."""
    source = _source()
    site.new_output(folder)
    for path, (size, pin) in FILES.items():
        url = BASE + path
        with urlopen(url, timeout=180) as stream:
            require(stream.status == 200 and stream.url == url, "unexpected NOAA response")
            raw = stream.read(size + 1)
        require(len(raw) == size and compare_digest(site.digest(raw), pin), "NOAA release drift: " + path)
        site.write_new(folder / Path(path).name, raw)
    return source


def _stations(lines):
    result = {}
    for row in lines:
        if not row.startswith(b"US"):
            continue
        code = row[38:40].decode("ascii")
        if code not in site.US:
            continue
        lat, lon, z = float(row[12:20]), float(row[21:30]), float(row[31:37])
        key = row[:11]
        require(key not in result and -90 <= lat <= 90 and -180 <= lon <= 180 and math.isfinite(z),
                "invalid station")
        result[key] = [key.decode("ascii"), row[41:71].decode("utf-8").strip(), code, lat, lon,
                       None if z == -999.9 else z]
    return result


def _daily(lines, stations):
    """Keep source units. Snow trace has a separate token. Null means no usable observation."""
    raw = {k: {} for k in ELEMENTS}
    counts = {k: Counter() for k in ELEMENTS}
    scanned = 0
    for line in lines:
        scanned += 1
        if line[21:25] not in (b"TMAX", b"SNWD") or line[:11] not in stations:
            continue
        key, stamp, typ, text, mflag, qflag, _, _ = line.rstrip(b"\r\n").split(b",")
        kind = typ.decode("ascii")
        require(stamp in DAY and kind in raw, "invalid weather day")
        i = DAY[stamp]
        count = counts[kind]
        if key not in raw[kind]:
            raw[kind][key] = [None]*365
        series = raw[kind][key]
        require(series[i] is None, "repeated station day")
        if qflag or text == b"-9999":
            count["quality_flag" if qflag else "missing"] += 1
            series[i] = False
            continue
        value = int(text)
        if kind == "SNWD":
            require(value >= 0 and (not mflag or mflag == b"T" and value == 0), "invalid snow depth")
            if mflag:
                value = "T"
                count["trace"] += 1
        else:
            require(mflag in (b"", b"H"), "unexpected temperature measurement")
            if mflag:
                count["hourly_max"] += 1
        series[i] = value
        count["accepted"] += 1
    result = {}
    for kind, by_id in raw.items():
        qualified = []
        for key, series in sorted(by_id.items()):
            series = [None if v is False else v for v in series]
            winter = sum(v is not None for v in series[:90]+series[304:])
            if winter >= 60:
                qualified.append([*stations[key], winter, series])
        counts[kind].update(reporting=len(by_id), qualified=len(qualified))
        result[kind] = qualified
    return result, dict(rows=scanned, elements=counts)


def observations(folder):
    meta = _source()

    def read(path):
        size, pin = FILES[path]
        return site.checked(folder / Path(path).name, pin, size)
    for path in ("readme.txt", "by_year/readme-by_year.txt", "ghcnd-version.txt"):
        read(path)
    stations = _stations(read("ghcnd-stations.txt").splitlines())
    with gzip.GzipFile(fileobj=io.BytesIO(read("by_year/2025.csv.gz"))) as stream:
        records, totals = _daily(stream, stations)
    require(totals["rows"] == 36431093 and all(records.values()), "incomplete weather archive")
    return records, dict(meta, **totals)


def _nearest(points, stations):
    """Break sub-micrometre ties by stable station ID, even for coincident stations."""
    from scipy.spatial import cKDTree
    vectors = lab._vectors([r[3:5] for r in stations])
    tree = cKDTree(vectors)
    distances, indices = tree.query(points, k=2)
    for point, d, ids in zip(points, distances, indices, strict=True):
        options = tree.query_ball_point(point, d[0]+1e-12) if d[1] <= d[0]+1e-12 else [int(ids[0])]
        def rank(i):
            m = 2*net.EARTH_METRES*math.asin(min(1, math.dist(point, vectors[i])/2))
            return round(m, 6), stations[i][0], i
        metres, _, j = min(map(rank, options))
        yield [j, round(metres)] if metres <= 50000 else [None, None]


def _eligible(r, role):
    if not r[3] or not r[5]:
        return False
    if role == lab.USGS:
        return r[0].startswith("nsd:")
    if role in lab.PLACES:
        return r[0].startswith("ov:") and lab._place_target(r[4], r[7], role)
    return r[0].startswith("osm:") and role in r[4] and not r[7]


def _attach(data, source):
    stations, meta = source
    catalog = net._unpack(data["catalog"])
    keys = [i for i, r in enumerate(catalog) if r[3] and r[5]]
    points = lab._vectors([catalog[i][5] for i in keys])
    links = [None]*len(catalog)
    for i, a, b in zip(keys, *(_nearest(points, stations[k]) for k in ELEMENTS), strict=True):
        links[i] = a+b
    meta["markers"] = len(keys)
    for offset, kind in enumerate(ELEMENTS):
        meta["elements"][kind]["linked"] = sum(links[i][2*offset] is not None for i in keys)
    require(all(sum(_eligible(r, role) for r in catalog) == data["meta"]["access"]["eligible"][role]
                for role in ROLES), "winter and baseline inventory differ")
    data["meta"]["provenance"]["weather"] = meta
    data["meta"]["provenance"]["uses"]["weather"] = ["selection", "geometry", "sensitivity"]
    data["weather"] = dict(links=net._pack(links), stations=net._pack(stations))
    return (HERE / "us_weather.html").read_bytes()


def build(root, mapping, map_pin, folder, pin, output, *, supplement=None):
    inventory = ov.Inventory(root, folder, pin)
    source = observations(root / "ghcn-2025")
    def enrich(data):
        fragment = _attach(data, source)
        return fragment + (supplement(data) if supplement else b"")
    result = demo.build(root, mapping, map_pin, output, places=inventory, weather=enrich)
    return dict(result, places=inventory.metadata["observations"], stations={
        k: len(v) for k, v in source[0].items()})


@dataclass(frozen=True)
class Experiment:
    day: str
    role: str = "ov_funeral"
    element: str = "TMAX"
    threshold: int = 3
    level: str = "BG"
    area: str = "US"
    miles: float = 10
    local: bool = False
    withhold_unknown: bool = False

    def __post_init__(self):
        require(self.day in DATES and self.role in ROLES and self.level in lab.LEVELS, "invalid selection")
        require(self.element in ELEMENTS and type(self.threshold) is int and
                self.threshold in ((1, 3, 5) if self.element == "TMAX" else (50, 150, 300)), "invalid trigger")
        require(type(self.miles) in (float, int) and 0 < self.miles <= 500, "invalid radius")


def signal(series, rule):
    """Cold needs a full run of measured daily highs. A known warm day rules the run out."""
    i = DATES.index(rule.day)
    if rule.element == "SNWD":
        depth = series[i]
        return None if depth is None else depth != "T" and depth >= rule.threshold
    run = series[max(0, i+1-rule.threshold):i+1]
    if any(v is not None and v > 0 for v in run):
        return False
    return True if len(run) == rule.threshold and None not in run else None


def _read(folder, pin):
    data = demo._read(folder, pin)
    meta = data["meta"]["provenance"].get("weather", {})
    require(all(meta.get(k) == v for k, v in _source().items()) and "weather" in data, "wrong winter edition")
    return data


def _layers(data):
    catalog = net._unpack(data["catalog"])
    links = net._unpack(data["weather"]["links"])
    stations = net._unpack(data["weather"]["stations"])
    require(len(links) == len(catalog), "weather index differs")
    return catalog, links, stations


def history(data, identifier):
    catalog, links, stations = _layers(data)
    j = next((i for i, r in enumerate(catalog) if r[0] == identifier), None)
    require(j is not None and links[j] is not None, "no clear marker")
    results = {}
    for offset, kind in enumerate(ELEMENTS):
        k, distance = links[j][offset*2:offset*2+2]
        if k is None:
            results[kind] = None
            continue
        code, name, state, lat, lon, elevation, winter, values = stations[kind][k]
        results[kind] = dict(station=code, name=name, state=state, lat_lon=[lat, lon], elevation_m=elevation,
                             distance_m=distance, winter_days=winter, observed_days=365-values.count(None),
                             unit="tenths C" if kind == "TMAX" else "mm, T = trace",
                             values=dict(zip(DATES, values, strict=True)))
    return dict(id=identifier, series=results)


def _reassign(catalog, targets, affected, points, local):
    """Recompute affected origins from all remaining destinations, including third and later choices."""
    available = defaultdict(list)
    for j in targets:
        available[catalog[j][2] if local else "US"].append(j)
    regions = defaultdict(list)
    for i in affected:
        regions[site.STATES[points[i][0][:2]] if local else "US"].append(i)
    result = {}
    if not affected:
        return result
    vectors = dict(zip(targets, lab._vectors([catalog[j][5] for j in targets]), strict=True)) if targets else {}
    rows = {j: dict(id=catalog[j][0]) for j in targets}
    for state, indices in regions.items():
        origins = lab._vectors([points[i][2:] for i in indices])
        pairs = lab._pairs(origins, vectors, available[state], rows)
        result.update((i, p[:2]) for i, p in zip(indices, pairs, strict=True))
    return result


def _quantiles(increments):
    """Resident-weighted nearest ranks in metres. Exclude origins that lost their last match."""
    total = increments.total()
    if not total:
        return None
    answer = {}
    cumulative = 0
    for extra, n in sorted(increments.items()):
        cumulative += n
        for percentile in (50, 90, 99):
            if cumulative*100 >= total*percentile:
                answer.setdefault(f"p{percentile}", extra)
    return answer


@dataclass
class _Network:
    catalog: list
    surviving: list
    removed: set
    unknown: set
    inventory: Counter
    points: list
    pairs: list


def _network(data, rule):
    catalog, links, stations = _layers(data)
    flags = [signal(s[-1], rule) for s in stations[rule.element]]
    column = ELEMENTS.index(rule.element)*2
    surviving, removed, unknown = [], set(), set()
    inventory = Counter(triggered=0, unknown=0, clear=0)
    for j, r in enumerate(catalog):
        if not _eligible(r, rule.role):
            continue
        key = links[j][column]
        hit = flags[key] if key is not None else None
        inventory["unknown" if hit is None else "triggered" if hit else "clear"] += 1
        if hit is None:
            unknown.add(j)
        if hit or hit is None and rule.withhold_unknown:
            removed.add(j)
        else:
            surviving.append(j)
    require(inventory.total() == data["meta"]["access"]["eligible"][rule.role], "inventory mismatch")
    block = data["access"][rule.level]
    points, pairs = net._unpack(block["points"]), net._unpack(block[rule.role])
    require(len(points) == len(pairs) and (rule.area == "US" or rule.area in site.US or
            rule.area in data["access"]["counties"]), "invalid origin area")
    return _Network(catalog, surviving, removed, unknown, inventory, points, pairs)


def stress(data, rule):
    network = _network(data, rule)
    catalog, points, pairs = network.catalog, network.points, network.pairs
    surviving, removed, unknown = network.surviving, network.removed, network.unknown
    offset = 4 if rule.local else 0
    ct = data["demography"]["ct"][rule.level]
    population, outside, receiving = Counter(), Counter(), Counter()
    baseline, increments = Counter(), Counter()
    selected, affected = [], []
    for i, (code, n, _, _) in enumerate(points):
        population[ct.get(code, code[:5])] += n
        if rule.area in ("US", site.STATES[code[:2]], code[:5]):
            selected.append(i)
            if pairs[i][offset] in removed:
                affected.append(i)
    require(selected, "empty origin selection")
    replacement = _reassign(catalog, surviving, affected, points, rule.local)
    limit = rule.miles * net.MILE_METRES
    totals = Counter(residents=0, within_before=0, within_after=0, newly_outside=0, reassigned=0,
                     displaced=0, lost=0, unmatched_before=0, unmatched_after=0, crossing_after=0,
                     beyond_backup=0, added_resident_metres=0, reassigned_to_unknown=0)
    for i in selected:
        code, n, _, _ = points[i]
        first, dist, second = pairs[i][offset:offset+3]
        dest, now = replacement.get(i, (first, dist))
        baseline[first] += n
        totals["residents"] += n
        totals["within_before"] += n if dist is not None and dist <= limit else 0
        totals["within_after"] += n if now is not None and now <= limit else 0
        totals["unmatched_before"] += n if first is None else 0
        totals["unmatched_after"] += n if dest is None else 0
        totals["crossing_after"] += n if dest is not None and site.STATES[code[:2]] != catalog[dest][2] else 0
        if i not in replacement:
            continue
        totals["displaced"] += n
        if dest is None:
            totals["lost"] += n
        else:
            require(dest not in removed and now >= dist, "invalid reassignment")
            totals["reassigned"] += n
            totals["beyond_backup"] += n if dest != second else 0
            totals["added_resident_metres"] += n*(now-dist)
            totals["reassigned_to_unknown"] += n if dest in unknown else 0
            increments[now-dist] += n
            receiving[dest] += n
        if dist <= limit and (now is None or now > limit):
            outside[ct.get(code, code[:5])] += n
    totals["newly_outside"] = outside.total()
    require(totals["within_before"] - totals["within_after"] == outside.total()
            and totals["displaced"] == receiving.total()+totals["lost"]
            and increments.total() == receiving.total() == totals["reassigned"]
            and totals["unmatched_after"]-totals["unmatched_before"] == totals["lost"], "flow imbalance")
    deaths = {k: h[-1]["deaths"] for k, h in data["demography"]["profiles"].items()}
    ranked = sorted(receiving, key=lambda j: (-receiving[j], catalog[j][0]))
    return dict(settings=vars(rule), national=network.inventory, totals=totals, removed=len(removed),
                residents_by_county=outside, deaths_2025=demo._exposure(outside, population, deaths),
                extra_metres=_quantiles(increments),
                receiving=[dict(id=catalog[j][0], name=catalog[j][1], state=catalog[j][2], gained=receiving[j],
                                before=baseline[j], after=baseline[j]+receiving[j], weather_unknown=j in unknown)
                           for j in ranked[:20]])


def _options(model):
    model.add_argument("directory", type=Path)
    model.add_argument("pin")
    model.add_argument("day")
    model.add_argument("--role", choices=ROLES, default="ov_funeral")
    model.add_argument("--level", choices=lab.LEVELS, default="BG")
    model.add_argument("--area", default="US")
    model.add_argument("--miles", type=float, default=10)
    model.add_argument("--snow-mm", type=int, choices=(50, 150, 300))
    model.add_argument("--same-state", action="store_true")
    model.add_argument("--withhold-unknown", action="store_true")
    model.add_argument("--cold-days", type=int, choices=(1, 3, 5))


def _experiment(args):
    require(not (args.snow_mm and args.cold_days), "choose one trigger")
    return Experiment(args.day, args.role, "SNWD" if args.snow_mm else "TMAX",
                      args.snow_mm or args.cold_days or 3, args.level, args.area, args.miles,
                      args.same_state, args.withhold_unknown)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("capture").add_argument("directory", type=Path)
    create = commands.add_parser("build")
    for arg in ("root", "mapping", "map_pin", "places", "places_pin", "directory"):
        create.add_argument(arg, type=str if arg.endswith("_pin") else Path)
    lookup = commands.add_parser("history")
    lookup.add_argument("directory", type=Path)
    lookup.add_argument("pin")
    lookup.add_argument("id")
    _options(commands.add_parser("stress"))
    args = parser.parse_args()
    try:
        if args.command == "capture":
            result = capture(args.directory)
        elif args.command == "build":
            result = build(args.root, args.mapping, args.map_pin, args.places, args.places_pin, args.directory)
        else:
            data = _read(args.directory, args.pin)
            if args.command == "history":
                result = history(data, args.id)
            else:
                result = stress(data, _experiment(args))
            result.update(source=data["meta"]["provenance"]["weather"], network_sha256=args.pin,
                          rights=data["meta"]["rights"], places=data["meta"]["provenance"]["places"]["terms"])
        sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, OSError, KeyError, TypeError, IndexError, ImportError, EOFError) as exc:
        parser.error(f"winter verification failed ({type(exc).__name__})")
