#!/usr/bin/env python3
"""Check Part VI (P6_lead.md) against the section parts and the binding sources.

Usage: python3 -I tools/p6_coverage.py <plan_parts_dir> <p6_index.json>

Reports:
  1. registered GATE/DECIDE/KILL/OPEN ids (any part's PART-REGISTERS) missing from P6
  2. ids cited in P6 that no source defines or mentions (parts, spine, ADJ, disagreement register,
     B5/X4 for PM-1..7); a KA/KAT/PX range in a source ("PX-DC-1…13") defines each id in it;
     PM-n and RISK-nn are P6's own and are listed separately
  3. lines longer than 118 columns
  4. PM/RISK ids used in P6 but absent from its PART-REGISTERS block, and the reverse
  5. alias ids (`ALIAS old → new` rows in the parts' registers) used in the P6 body outside a "formerly" note on
     the same line; §35.7's retired-names table is exempt, and so is a line that names an id as a row of its
     umbrella (OPEN-TRUST-3 and -4 under OPEN-ACCT-4)
Read-only. Standard library only. Exit 0 when sections 1-5 are empty.
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
SOURCES = ["planning/PLAN_SPINE.md", "planning/brenner/analyses/ADJ_lead_X1-X7.md",
           "planning/brenner/distillations/disagreement_register.md",
           "planning/brenner/analyses/B5_wedge_data_premortem.md", "planning/brenner/analyses/X4_cc3_on_B5.md"]
# a segment may end in one lower-case letter after a digit (OPEN-LIC-1a)
SEG = r"[A-Z0-9]+(?:-[A-Z0-9]+(?:(?<=[0-9])[a-z])?)*(?:-<[a-z_]+>)?"
TOKEN = re.compile(r"(?<![A-Za-z0-9_-])((?:GATE|DECIDE|KILL|OPEN|ADR|INV|BET|FMT|UA)-" + SEG +
                   r"|G-[A-Z][A-Z0-9-]*|PM-\d+|RISK-\d+|KAT?-DC-\d+|PX-DC-\d+|FDCARE-REF-\d+)(?![A-Za-z0-9])")
# a source range such as "PX-DC-1…13" or "KAT-DC-01…12" defines every id in it (zero padding kept)
RANGE = re.compile(r"(?<![A-Za-z0-9_-])((?:KAT?|PX)-DC-)(\d+)\s*(?:…|\.\.\.?)\s*(?:(?:KAT?|PX)-DC-)?(\d+)")


def expand_ranges(text):
    out = set()
    for prefix, a, b in RANGE.findall(text):
        width = len(a) if a.startswith("0") else 0
        for n in range(int(a), int(b) + 1):
            out.add(prefix + str(n).zfill(width))
    return out


def main():
    parts_dir, idx = pathlib.Path(sys.argv[1]), json.load(open(sys.argv[2], encoding="utf-8"))
    p6 = (parts_dir / "P6_lead.md").read_text(encoding="utf-8").splitlines()
    known = set()
    for f in sorted(parts_dir.glob("*.md")):
        if f.name == "P6_lead.md":
            continue
        text = f.read_text(encoding="utf-8")
        known |= set(TOKEN.findall(text)) | expand_ranges(text)
    for s in SOURCES:
        text = (ROOT / s).read_text(encoding="utf-8")
        known |= set(TOKEN.findall(text)) | expand_ranges(text)
    reg_start = max(i for i, l in enumerate(p6) if l.strip() == "PART-REGISTERS")
    body, reg = p6[:reg_start], p6[reg_start + 1:]
    used = set(TOKEN.findall("\n".join(body)))
    own_reg = {l.split(" | ")[0].strip() for l in reg if " | " in l}
    bad = 0
    print("# 1. registered GATE/DECIDE/KILL/OPEN ids missing from P6")
    for i, r in sorted(idx.items()):
        if r["family"] in ("GATE", "DECIDE", "KILL", "OPEN") and r["registered"] and i not in used:
            print("  ", i)
            bad += 1
    print("# 2. ids in P6 that no source defines or mentions (excluding P6's own PM/RISK)")
    for i in sorted(used - known):
        if re.fullmatch(r"(PM-\d+|RISK-\d+)", i):
            continue
        print("  ", i)
        bad += 1
    print("# 3. lines over 118 columns")
    for n, l in enumerate(p6, 1):
        if len(l) > 118:
            print("   %d (%d)" % (n, len(l)))
            bad += 1
    print("# 4. PM/RISK used vs registered")
    own = {i for i in used if re.fullmatch(r"(PM-\d+|RISK-\d+)", i)}
    for i in sorted(own - own_reg):
        print("   used, not registered:", i)
        bad += 1
    for i in sorted({i for i in own_reg if re.fullmatch(r"(PM-\d+|RISK-\d+)", i)} - own):
        print("   registered, not used:", i)
        bad += 1
    print("# 5. alias ids in the P6 body outside a 'formerly' note or the retired-names table")
    aliases = {}
    for f in sorted(parts_dir.glob("*.md")):
        if f.name == "P6_lead.md":
            continue
        for l in f.read_text(encoding="utf-8").splitlines():
            m = re.match(r"\s*ALIAS\s+(.+?)\s*→\s*([^|]+)\|", l)
            if m:
                for o in re.findall(r"[A-Z][A-Z0-9-]*[A-Z0-9]", m.group(1)):
                    aliases[o] = m.group(2).strip()
    exempt = False
    for n, l in enumerate(body, 1):
        if l.startswith("### "):
            exempt = "etired" in l
        if exempt:
            continue
        for t in TOKEN.findall(l):
            formerly = re.search(r"formerly[^)]*" + re.escape(t), l)
            umbrella_row = aliases[t] in l and re.search(r"\brows?\b", l) if t in aliases else False
            still_registered = bool(idx.get(t, {}).get("registered"))  # e.g. OPEN-SUB-2 keeps its own row
            if t in aliases and not formerly and not umbrella_row and not still_registered:
                print("   %d %s (alias of %s)" % (n, t, aliases[t]))
                bad += 1
    print("lines", len(p6), "problems", bad)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
