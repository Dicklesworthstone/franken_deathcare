#!/usr/bin/env python3
"""Compare US Overture Places with the atlas without merging identities. See US_ATLAS.md."""
import argparse
import base64
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from hmac import compare_digest
from http.client import IncompleteRead
import math
from pathlib import Path
import re
import struct
import sys
import tomllib
from urllib.request import Request, urlopen

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_access as lab
import us_demography as demo
import us_network as net
import us_sites as site
from us_sites import require

RELEASE = "2026-12-16.0"
BASE = ("https://overturemaps-us-west-2.s3.us-west-2.amazonaws.com/release/"
        + RELEASE + "/theme=places/type=place/")
# S3 composite SHA-256. Each digest authenticates the ordered part digests.
FILES = (
    ("part-00000-38f6937b-ac4b-59f2-ac5e-47ee3b5a3374-c000.zstd.parquet", 816457739,
     "NBZE0UkghwwIJscKUsYnc0WL9IvnB3TU571ll1jP3MY=-13"),
    ("part-00001-1891bcaa-df8b-55ee-8e3c-68ac8e279ed4-c000.zstd.parquet", 883966638,
     "GDEHU+pvBpgPnNX/sWAm27Inmk+q45qrU/LbJcPY+HQ=-14"),
    ("part-00002-41b42bc2-3303-5ce2-bb63-101ca4128dfb-c000.zstd.parquet", 886815306,
     "6o+9rXd6DpP2JVGrMuHVC/U7uq95yL2QV1nZRXx2H80=-14"),
    ("part-00003-b12678f2-83be-53d9-abff-8fcb97ebb400-c000.zstd.parquet", 889989564,
     "K2QEzh+BJpAxRuPEb1SXcLmIUHlVcUxqSydHjU9I3+s=-14"),
    ("part-00004-3e8cb3a2-d543-574c-9e99-6d1fd1952796-c000.zstd.parquet", 812088746,
     "PcXUoKxkkPQSDev/AuL98dhKnXQxCH9a4OrDmoB7ILY=-13"),
    ("part-00005-e973ebe2-316f-57d7-92d6-f2a3a03d5af4-c000.zstd.parquet", 801746762,
     "oY3CQHI59Zy6Tc5HycUOgHK/8tjuI/aEQAAWCFh63yI=-12"),
    ("part-00006-8e461ba2-4cc0-53da-b0b0-58b747e10e1c-c000.zstd.parquet", 827696890,
     "o+xvPmXpj5PBs6up59K4U/KNkAFrI7l88EVpDSq8B8s=-13"),
    ("part-00007-407a46bb-4d0a-57c5-970e-619c3fcea706-c000.zstd.parquet", 783839469,
     "9rBPopVrvkYHzh+ej/xlmVYM7s5bRr/WRrxrmFBF26w=-12"),
    ("part-00008-1989284b-53df-59af-bc74-a6eb9acd4043-c000.zstd.parquet", 795532135,
     "E6ymrhtmSohzeUnK0Y71mJiX9QBq/uTtQMIDkHFE/js=-12"),
    ("part-00009-4649b283-a531-5c97-b62a-64b9267b39ce-c000.zstd.parquet", 778989306,
     "+KyAZ9j2xg/4zh4sng2s/fj78FG9e6kxRPCeaygdxvo=-12"),
    ("part-00010-2259a880-cea5-5571-a523-4e2b0b183fad-c000.zstd.parquet", 787205262,
     "9uqelENYk2Cf3t+Ds3QAR4mAkeMRY2nC/kj5Y9b5a2E=-12"),
    ("part-00011-dec8bc1f-3359-516a-a862-e4a1efc5c206-c000.zstd.parquet", 782954274,
     "t2CtSMcoKKXvPqvoTaHl/j+hDYytZUUaWxX3aiBKBuc=-12"),
    ("part-00012-f053aff0-1e3d-5802-b17e-c77ff8b7145b-c000.zstd.parquet", 799520870,
     "s6OsRs97KOSnlbG1bJnMBtw2hPeMwB9LPicg+kYvzsM=-12"),
    ("part-00013-5d1e52a5-840c-5f3e-80e6-80006c580ba9-c000.zstd.parquet", 787385650,
     "UPID9BaL46+WJZHpxcvpmAhBCoM8ozjpDd4W3Xo3OEI=-12"),
    ("part-00014-eaca0026-27cc-5d1d-8b78-6c053ff70ca1-c000.zstd.parquet", 809963904,
     "O3UJHysEes25LFS5easgkB0fG/5XWAj3lso7uQ+iysE=-13"),
    ("part-00015-5869a337-1c30-5f8b-b560-94c22616ff97-c000.zstd.parquet", 793874911,
     "kySlGgV3/I5yLxJ9Sv7uwME9c0W7uUrbGhjj3YfTgwY=-12"),
)
PART = 64 * 1024**2


def _verify(parts, size, pin):
    require(sum(map(len, parts)) == size and all(len(piece) == PART for piece in parts[:-1]),
            "bad part lengths")
    digest = sha256(b"".join(sha256(block).digest() for block in parts)).digest()
    value = base64.b64encode(digest).decode("ascii")+"-"+str(len(parts))
    require(compare_digest(value, pin), "Places composite checksum changed")


def _download(pool, file):
    name, size, pin = file

    def fetch(i):
        url = BASE + name + "?partNumber=" + str(i+1)
        start = i*PART
        stop = min(start+PART, size)
        for attempt in range(3):
            try:
                req = Request(url, headers={"x-amz-checksum-mode": "ENABLED"})
                with urlopen(req, timeout=120) as response:
                    require(response.url == url and response.status == 206
                            and response.headers["Content-Range"] == f"bytes {start}-{stop-1}/{size}",
                            "unexpected Places range")
                    raw = response.read(stop-start+1)
                    expected = response.headers["x-amz-checksum-sha256"]
                    require(len(raw) == stop-start and expected and compare_digest(
                        base64.b64encode(sha256(raw).digest()).decode("ascii"), expected), "bad Places part")
                    return raw
            except (OSError, IncompleteRead):
                if attempt == 2:
                    raise

    parts = list(pool.map(fetch, range(math.ceil(size/PART))))
    _verify(parts, size, pin)
    return b"".join(parts)


GUIDE = "https://docs.overturemaps.org/guides/places/"
CDLA = "CDLA-Permissive-2.0"
LICENCES = {k: CDLA for k in ("Overture", "Overture-signals", "meta", "Microsoft", "BrightQuery",
                               "DAC", "Krick", "Birdeye", "OpenTravel", "PinMeTo", "RenderSEO", "Uberall")}
LICENCES.update(Foursquare="Apache-2.0", AllThePlaces="CC0-1.0")
MATCH = "funer|cemet|cremat|mortuar|burial|graveyard|mausoleum|columbari|memorial_park|undertaker"
COLUMNS = ["id", "version", "geometry", "taxonomy", "basic_category", "names.primary", "brand.names.primary",
           "operating_status", "confidence", "addresses", "sources"]


def _source():
    root = HERE.parent / "registries"
    raw = (root/"sources.toml").read_bytes()
    sources = [r for r in tomllib.loads(raw.decode())["source"] if r["id"] == "4.16"]
    expected = dict(name="Overture Maps places", tier="T1", verification="P", status="active",
                    publisher="Overture Maps Foundation", access="S3/Azure GeoParquet", disposition="Admitted")
    excluded = site.checked(root/"excluded_sources.toml",
                            "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab")
    require(len(sources) == 1 and expected.items() <= sources[0].items()
            and all(r["source_id"] != "4.16" for r in tomllib.loads(excluded.decode())["excluded"]),
            "Places registry changed")
    return dict(id="4.16", verification="P", registry=site.digest(raw), excluded=site.digest(excluded),
                release=RELEASE, theme="places", region="US", guide=GUIDE, url=BASE,
                scope="Independent research observations only", selection=MATCH)


def _terms(src):
    dataset = src["dataset"]
    provider = src["provider"]
    require(dataset in LICENCES and provider == dataset.split("-")[0].lower()
            and src["license"] == LICENCES[dataset], "unrecognized provider terms")
    return dict(theme="places", region="US", release=RELEASE, provider=provider, dataset=dataset,
                license=src["license"], obligations="Retain attribution, provenance and license. Internal use only.")


def _selected(table):
    import pyarrow.compute as pc
    tax = table["taxonomy"].combine_chunks()
    match = pc.match_substring_regex
    hit = pc.or_kleene(match(pc.struct_field(tax, "primary"), MATCH), match(table["basic_category"], MATCH))
    for name in ("alternates", "hierarchy"):
        values = pc.struct_field(tax, name)
        parents = pc.list_parent_indices(values).filter(match(pc.list_flatten(values), MATCH))
        hit = pc.or_kleene(hit, pc.is_in(_indices(len(values)), value_set=parents))
    return table.filter(hit)


def _indices(size):
    import pyarrow as pa
    import numpy as np
    return pa.array(np.arange(size, dtype=np.int64))


def _point(row, number):
    raw = row["geometry"]
    require(len(raw) == 21 and raw[:5] == b"\x01\x01\0\0\0", "expected a WKB point")
    lon, lat = struct.unpack("<dd", raw[5:])
    require(-180 <= lon <= 180 and -90 <= lat <= 90, "invalid coordinates")
    addresses = row["addresses"] or []
    countries = {a["country"] for a in addresses if a["country"]}
    if countries and countries != {"US"}:
        return None
    if not countries and not (17 <= lat <= 73 and (lon < -65 or lon > 170)):
        return None
    states = {a["region"] for a in addresses if a["region"]}
    if states and states <= site.REGIONS - site.US:
        return None
    state = next(iter(states)) if len(states) == 1 and states <= site.US else None
    sources = row["sources"] or []
    require(sources, "missing provider")
    for src in sources:
        _terms(src)
    lineage = sorted({(s["dataset"], s["update_time"] or "") for s in sources})
    return dict(id="ov:"+row["id"], version=row["version"], file=number, name=(row["names"] or {}).get("primary"),
                brand=((row["brand"] or {}).get("names") or {}).get("primary"), taxonomy=row["taxonomy"],
                category=row["basic_category"], status=row["operating_status"], confidence=row["confidence"],
                lat_lon=[lat, lon], state=state, regions=sorted(states), us_address=bool(countries),
                cities=sorted({a["locality"] for a in addresses if a["locality"]}),
                postcodes=sorted({a["postcode"] for a in addresses if a["postcode"]}), sources=lineage)


def _extract(raw, number):
    import pyarrow as pa
    import pyarrow.parquet as pq
    parquet = pq.ParquetFile(pa.BufferReader(raw))
    records, scanned, selected = [], 0, 0
    for batch in parquet.iter_batches(columns=COLUMNS, batch_size=65536, use_threads=False):
        scanned += batch.num_rows
        for row in _selected(pa.Table.from_batches([batch])).to_pylist():
            selected += 1
            if point := _point(row, number):
                records.append(point)
    require(scanned == parquet.metadata.num_rows, "incomplete Places scan")
    return records, dict(scanned=scanned, selected=selected, retained=len(records), sha256=site.digest(raw))


def capture(folder, *, progress=None):
    """Stream verified files in memory. Write only the bounded projection, never raw parquet."""
    source = _source()
    site.new_output(folder)
    manifest, terms = {}, {}
    with ThreadPoolExecutor(max_workers=12) as pool:
        for i in (3, *[j for j in range(len(FILES)) if j != 3]):
            name, size, checksum = FILES[i]
            rows, receipt = _extract(_download(pool, FILES[i]), i)
            for row in rows:
                for dataset, _ in row["sources"]:
                    if dataset not in terms:
                        item = _terms(dict(dataset=dataset, provider=dataset.split("-")[0].lower(),
                                           license=LICENCES[dataset]))
                        terms[dataset] = dict(item, digest=site.digest(site.encoded(item)))
            block = site.encoded(rows)
            require(len(block) <= site.MAX_BYTES, "oversized Places projection")
            manifest[name] = dict(receipt, size=size, checksum=checksum,
                                  projection=site.write_new(folder / f"places-{i:02}.json", block))
            if progress:
                progress(i, receipt)
    index = dict(source=source, files=manifest, terms=terms)
    return dict(index_sha256=site.write_new(folder / "index.json", site.encoded(index)),
                scanned=sum(v["scanned"] for v in manifest.values()),
                retained=sum(v["retained"] for v in manifest.values()))


TAXONOMY = dict(funeral_service="ov_funeral", cemetery="ov_cemetery", cremation_service="ov_cremation",
                mortuary_service="mortuary", pet_cemetery_and_crematorium_service="ov_pet",
                memorial_park="ov_memorial")
LIMITS = ("Places are dated third-party listings. A funeral service may be an office or intermediary. "
          "A cremation service need not have a retort. Scores and status are source assertions. "
          "No inference of licensure, operation, capacity or number of distinct sites.")
SERVICE = re.compile(r"\b(?:funerals?|funerari[ao]s?|mortuary|mortuaries|undertakers?|tanatorio|obsequies)\b", re.I)
RADIUS = 100


def _validate(index):
    require(index["source"] == _source() and set(index["files"]) == {x[0] for x in FILES},
            "unrecognized Places release")
    for name, size, checksum in FILES:
        f = index["files"][name]
        require(f["size"] == size and f["checksum"] == checksum
                and 0 <= f["retained"] <= f["selected"] <= f["scanned"]
                and re.fullmatch("[a-f0-9]{64}", f["sha256"]), "bad Places file receipt")
    for dataset, terms in index["terms"].items():
        item = _terms(terms)
        require(dataset == item["dataset"] and terms == dict(item, digest=site.digest(site.encoded(item))),
                "unrecognized Places attribution")


def _classify(row):
    """Respect the primary category. Never convert a service listing to an establishment type."""
    labels = {s.removeprefix("US-") for s in row["regions"]}
    if labels and labels <= site.REGIONS - site.US:
        return None
    region = next(iter(labels)) if len(labels) == 1 else None
    state = region if region in site.US else net.UNKNOWN if labels else None
    category = (row["taxonomy"] or {}).get("primary")
    role = TAXONOMY.get(category, "ov_other")
    flags = []
    if role not in lab.PLACES:
        flags.append("other_category")
    if not row["name"] or not row["name"].strip():
        flags.append("unnamed")
    evidence = " ".join([row["name"] or "", row["brand"] or ""])
    if role == "ov_funeral" and not SERVICE.search(evidence):
        flags.append("unclear_service_name")
    if role == "ov_pet" or net.osm.ANIMAL.search(evidence):
        flags.append("animal_term")
    if row["status"] != "open":
        flags.append("unknown_status" if row["status"] is None else "closed_or_other")
    score = row["confidence"]
    if score is not None:
        require(type(score) in (float, int) and 0 <= score <= 1, "invalid confidence")
    if score is None or score < .5:
        flags.append("low_or_missing_confidence")
    elif score < .8:
        flags.append("moderate_confidence")
    return dict(row, kind="ov", state=state, state_basis="address region" if labels else "no region",
                roles=[role], review=flags, city=row["cities"][0] if len(row["cities"]) == 1 else None,
                zip=row["postcodes"][0] if len(row["postcodes"]) == 1 else None)


def _load(folder, pin):
    index = site.decode(site.checked(folder / "index.json", pin))
    _validate(index)
    ids, datasets, rows = set(), set(), []
    for i, (name, _, _) in enumerate(FILES):
        receipt = index["files"][name]
        block = site.decode(site.checked(folder / f"places-{i:02}.json", receipt["projection"]))
        require(len(block) == receipt["retained"], "Places projection count changed")
        for row in block:
            require(row["file"] == i and re.fullmatch(r"ov:[0-9a-f-]{36}", row["id"])
                    and row["id"] not in ids and row["sources"], "duplicate or misplaced listing")
            ids.add(row["id"])
            datasets.update(s for s, _ in row["sources"])
            if record := _classify(row):
                rows.append(record)
    require(datasets == index["terms"].keys(), "missing Places attribution")
    return rows, index


def _clusters(rows):
    """Connected components of nearby in-state listings. Keep every observation intact."""
    from scipy.spatial import cKDTree
    targets = [r for r in rows if r["geography"] == "interior"
               and lab._place_target(r["roles"], r["review"], "ov_cluster")]
    require(targets, "no eligible funeral listings")
    targets.sort(key=lambda r: r["id"])
    parents = list(range(len(targets)))

    def find(i):
        while i != parents[i]:
            parents[i] = parents[parents[i]]
            i = parents[i]
        return i

    tree = cKDTree(lab._vectors([r["lat_lon"] for r in targets]))
    for i, j in tree.query_pairs(2*math.sin(RADIUS / (2*net.EARTH_METRES))):
        if targets[i]["state"] == targets[j]["state"]:
            a, b = find(i), find(j)
            parents[max(a, b)] = min(a, b)
    sizes = Counter(find(i) for i in range(len(targets)))
    for i, row in enumerate(targets):
        row["anchor"] = targets[find(i)]["id"]
        row["group_size"] = sizes[find(i)]
    return dict(metres=RADIUS, groups=len(sizes), multiple=sum(n > 1 for n in sizes.values()),
                max_members=max(sizes.values()), rule="Transitive within-state proximity. No identity merge.")


class Inventory:
    """Self-contained source evidence. Spatial and cross-inventory joins stay in L-ODBL."""

    def __init__(self, root, folder, pin):
        require(folder.parent == root, "use an independent source folder")
        rows, index = _load(folder, pin)
        geo = net.geo
        shapes = geo.polygons(root / "bulk" / (geo.STEM + ".zip"))
        geo.locate(rows, shapes, infer_missing_state=True)
        self.rows = []
        for row in rows:
            if not row["us_address"] and row["geography"] != "interior" and row["state"] not in site.US:
                continue
            if row["state"] is None:
                row["state"] = net.UNKNOWN
            elif not row["regions"] and row["geography"] == "interior":
                row["state_basis"] = "county interior"
            self.rows.append(row)
        self.rows.sort(key=lambda r: (r["roles"][0], r["name"] or "", r["id"]))
        require({r["state"] for r in self.rows} >= site.US, "missing Places jurisdiction")
        self.metadata = dict(index["source"], index_sha256=pin, terms=index["terms"], limits=LIMITS,
                             scanned=sum(r["scanned"] for r in index["files"].values()),
                             retained=sum(r["retained"] for r in index["files"].values()),
                             observations=len(self.rows), geography=Counter(r["geography"] for r in self.rows),
                             roles=Counter(r["roles"][0] for r in self.rows),
                             statuses=Counter(r["status"] or "unknown" for r in self.rows),
                             flags=Counter(reason for r in self.rows for reason in r["review"]),
                             comparisons=lab.PLACES, groups=_clusters(self.rows),
                             funeral_name_rule=SERVICE.pattern, confidence_thresholds=[.8, .5])

    def annotate(self, controls):
        self.count_listings(controls, self.rows)

    @staticmethod
    def count_listings(controls, rows):
        for county in controls.values():
            county["places"] = Counter()
            county["broader_only"] = Counter()
        for r in rows:
            if not r["county_fips"]:
                continue
            county = controls[r["county_fips"]]
            require(county["state"] == r["state"], "Places county conflict")
            counts = county["places"]
            counts["all"] += 1
            if r["roles"] == ["ov_funeral"]:
                counts["listings"] += 1
                if r["review"] and lab._place_target(r["roles"], r["review"], "ov_extended"):
                    # Count each listing once, even when it fails several criteria.
                    county["broader_only"]["+".join(sorted(r["review"]))] += 1
            for role in lab.PLACES:
                if role == "ov_cluster" and r.get("anchor") != r["id"]:
                    continue
                if lab._place_target(r["roles"], r["review"], role):
                    counts[role] += 1
        for county in controls.values():
            counts = county["places"]
            require(counts["ov_extended"] == counts["ov_funeral"] + county["broader_only"].total(),
                    "inconsistent funeral screens")


def build(root, mapping, map_pin, source, pin, destination):
    inventory = Inventory(root, source, pin)
    result = demo.build(root, mapping, map_pin, destination, places=inventory)
    return dict(result, places=inventory.metadata["observations"])


def audit(data, area="US", screen="all"):
    """Rank 2023 employer gaps by 2025 residence estimates. Keep each inventory separate."""
    counties = net._unpack(data["counties"])
    profiles = data["demography"]["profiles"]
    meta = data["meta"]["provenance"]["places"]
    require(all(meta[k] == v for k, v in _source().items()),
            "wrong Places source")
    require(area == "US" or area in site.US or area in counties, "unknown area")
    require(screen in ("all", "gap", "found", "missing"), "unknown screen")
    results, totals, broader = [], Counter(), Counter()
    for code, county in counties.items():
        if area not in (code, county["state"], "US"):
            continue
        firms = county["county_employers"]["812210"]
        osm = county["mapped"].get("funeral_home", 0)
        counts = Counter(county["places"])
        gap = bool(firms and not osm)
        found = counts["ov_funeral"] > 0
        if screen != "all" and (not gap or screen == "found" and not found or screen == "missing" and found):
            continue
        row = profiles[code][-1]
        differences = county["broader_only"]
        broader.update(differences)
        totals.update(counties=1, employers_unknown=int(firms is None), osm_home_records=osm,
                      employer_gaps=int(gap), gaps_with_screened_listing=int(gap and found),
                      deaths=row["deaths"], residents=row["pop"], **counts)
        results.append(dict(county=code, name=county["name"], state=county["state"], cbp_812210=firms,
                            osm_homes=osm, gap=gap, places=counts, broader_only=differences,
                            deaths=row["deaths"], residents=row["pop"]))
    results.sort(key=lambda r: (-r["deaths"], r["county"]))
    return dict(area=area, screen=screen, totals=totals, broader_only=broader, top=results[:25], places=meta,
                rights=data["meta"]["rights"], period="year ending June 2025, residence")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    download = commands.add_parser("capture")
    download.add_argument("directory", type=Path)
    create = commands.add_parser("build")
    create.add_argument("root", type=Path)
    create.add_argument("mapping", type=Path)
    create.add_argument("map_pin")
    create.add_argument("source", type=Path)
    create.add_argument("pin")
    create.add_argument("directory", type=Path)
    report = commands.add_parser("audit")
    report.add_argument("directory", type=Path)
    report.add_argument("pin")
    report.add_argument("--area", default="US")
    report.add_argument("--screen", choices=("all", "gap", "found", "missing"), default="all")
    args = parser.parse_args()
    try:
        if args.command == "capture":
            result = capture(args.directory)
        elif args.command == "build":
            result = build(args.root, args.mapping, args.map_pin, args.source, args.pin, args.directory)
        else:
            result = audit(demo._read(args.directory, args.pin), args.area, args.screen)
            result["network_sha256"] = args.pin
        sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, OSError, TypeError, IndexError, KeyError, ImportError, IncompleteRead) as exc:
        parser.error(f"Places verification failed ({type(exc).__name__})")
