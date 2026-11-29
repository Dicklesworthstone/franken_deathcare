#!/usr/bin/env python3
"""Enrich thin beads (no definition prose) with plan paragraphs that mention their own terms.

Usage: python3 -I planning/plan_parts/tools/beads_enrich.py [--apply]
Reads planning/beads_build/{spec.json,thin_beads.tsv,applied.json}; writes enriched text into spec.json; with
--apply also replaces each thin bead's description through `br update --description-file -` (longer text only).
"""
import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import beads_build as bb  # noqa: E402

ROOT, OUT = bb.ROOT, bb.OUT
STOP = {'and', 'the', 'for', 'with', 'from', 'only', 'per', 'its', 'one', 'two', 'all', 'via', 'run', 'show'}


def terms_of(title, done):
    t = set()
    for x in re.findall(r'`([^`]+)`', title + ' ' + done):
        t.update(w for w in re.split(r'[^A-Za-z0-9_:\-]+', x) if len(w) > 3)
    t.update(re.findall(r'\b[A-Z][a-z]+[A-Z][A-Za-z0-9]+\b', title + ' ' + done))
    for m in re.findall(r'unit:([a-z\-]+)::([a-z_]+)', done):
        t.update(m)
    t.update(w for w in re.findall(r'\b[A-Za-z][A-Za-z0-9_\-]{5,}\b', title) if w.lower() not in STOP)
    return sorted(t, key=len, reverse=True)


def sec_keys(spec, secs):
    keys = []
    for a, b in re.findall(r'§(\d+(?:\.\d+)*)(?:–§(\d+(?:\.\d+)*))?', spec):
        if b:
            keys.append(a.split('.')[0])
        keys.append(a)
    return [k for k in dict.fromkeys(keys) if k in secs]


def blocks_of(lines, s, e):
    blocks, cur, code = [], [], False
    for ln in lines[s + 1:e] + ['']:
        if ln.startswith('```'):
            cur.append(ln)
            code = not code
            continue
        if not code and (not ln.strip() or ln.startswith(('- ', '#', '**'))):
            if cur:
                blocks.append('\n'.join(cur))
            cur = [] if (not ln.strip() or ln.startswith('#')) else [ln]
            continue
        cur.append(ln)
    return blocks


def main():
    lines = bb.read(bb.PLAN).split('\n')
    secs = bb.parse_sections(lines)
    wps = bb.wp_blocks(lines, secs)
    beads = {}
    for x in bb.read(bb.BEADS_JSONL).split('\n'):
        if x.strip():
            o = json.loads(x)
            beads[o['id']] = o
    with open(os.path.join(OUT, 'spec.json'), encoding='utf-8') as fh:
        spec = json.load(fh)
    items = {i['key']: i for i in spec['issues']}
    thin = [ln.split('\t')[0] for ln in bb.read(os.path.join(OUT, 'thin_beads.tsv')).split('\n') if ln.strip()]
    with open(os.path.join(OUT, 'applied.json'), encoding='utf-8') as fh:
        st = json.load(fh)
    changed = []
    for k in thin:
        if '## Plan text on this bead' in items[k]['description']:
            continue
        b = beads[k]
        w = wps.get(b['wp'], {})
        keys = sec_keys(w.get('sections', '') + ' ' + w.get('text', '')[:400], secs)
        terms = [t for t in terms_of(b['title'], b['done_when']) if t.lower() not in STOP][:12]
        if not terms or not keys:
            continue
        pat = re.compile('|'.join(r'(?<![A-Za-z0-9_])' + re.escape(t) + r'(?![A-Za-z0-9_])' for t in terms))
        picked, used, seen = [], 0, set()
        for sk in keys:
            title, s, e = secs[sk]
            for blk in blocks_of(lines, s, e):
                norm = ' '.join(blk.split())
                if norm in seen or blk.startswith('|') or not pat.search(blk):
                    continue
                if used + len(blk) > 6000:
                    break
                seen.add(norm)
                picked.append(f'(§{sk} {title})\n{blk}')
                used += len(blk)
        if not picked:
            continue
        add = ("\n\n## Plan text on this bead's types, modules and verbs (verbatim)\n\nTerms: "
               + ', '.join(f'`{t}`' for t in terms) + '\n\n' + '\n\n'.join(picked))
        d = items[k]['description']
        cut = d.find('\n\n## Depends on')
        items[k]['description'] = d[:cut] + add + d[cut:]
        changed.append(k)
    with open(os.path.join(OUT, 'spec.json'), 'w', encoding='utf-8') as fh:
        json.dump(spec, fh, ensure_ascii=False, indent=1)
    print('enriched', len(changed), 'of', len(thin))
    if '--apply' in sys.argv:
        br = os.path.expanduser('~/.local/bin/br')
        changed = [k for k in thin if '## Plan text on this bead' in items[k]['description']]
        for k in changed:
            r = subprocess.run([br, 'update', st['ids'][k], '--description-file', '-', '--lock-timeout', '60000'],
                               cwd=ROOT, input=items[k]['description'], capture_output=True, text=True, timeout=120)
            if r.returncode:
                print('FAIL', k, r.stderr.strip()[-200:])
        print('applied', len(changed))


if __name__ == '__main__':
    main()
