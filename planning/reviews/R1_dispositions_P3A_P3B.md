# R1 dispositions: P3A (Part III §13–§16) and P3B (Part III §17–§20)

Review integrated: `R1_agy.md` (R1-agy-01…22). Binding inputs: PLAN_SPINE §S7, ADJ-1…14 as amended by D1–D11,
`plan_parts/LEAD_RULINGS.md` L1–L5. Every factual correction was checked against its MOR_CASE `E###`, a path:line or
a `python3 -I` recomputation before it was applied. No ruling was found to conflict with the spine (no
SPINE-CONFLICT). The P2/P4 integrator's FOR OTHER PARTS items addressed to P3A/P3B were applied where they fall inside
§13–§20 (noted below).

Counts: **accept 2 · modify 20 · reject 0 · defer 0.** Rejected sub-parts are named in the Reason column.

## Review changes

| Change | Disposition | Reason | Where applied |
|---|---|---|---|
| R1-agy-01 | modify | Sealed `PriceRef`, `PublishedDocRef` and consumer bytes adopted. `price()` keeps `(list, item)`: the review's `at` argument contradicts ADJ-10 and INV-PRICE-2 (the list in force is resolved first). The sealed output is named `ConsumerDelivery` to match P4 §27.14. `PublishConsumerDoc` is proposed to §27.7 and is reserved until minted (ADJ-2); new refusal 474 | P3B §17.4 types and "Sealed values", Interfaces; §17.5 INV-PRICE-1/2/6; §17.6 row 474; §17.7 authority verb; §17.8 GATE-PRICE-01 |
| R1-agy-02 | modify | Phase-typed `ActRecord<P>`/`ActRef<P>`, `AuthorizedActRef`/`PerformedActRef` and a separate `ObservationRecord` adopted. `ActPhase` is kept as the persisted tag (P4 `HumanAct.phase` cites it); `HumanActRef = PerformedActRef` keeps P2/P4 names valid; a later `Disputed` record is a runtime refusal (124), since a phase that arrives after the reference cannot be a compile-time type | P3A §15.4 (types, "Phases are types"), INV-CUST-3/4/6, GATE-CUSTODY-00; P3B: every `HumanActRef` → `PerformedActRef` |
| R1-agy-03 | modify | Execution act on `Sell`; holder and expiry on `Reserve`; `ReleaseHold`, `TransferRight`, `CancelRight`, `CloseDiscrepancy`; case, slot and stage-2 digest on interments; INV-SPACE-10 binds to §15 and refuses 121. The decedent key is taken from §15's `CaseRecord`, not duplicated in the event. Act comments use L4's row names | P3B §18.3 ADR-SPACE-02; §18.4 types, Interfaces; §18.5 INV-SPACE-3/4/9/10; §18.7 agent table; §18.8 GATE-SPACE-01 |
| R1-agy-04 | modify | Refrigerated storage carries reading, read time and maximum age; straddled or stale readings leave the clock running (P2 NL-16); FMT-CUSTODY-1's keys added to `CustodyLeg`; `InTransfer` names the Give leg and countersign deadline. No `UnilateralLeg` custody *state*: it stays a `DiscrepancyKind` and INV-CUST-2 is reworded, so one fact has one representation. Dry-ice days stay in the law-pack clock | P3A §15.4 types and "Storage is evidence", INV-CUST-2, FMT-CUSTODY-1, GATE-CUSTODY-00 KATs |
| R1-agy-05 | modify | Premise rejected per L5 and D8: the M1 DES carries TX (Synthetic) **and** the 100%-trust member; FL runs as KATs and the PX-DC-1 sign test at M1 and enters the DES at M2 unless the M0 week-2 effort check is cheap (> 20% M1 overhead or machinery past month 6 keeps it out; disagreement register D8). ADR-PN-09 restated; the `by_agy.md` citation replaced by D8 | P3B §19.3 ADR-PN-09; §19.8 GATE-OBL-01 planted line; registers |
| R1-agy-06 | accept | E242 verified: "≥37 quoted different prices on different calls" of 278 providers (13.3%). E242's "nearly 70% needed repeat calls after hours" also applied to P3A | P3B §17.1; P3A §16.5 |
| R1-agy-07 | modify | Verified: 26.45 GiB = 2,218,860 contracts × 200 B × 64 (FS-3 contract state); demand field 39.2 M × 64 × 4 B = 9.34 GiB. The mmap rule is attributed to X7 §3.4, not ADJ-12. Month labels follow L1 rows 6, 7 and 34 (DECIDE-DEMAND-02 registered M2; KILL-DEMAND-1 at M4), not the review's M3/M4 | P3A §14.4 Memory bullet; §14.8 |
| R1-agy-08 | accept | All persisted times use P2's `DcInstant`, `TemporalStamp` and `LegalClock` (`Limit`, `MinimumWait`, `CivilDeadline`) | P3A §15.4, §16.4; P3B §17.4, §18.4, §19.4 |
| R1-agy-09 | modify | (1) `OutsideOption` defined as a struct; (2) `CountCell` re-exported from §32, vintages and forecasts owned by §32/§10 (ALIAS FMT-DEMAND-1 → FMT-FCST-1, FMT-DEMAND-2 → FMT-VINTAGE-1), with a non-persisted `LaneView` kept; (4) GATE-TWIN-01 is run 1, GATE-ATLAS-01 run 2 (L1 row 9). (3) THC quarantine rejected: ADJ-12 and L1 row 25 make THC T1 internal (OPEN-DATA-3) | P3A §13.3, §13.8, §13.9; §14.4 |
| R1-agy-10 | modify | 702 retired to 254 (ALIAS); 175 → exit 7 (L3); sub-families declared per §11.4; P3B fence fixed; 130, 131, 140–144 registered. Rejected: 721 → 263, because 721 refuses presenting a stale lane as current, a stale lane is a knowledge state (L5 R1-sub-17), and 263 is itself aliased to 234 in P2; 162 → exit 7, because a basis does not set an exit (ADR-GUARD-02) | P3A §13.5 INV-ATLAS-4, §13.6, §14.6; P3B §17.6, §18.6, §19.6, §20.6; both registers |
| R1-agy-11 | modify | EDRS and override rows split; override is §27.7's dual-role act (333); no override on 121, 125, 126, 127, 128 or 129 (the review listed 125, 127–129; 121 identity and 126 unilateral leg guard the same chain). 127 (exit 3) vs `custody reconcile` exit 9 clarified | P3A §15.3 ADR-CUST-02; §15.4 reserved-act table and note; GATE-CUSTODY-00 |
| R1-agy-12 | modify | Re-run with `python3 -I` at 1,619.2 cases/yr: 31.1/week, 4-week mean 124.2 (the review's 124.1 is off), SD 11.1, +24.8 = 2.2 SD, 2.7/7.2/23.7%, 0.13/0.35/1.16%. Slack vs structural split adopted at the $205 delta: structural 0–46 cases (≤ $9.5k), planted slack 254–300 ($52.0–61.5k); 1,040 vs 1,460 slots. Configurations named in prose because no FS-1 config ids exist. Rejected: "ShadowTwinOnly"; Shadow already means drafts scored against tenant acts that never leave (§27.5, 329) | P3A §14.1; §16.1 Configurations; §16.8; §16.12 |
| R1-agy-13 | modify | Candidate-bundled reservations (the bundle id is the existing `CandidateId`), capacity-net-of-outage invariant, all-or-none commit (new INV-OPS-8), own-replan `Superseded`. Rejected: new code 159; a partial conflict is 150 with nothing held, and a stale snapshot is exit 6 | P3A §16.4; §16.10 INV-OPS-1/8; §16.13 GATE-OPS-02 |
| R1-agy-14 | modify | `CashAdvanceBasis` typed (16 CFR 453.3(f) marked [U]: no local anchor); INV-PRICE-9 with new 168 (not 167) and INV-PRICE-10 (167); checks in GATE-PRICE-01. Rejected: resizing GATE-FTC-01 to 8 × 38 = 304; cash-advance disclosure is a list-structure check, and 7 × 43 = 301 (0.99%) stays | P3B §17.4, §17.5, §17.6, §17.8 |
| R1-agy-15 | modify | E212 verified: 28.4% is by dollars (339.7/1,198.1 $M); §19.1's 25.8% is the by-count share. `Revocability` (143; E251, E259); payments as `PaymentEvent`s with a `LegalClock` anchored on `PaymentCollected`; `MaturitySettlement` with NY GBL §453 excess refund (E251) | P3B §19.1; §19.4 types, "Payments are events", Interfaces |
| R1-agy-16 | modify | E253 clauses verified and added as table notes (TX's 20-day start event unstated, OPEN-TIME-2); `PrincipalRule` and `Settlor` on `Trust`; principal-invasion guard on 142; OPEN-TRUST-9. Corrected: FMV-intact principal is FL §497.458 *preneed* (E245), not care; the surety bond (E219, purpose [U]) is a §19 `OtherFunding` vehicle, not a trust security | P3B §19.4; §20.1 notes; §20.4; §20.5 INV-TRUST-6; §20.9 |
| R1-agy-17 | modify | Buffered regional extracts; the buffer is at least the 60-minute reach at the speed table's top speed, default 150 km [U] (100 km can truncate at interstate speeds); cross-border check in GATE-ATLAS-01; speed table digest-pinned | P3A §13.3 lane O note, §13.4, §13.8, §13.9 |
| R1-agy-18 | modify | Per-device chain (`device_seq`, `prev`); late legs surface through `fdcare custody trace --late` (M2) rather than a new `reconcile-outage` verb; packet readiness is a computed `Readiness`, never stored flags; incomplete packets return to the preparer and are listed apart (IW-02) | P3A §15.3 ADR-CUST-07; §15.4; §15.7 verbs |
| R1-agy-19 | modify | M2 runs FS-2 synthetic registers only (estate world at M3); ordered `OccupancySlot` with casket and urn capacity; new 139 fires from M2 (FS-1 at M1 is single-depth, L5); error model conditioned on SSURGO soil class (R6 5.02) and burial age (E397 verified: ~30 months, dry soils) | P3B §18.4, §18.5 INV-SPACE-6, §18.6, §18.7, §18.8 |
| R1-agy-20 | modify | BL-D-RW in ADR-DEMAND-03 and DECIDE-DEMAND-01; registered shock mask; `ResidenceToOccurrenceMap` (ModelledUncalibrated). Union per L1 row 6 keeps §14.8's "LB > 0 and point ≥ 10%"; the review's LB > 2% rejected | P3A §14.3 ADR-DEMAND-03/08; §14.4; §14.8 |
| R1-agy-21 | modify | All twelve flags shown, nested under `flags` as §28.6 does (not top-level keys); triage via `--focus custody` (§28.5). A cross-subsystem tier order is §28.5's to define (FOR OTHER PARTS) | P3A §15.7 |
| R1-agy-22 | modify | 167 checks a registered checklist edition (new OPEN-PRICE-7; the "6 disclosures" and "16 categories" counts have no local anchor and stay [U]); AH date qualifier from E266 ("as of 10/14/24"; later changes OPEN); the C044 spine note goes to FOR OTHER PARTS (P3A already says HYPOTHESIS) | P3B §17.4, §17.6, §17.9; P3A §16.8 |

## LEAD_RULINGS rows applied

| Ruling | Applied | Where |
|---|---|---|
| L1 row 2 | OPEN-TRUST-8 default is ADJ-4's split (4 US + 1 CAD); closes on GATE-FA-TOPO-01; master + `fund` + C4 is a test configuration; by_cc wording dropped | P3B ADR-TRUST-09, §20.9 |
| L1 row 3 | OPEN-TRUST-1 due M0 week 2; ALIAS OPEN-SPACE-7, OPEN-LAW-POOL-1, OPEN-ACCT-2 | P3B §18.9, §20.3, §20.9, registers |
| L1 row 4 | DECIDE-CUST-01 registered and read at M1 on D6's criteria; advisory-only until read; ALIAS DECIDE-AUTH-HOLD-01 | P3A §15.8, registers |
| L1 rows 6, 7 | DECIDE-DEMAND-01 union (M1 registered; M2 diagnostic, M4 decision; per domain; 2–8 weeks; BL-D0 and BL-D-RW; X7 and §32.9 power); KILL-DEMAND-1 at M4 per domain with CUSUM; ALIAS KILL-DATA-3 | P3A §14.8, registers |
| L1 row 9 | GATE-ATLAS-01 is run 2 of the audit; GATE-TWIN-01 run 1 | P3A §13.8 |
| L1 rows 11, 12 | DECIDE-OPS-01 covers A′ only (challenger DECIDE-CAP-01); GATE-OPS-06 is the M1 card check, the G06 flip GATE-CAP-02 | P3A §16.2, §16.13 |
| L1 row 13 | ALIAS KILL-ACCT-2 → KILL-TRUST-1; removed from body | P3B §20.8, registers |
| L1 row 14 | DECIDE-OPS-02 and DECIDE-PRICE-02 are rows of DECIDE-GYM-VALUE-01; ALIAS both | P3A §16 intro, §16.13; P3B §17.8; registers |
| L1 row 15 | KA-DC-27 (Mt/G/∞ tail under sinusoidal λ(t), R8:450), KA-DC-28 (two-retort hot-loading makespan, R8:451) | P3A §16.7, §16.8, registers |
| L1 row 16 | KILL-B2-NUMBERS → KILL-ATLAS-1 | P3B §18.10; P3A register ALIAS |
| L1 row 17 | KILL-DC-WEDGE cited as registered in §5 | P3A §15.8 |
| L1 rows 18, 19, 20 | OPEN-CUST-1 → OPEN-LAW-1; OPEN-PN-1 → OPEN-LAW-2; OPEN-CUST-2 → OPEN-AUTH-2 | P3A §15.3, §15.4, §15.9; P3B §19.1, §19.9; registers |
| L1 row 22 | ALIAS OPEN-ACCT-3 → OPEN-PN-7 | P3B register |
| L1 row 23 | OPEN-TRUST-3, -4 become rows of OPEN-ACCT-4 (M2) | P3B §20.9, registers |
| L1 row 24 | OPEN-CUST-5 → OPEN-GYM-11 | P3A §15.3, §15.9, registers |
| L1 row 25 | OPEN-ATLAS-6 → OPEN-DATA-3; THC T1 internal | P3A §13.3, §13.9, registers |
| L1 row 26 | OPEN-CUST-4 default: agents never submit, may prepare a draft; ALIAS OPEN-SURF-3 | P3A §15.4, §15.7, §15.9, registers |
| L1 row 27 | ALIAS OPEN-AUTH-6 and OPEN-SUB-2's recording/bot half → OPEN-PRICE-2 | P3B register |
| L1 row 28 | OPEN-CUST-3 → OPEN-WORK-1 | P3A §15.9, registers |
| L1 rows 29, 30 | OPEN-ATLAS-5 → OPEN-DATA-8, OPEN-ATLAS-9 → OPEN-DATA-5; OPEN-DEMAND-5 → OPEN-FCST-2, OPEN-ATLAS-3 → OPEN-DATA-4, OPEN-PN-2 → OPEN-GYM-3; absorbed OPEN rows replaced by cross-reference lines | P3A §13.3, §13.9, §14.9; P3B §19.9; registers |
| L1 row 32 | GATE-DC-GYM-MARK-01 → GATE-GYM-MARK-01 | P3B §19.8, register |
| L1 row 34 | No M12/M14–M18 labels remain | P3A §14.8, registers |
| L1 row 35 | DECIDE-ATLAS-01 (M3) also settles BET-DATA-2 | P3A §13.8, register |
| L1 row 38 | OPEN-R8-4 row: §15 law lead, M1, treat as reserved | P3A §15.9, register |
| L1 row 40 | GATE-OPS-01 fixture worded per X3 L10 ($4,350 vs $4,160, $190 a contract; E246) | P3A §16.13, register |
| L2 | `law show` → `rules show` (724, 125, 156); `case board` static at M0, `--live` at M1; `gym probe run --class ftc` at M1 | P3A §14.6, §15.6, §15.7, §16.11; P3B §17.7 |
| L3 | §17.6 restated as "family rule per §11.4"; sub-families declared in every block; 175 → exit 7; 128 refuses the plan, 332 the release attempt | P3A §13.6, §14.6, §15.6, §16.11; P3B §17.6, §18.6, §19.6, §20.6 |
| L4 | Event variants cite §27.7 rows by P4's names (`DesignateSaleable`, `PreneedContractExecution`, `Reclaim`, `Disinterment`, `RefundApproved`, `TrustWithdrawal`, `TrustDistribution`, `TrustPolicyAdopted`, `DiscrepancyClosed`); `ConsentCapture` cited on `ConsentRecord` | P3A §15.4; P3B §17.4, §18.4, §18.5, §19.4, §20.4 |
| L5 | R1-agy-05 per D8; new features checked against the no-crate / no-M1-mechanism limit (139 deferred to M2, `trace --late` to M2, Shadow drafts only); stale lane is a knowledge state | P3B ADR-PN-09, §18.6; P3A §14.6, §15.7 |
| D1 | $420 marked "(unsourced; D1)"; $350 base and 0.833 / 0.745 factors stated | P3A §16.1, ADR-OPS-03 |
| D5, D7 | Objection interlock never expires on a clock; advisories scored on precision, delay cost, displaced review minutes and other-case breach-hours | P3A ADR-CUST-05 |

P2/P4 integrator requests applied inside §13–§20: kernel-minted `ConsumerDelivery` with catalogue entry, locale,
editions, list digests, recipient scope, channel and occurrence (P3B §17.4); Countersign record, one occurrence per
leg pair and open-leg holder, occupancy and clock accounting (P3A §15.4, INV-CUST-2); DECIDE-CUST-01 at M1;
OPEN-CUST-4/OPEN-SURF-3; OPEN-CUST-5 → OPEN-GYM-11; KA-DC-27/28; DECIDE-OPS-02 as a DECIDE-GYM-VALUE-01 row.

New register IDs. P3A: KA-DC-27, KA-DC-28, INV-OPS-8, OPEN-R8-4 (row); ALIAS rows for FDCARE-REF-702,
KILL-B2-NUMBERS, OPEN-ATLAS-3/5/6/9, FMT-DEMAND-1/2, KILL-DATA-3, OPEN-DEMAND-5, DECIDE-AUTH-HOLD-01,
OPEN-CUST-1/2/3/5, OPEN-SURF-3, DECIDE-OPS-02. P3B: INV-PRICE-9, INV-PRICE-10, INV-SPACE-10, FDCARE-REF-130, -131,
-139, -140…-144, -168, -474, OPEN-PRICE-7, OPEN-TRUST-9; ALIAS rows for DECIDE-PRICE-02, KILL-ACCT-2, OPEN-AUTH-6,
OPEN-SUB-2 (half), OPEN-SPACE-7, OPEN-PN-1, OPEN-PN-2, OPEN-ACCT-3, OPEN-LAW-POOL-1, OPEN-ACCT-2, OPEN-TRUST-3,
OPEN-TRUST-4, GATE-DC-GYM-MARK-01; NOTE rows for the sub-family declarations and the proposed §27.7 rows.

## FOR OTHER PARTS

- **PLAN_SPINE §S7.1 (lead):** C044 is HYPOTHESIS in MOR_CLAIMS; the spine says PARTIAL.
- **P4 §27.7:** mint `PublishConsumerDoc` (with `act attest publish-consumer-doc`), an at-need interment-right sale
  row (or scope `PreneedContractExecution` to cover at-need sales) and a `TransferRight` row; the release rule should
  name the non-overridable interlocks (121, 125–129); state that `HumanActRef` ≡ P3A's `PerformedActRef` and that
  `ActPhase` is the persisted tag of a phase-typed record. P2, P3C, P5A and App H keep `HumanActRef` (valid alias).
- **P4 §27.4:** `PhaseRecordKind::Observation` vs P3A's separate `ObservationRecord`, which needs no authd: align.
- **P4 §28.5:** a cross-subsystem triage order (custody unknowns and clock breaches; §19 cancellation clocks and §20
  deposit deadlines; §18/§20 discrepancies and R3 residuals; packets not ready).
- **P5B §32:** FMT-DEMAND-1/2 aliases (FMT-FCST-1, FMT-VINTAGE-1) and `CountCell` ownership; 702 retired to 254;
  721 is not 263; THC quarantine withdrawn (L1 row 25); §32.9 cites §14.8's DECIDE-DEMAND-01 and KILL-DEMAND-1
  (ALIAS KILL-DATA-3); GATE-TWIN-01 is run 1; DECIDE-ATLAS-01 settles BET-DATA-2 at M3.
- **P7:** WP line 555's FMT-DEMAND refs; GATE-OPS-02 fuzz adds all-or-none commits; `cemetery estate show` is
  missing from the M2 allowlist; add `case board --live` (M1) and `custody trace --late` (M2); GATE-ATLAS-01's
  cross-border check; DECIDE-DEMAND-02 registered M2.
- **P6 registers:** GATE-PRICE-01 gains the sealed-value, 167, 168 and 474 checks; GATE-OBL-01 runs PX-DC-1 as an
  FL sign test at M1; DECIDE-CUST-01 at M1; KA-DC-27/28, INV-OPS-8, INV-PRICE-9/10, INV-SPACE-10, OPEN-PRICE-7,
  OPEN-TRUST-9 and the aliases above.
- **Appendix I:** new codes 139, 168, 474; 175 exit 7; 702 retired; sub-family declarations ATLAS 700–719, DEMAND
  720–749, CUSTODY 120–129, OPS 150–159, PRICE 160–169, UTTER 461–474, SPACE 130–139, PN 170–174, PN-PII 175,
  TRUST 140–149; regenerate the catalog.
- **P3C:** §25 compiles `MaturitySettlement` and `PaymentEvent` deposit matching; OPEN-ACCT-4 carries OPEN-TRUST-3/-4
  as rows; KILL-ACCT-2 alias; `PrincipalRule` and `Settlor` edition rows (§24); OPEN-LAW-1/2 cited by §15/§19;
  §22 OPEN-WORK-1 absorbs OPEN-CUST-3; §23 DECIDE-CAP-01 and GATE-CAP-02 named as P3A's challenger records.
- **P01 §5:** KILL-DC-WEDGE is cited from P3A §15.8 as registered there.
- **P4 §26:** OPEN-GYM-11 and OPEN-GYM-3 absorb OPEN-CUST-5 and OPEN-PN-2; DECIDE-GYM-VALUE-01 carries the operations
  and pricing rows.

## Agreement

- **Wholehearted:** R1-agy-02, -03, -06, -08, -11, -15, -19; -07's cube correction and -12's slack/structural split.
- **Somewhat (right problem, adjusted fix):** R1-agy-01, -04, -07, -09, -10, -13, -14, -16, -17, -18, -20, -21, -22.
- **Disagree:** R1-agy-05's premise (D8 governs); -09(3) THC quarantine; -10's 721 → 263 and 162 → exit 7; -01's
  `at` argument on `price()`; -12's "ShadowTwinOnly" and 124.1; -13's new 159; -14's GATE-FTC-01 resize; -20's
  LB > 2%; -16's FL care attribution and surety bond as a trust security; -04's `UnilateralLeg` state.
