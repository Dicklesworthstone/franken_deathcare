# R4 dispositions — J2 (§13–§25; parts P3A, P3B, P3C)

Scope: every change in `R4_sub_A.md`, `R4_sub_B.md`, `R4_sub_C.md` whose location is in §13–§25, applied in place to
P3A (§13–§16), P3B (§17–§20) and P3C (§21–§25). Bead numbers are J3's final numbering (`R4_dispositions_J3.md`).
New register rows end with `(R4-B07)`-style tags (round 4, reviewer B, finding 07). Every changed figure was
recomputed with `python3 -I` (listed per row). Checks after the last edit: `assemble.py --check` prints no CHECK line;
`refusal_catalog.py --checks` shows only the informational E022-LEGACY / FAMILY-SPARE / EXIT-SEMANTIC-REVIEWED lines;
`p7_idcheck.py` 0 missing; `alias_map.py` 0 flagged; `p6_gate_arith.py` 159 checks, 0 mismatches; no line over 118
columns in the three parts.

**Counts (§13–§25 change units):** applied 32 · adapted 9 · rejected 0. Two further consistency edits (bottom table)
follow from accepted changes and are not counted.

## Reviewer B (main source)

| Change | Disposition | Where |
|---|---|---|
| R4B-01 plan of record stale | Not J2's location (§0.5, `assemble.py`; J1/J3). §24.9's OPEN-OWNER-LAW-1 row is current in the parts; it was over 118 columns and is shortened (meaning kept: M1, lead operator, Synthetic/Assumed; Sim only) | §24.9 |
| R4B-02 GATE-ATLAS-01 pass rule, per-type samples, attempts | Applied. Pass/fail on 60 `SameAs::Site` per state only; `LegalEntity` and `OperatesAt` 60 each (180 a state, 540 a run), select never fail; frozen hashed matcher, ≤ 2 attempts on disjoint draws; P(pass within two) 1.000 / 0.919 / 0.469 / 0.005 (recomputed: 0.9999 / 0.9189 / 0.4688 / 0.0052). KILL-ATLAS-2 and both register rows match | §13.8; registers |
| R4B-03 GATE-DEMO-11 (d) `known` | Applied: `estimated` with the 10% observation error; 5.7 = $k a year of EVSI per one-time $k (recomputed E[A] 96, EVPI 21.5, EVSI 17.1, regret 4.4) | §13.8 |
| R4B-04 INV-ATLAS-1 states | Applied: every state but `known`/`estimated` (seven, matching §7's list); `estimated` only as an interval; register row | §13.5 |
| R4B-05 GATE-SPAWN-01 `blk` vs KILL-SPAWN-1 | Applied: selects the arrival source; ≤ 2 attempts (second needs a new field digest, 740 on a stale one); fallback worlds face the same bands, a failure there is `FailedMachinery` and blocks M1; KILL-SPAWN-1 and registers | §14.8 |
| R4B-06 (a) INV-DEMAND-1 code | Applied: 101 `BasisMismatch` (§8.6); §14.6's "Basis mixing is a 100–109 refusal" sentence now cites 101 too | §14.5, §14.6 |
| R4B-06 (b) BD-236 "three fixtures" | J3 (bead table) | §41 |
| R4B-06 (c) ADR-DEMAND-11 arms | Adapted: applied to the ADR, and the same error fixed in §14's lead paragraph ("varying the forecast information while … controller stay fixed" → one input per arm; arm (iv) varies the policy) | §14 lead, §14.3 |
| R4B-06 (d) 219 B cells | Applied: 219 B cell-draws (3.42 B cells × 64); recomputed 219.04 B, 3.4226 B, 9.346 GiB, 87.3× | §14.3 |
| R4B-07 KILL-CUST-1 and the Sev-0 halt | Applied: the kill adds the restriction, never lifts the halt; record stays `FailedMachinery`, M1 held; new **OPEN-CUST-13** (owner · M1; M1 held, act human-scheduled) in §15.9 and the register | §15.8, §15.9; registers |
| R4B-08 (a) per-unit `CustodyUnknown` | Applied | §15.5 INV-CUST-2 |
| R4B-08 (b) margin closed by ODR-03 | Applied (merged with R4A-19): ADR-CUST-06, §15.9 "Held elsewhere", ALIAS OPEN-CUST-5 meaning | §15.3, §15.9 |
| R4B-08 (c) G-IRREV code | Applied: 342 (exit 6, AUTH-STALE, §27.17; checked in §27.17's table) | §15.5; register |
| R4B-09 (a) mutants 4 and 12 | Applied: 341 and 342 (§27.17; 341 is exit 7, 342 exit 6) | §16.11 |
| R4B-09 (b) INV-OPS-2/-8 stale code | Applied: 231 `StaleBasis` (exit 6, §12.5) | §16.10; register |
| R4B-09 (c) KA-DC-52 estimands | Applied, merged with R4C-12 (both estimands named): ρ 0.04621; 4.52% → 9.14 removals a year; 9.35 first calls a year; 50.98% → 103.2 removals; 144.3 contacts (all recomputed). GATE-OPS-09 checks each estimand on its own | §16.5, §16.13 |
| R4B-10 sealed price kinds vs §30.5 | Adapted. Applied: every consumer-slot type in `utter`; `utter::seal::{contracted, settlement, service_plan}` (`pub(crate)`), call sites restricted by `xtask check-seals` (`registries/seals.toml`; run by GATE-LAYER-01); GATE-PRICE-01 planted call and layer probe; register NOTE. Adapted because moving `ServicePlanView` verbatim would keep fields of service types (`PlanLine`, which nothing defines, and `ElementChange`), recreating the `utter → service` edge: `utter` now declares render-ready `ViewLine`/`ViewChange`, `ServiceSpecId` is an S0 id, and `service::view()` maps onto them | §17.4, §17.8; register |
| R4B-11 interment/disinterment subject `Unit` | Applied: `Disinter` names `(RemainsUnitId, OccupancySlot)` units, one act per unit; INV-SPACE-10 per unit (App. J rows 6, 8 checked: subject `Unit`); GATE-SPACE-01 fixtures (unit, unit-to-case, stage-2 → 121; case subject → 341; one of two urns) | §18.4, §18.5, §18.8; register |
| R4B-12 ON day 30 vs day 31 | Applied: default first election day 31, $1.73 (recomputed 1.7278); $1.67 at day 30 once verified (1.6722); `RetentionLeg` comment | §19.1, §19.4 |
| R4B-13 GATE-PRENEED-01 bead closure | Adapted (§19 side): KAT-DC-40's clause when OPEN-PN-12 is still open at M2 is "recorded as not applicable (naming OPEN-PN-12)"; the gate is decided on its other clauses. The proposed `NotApplicable{OPEN-PN-12}` is not one of §34.3's gate-record outcomes, so it is worded as a clause record, not a new outcome. Beads → J3 (BD-318…BD-320, BD-151/-279 narrowing, E10) | §19.8 |
| R4B-14 M1 gates needing M2 capabilities | Applied: GATE-TRUST-01 keeps scope (R3-D20) and points the statement fixtures to GATE-CARE-01, which gains them (on GATE-DATA-04 (e)'s statement; checked in §32.9); GATE-OBL-01 yields the delta set, GATE-ACCT-CORR-01 gains (f); registers | §19.8, §20.8, §25.8 |
| R4B-15 (1) KILL-TRUST-1 effect | Applied: §25's suspension stated in the owning section; register | §20.8 |
| R4B-15 (2) INV-TRUST-9 code | Applied: 490 for an adequacy word, 493 for a number on an `Unsupported` projection (§11.4 rows checked) | §20.5 |
| R4B-15 (3) C1 fixture dates | Applied: March 2027 collection due 2027-04-30 (FL 30 days after month end, §20.1 note; date recomputed) | §20.8 |
| R4B-16 sensor/ventilation state before any bead | Applied (§21 side): `SensorBinding` built at M1; GATE-ASSET-01's sensor row is the M2 re-run of the M1 fixtures. Adapted form: one table row (the review's wrapped row would render as two rows), no bead number in body text. Beads → J3 | §21.4, §21.8 |
| R4B-17 (1) card read path | Applied: `fdcare-cards` from M2 (§30) | §21.3 ADR-ASSET-02 |
| R4B-17 (2) allocation residual | Applied: cumulative rounding; per-case values stated (1,428/1,429 ¢; 2,166/2,167 ¢; floor rule would put 2,428 ¢ and 4,166 ¢ on the last case; all recomputed, sums exact) | §21.8 |
| R4B-18 GATE-CAP-01 milestone and inputs | Applied (§23 side): M1, re-run on the full FS-1 family at M2 (bead number left to §41); register. BD-120 edges → J3 | §23.8 |
| R4B-19 GATE-LAW-KAT-01 scope | Applied (§24 side) with one adaptation: runs every KAT registered for ≤ this milestone, re-run each milestone; at M2 KAT-DC-42/-43, and KAT-DC-40 only once OPEN-PN-12 admits its study (consistent with R4B-13). §34.5 column, KAT-DC-06 pin, consumption sentence, §35 row → J3 | §24.8; register |
| R4B-20 (1) BD-242 TX-draw clause | J3 | §41 |
| R4B-20 (2) 1910.1048 reading owner | Applied: D14 rows cite new **OPEN-WORK-6** (law verifier · M2; Sim values, 188) in §22.9 and the register | §24.4, §22.9 |
| R4B-21 (1) key length | Applied: ≤ 61 bytes (§33.4) | §25.3 ADR-ACCT-03 |
| R4B-21 (2) entity scope | Applied: 658–695 US entities plus 1 CAD book (84 + 46 + 38 + 489 + 1…38 = 658…695 recomputed) | §20.3 ADR-TRUST-09 |
| R4B-21 (3) OPEN-TRUST-3/-4 named | Applied | §20.9 |
| R4B-22 effect classes vs fallback kills | Applied in the owning sections: GATE-OPS-02 disables agent reservations and DECIDE-OPS-01 (KILL-OPS-1 reworded); GATE-ASSET-01 rows blk + card-support/decision-use dis (table rows marked; KILL-ASSET-1); GATE-WORK-03 disables preparation bookings, automated and agent-proposed; GATE-CAP-02 selects A′ (KILL-CAP-1: either route correct, neither holds M2); GATE-ACCT-CORR-01 disables M3 corrections; GATE-PRENEED-01 blk + per-jurisdiction mark re-run dis; KILL-PN-1 fires on that re-run. GATE-CUSTODY-01 stays `blk`. Registers updated | §16.13, §19.8, §21.8, §22.8, §23.8, §25.8 |
| R4B-23 guard ids not in K.3 | Adapted. Register rows (feed K.3) for G-UTTER, G-TAINT, G-PRICE-GRAIN (§17.5), G-SPACE, G-DC-4 (§18.5), G-DC-2 (§19.5), G-TRUST, G-DC-3, G-DC-6 (§20.5), G-OBJECTION (§15.5); G-NOCLAIM → G-NOCLAIM-DC (§17.5, §20.3). Adapted so each row's section states the guard: G-OBJECTION gets a §15.5 guard bullet (it was only in ADR-CUST-05); G-DC-2 joins §19.5's guards bullet (it was in §19.4); G-DC-3 joins INV-TRUST-10 (it was in §20.3); G-DC-6 joins INV-TRUST-5; G-DC-4 joins §18.5's guards bullet. G-SPACE kept as its own guard (INV-SPACE-1, -6, -11 are not G-AVAIL/G-SALEABLE's) | §15.5, §17.5, §18.5, §19.5, §20.3, §20.5; registers |
| R4B-24 seed recovery classes | Applied: per-code recovery declared in the sub-family paragraphs in I.1's parsed form; `refusal_catalog.py` now resolves all 20 codes as declared: 704, 709, 113 Capability; 724, 124, 154, 770, 132, 173, 110, 118 Evidence; 127, 128, 129, 755, 179, 116 HumanAct; 756 Refresh | §13.6, §14.6, §15.6, §16.11, §18.6, §19.6, §24.6 |

## Reviewer A (§13–§25 locations only)

| Change | Disposition | Where |
|---|---|---|
| R4A-01 OPEN-TRUST-1 under ODR-06 | Adapted (extended): §20.9 row "curator M0 wk 2; verifier ≤ M1, BD-309"; the same re-dating in §18.9's note, ADR-TRUST-01, ADR-ACCT-02, §25.9, ALIAS OPEN-ACCT-2's meaning and the OPEN-TRUST-1 register row; GATE-LAW-VERIFIER-00 now says the M0 record selects Synthetic/Assumed and is re-recorded at engagement (ODR-06), as R4A-01's analysis of §27.1 requires | §18.9, §20.3, §20.9, §24.8, §25.3, §25.9; registers |
| R4A-02 INV-DC-* labels | Applied: four citations in §18–§19 read "B2 INV-DC-…"; §13.5's two already did | §18.3, §18.4, §19.3, §19.5 |
| R4A-09 rare-rate test label | Applied: one-sided score test, α = 0.05, power 0.8 (80,279.4 recomputed) | §15.1 |
| R4A-11 `ScenarioId` back-edge | Adapted (§13 side): comment in §13.4 that `ScenarioId` is an S0 newtype in `fdcare-core::ids` (§30.5); the S0 list is J3's §30.5 | §13.4 |
| R4A-19 per-channel custody certificate | Applied (§15 side, merged with R4B-08 (b)): per channel over EX-1…EX-6, Dominance or paired UB ≤ 0, all channels must pass; register row | §15.3; register |
| R4A-25 part-file names | Checked: none in §13–§25 body text; none added | — |
| R4A-26 FS-1 case bases | No §13–§25 change (§16.7 is cited as context) | — |

## Reviewer C (§13–§25 locations only)

| Change | Disposition | Where |
|---|---|---|
| R4C-12 GATE-OPS-09 estimands | Adapted: merged with R4B-09 (c); §16.5 and GATE-OPS-09 state both estimands and the DES checks each | §16.5, §16.13 |
| R4C-07 unbuilt M1 verbs (§13–§15, §22) | No section text change; beads BD-310…BD-313 are J3's | — |
| R4C-11 KAT register | §34.5 (J3); no Part III text change | — |
| R4C-24 BD-243 on an M2 gate | J3; GATE-CARE-01 stays M2 | — |

## Consistency edits (not counted)

| Edit | Why | Where |
|---|---|---|
| GATE-LAW-GUARD-01 "M1–M2" → "M1; its per-class suite re-runs at M2" | Same one-milestone defect as R4B-18; §35 and §39 already file it at M1 with an M2 suite | §24.8 |
| Paragraph reflow of lines the edits pushed past 118 columns | MO line rule | §13–§25 |

## FOR J3

- **R4B-02:** §35.5 GATE-ATLAS-01 row (SameAs::Site per state, ≤ 2 frozen attempts, per-type selects); §32.9
  GATE-TWIN-01 text ("their own 60-label sample per state"); App. D.19 (two attempts; 1 − (1 − P_joint)² = 1.000 /
  0.919 / 0.469 / 0.005); §39 row; BD-199 acceptance. `p6_gate_arith.py` could add the two-attempt figures.
- **R4B-03:** App. D.26 if it says `known`; §32.9 GATE-DATA-04 says it is "§32's side of GATE-DEMO-11 clause (d)",
  whose attribute is now `estimated` (90% observation model), so its fixture (d) `known` is a separate exact case.
- **R4B-05:** §35 row → `sel` ("≤ 2 attempts; else KILL-SPAWN-1 worlds, same bands"); §36.3; §39 M1 gates and
  "Kills armed at M1"; BD-085. **R4B-06 (b):** BD-236 "fixtures (a)–(e); 741".
- **R4B-07:** §36.3 KILL-CUST-1 row adds "halt stands"; §38 new row OPEN-CUST-13 (owner · M1; M1 held; act class
  human-scheduled).
- **R4B-09 / R4C-12:** §35 GATE-OPS-09 note and App. D.6: 4.52% of removals (9.14 a year) meet a first call, 9.35
  first calls a year arrive during removals; 50.98% (103.2 removals) meet some contact, 144.3 contacts a year.
- **R4B-10:** §30.5 sentence ("`utter`'s sealed kinds are minted by sibling modules only through `utter::seal`,
  whose call sites `xtask check-seals` restricts"); App. H registry `registries/seals.toml`; GATE-LAYER-01's command
  row (§30.6 table) adds `xtask check-seals`.
- **R4B-12:** App. D KAT-DC-43 line: $1.73 at the day-31 default, $1.67 at day 30 once verified.
- **R4B-13:** BD-151 narrowing, BD-279, BD-318/-319/-320 (R4B's BD-305/-306/-307), §41.8 E10 and counts.
- **R4B-14:** BD-111 (`TrustScope` fixtures), BD-152 (+BD-264; statements 102), BD-281 (+BD-110; (f)); §35 rows
  for GATE-TRUST-01 (statement fixtures moved) and GATE-CARE-01 (statements added).
- **R4B-15 (3):** §35 note (GATE-TRUST-01 C1): March 2027 collection due 2027-04-30; 2027-05-02 fails C1.
- **R4B-16:** BD-093 (+BD-101), BD-101 title/acceptance (`SensorBinding`, `VentilationState`, INV-ASSET-6
  fixtures), BD-273 (+BD-101).
- **R4B-17 (2):** §35's allocation note takes cumulative rounding (round(k·C/n) − round((k−1)·C/n)).
- **R4B-18:** BD-120 (+BD-079, BD-109); §35/§39 "M1–M2:" → "M1 (re-run M2):". Same for GATE-LAW-GUARD-01 if
  §35/§39 print a range.
- **R4B-19:** §34.5 "First gate · M" column, KAT-DC-06 pinned row, consumption sentence "(01…11, 16, 22, 27, 28,
  34)", milestone-scoped "Every KAT runs in GATE-LAW-KAT-01" sentence; §35 M1 row. §24.8 now reads "registered for
  this milestone or an earlier one … at M2 all rows (KAT-DC-40 once OPEN-PN-12 admits its study)".
- **R4B-20:** (1) BD-242 acceptance ("GATE-LAW-EDITION-01 TX-draw clause; KAT-DC-41: principal leg refuses 142");
  (2) §38 new row OPEN-WORK-6 (law verifier · M2; Sim values; 188 outside Sim).
- **R4B-22:** §34.3 rule and the `p7_idcheck.py` check; §35 rows (GATE-OPS-02 dis; GATE-ASSET-01 blk+dis;
  GATE-WORK-03 dis; GATE-CAP-02 sel; GATE-ACCT-CORR-01 dis; GATE-PRENEED-01 blk+dis) and the "Disabled until pass"
  list; §36.3; §39 M1/M2 E columns and kills; §37 RISK-39 still says GATE-WORK-03 "blocks preparation bookings".
- **R4B-23:** K.3 regenerates from the new G-* register rows (10 rows; `assemble.py` reads them).
- **R4B-24:** App. I regenerate (`phij_refresh.py`); the 20 codes now carry declared classes.
- **R4A-01:** §38 OPEN-TRUST-1 row as §20.9 ("curator M0 wk 2 (Assumed); verifier ≤ M1 exit; BD-309").

## FOR J1

- **R4B-24:** GATE-REG-01 (§11.5) adds the check "a code whose fix text names a human act, an attestation or
  counsel cannot carry `ReviseRequest`" (all such codes in §13–§25 now declare their class).
- **R4A-19:** §26's side (`CustodyCertificate` per channel, KA-DC-47) is yours; §15.3 now states the per-channel
  rule and cites ODR-03.
