# R3 cross-part pass, X2 (§13–§16 and §17–§20)

Scope: every `FOR OTHER PARTS` item in `R3_dispositions_I{1,2,3,4,5}.md` that targets §13–§20, plus the X2 rows of
`MO-R3-CROSSPART.md`. Each was checked against the current part text before any edit. Items for Part 0/I, VI/VII,
the appendices, §7–§12, §21–§33 and the tools are left to their owners. Cross-part names used here follow the
marching order: §9.4 `TenantPartyKey`, the §27.7 rows, §29.11's packet key, §21's `SiteResilienceEnvelope`.

Totals: 36 rows. 15 applied, 20 already present, 1 already resolved (the KA-DC-45 collision). Nothing was left
unapplied. No new ID was minted. No refusal row changed, so `phij_refresh.py` was not needed.

| source file | item | status | where |
|---|---|---|---|
| I1 | §15 keys units by §9.4 `RemainsUnitId`; remains act rows take `Unit` | already present | ADR-CUST-09; §15.4 |
| I1 | `Storage::Embalmed` cites `EmbalmingPerformed` | already present | §15.4; GATE-CUSTODY-00 |
| I1 | ADR-CUST-06 cites ADR-GYM-18's Λ and two certificate paths | already present | §15.3 ADR-CUST-06 |
| I1 | Expected incidents as Λ = Σ_j ∫ β_j dA_j (KA-DC-45) | already present | §15.3 ADR-CUST-06 |
| I1 | Act, packet, observation, discrepancy subjects are `SubjectId` | already present | §15.4 |
| I1 | §16.4/§16.10 reservations via §12's sequencer (ADR-LEDGER-07) | already present | ADR-OPS-09; INV-OPS-8 |
| I1 | `AcquisitionOpportunity.value` is ADR-GYM-20's EVSI | already present | §13.4 |
| I1 | GATE-DEMO-01 reuses GATE-RESERVED-01's subject fixtures | already present | §15.8 GATE-DEMO-01 (d) |
| I1 | Checker NAME-COLLISION / MULTI-DEFINER 196 (§17.6 vs §22.6) | already present | §17.6 uses 199 |
| I1 | Checker SOFT-UNDEFINED 176, 178, 179 | already present | §19.6 table |
| I2 | §16's 196 citations of `ServicePromiseDropped` → 199 | applied | §16.3, §16.10, §16.11, §16.13 |
| I2 | `DividedRemains` cites §15's `DestinationConstraint` per child | already present | §17.4 |
| I2 | §22's rosters feed `ServerAvailability` (§16 side) | already present | §16.4 `roster` |
| I2 | GATE-WORK-03 cited by GATE-OPS-08 | already present | §16.13 |
| I2 | §18 `Inter` / `Inurn` take `unit: RemainsUnitId` | already present | §18.4 `SpaceEvent` |
| I2 | §20 cites `AccessState::PublicOnRequest` for TX §712.041(d) | applied | §20.10 (§20.1, §20.3 had it) |
| I3 | 199 at ≈ 1664, 1905, 1940, 1994, 2017; INV-OPS-10 register row | applied | as the I2 row; register |
| I3 | §16's plan checker calls `check_service()` (G-SVC-PROMISE) | already present | ADR-OPS-10; INV-OPS-13 |
| I3 | KA-DC-45 defined in §15 and §26 (keep §26's) | already resolved | §15 cites §26's; NOTE |
| I3 | Cite the four §19–§20 rows minted in §27.7 by name | applied | §18.4, §19.3, §19.4 |
| I3 | `TenantPartyKey` is §9.4's | applied | §17.4, §19.3, §19.4 |
| I4 | WS-PREP room average reaches §22 only by a measured ratio | applied | ADR-OPS-08; §16.8 |
| I4 | §13.4's 0.22 GiB row cites §29.5's layout table | applied | §13.4 table and text |
| I4 | `ContinuityPacket` key and checkpoint place from §29.11 | applied | ADR-CUST-14; §15.4 |
| I4 | GATE-CUSTODY-04 is composed into GATE-DEMO-10 | applied | §15.8 GATE-CUSTODY-04 |
| I4 | GATE-DEMO-09 consumes `SiteResilienceEnvelope`, GATE-ASSET-02, §31.13 | applied | DEMO-09 (e); ADR-OPS-11 |
| I4 | ADR-PN-01 cites §24's `ApplicableRuleSet` (ADR-LAW-04) | applied | §19.3; register row |
| I4 | §25.4 reads `SurplusDisposition` amount, recipient, route, rule | already present | §19.4 |
| I4 | D29: accounting side is ADR-ACCT-06 / GATE-ACCT-SETTLE-01 | applied | ADR-PN-16; GATE-SETTLE-01 |
| I4 | D24: decomposition maps onto `CorrectionIntent` event sets | applied | ADR-PN-03; GATE-OBL-01 |
| I5 | `AcquisitionOpportunity.rights` names §32's `SourceRights` | already present | §13.4 |
| I5 | `Forbidden` ↔ `PolicyForbidden`; unheld `Licensed` ↔ `LicenceRequired` | already present | §13.4 |
| I5 | GATE-DEMO-11 (d): `ImportReview`, FMT-IMPORT-1, 270, GATE-DATA-04 | already present | §13.8 |
| I5 | `SourceManifest.acquisition` uses §13's `AcquisitionId` | applied | §13.4 catalog bullet |
| I5 | `Denominator` variants; revision tags from `WonderCell`; 271 ↔ 728 | already present | §14.4; §14.6 |
| I5 | §20.10 cites `PublicOnRequest` and §32's import path | applied | §20.10 |

Notes on the rows:

- **199 versus 196.** 196 and 197 stay wherever §16 cites §22's `ExposureLimitInfeasible` and
  `ExposureBoundUnsupported`. That covers ADR-OPS-08, INV-OPS-12 and GATE-OPS-08, whose only 196 is the
  exposure code. Every `ServicePromiseDropped` citation now reads 199.
- **KA-DC-45.** The only §13–§20 occurrence is ADR-CUST-06's citation of §26's Λ, with the same meaning as
  §26.12's row. No §15 definition or register row exists, so nothing was renumbered. A NOTE in §15's register says
  that Λ and KA-DC-45 are §26's. Rechecked with `python3 -I`: 10 × 30 × 10⁻⁴ = 1 × 300 × 10⁻⁴ = 0.03.
- **Layout.** Rechecked with `python3 -I`:
  - 3.0 × 10⁷ × 8 B ÷ 2³⁰ = 0.2235 GiB; two lanes = 0.4470.
  - 24 B a pair gives 0.6706 GiB; two lanes = 1.3411.
  - The bitmap is 3.0 × 10⁷ bits = 3.58 MiB.
- **Register NOTEs added.**
  - §15: Λ, KA-DC-45, the packet key and checkpoint are owned elsewhere; GATE-DEMO-10 composes GATE-CUSTODY-04.
  - §16: 199 and 196/197 are owned elsewhere; GATE-DEMO-09 consumes `SiteResilienceEnvelope`.
  - §19: `TenantPartyKey`, `ApplicableRuleSet` and `CorrectionIntent` are owned elsewhere.
  - The §27.7 NOTE no longer says "proposed".

Checks, all run from the root:

- `refusal_catalog.py --checks`: no collision and no undeclared family for §13–§20 codes. The only findings are
  the BLOCK-OWNER rows for 750–756 and 770–772, which wait on the lead's spine §S10 and tool fix (I2's FOR OTHER
  PARTS).
- `assemble.py --check`: clean after these edits. A later run, during X3's concurrent pass, printed one CHECK
  line ("non-table lines > 118 columns"). It comes from §21–§25's part, not from §13–§20.
- Lines are ≤ 118 columns, and no part-file name was added to body text.

Line counts after the pass: §13–§16 part 2,347; §17–§20 part 2,357.
