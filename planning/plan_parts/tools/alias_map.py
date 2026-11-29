#!/usr/bin/env python3
"""Appendix A.4 generator: the alias map (former ID -> canonical ID), deduplicated across every source.

Usage (read-only over the parts):
    python3 -I planning/plan_parts/tools/alias_map.py            # Markdown table + flag list (paste into A.4)
    python3 -I planning/plan_parts/tools/alias_map.py --check    # flags and body-text uses of former IDs only
    python3 -I planning/plan_parts/tools/alias_map.py --sections # the A.4 form: sections, never part-file names

Sources:
  (1) every `ALIAS <old> -> <new>[, <new2>] | note | §x` row inside a part's PART-REGISTERS block;
  (2) LEAD_RULINGS.md L1 (rows transcribed below as data; each transcription is verified against the row's text,
      so an edited ruling fails loudly) and the alias sentences of L3, L4, L5 and L7;
  (3) round-3 renames a part records in a register row's text but not as an ALIAS row (R3 below; each is verified
      against its phrase in the integrator's disposition file and in the part, so a drifted rename fails loudly).
"Where defined" is the canonical ID's own (non-ALIAS) register row, else the alias row's section.
A row is flagged when its two sides disagree:
  TARGETS   one former ID maps to different canonical IDs in different sources (a declared split is one row);
  UNDEFINED the canonical ID has no defining register row or body definition in any part;
  ACTIVE    the former ID is still registered as a live (non-ALIAS) row in some part's PART-REGISTERS block;
  LIVE-ROW  the former ID heads its own body-table row in a part (P6/P7 registers included) that neither names the
            canonical nor says "alias", so the two records can drift (the row's milestone is printed).
  SCOPED-USE a use-scoped alias's former ID (it keeps its own meaning) is used in the moved sense.
A partial alias ("… half") and a pattern alias (`OPEN-B7-n`) are exempt from ACTIVE and UNDEFINED; a use-scoped
alias (SCOPED below) is checked by SCOPED-USE instead of ACTIVE and LIVE-ROW.
"""
import os
import re
import sys
from collections import OrderedDict, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
PARTS_DIR = os.path.dirname(HERE)
RULINGS = os.path.join(PARTS_DIR, "LEAD_RULINGS.md")
PARTS = ["P01_lead.md", "P2.md", "P3A.md", "P3B.md", "P3C.md", "P4.md", "P5A.md", "P5B.md", "P6_lead.md",
         "P7_lead.md"]
SHORT = {p: p.replace("_lead", "").replace(".md", "") for p in PARTS}
WIDTH = 118
SECTIONS_ONLY = False   # --sections: appendix text names sections, never part files (L8)
PART_PREFIX = re.compile(r"\bP(?:01|2|3A|3B|3C|4|5A|5B|6|7) (?=§|App)")

# LEAD_RULINGS L1: (row, former, canonical). Every string must occur in that row's text.
L1 = [
    (1, "GATE-ACCT-PACK-01", "GATE-FA-TOPO-01"),
    (3, "OPEN-LAW-POOL-1", "OPEN-TRUST-1"), (3, "OPEN-ACCT-2", "OPEN-TRUST-1"), (3, "OPEN-SPACE-7", "OPEN-TRUST-1"),
    (4, "DECIDE-AUTH-HOLD-01", "DECIDE-CUST-01"),
    (7, "KILL-DATA-3", "KILL-DEMAND-1"),
    (10, "GATE-LAW-NOCLAIM-01", "GATE-NOCLAIM-01"),
    (13, "KILL-ACCT-2", "KILL-TRUST-1"),
    (14, "DECIDE-OPS-02", "DECIDE-GYM-VALUE-01"), (14, "DECIDE-PRICE-02", "DECIDE-GYM-VALUE-01"),
    (14, "DECIDE-CAP-02", "DECIDE-GYM-VALUE-01"),
    (15, "KA-DC-2", "KA-DC-27"), (15, "KA-DC-3", "KA-DC-28"),
    (16, "KILL-B2-NUMBERS", "KILL-ATLAS-1"),
    (18, "OPEN-LAW-TX-1", "OPEN-LAW-1"), (18, "OPEN-CUST-1", "OPEN-LAW-1"),
    (19, "OPEN-PN-1", "OPEN-LAW-2"), (19, "OPEN-B6-1", "OPEN-LAW-2"),
    (20, "OPEN-CUST-2", "OPEN-AUTH-2"), (20, "OPEN-B7-2", "OPEN-AUTH-2"),
    (21, "OPEN-ACCT-5", "OPEN-FA-2"),
    (22, "OPEN-ACCT-3", "OPEN-PN-7"),
    (23, "OPEN-TRUST-3", "OPEN-ACCT-4"), (23, "-4", "OPEN-ACCT-4"),
    (24, "OPEN-CUST-5", "OPEN-GYM-11"),
    (25, "OPEN-ATLAS-6", "OPEN-DATA-3"),
    (26, "OPEN-SURF-3", "OPEN-CUST-4"),
    (27, "OPEN-AUTH-6", "OPEN-PRICE-2"), (27, "OPEN-SUB-2", "OPEN-PRICE-2"),
    (28, "OPEN-CUST-3", "OPEN-WORK-1"),
    (29, "OPEN-ATLAS-5", "OPEN-DATA-8"), (29, "OPEN-ATLAS-9", "OPEN-DATA-5"),
    (30, "OPEN-DEMAND-5", "OPEN-FCST-2"), (30, "OPEN-ATLAS-3", "OPEN-DATA-4"), (30, "OPEN-PN-2", "OPEN-GYM-3"),
    (31, "GATE-FSIM-GRAD", "DECIDE-FSIM-02"),
    (32, "GATE-DC-GYM-MARK-01", "GATE-GYM-MARK-01"),
    (41, "KAT-DC-20", "KAT-DC-33"),
]
# Display names for the L1 rows whose former ID is only a fragment or a use, not a whole ID.
L1_DISPLAY = {(23, "-4"): "OPEN-TRUST-4", (27, "OPEN-SUB-2"): "OPEN-SUB-2 (recording/bot half)",
              (15, "KA-DC-2"): "KA-DC-2 (§16's reuse)", (15, "KA-DC-3"): "KA-DC-3 (§16's reuse)",
              (41, "KAT-DC-20"): "KAT-DC-20 (§32.3's non-splice use)"}
# Rows whose canonical is a number the ruling leaves to the parts (L1 #41: "the next free KAT-DC id").
L1_RESOLVED_BY_PART = {(41, "KAT-DC-20"): "KAT-DC-33"}
# L3-L7 alias sentences: (ruling, former, canonical, phrase that must occur in the ruling).
LATER = [
    ("L3", "FDCARE-REF-263", "FDCARE-REF-234", "263/264 duplicates of 234/221"),
    ("L3", "FDCARE-REF-264", "FDCARE-REF-221", "263/264 duplicates of 234/221"),
    ("L4", "T0–T2 (action-class ceilings)", "AC0–AC2", "`T0`–`T2` are renamed `AC0`–`AC2`"),
    ("L5", "OPEN-LIC-1", "OPEN-LIC-1a, OPEN-LIC-1b", "OPEN-LIC-1 splits into OPEN-LIC-1a"),
    ("L7", "KILL-B2-NUMBERS", "KILL-ATLAS-1", "KILL-B2-NUMBERS → KILL-ATLAS-1"),
]
# Round-3 renames: (disposition file, former, canonical, phrase in the disposition, part, phrase in the part,
# where the canonical is defined).
R3 = [
    ("R3_dispositions_I3.md", "PrincipalInviolable", "PrincipalSourceNotPermitted",
     "`PrincipalInviolable` → `PrincipalSourceNotPermitted`", "P3B.md", "PrincipalSourceNotPermitted (exit 3",
     "P3B §20.6"),
    ("R3_dispositions_I3.md", "FDCARE-REF-196 (§17's ServicePromiseDropped)", "FDCARE-REF-199",
     "`ServicePromiseDropped` moved to **199**", "P3B.md", "FDCARE-REF-199 | ServicePromiseDropped", "P3B §17.6"),
]
ALIAS_ROW = re.compile(r"^ALIAS (.+?) → (.+?) \| (.*?) \| (.*)$")
DEF_ROW = re.compile(r"^([A-Z][A-Za-z0-9]*(?:-[A-Za-z0-9]+)+) \| (.*?) \| (.*)$")
ID_RE = re.compile(r"^[A-Z][A-Z0-9]*(?:-[A-Za-z0-9]+)+$")


def register_lines(path):
    """(line number, text) for every line inside the part's PART-REGISTERS block."""
    lines = open(path, encoding="utf-8").read().split("\n")
    out, inside = [], False
    for i, l in enumerate(lines):
        s = l.strip()
        if not inside and s in ("PART-REGISTERS", "```PART-REGISTERS"):
            inside = True
            continue
        if inside:
            if s.startswith("```"):
                inside = False
                continue
            out.append((i + 1, s))
    return out


def l1_rows():
    rows = {}
    for l in open(RULINGS, encoding="utf-8").read().split("\n"):
        m = re.match(r"^\| (\d+) \|", l)
        if m:
            rows[int(m.group(1))] = l
    return rows


def ruling_text(tag):
    text = open(RULINGS, encoding="utf-8").read()
    m = re.search(r"^## %s\..*?(?=^## L\d|\Z)" % tag, text, re.S | re.M)
    return m.group(0) if m else ""


def collect():
    aliases = []      # dict(former, targets(tuple), source, section, note)
    defined = {}      # id -> list of (part, section)
    errors = []
    for p in PARTS:
        path = os.path.join(PARTS_DIR, p)
        if not os.path.exists(path):
            continue
        for ln, s in register_lines(path):
            m = ALIAS_ROW.match(s)
            if m:
                former, new, note, sec = m.groups()
                targets = tuple(t.strip() for t in new.split(","))
                aliases.append(dict(former=former.strip(), targets=targets, source=SHORT[p], section=sec.strip(),
                                    note=note.strip(), line=ln))
                continue
            d = DEF_ROW.match(s)
            if d:
                defined.setdefault(d.group(1), []).append((SHORT[p], d.group(3).split(",")[0].strip()))
    rows = l1_rows()
    for row, former, canon in L1:
        txt = rows.get(row, "")
        want = L1_RESOLVED_BY_PART.get((row, former))
        if former not in txt or (want is None and canon not in txt):
            errors.append("L1 row %d no longer names %s / %s" % (row, former, canon))
        name = L1_DISPLAY.get((row, former), former)
        aliases.append(dict(former=name, key=former if former != "-4" else "OPEN-TRUST-4", targets=(canon,),
                            source="L1-%d" % row, section="", note="", line=0))
    for tag, former, canon, phrase in LATER:
        if phrase not in ruling_text(tag):
            errors.append("%s no longer says: %s" % (tag, phrase))
        aliases.append(dict(former=former, targets=tuple(t.strip() for t in canon.split(",")), source=tag,
                            section="", note="", line=0))
    for review, former, canon, phrase, part, part_phrase, where in R3:
        rp = os.path.join(PARTS_DIR, "..", "reviews", review)
        rtext = open(rp, encoding="utf-8").read() if os.path.exists(rp) else ""
        ptext = open(os.path.join(PARTS_DIR, part), encoding="utf-8").read()
        if phrase not in rtext or part_phrase not in ptext:
            errors.append("%s / %s no longer record %s → %s" % (review, part, former, canon))
        aliases.append(dict(former=former, key=former.split(" (")[0], targets=(canon,),
                            source="%s (%s)" % (SHORT.get(part, part), review.split("_")[-1].replace(".md", "")),
                            section="", note="", line=0, where=where))
    return aliases, defined, errors


def body_defined(name):
    """Fallback for canonicals that are names, not register IDs: (part, §) of the first body use in a table."""
    for p in PARTS:
        path = os.path.join(PARTS_DIR, p)
        if not os.path.exists(path):
            continue
        sec = "?"
        for l in open(path, encoding="utf-8").read().split("\n"):
            h = re.match(r"^###\s+(\d+\.\d+)", l)
            if h:
                sec = h.group(1)
            if l.startswith("| %s " % name) or l.startswith("| %s{" % name) or ("`%s`" % name in l and "|" in l):
                return (SHORT[p], "§" + sec)
            if re.search(r"Ceilings `%s`" % re.escape(name.split("–")[0]), l):
                return (SHORT[p], "§" + sec)
    return None


def build():
    aliases, defined, errors = collect()
    by_former = OrderedDict()
    for a in aliases:
        key = a.get("key") or a["former"].split(" (")[0]
        by_former.setdefault(key, []).append(a)
    table = []
    for key, rows in by_former.items():
        target_sets = OrderedDict()
        for r in rows:
            target_sets.setdefault(r["targets"], []).append(r["source"])
        flags = []
        if len(target_sets) > 1:
            flags.append("TARGETS " + " vs ".join("%s (%s)" % (", ".join(t), "+".join(s))
                                                for t, s in target_sets.items()))
        canon = list(target_sets)[0]
        where = [r["where"] for r in rows if r.get("where")][:1]
        for t in (canon if not where else ()):
            if t in defined:
                where.extend("%s %s" % (p, s) for p, s in defined[t][:2])
            else:
                hit = body_defined(t) if not ID_RE.match(t) or t.startswith("AC") else None
                if hit is None and t.startswith("OPEN-AUTH"):
                    hit = None
                if hit:
                    where.append("%s %s" % hit)
                else:
                    secs = sorted({r["section"] for r in rows if r["section"]})
                    if ID_RE.match(t) and not t.endswith("-n") and not any(t in d for d in defined):
                        flags.append("UNDEFINED %s" % t)
                    where.append("(alias row %s)" % ", ".join(secs) if secs else "(ruling only)")
        partial = any("half" in r["former"] for r in rows)
        scoped = SCOPED.get(key)
        if key in defined and not key.startswith("FDCARE-REF") and not partial and not scoped:
            flags.append("ACTIVE %s still registered in %s" % (key, ", ".join("%s %s" % x for x in defined[key])))
        if scoped:
            for part, ln in scoped_uses(key, canon, scoped):
                flags.append("SCOPED-USE %s:%d uses %s in the moved sense (%s)" % (part, ln, key, scoped))
        elif not partial:
            for part, ln, ms in live_rows(key, canon):
                flags.append("LIVE-ROW %s:%d (%s)" % (part, ln, ms))
        sources = []
        for r in rows:
            s = r["source"]
            if SECTIONS_ONLY and s in SHORT.values():
                s = r["section"] or s            # a part's ALIAS row is cited by its own section
            elif SECTIONS_ONLY and r.get("where"):
                s = "R3"                          # a rename the external review's items carry
            if s not in sources:
                sources.append(s)
        display = next((r["former"] for r in rows if r["former"] != key), key)
        table.append(dict(former=display, canon=", ".join(canon), where="; ".join(dict.fromkeys(where)),
                          sources=sources, flags=flags))
    return table, errors


# Use-scoped aliases: the former ID stays live in its own meaning and only one use moves (L1 #41: KAT-DC-20 keeps
# R4's mirror-policy meaning; the non-splice check is KAT-DC-33). Flag a part line that uses the former ID with the
# moved meaning's keyword and does not name the canonical ID.
SCOPED = {"KAT-DC-20": "splice",
          # L1 #15: KA-DC-2/3 keep §26.12's deposit meaning; only §16's reuse moved (occupancy KA-DC-27, makespan -28)
          "KA-DC-2": "occupancy", "KA-DC-3": "makespan",
          # §22 keeps 196 ExposureLimitInfeasible; only §17's ServicePromiseDropped moved to 199 (R3-D25)
          "FDCARE-REF-196": "promise"}


def scoped_uses(key, canon, word):
    out = []
    for p in PARTS:
        path = os.path.join(PARTS_DIR, p)
        if not os.path.exists(path):
            continue
        for i, l in enumerate(open(path, encoding="utf-8").read().split("\n")):
            if re.search(r"(?<![\w-])%s(?![\w-])" % re.escape(key), l) and word in l.lower() \
                    and not any(t in l for t in canon) and not re.search(r"ALIAS|alias", l):
                out.append((SHORT[p], i + 1))
    return out


def live_rows(key, canon):
    """Body-table rows headed by the former ID that neither name a canonical target nor call themselves aliases."""
    out = []
    if not ID_RE.match(key):
        return out
    head = re.compile(r"^\| (?:\*\*)?%s(?:\*\*)? \|" % re.escape(key))
    for p in PARTS:
        path = os.path.join(PARTS_DIR, p)
        if not os.path.exists(path):
            continue
        for i, l in enumerate(open(path, encoding="utf-8").read().split("\n")):
            if head.match(l) and not any(t in l for t in canon) and not re.search(r"alias|RECONCILE|=", l):
                ms = re.findall(r"\bM[0-4](?: (?:wk|week|mo\.?|month) \d+)?\b|\bnever\b", l)
                out.append((SHORT[p], i + 1, ms[-1] if ms else "no milestone"))
    return out


def md(table):
    out = ["| Former ID | Canonical | Where defined |", "|---|---|---|"]
    for t in table:
        src = ", ".join(s.replace("L1-", "L1 #") for s in t["sources"])
        if SECTIONS_ONLY:
            src = ", ".join(dict.fromkeys(PART_PREFIX.sub("", x) for x in src.split(", ")))
        mark = " ⚑" if t["flags"] else ""
        where = PART_PREFIX.sub("", t["where"]) if SECTIONS_ONLY else t["where"]
        row = "| %s%s | %s | %s · %s |" % (t["former"], mark, t["canon"], where, src)
        if len(row) > WIDTH:
            short = where.split("; ")[0]
            row = "| %s%s | %s | %s · %s |" % (t["former"], mark, t["canon"], short, src)
        if len(row) > WIDTH:
            row = row[:WIDTH - 2].rstrip(" ,;") + "… |"
        out.append(row)
    return out


def body_uses(table):
    """Former IDs still used in section-part body text outside PART-REGISTERS (L1: body uses the canonical)."""
    out = []
    for t in table:
        key = t["former"].split(" (")[0].replace(" ⚑", "")
        if not ID_RE.match(key):
            continue
        word = SCOPED.get(key)    # a use-scoped former ID is a body use only in the moved sense
        pat = re.compile(r"(?<![\w-])%s(?![\w-])" % re.escape(key))
        for p in PARTS[:8]:
            path = os.path.join(PARTS_DIR, p)
            lines = open(path, encoding="utf-8").read().split("\n")
            reg = next((i for i, l in enumerate(lines) if l.strip() in ("PART-REGISTERS", "```PART-REGISTERS")),
                       len(lines))
            for i, l in enumerate(lines[:reg]):
                if word and word not in l.lower():
                    continue
                if pat.search(l) and not re.search(r"alias|ALIAS|absorbs|→|retired|was ", l):
                    out.append("%s %s:%d" % (key, SHORT[p], i + 1))
    return out


def main():
    global SECTIONS_ONLY
    SECTIONS_ONLY = "--sections" in sys.argv
    table, errors = build()
    for e in errors:
        print("RULING-DRIFT", e, file=sys.stderr)
    flagged = [t for t in table if t["flags"]]
    if "--check" in sys.argv:
        for t in flagged:
            for f in t["flags"]:
                print("FLAG %s: %s" % (t["former"], f))
        for u in body_uses(table):
            print("BODY-USE", u)
        print("aliases: %d  flagged: %d  ruling drift: %d" % (len(table), len(flagged), len(errors)))
        sys.exit(1 if errors else 0)
    print("\n".join(md(table)))
    print()
    print("<!-- %d aliases (deduplicated) from section-register ALIAS rows, LEAD_RULINGS and R3 renames; "
          "%d flagged -->" % (len(table), len(flagged)))
    for t in flagged:
        for f in t["flags"]:
            print("- %s: %s" % (t["former"], f))


if __name__ == "__main__":
    main()
