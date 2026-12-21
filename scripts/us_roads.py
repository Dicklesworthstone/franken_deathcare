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

CAPTURE = "ce1c437071a7f5a998d25674c95affec988fc07d9e4feba2d4b026951b245e36"
CEMETERIES = frozenset(("cemetery", "usgs_cemetery"))
# Reuse direct network edges only. Never infer identity from a name, a nearby point or a chain of links.
CEMETERY_LINKS = dict(schema=1, pairs=152935, bits=["gnis", "inside"],
                      sha256="6df0eaa362859c9287a2915e5fe59b67e73216f4cd26e99d1463bc85c56243b0")
ROLES = ("ov_funeral", "ov_extended", "funeral_home", *paths.ENDS)
FAMILIES = (ROLES[:3], ROLES[3:6], ROLES[6:])
CAPS = (1000, 250)
ENTRIES = ("nearest", "no-service")
DIRECTIONS = {graph.FORWARD: "forward", graph.REVERSE: "reverse", graph.BOTH: "both"}
METHOD = dict(schema=2, roles=list(ROLES), connectors_m=list(CAPS), direction="center to marker",
              sphere_metres=net.EARTH_METRES, connector="nearest eligible arc, then way ID then segment order",
              entry_test="Exclude service roads at the center only. Keep destination attachments and through travel.",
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


def _street_links(original, packed):
    """Only a center originally closest to a service road can move under this test."""
    service = graph.LOCAL.index("service")
    expected = [i for i, row in enumerate(original) if row is not None and row[2] == service]
    rows = original.copy()
    for i, (position, link) in zip(expected, net._unpack(packed), strict=True):
        require(type(position) is int and position == i and
                (link is None or (link[2] != service and link[0] >= original[i][0])), "invalid alternate approach")
        rows[i] = link
    return expected, rows


def _variants(block, cap, indices):
    nearest = _pairs(block, cap)
    streets = nearest.copy()
    for i, row in zip(indices, _pairs(block["streets"], cap), strict=True):
        streets[i] = row
    return nearest, streets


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
    entry: str = ENTRIES[0]

    def __post_init__(self):
        require(self.role in ROLES and self.level in lab.LEVELS, "unknown inventory or resolution")
        require(self.entry in ENTRIES, "invalid center entry")
        require(type(self.cap) is int and self.cap in CAPS and type(self.year) is int and self.year in demo.YEARS,
                "invalid connector or year")
        require(type(self.miles) in (float, int) and 0 < self.miles <= 500, "invalid distance")

    @property
    def metres(self):
        return self.miles*net.MILE_METRES


CLASSES = ("within", "detour", "far", "no_origin", "isolated", "direction")
DETOURS = ("detour_same", "detour_backup", "detour_unattached", "detour_separate", "detour_other")
NO_BACKUP = ("beyond", "isolated", "direction")
METRICS = ("residents", "centers", "direct", "routed", "changed", "changed_within", "cross_state",
           "uncertain_inside", "exposed", "exposed_direct", "exposed_both", "affected", "lost",
           "retained", "lost_direct", "lost_both", "lost_road_only", "lost_direct_only", *CLASSES, *DETOURS,
           *("exposed_"+k for k in NO_BACKUP), *("lost_"+k for k in NO_BACKUP))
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


def _backup_gap(alternative, component_count, limit):
    """The first listing is in range. A missing second path need not imply a long trip."""
    require(component_count >= 1, "missing primary component")
    if alternative is None:
        return "isolated" if component_count == 1 else "direction"
    require(component_count >= 2, "backup outside component")
    return "beyond" if alternative > limit else None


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
    require(type(bits) is int and bits in DIRECTIONS and type(kind) is int and 0 <= kind < len(graph.LOCAL),
            "invalid approach road")
    return dict(metres=mm/1000, way=way, road_class=graph.LOCAL[kind], component=group, direction=DIRECTIONS[bits])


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
                gap = _backup_gap(alternative, origins.components[approach[4]], limit)
                if gap is not None:
                    row["exposed"] += n
                    row["exposed_"+gap] += n
                    markers[j]["lost"] += n
                    if j == excluded:
                        row["lost"] += n
                        row["lost_"+gap] += n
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
            and all(sum(totals[k+"_"+tag] for tag in NO_BACKUP) == totals[k] for k in ("exposed", "lost"))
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


def _entry_comparison(origins, counties, approaches, choices, rule, excluded):
    """Keep the center, inventory, cap and destination approaches fixed. Report both directions."""
    keys = ("neither", "nearest_only", "street_only", "both", "changed_within", "from_gap", "to_gap",
            "lost_both", "lost_nearest_only", "lost_street_only")
    areas = {k: dict.fromkeys(keys, 0) for k in counties}
    transitions = {k: dict.fromkeys(CLASSES, 0) for k in CLASSES}
    limit = rule.metres
    rows = zip(origins.points, origins.direct, *approaches, *choices, strict=True)
    for point, direct, a, b, first, second in rows:
        county = origins.bridge.get(point[0], point[0][:5])
        if county not in areas:
            continue
        outcomes = []
        losses = []
        for link, pair in ((a, first), (b, second)):
            status = _class(direct[1] <= limit, _attachable(link, rule.cap), pair[1], limit,
                            link is not None and link[4] in origins.components)
            outcomes.append(status)
            losses.append(status == "within" and pair[0] == excluded and (pair[3] is None or pair[3] > limit))
        left, right = outcomes
        n, row = point[1], areas[county]
        transitions[left][right] += n
        row[keys[int(left == "within")+2*int(right == "within")]] += n
        if left == right == "within" and first[0] != second[0]:
            row["changed_within"] += n
        if first[0] is None and right == "within":
            row["from_gap"] += n
        if second[0] is None and left == "within":
            row["to_gap"] += n
        if any(losses):
            row["lost_both" if all(losses) else "lost_nearest_only" if losses[0] else "lost_street_only"] += n
    totals = {k: sum(r[k] for r in areas.values()) for k in keys}
    require(sum(totals[k] for k in keys[:4]) == sum(r["residents"] for r in counties.values())
            and totals["both"] == transitions["within"]["within"]
            and totals["from_gap"] <= totals["street_only"] and totals["to_gap"] <= totals["nearest_only"],
            "unbalanced street test")
    return dict(totals=totals, transitions=transitions, counties=areas)


PAIR = ("neither", "left_only", "right_only", "both")


def _compare(origins, counties, left, right, other_direct, limit, excluded):
    """Pair direct and road outcomes by center. A gap never establishes a distance."""
    keys = (*PAIR, *("direct_"+k for k in PAIR), "left_only_missing_right", "right_only_missing_left",
            "same_first", "same_sole", "lost_both", "lost_left_only", "lost_right_only")
    areas = {k: dict.fromkeys(keys, 0) for k in counties}
    moves = {k: dict.fromkeys(PAIR, 0) for k in PAIR}
    rows = zip(origins.points, origins.direct, other_direct, left, right, strict=True)
    for point, first, second, a, b in rows:
        county = origins.bridge.get(point[0], point[0][:5])
        if county not in areas:
            continue
        n = point[1]
        direct = int(first[1] <= limit) + 2*int(second[1] <= limit)
        road = int(a[1] is not None and a[1] <= limit) + 2*int(b[1] is not None and b[1] <= limit)
        require((road & direct) == road, "road outside direct inventory")
        moves[PAIR[direct]][PAIR[road]] += n
        row = areas[county]
        row[PAIR[road]] += n
        row["direct_"+PAIR[direct]] += n
        if road == 1 and b[1] is None:
            row["left_only_missing_right"] += n
        if road == 2 and a[1] is None:
            row["right_only_missing_left"] += n
        sole_a = bool(road & 1) and (a[3] is None or a[3] > limit)
        sole_b = bool(road & 2) and (b[3] is None or b[3] > limit)
        if road == 3 and a[0] == b[0]:
            row["same_first"] += n
            if sole_a and sole_b:
                row["same_sole"] += n
        lost_a, lost_b = sole_a and a[0] == excluded, sole_b and b[0] == excluded
        if lost_a or lost_b:
            row["lost_both" if lost_a and lost_b else "lost_left_only" if lost_a else "lost_right_only"] += n
    totals = {k: sum(r[k] for r in areas.values()) for k in keys}
    require(all(sum(moves[k].values()) == totals["direct_"+k]
                and sum(r[k] for r in moves.values()) == totals[k] for k in PAIR), "unbalanced transitions")
    ranked = sorted((k for k, r in areas.items() if r["left_only"] or r["right_only"]),
                    key=lambda k: (-areas[k]["left_only"]-areas[k]["right_only"], k))
    return dict(totals=totals, direct_to_road=moves, counties=areas, top_disagreements=ranked[:30])


CONSENSUS = ("none_distance", "none_gap", "some", "all")
BACKUPS = ("backed_none", "backed_some", "backed_all")
SOLE_EVIDENCE = ("no_link", "gnis_only", "inside_only", "both_links", "pair_changes")


def _sole_pair(routes, roles, links):
    """Classify a center with exactly one marker under each of the eight settings."""
    left, right = routes[0][0], routes[4][0]
    if any(r[0] != left for r in routes[1:4]) or any(r[0] != right for r in routes[5:]):
        return "pair_changes"
    osm, usgs = (left, right) if roles[0] == "cemetery" else (right, left)
    return SOLE_EVIDENCE[links.get((osm, usgs), 0)]


def _eight_tests(origins, counties, variants, other_direct, roles, limit, *, links=None, origin=None):
    """Cross two inventories with both connector limits and both center entry rules.

    A tighter limit can only remove choices. A measured trip outside the limit at
    1 km therefore rules out coverage at 250 m even when that trip vanishes.
    """
    settings = [dict(role=role, cap=cap, entry=entry, within=0)
                for role in roles for cap in CAPS for entry in ENTRIES]
    # Hold inventory and entry fixed in each (1 km, 250 m) pair.
    limits = ((0, 2), (1, 3), (4, 6), (5, 7))
    fields = (*CONSENSUS, "by_inventory", "by_cap", "by_entry", *BACKUPS, "same_sole")
    areas = {k: dict.fromkeys(fields, 0) for k in counties}
    histogram = [0]*9
    evidence = None
    if links is not None:
        require(set(roles) == CEMETERIES, "wrong cemetery inventories")
        evidence = {k: dict.fromkeys(SOLE_EVIDENCE, 0) for k in counties}
    outcome = None
    require(len(variants) == len(settings) == 8, "incomplete road sensitivity")
    for p, left, right, *routes in zip(origins.points, origins.direct, other_direct, *variants, strict=True):
        county = origins.bridge.get(p[0], p[0][:5])
        if county not in areas:
            continue
        row, n = areas[county], p[1]
        fits = [r[1] is not None and r[1] <= limit for r in routes]
        require((not any(fits[:4]) or left[1] <= limit) and (not any(fits[4:]) or right[1] <= limit)
                and all(not fits[tight] or fits[wide] for wide, tight in limits), "inconsistent road sensitivity")
        count = sum(fits)
        histogram[count] += n
        for setting, hit in zip(settings, fits, strict=True):
            if hit:
                setting["within"] += n
        if count == 8:
            row["all"] += n
            # Compare redundancy only where all eight intact networks cover
            # this center. Distinct IDs are the units of a single loss.
            backups = [r[3] is not None and r[3] <= limit for r in routes]
            require(all(not backups[tight] or backups[wide] for wide, tight in limits),
                    "tighter approach created a backup")
            if all(backups):
                row["backed_all"] += n
            elif any(backups):
                row["backed_some"] += n
            else:
                row["backed_none"] += n
                if len({r[0] for r in routes}) == 1:
                    row["same_sole"] += n
                if evidence is not None:
                    group = _sole_pair(routes, roles, links)
                    evidence[county][group] += n
                    if p[0] == origin:
                        outcome = group
        elif count:
            row["some"] += n
            if fits[:4] != fits[4:]:
                row["by_inventory"] += n
            if fits[::2] != fits[1::2]:
                row["by_entry"] += n
            if fits[:2] != fits[2:4] or fits[4:6] != fits[6:]:
                row["by_cap"] += n
        else:
            gap = ((left[1] <= limit and any(r[1] is None for r in routes[:2]))
                   or (right[1] <= limit and any(r[1] is None for r in routes[4:6])))
            row["none_gap" if gap else "none_distance"] += n
    totals = {k: sum(r[k] for r in areas.values()) for k in fields}
    require(sum(histogram) == sum(r["residents"] for r in counties.values())
            and histogram[0] == totals["none_gap"]+totals["none_distance"] and histogram[8] == totals["all"]
            and sum(histogram[1:8]) == totals["some"]
            and sum(totals[k] for k in BACKUPS) == totals["all"]
            and totals["same_sole"] <= totals["backed_none"]
            and sum(i*n for i, n in enumerate(histogram)) == sum(s["within"] for s in settings),
            "unbalanced road sensitivity")
    result = dict(scenarios=settings, totals=totals, residents_by_tests_passed=histogram, counties=areas)
    if evidence is not None:
        require(totals["same_sole"] == 0 and all(sum(row.values()) == areas[k]["backed_none"]
                for k, row in evidence.items()), "unbalanced sole cemetery evidence")
        counts = {k: sum(row[k] for row in evidence.values()) for k in SOLE_EVIDENCE}
        result["sole_evidence"] = dict(totals=counts, counties=evidence, origin=outcome)
    return result


def analyze(data, rule, remove=None, origin=None, *, compare_role=None):
    """Hold origin, inventory and geographic scope fixed when measuring road access."""
    profiles = data["demography"]["profiles"]
    require(rule.area in profiles or rule.area in site.US | {"US"}, "unknown area")
    require(compare_role is None or (compare_role != rule.role and
            any(rule.role in family and compare_role in family for family in FAMILIES)),
            "compare different inventories of the same service")
    catalog = net._unpack(data["catalog"])
    links = data["roads"]["connections"]
    nearest_links = net._unpack(links[rule.level])
    indices, street_links = _street_links(nearest_links, links["streets"][rule.level])
    approaches = nearest_links, street_links
    entry = ENTRIES.index(rule.entry)
    origin_links = approaches[entry]
    marker_links = net._unpack(links["markers"])
    excluded = None
    if remove is not None:
        excluded = next((j for j, r in enumerate(catalog) if r[0] == remove), None)
        require(excluded is not None and paths._eligible(catalog[excluded], rule.role), "ineligible removal")
    block = data["roads"][rule.role][rule.level]
    components = dict(net._unpack(data["roads"][rule.role]["components"][str(rule.cap)]))
    points = net._unpack(data["access"][rule.level]["points"])
    direct = _straight(data, rule.level, rule.role)
    wide_pair, tight_pair = (_variants(block, cap, indices) for cap in CAPS)
    wide, tight = wide_pair[entry], tight_pair[entry]
    choices = wide_pair if rule.cap == CAPS[0] else tight_pair
    roads = choices[entry]
    bridge = data["demography"]["ct"][rule.level]
    origins = Origins(points, origin_links, direct, components, bridge, marker_links)
    totals, counties, markers, extra, distances, picked = _account(rule, catalog, origins, roads, excluded, origin)
    sensitivity = _sensitivity(origins, wide, tight, counties, rule.metres)
    require(sensitivity["totals"][f"within_{rule.cap}"] == totals["within"], "inconsistent approach coverage")
    entries = _entry_comparison(origins, counties, approaches, choices, rule, excluded)
    selected = ("nearest_only", "street_only")[entry]
    paired = entries["totals"]
    require(paired["both"]+paired[selected] == totals["within"]
            and paired["lost_both"]+paired["lost_"+selected] == totals["lost"], "inconsistent center entry")
    comparison = None
    if compare_role is not None:
        other_block = data["roads"][compare_role][rule.level]
        variants = [*wide_pair, *tight_pair, *_variants(other_block, CAPS[0], indices),
                    *_variants(other_block, CAPS[1], indices)]
        choice = 2*CAPS.index(rule.cap)+entry
        other = variants[4+choice]
        other_direct = _straight(data, rule.level, compare_role)
        comparison = _compare(origins, counties, roads, other, other_direct, rule.metres, excluded)
        roles = (rule.role, compare_role)
        pairs = None
        if set(roles) == CEMETERIES:
            pairs = {(a, b): flags for a, b, flags in net._unpack(data["road_links"])}
        tests = _eight_tests(origins, counties, variants, other_direct, roles, rule.metres,
                             links=pairs, origin=origin)
        comparison["eight_tests"] = tests
        comparison.update(left=rule.role, right=compare_role, removal_applies_right=None if excluded is None else
                          paths._eligible(catalog[excluded], compare_role))
        t = comparison["totals"]
        require(t["left_only"]+t["both"] == totals["within"] and t["lost_both"]+t["lost_left_only"] == totals["lost"]
                and tests["scenarios"][choice]["within"] == totals["within"]
                and tests["scenarios"][4+choice]["within"] == t["right_only"]+t["both"]
                and t["direct_left_only"]+t["direct_both"] == totals["direct"]
                and sum(t[k] for k in PAIR) == totals["residents"], "unbalanced inventory comparison")
    populations = {k: row["residents"] for k, row in counties.items()}
    deaths = {k: profiles[k][demo.YEARS.index(rule.year)]["deaths"] for k in populations}
    exposure = {key: demo._exposure({k: row[key] for k, row in counties.items()}, populations, deaths)
                for key in ("detour", "uncertain_inside", "within", "exposed", "exposed_direct", "exposed_both",
                            "lost", "lost_road_only", "lost_both", "lost_direct_only")}
    ranked = sorted(markers, key=lambda j: (-markers[j]["lost"], -markers[j]["within"], catalog[j][0]))
    losses = [dict(id=catalog[j][0], name=catalog[j][1], county=catalog[j][3], **markers[j])
              for j in ranked[:30]]
    losses_by_area = sorted(counties, key=lambda k: (-counties[k]["detour"], -counties[k]["uncertain_inside"], k))
    examples = net._unpack((block["streets"] if entry else block)["examples"])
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
        if key == "within":
            detail["backup_gap"] = _backup_gap(road[3], components[origin_links[i][4]], rule.metres)
        if _attachable(origin_links[i], rule.cap):
            group = origin_links[i][4]
            detail.update(component_vertices=net._unpack(links["sizes"])[group],
                          destinations_ignoring_directions=components.get(group, 0))
        if excluded is not None:
            detail.update(after=marker(road, 2 if road[0] == excluded else 0),
                          direct_after=marker(straight, 2 if straight[0] == excluded else 0))
        alternate = choices[1-entry][i]
        link = approaches[1-entry][i]
        test = dict(entry=ENTRIES[1-entry], approach=_connector(link), road=marker(alternate),
                    backup=marker(alternate, 2), status=_class(straight[1] <= rule.metres, _attachable(link, rule.cap),
                    alternate[1], rule.metres, link is not None and link[4] in components))
        if excluded is not None:
            test["after"] = marker(alternate, 2 if alternate[0] == excluded else 0)
        detail["other_entry"] = test
        if comparison is not None:
            pair = other[i]
            comparison["origin"] = dict(code=code, direct=marker(other_direct[i]), road=marker(pair),
                                        backup=marker(pair, 2))
            if excluded is not None:
                comparison["origin"]["after"] = marker(pair, 2 if pair[0] == excluded else 0)
            tests["origin"] = [dict(role=s["role"], cap=s["cap"], entry=s["entry"], road=marker(rows[i]),
                                    backup=marker(rows[i], 2), within=rows[i][1] is not None and rows[i][1] <= rule.metres,
                                    backed=rows[i][3] is not None and rows[i][3] <= rule.metres)
                               for s, rows in zip(tests["scenarios"], variants, strict=True)]
    sweep = {str(m): sum(n for d, n in distances.items() if d <= m*net.MILE_METRES) for m in SWEEP}
    return dict(settings=vars(rule), remove=remove, totals=totals, counties=counties, exposure=exposure,
                approach_comparison=sensitivity, entry_comparison=entries, comparison=comparison,
                road_m=_histogram(distances), extra_m=_histogram(extra), within_by_miles=sweep,
                after_within=totals["within"]-totals["lost"], after_direct=totals["direct"]-totals["lost_direct"],
                top_losses=losses, top_counties=losses_by_area[:30], origin=detail, examples=examples_in_scope)


def _read_projection(folder, pin, data):
    graph.osm._lane(folder)
    require(compare_digest(pin, CAPTURE), "wrong road projection edition")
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
                    and 0 <= road_class < len(graph.LOCAL) and direction in DIRECTIONS and 0 <= group < groups,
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
            require(_attachable(link, cap) and type(j) is int and j in allowed and _attachable(targets[j], cap)
                    and link[4] == targets[j][4]
                    and type(d) is int and d >= air[1], "invalid road choice")
            if other is not None:
                require(type(other) is int and other in allowed and j != other and _attachable(targets[other], cap)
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


def _cemetery_edges(areas, catalog):
    """Index the existing GNIS and containment links for the offline sensitivity map."""
    edges = []
    for block in areas.values():
        for i, row in net._unpack(block).items():
            if row["kind"] != "osm" or "cemetery" not in row["roles"]:
                continue
            for j, reasons in row.get("links", []):
                if catalog[j][0].startswith("nsd:"):
                    flags = int("gnis" in reasons) + 2*int("inside" in reasons)
                    if flags:
                        edges.append([int(i), j, flags])
    return sorted(edges)


def _verify_cemetery_edges(edges):
    """Bind the number, order and evidence flags of the OSM to USGS links."""
    require(len(edges) == CEMETERY_LINKS["pairs"]
            and compare_digest(site.digest(site.encoded(edges)), CEMETERY_LINKS["sha256"]),
            "cemetery link evidence changed")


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
    origin_links, tests = {}, {}
    for level in lab.LEVELS:
        origin_links[level] = net._unpack(links[level])
        _validate_links(origin_links[level], len(sizes))
        require(len(origin_links[level]) == len(net._unpack(data["access"][level]["points"])), "road origin length")
        indices, alternate = _street_links(origin_links[level], links["streets"][level])
        require(len(indices) == index["stats"]["service_origins"][level], "alternate origin count")
        tests[level] = indices, [alternate[i] for i in indices]
        _validate_links(tests[level][1], len(sizes))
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
            direct = _straight(data, level, role)
            _validate_rows(_pairs(block, CAPS[0]), _pairs(block, CAPS[1]), direct, origin_links[level], markers, allowed)
            indices, alternate = tests[level]
            streets = block["streets"]
            _validate_rows(_pairs(streets, CAPS[0]), _pairs(streets, CAPS[1]), [direct[i] for i in indices],
                           alternate, markers, allowed)
    provenance = data["meta"]["provenance"]
    provenance["roads"] = dict(index, index_sha256=pin)
    provenance["uses"]["roads"] = ["routing", "geometry", "sensitivity", "rendering"]
    edges = _cemetery_edges(data["areas"], catalog)
    _verify_cemetery_edges(edges)
    data["road_links"] = net._pack(edges)
    provenance["road_links"] = CEMETERY_LINKS
    return (HERE/"us_roads.html").read_bytes()


def _verify_attachments(info, blocks):
    """Check the embedded copy against the same manifest as a standalone road projection."""
    manifest = {k: v for k, v in info.items() if k != "index_sha256"}
    require(compare_digest(site.digest(site.encoded(manifest)), info["index_sha256"]), "road manifest mismatch")
    require(compare_digest(info["index_sha256"], CAPTURE), "wrong road projection edition")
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
    require(data["meta"]["provenance"].get("road_links") == CEMETERY_LINKS,
            "wrong cemetery link evidence")
    _verify_cemetery_edges(net._unpack(data["road_links"]))
    return data


def build(root, mapping, places, output, evidence):
    """Enrich the complete atlas using a separately pinned projection in the same research lane."""
    directory, pin = evidence
    require(directory.parent == mapping[0].parent, "roads in a different research lane")
    require(compare_digest(pin, CAPTURE), "wrong road projection edition")
    graph.osm._lane(directory)
    site.checked(directory / "index.json", pin)
    result = paths.build_layers(root, mapping, places, output, lambda data: _attach(data, directory, pin))
    require((output/"index.html").stat().st_size <= 256*1024**2, "atlas exceeds reader limit")
    return dict(result, roads_sha256=pin)


def _main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("build", help="assemble a fresh external atlas from pinned inputs")
    for name in ("root", "mapping", "map_pin", "places", "places_pin", "directory"):
        create.add_argument(name, type=str if name.endswith("_pin") else Path)
    create.add_argument("--evidence", nargs=2, metavar=("ROAD_PROJECTION", "SHA256"),
                        help="verified copy of the same edition (default: road-trips-261219 beside the map)")
    run = commands.add_parser("analyze", help="compare direct and road reach offline",
                              description="Compare one-way trips from Census centers to a single service. "
                                          "Distances include both approaches. Missing paths stay unresolved.",
                              formatter_class=argparse.ArgumentDefaultsHelpFormatter,
                              epilog="Returns one JSON object with resident counts and county results. "
                                     "See scripts/US_ATLAS.md for the current pins, examples and limitations.")
    run.add_argument("directory", type=Path, help="directory containing both atlas files")
    run.add_argument("pin", help="expected SHA-256 of index.json from the field guide")
    run.add_argument("role", choices=ROLES, nargs="?", default=ROLES[0], help="destination inventory")
    run.add_argument("--compare-role", choices=ROLES, help="pair another inventory of the same service and test "
                                                          "eight combinations of inventory, center entry and cap")
    run.add_argument("--level", choices=lab.LEVELS, default="BG", help="block groups or tracts")
    run.add_argument("--area", default="US", help="US, state abbreviation or current five-digit county FIPS")
    run.add_argument("--miles", type=float, default=10, help="inclusive total trip limit, greater than zero through 500")
    run.add_argument("--cap", type=int, choices=CAPS, default=CAPS[0], help="metres per approach")
    run.add_argument("--entry", choices=ENTRIES, default=ENTRIES[0],
                     help="include or exclude service roads at the population center only")
    run.add_argument("--year", type=int, choices=demo.YEARS, default=demo.YEARS[-1], help="resident death weights only")
    run.add_argument("--remove", help="test losing one observation ID")
    run.add_argument("--origin", help="inspect one populated Census GEOID in scope")
    args = parser.parse_args()
    try:
        if args.command == "build":
            folder, pin = args.evidence or (args.mapping.parent/"road-trips-261219", CAPTURE)
            result = build(args.root, (args.mapping, args.map_pin), (args.places, args.places_pin),
                           args.directory, (Path(folder), pin))
        else:
            rule = Rule(args.role, args.level, args.area, args.miles, args.cap, args.year, args.entry)
            data = _read(args.directory, args.pin)
            result = analyze(data, rule, args.remove, args.origin, compare_role=args.compare_role)
            source = data["meta"]["provenance"]
            result.update(network_sha256=args.pin, rights=data["meta"]["rights"], method=METHOD,
                          places=source["places"]["terms"], roads_sha256=source["roads"]["index_sha256"],
                          graph_sha256=source["roads"]["graph_sha256"])
        sys.stdout.buffer.write(site.encoded(result))
    except (OSError, ValueError, KeyError, TypeError, IndexError, ImportError, OverflowError, EOFError) as exc:
        parser.error(f"road access verification failed ({type(exc).__name__})")


if __name__ == "__main__":
    _main()
