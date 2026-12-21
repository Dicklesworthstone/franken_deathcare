#!/usr/bin/env python3
"""Project the pinned US PBF to directed road polylines in a fresh external L-ODBL folder.

capture NEW_DIRECTORY uses RAM for the source and node index. check DIRECTORY INDEX_SHA256
reopens the projected network offline. No raw map, names, instructions or contributor data.
"""
import argparse
from array import array
from collections import Counter
from hmac import compare_digest
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_osm as osm
from us_sites import checked, decode, encoded, new_output, require, write_new

# Road class is also the connector policy. Only classes in LOCAL accept off-road approaches.
LOCAL = ("residential", "unclassified", "living_street", "tertiary", "secondary", "primary", "service")
THROUGH = ("motorway", "trunk", "motorway_link", "trunk_link", "primary_link", "secondary_link", "tertiary_link")
KINDS = LOCAL + THROUGH
ACCESS = ("motorcar", "motor_vehicle", "vehicle", "access")
ALLOWED = ("yes", "permissive", "designated", "official", "public")
CONDITIONS = tuple(k + ":conditional" for k in (*ACCESS, "oneway", "oneway:motorcar",
                                                "oneway:motor_vehicle", "oneway:vehicle"))
FORWARD, REVERSE, BOTH = 1, 2, 3
SNAP = 4
LIMIT = 1_000_000
CAPTURE = "b6051a9df95c45c3e25f02ad185f31f280cfb1fe814cbc9e8f60d3721867d88d"
POLICY = dict(schema=1, local=list(LOCAL), through=list(THROUGH), service=["", "alley"],
              access=list(ACCESS), allowed=list(ALLOWED), conditional="exclude",
              default_oneway=["highway=motorway", "junction=roundabout"],
              barrier="omit adjacent segments at blocked nodes and fords", scale=10_000_000,
              connectors="local classes except motorroad and expressway",
              limits="Static motorcar screen. No turns, vehicle dimensions, schedules, traffic, "
                     "guarantee of passability or permission. Extract edges can truncate paths.")
# Per-shard columns, little endian, stored in way order. The node columns repeat shared refs.
FIELDS = (("ways", "q", "<i8"), ("sizes", "I", "<u4"), ("flags", "B", "u1"),
          ("classes", "B", "u1"), ("refs", "q", "<i8"), ("lat", "i", "<i4"), ("lon", "i", "<i4"))


def _access(tags, direction=""):
    for key in ACCESS:
        if direction and key+direction in tags:
            return tags[key+direction]
        if key in tags:
            return tags[key]
    return None


def _conditional(tags):
    return any(k in CONDITIONS or (k.endswith(":conditional") and k.split(":")[0] in (*ACCESS, "oneway"))
               for k in tags)


def blocked(tags):
    """Keep explicit access restrictions and physical barriers from becoming through junctions."""
    mode = _access(tags)
    if (tags.get("ford", "no") != "no" or tags.get("highway") == "ford" or _conditional(tags)
            or (mode is not None and mode not in ALLOWED)):
        return True
    barrier = tags.get("barrier")
    if barrier in (None, "no", "entrance", "cattle_grid", "toll_booth", "border_control"):
        return False
    return barrier not in ("gate", "lift_gate", "swing_gate") or mode is None


def road(tags):
    """Return direction bits in OSM node order and a connector bit. Zero excludes the way."""
    kind = tags.get("highway")
    if kind not in KINDS or tags.get("area", "no") != "no" or _conditional(tags):
        return 0
    if kind == "service" and tags.get("service", "") not in POLICY["service"]:
        return 0
    if any(tags.get(k, "no") != "no" for k in ("construction", "proposed", "abandoned", "disused", "impassable")):
        return 0
    if tags.get("smoothness") == "impassable" or tags.get("ford", "no") != "no":
        return 0
    implicit = kind == "motorway" or tags.get("junction") == "roundabout"
    direction = next((tags[k] for k in ("oneway:motorcar", "oneway:motor_vehicle", "oneway:vehicle", "oneway")
                      if k in tags), "yes" if implicit else "no")
    if direction in ("yes", "true", "1"):
        bits = FORWARD
    elif direction in ("-1", "reverse"):
        bits = REVERSE
    elif direction in ("no", "false", "0"):
        bits = BOTH
    else:
        return 0
    for suffix, bit in ((":forward", FORWARD), (":backward", REVERSE)):
        mode = _access(tags, suffix)
        if mode is not None and mode not in ALLOWED:
            bits &= ~bit
    if bits and kind in LOCAL and tags.get("motorroad", "no") == tags.get("expressway", "no") == "no":
        bits |= SNAP
    return bits


def _columns():
    return {name: array(code) for name, code, _ in FIELDS}


def _append(columns, way, flags, kind, nodes, barriers):
    """Cut the line at a barrier, never shortcut across a missing segment."""
    count = 0
    for node in nodes:
        if node.ref in barriers:
            _finish(columns, way, flags, kind, count)
            count = 0
        else:
            columns["refs"].append(node.ref)
            columns["lat"].append(node.y)
            columns["lon"].append(node.x)
            count += 1
    _finish(columns, way, flags, kind, count)


def _finish(columns, way, flags, kind, count):
    if count > 1:
        columns["ways"].append(way)
        columns["flags"].append(flags)
        columns["classes"].append(kind)
        columns["sizes"].append(count)
    elif count:
        for key in ("refs", "lat", "lon"):
            columns[key].pop()


def _parts(raw, totals):
    import osmium as io
    pool = io.io.ThreadPool(2)
    locations = io.NodeLocationsForWays(io.index.create_map("sparse_mem_array"))

    def objects(kind, *filters):
        # The facility tag prefilter in us_osm does not apply to the road network.
        for block, _ in osm._batches(raw):
            batches = io.FileProcessor(io.io.FileBuffer(block, "pbf"), kind, thread_pool=pool)
            for selector in filters:
                batches.with_filter(selector)
            yield from batches

    keys = ("barrier", "highway", "ford", *ACCESS, *CONDITIONS)
    barriers = {n.id for n in objects(io.osm.NODE, locations, io.filter.KeyFilter(*keys)) if blocked(dict(n.tags))}
    totals["restricted_nodes"] = len(barriers)
    columns = _columns()
    selected = io.filter.TagFilter(*[("highway", k) for k in KINDS])
    previous = 0
    for way in objects(io.osm.WAY, selected, locations):
        require(way.id > previous, "unordered road way")
        previous = way.id
        tags = dict(way.tags)
        flags = road(tags)
        if not flags:
            totals["excluded_ways"] += 1
            continue
        totals["eligible_ways"] += 1
        totals["candidate_segments"] += max(0, len(way.nodes)-1)
        _append(columns, way.id, flags, KINDS.index(tags["highway"]), way.nodes, barriers)
        if len(columns["refs"]) >= LIMIT:
            yield columns
            columns = _columns()
    if columns["ways"]:
        yield columns


def _source():
    return dict(map_source_id=osm.SOURCE, url=osm.URL, bytes=osm.SIZE, publisher_md5=osm.PUBLISHER_SUM,
                sha256=osm.PBF_SHA256, registry_sha256=osm._registry(), input_role="routing",
                scope="Owner research projection only. No admission for road records.")


def _encode(columns):
    buffers = []
    for key, _, dtype in FIELDS:
        values = columns[key]
        require(values.itemsize == int(dtype[-1]), "unsupported array size")
        if sys.byteorder == "big":
            values.byteswap()
        buffers.append(values.tobytes())
    return b"".join(buffers)


def _decode(body, ways, refs):
    import numpy as np
    require(type(ways) is int and type(refs) is int and 0 < 2*ways <= refs <= 2*LIMIT
            and len(body) == 14*ways + 16*refs, "invalid road shard length")
    pos = 0
    columns = {}
    for key, _, dtype in FIELDS:
        count = refs if key in ("refs", "lat", "lon") else ways
        values = np.frombuffer(body, dtype, count, pos)
        pos += values.nbytes
        columns[key] = values
    flags, classes = columns["flags"], columns["classes"]
    require(columns["ways"][0] > 0 and np.all(np.diff(columns["ways"]) >= 0)
            and columns["sizes"].min() >= 2 and columns["sizes"].sum() == refs
            and columns["refs"].min() > 0 and classes.max() < len(KINDS)
            and np.all((flags & BOTH) != 0) and flags.max() <= BOTH+SNAP
            and not np.any(((flags & SNAP) != 0) & (classes >= len(LOCAL)))
            and np.all(np.abs(columns["lat"].astype("i8")) <= 900000000)
            and np.all(np.abs(columns["lon"].astype("i8")) <= 1800000000), "invalid road columns")
    return columns


def _count(totals, columns):
    import numpy as np
    lengths = columns["sizes"] - 1
    flags = columns["flags"]
    totals["parts"] += len(lengths)
    totals["refs"] += len(columns["refs"])
    totals["segments"] += int(lengths.sum())
    for name, mask in (("forward", FORWARD), ("reverse", REVERSE), ("two_way", BOTH)):
        totals[name] += int(lengths[(flags & BOTH) == mask].sum())
    totals["connectable"] += int(lengths[(flags & SNAP) != 0].sum())
    for i, n in enumerate(np.bincount(columns["classes"], weights=lengths, minlength=len(KINDS))):
        totals["class_"+KINDS[i]] += int(n)


def capture(folder, raw=None):
    """Write a new, authenticated, owner-only derivative. No raw block touches disk."""
    osm._lane(folder)
    require(not folder.exists(), "destination exists")
    source = _source()
    if raw is None:
        raw = osm.download()
    osm._verify(raw)
    new_output(folder)
    totals, shards = Counter(), []
    for number, group in enumerate(_parts(raw, totals)):
        body = _encode(group)
        ways, refs = len(group["ways"]), len(group["refs"])
        _count(totals, _decode(body, ways, refs))
        key = write_new(folder / f"part-{number:04}.bin", body)
        shards.append(dict(parts=ways, refs=refs, sha256=key))
        if number % 20 == 0:
            print(f'{totals["segments"]:,} projected segments', file=sys.stderr, flush=True)
    require(shards and totals["connectable"] and source == _source(), "incomplete road capture")
    totals["blocked_segments"] = totals["candidate_segments"] - totals["segments"]
    manifest = dict(source=source, rights=osm.RIGHTS, policy=POLICY, shards=shards, totals=totals)
    pin = write_new(folder / "index.json", encoded(manifest))
    require(compare_digest(pin, CAPTURE), "national road projection changed")
    return dict(index_sha256=pin, totals=totals)


def manifest(folder, pin):
    osm._lane(folder)
    data = decode(checked(folder / "index.json", pin))
    require(compare_digest(pin, CAPTURE), "wrong road graph edition")
    require(data["source"] == _source() and data["rights"] == osm.RIGHTS and data["policy"] == POLICY
            and 0 < len(data["shards"]) < 1000, "road source or policy changed")
    return data


def _shards(folder, index):
    totals = Counter()
    previous = 0
    for i, part in enumerate(index["shards"]):
        columns = _decode(checked(folder / f"part-{i:04}.bin", part["sha256"]), part["parts"], part["refs"])
        require(columns["ways"][0] > previous, "unordered road shards")
        previous = columns["ways"][-1]
        _count(totals, columns)
        yield columns
    saved = index["totals"]
    require(all(saved[k] == v for k, v in totals.items()) and totals["segments"] > 0
            and totals["segments"] + saved["blocked_segments"] == saved["candidate_segments"]
            and 0 <= saved["blocked_segments"] <= saved["candidate_segments"], "road totals differ")


def check(folder, pin):
    index = manifest(folder, pin)
    for _ in _shards(folder, index):
        continue
    return index["totals"]


def load(folder, pin):
    """Validate every shard, keeping only typed columns in memory."""
    import numpy as np
    index = manifest(folder, pin)
    totals = index["totals"]
    n, m = totals["refs"], totals["parts"]
    require(0 < 2*m <= n <= 2*LIMIT*len(index["shards"]) and n == sum(r["refs"] for r in index["shards"])
            and m == sum(r["parts"] for r in index["shards"]), "unbalanced road shards")
    arrays = {key: np.empty(n if key in ("refs", "lat", "lon") else m, dtype) for key, _, dtype in FIELDS}
    positions = Counter()
    for group in _shards(folder, index):
        for key, col in group.items():
            pos = positions[key]
            arrays[key][pos:pos+len(col)] = col
            positions[key] += len(col)
    require(all(positions[k] == len(v) for k, v in arrays.items()), "incomplete road arrays")
    return arrays


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("capture").add_argument("folder", type=Path)
    replay = commands.add_parser("check")
    replay.add_argument("folder", type=Path)
    replay.add_argument("pin")
    args = parser.parse_args()
    try:
        result = capture(args.folder) if args.command == "capture" else check(args.folder, args.pin)
    except (ValueError, OSError, KeyError, IndexError, TypeError, RuntimeError, ImportError, OverflowError) as exc:
        parser.error(f"road verification failed ({type(exc).__name__})")
    sys.stdout.buffer.write(encoded(result))
