#!/usr/bin/env python3
"""P7 helper: every ID-shaped token in a file must occur somewhere in the sources it is generated from.

Usage (from planning/plan_parts):
  python3 -I tools/p7_idcheck.py [FILE]
FILE defaults to P7_lead.md. Sources: the section parts, PA appendices, the spine, ADJ_lead_X1-X7, the
disagreement register and the meta-synthesis. Tokens checked: hyphenated upper-case IDs (GATE-, DECIDE-, KILL-,
OPEN-, FMT-, ADR-, INV-, UA-, BET-, KA-DC-, KAT-DC-, PX-DC-, FD-, INT-, WS-, FDCARE-REF-, ...) and `E<nnn>`
evidence ids. The file's own BD-/WP-/RISK-/PM- ids and R<n> rows are skipped; a KA-DC-/KAT-DC-/PX-DC- number
is accepted up to its family's highest number in the sources (ranges are written `KAT-DC-08/09`). Prints the
tokens found in no source with their line numbers; exit 1 if any.
It also checks §34.3's kill rule over P6_lead.md: a KILL row of §36.3 or §36.4 whose trigger cites a gate that §35
registers `blk` with no `dis` or `sel` part is an error (a `blk` gate has no fallback kill); the Sev-0 kills of
§36.2 add a restriction while their halt stands and are exempt. Read-only.
"""
import os
import re
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROOT = os.path.dirname(os.path.dirname(HERE))
PARTS = ["P01_lead", "P2", "P3A", "P3B", "P3C", "P4", "P5A", "P5B", "PA_appendices_ABCDG", "P6_lead",
         "PA_appendices_HIJ"]
OTHER = ["planning/PLAN_SPINE.md", "planning/brenner/analyses/ADJ_lead_X1-X7.md",
         "planning/brenner/distillations/disagreement_register.md",
         "planning/brenner/distillations/meta_synthesis.md"]
# an id may end in one lower-case letter after a digit (OPEN-LIC-1a, UA-FSIM-25b)
TOK = re.compile(r"\b(?:[A-Z][A-Z0-9]*-)+(?:[A-Z0-9]*\d[A-Z0-9]*(?:(?<=\d)[a-z])?|[A-Z]{2,}[A-Z0-9]*)\b"
                 r"|\bE\d{2,4}\b")
# R3-/R4-<id>: review anchors (App. L; register tags); E<nn>: p7_dag.py check ids (evidence ids have three digits)
SKIP = re.compile(r"^(?:BD|WP|RISK|PM)-|^R\d+$|^M[0-4]$|^R[34]-[A-Z]\d\d$|^E\d\d$")


def corpus():
    text = []
    for p in PARTS:
        fp = os.path.join(HERE, p + ".md")
        if os.path.exists(fp):
            text.append(open(fp, encoding="utf-8").read())
    for o in OTHER:
        fp = os.path.join(ROOT, o)
        if os.path.exists(fp):
            text.append(open(fp, encoding="utf-8").read())
    return "\n".join(text)


def kill_rule():
    """(kill, gate, section) rows that break §34.3: a §36.3/§36.4 kill triggered by a pure-`blk` gate."""
    lines = open(os.path.join(HERE, "P6_lead.md"), encoding="utf-8").read().split("\n")
    eff, kills, sec = {}, [], None
    for ln in lines:
        m = re.match(r"^### (3[56]\.\d+)", ln)
        if m:
            sec = m.group(1)
        if not sec or not ln.startswith("| "):
            continue
        c = [x.strip() for x in ln.strip().strip("|").split("|")]
        if sec.startswith("35.") and len(c) >= 4 and re.fullmatch(r"GATE-[A-Z0-9-]+", c[0]):
            eff.setdefault(c[0], c[3])
        if sec in ("36.3", "36.4") and c[0].startswith("KILL-") and len(c) >= 3:
            kills.append((c[0], c[2], sec))
    bad = []
    for kill, trigger, s in kills:
        for g in re.findall(r"GATE-[A-Z0-9-]*[A-Z0-9]", trigger):
            if eff.get(g) == "blk":
                bad.append((kill, g, s))
    return bad


def main(argv):
    path = argv[0] if argv else os.path.join(HERE, "P7_lead.md")
    if not os.path.isabs(path) and not os.path.exists(path):
        path = os.path.join(HERE, path)
    src = corpus()
    have = set(TOK.findall(src))
    # Numbered known-answer and exploit families are often cited as ranges (`KAT-DC-08/09`, `KA-DC-1…20`):
    # accept a number up to the family's highest number in the sources.
    top = {}
    for fam, num in re.findall(r"\b((?:KA|KAT|PX)-DC)-(\d+)", src):
        top[fam] = max(top.get(fam, 0), int(num))
    missing = defaultdict(list)
    for n, l in enumerate(open(path, encoding="utf-8"), 1):
        for t in TOK.findall(l):
            if SKIP.search(t) or t in have:
                continue
            m = re.fullmatch(r"((?:KA|KAT|PX)-DC)-(\d+)", t)
            if m and int(m.group(2)) <= top.get(m.group(1), 0):
                continue
            missing[t].append(n)
    for t in sorted(missing):
        print(f"{t}\t" + ", ".join(map(str, missing[t][:8])))
    print(f"tokens missing from sources: {len(missing)}")
    bad = kill_rule()
    for kill, gate, s in bad:
        print(f"KILL-BLK\t{kill} (§{s}) is triggered by {gate}, registered blk with no dis or sel part (§34.3)")
    print(f"kills triggered by a pure-blk gate: {len(bad)}")
    return 1 if missing or bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
