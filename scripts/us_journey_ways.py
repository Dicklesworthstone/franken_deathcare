"""Compact lookup for whole OSM ways and outgoing roads in the incoming-arc file.

The two indexes locate *blocks*, never inferred connections. Every candidate
arc is read from the authenticated graph and checked against the requested ID.
"""
import base64
from collections import OrderedDict, defaultdict
from dataclasses import dataclass
from heapq import heappop, heappush
import gzip
from hmac import compare_digest
import struct

import us_journey_trace as trace
from us_roads import graph, require, site

PIN = "52d0cbc85b4e69afe36b05d9deb51cd186ef1a7edb15cb7614b94c1dde882a7d"
SHIFT = 10
HEADER = struct.Struct("<8s6I")
MAGIC = b"FDCWAY01"
MAX_BYTES = 128*1024**2
METHOD = dict(schema=1, graph=trace.CAPTURE, step=trace.STEP, shift=SHIFT,
              format="Two CSR tables. Little-endian 32-bit row offsets and 16-bit block IDs. "
                     "Rows select a range of 1024 way IDs or a block of tail vertices. "
                     "Values are blocks containing incoming arcs. Recheck the complete ID at query time.")


@dataclass(frozen=True)
class Directory:
    offsets: memoryview
    values: memoryview
    outgoing: memoryview
    heads: memoryview

    def candidates(self, way):
        """All head blocks possibly containing a directed part of this way, even disconnected parts."""
        require(type(way) is int and 0 < way < 2**32, "invalid way ID")
        key = way >> SHIFT
        if key+1 >= len(self.offsets):
            return ()
        return self.values[self.offsets[key]:self.offsets[key+1]]

    def forward(self, block):
        """All blocks containing any arc from a vertex in this block."""
        require(0 <= block < len(self.outgoing)-1, "tail block out of range")
        return self.heads[self.outgoing[block]:self.outgoing[block+1]]


def _table(keys, values, rows):
    import numpy as np
    require(len(keys) == len(values) and 0 < len(keys) < 2**32 and int(keys.max()) < rows,
            "bad road directory row")
    ptr = np.empty(rows+1, dtype="<u4")
    ptr[0] = 0
    np.cumsum(np.bincount(keys, minlength=rows), out=ptr[1:])
    order = np.argsort(keys, kind="stable")
    return ptr.tobytes(), values[order].astype("<u2").tobytes()


def build(reader):
    """Scan each verified block once. Store each (bucket, block) and (tail block, head block) once."""
    import numpy as np
    n = len(reader.info["blocks"])
    require(0 < n <= 65536, "too many street blocks")
    bucket, heads, source, forward = [], [], [], []
    arcs = 0
    for k in range(n):
        block = reader.block(k*trace.STEP)
        edges = np.frombuffer(block.edges, dtype="<u4")[:-1].reshape(-1, 6)
        require(np.all(edges[:, 0] < reader.info["meta"]["vertices"]) and np.all(edges[:, 3] > 0),
                "road outside directory range")
        arcs += len(edges)
        ids = np.unique(edges[:, 3] >> SHIFT)
        tails = np.unique(edges[:, 0] // trace.STEP)
        bucket.append(ids)
        heads.append(np.full(len(ids), k, dtype="<u2"))
        source.append(tails)
        forward.append(np.full(len(tails), k, dtype="<u2"))
    require(arcs == reader.info["meta"]["directed_arcs"] > 0, "incomplete road directory")
    keys = np.concatenate(bucket)
    rows = int(keys.max())+1
    off, blocks = _table(keys, np.concatenate(heads), rows)
    dep, neighbours = _table(np.concatenate(source), np.concatenate(forward), n)
    head = HEADER.pack(MAGIC, SHIFT, n, rows, len(blocks)//2, len(neighbours)//2, arcs)
    raw = head+off+dep+blocks+neighbours
    require(len(raw) <= MAX_BYTES, "road directory too large")
    return raw


def metadata(raw):
    magic, shift, blocks, rows, hits, links, arcs = HEADER.unpack_from(raw)
    require((magic, shift) == (MAGIC, SHIFT), "wrong road directory layout")
    return dict(method=METHOD, sha256=site.digest(raw), bytes=len(raw), blocks=blocks,
                buckets=rows, candidates=hits, links=links, arcs=arcs)


def encode(raw):
    return base64.b64encode(gzip.compress(raw, compresslevel=1, mtime=0)).decode("ascii")


def decode(text, meta, pin, info):
    import numpy as np
    require(isinstance(text, str) and 0 < len(text) <= MAX_BYTES and
            compare_digest(meta["sha256"], pin), "wrong road directory edition")
    raw = gzip.decompress(base64.b64decode(text, validate=True))
    require(HEADER.size <= len(raw) <= MAX_BYTES and metadata(raw) == meta,
            "road directory digest mismatch")
    _, _, n, rows, hits, links, arcs = HEADER.unpack_from(raw)
    require(n == len(info["blocks"]) and arcs == info["meta"]["directed_arcs"]
            and 0 < rows <= 1 << (32-SHIFT) and 0 < n <= 65536
            and len(raw) == HEADER.size+4*(rows+n+2)+2*(hits+links), "wrong road directory dimensions")
    buf = memoryview(raw)[HEADER.size:]
    pos = 4*(rows+n+2)
    ptr = buf[:pos].cast("I")
    ids = buf[pos:].cast("H")
    for offsets, values in ((ptr[:rows+1], ids[:hits]), (ptr[rows+1:], ids[hits:])):
        a = np.frombuffer(offsets, dtype="<u4")
        b = np.frombuffer(values, dtype="<u2")
        require(a[0] == 0 and a[-1] == len(b) and np.all(a[:-1] <= a[1:]) and np.all(b < n),
                "invalid road directory offsets")
    return Directory(ptr[:rows+1], ids[:hits], ptr[rows+1:], ids[hits:])


def locate(reader, directory, ways):
    """Find every directed arc, not just the parts followed by one inspected journey."""
    require(ways and all(type(w) is int and 0 < w < 2**32 for w in ways)
            and len(ways) == len(set(ways)), "choose distinct positive way IDs")
    keys = {b for way in ways for b in directory.candidates(way)}
    wanted = set(ways)
    found = defaultdict(list)
    for k in sorted(keys):
        block = reader.block(k*trace.STEP)
        for i in range(len(block.ptr)-1):
            head = k*trace.STEP+i
            for edge, tail, cost, way in block.incoming(head):
                if way in wanted:
                    kind = (block.edges[edge+2] >> 16) & 255
                    require(kind < len(graph.KINDS), "unrecognized road class")
                    found[way].append((tail, head, cost, block.edges[edge+4], kind))
    require(set(found) == wanted, "selected way missing from the mapped graph")
    return dict(sorted(found.items()))


def describe(found):
    """Summarize each actual exclusion once per physical span, even for two-way streets."""
    result = []
    for way, arcs in found.items():
        spans = {}
        classes = set()
        for _, _, cost, span, kind in arcs:
            classes.add(graph.KINDS[kind])
            require(spans.setdefault(span, cost) == cost, "inconsistent road span lengths")
        result.append(dict(way=way, arcs=len(arcs), spans=len(spans), length_um=sum(spans.values()),
                           classes=sorted(classes)))
    return result


def _upper(metres):
    return metres*trace.UNIT+trace.UNIT//2-1


class Closures:
    """Road changes for a fixed set of excluded ways on a pinned graph.

    Prefix costs include the *first* excluded arc. Suffix costs start after
    the *last* excluded arc. Their sum bounds any walk using a closed arc,
    even if a route would have encountered several different exclusions.
    """

    def __init__(self, reader, directory, ways, limit):
        self.reader = reader
        self.directory = directory
        self.blocked = frozenset(ways)
        self.adjacency = OrderedDict()
        found = locate(reader, directory, ways)
        self.roads = describe(found)
        first = [(cost, tail) for arcs in found.values() for tail, _, cost, *_ in arcs]
        last = [(0, head) for arcs in found.values() for _, head, *_ in arcs]
        self.up = self._search(first, _upper(limit), reverse=True)
        self.down = self._search(last, _upper(limit), reverse=False)

    def _outgoing(self, key):
        """Transpose only the blocks with an arc leaving this block. No inferred reverse arcs."""
        import numpy as np
        if key not in self.adjacency:
            out = defaultdict(list)
            for other in self.directory.forward(key):
                b = self.reader.block(other*trace.STEP)
                edges = np.frombuffer(b.edges, dtype="<u4")[:-1].reshape(-1, 6)
                pos = np.flatnonzero(edges[:, 0]//trace.STEP == key)
                heads = np.searchsorted(np.frombuffer(b.ptr, dtype="<u4"), pos, side="right")-1
                for i, edge in zip(heads.tolist(), edges[pos, :4].tolist(), strict=True):
                    tail, lo, hi, way = edge
                    if way not in self.blocked:
                        out[tail].append((other*trace.STEP+i, lo+((hi & 65535) << 32)))
            if len(self.adjacency) >= 48:
                self.adjacency.popitem(last=False)
            self.adjacency[key] = out
        return self.adjacency[key]

    def _search(self, seeds, cap, *, reverse, goals=None):
        """All costs are integer micrometres. Stop only after the requested vertices settle."""
        pending = None if goals is None else set(goals)
        costs, heap = {}, []
        for d, v in seeds:
            if d < costs.get(v, cap+1):
                costs[v] = d
                heappush(heap, (d, v))
        while heap:
            d, v = heappop(heap)
            if d != costs[v]:
                continue
            if pending is not None:
                pending.discard(v)
                if not pending:
                    break
            if reverse:
                edges = ((u, cost) for _, u, cost, way in self.reader.block(v).incoming(v)
                         if way not in self.blocked)
            else:
                edges = self._outgoing(v//trace.STEP).get(v, ())
            for u, cost in edges:
                alt = d+cost
                if alt < costs.get(u, cap+1):
                    costs[u] = alt
                    heappush(heap, (alt, u))
        return costs

    def upstream(self, start, limit):
        """An unattached row, or a row too far from every closure, needs no further work."""
        require(type(start) is int and 0 <= 2*start < len(self.reader.links), "unknown closure entry")
        v, gap = self.reader.links[2*start:2*start+2]
        return v in self.up and self.up[v]+gap <= _upper(limit)

    def _measure(self, requests, limit):
        if not requests:
            return {}
        reverse = len({t for s, t in requests}) <= len({s for s, t in requests})
        groups = defaultdict(list)
        for s, t in requests:
            groups[t if reverse else s].append(s if reverse else t)
        results = {}
        for start, items in groups.items():
            v, gap = self.reader.link(start)
            goals = {k: self.reader.link(k) for k in items}
            bound = _upper(limit)-gap
            dist = self._search([(0, v)], bound, reverse=reverse, goals={u for u, _ in goals.values()})
            for k, (u, approach) in goals.items():
                d = dist.get(u, bound+1)+approach
                key = (k, start) if reverse else (start, k)
                results[key] = d+gap if d <= bound else None
        return results

    def remeasure(self, rows, offset, limit):
        """Patch exactly those ranks that can change. Resolve every new metre tie at full precision."""
        requests = set()
        for origin, choices in rows.items():
            v, gap = self.reader.link(origin)
            if v not in self.up:
                continue
            prefix = self.up[v]+gap
            for target, m in choices:
                w, approach = self.reader.link(offset+target)
                if w in self.down and prefix+self.down[w]+approach <= _upper(m):
                    requests.add((origin, offset+target))
        exact = self._measure(requests, limit)

        def rounded(um):
            return (um+trace.UNIT//2)//trace.UNIT

        buckets = defaultdict(set)
        for (s, _), d in exact.items():
            if d is not None:
                buckets[s].add(rounded(d))
        # The matrix stores rank, not full precision. An unchanged leg at the
        # same displayed metre may precede or follow a newly measured one.
        ties = {(s, offset+t) for s, costs in buckets.items() for t, d in rows[s]
                if d in costs and (s, offset+t) not in requests}
        exact.update(self._measure(ties, limit))
        changed = {}
        for s in {a for a, _ in exact}:
            ranked = []
            for i, (t, d) in enumerate(rows[s]):
                key = (s, offset+t)
                if key not in exact:
                    ranked.append((d, 0, i, t))
                elif exact[key] is not None:
                    um = exact[key]
                    m = rounded(um)
                    require(d <= m <= limit and (key not in ties or d == m), "invalid closure distance")
                    ranked.append((m, um, t, t))
                else:
                    require(key not in ties, "untouched leg disappeared")
            result = [(t, m) for m, _, _, t in sorted(ranked)]
            if result != rows[s]:
                changed[s] = result
        return changed, dict(possible=len(requests), ties=len(ties), changed_rows=len(changed))
