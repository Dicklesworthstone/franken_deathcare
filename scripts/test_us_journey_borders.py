"""Choose a cross-border example from intact coverage alone. Check measured losses on the original roads."""
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_us_journeys as fixtures
import test_us_journey_impact as oracle
import us_journey_impact as impact
import us_journey_model as model
import us_journeys as app


def _crossings(study):
    """Read default 1 km entry rows directly. The two leg bounds imply the total bound."""
    transfers = {h: {j for j, _ in study.second.choices(h, 40233) if study.ends[j][5] & 1}
                 for h, home in enumerate(study.homes) if home[5] & 1}
    found = []
    for i, (code, residents, *_) in enumerate(study.points):
        eligible = [h for h, _ in study.first.choices(i+study.offset, 16093) if transfers.get(h)]
        if len(eligible) != 2 or any(study.homes[h][2] == model.site.STATES[code[:2]] for h in eligible):
            continue
        # Two nonempty sets admit distinct representatives iff their union contains two IDs.
        if len(transfers[eligible[0]] | transfers[eligible[1]]) >= 2:
            found.append((code, residents))
    return sorted(found, key=lambda item: (-item[1], item[0]))


def _longest(arcs):
    lengths = {}
    for arc in arcs:
        way = arc["way"]
        lengths[way] = lengths.get(way, 0)+arc["micrometres"]
    return min(lengths, key=lambda k: (-lengths[k], k)), lengths


class Selection(unittest.TestCase):
    def test_sum_first_leg_pieces_then_break_ties_by_id(self):
        arcs = [dict(way=i, micrometres=d) for i, d in [(4, 31), (5, 91), (6, 90), (4, 60)]]
        self.assertEqual(_longest(arcs), (4, {4: 91, 5: 91, 6: 90}))
        self.assertEqual(_longest(reversed(arcs))[0], 4)


def _national(graph, graph_pin, folder, pin, log):
    class BorderJourneys(unittest.TestCase):
        def record(self, step, observed, expected, **details):
            log.events.append(dict(step=step, observed=observed, expected=expected, **details))
            self.assertEqual(observed, expected, step)

        def test_shared_road_on_two_disjoint_cross_border_pairs(self):
            layers, tables, _, info, directory = app._read_all(folder, pin)
            rule = model.Rule()
            self.assertEqual(rule.limits, (16093, 40233, 72420))
            s = app._study(layers, tables, rule)
            eligible = _crossings(s)
            code, residents = eligible[0]
            self.record("Default cross-border alternatives before any road loss",
                        [len(eligible), sum(n for _, n in eligible), code, residents],
                        [8, 15980, "371190059261", 4828], candidates=eligible)
            with app.trace.open_graph(folder/app.trace.FILE, info) as reader:
                preferred = app.trace.trace(reader, s, rule, code, detailed=True)
                way, lengths = _longest(preferred["intact"]["legs"][0]["arcs"])
                self.record("Greatest total first-leg length by way ID", [way, lengths[way]],
                            [16676785, 969416669])
                selected, off, _ = model._scenario(s, rule)
                transfers, _, _ = model._transfers(s, rule, selected, off)
                i, county, state = next(row for row in s.scope(rule) if s.points[row[0]][0] == code)
                self.assertEqual((county, state), ("37119", "NC"))
                entries = list(model._entries(s, rule, selected, i, state, rule.limits[0]))
                choices, _ = model._routes(s, entries, transfers, rule, off)
                pairs = choices["disjoint"]
                self.assertEqual((choices["journeys"], len(pairs)), (4, 2))
                for key in ("home", "end"):
                    self.assertEqual(len({p[key] for p in pairs}), 2)
                distances = []
                for p in pairs:
                    trips = app.trace.trace(reader, s, rule, code, p["home"], p["end"], detailed=True)
                    _, pieces = _longest(trips["intact"]["legs"][0]["arcs"])
                    distances.append([trips["intact"]["total_m"], pieces[way]])
                self.record("Pairs with distinct stops use the same way", sorted(distances),
                            [[37621, 969416669], [45410, 969416669]])
                home_ids = {p["home"] for p in pairs}
                self.assertEqual({r[2] for r in s.homes if r[0] in home_ids}, {"SC"})
                local = model.Rule(local=True)
                local_legs = model._entries(s, local, selected, i, state, local.limits[0])
                self.assertFalse(any(h in transfers for h, _ in local_legs))

                # A failure of the original geometry check invalidates the example, even
                # if the nationwide counts happen to match.
                index = app.graph.manifest(graph, graph_pin)
                removed = (way,)
                expected, checks = oracle.raw_changes(graph, index, s, removed, (35.075, -81.003), 2000)
                self.record("Original geometry in the Carolinas", checks,
                            [dict(rows=264, baseline=2189, after=2188, changed=4),
                             dict(rows=72, baseline=143, after=143, changed=0)])
                closure = app.ways.Closures(reader, directory, removed, max(rule.limits[:2]))
                incoming, onward, _ = impact._patches(s, rule, list(s.scope(rule)), selected, transfers, closure)
                self.assertEqual([incoming, onward], expected)
                roads = impact.analyze(reader, directory, s, rule, removed, code)
                changed = sorted([r["code"], r["residents"], r["combined"]["selected"]["total_m"]]
                                 for r in roads["changed_centers"])
                self.record("All changed centers and complete trip lengths", changed,
                            [["371190059081", 2241, 41250], ["371190059102", 2906, 38624],
                             ["371190059261", 4828, 39420], ["371190059262", 2338, 38911]])
                self.record("Lost one independent backup without losing coverage",
                            [roads["totals"][k] for k in ("lost", "switched", "detour", "fewer", "newly_exposed")],
                            [0, 0, 12313, 4828, 4828])
                self.assertEqual(roads["origin"]["combined"]["pairs"], 2)
                only = preferred["selected"]["home"]
                self.assertEqual(roads["origin"]["proof"]["minimum_cut"], [only])
                dependency, = roads["dependencies"]["homes"]
                self.assertEqual(dependency["id"], only)
                self.record("Dependence on one first stop after the detour",
                            [dependency[k] for k in ("before", "overlap", "after", "joint_only")],
                            [2241, 0, 7069, 4828])
                room = impact.recovery(reader, directory, s, rule, removed, [0, 25], 0, None)
                self.assertEqual(room["totals"]["displaced"], 0)
                self.assertEqual(room["threshold"]["growth_pct"], 0)
                self.assertIsNone(room["threshold"]["last_insufficient"])

                combined = model.Rule(remove=(only,))
                report = impact.analyze(reader, directory, s, combined, removed, code)
                self.assertEqual(report["origin"]["loss"], "joint_only")
                self.assertEqual(report["origin"]["road_stage"], "first_only")
                self.assertEqual(report["totals"]["joint_only"], dependency["joint_only"])
                self.record("Combined losses, and added loss versus suspending the listing alone",
                            [report["totals"][k] for k in ("listings_only", "joint_only", "lost", "detour")],
                            [2241, 4828, 4828, 5244])
                curve = impact.recovery(reader, directory, s, combined, removed, [0, 10, 25, 50, 100], 0, None)
                self.record("National assignments, displacement and shortfall at 24 percent",
                            [curve["totals"][k] for k in ("covered", "displaced", "geographic_loss", "reachable")]
                            + [curve["threshold"]["last_insufficient"]["shortfall"]],
                            [214009524, 76362, 7069, 69293, 1474])
                suspended = {h for h, row in enumerate(s.homes) if row[0] == only}
                self.assertEqual(len(suspended), 1)
                witness = oracle.population(self, s, expected, report, suspended, curve)
                self.record("All intact and surviving pairs and independent allowance optima", witness,
                            dict(centers=238437, pairs=31195407, counties=3144, lost=4828,
                                 joint_only=4828, switched=0, detour=5244,
                                 capacity=dict(variables=217, constraints=38, checked=6,
                                               threshold=25, recovered_at_25=69293)))

    return unittest.defaultTestLoader.loadTestsFromTestCase(BorderJourneys)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(Selection)
    if len(sys.argv) == 1:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    if len(sys.argv) != 6 or sys.argv[1] != "--national":
        sys.exit("Run with no arguments or --national ROAD_GRAPH PIN ATLAS PIN")
    runner = fixtures.CommandLog(HERE/"us_journeys.py")
    source, source_key, atlas, atlas_key = sys.argv[2:]
    suite.addTests(_national(Path(source), source_key, Path(atlas), atlas_key, runner))
    sys.exit(runner.run_suite(suite, HERE.parent/"target/test-logs/us-journey-borders.jsonl",
                              graph=source_key, index_sha256=atlas_key))
