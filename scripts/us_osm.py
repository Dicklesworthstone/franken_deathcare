#!/usr/bin/env python3
"""Isolated US ODbL observations. Capture needs osmium 4.4, shapely 2.2 and pyproj 3.8.

python3 -IB scripts/us_osm.py capture NEW_EXTERNAL_LANE_DIRECTORY
python3 -IB scripts/us_osm.py check DIRECTORY INDEX_SHA256

Use a fresh directory under L-ODBL. The unfiltered national PBF lives in RAM only.
Pin the index outside the output before reusing it. No output belongs in AssetbaseCore.
"""
import argparse
from collections import Counter, defaultdict
from datetime import datetime, timezone
from functools import lru_cache
from hmac import compare_digest
import math
from pathlib import Path
import re
import sys
import time
import tomllib
from urllib.request import Request, urlopen
import zlib

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_sites as site
from us_sites import require

URL = "https://download.geofabrik.de/north-america/us/us-261219.osm.pbf"
SIZE = 12339419360
PUBLISHER_SUM = "30fb1a42571b77afd686b137ad291b38"
PBF_SHA256 = "9ef15aa5e4aa21730da5a520d1206cbfc8e50ca2eb18c92272174835e43d6f35"
SOURCE = "4.03"
RIGHTS = dict(lane="L-ODBL", tier="T1-SA", licence="ODbL-1.0", attribution="© OpenStreetMap contributors",
              terms="https://www.openstreetmap.org/copyright", obligations=["Attribution", "ShareAlike"],
              lineage="DerivativeDatabase", use="InternalResearch")


def _registry():
    folder = HERE.parent / "registries"
    raw = (folder / "sources.toml").read_bytes()
    rows = [r for r in tomllib.loads(raw.decode())["source"] if r["id"] == SOURCE]
    exclusions = site.checked(folder / "excluded_sources.toml",
                              "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab")
    require(not any(r["source_id"] == SOURCE for r in tomllib.loads(exclusions.decode())["excluded"]),
            "excluded map source")
    require(len(rows) == 1 and rows[0]["tier"] == RIGHTS["tier"] and rows[0]["status"] == "active"
            and rows[0]["publisher"] == "OSM contributors via Geofabrik/Overpass"
            and rows[0]["access"] == "bulk PBF; Overpass" and rows[0]["verification"] == "V"
            and rows[0]["disposition"] == "Admitted", "map source changed")
    return site.digest(raw)


def _verify(data):
    # Pinned after checking the full dated download against the publisher's sidecar.
    require(len(data) == SIZE, "US extract size or checksum mismatch")
    digest = site.digest(data)
    require(compare_digest(digest, PBF_SHA256), "US extract size or checksum mismatch")
    return digest


def download():
    """Read one dated US extract, with bounded range resumption on broken connections."""
    _registry()
    with urlopen(URL + ".md5", timeout=30) as response:
        require(response.url == URL + ".md5" and response.read(256).split() ==
                [PUBLISHER_SUM.encode(), URL.rsplit("/", 1)[1].encode()], "publisher checksum changed")
    from http.client import IncompleteRead
    data = bytearray()
    started = time.monotonic()
    for attempt in range(4):
        offset = len(data)
        headers = {"Range": f"bytes={offset}-"} if offset else {}
        try:
            with urlopen(Request(URL, headers=headers), timeout=90) as response:
                require(response.url == URL and int(response.headers["Content-Length"]) == SIZE-offset
                        and response.status == (206 if offset else 200), "unexpected US extract response")
                if offset:
                    require(response.headers["Content-Range"] == f"bytes {offset}-{SIZE-1}/{SIZE}",
                            "wrong resume range")
                while len(data) < SIZE:
                    chunk = response.read(min(4 * 1024**2, SIZE - len(data)))
                    if not chunk:
                        break
                    data.extend(chunk)
                    if len(data) // 268435456 != (len(data) - len(chunk)) // 268435456:
                        print(f"Received {len(data):,} / {SIZE:,} bytes in {time.monotonic()-started:.0f}s",
                              file=sys.stderr, flush=True)
        except (TimeoutError, ConnectionError, IncompleteRead):
            if attempt == 3:
                raise
        if len(data) == SIZE:
            return data
    raise ValueError("incomplete US extract")


TAGS = {
    ("landuse", "cemetery"): "cemetery",
    ("amenity", "grave_yard"): "cemetery",
    ("amenity", "cemetery"): "cemetery",
    ("landuse", "pet_cemetery"): "cemetery",
    ("amenity", "pet_cemetery"): "cemetery",
    ("shop", "funeral_directors"): "funeral_home",
    ("amenity", "funeral_directors"): "funeral_home",
    ("amenity", "funeral_home"): "funeral_home",
    ("shop", "funeral_home"): "funeral_home",
    ("building", "funeral_home"): "funeral_home",
    ("building", "funeral_directors"): "funeral_home",
    ("office", "funeral_directors"): "funeral_home",
    ("amenity", "funeral_hall"): "funeral_hall",
    ("building", "funeral_hall"): "funeral_hall",
    ("amenity", "crematorium"): "crematorium",
    ("building", "crematorium"): "crematorium",
    ("amenity", "animal_crematorium"): "crematorium",
    ("amenity", "mortuary"): "mortuary",
    ("building", "mortuary"): "mortuary",
}
PREFIXES = ("disused", "abandoned", "demolished", "razed", "removed", "proposed", "construction", "was")
CLASSIFIERS = {(prefix + ":" + k, v): role for (k, v), role in TAGS.items() for prefix in PREFIXES}
CLASSIFIERS.update(TAGS)
FIELDS = frozenset((
    "name", "name:en", "brand", "operator:type", "building", "area", "cemetery", "cemetery:type",
    "religion", "denomination", "access", "wheelchair", "addr:housenumber", "addr:street", "addr:city",
    "addr:state", "addr:postcode", "gnis:feature_id", "wikidata", "start_date", "end_date", "animal",
    "pet", "crematorium", "historic", "type", *PREFIXES,
))
ANIMAL = re.compile(r"\b(?:pet|pets|dog|dogs|cat|cats|horse|horses|equine|animal|animals|k9|canine)\b", re.I)
ACRE_M2 = 4046.8564224


def classify(tags):
    """Keep facility classifications, never individual graves, contacts or contributor data."""
    if (tags.get("cemetery") in {"grave", "tomb"} or tags.get("historic") in {"grave", "tomb"}
            or tags.get("memorial") in {"grave", "tomb", "gravestone"}):
        return None
    evidence = {k: v for k, v in tags.items() if (k, v) in CLASSIFIERS}
    if not evidence:
        return None
    fields = {k: v for k, v in tags.items() if k in FIELDS and v.strip() and len(v) <= 255
              and "@" not in v and "://" not in v and v.isprintable()}
    for k in ("start_date", "end_date"):
        if k in fields and not re.fullmatch(r"(?:c\.? ?|~)?[12][0-9]{3}(?:-[0-9]{2}){0,2}", fields[k]):
            fields.pop(k)
    review = []
    if (any(":" in k for k in evidence) or fields.get("end_date")
            or any(fields.get(k, "no") != "no" for k in PREFIXES)):
        review.append("lifecycle")
    if (fields.get("pet") == "yes" or fields.get("animal") == "yes"
            or any(value in ("animal_crematorium", "pet_cemetery") for value in evidence.values())
            or ANIMAL.search(" ".join(fields.get(k, "") for k in
                                      ("name", "name:en", "brand", "cemetery", "cemetery:type", "crematorium")))):
        review.append("animal_term")
    return dict(roles=sorted({CLASSIFIERS[pair] for pair in evidence.items()}),
                evidence=evidence, fields=fields, review=review)


@lru_cache(maxsize=1)
def _ellipsoid():
    from pyproj import Geod
    return Geod(ellps="WGS84")


def _measurement(shape):
    """Area of a valid mapped outline on WGS84, subtracting all interior rings."""
    from shapely.geometry.polygon import orient
    components = shape.geoms if shape.geom_type == "MultiPolygon" else [shape]
    measures = [_ellipsoid().geometry_area_perimeter(orient(p, sign=1)) for p in components]
    areas = [a for a, _ in measures]
    if not all(math.isfinite(v) and v > 0 for v in areas):
        return None
    marker = components[areas.index(max(areas))].representative_point()
    acres = round(math.fsum(areas) / ACRE_M2, 8)
    if not acres:
        return None
    holes = [ring for part in components for ring in part.interiors]
    voids = math.fsum(abs(_ellipsoid().geometry_area_perimeter(hole)[0]) for hole in holes)
    # pyproj returns the exterior perimeter only. Interior boundaries stay separate.
    dimensions = dict(parts=len(components), holes=len(holes), bounds=list(shape.bounds),
                      excluded_acres=round(voids / ACRE_M2, 8),
                      outer_metres=round(math.fsum(p for _, p in measures), 2))
    return dict(geometry="footprint", lat_lon=[marker.y, marker.x], acres=acres, dimensions=dimensions,
                polygons=[[[list(pair) for pair in ring.coords] for ring in (p.exterior, *p.interiors)]
                          for p in components])


def _unknown(reason):
    return dict(geometry=reason, lat_lon=None, acres=None, polygons=None)


def footprint(outer, inner):
    """Assemble split rings and islands. Never close gaps, buffer invalid rings or fill holes."""
    if not outer:
        return _unknown("missing_outer")
    for path in (*outer, *inner):
        if len(path) < 2:
            return _unknown("short_path")
        if any(abs(p[0] - q[0]) > 180 for p, q in zip(path, path[1:])):
            return _unknown("antimeridian")

    from shapely import MultiPolygon, Polygon, polygonize_full
    from shapely.errors import GEOSException
    from shapely.geometry import LineString

    def rings(paths):
        if not paths:
            return []
        if len(paths) == 1 and len(paths[0]) >= 4 and paths[0][0] == paths[0][-1]:
            return [Polygon(paths[0])]
        parts, cuts, dangles, invalid = polygonize_full([LineString(line) for line in paths])
        if not (cuts.is_empty and dangles.is_empty and invalid.is_empty):
            return None
        return [Polygon(p.exterior) for p in parts.geoms]

    try:
        shells, holes = rings(outer), rings(inner)
        if not shells or holes is None or any(not p.is_valid or p.is_empty for p in shells + holes):
            return _unknown("invalid_ring")
        grouped = defaultdict(list)
        for hole in holes:
            owners = [i for i, poly in enumerate(shells) if poly.contains(hole)]
            if not owners:
                return _unknown("orphan_hole")
            owner = min(owners, key=lambda i: shells[i].area)
            grouped[owner].append(hole.exterior)
        parts = [Polygon(poly.exterior, grouped[i]) if i in grouped else poly for i, poly in enumerate(shells)]
        shape = parts[0] if len(parts) == 1 else MultiPolygon(parts)
        if shape.is_valid and not shape.is_empty:
            return _measurement(shape) or _unknown("invalid_area")
    except GEOSException:
        return _unknown("geometry_error")
    return _unknown("invalid_polygon")


def _metadata(obj):
    projected = classify(dict(obj.tags))
    if projected:
        projected.update(id=f"{obj.type_str()}:{obj.id}", version=obj.version,
                         edited=obj.timestamp.isoformat())
    return projected


def _block_end(data, start, expected):
    """Read Geofabrik's PBF framing only. Reject unfamiliar BlobHeader layouts.

    https://github.com/openstreetmap/OSM-binary/blob/master/osmpbf/fileformat.proto
    Each block has a big-endian header length, type (field 1) and a positive
    varint datasize (field 3). The pinned export has no optional indexdata.
    """
    size = int.from_bytes(data[start:start+4], "big")
    end = start + 4 + size
    require(0 < size < 65536 and end <= len(data), "invalid block header length")
    header = data[start+4:end]
    prefix = bytes((10, len(expected))) + expected + bytes((24,))
    require(header.startswith(prefix), "unexpected block header")
    encoded = header[len(prefix):]
    require(0 < len(encoded) <= 5 and encoded[-1] < 128 and all(n >= 128 for n in encoded[:-1]),
            "invalid block size encoding")
    length = sum((n & 127) << (7*i) for i, n in enumerate(encoded))
    require(0 < length <= 32 * 1024**2 and end + length <= len(data), "invalid block payload length")
    return end + length


def _varint(data, offset):
    value = 0
    for shift in range(0, 35, 7):
        require(offset < len(data), "truncated varint")
        n = data[offset]
        offset += 1
        value |= (n & 127) << shift
        if n < 128:
            return value, offset
    raise ValueError("invalid varint")


TAG_VALUES = {value.encode(): [key for key, v in CLASSIFIERS if v == value] for _, value in TAGS}


def _possible_tags(blob):
    """Conservative prefilter for the pinned PBF. Unrecognized layouts go to the full native filter.

    A tag needs both strings in the same PrimitiveBlock's StringTable. Substring
    tests can admit extra pairs, which libosmium then checks against real tags.
    """
    if blob[0] != 16:  # Blob.raw_size
        return CLASSIFIERS
    size, pos = _varint(blob, 1)
    if not 0 < size <= 32 * 1024**2 or pos == len(blob) or blob[pos] != 26:  # Blob.zlib_data
        return CLASSIFIERS
    compressed, pos = _varint(blob, pos+1)
    if len(blob) != pos + compressed:
        return CLASSIFIERS
    stream = zlib.decompressobj()
    block = stream.decompress(blob[pos:], size + 1)
    require(stream.eof and not stream.unused_data and len(block) == size, "invalid compressed block")
    if block[0] != 10:  # PrimitiveBlock.stringtable
        return CLASSIFIERS
    length, pos = _varint(block, 1)
    require(pos + length <= len(block), "truncated string table")
    table = block[pos:pos+length]
    return [(key, value.decode()) for value, keys in TAG_VALUES.items() if value in table
            for key in keys if key.encode() in table]


def _batches(data, *, classify_blocks=False, limit=4*1024**2):
    """Keep whole blocks. A single multi-GB FileBuffer repeatedly moves the entire unread suffix."""
    first = _block_end(data, 0, b"OSMHeader")
    require(first < len(data), "no map data")
    start = pos = first
    tags = set()
    while pos < len(data):
        end = _block_end(data, pos, b"OSMData")
        if classify_blocks:
            payload = pos + 4 + int.from_bytes(data[pos:pos+4], "big")
            tags.update(_possible_tags(memoryview(data)[payload:end]))
        pos = end
        if pos - start >= limit or pos == len(data):
            if tags or not classify_blocks:
                yield data[:first] + data[start:pos], sorted(tags)
            tags.clear()
            start = pos


def _extract(data):
    """Native filters discard unrelated objects before they enter Python."""
    import osmium as osm
    pool = osm.io.ThreadPool(2)

    def select(entities, selector):
        main = entities == osm.osm.ALL
        batches = _batches(data, classify_blocks=main, limit=(1 if main else 4)*1024**2)
        for block, tags in batches:
            processor = osm.FileProcessor(osm.io.FileBuffer(block, "pbf"), entities, thread_pool=pool)
            processor.with_filter(selector)
            if main:
                processor.with_filter(osm.filter.TagFilter(*tags))
            yield from processor

    header = osm.io.FileBuffer(data[:_block_end(data, 0, b"OSMHeader")], "pbf")
    vintage = osm.FileProcessor(header, thread_pool=pool).header.get("osmosis_replication_timestamp")
    require(vintage.startswith("2026-12-19T"), "wrong Geofabrik replication date")
    features, ways, relations = {}, {}, {}
    for obj in select(osm.osm.ALL, osm.filter.EmptyTagFilter()):
        row = _metadata(obj)
        if row is None:
            continue
        key = row["id"]
        require(key not in features, "repeated mapped feature")
        features[key] = row
        if obj.is_node():
            row.update(geometry="point", lat_lon=site.coordinates(obj.location.lat, obj.location.lon),
                       polygons=None, acres=None)
        elif obj.is_way():
            ways[obj.id] = [p.ref for p in obj.nodes]
        else:
            relations[obj.id] = [(p.type, p.role, p.ref) for p in obj.members]
    needed = {ref for members in relations.values() for kind, role, ref in members
              if kind == "w" and role in ("outer", "inner")} - ways.keys()
    if needed:
        for way in select(osm.osm.WAY, osm.filter.IdFilter(needed)):
            ways[way.id] = [p.ref for p in way.nodes]
    ids = {node for path in ways.values() for node in path}
    points = {}
    if ids:
        for obj in select(osm.osm.NODE, osm.filter.IdFilter(ids)):
            points[obj.id] = (obj.location.lon, obj.location.lat)
    return vintage, features, ways, relations, points


def _geometry(row, ways, relations, points):
    kind, ref = row["id"].split(":")
    if row["fields"].get("area") == "no":
        return _unknown("non_area")
    if kind == "w":
        nodes = ways[int(ref)]
        if not nodes or nodes[0] != nodes[-1]:
            return _unknown("open_way")
        members = [("w", "outer", int(ref))]
    else:
        if row["fields"].get("type") != "multipolygon":
            return _unknown("unsupported_relation")
        members = relations[int(ref)]
    parts = {"outer": [], "inner": []}
    for typ, role, way in members:
        if typ != "w" or role not in parts:
            return _unknown("unsupported_member")
        try:
            parts[role].append([points[node] for node in ways[way]])
        except KeyError:
            return _unknown("missing_member")
    return footprint(**parts)


def project(data):
    """Produce independent observation records, retaining both tagged members and relations."""
    vintage, features, ways, relations, points = _extract(data)
    parents = defaultdict(set)
    for ref, members in relations.items():
        for typ, _, child in members:
            parents[f"{typ}:{child}"].add(f"r:{ref}")
    for key, row in features.items():
        if not key.startswith("n:"):
            row.update(_geometry(row, ways, relations, points))
        if key in parents:
            row["mapped_parents"] = sorted(parents[key])
            row["review"].append("tagged_member")
    return vintage, features


def _lane(directory):
    require(directory.parent.name == RIGHTS["lane"] and directory.parent.resolve(strict=True) ==
            directory.absolute().parent, "use a separate L-ODBL directory")


def _counts(records):
    summary = dict(features=0, roles=Counter(), named=Counter(), geometry=Counter(), review=Counter(),
                   both_building_and_landuse=0)
    for row in records:
        summary["features"] += 1
        summary["roles"].update(row["roles"])
        if row["fields"].get("name") or row["fields"].get("name:en"):
            summary["named"].update(row["roles"])
        summary["geometry"][row["geometry"]] += 1
        summary["review"].update(row["review"])
        if row["fields"].get("building", "no") != "no" and row["evidence"].get("landuse") == "cemetery":
            summary["both_building_and_landuse"] += 1
    return summary


def _save(directory, source, rows):
    ordered = [rows[key] for key in sorted(rows)]
    require(ordered, "empty map extract")
    shards = []
    for number, (n, body) in enumerate(site.chunks(ordered, max_rows=20000, max_bytes=8 * 1024**2)):
        pin = site.write_new(directory / f"part-{number:04}.jsonl", body)
        shards.append(dict(rows=n, bytes=len(body), sha256=pin))
    totals = _counts(ordered)
    index = dict(format="us-osm-observations-v1", source=source, rights=RIGHTS, shards=shards, totals=totals)
    return dict(index_sha256=site.write_new(directory / "index.json", site.encoded(index)), totals=totals)


def capture(directory, data=None):
    """Validate the entire transfer before parsing and before any row can be written."""
    _lane(directory)
    registry = _registry()
    require(not directory.exists(), "destination exists")
    if data is None:
        data = download()
    digest = _verify(data)
    fetched = datetime.now(timezone.utc).isoformat()
    vintage, rows = project(data)
    require(_registry() == registry, "map source changed during extraction")
    site.new_output(directory)
    provenance = dict(source_id=SOURCE, url=URL, bytes=SIZE, publisher_md5=PUBLISHER_SUM, sha256=digest,
                      registry_sha256=registry, replicated=vintage, input_role="selection,geometry,attributes",
                      area="WGS84 geodesic international acres, mapped extent only")
    result = _save(directory, provenance, rows)
    receipt = dict(verified_utc=fetched, index_sha256=result["index_sha256"], input_sha256=digest)
    result["receipt_sha256"] = site.write_new(directory / "receipt.json", site.encoded(receipt))
    return result


def _validate(row, verify_measurements):
    require(re.fullmatch(r"[nwr]:[1-9][0-9]*", row["id"]) and type(row["version"]) is int and row["version"] > 0
            and datetime.fromisoformat(row["edited"]).tzinfo is not None, "invalid object revision")
    expected = classify({**row["fields"], **row["evidence"]})
    require(expected is not None, "unrecognized map feature")
    if "mapped_parents" in row:
        parents = row["mapped_parents"]
        require(parents and parents == sorted(set(parents)) and
                all(re.fullmatch(r"r:[1-9][0-9]*", p) for p in parents), "invalid parent relation")
        expected["review"].append("tagged_member")
    require(row.keys() - {"id", "version", "edited", "mapped_parents", "geometry", "lat_lon", "acres",
                          "polygons", "dimensions"} == expected.keys() and all(row[k] == v for k, v in expected.items()),
            "field or classification drift")
    if row["geometry"] in {"point", "footprint"}:
        site.coordinates(*row["lat_lon"])
    else:
        require(row["lat_lon"] is None, "unsupported geometry has a marker")
    require((row["geometry"] == "point") == row["id"].startswith("n:"), "invalid point feature")
    if row["geometry"] != "footprint":
        require(row["acres"] is None and row["polygons"] is None and "dimensions" not in row and
                row["geometry"] in {"point", "open_way", "non_area", "missing_outer", "antimeridian",
                                    "short_path", "orphan_hole", "invalid_ring", "invalid_polygon",
                                    "invalid_area", "geometry_error", "unsupported_relation",
                                    "unsupported_member", "missing_member"}, "unsupported map measurement")
        return
    require(row["polygons"] and row["acres"] > 0 and row["dimensions"]["outer_metres"] > 0
            and row["dimensions"]["parts"] == len(row["polygons"]), "invalid measured extent")
    if verify_measurements:
        outer, holes = [], []
        for polygon in row["polygons"]:
            outer.append(polygon[0])
            holes.extend(polygon[1:])
            for ring in polygon:
                require(len(ring) >= 4 and ring[0] == ring[-1], "open boundary")
                for x, y in ring:
                    site.coordinates(y, x)
        measured = footprint(outer, holes)
        require(all(row[k] == v for k, v in measured.items()), "map measurement mismatch")


def observations(directory, pin, *, verify_measurements=False):
    """Stream the pinned observation layer. Exhaust the iterator to verify global totals."""
    _lane(directory)
    index = site.decode(site.checked(directory / "index.json", pin))
    src = index["source"]
    require(index["format"] == "us-osm-observations-v1" and index["rights"] == RIGHTS
            and src["source_id"] == SOURCE and src["registry_sha256"] == _registry()
            and src["url"] == URL and src["bytes"] == SIZE and src["publisher_md5"] == PUBLISHER_SUM
            and src["sha256"] == PBF_SHA256 and src["replicated"].startswith("2026-12-19T")
            and index["shards"], "map provenance drift")
    previous = ""
    observed = _counts([])
    members, relations = set(), set()
    for i, part in enumerate(index["shards"]):
        body = site.checked(directory / f"part-{i:04}.jsonl", part["sha256"], 8 * 1024**2)
        rows = [site.decode(line) for line in body.splitlines()]
        require(len(body) == part["bytes"] and 0 < len(rows) == part["rows"] <= 20000, "truncated map shard")
        for key, value in _counts(rows).items():
            observed[key] += value
        for row in rows:
            _validate(row, verify_measurements)
            require(previous < row["id"], "duplicate or unsorted feature")
            previous = row["id"]
            if previous.startswith("r:"):
                relations.add(previous)
            members.update(row.get("mapped_parents", ()))
            yield row
    require(members <= relations and observed == index["totals"], "unreconciled map extract")


def check(directory, pin):
    return _counts(observations(directory, pin, verify_measurements=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("capture").add_argument("directory", type=Path)
    replay = commands.add_parser("check")
    replay.add_argument("directory", type=Path)
    replay.add_argument("pin")
    args = parser.parse_args()
    try:
        result = capture(args.directory) if args.command == "capture" else check(args.directory, args.pin)
    except (ValueError, OSError, KeyError, IndexError, TypeError, RuntimeError, ImportError, zlib.error) as exc:
        parser.error(f"map verification failed ({type(exc).__name__})")
    sys.stdout.buffer.write(site.encoded(result))
