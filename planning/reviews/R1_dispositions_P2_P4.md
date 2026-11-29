# R1 dispositions: P2 (Part II §7–§12) and P4 (Part IV §26–§28)

Review integrated: `R1_cod.md` (R1-cod-01…22). Binding inputs: PLAN_SPINE §S7, ADJ-1…14 as amended by D1–D11,
`plan_parts/LEAD_RULINGS.md` L1–L5. Every factual correction was checked against its MOR_CASE `E###` or path:line
before it was applied (sibling repos read-only).

Counts: **accept 16 · modify 6 · reject 0 · defer 0.**

## Review changes

| Change | Disposition | Reason | Where applied |
|---|---|---|---|
| R1-cod-01 | accept | Positive unreserved classification before release; world checks first (forestry :7289–7320) | P4 §27.3 ADR-AUTH-02, §27.5, §27.6 (R1 slots, R3 proposal-only, ladder), §27.7 AgentEffect release, §27.16 INV-AUTH-13 and G-RESERVED, §27.17 307, §27.19 GATE-RESERVED-01 and GATE-PROMOTE, §28.12 |
| R1-cod-02 | modify | Phase records, commit-time recheck and open-leg accounting adopted; kept the numbered rule with all existing codes (330, 317, 331, 332/343, 333, 342, 341) | P4 §26.3 ADR-GYM-06/09, §26.4, §26.5 F-DC-1, §26.7 step 4, §26.18 GATE-GYM-GATEPROC-01, §27.4 PhaseRecordKind, §27.7 phase validation and lifecycle, §27.8 interlocks, §27.16 INV-AUTH-3; P2 §9.4 TransferReceipt, §9.5 INV-ID-2, §9.6 GATE-SUP-01 |
| R1-cod-03 | accept | E242 is a provider/sweep count (verified); kernel-minted delivery is the only consumer egress | P4 §26.10, §27.3 ADR-AUTH-09, §27.14, §27.16 INV-AUTH-11, §27.19 GATE-UTTER-01; P2 INV-CLAIM-5 |
| R1-cod-04 | accept | One product lattice; labels at resolution, read, cache and response; purpose-bound bridge | P4 §27.4 Label, §27.13, §27.16 INV-AUTH-10, §27.19 GATE-LEAK-DC-01, §28.8; P2 §7 confidentiality and WorldRef |
| R1-cod-05 | modify | DispatchClaimed, atomic exposure, Unknown keeps exposure adopted (forestry :7347–7377); kept the situation→refusal table so 314/315/327/328 stay discoverable | P4 §27.4 EffectState, §27.8 self-withdrawal, §27.11, §27.16 INV-AUTH-14, §27.17, §27.18 note, §27.19 GATE-EFFECT-01 (new), §28.7 jobs |
| R1-cod-06 | accept | Cutoff proof needs an independent accepted time; WONDER misses lost, StatCan recoverable (E322, E326) | P2 §10.1, ADR-FCST-07, INV-FCST-1/5, ForecastRecord `cutoff`, row 225, §10.8 GATE-TAPE-01 (g), §12.3 witnessing, WitnessReceipt, GATE-ANCHOR-01, OPEN-LEDGER-1 |
| R1-cod-07 | modify | Frozen primaries, valid e-process and assessments by cut adopted; ADJ-8 ρ/φ deflation kept as the planning rule feeding DECIDE-FCST-01, and log-domain restriction uses existing 228 | P2 ADR-FCST-01/04/05, §10.5, ForecastRecord, ForecastAssessment, ScoringRule `Log{min_mass}`, scores bullet, INV-FCST-2/6, rows 228/230, KILL-FCST-1; P4 §26.10, PX-DC-19 |
| R1-cod-08 | accept | Whole-body ids, private computed fields, view/body split (mining 0647adfd lib.rs verified) | P2 §7.3 ADR-CLAIM-05/07, §7.4 Claim/ClaimView/WorldRef, NL-18, INV-CLAIM-3/4, GATE-CLAIM-01, §11.4 structural-counters sentence |
| R1-cod-09 | accept | Limits earliest/waits latest; gap, fold and inclusive-cutoff fixtures recomputed with zoneinfo; E253 states no TX start event | P2 §8.1, ADR-TIME-03, §8.5, INV-TIME-3, GATE-TIME-01, OPEN-TIME-2; P4 §26.5 F-DC-2 (KA column "§8.5 fixtures"), F-DC-5, KA-DC-14 |
| R1-cod-10 | accept | Differencing across requests and vintages is reconstruction; CMA edge needs a pinned delineation | P2 ADR-SUP-02, change-of-support table and `Exact` rule, INV-SUP-2 (E321 [1,9] noted), GATE-SUP-01, OPEN-SUP-1 |
| R1-cod-11 | accept | Committed head, dependency-closed anchors, one authority record per operation, historic bytes kept | P2 ADR-LEDGER-01/03, LedgerRecord `deps`, Frame, CommittedHead, Anchor, §12.4 framing and recovery, INV-LEDGER-6 (new), GATE-LEDGER-01 |
| R1-cod-12 | accept | Certificates bind build and target; compare canonical output; exogenous/endogenous RNG domains (philox.rs:1 verified) | P2 §12.1, ADR-DET-02, Certificate comment, KernelCtl note, numerics, GATE-DET-01; P4 §26.13, GATE-GYM-KA-01 |
| R1-cod-13 | accept | Synthetic editions admitted only in their frozen Sim family; Shadow read/prepare; family axes per ADJ-6 with D8's pack valve | P4 §26.5 F-DC-8, §26.6 (axes, classifier, cap), §26.18 GATE-GYM-COURT-01 bands with basis/period/tolerance, §27.5 |
| R1-cod-14 | accept | Signed quote and atomic admission; FWER 4.67%/4.76% guaranteed, 4.59%/4.69% only under independence (recomputed) | P4 §26.3 ADR-GYM-01, §26.4 ConfirmationRequest and SealerCall, §26.9 FACT, §26.12 KA-DC-20, §26.13 budgets, §26.15 INV-GYM-8/13, §26.17 verbs |
| R1-cod-15 | modify | Paired contrasts, registered δ_NI, union-bound power (n = 195), cost 16.3 µs and 1,471-pair case adopted (recomputed); kept the eight enumerated conditions because P6 §34 cites "all eight conditions of §26.9" | P4 §26.3 ADR-GYM-08, §26.9 promotion, §26.13 power and cost, §26.18 GATE-GYM-MACHINERY-01 and GATE-GYM-COST-01; P2 GATE-CAL-02 |
| R1-cod-16 | accept | Obligation-keyed marks, one contribution per shortfall, r ≤ g reported as bound or Unmarkable (C071 VERIFIED) | P4 §26.3 ADR-GYM-05, §26.5 F-DC-4, §26.6 r × g row, §26.9 mark rules, §26.11 PX-DC-4, §26.18 GATE-GYM-MARK-01 and KILL-GYM-MARK |
| R1-cod-17 | modify | Diagnostic separated from BL-7 and receipts made lane-specific; D2's one-trace four-arm design replaces the three-arm comparison; tier labels fixed per ADJ-1 | P4 §26.1, §26.4 Receipt comment, §26.10, §26.14 surrogates, §26.18 DECIDE-GYM-VALUE-01 and DECIDE-GYM-03 |
| R1-cod-18 | accept | One validator for CLI/HTTP/stdio; stdio closed without verified identity; one anchor shape and the twelve real flag keys | P2 §11.4 envelope JSON; P4 §28.2, ADR-SURF-05, §28.4 comment, §28.5, §28.6 JSON, §28.7 jobs/batches/byte limit, §28.9, INV-SURF-6/7, rows 545/548, OPEN-SURF-1 |
| R1-cod-19 | accept | Mechanism tests with paired legitimate paths; zero-failure bounds only for IID suites; std-only does not settle E115 | P4 §26.3 ADR-GYM-03, §26.11 paragraph, §26.18 GATE-SEAL-01, GATE-GYM-PX-01, GATE-GYM-LIVE-01, KILL-GYM-SEAL, §26.19 OPEN-GYM-7, §27.19 GATE-LEAK/ADVISORY/AUTH/UTTER, §28.13 GATE-AGENT-01-DC, control arm, GATE-MCP-01, KILL-SURF-ERGO |
| R1-cod-20 | accept | Anchors re-verified: mining 9,587/10,738 lines; E322/E380/E384/E242; StatCan 142/210 days; C labels from MOR_CLAIMS | P2 §7.1, §10.1, §10.4, §10.5, §12.1, C002/C115 labels; P4 §26.2–§26.19 C labels, §26.6 E301 [U], §26.7, §26.9 terminal share, §26.11 P1 figures withheld, §26.12 KA-DC-15/18, §26.14 E384, §26.18 GATE-GYM-BASE-01, §27.2 C118 |
| R1-cod-21 | accept | World binding by milestone; environment selects context only; attest on authd's CLI; imports stage candidates; E301 [U] | P4 §27.3 ADR-AUTH-11, §27.5, §27.18 world and attest rows, §28.5, §28.10, §28.12 |
| R1-cod-22 | modify | Runtime descriptor checks and exact-decimal statutory rounding adopted; kept the "FA unit + i128 mantissa + MoneyBasis" heading | P2 ADR-MONEY-01, §8.4, INV-MONEY-1, GATE-UNIT-01 |

## Lead rulings applied (L1–L5)

| Ruling | Applied as | Where |
|---|---|---|
| L1 row 4 | DECIDE-CUST-01 (P3A, M1, D6 criteria) cited; advisory-only until read | P4 §27.3 ADR-AUTH-05, §27.8 |
| L1 row 5 | DECIDE-GYM-GATE-01 (M1) registered; BET-GYM-2 is its bet; ≥ 0.5×; 0.84 toy-conditional | P4 §26.1, §26.7, §26.18, registers |
| L1 row 8 | GATE-TAPE-01 one record: (a)–(e) plus §32's week-1 manifest (a) and 12/12 faults (f) | P2 §10.8 |
| L1 row 10 | GATE-NOCLAIM-01 canonical; alias removed from body | P2 §11.5, ALIAS row |
| L1 row 14 | DECIDE-GYM-VALUE-01 parent; OPS-02/PRICE-02/CAP-02 per-domain rows; diagnostic M1, decision M2 | P4 §26.18, NOTE |
| L1 row 15 | KA-DC-2/3 keep deposits; P3A's answers are KA-DC-27/28 | P4 §26.12, NOTE |
| L1 row 24 | OPEN-GYM-11 absorbs OPEN-CUST-5; links MOR D002; due M1 | P4 §26.19, ALIAS row |
| L1 row 26 | OPEN-SURF-3 row removed; OPEN-CUST-4 cited (agents never submit; may prepare a draft) | P4 §28.14, ALIAS row |
| L1 row 27 | OPEN-AUTH-6 row removed; OPEN-PRICE-2 (M1) cited | P4 §27.20, ALIAS row |
| L1 row 30 | OPEN-DEMAND-5 → OPEN-FCST-2; OPEN-PN-2 → OPEN-GYM-3 | P2 and P4 ALIAS rows |
| L1 row 32 | GATE-GYM-MARK-01 canonical; NOTE aliases converted to ALIAS rows | P4 §26.18, registers |
| L1 row 33 | KILL-GYM-MARK carries all triggers | P4 §26.18 |
| L1 row 34 | Checked: no M12/M14–M18/M24 month labels in P2 or P4 | — |
| L1 row 37 | GATE-AGENT-01-DC kind S, never an M1 exit by itself, gates the M2 surface freeze | P4 §28.13 |
| L1 row 38 | OPEN-R8-4: owner §15 law lead; M1; fail-closed treat as reserved | P2 §8.1 |
| L1 row 39 | PX-DC-5 and PX-DC-13 named defences; P90 response and abandonment endpoints | P4 §26.4 Endpoints, §26.11, registers |
| L2 | `case board` static at M0, `--live` at M1; `law` → `rules`; `gym probe run --class ftc` at M1 (already present); `fdcared` not allowlisted through M1 | P4 §28.8, §28.12, §26.17 |
| L3 | Sub-family rule and Appendix I.4 groups before GATE-REG-01; 332 at the release attempt, 128 at the plan; 263/264 → 234/221 | P2 §11.5 GATE-REG-01, ALIAS rows; P4 §27.17, §28.6 example, NOTE |
| L4 | DesignateSaleable, Reclaim, PreneedContractExecution; nine new act ids; ConsentCapture in ADJ-2's union; three persona classes; AC0–AC2; PostingApproved manifest | P4 §26.7, §27.6, §27.7, ALIAS and NOTE rows |
| L5 R1-agy-05 / D8 | M1 DES carries TX (Synthetic) and the 100%-trust member; FL as KATs at M1, DES at M2 unless cheap | P4 §26.6 |
| L5 R1-sub-04 | OPEN-GYM-7 closes on OPEN-LIC-1a (M0 week 1) | P4 §26.3, §26.19 |
| L5 R1-sub-10 | Effect occurrence key independent of principal rotation | P4 §27.11, GATE-EFFECT-01 |
| L5 R1-sub-16 | No GATE-TAPE-01 clause waits on an external release date; live availability reported apart | P2 §10.8 |
| L5 R1-sub-17 | Stale lane is a knowledge state: reads exit 4; only gate-eligible scoring refuses 234 | P2 §10.7 |
| L5 new-feature rule | GATE-EFFECT-01, new invariants, endpoints and personas add no crate and no M1 mechanism beyond the existing effect FSM, HumanActModel and ADJ-6/D8 world | P2, P4 |

No `SPINE-CONFLICT` found.

## Agreement

- **Wholeheartedly (18):** 01, 02, 03, 04, 06, 08, 09, 10, 11, 12, 13, 14, 16, 18, 19, 20, 21, 22.
- **Somewhat (4):** 05 (deleting the refusal table hides registered codes), 07 (n_eff stays the ADJ-8 planning
  rule rather than vanishing), 15 (the eight enumerated conditions are cited by P6 §34 and stay), 17 (superseded
  in design by D2's four-arm diagnostic).
- **Disagree (0).**

## New IDs

P2: INV-LEDGER-6; ALIAS rows for GATE-LAW-NOCLAIM-01, OPEN-DEMAND-5, FDCARE-REF-263, FDCARE-REF-264.
P4: GATE-EFFECT-01, DECIDE-GYM-GATE-01, INV-GYM-13, INV-AUTH-13, INV-AUTH-14, INV-SURF-7, PX-DC-5 and PX-DC-13
rows; 14 ALIAS rows. P4's body is now 1,484 lines, over the 1,100–1,300 target.

## FOR OTHER PARTS

- **P3B §17:** define the kernel-minted `ConsumerDelivery` type (catalogue, locale, edition, GPL, recipient scope,
  channel, occurrence) with the §17 adapter as sole submitter; OPEN-PRICE-2 absorbs OPEN-AUTH-6. Event variants
  cite the renamed rows (DesignateSaleable, Reclaim, PreneedContractExecution).
- **P3A §15–§16:** ActPhase needs a Countersign record (P4 §27.4 `PhaseRecordKind`) and Give/Receive legs bound to
  one occurrence; open-leg holder, occupancy and clock accounting; OPEN-CUST-4 default absorbs OPEN-SURF-3;
  DECIDE-CUST-01 is registered and read at M1 (P3A says M2); OPEN-CUST-5 → OPEN-GYM-11; KA-DC-27/28 renumbering;
  DECIDE-OPS-02 becomes a DECIDE-GYM-VALUE-01 row.
- **P5B §32:** frozen release views with complementary suppression across requests and vintages (P2 ADR-SUP-02,
  INV-SUP-2); §32.9 cites GATE-TAPE-01 in §10.8 for the week-1 manifest and 12/12 planted faults.
- **§24:** F-DC-8's Synthetic-edition admission inside a frozen Sim family and Verified-for-Shadow rule must match
  §24 and ADJ-9; OPEN-TIME-2's edition clock semantics (owner §24); §24.8 cites GATE-NOCLAIM-01.
- **§25 / §33 (P5A):** staff-controlled Shadow FA posting from M3; `PostingApproved` covers one manifest of N
  summaries with a digest list.
- **§13:** OPEN-SUP-1 now includes the CMA delineation vintage; no CD → CMA edge until pinned.
- **§17.8, §23.8:** DECIDE-PRICE-02 and DECIDE-CAP-02 become DECIDE-GYM-VALUE-01 rows (diagnostic M1, decision M2).
- **P01 §1.3:** DECIDE-GYM-VALUE-01 wording follows D2's one-trace four-arm diagnostic.
- **P6 / P7:** register GATE-EFFECT-01 (M1) and DECIDE-GYM-GATE-01 (M1); GATE-AGENT-01-DC is kind S and gates the
  M2 surface freeze, not an M1 exit; P6 §34's "eight conditions" citation still holds; GATE-CAL-02 and
  GATE-GYM-MACHINERY-01 use N = 2,000 exactly.
- **Appendices A / I / J:** carry all ALIAS rows above; J.2 names and ids for rows 15–18, 20–24, 26–28; J.6 persona
  rows (consumer consent, purchaser countersign, owner or board); I.4 groups as sub-families before GATE-REG-01.
- **Spine §S10 (lead applies):** owner columns add §9.5 and §10.7 for 200–249.
- **§29:** pin each BitwisePortable kernel's det/math closure in `registries/kernels.toml`; OPEN-LIC-1a ruling
  closes OPEN-GYM-7.
