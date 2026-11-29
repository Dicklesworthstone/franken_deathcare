#!/usr/bin/env python3
"""Refresh the generated regions of PA_appendices_HIJ.md (Appendix I tables) from the parts.

Usage:  python3 -I planning/plan_parts/tools/phij_refresh.py [--check]
Regions are delimited by `<!-- GEN:<name> -->` … `<!-- /GEN:<name> -->` lines; everything else in the file is
hand-written and left untouched (the `<!-- DECL:families -->` table is hand-written and is *read* by
refusal_catalog.py as App. I.4's declaration of the groups §29, §31, §32 and §33 delegate to it).
Names: `summary`, `findings`, `blocks`, `spares`, `seed`, `derived`, `retired`, `stages`, `reasons`, `catalog`.
`--check` exits 1 when a region is stale, without writing (for the lead's integration run). Writes only
PA_appendices_HIJ.md; never touches a section part.
"""
import importlib.util
import os
import re
import sys
import textwrap
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
TARGET = os.path.join(os.path.dirname(HERE), "PA_appendices_HIJ.md")
INFORMATIONAL = {"E022-LEGACY", "FIX-MISSING", "FAMILY-SPARE", "EXIT-SEMANTIC-REVIEWED", "RETIRED-MENTION"}


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def wrap(text):
    """Wrap to 118 columns (no-break spaces keep a code and its name together); a list item's continuation lines
    are indented two spaces."""
    indent = "  " if text.startswith("- ") else ""
    return [ln.replace("\u00a0", " ") for ln in textwrap.wrap(text, 118, break_on_hyphens=False,
                                                             subsequent_indent=indent)]


def regions():
    rc = load("refusal_catalog")
    rc.SECTIONS_ONLY = True          # appendix text names sections, never part files (L8)
    cat, families, fam_of, mentions = rc.build()
    issues = rc.checks(cat, families, fam_of, mentions)
    kinds = defaultdict(int)
    for k, _, _ in issues:
        kinds[k] += 1
    seed = rc.family_rows(families)
    undeclared = [c for c in cat if c not in fam_of]
    collisions = sum(kinds[k] for k in ("NAME-COLLISION", "NAME-REUSE", "EXIT-CONFLICT", "MULTI-DEFINER",
                                        "FAMILY-OVERLAP", "FAMILY-MISMATCH"))
    ids = rc.fam_id_map(families)
    declared_rec = sum(1 for c in cat if rc.recovery_of(c, ids.get(c), rc.canonical(c, cat[c], fam_of)["exit"])[1])
    text = ("`refusal_catalog.py` reports %d codes from %d definitions; %d declared sub-families; "
            "%d collisions; %d codes in no declared sub-family; %d retired codes. Recovery classes: %d codes "
            "take their section's class, %d the I.4 seed. Findings by kind: %s."
            % (len(cat), sum(len(v) for v in cat.values()), len(seed), collisions, len(undeclared),
               len(rc.RETIRED), declared_rec, len(cat) - declared_rec,
               ", ".join("%s %d" % kv for kv in sorted(kinds.items()) if kv[1])))
    findings = []
    viol = [(k, c, m) for k, c, m in issues if k not in INFORMATIONAL]
    if not viol:
        findings.append("- **Violations.** None: no collision, no exit conflict, no undeclared sub-family, no "
                        "undefined or retired")
        findings.append("  citation, no block-owner breach, no stage-pair gap.")
    for k, c, m in viol:
        findings += wrap("- **%s %s.** %s" % (k, c or "", m))
    info = defaultdict(list)
    for k, c, m in issues:
        if k in INFORMATIONAL:
            info[k].append((c, m))
    for k in sorted(info):
        items = info[k]
        if k == "FIX-MISSING":
            body = "%d codes have neither `fix_cmd` nor hint in any part: %s." % (
                len(items), rc.compress([c for c, _ in items]))
        elif k == "E022-LEGACY":
            body = ("%d codes differ from mining's hundreds rule (1xx/2xx → 3, 3xx/4xx → 7, 5xx → 8 or 6); the "
                    "sub-family carries the exit (L3), so this is reported, not a violation." % len(items))
        elif k == "FAMILY-SPARE":
            body = "declared spares: %s." % "; ".join(m for _, m in items)
        else:
            body = "; ".join("%s: %s" % (c, m) for c, m in items) + "."
        findings += wrap("- %s (informational, %d). %s" % (k, len(items), body))
    spares = sorted({c for f in seed for c in f["codes"] if c not in cat and c not in rc.RETIRED})
    return {
        "summary": wrap(text),
        "findings": findings,
        "blocks": rc.blocks_table(cat, fam_of),
        "spares": wrap("Declared spares not yet defined: %s." % rc.compress(spares)),
        "seed": rc.families_seed_table(cat, families, skip_appendix=True),
        "derived": rc.derived_table(cat, fam_of),
        "retired": rc.retired_table(cat),
        "stages": rc.stage_table(cat),
        "reasons": rc.reasons_table(cat),
        "catalog": rc.md_table(cat, fam_of, families),
    }


def main():
    text = open(TARGET, encoding="utf-8").read()
    new = text
    for name, rows in regions().items():
        pat = re.compile(r"(<!-- GEN:%s -->\n)(.*?)(<!-- /GEN:%s -->)" % (name, name), re.S)
        if not pat.search(new):
            print("missing region", name)
            continue
        new = pat.sub(lambda m: m.group(1) + "\n".join(rows) + "\n" + m.group(3), new)
    if "--check" in sys.argv:
        print("stale" if new != text else "fresh")
        sys.exit(1 if new != text else 0)
    if new != text:
        open(TARGET, "w", encoding="utf-8").write(new)
    print("refreshed" if new != text else "unchanged", TARGET)


if __name__ == "__main__":
    main()
