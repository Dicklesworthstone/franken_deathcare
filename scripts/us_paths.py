#!/usr/bin/env python3
"""Geographic alternatives for two successive services in the research atlas. See US_ATLAS.md."""
import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_workforce as labor
from us_workforce import net, site, require
from us_weather import lab, demo

STARTS = ("ov_funeral", "ov_extended")
ENDS = ("ov_explicit", "ov_cremation", "crematorium", "cemetery", lab.USGS, "ov_cemetery")
CLASSES = ("no_home", "no_end", "both_single", "home_single", "end_single", "both_backed")
METHOD = dict(schema=1, starts=list(STARTS), ends=list(ENDS), name_cue="cremat",
              limits="Two independent straight-line limits. Nearest feasible provider, then nearest endpoint. "
                     "A marker is not proof of operation, a referral, a route or available capacity.")


def _eligible(r, role):
    if not r[3] or not r[5]:
        return False
    kind = r[0].split(":")[0]
    if role == lab.USGS:
        return kind == "nsd"
    if role == "ov_explicit":
        return _eligible(r, "ov_cremation") and METHOD["name_cue"] in (r[1] or "").lower()
    if role in lab.PLACES:
        return kind == "ov" and lab._place_target(r[4], r[7], role)
    return kind == "osm" and not r[7] and role in r[4]


def _links(catalog, homes, targets):
    """Return the nearest two endpoints per provider, nationally and within its state."""
    vectors = lab._vectors([catalog[j][5] for j in homes])
    locations = dict(zip(targets, lab._vectors([catalog[j][5] for j in targets]), strict=True))
    names = {j: {"id": catalog[j][0]} for j in targets}
    links = lab._pairs(vectors, locations, targets, names)
    states, groups = defaultdict(list), defaultdict(list)
    for i, j in enumerate(homes):
        states[catalog[j][2]].append(i)
    for j in targets:
        groups[catalog[j][2]].append(j)
    for state, indices in states.items():
        local = lab._pairs(vectors[indices], locations, groups[state], names)
        for i, pair in zip(indices, local, strict=True):
            links[i].extend(pair)
    return links


def _attach(data):
    catalog = net._unpack(data["catalog"])
    counts = data["meta"]["access"]["eligible"]
    homes = [j for j, r in enumerate(catalog) if _eligible(r, "ov_extended")]
    starts = [[j, _eligible(catalog[j], "ov_funeral")] for j in homes]
    require(len(homes) == counts["ov_extended"] and sum(v for _, v in starts) == counts["ov_funeral"],
            "provider inventory differs")
    data["paths"] = {"homes": net._pack(starts)}
    for role in ENDS:
        targets = [j for j, r in enumerate(catalog) if _eligible(r, role)]
        expected = 591 if role == "ov_explicit" else counts[role]
        require(len(targets) == expected and set(homes).isdisjoint(targets), "endpoint inventory differs")
        data["paths"][role] = net._pack(_links(catalog, homes, targets))
    data["meta"]["paths"] = METHOD
    return (HERE/"us_paths.html").read_bytes()


def build_layers(root, mapping, places, output, supplement=None):
    """Compose the path experiment with an optional downstream atlas layer."""
    def enrich(data):
        fragment = _attach(data)
        return fragment + (supplement(data) if supplement else b"")
    return labor.build(root, *mapping, *places, output, supplement=enrich)


def build(root, mapping, map_pin, folder, pin, output):
    return build_layers(root, (mapping, map_pin), (folder, pin), output)


def _read(folder, pin):
    data = labor._read(folder, pin)
    require(data["meta"].get("paths") == METHOD and set(data.get("paths", {})) == {"homes", *ENDS},
            "wrong paths edition")
    return data


@dataclass(frozen=True)
class Rule:
    end: str = ENDS[0]
    start: str = "ov_funeral"
    level: str = "BG"
    area: str = "US"
    first: float = 10
    second: float = 25
    local: bool = False

    def __post_init__(self):
        require(self.end in ENDS and self.start in STARTS and self.level in lab.LEVELS, "invalid inventory")
        require(all(type(x) in (int, float) and 0 < x <= 500 for x in (self.first, self.second)), "invalid limit")
        require(isinstance(self.local, bool), "invalid border policy")


def _viable(homes, links, rule):
    off = 4 if rule.local else 0
    cutoff = rule.second * net.MILE_METRES
    options = {}
    for (j, strict), row in zip(homes, links, strict=True):
        if not strict and rule.start == "ov_funeral":
            continue
        first, d, backup, alt = row[off:off+4]
        choices = [(k, m) for k, m in ((first, d), (backup, alt)) if k is not None and m <= cutoff]
        if choices:
            options[j] = choices
    return options


def _choose(providers, options):
    """Nearest viable provider, next provider, and first path avoiding the primary endpoint."""
    if not providers:
        return None, None, None
    def route(item, number=0):
        j, distance = item
        return (j, distance, *options[j][number])
    primary = route(providers[0])
    second = route(providers[1]) if len(providers) > 1 else None
    for item in providers:
        for idx, (end, _) in enumerate(options[item[0]]):
            if end != primary[2]:
                return primary, second, route(item, idx)
    return primary, second, None


def _alternatives(catalog, points, active, options, rule):
    """Expand the exact neighbor search until both witnesses are found or the radius is exhausted."""
    from scipy.spatial import cKDTree
    origins, providers = defaultdict(list), defaultdict(list)
    for i in active:
        origins[site.STATES[points[i][0][:2]] if rule.local else "US"].append(i)
    for j in options:
        providers[catalog[j][2] if rule.local else "US"].append(j)
    cutoff = rule.first * net.MILE_METRES
    result = {}
    for state, indices in origins.items():
        ids = providers[state]
        if not ids:
            continue
        coords = lab._vectors([catalog[j][5] for j in ids])
        tree = cKDTree(coords)
        centers = lab._vectors([points[i][2:] for i in indices])
        pending = list(range(len(indices)))
        k = 4
        while pending:
            remaining = []
            batch = max(1, 250000 // k)
            for start in range(0, len(pending), batch):
                group = pending[start:start+batch]
                dist, neighbors = tree.query(centers[group], k=k, distance_upper_bound=(cutoff+1)/net.EARTH_METRES)
                for row, ds, ns in zip(group, dist, neighbors, strict=True):
                    # A final finite neighbor is a sentinel. Resolve ties before accepting an order.
                    more = math.isfinite(ds[-1])
                    if more and ds[-1] <= ds[-2]+1e-12:
                        remaining.append(row)
                        continue
                    choices = []
                    for pos in ns[:-1]:
                        if pos == len(ids):
                            break
                        chord = math.dist(centers[row], coords[pos])
                        m = 2 * net.EARTH_METRES * math.asin(min(1.0, chord/2))
                        if round(m) <= cutoff:
                            j = ids[pos]
                            choices.append((round(m, 6), catalog[j][0], j, round(m)))
                    ordered = [(j, d) for _, _, j, d in sorted(choices)]
                    paths = _choose(ordered, options)
                    if more and (paths[1] is None or paths[2] is None):
                        remaining.append(row)
                    elif paths[0]:
                        result[indices[row]] = paths
            pending = remaining
            k = min(len(ids)+1, k*4)
    return result


def _describe(catalog, path):
    if not path:
        return None
    return [dict(id=catalog[j][0], name=catalog[j][1], state=catalog[j][2], metres=d)
            for j, d in (path[:2], path[2:])]


def _ranking(catalog, assigned, lost):
    order = sorted(assigned, key=lambda j: (-lost[j], -assigned[j], catalog[j][0]))
    return [dict(id=catalog[j][0], name=catalog[j][1], state=catalog[j][2], county=catalog[j][3],
                 assigned=assigned[j], lost=lost[j], rerouted=assigned[j]-lost[j]) for j in order[:30]]


def _classify(paths, nearby):
    base, home, end = paths
    if base is None:
        return "no_end" if nearby else "no_home"
    return CLASSES[2 + 2*int(home is not None) + int(end is not None)]


def _dependencies(paths):
    """Return exactly those single marker losses that eliminate every path."""
    base, home, end = paths
    if base is None:
        return set()
    return {j for j, backup in ((base[0], home), (base[2], end)) if backup is None}


def _compare(points, selected, active, left, right, excluded):
    """Paired, resident-weighted sensitivity. Keep alternatives in separate inventories."""
    nearby = set(active)
    matrix = {k: dict.fromkeys(CLASSES, 0) for k in CLASSES}
    keys = ("neither", "left_only", "right_only", "both", "different_provider", "same_dependency",
            "lost_left_only", "lost_right_only", "lost_both")
    counties = defaultdict(lambda: dict.fromkeys(keys, 0))
    empty = (None, None, None)
    for i, county in selected.items():
        a, b = left.get(i, empty), right.get(i, empty)
        n = points[i][1]
        matrix[_classify(a, i in nearby)][_classify(b, i in nearby)] += n
        row = counties[county]
        row[keys[int(bool(a[0])) + 2*int(bool(b[0]))]] += n
        if a[0] and b[0] and a[0][0] != b[0][0]:
            row["different_provider"] += n
        x, y = _dependencies(a), _dependencies(b)
        if x & y:
            row["same_dependency"] += n
        if excluded in x or excluded in y:
            loss = "lost_both" if excluded in x and excluded in y else (
                "lost_left_only" if excluded in x else "lost_right_only")
            row[loss] += n
    totals = {k: sum(c[k] for c in counties.values()) for k in keys}
    return dict(transitions=matrix, totals=totals, counties=dict(counties))


def analyze(data, rule, remove=None, origin=None, *, compare_end=None):
    profiles = data["demography"]["profiles"]
    require(rule.area in profiles or rule.area in site.US | {"US"}, "unknown area")
    require(compare_end is None or (compare_end in ENDS and compare_end != rule.end),
            "choose a different endpoint inventory")
    catalog = net._unpack(data["catalog"])
    graph = data["access"][rule.level]
    points, pairs = net._unpack(graph["points"]), net._unpack(graph[rule.start])
    homes = net._unpack(data["paths"]["homes"])
    links = net._unpack(data["paths"][rule.end])
    options = _viable(homes, links, rule)
    excluded = None
    if remove is not None:
        excluded = next((j for j, r in enumerate(catalog) if r[0] == remove), None)
        require(excluded is not None and any(_eligible(catalog[excluded], k) for k in (rule.start, rule.end)),
                "ineligible removal")
    bridge = data["demography"]["ct"][rule.level]
    selected, active, population = {}, [], Counter()
    off = 4 if rule.local else 0
    for i, (p, pair) in enumerate(zip(points, pairs, strict=True)):
        code, n = p[:2]
        county = bridge.get(code, code[:5])
        if rule.area not in ("US", site.STATES[code[:2]], county):
            continue
        selected[i] = county
        population[county] += n
        nearest, metres = pair[off:off+2]
        if nearest is not None and metres <= rule.first * net.MILE_METRES:
            active.append(i)
    require(population and (origin is None or any(points[i][0] == origin for i in selected)), "unknown origin")
    routes = _alternatives(catalog, points, active, options, rule)
    totals = Counter(residents=population.total(), covered=0, bypass=0, interstate=0, exposed=0, rerouted=0,
                     lost=0, changed_home=0, changed_end=0)
    buckets = dict.fromkeys(CLASSES, 0)
    assigned, lost, risk, newly, missing = (Counter() for _ in range(5))
    homes_used, ends_used = Counter(), Counter()
    detail = None
    for i, county in selected.items():
        code, n = points[i][:2]
        j, d = pairs[i][off:off+2]
        base, home, end = routes.get(i, (None, None, None))
        after = base
        if base:
            key = _classify((base, home, end), True)
            first, last = base[0], base[2]
            totals["covered"] += n
            totals["bypass"] += n * (first != j)
            state = site.STATES[code[:2]]
            totals["interstate"] += n * (catalog[first][2] != state or catalog[last][2] != state)
            homes_used[first] += n
            ends_used[last] += n
            if not home or not end:
                risk[county] += n
            for marker, fallback in ((first, home), (last, end)):
                assigned[marker] += n
                if fallback is None:
                    lost[marker] += n
                if marker == excluded:
                    after = fallback
                    totals["exposed"] += n
                    if fallback is None:
                        totals["lost"] += n
                        newly[county] += n
                    else:
                        require(excluded not in (fallback[0], fallback[2]), "failed marker reused")
                        totals["rerouted"] += n
                        totals["changed_home"] += n * (first != after[0])
                        totals["changed_end"] += n * (last != after[2])
        else:
            key = "no_home" if j is None or d > rule.first*net.MILE_METRES else "no_end"
            missing[county] += n
        buckets[key] += n
        if code == origin:
            detail = dict(code=code, residents=n, county=county, category=key,
                          closest_home=catalog[j][0] if j is not None else None, closest_metres=d,
                          intact=_describe(catalog, base), replace_home=_describe(catalog, home),
                          replace_end=_describe(catalog, end), after=_describe(catalog, after))
    totals.update(after=totals["covered"]-totals["lost"], at_risk=risk.total())
    require(sum(buckets.values()) == totals["residents"] == missing.total()+totals["covered"]
            and homes_used.total() == ends_used.total() == totals["covered"] == risk.total()+buckets["both_backed"]
            and totals["exposed"] == totals["rerouted"]+totals["lost"] == assigned[excluded]
            and totals["lost"] == newly.total() == lost[excluded], "unbalanced path totals")
    deaths = {k: h[-1]["deaths"] for k, h in profiles.items()}
    comparison = None
    if compare_end:
        extra = _viable(homes, net._unpack(data["paths"][compare_end]), rule)
        alternate = _alternatives(catalog, points, active, extra, rule)
        comparison = _compare(points, selected, active, routes, alternate, excluded)
        comparison.update(left=rule.end, right=compare_end)
        paired = comparison["totals"]
        require({k: sum(v.values()) for k, v in comparison["transitions"].items()} == buckets
                and paired["both"]+paired["left_only"] == totals["covered"]
                and paired["lost_both"]+paired["lost_left_only"] == totals["lost"], "unbalanced comparison")
    return dict(settings=vars(rule), remove=remove, totals=totals, classes=buckets, origin=detail, comparison=comparison,
                homes=_ranking(catalog, homes_used, lost), ends=_ranking(catalog, ends_used, lost),
                counties={k: dict(residents=n, missing=missing[k], at_risk=risk[k], lost=newly[k])
                          for k, n in population.items()},
                deaths_2025={key: demo._exposure(group, population, deaths)
                             for key, group in (("missing", missing), ("at_risk", risk), ("lost", newly))})


def _main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("build")
    for arg in ("root", "mapping", "map_pin", "places", "places_pin", "directory"):
        create.add_argument(arg, type=str if arg.endswith("_pin") else Path)
    model = commands.add_parser("analyze")
    model.add_argument("directory", type=Path)
    model.add_argument("pin")
    model.add_argument("--start", choices=STARTS, default=STARTS[0])
    model.add_argument("--end", choices=ENDS, default=ENDS[0])
    model.add_argument("--compare-end", choices=ENDS, help="compare a second inventory at exactly the same origins")
    model.add_argument("--level", choices=lab.LEVELS, default="BG")
    model.add_argument("--area", default="US")
    model.add_argument("--first", type=float, default=10)
    model.add_argument("--second", type=float, default=25)
    model.add_argument("--same-state", action="store_true")
    model.add_argument("--remove")
    model.add_argument("--origin")
    args = parser.parse_args()
    try:
        if args.command == "build":
            result = build(args.root, args.mapping, args.map_pin, args.places, args.places_pin, args.directory)
        else:
            data = _read(args.directory, args.pin)
            rule = Rule(args.end, args.start, args.level, args.area, args.first, args.second, args.same_state)
            result = analyze(data, rule, args.remove, args.origin, compare_end=args.compare_end)
            result.update(network_sha256=args.pin, rights=data["meta"]["rights"], method=METHOD,
                          places=data["meta"]["provenance"]["places"]["terms"])
        sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, OSError, KeyError, TypeError, IndexError, ImportError, EOFError) as exc:
        parser.error(f"path verification failed ({type(exc).__name__})")


if __name__ == "__main__":
    _main()
