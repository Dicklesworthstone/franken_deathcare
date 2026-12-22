"""Population impact of OSM way exclusions, at both journey stages, with and without listing losses."""
from bisect import bisect_right
from collections import Counter, defaultdict
from dataclasses import dataclass, replace

import us_journey_model as model
from us_journey_model import END, HOME, demo, require
from us_journey_ways import Closures

CASES = ("intact", "listings", "roads", "combined")
INTERACTION = ("listings_only", "roads_only", "either_alone", "joint_only")
ROAD_STAGE = ("first_only", "second_only", "either_leg", "both_legs")
STAT = ("centers", "residents", *CASES, *(k+"_pairs" for k in CASES),
        *(k+"_single" for k in CASES), *INTERACTION, *ROAD_STAGE,
        "lost", "switched", "detour", "unchanged", "fewer", "newly_exposed", "one_left",
        "longer", "shorter", "equal", "extra_resident_m", "saved_resident_m")
METHOD = dict(schema=1,
              experiment="Exclude all mapped directed arcs of the selected ways, including disconnected parts. "
                         "Retain original approaches, entry choices and all bounds. Only roads can change path length.",
              comparison="Intact, listing suspensions alone, roads alone, then both. The four causes partition "
                         "intact coverage minus combined coverage. Joint only requires both kinds of disruption.",
              increment="Compare combined with listings alone. Lost means no surviving pair. Fewer counts all "
                        "centers losing pairs, including loss of the last one. Newly exposed still have a pair "
                        "but have lost protection against any single listing loss. One left started with several.",
              units="Resident weights except centers, unweighted counts of qualifying pairs and resident metres. "
                    "Changed means a change in pair count, chosen IDs, rounded leg costs or single-listing reliance "
                    "in either comparison. Equal-length changes of road geometry alone need not appear.",
              dependence="Each listed marker is a separate further loss after the chosen listing suspensions. "
                         "Before and after are the residents who need that marker for every remaining journey. "
                         "Overlap counts those already dependent who lose all service under the road change. "
                         "Joint only counts new dependence on this marker. Rows with no change are omitted. "
                         "Do not add them across roles. Already vulnerable residents can acquire another dependency.",
              limits="Fixed listing locations and attachments, static directed distances, no capacity or time model. "
                     "This does not confirm any observed closure, ability to travel, service or operating status.")


@dataclass(frozen=True)
class Choice:
    pairs: int
    first: int
    selected: tuple | None
    single_end: bool

    @property
    def single(self):
        return self.first == 1 or self.single_end


def _prepare(options, off=None):
    result = {}
    for h, row in options.items():
        if off is not None:
            if h in off[HOME]:
                continue
            row = [(j, b) for j, b in row if j not in off[END]]
        if row:
            result[h] = row, [b for _, b in row]
    return result


def _choose(entries, options, budget, total, record=None):
    """Count complete pairs by sorted prefixes without forming the center × home × end product."""
    choice = None
    pairs = first = 0
    multiple = False
    for h, a in entries:
        if h not in options:
            continue
        row, costs = options[h]
        count = bisect_right(costs, budget-a)
        if not count:
            continue
        j, b = row[0]
        pairs += count
        first += 1
        candidate = h, a, j, b
        if count > 1 or (choice is not None and choice[2] != j):
            multiple = True
        if choice is None or (total and model._shorter(choice, candidate)):
            choice = candidate
        if record is not None:
            record.append((candidate, count))
    return Choice(pairs, first, choice, bool(first and not multiple))


def _consequence(before, after):
    if not before:
        return "already_out"
    if not after:
        return "lost"
    if before[::2] != after[::2]:
        return "switched"
    require(before[1] <= after[1] and before[3] <= after[3], "road exclusion shortened a fixed pair")
    return "detour" if before != after else "unchanged"


def _delta(cases, n, legs):
    """One center contributes at most once to each metric, even under overlapping shocks."""
    base, listings, roads, both = cases
    require(both.pairs <= min(listings.pairs, roads.pairs)
            and max(listings.pairs, roads.pairs) <= base.pairs, "exclusions added pairs")
    out = {"residents": n, "centers": 1}
    for key, result in zip(CASES, cases, strict=True):
        out[key] = n if result.pairs else 0
        out[key+"_pairs"] = result.pairs
        out[key+"_single"] = n if result.single else 0
    if base.pairs and not both.pairs:
        cause = "joint_only" if listings.pairs and roads.pairs else (
            "roads_only" if listings.pairs else "listings_only" if roads.pairs else "either_alone")
        out[cause] = n
    if listings.pairs:
        out[_consequence(listings.selected, both.selected)] = n
        if both.pairs < listings.pairs:
            out["fewer"] = n
        if not both.pairs:
            require(legs in ROAD_STAGE, "missing road leg attribution")
            out[legs] = n
        else:
            if both.single and not listings.single:
                out["newly_exposed"] = n
            if both.pairs == 1 < listings.pairs:
                out["one_left"] = n
            a, b = listings.selected, both.selected
            change = b[1]+b[3]-a[1]-a[3]
            out["longer" if change > 0 else "shorter" if change < 0 else "equal"] = n
            out["extra_resident_m" if change > 0 else "saved_resident_m"] = abs(change)*n
    return out


def _account(t):
    require(t["combined"]+sum(t[k] for k in INTERACTION) == t["intact"] <= t["residents"]
            and all(0 <= t[k+"_single"] <= t[k] for k in CASES)
            and t["combined_single"]-t["newly_exposed"] <= t["listings_single"]
            <= t["combined_single"]-t["newly_exposed"]+t["lost"]
            and t["combined"]+t["listings_only"]+t["joint_only"] == t["roads"]
            and t["combined"]+t["lost"] == t["listings"]
            and sum(t[k] for k in ROAD_STAGE) == t["lost"] == t["roads_only"]+t["joint_only"]
            and t["unchanged"]+t["switched"]+t["detour"] == t["combined"]
            and t["longer"]+t["shorter"]+t["equal"] == t["combined"]
            and max(t["one_left"], t["newly_exposed"]) <= t["fewer"]-t["lost"] <= t["combined"],
            "inconsistent closure accounts")


def _summary(study, choice):
    return dict(pairs=choice.pairs, first_stops=choice.first, single=choice.single, single_end=choice.single_end,
                selected=model._path(study, choice.selected))


def _dependence(counts, prior, current, n):
    """Every surviving pair belonged to the old set. A necessary marker cannot be replaced by another."""
    for group, pos, was, now in ((HOME, 0, prior.first == 1, current.first == 1),
                                 (END, 2, prior.single_end, current.single_end)):
        if was:
            key = prior.selected[pos]
            counts[group][key][0] += n
            if not current.pairs:
                counts[group][key][1] += n
            else:
                require(now and current.selected[pos] == key, "required listing disappeared")
        if now:
            key = current.selected[pos]
            counts[group][key][2] += n
            if not was:
                counts[group][key][3] += n


def _dependencies(study, counts):
    result = {}
    for group, markers in ((HOME, study.homes), (END, study.ends)):
        rows = []
        for k, (before, overlap, after, joint) in counts[group].items():
            require(before-overlap == after-joint >= 0, "inconsistent dependence on a listing")
            if overlap or joint:
                rows.append(dict(model._marker(markers[k]), before=before, overlap=overlap,
                                 after=after, joint_only=joint))
        result[group] = sorted(rows, key=lambda r: (-r["joint_only"], -r["overlap"], r["id"]))
    return result


def _movements(study, movements):
    result = {}
    for group, markers in ((HOME, study.homes), (END, study.ends)):
        rows = []
        for k, (left, arrived, lost) in sorted(movements[group].items()):
            rows.append(dict(model._marker(markers[k]), left=left, arrived=arrived, lost=lost, net=arrived-left))
        result[group] = sorted(rows, key=lambda r: (-r["net"], r["id"]))
    return result


def _patches(study, rule, scope, selected, options, closures):
    """Only the original in-range rows can contribute. A road removal never creates an option."""
    a, b, c = closures.reader.info["meta"]["links"]
    require((a, b, c) == (len(study.first.ptr)-1, len(study.homes), len(study.ends)),
            "road impact attachment dimensions differ")
    first, second, _ = rule.limits
    candidates = {a+h: row for h, row in options.items() if closures.upstream(a+h, second)}
    onward, second_report = closures.remeasure(candidates, a+b, second)
    changed = {h-a: row for h, row in onward.items()}
    incoming = {}
    for i, _, state in scope:
        start, link = study.entry(i, rule)
        if link and closures.upstream(start, first):
            incoming[start] = list(model._entries(study, rule, selected, i, state, first))
    initial, first_report = closures.remeasure(incoming, a, first)
    audit = dict(first=first_report, second=second_report, upstream=len(closures.up), downstream=len(closures.down))
    return initial, changed, audit


def _leg_effect(prior, current, old, new, budget):
    first_ok = any(h in old and a+old[h][1][0] <= budget for h, a in current)
    second_ok = any(h in new and a+new[h][1][0] <= budget for h, a in prior)
    return ROAD_STAGE[model.STAGES.index(model._stage(first_ok, second_ok))]


def recovery(reader, directory, study, rule, avoid, growth, reserve, focus):
    """Preserve every still-viable US incumbent, including those outside the selected area."""
    import us_journey_capacity as allocation
    a, b, budget = rule.limits
    require(a+b <= budget, "capacity requires a nonbinding combined limit")
    national = replace(rule, area="US")
    selected, off, _ = model._scenario(study, national)
    options, _, _ = model._transfers(study, national, selected, off)
    cut = Closures(reader, directory, avoid, max(a, b))
    first, onward, audit = _patches(study, national, study.scope(national), selected, options, cut)
    result = allocation.analyze(study, rule, growth, reserve, focus, changes=(first, onward))
    result.update(exclusions=cut.roads, search=audit,
                  road_experiment="Recompute both legs nationwide before scoping demand. Keep any incumbent pair "
                                  "that still fits, even after a detour or a change in which pair is preferred. "
                                  "The original US assignments determine hypothetical room.")
    return result


def analyze(reader, directory, study, rule, avoid, origin=None):
    """Solve both road states at every selected center. Leave the original matrices untouched."""
    selected, off, inventory = model._scenario(study, rule)
    options, _, _ = model._transfers(study, rule, selected, off)
    first, second, budget = rule.limits
    total = rule.priority == "total"
    scope = list(study.scope(rule))
    require(scope and (origin is None or any(study.points[i][0] == origin for i, _, _ in scope)),
            "unknown center or outside scope")
    closures = Closures(reader, directory, avoid, max(first, second))
    # Occupied room outside the requested area still affects capacity. Match the
    # nationwide remeasurement used by recovery and scope only the resident counts.
    all_origins = scope if rule.area == "US" else study.scope(replace(rule, area="US"))
    initial, changed, audit = _patches(study, rule, all_origins, selected, options, closures)
    disrupted = bool(off[HOME] or off[END])
    old = _prepare(options)
    new = _prepare(options | changed) if changed else old
    before = _prepare(options, off) if disrupted else old
    after = _prepare(options | changed, off) if disrupted else new
    counts = defaultdict(lambda: Counter(dict.fromkeys(STAT, 0)))
    movements = {g: defaultdict(lambda: [0, 0, 0]) for g in (HOME, END)}
    dependencies = {g: defaultdict(lambda: [0, 0, 0, 0]) for g in (HOME, END)}
    impacted = []
    detail = None
    for i, county, state in scope:
        code, n = study.points[i][:2]
        start = study.entry(i, rule)[0]
        entries = list(model._entries(study, rule, selected, i, state, first))
        revised = initial.get(start, entries)
        untouched = start not in initial and not any(h in changed for h, _ in entries)
        base = _choose(entries, old, budget, total)
        listed = _choose(entries, before, budget, total) if disrupted else base
        roads = base if untouched else _choose(revised, new, budget, total)
        both = (listed if untouched else _choose(revised, after, budget, total)) if disrupted else roads
        cases = (base, listed, roads, both)
        leg = _leg_effect(entries, revised, before, after, budget) if listed.pairs and not both.pairs else None
        delta = _delta(cases, n, leg)
        counts[county].update(delta)
        if listed.single or both.single:
            _dependence(dependencies, listed, both, n)
        if base != roads or listed != both or code == origin:
            p, q = listed.selected, both.selected
            outcome = _consequence(p, q)
            for group, pos in ((HOME, 0), (END, 2)):
                if p and (not q or p[pos] != q[pos]):
                    movements[group][p[pos]][0] += n
                    if q:
                        movements[group][q[pos]][1] += n
                    else:
                        movements[group][p[pos]][2] += n
            record = dict(code=code, county=county, residents=n, effect=outcome, road_stage=leg,
                          loss=next((k for k in INTERACTION if k in delta), None),
                          newly_exposed="newly_exposed" in delta,
                          **{name: _summary(study, v) for name, v in zip(CASES, cases, strict=True)})
            if base != roads or listed != both:
                impacted.append(record)
            if code == origin:
                rows = []
                _choose(revised, after, budget, total, rows)
                if total:
                    rows.sort(key=lambda item: item[0][1]+item[0][3])
                proof, best = model._routes(study, revised, options | changed, rule, off)
                require(proof["journeys"] == both.pairs and best == both.selected
                        and (proof["independent"] == 1) == both.single, "closure witness differs")
                detail = dict(record, proof=proof,
                              best_by_first=[dict(model._path(study, pair), choices=num) for pair, num in rows])
    totals = Counter()
    for row in counts.values():
        _account(row)
        totals.update(row)
    _account(totals)
    activity = _movements(study, movements)
    for rows in activity.values():
        require(sum(v["lost"] for v in rows) == -sum(v["net"] for v in rows) == totals["lost"],
                "listing change accounting differs")
    deaths = {k: study.deaths[k][demo.YEARS.index(rule.year)] for k in counts}
    weights = {k: row["residents"] for k, row in counts.items()}
    death_weights = {k: demo._exposure({c: row[k] for c, row in counts.items()}, weights, deaths)
                     for k in ("lost", "joint_only", "switched", "newly_exposed", "combined")}
    return dict(settings=vars(rule), experiment=METHOD, inventory=inventory, exclusions=closures.roads,
                search=audit, totals=dict(totals), counties=dict(counts), changed_centers=impacted,
                movements=activity, dependencies=_dependencies(study, dependencies),
                resident_death_weights=death_weights, origin=detail)
