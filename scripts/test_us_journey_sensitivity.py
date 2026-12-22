"""Cross-check sensitivity memberships against separate, pinned, single-rule road assessments."""
from collections import Counter, defaultdict
import csv
import io
from itertools import combinations, product
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/"planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_journey_sensitivity as sweep
from us_journeys import lab, model, site


class SensitivityTests(unittest.TestCase):
    def test_fixed_shock_and_eight_distinct_assumptions(self):
        base = model.Rule(level="TR", area="12057", day="2025-01-23", remove=("id",),
                          local=True, withhold_unknown=True)
        cases = list(sweep._rules(base))
        self.assertEqual((len(set(cases)), cases[0]), (8, base))
        self.assertEqual({(r.cap, r.entry, r.first, r.second) for r in cases},
                         {(c, e, a, b) for c, e, (a, b) in product(
                             (250, 1000), ("nearest", "no-service"), ((10, 25), (15, 30)))})
        for r in cases:
            for k, v in vars(base).items():
                if k not in {"cap", "entry", "first", "second"}:
                    self.assertEqual(getattr(r, k), v)

    def test_every_subset_and_one_factor_contrast(self):
        # Each of the 256 subsets of an eight-case design gets a different resident weight.
        roster = {n: (n % 3, n+1) for n in range(256)}
        groups = {i: {n for n in roster if n & (1 << i)} for i in range(8)}

        def weight(indices):
            return sum(n+1 for n in indices)

        result = sweep._summarize(roster, {n: n for n in roster if n}, weight(roster))
        self.assertEqual(result["centers_by_frequency"], [1, 8, 28, 56, 70, 56, 28, 8, 1])
        self.assertEqual(result["residents_by_frequency"],
                         [weight(n for n in roster if sum(n in s for s in groups.values()) == k) for k in range(9)])
        self.assertEqual((result["any"], result["every"]), (weight(set.union(*groups.values())), 256))
        for county, item in result["counties"].items():
            self.assertEqual(item["any"], weight(n for n in range(1, 256) if n % 3 == county))
            self.assertEqual(item["every"], 256 if county == 0 else 0)
        pairs = result["comparisons"]
        self.assertEqual(Counter(c["factor"] for c in pairs), {k: 4 for k in sweep.FACTORS})
        for row in pairs:
            i, j = row["left"]-1, row["right"]-1
            self.assertEqual((i ^ j), {"approach_metres": 4, "center_entry": 2, "leg_limits": 1}[row["factor"]])
            a, b = groups[i], groups[j]
            self.assertEqual([row[k] for k in ("only_left", "only_right", "both")],
                             [weight(a-b), weight(b-a), weight(a & b)])

    def test_no_change_and_membership_refusals(self):
        roster = {"a": ("12057", 10)}
        empty = sweep._summarize(roster, {}, 10)
        self.assertEqual((empty["any"], empty["every"], empty["residents_by_frequency"]), (0, 0, [10]+[0]*8))
        self.assertEqual(len(empty["comparisons"]), 12)
        for bad in ({"z": 1}, {"a": 0}, {"a": -1}, {"a": True}, {"a": 256}):
            with self.assertRaises(ValueError):
                sweep._summarize(roster, bad, 10)
        with self.assertRaises(ValueError):
            sweep._summarize(roster, {"a": 1}, 9)
        for ways in ([], [0], [-1], [2**32], [1.5], [True], [2, 2]):
            with self.assertRaisesRegex(ValueError, "distinct mapped ways"):
                sweep.analyze(HERE, "0"*64, ways)

    def test_pair_loss_partition_and_ties(self):
        base = set(range(4))
        subsets = [{i for i in base if mask & (1 << i)} for mask in range(16)]
        for roads, listings in product(subsets, repeat=2):
            t = dict(intact_pairs=4, roads_pairs=len(roads), listings_pairs=len(listings),
                     combined_pairs=len(roads & listings), switched=0, detour=0)
            self.assertEqual(sweep._pair_losses(t), dict(
                surviving=len(roads & listings), roads_only=len(listings-roads), listings_only=len(roads-listings),
                either_alone=len(base-(roads | listings)), same_pairs=roads == listings,
                same_pairs_and_trips=roads == listings))
        # Same feasible set can still yield different chosen IDs or different distances.
        t = dict(intact_pairs=4, roads_pairs=3, listings_pairs=3, combined_pairs=3, switched=0, detour=0)
        for k in ("switched", "detour"):
            row = sweep._pair_losses({**t, k: 5})
            self.assertTrue(row["same_pairs"])
            self.assertFalse(row["same_pairs_and_trips"])
        for bad in (0, 4, -1):
            with self.assertRaisesRegex(ValueError, "surviving pairs"):
                sweep._pair_losses(dict(t, combined_pairs=bad))

    def test_reject_mismatched_parents_including_planning_regions(self):
        rosters = {"BG": {"090010354001": ("09190", 12)}, "TR": {"09001035400": ("09190", 11)}}
        with self.assertRaisesRegex(ValueError, "population"):
            sweep._cross_scale({}, rosters)
        for bad in ({}, {"09001035400": ("09001", 12)}, {"09001035401": ("09190", 12)}):
            with self.assertRaisesRegex(ValueError, "outside"):
                sweep._cross_scale({}, dict(rosters, TR=bad))

    def test_cross_scale_uses_residents_once(self):
        bg = {"120570140021": ("12057", 2), "120570140022": ("12057", 7), "120570140031": ("12057", 4)}
        tr = {"12057014002": ("12057", 9), "12057014003": ("12057", 4)}
        groups = {"120570140021": [1], "120570140031": list(range(1, 9))}
        tracts = {"12057014002": [2], "12057014003": list(range(1, 9))}

        def measure(roster, memberships):
            cases = []
            for j in range(1, 9):
                n = sum(roster[c][1] for c, rows in memberships.items() if j in rows)
                events = {k: n for k in sweep.EVENTS if k != "road_loss_alone"}
                cases.append(dict(totals=dict(events, intact=13, roads=13-n)))
            members = {k: dict(events={e: rows for e in sweep.EVENTS}) for k, rows in memberships.items()}
            freq = Counter()
            for code, (_, n) in roster.items():
                freq[len(memberships.get(code, []))] += n
            return dict(members=members, cases=cases,
                        events={e: dict(residents_by_frequency=[freq[k] for k in range(9)]) for e in sweep.EVENTS})

        levels = {"BG": measure(bg, groups), "TR": measure(tr, tracts)}
        cross = sweep._cross_scale(levels, {"BG": bg, "TR": tr})
        self.assertEqual((cross["residents"], cross["block_groups"], cross["tracts"]), (13, 3, 2))
        for item in cross["events"].values():
            self.assertEqual((item["any"], item["every"]), (13, 4))
            self.assertEqual(item["residents_by_frequency"][0][1], 7)
            self.assertEqual(item["residents_by_frequency"][1][1], 2)
            self.assertEqual(item["comparisons"][0], dict(case=1, only_block_group=2, only_tract=0, both=4, neither=7))
            self.assertEqual(item["comparisons"][1], dict(case=2, only_block_group=0, only_tract=9, both=4, neither=0))
        levels["TR"]["events"]["lost"]["residents_by_frequency"][1] += 1
        with self.assertRaisesRegex(ValueError, "frequency"):
            sweep._cross_scale(levels, {"BG": bg, "TR": tr})


def _classify(center):
    # Read all four route results directly. Do not use the case's effect or cause labels.
    base, listed, roads, both = [center[k] for k in ("intact", "listings", "roads", "combined")]
    a, b, r, z = [v["selected"] for v in (base, listed, roads, both)]
    if a and not r:
        yield "road_loss_alone"
    if b and not z:
        yield "lost"
        if r:
            yield "joint_only"
    if b and z:
        if (b["home"], b["end"]) != (z["home"], z["end"]):
            yield "switched"
        elif z["total_m"] > b["total_m"]:
            yield "detour"
        if (both["first_stops"] == 1 or both["single_end"]) and listed["first_stops"] > 1 and not listed["single_end"]:
            yield "newly_exposed"
    if listed["pairs"] > both["pairs"]:
        yield "fewer"


def _check_pair_losses(test, single):
    # Every pair lost to roads appears at a changed center. Count them there,
    # then subtract the intersection from the national listing loss.
    t = single["totals"]
    road = common = 0
    for center in single["changed_centers"]:
        initial, listed, altered, both = (center[k]["pairs"] for k in ("intact", "listings", "roads", "combined"))
        road += listed-both
        common += (initial-altered)-(listed-both)
    listing = t["intact_pairs"]-t["listings_pairs"]-common
    test.assertEqual(road+listing+common, t["intact_pairs"]-t["combined_pairs"])
    same = road == listing == 0
    same_trips = same and all(c["listings"]["selected"] == c["roads"]["selected"] for c in single["changed_centers"])
    return dict(surviving=t["combined_pairs"], roads_only=road, listings_only=listing, either_alone=common,
                same_pairs=same, same_pairs_and_trips=same_trips)


def _check_census(test, data, directory):
    # Parse both pinned Census files directly. Rebuild every comparison from explicit resident sets.
    cross = data["cross_scale"]
    population = {}
    for level in ("BG", "TR"):
        raw = site.checked(directory/("CenPop2020_Mean_"+level+".txt"), lab.FILES[level][1])
        values = {}
        for row in csv.DictReader(io.StringIO(raw.decode("utf-8-sig"))):
            n = int(row["POPULATION"])
            if row["STATEFP"] == "72" or not n:
                continue
            code = row["STATEFP"]+row["COUNTYFP"]+row["TRACTCE"]+row.get("BLKGRPCE", "")
            test.assertNotIn(code, values)
            values[code] = n
        test.assertEqual(site.digest(site.encoded(values)), cross["population_sha256"][level])
        population[level] = values
    groups = population["BG"]
    children = defaultdict(set)
    for code in groups:
        children[code[:-1]].add(code)

    def weight(codes):
        return sum(groups[c] for c in codes)

    test.assertEqual({k: weight(v) for k, v in children.items()}, population["TR"])
    test.assertEqual([cross[k] for k in ("residents", "block_groups", "tracts")], [331449281, 238437, 83848])
    for key in sweep.EVENTS:
        row = cross["events"][key]
        members = data["levels"]
        group_sets, tract_sets = [], []
        for j in range(1, 9):
            a = {c for c, m in members["BG"]["members"].items() if j in m["events"].get(key, [])}
            b = {c for t, m in members["TR"]["members"].items() if j in m["events"].get(key, []) for c in children[t]}
            group_sets.append(a)
            tract_sets.append(b)
            test.assertEqual(row["comparisons"][j-1], dict(case=j, only_block_group=weight(a-b), only_tract=weight(b-a),
                                                          both=weight(a & b), neither=331449281-weight(a | b)))
        all_sets = group_sets+tract_sets
        test.assertEqual((row["any"], row["every"]),
                         (weight(set.union(*all_sets)), weight(set.intersection(*all_sets))))
        resident_bins, count_bins = Counter(), Counter()
        left = Counter(c for cell in group_sets for c in cell)
        right = Counter(c for cell in tract_sets for c in cell)
        for code, n in groups.items():
            resident_bins[left[code], right[code]] += n
            count_bins[left[code], right[code]] += 1
        for bins, name in ((resident_bins, "residents_by_frequency"), (count_bins, "block_groups_by_frequency")):
            test.assertEqual(row[name], [[bins[i, j] for j in range(9)] for i in range(9)])
    test.assertEqual(cross["events"]["joint_only"]["every"], 18188)
    test.assertEqual(cross["events"]["lost"]["every"], 19741)
    test.assertEqual(cross["events"]["road_loss_alone"]["every"], 0)
    return {k: site.digest(site.encoded(v)) for k, v in population.items()}


SUN_CITY = "ov:c6b89701-ddcb-4766-88ae-d3fd3d763030"


def _check_attachment(test, reader, directory, attachment):
    # Walk incoming arcs without the residential way. Independently check
    # every possible exit using the transpose's destination blocks.
    start, _ = reader.link(attachment)
    vertices, todo = set(), {start}
    while todo:
        v = todo.pop()
        vertices.add(v)
        test.assertLessEqual(len(vertices), 4)
        todo.update(u for _, u, _, way in reader.block(v).incoming(v) if way != 10978146 and u not in vertices)
    test.assertEqual(len(vertices), 4)
    test.assertEqual([i for i, v in enumerate(reader.links[::2]) if v in vertices], [attachment])
    step = sweep.atlas.trace.STEP
    blocks = {block for v in vertices for block in directory.forward(v//step)}
    exits, entries = set(), set()
    for k in sorted(blocks):
        b = reader.block(k*step)
        for index in range(len(b.ptr)-1):
            v = k*step+index
            for _, u, _, way in b.incoming(v):
                if u in vertices and v not in vertices:
                    test.assertEqual(way, 10978146)
                    exits.add((u, v))
    for v in vertices:
        for _, u, _, way in reader.block(v).incoming(v):
            if u not in vertices:
                test.assertEqual(way, 10978146)
                entries.add((v, u))
    test.assertEqual(exits, entries)
    test.assertEqual(len(exits), 2)


def _intact_site_pairs(study, home, cases):
    # Count the actual combinations through one first stop directly from
    # the two matrices. No road search or national assignment code is used.
    import numpy as np
    x, y = study.first, study.second
    first = np.flatnonzero(np.frombuffer(x.targets, dtype="<u4") == home)
    indices = np.searchsorted(np.frombuffer(x.ptr, dtype="<u4"), first, side="right")-1
    distances = dict(zip(indices.tolist(), (x.metres[i] for i in first), strict=True))
    onward = [(y.metres[i], study.ends[y.targets[i]][model.LINK][0])
              for i in range(y.ptr[home], y.ptr[home+1]) if study.ends[y.targets[i]][model.ROLES] & 1]
    relevant = {index-study.offset for index in distances if study.offset <= index < study.offset+len(study.points)}
    relevant.update(i for i, (index, _) in study.alternates.items() if index in distances)
    counts = []
    listing = study.homes[home]
    for row in cases:
        rule = model.Rule(**dict(row["settings"], remove=()))
        a, b, combined = rule.limits
        count, centers = 0, {}
        for i in relevant:
            index, link = study.entry(i, rule)
            if (index not in distances or distances[index] > a or link[0] > 1000*rule.cap or
                    not listing[model.ROLES] & 1 or listing[model.LINK][0] > 1000*rule.cap):
                continue
            options = sum(d <= b and d+distances[index] <= combined and mm <= 1000*rule.cap for d, mm in onward)
            if options:
                centers[study.points[i][0]] = study.points[i][1]
                count += options
        counts.append((centers, count))
    return counts


def _check_single_site(test, folder, pin, lewers, log):
    # Compare two nationwide counterfactuals with no use of population totals
    # to infer set equality. Independently find all intact pairs at Sun City.
    ok = dict(exit=0, rows=1, stderr="")
    raw, seen, _ = log.run("Same residential road, suspend Sun City instead of Lewers",
                           [str(folder), pin, "--avoid-way", "10978146", "--remove", SUN_CITY], ok, 5400)
    test.assertEqual(seen, ok)
    single = site.decode(raw)
    test.assertEqual(single["network_sha256"], pin)
    test.assertEqual(single["exclusions"], lewers["exclusions"])
    atlas = sweep.atlas
    payload, tables, _, graph, directory = atlas._read_all(folder, pin)
    for level in ("BG", "TR"):
        study = atlas._study(payload, tables, model.Rule(level=level))
        home, = [i for i, row in enumerate(study.homes) if row[model.ID] == SUN_CITY]
        if level == "BG":
            with atlas.trace.open_graph(folder/atlas.trace.FILE, graph) as reader:
                _check_attachment(test, reader, directory, graph["meta"]["links"][0]+home)
        reference = lewers["levels"][level]
        cases = single["levels"][level]["cases"]
        counted = _intact_site_pairs(study, home, cases)
        for i, (case, other, (centers, pairs)) in enumerate(zip(cases, reference["cases"], counted, strict=True), 1):
            test.assertEqual(case["settings"], dict(other["settings"], remove=[SUN_CITY]))
            test.assertEqual(case["case"], i)
            t = case["totals"]
            for key in ("intact", "intact_pairs", "roads", "roads_pairs", "roads_single"):
                test.assertEqual(t[key], other["totals"][key])
            # These pairs cannot survive. Every path to and from the listing
            # must cross the cut. The independent count exhausts all losses.
            test.assertEqual(t["intact_pairs"]-t["roads_pairs"], pairs)
            test.assertGreater(pairs, 0)
            test.assertEqual(t["listings_pairs"], t["roads_pairs"])
            test.assertEqual(t["combined_pairs"], t["roads_pairs"])
            test.assertEqual((t["lost"], t["switched"], t["detour"]), (0, 0, 0))
            test.assertEqual(case["pair_losses"], dict(surviving=t["roads_pairs"], roads_only=0, listings_only=0,
                                                      either_alone=pairs, same_pairs=True, same_pairs_and_trips=True))
            test.assertEqual(other["pair_losses"]["either_alone"], 0)
            test.assertEqual(other["pair_losses"]["roads_only"], pairs)
            test.assertEqual(centers, {c: v["residents"] for c, v in reference["members"].items()
                                      if i in v["events"].get("fewer", [])})
            log.events.append(dict(step=f"{level} {i} lost pairs and residents with fewer choices",
                                   centers=len(centers), observed=[other["pair_losses"]["roads_only"],
                                                                 other["totals"]["fewer"]],
                                   expected=[pairs, sum(centers.values())]))


def _national(folder, pin, census, log):
    class NationalSensitivity(unittest.TestCase):
        def test_replay_every_case_and_reconcile_complete_memberships(self):
            commands = CommandLog(HERE/"us_journeys.py")
            opts = [str(folder), pin, "--avoid-way", "10978146", "--remove", "ov:8d48a802-d74a-4c2e-a385-9c8ad40c93a2"]
            ok = dict(exit=0, rows=1, stderr="")
            raw, seen, _ = log.run("Florida combined loss, all 16 cases", opts, ok, 5400)
            self.assertEqual(seen, ok)
            result = site.decode(raw)
            self.assertEqual(result["network_sha256"], pin)
            self.assertEqual(set(result["levels"]), {"BG", "TR"})
            self.assertEqual(result["design"], sweep.METHOD)
            for level, n in (("BG", 238437), ("TR", 83848)):
                scale = result["levels"][level]
                self.assertEqual((len(scale["cases"]), scale["residents"], scale["centers"]), (8, 331449281, n))
                self.assertEqual(set(scale["events"]), set(sweep.EVENTS))
                registry, by_case = {}, defaultdict(dict)
                variants = list(product((1000, 250), ("nearest", "no-service"), ((10, 25), (15, 30))))
                for j, (cap, entry, (first, second)) in enumerate(variants, 1):
                    args = [*opts, "--level", level, "--cap", str(cap), "--entry", entry,
                            "--first", str(first), "--second", str(second)]
                    try:
                        raw, outcome, _ = commands.run(f"independent CLI {level} {j}", ["impact", *args], ok, 900)
                    finally:
                        log.events.extend(commands.events)
                        commands.events.clear()
                    self.assertEqual(outcome, ok)
                    single = site.decode(raw)
                    for k in ("network_sha256", "journeys", "exclusions", "rights", "places", "weather_limits", "method"):
                        self.assertEqual(single[k], result[k], k)
                    self.assertEqual(single["experiment"], result["impact"])
                    self.assertEqual(scale["cases"][j-1], dict(case=j, settings=single["settings"], totals=single["totals"],
                                     pair_losses=_check_pair_losses(self, single),
                                     changed_centers_sha256=site.digest(site.encoded(single["changed_centers"]))))
                    for event in sweep.EVENTS:
                        by_case[event][j] = set()
                    for center in single["changed_centers"]:
                        code = center["code"]
                        for event in _classify(center):
                            by_case[event][j].add(code)
                            member = registry.setdefault(code, dict(county=center["county"], residents=center["residents"],
                                                                    events={}))
                            self.assertEqual((member["residents"], member["county"]), (center["residents"], center["county"]))
                            member["events"].setdefault(event, []).append(j)
                self.assertEqual(scale["members"], registry)

                def weight(codes):
                    return sum(registry[k]["residents"] for k in codes)

                for event, sets in by_case.items():
                    expected = scale["events"][event]
                    any_rule, every_rule = set.union(*sets.values()), set.intersection(*sets.values())
                    self.assertEqual((expected["any"], expected["every"]), (weight(any_rule), weight(every_rule)))
                    counties = {registry[k]["county"] for k in any_rule}
                    self.assertEqual(expected["counties"], {fips: dict(
                        any=weight(k for k in any_rule if registry[k]["county"] == fips),
                        every=weight(k for k in every_rule if registry[k]["county"] == fips)) for fips in counties})
                    at = Counter(k for codes in sets.values() for k in codes)
                    groups = [{k for k, v in at.items() if v == j} for j in range(1, 9)]
                    self.assertEqual(expected["centers_by_frequency"], [n-len(any_rule)]+[len(g) for g in groups])
                    self.assertEqual(expected["residents_by_frequency"],
                                     [331449281-weight(any_rule)]+[weight(g) for g in groups])
                    edges = {tuple(row[k] for k in ("left", "right")) for row in expected["comparisons"]}
                    self.assertEqual(edges, {(i+1, j+1) for i, j in combinations(range(8), 2) if (i ^ j) in (1, 2, 4)})
                    for row in expected["comparisons"]:
                        a, b = sets[row["left"]], sets[row["right"]]
                        self.assertEqual([row[k] for k in ("only_left", "only_right", "both")],
                                         [weight(a-b), weight(b-a), weight(a & b)])
            self.assertEqual(result["levels"]["BG"]["cases"][0]["totals"]["joint_only"], 70228)
            expected = _check_census(self, result, census)
            log.events.append(dict(step="Census group and tract nesting, all frequency and matched case results",
                                   observed=result["cross_scale"]["population_sha256"],
                                   expected=expected,
                                   census={k: lab.FILES[k][1] for k in ("BG", "TR")}))
            _check_single_site(self, folder, pin, result, log)

    return unittest.defaultTestLoader.loadTestsFromTestCase(NationalSensitivity)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        unittest.main(verbosity=2)
    if len(sys.argv) != 5 or sys.argv[1] != "--national":
        sys.exit("Use --national DIRECTORY PIN CENPOP2020")
    runner = CommandLog(HERE/"us_journey_sensitivity.py")
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(SensitivityTests)
    suite.addTests(_national(Path(sys.argv[2]).resolve(strict=True), sys.argv[3],
                              Path(sys.argv[4]).resolve(strict=True), runner))
    sys.exit(runner.run_suite(suite, HERE.parent/"target/test-logs/us-journey-sensitivity.jsonl", index_sha256=sys.argv[3]))
