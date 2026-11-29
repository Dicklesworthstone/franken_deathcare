#!/usr/bin/env python3
"""Build self-contained br bead specs from the plan of record.

Usage:
  python3 -I planning/plan_parts/tools/beads_build.py spec    # write planning/beads_build/spec.json + bodies/*.md
  python3 -I planning/plan_parts/tools/beads_build.py stats   # print sizes and coverage of an existing spec

Reads COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md and the §41 bead export (p7_dag.py --jsonl). Writes only under
planning/beads_build/. Never calls br; beads_apply.py does that.
"""
import json
import os
import re
import sys
from collections import defaultdict, OrderedDict

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
PLAN = os.path.join(ROOT, 'COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md')
OUT = os.path.join(ROOT, 'planning', 'beads_build')
DAG = os.path.join(ROOT, 'planning', 'plan_parts', 'tools', 'p7_dag.py')
BEADS_JSONL = os.path.join(OUT, 'p7_beads.jsonl')   # written by: p7_dag.py --jsonl > planning/beads_build/p7_beads.jsonl

ID_RE = re.compile(r"\b(?:GATE|DECIDE|KILL|OPEN|ADR|INV|FMT|G|UA|PX-DC|KA-DC|KAT-DC|BET|ODR|RISK|PM)-"
                   r"[A-Z0-9]+(?:-[A-Z0-9]+)*[a-z]?\b")
TEST_RE = re.compile(r"`?((?:unit|e2e|audit|golden|proptest|fuzz):[A-Za-z0-9_:\-./<>]+)`?")
SEC_RE = re.compile(r"§(\d+(?:\.\d+)*|[A-L](?:\.\d+)*)")

HARD_RULES = [
    "Reserved acts (custody acceptance, identity verification, authorizing-agent consent, release to retort or "
    "grave, release of cremated remains, trust money movement, price-list publication, legally required consumer "
    "disclosures) are unrepresentable as agent actions; HumanActs are minted only by fdcare-authd (Shadow/Real) "
    "or the sealer's HumanActModel (Sim). Never add an agent path that performs one (ADR-PROG-01, INV-P8).",
    "Consumer-facing bytes come only from the template/price kernel; LLM text goes to staff only (ADR-PROG-05, "
    "ADJ-10). No per-family price discrimination, no grief targeting, no voice cloning.",
    "Real deployment is closed in this plan (INV-P3, ODR-02): Sim and Shadow only. Sim/Replay/Shadow receipts never "
    "satisfy a Real release guard.",
    "Custody-harm margin is 0 (ODR-03): a promotion may not raise any custody-harm channel's hazard.",
    "≤ 12 main crates through M1; a crate, verb, bin or capability is usable only when its allowlist row, gate "
    "record and owner-ratified exit record admit it (GATE-SCOPE-01; readiness is not admission).",
    "Never delete files or run destructive git/filesystem commands; cargo builds go through the rch offload; "
    "big scratch on $BUILD_SSD, never /tmp.",
]


def read(p):
    with open(p, encoding='utf-8') as fh:
        return fh.read()


def parse_sections(lines):
    """Map section key ('26.18', '26', 'D.18', 'D') -> (title, start, end) over line indexes."""
    heads = []
    for i, ln in enumerate(lines):
        m = re.match(r'^(#{2,4}) (?:Appendix )?(\d+(?:\.\d+)*|[A-L](?:\.\d+)*)\.? (.*)$', ln)
        if m:
            heads.append((i, len(m.group(1)), m.group(2), m.group(3).strip()))
    secs = {}
    for k, (i, lvl, key, title) in enumerate(heads):
        end = len(lines)
        for j, lvl2, _, _ in heads[k + 1:]:
            if lvl2 <= lvl:
                end = j
                break
        secs.setdefault(key, (title, i, end))
    return secs


def section_of(line_no, secs):
    best = None
    for key, (title, s, e) in secs.items():
        if s <= line_no < e and (best is None or (e - s) < (secs[best][2] - secs[best][1])):
            best = key
    return best


def block_from(lines, i):
    """A bullet or paragraph starting at line i, through its continuation lines."""
    out = [lines[i]]
    j = i + 1
    base = len(lines[i]) - len(lines[i].lstrip())
    while j < len(lines):
        ln = lines[j]
        if not ln.strip():
            break
        ind = len(ln) - len(ln.lstrip())
        if ln.lstrip().startswith(('- ', '| ', '#', '```')) and ind <= base:
            break
        out.append(ln)
        j += 1
    return '\n'.join(out)


def build_index(lines, secs):
    """ID -> list of (kind, section, text) definition snippets, in plan order."""
    idx = defaultdict(list)
    in_code = False
    for i, ln in enumerate(lines):
        if ln.startswith('```'):
            in_code = not in_code
            continue
        if in_code:
            continue
        m = re.match(r'^\s*(?:- )?\*\*([A-Z][A-Za-z0-9\-]*(?:-[A-Z0-9]+)*)\b', ln)
        if m and ID_RE.fullmatch(m.group(1)):
            idx[m.group(1)].append(('bullet', section_of(i, secs), block_from(lines, i)))
            continue
        m = re.match(r'^\| ([A-Z][A-Z0-9\-]*[A-Za-z0-9]|\d{3}) \|', ln)
        if m:
            key = m.group(1)
            if ID_RE.fullmatch(key) or re.fullmatch(r'\d{3}', key):
                idx[key].append(('row', section_of(i, secs), ln))
    return idx


def glossary(lines, secs):
    if 'G' not in secs:
        return {}
    _, s, e = secs['G']
    g = OrderedDict()
    for i in range(s, e):
        m = re.match(r'^- \*\*(.+?)\*\* — ', lines[i])
        if m:
            g[m.group(1)] = block_from(lines, i)
    return g


def table_header(lines, i):
    j = i
    while j > 0 and lines[j - 1].startswith('|'):
        j -= 1
    return lines[j] if j < i else ''


def wp_blocks(lines, secs):
    _, s, e = secs['40.2']
    out = {}
    i = s
    while i < e:
        m = re.match(r'^\*\*(WP-\d+) (.+?)\.\*\*', lines[i])
        if m:
            j = i + 1
            while j < e and not re.match(r'^\*\*WP-\d+ ', lines[j]) and not lines[j].startswith('#'):
                j += 1
            txt = '\n'.join(lines[i:j]).strip()
            name = re.sub(r'\s*\(M[0-4].*?\)$', '', m.group(2)).strip()
            sec_line = re.search(r'Sections?: (.+?)\.', txt.replace('\n', ' '))
            out[m.group(1)] = {'name': name, 'text': txt, 'sections': sec_line.group(1) if sec_line else ''}
            i = j
        else:
            i += 1
    return out


def first_paragraphs(lines, sec, n=2, cap=1400):
    title, s, e = sec
    paras, cur = [], []
    for ln in lines[s + 1:e]:
        if ln.startswith('#'):
            if paras or cur:
                break
            continue
        if not ln.strip():
            if cur:
                paras.append('\n'.join(cur))
                cur = []
                if len(paras) >= n:
                    break
            continue
        cur.append(ln)
    if cur and len(paras) < n:
        paras.append('\n'.join(cur))
    txt = '\n\n'.join(paras)
    return txt if len(txt) <= cap else txt[:cap].rsplit(' ', 1)[0] + ' …'


def longest_path(beads):
    order, seen = [], set()
    deps = {b['id']: b['depends_on'] for b in beads}

    def visit(x):
        if x in seen:
            return
        seen.add(x)
        for d in deps.get(x, []):
            visit(d)
        order.append(x)
    for b in beads:
        visit(b['id'])
    best, prev = {}, {}
    for x in order:
        cands = [(best[d], d) for d in deps.get(x, []) if d in best]
        if cands:
            v, d = max(cands)
            best[x], prev[x] = v + 1, d
        else:
            best[x], prev[x] = 1, None
    end = max(best, key=lambda k: best[k])
    path = []
    while end:
        path.append(end)
        end = prev[end]
    return list(reversed(path))


MILESTONE_SECS = {'M0': '39.2', 'M1': '39.3', 'M2': '39.4', 'M3': '39.5', 'M4': '39.6'}
PRIO = {'M0': 1, 'M1': 1, 'M2': 2, 'M3': 2, 'M4': 3}


INDEX_SECS = ('35', '36', '38', 'K', 'A', 'I', 'J', 'H', '39', '41')


def owner_section(i, snips):
    for kind, sec, txt in snips:
        if kind != 'row' or not sec or not sec.split('.')[0] in INDEX_SECS:
            continue
        for cell in [c.strip() for c in txt.strip('|').split('|')][1:]:
            m = re.fullmatch(r'§?(\d+\.\d+(?:\.\d+)?|[A-L]\.\d+)(?: .*)?', cell)
            if m and cell.startswith('§'):
                return m.group(1)
    for kind, sec, txt in snips:
        if kind == 'bullet' and sec:
            return sec
    return None


def owner_paragraphs(i, sec, lines, secs, cap=3200, shown=()):
    if not sec or sec not in secs:
        return ''
    _, s, e = secs[sec]
    blocks, cur, in_code = [], [], False
    for ln in lines[s + 1:e] + ['']:
        if ln.startswith('```'):
            in_code = not in_code
            continue
        if in_code:
            continue
        starts = ln.startswith(('- ', '|', '#')) or ln.startswith('**')
        if not ln.strip() or starts:
            if cur:
                blocks.append('\n'.join(cur))
            cur = [] if not ln.strip() or ln.startswith('#') else [ln]
            continue
        cur.append(ln)
    pat = re.compile(r'(?<![A-Z0-9-])' + re.escape(i) + r'(?![0-9A-Za-z])')
    norm = {' '.join(x.split()) for x in shown}
    hits = [b for b in blocks if pat.search(b) and not b.startswith('|') and ' '.join(b.split()) not in norm]
    out, used = [], 0
    for b in hits:
        if used + len(b) > cap:
            out.append('    …')
            break
        out.append('\n'.join('    ' + x.strip() for x in b.split('\n')))
        used += len(b)
    return '\n'.join(out)


LINES, SECS = [], {}


def fmt_defs(ids, idx, limit_per=3, total_cap=16000):
    out, used = [], 0
    for i in ids:
        snips = idx.get(i, [])
        if not snips:
            continue
        own = owner_section(i, snips)
        prose = owner_paragraphs(i, own, LINES, SECS, shown=[t for _, _, t in snips])
        seen = set()
        parts = []
        for kind, sec, txt in snips:
            t = txt.strip()
            if t in seen:
                continue
            seen.add(t)
            parts.append(f'  - (§{sec}) {t}' if kind == 'row' else f'  - (§{sec})\n' + '\n'.join(
                '    ' + x.strip() for x in t.split('\n')))
            if len(parts) >= limit_per:
                break
        block = f'- **{i}**' + (f' (owning section §{own})' if own else '') + '\n' + '\n'.join(parts)
        if prose:
            block += f'\n  - Definition in §{own}:\n' + prose
        if used + len(block) > total_cap:
            out.append(f'- (further definitions omitted for length: {", ".join(ids[ids.index(i):])})')
            break
        out.append(block)
        used += len(block)
    return '\n'.join(out)


def refusal_codes(text, codes):
    found = []
    for m in re.finditer(r'(?<![\d,.\-…])(\d{3})(?![\d,.%]|\s*(?:days|h\b|cases|beads|s\b))', text):
        c = m.group(1)
        if c in codes and c not in found:
            found.append(c)
    return found


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else 'spec'
    if mode not in ('spec', 'stats'):
        print(__doc__)
        sys.exit(2)
    os.makedirs(os.path.join(OUT, 'bodies'), exist_ok=True)
    if mode == 'stats':
        spec = json.load(open(os.path.join(OUT, 'spec.json'), encoding='utf-8'))
        sizes = sorted(len(x['description']) for x in spec['issues'])
        print('issues', len(spec['issues']), 'edges', len(spec['edges']))
        print('description bytes min/median/max', sizes[0], sizes[len(sizes) // 2], sizes[-1])
        return
    plan = read(PLAN)
    lines = plan.split('\n')
    secs = parse_sections(lines)
    LINES[:] = lines
    SECS.update(secs)
    idx = build_index(lines, secs)
    gl = glossary(lines, secs)
    wps = wp_blocks(lines, secs)
    beads = [json.loads(x) for x in read(BEADS_JSONL).split('\n') if x.strip()]
    by_id = {b['id']: b for b in beads}
    dependents = defaultdict(list)
    for b in beads:
        for d in b['depends_on']:
            dependents[d].append(b['id'])
    codes = {k for k in idx if re.fullmatch(r'\d{3}', k)}
    crit = set(longest_path(beads))
    exit_beads = {'M0': 'BD-064', 'M1': 'BD-136', 'M2': 'BD-189', 'M3': 'BD-205', 'M4': 'BD-217'}
    for m, bd in exit_beads.items():
        assert by_id[bd]['milestone'] == m and 'exit' in by_id[bd]['title'].lower(), (bd, by_id[bd]['title'])
    gloss_terms = sorted(gl, key=len, reverse=True)

    issues, edges = [], []
    # program root and milestone epics
    root_desc = ('# FrankenDeathcare program\n\n' + first_paragraphs(lines, secs['1'], n=3, cap=3000) + '\n\n'
                 '## Hard rules every bead inherits\n\n' + '\n'.join(f'- {r}' for r in HARD_RULES) + '\n\n'
                 '## Definition of Implemented (§0.4)\n\n' + first_paragraphs(lines, secs['0.4'], n=1, cap=2000))
    issues.append({'key': 'ROOT', 'title': 'FrankenDeathcare: agent-managed deathcare simulation and gym (program)',
                   'type': 'epic', 'priority': 1, 'labels': ['program'], 'parent': None,
                   'description': root_desc, 'design': '', 'acceptance': '', 'notes': 'Plan of record: '
                   'COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md (generated from planning/plan_parts).',
                   'slug': 'program'})
    for m, sk in MILESTONE_SECS.items():
        title, s, e = secs[sk]
        body = '\n'.join(lines[s:e]).strip()
        issues.append({'key': f'EPIC-{m}', 'title': f'{m}: {title}', 'type': 'epic', 'priority': PRIO[m],
                       'labels': [m.lower(), 'milestone'], 'parent': 'ROOT', 'slug': f'{m.lower()}-milestone',
                       'description': f'# Milestone {title}\n\nPlan §{sk}, verbatim (milestone discipline is '
                       f'§39.1; exits are on machinery only, ADJ-7).\n\n' + body,
                       'design': '', 'acceptance': f'- [ ] Exit bead {exit_beads[m]} closed with its evidence bundle '
                       'and owner-ratified exit record', 'notes': ''})

    # shared e2e harness
    harness_desc = (
        '# Shared e2e harness and JSONL test-log schema\n\n'
        'Every `e2e:<name>` acceptance test in this program is a scripted run of the `fdcare` binary against a '
        'sealed Sim world that writes a JSONL log to `target/test-logs/<name>.jsonl` (plan §41.1). This bead builds '
        'the one harness all of them use, so logs are uniform, diffable and sufficient to diagnose a failure without '
        're-running.\n\n'
        '## Log record (one JSON object per step)\n\n'
        '- `ts` (RFC 3339, monotonic step index), `test`, `step`, `command` (argv, never a shell string), '
        '`world_id`, `seed`, `envelope_digest` (the robot envelope of the command), `exit_code`, `refusal_code` and '
        '`refusal_fix` when present, `duration_ms`, `evidence_paths` (gate records, CAS digests), `expect` and '
        '`observed` for each assertion, `result` (pass/fail).\n'
        '- A final `summary` record: counts, failed assertions, the replay command.\n\n'
        '## Behaviour\n\n'
        '- Deterministic: seeds and world ids are explicit; a re-run with the same inputs gives byte-identical logs '
        'except timing fields.\n- No network; no real persons (synthetic only); sealed truth is never read by the '
        'test (it asks the sealer for scores only).\n- Fails closed: an unexpected exit code or a missing evidence '
        'path fails the step and prints the log path.\n- `xtask e2e <name>` runs one script; `xtask e2e --all` runs '
        'every registered script and writes an index.\n\n'
        '## Tests\n\n- `unit:xtask::e2e` for the log schema (serde round trip, schema digest pinned).\n'
        '- `e2e:harness-selftest`: a passing, a failing and a refusing scripted command, with the expected log.')
    issues.append({'key': 'E2E-HARNESS', 'title': 'Shared e2e harness: xtask e2e and the JSONL test-log schema',
                   'type': 'task', 'priority': 1, 'labels': ['m0', 'wp-02', 'test-infra', 'e2e'],
                   'parent': 'EPIC-M0', 'slug': 'e2e-harness', 'description': harness_desc,
                   'design': 'Home: xtask (e2e subcommand) and a small test-support module; log schema is a frozen '
                   'format from M0 (versioned, never edited in place).',
                   'acceptance': '- [ ] `unit:xtask::e2e` passes\n- [ ] `e2e:harness-selftest` passes and its log '
                   'matches the pinned golden\n- [ ] CONTRACT.md documents the schema', 'notes': ''})
    edges.append(('E2E-HARNESS', 'BD-002'))

    by_wp_ms = defaultdict(list)
    for b in beads:
        wp = b.get('wp') or ''
        w = wps.get(wp, {})
        m = b['milestone']
        text = b['title'] + ' ' + b['done_when']
        ids = []
        for t in ID_RE.findall(text):
            if t not in ids and t != b['id']:
                ids.append(t)
        # pull ids from the definitions of gates named (one level) so the bead carries its clause context
        gate_ids = [i for i in ids if i.startswith('GATE-')]
        codes_here = refusal_codes(text, codes)
        tests = [t.strip('`') for t in TEST_RE.findall(text)]
        human = b['title'].startswith('[H]')
        deps = b['depends_on']
        dep_lines = '\n'.join(f'- {d}: {by_id[d]["title"]} — done when {by_id[d]["done_when"]}' for d in deps
                              if d in by_id) or '- none (a root bead)'
        dnt = dependents.get(b['id'], [])
        unblock_lines = '\n'.join(f'- {d}: {by_id[d]["title"]}' for d in dnt[:25]) or '- none'
        if len(dnt) > 25:
            unblock_lines += f'\n- … and {len(dnt) - 25} more'
        defs = fmt_defs(ids, idx)
        code_defs = fmt_defs(codes_here, idx, limit_per=2, total_cap=4000)
        msec = MILESTONE_SECS[m]
        mgoal = first_paragraphs(lines, secs[msec], n=1, cap=900)
        # glossary terms mentioned in the title, done-when or the gate definitions
        scan = text + ' ' + defs
        gterms = []
        for term in gloss_terms:
            if len(gterms) >= 8:
                break
            if re.search(r'(?<![A-Za-z])' + re.escape(term) + r'(?![A-Za-z])', scan):
                gterms.append(term)
        gdefs = '\n'.join(gl[t] for t in gterms)
        kind = 'human' if human else ('decide' if 'DECIDE-' in text else 'build')
        desc = [f'# {b["id"]}: {b["title"]}', '',
                f'**Milestone:** {m} (plan §{msec}). **Work package:** {wp} {w.get("name", "")}. '
                f'**Kind:** {"[H] performed by a human role; agents prepare inputs only" if human else kind}.'
                + (' **On the critical path** (the 40-bead longest chain).' if b['id'] in crit else ''), '',
                '## What this bead delivers', '', b['title'], '',
                f'**Done when:** {b["done_when"]}', '',
                '## Why it exists (work package charter)', '', w.get('text', '(no work-package text)'), '',
                f'## Milestone context ({m})', '', mgoal, '']
        if defs:
            desc += ['## Definitions this bead must satisfy (verbatim from the plan)', '', defs, '']
        if code_defs:
            desc += ['## Refusal codes named by this bead', '', code_defs, '']
        if gdefs:
            desc += ['## Glossary terms used', '', gdefs, '']
        desc += ['## Depends on (must be closed first)', '', dep_lines, '',
                 '## Unblocks', '', unblock_lines, '',
                 '## Plan sections to know', '', f'{w.get("sections", "")} (as listed by {wp}); milestone §{msec}.']
        description = '\n'.join(desc)
        acc = [f'- [ ] Done-when passes: {b["done_when"]}; the close reason cites the gate record or test-log path '
               '(xtask close-reason lint)']
        for t in tests:
            if t.startswith('e2e:'):
                acc.append(f'- [ ] `{t}` runs through the shared e2e harness and writes '
                           f'`target/test-logs/{t[4:]}.jsonl` (command, world id, seed, envelope digest, exit code, '
                           'refusal code, evidence paths, per-assertion expect/observed)')
            elif t.startswith('unit:'):
                acc.append(f'- [ ] `{t}` unit tests cover every public function, each refusal path and each '
                           'invariant the bead names')
            else:
                acc.append(f'- [ ] `{t}` recorded with its inputs and source digests')
        if gate_ids:
            acc.append('- [ ] Gate record(s) for ' + ', '.join(gate_ids) + ' written with arithmetic, the command '
                       'that produced it, effect class and outcome (§34.3)')
        if codes_here:
            acc.append('- [ ] Each refusal code named (' + ', '.join(codes_here) + ') has a test that triggers it '
                       'and checks its exit code and fix text')
        if not human:
            acc.append('- [ ] CONTRACT.md of each touched crate states inputs, outputs, invariants, refusals and '
                       'no-claims; no module or verb outside the active allowlist row')
            acc.append('- [ ] Logging: structured logs (tracing) at decision points with ids and digests, no '
                       'personal data; test failures print the log path')
        else:
            acc.append('- [ ] A dated audit record with source digests exists; any agent-prepared input is marked '
                       'as prepared, not performed')
        design = (f'Crates and modules: see {wp} charter above. ' + (
            'This is an [H] bead: no code path may perform the act; tooling only prepares and records it.'
            if human else 'Keep kernels Cx-free; asupersync only through fdcare-runtime; types live in their '
            'owning section\'s crate (§30.5 layers).'))
        labels = [m.lower(), wp.lower() if wp else 'no-wp']
        if human:
            labels.append('human')
        if b['id'] in crit:
            labels.append('critical-path')
        if gate_ids:
            labels.append('gate')
        if any(t.startswith('e2e:') for t in tests):
            labels.append('e2e')
        if 'DECIDE-' in text:
            labels.append('decide')
        issues.append({'key': b['id'], 'title': f'{b["id"]}: {b["title"]}', 'type': 'task',
                       'priority': 0 if b['id'] in crit else PRIO[m], 'labels': labels,
                       'parent': f'EPIC-{m}', 'slug': b['id'].lower(), 'description': description,
                       'design': design, 'acceptance': '\n'.join(acc),
                       'notes': f'Source: plan §41 row {b["id"]} ({m}, {wp}). Regenerate with '
                       'planning/plan_parts/tools/beads_build.py.'})
        for d in deps:
            edges.append((b['id'], d))
        if any(t.startswith('e2e:') for t in tests) and b['id'] != 'BD-002':
            edges.append((b['id'], 'E2E-HARNESS'))
        exit_ids = set(exit_beads.values())
        if wp and wp != 'WP-01' and b['id'] not in exit_ids:
            by_wp_ms[(wp, m)].append(b)

    # per (work package, milestone) e2e beads
    for (wp, m), bs in sorted(by_wp_ms.items()):
        agent = [x for x in bs if not x['title'].startswith('[H]') and 'DECIDE-' not in x['title']]
        if not agent:
            continue
        w = wps.get(wp, {})
        key = f'E2E-{wp}-{m}'
        covered = '\n'.join(f'- {x["id"]}: {x["title"]} — done when {x["done_when"]}' for x in bs)
        desc = (f'# {wp} · {m} end-to-end test script: {w.get("name", "")}\n\n'
                f'One scripted end-to-end run that exercises every bead of {wp} delivered in {m} together, through '
                'the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under '
                '`target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the '
                'outputs of one bead are the inputs of the next exactly as the work package charter says, refusals '
                'fire where they must, and the evidence paths each gate record needs are produced by the run.\n\n'
                f'## Beads covered ({len(bs)})\n\n{covered}\n\n'
                f'## Work package charter\n\n{w.get("text", "")}\n\n'
                '## Script requirements\n\n'
                f'- Name `e2e:{wp.lower()}-{m.lower()}`; deterministic seeds; synthetic persons only; no network.\n'
                '- For each covered bead: drive its happy path end to end, and at least one refusal path per refusal '
                'code the bead introduces, asserting exit code, refusal code and fix text.\n'
                '- Log every step (command argv, world id, seed, envelope digest, exit code, refusal, duration, '
                'evidence paths, expect/observed) and a summary record; a failure must be diagnosable from the log.\n'
                '- Re-run gives byte-identical logs except timing; the replay command is printed in the summary.\n'
                f'- Registered in `xtask e2e --all` and run by the {m} exit bead.')
        issues.append({'key': key, 'title': f'E2E {wp} · {m}: {w.get("name", "")} composed end to end',
                       'type': 'task', 'priority': PRIO[m], 'labels': [m.lower(), wp.lower(), 'e2e', 'test-infra'],
                       'parent': f'EPIC-{m}', 'slug': f'e2e-{wp.lower()}-{m.lower()}', 'description': desc,
                       'design': 'Script lives beside the harness (xtask e2e registry); it calls only registered '
                       'verbs admitted at this milestone.',
                       'acceptance': f'- [ ] `e2e:{wp.lower()}-{m.lower()}` passes on the pinned seeds\n'
                       '- [ ] Every covered bead\'s acceptance path and refusal codes are exercised\n'
                       '- [ ] Log is complete per the harness schema and the summary prints the replay command',
                       'notes': 'Added at bead conversion: work-package composition test (plan §41.1 e2e '
                       'convention; §0.4 Implemented).'})
        edges.append((key, 'E2E-HARNESS'))
        for x in bs:
            edges.append((key, x['id']))
        edges.append((exit_beads[m], key))

    rules = '\n'.join(f'- {r}' for r in HARD_RULES)
    for it in issues:
        if it['key'] == 'ROOT':
            continue
        it['description'] = (it['description'].rstrip() + '\n\n## Design notes\n\n' + it['design'] +
                             '\n\n## Hard rules (program-wide; see the program epic)\n\n' + rules +
                             ('\n\n## Provenance\n\n' + it['notes'] if it['notes'] else ''))
    spec = {'issues': issues, 'edges': edges}
    with open(os.path.join(OUT, 'spec.json'), 'w', encoding='utf-8') as fh:
        json.dump(spec, fh, ensure_ascii=False, indent=1)
    for it in issues:
        with open(os.path.join(OUT, 'bodies', it['key'] + '.md'), 'w', encoding='utf-8') as fh:
            fh.write(it['description'] + '\n\n---\n## Design\n' + it['design'] + '\n\n## Acceptance\n'
                     + it['acceptance'] + '\n')
    # cycle check over the full edge set
    g = defaultdict(list)
    for a, b2 in edges:
        g[a].append(b2)
    state = {}

    def dfs(u, stack):
        state[u] = 1
        for v in g[u]:
            if state.get(v) == 1:
                raise SystemExit(f'cycle: {" -> ".join(stack + [u, v])}')
            if not state.get(v):
                dfs(v, stack + [u])
        state[u] = 2
    sys.setrecursionlimit(10000)
    for u in list(g):
        if not state.get(u):
            dfs(u, [])
    sizes = sorted(len(x['description']) for x in issues)
    print(f'issues {len(issues)} (beads {len(beads)}, e2e {sum(1 for x in issues if x["key"].startswith("E2E-WP"))}, '
          f'epics {sum(1 for x in issues if x["type"] == "epic")}); edges {len(edges)}; cycles 0')
    print('description bytes min/median/max', sizes[0], sizes[len(sizes) // 2], sizes[-1])
    print('critical path', len(crit))


if __name__ == '__main__':
    main()
