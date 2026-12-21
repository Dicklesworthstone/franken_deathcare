"""Check circular listing losses with explicit suspensions and independent spherical distances."""
from dataclasses import replace
from functools import lru_cache
from itertools import product
import math
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as fixtures
import us_journey_capacity as capacity
import us_journey_compare as paired
import us_journey_counties as counties
import us_journey_footprint as circles
import us_journey_model as model
from us_journey_model import Rule


def distance(a, b):
    """Independent great-circle formula using atan2 of cross and dot products."""
    y, x = map(math.radians, a)
    v, u = map(math.radians, b)
    east = math.cos(v)*math.sin(u-x)
    north = math.cos(y)*math.sin(v)-math.sin(y)*math.cos(v)*math.cos(u-x)
    dot = math.sin(y)*math.sin(v)+math.cos(y)*math.cos(v)*math.cos(u-x)
    return math.ceil(6371008.8*math.atan2(math.hypot(east, north), dot))


def spread():
    study = fixtures._study()
    for row, lon in zip(study.homes+study.ends, (0, .02, 0, -.4, .001, .3), strict=True):
        row[model.COORDS] = [0, lon]
    return study


class Circles(unittest.TestCase):
    def test_metres_poles_dateline_and_bounds(self):
        self.assertEqual(model.radius([0, 180], [0, -180]), 0)
        self.assertEqual(model.radius([-90, 10], [-90, -80]), 0)
        self.assertEqual(model.radius([90, 0], [90, 180]), 0)
        self.assertEqual(model.radius([0, 0], [0, 180]), model.MAX_RADIUS)
        for a, b in [((1, 2), (3, 4)), ((0, 179.999), (0, -179.999)), ((30, 45), (-30, -135)),
                     ((80, 2), (80, 3)), ((1, 2), (1, 2.000000001))]:
            self.assertEqual(model.radius(a, b), distance(a, b))
            self.assertEqual(model.radius(b, a), distance(a, b))
        study = spread()
        rule = Rule(drop_at="h0", radius_m=model.MAX_RADIUS)
        self.assertIs(model.anchor(study, rule), study.homes[0])
        self.assertEqual(model.analyze(study, rule)["totals"]["after"], 0)
        for invalid in [dict(drop_at=""), dict(drop_at="missing"), dict(radius_m=0), dict(drop_at=" ", radius_m=0),
                        dict(drop_at=1, radius_m=0), *[dict(drop_at="h0", radius_m=r)
                                                       for r in (-1, True, 0.1, "4", model.MAX_RADIUS+1)]]:
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                Rule(**invalid)
        with self.assertRaisesRegex(ValueError, "location"):
            circles.analyze(study, Rule(drop_at="missing", radius_m=100))
        with self.assertRaisesRegex(ValueError, "outside scope"):
            circles.analyze(study, Rule(area="MD"))
        with self.assertRaisesRegex(ValueError, "outside scope"):
            circles.analyze(study, Rule(area="DC"), study.points[-1][0])
        with self.assertRaisesRegex(ValueError, "selected pair"):
            circles.profile(study, {1: {1: 2}}, {1: 2}, None)
        with self.assertRaisesRegex(ValueError, "selected pair"):
            circles.profile(study, {1: {1: 2}}, {1: 2}, (0, 2, 1, 2))

    def test_first_failing_metre_and_overlaps(self):
        study = spread()
        code = study.points[0][0]
        result = circles.analyze(study, Rule(), code)
        p, q = result["origin"]["after"]["footprints"]
        self.assertEqual((p["radius_m"], p["effect"], p["pairs_lost_at_limit"]), (112, "joint_only", 1))
        self.assertEqual(p["remaining"], [1, 1, 0, 0, 0, 0, 0])
        self.assertEqual((p["last_pair"]["home"], p["last_pair"]["end"]), ("h1", "e1"))
        self.assertEqual(q["anchor"]["id"], "e0")
        self.assertGreater(q["radius_m"], circles.RADII[-1])
        self.assertEqual(result["totals"]["single_listing"], 24)
        self.assertEqual(result["totals"]["by_radius"][2]["additional"], 20)
        self.assertEqual(result["additional_examples"][2], dict(code=code, residents=20, radius_m=112, stop=1))
        rule = Rule(drop_at="h2", radius_m=112)  # Outside the active inventory, at h0.
        self.assertEqual(model.analyze(study, rule, code)["disruption"]["joint_only"], 20)
        for narrower in [replace(rule, radius_m=111), replace(rule, stages="homes"), replace(rule, stages="ends")]:
            self.assertTrue(model.analyze(study, narrower, code)["origin"]["after"]["selected"])
        mixed = replace(rule, day="2025-01-03", drop_county="11001", remove=("h0",))
        evidence = model.analyze(study, mixed, code)
        home = evidence["inventory"]["homes"]
        self.assertEqual(home["overlap"], 1)
        marker = evidence["origin"]["markers"]["h0"]
        self.assertEqual(marker["suspended_by"], ["manual", "regional", "circle", "weather_loss"])
        self.assertEqual(marker["circle_distance_m"], 0)
        excluded = model.analyze(study, replace(mixed, stages="ends"), code)
        self.assertEqual(excluded["origin"]["markers"]["h0"]["suspended_by"], ["manual"])
        strict = model.analyze(study, replace(rule, day="2025-12-30", withhold_unknown=True), code)
        self.assertEqual(strict["origin"]["markers"]["e0"]["suspended_by"], ["unknown_loss"])
        self.assertEqual(strict["inventory"]["ends"]["unknown_loss"], 3)
        self.assertEqual([home[k] for k in ("circle", "regional", "manual", "triggered", "removed")], [1]*5)
        self.assertEqual(circles.analyze(study, rule, code)["origin"]["after"]["footprints"], [])
        self.assertEqual(capacity.analyze(study, rule)["totals"]["geographic_loss"], 44)
        self.assertEqual(counties.analyze(study, rule)["totals"]["covered"], 0)
        before = paired.reference_rule(Rule(), '{"drop_at":"h2","radius_m":112}')
        self.assertEqual(paired.compare(study, before, study, Rule())["totals"]["current_only"], 44)

    def test_coincident_records_and_calendar(self):
        same = fixtures._study()
        self.assertEqual(circles.analyze(same, Rule())["totals"]["by_radius"][0]["additional"], 20)
        self.assertEqual(model.analyze(same, Rule(drop_at="e1", radius_m=0))["totals"]["lost"], 44)
        self.assertEqual(model.analyze(same, Rule(remove=("e1",)))["totals"]["lost"], 11)
        study = spread()
        for base in (Rule(day="2025-01-03", drop_at="h0", radius_m=0),
                     Rule(day="2025-01-04", element="SNWD", threshold=150, drop_at="h0", radius_m=112,
                          stages="ends", drop_county="24031", remove=("e0",))):
            for row in model.calendar(study, base)["days"]:
                for strict, field in enumerate(("lost", "lost_including_unknown")):
                    daily = replace(base, day=row["day"], withhold_unknown=bool(strict))
                    self.assertEqual(row[field], model.analyze(study, daily)["totals"]["lost"])

    def test_all_two_by_three_networks_and_budgets(self):
        s = spread()
        # Keep straight-line distances below the tiny road costs even with no feasible pair.
        for point in s.points:
            point[2:] = [0, 0]
        for listing in s.homes+s.ends:
            listing[4][1] /= 1000
        code = s.points[0][0]
        positions = {row[0]: row[4] for row in s.homes+s.ends}
        for bits, order, budget in product(range(64), ("nearest", "total"), (190, 450, 950)):
            onward = [[(j, price) for j, price in row if bits & (1 << (3*h+j))]
                      for h, row in enumerate(([(0, 400), (1, 500), (2, 800)], [(1, 100), (2, 350), (0, 600)]))]
            s.second = fixtures._table([*onward, []])
            rule = Rule(priority=order, budget=(budget+.5)/1609.344)
            pairs = [(f"h{h}", f"e{j}", a+b) for h, a in enumerate((50, 100)) for j, b in onward[h] if a+b <= budget]
            if order == "total":
                pairs.sort(key=lambda p: p[2])
            result = circles.analyze(s, rule, code)["origin"]["after"]
            self.assertEqual(result["journeys"], len(pairs))
            self.assertEqual(len(result["footprints"]), 2 if pairs else 0)
            for i, p in enumerate(result["footprints"]):
                site = pairs[0][i]
                self.assertEqual(p["anchor"]["id"], site)
                radii = {k: distance(positions[site], coords) for k, coords in positions.items()}
                lost = [min(radii[h], radii[j]) for h, j, _ in pairs]
                self.assertEqual(p["radius_m"], max(lost))
                self.assertEqual(p["pairs_lost_at_limit"], lost.count(max(lost)))
                self.assertEqual(p["remaining"], [sum(d > r for d in lost) for r in circles.RADII])
                self.assertEqual(p["first_only_m"], max(radii[h] for h, _, _ in pairs))
                self.assertEqual(p["second_only_m"], max(radii[j] for _, j, _ in pairs))
                last = p["last_pair"]
                self.assertEqual((last["home"], last["end"], last["total_m"]), pairs[lost.index(max(lost))])
                for r in (max(lost), max(lost)-1):
                    if r >= 0:
                        test = replace(rule, drop_at=site, radius_m=r)
                        after = model.analyze(s, test, code)["origin"]["after"]
                        self.assertEqual(after["journeys"], sum(d > r for d in lost))


def national(folder, pin, log):
    class NationalCircles(unittest.TestCase):
        def test_all_eligible_pairs_independently(self):
            layers, tables, _, _ = fixtures.app._read(folder, pin)
            s = fixtures.app._study(layers, tables, Rule())
            actual = circles.analyze(s, Rule())
            radii = (0, 100, 250, 1000, 5000, 10000, 25000)

            @lru_cache(maxsize=262144)
            def separation(a, b):
                return distance(a, b)

            def locations(rows):
                return {i: tuple(r[4]) for i, r in enumerate(rows) if r[5] & 1 and r[6] and r[6][0] <= 1_000_000}

            homes, ends = locations(s.homes), locations(s.ends)
            onward = {h: [j for j, _ in s.second.choices(h, 40233) if j in ends] for h in homes}
            count = 0
            keys = ("first", "second", "either", "both", "additional")
            expected = {k: dict(residents=0, centers=0, covered=0, single_listing=0,
                                by_radius=[dict(radius_m=r, **dict.fromkeys(keys, 0)) for r in radii])
                        for k in s.counties}
            examples = [None]*len(radii)
            for i, (code, n, _, _) in enumerate(s.points):
                row = expected[s.bridge.get(code, code[:5])]
                row["residents"] += n
                row["centers"] += 1
                if s.links[i] is None or s.links[i][0] > 1_000_000:
                    continue
                pairs = [(h, j) for h, _ in s.first.choices(s.offset+i, 16093) for j in onward.get(h, ())]
                if not pairs:
                    continue
                count += len(pairs)
                a, b = pairs[0]
                starts, stops = {h for h, _ in pairs}, {j for _, j in pairs}
                isolated = min(len(starts), len(stops)) == 1
                row["covered"] += n
                row["single_listing"] += n*isolated
                limits = []
                for center in (homes[a], ends[b]):
                    x = {h: separation(center, homes[h]) for h in starts}
                    y = {j: separation(center, ends[j]) for j in stops}
                    limits.append(max(min(x[h], y[j]) for h, j in pairs))
                for ix, cell in enumerate(row["by_radius"]):
                    u, v = (d <= radii[ix] for d in limits)
                    cell["first"] += n*u
                    cell["second"] += n*v
                    cell["either"] += n*(u or v)
                    cell["both"] += n*(u and v)
                    if (u or v) and not isolated:
                        cell["additional"] += n
                        candidate = (-n, code, min(limits), limits.index(min(limits))+1)
                        if examples[ix] is None or candidate < examples[ix]:
                            examples[ix] = candidate
            self.assertEqual(expected.keys(), actual["counties"].keys())
            for k in expected:
                self.assertEqual(expected[k], actual["counties"][k], k)
            self.assertEqual([dict(code=code, residents=-n, radius_m=d, stop=stop)
                              for n, code, d, stop in examples], actual["additional_examples"])
            totals = actual["totals"]
            for field in ("residents", "centers", "covered", "single_listing"):
                self.assertEqual(sum(row[field] for row in expected.values()), totals[field], field)
            for ix, r in enumerate(radii):
                for key in keys:
                    self.assertEqual(sum(row["by_radius"][ix][key] for row in expected.values()),
                                     totals["by_radius"][ix][key], (r, key))
            observed = dict(pairs=count, counties=len(expected), centers=totals["centers"], covered=totals["covered"],
                            additional=[row["additional"] for row in totals["by_radius"]])
            print(f"Both circular losses at every covered center: {observed}", flush=True)
            want = dict(pairs=31195407, counties=3144, centers=238437, covered=214009524,
                        additional=[24517, 488337, 567513, 1485873, 9194274, 33455516, 169932898])
            self.assertEqual(want, observed)
            log.events.append(dict(step="Eligible pairs, two circles per covered center, seven thresholds",
                                   observed=observed, expected=want))

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalCircles)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        unittest.main(verbosity=2)
    if len(sys.argv) != 4 or sys.argv[1] != "--national":
        sys.exit("Run without arguments or --national DIRECTORY PIN")
    log = fixtures.CommandLog(HERE/"us_journeys.py")
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(Circles)
    suite.addTests(national(Path(sys.argv[2]), sys.argv[3], log))
    sys.exit(log.run_suite(suite, HERE.parent/"target/test-logs/us-journey-footprint.jsonl",
                           atlas=sys.argv[3]))
