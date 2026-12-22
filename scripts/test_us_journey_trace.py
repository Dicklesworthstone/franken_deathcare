"""Offline graph reader, path witnesses and way-level disruptions."""
from io import BytesIO
import gzip
from itertools import product
from pathlib import Path
from struct import pack
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as fixtures
import us_journey_trace as detail
from us_journey_model import Rule, site


def encoded_graph(n, arcs, links, counts):
    """Serialize a small hand-specified network independently of the spatial packer."""
    meta = dict(vertices=n, links=counts, directed_arcs=len(arcs))
    text = site.encoded(meta)
    header = detail.MAGIC+pack("<I", len(text))+text+b"\0"*(-len(text)%4)
    header += b"".join(pack("<II", *pair) for pair in links)
    order, ptr = [], [0]
    for i in range(n):
        order.extend(row for row in arcs if row[1] == i)
        ptr.append(len(order))
    body = pack("<II", n, len(order))+pack("<"+"I"*len(ptr), *ptr)
    body += b"".join(pack("<ii", 398000000+i, -730000000+i) for i in range(n))
    for k, (u, _, cost, way, signed_id) in enumerate(order):
        high = (cost >> 32) | (1 << 25) | ((signed_id < 0) << 24)
        body += pack("<6I", u, cost & 0xFFFFFFFF, high, way, abs(signed_id)-1, k)
    # One intermediate point on each arc.
    body += pack("<I", len(order))+b"".join(pack("<ii", 398000007, -730000010+k) for k in range(len(order)))
    raw = gzip.compress(body, mtime=0)
    return header+raw, dict(meta=meta, bytes=len(header)+len(raw), header=[len(header), site.digest(header)],
                            blocks=[[len(raw), len(body), site.digest(raw)]])


def network():
    arcs = [(0, 1, 40, 10, 1), (1, 2, 10, 20, 2), (2, 1, 10, 20, -2), (1, 3, 390, 30, 3),
            (0, 4, 80, 40, 4), (4, 2, 40, 50, 5), (2, 5, 250, 60, 6), (5, 3, 200, 70, 7)]
    raw = [(u, v, m*detail.UNIT, way, signed) for u, v, m, way, signed in arcs]
    return encoded_graph(6, raw, [(v, 0) for v in [0, 1, 2, 3, 4, 2, 1, 4, 3, 5, 2]], [5, 3, 3])


class RoadInspection(unittest.TestCase):
    def test_alternative_screen_includes_each_viable_provider(self):
        data, info = network()
        reader = detail.Reader(BytesIO(data), info)
        study = fixtures._study()
        # One first listing and one endpoint here. Both lose the same road.
        rule = Rule(cap=250, second=.3)
        code = study.points[0][0]
        result = detail.trace(reader, study, rule, code, avoid=(20,), reconsider=True)
        choices = result["alternatives"]
        self.assertEqual(choices["original_pairs"], 1)
        self.assertEqual(choices["remaining_first_stops"], 1)
        self.assertEqual(choices["selected"]["total_m"], 570)
        r = detail.trace(reader, study, Rule(cap=250, second=.3, budget=.31), code,
                         avoid=(20,), reconsider=True)
        self.assertIsNone(r["alternatives"]["selected"])
        r = detail.trace(reader, study, Rule(cap=250, second=.3, remove=("h0",)), code,
                         avoid=(20,), reconsider=True)
        self.assertFalse(r["alternatives"]["best_by_first"])
        with self.assertRaisesRegex(ValueError, "road exclusion"):
            detail.trace(reader, study, rule, code, reconsider=True)

    def test_nearest_after_closure_uses_exact_cost_then_listing_rank(self):
        u = detail.UNIT
        data, info = encoded_graph(4, [(0, 1, u, 7, 1), (1, 2, u+1, 77, 2), (1, 3, u, 21, 3)],
                                   [(0, 0), (1, 0), (2, 0), (3, 0), (3, 0)], [1, 1, 3])
        r = detail.Reader(BytesIO(data), info)
        self.assertEqual(r.nearest([0, 1], {2, 3, 4}, 2, set()), {0: (3, 2), 1: (3, 1)})
        self.assertEqual(r.nearest([0, 1], {2, 3, 4}, 1, {21}), {1: (2, 1)})
        self.assertEqual(r.nearest([0, 1], {2, 3}, 2, {7}), {1: (3, 1)})
        self.assertFalse(r.nearest([0, 1], {2, 3}, 2, {21, 77}))

    def test_trace_reverse_shared_span_and_detour_bounds(self):
        data, info = network()
        reader = detail.Reader(BytesIO(data), info)
        study = fixtures._study()
        code = study.points[0][0]
        result = detail.trace(reader, study, Rule(), code, avoid=(20,), detailed=True)
        intact, after = result["intact"], result["after"]
        self.assertEqual(intact["shared_um"], 10*detail.UNIT)
        self.assertEqual(intact["opposite_direction_um"], 10*detail.UNIT)
        self.assertEqual(intact["total_m"], 450)
        self.assertEqual(after["total_m"], 570)
        self.assertTrue(after["within"])
        self.assertEqual(after["shared_um"], 0)
        self.assertEqual([v["way"] for v in after["ways"]], [60, 70, 40, 50])
        for key in ("intact", "after"):
            first, last = result[key]["legs"]
            self.assertEqual(first["line"][-1], last["line"][0])
            self.assertEqual(len(first["line"]), 5)
            self.assertEqual(first["line"][0], [39.8, -73.0])
            self.assertEqual(last["line"][2], [39.8000001, -72.9999999] if key == "intact" else [39.8000005, -72.9999995])
        r = detail.trace(reader, study, Rule(budget=.31), code, "h0", "e0", avoid=(20,))
        self.assertEqual(r["after"]["total_m"], 570)
        self.assertFalse(r["after"]["within"])
        self.assertNotIn("line", r["intact"]["legs"][0])
        r = detail.trace(reader, study, Rule(first=.05), code, avoid=(10, 20))
        self.assertIsNone(r["after"]["legs"][0])
        self.assertEqual(r["after"]["legs"][1]["metres"], 450)
        self.assertIsNone(r["after"]["total_m"])
        self.assertFalse(r["after"]["within"])
        self.assertEqual(detail.trace(reader, study, Rule(remove=("h0",)), code)["suspended"], [True, False])

    def test_rejects_corruption_wrong_links_and_silent_removals(self):
        data, info = network()
        for wrong in (data[:-1], b"X"+data[1:]):
            with self.assertRaises(ValueError):
                detail.Reader(BytesIO(wrong), info)
        broken = detail.Reader(BytesIO(data[:-1]+bytes([data[-1]^1])), info)
        with self.assertRaisesRegex(ValueError, "block mismatch"):
            broken.path(0, 3, 500)
        reader = detail.Reader(BytesIO(data), info)
        study = fixtures._study()
        code = study.points[0][0]
        for args in (dict(avoid=(20, 20)), dict(avoid=(100,)), dict(avoid=(0,)), dict(home="h0"),
                     dict(home="h1", endpoint="e0"), dict(home="h0", endpoint="e0", surviving=True)):
            with self.subTest(args=args), self.assertRaises(ValueError):
                detail.trace(reader, study, Rule(remove=("h0",)), code, **args)
        with self.assertRaisesRegex(ValueError, "distance"):
            detail.trace(reader, study, Rule(), code, "h0", "e2")
        with self.assertRaisesRegex(ValueError, "outside scope"):
            detail.trace(reader, study, Rule(), "X")
        with self.assertRaisesRegex(ValueError, "unknown attachment"):
            reader.path(-1, 3, 1000)

    def test_block_offsets_and_single_pass_inputs(self):
        data, info = network()
        reader = detail.Reader(BytesIO(data), info)
        block = reader.block(0)
        self.assertEqual(list(block.incoming(0)), [])
        self.assertEqual([(tail, way) for _, tail, _, way in block.incoming(1)], [(0, 10), (2, 20)])
        expected = reader.nearest([0, 1], [2], 1000, set())
        self.assertEqual(reader.nearest(iter((0, 1)), iter((2,)), 1000, set()), expected)
        self.assertEqual(len(expected), 2)
        for bad in (-1, 6):
            for f in (reader.block, block.coordinate, lambda v: list(block.incoming(v))):
                with self.assertRaisesRegex(ValueError, "unknown road"):
                    f(bad)
        with self.assertRaisesRegex(ValueError, "block length"):
            detail.Block.decode(b"", 0, 6)
        raw = gzip.decompress(data[info["header"][0]:])
        for index, value, reason in ((3, 8, "vertex offsets"), (26, 1, "point offsets"),
                                     (32, 7, "point offsets"), (68, 9, "point offsets")):
            changed = raw[:4*index]+pack("<I", value)+raw[4*index+4:]
            with self.subTest(word=index), self.assertRaisesRegex(ValueError, reason):
                detail.Block.decode(changed, len(changed), 6)

    def test_all_directed_triangles_parallel_costs_and_approach_boundary(self):
        unit = detail.UNIT
        possible = [(u, v) for u in range(3) for v in range(3) if u != v]
        for mask in range(64):
            # A zero length span and an edge longer than 2^32 micrometres test layout and search.
            arcs = [(u, v, (i*1500)*unit, i+1, i+1) for i, (u, v) in enumerate(possible) if mask & (1 << i)]
            for avoid in (set(), {4}):
                dist = [[0 if i == j else 10**18 for j in range(3)] for i in range(3)]
                for u, v, cost, way, _ in arcs:
                    if way not in avoid:
                        dist[u][v] = min(dist[u][v], cost)
                for k, i, j in product(range(3), repeat=3):
                    dist[i][j] = min(dist[i][j], dist[i][k]+dist[k][j])
                raw, info = encoded_graph(3, arcs, [(i, i*250000) for i in range(3)], [1, 1, 1])
                reader = detail.Reader(BytesIO(raw), info)
                for goals in ((0,), (1, 2), (0, 2), (0, 1, 2)):
                    expected = {}
                    for u in range(3):
                        d, v = min((dist[u][v]+(u+v)*250000, v) for v in goals)
                        if d <= 30000*unit:
                            expected[u] = v, (d+unit//2)//unit
                    self.assertEqual(reader.nearest(range(3), goals, 30000, avoid), expected)
                for u, v in product(range(3), repeat=2):
                    m = (dist[u][v]+(u+v)*250000+unit//2)//unit
                    result = reader.path(u, v, 30000, avoid)
                    if m > 30000:
                        self.assertIsNone(result)
                    else:
                        self.assertEqual(result["metres"], m)
                        self.assertIsNone(reader.path(u, v, m-1, avoid))
        raw, info = encoded_graph(2, [(0, 1, 4*unit, 1, 1), (0, 1, 3*unit, 2, 2)], [(0, 0), (1, 0)], [1, 1, 0])
        self.assertEqual(detail.Reader(BytesIO(raw), info).path(0, 1, 4)["metres"], 3)


def _verify_geometry(reader):
    """Independently integrate the retained bends, in their actual order, for every arc."""
    import numpy as np
    import us_journeys as app

    info = reader.info
    n, step = info["meta"]["vertices"], detail.STEP
    xy = np.empty((n, 2), dtype="i4")
    for start in range(0, n, step):
        tile = reader.block(start)
        xy[start:start+step] = np.asarray(tile.xy).reshape(-1, 2)
    if not np.all(np.abs(xy.astype("i8")) <= [90*detail.SCALE, 180*detail.SCALE]):
        raise ValueError("vertex outside geographic bounds")
    arcs = bends = 0
    worst = 0.
    for start in range(0, n, step):
        tile = reader.block(start)
        edges = np.asarray(tile.edges[:-1]).reshape(-1, 6)
        m = len(edges)
        offsets = np.r_[edges[:, 5], tile.edges[-1]].astype("i8")
        counts = np.diff(np.asarray(tile.ptr).astype("i8"))
        if not (np.all(counts >= 0) and len(counts) == min(n-start, step) and offsets[0] == 0
                and np.all(np.diff(offsets) >= 0) and offsets[-1]*2 == len(tile.bends)
                and np.all(edges[:, 0] < n) and np.all(edges[:, 3] > 0)
                and np.all(((edges[:, 2] >> 16) & 255) < len(detail.graph.KINDS))):
            raise ValueError("invalid road detail edge fields")
        if not m:
            continue
        slots = offsets+np.arange(m+1)
        left = np.empty((slots[-1], 2), dtype="f8")
        right = np.empty_like(left)
        left[slots[:-1]] = xy[edges[:, 0]]
        right[slots[1:]-1] = np.repeat(xy[start:start+step], counts, axis=0)
        k = np.arange(offsets[-1])+np.repeat(np.arange(m), np.diff(offsets))
        left[k+1] = right[k] = np.asarray(tile.bends).reshape(-1, 2)
        left *= np.pi/(180*detail.SCALE)
        right *= np.pi/(180*detail.SCALE)
        lat, lon = np.sin((right-left)/2).T
        half = lat*lat+np.cos(left[:, 0])*np.cos(right[:, 0])*lon*lon
        dist = 2*app.net.EARTH_METRES*np.arcsin(np.sqrt(np.minimum(1., half)))
        measured = (edges[:, 1].astype("i8")+((edges[:, 2].astype("i8") & 65535) << 32))/detail.UNIT
        error = np.abs(np.add.reduceat(dist, slots[:-1])-measured)
        # Two feet rounded to 10^-7 degree plus one micrometre of slack per original segment.
        if not np.all(error <= .02+np.diff(slots)/detail.UNIT):
            raise ValueError(f"arc and shape differ in block {start//step} by {error.max():.6f} m")
        worst = max(worst, float(error.max()))
        arcs += m
        bends += int(offsets[-1])
        if start % (step*500) == 0:
            print(f"Independent arc lengths · {arcs:,} checked", flush=True)
    return arcs, bends, worst


def national(folder, pin, atlas, key, log):
    import us_journeys as app

    class NationalGeometry(unittest.TestCase):
        def test_all_road_blocks_and_traced_pairs(self):
            app.graph.osm._lane(folder)
            info = site.decode(site.checked(folder/"index.json", pin))
            detail.validate(info, detail.CAPTURE, app.CAPTURE)
            detail.verify(folder/detail.FILE, info)
            with detail.open_graph(folder/detail.FILE, info) as reader:
                arcs, bends, worst = _verify_geometry(reader)
                self.assertEqual((arcs, bends), (88130318, 329401191))
                log.events.append(dict(step="All directed arc lengths against retained bends", observed=arcs,
                                       expected=info["meta"]["directed_arcs"], bends=bends, max_abs_m=worst))
                payload = app._layers(app.roads._read(atlas, key))
                links = app._origins(payload)
                markers = [app.net._unpack(payload[k]) for k in ("homes", "ends")]
                self.assertEqual(info["meta"]["links"], [len(links), *map(len, markers)])
                links.extend(r[6] for rows in markers for r in rows)
                for i, link in enumerate(links):
                    if link is None:
                        self.assertEqual(reader.links[2*i], 0xFFFFFFFF)
                    else:
                        self.assertEqual((reader.link(i)[1]+999)//1000, link[0])
                log.events.append(dict(step="All entry and listing approaches", observed=len(links), expected=784534))
                tr = app._trace_data(folder.parent/"journey-shapes-261219", app.TRACE_CAPTURE)
                examples = app.net._unpack(tr["examples"])
                self.assertEqual(site.US-set(examples), {"AK", "SD"})
                a, b, _ = info["meta"]["links"]
                points = app.net._unpack(payload["points"]["BG"])
                tr_count = len(app.net._unpack(payload["points"]["TR"]))
                codes = {p[0]: i+tr_count for i, p in enumerate(points)}
                measured = 0
                for state, sample in examples.items():
                    for p in sample["choices"]:
                        start, home, end = codes[sample["code"]], a+p["home"], a+b+p["end"]
                        for name, u, v in (("first", start, home), ("second", home, end)):
                            leg = reader.path(u, v, p[name+"_m"])
                            self.assertIsNotNone(leg)
                            self.assertEqual(leg["metres"], p[name+"_m"])
                            self.assertEqual(round(leg["road_um"]/detail.UNIT), p[name]["road_m"])
                            self.assertEqual(sum(leg["road_class_um"].values()), leg["road_um"])
                            measured += 1
                    print(f"{state} · {measured} independent directed trips", flush=True)
                self.assertEqual(measured, 196)
                log.events.append(dict(step="All example road distances from the local file", observed=measured,
                                       expected=196, jurisdictions=len(examples)))

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalGeometry)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        unittest.main(verbosity=2)
    if len(sys.argv) != 6 or sys.argv[1] != "--graph":
        sys.exit("Run with no arguments or --graph NETWORK PIN ATLAS PIN")
    folder, pin, atlas, key = sys.argv[2:]
    runner = fixtures.CommandLog(HERE/"us_journey_graph.py")
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(RoadInspection)
    suite.addTests(national(Path(folder), pin, Path(atlas), key, runner))
    sys.exit(runner.run_suite(suite, HERE.parent/"target/test-logs/us-journey-geometry.jsonl",
                              network=pin, atlas=key))
