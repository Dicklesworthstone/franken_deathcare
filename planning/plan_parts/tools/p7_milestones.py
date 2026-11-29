#!/usr/bin/env python3
"""P7 helper: resolve the milestone (M0..M4) at which each registered GATE/DECIDE/KILL/OPEN/... ID lands.

Usage (from planning/plan_parts):
  python3 -I tools/p7_milestones.py [--family GATE] [--unresolved]
Output: id<TAB>family<TAB>part<TAB>milestone<TAB>rule<TAB>part:line
Rules, in order: R1 register meaning starts with M<n>; R2 a body definition `**ID (M<n>` or `- **ID (M<n>`;
R3 a body table row whose first cell is the ID and some cell is `M<n>…`; R4 first `M<n>` on any body line naming
the ID; else `?`. `each PR`/`every PR` rows resolve to M0 (machinery that runs from M0 on).
Read-only.
"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import p7_registers as R  # noqa: E402

MS = re.compile(r"\bM([0-4])\b")


def body_lines(part):
    p = os.path.join(R.HERE, part + ".md")
    if not os.path.exists(p):
        return []
    lines = open(p, encoding="utf-8").read().split("\n")
    end = len(lines)
    for k, l in enumerate(lines):
        if l.strip().endswith("PART-REGISTERS") and l.strip().startswith(("```", "PART-REGISTERS")):
            end = k
    return list(enumerate(lines[:end], 1))


def resolve(rid, meaning, part, bodies):
    m = re.match(r"\s*M([0-4])\b", meaning)
    if m:
        return "M" + m.group(1), "R1", part + ":reg"
    esc = re.escape(rid)
    order = [part] + [p for p in bodies if p != part]
    for p in order:
        for n, l in bodies[p]:
            m = re.search(r"\*\*" + esc + r"\b[^*]{0,4}\((?:[^)]*?)\bM([0-4])\b", l)
            if m:
                return "M" + m.group(1), "R2", f"{p}:{n}"
    for p in order:
        for n, l in bodies[p]:
            if l.lstrip().startswith("|"):
                cells = [c.strip().strip("*`") for c in l.strip().strip("|").split("|")]
                if cells and cells[0] == rid:
                    for c in cells[1:]:
                        mm = re.match(r"M([0-4])\b", c)
                        if mm:
                            return "M" + mm.group(1), "R3", f"{p}:{n}"
                        if c.lower() in ("each pr", "every pr"):
                            return "M0", "R3pr", f"{p}:{n}"
    for p in order:
        for n, l in bodies[p]:
            if re.search(esc + r"(?![\w-])", l):
                mm = MS.search(l)
                if mm:
                    return "M" + mm.group(1), "R4", f"{p}:{n}"
    return "?", "-", "-"


def table(fam=None):
    bodies = {p: body_lines(p) for p in R.PARTS}
    seen = set()
    out = []
    for part, rid, meaning, sec in R.collect():
        f = R.family(rid)
        if fam and f != fam:
            continue
        if (rid, part) in seen:
            continue
        seen.add((rid, part))
        ms, rule, where = resolve(rid, meaning, part, bodies)
        out.append((rid, f, part, ms, rule, where, sec, meaning))
    return out


def main(argv):
    fam = argv[argv.index("--family") + 1] if "--family" in argv else None
    for r in table(fam):
        if "--unresolved" in argv and r[3] != "?":
            continue
        print("\t".join(r[:6]))


if __name__ == "__main__":
    main(sys.argv[1:])
