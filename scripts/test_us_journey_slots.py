"""Calendar intake checks and a solver-independent assignment oracle for complete dated paths."""
from collections import Counter
from dataclasses import replace
from itertools import product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as examples
import us_journey_slots as slots
from us_journey_model import HOME, END, Rule
from us_journey_slots import Intake
from us_journey_timing import DATES, Schedule, prepare


class BookingInputs(unittest.TestCase):
    def test_invalid_controls(self):
        for field in (dict(days=0), dict(days=15), dict(days=True), dict(seed=-1), dict(seed=2**32),
                      dict(seed=0.0), dict(growth=501), dict(growth=-1), dict(reserve=1001), dict(reserve=-1),
                      dict(national=1)):
            with self.assertRaises(ValueError):
                Intake(**field)
        s = examples._study()
        plan = Schedule(DATES[-6])
        ctx = prepare(s, Rule(), plan)
        for replays in (0, 33, None, True, 2):
            with self.assertRaisesRegex(ValueError, "replay"):
                slots.analyze(ctx, Intake(seed=2**32-1), replays)
        with self.assertRaisesRegex(ValueError, "complete"):
            slots.analyze(ctx, Intake(days=2))
        with self.assertRaisesRegex(ValueError, "nonbinding"):
            slots.analyze(prepare(s, Rule(budget=34), plan), Intake(days=1))
        with self.assertRaisesRegex(ValueError, "scope"):
            slots.analyze(prepare(s, Rule(area="ZZ"), plan), Intake(days=1))
        s.deaths["00000"] = [5]*5
        with self.assertRaisesRegex(ValueError, "denominator"):
            slots.analyze(ctx, Intake(days=1))

    def test_calendar_counter_and_county_mass(self):
        self.assertEqual([slots._mix(k) for k in (0, 1, 42, 2**32-1, 2**32)],
                         [0, 1753845952, 388445122, 1734902346, 0])
        s = examples._study()
        self.assertEqual(list(slots._draws(s, 2025, 0, 0, 14)),
                         [(0, "11001", 40, {12: 1, 13: 1}), (1, "11001", 22, {11: 1}),
                          (2, "11001", 14, {}), (3, "09110", 53, {7: 2})])
        for seed in range(32):
            samples = list(slots._draws(s, 2021, seed, 0, 365))
            self.assertEqual(sum(row[2] for row in samples[:3]), 101)
            self.assertEqual(samples[3][2], 53)
            for i, c, n, counts in samples:
                self.assertLess(abs(n-s.deaths[c][0]*s.points[i][1]/(38 if c == "11001" else 13)), 1)
                self.assertEqual(sum(counts.values()), n)
                self.assertTrue(all(0 <= d < 365 for d in counts))
                small = list(slots._draws(s, 2021, seed, 3, 13))[i]
                self.assertEqual(small[3], {d: v for d, v in counts.items() if 3 <= d < 16})
            # Repartitioning origins within the same reporting county preserves its arrival calendar.
            merged = replace(s, points=[[s.points[0][0], 38, 0, 0], s.points[-1]])
            full = list(slots._draws(merged, 2021, seed, 0, 365))
            self.assertEqual(full[0][3], sum((Counter(v[3]) for v in samples[:3]), Counter()))
            self.assertEqual(full[1][3], samples[-1][3])
        s.deaths["09110"] = [0]*5
        self.assertEqual(list(slots._draws(s, 2025, 1, 0, 365))[-1][2:], (0, {}))

    def test_staggered_growth_exactly_matches_annual_allowance(self):
        for stage, k, annual, growth in product((HOME, END), (0, 10, 376242), (0, 1, 23, 367, 79900),
                                               (0, 10, 100, 500)):
            extra = [slots._extra(k, stage, d, annual, growth) for d in range(365)]
            self.assertEqual(sum(extra), annual*growth//100)
            self.assertLessEqual(max(extra)-min(extra), 1)
            self.assertGreaterEqual(min(extra), 0)

    def test_growth_never_moves_an_existing_slot_to_another_day(self):
        # The old proportional rounding scheduled January 5 at 25% and dropped it at 50%.
        for stage, k, annual in ((HOME, 0, 23), (END, 376242, 100), (HOME, 451, 7301)):
            prior = [0]*365
            for pct in range(501):
                current = [slots._extra(k, stage, d, annual, pct) for d in range(365)]
                self.assertEqual(sum(current), annual*pct//100)
                self.assertTrue(all(a <= b for a, b in zip(prior, current, strict=True)),
                                (stage, k, annual, pct))
                prior = current

    def test_hold_unaffected_work_and_release_pairs_once(self):
        s = examples._study()
        plan = Schedule(DATES[0], 2, 1, 1)
        ctx = prepare(s, Rule(area="CT", remove=("e0", "h0")), plan)
        intake = Intake(days=14)
        local = slots._book(ctx, intake)
        us = slots._book(ctx, replace(intake, national=True))
        self.assertEqual(local.annual, us.annual)
        self.assertEqual(local.annual[HOME], {0: 93, 1: 22})
        self.assertEqual(local.totals["area"], us.totals["area"])
        self.assertEqual(local.totals["pool"], dict(arrivals=1, covered=1, displaced=1))
        self.assertEqual(us.totals["pool"], dict(arrivals=6, covered=6, displaced=4))
        self.assertEqual(local.released[HOME], {(0, 13): 1})
        self.assertEqual(local.released[END], {(0, 15): 1})
        self.assertEqual(us.released[HOME], {(0, 13): 2, (0, 5): 1, (0, 8): 1})
        self.assertEqual(us.released[END], {(0, 15): 2, (0, 7): 1, (0, 10): 1})
        self.assertEqual(slots._book(ctx, Intake(days=5)).totals["pool"]["displaced"], 0)

    def test_road_survival_differs_at_the_two_dates(self):
        plan = Schedule(DATES[0])
        ctx = prepare(examples._study(), Rule(), plan)
        ctx.road_days = 1 << 13
        ctx.incoming[0] = [(1, 100), (0, 140)]
        ctx.outgoing[0] = [(2, 800)]
        intake = Intake(days=14)
        self.assertEqual(slots._book(ctx, intake).totals["pool"]["displaced"], 0)
        ctx.incoming[0] = [(1, 100)]
        self.assertEqual(slots._book(ctx, intake).totals["pool"]["displaced"], 1)
        ctx.road_days = 1 << 15
        book = slots._book(ctx, intake)
        self.assertEqual(book.totals["pool"]["displaced"], 2)
        self.assertEqual(book.released[END], {(0, 15): 2})


def _brute(ctx, book, intake, one, two):
    """Assign each unit to a complete path or leave it out. No grouping, cut, prefix or graph routine."""
    loads = []
    reachable = area_reachable = 0
    for t, n, inside, entries, incoming in book.displaced:
        paths = []
        for d in range(t, t+one+1):
            first = incoming if incoming is not None and ctx.road_days & (1 << d) else entries
            for h, _ in first:
                if h not in ctx.options or not ctx.appointment(HOME, h, d):
                    continue
                for e in range(d+ctx.schedule.lag, d+ctx.schedule.lag+two+1):
                    ends = ctx.outgoing.get(h, ctx.options[h]) if ctx.road_days & (1 << e) else ctx.options[h]
                    for j, _ in ends:
                        if ctx.appointment(END, j, e):
                            paths.append(((HOME, h, d), (END, j, e)))
        if paths:
            reachable += n
            area_reachable += n*inside
            loads.extend([(inside, paths)]*n)
    # Distribute units individually, independently of the modular-inverse formula.
    extra = Counter()
    for stage, annual in book.annual.items():
        salt = 0xBA71A5 if stage == HOME else 0x5EED27
        for j, count in annual.items():
            day = slots._mix(j ^ salt)*365//2**32
            for _ in range(count*intake.growth//100):
                extra[stage, j, day] += 1
                day = (day+64) % 365
    used = Counter()
    optimum = 0
    low = high = 0

    def assign(i, total, area):
        nonlocal optimum, low, high
        if i == len(loads):
            if total > optimum:
                optimum, low, high = total, area, area
            elif total == optimum:
                low, high = min(low, area), max(high, area)
            return
        inside, paths = loads[i]
        assign(i+1, total, area)
        for path in paths:
            if any(used[k, j, d] >= book.released[k][j, d]+extra[k, j, d]+intake.reserve for k, j, d in path):
                continue
            used.update(path)
            assign(i+1, total+1, area+inside)
            used.subtract(path)

    assign(0, 0, 0)
    return reachable, optimum, dict(reachable=area_reachable, lower=low, upper=high)


def flow_tests():
    class AppointmentFlows(unittest.TestCase):
        def test_exhaustive_assignments_and_both_area_extrema(self):
            study = examples._study()
            plan = Schedule(DATES[0], 1, 1, 1)
            for seed, loss, weekend, (growth, reserve) in product(
                    (0, 1, 2, 11), (("e0",), ("e0", "e1"), ("h0",)),
                    (None, "ends"), ((0, 0), (0, 1), (25, 0), (500, 0))):
                ctx = prepare(study, Rule(area="CT", remove=loss), replace(plan, weekdays_only=weekend))
                ctx.road_days = 1 << 13
                ctx.incoming[0] = [(0, 50)]
                ctx.outgoing[0] = [(2, 800)]
                intake = Intake(14, seed, growth, reserve, True)
                book = slots._book(ctx, intake)
                reports = slots.analyze(ctx, intake)
                for result in reports["scenarios"].values():
                    expected = _brute(ctx, book, intake, result["first_wait"], result["second_wait"])
                    self.assertEqual((result["reachable"], result["recovered"], result["area"]), expected)
                    self.assertEqual(result["recovered"], result["min_cut"])
                    self.assertEqual(result["unrecovered"], result["geographic_loss"]+result["no_room_path"]
                                     +result["competition_loss"])
                    for k in ("first", "second"):
                        self.assertEqual(sum(v[k] for v in result["service_days"]), result["recovered"])
                        for day in result["service_days"]:
                            self.assertEqual(sum(v["recovered"] for v in result["timetable"] if v[k] == day["day"]),
                                             day[k])
                    area = sum(v["area"] for v in result["timetable"])
                    self.assertLessEqual(expected[2]["lower"], area)
                    self.assertLessEqual(area, expected[2]["upper"])
                    for v in result["timetable"]:
                        self.assertGreater(v["recovered"], 0)
                        self.assertTrue(0 <= v["area"] <= v["recovered"])
                        t, d, e = (DATES.index(v[k]) for k in ("arrival", "first", "second"))
                        self.assertTrue(t <= d <= t+result["first_wait"])
                        self.assertTrue(d+plan.lag <= e <= d+plan.lag+result["second_wait"])
                    for v in result["cohorts"]:
                        assigned = [r for r in result["timetable"] if r["arrival"] == v["day"]]
                        self.assertLessEqual(sum(r["recovered"] for r in assigned), v["pool"])
                        self.assertLessEqual(sum(r["area"] for r in assigned), v["area"])
                        self.assertLessEqual(sum(r["recovered"]-r["area"] for r in assigned), v["pool"]-v["area"])

        def test_same_date_shared_capacity_and_replays(self):
            ctx = prepare(examples._study(), Rule(area="CT", remove=("e0", "e1")), Schedule(DATES[0], 0, 0, 0))
            intake = Intake(days=14, seed=1, reserve=1, growth=0, national=True)
            reports = slots.analyze(ctx, intake, 3)
            self.assertEqual([v["seed"] for v in reports["replays"]], [1, 2, 3])
            self.assertEqual(reports["replays"][1], slots.analyze(ctx, replace(intake, seed=2))["replays"][0])
            self.assertEqual(len({v["recovered"] for v in reports["scenarios"].values()}), 1)
            both = reports["scenarios"]["both"]
            self.assertEqual(both["area"], dict(reachable=1, lower=0, upper=1))
            self.assertGreater(both["competition_loss"], 0)
            self.assertEqual(both["recovered"], 3)
            self.assertEqual(both["cut"]["endpoint_room"], 1)

        def test_no_displacement_and_all_unreachable(self):
            s = examples._study()
            for rule in (Rule(), Rule(remove=("h0", "h1"))):
                result = slots.analyze(prepare(s, rule, Schedule(DATES[0])), Intake(days=14, reserve=20))
                row = result["scenarios"]["both"]
                self.assertEqual(row["geographic_loss"], 6 if rule.remove else 0)
                self.assertEqual(row["recovered"], 0)
                self.assertEqual(row["graph"]["edges"], 0)
                self.assertEqual(row["largest_cut_slots"], [])
                self.assertEqual(row["timetable"], [])

    return unittest.defaultTestLoader.loadTestsFromTestCase(AppointmentFlows)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(BookingInputs)
    if sys.argv[1:] == ["--flow"]:
        suite.addTests(flow_tests())
        log = examples.CommandLog(HERE/"us_journeys.py")
        sys.exit(log.run_suite(suite, HERE.parent/"target/test-logs/us-journey-slots.jsonl"))
    if sys.argv[1:]:
        sys.exit("Use --flow for the daily slot solver checks")
    sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
