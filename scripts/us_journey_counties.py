"""Every single service-county loss, including spillovers to other origin counties."""
from collections import Counter, defaultdict
from dataclasses import dataclass

import us_journey_model as model
from us_journey_model import COUNTY, END, HOME, STAGES, require

RESIDENCE = ("residents", "centers", "covered", "single_listing", "vulnerable", "additional",
             "two_counties", "outside", "other_state", "joint_only")
SHOCK = ("affected", "rerouted", "lost", "additional", "outside", "other_state", *STAGES)
METHOD = dict(schema=1,
              experiment="After the current listing suspensions, remove one more county at both stages. "
                         "Hold roads, limits, screens, priority and residence scope fixed. No capacity limit.",
              residence="Each resident counts at most once per metric. Additional counts losses where every "
                        "individual listing has a replacement. Two counties means either separate shock suffices.",
              shocks="Each service county is a separate experiment. A flow records residents of one origin county "
                     "whose chosen journey uses the service county. Omitted flows are zero.",
              outside="Lost residents with a different county of residence from the service county. Other state "
                      "is a subset of outside. Boundaries refer to listing and center assignments, not road paths.",
              limits="County borders are administrative. No common owner, disaster footprint, probability, "
                     "operating status or service commitment is inferred.")


@dataclass(frozen=True)
class Transfer:
    best: tuple
    next_cost: int | None
    different_county: tuple | None


def _summaries(study, options, removed):
    """One alternate by ID and one by county suffice for every residual distance budget."""
    result = {}
    for h, choices in options.items():
        if h in removed[HOME]:
            continue
        viable = ((j, b) for j, b in choices if j not in removed[END])
        best = next(viable, None)
        if best is None:
            continue
        county = study.ends[best[0]][COUNTY]
        second = other = None
        for j, cost in viable:
            if second is None:
                second = cost
            if study.ends[j][COUNTY] != county:
                other = (j, cost)
                break
        result[h] = Transfer(best, second, other)
    return result


def _prefer(prev, pair, total):
    return pair if prev is None or (total and pair[1]+pair[3] < prev[1]+prev[3]) else prev


def _center(study, entries, transfers, budget, total):
    """Check only counties of the chosen pair. Every other shock leaves that pair intact."""
    viable = []
    choice = None
    multiple = False
    for h, a in entries:
        offer = transfers.get(h)
        if offer is None:
            continue
        j, b = offer.best
        if a+b > budget:
            continue
        if ((choice and choice[2] != j) or (offer.next_cost is not None and a+offer.next_cost <= budget)):
            multiple = True
        pair = (h, a, j, b)
        viable.append(pair)
        choice = _prefer(choice, pair, total)
    if choice is None:
        return None, False, {}
    single = len(viable) == 1 or not multiple
    outcomes = {}
    for county in sorted({study.homes[choice[0]][COUNTY], study.ends[choice[2]][COUNTY]}):
        home_only = end_only = both = None
        for pair in viable:
            h, a, j, b = pair
            allowed = study.homes[h][COUNTY] != county
            if allowed:
                home_only = _prefer(home_only, pair, total)
            if study.ends[j][COUNTY] == county:
                replacement = transfers[h].different_county
                if replacement is None or a+replacement[1] > budget:
                    continue
                pair = (h, a, *replacement)
            end_only = _prefer(end_only, pair, total)
            if allowed:
                both = _prefer(both, pair, total)
                if not total:
                    break
        status = "rerouted" if both else model._stage(home_only, end_only)
        outcomes[county] = (status, home_only, end_only, both)
    require(not single or any(v[3] is None for v in outcomes.values()), "single loss must imply a county loss")
    return choice, single, outcomes


def _zero(keys):
    return Counter(dict.fromkeys(keys, 0))


def _accumulate(row, n, origin, county, status, single):
    row["affected"] += n
    if status == "rerouted":
        row["rerouted"] += n
    else:
        row["lost"] += n
        row[status] += n
        row["outside"] += n*(origin != county)
        row["other_state"] += n*(origin[:2] != county[:2])
        row["additional"] += n*(not single)


def _check(sites, links, total):
    for row in sites.values():
        require(row["affected"] == row["rerouted"] + row["lost"]
                and row["lost"] == sum(row[k] for k in STAGES)
                and row["other_state"] <= row["outside"] <= row["lost"] <= total["covered"]
                and row["joint_only"] <= row["additional"] <= row["lost"], "service losses differ")
    for k in SHOCK:
        require(sum(row[k] for row in sites.values()) == sum(row[k] for v in links.values() for row in v.values()),
                "residence links differ")
    require(total["two_counties"] <= total["vulnerable"] <= total["covered"] <= total["residents"]
            and total["single_listing"] + total["additional"] == total["vulnerable"]
            and total["other_state"] <= total["outside"] <= total["vulnerable"]
            and total["joint_only"] <= total["additional"]
            and sum(r["lost"] for r in sites.values()) == total["vulnerable"] + total["two_counties"],
            "shared loss accounting differs")


def analyze(study, rule, origin=None):
    """All service counties, unique exposure by residence, sparse flows and one optional exact witness."""
    selected, removed, _ = model._scenario(study, rule)
    options, _, _ = model._transfers(study, rule, selected, removed)
    summaries = _summaries(study, options, removed)
    first, _, budget = rule.limits
    sites = {k: _zero(SHOCK) for k in study.counties}
    residents = defaultdict(lambda: _zero(RESIDENCE))
    links = defaultdict(dict)
    detail = None
    for i, county, state in study.scope(rule):
        code, n = study.points[i][:2]
        entries = model._entries(study, rule, selected, i, state, first)
        chosen, single, results = _center(study, entries, summaries, budget, rule.priority == "total")
        failed = [k for k, v in results.items() if v[3] is None]
        row = residents[county]
        row["residents"] += n
        row["centers"] += 1
        row["covered"] += n*(chosen is not None)
        row["single_listing"] += n*single
        row["vulnerable"] += n*bool(failed)
        row["additional"] += n*(bool(failed) and not single)
        row["two_counties"] += n*(len(failed) == 2)
        row["outside"] += n*any(k != county for k in failed)
        row["other_state"] += n*any(k[:2] != county[:2] for k in failed)
        row["joint_only"] += n*any(r[0] == "joint_only" for r in results.values())
        for k, (status, _, _, _) in results.items():
            if county not in links[k]:
                links[k][county] = _zero(SHOCK)
            flow = links[k][county]
            _accumulate(sites[k], n, county, k, status, single)
            _accumulate(flow, n, county, k, status, single)
            rank = (0 if status == "joint_only" else 1 if status != "rerouted" and not single
                    else 2 if status != "rerouted" else 3)
            witness = (rank, -n, code)
            if "example" not in flow or witness < flow["example"]:
                flow["example"] = witness
        if code == origin:
            detail = dict(code=code, residents=n, county=county, chosen=model._path(study, chosen),
                          single_listing=single, failures=failed, scenarios={
                              k: dict(effect=status, remove_homes=model._path(study, h),
                                      remove_ends=model._path(study, e), remove_both=model._path(study, b))
                              for k, (status, h, e, b) in results.items()})
    require(residents and (origin is None or detail is not None), "unknown center or outside scope")
    totals = {k: sum(row[k] for row in residents.values()) for k in RESIDENCE}
    _check(sites, links, totals)
    for flows in links.values():
        for row in flows.values():
            row["example"] = row["example"][2]
    return dict(experiment=METHOD, settings=vars(rule), totals=totals, counties=dict(residents),
                service_counties=sites, flows=dict(links), origin=detail)
