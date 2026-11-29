# FrankenDeathcare

FrankenDeathcare is a plan for a bottom-up simulation, national digital twin and agent gym for the US and Canadian
deathcare industry. It covers funeral homes, cemeteries, crematories and their assets, preneed contracts, trusts,
workforce, pricing, accounting and capital. The goal is a system in which AI agents can run a deathcare company end
to end at SCI scale, inside a simulator whose consumer-facing outputs, custody chain and reserved legal acts stay
under hard guards.

It is built on [asupersync](https://github.com/Dicklesworthstone/asupersync) and the franken suite: FrankenSim and
its materials database, franken_accounting, fsqlite, fastmcp, frankenscipy and franken_mining. Its public-data lane
uses only free government sources (Census, CDC WONDER and NCHS, Statistics Canada, BLS, state and provincial
regulators).

**Status: plan of record final; no code yet.** The plan went through four review rounds and was converted into a
dependency graph of beads. Implementation starts at milestone M0.

## What is in this repository

| Path | What it is |
|---|---|
| [`COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`](COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md) | The plan of record (≈ 20,700 lines, §0–§41 + Appendices A–L). **Generated: do not edit by hand.** |
| [`planning/plan_parts/`](planning/plan_parts/) | The source of the plan: part files, `tools/` (assembler and checkers), `snapshots/` (r0, r1, r2, r4) |
| [`planning/PLAN_SPINE.md`](planning/PLAN_SPINE.md) | The spine: shared types, crate map, refusal-code blocks |
| [`planning/STATE.md`](planning/STATE.md) | Operator status log: what was done, when, and with which checks |
| [`planning/reviews/`](planning/reviews/) | Review rounds R1–R4 and how each change was disposed |
| [`planning/research/`](planning/research/) | Phase-1 study notes R1–R8 and the public-data catalog |
| [`planning/brenner/`](planning/brenner/) | Brenner-style hypothesis passes B1–B7, cross-exams, adjudication, distillations |
| [`planning/idea_wizard/`](planning/idea_wizard/) | Idea-wizard 30 → 5 → 15 outcomes (IW-01…IW-15) |
| [`MOR_CASE.md`](MOR_CASE.md), [`MOR_CLAIMS.jsonl`](MOR_CLAIMS.jsonl), [`MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`](MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md), [`.mor/`](.mor/) | Modes-of-reasoning analysis: evidence case (E-ids), 128 audited claims, report, run artifacts |
| [`planning/beads_build/`](planning/beads_build/) | Plan → beads conversion: spec, per-bead bodies, polishing marching order and logs |
| [`.beads/issues.jsonl`](.beads/) | The beads (br, prefix `fdc`): the implementation task graph |
| `deep-research-results-chatgpt.md`, `deep_research_prompt.md` | Pre-plan inputs (see plan §0.2 on the prompt file) |

## The plan in one screen

- **Spine (§7–§12):** claims with evidence classes and knowledge states; units, money and legal clocks; identity
  keys; a forecast registry with a vintage tape and proper scores; guards and a refusal catalogue (exit codes and fix
  text); an append-only ledger with CAS, provenance and deterministic replay.
- **Domain (§13–§25):** national atlas and catchments; demand (population, mortality, disposition mix); the case and
  custody chain; operations; arrangement and pricing under the FTC Funeral Rule; cemeteries; preneed; trusts and
  perpetual care; assets and fleet; workforce; capital; law (Texas first); accounting and tax.
- **Agents (§26–§28):** the gym (worlds, scoring, exploit resistance), agency and assurance (reserved human acts,
  mandates, the effect state machine), and the agent surface (`fdcare` CLI, robot docs, capabilities).
- **Substrate (§29–§33):** one asupersync runtime and `Cx`, ≤ 12 crates with scope control, the FrankenSim and
  matdb expansion, the public-data lane, and the franken_accounting bridge.
- **Control (§34–§41):** verification doctrine, the gate register with its arithmetic, decide records and kill criteria,
  the risk register, the OPEN register, milestones M0–M4, work packages and the bead table.

Hard rules hold throughout. Reserved acts (licensed-human acts) cannot be represented for agents. Consumer-facing
bytes come only from the kernel. There is no per-family price discrimination or grief targeting. The Real lane stays
closed (Sim and Shadow only). The custody-harm margin is 0.

### Milestones

| Milestone | Target | Scope |
|---|---|---|
| M0 | months 0–3 | spine, registries, sealer, law, vintage tape and runtime |
| M1 | month 6 | the FS-1 wedge at 8 homes |
| M2 | month 12 | full FS-1, the workbench and the authority boundary |
| M3 | month 18 | the FS-2 cemetery estate and FA posting |
| M4 | month 24 | the FS-3 company with regional books |

Milestones exit on machinery (gate records), not on calendar dates.

## Working with the plan

```bash
# Rebuild the plan of record from its parts (never edit the assembled file)
python3 -I planning/plan_parts/tools/assemble.py

# Check: numbering, line widths, freshness against the parts
python3 -I planning/plan_parts/tools/assemble.py --check --fresh

# Other checkers (each exits non-zero on a problem)
python3 -I planning/plan_parts/tools/p7_dag.py          # bead DAG: cycles, acceptance tests, widths
python3 -I planning/plan_parts/tools/p6_gate_arith.py   # quoted gate arithmetic
python3 -I planning/plan_parts/tools/refusal_catalog.py # refusal codes: collisions, families, exits
python3 -I planning/plan_parts/tools/phij_refresh.py --check   # generated appendix tables are fresh
python3 -I planning/plan_parts/tools/p7_schedule.py --scenario base   # working-day range per milestone
```

Edit a part under `planning/plan_parts/`, re-assemble, then run the checks. Owner rulings live in plan §0.3a
(ODR-01…ODR-11).

## Working with the beads

The task graph is in [beads_rust](https://github.com/Dicklesworthstone/beads_rust) (`br`). The SQLite database is
local; `.beads/issues.jsonl` is the tracked export.

```bash
br sync --import-only        # after cloning: build the local DB from issues.jsonl
br ready --json              # unblocked work
bv --robot-next              # graph-aware top pick (never run bare `bv`)
br show <id> --json          # a bead is self-contained: deliverable, tests, gates, why
br dep cycles                # must stay empty
br sync --flush-only         # before committing bead changes
```

The graph has 417 issues: a program epic, five milestone epics (M0–M4), 324 plan beads (`BD-001`…`BD-324`), a
shared end-to-end harness and 86 work-package × milestone end-to-end beads. Every plan bead carries its acceptance
checklist, with unit tests and JSONL-logged e2e scripts. M0 beads have been polished to steady state. M1–M4 are
polished just before their milestone starts.

## Licence

Owned by the author. The suite crates FDC builds on carry the MIT License with the OpenAI/Anthropic Rider. Code lifted
from them keeps that rider in FDC's LICENSE (plan §29.7). The plan and research are public; ODR-07 keeps the gym,
its binaries and runnable receipts internal through M4.
