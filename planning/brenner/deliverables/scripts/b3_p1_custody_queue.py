#!/usr/bin/env python3
"""B3 PROBE P1 -- is the FS-1 care-centre / crematory problem sequential?

Toy discrete-day model of one FS-1 cluster's cremation flow (MECHANISMS AND SIGNS, NOT MAGNITUDES).
Every parameter is labelled: E### = MOR_CASE row it comes from; ASSUMED = probe choice, not evidence.

  own cremation cases/day  ~ Poisson(lam_d), lam0 = 12 homes x 241.5 cases x 0.60 cremation / 365 = 4.76
                             (E229 services per location 241.5; E209 cremation ~0.58-0.65), seasonal amplitude
                             A ~ U(0.06,0.12) (E210: Q1/Q3 = 1.172 -> A ~ 0.087)
  authorization delay      1 + Poisson(mu_auth) days, mu_auth ~ U(0.8,1.6)   (ASSUMED; waiting periods OPEN-R8-4)
  EDRS / permit outages    per-day start prob ~ U(0.5,2)/365, mean length 2 days; no authorization completes
                           during an outage (E301 FL DOH outage; ASSUMED rates)
  trade offers/day         ~ Poisson(lam_tr), lam_tr ~ 2.5 x U(0.5,1.5); arrive authorized (ASSUMED)
  retorts                  2 retorts x 4 cases/shift (E283: 4 / 8 cases a day on 1 / 2 shifts)
  hub cooler               K = 12 bodies (E283 hub cooler); surge trailer $400/day when occupancy > K (ASSUMED)
  second shift             $450/day (ASSUMED; OEWS crematory operator mean $45,670, E339, at 1.5x overtime)
  trade margin             $284 per accepted trade case = $350 fee (E281) - $66 gas+wear (E284, ~$30 gas ASSUMED)
  divert own case          $500 (trade fee + transport, ASSUMED) and +1 third-party custody handoff (counted)

Policies (decided daily from observed state only; truth = future arrivals, delays, outages is never read):
  BL0  1 shift, no trade, no diversion                                  (obligations only)
  BL2  status quo card (ASSUMED): accept <= 2 trade/day; 2nd shift in Jan-Feb; divert if ready queue > 16
  BL4  best OPEN-LOOP rule: trade cap c/day and a 2nd-shift month set, tuned on discovery worlds
  CL   CLOSED-LOOP thresholds: 2nd shift iff ready >= ts; accept trade up to (ta - occupancy); divert if ready
       backlog after capacity > tv; tuned on the same discovery worlds
Evaluation: fresh CorrectlySpecified worlds + four Misspecified classes, CRN-paired (keyed draws per stream).
Outputs: annual net cost per arm (cost - trade margin), paired CL-BL4 statistics (for the power register),
P90 own-case wait after authorization, handoffs.  Run: python3 -I b3_p1_custody_queue.py
"""
import math
import random
import statistics
import itertools

DAYS = 730
YEARS = DAYS / 365.0
K_HUB = 12
CAP_PER_SHIFT = 8
COST_SHIFT2 = 450.0
COST_SURGE = 400.0
MARGIN_TRADE = 284.0
COST_DIVERT = 500.0


def poisson(rng, lam):
    if lam <= 0:
        return 0
    if lam > 30:
        return max(0, int(round(rng.gauss(lam, math.sqrt(lam)))))
    L = math.exp(-lam)
    k, p = 0, 1.0
    while True:
        p *= rng.random()
        if p <= L:
            return k
        k += 1


def make_world(seed, cls="CS"):
    r = random.Random(seed * 7919 + 1)
    w = {
        "lam0": 4.76 * r.uniform(0.85, 1.15),
        "amp": r.uniform(0.06, 0.12),
        "lam_tr": 2.5 * r.uniform(0.5, 1.5),
        "mu_auth": r.uniform(0.8, 1.6),
        "p_out": r.uniform(0.5, 2.0) / 365.0,
        "out_len": 2.0,
        "shock": None,
    }
    if cls == "M1_outage":        # EDRS outage-heavy class
        w["p_out"] *= 5.0
        w["out_len"] = 3.0
    elif cls == "M2_shock":       # mortality shock: +25% for 8 weeks starting at a random winter day
        w["shock"] = (r.randrange(0, 60) + 330, 56, 1.25)
    elif cls == "M3_trade":       # competitor crematory closes: trade offers double
        w["lam_tr"] *= 2.0
    elif cls == "M4_delay":       # longer authorization delay (e.g. a waiting-period law change)
        w["mu_auth"] *= 2.0
    return w


def exogenous(seed, w):
    """Keyed per-stream draws so that policies never shift each other's exogenous paths (CRN)."""
    ra = random.Random(seed * 101 + 11)
    rt = random.Random(seed * 101 + 12)
    rd = random.Random(seed * 101 + 13)
    ro = random.Random(seed * 101 + 14)
    own, trade, delays, outage = [], [], [], []
    out_left = 0
    for d in range(DAYS):
        lam = w["lam0"] * (1.0 + w["amp"] * math.cos(2 * math.pi * (d - 15) / 365.0))
        if w["shock"]:
            s0, ln, mult = w["shock"]
            if s0 <= d < s0 + ln:
                lam *= mult
        n = poisson(ra, lam)
        own.append(n)
        delays.append([1 + poisson(rd, w["mu_auth"]) for _ in range(n)])
        trade.append(poisson(rt, w["lam_tr"]))
        if out_left > 0:
            out_left -= 1
            outage.append(True)
        elif ro.random() < w["p_out"]:
            out_left = max(0, int(round(ro.expovariate(1.0 / w["out_len"]))))
            outage.append(True)
        else:
            outage.append(False)
    return own, trade, delays, outage


def month_of(d):
    return int((d % 365) / 30.42)  # 0 = Jan


def simulate(ex, policy):
    own, trade, delays, outage = ex
    pending = []      # own cases: [authorization-ready day]
    ready = []        # FIFO of (ready_day, kind)
    occ = 0
    cost = 0.0
    margin = 0.0
    waits = []
    handoffs = 0
    diverted = 0
    for d in range(DAYS):
        # arrivals of own cases (enter hub cooler at first call)
        for dl in delays[d]:
            pending.append(d + dl)
            occ += 1
            handoffs += 2          # home -> hub transfer, crematory -> home return of cremains
        # authorizations complete unless an outage is in progress (completion deferred day by day)
        if not outage[d]:
            still = []
            for rd_ in pending:
                if rd_ <= d:
                    ready.append((d, "own"))
                else:
                    still.append(rd_)
            pending = still
        # trade acceptance decision
        accept = policy.accept(d, trade[d], occ, len(ready))
        for _ in range(accept):
            ready.append((d, "trade"))
            occ += 1
        margin += MARGIN_TRADE * accept
        # shift decision
        shifts = policy.shifts(d, len(ready), occ)
        cap = CAP_PER_SHIFT * shifts
        if shifts == 2:
            cost += COST_SHIFT2
        # cremate FIFO
        n = min(cap, len(ready))
        done, ready = ready[:n], ready[n:]
        for (rday, kind) in done:
            occ -= 1
            if kind == "own":
                waits.append(d - rday)
        # divert decision on the remaining own backlog
        v = policy.divert(d, len(ready))
        if v > 0:
            keep, moved = [], 0
            for item in ready:
                if moved < v and item[1] == "own":
                    moved += 1
                    waits.append(d - item[0])
                else:
                    keep.append(item)
            ready = keep
            occ -= moved
            diverted += moved
            cost += COST_DIVERT * moved
            handoffs += moved      # extra third-party custody handoff
        if occ > K_HUB:
            cost += COST_SURGE
    waits.sort()
    p90 = waits[int(0.9 * (len(waits) - 1))] if waits else 0
    return {"net": (cost - margin) / YEARS, "p90": p90, "handoffs": handoffs / YEARS,
            "diverted": diverted / YEARS}


class BL0:
    name = "BL0"
    def accept(self, d, offers, occ, q): return 0
    def shifts(self, d, q, occ): return 1
    def divert(self, d, q): return 0


class BL2:
    name = "BL2"
    def accept(self, d, offers, occ, q): return min(offers, 2)
    def shifts(self, d, q, occ): return 2 if month_of(d) in (0, 1) else 1
    def divert(self, d, q): return max(0, q - 16)


class OpenLoop:
    def __init__(self, cap, months):
        self.cap, self.months, self.name = cap, months, f"BL4(c={cap},m={sorted(months)})"
    def accept(self, d, offers, occ, q): return min(offers, self.cap)
    def shifts(self, d, q, occ): return 2 if month_of(d) in self.months else 1
    def divert(self, d, q): return max(0, q - 24)


class ClosedLoop:
    """Nests OpenLoop: ta = inf and ts = inf reproduce an open-loop cap-c rule with no second shift.
    (First version did not nest it and 'lost' to BL4: a policy-class artefact, recorded in B3 section 3.1.)"""
    def __init__(self, c, ta, ts, tv):
        self.c, self.ta, self.ts, self.tv = c, ta, ts, tv
        self.name = f"CL(c={c},ta={ta},ts={ts},tv={tv})"
    def accept(self, d, offers, occ, q):
        return min(offers, self.c) if occ < self.ta else min(offers, max(0, self.c - 2))
    def shifts(self, d, q, occ): return 2 if q >= self.ts else 1
    def divert(self, d, q): return max(0, q - self.tv)


def mean_net(policy, exs):
    return statistics.fmean(simulate(ex, policy)["net"] for ex in exs)


def main():
    disc = [exogenous(s, make_world(s)) for s in range(1000, 1040)]          # discovery (agent model)
    month_sets = [set(), {0}, {0, 1}, {11, 0, 1, 2}]
    ol = min((OpenLoop(c, m) for c in range(0, 7) for m in month_sets), key=lambda p: mean_net(p, disc))
    INF = 10 ** 9
    grid = itertools.product((ol.cap, ol.cap + 1, ol.cap + 2), (12, 16, 20, INF), (12, 16, 20, INF), (16, 24, 32))
    cl = min((ClosedLoop(c, ta, ts, tv) for c, ta, ts, tv in grid), key=lambda p: mean_net(p, disc))
    assert mean_net(cl, disc) <= mean_net(ClosedLoop(ol.cap, INF, INF, 24), disc) + 1e-9  # nesting check
    arms = [BL0(), BL2(), ol, cl]
    print("tuned on 40 discovery worlds:", ol.name, "|", cl.name)
    classes = ["CS", "M1_outage", "M2_shock", "M3_trade", "M4_delay"]
    for cls in classes:
        seeds = range(5000, 5200) if cls == "CS" else range(9000, 9100)
        res = {a.name: [] for a in arms}
        for s in seeds:
            ex = exogenous(s, make_world(s, cls))
            for a in arms:
                res[a.name].append(simulate(ex, a))
        print(f"\n== {cls}: {len(seeds)} fresh worlds; annual net cost $ (cost - trade margin); lower is better")
        for a in arms:
            r = res[a.name]
            print(f"  {a.name:28s} net {statistics.fmean(x['net'] for x in r):10.0f}  "
                  f"P90wait {statistics.fmean(x['p90'] for x in r):4.2f} d  "
                  f"handoffs/yr {statistics.fmean(x['handoffs'] for x in r):6.0f}  "
                  f"diverted/yr {statistics.fmean(x['diverted'] for x in r):5.1f}")
        diff = [c["net"] - o["net"] for c, o in zip(res[cl.name], res[ol.name])]
        diff2 = [c["net"] - b["net"] for c, b in zip(res[cl.name], res[BL2.name])]
        m, sd = statistics.fmean(diff), statistics.stdev(diff)
        win = sum(1 for x in diff if x < 0) / len(diff)
        span = statistics.fmean(x["net"] for x in res["BL0"]) - statistics.fmean(x["net"] for x in res[ol.name])
        print(f"  paired CL-BL4: mean {m:9.0f} $/yr  SD {sd:8.0f}  CL wins {win:.1%}  "
              f"value of feedback = {(-m)/abs(span) if span else float('nan'):.1%} of the BL0->BL4 span")
        print(f"  paired CL-BL2: mean {statistics.fmean(diff2):9.0f}  SD {statistics.stdev(diff2):8.0f}  "
              f"CL non-inferior (worse by <$5k/yr) in {sum(1 for x in diff2 if x < 5000)/len(diff2):.1%}")
    rev = 12 * 241.5 * 5900.0
    print(f"\nscale: FS-1 cluster revenue ~ 12 x 241.5 x $5,900 = ${rev:,.0f}/yr (E229, E207); "
          f"the probe's savings are to be read against that.")


if __name__ == "__main__":
    main()
