#!/usr/bin/env python3
"""Build and inspect an owner-only index of government observations on external storage.

python3 -IB scripts/us_sites.py build SNAPSHOT SHA256_OF_SHA256SUMS NEW_DIRECTORY
python3 -IB scripts/us_sites.py find DIRECTORY INDEX_SHA256 NY --name 'Albany Rural'
python3 -IB scripts/us_sites.py find DIRECTORY INDEX_SHA256 NY --id nsd:7009627

Pins come from the capture/build receipt, independent of the files being checked.
All IDs are snapshot-local. No row is a resolved site, a grant or a simulator input.
"""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
import hashlib
import json
import math
from pathlib import Path
import re
import sys
import unicodedata
from urllib.parse import parse_qs, urlsplit

STATES = dict(pair.split(":") for pair in (
    "01:AL 02:AK 04:AZ 05:AR 06:CA 08:CO 09:CT 10:DE 11:DC 12:FL 13:GA 15:HI 16:ID "
    "17:IL 18:IN 19:IA 20:KS 21:KY 22:LA 23:ME 24:MD 25:MA 26:MI 27:MN 28:MS 29:MO "
    "30:MT 31:NE 32:NV 33:NH 34:NJ 35:NM 36:NY 37:NC 38:ND 39:OH 40:OK 41:OR 42:PA "
    "44:RI 45:SC 46:SD 47:TN 48:TX 49:UT 50:VT 51:VA 53:WA 54:WV 55:WI 56:WY"
).split())
US = frozenset(STATES.values())
REGIONS = US | {"GU", "PR", "AS", "VI", "MP"}
MAX_BYTES = 64 * 1024 * 1024
MAX_ROWS = 100_000
NSD = "carto.nationalmap.gov/arcgis/rest/services/structures/MapServer/2/query"
AGENCIES = {
    "ny-cemetery-corps": "data.ny.gov/resource/5wzh-jq4n.json",
    "ny-cemetery-locations": "data.ny.gov/resource/bvve-d2q8.json",
    "ct-funeral": "data.ct.gov/resource/ngch-56tr.json",
    "co-funeral": "data.colorado.gov/resource/7s5z-vewr.json",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(record):
    return (json.dumps(record, allow_nan=False, sort_keys=True, separators=(",", ":"),
                       ensure_ascii=False) + "\n").encode()


def _unique(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate JSON member")
        result[key] = value
    return result


def decode(data):
    try:
        return json.loads(data, object_pairs_hook=_unique)
    except json.JSONDecodeError as exc:
        raise ValueError(f"invalid JSON at line {exc.lineno}, column {exc.colno}") from exc


def _regular(path):
    require(path.absolute() == path.resolve(strict=True) and path.is_file(), "unsafe file path")


def checked(path, expected, limit=MAX_BYTES):
    _regular(path)
    with path.open("rb") as src:
        data = src.read(limit + 1)
    require(0 < len(data) <= limit and digest(data) == expected, f"size or digest mismatch: {path.name}")
    return data


def new_output(path, *inputs):
    """Require an existing external parent, same device as inputs, and a fresh child."""
    parent = path.parent.resolve(strict=True)
    require(path.absolute().parent == parent and path.name not in {"", ".", ".."}, "unsafe destination")
    dev = parent.stat().st_dev
    # macOS has a separate internal data volume. Checking / alone is insufficient.
    for internal in (Path("/"), Path.home(), Path("/System/Volumes/Data"), Path(__file__)):
        require(not internal.exists() or dev != internal.stat().st_dev, "external disk required")
    for source in inputs:
        root = source.resolve(strict=True)
        require(source.absolute() == root and root.stat().st_dev == dev and
                root not in (parent, *parent.parents), "use a sibling on the capture disk")
    path.mkdir()


def write_new(path, data):
    with path.open("xb") as dst:
        dst.write(data)
    return digest(data)


class Capture:
    def __init__(self, root, pin):
        self.root = root
        self.pin = pin
        self.files = {}
        self.sources = {}
        for line in checked(root / "SHA256SUMS", pin, 2**20).decode().splitlines():
            match = re.fullmatch(r"([a-f0-9]{64})  ([\w.-]+(?:/[\w.-]+)*)", line, re.ASCII)
            require(match and not {".", ".."}.intersection(match[2].split("/")), "invalid manifest")
            require(match[2] not in self.files, "duplicate manifest entry")
            self.files[match[2]] = match[1]

    def read(self, name):
        require(name in self.files, f"missing manifest entry: {name}")
        return checked(self.root / name, self.files[name])

    def raw(self, name, endpoint):
        path = "raw/" + name
        meta = decode(self.read(path + ".metadata.json"))
        data = self.read(path)
        url = urlsplit(meta["url"])
        require(meta["requested"] == meta["url"] and url.scheme == "https" and
                url.netloc + url.path == endpoint and not url.fragment and meta["http"] == 200 and
                datetime.fromisoformat(meta["retrieved"]).tzinfo and
                meta["bytes"] == len(data) and meta["sha256"] == self.files[path],
                f"wrong source or metadata: {name}")
        self.sources[name] = meta
        return data

    def records(self, stem):
        rows = decode(self.raw(stem + ".json", AGENCIES[stem]))
        require(isinstance(rows, list) and 0 < len(rows) < 10000, f"empty or capped: {stem}")
        return rows

    def nsd(self, suffix):
        name = "nsd-" + suffix + ".json"
        data = self.raw(name, NSD)
        query = parse_qs(urlsplit(self.sources[name]["url"]).query)
        require(query.get("where") == ["FCODE=82010"], "unexpected USGS class")
        if suffix.isdigit():
            require(query["resultOffset"] == [str(int(suffix))] and
                    query["resultRecordCount"] == ["2000"] and query["outSR"] == ["4326"]
                    and query["orderByFields"] == ["OBJECTID ASC"], "unexpected USGS window")
        return decode(data)


def coordinates(lat, lon):
    require(type(lat) in (int, float) and type(lon) in (int, float) and
            -90 <= lat <= 90 and -180 <= lon <= 180, "invalid coordinates")
    return [lat, lon]


def optional_point(lat, lon):
    if lat in ("", None) and lon in ("", None):
        return None
    require(all(isinstance(v, str) and v.strip() for v in (lat, lon)), "partial or invalid point")
    return coordinates(float(lat), float(lon))


def cemetery_points(capture):
    ids = capture.nsd("82010-ids")["objectIds"]
    remaining = set(ids)
    count = capture.nsd("82010-count")["count"]
    require(type(count) is int and count == len(remaining) == len(ids) ==
            capture.nsd("82010-final")["count"] and count > 0 and
            all(type(i) is int and i > 0 for i in ids), "unstable or repeated USGS IDs")
    permanent = Counter()
    states = set()
    points = []
    last = 0
    for start in range(0, count, 2000):
        page = capture.nsd(f"{start:06}")
        require(page["spatialReference"]["wkid"] == 4326 and
                len(page["features"]) == min(2000, count - start), "invalid USGS page")
        for position, feature in enumerate(page["features"], 1):
            a, g = feature["attributes"], feature["geometry"]
            obj, pid, state = a["objectid"], a["permanent_identifier"].casefold(), a["state"]
            require(type(obj) is int and obj > last and obj in remaining and
                    a["fcode"] == 82010 and pid.strip() and state in REGIONS, "invalid USGS feature")
            remaining.remove(obj)
            last = obj
            permanent[pid] += 1
            states.add(state)
            points.append(dict(id=f"nsd:{obj}", state=state, name=a["name"], permanent_id=pid,
                               source=f"nsd-{start:06}.json", row=position, city=a.get("city"),
                               address=a.get("address"), zip=a.get("zipcode"), gnis=a.get("gnis_id"),
                               location_type=a["pointlocationtype"], loaded_ms=a["loaddate"],
                               lat_lon=coordinates(g["y"], g["x"])))
    require(not remaining and US <= states, "incomplete USGS coverage")
    for point in points:
        point["permanent_id_count"] = permanent[point["permanent_id"]]
    return points


def credentials(state, rows):
    by_id = {}
    for position, r in enumerate(rows, 1):
        require(r["state"] == state, "out-of-state credential")
        if state == "CT":
            require(r["type"] in {"BUSINESS", "COMPANY", "CORPORATION"} and
                    r["active"] == "1" and r["credentialtype"] == "FH", "outside CT scope")
            code, name, status = r["fullcredentialcode"], r["businessname"], r["status"]
            fields = dict(address=r.get("address"), zip=r.get("zip"), dba=r.get("dba"),
                          effective=r["effectivedate"], expires=r["expirationdate"])
        else:
            require(state == "CO" and r["licensetype"] == "FES" and
                    r["licensestatusdescription"] in {"Active", "Active - With Conditions"},
                    "outside CO scope")
            code, name, status = r["licensenumber"], r["entityname"], r["licensestatusdescription"]
            fields = dict(mail_zip=r.get("mailzipcode"), first_issued=r["licensefirstissuedate"],
                          expires=r["licenseexpirationdate"])
        require(code.strip() and name.strip() and status.strip(), "missing credential evidence")
        if code in by_id:
            original, prior = by_id[code]
            require(original == r, "conflicting credential")
            prior["rows"].append(position)
        else:
            by_id[code] = r, dict(id=f"license:{state}:{code}", name=name, status=status,
                                  source=state.lower() + "-funeral.json", state=state, rows=[position],
                                  city=r.get("city"), **fields)
    return [record for _, record in by_id.values()]


def normalized(name):
    text = unicodedata.normalize("NFKC", name or "").casefold()
    return " ".join(re.findall(r"[^\W_]+", text))


def _distance(a, b):
    lat, lon, x, y = map(math.radians, [*a, *b])
    h = math.sin((lat-x)/2)**2 + math.cos(lat)*math.cos(x)*math.sin((lon-y)/2)**2
    return 12742000 * math.asin(math.sqrt(min(1, h)))


def new_york(corps, locations, points):
    names = defaultdict(list)
    for point in points:
        if point["state"] == "NY" and normalized(point["name"]):
            names[normalized(point["name"])].append(point)
    result, pairs, references = [], [], Counter()
    seen = set()
    for i, r in enumerate(corps, 1):
        key = r["cemid"]
        require(key.strip() and key not in seen, "duplicate or blank NY corporation")
        seen.add(key)
        result.append(dict(id="corp:" + key, source="ny-cemetery-corps.json", row=i,
                           state="NY", name=r.get("cemetery_name"), status=r["status"],
                           county=r["county"], crematory=r.get("crematory"),
                           mausoleum=r.get("communitymausoleum"), since=r.get("activesince"),
                           ended=r.get("abandonedormergedon"), successor=r.get("takenoverbycemetery")))
    for i, r in enumerate(locations, 1):
        require(r["cemid"] in seen, "unmatched NY corporation")
        lat, lon = r.get("latitude"), r.get("longitude")
        coords = optional_point(lat, lon)
        loc = dict(id=f"location:{i}", state="NY", name=r.get("cemeteryname"), lat_lon=coords,
                   source="ny-cemetery-locations.json", row=i, corporation="corp:" + r["cemid"],
                   swis=r.get("swis"), parcel=r.get("taxparcel"), town=r.get("citytownname"))
        result.append(loc)
        if coords:
            for point in names[normalized(loc["name"])]:
                distance = _distance(coords, point["lat_lon"])
                if distance <= 250:
                    pair = dict(id=f"candidate:{i}:" + point["id"], state="NY", name=loc["name"],
                                location=loc["id"], point=point["id"], distance_m=round(distance, 2),
                                review="unreviewed", reused_id=point["permanent_id_count"] > 1)
                    references.update([loc["id"], point["id"]])
                    pairs.append(pair)
    for pair in pairs:
        pair["location_matches"] = references[pair["location"]]
        pair["point_matches"] = references[pair["point"]]
    return result + pairs


def chunks(records, max_rows=MAX_ROWS, max_bytes=MAX_BYTES):
    buffer = bytearray()
    count = 0
    for record in records:
        line = encoded(record)
        require(len(line) <= max_bytes, "oversized record")
        if count == max_rows or len(buffer) + len(line) > max_bytes:
            yield count, buffer
            buffer, count = bytearray(), 0
        buffer.extend(line)
        count += 1
    if count:
        yield count, buffer


def publish(directory, records, provenance):
    groups = defaultdict(list)
    ids = set()
    totals = Counter()
    for r in records:
        require(r["state"] in REGIONS | {"US"} and r["id"] not in ids, "invalid or duplicate observation")
        ids.add(r["id"])
        groups[r["state"]].append(r)
        totals[r["id"].split(":")[0]] += 1
    require(ids, "no observations")
    catalog = {}
    for state, group in sorted(groups.items()):
        catalog[state] = []
        for i, (size, data) in enumerate(chunks(sorted(group, key=lambda r: r["id"]))):
            sha = write_new(directory / f"{state}-{i:04}.jsonl", data)
            catalog[state].append(dict(count=size, bytes=len(data), sha256=sha))
    index = dict(format="research-observations-v1", provenance=provenance, counts=totals, shards=catalog)
    # Only a complete run produces a root digest. Failed runs cannot be resumed in place.
    pin = write_new(directory / "index.json", encoded(index))
    return dict(index_sha256=pin, counts=totals)


def build(snapshot, pin, directory):
    capture = Capture(snapshot, pin)
    new_output(directory, snapshot)
    records = cemetery_points(capture)
    records.extend(new_york(capture.records("ny-cemetery-corps"),
                            capture.records("ny-cemetery-locations"), records))
    for state in ("CT", "CO"):
        records.extend(credentials(state, capture.records(state.lower() + "-funeral")))
    return publish(directory, records, dict(capture_sha256=pin, sources=capture.sources))


def read_region(directory, index, region):
    require(index["format"] == "research-observations-v1" and region in REGIONS | {"US"} and
            index["shards"].get(region), "region absent from research index")
    previous = ""
    for i, shard in enumerate(index["shards"][region]):
        data = checked(directory / f"{region}-{i:04}.jsonl", shard["sha256"])
        lines = data.splitlines()
        require(len(data) == shard["bytes"] and 0 < len(lines) == shard["count"] <= MAX_ROWS,
                "shard size mismatch")
        for line in lines:
            r = decode(line)
            require(r["state"] == region and r["id"] > previous, "misplaced or duplicate observation")
            previous = r["id"]
            yield r


def find(directory, pin, state, *, identifier=None, name=None):
    index = decode(checked(directory / "index.json", pin))
    term = normalized(name)
    require(bool(identifier) != bool(term), "provide one nonempty search")
    # Finish checking the entire region before emitting even the first match.
    matches = [r for r in read_region(directory, index, state)
               if (identifier == r["id"] if identifier else term in normalized(r.get("name")))]
    return matches


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_subparsers(dest="action", required=True)
    for action in ("build", "find"):
        cmd = actions.add_parser(action)
        cmd.add_argument("source", type=Path)
        cmd.add_argument("sha256")
        if action == "build":
            cmd.add_argument("directory", type=Path)
        else:
            cmd.add_argument("region")
            group = cmd.add_mutually_exclusive_group(required=True)
            group.add_argument("--id")
            group.add_argument("--name")
    args = parser.parse_args()
    try:
        if args.action == "build":
            results = [build(args.source, args.sha256, args.directory)]
        else:
            results = find(args.source, args.sha256, args.region, identifier=args.id, name=args.name)
        for result in results:
            sys.stdout.buffer.write(encoded(result))
    except (OSError, KeyError, ValueError, TypeError, AttributeError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
