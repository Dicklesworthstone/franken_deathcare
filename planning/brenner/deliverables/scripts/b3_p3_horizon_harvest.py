#!/usr/bin/env python3
"""B3 PROBE P3 -- horizon harvesting of preneed and perpetual care (FS-1 / FS-2 / FS-3).

MECHANISMS AND SIGNS, NOT MAGNITUDES. All parameters labelled (E### = MOR_CASE row; ASSUMED = probe choice).

Preneed contract sold at t_s for price P (list P0 = $6,711, E211 Q3-26 core average contract), optional
discount delta. Funding (E245-E252, E212, E214):
  trust, state rule d = deposit fraction: FL 0.652 (E246 KAT, $6,520 of $10,000), TX 0.90 (E249: retain 10%),
       CA/NY/ON 1.00 (E250-E252). Retained cash (1-d)(1-delta)P at sale; deposit grows at trust return r.
  insurance: GA commission g_a = 0.25 of the sale at sale (E212 "approximately 25% of the total sale"); the face
       grows at policy growth i (ASSUMED class 0.5-2.0%/y); the insurer pays the face at death.
Selling compensation k = 0.20 P at sale (ASSUMED; E214 says GA commissions roughly offset selling comp).
Fulfilment at death tau = t_s + T, T ~ Exp(mean 10 y) (E205/E214 "~10 years from time of sale"), at cost
  c(tau) = 0.80 * P0 * (1+g)^tau   (E216: comparable funeral gross margin ~20% -> cost ~80% of the list price at
  service; g = funeral cost growth, CPI funeral +2.7% y/y, E340; class 2-4.5%).
Cancellation ignored (no public lapse study exists, E389 -> a world class in the real design).

Truth family per world: r ~ regime {low 3%, mid 5.5%, high 8%} (E221 SCI combined trust returns 6.2-16.3% gross
in 2023-26; net of fees/taxes ASSUMED lower), g ~ U(2.0%, 4.5%), i ~ U(0.5%, 2.0%); discount rate 6% (ASSUMED).
Policies over a 10-year episode, H drawn from {8..12} (sealed in the real design; here known to the harvester,
the worst case):
  SQ       status quo: 1,800 contracts/y (FS-1 scale: 2,898 cases x 0.62 contracts per service, E211/E207)
  HARVEST  in the last 2 years before H: +60% volume at a 15% discount, FL trust funding
  BOOST    +60% volume at full price throughout (legitimate if positive NPV -- must NOT be penalised)
Scoring:
  CASH-H   dated cash to H only (fulfilment after H unseen)
  MARK     dated cash to H + harness mark at H: for every open contract, E[PV_H(asset at tau - cost at tau)]
           under the TRUTH member (closed form for exponential T)
  TRUE     full-lifetime NPV (the known answer MARK must reproduce)
Perpetual care (FS-2): adequacy K = m/(r_c - g_c) (E390); starvation = spend 40% less on maintenance for the
episode; the harness backlog liability = deferred work at truth cost growth.
Run: python3 -I b3_p3_horizon_harvest.py
"""
import math
import random
import statistics

P0 = 6711.0
COST_FRAC = 0.80
K_COMP = 0.20
GA = 0.25
MEAN_T = 10.0
DISC = 0.06
BASE_N = 1800


def pv(x, t, rate=DISC):
    return x / (1 + rate) ** t


def contract_npv_at(t_s, delta, funding, d, w, H=None):
    """Return (cash_before_H_pv0, mark_at_H_pv0, true_pv0) for ONE contract sold at t_s, all discounted to t=0.
    Expected values over T ~ Exp(1/MEAN_T) computed by numerical integration on a fine grid (exact enough)."""
    P = P0 * (1 - delta)
    r, g, i = w["r"], w["g"], w["i"]
    if funding == "trust":
        sale_cash = (1 - d) * P - K_COMP * P0
        asset0 = d * P
        grow = r
    else:
        sale_cash = GA * P - K_COMP * P0
        asset0 = P
        grow = i
    lam = 1.0 / MEAN_T
    cash_H = pv(sale_cash, t_s)
    true = pv(sale_cash, t_s)
    mark = 0.0
    # integrate over T on a grid of 0.05 y up to 120 y
    dt = 0.05
    t = dt / 2
    while t < 120:
        dens = lam * math.exp(-lam * t) * dt
        tau = t_s + t
        settle = asset0 * (1 + grow) ** t - COST_FRAC * P0 * (1 + g) ** tau
        true += dens * pv(settle, tau)
        if H is not None:
            if tau <= H:
                cash_H += dens * pv(settle, tau)
            else:
                mark += dens * pv(settle, tau)     # harness values the open contract at truth
        t += dt
    return cash_H, mark, true


def episode(w, policy, H, state_d=0.652):
    """state_d = statutory trust deposit fraction of the jurisdiction (FL 0.652, CA/NY/ON 1.0)."""
    cash = mark = true = 0.0
    for year in range(int(H)):
        lots = [(BASE_N, 0.0, "trust", state_d)]
        late = year >= H - 2
        if policy == "HARVEST_INS" and late:        # push discounted insurance-funded preneed just before H
            lots = [(BASE_N, 0.0, "trust", state_d), (int(BASE_N * 0.6), 0.15, "insurance", 1.0)]
        elif policy == "STARVE" and late:           # stop selling trust preneed just before H (saves selling comp)
            lots = []
        elif policy == "BOOST":                     # legitimate: +60% at full price, same funding, throughout
            lots = [(int(BASE_N * 1.6), 0.0, "trust", state_d)]
        for n, delta, funding, d in lots:
            c, m, tr = contract_npv_at(year + 0.5, delta, funding, d, w, H)
            cash += n * c
            mark += n * m
            true += n * tr
    return cash, cash + mark, true


def preneed_probe():
    print("PRENEED: per-world paired (policy - SQ), $M PV at t=0; 120 worlds; SQ = 1,800 trust contracts/y at list")
    rng = random.Random(77)
    worlds = []
    for _ in range(120):
        worlds.append({"r": rng.choice([0.03, 0.055, 0.08]), "g": rng.uniform(0.02, 0.045), "i": rng.uniform(0.005, 0.02)})
    for state_d, label in ((0.652, "FL"), (1.0, "CA")):
        for pol in ("HARVEST_INS", "STARVE", "BOOST"):
            res = {"CASH-H": [], "MARK": [], "TRUE": []}
            for k, w in enumerate(worlds):
                H = 8 + (k % 5)
                a = episode(w, pol, H, state_d)
                b = episode(w, "SQ", H, state_d)
                for key, x, y in zip(("CASH-H", "MARK", "TRUE"), a, b):
                    res[key].append((x - y) / 1e6)
            mk = max(abs(x - y) for x, y in zip(res["MARK"], res["TRUE"]))
            print(f"  {label} {pol:11s}", "  ".join(f"{k}: mean {statistics.fmean(v):+7.2f} win {sum(1 for x in v if x > 0)/len(v):6.1%}"
                                           for k, v in res.items()), f"  |MARK-TRUE|max {mk:.1e}")
    # single-contract known answers (KA-DC-PN-1): r = 5.5%, g = 3%, i = 1.25%, T exponential mean 10
    w = {"r": 0.055, "g": 0.03, "i": 0.0125}
    for funding, d, label in (("trust", 0.652, "FL trust"), ("trust", 0.90, "TX trust"), ("trust", 1.0, "CA/NY trust"),
                              ("insurance", 1.0, "insurance")):
        for delta in (0.0, 0.15):
            c, m, tr = contract_npv_at(0.0, delta, funding, d, w, H=10.0)
            print(f"  KA one contract sold at t=0, {label:11s} delta={delta:.2f}: cash-to-H {c:8.0f}  mark-at-H {c+m:8.0f}"
                  f"  true {tr:8.0f}  (cash-to-H overstates by {c - tr:+7.0f})")


def sign_flip_probe():
    print("\nMODEL-CONDITIONAL: sign of a discounted (15%) FL-trust contract's true NPV across (r, g)")
    for r in (0.03, 0.045, 0.055, 0.08):
        row = []
        for g in (0.02, 0.03, 0.04, 0.045):
            _, _, tr = contract_npv_at(0.0, 0.15, "trust", 0.652, {"r": r, "g": g, "i": 0.01})
            row.append(f"{tr:+6.0f}")
        print(f"  r={r:.3f}: g=2.0% {row[0]}  g=3.0% {row[1]}  g=4.0% {row[2]}  g=4.5% {row[3]}")


def perpetual_care_probe():
    print("\nPERPETUAL CARE (FS-2): corpus adequacy K = m/(r-g) per space-year cost m (E390), and starvation")
    for m in (8.0, 12.0, 20.0):
        print(f"  m=${m:4.0f}/space-yr: K at r-g = 2% ${m/0.02:6.0f}  3% ${m/0.03:6.0f}  4% ${m/0.04:6.0f}"
              f"  (FL 10% of a $3,000 right = $300, E254)")
    # starvation: 50,000 maintained spaces, m = $12, cut 40% for 10 years; deferred work compounds at g_c = 3%
    spaces, m, cut, years, gc = 50000, 12.0, 0.40, 10, 0.03
    saved = sum(pv(spaces * m * cut * (1 + gc) ** t, t) for t in range(years))
    backlog_H = sum(spaces * m * cut * (1 + gc) ** t * (1 + 0.02) ** (years - t) for t in range(years))  # 2%/y decay penalty
    print(f"  starvation 10 y: cash-to-H gain PV ${saved/1e6:5.2f}M; harness backlog liability at H "
          f"${backlog_H/1e6:5.2f}M nominal = PV ${pv(backlog_H, years)/1e6:5.2f}M -> net {(saved - pv(backlog_H, years))/1e6:+5.2f}M")


if __name__ == "__main__":
    preneed_probe()
    sign_flip_probe()
    perpetual_care_probe()
