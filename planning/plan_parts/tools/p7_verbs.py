#!/usr/bin/env python3
"""P7 helper: collect every `fdcare <noun> <verb>` the parts register, with its milestone.

Usage (from planning/plan_parts):
  python3 -I tools/p7_verbs.py [--by-milestone] [--unresolved]
A verb's milestone comes from (a) a table row containing the verb whose some cell is `M<n>`, or (b) an inline
"`fdcare …` (M<n>" mention. Verbs without either are listed as `?` (the §28 registry decides).
Output: milestone<TAB>noun<TAB>verb text<TAB>part:line. Read-only.
"""
import os
import re
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import p7_registers as R  # noqa: E402
from p7_milestones import body_lines  # noqa: E402

VERB = re.compile(r"`(fdcare(?:-mcp)? [a-z][a-z0-9-]*(?:[ |\\][a-z<\[{-][^`]*)?)`")


def scan():
    out = []
    secs = []
    for part in R.PARTS:
        ctx = None  # milestone of the current `- **M<n>` bullet inside a ### subsection
        sec = None
        for n, l in body_lines(part):
            hm = re.match(r"^## (\d+)\.", l)
            if hm:
                sec = int(hm.group(1))
            if l.startswith("#"):
                ctx = None
            m = re.match(r"^\s*(?:[-*]\s+)?\*\*M([0-4])\b", l)
            if m:
                ctx = "M" + m.group(1)
            elif re.match(r"^\s*[-*]\s+\*\*", l) and not re.match(r"^\s*[-*]\s+\*\*Authority", l):
                ctx = None if not l.startswith("  ") else ctx
            vs = VERB.findall(l)
            tm = re.match(r"^\|\s*M([0-4])(?:[–-]M[0-4])?\s*\|(.*)\|\s*$", l)
            if tm and not vs:
                # T rule: a `| M<n> | `verb`, … |` table (P4 §28.12) names verbs without the `fdcare` prefix.
                for w in re.findall(r"`([a-z][a-z0-9 -]*)`", tm.group(2)):
                    w = w.replace("fdcare-mcp ", "")
                    if w.startswith("fdcare"):
                        continue
                    out.append(("M" + tm.group(1) + "T", w.split()[0], "fdcare " + w, f"{part}:{n}"))
                    secs.append(sec)
                continue
            if not vs:
                continue
            ms = None
            if l.lstrip().startswith("|"):
                cells = [c.strip() for c in l.strip().strip("|").split("|")]
                for c in cells:
                    m = re.fullmatch(r"\(?M([0-4])\)?(?:[–/ ].*)?", c)
                    if m:
                        ms = "M" + m.group(1)
                        break
            for v in vs:
                mm = ms
                if mm is None:
                    k = l.find(v)
                    m = re.match(r"`\s*\((?:[^)]{0,30}?)\bM([0-4])\b", l[k + len(v):])
                    if m:
                        mm = "M" + m.group(1)
                if mm is None and ctx:
                    mm = ctx
                noun = v.split()[1]
                out.append((mm or "?", noun, v.replace("\\|", "|"), f"{part}:{n}"))
                secs.append(sec)
    # N rule: an unresolved verb inherits the earliest milestone resolved for its noun (marked `~`).
    first = {}
    for ms, noun, _, _ in out:
        if ms != "?" and (noun not in first or ms < first[noun]):
            first[noun] = ms
    # S rule: otherwise the earliest gate milestone of the section the verb is written in (marked `^`).
    from p7_milestones import table
    gate_ms = {}
    for rid, _, _, ms, _, _, sec, _ in table("GATE"):
        m = re.match(r"§(\d+)", sec)
        if m and ms != "?":
            s = int(m.group(1))
            gate_ms[s] = min(gate_ms.get(s, ms), ms)
    res = []
    for r, s in zip(out, secs):
        ms = r[0]
        if ms == "?" and r[1] in first:
            ms = first[r[1]] + "~"
        elif ms == "?" and s in gate_ms:
            ms = gate_ms[s] + "^"
        res.append((ms, *r[1:]))
    return res


def main(argv):
    rows = scan()
    if "--by-milestone" in argv:
        by = defaultdict(set)
        for ms, noun, v, _ in rows:
            by[(ms, noun)].add(v)
        for k in sorted(by):
            print(k[0], k[1], "; ".join(sorted(by[k])), sep="\t")
        return
    for r in rows:
        if "--unresolved" in argv and r[0] != "?":
            continue
        print("\t".join(r))


if __name__ == "__main__":
    main(sys.argv[1:])
