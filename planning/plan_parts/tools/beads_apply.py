#!/usr/bin/env python3
"""Create the br beads described by planning/beads_build/spec.json (resumable).

Usage (from the project root):
  python3 -I planning/plan_parts/tools/beads_apply.py create   # issues, then edges; skips work already done
  python3 -I planning/plan_parts/tools/beads_apply.py verify   # counts, cycles, missing edges

State: planning/beads_build/applied.json maps spec keys to br ids and records applied edges, so a re-run after an
interruption continues where it stopped. Uses only the br CLI. Never deletes anything.
"""
import json
import os
import subprocess
import sys
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
OUT = os.path.join(ROOT, 'planning', 'beads_build')
STATE = os.path.join(OUT, 'applied.json')
BR = os.path.expanduser('~/.local/bin/br')


def run_br(args, stdin=None):
    cmd = [BR] + list(args)
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=120, input=stdin)
    if r.returncode != 0:
        raise RuntimeError(f'br failed ({r.returncode}): {" ".join(args[:3])} … {r.stderr.strip()[-400:]}')
    return r.stdout.strip()


def load_state():
    if os.path.exists(STATE):
        with open(STATE, encoding='utf-8') as fh:
            return json.load(fh)
    return {'ids': {}, 'edges': []}


def save_state(st):
    tmp = STATE + '.tmp'
    with open(tmp, 'w', encoding='utf-8') as fh:
        json.dump(st, fh, indent=1)
    os.replace(tmp, STATE)


def topo(issues, edges):
    keys = [i['key'] for i in issues]
    deps = {k: [] for k in keys}
    for a, b in edges:
        deps[a].append(b)
    parent = {i['key']: i['parent'] for i in issues}
    order, seen = [], set()

    def visit(k):
        if k in seen:
            return
        seen.add(k)
        if parent.get(k):
            visit(parent[k])
        for d in deps.get(k, []):
            visit(d)
        order.append(k)
    for k in keys:
        visit(k)
    return order


def create():
    with open(os.path.join(OUT, 'spec.json'), encoding='utf-8') as fh:
        spec = json.load(fh)
    issues = {i['key']: i for i in spec['issues']}
    st = load_state()
    if not os.path.isdir(os.path.join(ROOT, '.beads')):
        run_br(['init', '--prefix', 'fdc', '--quiet'])
    order = topo(spec['issues'], spec['edges'])
    t0 = time.time()
    n_new = 0
    for k in order:
        if k in st['ids']:
            continue
        it = issues[k]
        args = ['create', '--title', it['title'], '-t', it['type'], '-p', str(it['priority']),
                '--description-file', '-', '--slug', it['slug'], '--silent', '--no-auto-flush']
        if it['labels']:
            args += ['--labels', ','.join(it['labels'])]
        if it['parent']:
            args += ['--parent', st['ids'][it['parent']]]
        if it.get('acceptance'):
            args += ['--acceptance-criteria', it['acceptance']]
        if k.startswith('BD-'):
            args += ['--external-ref', k]
        new_id = run_br(args, stdin=it['description']).split()[-1]
        st['ids'][k] = new_id
        save_state(st)
        n_new += 1
        if n_new % 25 == 0:
            print(f'created {len(st["ids"])}/{len(order)} ({time.time() - t0:.0f}s)', flush=True)
    print(f'issues done: {len(st["ids"])}', flush=True)
    done = {tuple(e) for e in st['edges']}
    n = 0
    for a, b in spec['edges']:
        if (a, b) in done:
            continue
        run_br(['dep', 'add', st['ids'][a], st['ids'][b], '--no-auto-flush'])
        st['edges'].append([a, b])
        n += 1
        if n % 50 == 0:
            save_state(st)
            print(f'edges {len(st["edges"])}/{len(spec["edges"])} ({time.time() - t0:.0f}s)', flush=True)
    save_state(st)
    run_br(['sync', '--flush-only'])
    print(f'edges done: {len(st["edges"])}; flushed', flush=True)


def verify():
    with open(os.path.join(OUT, 'spec.json'), encoding='utf-8') as fh:
        spec = json.load(fh)
    st = load_state()
    print('spec issues', len(spec['issues']), 'created', len(st['ids']))
    print('spec edges', len(spec['edges']), 'applied', len(st['edges']))
    print('cycles:', run_br(['dep', 'cycles']) or '(none)')


if __name__ == '__main__':
    mode = sys.argv[1] if len(sys.argv) > 1 else ''
    if mode == 'create':
        create()
    elif mode == 'verify':
        verify()
    else:
        print(__doc__)
        sys.exit(2)
