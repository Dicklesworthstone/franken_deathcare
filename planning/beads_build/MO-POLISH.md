# Marching order: polish the FrankenDeathcare beads (plan space)

Project root `/Users/jemanuel/projects/franken_deathcare` (not a git repo). No code exists yet; we are still in plan
space. The plan of record, `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md` (≈ 20,800 lines), was converted into `br`
beads by `planning/plan_parts/tools/beads_build.py` + `beads_apply.py`:

- 1 program epic, 5 milestone epics (M0–M4, parents of their beads; never blocked), 324 plan beads (title prefix
  `BD-nnn:`, external ref `BD-nnn`, id `fdc-bd-nnn-…`), 1 shared e2e-harness bead, 86 work-package × milestone e2e
  beads (`E2E WP-xx · Mk: …`), 1,423 dependency edges. Labels: milestone (`m0`…`m4`), work package (`wp-01`…),
  `human` ([H] beads a human role performs), `critical-path`, `gate`, `e2e`, `decide`, `test-infra`.
- Each description was generated from the plan: deliverable, done-when, work-package charter, milestone context,
  verbatim definitions of every gate / ID / refusal code it names (with the owning section's prose), glossary
  terms, dependencies, what it unblocks, design notes, program hard rules, provenance.

## Read first

1. `/Users/jemanuel/AGENTS.md` and the hard rules in `/Users/jemanuel/projects/AGENTS.md` (never delete files; no
   destructive commands; signal only your own processes).
2. The `br` and `bv` rules: ALWAYS `--json` for reads; NEVER bare `bv` (use `bv --robot-*` only); `br dep cycles`
   must stay empty. Pass `--lock-timeout 60000` on every `br` write (other polishers write concurrently).
3. The plan sections your beads cite (read them in the plan; `rg -n` the IDs).

## Your task (the polish prompt)

Check over each bead in your slice super carefully — are you sure it makes sense? Is it optimal? Could we change
anything to make the system work better for users? If so, revise the beads. It's a lot easier and faster to operate
in "plan space" before we start implementing these things! **DO NOT OVERSIMPLIFY THINGS! DO NOT LOSE ANY FEATURES
OR FUNCTIONALITY!** Make sure that as part of these beads we include comprehensive unit tests and e2e test scripts
with great, detailed logging so we can be sure that everything is working perfectly after implementation. ONLY use
the `br` tool to create and modify beads and dependencies.

Concretely, for every bead in your slice:

- **Self-contained.** A fresh implementing agent must be able to do the bead from `br show` alone, never opening the
  plan. Add what is missing from the plan's defining sections: the types and fields involved, the crate/module home,
  the exact pass criteria and worked numbers, refusal codes with their exit and fix text, invariants, what NOT to do,
  and the *why* (background, reasoning, how it serves the program). Keep the generated sections; improve them.
- **Tests.** Concrete unit tests (named cases, edge cases, every refusal path, property/fuzz where the plan names
  them), and for anything reachable from the `fdcare` binary an e2e script through the shared harness with detailed
  JSONL logging (`target/test-logs/<name>.jsonl`). Put them in the acceptance-criteria checklist
  (`br update <id> --acceptance-criteria "…"`; keep every existing item).
- **Scope.** One coherent unit of work. If a bead is too big for one agent session, create sub-beads
  (`br create … --parent <milestone epic> --labels <same labels>`), move named parts to them, add the edges, and
  narrow the original — never drop a part.
- **Dependencies.** Add missing edges, remove wrong ones (`br dep add|remove <issue> <depends-on>`); a bead never
  depends on a later milestone; never make an epic depend on anything; check `br dep cycles` after edits.
- **[H] beads** stay human-performed: agents prepare inputs; the bead must say exactly what the human does and what
  record closes it.
- **Hard rules** (reserved acts unrepresentable; consumer bytes only from the kernel; no per-family price
  discrimination or grief targeting; Real closed; custody-harm margin 0) are never
  weakened. The licence rider binds nothing at build time: the owner is its licensor (ODR-08).

Edit descriptions with `br update <id> --description-file - --lock-timeout 60000` (pipe the full new text on stdin;
do not shorten a description by more than half — br refuses, and that would lose content). Do not use `--force`.

Work bead by bead and keep a log at `planning/beads_build/polish_<round>_<slice>.md`: one line per bead
(`id | changed: description/acceptance/deps/split/none | summary`), appended as you go so an interruption loses
nothing. Use `bv --robot-insights`, `bv --robot-suggest` and `bv --robot-alerts` (scoped with `--label <milestone>`
where useful) to look for missing deps, duplicates and bottlenecks in your slice.

Finish with `br dep cycles` (empty) and reply: `POLISH <round> <slice> DONE`, counts (beads reviewed, changed,
created, edges added/removed), and ≤ 6 lines on anything you could not resolve.

## Economy (owner instruction)

Be economical with tokens: read only the plan passages your beads need (`rg -n` the IDs and terms, then read those
line ranges); do not read the whole plan; keep the log to one line per bead; do not narrate.

## Lessons from M0/M1 (apply them)

- Do the work yourself; do not spawn sub-agents.
- Placeholder acceptance items ending "(baseline; polish names the cases)" must be replaced by concrete named cases.
- Refusal codes: cite code, catalogue name and exit exactly as the catalogue table in
  `planning/plan_parts/PA_appendices_HIJ.md` (`<!-- GEN:catalog -->`) has them; run
  `python3 -I planning/plan_parts/tools/beads_refcheck.py` at the end (must report 0 findings). Never invent codes.
  Real closed is 325; 308 is a mismatched or implicit (unnamed) world.
- Crate and module names come from the plan (custody is `fdcare-world::custody`; consent is
  `fdcare-world::consent`). Check the polished earlier-milestone beads your beads depend on (`br show <id> --json`)
  and keep type, file and module names consistent with them.
