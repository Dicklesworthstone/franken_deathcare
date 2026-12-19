#!/usr/bin/env python3
"""P7 helper: extract every PART-REGISTERS row from the section parts.

Usage (from planning/plan_parts):
  python3 -I tools/p7_registers.py [--family GATE] [--counts] [--dups]
Prints `part<TAB>id<TAB>meaning<TAB>section` rows; --family filters by ID family; --counts prints counts per part
and family to stderr; --dups lists IDs registered by more than one part (or twice in one part); --aliases prints
`ALIAS old → new` rows as `part<TAB>old<TAB>new<TAB>section`. ALIAS and NOTE rows are not registrations and are
left out of every other listing.
Read-only over planning/plan_parts/*.md.
"""
import os
import re
import sys
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PARTS = ["P01_lead", "P2", "P3A", "P3B", "P3C", "P4", "P5A", "P5B", "PA_appendices_ABCDG", "P6_lead"]
LONG = ["FDCARE-REF", "PX-DC", "KAT-DC", "KA-DC", "OPEN-OWNER"]


def family(i):
    for f in LONG:
        if i.startswith(f):
            return f
    m = re.match(r"([A-Z]+)-", i)
    return m.group(1) if m else i


def rows(part, aliases=False):
    p = os.path.join(HERE, part + ".md")
    if not os.path.exists(p):
        return
    with open(p, encoding="utf-8") as source:
        lines = source.read().split("\n")
    start = None
    for k, l in enumerate(lines):
        s = l.strip()
        if s in ("PART-REGISTERS", "```PART-REGISTERS", "```text PART-REGISTERS") or (
                s.startswith("```") and s.endswith("PART-REGISTERS")):
            start = k
    if start is None:
        return
    for l in lines[start + 1:]:
        if l.strip().startswith("```"):
            break
        if "|" not in l:
            continue
        cells = [c.strip() for c in l.strip().strip("|").split("|")]
        if not cells[0] or set(cells[0]) <= set("-: ") or cells[0].lower() == "id":
            continue
        sec = cells[-1] if len(cells) > 2 else ""
        if cells[0].startswith(("ALIAS ", "NOTE")):
            m = re.match(r"ALIAS\s+(.+?)\s*→\s*(.+)$", cells[0])
            if aliases and m:
                for old in re.findall(r"[A-Z][A-Z0-9-]*[A-Z0-9]", m.group(1)):
                    yield part, old, m.group(2).strip(), sec
            continue
        if not aliases:
            yield part, cells[0], cells[1] if len(cells) > 1 else "", sec


def collect(aliases=False):
    out = []
    for part in PARTS:
        out.extend(rows(part, aliases))
    return out


def main(argv):
    fam = argv[argv.index("--family") + 1] if "--family" in argv else None
    if "--aliases" in argv:
        for r in collect(aliases=True):
            print("\t".join(r))
        return
    out = [r for r in collect() if not fam or family(r[1]) == fam]
    if "--dups" in argv:
        by = defaultdict(list)
        for r in out:
            by[r[1]].append(r)
        for i in sorted(by):
            if len(by[i]) > 1:
                for r in by[i]:
                    print("\t".join(r))
        return
    if "--counts" in argv:
        c = Counter((r[0], family(r[1])) for r in out)
        for k in sorted(c):
            print(k[0], k[1], c[k], file=sys.stderr)
        return
    for r in out:
        print("\t".join(r))


if __name__ == "__main__":
    main(sys.argv[1:])
