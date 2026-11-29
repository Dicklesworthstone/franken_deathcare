#!/usr/bin/env python3
"""Check that every plan ID the lead appendices cite is defined or cited in a part, the spine, LEAD_RULINGS or the
Brenner, idea-wizard, research and MOR_CASE sources the appendices draw on.

Usage:  python3 -I planning/plan_parts/tools/appendix_ids.py [PA_appendices_ABCDG.md PA_appendices_HIJ.md ...]
Prints each appendix ID that no other plan file mentions (an invented or mistyped ID), with its line numbers.
IDs in the A.4 alias table's "Former ID" column are expected to be absent from the parts and are skipped there.
Read-only.
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PARTS_DIR = os.path.dirname(HERE)
SOURCES = ["P01_lead.md", "P2.md", "P3A.md", "P3B.md", "P3C.md", "P4.md", "P5A.md", "P5B.md", "P6_lead.md",
           "P7_lead.md", "LEAD_RULINGS.md", os.path.join("..", "PLAN_SPINE.md")]
EXTRA_DIRS = ["brenner", "idea_wizard", "research", "mor_case_parts"]
PREFIX = (r"ADR|INV|GATE|KILL|DECIDE|BET|OPEN|FMT|KAT|KA|PX|UA|IW|H|X|BL|NC|FS|FD|G|FA|OPS|IDEA|"
          r"MOR|F|D|AUD|BD|WP|INT|FDCARE")
ID = re.compile(r"(?<![\w-])((?:%s)-[A-Z0-9]+(?:-[A-Z0-9]+)*)(?![\w-])" % PREFIX)
SKIP = {"G-", "FS-1", "FS-2", "FS-3"}


def ids_in(text):
    return {m.group(1) for m in ID.finditer(text)}


def main():
    targets = [a for a in sys.argv[1:] if not a.startswith("-")] or ["PA_appendices_ABCDG.md",
                                                                     "PA_appendices_HIJ.md", "PA_appendix_L.md"]
    known = set()
    paths = [os.path.join(PARTS_DIR, s) for s in SOURCES]
    for d in EXTRA_DIRS:   # Brenner passes, idea-wizard and research files define the register IDs A-C cite
        for root, _, files in os.walk(os.path.join(os.path.dirname(PARTS_DIR), d)):
            paths += [os.path.join(root, f) for f in files if f.endswith((".md", ".py", ".jsonl"))]
    for path in paths:
        if os.path.exists(path):
            known |= ids_in(open(path, encoding="utf-8", errors="replace").read())
    hij = os.path.join(PARTS_DIR, "PA_appendices_HIJ.md")
    if os.path.exists(hij):   # I.4's DECL table declares registry keys for the delegated sub-families (L3)
        m = re.search(r"<!-- DECL:families -->\n(.*?)<!-- /DECL:families -->", open(hij, encoding="utf-8").read(),
                      re.S)
        if m:
            known |= {c.split("|")[1].strip() for c in m.group(1).split("\n") if c.startswith("| ")}
    for t in targets:
        lines = open(os.path.join(PARTS_DIR, t), encoding="utf-8").read().split("\n")
        missing = {}
        in_alias = False
        for i, l in enumerate(lines, 1):
            if l.startswith("| Former ID |"):
                in_alias = True
            elif in_alias and not l.startswith("|"):
                in_alias = False
            cells = l.split("|")
            scan = "|".join(cells[2:]) if in_alias and len(cells) > 2 else l
            for x in ids_in(scan):
                base = re.sub(r"-<[^>]*>$", "", x)
                if x in known or base in known or x in SKIP or "<" in x:
                    continue
                missing.setdefault(x, []).append(i)
        print("%s: %d IDs not found in any source" % (t, len(missing)))
        for x in sorted(missing):
            print("  %s  lines %s" % (x, ",".join(map(str, missing[x][:8]))))


if __name__ == "__main__":
    main()
