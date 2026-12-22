"""Exhaustive direct date-pair and eligibility checks for the offline service calendar."""
from collections import Counter
from dataclasses import replace
from datetime import date
from itertools import product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as examples
from us_journey_model import HOME, END, Rule, calendar, weather
import us_journey_timing as timing
from us_journey_timing import DATES, Schedule, analyze, prepare


def _possible(ctx, origin, d, e, strict):
    """Naive pair search on the small example. No precomputed masks or timing routines."""
    r, plan, s = ctx.rule, ctx.schedule, ctx.study

    def in_range(window, i):
        return window is None or window[0] <= DATES[i] <= window[1]

    def allowed(stage, row, i):
        if plan.weekdays_only in (stage, "both") and date.fromisoformat(DATES[i]).weekday() >= 5:
            return False
        shared = r.stages in (stage, "both")
        if in_range(plan.site_window, i) and (row[0] in r.remove or shared and r.drop_county == row[3]):
            return False
        if r.day and shared:
            k = row[7][0 if r.element == "TMAX" else 2]
            signal = weather.signal(s.stations[r.element][k][-1], replace(r, day=DATES[i])) if k is not None else None
            if signal or signal is None and strict:
                return False
        return True

    if not s.links[origin]:
        return False
    first, second, budget = r.limits
    entries = list(s.first.choices(origin, first))
    if in_range(plan.road_window, d):
        entries = ctx.incoming.get(origin, entries)
    for h, a in entries:
        if not (s.homes[h][5] & 1) or not allowed(HOME, s.homes[h], d):
            continue
        onward = list(s.second.choices(h, second))
        if in_range(plan.road_window, e):
            onward = ctx.outgoing.get(h, onward)
        for j, b in onward:
            if a+b <= budget and allowed(END, s.ends[j], e):
                return True
    return False


def _direct(ctx, origin, t):
    p, strict = ctx.schedule, ctx.rule.withhold_unknown
    options = []
    for policy in (False, True):
        options.append([(x, y) for x, y in product(range(p.first_wait+1), range(p.second_wait+1))
                        if _possible(ctx, origin, t+x, t+x+p.lag+y, policy)])
    choices = options[strict]
    same = not _possible(ctx, origin, t, t, strict)
    fixed = (0, 0) not in choices
    first = any(y == 0 for x, y in choices)
    second = any(x == 0 for x, y in choices)
    return dict(same_day_lost=same, scheduled_lost=fixed, reopened=same and not fixed,
                newly_lost=not same and fixed, first_only=first and not second, second_only=second and not first,
                either_alone=fixed and first and second, both_required=bool(choices) and not first and not second,
                lost=not choices, scheduled_open=(0, 0) not in options[0], scheduled_known=(0, 0) not in options[1],
                lost_open=not options[0], lost_known=not options[1],
                unknown_sensitive=bool(options[0]) and not options[1],
                delay=min((x+y for x, y in choices), default=None))


class AppointmentDates(unittest.TestCase):
    def test_invalid_dates_breaks_and_inert_windows(self):
        study = examples._study()
        for arrival in ("2024-12-31", "2025-02-29", "2025-12-27", None):
            with self.assertRaises(ValueError):
                Schedule(arrival)
        for row in (dict(first_wait=True), dict(first_wait=1.0), dict(first_wait=8), dict(second_wait=-1),
                    dict(second_wait=8), dict(lag=15), dict(lag=False), dict(weekdays_only="all"),
                    dict(site_window=[DATES[0], DATES[2]]), dict(site_window=(DATES[1], DATES[0])),
                    dict(road_window=("bad", DATES[0])), dict(road_window=())):
            with self.assertRaises(ValueError):
                Schedule(DATES[0], **row)
        for settings in (dict(site_window=(DATES[0], DATES[1])), dict(road_window=(DATES[0], DATES[1]))):
            with self.assertRaises(ValueError):
                prepare(study, Rule(), Schedule(DATES[0], **settings))
        with self.assertRaisesRegex(ValueError, "match"):
            prepare(study, Rule(day=DATES[2]), Schedule(DATES[1]))
        clean = prepare(study, Rule(), Schedule(DATES[0]))
        with self.assertRaisesRegex(ValueError, "origin"):
            analyze(clean, "missing")
        self.assertIsNone(analyze(clean, study.points[2][0])["origin"]["intact"])
        self.assertEqual(analyze(clean)["delay"], [44*360, 0, 0, 0])
        self.assertEqual(analyze(clean)["totals"]["ever_lost"], 0)

    def test_all_actual_dates_against_direct_grid_with_detours(self):
        study = examples._study()
        for k in range(2):
            for element, sequence in (("TMAX", (None, -2, -2, 0, 2, 2, 2, 2, -7, -3, None)),
                                      ("SNWD", (None, 50, 49, 0, "T", 300, 150, 90, 70))):
                study.stations[element][k][-1] = [sequence[(i+k*4) % len(sequence)] for i in range(365)]
        shocks = dict(remove=("e2",), drop_county="24031", stages=END)
        # First-leg costs can change a binding budget without removing the home itself.
        for lag, one, two, weekdays, change in (
                (2, 1, 2, END, dict(day=DATES[14], **shocks)), (0, 0, 0, None, {}),
                (5, 2, 1, HOME, dict(day=DATES[14], withhold_unknown=True, **shocks)),
                (3, 2, 2, "both", dict(day=DATES[14], threshold=50, element="SNWD")),
                (0, 2, 0, None, dict(day=DATES[14], threshold=150, element="SNWD", withhold_unknown=True))):
            r = Rule(budget=.41, **change)
            plan = Schedule(DATES[14], lag, one, two, (DATES[10], DATES[87]) if r.remove else None,
                            weekdays_only=weekdays)
            ctx = prepare(study, r, plan)
            ctx.schedule = replace(plan, road_window=(DATES[12], DATES[33]))
            ctx.road_days = sum(1 << i for i in range(12, 34))
            ctx.incoming = {0: [(1, 150), (0, 300)], 1: []}
            ctx.outgoing = {1: [(1, 400)], 0: []}
            result = analyze(ctx, study.points[0][0])
            self.assertEqual(len(result["days"]), plan.days)
            self.assertEqual(result["selected"], result["days"][14])
            for t, day in enumerate(result["days"]):
                counts = Counter()
                delays = Counter()
                for i in (0, 1, 3):
                    n = study.points[i][1]
                    expected = _direct(ctx, i, t)
                    if i == 0:
                        self.assertEqual(result["origin"]["days"][t], dict(day=DATES[t], **expected))
                    delays[expected.pop("delay")] += n
                    counts.update({k: n*v for k, v in expected.items()})
                self.assertEqual(day, dict(day=DATES[t], delay=[delays[k] for k in range(one+two+1)], **counts))

    def test_same_day_collapse_and_december_boundary(self):
        s = examples._study()
        for element, n in (("TMAX", 3), ("SNWD", 150)):
            r = Rule(day=DATES[-1], element=element, threshold=n, remove=("e0",))
            baseline = calendar(s, r)
            timed = analyze(prepare(s, r, Schedule(r.day, 0, 0, 0)))
            self.assertEqual(len(timed["days"]), 365)
            for old, now in zip(baseline["days"], timed["days"], strict=True):
                self.assertEqual((old["lost"], old["lost_including_unknown"]), (now["lost"], now["lost_known"]))
                self.assertEqual(now["lost"], now["same_day_lost"])
        p = Schedule(DATES[-6])
        result = analyze(prepare(s, Rule(drop_county="11001"), replace(p, site_window=(DATES[-1], DATES[-1]))),
                         s.points[0][0])
        self.assertEqual(result["origin"]["grid"][-1]["second"], DATES[-1])
        self.assertEqual(result["period"][-1], DATES[-6])
        self.assertEqual(result["excluded_arrivals"], 5)

    def test_no_cross_pair_or_date_stitching(self):
        s = examples._study()
        # h0 is the only available first listing. The only available end is behind h1.
        ctx = prepare(s, Rule(remove=("h1", "e0", "e2")), Schedule(DATES[5]))
        result = analyze(ctx, s.points[0][0])
        self.assertEqual(result["selected"]["lost"], 44)
        self.assertIsNone(result["origin"]["earliest"])
        self.assertTrue(all(x["pairs"] == 0 for x in result["origin"]["grid"]))
        # At this origin h0 is open on Jan 2 only and e0 on Jan 3 only.
        ctx = prepare(s, Rule(remove=("h1", "e2")), Schedule(DATES[0], lag=0, first_wait=1, second_wait=1))
        ctx.masks[HOME][0] = (2, 2)
        ctx.masks[END][0] = (4, 4)
        picked = analyze(ctx)["selected"]
        self.assertEqual((picked["both_required"], picked["delay"], picked["lost"]), (33, [0, 0, 33], 11))

    def test_circle_expiry_unknowns_and_weekend_witness(self):
        s = examples._study()
        p = Schedule(DATES[3], 2, 2, 0, (DATES[3], DATES[3]), weekdays_only=HOME)
        r = Rule(day=p.arrival, drop_at="h0", radius_m=0)
        result = analyze(prepare(s, r, p), s.points[0][0])
        detail = result["origin"]
        self.assertEqual(detail["incumbent"]["first"]["suspended_by"], ["circle", "weather_loss", "weekend"])
        self.assertTrue(detail["incumbent"]["first"]["removed"])
        self.assertFalse(detail["earliest"]["first"]["removed"])
        self.assertEqual(detail["earliest"]["delay"], 2)
        self.assertEqual(detail["earliest"]["first"]["day"], "2025-01-06")
        self.assertEqual(detail["earliest"]["second"]["day"], "2025-01-08")
        self.assertEqual(detail["earliest"]["first"]["station"]["values"], [0, None, None])
        self.assertTrue(detail["selected"]["unknown_sensitive"])
        self.assertTrue(detail["selected"]["first_only"])

    def test_county_bounds_include_unserved_centers_and_crosswalk(self):
        s = examples._study()
        p = Schedule(DATES[0], 1, 0, 0, site_window=(DATES[0], DATES[6]))
        result = analyze(prepare(s, Rule(remove=("h0",)), p))
        self.assertEqual(result["counties"]["09110"]["range"]["lost"], [7, 7])
        self.assertEqual(result["counties"]["11001"]["range"]["lost"], [0, 0])
        self.assertEqual(result["resident_death_weights"]["lost"],
                         dict(proportional=round(7*53/364, 3), lower=round(7*53/364, 3), upper=round(7*53/364, 3)))
        result = analyze(prepare(s, Rule(remove=("h0", "h1")), p))
        self.assertEqual(result["counties"]["11001"]["range"]["lost"], [0, 7])
        self.assertEqual(result["resident_death_weights"]["lost"],
                         dict(proportional=round(7*(53+76*31/38)/364, 3), lower=round(7*53/364, 3),
                              upper=round(7*(53+76)/364, 3)))


if __name__ == "__main__":
    unittest.main(verbosity=2)
