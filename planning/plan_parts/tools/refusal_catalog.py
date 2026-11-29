#!/usr/bin/env python3
"""Appendix I generator: the FDCARE-REF catalog, extracted from the plan parts, with collision and exit checks.

Usage (from anywhere; read-only, never edits a part):
    python3 -I planning/plan_parts/tools/refusal_catalog.py              # catalog table + check summary
    python3 -I planning/plan_parts/tools/refusal_catalog.py --checks     # findings only, one per line
    python3 -I planning/plan_parts/tools/refusal_catalog.py --blocks     # §S10 block occupancy table
    python3 -I planning/plan_parts/tools/refusal_catalog.py --families   # declared + derived sub-family table
    python3 -I planning/plan_parts/tools/refusal_catalog.py --derived    # only codes in no declared family
    python3 -I planning/plan_parts/tools/refusal_catalog.py --seed       # collapsed sub-families (I.4 seed)
    python3 -I planning/plan_parts/tools/refusal_catalog.py --retired    # retired codes, stage pairs, reasons
    python3 -I planning/plan_parts/tools/refusal_catalog.py --json       # every definition, machine-readable

Definition sources, per part:
  (1) body tables whose first header cell is `Code`, `New` or `FDCARE-REF-` (name / exit / fix columns found by
      header text: `Name`|`Refusal…`, `Exit`|`Ex`, `…fix…`|`…remedy…`|`…hint…`, `Basis…`, `Fires when`);
      a range row such as `| 461–468 | … | 7 |` is a family claim, not a definition;
  (2) `FDCARE-REF-nnn | … | §x` lines after the part's PART-REGISTERS marker;
  (3) P4's kept-code prose (§26.16 601–627, §27.17 301–329, the 461–468 paragraph) and its fix_cmd sentence.
Family (code set → one exit) sources: `Family|Sub-family … Exit … Codes` tables; `Refusals (block a–b; exit n)`
headings; prose `NAME (a–b, exit n)`; range rows; sub-family paragraphs (`Sub-family ATLAS (700–719) exits 3`,
`PN (170–174) exits 3; PN-PII (175) exits 7`, P3C's `law-edition staleness (114) → exit 6`, P5A's `form one
sub-family with exit 8`); PART-REGISTERS `NOTE | Sub-families: SPACE 130–139 exit 3; …` lines; and the
`<!-- DECL:families -->` table of PA_appendices_HIJ.md App. I.4, which declares the groups that §29, §31, §32 and
§33 delegate to it (L3). A section-scoped hundreds rule (`1xx → 3`) outside an E022 citation is reported, never
used (L3: the sub-family carries the exit).
Retirements: `ALIAS FDCARE-REF-a → FDCARE-REF-b` register rows. Typed reasons: CamelCase words in a register
row's parentheses (`507 … (exit 6; KeyReused, PlanChanged, …)`); a prose `507 KeyReused` is then not a mismatch.

Checks (spine §S10, ADJ-14, P2 ADR-GUARD-02, P4 ADR-AUTH-12 / ADR-GYM-14):
  EXIT-CONFLICT     a code carries two exits across its definitions and families
  EXIT-MISSING      no exit anywhere
  EXIT-INVALID      exit outside {2,…,9} (1 never; 0 is success, not a refusal)
  NAME-COLLISION    two definitions of one code carry different CamelCase names
  NAME-REUSE        one CamelCase name is used for two codes
  MULTI-DEFINER     a code is defined in two parts (same meaning); one owner must be named
  FAMILY-MISMATCH   a code's exit differs from a declared family containing it
  FAMILY-OVERLAP    a code sits in two declared families with different exits
  FAMILY-UNDECLARED a code is in no declared single-exit family (ADR-GUARD-02 makes this a build failure)
  FAMILY-SPARE      a declared family lists a code nobody defines (reserved spare; informational)
  NO-BLOCK          a code outside every §S10 block
  BLOCK-OWNER       defined in a section the §S10 owner column does not name
  EXIT9-SEMANTIC    exit 9 on a code that is not an unknown external outcome, or an Indeterminate-named code at 9
  EXIT-SEMANTIC     a name suffix (…Stale, …Conflict, Pii…, …Unavailable) disagrees with the §S10 exit meaning
  UNDEFINED-MENTION `FDCARE-REF-nnn` cited but defined nowhere (block-bound ranges are skipped)
  SOFT-UNDEFINED    a bare code cited as a refusal in prose, defined nowhere (heuristic; review by hand)
  FIX-MISSING       no part gives a fix_cmd or fix_hint; a bare `none` counts as missing (H.3: fix_hint required)
  PROSE-NAME-MISMATCH  a `nnn Name` citation anywhere in the parts names another code's name
  E022-LEGACY       informational: mining's hundreds rule (1xx/2xx→3, 3xx/4xx→7, 5xx→8|6) is not followed
  HUNDREDS-RULE     a part states a hundreds rule as its own family rule (L3 forbids it)
  RETIRED-MENTION   a retired code cited outside an ALIAS row (informational; the citation should move)
  RETIRED-REDEFINED a retired code is still defined in a table or register row
  STAGE-NOTE        a stage pair (128/332, 262/700; L3, L7) whose rows do not name their stage and the other code
  EXIT-SEMANTIC-REVIEWED  an EXIT-SEMANTIC hit the owning section has justified (listed in REVIEWED)
  RECOVERY-FIX      a code whose fix text names a human, an attestation or counsel resolves to ReviseRequest
                    (declared or seed); GATE-REG-01's recovery check (agents act on the class, ADR-GUARD-05)
"""
import json
import os
import re
import sys
from collections import OrderedDict, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
PARTS_DIR = os.path.dirname(HERE)
PARTS = ["P2.md", "P3A.md", "P3B.md", "P3C.md", "P4.md", "P5A.md", "P5B.md"]
APPX = "PA_appendices_HIJ.md"   # read only for its App. I.4 DECL:families table (delegated sub-families, L3)
VALID_EXITS = {2, 3, 4, 5, 6, 7, 8, 9}
# Exit → sub-family class suffix (P4's GYM-DOMAIN / AUTH-SAFE / MCP-VERIFY form; 4, 5, 9 from §S10's meanings).
EXIT_CLASS = {2: "USAGE", 3: "DOMAIN", 4: "DEGRADED", 5: "IO", 6: "STALE", 7: "SAFE", 8: "VERIFY", 9: "UNKNOWN"}
# Stage pairs (L3: 128 plan / 332 release attempt; L7: 262 ingest write / 700 render or query).
STAGE_PAIRS = [(128, 332, ("plan", "release")), (262, 700, ("ingest", "render"))]
# EXIT-SEMANTIC hits the owning section justified in its own text.
REVIEWED = {150: "OPS exits 3: a double booking is a domain refusal (§16.11 sub-family OPS)"}

# Spine §S10 as corrected (L3): (lo, hi, meaning, owner sections; a "major.minor" owner admits only that §).
BLOCKS = [
    (100, 109, "units, money, time, support", {"8", "9"}),
    (110, 119, "law editions", {"24"}),
    (120, 129, "custody and identity", {"15"}),
    (130, 139, "space and inventory", {"18"}),
    (140, 149, "trust, deposits, care", {"19", "20"}),
    (150, 199, "operations, pricing, preneed, assets, capital", {str(x) for x in range(16, 24)}),
    (200, 249, "evidence, provenance, PII", {"7", "9.5", "10.7", "11", "12"}),
    (250, 299, "data lane", {"32"}),
    (300, 349, "authority", {"27"}),
    (400, 489, "claim limits and utterance", {"17", "27"}),
    (490, 499, "claim guards", {"11"}),
    (500, 599, "integration: FA, substrate, airlocks, MCP", {"25", "28.11", "29", "30.8", "31.10", "33"}),
    (600, 699, "gym", {"26"}),
    (700, 799, "world, atlas, demand, remains units, coordination", {"13", "14", "15", "16"}),
]
# Spine §S10 (corrected): §15 declares REMAINS (750–769) and §16 OPS-COORD (770–789) in 700–799, because 120–129
# and 150–159 are full.
# Section span of each part, used when generated appendix text must name sections, never part files (L8).
PART_SPAN = {"P2.md": "§7–§12", "P3A.md": "§13–§16", "P3B.md": "§17–§20", "P3C.md": "§21–§25",
             "P4.md": "§26–§28", "P5A.md": "§29–§31, §33", "P5B.md": "§32"}
PART_PREFIX = re.compile(r"\bP(?:01|2|3A|3B|3C|4|5A|5B|6|7) (?=§|ADR-|INV-)")
SECTIONS_ONLY = False   # set by phij_refresh.py: appendix text names sections, the console names part files too
# Typed refusal recovery (P2 ADR-GUARD-05, R3-S16): the classes and the short forms App. I prints.
RECOVERY = OrderedDict([("RetryIdentical", "Retry"), ("RefreshSnapshot", "Refresh"), ("ReviseRequest", "Revise"),
                        ("ProduceEvidence", "Evidence"), ("RequestHumanAct", "HumanAct"),
                        ("ProposeAmendment", "Amend"), ("CapabilityUnavailable", "Capability"),
                        ("Reconcile", "Reconcile"), ("Terminal", "Terminal")])
# Seed default by exit class for a sub-family whose section declares no recovery default (App. I.4 states it; the
# DECL:recovery table there overrides per sub-family). ADR-GUARD-05: an unknown-effect refusal reconciles.
EXIT_RECOVERY = {2: "ReviseRequest", 3: "ReviseRequest", 4: "ProduceEvidence", 5: "RetryIdentical",
                 6: "RefreshSnapshot", 7: "Terminal", 8: "Terminal", 9: "Reconcile"}
REC_FAMILY = {}   # code -> (class, part, section) from a section's sub-family table (default column)
REC_CODE = {}     # code -> (class, part, section) from a section's per-code statement (override)
REC_NAMES = "|".join(RECOVERY)
RETIRED = {}    # code -> dict(to, part, section, note)
REASONS = defaultdict(set)   # code -> typed reasons / variants named in register rows
HUNDREDS = []   # (part, section, line) of hundreds rules stated as a part's own family rule


def PP(parts):
    """Defining parts for a console message; the section span in generated appendix text (L8)."""
    return "+".join(PART_SPAN.get(p, p) if SECTIONS_ONLY else p for p in parts)


def LOC(part, ln, sec):
    return "§%s" % sec if SECTIONS_ONLY else "%s:%d (§%s)" % (part, ln, sec)


def owner_ok(section, owners):
    s = str(section)
    return s in owners or s.split(".")[0] in owners


def where(part, section=None):
    """'P3A §15.6' on the console; '§15.6' (or the part's section span) in generated appendix text (L8)."""
    sec = str(section).strip("§ ") if section not in (None, "") else ""
    if SECTIONS_ONLY:
        return "§" + sec if sec else PART_SPAN.get(part, part.replace(".md", ""))
    return ("%s §%s" % (part.replace(".md", ""), sec)) if sec else part.replace(".md", "")


def parse_recovery_cell(cell):
    """'ProduceEvidence (ReviseRequest: 207, 208)' -> ('ProduceEvidence', {207: 'ReviseRequest', 208: ...})."""
    m = re.match(r"\s*`?(%s)`?\s*(?:\((.*)\))?" % REC_NAMES, cell or "")
    if not m:
        return None, {}
    over = {}
    for chunk in (m.group(2) or "").split(";"):
        o = re.match(r"\s*`?(%s)`?\s*:\s*(.*)" % REC_NAMES, chunk)
        if o:
            for c in expand_codes(o.group(2)):
                over[c] = o.group(1)
    return m.group(1), over


REC_PROSE = [re.compile(r"\b(\d{3}) covers [^.]*?its recovery is `(%s)`" % REC_NAMES),
             re.compile(r"(?<![\d.,$-])(\d{3}(?:(?:, | and | or )\d{3})*)\s+(?:(?:is|are)\s+)?`(%s)`" % REC_NAMES)]


def prose_recovery(lines, fname):
    """Per-code recovery statements in prose paragraphs that mention recovery (P4 §26.16, §28.11 forms)."""
    section, para, in_code = "?", [], False

    def flush():
        text = " ".join(para)
        if "ecovery" not in text:
            return
        for pat in REC_PROSE:
            for codes, cls in pat.findall(text):
                for c in expand_codes(codes):
                    REC_CODE.setdefault(c, (cls, fname, section))

    for l in lines:
        if l.startswith("```"):
            in_code = not in_code
        h = HEAD.match(l)
        if not l.strip() or l.startswith("|") or l.startswith("#") or in_code:
            if para:
                flush()
            para = []
            if h:
                section = "%s.%s" % (h.group(1), h.group(2))
            continue
        para.append(l.strip())
    if para:
        flush()

CODE_CELL = re.compile(r"^`?(?:FDCARE-REF-)?(\d{3})`?$")
RANGE_CELL = re.compile(r"^`?(?:FDCARE-REF-)?(\d{3})`?\s*[–-]\s*`?(?:FDCARE-REF-)?(\d{3})`?$")
REG_LINE = re.compile(r"^FDCARE-REF-(\d{3}) \| (.+?) \| (§.*)$")
HEAD = re.compile(r"^###\s+(\d+)\.(\d+)\b(.*)$")
HEAD2 = re.compile(r"^##\s+(\d+)\.\s")
HEAD_FAMILY = re.compile(r"block (\d{3})[–-](\d{3}); exit (\d)")
PROSE_FAMILY = re.compile(r"\b([A-Z]+-[A-Z]+) \((\d{3})[–-](\d{3}), exit (\d)\)")
HUNDREDS_RULE = re.compile(r"\b(\d)xx → (\d)\b")
CAMEL = re.compile(r"^\**`?([A-Z][a-z0-9]+(?:[A-Z][a-z0-9]+)+)`?(?=$|[\s]*[(:,]|`)")
TABLE_HEAD0 = {"code", "new", "fdcare-ref-", "fdcare-ref"}
# Name-suffix heuristics against the §S10 exit meanings (candidates for a human, never auto-fixed).
SEMANTIC = [
    (r"(Stale|Conflict)$", 6, "6 = conflict/stale"),
    (r"Pii", 7, "P2 puts PII refusals in an exit-7 family"),
    (r"Unavailable$", 5, "5 = foundation I/O"),
    (r"OutcomeUnknown$", 9, "9 = outcome unknown"),
]


def block_of(code):
    for b in BLOCKS:
        if b[0] <= code <= b[1]:
            return b
    return None


def split_row(line):
    cells, cur, i = [], "", 0
    body = line.strip()
    body = body[1:] if body.startswith("|") else body
    body = body[:-1] if body.endswith("|") else body
    while i < len(body):
        ch = body[i]
        if ch == "\\" and i + 1 < len(body) and body[i + 1] == "|":
            cur += "|"
            i += 2
            continue
        if ch == "|":
            cells.append(cur.strip())
            cur = ""
        else:
            cur += ch
        i += 1
    cells.append(cur.strip())
    return cells


def expand_codes(text):
    out = []
    for a, b in re.findall(r"(\d{3})(?:\s*[–-]\s*(\d{3}))?", text):
        lo, hi = int(a), int(b) if b else int(a)
        out.extend(range(lo, hi + 1))
    return out


def camel(name):
    m = CAMEL.match((name or "").strip())
    return m.group(1) if m else None


def first_exit(text):
    m = re.match(r"\s*`?(\d)`?\b", text or "")
    return int(m.group(1)) if m else None


def find_col(hl, pred):
    return next((k for k, c in enumerate(hl) if pred(c)), None)


def parse_part(fname):
    lines = open(os.path.join(PARTS_DIR, fname), encoding="utf-8").read().split("\n")
    defs, families, mentions, rules = [], [], [], []
    section, heading_family, in_code = "?", None, False
    reg_start = max((k for k, l in enumerate(lines) if l.strip() in ("PART-REGISTERS", "```PART-REGISTERS")),
                    default=None)
    i = 0
    while i < len(lines):
        l = lines[i]
        skip = set()
        for m in re.finditer(r"FDCARE-REF-(\d{3})\W{0,3}[–-]\W{0,3}FDCARE-REF-(\d{3})", l):
            skip.update({m.start(1), m.start(2)})
        for m in re.finditer(r"FDCARE-REF-(\d{3})", l):
            if m.start(1) not in skip:
                mentions.append((int(m.group(1)), fname, section, i + 1))
        if reg_start is not None and i >= reg_start:
            s = l.strip()
            m = REG_LINE.match(s)
            if m:
                code, text, sec = int(m.group(1)), m.group(2), m.group(3)
                ex = re.search(r"exit (\d)", text)
                name = re.split(r" \(|, exit|: ", text)[0]
                defs.append(dict(code=code, part=fname, section=sec.split(",")[0].strip("§ "), name=name,
                                 exit=int(ex.group(1)) if ex else None, fix=None, basis=None, kind="register",
                                 line=i + 1, text=text))
                for paren in re.findall(r"\(([^)]*)\)", text):
                    for w in re.findall(r"\b([A-Z][a-z0-9]+(?:[A-Z][a-z0-9]+)+)\b", paren):
                        if w != name:
                            REASONS[code].add(w)
                    if ";" in paren:
                        for w in paren.rsplit(";", 1)[1].split(","):
                            if re.match(r"^[A-Z][a-z]+(?:[A-Z][a-z0-9]+)*$", w.strip()):
                                REASONS[code].add(w.strip())
            am = re.match(r"^ALIAS FDCARE-REF-(\d{3}) → FDCARE-REF-(\d{3}) \| (.*?) \| (§.*)$", s)
            if am:
                RETIRED.setdefault(int(am.group(1)), dict(to=int(am.group(2)), parts=[], section=am.group(4),
                                                          note=am.group(3)))["parts"].append(
                    "%s %s" % (fname.replace(".md", ""), am.group(4)))
            if s.startswith("NOTE") and re.search(r"ub-famil", s):
                for nm, a, b, ex in re.findall(r"\b([A-Z][A-Z]+(?:-[A-Z]+)*) (\d{3})(?:–(\d{3}))? exit (\d)", s):
                    families.append(dict(name=nm, exit=int(ex), codes=list(range(int(a), int(b or a) + 1)),
                                         part=fname, section=s.rsplit("§", 1)[-1].strip(), line=i + 1,
                                         kind="register-note"))
            i += 1
            continue
        if l.startswith("```"):
            in_code = not in_code
            i += 1
            continue
        if in_code:
            i += 1
            continue
        h, h2 = HEAD.match(l), HEAD2.match(l)
        if h2:
            section = "%s.0" % h2.group(1)
        if h:
            section = "%s.%s" % (h.group(1), h.group(2))
            heading_family = None
            hf = HEAD_FAMILY.search(l)
            if hf and "efusal" in l:
                lo, hi, ex = int(hf.group(1)), int(hf.group(2)), int(hf.group(3))
                heading_family = ex
                families.append(dict(name="§%s heading" % section, exit=ex, codes=list(range(lo, hi + 1)),
                                     part=fname, section=section, line=i + 1))
        for m in PROSE_FAMILY.finditer(l):
            families.append(dict(name=m.group(1), exit=int(m.group(4)), part=fname, section=section, line=i + 1,
                                 codes=list(range(int(m.group(2)), int(m.group(3)) + 1))))
        if HUNDREDS_RULE.search(l) and "E022" not in l:
            HUNDREDS.append((fname, section, i + 1))
        if l.startswith("|"):
            header = split_row(l)
            j, rows = i + 2, []
            while j < len(lines) and lines[j].startswith("|"):
                rows.append((j + 1, split_row(lines[j])))
                j += 1
            hl = [c.lower().strip("` ") for c in header]
            if hl and hl[0] in TABLE_HEAD0:
                ni = find_col(hl, lambda c: c.startswith("name") or c.startswith("refusal"))
                ni = 1 if ni is None else ni
                ei = find_col(hl, lambda c: c in ("exit", "ex"))
                fi = find_col(hl, lambda c: "fix" in c or "remedy" in c or "hint" in c)
                bi = find_col(hl, lambda c: c.startswith("basis"))
                wi = find_col(hl, lambda c: c.startswith("fires"))
                for ln, cells in rows:
                    c0 = cells[0].replace(" ", "")
                    rm = RANGE_CELL.match(cells[0].strip())
                    if rm and ei is not None and ei < len(cells) and first_exit(cells[ei]) is not None:
                        families.append(dict(name="range row %s" % cells[0].strip("` "), part=fname,
                                             exit=first_exit(cells[ei]), section=section, line=ln,
                                             codes=list(range(int(rm.group(1)), int(rm.group(2)) + 1))))
                        continue
                    m = CODE_CELL.match(c0)
                    if not m:
                        continue
                    ex = first_exit(cells[ei]) if ei is not None and ei < len(cells) else None
                    if ex is None and heading_family is not None:
                        ex = heading_family
                    defs.append(dict(code=int(m.group(1)), part=fname, section=section,
                                     name=(cells[ni] if ni < len(cells) else "").strip(),
                                     exit=ex, fix=cells[fi] if fi is not None and fi < len(cells) else None,
                                     basis=cells[bi] if bi is not None and bi < len(cells) else None,
                                     when=cells[wi] if wi is not None and wi < len(cells) else None,
                                     kind="table", line=ln, text=" | ".join(cells)))
            elif hl and hl[0] in ("family", "sub-family") and "exit" in hl and "codes" in hl:
                ei, ci = hl.index("exit"), hl.index("codes")
                ri = find_col(hl, lambda c: c.startswith("recovery"))
                for ln, cells in rows:
                    ex = first_exit(cells[ei])
                    if ex is not None:
                        codes = expand_codes(cells[ci])
                        rec, over = parse_recovery_cell(cells[ri]) if ri is not None and ri < len(cells) else \
                            (None, {})
                        families.append(dict(name=cells[0], exit=ex, codes=codes, part=fname,
                                             section=section, line=ln, recovery=rec))
                        for c in codes:
                            if rec:
                                REC_FAMILY.setdefault(c, (rec, fname, section))
                        for c, cls in over.items():
                            REC_CODE.setdefault(c, (cls, fname, section))
            i = j
            continue
        i += 1
    if fname == "P4.md":
        kept, kept_fam = parse_p4_kept(lines)
        defs.extend(kept)
        families.extend(kept_fam)
    families.extend(paragraph_families(lines, fname, defs, reg_start))
    prose_recovery(lines[:reg_start] if reg_start is not None else lines, fname)
    return defs, families, mentions


SUBFAM_CAPS = re.compile(r"(?<![\w-])([A-Z][A-Z]+(?:-[A-Z]+)*) \(([\d–,\s-]+)\)([^.;]*?)\bexits? (\d)\b")
SUBFAM_DESC = re.compile(r"([a-z][a-z ,/-]*?) \(([\d–,\s]+)\) → exit (\d)")
SUBFAM_ONE = re.compile(r"form one sub-family with exit (\d)")


def paragraph_families(lines, fname, defs, reg_start):
    """Sub-family declarations written as prose paragraphs (P3A, P3B, P3C, P5A forms; see the module doc)."""
    out, section, para, start, in_code = [], "?", [], 0, False
    end = reg_start if reg_start is not None else len(lines)

    def flush():
        text = " ".join(para)
        if not re.search(r"ub-famil", text):
            return
        for nm, codes, _, ex in SUBFAM_CAPS.findall(text):
            out.append(dict(name=nm, exit=int(ex), codes=expand_codes(codes), part=fname, section=section,
                            line=start, kind="prose"))
        for nm, codes, ex in SUBFAM_DESC.findall(text):
            out.append(dict(name=nm.strip(" ,"), exit=int(ex), codes=expand_codes(codes), part=fname,
                            section=section, line=start, kind="prose"))
        for ex in SUBFAM_ONE.findall(text):
            codes = sorted({d["code"] for d in defs if d["section"] == section and d["kind"] == "table"})
            out.append(dict(name="§%s sub-family" % section, exit=int(ex), codes=codes, part=fname,
                            section=section, line=start, kind="prose"))

    for i, l in enumerate(lines[:end]):
        if l.startswith("```"):
            in_code = not in_code
        h, h2 = HEAD.match(l), HEAD2.match(l)
        if not l.strip() or l.startswith("|") or l.startswith("#") or in_code:
            if para:
                flush()
            para = []
            if h:
                section = "%s.%s" % (h.group(1), h.group(2))
            elif h2:
                section = "%s.0" % h2.group(1)
            continue
        if not para:
            start = i + 1
        para.append(l.strip())
    if para:
        flush()
    return out


def appendix_families():
    """App. I.4's DECL:families table: groups §29, §31, §32, §33 delegate to the appendix (L3)."""
    path = os.path.join(PARTS_DIR, APPX)
    if not os.path.exists(path):
        return []
    text = open(path, encoding="utf-8").read()
    m = re.search(r"<!-- DECL:families -->\n(.*?)<!-- /DECL:families -->", text, re.S)
    if not m:
        return []
    out = []
    for l in m.group(1).split("\n"):
        if not l.startswith("|") or l.startswith("|---"):
            continue
        cells = split_row(l)
        if cells[0].lower() in ("sub-family", "family"):
            continue
        ex = first_exit(cells[1])
        if ex is not None:
            out.append(dict(name=cells[0].strip("` "), exit=ex, codes=expand_codes(cells[2]), part=APPX,
                            section=cells[3].strip("§ ") if len(cells) > 3 else "I.4", line=0, kind="appendix"))
    m = re.search(r"<!-- DECL:recovery -->\n(.*?)<!-- /DECL:recovery -->", text, re.S)
    for l in (m.group(1).split("\n") if m else []):
        cells = split_row(l) if l.startswith("|") and not l.startswith("|---") else []
        if len(cells) > 1 and cells[1].strip("` ") in RECOVERY:
            key, cls = cells[0].strip("` "), cells[1].strip("` ")
            if re.match(r"^\d{3}", key):
                for c in expand_codes(key):
                    REC_SEED[c] = cls
            else:
                REC_SEED[key] = cls
    return out


REC_SEED = {}   # sub-family id or code -> recovery class (App. I.4 DECL:recovery: seed exceptions to EXIT_RECOVERY)


def recovery_of(code, fam_id, exit_):
    """(class, declared) for a code: the section's per-code override, else its sub-family default, else the
    App. I.4 seed (DECL:recovery row, else the exit-class rule). declared is False for a seed value."""
    if code in REC_CODE:
        return REC_CODE[code][0], True
    if code in REC_FAMILY:
        return REC_FAMILY[code][0], True
    if code in REC_SEED:
        return REC_SEED[code], False
    if fam_id in REC_SEED:
        return REC_SEED[fam_id], False
    return EXIT_RECOVERY.get(exit_), False


def rec_short(cls, declared=True):
    return (RECOVERY.get(cls, cls or "?")) + ("" if declared else "*")


def parse_p4_kept(lines):
    """Kept-code prose in P4 §26.16 (601–627), §27.17 (301–329) and the 461–468 paragraph."""
    out, fams, blocks = [], [], []
    text, section, grab = [], "?", False
    fixes = {}
    for idx, l in enumerate(lines):
        h = HEAD.match(l)
        if h:
            section = "%s.%s" % (h.group(1), h.group(2))
        if l.startswith("Their `fix_cmd`s"):
            joined = l + " " + (lines[idx + 1] if idx + 1 < len(lines) else "")
            for codes, cmd in re.findall(r"(\d{3}(?:/\d{3})*) → (`[^`]+`(?: or `[^`]+`)?)", joined):
                for c in codes.split("/"):
                    fixes[int(c)] = cmd.replace("`gym", "`fdcare gym").replace("`doctor", "`fdcare doctor")
        if l.startswith("**Kept forestry codes**") or l.startswith("**461–468**"):
            grab, text = True, [(idx + 1, l)]
            continue
        if grab:
            if not l.strip() or l.startswith("|") or l.startswith("#"):
                if l.strip() == "" and text and text[-1][1].endswith(":"):
                    continue
                blocks.append((section, text))
                grab = False
            else:
                text.append((idx + 1, l))
    for section, text in blocks:
        joined = " ".join(t for _, t in text)
        ex_m = re.search(r"exit (\d)", joined)
        para_exit = int(ex_m.group(1)) if ex_m else None
        joined = re.sub(r"\*\*[^*]*\*\*", " ", joined)
        joined = re.sub(r"(?:^|\s)-\s+(?=\d{3}\b)", "; ", joined)
        line0, codes = text[0][0], []
        for m in re.finditer(r"(?:^|[;.:]\s|\s)(\d{3}) (?!–)([^;]+?)"
                             r"(?=(?:;|\.)\s+\d{3} |;\s*$|\.\s*$|\.\s+[A-Z]|$)", joined):
            code = int(m.group(1))
            if not (301 <= code <= 329 or 461 <= code <= 468 or 601 <= code <= 627):
                continue
            name = re.sub(r"\s+", " ", m.group(2).strip().rstrip(".;"))
            codes.append(code)
            out.append(dict(code=code, part="P4.md", section=section, name=name, basis=None,
                            exit=para_exit if 461 <= code <= 468 else None, fix=fixes.get(code),
                            kind="kept-prose", line=line0, text=name))
        if para_exit is not None and codes:
            fams.append(dict(name="§%s kept paragraph" % section, exit=para_exit, codes=sorted(codes), part="P4.md",
                             section=section, line=line0))
    return out, fams


def soft_mentions():
    """Bare codes cited as refusals in prose (`refuses 345`, `(618)` near `refus`/`G-`/`exit`); heuristic."""
    out = []
    pat = re.compile(r"(?:refus\w*\s+(?:with\s+)?|\(|\bcode\s+)(\d{3})(?=[),;\s])")
    for p in PARTS:
        section, in_code = "?", False
        for i, l in enumerate(open(os.path.join(PARTS_DIR, p), encoding="utf-8").read().split("\n")):
            if l.startswith("```"):
                in_code = not in_code
            h = HEAD.match(l)
            if h:
                section = "%s.%s" % (h.group(1), h.group(2))
            if not re.search(r"refus|\bG-[A-Z]|exit", l):
                continue
            for m in pat.finditer(l):
                tail = l[m.end(1):m.end(1) + 6]
                if " bots" in tail or ")" == tail[:1] and l[max(0, m.start(1) - 1)] == "(" and "403" == m.group(1):
                    continue
                out.append((int(m.group(1)), p, section, i + 1))
    return out


def prose_names():
    """`nnn Name` / `FDCARE-REF-nnn Name` citations in every part (incl. P01 and PA), for cross-part name checks."""
    out = []
    pat = re.compile(r"(?<![\d.,$-])(?:FDCARE-REF-)?(\d{3})`?\s+`?([A-Z][a-z0-9]+(?:[A-Z][a-z0-9]+)+)`?")
    files = PARTS + ["P01_lead.md", "PA_appendices_ABCDG.md"]
    for p in files:
        path = os.path.join(PARTS_DIR, p)
        if not os.path.exists(path):
            continue
        section = "?"
        for i, l in enumerate(open(path, encoding="utf-8").read().split("\n")):
            h = HEAD.match(l)
            if h:
                section = "%s.%s" % (h.group(1), h.group(2))
            if REG_LINE.match(l.strip()):
                continue
            for m in pat.finditer(l):
                code = int(m.group(1))
                if block_of(code) is not None:
                    out.append((code, m.group(2), p, section, i + 1))
    return out


def build():
    RETIRED.clear()
    REASONS.clear()
    REC_FAMILY.clear()
    REC_CODE.clear()
    REC_SEED.clear()
    del HUNDREDS[:]
    defs, families, mentions = [], [], []
    for p in PARTS:
        d, f, m = parse_part(p)
        defs += d
        families += f
        mentions += m
    families += appendix_families()
    cat = defaultdict(list)
    for d in defs:
        cat[d["code"]].append(d)
    fam_of = defaultdict(list)
    for f in families:
        for c in f["codes"]:
            fam_of[c].append(f)
    return dict(cat), families, dict(fam_of), mentions


def canonical(code, ds, fam_of):
    exits = sorted({d["exit"] for d in ds if d["exit"] is not None})
    fexits = sorted({f["exit"] for f in fam_of.get(code, [])})
    allx = sorted(set(exits) | set(fexits))
    body = [d for d in ds if d["kind"] != "register"]
    names = [camel(d["name"]) for d in ds if camel(d["name"])]
    pick = body[0] if body else ds[0]
    name = names[0] if names else pick["name"]
    if not names:
        name = re.sub(r"^\*\*|\*\*$", "", name).strip()
        name = name[:1].upper() + name[1:]
    fix = next((d["fix"] for d in body if d.get("fix")), None)
    secs = []
    for d in body + [d for d in ds if d["kind"] == "register"]:
        if d["section"] not in secs:
            secs.append(d["section"])
    parts = sorted({d["part"] for d in ds})
    return dict(code=code, name=name, exit=allx[0] if len(allx) == 1 else None, exits=allx, sections=secs,
                parts=parts, fix=fix, basis=next((d["basis"] for d in body if d.get("basis")), None))


HUMAN_FIX = re.compile(r"\b(human|attest\w*|counsel)\b", re.I)


def checks(cat, families, fam_of, mentions):
    issues = []
    camel_codes = defaultdict(set)
    fam_ids = fam_id_map(families)
    for code, ds in sorted(cat.items()):
        c = canonical(code, ds, fam_of)
        rec, _ = recovery_of(code, fam_ids.get(code, "—"), c["exit"])
        if rec == "ReviseRequest" and c["fix"] and HUMAN_FIX.search(c["fix"]):
            issues.append(("RECOVERY-FIX", code, "%s: fix names a human act, attestation or counsel; class is "
                                                 "ReviseRequest" % c["name"]))
        if len(c["exits"]) > 1:
            src = sorted({"%s:%s" % (d["part"], d["exit"]) for d in ds if d["exit"] is not None} |
                         {"%s[%s]:%s" % (f["part"], f["name"], f["exit"]) for f in fam_of.get(code, [])})
            issues.append(("EXIT-CONFLICT", code, "exits %s from %s" % (c["exits"], ", ".join(src))))
        if not c["exits"]:
            issues.append(("EXIT-MISSING", code, "no exit in any definition or family"))
        if not c["fix"] or c["fix"].strip().strip("`").lower() in ("none", "—", "-"):
            issues.append(("FIX-MISSING", code, "no fix_cmd or fix_hint text in any part (%s)" % (
                where("+".join(c["parts"]), c["sections"][0]))))
        for x in c["exits"]:
            if x not in VALID_EXITS:
                issues.append(("EXIT-INVALID", code, "exit %d" % x))
        names = sorted({camel(d["name"]) for d in ds if camel(d["name"])})
        for n in names:
            camel_codes[n].add(code)
        if len(names) > 1:
            issues.append(("NAME-COLLISION", code, " vs ".join(names)))
        if len(c["parts"]) > 1:
            issues.append(("MULTI-DEFINER", code, "%s (§%s) :: %s" % (PP(c["parts"]), "/§".join(c["sections"]),
                                                                       names[0] if names else c["name"])))
        fams = fam_of.get(code, [])
        fx = sorted({f["exit"] for f in fams})
        if len(fx) > 1:
            issues.append(("FAMILY-OVERLAP", code, "; ".join("%s %s exit %d" % (PP([f["part"]]), f["name"], f["exit"])
                                                            for f in fams)))
        for f in fams:
            for d in ds:
                if d["exit"] is not None and d["exit"] != f["exit"]:
                    issues.append(("FAMILY-MISMATCH", code, "%s %s says exit %d; %s %s says exit %d" % (
                        PP([f["part"]]), f["name"], f["exit"], PP([d["part"]]), d["kind"], d["exit"])))
        if not fams:
            issues.append(("FAMILY-UNDECLARED", code, "%s exit %s" % (where("+".join(c["parts"]), c["sections"][0]),
                                                                         c["exit"])))
        b = block_of(code)
        if b is None:
            issues.append(("NO-BLOCK", code, "outside every §S10 block"))
        else:
            for s in c["sections"]:
                if not re.match(r"^\d", str(s)):
                    continue
                if not owner_ok(s, b[3]):
                    issues.append(("BLOCK-OWNER", code, "block %d–%d owner §%s; defined in §%s (%s)" % (
                        b[0], b[1], "/".join(sorted(b[3], key=lambda x: [int(y) for y in x.split(".")])), s,
                        PP(c["parts"]))))
        if code in RETIRED:
            issues.append(("RETIRED-REDEFINED", code, "retired to %d but defined in %s" % (
                RETIRED[code]["to"], PP(c["parts"]))))
        if c["exit"] == 9:
            nm = (c["name"] + " " + " ".join(str(d.get("when") or "") for d in ds)).lower()
            if "indeterminate" in nm or not re.search(r"unknown|died|timed out|outcome", nm):
                issues.append(("EXIT9-SEMANTIC", code, c["name"]))
        cn = names[0] if names else ""
        for pat, want, why in SEMANTIC:
            if cn and re.search(pat, cn) and c["exit"] is not None and c["exit"] != want:
                kind = "EXIT-SEMANTIC-REVIEWED" if code in REVIEWED else "EXIT-SEMANTIC"
                issues.append((kind, code, "%s exits %d; spine §S10 meaning suggests %d (%s)%s" % (
                    cn, c["exit"], want, why, "; " + REVIEWED[code] if code in REVIEWED else "")))
        big = code // 100
        legacy = {1: {3}, 2: {3}, 3: {7}, 4: {7}, 5: {6, 8}}.get(big)
        if legacy and c["exit"] is not None and c["exit"] not in legacy:
            issues.append(("E022-LEGACY", code, "exit %d; mining rule %dxx → %s" % (c["exit"], big,
                                                                               "|".join(map(str, sorted(legacy))))))
    for n, codes in sorted(camel_codes.items()):
        if len(codes) > 1:
            issues.append(("NAME-REUSE", min(codes), "%s used for %s" % (n, sorted(codes))))
    seen_spare = set()
    for f in families:
        spare = [c for c in f["codes"] if c not in cat and c not in RETIRED]
        key = (f["part"], tuple(spare))
        if spare and key not in seen_spare:
            seen_spare.add(key)
            at = where(f["part"], f["section"]) if SECTIONS_ONLY else f["part"]
            name = "" if SECTIONS_ONLY and f["name"].startswith("§") else " " + f["name"]
            issues.append(("FAMILY-SPARE", spare[0], "%s%s exit %d lists undefined %s" % (
                at, name, f["exit"], compress(spare))))
    texts = {}
    for code, part, sec, ln in mentions:
        if code in cat:
            continue
        if code in RETIRED:
            lines = texts.setdefault(part, open(os.path.join(PARTS_DIR, part), encoding="utf-8").read().split("\n"))
            if not lines[ln - 1].strip().startswith("ALIAS "):
                issues.append(("RETIRED-MENTION", code, "%s; use %d" % (LOC(part, ln, sec),
                                                                             RETIRED[code]["to"])))
            continue
        issues.append(("UNDEFINED-MENTION", code, LOC(part, ln, sec)))
    for code, part, sec, ln in soft_mentions():
        if code not in cat and code not in RETIRED and block_of(code) is not None:
            issues.append(("SOFT-UNDEFINED", code, LOC(part, ln, sec)))
    for code, name, part, sec, ln in prose_names():
        known = {camel(d["name"]) for d in cat.get(code, []) if camel(d["name"])}
        if known and name not in known and name not in REASONS.get(code, ()):
            issues.append(("PROSE-NAME-MISMATCH", code, "%s says %s; defined as %s" % (
                LOC(part, ln, sec), name, "/".join(sorted(known)))))
    for part, sec, ln in HUNDREDS:
        issues.append(("HUNDREDS-RULE", 0, "%s states a hundreds rule (L3: sub-family rule)" % (
            LOC(part, ln, sec))))
    for a, b, words in STAGE_PAIRS:
        for x, y, w in ((a, b, words[0]), (b, a, words[1])):
            text = " ".join(d.get("text", "") + " " + d.get("name", "") for d in cat.get(x, []))
            if str(y) not in text or w not in text.lower():
                issues.append(("STAGE-NOTE", x, "no row of %d names its %s stage and cites %d" % (x, w, y)))
    seen, out = set(), []
    for it in issues:
        if it not in seen:
            seen.add(it)
            out.append(it)
    return out


def compress(codes):
    codes, out = sorted(set(codes)), []
    for c in codes:
        if out and c == out[-1][1] + 1:
            out[-1][1] = c
        else:
            out.append([c, c])
    return ", ".join("%d" % a if a == b else "%d–%d" % (a, b) for a, b in out)


def fit(row_fn, fix, width):
    """Shrink the fix cell until the row fits; never split a row."""
    row = row_fn(fix)
    while len(row) > width and len(fix) > 8:
        n = len(fix) - (len(row) - width) - 1
        cut = fix[:n]
        if n < len(fix) and re.match(r"[\w-]", fix[n]) and re.search(r"[\w-]$", cut):
            cut = re.sub(r"[\w-]+$", "", cut)    # never split an ID or word; the full text follows the table
        fix = cut.rstrip(" ,;/(") + "…"
        if fix.count("`") % 2:
            fix = fix.replace("`", "")
        row = row_fn(fix)
    return row


def md_table(cat, fam_of, families=None, width=118):
    """The I.5 table. A fix cell shortened to fit 118 columns is listed again in full after the table, so every
    `fix_cmd` stays copyable; the list needs no pipe escapes."""
    ids = fam_id_map(families) if families is not None else {}
    head = "| Code | Name | Exit | Sub-family | Recovery | § | Fix (`fix_cmd` or hint) |"
    rows = [head, "|---|---|---|---|---|---|---|"]
    full = []
    for code in sorted(cat):
        c = canonical(code, cat[code], fam_of)
        ex = str(c["exit"]) if c["exit"] is not None else "/".join(map(str, c["exits"])) + "!" if c["exits"] else "?"
        name = c["name"].replace("|", "\\|")
        if len(name) > 36:
            name = name[:35].rstrip(" ,;(") + "…"
        if name.count("`") % 2:
            name = name.replace("`", "")
        sec = "/".join(c["sections"][:2])
        fam = ids.get(code, "—")
        rec = rec_short(*recovery_of(code, fam, c["exit"]))
        plain = (c["fix"] or "—").replace("\\|", "|")
        if SECTIONS_ONLY:            # a quoted hint keeps its § but drops the part-file name (L8)
            plain = PART_PREFIX.sub("", plain)
        fix = plain.replace("|", "\\|")
        row = fit(lambda f: "| %d | %s | %s | %s | %s | %s | %s |" % (code, name, ex, fam, rec, sec, f), fix, width)
        if not row.endswith(" %s |" % fix):
            full.append((code, plain))
        rows.append(row)
    if full:
        import textwrap
        rows += ["", "Full text of the fix cells shortened above:", ""]
        for code, plain in full:
            rows += [ln.replace("\u00a0", " ") for ln in textwrap.wrap(
                "- **%d.**\u00a0%s" % (code, plain), width, break_on_hyphens=False, subsequent_indent="  ")]
    return rows


def sec_compact(nums):
    """[25, 28, 29, 30, 31, 33] -> '§25, 28–31, 33' (one § sign keeps generated rows inside 118 columns).
    Subsection owners ('9.5', '28.11') follow the whole-section runs."""
    whole = sorted({int(n) for n in nums if "." not in str(n)})
    subs = sorted({str(n) for n in nums if "." in str(n)}, key=lambda x: [int(y) for y in x.split(".")])
    parts = ([compress(whole)] if whole else []) + subs
    return ("§" + ", ".join(parts)) if parts else "—"


def blocks_table(cat, fam_of):
    rows = ["| Block | Meaning | Owner § (spine) | Codes defined | n | Exits | Defining § |",
            "|---|---|---|---|---|---|---|"]
    for lo, hi, meaning, owners in BLOCKS:
        codes = [c for c in sorted(cat) if lo <= c <= hi]
        exits, secs = set(), set()
        for c in codes:
            cc = canonical(c, cat[c], fam_of)
            exits.update(cc["exits"])
            secs.update(s.split(".")[0] for s in cc["sections"])
        own = sec_compact(owners)
        cells = [lo, hi, meaning, own, compress(codes) or "—", len(codes), compress(sorted(exits)) or "—",
                 sec_compact(secs)]
        row = "| %d–%d | %s | %s | %s | %d | %s | %s |" % tuple(cells)
        while len(row) > 118 and len(cells[2]) > 8:
            cells[2] = cells[2][:len(cells[2]) - 2].rstrip(" ,:") + "…"
            row = "| %d–%d | %s | %s | %s | %d | %s | %s |" % tuple(cells)
        rows.append(row)
    return rows


def families_table(cat, families, fam_of):
    """Declared families, then derived (part §, exit) sets for every undeclared code."""
    rows = ["| Family | Source | Exit | Codes |", "|---|---|---|---|"]
    for f in families:
        rows.append("| %s | %s §%s | %d | %s |" % (f["name"], f["part"].replace(".md", ""), f["section"], f["exit"],
                                                  compress(f["codes"])))
    derived = defaultdict(list)
    for code in sorted(cat):
        if code in fam_of:
            continue
        c = canonical(code, cat[code], fam_of)
        b = block_of(code)
        derived[(b[0] if b else 0, c["exit"], "+".join(p.replace(".md", "") for p in c["parts"]))].append(code)
    for (lo, ex, parts), codes in sorted(derived.items(), key=lambda kv: (kv[0][0], kv[1][0])):
        rows.append("| derived %d-%s | %s | %s | %s |" % (lo, ex, parts, ex, compress(codes)))
    return rows


def derived_table(cat, fam_of):
    """Only the undeclared codes, grouped by (§S10 block, defining part §), split by exit: the family seed."""
    rows = ["| Block | %s | Codes by exit (`exit: codes`) |" % ("Defining §" if SECTIONS_ONLY else "Defining part · §"),
            "|---|---|---|"]
    groups = defaultdict(lambda: defaultdict(list))
    for code in sorted(cat):
        if code in fam_of:
            continue
        c = canonical(code, cat[code], fam_of)
        b = block_of(code)
        secs = sorted({s.split(".")[0] for s in c["sections"]}, key=int)
        key = (b[0] if b else 0, b[1] if b else 0, "+".join(p.replace(".md", "") for p in c["parts"]),
               "/".join("§" + x for x in secs))
        groups[key][c["exit"]].append(code)
    for (lo, hi, parts, secs), by_exit in sorted(groups.items(), key=lambda kv: (kv[0][0], kv[0][3])):
        cell = " · ".join("%s: %s" % (ex, compress(codes)) for ex, codes in sorted(by_exit.items(), key=str))
        rows.append("| %d–%d | %s %s | %s |" % (lo, hi, parts, secs, cell))
    if len(rows) == 2:
        rows.append("| — | none | every defined code is in a declared sub-family |")
    return rows


# Registry keys for part-declared sub-families that the declaring section names only by description. The part's
# description stays the family's `contents`; the key is what `refusal_families.toml` stores (App. H.3).
KEYS = {
    "Units, money, time, support": "UNITS", "Claim evidence; source evidence (B6)": "EVIDENCE",
    "PII and confidentiality": "PII", "Forecast registry": "FCST", "Conflict and staleness": "STALE",
    "Verification": "VERIFY", "Ledger, determinism, identity, conflicts": "LEDGER", "Claim guards": "GUARD",
    "asset availability unknown": "ASSET-DEGRADED", "asset evidence, calendar and clock conflicts": "ASSET-STALE",
    "workforce infeasible": "WORK-DOMAIN", "workforce rule indeterminate": "WORK-DEGRADED",
    "credential and calendar conflicts": "WORK-STALE", "capital infeasible": "CAP-DOMAIN",
    "capital prerequisite or diligence support unknown": "CAP-DEGRADED", "capital snapshot stale": "CAP-STALE",
    "capital reconciliation": "CAP-VERIFY", "law-edition refusals": "LAW-DOMAIN",
    "law-edition staleness": "LAW-STALE", "§30.8 sub-family": "SCOPE-VERIFY",
    # Round 3 (the declaring sections' descriptions; App. I.4's DECL rows carry the same keys)
    "workforce rule or exposure bound indeterminate": "WORK-DEGRADED", "lane capability": "SUB-LANE-SAFE",
    "recovery checkpoint, column artifact and closure reproducibility": "SUB-RECOVERY-VERIFY",
    "surface encoding": "FSIM-SURFACE-VERIFY", "calibration insufficient": "FSIM-CALIB-DEGRADED",
    "measurand mismatch": "FSIM-MEASURAND-DOMAIN",
}
PRIORITY = {"appendix": 0, "prose": 1, "table": 1, "register-note": 2}


def family_rows(families):
    """Collapse duplicate declarations: one row per (exit, code set); subsets of a named family drop out."""
    groups = OrderedDict()
    for f in families:
        key = (f["exit"], tuple(sorted(set(f["codes"]))))
        groups.setdefault(key, []).append(f)
    rows = []
    for (ex, codes), fs in groups.items():
        named = sorted(fs, key=lambda f: (PRIORITY.get(f.get("kind"), 3) if not f["name"].startswith(("§", "range"))
                                          else 9))
        best = named[0]
        name = best["name"]
        fid = name if re.match(r"^[A-Z][A-Z-]+$", name) else KEYS.get(name, name)
        declared = []
        # In appendix text a register NOTE's one § can name a sibling section; the body declaration names its own.
        body = [f for f in fs if f.get("kind") != "register-note"]
        for f in (body if SECTIONS_ONLY and body else fs):
            tag = "App. I.4" if f["part"] == APPX else where(f["part"], f["section"])
            if f.get("kind") == "register-note" and not SECTIONS_ONLY:
                tag = "%s registers" % f["part"].replace(".md", "")
            if tag not in declared:
                declared.append(tag)
        rows.append(dict(id=fid, exit=ex, codes=list(codes), declared=declared,
                         contents=name if fid != name else ""))
    out = []
    for r in rows:
        sup = [o for o in rows if o is not r and o["exit"] == r["exit"] and set(r["codes"]) < set(o["codes"])
               and re.match(r"^[A-Z][A-Z-]+$", o["id"])]
        if sup and not re.match(r"^[A-Z][A-Z-]+$", r["id"]):
            sup[0]["declared"].extend(d for d in r["declared"] if d not in sup[0]["declared"])
            continue
        out.append(r)
    return out


def fam_id_map(families):
    m = {}
    for r in family_rows(families):
        for c in r["codes"]:
            m.setdefault(c, r["id"])
    return m


def family_recovery(r, cat):
    """A sub-family's recovery default and per-code overrides, short forms: 'Evidence (Revise: 207, 208)'.
    A seed value (no section declares it) carries '*'."""
    defined = [c for c in r["codes"] if c in cat] or r["codes"]
    got = [recovery_of(c, r["id"], r["exit"]) for c in defined]
    fam_decl = [REC_FAMILY[c][0] for c in defined if c in REC_FAMILY]
    if fam_decl:
        base = (max(set(fam_decl), key=fam_decl.count), True)
    else:
        base = (REC_SEED.get(r["id"]) or EXIT_RECOVERY.get(r["exit"]), False)
    over = defaultdict(list)
    for c, g in zip(defined, got):
        if g[0] != base[0]:
            over[rec_short(*g)].append(c)
    tail = "; ".join("%s: %s" % (k, compress(v)) for k, v in sorted(over.items()))
    return rec_short(*base) + (" (%s)" % tail if tail else "")


def families_seed_table(cat, families, skip_appendix=False):
    """Declared sub-families; with skip_appendix, rows App. I.4's DECL table declares are left out (that
    hand-written table sits beside this one in the appendix and lists them with the section they serve)."""
    rows = ["| Sub-family | Exit | Codes | Recovery (default; overrides) | Declared by |", "|---|---|---|---|---|"]
    for r in sorted(family_rows(families), key=lambda r: (min(r["codes"]), r["exit"])):
        if skip_appendix and "App. I.4" in r["declared"]:
            continue
        defined = [c for c in r["codes"] if c in cat]
        spare = [c for c in r["codes"] if c not in cat and c not in RETIRED]
        codes = compress(defined) + (" (spare %s)" % compress(spare) if spare else "")
        rec = family_recovery(r, cat)
        row = "| %s | %d | %s | %s | %s |" % (r["id"], r["exit"], codes, rec, ", ".join(r["declared"]))
        if len(row) > 118:
            row = "| %s | %d | %s | %s | %s |" % (r["id"], r["exit"], codes, rec, r["declared"][0])
        if len(row) > 118 and " (" in rec:     # overrides stay listed per code in I.5
            n = len(re.findall(r"\d{3}", rec.split(" (", 1)[1]))
            rec = "%s (%d override%s: I.5)" % (rec.split(" (", 1)[0], n, "s" if n > 1 else "")
            row = "| %s | %d | %s | %s | %s |" % (r["id"], r["exit"], codes, rec, r["declared"][0])
        rows.append(row)
    return rows


def decl_recovery_table(cat, families):
    """The recovery each App. I.4 DECL sub-family resolves to (seed or section-declared), for the I.4 note."""
    out = []
    for r in sorted(family_rows(families), key=lambda r: (min(r["codes"]), r["exit"])):
        if "App. I.4" in r["declared"]:
            out.append("%s %s" % (r["id"], family_recovery(r, cat)))
    return out


def snapshot_names():
    """Names of codes as the r0 snapshots defined them (for retired codes)."""
    global PARTS_DIR
    snap = os.path.join(PARTS_DIR, "snapshots", "r0")
    if not os.path.isdir(snap):
        return {}
    saved, saved_r, saved_q, saved_h = PARTS_DIR, dict(RETIRED), {k: set(v) for k, v in REASONS.items()}, \
        list(HUNDREDS)
    saved_rf, saved_rc = dict(REC_FAMILY), dict(REC_CODE)
    PARTS_DIR = snap
    names = {}
    try:
        for p in PARTS:
            if os.path.exists(os.path.join(snap, p)):
                for d in parse_part(p)[0]:
                    n = camel(d["name"])
                    if n:
                        names.setdefault(d["code"], n)
    finally:
        PARTS_DIR = saved
        RETIRED.clear()
        RETIRED.update(saved_r)
        REASONS.clear()
        REASONS.update(saved_q)
        HUNDREDS[:] = saved_h
        REC_FAMILY.clear()
        REC_FAMILY.update(saved_rf)
        REC_CODE.clear()
        REC_CODE.update(saved_rc)
    return names


def retired_table(cat):
    names = snapshot_names()
    rows = ["| Retired | Former name (r0) | Now | Where retired | Note |", "|---|---|---|---|---|"]
    for code in sorted(RETIRED):
        r = RETIRED[code]
        to = r["to"]
        to_name = canonical(to, cat[to], {})["name"] if to in cat else "?"
        at = ", ".join(dict.fromkeys(x.split(" ", 1)[-1] if SECTIONS_ONLY else x for x in r["parts"]))
        row = "| %d | %s | %d %s | %s | %s |" % (code, names.get(code, "—"), to, to_name, at, r["note"])
        if len(row) > 118:
            row = row[:115].rstrip(" ,;(") + "… |"
        rows.append(row)
    return rows


def stage_table(cat):
    rows = ["| Code | Name | Exit | Stage it refuses | Other stage |", "|---|---|---|---|---|"]
    stages = {128: "a plan containing the release", 332: "the release attempt",
              262: "an ingest write storing an imputed number as an observation",
              700: "rendering or querying a number for a non-known attribute"}
    for a, b, _ in STAGE_PAIRS:
        for x, y in ((a, b), (b, a)):
            c = canonical(x, cat[x], {})
            rows.append("| %d | %s | %s | %s | %d |" % (x, c["name"].split(" (")[0], c["exit"], stages[x], y))
    return rows


def reasons_table(cat):
    rows = ["| Code | Name | Typed reasons or variants (register rows) |", "|---|---|---|"]
    for code in sorted(REASONS):
        if code in cat and REASONS[code]:
            c = canonical(code, cat[code], {})
            rows.append("| %d | %s | %s |" % (code, c["name"], ", ".join(sorted(REASONS[code]))))
    return rows


def main():
    cat, families, fam_of, mentions = build()
    if "--derived" in sys.argv:
        print("\n".join(derived_table(cat, fam_of)))
        return
    if "--json" in sys.argv:
        print(json.dumps({str(k): v for k, v in sorted(cat.items())}, ensure_ascii=False, indent=1))
        return
    if "--blocks" in sys.argv:
        print("\n".join(blocks_table(cat, fam_of)))
        return
    if "--families" in sys.argv:
        print("\n".join(families_table(cat, families, fam_of)))
        return
    if "--seed" in sys.argv:
        print("\n".join(families_seed_table(cat, families)))
        return
    if "--retired" in sys.argv:
        print("\n".join(retired_table(cat)))
        print("\n".join(stage_table(cat)))
        print("\n".join(reasons_table(cat)))
        return
    issues = checks(cat, families, fam_of, mentions)
    if "--checks" not in sys.argv:
        print("\n".join(md_table(cat, fam_of, families)))
        print()
    kinds = defaultdict(int)
    for k, _, _ in issues:
        kinds[k] += 1
    print("codes: %d  definitions: %d  families: %d  findings: %s" % (
        len(cat), sum(len(v) for v in cat.values()), len(families),
        ", ".join("%s %d" % kv for kv in sorted(kinds.items()))))
    for kind, code, msg in issues:
        print("%s %d %s" % (kind, code, msg))


if __name__ == "__main__":
    main()
