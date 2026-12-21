"""Spatial checks for the measured journey tables. Run with --spatial in the GIS environment."""
from itertools import permutations, product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/"planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_journeys as app
from us_journey_model import Matrix

LOG = CommandLog(HERE/"us_journey_routes.py")


class TableTests(unittest.TestCase):
    def test_shape_and_digest(self):
        from struct import pack
        raw = pack("<7I3H", 0, 1, 1, 3, 8, 7, 6, 25, 2, 4)
        spec = dict(rows=3, pairs=3, bytes=len(raw), sha256=app.site.digest(raw))
        table = Matrix.read(raw, spec)
        self.assertEqual(list(table.choices(0, 25)), [(8, 25)])
        self.assertEqual(list(table.choices(1, 100)), [])
        self.assertEqual(list(table.choices(2, 3)), [(7, 2)])
        for corrupt in (dict(rows=2), dict(pairs=5), dict(sha256="0"*64), dict(bytes=0)):
            with self.assertRaisesRegex(ValueError, "matrix"):
                Matrix.read(raw, spec | corrupt)
        for ptr in ((0, 2, 0, 3), (1, 1, 2, 3), (0, 1, 1, 2)):
            broken = pack("<4I", *ptr) + raw[16:]
            with self.assertRaisesRegex(ValueError, "offsets"):
                Matrix.read(broken, spec | dict(sha256=app.site.digest(broken)))

    def test_inventory_identity(self):
        def row(name, role):
            return [name, "Cremation", "DC", "11001", [role], [38, -77], None, []]
        homes = [row("ov:b", "ov_funeral"), row("ov:a", "ov_funeral")]
        ends = [row("ov:z", "ov_cremation")]
        self.assertEqual(app.inventories(homes+ends), ([1, 0], [2]))
        for rows in (homes, ends, homes+ends+ends, homes+homes+ends):
            with self.assertRaises(ValueError):
                app.inventories(rows)


def spatial():
    import numpy as np
    import us_journey_routes as route
    from contextlib import redirect_stderr
    from io import StringIO
    unit = route.UNIT

    def csr(n, edges):
        ordered = sorted(edges)
        ptr = [0]
        for v in range(n):
            ptr.append(ptr[-1]+sum(a == v for a, _, _ in ordered))
        return (np.array(ptr, dtype="i8"), np.array([b for _, b, _ in ordered], dtype="i4"),
                np.array([d for _, _, d in ordered], dtype="i8"))

    def make(stops, costs):
        return np.array(stops, dtype="i4"), np.array(costs, dtype="i8")

    def oracle(n, edges, left, right, miles):
        # Compute all-pairs distances independently, with no heap or spatial pruning.
        inf = 10**18
        d = [[0 if u == v else inf for v in range(n)] for u in range(n)]
        for u, v, cost in edges:
            d[u][v] = min(d[u][v], cost)
        for k, u, v in product(range(n), repeat=3):
            d[u][v] = min(d[u][v], d[u][k]+d[k][v])
        result = []
        for u, a in zip(*left, strict=True):
            row = sorted((d[u][v]+a+b, j) for j, (v, b) in enumerate(zip(*right, strict=True))
                         if u >= 0 and v >= 0)
            result.append([(j, (cost+unit//2)//unit) for cost, j in row
                           if (cost+unit//2)//unit <= miles*app.net.MILE_METRES])
        return result

    class SpatialTests(unittest.TestCase):
        def table(self, result):
            raw, spec = result
            spec.update(bytes=len(raw), sha256=app.site.digest(raw))
            table = Matrix.read(raw, spec)
            rebuilt = app._decode(app._encode(table), spec)
            return [list(rebuilt.choices(i, 65535)) for i in range(spec["rows"])]

        def test_every_directed_triangle(self):
            providers = make([0, 0, 1, 2, -1, 2], [1, 0, 3, unit, 1, unit])
            others = make([-1, 2, 1, 1, 0], [0, unit//2, unit*6, unit*3, unit])
            edges = list(permutations(range(3), 2))
            with redirect_stderr(StringIO()):
                for bits in range(1 << len(edges)):
                    world = [(u, v, k*unit) for k, (u, v) in enumerate(edges) if bits & (1 << k)]
                    forward = csr(3, world)
                    reverse = route._transpose(*forward)
                    for incoming in (False, True):
                        graph = reverse if incoming else forward
                        ordered = (others, providers) if incoming else (providers, others)
                        actual = route.pairs(graph, providers, others, 1, incoming=incoming, workers=1)
                        self.assertEqual(self.table(actual), oracle(3, world, *ordered, 1), (bits, incoming))

        def test_half_metre_cutoff_parallel_edges_and_workers(self):
            bound = int(app.net.MILE_METRES)*unit+unit//2
            edges = [(0, 1, bound+10), (0, 1, bound-2), (1, 2, 1), (1, 2, 2), (2, 2, 0), (2, 3, 1)]
            providers = make([0]*40+[3], [0]*40+[unit//2])
            others = make([3, 1, 1, 2, 1], [0, 0, 2, 1, 0])
            forward = csr(4, edges)
            with redirect_stderr(StringIO()):
                one = route.pairs(forward, providers, others, 1, incoming=False, workers=1)
                four = route.pairs(forward, providers, others, 1, incoming=False, workers=4)
            self.assertEqual(one, four)
            self.assertEqual(self.table(one), oracle(4, edges, providers, others, 1))
            self.assertEqual(self.table(one)[0], [(1, 1609), (4, 1609)])
            self.assertEqual(self.table(one)[-1], [(0, 1)])

        def test_empty_and_invalid_measurements(self):
            graph = csr(2, [])
            points = make([0], [0])
            with redirect_stderr(StringIO()):
                empty = route.pairs(graph, points, make([1], [3]), 1, incoming=False, workers=1)
            self.assertEqual(self.table(empty), [[]])
            for workers, radius in ((0, 10), (5, 10), (1, 31), (1, 0)):
                with self.assertRaisesRegex(ValueError, "bounds"):
                    route.pairs(graph, points, points, radius, incoming=False, workers=workers)
            for bad in (make([-2], [0]), make([2], [0]), make([0], [-1]), make([0], [])):
                with self.assertRaisesRegex(ValueError, "targets"):
                    route.pairs(graph, points, bad, 1, incoming=False, workers=1)
                with self.assertRaisesRegex(ValueError, "providers"):
                    route.pairs(graph, bad, points, 1, incoming=False, workers=1)
            with self.assertRaisesRegex(ValueError, "storage"):
                route._encode(1, np.array([[0, 0, 65536*unit]]))
            with self.assertRaisesRegex(ValueError, "L-ODBL"):
                route.measure(HERE, "0"*64, HERE, "0"*64, HERE)

    return unittest.defaultTestLoader.loadTestsFromTestCase(SpatialTests)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TableTests)
    if len(sys.argv) == 1:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    if sys.argv[1:] != ["--spatial"]:
        sys.exit(__doc__)
    suite.addTests(spatial())
    sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-journey-routes.jsonl",
                           graph=app.graph.CAPTURE, roads=app.roads.CAPTURE))
