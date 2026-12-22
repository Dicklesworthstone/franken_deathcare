"""Exact-cost closure screens, directed block lookup and an independent full graph audit."""
import gzip
from io import BytesIO
from itertools import combinations
from pathlib import Path
from struct import pack
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journey_trace as roads
import test_us_journeys as fixtures
import us_journey_trace as trace
import us_journey_ways as ways
from us_sites import digest, encoded


def open_small(n, arcs, links, counts):
    data, info = roads.encoded_graph(n, arcs, links, counts)
    reader = trace.Reader(BytesIO(data), info)
    raw = ways.build(reader)
    return reader, ways.decode(ways.encode(raw), ways.metadata(raw), digest(raw), info)


def all_pairs(n, arcs, links, forbidden, limit):
    """Full Floyd-Warshall reference. Include both approach costs, sort before rounding."""
    infinity = 1 << 60
    d = [[0 if u == v else infinity for v in range(n)] for u in range(n)]
    for u, v, cost, way, _ in arcs:
        if way not in forbidden:
            d[u][v] = min(d[u][v], cost)
    for k in range(n):
        for u in range(n):
            for v in range(n):
                d[u][v] = min(d[u][v], d[u][k]+d[k][v])
    rows = {}
    for i, (u, a) in enumerate(links):
        ranked = sorted((a+d[u][v]+b, j) for j, (v, b) in enumerate(links))
        rows[i] = [(j, (cost+500000)//1000000) for cost, j in ranked if cost < limit*1000000+500000]
    return rows


class DirectoryInputs(unittest.TestCase):
    def test_ranges_and_lengths(self):
        d = ways.Directory([0, 2], [0, 1], [0, 1, 2], [1, 0])
        self.assertEqual(d.candidates(1023), [0, 1])
        self.assertFalse(d.candidates(1024))
        self.assertEqual(d.forward(1), [0])
        for bad in (0, -1, True, 1.5, 2**32):
            with self.assertRaises(ValueError):
                d.candidates(bad)
        for bad in (-1, 2):
            with self.assertRaises(ValueError):
                d.forward(bad)
        with self.assertRaisesRegex(ValueError, "span lengths"):
            ways.describe({7: [(0, 1, 10, 0, 0), (1, 0, 11, 0, 0)]})


def spatial_tests():
    class Remeasure(unittest.TestCase):
        def test_every_subset_of_ways_and_metre_boundary(self):
            u = trace.UNIT
            arcs = [(0, 1, 10*u, 1, 1), (1, 2, 2*u+1, 2, 2), (0, 2, 14*u+2, 3, 3),
                    (2, 0, 11*u, 4, 4), (0, 3, 14*u+1, 3, 5), (3, 1, 0, 4, 6),
                    (3, 4, 30*u+499999, 5, 7), (4, 1, 6000*u+500000, 6, 8),
                    (0, 1, 10*u+5, 4, 9), (4, 5, u, 1, 10), (5, 4, u, 1, -10)]
            links = [(i, 0) for i in range(6)]+[(0, 2), (4, 1), (4, 0)]
            reader, index = open_small(6, arcs, links, [len(links), 0, 0])
            self.assertEqual(ways.describe(ways.locate(reader, index, (1,)))[0]["length_um"], 11*u)
            ties = 0
            for limit in (30, 6001):
                rows = all_pairs(6, arcs, links, (), limit)
                self.assertEqual((7, 31) in rows[3], limit == 6001)
                self.assertIn((4, 30), rows[3])
                for k in range(1, 7):
                    for cut in combinations(range(1, 7), k):
                        closure = ways.Closures(reader, index, cut, limit)
                        changes, report = closure.remeasure(rows, 0, limit)
                        after = all_pairs(6, arcs, links, cut, limit)
                        self.assertEqual(changes, {i: v for i, v in after.items() if v != rows[i]}, cut)
                        self.assertTrue(all(closure.upstream(i, limit) for i in changes))
                        self.assertEqual(report["changed_rows"], len(changes))
                        ties += report["ties"]
            self.assertGreater(ties, 0)
            with self.assertRaises(ValueError):
                closure.upstream(-1, 1)

        def test_parallel_paths_change_rank_inside_one_metre(self):
            u = trace.UNIT
            arcs = [(0, 1, u, 5, 1), (0, 1, u+2, 6, 2), (0, 2, u+1, 6, 3),
                    (0, 3, u+2, 6, 4), (0, 4, 2*u, 5, 5)]
            r, index = open_small(5, arcs, [(i, 0) for i in range(5)], [1, 4, 0])
            c = ways.Closures(r, index, (5,), 2)
            got, audit = c.remeasure({0: [(0, 1), (1, 1), (2, 1), (3, 2)]}, 1, 2)
            self.assertEqual(audit, dict(possible=2, ties=2, changed_rows=1))
            self.assertEqual(got, {0: [(1, 1), (0, 1), (2, 1)]})

        def test_disconnected_way_and_directed_cross_block(self):
            k = trace.STEP
            meta = dict(vertices=k+3, links=[2, 1, 0], directed_arcs=4)
            text = encoded(meta)
            header = trace.MAGIC+pack("<I", len(text))+text+b"\0"*(-len(text)%4)+pack("<6I", 0, 0, k+1, 0, k, 0)
            start = pack("<II", k, 1)+pack("<3I", 0, 0, 1)+pack("<I", 1)*(k-2)+b"\0"*(8*k)
            stop = pack("<6I", 3, 3, 0, 2, 2, 3)+b"\0"*24
            a = start+pack("<7I", 0, 1, 0, 42, 0, 0, 0)
            b = stop+pack("<19I", 1, 2, 0, 43, 1, 0, 0, 9, 0, 2050, 2, 0, k+1, 5, 0, 42, 3, 0, 0)
            blocks = [gzip.compress(v, mtime=0) for v in (a, b)]
            data = header+b"".join(blocks)
            info = dict(meta=meta, bytes=len(data), header=[len(header), digest(header)],
                        blocks=[[len(v), len(raw), digest(v)] for v, raw in zip(blocks, (a, b), strict=True)])
            r = trace.Reader(BytesIO(data), info)
            raw = ways.build(r)
            index = ways.decode(ways.encode(raw), ways.metadata(raw), digest(raw), info)
            self.assertEqual(list(index.forward(0)), [0, 1])
            self.assertEqual(list(index.forward(1)), [1])
            self.assertEqual(list(index.candidates(42)), [0, 1])
            self.assertEqual(list(index.candidates(2050)), [1])
            self.assertEqual(list(index.candidates(1024)), [])
            c = ways.Closures(r, index, (42,), 1)
            self.assertEqual(c.roads[0]["arcs"], 2)
            self.assertEqual(c._measure({(0, 2), (0, 1)}, 1), {(0, 2): 9, (0, 1): None})
            self.assertEqual(c._measure({(1, 2), (0, 2)}, 1), {(1, 2): None, (0, 2): 9})
            self.assertEqual(c.down, {1: 0, k+2: 0, k: 2})
            self.assertEqual(c.up, {0: 1, k+1: 5})

        def test_corrupted_directory_and_ambiguous_exclusions(self):
            data, info = roads.network()
            r = trace.Reader(BytesIO(data), info)
            raw = ways.build(r)
            self.assertEqual(raw, ways.build(r))
            meta = ways.metadata(raw)
            key = digest(raw)
            code = ways.encode(raw)
            self.assertEqual(code, ways.encode(raw))
            index = ways.decode(code, meta, key, info)
            for bad in ([], [10, 10], [10, 99], [True], [0], [2**32], [55]):
                with self.assertRaises(ValueError):
                    ways.locate(r, index, bad)
            other = dict(info, meta=dict(info["meta"], directed_arcs=888))
            for args in ((code, meta, "0"*64, info), (code, dict(meta, links=53), key, info),
                         (code, meta, key, other), (ways.encode(raw[:-1]), meta, key, info)):
                with self.assertRaises(ValueError):
                    ways.decode(*args)
            for cut in (raw[:32]+pack("<I", 1)+raw[36:], raw[:-2]+b"\xff\xff", raw[:-1]):
                with self.assertRaises(ValueError):
                    ways.decode(ways.encode(cut), ways.metadata(cut), digest(cut), info)

    return unittest.defaultTestLoader.loadTestsFromTestCase(Remeasure)


def national(folder, pin, log):
    import numpy as np
    import us_journeys as app

    class NationalDirectory(unittest.TestCase):
        def test_invert_both_tables_and_compare_every_directed_arc(self):
            _, _, provenance, info, d = app._read_all(folder, pin)
            counts = provenance["way_index"]
            with trace.open_graph(folder/trace.FILE, info) as reader:
                self.assertEqual(digest(ways.build(reader)), ways.PIN)
                # Invert the tables by head block. Neither production lookup nor
                # its output ordering is used to form the reference from arcs.
                def invert(ptr, heads):
                    keys = np.repeat(np.arange(len(ptr)-1, dtype=np.uint32), np.diff(ptr).astype("i8"))
                    order = np.argsort(heads, kind="stable")
                    return np.cumsum(np.r_[0, np.bincount(heads, minlength=len(info["blocks"]))]), keys[order]

                a, buckets = invert(d.offsets, d.values)
                b, tails = invert(d.outgoing, d.heads)
                arcs = 0
                for k in range(len(info["blocks"])):
                    block = reader.block(k*trace.STEP)
                    records = np.frombuffer(block.edges, dtype="<u4")[:-1].reshape(-1, 6)
                    np.testing.assert_array_equal(buckets[a[k]:a[k+1]], np.unique(records[:, 3]//1024))
                    np.testing.assert_array_equal(tails[b[k]:b[k+1]], np.unique(records[:, 0]//8192))
                    arcs += len(records)
                observed = dict(arcs=arcs, blocks=len(a)-1, buckets=len(d.offsets)-1,
                                candidates=len(buckets), links=len(tails))
                self.assertEqual(observed, {k: counts[k] for k in observed})
                expected = dict(arcs=88130318, blocks=4510, buckets=1558424, candidates=5329271, links=33639)
                log.events.append(dict(step="Every way bucket and forward incidence", observed=observed, expected=expected))
                self.assertEqual(observed, expected)

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalDirectory)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(DirectoryInputs)
    if len(sys.argv) == 1:
        unittest.main(verbosity=2)
    suite.addTests(spatial_tests())
    if sys.argv[1:] == ["--spatial"]:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    if len(sys.argv) != 4 or sys.argv[1] != "--national":
        sys.exit("Run with no arguments, --spatial or --national ATLAS PIN")
    runner = fixtures.CommandLog(HERE/"us_journey_ways.py")
    suite.addTests(national(Path(sys.argv[2]), sys.argv[3], runner))
    sys.exit(runner.run_suite(suite, HERE.parent/"target/test-logs/us-journey-ways.jsonl",
                              index_sha256=sys.argv[3], directory=ways.PIN))
