#!/usr/bin/env python3
"""P7 checker: parse the §41 bead table and the §40 work packages, then verify the dependency DAG.

Usage (from planning/plan_parts):
  python3 -I tools/p7_dag.py [FILE] [--jsonl] [--critical] [--quiet] [--wp-deps]
FILE defaults to P7_lead.md; at integration point it at the assembled plan.

Bead rows are `| BD-nnn | Title | Depends on | Done when |` under `### 41.x … (M<n>…)` headings; the heading's
first `M<n>` is the bead's milestone. Work packages are `**WP-nn …**` blocks whose `Beads:` line lists BD ids and
ranges (`BD-010…BD-014`). Checks (each failure is an ERROR; exit 1 if any):
  E1 duplicate bead id; E2 dependency on an unknown bead; E3 self-dependency; E4 cycle (Kahn's algorithm);
  E5 a dependency at a later milestone than the bead; E6 `Done when` names no acceptance test (GATE-, KA-DC-,
  KAT-DC-, KAT-ENT-, PX-DC-, or `e2e:`/`unit:`/`golden:`/`proptest:`/`fuzz:`/`audit:`); E7 a cited
  GATE/DECIDE/KILL/KA/KAT/PX/OPEN/UA/BET id that no section part defines (registers or bodies); E8 a line over 118
  columns; E9 bead numbering not contiguous from BD-001; E10 a bead in no work package or in two; E11 a bead whose
  `Done when` is a whole gate record (the gate id bare, or followed by `record`) while another bead at the same or
  an earlier milestone names a clause of that gate and is not among its ancestors. A bead names a clause when it
  cites the gate with a qualifier (`GATE-X (a)`, `GATE-X: cases …`; a `re-run` is not a clause) or cites a KA, KAT
  or PX id that §34.5's or §34.6's tables assign to that gate (P6_lead.md).
Warnings: W1 forward references (dependency with a higher number); W2/W3 registered gates or decide records that no
bead cites, or cites only after their milestone; W4 a work package whose `Depends on:` WPs differ from those its
beads' dependencies imply, leaving out edges through `M<n> exit record` beads (`--wp-deps` prints the derived
sets and any mutual pairs); W5 a verb on a §39 verb allowlist (`**Verb allowlist (M<n>).**` and its bullets) that
no bead names: by the noun and the verb inside one backticked chunk (`custody show|trace`) of a bead at or
before the verb's milestone, or, for a bead of the verb's own milestone, by the noun in its prose (`Effect FSM`,
`Mandates`) or by a `reads`/`verbs` bead naming the allowlist bullet's sections (`M0 reads, §7–§12`). One line per
noun. The `bead` field of `verbs.toml` (App. H.2) settles each warning at conversion.
Prints counts, roots, longest path and per-milestone totals. Read-only.
"""
import json
import os
import re
import sys
from collections import defaultdict, deque

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import p7_registers as R  # noqa: E402
from p7_milestones import table  # noqa: E402

SOURCE_PARTS = ["P01_lead", "P2", "P3A", "P3B", "P3C", "P4", "P5A", "P5B", "PA_appendices_ABCDG", "P6_lead"]
BD = re.compile(r"BD-(\d{3})")
RANGE = re.compile(r"BD-(\d{3})\s*(?:…|\.\.\.|–)\s*BD-(\d{3})")
CITE = re.compile(r"\b(?:GATE|DECIDE|KILL|OPEN|BET)-[A-Z0-9][A-Za-z0-9<>-]*[A-Za-z0-9>]"
                  r"|\b(?:KA|KAT|PX)-DC-\d+|\bUA-[A-Z]+-\d+[ab]?")
ACCEPT = re.compile(r"\b(?:GATE-|KA-DC-|KAT-DC-|KAT-ENT-|PX-DC-)|`(?:e2e|unit|golden|proptest|fuzz|audit):")
MS = re.compile(r"\bM([0-4])\b")
EXIT = re.compile(r"\bM[0-4] exit record")


def split_row(line):
    cells = re.split(r"(?<!\\)\|", line.strip())
    return [c.strip() for c in cells[1:-1]]


def expand(text):
    ids = set()
    for a, b in RANGE.findall(text):
        ids.update(range(int(a), int(b) + 1))
    ids.update(int(x) for x in BD.findall(RANGE.sub("", text)))
    return ids


def corpus_ids():
    """Every GATE/DECIDE/... token any section part writes (register rows and body text)."""
    seen = set()
    for p in SOURCE_PARTS:
        fp = os.path.join(HERE, p + ".md")
        if os.path.exists(fp):
            seen.update(CITE.findall(open(fp, encoding="utf-8").read()))
    for _, rid, _, _ in R.collect():
        seen.add(rid)
    # Expand register shorthand such as KA-DC-1…13 cited in bodies by single ids.
    return seen


def known(tok, ids):
    if tok in ids:
        return True
    m = re.match(r"(KA-DC|KAT-DC|PX-DC)-(\d+)$", tok)
    if m:  # numeric families are cited as ranges (KAT-DC-01…12); accept 1–40 if the family exists
        fam, n = m.group(1), int(m.group(2))
        alts = {f"{fam}-{n}", f"{fam}-{n:02d}"}
        return bool(alts & ids) or (1 <= n <= 40 and any(i.startswith(fam + "-") for i in ids))
    m = re.match(r"(UA-[A-Z]+)-(\d+)", tok)
    if m:
        return any(i.startswith(m.group(1) + "-") for i in ids)
    return False


GATE_TOK = re.compile(r"\bGATE-[A-Z0-9][A-Za-z0-9<>-]*[A-Za-z0-9>]")
KID = re.compile(r"\b(?:KA|KAT|PX)-DC-\d+")


def clause_map():
    """KA/KAT/PX id -> gates, from §34.5's and §34.6's tables in P6_lead.md (every gate a row names)."""
    fp = os.path.join(HERE, "P6_lead.md")
    out = defaultdict(set)
    if not os.path.exists(fp):
        return out
    for l in open(fp, encoding="utf-8"):
        if not l.startswith(("| KA-DC-", "| KAT-DC-", "| PX-DC-")):
            continue
        c = split_row(l)
        gates = set(GATE_TOK.findall(c[-1])) if c else set()
        if not gates:
            continue
        first = c[0]
        ids = set(KID.findall(first))
        fam = re.match(r"((?:KA|KAT|PX)-DC)-", first).group(1)
        for a, b in re.findall(r"-(\d+)\s*…\s*(?:[A-Z-]*?)(\d+)", first):
            ids.update(f"{fam}-{n:02d}" if fam == "KAT-DC" else f"{fam}-{n}" for n in range(int(a), int(b) + 1))
        for n in re.findall(r"(?:,|/)\s*-?(\d+)\b", first):
            ids.add(f"{fam}-{int(n):02d}" if fam == "KAT-DC" else f"{fam}-{int(n)}")
        for i in ids:
            out[i] |= gates
    return out


def gate_cites(done):
    """(whole, clause) gate sets of one Done-when cell."""
    whole, clause = set(), set()
    for m in GATE_TOK.finditer(done):
        g, rest = m.group(0), done[m.end():]
        nxt = rest.lstrip()
        if not nxt or nxt[0] in ";," or re.match(r"record\b", nxt):
            whole.add(g)
        elif not re.match(r"re-run\b", nxt):
            clause.add(g)
    return whole, clause


def sections(text):
    """Section numbers a label names: `§7–§12` -> 7…12; `§24, §25` -> {24, 25}."""
    out = set()
    for a, b in re.findall(r"§(\d+)\s*[–-]\s*§?(\d+)", text):
        out.update(range(int(a), int(b) + 1))
    out.update(int(x) for x in re.findall(r"§(\d+)(?![\d.]*\s*[–-]\s*§?\d)", text))
    return out


def allowlist_verbs(lines):
    """(milestone, noun, verb, line, bullet sections) for every backticked verb on a §39 verb allowlist."""
    out, ms, bullets = [], None, []
    for n, l in enumerate(lines, 1):
        m = re.search(r"\*\*Verb allowlist \(M([0-4])\)\.\*\*", l)
        if m:
            ms = int(m.group(1))
            bullets.append([ms, n, l[m.end():].strip()])
            continue
        if ms is not None and l.startswith(("**", "#", "|", "```")):
            ms = None
        if ms is None:
            continue
        if l.startswith("- "):
            bullets.append([ms, n, l[2:].strip()])
        elif l.strip() and bullets:
            bullets[-1][2] += " " + l.strip()
    for ms, n, text in bullets:
        head = re.match(r"([^`:]*§[^`:]*):", text)
        secs = sections(head.group(1)) if head else set()
        joined = re.sub(r"\|\s+", "|", text).replace("\\|", "|")
        for chunk in re.findall(r"`([^`]+)`", joined):
            if re.search(r"[=/.]|^xtask\b|^fdcare\b|^-", chunk):
                continue
            chunk = re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]|--\S+|<[^>]*>", " ", chunk)).strip()
            noun, _, rest = chunk.partition(" ")
            if not re.fullmatch(r"[a-z][a-z-]*", noun):
                continue
            for v in (rest.split("|") if rest else [""]):
                out.append((ms, noun, v.strip(), n, secs))
    return out


def bead_words(texts):
    """noun -> words that a bead's backticked chunks name; nouns of `verbs`/`reads` prose get "*"; "#secs" holds the
    sections that `reads`/`verbs` beads name."""
    named = defaultdict(set)
    for t in texts:
        t = t.replace("\\|", "|")
        for chunk in re.findall(r"`([^`]+)`", t):
            chunk = re.sub(r"--\S+", " ", chunk)
            noun, _, rest = chunk.strip().partition(" ")
            named[noun].update(w for w in re.split(r"[\s|]+", rest) if w)
            named[noun].add("")
        prose = re.sub(r"`[^`]*\|[^`]*`", " ", t)
        if re.search(r"\b(?:verbs|reads)\b", prose):  # "Ops verbs: plan, …", "M0 reads, §7–§12: claims"
            named["#secs"].update(sections(prose))
        else:
            prose = re.sub(r"`[^`]*`", " ", prose)  # a domain bead's prose noun ("Effect FSM", "Mandates")
        for w in re.findall(r"[a-z][a-z-]*", prose.lower()):
            named[w].add("*")
            if w.endswith("ies"):
                named[w[:-3] + "y"].add("*")
            elif w.endswith("s"):
                named[w[:-1]].add("*")
    return named


def verb_named(noun, verb, named, prose=True, secs=()):
    if prose and (("*" in named.get(noun, ())) or (secs and secs & named["#secs"])):
        return True
    if not verb:
        return "" in named.get(noun, ())
    return verb.split()[0] in named.get(noun, ())


def parse(path):
    lines = open(path, encoding="utf-8").read().split("\n")
    beads, order, wps, errors, ms = {}, [], {}, [], None
    wp_decl = {}
    in_reg = False
    wp_cur = None
    for n, l in enumerate(lines, 1):
        if len(l) > 118:
            errors.append(f"E8 line {n} has {len(l)} columns")
        s = l.strip()
        if s.endswith("PART-REGISTERS") and s.startswith(("```", "PART-REGISTERS")):
            in_reg = True
        if in_reg:
            continue
        if l.startswith("### 41."):
            m = MS.search(l)
            ms = int(m.group(1)) if m else None
        elif l.startswith("## ") and not l.startswith("## 41"):
            ms = None
        wm = re.match(r"^\*\*(WP-\d{2})\b", s)
        if wm:
            wp_cur = wm.group(1)
            wps.setdefault(wp_cur, set())
        if wp_cur and re.match(r"^(?:[-*]\s+)?\*?\*?Beads[:*]", s):
            wps[wp_cur].update(expand(s))
        dm = re.search(r"Depends on:\*?\*?\s*(.*?)(?:\.\s|$)", s) if wp_cur and not s.startswith("|") else None
        if dm and wp_cur not in wp_decl:
            wp_decl[wp_cur] = set(re.findall(r"WP-\d{2}", dm.group(1)))
        if s.startswith("| BD-"):
            c = split_row(l)
            if len(c) != 4:
                errors.append(f"E0 line {n}: bead row has {len(c)} cells, want 4")
                continue
            m = re.fullmatch(r"BD-(\d{3})", c[0])
            if not m:
                errors.append(f"E0 line {n}: bad bead id {c[0]!r}")
                continue
            i = int(m.group(1))
            if i in beads:
                errors.append(f"E1 duplicate BD-{i:03d} (line {n})")
                continue
            beads[i] = dict(id=f"BD-{i:03d}", title=c[1], deps=sorted(expand(c[2])), done=c[3],
                            ms=ms, line=n)
            order.append(i)
    return beads, order, wps, errors, wp_decl


def check(path, want_jsonl=False, critical=False, quiet=False, wp_deps=False):
    beads, order, wps, errors, wp_decl = parse(path)
    warns = []
    ids = corpus_ids()
    if not beads:
        print("no beads found", file=sys.stderr)
        return 1
    for i, b in beads.items():
        if b["ms"] is None:
            errors.append(f"E5 {b['id']} has no milestone heading")
        for d in b["deps"]:
            if d == i:
                errors.append(f"E3 {b['id']} depends on itself")
            elif d not in beads:
                errors.append(f"E2 {b['id']} depends on unknown BD-{d:03d}")
            else:
                if beads[d]["ms"] is not None and b["ms"] is not None and beads[d]["ms"] > b["ms"]:
                    errors.append(f"E5 {b['id']} (M{b['ms']}) depends on BD-{d:03d} (M{beads[d]['ms']})")
                if d > i:
                    warns.append(f"W1 forward reference {b['id']} → BD-{d:03d}")
        if not ACCEPT.search(b["done"]):
            errors.append(f"E6 {b['id']} names no acceptance test: {b['done'][:60]!r}")
        for tok in set(CITE.findall(b["title"] + " " + b["done"])):
            if not known(tok, ids):
                errors.append(f"E7 {b['id']} cites {tok}, defined in no section part")
    # E4 cycles
    indeg = {i: 0 for i in beads}
    out = defaultdict(list)
    for i, b in beads.items():
        for d in b["deps"]:
            if d in beads and d != i:
                indeg[i] += 1
                out[d].append(i)
    q = deque(sorted(i for i in beads if indeg[i] == 0))
    topo = []
    deg = dict(indeg)
    while q:
        u = q.popleft()
        topo.append(u)
        for v in out[u]:
            deg[v] -= 1
            if deg[v] == 0:
                q.append(v)
    if len(topo) != len(beads):
        stuck = sorted(set(beads) - set(topo))
        errors.append("E4 cycle among " + ", ".join(f"BD-{i:03d}" for i in stuck[:20]))
    # E9 numbering
    nums = sorted(beads)
    if nums != list(range(1, len(nums) + 1)):
        gaps = sorted(set(range(1, nums[-1] + 1)) - set(nums))
        errors.append("E9 numbering gaps: " + ", ".join(f"BD-{g:03d}" for g in gaps[:20]))
    # E10 work-package membership
    owner = defaultdict(list)
    for wp, s in wps.items():
        for i in s:
            owner[i].append(wp)
    for i in nums:
        if len(owner[i]) != 1:
            errors.append(f"E10 BD-{i:03d} is in {len(owner[i])} work packages {owner[i]}")
    for i in sorted(owner):
        if i not in beads:
            errors.append(f"E10 a work package lists unknown BD-{i:03d} ({owner[i]})")
    # W4 work-package dependencies implied by bead edges
    # Exit-record beads (title `M<n> exit record`) gate whole milestones; edges into or out of them are
    # milestone order, not work-package dependencies, and are left out of the derivation.
    exits = {i for i, b in beads.items() if EXIT.search(b["title"])}
    derived = defaultdict(set)
    for i, b in beads.items():
        for d in b["deps"]:
            if i in exits or d in exits:
                continue
            if owner.get(i) and owner.get(d) and owner[i][0] != owner[d][0]:
                derived[owner[i][0]].add(owner[d][0])
    # Work-package graph: mutual pairs are allowed (packages span milestones); the bead DAG is the authority.
    mutual = sorted({tuple(sorted((a, c))) for a in derived for c in derived[a] if a in derived.get(c, set())})
    for wp in sorted(wps):
        if wp in wp_decl and wp_decl[wp] != derived[wp]:
            warns.append(f"W4 {wp} declares {sorted(wp_decl[wp])}, beads imply {sorted(derived[wp])}")
    if wp_deps:
        for wp in sorted(wps):
            print(f"{wp}: " + (", ".join(sorted(derived[wp])) or "—"))
        print("mutual work-package pairs: " + (", ".join(f"{a}↔{c}" for a, c in mutual) or "none"))
        return 0
    # Coverage warnings: gates and decide records by milestone
    cited = defaultdict(set)
    for b in beads.values():
        for tok in CITE.findall(b["title"] + " " + b["done"]):
            cited[tok].add(b["ms"])
    for fam in ("GATE", "DECIDE"):
        for rid, _, part, gms, *_ in table(fam):
            m = re.match(r"M([0-4])", gms)
            if rid not in cited:
                warns.append(f"W2 {rid} ({part}, {gms}) is cited by no bead")
            elif m and min(x for x in cited[rid] if x is not None) > int(m.group(1)):
                warns.append(f"W3 {rid} registered {gms} but first cited at M{min(cited[rid])}")
    # E11 whole-gate beads must have every same-or-earlier clause bead among their ancestors
    anc = {}
    for u in topo:
        a = set()
        for d in beads[u]["deps"]:
            if d in anc:
                a |= anc[d] | {d}
        anc[u] = a
    cmap = clause_map()
    clause_of = defaultdict(set)  # gate -> beads naming a clause of it
    whole_of = defaultdict(set)
    for i, b in beads.items():
        w, c = gate_cites(b["done"])
        for g in w:
            whole_of[g].add(i)
        for g in c:
            clause_of[g].add(i)
        for k in set(KID.findall(b["title"] + " " + b["done"])):
            k2 = re.sub(r"^(KAT-DC)-(\d)$", r"\1-0\2", k)
            for g in cmap.get(k, set()) | cmap.get(k2, set()):
                clause_of[g].add(i)
    for g, xs in sorted(whole_of.items()):
        for x in sorted(xs):
            if x not in anc:
                continue
            for z in sorted(clause_of[g] - {x}):
                if beads[z]["ms"] is not None and beads[x]["ms"] is not None and beads[z]["ms"] <= beads[x]["ms"] \
                        and z not in anc[x]:
                    errors.append(f"E11 {beads[x]['id']} closes {g} but BD-{z:03d}, naming a clause of it, "
                                  f"is not among its ancestors")
    # W5 allowlisted verbs that no bead names
    # prose coverage counts only from beads of the verb's own milestone; a backticked chunk from any milestone ≤ it
    same = {m: bead_words([b["title"] + " " + b["done"] for b in beads.values() if b["ms"] == m]) for m in range(5)}
    upto = {m: bead_words([b["title"] + " " + b["done"] for b in beads.values()
                           if b["ms"] is not None and b["ms"] <= m]) for m in range(5)}
    raw = open(path, encoding="utf-8").read().split("\n")
    seen_v, gaps = set(), defaultdict(list)
    for vms, noun, verb, n, secs in allowlist_verbs(raw):
        if (noun, verb) in seen_v:
            continue
        seen_v.add((noun, verb))
        if not (verb_named(noun, verb, same[vms], secs=secs) or verb_named(noun, verb, upto[vms], prose=False)):
            gaps[(vms, noun, n)].append(verb)
    for (vms, noun, n), vs in sorted(gaps.items()):
        vs = "|".join(v for v in vs if v)
        warns.append(f"W5 M{vms} `{noun}{' ' + vs if vs else ''}` (line {n}) is named by no bead")
    # Longest path
    dist, prev = {}, {}
    for u in topo:
        bd = [d for d in beads[u]["deps"] if d in dist]
        if bd:
            p = max(bd, key=lambda d: dist[d])
            dist[u], prev[u] = dist[p] + 1, p
        else:
            dist[u], prev[u] = 1, None
    end = max(dist, key=dist.get) if dist else None
    path = []
    while end is not None:
        path.append(end)
        end = prev[end]
    path.reverse()
    if want_jsonl:
        for i in nums:
            b = beads[i]
            print(json.dumps(dict(id=b["id"], title=b["title"], milestone=f"M{b['ms']}",
                                  wp=(owner[i] or [None])[0],
                                  depends_on=[f"BD-{d:03d}" for d in b["deps"]], done_when=b["done"]),
                             ensure_ascii=False))
        return 1 if errors else 0
    per_ms = defaultdict(int)
    for b in beads.values():
        per_ms[b["ms"]] += 1
    edges = sum(len(b["deps"]) for b in beads.values())
    roots = [beads[i]["id"] for i in nums if not beads[i]["deps"]]
    print(f"beads {len(beads)}; edges {edges}; work packages {len(wps)}; roots {len(roots)}")
    print("per milestone: " + ", ".join(f"M{k}={per_ms[k]}" for k in sorted(k for k in per_ms if k is not None)))
    print(f"topological sort: {'ok' if len(topo) == len(beads) else 'FAILED'}; cycles: "
          f"{0 if len(topo) == len(beads) else 'yes'}")
    print(f"longest path: {len(path)} beads")
    if critical:
        print("  " + " → ".join(beads[i]["id"] for i in path))
    print("roots: " + ", ".join(roots))
    print(f"exit beads {len(exits)}; mutual work-package pairs {len(mutual)}")
    for e in errors:
        print("ERROR", e)
    if not quiet:
        for w in warns:
            print("WARN ", w)
    print(f"errors {len(errors)}; warnings {len(warns)}")
    return 1 if errors else 0


def main(argv):
    args = [a for a in argv if not a.startswith("--")]
    path = args[0] if args else os.path.join(HERE, "P7_lead.md")
    if not os.path.isabs(path) and not os.path.exists(path):
        path = os.path.join(HERE, path)
    sys.exit(check(path, "--jsonl" in argv, "--critical" in argv, "--quiet" in argv, "--wp-deps" in argv))


if __name__ == "__main__":
    main(sys.argv[1:])
