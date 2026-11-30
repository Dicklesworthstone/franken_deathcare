#!/usr/bin/env python3
"""Add baseline unit/e2e acceptance items to open plan beads whose checklist names none (M1–M4 before polish).

Usage: python3 -I planning/plan_parts/tools/beads_ac_baseline.py [--milestones 1,2,3,4] [--apply]
Keeps every existing item; appends. Idempotent: an item carrying the BASELINE marker is not added twice.
"""
import json
import os
import re
import subprocess
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..'))
BR = os.path.expanduser('~/.local/bin/br')
MARK = '(baseline; polish names the cases)'
mss = {1, 2, 3, 4}
if '--milestones' in sys.argv:
    mss = {int(x) for x in sys.argv[sys.argv.index('--milestones') + 1].split(',')}
iss = [json.loads(x) for x in open(os.path.join(ROOT, '.beads', 'issues.jsonl'), encoding='utf-8') if x.strip()]


def slug(t):
    return re.sub(r'[^a-z0-9]+', '-', t.split(':', 1)[0].lower()).strip('-')


todo = []
for i in iss:
    labs = set(i.get('labels') or [])
    m = next((int(x[1]) for x in labs if re.fullmatch(r'm[0-4]', x)), None)
    t, d, ac = i['title'], i.get('description') or '', i.get('acceptance_criteria') or ''
    if i.get('status') == 'closed' or m not in mss or not t.startswith('BD-') or MARK in ac:
        continue
    dw = re.search(r'\*\*Done when:\*\*([^\n]*)', d)
    dw = dw.group(1) if dw else ''
    codes = sorted(set(re.findall(r'(?<![\d.,§-])([1-7]\d\d)(?![\d.,%])', dw + ' ' + t)))
    mods = sorted(set(re.findall(r'`(fdcare-[a-z]+(?:::[a-z_]+)?)', d)))[:6]
    add = []
    if not re.search(r'unit[:\s]|Unit', ac):
        where = ', '.join('`unit:%s`' % x for x in mods) or 'the touched modules'
        add.append('- [ ] Unit tests in %s: every public function; one test per invariant named in this bead; '
                   'boundary cases at each quoted threshold; every refusal path%s with its exit code and fix text; '
                   'property tests where the bead names a conservation or determinism law %s'
                   % (where, (' (' + ', '.join(codes) + ')') if codes else '', MARK))
    if not re.search(r'e2e', ac, re.I) and '[H]' not in t:
        add.append('- [ ] e2e: each `fdcare` verb or xtask gate this bead adds runs through the shared harness '
                   '(`cargo xtask e2e`), logging JSONL to `target/test-logs/%s.jsonl` (step, command, exit code, '
                   'refusal code, digests, duration); one happy path, one negative step per refusal code, one '
                   'determinism re-run; if the bead adds no binary surface, the close reason says so %s'
                   % (slug(t), MARK))
    if add:
        todo.append((i['id'], t, (ac.rstrip() + '\n' if ac.strip() else '') + '\n'.join(add)))
print('beads to extend:', len(todo))
for x in todo[:3]:
    print('--', x[1]); print(x[2][-700:])
if '--apply' in sys.argv:
    bad = 0
    for iid, t, ac in todo:
        r = subprocess.run([BR, 'update', iid, '--acceptance-criteria', ac, '--lock-timeout', '60000'], cwd=ROOT,
                           capture_output=True, text=True, timeout=120)
        if r.returncode:
            bad += 1
            print('FAIL', t, r.stderr.strip()[-160:])
    print('applied', len(todo) - bad)
