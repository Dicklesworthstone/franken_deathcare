# Marching order: review round 4 (steady-state check)

Read-only review. Do NOT edit any file except your output file.

Input: `/Users/jemanuel/projects/franken_deathcare/COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md` (≈ 20,400 lines;
read ALL of it, in chunks). It was just revised in place from an 82-proposal external review (round 3); the
section-level dispositions are in `planning/reviews/R3_*.md` if you need to see what changed. The owner delegated
open questions; the rulings are §0.3a (ODR-01…ODR-11) and are binding.

Task (the plan-review prompt): carefully review this entire plan and come up with your best revisions in terms of
better architecture, new features, changed features, etc. to make it better, more robust/reliable, more
performant, more compelling/useful. For each proposed change give your detailed analysis and rationale and a
git-diff style change against the plan text.

Because this is round 4, also:

1. **Classify every change** `STRUCTURAL` (changes a type, contract, gate, milestone, crate boundary or decision)
   or `MARGINAL` (wording, a missing cross-reference, a stale number, a local clarification).
2. **Hunt integration defects first**: a type, ID, refusal code, gate, verb or format defined twice or with two
   meanings; a citation to a section, ID or bead that does not say what is claimed; arithmetic that does not
   reproduce (recompute it); a gate whose milestone, effect class or owner disagrees between §35, §39, §41 and its
   defining section; a bead (§41) whose dependencies or acceptance test cannot work as written; anything a fresh
   implementing agent could not act on from the plan alone.
3. Do not re-propose what round 3 already decided (L9's "existing decisions retained"); do not propose weakening
   any hard ethics rule (reserved acts unrepresentable, consumer bytes only from the kernel, no per-family price
   discrimination, no grief targeting).
4. End with a **steady-state verdict**: counts of STRUCTURAL and MARGINAL changes, and whether the plan is ready to
   be converted to beads (yes / yes after the listed STRUCTURAL fixes / no).

Write the review to `/Users/jemanuel/projects/franken_deathcare/planning/reviews/R4_agy.md` (numbered changes
R4-01…; each with classification, location, analysis, diff). When finished, print exactly:
`REVIEW R4-agy DONE planning/reviews/R4_agy.md`
