# R1 dispositions — P3C (§21–§25)

Integrator: P3C. Review integrated: `planning/reviews/R1_sub.md` (37 changes). Binding inputs: `LEAD_RULINGS.md`
(L1–L6), `PLAN_SPINE.md`, `ADJ_lead_X1-X7.md` (ADJ-4, -6, -9, -10, -11), `disagreement_register.md` (D1, D3, D4,
D8). Edited: `planning/plan_parts/P3C.md` only (1,306 lines; `awk 'length>118'` → 0; `tools/p7_idcheck.py P3C.md`
→ 0 missing tokens). No cargo, no file deleted, no other part edited.

Counts for the 20 changes with a P3C target or a P3C side: **accept 14, modify 6, reject 0, defer 0**. The other
17 target only P5A/P5B (listed at the end).

## Review changes

| Change | Disposition | One-line reason | Where applied |
|---|---|---|---|
| R1-sub-02 | accept | Nothing may reach FA (no erasure, E090 V18) before review; raw documents stay in FDC's CAS (L5) | §25.4 triple text and `PostingEvidence`; §25.5 G-ACCT-PROOF; §25.7 slot order |
| R1-sub-03 | accept | FA exit 6 covers plan-invalidated and key conflict (`exit_codes.toml` code 6; `verbs.toml:411`, verified at HEAD `1a8b673b`); a gen+1 on a reused key double-posts | §25.3 ADR-ACCT-03; §25.6 split by `refusal_id`, 507 `KeyReused` held |
| R1-sub-07 | accept | ≈ 3,467 summaries a month (41,600/12, re-run) make per-summary acts unworkable; window anchored to evidence-complete time | §25.4 `PostingApproved` over a PostingManifest, CloseCalendar; §25.8 KILL-ACCT-1 E window; new DECIDE-ACCT-01 |
| R1-sub-08 | accept | 61 `writes = true` FA verbs at the pin (counted); bridge limited to read, manifest, dry run, commit | §25.1; §25.4 allocation row and slot paragraph (no `fa allocate`); §25.5 |
| R1-sub-10 | accept (P3C side) | `entry_vid(book, principal_scope, key)` at `ids.rs:158` (verified); re-send under a rotated principal is a new entry | §25.3 ADR-ACCT-03 (G-FA-PRINCIPAL cited); §25.5 INV-ACCT-2 |
| R1-sub-11 | modify | Person-level distinctness made unrepresentable (`DistinctReview` over `HumanId`, L4); `Superseded { by }` not adopted as a verification state because it would drop the verifier record replay needs; supersession stays in `supersedes` | §24.3 ADR-LAW-02; §24.4 types and note; §24.5 INV-LAW-3; §24.8 planted same-person edition |
| R1-sub-14 | modify | Accepted in full (EquipmentCard over CardPin/surfaces, 181 retired to 533, G-ASSET-DOMAIN delegates to G-CARD-BOX, world reads cards, bridge only for scenes, DECIDE-FSIM-02); extended by re-keying `asset card` by asset so it is not a second card-query path beside §31's `card show`/`surface query` | §21.3, §21.4, §21.5, §21.6, §21.7, §21.8 |
| R1-sub-16 | accept (P3C side, L5) | M0 must not wait on SCI's calendar; 9M-2026 cells verified (E207: 1,838.0 + 1,469.0 = 3,307.0) | §25.8 GATE-PUB-01 clause |
| R1-sub-19 | accept (P3C side) | Natural-person licensee rows are PII; §22 needs them only for spot checks | §22.5 INV-WORK-4 |
| R1-sub-20 | modify | C2 in one book leaves 12–49 spares (< 64, re-run); packing witness adopted; but the default stays the spine/ADJ-4 four US books (§S7.9), proved by GATE-FA-TOPO-01, with minimal n (five expected) as a pre-named ADR fallback rather than "n = packing result" as default | §25.2 C2 row; §25.3 ADR-ACCT-02 |
| R1-sub-21 | accept | Policy objects are US-GAAP-shaped; Park Lawn is IFRS (R4 §3.3, verified); ASPE kept as [U] (not in local sources) | §25.3 ADR-ACCT-02; §25.4 policy objects; §25.8 GATE-ACCT-INVAR-01; §25.9 OPEN-ACCT-4 |
| R1-sub-22 | accept | One reconcile path per slot; `finance prepare` renamed `finance compile` and hands off to `fa submit` | §25.7 |
| R1-sub-24 | accept (P3C side) | Discrete events need `e` + occurrence index; generation 0–99; ≤ 60 B under FA's 64 B | §25.3 ADR-ACCT-03; §25.4 `PostingIntent` comment and slot paragraph |
| R1-sub-26 | modify | No crate (rows of the existing snapshotter); per L5 no new M1 mechanism, so sources are registered from M0, the diff shows in `doctor --scope law`, and the automatic review trigger plus Shadow staleness (114) start at M2 | §24.3 ADR-LAW-02; §24.7 doctor row |
| R1-sub-27 | accept (P3C side) | Truncated cooler trajectories need a declared envelope past `valid_until` | §21.8 KILL-ASSET-1 |
| R1-sub-30 | accept (P3C side) | Verified: ADJ-6 fixes 2 retorts (72.5% / 87.0% re-run); $11k = 40 × (420 − 145) rests on B4's unsourced $420; D1 factors 205/275 = 0.745, 350/420 = 0.833 (re-run) | §23.4 D1 restatement; §23.8 GATE-CAP-01's $80 marked abstract ($25/$55/$70, B4:44) |
| R1-sub-32 | accept (P3C side) | All P3C identities re-run (7,563,664; 4,309,234; 14,559; 82.4–88.3%; 13.9%; 0.997%; $498; 866.7); one rounding rule stated for §25 and §32; 17,106K anchored (R4:831) | §25.8 |
| R1-sub-33 | accept | MOR_CLAIMS: C043 and C044 both HYPOTHESIS (checked); P3C was right; C044 added beside C043 | §23.1 |
| R1-sub-34 | modify | §25.8 parity paragraph now headed as GATE-PUB-01's clause; KILL-LAW-3 gets a unit (reviewer-hours per verified cell-quarter) but no sourced number exists, so the value is a new OPEN-LAW-5 with owner, deadline and fail-closed default | §24.8 KILL-LAW-3; §24.9 OPEN-LAW-5; §25.8 |
| R1-sub-35 | modify | E249 verified; the first-year floor already exists as KAT-DC-09 (App D.4: max(1,800, 1,000) = 1,800), so it is cited, not re-added; the seller-solicited case (10,000 + 600 = 10,600, re-run) is added with its KAT-DC number left to §19's range | §24.8 GATE-LAW-KAT-01 |

## LEAD_RULINGS rows applied

| Ruling | Applied as | Where |
|---|---|---|
| L1 row 1 | GATE-ACCT-FOOT-01 cites GATE-FA-TOPO-01's packing witness | §25.8 |
| L1 row 2 | OPEN-TRUST-8 closes on GATE-FA-TOPO-01; default is ADJ-4's regional split; C2 test-only | §25.2, §25.3 |
| L1 row 3 | OPEN-ACCT-2 → OPEN-TRUST-1 (M0 week 2; one care instrument per cemetery) | §25.3, §25.9; ALIAS row |
| L1 row 10 | GATE-LAW-NOCLAIM-01 → GATE-NOCLAIM-01; §24.8 cites §11.5 | §24.8; ALIAS row |
| L1 row 11 | DECIDE-CAP-01 is the challenger-lane record; G03 for A′ is DECIDE-OPS-01 | §23.8 |
| L1 row 12 | GATE-CAP-02 is the one G06 flip gate; GATE-OPS-06 keeps its M1 card check | §23.8 |
| L1 row 13 | KILL-ACCT-2 → KILL-TRUST-1; §25 keeps only its accounting consequences | §25.8; ALIAS row |
| L1 row 14 | DECIDE-CAP-02 → capital and diligence row of DECIDE-GYM-VALUE-01 (diagnostic M1, decision M2) | §23.8; ALIAS row |
| L1 row 18 | OPEN-LAW-1 due M0 week 1, TX holding-clock, waiting-period and authorization rows | §24.9; ALIAS rows OPEN-LAW-TX-1, OPEN-CUST-1 |
| L1 row 21 | OPEN-ACCT-5 → OPEN-FA-2 (M2) | §25.9; ALIAS row |
| L1 row 22 | OPEN-ACCT-3 → OPEN-PN-7 | §25.9; ALIAS row |
| L1 row 23 | OPEN-ACCT-4 umbrella (M2) with rows OPEN-TRUST-3, -4 | §25.9 |
| L1 row 28 | OPEN-WORK-1 (M1) absorbs OPEN-CUST-3; licensed-funeral-director default carried | §22.9; ALIAS row |
| L1 row 31 | GATE-FSIM-GRAD → DECIDE-FSIM-02 | §21.8; ALIAS row |
| L2 `rules show` | Already canonical in §24.7; no `law show` anywhere in P3C | — |
| L2 milestones | Verb tables carry §39's milestones: §21 M2, §22 M1, §23 capital M1 / diligence M2, §25 finance M2, `public reproduce` M0; §24 added at M0 for a uniform template | §21.7–§25.7 |
| L3 114 | EditionStale exit 3 → 6, fix text for a stale read | §24.6 |
| L3 sub-families | App I.4's groups named as sub-families in each refusal table (181 retired) | §21.6, §22.6, §23.6, §24.6 |
| L3 501–507 | Defined once in §33.8; §25.6 cites them and says which §25 raises | §25.6; NOTE row |
| L4 R1-sub-11 | Two distinct humans enforced in the edition type | §24.4 |
| L4 act ids | `PostingApproved` (may cover one manifest by digest list), `PolicyAdopted`, `CapitalApproved` named | §23.7, §25.3, §25.4 |
| L5 | R1-sub-02/03/08/10 accepted; R1-sub-16 applied to §25.8; new-feature test applied to R1-sub-26 (moved to M2) and R1-sub-07 (M2/M3 only, no crate) | as above |

Registers: new DECIDE-ACCT-01, OPEN-LAW-5; ALIAS rows for FDCARE-REF-181, GATE-FSIM-GRAD, OPEN-CUST-3,
DECIDE-CAP-02, GATE-LAW-NOCLAIM-01, OPEN-LAW-TX-1, OPEN-CUST-1, KILL-ACCT-2, OPEN-ACCT-2, -3, -5; 501–507 rows
replaced by a NOTE; changed meanings updated. Other parts already mirror several of these ALIAS rows from the
canonical side (P2, P3A, P3B, P5A), matching the program-wide pattern; Appendix A dedupes.

**SPINE-CONFLICT:** §S7.1 cites "C044, PARTIAL"; `MOR_CLAIMS.jsonl` has C044 (and C043) HYPOTHESIS. P3C follows
§S2 ("cite only with their audited status") and keeps HYPOTHESIS. The lead should correct §S7.1 (R1-sub-33).

## FOR OTHER PARTS

- **P5A §33.8:** take P3C's fix hints for 503 ("Recompile reviewed monthly summaries"), 504 ("Repack whole
  jurisdictions within the per-book limits") and 505 ("Correct effective date/entity or document valid
  activation"; replaces "`fa entity add`", which R1-sub-08 makes a human-principal verb); drop "501–507 match
  §25.6".
- **P5A §33:** P3C §25 now cites these review-defined names: FMT-FAKEY-1 (`m`/`e` slots, generation 0–99),
  FMT-POSTMAN-1, `FaCommand`/verb allowlist (§33.6), INV-FA-6, INV-FA-7, G-FA-PRINCIPAL, 507 reason `KeyReused`,
  `ReportingBasis` in `BookPlan`, slot order `Prepared → Reviewed → Imported`. If P5A names any differently, tell
  P3C. Also: §33.4's FS-3 row should keep 4 US books as default, proved by GATE-FA-TOPO-01, with a pre-named
  minimal-n fallback; C2 on the same regional books; the GATE-ACCT-PACK-01 → GATE-FA-TOPO-01 alias belongs there;
  BET-FA-1's window should read "24 h of evidence-complete time E"; the posting-approval holder is "authorized
  controller or trustee", not "licensed human".
- **P5B §32:** adopt §25.8's rounding sentence in GATE-PUB-01 and keep 17,106K as `conflicted` (R1-sub-32);
  GATE-PUB-01's M0 clause is P3C's FY2025 plus 9M-2026 identities (E207). INV-DATA-7 is cited by INV-WORK-4.
- **P3B:** §20.8 KILL-TRUST-1 drops "(KILL-ACCT-2, §25)"; §20.9 OPEN-TRUST-3/-4 due M2 as OPEN-ACCT-4's rows
  (OPEN-TRUST-4 also fixes the CAD book basis); OPEN-TRUST-8 default per L1 row 2; §19/App D.4 registers the
  seller-solicited TX KAT (lump sum 10,000 + 600 earnings → 10,600, E249) under the next free KAT-DC id.
- **P4 §27:** define `HumanId` (the person behind a `HumanRoleKey`; agents have none) or name the existing type
  §24.4 should use; mint `PostingApproved` (manifest coverage, holder trustee or controller), `PolicyAdopted`,
  `CapitalApproved` (L4).
- **P7_lead:** §39.4's M2 list reads `finance explain|compile` (drop `prepare|reconcile`); §21–§25 now carry
  milestones (R23 resolved, §24 at M0); "Kills armed at M3" replaces KILL-ACCT-2 with KILL-TRUST-1; BD-165's
  DECIDE-CAP-02 becomes DECIDE-GYM-VALUE-01's capital row.
- **P6_lead / appendices:** register DECIDE-ACCT-01 and OPEN-LAW-5; §36 KILL-ACCT-2 paragraph becomes the alias;
  regenerate App I (181 retired, 114 → 6, 501–507 single-defined, P3C sub-families named) and App A aliases.
- **Lead (spine §S10):** the 501–509 owner is §33 (§25 cites), consistent with L3.

## Agreement

- **Wholeheartedly agree:** R1-sub-02, -03, -07, -08, -10 (the FA write path was the real risk: pre-review
  writes into a book that cannot erase, gen+1 double posts, an open verb surface, principal-bound vids), -14's
  substance, -16, -19, -21, -22, -24, -27, -30, -32, -33.
- **Somewhat agree:** R1-sub-11 (right control, but `Superseded` as a verification state loses replay
  evidence); R1-sub-20 (packing witness yes, displacing the spine's default no); R1-sub-26 (good feature, wrong
  milestone under L5); R1-sub-34 (unit yes, invented number no, so an OPEN); R1-sub-35 (half of it already exists
  as KAT-DC-09).
- **Disagree:** none outright.

## Not targeting P3C (left to the P5A/P5B integrator)

R1-sub-01, -04, -05, -06, -09, -12, -13, -15, -17, -18, -23, -25, -28, -29, -31, -36, -37.

## Verification run

- MOR_CASE E249 (TX ch. 154 retention, floor, seller-solicited), E273 (footings, 14,559), E281/E283 ($350, single
  2021 source), E207 (9M-26 revenue), E090 V18 (no ErasureCut); MOR_CLAIMS C043, C044 = HYPOTHESIS.
- `~/projects/franken_accounting` (HEAD `1a8b673b`; review pin `a9b50b3e`; lines unchanged): `ids.rs:158`
  `entry_vid`; `exit_codes.toml` code 6; `verbs.toml:411` plan invalidation; `:1491` self-sourced attestation
  "not yet enforced"; `:884` one functional currency; 61 `writes = true`; `allocate`, `approve`, `erase`,
  `capability`, `principal`, `period`, `entity` present.
- B4:44 ($80 fixture, $25/$55/$70), B4 §3.3 ($420 vs $145); X5 §5.1 (658–695, TX ≈ 70, 41.6k/yr); R4 §3.3 (Park
  Lawn IFRS), R4:831 (17,106K); ADJ-6 (2 retorts).
- `python3 -I` re-ran every number above plus 2.485%, 82.4/85.3/88.3%, 13.91%, 0.997%, 14.285714, 21.666667,
  KAT-DC-09's 1,000 retained / 1,000 trusted / 1,800 floor, [73, 110], 51.75–61 per book.
