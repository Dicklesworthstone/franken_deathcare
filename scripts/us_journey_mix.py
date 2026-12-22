"""Linked funeral and disposition scenarios on the same synthetic arrivals and dated slots."""
from collections import Counter, defaultdict
from dataclasses import asdict, dataclass, replace

import us_disposition
import us_journey_joint as joint
import us_journey_slots as slots
import us_journey_timing as timing
from us_journey_model import DAYS, HOME, END, ID, ROLES, demo, paths, require, site

CREMATION, CEMETERY, OUTSIDE = "cremation", "cemetery", "unassigned"
KINDS = (CREMATION, CEMETERY)
GROUPS = (*KINDS, OUTSIDE)
INVENTORIES = {CREMATION: paths.ENDS[:3], CEMETERY: paths.ENDS[3:]}
SCALE = 1_000_000
METHOD = dict(schema=1, status="ModelledUncalibrated",
              basis="One synthetic arrival per annual Census resident death estimate. These are neither "
                    "occurrences nor bookings. Each draw retains its date and service across shocks.",
              mix="Adjust the historical state rate by a signed shift per 1,000, clipping to [0, 1,000]. "
                  "Send the chosen fraction of the remainder to a cemetery. Keep all others unassigned. "
                  "Round cumulative counts with one seeded phase per county. Shuffle labels within county "
                  "before splitting between population centers. No inferred individual preferences.",
              scope="One modeled funeral appointment and one matching endpoint per covered draw. "
                    "The shared funeral allowance uses both intact loads and a single daily reserve. "
                    "Only released appointments in the selected pool become available for reassignment.",
              comparison="Alone grants each service all eligible first appointments, counting shared room twice. "
                         "Switching shares room but permits a different service after the first stop. Both are "
                         "upper bounds. Reserved splits room by demand pressure before matching each service.",
              solution="Keep service type fixed. The lower bound is a checked whole schedule. The upper bound "
                       "also uses a checked price cover when present. Only equality establishes a maximum here. "
                       "The service and area counts describe one allocation. Neither delay nor distance is "
                       "minimized. The wider window can always reuse the fixed schedule.",
              limits="Historical state mix carried forward as a sensitivity test only. The residual is not "
                     "an observed burial share. No preneed terms, firms, licensed or available places, "
                     "service subtype, actual throughput, operating guidance or market share.")


@dataclass(frozen=True)
class Mix:
    cremation: str = "ov_explicit"
    cemetery: str = "ov_cemetery"
    shift: int = 0
    remainder: int = 1000

    def __post_init__(self):
        require(self.cremation in INVENTORIES[CREMATION] and self.cemetery in INVENTORIES[CEMETERY],
                "choose one cremation and one cemetery inventory")
        require(type(self.shift) is int and -1000 <= self.shift <= 1000
                and type(self.remainder) is int and 0 <= self.remainder <= 1000,
                "invalid mix per thousand")

    def adjusted(self, rate):
        require(type(rate) is int and 0 <= rate <= 1000, "invalid state mix")
        return max(0, min(1000, rate+self.shift))


def prepare(study, rule, plan, mix, other_direct, *, closures=None):
    """Use one road and date trial. A manual loss can affect only the inventory it belongs to."""
    require(rule.end in (mix.cremation, mix.cemetery), "first inventory outside the mix")
    plan.validate(rule, closures is not None)
    contexts = {}
    removed, seen = set(rule.remove), set()
    for name in KINDS:
        end = getattr(mix, name)
        matches = set()
        if removed:
            for rows, mask in ((study.homes, 1 << paths.STARTS.index(rule.start)),
                               (study.ends, 1 << paths.ENDS.index(end))):
                matches.update(r[ID] for r in rows if r[ROLES] & mask and r[ID] in removed)
        seen.update(matches)
        filtered = replace(rule, end=end, remove=tuple(k for k in rule.remove if k in matches))
        dates = plan if matches or rule.drop_county or rule.drop_at else replace(plan, site_window=None)
        source = study if end == rule.end else replace(study, direct=other_direct)
        contexts[name] = timing.prepare(source, filtered, dates, closures=closures)
    require(seen == removed, "removed listing outside both selected inventories")
    left, right = (contexts[k] for k in KINDS)
    require(left.selected[END].isdisjoint(right.selected[END]) and left.selected[HOME] == right.selected[HOME]
            and left.masks[HOME] == right.masks[HOME] and left.incoming == right.incoming,
            "incompatible service roles or incoming journeys")
    return contexts


def _partition(n, rate, remainder, base):
    """Nested thresholds keep the same cremation assignments when only the residual changes."""
    require(type(n) is int and 0 <= n < 2**31, "invalid county volume")
    require(all(type(v) is int and 0 <= v <= 1000 for v in (rate, remainder)), "invalid service fractions")
    phase = (slots._mix(base ^ 0xD15F0517)*SCALE) >> 32
    first = (n*rate*1000+phase)//SCALE
    both = (n*(rate*1000+(1000-rate)*remainder)+phase)//SCALE
    require(0 <= first <= both <= n, "invalid disposition split")
    labels = bytearray(first)+bytearray([1])*(both-first)+bytearray([2])*(n-both)
    # A counter separate from the date stream drives a descending Fisher-Yates shuffle.
    key = slots._mix(base ^ 0xA9D46C35)
    for i in range(n-1, 0, -1):
        j = (slots._mix(key+i)*(i+1)) >> 32
        labels[i], labels[j] = labels[j], labels[i]
    return labels, (first, both-first, n-both)


def _counts():
    return dict(total=0, cremation=0, cemetery=0, unassigned=0)


def _add(row, values):
    row["total"] += sum(values)
    for key, count in zip(GROUPS, values, strict=True):
        row[key] += count


def _cohorts(study, rule, plan, intake, mix, rates):
    """Every ordinal has one date, one group and one center. Center scale cannot change a county stream."""
    index = demo.YEARS.index(rule.year)
    annual = dict(us=_counts(), area=_counts())
    dates = [dict(day=timing.DATES[i], pool=_counts(), area=_counts())
             for i in range(plan.start, plan.start+intake.days)]
    states, labels = {}, {}
    draws = {k: [] for k in KINDS}
    start = plan.start
    for i, county, base, begin, end in slots._allocations(study, rule.year, intake.seed):
        state = site.STATES[county[:2]]
        require(state in rates and study.points[i][0][:2] == county[:2], "missing or mismatched state")
        inside = rule.area in ("US", state, county)
        if county not in labels:
            original = rates[state]
            rate = mix.adjusted(original)
            n = study.deaths[county][index]
            labels[county], values = _partition(n, rate, mix.remainder, base)
            if state not in states:
                states[state] = dict(state=state, historical=original, assumed=rate, counties=0,
                                     annual=_counts(), pool=_counts())
            row = states[state]
            row["counties"] += 1
            _add(row["annual"], values)
            _add(annual["us"], values)
            if inside:
                _add(annual["area"], values)
        stream = labels[county]
        if begin == end:
            continue
        counts, daily = [0, 0, 0], [{}, {}]
        for k in range(begin, end):
            group = stream[k]
            counts[group] += 1
            if not inside and not intake.national:
                continue
            d = (slots._mix(base+k)*DAYS) >> 32
            if start <= d < start+intake.days:
                date = dates[d-start]
                for record in (states[state]["pool"], date["pool"], date["area"] if inside else None):
                    if record is not None:
                        record["total"] += 1
                        record[GROUPS[group]] += 1
                if group < len(KINDS):
                    daily[group][d] = daily[group].get(d, 0)+1
        for g, key in enumerate(KINDS):
            if counts[g]:
                draws[key].append((i, county, counts[g], daily[g]))
    require(set(labels) == set(study.deaths) and
            sum(len(v) for v in labels.values()) == annual["us"]["total"], "annual cohort mismatch")
    totals = {scope: {k: sum(d[scope][k] for d in dates) for k in _counts()} for scope in ("area", "pool")}
    require(all(sum(row["pool"][k] for row in states.values()) == v for k, v in totals["pool"].items()),
            "arrival cohorts differ between dates and states")
    return draws, dict(annual=annual, days=dates, states=[states[s] for s in sorted(states)], **totals)


def _bookings(contexts, intake, mix, rates):
    first = contexts[CREMATION]
    draws, distribution = _cohorts(first.study, first.rule, first.schedule, intake, mix, rates)
    bookings = {}
    for name, ctx in contexts.items():
        book = slots._book(ctx, intake, draws=draws.pop(name))
        for scope in ("us", "area"):
            require(distribution["annual"][scope][name] == book.totals["annual_"+scope],
                    "annual service groups do not balance")
        for a, b in zip(distribution["days"], book.days, strict=True):
            require(a["day"] == b["day"] and all(a[s][name] == b[s]["arrivals"] for s in ("area", "pool")),
                    "daily service groups do not balance")
        bookings[name] = book
    # Build each graph with the SAME first-stop budget. A joint solver must consume it only once.
    # Endpoint allowances remain specific to the two disjoint inventories.
    combined = {}
    for attribute in ("annual", "released"):
        combined[attribute] = sum((getattr(b, attribute)[HOME] for b in bookings.values()), Counter())
        for book in bookings.values():
            getattr(book, attribute)[HOME] = combined[attribute]
    return bookings, distribution


def _timetable(market, paths_used, contexts, books, one, two):
    remaining = {}
    table = defaultdict(lambda: [0, 0])
    use = defaultdict(lambda: [0, 0])
    shared = []
    service = [Counter(), Counter()]
    second = Counter()
    for g, h, j, amount in paths_used:
        i, _, homes = market.groups[g]
        if g not in remaining:
            remaining[g] = list(reversed(market.cohorts[g]))
        ctx = contexts[KINDS[i]]
        d, e = h % DAYS, j % DAYS
        require(h in homes and j in market.onward[i][h] and amount > 0 and
                ctx.appointment(HOME, h//DAYS, d) and ctx.appointment(END, j//DAYS, e),
                "invalid mixed journey")
        use[h][i] += amount
        second[j] += amount
        require(sum(use[h]) <= market.first[h] and second[j] <= market.second[j],
                "duplicate mixed slots")
        while amount:
            require(remaining[g], "insufficient arrivals")
            t, inside, n = remaining[g].pop()
            count = min(amount, n)
            require(t <= d <= t+one and d+ctx.schedule.lag <= e <= d+ctx.schedule.lag+two,
                    "mixed journey outside calendar")
            cell = table[t, d, e, i]
            cell[0] += count
            cell[1] += count*inside
            service[i]["recovered"] += count
            service[i]["area"] += count*inside
            amount -= count
            if count < n:
                remaining[g].append((t, inside, n-count))
    book = books[CREMATION]
    for h, (a, b) in use.items():
        if a and b:
            key, day = divmod(h, DAYS)
            shared.append(dict(day=timing.DATES[day], listing=contexts[CREMATION].study.homes[key][ID],
                               cremation=a, cemetery=b, slots=market.first[h], released=book.released[HOME][key, day]))
    shared.sort(key=lambda v: (-v[CREMATION]-v[CEMETERY], v["day"], v["listing"]))
    timetable = [dict(arrival=timing.DATES[t], first=timing.DATES[d], second=timing.DATES[e],
                      kind=KINDS[i], recovered=v[0], area=v[1]) for (t, d, e, i), v in sorted(table.items())]
    return service, timetable, shared


def _scenario(contexts, books, intake, one, two, optimize, *, fixed=None):
    graphs = [slots._network(contexts[k], books[k], intake, one, two) for k in KINDS]
    market = joint.combine(graphs)
    screen, selected = joint.screen(market)
    feasible, bound = sum(screen["reserved"]), screen["upper"]
    proof = None
    method = "reserved"
    if optimize and market.size <= joint.OPTIMIZE_LIMIT:
        proof = joint.optimize(market)
        value, ceiling = joint.check(market, proof)
        require(feasible <= value <= bound, "joint optimum contradicts separate bounds")
        feasible, bound = value, min(ceiling, bound)
        selected = proof["paths"]
        method = "optimized"
    assignments, timetable, shared = _timetable(market, selected, contexts, books, one, two)
    shared_dates = len(shared)
    # More choices can change the heuristic split. A checked fixed-date schedule
    # is still feasible even when its original demand groups have since split.
    if fixed and fixed["recovered"] > feasible:
        require(proof is None and fixed["recovered"] <= bound, "fixed schedule contradicts joint bounds")
        method, feasible = "fixed", fixed["recovered"]
        assignments = [fixed["services"][k] for k in KINDS]
        timetable, shared, shared_dates = fixed["timetable"], fixed["shared"], fixed["shared_dates"]
    services = {}
    for i, k in enumerate(KINDS):
        graph = graphs[i]
        displaced = books[k].totals["pool"]["displaced"]
        reachable = sum(r["pool"] for r in graph.reachable)
        usable = graph.demand.total()
        actual = assignments[i]["recovered"]
        solo = screen["alone"][i]
        require(0 <= assignments[i]["area"] <= actual <= solo <= usable <= reachable <= displaced,
                "invalid service-specific recovery")
        services[k] = dict(displaced=displaced, reachable=reachable, geographic_loss=displaced-reachable,
                           no_room_path=reachable-usable, contested=usable-actual, alone=solo,
                           reserved=screen["reserved"][i], recovered=actual, area=assignments[i]["area"],
                           lost=displaced-actual)
    require(sum(row["recovered"] for row in timetable) == feasible <= bound, "inconsistent mixed schedule")
    return dict(first_wait=one, second_wait=two, groups=len(market.groups), legs=market.size, method=method,
                first_slots=len(market.first), second_slots=len(market.second),
                services=services, alone=sum(screen["alone"]), switching=screen["switching"],
                reserved=sum(screen["reserved"]), recovered=feasible, upper=bound, gap=bound-feasible,
                area_recovered=sum(v["area"] for v in services.values()),
                shared_dates=shared_dates, shared=shared[:12], timetable=timetable, proof=proof)


def _one(contexts, intake, mix, rates, optimize):
    books, distribution = _bookings(contexts, intake, mix, rates)
    plan = contexts[CREMATION].schedule
    fixed = _scenario(contexts, books, intake, 0, 0, optimize)
    both = (_scenario(contexts, books, intake, plan.first_wait, plan.second_wait, optimize, fixed=fixed)
            if plan.first_wait or plan.second_wait else fixed)
    require(both["recovered"] >= fixed["recovered"], "longer scheduling window excludes the original allocation")
    services = {}
    for k, book in books.items():
        for key in ("pool", "area"):
            row = book.totals[key]
            row["outside"] = row["arrivals"]-row["covered"]
            row["unchanged"] = row["covered"]-row["displaced"]
            require(min(row.values()) >= 0, "mixed bookings do not balance")
        services[k] = dict(totals=book.totals, days=book.days)
    return dict(distribution=distribution, services=services, fixed=fixed, both=both,
                waiting_gain=[max(0, both["recovered"]-fixed["upper"]),
                              both["upper"]-fixed["recovered"] if both is not fixed else 0],
                separate_overcount=[both["alone"]-both["upper"], both["alone"]-both["recovered"]])


def analyze(study, rule, other_direct, plan, intake, mix, source, replays=1, *, closures=None, optimize=True):
    """Run the same cohorts through two service screens, keeping unassigned arrivals in the denominator."""
    require(source == us_disposition.evidence(source["per_thousand"]), "unexpected historical evidence")
    intake.validate(plan, rule, replays)
    contexts = prepare(study, rule, plan, mix, other_direct, closures=closures)
    rates = source["per_thousand"]
    result = _one(contexts, intake, mix, rates, optimize)
    samples = []
    for i in range(replays):
        seed = intake.seed+i
        run = result if i == 0 else _one(contexts, replace(intake, seed=seed), mix, rates, optimize)
        both, fixed = run["both"], run["fixed"]
        samples.append(dict(seed=seed, **run["distribution"]["pool"],
                            displaced=sum(v["displaced"] for v in both["services"].values()),
                            fixed=fixed["recovered"], fixed_upper=fixed["upper"],
                            recovered=both["recovered"], upper=both["upper"], area_recovered=both["area_recovered"]))
    settings = {k: v for k, v in asdict(rule).items() if k != "day"}
    binding = [rule.level, rule.area, rule.start, mix.cremation, mix.cemetery, *rule.limits, rule.cap,
               rule.entry, rule.local, rule.priority, rule.year, sorted(rule.remove), rule.drop_county,
               rule.drop_at, rule.radius_m, rule.stages, [rule.element, rule.threshold] if rule.day else None,
               rule.withhold_unknown, sorted(r["way"] for r in closures.roads) if closures else [],
               plan.arrival, plan.lag, plan.first_wait, plan.second_wait, plan.site_window, plan.road_window,
               plan.weekdays_only, intake.days, intake.seed, intake.growth, intake.reserve, intake.national,
               mix.shift, mix.remainder]
    room = {k: slots.METHOD[k] for k in ("schema", "unit", "distribution", "commitments", "room", "limits")}
    calendar = {k: timing.METHOD[k] for k in ("schema", "dates", "experiment")}
    return dict(**result, binding=binding, settings=dict(settings, weather=bool(rule.day)), schedule=asdict(plan),
                intake=asdict(intake), mix=asdict(mix), source=source, experiment=METHOD,
                road_trials={k: v.road_info for k, v in contexts.items()}, replays=samples,
                optimize=optimize, leg_limit=joint.OPTIMIZE_LIMIT, calendar=calendar, room=room)


def allocation(result):
    """Just the travel rules and independently checkable solutions for the initial seed."""
    return dict(binding=result["binding"], fixed=result["fixed"]["proof"], both=result["both"]["proof"])
