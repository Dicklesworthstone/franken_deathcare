#!/usr/bin/env python3
"""P7 helper: list candidate RECONCILE items across the section parts.

Usage (from planning/plan_parts):
  python3 -I tools/p7_reconcile.py [--section dups|unreg|disagree|verbs|months]
Sections:
  dups      IDs registered by more than one part (refusals 501–507 are shared on purpose and skipped);
  unreg     GATE/DECIDE/KILL ids written in a body but registered by no part (aliases and landed-elsewhere ids);
  disagree  ids named in the disagreement register and ADJ, with where (if anywhere) a part registers them;
  verbs     `fdcare <noun> <verb>` whose explicit milestone differs between parts (inferred ~ and ^ ignored);
  months    `M5`…`M24` tokens that read as month numbers and collide with milestone ids M0…M4.
Read-only.
"""
import os
import re
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import p7_registers as R  # noqa: E402
from p7_milestones import body_lines  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(R.HERE))
TOK = re.compile(r"\b(?:GATE|DECIDE|KILL)-[A-Z0-9][A-Za-z0-9<>-]*[A-Za-z0-9>]")
SHARED = {f"FDCARE-REF-{n}" for n in range(501, 508)}


def dups():
    by = defaultdict(list)
    for part, rid, meaning, sec in R.collect():
        by[rid].append((part, sec, meaning))
    for rid in sorted(by):
        if len(by[rid]) > 1 and rid not in SHARED and rid != "NOTE":
            for part, sec, meaning in by[rid]:
                print(f"{rid}\t{part}\t{sec}\t{meaning[:90]}")


def unreg():
    reg = {r[1] for r in R.collect()}
    seen = defaultdict(set)
    for p in R.PARTS + ["PA_appendices_ABCDG"]:
        for n, l in body_lines(p):
            for t in TOK.findall(l):
                if t not in reg:
                    seen[t].add(f"{p}:{n}")
    for t in sorted(seen):
        print(f"{t}\t{len(seen[t])}\t" + ", ".join(sorted(seen[t])[:5]))


def disagree():
    reg = defaultdict(list)
    for part, rid, _, sec in R.collect():
        reg[rid].append(f"{part} {sec}")
    srcs = ["planning/brenner/distillations/disagreement_register.md", "planning/brenner/analyses/ADJ_lead_X1-X7.md"]
    ids = set()
    for s in srcs:
        fp = os.path.join(ROOT, s)
        if os.path.exists(fp):
            ids.update(re.findall(r"\b(?:GATE|DECIDE|KILL|OPEN)-[A-Z0-9][A-Z0-9-]*[A-Z0-9]", open(fp).read()))
    for i in sorted(ids):
        print(f"{i}\t" + ("; ".join(reg[i]) if reg[i] else "NOT REGISTERED"))


def verbs():
    from p7_verbs import scan
    by = defaultdict(set)
    for ms, noun, v, where in scan():
        if ms[-1:] in "~^" or ms == "?":
            continue
        key = " ".join(v.split()[:3])
        by[key].add((ms.rstrip("T"), where.split(":")[0]))
    for k in sorted(by):
        if len({m for m, _ in by[k]}) > 1:
            print(f"{k}\t" + "; ".join(f"{m} {p}" for m, p in sorted(by[k])))


def months():
    pat = re.compile(r"\bM(?:[5-9]|1[0-9]|2[0-4])\b")
    for p in R.PARTS:
        for n, l in body_lines(p):
            if pat.search(l):
                print(f"{p}:{n}\t{l.strip()[:110]}")


def main(argv):
    secs = {"dups": dups, "unreg": unreg, "disagree": disagree, "verbs": verbs, "months": months}
    pick = [argv[argv.index("--section") + 1]] if "--section" in argv else list(secs)
    for s in pick:
        print(f"## {s}")
        secs[s]()


if __name__ == "__main__":
    main(sys.argv[1:])
