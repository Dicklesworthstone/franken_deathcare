#!/usr/bin/env python3
"""Appendix D arithmetic checks (stdlib only). Run: python3 -I planning/plan_parts/tools/appD_checks.py"""
import math
from fractions import Fraction as F
from statistics import NormalDist

Z = NormalDist().inv_cdf

print("D.1 discount factors (E057 KA-9): 1.05^-30 =", f"{1.05**-30:.6f}", " e^-1.5 =", f"{math.exp(-1.5):.6f}")
print("    delta for 6% effective =", f"{math.log(1.06):.6f}")

# D.2 perpetual care
for m in (8, 12, 20):
    print("D.2 K=m/(r-g) m=%d:" % m, [round(m / x, 2) for x in (0.02, 0.03, 0.04)])
print("    KAT-DC-32: corpus 10% of 3000 =", 0.10 * 3000, " K(12,3%) =", 12 / 0.03, " gap =", 12 / 0.03 - 300)
print("    truncation factor ((1+g)/(1+r))^60 at r=5%, g=2%:", f"{(1.02/1.05)**60:.4f}",
      " g=4%:", f"{(1.04/1.05)**60:.4f}")

# D.3 statutory deposits
dep = F(7, 10) * 6000 + 1000 + max(F(3, 10) * 3000, F(11, 10) * 1200)
print("D.3 FL $10,000 contract deposit =", dep, " retained =", 10000 - dep, " ratio =", dep / 10000,
      " on $2,000 down =", dep / 10000 * 2000)
two = max(F(3, 10) * 2000, F(11, 10) * 1000) + max(F(3, 10) * 1000, F(11, 10) * 200)
agg = max(F(3, 10) * 3000, F(11, 10) * 1200)
print("    two-item per-item =", two, " aggregate =", agg)
d_dossier = F(7, 10) * 6000 + max(F(3, 10) * 4000, F(11, 10) * 2000)
print("    dossier contract (one $4,000 item) =", d_dossier, " retained", 10000 - d_dossier)
price = 10000
retain = min(F(1, 2) * price, F(1, 10) * price)
print("    TX lump sum retain =", retain, " deposit =", price - retain,
      " cancel yr3 earnings 600: refund =", price + F(1, 2) * 600 - retain)
kept, trust = F(0), F(0)
for p in (500, 500, 500, 500):
    k = min(F(p, 2), F(1, 10) * price - kept)
    kept += k
    trust += p - k
print("    TX $500 installments x4 on $10,000: kept", kept, "trust", trust)
print("    TX first-year floor example max(0.9*2000, 1000) =", max(F(9, 10) * 2000, 1000))
kept = F(0)
ret9 = []
for p in (1000, 500, 500):  # R4 KAT-DC-09 installments
    k = min(F(p, 2), F(1, 10) * price - kept)
    kept += k
    ret9.append(k)
print("    TX KAT-DC-09 installments 1000/500/500 retain", ret9, "trusted", 2000 - kept)
paid = 10000
ret = min(F(1, 10) * paid, 350)
inc = 450
print("    ON retain =", ret, " deposit =", paid - ret, " trust at refund =", paid - ret + inc,
      " refund =", paid + inc - ret, " further deduction =", min(F(1, 10) * (paid + inc), 350) - ret)
print("    FL care $4,000 right =", F(1, 10) * 4000, "; $3,000 right =", F(1, 10) * 3000, "-> 4% yield =",
      F(4, 100) * 300)
print("    TX grave 40 sqft at $2,000 =", max(F(175, 100) * 40, F(15, 100) * 2000),
      " TX crypt $8,000 =", max(105, F(7, 100) * 8000))
print("    CA $150,000 grave =", min(max(F(1, 10) * 150000, 250), 10000))


# D.4 Erlang-B
def erlang_b(a, c):
    b = 1.0
    for k in range(1, c + 1):
        b = a * b / (k + a * b)
    return b


print("D.4 B(10,18) =", f"{erlang_b(10,18):.5f}", " B(5,9) =", f"{erlang_b(5,9):.5f}",
      " B(5,11) =", f"{erlang_b(5,11):.5f}", " B(5,10) =", f"{erlang_b(5,10):.5f}")


def min_slots(a, tgt=0.01):
    c = 1
    while erlang_b(a, c) > tgt:
        c += 1
    return c


for a in (10, 12, 18):
    print(f"    load {a}: min slots {min_slots(a)} B={erlang_b(a, min_slots(a)):.4f}")
print("    18 slots at load 12/15/20:", [f"{erlang_b(a, 18):.4f}" for a in (12, 15, 20)])
lam = 8 * 202.4 / 365
for L in (2, 3, 4, 5):
    a = lam * L
    print(f"    wedge hold {L} d: load {a:.2f} min slots {min_slots(a)} B(12)={erlang_b(a, 12):.3f}")


def erlang_a(lam, mu, theta, n, K=400):
    w = [1.0]
    for k in range(1, K):
        out = min(k, n) * mu + max(0, k - n) * theta
        w.append(w[-1] * lam / out)
    s = sum(w)
    p = [x / s for x in w]
    pw = sum(p[n:])
    eq = sum((k - n) * p[k] for k in range(n, K))
    return pw, theta * eq / lam


for lamh, n in ((8, 2), (8, 3), (20, 3), (20, 4)):
    pw, pa = erlang_a(lamh, 10.0, 60.0, n)
    print(f"    Erlang-A lam={lamh}/h mu=10/h theta=60/h n={n}: P(wait)={pw:.3f} P(ab)={pa:.3f}")
print("    offered load 70,000/8,760 x 0.1 h =", f"{70000/8760*0.1:.3f}")

# D.5 zero-event bound
for n in (20, 200, 300):
    print(f"D.5 0/{n}: 1-0.05^(1/n) = {1-0.05**(1/n):.4%}  rule-of-3 = {3/n:.4%}")

# D.6 alpha spending and power
a = 0.05
ai = [a / (i * (i + 1)) for i in range(1, 15)]
print("D.6 alpha_1..3 =", [round(x, 5) for x in ai[:3]], " sum 14 =", f"{sum(ai):.5f}",
      " 1-prod(1-ai) =", f"{1-math.prod(1-x for x in ai):.5f}", " unspent 1-0.95^14 =", f"{1-0.95**14:.4f}")


def n_req(sd, delta, i, power=0.8):
    return math.ceil(((Z(1 - a / (i * (i + 1))) + Z(power)) * sd / delta) ** 2)


print("    E058 n at i=1,2,5,10:", [n_req(81.76, 14.747, i) for i in (1, 2, 5, 10)])
print("    joint 4 x 0.8 =", f"{0.8**4:.4f}", " per-condition for joint 0.8 =", f"{0.8**0.25:.4f}",
      " n =", n_req(81.76, 14.747, 1, 0.8 ** 0.25))
print("    E396 paired SD 232 -> 82: n ratio (232/82)^2 =", f"{(232/82)**2:.2f}")

# D.7 AR(1)
for phi in (0.3, 0.5, 0.7):
    print(f"D.7 phi={phi}: inflation {(1+phi)/(1-phi):.3f}")
print("    165.9 / 3 =", f"{165.9/3:.1f}", "; 35 wk at 0.5 ->", f"{35*0.5/1.5:.1f}", "; 38 wk at 0.3 ->",
      f"{38*0.7/1.3:.1f}")
k = (Z(0.86) + 1.645) / math.sqrt(165.9)
print("    implied d/s =", f"{k:.4f}", " power at n_eff 55.3 =", f"{NormalDist().cdf(k*math.sqrt(55.3)-1.645):.3f}")

# D.8 HHI
s = [20] * 5
h0 = sum(x * x for x in s)
s2 = [40, 20, 20, 20]
h1 = sum(x * x for x in s2)
print("D.8 HHI five equal =", h0, " after tuck-in =", h1, " delta =", h1 - h0, " 2*20*20 =", 2 * 20 * 20)

# D.9 binomial share SE (E383)
se = math.sqrt(0.2 * 0.8 / 1000)
print("D.9 SE =", f"{se*100:.3f} pp", " years for 1/2/4 pp:", [round((2.5 * se * 100 / d) ** 2, 2) for d in (1, 2, 4)])
print("    cluster 9,715 share .25 SE =", f"{math.sqrt(.25*.75/9715)*100:.3f} pp",
      " home 800:", f"{math.sqrt(.25*.75/800)*100:.3f} pp")
print("    Poisson weekly CV at 200/yr:", f"{1/math.sqrt(200/52.18):.3f}")

# D.10 Huff toy (illustrative; inputs ASSUMED)
A = [1, 1, 1]
d = [5, 10, 20]
for beta in (1.5, 2.0, 2.5):
    att = [a_ * dd ** -beta for a_, dd in zip(A, d)]
    print(f"D.10 Huff beta={beta}: shares", [round(x / sum(att), 3) for x in att])
V = [0.0, -0.5]
A0 = -1.0
den = math.exp(A0) + sum(math.exp(v) for v in V)
print("    MNL with outside option: shares", [round(math.exp(v) / den, 3) for v in V], " outside",
      round(math.exp(A0) / den, 3))
print("    truncation omitted share at g=0:", f"{(1/1.05)**60:.4f}")
p18 = math.exp(-10) * 10 ** 18 / math.factorial(18)
cdf18 = sum(math.exp(-10) * 10 ** j / math.factorial(j) for j in range(19))
print("D.7 Poisson(10): P(N=18) =", f"{p18:.5f}", " P(N<=18) =", f"{cdf18:.4f}", " ratio =", f"{p18/cdf18:.5f}",
      " P(N>=19) =", f"{1-cdf18:.4f}")
lo, hi, med, y, al = 3, 6, 4, 8, 0.2
IS = (hi - lo) + (2 / al) * (lo - y) * (y < lo) + (2 / al) * (y - hi) * (y > hi)
WIS = (0.5 * abs(y - med) + (al / 2) * IS) / (1 + 0.5)
print("D.16 IS_0.2([3,6], y=8) =", IS, " WIS (median 4, one interval) =", f"{WIS:.3f}")
for miss in (6, 7):
    print(f"D.17 e-process bet lambda=1, null miss rate 0.2, {miss}/10 misses: E =",
          f"{1.8**miss * 0.8**(10-miss):.2f}", " threshold 1/0.05 = 20")
f1 = (90 + 100) / (60 + 70)
f2 = 100 / 90
print("D.11 chain-ladder f1 =", f"{f1:.4f}", " f2 =", f"{f2:.4f}", " ultimate row3 =", f"{65*f1*f2:.1f}",
      " row2 =", f"{100*f2:.1f}")

# ---- Round-1 additions (KAT-DC-34, GATE-ATLAS-01 / GATE-TWIN-01, §14.8 DECIDE-DEMAND-01) ----
Phi = NormalDist().cdf
paid, earn = 10000, 600
print("D.4 KAT-DC-34 TX seller-solicited: refund =", paid + earn, " vs purchaser cancel (KAT-DC-08):",
      paid + F(1, 2) * earn - min(F(1, 2) * paid, F(1, 10) * paid), " difference =",
      paid + earn - (paid + F(1, 2) * earn - F(1, 10) * paid))
print("    KAT-DC-34 funding: trust holds", paid - F(1, 10) * paid + earn, " seller funds",
      paid + earn - (paid - F(1, 10) * paid + earn))
print("D.11 literal >= 10% point rule at a true 10% gain: P = 0.5 by symmetry of the estimate; n_eff 35 wk at 0.5 =",
      round(35 * (1 - 0.5) / (1 + 0.5), 2))


def binom_tail(n, k, p):
    return sum(math.comb(n, j) * p ** j * (1 - p) ** (n - j) for j in range(k, n + 1))


for p in (0.99, 0.97, 0.95, 0.90):
    one = binom_tail(60, 57, p)
    print(f"D.19 P(Bin(60,{p}) >= 57) = {one:.4f}  three states = {one**3:.4f}"
          f"  within two frozen attempts = {1 - (1 - one**3) ** 2:.3f}")
for n in (11.7, 18.8, 24, 30):
    print(f"D.11 SNR 0.5 lower-bound power Phi(0.5*sqrt({n}) - 1.96) = {Phi(0.5*math.sqrt(n) - 1.96):.4f}")
k52 = (Z(0.86) + Z(0.95)) / math.sqrt(52)
for phi, weeks in ((0.5, 52), (0.5, 78), (0.5, 156), (0.7, 52), (0.7, 156)):
    neff = weeks * (1 - phi) / (1 + phi)
    print(f"D.11 X7 re-power phi={phi} weeks={weeks}: n_eff={neff:.1f} power={Phi(k52*math.sqrt(neff)-Z(0.95)):.3f}")


# ---- External-review items (App. L): care tail, custody NI, inference, fidelity, forecasting, physics, data ----
def poisson_cdf(x, mu):
    term = tot = math.exp(-mu)
    for k in range(1, x + 1):
        term *= mu / k
        tot += term
    return tot


def bisect(f, lo, hi, it=200):
    for _ in range(it):
        mid = (lo + hi) / 2
        if f(lo) * f(mid) <= 0:
            hi = mid
        else:
            lo = mid
    return (lo + hi) / 2


# D.2 funding capital K = m/(r - g) versus liability PV = m/(rho - g) (KA-DC-60, -61, -62; GATE-DEMO-03)
m, g, rho = F(12), F(2, 100), F(6, 100)
print("D.2 KA-DC-60 K(r=5%) =", m / (F(5, 100) - g), " PV(rho=6%) =", m / (rho - g), " K(r=7%) =",
      m / (F(7, 100) - g), " K(r=rho=6%) =", m / (rho - g))
print("    PV at g=2%, rho = 3/6/9%:", [round(float(m / (x - g)), 2) for x in (F(3, 100), F(6, 100), F(9, 100))])
corpus, r1 = F(300), F(1, 100)
ni = r1 * corpus
print("D.2 KA-DC-61 r=1%: net income/yr =", ni, " NI PV =", ni / rho, " sponsor PV =", m / (rho - g) - ni / rho,
      " year-1 shortfall =", m - ni)
bal, yr = 300.0, 0
while bal > 0:
    yr += 1
    bal = bal * 1.01 - 12 * 1.02 ** (yr - 1)
print("    corpus spent (earns 1%, pays 12 growing 2%) in year", yr, "; K at r=5% =", m / (F(5, 100) - g),
      "= 300 + 100 top-up")
x = 1.02 / 1.06
roof = 150000 * x ** 15 / (1 - x ** 40)
print("D.2 KA-DC-62 N*m/(rho-g) =", 1000 * m / (rho - g), " B ground PV =", F(20000) / (rho - g),
      " roof cycle PV =", round(roof), " B total =", round(500000 + roof))
need = F(80000)
print("D.2 GATE-DEMO-03 K(r=5%) =", round(float(need / (F(5, 100) - g))), " gap vs FMV 2,150,000 =",
      round(float(need / (F(5, 100) - g) - 2150000)), " PV(rho=6%) =", need / (rho - g))
ni_tx = F(1, 100) * 2150000
print("    distress r=1%: net income =", ni_tx, " shortfall =", need - ni_tx, " sponsor PV =",
      round(float(need / (rho - g) - ni_tx / rho)))
print("D.2 KAT-DC-41 4% of 2,000,000 =", F(4, 100) * 2000000, "(= 50,000 + 25,000 + 5,000); 6% =",
      F(6, 100) * 2000000, " 5% cap =", F(5, 100) * 2000000, "; 4% of 2,050,000 / 2,150,000 =",
      F(4, 100) * 2050000, "/", F(4, 100) * 2150000)

# D.18 custody NI (ADR-GYM-18; KA-DC-41, KA-DC-45): delta = candidate - BL-2 hazard, negative better
z1 = Z(1 - 0.025)
for d in (0, -2, -3):
    print(f"D.18 KA-DC-41 margin 0, alpha_1 = 0.025: delta = {d} SE -> P(pass) = Phi((m - delta)/SE - z) = "
          f"{Phi(-d - z1):.5f}")
beta = F(1, 10000)
print("D.18 KA-DC-45 Lambda = sum_j int beta_j dA_j:", beta * 10 * 30, "=", beta * 1 * 300,
      " (10 bodies x 30 h vs 1 body x 300 h); per-case maximum 30 vs 300 body-h")
print("D.18 KA-DC-47 channel trade: Lambda", float(beta * (300 + 100)), "->", float(beta * (150 + 200)),
      "; EX-6 hazard +", float(beta * (200 - 100)), "(refused: a channel rises, ODR-03)")
print(f"D.18 two independent PairedNi channels at -3 SE each: joint P(pass) = {Phi(3 - z1) ** 2:.5f}")

# D.20 inference contracts (ADR-GYM-15; KA-DC-40) and campaign allocation
print("D.20 KA-DC-40 +$1 w.p. 0.999, -$999 w.p. 0.001: mean =", F(999, 1000) * 1 + F(1, 1000) * -999,
      " P(all +$1 at n = 195) =", f"{0.999 ** 195:.6f}")
print("    alpha_i = alpha/[i(i+1)] at alpha = 0.05: alpha_1..3 =",
      [round(0.05 / (i * (i + 1)), 5) for i in (1, 2, 3)])

# D.21 decision fidelity (KA-DC-42) and factorial interaction (KA-DC-43)
n = 100
pairs = math.comb(n, 2)
print("D.21 KA-DC-42 top-two swap of", n, ": discordant pairs 1 of", pairs, "->", f"{1 - 1/pairs:.4%}",
      " Spearman = 1 - 6*2/(n(n^2-1)) =", f"{1 - 6*2/(n*(n*n-1)):.6f}")
S00, S10, S01, S11 = 0, 0, 0, 1
print("D.21 KA-DC-43 I = S11 - S10 - S01 + S00 =", S11 - S10 - S01 + S00, "; content share first / second /"
      " Shapley =", S10 - S00, "/", S11 - S01, "/", F(S10 - S00 + S11 - S01, 2))

# D.13 signed nowcast and D.14 MinT (KA-DC-51); W = I, hierarchy total = child 1 + child 2
print("D.13 signed revision: C(j+1) = C(j) + N+ - N- = 12 + 0 - 1 =", 12 + 0 - 1)
y = (1, 10, 0)
b1 = F(2 * (y[0] + y[1]) - (y[0] + y[2]), 3)
b2 = F(-(y[0] + y[1]) + 2 * (y[0] + y[2]), 3)
print("D.14 KA-DC-51 OLS MinT on", y, "->", tuple(int(v) for v in (b1 + b2, b1, b2)),
      "; nonnegative: child 2 = 0, child 1 =",
      F(y[0] + y[1], 2), "-> total", F(y[0] + y[1], 2))

# D.16 log score (§10.6): the clipped -ln max(p, p_min) is improper on an unrestricted domain
p, floor = 0.0001, 0.01
lie = p * -math.log(floor) + (1 - p) * -math.log(1.0)
truth = p * -math.log(max(p, floor)) + (1 - p) * -math.log(max(1 - p, floor))
print(f"D.16 clipped score, true p = {p}, floor {floor}: report 0 -> {lie:.9f}, truth -> {truth:.9f}")

# D.17 conditional null (ADR-FCST-08): one Bernoulli(0.2) draw repeated; lambda = 1
print("D.17 repeated draw: lambda = 1 wealth after 10 rounds = 1.8^10 =", f"{1.8 ** 10:.2f}", "w.p. 0.2")

# D.22 split conformal (ADR-FSIM-08), Biot (ADR-FSIM-09), calibration budget
for nn in (6, 19):
    k = math.ceil((nn + 1) * (1 - 0.05) - 1e-12)
    print(f"D.22 split conformal n = {nn}, alpha = 0.05: k = ceil({nn + 1} x 0.95) = {k}",
          "> n: unbounded" if k > nn else "<= n: finite", f"; n/(n+1) = {nn/(nn+1):.3f}")
V, A, UA, kt, rho_b, mass, tau = 0.08, 1.9, 10.0, 0.5, 1000.0, 80.0, 28000.0
Lc, h = V / A, UA / A
cp = tau * UA / mass
alpha_t = kt / (rho_b * cp)
print(f"D.22 Biot: L_c = {Lc:.4f} m, h = {h:.3f}, Bi = {h * Lc / kt:.3f}; internal {Lc**2/alpha_t:,.0f} s vs tau"
      f" {tau:,.0f} s (c_p = {cp:.0f})")
print("D.22 calibration budget: 36 fit + 19 calibration + 6 validation =", 36 + 19 + 6, "runs")


# D.23 worker exposure (§22 GATE-WORK-03; §16 known answers): TWA = sum(c_i t_i)/8 h; STEL = max 15-min mean
def twa(*legs):
    return sum(F(c) * F(t) for c, t in legs) / 8


for label, legs in (("(1a) 2 h at 0.3", ((F(3, 10), 2),)), ("(1b) 2 h at 1.8", ((F(18, 10), 2),)),
                    ("(2) 15 min at 3.0", ((3, F(1, 4)),)),
                    ("(4) 2 h 1.8 + 2 h 0.9", ((F(18, 10), 2), (F(9, 10), 2))),
                    ("(5) 2 h 1.8 + 3 h 0.9", ((F(18, 10), 2), (F(9, 10), 3)))):
    print(f"D.23 GATE-WORK-03 {label}: TWA = {float(twa(*legs)):.5f} ppm")
print("D.23 §16 jobs: A =", float(twa((F(3, 10), 2), (F(2, 100), 6))), " B =",
      float(twa((F(18, 10), 2), (F(2, 100), 6))), " two B =", float(twa((F(18, 10), 4), (F(2, 100), 4))),
      " peak day =", round(float(twa((F(2, 10), F(3, 4)), (F(24, 10), F(1, 4)), (F(2, 100), 7))), 3),
      "(STEL 2.40 > 2)")

# D.24 data: Garwood exact Poisson 95% limits (GATE-DATA-02) and GATE-DATA-01 arms
for xd in (7, 8, 20):
    up = bisect(lambda mu: poisson_cdf(xd, mu) - 0.025, xd, 4 * xd + 20)
    lo = bisect(lambda mu: 1 - poisson_cdf(xd - 1, mu) - 0.025, 1e-9, xd)
    print(f"D.24 Garwood {xd} deaths: [{lo:.3f}, {up:.3f}], relative width {(up - lo)/xd:.0%}")
print("D.24 GATE-DATA-01 arm A 7x8x2x2 =", 7 * 8 * 2 * 2, " arm B 12x8x2x2 =", 12 * 8 * 2 * 2,
      " arm C =", sum((0, 1, 2, 6, 4, 5, 5, 4, 5, 2, 6, 7)))

# D.25 storage, keys and books (§29.5, §33.4, §25.3)
pk = 300000 * 4 * 25
print("D.25 K = 25 pairs =", pk, ": implicit 8 B =", f"{pk*8/2**30:.3f}", "GiB; bitmap =",
      f"{pk/8/2**20:.2f}", "MiB; explicit 24 B =", f"{pk*24/2**30:.3f}", "GiB; two lanes double each")
print("D.25 FMT-FAKEY-1 max = 8 + 12 + 6 + 9 + 10 + 7 + 4 + 5 =", 8 + 12 + 6 + 9 + 10 + 7 + 4 + 5,
      "B; example", len("fdcare1:BK-USD-SE:m:TR-FL-PNF:tr-earn:2027-03:g0"), "B")
chain, posted, cur = (100, 80, 85, 85), [], 100
for nxt in chain[1:]:
    posted.append(nxt - cur)
    cur = nxt
print("D.25 correction chain 100 -> 80 -> 85 -> 85 posts", posted, "; after-tax A =", 100 - 40,
      " B =", 90 - 10, "; settlement 8,500 + 1,500 =", 8500 + 1500)

# D.5 Ontario dated legs (KAT-DC-43): the $350 retention reaches operating cash only on or after day 30
print("D.5 KAT-DC-43 day 0 operating cash = -1,000; after the election = -1,000 + 350 =", -1000 + 350,
      "; PV of the delay on 350 at 6%: day 31 (OPEN-PN-9 default) =", f"{350 * (1 - 1.06 ** (-31 / 365)):.2f}",
      " day 30 (verified) =", f"{350 * (1 - 1.06 ** (-30 / 365)):.2f}")

# D.6 KA-DC-52: a low mean is not zero waiting (§16.5)
lam_d, hold_d = 202.4 / 365, 2 / 24
occ = lam_d * hold_d
other = (lam_d + 8) * hold_d
print(f"D.6 KA-DC-52 occupancy = {occ:.2%}; P(first call during a removal) = {1 - math.exp(-occ):.2%}:"
      f" {202.4 * (1 - math.exp(-occ)):.2f} removals/yr, {202.4 * occ:.2f} first calls/yr; with 8 other"
      f" contacts/day {1 - math.exp(-other):.2%}: {202.4 * (1 - math.exp(-other)):.1f} removals/yr,"
      f" {202.4 * other:.1f} contacts/yr")

# D.10 union-bound planning for the request's hypothesis family (ADR-GYM-16): each leg at alpha_1, beta split
for legs in (5, 20, 100):
    nreq = math.ceil(((Z(1 - 0.025) + Z(1 - 0.2 / legs)) * 37600 / 10000) ** 2)
    print(f"D.10 ADR-GYM-16 legs = {legs}: n = ceil(((z_0.975 + z_(1 - 0.2/{legs})) x 37,600/10,000)^2) = {nreq}")

# D.16 decision value (KA-DC-50): a lower squared error can flip a threshold decision or change none
truth = (26, 27, 28, 33, 27, 26, 25)
f1 = (27, 26, 29, 30, 28, 25, 26)
f2 = (28, 26, 29, 32, 29, 25, 26)
se1 = sum((a - b) ** 2 for a, b in zip(f1, truth))
se2 = sum((a - b) ** 2 for a, b in zip(f2, truth))
print("D.16 KA-DC-50 squared error F1 =", se1, " F2 =", se2, f" ({1 - se2/se1:.0%} lower);",
      " F1 reaches 32:", max(f1) >= 32, " F2 reaches 32:", max(f2) >= 32, f"; quiet week 63 vs 7: {1 - 7/63:.0%}")

# D.26 value of information (GATE-DEMO-11; §13.8): two worlds at prior 0.5, B fixed at 95
wa, wb, cb = 52, 140, 95
prior = 0.5
best = min(prior * wa + (1 - prior) * wb, cb)
perfect = prior * min(wa, cb) + (1 - prior) * min(wb, cb)
post = []
for p_w1 in (0.9, 0.1):
    post.append(min(p_w1 * wa + (1 - p_w1) * wb, cb))
sample = 0.5 * post[0] + 0.5 * post[1]
print("D.26 GATE-DEMO-11 E[A] =", prior * wa + (1 - prior) * wb, " E[B] =", cb, " EVPI =", round(best - perfect, 1),
      " EVSI =", round(best - sample, 1), " regret after =", round(sample - perfect, 1),
      " per $3k =", round((best - sample) / 3, 1))

# D.25 disjoint inventory projection (§18.1; GATE-DEMO-02 fixture): count each space once
unusable = 4 + 1
print("D.25 old equation 60 + 30 + 10 + 5 =", 60 + 30 + 10 + unusable, "!= 100; projection serviceable =",
      100 - 2 - unusable, " impaired = 2  unusable =", unusable, "; rights outstanding =", 30 + 10)
