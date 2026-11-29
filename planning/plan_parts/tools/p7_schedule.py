#!/usr/bin/env python3
"""P7 helper: resource-constrained duration ranges per milestone from the §41 bead graph (§39.1, R09).

Usage (from planning/plan_parts):
  python3 -I tools/p7_schedule.py [FILE] [--scenario base|scarce-humans]
FILE defaults to P7_lead.md. Reads beads with p7_dag.parse (no second parser). For each milestone it prints the
bead count, the human-performed ([H]) count, the number of beads on the global longest path, and a working-day
range = max(critical chain, work / workers) × (1 + integration share), lower with the low assumptions and upper
with the high ones. Every assumption is in ASSUMED below and is printed with the result; changing one changes the
range, which is the point (a verifier absence or a single human build operator moves the forecast). Read-only.
"""
import os
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import p7_dag as D  # noqa: E402

# ASSUMED (§39.1 table): durations in working days; workers are concurrent bead builders.
ASSUMED = {
    "agent_bead_days": (1.0, 3.0),        # one agent-built bead, including its acceptance test
    "human_bead_days": (2.0, 10.0),       # one [H] bead: owner, verifier, red team, reviewers, operator
    "integration_share": (0.15, 0.30),    # cross-package rework and walking-skeleton breakage
    "workers": {"M0": 4, "M1": 6, "M2": 6, "M3": 4, "M4": 4},
    "window_days": {"M0": 63, "M1": 63, "M2": 126, "M3": 126, "M4": 126},  # 21 working days per month
}
SCENARIOS = {
    "base": {},
    # scarce humans: the verifier, red team, reviewers and owner answer slowly (verifier hours, OPEN-LAW-5)
    "scarce-humans": {"human_bead_days": (5.0, 20.0)},
}


def longest_path(beads, order):
    best, prev = {}, {}
    for b in order:
        deps = beads[b]["deps"]
        if deps:
            p = max(deps, key=lambda d: best[d])
            best[b], prev[b] = best[p] + 1, p
        else:
            best[b], prev[b] = 1, None
    end = max(best, key=best.get)
    path = []
    while end:
        path.append(end)
        end = prev[end]
    return path[::-1]


def main(argv):
    scen = "base"
    if "--scenario" in argv:
        scen = argv[argv.index("--scenario") + 1]
    args = [a for a in argv if not a.startswith("--") and a != scen]
    path = args[0] if args else os.path.join(D.HERE, "P7_lead.md")
    a = dict(ASSUMED)
    a.update(SCENARIOS[scen])
    beads, order, _wps, errors, _decl = D.parse(path)
    if errors:
        print("p7_dag reports errors; fix them first")
        return 1
    topo, indeg = [], {b: len(beads[b]["deps"]) for b in beads}
    kids = defaultdict(list)
    for b in beads:
        for d in beads[b]["deps"]:
            kids[d].append(b)
    ready = sorted(b for b in beads if indeg[b] == 0)
    while ready:
        b = ready.pop(0)
        topo.append(b)
        for k in kids[b]:
            indeg[k] -= 1
            if indeg[k] == 0:
                ready.append(k)
    lp = set(longest_path(beads, topo))
    print("scenario:", scen)
    print("ASSUMED:", {k: v for k, v in a.items()})
    print("milestone\tbeads\t[H]\tcritical\tlow_days\thigh_days\twindow_days")
    for ms in ["M0", "M1", "M2", "M3", "M4"]:
        mine = [b for b in beads if beads[b]["ms"] == int(ms[1])]
        hum = [b for b in mine if beads[b]["title"].startswith("[H]")]
        crit = [b for b in mine if b in lp]
        crit_h = [b for b in crit if b in hum]
        rng = []
        for i in (0, 1):
            work = (len(mine) - len(hum)) * a["agent_bead_days"][i]
            chain = (len(crit) - len(crit_h)) * a["agent_bead_days"][i] + len(crit_h) * a["human_bead_days"][i]
            span = max(chain, work / a["workers"][ms])  # [H] beads off the chain overlap agent work
            rng.append(round(span * (1 + a["integration_share"][i])))
        print("%s\t%d\t%d\t%d\t%d\t%d\t%d" % (ms, len(mine), len(hum), len(crit), rng[0], rng[1],
                                              a["window_days"][ms]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
