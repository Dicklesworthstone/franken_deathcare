#!/usr/bin/env python3
"""B3 PROBE P4 -- power register, rare-event measurability, decision counts and compute/LLM cost (Fermi).
Inputs are labelled; outputs are arithmetic. Run: python3 -I b3_p4_power_cost.py"""
import math
from statistics import NormalDist

Z = NormalDist().inv_cdf
ALPHA = 0.05


def alpha_i(i):
    return ALPHA / (i * (i + 1))      # E058 alpha spending


def n_req(sd, delta, i, power=0.80):
    return math.ceil(((Z(1 - alpha_i(i)) + Z(power)) * sd / delta) ** 2)


print("(a) POWER REGISTER for an FS-1 operations-tier claim, paired SD from PROBE P1 (CS class): SD = $37,600/yr")
for delta in (41000, 20000, 10000, 5000):
    row = "  ".join(f"i={i}: n={n_req(37600, delta, i):5d}" for i in (1, 2, 5, 10))
    print(f"  Delta ${delta:>6,}/yr ({delta/17.098e6:.2%} of FS-1 revenue): {row}")
k = 5
p_each = 0.80
print(f"  joint power over {k} conditions at 80% each = {p_each**k:.3f}; per-condition power for joint 0.80 = {0.8**(1/k):.3f}")
pj = 0.8 ** (1 / k)
print(f"  -> n per condition for joint 80% at Delta $10k, i=1: {n_req(37600, 10000, 1, pj)}")

print("\n(b) RARE CATASTROPHE MEASURABILITY (custody/storage scandal rate 1.5e-4 .. 4.0e-4 per provider-year, E305)")
for rate in (1.5e-4, 4.0e-4):
    py_rule3 = 3.0 / rate
    print(f"  rate {rate:.1e}: provider-years to expect ONE event {1/rate:8.0f}; zero-event 95% bound needs {py_rule3:8.0f}")
fs1_py = 12 * 10
print(f"  FS-1 episode = 12 homes x 10 y = {fs1_py} provider-years -> expected events {fs1_py*1.5e-4:.3f}..{fs1_py*4e-4:.3f}")
# detect a doubling of the rate with a one-sided Poisson test at alpha 0.025, power 0.8: n*rate*(ratio) ...
for rate in (1.5e-4, 4.0e-4):
    # normal approx on counts: need (sqrt(2*mu0) - sqrt(mu0))... use the variance-stabilised form
    mu0_needed = ((Z(0.975) + Z(0.80)) / (2 * (math.sqrt(2) - 1))) ** 2
    print(f"  detect a 2x rate rise (alpha .025, power .8): baseline count needed ~{mu0_needed:.1f} -> "
          f"{mu0_needed/rate:,.0f} provider-years ({mu0_needed/rate/15400:.1f} years of the whole US industry, E237 15,401 homes)")
print("  -> outcome scoring of custody integrity is infeasible in reality, and in Sim the rate is an ASSUMPTION;")
print("     custody must be structural: unrepresentable acts + conservation law + exposure counts (handoffs).")

print("\n(c) DECISION COUNTS AND KERNEL COST per 10-year episode (ASSUMED 12 events per case, E306 sequence)")
cases = {"FS-1": 12 * 241.5, "FS-3 (SCI-scale)": 358621}
for name, c in cases.items():
    ev = c * 12 * 10
    days = 3650
    dec = days * (20 if name == "FS-1" else 20 * 150)
    trans = ev + dec
    for us in (2, 10):
        sec = trans * us * 1e-6
        print(f"  {name:17s}: {c:9,.0f} cases/y; transitions {trans/1e6:7.2f}M; at {us:2d} us/transition {sec:8.1f} s/episode")
req_eps = 391 * 5 * 6
print(f"  confirmation request = 391 pairs x 5 conditions x 6 arms = {req_eps:,} episodes")
for name, c in cases.items():
    trans = c * 12 * 10 + 3650 * (20 if name == 'FS-1' else 3000)
    lo, hi = trans * 2e-6 * req_eps / 3600, trans * 10e-6 * req_eps / 3600
    print(f"  {name:17s}: {lo:9.1f} .. {hi:9.1f} core-hours per request (forestry GATE-GYM-COST-01 cap 22.4, E052/R1 3.12)")
fs2_tr = 80 * 12 * 40      # 80 years monthly, 40 sections/features decisions
print(f"  FS-2 (80 y, monthly, ~40 sections): {fs2_tr:,} decision transitions -> negligible kernel cost; "
      f"the cost is the truth-member continuation tables")

print("\n(d) LLM-IN-THE-LOOP COST per confirmation request (E052: 6,000 calls ~ 33-100 h and $300-3,000)")
per_call_s = (33 * 3600 / 6000, 100 * 3600 / 6000)
per_call_usd = (300 / 6000, 3000 / 6000)
for tier, calls in (("company tier, quarterly", 40), ("company tier, monthly", 120), ("cluster tier, weekly", 520)):
    tot = calls * req_eps
    print(f"  {tier:24s}: {calls:4d} calls/episode x {req_eps:,} = {tot:>10,} calls -> "
          f"{tot*per_call_s[0]/3600:8,.0f}-{tot*per_call_s[1]/3600:8,.0f} h, ${tot*per_call_usd[0]:>9,.0f}-${tot*per_call_usd[1]:>10,.0f}")
for n in (200, 400):
    print(f"  decomposable class (one intake call / GPL question per unit), n={n} units x 2 arms: "
          f"{2*n} calls -> {2*n*per_call_s[0]/3600:4.1f}-{2*n*per_call_s[1]/3600:4.1f} h, ${2*n*per_call_usd[0]:5.0f}-${2*n*per_call_usd[1]:5.0f}")

print("\n(e) HUMAN-GATED ACTS in the FS-1 critical path (E399 table; per-case counts ASSUMED)")
own_crem = 12 * 241.5 * 0.60
burial = 12 * 241.5 * 0.40
acts_crem = 7   # accept case, verify identity, sign custody x3 (removal, hub, crematory), authorize cremation, release cremains
acts_bur = 6    # accept case, verify identity, sign custody x2, authorize interment, release to grave
tot = own_crem * acts_crem + burial * acts_bur
print(f"  cremation {own_crem:,.0f}/y x {acts_crem} + burial {burial:,.0f}/y x {acts_bur} = {tot:,.0f} human-gated acts/y "
      f"= {tot/365:.0f} per day across the cluster")
for minutes in (3, 8):
    print(f"  at {minutes} min/act: {tot*minutes/60:,.0f} licensed-staff hours/y "
          f"(= {tot*minutes/60/2080:.1f} FTE); agent value here = minutes saved per act, never acts removed")

print("\n(f) FORECAST LANE resolutions per year (bridge to reality; counts ASSUMED from E321-E327, E361, E345)")
streams = [("WONDER provisional county x month deaths, 5 metro counties", 60, "~2-3 months to 94% complete (E380)"),
           ("StatCan weekly deaths by province x age group (one province, 5 age bands)", 260, "~2 months (E377)"),
           ("SCI + Carriage quarterly KPIs (6 each)", 48, "~4 weeks after quarter end (E377)"),
           ("CPI SEGD02 funeral expenses, monthly", 12, "~2 weeks"),
           ("Texas crematory annual counts (top 20 sites)", 20, "~11 months (E345)")]
tot = 0
for name, n, lag in streams:
    tot += n
    print(f"  {n:4d}/y  {name}  [{lag}]")
for sd_ratio in (0.3, 0.5):
    n = math.ceil(((Z(0.975) + Z(0.8)) * sd_ratio / 0.10) ** 2)
    print(f"  to detect a 10% mean skill gain (paired relative-score SD {sd_ratio}, ASSUMED): n = {n} resolutions "
          f"= {n/tot:.1f} years of these streams (before autocorrelation; n_eff < n)")
