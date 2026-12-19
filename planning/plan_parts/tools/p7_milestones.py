#!/usr/bin/env python3
"""P7 helper: resolve the milestone (M0..M4) at which each registered GATE/DECIDE/KILL/OPEN/... ID lands.

Usage (from planning/plan_parts):
  python3 -I tools/p7_milestones.py [--family GATE] [--unresolved]
  python3 -I tools/p7_milestones.py --open-schedule
The second form reads §38 and emits JSONL, one record per deadline or non-due item.
It includes OPEN-OWNER. The owning sections govern. No row proves a resolution.
The first form retains the historical discovery heuristic used by BD-064.
Output: id<TAB>family<TAB>part<TAB>milestone<TAB>rule<TAB>part:line
Rules, in order: R1 register meaning starts with M<n>; R2 a body definition `**ID (M<n>` or `- **ID (M<n>`;
R3 a body table row whose first cell is the ID and some cell is `M<n>…`; R4 first `M<n>` on any body line naming
the ID; else `?`. `each PR`/`every PR` rows resolve to M0 (machinery that runs from M0 on).
Read-only.
"""
import json
import os
import re
import sys
import unicodedata
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import p7_registers as R  # noqa: E402

MS = re.compile(r"\bM([0-4])\b")
OPEN_PART = "P6_lead.md"
REGISTER_OPENERS = ("```PART-REGISTERS", "```text PART-REGISTERS")


def _deadlines(item, owner_due):
    # A milestone in a question or default is never timing evidence.
    # In particular, preserve both the preliminary and the later obligation.
    if item == "OPEN-TIME-2":
        if owner_due == "§24 · M0 TX, M1 FL":
            return [("§24", "M0 TX", "M0"), ("§24", "M1 FL", "M1")]
    elif item == "OPEN-TRUST-1":
        if owner_due == "curator M0 wk 2 (Assumed); verifier ≤ M1, BD-309":
            return [("curator", "M0 wk 2 (Assumed)", "M0"), ("verifier", "≤ M1, BD-309", "M1")]
    else:
        owner, _, due = owner_due.partition(" · ")
        owner = owner.strip()
        if (re.search(r"[^\W\d_]|§[0-9]", owner) and "?" not in owner and "·" not in owner
                and not re.search(r"\b(?:M\d|closed\b|never\b)", owner, re.I)):
            if due in ("closed", "never"):
                return [(owner, due, None)]
            # §39.1 counts from the first commit. Even a three-month
            # interval of 92 days cannot extend beyond the 14th week.
            if re.fullmatch(r"M[0-4]|M0 wk (?:[1-9]|1[0-4])|M0 mo\. [1-3]", due):
                return [(owner, due, due[:2])]
    raise ValueError(f"{item}: invalid owner or deadline {owner_due!r}")


def _check_visible(part, lines, index, label):
    """A preceding example or comment can hide a heading or register fence."""
    end_block = None
    for raw in lines[:index]:
        if end_block:
            if end_block.search(raw):
                end_block = None
        elif match := re.match(r"^ {0,3}(`{3,}|~{3,})", raw):
            # The closing fence can be longer than the opening fence.
            end_block = re.compile(r"^ {0,3}" + match[1] + r"+[ \t]*$")
        elif "<!--" in raw and "-->" not in raw.rpartition("<!--")[2]:
            end_block = re.compile("-->")
        elif re.match(r"^ {0,3}<!\[CDATA\[", raw) and "]]>" not in raw:
            end_block = re.compile(r"\]\]>")
        elif re.match(r"^ {0,3}<\?", raw) and "?>" not in raw:
            end_block = re.compile(r"\?>")
        elif match := re.match(r"^ {0,3}<(pre|script|style|textarea)\b", raw, re.I):
            closing = re.compile(f"</{match[1]}>", re.I)
            if not closing.search(raw):
                end_block = closing
    if end_block:
        raise ValueError(f"{part}:{index + 1}: hidden {label}")


def _check_text(part, number, raw):
    # str.splitlines() and strip() can turn invisible controls into structural
    # Markdown separators or conceal them at a cell boundary.
    if any(c != "\t" and unicodedata.category(c) in ("Cc", "Cf", "Zl", "Zp") for c in raw):
        raise ValueError(f"{part}:{number}: control or invisible separator in OPEN register")


def _registered_open_ids(part, source):
    """Read the terminal fenced register. The historical reader tolerates partial rows."""
    lines = source.rstrip("\n").split("\n")
    markers = [i for i, line in enumerate(lines) if line.strip().endswith("PART-REGISTERS")
               and (line.strip() == "PART-REGISTERS" or line.lstrip().startswith("```"))]
    if len(markers) != 1:
        raise ValueError(f"{part}: expected exactly one PART-REGISTERS block, found {len(markers)}")
    start = markers[0]
    opening = start
    if lines[start] == "PART-REGISTERS" and start and lines[start - 1] == "```text":
        opening -= 1
    elif lines[start] not in REGISTER_OPENERS:
        raise ValueError(f"{part}:{start + 1}: invalid PART-REGISTERS opening")
    _check_visible(part, lines, opening, "PART-REGISTERS")
    if lines[-1] != "```":
        raise ValueError(f"{part}:{start + 1}: missing final PART-REGISTERS fence")
    for number, raw in enumerate(lines[start + 1:-1], start + 2):
        _check_text(part, number, raw)
        if raw.lstrip().startswith("```"):
            raise ValueError(f"{part}:{number}: premature PART-REGISTERS fence")
        # Notes and aliases can mention OPEN names but never register them.
        if not raw.lstrip(" |\t").startswith("OPEN-"):
            continue
        cells = [cell.strip() for cell in raw.split("|")]
        if (len(cells) != 3 or not re.fullmatch(r"OPEN-[A-Za-z0-9-]+", cells[0])
                or not cells[1] or cells[1] == "?"
                or not re.fullmatch(r"(?:§[0-9]+|App [A-Z])(?:\.[0-9]+)*", cells[2])):
            raise ValueError(f"{part}:{number}: expected OPEN id, meaning and section")
        yield cells[0]


def _register_lines(lines, start):
    """Accept the plan's plain Markdown tables, never examples or hidden rows."""
    _check_visible(OPEN_PART, lines, start - 1, "OPEN heading")
    for number, raw in enumerate(lines[start:], start + 1):
        if raw in REGISTER_OPENERS or (raw == "```text" and lines[number:number + 1] == ["PART-REGISTERS"]):
            break
        if raw.startswith("## "):
            break
        _check_text(OPEN_PART, number, raw)
        if ("<!--" in raw or r"\|" in raw or raw.lstrip().startswith(("```", "~~~", "<"))
                or (raw.strip() and raw.expandtabs(4).startswith("    "))):
            raise ValueError(f"{OPEN_PART}:{number}: unsupported markup in OPEN register")
        yield number, raw.strip()


def _open_rows(source):
    """Read only the five four-column tables in §38, preserving source line numbers."""
    lines = source.split("\n")
    heading = "## 38. OPEN register"
    if lines.count(heading) != 1:
        raise ValueError("expected exactly one §38 OPEN register")
    start = lines.index(heading) + 1
    header = "| OPEN | Item | Owner · due | Fail-closed default |"
    headers = []
    sections = []
    section = None
    rows = []
    for number, line in _register_lines(lines, start):
        if line.startswith("### "):
            section = line[4:].split(" ", 1)[0]
        if line == header:
            headers.append(number)
            sections.append(section)
            if number == len(lines) or lines[number].strip() != "|---|---|---|---|":
                raise ValueError(f"{OPEN_PART}:{number}: invalid OPEN table header")
            continue
        # Scope notes also begin with OPEN- names. They are not table rows.
        if line == "|---|---|---|---|":
            if not headers or headers[-1] != number - 1:
                raise ValueError(f"{OPEN_PART}:{number}: unexpected OPEN table separator")
            continue
        if "|" not in line:
            continue
        cells = [s.strip() for s in line[1:-1].split("|")]
        if (not headers or not line.startswith("|") or not line.endswith("|")
                or len(cells) != 4 or not all(cells) or "?" in cells
                or not re.fullmatch(r"OPEN-[A-Za-z0-9-]+", cells[0])):
            raise ValueError(f"{OPEN_PART}:{number}: expected four nonempty OPEN cells")
        rows.append((number, cells))
    if sections != ["38.2", "38.3", "38.4", "38.5", "38.6"]:
        raise ValueError(f"expected one OPEN table in each of §§38.2–38.6, found {sections}")
    return headers, rows


def open_schedule(source, registrations):
    """Validate both sides of the register join before returning any obligations."""
    expected = set()
    for item in registrations:
        if item in expected:
            raise ValueError(f"duplicate OPEN registration: {item}")
        expected.add(item)
    seen = set()
    records = []
    headers, rows = _open_rows(source)
    for number, (item, question, owner_due, default) in rows:
        if item in seen:
            raise ValueError(f"{OPEN_PART}:{number}: duplicate row: {item}")
        seen.add(item)
        try:
            deadlines = _deadlines(item, owner_due)
        except ValueError as exc:
            raise ValueError(f"{OPEN_PART}:{number}: {exc}") from exc
        for owner, timing, milestone in deadlines:
            records.append(dict(id=item, question=question, owner_due=owner_due, default=default,
                                part=OPEN_PART, line=number, owner=owner, timing=timing,
                                milestone=milestone, disposition="due" if milestone else timing))
    if not expected or seen != expected:
        raise ValueError(f"OPEN register mismatch: missing {sorted(expected - seen)}, "
                         f"unregistered {sorted(seen - expected)}")
    # A blank line or prose ends a Markdown table. Matching identifiers
    # alone cannot establish that the obligations are actually in it.
    numbers = {n for n, _ in rows}
    starts = {n + 2 for n in headers}
    for n in sorted(starts - numbers):
        raise ValueError(f"{OPEN_PART}:{n - 2}: empty OPEN table")
    for n, cells in rows:
        if n not in starts and n - 1 not in numbers:
            raise ValueError(f"{OPEN_PART}:{n}: detached OPEN row {cells[0]}")
    return sorted(records, key=lambda r: (r["id"], r["milestone"] or ""))


def body_lines(part):
    p = os.path.join(R.HERE, part + ".md")
    if not os.path.exists(p):
        return []
    lines = Path(p).read_text(encoding="utf-8").split("\n")
    end = len(lines)
    for k, l in enumerate(lines):
        if l.strip().endswith("PART-REGISTERS") and l.strip().startswith(("```", "PART-REGISTERS")):
            end = k
    return list(enumerate(lines[:end], 1))


def resolve(rid, meaning, part, bodies):
    m = re.match(r"\s*M([0-4])\b", meaning)
    if m:
        return "M" + m.group(1), "R1", part + ":reg"
    esc = re.escape(rid)
    order = [part] + [p for p in bodies if p != part]
    for p in order:
        for n, l in bodies[p]:
            m = re.search(r"\*\*" + esc + r"\b[^*]{0,4}\((?:[^)]*?)\bM([0-4])\b", l)
            if m:
                return "M" + m.group(1), "R2", f"{p}:{n}"
    for p in order:
        for n, l in bodies[p]:
            if l.lstrip().startswith("|"):
                cells = [c.strip().strip("*`") for c in l.strip().strip("|").split("|")]
                if cells and cells[0] == rid:
                    for c in cells[1:]:
                        mm = re.match(r"M([0-4])\b", c)
                        if mm:
                            return "M" + mm.group(1), "R3", f"{p}:{n}"
                        if c.lower() in ("each pr", "every pr"):
                            return "M0", "R3pr", f"{p}:{n}"
    for p in order:
        for n, l in bodies[p]:
            if re.search(esc + r"(?![\w-])", l):
                mm = MS.search(l)
                if mm:
                    return "M" + mm.group(1), "R4", f"{p}:{n}"
    return "?", "-", "-"


def table(fam=None):
    bodies = {p: body_lines(p) for p in R.PARTS}
    seen = set()
    out = []
    for part, rid, meaning, sec in R.collect():
        f = R.family(rid)
        if fam and f != fam:
            continue
        if (rid, part) in seen:
            continue
        seen.add((rid, part))
        ms, rule, where = resolve(rid, meaning, part, bodies)
        out.append((rid, f, part, ms, rule, where, sec, meaning))
    return out


def main(argv):
    if "--open-schedule" in argv:
        if argv != ["--open-schedule"]:
            raise SystemExit("--open-schedule must be used alone")
        try:
            source = (Path(R.HERE) / OPEN_PART).read_text(encoding="utf-8")
            ids = []
            for part in R.PARTS:
                path = Path(R.HERE) / (part + ".md")
                content = source if path.name == OPEN_PART else path.read_text(encoding="utf-8")
                ids.extend(_registered_open_ids(path.name, content))
            records = open_schedule(source, ids)
        except (ValueError, OSError) as exc:
            raise SystemExit(f"--open-schedule: {exc}") from exc
        for record in records:
            print(json.dumps(record, ensure_ascii=False, sort_keys=True))
        return
    if "--family" in argv:
        index = argv.index("--family") + 1
        if index == len(argv) or argv[index].startswith("-") or not argv[index].strip():
            raise SystemExit("--family requires a family name")
        fam = argv[index]
    else:
        fam = None
    for r in table(fam):
        if "--unresolved" in argv and r[3] != "?":
            continue
        print("\t".join(r[:6]))


if __name__ == "__main__":
    main(sys.argv[1:])
