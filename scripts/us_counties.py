#!/usr/bin/env python3
"""Join the December research snapshots to like-year Census controls, offline.

python3 -IB scripts/us_counties.py build RUN_DIRECTORY NEW_DIRECTORY
python3 -IB scripts/us_counties.py find DIRECTORY INDEX_SHA256 36001 --name 'albany'

RUN_DIRECTORY contains sites/, facilities/, markets/ and bulk/tl_2023_us_county.zip.
These are geography candidates only. A mapped point does not establish parcel
extent, operations, ownership, market area, utilization or revenue.
"""
import argparse
import base64
from bisect import bisect_left, bisect_right
from collections import Counter, defaultdict
import gzip
import io
from math import floor
from pathlib import Path
import struct
import sys
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import us_sites as site
from us_sites import require

PINS = {
    "sites": "3cfa3924c8c0d418be78260245d22cdea77ad0428dd1c10f055782f37f32e0cd",
    "markets": "63ae8420bc3da5a34785850affe4017f93118d58b7f06af542be0adac77d7fb6",
    "facilities": "cc7eaae02cae83ca7a6e6216ba499baa07ce4c435956ba0d199157a8196c29db",
}
TIGER = "692e12c30c83adcaabdbac0d3954fafa55e1c89a24b36d95e72e02dff938652e"
STEM = "tl_2023_us_county"
URL = "https://www2.census.gov/geo/tiger/TIGER2023/COUNTY/" + STEM + ".zip"
# Conservative angular screen for coordinate rounding and NAD83 vs WGS84.
# It is not a bound on source geocoding error.
MARGIN = 0.0001
CODES = ("812210", "812220")


def _county_names(data):
    count, offset, size = struct.unpack_from("<IHH", data, 4)
    require(offset > 32 and data[offset - 1] == 13 and len(data) >= offset + count * size,
            "invalid county table")
    fields = {}
    start = 1
    for i in range(32, offset - 1, 32):
        name = data[i:i + 11].split(b"\0")[0].decode("ascii")
        fields[name] = slice(start, start + data[i + 16])
        start += data[i + 16]
    require(start == size, "unexpected county record width")
    for n in range(count):
        record = data[offset + n*size:offset + (n+1)*size]
        code = record[fields["GEOID"]]
        require(record[0] == 32 and code.isdigit() and len(code) == 5 and
                code == record[fields["STATEFP"]] + record[fields["COUNTYFP"]], "invalid county id")
        yield code.decode("ascii"), record[fields["NAMELSAD"]].decode("utf8").strip()


def polygons(archive):
    """Read only the pinned Census 2023 DBF and corresponding type-5 shape records."""
    data = site.checked(archive, TIGER, 128 * 1024**2)
    with zipfile.ZipFile(io.BytesIO(data)) as z, z.open(STEM + ".shp") as shp:
        require(b"North_American_1983" in z.read(STEM + ".prj"), "unexpected coordinate system")
        header = shp.read(100)
        require(struct.unpack_from(">I", header)[0] == 9994 and
                struct.unpack_from("<II", header, 28) == (1000, 5), "unexpected shape type")
        names = _county_names(z.read(STEM + ".dbf"))
        for n, (code, name) in enumerate(names, 1):
            number, length = struct.unpack(">II", shp.read(8))
            b = shp.read(2 * length)
            kind, left, bottom, right, top, parts, count = struct.unpack_from("<I4dII", b)
            offset = 44 + 4*parts
            require(number == n and kind == 5 and 0 < parts <= count and
                    len(b) == offset + 16*count, "invalid county polygon")
            if code[:2] not in site.STATES:
                continue
            starts = (*struct.unpack_from(f"<{parts}I", b, 44), count)
            require(starts[0] == 0, "unlinked polygon vertices")
            rings = []
            for begin, end in zip(starts, starts[1:]):
                require(begin + 4 <= end <= count, "invalid ring")
                view = memoryview(b)[offset + 16*begin:offset + 16*end]
                ring = list(struct.iter_unpack("<dd", view))
                require(ring[0] == ring[-1], "open ring")
                rings.append(ring)
            yield code, name, (left, bottom, right, top), rings
        require(not shp.read(1), "unmapped polygon")


def _band(y):
    return floor(y * 100)


def edges(rings):
    """Bucket edges by latitude for repeated even-odd tests across all parts and holes."""
    bands = defaultdict(list)
    for ring in rings:
        for a, b in zip(ring, ring[1:]):
            (x, y), (u, v) = (a, b) if a[1] <= b[1] else (b, a)
            dx, dy = u - x, v - y
            edge = x, y, v, dx, dy, dx*dx + dy*dy
            for k in range(_band(y - MARGIN), _band(v + MARGIN) + 1):
                bands[k].append(edge)
    return bands


def membership(bands, lon, lat):
    inside = False
    for x, y, top, dx, dy, length2 in bands.get(_band(lat), ()):
        if not y - MARGIN <= lat <= top + MARGIN:
            continue
        a, b = lon - x, lat - y
        if y <= lat < top and a * dy < b * dx:
            inside = not inside
        if min(0, dx) - MARGIN <= a <= max(0, dx) + MARGIN:
            t = min(1, max(0, (a*dx + b*dy)/length2)) if length2 else 0
            if (a - t*dx)**2 + (b - t*dy)**2 <= MARGIN**2:
                return "boundary"
    return "inside" if inside else "outside"


def locate(points, shapes, *, infer_missing_state=False):
    """A unique interior may supply an absent state only for an explicitly opted-in source."""
    ordered = sorted((r["lat_lon"][0], r["lat_lon"][1], r["id"]) for r in points if r["lat_lon"])
    latitudes = [p[0] for p in ordered]
    hits = defaultdict(list)
    near = set()
    names = {}
    for code, name, (left, bottom, right, top), rings in shapes:
        require(code not in names, "repeated county")
        names[code] = name
        start = bisect_left(latitudes, bottom - MARGIN)
        end = bisect_right(latitudes, top + MARGIN)
        bands = None
        for i in range(start, end):
            lat, lon, key = ordered[i]
            if not left - MARGIN <= lon <= right + MARGIN:
                continue
            if bands is None:
                bands = edges(rings)
            hit = membership(bands, lon, lat)
            if hit == "boundary":
                near.add(key)
            if hit != "outside":
                hits[key].append(code)
    for point in points:
        key = point["id"]
        options = sorted(hits.get(key, []))
        if not point["lat_lon"]:
            reason = "unlocated"
        elif key in near:
            reason = "boundary"
        elif not options:
            reason = "outside"
        elif len(options) > 1:
            reason = "overlap"
        elif infer_missing_state and point["state"] is None:
            point["state"] = site.STATES[options[0][:2]]
            reason = "interior"
        elif site.STATES[options[0][:2]] != point["state"]:
            reason = "state_conflict"
        else:
            reason = "interior"
        point["geography"] = reason
        point["county_fips"] = options[0] if reason == "interior" else None
        if reason != "interior":
            point["possible_counties"] = options
    return names


def observations(root):
    for source, pin in PINS.items():
        folder = root / source
        index = site.decode(site.checked(folder / "index.json", pin))
        for state in sorted(site.US):
            for row in site.read_region(folder, index, state):
                row["dataset"] = source
                yield row


def build(root, directory):
    site.new_output(directory, root / "sites", root / "markets", root / "facilities", root / "bulk")
    records = list(observations(root))
    points = [r for r in records if "lat_lon" in r]
    names = locate(points, polygons(root / "bulk" / (STEM + ".zip")))
    require(len(names) == 3144 and {site.STATES[c[:2]] for c in names} == site.US,
            "incomplete county coverage")
    counts = defaultdict(Counter)
    for point in points:
        counts[point["county_fips"]][point["id"].split(":")[0]] += 1
    cbp = {(r["geo"], r["naics"]): r["establishments"] for r in records if "geo" in r}
    require(all(len(geo) == 2 or geo in names for geo, _ in cbp), "unmatched CBP geography")
    for geo, name in names.items():
        records.append(dict(id="county:" + geo, name=name, state=site.STATES[geo[:2]],
                            county_fips=geo, points=counts[geo], dataset="TIGER2023",
                            county_employers={code: cbp.get((geo, code)) for code in CODES},
                            state_employers={code: cbp[geo[:2], code] for code in CODES}))
    geography = Counter(p["geography"] for p in points)
    info = dict(inputs=PINS, boundaries=URL, sha256=TIGER, margin_degrees=MARGIN, geography=geography)
    return dict(site.publish(directory, records, info), geography=geography)


def lookup(directory, pin, fips, name):
    require(len(fips) == 5 and fips[:2] in site.STATES, "invalid FIPS")
    index = site.decode(site.checked(directory / "index.json", pin))
    require(index["provenance"]["sha256"] == TIGER and index["provenance"]["inputs"] == PINS,
            "wrong research vintage")
    region = list(site.read_region(directory, index, site.STATES[fips[:2]]))
    rows = {r["id"]: r for r in region}
    require("county:" + fips in rows, "county unavailable")
    result = [rows["county:" + fips]]
    query = site.normalized(name)
    require(name is None or query, "empty search")
    for row in region:
        if row.get("county_fips") == fips and "lat_lon" in row and query in site.normalized(row["name"]):
            result.append(row)
            if "corporation" in row:
                result.append(rows[row["corporation"]])
    matched = {r["id"] for r in result}
    for row in region:
        if row.get("location") in matched or row.get("point") in matched:
            result.append(row)
    return list({r["id"]: r for r in result}.values())


def outline(ring):
    """Display only. Retain turns outside a 0.002 degree box, in thousandths of a degree."""
    x, y = ring[0]
    result = []
    for lon, lat in ring:
        if not result or abs(lon - x) >= .002 or abs(lat - y) >= .002:
            x, y = lon, lat
            result.extend((round(lon * 1000), round(lat * 1000)))
    return result if len(result) >= 6 else []


def browser(directory, pin, destination):
    """One self-contained HTML file, decompressing only the selected state on demand."""
    index = site.decode(site.checked(directory / "index.json", pin))
    require(index["provenance"]["sha256"] == TIGER and index["provenance"]["inputs"] == PINS
            and set(index["shards"]) == site.US, "unexpected county index")
    site.new_output(destination, directory)
    drawings = {}
    for code, _, _, rings in polygons(directory.parent / "bulk" / (STEM + ".zip")):
        drawings[code] = [line for ring in rings if (line := outline(ring))]
    chunks = {}
    totals = Counter()
    for state in sorted(site.US):
        rows = list(site.read_region(directory, index, state))
        for row in rows:
            if row["id"].startswith("county:"):
                row["outlines"] = drawings.pop(row["county_fips"])
        totals.update(r["id"].split(":")[0] for r in rows)
        data = gzip.compress(site.encoded(rows), compresslevel=5, mtime=0)
        chunks[state] = base64.b64encode(data).decode("ascii")
    require(not drawings and totals == index["counts"], "observation totals differ")
    template = Path(__file__).with_suffix(".html").read_bytes()
    require(template.count(b"__STATES__") == 1, "bad browser template")
    page = template.replace(b"__STATES__", site.encoded(chunks)).replace(b"__INDEX__", pin.encode("ascii"))
    return dict(html_sha256=site.write_new(destination / "index.html", page), counts=totals)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    make = sub.add_parser("build")
    make.add_argument("root", type=Path)
    make.add_argument("directory", type=Path)
    find = sub.add_parser("find")
    find.add_argument("directory", type=Path)
    find.add_argument("pin")
    find.add_argument("county")
    find.add_argument("--name")
    view = sub.add_parser("browser")
    view.add_argument("directory", type=Path)
    view.add_argument("pin")
    view.add_argument("destination", type=Path)
    args = parser.parse_args()
    try:
        if args.action == "build":
            results = [build(args.root, args.directory)]
        elif args.action == "browser":
            results = [browser(args.directory, args.pin, args.destination)]
        else:
            results = lookup(args.directory, args.pin, args.county, args.name)
        for item in results:
            sys.stdout.buffer.write(site.encoded(item))
    except (KeyError, ValueError, OSError, struct.error, zipfile.BadZipFile) as exc:
        parser.error(str(exc))
