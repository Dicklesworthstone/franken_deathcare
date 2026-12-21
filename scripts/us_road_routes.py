#!/usr/bin/env python3
"""Offline road measurement for the research atlas. Install the spatial dependencies in US_ATLAS.md.

All routing arrays are transient. The durable output is a projection of costs and evidence
for this specific atlas, never a service for driving directions.
"""
import argparse
from collections import Counter, deque
from dataclasses import dataclass
from heapq import heappop, heappush
import math
from pathlib import Path
import sys

import numpy as np
from numba import njit
from scipy.spatial import cKDTree

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_road_graph as graph
import us_roads as model
import us_paths as paths
from us_paths import lab, net, require, site

R = net.EARTH_METRES
UNIT = 1_000_000  # integer micrometres for reproducible accumulation on long polylines
CAP = model.CAPS[0]
SCALE = graph.POLICY["scale"]
BATCH = 4_000_000


@njit
def _arc(x, y, z):
    return 2 * R * math.asin(min(1., math.sqrt(x*x+y*y+z*z)/2))


@njit
def _foot(q, a, b):
    """Gap and offset in metres to the closest point on the minor great-circle arc."""
    ax, ay, az = a
    bx, by, bz = b
    x, y, z = q
    dx, dy, dz = bx-ax, by-ay, bz-az
    nx, ny, nz = ay*dz-az*dy, az*dx-ax*dz, ax*dy-ay*dx
    norm = math.sqrt(nx*nx+ny*ny+nz*nz)
    length = _arc(dx, dy, dz)
    if norm > 0:
        # The in-plane basis is a, (a cross b) cross a. The sign determines which
        # side of the first endpoint contains the perpendicular projection.
        t = (x*(ny*az-nz*ay)+y*(nz*ax-nx*az)+z*(nx*ay-ny*ax))/norm
        along = R * math.atan2(t, x*ax+y*ay+z*az)
        if 0 < along < length:
            distance = R * math.asin(min(1., abs(x*nx+y*ny+z*nz)/norm))
            return distance, along
    first, last = _arc(x-ax, y-ay, z-az), _arc(x-bx, y-by, z-bz)
    if first <= last:
        return first, 0.
    return last, length


@njit
def _refine(queries, vectors, candidates, starts, ids, output):
    base, gaps, offsets, matches = output
    for row, q in enumerate(ids):
        for j in range(starts[row], starts[row+1]):
            i = candidates[j]
            distance, along = _foot(queries[q], vectors[i], vectors[i+1])
            gap = round(distance*UNIT)
            # Capture order is OSM way ID, then position in that way.
            if gap < gaps[q] or (gap == gaps[q] and i+base < matches[q]):
                gaps[q], offsets[q], matches[q] = gap, round(along*UNIT), i+base


@dataclass
class Snaps:
    segment: np.ndarray
    along: np.ndarray
    gap: np.ndarray

    def eligible(self, cap):
        return (self.segment >= 0) & (self.gap <= cap*UNIT)


def _nearest(queries, vectors, indices, half, base, snaps):
    """A midpoint index accelerates an exhaustive search, including long segments and ties."""
    mids = vectors[indices] + vectors[indices+1]
    mids /= np.linalg.norm(mids, axis=1)[:, None]
    tree = cKDTree(mids)
    # Any arc within d metres has its midpoint within d + half-length, by the
    # triangle inequality. Unit-sphere chord times R is no longer than arc length.
    d, first = tree.query(queries, distance_upper_bound=(CAP+half+0.001)/R)
    relevant = np.flatnonzero(d*R <= snaps.gap/UNIT + half + 0.001)
    if not len(relevant):
        return
    output = (base, snaps.gap, snaps.along, snaps.segment)
    _refine(queries, vectors, indices[first[relevant]], np.arange(len(relevant)+1), relevant, output)
    for chunk in range(0, len(relevant), 4096):
        ids = relevant[chunk:chunk+4096]
        radius = (snaps.gap[ids]/UNIT + half + 0.001)/R
        groups = tree.query_ball_point(queries[ids], radius)
        starts = np.cumsum([0, *(len(group) for group in groups)])
        if starts[-1]:
            candidates = np.fromiter((i for group in groups for i in group), dtype=np.intp, count=starts[-1])
            _refine(queries, vectors, indices[candidates], starts, ids, output)


def connect(roads, coords, *, batch=BATCH, progress=None):
    """Return the segment lengths and one deterministic nearest attachment per location."""
    require(len(coords) > 0 and batch > 0, "no coordinates or invalid batch")
    coords = np.asarray(coords, dtype="f8")
    require(coords.shape == (len(coords), 2) and np.all(np.abs(coords) <= (90, 180)), "invalid coordinates")
    vectors = lab._vectors(coords)
    snaps = Snaps(np.full(len(coords), -1), np.zeros(len(coords), dtype="i8"),
                  np.full(len(coords), CAP*UNIT+1))
    size = len(roads["refs"])
    lengths = np.zeros(size, dtype="i8")
    ends = np.cumsum(roads["sizes"], dtype="i8")-1
    allowed = np.repeat(roads["flags"], roads["sizes"]) & graph.SNAP
    allowed[ends] = 0
    for a in range(0, size-1, batch):
        b = min(a+batch, size-1)
        coords_e7 = np.column_stack([roads[k][a:b+1] for k in ("lat", "lon")])
        nodes = lab._vectors(coords_e7/SCALE)
        chord = np.linalg.norm(np.diff(nodes, axis=0), axis=1)
        metres = 2*R*np.arcsin(np.minimum(chord/2, 1.))
        lengths[a:b] = np.rint(metres*UNIT)
        left = np.flatnonzero((allowed[a:b] != 0) & (lengths[a:b] > 0))
        # Bands keep the maximum midpoint radius tight without a length cutoff.
        hi = 64
        while len(left):
            mask = metres[left] <= hi
            group = left[mask]
            if len(group):
                require(metres[group].max() < math.pi*R-1, "ambiguous road arc")
                _nearest(vectors, nodes, group, metres[group].max()/2, a, snaps)
            left = left[~mask]
            hi *= 4
        if progress is not None:
            progress(b, size-1)
    lengths[ends] = 0
    matched = snaps.segment >= 0
    snaps.along[matched] = np.minimum(snaps.along[matched], lengths[snaps.segment[matched]])
    require(np.all(snaps.gap[matched] <= CAP*UNIT) and np.all(snaps.along >= 0), "connector distance")
    return lengths, snaps


@dataclass
class Network:
    """Reverse CSR plus the original geometry positions at both ends of every compact arc."""
    starts: np.ndarray
    tails: np.ndarray
    costs: np.ndarray
    arcs: np.ndarray
    flat: np.ndarray
    offset: np.ndarray
    vertex: np.ndarray
    stops: np.ndarray


def _knots(roads, lengths, snaps):
    refs = roads["refs"]
    # Intersections require shared IDs. Equal coordinates alone never join ways.
    order = np.argsort(refs, kind="stable")
    repeated = np.flatnonzero(np.diff(refs[order]) == 0)
    knot = np.zeros(len(refs), dtype=bool)
    knot[order[repeated]] = True
    knot[order[repeated+1]] = True
    ends = np.cumsum(roads["sizes"], dtype="i8")
    knot[ends-1] = True
    knot[0] = True
    knot[ends[:-1]] = True
    matched = np.flatnonzero(snaps.segment >= 0)
    positions = snaps.segment[matched]
    offset = snaps.along[matched]
    require(np.all(positions < len(lengths)-1) and np.all(offset >= 0)
            and np.all(offset <= lengths[positions]) and np.all(lengths[positions] > 0), "invalid attachment")
    at_end = offset == lengths[positions]
    positions = positions + at_end
    offset[at_end] = 0
    knot[positions[offset == 0]] = True
    nodes = np.flatnonzero(knot)
    _, original = np.unique(refs[nodes], return_inverse=True)
    n = int(original.max())+1
    # Insert virtual junctions in along-arc order. All projections onto the same
    # position of a segment share a vertex, even for one-way travel.
    extra = np.flatnonzero(offset > 0)
    unique, inverse = np.unique(np.column_stack((positions[extra], offset[extra])), axis=0, return_inverse=True)
    require(n+len(unique) < 2**31, "too many road vertices")
    stops = np.full(len(snaps.gap), -1, dtype="i4")
    exact = np.flatnonzero(offset == 0)
    stops[matched[exact]] = original[np.searchsorted(nodes, positions[exact])]
    stops[matched[extra]] = n+inverse
    inserted = np.searchsorted(nodes, unique[:, 0], side="right") + np.arange(len(unique))
    total = len(nodes)+len(inserted)
    standard = np.ones(total, dtype=bool)
    standard[inserted] = False
    flat = np.empty(total, dtype="i8")
    flat[standard], flat[inserted] = nodes, unique[:, 0]
    offsets = np.zeros(total, dtype="i8")
    offsets[inserted] = unique[:, 1]
    vertex = np.empty(total, dtype="i4")
    vertex[standard], vertex[inserted] = original, np.arange(n, n+len(inserted))
    return flat, offsets, vertex, stops


def compact(roads, lengths, snaps):
    """Contract shape nodes without changing the cost or direction between junctions."""
    flat, offset, vertex, stops = _knots(roads, lengths, snaps)
    require(len(vertex) < 2**31, "too many road junctions")
    ends = np.cumsum(roads["sizes"], dtype="i8")
    along = np.cumsum(lengths, dtype="i8")[flat] - lengths[flat] + offset
    cost = np.diff(along)
    # Do not connect the last reference of one polyline to the first of the next.
    parts = np.searchsorted(ends, flat, side="right")
    flags = roads["flags"][parts[:-1]].copy()
    flags[parts[1:] != parts[:-1]] = 0
    forward = np.flatnonzero(flags & graph.FORWARD)
    reverse = np.flatnonzero(flags & graph.REVERSE)
    heads = np.concatenate([vertex[forward+1], vertex[reverse]])
    tails = np.concatenate([vertex[forward], vertex[reverse+1]])
    costs = np.concatenate([cost[forward], cost[reverse]])
    arcs = np.concatenate([forward+1, -reverse-1]).astype("i4")
    require(np.all(costs >= 0), "negative road length")
    order = np.argsort(heads, kind="stable")
    starts = np.empty(int(vertex.max())+2, dtype="i8")
    starts[0] = 0
    np.cumsum(np.bincount(heads, minlength=len(starts)-1), out=starts[1:])
    return Network(starts, tails[order], costs[order], arcs[order], flat, offset, vertex, stops)


@njit
def _dijkstra(starts, tails, costs, arcs, sites, connectors, strict_ranks):
    """Settle two different destination IDs per limit, including co-located IDs.

    An eligible destination outside the top two of the stricter subset is
    also outside the top two of the full set. The converse need not hold.
    For a strict candidate, prune on the strict pair only. Each heap entry
    then suffices for both limits, with identical cost, ID order and next hop.
    """
    n = len(starts)-1
    shape = (n, 4 if len(strict_ranks) else 2)
    labels = np.full(shape, -1, dtype=np.int32)
    dist = np.full(shape, -1, dtype=np.int64)
    onward = np.zeros(shape, dtype=np.int32)
    heap = [(np.int64(0), np.int64(0), np.int64(0), np.int64(0)) for _ in range(0)]
    for rank in range(len(sites)):
        heappush(heap, (connectors[rank], np.int64(rank), np.int64(sites[rank]), np.int64(0)))
    while heap:
        d, rank, v, arc = heappop(heap)
        strict = strict_ranks[rank] if len(strict_ranks) else -1
        col = 2 if strict >= 0 else 0
        key = strict if strict >= 0 else rank
        if labels[v, col+1] >= 0 or labels[v, col] == key:
            continue
        if strict >= 0:
            slot = 2 + int(labels[v, 2] >= 0)
            labels[v, slot], dist[v, slot], onward[v, slot] = strict, d, arc
        if labels[v, 1] < 0:
            slot = int(labels[v, 0] >= 0)
            labels[v, slot], dist[v, slot], onward[v, slot] = rank, d, arc
        # A third label cannot outrank either of the two better labels on any
        # incoming arc. Propagate each distinct settled label just once.
        for e in range(starts[v], starts[v+1]):
            u = tails[e]
            if labels[u, col+1] < 0 and labels[u, col] != key:
                heappush(heap, (d+costs[e], rank, np.int64(u), np.int64(arcs[e])))
    return labels, dist, onward


def solve_limits(network, snaps, targets, cap, tighter=None):
    """Point offsets must be in observation-ID order. Ranks are local to each subset."""
    require(0 < cap <= CAP and (tighter is None or 0 < tighter < cap)
            and len(np.unique(targets)) == len(targets), "invalid road destinations")
    require(all(0 <= i < len(network.stops) for i in targets), "unknown destination")
    selected = np.array(targets, dtype="i8")
    selected = selected[snaps.eligible(cap)[selected]]
    stops = network.stops[selected]
    require(np.all((stops >= 0) & (stops < len(network.starts)-1)), "destination without vertex")
    connectors = snaps.gap[selected]
    ranks = np.empty(0, dtype="i4")
    if tighter is not None:
        keep = connectors <= tighter*UNIT
        ranks = np.where(keep, np.cumsum(keep)-1, -1).astype("i4")
    arrays = _dijkstra(network.starts, network.tails, network.costs, network.arcs, stops, connectors, ranks)
    solutions = {cap: (selected, tuple(a[:, :2] for a in arrays))}
    if tighter is not None:
        solutions[tighter] = selected[keep], tuple(a[:, -2:] for a in arrays)
    return solutions


def solve(network, snaps, targets, cap):
    """Single-limit reference for independent replay."""
    return solve_limits(network, snaps, targets, cap)[cap]


@njit
def _root(parents, v):
    while parents[v] >= 0:
        if parents[parents[v]] >= 0:
            parents[v] = parents[parents[v]]
        v = parents[v]
    return v


@njit
def _components(starts, tails, stops):
    """Weak connectivity answers whether ignoring all direction rules would restore a path."""
    parents = np.full(len(starts)-1, -1, dtype=np.int32)
    for v in range(len(parents)):
        a = _root(parents, v)
        for e in range(starts[v], starts[v+1]):
            b = _root(parents, tails[e])
            if a == b:
                continue
            if parents[b] < parents[a]:
                a, b = b, a
            parents[a] += parents[b]
            parents[b] = a
    roots = np.full(len(stops), -1, dtype=np.int32)
    for i in range(len(stops)):
        if stops[i] >= 0:
            roots[i] = _root(parents, stops[i])
    return roots, parents


def components(network):
    roots, parents = _components(network.starts, network.tails, network.stops)
    attached = roots >= 0
    used, groups = np.unique(roots[attached], return_inverse=True)
    roots[attached] = groups
    return roots, (-parents[used]).tolist()


@dataclass
class Locations:
    points: dict
    groups: dict
    catalog: list
    inventories: dict
    offsets: dict
    ids: np.ndarray
    coordinates: list


def locations(data):
    catalog = net._unpack(data["catalog"])
    points, groups, inventories = {}, {}, {}
    coords = []
    for level in lab.LEVELS:
        origins = net._unpack(data["access"][level]["points"])
        require(sum(p[1] for p in origins) == lab.TOTAL, "population changed")
        points[level] = origins
        groups[level] = np.arange(len(coords), len(coords)+len(origins))
        coords.extend(row[2:] for row in origins)
    counts = data["meta"]["access"]["eligible"]
    for role in model.ROLES:
        chosen = [j for j, row in enumerate(catalog) if paths._eligible(row, role)]
        chosen.sort(key=lambda j: catalog[j][0])
        require(len(chosen) == (591 if role == "ov_explicit" else counts[role])
                and len({catalog[j][0] for j in chosen}) == len(chosen), "invalid inventory")
        inventories[role] = chosen
    ids = sorted(set().union(*inventories.values()))
    start = len(coords)
    mapping = {j: start+i for i, j in enumerate(ids)}
    coords.extend(catalog[j][5] for j in ids)
    return Locations(points, groups, catalog, inventories, mapping,
                     np.array([-1]*start+ids, dtype="i8"), coords)


def _street_approaches(roads, coords, groups, lengths, snaps):
    """Also locate the nearest non-service street for every center that picked a service road.

    This is a second origin scenario. All destinations keep their original attachment.
    Adding both positions to the same graph splits arcs without adding any connection
    between them. The solver never gets a free choice of which origin to use.
    """
    ends = np.cumsum(roads["sizes"], dtype="i8")
    service = roads["classes"] == graph.LOCAL.index("service")
    tests = {}
    queries = []
    for level, group in groups.items():
        segments = snaps.segment[group]
        indices = np.flatnonzero((segments >= 0) & service[np.searchsorted(ends, segments, side="right")])
        start = len(coords)+len(queries)
        tests[level] = (indices, np.arange(start, start+len(indices)))
        queries.extend(coords[q] for q in group[indices])
    if not queries:
        return snaps, tests
    flags = roads["flags"].copy()
    flags[service] &= graph.BOTH
    distances, alternate = connect(dict(roads, flags=flags), queries)
    require(np.array_equal(distances, lengths), "street test changed road lengths")
    for level, (indices, added) in tests.items():
        original = groups[level][indices]
        require(np.all(alternate.gap[added-len(coords)] >= snaps.gap[original]),
                "excluding service roads shortened an approach")
    return Snaps(np.concatenate((snaps.segment, alternate.segment)), np.concatenate((snaps.along, alternate.along)),
                 np.concatenate((snaps.gap, alternate.gap))), tests


def _connections(roads, locations, snaps, groups, sizes, tests):
    """Millimetres rounded up preserve both inclusive connector thresholds exactly."""
    attached = np.flatnonzero(snaps.segment >= 0)
    parts = np.searchsorted(np.cumsum(roads["sizes"], dtype="i8"), snaps.segment[attached], side="right")
    require(np.all(roads["flags"][parts] & graph.SNAP), "attachment on through road")
    connections = [None]*len(snaps.gap)
    for q, part in zip(attached, parts, strict=True):
        connections[q] = [int((snaps.gap[q]+999)//1000), int(roads["ways"][part]),
                          int(roads["classes"][part]), int(roads["flags"][part] & graph.BOTH), int(groups[q])]
    markers = [None]*len(locations.catalog)
    for j, i in locations.offsets.items():
        markers[j] = connections[i]
    result = dict(markers=net._pack(markers), sizes=net._pack(sizes), streets={})
    for level, ids in locations.groups.items():
        result[level] = net._pack([connections[i] for i in ids])
        indices, positions = tests[level]
        result["streets"][level] = net._pack([[int(i), connections[q]]
                                              for i, q in zip(indices, positions, strict=True)])
    return result


def _pairs(network, snaps, locations, solution, ids, cap):
    selected, (labels, dist, _) = solution
    accepted = np.flatnonzero(snaps.eligible(cap)[ids])
    vertices = network.stops[ids[accepted]]
    require(np.all(vertices >= 0), "origin without vertex")
    pairs = np.full((len(ids), 4), -1, dtype="i8")
    for k in range(2):
        ranks = labels[vertices, k]
        has = ranks >= 0
        positions = accepted[has]
        pairs[positions, 2*k] = locations.ids[selected[ranks[has]]]
        total = dist[vertices[has], k] + snaps.gap[ids[positions]]
        pairs[positions, 2*k+1] = (total+UNIT//2)//UNIT
    require(np.all((pairs[:, 2] < 0) | ((pairs[:, 1] >= 0) & (pairs[:, 1] <= pairs[:, 3])
                                      & (pairs[:, 0] != pairs[:, 2]))), "invalid road backup")
    return [[None if v < 0 else v for v in row] for row in pairs.tolist()]


def _point(roads, lengths, flat, offset):
    if offset == 0:
        return [int(roads[k][flat])/SCALE for k in ("lat", "lon")]
    a, b = lab._vectors(np.column_stack([roads[k][flat:flat+2] for k in ("lat", "lon")])/SCALE)
    x, y, z = math.sin((lengths[flat]-offset)/(R*UNIT))*a + math.sin(offset/(R*UNIT))*b
    return [math.degrees(math.atan2(z, math.hypot(x, y))), math.degrees(math.atan2(y, x))]


def _geometry(roads, lengths, network, i):
    a, b = network.flat[i:i+2]
    x, y = network.offset[i:i+2]
    shape = [_point(roads, lengths, a, x)]
    shape.extend(np.column_stack([roads[k][a+1:b+int(y > 0)] for k in ("lat", "lon")])/SCALE)
    shape.append(_point(roads, lengths, b, y))
    return shape


def _context(roads, lengths, network, chain, used):
    """A bounded backdrop of incoming side roads, without inventing segments or junctions."""
    from shapely.geometry import LineString
    pending = deque(chain[::max(1, len(chain)//140)])
    visited = set(chain)
    lines = []
    budget = 800
    limit = len(used)+1000
    while pending and budget >= 2 and len(used) < limit:
        v = pending.popleft()
        for e in range(network.starts[v], network.starts[v+1]):
            edge = abs(int(network.arcs[e]))-1
            if edge in used:
                continue
            used.add(edge)
            other = int(network.tails[e])
            if other not in visited:
                visited.add(other)
                pending.append(other)
            shape = _geometry(roads, lengths, network, edge)
            if len(shape) > 2:
                shape = LineString(shape).simplify(.00025, preserve_topology=False).coords
            if len(shape) <= budget:
                lines.append([round(float(c)*100000) for p in shape for c in p])
                budget -= len(shape)
    return lines


@dataclass
class RoadMap:
    roads: dict
    lengths: np.ndarray
    ends: np.ndarray
    network: Network
    snaps: Snaps
    groups: np.ndarray


def _shape(mapping, solution, origin, *, context=False):
    """Reconstruct a real chain for inspection and verify every directed hop and cost."""
    from shapely.geometry import LineString
    roads, lengths, ends = mapping.roads, mapping.lengths, mapping.ends
    network, snaps = mapping.network, mapping.snaps
    selected, (labels, costs, onward) = solution
    v = network.stops[origin]
    rank = labels[v, 0]
    require(rank >= 0, "missing example path")
    expected, destination = costs[v, 0], selected[rank]
    distance = 0
    by_class = Counter()
    points = []
    seen = set()
    chain, used = [], set()
    while True:
        require(v not in seen, "cyclic road witness")
        seen.add(v)
        chain.append(v)
        slot = int(labels[v, 0] != rank)
        require(labels[v, slot] == rank and distance+costs[v, slot] == expected, "broken road witness")
        step = int(onward[v, slot])
        if step == 0:
            break
        i = abs(step)-1
        used.add(i)
        a, b = network.flat[i:i+2]
        x, y = network.offset[i:i+2]
        part = np.searchsorted(ends, a, side="right")
        require(b < ends[part] and (roads["flags"][part] & (1 if step > 0 else 2)), "wrong direction")
        length = int(lengths[a:b].sum()+y-x)
        distance += length
        by_class[int(roads["classes"][part])] += length
        shape = _geometry(roads, lengths, network, i)
        if step < 0:
            shape.reverse()
        require(network.vertex[i+int(step < 0)] == v, "wrong arc origin")
        v = network.vertex[i+int(step > 0)]
        points.extend(shape if not points else shape[1:])
    require(v == network.stops[destination] and distance + snaps.gap[destination] == expected, "wrong endpoint")
    if not points:
        # Two different approaches can meet at one vertex. Retain the meeting
        # point so the map does not draw a direct line between the two markers.
        foot = _point(roads, lengths, snaps.segment[origin], snaps.along[origin])
        points = [[round(c, 5) for c in foot]]
    elif len(points) > 1:
        # Geometry is illustrative only. Costs always use every original arc.
        lines = LineString(points).simplify(0.0002, preserve_topology=False)
        points = [[round(lat, 5), round(lon, 5)] for lat, lon in lines.coords]
    return dict(line=points, backdrop=_context(roads, lengths, network, chain, used) if context else [],
                by_class_m={str(k): round(v/UNIT) for k, v in by_class.items()},
                road_m=round(int(distance)/UNIT), vertices=len(seen))


def _examples(mapping, solution, points, group, pairs, direct):
    """Choose a conspicuous, inspectable detour in each state for each screen and scale."""
    picks = {}
    for i, (p, (j, road, *_), (_, air, *_)) in enumerate(zip(points, pairs, direct, strict=True)):
        if j is None or not (air < road <= net.MILE_METRES*100):
            continue
        # Avoid tiny denominators and outliers from nearly coincident records.
        if air <= 10*net.MILE_METRES:
            key = p[0][:2]
            score = (road-air)*p[1]
            if key not in picks or score > picks[key][0]:
                picks[key] = (score, i)
    return {points[i][0]: _shape(mapping, solution, group[i], context=True)
            for _, i in picks.values()}


def _screen(mapping, locations, data, role, tests):
    chosen = locations.inventories[role]
    targets = [locations.offsets[j] for j in chosen]
    network, snaps = mapping.network, mapping.snaps
    result, counts = {"components": {}}, {}
    wide, streets = {}, {}
    markers = {j: {"id": locations.catalog[j][0]} for j in chosen}
    print(f"Solving {role} at {model.CAPS} m", file=sys.stderr, flush=True)
    solutions = solve_limits(network, snaps, targets, *model.CAPS)
    for cap in model.CAPS:
        solution = solutions[cap]
        counts[str(cap)] = len(solution[0])
        by_group = Counter(mapping.groups[solution[0]].tolist())
        result["components"][str(cap)] = net._pack(sorted(by_group.items()))
        for level, group in locations.groups.items():
            points = locations.points[level]
            pairs = _pairs(network, snaps, locations, solution, group, cap)
            other = _pairs(network, snaps, locations, solution, tests[level][1], cap)
            if cap == CAP:
                block = dict(nearest=net._pack(pairs), streets=dict(nearest=net._pack(other)))
                wide[level] = pairs
                streets[level] = other
                if role == "ov_explicit":
                    positions = lab._vectors([p[2:] for p in points])
                    sites = lab._vectors([locations.catalog[j][5] for j in chosen])
                    direct = lab._pairs(positions, dict(zip(chosen, sites, strict=True)), chosen, markers)
                    block["direct"] = net._pack(direct)
                else:
                    direct = net._unpack(data["access"][level][role])
                block["examples"] = net._pack(_examples(mapping, solution, points, group, pairs, direct))
                indices, positions = tests[level]
                alternate = pairs.copy()
                for i, pair in zip(indices, other, strict=True):
                    alternate[i] = pair
                entries = group.copy()
                entries[indices] = positions
                block["streets"]["examples"] = net._pack(_examples(mapping, solution, points, entries, alternate, direct))
                result[level] = block
            else:
                changes = [[i, *row] for i, row in enumerate(pairs) if row != wide[level][i]]
                result[level]["tight"] = net._pack(changes)
                changes = [[i, *row] for i, row in enumerate(other) if row != streets[level][i]]
                result[level]["streets"]["tight"] = net._pack(changes)
    return result, counts


def measure(folder, graph_pin, atlas, atlas_pin, output):
    """Every output digest is tied to both the network revision and the exact census/catalog joins."""
    graph.osm._lane(output)
    require(not output.exists(), "destination exists")
    index = graph.manifest(folder, graph_pin)
    data = paths._read(atlas, atlas_pin)
    binding = model.binding(data)
    loc = locations(data)
    print(f"Reading road graph for {len(loc.coordinates):,} locations", file=sys.stderr, flush=True)
    roads = graph.load(folder, graph_pin)
    def progress(done, total):
        if done == total or done % (5*BATCH) == 0:
            print(f"Checked road positions {done:,} / {total:,}", file=sys.stderr, flush=True)

    print("Projecting onto road segments", file=sys.stderr, flush=True)
    lengths, snaps = connect(roads, loc.coordinates, progress=progress)
    print("Checking center approaches without service roads", file=sys.stderr, flush=True)
    snaps, tests = _street_approaches(roads, loc.coordinates, loc.groups, lengths, snaps)
    print("Contracting shape points", file=sys.stderr, flush=True)
    network = compact(roads, lengths, snaps)
    groups, sizes = components(network)
    mapping = RoadMap(roads, lengths, np.cumsum(roads["sizes"], dtype="i8"), network, snaps, groups)
    site.new_output(output, folder, atlas)
    files = {}

    def save(key, part):
        files[key] = site.write_new(output / (key+".json"), site.encoded(part))

    save("connections", _connections(roads, loc, snaps, groups, sizes, tests))
    stats = dict(vertices=len(network.starts)-1, directed_arcs=len(network.arcs), attached={},
                 service_origins={level: len(rows) for level, (rows, _) in tests.items()},
                 components_with_locations=len(sizes), projected_metres=(int(lengths.sum())+UNIT//2)//UNIT)
    print(f'{stats["vertices"]:,} vertices and {stats["directed_arcs"]:,} directed arcs',
          file=sys.stderr, flush=True)
    for role in model.ROLES:
        block, counts = _screen(mapping, loc, data, role, tests)
        stats["attached"][role] = counts
        save(role, block)
    manifest = dict(method=model.METHOD, graph_sha256=graph_pin, graph_totals=index["totals"],
                    rights=graph.osm.RIGHTS, graph_source=index["source"], policy=graph.POLICY,
                    binding=binding, stats=stats, files=files)
    digest = site.write_new(output / "index.json", site.encoded(manifest))
    require(digest == model.CAPTURE, "national road distances changed")
    return dict(index_sha256=digest, stats=stats)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("graph", type=Path)
    parser.add_argument("graph_pin")
    parser.add_argument("atlas", type=Path)
    parser.add_argument("atlas_pin")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    try:
        report = measure(args.graph, args.graph_pin, args.atlas, args.atlas_pin, args.output)
    except (ValueError, OSError, KeyError, IndexError, TypeError, RuntimeError, ImportError, OverflowError) as exc:
        parser.error(f"road measurement failed ({type(exc).__name__})")
    sys.stdout.buffer.write(site.encoded(report))
