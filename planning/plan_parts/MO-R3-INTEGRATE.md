# Marching order: integrate the external review (round 3) into the plan parts

Root `/Users/jemanuel/projects/franken_deathcare`. Planning only; no code exists.

The owner sent an external whole-plan review and directed that **all** of it be reflected in the plan, in place:
`planning/reviews/R3_external.md` (82 proposals R01–R11, D01–D29, M01–M25, S01–S17; suite opportunities A–E; an
expanded capability roadmap 1–8; proposed replacement requirements A–J; twelve decisive demonstrations; a primary
source register). Its intent: preserve the project's full ambition, fix foundational semantics, inference, care-fund
law and valuation, and integration contracts, and add eight capability tracks.

## Read first (binding)

1. `planning/plan_parts/LEAD_RULINGS.md` — especially **L9** (this round), L8 (edit parts not the assembled file;
   one canonical definition per type in its owning section; no part-file names like "P3A" in body text; no bead
   renumbering) and L6 (integrator rules).
2. `planning/PLAN_SPINE.md` (conventions; R3 amends §S7 where L9 says so).
3. Your proposals in `planning/reviews/R3_external.md` — read each assigned proposal's full section (diagnosis,
   revision, rationale, acceptance criteria), plus the replacement requirements and demonstrations listed for you.
   The review's plan references (section numbers, line numbers, IDs) point at an earlier assembly of
   `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`; find the passage in your part with `rg -n`.
4. Also apply the round-2 items addressed to your sections under `FOR OTHER PARTS` in
   `planning/reviews/R2_dispositions_A.md` and `R2_dispositions_B.md`, if not already present.

## Assignments

| Integrator | Files (edit only these) | R3 items | Requirements · tracks · demonstrations |
|---|---|---|---|
| I1 | `P2.md` (§7–§12), `P4.md` (§26–§28) | R07; M01–M04, M08–M17, M19–M25 (M18's protocol where §12 owns the ledger); S03, S16; the §7–§12/§26–§28 side of R05, R06 | Req. A, C, H (§12 side), I, J; T-A (all), T-B engine (§26); demos: rare-loss zero-mean null, near-perfect ranks wrong top choice, high interaction between mechanisms |
| I2 | `P3A.md` (§13–§16) | R02, R03, R04 (§14 side), R05, R06; D09, D13, D14 (§16 side), D15, D21, D22, D23, D28; S04 (§13 side), S14 (§13 side) | Req. B; T-B (§13 ignorance map side), T-C (§16 side), T-D (§16 side), T-G (§15 side); demos: two authorized urns two recipients, power failure + road closure + surge, unknown fact with valuable measurement |
| I3 | `P3B.md` (§17–§20) | D01–D08, D10, D11, D12, D18, D19, D20, D24, D25, D26, D27, D29; M05, M06 | Req. D; T-C (§17), T-E (all), T-F (§19 side); demos: damaged sold cemetery space, Texas elected total-return draw, preneed maturity with residual |
| I4 | `P3C.md` (§21–§25), `P5A.md` (§29–§31, §33) | D14 (§22 side), D16, D17; M07; S01, S02, S03 (§29 side), S08, S09, S10, S11, S12, S13, S15, S17; R11 (substrate side); suite A, C, D, E attachments | Req. E, F, H (§29 side); T-D (§21, §31), T-F (§25), T-G (§29), T-H (all); demos: accounting 100 corrected to 80 after lost reply, same values changed physics axis, restore before committed external effect |
| I5 | `P5B.md` (§32, App. E, F) | R04 (§32 side), R02 (data side); S04 (§32 entity resolution), S05, S06, S07, S14 (§32 routing lane); M19, M20 (data-release side); suite B attachment | Req. G; T-B (§32 evidence acquisition side), T-H (data-contract side) |

Part 0/I, Part VI, Part VII and the appendices (A–D, G–L) are updated afterwards by the lead's cross-cutting pass:
put anything they need (new gates, decide records, OPEN items, beads, milestones, Appendix D formula fixes, App. L
sources) under `FOR OTHER PARTS` in your disposition file.

## How to integrate

- For each item: read R3's section; check the current part text; then apply it fully, adapting names and placement
  to the plan's conventions (section template, labels FACT/DESIGN/HYPOTHESIS/TARGET/OPEN/[U], refusal blocks of
  spine §S10, crate homes of §S9/§30, ≤ 12 main crates through M1). R3 says where it narrowed a finding after
  checking existing safeguards; do not duplicate existing mechanisms — repair their composition as R3 asks.
- Where R3 gives a formula, worked number or counterexample, recompute it with `python3 -I` before writing it.
- External facts: cite `(R3-<id>; App. L)` with the URL R3 gives; law enters as an edition row awaiting a non-author
  verifier (L9). Never invent a citation or URL.
- New IDs in your sections' families, each register row's meaning ending with `(R3-<id>)`. Update your parts'
  PART-REGISTERS blocks (new IDs; `ALIAS old → new` when you rename).
- Keep lines ≤ 118 columns; no process history ("the review said…") in body prose; decisions, types, gates.
- Refusal rows changed → run `python3 -I planning/plan_parts/tools/phij_refresh.py` from the root at the end (only
  one integrator should need it; it is safe to re-run).
- Write `planning/reviews/R3_dispositions_<I-id>.md`: `item | applied / adapted / already present | how | where`,
  then `FOR OTHER PARTS`. "Rejected" is not available this round (owner directive); if an item truly cannot apply
  as written, adapt it and explain.
- Finish with `python3 -I planning/plan_parts/tools/assemble.py --check` from the root (do not write the assembled
  file). Never delete any file; no cargo; edit nothing outside your files, your disposition file and (I4/I5 only)
  `planning/plan_parts/tools/` if a checker needs a fix. Other integrators edit other files concurrently.
- Work section by section and save as you go, so progress survives an interruption.
