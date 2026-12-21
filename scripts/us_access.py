#!/usr/bin/env python3
"""Owner-only population access experiments in the isolated US atlas. See US_ATLAS.md."""
import argparse
from collections import Counter, defaultdict
import csv
from hmac import compare_digest
import io
import math
from pathlib import Path
import sys
import tomllib
from typing import NamedTuple
import urllib.request

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_network as net
import us_sites as site
from us_sites import require


BASE = "https://www2.census.gov/geo/docs/reference/cenpop2020/"
FILES = {
    "US": ("", "d491fc64de4077c9360b3dc7614a14fefb37a004e5399109734ff7799ec36aba"),
    "ST": ("", "af37e0d68c617f417ef805a94c07cbb0f788863e3cc4db21a3b35f28766f2f06"),
    "CO": ("county/", "4f754a3bda9714e5820d73bfac44ef1dab2b8c371f6c136305474cda7a752014"),
    "TR": ("tract/", "137d5b7bc8139a385c2022f54a9aca00ea56bc5ad81c936cf8134e977d50d2c5"),
    "BG": ("blkgrp/", "e4a7ebbf07a8a8d846cea9d2daeb600dea50b1ec2d7703909e40d45c013cd63a"),
}
KEYS = ("STATEFP", "COUNTYFP", "TRACTCE", "BLKGRPCE")
WIDTH = (2, 3, 6, 1)
TOTAL = 331449281
LEVELS = ("TR", "BG")
USGS = "usgs_cemetery"
ROLES = (*net.TARGETS, USGS)
PLACES = {"ov_funeral": "funeral_home", "ov_cremation": "crematorium", "ov_cemetery": "cemetery",
          "ov_extended": "funeral_home", "ov_cluster": "funeral_home"}
SCENARIOS = (*ROLES, *PLACES)
LIMIT = ("2020 residents at mean centers. Straight-line distances to markers of the selected inventory. "
         "Missing sites, duplicate markers and source dates affect every result. "
         "No inference of service, demand, capacity, travel time or legal access.")


def _registry():
    folder = HERE.parent / "registries"
    raw = (folder / "sources.toml").read_bytes()
    rows = [r for r in tomllib.loads(raw.decode())["source"] if r["id"] == "4.19"]
    expect = dict(tier="T0", publisher="US Census Bureau", status="active", disposition="Admitted",
                  name="Census 2020 centers of population; Census Geocoder", access="bulk / API", verification="P")
    require(len(rows) == 1 and expect.items() <= rows[0].items(), "population source changed")
    excluded = site.checked(folder / "excluded_sources.toml",
                            "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab")
    require(all(r["source_id"] != "4.19" for r in tomllib.loads(excluded.decode())["excluded"]),
            "population source excluded")
    return dict(expect, source_id="4.19", registry_sha256=site.digest(raw), excluded_sha256=site.digest(excluded))


def _name(level):
    return f"CenPop2020_Mean_{level}.txt"


def capture(directory):
    """Download exactly the five pinned public tables into a fresh external directory."""
    _registry()
    site.new_output(directory)
    for level, (prefix, pin) in FILES.items():
        with urllib.request.urlopen(BASE + prefix + _name(level), timeout=120) as response:
            raw = response.read(site.MAX_BYTES + 1)
        require(compare_digest(site.digest(raw), pin), "unexpected Census file")
        site.write_new(directory / _name(level), raw)
    return population(directory)[1]


def _parse(level, raw):
    depth = list(FILES).index(level)
    records = csv.DictReader(io.StringIO(raw.decode("utf-8-sig"), newline=""))
    extra = {"ST": ["STNAME"], "CO": ["COUNAME", "STNAME"]}.get(level, [])
    require(records.fieldnames == [*KEYS[:depth], *extra, "POPULATION", "LATITUDE", "LONGITUDE"],
            "unexpected population schema")
    seen = set()
    for row in records:
        require(None not in row and all(row.values()), "incomplete population row")
        parts = [row[k] for k in KEYS[:depth]]
        require(all(len(p) == n and p.isascii() and p.isdigit() for p, n in zip(parts, WIDTH)),
                "invalid population key")
        key = "".join(parts)
        require(key not in seen and (not key or key[:2] in site.STATES or key[:2] == "72"),
                "duplicate or unknown population geography")
        seen.add(key)
        lat, lon = float(row["LATITUDE"]), float(row["LONGITUDE"])
        require(row["POPULATION"].isascii() and row["POPULATION"].isdigit()
                and -90 <= lat <= 90 and -180 <= lon <= 180, "invalid population or coordinate")
        yield key, int(row["POPULATION"]), lat, lon, row.get("COUNAME")


def _reconcile(parent, child, width):
    sums = Counter()
    for key, value in child.items():
        sums[key[:width]] += value
    require(dict(sums) == parent, "population controls disagree")


def population(directory):
    """Reconcile every published US parent including zeroes before filtering demand origins."""
    meta = dict(_registry(), files={}, states=site.STATES, population=TOTAL, vintage=2020)
    origins, counties = {}, {}
    parent = {}
    for depth, (level, (prefix, pin)) in enumerate(FILES.items()):
        counts, excluded = {}, 0
        points = []
        for key, count, lat, lon, name in _parse(level, site.checked(directory / _name(level), pin)):
            if key.startswith("72"):
                excluded += 1
                continue
            counts[key] = count
            if level == "CO":
                counties[key] = name
            if level in LEVELS and count:
                points.append([key, count, lat, lon])
        if level == "US":
            require(counts == {"": TOTAL}, "invalid national population")
        else:
            _reconcile(parent, counts, sum(WIDTH[:depth-1]))
        if level == "ST":
            require(counts.keys() == site.STATES.keys(), "missing state")
        if level in LEVELS:
            origins[level] = sorted(points)
        meta["files"][level] = dict(url=BASE + prefix + _name(level), sha256=pin, included=len(counts),
                                    excluded_pr=excluded, zero=sum(n == 0 for n in counts.values()))
        parent = counts
    return origins, meta, counties


def _vectors(coords):
    import numpy as np
    lat, lon = np.radians(coords).T
    return np.column_stack((np.cos(lat)*np.cos(lon), np.cos(lat)*np.sin(lon), np.sin(lat)))


def _pairs(points, markers, targets, rows, clusters=None):
    """Nearest two distinct units. For groups use actual member distances and report the group anchor."""
    from scipy.spatial import cKDTree
    if not targets:
        return [[None] * 4 for _ in points]
    tree = cKDTree([markers[j] for j in targets])
    # A group of size m could occupy all m closest positions. Get one more candidate
    # and a sentinel for equal distances. This also works for a single group.
    k_max = max(Counter(clusters[j] for j in targets).values()) + 2 if clusters else 3
    distances, matches = tree.query(points, k=k_max)
    result = []
    for point, d, idx in zip(points, distances, matches, strict=True):
        if d[-1] <= d[-2] + 1e-13 and math.isfinite(d[-1]):
            positions = tree.query_ball_point(point, d[-2] + 1e-13)
        else:
            positions = idx[:min(k_max-1, len(targets))]
        choices = []
        for k in positions:
            j = targets[k]
            chord = math.dist(point, markers[j])
            metres = 2 * net.EARTH_METRES * math.asin(min(1.0, chord / 2))
            choices.append((round(metres, 6), rows[j]["id"], j, round(metres)))
        pair = [None] * 4
        slot = 0
        for _, _, j, metres in sorted(choices):
            unit = clusters[j] if clusters else j
            if unit == pair[0]:
                continue
            pair[slot:slot+2] = [unit, metres]
            slot += 2
            if slot == 4:
                break
        result.append(pair)
    return result


def _place_target(roles, flags, role):
    if role == "ov_extended":
        return "ov_funeral" in roles and set(flags) <= {"unknown_status", "moderate_confidence", "unclear_service_name"}
    if role == "ov_cluster":
        return "ov_funeral" in roles and not flags
    return role in roles and not flags


def connections(origins, rows, role):
    """Unrestricted first/backup then same-state first/backup, as catalog offsets and metres."""
    require(role in SCENARIOS, "unknown role")
    by_state = defaultdict(list)
    for i, point in enumerate(origins):
        by_state[site.STATES[point[0][:2]]].append(i)
    if role == USGS:
        targets = [j for j, row in enumerate(rows) if row["kind"] == "nsd" and row["geography"] == "interior"]
    elif role in PLACES:
        targets = [j for j, r in enumerate(rows) if r["kind"] == "ov" and r["geography"] == "interior"
                   and _place_target(r["roles"], r["review"], role)]
    else:
        targets = [j for j, row in enumerate(rows) if net._eligible(row) and role in row["roles"]]
    if not targets:
        return [[None] * 8 for _ in origins], 0
    points = _vectors([o[2:] for o in origins])
    markers = dict(zip(targets, _vectors([rows[j]["lat_lon"] for j in targets]), strict=True))
    clusters = None
    if role == "ov_cluster":
        by_id = {rows[j]["id"]: j for j in targets}
        clusters = {j: by_id[rows[j]["anchor"]] for j in targets}
        require(all(rows[j]["state"] == rows[v]["state"] and clusters[v] == v for j, v in clusters.items()),
                "invalid disruption group")
    pairs = _pairs(points, markers, targets, rows, clusters)
    groups = defaultdict(list)
    for j in targets:
        groups[rows[j]["state"]].append(j)
    for state, indices in by_state.items():
        local = _pairs(points[indices], markers, groups[state], rows, clusters)
        for i, match in zip(indices, local, strict=True):
            pairs[i].extend(match)
    return pairs, len(set(clusters.values())) if clusters else len(targets)


def build(root, mapping, pin, destination, *, supplement=None, places=None):
    origins, meta, counties = population(root / "cenpop2020")

    def enrich(data, rows):
        data["meta"]["provenance"].update(population=meta)
        data["meta"]["provenance"]["uses"]["cenpop2020"] = ["geometry", "value_source", "selection"]
        data["meta"]["access"] = dict(limits=LIMIT, eligible={}, schema=1)
        data["access"] = dict(counties=counties)
        for level, points in origins.items():
            group = data["access"][level] = dict(points=net._pack(points))
            for role in SCENARIOS if places else ROLES:
                edges, count = connections(points, rows, role)
                require(count > 1, "missing destination class")
                data["meta"]["access"]["eligible"][role] = count
                group[role] = net._pack(edges)
        fragment = (HERE / "us_access.html").read_bytes()
        return fragment + (supplement(data, origins) if supplement else b"")

    return net.build(root, mapping, pin, destination, enrich=enrich, places=places)



def _distribution(histogram):
    count = sum(histogram.values())
    if not count:
        return dict(mean_m=None, p90_m=None)
    total = sum(d*n for d, n in histogram.items())
    cumulative = 0
    for distance in sorted(histogram):
        cumulative += histogram[distance]
        if cumulative * 10 >= 9 * count:
            return dict(mean_m=round(total / count, 3), p90_m=distance)


class Scope(NamedTuple):
    """Resident origins, straight-line radius, and state constraint shared by both weighting methods."""
    area: str = "US"
    miles: float = 10
    local: bool = False


class Comparison(NamedTuple):
    osm: list
    alternative: list
    places: bool = False
    singles: list | None = None


def simulate(points, pairs, catalog, *, outage=None, comparison=None, **scope):
    """Compare one removal to the intact network under the same border rule."""
    area, miles, local = Scope(**scope)
    if comparison is not None and not isinstance(comparison, Comparison):
        comparison = Comparison(*comparison)
    places = comparison is not None and comparison.places
    singles = comparison.singles if comparison is not None else None
    require(type(miles) in (float, int) and 0 < miles <= 500, "invalid mile threshold")
    limit = miles * net.MILE_METRES
    require(area == "US" or area in site.US or (len(area) in (5, 11, 12) and area.isascii()
            and area.isdigit()), "expected US, state abbreviation or Census GEOID")
    before, after = Counter(), Counter()
    impacts = defaultdict(Counter)
    changes = Counter()
    totals = dict(origins=0, residents=0, within=0, beyond=0, unassigned=0, interstate=0,
                  exposed=0, switched=0, newly_outside=0, lost_assignment=0, constrained=0)
    offset = 4 if local else 0
    other = "places_only" if places else "usgs_only"
    overlap = dict.fromkeys(("both", "osm_only", other, "neither"), 0)
    if comparison is not None:
        osm, alternative = comparison.osm, comparison.alternative
        require(len(osm) == len(alternative) == len(points), "unaligned inventories")
    if singles is not None:
        require(len(singles) == len(points), "unaligned individual markers")
    for i, ((key, n, _, _), pair) in enumerate(zip(points, pairs, strict=True)):
        state = site.STATES[key[:2]]
        if area not in ("US", state) and not key.startswith(area):
            continue
        first, distance, backup, second = pair[offset:offset+4]
        if singles is not None:
            member, direct, _, runner = singles[i][offset:offset+4]
            require(distance == direct and (member is None) == (first is None)
                    and (member is None or catalog[member][13] == catalog[first][0]), "group mismatch")
            if first is not None and distance <= limit and runner is not None and runner <= limit:
                if second is None or second > limit:
                    impacts[first]["shared"] += n
        totals["origins"] += 1
        totals["residents"] += n
        if comparison is not None:
            d1, d2 = osm[i][offset+1], alternative[i][offset+1]
            near1, near2 = d1 is not None and d1 <= limit, d2 is not None and d2 <= limit
            overlap[("neither", other, "osm_only", "both")[2*near1+near2]] += n
        if pair[0] != first:
            totals["constrained"] += n
        if first is not None:
            before[distance] += n
            impact = impacts[first]
            impact["exposed"] += n
            if distance <= limit and (second is None or second > limit):
                impact["newly_outside"] += n
            if second is None:
                impact["lost_assignment"] += n
            if first == outage:
                totals["exposed"] += n
                totals["lost_assignment" if backup is None else "switched"] += n
                if distance <= limit and (second is None or second > limit):
                    totals["newly_outside"] += n
                changes[backup] += n
                first, distance = backup, second
        if first is None:
            totals["unassigned"] += n
            continue
        if catalog[first][2] != state:
            totals["interstate"] += n
        after[distance] += n
        totals["within" if distance <= limit else "beyond"] += n
    require(totals["origins"], "no populated origins in area")
    require(totals["residents"] == totals["within"] + totals["beyond"] + totals["unassigned"]
            and totals["exposed"] == totals["switched"] + totals["lost_assignment"], "flow imbalance")

    def marker(j):
        if j is None:
            return dict(id=None, name=None, state=None)
        return dict(id=catalog[j][0], name=catalog[j][1], state=catalog[j][2])

    ranked = sorted(impacts, key=lambda j: (-impacts[j]["newly_outside"], -impacts[j]["exposed"], catalog[j][0]))
    if comparison is not None:
        require(sum(overlap.values()) == totals["residents"], "comparison imbalance")
        totals["intact_places_comparison" if places else "intact_cemetery_comparison"] = overlap
    if singles is not None:
        shared = [j for j in ranked if impacts[j]["shared"]]
        shared.sort(key=lambda j: (-impacts[j]["shared"], catalog[j][0]))
        totals["shared_exposure"] = dict(groups=len(shared), additional=impacts[outage]["shared"] if outage is not None else None,
            top=[dict(marker(j), additional=impacts[j]["shared"], newly_outside=impacts[j]["newly_outside"])
                 for j in shared[:20]])
    return dict(totals, area=area, miles=miles, same_state=local, before=_distribution(before),
                after=_distribution(after), removed=marker(outage) if outage is not None else None,
                alternatives=[dict(marker(j), residents=n) for j, n in changes.most_common()],
                single_removals=[dict(marker(j), exposed=impacts[j]["exposed"],
                                      newly_outside=impacts[j]["newly_outside"],
                                      lost_assignment=impacts[j]["lost_assignment"]) for j in ranked[:20]])


def _removal(catalog, role, remove):
    if remove is None:
        return None
    outage = next((i for i, row in enumerate(catalog) if row[0] == remove), None)
    require(outage is not None, "unknown marker")
    row = catalog[outage]
    eligible = row[0].startswith("nsd:") if role == USGS else (
        row[0].startswith("osm:") and role in row[4] and not row[7])
    if role in PLACES:
        eligible = row[0].startswith("ov:") and _place_target(row[4], row[7], role)
    require(row[3] and eligible, "ineligible marker for role")
    if role == "ov_cluster":
        anchor = next((i for i, entry in enumerate(catalog) if entry[0] == row[13]), None)
        require(anchor is not None, "missing cluster anchor")
        return anchor
    return outage


def scenario(directory, pin, role, level="BG", *, remove=None, **scope):
    area = Scope(**scope).area
    data = net.read(directory, pin)
    meta = data["meta"]
    require(meta.get("access", {}).get("schema") == 1 and level in LEVELS and role in SCENARIOS
            and role in meta["access"]["eligible"],
            "unknown access edition or scenario")
    population_meta = meta["provenance"]["population"]
    require(all(population_meta["files"][k]["sha256"] == v for k, (_, v) in FILES.items())
            and population_meta["verification"] == "P", "unrecognized population source")
    catalog = net._unpack(data["catalog"])
    outage = _removal(catalog, role, remove)
    group = data["access"][level]
    points, pairs = net._unpack(group["points"]), net._unpack(group[role])
    require(len(area) <= 5 or len(area) == (11 if level == "TR" else 12), "wrong origin resolution")
    comparison = None
    if role in ("cemetery", USGS):
        comparison = Comparison(*(pairs if k == role else net._unpack(group[k]) for k in ("cemetery", USGS)))
    if role in PLACES:
        comparison = Comparison(net._unpack(group[PLACES[role]]), pairs, places=True,
                                singles=net._unpack(group["ov_funeral"]) if role == "ov_cluster" else None)
    stats = simulate(points, pairs, catalog, outage=outage, comparison=comparison, **scope)
    if role in PLACES:
        stats.update(places=meta["provenance"]["places"], compared_to=PLACES[role])
        if role == "ov_cluster" and outage is not None:
            stats["removed_members"] = [r[0] for r in catalog if len(r) > 13 and r[13] == catalog[outage][0]]
    if role == "funeral_home":
        controls = net._unpack(data["counties"])
        by_id = {r[0]: r[3] for r in catalog if r[0].startswith("osm:")}
        for marker in stats["single_removals"] + ([stats["removed"]] if outage is not None else []):
            fips = by_id[marker["id"]]
            county = controls[fips]
            marker["destination_context_2023"] = dict(county_fips=fips, name=county["name"],
                cbp_812210=county["county_employers"]["812210"], mapped_home_markers=county["mapped"]["funeral_home"])
    return dict(stats, role=role, level=level, index_sha256=pin, rights=meta["rights"], limits=LIMIT,
                eligible=meta["access"]["eligible"][role], census="2020 · 4.19 · provisional")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    download = commands.add_parser("capture")
    download.add_argument("directory", type=Path)
    create = commands.add_parser("build")
    create.add_argument("root", type=Path)
    create.add_argument("mapping", type=Path)
    create.add_argument("pin")
    create.add_argument("directory", type=Path)
    run = commands.add_parser("scenario")
    run.add_argument("directory", type=Path)
    run.add_argument("pin")
    run.add_argument("role", choices=SCENARIOS)
    run.add_argument("--level", choices=LEVELS, default="BG")
    run.add_argument("--area", default="US", help="US, postal abbreviation, 2020 county FIPS or origin GEOID")
    run.add_argument("--miles", type=float, default=10)
    run.add_argument("--same-state", action="store_true")
    run.add_argument("--remove", help="Exclude this eligible observation ID")
    args = parser.parse_args()
    try:
        if args.command == "capture":
            result = capture(args.directory)
        elif args.command == "build":
            result = build(args.root, args.mapping, args.pin, args.directory)
        else:
            result = scenario(args.directory, args.pin, args.role, args.level, area=args.area,
                              miles=args.miles, local=args.same_state, remove=args.remove)
        sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, OSError, KeyError, TypeError, IndexError, ImportError) as exc:
        parser.error(f"access verification failed ({type(exc).__name__})")
