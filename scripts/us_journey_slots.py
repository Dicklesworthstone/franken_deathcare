"""Overlapping synthetic arrival cohorts and integer room at both service dates."""
from collections import Counter, defaultdict
from dataclasses import dataclass, replace

import us_journey_capacity as capacity
import us_journey_timing as timing
from us_journey_model import DAYS, HOME, END, ID, _shorter, demo, require, site
from us_journey_timing import DATES

MASK32 = 2**32 - 1
EDGE_LIMIT = 5_000_000
# Visit the year in a fixed, dispersed order, rotated per site. 64 is coprime to 365.
# The inverse gives the position of any date without materializing a calendar per site.
RANK_STEP = pow(64, -1, DAYS)
METHOD = dict(schema=1, unit="whole synthetic arrivals",
              distribution="Apportion each annual county estimate to the 2020 populated centers in stored order "
                           "by systematic rounding. Scatter those units over 365 dates with a seeded counter. "
                           "Date draws are shared across screens, scales and areas for the same county and year.",
              commitments="Schedule the intact preferred pair on t and t + lag. Hold both slots of every intact "
                          "assignment outside the intake pool or intake dates. Release both slots of broken "
                          "assignments within that pool. No new bookings from origins outside intact reach.",
              room="At an eligible listing on its appointment date use released slots, a daily reserve and a "
                   "staggered integer share of floor(annual intact assignments times growth percent / 100). "
                   "From a site-specific start, advance by 64 dates modulo 365 per extra slot. "
                   "Unused slots expire. No carryover, travel time, staffing or storage model.",
              solution="Maximize complete journeys. Verify integral flow conservation and a cut of equal size. "
                       "The area range includes all maximum allocations. The timetable describes one optimum. "
                       "Where choices coincide, a decomposition assigns units in stored center order. "
                       "Compare the same arrivals at four wait allowances. Neither delay nor distance is minimized.",
              limits="Simulated demand, disruptions and room. No identifiable cases, observed daily volumes, "
                     "real availability, operating hours, referrals, service instructions or forecasts.")


@dataclass(frozen=True)
class Intake:
    days: int = 7
    seed: int = 1
    growth: int = 25
    reserve: int = 0
    national: bool = False

    def __post_init__(self):
        for v, lo, hi in ((self.days, 1, 14), (self.seed, 0, MASK32), (self.growth, 0, 500),
                          (self.reserve, 0, 1000)):
            require(type(v) is int and lo <= v <= hi, "invalid intake days, seed, growth or reserve")
        require(type(self.national) is bool, "invalid competition pool")

    def validate(self, plan, rule, replays):
        require(type(replays) is int and 1 <= replays <= 32 and self.seed+replays-1 <= MASK32,
                "invalid seed replay range")
        require(plan.start+self.days <= plan.days, "intake needs complete service windows in 2025")
        a, b, budget = rule.limits
        require(a+b <= budget, "daily recovery requires a nonbinding combined limit")


def _mix(value):
    """A reproducible 32-bit permutation for synthetic dates. Keep JS and Python integer semantics identical."""
    x = value & MASK32
    x = ((x ^ (x >> 16))*0x7FEB352D) & MASK32
    x = ((x ^ (x >> 15))*0x846CA68B) & MASK32
    return x ^ (x >> 16)


def _allocations(study, year, seed):
    """Give each center a half-open range in its county's shared annual stream."""
    residents = Counter()
    for code, n, _, _ in study.points:
        residents[study.bridge.get(code, code[:5])] += n
    require(residents.keys() == study.deaths.keys() and min(residents.values()) > 0,
            "annual county denominator mismatch")
    annual = {k: v[demo.YEARS.index(year)] for k, v in study.deaths.items()}
    require(all(type(n) is int and 0 <= n < 2**31 for n in annual.values()), "invalid county volume")
    bases = {k: _mix(_mix(int(k)) ^ seed) for k in residents}
    remainder = {k: (_mix(base ^ 0x68BC21EB)*residents[k]) >> 32 for k, base in bases.items()}
    assigned = Counter()
    for i, (code, n, _, _) in enumerate(study.points):
        county = study.bridge.get(code, code[:5])
        units, remainder[county] = divmod(n*annual[county]+remainder[county], residents[county])
        begin = assigned[county]
        assigned[county] += units
        yield i, county, bases[county], begin, begin+units
    require(dict(assigned) == annual, "synthetic annual totals differ from county estimates")


def _draws(study, year, seed, start, count):
    """Return each center's annual count and sampled arrivals during the intake window."""
    for i, county, base, begin, end in _allocations(study, year, seed):
        daily = {}
        for k in range(begin, end):
            d = (_mix(base+k)*DAYS) >> 32
            if start <= d < start+count:
                daily[d] = daily.get(d, 0)+1
        yield i, county, end-begin, daily


def _incumbent(entries, options, total):
    # Caller requires a nonbinding combined limit, so the first transfer always fits.
    choice = None
    for h, a in entries:
        if h in options:
            p = h, a, *options[h][0]
            if not total:
                return p
            if _shorter(choice, p):
                choice = p
    return choice


def _counts():
    return dict(arrivals=0, covered=0, displaced=0)


@dataclass
class Bookings:
    annual: dict
    released: dict
    displaced: list
    days: list
    totals: dict


def _book(ctx, intake, *, draws=None):
    """Only a failed appointment releases its two linked bookings. Keep detoured but feasible pairs."""
    plan, rule, study = ctx.schedule, ctx.rule, ctx.study
    intake.validate(plan, rule, 1)
    annual = {HOME: Counter(), END: Counter()}
    released = {HOME: Counter(), END: Counter()}
    displaced = []
    dates = [dict(day=DATES[d], pool=_counts(), area=_counts())
             for d in range(plan.start, plan.start+intake.days)]
    total = dict(annual_us=0, annual_covered_us=0, annual_area=0, annual_covered_area=0, pool=_counts(), area=_counts())
    # Validate scope even for a county with an annual count of zero.
    require(next(study.scope(rule), None) is not None, "unknown intake area")
    if draws is None:
        draws = _draws(study, rule.year, intake.seed, plan.start, intake.days)
    for i, county, units, daily in draws:
        if not units:
            continue
        state = site.STATES[study.points[i][0][:2]]
        inside = rule.area in ("US", county, state)
        pool = inside or intake.national
        total["annual_us"] += units
        total["annual_area"] += units*inside
        if pool:
            for d, n in daily.items():
                row = dates[d-plan.start]
                row["pool"]["arrivals"] += n
                row["area"]["arrivals"] += n*inside
        # Only displaced arrivals need the complete list again. With nearest-first
        # selection most incumbent searches stop after a handful of choices.
        entries = timing.model._entries(study, rule, ctx.selected, i, state, rule.limits[0])
        base = _incumbent(entries, ctx.options, rule.priority == "total")
        if base is None:
            continue
        h, _, j, _ = base
        annual[HOME][h] += units
        annual[END][j] += units
        total["annual_covered_us"] += units
        total["annual_covered_area"] += units*inside
        if not (pool and daily):
            continue
        index = study.entry(i, rule)[0]
        incoming = ctx.incoming.get(index)
        alternatives = None
        detour1 = incoming is not None and not any(k == h for k, _ in incoming)
        detour2 = h in ctx.outgoing and not any(k == j for k, _ in ctx.outgoing[h])
        for d, n in daily.items():
            e = d+plan.lag
            row = dates[d-plan.start]
            row["pool"]["covered"] += n
            row["area"]["covered"] += n*inside
            if (ctx.appointment(HOME, h, d) and ctx.appointment(END, j, e)
                    and not (detour1 and ctx.road_days & (1 << d) or detour2 and ctx.road_days & (1 << e))):
                continue
            row["pool"]["displaced"] += n
            row["area"]["displaced"] += n*inside
            released[HOME][h, d] += n
            released[END][j, e] += n
            if alternatives is None:
                alternatives = ctx.original(i, state)
            displaced.append((d, n, inside, alternatives, incoming))
    for row in dates:
        for label in ("pool", "area"):
            for key, n in row[label].items():
                total[label][key] += n
        require(all(row["area"][k] <= n for k, n in row["pool"].items()), "unbalanced daily cohort")
    require(annual[HOME].total() == annual[END].total() == total["annual_covered_us"] <= total["annual_us"]
            and released[HOME].total() == released[END].total() == total["pool"]["displaced"]
            == sum(n for _, n, _, _, _ in displaced), "unbalanced appointment bookings")
    return Bookings(annual, released, displaced, dates, total)


def _extra(k, stage, d, annual, growth):
    """Each increase extends the same sequence, so no day loses room as growth rises."""
    base, remainder = divmod(annual*growth//100, DAYS)
    phase = (_mix(k ^ (0xBA71A5 if stage == HOME else 0x5EED27))*DAYS) >> 32
    rank = ((d-phase)*RANK_STEP) % DAYS
    return base + (rank < remainder)


def _room(book, intake, stage, key):
    k, d = key
    return (book.released[stage][key]+intake.reserve+
            _extra(k, stage, d, book.annual[stage][k], intake.growth))


@dataclass
class Network:
    demand: Counter
    area: Counter
    cohorts: dict
    onward: dict
    first: dict
    second: dict
    reachable: list
    edges: int


def _network(ctx, book, intake, one, two):
    """Every first vertex includes its date, so all arrivals using it have the same second-date choices."""
    plan = ctx.schedule
    policy = ctx.rule.withhold_unknown
    demand, area = Counter(), Counter()
    cohorts = defaultdict(list)
    onward, first, second = {}, {}, {}
    tested = {}
    eligible = [dict(pool=0, area=0) for _ in range(intake.days)]
    edges = 0

    def choices(h, d):
        nonlocal edges
        key = h, d
        if key in tested:
            return tested[key]
        if not ctx.appointment(HOME, h, d) or h not in ctx.options:
            return False
        room = _room(book, intake, HOME, key)
        possible = False
        targets = []
        for e in range(d+plan.lag, d+plan.lag+two+1):
            rows = ctx.outgoing.get(h, ctx.options[h]) if ctx.road_days & (1 << e) else ctx.options[h]
            for j, _ in rows:
                if not ctx.masks[END][j][policy] & (1 << e):
                    continue
                possible = True
                if not room:
                    tested[key] = True
                    return True
                target = j, e
                amount = second.get(target)
                if amount is None:
                    amount = _room(book, intake, END, target)
                    if amount:
                        second[target] = amount
                        edges += 1
                if amount:
                    targets.append(target)
                    edges += 1
                    require(edges <= EDGE_LIMIT, "daily slot network exceeds limit, narrow the screen or intake")
        if targets:
            first[key] = room
            onward[key] = tuple(targets)
            edges += 1
        tested[key] = possible
        return possible

    for t, n, inside, entries, incoming in book.displaced:
        viable = []
        possible = False
        for d in range(t, t+one+1):
            rows = incoming if incoming is not None and ctx.road_days & (1 << d) else entries
            for h, _ in rows:
                if choices(h, d):
                    possible = True
                    if (h, d) in first:
                        viable.append((h, d))
        if possible:
            eligible[t-plan.start]["pool"] += n
            eligible[t-plan.start]["area"] += n*inside
        if viable:
            group = tuple(sorted(viable))
            if group not in demand:
                edges += 1+len(group)
                require(edges <= EDGE_LIMIT, "daily slot network exceeds limit, narrow the screen or intake")
            demand[group] += n
            cohorts[group].append((t, inside, n))
            if inside:
                area[group] += n
    require(edges == len(demand)+sum(map(len, demand))+len(first)+sum(map(len, onward.values()))+len(second)
            and edges <= EDGE_LIMIT and area <= demand, "daily slot network dimensions differ")
    return Network(demand, area, cohorts, onward, first, second, eligible, edges)


def _solve(ctx, book, intake, one, two):
    graph = _network(ctx, book, intake, one, two)
    total = book.totals
    earliest = ctx.schedule.start
    latest = earliest+intake.days+ctx.schedule.lag+one+two
    dates = {d: dict(day=DATES[d], first=0, second=0, first_cut=0, second_cut=0)
             for d in range(earliest, latest)}
    bottlenecks = []
    timetable = defaultdict(lambda: [0, 0])

    def observe(first, second, cut1, cut2, paths):
        sources = {group: list(reversed(rows)) for group, rows in graph.cohorts.items()}
        assigned, sent = Counter(), Counter()
        for group, home, end, n in paths:
            require(home in group and end in graph.onward[home] and n > 0, "invalid appointment path")
            d, e = home[1], end[1]
            assigned[home] += n
            sent[end] += n
            while n:
                t, inside, units = sources[group].pop()
                amount = min(n, units)
                require(t <= d <= t+one and d+ctx.schedule.lag <= e <= d+ctx.schedule.lag+two,
                        "appointment outside allowed dates")
                cell = timetable[t, d, e]
                cell[0] += amount
                cell[1] += amount*inside
                n -= amount
                if units > amount:
                    sources[group].append((t, inside, units-amount))
        require(assigned == Counter(first) and sent == Counter(second), "timetable differs from slot use")
        for stage, site, table, used, cut, key in ((HOME, ctx.study.homes, graph.first, first, cut1, "first"),
                                                   (END, ctx.study.ends, graph.second, second, cut2, "second")):
            for pair, n in used.items():
                k, d = pair
                require(0 <= n <= table[pair] and ctx.appointment(stage, k, d), "invalid daily slot use")
                dates[d][key] += n
            for k, d in cut:
                room = table[k, d]
                require(used[k, d] == room, "unsaturated service cut")
                dates[d][key+"_cut"] += room
                bottlenecks.append(dict(day=DATES[d], stage=stage, listing=site[k][ID], slots=room,
                                        released=book.released[stage][k, d], annual=book.annual[stage][k]))

    def run(demand, observer=None):
        return capacity._solve(demand, graph.onward, graph.first, graph.second, observe=observer)

    solution = run(graph.demand, observe)
    best = solution["recovered"]
    low = high = best
    if graph.area != graph.demand:
        high = run(graph.area)["recovered"]
        low = best-run(graph.demand-graph.area)["recovered"]
    reach = {label: sum(row[label] for row in graph.reachable) for label in ("pool", "area")}
    require(0 <= low <= high <= best and high <= graph.area.total() <= reach["area"]
            <= total["area"]["displaced"] and best <= graph.demand.total() <= reach["pool"]
            <= total["pool"]["displaced"], "daily slot recovery bounds differ")
    cut = dict(solution["cut"])
    cut["arrivals"] = cut.pop("residents")
    schedule = [dict(arrival=DATES[t], first=DATES[d], second=DATES[e], recovered=n, area=a)
                for (t, d, e), (n, a) in sorted(timetable.items())]
    require(sum(v["recovered"] for v in schedule) == best and low <= sum(v["area"] for v in schedule) <= high,
            "timetable outside recovery bounds")
    require(sum(d["first"] for d in dates.values()) == sum(d["second"] for d in dates.values()) == best
            and sum(d["first_cut"] for d in dates.values()) == cut["funeral_room"]
            and sum(d["second_cut"] for d in dates.values()) == cut["endpoint_room"],
            "daily slot witness does not balance")
    bottlenecks.sort(key=lambda v: (-v["slots"], v["day"], v["stage"], v["listing"]))
    return dict(first_wait=one, second_wait=two,
                reachable=reach["pool"], geographic_loss=total["pool"]["displaced"]-reach["pool"],
                no_room_path=reach["pool"]-graph.demand.total(), competition_loss=graph.demand.total()-best,
                recovered=best, min_cut=solution["min_cut"], unrecovered=total["pool"]["displaced"]-best,
                area=dict(reachable=reach["area"], lower=low, upper=high),
                graph=dict(groups=len(graph.demand), first_dates=len(graph.first), second_dates=len(graph.second),
                           edges=graph.edges), cut=cut, largest_cut_slots=bottlenecks[:12],
                cohorts=[dict(day=d["day"], **n) for d, n in zip(book.days, graph.reachable, strict=True)],
                service_days=list(dates.values()), timetable=schedule)


def _one(ctx, intake):
    book = _book(ctx, intake)
    prior = {}
    results = {}
    a, b = ctx.schedule.first_wait, ctx.schedule.second_wait
    for name, one, two in (("fixed", 0, 0), ("first", a, 0), ("second", 0, b), ("both", a, b)):
        if (one, two) not in prior:
            prior[one, two] = _solve(ctx, book, intake, one, two)
        results[name] = prior[one, two]
    for key in ("reachable", "recovered"):
        for arm in ("first", "second"):
            require(results["fixed"][key] <= results[arm][key] <= results["both"][key],
                    "more flexibility reduced recovery")
    return dict(totals=book.totals, days=book.days, scenarios=results)


def analyze(ctx, intake, replays=1):
    """One booking experiment with optional consecutive seeds. Report each replay without distributional claims."""
    intake.validate(ctx.schedule, ctx.rule, replays)
    result = _one(ctx, intake)
    samples = []
    for i in range(replays):
        seed = intake.seed+i
        run = result if i == 0 else _one(ctx, replace(intake, seed=seed))
        t, cases = run["totals"], run["scenarios"]
        both = cases["both"]
        samples.append(dict(seed=seed, **t["pool"], fixed=cases["fixed"]["recovered"],
                            recovered=both["recovered"], reachable=both["reachable"], unrecovered=both["unrecovered"],
                            area_displaced=t["area"]["displaced"], area_low=both["area"]["lower"],
                            area_high=both["area"]["upper"]))
    settings = {k: v for k, v in vars(ctx.rule).items() if k != "day"}
    return dict(settings=dict(settings, weather=bool(ctx.rule.day)), schedule=vars(ctx.schedule), intake=vars(intake),
                experiment=METHOD, calendar=timing.METHOD, replays=samples, **result, **ctx.road_info)
