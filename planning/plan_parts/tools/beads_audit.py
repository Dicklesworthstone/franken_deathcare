#!/usr/bin/env python3
"""Scripted bead-graph audit (no agent needed). Reads .beads/issues.jsonl; prints findings by kind.

Usage: python3 -I planning/plan_parts/tools/beads_audit.py [--milestone m1] [--list KIND]
Kinds: LATER-MS (a bead depends on a later milestone), NO-MS (no milestone label), NO-AC (no acceptance criteria),
NO-UNIT / NO-E2E (plan bead's acceptance names no unit / e2e test), H-NO-HUMAN ([H] bead never says what the human
does), THIN (description < 2,500 chars), EPIC-DEP (an epic blocks on something).
"""
import collections
import json
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..'))
iss = [json.loads(x) for x in open(os.path.join(ROOT, '.beads', 'issues.jsonl'), encoding='utf-8') if x.strip()]
by = {i['id']: i for i in iss}


def ms(i):
    for lab in i.get('labels') or []:
        if re.fullmatch(r'm[0-4]', lab):
            return int(lab[1])
    return None


want = None
if '--milestone' in sys.argv:
    want = int(sys.argv[sys.argv.index('--milestone') + 1].lstrip('m'))
F = collections.defaultdict(list)
for i in iss:
    if i.get('status') == 'closed':
        continue
    m = ms(i)
    if want is not None and m != want:
        continue
    epic = i.get('issue_type') == 'epic'
    t, d, ac = i.get('title', ''), i.get('description') or '', i.get('acceptance_criteria') or ''
    for dep in i.get('dependencies') or []:
        if dep.get('type') != 'blocks':
            continue
        o = by.get(dep.get('depends_on_id'))
        if o is None:
            continue
        if epic:
            F['EPIC-DEP'].append((i['id'], t, o['id']))
        elif m is not None and ms(o) is not None and ms(o) > m:
            F['LATER-MS'].append((i['id'], t, '%s (m%d)' % (o.get('title', '')[:40], ms(o))))
    if epic:
        continue
    if m is None:
        F['NO-MS'].append((i['id'], t, ''))
    if not ac.strip():
        F['NO-AC'].append((i['id'], t, ''))
    if t.startswith('BD-'):
        if not re.search(r'unit[:\s]|Unit', ac):
            F['NO-UNIT'].append((i['id'], t, ''))
        if not re.search(r'e2e', ac, re.I):
            F['NO-E2E'].append((i['id'], t, ''))
        if len(d) < 2500:
            F['THIN'].append((i['id'], t, str(len(d))))
    if '[H]' in t and not re.search(r'(human|owner|operator|curator|verifier|counsel)[^.\n]{0,80}'
                                    r'(does|performs|signs|decides|rules|records|ratif|approv)', d + ac, re.I):
        F['H-NO-HUMAN'].append((i['id'], t, ''))
print('open issues audited:', sum(1 for i in iss if i.get('status') != 'closed' and (want is None or ms(i) == want)))
for k in ('LATER-MS', 'EPIC-DEP', 'NO-MS', 'NO-AC', 'NO-UNIT', 'NO-E2E', 'H-NO-HUMAN', 'THIN'):
    print('%-10s %d' % (k, len(F[k])))
if '--list' in sys.argv:
    k = sys.argv[sys.argv.index('--list') + 1]
    for x in F[k]:
        print('  ' + ' | '.join(x)[:200])
