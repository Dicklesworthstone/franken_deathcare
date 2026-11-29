# Review round 4 — reviewer C (Part V §29–§34, Part VI §35–§38, Part VII §39–§41, Appendices A–L)

Input: `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md` (20,411 lines, read 2026-11-29). Marching order
`planning/plan_parts/MO-R4-REVIEW.md` with the slice and output path changed by the lead. Read-only; this file is
the only output. Arithmetic recomputed with `python3 -I`. Line numbers are the assembled file's at this read.

Classification: **STRUCTURAL** changes a type, contract, gate, milestone, crate boundary, bead edge or decision;
**MARGINAL** is wording, a missing cross-reference, a stale number or a local clarification. Integration defects
come first within each part; §39–§41 (bead conversion) get the most attention.



## What reproduces (checked, no change)

- **§41.8 DAG record.** Re-parsed from §41's rows with an independent script: 304 beads (M0 75, M1 99, M2 94, M3 22,
  M4 14; [H] 8, 4, 4, 5, 2), 772 edges, every bead in exactly one of the 38 work packages, roots BD-001…BD-005 and
  BD-018, no cycle, no dependency at a later milestone, and a 40-bead longest path identical to the printed one
  (11, 10, 7, 6, 6 per milestone). The eleven M2 beads with no path from BD-136 are exactly §39.1's list.
- **§35 against §39.** Every §35 gate row and its §39 row agree on milestone, effect class and owner cell, and every
  §35 gate is cited by at least one §41 bead (W2 holds).
- **Arithmetic recomputed with `python3 -I`** (all reproduce at the printed rounding): Erlang-B B(32, 20.548) =
  0.465%, B(32, 32.877) = 14.32%, 31 and 45 slots at ≤ 1%; CP upper bound at 83/2,000 = 4.96% (84 → 5.01%) and
  P(pass) 0.998/0.947/0.042; GATE-TWIN 0.997/0.894/0.647/0.137 per state, 0.991/0.715/0.271/0.003 for three, and
  56/60 0.901/0.551; GATE-ADVISORY 0.989/0.606/0.038; GATE-SPACE-02 0.960/0.540/0.058; GATE-DUAL 0.858/0.229/0.000;
  GATE-UTTER 0.970/0.741/0.222/0.049; GATE-REVIEW 0.838; SEAL 1 − 0.05^(1/25) = 0.113, P(≥ 224/400) 0.0122 and
  0.962; GATE-CAL band 0.99566 at n = 500 (nine bins 0.962); Garwood (7) 2.814–14.423, (8) 3.454–15.763, (20)
  12.217–30.888; α-spending FWER 4.59% (14 looks) and 4.69% (20); AR(1) curve 0.471/0.611/0.860 (φ = 0.5) and
  0.308/0.632 (φ = 0.7) at one-sided α = 0.05; GATE-ESTATE-01 $107,264; KA-DC-40 0.999^195 = 0.823; KA-DC-41
  0.025/0.516/0.851; FMT-FAKEY-1 61 B; §29.5 pair, bitmap and explicit-index sizes; the two-shift retort 5,801 h,
  72.5%/87.0% and 5.28 cases a month; Bi 0.443; t_b 1.10 h; the cost line 11,730 runs and 22.3/2.74/13.7 h; the
  OPS-09 per-removal shares 4.52%/50.98% and the expected arrivals 9.35/144.3 (see R4C-12 for the wording); the
  GATE-CAL-01 early-band tail 7.5 × 10⁻⁵⁷; DECIDE-DEMAND-02's quarterly t-test power, exactly 0.231 by
  noncentral t at n = 8 (§35.9's 10⁵-rep 0.232 agrees; 0.108 at n = 4 against 0.105 quoted, also Monte Carlo).
- **Refusal exits.** Every code ≥ 100 defined in a body table has the same exit as App. I.5 (361 rows); §29.8's
  exit groups (510–521, 522 → 7, 523/528/529 → 8) hold.
- **App. K.** 582 index rows checked against their cited sections; the only misses are the KA/KAT rows of R4C-11.
- **Work packages.** Every bead's milestone lies inside its package's declared range; no gate is cited only by
  beads later than the gate's milestone.

No number needs to change. Two passages need their wording fixed (R4C-12, R4C-13).

## Findings

### R4C-01 — STRUCTURAL — GATE-FA-DC-01 runs "(1)–(17)" in three places; its defining section says "in full" (1)–(21)

**Location.** §35.5 line 13274; §39.5 line 14601; §41.6 BD-192 line 15370. Defining text: §33.9 lines 12462–12487
and §33.10's row (line 12495: "§33.9 in full at the pin").

**Analysis.** §33.9 defines bridge cases (1)–(21): (18)–(20) are the correction cases (a `Delta` correction with
`fa` killed after send; a non-head correction → 507; a Closed/Locked/prior-period correction → 508 or HumanRoute),
and (21) is the `replace` case that §25.6 (line 7605) and §33.4 (line 12276) say must pass *at the pin*. §33.10's
gate row says GATE-FA-DC-01 is "§33.9 in full at the pin". The register, the milestone table and the bead all
truncate it to (1)–(17), so the M3 admission at the real pin would never run the correction cases or the
conditional `replace` case; (18)–(20) would be proven only on the M2 synthetic lab book (GATE-FA-LAB-01), and
(21) nowhere at the pin, although §25's posting route depends on both. A mechanical bead conversion would carry
the truncated test into `br`.

**Change.** Make every copy say what §33.10 says; (11) and (21) stay conditional as §33.9 words them.

```diff
--- §35.5 line 13274
-| GATE-FA-DC-01 | §33.9 | D | blk | INT-FA-DC-001 in full at the admitted pin, cases (1)–(17); each re-pin | exact |
+| GATE-FA-DC-01 | §33.9 | D | blk | INT-FA-DC-001 in full at the admitted pin, cases (1)–(21) ((11), (21) if proposed); each re-pin | exact |
--- §39.5 line 14601
-| GATE-FA-DC-01 | §33.9 in full at the pin (INT-FA-DC-001): cases (1)–(17); scale measured | §33.9 |
+| GATE-FA-DC-01 | §33.9 in full at the pin (INT-FA-DC-001): cases (1)–(21); scale measured | §33.9 |
--- §41.6 BD-192 line 15370
-| BD-192 | FA admission at the pin (INT-FA-DC-001) | BD-165, BD-167, BD-191 | GATE-FA-DC-01: cases (1)–(17) |
+| BD-192 | FA admission at the pin (INT-FA-DC-001) | BD-165, BD-167, BD-191 | GATE-FA-DC-01: cases (1)–(21) |
```

(BD-192 already reaches BD-281, the corrections bead, through BD-191, so no edge is needed.) Rationale: a gate's
pass criterion has one owner, and here the owner says "in full".

### R4C-02 — STRUCTURAL — BD-165 tests correction cases (18)–(20) without depending on the corrections bead BD-281

**Location.** §41.5 BD-165 line 15297; BD-281 line 15347; §33.9 cases (18)–(20); §33.10 GATE-FA-LAB-01.

**Analysis.** BD-165's acceptance is "GATE-FA-LAB-01: cases (14)–(20)". Cases (18)–(20) exercise `Delta`
corrections, non-head refusal and the closed-period routes, which BD-281 ("Corrections as deltas; `finance
correct`", GATE-ACCT-CORR-01) builds. BD-165 depends only on BD-163 and BD-164, and BD-281 is not among its
ancestors (checked), so `br ready` would offer BD-165 while the code its test needs does not exist. Adding the
edge creates no cycle (BD-281's ancestors do not include BD-165), keeps both beads in M2, and leaves the 40-bead
longest path unchanged (re-computed with the edge).

**Change.**

```diff
--- §41.5 line 15297
-| BD-165 | Bridge cases (14)–(20) | BD-163, BD-164 | GATE-FA-LAB-01: cases (14)–(20) |
+| BD-165 | Bridge cases (14)–(20) | BD-163, BD-164, BD-281 | GATE-FA-LAB-01: cases (14)–(20) |
```

§41.8's edge count becomes 773 (and 774 with R4C-04).

### R4C-03 — STRUCTURAL — FD-FSIM-LIFT is admitted at M0, but its closure archive and GATE-REPRO-01 arrive at M1

**Location.** §29.5 table line 10357 (FD-FSIM-LIFT, Admitted M0) and P-9 lines 10381–10383; ADR-SUB-08 lines
10283–10288; §29.9 line 10583 and lines 10597–10598 ("GATE-REPRO-01 blocks a pin's admission"); §35.3 line 13073;
§39.2 lines 14281–14282; §41.3 BD-022 line 15106; §41.4 BD-247 line 15255.

**Analysis.** §29.1 (lines 10228–10233) establishes that the FrankenSim pin `09fa00f3ff…` is a local commit no
remote reader can fetch by id. P-9 therefore requires every Lift row to name its `ClosureReceipt` and admits a
local-only commit "only from its archive", and §29.9 says GATE-REPRO-01 "blocks a pin's admission". Yet the Lift
row is admitted at M0 (BD-012 lifts L-01, BD-022 lifts L-02…L-04) and the only bead that builds `xtask closure
archive|rebuild` is BD-247 at M1. For all of M0, the lifts that every kernel and the scorer use have provenance
that rests on one local clone; GATE-LIFT-01's `git show` check cannot be re-run elsewhere, and UA-FSIM-27 (a
fetchable ref) is still open. The gate, the posture row and the bead order disagree.

**Change.** Archive the lift origin at admission (it is a handful of blobs, not a rebuild), and keep the binary
rebuild at M1.

```diff
--- §41.3 line 15106
-| BD-022 | Lifts L-02…L-04 (det, philox, eproc) | BD-012 | GATE-LIFT-01: every row equals blob and golden |
+| BD-022 | Lifts L-02…L-04; lift-origin archive and receipt | BD-012 | GATE-LIFT-01: every row equals blob and golden; P-9 receipt per Lift row |
--- §29.9 line 10598
-it the hard case. GATE-REPRO-01 blocks a pin's admission and each re-pin; GATE-BUILD-01 and GATE-SHIP-01 block M1
+it the hard case. GATE-REPRO-01 blocks an Airlock pin's admission and each re-pin; a Lift row is admitted at M0
+with its origin blobs archived to CAS and the off-host replica and a source-availability receipt (BD-022), and
+GATE-REPRO-01 re-proves it from that archive at M1; GATE-BUILD-01 and GATE-SHIP-01 block M1
```

Alternative with the same effect: move the archive half of BD-247 into M0 as its own bead under BD-020.

### R4C-04 — STRUCTURAL — BD-176 builds the FrankenSim binary airlock with no edge to the closure archive (BD-247)

**Location.** §41.5 BD-176 line 15308; BD-247 line 15255; ADR-SUB-08 (line 10283: "a binary is admitted only by
a clean rebuild from that archive"); §29.9 lines 10597–10598 ("GATE-REPRO-01 starts with FD-FSIM-BIN").

**Analysis.** BD-176 ("FrankenSim binary airlock; reduced surfaces") depends on BD-116 and BD-118 only. BD-247 is
not among its ancestors (checked). Every other airlock bead (BD-160 OCR/ASR, BD-161, BD-288) does reach BD-247.
§39.1 deliberately lets BD-176 start during M1 (R3-R09), which is fine, but its acceptance (GATE-SURF-01 on the
binary) presupposes a binary admitted under ADR-SUB-08, and §29.9 names FD-FSIM-BIN's 47 out-of-repo path
manifests as GATE-REPRO-01's first and hardest case. Adding BD-247 (M1) as a dependency is legal under E5, creates
no cycle, leaves the longest path at 40 and keeps BD-176 off BD-136's descendants, so §39.1's list of eleven early
M2 beads is unchanged.

**Change.**

```diff
--- §41.5 line 15308
-| BD-176 | FrankenSim binary airlock; reduced surfaces | BD-116, BD-118 | GATE-SURF-01: 7 of 7 fields; 533 off-box |
+| BD-176 | FrankenSim binary airlock; reduced surfaces | BD-116, BD-118, BD-247 | GATE-SURF-01: 7 of 7 fields; 533 off-box; FD-FSIM-BIN ClosureReceipt |
```

### R4C-05 — STRUCTURAL — G-RIDER's scope is unstated, and the "clean-room workspace" exemption lasts only until BD-011/BD-012

**Location.** G-RIDER lines 10476–10478 and App. H.10 lines 17821–17840; §29.7 lines 10528–10535; §39.2 lines
14219–14220; §40.3 line 15043; §39.1 line 14184 (operator-only scenario).

**Analysis.** Two defects compound. (a) G-RIDER "refuses a build, lab or gym run whose declared `operator_class`
has no row" in `licence_permissions.toml`; under OPEN-LIC-1a's default the file has no rows, so read literally it
refuses *every* agent build, including BD-002's clean-room shells that §39.2 exempts. The guard needs the scope
H.10's `crates` field implies: a build whose closure contains a rider-licensed crate or lifted file. (b) With that
scope, the exemption ends early. BD-011 locks asupersync `=0.7.0` (rider, §29.7 line 10520) into the root
workspace and BD-012 lifts L-01 into `fdcare-core::lift`; from then on every build or test of the main closure
compiles rider-licensed code (§29.7 line 10533 says as much for the lifts). Thirteen agent-built M0 beads have no
path from BD-001 (BD-005, -006, -007, -008, -010, -019, -024, -025, -026, -030, -035, -051, -052; checked), so
after BD-011/BD-012 merge, `br ready` offers them to agents whose builds G-RIDER must then refuse with 521. §39.2's
"gates BD-009, BD-011, BD-012 but not the clean-room workspace" and §40.3's "only beads that build or run
rider-licensed code wait on the record" are true for BD-002 alone. The operator-only schedule scenario (§39.1)
already assumes the right thing; the guard and the bead text must match it.

**Change.**

```diff
--- §29.6 lines 10476–10477
-  differs from its row (514); G-RIDER refuses a build, lab or gym run whose declared `operator_class` has no row in
-  `registries/licence_permissions.toml` (521; OPEN-LIC-1a). A binary cannot detect which vendor's model drives it,
+  differs from its row (514); G-RIDER refuses a build, lab or gym run whose closure contains a rider-licensed crate
+  or lifted file (FD-AS-00, FD-FSIM-*, FD-FA-00, FD-FSQL-00, FD-FMCP-00, FD-FSCI-00, any FD-MINE-00 lift; §29.7) and whose
+  declared `operator_class` has no row in `registries/licence_permissions.toml` (521; OPEN-LIC-1a). A binary cannot detect which vendor's model drives it,
--- §39.2 lines 14219–14220
-**Week 1, in order** (§41.2): the OPEN-LIC-1a permission record, which gates the beads that build or run
-rider-licensed code (BD-009, BD-011, BD-012) but not the clean-room workspace; workspace and toolchain receipt; Day-1
+**Week 1, in order** (§41.2): the OPEN-LIC-1a permission record, which gates the beads that build or run
+rider-licensed code (BD-009, BD-011, BD-012) but not the clean-room workspace; once BD-011 or BD-012 has merged,
+every main-closure build is rider-bearing, so under 1a's default every later main-closure bead is operator-run
+(G-RIDER; §39.1's operator-only scenario); workspace and toolchain receipt; Day-1
--- §40.3 line 15043
-  verifier decision or the Texas fetch; only beads that build or run rider-licensed code wait on the record.
+  verifier decision or the Texas fetch; only beads that build or run rider-licensed code wait on the record, and
+  after BD-011 and BD-012 that is every bead that builds the main closure.
```

### R4C-06 — STRUCTURAL — The `fmine-claim` lift that ADR-CLAIM-01 rules and BD-027 performs has no lift row, stack row or gate pin

**Location.** §7 ADR-CLAIM-01 (line 481); §30.2 ADR-LIFT-02 (lines 10773–10775: "a Lift candidate ruled by §7 at
M0"); §29.5 line 10350 ("FD-MINE-00 (only if §7 rules a lift) are added when used"); §30.7 lift table lines
10862–10867 (L-01…L-04 only); App. H.16 (`origin = "frankensim"` in the only shape shown); GATE-LIFT-01 (§39.2 line
14243: "at `09fa00f3ff`"); §39.2 stack rows line 14281; §41.3 BD-027 line 15111.

**Analysis.** §7 has ruled the lift: ADR-CLAIM-01 lifts five `fmine-claim` algebra files plus `dag/replay.rs`
"with `registries/lifts.toml` provenance", and BD-027 ("Claim algebra NL-1…NL-18; `fmine-claim` lift") does it in
M0. Nothing downstream records it: there is no FD-MINE-00 row with a full 40-character franken_mining pin (§1
cites `0647adfd` only), no L-05 row in §30.7, no FD-MINE-00 in §39.2's admitted rows, GATE-LIFT-01 is pinned to
the FrankenSim rev alone, and the rider list in §29.7/App F counts only L-01…L-04 (App F line 16997), although
franken_mining carries the same rider. As written, GATE-LIFT-01 cannot detect drift in the claim algebra, and the
M0 allowlist would refuse BD-027's files as an unadmitted lift (527/524).

**Change.**

```diff
--- §29.5 table (after line 10358)
+| FD-MINE-00 | Lift | franken_mining `0647adfd…` (full id; P-9 receipt), per-file blob ids | `fdcare-claim` | M0 |
--- §30.7 table (after L-04, line 10867)
+| L-05 | `crates/fmine-claim/src/{label, refclass, representation, dag, dag/replay, origin}.rs` and `fmine-evidence`'s epistemic enums (ADR-CLAIM-01) | `fdcare-claim::{cone, evidence_origin, …}` | §7.3 closure | NL-1…NL-18 property set |
--- §39.2 line 14243
-| GATE-LIFT-01 | every lift row equals its origin blob id and golden at `09fa00f3ff` | §30.9 |
+| GATE-LIFT-01 | every lift row equals its origin blob id and golden at its row's pin (FD-FSIM-LIFT, FD-MINE-00) | §30.9 |
--- §39.2 lines 14281–14282
-(`fdcare-ingest::sources`) and `fdcare-ingest::lineage` holds FMT-LINEAGE-1. Stack rows admitted: FD-RUST-00,
-FD-AS-00, FD-FSIM-LIFT, FD-FSQL-00. Modules carry their future crate boundary: S0's `fdcare-core::{ids, units, money,
+(`fdcare-ingest::sources`) and `fdcare-ingest::lineage` holds FMT-LINEAGE-1. Stack rows admitted: FD-RUST-00,
+FD-AS-00, FD-FSIM-LIFT, FD-MINE-00 (L-05), FD-FSQL-00. Modules carry their future crate boundary: S0's `fdcare-core::{ids, units, money,
```

and "L-01…L-04" becomes "L-01…L-05" at lines 10532 (§29.7), 16997 and 17011 (App F). If the owner instead wants
the claim algebra re-written rather than lifted, ADR-CLAIM-01 and BD-027's title change; either way the two must
agree before conversion.

### R4C-07 — STRUCTURAL — Admitted M1 verbs that no bead builds or tests; no rule ties a `verbs.toml` row to a bead

**Location.** §39.3 verb allowlist lines 14413–14432; §10.8 line 1406; §40.2 (custody WP, `s40` lines 111–112 of
the package text; WP-15); §41.4; App. H.2 field table lines 17503–17517.

**Analysis.** I matched every M1 verb against §40's package text and every §41 title and acceptance test. Most map
to a domain bead even when the title is generic (BD-068 `act`, BD-072 COI/consent, BD-098 ops, BD-105, BD-108
space/cemetery, BD-113, BD-117 cards, BD-120 capital, BD-130 gym, BD-133 case board/job). These have no bead:

- `monitor show`, `investigate open|show` (§10.8): neither §40 nor §41 names them. BD-077 runs the monitors
  offline for GATE-CAL-02 but builds no investigation case or verb, and §10.8's agent rule (open yes, resolve or
  close no) has no test.
- `custody show|trace|units|lineage|axes`, `eligibility show`, `deadline list`, `discrepancy list|show`,
  `exposure show` (§15): the custody package lists them, but no bead's acceptance test exercises them. BD-089,
  BD-091 and BD-232 build the state behind them.
- `atlas reconcile`, `demand mix show`, `demand benchmark list` (§13–§14): no WP text and no bead.
- `workforce coverage|credential|roster|compare` (§22): WP-15 names `workforce`, but no bead.

`verbs.toml` rows have `milestone` but no owner bead (H.2), so `p7_dag.py`'s W2 ("registered gates … no bead
cites") has no counterpart for verbs. A verb admitted by the M1 allowlist row with no handler fails
GATE-PARITY-DC-01, or ships a stub.

**Change.** Add four M1 beads (all inside BD-136's dependency set) and a `bead` field with a W-check.

```diff
--- §41.4 (after BD-255)
+| BD-305 | `monitor show`, `investigate open\|show` | BD-061, BD-077 | `e2e:monitor-investigate`: an agent opens a case; resolve and close are not agent verbs (§10.8) |
+| BD-306 | Custody read verbs: `custody show\|trace\|units\|lineage\|axes`, `eligibility show`, `deadline list`, `discrepancy list\|show`, `exposure show` | BD-089, BD-091, BD-232 | `e2e:custody-read-verbs`: read-only; no verb sets eligibility or closes a discrepancy (§15.7) |
+| BD-307 | `atlas reconcile`, `demand mix show`, `demand benchmark list` | BD-044, BD-087 | `e2e:atlas-demand-reads` |
+| BD-308 | `workforce coverage\|credential\|roster\|compare` | BD-100 | `e2e:workforce-roster`: scoped labour only (GATE-WORK-01's blocked cases refuse) |
--- §41.4 BD-136
-| BD-136 | [H] M1 exit record; allowlist advance | BD-065…BD-135, BD-230…BD-255 | `audit:m1-exit`: M1 gate records |
+| BD-136 | [H] M1 exit record; allowlist advance | BD-065…BD-135, BD-230…BD-255, BD-305…BD-308 | `audit:m1-exit`: M1 gate records |
--- App. H.2 field table
+| `bead` | `BD-nnn` | the bead whose acceptance test exercises the row; `p7_dag.py` warns (W5) on an admitted row with none |
```

Then re-run `p7_dag.py`: 308 beads; M1 103; edges +12 (with R4C-02 and R4C-04, 786). The W5 check over M2's long
track list (§39.4: `atlas sameas|market`, `demand share show`, `asset show|compare|card|forecast`, `diligence`,
`surface show|query`, `fa pin show|book-plan check`, …) is where the next gaps will show; I could not find a
named bead for several of those either, but a domain bead plausibly owns each, so the check, not more hand-added
beads, should settle them before M2 conversion.

### R4C-08 — MARGINAL — §35.4's GATE-FA-LAB-01 note says cases (18)–(20) "are §33.10's"

**Location.** §35.4 line 13259. **Analysis.** All 21 cases are defined in §33.9. §33.10 is the gate table, and
GATE-ACCT-CORR-01 also exercises the corrections. **Change.**

```diff
-  with free text or a person's name, refuses (213); cases (18)–(20) are §33.10's. Deterministic.
+  with free text or a person's name, refuses (213); (18)–(20) are §33.9's correction cases, shared with
+  GATE-ACCT-CORR-01 (BD-165 needs BD-281; R4C-02). Deterministic.
```

### R4C-09 — MARGINAL — RISK-34 cites the wrong bridge case

**Location.** §37 RISK-34 line 13845. **Analysis.** Case (15) is principal rotation under `OutcomeUnknown`. The
double-post detections are the correction cases (18)–(20) and, if `replace` is proposed, (21). **Change.**

```diff
-  GATE-FA-LAB-01 case (15). Mitigation: corrections post deltas only until OPEN-ACCT-7 admits replacement; a moved
+  GATE-FA-LAB-01 cases (18)–(20) and GATE-FA-DC-01 case (21). Mitigation: corrections post deltas only until OPEN-ACCT-7 admits replacement; a moved
```

### R4C-10 — MARGINAL — RISK-21's mitigation reintroduces the rank-agreement test that R3-M16 removed

**Location.** §37 RISK-21 line 13804. Against: §34.2 lines 12660–12665, INV-GYM-15 (line 8701), ADR-GYM-19,
GATE-GYM-FIDELITY-01, KA-DC-42. **Analysis.** "surrogates only at ≥ 90% rank agreement" contradicts the binding
rule that no surrogate is admitted on rank agreement alone (KA-DC-42 keeps 99.98% of pairs and picks the wrong
optimum). The risk register is stale against a settled decision. **Change.**

```diff
-  (627). Mitigation: FS-3's reduced rung; surrogates only at ≥ 90% rank agreement. Owner: gym lead.
+  (627). Mitigation: FS-3's reduced rung; a surrogate only when it passes GATE-GYM-FIDELITY-01 (regret within the
+  declared materiality, no critical-tail reversal; never rank agreement, INV-GYM-15). Owner: gym lead.
```

### R4C-11 — MARGINAL — The KA/KAT register is not closed as §34.5 claims: one id is defined twice, ten are indexed but absent

**Location.** §34.5 table lines 12776–12841 and the closing paragraph (line 12847: "Every KA, KAT and PX id is
registered one by one … so the registered set is closed"); App. K.6 lines 20216–20282; BD-124 (GATE-GYM-KA-01:
"KA-DC-1…20").

**Analysis.** (a) **Defined twice.** The range row `KAT-DC-12…16` (care deposits; TX crypt; 5/12 of $1.5M; GA) covers
13, and a separate `KAT-DC-13` row defines TX trust draw. The range's four items are 12, 14, 15 and 16. (b)
**Indexed but absent.** My check of App K's 582 rows against their cited sections finds 21 that do not appear
literally. Eleven are inside §34.5's ranges. Ten appear in no §34.5 row or range: KA-DC-3, -4, -9 (K.6: TX
deposit, ON deposit, Poisson CV table) and KAT-DC-06, -17, -18, -21, -23, -24, -26. GATE-GYM-KA-01 runs
"KA-DC-1…20", and GATE-LAW-KAT-01 runs "every registered KAT", so both gates' sets depend on rows §34.5 does not
have. (c) KA-DC-30's gate cell names only GATE-POOL-01, but GATE-OPS-01 (§39.2 line 14260; BD-051) also runs it.
§34.8's literal counts (41 KA, 26 KAT, 36 PX tokens in the body) reproduce; they count tokens, not the
range-expanded set (43 KA and 38 KAT ids in the whole file).

**Change.**

```diff
--- §34.5
-| KAT-DC-12…16 | Care deposits (CA $10,000 cap); TX crypt $4,800 / $840 / $11,160; 5/12 of $1.5M; GA | E253, E254 |
+| KAT-DC-12, -14…16 | Care deposits (CA $10,000 cap); TX crypt $4,800 / $840 / $11,160; 5/12 of $1.5M; GA | E253, E254 |
+| KA-DC-3, KA-DC-4 | TX deposit $9,000, refund $9,300; ON deposit $9,650, refund $10,100 (B3) | B3 | GATE-GYM-KA-01 |
+| KA-DC-9 | Poisson CV table (B3) | B3 | GATE-GYM-KA-01 |
+| KAT-DC-06, -17, -18, -21, -23, -24, -26 | rows of App. K.6 (R4 §7, B6), registered here one by one | R4 §7, B6 | GATE-LAW-KAT-01 |
-| KA-DC-30 | Two homes 2 × 9 bays at load 5: 3.75%; pooled 18 at load 10: 0.71% | E387 | GATE-POOL-01 |
+| KA-DC-30 | Two homes 2 × 9 bays at load 5: 3.75%; pooled 18 at load 10: 0.71% | E387 | GATE-OPS-01, GATE-POOL-01 |
```

(The last KAT row should be split into one row per id, with K.6's meanings, when the lead applies it.)

### R4C-12 — MARGINAL — GATE-OPS-09's derivation note mixes "share of removals" with "expected contacts"

**Location.** §35.3 lines 13099–13101 (and the same wording at §16.5 line 3866, App D.6 line 16457, and
GATE-OPS-09's §16.13 text line 4103). **Analysis.** Recomputed: per removal, P(≥ 1 first call) = 1 − e^(−0.04621)
= 4.516%, so 202.4 × 4.516% = **9.14 removals a year** meet a first call. The printed **9.35** is the expected
number of *first calls* arriving during removals (202.4 × 0.04621). Likewise 50.98% of removals (103.2 a year)
meet some contact, and **144.3** is the expected number of *contacts*. §35.3 writes "4.52% of removals meet a
first call (9.35 a year)", which attaches the count of calls to the share of removals. A DES that reports removals
affected would get 9.14 and 103.2 and "fail" a gate it passes. **Change.**

```diff
-  4.6% of the day, yet 1 − e^(−0.0462) = 4.52% of removals meet a first call (9.35 a year), and with 8 other
-  contacts a day 50.98% meet some contact (144.3 a year).
+  4.6% of the day, yet 1 − e^(−0.0462) = 4.52% of removals meet a first call (9.14 removals; 9.35 first calls
+  arrive during removals a year), and with 8 other contacts a day 50.98% meet some contact (103.2 removals;
+  144.3 contacts a year). The DES reports both estimands.
```

### R4C-13 — MARGINAL — The DECIDE-DEMAND-01 AR(1) power curve does not state its α or effect size, and its neighbour uses another α

**Location.** §36.3 lines 13469–13471 (and §32 lines 11804–11805). **Analysis.** The curve 0.47/0.61/0.86 (φ = 0.5;
52/78/156 weeks) and 0.31/0.63 (φ = 0.7) reproduces exactly as Φ(d√n_eff − 1.645) with n_eff = n(1 − φ)/(1 + φ),
**one-sided α = 0.05** and d ≈ 0.378 per week (the value that gives 0.86 at a naive 52). The next sentence uses
one-sided α = 0.025. **Change.**

```diff
-  horizons. Power with AR(1) inflation (1 + φ)/(1 − φ) at the literal threshold: φ = 0.5 gives 0.47 at 52 weeks,
+  horizons. Power with AR(1) inflation (1 + φ)/(1 − φ) at the literal threshold (one-sided α = 0.05; weekly
+  standardized effect ≈ 0.378, the value giving 0.86 at a naive 52; X7): φ = 0.5 gives 0.47 at 52 weeks,
```

### R4C-14 — MARGINAL — FD-DSR-00 is "Admitted M0" in §29.5 but first used at M1, and no milestone lists it

**Location.** §29.5 line 10365; §39.2 line 14281; §39.3 line 14408; BD-248 line 15256 (M1, GATE-BUILD-01).
**Analysis.** The milestone texts list admitted stack rows; FD-DSR-00 appears in neither M0's nor M1's list, and
its only bead is M1. `xtask check-allowlist` reads the active allowlist row, so the two must agree. **Change.**

```diff
--- §29.5 line 10365
-| FD-DSR-00 | Oracle | dsr at `e8c45e1f` (ADR-SUB-09); builder registry | gate runner only | M0 |
+| FD-DSR-00 | Oracle | dsr at `e8c45e1f` (ADR-SUB-09); builder registry | gate runner only | M1 |
--- §39.3 line 14408
-admitted: FD-FSIM-DATA (`fdcare-world::cards`); FD-FSCI-00 at first use. New modules, no crate:
+admitted: FD-FSIM-DATA (`fdcare-world::cards`), FD-DSR-00 (gate runner; BD-248); FD-FSCI-00 at first use. New modules, no crate:
```

### R4C-15 — MARGINAL — "in CI" survives in four places after R3-S17 rejected CI without a named runner

**Location.** §29.6 line 10453; §30.3 line 10761; §35.2 line 12989; §36/§37 line 13673. Against ADR-SUB-09 (line
10291) and line 10296 ("*Rejected:* 'CI' without a named runner"). **Change.** In each place:

```diff
-Seeds 0…999 in CI and 10⁴ nightly
+Seeds 0…999 on the declared runner (ADR-SUB-09) and 10⁴ nightly
```

and "fails CI before review" → "fails the declared runner's `xtask` graph before review"; "an unvintaged fixture in
CI" → "an unvintaged fixture in a gate run".

### R4C-16 — MARGINAL — ADR-FA-02 lists four pin digests; `FaPin` carries five

**Location.** §33.3 ADR-FA-02 lines 12218–12220; `FaPin` line 12369–12371. **Analysis.** `FaPin` adds `closure`
(the ClosureReceipt, ADR-SUB-08). G-AIRLOCK (514) checks the bin and exit-table digests at every call, and the
closure digest is checked at admission. **Change.**

```diff
-  `fa` (built from `git archive`), `exit_codes.toml`, `robot_schema/1.jsonl` and the bridge's verb allowlist
-  (ADR-FA-08); every call checks them (514).
+  `fa` (built from `git archive`), `exit_codes.toml`, `robot_schema/1.jsonl` and the bridge's verb allowlist
+  (ADR-FA-08), and its `ClosureReceipt` (FMT-CLOSURE-1); every call checks the first four (514), admission all five.
```

### R4C-17 — MARGINAL — Several upstream asks have a needed-by that is not a milestone

**Location.** §33.11 table: UA-FA-02 "real FS-3" (line 12527), UA-FA-05 "before Real" (line 12530); §31.6:
UA-FSIM-13 "M3+", UA-FSIM-19/20 "M2/M3" (a combined id). ADR-UA-01 (line 12518) requires "a needed-by milestone
(`none` when the local path is complete)", and BD-024's `unit:xtask::asks` checks needed-by per row. **Change.**
UA-FA-02 → `M4` (FS-3 is M4, §39.6); UA-FA-05: Real is no milestone in M0–M4, so either add `real` to
FMT-ASK-1's needed-by enum (meaning "before any Real world", which stays closed through M4) or name a milestone;
UA-FSIM-13 → `M3`. The combined ids (UA-FSIM-19/20, UA-FA-12/13, -16/17, -19/20) should be one row per id, or
FMT-ASK-1 must allow a range id; `p7_idcheck.py` treats them as tokens either way.

### R4C-18 — MARGINAL — BD-002's title counts `xtask` twice and leaves out the ingest shell

**Location.** §41.2 BD-002 line 15081; §30.4 (the ten M0 crates include `xtask`); §30.6 line 10843 (BD-002
creates `closures/ingest/` too). **Change.**

```diff
-| BD-002 | Workspace: 10 M0 crate shells, xtask, toolchain | — | GATE-TOOLCHAIN-01 receipt; no rider crate locked |
+| BD-002 | Workspace: the 10 M0 crate shells (incl. xtask), `closures/ingest/` shell, toolchain | — | GATE-TOOLCHAIN-01 receipt; no rider crate locked |
```

### R4C-19 — STRUCTURAL — No bead builds requirement H's ledger side (high-water witnesses, quarantine, `RestoreReconciled`) or the erasure closure, and the restore beads cannot reach `fa reconcile`

**Location.** ADR-LEDGER-06 (lines 1776–1788) and ADR-LEDGER-08 (lines 1803–1813); `HighWaterWitness` (line 1900);
§29.11 restore procedure and GATE-DR-01 (lines 10654–10679); GATE-DEMO-10 (lines 10680–10688); §27.7's
`RestoreReconciled` (line 9256); §41.5 BD-284 line 15350 and BD-286 line 15352; §41.6/§41.7 BD-299 (M3).

**Analysis.** Three gaps; each leaves a bead whose acceptance test cannot pass.

1. **Nothing builds the witnesses.** No §41 title or test, and no §40 package output, builds the `HighWaterWitness`
   commits for SpentAuthority, CampaignAlpha, HumanActNonce and EffectDedup. The same holds for the recovery
   quarantine (every action verb refuses 233 below a witness) and for the `RestoreReconciled` act, the one act
   admitted under quarantine. BD-032 builds the generic witness and anchor receipts (FMT-WITNESS-1), and BD-254
   builds the commit sequencer. GATE-DR-01 (d) and GATE-DEMO-10 (233 until reconciled) test all of this, but
   BD-284 (GATE-DR-01) depends only on BD-140. The witnesses also have to exist from the moment those cells are
   first written (M1: acts, effects, campaigns), or an M2 restore has nothing to compare against.
2. **Nothing builds erasure.** No bead builds ADR-LEDGER-06's erasure closure: the per-tenant vault, per-subject
   keys, the closure over ciphertexts, replicas, caches, FMT-RELEASE-1 rows and views, and the witnessed
   `ErasureTombstone`. GATE-DR-01 (e) tests it at M2, and BD-299 red-teams it at M3 ("erase then restore"), but
   no bead before either builds it.
3. **The restore beads cannot reach `fa reconcile`.** GATE-DR-01 (a) and GATE-DEMO-10 both need an FA commit
   found by `fdcare fa reconcile --key` (the only reconcile verb, BD-162), and GATE-DEMO-10 composes
   GATE-AIRLOCK-01's *FA* class. Neither BD-284 nor BD-286 has BD-161 or BD-162 among its ancestors (checked).

**Change.** Two beads and five edges. None creates a cycle or a later-milestone dependency, and the 40-bead longest
path is unchanged (recomputed together with R4C-02, -04, -07 and -20).

```diff
--- §41.4 (M1)
+| BD-309 | High-water witnesses, 233 quarantine, `RestoreReconciled` | BD-032, BD-068, BD-254 | `unit:fdcare-ledger::witness`: one `HighWaterWitness` per SpentAuthority, CampaignAlpha, HumanActNonce, EffectDedup commit; `e2e:quarantine-233`: below a witness every action verb refuses 233 and only `RestoreReconciled` performs |
--- §41.5 (M2)
+| BD-310 | Identity vault, per-subject keys, erasure closure | BD-137, BD-309 | `e2e:erase-closure`: ciphertexts, wrappers, replicas, caches, FMT-RELEASE-1 rows and views erased; audit record without content; `ErasureTombstone` witnessed (GATE-DR-01 (e) fixture) |
--- §41.5 BD-284, BD-286
-| BD-284 | Recovery checkpoints and custodians | BD-140 | GATE-DR-01: quorum, 523, 233 |
+| BD-284 | Recovery checkpoints and custodians | BD-140, BD-162, BD-309, BD-310 | GATE-DR-01 (a)–(e): FA entry by key, quorum, 523, 233, erased stays erased |
-| BD-286 | Restore before acknowledged effects | BD-253, BD-284, BD-285 | GATE-DEMO-10: no second post; 233 |
+| BD-286 | Restore before acknowledged effects | BD-162, BD-253, BD-284, BD-285 | GATE-DEMO-10: no second post; 233 |
--- BD-136, BD-189 dependency lists
+ … BD-309 (M1 exit) … BD-310 (M2 exit)
```

The §40 package that owns §12 (WP-07) or WP-36 lists BD-309. WP-36 lists BD-310, and its outputs add
`recovery drill|status`, which BD-284 should name in its title.

### R4C-20 — STRUCTURAL — Walking skeleton v1 "runs on the real kernels" but has no edge to the M1 custody kernel

**Location.** §39.1 lines 14191–14194; §41.4 BD-251 line 15259; BD-088…BD-093 (§41.4).

**Analysis.** The trace crosses a custody movement. v0 (BD-226) uses M0's two-leg transitions (BD-050), and v1
(BD-251) must replay on the real M1 kernels. BD-251 depends on BD-071, BD-098, BD-113 and BD-226. Through BD-071
it reaches the act packet and the HumanActModel, but it reaches none of BD-088 (bilateral legs, `CustodyUnknown`),
BD-090 (interlocks) or BD-093 (mechanism enumeration) (checked). `br ready` can therefore offer v1 before the custody
kernel it claims to exercise exists. BD-093 depends on BD-088…BD-092, so one edge closes the gap. It sits
off the longest path (BD-251's depth becomes 18; the path stays at 40).

**Change.**

```diff
-| BD-251 | Walking skeleton v1, real kernels | BD-071, BD-098, BD-113, BD-226 | `e2e:skeleton-m1`: replays |
+| BD-251 | Walking skeleton v1, real kernels | BD-071, BD-093, BD-098, BD-113, BD-226 | `e2e:skeleton-m1`: replays bit-identical |
```

### R4C-21 — MARGINAL — Exit beads do not audit OPEN items, and most OPENs due at M1–M3 have no bead

**Location.** §39.1 "Open items" (lines 14152–14154); §41 exit beads BD-064, BD-136, BD-189, BD-205, BD-217;
"Further OPEN" lists at lines 14435, 14581, 14630; §38's 178 OPEN rows.

**Analysis.** I parsed §38's due column: 27 OPENs are due at M0, 45 at M1, 82 at M2, 22 at M3, 1 at M4 (OPEN-FSIM-6)
and 1 never (OPEN-TRUST-2). §39.2 lists all 27 M0 items (BD-018, BD-229). The "Further OPEN" beads list 7 of the 45
at M1, 26 of the 82 at M2 and 5 of the 22 at M3. Of the rest, one each is resolved by a domain bead (OPEN-LAW-2 by
BD-084, OPEN-SUB-2 by BD-160), which leaves 37, 55 and 17 that no bead resolves. Several are owner-owned (at M1:
OPEN-AUTH-1, OPEN-CUST-7, OPEN-FSIM-1, OPEN-GYM-6, OPEN-GYM-11, OPEN-OPS-2, OPEN-SCOPE-1). Their fail-closed
defaults make this safe, but §39.1 requires the exit record to say, for each one, whether it was resolved or runs
on its default. The exit beads' tests check only "gate records", so a mechanical conversion drops the rule.

**Change.** For each exit bead:

```diff
-| BD-136 | [H] M1 exit record; allowlist advance | … | `audit:m1-exit`: M1 gate records |
+| BD-136 | [H] M1 exit record; allowlist advance | … | `audit:m1-exit`: M1 gate records; every OPEN due at M1 (`p7_milestones.py --family OPEN`) marked resolved or on its default |
```

The same change applies to BD-064, BD-189, BD-205 and BD-217. OPEN-FSIM-6 joins BD-217's list.

### R4C-22 — MARGINAL — Work-package "Depends on" lines would create cycles if converted to `br` edges

**Location.** §40.2 (38 "Depends on:" lines); §40.3 lines 15038–15046 (26 mutual package pairs; the bead graph is
the authority). §41.1 does not say how packages convert.

**Analysis.** If the converter makes each package an epic and copies its "Depends on" line as epic edges, the 26
mutual pairs (for example WP-02 ↔ WP-04) become 26 two-cycles, and `br` would block every bead under those epics.

**Change.**

```diff
--- §41.1 (new bullet)
+- Conversion: each work package becomes a `br` label or parent epic with no dependency edges; its "Depends on"
+  line is informational (§40.3, derived by `p7_dag.py --wp-deps`). Only the §41 bead edges become `br` dependencies.
```

### R4C-23 — MARGINAL — Five beads are too coarse to close as one unit

**Location.** §41.3 BD-058; §41.4 BD-105, BD-113; §41.5 BD-183, BD-184.

**Analysis and change.**

- **BD-113** "Preneed, obligations, trust, care verbs" covers about fifteen verbs over five nouns: `preneed
  contracts show|cohorts|deposit compute|cancel quote`, `obligations show|rollforward`, `backlog show`, `trust
  show|deposits|withdrawal prepare|identities|residuals|draw plan` and `care show|project`. Its test exercises one
  of them (`withdrawal prepare`). Split it into BD-113a (preneed and obligations; `e2e:preneed-verbs`) and BD-113b
  (trust and care; `e2e:preneed-trust`, kept). Both take BD-113's dependencies, and BD-251, BD-245 and the other
  dependents depend on both.
- **BD-105** has seven verbs over three nouns and a test for `gpl quote` only. Split it into `gpl` (kept test) and
  `utter draft|lint` plus `merch plan` (`e2e:utter-lint`, which exercises GATE-PRICE-01's lint on the CLI path).
- **BD-183** and **BD-184** each bundle three decide records with different arms and estimands: DECIDE-PRICE-01
  (IW-04 template arm), DECIDE-PN-01 (rank correlation) and DECIDE-GYM-VALUE-01 (a 2×2 diagnostic); and
  DECIDE-FCST-01, DECIDE-DEMAND-01 and DECIDE-DEMAND-02. §41.1 requires a decide bead to register its statistic
  before data, so make one bead per record, each with its own `e2e:` read.
- **BD-058** "M0 reads, §7–§16, §24" sits on the longest path and waits on six domains. Splitting it per domain
  (claim and ledger; atlas and demand; custody and ops; law) lets BD-228 and BD-064 wait only on the reads they
  cite. This is optional, since the path length does not change.

### R4C-24 — MARGINAL — BD-243 (M1) closes on an M2 gate

**Location.** §41.4 BD-243 line 15251; GATE-CARE-01 is M2 (§20.8 line 6139; §35.4 line 13156; §39.4 line 14462).
**Analysis.** This is the only bead whose acceptance cites a gate of a later milestone (all 304 checked). The M1
exit cannot cite a gate record that does not yet exist. BD-152 (M2) runs the gate in full and already reaches
BD-243. **Change.**

```diff
-| BD-243 | Care liability at ρ; distress valuation | BD-112 | GATE-CARE-01: KA-DC-60, KA-DC-61, PX-DC-44 |
+| BD-243 | Care liability at ρ; distress valuation | BD-112 | KA-DC-60, KA-DC-61 bit-exact; PX-DC-44 defeated (feeds GATE-CARE-01 at M2, BD-152) |
```

### R4C-25 — MARGINAL — App. H.16's example pins a lift to a short id, against P-9

**Location.** App. H.16 lines 18050–18058 (`rev = "09fa00f3ff"`, and "`rev` | commit" in the field table); P-9
(lines 10381–10383; "every Git pin is a full 40-character id"); H.17 line 18088 (full ids kept). **Change.**

```diff
-rev = "09fa00f3ff"
+rev = "09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23"   # full id (P-9); tables abbreviate
```

The H.16 field rule then reads "full 40-character commit (P-9)". After R4C-06, add an `L-05` example or a note on
`origin = "franken_mining"`.

### R4C-26 — MARGINAL — §41.8 and §39.1 numbers after the fixes above

**Location.** §41.8 table and longest path; §39.1 milestone table (bead counts); §40.2 "Beads:" lines.
**Analysis.** I recomputed the DAG with every edge and bead proposed here (R4C-02, -04, -07, -19, -20, plus the
exit-bead additions). The result: 310 beads (M0 75, M1 104, M2 95, M3 22, M4 14), 798 edges, no cycle, no
later-milestone dependency, and the same 40-bead longest path. §39.1's eleven early M2 beads are unchanged. The
splits in R4C-23 add further beads if adopted. **Change.** Re-run `p7_dag.py --critical` and `p7_idcheck.py` after
applying the changes, and replace §41.8's "304 beads … 772 dependency edges", §39.1's M1 and M2 bead counts, and
the affected WP "Beads:" lines with the generated values. Do not hand-edit them.

## Steady-state verdict

**STRUCTURAL: 9** (R4C-01 … R4C-07, R4C-19, R4C-20). **MARGINAL: 17** (R4C-08 … R4C-18, R4C-21 … R4C-26).

The integration surface is sound. The §41 DAG reproduces §41.8 exactly, §35 and §39 agree on every gate's
milestone, class and owner, every gate has a citing bead at or before its milestone, refusal exits match App. I,
App. K resolves except for the KA/KAT rows, and every quoted figure I recomputed reproduces. The STRUCTURAL items
are all local. Three are gate or bead edges that `br` would otherwise mark ready too early (R4C-02, -04, -20). One
is a truncated gate criterion (R4C-01). Three are missing beads (R4C-07, -19), one of which leaves GATE-DR-01,
GATE-DEMO-10 and GATE-ERASE-01 with nothing upstream that builds what they test. The last two are posture and
licence-scope contradictions that change which beads an agent may build (R4C-03, -05, -06). None reopens a round-3
decision or touches a hard ethics rule.

**Ready for beads: yes after the listed STRUCTURAL fixes.**
