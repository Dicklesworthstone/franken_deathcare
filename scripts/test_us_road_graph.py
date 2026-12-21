"""Logged audits: --spatial, --district ATLAS PIN, GRAPH PIN, or --border GRAPH PIN ATLAS PIN."""
from collections import Counter
import math
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_road_graph as graph
import us_sites as site

LOG = CommandLog(HERE / "us_road_graph.py")


class PolicyTests(unittest.TestCase):
    def test_directions(self):
        for tag in ("yes", "true", "1"):
            self.assertEqual(graph.road(dict(highway="primary", oneway=tag)), graph.FORWARD | graph.SNAP)
        for tag in ("-1", "reverse"):
            self.assertEqual(graph.road(dict(highway="primary", oneway=tag)), graph.REVERSE | graph.SNAP)
        self.assertEqual(graph.road(dict(highway="motorway")), graph.FORWARD)
        self.assertEqual(graph.road(dict(highway="motorway", oneway="no")), graph.BOTH)
        self.assertEqual(graph.road(dict(highway="trunk", junction="roundabout")), graph.FORWARD)
        self.assertEqual(graph.road(dict(highway="trunk", junction="roundabout", oneway="0")), graph.BOTH)
        self.assertEqual(graph.road({"highway": "primary", "oneway": "yes", "oneway:motorcar": "-1"}), 6)
        self.assertEqual(graph.road({"highway": "trunk", "motor_vehicle:forward": "private"}), 2)
        self.assertEqual(graph.road({"highway": "trunk", "oneway": "yes", "vehicle:forward": "no"}), 0)
        self.assertEqual(graph.road({"highway": "trunk", "access": "no", "motorcar:backward": "yes"}), 2)

    def test_motorcar_screen(self):
        for kind in graph.KINDS:
            self.assertEqual(bool(graph.road({"highway": kind}) & graph.SNAP), kind in graph.LOCAL)
        for k in ("motorroad", "expressway"):
            self.assertEqual(graph.road({"highway": "primary", k: "yes"}), 3)
        self.assertEqual(graph.road(dict(highway="service", service="alley")), 7)
        self.assertEqual(graph.road(dict(highway="primary", motorcar="yes", access="private")), 7)
        for key, value in (("service", "driveway"), ("service", "parking_aisle"), ("oneway", "alternating"),
                           ("area", "yes"), ("construction", "yes"), ("highway", "cycleway"),
                           ("disused", "yes"), ("access", "destination"), ("vehicle", "agricultural"),
                           ("motor_vehicle", "no"), ("motorcar", "customers"), ("smoothness", "impassable"),
                           ("motor_vehicle:conditional", "yes @ Su"), ("ford", "yes"),
                           ("vehicle:forward:conditional", "no @ Mo"), ("oneway:conditional", "yes @ Su")):
            self.assertEqual(graph.road({"highway": "service", key: value}), 0, key)
        self.assertEqual(graph.road({}), 0)

    def test_barriers(self):
        for tags in (dict(barrier="bollard"), dict(barrier="gate"), dict(access="private"),
                     dict(highway="ford"), dict(ford="yes"), {"access:conditional": "yes @ Mo"}):
            self.assertTrue(graph.blocked(tags))
        for tags in ({}, dict(barrier="gate", motor_vehicle="permissive"), dict(barrier="toll_booth"),
                     dict(access="no", motorcar="yes"), dict(barrier="cattle_grid")):
            self.assertFalse(graph.blocked(tags))

    def test_split_and_encode(self):
        from collections import namedtuple
        point = namedtuple("Node", "ref x y")
        columns = graph._columns()
        graph._append(columns, 33, 5, 0, [point(i, 2*i, -i) for i in range(1, 13)], {1, 3, 6, 7, 11})
        self.assertEqual(list(columns["ways"]), [33, 33])
        self.assertEqual(list(columns["sizes"]), [2, 3])
        self.assertEqual(list(columns["refs"]), [4, 5, 8, 9, 10])
        self.assertEqual(list(columns["lat"]), [-4, -5, -8, -9, -10])
        self.assertEqual(len(graph._encode(columns)), 2*14+5*16)

    def test_external_lane_and_source(self):
        with self.assertRaisesRegex(ValueError, "L-ODBL"):
            graph.capture(HERE / "invalid", b"wrong")
        with self.assertRaisesRegex(ValueError, "L-ODBL"):
            graph.manifest(HERE, "0"*64)
        with self.assertRaisesRegex(ValueError, "checksum mismatch"):
            graph.osm._verify(b"wrong")
        self.assertEqual(graph._source()["sha256"], graph.osm.PBF_SHA256)


def spatial():
    import numpy as np
    import us_road_routes as rr

    def lines(ways, points):
        group = graph._columns()
        for i, (flags, part) in enumerate(ways):
            group["ways"].append(i+1)
            group["sizes"].append(len(part))
            group["flags"].append(flags)
            group["classes"].append(0)
            for key in part:
                group["refs"].append(key)
                group["lat"].append(round(points[key][0]*rr.SCALE))
                group["lon"].append(round(points[key][1]*rr.SCALE))
        return graph._decode(graph._encode(group), len(ways), len(group["refs"]))

    class SpatialTests(unittest.TestCase):
        def test_shortcuts_and_junctions(self):
            # A directed diamond through a long bend. Another way crosses
            # the short branch at the same coordinates with a different node ID.
            xy = {1: (0, 0), 2: (0, .01), 3: (0, .02), 4: (.04, 0),
                  5: (0, .01), 6: (.01, .01), 7: (-.01, .01), 8: (.04, .02)}
            roads = lines([(5, [1, 2, 3]), (5, [1, 4, 8, 3]), (7, [6, 5, 7])], xy)
            coords = [(0, .001), (0, .019), (.009, .01), (0, .007), (0, .007), (42, -77), (.001, .018)]
            progress = []
            length, snap = rr.connect(roads, coords, batch=2, progress=lambda n, total: progress.append((n, total)))
            self.assertEqual(progress, [(2, 9), (4, 9), (6, 9), (8, 9), (9, 9)])
            nt = rr.compact(roads, length, snap)
            groups, sizes = rr.components(nt)
            self.assertEqual(groups[0], groups[1])
            self.assertNotEqual(groups[0], groups[2])
            self.assertEqual(groups[5], -1)
            self.assertEqual(sum(sizes), len(nt.starts)-1)
            self.assertEqual(snap.segment[3], 0)
            self.assertEqual(nt.stops[3], nt.stops[4])
            self.assertEqual(nt.stops[5], -1)
            self.assertAlmostEqual(snap.gap[6]/rr.UNIT, 111.195, places=3)
            selected, (label, cost, _) = rr.solve(nt, snap, [1, 2, 5, 6], 1000)
            self.assertEqual(selected.tolist(), [1, 2, 6])
            self.assertEqual(set(label[nt.stops[0]]), {0, 2})
            self.assertEqual(label[nt.stops[2]].tolist(), [1, -1])
            self.assertAlmostEqual(cost[nt.stops[0], 0]/rr.UNIT, .018*math.pi*rr.R/180, places=5)
            strict, (labels, _, _) = rr.solve(nt, snap, [1, 2, 5, 6], 100)
            self.assertEqual(strict.tolist(), [1, 2])
            self.assertEqual(labels[nt.stops[0]].tolist(), [0, -1])
            _, (reverse, _, _) = rr.solve(nt, snap, [0], 1000)
            self.assertEqual(reverse[nt.stops[1]].tolist(), [-1, -1])
            self.assertEqual(groups[0], groups[1])
            _, (tied, _, _) = rr.solve(nt, snap, [4, 3, 1], 1000)
            self.assertEqual(tied[nt.stops[0]].tolist(), [0, 1])
            diagonal = lines([(7, [1, 3]), (7, [8, 3])], {**xy, 8: (.006, .012)})
            _, nearer = rr.connect(diagonal, [coords[6]])
            self.assertEqual(nearer.segment[0], 2)
            self.assertAlmostEqual(nearer.gap[0]/rr.UNIT, 44.478, places=3)

        def test_reverse_and_through_road(self):
            nodes = {1: (0, .04), 2: (0, .02), 3: (0, 0), 4: (0, -.02)}
            roads = lines([(6, [1, 2]), (2, [2, 3]), (7, [3, 4])], nodes)
            length, snap = rr.connect(roads, [(0, .038), (0, -.018), (0, .01), (0, .04)])
            self.assertEqual(snap.segment.tolist(), [0, 4, -1, 0])
            nt = rr.compact(roads, length, snap)
            self.assertEqual(nt.stops[3], nt.vertex[0])
            _, (label, cost, _) = rr.solve(nt, snap, [0], 1000)
            self.assertEqual(label[nt.stops[1], 0], 0)
            self.assertAlmostEqual(cost[nt.stops[1], 0]/rr.UNIT, .056*math.pi*rr.R/180, places=5)
            self.assertEqual(label[nt.stops[3], 0], -1)
            _, (other, _, _) = rr.solve(nt, snap, [1], 1000)
            self.assertEqual(other[nt.stops[0], 0], -1)
            _, (empty, _, _) = rr.solve(nt, snap, [2], 1000)
            self.assertTrue(np.all(empty == -1))
            for bad in ([1, 1], [-1], [4]):
                with self.assertRaises(ValueError):
                    rr.solve(nt, snap, bad, 1000)

        def test_two_approaches_meeting_at_one_point(self):
            roads = lines([(7, [1, 2])], {1: (0, 0), 2: (0, .02)})
            lengths, snaps = rr.connect(roads, [(.003, .01), (.002, .01)])
            network = rr.compact(roads, lengths, snaps)
            self.assertEqual(network.stops[0], network.stops[1])
            solution = rr.solve(network, snaps, [1], 1000)
            groups, _ = rr.components(network)
            mapping = rr.RoadMap(roads, lengths, np.array([2]), network, snaps, groups)
            evidence = rr._shape(mapping, solution, 0)
            self.assertEqual(evidence["line"], [[0., .01]])
            self.assertEqual(evidence["road_m"], 0)
            self.assertEqual(evidence["vertices"], 1)
            self.assertEqual(solution[1][1][network.stops[0], 0], snaps.gap[1])

        def test_service_road_entry_is_an_independent_origin(self):
            points = {1: (0, 0), 2: (0, .02), 3: (.001, 0), 4: (.001, .02), 5: (.009, .02),
                      6: (1, 1), 7: (1, 1.02)}
            roads = lines([(7, [1, 2]), (7, [3, 4]), (5, [4, 5]), (7, [6, 7])], points)
            service = graph.LOCAL.index("service")
            roads["classes"] = np.array([service, 0, service, service], dtype="u1")
            coords = [(0, .003), (.001, .004), (1, 1.01), (5, 5), (0, .01), (.008, .02)]
            groups = {"BG": np.array([0, 1, 2, 3]), "TR": np.array([4])}
            lengths, base = rr.connect(roads, coords)
            snaps, changes = rr._street_approaches(roads, coords, groups, lengths, base)
            self.assertEqual([a.tolist() for a in changes["BG"]], [[0, 2], [6, 7]])
            self.assertEqual([a.tolist() for a in changes["TR"]], [[0], [8]])
            self.assertEqual(snaps.segment.tolist(), [0, 2, 6, -1, 0, 4, 2, -1, 2])
            self.assertAlmostEqual(snaps.gap[6]/rr.UNIT, 111.195, places=3)
            self.assertEqual(snaps.gap[7], 1000*rr.UNIT+1)
            self.assertEqual(roads["flags"].tolist(), [7, 7, 5, 7])
            network = rr.compact(roads, lengths, snaps)
            # The original point stays isolated. The other street reaches the
            # listing via a one-way service road, which still accepts its marker.
            _, (labels, distances, _) = rr.solve(network, snaps, [5], 250)
            self.assertEqual(labels[network.stops[0], 0], -1)
            self.assertEqual(labels[network.stops[6], 0], 0)
            self.assertGreater(distances[network.stops[6], 0], 2500*rr.UNIT)
            _, (reverse, _, _) = rr.solve(network, snaps, [6], 250)
            self.assertEqual(reverse[network.stops[5], 0], -1)
            only, changes = rr._street_approaches(roads, coords, {"BG": np.array([1, 3])}, lengths, base)
            self.assertIs(only, base)
            self.assertEqual(len(changes["BG"][0]), 0)
            with self.assertRaisesRegex(ValueError, "road lengths"):
                rr._street_approaches(roads, coords, groups, lengths+1, base)

        def test_nested_limits_exhaustive(self):
            # All 64 simple directed graphs on three vertices, including
            # disconnected components, cycles with zero cost and ties. Two
            # markers share a vertex. Each can be lost under the strict cap.
            from itertools import permutations
            edges = list(permutations(range(3), 2))
            sites = np.array([2, 1, 2, 0], dtype="i4")
            for mask in range(1 << len(edges)):
                ref = np.full((3, 3), np.inf)
                np.fill_diagonal(ref, 0)
                tails, costs = [], []
                starts = [0]
                for v in range(3):
                    for k, (a, b) in enumerate(edges):
                        if b == v and mask & (1 << k):
                            cost = (a+b) % 3 * 500*rr.UNIT
                            tails.append(a)
                            costs.append(cost)
                            ref[a, b] = cost
                    starts.append(len(tails))
                for k in range(3):
                    ref = np.minimum(ref, ref[:, k, None]+ref[None, k, :])
                network = rr.Network(np.array(starts), np.array(tails, dtype="i4"), np.array(costs, dtype="i8"),
                                     np.arange(1, len(tails)+1, dtype="i4"), *[np.empty(0, dtype="i4")]*3, sites)
                for subset in range(16):
                    gaps = np.array([250 if subset & (1 << i) else 750 for i in range(4)], dtype="i8")*rr.UNIT
                    snaps = rr.Snaps(np.arange(4), np.zeros(4, dtype="i8"), gaps)
                    joint = rr.solve_limits(network, snaps, range(4), 1000, 250)
                    for cap, (ids, (labels, distances, onward)) in joint.items():
                        singles, columns = rr.solve(network, snaps, range(4), cap)
                        self.assertTrue(np.array_equal(ids, singles))
                        for x, y in zip((labels, distances, onward), columns, strict=True):
                            self.assertTrue(np.array_equal(x, y), (mask, subset, cap))
                        for v in range(3):
                            expected = sorted((int(ref[v, s])+int(gaps[i]), i) for i, s in enumerate(sites)
                                              if math.isfinite(ref[v, s]) and gaps[i] <= cap*rr.UNIT)[:2]
                            actual = [(d, ids[r]) for r, d in zip(labels[v], distances[v], strict=True) if r >= 0]
                            self.assertEqual(actual, expected, (mask, subset, cap, v))
            for cap in (0, 1000, 2000):
                with self.assertRaises(ValueError):
                    rr.solve_limits(network, snaps, [1, 2], 1000, cap)
            empty = rr.solve_limits(network, snaps, [], 1000, 250)
            for ids, (labels, distances, _) in empty.values():
                self.assertEqual(len(ids), 0)
                self.assertTrue(np.all(labels == -1) and np.all(distances == -1))

        def test_dateline_segment_and_interpolation(self):
            roads = lines([(7, [1, 2, 3]), (7, [4, 5])],
                          {1: (0, 179), 2: (0, -179), 3: (0, -179), 4: (.002, 179.998), 5: (.002, -179.998)})
            length, snap = rr.connect(roads, [(.0003, 180), (0, 179), (0, -179), (.002, -180)])
            self.assertEqual(snap.segment.tolist(), [0, 0, 0, 3])
            self.assertLessEqual(abs(2*snap.along[0] - length[0]), 1)
            self.assertAlmostEqual(snap.gap[0]/rr.UNIT, 33.3585, places=3)
            self.assertEqual(snap.along[1], 0)
            self.assertEqual(snap.along[2], length[0])
            self.assertEqual(length[1], 0)
            with self.assertRaises(ValueError):
                rr.connect(roads, [(float("inf"), 8)])

        def test_border_includes_long_arcs_and_preserves_parts(self):
            coords = {1: (38, -77), 2: (40, -77), 3: (39.01, -77), 4: (39, -77.005),
                      5: (35, -75), 6: (35, -75.01)}
            roads = lines([(7, [1, 2]), (5, [5, 6]), (6, [3, 4, 5])], coords)
            local = _border_parts(roads, (38.99, 39.02, -77.01, -76.99))
            self.assertEqual(local["refs"].tolist(), [1, 2, 3, 4, 5])
            self.assertEqual(local["flags"].tolist(), [7, 6])
            self.assertEqual(local["ways"].tolist(), [1, 3])
            self.assertEqual(local["sizes"].tolist(), [2, 3])

        def test_corrupt_column_and_empty_capture(self):
            with self.assertRaisesRegex(ValueError, "length"):
                graph._decode(b"", 0, 0)
            cols = graph._columns()
            for key, values in dict(ways=[7], sizes=[2], flags=[3], classes=[1], refs=[1, 2],
                                    lat=[100, 500], lon=[0, 1]).items():
                cols[key].extend(values)
            body = graph._encode(cols)
            self.assertEqual(graph._decode(body, 1, 2)["lat"].tolist(), [100, 500])
            for corrupt in (body[:-1], body+b"x", body[:12]+b"\x04"+body[13:], body[:8]+bytes(4)+body[12:],
                            body[:12]+bytes([7, len(graph.LOCAL)])+body[14:], body[:14]+bytes(8)+body[22:]):
                with self.assertRaisesRegex(ValueError, "invalid"):
                    graph._decode(corrupt, 1, 2)
            with self.assertRaises(ValueError):
                list(graph._parts(b"wrong", Counter()))

    return unittest.defaultTestLoader.loadTestsFromTestCase(SpatialTests)


def _directed_edges(roads, lengths, snaps):
    """Independent, uncontracted graph. Split each touched segment in original ID order."""
    from collections import defaultdict
    from itertools import pairwise
    import numpy as np
    from scipy.sparse import csr_matrix
    attachments = defaultdict(dict)
    vertices = {}
    arcs = {}

    def vertex(key):
        return vertices.setdefault(key, len(vertices))

    stops = []
    for i, d in zip(snaps.segment, snaps.along, strict=True):
        if i < 0:
            stops.append(None)
        elif d == 0 or d == lengths[i]:
            stops.append(vertex(roads["refs"][i+int(d > 0)]))
        else:
            stops.append(attachments[i].setdefault(d, vertex((i, d))))
    i = 0
    for size, mode in zip(roads["sizes"].tolist(), roads["flags"].tolist(), strict=True):
        part = roads["refs"][i:i+size]
        for j, (first, last) in enumerate(pairwise(part), start=i):
            a, b = vertex(first), vertex(last)
            parts = [(0, a), *sorted(attachments.get(j, {}).items()), (lengths[j], b)]
            for (x, left), (y, right) in zip(parts, parts[1:]):
                if mode & 1:
                    arcs[left, right] = min(y-x, arcs.get((left, right), y-x))
                if mode & 2:
                    arcs[right, left] = min(y-x, arcs.get((right, left), y-x))
        i += size
    u, v = zip(*arcs, strict=True)
    raw = csr_matrix((np.array(list(arcs.values()), dtype="f8"), (u, v)), shape=(len(vertices), len(vertices)))
    return raw, stops


def _check_dc(case, dc):
    """Read the same source without batching. Compare every included segment in original order."""
    import osmium as io
    totals = Counter()
    parts = list(graph._parts(dc, totals))
    case.assertEqual(len(parts), 1)
    body = graph._encode(parts[0])
    group = graph._decode(body, len(parts[0]["ways"]), len(parts[0]["refs"]))
    graph._count(totals, group)
    case.assertEqual(totals["segments"], 155541)
    case.assertEqual(totals["candidate_segments"] - totals["segments"], 817)
    case.assertEqual(site.digest(body), "169d809e80c71e3ddd97b0b1034bdd922b4e6948d3199378c3702d32a3bfd64b")
    blocked = set()
    way_pos = ref_pos = 0
    end = int(group["sizes"][0])-1
    whole = io.FileProcessor(io.io.FileBuffer(dc, "pbf")).with_locations()
    for obj in whole.with_filter(io.filter.KeyFilter("highway", "ford", "barrier", *graph.ACCESS, *graph.CONDITIONS)):
        if obj.is_node():
            if graph.blocked(dict(obj.tags)):
                blocked.add(obj.id)
        elif obj.is_way():
            flags = graph.road(dict(obj.tags))
            if not flags:
                continue
            prev = None
            for node in obj.nodes:
                if node.ref in blocked:
                    prev = None
                    continue
                if prev is not None:
                    first, last = ref_pos, ref_pos+1
                    case.assertEqual((group["ways"][way_pos], group["flags"][way_pos]), (obj.id, flags))
                    case.assertEqual((group["refs"][first], group["refs"][last]), (prev, node.ref))
                    case.assertEqual((group["lat"][last], group["lon"][last]), (node.y, node.x))
                    ref_pos += 1
                prev = node.ref
                if ref_pos == end:
                    ref_pos += 1
                    way_pos += 1
                    if way_pos < len(group["ways"]):
                        end += int(group["sizes"][way_pos])
    case.assertEqual((way_pos, ref_pos), (len(group["ways"]), len(group["refs"])))
    return group


def _exhaustive_approaches(case, roads, coords, snaps):
    """Independent spherical bearings. Test every eligible segment, without a spatial index."""
    import numpy as np
    from us_network import EARTH_METRES
    edges = np.repeat(roads["flags"], roads["sizes"]) & graph.SNAP
    edges[np.cumsum(roads["sizes"], dtype="i8")-1] = 0
    idx = np.flatnonzero(edges)
    lat = np.radians(roads["lat"]/1e7)
    lon = np.radians(roads["lon"]/1e7)
    case.assertEqual(len(lat), len(lon))
    case.assertTrue(np.all(idx < len(lat)-1))
    a, b = lat[:-1][idx], lon[:-1][idx]
    end_lat, end_lon = lat[1:][idx], lon[1:][idx]
    cos_a, sin_a = np.cos(a), np.sin(a)

    def arc(y, x, p, q):
        value = np.sin((y-p)/2)**2 + np.cos(y)*np.cos(p)*np.sin((x-q)/2)**2
        return 2*np.arcsin(np.sqrt(value))

    def azimuth(y, x):
        return np.arctan2(np.sin(x-b)*np.cos(y), cos_a*np.sin(y)-sin_a*np.cos(y)*np.cos(x-b))

    length = arc(a, b, end_lat, end_lon)
    heading = azimuth(end_lat, end_lon)
    for i, (y, x) in enumerate(np.radians(coords)):
        start = arc(a, b, y, x)
        end = arc(end_lat, end_lon, y, x)
        turn = azimuth(y, x)-heading
        along = np.arctan2(np.sin(start)*np.cos(turn), np.cos(start))
        interior = (along > 0) & (along < length)
        cross = np.abs(np.arcsin(np.sin(start)*np.sin(turn)))
        gap = np.where(interior, cross, np.minimum(start, end))
        gap[length == 0] = np.inf
        costs = np.rint(gap*EARTH_METRES*1e6)
        j = np.argmin(costs)
        case.assertEqual(idx[j], snaps.segment[i], coords[i])
        case.assertEqual(costs[j], snaps.gap[i], coords[i])
        case.assertAlmostEqual(float(np.clip(along[j], 0, length[j])*EARTH_METRES),
                               snaps.along[i]/1e6, delta=1e-6)


def district(folder, pin):
    import numpy as np
    from scipy.sparse.csgraph import dijkstra, connected_components
    from urllib.request import urlopen
    from test_us_osm import DC, DC_PIN
    import us_road_routes as rr

    class DistrictTests(unittest.TestCase):
        def test_real_district_uncontracted(self):
            with urlopen(DC, timeout=90) as response:
                self.assertEqual(response.url, DC)
                dc = response.read(24 * 1024**2)
            self.assertEqual(site.digest(dc), DC_PIN)
            roads = _check_dc(self, dc)
            atlas = rr.paths._read(folder, pin)
            catalog = rr.net._unpack(atlas["catalog"])
            origins = [p for p in rr.net._unpack(atlas["access"]["BG"]["points"]) if p[0][:2] == "11"]
            homes = sorted((r[0], j) for j, r in enumerate(catalog) if r[2] == "DC" and rr.paths._eligible(r, "ov_funeral"))
            self.assertEqual((len(origins), len(homes)), (562, 32))
            coords = [p[2:] for p in origins] + [catalog[j][5] for _, j in homes]
            length, snaps = rr.connect(roads, coords, batch=75001)
            _exhaustive_approaches(self, roads, coords, snaps)
            joined, tested = rr._street_approaches(roads, coords, {"BG": np.arange(len(origins))}, length, snaps)
            indices, added = tested["BG"]
            flags = roads["flags"].copy()
            flags[roads["classes"] == graph.LOCAL.index("service")] &= graph.BOTH
            self.assertGreater(len(added), 0)
            self.assertTrue(np.all(indices < len(origins)))
            alternate = rr.Snaps(joined.segment[added], joined.along[added], joined.gap[added])
            _exhaustive_approaches(self, dict(roads, flags=flags), [coords[i] for i in indices], alternate)
            LOG.events.append(dict(step="Independent bearings to non-service streets", expected=len(indices),
                                   observed=int(np.count_nonzero(alternate.segment >= 0)), source_sha256=DC_PIN))
            net = rr.compact(roads, length, snaps)
            raw, vertices = _directed_edges(roads, length, snaps)
            _, partition = connected_components(raw, directed=False)
            components, sizes = rr.components(net)
            self.assertEqual(len(sizes), len(set(partition[vertices])))
            np.testing.assert_array_equal(components[:, None] == components[None, :],
                                          partition[vertices, None] == partition[None, vertices])
            ends = np.cumsum(roads["sizes"], dtype="i8")
            mapping = rr.RoadMap(roads, length, ends, net, snaps, components)
            targets = list(range(len(origins), len(coords)))
            checked = Counter()
            paired = rr.solve_limits(net, snaps, targets, 1000, 250)
            for cap in (1000, 250):
                solution = rr.solve(net, snaps, targets, cap)
                selected, (labels, costs, _) = solution
                np.testing.assert_array_equal(selected, paired[cap][0])
                for single, together in zip(solution[1], paired[cap][1], strict=True):
                    np.testing.assert_array_equal(single, together)
                self.assertEqual(selected.tolist(), [j for j in targets if snaps.gap[j] <= cap*rr.UNIT])
                for i, p in enumerate(origins):
                    self.assertLessEqual(snaps.gap[i], cap*rr.UNIT)
                    distances = dijkstra(raw, directed=True, indices=vertices[i])
                    expected = sorted((int(distances[vertices[j]])+snaps.gap[j], j) for j in selected
                                      if np.isfinite(distances[vertices[j]]))[:2]
                    v = net.stops[i]
                    actual = [(d, selected[k]) for k, d in zip(labels[v], costs[v], strict=True) if k >= 0]
                    self.assertEqual(actual, expected, p[0])
                    if not expected:
                        checked[cap, "gap"] += 1
                        exists = any(components[q] == components[i] for q in selected)
                        checked[cap, "direction" if exists else "isolated"] += p[1]
                    else:
                        checked[cap, "routed"] += 1
                        witness = rr._shape(mapping, solution, i, context=i==0)
                        if i == 0:
                            self.assertTrue(witness["backdrop"])
                        self.assertEqual(witness["road_m"], round((expected[0][0]-snaps.gap[expected[0][1]])/rr.UNIT))
                        checked[cap, "witnesses"] += 1
                    checked[cap, "verified"] += 1
                self.assertEqual(checked[cap, "verified"], 562)
                self.assertEqual((checked[cap, "direction"], checked[cap, "isolated"]), (2007, 16679))
                self.assertEqual(checked[cap, "witnesses"], 547)
                outcome = dict(verified=checked[cap, "verified"], routed=checked[cap, "routed"],
                               gaps=checked[cap, "gap"], direction_residents=checked[cap, "direction"],
                               isolated_residents=checked[cap, "isolated"])
                expected_counts = dict(verified=562, routed=547, gaps=15, direction_residents=2007,
                                       isolated_residents=16679)
                LOG.events.append(dict(step=f"Uncontracted DC graph at {cap} m", expected=expected_counts,
                                       observed=outcome, source_sha256=DC_PIN))
                self.assertEqual(outcome, expected_counts)
    return unittest.defaultTestLoader.loadTestsFromTestCase(DistrictTests)


def _border_parts(group, bounds):
    """Keep whole ways that could touch the test area, even with no vertex inside.

    The sum of absolute angular differences bounds the length of the shorter arc.
    A segment shorter than 10 degrees that reaches the DC box stays below 60°
    latitude, so its longitude span is at most twice that bound. Include longer
    arcs unconditionally. Parts split at restricted nodes remain separate.
    """
    import numpy as np
    scale = graph.POLICY["scale"]
    south, north, west, east = np.asarray(bounds)*scale
    lat, lon = (group[k].astype("i8") for k in ("lat", "lon"))
    span = np.abs(np.diff(lat)) + np.abs(np.diff(lon))
    hit = ((span >= 10*scale) | ((lat[:-1]+span >= south) & (lat[:-1]-span <= north)
                                 & (lon[:-1]+2*span >= west) & (lon[:-1]-2*span <= east)))
    ends = np.cumsum(group["sizes"], dtype="i8")
    hit[ends[:-1]-1] = False
    parts = np.logical_or.reduceat(hit, np.r_[0, ends[:-1]])
    nodes = np.repeat(parts, group["sizes"])
    return {name: a[nodes if name in ("refs", "lat", "lon") else parts] for name, a in group.items()}


def border(folder, pin, atlas, atlas_pin):
    """Cross-check the installed national results on both sides of the DC boundary."""
    import numpy as np
    from scipy.sparse.csgraph import dijkstra
    import us_road_routes as rr

    class BorderTests(unittest.TestCase):
        def _measurements(self, pairs, coords, sites, start, gaps, cap, checked):
            matrix = np.array(pairs, dtype="f8")
            self.assertEqual(matrix.shape, (len(coords), 4))
            for k in (0, 2):
                present = np.isfinite(matrix[:, k])
                np.testing.assert_array_equal(present, np.isfinite(matrix[:, k+1]))
                chosen = matrix[present, k].astype("i8")
                metres = matrix[present, k+1]
                self.assertTrue(np.all(start[present] <= cap*1000))
                self.assertTrue(np.all(gaps[chosen] <= cap*1000))
                # Connector millimetres round up, totals round to nearest metre.
                self.assertTrue(np.all(metres*1000+502 >= start[present]+gaps[chosen]))
                y, x = coords[present].T
                v, u = sites[chosen].T
                hav = np.sin((v-y)/2)**2 + np.cos(v)*np.cos(y)*np.sin((u-x)/2)**2
                direct = 2*rr.net.EARTH_METRES*np.arcsin(np.sqrt(hav))
                self.assertTrue(np.all(metres >= np.rint(direct)), k)
                checked["known"] += len(metres)
                checked["missing"] += len(coords)-len(metres)
            distances = np.nan_to_num(matrix[:, 1::2], nan=np.inf)
            self.assertTrue(np.all(distances[:, 0] <= distances[:, 1]))
            return distances

        def _check_shapes(self, block, points, pairs, catalog, start, gaps):
            shapes = rr.net._unpack(block["examples"])
            self.assertTrue(shapes)
            count = len(shapes)
            for i, p in enumerate(points):
                if p[0] not in shapes:
                    continue
                shape = shapes.pop(p[0])
                marker, total = pairs[i][:2]
                self.assertIsNotNone(marker)
                self.assertAlmostEqual(total, shape["road_m"]+(start[i]+gaps[marker])/1000, delta=1.002)
                parts = shape["by_class_m"]
                self.assertAlmostEqual(shape["road_m"], sum(parts.values()), delta=(len(parts)+1)/2)
                self.assertTrue(all(0 <= int(k) < len(graph.KINDS) for k in parts))
                line = shape["line"]
                self.assertGreaterEqual(len(line), 1)
                # Endpoints round to 1e-5 degrees for display.
                for a, b, mm in ((p[2:], line[0], start[i]), (catalog[marker][5], line[-1], gaps[marker])):
                    self.assertAlmostEqual(site._distance(a, b), mm/1000, delta=.80)
            self.assertFalse(shapes)
            return count

        def test_national_distances_and_shapes(self):
            # Check distances to the IDs actually returned, not just to the
            # closest direct marker. Missing values stay out of the denominator.
            data = rr.model._read(atlas, atlas_pin)
            self.assertEqual(pin, data["meta"]["provenance"]["roads"]["graph_sha256"])
            catalog = rr.net._unpack(data["catalog"])
            sites = np.radians([r[5] or (np.nan, np.nan) for r in catalog])
            links = data["roads"]["connections"]
            building = rr.net._unpack(links["markers"])
            gaps = np.array([r[0] if r else np.inf for r in building])
            for level in rr.lab.LEVELS:
                points = rr.net._unpack(data["access"][level]["points"])
                coords = np.radians([p[2:] for p in points])
                near = rr.net._unpack(links[level])
                indices, streets = rr.model._street_links(near, links["streets"][level])
                limits = [np.array([r[0] if r else np.inf for r in rows]) for rows in (near, streets)]
                subset = {}
                checked = Counter()
                for role in rr.model.ROLES:
                    block = data["roads"][role][level]
                    for cap in rr.model.CAPS:
                        variants = rr.model._variants(block, cap, indices)
                        for entry, pairs, start in zip(rr.model.ENTRIES, variants, limits, strict=True):
                            distances = self._measurements(pairs, coords, sites, start, gaps, cap, checked)
                            if role in ("ov_funeral", "ov_explicit"):
                                subset[cap, entry] = distances
                            if role in ("ov_extended", "ov_cremation"):
                                self.assertTrue(np.all(distances <= subset.pop((cap, entry))))
                            if cap == 1000:
                                source = block if entry == "nearest" else block["streets"]
                                checked["examples"] += self._check_shapes(source, points, pairs, catalog, start, gaps)
                self.assertFalse(subset)
                slots = len(points)*len(rr.model.ROLES)*len(rr.model.ENTRIES)*len(rr.model.CAPS)*2
                LOG.events.append(dict(step=f"National road choices and backups, {level}", expected=slots,
                                       observed=checked["known"]+checked["missing"], counts=dict(checked),
                                       graph_sha256=pin, atlas_sha256=atlas_pin))
                self.assertEqual(checked["known"]+checked["missing"], slots)

        def test_national_border_without_contraction(self):
            index = graph.manifest(folder, pin)
            data = rr.model._read(atlas, atlas_pin)
            self.assertEqual(pin, data["meta"]["provenance"]["roads"]["graph_sha256"])
            catalog = rr.net._unpack(data["catalog"])
            origins = [(i, p) for i, p in enumerate(rr.net._unpack(data["access"]["BG"]["points"]))
                       if p[0].startswith("11")]
            self.assertEqual(len(origins), 562)
            # Each trip of at most 10 miles must stay inside this box. The 0.2°
            # radius is over 22 km. It leaves room for the attachment search
            # and even a half-micrometre rounding error on every segment.
            self.assertLess(index["totals"]["segments"], 2_000_000_000)
            lat, lon = zip(*(p[2:] for _, p in origins), strict=True)
            south, north = min(lat)-.2, max(lat)+.2
            west, east = min(lon)-.4, max(lon)+.4
            self.assertTrue(38 < south < north < 40 and -78 < west < east < -76)
            nearby = [j for j, row in enumerate(catalog) if row[5] and south <= row[5][0] <= north
                      and west <= row[5][1] <= east]
            targets, pairs = {}, {}
            links = data["roads"]["connections"]
            nearest = rr.net._unpack(links["BG"])
            indices, streets = rr.model._street_links(nearest, links["streets"]["BG"])
            self.assertEqual(sum(streets[i] != nearest[i] for i, _ in origins), 244)
            for role in rr.model.ROLES:
                targets[role] = [j for j in nearby if rr.paths._eligible(catalog[j], role)]
                for cap in rr.model.CAPS:
                    variants = rr.model._variants(data["roads"][role]["BG"], cap, indices)
                    for entry, choices in zip(rr.model.ENTRIES, variants, strict=True):
                        pairs[entry, role, cap] = [choices[i] for i, _ in origins]
            selected = sorted(set().union(*targets.values()))
            positions = {j: i+len(origins) for i, j in enumerate(selected)}
            coords = [p[2:] for _, p in origins]+[catalog[j][5] for j in selected]
            box = (south-.01, north+.01, west-.02, east+.02)
            groups = [_border_parts(group, box) for group in graph._shards(folder, index)]
            roads = {k: np.concatenate([g[k] for g in groups]) for k in groups[0]}
            lengths, original = rr.connect(roads, coords, batch=200_000)
            # Independently locate *all* origins a second time, without using the
            # service-only subset optimization or moving any destination.
            mask = np.where(roads["classes"] == graph.LOCAL.index("service"), graph.BOTH, 7)
            _, alternate = rr.connect(dict(roads, flags=roads["flags"] & mask), coords[:len(origins)], batch=300_000)
            snaps = rr.Snaps(*(np.concatenate((getattr(original, key), getattr(alternate, key)))
                               for key in ("segment", "along", "gap")))
            ends = np.cumsum(roads["sizes"], dtype="i8")
            raw, vertices = _directed_edges(roads, lengths, snaps)
            limit = 10*rr.net.MILE_METRES
            counts = Counter()

            def options(at, distances, role, cap):
                routes = []
                if snaps.gap[at] <= cap*rr.UNIT:
                    for j in targets[role]:
                        q = positions[j]
                        if snaps.gap[q] > cap*rr.UNIT or not np.isfinite(distances[vertices[q]]):
                            continue
                        cost = int(snaps.gap[at]+distances[vertices[q]]+snaps.gap[q])
                        metres = (cost+rr.UNIT//2)//rr.UNIT
                        if metres <= limit:
                            routes.append((cost, catalog[j][0], j, metres))
                return [(j, m) for _, _, j, m in sorted(routes)[:2]]

            for entry, offset, approaches in zip(rr.model.ENTRIES, (0, len(coords)), (nearest, streets), strict=True):
                for i, (source_row, p) in enumerate(origins):
                    at = i+offset
                    self.assertIsNotNone(vertices[at])
                    part = np.searchsorted(ends, snaps.segment[at], side="right")
                    self.assertEqual(approaches[source_row][:4], [(snaps.gap[at]+999)//1000, roads["ways"][part],
                                                                 roads["classes"][part], roads["flags"][part] & 3])
                    distances = dijkstra(raw, directed=True, indices=vertices[at], limit=(limit+1)*rr.UNIT)
                    for role in rr.model.ROLES:
                        for cap in rr.model.CAPS:
                            expected = options(at, distances, role, cap)
                            row = pairs[entry, role, cap][i]
                            self.assertEqual(len(row), 4)
                            observed = [(j, d) for j, d in zip(row[::2], row[1::2], strict=True)
                                        if j is not None and d <= limit]
                            self.assertEqual(observed, expected, (p[0], entry, role, cap))
                            counts[entry, role, cap] += 1
                            if expected and catalog[expected[0][0]][2] != "DC":
                                counts["outside", entry, role, cap] += 1
            for entry, role, cap in pairs:
                self.assertEqual(counts[entry, role, cap], len(origins))
                LOG.events.append(dict(step=f"National DC trips within ten miles, {entry}, {role} at {cap} m",
                                       expected=len(origins), observed=counts[entry, role, cap],
                                       first_outside_dc=counts["outside", entry, role, cap],
                                       candidates=len(targets[role]), segments=len(roads["refs"])-len(roads["ways"]),
                                       graph_sha256=pin, atlas_sha256=atlas_pin))
            self.assertEqual(counts["outside", "nearest", "ov_funeral", 1000], 28)

    return unittest.defaultTestLoader.loadTestsFromTestCase(BorderTests)


def _measure_segments(folder, pin):
    """Haversine cross-check, without the routing engine's chord distances or global arrays."""
    import numpy as np
    from us_network import EARTH_METRES
    sums = []
    flat = local_flat = total = 0
    for part in graph._shards(folder, graph.manifest(folder, pin)):
        lat = np.radians(part["lat"]/1e7)
        lon = np.radians(part["lon"]/1e7)
        hav = np.sin(np.diff(lat)/2)**2 + np.cos(lat[:-1])*np.cos(lat[1:])*np.sin(np.diff(lon)/2)**2
        inside = np.ones(len(hav), dtype=bool)
        inside[np.cumsum(part["sizes"], dtype="i8")[:-1]-1] = False
        total += int(inside.sum())
        zero = np.flatnonzero(inside & (hav == 0))
        flat += len(zero)
        ways = np.searchsorted(np.cumsum(part["sizes"], dtype="i8"), zero, side="right")
        local_flat += int(np.count_nonzero(part["flags"][ways] & graph.SNAP))
        sums.append(float((2*EARTH_METRES*np.arcsin(np.sqrt(hav[inside]))).sum()))
    return dict(metres=round(math.fsum(sums)), segments=total, zero_length=flat, zero_local=local_flat)


def national(folder, pin):
    class NationalTests(unittest.TestCase):
        def test_lengths_and_duplicate_coordinates(self):
            measured = _measure_segments(folder, pin)
            expected = dict(metres=9273814366, segments=218319982, zero_length=22, zero_local=21)
            LOG.events.append(dict(step="Independent haversine measurement of all segments",
                                   observed=measured, expected=expected, graph_sha256=pin))
            self.assertEqual(measured, expected)

        def test_pinned_projection(self):
            index = graph.manifest(folder, pin)
            self.assertEqual(pin, graph.CAPTURE)
            self.assertEqual(len(index["shards"]), 242)
            expected = dict(exit=0, rows=1, stderr="")
            data, seen, _ = LOG.run("Verify every graph column", ["check", str(folder), pin], expected, 1200)
            self.assertEqual(seen, expected)
            self.assertEqual(site.decode(data), index["totals"])
            totals = index["totals"]
            self.assertEqual((totals["eligible_ways"], totals["parts"], totals["refs"]),
                             (23009980, 23045942, 241365924))
            self.assertEqual((totals["segments"], totals["connectable"], totals["blocked_segments"]),
                             (218319982, 209943293, 663708))
            self.assertEqual((totals["forward"], totals["reverse"], totals["two_way"]),
                             (20308242, 28039, 197983701))
            self.assertEqual(sum(totals[k] for k in ("two_way", "forward", "reverse")), totals["segments"])
            self.assertEqual(sum(totals["class_"+k] for k in graph.KINDS), totals["segments"])
            self.assertGreater(totals["connectable"], 0)
            self.assertGreater(totals["blocked_segments"], 0)
            wrong = bytearray.fromhex(pin)
            wrong[0] ^= 1
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                graph.check(folder, wrong.hex())
            with self.assertRaisesRegex(ValueError, "destination exists"):
                graph.capture(folder, b"wrong")
            with self.assertRaisesRegex(ValueError, "checksum mismatch"):
                graph.capture(folder.parent / "refuse-invalid-road-source", b"wrong")

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalTests)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(PolicyTests)
    args = sys.argv[1:]
    if not args:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    suite.addTests(spatial())
    log = "us-road-spatial"
    if len(args) == 3 and args[0] == "--district":
        suite.addTests(district(Path(args[1]), args[2]))
        log = "us-road-district"
    elif len(args) == 5 and args[0] == "--border":
        suite.addTests(border(Path(args[1]), args[2], Path(args[3]), args[4]))
        log = "us-road-border"
    elif len(args) == 2:
        suite.addTests(national(Path(args[0]), args[1]))
        log = "us-road-graph"
    elif args != ["--spatial"]:
        sys.exit(__doc__)
    sys.exit(LOG.run_suite(suite, HERE.parent / f"target/test-logs/{log}.jsonl",
                           graph_schema=graph.POLICY["schema"], source_sha256=graph.osm.PBF_SHA256, args=args))
