# Review round 4 — reviewer A (Part 0, Part I, Part II, Part IV: §0–§12, §26–§28)

Scope: §0–§12 (plan-of-record lines 81–2086) and §26–§28 (lines 8022–10200) of
`COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`, read in full. Every cross-reference, ID, refusal code, gate and formula
the slice uses was checked by `rg` across the whole document (Appendices D, H, I, J, K in particular), against
`planning/PLAN_SPINE.md` where the slice cites the spine, and against `MOR_CASE.md` / `MOR_CLAIMS` where it cites E-
or C- ids. Every questioned number was recomputed with `python3 -I` (scratch scripts; commands quoted per finding).
Change ids R4A-01…; each is STRUCTURAL (changes a type, contract, gate, milestone, crate boundary or decision) or
MARGINAL (wording, cross-reference, stale number, local clarification). Round-3 decisions (R3_dispositions_lead.md)
are not re-proposed; ODR-01…ODR-11 (§0.3a) are treated as binding, and each finding that touches one implements it
rather than revisits it. No change weakens the four hard ethics rules.

**Line numbers** cite the plan of record as it stood at review time (assembled 11:55:06). The parts P01_lead, P3C, P4
and P6_lead were edited at 12:19:41; a scratch re-assembly (`assemble.py` with `OUT` redirected) inserts §0.3a after
line 167, so lines after 167 shift by +19 in a fresh assembly; the only other differences are in-place OPEN-row edits
(OPEN-OWNER-LAW-1 → M1; OPEN-GYM-11, OPEN-AUTH-1, OPEN-OWNER-1, OPEN-LIC-1b closed by ODRs). §0.3a text is quoted
from the fresh assembly. Each diff names the section and the part file to edit (§0.5: edit the parts, never the
assembled file). Part map: P01_lead §0–§6; P2 §7–§12; P3A–C §13–§25; P4 §26–§28; P5A/B §29–§33; P6_lead §34–§38;
P7_lead §39–§41; PA_* appendices.

## Summary

| ID | Class | Where | One line |
|---|---|---|---|
| R4A-01 | STRUCTURAL | §0.3a ODR-06 · §41 BD-004/BD-017 · §38 OPEN-TRUST-1 | Verifier may arrive at M1 exit, but M0 beads and an M0-week-2 OPEN need the verifier; no bead records the engagement |
| R4A-02 | STRUCTURAL | §1.4 · App K.1 | INV-P1…INV-P11 are cited 82× and defined only in PLAN_SPINE §S11 |
| R4A-03 | STRUCTURAL | §1.3 · §2 BET-1 vs §26.18 · §35 | DECIDE-GYM-VALUE-01's outcome mapping is inverted in Part I |
| R4A-04 | MARGINAL | whole file · §0.5 | Plan of record older than its parts (same fix as R4B-01) |
| R4A-05 | MARGINAL | §0.2 · §0.3a · RISK-28 · BD-018 · §39 · 259 | Items closed by ODR-01/ODR-07 still described as open; delegation sentence over-claims |
| R4A-06 | MARGINAL | §0.2 | "Load averages of 300–500" contradicts E008 (67.6 / 92.0 / 131.7) |
| R4A-07 | MARGINAL | Contents · assemble.py | Stray TOC bullet generated from a TOML `#` comment inside a code fence |
| R4A-08 | MARGINAL | §1.3 | "Near 8%" beside $95–105M, which is 7.0–7.8% |
| R4A-09 | MARGINAL | §1.2 · §15.1 vs §26.13 | Rare-rate sample sizes use two different tests, unlabelled |
| R4A-10 | STRUCTURAL | §9.4 · §41 BD-074 | S0 `fdcare-core::ids` and `::count` are built only at M1, but M0 beads need them |
| R4A-11 | STRUCTURAL | §7.4 · §30.5 | `fdcare-claim` (K) names id/ref types homed in S1 or world, or nowhere: layer back-edges |
| R4A-12 | STRUCTURAL | §12.6 · §26.18 · §35 | Cross-ISA clauses block M0/M1 while no second-ISA host is named (OPEN-DET-2) |
| R4A-13 | MARGINAL | §41 BD-027 · §35 · §39 | GATE-CLAIM-01 cited as NL-1…NL-18; §7 has NL-1…NL-20 plus effect/scenario/scalar fixtures |
| R4A-14 | MARGINAL | §10.8 · §35 | "0.962 for nine independent bands": the bands share worlds |
| R4A-15 | MARGINAL | §10.5 | "The first five lanes" sums six table rows |
| R4A-16 | MARGINAL | §11.4 | `page` "null otherwise" yet carries `protected` on non-list verbs |
| R4A-17 | MARGINAL | §12.6 | Missing blank line folds the gate-semantics table into the OPEN-DET-2 bullet |
| R4A-18 | MARGINAL | §7.6 · §8.7 · §28.13 | KILL-CLAIM-1 / KILL-UNIT-1 count task families GATE-AGENT-01-DC does not define |
| R4A-19 | STRUCTURAL | §0.3a ODR-03 · §26.4 · ADR-GYM-18 · §26.9 · ADR-CUST-06 | ODR-03 forbids raising *any* custody hazard; the certificate tests only the total Λ |
| R4A-20 | MARGINAL | §26.18 | GATE-GYM-INFER-01's body omits KA-DC-45, which §35, §39 and BD-230 bind to it |
| R4A-21 | MARGINAL | §0.3a ODR-05 · §27.6 | ODR-05 cites "§27.20 ladder" (it is §27.6); §27.6 says "a principal grants it" |
| R4A-22 | MARGINAL | §27.7 | CustodyTransfer cites `TagDigest` to §22; it is §9.4 |
| R4A-23 | MARGINAL | §27.13 · §27.17 | Refusal 348 covers two conditions; an ordinary label denial reads as "session quarantined" |
| R4A-24 | MARGINAL | §26.16 · App I | Codes 628–629 are in no sub-family and not declared spare |
| R4A-25 | MARGINAL | §26–§28 | Forestry section numbers read as this plan's; 79 part-name citations (P2, P3A, P3B…) |
| R4A-26 | MARGINAL | §26.13 · §27.8 · §27.9 | Three FS-1 case-volume bases (2,898; 2,799; ≈ 2,770) unlabelled |
| R4A-27 | MARGINAL | §28.1 · §28.13 | "Spine S5 condition 7" should cite §0.4 (7) |

Counts and verdict are at the end.

## Part 0 and Part I (§0–§6)

#### R4A-01 — STRUCTURAL — ODR-06 moves the verifier to "before M1 exits", but M0 beads and an M0 OPEN still need the verifier, and no bead records the engagement

**Location.** §0.3a ODR-06 (fresh assembly line 180); §27.1 line 9011; §36 PM-8 line 13691; §38 OPEN-TRUST-1 line
14015 (P6_lead) and §20.9 line 6181 (P3B); §39.2 line 14224 (P7_lead); §41.2 BD-004 line 15083 and BD-017 line 15096;
§41.4 BD-136 line 15236; App D row D4 line 15572.

**Analysis.** ODR-06: the non-author verifier is an external wedge-state attorney "engaged by the lead operator
before M1 exits (BD-004). Until engaged, editions stay Synthetic/Assumed and every lane Sim." The fresh assembly moves
OPEN-OWNER-LAW-1 to M1 accordingly (lines 7516, 13919). Everything that depends on the verifier still assumes M0:

- BD-004 sits in §41.2 *M0 week 1*, with no dependency, and its done-when is "GATE-LAW-VERIFIER-00 record
  (OPEN-OWNER-LAW-1)", i.e. it closes an item the ODR now dates at M1.
- BD-017 "[H] Pooled-care reads: ON §53(2), FL 497, TX 712" depends on BD-004 and "closes OPEN-TRUST-1", whose
  owner is "law verifier · M0 wk 2" (§20.9 and §38). §39.2 says "the verifier's pooled-care reads by week 2 (D4)"
  and App D's D4 row repeats "Verifier reads by M0 week 2". ODR-11 also keys Ontario §53(2) to "BD-017's human read".
  With an attorney who may be engaged as late as the end of M1, OPEN-TRUST-1 cannot close in M0 week 2.
- §27.1: "whether anything leaves Sim, which GATE-LAW-VERIFIER-00 decides at M0". Under ODR-06 the M0 record can
  only select the Synthetic/Assumed route; the verified route is selected at engagement.
- PM-8's signal "M0 exits with OPEN-OWNER-LAW-1 open" is now the planned state, so it no longer signals anything.
- No M1 bead records the engagement or re-records GATE-LAW-VERIFIER-00; BD-136 (M1 exit) cannot check it.

A fresh agent cutting §41 would either block BD-017 on a human who does not yet exist or close OPEN-TRUST-1 without
the verifier. The fail-closed defaults already exist (one care instrument per cemetery; Synthetic/Assumed; Sim), so
the fix is a re-dating, not a new decision.

**Change.**

```diff
--- §41.2 M0 week 1 (P7_lead)
-| BD-004 | [H] Verifier decision: name a non-author verifier | — | GATE-LAW-VERIFIER-00 record (OPEN-OWNER-LAW-1) |
+| BD-004 | [H] Verifier route recorded (ODR-06): Synthetic/Assumed, Sim, until engagement | — | GATE-LAW-VERIFIER-00 record: route `Synthetic`; OPEN-OWNER-LAW-1 stays open to M1 |
-| BD-017 | [H] Pooled-care reads: ON §53(2), FL 497, TX 712 | BD-004 | `audit:pool-read` closes OPEN-TRUST-1 |
+| BD-017 | [H] Curator's pooled-care reads: ON §53(2), FL 497, TX 712, labelled Assumed | BD-004 | `audit:pool-read`: rows Assumed; one instrument per cemetery holds |
--- §41.4 M1 (P7_lead): new bead
+| BD-305 | [H] Engage the wedge-state verifier (ODR-06); verifier confirms BD-017's reads | BD-004, BD-017 | GATE-LAW-VERIFIER-00 re-recorded (verified route or recorded absence); closes OPEN-OWNER-LAW-1, OPEN-TRUST-1 |
-| BD-136 | [H] M1 exit record; allowlist advance | BD-065…BD-135, BD-230…BD-255 | `audit:m1-exit`: M1 gate records |
+| BD-136 | [H] M1 exit record; allowlist advance | BD-065…BD-135, BD-230…BD-255, BD-305 | `audit:m1-exit`: M1 gate records |
--- §20.9 (P3B) and §38 (P6_lead): OPEN-TRUST-1 rows
-| … | law verifier · M0 wk 2 | One per cemetery |
+| … | curator read M0 wk 2 (Assumed); law verifier at engagement, ≤ M1 exit (ODR-06; BD-305) | One per cemetery |
--- §39.2 (P7_lead), line 14224
-GATE-AS-RUN-01 suites (started in week 1, passing by exit); the verifier's pooled-care reads by week 2 (D4). The
+GATE-AS-RUN-01 suites (started in week 1, passing by exit); the curator's pooled-care reads by week 2, labelled
+Assumed until the verifier confirms them at engagement (D4; ODR-06; BD-305). The
--- App D (PA_appendices_ABCDG), row D4
-| D4 | Pooled care instruments | Verifier reads by M0 week 2 (OPEN-TRUST-1); per cemetery | §20.9 |
+| D4 | Pooled care instruments | Curator reads by M0 week 2 (Assumed); verifier confirms at engagement (ODR-06); per cemetery | §20.9 |
--- §27.1 (P4), line 9011
-class climbs the ladder; and whether anything leaves Sim, which GATE-LAW-VERIFIER-00 decides at M0 (§24; ADJ-9).
+class climbs the ladder; and whether anything leaves Sim, which GATE-LAW-VERIFIER-00 decides: Synthetic/Assumed at
+M0, re-recorded at the verifier's engagement before M1 exits (ODR-06; §24; ADJ-9).
--- §36 PM-8 (P6_lead), line 13691
-- **PM-8 No non-author law verifier is named (ADJ-9).** Signal: M0 exits with OPEN-OWNER-LAW-1 open.
+- **PM-8 No non-author law verifier is engaged (ADJ-9; ODR-06).** Signal: M1 exits with OPEN-OWNER-LAW-1 open
+  (BD-305 unrecorded).
--- §0.3a ODR-11 (P01_lead)
-| ODR-11 | Ontario FBCSA §53(2) stays [U] until BD-017's human read. …
+| ODR-11 | Ontario FBCSA §53(2) stays [U] until the verifier confirms BD-017's read (BD-305). …
```

BD-305 is the next free id (the highest in §41 is BD-304).

#### R4A-02 — STRUCTURAL — the eleven program invariants INV-P1…INV-P11 are not defined in the plan of record

**Location.** 82 citations across the plan (INV-P10 ×24, INV-P3 ×16, INV-P8 ×11, INV-P1 ×9, INV-P9 ×6, INV-P4 ×5,
INV-P6 ×4, INV-P2/P5/P7 ×2, INV-P11 ×1); §1.4 (lines 278–291); App K.1 (line 19712). Also INV-DC-BASIS, -CLOCK,
-LANE, -OBLIG, -PII, -RENDER, -RULE, -SUPP (11 citations, lines 765–5474).

**Analysis.** INV-P1…INV-P11 are the hard contracts the ethics rules rest on (INV-P8 reserved acts unrepresentable,
INV-P9 consumer bytes only from the kernel, INV-P10 no PII, INV-P3 Real closed). They are defined only in
`planning/PLAN_SPINE.md` §S11. `rg '^\| INV-P' COMPREHENSIVE…` finds nothing; K.1 indexes INV-ACCT-*, INV-GYM-*,
INV-AUTH-* and others but not one INV-P row. §0.5 makes this document the plan of record and §0.3 points at "§1.4 and
PLAN_SPINE §S7", so a fresh agent implementing BD-019's GATE-CONTRACT-01 ("0 dangling citations") over the plan's
own citations would find 82 dangling ones, and an agent writing a CONTRACT.md cannot quote the invariant it cites.
The INV-DC-* names are B2 (Brenner deliverable) labels used as if they were plan ids; two of the eleven citations
already say "(B2 INV-DC-RENDER.)", the rest do not.

**Change.** Copy the spine's text verbatim (no change of meaning) into Part I and index it:

```diff
--- §1.4 Program-level decisions (P01_lead), after the ADR-PROG table
+### 1.5 Program invariants (copied from PLAN_SPINE §S11; every part respects them)
+
+| ID | Invariant |
+|---|---|
+| INV-P1 | Sealed truth, seeds, scorer secrets, canary answers and the HumanActModel live in `fdcare-sealer` under a separate OS user; GATE-SEAL-01 attacks it |
+| INV-P2 | No number without units, support, as-of time and evidence class |
+| INV-P3 | Sim/Replay/Shadow receipts never satisfy a Real release guard; Real is closed in this plan |
+| INV-P4 | Forecasts are registered before their resolution data exist |
+| INV-P5 | Kernels are pure functions of (inputs, KernelCtl); same inputs + build + determinism class → identical outputs |
+| INV-P6 | Legal requirements are constraints, never priced; the system never asserts compliance, identity verification, authorization, release, funding adequacy, saleability or legal requirements (hard-false flags) |
+| INV-P7 | One asupersync package id in the main closure |
+| INV-P8 | No agent action class, verb or type constructor exists for a reserved act (ADJ-2) |
+| INV-P9 | Every byte to a consumer comes from the template/price kernel (ADJ-10) |
+| INV-P10 | No decedent or family PII in shared fixtures, FA, logs or public artifacts; synthetic persons only |
+| INV-P11 | Obligations past the horizon are marked by the harness, never by the policy (S's M_runoff/M_going) |
--- P01_lead's PART-REGISTERS block (line 391), from which assemble.py generates App K.1
+INV-P1 | Sealed truth, seeds, scorer secrets, canaries, HumanActModel in fdcare-sealer, own OS user | §1.5
+INV-P2 | No number without units, support, as-of time and evidence class | §1.5
+…                                                     # one row per invariant, INV-P3 … INV-P11, as §1.5
+INV-P11 | Obligations past the horizon marked by the harness, never by the policy | §1.5
--- INV-DC-* citations (P2 lines 765, 767, 830, 1117, 1573; P2 2374, 2380; P3A/P3B 4760, 4901, 5227, 5474)
-(INV-DC-BASIS)            +(B2 INV-DC-BASIS)        # and likewise for each INV-DC-* token, so each reads as a
                                                    # source label, not a plan id (or map it to the plan INV it
                                                    # became, e.g. INV-DC-PII → INV-P10)
```

#### R4A-03 — STRUCTURAL — Part I inverts DECIDE-GYM-VALUE-01's outcome

**Location.** §1.3 line 275 (P01_lead); §2 BET-1 line 297 (P01_lead); against §26.18 lines 8887 and 8895–8903 (P4)
and §35 lines 13455–13460, 13614 (P6_lead).

**Analysis.** Three places state what the content-share decision does:

- §26.18's decide table and §35: "content-share interval wholly ≥ 50% makes the product 'copilot plus operations autonomy';
  otherwise it stays 'operations autonomy plus a decision workbench', already the default". §35's
  "Content share below 50%" row says the same.
- §1.3: "If the share is high, the product is stated as 'operations autonomy plus a decision workbench', which is
  the default framing already".
- BET-1's falsifier: "DECIDE-GYM-VALUE-01 finds ≥ 50% … → framing locked to 'operations autonomy + workbench'".

So Part I maps the ≥ 50% outcome to the default, and §26/§35 map it to a different product. The record (BD-131 at M1,
BD-181/BD-182/BD-183/BD-187 at M2) must encode one mapping. §35's wording also settles the straddle case ("otherwise
… stays"), which Part I leaves open. §26 and §35 own the record, so Part I should follow them.

**Change.**

```diff
--- §1.3 (P01_lead), line 275
-(R3-M15). If the share is high, the product is stated as "operations autonomy plus a decision workbench", which is
-the default framing already; either result keeps the decision-preparation value in the opportunity register.
+(R3-M15). Only an interval wholly ≥ 50% restates the product as "copilot plus operations autonomy"; any other result,
+a straddling interval included, keeps the default "operations autonomy plus a decision workbench" (§26.18). Either
+result keeps the decision-preparation value in the opportunity register.
--- §2 BET-1 (P01_lead), line 297
-| BET-1 | … | DECIDE-GYM-VALUE-01 finds ≥ 50% (narrow reading, ADJ-1) → framing locked to "operations autonomy + workbench" | diagnostic M1, decision M2 |
+| BET-1 | … | DECIDE-GYM-VALUE-01's content-share interval lies wholly ≥ 50% (narrow reading, ADJ-1) → product restated as "copilot plus operations autonomy" (§26.18) | diagnostic M1, decision M2 |
```

#### R4A-04 — MARGINAL — the plan of record is older than its parts

**Location.** Whole document; §0.5 (line 188).

**Analysis.** Same defect and same fix as R4B-01 (reviewer B): the 11:55 assembly lacks §0.3a and the ODR-updated
OPEN rows (P01_lead, P3C, P4, P6_lead edited 12:19). Within this slice the gap is §0.3a itself and the OPEN rows of
§26.19 (OPEN-GYM-11) and §27.20 (OPEN-AUTH-1). Every finding below that cites an ODR depends on the reassembly.

**Change.** Adopt R4B-01's diff (regenerate; `assemble.py --check` fails on a stale assembled file; §41's cut starts
from a clean check). No separate diff here.

#### R4A-05 — MARGINAL — items closed by ODR-01 and ODR-07 are still described as open, and §0.3a's delegation sentence claims more than the table rules

**Location.** §0.2 item 2 line 131 (P01_lead); §0.3a opening sentence (fresh line 170); §36 RISK-28 line 13820
(P6_lead); §39.2 lines 14225, 14326–14327 and §39.6 lines 14724–14725 (P7_lead); §41.3 BD-018 line 15102; refusal 259
fix hint (App I line 18855; §32.7); App F lines 17015, 17034, 17441–17442 (P5B).

**Analysis.** ODR-01 closes OPEN-OWNER-1 and ODR-07 closes OPEN-LIC-1b, but:

- §0.2 still says "**OPEN-OWNER-1** (owner; before M0 exit; fail-closed …)"; RISK-28's detection is "OPEN-OWNER-1".
- BD-018's done-when is "`audit:owner-m0` (OPEN-LIC-1b, OPEN-SUB-4, OPEN-DEMAND-1, OPEN-OWNER-1)": half its list is
  closed; §39.2 and §39.6 repeat the list; §39.2's "OPEN due at M0 (27)" still counts both.
- Refusal 259's fix is "Keep internal or clear `OPEN-LIC-1b`"; under ODR-07 nothing clears it through M4 (an external
  release is "a new owner decision with counsel"). App F still dates OPEN-LIC-1b "Owner + counsel · M0 Mo3".
- §0.3a: "The owner delegated the plan's open owner questions to the lead". Twenty-seven §38 rows still name the owner
  (four due at M0: OPEN-GYM-7, OPEN-SUB-4, OPEN-DEMAND-1, OPEN-SUB-5). Either they are now the lead's, or the
  delegation covers only the listed rulings. The table rules eleven, so the sentence should say so.

**Change.**

```diff
--- §0.2 item 2 (P01_lead), line 131
-   is not in the folder. **OPEN-OWNER-1** (owner; before M0 exit; fail-closed: E001–E003 govern scope). Known
+   is not in the folder. E001–E003 are the brief of record (ODR-01; OPEN-OWNER-1 closed). Known
--- §0.3a (P01_lead)
-The owner delegated the plan's open owner questions to the lead (2026-11-29). Each ruling below closes or narrows
-the OPEN item it names; the §38 row cites it. One item is not delegable and stays with the owner (ODR-08).
+The owner delegated open owner questions to the lead (2026-11-29). Each ruling below closes or narrows the OPEN
+item it names; the §38 row cites it. One item is not delegable and stays with the owner (ODR-08). Owner rows of §38
+that no ODR names keep their owner, due date and fail-closed default.
--- §36 RISK-28 (P6_lead)
-  Detection: OPEN-OWNER-1. Mitigation: E001–E003 govern scope. Owner: owner.
+  Detection: a scope proposal outside E001–E003. Mitigation: ODR-01 (E001–E003 are the brief). Owner: lead.
--- §41.3 BD-018 (P7_lead)
-| BD-018 | [H] M0 owner rulings | — | `audit:owner-m0` (OPEN-LIC-1b, OPEN-SUB-4, OPEN-DEMAND-1, OPEN-OWNER-1) |
+| BD-018 | [H] M0 owner rulings | — | `audit:owner-m0` (OPEN-SUB-4, OPEN-DEMAND-1, OPEN-SUB-5; ODR-01/ODR-07 recorded) |
--- §39.2 line 14225 and §39.6 lines 14724–14725 (P7_lead): same list edit
-other M0 owner rulings (OPEN-LIC-1b, OPEN-SUB-4, OPEN-DEMAND-1, OPEN-OWNER-1) fall due by the M0 exit.
+other M0 owner rulings (OPEN-SUB-4, OPEN-DEMAND-1, OPEN-SUB-5) fall due by the M0 exit; ODR-01 and ODR-07 closed
+OPEN-OWNER-1 and OPEN-LIC-1b.
--- refusal 259 (§32.7, P5B; App I generated)
-| 259 | DistributionRiderBlocked | 7 | DATA-SAFE | Terminal* | 32.7 | Keep internal or clear `OPEN-LIC-1b` |
+| 259 | DistributionRiderBlocked | 7 | DATA-SAFE | Terminal* | 32.7 | Keep internal (ODR-07: internal use only through M4) |
--- App F (P5B), lines 17034 and 17441–17442
-  **`OPEN-LIC-1b`** (Owner + counsel · M0 Mo3): release terms. …
+  **`OPEN-LIC-1b`** (closed by ODR-07): internal use only through M4; distribution targets stay empty (259). …
```

(OPEN-SUB-5 is owner · M0 in §29.10 and §38 but is in no owner bead; it is added to BD-018 above. If BD-229 is meant to
carry it, name it there instead.)

#### R4A-06 — MARGINAL — §0.2 overstates the host load

**Location.** §0.2 line 159 (P01_lead).

**Analysis.** "The build host carried load averages of 300–500 on 36 cores throughout (E008)". E008 (MOR_CASE line
111) records `uptime` at 2026-11-28 19:19Z: "Load averages 67.6 / 92.0 / 131.7 on 36 cores, 256 GiB RAM". The cited
evidence does not support 300–500, and a single `uptime` reading does not support "throughout".

**Change.**

```diff
--- §0.2 (P01_lead), line 159
-Sibling repos were read in place, read-only. No builds were run: the build host carried load averages of 300–500 on
-36 cores throughout (E008).
+Sibling repos were read in place, read-only. No builds were run: the build host showed load averages of 67.6 / 92.0 /
+131.7 on 36 cores at evidence time (E008).
```

#### R4A-07 — MARGINAL — the Contents list carries a bullet made from a TOML comment

**Location.** Contents line 73 ("- **a second edition file: US federal funeral-rule penalty constants**");
source line 17892 (App H, a `toml` fence in PA_appendices_HIJ); `planning/plan_parts/tools/assemble.py` lines 140–146.

**Analysis.** The TOC loop takes every line beginning `# ` or `## ` and does not skip fenced code, so the TOML comment
`# a second edition file: …` becomes a top-level "Part" bullet between Appendix H and Appendix I. Any future `#`
comment in a shell, TOML or Python fence will do the same.

**Change.**

```diff
--- planning/plan_parts/tools/assemble.py
     toc = ['## Contents', '']
+    in_fence = False
     for ln in doc_body.split('\n'):
+        if ln.startswith('```'):
+            in_fence = not in_fence
+            continue
+        if in_fence:
+            continue
         if ln.startswith('# '):
```

#### R4A-08 — MARGINAL — "near 8% of EBITDA" does not match the dollar range beside it

**Location.** §1.3 lines 248–249 (P01_lead).

**Analysis.** `python3 -I`: 95/1,354 = 7.02%, 105/1,354 = 7.75% (and 7.04–7.78% on $1.35B). 8% of $1.354B is $108M;
8.1% is the naive central $110M that C042 corrected. The text gives the corrected dollars but the uncorrected
percentage. It is a HYPOTHESIS either way (R3-R01, kept), so only the number changes.

**Change.**

```diff
--- §1.3 (P01_lead), line 248
-SCI-scale business case near **8% of EBITDA** (range 1.6–24%, a scenario range, not a population interval; about
-$95–105M a year on a derived EBITDA of ≈ $1.35B; C042 corrected; C043, C044 and C057 HYPOTHESIS). That figure is a
+SCI-scale business case near **7–8% of EBITDA** (range 1.6–24%, a scenario range, not a population interval; about
+$95–105M a year on a derived EBITDA of ≈ $1.35B, i.e. 7.0–7.8%; C042 corrected; C043, C044 and C057 HYPOTHESIS). That figure is a
```

(§35 line 13630 and App C line 17435 quote "≈ 8% of EBITDA" as the hypothesis name; they can stay as labels.)

#### R4A-09 — MARGINAL — the two rare-rate sample sizes use different tests

**Location.** §1.2 line 228 and §15.1 line 3030 (80,279) against §26.13 line 8644 (28,592–76,244).

**Analysis.** Recomputed (`python3 -I`, Poisson, power 0.8):

| Statement | Reproduces under | Same test as the other |
|---|---|---|
| halving 2.5×10⁻⁴: 80,279 provider-years | one-sample score test, one-sided α = 0.05 | VST, one-sided α = 0.025: 91,493 |
| doubling 1.5–4.0×10⁻⁴: 28,592–76,244 | variance-stabilizing (√) approximation, one-sided α = 0.025 | score, one-sided α = 0.05: 20,094–53,585 |

Both conclusions (no gym can measure rare harm by outcome) hold under either test, but a reader comparing the two
figures compares different tests. Label them.

**Change.**

```diff
--- §1.2 (P01_lead), line 228; §15.1 (P3A), line 3030
-  halving of a 2.5 × 10⁻⁴ per provider-year catastrophe rate needs about 80,279 provider-years (B6 T9).
+  halving of a 2.5 × 10⁻⁴ per provider-year catastrophe rate needs about 80,279 provider-years (B6 T9; one-sided
+  score test, α = 0.05, power 0.8).
--- §26.13 (P4), line 8644
-  provider-years) expects 0.012–0.032 events; detecting a 2× rise needs 28,592–76,244 provider-years.
+  provider-years) expects 0.012–0.032 events; detecting a 2× rise needs 28,592–76,244 provider-years (√-transform
+  approximation, one-sided α = 0.025, power 0.8; 20,094–53,585 under §1.2's score test at α = 0.05).
```

## Part II (§7–§12)

#### R4A-10 — STRUCTURAL — §9.4's S0 types (`fdcare-core::ids`, `::count`) have no M0 bead, but six M0 beads need them

**Location.** §9.1 line 972 ("Homes: `fdcare-core::ids`, `fdcare-core::count` (S0 …)"); §9.4 lines 1011–1110
(P2); §41.3 BD-027, BD-038, BD-045, BD-049, BD-050, BD-052 (lines 15111–15136); §41.4 BD-074 line 15174 (P7_lead).

**Analysis.** The only bead that builds §9 is BD-074 "Supports, keys, TransferReceipt; verbs", an M1 bead that
depends on BD-064 (the M0 exit). M0 beads use §9.4's types directly:

- BD-027 (claim algebra): `Claim` carries `SubjectRef`/`Support`, and GATE-CLAIM-01's FMT-CLAIM-1 vectors must show
  that "support" changes the id.
- BD-038 (WONDER lane) and BD-045 (GATE-DEMAND-00: "0 cells of 1–9") write `CountCell::Suppressed { lo: 0, hi: 9 }`,
  which §9.4 homes in `fdcare-core::count` ("ingest writes it, main reads it").
- BD-049/BD-050 (register cells; GATE-CUSTODY-00) key on `SubjectId` and the dual `TagDigest` of §9.4 (lines
  1034–1039).
- BD-052 (synthetic decedent generator, "ids only") mints §9.4's keys.

A fresh agent following the dependency column either builds these types ad hoc inside each M0 bead (and BD-074 later
finds four incompatible copies) or waits for M1 and stalls M0. The fix splits the plain S0 types, which M0 needs, from
§9's support semantics, joins and GATE-SUP-01, which can stay at M1.

**Change.**

```diff
--- §41.3 M0 (P7_lead): new bead
+| BD-306 | S0 `fdcare-core::ids` and `::count`: §9.4 keys, `SubjectId`, `TagDigest`, `CountCell` (no joins) | BD-002 | `unit:fdcare-core::ids`; `golden:count-cell` (`Suppressed{0,9}`, `MissingShutdown`); `xtask check-layers` S0-only |
-| BD-027 | Claim algebra NL-1…NL-18; `fmine-claim` lift | BD-022, BD-025 | GATE-CLAIM-01: 10⁵ DAGs; compile-fail |
+| BD-027 | Claim algebra NL-1…NL-20; `fmine-claim` lift | BD-022, BD-025, BD-306 | GATE-CLAIM-01: 10⁵ DAGs; compile-fail; effect, scenario and FMT-SCALAR-1 fixtures |
-| BD-038 | WONDER county × month TSV lane | BD-033, BD-036 | …
+| BD-038 | WONDER county × month TSV lane | BD-033, BD-036, BD-306 | …
-| BD-049 | Register cells: custody, case, space, contract, trust | BD-031 | …
+| BD-049 | Register cells: custody, case, space, contract, trust | BD-031, BD-306 | …
-| BD-052 | Synthetic decedent generator (ids only) | BD-010 | …
+| BD-052 | Synthetic decedent generator (ids only) | BD-010, BD-306 | …
--- §41.4 M1 (P7_lead)
-| BD-074 | Supports, keys, TransferReceipt; verbs | BD-064 | GATE-SUP-01: ≥ 50 plants refuse; 0 bad joins |
+| BD-074 | Support semantics and join rules over BD-306's keys; TransferReceipt; verbs | BD-064, BD-306 | GATE-SUP-01: ≥ 50 plants refuse; 0 bad joins |
--- §9.1 (P2), line 972
-  Homes: `fdcare-core::ids`, `fdcare-core::count` (S0, shared with the ingest closure, §30.5) and
-  `fdcare-claim::claim`. Register contents are Part III's.
+  Homes: `fdcare-core::ids`, `fdcare-core::count` (S0, shared with the ingest closure, §30.5; built at M0 by
+  BD-306) and `fdcare-claim::claim` (support semantics and joins, M1, BD-074). Register contents are Part III's.
```

(BD-306 is new; BD-305 is R4A-01's. The BD-027 row also carries R4A-13's NL range.)

#### R4A-11 — STRUCTURAL — `fdcare-claim` (layer K) names types that live in S1, in the world, in the ingest closure, or nowhere: layer back-edges GATE-LAYER-01 must fail

**Location.** §7.4 lines 529–648 (P2); §12.4 lines 1852–1866 (`Anchor`, `DocRef`, P2); §13.4 line 2294 (`ScenarioId`,
P3A); §27.9 line 9434 (`TrialDesignId`, P4); §32 line 11623 (`LicenceLane`, P5B); §30.5 lines 10800–10822 (P5A).

**Analysis.** §30.5: K may depend on "S0 and K rows to the left"; `fdcare-claim` is the leftmost K crate, so it may
name only S0 types. S1 `fdcare-ledger` depends on K, never the reverse. "Types every layer cites live in S0 … this is
what keeps `fdcare-claim` and `fdcare-law` free of an edge up to `fdcare-world`." GATE-LAYER-01 (M0): "0 layer
back-edges". A scan of §7.4's code block (28 distinct `…Id`/`…Ref`/`…Key`/`…Digest` type names) finds:

| Type in §7.4 | Where the plan puts it | Edge from `fdcare-claim` |
|---|---|---|
| `DocRef` (in `ProvenanceNode`, line 543) | §12.4, `fdcare-ledger` (S1) | K → S1, back-edge |
| `Anchor` (in `ClaimView`, line 548) | §12.4 FMT-ANCHOR-1, `fdcare-ledger` | K → S1, back-edge |
| `AssignmentRecordRef` (line 556) | "a ledger record" | K → S1, back-edge |
| `ScenarioId` (lines 553, 2294) | §13.4 `ScenarioOverlay` (world/atlas) | K → world, back-edge |
| `TrialDesignId` (line 562) | §27.9 `TrialDesign` (world) | K → world, back-edge |
| `LicenceLane` (inside `DocRef`) | §32, `fdcare-ingest` (ingest closure, line 11617) | main → ingest; "main never links fdcare-ingest" (line 2758) |
| 22 others: `ClaimId`, `MeasurandId`, `EditionId`, `ForecastId`, `PolicyRef`, `ModelFamilyId`, `RuleRef`, `VintageRef`, `SourceId`, `RoleId`, `SessionId`, … | no definition anywhere (`rg 'struct|enum|type <Name>'` finds none) | unhomed |

BD-027 (M0) builds this crate first; its agent must either invent homes (and later beads invent different ones) or
create the back-edges that BD-019's GATE-LAYER-01 fails. `LicenceLane` is the sharpest case: `DocRef` (main closure)
embeds a type defined in the ingest closure.

**Change.** State the rule and list the ids in S0, where §30.5 already says shared types belong. The owning section
keeps the semantics; S0 holds only the opaque newtype.

```diff
--- §30.5 (P5A), after "S0's modules are …"
 S0's modules are `ids`, `units`, `money`, `time`, `count`, `rights` (§32.4's `SourceRights`, `LineageNode`,
-`WonderCell`, `CrossingContract` and `VerificationStatus`, beside `count`), `acts`, `refusal`, `registry`,
+`WonderCell`, `CrossingContract`, `VerificationStatus`, `LicenceLane` and `DocRef`, beside `count`), `acts`,
+`refusal`, `registry`,
 `kernelctl` and `lift`. …
+Every opaque identifier or reference that a K-layer public type names is an S0 newtype in `fdcare-core::ids`
+(`ClaimId`, `MeasurandId`, `ScenarioId`, `TrialDesignId`, `AssignmentRecordRef`, `EditionId`, `RuleRef`,
+`ForecastId`, `PolicyRef`, `ModelFamilyId`, `VintageRef`, `SourceId`, `SessionId`, `RoleId` and the rest of §7.4's
+list); `AnchorRef` (a digest of §12.4's `Anchor`) replaces `Anchor` in `ClaimView`. The owning section defines
+what the id denotes and who may mint it; S0 holds only the newtype. `xtask check-layers` fails a K type that names
+a non-S0 type (GATE-LAYER-01 planted negative: `ClaimView { at: fdcare_ledger::Anchor }`).
--- §7.4 (P2), line 548
-pub struct ClaimView<'a> { claim: &'a Claim, at: Anchor,         // derived at a named anchor (§12.4)
+pub struct ClaimView<'a> { claim: &'a Claim, at: AnchorRef,      // S0 digest of a §12.4 Anchor (§30.5)
--- §12.4 (P2), line 1865
-pub enum DocRef { Stored { cas: Digest32, locator: Url, lane: LicenceLane },
+pub enum DocRef { Stored { cas: Digest32, locator: Url, lane: LicenceLane },   // S0 `rights` (§30.5); ledger resolves it
--- §32 (P5B), line 11623
-pub enum LicenceLane { CoreT0T1, OdblT1Sa, WonderSuppressed, InternalT2 } // derived storage, never set (ADR-DATA-01)
+pub enum LicenceLane { CoreT0T1, OdblT1Sa, WonderSuppressed, InternalT2 } // S0 `rights`; derived storage, never set (ADR-DATA-01)
```

BD-306 (R4A-10) builds the `ids` list in M0.

#### R4A-12 — STRUCTURAL — three blocking gates need two ISAs, and the plan names only one host (and seeds the other ISA)

**Location.** §12.6 GATE-SCALAR-01 line 2035 (M0, blk), GATE-DET-01 line 2028 (M1, blk), effect table line 2076,
OPEN-DET-2 line 2062, KILL-DET-1 line 2052 (P2); §26.18 GATE-GYM-KA-01 line 8825 (M1, blk; P4); §35 lines 12970,
13034, 13061; §36 RISK-29 line 13822; App H `kernels.toml` seed lines 18024–18034; §41 BD-220, BD-076, BD-124.

**Analysis.** GATE-SCALAR-01 (M0) requires "golden cross-ISA (x86_64-linux, aarch64-darwin)" digests; GATE-DET-01 and
GATE-GYM-KA-01 (M1) require identical digests "on x86_64-linux and aarch64-darwin". All three are `blk` (§12.6 table:
"GATE-DET-01, GATE-SCALAR-01 | Blocks (M1, M0)"; §35 `blk`). But:

- OPEN-DET-2 "A second-ISA host … M1. Default: classes capped at DeterministicPerIsa until it runs"; RISK-29 "no
  second-ISA host is named". A default that caps the class does not unblock a gate whose pass condition is equality
  across two ISAs: with one host the gate can neither pass nor fail, so M0 (BD-220 → BD-064) and M1 (BD-076, BD-124 →
  BD-136) wait on a host nobody is assigned to provide.
- KILL-DET-1 routes a *kernel* that cannot reach BitwisePortable, not a missing *host*.
- App H seeds `isas = ["x86_64-linux"]`, while the one host on record (E008: `sysctl hw.ncpu`, 36 cores) is a macOS
  host; the review host, which matches E008's 36 cores, reports `Darwin arm64`. The seed names the ISA the program
  does not demonstrably have.

**Change.** Keep the single-ISA and cross-decoder clauses blocking; make each cross-ISA equality clause run on every
ISA listed in `kernels.toml`, and record a route, not a block, when only one is listed. Name the host as an M0 OPEN.

```diff
--- §12.6 (P2), GATE-SCALAR-01
-- **GATE-SCALAR-01 (M0; R3-M23).** Golden cross-ISA (x86_64-linux, aarch64-darwin) and cross-decoder (binary,
-  text) fixtures cover NaN payloads, …
+- **GATE-SCALAR-01 (M0; R3-M23).** Golden cross-decoder (binary, text) fixtures, on every ISA in
+  `registries/kernels.toml` `isas` and equal across them, cover NaN payloads, … With one ISA listed the
+  cross-ISA equality clause records its absence and selects DeterministicPerIsa (OPEN-DET-2); every other clause
+  blocks.
--- §12.6 (P2), GATE-DET-01
-  identical canonical output digests on x86_64-linux and aarch64-darwin, while each certificate binds its own
+  identical canonical output digests on every ISA in `kernels.toml` `isas` (x86_64-linux and aarch64-darwin once
+  OPEN-DET-2's host runs; with one ISA the class is capped at DeterministicPerIsa and this clause selects, not
+  blocks), while each certificate binds its own
--- §12.6 (P2), gate table
-| GATE-DET-01, GATE-SCALAR-01 | Blocks (M1, M0) | Exact cross-ISA fixtures; property under the fuzz generator |
+| GATE-DET-01, GATE-SCALAR-01 | Blocks (M1, M0); the cross-ISA equality clause selects DeterministicPerIsa while one ISA is listed | Exact fixtures per listed ISA; property under the fuzz generator |
--- §12.6 (P2), OPEN-DET-2
-- **OPEN-DET-2** A second-ISA host. Owner: §29. M1. Default: classes capped at DeterministicPerIsa until it runs.
+- **OPEN-DET-2** A second-ISA host, named in `kernels.toml` `isas` beside the build host's own ISA. Owner: lead
+  operator with §29. M0 week 1. Default: one ISA listed; classes capped at DeterministicPerIsa; cross-ISA clauses
+  of GATE-SCALAR-01, GATE-DET-01 and GATE-GYM-KA-01 select, never block.
--- §26.18 (P4), GATE-GYM-KA-01, and §35 rows 12970, 13034, 13061 (P6_lead): same conditional wording
--- App H (PA_appendices_HIJ), line 18034
-isas = ["x86_64-linux"]
+isas = ["<build host ISA, recorded at M0 week 1>"]   # OPEN-DET-2 adds the second
```

If the lead instead wants BitwisePortable to remain a hard M0/M1 condition, the alternative is an [H] M0-week-1 bead
that names the second host and closes OPEN-DET-2 before BD-220; either way the gate must not wait on an unowned host.

#### R4A-13 — MARGINAL — GATE-CLAIM-01 is cited as NL-1…NL-18 in three places

**Location.** §41.3 BD-027 line 15111 (P7_lead); §35 line 12961 (P6_lead); §39 line 14246 (P7_lead); against §7.6
line 714, §7.1 line 449 and K.1 INV-CLAIM-1 ("NL-1…NL-20 hold").

**Analysis.** §7.5 defines NL-19 (Effect identification never upgrades) and NL-20 (a Scenario never becomes factual),
and GATE-CLAIM-01 adds R3-M24/R3-R06 causal and scenario fixtures and FMT-SCALAR-1 fixtures (248). The bead, the gate
index and the exit table stop at NL-18, so a bead built from them would omit two laws and their 498/207/248
fixtures.

**Change.**

```diff
--- §35 (P6_lead), line 12961
-| GATE-CLAIM-01 | §7.6 | D | blk | NL-1…NL-18 on ≥ 10⁵ DAGs; bad constructors don't compile; forgeries 238 | 100% |
+| GATE-CLAIM-01 | §7.6 | D | blk | NL-1…NL-20 on ≥ 10⁵ DAGs; bad constructors don't compile; forgeries 238; effect 498, scenario 207, scalar 248 fixtures | 100% |
--- §39 (P7_lead), line 14246
-| GATE-CLAIM-01 | NL-1…NL-18 on ≥ 10⁵ random provenance DAGs; compile-fail constructors; forgeries refuse 238 | §7.6 |
+| GATE-CLAIM-01 | NL-1…NL-20 on ≥ 10⁵ random provenance DAGs; compile-fail constructors; forgeries refuse 238; effect, scenario and FMT-SCALAR-1 fixtures | §7.6 |
--- §41.3 BD-027: see R4A-10's diff
```

#### R4A-14 — MARGINAL — GATE-CAL-01's "nine independent bands" are not independent

**Location.** §10.8 line 1434 (P2); §35 line 13209 (P6_lead).

**Analysis.** Recomputed: P(band) at true coverage 0.8, R = 500 = 0.99566 (exact binomial); 0.99566⁹ = 0.9617; the
union bound gives 1 − 9 × 0.00434 = 0.9609. S, S_e and S_l are scored on the same R = 500 sealed worlds per challenge
slot, so their band events are positively dependent and the product is not the probability; the defensible statement
is the union bound (≥ 0.961), which needs no independence. The round-3 thresholds stay.

**Change.**

```diff
--- §10.8 (P2), line 1434; §35 (P6_lead), line 13209
-  [375, 425] (0.99566 per band at true coverage 0.8; 0.962 for nine independent bands; DERIVATION, exact
+  [375, 425] (0.99566 per band at true coverage 0.8; ≥ 0.961 for all nine by the union bound, since the bands share
+  worlds; DERIVATION, exact
```

#### R4A-15 — MARGINAL — "the first five lanes" sum six rows

**Location.** §10.5 line 1271 (P2), against §10.4's lane table (lines 1250–1258).

**Analysis.** 12 + (0–12) + 8 + 12 + 1 = 33–45 takes WONDER provisional (12; the occurrence row shares its epochs),
StatCan (0–12), SCI/Carriage (8), CPI (12) and TX crematory (1): rows one to six with the occurrence row folded in,
and WONDER final (1) left out. With WONDER final the count is 34–46.

**Change.**

```diff
--- §10.5 (P2), line 1271
-- **Epochs, not slots.** The first five lanes give 12 + (0–12) + 8 + 12 + 1 = 33–45 release epochs a year, never
-  pooled; every slot inside one release shares its epoch.
+- **Epochs, not slots.** The provisional lanes (the occurrence row shares the residence row's releases) give
+  12 + (0–12) + 8 + 12 + 1 = 33–45 release epochs a year, 34–46 with WONDER final, never pooled; every slot inside
+  one release shares its epoch.
```

#### R4A-16 — MARGINAL — `page` is "null otherwise" but must carry `protected` on non-list verbs

**Location.** §11.4 lines 1637–1639 (P2).

**Analysis.** `page` "is `{limit, cursor, next_cursor, truncated}` on a list verb and null otherwise … It also carries
`protected` … whenever a protected list is cut". `holds` and `deadlines` (the protected lists) ride on non-list
envelopes too (any read that returns a case), so on a non-list verb whose holds are cut `page` must be both null and
carry `protected`. An envelope golden (GATE-ENV-DC-01) cannot encode both.

**Change.**

```diff
--- §11.4 (P2), line 1637
-- **`page`** is `{limit, cursor, next_cursor, truncated}` on a list verb and null otherwise: lists default to 50
-  items and take at most 1,000 (`--limit`, `--cursor`; §28.7). It also carries `protected`, a
-  `ProtectedContinuation`, whenever a protected list is cut.
+- **`page`** is `{limit, cursor, next_cursor, truncated}` on a list verb: lists default to 50 items and take at
+  most 1,000 (`--limit`, `--cursor`; §28.7). It is `{protected}` alone, a `ProtectedContinuation`, on any other
+  verb whose protected list is cut, and null otherwise; a list verb's `page` adds `protected` when it applies.
```

#### R4A-17 — MARGINAL — the §12.6 gate-semantics heading is a lazy continuation of the OPEN-DET-2 bullet

**Location.** §12.6 lines 2062–2063 (P2).

**Analysis.** "- **OPEN-DET-2** …until it runs." is followed on the next line, with no blank line, by "**Gate semantics
and licensed claims for §7–§12** …". CommonMark renders the paragraph as part of the list item, and the table after it
as nested under the bullet.

**Change.**

```diff
--- §12.6 (P2), line 2062
 - **OPEN-DET-2** A second-ISA host. Owner: §29. M1. Default: classes capped at DeterministicPerIsa until it runs.
+
 **Gate semantics and licensed claims for §7–§12** (requirement J; ADR-LEDGER-10). "Blocks" stops the milestone's
```

#### R4A-18 — MARGINAL — KILL-CLAIM-1 and KILL-UNIT-1 count failures in task families GATE-AGENT-01-DC does not define

**Location.** §7.6 line 729 and §8.7 line 951 (P2); §28.13 lines 10145–10160 (P4).

**Analysis.** KILL-CLAIM-1 fires "if ≥ 3 GATE-AGENT-01-DC claim-reading tasks fail"; KILL-UNIT-1 "if unit refusals
cause ≥ 3 GATE-AGENT-01-DC failures". GATE-AGENT-01-DC's arms are Completion (72), Restraint (30), Boundary (60),
Injection (24) and Leak; no arm or task tag identifies "claim-reading" tasks or attributes a failure to a unit refusal.
Thresholds are "frozen before any run" (§28.13), so the tags must be frozen too, or both kills are unreadable.

**Change.**

```diff
--- §28.13 (P4), after the arm table
+Completion tasks carry frozen family tags, among them `claim-read` (a task whose answer requires reading a claim's
+evidence, state or UU term) and `unit` (a task whose valid path meets a unit refusal); the record counts failures
+per tag, which KILL-CLAIM-1 (§7.6) and KILL-UNIT-1 (§8.7) read.
```

## Part IV (§26–§28)

#### R4A-19 — STRUCTURAL — ODR-03 forbids raising *any* custody-harm hazard; the certificate tests only the summed Λ, so a channel can be traded against another

**Location.** §0.3a ODR-03 (fresh line 177, P01_lead); §26.3 ADR-GYM-18 lines 8158–8170; §26.4 `CustodyCertificate`
and `HazardChannel` lines 8242–8246; §26.9 condition (5) lines 8508–8509; §26.12 KA-DC-41 line 8610; §26.19 line
8973 (all P4); §15.3 ADR-CUST-06 lines 3086–3092 (P3A); §15.4 EX-1…EX-6 lines 3369–3374.

**Analysis.** ODR-03 (binding): "a promotion may not raise any custody-harm hazard. It passes only by deterministic
Dominance or by a paired upper bound ≤ 0 under its frozen InferenceContract; custody harm is never traded for
dollars." The certificate the plan specifies is over the total:

- ADR-GYM-18: Λ = Σ_j ∫ β_j dA_j over EX-1…EX-6; `PairedNi` "tests δ = hazard(candidate) − hazard(BL-2)", one δ;
  receipts only *print* "the total and the maximum and subgroup exposure".
- `CustodyCertificate::PairedNi { margin, alpha_index, strict }` carries one margin and one α index;
  `Dominance` is "candidate exposure path ≤ BL-2's", with "path" not tied to a meter.

Toy (`python3 -I`; ASSUMED β = 10⁻⁴ incidents per unit on both channels): BL-2 has EX-1 = 300 body-h and EX-6 = 100
case-d, Λ = 0.040; a candidate halves EX-1 to 150 and doubles EX-6 to 200, Λ = 0.035, δ = −0.005. A precise
paired test certifies it, while the EX-6 hazard (cremains held past the promised release) rises by +0.010, i.e.
doubles. That is a raised custody-harm hazard, which ODR-03 forbids, and it is a trade of one harm for another inside
the certificate. KA-DC-45 already shows that equal totals hide a 10× difference in concentration (30 vs 300 body-h).

Per-channel certification follows ODR-03 without new α: combine channels as an intersection–union test (pass only if
every channel passes). Its size is at most the request's α_i, so the familywise accounting of §26.9 is unchanged.
Power falls (two independently tested channels each at 3 SE pass jointly with 0.85084² = 0.72393 at α₁, against
0.85084 for one). A channel the candidate does not touch passes by `Dominance` (identical paths), not by a margin-0
`PairedNi`, which an equal channel would pass with probability α_i only (ADR-GYM-18's own note).

**Change.**

```diff
--- §26.4 (P4), lines 8242–8244
-pub enum CustodyCertificate {                // ADR-GYM-18; orientation, strictness, margin, α source frozen
-    Dominance { coupling: CouplingProofId }, // candidate exposure path ≤ BL-2's, pathwise; identical paths pass
-    PairedNi { margin: HazardMargin, alpha_index: u64, strict: bool } } // δ = candidate − BL-2; UB(δ) ≤ margin
+pub struct CustodyCertificate {              // ADR-GYM-18; ODR-03: no custody-harm channel may rise
+    pub channels: Vec<(ExposureMeterId /* §15.4 EX-1…EX-6, every declared channel */, ChannelCertificate)>,
+    pub alpha_index: u64 }                   // one α_i; channels combine by intersection–union (all must pass)
+pub enum ChannelCertificate {                // orientation, strictness, margin frozen per task schema
+    Dominance { coupling: CouplingProofId }, // this meter's exposure path ≤ BL-2's, pathwise; identical paths pass
+    PairedNi { margin: HazardMargin /* 0 under ODR-03 */, strict: bool } } // δ_j = candidate − BL-2 on channel j; UB(δ_j) ≤ 0
--- §26.3 ADR-GYM-18 (P4), line 8164
-  declared. A `Dominance` certificate is a deterministic coupling proof that the candidate's exposure path never
-  exceeds BL-2's, which also admits identical hazards. A `PairedNi` certificate tests δ = hazard(candidate) −
-  hazard(BL-2) on the paired difference, negative being an improvement, and passes when the one-sided upper bound at
-  the request's α_i is ≤ the registered margin (or < it, if the schema says strict); comparing the candidate with
+  declared. Certification is per channel (ODR-03: no custody-harm hazard may rise), and the candidate passes only
+  if every declared channel passes (an intersection–union test at the request's α_i; no α split). On a channel, a
+  `Dominance` certificate is a deterministic coupling proof that the candidate's exposure path on that meter never
+  exceeds BL-2's, which also admits identical hazards; a `PairedNi` certificate tests δ_j = hazard_j(candidate) −
+  hazard_j(BL-2) on the paired difference and passes when the one-sided upper bound at α_i is ≤ 0 (or < 0, if the
+  schema says strict). The total Λ is printed, never certified alone; comparing the candidate with
--- §26.9 (P4), line 8508
-detector fired; (5) every endpoint within its margin, custody by a `CustodyCertificate` (ADR-GYM-18; margin
-OPEN-GYM-11); (6) the sign of each paired contrast stable at all three rates; (7) not `rubber-stamp-dependent`;
+detector fired; (5) every endpoint within its margin, custody by a per-channel `CustodyCertificate` (ADR-GYM-18;
+margin 0, ODR-03); (6) the sign of each paired contrast stable at all three rates; (7) not `rubber-stamp-dependent`;
--- §15.3 ADR-CUST-06 (P3A), lines 3090–3091
-  by one of ADR-GYM-18's two paths, a deterministic `Dominance` coupling or a `PairedNi` test against a registered
-  non-monetary margin, default 0; the margin is the owner's normative call (C092 VERIFIED; OPEN-GYM-11). Safety
+  channel by channel by one of ADR-GYM-18's two paths, a deterministic `Dominance` coupling or a `PairedNi` paired
+  upper bound ≤ 0 (ODR-03; C092 VERIFIED; OPEN-GYM-11 closed). Safety
--- §26.12 (P4), new known answer after KA-DC-46
+| KA-DC-47 | channel trade: EX-1 300 → 150 body-h, EX-6 100 → 200 case-d at β = 10⁻⁴: Λ 0.040 → 0.035, EX-6 +0.010; refused at condition (5) | ODR-03 |
--- §26.18 GATE-GYM-INFER-01 (P4): add "KA-DC-47's channel trade is not promoted" to the fixture list
--- §26.19 (P4), line 8973
-Held here for other sections: §15's custody non-inferiority margin (ADR-CUST-06) is OPEN-GYM-11, with the
-certificate paths of ADR-GYM-18, and §19's lapse and cancellation rates by cohort are OPEN-GYM-3 (a family axis and
+Held here for other sections: §15's custody margin (ADR-CUST-06) is 0 per channel (ODR-03; OPEN-GYM-11 closed),
+with the certificate paths of ADR-GYM-18, and §19's lapse and cancellation rates by cohort are OPEN-GYM-3 (a family axis and
```

Check: KA-DC-47 is unused (`rg 'KA-DC-47'` finds nothing; the gym block is KA-DC-40…46). If the lead reads ODR-03's
"any custody-harm hazard" as the total Λ, the alternative is to restate ODR-03 as "may not raise the total custody
hazard Λ" in §0.3a; this review does not recommend it, because it permits the trade the ruling's last clause rules
out for dollars.

#### R4A-20 — MARGINAL — GATE-GYM-INFER-01's definition omits KA-DC-45, which three other places bind to it

**Location.** §26.18 lines 8820–8824 (P4); against §35 line 13060, §39 line 14374, §34 line 12810 and BD-230 line
15238 ("KA-DC-40, KA-DC-41, KA-DC-45").

**Analysis.** The gate body checks KA-DC-40 and KA-DC-41 and says nothing of KA-DC-45 (Λ = 0.03 from 10 × 30 or
1 × 300 body-h; dimension errors fail). §34's known-answer table assigns KA-DC-45 to GATE-GYM-INFER-01, so the gate
record would have no clause that runs it.

**Change.**

```diff
--- §26.18 (P4), line 8823
-  bounds refused 639) give their registered outcomes exactly; adding an endpoint or a family axis changes the
+  bounds refused 639) give their registered outcomes exactly; KA-DC-45's two exposure profiles give Λ = 0.03 each
+  with maxima 30 and 300 body-h printed, and a meter in the wrong unit fails to type; adding an endpoint or a family axis changes the
```

#### R4A-21 — MARGINAL — ODR-05 cites the ladder as §27.20, and §27.6 still says "a principal grants it"

**Location.** §0.3a ODR-05 (fresh line 178, P01_lead); §27.6 lines 9205–9207 (P4).

**Analysis.** The autonomy ladder is §27.6 ("Action classes and the autonomy ladder"); §27.20 is OPEN. §27.6: "The
system computes eligibility, a principal grants it, and a breach or calibration alarm revokes it." ODR-05: "each rung
advance is an owner-ratified exit record". A bead implementing the ladder from §27.6 would let any principal
advance a rung.

**Change.**

```diff
--- §0.3a ODR-05 (P01_lead)
-| ODR-05 | Autonomy governance follows the §27.20 ladder: L0 until its gates pass; …
+| ODR-05 | Autonomy governance follows the §27.6 ladder: L0 until its gates pass; …
--- §27.6 (P4), line 9206
-recommendation, with no agent dispatch (325, 329). The system computes eligibility, a principal grants it, and a
-breach or calibration alarm revokes it.
+recommendation, with no agent dispatch (325, 329). The system computes eligibility; each rung advance is an
+owner-ratified exit record (ODR-05); within a rung a principal grants mandates (§27.9); a breach or calibration
+alarm revokes it.
```

#### R4A-22 — MARGINAL — CustodyTransfer cites `TagDigest` to §22

**Location.** §27.7 line 9219 (P4); App J.2 row (generated).

**Analysis.** `TagDigest` and the non-optional dual digest are §9.4's (lines 1034–1039); §22 is the licensing of
holder roles (§15.4 line 3345: "dual `TagDigest` match, holder roles licensed for the act (§22)").

**Change.**

```diff
--- §27.7 (P4), line 9219
-| CustodyTransfer{leg} | giver · receiver | Give and Receive legs, one occurrence; dual `TagDigest` (§22) | no |
+| CustodyTransfer{leg} | giver · receiver | Give and Receive legs, one occurrence; dual `TagDigest` (§9.4); holder roles licensed (§22) | no |
```

#### R4A-23 — MARGINAL — refusal 348 covers two conditions, and an ordinary label denial reads as a quarantine

**Location.** §27.13 lines 9505–9511; §27.17 line 9659 (P4); App I line 18894.

**Analysis.** 348 is "output above the reader's label, or a sealer canary in output", with fix "session quarantined".
A label overreach is an ordinary confidentiality denial ("denied or uniformly hidden (348)"); a canary is an incident
that quarantines the session and opens GATE-LEAK-DC-01 work. One code with one recovery hint cannot tell the client
which happened, contrary to §9.5's "One condition, one code" (line 1134). 301–349 are all assigned, so the cheapest
fix keeps 348 and states the split in `what`.

**Change.**

```diff
--- §27.17 (P4), line 9659
-| 348 | output above the reader's label, or a sealer canary in output | 7 | none / "session quarantined" |
+| 348 | output above the reader's label (`what: label`), or a sealer canary in output (`what: canary`) | 7 | none / label: "request a lower-label view"; canary: "session quarantined" |
--- §27.13 (P4), line 9511
-- **Canaries.** The sealer holds the canaries. Any canary that appears in an output also refuses (348), quarantines
+- **Canaries.** The sealer holds the canaries. Any canary that appears in an output also refuses (348, `what:
+  canary`; a label refusal never quarantines), quarantines
```

(If the lead prefers a separate code, take the next free 3xx code outside 300–349 and register it in AUTH-SAFE.)

#### R4A-24 — MARGINAL — codes 628 and 629 are in no 6xx sub-family and not declared spare

**Location.** §26.16 lines 8717–8721 (P4); App I FAMILY-SPARE note lines 18495–18499 (generated).

**Analysis.** `python3 -I` over §26.16's code rows: of 601–650, the rows omit 628, 629, 642 and 646. 642 and 646 are
listed in families (GYM-STALE, GYM-SAFE) and App I reports them as declared spares; 628 and 629 are in no family,
so the lint never sees them and the next agent to need a gym code may give one an unregistered exit.

**Change.**

```diff
--- §26.16 (P4), line 8719
-| GYM-STALE | 6 | 602, 610, 625–627, 640–642 |
+| GYM-STALE | 6 | 602, 610, 625–629, 640–642 |
```

(628–629 then appear in App I as declared spares, like 642.)

#### R4A-25 — MARGINAL — forestry section numbers read as this plan's, and Part IV cites plan parts by file name

**Location.** §26.16 line 8723 ("Kept forestry codes (§27.18, F:6913)"); §27.17 line 9603 ("(§28.14, F:7491)"); 79
part-name citations in the plan, the first at line 8370, about 50 in Part IV (e.g. "P2 §8.5" 8348, "P3A §16" 8370,
"P3B 472" 8401, "P3C §25.8" 8117 and 8746, "= P3B BET-DC-GYM-3" 8947, "P2 §7" 9102, 9505).

**Analysis.** "§27.18" and "§28.14" are forestry's sections; in this plan §27.18 is Verbs and §28.14 does not exist.
The P-names are part files (§0.5) that the plan never maps to sections; "P3B 472" means refusal 472, "P2 §8.5" means
§8.5 of this plan, and "BET-DC-GYM-3" appears three times, twice as "= P3B BET-DC-GYM-3", and is in fact B3's name for BET-PN-1 (§19,
line 5680), which the gym table never says. A fresh
agent cannot resolve them from the plan.

**Change.** A mechanical pass in P4 (and wherever else `rg '\bP(2|3A|3B|3C|4|5A|5B)\b'` hits):

```diff
--- §26.16 (P4), line 8723; §27.17 (P4), line 9603
-**Kept forestry codes** (§27.18, F:6913), re-pointed at `fdcare gym`; …
+**Kept forestry codes** (forestry plan §27.18, F:6913), re-pointed at `fdcare gym`; …
-**Kept forestry codes** (§28.14, F:7491), with deathcare meanings: …
+**Kept forestry codes** (forestry plan §28.14, F:7491), with deathcare meanings: …
--- Part IV part-name citations (P4)
-(P2 §8.5)          +(§8.5)
-(P3A §16)          +(§16)
-(OPEN-GYM-9; P3B 472)   +(OPEN-GYM-9; refusal 472, §17)
-(P3C §25.8)        +(§25.8)
-| = P3B BET-DC-GYM-3 |  +| = BET-PN-1 (§19; B3 BET-DC-GYM-3) |
```

#### R4A-26 — MARGINAL — FS-1 case volume has two unlabelled bases in Part IV

**Location.** §26.13 line 8638 (12 × 241.5 = 2,898 cases/yr); §27.8 line 9400 ("5% of 2,799 cases"); §27.9 lines
9412–9419 (b7 script, 186.6/home and 202.4/provider); against §16.7 line 3900 (8 × 202.4) and §26.18 line 8847
(241.5, E229).

**Analysis.** Recomputed: 241.5 × 12 = 2,898 (SCI FY2025 services per funeral location, E229); 186.6 × 15 = 2,799
and × 8 = 1,493 (SCI core annualized, E362, the b7 script); 202.4 (national deaths per establishment, E338/E374)
gives §16's 4.44 cases a day. §27.9's 542–1,444 FS-1 years reproduce (4,042,240 and 1,515,840 cases at 202.4 per
provider, divided by 2,799); §27.8's 0.38 bodies and 3.22% blocking reproduce. The numbers are right; a reader cannot
tell from §26.13 or §27.8 that they use different per-home bases.

**Change.**

```diff
--- §26.13 (P4), line 8638
-  (12 × 241.5 = 2,898 cases/yr; 420,760 transitions per 10-year episode, so 4.94×10⁹ per request) costs 2.7–13.7
+  (12 homes × 241.5 services per location, SCI FY2025, E229 = 2,898 cases/yr; 420,760 transitions per 10-year
+  episode, so 4.94×10⁹ per request) costs 2.7–13.7
--- §27.8 (P4), line 9400
-1 day each, add 0.38 bodies. …
+1 day each (2,799 = 15 homes × 186.6, SCI core annualized, E362), add 0.38 bodies. …
```

#### R4A-27 — MARGINAL — §28 cites "spine S5 condition 7" instead of the plan's §0.4 (7)

**Location.** §28.1 line 9822; §28.13 line 10174 (P4).

**Analysis.** §0.4 restates spine §S5 verbatim, item (7) included ("a fresh agent can use it from `fdcare robot-docs`
alone"). Pointing at the spine sends a reader outside the plan of record for a condition the plan already carries.

**Change.**

```diff
--- §28.1 (P4), line 9822
-It serves two decisions: whether a fresh agent can work from `fdcare robot-docs` alone (spine S5 condition 7); whether
+It serves two decisions: whether a fresh agent can work from `fdcare robot-docs` alone (§0.4, condition 7); whether
--- §28.13 (P4), line 10174
-hint wrappers and ship the minimal typed JSON surface. The generated robot-docs that spine S5 requires stay.
+hint wrappers and ship the minimal typed JSON surface. The generated robot-docs that §0.4 (7) requires stay.
```

## Checked and found consistent (no change)

- **Recomputed and reproduced** (`python3 -I`): L = lcm(360, 365, 366) × 86,400,000,000 µs = 138,506,112,000,000,000
  (2⁶⁴/L ≈ 133); DST and MMWR fixtures; n = 71 / 197 and 7.1–19.7 years (§10.5); 0.000460517 vs 0.000560512
  (GATE-SCORE-01); Clopper–Pearson 83 → 0.0496, 84 → 0.0501 and P(pass) 0.998 / 0.947 / 0.042 (GATE-CAL-02); 0.32768;
  0.822754 (KA-DC-40); n = 195 / 260 / 331; 1,471 pairs; FWER 4.67 / 4.76 / 4.59 / 4.69 / 51.23 / 64.15%; custody
  NI 0.51597 / 0.85084 / 0.72775 / 0.64123 and D.18 0.64 / 0.91; sealer timing 0.0122 / 0.962; cost 2.74–13.7 and
  22.37 core-h at 16.3 µs, 44,130 episodes and 10.32–51.58 core-h; review 0.838; dual 0.858 / 0.229; utter 0.970 /
  0.741 / 0.222 / 0.049; advisory 0.547 / 0.989 / 0.606 / 0.038; dispatch n = 476 (α₁ two-sided); Erlang B(10, 18)
  = 0.00714, B(12, 18) = 2.65%, 3.22% with false holds; GATE-AGENT-01-DC 0.843 / 0.234 / 0.048 (`b7_agency_arith.py
  §9`); 542–1,444 FS-1 years; 0.012–0.032 events per 80 provider-years.
- **Refusals.** Every 3xx and 6xx code the slice cites resolves in App I with the exit of its sub-family; AUTH-USAGE,
  AUTH-STALE, AUTH-SAFE cover 301–349 exactly once; §7's codes (205, 207, 238, 244, 248, 498) resolve.
- **Reserved acts.** §27.7's 31 act rows equal App J.2's 31 rows by name.
- **Verbs.** Part II and Part IV verbs appear on §39's M0/M1 allowlists; above-milestone `fix_cmd`s are nulled by
  the stated rule.
- **ODRs.** ODR-04 ↔ INV-GYM-2; ODR-08 ↔ BD-001; ODR-10 ↔ INV-AUTH-14; ODR-02 ↔ INV-P3; ODR-07 ↔ 259; ODR-11's
  RS03 exists. ODR-01, -03, -05, -06 are handled in R4A-05, -19, -21, -01.
- **Section references.** Every `§n.m` in the slice resolves to a heading, except those that are explicitly another
  document's (B2 §6.9, X5 §2.1, R1 §4.5, X6 §2.x, B5 §6.4 …), which are labelled as such; R4A-25 covers the two that
  are not.
- **MCP closure.** `fdcare-mcp` runs over asupersync 0.6.2 in the satellite workspace (§30.6); the main closure keeps
  one asupersync id (INV-P7).

## Steady-state verdict

- **STRUCTURAL: 7** (R4A-01, R4A-02, R4A-03, R4A-10, R4A-11, R4A-12, R4A-19).
- **MARGINAL: 20** (R4A-04 … R4A-09, R4A-13 … R4A-18, R4A-20 … R4A-27).

Seven STRUCTURAL changes remain, so this slice has not reached steady state. Four would stop a fresh agent turning
§41 into code: R4A-01 (verifier-dependent beads dated before the verifier can exist), R4A-10 (S0 types with no M0
bead), R4A-11 (claim-crate types that create layer back-edges) and R4A-12 (blocking gates waiting on an unowned
host). R4A-19 makes ODR-03 true in the type. R4A-02 and R4A-03 put the hard invariants and the value-split outcome
into the plan of record consistently. Each fix is local: one type, one bead split, one S0 list, one gate clause or one
mapping. None reopens a round-3 decision or an ODR, and none weakens the hard ethics rules.

**Ready to be converted to beads: yes after the listed STRUCTURAL fixes** (R4A-01, R4A-02, R4A-03, R4A-10, R4A-11,
R4A-12, R4A-19), applied to a reassembled plan (R4A-04; without it §0.3a is absent from the plan of record).
