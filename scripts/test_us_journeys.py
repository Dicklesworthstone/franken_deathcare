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


END_LOSS = "ov:2ff46d35-ba6d-4f1c-a8c8-4c04cf9c790a"
OH, PA, CT = "391650319073", "420912010042", "09001035400"
FL, TX = "120570140071", "480291619021"


def replay(folder, chrome, supplied=None):
    """Run the installed application for every scenario. Check observations before opening Chrome."""

    class NationalJourneys(unittest.TestCase):
        def test_two_stages(self):
            import us_journey_compare as paired
            key = supplied if supplied is not None else site.digest((folder/"index.json").read_bytes())
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                app._read(folder, "0"*64)
            for file in ("journeys.html", "index.html"):
                self.assertLessEqual((folder/file).stat().st_size, app.PAGE_LIMIT)
            header = site.decode(site.checked(folder/"index.json", key))["provenance"]["journeys"]
            self.assertEqual(header["edition"], app._edition())
            self.assertEqual(header["legs_sha256"], app.CAPTURE)
            self.assertEqual(header["shapes_sha256"], app.TRACE_CAPTURE)
            self.assertEqual(header["detail_sha256"], app.trace.CAPTURE)
            self.assertEqual(header["evidence_sha256"], app.LAYERS)
            for name, expected in (("first.bin", (375503, 32788, 23322516)), ("second.bin", (32788, 376243, 17110873))):
                self.assertEqual(tuple(header["files"][name][k] for k in ("rows", "columns", "pairs")), expected)
            reports = {}

            def cli(label, command, *args):
                expected = dict(exit=0, rows=1, stderr="")
                raw, observed, _ = LOG.run("journeys "+label, [command, str(folder), key, *args], expected, 900)
                self.assertEqual(observed, expected, label)
                r = reports[label] = site.decode(raw)
                self.assertEqual(r["network_sha256"], key)
                self.assertEqual(r["journeys"], header)
                self.assertEqual(r["rights"], app.graph.osm.RIGHTS)
                self.assertEqual(r["method"], app.METHOD)
                if command == "analyze":
                    model._balance(r)
                    for group in ("totals", "geography", "classes", "disruption"):
                        for field, count in r[group].items():
                            self.assertEqual(sum(v[group][field] for v in r["counties"].values()), count, field)
                    if r["origin"]:
                        origin = r["origin"]
                        for phase in ("intact", "after"):
                            choice = origin[phase]
                            independent = choice["disjoint"]
                            self.assertEqual(choice["independent"], len(choice["minimum_cut"]))
                            for field in ("home", "end"):
                                self.assertEqual(choice["independent"], len({x[field] for x in independent}))
                        self.assertEqual(origin["after"]["journeys"], origin["interruptions"]["pairs"]["neither"])
                return r

            verified = cli("installed", "verify")
            self.assertEqual((verified["road_file_bytes"], verified["blocks"]), (2789154611, 4510))
            base = cli("base", "analyze", "--origin", OH)
            t = base["totals"]
            self.assertEqual(len(base["counties"]), 3144)
            self.assertEqual([t[v] for v in ("residents", "centers", "direct", "covered", "exposed", "total_saves",
                                             "saved_resident_metres", "bypass", "interstate")],
                             [331449281, 238437, 238437915, 214009524, 44057765, 137585342,
                              347984181947, 10039108, 10563537])
            self.assertEqual([base["geography"][v] for v in model.STAGES],
                             [11761856, 7207887, 2768541, 2690107])
            self.assertEqual([base["classes"][v] for v in model.CATEGORIES],
                             [28743581, 88696176, 0, 6649210, 4299493, 33109062, 169951759])
            self.assertEqual(base["resident_death_weights"]["covered"],
                             dict(lower=16542, upper=2223547, proportional=1830277.199))
            self.assertEqual(base["ends"]["critical"][0]["id"], END_LOSS)
            oh = base["origin"]["intact"]
            self.assertEqual([oh[v] for v in ("journeys", "homes", "ends", "independent")], [6, 6, 1, 1])
            self.assertEqual(oh["minimum_cut"], [oh["selected"]["end"]])
            self.assertIsNone(oh["replace_end"])
            self.assertEqual(base["origin"]["residents"], 8959)
            for end, coverage, exposed in (("ov_cremation", 229004180, 42337314), ("crematorium", 142785909, 76536127),
                                           ("cemetery", 302546324, 21781975), ("ov_cemetery", 224710800, 65674685),
                                           ("usgs_cemetery", 302575422, 21758943)):
                v = cli(end, "analyze", "--end", end)["totals"]
                self.assertEqual((v["covered"], v["exposed"]), (coverage, exposed))
            for name, args, covered in (
                    ("budget", ["--budget", "20"], 180476457),
                    ("local", ["--local"], 207625324),
                    ("wide", ["--start", "ov_extended"], 217757440),
                    ("full", ["--first", "15", "--second", "30"], 236998391),
                    ("tight", ["--cap", "250"], 206761258),
                    ("entry", ["--entry", "no-service", "--origin", TX], 218061585),
                    ("tract", ["--level", "TR", "--entry", "no-service", "--cap", "250", "--origin", CT], 207175452)):
                r = cli(name, "analyze", *args)
                self.assertEqual(r["totals"]["covered"], covered)
            self.assertEqual(reports["local"]["totals"]["interstate"], 0)
            self.assertEqual(reports["tract"]["origin"]["county"], "09190")
            self.assertEqual(reports["tract"]["origin"]["intact"]["journeys"], 20)
            self.assertEqual(reports["tract"]["totals"]["centers"], 83848)
            met = cli("DC only", "analyze", "--area", "DC", "--local")
            self.assertEqual((met["totals"]["covered"], met["totals"]["direct"]), (0, 0))
            lost = cli("single", "analyze", "--remove", END_LOSS)["totals"]
            self.assertEqual([lost[v] for v in ("affected", "lost", "rerouted")], [1757709, 1652398, 105311])
            joint = cli("joint", "analyze", "--area", "42091", "--origin", PA, "--day", "2025-01-25")
            self.assertEqual(joint["disruption"]["joint_only"], 79944)
            proof = joint["origin"]
            self.assertEqual((proof["effect"], proof["residents"]), ("joint_only", 3102))
            self.assertEqual([proof["intact"][k] for k in ("journeys", "homes", "ends", "independent")],
                             [84, 16, 7, 7])
            self.assertEqual(proof["interruptions"]["pairs"], dict(home=36, end=6, both=42, neither=0))
            for stage in ("homes", "ends"):
                r = cli("keep "+stage, "analyze", "--area", "42091", "--origin", PA, "--day", "2025-01-25",
                        "--stages", "ends" if stage == "homes" else "homes")
                self.assertIsNotNone(r["origin"]["after"]["selected"])
            manual = cli("layered", "analyze", "--area", "IN", "--remove", END_LOSS, "--drop-county", "18097",
                         "--day", "2025-01-23", "--stages", "homes", "--year", "2021")
            self.assertEqual(manual["inventory"]["ends"]["removed"], 1)
            self.assertEqual(manual["inventory"]["ends"]["regional"], 0)
            self.assertGreater(manual["inventory"]["homes"]["regional"], 0)
            for name, args, day, loss, unknown, any_day in (
                    ("cold", [], "2025-01-23", 88436462, 96856079, 107734084),
                    ("snow", ["--snow-mm", "150"], "2025-11-30", 14511741, 34877293, 58627261)):
                calendar = cli(name+" year", "calendar", *args)
                self.assertEqual(len(calendar["days"]), 365)
                self.assertEqual(calendar["peak"]["lost"], day)
                self.assertEqual(calendar["totals"]["ever_lost"], any_day)
                self.assertEqual(calendar["totals"]["resident_days"], sum(d["lost"] for d in calendar["days"]))
                for d in calendar["days"]:
                    self.assertLessEqual(d["lost"], d["lost_including_unknown"])
                    self.assertEqual(d["lost"], sum(d[k] for k in model.STAGES))
                peak = cli(name, "analyze", "--day", day, *args)
                self.assertEqual(peak["totals"]["lost"], loss)
                daily = next(d for d in calendar["days"] if d["day"] == day)
                self.assertEqual((daily["lost"], daily["lost_including_unknown"]), (loss, unknown))
                self.assertEqual(daily["rerouted"], peak["totals"]["rerouted"])
                for k in model.STAGES:
                    self.assertEqual(daily[k], peak["disruption"][k])
            strict = cli("strict", "analyze", "--day", "2025-01-23", "--withhold-unknown")
            self.assertEqual(strict["totals"]["lost"], 96856079)
            self.assertEqual(reports["cold year"]["peak"]["joint_only"], "2025-01-25")
            self.assertEqual(reports["cold year"]["days"][24]["joint_only"], 1076232)
            for name, args, values in (
                    ("vs entry", ["--entry", "no-service", "--origin", TX],
                     [113113059, 274637, 4326698, 212666534, 1063044, 5309]),
                    ("vs total", ["--priority", "total"], [117439757, 0, 0, 76424182, 137585342, 0]),
                    ("vs states", ["--cap", "250", "--entry", "no-service", "--reference", '{"local":true}'],
                     [114851818, 8826992, 8972139, 193971027, 4825849, 1456])):
                compared = cli(name, "compare", *args)
                self.assertEqual(compared["comparison"], paired.METHOD)
                self.assertEqual([compared["totals"][k] for k in paired.OUTCOMES], values)
            self.assertEqual(reports["vs entry"]["origin"]["outcome"], "no_common_pair")
            self.assertIsNone(reports["vs entry"]["origin"]["common"])
            peak = cli("allocation", "capacity", "--day", "2025-01-23", "--focus", "PA")
            self.assertEqual(peak["totals"]["reachable"], reports["cold"]["totals"]["rerouted"])
            self.assertEqual([s["recovered"] for s in peak["scenarios"]], [263005, 900813, 1691399, 2397423, 3358237])
            self.assertEqual(peak["scenarios"][2]["focus_recovered"], dict(lower=168430, upper=249153))
            self.assertEqual(peak["scenarios"][2]["coupling_gap"], 2018208)
            for row in peak["scenarios"]:
                self.assertEqual(row["recovered"], row["min_cut"])
            local = cli("allowance", "capacity", "--remove", END_LOSS, "--reserve", "500", "--growth", "15",
                        "--area", "IN", "--focus", "18097")
            self.assertLessEqual(local["scenarios"][0]["recovered"], local["totals"]["reachable"])
            for name, code, way, distance, count, alt in (
                    ("detour", FL, 763602322, 41891, 3, 39930), ("both ways", FL, 10978146, None, 2, 39930),
                    ("one end", OH, 542874375, None, 5, 36696)):
                r = cli(name, "trace", "--origin", code, "--avoid-way", str(way), "--reconsider", "--geometry")
                self.assertEqual(r["after"]["total_m"], distance)
                self.assertEqual(r["alternatives"]["remaining_first_stops"], count)
                self.assertEqual(r["alternatives"]["selected"]["total_m"], alt)
                self.assertEqual(r["intact"]["shared_um"], 245241637 if code == FL else 0)
                for v in r["after"]["legs"]:
                    if v:
                        self.assertEqual(v["road_um"], sum(a["micrometres"] for a in v["arcs"]))
                        self.assertFalse(any(a["way"] == way for a in v["arcs"]))
            import us_journey_impact as impact
            from test_us_journey_impact import LEWERS
            self.assertEqual(header["way_index"]["sha256"], app.ways.PIN)
            self.assertEqual(header["way_index"]["bytes"], 16977596)
            road_fl = ["--avoid-way", "10978146"]
            road_oh = ["--avoid-way", "542874375", "--avoid-way", "702324593"]
            combination = [*road_fl, "--remove", LEWERS]
            road_nc = ["--avoid-way", "16676785"]
            palmetto = "ov:ddcea681-0b1c-443c-819e-bc1488b7fd21"
            shared_nc = [*road_nc, "--remove", palmetto]
            for name, args, values in (
                    ("road Florida", [*road_fl, "--origin", FL], [4915, 0, 45403, 0, 139588, 70228]),
                    ("road joint", [*combination, "--origin", "120570141192"], [75143, 70228, 29631, 0, 139588, 22154]),
                    ("road Ohio", [*road_oh, "--origin", OH], [0, 0, 41779, 433081, 294309, 0]),
                    ("road cold", [*road_oh, "--origin", OH, "--day", "2025-01-23"], [0, 0, 0, 198705, 21369, 0]),
                    ("road Carolinas", [*road_nc, "--origin", "371190059261"], [0, 0, 0, 12313, 4828, 4828]),
                    ("road Palmetto", [*shared_nc, "--origin", "371190059261"], [4828, 4828, 0, 5244, 4828, 0]),
                    ("road tracts", [*combination, "--area", "12057", "--level", "TR", "--entry", "no-service",
                                     "--priority", "total", "--local", "--budget", "25"],
                     [47679, 39178, 0, 0, 82492, 34813]),
                    ("road border", [*road_oh, "--area", "OH", "--level", "TR", "--entry", "no-service",
                                     "--priority", "total", "--local", "--budget", "25"],
                     [28442, 0, 120269, 210857, 402523, 0])):
                r = cli(name, "impact", *args)
                self.assertEqual(r["experiment"], impact.METHOD)
                self.assertEqual([r["totals"][k] for k in ("lost", "joint_only", "switched", "detour",
                                                            "fewer", "newly_exposed")], values)
                for k in impact.STAT:
                    self.assertEqual(r["totals"][k], sum(row[k] for row in r["counties"].values()))
                if r["origin"]:
                    info = r["origin"]
                    self.assertEqual(info["combined"]["pairs"], info["proof"]["journeys"])
                    self.assertEqual(info["combined"]["selected"], info["proof"]["selected"])
                    self.assertEqual(info["combined"]["pairs"], sum(x["choices"] for x in info["best_by_first"]))
                    self.assertEqual(info["proof"]["independent"], len(info["proof"]["minimum_cut"]))
            florida = reports["road Florida"]
            self.assertEqual((len(florida["counties"]), len(florida["changed_centers"])), (3144, 46))
            self.assertEqual((florida["totals"]["intact_pairs"], florida["totals"]["combined_pairs"]),
                             (31195407, 31195269))
            self.assertEqual(florida["totals"]["intact_single"], t["exposed"])
            self.assertEqual(florida["origin"]["combined"]["selected"], reports["both ways"]["alternatives"]["selected"])
            self.assertEqual(florida["dependencies"]["homes"][0]["id"], LEWERS)
            self.assertEqual(florida["dependencies"]["homes"][0]["joint_only"], reports["road joint"]["totals"]["joint_only"])
            self.assertEqual(reports["road joint"]["origin"]["loss"], "joint_only")
            self.assertEqual(reports["road joint"]["origin"]["road_stage"], "either_leg")
            self.assertEqual(reports["road cold"]["totals"]["listings"], reports["cold"]["totals"]["after"])
            self.assertEqual(reports["road Ohio"]["origin"]["combined"]["selected"]["total_m"], 38082)
            self.assertEqual(reports["road border"]["totals"]["one_left"], 12821)
            shared = reports["road Carolinas"]
            self.assertEqual(shared["dependencies"]["homes"][0]["id"], palmetto)
            self.assertEqual(shared["origin"]["combined"]["selected"]["total_m"], 39420)
            self.assertEqual(shared["origin"]["proof"]["independent"], 1)
            self.assertEqual(reports["road Palmetto"]["origin"]["loss"], "joint_only")
            self.assertEqual(reports["road Palmetto"]["origin"]["road_stage"], "first_only")
            no_demand = cli("road Carolinas room", "capacity", *road_nc)
            self.assertEqual(no_demand["totals"]["displaced"], 0)
            self.assertEqual(no_demand["threshold"]["growth_pct"], 0)
            self.assertIsNone(no_demand["threshold"]["last_insufficient"])
            self.assertEqual(no_demand["threshold"]["attainable"]["min_cut"], 0)
            for name, args, extent, recoveries, pct, delta in (
                    ("road Palmetto", shared_nc, 76362, [0, 38917, 69293, 69293, 69293], 25, 1474),
                    ("road Florida", [*road_fl, "--focus", "12057"], 50318, [0, 21716, 39360, 45403, 45403], 37, 53),
                    ("road joint", combination, 104774, [0, 16271, 29631, 29631, 29631], 19, 342),
                    ("road Ohio", [*road_oh, "--focus", "39165"], 41779, [0, 32004, 41779, 41779, 41779], 14, 171)):
                alloc = cli(name+" room", "capacity", *args)
                geo = reports[name]["totals"]
                self.assertEqual(alloc["totals"]["displaced"], extent)
                self.assertEqual(alloc["totals"]["geographic_loss"], geo["intact"]-geo["combined"])
                self.assertEqual(alloc["search"], reports[name]["search"])
                self.assertEqual([s["recovered"] for s in alloc["scenarios"]], recoveries)
                self.assertEqual([s["min_cut"] for s in alloc["scenarios"]], recoveries)
                self.assertEqual(alloc["threshold"]["growth_pct"], pct)
                self.assertEqual(alloc["threshold"]["last_insufficient"]["shortfall"], delta)
                self.assertEqual(alloc["threshold"]["attainable"]["min_cut"], alloc["totals"]["reachable"])
            from test_us_journey_impact import REGIONS
            self.assertEqual([v["way"] for v in reports["road Ohio"]["exclusions"]], list(REGIONS[1][0]))
            import us_journey_counties as counties
            sweep = cli("counties", "county-loss", "--origin", "420034090013")
            self.assertEqual(sweep["experiment"], counties.METHOD)
            self.assertEqual([sweep["totals"][k] for k in counties.RESIDENCE], [
                331449281, 238437, 214009524, 44057765, 136922037, 92864272,
                17933326, 31289642, 4661699, 2817929])
            self.assertEqual((len(sweep["service_counties"]), len(sweep["counties"]), len(sweep["flows"]),
                              sum(map(len, sweep["flows"].values()))), (3144, 3144, 795, 2612))
            self.assertEqual(sweep["origin"]["failures"], ["42003"])
            joint_case = sweep["origin"]["scenarios"]["42003"]
            self.assertEqual(joint_case["effect"], "joint_only")
            self.assertEqual(joint_case["remove_homes"]["total_m"], 21115)
            self.assertEqual(joint_case["remove_ends"]["total_m"], 54618)
            self.assertIsNone(joint_case["remove_both"])
            for fips in ("42003", "48201"):
                full = cli("loss "+fips, "analyze", "--drop-county", fips)
                for group, fields in (("totals", ("affected", "rerouted", "lost")), ("disruption", model.STAGES)):
                    for k in fields:
                        self.assertEqual(full[group][k], sweep["service_counties"][fips][k])
                        for home, actual in full["counties"].items():
                            self.assertEqual(actual[group][k], sweep["flows"][fips].get(home, {}).get(k, 0))
            self.assertEqual(sweep["service_counties"]["48201"]["outside"], 1727939)
            self.assertEqual(sweep["service_counties"]["42003"]["joint_only"], 306349)
            shocked = cli("counties cold", "county-loss", "--day", "2025-01-23")
            self.assertEqual(shocked["totals"]["covered"], reports["cold"]["totals"]["after"])
            self.assertEqual(shocked["totals"]["additional"], 67247225)
            border = cli("counties local", "county-loss", "--local")
            self.assertEqual(border["totals"]["other_state"], 0)
            self.assertEqual(border["totals"]["vulnerable"], 137953343)
            limited = cli("counties budget", "county-loss", "--area", "TX", "--level", "TR",
                          "--priority", "total", "--entry", "no-service", "--end", "cemetery", "--budget", "20")
            self.assertEqual(limited["totals"]["additional"], 17983021)
            import us_journey_footprint as nearby
            co = "081230021051"
            circles = cli("circles", "radius-loss", "--origin", co)
            self.assertEqual(circles["experiment"], nearby.METHOD)
            self.assertEqual(circles["totals"]["covered"], t["covered"])
            self.assertEqual(circles["totals"]["single_listing"], t["exposed"])
            self.assertEqual([row["additional"] for row in circles["totals"]["by_radius"]],
                             [24517, 488337, 567513, 1485873, 9194274, 33455516, 169932898])
            self.assertEqual(circles["additional_examples"][2], dict(code=co, residents=5543, radius_m=250, stop=1))
            proof, other = circles["origin"]["after"]["footprints"]
            self.assertEqual((proof["radius_m"], other["radius_m"], proof["effect"]), (250, 308, "first_only"))
            self.assertEqual(proof["remaining"], [4, 4, 0, 0, 0, 0, 0])
            anchor = proof["anchor"]["id"]
            self.assertEqual(anchor, "ov:77ba4dfd-5c48-40df-ab55-3b31221bd067")
            for m, lost, rerouted, count in ((249, 280576, 254356, 1), (250, 391562, 143370, 0)):
                case = cli(f"circle {m}", "analyze", "--origin", co, "--drop-at", anchor, "--radius-m", str(m))
                self.assertEqual(case["circle"], dict(proof["anchor"], radius_m=m, stages="both",
                                                       sphere_m=6371008.8, inclusive=True))
                self.assertEqual((case["totals"]["lost"], case["totals"]["rerouted"]), (lost, rerouted))
                self.assertEqual(case["origin"]["after"]["journeys"], count)
                if m == 249:
                    self.assertEqual(case["origin"]["after"]["selected"], proof["last_pair"])
                else:
                    self.assertEqual(case["origin"]["effect"], proof["effect"])
            fl = "120210104241"
            zero = cli("circle zero", "analyze", "--origin", fl, "--drop-at",
                       "ov:538d37cb-2879-4922-8efa-0f1b78dcf6fc", "--radius-m", "0")
            self.assertEqual((zero["inventory"]["homes"]["circle"], zero["inventory"]["ends"]["circle"]), (2, 0))
            self.assertEqual((zero["totals"]["lost"], zero["totals"]["rerouted"]), (14447, 48895))
            self.assertEqual(zero["origin"]["intact"]["independent"], 2)
            self.assertEqual(zero["origin"]["after"]["journeys"], 0)
            large = cli("circles budget", "radius-loss", "--area", "TX", "--level", "TR",
                        "--priority", "total", "--entry", "no-service", "--end", "cemetery", "--budget", "20")
            self.assertEqual(large["totals"]["covered"], limited["totals"]["covered"])
            self.assertEqual([v["additional"] for v in large["totals"]["by_radius"]],
                             [0, 32899, 68913, 628713, 3642699, 7148784, 25212746])
            winter = cli("circles cold", "radius-loss", "--day", "2025-01-23")
            self.assertEqual(winter["totals"]["covered"], shocked["totals"]["covered"])
            self.assertEqual(winter["totals"]["single_listing"], shocked["totals"]["single_listing"])
            self.assertEqual([v["additional"] for v in winter["totals"]["by_radius"]],
                             [19512, 1093092, 1154065, 1481170, 5888495, 22425563, 94978981])
            if chrome:
                import test_us_journey_browser
                for step, observed, expected in test_us_journey_browser.browser(folder, reports):
                    LOG.events.append(dict(step="Chrome journeys "+step, observed=observed, expected=expected))
                    self.assertEqual(observed, expected, step)

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalJourneys)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(JourneyTests)
    args = sys.argv[1:]
    if not args:
        sys.exit(int(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful()))
    import test_us_journey_compare as compare
    import test_us_journey_capacity as capacity
    import test_us_journey_trace as geometry
    import test_us_journey_counties as county
    import test_us_journey_footprint as nearby
    import test_us_journey_impact as impact
    import test_us_journey_ways as ways
    for tests in (compare.PairedReach, capacity.CapacityInputs, geometry.RoadInspection, county.CountyLosses,
                  nearby.Circles, impact.ImpactInputs, ways.DirectoryInputs):
        suite.addTests(unittest.defaultTestLoader.loadTestsFromTestCase(tests))
    suite.addTests(impact.spatial_tests())
    suite.addTests(ways.spatial_tests())
    chrome = args[-1] == "--chrome"
    if chrome:
        args = args[:-1]
    metadata = dict(chrome=chrome, legs=app.CAPTURE, shapes=app.TRACE_CAPTURE, graph=app.trace.CAPTURE,
                    way_index=app.ways.PIN)
    if len(args) == 3 and args[0] == "--verify":
        suite.addTests(replay(Path(args[1]), chrome, args[2]))
        sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-journeys-verify.jsonl",
                               index_sha256=args[2], **metadata))
    if len(args) != 6:
        sys.exit("Run with --verify DIRECTORY PIN [--chrome] or RUN MAP MAP_PIN PLACES PLACES_PIN NEW [--chrome]")
    import test_us_roads as old
    root, mapping, map_pin, source, pin, output = args
    target = Path(output)
    LOG.events = old.LOG.events
    old.previous.LOG = old.LOG
    suite.addTests(old.previous.spatial_tests())
    suite.addTests(old.previous.replay(Path(root), (Path(mapping), map_pin), (Path(source), pin), target,
                                       chrome, builder="us_journeys"))
    suite.addTests(old.winter.replay(target, chrome))
    suite.addTests(old.payroll.replay(target, chrome))
    suite.addTests(old.service.replay(target, chrome))
    suite.addTests(old.replay(target, chrome))
    suite.addTests(replay(target, chrome))
    sys.exit(LOG.run_suite(suite, HERE.parent/"target/test-logs/us-journeys.jsonl",
                           workforce=old.payroll.labor.CAPTURE, places_sha256=pin, map_sha256=map_pin, **metadata))
