"""Checked random access to directed road geometry. No network, routing service or GIS dependency."""
from collections import Counter, OrderedDict
from contextlib import contextmanager
from dataclasses import dataclass
import gzip
import hashlib
from heapq import heappop, heappush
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
    require(sys.byteorder == "little" and site.digest(site.encoded(info)) == pin, "wrong road detail edition")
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
            require(len(payload) == n and site.digest(payload) == pin, "road detail block digest mismatch")
            if destination is not None:
                require(destination.write(payload) == n, "short road detail copy")
            state.update(payload)
        require(not src.read(1) and state.hexdigest() == info["sha256"], "road detail digest mismatch")


@dataclass
class Block:
    ptr: memoryview
    xy: memoryview
    edges: memoryview
    bends: memoryview

    @classmethod
    def decode(cls, data, size, expected):
        require(len(data) == size and len(data) % 4 == 0, "wrong road block length")
        words = memoryview(data).cast("I")
        n, m = words[0], words[1]
        start, end = 3+3*n, 3+3*n+6*m
        require(n == expected and end < len(words) and words[2] == 0 and words[2+n] == m
                and len(words) == end+1+2*words[end], "wrong road block dimensions")
        signed = memoryview(data).cast("i")
        return cls(words[2:3+n], signed[3+n:start], words[start:end+1], signed[end+1:])

    def coordinate(self, v):
        i = 2*(v % STEP)
        return [self.xy[i]/SCALE, self.xy[i+1]/SCALE]


class Reader:
    """Keep a bounded cache. Validate each selected block before decompressing it."""

    def __init__(self, stream, info):
        self.stream = stream
        self.info = info
        n, key = info["header"]
        header = stream.read(n)
        require(len(header) == n and site.digest(header) == key and header[:8] == MAGIC, "wrong road detail header")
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
        key = v//STEP
        if key not in self.cache:
            length, size, digest = self.info["blocks"][key]
            self.stream.seek(self.offsets[key])
            payload = self.stream.read(length)
            require(len(payload) == length and site.digest(payload) == digest, "road detail block mismatch")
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
            b = self.block(v)
            t = v % STEP
            edges = b.edges
            for k in range(6*b.ptr[t], 6*b.ptr[t+1], 6):
                tail = edges[k]
                alt = d+edges[k+1]+((edges[k+2] & 65535) << 32)
                if alt < costs.get(tail, bound+1) and edges[k+3] not in excluded:
                    costs[tail] = alt
                    via[tail] = v, k
                    heappush(heap, (alt, tail))
        return None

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
            line.extend([b.bends[j]/SCALE, b.bends[j+1]/SCALE] for j in range(2*begin, 2*end, 2))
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
        return study.entry(i, rule)[0], county, p, off
    raise ValueError("unknown center or outside scope")


def trace(reader, study, rule, origin, home=None, endpoint=None, surviving=False, avoid=(), detailed=False):
    """Inspect a qualifying pair, with an optional re-solve omitting ways on its baseline path."""
    require(isinstance(origin, str) and origin, "a Census origin is required")
    require(len(set(avoid)) == len(avoid) and all(type(k) is int and k > 0 for k in avoid),
            "invalid way selection")
    entry, county, pair, off = _select(study, rule, origin, home, endpoint, surviving)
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
    return dict(origin=origin, county=county, settings=vars(rule), selected=model._path(study, pair),
                suspended=off, experiment=METHOD, intact=original, avoid=list(avoid), after=change)
