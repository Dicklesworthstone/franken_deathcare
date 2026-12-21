#!/usr/bin/env python3
"""US road access and sensitivity analysis. See US_ATLAS.md for the guide and edition pins."""
import argparse
from collections import Counter
from dataclasses import dataclass
from hmac import compare_digest
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_paths as paths
import us_road_graph as graph
from us_paths import demo, lab, net, require, site

ROLES = ("ov_funeral", "ov_extended", "funeral_home", *paths.ENDS)
CAPS = (1000, 250)
METHOD = dict(schema=1, roles=list(ROLES), connectors_m=list(CAPS), direction="center to marker",
              sphere_metres=net.EARTH_METRES, connector="nearest eligible arc, then way ID then segment order",
              route="two distinct observation IDs, shortest distance including both approaches, then ID",
              precision="micrometre costs on minor arcs, rounded to metres for reporting and inclusive limits",
              limitations="Static map screen. Approaches can cross barriers. Missing connections stay unresolved. "
                          "No ferries, turn restrictions, speed, operating status, capacity or driving guidance.")


def binding(data):
    """Bind every positional join and the straight-line baselines, independent of UI packaging."""
    provenance = data["meta"]["provenance"]
    source = graph._source()
    require(all(provenance["map_source"][k] == source[k] for k in ("url", "sha256", "bytes", "registry_sha256"))
            and data["meta"]["rights"] == graph.osm.RIGHTS, "road and observation maps differ")
    return dict(inputs=provenance["inputs"], places=provenance["places"]["index_sha256"],
                population=provenance["population"]["files"], catalog=site.digest(data["catalog"].encode("ascii")),
                origins={level: {k: site.digest(data["access"][level][k].encode("ascii"))
                                 for k in ("points", *ROLES) if k != "ov_explicit"} for level in lab.LEVELS})


def _pairs(group, cap):
    require(cap in CAPS, "invalid connector")
    rows = net._unpack(group["nearest"])
    if cap == CAPS[1]:
        previous = -1
        for i, *pair in net._unpack(group["tight"]):
            require(type(i) is int and previous < i < len(rows) and len(pair) == 4 and rows[i] != pair,
                    "invalid connector delta")
            rows[i] = pair
            previous = i
    return rows


def _straight(data, level, role):
    block = data["roads"][role][level]["direct"] if role == "ov_explicit" else data["access"][level][role]
    return net._unpack(block)


def _attachable(link, cap):
    return link is not None and link[0] <= cap*1000


@dataclass(frozen=True)
class Rule:
    role: str = "ov_funeral"
    level: str = "BG"
    area: str = "US"
    miles: float = 10
    cap: int = CAPS[0]
    year: int = 2025

    def __post_init__(self):
        require(self.role in ROLES and self.level in lab.LEVELS, "unknown inventory or resolution")
        require(type(self.cap) is int and self.cap in CAPS and type(self.year) is int and self.year in demo.YEARS,
                "invalid connector or year")
        require(type(self.miles) in (float, int) and 0 < self.miles <= 500, "invalid distance")

    @property
    def metres(self):
        return self.miles*net.MILE_METRES


CLASSES = ("within", "detour", "far", "no_origin", "isolated", "direction")
DETOURS = ("detour_same", "detour_backup", "detour_unattached", "detour_separate", "detour_other")
METRICS = ("residents", "centers", "direct", "routed", "changed", "changed_within", "cross_state",
           "uncertain_inside", "exposed", "exposed_direct", "exposed_both", "affected", "lost",
           "retained", "lost_direct", "lost_both", "lost_road_only", "lost_direct_only", *CLASSES, *DETOURS)
SWEEP = (1, 5, 10, 15, 25, 50)


def _class(inside, attached, distance, limit, same_component):
    if not attached:
        require(distance is None, "unattached origin has route")
        return "no_origin"
    if distance is None:
        return "direction" if same_component else "isolated"
    require(same_component, "route across disconnected components")
    if distance <= limit:
        require(inside, "road closer than direct threshold")
        return "within"
    return "detour" if inside else "far"


def _detour(road, direct, origin_link, target_link, cap):
    """Which evidence about the nearest direct marker survives the road test?"""
    if not _attachable(target_link, cap):
        return "detour_unattached"
    if origin_link[4] != target_link[4]:
        return "detour_separate"
    if direct == road[0]:
        return "detour_same"
    if direct == road[2]:
        return "detour_backup"
    # A shared weak component cannot prove directed reachability to this
    # specific marker. The two retained choices have already gone elsewhere.
    return "detour_other"


def _connector(row):
    if row is None:
        return None
    mm, way, kind, bits, group = row
    return dict(metres=mm/1000, way=way, road_class=graph.KINDS[kind], component=group,
                direction=("forward", "reverse", "both")[bits-1])


def _marker(catalog, links, j, distance):
    if j is None:
        return None
    row = catalog[j]
    return dict(id=row[0], name=row[1], state=row[2], county=row[3], location=row[5],
                metres=distance, approach=_connector(links[j]))


def _histogram(values):
    """Resident-weighted distances on origins with a known road route."""
    total = sum(values.values())
    if not total:
        return dict(p50_m=None, p90_m=None, p99_m=None, mean_m=None)
    result = dict(mean_m=round(sum(k*n for k, n in values.items())/total, 3))
    n = 0
    for distance, weight in sorted(values.items()):
        n += weight
        for p in (50, 90, 99):
            if n*100 >= total*p:
                result.setdefault(f"p{p}_m", distance)
    return result


@dataclass(frozen=True)
class Origins:
    points: list
    approaches: list
    direct: list
    components: dict
    bridge: dict
    markers: list


def _account(rule, catalog, origins, roads, excluded, origin):
    limit = rule.metres
    counties, markers, extra, distances = {}, {}, Counter(), Counter()
    detail = None
    rows = zip(origins.points, origins.approaches, origins.direct, roads, strict=True)
    for i, (point, approach, air, road) in enumerate(rows):
        code, n = point[:2]
        state = site.STATES[code[:2]]
        county = origins.bridge.get(code, code[:5])
        if rule.area not in ("US", state, county):
            continue
        if county not in counties:
            counties[county] = dict.fromkeys(METRICS, 0)
        row = counties[county]
        row["residents"] += n
        row["centers"] += 1
        j, d, other, alternative = road
        a, m = air[:2]
        inside = m <= limit
        only_direct = inside and air[3] > limit
        if inside:
            row["direct"] += n
        if only_direct:
            row["exposed_direct"] += n
        shared = approach is not None and approach[4] in origins.components
        key = _class(inside, _attachable(approach, rule.cap), d, limit, shared)
        row[key] += n
        if key == "detour":
            row[_detour(road, a, approach, origins.markers[a], rule.cap)] += n
        # Every in-range road option is also within the direct radius. Thus a
        # sole direct option either accounts for both losses or was already
        # out of reach by road before the removal.
        if only_direct:
            if key == "within":
                require(j == a and (alternative is None or alternative > limit), "impossible road alternative")
                row["exposed_both"] += n
            if excluded == a:
                row["lost_direct"] += n
                row["lost_both" if key == "within" else "lost_direct_only"] += n
        if j is not None:
            require(d >= m, "road shorter than straight-line lower bound")
            row["routed"] += n
            distances[d] += n
            extra[d-m] += n
            if a != j:
                row["changed"] += n
            if state != catalog[j][2]:
                row["cross_state"] += n
            if j not in markers:
                markers[j] = dict(assigned=0, within=0, lost=0)
            markers[j]["assigned"] += n
            if j == excluded:
                row["affected"] += n
            if key == "within":
                if a != j:
                    row["changed_within"] += n
                markers[j]["within"] += n
                if alternative is None or alternative > limit:
                    row["exposed"] += n
                    markers[j]["lost"] += n
                    if j == excluded:
                        row["lost"] += n
                        if not only_direct:
                            row["lost_road_only"] += n
                elif j == excluded:
                    row["retained"] += n
        elif inside:
            row["uncertain_inside"] += n
        if code == origin:
            detail = (i, county, key)
    require(counties and (origin is None or detail is not None), "unknown area or origin")
    totals = {k: sum(row[k] for row in counties.values()) for k in METRICS}
    require(sum(totals[k] for k in CLASSES) == totals["residents"]
            and sum(totals[k] for k in DETOURS) == totals["detour"]
            and totals["within"]+totals["detour"]+totals["uncertain_inside"] == totals["direct"]
            and totals["routed"] == totals["within"]+totals["detour"]+totals["far"]
            and totals["lost_both"]+totals["lost_road_only"] == totals["lost"]
            and totals["lost_both"]+totals["lost_direct_only"] == totals["lost_direct"]
            and totals["exposed_both"] <= min(totals["exposed"], totals["exposed_direct"])
            and sum(m["lost"] for m in markers.values()) == totals["exposed"], "unbalanced road reach")
    return totals, counties, markers, extra, distances, detail


def _sensitivity(origins, wide, tight, counties, limit):
    """Pair centers, assigning an origin failure first if both approaches exceed 250 m."""
    fields = ("within_1000", "within_250", "lost_origin", "lost_destination", "changed", "changed_within")
    areas = {k: dict.fromkeys(fields, 0) for k in counties}
    for p, approach, a, b in zip(origins.points, origins.approaches, wide, tight, strict=True):
        county = origins.bridge.get(p[0], p[0][:5])
        if county not in areas:
            continue
        row, n = areas[county], p[1]
        covers = a[0] is not None and a[1] <= limit
        retains = b[0] is not None and b[1] <= limit
        if covers:
            row["within_1000"] += n
        if retains:
            require(covers, "tighter cap created coverage")
            row["within_250"] += n
        elif covers:
            row["lost_destination" if _attachable(approach, CAPS[1]) else "lost_origin"] += n
        if b[0] is not None and a[0] != b[0]:
            row["changed"] += n
            if retains:
                row["changed_within"] += n
    result = {key: sum(r[key] for r in areas.values()) for key in fields}
    require(result["within_1000"] == result["within_250"]+result["lost_origin"]+result["lost_destination"],
            "unbalanced approach losses")
    return dict(totals=result, counties=areas)


def analyze(data, rule, remove=None, origin=None):
    """Hold origin, inventory and geographic scope fixed when measuring road access."""
    profiles = data["demography"]["profiles"]
    require(rule.area in profiles or rule.area in site.US | {"US"}, "unknown area")
    catalog = net._unpack(data["catalog"])
    links = data["roads"]["connections"]
    origin_links = net._unpack(links[rule.level])
    marker_links = net._unpack(links["markers"])
    excluded = None
    if remove is not None:
        excluded = next((j for j, r in enumerate(catalog) if r[0] == remove), None)
        require(excluded is not None and paths._eligible(catalog[excluded], rule.role), "ineligible removal")
    block = data["roads"][rule.role][rule.level]
    components = dict(net._unpack(data["roads"][rule.role]["components"][str(rule.cap)]))
    points = net._unpack(data["access"][rule.level]["points"])
    direct = _straight(data, rule.level, rule.role)
    wide, tight = (_pairs(block, cap) for cap in CAPS)
    roads = wide if rule.cap == CAPS[0] else tight
    bridge = data["demography"]["ct"][rule.level]
    origins = Origins(points, origin_links, direct, components, bridge, marker_links)
    totals, counties, markers, extra, distances, picked = _account(rule, catalog, origins, roads, excluded, origin)
    sensitivity = _sensitivity(origins, wide, tight, counties, rule.metres)
    require(sensitivity["totals"][f"within_{rule.cap}"] == totals["within"], "inconsistent approach coverage")
    populations = {k: row["residents"] for k, row in counties.items()}
    deaths = {k: profiles[k][demo.YEARS.index(rule.year)]["deaths"] for k in populations}
    exposure = {key: demo._exposure({k: row[key] for k, row in counties.items()}, populations, deaths)
                for key in ("detour", "uncertain_inside", "within", "exposed", "exposed_direct", "exposed_both",
                            "lost", "lost_road_only", "lost_both", "lost_direct_only")}
    ranked = sorted(markers, key=lambda j: (-markers[j]["lost"], -markers[j]["within"], catalog[j][0]))
    losses = [dict(id=catalog[j][0], name=catalog[j][1], county=catalog[j][3], **markers[j])
              for j in ranked[:30]]
    losses_by_area = sorted(counties, key=lambda k: (-counties[k]["detour"], -counties[k]["uncertain_inside"], k))
    examples = net._unpack(block["examples"])
    scores = []
    detail = None
    for i, p in enumerate(points):
        if p[0] in examples and bridge.get(p[0], p[0][:5]) in counties:
            if roads[i][0] is not None and roads[i][0] == wide[i][0]:
                scores.append((-(roads[i][1]-direct[i][1])*p[1], p[0]))
    examples_in_scope = [code for _, code in sorted(scores)]
    if picked is not None:
        i, county, key = picked
        code, population, lat, lon = points[i]
        straight, road = direct[i], roads[i]

        def marker(pair, offset=0):
            return _marker(catalog, marker_links, *pair[offset:offset+2])

        detail = dict(code=code, county=county, residents=population, center=[lat, lon],
                      approach=_connector(origin_links[i]), status=key,
                      direct=marker(straight), direct_backup=marker(straight, 2),
                      road=marker(road), backup=marker(road, 2),
                      trip_1000=marker(wide[i]), trip_250=marker(tight[i]),
                      extra_m=road[1]-straight[1] if road[0] is not None else None,
                      example=examples.get(code) if code in examples_in_scope else None)
        if key == "detour":
            detail["detour_evidence"] = _detour(road, straight[0], origin_links[i], marker_links[straight[0]], rule.cap)
        if _attachable(origin_links[i], rule.cap):
            group = origin_links[i][4]
            detail.update(component_vertices=net._unpack(links["sizes"])[group],
                          destinations_ignoring_directions=components.get(group, 0))
        if excluded is not None:
            detail.update(after=marker(road, 2 if road[0] == excluded else 0),
                          direct_after=marker(straight, 2 if straight[0] == excluded else 0))
    sweep = {str(m): sum(n for d, n in distances.items() if d <= m*net.MILE_METRES) for m in SWEEP}
    return dict(settings=vars(rule), remove=remove, totals=totals, counties=counties, exposure=exposure,
                approach_comparison=sensitivity,
                road_m=_histogram(distances), extra_m=_histogram(extra), within_by_miles=sweep,
                after_within=totals["within"]-totals["lost"], after_direct=totals["direct"]-totals["lost_direct"],
                top_losses=losses, top_counties=losses_by_area[:30], origin=detail, examples=examples_in_scope)


def _read_projection(folder, pin, data):
    graph.osm._lane(folder)
    index = site.decode(site.checked(folder / "index.json", pin))
    require(index["method"] == METHOD and index["rights"] == graph.osm.RIGHTS and index["policy"] == graph.POLICY
            and compare_digest(index["graph_sha256"], graph.CAPTURE)
            and index["graph_source"] == graph._source() and index["binding"] == binding(data)
            and set(index["files"]) == {"connections", *ROLES}, "incompatible road projection")
    parts = {key: site.decode(site.checked(folder / (key+".json"), sha))
             for key, sha in index["files"].items()}
    return index, parts


def _validate_links(rows, groups):
    for row in rows:
        if row is not None:
            gap, way, road_class, direction, group = row
            require(all(type(k) is int for k in row) and 0 <= gap <= CAPS[0]*1000 and way > 0
                    and 0 <= road_class < len(graph.LOCAL) and direction in (1, 2, 3) and 0 <= group < groups,
                    "invalid road attachment")


def _validate_rows(wide, tight, direct, links, targets, allowed):
    for first, second, air, link in zip(wide, tight, direct, links, strict=True):
        for i, pair in enumerate((first, second)):
            j, d, other, cost = pair
            cap = CAPS[i]
            require((j is None) == (d is None) and (other is None) == (cost is None), "incomplete road choice")
            if j is None:
                require(other is None, "orphan road backup")
                continue
            require(_attachable(link, cap) and j in allowed and _attachable(targets[j], cap) and link[4] == targets[j][4]
                    and type(d) is int and d >= air[1], "invalid road choice")
            if other is not None:
                require(other in allowed and j != other and _attachable(targets[other], cap)
                        and link[4] == targets[other][4] and type(cost) is int and cost >= d and cost >= air[3],
                        "invalid road alternative")
        for long_cap, short_cap in ((first[1], second[1]), (first[3], second[3])):
            if short_cap is not None:
                require(long_cap is not None and short_cap >= long_cap, "tighter access improved distance")
        # Under restriction every old choice still eligible must stay in the same
        # relative order, ahead of any previously unreported alternatives.
        if _attachable(link, CAPS[1]):
            retained = [first[k:k+2] for k in (0, 2) if first[k] is not None and _attachable(targets[first[k]], CAPS[1])]
            require(all(pair == second[2*i:2*i+2] for i, pair in enumerate(retained)), "changed retained order")


def _attach(data, folder, pin):
    index, roads = _read_projection(folder, pin, data)
    data["roads"] = roads
    catalog = net._unpack(data["catalog"])
    links = roads["connections"]
    markers = net._unpack(links["markers"])
    require(len(markers) == len(catalog), "road inventory length")
    sizes = net._unpack(links["sizes"])
    require(len(sizes) == index["stats"]["components_with_locations"] and all(n > 0 for n in sizes),
            "invalid component sizes")
    _validate_links(markers, len(sizes))
    origin_links = {}
    for level in lab.LEVELS:
        origin_links[level] = net._unpack(links[level])
        _validate_links(origin_links[level], len(sizes))
        require(len(origin_links[level]) == len(net._unpack(data["access"][level]["points"])), "road origin length")
    eligible = data["meta"]["access"]["eligible"]
    for role in ROLES:
        allowed = {j for j, row in enumerate(catalog) if paths._eligible(row, role)}
        require(len(allowed) == (591 if role == "ov_explicit" else eligible[role]), "road target count")
        for cap in CAPS:
            counts = Counter(markers[j][4] for j in allowed if _attachable(markers[j], cap))
            require(counts.total() == index["stats"]["attached"][role][str(cap)] and
                    sorted(counts.items()) == [tuple(r) for r in net._unpack(roads[role]["components"][str(cap)])],
                    "attached inventory differs")
        for level in lab.LEVELS:
            block = roads[role][level]
            _validate_rows(_pairs(block, CAPS[0]), _pairs(block, CAPS[1]), _straight(data, level, role),
                           origin_links[level], markers, allowed)
    provenance = data["meta"]["provenance"]
    provenance["roads"] = dict(index, index_sha256=pin)
    provenance["uses"]["roads"] = ["routing", "geometry", "sensitivity", "rendering"]
    return (HERE/"us_roads.html").read_bytes()


def _verify_attachments(info, blocks):
    """Check the embedded copy against the same manifest as a standalone road projection."""
    manifest = {k: v for k, v in info.items() if k != "index_sha256"}
    require(compare_digest(site.digest(site.encoded(manifest)), info["index_sha256"]), "road manifest mismatch")
    require(set(blocks) == set(info["files"]) == {"connections", *ROLES}, "road inventory mismatch")
    for name, block in blocks.items():
        require(compare_digest(site.digest(site.encoded(block)), info["files"][name]), "road payload mismatch")


def _read(folder, pin):
    data = paths._read(folder, pin)
    info = data["meta"]["provenance"].get("roads", {})
    require(info.get("method") == METHOD and info["policy"] == graph.POLICY
            and compare_digest(info["graph_sha256"], graph.CAPTURE)
            and info["rights"] == graph.osm.RIGHTS and info["graph_source"] == graph._source()
            and info["binding"] == binding(data), "wrong road edition")
    _verify_attachments(info, data.get("roads", {}))
    return data


def build(root, mapping, places, output, evidence):
    """Enrich the complete atlas using a separately pinned projection in the same research lane."""
    directory, pin = evidence
    require(directory.parent == mapping[0].parent, "roads in a different research lane")
    result = paths.build_layers(root, mapping, places, output, lambda data: _attach(data, directory, pin))
    require((output/"index.html").stat().st_size <= 256*1024**2, "atlas exceeds reader limit")
    return dict(result, roads_sha256=pin)


def _main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("build")
    for name in ("root", "mapping", "map_pin", "places", "places_pin", "directory"):
        create.add_argument(name, type=str if name.endswith("_pin") else Path)
    create.add_argument("--evidence", nargs=2, metavar=("ROAD_PROJECTION", "SHA256"), required=True)
    run = commands.add_parser("analyze")
    run.add_argument("directory", type=Path)
    run.add_argument("pin")
    run.add_argument("role", choices=ROLES, nargs="?", default=ROLES[0])
    run.add_argument("--level", choices=lab.LEVELS, default="BG")
    run.add_argument("--area", default="US")
    run.add_argument("--miles", type=float, default=10)
    run.add_argument("--cap", type=int, choices=CAPS, default=CAPS[0], help="metres per approach")
    run.add_argument("--year", type=int, choices=demo.YEARS, default=demo.YEARS[-1])
    run.add_argument("--remove", help="test losing one observation ID")
    run.add_argument("--origin", help="inspect one populated Census GEOID in scope")
    args = parser.parse_args()
    try:
        if args.command == "build":
            folder, pin = args.evidence
            result = build(args.root, (args.mapping, args.map_pin), (args.places, args.places_pin),
                           args.directory, (Path(folder), pin))
        else:
            rule = Rule(args.role, args.level, args.area, args.miles, args.cap, args.year)
            data = _read(args.directory, args.pin)
            result = analyze(data, rule, args.remove, args.origin)
            source = data["meta"]["provenance"]
            result.update(network_sha256=args.pin, rights=data["meta"]["rights"], method=METHOD,
                          places=source["places"]["terms"], roads_sha256=source["roads"]["index_sha256"],
                          graph_sha256=source["roads"]["graph_sha256"])
        sys.stdout.buffer.write(site.encoded(result))
    except (OSError, ValueError, KeyError, TypeError, IndexError, ImportError, OverflowError, EOFError) as exc:
        parser.error(f"road access verification failed ({type(exc).__name__})")


if __name__ == "__main__":
    _main()
