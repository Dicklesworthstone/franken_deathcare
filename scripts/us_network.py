#!/usr/bin/env python3
"""Self-contained, owner-only ODbL research network. Requires shapely and scipy to assemble.

python3 -IB scripts/us_network.py build RUN MAP MAP_SHA256 NEW_DIRECTORY
python3 -IB scripts/us_network.py find DIRECTORY INDEX_SHA256 --id nsd:6648784
python3 -IB scripts/us_network.py find DIRECTORY INDEX_SHA256 --name "Albany Rural" [--state NY]

RUN holds the pinned counties, bulk, va-archive and rosters directories. MAP and
NEW_DIRECTORY are siblings under L-ODBL. This derivative never writes back into
any input. Identifiers refer to observations within their original snapshots.
"""
import argparse
import base64
from collections import Counter, defaultdict
import gzip
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_counties as geo
import us_osm as osm
import us_sites as site
from us_va_cemeteries import STATE_CODES
from us_sites import require

PINS = {
    "counties": "838648d70cbe4dd961afc08faf8716523245a83c26eaa0185984ed60442ab4dd",
    "rosters": "a0641d8f0a124fc0ffc191688f0d4a162673bf9483d5b7fc598737b7cc9a1fb0",
    "va-archive": "0af26bbe883479edb40b2ff0984c40a1f32eff898f0a9b6d5fbb66cc3b125cb5",
}
TARGETS = ("funeral_home", "crematorium", "cemetery")
ROLES = dict(nsd="cemetery", location="cemetery", va="cemetery", corp="corporation",
             board="credential", org="nonprofit", epa="regulatory_lead")
EARTH_METRES = 6371008.8
MILE_METRES = 1609.344
UNKNOWN = "Unassigned"
LONG_NAMES = {site.normalized(name): code for name, code in STATE_CODES.items() if code in site.US}
LIMITATIONS = (
    "Distinct observations can describe the same premises. A label, code, proximity or overlap does not "
    "establish identity, ownership, licensing or operation. Mapped acres describe outlines only. "
    "Remaining burial space, throughput, service territories and travel times are unknown."
)


def _government(root):
    indexes = {key: site.decode(site.checked(root / key / "index.json", pin)) for key, pin in PINS.items()}
    controls, rows, leads = {}, [], []
    counts = Counter()
    for state in sorted(site.US):
        for row in site.read_region(root / "counties", indexes["counties"], state):
            kind = row["id"].split(":")[0]
            counts[kind] += 1
            if kind == "county":
                code = row["county_fips"]
                require(code not in controls and site.STATES[code[:2]] == state, "invalid county control")
                controls[code] = row
            elif kind == "candidate":
                leads.append(row)
            elif kind in ROLES:
                rows.append(row)
            else:
                # 2023 CBP values are already in county profiles. The 860 dated board
                # histories below replace the earlier active-marker-only projection.
                require(kind in ("license", "cbp"), "unhandled observation kind")
    require(counts == indexes["counties"]["counts"] and len(controls) == 3144, "incomplete county evidence")
    boards = [row for state in ("CT", "CO") for row in site.read_region(root / "rosters", indexes["rosters"], state)]
    require(len(boards) == indexes["rosters"]["counts"]["board"], "incomplete business roster")
    for row in boards:
        row["name"] = " / ".join(row["names"])
        rows.append(row)
    for row in indexes["va-archive"]["inventory"]:
        if row["state"] in site.US:
            rows.append(dict(row, id="va:" + str(row["row"]), source="53xn-r2pz", period="2017-01-01/2017-02-03",
                             inventory_updated="2019-09-12", locator_updated="2022-11-08"))
    for row in rows:
        row["kind"] = row["id"].split(":")[0]
        row["roles"] = [ROLES[row["kind"]]]
    return controls, rows, leads


def _map_row(record):
    fields = record["fields"]
    listed = fields.get("addr:state", "").strip().upper()
    state = listed if listed in site.US else None
    return dict(record, id="osm:" + record["id"], state=state, kind="osm",
                name=fields.get("name") or fields.get("name:en"), city=fields.get("addr:city"),
                address=" ".join(fields[k] for k in ("addr:housenumber", "addr:street") if k in fields) or None)


def _map_states(points):
    """An unrecognized state tag must never behave like an absent one."""
    for row in points:
        if row["kind"] != "osm":
            continue
        listed = row["fields"].get("addr:state")
        if not listed:
            continue
        if row["state"] is None:
            row["state"] = LONG_NAMES.get(site.normalized(listed), UNKNOWN)
        row["state_basis"] = "unrecognized tag" if row["state"] == UNKNOWN else "address tag"


def _geography(root, controls, records):
    drawings = {}

    def shapes():
        for code, name, box, rings in geo.polygons(root / "bulk" / (geo.STEM + ".zip")):
            require(controls[code]["name"] == name, "county name drift")
            drawings[code] = [line for ring in rings if (line := geo.outline(ring))]
            yield code, name, box, rings

    points = [r for r in records if r["kind"] in ("va", "osm")]
    _map_states(points)
    geo.locate(points, shapes(), infer_missing_state=True)
    require(drawings.keys() == controls.keys() and all(drawings.values()), "missing county geometry")
    for row in records:
        if row.get("state") is None:
            row["state"] = UNKNOWN
        if row["kind"] == "osm" and "state_basis" not in row:
            row["state_basis"] = "county interior" if row.get("county_fips") else "unresolved"
        if row.get("county_fips"):
            require(controls[row["county_fips"]]["state"] == row["state"]
                    and row["geography"] == "interior", "county assignment conflict")
    return drawings


def _eligible(row):
    return row["kind"] == "osm" and row.get("geography") == "interior" and not row["review"]


def nearest(rows):
    """One nearest other eligible map observation per role, globally across state lines.

    A unit-sphere chord is monotone in great-circle distance. Expand ties before
    ordering by stable observation id. Keep zero-distance neighbours distinct.
    """
    import numpy as np
    from scipy.spatial import cKDTree

    indices = [i for i, row in enumerate(rows) if row.get("lat_lon") and row.get("geography") == "interior"]
    if not indices:
        return
    lat, lon = np.radians([rows[i]["lat_lon"] for i in indices]).T
    points = np.column_stack((np.cos(lat)*np.cos(lon), np.cos(lat)*np.sin(lon), np.sin(lat)))
    for role in TARGETS:
        targets = [j for j, i in enumerate(indices) if _eligible(rows[i]) and role in rows[i]["roles"]]
        if not targets:
            continue
        tree = cKDTree(points[targets])
        distances, matches = tree.query(points, k=3)
        for j, i in enumerate(indices):
            pairs = [(float(d), indices[targets[k]]) for d, k in zip(distances[j], matches[j])
                     if k < len(targets) and indices[targets[k]] != i]
            if not pairs:
                continue
            if len(pairs) > 1 and pairs[1][0] <= pairs[0][0] + 1e-13:
                close = tree.query_ball_point(points[j], pairs[0][0] + 1e-13)
                pairs = [(math.dist(points[j], points[targets[k]]), indices[targets[k]]) for k in close
                         if indices[targets[k]] != i]
            chord, target = min(pairs, key=lambda pair: (pair[0], rows[pair[1]]["id"]))
            metres = round(2 * EARTH_METRES * math.asin(min(1.0, chord / 2)))
            rows[i].setdefault("nearest", {})[role] = [target, metres]


def _gnis(value):
    text = str(value or "").strip()
    return str(int(text)) if text.isascii() and text.isdigit() and 0 < len(text) <= 12 and int(text) else None


def _places(row):
    if row["kind"] == "board":
        return {(name, v.get("city")) for v in row["versions"] for name in (v["name"], v.get("dba")) if name}
    return {(row.get("name"), row.get("city") or row.get("town") or row.get("filing_city"))}


STREET_ENDINGS = {"street": "st", "avenue": "ave", "road": "rd", "drive": "dr", "lane": "ln",
                  "highway": "hwy", "boulevard": "blvd", "parkway": "pkwy", "court": "ct",
                  "place": "pl", "terrace": "ter", "circle": "cir"}


def _addresses(row):
    """Numbered address candidates. Keep unit, direction, city and state, including past board versions."""
    for version in row["versions"] if row["kind"] == "board" else [row]:
        city = site.normalized(version.get("city"))
        tokens = site.normalized(version.get("address")).split()
        if not city or len(tokens) < 3 or not tokens[0].isdecimal() or not int(tokens[0]):
            continue
        tokens[-1] = STREET_ENDINGS.get(tokens[-1], tokens[-1])
        yield row["state"], city, tuple(tokens)


def link_evidence(rows, leads):
    """Preserve competing, symmetric evidence edges. Never collapse their endpoints."""
    from shapely import Polygon, MultiPolygon, STRtree, points

    by_id = {r["id"]: i for i, r in enumerate(rows)}
    require(len(rows) == len(by_id), "repeated observation key")
    edges = defaultdict(set)

    def link(i, j, reason):
        require(i != j, "self evidence link")
        edges[min(i, j), max(i, j)].add(reason)

    for lead in leads:
        require(lead["review"] == "unreviewed", "unsupported NY candidate status")
        link(by_id[lead["point"]], by_id[lead["location"]], "ny_candidate")
    polygons, shapes, points_to_test = [], [], []
    gnis, places, addresses = defaultdict(list), defaultdict(set), defaultdict(set)
    for i, row in enumerate(rows):
        kind = row["kind"]
        if kind == "location" and row.get("corporation"):
            link(i, by_id[row["corporation"]], "registration")
        if kind == "nsd" and (code := _gnis(row.get("gnis"))):
            gnis[code].append(i)
        if kind in {"va", "nsd", "location", "epa", "ov"} and row.get("lat_lon"):
            points_to_test.append(i)
        if kind == "osm":
            for parent in row.get("mapped_parents", ()):
                link(i, by_id["osm:" + parent], "member")
            if row["polygons"] and row["geography"] == "interior":
                shapes.append(MultiPolygon([Polygon(p[0], p[1:]) for p in row["polygons"]]))
                polygons.append(i)
        if row["state"] in site.US:
            if kind in {"osm", "board", "epa"}:
                for address in _addresses(row):
                    addresses[address].add(i)
            for name, city in _places(row):
                key = row["state"], site.normalized(city), site.normalized(name)
                if all(key):
                    places[key].add(i)
    for i, row in enumerate(rows):
        if row["kind"] == "osm" and (code := _gnis(row["fields"].get("gnis:feature_id"))):
            for j in gnis[code]:
                link(i, j, "gnis")
    if shapes and points_to_test:
        query = points([rows[i]["lat_lon"][::-1] for i in points_to_test])
        point_ids, shape_ids = STRtree(shapes).query(query, predicate="within")
        for p, s in zip(point_ids, shape_ids):
            link(points_to_test[p], polygons[s], "inside")
    for groups, reason in ((places, "name_city"), (addresses, "street_city")):
        for group in groups.values():
            for i in group:
                for j in group:
                    if i < j and rows[i]["kind"] != rows[j]["kind"]:
                        link(i, j, reason)
    counts = Counter()
    for (i, j), reasons in sorted(edges.items()):
        counts.update(reasons)
        for src, dst in ((i, j), (j, i)):
            rows[src].setdefault("links", []).append([dst, sorted(reasons)])
    return dict(pairs=len(edges), reasons=counts)


def _summary(row):
    fields = row.get("fields", {})
    label = row.get("name") or fields.get("brand")
    flags = list(row.get("review", [])) if row["kind"] in ("osm", "ov") else []
    if row.get("animal_term"):
        flags.append("animal_term")
    if row.get("geography") and row["geography"] != "interior":
        flags.append(row["geography"])
    if row.get("gnis_outside"):
        flags.append("gnis_outside")
    if row.get("outline_matches") == "multiple":
        flags.append("multiple_outlines")
    return [row["id"], label, row["state"], row.get("county_fips"), row["roles"],
            row.get("lat_lon"), row.get("acres"), flags, row.get("city") or row.get("town")
            or row.get("filing_city"), row.get("address"), row.get("zip") or fields.get("addr:postcode"),
            row.get("outline_matches"), row.get("agency_leads")] + ([row["anchor"]] if "anchor" in row else [])


def _pack(value):
    payload = gzip.compress(site.encoded(value), compresslevel=6, mtime=0)
    return base64.b64encode(payload).decode("ascii")


def _unpack(block):
    return site.decode(gzip.decompress(base64.b64decode(block, validate=True)))


def _coverage(rows, controls):
    states = {state: Counter() for state in sorted(site.US | {UNKNOWN})}
    counties = defaultdict(Counter)
    county_names = defaultdict(Counter)
    county_matches = defaultdict(Counter)
    by_source = defaultdict(Counter)
    geometry = defaultdict(Counter)
    home_leads = Counter()
    sources, roles, names, geo_counts = Counter(), Counter(), Counter(), Counter()
    corroboration = Counter()
    for row in rows:
        sources[row["kind"]] += 1
        states[row["state"]][row["kind"]] += 1
        if row.get("geography"):
            by_source[row["kind"]][row["geography"]] += 1
        if row["kind"] == "nsd":
            links = row.get("links", ())
            hits = {j for j, why in links if "inside" in why and "cemetery" in rows[j]["roles"]}
            matches = "multiple" if len(hits) > 1 else "one" if hits else "none"
            row["outline_matches"] = matches
            corroboration[matches] += 1
            if row.get("county_fips"):
                county_matches[row["county_fips"]][matches] += 1
            shared = [j for j, why in links if "gnis" in why]
            if shared:
                corroboration["gnis_match"] += 1
                # Test only outlines actually admitted to the spatial join. Identifiers
                # can point to several candidates. Retain every conflicting pair.
                outside = [rows[j]["id"] for j in shared if j not in hits and rows[j]["polygons"]
                           and "cemetery" in rows[j]["roles"] and rows[j]["geography"] == "interior"]
                if outside:
                    row["gnis_outside"] = outside
                    corroboration["gnis_outside"] += 1
        if row["kind"] != "osm":
            continue
        if "funeral_home" in row["roles"]:
            row["agency_leads"] = sorted({rows[j]["kind"] for j, _ in row.get("links", ())
                                          if rows[j]["kind"] in {"board", "epa"}})
            home_leads.update(row["agency_leads"])
            home_leads["any" if row["agency_leads"] else "none"] += 1
        geo_counts[row["geography"]] += 1
        if row["geography"] == "interior":
            roles.update(row["roles"])
            for role in row["roles"]:
                geometry[role][row["geometry"]] += 1
            if row["name"]:
                names.update(row["roles"])
                county_names[row["county_fips"]].update(row["roles"])
            states[row["state"]].update(row["roles"])
            counties[row["county_fips"]].update(row["roles"])
    for code, region in controls.items():
        region["mapped"] = counties[code]
        region["named_map_roles"] = county_names[code]
        region["usgs_outlines"] = county_matches[code]
    return dict(states=states, sources=sources, geography=geo_counts, mapped_roles=roles, named_roles=names,
                geography_by_source=by_source, geometry_by_role=geometry, mapped_home_leads=home_leads,
                usgs_cemetery_outlines=corroboration,
                states_with_homes=sum(states[s]["funeral_home"] > 0 for s in site.US),
                counties_with_homes=sum(bool(c["funeral_home"]) for c in counties.values()),
                counties_with_cemeteries=sum(bool(c["cemetery"]) for c in counties.values()),
                positive_cbp_no_mapped_home=sum(bool(c["county_employers"]["812210"]) and not c["mapped"]["funeral_home"]
                                                for c in controls.values()))


def _metadata(rows, controls, evidence, provenance):
    summary = _coverage(rows, controls)
    summary.update(observations=len(rows), links=evidence,
                   proximity_edges=sum(len(row.get("nearest", {})) for row in rows))
    return dict(summary=summary, provenance=provenance, rights=osm.RIGHTS,
                limitations=LIMITATIONS, targets=TARGETS, sphere_metres=EARTH_METRES, mile_metres=MILE_METRES)


def _publish(directory, rows, controls, drawings, meta, enrich):
    pieces = defaultdict(dict)
    for i, row in enumerate(rows):
        pieces[row["state"]][str(i)] = row
    data = dict(catalog=_pack([_summary(row) for row in rows]), counties=_pack(controls),
                outlines=_pack(drawings), areas={s: _pack(records) for s, records in pieces.items()}, meta=meta)
    extra = enrich(data, rows) if enrich else b""
    template = HERE.joinpath("us_network.html").read_bytes()
    require(template.count(b"__DATA__") == template.count(b"<!--ACCESS-->") == 1, "invalid network template")
    template = template.replace(b"<!--ACCESS-->", extra)
    page = template.replace(b"__DATA__", site.encoded(data).replace(b"<", b"\\u003c"))
    page_pin = site.write_new(directory / "index.html", page)
    index = dict(meta, html_sha256=page_pin)
    pin = site.write_new(directory / "index.json", site.encoded(index))
    return dict(index_sha256=pin, html_sha256=page_pin, observations=len(rows), links=meta["summary"]["links"]["pairs"])


def build(root, mapping, pin, destination, *, enrich=None, places=None):
    osm._lane(destination)
    osm._lane(mapping)
    require(mapping.parent == destination.parent and mapping.parent.parent == root, "separate derivative storage required")
    site.new_output(destination, mapping, *(root / key for key in PINS), root / "bulk")
    controls, rows, leads = _government(root)
    rows.extend(_map_row(r) for r in osm.observations(mapping, pin))
    rows.sort(key=lambda r: (r["kind"] != "osm", not r.get("name"), r.get("name") or "", r["id"]))
    shapes = _geography(root, controls, rows)
    if places:
        rows.extend(places.rows)
        places.annotate(controls)
    evidence = link_evidence(rows, leads)
    nearest(rows)
    provenance = dict(inputs=dict(PINS, osm=pin, tiger2023=geo.TIGER),
                      uses={"osm": ["selection", "geometry", "entity_match", "proximity", "rendering"],
                            "counties": ["value_source", "geometry", "entity_match"],
                            "rosters": ["value_source", "entity_match"],
                            "va-archive": ["value_source", "entity_match"],
                            "tiger2023": ["geometry", "selection", "rendering"]},
                      map_source=site.decode(site.checked(mapping / "index.json", pin))["source"],
                      border_screen_degrees=geo.MARGIN, scope="50 states and DC, unresolved map evidence separate")
    if places:
        provenance["places"] = places.metadata
        provenance["uses"]["places"] = ["selection", "geometry", "entity_match", "proximity", "rendering"]
    return _publish(destination, rows, controls, shapes, _metadata(rows, controls, evidence, provenance), enrich)


def read(directory, pin):
    osm._lane(directory)
    index = site.decode(site.checked(directory / "index.json", pin))
    require(index["rights"] == osm.RIGHTS and all(index["provenance"]["inputs"][k] == v for k, v in PINS.items()),
            "unrecognized network sources")
    page = site.checked(directory / "index.html", index.pop("html_sha256"), 256 * 1024**2)
    body = page.split(b'id="data" type="application/json">', 1)[1].split(b"</script>", 1)[0]
    data = site.decode(body)
    require(data["meta"] == index, "network controls differ")
    return data


def neighborhood(catalog, index, miles):
    """Other clear-county markers within a straight-line radius, including flagged evidence."""
    require(type(miles) in (int, float) and 0 < miles <= 50, "invalid radius")
    require(catalog[index][5] and catalog[index][3], "radius requires a county-assigned marker")
    lat, lon = map(math.radians, catalog[index][5])
    delta = miles * MILE_METRES / EARTH_METRES
    found = []
    for j, row in enumerate(catalog):
        if j == index or not row[5] or not row[3]:
            continue
        y = math.radians(row[5][0])
        if abs(y - lat) > delta:
            continue
        x = math.radians(row[5][1])
        a = math.sin((y - lat) / 2)**2 + math.cos(y)*math.cos(lat)*math.sin((x - lon) / 2)**2
        angle = 2 * math.asin(math.sqrt(min(1, a)))
        if angle <= delta:
            found.append((round(angle * EARTH_METRES), j))
    return sorted(found)


def find(directory, pin, identifier=None, name=None, state=None, radius_miles=None):
    require(bool(identifier) != bool(name) and (not name or site.normalized(name))
            and (state is None or state in site.US | {UNKNOWN}), "invalid facility query")
    require(radius_miles is None or identifier and 0 < radius_miles <= 50, "use a single ID and a radius up to 50 miles")
    payload = read(directory, pin)
    catalog = _unpack(payload["catalog"])
    county = _unpack(payload["counties"])
    selected = defaultdict(list)
    for i, row in enumerate(catalog):
        if state and row[2] != state:
            continue
        if identifier == row[0] or (name and site.normalized(name) in site.normalized(row[1])):
            selected[row[2]].append(i)

    def reference(number):
        key, label, area, fips, roles = catalog[number][:5]
        return dict(id=key, name=label, state=area, county_fips=fips, roles=roles)

    for region, numbers in selected.items():
        records = _unpack(payload["areas"][region])
        for i in numbers:
            r = records[str(i)]
            require(_summary(r) == catalog[i], "misplaced observation")
            close = {role: dict(reference(j), metres=m) for role, (j, m) in r.pop("nearest", {}).items()}
            links = [dict(reference(j), reasons=reasons) for j, reasons in r.pop("links", [])]
            r.pop("polygons", None)
            result = dict(record=r, county=county.get(r.get("county_fips")), nearby=close, evidence=links,
                          rights=osm.RIGHTS, limitations=LIMITATIONS, network_sha256=pin)
            if "places" in payload["meta"]["provenance"]:
                result["places_attribution"] = payload["meta"]["provenance"]["places"]["terms"]
            if radius_miles is not None:
                result["radius_miles"] = radius_miles
                result["within_radius"] = [dict(reference(j), metres=d, flags=catalog[j][7])
                                           for d, j in neighborhood(catalog, i, radius_miles)]
            yield result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("build")
    create.add_argument("root", type=Path)
    create.add_argument("mapping", type=Path)
    create.add_argument("pin")
    create.add_argument("directory", type=Path)
    search = commands.add_parser("find")
    search.add_argument("directory", type=Path)
    search.add_argument("pin")
    search.add_argument("--state")
    search.add_argument("--radius-miles", type=float, help="Other markers within 0–50 straight-line miles of --id")
    by = search.add_mutually_exclusive_group(required=True)
    by.add_argument("--id")
    by.add_argument("--name")
    args = parser.parse_args()
    try:
        if args.command == "build":
            sys.stdout.buffer.write(site.encoded(build(args.root, args.mapping, args.pin, args.directory)))
        else:
            for record in find(args.directory, args.pin, args.id, args.name, args.state, args.radius_miles):
                sys.stdout.buffer.write(site.encoded(record))
    except (ValueError, OSError, KeyError, TypeError, IndexError, ImportError) as exc:
        parser.error(f"network verification failed ({type(exc).__name__})")
