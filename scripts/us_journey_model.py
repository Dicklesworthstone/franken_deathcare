"""Exact, bounded two-leg service choices. No dependencies beyond the standard library."""
from bisect import bisect_right
from collections import Counter, defaultdict, deque
from dataclasses import dataclass
from hmac import compare_digest
import math

import us_roads as roads
import us_weather as weather
from us_roads import demo, lab, net, paths, require, site

FIRST, SECOND = 15, 30
MAX_RADIUS = math.ceil(math.pi*net.EARTH_METRES)
ID, NAME, STATE, COUNTY, COORDS, ROLES, LINK, STATIONS = range(8)
HOME, END = ("homes", "ends")
CATEGORIES = ("no_home", "no_end", "over_total", "both_single", "home_single", "end_single", "both_backed")
# The four middle cases identify which substitutions separately exhaust all feasible pairs.
STAGES = ("first_only", "second_only", "either_alone", "joint_only")
GEOGRAPHY = ("outside_direct", *STAGES, "within")
LOSSES = ("already_out", *STAGES, "rerouted", "unchanged")
METRICS = ("residents", "centers", "direct", "covered", "exposed", "bypass", "interstate",
           "affected", "rerouted", "lost", "after", "changed_home", "changed_end",
           "more_travel", "less_travel", "same_travel", "total_saves", "saved_resident_metres",
           "first_resident_metres", "second_resident_metres", "second_crossing")


@dataclass(frozen=True)
class Rule:
    start: str = paths.STARTS[0]
    end: str = paths.ENDS[0]
    level: str = "BG"
    area: str = "US"
    first: float = 10
    second: float = 25
    budget: float = FIRST+SECOND
    cap: int = roads.CAPS[0]
    entry: str = roads.ENTRIES[0]
    local: bool = False
    priority: str = "nearest"
    year: int = 2025
    remove: tuple = ()
    drop_county: str | None = None
    drop_at: str | None = None
    radius_m: int | None = None
    day: str | None = None
    element: str = "TMAX"
    threshold: int = 3
    withhold_unknown: bool = False
    stages: str = "both"

    def __post_init__(self):
        require(self.start in paths.STARTS and self.end in paths.ENDS and self.level in lab.LEVELS,
                "unknown journey inventory or center scale")
        require(self.entry in roads.ENTRIES and type(self.cap) is int and self.cap in roads.CAPS,
                "unknown approach")
        require(self.priority in ("nearest", "total") and isinstance(self.local, bool)
                and type(self.year) is int and self.year in demo.YEARS, "invalid choice or period")
        for miles, bound in ((self.first, FIRST), (self.second, SECOND), (self.budget, FIRST+SECOND)):
            require(type(miles) in (int, float) and 0 < miles <= bound, "outside measured journey limits")
        require(isinstance(self.remove, tuple) and all(isinstance(k, str) and k for k in self.remove)
                and len(self.remove) == len(set(self.remove)), "invalid or repeated removal")
        require(self.stages in ("both", HOME, END) and isinstance(self.withhold_unknown, bool),
                "invalid disruption scope")
        require(self.day is not None or (self.element == "TMAX" and self.threshold == 3
                and not self.withhold_unknown), "weather settings require a date")
        if self.drop_at is not None or self.radius_m is not None:
            require(isinstance(self.drop_at, str) and self.drop_at.strip()
                    and type(self.radius_m) is int and 0 <= self.radius_m <= MAX_RADIUS,
                    "a circular outage needs a listing ID and a whole-metre radius")
        require(self.stages == "both" or self.day is not None or self.drop_county is not None
                or self.drop_at is not None, "stage filter requires a shared disruption")
        if self.day is not None:
            require(type(self.threshold) is int, "invalid weather threshold")
            weather.Experiment(self.day, element=self.element, threshold=self.threshold)

    @property
    def limits(self):
        return tuple(int(m*net.MILE_METRES) for m in (self.first, self.second, self.budget))


@dataclass
class Matrix:
    """Trip costs with no truncation inside the declared radius. Ranks preserve sub-metre ties."""
    ptr: memoryview
    targets: memoryview
    metres: memoryview

    @classmethod
    def read(cls, raw, spec):
        n, m = spec["rows"], spec["pairs"]
        require(type(n) is int and type(m) is int and n > 0 and m >= 0
                and len(raw) == (n+1)*4 + m*6 == spec["bytes"]
                and compare_digest(site.digest(raw), spec["sha256"]), "journey matrix differs")
        buf = memoryview(raw)
        off = 4*(n+1)
        ptr = buf[:off].cast("I")
        require(ptr[0] == 0 and ptr[-1] == m and all(a <= b for a, b in zip(ptr, ptr[1:])),
                "invalid trip offsets")
        return cls(ptr, buf[off:off+m*4].cast("I"), buf[off+m*4:].cast("H"))

    def choices(self, row, limit):
        require(0 <= row < len(self.ptr)-1, "unknown trip row")
        start, end = self.ptr[row:row+2]
        for i in range(start, end):
            m = self.metres[i]
            if m > limit:
                break
            yield self.targets[i], m


@dataclass
class Study:
    homes: list
    ends: list
    points: list
    counties: dict
    deaths: dict
    bridge: dict
    stations: dict
    direct: list
    first: Matrix
    second: Matrix
    offset: int
    links: list
    alternates: dict

    def entry(self, i, rule):
        if rule.entry == roads.ENTRIES[1] and i in self.alternates:
            return self.alternates[i]
        return self.offset+i, self.links[i]

    def scope(self, rule):
        require(rule.area in site.US or rule.area == "US" or rule.area in self.counties, "unknown origin scope")
        for i, (code, _, _, _) in enumerate(self.points):
            county = self.bridge.get(code, code[:5])
            state = site.STATES[code[:2]]
            if rule.area in ("US", state, county):
                yield i, county, state


def _marker(row):
    return dict(id=row[ID], name=row[NAME], state=row[STATE], county=row[COUNTY])


def radius(a, b):
    """Spherical separation, rounded up for an inclusive whole-metre radius."""
    lat, lon = a
    y, x = b
    gap = math.remainder(x-lon, 360)
    if lat == y and (gap == 0 or abs(lat) == 90):
        return 0
    h = (math.sin(math.radians(y-lat)*.5)**2 +
         math.cos(math.radians(lat))*math.cos(math.radians(y))*math.sin(math.radians(gap)*.5)**2)
    return math.ceil(2*net.EARTH_METRES*math.asin(math.sqrt(min(1.0, h))))


def anchor(study, rule):
    """The fixed point remains the same when inventory filters change."""
    if rule.drop_at is None:
        return None
    for rows in (study.homes, study.ends):
        for row in rows:
            if row[ID] == rule.drop_at:
                return row
    raise ValueError("unknown outage location")


def _causes(row, rule, shared, manual, distance, hit):
    """Simultaneous causes can overlap. A stage filter never cancels a manual removal."""
    reasons = ["manual"] if row[ID] in manual else []
    if shared:
        if rule.drop_county is not None and rule.drop_county == row[COUNTY]:
            reasons.append("regional")
        if distance is not None and distance <= rule.radius_m:
            reasons.append("circle")
        if hit:
            reasons.append("weather_loss")
        elif hit is None and rule.withhold_unknown:
            reasons.append("unknown_loss")
    return reasons


def _scenario(study, rule, *, static_only=False):
    """Manual suspensions always apply. Only shared shocks are filtered by stage."""
    require(rule.drop_county is None or rule.drop_county in study.counties, "unknown disrupted county")
    center = anchor(study, rule)
    flags = []
    slot = weather.ELEMENTS.index(rule.element)*2
    if rule.day and not static_only:
        flags = [weather.signal(s[-1], rule) for s in study.stations[rule.element]]
    manual = set(rule.remove)
    selected, removed, report = {}, {}, {}
    matched = set()
    for group, rows, bit in ((HOME, study.homes, 1 << paths.STARTS.index(rule.start)),
                             (END, study.ends, 1 << paths.ENDS.index(rule.end))):
        chosen, off = set(), set()
        summary = Counter(eligible=0, attached=0, triggered=0, clear=0, unknown=0, manual=0, regional=0,
                          circle=0, weather_loss=0, unknown_loss=0, overlap=0, removed=0)
        shared = rule.stages in (group, "both")
        for j, r in enumerate(rows):
            if not r[ROLES] & bit:
                continue
            chosen.add(j)
            summary["eligible"] += 1
            summary["attached"] += roads._attachable(r[LINK], rule.cap)
            distance = radius(center[COORDS], r[COORDS]) if shared and center is not None else None
            hit = False
            if rule.day and not static_only:
                k = r[STATIONS][slot]
                hit = flags[k] if k is not None else None
                summary["unknown" if hit is None else "triggered" if hit else "clear"] += 1
            reasons = _causes(r, rule, shared, manual, distance, hit)
            if reasons:
                off.add(j)
                summary.update(reasons)
                summary["overlap"] += len(reasons) > 1
                if "manual" in reasons:
                    matched.add(r[ID])
        summary["removed"] = len(off)
        selected[group], removed[group], report[group] = chosen, off, dict(summary)
    require(manual == matched, "removed listing not in the selected inventories")
    return selected, removed, report


def _transfers(study, rule, selected, removed):
    """Keep all qualifying transfers for proofs, but use the two minima for national reassignment."""
    _, limit, _ = rule.limits
    options, surviving, airline = {}, {}, {}
    for h in sorted(selected[HOME]):
        home = study.homes[h]
        d = study.direct[h][3 if rule.local else 1]
        if d is not None and d <= limit:
            airline[h] = d
        if not roads._attachable(home[LINK], rule.cap):
            continue
        choices = [(j, m) for j, m in study.second.choices(h, limit)
                   if j in selected[END] and roads._attachable(study.ends[j][LINK], rule.cap)
                   and (not rule.local or home[STATE] == study.ends[j][STATE])]
        if choices:
            options[h] = choices
            retained = next((x for x in choices if x[0] not in removed[END]), None)
            if retained is not None:
                surviving[h] = retained
            require(h in airline and airline[h] <= choices[0][1], "shorter than direct transfer")
    return options, surviving, airline


def _xyz(coords):
    lat, lon = map(math.radians, coords)
    c = math.cos(lat)
    return c*math.cos(lon), c*math.sin(lon), math.sin(lat)


class Direct:
    """Radius search in unit-sphere cells. A chord never exceeds the corresponding arc."""

    def __init__(self, homes, airline, options, first, local):
        self.cell = (first+1)/net.EARTH_METRES
        self.by_cell = defaultdict(list)
        self.first = first
        self.local = local
        for h, d in airline.items():
            p = _xyz(homes[h][COORDS])
            self.by_cell[self._key(p)].append((homes[h][STATE], p, d, options[h][0][1] if h in options else None))

    def _key(self, xyz):
        return tuple(math.floor(q/self.cell) for q in xyz)

    def test(self, coords, state, budget):
        """Feasibility with direct first legs. Return direct/direct and direct/road."""
        p = _xyz(coords)
        a, b, c = self._key(p)
        possible = False
        for x in (a-1, a, a+1):
            for y in (b-1, b, b+1):
                for z in (c-1, c, c+1):
                    for area, q, air, road in self.by_cell.get((x, y, z), ()):
                        if self.local and area != state:
                            continue
                        chord = math.dist(p, q)
                        if chord > self.cell:
                            continue
                        m = round(2*net.EARTH_METRES*math.asin(chord/2))
                        if m <= self.first and m+air <= budget:
                            possible = True
                            if road is not None and m+road <= budget:
                                return True, True
        return possible, False


def _stage(with_homes, with_ends):
    """Classify a failure by testing the first change alone and the second change alone."""
    if with_homes:
        return "joint_only" if with_ends else "second_only"
    return "first_only" if with_ends else "either_alone"


def _shorter(choice, candidate):
    # Inputs are in exact first-leg rank order. Retain that order on an equal rounded sum.
    return choice is None or candidate[1]+candidate[3] < choice[1]+choice[3]


@dataclass
class Result:
    main: tuple | None = None
    after: tuple | None = None
    closest: tuple | None = None
    shortest: tuple | None = None
    first: tuple | None = None
    category: str = "no_home"
    effect: str = "already_out"
    geographic: str = "outside_direct"
    viable: int = 0
    first_count: int = 0


def _evaluate(entries, options, live, disabled, airline, budget, priority):
    """One pass over homes. A transfer above the residual budget rules out all later transfers."""
    row = Result()
    last = None
    multiple = home_ok = end_ok = road_air = False
    for h, a in entries:
        row.first_count += 1
        if row.closest is None:
            row.closest = (h, a)
            row.category = "no_end"
        if h in airline and a+airline[h] <= budget:
            road_air = True
        if h not in options:
            continue
        pairs = options[h]
        j, b = pairs[0]
        if a+b > budget:
            if row.main is None:
                row.category = "over_total"
            continue
        row.viable += 1
        candidate = (h, a, j, b)
        if row.first is None:
            row.first = candidate
        if _shorter(row.shortest, candidate):
            row.shortest = candidate
        row.main = row.shortest if priority == "total" else row.first
        if (last is not None and last != j) or (len(pairs) > 1 and a+pairs[1][1] <= budget):
            multiple = True
        last = j
        home_ok |= h not in disabled
        if h in live and a+live[h][1] <= budget:
            end_ok = True
            if h not in disabled:
                fallback = (h, a, *live[h])
                if row.after is None or priority == "total" and _shorter(row.after, fallback):
                    row.after = fallback
    if row.main is not None:
        row.category = CATEGORIES[3+2*int(row.viable > 1)+int(multiple)]
        row.geographic = "within"
        row.effect = (_stage(home_ok, end_ok) if row.after is None else
                      "unchanged" if row.after == row.main else "rerouted")
    return row, road_air


def independent_pairs(neighbors):
    """Maximum marker-disjoint journeys and a matching minimum set of removals.

    Augment one path at a time, then follow alternating edges from all
    unmatched providers. The dual cover consists of unreachable providers
    and reachable endpoints. We check both certificates before reporting.
    """
    left, right = {}, {}

    def search(starts):
        queue = deque(starts)
        seen = set(queue)
        parent = {}
        while queue:
            h = queue.popleft()
            for j in neighbors[h]:
                if left.get(h) == j or j in parent:
                    continue
                parent[j] = h
                if j not in right:
                    return j, seen, parent
                if right[j] not in seen:
                    seen.add(right[j])
                    queue.append(right[j])
        return None, seen, parent

    for h in neighbors:
        end, _, parent = search([h])
        while end is not None:
            u = parent[end]
            old = left.get(u)
            left[u], right[end] = end, u
            end = old
    free, seen, reachable = search(h for h in neighbors if h not in left)
    homes = [h for h in neighbors if h not in seen]
    require(free is None and len(homes)+len(reachable) == len(left) == len(right)
            and all(right[j] == h and j in neighbors[h] for h, j in left.items())
            and all(j in reachable for h in seen for j in neighbors[h]), "inconsistent journey cut")
    return list(left.items()), homes, list(reachable)


def _path(study, p):
    if p is None:
        return None
    h, a, j, b = p
    return dict(home=study.homes[h][ID], end=study.ends[j][ID], first_m=a, second_m=b, total_m=a+b)


def _routes(study, entries, options, rule, removed):
    """Full alternatives at one center including the binding budget and explicit losses."""
    _, _, budget = rule.limits
    offers, neighbors = {}, {}
    choices = []
    by_home = []
    for h, a in entries:
        if h in removed[HOME]:
            continue
        viable = {}
        for j, b in options.get(h, ()):
            if a+b > budget:
                break
            if j not in removed[END]:
                viable[j] = b
        if viable:
            neighbors[h] = viable
            offers[h] = a
            first = next(iter(viable))
            by_home.append((h, a, first, viable[first]))
            # Only the first two per provider can win, including after any one endpoint loss.
            choices.extend((h, a, j, viable[j]) for j in list(viable)[:2])
    if rule.priority == "total":
        choices.sort(key=lambda p: p[1]+p[3])
    matching, cut_h, cut_e = independent_pairs(neighbors)
    best = choices[0] if choices else None
    other_h = next((p for p in choices if p[0] != best[0]), None)
    other_e = next((p for p in choices if p[2] != best[2]), None)
    require((not best and not matching) or best and
            (len(matching) >= 2) == bool(other_h and other_e), "substitute paths disagree with cut")
    frontier = []
    for p in by_home:
        if not frontier or p[3] < frontier[-1][3]:
            if frontier and p[1] == frontier[-1][1]:
                frontier.pop()
            frontier.append(p)
    info = dict(homes=len(neighbors), ends=len({j for row in neighbors.values() for j in row}),
                journeys=sum(map(len, neighbors.values())), independent=len(matching),
                selected=_path(study, best), replace_home=_path(study, other_h), replace_end=_path(study, other_e),
                disjoint=[_path(study, (h, offers[h], j, neighbors[h][j])) for h, j in matching],
                minimum_cut=[study.homes[h][ID] for h in cut_h]+[study.ends[j][ID] for j in cut_e],
                distance_frontier=[_path(study, p) for p in frontier])
    return info, best


def _site_evidence(study, row, rule, role, center, removed):
    marker = _marker(row)
    marker.update(coordinates=row[COORDS], approach=roads._connector(row[LINK]), removed=removed)
    if center is not None:
        marker["circle_distance_m"] = radius(center[COORDS], row[COORDS])
    hit = False
    if rule.day:
        hit = None
        slot = weather.ELEMENTS.index(rule.element)*2
        k, distance = row[STATIONS][slot:slot+2]
        marker["station"] = None
        if k is not None:
            code, name, state, _, _, _, _, values = study.stations[rule.element][k]
            i = weather.DATES.index(rule.day)
            n = 1 if rule.element == "SNWD" else rule.threshold
            start = max(0, i+1-n)
            hit = weather.signal(values, rule)
            marker["station"] = dict(code=code, name=name, state=state, distance_m=distance,
                                     from_date=weather.DATES[start], values=values[start:i+1],
                                     units="mm or trace" if rule.element == "SNWD" else "tenths of a degree C",
                                     triggered=hit)
    marker["suspended_by"] = _causes(row, rule, rule.stages in ("both", role), rule.remove,
                                      marker.get("circle_distance_m"), hit)
    require(bool(marker["suspended_by"]) == removed, "listing loss evidence differs")
    return marker


def _interruptions(study, rule, removed, entries, options):
    """Break down the actual pairs lost. Identify a surviving pair under each isolated shock."""
    counts = Counter(home=0, end=0, both=0, neither=0)
    first_only = last_only = None
    budget = rule.limits[2]
    for h, a in entries:
        home_closed = h in removed[HOME]
        for j, b in options.get(h, ()):
            if a+b > budget:
                break
            end_closed = j in removed[END]
            counts[("neither", "end", "home", "both")[2*home_closed+end_closed]] += 1
            p = h, a, j, b
            if not home_closed and (first_only is None or rule.priority == "total" and _shorter(first_only, p)):
                first_only = p
            if not end_closed and (last_only is None or rule.priority == "total" and _shorter(last_only, p)):
                last_only = p

    return dict(pairs=dict(counts), suspend_homes_only=_path(study, first_only),
                suspend_ends_only=_path(study, last_only))


def _detail(study, i, county, row, rule, removed, entries, options):
    intact, main = _routes(study, entries, options, rule, {HOME: set(), END: set()})
    after, fallback = _routes(study, entries, options, rule, removed)
    losses = _interruptions(study, rule, removed, entries, options)
    require(sum(losses["pairs"].values()) == intact["journeys"] and losses["pairs"]["neither"] == after["journeys"],
            "pair losses do not reconcile")
    require((main, fallback) == (row.main, row.after) and row.viable == intact["homes"],
            "national and center choices differ")
    code, n, lat, lon = study.points[i]
    closest = None
    if row.closest:
        closest = dict(id=study.homes[row.closest[0]][ID], metres=row.closest[1])
    records = {}
    center = anchor(study, rule)
    for pair in (main, fallback):
        if pair:
            for key, group, sites in ((pair[0], HOME, study.homes), (pair[2], END, study.ends)):
                records[sites[key][ID]] = _site_evidence(study, sites[key], rule, group, center, key in removed[group])
    return dict(code=code, county=county, residents=n, coordinates=[lat, lon], category=row.category,
                approach=roads._connector(study.entry(i, rule)[1]), geographic=row.geographic, effect=row.effect,
                reachable_homes=row.first_count, closest=closest, intact=intact, after=after,
                interruptions=losses, markers=records)


def _summary():
    return dict(totals=dict.fromkeys(METRICS, 0), classes=dict.fromkeys(CATEGORIES, 0),
                geography=dict.fromkeys(GEOGRAPHY, 0), disruption=dict.fromkeys(LOSSES, 0))


def _add(summary, row, n, state, study):
    summary["classes"][row.category] += n
    summary["geography"][row.geographic] += n
    summary["disruption"][row.effect] += n
    t = summary["totals"]
    t["residents"] += n
    t["centers"] += 1
    if row.geographic != "outside_direct":
        t["direct"] += n
    if row.main is None:
        return
    h, a, j, b = row.main
    t["covered"] += n
    t["exposed"] += n*(row.category != "both_backed")
    t["bypass"] += n*(row.closest[0] != h)
    t["interstate"] += n*(study.homes[h][STATE] != state or study.ends[j][STATE] != state)
    t["second_crossing"] += n*(study.homes[h][STATE] != study.ends[j][STATE])
    t["first_resident_metres"] += a*n
    t["second_resident_metres"] += b*n
    saved = row.first[1]+row.first[3]-row.shortest[1]-row.shortest[3]
    t["total_saves"] += n*(saved > 0)
    t["saved_resident_metres"] += n*saved
    if row.after != row.main:
        t["affected"] += n
    if row.after is None:
        t["lost"] += n
        return
    t["after"] += n
    if row.after != row.main:
        u, x, v, y = row.after
        t["rerouted"] += n
        t["changed_home"] += n*(h != u)
        t["changed_end"] += n*(j != v)
        delta = x+y-a-b
        t["more_travel" if delta > 0 else "less_travel" if delta < 0 else "same_travel"] += n


def _balance(summary):
    t, lost = summary["totals"], summary["disruption"]
    require(all(sum(summary[k].values()) == t["residents"] for k in ("classes", "geography", "disruption"))
            and t["direct"] == t["residents"]-summary["geography"]["outside_direct"]
            and t["covered"] == summary["geography"]["within"] == t["after"]+t["lost"]
            and t["exposed"]+summary["classes"]["both_backed"] == t["covered"]
            and t["affected"] == t["lost"]+t["rerouted"]
            and t["lost"] == sum(lost[key] for key in STAGES)
            and t["rerouted"] == t["more_travel"]+t["less_travel"]+t["same_travel"]
            and t["covered"]+lost["already_out"] == t["residents"], "journey accounts differ")


def _ranks(markers, before, after, critical):
    used = before.keys() | after.keys()
    def result(k):
        return dict(_marker(markers[k]), assigned=before[k], after=after[k], change=after[k]-before[k],
                    sole=critical[k])
    order = sorted(used, key=lambda k: (-critical[k], -before[k], k))
    increased = sorted((k for k in used if after[k] > before[k]), key=lambda k: (before[k]-after[k], k))
    return dict(used_before=len(before), used_after=len(after), critical=[result(k) for k in order[:30]],
                gains=[result(k) for k in increased[:30]])


def _entries(study, rule, selected, i, state, first):
    index, link = study.entry(i, rule)
    if roads._attachable(link, rule.cap):
        for h, d in study.first.choices(index, first):
            r = study.homes[h]
            if h in selected[HOME] and roads._attachable(r[LINK], rule.cap) and (not rule.local or r[STATE] == state):
                yield h, d


def analyze(study, rule, origin=None):
    selected, removed, inventory = _scenario(study, rule)
    options, live, airline = _transfers(study, rule, selected, removed)
    first, _, budget = rule.limits
    direct = Direct(study.homes, airline, options, first, rule.local)
    regions = defaultdict(_summary)
    stats = _summary()
    samples = {}
    detail = None
    assigned, received, sole = ([Counter(), Counter()] for _ in range(3))
    for i, county, state in study.scope(rule):
        code, n, lat, lon = study.points[i]
        entries = list(_entries(study, rule, selected, i, state, first))
        row, road_air = _evaluate(entries, options, live, removed[HOME], airline, budget, rule.priority)
        if row.main:
            h, _, j, _ = row.main
            assigned[0][h] += n
            assigned[1][j] += n
            if row.viable == 1:
                sole[0][h] += n
            if row.category in ("both_single", "end_single"):
                sole[1][j] += n
            require((row.main != row.after) == (h in removed[HOME] or j in removed[END]),
                    "unaffected journey changed")
            if row.after:
                received[0][row.after[0]] += n
                received[1][row.after[2]] += n
        else:
            air_air, air_road = direct.test((lat, lon), state, budget)
            require(air_air or not (road_air or air_road), "routed leg improved reach")
            if air_air:
                row.geographic = _stage(road_air, air_road)
        _add(regions[county], row, n, state, study)
        for key, value in (("classes", row.category), ("geography", row.geographic), ("disruption", row.effect)):
            top = samples.setdefault(key, {})
            if value not in top or n > top[value]["residents"]:
                top[value] = dict(code=code, residents=n, county=county)
        if origin == code:
            detail = _detail(study, i, county, row, rule, removed, entries, options)
    require(regions and (origin is None or detail is not None), "unknown center or outside scope")
    for account in regions.values():
        _balance(account)
        for group, fields in stats.items():
            for key in fields:
                fields[key] += account[group][key]
    _balance(stats)
    t = stats["totals"]
    require(assigned[0].total() == assigned[1].total() == t["covered"]
            and received[0].total() == received[1].total() == t["after"]
            and sole[0].total()+sole[1].total() == t["exposed"]+stats["classes"]["both_single"],
            "marker exposure differs")
    deaths = {k: study.deaths[k][demo.YEARS.index(rule.year)] for k in regions}
    weights = {k: acc["totals"]["residents"] for k, acc in regions.items()}
    exposure = {key: demo._exposure({k: acc["totals"][key] for k, acc in regions.items()}, weights, deaths)
                for key in ("covered", "exposed", "lost", "after")}
    for i, (name, rows) in enumerate(((HOME, study.homes), (END, study.ends))):
        stats[name] = _ranks(rows, assigned[i], received[i], sole[i])
    return dict(stats, settings=vars(rule), inventory=inventory, examples=samples, counties=dict(regions),
                resident_death_weights=exposure, origin=detail)


DAYS = len(weather.DATES)
YEAR_MASK = (1 << DAYS)-1


def _station_masks(values, rule):
    """Return days without a measured trigger, and the subset with a known negative."""
    require(len(values) == DAYS, "incomplete station calendar")
    available = known = 0
    n = rule.threshold
    for i, v in enumerate(values):
        if rule.element == "SNWD":
            clear = v is not None and (v == "T" or v < n)
            triggered = v is not None and not clear
        else:
            window = values[max(0, i+1-n):i+1]
            clear = any(x is not None and x > 0 for x in window)
            triggered = not clear and len(window) == n and None not in window
        if not triggered:
            available |= 1 << i
        if clear:
            known |= 1 << i
    return available, known


def _availability(study, rule, selected, static):
    series = study.stations[rule.element]
    slot = weather.ELEMENTS.index(rule.element)*2
    station = {None: (YEAR_MASK, 0)}
    result = {}
    for stage, sites in ((HOME, study.homes), (END, study.ends)):
        records = {}
        shared = rule.stages in ("both", stage)
        for k in selected[stage]:
            r = sites[k]
            if k in static[stage]:
                records[k] = (0, 0)
            elif not shared:
                records[k] = (YEAR_MASK, YEAR_MASK)
            else:
                key = r[STATIONS][slot]
                if key not in station:
                    station[key] = _station_masks(series[key][-1], rule)
                records[k] = station[key]
        result[stage] = records
    return result


def _prefix(choices, flags):
    """Store only distances where adding a destination restores at least one day."""
    costs, days = [], []
    open_days = certain = 0
    for j, d in choices:
        a, b = flags[j]
        if not costs or a & ~open_days or b & ~certain:
            open_days |= a
            certain |= b
            costs.append(d)
            days.append((open_days, certain))
            if certain == YEAR_MASK:
                break
    return costs, days


def _year(entries, options, prefix, availability, budget, priority):
    """Union feasible journeys per day, preserving the correlation between the two stages."""
    chosen = None
    home_alive = end_alive = both = measured = 0
    for h, a in entries:
        if h not in options:
            continue
        j, b = options[h][0]
        if a+b > budget:
            continue
        candidate = h, a, j, b
        if chosen is None or priority == "total" and _shorter(chosen, candidate):
            chosen = candidate
        if measured == YEAR_MASK:
            continue
        costs, days = prefix[h]
        idx = bisect_right(costs, budget-a)-1
        require(idx >= 0, "missing eligible transfer")
        x, y = availability[HOME][h]
        u, v = days[idx]
        home_alive |= x
        end_alive |= u
        both |= x & u
        measured |= y & v
        if measured == YEAR_MASK and priority == "nearest":
            break
    if chosen is None:
        return None
    primary = availability[HOME][chosen[0]][0] & availability[END][chosen[2]][0]
    require((measured | primary) & ~both == 0 and both & ~(home_alive & end_alive) == 0, "invalid weather union")
    return (YEAR_MASK ^ both, YEAR_MASK ^ measured, both & ~primary, end_alive & ~home_alive,
            home_alive & ~end_alive, YEAR_MASK ^ (home_alive | end_alive), home_alive & end_alive & ~both)


def _daily(counts):
    totals = [0]*DAYS
    for mask, n in counts.items():
        while mask:
            bit = mask & -mask
            totals[bit.bit_length()-1] += n
            mask ^= bit
    return totals


def calendar(study, rule):
    """All days of 2025. Unknown observations are tested on and off for the same journeys."""
    require(rule.day is not None and not rule.withhold_unknown, "calendar reports both unknown policies")
    selected, static, _ = _scenario(study, rule, static_only=True)
    options, _, _ = _transfers(study, rule, selected, static)
    availability = _availability(study, rule, selected, static)
    prefix = {h: _prefix(rows, availability[END]) for h, rows in options.items()}
    first, _, budget = rule.limits
    metrics = ("lost", "lost_including_unknown", "rerouted", *STAGES)
    values = {k: Counter() for k in metrics}
    county_stats = defaultdict(lambda: Counter(residents=0, covered=0, ever_lost=0, resident_days=0,
                                               ever_including_unknown=0, days_including_unknown=0))
    for i, county, state in study.scope(rule):
        n = study.points[i][1]
        county_stats[county]["residents"] += n
        entries = _entries(study, rule, selected, i, state, first)
        flags = _year(entries, options, prefix, availability, budget, rule.priority)
        if flags is None:
            continue
        county_stats[county].update(covered=n, ever_lost=n*bool(flags[0]), resident_days=n*flags[0].bit_count(),
                                    ever_including_unknown=n*bool(flags[1]),
                                    days_including_unknown=n*flags[1].bit_count())
        for key, mask in zip(metrics, flags, strict=True):
            values[key][mask] += n
    require(county_stats, "empty calendar scope")
    totals = Counter()
    for counts in county_stats.values():
        totals.update(counts)
    daily = {k: _daily(v) for k, v in values.items()}
    rows = [dict(day=day, **{k: series[i] for k, series in daily.items()}) for i, day in enumerate(weather.DATES)]
    require(all(sum(d[k] for k in STAGES) == d["lost"] <= d["lost_including_unknown"] <= totals["covered"]
                and d["lost"]+d["rerouted"] <= totals["covered"] for d in rows)
            and sum(daily["lost"]) == totals["resident_days"]
            and sum(daily["lost_including_unknown"]) == totals["days_including_unknown"],
            "year and day totals differ")
    settings = {k: v for k, v in vars(rule).items() if k not in ("day", "withhold_unknown")}
    return dict(settings=settings, totals=dict(totals), counties=dict(county_stats), days=rows,
                peak={key: max(rows, key=lambda r: r[key])["day"] for key in metrics},
                period=[weather.DATES[0], weather.DATES[-1]])
