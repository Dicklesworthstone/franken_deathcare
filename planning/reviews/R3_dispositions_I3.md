# R3 dispositions: integrator I3 (§17 pricing and service, §18 cemetery space and estate, §19 preneed and settlement, §20 trusts and care)

The only plan part edited was `planning/plan_parts/P3B.md` (1,422 → 2,342 lines, PART-REGISTERS block included).
Refusal rows changed, so `phij_refresh.py` was run and regenerated `PA_appendices_HIJ.md`. `refusal_catalog.py
--checks` now raises no finding against P3B. NAME-COLLISION/MULTI-DEFINER 196 and SOFT-UNDEFINED 176/179 are
cleared. The remaining findings belong to other parts: BLOCK-OWNER 750–772, PROSE-NAME-MISMATCH 507 and the
informational classes. `assemble.py --check` prints no CHECK line. No P3B line is over 118 columns. Every formula,
worked number and counterexample below was recomputed with `python3 -I`. External facts are cited `(R3-<id>;
App. L)`; their URLs are listed for App. L under FOR OTHER PARTS. Law enters only as edition rows awaiting a
non-author verifier.

Counts: 34 items. 21 R3 proposals, 1 replacement requirement, 3 tracks, 3 demonstrations, 1 round-2 carry-over, and
5 peer requests or coordination fixes. Of these, 32 were applied, 2 adapted and 0 already present.

| item | applied / adapted / already present | how | where |
|---|---|---|---|
| D01 TX regime-specific distribution | applied | `CareFundState` keeps eight quantities apart: original required principal, accounting principal, FMV, qualifying average FMV, regime (net income or elected total return with election date), instrument terms, orders, eligible draw and care cash need. Draws are `DrawSource` legs in edition order; the TX waterfall ends in principal unless the instrument provides otherwise. `PrincipalRule::Inviolable { regime, exceptions }` plus `OwnerStricter` (OWNER_PREFERENCE). Market losses are always recordable (advisory plus discrepancy). 142 renamed `PrincipalSourceNotPermitted`; 146 is the cap of the regime in force; G-DRAW. KAT-DC-41 has six fixtures, including the $80,000 = $50,000 + $25,000 + $5,000 draw and the averaging case ($2,050,000 vs $2,150,000 → $82,000 vs $86,000). KAT-DC-13 is now conditional on the election. OPEN-TRUST-10: Sim Synthetic; outside Sim, TR `Indeterminate` and net income computed. | §20.1, §20.2, ADR-TRUST-04, -06, -10, §20.4, INV-TRUST-2, -6, -12, G-DRAW, §20.6, §20.7, GATE-TRUST-01, OPEN-TRUST-10, §20.10 |
| D02 SOA/LIMRA lapse study | applied | The base rate states the 2005–2009 GI/SI study (40 insurers). It is a `Transferred{aoa}` prior for insurance lapse only. Using it for trust cancellation refuses 203. It is not admitted until licence and transport close (OPEN-PN-12). KAT-DC-40 pins exposure and lapse cells at admission. App. C C022 is superseded. | §19.1, §19.2, ADR-PN-04, GATE-PRENEED-01, DECIDE-PN-02, OPEN-PN-12 |
| D03 GPR 30 months | applied | The NIJ 30-month figure is a monitoring horizon, not an expiry, and moisture follow-up is added. A negative GPR return alone never establishes vacancy. GATE-SPACE-02 has GPR tests. | §18.1, ADR-SPACE-11, GATE-SPACE-02, OPEN-SPACE-2 |
| D04 public-on-request TX statements | applied | The TX §712.041 annual per-cemetery statement is `PublicOnRequest` (§13.4 `AccessState`). Requesting one is a §13 acquisition opportunity (`RecordsRequest`) that an agent prepares and a human sends. What comes back enters via §32's `ImportReview` (FMT-IMPORT-1; ADR-DATA-11). `FundStatement` holds only what the statement measures. A contract-level inference refuses 102 (262 at ingest). §712.010 confidentiality is a separate fixture. §20.10 no longer says `not_observable`. | §20.1, §20.2, ADR-TRUST-12, `FundStatement`, INV-TRUST-13, §20.7 `trust statements`, GATE-TRUST-01, OPEN-TRUST-11, §20.10 |
| D05 ON dated retention | applied | `PaymentEvent` has dated legs: receipt, restricted holding, eligibility clock, election, deposit deadline, refund exposure and transfer. Retention stays restricted until a lawful election on or after day 30. The DERIVATION gives −$1,000 at day 0, then −$650 after election; the 30-day delay costs $1.67 of PV on $350 at ρ = 6%. Spending restricted receipts refuses 141 (PX-DC-41). KAT-DC-43 covers day 29/30/31. OPEN-PN-9 defaults to a full refund through day 30. | §19.1, ADR-PN-14, §19.4, INV-PN-16, GATE-PRENEED-01, GATE-DEMO-04, OPEN-PN-9 |
| D06 product admissibility | applied | `ProductRule` is a predicate by jurisdiction and vintage. ON is guaranteed-only from 2012-07-01, and a non-guaranteed proposal refuses 177 rather than being ranked. Current-list decreases never reprice a contract, and additions settle apart. | §19.1, ADR-PN-12, INV-PN-13, 177, GATE-PRENEED-01, OPEN-PN-10 |
| D07 typed surplus disposition | applied | `SurplusDisposition { amount, recipient, route, rule, due, status }` has seven routes. The 143 bar on ordinary irrevocable withdrawal stays and never strands a required route. A non-entitled recipient refuses 178, and the surplus is `Held` without a rule. KAT-DC-42 covers NY revocable/irrevocable, FL irrevocable, dormant, provider change and separate parties. | §19.1, ADR-PN-13, §19.4 settle, INV-PN-14, G-SURPLUS, 178, GATE-PRENEED-01, OPEN-PN-11 |
| D08 FTC penalty and dated constants | applied | $53,088 (2025 adjustment, unchanged for 2026). E242's $51,744 is kept only as a superseded dated row. Statutory constants are dated FMT-EDITION-1 parameters, and a claim outside the interval refuses 114. Regression: $51,744 dated 2026-11-28 → 114. Fines stay out of every objective. | §17.1, ADR-PRICE-12, INV-PRICE-14, GATE-PRICE-01 |
| D10 opaque party links | applied | `ContractParties` holds `TenantPartyKey`s bound by `ContractId` through a versioned `PartyBinding`. Cohort demographics are age band + sex only. `Matured` needs a human-attested `MaturityMatch`; a fuzzy match refuses 179 (G-MATCH). Fixtures: same-age, same-sex pair; relative purchase; substitution; provider transfer; owner vs authorizer; no identity in releases. | ADR-PN-10, §19.4, INV-PN-5, -11, 179, GATE-PRENEED-01, GATE-DEMO-04 |
| D11 disjoint inventory projection | applied | `PhysicalState { stage, condition, occupancy }` is projected onto condition × legal buckets, and each space is counted once. The rights reconciliation foots separately, and impairment posts `SpaceRemedy` obligations. `EntitlementPolicy::Indivisible` (OPEN-SPACE-8). Mixed-axis DERIVATION: the old equation gives 105 ≠ 100, the projection gives 93/2/5, and 40 rights are outstanding. 131 covers both reconciliations; PX-DC-45. | §18.1, ADR-SPACE-10, §18.4, INV-SPACE-1, -11, 131, GATE-SPACE-01, GATE-DEMO-02 |
| D12 scoped `Availability::Verified` | applied | `Availability::Verified(AvailabilityCertificate)` carries query scope, findings, `EvidenceSufficientUnderPolicy` and invalidating events. 132 names the failing condition. There are six certificate fixtures. | ADR-SPACE-02, -11, §18.4, INV-SPACE-4, -12, 132, GATE-SPACE-01 |
| D18 public vs contract vs settlement | applied | Four price kinds (`PriceRef`, `ContractedPriceRef`, `SettlementAmountRef`, `PassThroughEstimate`) feed `LineAmount`, and none converts into another. A misuse refuses 169 (G-PRICE-KIND). The gpl quote is public-offer only. OPEN-PRICE-8 covers matured-preneed display. | §17.1, ADR-PRICE-10, §17.4, INV-PRICE-3, -12, 169, GATE-PRICE-01, -02, OPEN-PRICE-8 |
| D19 assistance as allocation | applied | `PaymentAllocation` (payer shares + family balance = total) is never an input to `price()`. Allocation outputs are tainted out of price, terms and contact (471; PX-DC-40). An invalid award or commitment refuses 176 (G-ALLOC). ADR-PRICE-03 has no discount keyed to a person. | ADR-PRICE-03, -11, INV-PRICE-5, -13, §19.4 settle, INV-PN-15, 176, GATE-PRICE-02 |
| D20 trust scope; policy vs contract | applied | `TrustScope` union: a funeral-contracts trust may have no cemetery. `InsurancePolicy`/`FundingAgreement` are their own instrument, so a contract cancellation never lapses the policy and vice versa. Fixtures: carrier reassignment, unpaid premium, denied/delayed claim, reassignment dispute. | ADR-PN-11, INV-PN-12, ADR-TRUST-11, INV-TRUST-14, §20.4, GATE-PRENEED-01, GATE-TRUST-01 |
| D24 orthogonal cash and obligation decomposition | applied | `CashLine` has four orthogonal dimensions (source, restriction, fulfilment, depletion), and the Earned/Advanced/Released/Drawdown view is derived. Obligations have parents and children with unique leaf coverage (INV-PN-10). There are seven reconciliation fixtures, and PX-DC-43 targets double counting. | ADR-PN-02, -03, §19.4, INV-PN-6, -10, §19.7 `cash quality --view`, GATE-OBL-01 |
| D25 family-service specification | applied | `fdcare-world::service`: `ServiceSpecification` under consent, `ServicePromise` (hard), `ServicePreference`, the `ServiceQuality` vector (never netted) and amendments. `check_service()` runs before §16 admits a plan. A dropped promise refuses **199** (G-SVC-PROMISE). GATE-SVC-01 has 59 planted drops (miss rate < 4.95%). DECIDE-SVC-01 and OPEN-SVC-1. | §17.1, ADR-SVC-01, §17.4, INV-SVC-1, -2, 199, §17.7, GATE-SVC-01, DECIDE-SVC-01 |
| D26 estate stewardship | applied | `fdcare-world::space::estate` (FMT-ESTATE-1) gets work packages and remedies at M2 and the full asset graph at M3. The scalar m is its reduction: KA-DC-62 gives $300,000 for N 1,000, m $12, g 2%, ρ 6%. The two-cemetery fixture is A $300,000 vs B $607,264, with the roof cycle at $107,264. FrankenSim surfaces stay `ModelledUncalibrated`. DECIDE-ESTATE-01 and KILL-ESTATE-1. | ADR-SPACE-12, §18.4, INV-SPACE-13, GATE-ESTATE-01, DECIDE-ESTATE-01, OPEN-ESTATE-1 |
| D27 failure states | applied | Typed `FundingFailure` with `RecoveryPath` and a named residual bearer. Insurer, carrier and seller failures are in §19. Trustee fraud, custodian failure and blocked access are in §20 (ADR-TRUST-03, DECIDE-TRUST-01). Recovery is 0 outside Verified scope (INV-PN-17, OPEN-PN-13). The BAO compensation-fund fixture is in GATE-SETTLE-01. | ADR-PN-15, INV-PN-17, ADR-TRUST-03, GATE-SETTLE-01, DECIDE-TRUST-01 |
| D29 benefits workbench | applied | `fdcare-world::settle`: `BenefitClaim`, `InterimFunding` and eligibility as `Indeterminate` until a human decides. Agents prepare packets; submission is `BenefitClaimSubmitted` (proposed §27.7 row). Interim funding is never individualized credit. Verbs `benefits show` and `benefits claim prepare` (M3). GATE-SETTLE-01, DECIDE-SETTLE-01, KILL-SETTLE-1. | ADR-PN-16, §19.4, §19.7, GATE-SETTLE-01, DECIDE-SETTLE-01, OPEN-SETTLE-1 |
| M05 funding capital vs liability PV | applied | K = m/(r − g) is the `FundingCapitalProjection` and never a liability. `CareLiabilityPV` = m/(ρ − g) at S's ρ; `SponsorSupportCashFlows` is separate. KA-DC-60: $400 vs $300; at r 7%, K $240 with PV $300; at r = ρ = 6% both are $300. The liability PV is independent of r (INV-TRUST-11; PX-DC-44). KAT-DC-32 is relabelled as a funding-capital gap, and ADR-SPACE-08 marks care at ρ. | §20.1, ADR-TRUST-05, §20.4, INV-TRUST-9, -11, GATE-CARE-01, KAT-DC-32, ADR-SPACE-08 |
| M06 r ≤ g distress computable | applied | The world stays admitted; funding is `Unsupported` and the liability PV is computed separately. `DistressAnalysis` reports paths, earliest shortfall, minimum support and the lawful change that makes it supportable; there is no hidden cap. KA-DC-61 (r 1%): PV $300, net-income PV $50, sponsor PV $250, year-1 shortfall $9, corpus exhausted by year 23, supportable at r 5% with a $100 top-up. GATE-CARE-01 no longer rejects r ≤ g. | §20.1, §20.2, ADR-TRUST-13, §20.4, INV-TRUST-9, G-CARE-FLOOR, §20.7 `care distress`, GATE-CARE-01 |
| Req. D care funding and valuation | applied | All six quantities are separate types. Admissibility depends on regime, election, instrument and order. Return changes never move the liability discount rate. Distress worlds stay available. | ADR-TRUST-05, -10, -13; §20.4; INV-TRUST-11 |
| T-C (§17) | applied | Service module, specification, promises, quality, amendments, verbs, gate and decide record (see D25). | §17.3–§17.9 |
| T-E (all) | applied | Estate graph, remedies, two-cemetery card, financing-policy paths through sell-out and after (see D26). §20 funds the estate graph's care cash need. | §18.3–§18.9, ADR-TRUST-04 |
| T-F (§19 side) | applied | Settle module, surplus, allocation, claims, interim funding, failures, workbench verbs and gate (see D07, D19, D27, D29). §25's FA side is FOR OTHER PARTS. | §19.3–§19.9 |
| Demo: damaged sold cemetery space | applied | GATE-DEMO-02 (M2): impairment counted once; right and remedy obligation kept; certificate invalidated. | §18.8 |
| Demo: Texas elected total-return draw | applied | GATE-DEMO-03 (M2): $80,000 draw from three legs; 6% → 146; net-income $50,000 with a $30,000 gap; instrument bar → 142 on the $5,000 leg; order cap. Funding capital $2,666,667 (gap $516,667) vs liability PV $2,000,000. Distress at r 1%: $21,500 net income, $58,500 shortfall, sponsor PV $1,641,667. | §20.8 |
| Demo: preneed maturity with residual | applied | GATE-DEMO-04 (M2): NY revocable $9,200 trust vs $8,000 contract, giving $1,200 surplus to the payer (estate if dead). $600 additions; receipts $9,800 = $8,600 + $1,200. NY irrevocable → county; FL → AHCA; insurance $8,700 − $8,000 = $700 `Held` per policy terms; same-profile beneficiary kept distinct; fuzzy match → 179; ON day 29 → $10,000. | §19.8 |
| R2-A: GATE-PRICE-01 474 probes | applied | Out-of-force `PublishedDocRef` and unapproved catalogue-entry probes refuse 474. | GATE-PRICE-01 |
| I5: cite the §32 import path for TX §712.041 | applied | ADR-TRUST-12 cites `AccessState::PublicOnRequest`, §13's `RecordsRequest`, and §32's `ImportReview` / FMT-IMPORT-1 / ADR-DATA-11. §20.10 is rewritten to match. | ADR-TRUST-12, §20.7, §20.10 |
| I2/I1: code 196 collision | adapted | §22 already holds 196/197, so `ServicePromiseDropped` moved to **199** (sub-family SVC). §16's citations need the same change (FOR OTHER PARTS). | §17.3–§17.8, registers |
| I2: `DividedRemains` per child destination | applied | `DividedRemains { units: NonEmpty<(RemainsUnitId, DestinationConstraint)> }`. | §17.4 |
| I2: Inter/Entomb/Inurn take the unit; `RemainsUnitRef` → `RemainsUnitId` | applied | The three events gain `unit: RemainsUnitId`; `Occupancy` slots hold §9.4's `RemainsUnitId`. | §18.4 |
| ID collisions with I1/I2 | adapted | KA-DC-40…46 (§26) and 45/50–52 (§15) were taken, so this part uses KA-DC-60…62. KAT-DC-40…43 and PX-DC-40…45 were free. | registers NOTE |

New IDs: ADR-PRICE-10…12, ADR-SVC-01, ADR-SPACE-10…12, ADR-PN-10…16, ADR-TRUST-10…13; INV-PRICE-12…14,
INV-SVC-1/2, INV-SPACE-11…13, INV-PN-10…17, INV-TRUST-11…14; G-PRICE-KIND, G-SVC-PROMISE, G-MATCH, G-SURPLUS,
G-ALLOC, G-DRAW; FDCARE-REF-169, 176, 177, 178, 179, 199; GATE-PRICE-02, GATE-SVC-01, GATE-ESTATE-01,
GATE-SETTLE-01, GATE-DEMO-02/03/04; DECIDE-SVC-01, DECIDE-ESTATE-01, DECIDE-SETTLE-01; KILL-ESTATE-1,
KILL-SETTLE-1; OPEN-PRICE-8, OPEN-SVC-1, OPEN-SPACE-8, OPEN-ESTATE-1, OPEN-PN-9…13, OPEN-SETTLE-1,
OPEN-TRUST-10/11; KA-DC-60…62, KAT-DC-40…43, PX-DC-40…45; FMT-SVC-1, FMT-ESTATE-1, FMT-SETTLE-1. Renamed:
FDCARE-REF-142 `PrincipalInviolable` → `PrincipalSourceNotPermitted` (same code).

## FOR OTHER PARTS

- **§16 (I2).**
  - `ServicePromiseDropped` is **199**, not 196. Replace §17's 196 with 199 in P3A lines ≈ 1664, 1905, 1940, 1994,
    2017, at the ADR-OPS-08/-09, INV-OPS-10/-12, GATE-OPS-07/-08 and GATE-DEMO-09 (c) citations, and in the
    INV-OPS-10 register row. 196/197 stay §22's `ExposureLimitInfeasible`/`ExposureBoundUnsupported`.
  - §16's plan checker calls `check_service()` (G-SVC-PROMISE).
- **Spine §S9/§30 and §S10 / App. I.4 (lead).**
  - No new crate. New modules in `fdcare-world`:
    - `service` (M2);
    - `settle` (settlement M2, workbench M3);
    - `space::estate` (work packages and remedies M2, graph M3);
    - `trust::care` (M1).
  - Sub-families: SVC 199 (exit 3); PN 170–174 and 176–179 (exit 3).
  - 198 is the only free code left in 150–199.
- **§24.4 (I4).**
  - P3C ≈ 942, 961–963: "TX care principal is inviolable (E253)" becomes regime-specific.
    - `PrincipalRule` gains `Inviolable { regime, exceptions }` and `OwnerStricter`.
    - Add edition rows for TX HSC §712.021(b), §§712.0351–.0357, §712.0355, §712.041 and §712.010 (OPEN-TRUST-10/11).
  - Add product-admissibility predicates: ON guaranteed-only from 2012-07-01 (OPEN-PN-10).
  - Add the ON retention clock: O. Reg. 30/11 §78(1), day 30 (OPEN-PN-9).
  - Add surplus routes per jurisdiction: NY GBL §453, FL §497.459(6)(a) (OPEN-PN-11).
  - Statutory constants become dated FMT-EDITION-1 parameters: FTC $53,088 for 2025–26, with $51,744 superseded
    (ADR-PRICE-12).
- **§25 (I4).**
  - Compile `SurplusDisposition`, `PaymentAllocation` and the four `CashLine` dimensions.
  - FA summaries never count a fulfilled obligation twice (GATE-SETTLE-01).
  - Label funding capital apart from liability PV.
- **§26.6/§26.9, App. D.1–D.2 (I1/lead).**
  - The care tail is the liability PV m/(ρ − g) at S's registered ρ, never K = m/(r − g). K is a
    `FundingCapitalProjection`.
  - In r ≤ g cells, funding is `Unsupported` and the world is admitted as distress (ADR-TRUST-13). The liability
    is a bound or `Unmarkable` only where ρ ≤ g.
  - D.2's "r > g admission constraint" (ABCDG ≈ 692, 779) goes; add KA-DC-60/61.
  - P4 ≈ 532: KA-DC-12 is the funding-capital table.
  - The guarantee axis is filtered by admissibility (177). The SOA/LIMRA prior is a lapse-class member once
    OPEN-PN-12 admits it (KAT-DC-40).
- **App. C (lead).** C022 is superseded by R3-D02: the 2005–2009 SOA/LIMRA GI/SI persistency study exists.
- **App. G (lead).** ABCDG ≈ 1052: the `PrincipalRule` glossary entry gains `Inviolable { regime, exceptions }` and
  `OwnerStricter`.
- **App. H.19 (lead).** If it lists consumer slots, add `Slot::Contracted`, `Settlement`, `Estimate` and `ServicePlan`.
- **App. J / §27.7 (I1 for P4; lead for J).** Proposed reserved rows:
  - `MaturityMatchAttested` (subject: contract + case);
  - `BenefitClaimSubmitted`;
  - `AssistanceAwarded`;
  - `SubstituteRight`.
  - `TrustWithdrawal` reasons gain the surplus routes (`Refund`, `EstateDistribution`, `PublicFundRemittance`,
    `DormantAccountEscheat`).
  - No row is needed for statement requests (§13's acquisition send).
- **§9.4 (I1).** Define `TenantPartyKey` canonically. P2 ≈ 605 uses it in `SubjectId`, but nothing defines it.
- **§33 (I4).** P5A ≈ 1070: UA-FA-14's "monotone principal" becomes "falls only by a permitted principal-source
  draw" (INV-TRUST-2).
- **§28 verb registry and §39 allowlists (I1/lead).**
  - New verbs:
    - `service show|check|amend prepare`;
    - `preneed policy show`, `preneed match propose`, `preneed settle show`;
    - `cash quality --view`;
    - `benefits show|claim prepare`;
    - `trust draw plan`, `trust statements`;
    - `care distress`;
    - `rules show --topic ftc-civil-penalty`;
    - `cemetery estate assets|plan`.
  - All are read or prepare. None sends, attests, submits or moves money.
- **§34.5 (lead).**
  - Register KA-DC-60…62, KAT-DC-40…43 and PX-DC-40…45.
  - KA-DC-45 is defined in both P3A (§15) and P4 (§26), which is a collision between I1 and I2.
- **§35 (lead).** GATE-DEMO-02 (§18.8), -03 (§20.8) and -04 (§19.8) all close at M2. New gates: GATE-PRICE-02,
  GATE-SVC-01 (M2), GATE-ESTATE-01 and GATE-SETTLE-01 (M3).
- **§36 / §38 (lead).**
  - Decide records and kills: DECIDE-SVC-01 (M3), DECIDE-ESTATE-01 (M4) with KILL-ESTATE-1, and
    DECIDE-SETTLE-01 (M4) with KILL-SETTLE-1.
  - OPEN items: OPEN-PRICE-8, OPEN-SVC-1, OPEN-SPACE-8, OPEN-ESTATE-1, OPEN-PN-9…13, OPEN-SETTLE-1 and
    OPEN-TRUST-10/11.
- **§41 (lead).** Suggested beads after BD-218:
  - M1: `trust::care` regime and valuation types with KAT-DC-41 and KA-DC-60/61;
  - M2: the service module with GATE-SVC-01, and the settle module with GATE-DEMO-04;
  - M2: GATE-DEMO-02 and GATE-DEMO-03;
  - M3: the estate graph with GATE-ESTATE-01, and the workbench with GATE-SETTLE-01.
- **App. L (lead).** Sources cited here:
  - DS01 TX HSC ch. 712: https://tcss.legis.texas.gov/resources/HS/htm/HS.712.htm
  - DS02 SOA/LIMRA 2005–2009 GI/SI study: https://www.soa.org/resources/experience-studies/2013/2013-gisi-study/
  - DS03 NIJ GPR study: https://nij.ojp.gov/library/publications/detecting-buried-remains-using-ground-penetrating-radar
    and https://www.ojp.gov/pdffiles1/nij/grants/238275.pdf
  - DS04 NIJ GPR years 2–3:
    https://nij.ojp.gov/library/publications/long-term-sequential-monitoring-controlled-graves-representing-common-burial
  - DS05 O. Reg. 30/11: https://www.ontario.ca/laws/regulation/110030
  - DS06 BAO Pre-plan & Prepay: https://thebao.ca/pre-plan-prepay/
  - DS07 NY GBL §453: https://www.nysenate.gov/legislation/laws/GBS/453
  - DS08 FL §497.459 (2026): https://www.flsenate.gov/Laws/Statutes/2026/497.459
  - DS09 FTC 2025 penalties:
    https://www.ftc.gov/news-events/news/press-releases/2025/02/ftc-publishes-inflation-adjusted-civil-penalty-amounts-2025
  - DS10 FTC 2026 notice: https://www.govinfo.gov/content/pkg/FR-2026-09-15/html/2026-18853.htm
  - DS18 FTC Funeral Rule guidance: https://www.ftc.gov/business-guidance/resources/complying-funeral-rule
- **App. A (lead).** Add the new ADR rows: ADR-PRICE-10…12, ADR-SVC-01, ADR-SPACE-10…12, ADR-PN-10…16 and
  ADR-TRUST-10…13. Update the meanings of ADR-SPACE-02/-08, ADR-PN-02…04 and ADR-TRUST-03…06.
