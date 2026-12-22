"""Joint, type-preserving allocation of dated appointments.

Keep distinct in/out nodes for each (service, home, day). Only their *capacity*
is shared. A single common flow arc there would also let the service change.
"""
from collections import Counter, defaultdict
from dataclasses import dataclass

from us_journey_model import DAYS, require

UNIT = 1_000_000
MAX_EDGES = 5_000_000
# The sparse optimization is optional. Every size retains a feasible split and a certified upper bound.
OPTIMIZE_LIMIT = 500_000
# On large programs a full integer solve can dwarf the continuous solve.
# Retain the small-program solver and its choice among tied winter schedules.
REPAIR_MIN_LEGS = 100_000


def _key(pair):
    return pair[0]*DAYS+pair[1]


@dataclass
class Market:
    groups: list         # (service index, amount, sorted acceptable first slots)
    onward: list         # service -> first slot -> acceptable second slots
    first: dict          # shared first slot -> available room
    second: dict         # second slot -> room (disjoint inventories)
    cohorts: list        # demand group -> [(arrival, inside focus, units)]

    @property
    def size(self):
        return sum(len(g[2]) for g in self.groups)+sum(len(v) for o in self.onward for v in o.values())


def combine(graphs):
    require(len(graphs) == 2 and sum(g.edges for g in graphs) <= MAX_EDGES,
            "combined network exceeds limit, narrow the screen or shorten intake")
    groups, first, second, onward, cohorts = [], {}, {}, [], []
    for i, graph in enumerate(graphs):
        for key, v in graph.first.items():
            require(first.setdefault(_key(key), v) == v, "shared first allowance differs")
        for key, v in graph.second.items():
            require(_key(key) not in second, "overlapping second allowances")
            second[_key(key)] = v
        onward.append({_key(h): tuple(map(_key, ends)) for h, ends in graph.onward.items()})
        for group, n in graph.demand.items():
            groups.append((i, n, tuple(map(_key, group))))
            cohorts.append(graph.cohorts[group])
    return Market(groups, onward, first, second, cohorts)


def _prices(m, home, end):
    """Minimum cost of paying for the last two stops per group, at integer prices."""
    onward = [{h: home.get(h, 0)+min(end.get(j, 0) for j in js) for h, js in o.items()} for o in m.onward]
    return [min(onward[i][h] for h in choices) for i, _, choices in m.groups]


def _cover(m, dual):
    """Check all possible paths without enumerating the Cartesian product of their two legs."""
    require(isinstance(dual, list) and len(dual) == 3, "invalid price cover")
    costs = []
    total = 0
    for entries, room in zip(dual, ({i: n for i, (_, n, _) in enumerate(m.groups)}, m.first, m.second), strict=True):
        require(isinstance(entries, list) and len(entries) <= len(room), "too many prices")
        table = {}
        for entry in entries:
            require(isinstance(entry, list) and len(entry) == 2 and all(type(v) is int for v in entry),
                    "invalid price pair")
            k, value = entry
            require(k in room and k not in table and 0 < value <= UNIT, "invalid resource price")
            table[k] = value
            total += value*room[k]
        costs.append(table)
    group, first, second = costs
    require(all(group.get(g, 0)+v >= UNIT for g, v in enumerate(_prices(m, first, second))),
            "a permitted journey is not covered")
    # The objective counts whole journeys, so round the *total* upper bound down once.
    return total//UNIT


def check(m, proof):
    """Validate an integral primal witness and a fractional vertex cover by exact arithmetic."""
    require(isinstance(proof, dict) and proof.keys() == {"unit", "paths", "prices"} and
            type(proof["unit"]) is int and proof["unit"] == UNIT, "unknown joint proof")
    paths = proof["paths"]
    require(isinstance(paths, list) and len(paths) <= sum(n for _, n, _ in m.groups),
            "too many allocation paths")
    group, first, second = Counter(), Counter(), Counter()
    choices, transfers = {}, {}
    for path in paths:
        require(isinstance(path, list) and len(path) == 4 and all(type(v) is int for v in path),
                "invalid allocation path")
        g, h, j, count = path
        require(0 <= g < len(m.groups) and count > 0, "invalid group or quantity")
        service, capacity, homes = m.groups[g]
        if g not in choices:
            choices[g] = set(homes)
        require(h in choices[g], "first slot outside group")
        if (service, h) not in transfers:
            transfers[service, h] = set(m.onward[service][h])
        require(j in transfers[service, h], "second slot outside service")
        group[g] += count
        first[h] += count
        second[j] += count
        require(group[g] <= capacity and first[h] <= m.first[h] and second[j] <= m.second[j],
                "allocation exceeds available room")
    bound = _cover(m, proof["prices"])
    value = group.total()
    require(value == first.total() == second.total() and value <= bound, "invalid joint recovery bound")
    return value, bound


def _problem(m):
    """One variable per permitted leg. Equal flow on both sides of each service-specific first stop."""
    import numpy as np
    from scipy.sparse import csc_array

    start = len(m.groups)
    first = {h: i+start for i, h in enumerate(m.first)}
    second = {j: i+start+len(first) for i, j in enumerate(m.second)}
    rooms = np.array([*(n for _, n, _ in m.groups), *m.first.values(), *m.second.values()], dtype=float)
    split = sum(len(group) for _, _, group in m.groups)
    size = m.size
    # x: arrival amount, shared room, service balance. y: endpoint room and service balance.
    rows = np.empty(3*split+2*(size-split), np.int32)
    data = np.ones(len(rows))
    offsets = np.empty(size+1, np.int32)
    offsets[:split] = np.arange(split)*3
    offsets[split:] = 3*split+np.arange(size-split+1)*2
    data[3*split+1::2] = -1
    objective = np.zeros(size)
    objective[:split] = -1
    balance = {(i, h): k+len(rooms) for k, (i, h) in enumerate(
        (i, h) for i, o in enumerate(m.onward) for h in o)}
    pos = 0
    for g, (kind, _, choices) in enumerate(m.groups):
        for h in choices:
            rows[pos:pos+3] = g, first[h], balance[kind, h]
            pos += 3
    for (kind, h), row in balance.items():
        for j in m.onward[kind][h]:
            rows[pos:pos+2] = second[j], row
            pos += 2
    require(pos == len(rows), "incomplete mixed service program")
    matrix = csc_array((data, rows, offsets), shape=(len(rooms)+len(balance), size))
    return objective, matrix, rooms


def _make_cover(m, prices):
    # Never trust floating-point tolerances. Round to integers, then explicitly pay
    # for every under-covered path at its group. check() rechecks the resulting cover.
    values = iter(prices[len(m.groups):])

    def read(keys):
        table = {}
        for k in keys:
            value = min(UNIT, max(0, round(-float(next(values))*UNIT)))
            if value:
                table[k] = value
        return table

    home, end = read(m.first), read(m.second)
    group = [[i, UNIT-cost] for i, cost in enumerate(_prices(m, home, end)) if cost < UNIT]
    return [group, [list(v) for v in home.items()], [list(v) for v in end.items()]]


def _paths(m, solution):
    """Join integer flows through matching service nodes, never through an untyped first slot."""
    edges = iter(solution)
    inbound = defaultdict(list)
    for g, (kind, _, choices) in enumerate(m.groups):
        for h in choices:
            amount = int(next(edges))
            if amount:
                inbound[kind, h].append([g, amount])
    result = []
    for kind, options in enumerate(m.onward):
        for h, targets in options.items():
            available = inbound[kind, h]
            for j in targets:
                amount = int(next(edges))
                while amount:
                    require(available, "missing service balance")
                    item = available[-1]
                    n = min(item[1], amount)
                    result.append([item[0], h, j, n])
                    item[1] -= n
                    amount -= n
                    if not item[1]:
                        available.pop()
            require(not available, "unused first stop flow")
    require(next(edges, None) is None, "extra edge in allocation")
    return result


def _repair(objective, constraints, proposed, fractional, target):
    """Try holding the integral legs fixed. The restricted optimum is only a lower bound."""
    import numpy as np
    from scipy.optimize import LinearConstraint, milp

    matrix, lower, upper = constraints.A, constraints.lb, constraints.ub
    fixed = np.rint(proposed)
    fixed[fractional] = 0
    # Pay for every fixed leg, including the signed service balance rows.
    # Some demands or flow balances may have no variable left to adjust.
    paid = matrix @ fixed
    part = matrix[:, fractional].tocsc()
    touched = np.bincount(part.indices, minlength=len(lower)) > 0
    if np.any(~touched & ((paid < lower) | (paid > upper))):
        return None
    residual = LinearConstraint(part[touched], (lower-paid)[touched], (upper-paid)[touched])
    result = milp(objective[fractional], integrality=1, constraints=residual, options={"mip_rel_gap": 0.0})
    if not result.success or not np.isfinite(result.x).all() or np.any(np.abs(result.x-np.rint(result.x)) >= 1e-7):
        return None
    fixed[fractional] = np.rint(result.x)
    used = matrix @ fixed
    if np.any(fixed < 0) or np.any(used < lower) or np.any(used > upper) or -(objective @ fixed) != target:
        return None
    # The caller still reconstructs and verifies every path and the full price cover.
    return fixed


def optimize(m):
    """Produce a portable witness. Only a matching checked cover certifies optimality."""
    import numpy as np
    from scipy.optimize import LinearConstraint, linprog, milp

    require(m.size <= OPTIMIZE_LIMIT, "too many legs to optimize jointly")
    if not m.groups:
        proof = dict(unit=UNIT, paths=[], prices=[[], [], []])
        check(m, proof)
        return proof
    objective, matrix, room = _problem(m)
    count = len(room)
    zero = np.zeros(matrix.shape[0]-count)
    lp = linprog(objective, A_ub=matrix[:count], b_ub=room, A_eq=matrix[count:], b_eq=zero,
                 method="highs-ds")
    require(lp.success and np.isfinite(lp.x).all(), "joint continuous optimization failed")
    prices = _make_cover(m, lp.ineqlin.marginals)
    x = lp.x
    fractional = np.abs(x-np.rint(x)) >= 1e-7
    if np.any(fractional):
        lower = np.concatenate((np.full(count, -np.inf), zero))
        upper = np.concatenate((room, zero))
        constraints = LinearConstraint(matrix, lower, upper)
        repaired = None
        if len(x) >= REPAIR_MIN_LEGS and np.count_nonzero(fractional)*2 < len(x):
            repaired = _repair(objective, constraints, x, fractional, _cover(m, prices))
        if repaired is None:
            # An infeasible restriction or an open gap cannot rule out a better
            # integer solution elsewhere. Reopen every leg in the full problem.
            result = milp(objective, integrality=1, constraints=constraints, options={"mip_rel_gap": 0.0})
            require(result.success, "joint integer optimization failed")
            x = result.x
        else:
            x = repaired
    require(np.isfinite(x).all() and np.all(x >= -1e-7) and np.all(np.abs(x-np.rint(x)) < 1e-7),
            "invalid integer allocation")
    proof = dict(unit=UNIT, paths=_paths(m, np.rint(x)), prices=prices)
    check(m, proof)
    return proof


def _split(m):
    """Portable reservation policy. Split contested room in proportion to nearby requests.

    Each requesting group contributes a smaller weight to each slot when it has
    more alternatives. A service cannot need more copies of a slot than either
    the number of requests or the onward room there.
    """
    pressure = [Counter(), Counter()]
    potential = [Counter(), Counter()]
    for kind, n, choices in m.groups:
        weight = n*max(1, 1000//len(choices))
        for h in choices:
            pressure[kind][h] += weight
            potential[kind][h] += n
    result = [{}, {}]
    for h, room in m.first.items():
        limits = [min(potential[i][h], sum(m.second[j] for j in o.get(h, ())))
                  for i, o in enumerate(m.onward)]
        if sum(limits) > room:
            left, right = (v[h] for v in pressure)
            target = (room*left+(left+right)//2)//(left+right)
            first = max(room-limits[1], min(limits[0], target))
            limits = first, room-first
        for i, amount in enumerate(limits):
            if h in m.onward[i]:
                result[i][h] = amount
    return result


def _flow(m, selected, room, *, witness=False):
    from us_journey_capacity import _solve

    demand, members, options = Counter(), {}, {}
    for g, (kind, n, choices) in enumerate(m.groups):
        if selected is None or kind == selected:
            demand[choices] += n
            members[choices] = g
    for i, targets in enumerate(m.onward):
        if selected is None or i == selected:
            for h, ends in targets.items():
                options[h] = options.get(h, ())+ends
    paths = []

    def save(first, second, cut1, cut2, routes):
        for group, h, j, n in routes:
            paths.append([members[group], h, j, n])

    require(not witness or selected is not None, "cannot schedule relaxed service changes")
    value = _solve(demand, options, room, m.second, observe=save if witness else None)["recovered"]
    return value, paths


def screen(m):
    """Bound the optimum from both sides even without the sparse LP solver."""
    alone = [_flow(m, i, m.first)[0] for i in range(2)]
    relaxed = _flow(m, None, m.first)[0]
    reserved = [_flow(m, i, v, witness=True) for i, v in enumerate(_split(m))]
    feasible = [v for v, _ in reserved]
    paths = reserved[0][1]+reserved[1][1]
    bound = min(sum(alone), relaxed)
    require(sum(feasible) <= bound and all(v <= s for v, s in zip(feasible, alone, strict=True)),
            "reserved service solution above recovery bound")
    return dict(alone=alone, reserved=feasible, switching=relaxed, upper=bound), paths
