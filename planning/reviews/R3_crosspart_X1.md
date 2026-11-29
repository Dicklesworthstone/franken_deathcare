# R3 cross-part pass: X1 (§7–§12, §26–§28)

These rows cover every FOR OTHER PARTS item in R3_dispositions_I1…I5 that is addressed to §7–§12 (P2.md) or
§26–§28 (P4.md). Where an item also names a lead-owned target (an appendix, §39, the spine), that part is listed
separately as not applied.

Counts: 58 items, plus one n/a row for I1. Of these, 46 were applied, 2 adapted, 7 already present (one of them
"already consistent") and 3 not applied (all lead-owned).

| source file | item | applied / already present / not applied (why) | where |
|---|---|---|---|
| R3_dispositions_I1.md | (none: I1 owns §7–§12 and §26–§28; its asks go to I2, I4, I5 and the lead) | n/a | — |
| R3_dispositions_I2.md | §9.4 `TransferReceipt` names the remains units it moves | applied: `units: NonEmpty<UnitHandoff>`, each with both unit ids, tag digests and legs | §9.4 types; INV-ID-2; GATE-SUP-01; P2 registers |
| R3_dispositions_I2.md | §9.4 support row "Decedent → Resource occupancy" reads per remains unit | applied: "Unit → Resource occupancy", plus a rule that decedent counts come from `DecedentAccount`; `SupportUnit::Unit` | §9.4 table and paragraph |
| R3_dispositions_I2.md | §18's `RemainsUnitRef` → §9.4's `RemainsUnitId` | applied on the §9.4 side (comment: §18 occupancy slots and interment events hold it); the §18 side was already applied by I3 | §9.4 `RemainsUnitId` |
| R3_dispositions_I2.md | ADR-LEDGER-08's quarantine (233) names §15's `RestoreGap` projection | applied | §12.3 ADR-LEDGER-08 |
| R3_dispositions_I2.md | GATE-DEMO-10's custody half cites GATE-CUSTODY-04 | applied: ADR-LEDGER-08 names GATE-DEMO-10 as composing GATE-CUSTODY-04 (the gate text itself is §29.11's) | §12.3 ADR-LEDGER-08 |
| R3_dispositions_I2.md | mint `RemainsDivision` (Unit; names each child and destination) | applied (751) | §27.7 table, subjects |
| R3_dispositions_I2.md | mint `RemainsReunited` (Units, one decedent) | applied (752) | §27.7 table, subjects |
| R3_dispositions_I2.md | mint `ContainerAssigned` | applied | §27.7 table, subjects |
| R3_dispositions_I2.md | mint `ProcessOutputRecorded{kind}` | applied (754) | §27.7 table, subjects, prose |
| R3_dispositions_I2.md | mint `DeviceRemoved` | applied | §27.7 table; §27.8 hazard row |
| R3_dispositions_I2.md | mint `HazardClearance{equipment}` | applied | §27.7 table; §27.8 hazard row |
| R3_dispositions_I2.md | `CremainsReleased` binds one unit and its `DestinationConstraint` (753) | applied | §27.7 table and prose |
| R3_dispositions_I2.md | `DispositionReleased` adds not `Consumed` (750), eligibility Known (755), `scattering` | applied | §27.7 table and prose |
| R3_dispositions_I2.md | reword phase rule 3 (blocks only this act's effect; recovery acts admitted) | applied, keeping the never-waived list and no `Override` for 121, 125–129; adds INV-AUTH-18 and G-INTERLOCK wording | §27.7 rule 3; §27.16 |
| R3_dispositions_I2.md | "§15's `Storage::Embalmed`" → `Preservation::Embalmed` | applied | §27.7 embalming paragraph |
| R3_dispositions_I2.md | §27.8 interlock "disposition hazard unresolved" | applied (blocks release to that equipment; clears on `DeviceRemoved` or `HazardClearance`) | §27.8 table |
| R3_dispositions_I2.md | §27.8 cites §15.5's recovery table | applied, plus a custody-unknown row, because §15.5 says its clearing predicates are §27.8's | §27.8 table and recovery paragraph |
| R3_dispositions_I2.md | §27.8 admits the safeguarding Receive leg under the authorization interlock | applied | §27.8 recovery paragraph |
| R3_dispositions_I2.md | §27.8: a coordinated swap (ADR-OPS-09) is not a withdrawal (344) | applied | §27.8 self-withdrawal |
| R3_dispositions_I2.md | §26.12 NOTE adds KA-DC-52 (§16) | applied, along with KA-DC-50/51 (§14), 60/61 (§20) and 62 (§18) | §26.12 NOTE; P4 registers |
| R3_dispositions_I2.md | ADR-GYM-20 ranks `AcquisitionOpportunity` | applied: it ranks §13's catalog (ADR-ATLAS-08) | §26.3 ADR-GYM-20 |
| R3_dispositions_I2.md | DECIDE-DEMAND-03 uses ADR-DET-02's CRN and §26's S | applied | §26.13 determinism |
| R3_dispositions_I2.md | §28 verbs: `atlas relation`, `lane`, `scenario`, `acquire`, `gaps --access` | applied with kinds and milestones | §28.12 table |
| R3_dispositions_I2.md | §28 verbs: `demand benchmark list`, `revisions`, `spawn --stress` | applied | §28.12 table |
| R3_dispositions_I2.md | §28 verbs: `custody units`, `lineage`, `axes`, `recovery`, `continuity export`, `eligibility show`, `journey show` | applied | §28.12 table |
| R3_dispositions_I2.md | §28 verbs: `ops lease`, `ops replan`, `intake workload`, `ops resilience`, `ops aid show` | applied | §28.12 table |
| R3_dispositions_I2.md | envelope keys `reliability`, `world_support`, `service_quality` | adapted: added as `data.*` payload fields, not top-level keys, because FMT-ENV-1's keys are fixed (INV-ENV-3) | §28.6 |
| R3_dispositions_I2.md | App J.2/J.5/J.8 and App H rows for the new acts; §39 allowlists | not applied (lead's pass: appendices and Part VI/VII) | — |
| R3_dispositions_I3.md | care tail at m/(ρ − g), never K; K is `FundingCapitalProjection` | applied (KA-DC-60 recomputed with `python3 -I`: K $400, PV $300; at r 7%, K $240) | §26.9 |
| R3_dispositions_I3.md | r ≤ g distress stays admitted; bound/`Unmarkable` only where ρ ≤ g | applied (KA-DC-61 recomputed: PV $300, net-income PV $50, sponsor PV $250, shortfall $9) | §26.6 table and paragraph; §26.9 |
| R3_dispositions_I3.md | D.2 drops its "r > g admission constraint"; add KA-DC-60/61 | not applied (App D is the lead's); §26.9 cites KA-DC-60/61 | — |
| R3_dispositions_I3.md | P4 ≈ 532: KA-DC-12 is the funding-capital table | applied | §26.12 table and NOTE; P4 registers |
| R3_dispositions_I3.md | guarantee axis filtered by admissibility (177) | applied: new axis row and paragraph | §26.6 |
| R3_dispositions_I3.md | SOA/LIMRA prior is a lapse-class member once OPEN-PN-12 admits it (KAT-DC-40) | applied, never for trust cancellation (203) | §26.6 |
| R3_dispositions_I3.md | row `MaturityMatchAttested` (contract + case) | applied: subject `Contract`, case/beneficiary/decedent bound via `SubjectAndPacket` (179) | §27.7 |
| R3_dispositions_I3.md | row `BenefitClaimSubmitted` | applied: new `SubjectId::BenefitClaim` | §27.7; §9.4 |
| R3_dispositions_I3.md | row `AssistanceAwarded` | applied: subject `Case`, programme's awarder, 176 | §27.7 |
| R3_dispositions_I3.md | row `SubstituteRight` | applied: subject `Right`, holder countersigns | §27.7 |
| R3_dispositions_I3.md | `TrustWithdrawal` reasons gain the surplus routes | applied (`SurplusDisposition`, 178; dormant escheat also needs escheat's events) | §27.7 table and prose |
| R3_dispositions_I3.md | no row for statement requests (§13's acquisition send) | already present: no row exists or is added | — |
| R3_dispositions_I3.md | §9.4 defines `TenantPartyKey` canonically | applied, also in INV-ID-2/INV-ID-4 and a P2 NOTE | §9.4; §9.5 |
| R3_dispositions_I3.md | §28 verbs: `service`, `preneed policy/match/settle`, `cash quality`, `benefits`, `trust draw plan`, `trust statements`, `care distress`, `rules show --topic ftc-civil-penalty`, `cemetery estate` | applied (§39 allowlists are the lead's) | §28.12 table |
| R3_dispositions_I3.md | KA-DC-45 collision P3A vs P4 (§34.5, lead) | already consistent: §15 only cites §26's KA-DC-45; §26.12 and register NOTEs now say so | §26.12; P4 registers |
| R3_dispositions_I4.md | GATE-DOCSCHEMA-01 drops §29.6 as a snippet site | applied, also in ADR-DET-03 and the `KernelCtl` comment; the gate now covers generated prose tables (§29.12; R3-R11) | §12.3; §12.4; §12.6 |
| R3_dispositions_I4.md | ADR-LEDGER-08: GATE-DR-01/GATE-DEMO-10 (§29.11); `RecoveryCheckpoint.witnesses` carries `HighWaterWitness` | applied | §12.3 ADR-LEDGER-08; INV-LEDGER-8 |
| R3_dispositions_I4.md | 637 exempts `S_after_tax_cash` (`TaxCashPath`); §26 registers binding task families (OPEN-ACCT-8) | applied; phij_refresh run | ADR-GYM-04; §26.9; §26.16; P4 registers |
| R3_dispositions_I4.md | observatory (suite E) receives §31.13's `PhysicsDiscrepancy` | applied: ADR-GYM-23, `ObservatoryRecord`, `DomainShiftAlert` | §26.3; §26.4 |
| R3_dispositions_I4.md | rows `ResolutionIssued` (observed document) and `ResolutionVerified` (staff act) | adapted: `ResolutionIssued` is evidence, not a row, since observations are minted without authd; `ResolutionVerified{contest}` is a row, and `ObjectionResolved` needs it (118) | §27.7; §26.7 |
| R3_dispositions_I4.md | the operations human's post-restore reconciliation record (§29.11 step 5) | applied: `RestoreReconciled`, subject `Restore`, the one act admitted under 233 | §27.7; §9.4; §12.3 |
| R3_dispositions_I4.md | `PostingApproved` binds a `CorrectionIntent` digest at generation > 0 | applied (reviewed one by one, ADR-FA-06) | §27.7 prose |
| R3_dispositions_I4.md | the effect outbox declares each effect's `EffectClass` | applied: `EffectOutboxEntry`, a §27.11 class bullet, INV-AUTH-14 | §27.4; §27.11; §27.16 |
| R3_dispositions_I4.md | verbs `asset resilience`, `workforce exposure`, `finance correct/tax-path`, `recovery status/drill`, `suite status`; xtask | applied; the xtask commands are stated to be outside `verbs.toml` | §28.12 |
| R3_dispositions_I5.md | §7.4 `Label` names `SourceRights` | already present | §7.4 |
| R3_dispositions_I5.md | 214 cites §32's 265 | already present | §11.4 |
| R3_dispositions_I5.md | erasure closure lists FMT-RELEASE-1 exports | already present | §12.3 ADR-LEDGER-06 |
| R3_dispositions_I5.md | tenant compartment holds R-11 imports | already present | §12.3 ADR-LEDGER-06 |
| R3_dispositions_I5.md | `DocRef.lane` stays `LicenceLane`, derived from the label | already present | §12.4 |
| (all) | App D/G/H/I/J/L, §35/§36/§38/§39/§41 and spine items | not applied (lead's next pass) | — |

New IDs and types:
- **§9.4.** `TenantPartyKey` and `UnitHandoff`; `SupportUnit::Unit`; `SubjectId::BenefitClaim` and `SubjectId::Restore`.
- **§26.** ADR-GYM-23, `ObservatoryRecord` and `DomainShiftAlert`.
- **§27.4.** `EffectOutboxEntry`.
- **§27.16.** INV-AUTH-18.
- **§27.7 rows (12).** `RemainsDivision`, `RemainsReunited`, `ContainerAssigned`, `ProcessOutputRecorded{kind}`, `DeviceRemoved`, `HazardClearance{equipment}`, `MaturityMatchAttested`, `BenefitClaimSubmitted`, `AssistanceAwarded`, `SubstituteRight`, `ResolutionVerified{contest}` and `RestoreReconciled`.
- **§27.8 interlocks.** Custody unknown, and disposition hazard unresolved.
- **Refusal codes.** None minted; 637's text changed.

Judgement calls:
- **INV-AUTH-14.** It now also admits a performed `RestoreReconciled`, a human reserved act, as the settlement of an `IrreversibleUnqueryable` effect after a restore. This matches §29.11 step 3, and an agent's reconciliation is still never evidence.
- **Finish checks.** `refusal_catalog.py --checks` shows no collision and no new finding. `phij_refresh.py` was run, and `assemble.py --check` prints no CHECK line.
