#!/usr/bin/env python3
"""Recompute the same road shock under 16 measurement choices in the owner-only US atlas."""
import argparse
from collections import Counter, defaultdict
from dataclasses import replace
from itertools import product
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_journeys as atlas
import us_journey_impact as impact
from us_journey_model import Rule, require

# IDs 1 through 8 use the same order within each scale. Keep the leg limits paired.
DESIGN = tuple(product((1000, 250), ("nearest", "no-service"), ((10, 25), (15, 30))))
FACTORS = ("approach_metres", "center_entry", "leg_limits")
EVENTS = ("road_loss_alone", "lost", "joint_only", "newly_exposed", "switched", "detour", "fewer")
METHOD = dict(schema=1,
              unit="Residents at each populated center, held fixed across the eight rules at one scale. "
                   "Never add the two scales. In Connecticut each scale assigns its own centers to planning regions.",
              rules="Cross two approach caps, two center entry rules and two pairs of leg limits. "
                    "Case numbers restart at 1 within each scale. The total limit is 45 miles throughout.",
              effects="road_loss_alone measures loss from the road change alone, starting intact. "
                      "lost is the additional loss when roads change after the chosen listing suspensions. "
                      "joint_only requires both kinds of shock. Remaining effects also hold listing losses fixed. "
                      "Events overlap. A center can change causes or fail to qualify under another rule.",
              pair_losses="Unweighted center, first listing and second listing triples. A pair survives both "
                          "shocks exactly when it survives each alone. The exclusive losses and either_alone "
                          "partition all missing pairs. same_pairs_and_trips additionally checks both chosen "
                          "listing IDs and rounded leg distances. Road geometries can still differ.",
              frequency="Count a center each time it meets the event definition. Bin zero includes those outside "
                        "coverage in every case. The number of cases is not a probability. "
                        "The center list contains only centers with at least one tracked event.",
              cross_scale="Check the population and county of each tract against its constituent block groups. "
                          "Weight each block group once. Rows give frequency at its own center and columns at the "
                          "tract center. Both range from zero to eight. Any means one or more cases at either scale. "
                          "Every requires all 16. Comparisons hold the rule fixed and change the scale alone.",
              changes="Compare the same center under two rules that differ in one factor. "
                      "only_left and only_right count residents with the event in just that case. "
                      "The both column counts residents with the event in each. Treat each comparison separately.")


def _rules(base):
    for cap, entry, (first, second) in DESIGN:
        yield replace(base, cap=cap, entry=entry, first=first, second=second)


def _events(row):
    if row["intact"]["pairs"] and not row["roads"]["pairs"]:
        yield "road_loss_alone"
    if row["effect"] in ("lost", "switched", "detour"):
        yield row["effect"]
    if row["loss"] == "joint_only":
        yield "joint_only"
    if row["newly_exposed"]:
        yield "newly_exposed"
    if row["combined"]["pairs"] < row["listings"]["pairs"]:
        yield "fewer"


def _accumulate(roster, masks, number, report):
    totals = report["totals"]
    seen, weights = set(), Counter()
    bit = 1 << (number-1)
    for row in report["changed_centers"]:
        code, n = row["code"], row["residents"]
        require(code not in seen and roster.get(code) == (row["county"], n), "changed center drift")
        seen.add(code)
        for event in _events(row):
            masks[event][code] |= bit
            weights[event] += n
    require(weights["road_loss_alone"] == totals["intact"]-totals["roads"]
            and all(weights[k] == totals[k] for k in EVENTS[1:]), "missing or repeated event weights")


def _summarize(roster, masks, population):
    """Tabulate bit patterns first. Comparisons scan at most 255 nonempty patterns per event."""
    by_pattern = Counter()
    count = [0]*(len(DESIGN)+1)
    weight = [0]*len(count)
    counties = defaultdict(Counter)
    for code, bits in masks.items():
        require(code in roster and type(bits) is int and 0 < bits < 1 << len(DESIGN), "invalid case membership")
        fips, residents = roster[code]
        frequency = bits.bit_count()
        by_pattern[bits] += residents
        count[frequency] += 1
        weight[frequency] += residents
        counties[fips]["any"] += residents
        counties[fips]["every"] += residents if frequency == len(DESIGN) else 0
    count[0] = len(roster)-len(masks)
    weight[0] = population-sum(weight)
    require(weight[0] >= 0, "event outside population")
    comparisons = []
    for i, left in enumerate(DESIGN):
        for j in range(i+1, len(DESIGN)):
            changes = [k for k, (a, b) in enumerate(zip(left, DESIGN[j], strict=True)) if a != b]
            if len(changes) != 1:
                continue
            overlap = [0, 0, 0, 0]
            for bits, n in by_pattern.items():
                overlap[((bits >> i) & 1) + 2*((bits >> j) & 1)] += n
            comparisons.append(dict(factor=FACTORS[changes[0]], left=i+1, right=j+1, only_left=overlap[1],
                                    only_right=overlap[2], both=overlap[3]))
    return dict(centers_by_frequency=count, residents_by_frequency=weight, any=population-weight[0],
                every=weight[-1], counties=dict(counties), comparisons=comparisons)


def _pair_losses(totals):
    """Suspensions filter IDs and closures filter distances. Intersect the two surviving sets."""
    n, listed, roads, both = (totals[k+"_pairs"] for k in ("intact", "listings", "roads", "combined"))
    missing_road = listed-both
    missing_listing = roads-both
    overlap = n-listed-roads+both
    require(min(both, missing_road, missing_listing, overlap) >= 0, "inconsistent sets of surviving pairs")
    same = missing_road == missing_listing == 0
    # If the two sets coincide, excluding the listings on the altered map removes
    # nothing further. The listings-to-combined comparison then checks the two
    # individual shocks against each other, including rounded travel for each leg.
    return dict(surviving=both, roads_only=missing_road, listings_only=missing_listing, either_alone=overlap,
                same_pairs=same, same_pairs_and_trips=same and totals["switched"] == totals["detour"] == 0)


def _scale(reader, directory, study, base, avoid):
    roster = {study.points[i][0]: (county, study.points[i][1]) for i, county, _ in study.scope(base)}
    population = sum(n for _, n in roster.values())
    require(roster and population > 0, "empty origin area")
    masks = {k: defaultdict(int) for k in EVENTS}
    cases = []
    exclusions = None
    for i, rule in enumerate(_rules(base), 1):
        result = impact.analyze(reader, directory, study, rule, avoid)
        if exclusions is None:
            exclusions = result["exclusions"]
        totals = result["totals"]
        require(result["exclusions"] == exclusions and totals["residents"] == population
                and totals["centers"] == len(roster), "scope or way set changed")
        _accumulate(roster, masks, i, result)
        cases.append(dict(case=i, settings=result["settings"], totals=totals, pair_losses=_pair_losses(totals),
                          changed_centers_sha256=atlas.site.digest(atlas.site.encoded(result["changed_centers"]))))
    summary = {k: _summarize(roster, group, population) for k, group in masks.items()}
    members = {}
    for k, group in masks.items():
        for code, bits in group.items():
            fips, n = roster[code]
            detail = members.setdefault(code, dict(county=fips, residents=n, events={}))
            detail["events"][k] = [i+1 for i in range(len(DESIGN)) if bits & (1 << i)]
    return dict(residents=population, centers=len(roster), cases=cases, events=summary, members=members), exclusions, roster


def _cross_scale(levels, rosters):
    """Count each block group once. Assign it its tract's outcomes only after checking the full nesting."""
    groups, tracts = rosters["BG"], rosters["TR"]
    totals = Counter()
    for code, (county, n) in groups.items():
        parent = code[:11]
        require(len(code) == 12 and code.isascii() and code.isdigit() and n > 0 and parent in tracts
                and tracts[parent][0] == county, "block group outside its tract or county")
        totals[parent] += n
    require(dict(totals) == {k: n for k, (_, n) in tracts.items()}, "tract population differs from its block groups")
    residents = sum(totals.values())
    size = len(DESIGN)+1
    weights = {key: [[0]*size for _ in range(size)] for key in EVENTS}
    counts = {key: [[0]*size for _ in range(size)] for key in EVENTS}
    matched = {key: [0]*size for key in EVENTS}
    for key in EVENTS:
        weights[key][0][0], counts[key][0][0] = residents, len(groups)
    for code, (_, n) in groups.items():
        bg = levels["BG"]["members"].get(code, {}).get("events", {})
        tr = levels["TR"]["members"].get(code[:11], {}).get("events", {})
        for key in bg.keys() | tr.keys():
            a, b = bg.get(key, ()), tr.get(key, ())
            weights[key][0][0] -= n
            counts[key][0][0] -= 1
            weights[key][len(a)][len(b)] += n
            counts[key][len(a)][len(b)] += 1
            for case in a:
                if case in b:
                    matched[key][case] += n
    result = {}
    for key in EVENTS:
        numbers = weights[key]
        require([sum(row) for row in numbers] == levels["BG"]["events"][key]["residents_by_frequency"]
                and [sum(col) for col in zip(*numbers, strict=True)] == levels["TR"]["events"][key]["residents_by_frequency"],
                "inconsistent frequency table across scales")
        paired = []
        for case, overlap in enumerate(matched[key][1:], 1):
            def event_total(level):
                t = levels[level]["cases"][case-1]["totals"]
                return t["intact"]-t["roads"] if key == "road_loss_alone" else t[key]

            a, b = event_total("BG"), event_total("TR")
            require(0 <= overlap <= min(a, b) and a+b-overlap <= residents, "invalid cross-scale overlap")
            paired.append(dict(case=case, only_block_group=a-overlap, only_tract=b-overlap,
                               both=overlap, neither=residents-(a+b-overlap)))
        result[key] = dict(any=residents-numbers[0][0], every=numbers[-1][-1],
                           residents_by_frequency=numbers, block_groups_by_frequency=counts[key], comparisons=paired)
    hashes = {level: atlas.site.digest(atlas.site.encoded({k: n for k, (_, n) in rows.items()}))
              for level, rows in rosters.items()}
    return dict(residents=residents, block_groups=len(groups), tracts=len(tracts), population_sha256=hashes, events=result)


def analyze(folder, pin, avoid, *, area="US", remove=(), local=False, day=None, withhold_unknown=False):
    """Read the pinned atlas once, then measure each case through the ordinary impact solver."""
    base = Rule(area=area, remove=tuple(remove), local=local, day=day, withhold_unknown=withhold_unknown)
    ways = tuple(avoid)
    require(ways and all(type(k) is int and 0 < k < 2**32 for k in ways) and len(set(ways)) == len(ways),
            "choose distinct mapped ways")
    payload, tables, meta, detail, lookup = atlas._read_all(folder, pin)
    levels, rosters = {}, {}
    exclusions = None
    with atlas.trace.open_graph(folder/atlas.trace.FILE, detail) as reader:
        for level in ("BG", "TR"):
            rule = replace(base, level=level)
            study = atlas._study(payload, tables, rule)
            levels[level], roads, rosters[level] = _scale(reader, lookup, study, rule, ways)
            require(exclusions is None or roads == exclusions, "way set changed across scales")
            exclusions = roads
            del study
    cross = _cross_scale(levels, rosters)
    return dict(network_sha256=pin, journeys=meta, rights=payload["rights"], places=payload["places"],
                weather_limits=atlas.weather.LIMITS, method=atlas.METHOD, impact=impact.METHOD, design=METHOD,
                exclusions=exclusions, levels=levels, cross_scale=cross)


def _main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("pin", help="SHA-256 of index.json from the field guide")
    parser.add_argument("--avoid-way", action="append", type=int, required=True, help="whole OSM way, repeatable")
    parser.add_argument("--remove", action="append", help="listing ID to suspend, repeatable")
    parser.add_argument("--area", default="US", help="US, state code or county FIPS")
    parser.add_argument("--local", action="store_true", help="both listings must be in the origin state")
    parser.add_argument("--day", help="end of a three-day cold test in 2025")
    parser.add_argument("--withhold-unknown", action="store_true", help="also suspend unmeasured listings")
    args = parser.parse_args()
    try:
        result = analyze(args.directory, args.pin, args.avoid_way, area=args.area, remove=args.remove or (),
                         local=args.local, day=args.day, withhold_unknown=args.withhold_unknown)
    except (OSError, ValueError, KeyError, TypeError, IndexError, ImportError, OverflowError, EOFError) as exc:
        parser.error(f"journey sensitivity failed ({type(exc).__name__})")
    sys.stdout.buffer.write(atlas.site.encoded(result))


if __name__ == "__main__":
    _main()
