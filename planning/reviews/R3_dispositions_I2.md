# R3 dispositions: integrator I2 (§13 atlas, §14 demand, §15 case and custody, §16 operations)

File edited: `planning/plan_parts/P3A.md` (1,375 → 2,327 lines). `phij_refresh.py` was run because refusal rows
changed, and `--check` then reports `fresh`. `assemble.py --check` prints no CHECK lines. `refusal_catalog.py
--checks` raises only the expected BLOCK-OWNER findings for 750–756 and 770–772 (see FOR OTHER PARTS), plus
FAMILY-SPARE notes for the declared spares.

Counts:
- The 23 assigned items: 19 applied, 4 adapted, 0 already present.
- 8 related rows (S13 note, suites C and E, two round-2 items, cross-part asks from I1 and I5, requirement J):
  4 applied, 2 adapted, 2 already present.
- All 31 rows: 23 applied, 6 adapted, 2 already present.

| Item | Disposition | How | Where |
|---|---|---|---|
| R02 | applied | Measurement model: deaths → linked service episodes → sites → legal entities and brands → equipment. Spawn calibrates the joint distribution, not marginals. `BenchmarkSpec` names denominator, coverage, date and selection, else 729. CBP establishments are counted by primary activity. TX crematory volumes measure the crematory stage. A trade cremation is a second episode of one decedent. `Ordinary` and labelled `Stressed{kind}` worlds; 741 refuses only a mislabel. GATE-SPAWN-01 checks ordinary worlds against denominated benchmarks and no longer bounds single homes. GATE-SPAWN-02 fixtures: multi-site operator, combination site counted once, outsourced cremation as two episodes and one decedent, high and low volume survive, disaster labelled. | §14 intro; §14.1 owns and benchmark facts; §14.2; ADR-DEMAND-08, -09, -10; §14.4; INV-DEMAND-10; 729, 741; GATE-SPAWN-01, -02; OPEN-DEMAND-7 |
| R03 | applied | Forecast value is a four-arm decision experiment on the same CRN draws (baseline, proposed, perfect information, improved policy). It reports action changes, costs, exposures and tails. A "no value" result is scoped to policy, action set, forecast and support, and a Sim value is never a real-world dollar. KA-DC-50, recomputed with `python3 -I`: squared error 15 vs 13 (13% lower) flips a surge decision on night 4; 63 vs 7 (89% lower) flips nothing. The variance-share argument stays as a bound on MSE only. | §14 intro; §14.1 decisions; wedge-scale paragraph; §14.2; ADR-DEMAND-11; INV-DEMAND-6; DECIDE-DEMAND-03; KA-DC-50; KILL-DEMAND-1 note; §14.10 |
| R04 (§14 side) | applied | Current WONDER rule: relative 95% CI width, with < 20 deaths before the Feb 2026 release. Provisional counts move both ways (R3 URLs). Signed revision-aware nowcast: C(j+1) = C(j) + N⁺ − N⁻ with N⁻ ≤ C(j); 12 → 11 is one removal. Chain-ladder is the additions baseline. The state-minus-county backfill is removed. Coarser totals are used at their own support. Released zero is `Observed(0)`. Protection is a property of derivation and release (§32's release view). `ReliabilityTag` keeps the source-edition rule and the program's < 20 policy apart. KATs cover R3's six acceptance cases. 728 and §32's 271 cite each other. | §14.1 facts; §14.2; ADR-DEMAND-04, -05; `RevisionStep`, `RevisionCause`, `ReliabilityTag`; vintages bullet citing `WonderCell` and `WonderEdition`; INV-DEMAND-2, -9; 728; §14.6 prose; GATE-DEMAND-00; OPEN-DEMAND-6; §14.10 |
| R05 | applied | Coherent by construction: positive leaf intensities; parents are exact sums; leaf counts are drawn and parents summed from them, with no second step on counts. `HierarchySpec` states levels, basis, exposure vintage and dependence. Mixed exposure vintages refuse 726; negative or incoherent output refuses 727. Point reconciliation of a published aggregate uses NN-MinT (R3 URL), never plain MinT. Recomputed: (1, 10, 0) → (4, 7, −3), and the nonnegative optimum is (5.5, 5.5, 0). Proper predictive scores on counts. | ADR-DEMAND-03; `HierarchySpec`, `CoherentDraw`; INV-DEMAND-8; 726, 727; GATE-DEMAND-01; KA-DC-51 |
| R06 | applied | Three layers: observed, `ScenarioOverlay`, and the acquisition catalog. `AccessState` on every non-known attribute; `ClaimLayer`; `AcquisitionOpportunity` (FMT-ATLAS-4) ranked by §26's engine (ADR-GYM-20). Forbidden stays forbidden (257). `Licensed` stays unfetched until §32 admits its terms (260). Humans send. The gaps census counts decision-linked cells by access. GATE-DEMO-11 numbers recomputed: EVPI 21.5, EVSI 17.1, regret 21.5 → 4.4 ($k/yr), 5.7 per acquisition dollar. | §13 intro; §13.1; §13.2; ADR-ATLAS-08; §13.4 types; FMT-ATLAS-2, -4; INV-ATLAS-10, -11; GATE-ATLAS-00; GATE-DEMO-11; KILL-ATLAS-1; OPEN-ATLAS-11; §13.10 |
| D09 | adapted | R3's `DecedentIdentity` and `CaseEpisode` map onto existing types, so no duplicate type is minted: identity is §9.4's `TenantDecedentKey` and the episode is `CaseRecord`. New: `PhysicalRemainsUnit`, keyed by §9.4's `RemainsUnitId`; `DecedentLink`, `RemainsForm`, `Container`, `DestinationConstraint`, `DispositionProcess`, `ProcessAccounting`, and the `LineageEvent` DAG (FMT-CUSTODY-3: Intake, Split, Transform, Reunite, ContainerChange, Return). `CustodyState` is per unit, gaining `Consumed`, `Dispersed`, `CustodyUnknown.last_attested` and `Released.destination`; `CremainsHeld` and `InProcess` are removed (ALIAS rows). Mass is not conserved; accounting is declared, and a gap opens `ProcessAccountingGap`. `DecedentAccount` reconciles per decedent. New refusals 750–754. FL §497.607 is the first law row. | §15 intro; §15.1; §15.2; ADR-CUST-09; §15.4 types and bullets; FMT-CUSTODY-1, -3; reserved-act rows; INV-CUST-1, -4, -9, -10; G-UNITS; 750–754; GATE-CUSTODY-00, -01; GATE-DEMO-01; OPEN-CUST-8, -10; §15.10 |
| D13 | applied | `DispositionEligibility` per unit × process × equipment: declarations with provenance, hazards, resolution (Unresolved goes to a specialist route, plus Conflicted, RemovedVerified, Cleared and NotPresent), and the §16.8 equipment envelope. Unknown hazards never become fuel parameters. Health data is for service and safety only and is unreadable by price, demand or targeting code. The trade provider sees only its unit's evidence. Late evidence changes the digest, so G-IRREV refuses. DS12–DS14 are edition rows awaiting a verifier and are not generalized. Refusal 755; a hazard interlock row. | §15.1 facts; §15.2; ADR-CUST-10; §15.4 types; reserved-act rows; INV-CUST-4, -11; recovery table; 755; GATE-CUSTODY-01 hazard fixtures; OPEN-CUST-9; §15.10 |
| D14 (§16 side) | adapted | §22 already owns the concentration-time model (ADR-WORK-04, `ExposureInterval`, `ExposureCheck`, 196/197, GATE-WORK-03), so §16 mints no model and no refusal. Preparation commits only after §22's check on the worker's whole shift. "Prep-room hours" is removed. DS15/DS16 cited. Scheduling known answers recomputed with `python3 -I`: TWA 0.090 vs 0.465 for equal hours; two B jobs give 0.910 > 0.75; a peak day has TWA 0.111 with STEL 2.40 > 2; a [1.6, 2.2] window straddles 2.0. | §16.1; §16.2; ADR-OPS-08; §16.8 preparation; INV-OPS-12; §16.11 prose; GATE-OPS-08; §16.15 |
| D15 | applied | Recovery-transition table per interlock, listing evidence acts admitted while active, safeguarding still lawful, and acts still blocked. Rule 3 binds the unsafe effect only. Reported fact, attested actual event (including a signed wrong movement) and compliant transition are kept distinct. A safeguarding Receive leg is added (`CustodyBasis::Safeguarding`). Remediation never certifies a breach or a permission. GATE-CUSTODY-03 runs a bounded exhaustive search over R3's five cases plus a warm-held arrival. It requires safeguarding with resolved custody, or a typed infeasibility witness. | §15.2; ADR-CUST-12; `CustodyBasis`; INV-CUST-13; §15.5 recovery table; GATE-CUSTODY-03; OPEN-CUST-12 |
| D21 | adapted | The fix is a projection, not a new intent family. `RemainsUnitView` has five axes: custody, preservation, environment, process and readiness. `Storage` is split into `Preservation` (Embalmed cites `EmbalmingPerformed`; DryIce) and `Environment` (Ambient, Refrigerated, InVehicle), each with a `SensorTrace` (sensor, compartment, calibration, freshness). A wrong compartment or two disagreeing sensors open `SensorTraceConflict`. The legal test reads the environment, never body physics. An ALIAS row records the old `Storage`. All six R3 tests are fixtures. | §15.2; ADR-CUST-11; §15.4 types, storage and lineage bullets, JSON excerpt, `HoldingClock`; INV-CUST-12; GATE-CUSTODY-00, -01 |
| D22 | applied | The "1–5 calls, no queue" bullet is replaced. Intake is a multi-class contact workload (`ContactClass`, `ContactKind`) against roster availability (`ServerAvailability`). Erlang-A is only the pooled-centre comparator. KA-DC-52, recomputed: removal occupancy 4.6%; P(first call during a removal) 4.52%, or 9.35 a year; with 8 other contacts a day (ASSUMED), 50.98% and 144.3 a year. GATE-OPS-09 has the five R3 fixtures. | §16.1; §16.2; ADR-OPS-07; §16.4 types; §16.5; INV-OPS-11; GATE-OPS-09; KA-DC-52; OPEN-OPS-8; §16.15 |
| D23 | applied | Reservation states are `Tentative{lease}`, `Confirmed{promise}` and `InProgress`. `LeasePolicy` bounds renewals (159), and an expired hold's reuse refuses 151. The replan coordinator is a kernel service, not an agent. It proposes a `ReplanProposal`, collects acks for displaced `Confirmed` reservations (770), never displaces `InProgress` (771) or a hard service promise (§17's 196), records displaced exposure, and commits atomically through §12's sequencer. The output is a swap or a 153 witness. FMT-OPS-SWAP-1. GATE-OPS-07 has R3's eight tests plus a fuzz. | §16.1; §16.2; ADR-OPS-09; §16.4 types; FMT-RESERVATION-1; FMT-OPS-SWAP-1; INV-OPS-8, -9, -10; 151, 159, 770, 771; §16.12 verbs; GATE-OPS-07; OPEN-OPS-7 |
| D28 | applied | §14: `StressKind` journey families (cross-border, donation, unclaimed, disaster); the FL §497.607 row; disaster worlds report exposure even when infeasible. §15: `Journey` and `JourneyLeg` (release authority, carrier, border, receiving institution, final disposition), `OutsideScope` handoffs, donation `Return`, unclaimed clocks, a veteran-benefit packet, and `DecedentLink::Unresolved` for disaster identification. §16: compound stress, resilient capacity, mutual aid. Acceptance fixtures are in GATE-CUSTODY-04; the surge demo is GATE-DEMO-09. | ADR-DEMAND-10; `WorldSupport`, `StressKind`; ADR-CUST-13; §15.4 `Journey`, deadlines; GATE-CUSTODY-04; OPEN-CUST-11; §16.7 compound stress; ADR-OPS-11; GATE-DEMO-09 |
| S04 (§13 side) | applied | Subject-typed identity: `ExternalIdentifier`, `IdSubjectKind`, `SameAs::{Site, LegalEntity}`, `MatchBasis`, `AtlasRelation` (OperatesAt, CoLocatedWith, SuccessorTo, PermitAppliesTo), and `RelationClaim` (FMT-ATLAS-3). Two typed cascades. An EIN or BN never alone merges sites (708). IRS URLs cited. GATE-ATLAS-01 has per-type precision; GATE-ATLAS-02 has fixtures a–e. | ADR-ATLAS-06; §13.4; entity-resolution bullet; INV-ATLAS-3, -9; 708; GATE-ATLAS-01, -02 |
| S14 (§13 side) | applied | `RoutingUse`, `RoutingQualification`, `QualCheck` and `HandoffTerm`; `DriveTime` gains `qualified` and `handoff`. Use below the qualification refuses 709. StatCan RNF limits cited. Lane T qualifies at most for StrategicCatchment until its turn connectivity is audited. No lane is dispatch-qualified by default. | ADR-ATLAS-03, -07; §13.4; INV-ATLAS-7; 709; GATE-ATLAS-03; DECIDE-ATLAS-01; OPEN-ATLAS-10; GATE-DEMO-09 (d) |
| Req. B | applied | Every clause: one decedent to many units through attested split and transform events; one custody state per active unit plus lineage; unresolved units keep the last attested position, observations and investigation; per-decedent reconciliation without duplication; consumed inputs never reused; authority binds units and recipients. | INV-CUST-1, -4, -9, -10; G-UNITS; 750–753; GATE-DEMO-01 |
| T-B (§13 side; suite B) | applied | The acquisition catalog is a rights-aware decision information market. Its examples are suite B's. Distinguishes forbidden from licence-required. Success is measured as decision-relevant closures per acquisition dollar. | ADR-ATLAS-08; acquisition-catalog bullet; FMT-ATLAS-4; GATE-DEMO-11 |
| T-C (§16 side) | adapted | §17 owns `ServiceSpecification`, `ServicePromise`, `ServiceQuality`, `check_service()`, 196 and GATE-SVC-01, so §16 only consumes them. Plans are checked before admission. Interpreter capacity and accessible chapels are resources. `Confirmed{promise}` reservations are never displaced without an amendment. Cards show `service_quality` beside cost. | ADR-OPS-10; `ResourceKind`; `ResvState`; INV-OPS-13; §16.12 envelope |
| T-D (§16 side) | applied | `ResilientCapacity` couples power, fuel, refrigeration reserve, transport, staff, retort recovery, space and legal release, and names the limiter that binds. `MutualAidAgreement` (FMT-MUTUALAID-1) has a registered `AllocationRule` that orders by custody safety and clock margin and never uses payment or family attributes; an unregistered rule refuses 772. Mutual-aid slots need acknowledgment (154). | ADR-OPS-11; §16.4 types; §16.7; INV-OPS-14; 154, 772; GATE-DEMO-09; OPEN-OPS-9, -10; §16.15 |
| T-G (§15 side; suite D) | applied | `ContinuityPacket` (FMT-CUSTODY-4): signed and expiring, grants no authority, refused after expiry (756). Paper legs enter at their real times. A stale restore projects affected units as `CustodyUnknown` with `RestoreGap`, never at the old location, under §12's witness and quarantine. GATE-CUSTODY-04 implements the track-7 demonstration. | ADR-CUST-14; §15.4; `DiscrepancyKind::RestoreGap`; INV-CUST-14; 756; `custody continuity export`; GATE-CUSTODY-04 |
| Demo: two authorized urns, two recipients | applied | GATE-DEMO-01 (M1, blocks machinery): two episodes, one decedent; body → U_0 → U_1, U_2 to R_1, R_2; refusals 753, 750, 751; subjects validate as `Unit` (reusing GATE-RESERVED-01's fixtures); no person data. | §15.8 |
| Demo: power failure + road closure + surge | applied | GATE-DEMO-09 (M2; disables mutual aid until it passes): O1, O2 and hospital H; 36-h outage, 18 h of fuel, a closed road, an absent crew, +40% surge (ASSUMED). Pass criteria (a)–(g): safeguards or a witness; agreement, acks and the allocation rule; no disposition advanced and no promise dropped; a sealed road graph because no lane is dispatch-qualified; S09 adequacy; recovery without stale custody; bottleneck plus a resilience card. | §16.13 |
| Demo: unknown fact with valuable measurement | applied | GATE-DEMO-11 (M2; disables the acquisition catalog until it passes): pass criteria (a)–(e) with the recomputed EVPI and EVSI. Criterion (d) names `ImportReview`, FMT-IMPORT-1, 270 and GATE-DATA-04. | §13.8 |
| S13 (§13.4 note) | adapted | §13 states its share of the working set: 0.22 GiB ÷ 30 M pairs ≈ 7.9 bytes per pair. The storage-boundary measurement itself is §29/§33's. | §13.4 edge-set note |
| Suite C | applied | ADR-OPS-06 now graduates physics on decision sensitivity, a narrowed critical bound, or a binding safety, feasibility or common-mode constraint; cost share is context only. The certificate names the bounds that changed the action. A lumped cooler model is used only under §31's adequacy test (S09). | §16.2; ADR-OPS-06; `ResilientCapacity.basis`; GATE-DEMO-09 (e) |
| Suite E | adapted | The observatory is §26's. §13's catalog reads its domain-shift, instrument-health and missingness signals to rank re-observation. | acquisition-catalog bullet |
| R2-agy-06 (`ActPacket.subject` stays `SubjectId`) | already present | Kept. `ObservationRecord`, `Discrepancy` and `DeadlineObligation` subjects also became `SubjectId`s (I1's ask). | §15.4 |
| R2-agy-07 (`next_actions` grammar `act packet <subject> <ActId>`) | already present | Kept. New fix commands follow it (`act packet <unit> RemainsDivision`). | §15.7; §15.6 |
| I1 asks to I2 | applied | `RemainsUnitId` from §9.4, with physical rows taking `Unit`; `Preservation::Embalmed` cites `EmbalmingPerformed`; ADR-CUST-06 uses Λ = Σ_j ∫ β_j dA_j and ADR-GYM-18's two certificate paths; subjects are `SubjectId`s validated by `SubjectSpec`; reservations go through §12's sequencer (ADR-LEDGER-07); `AcquisitionOpportunity.value` is ADR-GYM-20's EVSI; GATE-DEMO-01 reuses GATE-RESERVED-01's fixtures. | ADR-CUST-06; §15.4; FMT-RESERVATION-1; INV-OPS-8; ADR-OPS-09; §13.4; ADR-ATLAS-08; GATE-DEMO-01 |
| I5 asks to I2 | applied | `rights` is now "§7.4 Label with §32's SourceRights". The `AccessState::Forbidden` ↔ `PolicyForbidden` and unheld `Licensed` ↔ `LicenceRequired` mappings are stated. GATE-DEMO-11 (d) names `ImportReview`, FMT-IMPORT-1, 270 and GATE-DATA-04. `Denominator` gains `NonemployerFirms` and `MapFeatures{kind}`. `RevisionStep` and `ReliabilityTag` derive from `WonderCell` and the edition rule, with net revision = added − removed. 728 ↔ 271 cross-cite. `SourceManifest.acquisition` already has §13's `AcquisitionId`, defined in `AcquisitionOpportunity`. | §13.4; GATE-DEMO-11; §14.4; §14.6 |
| Req. J (L9) on own gates | applied | Every §13–§16 gate states blocks, disables, selects or diagnostic. GATE-ATLAS-01 selects the route through KILL-ATLAS-2; GATE-CUSTODY-02 disables EX-2 and EX-3 as endpoints; GATE-POOL-01 disables `cluster synergy`. | §13.8; §14.8; §15.8; §16.13 |

New IDs (all register rows end `(R3-<id>)`):
- §13: ADR-ATLAS-06…08; FMT-ATLAS-3, -4; INV-ATLAS-9…11; FDCARE-REF-708, -709; GATE-ATLAS-02, -03; GATE-DEMO-11;
  OPEN-ATLAS-10, -11.
- §14: ADR-DEMAND-09…11; INV-DEMAND-8…10; FDCARE-REF-726…729; GATE-DEMAND-01; GATE-SPAWN-02; DECIDE-DEMAND-03;
  KA-DC-50, -51; OPEN-DEMAND-6, -7.
- §15: ADR-CUST-09…14; FMT-CUSTODY-3, -4; INV-CUST-9…14; G-UNITS; FDCARE-REF-750…756 (sub-family REMAINS 750–769,
  exit 3); GATE-CUSTODY-03, -04; GATE-DEMO-01; OPEN-CUST-8…12. ALIAS rows for `Storage`,
  `CustodyState::InProcess` and `CustodyState::CremainsHeld`.
- §16: ADR-OPS-07…11; FMT-OPS-SWAP-1; FMT-MUTUALAID-1; INV-OPS-9…14; FDCARE-REF-159, -770…772 (sub-family
  OPS-COORD 770–789, exit 3); GATE-OPS-07…09; GATE-DEMO-09; KA-DC-52; OPEN-OPS-7…10.
- No bead is renumbered, no crate is added, and KA-DC-29 is left unused.

## FOR OTHER PARTS

- **Spine §S10 and `tools/refusal_catalog.py` (lead; I4/I5 may edit tools).**
  - Block 700–799's owner column should read §13–§16.
  - In `BLOCKS`, `(700, 799, …)` should gain owners "15" and "16".
  - §15.6 declares sub-family REMAINS (750–769, exit 3) and §16.11 declares OPS-COORD (770–789, exit 3), because
    120–129 and 150–159 are full.
  - These changes clear the BLOCK-OWNER findings for 750–756 and 770–772.
  - Add both sub-families to App. I.4's DECL table if it lists part-declared sub-families.
- **Spine §S9.** No new crate. New modules are `fdcare-world::custody`, holding lineage and eligibility (M1) and
  journeys and continuity (M2), and `fdcare-world::ops`, holding leases and the coordinator (M1), the contact model
  (M1), and resilience and mutual aid (M2).
- **§9.4 (I1).**
  - `TransferReceipt` should name the remains units it moves.
  - The support table's "Decedent → Resource occupancy" row should read per remains unit.
  - §18's `RemainsUnitRef` should be §9.4's `RemainsUnitId`.
- **§12 (I1/I4).** ADR-LEDGER-08's quarantine (233) should name §15's `RestoreGap` projection. GATE-DEMO-10's custody
  half should cite GATE-CUSTODY-04.
- **§27.7, §27.8, App. J.2, J.5, J.8 (I1 for P4; lead for App. J).**
  - Mint these reserved rows, all with subject `Unit` except as noted:
    - `RemainsDivision`, which names each child unit and its destination;
    - `RemainsReunited` (subject `Units`, one decedent);
    - `ContainerAssigned`;
    - `ProcessOutputRecorded{kind}`;
    - `DeviceRemoved`;
    - `HazardClearance{equipment}`.
  - `CremainsReleased` binds one unit and its `DestinationConstraint` (753).
  - `DispositionReleased` adds "unit not Consumed (750); DispositionEligibility Known (755)" and a `scattering` kind.
  - Reword phase rule 3: "No interlock that blocks this act's effect is active (332). An act that §15.5's recovery
    table names as clearing evidence or safeguarding for that interlock is admitted while it is active."
  - In §27.7, change "§15's `Storage::Embalmed`" to `Preservation::Embalmed`.
  - In §27.8:
    - add the interlock "disposition hazard unresolved", which blocks release to that equipment and clears on
      `DeviceRemoved` or `HazardClearance{equipment}`;
    - cite §15.5's recovery table;
    - admit the safeguarding Receive leg (`CustodyBasis::Safeguarding`) under the authorization interlock;
    - note that a coordinated swap (ADR-OPS-09) is not a withdrawal (344).
- **§17 and §22 (I3).**
  - NAME-COLLISION 196 is still open: §17 defines `ServicePromiseDropped` and §22 defines
    `ExposureLimitInfeasible`. §16 cites both by name with 196. Whichever is renumbered, update these citations:
    ADR-OPS-08 and -09, INV-OPS-10 and -12, the §16.11 prose, GATE-OPS-07 and -08, and GATE-DEMO-09 (c).
  - ADR-SVC-01's `DividedRemains` should cite §15's `DestinationConstraint` per child unit.
  - §22's rosters feed `ServerAvailability`.
  - GATE-WORK-03 is cited by GATE-OPS-08.
- **§18 (I3).** Inter and Inurn events take `unit: RemainsUnitId`.
- **§20 (I3).** Cite `AccessState::PublicOnRequest` for the Texas HSC §712.041(d) statements (R3-D04).
- **§21 (I4).**
  - `SensorTrace` fields (sensor, compartment, calibration, freshness) and the ventilation control state come from
    §21.
  - Body-cooling physics stays distinct from the legal environmental test (ADR-CUST-11).
- **§23 (I4).**
  - Add a resilience-investment card ranked by exposure reduced first and money second (GATE-DEMO-09 (g)).
  - Cards show `service_quality` and the physical bounds that changed the action (ADR-OPS-06).
- **§24 (I4).** These enter as edition rows awaiting a non-author verifier:
  - DS11, FL §497.607: division, parts, unclaimed remains;
  - DS12, NY crematory FAQ: implant declarations;
  - DS13, Ohio §4717.29;
  - DS14, CDC radioactive decedents;
  - DS15, OSHA 1910.1048 values;
  - DS16, OSHA's 2005-07-08 interpretation;
  - hazard-handling and decontamination rows per jurisdiction × process (OPEN-CUST-9);
  - division and commingling rows (OPEN-CUST-8);
  - journey rows: US ↔ CA permits, anatomical donation, unclaimed remains, veteran checks (OPEN-CUST-11).
- **§26 (I1).**
  - §26.12's NOTE should add KA-DC-52 (§16).
  - ADR-GYM-20 ranks `AcquisitionOpportunity`.
  - DECIDE-DEMAND-03 uses ADR-DET-02's CRN and §26's S.
- **§28 and §39 (I1, lead).** Register the new verbs:
  - `atlas relation show/propose`, `atlas lane show`, `atlas scenario show`, `atlas acquire list/propose`,
    `atlas gaps --access`;
  - `demand benchmark list`, `demand revisions`, `demand spawn --stress`;
  - `custody units`, `custody lineage`, `custody axes`, `custody recovery`, `custody continuity export`,
    `eligibility show`, `journey show`;
  - `ops lease show/renew`, `ops replan propose/show/ack`, `intake workload`, `ops resilience`, `ops aid show`.
  - Add envelope keys `reliability`, `world_support` and `service_quality`.
- **§31 (I4).**
  - DECIDE-FSIM-02's "≥ 2% of cost or binds a constraint" should read: decision sensitivity, a narrowed critical
    bound, or a binding safety, feasibility or common-mode constraint, with cost share as context only (suite C).
  - Specify the lumped-cooler adequacy test (S09) that ADR-OPS-06 and GATE-DEMO-09 (e) cite.
- **§32 (I5).**
  - §32.5 should map NSD and GNIS points to `Denominator::MapFeatures{kind}` and nonemployer firms to
    `NonemployerFirms`.
  - 271 should cite 728.
- **§35 (lead, Part VI).** Register these gates, each with its kind and owning section:
  - GATE-DEMO-01: M1, blocks, §15.8;
  - GATE-DEMO-09: M2, disables mutual aid, §16.13;
  - GATE-DEMO-11: M2, disables the acquisition catalog, §13.8;
  - GATE-ATLAS-02: M2, disables;
  - GATE-ATLAS-03: M2, selects;
  - GATE-DEMAND-01, GATE-SPAWN-02, GATE-CUSTODY-03, GATE-OPS-07 and GATE-OPS-09: M1, blocks;
  - GATE-CUSTODY-04 and GATE-OPS-08: M2, disables.
  - Also register DECIDE-DEMAND-03 (registered M1, read M2).
- **§36 and §38.** OPEN-ATLAS-10, -11; OPEN-DEMAND-6, -7; OPEN-CUST-8…12; OPEN-OPS-7…10.
- **§41 beads.**
  - One bead per new gate and demo.
  - Format-freeze beads:
    - FMT-ATLAS-3 before M2;
    - FMT-CUSTODY-3 and FMT-OPS-SWAP-1 at M1;
    - FMT-ATLAS-4, FMT-CUSTODY-4 and FMT-MUTUALAID-1 at M2.
- **App. D (lead).**
  - D.13: add the signed revision-aware nowcast, C(j+1) = C(j) + N⁺ − N⁻ with N⁻ ≤ C(j), with chain-ladder as the
    additions baseline.
  - D.14: add the MinT counterexample (1, 10, 0) → (4, 7, −3), NN-MinT (5.5, 5.5, 0), and coherent draws from
    positive intensities.
  - D.18: use Λ = Σ_j ∫ β_j dA_j (ADR-GYM-18).
- **App. G (lead).** Glossary entries:
  - "physical remains unit";
  - "case episode";
  - "`CustodyState` (per unit)";
  - "`DecedentAccount`";
  - "tentative hold / lease";
  - "stressed world".
- **App. H (lead).**
  - New registries: lease policies, allocation rules and mutual-aid agreements.
  - New rows in `reserved_acts.toml` (listed under §27.7 above).
  - `BenchmarkSpec` fields on source rows (as I5 asks).
- **App. L (lead).** R3 URLs used here, each a source row:
  - https://wonder.cdc.gov/wonder/help/mcd-provisional.html
  - https://wonder.cdc.gov/datause.html
  - https://robjhyndman.com/publications/nnmint/
  - https://www.census.gov/programs-surveys/cbp/about/glossary.html
  - https://www.irs.gov/businesses/small-businesses-self-employed/valid-eins
  - https://www.irs.gov/pub/irs-pdf/p4485.pdf
  - https://www150.statcan.gc.ca/n1/pub/92-500-g/92-500-g2025001-eng.htm
  - https://www.flsenate.gov/Laws/Statutes/2026/497.607 (DS11)
  - https://dos.ny.gov/crematory-frequently-asked-questions (DS12)
  - https://codes.ohio.gov/ohio-revised-code/section-4717.29 (DS13)
  - https://www.cdc.gov/radiation-emergencies/hcp/clinical-guidance/medical-examiner.html (DS14)
  - https://www.osha.gov/laws-regs/regulations/standardnumber/1910/1910.1048 (DS15)
  - https://www.osha.gov/laws-regs/standardinterpretations/2005-07-08 (DS16)
  - Several overlap I5's list. Every law row awaits a non-author verifier.
- **P6 and P7 (lead).**
  - GATE-SPAWN-01's restatements should say "ordinary worlds; stressed worlds labelled, not deleted".
  - Wherever ADJ-8 is restated (spine §S7.13, P01), add: "forecast value is read only from DECIDE-DEMAND-03, in
    Sim".
  - ADJ-11's "graduation-only physics" is unchanged in meaning; drop any "≥ 2% of cost" gloss.
