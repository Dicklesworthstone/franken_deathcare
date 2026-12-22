"""Two appointment dates, temporary outages and a complete 2025 arrival calendar."""
from bisect import bisect_right
from collections import Counter, defaultdict
from dataclasses import dataclass, replace
from functools import lru_cache
import math

import us_journey_model as model
from us_journey_model import DAYS, END, HOME, YEAR_MASK, demo, require, weather

DATES = weather.DATES
ALL = (YEAR_MASK, YEAR_MASK)
WEEKDAYS = sum(1 << i for i in range(DAYS) if (i+2) % 7 < 5)  # 1 January 2025 was Wednesday.
RESCUES = ("first_only", "second_only", "either_alone", "both_required")
METRICS = ("same_day_lost", "scheduled_lost", "reopened", "newly_lost", *RESCUES, "lost",
           "scheduled_open", "scheduled_known", "lost_open", "lost_known", "unknown_sensitive")
METHOD = dict(schema=1,
              dates="Arrival t. First appointment d from t through t + first_wait. "
                    "Second e from d + lag through d + lag + second_wait. Inclusive calendar days. "
                    "Exclude all arrivals whose full choice window would cross December 31.",
              experiment="Use the same intact directed journeys and mileage rules throughout. Test each listing, "
                         "weekday screen and directed leg on its own service date. One site window applies to "
                         "individual, county and circle losses. Weather is always evaluated on each service date.",
              comparison="Same day tests t and t. Scheduled tests t and t + lag. Reopened and newly lost compare "
                         "those two screens. The four rescues split the scheduled failures with a flexible solution.",
              uncertainty="Open keeps unmeasured weather. Known requires a measured negative wherever weather applies. "
                          "Both are losses relative to intact coverage. Other metrics use the selected policy.",
              limits="Geographic feasibility only. Arrival, waits, closures and calendars are assumptions. "
                     "No operating hours, observed appointments, real cases, road conditions or recommendations.")


def _range(window):
    if window is None:
        return YEAR_MASK
    require(isinstance(window, tuple) and len(window) == 2 and all(x in DATES for x in window)
            and window[0] <= window[1], "invalid 2025 window")
    return (1 << (DATES.index(window[1])+1)) - (1 << DATES.index(window[0]))


@dataclass(frozen=True)
class Schedule:
    arrival: str
    lag: int = 2
    first_wait: int = 1
    second_wait: int = 2
    site_window: tuple | None = None
    road_window: tuple | None = None
    weekdays_only: str | None = None

    def __post_init__(self):
        for v, top in ((self.lag, 14), (self.first_wait, 7), (self.second_wait, 7)):
            require(type(v) is int and 0 <= v <= top, "invalid timing allowance")
        require(self.arrival in DATES[:self.days], "arrival needs a complete 2025 window")
        require(self.weekdays_only in (None, HOME, END, "both"), "invalid weekday restriction")
        _range(self.site_window)
        _range(self.road_window)

    @property
    def days(self):
        return DAYS-self.lag-self.first_wait-self.second_wait

    @property
    def start(self):
        return DATES.index(self.arrival)

    def validate(self, rule, roads):
        require(not rule.day or rule.day == self.arrival, "weather reference must match the selected arrival")
        require(self.site_window is None or rule.remove or rule.drop_county or rule.drop_at, "no site loss to time")
        require(self.road_window is None or roads, "no road loss to time")


@dataclass
class Context:
    study: model.Study
    rule: model.Rule
    schedule: Schedule
    selected: dict
    options: dict
    masks: dict
    incoming: dict
    outgoing: dict
    road_days: int
    road_info: dict

    def original(self, i, state):
        return list(model._entries(self.study, self.rule, self.selected, i, state, self.rule.limits[0]))

    def appointment(self, stage, k, day, strict=None):
        policy = self.rule.withhold_unknown if strict is None else strict
        return bool(self.masks[stage][k][policy] & (1 << day))


def _masks(study, rule, plan, selected, off):
    # Weather and civil-calendar constraints remain active outside a temporary site outage.
    if rule.day:
        masks = model._availability(study, rule, selected, {HOME: set(), END: set()})
    else:
        masks = {stage: dict.fromkeys(items, ALL) for stage, items in selected.items()}
    sites = _range(plan.site_window)
    for stage, flags in masks.items():
        full = WEEKDAYS if plan.weekdays_only in ("both", stage) else YEAR_MASK
        if full == YEAR_MASK and not off[stage]:
            continue
        for j, (permissive, known) in flags.items():
            allowed = full & ~sites if j in off[stage] else full
            flags[j] = permissive & allowed, known & allowed
    return masks


def prepare(study, rule, plan, *, closures=None):
    """Prepare one road counterfactual shared by all dates, without changing the measured trip tables."""
    plan.validate(rule, closures is not None)
    selected, off, _ = model._scenario(study, rule, static_only=True)
    options, _, _ = model._transfers(study, rule, selected, off)
    masks = _masks(study, rule, plan, selected, off)
    first, onward, audit = {}, {}, {}
    if closures is not None:
        import us_journey_impact as impact
        scope = study.scope(replace(rule, area="US"))
        first, onward, stats = impact._patches(study, rule, scope, selected, options, closures)
        audit = dict(exclusions=closures.roads, search=stats)
    return Context(study, rule, plan, selected, options, masks, first, onward,
                   _range(plan.road_window) if closures is not None else 0, audit)


def _links(ordinary, changed, road_days):
    """Merge costs with disjoint validity. A longer detour can make a joint limit bind on only some dates."""
    if changed is None:
        for j, cost in ordinary:
            yield j, cost, YEAR_MASK
        return
    if road_days == YEAR_MASK:
        for j, cost in changed:
            yield j, cost, YEAR_MASK
        return
    k = 0
    for j, cost in ordinary:
        while k < len(changed) and changed[k][1] < cost:
            yield *changed[k], road_days
            k += 1
        yield j, cost, YEAR_MASK ^ road_days
    for pos in range(k, len(changed)):
        yield *changed[pos], road_days


def _prefix(ctx, h, choices):
    """Only store distances that change the reachable set of second appointment dates."""
    costs, dates = [], []
    covered = known = 0
    flags = ctx.masks[END]
    for j, b, valid in _links(choices, ctx.outgoing.get(h), ctx.road_days):
        x, y = flags[j]
        if x & valid & ~covered or y & valid & ~known:
            covered |= x & valid
            known |= y & valid
            costs.append(b)
            dates.append((covered, known))
            if known == YEAR_MASK:
                break
    return costs, dates


def _unions(ctx, prefixes, index, entries, budget):
    """Feasible first dates by exact second wait. Never join openings from different first listings."""
    plan = ctx.schedule
    n = plan.second_wait+1
    policy = ctx.rule.withhold_unknown
    selected = [0]*n
    other = [0]*n
    same = 0
    for h, a, valid in _links(entries, ctx.incoming.get(index), ctx.road_days):
        if h not in prefixes:
            continue
        costs, masks = prefixes[h]
        k = bisect_right(costs, budget-a)-1
        if k < 0:
            continue
        left, right = ctx.masks[HOME][h], masks[k]
        first = valid & left[policy]
        alt = valid & left[not policy]
        same |= first & right[policy]
        x, y = right[policy] >> plan.lag, right[not policy] >> plan.lag
        for w in range(n):
            selected[w] |= first & (x >> w)
            other[w] |= alt & (y >> w)
        if same == YEAR_MASK and selected[0] == other[0] == YEAR_MASK >> plan.lag:
            break
    return same, tuple(selected), tuple(other)


def _wait(days, n):
    result = days
    for k in range(1, n+1):
        result |= days >> k
    return result


def _classify(plan, strict, same, selected, other):
    """Partition complete-window arrivals and find the minimum possible completion delay."""
    full = (1 << plan.days)-1
    deadlines = [0]*(plan.first_wait+plan.second_wait+1)
    second = alt = 0
    for w, days in enumerate(selected):
        second |= days
        alt |= other[w]
        for k in range(plan.first_wait+1):
            deadlines[w+k] |= days >> k
    first = _wait(selected[0], plan.first_wait)
    remaining = full
    for k, mask in enumerate(deadlines):
        deadlines[k] = remaining & mask
        remaining &= ~mask
    missed = full & ~selected[0]
    same_missing = full & ~same
    saved = missed & ~remaining
    alt_loss = full & ~_wait(alt, plan.first_wait)
    other_missed = full & ~other[0]
    loose, known = (alt_loss, remaining) if strict else (remaining, alt_loss)
    immediate, certain = (other_missed, missed) if strict else (missed, other_missed)
    require(not (loose & ~known or immediate & ~certain or remaining & ~missed or alt_loss & ~other_missed),
            "inconsistent schedule masks")
    return ((same_missing, missed, same_missing & ~missed, missed & ~same_missing,
             saved & first & ~second, saved & second & ~first, saved & first & second,
             saved & ~(first | second), remaining, immediate, certain, loose, known, known ^ loose),
            tuple(deadlines))


def _account(row, strict):
    require(row["lost"] + sum(row[k] for k in RESCUES) == row["scheduled_lost"]
            == row["same_day_lost"]-row["reopened"]+row["newly_lost"]
            == row["scheduled_known" if strict else "scheduled_open"]
            and row["lost"] == row["lost_known" if strict else "lost_open"]
            and row["lost_open"]+row["unknown_sensitive"] == row["lost_known"] <= row["scheduled_known"]
            and row["lost_open"] <= row["scheduled_open"] <= row["scheduled_known"], "unbalanced journey timing")


def _selected(masks, day):
    return {k: int(bool(v & (1 << day))) for k, v in zip(METRICS, masks, strict=True)}


def _weights(study, counties, year, n_days):
    """Sharp within-county bounds for fixed annual weights spread uniformly over the included dates."""
    keys = ("scheduled_lost", "lost", "lost_open", "lost_known")
    report = {}
    for k in keys:
        estimates, low, high = [], 0, 0
        for county, row in counties.items():
            volume = study.deaths[county][demo.YEARS.index(year)]
            stats = row["resident_days"]
            estimates.append(volume*stats[k]/row["residents"])
            low += volume*row["range"][k][0]
            high += volume*row["range"][k][1]
        report[k] = dict(proportional=round(math.fsum(estimates)/n_days, 3),
                         lower=round(low/n_days, 3), upper=round(high/n_days, 3))
    return report


def _evidence(ctx, stage, k, day, strict):
    rule, plan = ctx.rule, ctx.schedule
    active = bool(_range(plan.site_window) & (1 << day))
    r = replace(rule, day=DATES[day] if rule.day else None, withhold_unknown=strict if rule.day else False,
                remove=rule.remove if active else (), drop_county=rule.drop_county if active else None,
                drop_at=rule.drop_at if active else None, radius_m=rule.radius_m if active else None,
                stages=rule.stages if active or rule.day else "both")
    site = (ctx.study.homes if stage == HOME else ctx.study.ends)[k]
    blocked = plan.weekdays_only in (stage, "both") and not WEEKDAYS & (1 << day)
    center = model.anchor(ctx.study, r)
    evidence = model._site_evidence(ctx.study, site, r, stage, center,
                                    not ctx.appointment(stage, k, day, strict) if not blocked else
                                    _site_off(ctx, r, stage, site, center))
    if blocked:
        evidence["removed"] = True
        evidence["suspended_by"].append("weekend")
    require(bool(evidence["suspended_by"]) != ctx.appointment(stage, k, day, strict),
            "appointment evidence differs from masks")
    evidence.update(day=DATES[day], road_loss_active=bool(ctx.road_days & (1 << day)))
    return evidence


def _site_off(ctx, rule, stage, site, center):
    hit = False
    if rule.day:
        key = site[model.STATIONS][weather.ELEMENTS.index(rule.element)*2]
        hit = weather.signal(ctx.study.stations[rule.element][key][-1], rule) if key is not None else None
    distance = model.radius(center[model.COORDS], site[model.COORDS]) if center is not None else None
    return bool(model._causes(site, rule, rule.stages in ("both", stage), rule.remove, distance, hit))


def _probe(ctx, index, entries, d, e, strict):
    """Direct enumeration for one appointment pair. Independent of the distance-prefix calendar."""
    budget = ctx.rule.limits[2]
    rows = ctx.incoming.get(index, entries) if ctx.road_days & (1 << d) else entries
    choice = None
    pairs = 0
    for h, a in rows:
        if h not in ctx.options or not ctx.appointment(HOME, h, d, strict):
            continue
        onward = ctx.outgoing.get(h, ctx.options[h]) if ctx.road_days & (1 << e) else ctx.options[h]
        for j, b in onward:
            if a+b > budget:
                break
            if ctx.appointment(END, j, e, strict):
                pairs += 1
                candidate = h, a, j, b
                if choice is None or ctx.rule.priority == "total" and model._shorter(choice, candidate):
                    choice = candidate
    return choice, pairs


def witness(ctx, i, county, entries, masks, deadlines):
    """Daily status, all admissible appointment-date pairs and the earliest completion at one origin."""
    study, plan, rule = ctx.study, ctx.schedule, ctx.rule
    index = study.entry(i, rule)[0]
    t = plan.start
    strict = rule.withhold_unknown
    reference = None
    for h, a in entries:
        if h in ctx.options and a+ctx.options[h][0][1] <= rule.limits[2]:
            p = h, a, *ctx.options[h][0]
            if reference is None or rule.priority == "total" and model._shorter(reference, p):
                reference = p

    def describe(p, d, e):
        if p is None:
            return None
        return dict(model._path(study, p), first=_evidence(ctx, HOME, p[0], d, strict),
                    second=_evidence(ctx, END, p[2], e, strict))

    def distance(row, target):
        return next((m for k, m in row if k == target), None)

    base = dict(code=study.points[i][0], residents=study.points[i][1], county=county, arrival=plan.arrival,
                intact=model._path(study, reference))
    if reference is None:
        require(masks is None, "unexpected timing coverage")
        return base
    h, _, j, _ = reference
    first_rows = ctx.incoming.get(index, entries) if ctx.road_days & (1 << t) else entries
    scheduled = t+plan.lag
    study_row = ctx.options[h]
    next_rows = ctx.outgoing.get(h, study_row) if ctx.road_days & (1 << scheduled) else study_row
    a, b = distance(first_rows, h), distance(next_rows, j)
    retained = a is not None and b is not None and a+b <= rule.limits[2]
    original = dict(first_m=a, second_m=b, roads_fit=retained, first=_evidence(ctx, HOME, h, t, strict),
                    second=_evidence(ctx, END, j, scheduled, strict))
    fixed, count = _probe(ctx, index, entries, t, t, strict)
    best, grid = None, []
    for delay in range(len(deadlines)):
        for move in range(max(0, delay-plan.second_wait), min(delay, plan.first_wait)+1):
            d, e = t+move, scheduled+delay
            p, pairs = _probe(ctx, index, entries, d, e, strict)
            grid.append(dict(first=DATES[d], second=DATES[e], pairs=pairs, best=model._path(study, p)))
            if p and best is None:
                best = dict(delay=delay, **describe(p, d, e))
    detail = _selected(masks, t)
    require(bool(fixed) != bool(detail["same_day_lost"]) and bool(grid[0]["pairs"]) != bool(detail["scheduled_lost"])
            and bool(best) != bool(detail["lost"])
            and (not best or deadlines[best["delay"]] & (1 << t)), "direct appointment replay disagrees")
    days = []
    for day in range(plan.days):
        status = _selected(masks, day)
        delay = next((k for k, mask in enumerate(deadlines) if mask & (1 << day)), None)
        days.append(dict(day=DATES[day], delay=delay, **status))
    return dict(base, incumbent=original, same_day=describe(fixed, t, t), same_day_pairs=count, grid=grid,
                earliest=best, selected=detail, days=days)


def analyze(ctx, origin=None):
    """Report the date-by-date population accounts and the county-weight allocation sensitivity."""
    study, rule, plan = ctx.study, ctx.rule, ctx.schedule
    prefixes = {h: _prefix(ctx, h, row) for h, row in ctx.options.items()}
    budget = rule.limits[2]
    counts = [Counter() for _ in METRICS]
    delays = [Counter() for _ in range(plan.first_wait+plan.second_wait+1)]
    bounds = ("scheduled_lost", "lost", "lost_open", "lost_known")

    def new_county():
        return dict(residents=0, covered=0, ever_lost=0, resident_days=dict.fromkeys(METRICS, 0),
                    selected=dict.fromkeys(METRICS, 0), range={k: [plan.days, 0] for k in bounds})

    classify = lru_cache(maxsize=4096)(_classify)
    regions = defaultdict(new_county)
    detail = None
    flag = 1 << plan.start
    for i, county, state in study.scope(rule):
        code, n = study.points[i][:2]
        row = regions[county]
        row["residents"] += n
        entries = ctx.original(i, state)
        eligible = [(h, a) for h, a in entries if h in ctx.options and a+ctx.options[h][0][1] <= budget]
        masks = deadlines = None
        if eligible:
            row["covered"] += n
            idx = study.entry(i, rule)[0]
            flags = _unions(ctx, prefixes, idx, eligible, budget)
            masks, deadlines = classify(plan, rule.withhold_unknown, *flags)
            for k, table, mask in zip(METRICS, counts, masks, strict=True):
                if mask:
                    table[mask] += n
                    row["resident_days"][k] += n*mask.bit_count()
                    if mask & flag:
                        row["selected"][k] += n
                    if k == "lost":
                        row["ever_lost"] += n
            for series, mask in zip(delays, deadlines, strict=True):
                if mask:
                    series[mask] += n
        for k, pair in row["range"].items():
            days = masks[METRICS.index(k)].bit_count() if masks else 0
            pair[0], pair[1] = min(pair[0], days), max(pair[1], days)
        if code == origin:
            detail = witness(ctx, i, county, entries, masks, deadlines)
    require(regions and (origin is None or detail), "empty scope or unknown origin")
    totals = {k: sum(c[k] for c in regions.values()) for k in ("residents", "covered", "ever_lost")}
    series = {k: model._daily(v) for k, v in zip(METRICS, counts, strict=True)}
    completions = [model._daily(table) for table in delays]
    days = []
    for i, day in enumerate(DATES[:plan.days]):
        stats = {k: row[i] for k, row in series.items()}
        _account(stats, rule.withhold_unknown)
        finish = [d[i] for d in completions]
        require(sum(finish)+stats["lost"] == finish[0]+stats["scheduled_lost"] == totals["covered"]
                and max(stats["scheduled_known"], stats["same_day_lost"]) <= totals["covered"],
                "unbalanced earliest completions")
        days.append(dict(day=day, delay=finish, **stats))
    for county in regions.values():
        _account(county["resident_days"], rule.withhold_unknown)
        _account(county["selected"], rule.withhold_unknown)
    for k in METRICS:
        require(sum(c["selected"][k] for c in regions.values()) == days[plan.start][k]
                and sum(c["resident_days"][k] for c in regions.values()) == sum(series[k]),
                "calendar and county totals differ")
    settings = {k: v for k, v in vars(rule).items() if k != "day"}
    return dict(settings=dict(settings, weather=bool(rule.day)), schedule=vars(plan), experiment=METHOD,
                period=[DATES[0], DATES[plan.days-1]], excluded_arrivals=DAYS-plan.days,
                totals=totals, resident_days={k: sum(v) for k, v in series.items()},
                delay=[sum(d) for d in completions], counties=dict(regions),
                resident_death_weights=_weights(study, regions, rule.year, plan.days),
                selected=days[plan.start], days=days, peak={k: max(days, key=lambda r: r[k])["day"] for k in METRICS},
                origin=detail, **ctx.road_info)
