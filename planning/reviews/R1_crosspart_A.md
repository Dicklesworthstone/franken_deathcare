# R1 cross-part integration A: P2 (§7–§12), P4 (§26–§28), P3A (§13–§16), P3B (§17–§20)

Inputs: `## FOR OTHER PARTS` of the four R1 disposition files, `plan_parts/LEAD_RULINGS.md` L1–L7, PLAN_SPINE.
Only items addressed to the four files above are applied; items for other parts are summarised in one row each.

Counts (rows below): **applied 20 · already present 18 · not applied 5** (each: another part's file).

| Source disposition file | Item | Applied / already present / not applied (reason) | Where |
|---|---|---|---|
| R1_dispositions_P2_P4 | P3B §17: kernel-minted `ConsumerDelivery`; §17 adapter sole submitter | already present | P3B §17.4, INV-PRICE-1 |
| R1_dispositions_P2_P4 | P3B: OPEN-PRICE-2 absorbs OPEN-AUTH-6 | already present | P3B §17.9 registers (ALIAS) |
| R1_dispositions_P2_P4 | P3B event variants cite renamed rows | already present | P3B §18.4, §19.4, §20.4 |
| R1_dispositions_P2_P4 | P3A: Countersign record in the phase types | already present | P3A §15.4 `Performed` |
| R1_dispositions_P2_P4 | P3A: Give/Receive legs on one occurrence | already present | P3A §15.4 `CustodyLeg` |
| R1_dispositions_P2_P4 | P3A: open-leg holder, occupancy and clock accounting | already present | P3A INV-CUST-2 |
| R1_dispositions_P2_P4 | P3A: OPEN-CUST-4 default absorbs OPEN-SURF-3 | already present | P3A §15.9, registers |
| R1_dispositions_P2_P4 | P3A: DECIDE-CUST-01 registered and read at M1 | already present | P3A §15.8 |
| R1_dispositions_P2_P4 | P3A: OPEN-CUST-5 → OPEN-GYM-11 | already present | P3A §15.9, registers |
| R1_dispositions_P2_P4 | P3A: KA-DC-27/28 renumbering | already present | P3A §16.7, §16.8, registers |
| R1_dispositions_P2_P4 | P3A: DECIDE-OPS-02 is a DECIDE-GYM-VALUE-01 row | already present | P3A §16.13, registers |
| R1_dispositions_P2_P4 | §13: OPEN-SUP-1 carries the CMA delineation; no CD → CMA edge until pinned | applied | P3A §13.4 Markets, §13.9, register NOTE |
| R1_dispositions_P2_P4 | §17.8: DECIDE-PRICE-02 is a DECIDE-GYM-VALUE-01 row | already present | P3B §17.8 |
| R1_dispositions_P2_P4 | §23.8 DECIDE-CAP-02; P5B, §24, §25/§33, P01, P6/P7, appendices, spine, §29 | not applied (not my files) | — |
| R1_dispositions_P3A_P3B | P4 §27.7: mint `PublishConsumerDoc` with `act attest publish-consumer-doc` | applied | P4 §27.7 row + note; P3B §17.4, §17.7 cite it |
| R1_dispositions_P3A_P3B | P4 §27.7: at-need interment-right sale (L7: distinct row) | applied: `AtNeedRightSale` | P4 §27.7, §26.7, GATE-RESERVED-01; P3B §18.4, INV-SPACE-4 |
| R1_dispositions_P3A_P3B | P4 §27.7: `TransferRight` row | applied | P4 §27.7, §26.7; P3B §18.4 |
| R1_dispositions_P3A_P3B | P4 §27.7: release rule names non-overridable 121, 125–129 | applied | P4 §27.7 phase validation step 3 |
| R1_dispositions_P3A_P3B | P4: `HumanActRef` ≡ `PerformedActRef`; `ActPhase` is the persisted tag (L7) | applied | P4 §27.4 code comment and bullets, NOTE |
| R1_dispositions_P3A_P3B | P4 §27.4: `PhaseRecordKind::Observation` vs `ObservationRecord` (L7) | applied: variant removed, P3A canonical | P4 §27.4, ADR-AUTH-04, §27.7 Lifecycle, INV-AUTH-3 |
| R1_dispositions_P3A_P3B | P4 §28.5: cross-subsystem triage order | applied | P4 §28.5 "Order across subsystems" |
| R1_dispositions_P3A_P3B | P4 §26: OPEN-GYM-11 and OPEN-GYM-3 absorb OPEN-CUST-5, OPEN-PN-2 | applied (ALIAS rows were present) | P4 §26.19 cross-reference line |
| R1_dispositions_P3A_P3B | P4 §26: DECIDE-GYM-VALUE-01 carries the operations and pricing rows | applied, with the capital row | P4 §26.18; NOTE → three ALIAS rows |
| R1_dispositions_P3A_P3B | Spine, P5B, P7, P6, App I, P3C, P01 items | not applied (not my files) | — |
| R1_dispositions_P3C | P3B §20.8: KILL-TRUST-1 drops "(KILL-ACCT-2, §25)" | already present | P3B §20.8 |
| R1_dispositions_P3C | P3B §20.9: OPEN-TRUST-3/-4 due M2 as OPEN-ACCT-4 rows; -4 fixes the CAD basis | applied | P3B §20.9 note, register ALIAS rows |
| R1_dispositions_P3C | P3B: OPEN-TRUST-8 default per L1 row 2 | already present | P3B §20.9, ADR-TRUST-09 |
| R1_dispositions_P3C | P3B §19: seller-solicited TX KAT, 10,000 + 600 → 10,600 (E249) | applied as KAT-DC-34 | P3B §19.1, §19.8 GATE-PRENEED-01, registers |
| R1_dispositions_P3C | App D.4 half of the TX KAT | not applied (not my file) | — |
| R1_dispositions_P3C | P4 §27: define `HumanId` | applied (with `HumanRoleKey`) | P4 §27.4, NOTE |
| R1_dispositions_P3C | P4 §27: `PostingApproved` manifest coverage | already present | P4 §27.7 |
| R1_dispositions_P3C | P4 §27: `PostingApproved` holder trustee or controller (L7) | applied | P4 §27.7 row and note, NOTE |
| R1_dispositions_P3C | P4 §27: `PolicyAdopted`, `CapitalApproved` | already present | P4 §27.7 |
| R1_dispositions_P3C | P5A, P5B, P7, P6, appendices, spine items | not applied (not my files) | — |
| R1_dispositions_P5A_P5B | P2 §10: G-TAPE cites 234, not "§32's snapshot code" | applied | P2 §10.7, register G-TAPE |
| R1_dispositions_P5A_P5B | P2 §10.8: GATE-TAPE-01 (f) refuses 250, 251, 252, 221, 234 (read exits 4), 226 | applied | P2 §10.8, register |
| R1_dispositions_P5A_P5B | P3A §14.8: power 0.40–0.58 (n_eff 11.7–18.8) and 0.69–0.78 (24–30) | applied (recomputed) | P3A §14.8 DECIDE-DEMAND-01 |
| R1_dispositions_P5A_P5B | P3A §13.8: joint pass 0.991 / 0.715 / 0.271 / 0.003 | applied (recomputed) | P3A §13.8 GATE-ATLAS-01 |
| R1_dispositions_P5A_P5B | `PostingApproved` holder mismatch (P3C vs P4) | applied on the P4 side (L7) | P4 §27.7 |
| R1_dispositions_P5A_P5B | 262 vs 700 refuse the same act (L7: two stages) | applied on the P3A side | P3A §13.6 700 row and note, register |
| R1_dispositions_P5A_P5B | P3C, P6, P7, appendices, spine items | not applied (not my files) | — |
| LEAD_RULINGS L7 | `HumanActRef` kept by P2 | already present (no change) | P2 §7.4 |
| LEAD_RULINGS L7 | OCR/ASR admission at M2 | already present: no OCR/ASR milestone text in the four files | — |

## Verification

- `python3 -I`: P(Binomial(60, p) ≥ 57) = 0.9969 / 0.8943 / 0.6473 / 0.1374 at p = 0.99 / 0.97 / 0.95 / 0.90;
  cubes 0.9907 / 0.7151 / 0.2712 / 0.0026. Φ(0.5√n − 1.96) = 0.4014 (11.7), 0.5824 (18.8), 0.6878 (24),
  0.7819 (30). X4 §2.4 read: its 0.41/0.61 are n_eff 12/20, not the 11.7–18.8 range.
- MOR_CASE E249: lump sum $10,000 → retain $1,000, deposit $9,000; purchaser cancel with $600 earnings → $9,300;
  seller-solicited refunds everything plus earnings → $10,600.
- KAT-DC sweep over `planning/**/*.md`: 01–33 used or reserved (33 = P5B §32.3 non-splice); 34 unused anywhere.
- Codes checked against their owners: 102 (P2 §8.6; §9.4's CD → CMA row), 234/221/226 (P2 §10.7), 250–252 and 262 (P5B
  §32.7), 121/125–129 (P3A §15.6), 140 and 172 (P3B §19.6, §20.6), GATE-DIL-01 (P3C §23.8).
- `awk 'length>118' P2.md P4.md P3A.md P3B.md | wc -l` = 0.

## Conflicts found (for the lead or the other cross-part integrator)

1. Appendix J.2 has no rows for `PublishConsumerDoc`, `AtNeedRightSale` or `TransferRight`; J.2/J.3/J.6 need them.
2. P5A §33 ADR-FA-06 says `PostingApproved` is "held by the authorized controller as §27.7 registers it"; §27.7 now
   registers controller or trustee (L7).
3. P3C §24 (l. 842) says the seller-solicited TX KAT's number "comes from §19's range": it is KAT-DC-34; App D.4
   should register it under the same id.
4. P6_lead's OPEN register lists OPEN-TRUST-3/-4 due M3 (l. 884, 962) against L1 row 23 and P3B/P3C's M2.
