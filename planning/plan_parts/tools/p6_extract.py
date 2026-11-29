#!/usr/bin/env python3
"""Extract Part VI registers (GATE, DECIDE, KILL, OPEN, PM, RISK, KA/KAT, PX) from the plan parts.

Usage: python3 -I tools/p6_extract.py <plan_parts_dir> <out_dir>

Reads every part's PART-REGISTERS block and body, and writes:
  <out_dir>/p6_index.json   one record per ID: registered rows (part, meaning, section) and body mentions
  <out_dir>/p6_defs.md      the defining paragraph of each ID (bold bullet or table row in its defining part)
  <out_dir>/p6_report.txt   counts, IDs registered by more than one part, IDs used but never registered
  <out_dir>/p6_compact.tsv  id, registering part, meaning, section, first mention per part
  <out_dir>/p6_aliases.tsv  alias, canonical, part, line, section (from `ALIAS old → new` register rows)
Read-only on the parts. Standard library only.
"""
import json
import pathlib
import re
import sys

PARTS = ["P01_lead.md", "P2.md", "P3A.md", "P3B.md", "P3C.md", "P4.md", "P5A.md", "P5B.md",
         "PA_appendices_ABCDG.md"]
# a trailing "-<class>" placeholder is part of the id (P4 registers GATE-PROMOTE-<class>)
# a segment may end in one lower-case letter after a digit (OPEN-LIC-1a, UA-FSIM-25b)
SEG = r"[A-Z0-9]+(?:-[A-Z0-9]+(?:(?<=[0-9])[a-z])?)*(?:-<[a-z_]+>)?"
ID_RE = re.compile(r"(?<![A-Za-z0-9_-])(GATE-" + SEG + r"|DECIDE-" + SEG + r"|KILL-" + SEG + r"|OPEN-" + SEG +
                   r"|PM-\d+|RISK-\d+|KAT?-DC-\d+|PX-DC-\d+)(?![A-Za-z0-9])")
FAMILIES = ["GATE", "DECIDE", "KILL", "OPEN", "PM", "RISK", "KA", "KAT", "PX"]


def family(i):
    if i.startswith("KAT-"):
        return "KAT"
    if i.startswith("KA-"):
        return "KA"
    if i.startswith("PX-"):
        return "PX"
    return i.split("-")[0]


def split_part(lines):
    """Return (register_rows, body_line_numbers). Register rows are (lineno, id, meaning, section)."""
    rows, in_reg, reg_lines = [], False, set()
    for n, line in enumerate(lines, 1):
        s = line.strip()
        if not in_reg and (s == "PART-REGISTERS" or s == "```PART-REGISTERS"):
            in_reg = True
            reg_lines.add(n)
            continue
        if in_reg:
            reg_lines.add(n)
            if s.startswith("```"):
                in_reg = False
                continue
            parts = [p.strip() for p in s.split(" | ")]
            if parts[0].startswith("ALIAS "):
                # `ALIAS <old>[, <old>] → <new>[, <new>] | meaning | section`
                m = re.match(r"ALIAS\s+(.+?)\s*→\s*(.+)$", parts[0])
                if m:
                    rows.append((n, "ALIAS", m.group(1).strip() + " → " + m.group(2).strip(),
                                 parts[-1] if len(parts) >= 3 else ""))
                continue
            if len(parts) >= 3:
                rows.append((n, parts[0], " | ".join(parts[1:-1]), parts[-1]))
            elif s:
                rows.append((n, parts[0], s, ""))
    return rows, reg_lines


def defining_paragraph(lines, ident, reg_lines):
    """First body line that opens a definition of ident (bold bullet, table row, or bold lead), plus continuation."""
    pats = [
        re.compile(r"^\s*[-*]\s+\*\*" + re.escape(ident) + r"(?![A-Za-z0-9-])"),
        re.compile(r"^\|\s*\*{0,2}`?" + re.escape(ident) + r"`?\*{0,2}\s*\|"),
        re.compile(r"^\*\*" + re.escape(ident) + r"(?![A-Za-z0-9-])"),
        re.compile(r"^\s*[-*]\s+`?" + re.escape(ident) + r"`?[\s:(]"),
    ]
    for pi, pat in enumerate(pats):
        for n, line in enumerate(lines, 1):
            if n in reg_lines or not pat.search(line):
                continue
            out = [line.rstrip()]
            k = n
            if pi == 2:
                # bold-lead paragraph: continue to the next blank line, heading, bullet or table row
                while k < len(lines) and lines[k].strip() and not lines[k].startswith(("#", "- ", "* ", "|")):
                    out.append(lines[k].rstrip())
                    k += 1
            elif line.lstrip().startswith(("-", "*")) and not line.startswith("|"):
                indent = len(line) - len(line.lstrip())
                # bullet: continuation lines are indented deeper than the bullet marker
                while (k < len(lines) and lines[k].strip()
                       and len(lines[k]) - len(lines[k].lstrip()) > indent):
                    out.append(lines[k].rstrip())
                    k += 1
            return n, out
    return None, []


def main():
    src, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    index, texts, aliases = {}, {}, {}
    for p in PARTS:
        path = src / p
        if not path.exists():
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        texts[p] = lines
        rows, reg_lines = split_part(lines)
        for n, ident, meaning, section in rows:
            if ident == "ALIAS":
                olds, news = meaning.split(" → ", 1)
                for o in [x.strip() for x in olds.split(",")]:
                    aliases.setdefault(o, []).append({"part": p, "line": n, "to": news.strip(),
                                                      "section": section})
                continue
            m = ID_RE.fullmatch(ident)
            if not m:
                continue
            rec = index.setdefault(ident, {"family": family(ident), "registered": [], "mentions": {}})
            rec["registered"].append({"part": p, "line": n, "meaning": meaning, "section": section})
        for n, line in enumerate(lines, 1):
            if n in reg_lines:
                continue
            for m in ID_RE.finditer(line):
                ident = m.group(1)
                rec = index.setdefault(ident, {"family": family(ident), "registered": [], "mentions": {}})
                rec["mentions"].setdefault(p, []).append(n)
        for ident, rec in index.items():
            for r in rec["registered"]:
                if r["part"] == p and "def_line" not in r:
                    dn, para = defining_paragraph(lines, ident, reg_lines)
                    r["def_line"], r["def"] = dn, para
    for ident, rec in index.items():
        if not rec["registered"]:
            for p, ls in rec["mentions"].items():
                dn, para = defining_paragraph(texts[p], ident, set(split_part(texts[p])[1]))
                if dn:
                    rec.setdefault("unregistered_defs", []).append({"part": p, "def_line": dn, "def": para})
    for o, rs in aliases.items():
        if o in index:
            index[o]["alias_of"] = sorted({r["to"] for r in rs})
    with open(out / "p6_aliases.tsv", "w", encoding="utf-8") as fh:
        for o in sorted(aliases):
            for r in aliases[o]:
                fh.write("\t".join([o, r["to"], r["part"].replace(".md", ""), str(r["line"]), r["section"]]) + "\n")
    (out / "p6_index.json").write_text(json.dumps(index, indent=1, sort_keys=True, ensure_ascii=False),
                                      encoding="utf-8")
    fam_key = {f: i for i, f in enumerate(FAMILIES)}
    order = sorted(index, key=lambda i: (fam_key.get(index[i]["family"], 99), i))
    with open(out / "p6_defs.md", "w", encoding="utf-8") as fh:
        for ident in order:
            rec = index[ident]
            fh.write("#### " + ident + "\n")
            for r in rec["registered"]:
                fh.write("REG %s:%d | %s | %s\n" % (r["part"], r["line"], r["meaning"], r["section"]))
                if r.get("def"):
                    fh.write("DEF %s:%s\n" % (r["part"], r["def_line"]))
                    fh.write("\n".join(r["def"]) + "\n")
            for u in rec.get("unregistered_defs", []):
                fh.write("UDEF %s:%s\n" % (u["part"], u["def_line"]))
                fh.write("\n".join(u["def"]) + "\n")
            ments = ", ".join("%s:%s" % (p, ",".join(map(str, ls[:6])) + ("…" if len(ls) > 6 else ""))
                              for p, ls in sorted(rec["mentions"].items()))
            fh.write("MENT " + ments + "\n\n")
    with open(out / "p6_report.txt", "w", encoding="utf-8") as fh:
        for f in FAMILIES:
            ids = [i for i in order if index[i]["family"] == f]
            reg = [i for i in ids if index[i]["registered"]]
            fh.write("%s: %d ids, %d registered, %d used-only\n" % (f, len(ids), len(reg), len(ids) - len(reg)))
        fh.write("\n# registered by more than one part\n")
        for i in order:
            parts = sorted({r["part"] for r in index[i]["registered"]})
            if len(parts) > 1:
                fh.write(i + " :: " + " || ".join("%s: %s" % (r["part"], r["meaning"])
                                                    for r in index[i]["registered"]) + "\n")
        fh.write("\n# used in a body but registered by no part (aliases listed apart)\n")
        for i in order:
            if not index[i]["registered"] and not index[i].get("alias_of"):
                fh.write(i + " :: " + ", ".join("%s:%s" % (p, ls[0]) for p, ls in sorted(index[i]["mentions"].items()))
                         + "\n")
    with open(out / "p6_compact.tsv", "w", encoding="utf-8") as fh:
        # one row per (id, registering part); used-only ids get one row with part "-"
        for ident in order:
            rec = index[ident]
            regs = rec["registered"] or [{"part": "-", "meaning": "", "section": ""}]
            first = ",".join("%s:%d" % (p.replace(".md", ""), ls[0]) for p, ls in sorted(rec["mentions"].items()))
            for r in regs:
                fh.write("\t".join([ident, r["part"].replace(".md", ""), r["meaning"], r["section"], first]) + "\n")
        fh.write("\n# aliases (ALIAS rows in the parts' registers)\n")
        for o in sorted(aliases):
            fh.write(o + " -> " + "; ".join("%s (%s %s)" % (r["to"], r["part"], r["section"]) for r in aliases[o])
                     + "\n")
    print("ids", len(index), "aliases", len(aliases))


if __name__ == "__main__":
    main()
