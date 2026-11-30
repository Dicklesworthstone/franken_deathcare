# FrankenDeathcare planning — operator state (for recovery after compaction)

Last updated: 2026-11-28T19:20Z (operator: lead Claude Code session efeb6a55)

## Goal
Write /Users/jemanuel/projects/franken_deathcare/COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md using
/planning-workflow, /idea-wizard, /modes-of-reasoning-project-analysis, /brennerbot-with-ntm, modelled on
franken_mining's plan and the newer sibling procedure (forestry 2026-11-27/28, chemistry 2026-11-27).
Scope (owner): US + Canada deathcare — funeral homes, cemeteries, crematories and their assets (equipment, hearses,
fleet, land) — as a bottom-up simulation, digital twin and agent gym for managing whole deathcare companies (SCI-scale)
end to end; built on asupersync, the franken suite, FrankenSim + matdb; free public data lane.

## Safety rules in force (from ~/AGENTS.md, ~/projects/AGENTS.md)
No deletion of any file (even ones we created) without the owner's explicit command; no destructive git; signal only
processes we started; never restart/repair Agent Mail (use ntm-inbox); never touch cass data; scratch on $BUILD_SSD or the
session scratchpad; no cargo builds (host load ~70-130 on 36 cores); sibling repos are read-only.

## Done
- Phase 1 study: planning/research/R1 (template + gym digest), R3 (FrankenSim/matdb), R4 (FA + deathcare pack),
  R5 (asupersync + suite), R6 (+ R6_public_data_catalog.csv, 143 rows), R7 (SCI/peers/equipment/failures), R8 (methods/SOTA).
  (No R2: mining-subsystem → deathcare map is folded into R1 §5.1 and the Brenner passes.)
- Side finding: deep_research_prompt.md here is byte-identical to franken_waste_management's (md5 8f1a119b…); the original
  deathcare brief is missing. Only deep-research-results-chatgpt.md is deathcare. Report to owner; plan OPEN item.
- Skills loaded 2026-11-28T19:1xZ.

## Procedure (mirrors forestry)
1. MOR_CASE.md at project root (E### IDs). Header E001–E009 by lead; Parts A (model projects, E010–E099),
   B (substrate, E100–E199), C (domain + data, E200–E399) by 3 read-only subagents into planning/mor_case_parts/.
   RUN_ID = 20261128T192000Z ; run dir .mor/run-20261128T192000Z/
2. Brenner: workspace planning/brenner (bootstrap-session.sh), NTM squad (franken_deathcare--brenner) + subagent panes,
   coordination ntm-inbox. Passes B1..B7 -> planning/brenner/analyses/. Cross-exam X*, ADJ, distillations.
3. Idea wizard 30->5->15 -> planning/idea_wizard/IDEA_WIZARD_30_5_15.md (subagent).
4. MOR operator passes -> .mor/run-*/raw, MOR_CLAIMS.jsonl, audits, report at root.
5. planning/PLAN_SPINE.md -> plan parts (planning/plan_parts/) -> assembled COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md
6. Review rounds (cod pane / fresh subagents) -> integrate. Beads conversion only if time allows (plan Part VII carries
   WP/BD tables either way).

## Status log
- 19:20Z writing MOR_CASE header; dispatching Part A/B/C builders.

### 2026-11-28 ~15:45 local (status log)
- Brenner passes B1–B7 DONE: B1–B5 on NTM panes (cc_1, cc_2, cc_3, cod_1, agy_1), B6/B7 as fresh subagents (sub_6, sub_7). Files in planning/brenner/analyses/B*.md (65–83 KB each). Beads filed with prefix bb-.
- Idea wizard DONE: planning/idea_wizard/IDEA_WIZARD_30_5_15.md (1,318 lines; IW-01…IW-15).
- MOR generation passes DONE (.mor/run-20261128T192000Z/raw/): P00-BASELINE (32 claims), P01-FQ-value-thesis (17; scratch model p01_fq_levers.py), P02-GT-gym-exploits (13), P03-EL-reserved-acts (19, 39 act classes).
- Phase 5 cross-exam: MO at planning/brenner/intake/MO-X-cross-exam.md. Wave 1 X1–X5 DONE (X1 cod_1→B3, X2 agy_1→B1, X3 cc_1→B4, X4 cc_3→B5, X5 cc_2→B6). Wave 2 dispatched ~15:42: X6 cod_1→B7, X7 agy_1→B2.
- MOR normalizer subagent running → MOR_CLAIMS.jsonl + .mor/run-*/audit_batches.md.
- Build host load ~470 (15:40); no builds.
- Next: ADJ_lead adjudication of X1–X7; distillations by_cc/by_cod/by_agy + disagreement_register + meta_synthesis; MOR audits → report; PLAN_SPINE.md; plan parts.

### 2026-11-28 ~23:30 local (status log)
- ADJ_lead (ADJ-1…14), distillations (by_cc/by_cod/by_agy, disagreement register D1–D11, meta-synthesis) DONE.
- MOR DONE: 128 audited claims; report at root; final snapshot in .mor/run-20261128T192000Z/final/; validator
  `--phase final` 0 errors, 0 warnings.
- PLAN_SPINE.md v0.1 + plan parts DONE (planning/plan_parts/): P01_lead, P2, P3A, P3B, P3C, P4, P5A, P5B, P6_lead,
  P7_lead, PA_appendices_ABCDG, PA_appendices_HIJ. Pre-review copies in plan_parts/snapshots/r0/.
- Review round 1 DONE: reviews/R1_{cod,agy,sub}.md (22 + 22 + 37 changes); LEAD_RULINGS.md (L1–L7) resolved the
  RECONCILE tables; per-part integration + two cross-part passes recorded in reviews/R1_dispositions_*.md and
  reviews/R1_crosspart_{A,B}.md; Part VI/VII and appendices regenerated (96 gates, 24 decide, 44 kills, 136 OPEN;
  217 beads, DAG 0 cycles; 312 refusal codes, 0 collisions; 28 reserved-act rows; 54 aliases).
- Spine §S7.1/§S7.5/§S10 corrected per L3/L7 (snapshot of the pre-fix spine in plan_parts/snapshots/r0/).
- ASSEMBLED: COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md via `python3 -I planning/plan_parts/tools/assemble.py`
  (13,538 lines, 1.07 MB; adds Contents and Appendix K; strips section registers; checks numbering 0–41, no
  duplicate H2, no working-note phrases, 0 non-table lines > 118). Re-run after any part edit.
- Review round 2 dispatched to agy_1 (pane 4) on the whole document → reviews/R2_agy.md.
- Capacity: Claude panes 0–2 and cod_1 are out of weekly quota; subagents hit account limits three times (resumed by
  SendMessage each time). Stray file left by a subagent: plan_parts/PA_appendices_ABCDG.md.bak2 (not deleted; owner's
  call).

### 2026-11-29 ~12:15 local (status log)
- Review round 2 DONE: reviews/R2_agy.md (22 changes) integrated; reviews/R2_dispositions_{A,B}.md.
- Review round 3 DONE (owner-directed external review, reviews/R3_external.md: 82 proposals R01–R11, D01–D29,
  M01–M25, S01–S17; suite A–E; capability tracks 1–8; requirements A–J; 12 demonstrations). Rulings: L9 in
  plan_parts/LEAD_RULINGS.md; marching orders plan_parts/MO-R3-INTEGRATE.md and MO-R3-CROSSPART.md. Pre-round
  parts in plan_parts/snapshots/r2/. Dispositions: reviews/R3_dispositions_I{1..5}.md, R3_crosspart_X{1,2,3}.md,
  R3_dispositions_lead.md. All 82 items cited in the plan (`R3-<id>`); 0 rejected (owner directive).
- New: Appendix L (plan_parts/PA_appendix_L.md; 53 source rows, 54 R3 URLs; tools/appL_sources.py), §5.3 tracks
  T-A…T-H, §36.6 opportunity register, GATE-DEMO-01…12, tools/p7_schedule.py. assemble.py now appends App. L.
- Counts: 147 gates, 29 decide, 46 kills, 178 OPEN; 304 beads (DAG 0 cycles, 88 forward-ref warnings);
  361 refusal codes (0 collisions, 0 undeclared); 41 reserved-act rows; 276 ADRs; 61 aliases.
- ASSEMBLED: 20,411 lines, 1.77 MB; all assemble checks clean; p6_coverage 0, p6_gate_arith 159/0, p7_idcheck 0,
  appendix_ids 0, phij fresh.
- Capacity: subagents hit the weekly limit twice this round (resumed by SendMessage).

### 2026-11-29 ~14:30 local (status log)
- Owner delegated all decisions: rulings ODR-01…ODR-11 in §0.3a (ODR-08, the rider permission, stays the owner's).
- Review round 4 DONE (Gemini/Codex out of quota; three fresh Claude reviewers): reviews/R4_sub_{A,B,C}.md
  (27 STRUCTURAL, 50 MARGINAL; all "ready for beads after STRUCTURAL fixes"); integrated by J1–J3
  (reviews/R4_dispositions_J{1,2,3}.md). Plan final: 20,791 lines; 324 plan beads, DAG 0 cycles; all checkers clean
  on `assemble.py --check --fresh`. Snapshot: plan_parts/snapshots/r4/ and snapshots/PLAN_r4_final.md.
- Beads: tools/beads_build.py → planning/beads_build/spec.json (417 issues: program epic, 5 milestone epics,
  324 plan beads, e2e harness, 86 WP×milestone e2e beads; 1,423 edges); tools/beads_apply.py imported into br
  (.beads/, prefix fdc). Polishing per planning/beads_build/MO-POLISH.md.
- Beads in br: 417 issues, 1,440 edges, 0 cycles; 6 ready roots. Scripted polish: duplicate check (20 bv
  suggestions, all shared-boilerplate false positives), enrichment of 50 thin beads (tools/beads_enrich.py). Agent
  polish (Sonnet, token-frugal): M0 r1 (96 beads, 15 edges) and r2 (3 changes) → M0 at steady state. M1–M4 are
  polished just-in-time before their milestone (note on each epic). Gemini/Codex cross-model round still pending
  (quota).
- 2026-11-29 ~17:00 CORRECTION (owner): the owner wrote and owns asupersync and the franken suite, so the licence
  rider needs no permission or signature. ODR-08 rewritten (closed); OPEN-LIC-1a and OPEN-GYM-7 closed; G-RIDER,
  `licence_permissions.toml` (App. H.10) and refusal 521 withdrawn (521 is a SUB-SAFE spare); the operator-only
  schedule scenario is retired. Beads: BD-001 closed; its 4 edges removed; rider gate text removed from all 417
  beads. All plan checkers clean on `assemble.py --check --fresh`.
- 2026-11-29: private GitHub repo https://github.com/Dicklesworthstone/franken_deathcare (import commit 6d265e8);
  README.md, .gitignore, CHANGELOG.md added. planning/brenner/.git (empty bootstrap repo, no commits) renamed to
  .git.brenner-bootstrap so its files are tracked; nothing deleted.
- 2026-11-29 evening: beads polished for all milestones. M1 r1 (131 beads, 8 edges) + r2 (settlements; Real-closed
  probe 308 -> 325 fixed in 40 e2e beads); M2 r1 (132 beads, 6 edges), M3+M4 r1 (52 beads, 24 edges), M2-M4 r2: 14 of
  184 changed -> steady state. New tools: tools/beads_audit.py (graph audit), tools/beads_ac_baseline.py (baseline
  test items, 244 beads), tools/beads_refcheck.py (refusal code/name/exit vs App. I catalogue: 0 findings).
