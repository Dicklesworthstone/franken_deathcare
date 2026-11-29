"""Assemble COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md from the plan parts.

Run: python3 -I planning/plan_parts/tools/assemble.py [--check [--fresh]]
Reads planning/plan_parts/*.md (read-only); writes the plan at the project root. Each part's PART-REGISTERS block
is stripped from the body and its INV/FMT/G/UA/PX/KA/KAT/BET rows are collected into Appendix K.
--check writes nothing and prints a CHECK line per problem; --fresh adds one: the plan of record differs from a
fresh assembly of the parts (it is stale; regenerate before the bead cut, §0.5). The Contents list and the H2
checks skip fenced code, so a `#` comment inside a fence is never a heading. Any other flag (or --fresh without
--check) prints this text, writes nothing and exits 2.
"""
import collections
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
PP = os.path.join(ROOT, 'planning', 'plan_parts')
OUT = os.path.join(ROOT, 'COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md')

FENCE_RE = re.compile(r'^```(text)?\s*\n?PART-REGISTERS\s*$', re.M)


def load(name):
    with open(os.path.join(PP, name + '.md'), encoding='utf-8') as fh:
        return fh.read()


def strip_preamble(txt):
    """Drop a leading HTML comment block (writer/regeneration notes)."""
    s = txt.lstrip()
    if s.startswith('<!--'):
        end = s.find('-->')
        return s[end + 3:].lstrip('\n')
    return txt


def split_registers(txt, part):
    """Return (body, rows). Removes every fenced PART-REGISTERS block."""
    rows = []
    out = []
    lines = txt.split('\n')
    i = 0
    while i < len(lines):
        ln = lines[i]
        opens = ln.strip() in ('```PART-REGISTERS',) or (
            ln.strip() in ('```text', '```') and i + 1 < len(lines) and lines[i + 1].strip() == 'PART-REGISTERS')
        if opens:
            j = i + 1 if ln.strip() == '```PART-REGISTERS' else i + 2
            while j < len(lines) and not lines[j].startswith('```'):
                r = lines[j]
                if r.count('|') >= 2 and not r.startswith('|'):
                    a = [x.strip() for x in r.split('|')]
                    rows.append((part, a[0], ' | '.join(a[1:-1]), a[-1]))
                j += 1
            i = j + 1
            # drop a trailing blank line left behind
            while out and out[-1].strip() == '' and i < len(lines) and lines[i].strip() == '':
                i += 1
            continue
        out.append(ln)
        i += 1
    body = '\n'.join(out).rstrip() + '\n'
    return body, rows


def split_at(txt, heading_prefix):
    k = txt.find('\n' + heading_prefix)
    if k < 0:
        raise SystemExit(f'heading {heading_prefix!r} not found')
    return txt[:k + 1], txt[k + 1:]


def anchor(h):
    a = h.strip().lower()
    a = re.sub(r'[^\w\- ]', '', a)
    return a.replace(' ', '-')


def main():
    unknown = [a for a in sys.argv[1:] if a not in ('--check', '--fresh')]
    if unknown or ('--fresh' in sys.argv and '--check' not in sys.argv):
        # an unknown flag (e.g. --help) must never fall through to writing the plan of record
        print(__doc__.strip())
        sys.exit(2)
    check = '--check' in sys.argv
    regs = []
    parts = {}
    for name in ['P01_lead', 'P2', 'P3A', 'P3B', 'P3C', 'P4', 'P5A', 'P5B', 'P6_lead', 'P7_lead',
                 'PA_appendices_ABCDG', 'PA_appendices_HIJ', 'PA_appendix_L']:
        body, rows = split_registers(strip_preamble(load(name)), name)
        parts[name] = body
        regs += rows

    p01 = parts['P01_lead']
    title_end = p01.find('\n# Part 0')
    title, rest01 = p01[:title_end + 1], p01[title_end + 1:]
    p5a_29_31, p5a_33 = split_at(parts['P5A'], '## 33.')
    p5b_32, p5b_ef = split_at(parts['P5B'], '## Appendix E.')
    abcdg_ad, abcdg_g = split_at(parts['PA_appendices_ABCDG'], '## Appendix G.')

    keep = ('INV-', 'FMT-', 'G-', 'UA-', 'PX-DC-', 'KA-DC-', 'KAT-DC-', 'BET')
    seen = {}
    for part, i, meaning, sec in regs:
        if i.startswith(keep) and i not in seen:
            seen[i] = (meaning, sec)

    def famkey(i):
        m = re.match(r'^([A-Z]+(?:-[A-Z]+)*?)-?(\d+)?([a-z]*)$', i)
        fam = re.sub(r'-?\d+[a-z]*$', '', i)
        num = re.search(r'(\d+)[a-z]*$', i)
        return (fam, int(num.group(1)) if num else 0, i)

    groups = collections.OrderedDict([
        ('K.1 Program invariants and section invariants (INV-)', 'INV-'),
        ('K.2 Persisted formats (FMT-)', 'FMT-'),
        ('K.3 Guards (G-)', 'G-'),
        ('K.4 Upstream asks (UA-)', 'UA-'),
        ('K.5 Planted exploits (PX-DC-)', 'PX-DC-'),
        ('K.6 Known answers (KA-DC-, KAT-DC-)', ('KA-DC-', 'KAT-DC-')),
        ('K.7 Bets (BET)', 'BET'),
    ])
    k = ['## Appendix K. Index of invariants, formats, guards, asks, probes, known answers and bets', '',
         'Generated from the section registers (ADRs are indexed in A.3, aliases in A.4, gates, decide records, kills '
         'and', 'OPEN items in §35, §36 and §38, refusals in Appendix I). Each row: ID, one-line meaning, defining '
         'section.', '']
    for title_k, pref in groups.items():
        ids = sorted([i for i in seen if i.startswith(pref)], key=famkey)
        if not ids:
            continue
        k += [f'### {title_k}', '', '| ID | Meaning | Section |', '|---|---|---|']
        for i in ids:
            m, s = seen[i]
            k.append(f'| {i} | {m.replace("|", "/")} | {s} |')
        k.append('')
    appk = '\n'.join(k) + '\n'

    body = []
    body.append(rest01)
    body.append('# Part II — The epistemic core\n\n' + parts['P2'])
    body.append('# Part III — The deathcare world\n\n' + parts['P3A'] + '\n' + parts['P3B'] + '\n' + parts['P3C'])
    body.append('# Part IV — Gym, agency and the agent surface\n\n' + parts['P4'])
    body.append('# Part V — Substrate, data and integrations\n\n' + p5a_29_31 + '\n' + p5b_32 + '\n' + p5a_33)
    body.append('# Part VI — Verification, gates, decisions, risks and open questions\n\n' + parts['P6_lead'])
    body.append('# Part VII — Delivery: milestones, work packages and beads\n\n' + parts['P7_lead'])
    body.append('# Appendices\n\n' + abcdg_ad + '\n' + p5b_ef + '\n' + abcdg_g + '\n' + parts['PA_appendices_HIJ']
                + '\n' + appk + '\n' + parts['PA_appendix_L'])
    doc_body = '\n'.join(b.rstrip() + '\n' for b in body)

    toc = ['## Contents', '']
    in_fence = False
    for ln in doc_body.split('\n'):
        if ln.startswith('```'):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        if ln.startswith('# '):
            toc.append(f'- **{ln[2:].strip()}**')
        elif ln.startswith('## '):
            h = ln[3:].strip()
            toc.append(f'  - [{h}](#{anchor(h)})')
    doc = title.rstrip() + '\n\n' + '\n'.join(toc) + '\n\n' + doc_body

    # checks
    problems = []
    h2, fenced = [], False
    for ln in doc.split('\n'):
        if ln.startswith('```'):
            fenced = not fenced
        elif not fenced and ln.startswith('## '):
            h2.append(ln)
    dup = [h for h, c in collections.Counter(h2).items() if c > 1]
    if dup:
        problems.append(f'duplicate H2: {dup}')
    nums = [int(m.group(1)) for h in h2 for m in [re.match(r'## (\d+)\.', h)] if m]
    if nums != list(range(0, 42)):
        problems.append(f'section numbering: {nums}')
    in_code = False
    long_lines = 0
    for ln in doc.split('\n'):
        if ln.startswith('```'):
            in_code = not in_code
        if len(ln) > 118 and not ln.startswith('|') and not ln.startswith('  - [') and not ln.startswith('- **'):
            long_lines += 1
    if long_lines:
        problems.append(f'{long_lines} non-table lines > 118 columns')
    for pat in ['RECONCILE', 'FOR OTHER PARTS', 'SPINE-CONFLICT', 'PART-REGISTERS', 'lead reconciles',
                'for the lead']:
        n = doc.count(pat)
        if n:
            problems.append(f'{n} × "{pat}"')
    if check and '--fresh' in sys.argv:
        try:
            with open(OUT, encoding='utf-8') as fh:
                on_disk = fh.read()
        except OSError:
            on_disk = None
        if on_disk != doc:
            problems.append('plan of record is stale: it differs from a fresh assembly of the parts (§0.5)')
    stats = (f'lines={doc.count(chr(10))} bytes={len(doc.encode())} h2={len(h2)} '
             f'appK_rows={len(seen)} registers_read={len(regs)}')
    print(stats)
    for p in problems:
        print('CHECK:', p)
    if not check:
        with open(OUT, 'w', encoding='utf-8') as fh:
            fh.write(doc)
        print('wrote', OUT)


if __name__ == '__main__':
    main()
