"""Verify both services on a pinned owner-local edition. See US_ATLAS.md for replay commands."""
from collections import Counter
from copy import deepcopy
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/"planning/plan_parts/tools")]
from planning_test_log import CommandLog
import us_journey_mix as mixed
import us_journeys as app
from us_journey_model import Rule, site
from us_journey_timing import DATES

LOG = CommandLog(HERE/"us_journeys.py")
START, COLD, END = "2025-01-21", "2025-01-23", "2025-01-25"
LEWERS = "ov:8d48a802-d74a-4c2e-a385-9c8ad40c93a2"
SERVICES = mixed.KINDS


def verify(test, result):
    """Check feasible schedules, conservation, uncertainty and location in either implementation."""
    plan, intake = result["schedule"], result["intake"]
    dist = result["distribution"]
    test.assertEqual([r["state"] for r in dist["states"]], sorted(site.US))
    test.assertEqual(sum(r["counties"] for r in dist["states"]), 3144)
    start = DATES.index(plan["arrival"])
    days = list(DATES[start:start+intake["days"]])
    test.assertEqual([r["day"] for r in dist["days"]], days)
    for k in ("total", *mixed.GROUPS):
        test.assertEqual(sum(s["annual"][k] for s in dist["states"]), dist["annual"]["us"][k])
        test.assertEqual(sum(s["pool"][k] for s in dist["states"]), dist["pool"][k])
        for q in ("pool", "area"):
            test.assertEqual(sum(d[q][k] for d in dist["days"]), dist[q][k])
    for s in dist["states"]:
        test.assertEqual(s["historical"], result["source"]["per_thousand"][s["state"]])
        test.assertEqual(s["assumed"], min(1000, max(0, s["historical"]+result["mix"]["shift"])))
    for kind in SERVICES:
        book = result["services"][kind]
        for scope in ("us", "area"):
            test.assertEqual(dist["annual"][scope][kind], book["totals"]["annual_"+scope])
        for q in ("pool", "area"):
            row = book["totals"][q]
            test.assertEqual(row["outside"]+row["unchanged"]+row["displaced"], row["arrivals"])
            test.assertEqual(row["covered"]+row["outside"], dist[q][kind])
            for k in ("arrivals", "covered", "displaced"):
                test.assertEqual(sum(v[q][k] for v in book["days"]), row[k])
        for d, t in zip(dist["days"], book["days"], strict=True):
            test.assertEqual(d["day"], t["day"])
            for q in ("pool", "area"):
                test.assertEqual(sum(d[q][k] for k in mixed.GROUPS), d[q]["total"])
                test.assertEqual(t[q]["arrivals"], d[q][kind])
                test.assertTrue(0 <= t[q]["displaced"] <= t[q]["covered"] <= t[q]["arrivals"])
    f, v = result["fixed"], result["both"]
    test.assertLessEqual(f["recovered"], v["recovered"])
    test.assertEqual(result["waiting_gain"], [max(0, v["recovered"]-f["upper"]),
                                             v["upper"]-f["recovered"] if v["first_wait"] or v["second_wait"] else 0])
    test.assertEqual(result["separate_overcount"], [v["alone"]-v["upper"], v["alone"]-v["recovered"]])
    for arm, a, b in ((f, 0, 0), (v, plan["first_wait"], plan["second_wait"])):
        test.assertEqual((arm["first_wait"], arm["second_wait"]), (a, b))
        test.assertTrue(arm["reserved"] <= arm["recovered"] <= arm["upper"] <= min(arm["switching"], arm["alone"]))
        test.assertEqual(arm["gap"], arm["upper"]-arm["recovered"])
        test.assertEqual(len(arm["shared"]), min(12, arm["shared_dates"]))
        for s in arm["shared"]:
            test.assertTrue(0 < min(s[k] for k in SERVICES) <= s["slots"])
            test.assertLessEqual(s["cremation"]+s["cemetery"], s["slots"])
            test.assertLessEqual(s["released"], s["slots"])
        mass = Counter()
        for t in arm["timetable"]:
            kind = t["kind"]
            test.assertIn(kind, SERVICES)
            test.assertIn(t["arrival"], days)
            first, second = DATES.index(t["first"]), DATES.index(t["second"])
            test.assertTrue(0 <= first-DATES.index(t["arrival"]) <= a)
            test.assertTrue(0 <= second-first-plan["lag"] <= b)
            for stage, d in (("homes", first), ("ends", second)):
                if plan["weekdays_only"] in (stage, "both"):
                    test.assertLess((d+2) % 7, 5)
            test.assertTrue(0 < t["recovered"] and 0 <= t["area"] <= t["recovered"])
            mass[kind, t["arrival"], "pool"] += t["recovered"]
            mass[kind, t["arrival"], "area"] += t["area"]
        for kind in SERVICES:
            row, book = arm["services"][kind], result["services"][kind]
            test.assertEqual(row["displaced"], book["totals"]["pool"]["displaced"])
            test.assertEqual(row["lost"], row["displaced"]-row["recovered"])
            test.assertEqual(row["lost"], row["geographic_loss"]+row["no_room_path"]+row["contested"])
            test.assertEqual(row["reachable"], row["displaced"]-row["geographic_loss"])
            test.assertTrue(row["recovered"] <= row["alone"] <= row["reachable"]-row["no_room_path"])
            for q, k in (("pool", "recovered"), ("area", "area")):
                test.assertEqual(sum(mass[kind, d, q] for d in days), row[k])
                for day in book["days"]:
                    test.assertLessEqual(mass[kind, day["day"], q], day[q]["displaced"])
        for total, key in (("recovered", "recovered"), ("alone", "alone"), ("reserved", "reserved"),
                           ("area_recovered", "area")):
            test.assertEqual(sum(arm["services"][s][key] for s in SERVICES), arm[total])
    for i, sample in enumerate(result["replays"]):
        test.assertEqual(sample["seed"], intake["seed"]+i)
        test.assertEqual(sum(sample[k] for k in mixed.GROUPS), sample["total"])
        test.assertTrue(0 <= sample["fixed"] <= sample["recovered"] <= sample["upper"] <= sample["displaced"])
        test.assertLessEqual(sample["area_recovered"], sample["recovered"])


def replay(folder, pin, chrome):
    class NationalMix(unittest.TestCase):
        @classmethod
        def setUpClass(cls):
            cls.header = site.decode(site.checked(folder/"index.json", pin))["provenance"]["journeys"]
            cls.reports = {}

        def record(self, name, actual, expected):
            LOG.events.append(dict(step=name, observed=actual, expected=expected))
            self.assertEqual(actual, expected, name)

        def cli(self, label, *args):
            print("Mixed services · "+label, flush=True)
            expected = dict(exit=0, rows=1, stderr="")
            raw, observed, _ = LOG.run("mix "+label, ["mix", str(folder), pin, *args], expected, 900)
            self.assertEqual(observed, expected, label)
            result = self.reports[label] = site.decode(raw)
            self.assertEqual(result["journeys"], self.header)
            self.assertEqual(result["source"], self.header["disposition"])
            self.assertEqual(result["network_sha256"], pin)
            self.assertEqual(result["rights"], app.graph.osm.RIGHTS)
            self.assertEqual(result["experiment"], mixed.METHOD)
            verify(self, result)
            return result

        def test_national_controls(self):
            self.assertEqual(self.header["edition"], app._edition())
            base = self.cli("winter", "--arrival", START, "--cold-days", "3")
            proof = mixed.allocation(base)
            app._check_mix(base["source"], proof)
            self.record("recomputed portable allocations", site.digest(site.encoded(proof)), app.WINTER_ALLOCATION)
            self.record("all county estimates", base["distribution"]["annual"]["us"],
                        dict(total=3101603, cremation=1743284, cemetery=1358319, unassigned=0))
            self.record("one week", base["distribution"]["pool"],
                        dict(total=59339, cremation=33431, cemetery=25908, unassigned=0))
            self.record("initial bookings", [[base["services"][k]["totals"]["pool"][n] for n in
                         ("arrivals", "covered", "unchanged", "displaced", "outside")] for k in SERVICES],
                        [[33431, 20193, 14984, 5209, 13238], [25908, 16561, 11605, 4956, 9347]])
            for k, expected in (("fixed", [612, 639, 639, 648, 789]), ("both", [2720, 2794, 2794, 2808, 3488])):
                self.record(k+" bounds", [base[k][p] for p in ("reserved", "recovered", "upper", "switching", "alone")],
                            expected)
            self.record("displaced outcomes by service", [[base["both"]["services"][k][p] for p in
                        ("geographic_loss", "no_room_path", "contested", "recovered")] for k in SERVICES],
                        [[2049, 636, 1155, 1369], [1797, 709, 1025, 1425]])
            self.record("effect of waits", base["waiting_gain"], [2155, 2155])
            self.record("excess counted independently", base["separate_overcount"], [694, 694])
            changed = deepcopy(proof)
            changed["both"]["paths"][0][-1] += 1
            with self.assertRaisesRegex(ValueError, "winter"):
                app._check_mix(base["source"], changed)
            for source in (None, dict(base["source"], title="wrong"), dict(base["source"], per_thousand={})):
                with self.assertRaisesRegex(ValueError, "evidence"):
                    app._check_mix(source, proof)
            print("Checking complete journeys against the raw national inputs", flush=True)
            from test_us_journey_mix_control import verify as control
            payload, tables, _, _ = app._read(folder, pin)
            study = app._study(payload, tables, Rule(day=START))
            self.assertEqual(len(study.points), 238437)
            checks = control(self, study, base, site.STATES)
            self.record("complete paths and independently bounded maxima", [list(v) for v in checks],
                        [[25825, 639], [616858, 2794]])

        def test_margins_scales_and_residual(self):
            cold = ("--arrival", START, "--cold-days", "3")
            base = self.reports["winter"]["distribution"]
            intact = self.cli("intact", "--arrival", START)
            self.assertEqual(intact["distribution"], base)
            self.record("no shocks", [intact["replays"][0]["displaced"], intact["both"]["upper"]], [0, 0])
            tracts = self.cli("tracts", *cold, "--level", "TR", "--area", "09190", "--national", "--screen-only")
            for key in ("pool", "states"):
                self.assertEqual(tracts["distribution"][key], base[key])
            self.assertEqual([v["pool"] for v in tracts["distribution"]["days"]], [v["pool"] for v in base["days"]])
            self.assertGreater(tracts["distribution"]["area"]["total"], 0)
            self.assertIsNone(tracts["both"]["proof"])
            ct = next(s for s in base["states"] if s["state"] == "CT")
            self.record("Connecticut reporting regions", [ct["counties"], ct["annual"]["total"], ct["pool"]["total"]],
                        [9, 32417, 654])
            local = self.cli("local", *cold, "--area", "WI", "--replays", "2")
            self.record("Wisconsin pool", [local["distribution"]["pool"]["total"],
                        local["replays"][0]["displaced"], local["fixed"]["recovered"], local["both"]["recovered"]],
                        [1096, 482, 8, 34])
            self.record("Wisconsin services", [local["distribution"]["pool"][k] for k in SERVICES], [684, 412])
            alternate = self.cli("other", *cold, "--end", "cemetery", "--other-end", "ov_explicit")
            self.assertEqual(alternate["distribution"], base)
            self.record("cemetery as primary, OSM inventory", [alternate["fixed"]["recovered"],
                        alternate["both"]["recovered"], alternate["both"]["alone"]], [756, 3051, 3785])
            partial = self.cli("partial", *cold, "--shift", "100", "--remainder", "800",
                               "--area", "WI", "--national")
            self.record("partial remainder", partial["distribution"]["pool"],
                        dict(total=59339, cremation=39278, cemetery=16050, unassigned=4011))
            self.record("competing with the rest of the country", [partial["fixed"]["recovered"],
                        partial["both"]["recovered"], partial["both"]["alone"]], [583, 2524, 3092])
            self.record("displaced after changing share and inventory",
                        [case["replays"][0]["displaced"] for case in (partial, alternate)], [9266, 11714])
            for case in (local, alternate, partial):
                for key in ("fixed", "both"):
                    self.assertEqual(case[key]["gap"], 0)
            self.assertEqual(partial["distribution"]["area"]["total"], local["distribution"]["pool"]["total"])
            for d, other in zip(base["days"], partial["distribution"]["days"], strict=True):
                self.assertEqual(d["pool"]["total"], other["pool"]["total"])
            outside = self.cli("outside", *cold, "--shift", "-1000", "--remainder", "0")
            self.record("no covered service", [outside["distribution"]["pool"]["unassigned"],
                        outside["both"]["legs"], outside["both"]["recovered"]], [59339, 0, 0])

        def test_county_draws_at_both_scales(self):
            from test_us_journey_mix_control import check_centers
            from us_journey_slots import Intake
            from us_journey_timing import Schedule

            # The state totals could agree even if a bridge or the allocation
            # within a county were wrong. Check the full three-way split.
            partial = self.reports["partial"]
            payload, tables, _, _ = app._read(folder, pin)
            digests = []
            for level, size in (("BG", 238437), ("TR", 83848)):
                rule = Rule(level=level, area="WI")
                study = app._study(payload, tables, rule)
                draws, dist = mixed._cohorts(study, rule, Schedule(START), Intake(national=True),
                                             mixed.Mix(**partial["mix"]), partial["source"]["per_thousand"])
                self.assertEqual(dist, partial["distribution"])
                margins = check_centers(self, study, partial, site.STATES, draws)
                self.record(level+" populated centers and county equivalents",
                            [len(study.points), len(margins)], [size, 3144])
                digests.append(site.digest(site.encoded(margins)))
            self.record("every county by service, annual and daily", digests[1], digests[0])

        def test_directed_roads_and_weather(self):
            roads = self.cli("roads", "--arrival", START, "--area", "FL", "--remove", LEWERS, "--avoid-way",
                             "10978146", "--site-window", COLD, COLD, "--road-window", END, END, "--reserve", "1",
                             "--shift", "1000")
            for kind in SERVICES:
                self.assertEqual(roads["road_trials"][kind]["exclusions"][0]["way"], 10978146)
                for d in roads["services"][kind]["days"]:
                    if d["day"] not in (COLD, END):
                        self.assertEqual(d["pool"]["displaced"], 0)
            self.assertGreater(roads["both"]["recovered"], 0)
            # At the all-cremation endpoint, the older single-service calculation must agree.
            expected = dict(exit=0, rows=1, stderr="")
            raw, observed, _ = LOG.run("matched single service", ["slots", str(folder), pin, "--arrival", START,
                "--area", "FL", "--remove", LEWERS, "--avoid-way", "10978146", "--site-window", COLD, COLD,
                "--road-window", END, END, "--reserve", "1"], expected, 900)
            self.assertEqual(observed, expected)
            single = site.decode(raw)
            self.assertEqual(single["days"], roads["services"]["cremation"]["days"])
            for k in ("fixed", "both"):
                self.assertEqual(single["scenarios"][k]["recovered"], roads[k]["recovered"])
            ct = self.cli("snow", "--level", "TR", "--area", "CT", "--arrival", COLD, "--days", "14",
                          "--year", "2021", "--seed", "4294967295", "--end", "usgs_cemetery", "--withhold-unknown",
                          "--entry", "no-service", "--local", "--priority", "total", "--cap", "250", "--lag", "1",
                          "--weekdays-only", "ends", "--stages", "ends", "--snow-mm", "150", "--drop-county",
                          "09110", "--site-window", COLD, END, "--growth", "0", "--reserve", "1", "--screen-only")
            self.assertGreater(ct["replays"][0]["displaced"], 0)
            self.assertEqual(ct["replays"][0]["seed"], 4294967295)
            self.assertEqual(ct["both"]["method"], "reserved")

        def test_refusals(self):
            for name, args, reason in (
                    ("wrong index", [], "ValueError"),
                    ("same service", ["--other-end", "ov_cremation"], "one cremation"),
                    ("second cemetery", ["--end", "cemetery", "--other-end", "ov_cemetery"], "one cremation"),
                    ("excess share", ["--remainder", "1001"], "mix per thousand"),
                    ("negative remainder", ["--remainder", "-1"], "mix per thousand"),
                    ("excess shift", ["--shift", "-1001"], "mix per thousand"),
                    ("two leg limits", ["--budget", "34"], "nonbinding combined"),
                    ("full year", ["--arrival", "2025-12-26", "--days", "2"], "complete service"),
                    ("seed overflow", ["--seed", "4294967295", "--replays", "2"], "seed replay"),
                    ("outage without losses", ["--site-window", COLD, END], "no site loss"),
                    ("road dates without roads", ["--road-window", COLD, END], "no road loss"),
                    ("listing outside both", ["--remove", "missing"], "ValueError")):
                argv = ["mix", str(folder), pin if name != "wrong index" else "0"*64]
                if "--arrival" not in args:
                    argv += ["--arrival", START]
                expected = dict(exit=2, rows=0, error=reason)
                raw, observed, _ = LOG.run("refuse "+name, argv+args, expected, 300)
                error = observed.pop("stderr").split("error: ")[-1]
                observed["error"] = reason if reason in error else error
                self.assertEqual(raw, b"")
                self.assertEqual(observed, expected, name)

        def test_browser(self):
            from test_us_journey_mix_browser import replay as check_page
            for step, actual, expected in check_page(folder, self.reports):
                self.record("Chrome services "+step, actual, expected)

    suite = unittest.TestSuite()
    for name in ("test_national_controls", "test_margins_scales_and_residual", "test_county_draws_at_both_scales",
                 "test_directed_roads_and_weather", "test_refusals"):
        suite.addTest(NationalMix(name))
    if chrome:
        suite.addTest(NationalMix("test_browser"))
    return suite


if __name__ == "__main__":
    args = sys.argv[1:]
    chrome = args[-1:] == ["--chrome"]
    if chrome:
        args.pop()
    if len(args) != 3 or args[0] != "--verify":
        sys.exit("Run with --verify DIRECTORY PIN [--chrome]")
    directory, digest = Path(args[1]), args[2]
    sys.exit(LOG.run_suite(replay(directory, digest, chrome), HERE.parent/"target/test-logs/us-journey-mix.jsonl",
                           chrome=chrome, index_sha256=digest, edition=app._edition(), source_sha256=app.DISPOSITION,
                           winter_allocation_sha256=app.WINTER_ALLOCATION))
