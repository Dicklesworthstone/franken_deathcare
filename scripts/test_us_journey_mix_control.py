"""Independent check of the national January 21 trial from the source arrays.

Use county cumulative populations, vectorized counters, raw distance rows and
three-day station windows. The optimization uses whole journeys as columns.
It shares no service partition, booking, availability, capacity or solver
implementation with the CLI or browser.
"""
from collections import Counter, defaultdict


def _mix(x):
    import numpy as np
    value = np.asarray(x, dtype=np.uint64) % 2**32
    for shift, factor in ((16, 0x7feb352d), (15, 0x846ca68b)):
        value = ((value ^ (value >> shift))*factor) % 2**32
    return value ^ (value >> 16)


def _intake(test, study, rates, states, *, shift=0, remainder=1000):
    """Select the centers of individual ordinals by inverse cumulative quotas."""
    import numpy as np

    counties = defaultdict(list)
    for i, (code, *_rest) in enumerate(study.points):
        counties[study.bridge.get(code, code[:5])].append(i)
    test.assertEqual(counties.keys(), study.deaths.keys())
    annual = np.zeros((3, len(study.points)), dtype=np.int64)
    events = [defaultdict(Counter) for _ in range(3)]
    for code, ids in counties.items():
        population = np.cumsum([study.points[i][1] for i in ids], dtype=np.int64)
        n, mass = study.deaths[code][4], int(population[-1])
        base = int(_mix(int(_mix(int(code))) ^ 1))
        phase = int(_mix(base ^ 0x68bc21eb))*mass//2**32
        stops = (population*n+phase)//mass
        test.assertEqual(int(stops[-1]), n)
        ordinal = np.arange(n, dtype=np.uint64)
        center = stops.searchsorted(ordinal.astype(np.int64), side="right")
        rate = min(1000, max(0, rates[states[code[:2]]]+shift))
        # Inverse cumulative quotas. Start the residual at the complement
        # of the mass left outside, independently of how it is partitioned.
        offset = int(_mix(base ^ 0xd15f0517))*10**6//2**32
        count = (n*rate*1000+offset)//10**6
        outside = (n*(1000-rate)*(1000-remainder)+999999-offset)//10**6
        # Shuffle the ordinals, then compare to the cutoffs instead of shuffling labels.
        order = list(range(n))
        positions = (_mix(ordinal+int(_mix(base ^ 0xa9d46c35)))*(ordinal+1) >> 32).tolist()
        for x in reversed(range(1, n)):
            y = positions[x]
            order[x], order[y] = order[y], order[x]
        rank = np.asarray(order)
        service = np.where(rank < count, 0, np.where(rank < n-outside, 1, 2))
        day = _mix(ordinal+base)*365 >> 32
        for k in (0, 1, 2):
            annual[k, ids] = np.bincount(center[service == k], minlength=len(ids))
        for x in np.flatnonzero((day >= 20) & (day < 27)):
            events[service[x]][ids[center[x]]][int(day[x])] += 1
    return annual, events


def check_centers(test, study, result, states, draws):
    """Check first-seed January draws at every center, then return all county margins."""
    import numpy as np

    mix = result["mix"]
    annual, events = _intake(test, study, result["source"]["per_thousand"], states,
                             shift=mix["shift"], remainder=mix["remainder"])
    codes = [study.bridge.get(code, code[:5]) for code, *_ in study.points]
    margins = {code: [[0]*8 for _ in range(3)] for code in study.deaths}
    test.assertEqual(set(draws), {"cremation", "cemetery"})
    for k, name in enumerate(("cremation", "cemetery", "unassigned")):
        if k < 2:
            # A service may omit exactly the centers with zero annual volume.
            for (i, county, count, days), expected in zip(draws[name], np.flatnonzero(annual[k]), strict=True):
                test.assertEqual((i, county, count), (int(expected), codes[expected], int(annual[k, expected])))
                test.assertEqual(days, events[k].get(i, {}))
        daily = Counter()
        for i, n in enumerate(annual[k]):
            margins[codes[i]][k][0] += int(n)
        for i, rows in events[k].items():
            daily.update(rows)
            for d, n in rows.items():
                margins[codes[i]][k][d-19] += n
        test.assertEqual([daily[d] for d in range(20, 27)],
                         [row["pool"][name] for row in result["distribution"]["days"]])
    for code, rows in margins.items():
        test.assertEqual(sum(v[0] for v in rows), study.deaths[code][4])
    return margins


def _edges(study, mask):
    """Read ordered directed legs, dropping rows whose first stop cannot serve this type."""
    import numpy as np

    def filtered(table, rows, flags, miles, offset):
        absolute = np.asarray(table.ptr[offset:offset+len(rows)+1], dtype=np.int64)
        sl = slice(absolute[0], absolute[-1])
        targets = np.asarray(table.targets[sl])
        selected = np.repeat(rows, np.diff(absolute)) & flags[targets]
        selected &= np.asarray(table.metres[sl]) <= int(miles*1609.344)
        counts = np.cumsum(np.r_[0, selected])[absolute-absolute[0]]
        return counts, targets[selected]

    def eligible(rows, bit):
        return np.array([bool(r[5] & bit and r[6] and r[6][0] <= 10**6) for r in rows])

    second = filtered(study.second, eligible(study.homes, 1), eligible(study.ends, mask), 25, 0)
    centers = np.array([bool(link and link[0] <= 10**6) for link in study.links])
    first = filtered(study.first, centers, np.diff(second[0]) > 0, 10, study.offset)
    return first, second


def _room(annual, released, salt):
    import numpy as np
    # Explicitly visit each extra slot in the annual sequence, including dates outside the intake.
    starts = _mix(np.arange(len(annual), dtype=np.uint64) ^ salt)*365 >> 32
    result = released.copy()
    for k in np.flatnonzero(annual):
        for i in range(int(annual[k])//4):
            d = (int(starts[k])+64*i) % 365
            if 20 <= d <= 31:
                result[365*int(k)+d] += 1
    return result


def _neighbors(matrix, i):
    ptr, ids = matrix
    return ids[ptr[i]:ptr[i+1]]


def _program(test, capacities, columns):
    """Independently bound the objective of the complete-path linear program.

    Price every column on each iteration. Add missing choices for each affected
    constraint until all reduced costs are nonnegative. The submitted integral
    paths are checked separately and never used to seed the optimization.
    """
    import numpy as np
    from scipy.optimize import linprog
    from scipy.sparse import csc_matrix

    indices = np.asarray(columns, dtype=np.int32)
    matrix = csc_matrix((np.ones(indices.size), indices.ravel(), np.arange(0, indices.size+1, 3)),
                        shape=(len(capacities), len(columns)))
    capacity = np.asarray(capacities)
    _, pos = np.unique(indices[:, 0], return_index=True)
    active = np.zeros(len(columns), dtype=bool)
    active[pos] = True
    while True:
        part = matrix[:, active]
        result = linprog(-np.ones(part.shape[1]), A_ub=part, b_ub=capacity, method="highs")
        test.assertTrue(result.success, result.message)
        prices = -result.ineqlin.marginals
        test.assertTrue((prices >= -1e-8).all())
        missing = np.flatnonzero(matrix.T @ prices < 1-1e-8)
        if not len(missing):
            break
        test.assertFalse(active[missing].any())
        _, pos = np.unique(indices[missing], return_index=True)
        active[missing[pos//3]] = True
    test.assertTrue((part @ result.x <= capacity+1e-7).all())
    test.assertTrue((result.x >= -1e-7).all())
    test.assertAlmostEqual(prices @ capacity, -result.fun, places=5)
    return int(-result.fun+1e-7)


def _allocation(test, booking, availability, room, scenario):
    """Enumerate complete dated journeys and audit the two portable witnesses."""
    import numpy as np

    demand, options = Counter(), {}
    one, two = scenario["first_wait"], scenario["second_wait"]
    for k, (legs, displaced) in enumerate(booking):
        first, second = legs
        for i, arrival, n in displaced:
            choices = []
            for d in range(arrival, arrival+one+1):
                for raw in _neighbors(first, i):
                    h = int(raw)
                    a = 365*h+d
                    if not room[0][a] or not availability[0][h, d]:
                        continue
                    if (k, a) not in options:
                        options[k, a] = tuple(365*int(j)+e for e in range(d+2, d+3+two)
                                              for j in _neighbors(second, h)
                                              if availability[1][j, e] and room[1][365*int(j)+e])
                    if options[k, a]:
                        choices.append(a)
            if choices:
                demand[k, tuple(sorted(choices))] += n
    test.assertEqual(len(demand), scenario["groups"])
    proof = scenario["proof"]
    test.assertEqual(proof["unit"], 10**6)
    used = [Counter(), Counter(), Counter()]
    groups = list(demand)
    budgets = [dict(enumerate(demand.values())), *room]
    for g, a, b, n in proof["paths"]:
        k, choices = groups[g]
        test.assertGreater(n, 0)
        test.assertIn(a, choices)
        test.assertIn(b, options[k, a])
        for j, key in enumerate((g, a, b)):
            used[j][key] += n
            test.assertLessEqual(used[j][key], budgets[j][key])
    for usage in used:
        test.assertEqual(usage.total(), scenario["recovered"])
    weights = [dict(v) for v in proof["prices"]]
    weight = sum(weight*budget[key] for prices, budget in zip(weights, budgets, strict=True)
                 for key, weight in prices.items())
    test.assertEqual(weight//10**6, scenario["recovered"])
    capacity = list(demand.values())
    rows = [{}, {}]

    def locate(index, key):
        if key not in rows[index]:
            rows[index][key] = len(capacity)
            capacity.append(room[index][key])
        return rows[index][key]

    columns = []
    for g, (k, choices) in enumerate(groups):
        for a in choices:
            slot = locate(0, a)
            charge = weights[0].get(g, 0)+weights[1].get(a, 0)
            for b in options[k, a]:
                test.assertGreaterEqual(charge+weights[2].get(b, 0), 10**6)
                columns.append((g, slot, locate(1, b)))
    test.assertEqual([len(v) for v in rows], [scenario["first_slots"], scenario["second_slots"]])
    maximum = _program(test, capacity, np.asarray(columns, dtype=np.int32))
    test.assertEqual(maximum, scenario["recovered"])
    return len(columns), maximum


def verify(test, study, result, states):
    import numpy as np

    annual, events = _intake(test, study, result["source"]["per_thousand"], states)
    values = np.array([v[-1] for v in study.stations["TMAX"]]+[[None]*365], dtype=float)
    cold = np.lib.stride_tricks.sliding_window_view(np.pad(values, ((0, 0), (2, 0)), constant_values=np.nan), 3, axis=1)
    available = ~np.all(cold <= 0, axis=2)
    flags = [available[[s[7][0] if s[7][0] is not None else -1 for s in sites]] for sites in (study.homes, study.ends)]
    work = [np.zeros(len(sites), dtype=np.int64) for sites in (study.homes, study.ends)]
    released = [Counter(), Counter()]
    bookings = []
    for k, (kind, mask) in enumerate((("cremation", 1), ("cemetery", 32))):
        counts = np.zeros((7, 3), dtype=np.int64)
        legs = first, second = _edges(study, mask)
        displaced = []
        for i in np.flatnonzero(annual[k]):
            pairs = _neighbors(first, i)
            rows = events[k].get(i, {})
            for d, n in rows.items():
                counts[d-20, 0] += n
            if not len(pairs):
                continue
            h = int(pairs[0])
            j = int(_neighbors(second, h)[0])
            work[0][h] += annual[k, i]
            work[1][j] += annual[k, i]
            for day, n in rows.items():
                counts[day-20, 1] += n
                if not (flags[0][h, day] and flags[1][j, day+2]):
                    counts[day-20, 2] += n
                    displaced.append((i, day, n))
                    released[0][365*h+day] += n
                    released[1][365*j+day+2] += n
        test.assertEqual(counts.tolist(), [[day["pool"][name] for name in ("arrivals", "covered", "displaced")]
                                           for day in result["services"][kind]["days"]])
        test.assertEqual(int(annual[k].sum()), result["distribution"]["annual"]["us"][kind])
        bookings.append((legs, displaced))
    limits = [_room(a, b, salt) for a, b, salt in zip(work, released, (0xba71a5, 0x5eed27), strict=True)]
    return [_allocation(test, bookings, flags, limits, result[key]) for key in ("fixed", "both")]
