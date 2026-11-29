#!/usr/bin/env python3
"""B3 known answers in closed form (pinned before code). Run: python3 -I b3_ka_closed_forms.py"""
import math
P0, d, k, rho, r, g, lam = 6711.0, 0.652, 0.20, 0.06, 0.055, 0.03, 0.1
# KA-DC-6: one FL trust contract sold at t=0, T ~ Exp(lam): E[PV] = sale + a*lam/(lam+ln(1+rho)-ln(1+r)) - c*lam/(lam+ln(1+rho)-ln(1+g))
a, c = d * P0, 0.80 * P0
sale = (1 - d) * P0 - k * P0
ev = sale + a * lam / (lam + math.log(1 + rho) - math.log(1 + r)) - c * lam / (lam + math.log(1 + rho) - math.log(1 + g))
print(f"KA-DC-6 run-off mark, FL trust, list price: sale cash {sale:.2f}; E[PV] = {ev:.2f}")
# cash-to-H share at H=10: only deaths before H counted
def part(rate_grow, H):
    q = lam + math.log(1 + rho) - math.log(1 + rate_grow)
    return lam / q * (1 - math.exp(-q * H))
cash_H = sale + a * part(r, 10) - c * part(g, 10)
print(f"KA-DC-6b cash-to-H (H=10) for the same contract = {cash_H:.2f}  (the mark adds {ev - cash_H:.2f})")
# KA-DC-7: fraction of double-sale liability discovered before H, sales uniform on [0,10], H=10, at-need share 0.14,
# preneed discovery after Exp(mean 15 y)
H, s_pre, m = 10.0, 0.86, 15.0
frac = (1 - s_pre) + s_pre * (1 - (m / H) * (1 - math.exp(-H / m)))
print(f"KA-DC-7 latent double-sale liability visible to cash-to-H: {frac:.4f} (hidden {1-frac:.4f})")
# terminal share Fermi for FS-1 (ASSUMED): revenue 17.1M, margin 20%, growth 0, discount 6%, H=10
cf = 17.098e6 * 0.20
pv_cash = sum(cf / (1 + rho) ** (t + 0.5) for t in range(10))
pv_term = (cf / rho) / (1 + rho) ** 10
print(f"FS-1 terminal share (going concern only, ASSUMED 20% margin, 0 growth): {pv_term/(pv_cash+pv_term):.1%}")
