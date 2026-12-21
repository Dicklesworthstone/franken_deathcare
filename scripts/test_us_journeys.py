"""Service journeys. No arguments runs the portable checks. See US_ATLAS.md for the live replay."""
from itertools import combinations, product
import math
from pathlib import Path
from struct import pack
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/"planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_journeys as app
import us_journey_model as model
from us_journey_model import Rule, site

LOG = CommandLog(HERE/"us_journeys.py")


def _table(rows):
    ptr = [0]
    cols, costs = [], []
    for row in rows:
        ptr.append(ptr[-1]+len(row))
        for j, d in row:
            cols.append(j)
            costs.append(d)
    raw = pack(f"<{len(ptr)+len(cols)}I{len(cols)}H", *ptr, *cols, *costs)
    return model.Matrix.read(raw, dict(rows=len(rows), pairs=len(cols), bytes=len(raw), sha256=site.digest(raw)))


def _study():
    def entry(mm=3000):
        return [mm, 10, 0, 3, 0]

    def marker(name, county="11001", *, mm=10000, station=None, mask=3):
        return [name, name, site.STATES[county[:2]], county, [38.9, -77], mask, entry(mm), [station, 123, station, 123]]

    homes = [marker("h0", station=0), marker("h1", "24031", mm=250001, station=1), marker("h2", mask=2)]
    ends = [marker("e0", station=1), marker("e1", "24031", station=0), marker("e2")]
    links = [entry(), entry(), None, entry()]
    points = [["110010001001", 20, 38.9, -77], ["110010001002", 11, 38.9, -77],
              ["110010001003", 7, 38.9, -77], ["090010001001", 13, 38.9, -77]]
    first = _table([[(0, 50), (1, 100), (2, 200)], [(1, 120)], [], [(0, 110)], [(1, 600)]])
    second = _table([[(0, 400), (2, 800)], [(1, 100)], [(2, 100)]])
    climate = {code: [["s0", "A", "DC", 0, 0, 0, 0, ([-1, 0, -2, 0] if code == "TMAX"
                                                      else [0, 0, 0, 150])+[None]*361],
                      ["s1", "B", "MD", 0, 0, 0, 0, [10, 10, 10, "T" if code == "SNWD" else 10]+[None]*361]]
               for code in ("TMAX", "SNWD")}
    return model.Study(homes, ends, points, {"11001": {}, "24031": {}, "09110": {}},
                       {"11001": [101, 99, 92, 87, 76], "09110": [53]*5}, {points[-1][0]: "09110"},
                       climate, [[0, 10, 0, 10], [1, 5, 1, 5], [2, 6, 2, 6]],
                       first, second, 0, links, {0: (4, entry(250000))})


def _all_sets(values):
    for n in range(len(values)+1):
        yield from map(set, combinations(values, n))


class JourneyTests(unittest.TestCase):
    def test_invalid_controls(self):
        for invalid in (dict(start="funeral_home"), dict(end="home"), dict(level="CO"), dict(first=False),
                        dict(second=math.nan), dict(budget=math.inf), dict(first=0), dict(first=15.01),
                        dict(second=30.01), dict(budget=45.01), dict(cap=500), dict(priority="speed"),
                        dict(local=1), dict(entry="nearest-street"), dict(day="2025-02-29"), dict(year=2020),
                        dict(remove=("x", "x")), dict(withhold_unknown=True), dict(element="SNWD"),
                        dict(day="2025-01-01", threshold=True), dict(stages="homes")):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                Rule(**invalid)
        for rule in (Rule(area="FR"), Rule(remove=("h2",)), Rule(remove=("missing",)), Rule(drop_county="00000")):
            with self.assertRaises(ValueError):
                model.analyze(_study(), rule)
        with self.assertRaisesRegex(ValueError, "outside"):
            model.analyze(_study(), Rule(area="DC"), "090010001001")

    def test_matching_and_minimum_cover_all_bipartite_triples(self):
        vertices = range(3)
        for bits in range(512):
            neighbors = {h: [j for j in vertices if bits & (1 << (3*h+j))] for h in vertices}
            matching, left, right = model.independent_pairs(neighbors)
            self.assertTrue(all(j in neighbors[h] for h, j in matching))
            self.assertEqual(len(matching), len({h for h, _ in matching}))
            self.assertEqual(len(matching), len({j for _, j in matching}))
            self.assertTrue(all(h in left or j in right for h in neighbors for j in neighbors[h]))
            self.assertEqual(len(left)+len(right), len(matching))
            minimum = min(len(chosen)+len({j for h in vertices if h not in chosen for j in neighbors[h]})
                          for chosen in _all_sets(vertices))
            self.assertEqual(minimum, len(matching))

    def test_full_enumeration_including_shared_dependencies_and_joint_budgets(self):
        for bits, priority, budget in product(range(16), ("nearest", "total"), (6, 8, 12)):
            links = {h: [(j, b) for j, b in items if bits & (1 << (h*2+j))]
                     for h, items in enumerate(([(1, 5), (0, 7)], [(0, 1), (1, 6)]))}
            links = {k: v for k, v in links.items() if v}
            entries = [(0, 2), (1, 4)]
            viable = [(h, a, j, b) for h, a in entries for j, b in links.get(h, ()) if a+b <= budget]
            if priority == "total":
                viable.sort(key=lambda p: p[1]+p[3])
            for disable_h, disable_e in product(_all_sets(range(2)), repeat=2):
                live = {h: next(x for x in pairs if x[0] not in disable_e) for h, pairs in links.items()
                        if any(j not in disable_e for j, _ in pairs)}
                observed, _ = model._evaluate(entries, links, live, disable_h, {}, budget, priority)
                after = [p for p in viable if p[0] not in disable_h and p[2] not in disable_e]
                self.assertEqual(observed.main, next(iter(viable), None))
                self.assertEqual(observed.after, next(iter(after), None))
                self.assertEqual(observed.viable, len({p[0] for p in viable}))
                if not viable:
                    self.assertEqual(observed.category, "over_total" if links else "no_end")
                    self.assertEqual(observed.effect, "already_out")
                    continue
                one = len({p[0] for p in viable}) == 1, len({p[2] for p in viable}) == 1
                category = {(True, True): "both_single", (True, False): "home_single",
                            (False, True): "end_single", (False, False): "both_backed"}[one]
                self.assertEqual(observed.category, category)
                if after:
                    self.assertEqual(observed.effect, "unchanged" if after[0] == viable[0] else "rerouted")
                else:
                    home_loss = all(h in disable_h for h, *_ in viable)
                    end_loss = all(j in disable_e for _, _, j, _ in viable)
                    effect = {(False, False): "joint_only", (False, True): "second_only",
                              (True, False): "first_only", (True, True): "either_alone"}[home_loss, end_loss]
                    self.assertEqual(observed.effect, effect)

    def test_resident_accounts_bridge_and_joint_shock(self):
        study = _study()
        r = model.analyze(study, Rule(remove=("h0", "e1")), study.points[0][0])
        self.assertEqual(r["totals"]["residents"], 51)
        self.assertEqual(r["totals"]["direct"], 51)
        self.assertEqual(r["geography"]["first_only"], 7)
        self.assertEqual(r["totals"]["covered"], 44)
        self.assertEqual(r["totals"]["lost"], 44)
        self.assertEqual(r["disruption"], dict(unchanged=0, rerouted=0, first_only=13, second_only=11,
                                                either_alone=0, joint_only=20, already_out=7))
        self.assertEqual(r["counties"]["09110"]["totals"]["residents"], 13)
        self.assertEqual(r["resident_death_weights"]["lost"], dict(proportional=115., lower=53, upper=129))
        center = r["origin"]
        self.assertEqual(center["intact"]["independent"], 2)
        self.assertEqual(center["after"]["independent"], 0)
        self.assertEqual(center["intact"]["journeys"], 3)
        self.assertEqual(center["intact"]["replace_end"]["end"], "e2")
        self.assertEqual(center["intact"]["replace_home"]["home"], "h1")
        self.assertEqual(center["effect"], "joint_only")
        shocks = center["interruptions"]
        self.assertEqual(shocks["pairs"], dict(home=2, end=1, both=0, neither=0))
        self.assertEqual(shocks["suspend_homes_only"]["home"], "h1")
        self.assertEqual(shocks["suspend_ends_only"]["home"], "h0")
        self.assertEqual(center["markers"]["h0"]["removed"], True)
        self.assertIsNone(center["after"]["selected"])

    def test_more_choices_priority_limits_and_state_filter(self):
        s = _study()
        code = s.points[0][0]
        def center(**settings):
            return model.analyze(s, Rule(**settings), code)["origin"]
        self.assertEqual(center()["intact"]["selected"]["total_m"], 450)
        self.assertEqual(center(priority="total")["intact"]["selected"]["total_m"], 200)
        self.assertEqual(center(start="ov_extended", remove=("h0", "h1"))["after"]["selected"]["home"], "h2")
        self.assertEqual(center(area="DC", local=True)["category"], "home_single")
        self.assertEqual(center(cap=250)["category"], "home_single")
        self.assertEqual(center(entry="no-service")["category"], "both_single")
        self.assertEqual(center(budget=.1)["category"], "over_total")
        self.assertEqual(center(budget=.1)["geographic"], "joint_only")
        self.assertEqual(center(second=.025)["geographic"], "second_only")
        self.assertEqual(center(first=.01)["category"], "no_home")
        self.assertEqual(center(budget=.125)["intact"]["selected"]["home"], "h1")
        self.assertEqual(center(remove=("e0",))["after"]["selected"]["end"], "e2")
        self.assertEqual(center(drop_county="11001", stages="ends")["after"]["selected"]["home"], "h1")

    def test_snow_cold_scope_and_unmeasured(self):
        s = _study()
        code = s.points[0][0]
        for rule in (Rule(day="2025-01-03"), Rule(day="2025-01-04", element="SNWD", threshold=150)):
            r = model.analyze(s, rule, code)
            self.assertEqual(r["totals"]["lost"], 44)
            self.assertEqual(r["inventory"]["ends"]["unknown"], 1)
            self.assertEqual(r["inventory"]["homes"]["clear"], 1)
            self.assertEqual(r["origin"]["markers"]["h0"]["station"]["triggered"], True)
        cold = model.analyze(s, Rule(day="2025-01-03", stages="ends"), code)
        self.assertEqual(cold["totals"]["lost"], 11)
        self.assertEqual(cold["inventory"]["homes"]["removed"], 0)
        self.assertEqual(model.analyze(s, Rule(day="2025-01-02"))["totals"]["lost"], 0)
        r = model.analyze(s, Rule(day="2025-01-02", withhold_unknown=True))
        self.assertEqual(r["inventory"]["ends"]["removed"], 2)
        self.assertEqual(r["totals"]["lost"], 44)

    def test_date_line_chord_and_total(self):
        s = _study()
        s.homes[0][model.COORDS] = [65, 179.999]
        direct = model.Direct(s.homes, {0: 10}, {0: [(0, 200)]}, 100, True)
        self.assertEqual(direct.test((65, -179.999), "DC", 130), (True, False))
        self.assertEqual(direct.test((65, -179.999), "DC", 400), (True, True))
        self.assertEqual(direct.test((65, -179.999), "MD", 400), (False, False))
        self.assertEqual(direct.test((65, -179.999), "DC", 50), (False, False))

    def test_year_of_correlated_shocks_against_separate_days(self):
        from dataclasses import replace
        study = _study()
        for base in (Rule(day="2025-01-01"), Rule(day="2025-01-01", priority="total", budget=.25),
                     Rule(day="2025-01-01", threshold=1, stages="homes", remove=("e2",)),
                     Rule(day="2025-01-01", element="SNWD", threshold=150, start="ov_extended"),
                     Rule(day="2025-01-01", element="SNWD", threshold=50, drop_county="11001", stages="ends")):
            series = model.calendar(study, base)
            self.assertEqual(len(series["days"]), 365)
            for day, row in zip(model.weather.DATES, series["days"], strict=True):
                self.assertEqual(day, row["day"])
                rule = replace(base, day=day)
                r = model.analyze(study, rule)
                strict = model.analyze(study, replace(rule, withhold_unknown=True))
                self.assertEqual(r["totals"]["lost"], row["lost"])
                self.assertEqual(r["totals"]["rerouted"], row["rerouted"])
                self.assertEqual(strict["totals"]["lost"], row["lost_including_unknown"])
                for k in model.STAGES:
                    self.assertEqual(r["disruption"][k], row[k])
        for bad in (Rule(), Rule(day="2025-01-01", withhold_unknown=True)):
            with self.assertRaises(ValueError):
                model.calendar(study, bad)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            model._station_masks([], Rule(day="2025-04-04"))
