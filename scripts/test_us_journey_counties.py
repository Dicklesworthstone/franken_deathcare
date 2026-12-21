"""Check the all-county sweep against explicit complete trips and individual losses."""
from dataclasses import replace
from itertools import product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as fixtures
import us_journey_counties as common
import us_journey_model as model
from us_journey_model import Rule


class CountyLosses(unittest.TestCase):
    def test_all_two_by_three_networks_partitions_and_priority(self):
        study = fixtures._study()
        entries = [(0, 100), (1, 200)]
        # Each potential pair may be absent. Endpoints 0 and 1 at the
        # same county must not hide a third option beyond that county.
        costs = [[210, 250, 350], [20, 110, 310]]
        for assignments in product(("11001", "24031"), repeat=5):
            for row, county in zip(study.homes[:2]+study.ends, assignments, strict=True):
                row[3] = county
            for bits in range(64):
                adjacency = {h: [(j, cost) for j, cost in enumerate(costs[h]) if bits & (1 << (3*h+j))]
                             for h, _ in entries}
                choices = common._summaries(study, adjacency, {"homes": set(), "ends": set()})
                for budget, by_total in product((400, 510), (False, True)):
                    paths = [(h, a, j, b) for h, a in entries for j, b in adjacency[h] if a+b <= budget]
                    if by_total:
                        paths.sort(key=lambda p: p[1]+p[3])
                    chosen, single, shocks = common._center(study, entries, choices, budget, by_total)
                    self.assertEqual(chosen, next(iter(paths), None))
                    self.assertEqual(single, any(len({p[i] for p in paths}) == 1 for i in (0, 2)))
                    expected = {}
                    for g in ("11001", "24031"):
                        # Explicitly rebuild after removing each side and both.
                        a = [p for p in paths if assignments[p[0]] != g]
                        b = [p for p in paths if assignments[p[2]+2] != g]
                        c = [p for p in a if p in b]
                        if paths and (not c or c[0] != paths[0]):
                            status = ("rerouted" if c else "joint_only" if a and b else "second_only" if a
                                      else "first_only" if b else "either_alone")
                            expected[g] = (status, *(next(iter(v), None) for v in (a, b, c)))
                    self.assertEqual(shocks, expected, (assignments, bits, budget, by_total))

    def test_every_preexisting_suspension_with_independent_replays(self):
        study = fixtures._study()
        for mask in fixtures._all_sets(["e0", "e1", "e2", "h0", "h1"]):
            rule = Rule(remove=tuple(sorted(mask)))
            baseline = model.analyze(study, rule, study.points[0][0])
            report = common.analyze(study, rule, study.points[0][0])
            self.assertEqual(report["totals"]["covered"], baseline["totals"]["after"])
            self.assertEqual(report["origin"]["chosen"], baseline["origin"]["after"]["selected"])
            for k in study.counties:
                row = report["service_counties"][k]
                anew = model.analyze(study, replace(rule, drop_county=k))
                self.assertEqual(row["lost"], baseline["totals"]["after"]-anew["totals"]["after"])
                for area, counts in baseline["counties"].items():
                    flows = report["flows"].get(k, {}).get(area, {})
                    self.assertEqual(flows.get("lost", 0), counts["totals"]["after"]
                                     -anew["counties"][area]["totals"]["after"])
                    if flows:
                        self.assertIn(flows["example"], [p[0] for p in study.points])

    def test_unique_people_spillovers_weather_and_uncovered_origins(self):
        study = fixtures._study()
        report = common.analyze(study, Rule(), "110010001003")
        self.assertEqual(report["origin"]["scenarios"], {})
        self.assertIsNone(report["origin"]["chosen"])
        self.assertEqual(report["counties"]["09110"]["outside"], 13)
        self.assertEqual(report["totals"]["other_state"], 24)
        self.assertEqual(report["totals"]["vulnerable"], 24)
        self.assertEqual(report["totals"]["single_listing"], 24)
        study.ends[0][3] = study.ends[2][3] = "24031"
        cross = common.analyze(study, Rule(), "110010001001")
        self.assertEqual(cross["totals"]["vulnerable"], 44)
        self.assertEqual(cross["totals"]["additional"], 20)
        self.assertEqual(cross["totals"]["two_counties"], 13)
        self.assertEqual(cross["origin"]["failures"], ["24031"])
        self.assertEqual(cross["service_counties"]["24031"]["outside"], 44)
        self.assertEqual(cross["service_counties"]["11001"]["first_only"], 13)
        for rule in (Rule(drop_county="11001"), Rule(day="2025-01-03", stages="ends", area="DC"),
                     Rule(day="2025-01-04", withhold_unknown=True, drop_county="24031", stages="homes")):
            self.assertEqual(common.analyze(study, rule)["totals"]["covered"],
                             model.analyze(study, rule)["totals"]["after"])
        for area, code in (("11001", "090010001001"), ("US", "unknown"), ("24031", None)):
            with self.assertRaisesRegex(ValueError, "outside scope"):
                common.analyze(study, Rule(area=area), code)

    def test_accounting_rejects_silent_loss(self):
        study = fixtures._study()
        result = common.analyze(study, Rule())
        for change, group in (("lost", "service_counties"), ("vulnerable", "totals"), ("outside", "flows")):
            with self.subTest(field=change):
                row = result[group]
                if group != "totals":
                    row = row["11001"]
                if group == "flows":
                    row = row["09110"]
                row[change] += 1
                with self.assertRaises(ValueError):
                    common._check(result["service_counties"], result["flows"], result["totals"])
                row[change] -= 1


def national(directory, pin, log):
    """Independent complete pair enumeration under the national defaults."""
    app = fixtures.app

    class NationalCounties(unittest.TestCase):
        def test_every_service_and_origin_county(self):
            layers, tables, _, _ = app._read(directory, pin)
            study = app._study(layers, tables, Rule())
            actual = common.analyze(study, Rule())
            # Use raw ranks with the two default screen bits and default attachment caps.
            # No reuse of the optimized transfer, viability or alternate lookup.
            def allowed(r):
                return r[5] & 1 and r[6] is not None and r[6][0] <= 1_000_000

            dest = {i: r[3] for i, r in enumerate(study.ends) if allowed(r)}
            homes = {i: r[3] for i, r in enumerate(study.homes) if allowed(r)}
            self.assertEqual((len(homes), len(dest)), (19726, 591))
            onward = {h: [j for j, _ in study.second.choices(h, 40233) if j in dest] for h in homes}
            services = {k: dict.fromkeys(common.SHOCK, 0) for k in study.counties}
            flows = {}
            origins = {}
            count = 0
            for i, (code, n, _, _) in enumerate(study.points):
                k = study.bridge.get(code, code[:5])
                local = origins.setdefault(k, dict.fromkeys(common.RESIDENCE, 0))
                local["residents"] += n
                local["centers"] += 1
                if study.links[i] is None or study.links[i][0] > 1_000_000:
                    continue
                pairs = [(h, j) for h, _ in study.first.choices(study.offset+i, 16093)
                         for j in onward.get(h, ())]
                if not pairs:
                    continue
                count += len(pairs)
                only = any(len({p[v] for p in pairs}) == 1 for v in (0, 1))
                a, b = pairs[0]
                fails = {homes[a], dest[b]}
                first, second = set(), set()
                for h, j in pairs:
                    first.add(homes[h])
                    second.add(dest[j])
                    fails.intersection_update((homes[h], dest[j]))
                joint = bool(fails) and len(first) > 1 and len(second) > 1
                local["covered"] += n
                local["single_listing"] += n*only
                local["vulnerable"] += n*bool(fails)
                local["additional"] += n*(bool(fails) and not only)
                local["two_counties"] += n*(len(fails) == 2)
                local["joint_only"] += n*joint
                local["outside"] += n*any(c != k for c in fails)
                local["other_state"] += n*any(c[:2] != k[:2] for c in fails)
                for c in {homes[a], dest[b]}:
                    row = flows.setdefault(c, {}).setdefault(k, dict.fromkeys(common.SHOCK, 0))
                    for bucket in (row, services[c]):
                        bucket["affected"] += n
                        if c not in fails:
                            bucket["rerouted"] += n
                            continue
                        bucket["lost"] += n
                        bucket["additional"] += n*(not only)
                        bucket["outside"] += n*(k != c)
                        bucket["other_state"] += n*(k[:2] != c[:2])
                        reason = ("either_alone" if first == second == {c} else "first_only" if first == {c}
                                  else "second_only" if second == {c} else "joint_only")
                        bucket[reason] += n
            self.assertEqual(origins.keys(), actual["counties"].keys())
            self.assertEqual(flows.keys(), actual["flows"].keys())
            for k, row in services.items():
                self.assertEqual(row, actual["service_counties"][k], k)
                self.assertEqual(origins[k], actual["counties"][k], k)
                if k in flows:
                    self.assertEqual(flows[k].keys(), actual["flows"][k].keys())
                    for origin, tally in flows[k].items():
                        cell = actual["flows"][k][origin]
                        self.assertEqual(tally, {key: cell[key] for key in common.SHOCK}, (k, origin))
            observed = dict(residence=len(origins), services=len(services), pairs=count,
                            affected_flows=sum(map(len, flows.values())))
            print(f"All service journeys independently enumerated: {observed}", flush=True)
            expected = dict(residence=3144, services=3144, pairs=31195407, affected_flows=2612)
            self.assertEqual(observed, expected)
            log.events.append(dict(step="National ordered pairs, every county and nonzero flow",
                                   observed=observed, expected=expected))

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalCounties)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        unittest.main(verbosity=2)
    if len(sys.argv) != 4 or sys.argv[1] != "--national":
        sys.exit("Run without arguments or --national DIRECTORY PIN")
    log = fixtures.CommandLog(HERE/"us_journeys.py")
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(CountyLosses)
    suite.addTests(national(Path(sys.argv[2]), sys.argv[3], log))
    sys.exit(log.run_suite(suite, HERE.parent/"target/test-logs/us-journey-counties.jsonl",
                           atlas=sys.argv[3]))
