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
    meta = dict(vertices=n, links=counts)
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


if __name__ == "__main__":
    unittest.main(verbosity=2)
