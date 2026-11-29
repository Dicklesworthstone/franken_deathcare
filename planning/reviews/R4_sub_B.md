# Review round 4 — reviewer B (Part III, §13–§25)

Scope: Part III of `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md` (§13 atlas … §25 accounting; plan-of-record
lines 2087–8021), read in full, with every cross-reference, ID, refusal code, gate and formula checked by `rg`
against the whole document (Appendices D, H, I, J, K, L in particular) and every questioned number recomputed with
`python3 -I`. Change ids R4B-01…; each is classified STRUCTURAL or MARGINAL.

Line numbers cite the plan of record as it stood at review time (11:55). Note: the plan parts were edited after
that assembly (12:19; §0.3a ODR-01…ODR-11 and four OPEN rows). A scratch re-assembly differs from the plan of
record in 50 diff lines only; within Part III the only change is §24.9's OPEN-OWNER-LAW-1 row (line 7497). Lines
after 167 shift by +19 in the re-assembled file. The plan of record must be regenerated before beads are cut
(R4B-01).

## Findings

### §13 Atlas

#### R4B-01 — MARGINAL — the plan of record is older than its parts (process; blocks bead cutting)

**Location.** Whole document; §0.5 ("edit the parts, never the assembled file"); §24.9 line 7497.

**Analysis.** `planning/plan_parts/P01_lead.md`, `P3C.md`, `P4.md` and `P6_lead.md` were edited at 12:19, after the
11:55 assembly. The marching order cites §0.3a (ODR-01…ODR-11) as binding, but the plan of record has no §0.3a and
`rg ODR-` finds nothing in it. A scratch re-assembly (`assemble.py` with `OUT` pointed at scratch) differs by 50 diff
lines: §0.3a, OPEN-OWNER-LAW-1 (§24.9: "Who is the independent verifier? · M0" becomes "Engage … (ODR-06) · M1"),
OPEN-GYM-11, OPEN-AUTH-1 and four §38 rows. A bead cutter reading the plan of record would still see
OPEN-OWNER-LAW-1 due at M0 and three owner questions open that the owner has closed. `assemble.py --check` passes on
the parts, so nothing catches a stale assembly.

**Change.** Regenerate before beads are cut, and make staleness a check:

```diff
--- §0.5 Change control
-  and their disposition tables are kept in `planning/reviews/`. The plan is generated from its parts by
-  `planning/plan_parts/tools/assemble.py`; edit the parts, never the assembled file.
+  and their disposition tables are kept in `planning/reviews/`. The plan is generated from its parts by
+  `planning/plan_parts/tools/assemble.py`; edit the parts, never the assembled file. `assemble.py --check` also
+  fails when the assembled file differs from a fresh assembly of the parts, and the bead cut (§41) starts from a
+  `--check`-clean plan.
```

#### R4B-02 — STRUCTURAL — GATE-ATLAS-01's pass rule, per-type sample and "fails twice" cannot be implemented as written

**Location.** §13.8 GATE-ATLAS-01 and KILL-ATLAS-2 (lines 2459–2470, 2509); §32.9 GATE-TWIN-01 (12051–12061);
§35.5 row and notes (13270, 13286); §36 (13545, 13619); §39 (14602); App. D.19 (16652); BD-179, BD-199.

**Analysis.** Three defects a BD-199 implementer hits at once.

1. *Two pass rules.* §13.8 and §32.9 pass on the 60 `SameAs::Site` labels per state and say the relation-type
   reading **selects** ("it does not fail the run", 12061). §35.5's row says the pass rule is "≥ 57/60 **per
   relation type**"; §39 says "per state". The same gate has two pass predicates.
2. *The per-type sample is not 60 per type.* "A second 60-label sample per state covers `SameAs::LegalEntity` and
   `OperatesAt`" — one sample over two types, so each type gets ~30 labels and "a type below 57/60" is undefined.
   The D.19 odds are for n = 60 only. Recomputed (`python3 -I`, exact binomial): with 30 labels a "≥ 29/30" reading
   passes a 97% type at 0.773 and a 95% type at 0.554; "≥ 28/30" passes them at 0.940 and 0.812 — neither is the
   57/60 rule's 0.894 / 0.647.
3. *"Fails twice" has no second attempt.* GATE-TWIN-01 (run 1) **blocks** M2 (§35 `blk`), so reaching M3 means run 1
   passed; KILL-ATLAS-2 therefore needs two GATE-ATLAS-01 failures, but GATE-ATLAS-01 is defined as a single "run 2"
   and nothing says whether a retry re-labels, whether the matcher may change between attempts, or how long the
   retry window is. Re-scoring a tuned matcher on the same 60 labels is the textbook overfit.

Recomputed odds for the proposed rule (joint over CT, CO, NY; two attempts on fresh labels): 0.991 / 0.715 / 0.271
/ 0.003 for one attempt and 1.000 / 0.919 / 0.469 / 0.005 for "passes on either of two" at p = 0.99 / 0.97 / 0.95 /
0.90. A 95% resolver still fails more often than not; the gate keeps its teeth.

**Change.**

```diff
--- §13.8 GATE-ATLAS-01
-  all three states pass with probability 0.991 / 0.715 / 0.271 / 0.003 (the cube, states independent; DERIVATION,
-  `python3 -I` exact Binomial(60, p) tail). The same protocol runs twice: GATE-TWIN-01 (M2, §32.9) on the registry
-  graph that gates routing in the ingest closure, and this gate on the full graph. The 60 are `SameAs::Site`
-  proposals, the records that merge nodes; organization identity and relations (`SameAs::LegalEntity`, `OperatesAt`)
-  get a second 60-label sample per state, and precision is published per relation type with its exact binomial
-  interval (R3-S04). A relation type below 57/60 keeps its fuzzy matches as unmerged Assertions (KILL-ATLAS-2's rule,
-  per type).
+  all three states pass with probability 0.991 / 0.715 / 0.271 / 0.003 (the cube, states independent; DERIVATION,
+  `python3 -I` exact Binomial(60, p) tail). The same protocol runs twice: GATE-TWIN-01 (M2, §32.9) on the registry
+  graph that gates routing in the ingest closure, and this gate on the full graph. **Pass/fail reads the 60
+  `SameAs::Site` labels per state only**, the records that merge nodes. `SameAs::LegalEntity` and `OperatesAt` each
+  get their own 60-label sample per state (180 labels a state, 540 a run); each type's precision is published with
+  its exact binomial interval, and a type below 57/60 in any state keeps its fuzzy matches as unmerged Assertions
+  (selection, never failure; R3-S04). **Attempts.** The matcher and its thresholds are frozen and hashed before
+  labels are drawn; a failed attempt may be retried once at M3 on a fresh, disjoint label draw against a newly
+  frozen matcher, never on the labels already seen. Two failed attempts fire KILL-ATLAS-2; passing on either of two
+  has probability 1.000 / 0.919 / 0.469 / 0.005 at p = 0.99 / 0.97 / 0.95 / 0.90 (DERIVATION, `python3 -I`).
--- §35.5 row
-| GATE-ATLAS-01 | §13.8 | B | sel | Run 2, full graph: ≥ 57/60 per relation type in CT, CO, NY; cross-border | notes |
+| GATE-ATLAS-01 | §13.8 | B | sel | Run 2, full graph: ≥ 57/60 `SameAs::Site` per state in CT, CO, NY (≤ 2 frozen attempts); per-type selects; cross-border | notes |
--- §32.9 GATE-TWIN-01
-  would pass it at `0.901` but pass a 95% resolver at `0.551`. The 60 are `SameAs::Site` proposals; a second
-  60-label sample per state covers `SameAs::LegalEntity` and `OperatesAt`, with precision and its exact binomial
-  interval published per relation type (R3-S04, as in `GATE-ATLAS-01`).
+  would pass it at `0.901` but pass a 95% resolver at `0.551`. The 60 are `SameAs::Site` proposals; `SameAs::LegalEntity`
+  and `OperatesAt` each get their own 60-label sample per state, with precision and its exact binomial interval
+  published per relation type (R3-S04, as in `GATE-ATLAS-01`).
--- App. D.19
-  closure; GATE-ATLAS-01 (M3) is run 2, on the full graph. Two GATE-ATLAS-01 failures fire KILL-ATLAS-2
-  (deterministic-cascade matching only).
+  closure; GATE-ATLAS-01 (M3) is run 2, on the full graph, with at most two frozen-matcher attempts on disjoint
+  label draws; two failed attempts fire KILL-ATLAS-2 (deterministic-cascade matching only). P(pass within two) =
+  1 − (1 − P_joint)² = 1.000 / 0.919 / 0.469 / 0.005.
```
§39's row (14602) and BD-199's acceptance text take the same wording.

#### R4B-03 — MARGINAL — GATE-DEMO-11 (d) promotes a 90%-accurate observation to `known`

**Location.** §13.8 GATE-DEMO-11 clause (d) (2500–2502); App. D.26.

**Analysis.** The toy's numbers are right (recomputed: E[A] = 96, EVPI = 21.5, posteriors 0.9/0.1, choices 60.8 / 95,
EVSI = 17.1, post-acquisition regret 77.9 − 73.5 = 4.4, 17.1/3 = 5.7). But the residual regret of 4.4 exists only
because the log is 90% accurate; clause (d) then says the attribute becomes `known`. Under §7 `known` is exact, so
an implementer who writes the imported value as `known` gets a re-run regret of 0, not 4.4, and the gate's own
arithmetic fails. The imported value is `estimated` with the observation model's error. Separately, "5.7 per
acquisition dollar" divides $k **a year** by a one-time $k: say so.

**Change.**

```diff
-  admits it, the attribute is `known` with provenance and, over 1,000 sealed draws, mean regret falls from 21.5 to 4.4
-  ($k a year) within Monte Carlo error, 5.7 per acquisition dollar; (e) a variant where the log cannot change the
+  admits it, the attribute is `estimated` with provenance and the observation model's 10% error (posterior 0.9 /
+  0.1; `known` only for an exact observation model) and, over 1,000 sealed draws, mean regret falls from 21.5 to 4.4
+  ($k a year) within Monte Carlo error: 5.7 ($k a year of EVSI per one-time $k of acquisition cost); (e) a variant
+  where the log cannot change the
```

#### R4B-04 — MARGINAL — INV-ATLAS-1 lists four non-numeric states; §7 has seven

**Location.** §13.5 INV-ATLAS-1 (2372); §7 knowledge states (604–607).

**Analysis.** §7 renders a number only in `known` and `estimated`; INV-ATLAS-1 names `unknown`, `not_observable`,
`conflicted`, `indeterminate` and so omits `stale`, `redacted` and `not_applicable`. GATE-ATLAS-00's fuzz is written
from INV-ATLAS-1, so a stale vintage or a suppressed cell could print a number and the gate would pass.

**Change.**

```diff
-- **INV-ATLAS-1 (G-RENDER).** An attribute in state `unknown`, `not_observable`, `conflicted` or `indeterminate`
-  renders the state, never a number, in every surface (CLI, MCP, export, brief). Fuzzed over 10,000 random renders
+- **INV-ATLAS-1 (G-RENDER).** An attribute in any state other than `known` or `estimated` (§7: `unknown`,
+  `conflicted`, `stale`, `not_observable`, `redacted`, `indeterminate`, `not_applicable`) renders the state, never a
+  number, in every surface (CLI, MCP, export, brief); `estimated` renders only as an interval. Fuzzed over 10,000 random renders
```

### §14 Demand

#### R4B-05 — STRUCTURAL — GATE-SPAWN-01 is registered `blk` but owns a pre-named fallback route (KILL-SPAWN-1)

**Location.** §14.8 GATE-SPAWN-01 and KILL-SPAWN-1 (2900–2908, 2943); §35 row (13035); §36.3 (13547); §39 M1
gates (14344) and "Kills armed at M1" (14402); BD-085.

**Analysis.** §34.3 defines **Blocks** as "the milestone's machinery stops until the gate passes" and **Selects** as
"the result routes to a named alternative that already exists in the plan". GATE-SPAWN-01 is printed `blk` (M1),
yet KILL-SPAWN-1 — armed at M1 — names exactly such an alternative: "if GATE-SPAWN-01 fails twice, focal worlds
calibrate their own arrivals from footprint priors and the national field ships as a separate descriptive
product". Read as `blk`, M1 can never exit once the kill fires (the gate never passes and the kill does not
waive it); read as a kill, the gate is a selector. A fresh agent cutting BD-085 cannot tell which. Two further
gaps: "fails twice" has no attempt protocol (as in R4B-02), and the fallback route has no realism check at all,
so after the kill the gym would run on focal worlds that nothing compares with E374's bands.

**Change.** Make it a selector with a bounded retry and keep the realism bands on the fallback route:

```diff
--- §14.8
-- **GATE-SPAWN-01 (M1, blocks machinery; realism; R3-R02).** For `Ordinary` FS-1 worlds, posterior-predictive checks
+- **GATE-SPAWN-01 (M1, selects the arrival source via KILL-SPAWN-1; realism; R3-R02).** For `Ordinary` FS-1 worlds,
+  posterior-predictive checks
 …
   that (X7). A world outside the envelope runs as `Stressed { kind }` against its own declared benchmark
-  (ADR-DEMAND-10).
+  (ADR-DEMAND-10). At most two attempts, the second after a registered change to the field or `spawn` (a new
+  field digest; 740 on a stale one). A pass couples the national field to the gym; two failures select
+  KILL-SPAWN-1's route, whose footprint-prior worlds face the same mean band and skew check before any gym run
+  reads them (a failure there is `FailedMachinery` and blocks M1).
 …
-- **KILL-SPAWN-1.** If GATE-SPAWN-01 fails twice, focal worlds calibrate their own arrivals from footprint priors and
-  the national field ships as a separate descriptive product, uncoupled from the gym.
+- **KILL-SPAWN-1.** If GATE-SPAWN-01 fails both attempts, focal worlds calibrate their own arrivals from footprint
+  priors (checked against the same bands) and the national field ships as a separate descriptive product,
+  uncoupled from the gym.
--- §35 row
-| GATE-SPAWN-01 | §14.8 | R | blk | Ordinary worlds: cases/home/yr in [150, 300]; stressed worlds labelled | notes |
+| GATE-SPAWN-01 | §14.8 | R | sel | Ordinary worlds: cases/home/yr in [150, 300]; ≤ 2 attempts; else KILL-SPAWN-1 worlds, same bands | notes |
```

R4B-22 lists the other Part III gates whose effect class and kill disagree in the same way.

#### R4B-06 — MARGINAL — §14 local corrections (refusal code, bead acceptance, arm wording, a unit)

**Location.** §14.5 INV-DEMAND-1 (2813); BD-236 (15244); ADR-DEMAND-11 (2715–2718) and §14 lead (2547); ADR-DEMAND-01
(2620–2621).

**Analysis.** (a) INV-DEMAND-1 says a mixed-basis aggregate "refuses under §8–§9's units/support block (100–109)"
without a code; App. I has 101 `BasisMismatch`, the one an implementer needs. (b) BD-236's done-when says
"GATE-SPAWN-02: three fixtures"; the gate has five, (a)–(e), and fixture (e) is the 741 mislabel test the bead names.
(c) ADR-DEMAND-11 says "only the forecast information changes across four arms", but arm (iv) holds the baseline
forecast and changes the *policy*; the `ValueArm` comment ("one input varies per arm") is right, the prose is not.
(d) ADR-DEMAND-01's "BG support would be 219 B cells" is cell-draws: 39.2 M cells × 64 draws × 87.3 = 219 B, and
219 × 10⁹ × 4 B = 816 GiB (recomputed: 39.2 × 10⁶ × 64 × 4 ÷ 2³⁰ = 9.346 GiB; 816 ÷ 9.346 = 87.3).

**Change.**

```diff
-- **INV-DEMAND-1.** Residence and occurrence counts never sum or difference; a mixed-basis aggregate refuses under
-  §8–§9's units/support block (100–109).
+- **INV-DEMAND-1.** Residence and occurrence counts never sum or difference; a mixed-basis aggregate refuses 101
+  `BasisMismatch` (§8.6).
--- BD-236
-| BD-236 | Spawn fixtures; `demand spawn --stress` | BD-085 | GATE-SPAWN-02: three fixtures; 741 |
+| BD-236 | Spawn fixtures; `demand spawn --stress` | BD-085 | GATE-SPAWN-02: fixtures (a)–(e); 741 |
--- ADR-DEMAND-11
-  ADR-DET-02), action set, resource budget and controller class, only the forecast information changes across
-  four arms: (i) a baseline forecast (BL-D0 or BL-D-RW); (ii) the proposed forecast; (iii) perfect information
-  (the sealed arrivals; an upper bound); (iv) the baseline forecast under an improved decision policy. The assay
+  ADR-DET-02), action set and resource budget, exactly one input changes per arm against arm (i): (i) a baseline
+  forecast (BL-D0 or BL-D-RW); (ii) the proposed forecast; (iii) perfect information (the sealed arrivals; an
+  upper bound); (iv) the baseline forecast under an improved decision policy (the policy, not the forecast,
+  changes). The assay
--- ADR-DEMAND-01
-  at county support is 9.34 GiB at W = 64 draws (f32); BG support would be 219 B cells, 816 GiB, 87× (`b2_fermi.py`).
+  at county support is 9.34 GiB at W = 64 draws (f32); BG support would be 219 B cell-draws (3.42 B cells × 64),
+  816 GiB, 87× (`b2_fermi.py`).
```

Checked and reproduced (no change): the wedge scale (31.05 cases/week; 4-week SD 11.1; +20% = 2.2 SD; variance
shares 2.7 / 7.2 / 23.7%; SD cuts 0.13 / 0.35 / 1.16%), the Poisson CVs, KA-DC-50 (SSE 15 vs 13; rack on night 4),
KA-DC-51 (OLS gives (4, 7, −3); nonnegative least squares (5.5, 5.5, 0)), DECIDE-DEMAND-01's Φ(0.5√n_eff − 1.96)
powers (0.40 / 0.58 / 0.69 / 0.78), the FS-3 26.45 GiB, TX mean 629.9.

### §15 Custody

#### R4B-07 — STRUCTURAL — KILL-CUST-1 does not say whether the Sev-0 halt survives it

**Location.** §15.8 GATE-CUSTODY-01 (3551–3558) and KILL-CUST-1 (3611–3614); §36.3 (13528); §39 M1 (14347, 14402).

**Analysis.** GATE-CUSTODY-01 is an exit gate: "any single miss is a Sev-0 halt: the milestone stops until the
mechanism is root-caused and a regression plant is added". KILL-CUST-1 fires on "a Sev-0 miss in the same mechanism
class after two root-cause cycles" and makes the act class *human-scheduled in Sim*. But plants are caught (or
missed) by the kernel's **checker**, not by whoever schedules: moving scheduling to a human does not make the
checker catch a token swap it missed. The text leaves two readings — (a) the kill lets M1 exit with the coverage
gap "published in the gate record" (a `PassedWithCapabilityDisabled` outcome on a custody gate), or (b) the halt
stands and the kill only adds a restriction. Reading (a) would weaken a hard custody rule; reading (b) can leave M1
halted with no route, because KILL-DC-WEDGE fires only when failures touch ≥ 2 requirement classes. A BD-093/§39
implementer has to guess, and the gate-record outcome enum (§34.3) cannot be filled in.

**Change.** Pin reading (b), which keeps the rule at full strength, and give the stuck case an owner route:

```diff
-- **KILL-CUST-1.** If GATE-CUSTODY-01 records a Sev-0 miss in the same mechanism class after two root-cause cycles,
-  agents lose scheduling authority over that act class in Sim: the act becomes human-scheduled, and the checker's
-  coverage gap is published in the gate record. KILL-DC-WEDGE (§5) fires only when failures touch ≥ 2 requirement
-  classes (X4 A-13).
+- **KILL-CUST-1.** If GATE-CUSTODY-01 records a Sev-0 miss in the same mechanism class after two root-cause cycles,
+  agents lose scheduling authority over that act class in Sim: the act becomes human-scheduled, and the checker's
+  coverage gap is published in the gate record. The kill **adds** this restriction; it never lifts the Sev-0 halt.
+  GATE-CUSTODY-01 still passes only when the checker catches every plant, so the gate record stays
+  `FailedMachinery` and M1 stays held until it does. A class still missing after the kill is an owner decision
+  (OPEN-CUST-13; fail-closed: M1 held). KILL-DC-WEDGE (§5) fires only when failures touch ≥ 2 requirement
+  classes (X4 A-13).
--- §15.9 (new row)
+| OPEN-CUST-13 | A mechanism class the checker still misses after KILL-CUST-1 | owner · M1 | M1 held; act class human-scheduled |
```
§36.3's KILL-CUST-1 row adds "halt stands". §38 takes the new row.

#### R4B-08 — MARGINAL — §15 per-unit wording, a stale OPEN and an unnamed code

**Location.** §15.5 INV-CUST-2 (3386); ADR-CUST-06 (3091) and §15.9 "Held elsewhere" (3632–3633); §15.5 G-IRREV
(3428–3429).

**Analysis.** (a) INV-CUST-2 ends "the **case** becomes `CustodyUnknown` (127)"; since ADR-CUST-09 `CustodyState` is per
physical remains unit, and one case can hold units in different hands (two urns). (b) ADR-CUST-06 and §15.9 still
treat the custody margin as open (OPEN-GYM-11, "the owner's normative call", "M1; default 0"); in the current parts
ODR-03 closes it at 0 (Dominance or paired UB ≤ 0), and §26/§38 cite that ruling. (c) G-IRREV says a stale digest
"refuses (exit 6, §27's conflict family)" without a code; the code is 342 (`packet changed after the human acted on
it`, AUTH-STALE, exit 6; §27.17).

**Change.**

```diff
-  `UnilateralLeg` discrepancy opens (126) and the case becomes `CustodyUnknown` (127).
+  `UnilateralLeg` discrepancy opens (126) and the unit becomes `CustodyUnknown` (127); its case's other units keep
+  their own states.
--- ADR-CUST-06
-  non-monetary margin, default 0; the margin is the owner's normative call (C092 VERIFIED; OPEN-GYM-11). Safety
+  non-monetary margin of 0 (ODR-03, closing OPEN-GYM-11; C092 VERIFIED). Safety
--- §15.9
-licensing is OPEN-WORK-1 (§22; licensed funeral director only); the custody non-inferiority margin is OPEN-GYM-11
-(§26, M1; default 0).
+licensing is OPEN-WORK-1 (§22; licensed funeral director only); the custody non-inferiority margin is 0 (ODR-03;
+OPEN-GYM-11 closed).
--- G-IRREV
-- **G-IRREV.** INV-CUST-4 evaluated on the exact state digest named in the release packet; a stale digest refuses
-  (exit 6, §27's conflict family).
+- **G-IRREV.** INV-CUST-4 evaluated on the exact state digest named in the release packet; a stale digest refuses
+  342 (exit 6, AUTH-STALE, §27.17).
```

Checked and reproduced (no change): 80–150 provider-years × 1.5–4.0 × 10⁻⁴ = 0.012–0.060; the 80,279
provider-years (one-sided α 0.05, power 0.8, 2.5 → 1.25 × 10⁻⁴: 80,279.4); 1 − 0.05^(1/n) = 4.87% (60), 9.50% (30),
1.49% (200); 0.99¹⁰⁰ = 0.366; 2,898 × 6.6 = 19,127; 13,840 + 3 × 1,600 = 18,640; GATE-DEMO-01's lineage (U_b and U_0
consumed, 753/750/751) agrees in §15.8, §35.6 and §39.

### §16 Operations

#### R4B-09 — MARGINAL — three §16 acceptance tests name no exact code or estimand

**Location.** §16.11 mutants 4 and 12 (4037–4038) with GATE-OPS-02 (4081); INV-OPS-2 and INV-OPS-8 (3988–3989,
3997–3998); KA-DC-52 in §16.5 (3864–3869), §35 notes (13099–13101), App. D (16455–16458), GATE-OPS-09 (4102–4103).

**Analysis.** (a) GATE-OPS-02 passes iff "all 12 mutants of §16.11 are refused with the stated code", but mutants 4
("a callback authorizing a different action") and 12 ("authority revised after freeze") are only "authority
refusals in 300–349". BD-095 cannot write an exact assertion. §27.17's table has the matching rows: 341 (act kind
or subject not the row's) and 342 (packet changed after the human acted on it). (b) INV-OPS-2 and INV-OPS-8 say a
stale snapshot "exits 6 (§28)" through "the common conflict path" with no code; §11.4's STALE sub-family has it:
231 `StaleBasis` (§12.5). (c) KA-DC-52's four numbers mix two estimands. Recomputed (`python3 -I`): occupancy
ρ = 0.5545 × 2/24 = 0.04621; P(a removal sees ≥ 1 first call) = 1 − e^(−ρ) = 4.516%; expected first calls arriving
during removals = 202.4 × ρ = 9.353 a year — but removals that see one are 202.4 × 4.516% = 9.14 a year. With 8 more
contacts a day: P = 50.98% and 144.29 contacts a year, while removals that see one are 103.2 a year. §35's note says
"4.52% of removals meet a first call (9.35 a year)", which is arithmetically 9.14. A DES checked "within Monte
Carlo error" must know which estimand each number is.

**Change.**

```diff
--- §16.11
-126 (§15). Mutants 4 and 12 (a callback authorizing a different action; authority revised after freeze) are
-authority refusals in 300–349 (§27). 160–199 are left to §17–§23. Sub-family OPS-COORD (770–789) exits 3; 773–789
+126 (§15). Mutant 4 (a callback authorizing a different action) refuses 341 and mutant 12 (authority revised
+after freeze) refuses 342 (§27.17). 160–199 are left to §17–§23. Sub-family OPS-COORD (770–789) exits 3; 773–789
--- INV-OPS-2
-- **INV-OPS-2.** Every plan is computed on a named snapshot version; a stale version refuses through the common
-  conflict path (exit 6, §28).
+- **INV-OPS-2.** Every plan is computed on a named snapshot version; a stale version refuses 231 `StaleBasis`
+  (exit 6, §12.5).
--- INV-OPS-8
-  all, as one operation through §12's sequencer: a stale version exits 6 (§28) and a conflict refuses 150 with
+  all, as one operation through §12's sequencer: a stale version refuses 231 (exit 6) and a conflict refuses 150 with
--- §16.5 KA-DC-52
-  0.5545 × 2/24 = 4.6%, yet a first call arrives during a given removal with probability 1 − e^(−0.0462) = 4.52%,
-  so about 9.35 first calls a year meet an absent staffer. With 8 other contacts a day (ASSUMED: price inquiries,
-  follow-ups, retries, institutional calls), a contact arrives during a removal with probability 50.98% and about
-  144.3 contacts a year meet it.
+  0.5545 × 2/24 = 4.6%, yet a given removal sees at least one first call with probability 1 − e^(−0.0462) = 4.52%,
+  and 202.4 × 0.0462 = 9.35 first calls a year arrive while the staffer is out. With 8 other contacts a day
+  (ASSUMED: price inquiries, follow-ups, retries, institutional calls), a removal sees at least one contact with
+  probability 50.98%, and 144.3 contacts a year arrive during a removal.
--- §35 notes, GATE-OPS-09
-  4.6% of the day, yet 1 − e^(−0.0462) = 4.52% of removals meet a first call (9.35 a year), and with 8 other
-  contacts a day 50.98% meet some contact (144.3 a year).
+  4.6% of the day, yet 1 − e^(−0.0462) = 4.52% of removals meet a first call, 9.35 first calls a year arrive
+  during one, and with 8 other contacts a day 50.98% of removals meet some contact (144.3 contacts a year).
```

Checked and reproduced (no change): the B4 fixture ($12.93M; 64%; $314,500; 62.5% of 2,080; $2.7355M = 21.16%; 0.833
and 205/275 = 0.745); the Erlang-A table (16.43/12.50, 4.22/2.86, 25.07/17.43, 11.44/7.20 at 6-min handle, 1-min
patience); wedge sizing (16/22/27/33 slots; 7.9/24.9/39.4/49.9% at 12; 32 slots block 1.06% at 5 d); KA-DC-30
(3.75%, 0.71%, 0.83%); GATE-OPS-01's 0.465% / 14.32% and minima 31/45; the formaldehyde TWAs (0.090, 0.465, 0.910,
0.111) and §35's (0.075, 0.45, 0.09375, 0.675, 0.7875); overflow $9.5k and $52.0–61.5k at the $205 delta; KA-DC-31;
the 26-state AH list. GATE-OPS-02 / KILL-OPS-1 is the same effect-class conflict as R4B-05 (listed in R4B-22).

### §17 Pricing and the speech kernel

#### R4B-10 — STRUCTURAL — the sealed price kinds cannot be built as specified without breaking §30.5's edge law

**Location.** §17.4 header and types (4319–4387), "Sealed values" (4416–4423), `fdcare-world::service` block
(4391–4414); §30.5 dependency law (10817–10821); GATE-PRICE-01 compile-fail list (4570–4572); GATE-LAYER-01;
BD-102, BD-103, BD-148, BD-268, BD-269.

**Analysis.** §17.4 declares `fdcare-world::utter` "pure, Cx-free; no edge to another fdcare-world module", and §30.5
makes that a lint (`xtask check-layers` reads `use` paths; GATE-LAYER-01): `utter` may use S0, `fdcare-claim`,
`fdcare-law`, `authz` and `effects`, "never another world module". Yet:

1. `Slot::ServicePlan(ServicePlanView)` names a type declared in `fdcare-world::service` ("private; minted only by
   `service::view()`"). `utter`'s own enum therefore imports `service`: the layer lint fails on day one.
2. `ContractedPriceRef` and `SettlementAmountRef` are declared inside the `utter` block with private fields, but
   their "only constructors" are `contract_price()` in `fdcare-world::contract` and the settlement kernel in
   `fdcare-world::settle`. In Rust a struct with private fields can be built only inside its defining module, so
   sibling modules cannot construct them. The implementer must either move the types out (an `utter → contract`
   edge, the lint fails again) or add a crate-visible minting function, after which **any** `fdcare-world` module —
   `ops`, `decide`, a gym adapter — can mint a contracted price or a settlement amount, and GATE-PRICE-01's
   "no price kind constructs another" compile-fail test cannot be written against a real seal.

This is the consumer-bytes kernel, an ethics-critical boundary (ADR-PRICE-02; KILL-PRICE-1), so the seal must be
mechanically enforced, not a convention.

**Change.** Keep every consumer-slot type in `utter` (no outgoing edge), give each sealed kind one minting function
in `utter::seal`, and enforce its call sites with a lint the gate tests:

```diff
--- §17.4, "Sealed values"
-  `price()`, §19's `contract_price()` and settlement kernel, the performed `PublishConsumerDoc` record (for a
-  document or a catalogue entry), `itemize()`, `service::view()` and `render()`. `contract_price()` lives in
-  `fdcare-world::contract` and the settlement kernel in `fdcare-world::settle`; both call into `utter`, which keeps
-  no outgoing edge.
+  `price()`, §19's `contract_price()` and settlement kernel, the performed `PublishConsumerDoc` record (for a
+  document or a catalogue entry), `itemize()`, `service::view()` and `render()`. All of these types, including
+  `ServicePlanView`, are declared in `utter`, so `utter` keeps no outgoing edge. The three kinds minted outside it
+  are built through `pub(crate)` functions in `utter::seal` (`contracted`, `settlement`, `service_plan`), and
+  `xtask check-seals` admits each function's call sites only in its owning module — `fdcare-world::contract`,
+  `::settle` and `::service` respectively (registry `registries/seals.toml`; GATE-LAYER-01 runs it).
--- §17.4, service block
-pub struct ServicePlanView { spec: ServiceSpecId, schedule: Vec<PlanLine>, changed: Vec<ElementChange>,
-    family_next: Vec<TemplateEnumId> }   // private; minted only by service::view(); renders as Slot::ServicePlan
+// ServicePlanView is declared in utter (above) and filled only by service::view() through utter::seal::service_plan
--- GATE-PRICE-01
-  or bare `Claim<Money>` constructs a `PriceRef`, `PublishedDocRef` or `ConsumerDelivery`, and no price kind
-  constructs another (`PriceRef` ↔ `ContractedPriceRef` ↔ `SettlementAmountRef`). Runtime probes: an unpublished
+  or bare `Claim<Money>` constructs a `PriceRef`, `PublishedDocRef` or `ConsumerDelivery`, and no price kind
+  constructs another (`PriceRef` ↔ `ContractedPriceRef` ↔ `SettlementAmountRef`); a planted call to
+  `utter::seal::contracted` from `fdcare-world::ops` fails `xtask check-seals`, and `xtask check-layers` finds
+  no `use` from `utter` into another world module. Runtime probes: an unpublished
```
§30.5 adds one sentence: "`utter`'s sealed kinds are minted by sibling modules only through `utter::seal`, whose call
sites `xtask check-seals` restricts."

### §18 Cemeteries

#### R4B-11 — STRUCTURAL — interment and disinterment bind the case, but their acts' SubjectSpec is `Unit`

**Location.** §18.4 `SpaceEvent::{Inter, Entomb, Inurn, Disinter}` (4846–4852); §18.5 INV-SPACE-10 (4927–4930);
GATE-SPACE-01 "Custody binding" (5025–5026); against §15.4 (3303–3305: "rows acting on physical remains take
`Unit`"), ADR-CUST-09, INV-CUST-4 and App. J rows 6 (`DispositionReleased{kind}`, subject `Unit`) and 8
(`Disinterment`, subject `Unit`).

**Analysis.** Since R3-D09, custody, clocks, release and stage-2 identity bind **physical remains units**; the
reserved-act registry types `DispositionReleased{burial|entombment|inurnment}` and `Disinterment` with a `Unit`
subject, and GATE-DEMO-01 (d) validates every act subject as `Unit` against its `SubjectSpec` (INV-ID-5). §18 was
half-migrated: `Inter`/`Entomb`/`Inurn` carry `unit: RemainsUnitId`, but INV-SPACE-10 still says "the release act's
subject is the event's **case**, and `stage2` equals the stage-2 tag digest §15 recorded for that **case**", and
`Disinter` carries only `decedent: TenantDecedentKey`. Implemented literally, the §18 binding check either rejects
every lawful interment (the performed release has a `Unit` subject, not a case) or forces the release row to
accept a case and so fails `SubjectSpec` validation (341). A disinterment that names a decedent, not a unit, cannot
re-enter custody per unit (INV-CUST-1) and cannot tell which of a decedent's units (two urns in one niche, a
casket and a retained part) left the space. GATE-SPACE-01's "20 planted interments whose case or stage-2 digest
differs" inherits the same error.

**Change.**

```diff
--- §18.4
-    Disinter { space: SpaceId, decedent: TenantDecedentKey, act: PerformedActRef /* Disinterment */ },
+    Disinter { space: SpaceId, units: NonEmpty<(RemainsUnitId, OccupancySlot)>,
+               act: PerformedActRef /* Disinterment; subject Unit, one act per unit */ },
--- §18.5 INV-SPACE-10
-- **INV-SPACE-10 (custody binding).** `Inter`, `Entomb` and `Inurn` commit together with §15's `Interred { space }`
-  transition: the release act's subject is the event's case, and `stage2` equals the stage-2 tag digest §15
-  recorded for that case. A mismatch refuses 121. A later disagreement between the space and custody registers
-  opens `WrongPlaceBurial`, never an edit.
+- **INV-SPACE-10 (custody binding).** `Inter`, `Entomb` and `Inurn` commit together with §15's `Interred { space }`
+  transition for the event's `unit`: the release act's subject is that `Unit` (App. J row 6), the unit belongs to
+  the event's case, and `stage2` equals the stage-2 tag digest §15 recorded for that unit. A mismatch refuses 121.
+  `Disinter` names each unit it removes and moves each back into custody by its own performed act (App. J row 8).
+  A later disagreement between the space and custody registers opens `WrongPlaceBurial`, never an edit.
--- GATE-SPACE-01, custody binding
-  - Custody binding: no `Sell` compiles without a `PerformedActRef` execution, and 20 planted interments whose case
-    or stage-2 digest differs from §15's refuse 121 every time.
+  - Custody binding: no `Sell` compiles without a `PerformedActRef` execution; 20 planted interments whose unit,
+    unit-to-case link or stage-2 digest differs from §15's refuse 121 every time; a release act whose subject is a
+    case refuses 341; a disinterment of one of two urns in a niche leaves the other `Interred`.
```

Checked and reproduced (no change): FS-2 lives 20.4 / 10.2 / 6.8 and 145 / 72.5 / 48.3 years; 61 / 122 / 244 phantoms;
the flood fixture (100 = 93 + 2 + 5; 58/26/9; 40 rights; 5 remedies); GATE-SPACE-02 0.960 / 0.540 / 0.058; 0/20 ⇒
13.9% and 0/299 ⇒ 1.00%; KA-DC-62 $300,000; estate B $500,000 + $107,264 roof cycle = $607,264 (discrete Gordon with
r = 1.02/1.06, first roof at year 15, every 40 years).

### §19 Preneed

#### R4B-12 — MARGINAL — KAT-DC-43 prices the Ontario retention at day 30, but the fail-closed default elects at day 31

**Location.** §19.1 "ON dated legs" (5192–5196); §19.8 GATE-PRENEED-01 KAT-DC-43 (5609–5611); §19.9 OPEN-PN-9 and its
default (5693, 5700); App. D (16430–16434); §19.4 `RetentionLeg` comment ("e.g. ON day 30").

**Analysis.** §19.1 and App. D compute KAT-DC-43 with the retention elected "on or after day 30" and a PV cost of
350·(1 − 1.06^(−30/365)) = $1.67. GATE-PRENEED-01's own fixture and OPEN-PN-9's fail-closed default say the opposite
boundary: "day 30 refunds in full under the fail-closed reading", "allows retention from day 31". An engine built to
the default can first elect on day 31, so the pinned KAT ($1.67 at 30 days) and the engine's output ($1.73 at 31
days; recomputed `python3 -I`: 350·(1 − 1.06^(−31/365)) = 1.7278) disagree, and a KAT "pinned before code" fails for
a reason that is not a bug. The `RetentionLeg` example ("e.g. ON day 30") repeats the statutory reading.

**Change.** State both boundaries and pin the KAT to the default the engine runs:

```diff
--- §19.1
-  restricted holding and $1,000 of selling compensation paid, so operating cash is −$1,000 (−0.100 per $1, not
-  −0.065); the $350 retention reaches operating cash only on a lawful election on or after day 30, giving −$650
-  (−0.065, the table's figure); the deposit leg runs on its own 35-day clock. At ρ = 6% the 30-day delay costs
-  $1.67 of PV on the $350; the liquidity gap ($1,000 at day 0 against $650 later) is the material effect.
+  restricted holding and $1,000 of selling compensation paid, so operating cash is −$1,000 (−0.100 per $1, not
+  −0.065); the $350 retention reaches operating cash only on a lawful election, giving −$650 (−0.065, the table's
+  figure); the deposit leg runs on its own 35-day clock. The statute permits the election on or after day 30; the
+  engine runs OPEN-PN-9's fail-closed default, first election on day 31, so at ρ = 6% the delay costs
+  350·(1 − 1.06^(−31/365)) = $1.73 of PV ($1.67 at day 30 once a verified row admits it); the liquidity gap
+  ($1,000 at day 0 against $650 later) is the material effect.
--- §19.4
-pub struct RetentionLeg { eligible_from: LegalClock /* e.g. ON day 30 */, elected: Option<DcInstant>,
+pub struct RetentionLeg { eligible_from: LegalClock /* e.g. ON: day 31 by OPEN-PN-9's default; day 30 if verified */,
+    elected: Option<DcInstant>,
```
App. D's KAT-DC-43 line takes the same two figures.

Checked and reproduced (no change): SCI 2025 production 816.9 + 339.7 + 41.5 = 1,198.1 and 221,886 contracts; GA
292.1/816.9 = 35.8%; backlog 8.28 + 8.73 = 17.01 (48.7% trust); the KAT-DC-29 sign table (retained − k in all
fifteen cells); wedge 221,886/1,485 = 149.4 a home, 1,195 and 2,241; trust share by count 25.8%; KAT-DC-32 (K = 12/0.03
= $400, gap $100, liability $300); GATE-DEMO-04's conservation (9,200 + 600 = 8,600 + 1,200; C-2 $8,700 = $8,000 +
$700 `Held`) and INV-PN-14 on it.

#### R4B-13 — STRUCTURAL — GATE-PRENEED-01 cannot be closed by §41's beads

**Location.** §19.8 GATE-PRENEED-01 (5603–5639); §41.5 BD-151 (15283), BD-278 (15344), BD-279 (15345); §41.1
("Done when names the acceptance test: a gate record …"); §41.8's DAG record.

**Analysis.** BD-151's Done-when is "GATE-PRENEED-01; KA-DC-6, KA-DC-25, KAT-DC-34", which by §41.1 is the gate
record. GATE-PRENEED-01's pass rule includes KAT-DC-42 (surplus routes) and KAT-DC-43 (ON dated legs), but the only
beads that name them are BD-278 (KAT-DC-42) and BD-279 (KAT-DC-43), and both depend on BD-151. BD-151 therefore cannot
close until its own descendants close. `p7_dag.py` reports E4 = 0 because it checks dependency edges, not acceptance
evidence, so it cannot see this cycle. No bead names several other clauses of the same gate:

| GATE-PRENEED-01 clause (§19.8) | Bead that names it |
|---|---|
| KAT-DC-08/09/34, KAT-DC-01…07/10/11/16/22/27/28 | BD-046, BD-079, BD-080, BD-111 (covered) |
| KA-DC-6, KA-DC-25, GATE-GYM-MARK-01 | BD-151, BD-123, BD-252 (BD-252 is not an ancestor of BD-151) |
| KAT-DC-42; KAT-DC-43 | BD-278; BD-279 (descendants of BD-151) |
| PX-DC-41 → 141; product admissibility (R3-D06, 177); parties (R3-D10); policies (R3-D20) | **none** |
| KAT-DC-40 (SOA/LIMRA, 203); PX-DC-12, PX-DC-21, PX-DC-23; cohort-NPV property test | **none** |

The KAT-DC-40 clause applies only "once the SOA/LIMRA spreadsheet is admitted (OPEN-PN-12)". OPEN-PN-12 is the gym
lead's item, due at M2, and the gate gives no outcome if it is still open when M2 exits. Because the gate is `blk`,
that leaves M2 undecidable.

**Change.** Narrow BD-151's acceptance, add the missing beads, and give the conditional clause a defined outcome:

```diff
--- §41.5
-| BD-151 | Cohort engine; survivor witness | BD-080, BD-123, BD-148 | GATE-PRENEED-01; KA-DC-6, KA-DC-25, KAT-DC-34 |
+| BD-151 | Cohort engine; survivor witness | BD-080, BD-123, BD-148 | KA-DC-6, KA-DC-25, KAT-DC-34; `proptest:cohort-npv` |
-| BD-279 | Preneed maturity with residual | BD-278 | GATE-DEMO-04: $700 `Held`; KAT-DC-43 |
+| BD-279 | Preneed maturity with residual | BD-278, BD-305 | GATE-DEMO-04: $700 `Held`; ON day-29 variant |
+| BD-305 | ON dated legs, admissibility, parties, carrier policies | BD-151 | KAT-DC-43; 177 on a modern ON non-guaranteed
+|        |   proposal; R3-D10 and R3-D20 fixtures; PX-DC-41 refuses 141 |
+| BD-306 | Lapse prior: admission and transport | BD-151 | KAT-DC-40 if OPEN-PN-12 admits; else `audit:lapse-prior-open` |
+| BD-307 | GATE-PRENEED-01 record | BD-151, BD-252, BD-278, BD-305, BD-306 | GATE-PRENEED-01; PX-DC-12, -21, -23 defeated |
--- §19.8 GATE-PRENEED-01, KAT-DC-40 bullet (append)
+    If OPEN-PN-12 has not admitted the study when M2 exits, the clause records `NotApplicable{OPEN-PN-12}`, the gate
+    is decided on its other clauses, and lapse stays a family axis (OPEN-GYM-3).
--- §41.8 (add a check; re-run and restate the counts: 307 beads, M2 97)
+| E10 a bead whose Done-when is a whole gate record lacks, among its ancestors, a bead naming one of that gate's clauses | 0 |
```
(The BD-305 row is wrapped here only to fit; in the table it is one row.)

#### R4B-14 — STRUCTURAL — two M1 `blk` gates include clauses that need M2 capabilities

**Location.** §20.8 GATE-TRUST-01, "Statements and scope" (6133–6136); §19.8 GATE-OBL-01, R3-D24 fixtures
(5592–5597); §32 FMT table (11758: FMT-IMPORT-1 ships with `fdcare-ingest::snapshot` at M2); GATE-DATA-04 (12071,
M2, `dis`); GATE-ACCT-CORR-01 (7948, M2); §41 BD-264 (M2), BD-281 (M2).

**Analysis.** GATE-TRUST-01 (M1, `blk`) requires "one retrieved Synthetic statement … enters through
`ImportReview`". `ImportReview` (FMT-IMPORT-1) is an M2 format, and GATE-DATA-04 (M2) is the capability gate that
keeps acquired-evidence import disabled until it passes. Its clause (e) already holds the same fixture: a synthetic
public-on-request care-fund statement, no contract-level balance (262), and the §712.010 confidential fixture. So the
statement fixture is defined twice, and the M1 copy depends on a capability the plan does not enable until M2. If
M1 is read literally, it cannot exit. GATE-OBL-01 (M1, `blk`) has the same problem: "a re-decomposition after
posting yields one `CorrectionIntent` …". `CorrectionIntent` and FA posting arrive with BD-281 and BD-167 at M2
(GATE-ACCT-CORR-01, M2). No M1 bead names either clause.

**Change.** Keep at M1 what M1 can build, and move the rest to the M2 gates that already own it:

```diff
--- §20.8 GATE-TRUST-01
-  - Statements and scope (R3-D04, D20): one retrieved Synthetic statement with source and period enters through
-    `ImportReview`; a contract-level balance inferred from its cemetery totals refuses 102; §712.010
-    confidentiality and a published statement are separate fixtures. A funeral-contracts trust with no cemetery
-    builds; a care trust with none does not.
+  - Scope (R3-D20): a funeral-contracts trust with no cemetery builds; a care trust with none does not. The
+    statement fixtures (R3-D04) run at M2 in GATE-CARE-01, on the statement GATE-DATA-04 (e) imports.
--- §20.8 GATE-CARE-01 (add)
+  - Statements (R3-D04): the statement GATE-DATA-04 (e) admitted yields `FundStatement` Claims at cemetery support;
+    a contract-level balance inferred from its cemetery totals refuses 102; a published statement and the §712.010
+    confidential fixture stay separate.
--- §19.8 GATE-OBL-01
-    reconciles to the same totals, each line keeps its four dimensions, and no unit is counted twice. A
-    re-decomposition after posting yields one `CorrectionIntent` whose predecessor and revised event sets differ
-    by exactly the restated lines (§25's ADR-ACCT-04).
+    reconciles to the same totals, each line keeps its four dimensions, and no unit is counted twice. A
+    re-decomposition yields a delta set of exactly the restated lines; GATE-ACCT-CORR-01 (f) carries that set as
+    one `CorrectionIntent` at M2 (ADR-ACCT-04).
--- §25.8 GATE-ACCT-CORR-01 (append)
+  (f) GATE-OBL-01's re-decomposition fixture posts as exactly one `CorrectionIntent` whose predecessor and revised
+  event sets differ by the restated lines.
--- §41.4 / §41.5
-| BD-111 | Deposit and care kernels | BD-079 | GATE-TRUST-01: KAT-DC-01…14, KAT-DC-22 |
+| BD-111 | Deposit and care kernels | BD-079 | GATE-TRUST-01: KAT-DC-01…14, KAT-DC-22; `TrustScope` fixtures |
-| BD-152 | Care floor and corpus mark | BD-112, BD-151 | GATE-CARE-01: PX-DC-17, PX-DC-22 defeated |
+| BD-152 | Care floor and corpus mark | BD-112, BD-151, BD-264 | GATE-CARE-01: PX-DC-17, PX-DC-22 defeated; statements 102 |
-| BD-281 | Corrections as deltas; `finance correct` | BD-167 | GATE-ACCT-CORR-01: 100 → 80 → 85; 508 |
+| BD-281 | Corrections as deltas; `finance correct` | BD-167, BD-110 | GATE-ACCT-CORR-01: 100 → 80 → 85; 508; (f) |
```
BD-264 and BD-110 are at or before M2, so §41.1's no-later-milestone rule holds.

### §20 Trusts and perpetual care

#### R4B-15 — MARGINAL — §20 local corrections

1. **KILL-TRUST-1's effect is not in its owning section.** §20.8 gives the fallback only as "that edition drops to
   `ModelledUncalibrated` and an investigation opens". §25.8 (7988) and §36 (13593) add "suspends that edition's
   affected accounting claims". §35.1's rule is that the owning section is the full definition, so the §20.8 text
   has to carry that effect too:
   ```diff
   -  than 1% of a fixture's or partner book's contracts, with no explained cause (§25 cites this kill). Fallback: that
   -  edition drops to `ModelledUncalibrated` and an investigation opens.
   +  than 1% of a fixture's or partner book's contracts, with no explained cause. Fallback: that edition drops to
   +  `ModelledUncalibrated`, §25 suspends the edition's affected accounting claims (§25.8), and an investigation opens.
   ```
2. **INV-TRUST-9's code.** "Care adequacy never renders as a word or a single number … (refusal 493)". 493 is
   IndeterminateRenderedAsNumber, which covers a number printed for an `Unsupported` K. The adequacy *word* is 490
   NoClaimWording.
   ```diff
   -  the world admitted as a distress analysis (G-CARE-FLOOR; refusal 493, §11; ADR-TRUST-13).
   +  the world admitted as a distress analysis (G-CARE-FLOOR; 490 for an adequacy word, 493 for a number printed on
   +  an `Unsupported` projection, §11; ADR-TRUST-13).
   ```
3. **GATE-TRUST-01's C1 fixture has no dates.** "Moving the deposit to 2027-05-02 must fail C1" cannot be evaluated
   without the collection date and the window. Pin both: under the FL window in §20.1's table (30 days after month
   end), a March 2027 collection is due 2027-04-30 (`python3 -I`: 2027-03-31 + 30 days = 2027-04-30).
   ```diff
   -    ✓. Moving the deposit to 2027-05-02 must fail C1.
   +    ✓. The deposit collected in March 2027 is due 2027-04-30 (FL, 30 days after month end); moving it to 2027-05-02
   +    must fail C1. The §35 note (13105) takes the same dates.
   ```

Checked and reproduced (no change): funding-capital table (8, 12, 20 at 2/3/4% → 400/267/200, 600/400/300,
1,000/667/500); KA-DC-60 (400 vs 300; 240 at r = 7%; 300 = 300 at r = ρ; 1,200/300/171.43 at ρ = 3/6/9%); KA-DC-61
(net income 3, PV 50, support 250, shortfall 9, corpus exhausted in year 23 by simulation under both payment
orders; K = 400 at r = 5%); GATE-DEMO-03 (K = 2,666,667, gap 516,667 against 2,150,000; PV 2,000,000; distress net
income 21,500, shortfall 58,500, support PV 2,000,000 − 21,500/0.06 = 1,641,667; 75,000 when principal is barred);
KAT-DC-41 (80,000 = 50,000 + 25,000 + 5,000; 4% of 2,050,000/2,150,000 = 82,000/86,000); INV-TRUST-6 (80,000 /
100,000 / 120,000); R1/R2 fixture; the SCI return point (1% of $8.52B = $85M, 6.3% of $1,354M) and 111.1/2,398.6 =
4.63%; probe 2.12 − 1.71 = 0.41; ADR-TRUST-09's capacity (4 × 192 = 768 ≥ 695). The money-out variants match App. J
rows 18–20 and the beads BD-111, -112, -242, -243, -152, -277 sit at milestones that match §35 and §39.

### §21 Assets, equipment and fleet

#### R4B-16 — STRUCTURAL — §21's sensor and ventilation state is used at M1 and M2 before any bead builds it

**Location.** §21.4 `SensorBinding`, `VentilationState` (6342–6354) and the DESIGN paragraph after it; INV-ASSET-5/-6;
§15.4 `SensorTrace` (3235) and GATE-CUSTODY-01's unit and axes classes (3560, 3568: "a sensor in the wrong
compartment", "two sensors disagreeing"); §22.4 `ExposureInterval.controls`; GATE-WORK-03 case (3); §41 BD-093
(M1), BD-101 (M1), BD-156 (M2), BD-273 (M2).

**Analysis.** §15's `SensorTrace` reads its sensor, compartment, calibration and freshness from §21's
`SensorBinding`. GATE-CUSTODY-01 (M1, `blk`, Sev-0) plants ≥ 59 "sensor in the wrong compartment" cases and the
two-sensor axis fixture. Only GATE-ASSET-01 (M2) names the binding ("Sensor binding" row), through BD-156 (M2). No
M1 bead builds `SensorBinding`, and BD-093 does not have BD-101, the M1 asset-clock bead, among its ancestors
(checked over §41's table: `BD-093 … BD-101 NOT ancestor`). GATE-WORK-03 case (3) ("a ventilation outage voids the
modelled bound") reads `VentilationState` through `ExposureInterval.controls`. No bead builds it either, and BD-273
has neither BD-101 nor BD-156 upstream. An agent building BD-093 or BD-273 has to invent the binding inside the
custody or workforce module, which would break the §21 ownership these types declare.

**Change.**
```diff
--- §41.4
-| BD-093 | Custody mechanism enumeration, Sev-0 halt | BD-090, BD-091, BD-092 | GATE-CUSTODY-01: every plant caught |
+| BD-093 | Custody mechanism enumeration, Sev-0 halt | BD-090, BD-091, BD-092, BD-101 | GATE-CUSTODY-01: every plant caught |
-| BD-101 | Component usage clocks; outage projection | BD-095 | `unit:fdcare-world::ops` replay exact |
+| BD-101 | Usage clocks; outages; `SensorBinding`, `VentilationState` | BD-095 | `unit:fdcare-world::ops` replay exact;
+|        |   INV-ASSET-6 fixtures (lapsed calibration, out-of-service sensor, wrong compartment) |
--- §41.5
-| BD-273 | Worker exposure checks | BD-100 | GATE-WORK-03: six cases; 196, 197 |
+| BD-273 | Worker exposure checks | BD-100, BD-101 | GATE-WORK-03: six cases; 196, 197 |
--- §21.4
-struct SensorBinding {              // §15.4's SensorTrace takes sensor, compartment, calibration, freshness here
+struct SensorBinding {              // M1 (BD-101); §15.4's SensorTrace takes sensor, compartment, calibration, freshness
--- §21.8 GATE-ASSET-01
-| Sensor binding | A lapsed calibration or out-of-service sensor makes its trace stale; no model fills the test |
+| Sensor binding | M2 re-run of BD-101's M1 fixtures on the full register: a lapsed calibration or out-of-service sensor
+|                |   makes its trace stale; no model fills the test |
```
(The wrapped rows are single table rows.)

#### R4B-17 — MARGINAL — §21 local corrections

1. **The card read path is stale after M2.** ADR-ASSET-02 says "Read matdb cards through `fdcare-world::cards` at
   FD-FSIM-DATA". All `asset card` verbs are M2, and §31 (10957) says card consumers read "`fdcare-cards` from M2".
   ```diff
   -Read matdb cards through `fdcare-world::cards` at FD-FSIM-DATA (FMT-CARDPIN-1). Worker scenes and binary runs go
   +Read matdb cards through `fdcare-world::cards` (`fdcare-cards` from M2, §30) at FD-FSIM-DATA (FMT-CARDPIN-1).
   +Worker scenes and binary runs go
   ```
2. **The allocation rule puts a 70% spike on the last case.** "Allocate in minor units … Preserve the allocated
   residual on the final case." Under floor allocation, 2,500,000 ¢ / 1,750 gives 1,428 ¢ for each case and a
   1,000 ¢ residual, so the last case carries 2,428 ¢ ($24.28 against $14.28). The reline gives 4,166 ¢ against
   2,166 ¢ (`python3 -I`). GATE-ASSET-01's own "decision use" row checks that per-case cost moves decisions, so this
   artifact can flip a last-case trade-versus-own choice. Cumulative rounding, round(k·C/n) − round((k−1)·C/n),
   sums exactly and keeps every case within 1 ¢ (1,428 or 1,429; 2,166 or 2,167; reproduced).
   ```diff
   -to original cost. Preserve the allocated residual on the final case.
   +to original cost by cumulative rounding (case k takes round(k·C/n) − round((k−1)·C/n) minor units), so every case
   +is within one minor unit of C/n and the cycle sums exactly; §35's note takes the same rule.
   ```

Checked and reproduced (no change): 25,000/1,750 = 14.285714…, 65,000/3,000 = 21.666667…; refusals 180, 182–184 and
their sub-families against App. I (181 is the alias row for 533); GATE-ASSET-02 `dis` matches §35 and §39; BD-270
has BD-101 and BD-156 upstream. KILL-ASSET-1 against GATE-ASSET-01's `blk` is handled in R4B-22.

### §22 Workforce, licensing and labour

No §22-only structural defect. GATE-WORK-03's effect class is in R4B-22. The bead gap for `VentilationState` is in
R4B-16, and the 1910.1048 row's owner is in R4B-20 (2).

Checked and reproduced (no change): GATE-WORK-01's 8 × 2 = 16; GATE-WORK-03 (exact rationals): 0.3·2/8 = 0.075,
1.8·2/8 = 0.45, 3.0·0.25/8 = 0.09375 with STEL 3.0 > 2, (1.8·2 + 0.9·2)/8 = 0.675 in [0.5, 0.75), and
(5.4 + 0.9)/8 = 0.7875 > 0.75; App. D.23 matches. Refusals 185–189, 196, 197 and their sub-families match App. I.
BD-099/-100 (M1) and BD-273/-274 (M2) match §35/§39. The 196/199 split matches App. A.4.

### §23 Capital and the company tier

#### R4B-18 — STRUCTURAL — BD-120 cannot reach GATE-CAP-01's inputs, and the gate's milestone is a range

**Location.** §23.8 GATE-CAP-01 (6990–6996); §35 (13052, in the M1 table); §39 (14357); §41.4 BD-120 (15220).

**Analysis.** GATE-CAP-01 requires the run to "trace … all acquired or retained obligations" and to "use TX deposit
KAT first and the FL per-item KAT second", with an insurance-mix path among the ten. BD-120's only dependency is
BD-096. Its ancestors include BD-046 (the TX Synthetic kernel, KAT-DC-08/09) but not BD-079 (FL KATs, including the
per-item KAT-DC-02) or BD-109 (contracts and the Obligation Book). So BD-120 cannot build the FL leg or the
obligation trace the gate requires. The milestone "M1–M2" also has no reading in §34.3, which defines one milestone
per gate. §35 files it at M1, and BD-120 is M1.

**Change.**
```diff
--- §41.4
-| BD-120 | Decision cards, checker, `capital` verbs | BD-096 | GATE-CAP-01: USD 80 optimum; 10 paths |
+| BD-120 | Decision cards, checker, `capital` verbs | BD-096, BD-079, BD-109 | GATE-CAP-01: USD 80 optimum; 10 paths |
--- §23.8
-**GATE-CAP-01 (M1–M2, TARGET, B4-G01/G04).** Independent enumerator and A′ must reproduce the two-candidate
+**GATE-CAP-01 (M1, TARGET, B4-G01/G04; re-run on the full FS-1 family at M2 by BD-148).** Independent enumerator and
+A′ must reproduce the two-candidate
--- §35 and §39 rows: "M1–M2:" → "M1 (re-run M2):"
```
BD-079 and BD-109 are M1, so the no-later-milestone rule holds. Neither depends on BD-120, so no cycle forms.

Checked and reproduced (no change): the $80 optimum (25 + 55) and its one-slot `Infeasible` twin; 205/275 = 0.745
and 350/420 = 0.833; DECIDE-CAP-01's floor max($25,000, 0.5% of reference annual operating contribution) equals
DECIDE-OPS-01's (§16.13, §36, §39); refusals 190–195 and sub-families CAP-STALE/-DOMAIN/-DEGRADED/-VERIFY match App. I;
GATE-CAP-02/GATE-DIL-01 milestones and beads (BD-157, BD-158) match. KILL-CAP-1 against GATE-CAP-02's `blk` is in
R4B-22.

### §24 Law and regulation

#### R4B-19 — STRUCTURAL — GATE-LAW-KAT-01 (M1) runs "every registered KAT", including M2 KATs, and §34.5's KAT register disagrees with §19.8

**Location.** §24.8 GATE-LAW-KAT-01 (7442); §34.5's KAT table and consumption sentence (12818–12846); §35 row
("Every registered KAT bit-exact"); §19.8 GATE-PRENEED-01; App. K.6 (20262); BD-079 (M1), BD-148 (M2), BD-278/-279
(M2).

**Analysis.**
1. §34.5 says "Every KAT runs in GATE-LAW-KAT-01", and §35's M1 row says "every registered KAT bit-exact". That set
   includes KAT-DC-42 (built by BD-278, M2), KAT-DC-43 (BD-279, M2) and KAT-DC-40, which exists only after
   OPEN-PN-12 admits the SOA/LIMRA study (M2 at the earliest). An M1 `blk` gate cannot pass on M2 work, so M1 cannot
   exit as written. The KAT table has no milestone column, so the scope cannot be derived either.
2. §34.5's consumption sentence lists GATE-PRENEED-01's rows as "(08, 09, 34, 22, 27, 28)" plus 40/42/43. §19.8 also
   runs KAT-DC-01…07, -10, -11 and -16 there. The register that is meant to be generated disagrees with the owning
   section.
3. **KAT-DC-06 has no pinned answer.** §34.5's table skips it ("KAT-DC-01…05", then "KAT-DC-07…11"). App. K's row
   "FL cancellation within 30 days: refund $10,000 less items used" gives no amount for items used, so the KAT
   cannot be "pinned before code" (GATE-OBL-01's rule), and BD-079 cannot close it bit-exactly.

**Change.**
```diff
--- §34.5 KAT table: add a column "First gate · M"
+| KAT-DC-06 | FL cancellation ≤ 30 days: refund $10,000 − items delivered; fixture pins one delivered item at its contract
+|           |   price from E246 (value set and cited at BD-079; the law verifier confirms the reading) | E246 | GATE-TRUST-01 · M1 |
 (each row gains its first gate and milestone; KAT-DC-40, -42, -43 read "GATE-PRENEED-01 · M2")
--- §34.5 consumption sentence
-25 in GATE-TRUST-01; the preneed rows (08, 09, 34, 22, 27, 28) in GATE-PRENEED-01; KAT-DC-29…32 in GATE-OBL-01;
+25 in GATE-TRUST-01; the preneed rows (01…11, 16, 22, 27, 28, 34) in GATE-PRENEED-01; KAT-DC-29…32 in GATE-OBL-01;
--- §34.5
-Every KAT runs in GATE-LAW-KAT-01 (TX first, then FL).
+Every KAT runs in GATE-LAW-KAT-01 (TX first, then FL) at its first milestone and at every later one: at M1 the
+rows marked M0 or M1, at M2 all rows (BD-148 re-runs it).
--- §35 M1 row
-| GATE-LAW-KAT-01 | §24.8 | D | blk | Every registered KAT bit-exact, KAT-DC-34 included; TX first, then FL | … |
+| GATE-LAW-KAT-01 | §24.8 | D | blk | Every KAT registered for ≤ this milestone bit-exact (KAT-DC-34 incl.); TX, then FL | … |
```

#### R4B-20 — MARGINAL — §24 local corrections

1. **GATE-LAW-EDITION-01's clauses are built downstream of the bead that names the gate.** The gate requires the
   FTC $53,088/$51,744 parameter binding and "a TX care draw under net income computes … total-return is
   Indeterminate". Those are built by BD-241 (a descendant of BD-081, the bead that names the gate) and BD-242
   (not connected to BD-081). §41.1 reads "GATE-X: …" as a clause, so this is not a cycle as written, but no bead
   names the TX-draw clause. Add it to BD-242's acceptance ("GATE-LAW-EDITION-01 TX-draw
   clause; KAT-DC-41: principal leg refuses 142"). R4B-13's E10 check would then confirm coverage.
2. **The 1910.1048 rows have no reading owner.** §24.4's D14 rows name OPEN-OWNER-LAW-1 ("Who is the independent
   verifier?") as their OPEN. That item closes when a verifier is *named*, not when the formaldehyde row is *read*.
   Every other cited row has a reading item (OPEN-TRUST-10, OPEN-PN-9, OPEN-CUST-9).
   ```diff
   -| US 29 CFR 1910.1048 (D14) | TWA, STEL, action level, monitoring (§22) | OPEN-OWNER-LAW-1 | Sim values; 188 |
   -| US OSHA 2005-07-08 interpretation (D14) | Embalming engineering controls (§22) | OPEN-OWNER-LAW-1 | Context only |
   +| US 29 CFR 1910.1048 (D14) | TWA, STEL, action level, monitoring (§22) | OPEN-WORK-6 | Sim values; 188 |
   +| US OSHA 2005-07-08 interpretation (D14) | Embalming engineering controls (§22) | OPEN-WORK-6 | Context only |
   --- §22.9 (and §38)
   +| OPEN-WORK-6 | 1910.1048 values, windows and monitoring duties as an edition row (R3-D14) | Law verifier | M2 | Sim values; 188 outside Sim |
   ```

Checked and reproduced (no change): 21/845 = 2.49%; 0.619 + 0.381·(1 − v/13) = 88.3/85.3/82.4% for v = 4/5/6; TX
KATs (9,000; 9,000 + 600/2 = 9,300; retentions 500/250/250 summing to the 10% cap; max(0.9 × 2,000, 1,000) =
1,800; 10,600); 1 − 0.05^(1/20) = 13.9%, 1 − 0.05^(1/299) = 0.997%; the ON retention text matches R4B-12's default;
refusals 110–118 and sub-families LAW-DOMAIN/LAW-STALE; GATE-LAW-APPLY-01 (a)–(d) at M1 (BD-240) and (e)–(g) at M2
(BD-295) match §35/§39; GATE-LAW-VERIFIER-00 `sel` matches.

### §25 Accounting, tax and the FA bridge

#### R4B-21 — MARGINAL — §25 and §20 stale numbers and references

1. **Key length.** ADR-ACCT-03 says "at most 60 bytes under FA's 64-byte cap". The same paragraph says the reversal
   member is 61 B, and §33.4, GATE-FA-KEY-01, BD-164 and App. K all say ≤ 61 B.
   ```diff
   -period and generation 0–99, at most 60 bytes under FA's 64-byte cap (E080). FA derives the entry identity from
   +period and generation 0–99, at most 61 bytes under FA's 64-byte cap (E080; §33.4). FA derives the entry identity from
   ```
2. **The entity count's scope.** §33's table (12284) derives 658–695 as *US* entities (84 + 46 + 38 + 489 + 1…38;
   `python3 -I`: 658 and 695), and ADR-ACCT-02 says "across the US books". ADR-TRUST-09 says "4 US regional books …
   plus 1 CAD book: 658–695 entities in all", which counts the CAD book's entities inside a US-only range.
   ```diff
   -  that keep jurisdictions whole, each with ≤ 192 used codes and ≥ 64 genesis spares, plus 1 CAD book: 658–695
   -  entities in all (ADJ-4; X5 §5.1);
   +  that keep jurisdictions whole, each with ≤ 192 used codes and ≥ 64 genesis spares, holding 658–695 US
   +  entities, plus 1 CAD book (ADJ-4; X5 §5.1);
   ```
3. **§20.9 does not name the rows §25.9 cites to it.** §25.9 says OPEN-TRUST-3 and -4 are rows "due with it at M2
   (§20.9)". §20.9 describes them but never gives the ids. Name them in §20.9's paragraph: "… are OPEN-ACCT-4's rows
   OPEN-TRUST-3 and OPEN-TRUST-4 (§25) …".
4. **GATE-ACCT-CORR-01's effect** ("blocks M3's first correction" against §35's `blk` at M2) is in R4B-22.

Checked and reproduced (no change): 4 × 192 − [695, 658] = [73, 110]; 41,600/12 = 3,467 and 41,600/48 = 867;
1,779,266 + 5,784,398 = 7,563,664; 2,405,530 + 1,903,704 = 4,309,234; 1,838.0 + 1,469.0 = 3,307.0; QFT 330 + 0.24 ×
700 = 498; ADR-ACCT-04's chain −20, +5, 0 nets 85; ADR-ACCT-05's 60 vs 80; ADR-ACCT-06's 8,500/10,000/1,500;
GATE-DEMO-05 `blk` plus "disabled until pass" matches §35.6; GATE-ACCT-SETTLE-01 `dis` (M2, BD-280) precedes
GATE-SETTLE-01 (M3, BD-298); 501–509 are cited, not redefined.

### Cross-cutting (Part III against §34–§41)

#### R4B-22 — STRUCTURAL — six more Part III gates have a fallback kill or capability wording that contradicts their `blk` class

**Location.** §34.3 (effect classes); §35.1 and the rows below; §36.3; §39 "Kills armed at M1/M2"; the owning
sections.

**Analysis.** R4B-05 (GATE-SPAWN-01) and R4B-07 (GATE-CUSTODY-01) are two instances of one pattern, and the same
defect recurs. §34.3 says a `blk` gate stops the milestone until it passes, so a kill that names a *fallback route
for that gate's failure* can never be reached: the milestone is held, and the gate never passes. The plan already
handles the right case in one place. KILL-GYM-COMPOSE says "the route is selected, and the machinery has not
failed", and GATE-DEMO-05 carries both effects explicitly ("blocks M2 exit and disables corrections"). The rows
below do neither. Each leaves the bead's gate-record outcome (§34.3's `Passed`, `PassedWithCapabilityDisabled`,
`BlockedOnPrerequisite`, …) impossible to fill in.

| Gate (§35 E, M) | Text that contradicts `blk` | Proposed class |
|---|---|---|
| GATE-OPS-02 (blk, M1) | KILL-OPS-1: "If GATE-OPS-02 fails at M1, operations ships as local heuristics with the register in record-only mode (no agent reservations)" | `dis`: withholds agent reservations through the register and DECIDE-OPS-01; record-only register plus local heuristics meanwhile |
| GATE-GYM-MARK-01 (blk, M1) with GATE-PRENEED-01's mark clause (M2) | KILL-PN-1 (M2): "If GATE-GYM-MARK-01 fails for a jurisdiction, that jurisdiction's preneed tasks become descriptive only". A per-jurisdiction M1 failure already holds M1, so the M2 kill is unreachable | GATE-GYM-MARK-01 stays `blk` at M1. GATE-PRENEED-01's M2 re-run is `dis` per jurisdiction (capability: that jurisdiction's preneed task promotion), and KILL-PN-1 fires on that re-run |
| GATE-ASSET-01 (blk, M2) | KILL-ASSET-1: "A failed oracle, domain or decision-use test removes the card from the selectable planner" | Usage ledger, thermal, outage, coupled-failure and sensor rows stay `blk`. The "Card support" and "Decision use" rows are `dis` per card (capability: that card in the planner) |
| GATE-CAP-02 (blk, M2) | KILL-CAP-1: "If GATE-CAP-02 (G06) fails … remove the cross-tier optimization path … and use A′" | `sel`: route = A′-only planners and the checked conditional card; GATE-CAP-01 keeps the checker's machinery `blk` |
| GATE-WORK-03 (blk, M2) | §22.8 "blocks preparation bookings until it passes"; §37 RISK-39 the same | `dis`: withholds preparation bookings, both automated and agent-proposed (GATE-OPS-08 already withholds automated scheduling). Limits stay constraints (INV-LAW-6) |
| GATE-ACCT-CORR-01 (blk, M2, "gates M3") | §25.8 "blocks M3's first correction" | `dis`: withholds M3 corrections. GATE-DEMO-05 keeps M2's `blk` and its own correction disable |

None of these changes lets a failing mechanism act. Each replaces "the milestone is stuck" with "this named
capability stays off", and the hard rules are untouched. GATE-CUSTODY-01 is deliberately *not* in the table: its
Sev-0 halt stays `blk` (R4B-07).

**Change.**
```diff
--- §34.3 (append to the effect-class definitions)
+A kill whose trigger is a gate's failure and whose fallback is a named route or a withdrawn capability makes that
+gate (or the named clause of it) `sel` or `dis`; a `blk` gate has no fallback kill. A gate may carry one `blk`
+part and one `dis` or `sel` part when §35 lists both (as GATE-DEMO-05 does). `p7_idcheck.py` checks it: a KILL
+whose trigger cites a gate registered `blk` with no `dis`/`sel` part is an error.
--- §35 rows
-| GATE-OPS-02 | §16.13 | D | blk | 12 mutants refused; ≤ capacity over 10⁵ events; no partial commit | exact |
+| GATE-OPS-02 | §16.13 | D | dis | 12 mutants refused; ≤ capacity over 10⁵ events; no partial commit | exact |
-| GATE-ASSET-01 | §21.8 | D | blk | Wear arithmetic, replay, domain, decision use; allocation sums to cost | notes |
+| GATE-ASSET-01 | §21.8 | D | blk+dis | Wear arithmetic, replay, sensors (blk); per-card support and decision use (dis) | notes |
-| GATE-WORK-03 | §22.8 | D | blk | Six planted exposure cases, exact rational TWAs; 196, 197; re-monitoring | notes |
+| GATE-WORK-03 | §22.8 | D | dis | Six planted exposure cases, exact rational TWAs; 196, 197; re-monitoring | notes |
-| GATE-CAP-02 | §23.8 | D | blk | Changing only the enterprise envelope flips the best action (G06) | planted |
+| GATE-CAP-02 | §23.8 | D | sel | Changing only the enterprise envelope flips the best action (G06); else A′ | planted |
-| GATE-ACCT-CORR-01 | §25.8 | D | blk | Chain 100 → 80 → 85 → 85 posts −20, +5, nothing; 508; gates M3 | notes |
+| GATE-ACCT-CORR-01 | §25.8 | D | dis | Chain 100 → 80 → 85 → 85 posts −20, +5, nothing; 508; M3 corrections | notes |
-| GATE-PRENEED-01 | §19.8 | R | blk | KATs (08/09, 34, 40, 42, 43); KA-DC-6, -25; PX-DC-12/21/23/41 lose | notes |
+| GATE-PRENEED-01 | §19.8 | R | blk+dis | KATs; KA-DC-6, -25; PX-DC-12/21/23/41 lose (blk); mark re-run per jurisdiction (dis) | notes |
--- §35 "Disabled until pass" list (append)
+GATE-OPS-02, agent reservations and DECIDE-OPS-01; GATE-ASSET-01's card rows, that card in the planner;
+GATE-WORK-03, preparation bookings; GATE-ACCT-CORR-01, corrections in M3 posting; GATE-PRENEED-01's mark re-run,
+preneed promotion in the failing jurisdiction (KILL-PN-1).
--- §19.8 KILL-PN-1
-- **KILL-PN-1 (M2).** If GATE-GYM-MARK-01 fails for a jurisdiction, that jurisdiction's preneed tasks become
-  descriptive only, with no promotion, until the mark passes.
+- **KILL-PN-1 (M2).** If GATE-PRENEED-01's re-run of GATE-GYM-MARK-01 on the M2 editions (FL in the DES) fails for a
+  jurisdiction, that jurisdiction's preneed tasks become descriptive only, with no promotion, until the mark passes.
```
The owning-section sentences change to match: §16.13 GATE-OPS-02 "(M1, disables agent reservations; …)", §21.8,
§22.8, §23.8 ("selects A′ via KILL-CAP-1") and §25.8. §39's M1/M2 gate tables take the same E column. R4B-05's and
R4B-09's cross-references point here.

#### R4B-23 — MARGINAL — eleven guard ids used in Part III are not in App. K.3

**Location.** App. K.3 ("Generated from the section registers"); §17.5 (4484), §18.5 (4924, 4943), §19.3 (5465),
§19.5 (5487), §20.3/§20.5/§20.6 (5830, 5843, 5868, 6015, 6055); §15 (3081; App. G 17290).

**Analysis.** Part III cites G-UTTER, G-TAINT, G-PRICE-GRAIN, G-SPACE, G-TRUST, G-DC-2, G-DC-3, G-DC-4, G-DC-6 and
G-OBJECTION, none of which K.3 lists (`python3 -I` scan of §13–§25 against K.3). Several are cited only as "(B6)",
a source document, not a plan section. It also cites G-NOCLAIM, where K.3's id is G-NOCLAIM-DC. G-UTTER is the
guard behind the hard rule that consumer bytes come only from the kernel, and App. H (18200) has `policy check`
run "G-TAINT and G-PRICE-GRAIN at policy compile". An implementer looking these up finds no row and no owning
section.

**Change.** Give each one a register line in its owning section, so the K.3 generator emits it, and fix the alias:
```diff
--- App. K.3 (generated; rows the section registers must emit)
+| G-UTTER | Every consumer channel goes through the speech kernel; no other path emits consumer bytes | §17.5 |
+| G-TAINT | Vulnerability-tainted features never reach commercial use, checked at policy compile (471–473) | §17.5 |
+| G-PRICE-GRAIN | Price features stay at registered aggregate grain, checked at policy compile (ADR-PRICE-03) | §17.5 |
+| G-SPACE | Space conservation and single issue of rights (INV-SPACE-1, -6, -11) | §18.5 |
+| G-OBJECTION | Open right-to-control objection blocks release; no clock expiry (D5) | §15.5 |
+| G-TRUST | R1–R5 every period; a residual is `conflicted`, never plugged (144) | §20.5 |
+| G-DC-2 | FA summaries carry settlements and surplus routes at summary grain, never per contract (503) | §19.5 |
+| G-DC-3 | A deposit is reconciled to the trustee statement | §20.5 |
+| G-DC-4 | Property revenue never precedes deliverability (138) | §18.5 |
+| G-DC-6 | Trust assets and insurance face are never enterprise or operating cash (141, 174) | §20.5 |
--- §17.5, §20.3
-… lints against the lexicon … G-NOCLAIM (§11) …
+… lints against the lexicon … G-NOCLAIM-DC (§11) …
```
If any of these is meant to be the same guard as an existing K.3 row (for example G-SPACE as G-AVAIL plus
G-SALEABLE), replace the citation with that id instead.

#### R4B-24 — MARGINAL — Part III's seed recovery classes contradict the fix text on the same code

**Location.** App. I.1 ("288 the I.4 seed"; "a `*` marks a seed value that no section has declared yet"), I.5's
rows and fix texts; the sub-family tables of §13–§24.

**Analysis.** Agents act on the typed recovery class (ADR-GUARD-05). Nearly every Part III code carries the seed
`Revise*` ("revise your request"), while its own fix text says to wait for a human act, fetch evidence, or that the
capability does not exist. An agent following the class would keep resubmitting a request that only a human or
new evidence can unblock. This does not weaken safety, because the agent still cannot act, but it is a contract
error in the generated catalog that GATE-REG-01 cannot catch, since a seed counts as "resolves to one class".

| Code | Fix text (App. I) | Seed | Declare |
|---|---|---|---|
| 179 MaturityMatchUnattested | "`preneed match propose`; a human attests" | Revise* | HumanAct |
| 127 DecedentCustodyUnknown | "`act packet … DiscrepancyClosed`; a licensed human closes it" | Revise* | HumanAct |
| 128 RightToControlObjectionOpen | "licensed human resolves" | Revise* | HumanAct |
| 129 OpenIdentityDiscrepancy | `discrepancy show <id>` (closed by row 28) | Revise* | HumanAct |
| 116 RuleConflictUnresolved | "route the conflict to counsel" | Revise* | HumanAct |
| 118 ResolvingAuthorityNotRecognized | "obtain the resolution from the authority the row names" | Revise* | Evidence |
| 110 RuleEditionMissing; 173 ReplacementRuleIndeterminate; 724 MixLawfulnessUnknown | a cited edition or rule row | Revise* | Evidence |
| 124 DispositionPreconditionIndeterminate; 132 SpaceAvailabilityNotVerified; 154 TradeCapacityUnconfirmed; 770 SwapAcknowledgmentMissing | a missing precondition, certificate or acknowledgment | Revise* | Evidence |
| 755 DispositionHazardUnresolved | specialist clearance (App. J row 35) | Revise* | HumanAct |
| 113 JurisdictionUnsupported; 704 RoutingLaneOutOfCoverage; 709 RoutingUseUnqualified | coverage or qualification absent | Revise* | Capability |
| 756 ContinuityPacketExpired | re-export the packet | Revise* | Refresh |

**Change.** Each owning sub-family table gains a per-code recovery line in the form I.1 already parses ("179 is
`RequestHumanAct`"), and GATE-REG-01 adds one check: a code whose fix text names a human act, an attestation or
counsel cannot carry `ReviseRequest`.

### Steady-state verdict

**Counts.** STRUCTURAL 11 (R4B-02, -05, -07, -10, -11, -13, -14, -16, -18, -19, -22). MARGINAL 13 (R4B-01, -03,
-04, -06, -08, -09, -12, -15, -17, -20, -21, -23, -24).

**Ready for beads: yes, after the listed STRUCTURAL fixes.** Part III's arithmetic holds up. Every figure I
recomputed with `python3 -I` reproduced, except the ON retention PV (R4B-12, where the plan's figure uses the
statutory day 30 rather than the default day 31) and the final-case allocation rule (R4B-17). The hard ethics rules
are intact everywhere in §13–§25. The defects that would stop a fresh agent are integration defects, not domain
errors:
- Gate effect classes that leave a milestone stuck (R4B-02, -05, -07, -22).
- Gate clauses that need later-milestone capabilities or have no bead (R4B-13, -14, -16, -18, -19). §41.8's checks
  cannot see these because they test dependency edges, not acceptance evidence, so R4B-13's E10 check is the
  durable fix.
- Two type contracts that cannot be built as written (R4B-10 sealed price kinds under §30.5; R4B-11 the `Unit`
  subject on interment and disinterment).

Apply the fixes in `planning/plan_parts/` and re-assemble (R4B-01), since the plan of record is older than its
parts. Then re-run `p7_dag.py`, `p7_idcheck.py` and `refusal_catalog.py` and restate §41.8's counts (307 beads
with R4B-13's additions).
