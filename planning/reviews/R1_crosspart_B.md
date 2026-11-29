# R1 cross-part integration B: P3C (§21–§25), P5A (§29–§31, §33), P5B (§32, App. E, F)

Inputs: `plan_parts/LEAD_RULINGS.md` (L1–L7), `PLAN_SPINE.md`, and the `FOR OTHER PARTS` sections of
`R1_dispositions_P2_P4.md`, `R1_dispositions_P3A_P3B.md`, `R1_dispositions_P3C.md` and
`R1_dispositions_P5A_P5B.md`. Edited: `plan_parts/P3C.md`, `plan_parts/P5A.md`, `plan_parts/P5B.md` only.
No cargo, no file deleted. `awk 'length>118' P3C.md P5A.md P5B.md | wc -l` → 0; `tools/p7_idcheck.py` → 0 missing
tokens on each file.

Verification run: MOR_CASE E207 (9M-26 revenue 1,838.0 + 1,469.0 = 3,307.0), E245 (FL §497.458 principal intact
incl. FMV; licensee "settlor and beneficiary"), E248 (FL §497.464 purchaser-settlor), E251 (NY GBL §453 excess
refunded), E253 (TX care principal "inviolable"), E273 (7,563,664; 4,309,234). `franken_accounting@a9b50b3e`:
`registries/exit_codes.toml` code 6; `refusal_catalog.toml` FA-REF-032/033/034; `verbs.toml:411`, `:1491`;
`crates/fa-model/src/ids.rs:156-158` `entry_vid`. P4 §26.5 F-DC-8; P2 §8.7 OPEN-TIME-2, §9.3 ADR-SUP-02, §9.5
INV-SUP-2; P3B §19.4 `PaymentEvent`, `MaturitySettlement`, §20.4 `PrincipalRule`, `Settlor`; P3A §13.5–§13.6
(G-RENDER, 700, 702 retired), §16.2 (challenger C). `python3 -I` re-ran 41,600/12 ≈ 3,467; /48 ≈ 867; key 60 B
(8+12+6+9+10+7+3+5) and the 48 B example; [73, 110]; 12–49 spares; 51.75–61 per book; 0.48 h, 2.41 h, 25.8 h; 9.6 yr.

## Items addressed to these files

| Source disposition file | Item | Status | Where |
|---|---|---|---|
| R1_dispositions_P2_P4 | §32 frozen release views, complementary suppression across requests and vintages (ADR-SUP-02, INV-SUP-2) | already present; "or a rate derived from one" added to match INV-SUP-2 | P5B §32.6 INV-DATA-3 |
| R1_dispositions_P2_P4 | §32.9 cites §10.8's GATE-TAPE-01 (week-1 manifest, 12/12 faults) | already present | P5B §32.9 |
| R1_dispositions_P2_P4 | §24: F-DC-8 Synthetic edition only inside its frozen Sim family; Shadow needs Verified (ADJ-9) | applied | P3C §24.4 edition-state row and DESIGN paragraph |
| R1_dispositions_P2_P4 | OPEN-TIME-2 edition clock semantics, owner §24 | applied | P3C §24.4 FMT-EDITION-1; §24.9 row; register NOTE |
| R1_dispositions_P2_P4 | §24.8 cites GATE-NOCLAIM-01 | already present | P3C §24.8 |
| R1_dispositions_P2_P4 | §25/§33 staff-controlled Shadow FA posting from M3 | applied in P3C; already in P5A | P3C §25.1; P5A §33.1 |
| R1_dispositions_P2_P4 | `PostingApproved` covers one manifest of N summaries with a digest list | already present; both parts now say digest list and Merkle root, one act per manifest, sealed sample | P3C §25.4; P5A ADR-FA-06 |
| R1_dispositions_P2_P4 | §23.8 DECIDE-CAP-02 → DECIDE-GYM-VALUE-01 row | already present | P3C §23.8; ALIAS row |
| R1_dispositions_P2_P4 | §29 per-kernel det/math closure in `registries/kernels.toml`; OPEN-LIC-1a closes OPEN-GYM-7 | already present | P5A §29.5, §29.7 |
| R1_dispositions_P3A_P3B | FMT-DEMAND-1/2 aliases → FMT-FCST-1, FMT-VINTAGE-1 | applied | P5B registers (ALIAS rows) |
| R1_dispositions_P3A_P3B | `CountCell` ownership | applied | P5B §32.4 type comment; register NOTE |
| R1_dispositions_P3A_P3B | 702 retired to 254 | applied | P5B §32.7 trigger note; ALIAS FDCARE-REF-702 → 254 |
| R1_dispositions_P3A_P3B | 721 is not 263 | already present (263 retired to 234) | P5B §32.7 |
| R1_dispositions_P3A_P3B | THC quarantine withdrawn (L1 #25) | already present | P5B §32.3, §32.7, §32.10 |
| R1_dispositions_P3A_P3B | §32.9 cites §14.8's DECIDE-DEMAND-01, KILL-DEMAND-1 (ALIAS KILL-DATA-3) | already present | P5B §32.9; registers |
| R1_dispositions_P3A_P3B | GATE-TWIN-01 is run 1; DECIDE-ATLAS-01 reads BET-DATA-2 at M3 | already present | P5B §32.9 |
| R1_dispositions_P3A_P3B | §25 compiles `MaturitySettlement` and `PaymentEvent` deposit matching | applied | P3C §25.4 new DESIGN paragraph |
| R1_dispositions_P3A_P3B | OPEN-ACCT-4 carries OPEN-TRUST-3/-4 as rows (M2) | already present; CAD-basis wording aligned with the IFRS default | P3C §25.9 |
| R1_dispositions_P3A_P3B | KILL-ACCT-2 alias | already present | P3C registers |
| R1_dispositions_P3A_P3B | `PrincipalRule` and `Settlor` edition rows (§24) | applied | P3C §24.4 aspect table and DESIGN paragraph |
| R1_dispositions_P3A_P3B | OPEN-LAW-1/2 cited by §15/§19 | applied | P3C §24.9 |
| R1_dispositions_P3A_P3B | §22 OPEN-WORK-1 absorbs OPEN-CUST-3 | already present | P3C §22.9; ALIAS row |
| R1_dispositions_P3A_P3B | §23 DECIDE-CAP-01, GATE-CAP-02 named as §16's challenger records | applied (DECIDE-CAP-01 is §16's centralized challenger C; GATE-CAP-02 already the one G06 gate) | P3C §23.8; register |
| R1_dispositions_P3A_P3B | P2, P3C, P5A keep `HumanActRef` (≡ `PerformedActRef`) | already present; no change | P3C §25.4; P5A §33.6 |
| R1_dispositions_P3C | §33.8 takes 503–505 fix hints | already in §33.8 prose; 505 cell and prose refined (human `fa entity add` from the adopted BookPlan, never the bridge); 503/504 cells keep short forms (full text overflows 118 columns) | P5A §33.8 |
| R1_dispositions_P3C | drop "501–507 match §25.6" | already absent | P5A §33.8 |
| R1_dispositions_P3C | one name set (FMT-FAKEY-1, FMT-POSTMAN-1, FaCommand/§33.6, INV-FA-6/7, G-FA-PRINCIPAL, 507 KeyReused, ReportingBasis) | applied in P3C, which lacked FMT-EVIDMAN-1, FaCommand, ADR-FA-08, INV-FA-6/7, 508 PrincipalScope, ReportingBasis/BookPlan.basis (P5A already defined all) | P3C §25.1, §25.3, §25.4, §25.5, §25.6 |
| R1_dispositions_P3C | §33.4: 4 US books default proved by GATE-FA-TOPO-01, pre-named minimal-n fallback | applied: fallback added to the §33.4 packing bullet (ADR-FA-04 had it); CAD row says IFRS default | P5A §33.4 |
| R1_dispositions_P3C | C2 on the same regional books; GATE-ACCT-PACK-01 alias | already present | P5A §33.4; registers |
| R1_dispositions_P3C | BET-FA-1 window from evidence-complete E | already present; E now worded as in KILL-ACCT-1 (the manifest's `PostingApproved` act) | P5A §33.10 |
| R1_dispositions_P3C | holder "controller or trustee", not "licensed human" | applied in the L7 form | P5A ADR-FA-06, §33.5; register |
| R1_dispositions_P3C | §32 adopts §25.8's rounding sentence | applied | P5B §32.9 GATE-PUB-01 |
| R1_dispositions_P3C | 17,106K kept `conflicted` | already present | P5B §32.1, §32.3, §32.9 |
| R1_dispositions_P3C | GATE-PUB-01 M0 clause = FY2025 + 9M-2026 identities (E207) | applied (9M identity added; FY2025 via KAT-DC-19) | P5B §32.9 table, bullet, register |
| R1_dispositions_P3C | INV-DATA-7 cited by INV-WORK-4 | already present | P5B §32.6; P3C §22.5 |
| R1_dispositions_P5A_P5B | §25.7 slot order and side states Refused, Held (KeyReused/PlanChanged/Unmapped), OutcomeUnknown, Superseded, Drift | applied (Held reasons and Superseded added) | P3C §25.7; ADR-ACCT-03 |
| R1_dispositions_P5A_P5B | §25.6 cites §33.8 for 501–509 | already present; which codes fire before FA vs at the bridge reconciled with §33 | P3C §25.6; NOTE row |
| R1_dispositions_P5A_P5B | §25.6 drops "record stale plans and idempotency mismatches as conflicts" | already absent | P3C §25.6 |
| R1_dispositions_P5A_P5B | FA-REF-034 internal re-dry-run; 032/033 → 507 KeyReused; other exit-6 ids → 507 Unmapped | applied (P3C had witness aborts re-planning, against §33.5's table) | P3C §25.6 |
| R1_dispositions_P5A_P5B | `fdcare fa reconcile --key` only reconcile verb; `finance compile` not `prepare` | already present | P3C §25.7 |
| R1_dispositions_P5A_P5B | KILL-ACCT-1 window from E; DECIDE-ACCT-01 | already present; P5A's BET-FA-1 now cites DECIDE-ACCT-01 | P3C §25.8; P5A §33.10 |
| R1_dispositions_P5A_P5B | `PostingApproved` holder conflict (P3C controller or trustee; P4/P5A controller only) | applied per L7 in both parts | P3C §25.4; P5A ADR-FA-06, §33.5 |
| R1_dispositions_P5A_P5B | VerificationState with two distinct humans (R1-sub-11) | already present (`DistinctReview`) | P3C §24.4–§24.5 |
| R1_dispositions_P5A_P5B | §21 card route (EquipmentCard over FMT-SURF-1/CardPin; 181 → 533; G-CARD-BOX; DECIDE-FSIM-02) | already present | P3C §21.3–§21.8; registers |
| R1_dispositions_P5A_P5B | GATE-ACCT-INVAR-01 on every basis with `policy_objects.toml` applicability | already present | P3C §25.4, §25.8 |
| R1_dispositions_P5A_P5B | ADR-LAW-02 statute-watch (snapshot sources, automatic review from M2, 114) | already present | P3C §24.3 |
| R1_dispositions_P5A_P5B | KILL-LAW-3 budget in curator-hours | already present (budget is OPEN-LAW-5) | P3C §24.8–§24.9 |
| R1_dispositions_P5A_P5B | §25.8 parity cites GATE-PUB-01 (9M-2026 at M0, DECIDE-PUB-01 for Q4-2026) | applied (DECIDE-PUB-01 named) | P3C §25.8 |
| R1_dispositions_P5A_P5B | TX KATs TX-02/TX-03 | already present as modified by P3C's integrator (floor = KAT-DC-09; seller-solicited 10,600 with a §19-range number) | P3C §24.8 |
| R1_dispositions_P5A_P5B | GATE-ACCT-FOOT-01 cites GATE-FA-TOPO-01's packing witness | already present | P3C §25.8 |
| R1_dispositions_P5A_P5B | 262 and 700 refuse the same act (observation) | applied per L7: 262 = ingest write, 700 = render; each cites the other; G-IGNORANCE re-scoped to 262 | P5B §32.6, §32.7; registers |
| LEAD_RULINGS L7 | `PostingApproved` holder: controller (operating books), trustee or documented delegate (trust, care-fund books); one act per PostingManifest; roles, never agents | applied | P3C §25.1, §25.4, §25.6; P5A ADR-FA-06, §33.5 |
| LEAD_RULINGS L3 / L7 | 501–509 defined once in §33.8; §25 cites | already present | P5A §33.8; P3C §25.6 |

Items in these four files that target other parts (P2, P3A, P3B, P4, P6, P7, appendices, spine) were not touched.

## FA bridge name map

| Name | Defined in P5A | Cited in P3C |
|---|---|---|
| FMT-FAKEY-1 (`FaKey`, `Gen` 0–99, ≤ 60 B) | §33.4 grammar; §33.6 types; ADR-FA-03 | §25.3 ADR-ACCT-03; §25.4 |
| FMT-POSTMAN-1 / `PostingManifest` (digest list, Merkle root, sealed sample seed) | §33.6; ADR-FA-06 | §25.4 text and type comment |
| FMT-EVIDMAN-1 / `EvidenceManifest` (no free text) | §33.6; §33.5; ADR-FA-06 | §25.4 text and `PostingEvidence` |
| FMT-FAVERBS-1, `FaCommand`, ADR-FA-08 | §33.3; §33.6 | §25.1; §25.5 G-ACCT-PROOF |
| INV-FA-6 (no FA write before `Reviewed`) | §33.7 | §25.4; §25.5 |
| INV-FA-7 (only `FaCommand` values) | §33.7 | §25.1; §25.5 |
| INV-FA-2 (504) · G-FA-SPAN (505) · G-FA-PII (213) | §33.7 | §25.6 · §25.6 · §25.5 |
| G-FA-PRINCIPAL, 508 PrincipalScope (and FaSide) | §33.7; §33.8 | §25.3; §25.6 |
| 501–509 and exits | §33.8 (one definition) | §25.6 cites; NOTE row |
| 507 reasons KeyReused / PlanChanged / Unmapped / GenerationLimit; `HoldReason` | §33.5 table; §33.6; §33.8 | §25.3; §25.6; §25.7 |
| FA-REF-034 re-dry-run; 032/033 → KeyReused; other → Unmapped | §33.1; §33.5 | §25.6 |
| `SlotState`: Planned → Prepared → Reviewed → Imported → PlannedAtFa → Committed; Refused, Held, OutcomeUnknown, Superseded, Drift | §33.5; §33.6 | §25.7; Superseded also §25.3 |
| `ReportingBasis` / `BookPlan.basis` (UsGaap, Ifrs, Aspe; CAD IFRS default) | §33.6; ADR-FA-04; §33.4 CAD row | §25.3 ADR-ACCT-02; §25.4 policy objects |
| 4 US + 1 CAD default, GATE-FA-TOPO-01 witness, minimal-n fallback (5 expected) | ADR-FA-04; §33.4; §33.10 | §25.3 ADR-ACCT-02; §25.8 |
| `PostingApproved` holder (L7) | ADR-FA-06; §33.5 | §25.4 (same sentence); §25.1; §25.6 |
| `fdcare fa submit --prepare`, `fdcare fa reconcile --key` | §33.8 | §25.6; §25.7 |
| `fdcare finance explain`, `fdcare finance compile` | cited §33.8 ("§25's `finance` verbs link by key") | defined §25.7 |
| Evidence-complete time E | §33.10 BET-FA-1 (same wording) | §25.8 KILL-ACCT-1 |
| BET-FA-1 | §33.10 | §25.8 KILL-ACCT-1, DECIDE-ACCT-01 |
| KILL-ACCT-1, DECIDE-ACCT-01, `CloseCalendar` | cited §33.10 | defined §25.8; §25.4 |
| GATE-ACCT-FOOT-01, GATE-ACCT-INVAR-01 | cited §33.10 | defined §25.8 |
| `entry_vid(book, principal_scope, key)` | §33.1; §33.5 | §25.3 |
| ADR-FA-03 ↔ ADR-ACCT-03 (`fdcare1:` frozen before the first M3 post) | §33.3 | §25.3 |
| OPEN-FA-2 (absorbs OPEN-ACCT-5) | §33.12 | §25.9 |
| `HumanActRef` (≡ `PerformedActRef`, L7) | §33.6 `OutboxRecord.review` | §25.4 |

## New conflicts for other owners

- P4 §27.7 still registers `PostingApproved` with holder "controller" only; L7 requires the controller/trustee rule
  that P3C §25.4 and P5A ADR-FA-06 now state. FS-3's regional books hold both operating and trust/care-fund
  entities, so both parts add that a manifest's family group never mixes the two; P4 §27.7 should say the same.
- P3B §20.4 annotates `PrincipalRule::Inviolable` as "TX, NY, ON care, E253"; E253 states "inviolable" for TX only.
  P3C §24.4 cites TX alone.
