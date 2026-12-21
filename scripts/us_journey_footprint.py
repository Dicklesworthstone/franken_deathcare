"""Correlated loss around one chosen listing. A screen on point locations, independent of road length."""
from bisect import bisect_right
from collections import defaultdict
from functools import lru_cache

import us_journey_model as model
from us_journey_model import COORDS, END, HOME, radius, require

RADII = (0, 100, 250, 1000, 5000, 10000, 25000)
METHOD = dict(schema=1, radii_m=list(RADII), sphere_m=model.net.EARTH_METRES,
              distance="Smallest whole-metre radius reaching the second point. Include the boundary. "
                       "Zero means coincident coordinates, not shared ownership or an accuracy claim.",
              experiment="Start after current suspensions. Test two separate circular losses per covered center, "
                         "one around each stop of its chosen pair. Remove both kinds of listings in each circle. "
                         "Keep roads, approaches and earlier shocks fixed. No capacity limit.",
              interpretation="These are different hypothetical events across centers. Count residents at most once "
                             "per column and radius. Either means at least one circle suffices. Both means either "
                             "circle would suffice alone. Additional excludes single-listing dependencies.",
              limit="No inference about physical identity, hazard, interruption probability or operating status. "
                    "Tests the two selected locations only. An event centered elsewhere could differ.")


def profile(study, neighbors, costs, best, *, total=False):
    """Exact last surviving pair for each selected stop. Edges already include every limit."""
    if best is None:
        require(not neighbors, "missing selected pair")
        return []
    require(best[2] in neighbors.get(best[0], {}), "invalid selected pair")

    def test(site):
        first = {h: radius(site[COORDS], study.homes[h][COORDS]) for h in neighbors}
        second = {j: radius(site[COORDS], study.ends[j][COORDS]) for j in {v for row in neighbors.values() for v in row}}
        events = defaultdict(int)
        last = -1
        proof = None
        for h, row in neighbors.items():
            for j, b in row.items():
                d = min(first[h], second[j])
                events[d] += 1
                candidate = (h, costs[h], j, b)
                if d > last or d == last and total and model._shorter(proof, candidate):
                    last, proof = d, candidate
        a, b = max(first.values()), max(second.values())
        require(0 in events and 0 <= last <= min(a, b), "inconsistent local loss thresholds")
        return dict(anchor=dict(model._marker(site), coordinates=site[COORDS]),
                    radius_m=last, first_only_m=a, second_only_m=b,
                    effect=model._stage(a > last, b > last), last_pair=model._path(study, proof),
                    first_distance_m=first[proof[0]], second_distance_m=second[proof[2]],
                    pairs_lost_at_limit=events[last],
                    remaining=[sum(n for d, n in events.items() if d > r) for r in RADII])

    return [test(study.homes[best[0]]), test(study.ends[best[2]])]


def _empty():
    return dict(residents=0, centers=0, covered=0, single_listing=0,
                by_radius=[dict(radius_m=r, first=0, second=0, either=0, both=0, additional=0) for r in RADII])


def _count(tally, n, critical):
    tally["residents"] += n
    tally["centers"] += 1
    if critical is None:
        return
    left, right, single = critical
    require(not single or min(left, right) == 0, "single listing survives a point loss")
    tally["covered"] += n
    tally["single_listing"] += n*single
    for row in tally["by_radius"]:
        a = left <= row["radius_m"]
        b = right <= row["radius_m"]
        row["first"] += n*a
        row["second"] += n*b
        row["either"] += n*(a or b)
        row["both"] += n*(a and b)
        row["additional"] += n*((a or b) and not single)


def _check(tally):
    previous = dict.fromkeys(("first", "second", "either", "both", "additional"), 0)
    for row in tally["by_radius"]:
        require(all(previous[k] <= row[k] for k in previous)
                and row["either"] <= tally["covered"] <= tally["residents"]
                and 0 <= row["both"] <= min(row["first"], row["second"])
                and row["first"] + row["second"] == row["either"] + row["both"]
                and row["additional"] + tally["single_listing"] == row["either"], "local exposure totals differ")
        previous.update({k: row[k] for k in previous})


def _limits(choices, distance, total):
    """For each first stop, maximize the lesser of its distance and the end's distance.

    No end can raise that maximum above the first stop's own distance. Once the
    result exceeds the largest tested radius, further pairs cannot affect a tally.
    A negative key denotes an endpoint. Clip only the two aggregate thresholds.
    """
    if not choices:
        return None
    chosen = min(choices, key=lambda p: p[1]+p[2][0][1]) if total else choices[0]
    u, v = chosen[0], chosen[2][0][0]
    single = len(choices) == 1 or all(k == 1 and row[0][0] == v for _, _, row, k in choices)

    def bound(center):
        limit = 0
        for h, _, row, length in choices:
            d = distance(center, h)
            if d <= limit:
                continue
            for i in range(length-1, -1, -1):
                j = row[i][0]
                limit = max(limit, min(d, distance(center, ~j)))
                if limit > RADII[-1]:
                    return RADII[-1]+1
                if limit == d:
                    break
        return limit

    return bound(u), bound(~v), single


def analyze(study, rule, origin=None):
    """Cumulative exposure by residence to a circular loss around either selected stop."""
    selected, removed, _ = model._scenario(study, rule)
    options, _, _ = model._transfers(study, rule, selected, removed)
    first, _, budget = rule.limits
    viable = {}
    for h, rows in options.items():
        if h in removed[HOME]:
            continue
        row = [(j, b) for j, b in rows if j not in removed[END]]
        if row:
            viable[h] = row, [b for _, b in row]

    def coords(k):
        return (study.homes[k] if k >= 0 else study.ends[~k])[COORDS]

    @lru_cache(maxsize=262144)
    def distance(a, b):
        return radius(coords(a), coords(b))

    totals, counties, detail = _empty(), defaultdict(_empty), None
    examples = [None]*len(RADII)
    try:
        for i, k, state in study.scope(rule):
            code, n = study.points[i][:2]
            entries = list(model._entries(study, rule, selected, i, state, first))
            choices = []
            for h, a in entries:
                if h not in viable:
                    continue
                row, costs = viable[h]
                count = bisect_right(costs, budget-a)
                if count:
                    choices.append((h, a, row, count))
            bounds = _limits(choices, distance, rule.priority == "total")
            _count(totals, n, bounds)
            _count(counties[k], n, bounds)
            if bounds and not bounds[2]:
                d = min(bounds[:2])
                for ix, r in enumerate(RADII):
                    old = examples[ix]
                    if d <= r and (old is None or (-n, code) < (-old["residents"], old["code"])):
                        examples[ix] = dict(code=code, residents=n, radius_m=d,
                                            stop=1 if d == bounds[0] else 2)
            if code == origin:
                after, best = model._routes(study, entries, options, rule, removed)
                neighbors = {h: dict(row[:count]) for h, _, row, count in choices}
                costs = {h: a for h, a, _, _ in choices}
                after["footprints"] = profile(study, neighbors, costs, best, total=rule.priority == "total")
                detail = dict(code=code, county=k, residents=n, after=after)
                check = [min(RADII[-1]+1, item["radius_m"]) for item in after["footprints"]]
                require(check == ([] if bounds is None else list(bounds[:2])), "radius witness differs")
    finally:
        distance.cache_clear()
    require(counties and (origin is None or detail is not None), "unknown center or outside scope")
    _check(totals)
    for row in counties.values():
        _check(row)
    return dict(settings=vars(rule), experiment=METHOD, totals=totals, counties=dict(counties),
                additional_examples=examples, origin=detail)
