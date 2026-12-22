#!/usr/bin/env python3
"""Two consecutive services on directed roads in the owner-only US atlas. See US_ATLAS.md."""
import argparse
import base64
import gzip
from hmac import compare_digest
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_roads as roads
import us_weather as weather
import us_journey_model as model
import us_journey_trace as trace
import us_journey_ways as ways
import us_disposition as disposition
from us_journey_model import FIRST, SECOND
from us_roads import demo, graph, lab, net, paths, require, site

PAGE_LIMIT = 256 * 1024**2
CAPTURE = "2ebe30c8902c2117a5796fdfdd146afe41e7250b57b90cfea3fdc405b1dd8e6b"
TRACE_CAPTURE = "8341870cf13b11e318055dffaa7f8081d471bc730b05461d93d67e9041db4607"
LAYERS = "3edcd310a6a531f4c39cf21c1038eaf596d86bf5a59bd368b9616160a6ba5a15"
DISPOSITION = "6c440834c8e4f2bc150bf938dff4121ca4d6fe830349ab90c38efa7c4128ecaa"
WINTER_ALLOCATION = "63650f52d880d23368bc0113efb7ec8ec0790efb2777cfefebe08453aacde075"
TRACES = dict(schema=1, choice="Default BG journeys with greatest positive resident-metres saved per state "
              "by choosing minimum total instead of nearest feasible provider. Ties use ascending center ID.",
              geometry="Directed arcs verified before simplification. Backdrop is a sample of nearby roads.")
METHOD = dict(schema=1, starts=list(paths.STARTS), ends=list(paths.ENDS), levels=list(lab.LEVELS),
              miles=[FIRST, SECOND], entry=list(roads.ENTRIES), approach_metres=list(roads.CAPS),
              costs="Independent directed trips including both approaches on each leg. "
                    "An intermediate listing is visited and left again by the same approach.",
              eligibility="Include all pairs within each rounded metre bound. No nearest-k cutoff.",
              order="Increasing micrometres then observation ID. Store rounded metres, half up.",
              layout="LE u32 offsets including sentinel, u32 target ranks in ID order, u16 metres. "
                     "Origins by resolution, then alternate entries by resolution.",
              limits="Static mapped distances. No referral, operation, admission, timing or capacity evidence. "
                     "A listing can share a site or business with another listing. No directions.")


def inventories(catalog):
    """The two roles are disjoint. Subsets and overlapping endpoint screens share ranks."""
    homes = [j for j, row in enumerate(catalog) if paths._eligible(row, "ov_extended")]
    ends = [j for j, row in enumerate(catalog) if any(paths._eligible(row, role) for role in paths.ENDS)]
    require(homes and ends and set(homes).isdisjoint(ends), "invalid service inventories")
    for rows in (homes, ends):
        rows.sort(key=lambda j: catalog[j][0])
        require(len({catalog[j][0] for j in rows}) == len(rows), "duplicate listing")
    return homes, ends


def binding(data, homes, ends):
    """The two-leg join survives UI changes but rejects changes in evidence or row order."""
    return dict(roads=roads.binding(data), road_projection=roads.CAPTURE, graph=graph.CAPTURE,
                homes=site.digest(site.encoded(homes)), ends=site.digest(site.encoded(ends)),
                screens=paths.METHOD)


def _layers(data):
    """Bind the compact chapter to the atlas by observation ID, never by name or proximity."""
    catalog, stations, _ = weather._layers(data)
    homes, ends = inventories(catalog)
    connections = data["roads"]["connections"]
    links = net._unpack(connections["markers"])
    require(len(links) == len(catalog), "road inventory length differs")

    def subset(indices, roles):
        rows = []
        for j in indices:
            r = catalog[j]
            mask = sum(1 << i for i, role in enumerate(roles) if paths._eligible(r, role))
            require(mask and stations[j] is not None, "missing marker metadata")
            rows.append([*r[:4], r[5], mask, links[j], stations[j]])
        return net._pack(rows)

    lookup = {j: i for i, (j, _) in enumerate(net._unpack(data["paths"]["homes"]))}
    require(lookup.keys() == set(homes), "direct provider index differs")
    end_ranks = {j: k for k, j in enumerate(ends)}
    direct = {}
    for role in paths.ENDS:
        rows = net._unpack(data["paths"][role])
        alternatives = []
        for j in homes:
            a, d, _, _, b, m, _, _ = rows[lookup[j]]
            require(a in end_ranks and (b is None or catalog[b][2] == catalog[j][2]),
                    "direct inventory differs")
            alternatives.append([end_ranks[a], d, end_ranks[b] if b is not None else None, m])
        direct[role] = net._pack(alternatives)
    histories = data["demography"]["profiles"]
    deaths = {k: [p["deaths"] for p in values] for k, values in histories.items()}
    require(all(len(values) == len(demo.YEARS) for values in deaths.values()), "county periods differ")
    result = dict(homes=subset(homes, paths.STARTS), ends=subset(ends, paths.ENDS), direct=direct,
                  points={k: data["access"][k]["points"] for k in lab.LEVELS},
                  links={k: connections[k] for k in lab.LEVELS}, alternates=connections["streets"],
                  ct=data["demography"]["ct"], counties=data["counties"], outlines=data["outlines"],
                  stations=data["weather"]["stations"], states=site.STATES, deaths=net._pack(deaths),
                  rights=graph.osm.RIGHTS, places=data["meta"]["provenance"]["places"]["terms"],
                  method=METHOD, binding=binding(data, homes, ends), classes=list(graph.LOCAL))
    return result


def _origins(payload):
    base, extra = {}, {}
    for level in lab.LEVELS:
        base[level] = net._unpack(payload["links"][level])
        rows = net._unpack(payload["alternates"][level])
        extra[level] = [link for _, link in rows]
    return [item for group in (base, extra) for level in lab.LEVELS for item in group[level]]


def _encode(matrix):
    """Separate integer byte planes so gzip sees small column and distance changes together."""
    import numpy as np
    n = len(matrix.targets)
    columns = np.asarray(matrix.targets, dtype="<u4")
    distances = np.asarray(matrix.metres, dtype="<u2")
    deltas = np.diff(distances, prepend=np.uint16(0))
    require(len(deltas) == n, "invalid trip deltas")
    values = [matrix.ptr.tobytes(), columns.view("u1").reshape(n, 4).T.tobytes(),
              deltas.view("u1").reshape(n, 2).T.tobytes()]
    return base64.b64encode(gzip.compress(b"".join(values), compresslevel=6, mtime=0)).decode("ascii")


def _decode(encoded, spec):
    import numpy as np
    n, offset = spec["pairs"], 4*(spec["rows"]+1)
    raw = gzip.decompress(base64.b64decode(encoded, validate=True))
    require(len(raw) == spec["bytes"] == offset+6*n, "invalid compressed trip table")
    columns = np.frombuffer(raw, dtype="u1", count=4*n, offset=offset).reshape(4, n)
    deltas = np.frombuffer(raw, dtype="u1", offset=offset+4*n).reshape(2, n)
    distances = np.cumsum(deltas.T.copy().view("<u2").ravel(), dtype="<u2")
    return model.Matrix.read(raw[:offset]+columns.T.tobytes()+distances.tobytes(), spec)


def _study(payload, tables, rule):
    level = rule.level
    points = net._unpack(payload["points"][level])
    links = net._unpack(payload["links"][level])
    indices, alternate = roads._street_links(links, payload["alternates"][level])
    offset = 0 if level == lab.LEVELS[0] else len(net._unpack(payload["links"][lab.LEVELS[0]]))
    base = sum(len(net._unpack(v)) for v in payload["links"].values())
    if level != lab.LEVELS[0]:
        base += len(net._unpack(payload["alternates"][lab.LEVELS[0]]))
    positions = {i: (base+k, alternate[i]) for k, i in enumerate(indices)}
    homes, ends = net._unpack(payload["homes"]), net._unpack(payload["ends"])
    direct = net._unpack(payload["direct"][rule.end])
    require(sum(v[1] for v in points) == lab.TOTAL and len(points) == len(links)
            and len(homes) == len(direct) == len(tables["second.bin"].ptr)-1,
            "invalid journey dimensions")
    return model.Study(homes, ends, points, net._unpack(payload["counties"]), net._unpack(payload["deaths"]),
                       payload["ct"][level], net._unpack(payload["stations"]) if rule.day else {}, direct,
                       tables["first.bin"], tables["second.bin"], offset, links, positions)


def _validate_table(matrix, spec, coordinates, links, markers):
    """Validate every trip against the graph components and the spherical lower bound."""
    import numpy as np
    ptr = np.asarray(matrix.ptr)
    require(len(coordinates) == len(links) == spec["rows"] and len(markers) == spec["columns"],
            "trip dimensions do not match attachments")
    origins = lab._vectors(coordinates)
    sites = lab._vectors([r[model.COORDS] for r in markers])
    left = np.asarray([link[4] if link is not None else -1 for link in links])
    right = np.asarray([r[model.LINK][4] if r[model.LINK] is not None else -1 for r in markers])
    for begin in range(0, len(links), 1024):
        end = min(begin+1024, len(links))
        counts = np.diff(ptr[begin:end+1])
        indices = np.repeat(np.arange(begin, end), counts)
        lo, hi = ptr[begin], ptr[end]
        cols = np.asarray(matrix.targets[lo:hi])
        costs = np.asarray(matrix.metres[lo:hi])
        require(np.all(cols < len(markers)) and np.all(costs <= spec["miles"]*net.MILE_METRES)
                and np.all(left[indices] >= 0) and np.all(left[indices] == right[cols]),
                "invalid journey attachment or cost")
        require(np.all((indices[1:] != indices[:-1]) | (costs[1:] >= costs[:-1]))
                and len(np.unique(indices*len(markers)+cols)) == len(cols), "duplicate or unordered journey")
        chord = np.linalg.norm(origins[indices]-sites[cols], axis=1)
        direct = 2*net.EARTH_METRES*np.arcsin(np.minimum(1., chord/2))
        require(np.all(costs >= np.rint(direct)), "journey shorter than straight line")


def _first_choices(data, payload, matrix, homes):
    """Cross-check the independent nationwide nearest-two solver at both caps and entries."""
    import numpy as np
    incoming = _origins(payload)
    ptr = np.asarray(matrix.ptr)
    ids = np.repeat(np.arange(len(incoming)), np.diff(ptr))
    targets = np.asarray(matrix.targets)
    distances = np.asarray(matrix.metres)
    markers = net._unpack(payload["homes"])
    for cap in roads.CAPS:
        attached = np.array([roads._attachable(link, cap) for link in incoming])
        for bit, role in enumerate(paths.STARTS):
            mask = np.array([bool(r[model.ROLES] & (1 << bit)) and roads._attachable(r[model.LINK], cap)
                             for r in markers])
            hits = np.flatnonzero(attached[ids] & mask[targets])
            starts = np.searchsorted(ids[hits], np.arange(len(incoming)+1))
            actual = np.full((len(incoming), 4), -1, dtype=np.int64)
            for col in range(2):
                valid = np.flatnonzero(np.diff(starts) > col)
                pos = hits[starts[valid]+col]
                actual[valid, col*2] = np.asarray(homes)[targets[pos]]
                actual[valid, col*2+1] = distances[pos]
            offset = 0
            for alternate in (False, True):
                for level in lab.LEVELS:
                    group = data["roads"][role][level]
                    expected = roads._pairs(group["streets"] if alternate else group, cap)
                    prior = np.array([[-1 if v is None else v for v in p] for p in expected], dtype=np.int64)
                    for col in (0, 2):
                        prior[prior[:, col+1] > FIRST*net.MILE_METRES, col:col+2] = -1
                    require(np.array_equal(prior, actual[offset:offset+len(prior)]), "nearest road choices differ")
                    offset += len(prior)
            require(offset == len(incoming), "road origin coverage differs")


def _check_geometry(data, payload, tables, files):
    points = {k: net._unpack(payload["points"][k]) for k in lab.LEVELS}
    coords = [p[2:] for level in lab.LEVELS for p in points[level]]
    coords.extend(points[level][i][2:] for level in lab.LEVELS
                  for i, _ in net._unpack(payload["alternates"][level]))
    homes = net._unpack(payload["homes"])
    _validate_table(tables["first.bin"], files["first.bin"], coords, _origins(payload), homes)
    _validate_table(tables["second.bin"], files["second.bin"], [r[model.COORDS] for r in homes],
                    [r[model.LINK] for r in homes], net._unpack(payload["ends"]))
    _first_choices(data, payload, tables["first.bin"], inventories(net._unpack(data["catalog"]))[0])


def _manifest(info, pin, payload):
    require(compare_digest(pin, CAPTURE) and compare_digest(site.digest(site.encoded(info)), pin)
            and info["rights"] == graph.osm.RIGHTS and info["method"] == METHOD
            and info["binding"] == payload["binding"] and set(info["files"]) == {"first.bin", "second.bin"},
            "wrong journey measurement edition")


def _projection(folder, pin, payload):
    graph.osm._lane(folder)
    require(sys.byteorder == "little", "little-endian platform required")
    info = site.decode(site.checked(folder/"index.json", pin))
    _manifest(info, pin, payload)
    tables = {key: model.Matrix.read(site.checked(folder/key, spec["sha256"], PAGE_LIMIT), spec)
              for key, spec in info["files"].items()}
    return info, tables


def _trace_data(folder, pin):
    graph.osm._lane(folder)
    require(compare_digest(pin, TRACE_CAPTURE), "wrong journey shapes edition")
    result = site.decode(site.checked(folder/"index.json", pin))
    _check_traces(result)
    return result


def _check_traces(result):
    require(compare_digest(site.digest(site.encoded(result)), TRACE_CAPTURE) and result["method"] == TRACES
            and result["projection"] == CAPTURE and result["rights"] == graph.osm.RIGHTS
            and result["graph"] == graph.CAPTURE, "incompatible journey shapes")


CHAPTER_SCRIPTS = ("capacity", "compare", "graph", "counties", "footprint", "view", "impact", "impact_view",
                   "timing", "slots", "joint", "mix", "mix_view", "timing_view")


def _edition():
    templates = [site.digest((HERE/name).read_bytes()) for name in
                 ("us_journeys.html", *(f"us_journey_{module}.js" for module in CHAPTER_SCRIPTS),
                  "us_network.html",
                  "us_access.html", "us_demography.html", "us_places.html", "us_weather.html",
                  "us_workforce.html", "us_paths.html", "us_roads.html")]
    return site.digest(site.encoded([LAYERS, CAPTURE, TRACE_CAPTURE, trace.CAPTURE, ways.PIN,
                                     DISPOSITION, WINTER_ALLOCATION, *templates]))[:20]


def _winter_allocation(payload, tables, source):
    """Generate just the two sets of paths and prices. The reader recomputes all outcomes."""
    import us_journey_mix as mixed
    from us_journey_slots import Intake
    from us_journey_timing import Schedule

    plan = Schedule("2025-01-21")
    rule = model.Rule(day=plan.arrival)
    mix = mixed.Mix()
    study = _study(payload, tables, rule)
    result = mixed.analyze(study, rule, net._unpack(payload["direct"][mix.cemetery]),
                           plan, Intake(), mix, source)
    require(all(result[k]["gap"] == 0 for k in ("fixed", "both")), "winter allocations not certified")
    return mixed.allocation(result)


def _check_mix(source, proof):
    """Bind the two small additions separately from the immutable road projections."""
    require(compare_digest(site.digest(site.encoded(source)), DISPOSITION) and
            source == disposition.evidence(source["per_thousand"]), "wrong disposition evidence")
    require(compare_digest(site.digest(site.encoded(proof)), WINTER_ALLOCATION), "wrong winter allocation")


def _page(payload, info, tables, shapes, directory, way_index, edition, source, allocation):
    _check_mix(source, allocation)
    require(compare_digest(site.digest(site.encoded(payload)), LAYERS), "journey layer drift")
    _manifest(info, CAPTURE, payload)
    _check_traces(shapes)
    trace.validate(directory, trace.CAPTURE, CAPTURE)
    program = (HERE/"us_journeys.html").read_bytes()
    require(program.count(b"__DATA__") == 1, "invalid journey template")
    for name in CHAPTER_SCRIPTS:
        tag = f"/*__{name.upper()}__*/".encode("ascii")
        require(program.count(tag) == 1, "invalid journey script")
        program = program.replace(tag, (HERE/f"us_journey_{name}.js").read_bytes())
    for tag, value in ((b"__DISPOSITION_PIN__", DISPOSITION), (b"__WINTER_PIN__", WINTER_ALLOCATION)):
        require(program.count(tag) == 1, "missing service evidence pin")
        program = program.replace(tag, value.encode("ascii"))
    chapter = dict(layers=payload, projection=info, shapes=shapes, tables=tables, road_detail=directory,
                   way_index=way_index, edition=edition, disposition=source, winter_allocation=allocation)
    body = site.encoded(chapter).replace(b"<", b"\\u003c")
    page = program.replace(b"__DATA__", body)
    require(len(page) <= PAGE_LIMIT, "journey chapter exceeds reader limit")
    return page


def _attach(data, directory, evidence, shapes, network, historical):
    payload = _layers(data)
    info, tables = _projection(*evidence, payload)
    _check_geometry(data, payload, tables, info["files"])
    allocation = _winter_allocation(payload, tables, historical)
    packed = {name: _encode(table) for name, table in tables.items()}
    edition = _edition()
    source, pin = network
    detail = site.decode(site.checked(source/"index.json", pin))
    trace.validate(detail, trace.CAPTURE, CAPTURE)
    with trace.open_graph(source/trace.FILE, detail) as reader:
        raw = ways.build(reader)
    way_index = dict(meta=ways.metadata(raw), data=ways.encode(raw))
    ways.decode(way_index["data"], way_index["meta"], ways.PIN, detail)
    page = _page(payload, info, packed, _trace_data(*shapes), detail, way_index, edition, historical, allocation)
    with (directory/trace.FILE).open("xb") as output:
        trace.verify(source/trace.FILE, detail, output)
    digest = site.write_new(directory/"journeys.html", page)
    provenance = data["meta"]["provenance"]
    provenance["journeys"] = dict(edition=edition, html_sha256=digest, legs_sha256=CAPTURE,
                                  shapes_sha256=TRACE_CAPTURE, evidence_sha256=LAYERS, files=info["files"],
                                  detail_sha256=trace.CAPTURE, road_file_sha256=detail["sha256"],
                                  way_index=way_index["meta"], disposition=historical,
                                  winter_allocation_sha256=WINTER_ALLOCATION)
    provenance["uses"]["journeys"] = ["routing", "sensitivity", "geometry", "rendering"]


def build(root, mapping, places, directory, road, evidence, shapes, network):
    """Produce both chapters and the local detail file under a single atlas index."""
    historical = disposition.read(root/disposition.FOLDER)
    for (folder, pin), expected in zip((road, evidence, shapes, network),
                                       (roads.CAPTURE, CAPTURE, TRACE_CAPTURE, trace.CAPTURE), strict=True):
        graph.osm._lane(folder)
        require(folder.parent == mapping[0].parent and compare_digest(pin, expected),
                "use pinned projections beside the map")
        site.checked(folder/"index.json", pin)

    def enrich(data):
        fragment = roads._attach(data, *road)
        _attach(data, directory, evidence, shapes, network, historical)
        return fragment

    result = paths.build_layers(root, mapping, places, directory, enrich)
    require((directory/"index.html").stat().st_size <= PAGE_LIMIT, "atlas exceeds reader limit")
    index = site.decode(site.checked(directory/"index.json", result["index_sha256"]))
    return dict(result, journeys_sha256=index["provenance"]["journeys"]["html_sha256"],
                roads_sha256=roads.CAPTURE, legs_sha256=CAPTURE, shapes_sha256=TRACE_CAPTURE,
                road_file_sha256=index["provenance"]["journeys"]["road_file_sha256"])


def _read_all(directory, pin):
    """Verify the index, both pages, then the embedded source joins and decoded trip tables."""
    graph.osm._lane(directory)
    require(sys.byteorder == "little", "little-endian platform required")
    index = site.decode(site.checked(directory/"index.json", pin))
    meta = index["provenance"].get("journeys", {})
    require(meta.get("edition") == _edition() and meta["legs_sha256"] == CAPTURE
            and meta["shapes_sha256"] == TRACE_CAPTURE and meta["evidence_sha256"] == LAYERS
            and index["rights"] == graph.osm.RIGHTS, "wrong atlas edition")
    site.checked(directory/"index.html", index["html_sha256"], PAGE_LIMIT)
    page = site.checked(directory/"journeys.html", meta["html_sha256"], PAGE_LIMIT)
    body = page.split(b'id="journeyData" type="application/json">', 1)[1].split(b"</script>", 1)[0]
    chapter = site.decode(body)
    _check_mix(chapter.get("disposition"), chapter.get("winter_allocation"))
    require(site.encoded(meta.get("disposition")) == site.encoded(chapter["disposition"]) and
            meta.get("winter_allocation_sha256") == WINTER_ALLOCATION, "mixed journey index mismatch")
    info, payload = chapter["projection"], chapter["layers"]
    require(chapter["edition"] == meta["edition"] and info["files"] == meta["files"] and
            compare_digest(site.digest(site.encoded(payload)), LAYERS), "journey evidence mismatch")
    _manifest(info, CAPTURE, payload)
    _check_traces(chapter["shapes"])
    detail = chapter["road_detail"]
    trace.validate(detail, trace.CAPTURE, CAPTURE)
    require(meta["detail_sha256"] == trace.CAPTURE and meta["road_file_sha256"] == detail["sha256"],
            "wrong street file binding")
    require(chapter["tables"].keys() == info["files"].keys(), "missing journey table")
    tables = {k: _decode(value, info["files"][k]) for k, value in chapter["tables"].items()}
    index = chapter["way_index"]
    require(index["meta"] == meta["way_index"], "incompatible road lookup")
    lookup = ways.decode(index["data"], index["meta"], ways.PIN, detail)
    return payload, tables, meta, detail, lookup


def _read(directory, pin):
    return _read_all(directory, pin)[:4]


def _scope(cmd, *, yearly, capacity=False):
    cmd.add_argument("--start", choices=paths.STARTS, default=paths.STARTS[0])
    cmd.add_argument("--end", choices=paths.ENDS, default=paths.ENDS[0])
    cmd.add_argument("--level", choices=lab.LEVELS, default="BG")
    cmd.add_argument("--area", default="US", help="origin scope, US, two-letter state or county FIPS")
    cmd.add_argument("--first", type=float, default=10, help="miles to a funeral listing, through 15")
    cmd.add_argument("--second", type=float, default=25, help="miles onward, through 30")
    cmd.add_argument("--budget", type=float, default=FIRST+SECOND, help="combined miles, through 45")
    cmd.add_argument("--cap", type=int, choices=roads.CAPS, default=roads.CAPS[0])
    cmd.add_argument("--entry", choices=roads.ENTRIES, default=roads.ENTRIES[0])
    cmd.add_argument("--local", action="store_true", help="both listings must be in the origin state")
    cmd.add_argument("--priority", choices=("nearest", "total"), default="nearest")
    cmd.add_argument("--remove", action="append", metavar="ID", help="one listing ID, repeat for simultaneous loss")
    cmd.add_argument("--drop-county", metavar="FIPS", help="suspend listings in one county")
    cmd.add_argument("--drop-at", metavar="ID", help="center one outage on this listing, even outside the screen")
    cmd.add_argument("--radius-m", type=int, help=f"inclusive outage radius in metres, 0 through {model.MAX_RADIUS}")
    cmd.add_argument("--stages", choices=("both", "homes", "ends"), default="both",
                     help="apply county, circular and weather shocks to these stages")
    trigger = cmd.add_mutually_exclusive_group()
    trigger.add_argument("--cold-days", type=int, choices=(1, 3, 5))
    trigger.add_argument("--snow-mm", type=int, choices=(50, 150, 300))
    if not yearly:
        cmd.add_argument("--day", help="end of the weather window, 2025-MM-DD")
        cmd.add_argument("--withhold-unknown", action="store_true", help="suspend unmeasured listings too")
    if not yearly and not capacity:
        cmd.add_argument("--year", type=int, choices=demo.YEARS, default=2025, help="death weights only")
        cmd.add_argument("--origin", help="inspect one Census center GEOID within scope")
    if capacity:
        cmd.add_argument("--growth", nargs="+", type=int, default=(0, 10, 25, 50, 100),
                         help="one to ten percentages, each 0 through 500")
        cmd.add_argument("--reserve", type=int, default=0, help="extra resident equivalents per listing")
        cmd.add_argument("--focus", help="bound priority for a state or county inside the origin scope")


def _timing_options(cmd, slots):
    cmd.add_argument("--arrival", required=True, help="2025-MM-DD, first intake date or day to inspect")
    cmd.add_argument("--lag", type=int, default=2, help="days from actual first stop to planned second, 0 to 14")
    cmd.add_argument("--first-wait", type=int, default=1, help="additional days before first stop, 0 to 7")
    cmd.add_argument("--second-wait", type=int, default=2, help="additional days after lag, 0 to 7")
    cmd.add_argument("--weekdays-only", choices=("homes", "ends", "both"), help="close on Saturday and Sunday")
    for kind in ("site", "road"):
        cmd.add_argument("--"+kind+"-window", nargs=2, metavar=("BEGIN", "END"),
                         help="inclusive 2025 dates of "+kind+" exclusions, default all dates")
    cmd.add_argument("--withhold-unknown", action="store_true", help="require known clear weather if screened")
    cmd.add_argument("--year", type=int, choices=demo.YEARS, default=2025, help="annual county death weights")
    if slots:
        cmd.add_argument("--days", type=int, default=7, help="consecutive intake dates, 1 to 14")
        cmd.add_argument("--seed", type=int, default=1, help="unsigned 32-bit calendar seed")
        cmd.add_argument("--growth", type=int, default=25, help="extra annual room in percent, 0 to 500")
        cmd.add_argument("--reserve", type=int, default=0, help="additional slots per listing per day, 0 to 1000")
        cmd.add_argument("--national", action="store_true", help="let all US cohorts compete with the chosen area")
        cmd.add_argument("--replays", type=int, default=1, help="consecutive seeds to report, 1 to 32")
    else:
        cmd.add_argument("--origin", help="inspect actual appointment dates at one center in scope")


def _mix_settings(args, rule):
    import us_journey_mix as mix
    if rule.end in mix.INVENTORIES[mix.CREMATION]:
        cremation, cemetery = rule.end, args.other_end or "ov_cemetery"
    else:
        cremation, cemetery = args.other_end or "ov_explicit", rule.end
    return mix.Mix(cremation, cemetery, args.shift, args.remainder)


def _appointment_inputs(args, rule):
    """Reject bad calendar settings before reading the two large offline chapters."""
    import us_journey_timing as timing
    plan = timing.Schedule(args.arrival, args.lag, args.first_wait, args.second_wait,
                           tuple(args.site_window) if args.site_window else None,
                           tuple(args.road_window) if args.road_window else None, args.weekdays_only)
    plan.validate(rule, bool(args.avoid_way))
    intake = None
    if args.command in ("slots", "mix"):
        import us_journey_slots as slots
        intake = slots.Intake(args.days, args.seed, args.growth, args.reserve, args.national)
        intake.validate(plan, rule, args.replays)
    return plan, intake


def _timing(args, rule, study, detail, lookup, plan, intake, *, mixed=None):
    import us_journey_timing as timing
    if mixed is not None:
        import us_journey_mix as mix

        def run(closures):
            settings, direct, source = mixed
            return mix.analyze(study, rule, direct, plan, intake, settings, source, args.replays,
                               closures=closures, optimize=not args.screen_only)
        if args.avoid_way:
            with trace.open_graph(args.directory/trace.FILE, detail) as reader:
                return run(ways.Closures(reader, lookup, args.avoid_way, max(rule.limits[:2])))
        return run(None)
    if args.avoid_way:
        with trace.open_graph(args.directory/trace.FILE, detail) as reader:
            cut = ways.Closures(reader, lookup, args.avoid_way, max(rule.limits[:2]))
            ctx = timing.prepare(study, rule, plan, closures=cut)
    else:
        ctx = timing.prepare(study, rule, plan)
    if intake is not None:
        import us_journey_slots as slots
        return slots.analyze(ctx, intake, args.replays)
    return timing.analyze(ctx, args.origin)


def _rule(args):
    settings = vars(args)
    if args.command in ("timing", "slots", "mix"):
        day = args.arrival if args.snow_mm or args.cold_days else None
    else:
        day = weather.DATES[0] if args.command == "calendar" else args.day
    require(day is not None or not (args.snow_mm or args.cold_days), "weather trigger requires a date")
    kwargs = {k: v for k, v in settings.items() if k in model.Rule.__dataclass_fields__}
    kwargs.update(remove=tuple(args.remove or ()), day=day, element="SNWD" if args.snow_mm else "TMAX",
                  threshold=args.snow_mm or args.cold_days or 3)
    return model.Rule(**kwargs)


def _main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("build", help="rebuild the complete atlas from pinned evidence")
    for name in ("root", "mapping", "map_pin", "places", "places_pin", "directory"):
        create.add_argument(name, type=str if name.endswith("_pin") else Path)
    for name in ("road", "legs", "shapes", "network"):
        create.add_argument("--"+name, nargs=2, metavar=("DIRECTORY", "SHA256"))
    for name, text in (("verify", "check the index, both chapters, trip tables and the entire road file"),
                       ("analyze", "compare direct and road reach, substitutions and shared losses"),
                       ("compare", "compare two post-disruption rules at identical centers"),
                       ("county-loss", "remove each service county separately after existing listing losses"),
                       ("radius-loss", "test circular losses around each chosen stop after existing listing losses"),
                       ("impact", "exclude mapped ways across the full origin scope and test listing losses"),
                       ("trace", "inspect one qualifying pair and test road losses on the same two listings"),
                       ("capacity", "bound recovery under hypothetical growth limits at both stops"),
                       ("timing", "compare appointment dates and waiting allowances across 2025"),
                       ("slots", "test overlapping synthetic arrivals against daily room at both stops"),
                       ("mix", "compete for shared funeral room across cremation and cemetery journeys"),
                       ("calendar", "replay the same disruption screen on every day of 2025")):
        cmd = commands.add_parser(name, help=text)
        cmd.add_argument("directory", type=Path)
        cmd.add_argument("pin", help="SHA-256 of index.json from the field guide")
        if name != "verify":
            _scope(cmd, yearly=name in ("calendar", "timing", "slots", "mix"), capacity=name == "capacity")
        if name in ("timing", "slots", "mix"):
            _timing_options(cmd, name != "timing")
        if name == "mix":
            cmd.add_argument("--other-end", choices=paths.ENDS, help="inventory for the other service type")
            cmd.add_argument("--shift", type=int, default=0, help="add to each historical rate per 1,000, -1000 to 1000")
            cmd.add_argument("--remainder", type=int, default=1000,
                             help="out of 1,000 remaining arrivals how many take a cemetery journey, 0 to 1000")
            cmd.add_argument("--screen-only", action="store_true", help="bound recovery without joint optimization")
        if name == "compare":
            cmd.add_argument("--reference", default="{}", metavar="JSON",
                             help="changes to default reference rule. Shares current area and level")
        if name in ("impact", "capacity", "timing", "slots", "mix"):
            cmd.add_argument("--avoid-way", action="append", type=int, required=name == "impact",
                             help="exclude this complete mapped OSM way on both legs, repeat for a joint loss")
        if name == "trace":
            cmd.add_argument("--home", help="first listing ID, requires --endpoint")
            cmd.add_argument("--endpoint", help="second listing ID, requires --home")
            cmd.add_argument("--surviving", action="store_true", help="require a pair after listing losses")
            cmd.add_argument("--avoid-way", action="append", type=int, help="repeat for OSM ways on these paths")
            cmd.add_argument("--geometry", action="store_true", help="include all road positions and arcs")
            cmd.add_argument("--reconsider", action="store_true",
                             help="after road loss, find the best eligible transfer at every surviving first stop")
    args = parser.parse_args()
    try:
        if args.command == "build":
            def evidence(given, default, pin):
                return (Path(given[0]), given[1]) if given else (args.mapping.parent/default, pin)
            result = build(args.root, (args.mapping, args.map_pin), (args.places, args.places_pin), args.directory,
                           evidence(args.road, "road-trips-261219", roads.CAPTURE),
                           evidence(args.legs, "journey-legs-261219", CAPTURE),
                           evidence(args.shapes, "journey-shapes-261219", TRACE_CAPTURE),
                           evidence(args.network, "journey-network-261219", trace.CAPTURE))
        else:
            rule = _rule(args) if args.command != "verify" else None
            if args.command in ("timing", "slots", "mix"):
                try:
                    appointments = _appointment_inputs(args, rule)
                    if args.command == "mix":
                        mix = _mix_settings(args, rule)
                except ValueError as exc:
                    parser.error(str(exc))
            if args.command == "compare":
                import us_journey_compare
                reference = us_journey_compare.reference_rule(rule, args.reference)
            if args.command == "trace":
                require(args.origin, "choose an origin")
            payload, tables, meta, detail, lookup = _read_all(args.directory, args.pin)
            result = {}
            if args.command == "verify":
                trace.verify(args.directory/trace.FILE, detail)
                result.update(road_file_bytes=detail["bytes"], blocks=len(detail["blocks"]))
            if rule is not None:
                study = _study(payload, tables, rule)
                if args.command == "analyze":
                    result = model.analyze(study, rule, args.origin)
                elif args.command == "mix":
                    other = mix.cemetery if rule.end == mix.cremation else mix.cremation
                    result = _timing(args, rule, study, detail, lookup, *appointments,
                                     mixed=(mix, net._unpack(payload["direct"][other]), meta["disposition"]))
                elif args.command in ("timing", "slots"):
                    result = _timing(args, rule, study, detail, lookup, *appointments)
                elif args.command == "county-loss":
                    import us_journey_counties
                    result = us_journey_counties.analyze(study, rule, args.origin)
                elif args.command == "radius-loss":
                    import us_journey_footprint
                    result = us_journey_footprint.analyze(study, rule, args.origin)
                elif args.command == "compare":
                    other = _study(payload, tables, reference)
                    result = us_journey_compare.compare(other, reference, study, rule, args.origin)
                elif args.command == "impact":
                    import us_journey_impact
                    with trace.open_graph(args.directory/trace.FILE, detail) as reader:
                        result = us_journey_impact.analyze(reader, lookup, study, rule, args.avoid_way, args.origin)
                elif args.command == "trace":
                    with trace.open_graph(args.directory/trace.FILE, detail) as reader:
                        result = trace.trace(reader, study, rule, args.origin, args.home, args.endpoint,
                                             args.surviving, args.avoid_way or (), args.geometry, args.reconsider)
                elif args.command == "capacity" and args.avoid_way:
                    import us_journey_impact
                    with trace.open_graph(args.directory/trace.FILE, detail) as reader:
                        result = us_journey_impact.recovery(reader, lookup, study, rule, args.avoid_way,
                                                            args.growth, args.reserve, args.focus)
                elif args.command == "capacity":
                    import us_journey_capacity
                    result = us_journey_capacity.analyze(study, rule, args.growth, args.reserve, args.focus)
                else:
                    result = model.calendar(study, rule)
                if rule.drop_at:
                    center = model.anchor(study, rule)
                    result["circle"] = dict(model._marker(center), coordinates=center[model.COORDS],
                                            radius_m=rule.radius_m, stages=rule.stages,
                                            sphere_m=net.EARTH_METRES, inclusive=True)
            result.update(network_sha256=args.pin, journeys=meta, method=METHOD,
                          rights=payload["rights"], places=payload["places"], weather_limits=weather.LIMITS)
    except (OSError, ValueError, KeyError, TypeError, IndexError, ImportError, OverflowError, EOFError) as exc:
        parser.error(f"journey verification failed ({type(exc).__name__})")
    sys.stdout.buffer.write(site.encoded(result))


if __name__ == "__main__":
    _main()
