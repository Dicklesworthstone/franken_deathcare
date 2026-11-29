#!/usr/bin/env python3
"""B3 PROBE P1b -- paired value of human-gate (authorization) latency vs the agent's closed-loop control value.
Reuses PROBE P1's model and tuned arms; same world seeds, only mu_auth scaled (CRN). Run: python3 -I b3_p1b_auth_latency.py"""
import os, sys, statistics
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import b3_p1_custody_queue as m

INF = 10 ** 9
ol = m.OpenLoop(4, set())
cl = m.ClosedLoop(6, INF, 12, 32)
seeds = range(5000, 5200)
res = {}
for scale in (0.5, 1.0, 2.0):
    rows = []
    for s in seeds:
        w = m.make_world(s)
        w["mu_auth"] *= scale
        ex = m.exogenous(s, w)
        rows.append((m.simulate(ex, ol)["net"], m.simulate(ex, cl)["net"], m.simulate(ex, m.BL0())["net"]))
    res[scale] = rows
for scale in (0.5, 2.0):
    d_cl = [a[1] - b[1] for a, b in zip(res[scale], res[1.0])]
    print(f"mu_auth x{scale}: CL net cost change {statistics.fmean(d_cl):+9.0f} $/yr (SD {statistics.stdev(d_cl):7.0f})")
ctrl = [a[1] - a[0] for a in res[1.0]]
print(f"closed-loop control value (CL - BL4) at x1.0: {statistics.fmean(ctrl):+9.0f} $/yr")
print(f"occupancy-driven: mean own-case authorization delay x1.0 = 1 + mu_auth ~ {1 + 1.2:.1f} d (mu_auth ~ U(0.8,1.6))")
