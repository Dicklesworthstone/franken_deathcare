#!/usr/bin/env python3
"""Compute all bounded pairs for Service journeys using the national atlas road evidence.

The GIS environment is needed only to regenerate this projection. Output must be a new
external L-ODBL directory beside the road graph. See US_ATLAS.md for inputs and methods.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from heapq import heappop, heappush
from hmac import compare_digest
from pathlib import Path
import sys

import numpy as np
from numba import njit

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_journeys as model
import us_journey_model as plan
import us_road_routes as rr
from us_journeys import graph, lab, net, require, roads, site

UNIT = rr.UNIT


def _progress(message):
    print(message, file=sys.stderr, flush=True)


@njit(nogil=True)
def _transpose(starts, tails, costs):
    """Original CSR, preserving parallel edges and one-way travel."""
    ptr = np.zeros_like(starts)
    for v in tails:
        ptr[v+1] += 1
    for i in range(1, len(ptr)):
        ptr[i] += ptr[i-1]
    cursor = ptr.copy()
    heads = np.empty_like(tails)
    weights = np.empty_like(costs)
    for u in range(len(ptr)-1):
        for k in range(starts[u], starts[u+1]):
            v = tails[k]
            heads[cursor[v]] = u
            weights[cursor[v]] = costs[k]
            cursor[v] += 1
    return ptr, heads, weights


def _targets(n, stops, costs):
    """A linked list for each vertex avoids scanning empty road vertices for every search."""
    require(len(stops) == len(costs) < 2**31 and np.all((stops >= -1) & (stops < n))
            and np.all(costs >= 0), "invalid targets")
    first = np.full(n, -1, dtype=np.int32)
    link = np.full(len(stops), -1, dtype=np.int32)
    for i, v in enumerate(stops):
        if v >= 0:
            link[i] = first[v]
            first[v] = i
    return first, link, costs


@njit(nogil=True)
def _visit(csr, targets, start, entry, bound, stamp, best, query):
    """A bounded Dijkstra. Reuse storage without clearing 37 million labels per query.

    Costs are nonnegative. Once the cheapest remaining vertex costs at least
    bound, even a zero-length exit cannot produce a qualifying pair.
    """
    ptr, heads, costs = csr
    first, link, gaps = targets
    heap = [(np.int64(entry), np.int64(start))]
    stamp[start] = query
    best[start] = entry
    result = [(np.int64(0), np.int64(0)) for _ in range(0)]
    while heap:
        d, u = heappop(heap)
        if d >= bound:
            break
        if d != best[u]:
            continue
        j = first[u]
        while j >= 0:
            if d + gaps[j] < bound:
                result.append((np.int64(j), d + gaps[j]))
            j = link[j]
        for k in range(ptr[u], ptr[u+1]):
            v = heads[k]
            w = d + costs[k]
            if w < bound and (stamp[v] != query or w < best[v]):
                stamp[v] = query
                best[v] = w
                heappush(heap, (w, np.int64(v)))
    return result


def _batch(csr, targets, sources, bound, queries):
    stamp = np.full(len(csr[0])-1, -1, dtype=np.int32)
    best = np.empty(len(stamp), dtype=np.int64)
    stops, gaps = sources
    hits = []
    for q in queries:
        if stops[q] < 0:
            continue
        rows = _visit(csr, targets, stops[q], gaps[q], bound, stamp, best, q)
        if rows:
            block = np.empty((len(rows), 3), dtype=np.int64)
            block[:, 0] = q
            block[:, 1:] = rows
            hits.append(block)
    return np.vstack(hits) if hits else np.empty((0, 3), dtype=np.int64)


def _encode(n, pairs):
    """Rank on the full integer cost. Rounding for display and radius tests happens last."""
    require(len(pairs) < 2**32 and np.all(pairs >= 0) and np.all(pairs[:, 0] < n)
            and np.all(pairs[:, 1] < 2**32), "invalid trip indices")
    row, target, cost = pairs.T
    order = np.lexsort((target, cost, row))
    ptr = np.empty(n+1, dtype="<u4")
    ptr[0] = 0
    np.cumsum(np.bincount(row, minlength=n), out=ptr[1:])
    metres = (cost[order]+UNIT//2)//UNIT
    require(np.all(metres < 2**16), "trip outside storage range")
    return ptr.tobytes() + target[order].astype("<u4").tobytes() + metres.astype("<u2").tobytes()


def pairs(csr, providers, others, miles, *, incoming, workers):
    """Always start the search at providers. Reverse edges only for center → provider."""
    n = len(csr[0])-1
    require(0 < miles <= model.SECOND and 1 <= workers <= 4, "invalid search bounds")
    count = len(providers[0])
    require(count == len(providers[1]) < 2**31 and np.all((providers[0] >= -1) & (providers[0] < n))
            and np.all(providers[1] >= 0), "invalid providers")
    targets = _targets(n, *others)
    bound = int(miles*net.MILE_METRES)*UNIT + UNIT//2
    batches = min(count, 16*workers)
    groups = [range(i, count, batches) for i in range(batches)]
    results = []
    with ThreadPoolExecutor(max_workers=workers) as pool:
        def compute(group):
            return _batch(csr, targets, providers, bound, group)
        done = 0
        for group, result in zip(groups, pool.map(compute, groups), strict=True):
            results.append(result)
            done += len(group)
            if done == count or len(results) % workers == 0:
                _progress(f"  {done:,} of {count:,} providers")
    block = np.vstack(results) if results else np.empty((0, 3), dtype=np.int64)
    rows, columns = (len(others[0]), count) if incoming else (count, len(others[0]))
    if incoming:
        block[:, [0, 1]] = block[:, [1, 0]]
    return _encode(rows, block), dict(rows=rows, columns=columns, pairs=len(block), miles=miles)


def _network(folder, pin, loc, evidence, *, retain_geometry=False):
    source = graph.load(folder, pin)
    def progress(done, total):
        if done == total or done % (5 * rr.BATCH) == 0:
            _progress(f"  {done:,} / {total:,} road positions")
    lengths, snaps = rr.connect(source, loc.coordinates, progress=progress)
    _progress("Checking alternate approaches and contracting directed polylines")
    snaps, tests = rr._street_approaches(source, loc.coordinates, loc.groups, lengths, snaps)
    nt = rr.compact(source, lengths, snaps)
    groups, sizes = rr.components(nt)
    links = rr._connections(source, loc, snaps, groups, sizes, tests)
    require(links == evidence, "road approaches differ from the pinned projection")
    origin_ids = np.concatenate([*(loc.groups[k] for k in lab.LEVELS), *(tests[k][1] for k in lab.LEVELS)])
    if retain_geometry:
        return rr.RoadMap(source, lengths, np.cumsum(source["sizes"], dtype="i8"), nt, snaps, groups)
    return (nt.starts, nt.tails, nt.costs), nt.stops, snaps.gap, origin_ids


def measure(folder, pin, atlas, atlas_pin, destination, workers=2):
    graph.osm._lane(destination)
    require(1 <= workers <= 4 and folder.parent == destination.parent and not destination.exists(),
            "invalid output or worker count")
    graph.manifest(folder, pin)
    data = roads._read(atlas, atlas_pin)
    loc = rr.locations(data)
    homes, ends = model.inventories(loc.catalog)
    binding = model.binding(data, homes, ends)
    _progress("Rebuilding the pinned road network in RAM")
    reverse, stops, gaps, origins = _network(folder, pin, loc, data["roads"]["connections"])
    def markers(rows):
        ids = np.array([loc.offsets[j] for j in rows])
        return stops[ids], gaps[ids]
    providers = markers(homes)
    site.new_output(destination, folder, atlas)
    files = {}
    def save(name, payload, stats):
        require(len(payload) <= model.PAGE_LIMIT, "trip matrix too large")
        files[name] = dict(stats, bytes=len(payload), sha256=site.write_new(destination/name, payload))
        _progress(f"  {stats['pairs']:,} directed pairs in {name}")

    _progress("Center to provider, all in-range listings")
    save("first.bin", *pairs(reverse, providers, (stops[origins], gaps[origins]), model.FIRST,
                             incoming=True, workers=workers))
    _progress("Provider to second stop, all in-range listings")
    forward = _transpose(*reverse)
    save("second.bin", *pairs(forward, providers, markers(ends), model.SECOND, incoming=False, workers=workers))
    manifest = dict(method=model.METHOD, binding=binding, rights=graph.osm.RIGHTS, files=files)
    require(compare_digest(site.digest(site.encoded(manifest)), model.CAPTURE),
            "measurement differs from the pinned edition")
    digest = site.write_new(destination/"index.json", site.encoded(manifest))
    return dict(index_sha256=digest, files=files)


def _verify_transfers(mapping, loc, table, homes, ends):
    """Compare with the independent two-label searches seeded at endpoints, never at homes."""
    providers = np.array([loc.offsets[j] for j in homes])
    for role in model.paths.ENDS:
        _progress(f"Checking transfer minima independently for {role}")
        allowed = set(loc.inventories[role])
        ids = [loc.offsets[j] for j in loc.inventories[role]]
        solutions = rr.solve_limits(mapping.network, mapping.snaps, ids, *roads.CAPS)
        for cap in roads.CAPS:
            expected = rr._pairs(mapping.network, mapping.snaps, loc, solutions[cap], providers, cap)
            attached = mapping.snaps.eligible(cap)
            limit = int(model.SECOND*net.MILE_METRES)
            for h, pair in enumerate(expected):
                wanted = [(k, m) for k, m in (pair[:2], pair[2:]) if m is not None and m <= limit]
                observed = []
                if attached[providers[h]]:
                    for j, d in table.choices(h, limit):
                        k = ends[j]
                        if k in allowed and attached[loc.offsets[k]]:
                            observed.append((k, d))
                            if len(observed) == 2:
                                break
                require(wanted == observed, "inconsistent transfer choices")
        del solutions


@njit(nogil=True)
def _trace(graph_arrays, labels, best, hop, query, start, finish, gap):
    """Reverse single-destination search. Only settled vertices can become next hops."""
    ptr, tails, costs, arcs = graph_arrays
    labels[finish] = query
    best[finish] = gap
    hop[finish] = 0
    heap = [(np.int64(gap), np.int64(finish))]
    while heap:
        d, v = heappop(heap)
        if best[v] != d:
            continue
        if v == start:
            return d
        for k in range(ptr[v], ptr[v+1]):
            u = tails[k]
            w = d+costs[k]
            if labels[u] != query or w < best[u]:
                labels[u], best[u], hop[u] = query, w, arcs[k]
                heappush(heap, (w, np.int64(u)))
    return -1


def _examples(mapping, loc, study, home_ids, end_ids):
    """For each state show where choosing by total miles saves the most resident-metres."""
    rule = plan.Rule()
    selected, removed, _ = plan._scenario(study, rule)
    options, live, airline = plan._transfers(study, rule, selected, removed)
    first, _, total = rule.limits
    picks = {}
    for i, _, state in study.scope(rule):
        entries = plan._entries(study, rule, selected, i, state, first)
        result, _ = plan._evaluate(entries, options, live, set(), airline, total, "nearest")
        if result.main:
            a, b = result.first, result.shortest
            score = (a[1]+a[3]-b[1]-b[3])*study.points[i][1]
            if score > 0 and (state not in picks or score > picks[state][0]):
                picks[state] = score, i, a, b
    require(picks, "no positive examples")
    nt, snaps = mapping.network, mapping.snaps
    labels = np.full(len(nt.starts)-1, -1, dtype=np.int32)
    costs = np.empty(len(labels), dtype=np.int64)
    hop = np.empty(len(labels), dtype=np.int32)
    arrivals = []

    def shape(u, v, length):
        total = _trace((nt.starts, nt.tails, nt.costs, nt.arcs), labels, costs, hop, len(arrivals),
                       nt.stops[u], nt.stops[v], snaps.gap[v])
        require(total >= 0 and (total+snaps.gap[u]+UNIT//2)//UNIT == length, "road trace length mismatch")
        arrivals.append(v)
        solution = arrivals, (labels[:, None], costs[:, None], hop[:, None])
        return rr._shape(mapping, solution, u, context=True)

    examples = {}
    for state, (score, i, nearest, shortest) in sorted(picks.items()):
        trips = []
        for h, a, j, b in (nearest, shortest):
            start = loc.groups[rule.level][i]
            mid, end = loc.offsets[home_ids[h]], loc.offsets[end_ids[j]]
            trips.append(dict(home=h, end=j, first_m=a, second_m=b,
                              first=shape(start, mid, a), second=shape(mid, end, b)))
        examples[state] = dict(code=study.points[i][0], saved_resident_metres=score, choices=trips)
    return examples


def illustrate(folder, graph_pin, atlas, atlas_pin, directory, projection, pin):
    graph.osm._lane(directory)
    require(folder.parent == directory.parent == projection.parent and not directory.exists(),
            "use the graph lane")
    data = roads._read(atlas, atlas_pin)
    loc = rr.locations(data)
    evidence = model._layers(data)
    manifest, tables = model._projection(projection, pin, evidence)
    homes, ends = model.inventories(loc.catalog)
    study = model._study(evidence, tables, plan.Rule())
    _progress("Reconstructing directed arcs and approach points")
    mapping = _network(folder, graph_pin, loc, data["roads"]["connections"], retain_geometry=True)
    _verify_transfers(mapping, loc, tables["second.bin"], homes, ends)
    _progress("Tracing both choices over the actual directed arcs")
    examples = _examples(mapping, loc, study, homes, ends)
    site.new_output(directory, folder, atlas, projection)
    payload = dict(method=model.TRACES, projection=pin, graph=graph_pin, rights=manifest["rights"],
                   examples=net._pack(examples))
    model._check_traces(payload)
    digest = site.write_new(directory/"index.json", site.encoded(payload))
    return dict(index_sha256=digest, states=len(examples), directed_legs=4*len(examples))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("graph", type=Path)
    parser.add_argument("graph_pin")
    parser.add_argument("atlas", type=Path)
    parser.add_argument("atlas_pin")
    parser.add_argument("directory", type=Path)
    parser.add_argument("--workers", type=int, choices=range(1, 5), default=2)
    parser.add_argument("--illustrate", nargs=2, metavar=("LEGS", "SHA256"),
                        help="independently verify transfers and trace representative directed paths")
    args = parser.parse_args()
    try:
        inputs = args.graph, args.graph_pin, args.atlas, args.atlas_pin, args.directory
        if args.illustrate:
            report = illustrate(*inputs, Path(args.illustrate[0]), args.illustrate[1])
        else:
            report = measure(*inputs, args.workers)
    except (ValueError, OSError, KeyError, IndexError, TypeError, RuntimeError, ImportError, OverflowError) as exc:
        parser.error(f"journey measurement failed ({type(exc).__name__})")
    sys.stdout.buffer.write(site.encoded(report))
