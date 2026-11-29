# Marching order: Phase 5 cross-examination (X1–X7)

Session `RS-20261128-how-should-frankendeathcare-be`. Workspace
`/Users/jemanuel/projects/franken_deathcare/planning/brenner`. Coordination: ntm-inbox (no Agent Mail; never repair
it). Operators: † Theory-Kill, ✂ Exclusion-Test, ⊘ Level-Split, ⊞ Scale-Check. You are the **attacker** of another
author's pass. The adjudicator is the lead operator, who re-checks decisive premises.

| Pane | Wave | Attacks (author family) | Output |
|---|---|---|---|
| cod_1 | 1 | `analyses/B3_gym.md` (Claude) | `analyses/X1_cod1_on_B3.md` |
| agy_1 | 1 | `analyses/B1_substrate_frankensim_fa.md` (Claude) | `analyses/X2_agy1_on_B1.md` |
| cc_1 | 1 | `analyses/B4_decisions_markets_value.md` (Codex) | `analyses/X3_cc1_on_B4.md` |
| cc_3 | 1 | `analyses/B5_wedge_data_premortem.md` (Gemini) | `analyses/X4_cc3_on_B5.md` |
| cc_2 | 1 | `analyses/B6_obligations_law_ethics.md` (Claude subagent; same-family exception, fresh context) | `analyses/X5_cc2_on_B6.md` |
| cod_1 | 2 | `analyses/B7_agency_assurance_surface.md` (Claude) | `analyses/X6_cod1_on_B7.md` |
| agy_1 | 2 | `analyses/B2_world_twin_demand.md` (Claude) | `analyses/X7_agy1_on_B2.md` |

## Procedure

1. Read the target pass end to end, plus `intake/question_of_record.md` and
   `/Users/jemanuel/projects/franken_deathcare/MOR_CASE.md`. Read the other B passes (`analyses/B*.md`, at least their
   sections 0 and 8) enough to check consistency, but attack only your target.
2. **Locator audit.** Sample at least 12 of the target's FACT claims, favouring load-bearing ones. Open each cited
   `path:line`, E### row, command, probe script or URL and record VERIFIED / WRONG (with what the source says) /
   UNVERIFIABLE. Re-run any cheap command or probe script the target reports (probe scripts live in
   `deliverables/scripts/`; run Python with `python3 -I`). Never accept a number you have not reproduced or traced.
3. **Attack every SURVIVE verdict and every recommended design element.** Fire its falsifier with evidence, find a
   counter-example in code, data, law or a sibling plan, or show a hidden assumption that, if false, reverses it. A
   failed attack is a valid result: say so plainly.
4. **Check the KILL verdicts.** Was anything killed on weak grounds that deserves resurrection?
5. **Check integration against the other passes.** Known seams to test (add others you find):
   - **Trust entities vs FA's 256-entity cap:** B1 says FS-3 fits only under a master-trust topology (216 entities vs
     668 with a care trust per cemetery); B6 says one perpetual-care trust per cemetery, never pooled, ≈619 entities,
     so 4 regional US books plus 1 Canadian book. Which is right in law (are perpetual-care trusts per cemetery by
     statute?) and which in FA?
   - **Human gates:** B3's sealed human-gate service with approver personas in the critical path vs B7's HumanActs
     minted only inside `fdcare-authd` and "hold-only" agent authority — the same object or two? Who owns latency?
   - **Where the value is:** B3 finds operations-tier closed-loop value ≈0.1–1.0% of cluster revenue and most company
     value terminal; B1 finds physics-sensitive cost 0.28–0.47% of FS-1 revenue; B4 claims the near-term opportunity is
     coordination over crews, coolers, retorts and transport (+$53k / −$73.5k / −$94.5k under stresses). Does the plan
     have a defensible value thesis, and at which tier?
   - **Wedge geography and size:** B5's `Analog-TX-Cluster-01` (5 homes, 2 cemeteries, ~1,600 cases/yr, Texas law) vs
     the FS-1 brief (8–15 homes; FL or TX) vs B6's verified jurisdictions (FL, TX, CA, NY, ON; Florida refunds
     Indeterminate after ch. 2026-50) vs B3's sealed metro-cluster worlds and its cluster-count arithmetic.
   - **National twin timing:** B2's registry graph (~210k sites, ~300k origins, K-nearest drive times, demand cube) vs
     B5's downgrade of the national graph to a tabular skeleton plus vintage snapshotter in M0 (continental OSRM as a
     sinkhole).
   - **Score vs books:** B3's S = Σ d(t)·cash + d(H)·[M_runoff + M_going − L] vs B6's rule that accounting statements
     are never part of the score (policy-invariance gate) vs B1's compiled accounting projection folded in Sim.
   - **Prefix and names:** B1 `fdcare-` (crates, binaries, pack ids, `FDCARE-REF-nnn`); other passes and the idea wizard
     use `fdc-` placeholders; R3 used `fdeath-` for matdb packs.
   - **Reserved-act list:** compare B6's L2 class list, B7's HumanActs list and B3's gated acts (≈19,000 a year in FS-1)
     for omissions or contradictions.
6. **Disposition table**, one row per target hypothesis or design element: ID | target verdict | your disposition
   (UPHOLD / DOWNGRADE / KILL / AMEND / RESURRECT) | decisive evidence | what the plan should do. Then list
   **decisive premises the adjudicator must check**, at most 8, each phrased as one cheap check.
7. Update the beads you dispositioned (from this workspace directory): append to the description with
   `br update <id> --description="<old description, real newlines>
cross_exam: X<n> <disposition> <one line>"`. On lock errors wait 20 s and retry twice; if still failing, record
   dispositions only in your file.

## Rules

- All sibling repos and FrankenSim are read-only. Write only your X file and bead updates. Never delete any file.
  Do not run cargo builds (the build host is heavily loaded). Do not use Agent Mail.
- No filler or praise. Target 15–35 KB. Invented citations are a hard failure; mark anything unverified **[U]**.
- When done, print exactly: `PASS X<n> DONE analyses/<file>`.
