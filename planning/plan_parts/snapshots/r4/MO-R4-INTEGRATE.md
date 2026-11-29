# Marching order: integrate review round 4

Root `/Users/jemanuel/projects/franken_deathcare`. Planning only; no code exists. Round 4 was a steady-state review
by three fresh reviewers: `planning/reviews/R4_sub_A.md` (§0–§12, §26–§28), `R4_sub_B.md` (§13–§25),
`R4_sub_C.md` (§29–§41, appendices). All three say: ready for beads after their STRUCTURAL fixes. Integrate every
change (STRUCTURAL and MARGINAL) in place. "Rejected" is available only where a change is factually wrong after you
check it; say why.

Binding: `planning/plan_parts/LEAD_RULINGS.md` (L6, L8, L9), `planning/PLAN_SPINE.md`, the owner-delegated rulings
§0.3a (ODR-01…ODR-11, in `P01_lead.md`). Edit the parts in `planning/plan_parts/`, never the assembled plan.

| Agent | Files (edit only these) | Apply |
|---|---|---|
| J1 | `P01_lead.md`, `P2.md`, `P4.md`, `planning/PLAN_SPINE.md` | every change whose location is in Part 0/I, §7–§12, §26–§28 or the spine, from all three reviews |
| J2 | `P3A.md`, `P3B.md`, `P3C.md` | every change whose location is in §13–§25, from all three reviews |
| J3 | `P5A.md`, `P5B.md`, `P6_lead.md`, `P7_lead.md`, `PA_appendices_ABCDG.md`, `PA_appendices_HIJ.md`, `PA_appendix_L.md`, `planning/plan_parts/tools/` | every change in §29–§41, Appendices and tools from all three reviews, **plus the §35/§39/§41 side of every change in the other two agents' sections** (gate effect classes, milestones, new gates, new beads and edges) |

Rules:

- **Beads (J3 only).** All new beads are appended by J3 at the end of their milestone block with the next free
  numbers from BD-305, one numbering across the three reviews (the reviewers each proposed their own BD-305…;
  renumber them and map every citation). Never renumber existing beads (L8). Split the five beads R4C flags as too
  coarse (BD-058, BD-105, BD-113, BD-183, BD-184) by appending sub-beads that take over named parts, narrowing the
  original's title and acceptance test; keep edges valid. Each new bead names its acceptance test and work package.
  `python3 -I planning/plan_parts/tools/p7_dag.py` → 0 cycles; `p7_idcheck.py` → 0 unknown.
- **Gate classes.** Where a review says a gate is `blk` but its failure has a pre-named fallback (R4B-02, -05,
  -07, -22), change the class in the defining section (J1/J2) and in §35/§39 (J3) to the same value; J3 adds the
  §34.3 rule and the id-check the review proposes.
- **IDs and types.** One canonical definition per type in its owning section (L8). New IDs end their register row
  with `(R4-<id>)`. Keep PART-REGISTERS blocks current.
- Recompute every number with `python3 -I` before writing it. Lines ≤ 118 columns; no process history in body
  prose; no part-file names in body text. Save as you go (section by section).
- Write `planning/reviews/R4_dispositions_<J-id>.md`: `change | applied / adapted / rejected (why) | where`.
- Finish (each agent): `python3 -I planning/plan_parts/tools/assemble.py --check` (no CHECK line). J3 also runs
  `refusal_catalog.py --checks`, `phij_refresh.py`, `p7_dag.py`, `p7_idcheck.py`, `p6_gate_arith.py`,
  `appendix_ids.py`, `alias_map.py`, and regenerates §41.8's numbers. Never delete files; no cargo.
