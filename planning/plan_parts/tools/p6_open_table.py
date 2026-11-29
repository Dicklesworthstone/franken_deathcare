#!/usr/bin/env python3
"""Normalise every OPEN-* definition in the plan parts into one table for Part VI §38.

Usage: python3 -I tools/p6_open_table.py <plan_parts_dir> <p6_index.json> <out.tsv>
       python3 -I tools/p6_open_table.py --md <out.tsv> <out.md>

Reads the defining row or bullet of each OPEN id (found by p6_extract.py) and writes
  id <TAB> part:line <TAB> section <TAB> item <TAB> owner <TAB> deadline <TAB> fail-closed default
Column layouts differ by part; they are mapped here explicitly. Prose-only definitions are parsed by pattern
(`**ID** (owner; due; fail-closed: d)`, `**`ID`** (Owner · Due): item. Fail-closed default: d`,
`**ID:** question? Owner ratifies at Mn; default: d`), and anything that does not parse is written with "?" so the
lead sees it. Alias ids (`ALIAS old → new` register rows, recorded by p6_extract.py) go to <out.tsv>.aliases, not
the table; an id that is a row of an umbrella (OPEN-ACCT-4's OPEN-TRUST-3/-4) is reported with its umbrella.
Read-only on the parts.
"""
import json
import pathlib
import re
import sys

# table layouts after the id cell
LAYOUT = {
    "P3A.md": ("item", "owner_due", "default"),
    "P3B.md": ("item", "owner_due", "default"),
    "P4.md": ("item", "owner_due", "default"),
    "P3C.md": ("item", "owner", "due", "default"),
    "P5A.md": ("item", "owner", "due", "default"),
    "P5B.md": ("owner_due", "item", "default"),
}
BULLET = re.compile(r"\*\*`?(OPEN-[A-Za-z0-9-]+)`?\*\*\s*(?P<item>.*?)\s*Owner:\s*(?P<owner>.*?)\.\s*"
                    r"(?P<due>(?:M\d[^.]*|Before[^.]*|Before any[^.]*))\.\s*(?:Fail-closed )?[Dd]efault:\s*"
                    r"(?P<default>.*)$")
PAREN = re.compile(r"\*\*`?(?P<id>OPEN-[A-Za-z0-9-]+)`?(?:\*\*)?\s*\((?P<owner>[^·;()]+?)\s*·\s*(?P<due>[^)]+)\)"
                   r"(?:\*\*)?:?(?:\*\*)?\s*(?P<item>[^*]*?)\s*Fail-closed default:?\s*(?P<default>[^*]+?)"
                   r"(?:\.\s|$)")
SEMI = re.compile(r"\*\*(?P<id>OPEN-[A-Za-z0-9-]+)\*\*\s*\((?P<owner>[^;]+);\s*(?P<due>[^;]+);\s*"
                  r"fail-closed:\s*(?P<default>[^)]+)\)")
COLON = re.compile(r"\*\*(?P<id>OPEN-[A-Za-z0-9-]+):\*\*\s*(?P<item>[^?]+\?)\s*(?P<owner>Owner)\s+\w+\s+at\s+"
                   r"(?P<due>M\d)[;,]\s*default:\s*(?P<default>[^.]+)")
# rows of an umbrella OPEN: "Its rows are OPEN-X (...) and OPEN-Y (...)" next to "OPEN-U is the umbrella"
UMBRELLA = re.compile(r"(?P<u>OPEN-[A-Z0-9-]+) is the umbrella\. Its rows are (?P<rows>.+?)\.\s")


def cells(line):
    return [c.strip().strip("`") for c in line.strip().strip("|").split("|")]


def split_owner_due(s):
    if " · " in s:
        a, b = s.split(" · ", 1)
        return a.strip(), b.strip()
    return s, "?"


def prose(src, part, ident, row):
    full = " ".join(x.strip() for x in (src / part).read_text(encoding="utf-8").splitlines())
    for pat in (PAREN, SEMI, COLON):
        for mm in pat.finditer(full):
            if mm.group("id") != ident:
                continue
            g = mm.groupdict()
            for k in ("owner", "due", "default"):
                if g.get(k):
                    row[k] = g[k].strip().rstrip(".")
            if g.get("item"):
                row["item"] = g["item"].strip().rstrip(".")
            return True
    return False


def umbrellas(src):
    out = {}
    for f in sorted(src.glob("P*.md")):
        full = " ".join(x.strip() for x in f.read_text(encoding="utf-8").splitlines())
        for mm in UMBRELLA.finditer(full):
            for r in re.findall(r"OPEN-[A-Z0-9-]+[0-9]", mm.group("rows")):
                out[r] = (mm.group("u"), f.name)
    return out


def main():
    src, idx, out = pathlib.Path(sys.argv[1]), json.load(open(sys.argv[2], encoding="utf-8")), sys.argv[3]
    rows, aliases, umb = [], [], umbrellas(src)
    for ident, rec in sorted(idx.items()):
        if rec["family"] != "OPEN":
            continue
        if not rec["registered"] and (rec.get("alias_of") or ident in umb):
            to = "; ".join(rec.get("alias_of", [])) or umb[ident][0]
            kind = "row of" if ident in umb else "alias of"
            aliases.append((ident, kind, to))
            continue
        regs = rec["registered"] or [{"part": None, "section": "", "def_line": None, "def": []}]
        for r in regs:
            part, dl, d = r.get("part"), r.get("def_line"), r.get("def") or []
            if not d and rec.get("unregistered_defs"):
                u = rec["unregistered_defs"][0]
                part, dl, d = u["part"], u["def_line"], u["def"]
            row = {"id": ident, "where": "%s:%s" % ((part or "-").replace(".md", ""), dl or "-"),
                   "section": r.get("section", ""), "item": "?", "owner": "?", "due": "?", "default": "?"}
            text = " ".join(x.strip() for x in d)
            if text.startswith("|") and part in LAYOUT:
                c = cells(text)[1:]
                for name, val in zip(LAYOUT[part], c):
                    if name == "owner_due":
                        row["owner"], row["due"] = split_owner_due(val)
                    else:
                        row[name] = val
            elif text:
                m = BULLET.search(text)
                if m:
                    row.update({k: m.group(k).strip() for k in ("item", "owner", "due", "default")})
                else:
                    row["item"] = text[:160]
            if "?" in (row["owner"], row["due"], row["default"]) and part:
                prose(src, part, ident, row)
            rows.append(row)
    with open(out, "w", encoding="utf-8") as fh:
        for r in rows:
            fh.write("\t".join([r["id"], r["where"], r["section"], r["item"], r["owner"], r["due"], r["default"]])
                     + "\n")
    with open(out + ".aliases", "w", encoding="utf-8") as fh:
        for a, kind, b in aliases:
            fh.write("\t".join([a, kind, b]) + "\n")
    bad = [r["id"] for r in rows if "?" in (r["owner"], r["due"], r["default"])]
    print("rows", len(rows), "aliases/rows-of", len(aliases), "unparsed", len(bad), " ".join(bad))


def render_md(tsv, out_md):
    """Render the normalised OPEN table as markdown, grouped by owning section; owner-owned rows first.

    Usage: python3 -I tools/p6_open_table.py --md <open.tsv> <out.md>
    """
    rows = [l.rstrip("\n").split("\t") for l in open(tsv, encoding="utf-8") if l.strip()]

    def sec_key(s):
        m = re.match(r"§(\d+)(?:\.(\d+))?", s)
        return (int(m.group(1)), int(m.group(2) or 0)) if m else (999, 0)

    def clean(x):
        return x.replace("`", "").rstrip(".").strip()

    lines = []
    owner_rows = [r for r in rows if r[4].lower().startswith(("owner", "lead operator"))]
    lines.append("| OPEN | Item | Owner · due | Fail-closed default | § |")
    lines.append("|---|---|---|---|---|")
    for r in sorted(owner_rows, key=lambda r: (not r[0].startswith(("OPEN-OWNER", "OPEN-LIC")), sec_key(r[2]), r[0])):
        lines.append("| %s | %s | %s · %s | %s | %s |" % (r[0], clean(r[3]), r[4], r[5], clean(r[6]), r[2]))
    lines.append("")
    for r in sorted((r for r in rows if r not in owner_rows and r[4] != "?"), key=lambda r: (sec_key(r[2]), r[0])):
        lines.append("| %s | %s | %s · %s | %s | %s |" % (r[0], clean(r[3]), r[4], r[5], clean(r[6]), r[2]))
    with open(out_md, "w", encoding="utf-8") as fh:
        fh.write("\n".join(lines) + "\n")
    print("md rows", len(lines), "over 118:", sum(1 for l in lines if len(l) > 118))


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--md":
        render_md(sys.argv[2], sys.argv[3])
    else:
        main()
