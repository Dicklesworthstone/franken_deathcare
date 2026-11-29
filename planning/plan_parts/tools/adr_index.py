#!/usr/bin/env python3
"""Generate the Appendix A.3 ADR index from PART-REGISTERS blocks.

Usage: python3 -I planning/plan_parts/tools/adr_index.py [<plan_parts_dir>] [--check]
Reads every *.md in the directory except marching orders (MO-*), rulings and the appendices,
takes ADR rows from the fenced PART-REGISTERS block (`ADR-AREA-nn | decision | §x.y`),
dedupes, sorts by area (alphabetical) then number, and prints Markdown rows.
--check also lists ADR ids that appear in bold in a part's body but not in its register.
"""
import os, re, sys

SKIP = {"LEAD_RULINGS.md", "PA_appendices_ABCDG.md", "PA_appendices_HIJ.md", "PA_appendix_L.md"}
WIDTH = 118
ROW = re.compile(r"^\s*(ADR-([A-Z]+)-(\d+))\s*\|\s*(.*?)\s*\|\s*(§[\d.]+[a-z]?)\s*$")

def blocks(text):
    lines = text.splitlines()
    out, inside, fenced = [], False, False
    for i, ln in enumerate(lines):
        s = ln.strip()
        if not inside and "PART-REGISTERS" in s and (s.startswith("```") or
                                                      (i > 0 and lines[i - 1].strip().startswith("```"))
                                                      or s == "PART-REGISTERS"):
            inside = True
            continue
        if inside:
            if s.startswith("```"):
                inside = False
                continue
            out.append(ln)
    return out

def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    d = args[0] if args else os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    check = "--check" in sys.argv
    rows, seen, parts = {}, {}, []
    for fn in sorted(os.listdir(d)):
        if not fn.endswith(".md") or fn in SKIP or fn.startswith("MO-"):   # marching orders are not parts
            continue
        parts.append(fn)
        text = open(os.path.join(d, fn), encoding="utf-8").read()
        reg = set()
        for ln in blocks(text):
            m = ROW.match(ln)
            if not m:
                continue
            adr, area, num, dec, sec = m.groups()
            reg.add(adr)
            if adr in rows and rows[adr][1] != sec:
                print(f"DUP {adr}: {rows[adr][2]} {rows[adr][1]} vs {fn} {sec}", file=sys.stderr)
            rows.setdefault(adr, (dec, sec, fn, area, int(num)))
        if check:
            body = set(re.findall(r"\*\*(ADR-[A-Z]+-\d+)", text))
            for a in sorted(body - reg):
                print(f"UNREGISTERED {fn}: {a}", file=sys.stderr)
    print("| ADR | Decision | Section |")
    print("|---|---|---|")
    for adr, (dec, sec, fn, area, num) in sorted(rows.items(), key=lambda kv: (kv[1][3], kv[1][4])):
        row = f"| {adr} | {dec} | {sec} |"
        if len(row) > WIDTH:  # keep the plan's 118-column rule; the section register holds the full text
            keep = len(dec) - (len(row) - WIDTH) - 1
            row = f"| {adr} | {dec[:keep].rstrip()}… | {sec} |"
        print(row)
    areas = sorted({v[3] for v in rows.values()})
    secs = sorted({int(v[1][1:].split(".")[0]) for v in rows.values()})
    span = f"§{secs[0]}–§{secs[-1]}" if secs else "none"
    print(f"\n<!-- {len(rows)} ADRs in {len(areas)} areas from the section registers ({span}; {len(parts)} files) -->")

if __name__ == "__main__":
    main()
