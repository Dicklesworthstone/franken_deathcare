"""Checked random access to directed road geometry. No network, routing service or GIS dependency."""
from collections import Counter, OrderedDict
from contextlib import contextmanager
from dataclasses import dataclass
import gzip
import hashlib
from heapq import heappop, heappush
from hmac import compare_digest
from itertools import pairwise
import struct
import sys

import us_journey_model as model
from us_roads import graph, require, site

MAGIC = b"FDCRD001"
UNIT = 1_000_000
STEP = 8192
LIMIT = 32*1024**2
FILE = "roads.fdc"
CAPTURE = "ec9bd64dcaf3723509b23c95395943248f90a144c83874551e3b52801394b7c4"
SCALE = graph.POLICY["scale"]
METHOD = dict(schema=1, closure="Omit every directed arc with a selected OSM way ID on both legs. "
              "Keep the same two listing IDs, approach points and approach costs. "
              "Recompute both shortest distances up to the selected leg limits.",
              detail="Counts shared road length once per original span. The intermediate approach is separate.",
              limits="Only the inspected pair changes. A different permitted trip can have the same length. "
                     "No observed blockage, permission, navigation, passability or timing claim.")


def validate(info, pin, projection):
    """The field edition binds both the chunk directory and the order of the three attachment arrays."""
    require(sys.byteorder == "little" and compare_digest(site.digest(site.encoded(info)), pin),
            "wrong road detail edition")
    m = info["meta"]
    require(m["file"] == FILE and m["schema"] == 1 and m["projection"] == projection
            and m["graph"] == graph.CAPTURE and m["rights"] == graph.osm.RIGHTS and m["policy"] == graph.POLICY
            and m["step"] == STEP and m["scale"] == SCALE and m["unit"] == UNIT
            and m["classes"] == list(graph.KINDS), "incompatible road detail")
    require(0 < info["header"][0] <= LIMIT and len(info["blocks"]) == (m["vertices"]+STEP-1)//STEP
            and all(0 < size <= LIMIT and 0 < body <= LIMIT and len(digest) == 64
                    for size, body, digest in info["blocks"])
            and info["bytes"] == info["header"][0]+sum(b[0] for b in info["blocks"]), "invalid road directory")


def verify(source, info, destination=None):
    """Authenticate the entire file in order and optionally make an exclusive new copy during assembly."""
    site._regular(source)
    require(source.stat().st_size == info["bytes"], "wrong road detail length")
    state = hashlib.sha256()
    with source.open("rb") as src:
        for n, *_, pin in (info["header"], *info["blocks"]):
            payload = src.read(n)
            require(len(payload) == n and compare_digest(site.digest(payload), pin), "road detail block digest mismatch")
            if destination is not None:
                require(destination.write(payload) == n, "short road detail copy")
            state.update(payload)
        require(not src.read(1) and compare_digest(state.hexdigest(), info["sha256"]), "road detail digest mismatch")


@dataclass
class Block:
    ptr: memoryview
    xy: memoryview
    edges: memoryview
    bends: memoryview

    @classmethod
    def decode(cls, data, size, expected):
        require(16 <= len(data) == size <= LIMIT and size % 4 == 0, "wrong road block length")
        words = memoryview(data).cast("I")
        n, m = words[0], words[1]
        start, end = 3+3*n, 3+3*n+6*m
        require(0 < n == expected <= STEP and end < len(words) and words[2] == 0 and words[2+n] == m
                and len(words) == end+1+2*words[end], "wrong road block dimensions")
        ptr = words[2:3+n]
        bends = words[start+5:end:6]
        require(all(a <= b for a, b in pairwise(ptr)), "unordered vertex offsets")
        require((not m and not words[end]) or (m and not bends[0] and bends[-1] <= words[end]
                and all(a <= b for a, b in pairwise(bends))), "invalid intermediate point offsets")
        signed = memoryview(data).cast("i")
        return cls(ptr, signed[3+n:start], words[start:end+1], signed[end+1:])

    def coordinate(self, v):
        i = 2*(v % STEP)
        require(v >= 0 and i < len(self.xy), "unknown road coordinate")
        lat, lon = self.xy[i:i+2]
        return [lat/SCALE, lon/SCALE]

    def incoming(self, v):
        """Walk whole six-word edge records in the verified offset range for this vertex."""
        slot = v % STEP
        require(v >= 0 and slot < len(self.ptr)-1, "unknown road vertex")
        start, stop = self.ptr[slot:slot+2]
        for k in range(6*start, 6*stop, 6):
            tail, low, high, way = self.edges[k:k+4]
            yield k, tail, low+((high & 65535) << 32), way


class Reader:
    """Keep a bounded cache. Validate each selected block before decompressing it."""

    def __init__(self, stream, info):
        self.stream = stream
        self.info = info
        n, key = info["header"]
        header = stream.read(n)
        require(len(header) == n and compare_digest(site.digest(header), key) and header[:8] == MAGIC,
                "wrong road detail header")
        count = struct.unpack_from("<I", header, 8)[0]
        require(site.decode(header[12:12+count]) == info["meta"], "road detail header mismatch")
        self.links = memoryview(header)[12+count+(-count)%4:].cast("I")
        require(len(self.links) == 2*sum(info["meta"]["links"]), "wrong number of road detail links")
        self.offsets = [n]
        for size, _, _ in info["blocks"]:
            self.offsets.append(self.offsets[-1]+size)
        require(stream.seek(0, 2) == self.offsets[-1] == info["bytes"], "wrong road detail size")
        self.cache = OrderedDict()
        self.cache_size = 0

    def link(self, pos):
        require(0 <= 2*pos < len(self.links), "unknown attachment")
        v, gap = self.links[2*pos:2*pos+2]
        require(v < self.info["meta"]["vertices"] and gap <= 1000*UNIT, "missing road attachment")
        return v, gap

    def block(self, v):
        require(0 <= v < self.info["meta"]["vertices"], "unknown road vertex")
        key = v//STEP
        if key not in self.cache:
            length, size, digest = self.info["blocks"][key]
            self.stream.seek(self.offsets[key])
            payload = self.stream.read(length)
            require(len(payload) == length and compare_digest(site.digest(payload), digest), "road detail block mismatch")
            n = min(STEP, self.info["meta"]["vertices"]-key*STEP)
            chunk = Block.decode(gzip.decompress(payload), size, n)
            self.cache[key] = chunk
            self.cache_size += size
            while self.cache_size > 192*1024**2 and len(self.cache) > 1:
                old, _ = self.cache.popitem(last=False)
                self.cache_size -= self.info["blocks"][old][1]
        return self.cache[key]

    def path(self, origin, target, limit, excluded=frozenset()):
        """Reverse Dijkstra. Equal-cost alternatives keep the first discovery in vertex and arc order."""
        start, entry = self.link(origin)
        finish, exit_gap = self.link(target)
        bound = limit*UNIT+UNIT//2-1-entry-exit_gap
        costs, via, heap = {finish: 0}, {}, [(0, finish)]
        while heap:
            d, v = heappop(heap)
            if d > bound:
                break
            if d != costs[v]:
                continue
            if v == start:
                return self._path(via, start, finish, d, entry, exit_gap, excluded)
            for k, tail, cost, way in self.block(v).incoming(v):
                alt = d+cost
                if alt < costs.get(tail, bound+1) and way not in excluded:
                    costs[tail] = alt
                    via[tail] = v, k
                    heappush(heap, (alt, tail))
        return None

    def nearest(self, starts, destinations, limit, excluded):
        """Nearest remaining endpoint from each first stop, including approaches and exact rank ties."""
        starts = tuple(starts)
        goals = {self.link(start)[0] for start in starts}
        costs, heap = {}, []
        cap = limit*UNIT+UNIT//2-1
        for target in destinations:
            vertex, gap = self.link(target)
            if (gap, target) < costs.get(vertex, (cap+1, 0)):
                costs[vertex] = gap, target
                heappush(heap, (gap, target, vertex))
        while heap and goals:
            d, key, v = heappop(heap)
            if (d, key) != costs[v]:
                continue
            goals.discard(v)
            for _, tail, cost, way in self.block(v).incoming(v):
                alt = d+cost
                if way not in excluded and (alt, key) < costs.get(tail, (cap+1, 0)):
                    costs[tail] = alt, key
                    heappush(heap, (alt, key, tail))
        result = {}
        for i in starts:
            v, gap = self.link(i)
            if v in costs and costs[v][0]+gap <= cap:
                d, key = costs[v]
                result[i] = (key, (d+gap+UNIT//2)//UNIT)
        return result

    def _path(self, via, start, finish, distance, entry, exit_gap, excluded):
        line = [self.block(start).coordinate(start)]
        v, spent = start, 0
        parts, visits, by_class = [], set(), Counter()
        while v != finish:
            require(v not in visits, "cyclic road detail")
            visits.add(v)
            u, k = via[v]
            b = self.block(u)
            tail, low, high, way, span, begin = b.edges[k:k+6]
            end = b.edges[k+11] if k+11 < len(b.edges) else b.edges[-1]
            require(tail == v and way not in excluded and 0 <= begin <= end <= len(b.bends)//2,
                    "road detail witness mismatch")
            kind = graph.KINDS[(high >> 16) & 255]
            cost = low+((high & 65535) << 32)
            by_class[kind] += cost
            parts.append(dict(way=way, span=span, reverse=bool(high & (1 << 24)), road_class=kind,
                              two_way=bool(high & (1 << 25)), micrometres=cost, point=len(line)-1))
            spent += cost
            line.extend([lat/SCALE, lon/SCALE] for lat, lon in
                        zip(b.bends[2*begin:2*end:2], b.bends[2*begin+1:2*end:2], strict=True))
            line.append(b.coordinate(u))
            v = u
        require(spent == distance, "incorrect road witness length")
        return dict(metres=(distance+entry+exit_gap+UNIT//2)//UNIT, road_um=distance,
                    approaches_um=[entry, exit_gap], vertices=len(parts)+1, road_class_um=dict(by_class),
                    line=line, arcs=parts)


@contextmanager
def open_graph(path, info):
    site._regular(path)
    with path.open("rb") as stream:
        yield Reader(stream, info)


def _summary(legs, budget, detailed):
    shared = opposite = None
    by_way = {}
    if all(legs):
        used = {r["span"]: r for r in legs[0]["arcs"]}
        shared = opposite = 0
        for r in legs[1]["arcs"]:
            if r["span"] in used:
                prior = used[r["span"]]
                require(prior["way"] == r["way"] and prior["micrometres"] == r["micrometres"],
                        "inconsistent shared road span")
                shared += r["micrometres"]
                if prior["reverse"] != r["reverse"]:
                    opposite += r["micrometres"]
    for i, leg in enumerate(legs):
        if leg:
            for part in leg["arcs"]:
                row = by_way.setdefault(part["way"], dict(way=part["way"], road_class=part["road_class"],
                                                          first_um=0, second_um=0))
                row["second_um" if i else "first_um"] += part["micrometres"]
    ways = sorted(by_way.values(), key=lambda r: (-r["first_um"]-r["second_um"], r["way"]))
    total = sum(leg["metres"] for leg in legs) if all(legs) else None
    if not detailed:
        legs = [{k: v for k, v in leg.items() if k not in ("arcs", "line")} if leg else None for leg in legs]
    return dict(legs=legs, total_m=total, within=total is not None and total <= budget,
                shared_um=shared, opposite_direction_um=opposite, ways=ways)


def _select(study, rule, code, home, endpoint, surviving):
    require((home is None and endpoint is None) or (home and endpoint), "specify both listing IDs or neither")
    selected, lost, _ = model._scenario(study, rule)
    options, live, airline = model._transfers(study, rule, selected, lost)
    first, _, budget = rule.limits
    for i, county, state in study.scope(rule):
        if study.points[i][0] != code:
            continue
        entries = list(model._entries(study, rule, selected, i, state, first))
        if home:
            p = next(((h, a, j, b) for h, a in entries if study.homes[h][0] == home
                      for j, b in options.get(h, ()) if study.ends[j][0] == endpoint and a+b <= budget), None)
        else:
            row, _ = model._evaluate(entries, options, live, lost[model.HOME], airline, budget, rule.priority)
            p = row.after if surviving else row.main
        require(p is not None, "pair outside the selected limits")
        off = [p[0] in lost[model.HOME], p[2] in lost[model.END]]
        require(not surviving or not any(off), "selected pair is suspended")
        candidates = {}
        for h, a in entries:
            if h not in lost[model.HOME]:
                ends = {j: b for j, b in options.get(h, ()) if a+b <= budget and j not in lost[model.END]}
                if ends:
                    candidates[h] = a, ends
        return study.entry(i, rule)[0], county, p, off, candidates
    raise ValueError("unknown center or outside scope")


def _alternatives(reader, study, entry, rule, candidates, blocked):
    # A closure can only remove pairs. The original eligible set bounds both searches.
    a, b, _ = reader.info["meta"]["links"]
    first, second, joint = rule.limits
    ends = {a+b+j for _, choices in candidates.values() for j in choices}
    nearest = reader.nearest([a+h for h in candidates], ends, second, blocked)
    options = []
    for h, (old, transfers) in candidates.items():
        if a+h not in nearest:
            continue
        dest, cost = nearest[a+h]
        leg = reader.path(entry, a+h, min(first, joint-cost), blocked)
        if leg:
            j = dest-a-b
            require(j in transfers and cost >= transfers[j] and leg["metres"] >= old,
                    "road loss created a new option")
            exact = leg["road_um"]+sum(leg["approaches_um"])
            total = leg["metres"]+cost
            order = (total if rule.priority == "total" else 0, exact, h)
            options.append((order, model._path(study, (h, leg["metres"], j, cost))))
    rows = [row for _, row in sorted(options)]
    return dict(original_pairs=sum(len(x) for _, x in candidates.values()), original_first_stops=len(candidates),
                remaining_first_stops=len(rows), best_by_first=rows, selected=rows[0] if rows else None,
                method="Keep all listing suspensions. For each viable first stop give its nearest surviving "
                       "endpoint after the same way exclusions. No competition for capacity.")


def trace(reader, study, rule, origin, home=None, endpoint=None, surviving=False, avoid=(), detailed=False,
          reconsider=False):
    """Inspect a qualifying pair, with an optional re-solve omitting ways on its baseline path."""
    require(isinstance(origin, str) and origin, "a Census origin is required")
    require(len(set(avoid)) == len(avoid) and all(type(k) is int and k > 0 for k in avoid),
            "invalid way selection")
    require(not reconsider or avoid, "choose a road exclusion before testing alternatives")
    entry, county, pair, off, candidates = _select(study, rule, origin, home, endpoint, surviving)
    a, b, c = reader.info["meta"]["links"]
    require(a == len(study.first.ptr)-1 and b == len(study.homes) and c == len(study.ends),
            "wrong road link counts")
    h, d, j, m = pair
    first, second, budget = rule.limits
    one, two = a+h, a+b+j
    legs = [reader.path(entry, one, d), reader.path(one, two, m)]
    require(all(legs) and [leg["metres"] for leg in legs] == [d, m], "reconstructed distance differs")
    original = _summary(legs, budget, detailed)
    change = None
    if avoid:
        blocked = frozenset(avoid)
        require(blocked <= {r["way"] for r in original["ways"]}, "way is absent from both legs")
        after = [reader.path(entry, one, first, blocked), reader.path(one, two, second, blocked)]
        require(all(x is None or x["metres"] >= cost for x, cost in zip(after, (d, m), strict=True)),
                "road loss shortened a trip")
        change = _summary(after, budget, detailed)
    alternatives = _alternatives(reader, study, entry, rule, candidates, frozenset(avoid)) if reconsider else None
    return dict(origin=origin, county=county, settings=vars(rule), selected=model._path(study, pair),
                alternatives=alternatives,
                suspended=off, experiment=METHOD, intact=original, avoid=list(avoid), after=change)
