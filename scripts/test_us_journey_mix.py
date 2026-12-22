"""Mixed-service tests. Run the national and offline checks separately on the pinned edition."""
from collections import Counter
from dataclasses import replace
from itertools import product
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as examples
import us_journey_mix as joint
import us_journeys as app
from us_journey_mix import CREMATION, CEMETERY, KINDS, Mix
from us_journey_model import HOME, END, Rule
from us_journey_slots import Intake, _draws
from us_journey_timing import DATES, Schedule


def _study():
    study = examples._study()
    # e2 can serve a cemetery journey only. h1 cannot reach it.
    study.ends[2][5] = 8 | 32
    return study


class Distribution(unittest.TestCase):
    def test_parameter_domains_and_clipping(self):
        for changes in (dict(shift=1.5), dict(shift=-1001), dict(shift=1001), dict(remainder=-1),
                        dict(remainder=1001), dict(remainder=True), dict(cremation="cemetery"),
                        dict(cemetery="ov_cremation"), dict(cemetery="unknown")):
            with self.assertRaises(ValueError):
                Mix(**changes)
        for invalid in (1.0, -1, True, 1001):
            with self.assertRaises(ValueError):
                Mix().adjusted(invalid)
        self.assertEqual([Mix(shift=d).adjusted(533) for d in (-1000, -2, 0, 2, 1000)], [0, 531, 533, 535, 1000])
        for index in range(3):
            for invalid in (-1, True, 0.1, 1001 if index else 2**31):
                args = [10, 400, 600]
                args[index] = invalid
                with self.assertRaises(ValueError):
                    joint._partition(*args, 0)

    def test_cli_orders_and_incompatible_pair(self):
        for a, b in product(joint.INVENTORIES[CREMATION], joint.INVENTORIES[CEMETERY]):
            for main, other in ((a, b), (b, a)):
                rule = Rule(end=main)
                args = SimpleNamespace(other_end=other, shift=-75, remainder=900)
                self.assertEqual(app._mix_settings(args, rule), Mix(a, b, -75, 900))
                args.other_end = main
                with self.assertRaisesRegex(ValueError, "one cremation"):
                    app._mix_settings(args, rule)
                args.other_end = None
                default = app._mix_settings(args, rule)
                self.assertEqual((default.cremation, default.cemetery),
                                 (a, "ov_cemetery") if main == a else ("ov_explicit", b))

    def test_balanced_seeded_splits_have_nested_thresholds(self):
        for n, rate, seed in product((0, 1, 2, 10, 31, 1103), (0, 1, 355, 533, 999, 1000), (0, 2**32-1)):
            last = set()
            for rem in (0, 100, 333, 999, 1000):
                seq, values = joint._partition(n, rate, rem, seed)
                self.assertEqual(tuple(seq.count(k) for k in range(3)), values)
                self.assertEqual(len(seq), n)
                for v, fraction in zip(values, (1000*rate, (1000-rate)*rem, (1000-rate)*(1000-rem)), strict=True):
                    self.assertLess(abs(v*1_000_000-fraction*n), 1_000_000)
                zero, _ = joint._partition(n, rate, 0, seed)
                self.assertEqual([x == 0 for x in seq], [x == 0 for x in zero])
                selected = {i for i, x in enumerate(seq) if x == 1}
                self.assertLessEqual(last, selected)
                last = selected
            with self.assertRaises(ValueError):
                joint._partition(-1, rate, 0, seed)

    def test_calendar_preserves_annual_and_daily_cohorts_across_scales(self):
        s = _study()
        merged = replace(s, points=[[s.points[0][0], 38, 0, 0], s.points[-1]])
        for year, seed, shift in product((2021, 2025), (0, 43, 2**32-1), (-1000, 0, 1000)):
            args = (Rule(area="09110", year=year), Schedule(DATES[5]), Intake(14, seed, national=True),
                    Mix(shift=shift, remainder=840), dict(DC=533, CT=608))
            draws, summary = joint._cohorts(s, *args)
            self.assertEqual(summary, joint._cohorts(merged, *args)[1])
            self.assertEqual(summary["annual"]["area"]["total"], 53)
            daily = Counter()
            for _, _, _, v in _draws(s, year, seed, 5, 14):
                daily.update(v)
            self.assertEqual([row["pool"]["total"] for row in summary["days"]], [daily[d] for d in range(5, 19)])
            for kind in KINDS:
                self.assertEqual(sum(n for i, c, n, counts in draws[kind]), summary["annual"]["us"][kind])
                self.assertEqual(sum(sum(counts.values()) for i, c, n, counts in draws[kind]), summary["pool"][kind])
        with self.assertRaisesRegex(ValueError, "state"):
            joint._cohorts(s, *args[:-1], dict(CT=608))

    def test_manual_loss_in_either_or_both_inventories(self):
        s = _study()
        plan = Schedule(DATES[0], site_window=(DATES[1], DATES[2]))
        for removed in (("e0",), ("e2",), ("h0",), ("e2", "e0", "h0")):
            contexts = joint.prepare(s, Rule(remove=removed), plan, Mix(), s.direct)
            for kind, j in ((CREMATION, 0), (CEMETERY, 2)):
                ctx = contexts[kind]
                self.assertEqual(ctx.appointment(END, j, 1), f"e{j}" not in removed)
                self.assertTrue(ctx.appointment(END, j, 3))
                self.assertEqual(ctx.appointment(HOME, 0, 1), "h0" not in removed)
        with self.assertRaisesRegex(ValueError, "outside"):
            joint.prepare(s, Rule(remove=("h2",)), plan, Mix(), s.direct)
        with self.assertRaisesRegex(ValueError, "outside"):
            joint.prepare(s, Rule(end="ov_cremation", remove=("h0",)), plan, Mix(), s.direct)
        s.ends[0][5] |= 32
        with self.assertRaisesRegex(ValueError, "incompatible"):
            joint.prepare(s, Rule(remove=("h0",)), plan, Mix(), s.direct)

    def test_combined_first_book_is_reserved_once_and_includes_nonlocals(self):
        s = _study()
        plan = Schedule(DATES[0])
        contexts = joint.prepare(s, Rule(area="CT", remove=("h0",)), plan, Mix(), s.direct)
        for national in (False, True):
            intake = Intake(14, 0, national=national)
            books, summary = joint._bookings(contexts, intake, Mix(), dict(DC=533, CT=608))
            a, b = books.values()
            self.assertEqual(a.annual[HOME], b.annual[HOME])
            self.assertGreater(a.annual[HOME].total(), summary["annual"]["area"]["total"])
            self.assertEqual(a.annual[HOME].total(), a.annual[END].total()+b.annual[END].total())
            self.assertEqual(a.released[HOME].total(), sum(v.totals["pool"]["displaced"] for v in books.values()))
            self.assertEqual(summary["pool"]["total"], 5 if national else 2)

    def test_no_residual_assignments_still_conserve_every_day(self):
        s = _study()
        plan = Schedule(DATES[0])
        rule = Rule(remove=("h0",))
        mix = Mix(shift=-1000, remainder=0)
        contexts = joint.prepare(s, rule, plan, mix, s.direct)
        books, summary = joint._bookings(contexts, Intake(14, 0), mix, dict(DC=533, CT=608))
        self.assertEqual(summary["pool"], dict(total=5, cremation=0, cemetery=0, unassigned=5))
        for day in summary["days"]:
            self.assertEqual(day["pool"]["total"], day["pool"]["unassigned"])
        for book in books.values():
            self.assertEqual((book.totals["annual_us"], book.released[HOME].total(), book.displaced), (0, 0, []))


def flow_tests():
    class Schedules(unittest.TestCase):
        def test_independent_center_check_rejects_county_preserving_swaps(self):
            from test_us_journey_mix_control import check_centers
            s = _study()
            s.deaths = {"11001": [3001]*5, "09110": [1199]*5}
            rates = dict(DC=533, CT=608)
            for shift, remainder in ((-1000, 0), (1000, 1000), (100, 800), (-318, 1), (0, 999)):
                mix = Mix(shift=shift, remainder=remainder)
                draws, dist = joint._cohorts(s, Rule(area="09110"), Schedule(DATES[20]),
                                             Intake(national=True), mix, rates)
                result = dict(mix=vars(mix), distribution=dist, source=dict(per_thousand=rates))
                margins = check_centers(self, s, result, app.site.STATES, draws)
                self.assertEqual(set(margins), {"11001", "09110"})
                if shift == 100:
                    # Move one annual credit between two DC centers. All county,
                    # state, service and date sums still agree.
                    rows = draws[CREMATION]
                    for index, delta in enumerate((1, -1)):
                        i, code, count, days = rows[index]
                        self.assertEqual(code, "11001")
                        rows[index] = (i, code, count+delta, days)
                    with self.assertRaises(AssertionError):
                        check_centers(self, s, result, app.site.STATES, draws)

        def test_more_options_cannot_invalidate_the_fixed_assignment(self):
            # Both groups can use the same first listing on day zero. Adding
            # one endpoint date changes the pressure split, which alone loses
            # a journey even though both original assignments remain legal.
            s = _study()
            s.points, s.links, s.bridge = s.points[:1], s.links[:1], {}
            s.deaths = {"11001": [365]*5}
            s.ends.append(s.ends[2].copy())
            for i, row in enumerate(s.ends):
                row[0], row[5] = f"e{i}", 1 if i in (0, 3) else 32
            s.first = examples._table([[(2, 25), (0, 50), (1, 100)]])
            s.second = examples._table([[(0, 100), (1, 200)], [(2, 100), (3, 200)], [(0, 100), (2, 200)]])
            plan = Schedule(DATES[0], 0, 0, 1, site_window=(DATES[0], DATES[0]))
            rule = Rule(start="ov_extended", remove=("h2", "e1", "e3"))
            intake = Intake(1, 11, 0, 1)
            ctx = joint.prepare(s, rule, plan, Mix(), s.direct)
            for optimize in (False, True):
                trial = joint._one(ctx, intake, Mix(), dict(DC=533), optimize)
                fixed, both = trial["fixed"], trial["both"]
                self.assertEqual((fixed["recovered"], both["reserved"], both["recovered"], both["upper"]),
                                 (2, 1, 2, 2))
                self.assertEqual(both["method"], "optimized" if optimize else "fixed")
                self.assertEqual(trial["waiting_gain"], [0, 0])
                if not optimize:
                    self.assertEqual(both["timetable"], fixed["timetable"])
                    self.assertEqual(both["shared"], fixed["shared"])

        def test_fixed_dates_and_full_sensitivity_range(self):
            s = _study()
            plan = Schedule(DATES[0], 2, 0, 0)
            rule = Rule(remove=("h0",))
            for shift, rem in product((-1000, 0, 1000), (0, 1000)):
                mix = Mix(shift=shift, remainder=rem)
                ctx = joint.prepare(s, rule, plan, mix, s.direct)
                trial = joint._one(ctx, Intake(14, 0, 0, 2), mix, dict(DC=533, CT=608), True)
                self.assertEqual(trial["fixed"], trial["both"])
                self.assertEqual(trial["waiting_gain"], [0, 0])
                for k, service in trial["services"].items():
                    row = service["totals"]["pool"]
                    self.assertEqual(row["arrivals"], trial["distribution"]["pool"][k])
                    self.assertEqual(row["outside"]+row["unchanged"]+row["displaced"], row["arrivals"])
                self.assertEqual(set(joint.allocation(dict(trial, binding=[]))), {"fixed", "both", "binding"})

    return unittest.defaultTestLoader.loadTestsFromTestCase(Schedules)


if __name__ == "__main__":
    if sys.argv[1:] == ["--flow"]:
        tests = unittest.TestSuite([unittest.defaultTestLoader.loadTestsFromTestCase(Distribution), flow_tests()])
        sys.exit(not unittest.TextTestRunner(verbosity=2).run(tests).wasSuccessful())
    unittest.main()
