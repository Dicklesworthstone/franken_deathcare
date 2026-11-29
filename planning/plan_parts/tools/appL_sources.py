#!/usr/bin/env python3
"""App. L source-register check (stdlib only).

Run: python3 -I planning/plan_parts/tools/appL_sources.py [--check] [--list]

Reads planning/reviews/R3_external.md and planning/plan_parts/PA_appendix_L.md and checks that
  (1) every URL R3 cites appears in an App. L row, copied exactly (only a `?utm_source=…` suffix is stripped);
  (2) every URL in an App. L row is one R3 cites;
  (3) DS01–DS18 (R3's primary-source register) each have exactly one row, and row IDs are unique;
  (4) every R3 item named in "Used by" is an R3 heading;
  (5) every plan part that quotes an R3 URL quotes it exactly as App. L does.
--list prints each R3 URL with the R3 items that cite it. Exit 1 on any failure with --check.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
R3 = ROOT / "planning" / "reviews" / "R3_external.md"
APPL = ROOT / "planning" / "plan_parts" / "PA_appendix_L.md"
PARTS = ROOT / "planning" / "plan_parts"
URL = re.compile(r"https?://[^\s\)\]>\"`|;]+")
UTM = re.compile(r"\?utm_source=[^\s)]*$")


def clean(u):
    u = u.rstrip(".,;")
    return UTM.sub("", u)


def r3_urls():
    item, out, heads = None, {}, set()
    for line in R3.read_text(encoding="utf-8").split("\n"):
        m = re.match(r"^#{2,3} ((?:R|D|M|S)\d\d)\b", line)
        if m:
            item = m.group(1)
            heads.add(item)
        elif re.match(r"^#{1,3} ", line):
            item = "source inspection" if "Source inspection" in line else re.sub(r"^#+ ", "", line)[:40]
        ds = re.match(r"^- \*\*(DS\d\d)", line)
        owner = ds.group(1) if ds else item
        for u in URL.findall(line):
            out.setdefault(clean(u), set()).add(owner)
    return out, heads


def appl_rows():
    rows = []
    for n, line in enumerate(APPL.read_text(encoding="utf-8").split("\n"), 1):
        m = re.match(r"^\| ((?:DS|RS)\d\d) \|", line)
        if not m:
            continue
        cells = [c.strip() for c in line.strip().strip("|").split(" | ")]
        if len(cells) != 5:
            rows.append((n, m.group(1), None, None, line))
            continue
        rows.append((n, cells[0], URL.findall(cells[2]), cells[3], line))
    return rows


def main(argv):
    check = "--check" in argv
    urls, heads = r3_urls()
    if "--list" in argv:
        for u, owners in urls.items():
            print(u, "|", ", ".join(sorted(owners)))
    rows = appl_rows()
    errs = []
    ids = [r[1] for r in rows]
    for i in sorted(set(ids)):
        if ids.count(i) > 1:
            errs.append("duplicate row id %s" % i)
    for k in range(1, 19):
        if "DS%02d" % k not in ids:
            errs.append("missing row DS%02d" % k)
    seen = set()
    for n, rid, us, used, line in rows:
        if us is None:
            errs.append("line %d (%s): expected 5 cells" % (n, rid))
            continue
        for u in us:
            seen.add(u)
            if u not in urls:
                errs.append("line %d (%s): URL not cited by R3: %s" % (n, rid, u))
        for tok in re.findall(r"\b(?:R|D|M|S)\d\d\b", used):
            if tok not in heads:
                errs.append("line %d (%s): Used-by item %s is not an R3 heading" % (n, rid, tok))
    for u in urls:
        if u not in seen:
            errs.append("R3 URL missing from App. L: %s" % u)
    for f in sorted(PARTS.glob("P*.md")):
        if f.name == APPL.name:
            continue
        for n, line in enumerate(f.read_text(encoding="utf-8").split("\n"), 1):
            for u in URL.findall(line):
                u = clean(u)
                if u in urls:
                    continue
                if any(u.startswith(r) or r.startswith(u) for r in urls):
                    errs.append("%s:%d quotes an R3 URL inexactly: %s" % (f.name, n, u))
    print("App. L: %d rows (%d DS, %d RS); R3 cites %d distinct URLs; %d covered" % (
        len(rows), sum(1 for i in ids if i.startswith("DS")), sum(1 for i in ids if i.startswith("RS")),
        len(urls), len(seen & set(urls))))
    for e in errs:
        print("  " + e)
    print("ok" if not errs else "%d problems" % len(errs))
    return 1 if (check and errs) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
