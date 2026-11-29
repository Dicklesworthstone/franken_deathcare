# R3 cross-part pass, X3 (§21–§25, §29–§33, App. E and F)

Scope: every `FOR OTHER PARTS` item in `R3_dispositions_I{1,2,3,4,5}.md` that targets §21–§25, §29–§33 or
App. E/F, plus the X3 bullet and the two collisions in `MO-R3-CROSSPART.md`. Each item was checked against the
current part text before any edit. Items for Part 0/I, VI/VII, the lead's appendices (A–D, G–L), §7–§20 and §26–§28
are left to their owners. Cross-part types are cited by the names the marching order gives: §12.4 `NoisePlan`,
§12 `HighWaterWitness`, §26.4 `IdentificationStatus`, §16.4 `ServerAvailability`, §15.4 `SensorTrace`, §17.4
`ServiceQuality`, §14.4 `Denominator::{NonemployerFirms, MapFeatures}`, §19.4 `SurplusDisposition` /
`PaymentAllocation` / `CashLine`, §20.4 `PrincipalRule` / `FundingCapitalProjection` / `CareLiabilityPV`, §27.7
`RestoreReconciled`.

Statutes and guidance R3 cites enter §24 as edition rows that stay `Unverified { curator }` until a
`DistinctReview` exists. Each is cited `(R3-<id>; App. L)` with R3's own URL. None is marked Verified, and no URL
was invented.

Totals: 38 rows. 29 applied, 6 already present, 3 not applied (the reasons are in the rows). No refusal row
changed, so `phij_refresh.py` was not needed.

Final checks:
- `refusal_catalog.py --checks`: no collision, no undeclared family and no name mismatch. The only findings left
  are BLOCK-OWNER (§15/§16), E022-LEGACY, FAMILY-SPARE and one reviewed EXIT-SEMANTIC; all predate this pass.
- `assemble.py --check`: no CHECK line.
- Line lengths: every line in §21–§25 and §29–§33 is ≤ 118 columns. App. E/F have 30 over-length table rows
  that predate this pass (see the second-to-last row).

| source file | item | status | where |
|---|---|---|---|
| I1 | §29.6 cites §12.4's `KernelCtl` (S03) | already present | §29.6 |
| I1 | §21.3–§21.4 use `NoisePlan` (M14) | applied | ADR-ASSET-01, -03; `AssetFact::Reset`; `WearProcess` |
| I1 | S11 drill, GATE-DEMO-10 cite `HighWaterWitness`, 233 | applied | §29.11 steps 2, 5; GATE-DR-01; GATE-DEMO-10 |
| I1 | DecisionCard shows `IdentificationStatus` | applied | §23.4 `DecisionCard.identification`; DESIGN |
| I1 | App. F.4 persistent keys are `Pseudonym` (INV-ID-4) | applied | F.4 DESIGN (+ `TenantPartyKey`); scrub 5 |
| I1 | PROSE-NAME-MISMATCH 507 (§25.5–§25.6) | applied | §25.6 names 507 GenerationLimit (§33.6); check clean |
| I1 | 196 collision (§17.6 vs §22.6) | already present | §17 moved to 199; §22 keeps 196/197; check clean |
| I2 | §21 supplies `SensorTrace` fields, ventilation state | applied | §21.4 two new types; INV-ASSET-6 |
| I2 | Body cooling ≠ legal environmental test (ADR-CUST-11) | applied | §21.4 DESIGN; INV-ASSET-6 |
| I2 | §22's rosters feed `ServerAvailability` | applied | §22 RosterView DESIGN; register NOTE |
| I2 | GATE-WORK-03 is cited by GATE-OPS-08 | applied | GATE-WORK-03 closing sentence; register NOTE |
| I2 | 196 renumbering citations | already present | §22 keeps 196/197; nothing to change in §22 |
| I2 | Resilience card: exposure first, money second | applied | ADR-CAP-05 (new); §23 alternatives row; register |
| I2 | Cards show `service_quality` and changing bounds | applied | card fields; `PhysicalBoundUse` (new) |
| I2 | §24 rows DS11–DS16 | applied | §24.1 FACT [U] with R3 URLs; §24.4 cited-edition table |
| I2 | Hazard, division and journey rows (OPEN-CUST-9/8/11) | applied | §24.4 table, as coverage gaps |
| I2 | DECIDE-FSIM-02 by decision sensitivity; cost as context | applied | §31.11; §31.2 row; GATE-ASSET-02 (b) |
| I2 | Lumped-cooler adequacy test (S09) | applied | §31.7 test; §31.8 types; GATE-PHYS-02; ADR-ASSET-04 |
| I2 | §32.5 `MapFeatures{kind}`, `NonemployerFirms` | applied | §32.5 table; App. E.4 row 4.01 counts points; NOTE |
| I2 | 271 cites 728 | applied | §32.7 note; register NOTE |
| I3 | TX `PrincipalRule` regime-specific; `OwnerStricter` | applied | §24.4 DESIGN; aspect row; §24.2 verdict row |
| I3 | TX ch. 712 edition rows (OPEN-TRUST-10/11) | applied | §24.1 (DS01 URL); §24.4 table; GATE-LAW-EDITION-01 |
| I3 | ON guaranteed-only from 2012-07-01 (OPEN-PN-10) | applied | §24.4 bullet and row (DS05/DS06; HTTP 403 noted) |
| I3 | ON day-30 retention clock (OPEN-PN-9) | applied | §24.4 bullet and row |
| I3 | NY GBL §453, FL §497.459(6)(a) routes (OPEN-PN-11) | applied | §24.4 bullet and rows (DS07, DS08) |
| I3 | Dated constants: FTC $53,088; $51,744 superseded | applied | FMT-EDITION-1; §24.4; §24.2; edition guard; gate |
| I3 | §25 compiles allocation, cash lines, surplus | applied | §25 DESIGN (allocations and cash lines); domain rows |
| I3 | No fulfilled obligation counted twice | applied | INV-ACCT-6 (leaves only); GATE-ACCT-SETTLE-01 clause |
| I3 | Funding capital apart from liability PV | applied | §25 DESIGN; INV-ACCT-7 (new); GATE-ACCT-FOOT-01 |
| I3 | UA-FA-14 "falls only by a permitted draw" | applied | §33.11 row split UA-FA-14 / UA-FA-15; register NOTE |
| I3 | §30: new `fdcare-world` modules, no new crate | applied (§30 half) | §30.4; Spine half is the lead's |
| I4 | One `CrossingContract`; `producer` = FMT-CLOSURE-1 | applied | §32.4 `producer` comment; ADR-DATA-13; NOTE |
| I4 | §25.4 reads `SurplusDisposition` as-is | already present | §25.4 |
| I5 | §30.5: S0 module `rights` | already present | §30.5 module list |
| I5 | §29/§33 reuse `CrossingContract`, `VerificationStatus` | already present | §29.12 `BoundaryContract` |
| MO | KA-DC-45 defined in two parts | not applied (out of scope) | occurs only in §15 and §26 |
| — | 30 over-length App. E/F table rows | not applied (predate pass) | source-catalogue tables; owner's reflow |
| I3 | FTC DS09 URL inline | not applied (width) | 119 columns: §24.1 cites App. L DS09, DS10 inline |

New IDs: INV-ASSET-6 (§21.5), ADR-CAP-05 (§23.3), INV-ACCT-7 (§25.5). New types in their owning sections:
`WearProcess`, `SensorBinding`, `VentilationState` (§21.4), `PhysicalBoundUse` (§23.4), `AdequacyCheck`,
`ThermalAdequacy` (§31.8). No refusal code, KA-DC id or OPEN item was minted.
