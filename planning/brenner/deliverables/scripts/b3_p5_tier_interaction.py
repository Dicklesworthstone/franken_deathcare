#!/usr/bin/env python3
"""B3 PROBE P5 -- tier interaction (BET-GYM-4 analogue) on PROBE P1's model, paired 2x2 factorial.
Factor U (upstream / commercial tier): trade-offer rate x1 vs x2 (e.g. a company-tier decision that wins a
competitor's trade work). Factor O (operations tier): BL4 open-loop vs CL closed-loop (both tuned at x1).
Same 200 world seeds in all four cells (CRN). Reports cell means, effects and the interaction's share of the
between-cell sum of squares, plus rank preservation per world. Run: python3 -I b3_p5_tier_interaction.py"""
import os, sys, statistics
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import b3_p1_custody_queue as m

INF = 10 ** 9
arms = {"BL4": m.OpenLoop(4, set()), "CL": m.ClosedLoop(6, INF, 12, 32)}
cells = {}
for u in (1.0, 2.0):
    for name, pol in arms.items():
        vals = []
        for s in range(5000, 5200):
            w = m.make_world(s)
            w["lam_tr"] *= u
            vals.append(-m.simulate(m.exogenous(s, w), pol)["net"])   # value = -net cost
        cells[(u, name)] = vals
mean = {k: statistics.fmean(v) for k, v in cells.items()}
for k, v in mean.items():
    print(f"  U=x{k[0]:.0f} O={k[1]:4s}: mean value {v:10.0f} $/yr")
g = statistics.fmean(mean.values())
A = (mean[(2.0, 'BL4')] + mean[(2.0, 'CL')] - mean[(1.0, 'BL4')] - mean[(1.0, 'CL')]) / 2
B = (mean[(1.0, 'CL')] + mean[(2.0, 'CL')] - mean[(1.0, 'BL4')] - mean[(2.0, 'BL4')]) / 2
AB = (mean[(2.0, 'CL')] - mean[(2.0, 'BL4')] - (mean[(1.0, 'CL')] - mean[(1.0, 'BL4')])) / 2
ss = {"U main": A * A, "O main": B * B, "UxO": AB * AB}
tot = sum(ss.values())
for k, v in ss.items():
    print(f"  {k:7s} effect^2 share of between-cell SS: {v/tot:6.1%}")
pres = sum(1 for i in range(200) if (cells[(1.0, 'CL')][i] > cells[(1.0, 'BL4')][i]) == (cells[(2.0, 'CL')][i] > cells[(2.0, 'BL4')][i])) / 200
print(f"  per-world rank of CL vs BL4 preserved across U: {pres:.1%}")
print(f"  CL - BL4 at x1: {mean[(1.0,'CL')]-mean[(1.0,'BL4')]:+.0f};  at x2: {mean[(2.0,'CL')]-mean[(2.0,'BL4')]:+.0f}")
