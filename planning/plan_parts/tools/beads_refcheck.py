#!/usr/bin/env python3
"""Cross-check refusal codes cited in bead text against the plan's refusal catalogue (App. I GEN:catalog).

Usage: python3 -I planning/plan_parts/tools/beads_refcheck.py [--all]
Reports, per open bead: a code cited with a CamelCase name that differs from the catalogue name (NAME), a code
cited with an exit that differs (EXIT), a code+name pair whose code is not in the catalogue (UNKNOWN). --all also
lists every finding line instead of the first 40.
"""
import json
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..'))
hij = open(os.path.join(ROOT, 'planning', 'plan_parts', 'PA_appendices_HIJ.md'), encoding='utf-8').read()
cat = hij.split('<!-- GEN:catalog -->', 1)[1].split('<!-- /GEN:catalog -->', 1)[0]
C = {}
for m in re.finditer(r'^\| (\d{3}) \| ([^|]+?) \| (\d) \|', cat, re.M):
    C[m.group(1)] = (m.group(2).strip(), m.group(3))
names = {v[0]: k for k, v in C.items() if re.fullmatch(r'[A-Z][A-Za-z0-9]+', v[0])}
iss = [json.loads(x) for x in open(os.path.join(ROOT, '.beads', 'issues.jsonl'), encoding='utf-8') if x.strip()]
out = []
for i in iss:
    if i.get('status') == 'closed':
        continue
    t = (i.get('description') or '') + '\n' + (i.get('acceptance_criteria') or '')
    seen = set()
    for m in re.finditer(r'(?<![\d.,§$-])(\d{3})\b[ `(*]*(?:refusal )?`?([A-Z][a-z]+(?:[A-Z][a-z0-9]*)+)`?', t):
        code, nm = m.group(1), m.group(2)
        key = ('N', code, nm)
        if key in seen:
            continue
        seen.add(key)
        if code in C and C[code][0] in names and C[code][0] != nm and nm in names:
            out.append(('NAME', i['title'][:44], '%s cited as %s; catalogue: %s (%s is %s)'
                        % (code, nm, C[code][0], nm, names[nm])))
        elif code not in C and nm in names:
            out.append(('UNKNOWN', i['title'][:44], '%s %s; catalogue has %s as %s' % (code, nm, nm, names[nm])))
    for m in re.finditer(r'(?<![\d.,§$-])(\d{3})\b(?: [A-Z]\w+)?[ ,(]*\(?exit (\d)\b', t):
        code, ex = m.group(1), m.group(2)
        key = ('E', code, ex)
        if key in seen or code not in C:
            continue
        seen.add(key)
        if C[code][1] != ex:
            out.append(('EXIT', i['title'][:44], '%s %s cited exit %s; catalogue exit %s'
                        % (code, C[code][0], ex, C[code][1])))
print('catalogue codes', len(C), '; findings', len(out))
for k in ('NAME', 'EXIT', 'UNKNOWN'):
    print(k, sum(1 for x in out if x[0] == k))
for x in out if '--all' in sys.argv else out[:40]:
    print('  ' + ' | '.join(x))
