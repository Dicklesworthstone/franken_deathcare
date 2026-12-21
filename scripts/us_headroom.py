#!/usr/bin/env python3
"""Bound geographic recovery under hypothetical limits on catchment growth. See US_ATLAS.md."""
import argparse
from collections import Counter, defaultdict
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_weather as wx
from us_weather import lab, net, site, require

LIMIT = ("Resident equivalents, not service volumes. Retain intact assignments. Only residents initially "
         "within radius of a removed destination compete for additional space. Selected origins have "
         "priority over other displaced origins. Split centers permitted. No measured capacity or routing.")
MAX_LINKS = 5_000_000


def _allowances(values):
    require(1 <= len(values) <= 10 and len(values) == len(set(values)) and
            all(type(p) is int and 0 <= p <= 500 for p in values), "invalid extra percentages")
    return sorted(values)


def _alternatives(network, affected, rule):
    """Enumerate all possible edges with the same spherical metric and metre rounding as the baseline."""
    from scipy.spatial import cKDTree
    sites, origins = defaultdict(list), defaultdict(list)
    for j in network.surviving:
        sites[network.catalog[j][2] if rule.local else "US"].append(j)
    for i in affected:
        origins[site.STATES[network.points[i][0][:2]] if rule.local else "US"].append(i)
    limit = rule.miles * net.MILE_METRES
    chord = 2*math.sin((limit+1)/(2*net.EARTH_METRES))
    checked = 0
    for region, indices in origins.items():
        targets = sites[region]
        if not targets:
            for i in indices:
                yield i, []
            continue
        vectors = lab._vectors([network.catalog[j][5] for j in targets])
        tree = cKDTree(vectors)
        xyz = lab._vectors([network.points[i][2:] for i in indices])
        checked += int(tree.query_ball_point(xyz, chord, return_length=True).sum())
        require(checked <= MAX_LINKS, "more than five million candidate links, narrow radius or area")
        for i, point in zip(indices, xyz, strict=True):
            ranks = []
            for k in tree.query_ball_point(point, chord):
                m = 2*net.EARTH_METRES*math.asin(min(1, math.dist(point, vectors[k])/2))
                if round(m) <= limit:
                    j = targets[k]
                    ranks.append((round(m, 6), network.catalog[j][0], j))
            yield i, [r[2] for r in sorted(ranks)]


def _solve(demands, room):
    """Solve the bipartite allocation and independently verify an upper bound of the same value."""
    import numpy as np
    from scipy.sparse import csr_array
    from scipy.sparse.csgraph import maximum_flow, breadth_first_order

    keys = sorted(room)
    split = len(demands)+1
    dest = {j: split+i for i, j in enumerate(keys)}
    sink = split+len(keys)
    # Origin-to-site arcs always retain residual room, so the cut isolates whole neighborhoods.
    cols = list(range(1, split))
    weights = list(demands.values())
    ptr = [0, len(cols)]
    for options, n in demands.items():
        require(options and n > 0 and len(set(options)) == len(options), "invalid neighborhood")
        cols.extend(dest[j] for j in options)
        weights.extend([n+1]*len(options))
        ptr.append(len(cols))
    for j in keys:
        if room[j]:
            cols.append(sink)
            weights.append(room[j])
        ptr.append(len(cols))
    ptr.append(len(cols))
    require(all(0 < w < 2**31 for w in weights) and sum(demands.values()) <= lab.TOTAL,
            "invalid flow capacity")
    graph = csr_array((np.asarray(weights, dtype=np.int32), np.asarray(cols, dtype=np.int32),
                       np.asarray(ptr, dtype=np.int32)), shape=(sink+1, sink+1))
    graph.sort_indices()
    result = maximum_flow(graph, 0, sink, method="dinic")
    flow = result.flow
    matched = int(result.flow_value)
    residual = graph-flow
    balance = np.asarray(flow.sum(axis=1, dtype=np.int64)).ravel()
    require((flow+flow.T).nnz == 0 and np.all(residual.data >= 0) and
            balance[0] == matched == -balance[sink] and not balance[1:sink].any(), "invalid flow")
    residual.eliminate_zeros()
    reach = set(breadth_first_order(residual, 0, directed=True, return_predecessors=False).tolist())
    blocked = Counter()
    for i, (options, n) in enumerate(demands.items(), start=1):
        if i in reach:
            require(all(dest[j] in reach for j in options), "cut through neighborhood")
            blocked[options] = n
    neighbors = {j for group in blocked for j in group}
    supply = sum(room[j] for j in neighbors)
    cut = sum(demands.values())-blocked.total()+supply
    require(sink not in reach and matched == cut, "cut does not certify optimum")
    return dict(recovered=matched, min_cut=cut, bottleneck=dict(
        neighborhoods=len(blocked), residents=blocked.total(), sites=len(neighbors), space=supply))


def _evaluate(demands, nearest, base, percentages, focus=None):
    """Compare a nearest-only policy with best attainable recovery using every in-range site."""
    rows = []
    reachable = sum(demands.values())
    require(sum(nearest.values()) == reachable, "nearest population differs")
    if focus is not None:
        require(focus <= demands, "inconsistent focus")
        rest = demands-focus
    for pct in _allowances(percentages):
        room = {j: base[j]*pct//100 for j in base}
        fixed = sum(min(room[j], n) for j, n in nearest.items())
        solution = _solve(demands, room)
        best = solution["recovered"]
        if focus is not None:
            # A maximum flow on one subset extends to an overall maximum by augmenting paths.
            # No such simple path uses a reverse edge into the source, so that subset keeps its total.
            high = _solve(focus, room)["recovered"]
            low = best-_solve(rest, room)["recovered"]
            require(0 <= low <= high <= min(best, focus.total()), "inconsistent focus bounds")
            solution["focus_recovered"] = dict(lower=low, upper=high)
        require(fixed <= best <= reachable and (not rows or rows[-1]["recovered"] <= best),
                "invalid recovery curve")
        rows.append(dict(extra_pct=pct, nearest_only=fixed, additional_from_choice=best-fixed,
                         capacity_shortfall=reachable-best, space=sum(room.values()), **solution))
    return rows


def analyze(data, rule, percentages, focus=None):
    _allowances(percentages)
    network = wx._network(data, rule)
    offset = 4 if rule.local else 0
    baseline = Counter()
    total = covered = 0
    affected = []
    focus_total = focus_within = focus_unreachable = 0
    focus_origins, focus_demand = set(), Counter()
    for i, (code, n, _, _) in enumerate(network.points):
        j, m = network.pairs[i][offset:offset+2]
        selected = rule.area in ("US", site.STATES[code[:2]], code[:5])
        if selected:
            total += n
            if focus in (site.STATES[code[:2]], code[:5]):
                focus_origins.add(i)
                focus_total += n
        if j is None or m > rule.miles*net.MILE_METRES:
            continue
        baseline[j] += n
        if selected:
            covered += n
            if i in focus_origins:
                focus_within += n
            if j in network.removed:
                affected.append(i)
    require(total, "empty origin selection")
    require(focus is None or focus_total, "focus outside selected origins")
    demands, nearest, outside = Counter(), Counter(), Counter()
    bridge = data["demography"]["ct"][rule.level]
    edges = 0
    for i, choices in _alternatives(network, affected, rule):
        code, n, _, _ = network.points[i]
        edges += len(choices)
        if choices:
            nearest[choices[0]] += n
            group = tuple(sorted(choices))
            demands[group] += n
            if i in focus_origins:
                focus_demand[group] += n
        else:
            outside[bridge.get(code, code[:5])] += n
            if i in focus_origins:
                focus_unreachable += n
    displaced = sum(network.points[i][1] for i in affected)
    require(displaced == outside.total()+demands.total() <= covered, "unbalanced displacement")
    local = {j: baseline[j] for group in demands for j in group}
    rows = _evaluate(demands, nearest, local, percentages, focus_demand if focus is not None else None)
    detail = None if focus is None else dict(area=focus, residents=focus_total, within_before=focus_within,
                                             unreachable=focus_unreachable, unlimited=focus_demand.total())
    for row in rows:
        row["newly_outside"] = row["capacity_shortfall"]+outside.total()
        row["within_after"] = covered-row["newly_outside"]
    pressure = sorted(nearest, key=lambda j: (-nearest[j], network.catalog[j][0]))
    return dict(settings=vars(rule), limits=LIMIT, national=network.inventory, residents=total,
                focus=detail, within_before=covered, displaced=displaced, displaced_centers=len(affected),
                unreachable=outside.total(), unreachable_by_county=outside, unlimited=demands.total(),
                nearest_to_unknown=sum(n for j, n in nearest.items() if j in network.unknown),
                neighborhoods=len(demands), edges=edges, alternatives=len(local),
                zero_baseline=sum(not n for n in local.values()), curve=rows,
                nearest_pressure=[dict(id=network.catalog[j][0], name=network.catalog[j][1],
                                       state=network.catalog[j][2], baseline=baseline[j],
                                       weather_unknown=j in network.unknown, gain=nearest[j])
                                  for j in pressure[:20]])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    wx._options(parser)
    parser.add_argument("--extra-pct", type=int, nargs="+", default=[0, 10, 25, 50, 100])
    parser.add_argument("--focus", help="Bound recovery for a state or 2020 county within the selected origins")
    args = parser.parse_args()
    try:
        rule = wx._experiment(args)
        _allowances(args.extra_pct)
        data = wx._read(args.directory, args.pin)
        result = analyze(data, rule, args.extra_pct, args.focus)
        result.update(source=data["meta"]["provenance"]["weather"], network_sha256=args.pin,
                      rights=data["meta"]["rights"], places=data["meta"]["provenance"]["places"]["terms"])
        sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, OSError, KeyError, TypeError, IndexError, ImportError, EOFError) as exc:
        parser.error(f"headroom verification failed ({type(exc).__name__}): {exc}")
