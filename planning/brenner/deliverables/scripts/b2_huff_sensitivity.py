#!/usr/bin/env python3
"""X-B2-3: node-level vs cluster-level volume sensitivity to the Huff distance
exponent beta and to an outside option (pass B2, pane cc_2).

Synthetic metro ("mechanisms and signs, not magnitudes"): a 40 x 40 grid of
1 km block-group cells, population density exp(-r / 10 km), 9,715 deaths a year
in total (FS-1 catchment from X-B2-1). 20 funeral homes at deterministic LCG
positions; homes 0-11 are the operator's FS-1 cluster, 12-19 rivals.
Huff (R8 section 4): P_ij = A_j d_ij^-beta / sum_k A_k d_ik^-beta, A_j = 1,
d floored at 0.5 km. beta in {1.5, 2.0, 2.5} is the R8 HYPOTHESIS range.
Outside option (online direct cremation, R8 section 4 failure modes): a
location-independent provider class with share-equivalent A0 in {0, 0.15, 0.30}.
Poisson noise floor for comparison: CV = 1/sqrt(mu) (E381).
Deterministic. Run with `python3 -I`.
"""
import math

N = 40
TOTAL_DEATHS = 9_715.2
HOMES = 20
CLUSTER = set(range(12))


def lcg(seed):
    x = seed
    while True:
        x = (1103515245 * x + 12345) % (2 ** 31)
        yield x / 2 ** 31


g = lcg(20261128)
homes = []
for _ in range(HOMES):
    # bias toward the centre: radius ~ U^1.5 * 18 km
    r = (next(g) ** 1.5) * 18.0
    th = next(g) * 2 * math.pi
    homes.append((20 + r * math.cos(th), 20 + r * math.sin(th)))

cells = []
for i in range(N):
    for j in range(N):
        x, y = i + 0.5, j + 0.5
        r = math.hypot(x - 20, y - 20)
        cells.append((x, y, math.exp(-r / 10.0)))
wsum = sum(c[2] for c in cells)
cells = [(x, y, TOTAL_DEATHS * w / wsum) for x, y, w in cells]


def volumes(beta, a0=0.0):
    """a0 = share-equivalent of a location-independent outside option (statewide online
    direct cremation): its attraction is a0/(1-a0) times the in-graph attraction sum."""
    vol = [0.0] * HOMES
    outside = 0.0
    for x, y, deaths in cells:
        att = [max(0.5, math.hypot(x - hx, y - hy)) ** (-beta) for hx, hy in homes]
        att0 = (a0 / (1 - a0)) * sum(att) if a0 else 0.0
        tot = sum(att) + att0
        for k in range(HOMES):
            vol[k] += deaths * att[k] / tot
        outside += deaths * att0 / tot
    return vol, outside


print("== X-B2-3 Huff sensitivity (synthetic) ==")
res = {}
for beta in (1.5, 2.0, 2.5):
    v, o = volumes(beta)
    res[beta] = v
    cl = sum(v[k] for k in CLUSTER)
    print(f"beta={beta}: cluster total {cl:8.1f}  rivals {sum(v) - cl:8.1f}  outside {o:6.1f}  "
          f"min/max home {min(v):6.1f}/{max(v):7.1f}")

rel = []
for k in range(HOMES):
    vals = [res[b][k] for b in res]
    rel.append(max(vals) / min(vals) - 1)
rel_sorted = sorted(rel)
cl_vals = [sum(res[b][k] for k in CLUSTER) for b in res]
print(f"\nPer-home volume range across beta (max/min - 1): median {rel_sorted[HOMES // 2]:.1%}, "
      f"max {rel_sorted[-1]:.1%}")
print(f"Cluster-total range across beta: {max(cl_vals) / min(cl_vals) - 1:.1%}")
v2 = res[2.0]
print("Poisson CV at each home's beta=2.0 volume: median "
      f"{sorted(1 / math.sqrt(x) for x in v2)[HOMES // 2]:.1%}")

print("\nOutside option (beta = 2.0): share captured by an unmodelled provider class")
for a0 in (0.0, 0.15, 0.30):
    v, o = volumes(2.0, a0=a0)
    cl = sum(v[k] for k in CLUSTER)
    print(f"  A0 share-equivalent {a0:.2f}: cluster {cl:8.1f} ({cl / TOTAL_DEATHS:.1%} of deaths), outside {o:7.1f}")
print("\nReading: the sum over all homes is invariant to beta when no outside option exists, so"
      "\ncounty totals are robust; the cluster total moves less than single homes; and an outside"
      "\noption shifts every in-graph volume by the same factor, so it is identifiable only from"
      "\nthe operator's own case counts against the catchment-death denominator.")
