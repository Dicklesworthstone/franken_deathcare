# Changelog

All notable changes to FrankenDeathcare are recorded here. Milestone M0 implementation is actively underway on `main`
(mirrored to `master`); no external releases or git tags exist through M4 (`ODR-07`). The planning stages (r0…r4) below
are archived under `planning/plan_parts/snapshots/`.

## Scope and method

- **Scope window:** from the first deep-research inputs (2026-11-25) through the creation of this repository
  (2026-11-29).
- **Git history:** this repository starts with a single import commit,
  [`6d265e8`](https://github.com/Dicklesworthstone/franken_deathcare/commit/6d265e874ae6cb9887b3a5ab7384ababaaa70987).
  The history before it was reconstructed from other sources.
- **Evidence used, in priority order:**
  1. The operator status log [`planning/STATE.md`][state] (timestamped entries).
  2. The parts snapshots in [`planning/plan_parts/snapshots/`][snapshots].
  3. The review and disposition files in [`planning/reviews/`][reviews], and the rulings in
     [`LEAD_RULINGS.md`][rulings] and plan §0.3a.
  4. The beads tracker [`.beads/issues.jsonl`][issues].
  5. File timestamps on review outputs.
- **Releases vs tags:** there are no git tags and no GitHub Releases. Stage names (r0…r4) are snapshot folders, not
  tags.
- Times are local (America/New_York) as the status log records them.

## Version Timeline

| Stage | Date | Snapshot / evidence | What landed |
|---|---|---|---|
| Inputs | 2026-11-25 | [`deep-research-results-chatgpt.md`][dr], [`deep_research_prompt.md`][dp] | Deathcare deep-research results. The prompt file later proved byte-identical to a sibling project's (OPEN-OWNER-1; closed by ODR-01) |
| Study and analysis | 2026-11-28 | [`planning/research/`][research], [`MOR_CASE.md`][morcase], [`planning/brenner/`][brenner], [`planning/idea_wizard/`][iw] | Research notes R1, R3–R8; modes-of-reasoning case and 128 audited claims; Brenner passes B1–B7, cross-exams X1–X7, adjudication ADJ-1…14; ideas IW-01…IW-15 |
| r0 draft | 2026-11-28 ~23:30 | [`snapshots/r0/`][r0] | Plan spine and 12 part files; first assembled plan (13,538 lines) |
| r1: review round 1 | 2026-11-28 | [`snapshots/r1/`][r1]; [`R1_cod`][r1cod], [`R1_agy`][r1agy], [`R1_sub`][r1sub] | 81 proposed changes (22 + 22 + 37); rulings L1–L7; 96 gates, 136 OPEN items, 217 beads, 312 refusal codes |
| r2: review round 2 | 2026-11-29 ~00:25 | [`snapshots/r2/`][r2]; [`R2_agy`][r2agy] | 22 whole-document changes integrated |
| r3: external review | 2026-11-29 ~12:15 | [`R3_external`][r3]; [`R3_dispositions_lead`][r3lead] | All 82 proposals integrated; Appendix L; tracks T-A…T-H; GATE-DEMO-01…12; 147 gates, 178 OPEN, 304 beads, 361 refusal codes; 20,411 lines |
| Owner rulings | 2026-11-29 | plan §0.3a | Owner delegated open decisions; rulings ODR-01…ODR-11 |
| r4: review round 4 (final) | 2026-11-29 ~13:57 | [`snapshots/r4/`][r4], [`PLAN_r4_final.md`][r4final]; [`R4_sub_A`][r4a], [`R4_sub_B`][r4b], [`R4_sub_C`][r4c] | 27 structural and 50 marginal findings, all integration defects, all fixed; 324 beads; 20,791 lines; plan declared final |
| Beads | 2026-11-29 ~14:30–16:30 | [`.beads/issues.jsonl`][issues], [`planning/beads_build/`][bb] | 417 issues and 1,440 edges in `br`; M0 polished to steady state |
| ODR-08 correction | 2026-11-29 ~17:00 | [`planning/STATE.md`][state] | The licence-rider permission gate was withdrawn (the owner is the licensor); 1,436 edges; 20,746 lines |
| Repository | 2026-11-29 | [`6d265e8`](https://github.com/Dicklesworthstone/franken_deathcare/commit/6d265e874ae6cb9887b3a5ab7384ababaaa70987) | Private GitHub repository; README, .gitignore, this changelog |
| Bead polish M1–M4 | 2026-11-29 evening | [`planning/beads_build/`][bb] (`polish_r1_m1*.md` … `polish_r2_m234.md`) | All milestones polished to steady state (M2–M4 round 2 changed 14 of 184); refusal-code cross-check tool reports 0 findings |
| M0 implementation (in progress) | 2026-11-30 → 2026-12-03 | [`Cargo.toml`](Cargo.toml), [`evidence/M0.toml`](evidence/M0.toml), [`gate_records/`](gate_records/) | 10 M0 main crates + `closures/ingest` + `xtask`; 46 active M0 CLI verbs (`GATE-PARITY-DC-01` bidirectional parity, hardened runnable 346 unknown-flag `fix_cmd` via `fdc-n7lk`); `GATE-REG-01` CI green (`fdc-jhsu`, `skipped_planted_fns=14`, zero exit mismatches); `GATE-CUSTODY-00` (zero-margin schedule, cross-site transfer conservation, ambient-clock/double-count/backwards-time guards, fail-closed interlocks), `GATE-UNIT-01`, `GATE-OPS-01`, `GATE-CLAIM-01` (behavioral NL-13..19 + 10k multi-hop DAGs), `AUDIT-OWNER-M0` (4/4 negatives), `AUDIT-INGEST-AIRLOCK` (`fdc-2ukj`, bit-for-bit reproducible binary + producer binding), `E2E-ORIENTATION-M0`, `E2E-WORLD-BINDING`, `E2E-SKELETON-M0` (`BD-226` Walking Skeleton v0, 21/21 steps + real `stages.txt`/BLAKE3 receipt validation + byte-identical replay), `GATE-ENV-DC-01-law` (`BD-308` `e2e:m0-reads-law`, 18/18 steps + fenced citations/12-flag/stale-114/dynamic-fix_cmd checks + byte-identical replay), composed `e2e:wp-11-m0` (12/12 steps) & `e2e:wp-38-m0` (6/6 steps), agent-prepared `[H]` validators & templates (`xtask sealer-redteam-prep` 26-attack harness for `[H] BD-053` / `GATE-SEAL-01`; `xtask check-day1-manifest` 7/7 §10.4 lanes + CAS SHA-256/BLAKE3 + 7 negatives for `[H] BD-003`; `xtask check-pool-read` ON §53(2)/FL 497/TX 712 + 0 Verified + 7 negatives for `[H] BD-017` — all strictly failing closed until human sign-off), `e2e:forecast-register`, `e2e:statcan-stale`, `e2e:wonder-lane`, `e2e:tape-faults`, `e2e:doctor-law`; 4/6 §39.2 M0 exit criteria met |

## Evidence base and analysis (2026-11-25 → 2026-11-28)

The plan was written only after a study phase. That phase fixed the evidence IDs (E###) that the plan cites
throughout and recorded what the sibling plans had learned. Each later design choice traces to an evidence ID, an
audited claim or an adjudication.

**Delivered capability**

- Research notes [`planning/research/`][research]:
  - R1: template, gym digest and the mapping from mining subsystems to deathcare.
  - R3: FrankenSim and matdb.
  - R4: franken_accounting and its deathcare pack.
  - R5: asupersync and the suite.
  - R6: public data, with a 143-row catalogue.
  - R7: SCI, peers, equipment and failures.
  - R8: methods and state of the art.
- Modes-of-reasoning run `20261128T192000Z`:
  - evidence case [`MOR_CASE.md`][morcase];
  - 128 audited claims in [`MOR_CLAIMS.jsonl`][morclaims];
  - the report [`MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`][morreport];
  - run artifacts and the final snapshot under [`.mor/`][mor] (the validator reported 0 errors).
- Brenner workspace [`planning/brenner/`][brenner]:
  - hypothesis passes B1–B7 across Claude, Codex and Gemini panes;
  - cross-exams X1–X7 and adjudication ADJ-1…14;
  - distillations by model family, disagreement register D1–D11 and a meta-synthesis.
- Idea wizard [`IDEA_WIZARD_30_5_15.md`][iw]: 30 ideas winnowed to 5, then 15 (IW-01…IW-15). Appendix B of the plan
  records which became features and which were merged into others.

**Closed workstreams**

- Phase-1 study and the modes-of-reasoning audit. Brenner passes, cross-exams and distillations.

**Representative commits**

- [`6d265e8`](https://github.com/Dicklesworthstone/franken_deathcare/commit/6d265e874ae6cb9887b3a5ab7384ababaaa70987).
  This is the import commit; all earlier work is described from the status log.

## Plan architecture: spine, parts and the assembler (r0, 2026-11-28)

The plan is generated, not hand-edited. [`PLAN_SPINE.md`][spine] holds the shared types, crate map and refusal-code
blocks. Part files in [`planning/plan_parts/`][parts] hold §0–§41 and the appendices. `tools/assemble.py` builds
[`COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`][plan], adds the contents and Appendix K, strips section registers
and checks numbering, widths and freshness.

**Delivered capability**

- The assembler (`assemble.py`, with `--check --fresh`) and these checkers:
  - `p6_coverage`: registered IDs are present;
  - `p6_gate_arith`: the quoted gate arithmetic;
  - `p7_dag`: the bead DAG, its acceptance tests and line widths;
  - `p7_idcheck`;
  - `appendix_ids`;
  - `alias_map`;
  - `refusal_catalog`: collisions, families and exits;
  - `phij_refresh`: the generated appendix tables;
  - `p7_schedule`: working-day ranges per milestone.
- Plan structure:
  - spine §7–§12;
  - domain §13–§25 (atlas, demand, case and custody, operations, FTC-Rule pricing, cemeteries, preneed, trusts,
    assets, workforce, capital, law, accounting);
  - agents §26–§28 (gym, agency and assurance, agent surface);
  - substrate §29–§33;
  - control §34–§41 (verification, gates, decide and kill records, risks, OPEN register, milestones, work packages,
    bead table);
  - Appendices A–L.

**Closed workstreams**

- Spine v0.1; the 12 part files; the first assembly (13,538 lines).

## Review rounds r1–r4 (2026-11-28 → 2026-11-29)

Four rounds took the plan to steady state, at which point round 4 found integration defects only. Each round left a
snapshot of the parts and a disposition record for every proposal.

**Delivered capability**

- **r1:** three reviewers proposed 81 changes. Rulings L1–L7 ([`LEAD_RULINGS.md`][rulings]) resolved the
  conflicting proposals, followed by per-part integration and two cross-part passes. Counts after r1: 96 gates, 24
  decide records, 44 kill criteria, 136 OPEN items, 217 beads, 312 refusal codes, 28 reserved-act rows.
- **r2:** one whole-document review with 22 changes ([`R2_agy`][r2agy]; dispositions A and B).
- **r3:** an owner-directed external review of 82 proposals ([`R3_external`][r3]): R01–R11, D01–D29, M01–M25 and
  S01–S17. Every item is cited in the plan as `R3-<id>`, and none was rejected. It added:
  - Appendix L (external sources);
  - capability tracks T-A…T-H and the twelve demonstrations (GATE-DEMO-01…12);
  - the opportunity register (§36.6);
  - a factorial interaction test for the gym's value thesis;
  - the schedule tool.

  Counts after r3: 147 gates, 29 decide records, 46 kill criteria, 178 OPEN items, 304 beads, 361 refusal codes, 276
  ADRs.
- **r4:** three fresh reviewers ([`A`][r4a], [`B`][r4b], [`C`][r4c]) reported 27 structural and 50 marginal
  findings. Integrators J1–J3 fixed them all (gates without beads, missing edges, a duplicate ID). Result: 324 beads,
  20,791 lines, and the final snapshot [`PLAN_r4_final.md`][r4final].

**Closed workstreams**

- R1, R2, R3 and R4 dispositions in [`planning/reviews/`][reviews].

## Owner rulings ODR-01…ODR-11 (2026-11-29)

The owner delegated the open owner decisions. Plan §0.3a records each ruling and the OPEN item it closes.

**Delivered capability**

- **ODR-01:** the brief of record is E001–E003.
- **ODR-02:** the program builds Sim and Shadow only; the Real lane stays closed.
- **ODR-03:** the custody-harm margin is 0.
- **ODR-04:** no model calls in compiled execution, plus a bounded strategic lane.
- **ODR-05:** an autonomy ladder that starts at L0.
- **ODR-06:** the law verifier is a licensed attorney in the wedge state, engaged before M1 exits.
- **ODR-07:** internal use only through M4.
- **ODR-08:** see the correction below.
- **ODR-09:** the base schedule scenario.
- **ODR-10:** a human `RestoreReconciled` act may settle an effect that can no longer be queried.
- **ODR-11:** Ontario §53(2) stays an open reading until BD-017.

## Task graph: plan → beads (2026-11-29)

The bead table in §41 was converted into a `br` graph. Each bead is self-contained: an implementing agent should not
need to open the plan.

**Delivered capability**

- `tools/beads_build.py` and `tools/beads_apply.py` (resumable import) produced 417 issues:
  - a program epic and five milestone epics (M0–M4);
  - 324 plan beads (BD-001…BD-324);
  - a shared end-to-end harness;
  - 86 work-package × milestone end-to-end beads.

  Each plan bead carries the verbatim definitions of the gates, refusal codes and invariants it names, plus an
  acceptance checklist covering unit tests and JSONL-logged e2e scripts.
- `tools/beads_enrich.py` added plan text to 50 thin beads. The `bv` duplicate check returned 20 suggestions, all
  false positives from shared boilerplate.
- M0 polishing: round 1 touched all 96 M0 beads and added 15 edges. Round 2 changed 3 beads, which is the
  steady-state signal.
- M1–M4 polishing (2026-11-29 evening):
  - `tools/beads_ac_baseline.py` first added baseline unit and e2e items to 244 beads, which the polishers then
    replaced with named cases.
  - M1 round 1 covered 131 beads and added 8 edges. Round 2 settled nine open points and corrected the
    "Real closed" probe from 308 to 325 in 40 generated e2e beads.
  - M2 (132 beads, 6 edges) and M3+M4 (52 beads, 24 edges) had round 1 run concurrently.
  - The M2–M4 round 2 changed 14 of 184 beads, which is the steady-state signal.
- New checks: `tools/beads_audit.py` reports milestone-order, epic and checklist gaps.
  `tools/beads_refcheck.py` checks every cited refusal code, name and exit against the Appendix I catalogue
  (0 findings).

**Closed workstreams**

- Import verified: spec and `br` agree (417 issues, 1,423 imported edges), and there are 0 cycles.
- Polish logs are in [`planning/beads_build/`][bb] (`polish_r1_m0a.md`, `polish_r1_m0b.md`, `polish_r2_m0.md`).

## Fixes and corrections

- **ODR-08 (licence rider), 2026-11-29.** The first ruling treated the suite's licence rider as needing the owner's
  written permission before agents could build or test suite code. It added a guard (G-RIDER), a permission registry
  (`licence_permissions.toml`), refusal 521 and a slower one-person build schedule. All of that was wrong: the owner
  wrote and licenses the suite. Now:
  - ODR-08 is closed with no permission needed, and OPEN-LIC-1a and OPEN-GYM-7 are closed;
  - the guard, the registry and code 521 are withdrawn (521 is a spare);
  - BD-001 is closed, and its 4 edges are removed;
  - the gate text is gone from all 417 beads, and from the bead generator and the polish instructions.
- **Duplicate gate ID (r3):** the §31.11 gate was renamed GATE-CONFORMAL-01, so GATE-CAL-01 has one definition.
- **Assembler safety (r4):** an integrator's `assemble.py --help` ran a full assembly over the plan, which is
  harmless because the file is generated. `assemble.py` now rejects unknown flags (exit 2).
- **WP-01 register (ODR-08 correction):** a rewrap merged the `Depends on:` and `Beads:` lines, and the DAG parser
  lost the package's beads. The line structure was restored and `p7_dag` reports 0 errors again.

## Notes for agents

- **Never edit [`COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`][plan] directly.** Edit a part in
  [`planning/plan_parts/`][parts], then run `python3 -I planning/plan_parts/tools/assemble.py`. Finish with
  `--check --fresh`.
- **Do not re-run `beads_apply.py`** against an existing `.beads/`. It would create duplicates and lose the polish.
  Change beads with `br update` and `br dep` only.
- Start with [`planning/STATE.md`][state] for what was done and when. Then read plan §0.3a for the owner rulings and
  §39 for the milestone exit criteria.
- The SQLite bead database is local. After cloning, run `br sync --import-only`.

[state]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/STATE.md
[snapshots]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/plan_parts/snapshots
[reviews]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews
[rulings]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/plan_parts/LEAD_RULINGS.md
[issues]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/.beads/issues.jsonl
[dr]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/deep-research-results-chatgpt.md
[dp]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/deep_research_prompt.md
[research]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/research
[morcase]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/MOR_CASE.md
[morclaims]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/MOR_CLAIMS.jsonl
[morreport]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md
[mor]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/.mor
[brenner]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/brenner
[iw]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/idea_wizard/IDEA_WIZARD_30_5_15.md
[spine]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/PLAN_SPINE.md
[parts]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/plan_parts
[plan]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md
[r0]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/plan_parts/snapshots/r0
[r1]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/plan_parts/snapshots/r1
[r2]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/plan_parts/snapshots/r2
[r4]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/plan_parts/snapshots/r4
[r4final]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/plan_parts/snapshots/PLAN_r4_final.md
[r1cod]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R1_cod.md
[r1agy]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R1_agy.md
[r1sub]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R1_sub.md
[r2agy]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R2_agy.md
[r3]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R3_external.md
[r3lead]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R3_dispositions_lead.md
[r4a]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R4_sub_A.md
[r4b]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R4_sub_B.md
[r4c]: https://github.com/Dicklesworthstone/franken_deathcare/blob/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/reviews/R4_sub_C.md
[bb]: https://github.com/Dicklesworthstone/franken_deathcare/tree/6d265e874ae6cb9887b3a5ab7384ababaaa70987/planning/beads_build
