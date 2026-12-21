#!/usr/bin/env python3
"""Pack the directed road graph for offline, on-demand inspection of any measured pair."""
import argparse
import gzip
import hashlib
from pathlib import Path
import struct
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_journey_routes as routes
import us_journey_trace as trace
import us_journeys as app
from us_journeys import graph, lab, roads, require, site

from us_journey_trace import FILE, STEP, LIMIT, UNIT, SCALE, MAGIC
SCHEMA = dict(schema=1, projection=app.CAPTURE, graph=graph.CAPTURE, rights=graph.osm.RIGHTS,
              policy=graph.POLICY, classes=list(graph.KINDS), step=STEP, scale=SCALE, unit=UNIT,
              file=FILE, layout="Little endian 32-bit words. Header and vertex/gap for each entry, home and end. "
              "Then gzip blocks in spatial order. Vertex and edge counts, CSR offsets, signed lat/lon, "
              "reverse arcs [tail, cost low, cost high with flags, way ID, span ID, point offset], "
              "point sentinel and signed intermediate lat/lon in travel order. "
              "Cost high in bits 0-15, road class 16-23, reversed 24 and both directions 25.",
              limits="Illustrative distances only. No vehicle guidance, permission, operating or closure evidence.")


def _ordering(mapping):
    """Keep original OSM IDs as topology. Interleave coordinate bits only to group disk reads."""
    nt, roads, lengths = mapping.network, mapping.roads, mapping.lengths
    n = len(nt.starts)-1
    xy = np.empty((n, 2), dtype="<i4")
    for i, axis in enumerate(("lat", "lon")):
        xy[nt.vertex, i] = roads[axis][nt.flat]
        require(np.array_equal(xy[nt.vertex, i], roads[axis][nt.flat]), "inconsistent junction coordinates")
    # Interpolate virtual vertices on the same great-circle arcs as the approach solver.
    extras = np.flatnonzero(nt.offset > 0)
    if len(extras):
        pos, delta = nt.flat[extras], nt.offset[extras]

        def vectors(indices):
            return lab._vectors(np.column_stack((roads["lat"][indices], roads["lon"][indices]))/SCALE)

        a, b = vectors(pos), vectors(pos+1)
        rot = routes.rr.R*UNIT
        x, y, z = (np.sin((lengths[pos]-delta)/rot)[:, None]*a + np.sin(delta/rot)[:, None]*b).T
        coords = np.column_stack((np.arctan2(z, np.hypot(x, y)), np.arctan2(y, x)))
        xy[nt.vertex[extras]] = np.rint(np.degrees(coords)*SCALE).astype("<i4")
    require((np.abs(xy.astype("i8")) <= [90*SCALE, 180*SCALE]).all(), "invalid vertex positions")

    def spread(values):
        # 22 bits per axis. Stable order within small cells and at equal positions.
        q = values >> 10
        for shift, mask in ((16, 0x0000FFFF0000FFFF), (8, 0x00FF00FF00FF00FF), (4, 0x0F0F0F0F0F0F0F0F),
                            (2, 0x3333333333333333), (1, 0x5555555555555555)):
            q = (q | (q << shift)) & mask
        return q

    key = spread(xy[:, 1].astype("i8")+180*SCALE) | (spread(xy[:, 0].astype("i8")+90*SCALE) << 1)
    ordered = np.argsort(key, kind="stable").astype("<i4")
    rank = np.empty(n, dtype="<i4")
    rank[ordered] = np.arange(n, dtype="<i4")
    return xy, ordered, rank


def _block(mapping, selected, xy, rank):
    """Copy every directed arc, retaining integer costs, way identity, direction and original bends."""
    nt, source, ends = mapping.network, mapping.roads, mapping.ends
    orig = selected.astype("i8")
    count = nt.starts[orig+1]-nt.starts[orig]
    ptr = np.cumsum(np.r_[0, count], dtype="i8")
    idx = np.repeat(nt.starts[orig]-ptr[:-1], count) + np.arange(ptr[-1])
    arcs, cost = nt.arcs[idx], nt.costs[idx]
    span = np.abs(arcs)-1
    reverse = (arcs < 0).astype("i4")
    a, b = nt.flat[span], nt.flat[span+1]
    part = np.searchsorted(ends, a, side="right")
    way, flags = source["ways"][part], source["flags"][part]
    require(np.all(arcs != 0) and np.all(b < ends[part]) and np.all(flags & (1 << reverse))
            and np.array_equal(nt.vertex[span+1-reverse], np.repeat(selected, count))
            and np.array_equal(nt.vertex[span+reverse], nt.tails[idx]), "invalid travel direction")
    require(np.all((way > 0) & (way < 2**32)) and np.all((cost >= 0) & (cost < 2**48)),
            "way or cost outside road layout")
    middle = np.maximum(0, b-a-1+(nt.offset[span+1] > 0))
    offsets = np.cumsum(np.r_[0, middle], dtype="i8")
    require((4+3*len(orig)+6*len(idx)+2*offsets[-1])*4 <= LIMIT, "oversized road block")
    distance = np.arange(offsets[-1])-np.repeat(offsets[:-1], middle)
    points = np.repeat(a+1, middle)+np.where(np.repeat(reverse, middle), np.repeat(middle-1, middle)-distance,
                                             distance)
    bend = np.column_stack((source["lat"][points], source["lon"][points])).astype("<i4", copy=False)
    meta = (cost >> 32) | (source["classes"][part].astype("i8") << 16) | (reverse << 24)
    meta |= ((flags & graph.BOTH) == graph.BOTH).astype("i8") << 25
    edges = np.column_stack((rank[nt.tails[idx]], cost & 0xFFFFFFFF, meta, way, span, offsets[:-1])).astype("<u4")
    body = b"".join((struct.pack("<II", len(orig), len(idx)), ptr.astype("<u4").tobytes(), xy[selected].tobytes(),
                     edges.tobytes(), struct.pack("<I", offsets[-1]), bend.tobytes()))
    require(len(body) == (4+3*len(orig)+6*len(idx)+2*offsets[-1])*4, "road layout mismatch")
    return body, len(idx), len(points)


def _links(mapping, rank, loc, homes, ends):
    """The link order is exactly the row/column order of the two leg matrices."""
    nt = mapping.network
    rows = np.concatenate([*(loc.groups[level] for level in lab.LEVELS),
                           np.arange(len(loc.coordinates), len(nt.stops))])
    take = np.r_[rows, [loc.offsets[h] for h in homes], [loc.offsets[j] for j in ends]].astype("i8")
    stops, gap = nt.stops[take], mapping.snaps.gap[take]
    ok = stops >= 0
    require(np.all((gap[ok] >= 0) & (gap[ok] <= routes.rr.CAP*UNIT)), "approach outside road range")
    links = np.zeros((len(take), 2), dtype="<u4")
    links[:, 0] = 0xFFFFFFFF
    links[ok, 0] = rank[stops[ok]]
    links[ok, 1] = gap[ok]
    return links, [len(rows), len(homes), len(ends)]


def _write(mapping, loc, homes, ends, destination):
    nt = mapping.network
    xy, ordered, rank = _ordering(mapping)
    links, counts = _links(mapping, rank, loc, homes, ends)
    nodes = len(ordered)
    meta = dict(SCHEMA, links=counts, vertices=nodes, directed_arcs=len(nt.costs))
    preface = site.encoded(meta)
    header = MAGIC+struct.pack("<I", len(preface))+preface+b"\0"*(-len(preface)%4)+links.tobytes()
    require(len(header) <= LIMIT, "oversized road header")
    info = dict(meta=meta, header=[len(header), site.digest(header)], blocks=[])
    state = hashlib.sha256()
    total, pairs, points = len(header), 0, 0
    with (destination/FILE).open("xb") as stream:
        stream.write(header)
        state.update(header)
        for start in range(0, nodes, STEP):
            body, n, m = _block(mapping, ordered[start:start+STEP], xy, rank)
            payload = gzip.compress(body, compresslevel=1, mtime=0)
            require(len(payload) <= LIMIT, "oversized compressed block")
            stream.write(payload)
            state.update(payload)
            info["blocks"].append([len(payload), len(body), site.digest(payload)])
            total += len(payload)
            pairs += n
            points += m
            if len(info["blocks"]) % 250 == 0:
                routes._progress(f"  {len(info['blocks']):,} blocks, {pairs:,} arcs, {total:,} bytes")
    require(pairs == len(nt.costs) and total == (destination/FILE).stat().st_size, "incomplete graph export")
    info.update(bytes=total, bends=points, sha256=state.hexdigest())
    return info


def build(folder, graph_pin, atlas, atlas_pin, destination):
    """Use the exact graph and attachment indices that produced the measured tables."""
    graph.osm._lane(destination)
    require(sys.byteorder == "little" and folder.parent == destination.parent and not destination.exists(),
            "use a fresh sibling of the graph on a little-endian system")
    graph.manifest(folder, graph_pin)
    data = roads._read(atlas, atlas_pin)
    loc = routes.rr.locations(data)
    homes, ends = app.inventories(loc.catalog)
    routes._progress("Reconstructing measured road topology")
    mapping = routes._network(folder, graph_pin, loc, data["roads"]["connections"], retain_geometry=True)
    site.new_output(destination, folder, atlas)
    routes._progress("Partitioning junctions and intermediate road positions")
    info = _write(mapping, loc, homes, ends, destination)
    trace.validate(info, trace.CAPTURE, app.CAPTURE)
    pin = site.write_new(destination/"index.json", site.encoded(info))
    return dict(index_sha256=pin, file_sha256=info["sha256"], bytes=info["bytes"], blocks=len(info["blocks"]),
                bends=info["bends"], vertices=info["meta"]["vertices"], directed_arcs=info["meta"]["directed_arcs"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("graph", type=Path)
    parser.add_argument("graph_pin")
    parser.add_argument("atlas", type=Path)
    parser.add_argument("atlas_pin")
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    try:
        result = build(args.graph, args.graph_pin, args.atlas, args.atlas_pin, args.directory)
    except (OSError, ValueError, IndexError, KeyError, TypeError, OverflowError, RuntimeError, ImportError) as exc:
        parser.error(f"road detail failed ({type(exc).__name__})")
    sys.stdout.buffer.write(site.encoded(result))
