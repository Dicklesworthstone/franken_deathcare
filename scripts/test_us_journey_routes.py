"""Spatial checks for the measured journey tables. Use --spatial, --dc or --closures in the GIS environment."""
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
        for i in (-1, 3):
            with self.assertRaisesRegex(ValueError, "unknown trip row"):
                list(table.choices(i, 25))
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


def closures(folder, graph_pin, atlas, key):
    """Compare fixed and reselected pairs with the original ways in two different metro areas."""
    import numpy as np
    from scipy.sparse.csgraph import dijkstra
    import test_us_road_graph as reference
    import us_journey_model as model
    import us_road_routes as rr

    class ClosureTests(unittest.TestCase):
        def test_every_alternative_after_way_loss(self):
            payload, tables, _, info = app._read(atlas, key)
            study = app._study(payload, tables, model.Rule())
            index = app.graph.manifest(folder, graph_pin)
            with app.trace.open_graph(atlas/app.trace.FILE, info) as reader:
                for code, ways in (("120570140071", (763602322, 10978146)),
                                   ("391650319073", (542874375, 702324593))):
                    self._region(index, reader, study, code, ways)

        def _region(self, index, reader, study, code, ways):
            i = next(i for i, p in enumerate(study.points) if p[0] == code)
            y, x = study.points[i][2:]
            # Even the two legs together cannot exceed 35 mi (56.33 km).
            # These margins exceed 60 km at both latitudes. Allow a further
            # margin for finding the same approaches before cutting ways.
            self.assertTrue(25 < y < 40 and -90 < x < -80)
            box = y-.58, y+.58, x-.83, x+.83
            parts = [reference._border_parts(group, box) for group in app.graph._shards(folder, index)]
            road = {k: np.concatenate([p[k] for p in parts]) for k in parts[0]}
            coords = [(y, x)]

            def local(rows):
                positions = {}
                for n, row in enumerate(rows):
                    lat, lon = row[model.COORDS]
                    if row[model.ROLES] & 1 and abs(lat-y) <= .55 and abs(lon-x) <= .8:
                        positions[n] = len(coords)
                        coords.append((lat, lon))
                return positions

            homes, ends = local(study.homes), local(study.ends)
            lengths, snaps = rr.connect(road, coords)
            # Only these two baseline screens, the standard center entry and a 1 km gap.
            self.assertTrue(snaps.eligible(1000).all())
            selected = None
            first, second, _ = model.Rule().limits
            for removed in ((), ways[:1], ways[1:], ways):
                closed = np.isin(road["ways"], removed)
                self.assertEqual(set(road["ways"][closed].tolist()), set(removed))
                flags = np.where(closed, 0, road["flags"])
                raw, nodes = reference._directed_edges(dict(road, flags=flags), lengths, snaps)

                def costs(start, targets, limit):
                    result = []
                    dist = dijkstra(raw, directed=True, indices=nodes[start], limit=(limit+1)*rr.UNIT)
                    for marker, stop in targets.items():
                        if np.isfinite(dist[nodes[stop]]):
                            exact = int(snaps.gap[start]+dist[nodes[stop]]+snaps.gap[stop])
                            metres = (exact+rr.UNIT//2)//rr.UNIT
                            if metres <= limit:
                                result.append((exact, marker, metres))
                    return [(v, m) for _, v, m in sorted(result)]

                entries = costs(0, homes, first)
                forward = {h: costs(homes[h], ends, second) for h, _ in entries}
                options = [(h, a, j, b) for h, a in entries for j, b in forward[h]]
                if not removed:
                    selected = options[0]
                    candidates = [(h, a, j, b) for h, a in study.first.choices(study.offset+i, first)
                                  if study.homes[h][model.ROLES] & 1
                                  for j, b in study.second.choices(h, second) if study.ends[j][model.ROLES] & 1]
                    self.assertEqual(options, candidates)
                    self.assertEqual(len(options), 8 if code.startswith("12") else 6)
                h0, _, j0, _ = selected
                if h0 not in forward:
                    forward[h0] = costs(homes[h0], ends, second)
                fixed = [dict(entries).get(h0), dict(forward[h0]).get(j0)]
                best = [(h, a, *forward[h][0]) for h, a in entries if forward[h]]
                for mode in ("nearest", "total"):
                    result = app.trace.trace(reader, study, model.Rule(priority=mode), code,
                                             study.homes[h0][0], study.ends[j0][0],
                                             avoid=removed, reconsider=bool(removed))
                    active = result["after"] if removed else result["intact"]
                    self.assertEqual([leg and leg["metres"] for leg in active["legs"]], fixed)
                    if removed:
                        choices = sorted(best, key=lambda p: p[1]+p[3]) if mode == "total" else best
                        rows = result["alternatives"]["best_by_first"]
                        self.assertEqual([(r["home"], r["first_m"], r["end"], r["second_m"]) for r in rows],
                                         [(study.homes[h][0], a, study.ends[j][0], b) for h, a, j, b in choices])
                        self.assertEqual(result["alternatives"]["selected"], rows[0] if rows else None)
                LOG.events.append(dict(step="Independent raw way exclusions and all replacements",
                                       expected=fixed, observed=[leg and leg["metres"] for leg in active["legs"]],
                                       origin=code, excluded=list(removed), vertices=int(raw.shape[0]),
                                       directed_arcs=int(raw.nnz), feasible_pairs=len(options), first_stops=len(best)))
                print(f"{code} omit {removed} · {fixed} · {len(options)} pairs, {len(best)} first stops", flush=True)

    return unittest.defaultTestLoader.loadTestsFromTestCase(ClosureTests)


def district(folder, graph_pin, atlas, atlas_pin, projection, pin):
    """Check every in-range leg for both DC center scales and every reachable funeral listing."""
    import numpy as np
    from scipy.sparse.csgraph import dijkstra
    import test_us_road_graph as reference
    import us_road_routes as rr
    import us_journey_model as model

    class DistrictTests(unittest.TestCase):
        def test_every_dc_journey_without_contraction(self):
            data = app.roads._read(atlas, atlas_pin)
            payload = app._layers(data)
            self.assertEqual(app.site.digest(app.site.encoded(payload)), app.LAYERS)
            _, tables = app._projection(projection, pin, payload)
            homes, ends = (app.net._unpack(payload[k]) for k in ("homes", "ends"))
            # A qualifying two-leg journey travels at most 45 mi (72.43 km).
            # At DC latitudes both margins exceed 77 km. Include another
            # margin for the approach search and whole intersecting polylines.
            origins = []
            for level in app.lab.LEVELS:
                rule = model.Rule(area="DC", level=level)
                study = app._study(payload, tables, rule)
                for i, _, _ in study.scope(rule):
                    origins.append((study.points[i], study.offset+i, study.alternates.get(i, (study.offset+i,))[0]))
            self.assertEqual(sum(p[1] for p, _, _ in origins), 2*689545)
            lat, lon = zip(*(p[2:] for p, _, _ in origins), strict=True)
            s, n, w, e = min(lat)-.7, max(lat)+.7, min(lon)-1.1, max(lon)+1.1
            self.assertTrue(38 < s < n < 40 and -79 < w < e < -75)
            index = app.graph.manifest(folder, graph_pin)
            box = s-.015, n+.015, w-.025, e+.025
            parts = [reference._border_parts(group, box) for group in app.graph._shards(folder, index)]
            roads = {k: np.concatenate([p[k] for p in parts]) for k in parts[0]}
            coords = [p[2:] for p, _, _ in origins]
            positions = {}
            for stage, rows in (("first.bin", homes), ("second.bin", ends)):
                positions[stage] = {}
                for k, row in enumerate(rows):
                    y, x = row[model.COORDS]
                    if s <= y <= n and w <= x <= e:
                        positions[stage][k] = len(coords)
                        coords.append((y, x))
            lengths, snaps = rr.connect(roads, coords, batch=200_000)
            mask = np.where(roads["classes"] == app.graph.LOCAL.index("service"), app.graph.BOTH, 7)
            _, alternate = rr.connect(dict(roads, flags=roads["flags"] & mask), coords[:len(origins)], batch=300_000)
            both = rr.Snaps(*(np.concatenate((getattr(snaps, k), getattr(alternate, k)))
                              for k in ("segment", "along", "gap")))
            raw, nodes = reference._directed_edges(roads, lengths, both)
            print(f"Checking {len(origins):,} DC centers on {raw.shape[0]:,} uncontracted vertices", flush=True)
            totals = {"first.bin": 0, "second.bin": 0}
            reaches = set()

            def confirm(at, key, row, miles):
                limit = int(app.net.MILE_METRES*miles)
                reference_pairs = []
                if nodes[at] is not None:
                    distances = dijkstra(raw, directed=True, indices=nodes[at], limit=(limit+1)*rr.UNIT)
                    for k, target in positions[key].items():
                        if nodes[target] is not None and np.isfinite(distances[nodes[target]]):
                            cost = int(both.gap[at]+distances[nodes[target]]+both.gap[target])
                            m = (cost+rr.UNIT//2)//rr.UNIT
                            if m <= limit:
                                reference_pairs.append((cost, k, m))
                pairs = [(k, m) for _, k, m in sorted(reference_pairs)]
                self.assertEqual(pairs, list(tables[key].choices(row, limit)), (key, row))
                totals[key] += len(pairs)
                if key == "first.bin":
                    reaches.update(k for k, _ in pairs)

            for i, (_, normal, alternate) in enumerate(origins):
                confirm(i, "first.bin", normal, app.FIRST)
                confirm(len(coords)+i, "first.bin", alternate, app.FIRST)
            self.assertTrue(any(homes[k][model.STATE] != "DC" for k in reaches))
            for h in sorted(reaches):
                confirm(positions["first.bin"][h], "second.bin", h, app.SECOND)
            self.assertGreater(totals["first.bin"], 4*len(origins))
            self.assertGreater(totals["second.bin"], 2*len(reaches))
            LOG.events.append(dict(step="Every ordered in-range DC leg versus raw forward searches",
                                   expected=True, observed=True, centers=len(origins), entries=2*len(origins),
                                   providers=len(reaches), pairs=totals, vertices=int(raw.shape[0]), directed_arcs=int(raw.nnz)))

    return unittest.defaultTestLoader.loadTestsFromTestCase(DistrictTests)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TableTests)
    if len(sys.argv) == 1:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    if len(sys.argv) == 8 and sys.argv[1] == "--dc":
        folder, graph_pin, atlas, atlas_pin, projection, pin = sys.argv[2:]
        suite.addTests(district(Path(folder), graph_pin, Path(atlas), atlas_pin, Path(projection), pin))
        sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-journey-dc.jsonl",
                               graph=graph_pin, atlas=atlas_pin, projection=pin))
    if len(sys.argv) == 6 and sys.argv[1] == "--closures":
        folder, graph_pin, atlas, atlas_pin = sys.argv[2:]
        suite.addTests(closures(Path(folder), graph_pin, Path(atlas), atlas_pin))
        sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-journey-closures.jsonl",
                               graph=graph_pin, atlas=atlas_pin))
    if sys.argv[1:] != ["--spatial"]:
        sys.exit(__doc__)
    suite.addTests(spatial())
    sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-journey-routes.jsonl",
                           graph=app.graph.CAPTURE, roads=app.roads.CAPTURE))
