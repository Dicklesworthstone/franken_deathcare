"""Two-stage recovery in resident equivalents. See the assumptions in US_ATLAS.md."""
from collections import Counter
from dataclasses import dataclass, replace

import us_journey_model as model
from us_journey_model import HOME, END, lab, require, site

METHOD = dict(schema=1, unit="2020 resident equivalents",
              capacity="Intact US assignment plus floor(assignment times growth percent / 100) "
                       "plus the chosen reserve at each surviving listing. Reserve intact pairs first.",
              allocation="Displaced residents in the selected area compete first. Split centers allowed. "
                         "All eligible alternatives compete for both remaining allowances.",
              bounds="A feasible integer flow and a cut of equal value certify maximum recovery. "
                     "A focus interval describes different allocations of the same maximum.",
              threshold="First whole percentage from 0 through 500 at the stated reserve that admits every "
                        "displaced resident with a geographic alternative. Null if none in that range.",
              limits="Hypothetical capacity only. No case counts, measured spare space, priority right, "
                     "travel time, referral or operational assignments.")


@dataclass
class Problem:
    demand: Counter
    focus: Counter
    onward: dict
    baseline: dict
    fixed: dict
    totals: Counter


def _problem(study, rule, focus, *, changes=None):
    """Fix all unbroken assignments nationally before scoping the displaced population."""
    first, second, budget = rule.limits
    require(first+second <= budget, "capacity requires a nonbinding combined limit")
    require(rule.day or rule.remove or rule.drop_county or rule.drop_at or changes is not None,
            "choose a disruption")
    require(focus is None or focus in site.US or focus in study.counties, "unknown focus")
    selected, removed, _ = model._scenario(study, rule)
    options, live, airline = model._transfers(study, rule, selected, removed)
    incoming, outgoing = changes if changes is not None else ({}, {})
    revised = options | outgoing
    available = {h for h, row in revised.items() if h not in removed[HOME]
                 and any(j not in removed[END] for j, _ in row)}
    baseline = {HOME: Counter(), END: Counter()}
    fixed = {HOME: Counter(), END: Counter()}
    demand, group = Counter(), Counter()
    totals = Counter(residents=0, covered=0, displaced=0, reachable=0, geographic_loss=0,
                     focus_residents=0, focus_displaced=0, focus_reachable=0)
    for i, county, state in study.scope(replace(rule, area="US")):
        n = study.points[i][1]
        chosen = rule.area in ("US", state, county)
        inside = chosen and focus in (state, county)
        if chosen:
            totals["residents"] += n
            totals["focus_residents"] += n*inside
        entries = list(model._entries(study, rule, selected, i, state, first))
        row, _ = model._evaluate(entries, options, live, removed[HOME], airline, budget, rule.priority)
        if not row.main:
            continue
        totals["covered"] += n*chosen
        h, _, j, _ = row.main
        baseline[HOME][h] += n
        baseline[END][j] += n
        # Preserve the original pair whenever it remains possible. A different
        # pair can be preferred after a detour without displacing this load.
        start = study.entry(i, rule)[0]
        current = incoming.get(start, entries)
        retained = (row.effect == "unchanged" and
                    (start not in incoming or any(k == h for k, _ in current)) and
                    (h not in outgoing or any(k == j for k, _ in outgoing[h])))
        if retained:
            fixed[HOME][h] += n
            fixed[END][j] += n
        elif chosen:
            totals["displaced"] += n
            totals["focus_displaced"] += n*inside
            homes = tuple(sorted(k for k, _ in current if k in available))
            if changes is None:
                require(bool(homes) == bool(row.after) and (not homes or row.after[0] in homes),
                        "missing viable home")
            if not homes:
                totals["geographic_loss"] += n
                continue
            demand[homes] += n
            totals["reachable"] += n
            if inside:
                group[homes] += n
                totals["focus_reachable"] += n
    require(totals["residents"] and (focus is None or totals["focus_residents"]), "empty scope or focus")
    require(demand.total() == totals["reachable"] == totals["displaced"]-totals["geographic_loss"]
            and group.total() == totals["focus_reachable"] and group <= demand
            and baseline[HOME].total() == baseline[END].total() and fixed[HOME].total() == fixed[END].total()
            and fixed[HOME] <= baseline[HOME] and fixed[END] <= baseline[END], "unbalanced capacity inputs")
    relevant = {h for homes in demand for h in homes}
    onward = {h: tuple(j for j, _ in revised[h] if j not in removed[END]) for h in sorted(relevant)}
    return Problem(demand, group, onward, baseline, fixed, totals)


def _solve(demand, onward, homes, ends, *, observe=None):
    """Solve a layered flow with a separate inlet and outlet at every first stop."""
    import numpy as np
    from scipy.sparse import csr_array
    from scipy.sparse.csgraph import breadth_first_order, maximum_flow

    n = demand.total()
    require(0 <= n <= lab.TOTAL and all(k and d > 0 and len(set(k)) == len(k) for k, d in demand.items()),
            "invalid capacity demand")
    require(all(h in homes and h in onward for group in demand for h in group)
            and all(v >= 0 for table in (homes, ends) for v in table.values())
            and all(h in homes and targets and len(set(targets)) == len(targets)
                    and all(j in ends for j in targets) for h, targets in onward.items()),
            "invalid recovery options")
    if not n:
        return dict(recovered=0, min_cut=0, cut=dict(residents=0, funeral_room=0, endpoint_room=0,
                                                    funeral_listings=0, endpoints=0))
    start = 1+len(demand)
    mid = start+len(onward)
    last = mid+len(onward)
    sink = last+len(ends)
    indices = {h: k for k, h in enumerate(onward)}
    exits = {j: last+k for k, j in enumerate(ends)}
    cols, capacity, ptr = [], [], [0]
    # One more than total demand makes structural arcs strictly more expensive
    # than a cut at the source. Zero-room arcs can be absent.
    def link(v, room):
        if room:
            cols.append(v)
            capacity.append(room)

    for i, load in enumerate(demand.values(), 1):
        link(i, load)
    ptr.append(len(cols))
    for group in demand:
        for h in group:
            link(start+indices[h], n+1)
        ptr.append(len(cols))
    for h, k in indices.items():
        link(mid+k, min(homes[h], n))
        ptr.append(len(cols))
    for targets in onward.values():
        for j in targets:
            link(exits[j], n+1)
        ptr.append(len(cols))
    for room in ends.values():
        link(sink, min(room, n))
        ptr.append(len(cols))
    ptr.append(len(cols))  # The sink itself has no outgoing arcs.
    require(len(cols) < 2**31 and len(ptr) == sink+2, "flow matrix too large")
    graph = csr_array(tuple(np.asarray(v, dtype=np.int32) for v in (capacity, cols, ptr)), shape=(sink+1, sink+1))
    graph.sort_indices()
    solution = maximum_flow(graph, 0, sink, method="dinic")
    value, flow = int(solution.flow_value), solution.flow
    balance = np.asarray(flow.sum(axis=1, dtype=np.int64)).ravel()
    residual = graph-flow
    require((flow+flow.T).nnz == 0 and np.all(residual.data >= 0) and balance[0] == value == -balance[-1]
            and not balance[1:-1].any(), "invalid two-stage allocation")
    residual.eliminate_zeros()
    reach = set(breadth_first_order(residual, 0, directed=True, return_predecessors=False).tolist())
    require(sink not in reach and all(i not in reach or all(start+indices[h] in reach for h in group)
                                      for i, group in enumerate(demand, 1))
            and all(mid+indices[h] not in reach or all(exits[j] in reach for j in targets)
                    for h, targets in onward.items()), "invalid residual reachability")
    blocked_homes = [h for h, i in indices.items() if start+i in reach and mid+i not in reach]
    blocked_ends = [j for j, i in exits.items() if i in reach]
    origin_cost = sum(load for i, load in enumerate(demand.values(), 1) if i not in reach)
    first_cost = sum(min(homes[h], n) for h in blocked_homes)
    second_cost = sum(min(ends[j], n) for j in blocked_ends)
    bound = origin_cost+first_cost+second_cost
    require(bound == value <= n, "capacity cut differs from recovery")
    if observe is not None:
        # Net usage of every site, after cancellations along augmenting paths.
        # Callers may audit one optimum without assuming the allocation is unique.
        positive = flow.maximum(0).tocsr()
        positive.eliminate_zeros()
        used = np.asarray(positive.sum(axis=1, dtype=np.int64)).ravel()

        def outgoing(u, base):
            for slot in range(positive.indptr[u], positive.indptr[u+1]):
                yield int(positive.indices[slot])-base, int(positive.data[slot])

        def paths():
            # After the first stop every entrant has the same onward choices.
            # Pair incoming units with actual outgoing flow without solving a new problem.
            first, second = list(indices), list(exits)
            remaining = {h: list(outgoing(mid+i, last)) for h, i in indices.items() if used[mid+i]}
            for i, group in enumerate(demand, 1):
                for u, count in outgoing(i, start):
                    h = first[u]
                    while count:
                        v, available = remaining[h].pop()
                        amount = min(count, available)
                        yield group, h, second[v], amount
                        count -= amount
                        if available > amount:
                            remaining[h].append((v, available-amount))
            require(not any(remaining.values()), "incomplete path decomposition")

        observe({h: int(used[mid+i]) for h, i in indices.items()},
                {j: int(used[i]) for j, i in exits.items()}, blocked_homes, blocked_ends, paths())
    return dict(recovered=value, min_cut=bound,
                cut=dict(residents=origin_cost, funeral_room=first_cost, endpoint_room=second_cost,
                         funeral_listings=len(blocked_homes), endpoints=len(blocked_ends)))


def _allowances(p, pct, reserve, targets):
    def spare(stage, k):
        initial = p.baseline[stage][k]
        return initial-p.fixed[stage][k]+initial*pct//100+reserve

    return {h: spare(HOME, h) for h in p.onward}, {j: spare(END, j) for j in targets}


def _threshold(problem, reserve, scenarios):
    """Room only increases with growth. Verify the first passing percentage and its predecessor."""
    p = problem
    targets = sorted({j for group in p.onward.values() for j in group})
    known = {row["growth_pct"]: {k: row[k] for k in ("recovered", "min_cut", "cut")} for row in scenarios}
    size = p.demand.total()

    def test(pct):
        if pct not in known:
            homes, ends = _allowances(p, pct, reserve, targets)
            known[pct] = _solve(p.demand, p.onward, homes, ends)
        return known[pct]

    lo, hi = -1, 501
    for pct, result in known.items():
        if result["recovered"] < size:
            lo = max(lo, pct)
        else:
            hi = min(hi, pct)
    require(lo < hi, "nonmonotone capacity schedule")
    while lo+1 < hi:
        mid = (lo+hi)//2
        if test(mid)["recovered"] == size:
            hi = mid
        else:
            lo = mid
    require((lo < 0 or test(lo)["recovered"] < size) and (hi > 500 or test(hi)["recovered"] == size),
            "inconsistent growth threshold")
    return dict(growth_pct=hi if hi <= 500 else None, attainable=test(hi) if hi <= 500 else None,
                last_insufficient=dict(growth_pct=lo, shortfall=size-test(lo)["recovered"], **test(lo))
                if lo >= 0 else None)


def _curve(problem, growth, reserve, focus):
    results = []
    p = problem
    targets = sorted({j for group in p.onward.values() for j in group})
    reachable = p.demand.total()
    for pct in sorted(growth):
        homes, ends = _allowances(p, pct, reserve, targets)
        solution = _solve(p.demand, p.onward, homes, ends)
        best = solution["recovered"]
        only_homes = _solve(p.demand, p.onward, homes, dict.fromkeys(ends, reachable))["recovered"]
        only_ends = _solve(p.demand, p.onward, dict.fromkeys(homes, reachable), ends)["recovered"]
        require(best <= min(only_homes, only_ends) <= max(only_homes, only_ends) <= reachable
                and (not results or results[-1]["recovered"] <= best), "invalid two-stage recovery curve")
        if focus is not None:
            # Augment any subset optimum to a total optimum. A simple augmenting
            # path never cancels flow on arcs leaving the source.
            high = _solve(p.focus, p.onward, homes, ends)["recovered"]
            low = best-_solve(p.demand-p.focus, p.onward, homes, ends)["recovered"]
            require(0 <= low <= high <= min(best, p.focus.total()), "inconsistent focus allocation")
            solution["focus_recovered"] = dict(lower=low, upper=high)
        results.append(dict(growth_pct=pct, extra_loss=reachable-best, recovered_if_only_homes_capped=only_homes,
                            recovered_if_only_ends_capped=only_ends, coupling_gap=min(only_homes, only_ends)-best,
                            all_losses=p.totals["displaced"]-best, **solution))
    return results


def analyze(study, rule, growth=(0, 10, 25, 50, 100), reserve=0, focus=None, *, changes=None):
    """Maximum recoverable population for an explicitly hypothetical capacity schedule."""
    require(1 <= len(growth) <= 10 and len(growth) == len(set(growth))
            and all(type(p) is int and 0 <= p <= 500 for p in growth), "invalid growth schedule")
    require(type(reserve) is int and 0 <= reserve <= lab.TOTAL, "invalid extra allowance")
    problem = _problem(study, rule, focus, changes=changes)
    scenarios = _curve(problem, growth, reserve, focus)
    return dict(settings=vars(rule), experiment=METHOD, focus=focus, reserve=reserve, totals=dict(problem.totals),
                networks=dict(groups=len(problem.demand), first_links=sum(map(len, problem.demand)),
                              transfer_links=sum(map(len, problem.onward.values()))),
                scenarios=scenarios, threshold=_threshold(problem, reserve, scenarios))
