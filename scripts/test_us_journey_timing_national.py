"""Replay real dated journeys from a pinned owner-local atlas. See US_ATLAS.md for commands."""
from collections import Counter, defaultdict
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/"planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_journeys as app
import us_journey_slots as slots
import us_journey_timing as timing
from us_journey_model import Rule, site

LOG = CommandLog(HERE/"us_journeys.py")
WINTER = "2025-01-23"
START = "2025-01-21"
PIERCE = "550939603003"
HILLSBOROUGH = "120570141192"
LEWERS = "ov:8d48a802-d74a-4c2e-a385-9c8ad40c93a2"


class Independent:
    """Solve the default inventory from raw ordered CSR rows and observed daily highs.

    This check uses neither the journey eligibility and date-mask helpers nor the booking
    or max-flow code. Both legs fit the combined limit for this particular screen.
    """

    def __init__(self, study):
        import numpy as np
        self.np = np
        self.s = study
        self.mass = np.array([p[1] for p in study.points], np.int64)
        self.counties = [study.bridge.get(p[0], p[0][:5]) for p in study.points]

        def eligible(sites):
            return np.array([bool(s[5] & 1 and s[6] and s[6][0] <= 1_000_000) for s in sites])

        def links(matrix, size, miles, source, target, offset=0):
            ptr = np.asarray(matrix.ptr[offset:offset+size+1], dtype=np.int64)
            data = slice(ptr[0], ptr[-1])
            ptr -= ptr[0]
            ids = np.asarray(matrix.targets[data])
            keep = (np.asarray(matrix.metres[data]) <= int(miles*1609.344)) & target[ids]
            keep &= np.repeat(source, np.diff(ptr))
            offsets = np.empty(len(keep)+1, dtype=np.int32)
            offsets[0] = 0
            np.cumsum(keep, out=offsets[1:])
            return offsets[ptr], ids[keep]

        self.second = links(study.second, len(study.homes), 25, eligible(study.homes), eligible(study.ends))
        origins = np.array([bool(v and v[0] <= 1_000_000) for v in study.links])
        self.first = links(study.first, len(study.points), 10, origins, np.diff(self.second[0]) > 0, study.offset)
        self.covered = np.diff(self.first[0]) > 0
        self.h = np.full(len(study.points), -1, np.int32)
        self.j = self.h.copy()
        self.h[self.covered] = self.first[1][self.first[0][:-1][self.covered]]
        self.j[self.covered] = self.second[1][self.second[0][self.h[self.covered]]]
        # Add a wholly unmeasured station for unlinked sites. Before Jan 3 the
        # missing prior days prevent a known cold spell but a warm day can rule it out.
        values = np.array([s[-1] for s in study.stations["TMAX"]]+[[None]*365], dtype=np.float32)
        data = np.pad(values, ((0, 0), (2, 0)), constant_values=np.nan)
        windows = np.lib.stride_tricks.sliding_window_view(data, 3, axis=1)
        self.availability = (~np.all(windows <= 0, axis=2), np.any(windows > 0, axis=2))
        self.stations = [np.array([s[7][0] if s[7][0] is not None else -1 for s in sites])
                         for sites in (study.homes, study.ends)]

    def _union(self, graph, rows):
        """Logical OR across every direct neighbor. Empty rows remain empty."""
        np = self.np
        ptr, ids = graph
        valid = np.diff(ptr) > 0
        mask = np.zeros((len(valid), rows.shape[1]), dtype=np.uint8)
        mask[valid] = np.bitwise_or.reduceat(rows[ids], ptr[:-1][valid], axis=0)
        return np.unpackbits(mask, axis=1, count=365).view(np.bool_)

    def verify_calendar(self, test, result):
        np = self.np
        length = 360
        population = self.mass
        test.assertEqual(int(population[self.covered].sum()), result["totals"]["covered"])
        # Enumerate exactly the four possible service gaps (0, 2, 3, 4) for each
        # policy. Pack only the calendar axis. The sparse OR covers every endpoint.
        def project(strict, gaps):
            flags = self.availability[strict]
            transfers = self._union(self.second, np.packbits(flags, axis=1)[self.stations[1]])
            first = flags[self.stations[0]]
            out = {}
            for gap in gaps:
                mask = first.copy()
                mask[:, :365-gap] &= transfers[:, gap:]
                if gap:
                    mask[:, -gap:] = False
                out[gap] = np.packbits(self._union(self.first, np.packbits(mask, axis=1)), axis=1)
            return out

        open_days = project(False, [0, 2, 3, 4])
        known_days = project(True, [2, 3, 4])
        values = np.zeros((len(timing.METRICS)+4, length), dtype=np.int64)
        ever = 0
        selected = defaultdict(Counter)
        totals = defaultdict(Counter)
        for start in range(0, len(population), 4096):
            sl = slice(start, start+4096)
            weights = population[sl]
            covered = self.covered[sl, None]

            def all_dates(table):
                return {gap: np.unpackbits(bits[sl], axis=1, count=365).view(np.bool_) for gap, bits in table.items()}

            def options(dates):
                return {(i, j): dates[2+j][:, i:i+length] for i in range(2) for j in range(3)}

            loose, certain = all_dates(open_days), all_dates(known_days)
            q, z = options(loose), options(certain)
            same = covered & ~loose[0][:, :length]
            fixed = covered & ~q[0, 0]
            first, second = q[1, 0], q[0, 1] | q[0, 2]
            lost = covered & ~np.logical_or.reduce(list(q.values()))
            known = covered & ~np.logical_or.reduce(list(z.values()))
            ever += int(weights[lost.any(axis=1)].sum())
            fields = dict(same_day_lost=same, scheduled_lost=fixed, reopened=same & ~fixed,
                          newly_lost=fixed & ~same, first_only=fixed & first & ~second,
                          second_only=fixed & second & ~first, either_alone=fixed & first & second,
                          both_required=fixed & ~first & ~second & ~lost, lost=lost, scheduled_open=fixed,
                          scheduled_known=covered & ~z[0, 0], lost_open=lost, lost_known=known,
                          unknown_sensitive=known & ~lost)
            remaining = covered.copy()
            delays = []
            for k in range(4):
                finish = np.logical_or.reduce([m for (a, b), m in q.items() if a+b == k])
                delays.append(remaining & finish)
                remaining = remaining & ~finish
            for i, mask in enumerate([*(fields[k] for k in timing.METRICS), *delays]):
                values[i] += weights @ mask
            for k in ("scheduled_lost", "lost", "lost_known"):
                flags = fields[k]
                for county, n, a, b in zip(self.counties[sl], weights, flags[:, 22], flags.sum(axis=1), strict=True):
                    selected[county][k] += int(n*a)
                    totals[county][k] += int(n*b)
        test.assertEqual(ever, result["totals"]["ever_lost"])
        test.assertEqual(len(result["days"]), length)
        for i, day in enumerate(result["days"]):
            test.assertEqual([day[k] for k in timing.METRICS]+day["delay"], values[:, i].tolist(), day["day"])
        test.assertEqual(selected.keys(), result["counties"].keys())
        for k, row in result["counties"].items():
            for name in selected[k]:
                test.assertEqual((row["selected"][name], row["resident_days"][name]), (selected[k][name], totals[k][name]))
        return [int(self.covered.sum()), len(selected), length, int(values.size)]

    def loads(self, test, seed, focus, national):
        """Cumulative county quotas, per-county date counters and original bookings."""
        np = self.np

        def mix(x):
            x = np.asarray(x, np.uint64) & 0xffffffff
            for shift, factor in ((16, 0x7feb352d), (15, 0x846ca68b)):
                x = ((x ^ (x >> shift))*factor) & 0xffffffff
            return x ^ (x >> 16)

        groups = defaultdict(list)
        for i, county in enumerate(self.counties):
            groups[county].append(i)
        weights = np.zeros_like(self.mass)
        arrivals = Counter()
        by_day = np.zeros((7, 2, 3), np.int64)
        for county, ids in groups.items():
            n = self.s.deaths[county][4]
            cumulative = self.mass[ids].cumsum()
            pop = int(cumulative[-1])
            base = int(mix(mix(int(county)) ^ seed))
            offset = int(mix(base ^ 0x68bc21eb))*pop//4294967296
            stops = (cumulative*n+offset)//pop
            test.assertEqual(int(stops[-1]), n)
            weights[ids] = np.diff(stops, prepend=0)
            if not national and not county.startswith(focus):
                continue
            days = (mix(np.arange(n, dtype=np.uint64)+base)*365) >> 32
            pos = np.flatnonzero((20 <= days) & (days < 27))
            for a, i in zip(days[pos], stops.searchsorted(pos, "right"), strict=True):
                arrivals[ids[i], int(a)] += 1
        first, second = Counter(), Counter()
        eligible = self.availability[0]
        h_ok = eligible[self.stations[0], 20:28]
        j_ok = eligible[self.stations[1], 22:32]
        displaced = []
        for (i, day), n in arrivals.items():
            part = self.counties[i].startswith(focus)
            d = day-20
            by_day[d, :1+part, 0] += n
            if not self.covered[i]:
                continue
            by_day[d, :1+part, 1] += n
            h, j = int(self.h[i]), int(self.j[i])
            if h_ok[h, d] and j_ok[j, d]:
                continue
            first[h, day] += n
            second[j, day+2] += n
            by_day[d, :1+part, 2] += n
            displaced.append((i, day, n, part))
        for preferred, room, salt in ((self.h, first, 0xba71a5), (self.j, second, 0x5eed27)):
            counts = np.bincount(preferred[self.covered], weights[self.covered]).astype(np.int64)
            bases = mix(np.arange(len(counts), dtype=np.uint64) ^ salt)*365 >> 32
            for k in np.flatnonzero(counts):
                # Distribute each unit directly, without computing the date's rank in the cycle.
                for t in range(int(counts[k])//4):
                    d = (int(bases[k])+64*t) % 365
                    if 20 <= d < 32:
                        room[int(k), d] += 1
        return by_day, displaced, first, second, h_ok, j_ok

    def verify_lp(self, test, result, national):
        """One variable per ungrouped arrival and complete pair of dated sites.

        Constraints are only the physical slot counts and arrivals. Solve for the
        maximum and then independently minimize/maximize the Pennsylvania share
        at that same total. No subproblem subtraction or residual graph is used.
        """
        from scipy.optimize import linprog
        from scipy.sparse import csc_matrix
        from scipy.sparse.csgraph import connected_components
        np = self.np
        by_day, displaced, first, second, h_ok, j_ok = self.loads(test, 1, "42", national)
        test.assertEqual(by_day.tolist(), [[[day[k][f] for f in ("arrivals", "covered", "displaced")]
                                            for k in ("pool", "area")] for day in result["days"]])

        def neighbors(graph, i):
            ptr, ids = graph
            return ids[ptr[i]:ptr[i+1]]

        def solve(v):
            ids, bounds, cols, share = {}, [], [], []
            reachable = inside = 0
            by_intake = {t: dict(day=timing.DATES[t], pool=0, area=0) for t in range(20, 27)}
            # For each arrival count each possible date pair once, regardless
            # of how many listings connect those dates. Keep the two populations
            # separate so an impossible regional timetable cannot borrow a path.
            eligible = Counter()
            with_room = 0

            def row(key, n):
                if key not in ids:
                    ids[key] = len(bounds)
                    bounds.append(n)
                return ids[key]

            for i, t, n, part in displaced:
                possible = False
                dates = set()
                for d in range(t, t+v["first_wait"]+1):
                    for h in neighbors(self.first, i):
                        if not h_ok[h, d-20]:
                            continue
                        a = first[int(h), d]
                        for e in range(d+2, d+3+v["second_wait"]):
                            for j in neighbors(self.second, h):
                                if not j_ok[j, e-22]:
                                    continue
                                possible = True
                                b = second[int(j), e]
                                if a and b:
                                    dates.add((d, e))
                                    cols.extend((row(("source", i, t), n), row(("first", h, d), a),
                                                 row(("second", j, e), b)))
                                    share.append(part)
                if possible:
                    reachable += n
                    inside += n*part
                    by_intake[t]["pool"] += n
                    by_intake[t]["area"] += n*part
                if dates:
                    with_room += n
                    for d, e in dates:
                        eligible[timing.DATES[t], timing.DATES[d], timing.DATES[e], part] += n
            test.assertEqual((reachable, inside), (v["reachable"], v["area"]["reachable"]))
            test.assertEqual(list(by_intake.values()), v["cohorts"])
            test.assertEqual(reachable-with_room, v["no_room_path"])
            test.assertEqual(with_room-v["recovered"], v["competition_loss"])
            for booking in v["timetable"]:
                key = booking["arrival"], booking["first"], booking["second"]
                test.assertLessEqual(booking["area"], eligible[*key, True], key)
                test.assertLessEqual(booking["recovered"]-booking["area"], eligible[*key, False], key)
            test.assertGreater(len(share), 0)
            area = np.array(share, dtype=float)
            limits = csc_matrix((np.ones(len(cols)), np.array(cols, dtype=np.int32),
                                 np.arange(0, len(cols)+1, 3, dtype=np.int32)), shape=(len(bounds), len(share)))

            def optimize(matrix, capacity, active, cost, target=None):
                # A large metro can have hundreds of thousands of interchangeable
                # full paths. Price *every* path against the dual, adding violated
                # columns until that dual bounds the entire unabridged problem.
                # Retain the feasible maximum when imposing its total for the two
                # area objectives. No input to this solve comes from the flow cut.
                while True:
                    choices = matrix[:, active]
                    equality = {} if target is None else dict(A_eq=np.ones((1, choices.shape[1])), b_eq=[target])
                    answer = linprog(cost[active], A_ub=choices, b_ub=capacity, method="highs", **equality)
                    test.assertTrue(answer.success, answer.message)
                    prices = answer.ineqlin.marginals
                    bonus = 0 if target is None else answer.eqlin.marginals[0]
                    reduced = cost - matrix.T @ prices - bonus
                    violated = np.flatnonzero(reduced < -1e-7)
                    if not len(violated):
                        break
                    test.assertFalse(active[violated].any())
                    # Add a violated column incident to each affected constraint.
                    # Each nonempty iteration strictly enlarges the feasible set.
                    _, pos = np.unique(matrix.indices.reshape(-1, 3)[violated], return_index=True)
                    active[violated[pos//3]] = True
                test.assertTrue((choices @ answer.x <= capacity+1e-7).all())
                test.assertTrue((answer.x >= -1e-7).all())
                test.assertTrue((prices <= 1e-7).all())
                if target is not None:
                    test.assertAlmostEqual(answer.x.sum(), target, places=6)
                test.assertAlmostEqual(prices @ capacity + bonus*(target or 0), answer.fun, places=6)
                test.assertAlmostEqual(answer.fun, round(answer.fun), places=6)
                return round(answer.fun)

            # Each component has disjoint arrival and slot constraints. Every
            # global optimum maximizes every component, so their extrema add.
            components, labels = connected_components(limits @ limits.T, directed=False)
            groups = labels[limits.indices].reshape(-1, 3)
            test.assertTrue((groups == groups[:, :1]).all())
            order = np.argsort(groups[:, 0], kind="stable")
            breaks = np.cumsum(np.bincount(groups[:, 0]))[:-1]
            parts = np.split(order, breaks)
            test.assertEqual(len(parts), components)
            test.assertEqual(sum(map(len, parts)), len(share))
            capacities = np.asarray(bounds)
            total = low = high = 0
            checked = 0
            for component, columns in enumerate(parts):
                rows = np.flatnonzero(labels == component)
                matrix = limits[:, columns][rows, :].tocsc()
                test.assertEqual(matrix.nnz, 3*len(columns))
                checked += len(rows)
                capacity = capacities[rows]
                ones, local = np.ones(len(columns)), area[columns]
                active = np.ones(len(columns), dtype=bool)
                if len(columns) > 5000:
                    active.fill(False)
                    _, pos = np.unique(matrix.indices, return_index=True)
                    active[pos//3] = True
                n = -optimize(matrix, capacity, active, -ones)
                total += n
                if local.all():
                    low += n
                    high += n
                elif local.any():
                    low += optimize(matrix, capacity, active, local, n)
                    high -= optimize(matrix, capacity, active, -local, n)
            test.assertEqual(checked, len(bounds))
            test.assertEqual(total, v["recovered"])
            test.assertEqual((low, high), (v["area"]["lower"], v["area"]["upper"]))
            return dict(columns=len(share), constraints=len(bounds), components=components,
                        maximum=total, lower=low, upper=high)

        return {key: solve(v) for key, v in result["scenarios"].items()}


def verify_slots(test, result):
    """Check one complete dated allocation, allowing different maximum timetables."""
    days, totals, plan = result["days"], result["totals"], result["schedule"]
    for region in ("pool", "area"):
        for k in ("arrivals", "covered", "displaced"):
            test.assertEqual(sum(d[region][k] for d in days), totals[region][k])
        for d in days:
            test.assertTrue(d[region]["arrivals"] >= d[region]["covered"] >= d[region]["displaced"] >= 0)
    test.assertEqual(len(days), result["intake"]["days"])
    test.assertEqual(days[0]["day"], plan["arrival"])
    for v in result["scenarios"].values():
        best, cut, area = v["recovered"], v["cut"], v["area"]
        test.assertEqual(v["min_cut"], best)
        test.assertEqual(cut["arrivals"]+cut["funeral_room"]+cut["endpoint_room"], best)
        test.assertEqual(v["unrecovered"], v["geographic_loss"]+v["no_room_path"]+v["competition_loss"])
        test.assertEqual(best+v["unrecovered"], totals["pool"]["displaced"])
        test.assertEqual(v["reachable"], sum(x["pool"] for x in v["cohorts"]))
        test.assertEqual(area["reachable"], sum(x["area"] for x in v["cohorts"]))
        test.assertTrue(area["lower"] <= sum(x["area"] for x in v["timetable"]) <= area["upper"] <= best)
        for cohort in v["cohorts"]:
            assigned = [x for x in v["timetable"] if x["arrival"] == cohort["day"]]
            test.assertLessEqual(sum(x["recovered"] for x in assigned), cohort["pool"])
            test.assertLessEqual(sum(x["area"] for x in assigned), cohort["area"])
            test.assertLessEqual(sum(x["recovered"]-x["area"] for x in assigned), cohort["pool"]-cohort["area"])
        test.assertEqual(sum(x["recovered"] for x in v["timetable"]), best)
        keys = []
        for x in v["timetable"]:
            test.assertTrue(0 <= x["area"] <= x["recovered"] > 0)
            t, d, e = (timing.DATES.index(x[k]) for k in ("arrival", "first", "second"))
            test.assertTrue(t <= d <= t+v["first_wait"])
            test.assertTrue(d+plan["lag"] <= e <= d+plan["lag"]+v["second_wait"])
            keys.append((t, d, e))
        test.assertEqual(keys, sorted(set(keys)))
        for k, label in [("first", "funeral_room"), ("second", "endpoint_room")]:
            by_date = Counter()
            for row in v["timetable"]:
                by_date[row[k]] += row["recovered"]
            test.assertEqual(sum(d[k] for d in v["service_days"]), best)
            test.assertEqual(sum(d[k+"_cut"] for d in v["service_days"]), cut[label])
            for d in v["service_days"]:
                test.assertEqual(by_date[d["day"]], d[k])
                test.assertTrue(0 <= d[k+"_cut"] <= d[k])
        for d in v["largest_cut_slots"]:
            test.assertGreater(d["slots"], 0)
            test.assertLessEqual(d["released"], d["slots"])


def replay(folder, pin, chrome):
    class NationalAppointments(unittest.TestCase):
        @classmethod
        def setUpClass(cls):
            cls.header = site.decode(site.checked(folder/"index.json", pin))["provenance"]["journeys"]
            cls.reports = {}

        def cli(self, key, command, *args):
            expected = dict(exit=0, rows=1, stderr="")
            raw, observed, _ = LOG.run(command+" "+key, [command, str(folder), pin, *args], expected, 900)
            self.assertEqual(observed, expected, key)
            result = self.reports[key] = site.decode(raw)
            self.assertEqual(result["journeys"], self.header)
            self.assertEqual(result["network_sha256"], pin)
            self.assertEqual(result["rights"], app.graph.osm.RIGHTS)
            if command == "slots":
                self.assertEqual(result["experiment"], slots.METHOD)
                self.assertEqual(result["calendar"], timing.METHOD)
                verify_slots(self, result)
            elif command == "timing":
                self.assertEqual(result["experiment"], timing.METHOD)
                self.assertEqual(result["period"][1], result["days"][-1]["day"])
                self.assertEqual(result["excluded_arrivals"]+len(result["days"]), 365)
                self.assertEqual(result["selected"], result["days"][timing.DATES.index(result["schedule"]["arrival"])])
                for row in result["days"]:
                    self.assertEqual(sum(row["delay"])+row["lost"], result["totals"]["covered"])
                    self.assertEqual(row["scheduled_lost"], row["lost"]+sum(row[k] for k in timing.RESCUES))
                    self.assertEqual(row["same_day_lost"]+row["newly_lost"], row["scheduled_lost"]+row["reopened"])
                for k in timing.METRICS:
                    self.assertEqual(sum(row[k] for row in result["days"]), result["resident_days"][k])
                    self.assertEqual(sum(c["selected"][k] for c in result["counties"].values()), result["selected"][k])
            return result

        def record(self, name, actual, expected):
            LOG.events.append(dict(step=name, observed=actual, expected=expected))
            self.assertEqual(actual, expected, name)

        def test_calendar_and_allocations(self):
            print("Replaying the pinned national calendar and zero-delay limit", flush=True)
            self.assertEqual(self.header["edition"], app._edition())
            cold = self.cli("winter", "timing", "--arrival", WINTER, "--cold-days", "3", "--origin", PIERCE)
            self.record("national coverage", [cold["totals"]["residents"], cold["totals"]["covered"]],
                        [331449281, 214009524])
            self.record("January 23", cold["selected"], dict(
                day=WINTER, same_day_lost=88436462, scheduled_lost=77801818, reopened=10772903, newly_lost=138259,
                first_only=31485335, second_only=478945, either_alone=1225815, both_required=19601, lost=44592122,
                scheduled_open=77801818, scheduled_known=88611062, lost_open=44592122, lost_known=51687267,
                unknown_sensitive=7095145, delay=[136207706, 33106400, 103296, 0]))
            detail = cold["origin"]
            self.assertEqual(detail["selected"]["both_required"], 1)
            self.assertEqual(detail["earliest"]["first"]["day"], "2025-01-24")
            self.assertEqual(detail["earliest"]["second"]["day"], "2025-01-27")
            self.assertEqual(len(detail["grid"]), 6)
            self.assertEqual(sum(x["lost"] for x in detail["days"]), 48)
            self.assertIsNone(detail["earliest"]["first"]["station"]["triggered"])
            same = self.cli("instant", "timing", "--arrival", "2025-12-31", "--lag", "0",
                            "--first-wait", "0", "--second-wait", "0", "--cold-days", "3")
            old = self.cli("legacy", "calendar", "--cold-days", "3")
            self.assertEqual(len(same["days"]), 365)
            for x, y in zip(same["days"], old["days"], strict=True):
                self.assertEqual((x["day"], x["lost_open"], x["lost_known"]), (y["day"], y["lost"], y["lost_including_unknown"]))
                self.assertEqual(x["same_day_lost"], x["lost"])
            for x, y in zip(cold["days"], same["days"][:360], strict=True):
                self.assertEqual(x["same_day_lost"], y["lost"])
            print("Replaying annual assignment, four wait policies and national competition", flush=True)
            args = ("--arrival", START, "--cold-days", "3")
            us = self.cli("cold", "slots", *args, "--replays", "3")
            self.record("national seeds", [[r["arrivals"], r["displaced"], r["fixed"], r["recovered"]]
                                           for r in us["replays"]], [[59339, 9534, 592, 2663], [59538, 9630, 569, 2613],
                                                                     [59716, 9649, 578, 2666]])
            self.check_guide(cold, us)
            local = self.cli("local", "slots", *args, "--area", "PA")
            national = self.cli("national", "slots", *args, "--area", "PA", "--national")
            self.assertEqual(local["totals"]["area"], national["totals"]["area"])
            self.assertEqual(national["totals"]["pool"], us["totals"]["pool"])
            self.record("Pennsylvania local and nationwide competition",
                        [local["scenarios"]["both"]["recovered"], national["scenarios"]["both"]["area"]],
                        [409, dict(reachable=803, lower=394, upper=410)])
            for k in us["scenarios"]:
                self.assertEqual(us["scenarios"][k]["cut"], national["scenarios"][k]["cut"])
            reserve = self.cli("reserve", "slots", *args, "--reserve", "1")
            self.assertEqual(reserve["totals"], us["totals"])
            self.assertEqual(reserve["scenarios"]["both"]["recovered"], 5474)
            for k in us["scenarios"]:
                self.assertEqual(us["scenarios"][k]["reachable"], reserve["scenarios"][k]["reachable"])
                self.assertLessEqual(us["scenarios"][k]["recovered"], reserve["scenarios"][k]["recovered"])
            print("Rebuilding both legs and date choices from all block groups", flush=True)
            payload, tables, _, _, _ = app._read_all(folder, pin)
            oracle = Independent(app._study(payload, tables, Rule(day=WINTER)))
            del payload, tables
            self.record("sparse replay centers counties dates values", oracle.verify_calendar(self, cold),
                        [146845, 3144, 360, 6480])
            for label, report in (("local", local), ("national", national)):
                print("Solving independent complete-path programs for "+label, flush=True)
                programs = oracle.verify_lp(self, report, label == "national")
                LOG.events.append(dict(step="complete pairs "+label, programs=programs, expected=True,
                                       observed=all(row["columns"] > 0 and row["constraints"] > 0
                                                    for row in programs.values())))
            del oracle

        def check_guide(self, cold, us):
            """Bind all twelve published table rows to the replay, including the partitions."""
            md = (HERE/"US_ATLAS.md").read_text()
            chapter = md.split("### How do the service dates change access?", 1)[1].split("### Save and reopen", 1)[0]

            def table(title):
                lines = chapter.split("| "+title+" |", 1)[1].split("\n\n", 1)[0].splitlines()[2:]
                return [[x.strip() for x in row.strip("|").split("|")] for row in lines]

            def formatted(values):
                return [f"{n:,}" for n in values]

            counts = cold["selected"]
            losses = table("Outcome among residents with no scheduled pair")
            self.record("guide January losses", [row[1] for row in losses],
                        formatted(counts[k] for k in (*timing.RESCUES, "lost")))
            fields = ("reachable", "geographic_loss", "no_room_path", "competition_loss", "recovered", "unrecovered")
            cases = (("Neither", "fixed"), ("First only", "first"), ("Second only", "second"), ("Both", "both"))
            self.record("guide daily limits", table("Extra wait allowed"),
                        [[label, *formatted(us["scenarios"][arm][k] for k in fields)] for label, arm in cases])
            fields = ("seed", "arrivals", "covered", "displaced", "fixed", "recovered")
            self.record("guide replay sensitivity", table("Seed"), [formatted(s[k] for k in fields) for s in us["replays"]])
            for k, date, value in (("same_day_lost", WINTER, 88436462),
                                   ("scheduled_lost", START, 89661529), ("lost", "2025-01-07", 49920885)):
                peak = max(cold["days"], key=lambda d: d[k])
                self.assertEqual((cold["peak"][k], peak["day"], peak[k]), (date, date, value))
                self.assertIn(f'{cold["resident_days"][k]:,}', chapter)
            self.assertIn(f'{cold["totals"]["ever_lost"]:,}', chapter)

        def test_regional_dates_and_roads(self):
            print("Checking unmeasured weather, alternate entries, budgets, weekends and road dates", flush=True)
            strict = self.cli("strict", "timing", "--area", "WI", "--cold-days", "3", "--arrival", WINTER,
                              "--origin", PIERCE, "--withhold-unknown")
            self.assertEqual(strict["origin"]["selected"]["lost_open"], 0)
            self.assertEqual(strict["origin"]["selected"]["lost_known"], 1)
            self.assertIsNone(strict["origin"]["earliest"])
            ct = ("--area", "CT", "--level", "TR", "--entry", "no-service", "--cap", "250", "--local",
                  "--priority", "total", "--year", "2021", "--arrival", WINTER, "--lag", "1",
                  "--first-wait", "2", "--second-wait", "3", "--weekdays-only", "ends")
            snow = self.cli("snow", "timing", *ct, "--budget", "18", "--snow-mm", "150", "--origin", "09001035400",
                            "--stages", "ends", "--drop-county", "09110", "--site-window", WINTER, "2025-01-25")
            self.assertEqual(len(snow["days"]), 359)
            self.assertGreater(snow["totals"]["covered"], 0)
            self.assertGreater(snow["resident_days"]["scheduled_lost"], 0)
            self.assertEqual(snow["origin"]["county"], "09190")
            trial = self.cli("tracts", "slots", *ct, "--seed", "4294967295", "--days", "14",
                             "--growth", "0", "--reserve", "1")
            self.assertEqual(trial["replays"][0]["seed"], 4294967295)
            self.assertGreater(trial["totals"]["pool"]["displaced"], 0)
            self.assertEqual(trial["days"][0]["pool"]["displaced"], 0)
            self.assertEqual(trial["days"][1]["pool"]["displaced"], trial["days"][1]["pool"]["covered"])
            road = ("--area", "FL", "--remove", LEWERS, "--avoid-way", "10978146",
                    "--site-window", WINTER, WINTER, "--road-window", "2025-01-25", "2025-01-25")
            closure = self.cli("closure", "timing", *road, "--arrival", WINTER, "--origin", HILLSBOROUGH)
            row = closure["origin"]
            self.assertEqual(closure["exclusions"][0]["way"], 10978146)
            self.assertEqual(row["selected"]["newly_lost"], 1)
            self.assertEqual(row["selected"]["either_alone"], 1)
            self.assertEqual(row["earliest"]["delay"], 1)
            self.assertFalse(row["incumbent"]["first"]["road_loss_active"])
            self.assertTrue(row["incumbent"]["second"]["road_loss_active"])
            self.assertEqual(row["grid"][0]["pairs"], 0)
            self.assertGreater(row["same_day_pairs"], 0)
            self.assertEqual(closure["selected"]["lost"], 0)
            self.record("Florida losses on different service dates",
                        [closure["selected"][k] for k in ("same_day_lost", "scheduled_lost", "either_alone")]
                        + [row["same_day_pairs"], row["earliest"]["second"]["day"]],
                        [0, 75143, 75143, 3, "2025-01-26"])
            road_slots = self.cli("road slots", "slots", *road, "--arrival", START, "--reserve", "1")
            self.assertEqual(road_slots["exclusions"], closure["exclusions"])
            for day in road_slots["days"]:
                if day["day"] not in (WINTER, "2025-01-25"):
                    self.assertEqual(day["pool"]["displaced"], 0)
            self.assertGreater(road_slots["totals"]["pool"]["displaced"], 0)
            self.assertGreater(road_slots["scenarios"]["both"]["recovered"], 0)
            circle = self.cli("circle", "timing", "--area", "CO", "--drop-at", "ov:77ba4dfd-5c48-40df-ab55-3b31221bd067",
                              "--radius-m", "250", "--arrival", "2025-12-26", "--origin", "081230021051",
                              "--site-window", "2025-12-26", "2025-12-26")
            self.assertEqual(circle["selected"], circle["days"][-1])
            self.assertGreater(circle["selected"]["same_day_lost"], 0)
            self.assertEqual(circle["selected"]["lost"], 0)

        def test_refusals(self):
            print("Checking CLI refusal paths", flush=True)
            for command, note, args, reason in (
                    ("timing", "invalid day", ["--arrival", "2025-02-29"], "complete 2025 window"),
                    ("timing", "truncated", ["--arrival", "2025-12-27"], "complete 2025 window"),
                    ("timing", "allowance", ["--first-wait", "8"], "timing allowance"),
                    ("timing", "negative lag", ["--lag", "-1"], "timing allowance"),
                    ("timing", "no loss", ["--site-window", START, WINTER], "no site loss"),
                    ("timing", "no exclusions", ["--road-window", START, WINTER], "no road loss"),
                    ("timing", "reversed", ["--road-window", WINTER, START], "invalid 2025 window"),
                    ("timing", "unknown without weather", ["--withhold-unknown"], "ValueError"),
                    ("timing", "unmeasured origin", ["--area", "WI", "--origin", "missing"], "ValueError"),
                    ("timing", "unmapped way", ["--avoid-way", "0"], "ValueError"),
                    ("slots", "joint budget", ["--budget", "34"], "nonbinding combined"),
                    ("slots", "late intake", ["--arrival", "2025-12-26", "--days", "2"], "complete service"),
                    ("slots", "extra intake", ["--days", "15"], "invalid intake"),
                    ("slots", "seed", ["--seed", "-1"], "invalid intake"),
                    ("slots", "overflow", ["--seed", "4294967295", "--replays", "2"], "seed replay"),
                    ("slots", "extra runs", ["--replays", "33"], "seed replay"),
                    ("slots", "growth", ["--growth", "501"], "invalid intake"),
                    ("slots", "reserve", ["--reserve", "1001"], "invalid intake")):
                argv = [command, str(folder), pin]
                if "--arrival" not in args:
                    argv.extend(["--arrival", START])
                expected = dict(exit=2, rows=0, error=reason)
                raw, observed, _ = LOG.run("refuse "+note, argv+args, expected, 300)
                error = observed.pop("stderr").split("error: ")[-1]
                observed["error"] = reason if reason in error else error
                self.assertEqual(raw, b"")
                self.assertEqual(observed, expected, note)

        def test_user_interface(self):
            import test_us_journey_timing_browser as browser
            print("Comparing the offline browser with the pinned CLI", flush=True)
            for step, actual, expected in browser.replay(folder, self.reports):
                self.record("Chrome timing "+step, actual, expected)

    suite = unittest.TestSuite()
    for name in ("test_calendar_and_allocations", "test_regional_dates_and_roads", "test_refusals"):
        suite.addTest(NationalAppointments(name))
    if chrome:
        suite.addTest(NationalAppointments("test_user_interface"))
    return suite


if __name__ == "__main__":
    args = sys.argv[1:]
    chrome = args[-1:] == ["--chrome"]
    if chrome:
        args.pop()
    if len(args) != 3 or args[0] != "--verify":
        sys.exit("Run with --verify DIRECTORY PIN [--chrome]")
    folder, pin = Path(args[1]), args[2]
    sys.exit(LOG.run_suite(replay(folder, pin, chrome), HERE.parent/"target/test-logs/us-journey-timing.jsonl",
                           chrome=chrome, index_sha256=pin, edition=app._edition()))
