"""Falsify the road impact calculation with explicit pairs and original, uncontracted road geometry."""
from collections import Counter, defaultdict
from itertools import product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as fixtures
import test_us_journey_ways as networks
import us_journey_impact as impact
import us_journey_model as model
import us_journeys as app

H, E = model.HOME, model.END
LEWERS = "ov:8d48a802-d74a-4c2e-a385-9c8ad40c93a2"


def enumerate_pairs(entries, transfers, off, limit, total):
    pairs = [(h, a, j, b) for h, a in entries if h not in off[H]
             for j, b in transfers.get(h, ()) if j not in off[E] and a+b <= limit]
    if total:
        pairs.sort(key=lambda p: p[1]+p[3])
    return pairs


def choice(pairs):
    first, end = {p[0] for p in pairs}, {p[2] for p in pairs}
    return impact.Choice(len(pairs), len(first), pairs[0] if pairs else None, len(end) == 1)


class ImpactInputs(unittest.TestCase):
    def test_every_two_by_three_screen_and_two_priorities(self):
        for mask in range(64):
            # Onward distances are in sorted order within each first stop.
            rows = {h: [(j, b) for j, b in row if mask & (1 << (h*3+j))]
                    for h, row in enumerate(([(1, 4), (2, 7), (0, 7)], [(2, 1), (0, 2), (1, 6)]))}
            for first, end in product(fixtures._all_sets(range(2)), fixtures._all_sets(range(3))):
                off = {H: first, E: end}
                prepared = impact._prepare(rows, off)
                for total, budget in product((True, False), (5, 7, 9, 12)):
                    entries = [(0, 2), (1, 3)]
                    pairs = enumerate_pairs(entries, rows, off, budget, total)
                    self.assertEqual(impact._choose(entries, prepared, budget, total), choice(pairs))

    def test_fail_closed_on_inconsistent_accounts_and_missing_witness(self):
        empty = choice([])
        ok = choice([(0, 4, 1, 8)])
        for cases in ((empty, ok, ok, ok), (ok, ok, empty, empty)):
            with self.assertRaises(ValueError):
                impact._delta(cases, 2, None)
        with self.assertRaises(ValueError):
            impact._consequence(ok.selected, (0, 3, 1, 9))
        totals = dict.fromkeys(impact.STAT, 0)
        for field in ("lost", "joint_only", "detour", "combined_single", "newly_exposed", "one_left"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                impact._account(dict(totals) | {field: 1})

    def test_two_reroutes_can_exhaust_the_joint_budget(self):
        a = [(0, 4)]
        b = [(0, 6)]
        old = impact._prepare({0: [(1, 4)]})
        new = impact._prepare({0: [(1, 6)]})
        for f, t, effect in (([], new, "first_only"), (b, {}, "second_only"),
                             ([], {}, "either_leg"), (b, new, "both_legs")):
            self.assertEqual(impact._leg_effect(a, f, old, t, 10), effect)


def spatial_tests():
    class ImpactNetwork(unittest.TestCase):
        def test_all_way_subsets_against_full_four_world_joins(self):
            s = fixtures._study()
            u = app.trace.UNIT
            arcs = [(0, 4, 60, 1), (0, 4, 140, 2), (1, 5, 80, 1), (1, 4, 150, 5),
                    (0, 5, 120, 4), (0, 6, 120, 2), (2, 4, 60, 5), (3, 5, 52, 4),
                    (4, 7, 60, 1), (4, 8, 90, 3), (5, 9, 90, 1), (5, 7, 100, 4),
                    (6, 9, 160, 2), (6, 7, 50, 4), (4, 7, 150, 5), (5, 8, 140, 5)]
            arcs = [(a, b, c*u, way, i+1) for i, (a, b, c, way) in enumerate(arcs)]
            links = [(i, i+1) for i in (0, 1, 10, 2, 3, 4, 5, 6, 7, 8, 9)]
            r, d = networks.open_small(11, arcs, links, [5, 3, 3])

            def matrices(avoid):
                legs = networks.all_pairs(11, arcs, links, avoid, 500)
                first = [[(h-5, m) for h, m in legs[i] if 5 <= h < 8] for i in range(5)]
                second = [[(j-8, m) for j, m in legs[h] if j >= 8] for h in range(5, 8)]
                return first, second

            old = matrices(set())
            s.first, s.second = map(fixtures._table, old)
            for avoid in fixtures._all_sets(range(1, 6)):
                if not avoid:
                    continue
                live = matrices(avoid)
                for base in (dict(), dict(entry="no-service", remove=("h1",), start="ov_extended"),
                             dict(cap=250, local=True, remove=("e0",)), dict(day="2025-01-04", stages="homes"),
                             dict(day="2025-01-04", withhold_unknown=True, stages="ends"),
                             dict(drop_county="24031", remove=("e0",)), dict(budget=.12)):
                    for priority in ("nearest", "total"):
                        rule = model.Rule(**base, priority=priority)
                        selected, off, _ = model._scenario(s, rule)
                        origin = s.points[0][0]
                        result = impact.analyze(r, d, s, rule, sorted(avoid), origin)
                        cases = {row["code"]: row for row in result["changed_centers"]}
                        totals = Counter()
                        for i, _, state in s.scope(rule):
                            code, n = s.points[i][:2]
                            values = []
                            for data, removed in product((old, live), ({H: set(), E: set()}, off)):
                                seen = s.entry(i, rule)[0]
                                entries = [(h, m) for h, m in data[0][seen] if h in selected[H]
                                           and s.homes[h][6][0] <= rule.cap*1000
                                           and (not rule.local or s.homes[h][2] == state)]
                                onward = {h: [(j, m) for j, m in row if j in selected[E] and
                                              (not rule.local or s.homes[h][2] == s.ends[j][2])]
                                          for h, row in enumerate(data[1])}
                                paths = enumerate_pairs(entries, onward, removed, rule.limits[2], priority == "total")
                                case = impact.CASES[len(values)]
                                totals[case] += n*bool(paths)
                                totals[case+"_pairs"] += len(paths)
                                v = choice(paths)
                                totals[case+"_single"] += n*v.single
                                values.append(v)
                                for detail in (cases.get(code), result["origin"] if code == origin else None):
                                    if detail:
                                        self.assertEqual(detail[case]["selected"], model._path(s, v.selected))
                                        self.assertEqual(detail[case]["pairs"], v.pairs)
                                        self.assertEqual(detail[case]["first_stops"], v.first)
                                        self.assertEqual(detail[case]["single"], v.single)
                            self.assertEqual(code in cases, values[:2] != values[2:])
                        self.assertEqual(totals, {k: result["totals"][k] for k in totals})
            for rule, excluded, code in ((model.Rule(), [], None), (model.Rule(), [1, 1], None),
                                         (model.Rule(), [999], None), (model.Rule(area="CT"), [1], origin)):
                with self.assertRaises(ValueError):
                    impact.analyze(r, d, s, rule, excluded, code)

    return unittest.defaultTestLoader.loadTestsFromTestCase(ImpactNetwork)



def raw_changes(folder, index, s, removed, center, radius):
    """Independently solve every leg that could have used the specified ways in these two regions.

    Verify the entire geometry of each selected way fits the stated radius. An affected origin
    must then be inside radius + leg limit. Its entire alternative trip, and all candidates,
    must be inside radius + twice that limit. Keep another kilometre for approach search.
    Treat each leg separately. In particular, a changed transfer can affect origins far away.
    """
    import numpy as np
    from scipy.sparse.csgraph import dijkstra
    import test_us_road_graph as reference
    import us_road_routes as rr

    first, second, _ = model.Rule().limits
    y, x = center
    # Even at 41 degrees the margins here exceed 97 km. The larger required
    # radius is 12 km + 2*40.234 km + 1 km for finding the same approaches.
    model.require(25 < y < 40 and -90 < x < -80 and radius+2*(second+1)+1000 < 97000,
                  "original road verification window too small")
    box = y-.9, y+.9, x-1.2, x+1.2
    parts = []
    covered = set()
    for group in app.graph._shards(folder, index):
        parts.append(reference._border_parts(group, box))
        ends = np.cumsum(group["sizes"], dtype="i8")
        for k in np.flatnonzero(np.isin(group["ways"], removed)):
            covered.add(int(group["ways"][k]))
            nodes = range(ends[k]-group["sizes"][k], ends[k])
            coords = [(group["lat"][i]/rr.SCALE, group["lon"][i]/rr.SCALE) for i in nodes]
            for a, b in zip(coords[:-1], coords[1:], strict=True):
                model.require(model.radius(center, a)+model.radius(a, b) < radius-10,
                              "closure outside the tested radius")
    model.require(covered == set(removed), "missing raw way")
    road = {k: np.concatenate([part[k] for part in parts]) for k in parts[0]}
    coords = []

    def add(rows, bound):
        positions = {}
        for key, point in rows:
            if model.radius(center, point) <= bound+radius+10:
                positions[key] = len(coords)
                coords.append(point)
        return positions

    origins = add(((i+s.offset, p[2:]) for i, p in enumerate(s.points)), first)
    homes = add(((h, row[4]) for h, row in enumerate(s.homes) if row[5] & 1), second)
    stops = add(((j, row[4]) for j, row in enumerate(s.ends) if row[5] & 1), second*2)
    lengths, snaps = rr.connect(road, coords, batch=200_000)
    print(f"Original roads {removed} · {len(origins)} centers, {len(homes)} first, {len(stops)} second", flush=True)

    def routes(cut):
        flags = np.where(np.isin(road["ways"], cut), 0, road["flags"])
        raw, nodes = reference._directed_edges(dict(road, flags=flags), lengths, snaps)
        reverse = raw.T.tocsr()
        print(f"  Omit {cut} · {raw.shape[0]:,} original vertices, {raw.nnz:,} arcs", flush=True)
        incoming = {i: [] for i in origins}
        onward = {i: [] for i in homes}

        def distances(source, targets, network, limit):
            row = dijkstra(network, directed=True, indices=nodes[source], limit=(limit+1)*rr.UNIT)
            for key, stop in targets.items():
                if nodes[stop] is not None and np.isfinite(row[nodes[stop]]):
                    um = int(snaps.gap[source]+row[nodes[stop]]+snaps.gap[stop])
                    m = (um+500000)//1000000
                    if m <= limit:
                        yield key, um, m

        for h, start in homes.items():
            if nodes[start] is not None:
                for origin, d, m in distances(start, origins, reverse, first):
                    incoming[origin].append((d, h, m))
                for j, d, m in distances(start, stops, raw, second):
                    onward[h].append((d, j, m))
        return [{k: [(t, m) for _, t, m in sorted(row)] for k, row in group.items()}
                for group in (incoming, onward)]

    intact = routes(())
    updated = routes(removed)
    changes, checks = [], []
    for base, closed, table, targets, bound in zip(intact, updated, (s.first, s.second),
                                                   (s.homes, s.ends), (first, second), strict=True):
        for key, row in base.items():
            existing = [(k, m) for k, m in table.choices(key, bound) if targets[k][5] & 1]
            model.require(row == existing, f"original distances differ at {key}")
        changes.append({i: row for i, row in closed.items() if row != base[i]})
        checks.append(dict(rows=len(base), baseline=sum(map(len, base.values())),
                           after=sum(map(len, closed.values())), changed=len(changes[-1])))
    return changes, checks


REGIONS = (((10978146,), (27.71265, -82.355), 2000),
           ((542874375, 702324593), (39.298, -84.265), 12000))




def capacity_oracle(case, baseline, fixed, displaced, curve):
    """One nonnegative variable per full (origin, first stop, second stop) alternative.
    Use a direct linear program, without demand groups, split vertices or a network-flow library.
    Confirm an integral feasible solution as well as the optimum at every tested allowance.
    """
    import numpy as np
    from scipy.optimize import linprog
    from scipy.sparse import csc_array

    reach = sum(n for n, trips in displaced if trips)
    case.assertEqual(reach, curve["totals"]["reachable"])
    case.assertEqual(sum(n for n, _ in displaced), curve["totals"]["displaced"])
    constraints = {}
    rhs = {}
    columns = []
    for i, (n, trips) in enumerate(displaced):
        for h, _, j, _ in trips:
            rhs["center", i] = n
            labels = [("center", i), (H, h), (E, j)]
            columns.extend(constraints.setdefault(label, len(constraints)) for label in labels)
    size = len(columns)//3
    case.assertGreater(size, 0)
    matrix = csc_array((np.ones(len(columns)), np.array(columns, dtype="i4"),
                        np.arange(0, len(columns)+1, 3, dtype="i4")), shape=(len(constraints), size))
    case.assertTrue(fixed <= baseline)
    # Some possible destinations have zero intact assignments. They only
    # receive the fixed reserve and cannot grow from an empty baseline.
    available = baseline-fixed

    def optimum(pct):
        caps = [rhs[k] if k in rhs else available[k]+baseline[k]*pct//100+curve["reserve"] for k in constraints]
        solution = linprog(-np.ones(size), A_ub=matrix, b_ub=caps, method="highs-ds")
        case.assertTrue(solution.success)
        amounts = np.rint(solution.x).astype("i8")
        case.assertTrue((amounts >= 0).all() and (matrix @ amounts <= caps).all())
        case.assertAlmostEqual(-solution.fun, int(amounts.sum()), places=6)
        return int(amounts.sum())

    expected = {row["growth_pct"]: row["recovered"] for row in curve["scenarios"]}
    threshold = curve["threshold"]
    if threshold["growth_pct"] is not None:
        expected[threshold["growth_pct"]] = reach
    prior = threshold["last_insufficient"]
    if prior is not None:
        expected[prior["growth_pct"]] = reach-prior["shortfall"]
        case.assertLess(expected[prior["growth_pct"]], reach)
        case.assertEqual(prior["growth_pct"]+1, threshold["growth_pct"] or 501)
    case.assertEqual({pct: optimum(pct) for pct in expected}, expected)
    return dict(variables=size, constraints=len(constraints), checked=len(expected),
                threshold=threshold["growth_pct"], recovered_at_25=expected[25])


def population(case, s, changes, report, unavailable, curve):
    """Start from complete pairs, then filter by ID. Count each origin once.
    This reference applies to the default screens, priorities and distances.
    """
    first, second = changes
    prior = {h: [(j, b) for j, b in s.second.choices(h, 40233) if s.ends[j][5] & 1]
             for h, home in enumerate(s.homes) if home[5] & 1}
    now = prior | second
    counts = defaultdict(Counter)
    movement = defaultdict(Counter)
    reliance = defaultdict(Counter)
    affected = {}
    baseline, fixed, displaced = Counter(), Counter(), []

    def identity(pairs):
        return {p[0] for p in pairs}, {p[2] for p in pairs}

    for i, (code, n, *_) in enumerate(s.points):
        county = s.bridge.get(code, code[:5])
        c = counts[county]
        c["centers"] += 1
        c["residents"] += n
        k = i+s.offset
        incoming = [(h, m) for h, m in s.first.choices(k, 16093) if h in prior]
        closed = first.get(k, incoming)
        normal = [(h, a, j, b) for h, a in incoming for j, b in prior[h]]
        roads = [(h, a, j, b) for h, a in closed for j, b in now[h]]
        listed = [p for p in normal if p[0] not in unavailable]
        both = [p for p in roads if p[0] not in unavailable]
        if normal:
            home, _, end, _ = normal[0]
            baseline[H, home] += n
            baseline[E, end] += n
            if any(p[0] == home and p[2] == end for p in both):
                fixed[H, home] += n
                fixed[E, end] += n
            else:
                displaced.append((n, both))
        fields = {}
        for name, pairs in zip(impact.CASES, (normal, listed, roads, both), strict=True):
            starts, ends = identity(pairs)
            single = min(len(starts), len(ends)) == 1
            c[name] += n*bool(pairs)
            c[name+"_pairs"] += len(pairs)
            c[name+"_single"] += n*single
            fields[name] = dict(pairs=len(pairs), first_stops=len(starts), single=single, single_end=len(ends) == 1,
                                selected=model._path(s, pairs[0] if pairs else None))
        effect = "already_out"
        loss = leg = None
        exposed = False
        if normal and not both:
            loss = {(False, False): "either_alone", (False, True): "listings_only",
                    (True, False): "roads_only", (True, True): "joint_only"}[bool(listed), bool(roads)]
            c[loss] += n
        if listed:
            if len(both) < len(listed):
                c["fewer"] += n
            for group, pos, markers in ((H, 0, s.homes), (E, 2, s.ends)):
                old, new = {p[pos] for p in listed}, {p[pos] for p in both}
                marker = markers[listed[0][pos]][0]
                if not both or listed[0][pos] != both[0][pos]:
                    movement[group, marker]["left"] += n
                    if both:
                        movement[group, markers[both[0][pos]][0]]["arrived"] += n
                    else:
                        movement[group, marker]["lost"] += n
                if len(old) == 1:
                    reliance[group, marker]["before"] += n
                    if not both:
                        reliance[group, marker]["overlap"] += n
                if len(new) == 1:
                    key = group, markers[both[0][pos]][0]
                    reliance[key]["after"] += n
                    if len(old) > 1:
                        reliance[key]["joint_only"] += n
            if both:
                p, q = listed[0], both[0]
                effect = "unchanged" if p == q else "detour" if p[::2] == q[::2] else "switched"
                delta = q[1]+q[3]-p[1]-p[3]
                c["longer" if delta > 0 else "shorter" if delta < 0 else "equal"] += n
                c["extra_resident_m"] += max(0, delta)*n
                c["saved_resident_m"] += max(0, -delta)*n
                c["one_left"] += n*(len(both) == 1 and len(listed) > 1)
                exposed = fields["combined"]["single"] and not fields["listings"]["single"]
                c["newly_exposed"] += n*exposed
            else:
                effect = "lost"
                a = any(h not in unavailable and prior[h] for h, _ in closed)
                b = any(h not in unavailable and now[h] for h, _ in incoming)
                leg = {(True, True): "both_legs", (True, False): "second_only",
                       (False, True): "first_only", (False, False): "either_leg"}[a, b]
                c[leg] += n
            c[effect] += n
        if fields["intact"] != fields["roads"] or fields["listings"] != fields["combined"]:
            affected[code] = dict(fields, code=code, residents=n, county=county, effect=effect,
                                  road_stage=leg, loss=loss, newly_exposed=exposed)
    case.assertEqual(set(counts), set(report["counties"]))
    total = Counter()
    for county, c in counts.items():
        expected = {k: c[k] for k in impact.STAT}
        case.assertEqual(report["counties"][county], expected, county)
        total.update(expected)
    case.assertEqual(report["totals"], dict(total))
    case.assertEqual(len(affected), len(report["changed_centers"]))
    for row in report["changed_centers"]:
        case.assertEqual(row, affected.pop(row["code"]))
    for c in movement.values():
        c["net"] = c["arrived"]-c["left"]
    for name, ledger, keys in (("movements", movement, ("left", "lost", "arrived", "net")),
                               ("dependencies", {k: v for k, v in reliance.items() if v["overlap"] or v["joint_only"]},
                                ("before", "after", "overlap", "joint_only"))):
        got = {(g, row["id"]): [row[k] for k in keys] for g, rows in report[name].items() for row in rows}
        case.assertEqual(got, {key: [c[k] for k in keys] for key, c in ledger.items()})
    audited = capacity_oracle(case, baseline, fixed, displaced, curve)
    return dict(centers=total["centers"], pairs=total["intact_pairs"], counties=len(counts), capacity=audited,
                lost=total["lost"], joint_only=total["joint_only"], switched=total["switched"], detour=total["detour"])


def national(folder, pin, atlas, key, log):
    class NationalImpact(unittest.TestCase):
        def test_original_way_geometry_and_national_pairs(self):
            layers, tables, _, info, directory = app._read_all(atlas, key)
            s = app._study(layers, tables, model.Rule())
            index = app.graph.manifest(folder, pin)
            with app.trace.open_graph(atlas/app.trace.FILE, info) as reader:
                for removed, center, radius in REGIONS:
                    expected, checks = raw_changes(folder, index, s, removed, center, radius)
                    rule = model.Rule()
                    selected, off, _ = model._scenario(s, rule)
                    travel, _, _ = model._transfers(s, rule, selected, off)
                    cut = app.ways.Closures(reader, directory, removed, max(rule.limits[:2]))
                    new_in, new_out, audit = impact._patches(s, rule, list(s.scope(rule)), selected, travel, cut)
                    self.assertEqual(expected, [new_in, new_out])
                    log.events.append(dict(step="All possible affected ranks versus original directed geometry",
                                           observed=[audit[k]["changed_rows"] for k in ("first", "second")],
                                           expected=[row["changed"] for row in checks], raw=checks, exclusions=removed))
                    trials = [([], (0, 0, 41779, 433081), (111, 29, 14, 41779))] if removed == REGIONS[1][0] else [
                        ([], (4915, 0, 45403, 0), (44, 19, 37, 39360)),
                        ([LEWERS], (75143, 70228, 29631, 0), (12, 8, 19, 29631))]
                    for listings, (lost, joint, switched, detour), sizes in trials:
                        result = impact.analyze(reader, directory, s, model.Rule(remove=tuple(listings)), removed)
                        disabled = {i for i, r in enumerate(s.homes) if r[0] in listings}
                        self.assertEqual(len(disabled), len(listings))
                        curve = impact.recovery(reader, directory, s, model.Rule(remove=tuple(listings)), removed,
                                                [0, 10, 25, 50, 100], 0, None)
                        observed = population(self, s, expected, result, disabled, curve)
                        verified = dict(variables=sizes[0], constraints=sizes[1], checked=7,
                                        threshold=sizes[2], recovered_at_25=sizes[3])
                        target = dict(centers=238437, pairs=31195407, counties=3144, capacity=verified, lost=lost,
                                      joint_only=joint, switched=switched, detour=detour)
                        print(f"  Every pair and county · {observed}", flush=True)
                        log.events.append(dict(step="All pairs with original geometry substitutions",
                                               observed=observed, expected=target, exclusions=removed,
                                               extra_listing_losses=listings))
                        self.assertEqual(observed, target)

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalImpact)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(ImpactInputs)
    if len(sys.argv) == 1:
        unittest.main(verbosity=2)
    suite.addTests(spatial_tests())
    if sys.argv[1:] == ["--spatial"]:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    if len(sys.argv) != 6 or sys.argv[1] != "--national":
        sys.exit("Run with no arguments, --spatial or --national ROAD_GRAPH PIN ATLAS PIN")
    runner = fixtures.CommandLog(HERE/"us_journey_impact.py")
    graph, graph_pin, atlas, folder_pin = sys.argv[2:]
    suite.addTests(national(Path(graph), graph_pin, Path(atlas), folder_pin, runner))
    sys.exit(runner.run_suite(suite, HERE.parent/"target/test-logs/us-journey-impact.jsonl",
                              graph=graph_pin, index_sha256=folder_pin))
