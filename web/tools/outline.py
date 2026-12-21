"""Build web/data/states.json, the state outlines under the national twin, from one public-domain Census file.

Input: https://www2.census.gov/geo/tiger/GENZ2023/shp/cb_2023_us_state_20m.zip (cartographic boundaries, 1:20 million)
Output: one list per ring, [lon, lat, lon, lat, ...] in hundredths of a degree, for the 50 states and DC.

Run: python3 -I tools/outline.py cb_2023_us_state_20m.zip
"""

import hashlib
import json
import struct
import sys
import zipfile
from pathlib import Path

PIN = "0fd2d6562708ff8182c00d5d25b5556d049ecf2794d97b89ed2dac4d5e9e2c8d"
STEM = "cb_2023_us_state_20m"
OUT = Path(__file__).resolve().parent.parent / "data" / "states.json"


def require(ok, message):
    if not ok:
        raise SystemExit(f"outline: {message}")


def codes(dbf):
    """The two-digit state code of each record."""
    count, start, width = struct.unpack("<IHH", dbf[4:12])
    offset, at, where = 1, 32, None
    while dbf[at] != 0x0D:
        name = dbf[at:at + 11].split(b"\0")[0].decode("ascii")
        if name == "STATEFP":
            where = (offset, dbf[at + 16])
        offset += dbf[at + 16]
        at += 32
    require(where, "no STATEFP column")
    return [dbf[start + i * width + where[0]:start + i * width + where[0] + where[1]].decode("ascii") for i in range(count)]


def shapes(shp):
    """Every record's rings, as [lon, lat] pairs."""
    at = 100
    while at < len(shp):
        _, words = struct.unpack(">II", shp[at:at + 8])
        body = shp[at + 8:at + 8 + words * 2]
        at += 8 + words * 2
        kind, = struct.unpack("<I", body[:4])
        require(kind == 5, f"shape type {kind}")
        parts, points = struct.unpack("<II", body[36:44])
        starts = [*struct.unpack(f"<{parts}I", body[44:44 + 4 * parts]), points]
        flat = struct.unpack(f"<{points * 2}d", body[44 + 4 * parts:44 + 4 * parts + 16 * points])
        yield [[(flat[2 * i], flat[2 * i + 1]) for i in range(a, b)] for a, b in zip(starts, starts[1:])]


def main():
    require(len(sys.argv) == 2, "name the zip")
    raw = Path(sys.argv[1]).read_bytes()
    require(hashlib.sha256(raw).hexdigest() == PIN, "a different file")
    with zipfile.ZipFile(sys.argv[1]) as z:
        states, records = codes(z.read(STEM + ".dbf")), list(shapes(z.read(STEM + ".shp")))
    require(len(states) == len(records) == 52, f"{len(records)} records")
    rings = []
    for code, parts in sorted(zip(states, records, strict=True)):
        if code == "72":
            continue
        for ring in parts:
            flat, last = [], None
            for lon, lat in ring:
                point = (round(lon * 100), round(lat * 100))
                if point != last:
                    flat.extend(point)
                last = point
            if len(flat) >= 8:
                rings.append(flat)
    OUT.write_text(json.dumps(rings, separators=(",", ":")) + "\n")
    print(f"outline: {len(rings)} rings, {sum(map(len, rings)) // 2} points, {OUT.stat().st_size} bytes")


if __name__ == "__main__":
    main()
