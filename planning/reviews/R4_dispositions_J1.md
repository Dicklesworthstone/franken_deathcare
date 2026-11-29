# R4 dispositions — J1 (Part 0/I, §7–§12, §26–§28, PLAN_SPINE)

Scope: every change in R4_sub_A, R4_sub_B and R4_sub_C whose location is in §0–§6, §7–§12, §26–§28 or
PLAN_SPINE.md. Files edited: plan_parts/P01_lead.md, plan_parts/P2.md, plan_parts/P4.md and PLAN_SPINE.md. Bead
numbers are J3's final table (R4_dispositions_J3.md). Every number written was recomputed with `python3 -I`.
`python3 -I planning/plan_parts/tools/assemble.py --check` prints no CHECK line (lines=20628, appK_rows=606,
registers_read=2212). No non-table line in the four files exceeds 118 columns, apart from the spine's own pre-existing
table rows.

Counts (J1 rows below): applied 58, adapted 12, rejected 0. Three rows record items that need no J1 change. Items
whose only change lies outside J1's files are listed under FOR J3 / FOR J2 and are not counted.

## Dispositions

change | disposition | where
---|---|---
R4A-01 ODR-06 names the engagement bead and the M0 route | adapted (J3's BD-309, not the review's "BD-305"; adds "BD-004 records the Synthetic/Assumed route at M0") | §0.3a ODR-06
R4A-01 ODR-11 waits for the verifier's engagement | adapted (BD-309) | §0.3a ODR-11; P01 register row
R4A-01 §27.1 GATE-LAW-VERIFIER-00 is Synthetic/Assumed at M0 and re-recorded at engagement before M1 exits | adapted (BD-004, BD-309 cited) | §27.1 Decisions served
R4A-01 spine follows ODR-06 | applied (consistency: M0 Synthetic/Assumed, re-recorded at engagement) | PLAN_SPINE §S7.7
R4A-02 INV-P1…INV-P11 carried verbatim into the plan | applied | §1.5 (new table)
R4A-02 INV-P register rows so App K.1 lists them | applied, each row tagged (R4-A02) | P01 PART-REGISTERS
R4A-02 decision register points at §1.5 | applied | §0.3
R4A-02 spine says where §S11 is carried | applied | PLAN_SPINE §S8 Part I line; §S11 heading
R4A-02 INV-DC-* tokens read as source labels | applied ("B2 INV-DC-BASIS", "B2 INV-DC-CLOCK", "B2 INV-DC-SUPP"; PII as "INV-P10 at runtime; B2 INV-DC-PII", both of the review's options) | §8, §9, §10, §12 (five sites)
R4A-03 §1.3: only an interval wholly ≥ 50% restates the product; anything else, a straddle included, keeps the default | applied | §1.3
R4A-03 BET-1 falsifier uses the same mapping | applied | §2 BET-1; P01 BET-1 register row
R4A-03 §26.18 decide table says what a straddle does | applied (consistency) | §26.18 DECIDE-GYM-VALUE-01 row
R4A-04 / R4B-01 §0.5: a stale assembly fails the check, and the bead cut starts from a clean check | adapted (worded as `assemble.py --check --fresh`, the flag J3 is adding; plain `--check` stays parts-only) | §0.5
R4A-05 §0.2 item 2: E001–E003 are the brief of record | applied ("ODR-01; OPEN-OWNER-1 closed") | §0.2
R4A-05 §0.3a delegation sentence claims only what the table rules | applied (§38 owner rows that no ODR names keep their owner, due date and default) | §0.3a
R4A-06 host load matches E008 | applied (67.6 / 92.0 / 131.7 on 36 cores at evidence time) | §0.2
R4A-08 "near 8%" matches $95–105M | applied ("7–8% … i.e. 7.0–7.8%") | §1.3
R4A-08 spine percentage | adapted (the spine's "≈ 8% … central" is the hypothesis label, which the review says may stay; "7.0–7.8%" added beside it) | PLAN_SPINE §S7.1
R4A-09 §1.2 sample size names its test | applied ("B6 T9; one-sided score test, α = 0.05, power 0.8") | §1.2
R4A-09 §26.13 sample size names its test and gives §1.2's | applied (√-transform, one-sided α = 0.025, power 0.8: 28,592–76,244; score test, α = 0.05: 20,094–53,585, recomputed) | §26.13 rare harm
R4A-10 §9.1 homes are built at M0 | adapted (BD-305 per J3, not "BD-306"; claim support stays M1, BD-074) | §9.1 Homes
R4A-11 ClaimView carries an S0 AnchorRef | applied | §7.4
R4A-11 K-layer naming rule stated where the types are | adapted (a "Layer homes" paragraph lists the S0 newtypes, homes DocRef and LicenceLane in S0 `rights` and cites GATE-LAYER-01; the rule itself stays canonical in §30.5, J3) | §7.4 Layer homes
R4A-11 AnchorRef has one definition | adapted (the review used AnchorRef but did not define it; defined once in §12.4 beside Anchor, with a NOTE register row (R4-A11)) | §12.4; P2 register NOTE
R4A-11 DocRef comment names its S0 home | adapted (comment shortened to "S0 `rights` (§30.5)" to fit 118 columns) | §12.4
R4A-12 GATE-SCALAR-01 runs on every listed ISA; the cross-ISA clause selects while one ISA is listed | applied | §12.6 GATE-SCALAR-01
R4A-12 GATE-DET-01 same conditional | applied | §12.6 GATE-DET-01
R4A-12 gate-semantics table row | applied (blocks M1/M0; the cross-ISA clause selects DeterministicPerIsa) | §12.6 table
R4A-12 OPEN-DET-2 names `kernels.toml` `isas`, owner, due date and default | applied | §12.6 OPEN-DET-2; register row (R4-A12)
R4A-12 GATE-DET-01 / GATE-SCALAR-01 register rows | applied (R4-A12) | P2 register
R4A-12 GATE-GYM-KA-01 same conditional wording | applied | §26.18 GATE-GYM-KA-01; register row (R4-A12)
R4A-12 §26 gate semantics name the selecting clause | applied (consistency) | §26.18 Gate semantics
R4A-12 §26.13 determinism compares digests across the listed ISAs | applied (consistency) | §26.13 Determinism
R4A-13 GATE-CLAIM-01 register row reads NL-1…NL-20 plus fixtures | applied (the §7 register row; §35, §39 and BD-027 are J3's) | P2 register
R4A-14 GATE-CAL-01's nine bands share worlds | adapted ("≥ 0.9609 by the union bound"; the review's "≥ 0.961" is wrong, since 1 − 9 × 0.00434 = 0.96094 < 0.961) | §10.8
R4A-15 epoch count names its lanes | applied (33–45; 34–46 with WONDER final) | §10.5
R4A-16 `page` on non-list verbs | applied (`{protected}` alone on a cut protected list; null otherwise; a list verb's page adds `protected`) | §11.4
R4A-17 blank line before §12.6's gate-semantics heading | applied | §12.6
R4A-18 GATE-AGENT-01-DC defines the family tags the kills read | applied | §28.13, after the arm table
R4A-18 the kills cite the tags | applied (consistency: `claim-read`, `unit`, §28.13) | §7.6 KILL-CLAIM-1; §8.7 KILL-UNIT-1
R4A-19 CustodyCertificate is per channel | adapted (struct of (ExposureMeterId, ChannelCertificate) pairs plus one α index; the margin field is removed, because ODR-03 fixes the margin at 0 and a `HazardMargin` field would let a schema register the non-zero margin the ruling forbids) | §26.4
R4A-19 ChannelCertificate type | applied (Dominance { coupling } or PairedNi { strict }; new register row (R4-A19)) | §26.4; P4 register
R4A-19 ADR-GYM-18 certifies channel by channel by intersection–union at α_i | applied, plus: an untouched channel passes by Dominance; Λ printed, never certified alone; an omitted channel refuses 639; receipts print each channel's bound | §26.3 ADR-GYM-18; register row
R4A-19 §26.9 condition (5) | applied ("per-channel CustodyCertificate (ADR-GYM-18; margin 0, ODR-03)") | §26.9
R4A-19 joint power stated | applied (from the review's analysis: 0.85084² = 0.72393 at α₁, recomputed) | §26.9 Custody NI power
R4A-19 KA-DC-47 known answer | applied (Λ 0.040 → 0.035, EX-6 +0.010, recomputed; KA-DC-47 was unused); "KA-DC-40…47 are recomputed" | §26.12; register row (R4-A19)
R4A-19 GATE-GYM-INFER-01 fixture list adds KA-DC-47 | applied, plus the omitted-channel 639 fixture | §26.18; register row
R4A-19 §26.19 held-here | applied ("0 on every channel (ODR-03; OPEN-GYM-11 closed)") | §26.19
R4A-19 OPEN-GYM-11 rows | applied (consistency: closed by ODR-03, 0 on every channel) | §26.19 table; P4 register
R4A-19 639 note names the omitted channel | applied (consistency) | §26.16
R4A-19 ADR-GYM-09 summary | applied (consistency: certified channel by channel) | §26.3 ADR-GYM-09
R4A-19 spine gym line | applied (consistency: custody certified on every exposure channel at margin 0, ODR-03) | PLAN_SPINE §S7.4
R4A-20 GATE-GYM-INFER-01 body binds KA-DC-45 | applied (two profiles give Λ = 0.03 with maxima 30 and 300 body-h printed; a wrong-unit meter fails to type) | §26.18; register row
R4A-21 ODR-05 cites the §27.6 ladder | applied | §0.3a ODR-05
R4A-21 §27.6 eligibility sentence | applied ("revokes the rung" in place of the ambiguous "it") | §27.6
R4A-21 OPEN-AUTH-1 register row | applied (consistency: closed by ODR-05) | P4 register
R4A-22 CustodyTransfer cites TagDigest to §9.4, holder roles to §22 | applied | §27.7
R4A-23 348 row splits `what: label` and `what: canary` | applied | §27.17 table; FDCARE-REF-348 register row
R4A-23 canary text says a label refusal never quarantines | applied | §27.13 Canaries
R4A-24 GYM-STALE covers 625–629 | applied; the spare note now reads "628, 629, 642 and 646 are spare" (refusal_catalog --checks shows them as FAMILY-SPARE, informational) | §26.16
R4A-25 forestry section numbers marked as forestry's | adapted ("forestry §n", the style of Part IV's other forestry cites, in place of "forestry plan §n"; three sites) | §26.2 F-1…F-15; §26.16; §27.17
R4A-25 part-name citations in Part IV become § refs | applied (61 replacements, e.g. "refusal 472, §17", "= BET-PN-1 (§19.8; B3 BET-DC-GYM-3)", "§30.7 A-04"; only probe names such as ADJ P6/P7 remain) | P4 throughout
R4A-25 part-name citations in §7–§12 | applied ("(P4 F-DC-5)" → "(§26.5 F-DC-5)") | P2
R4A-26 §26.13 FS-1 basis | applied (12 homes × 241.5, SCI FY2025, E229 = 2,898) | §26.13 Cost
R4A-26 §27.8 basis | applied (2,799 = 15 homes × 186.6, SCI core annualized, E362; 0.38 bodies recomputed) | §27.8
R4A-27 §28.1 cites §0.4 (7) | applied | §28.1
R4A-27 §28.13 cites §0.4 (7) | applied | §28.13 KILL-SURF-ERGO
R4B-08(b) §26 cites ODR-03 for the custody margin | applied (same edit as R4A-19 §26.19) | §26.19
R4C-06 ADR-CLAIM-01 names its lift and stack rows | applied ("lift row L-05 and stack row FD-MINE-00 at the full franken_mining pin; §29.5, §30.7"; J3 confirmed both rows at 0647adfd258ee9e36b2fdb3eae538a5edd8bbd53) | §7 ADR-CLAIM-01
R4C-07 §10.8 monitor/investigate verbs have a bead | no §10.8 text change proposed; beads BD-310…BD-313 are J3's | §10.8 (unchanged)
R4C-19 §12 witnesses, quarantine and erasure have beads | no §12 or §27.7 text change proposed; BD-314 (M1) and BD-317 (M2) are J3's | §12 (unchanged)
R4C-23 BD-058 "M0 reads, §7–§16, §24" split | no §7–§12 text change; BD-306…BD-308 are J3's | —
Line-length pass on edited paragraphs | applied (reflowed to ≤ 118 columns; register rows shortened where needed) | P01_lead, P2, P4, spine §S7.4

Rejected: none. Every in-scope change was factually right. Where one was reworded, the row says why.

## FOR J3

- R4A-01: bead BD-309 (verifier engagement, M1); M0 week-1 note that BD-004 records the Synthetic/Assumed route; §39.2
  line; App D row D4; §36 PM-8; §38 OPEN-TRUST-1 row cites BD-309.
- R4A-04 / R4B-01: `assemble.py --check --fresh` (§0.5 now describes it; `--fresh` is not yet in assemble.py). The
  plan of record must be regenerated before the bead cut. The lead does that; J1 did not run assemble.py without
  `--check`.
- R4A-05: RISK-28, BD-018, §39.2 and §39.6 list edits, refusal 259 (§32.7), App F lines.
- R4A-07: the stray Contents bullet built from a TOML `#` comment inside a fence (assemble.py).
- R4A-10: BD-305 (S0 `fdcare-core::ids` and `::count`, M0) and the §41.3/§41.4 edges.
- R4A-11: §30.5 S0 rule and id list (canonical home); LicenceLane and DocRef in S0 `rights`; GATE-LAYER-01 planted
  negative `ClaimView { at: fdcare_ledger::Anchor }`; the §32 LicenceLane comment; BD-305 acceptance names AnchorRef.
- R4A-12: §35 E cells become "blk+sel" for GATE-SCALAR-01, GATE-DET-01 and GATE-GYM-KA-01; §38 OPEN-DET-2 row
  (lead operator, M0 week 1, default one ISA); App H `kernels.toml` `isas` seed lists the build host's ISA only;
  RISK-29.
- R4A-13: GATE-CLAIM-01 as NL-1…NL-20 plus effect, scenario and scalar fixtures in §35, §39 and BD-027.
- R4A-14: §35's GATE-CAL-01 note: "≥ 0.9609 by the union bound" (not "≥ 0.961", which is false).
- R4A-19: KA-DC-47 into §34.5, §35, §39 and BD-230. App D.18's "Two certificate paths" bullet still describes one δ
  against "the registered margin m", and should become per channel, UB(δ_j) ≤ 0, all channels passing. App A.3's
  ADR-GYM-18 and ADR-CUST-06 rows need regenerating (adr_index.py). Check App C lines ~818 and ~863. Sent to J3 by
  message.
- R4A-22: App J.2's CustodyTransfer row regenerates from §27.7.
- R4A-23, R4A-24: App I regeneration (348's two `what` values; 628–629 as declared spares).
- R4A-25: the part-name pass in §29–§41 and the appendices.
- R4C-06: L-05 (§30.7), FD-MINE-00 (§29.5, §39.2), GATE-LIFT-01 per-row pin, L-01…L-05 in §29.7 and App F, at
  0647adfd258ee9e36b2fdb3eae538a5edd8bbd53.
- R4C-07, R4C-19, R4C-23: beads BD-306…BD-308, BD-310…BD-317 as in J3's table.

## FOR J2

- R4A-01: §20.9 OPEN-TRUST-1 row cites BD-309.
- R4A-09: §15.1's 80,279 names its test (one-sided score test, α = 0.05, power 0.8, as §1.2).
- R4A-19: §15.3 ADR-CUST-06 per channel (already applied by J2; matches §26.3 and §26.4 as now written).
- R4A-25: the part-name pass in §13–§25.
- R4A-02: INV-DC-* labels in Part III. A scan now finds no bare INV-DC token in P3A–P3C.
