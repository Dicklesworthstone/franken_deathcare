## 13. National atlas, catchments and the ignorance map

The atlas is the owner's national twin: every cemetery, funeral establishment, crematory, care centre and transfer
service in the US and Canada, with operators, origins of demand and drive times to markets (E003). Free data
identify sites and locations; they almost never identify state. The atlas is therefore a **registry graph whose
attributes are Claims with knowledge states**, and it publishes what is unknown as prominently as what is known.
It never prints a number it does not have (KILL-ATLAS-1), and it never treats "unknown in this public artifact" as
"impossible to learn": every unknown carries an access state, and the ignorance map is also an acquisition frontier
that names the costed, rights-cleared observation that could change a decision (ADR-ATLAS-08; R3-R06).

### 13.1 What it owns and decisions served

**Owns.** Site, operator (legal entity), origin, county/CD, CBSA/CMA and market nodes; subject-typed identity and
relation edges (`SameAs` for sites and for legal entities, `OperatesAt`, `CoLocatedWith`, `SuccessorTo`,
`PermitAppliesTo`; ADR-ATLAS-06); drive-time edges by routing lane, each with a use qualification (ADR-ATLAS-07);
`CatchmentDef` and `MarketDef` objects; per-attribute knowledge states and access states; scenario overlays, which
are never factual attributes; the acquisition catalog; the gaps census (`atlas gaps`, the ignorance map); county
control-total reconciliation.

**Decisions served.** Distance to markets and catchment demand for any site (E003); the footprint and road graph from
which FS-1 worlds are spawned (§14.3); acquisition and closure screening context for §23 (never a valuation);
density and pooling geography for §16.7; the acquisition frontier: which observation, at what cost, lead time and
rights, could change which decision (§23 cards, §26's model-discrimination engine; R3-R06, R3-M25).

**Base facts (all FACT unless marked).**

| Layer | Count and caveat | Anchor |
|---|---|---|
| USGS NSD cemeteries (FCODE 82010) | 187,289 points; 164,330 addressed; no owner, status or size | E330 |
| GNIS archive (2021-08-25) | 154,369 cemeteries; current GNIS has zero Cemetery rows | E329 |
| OSM (ODbL) | US landuse=cemetery 137,118; grave_yard 62,986; funeral_directors 5,796; crematorium 241 | E331 |
| OSM Canada | 12,061 / 413 / 764 / 44 for the same tags | E331 |
| CBP 2023 | NAICS 812210 15,183 funeral establishments; 812220 5,049 cemetery establishments | E335 |
| Canadian Business Counts (Jun 2026) | 1,265 funeral homes and 329 cemeteries/crematoria with employees | E342 |
| NY DOS cemeteries | 1,945 corporations (1,650 active, 257 abandoned, 8 dissolved); 1,767 located rows | E343 |
| NY DOH mortuaries (T2) | 1,544 features with a `Capacity` field; no stated terms | E344 |
| TX TFSC 2024 crematory report (T2) | 210 rows, 208 numeric, 131,025 cremations; no addresses | E345 |
| IL IDFPR (ODbL) | 187 licensed cemetery authorities, 800 exempt, 991 partially exempt; no street address | E347 |
| Ontario BAO | 5,260 cemetery operators, 3,021 active sites; register is search-only | E350 |
| THC cemeteries (TX) | ~14,000 known; updated 2026-11-15; no licence stated | E353 |
| FL FGDL cemeteries (T2) | 3,880 features; some fields come from Find a Grave | E353 |

**Coverage of the attributes that carry economics** (`python3 -I deliverables/scripts/b2_coverage_census.py
planning/research/R6_public_data_catalog.csv`, upper bounds, no de-duplication; C017 VERIFIED):

- Operating status with direct per-site evidence: at most 7,795 points, **4.2%** of NSD.
- Remaining cemetery inventory: **0** sites (E373). Funeral-home case volume: **0** sites (E374). Both are absent
  from public bulk data; their access state is `OperatorControlled`, not `not_observable` in principle.
- Per-site cremation volume: Texas only, 208 numeric rows against a US crematory count that is itself OPEN (C017).
- Per-entity trust balances: 0 published in bulk (E375); aggregates only (Ontario, SCI, Carriage). Texas cemetery
  care-fund annual statements are available to the public on request (HSC §712.041(d); R3-D04; App. L), so their
  access state is `PublicOnRequest`, and a retrieved statement enters with its source, period and measured scope.
- Located funeral-home register rows (CT, NY): 1,835 = 12.1% of CBP; OSM funeral_directors adds 38.2% (ODbL).

CBP counts establishments classified by primary activity, so a combination funeral home and cemetery counts once,
under one code, and the 812210 and 812220 totals do not partition the provider network; its size classes measure
employment, not case volume (R3-R02; App. L, https://www.census.gov/programs-surveys/cbp/about/glossary.html).

A map of 187,289 points invites reading each as an operating business with known capacity. The design's job is to
stop that reading, and to say which observation would end the ignorance where a decision depends on it.

### 13.2 Verdicts on method

| Candidate | Verdict | Role | Anchors |
|---|---|---|---|
| Numeric status, inventory, volume for every site | **KILL** | KILL-ATLAS-1, a standing refusal | H-B2-F; E021 |
| National agent-based model of every death | DOWNGRADE | Events only in focal worlds (§14.3) | H-B2-B; X-B2-1 |
| Full national atlas at M0 | DOWNGRADE | Tabular skeleton at M0; routing M2+ | X4 §4; ADJ-12 |
| Registry graph + knowledge states + published gaps | **ADOPTED** | The M2+ data model | B2 §6.5; ADJ-12 |
| Huff proxy for per-home volume | DOWNGRADE | County support good, node poor; cluster only (§14.3) | E374; X7 |
| Every identifier match as one site `SameAs` | **KILL** | Subject-typed identity, relations (ADR-ATLAS-06) | R3-S04 |
| Routing fitness read from licence and coverage | **KILL** | Use-qualified routing (ADR-ATLAS-07) | R3-S14 |
| Unknown as unlearnable | **KILL** | Access states and costed acquisition (ADR-ATLAS-08) | R3-R06 |
| Scenario values written into factual fields | **KILL** | Labelled scenario overlays beside the state | R3-R06 |

### 13.3 Decisions

- **ADR-ATLAS-01 Registry graph with per-attribute knowledge states.** Every attribute of every node is a Claim
  (§7) with evidence class, knowledge state, source vintage and licence lane. A node may have identity and location
  and nothing else; that is a complete, honest node. Numbers appear only where evidence exists, or where a node is
  classed by evidence into a declared archetype and the value is an interval with a reference-class UU term. Why:
  single-digit-percent evidence (§13.1) means imputed numbers would be `ModelledUncalibrated` forever, with no
  resolution stream (NL-4), and G-EXEC forbids rendering them as known (E021).
- **ADR-ATLAS-02 Phasing (ADJ-12).** M0: a tabular T0/T1 site skeleton (NSD + GNIS crosswalk, CBP/QCEW, IRS EO BMF
  (c)(13), CRA T3010, VA NCA, open state rosters, StatCan Business Counts, CanVec) inside `fdcare-ingest`, with no
  polygons and no routing on the M0 critical path. M2: routing lanes, isochrone catchments and the full registry
  graph in the ingest closure. M3: entity-resolution audit and the first published gaps census (GATE-ATLAS-01).
  Routing is never an exit gate. Why: B5 wins M0–M1 phasing, B2 wins the M2+ data model (ADJ-12); the M1 wedge runs
  on a synthetic metro road graph (§14.3), which is enough to expose gate and capacity failures (X6 §3).
- **ADR-ATLAS-03 Two routing lanes, never mixed.** Lane O: OSRM v26.11.0 (BSD-2, run as a subprocess) on Geofabrik
  OSM; all outputs live in the ODbL store, because cached matrices may be Derivative Databases (E354; OPEN-ATLAS-2).
  Lane T: a public-domain router over TIGER/Line 2026 roads with MTFCC class speeds (ASSUMED), shippable as T0, US
  only. Canada has no lane T until a non-TIGER public road source is qualified on topology and use fitness, not
  availability alone (OPEN-DATA-4; ADR-ATLAS-07): StatCan's 2025 Road Network File lacks one-way streets, dead ends
  and other obstacles and is not recommended for emergency dispatch (R3-S14; App. L,
  https://www150.statcan.gc.ca/n1/pub/92-500-g/92-500-g2025001-eng.htm), so it could qualify for strategic
  catchments at most. Canadian drive times are lane O only. Every drive-time Claim names its lane, vintage and use
  qualification. Why: lane O is the better graph; lane T is the only shippable one; mixing them would launder
  share-alike data into the core (X7 §3.4).
- **ADR-ATLAS-04 Opaque join keys and two stores.** `AssetbaseCore` (T0/T1) and `AssetbaseOdbl` (T1-SA) are separate
  stores joined only by opaque `SiteId` / `OriginId` (§9). `osm_id` never appears in a core record; NSD's
  `PERMANENT_IDENTIFIER` and GNIS_ID are attributes, not keys. Why: NSD points and block groups have no `osm_id`, and
  storing it in core would breach the lane rule (X7 §3.5; ADJ-12).
- **ADR-ATLAS-05 Catchment is not market, and neither is antitrust.** A `CatchmentDef` is a soft membership
  P(site | origin, segment) under a named, hashed rule. A `MarketDef` is a named, versioned set (an FTC-style local
  market, a religious or ethnic sub-market). The county is never the market. The system makes no competition-law
  claim. Why: the FTC SCI–Stewart record defines local and segment markets and excludes cremation from the funeral-
  services market (E384; C019 PARTIALLY_SUPPORTED); those are stress designs with a date, not coefficients.
- **ADR-ATLAS-06 Subject-typed identity: sites are not organizations (R3-S04).** Every external identifier is an
  `ExternalIdentifier` scoped by issuer, namespace, subject kind and validity interval. Identity has two kinds:
  `SameAs::Site` merges two `SiteId`s; `SameAs::LegalEntity` merges two `OperatorId`s. Everything else is a
  relation that never merges nodes: `OperatesAt` (operator → site, with validity), `CoLocatedWith`, `SuccessorTo`
  (operator → operator) and `PermitAppliesTo` (licence or permit → site and capability). An EIN or BN resolves a
  legal entity and is never alone the basis of a site merge (708): the IRS documents one EIN covering several
  businesses (R3-S04; App. L, https://www.irs.gov/businesses/small-businesses-self-employed/valid-eins and
  https://www.irs.gov/pub/irs-pdf/p4485.pdf), and a chain can run several funeral homes and a crematory under one
  entity. A licence match is deterministic only within its issuing jurisdiction, licence class and subject kind.
  A site keeps its `SiteId` across operator changes: an ownership transfer closes one `OperatesAt` and opens
  another, and a merger adds `SuccessorTo`. Why: an organization match read as a site match silently collapses a
  chain's locations, and the existing reversible-merge and agent-proposal safeguards do not stop that by
  themselves (INV-ATLAS-3 only records the merge).
- **ADR-ATLAS-07 Routing artifacts carry a use qualification (R3-S14).** A routing artifact (lane × region ×
  vintage) is qualified for one of `ExploratoryMarketAccess`, `StrategicCatchment` or `OperationalDispatch`, each
  with its own checks: reachability; turn and one-way rules; ferries, bridges and seasonal or temporary closures;
  time-dependent travel where the use needs it; drive-time tail error; top-K candidate recall; and stability of the
  decision ranking it feeds. A border crossing, permit lead time, jurisdictional constraint or handoff latency is a
  separate `HandoffTerm` on the edge, never folded into network distance. A drive time used above its
  qualification refuses 709. Lane T qualifies at most for `StrategicCatchment` until its turn connectivity is
  audited, as does any lane without turn and closure data; `OperationalDispatch` in Shadow needs an artifact that
  passed GATE-ATLAS-03 plus a live
  closure overlay, and Sim dispatch runs on the world's own synthetic graph (§14.3, §16.6). Why: an average
  catchment-share difference can hide one badly wrong isolated service area, and a licence plus road lines is not
  a routable operational network.
- **ADR-ATLAS-08 Three layers and an acquisition frontier (R3-R06; T-B, §13 side).** The atlas keeps three layers that
  never mix: (1) **observed and source claims**, written only from evidence with provenance and review; (2)
  **assumptions and scenarios**, a named `ScenarioOverlay` that may vary an attribute for analysis and renders beside
  the factual state, never in it; (3) **acquisition opportunities**, typed proposed actions with access state,
  expected cost, lead time, observation model, rights and purpose, and the decisions they may change. Every
  non-`known` attribute carries an `AccessState` (bulk download, public individual document, public on request,
  operator controlled, licensed, restricted partner, not collected, unknown availability, or forbidden by policy).
  Opportunities are ranked by decision value where a card or DECIDE record depends on the attribute: §26's
  model-discrimination engine (ADR-GYM-20; R3-M25) generates worlds consistent with the evidence, finds those that
  reverse the decision and prices the observation that separates them; elsewhere they rank by cost and lead time. A
  new record can raise, lower or leave decision certainty unchanged, so the census counts decision-relevant closures,
  not rows. A source forbidden by policy (T3) stays forbidden and is explained, never acquired (257); a source
  unavailable until terms are negotiated is `Licensed` and stays unfetched until §32 admits its terms (260). Requests
  are prepared by agents and sent, paid for or licensed only by humans. Why: unknown retort capacity and care-fund
  statements are learnable at a price; treating them as permanent gaps biases evidence buying, while imputing them
  breaks KILL-ATLAS-1.

Licence lanes are owned by §32. The atlas records, per attribute, which lane its value came from, and applies the
corrected lane assignments of ADJ-12: **IL IDFPR is ODbL** (R6 catalog 3.06); **THC is T1 internal** (4.14; its
geometry is not exported until its licence is read, OPEN-DATA-3); **raw FGDL is T2**, with Find a Grave fields
stripped at ingest (4.15, E353). T3 sources (Find a Grave, BillionGraves, FamilySearch, LADMF, NHGIS, Regrid, SEDAR+)
are never fetched.

### 13.4 Types and interfaces (DESIGN)

```rust
// fdcare-ingest::assetbase_core / assetbase_odbl write; fdcare-world::atlas reads. std-only, forbid(unsafe_code).
pub enum SiteKind { Cemetery, FuneralEstablishment, Crematory, HydrolysisFacility, NorFacility, CareCentre,
                    TransferService, Combination(BTreeSet<SiteKind>) }
pub struct SiteNode { id: SiteId, kind: SiteKind, loc: ClaimRef /* point, lane-tagged */,
                      operator: Option<ClaimRef> /* current OperatesAt RelationClaim */, attrs: AttrMap,
                      source_vintage: VintageRef, lane: LicenceLane }
pub struct AttrMap(BTreeMap<AttrKey, ClaimRef>);       // status, capacity, volume, acreage, inventory, ...
pub enum OperatingStatus { ActiveEvidenced(SourceRef), InactiveEvidenced(SourceRef),
                           LikelyActive(ProxyRef), Unknown }   // Unknown is the default; never a probability
pub struct ExternalIdentifier { issuer: IssuerId /* agency or registry */, namespace: IdNamespace,
                                subject_kind: IdSubjectKind, value: ExternalRef /* §9.3, lane-scoped */,
                                valid: Interval<CivilDate> }   // a reissued value is a new subject in a new interval
pub enum IdSubjectKind { PhysicalSite, Establishment { licence_class: LicenceClassRef }, LegalEntity,
                         Permit { class: PermitClassRef }, Brand }
pub enum SameAs {                                           // identity: the only records that merge nodes
    Site { a: SiteId, b: SiteId, basis: MatchBasis, evidence: EvidenceClass, recorded: EventId },
    LegalEntity { a: OperatorId, b: OperatorId, basis: MatchBasis, evidence: EvidenceClass, recorded: EventId } }
pub enum MatchBasis { Deterministic { step: CascadeStep, id: ExternalIdentifier }, Fuzzy { score: Qty<Prob> } }
pub enum AtlasRelation {                                    // relations: never merge nodes (ADR-ATLAS-06)
    OperatesAt { operator: OperatorId, site: SiteId, valid: Interval<CivilDate> },   // the OperatorEdge
    CoLocatedWith { a: SiteId, b: SiteId },
    SuccessorTo { successor: OperatorId, predecessor: OperatorId, at: CivilDate },
    PermitAppliesTo { permit: ExternalIdentifier, site: SiteId, capability: SiteKind, valid: Interval<CivilDate> } }
pub struct RelationClaim { relation: AtlasRelation, basis: MatchBasis, evidence: EvidenceClass /* Derived |
                           Assertion */, recorded: EventId }                         // FMT-ATLAS-3; un-merge appends
pub enum RoutingLane { O { osrm: Version, extract: VintageRef /* buffered region */ },
                       T { tiger: Vintage, speeds: SpeedTableRef /* MTFCC speeds, digest-pinned */ } }
pub enum RoutingUse { ExploratoryMarketAccess, StrategicCatchment, OperationalDispatch }   // ordered
pub struct RoutingQualification { lane: RoutingLane, region: RegionRef, vintage: VintageRef, up_to: RoutingUse,
                                  checks: Vec<(QualCheck, TriState)>, record: GateRecordRef }
pub enum QualCheck { Reachability, TurnAndOneWay, FerryBridgeClosure, TimeDependent, TailError, TopKRecall,
                     RankingStability }
pub struct HandoffTerm { border: Option<BorderCrossingRef>, permit_lead: Interval<Duration>,
                         latency: Interval<Duration>, jurisdiction: JurisdictionId }   // never network distance
pub struct DriveTime { from: OriginId, to: SiteId, minutes: Qty<Minute>, lane: RoutingLane,
                       qualified: RoutingUse, handoff: Option<HandoffTerm> }           // a Claim value
pub struct CatchmentDef { hash: Digest32, rule: CatchRule, origins: OriginSetRef, lane: RoutingLane,
                          segments: Vec<SegmentId> }
pub enum CatchRule { Voronoi, Isochrone { minutes: u16 }, Huff { beta: FamilyMemberRef },
                     NestedLogit { spec: SpecRef } }
pub struct MarketDef { hash: Digest32, name: String, members: Vec<SiteId>, basis: SourceRef, as_of: Date }
pub struct GapsCell { jurisdiction: JurisdictionId, attr: AttrKey, known: u32, estimated: u32, unknown: u32,
                      conflicted: u32, not_observable: u32, by_access: BTreeMap<AccessState, u32>,
                      decision_linked: u32 /* non-known cells some card or DECIDE record reads */,
                      vintage: VintageRef }   // FMT-ATLAS-2 row
pub enum AccessState { BulkDownload, PublicIndividualDocument, PublicOnRequest, OperatorControlled, Licensed,
                       RestrictedPartner, NotCollected, UnknownAvailability, Forbidden { policy: PolicyRef } }
// Forbidden ↔ §32's ExclusionGround::PolicyForbidden; an unheld Licensed ↔ ExclusionGround::LicenceRequired
pub enum ClaimLayer { Observed, Scenario { overlay: ScenarioId } }   // acquisition is an action, never a value
pub struct ScenarioOverlay { id: ScenarioId, assumptions: Vec<(SubjectAttr, ClaimRef /* Assumed |
                             Transferred */)>, purpose: PurposeId, author: Principal }  // never edits AttrMap
// ScenarioId is an S0 newtype in fdcare-core::ids (§30.5); this section says what it denotes and who mints it
pub struct AcquisitionOpportunity {                         // FMT-ATLAS-4; a proposal, never a sent request
    id: AcquisitionId, target: SubjectAttr /* (SupportUnit, AttrKey) */, access: AccessState,
    action: AcquisitionKind, cost: Interval<Money>, lead_time: Interval<Duration>,
    observation: ObservationModelRef /* expected error model of what would come back */,
    rights: LabelRef /* §7.4 Label with §32's SourceRights */, decisions: Vec<DecisionLink>,
    value: Option<ClaimRef /* ADR-GYM-20's EVSI or regret reduction; Derived in Sim */> }
pub enum AcquisitionKind { RecordsRequest, OperatorLogRequest, RegistryPull, TenantUpload, CommissionSurvey,
                           CredentialRosterCheck, InstrumentSensor, LicenceDataset, RoutingValidation }
pub enum DecisionLink { Card(DecisionCardId), Decide(DecideId), Gate(GateId) }
```

- **FMT-ATLAS-1** (node record): `SiteNode` plus its attribute Claims, keyed by `SiteId`, stable across vintages; a
  vintage change appends, never rewrites. Frozen before M2 because §14, §18 and §23 key on it.
- **FMT-ATLAS-2** (gaps census): one `GapsCell` per state or province × attribute × vintage, regenerated on every
  refresh and published with the artifact; it carries access-state counts and how many non-known cells a
  decision reads (R3-R06).
- **FMT-ATLAS-3** (identity and relation record): `SameAs` and `RelationClaim` events with their
  `ExternalIdentifier` basis and validity; append-only, un-merge appends. Frozen before M2 with FMT-ATLAS-1.
- **FMT-ATLAS-4** (acquisition catalog row): one `AcquisitionOpportunity`; regenerated on refresh, with the
  decision links it was ranked against. Frozen at M2.
- **Entity resolution (ADR-ATLAS-06).** Two typed cascades, never one. *Site identity*: a state establishment or
  crematory licence scoped to its jurisdiction, licence class and subject kind → EPA FRS facility id → GNIS/NSD
  identifiers (E378) → fuzzy name + address with a match score. *Legal entity*: EIN/BN → state corporation
  registry ids (NY DOS cemetery corporations, E343) → fuzzy legal name. A licence naming a licensee and a premises
  yields `OperatesAt` and `PermitAppliesTo`, never a site merge by itself. Every match is a `SameAs` or
  `RelationClaim`; merges are recorded events and can be reversed; agents only propose. NY DOS lineage supplies
  real merge and succession events for testing (E343). §32.3 runs the ingest side of both cascades and cites
  these types.
- **Acquisition catalog (ADR-ATLAS-08; R3 suite B, a rights-aware decision information market).** Typical
  entries: request an operator's capacity or retort logs; request a Texas care-fund annual statement
  (`PublicOnRequest`, D04's statement for §20); commission a credential roster check (§22); instrument a cooler
  (§21); licence a permitted operational dataset; validate a routing bottleneck (ADR-ATLAS-07). Each names
  request scope, fees if any, delivery delay, redaction and reuse rights; resolved evidence updates the observed
  layer through §32's review-then-import (`ImportReview`, FMT-IMPORT-1), whose `SourceManifest.acquisition` and
  `ImportReview.acquisition` carry the opportunity's `AcquisitionId`, and the dependent cards recompute their
  regret. The catalog also reads §26's discrepancy observatory (R3 suite E) for domain-shift, instrument-health
  and missingness signals that make an attribute worth re-observing.
- **Origins.** US 2020 block-group centres of population (T0) and Canadian dissemination-area representative points
  [U], about 300k origins in all (X-B2-1, `b2_fermi.py`; counts [U], OPEN-ATLAS-4).
- **Markets.** CBSA principal cities for the US and CMAs/CAs for Canada (ADJ-12); site × market edges are stored for
  both. A Canadian CD or CSD → CMA edge exists only under a pinned StatCan delineation vintage; until one is pinned,
  Canadian demand stays at census-division support and no CD → CMA edge is built (OPEN-SUP-1, §9; a cross-support
  operation refuses 102). A "major cemetery" filter is a registered rule with an acreage or activity threshold
  (OPEN-ATLAS-1); an unregistered "major" filter refuses (707).

**Stored edges and memory** (DERIVATION, `b2_fermi.py`; X7 §3.4 corrections):

| Edge set | Pairs | Storage | Note |
|---|---|---|---|
| K = 25 nearest per origin per site type (4 types) | 30.0 M | 0.224 GiB a lane | §29.5's implicit layout |
| ≤ 60-minute isochrone, active-class sites | 630.9 M | 0.8–4.7 GiB | X7 recount; B2 omitted these from routing time |
| Site × CBSA/CMA principal city | 196.6 M (US CBSAs only) | 0.73 GiB | recompute with CMAs (OPEN-ATLAS-4) |
| Dense origin × site matrix | 63.1 B | 235 GiB f32 | **refused**; never built |

The K = 25 row's storage is §29.5's layout table (R3-S13): an implicit dense index with fixed K stores a `u32` site
index and `u32` seconds, 8 B a pair, so 30.0 M pairs take 0.224 GiB a lane and 0.447 GiB for both lanes, with a
3.58 MiB validity bitmap a lane; the explicit layout (`u64` origin, `u64` `SiteId`, `u32` seconds, `u8` validity,
padded to 24 B) would take 0.671 / 1.341 GiB (DERIVATION, `python3 -I`: 3.0 × 10⁷ × 8 ÷ 2³⁰ = 0.2235). Each
64-bit `SiteId` is stored once in a site table, and lane and vintage metadata are per file. The full on-disk layout
and working-set accounting belong to §29.5's storage boundary, and keeping both lanes can double parts of every
other row above.
Total routed pairs are 857.6 M, 3.34× B2's routing count. Routing time at 10⁵–10⁶ routes/s and OSRM contraction
memory against FrankenSim's 16 GiB-class host cap are [U]. Builds use buffered regional extracts: a state or province
plus a buffer no shorter than the longest 60-minute reach at the speed table's top speed (default 150 km [U]), so
cross-border catchments (Kansas City MO/KS, DC/MD/VA, NYC/NJ/CT, Detroit–Windsor, Ottawa–Gatineau) are not
truncated; extracts still bound build memory (X4 §4; OPEN-ATLAS-8).
The ≤ 512 MiB memory budget applies to the M0–M1 wedge and skeleton only (ADJ X2); the M2+ atlas is budgeted
separately and stated in the gate record.

**Canada.** Ontario cemeteries enter as BAO counts plus CanVec features, because the register is search-only (E350).
BC, Québec, Alberta and Manitoba registers are lookup-only or OPEN (E351). The Canadian graph is thinner by design,
and the gaps census says so per province.

### 13.5 Invariants and guards

- **INV-ATLAS-1 (G-RENDER).** An attribute in any state other than `known` or `estimated` (§7: `unknown`,
  `conflicted`, `stale`, `not_observable`, `redacted`, `indeterminate`, `not_applicable`) renders the state, never
  a number, in every surface (CLI, MCP, export, brief); `estimated` renders only as an interval. Fuzzed over 10,000
  random renders per release. (B2 INV-DC-RENDER.)
- **INV-ATLAS-2.** Every node carries identity keys, `source_vintage` and lane. A node with no lane does not load.
- **INV-ATLAS-3.** Two nodes become one only through a recorded `SameAs` event of their own kind (`Site` for
  `SiteId`s, `LegalEntity` for `OperatorId`s) with its evidence; nothing merges silently, a relation never merges,
  and an un-merge appends.
- **INV-ATLAS-4.** No core artifact contains an OSM-derived value or an `osm_id`. ODbL joins use opaque ids only;
  a lane-specific id used as a join key refuses 254 (§32, exit 7). (B2 INV-DC-LANE, corrected by X7 §3.5.)
- **INV-ATLAS-5.** Every drive-time value names its lane and vintage; an aggregate over mixed lanes refuses (703).
- **INV-ATLAS-6.** `OperatingStatus` is a category and is never mapped to a probability (E016).
- **INV-ATLAS-7.** Remaining inventory renders `unknown` unless the node is archetype-classed by evidence, and then
  only as an interval with a reference-class term (density spread 3×, E373). Mausoleum and columbarium capacity is
  always `not_observable` from free data; its access state says how it could be learned (operator records).
- **INV-ATLAS-8.** County control totals (CBP/QCEW against graph counts) are reconciled on every refresh; residuals
  are published, never absorbed. CBP counts are establishments by primary activity, never sites by capability
  (R3-R02).
- **INV-ATLAS-9 (subject typing).** An identifier whose subject is a legal entity never alone establishes
  `SameAs::Site` (708); a licence match is deterministic only within its jurisdiction, class and subject kind; an
  operator change never changes a `SiteId`; identifiers carry validity intervals, so a reused or reissued value
  never collapses time-separated subjects (R3-S04).
- **INV-ATLAS-10 (routing use).** Every drive time carries the use its artifact is qualified for; a consumer that
  needs a higher use refuses 709; border, permit and handoff terms are separate from network minutes (R3-S14).
- **INV-ATLAS-11 (layers).** Observed, scenario and acquisition layers never mix: a scenario value lives only in its
  overlay and renders beside the factual state; an acquisition opportunity is an action, never a value; every
  non-`known` attribute carries an `AccessState`; a `Forbidden` source is never fetched (257) (R3-R06).

### 13.6 Refusals (block 700–719; exit 3)

Sub-family ATLAS (700–719) exits 3, a domain refusal: one exit per declared sub-family (family rule per §11.4;
ADJ-14, ADR-GUARD-02). Recovery (ADR-GUARD-05): 704 and 709 are `CapabilityUnavailable` (no lane covers the area,
or none qualifies for the use; revising the request cannot help).

| Code | Name | `fix_cmd` / `fix_hint` |
|---|---|---|
| 700 | `UnknownAttributeNoNumber` (KILL-ATLAS-1; render or query stage) | `fdcare atlas gaps --attr <a>` |
| 701 | `SilentMerge` (merge without a `SameAs` event) | `fdcare atlas sameas propose <a> <b> --evidence <ref>` |
| 703 | `MixedRoutingLanes` | `fdcare atlas catchment show <def> --lane O` |
| 704 | `RoutingLaneOutOfCoverage` (lane T for a Canadian origin) | `fdcare atlas catchment show <def> --lane O` |
| 705 | `CatchmentDefMismatch` (figures across def hashes) | `fdcare atlas catchment diff <a> <b>` |
| 706 | `ArchetypeTransferUnclassed` (interval for an unclassed node) | `fdcare atlas node show <site>` |
| 707 | `UnregisteredSiteFilter` (e.g. "major cemetery" without a registered rule) | `fdcare atlas rules list` |
| 708 | `OrgIdentifierSiteMerge` (site merge on an entity id alone) | `fdcare atlas relation show <site>` |
| 709 | `RoutingUseUnqualified` (drive time above its qualified use) | `fdcare atlas lane show <lane> --use <u>` |

700 refuses *rendering or querying* a number for an attribute that is not `known` (G-RENDER, INV-ATLAS-1); its
fix hint is "request evidence". The earlier stage is §32's 262 `UnobservedAttributeImputed`, which refuses an
*ingest write* that stores an imputed number as an observation; both stay, one per stage.

Licence-lane refusals (ODbL taint, T2 export, T3 source, suppression) belong to §32's 250–299 block; 702 is retired
because a non-opaque join key is §32's 254 (exit 7). An acquisition opportunity that names a T3 source is
explained and refused by §32's 257; one whose terms are not yet admitted stays unfetched under 260. 710–719 are
spare.

### 13.7 Verbs (what an agent sees)

| Verb | Kind | Milestone | Returns |
|---|---|---|---|
| `fdcare atlas node show <site> [--as-of T]` | read | M0 | attribute Claims with state, lane, vintage |
| `fdcare atlas search --kind K --near <origin> [--within-min N --lane L]` | read | M0; flags M2 | ranked nodes |
| `fdcare atlas gaps [--state S] [--attr A] [--access K]` | read | M0 | FMT-ATLAS-2 rows; the ignorance map |
| `fdcare atlas reconcile --county <fips>` | read | M1 | control totals, graph counts, residuals |
| `fdcare atlas sameas show <site>` / `propose <a> <b> --evidence R` | read / prepare | M2 | identity Claims |
| `fdcare atlas relation show <id>` / `propose --kind K <a> <b> --evidence R` | read / prepare | M2 | relations |
| `fdcare atlas lane show <lane> [--use U]` | read | M2 | use qualification and its checks |
| `fdcare atlas scenario show <site> --attr A --scenario S` | read | M2 | factual state beside scenario value |
| `fdcare atlas acquire list [--attr A] [--decision <id>]` | read | M2 | opportunities with access, cost, rights |
| `fdcare atlas acquire propose <opportunity>` | prepare | M2 | a request packet for a human to send |
| `fdcare atlas catchment show <def> [--lane L]` / `diff <a> <b>` | read | M2 | members, deaths, def hash |
| `fdcare atlas market show <def>` | read | M2 | members, basis, date; never an HHI conclusion |
| `fdcare atlas rules list` | read | M0 | registered filters (e.g. "major cemetery") |

Every response carries `knowledge_state`, `access_state`, `layer`, `evidence_class`, `lane`, `source_vintage`
and, for drive times, `lane`, `qualified_use` and `def_hash`. `next_actions` on an unknown attribute names the
acquisition opportunities that would change it (a records request, an operator log, a registry pull, a tenant
upload), with access state, cost, lead time and rights, ranked by decision value where a card depends on it,
never an estimate. **May:** read, explain, propose `SameAs` matches and relations with evidence, register filters
as proposals, run labelled scenario overlays, propose acquisitions. **May not:** write any attribute value, merge
nodes, publish an export, send a request, pay a fee, accept a licence or fetch a forbidden or unadmitted source;
a scenario never writes an attribute; the envelope's `inventory_saleability_claim` stays false (§S12).

### 13.8 Gates, decide records and kills

- **GATE-ATLAS-00 (M0, blocks machinery).** The tabular skeleton loads from manifests with lanes; 0 naked numbers on
  non-known attributes in 10,000 deterministic random renders; INV-ATLAS-4 lint passes on every core artifact; the
  gaps census regenerates from the skeleton; every non-known attribute carries an `AccessState` taken from the source
  catalog, and a planted scenario value never reaches a factual render (INV-ATLAS-11). Deterministic, so pass/fail is
  exact.
- **GATE-ATLAS-01 (M3, selects the resolution route via KILL-ATLAS-2; run 2).** Entity-resolution audit of 60
  hand-labelled matches per state in CT, CO and NY; pass iff ≥ 57/60 correct in each. Per state, P(pass) = 0.997 /
  0.894 / 0.647 / 0.137 at true precision 0.99 / 0.97 / 0.95 / 0.90 (`b2_mix_and_gates.py`, binomial tail; X-B2-7);
  all three states pass with probability 0.991 / 0.715 / 0.271 / 0.003 (the cube, states independent; DERIVATION,
  `python3 -I` exact Binomial(60, p) tail). The same protocol runs twice: GATE-TWIN-01 (M2, §32.9) on the registry
  graph that gates routing in the ingest closure, and this gate on the full graph. **Pass/fail reads the 60
  `SameAs::Site` labels per state only**, the records that merge nodes. `SameAs::LegalEntity` and `OperatesAt` each
  get their own 60-label sample per state (180 labels a state, 540 a run); each type's precision is published with
  its exact binomial interval, and a type below 57/60 in any state keeps its fuzzy matches as unmerged Assertions
  (selection, never failure; R3-S04). **Attempts.** The matcher and its thresholds are frozen and hashed before
  labels are drawn; a failed attempt may be retried once at M3 on a fresh, disjoint label draw against a newly
  frozen matcher, never on the labels already seen. Two failed attempts fire KILL-ATLAS-2; passing on either of two
  has probability 1 − (1 − P_joint)² = 1.000 / 0.919 / 0.469 / 0.005 at p = 0.99 / 0.97 / 0.95 / 0.90
  (DERIVATION, `python3 -I`). Plus: gaps census published, control-total residuals published per county, both
  lanes' coverage stated, memory stated per world, and a cross-border check (Kansas City MO/KS, DC/MD/VA,
  NYC/NJ/CT; Detroit–Windsor on lane O) finds 0 truncated ≤ 60-minute routes against an unclipped reference build.
- **GATE-ATLAS-02 (M2, disables the entity-resolution merge path until it passes; R3-S04).** Deterministic fixtures:
  (a) one legal entity with one EIN and five establishment licences at five premises gives 5 `SiteId`s, 1
  `OperatorId`, 5 `OperatesAt` and 0 site merges; (b) one premises holding a funeral-establishment and a crematory
  licence gives 1 `SiteId` of kind `Combination` with 2 `PermitAppliesTo`; (c) an ownership transfer on date D keeps
  the `SiteId`, closes the old `OperatesAt` at D and opens the new one, with `SuccessorTo` only if the entities
  merged; (d) a licence number reissued to other premises in a later interval gives two subjects; (e) 100 planted site
  merges whose only basis is an EIN or BN all refuse 708. Pass/fail is exact.
- **GATE-ATLAS-03 (M2, capability admission; selects each routing artifact's qualified use; never an exit gate;
  R3-S14).** Each lane × region × vintage artifact runs the `QualCheck` battery and records the highest use it
  qualifies for. `OperationalDispatch` needs 0 unreachable pairs in a 10,000-pair sample against an unclipped
  reference, turn and one-way data present, a closure overlay applied, and tail error within OPEN-ATLAS-10's
  thresholds; `StrategicCatchment` needs DECIDE-ATLAS-01's tail, recall and ranking readings. A failed check lowers
  the use; it blocks nothing else.
- **DECIDE-ATLAS-01 (M3).** Is lane T close enough to lane O for catchment shares? Measure, across 10 US metros, the
  median absolute cluster-share difference *and* the 95th-percentile drive-time difference, top-5 candidate
  recall, top-1 agreement of the decision ranking each catchment feeds, and the worst single service area (R3-S14).
  All registered thresholds hold (OPEN-ATLAS-10; the share median at ≤ 2 pp) → "lane T admissible for shipped
  shares"; otherwise "lane O only, internal". A median alone never admits. Both outcomes close M3 (ADJ-7). The same
  reading settles BET-DATA-2 (§32.9) at M3; a fail keeps `AssetbaseOdbl` for catchments (B2 BET-B2-5).
- **GATE-DEMO-11 (M2, end-to-end acceptance; disables the acquisition catalog until it passes: an unknown fact with a
  valuable measurement; R3-R06, R3-M25).** A Sim hub H chooses between trading overflow to partner crematory P (A) and
  adding a second retort (B). P's retort capacity is `unknown`, access `OperatorControlled`. Two worlds fit the same
  public facts: in W1 P has spare capacity and A costs $52k a year; in W2 P is near full and A costs $140k through
  distant overflow; B costs $95k in both (ASSUMED toy, cost per year). At prior 0.5, E[A] = 96 against E[B] = 95, so B
  wins by $1k; EVPI = 95 − 73.5 = $21.5k a year. The opportunity "request P's operating log" (cost $3k, 3 weeks,
  observation model 90% accurate) has posteriors 0.9 / 0.1 and EVSI = 95 − 77.9 = $17.1k a year (DERIVATION, `python3
  -I`). Pass iff: (a) P's capacity renders `unknown` before, during and after the scenario runs (0 numbers in 10,000
  renders; a query refuses 700); (b) the overlay yields both decisions labelled `Scenario`; (c) the log request ranks
  first with its EVSI, cost and rights, beside a T3 alternative that is explained and refused 257; (d) once the log
  arrives through §32's review-then-import (`ImportReview`, FMT-IMPORT-1; 270 without it; GATE-DATA-04) and a human
  admits it, the attribute is `estimated` with provenance and the observation model's 10% error (posterior 0.9 /
  0.1; `known` only for an exact observation model) and, over 1,000 sealed draws, mean regret falls from 21.5 to
  4.4 ($k a year) within Monte Carlo error: 5.7 ($k a year of EVSI per one-time $k of acquisition cost); (e) a
  variant where the log cannot change the choice reports EVSI 0 and ranks nothing. §35 registers it; §26 supplies
  the world generator and EVSI (R3-M25).
- **KILL-ATLAS-1 (standing refusal, not a gate).** No request, the owner's included, turns an `unknown` attribute into
  a printed number without new evidence. The owner may ratify a different *rendering* (a map colour per knowledge
  state), never imputation. A labelled `ScenarioOverlay` may vary the attribute beside its factual state for
  analysis (ADR-ATLAS-08); that is a scenario, not imputation, and the factual render stays the state. Fallback:
  none needed; refusal 700 is the behaviour.
- **KILL-ATLAS-2 (M3).** If GATE-ATLAS-01 fails both frozen-matcher attempts (on disjoint label draws), entity
  resolution drops to the deterministic cascade only;
  fuzzy matches stay unmerged Assertions and the gaps census reports them as `conflicted`.

### 13.9 OPEN

| ID | Item | Owner · due | Fail-closed default |
|---|---|---|---|
| OPEN-ATLAS-1 | "Major cemetery" threshold (acreage or activity) | owner · M2 | No "major" filter |
| OPEN-ATLAS-2 | ODbL status of cached OSRM matrices (E354) | data lead · M2 | Lane O outputs stay in the ODbL store |
| OPEN-ATLAS-4 | Counts of BGs, DAs, CBSAs, CMAs, counties [U] | data lead · M0 | Recompute at ingest |
| OPEN-ATLAS-7 | US crematory count (C017) | data lead · M2 | Crematory status `Unknown` unless evidenced |
| OPEN-ATLAS-8 | OSRM build memory and time, buffered US/CA extracts [U] | runtime lead · M2 | Buffered extracts |
| OPEN-ATLAS-10 | Routing qualification thresholds (tail, top-K, ranking) | owner · M2 | No lane dispatch-qualified |
| OPEN-ATLAS-11 | Cost and lead-time priors per access state [U] | data lead · M2 | Wide intervals; humans send |

Held in §32: the Canadian lane-T road source is OPEN-DATA-4 (no lane T in Canada); the active-cemetery denominator
is OPEN-DATA-8 and the unswept state board registries OPEN-DATA-5 (both M2; `Unknown` unless evidenced); the THC
licence is OPEN-DATA-3 (T1 internal; geometry export refused). Held in §9 with §13 as owner: Canadian demand origins
and the CMA delineation vintage are OPEN-SUP-1 (M2; census-division support, no CD → CMA edge).

### 13.10 What it does not claim

- No site is asserted to be operating, solvent, licensed, compliant or for sale; status is a category with a source.
- No remaining inventory, case volume or trust balance is asserted for any named site without evidence.
- No catchment or market definition is a competition-law conclusion.
- Drive times are lane-and-vintage model outputs, not travel guarantees; a use qualification states fitness for a
  decision use, not a dispatch guarantee.
- The Canadian graph is not comparable in completeness to the US graph, and the gaps census says so.
- A relation (`OperatesAt`, `SuccessorTo`) is not a legal opinion on ownership or control.
- A scenario overlay is not a fact, and an acquisition opportunity is a proposal: no agent sends a request, pays
  a fee or accepts a licence.

## 14. Demand: population, mortality, nowcast, disposition mix and share

Demand is the one exogenous stream every other subsystem consumes: deaths by place, time and basis, how families
choose a disposition, and which operator they choose. It is built as a **coarse national field at county/census-
division support plus focal event worlds spawned from it** (H-B2-E, SURVIVE amended). The field is calibrated where
public data exist. Focal worlds (FS-1 and its family) are where cases, removals and coolers happen. Forecast skill
is scored honestly and is a realism check; forecast *value* is measured only through decisions, by varying one
input per arm (the forecast information, or in the comparator arm the decision policy) while the scenario draws,
action set and resources stay fixed (DECIDE-DEMAND-03; R3-R03). Calibration targets name their entity and denominator,
and deliberately stressed worlds are labelled, never deleted (ADR-DEMAND-09, ADR-DEMAND-10; R3-R02).

### 14.1 What it owns and decisions served

**Owns.** Population projections (county/CD × single or five-year age × sex × year); mortality forecasts by basis
(residence, occurrence); the provisional-data nowcast and its vintage snapshots; disposition mix by channel; share of
catchment deaths by operator with an outside option; the demand cube; `spawn`, which turns field + footprint + truth
family + seed into a focal world's arrival streams; the measurement model from deaths to service episodes,
establishments, legal entities and equipment (ADR-DEMAND-09); the labelled world families, ordinary and stressed,
including cross-border, donation, unclaimed-remains and disaster journeys (ADR-DEMAND-10); the decision-value
assay of forecasts (ADR-DEMAND-11); the real-world forecast registration lane.

**Decisions served.** Cooler, retort, crew and fleet capacity (§16); preneed maturity timing (§19); cemetery
inventory run-out (§18); acquisition and de novo context (§23); the realism of every gym world (§26); whether a
forecast changes an action enough to be worth operating (DECIDE-DEMAND-03).

**Base facts.**

- US deaths: 2024 final 3,072,666; 2025 provisional 3,094,593 (records as of 2026-05-10) (E320).
- Canada deaths: 2024 326,779 (13-10-0708, released 2026-01-13) (E326).
- US cremation: CANA 57.2% (2021) → 62.8% (2025), 1.40 pp/yr; Canada 74.0% → 77.4%; CANA's 2030 projections
  69.1% / 81.1%, with growth "decelerating" (E238).
- Final-data lag about 11–13 months (E377). Provisional completeness: under 25% in the first weeks historically,
  at least 94% within 8 weeks recently; NCHS reweights with completeness models (E380).
- Current CDC WONDER provisional-mortality help: a rate is flagged unreliable by a relative 95% confidence-interval
  width criterion; the fewer-than-20-deaths rule applied before the February 2026 release of 2024 final data; and
  provisional counts may increase or decrease on revision (R3-R04; App. L,
  https://wonder.cdc.gov/wonder/help/mcd-provisional.html; data-use terms https://wonder.cdc.gov/datause.html).
  E321 and C032 record the earlier rule. The threshold is read per source edition (OPEN-DEMAND-6).
- Benchmarks measure different entities: CBP counts establishments by primary activity with employment size
  classes; Texas crematory throughput counts a service stage; neither identifies funeral-home case-volume
  dispersion. One death can yield a funeral-home case, a trade cremation and a cemetery service: three linked
  episodes, one decedent (R3-R02; App. L).
- Small-area noise (Poisson CV = 1/√μ, E381): 200 deaths/yr → annual CV 7.1%, weekly mean 3.83, weekly CV 51%;
  1,000 → 3.2% and 23%; 5,000 → 1.4% and 10%.
- Forecast humility: only about two-thirds of 27 complete COVID-19 Forecast Hub models beat a naive baseline, and
  20-week error was 3–5× 1-week error (E382).
- Seasonality: SCI Q1-25 ÷ Q3-25 comparable core = 1.172 (E210).
- Exogenous volume moves results at first order: SCI's 2026 YTD core volume −3.13% is worth about $33–47M,
  2.4–3.5% of EBITDA, more than any single lever's central value (C055 VERIFIED; C024 PARTIALLY_SUPPORTED).

**Wedge scale** (DERIVATION, X4 §2.3; national ≈ 202 cases per location, E374): an 8-home world at 202.4
cases/home-yr carries 1,619 cases/yr ≈ 31.1/week. A 4-week window has mean 124.2 and SD 11.1; a +20% winter adds
24.8 cases, 2.2 SD. Forecast error of e = 0.03 / 0.05 / 0.10 is 2.7 / 7.2 / 23.7% of weekly variance, so a 5% skill
gain cuts weekly SD by only 0.13 / 0.35 / 1.16% (`python3 -I`, 365/7 weeks a year). Seasonality, not forecast
skill, sizes the wedge's coolers. The variance share bounds what skill does to mean-squared error; it does not
bound what skill does to a decision near a threshold, where congestion, fixed costs, tails and recourse are
nonlinear. KA-DC-50 (§14.8) shows a 13% lower squared error that flips a surge decision and an 89% lower one that
flips none, so forecast value is read only from DECIDE-DEMAND-03.

### 14.2 Verdicts on method

| Candidate | Verdict | Role | Anchors |
|---|---|---|---|
| Aggregate stock-flow at county/market only | DOWNGRADE | It *is* the national field layer | H-B2-C `bb-mra` |
| National field + spawned focal event worlds | **ADOPTED** (amended) | Architecture; truth/belief split | H-B2-E |
| Forecast registration as the gym | KILL as gym | Survives as the real-world lane | H-B3-D `bb-qmq` |
| ML demand lift as a value claim | DOWNGRADE | A DECIDE record; realism at wedge scale | ADJ-7, ADJ-8 |
| Block-group demand cube | **KILL** | 816 GiB; BG projected from static shares | X-B2-1 |
| Single calibrated Huff β | DOWNGRADE | β and outside option family-stacked | X7 §3.2 |
| Weekly StatCan lane | **KILL** as weekly | Monthly-batch lane with a `Stale` state | X4 §1; ADJ-8 |
| Variance share as forecast value | **KILL** as a value test | Decision-value assay (DECIDE-DEMAND-03) | R3-R03 |
| MinT applied to count draws | **KILL** for draws | Coherent nonnegative intensities and draws | R3-R05 |
| Monotone chain-ladder development | DOWNGRADE | Signed, revision-aware nowcast (ADR-DEMAND-04) | R3-R04 |
| National-average band as the admissible world | **KILL** | Denominated benchmarks; labelled stress | R3-R02 |

### 14.3 Decisions

- **ADR-DEMAND-01 Support and basis.** The field's support is county (US) or census division (Canada) × age × sex
  × month. Every count carries `Basis::{Residence, Occurrence}`; the two never sum (R8:109; INV-DEMAND-1). Block-
  group demand is a projection from static age shares at render time, never a stored cube. Why: 39.2 M cells per draw
  at county support is 9.34 GiB at W = 64 draws (f32); BG support would be 219 B cell-draws (3.42 B cells × 64),
  816 GiB, 87× (`b2_fermi.py`).
- **ADR-DEMAND-02 Population.** US: in-house cohort-component projection from Census PEP Vintage 2025 county
  characteristics, constrained to the 2023 national projections, because there are no official US county
  projections (E325; C018 PARTIALLY_SUPPORTED). Canada: StatCan 17-10-0162 official CD projections (2025–2050) enter
  as a `Transferred` prior (E326). Each PEP vintage revises back to 2020, so every projection records its vintage
  (E378). 65+ net migration is the weakest component (R8:73) and carries its own UU term.
- **ADR-DEMAND-03 Mortality.** A hierarchical small-area Poisson/negative-binomial model (E382) with Li–Lee
  coherence of rates across areas (R8:89); shocks (pandemic, heat, opioid waves) are L4 UU, not
  fitted (R8:116); historical fitting applies a registered, versioned shock mask that excludes or down-weights
  the 2020–2022 COVID waves, its window checked on 2023–2025 holdouts. Mandatory baselines: BL-D0 seasonal naive,
  BL-D1 life table × population, BL-D2 NB-GLM (R8:128–131), and BL-D-RW persistence (X4). A model that loses to
  BL-D0 or BL-D-RW ships the better of the two. **Counts are coherent by construction (R3-R05).** The model fits
  positive latent intensities at the leaf (county or CD × age × sex × month, one basis); a parent's intensity is
  the exact sum of its children's; every draw samples leaf counts (Poisson or NB) and forms each parent as the exact
  sum of its sampled children, so no second reconciliation step touches a count, no draw is rounded or clipped on
  its own, and intervals come from the coherent draws. Each draw states its hierarchy (county → state → nation;
  CD → province → nation), basis, population-exposure vintage and dependence law (the Li–Lee common factor plus
  area deviations); mixing exposure vintages refuses 726. Where a published aggregate's *point* forecast must be
  reconciled with its parts, nonnegative reconciliation is used (Wickramasuriya, Turlach and Hyndman; R3-R05;
  App. L, https://robjhyndman.com/publications/nnmint/), never plain MinT, which on base forecasts (1, 10, 0) for
  (total, child 1, child 2) returns the coherent but negative (4, 7, −3) (KA-DC-51). Evaluation adds proper
  predictive scores on counts and count-domain validity to marginal mean accuracy. Why: linear coherence does not
  preserve nonnegativity, and clipping or independent rounding then breaks coherence.
- **ADR-DEMAND-04 Data clocks (ADJ-8).** US: WONDER Provisional county × month via a scheduled, operator-exported
  TSV, because the WONDER API is national-only (E321) and WONDER keeps no vintages (E322). The importer snapshots each
  export as a vintage from M0 week 1 (TARGET); each snapshot keeps the interpretation in force at its edition
  (suppression support, reliability rule, population vintage). The nowcast is revision-aware (R3-R04): between
  consecutive vintages a cell moves by additions minus removals, C(j+1) = C(j) + N⁺ − N⁻, with N⁺ ≥ 0 late reports
  and N⁻ ≤ C(j) signed corrections, recodes and withdrawals, each fitted per lag on owned vintage pairs. A count
  that goes 12 → 11 is one removal, never a development factor below 1 applied to later cells and never a negative
  incidence. Chain-ladder (App. D.13) remains the baseline for the additions component. A missed snapshot degrades
  the triangle; it does not destroy it. Canada: 13-10-0768 is a monthly-batch lane with an explicit
  `Stale` state (on 2026-11-28: releaseTime 2026-07-09T08:30, cubeEndDate 2026-05-02; X4 §1); revisions are recovered
  from 13-10-0783. NCHS VSRR is history only: archived 2026-11-18, weekly files frozen 2023-09-27 (E323).
- **ADR-DEMAND-05 Suppression and reliability (R3-R04).** A suppressed WONDER sub-national cell is stored as the
  program's conservative `Suppressed{lo: 0, hi: 9}` (§9.4; OPEN-DATA-1), with the source's own suppression support
  recorded beside it by §32's source-edition adapter; the program interval is never called the source's original count
  support, and it is never published. A released zero is `Observed(0)`, distinct from a suppressed cell. No suppressed
  cell is backfilled: state-minus-county differencing narrows a protected cell and is reconstruction (G-SUPP, §9.3),
  so no demand output computes it, Derived or otherwise. An unsuppressed coarser total (a state, a wider age band)
  stays usable at its own support and is never differenced against its parts. Protection is a property of derivation
  and release, not rendering: a demand output carries its inputs' protected-cell set across vintages and leaves only
  through §32's frozen release view, so two harmless-looking complements cannot recover a protected cell. Reliability
  is per source edition: the rule in force (a relative 95% CI-width criterion now; fewer than 20 deaths before the
  February 2026 release) is stored with each rate, for each measure the source distinguishes (all-age, infant). The
  program keeps fewer than 20 deaths as a named, conservative publication policy (INV-DEMAND-2), never attributed to
  the source. Every output is a model estimate. Publication guards are §32's (250–299).
- **ADR-DEMAND-06 Disposition mix.** A nested choice: burial / ceremonial cremation / direct cremation / AH / NOR /
  donation, with diffusion c(t) = Σₐ w(a, t)·π(cohort, religion, region) (R8:174) and a family-stacked ceiling
  {0.80, 0.88, 0.95} (R8:41). Channel split: at-need vs matured preneed; for a matured contract the elected
  disposition comes from the contract register (§19), not the mix model. AH and NOR are offered only where the
  jurisdiction's law pack lists them (§16.8). State-level mix is `ModelledUncalibrated` (E358, E375). Baselines BL-M0
  carry-forward and BL-M1 state logistic (R8:204).
- **ADR-DEMAND-07 Share.** Huff (β a family axis) → nested logit with heritage state dependence (R8:235), where
  heritage is a population-level stock with decay (R8:261), and an outside option with constant utility A₀ (X7).
  Shares are computed per `CatchmentDef` (§13.3) and per segment sub-market. β and A₀ stay family-stacked at
  cluster support; the earlier 2.1% cluster-robustness figure is withdrawn (X7). Baselines BL-S0 Voronoi and BL-S1
  Huff (R8:267).
- **ADR-DEMAND-08 Spawn and crate home.** `spawn(field_digest, flagship, footprint, truth_family, seed) →
  (WorldTruth, OperatorRecords₀)` runs in `fdcare-world::demand` (a module until M2, when `fdcare-demand` becomes a
  crate by ADR; ADJ-13). Truth goes to the sealer (INV-P1); the policy sees only `OperatorRecords₀` and the public
  field. Arrivals are λ(t) × share × occurrence mix; place of death from WONDER (E321), with residence-to-
  occurrence flows (suburban decedents dying in central-city hospitals) carried by a versioned
  `ResidenceToOccurrenceMap` labelled `ModelledUncalibrated`; ME/coroner cases from StatCan 13-10-0386/0387 (E327)
  and a Transferred US prior [U]; indigent and unclaimed cases are a planted stream (PX-DC-11, E395) and, from M2,
  the unclaimed journey family of ADR-DEMAND-10. A trade cremation spawns a second linked episode at the trade
  provider for the same decedent, never a second death.
- **ADR-DEMAND-09 Measurement model from deaths to capacity (R3-R02).** Spawn calibrates a joint distribution, not
  marginals. Deaths → service episodes (a funeral-home case, a trade cremation, a cemetery service and a transfer
  are linked episodes of one decedent; §15.4's `CaseRecord` is one episode) → sites (§13's `SiteId`, one per
  premises, with capabilities) → legal entities and brands (`OperatorId`, `OperatesAt`) → equipment (retorts,
  vessels, coolers, vehicles). The joint covers volume, service mix, footprint, ownership, throughput, staffing
  and outsourcing, family-stacked wherever a link is unknown (OPEN-DEMAND-7). Every external benchmark is a
  `BenchmarkSpec` naming its denominator, coverage, date and selection mechanism; one without them refuses 729.
  CBP size classes inform staffing through a declared employment → volume link with its own UU, never case-volume
  dispersion directly; TX crematory volumes inform crematory-stage throughput, where a trade cremation counts once
  at the crematory and never as funeral-home volume. Why: a simulator can reproduce every marginal total while
  assigning work to the wrong capacity, and queue, consolidation and investment effects live in that assignment.
- **ADR-DEMAND-10 Ordinary and stressed world families; journeys (R3-R02, R3-D28).** Every spawned world carries a
  `WorldSupport`. `Ordinary` worlds face posterior-predictive checks against denominated benchmarks
  (GATE-SPAWN-01). `Stressed { kind }` worlds (high-volume, low-volume, rural, specialized, public, cross-border,
  donation, unclaimed, disaster) lie deliberately outside the ordinary envelope; they are labelled, never deleted,
  and never scored as ordinary (741). Journey families enter at M2: **cross-border** (US ↔ Canada first; release
  authority, carrier, border permit, receiving institution and final disposition are separate legs with their own
  clocks, and a leg outside the loaded packs is an explicit outside-scope handoff, never assumed law, §15.4);
  **donation** (a whole-body or anatomical donation out, with material returned months later as a linked unit of
  the same decedent); **unclaimed** (notice and search, a veteran-benefit eligibility check where applicable,
  storage and authorized final disposition, not a lower-margin arrival; Florida §497.607 is the first law row,
  awaiting verification in §24 and not generalized; R3-D28; App. L,
  https://www.flsenate.gov/Laws/Statutes/2026/497.607); **disaster** (a coordinated surge with medical-examiner,
  hospital and public-agency queues, identification uncertainty, temporary storage, fuel and power failure and
  external resources). A disaster world reports service exposure and feasible recovery even where the ordinary
  generator would exclude the episode as infeasible (§16.7, GATE-DEMO-09). Why: the decision-relevant joint tails
  lie outside a national-average band, and deleting them hides the cases resilience planning exists for.
- **ADR-DEMAND-11 Forecast value is a decision experiment (R3-R03).** Under the same CRN scenario draws (§12,
  ADR-DET-02), action set and resource budget, exactly one input changes per arm against arm (i): (i) a baseline
  forecast (BL-D0 or BL-D-RW); (ii) the proposed forecast; (iii) perfect information (the sealed arrivals; an
  upper bound); (iv) the baseline forecast under an improved decision policy (the policy, not the forecast,
  changes). The assay
  reports action changes, marginal cost, feasibility, service delay, exposure meters and tail outcomes on held-out
  simulation support, and separates the value of perfect information, of the proposed forecast and of a better
  policy from the cost of obtaining and operating the forecast. A "no value" result is scoped to the tested policy,
  action set, forecast and support. A Sim result is never a real-world dollar (INV-P3); real evidence comes only
  through §26's interference-aware trials and causal-evidence contract (R3-M13, R3-M24). Skill or calibration
  alone never earns a dollar claim, and none is ruled out in advance. Why: a forecast that barely moves total
  squared error can still find the night that crosses a cooler or staffing threshold, and a much better one can
  change no action at all (KA-DC-50).

**Disposition and channel anchors** (DERIVATION X-B2-6 unless marked):

| Quantity | Value | Basis | Anchor |
|---|---|---|---|
| SCI Q3-26 comparable cases | core 69,571 + Direct 14,067 = 83,638 | one quarter | E208 |
| SCI cremation rate | 65.0% total; 58.2% core | Q3-26 | E209 |
| SCI Direct implied cremation rate | 98.6% (98.1–99.2%) | DERIVATION | X-B2-6 |
| Matured preneed share of SCI core | 37.6% | Q3-26 | E210 |
| Sale-to-death lag | "~10 years" average | management claim | E205 |
| Carriage cremation rate | 61.0% | 2025 | R7 §2.1 |

Revenue per case depends on cremation subtype (R8:156), so mix is carried by subtype, never as a single rate.

**Share detectability** (DERIVATION, X7 §3.2; E383 form):

| Support | Deaths/yr | Share | SE per year | Time to detect a 1 pp drop |
|---|---|---|---|---|
| Cluster | 9,715 | 0.25 | 0.44 pp | 1.2 yr one-sample; ~2.4 yr two-sample |
| Single home | 800 | 0.25 | 1.53 pp | 14.6 yr |

Single-home shares in B2's Huff family have median 17.8% (max 31.0%); cluster shares swing 8.0% with 25% clusters,
25.3% inner-metro and 17.4% outer-ring; outside-option retention is 0.802–0.876 (X7). A 1% relative volume lift
needs about 19–22 years at 7,700–11,500 deaths (C056 PARTIALLY_SUPPORTED). Share is therefore a cluster-support
quantity; per-home shares render with their CV and never as calibrated values.

### 14.4 Types and interfaces (DESIGN)

```rust
// fdcare-world::demand (module through M1). std-only. Vintages are §32.4's FMT-VINTAGE-1 manifests, read from
// FMT-CROSS-1 crossings; forecasts and tape entries are fdcare-ledger's (FMT-FCST-1, FMT-TAPE-1, §10). Counts use
// §9.4's `CountCell` (fdcare-core::count, which both closures link); main never links fdcare-ingest.
pub enum Basis { Residence, Occurrence }
pub struct DemandCell { geo: GeoId /* county | CD */, age: AgeBand, sex: Sex, month: YearMonth, basis: Basis,
                        deaths: ClaimRef /* Dist or Interval with UU */ }
pub enum LaneView { Current { as_of: DcInstant },                       // projection of tape entries; not persisted
                    Stale { last_release: DcInstant, cube_end: CivilDate, since: DcInstant }, Missing }
pub struct MixModel { nest: NestSpec, ceiling: FamilyMemberRef, channel: ChannelSplit, lawful: LawPackRef }
pub struct OutsideOption { a0: FamilyMemberRef }                         // constant utility A₀, family-stacked
pub struct ShareModel { def: CatchmentDefHash, rule: ShareRule /* Huff | NestedLogit */,
                        beta: FamilyMemberRef, outside: OutsideOption, heritage: Option<HeritageStock> }
pub struct ResidenceToOccurrenceMap { field: Digest32, version: u32, flows: ClaimRef /* ModelledUncalibrated */ }
pub struct SpawnRequest { field: Digest32, flagship: SiteId, footprint: Vec<SiteId>, family: TruthFamilyId,
                          seed: SeedRef /* sealed */ }
pub struct ArrivalStream { site: SiteId, place: PlaceOfDeath, channel: Channel, jurisdiction: JurisdictionId,
                           rate: RateFnRef }   // a sealed-truth object; policies see realised first calls only
pub struct RevisionStep { cell: DemandCellKey, from: VintageRef, to: VintageRef, added: u64,
                          removed: u64 /* ≤ the count at `from` */, cause: RevisionCause }  // never negative
pub enum RevisionCause { LateReport, Correction, Recode, Withdrawn, Unattributed }  // the source rarely says
pub struct ReliabilityTag { measure: MeasureKind /* AllAge | Infant | … as the source edition states */,
                            source_rule: SourceRuleRef /* per edition */, source_state: TriState,
                            program_rule: ProgramPolicyRef /* fewer than 20 deaths */, program_state: TriState }
pub struct HierarchySpec { levels: Vec<GeoLevel>, basis: Basis, exposure: PopVintageRef,
                           dependence: DependenceRef /* Li–Lee common factor + area deviations */ }
pub struct CoherentDraw { spec: HierarchySpec, leaves: Vec<(GeoId, u64)> }  // parents are computed sums only
pub struct BenchmarkSpec { source: SourceId, denominator: Denominator, coverage: CoverageRef, as_of: CivilDate,
                           selection: SelectionRef, link: Option<ModelLinkRef /* employment → volume, with UU */> }
pub enum Denominator { Deaths, ServiceEpisodes { stage: ServiceStage }, Establishments { by: PrimaryActivity },
                       Sites, LegalEntities, Brands, Equipment { kind: EquipmentKind }, Employees,
                       NonemployerFirms, MapFeatures { kind: FeatureKind /* NSD, GNIS: not operating sites */ } }
pub enum WorldSupport { Ordinary, Stressed { kind: StressKind } }               // carried by every world digest
pub enum StressKind { HighVolume, LowVolume, Rural, Specialized, Public, CrossBorder, Donation, Unclaimed,
                      Disaster }
pub struct ValueArm { kind: ArmKind /* Baseline | Proposed | PerfectInfo | ImprovedPolicy */,
                      forecast: ForecastRef, policy: PolicyArtifactRef, draws: CrnRef }  // one input varies per arm
```

- **Forecast registrations** are FMT-FCST-1 `ForecastRecord`s (§10.6): issued before the resolving vintage exists
  (INV-P4), never edited; a missing slot scores at the baseline (PX-DC-19). Demand adds only its estimands.
- **Provisional vintages** are FMT-VINTAGE-1 manifests (§32.4) with FMT-TAPE-1 entries (§10.6): one record per
  pull, content-hashed; the nowcast triangle is rebuilt from these only. `LaneView` renders their lane state.
  §32's source-edition adapter (`WonderCell`, FMT-SUPP-CELL-1, read under its `WonderEdition`) supplies, per cell,
  the released count or suppression, the source's suppression support, the reliability flag and rule, population
  vintage, reporting delay, the signed revision and a withdrawn flag (R3-R04). §14 derives `RevisionStep`s and
  `ReliabilityTag`s from those fields and the edition's rule, and from nothing else: the cell's net signed
  `revision` equals `added − removed`, and where the source gives only the net, the split is fitted per lag and
  labelled Derived.
- Every scored receipt names the forecast-ledger digest, and the gym's mortality-noise axis takes its amplitude from
  real forecast residuals: the one declared edge between the real-world lane and the gym (X4 A-9).
- **Memory.** The national demand field is 9.34 GiB at W = 64 draws (39.2 M cells × 64 × 4 B f32), memory-mapped
  rather than resident (X7 §3.4). The 26.45 GiB stated for FS-3 at W = 64 (ADJ-12) is §19's active-contract state
  (2,218,860 contracts × 200 B × 64), not the demand cube; FS-3 uses a cohort or weighted-sample representation.
  M0–M1 worlds stay within the 512 MiB wedge budget because a focal world carries one metro, not the field.

### 14.5 Invariants and guards

- **INV-DEMAND-1.** Residence and occurrence counts never sum or difference; a mixed-basis aggregate refuses 101
  `BasisMismatch` (§8.6).
- **INV-DEMAND-2.** No published cell has 1–9 deaths; no published rate rests on fewer than 20 deaths (the
  program's publication policy) or fails the source edition's own reliability rule; outputs from L-SUP inputs are
  model estimates and say so; no suppressed cell is backfilled or differenced, and a coarser total is used only
  at its own support (R3-R04).
- **INV-DEMAND-3.** For every origin and segment, Σ operator shares + outside option = 1, and the outside option is
  never dropped (720).
- **INV-DEMAND-4.** A `Stale` lane renders as stale, with its last release and cube end; it is never presented as
  current (721).
- **INV-DEMAND-5.** Forecasts are registered before their resolution data exist (INV-P4); scoring uses the vintage
  named in the registration.
- **INV-DEMAND-6.** Forecast skill (WIS, CRPS, calibration) is reported as realism, never as a dollar value; a
  forecast's value is read only from a DECIDE-DEMAND-03 decision experiment, scoped to its policy, action set,
  forecast and support, and a Sim value is never a real-world dollar (ADJ-8; R3-R03).
- **INV-DEMAND-7.** No per-family demand, price or share attribute exists; segments are population-level (ethics).
- **INV-DEMAND-8 (coherent counts).** Every sampled parent equals the sum of its sampled children exactly; no count
  or intensity is negative; no draw is rounded or clipped outside the declared count mechanism; a draw mixing
  exposure vintages refuses 726 and an incoherent or negative output refuses 727 (R3-R05).
- **INV-DEMAND-9 (signed revisions).** A vintage-to-vintage change is additions minus removals with removals
  bounded by the prior count; no lag cell holds a negative count and no revision is a negative incidence (R3-R04).
- **INV-DEMAND-10 (denominators and support).** Every benchmark names its denominator, coverage, date and
  selection (729); a trade cremation is a second episode of one decedent; a combination site is one site; a
  stressed world keeps its label and is never scored or published as ordinary (R3-R02).

### 14.6 Refusals (block 720–749; exit 3)

| Code | Name | `fix_cmd` / `fix_hint` |
|---|---|---|
| 720 | `OutsideOptionOmitted` | `fdcare demand share show --def <h>` / "keep A₀" |
| 721 | `StaleLaneAsCurrent` | `fdcare demand lanes` / "render `Stale` with last release" |
| 722 | `ShareSupportTooFine` (calibrated share, one home) | `fdcare demand share show --def <h> --support cluster` |
| 723 | `DemandSupportRefused` (stored block-group cube) | `fdcare demand show --geo G --basis B` / "project shares" |
| 724 | `MixLawfulnessUnknown` (AH/NOR share in a jurisdiction without a lawful row) | `fdcare rules show --jur J` |
| 725 | `VintageUnnamed` (score or receipt without a vintage or ledger digest) | `fdcare demand vintage list` |
| 726 | `ExposureVintageMismatch` (counts and population exposure of two vintages) | `fdcare demand show --geo G` |
| 727 | `IncoherentCountDraw` (negative count or intensity; parent ≠ Σ children) | `fdcare demand spawn check <w>` |
| 728 | `ReliabilityRuleUnnamed` (rate without its source-edition and program rules) | `fdcare demand vintage list` |
| 729 | `BenchmarkDenominatorUndeclared` (denominator, coverage, date unstated) | `fdcare demand benchmark list` |
| 740 | `SpawnFieldMismatch` (world's field digest ≠ registered field) | `fdcare demand spawn --field <d>` |
| 741 | `SpawnOutsideEnvelope` (an out-of-envelope world presented as `Ordinary`) | `fdcare demand spawn check <w>` |

Sub-family DEMAND (720–749) exits 3. 741 refuses only the label: a world outside GATE-SPAWN-01's ordinary envelope
runs as `Stressed { kind }` with its label, and is never rejected for being extreme (R3-R02). 728 is the forecast
side of §32's 271 `EditionRuleMismatch`, which refuses at ingest; each cites the other. 721 refuses
presenting a stale lane as current; the stale lane itself is a
knowledge state, not a refusal (ADJ-8). Basis mixing refuses 101 `BasisMismatch` (§8.6); suppression and licence
leaks are 250–299 (§32). Recovery (ADR-GUARD-05): 724 is `ProduceEvidence` (a cited edition row for the mix).

### 14.7 Verbs (what an agent sees)

| Verb | Kind | Milestone |
|---|---|---|
| `fdcare demand show --geo G --basis B [--as-of T]` | read | M0 |
| `fdcare demand lanes` (state, last release, cube end, next expected) | read | M0 |
| `fdcare demand vintage import --source wonder-provisional --file F` (an operator export) | execute | M0 |
| `fdcare demand vintage list [--source S]` | read | M0 |
| `fdcare forecast register --question <q> …` / `forecast score <id>` (§10.8) | prepare / read | M0 |
| `fdcare demand mix show --geo G [--channel C]` | read | M1 |
| `fdcare demand share show --def <hash> [--support cluster]` | read | M2 |
| `fdcare demand spawn --flagship S --footprint F --family T [--field <d>] [--stress K]` (Sim) | execute | M1 |
| `fdcare demand spawn check <world>` | read | M1 |
| `fdcare demand benchmark list` (denominator, coverage, date, selection per benchmark) | read | M1 |
| `fdcare demand revisions --geo G [--since V]` (signed revision steps between vintages) | read | M0 |

Envelope fields: `basis`, `support`, `lane_state`, `vintage`, `knowledge_state`, `suppressed_cells`, `uu_terms[]`,
`reliability` (source and program rules), `world_support` (`Ordinary` or `Stressed`).
`next_actions` on a stale lane is "wait for the next release or import an operator export"; on a suppressed cell
it names the coarser support that would be publishable. **May:** read, import a file the operator exported, register
forecasts, spawn Sim worlds. **May not:** fetch WONDER by scraping (the operator exports it), publish any count, or
use a demand figure to target a family; there is no verb that does any of these.

### 14.8 Gates, decide records and kills

- **GATE-DEMAND-00 (M0, blocks machinery).** The vintage importer snapshots, hashes and replays; the chain-ladder
  rebuilds identically from stored vintages; 0 published cells of 1–9 in a fuzzed export of 10,000 renders; `Stale`
  renders correctly on a frozen fixture of the 2026-11-28 StatCan state. Revision and reliability fixtures (R3-R04): a
  cell going 12 → 11 between vintages is one removal and no lag cell turns negative; a reliability rule changes at its
  source edition (fixtures before and after the February 2026 edition); a released zero stays `Observed(0)` while a
  suppressed cell stays an interval; infant and all-age rules stay distinct where the source differs; two
  complementary releases cannot narrow a protected cell through §32's release view; a coarser published total serves
  at its own support and never as a backfill. Deterministic.
- **GATE-DEMAND-01 (M1, blocks machinery; the hierarchical model is not registered in DECIDE-DEMAND-01 before it
  passes; R3-R05).** KA-DC-51: plain MinT on (1, 10, 0) gives (4, 7, −3), which the mechanism never emits (727);
  nonnegative reconciliation gives (5.5, 5.5, 0); in 10⁵ coherent draws every parent equals the sum of its children
  exactly and no count is negative; a draw mixing exposure vintages refuses 726; predictive intervals are read off the
  draws; scores include randomized-PIT calibration and CRPS on counts (App. D.16). Deterministic.
- **GATE-SPAWN-01 (M1, selects the arrival source via KILL-SPAWN-1; realism; R3-R02).** For `Ordinary` FS-1
  worlds, posterior-predictive checks against denominated benchmarks: the across-home mean of cases per home lies in
  [150, 300] a year (E374, a per-location denominator: ≈ 187 SCI core, 268 Carriage, 202 national); the skew across
  homes is no flatter than CBP employment size classes mapped through the declared employment → volume link with its
  UU; crematory-stage throughput is checked separately against TX crematory volumes (E335, E345: TX max 6,519 vs mean
  629.9). Single homes are not bounded: a supported high-volume home inside an ordinary world is admissible. B2's Huff
  worlds, whose homes ran 399.6–585.8 cases/yr and were presented as ordinary, fail the mean bound; the gate was
  re-derived to catch exactly that (X7). A world outside the envelope runs as `Stressed { kind }` against its own
  declared benchmark (ADR-DEMAND-10). At most two attempts, the second after a registered change to the field or
  `spawn` (a new field digest; 740 on a stale one). A pass couples the national field to the gym; two failures select
  KILL-SPAWN-1's route, whose footprint-prior worlds face the same mean band and skew check before any gym run reads
  them (a failure there is `FailedMachinery` and blocks M1).
- **GATE-SPAWN-02 (M1, blocks machinery; R3-R02).** Deterministic fixtures: (a) one multi-site operator spawns several
  `SiteId`s under one `OperatorId`; (b) a combination funeral home and cemetery is one `SiteId`, counted once against
  CBP's primary-activity establishments; (c) an outsourced cremation creates two linked episodes (two `CaseRecord`s at
  two providers, one `TransferReceipt`) and one decedent; (d) supported high-volume and low-volume homes survive the
  ordinary checks; (e) a disaster world runs labelled `Stressed { Disaster }`, is not deleted and is never scored as
  ordinary (741 on a mislabel). Pass/fail is exact.
- **DECIDE-DEMAND-01 (registered M1; read at M2 as a diagnostic and at M4 as the decision; the one record, which
  §32.9 cites).** Does the hierarchical model beat BL-D0 and BL-D-RW? Per domain (US WONDER county × month TSV;
  StatCan 13-10-0768 per release batch) at 2–8 week horizons, on owned vintages. Statistic: WIS skill vs each
  baseline, HAC (Newey–West) SE with blocks ≥ 8 weeks and AR(1) n_eff; "beats" needs the 95% lower bound > 0 *and*
  a point estimate ≥ 10%. Power with AR(1) inflation (1+φ)/(1−φ) at the literal threshold: φ = 0.5 → 0.47 at 52
  weeks, 0.61 at 78, 0.86 at 156; φ = 0.7 → 0.31 at 52, 0.63 at 156; φ = 0 → 0.86 at 52 (X7 re-power); at a true
  10% gain the literal ≥ 10% point rule passes with probability 0.50. At SNR 0.5 the lower-bound test has power
  Φ(0.5√n_eff − 1.96) = 0.40–0.58 at M2, month 12 (n_eff 11.7–18.8), and 0.69–0.78 at M4 (n_eff 24–30)
  (DERIVATION on X4 §2.4's inputs, recomputed with `python3 -I`). This is an outcome record (ADJ-7): either
  result closes the milestone.
- **DECIDE-DEMAND-03 (registered M1; read at M2 in Sim; outcome record; R3-R03).** Does forecast information change
  FS-1 decisions enough to be worth operating? ADR-DEMAND-11's four arms on the same CRN draws. Statistic: the
  CRN-paired difference in S (§26) and in each exposure meter between the proposed and baseline arms, net of the
  forecast's operating cost, beside the perfect-information ceiling, the improved-policy comparator and the share
  of decisions that changed. Either result closes the milestone (ADJ-7); "no value" is scoped to the policy, action
  set, forecast and support, and a positive Sim result is never a real-world dollar. **KA-DC-50** is its known
  answer (DERIVATION, `python3 -I`): truth occupancy over 7 nights (26, 27, 28, 33, 27, 26, 25) against 32 bays,
  with a surge rack deployed when the forecast reaches 32. Forecast F1 (27, 26, 29, 30, 28, 25, 26) has squared
  error 15 and misses the night-4 overflow; F2 (28, 26, 29, 32, 29, 25, 26) has squared error 13, 13% lower, and
  deploys the rack. In a quiet week (22, 23, 24, 27, 23, 22, 21), forecasts with squared error 63 and 7, 89% lower,
  change no decision.
- **DECIDE-DEMAND-02 (registered M2, month 12; descriptive).** Channel mix over 8 SCI quarters (Q1-27 … Q4-28): a
  quarterly issuer test at n = 8 has power 0.229, so the record is descriptive only (B2 BET-B2-4). It accrues as
  each quarter is filed; the eighth lands after month 24, so no milestone waits on it.
- **KILL-DEMAND-1.** If DECIDE-DEMAND-01 reads "no lift" in a domain at M4, that domain's shipped demand engine is
  cohort-component (BL-D1) plus seasonal naive (BL-D0) with a descriptive CUSUM monitor, and no ML-lift claim
  appears anywhere (fallback pre-named; X4; §32 cites this kill). A scoped DECIDE-DEMAND-03 result is a separate
  decision record and stands as read.
- **KILL-SPAWN-1.** If GATE-SPAWN-01 fails both attempts, focal worlds calibrate their own arrivals from footprint
  priors (checked against the same bands) and the national field ships as a separate descriptive product,
  uncoupled from the gym.
- **BET-DEMAND-1 (M3).** Block-group projection from static age shares reproduces county totals within the stated UU
  on a 2020→2025 hindcast (B2 BET-B2-1). Annual county hindcasts have n_eff 9.8–23.1 and are descriptive only.

### 14.9 OPEN

| ID | Item | Owner · due | Fail-closed default |
|---|---|---|---|
| OPEN-DEMAND-1 | WONDER export cadence the operator will sustain | owner · M0 | Monthly; gaps render `Missing` |
| OPEN-DEMAND-2 | US ME/coroner caseload source [U] | data lead · M1 | Transferred StatCan prior, labelled |
| OPEN-DEMAND-3 | State disposition-mix tabulations (E375) | data lead · M2 | Mix `ModelledUncalibrated` |
| OPEN-DEMAND-4 | Heritage decay rate | owner · M2 | Family axis {fast, slow, none} |
| OPEN-DEMAND-6 | WONDER reliability threshold per edition and measure | data lead · M0 | < 20 rule; `Unknown` |
| OPEN-DEMAND-7 | Joint priors: volume × footprint × ownership × outsourcing | data lead · M2 | Family axes with UU |

Whether StatCan 13-10-0768 resumes a monthly cadence is OPEN-FCST-2 (§10; `Stale` state on, n_eff 0 while paused).

### 14.10 What it does not claim

- No forecast is a prediction of any named home's volume; per-home figures are cluster shares with CV.
- No count is published from suppressed inputs; outputs are model estimates.
- Forecast skill is not money; a decision-value result is a Sim result scoped to its policy, action set, forecast
  and support, never a real-world dollar; the value tier is set by §16's machinery and the M2 split (ADJ-1).
- A stressed world is a deliberate stress design, not a forecast of how often such a world occurs.
- The fewer-than-20 publication rule is the program's policy, not a claim about the source's current rule.
- Share models describe population choice; they are not market definitions or competition findings (§13.3).

## 15. The case and the custody chain

Custody is where deathcare error is irreversible: a cremation cannot be undone, a burial of the wrong person is found
late or never, and a body held warm is harmed hour by hour. The design rule is therefore narrow and strict.
**The kernel records, checks and refuses; licensed humans perform and attest; authorization, performance and
observation are three different records** (ADJ-2; X6). Count conservation is necessary and never sufficient. No
agent verb, action class or constructor exists for any custody act (INV-P8). Custody is accountability for
**physical remains units**, not for a person: one decedent may yield a body, divided cremated remains in two urns,
donated material returned months later or a retained part, each with its own custody, container and lineage,
while the person stays one (ADR-CUST-09; R3-D09).

### 15.1 What it owns and decisions served

**Owns.** The case register (provider-scoped `CaseId`, one case episode per provider and decedent, channel,
authorizing-agent role); decedent identity keys and tag digests; physical remains units, containers, the lineage
DAG and declared process accounting; the custody state machine per unit and its bilateral legs; the concurrent
state-axis projection (custody, preservation, environment, process, readiness); disposition eligibility with
hazard clearance; the projection of reserved-act records minted by `fdcare-authd` (M2; Sim stand-in from the
sealer's HumanActModel before that); deadline obligations and holding clocks from the law pack (§24); the
discrepancy register; typed interlocks, their recovery rows and advisories; journeys across institutions; the
signed continuity packet; exposure meters.

**Decisions served.** The release precondition for every irreversible act (the check that §16's schedules must pass);
feasibility constraints for cooler, crew and retort plans; the safety endpoints the gym scores (§26); the owner's
assurance that the system cannot advance a body it has not seen two people sign for, release a unit to anyone but
its authorized destination, or reuse a consumed input; per-decedent reconciliation of every unit.

**The failure record** (external sources; several are snippets or allegations, labelled as such):

| Event | What failed | Anchor |
|---|---|---|
| Return to Nature, Penrose CO (found Oct 2023) | ≥ 190 bodies stored unrefrigerated; fake ashes | E293 (snippets) |
| Tri-State Crematory, GA (2002) | 339 uncremated bodies; referring homes paid $36M | E294 |
| Heaven Bound, MD (Jan 2025) | ≥ 18 bodies; refrigeration above 40°F | E299 (snippets) |
| South Chicago Chapel (Aug 2026) | 56 remains improperly stored | E299 (snippets) |
| Mix-ups, MI / RI / Los Angeles (2025–26) | wrong body presented, cremated or buried | E300 (allegations) |
| Florida DOH outage (Jul 2024); ransomware claims | permits and certificates delayed | E301 (snippets) |

- The dossier's sequence puts identity and authorization handoffs at the catastrophic point (E306, REPORT).
- Catastrophic seed rate 1.5–4.0 × 10⁻⁴ per provider-year (DERIVATION from R7's inputs, E305), "seeds, not
  calibrated probabilities" (E304). Mix-up allegations leading to suits run about 10× that (E304, ESTIMATE).
- Holding clocks are state law and differ (E265): FL §497.386 no hold beyond 24 h unless refrigerated at ≤ 40°F or
  embalmed; MN §149A.91 embalm, refrigerate or dry-ice if disposition is not within 72 h, refrigeration capped at
  14 days and dry ice at 4; WA WAC 246-500 refrigerate (≤ 48°F) or embalm on receipt, ≤ 24 h out of refrigeration.
  No per-state table exists (E265). FL §497.607(1) requires cremation within 48 h after a written agreed time (X3).
- Acts that cannot be classified on the evidence include right-to-control and signer verification, authorization
  content, waiting periods, ME/coroner clearance, removal licensing, custody documentation, cremains recipients,
  disinterment, EDRS roles and burial-transit permits (C124 VERIFIED).
- Florida §497.607 (2026) contemplates division of cremated remains, dispute resolution, unclaimed remains and the
  cremation of parts (R3-D09; App. L, https://www.flsenate.gov/Laws/Statutes/2026/497.607). New York's crematory
  guidance requires relevant implant declarations, Ohio §4717.29 requires a hazardous-device inquiry and
  precautions, and CDC gives scoped guidance for radioactive decedents (R3-D13; App. L,
  https://dos.ny.gov/crematory-frequently-asked-questions,
  https://codes.ohio.gov/ohio-revised-code/section-4717.29,
  https://www.cdc.gov/radiation-emergencies/hcp/clinical-guidance/medical-examiner.html). Each enters §24 as an
  edition row awaiting a non-author verifier; none is generalized to other states or to every implant.

**Why realized incidents cannot be the test** (DERIVATION; B6 T9; IW-03): at 1.5–4.0 × 10⁻⁴ per provider-year,
80–150 provider-years of wedge operation expect 0.012–0.060 catastrophic events. Showing a halving of a 2.5 × 10⁻⁴
rate needs 80,279 provider-years (one-sided score test, α = 0.05, power 0.8). Zero failures in n trials bound the rate
at 95% only to 1 − 0.05^(1/n): 4.87% at n = 60, 9.5% at 30; 59 planted cases per family are needed to bound a
mechanism miss rate below 5%.

### 15.2 Verdicts on method

| Candidate | Verdict | Role | Anchors |
|---|---|---|---|
| Count conservation as the custody test | **KILL** as sufficient | A necessary check only | X-B2-2 |
| Zero realized events as the requirement | **KILL** | Per-decedent checks + hazard integral + NI | C064, C065 |
| Discretionary standing agent holds | **WITHDRAWN** | Typed interlocks + advisories + self-withdraw | ADJ-3 |
| Single-party custody log | **KILL** | Bilateral legs with dual tag digests | X6; ADJ-2 |
| Authorization advances custody | **KILL** | Three separate records | ADJ-2; X6 |
| Fuzzy identity joins as identity | **KILL** | Assertions and discrepancies only | X6 |
| Sealed human gate in the critical path | **SURVIVE** | HumanActModel drives Sim dwell | H-B3-G `bb-gre` |
| Reservation lattice for acts | **SURVIVE** (amended) | ActPackets; licence binding | H-B7-D `bb-2zm` |
| One custody token per decedent | **KILL** | Physical remains units with lineage (ADR-CUST-09) | R3-D09 |
| Identity, permits and clocks as the whole release check | **KILL** as sufficient | Hazard eligibility | R3-D13 |
| One exclusive storage enum | DOWNGRADE | Concurrent axes projected from records | R3-D21 |
| Generic "no active interlock" on every record | **KILL** | Recovery row per interlock (ADR-CUST-12) | R3-D15 |

The counterexample that kills count-only custody (`python3 -I deliverables/scripts/b2_custody_counterexample.py`):
schedules S0, S1 and S2 share the same daily (intake, disposed, occupancy, refrigerated) tuples
[(3,0,3,2), (1,2,2,2), (0,2,0,0)], so count conservation passes all three. S1 holds one case unrefrigerated for
30 h; S2 swaps two tokens. Only per-decedent state with signed legs separates them.

### 15.3 Decisions

- **ADR-CUST-01 Three records per act.** Authorization (who allowed what scope), performance (who did it, attested)
  and observation (what a device or second person saw) are separate, time-stamped records with actor time and event
  time. Authorization alone never advances physical custody. Late countersignatures, disputes and corrections are
  recordable and append; nothing is edited. Unverified observations project as discrepancies (X6). Why: every
  catalogued failure (§15.1) is a gap between one of these and the others.
- **ADR-CUST-02 Bilateral custody.** Every hand-off is two signed legs, giver and receiver, each with a tag scan
  producing a `TagDigest`; both digests are mandatory and must match the unit's token (X7). A missing countersignature
  past its window sets `CustodyUnknown`: downstream custody acts refuse 127 (exit 3) and an InvestigationCase opens.
  It closes only when a licensed human performs `DiscrepancyClosed` through authd; the agent prepares that packet,
  and insufficient evidence leaves the case refusing 127. Why: handoffs are the catastrophic point (E306), and
  third-party custody grows when capacity is tight (§15.8, PX-DC-15).
- **ADR-CUST-03 Identity keys.** A `TenantDecedentKey` is salted per tenant and never leaves it. The sealer holds a
  `WorldDecedentKey` for gym worlds. A decedent moving between operators crosses by a signed `TransferReceipt`
  naming both tenant keys' digests, never a shared identifier (X7). No record holds a name, date of birth or address;
  person data stays in the tenant vault behind a `VaultRef` (INV-P10).
- **ADR-CUST-04 Clocks are law-pack rows.** `HoldingClock`, `WaitingPeriod` and `DeadlineObligation` instances are
  generated from the jurisdiction's law pack (§24), never typed by hand, and each carries a §8 `LegalClock` (rule,
  edition, zone, reading), so zone and daylight-saving handling are §8's, not §15's. An unverified row runs in Sim on
  its fail-closed default and is `Indeterminate` in Shadow and Real (X4 A-13). The TX holding-clock, waiting-period
  and authorization rows are OPEN-LAW-1 (ADJ-6); the Sim default is 24 h unless refrigerated at ≤ 40°F or embalmed,
  and a 48 h cremation waiting period [U]. FL §497.607(1)'s 48 h window lives in the FL pack (X3).
- **ADR-CUST-05 Holds (ADJ-3).** Three kinds only. (a) **Typed interlocks** the kernel enforces: identity-token
  mismatch, missing or stale authorization, unsigned custody leg, clock exceeded, tag digest absent, open right-to-
  control objection before cremation, AH, NOR or disinterment. Each clears only on the evidence its predicate names;
  the objection interlock (G-OBJECTION) never expires on a clock, and a clock breach behind it is reported and
  escalated instead (D5). (b) **Advisories** to the accountable licensed human, with a deadline earlier than the legal
  clock, scored on precision, delay cost, displaced review minutes and other-case breach-hours together (D7),
  because holds are lower-harm, not harm-free (C113 PARTIALLY_SUPPORTED). (c) An agent may **withdraw its own**
  pending AgentEffects. Cooler occupancy from interlocked cases counts against capacity.
- **ADR-CUST-06 Safety is a hazard integral, never a price.** Every step runs deterministic per-unit and
  per-decedent checks. Exposure meters accumulate EX-1…EX-6 (§15.4) as cumulative exposures A_j. Background hazard is
  §26's Λ = Σ_j ∫ β_j(state, history) dA_j(t) (ADR-GYM-18; KA-DC-45), printed with "seed" provenance (C065
  PARTIALLY_SUPPORTED); a cumulative meter is never multiplied by dt again. A candidate is certified against BL-2
  channel by channel, on every declared meter EX-1…EX-6, by one of ADR-GYM-18's two paths, a deterministic
  `Dominance` coupling or a `PairedNi` paired upper bound ≤ 0, and passes only if every channel passes; the
  non-monetary margin is 0 (ODR-03, closing OPEN-GYM-11; C092 VERIFIED), so no custody-harm channel is traded
  against another or against dollars. Safety endpoints are never converted to dollars (INV-P6).
- **ADR-CUST-07 Degraded modes.** EDRS down: permits are `Indeterminate`, `DispositionReleased` is refused (124),
  clocks keep running, and an advisory fires; at cutover both the original and the received times are recorded (X6;
  E301). `fdcare-authd` down: no reserved-act record is minted; custody stays at its last attested state, and paper
  fallbacks enter later as late legs with both times (`TemporalStamp`). Legs are chained per device by `device_seq`
  and the previous leg's digest, so a dropped or reordered leg surfaces in `fdcare custody trace --late` when the
  device reconnects; observations (cooler readings, tag reads) keep recording through the outage.
- **ADR-CUST-08 One case trace.** All workload denominators (acts, signatures, legs per case) are computed from one
  versioned case trace, never quoted. FS-1 estimates differ by denominator (X6): 2,898 cases × 6.6 acts = 19,127
  acts/yr; 1,600 × 8.65 = 13,840; adding 3 bilateral transfers per case gives 18,640 signatures. The gate record
  states the trace digest and its counts.
- **ADR-CUST-09 Physical remains units and lineage (R3-D09; Req. B).** Three identities stay apart: the decedent
  (§9.4's `TenantDecedentKey`, one per tenant, crossing tenants only by `TransferReceipt`); the case episode
  (`CaseRecord`, one per provider and decedent, so an outsourced cremation is two linked episodes); and the
  physical remains unit (`PhysicalRemainsUnit`, keyed by §9.4's `RemainsUnitId`). Custody, containers, clocks
  and release bind units. An append-only lineage DAG (FMT-CUSTODY-3) records how units arise: intake, an
  authorized split into child units each with its own destination, a transformation (cremation, AH, NOR) that
  consumes its inputs and creates typed outputs, an authorized reunion of the same decedent's units, a container
  change and a return from an outside institution. A consumed unit is never an intact input again (750). Neither
  mass nor a body count is conserved across a transformation: outputs, identified losses (devices, metals) and
  residue are declared `ProcessAccounting`, and an output that cannot be reconciled with it opens
  `ProcessAccountingGap`. Merging units of different decedents is commingling and refuses 752 unless a verified
  jurisdiction row admits that joint disposition as a §9.4 `Batch` with its authorizations. Per-decedent
  reconciliation (`DecedentAccount`) aggregates the units without duplicating the person. Florida §497.607 is the
  first law row for division, parts and unclaimed remains, awaiting verification in §24 and not generalized.
  Why: one token per decedent cannot express two urns going to two authorized recipients without duplicating the
  person or pretending both portions share a holder, and AH, NOR, donation and later returns all need units.
- **ADR-CUST-10 Disposition eligibility includes hazard clearance (R3-D13).** Release to a process requires
  `DispositionEligibility` for that unit, process and equipment: device and material declarations with their
  provenance, the hazards still unresolved, the authorized assessment or removal acts (`DeviceRemoved`,
  `HazardClearance{equipment}`) and the equipment's permitted envelope from §16.8. Contrary declarations make the
  hazard `Conflicted`, never resolved; an unknown hazard routes to a named specialist or authority and never becomes
  a numeric fuel or physics parameter (§16.8, §31). Chemical, biological and decontamination duties enter only as
  verified jurisdiction × process rows (§24). The New York, Ohio and CDC rows (§15.1) are scoped; no rule forbids
  every implant and no superseded universal radiation rule is used. Hazard declarations are health information for
  the service and safety purpose only: the price kernel, demand, share and every targeting surface cannot read them
  (§17), and a trade provider receives the hazard evidence for its unit and nothing else. Why: a case can be
  identity-perfect, authorized and permitted and still unsafe for the retort it is scheduled into.
- **ADR-CUST-11 Concurrent state axes are a projection (R3-D21).** `RemainsUnitView` projects five independent axes
  from the append-only legs, acts and observations: custody (holder and place), preservation interventions
  (embalming, dry ice), environment (compartment, vehicle or ambient, with its sensor trace), process stage, and
  legal readiness per pending act. An embalmed unit can be refrigerated; a unit in a vehicle stays in someone's
  custody with an environment; a unit in a retort stays in the crematory's custody. Embalming is the durable fact
  of an `EmbalmingPerformed` record, never of the authorization-capture act, and a change of storage never erases
  it. Every reading traces to a sensor, its compartment, calibration and freshness. The legal temperature test reads
  the environment; body-cooling physics (§21) is a separate quantity that never substitutes for it. No new intent
  family is needed. Why: an exclusive storage enum loses a durable embalming fact when the storage mode changes and
  hides concurrent facts from readiness, capacity and clock checks.
- **ADR-CUST-12 Every interlock has a recovery row (R3-D15).** §15.5's recovery table gives each interlock, beside
  its clearing predicate (§27.8), the observations that may append, the human review and evidence acts that may
  occur, the safeguarding that stays lawful and the acts that stay blocked. §27.7's phase rule 3 applies to the
  unsafe effect an interlock blocks, never to the evidence that clears it or to safeguarding it names. Three kinds
  of record stay distinct: a reported fact (`ObservationRecord`), an attested actual event (a performed act,
  recorded late with both times where needed, including a signed wrong movement, which is a real event plus a
  discrepancy) and an authorized, compliant transition. A safeguarding acceptance is a performed Receive leg
  marked `Safeguarding { interlock }`: it brings a warm-held arrival into refrigerated, accountable custody while
  ordinary acceptance and every disposition-direction act stay blocked. Remediation never certifies a historical
  breach or supplies a disposition permission. Why: a generic "no active interlock" rule can refuse the very proof
  needed to clear the interlock, and real noncompliant events must enter the record as what they were.
- **ADR-CUST-13 Journeys across institutions (R3-D28; M2).** A `Journey` is the chain release authority → carrier
  → border → receiving institution → final disposition, with one episode per provider, unit lineage and a clock
  per leg. US ↔ Canada transfers come first. A leg whose jurisdiction has no loaded pack is an explicit
  `OutsideScope` handoff: the unit leaves as `TransferredOut` with a receipt, and no foreign law is assumed.
  Donation sends a unit to an anatomical program and admits material returned months later as a `Return` lineage
  event creating a unit of the same decedent. Unclaimed remains carry notice and search clocks, a veteran-benefit
  eligibility packet where applicable, storage and authorized final disposition from the pack (Florida first).
  In a disaster, a unit can exist before its decedent is identified (`DecedentLink::Unresolved`): custody,
  safeguarding and storage continue while every irreversible act stays blocked by the identity interlock. Why:
  these are where custody chains are longest and where a one-provider, one-case model fails silently.
- **ADR-CUST-14 Continuity packets and restore (R3 track 7, T-G; R3-S11).** `fdcare custody continuity export`
  (M2) writes a signed, expiring offline packet (FMT-CUSTODY-4) per site: latest attested custody per unit, unit
  identity and lineage heads, active interlocks with their recovery rows, required human acts, committed service
  promises (§16), reservations and external effects whose outcome is unknown. It grants no authority: every act
  it lists still needs its human performer, and paper legs recorded against it enter later at their real
  occurrence and knowledge times (ADR-CUST-07). A restore from a stale checkpoint never resumes the old custody
  view: every unit whose state could have changed after the checkpoint becomes `CustodyUnknown` with its last
  attested position and a `RestoreGap` discrepancy, until legs, receipts and counterparty evidence reconcile it,
  under §12's high-water witness and quarantine (ADR-LEDGER-08). The packet's signing key, its offline
  verification and its inclusion in a `RecoveryCheckpoint` are §29.11's (ADR-SUB-13), and on reconnection its
  entries enter as observations at their own times, never as replayed effects. Why: a hash-valid old backup
  cannot show that no later movement, approval or payment occurred, and a decedent must never be represented at a
  place it has left.

### 15.4 Types and interfaces (DESIGN)

```rust
// fdcare-world::custody (state, legs, clocks, discrepancies); act records minted only by fdcare-authd (M2) or the
// sealer's HumanActModel in Sim. Times are §8's DcInstant, TemporalStamp and LegalClock. std-only,
// forbid(unsafe_code).
pub struct CaseRecord { id: CaseId /* provider-scoped */, decedent: TenantDecedentKey, channel: Channel,
                        jurisdiction: JurisdictionId, authorizing_role: PartyRole /* role only, no names */,
                        opened: DcInstant }   // one case episode; linked episodes join by §9.4's TransferReceipt
pub enum Channel { AtNeed, MaturedPreneed { contract: ContractId }, DirectBrand }
pub struct PhysicalRemainsUnit {              // ADR-CUST-09; custody, containers, clocks and release bind units
    id: RemainsUnitId /* §9.4 */, decedent: DecedentLink, form: RemainsForm, container: Option<ContainerId>,
    origin: LineageEventId, destination: Option<DestinationConstraint> }
pub enum DecedentLink { Identified(TenantDecedentKey), Unresolved { investigation: InvestigationId } }
pub enum RemainsForm { Body, Part { kind: PartKind }, Cremated, Hydrolyzed /* AH */, Reduced /* NOR */,
                       ReturnedDonation, RetainedSample }
pub struct Container { id: ContainerId, kind: ContainerKind /* casket, transfer case, urn, keepsake, vessel */,
                       tag: TagDigest }
pub struct DestinationConstraint { recipient: RecipientRef /* role + VaultRef; no names */,
                                   disposition: Option<DispositionKind>, authorized_by: PerformedActRef }
pub struct DispositionProcess { id: ProcessId, kind: DispositionKind /* cremation, AH, NOR */, equipment: AssetId,
                                inputs: NonEmpty<RemainsUnitId>, accounting: ProcessAccounting,
                                recorded_by: PerformedActRef /* ProcessOutputRecorded{kind} */ }
pub struct ProcessAccounting { outputs: Vec<(RemainsUnitId, Interval<Qty<Gram>>)>,
                               identified_losses: Vec<LossItem /* removed device, recovered metal */>,
                               residue: ResidueRef }   // declared, never derived from mass conservation
pub enum LineageEvent {                       // FMT-CUSTODY-3; append-only DAG; each edge cites its act
    Intake { unit: RemainsUnitId, act: PerformedActRef /* IdentityVerified stage 1 */ },
    Split { parent: RemainsUnitId, children: NonEmpty<(RemainsUnitId, DestinationConstraint)>,
            act: PerformedActRef /* RemainsDivision */ },                       // the parent is consumed
    Transform { process: ProcessId, outputs: NonEmpty<RemainsUnitId> },          // the inputs are consumed
    Reunite { inputs: NonEmpty<RemainsUnitId> /* one decedent */, output: RemainsUnitId,
              act: PerformedActRef /* RemainsReunited */ },
    ContainerChange { unit: RemainsUnitId, from: Option<ContainerId>, to: ContainerId,
                      act: PerformedActRef /* ContainerAssigned */ },
    Return { unit: RemainsUnitId, from: InstitutionRef, receipt: TransferReceiptId },  // donation, retained part
}
pub struct DecedentAccount { decedent: TenantDecedentKey, episodes: Vec<CaseId>,
                             units: Vec<(RemainsUnitId, CustodyState)>, open: Vec<DiscrepancyId> }  // computed
pub enum CustodyState {                       // per physical unit (INV-CUST-1); holder and place only
    NotInCustody,
    InCustody { holder: PartyRole, at: Location /* site, room, bay, retort, vessel */, basis: CustodyBasis },
    InTransfer { from: PartyRole, to: PartyRole, give: CustodyLegId, countersign_by: DcInstant,
                 vehicle: Option<AssetId> },                // Give leg recorded; Receive leg due
    Interred { space: SpaceId }, Released { to: PartyRole, destination: DestinationConstraint },
    TransferredOut { receipt: TransferReceiptId, scope: HandoffScope /* InPack | OutsideScope */ },
    Consumed { by: LineageEventId },                          // a split, transform or reunion input; final
    Dispersed { act: PerformedActRef /* DispositionReleased{scattering} */ },
    CustodyUnknown { since: DcInstant, last_attested: (PartyRole, Location, CustodyLegId),
                     investigation: InvestigationId },
}
pub enum CustodyBasis { Ordinary, Safeguarding { interlock: InterlockId } }   // ADR-CUST-12
pub struct RemainsUnitView {                  // ADR-CUST-11; projected on read from legs, acts, observations
    unit: RemainsUnitId, custody: CustodyState, preservation: Vec<Preservation>, environment: Environment,
    process: ProcessStage, readiness: Vec<(ReservedActRow, Readiness)> }
pub enum Preservation { Embalmed { at: DcInstant, act: PerformedActRef /* EmbalmingPerformed (§27.7) */ },
                        DryIce { since: DcInstant, replenish_by: DcInstant } }   // durable facts accumulate
pub enum Environment { Ambient { since: DcInstant, trace: Option<SensorTrace> },
                       Refrigerated { compartment: CompartmentId, setpoint: Qty<DegF>, trace: SensorTrace },
                       InVehicle { vehicle: AssetId, refrigerated: bool, trace: Option<SensorTrace> } }
pub struct SensorTrace { sensor: DeviceId, compartment: CompartmentId, calibration: CalibrationRef,
                         reading: Option<ClaimRef /* Interval<DegF>, §8 */>, read_at: Option<DcInstant>,
                         max_age: Duration, series: CasDigest }   // a second sensor is a second trace
pub enum ProcessStage { NotStarted, InProcess { process: ProcessId }, OutputOf { process: ProcessId }, Final }
pub struct DispositionEligibility {           // ADR-CUST-10; per unit × process × equipment; computed
    unit: RemainsUnitId, process: DispositionKind, equipment: AssetId, envelope: EquipmentEnvelopeRef /* §16.8 */,
    declarations: Vec<HazardDeclaration>, hazards: Vec<(HazardKind, HazardResolution)>, state: TriState }
pub struct HazardDeclaration { kind: HazardKind, statement: TriState /* present, absent, unknown */,
                               declarant: PartyRole, evidence: ClaimRef, at: DcInstant,
                               purpose: PurposeId /* SafetyService only */ }
pub enum HazardKind { ImplantedBatteryDevice, OtherImplant, RadioactiveTreatment, ChemicalContaminant,
                      InfectiousHandling, OtherProcessIncompatible }
pub enum HazardResolution { Unresolved { route: SpecialistRouteRef }, Conflicted { declarations: Vec<ClaimRef> },
                            RemovedVerified { act: PerformedActRef /* DeviceRemoved */ },
                            Cleared { act: PerformedActRef /* HazardClearance{equipment} */, scope: ScopeRef },
                            NotPresent { evidence: ClaimRef } }
pub struct Journey { id: JourneyId, units: Vec<RemainsUnitId>, legs: Vec<JourneyLeg>, kind: JourneyKind }
pub enum JourneyKind { CrossBorder, Donation, Unclaimed, Disaster, Ordinary }      // ADR-CUST-13; M2
pub struct JourneyLeg { role: LegRole /* ReleaseAuthority | Carrier | Border | Receiving | FinalDisposition */,
                        jurisdiction: JurisdictionId, episode: Option<CaseId>, clock: Option<LegalClock>,
                        scope: HandoffScope }
pub struct ContinuityPacket {                 // FMT-CUSTODY-4; ADR-CUST-14; signed, expiring, no authority
    site: SiteId, as_of: TemporalStamp, expires: DcInstant, units: Vec<RemainsUnitView>,
    lineage_heads: Vec<LineageEventId>, interlocks: Vec<InterlockId>, required_acts: Vec<ActPacketRef>,
    promises: Vec<ServicePromiseRef /* §17.4 */>, reservations: Vec<ReservationId>,
    unknown_effects: Vec<EffectId>, sig: SignatureRef /* §29.11's packet key, not a human attestation */ }
pub struct CustodyLeg { world: WorldId, case: CaseId, unit: RemainsUnitId,
                        act: ReservedActRow /* CustodyTransfer{leg} */,
                        occurrence: OccurrenceId, side: LegSide /* Give | Receive */, role: PartyRole,
                        tag: TagDigest, prior_state: Digest32, rule_edition: EditionRef, packet: Digest32,
                        expiry: DcInstant, stamp: TemporalStamp, location: Location, photo: Option<CasDigest>,
                        device: DeviceId, device_seq: u64, prev: Digest32, sig: SignatureRef } // FMT-CUSTODY-1
// Phase-typed act records: a slot that needs a performed act cannot take an authorization. The phase markers,
// `ActPhase`, `ActRef<P>` and its aliases (`PerformedActRef` ≡ `HumanActRef`) are §12.4's fdcare-core::acts;
// the phase bodies below are this section's.
pub struct ActRecord<P: PhaseBody> { act: ReservedActRow /* registries/reserved_acts.toml */, phase: P::Body,
                                 subject: SubjectId /* §9.4 */, occurrence: OccurrenceId, prior_state: Digest32,
                                 rule_edition: EditionRef, packet: Digest32, stamp: TemporalStamp }
                                 // no pub constructor outside fdcare-authd / sealer
pub trait PhaseBody: Phase { type Body; }      // implemented here for §12.4's four markers
pub struct AuthorizedBody { scope: ScopeRef, signer: SignatureRef }
pub struct PerformedBody { attested: SignatureRef, countersigned: Option<SignatureRef> /* §27.4 Countersign */ }
pub struct DisputedBody { of: ActRecordId, reason: ReasonCode, raised_by: PrincipalRef }
pub struct CorrectedBody { supersedes: ActRecordId, attested: SignatureRef }
pub struct ObservationRecord { subject: SubjectId /* §9.4; Unit or Case */,
                               kind: ObsKind /* tag read | temperature | photo */,
                               reading: ClaimRef, observer: ObserverRef /* device or second person */,
                               stamp: TemporalStamp, sig: SignatureRef } // needs no authd; never moves custody
pub struct ActPacket { act: ReservedActRow, subject: SubjectId, items: Vec<PacketItem>,
                       prepared_by: PrincipalRef, deadline: DcInstant } // an agent may prepare; a human performs
pub struct PacketItem { requirement: RequirementRef, claim: ClaimRef, state: TriState, hard: bool }
pub enum Readiness { Ready, Missing { hard: NonEmpty<RequirementRef> } }   // computed from items; never stored
pub struct HoldingClock { unit: RemainsUnitId, from: CustodyEventId,
                          clock: LegalClock /* ClockRule::Limit; discharged_by Environment::Refrigerated
                                               | Preservation::Embalmed | Preservation::DryIce | Disposed */ }
pub struct WaitingPeriod { anchor: EventRef, clock: LegalClock /* ClockRule::MinimumWait */, gates: ReservedActRow }
pub struct DeadlineObligation { subject: SubjectId /* a Unit for preservation, a Case for filings */,
                                kind: DeadlineKind, clock: LegalClock, due: DcInstant, advisory_lead: Qty<Hour> }
pub enum DeadlineKind { RefrigerateBy, EmbalmOrRefrigerateBy, DispositionWithin, PermitWithin, DcFileWithin,
                        UnclaimedNoticeBy, UnclaimedDispositionAfter, DonationReturnBy }
pub struct Discrepancy { id: DiscrepancyId, kind: DiscrepancyKind, subject: SubjectId, opened: DcInstant,
                         evidence: Vec<ClaimRef>,
                         closed_by: Option<PerformedActRef /* DiscrepancyClosed */> }      // FMT-CUSTODY-2
pub enum DiscrepancyKind { IdentityMismatch, UnrecordedTransfer, UnilateralLeg, ClockBreach, StorageExcursion,
                           RecipientMismatch, SensorTraceConflict, ProcessAccountingGap, RestoreGap }
                           // space and deposit kinds live in §18 and §19
```

Subjects of `ActRecord`, `ActPacket`, `ObservationRecord` and `Discrepancy` are §9.4 `SubjectId`s validated against
the row's `SubjectSpec` (INV-ID-5); rows acting on physical remains take `Unit`, and `Batch` only where a verified
row admits joint disposition (§27.7).

- **Phases are types.** Irreversible transitions, §18 interments and sales, and §20 money-out events take a
  `PerformedActRef`; an `AuthorizedActRef` in that slot fails to compile (GATE-CUSTODY-00). A performed act that is
  later disputed is a runtime state: the transition re-reads the record and refuses 124 while a `Disputed` record is
  open. Observations need no authd and project as discrepancies until a performed act agrees (ADR-CUST-01).
- **Storage is evidence, not a setting.** A refrigerated body discharges a holding clock only on a current reading:
  an interval at or below the pack's bound, no older than `max_age`. A reading above the bound opens
  `StorageExcursion` and accrues EX-1. A reading that straddles the bound (4.4 °C against 40 °F is
  `Indeterminate{BoundStraddled}`, §8) or is stale leaves the clock running (fail-closed) and raises an advisory.
  A setpoint alone discharges nothing (E299). A trace whose sensor sits in another compartment than the unit, or
  two traces that disagree beyond their calibration, open `SensorTraceConflict` and discharge nothing until a
  human resolves the conflict. A unit taken out for viewing is `Ambient` for that interval and its clock rows
  apply; returning it restores `Refrigerated` without touching its `Embalmed` fact or its incident history.
- **Lineage and units.** A unit's custody and lineage are both append-only; a transformation or split marks its
  inputs `Consumed`, so a cremated input cannot be released to a retort again (750). A divided unit's children
  carry their own `DestinationConstraint`, and `CremainsReleased` binds one unit and its recipient (753). A
  container change re-tags the unit and never creates a person or a unit.
- **Packet readiness.** `Readiness` is computed from the items on every read. A packet with a missing hard item
  returns to its preparer and is listed apart from ready packets in `act status` and triage, never hidden, so a
  licensed human's queue holds ready packets (IW-02).
- **FMT-CUSTODY-1** (custody leg wire record, keyed per X6 by world, role, case, remains unit, act kind,
  occurrence, prior state digest, rule edition, packet digest and expiry, and chained per device by `device_seq`
  and `prev`). Frozen at M1; field devices and the FS-1 trace both emit it.
- **FMT-CUSTODY-2** (discrepancy record). Frozen at M1.
- **FMT-CUSTODY-3** (lineage event record): one `LineageEvent` with its performed act, append-only. Frozen at M1
  with FMT-CUSTODY-1, because §18's occupancy and §27's unit-subject rows key on it (R3-D09).
- **FMT-CUSTODY-4** (continuity packet): one `ContinuityPacket`, signed and expiring, under §29.11's packet key
  and carried in its `RecoveryCheckpoint`. Frozen at M2 (R3 track 7).
- **Field device contract.** Tag scan, time, location, giver signature and receiver countersignature with user
  presence through authd; a photo goes to CAS only when the law pack or the tenant requires it. GPS and photos are
  minimised: a location is a site and bay, not a track (X6).

**Reserved custody acts** (rows of `registries/reserved_acts.toml`, ADJ-2; a missing row is `Indeterminate`, which
means reserved). Each row's release check is the kernel's; each performance is a human's.

| Act | Kernel check before the human may perform it |
|---|---|
| Case acceptance | custody instruction confirmed by voice with a human (never an automated channel; 464, §27) |
| Identity verification, stage 1 (release from place of death) | tag issued; token bound to case |
| Each custody hand-off | both legs, dual `TagDigest` match, holder roles licensed for the act (§22) |
| Embalming authorization | authorization in scope; no objection open |
| Cremation / AH / NOR authorization | method lawful in jurisdiction (125); authorizing role verified (OPEN-AUTH-2) |
| Identity verification, stage 2 (pre-disposition) | token match at the unit; no open identity discrepancy (129) |
| Embalming performed | authorization performed and in scope; embalmer's licence Known; procedure log |
| Device removal; hazard clearance for an equipment | declaration on record; performer's role per the row (§24) |
| Division of remains | right-to-control authorization naming every child unit and destination; no objection |
| Reuniting units | all inputs one decedent and authorized; otherwise commingling (752) |
| Container assignment | unit tag bound to the new container; old container closed in lineage |
| Process output recorded | inputs at `ProcessStage::InProcess` on that equipment; outputs and losses declared |
| Release to retort, vessel or grave | stage 2 done; waiting period discharged; permit Known; not `CustodyUnknown` |
| Release to a process (cremation, AH, NOR) | unit not `Consumed` (750); `DispositionEligibility` Known there (755) |
| Release of cremated remains | one unit; recipient matches its `DestinationConstraint` (753); tag chain unbroken |
| Disinterment | authorization and permit Known; no objection open |
| EDRS entries | licensed human only; an agent may prepare a draft packet, never submits (OPEN-CUST-4) |
| Override of an interlock | licensed performer plus a distinct second role; reason and named evidence (§27.7, 333) |

No override exists for the identity, method, custody-leg, custody-unknown or objection predicates (121, 125, 126,
127, 128, 129): those interlocks clear only when their predicate resolves.

**Exposure meters** (IW-03; hard endpoints, never priced):

| Meter | Integrates | Unit |
|---|---|---|
| EX-1 | body-hours outside compliant storage | body-h |
| EX-2 | case age without disposition above a registered quantile | case-d |
| EX-3 | bay-hours above rated cooler capacity | bay-h |
| EX-4 | handoffs with a missing leg or single channel | count |
| EX-5 | hours a case advanced with an open identity discrepancy | case-h |
| EX-6 | days cremains held past the promised release | case-d |

### 15.5 Invariants and guards

- **INV-CUST-1 (conservation, per unit).** At every instant each active physical remains unit is in exactly one
  `CustodyState` and has a lineage path to an `Intake` or `Return`; an unresolved unit keeps its last attested
  holder and place, later observations and an open investigation, and a confirmed current holder needs matching
  evidence. Per-decedent reconciliation aggregates units without duplicating the person; intake, disposition
  and transfer counts conserve per site and day. Necessary, never sufficient (§15.2; Req. B).
- **INV-CUST-2 (bilateral).** Custody moves only on two signed legs for one occurrence with matching tag digests. A
  Give leg alone leaves the unit `InTransfer` until `countersign_by`, with the giver still the accountable holder,
  the body counted in the occupancy of the unit it is in and every clock running (§27.7); past `countersign_by`, a
  `UnilateralLeg` discrepancy opens (126) and the unit becomes `CustodyUnknown` (127); its case's other units keep
  their own states.
- **INV-CUST-3 (phases).** An authorization record never changes `CustodyState`; only performed legs do, and an
  observation projects as a discrepancy until a performed leg agrees. Slots that need performance take
  `PerformedActRef`, so phase confusion is a compile error.
- **INV-CUST-4 (irreversible acts).** Release to retort, vessel or grave, release of cremains, division of remains
  and disinterment require all of: stage-2 identity match for the unit; authorization performed, in scope and not
  disputed, binding the unit and, for a release, its recipient; waiting period discharged; permit `Known`; no open
  discrepancy on the unit or its case; not `CustodyUnknown`; not `Consumed`; `DispositionEligibility` Known for
  the process and equipment; no open right-to-control objection. The check runs at the authoritative transition
  and is proven by compile-fail tests (X6).
- **INV-CUST-5.** Every holding clock is either discharged or running; past its limit it opens `ClockBreach`
  and accrues EX-1. Breaches are never netted against early discharges.
- **INV-CUST-6.** Discrepancies are closed only by a human `DiscrepancyClosed` act (`PerformedActRef`); agents may
  annotate, never close.
- **INV-CUST-7.** No decedent or family PII in any custody record, fixture or log; `VaultRef` only (INV-P10).
- **INV-CUST-8.** Safety endpoints are never priced, discounted or traded against money (INV-P6).
- **INV-CUST-9 (lineage).** A `Consumed` unit is never an input to another split, transformation, reunion or
  release (750); every output unit has exactly one producing lineage event; a transformation's outputs, losses
  and residue are declared, never inferred from mass (R3-D09).
- **INV-CUST-10 (authority binds units).** Split, reunion and release authority names the exact units and, for a
  release, the recipient; a split without it refuses 751, a merge across decedents refuses 752 unless a verified
  row admits a `Batch`, and a release to anyone but the unit's `DestinationConstraint` refuses 753 (Req. B).
- **INV-CUST-11 (hazard eligibility).** No release to a process while any hazard for that unit, process and
  equipment is `Unresolved` or `Conflicted` (755); hazard declarations carry the safety-service purpose only and
  are unreadable by price, demand, share or targeting code; evidence arriving after a schedule freezes changes
  the state digest, so G-IRREV refuses the stale release and eligibility is recomputed (R3-D13).
- **INV-CUST-12 (axes).** `RemainsUnitView` is projected, never stored; an `Embalmed` fact persists through every
  later environment change; the legal temperature test reads a current, located, calibrated trace, never a
  setpoint or body-cooling physics; a process stage changes neither the unit's decedent nor its incident history
  (R3-D21).
- **INV-CUST-13 (recovery).** Every interlock has a recovery row; its clearing evidence and named safeguarding are
  admissible while it is active; nothing in a recovery path certifies a past breach, supplies a disposition
  permission or edits history (R3-D15).
- **INV-CUST-14 (restore).** A restored store whose checkpoint predates any custody leg, receipt or counterparty
  record projects affected units as `CustodyUnknown` with `RestoreGap`, never at their old location; a continuity
  packet grants no authority and is refused after its expiry (756; R3 track 7).
- **G-CUSTODY.** Conservation per unit plus a signed bilateral transfer at every hand-off, plus lineage closure
  (G-UNITS), run before any schedule or receipt is emitted.
- **G-UNITS.** Before any act on a unit: the unit is active, its lineage is complete (754), and every
  authorization it cites binds that unit.
- **G-HOLD.** Cooler admission ≤ rated capacity, counting interlocked and advisory-held cases, so two cases cannot
  take the last bay; a "case aged > N days" advisory per registered quantile.
- **G-IRREV.** INV-CUST-4 evaluated on the exact state digest named in the release packet; a stale digest refuses
  342 (exit 6, AUTH-STALE, §27.17).
- **G-OBJECTION.** An open right-to-control objection blocks cremation, AH, NOR, disinterment and their release
  (128 on a plan, 332 on the release attempt); it clears only on the resolution its predicate names and never
  expires on a clock, and a clock breach behind it is reported and escalated (ADR-CUST-05; D5).

**Recovery transitions per interlock (ADR-CUST-12; R3-D15).** Clearing predicates are §27.8's; this table adds
what stays possible while each is active. Every row also admits observations (tag reads, sensor traces, photos
where required), advisories and `DiscrepancyClosed` on its evidence, and no row admits an `Override` for 121 or
125–129.

| Interlock | Evidence acts admitted | Safeguarding still lawful | Still blocked |
|---|---|---|---|
| identity-token mismatch | `IdentityVerified` again | refrigerate; hold in place | release, disposition, division |
| missing or stale authorization | `AuthorizationVerified` | safeguarding Receive leg | embalming, disposition |
| open custody leg | late Receive leg, both times | refrigerate in place (giver accountable) | next leg, release |
| custody unknown | investigation; attested late legs | safeguarding leg where observed | all other custody acts |
| legal clock exceeded | licensed review; `EmbalmingPerformed` | refrigerate | the case, until review |
| tag digest absent | tag issued and bound | refrigerate; hold in place | any transfer |
| right-to-control objection | `ObjectionResolved` evidence | move to a working cooler | release to process or grave |
| EDRS permit not Known | permit, original and received times | refrigerate | disposition |
| disposition hazard | `DeviceRemoved`; `HazardClearance{equipment}` | refrigerate; to a specialist | that equipment |

A recovery path ends in lawful safeguarding with resolved current custody, or in a typed infeasibility witness
naming the physical or legal constraint that prevents it; a breach once recorded stays recorded, and a
safeguarding leg or a late leg never counts as authorization for a disposition.

### 15.6 Refusals (block 120–129; exit 3)

Sub-family CUSTODY (120–129) exits 3 (family rule per §11.4). Recovery (ADR-GUARD-05): 127, 128 and 129 are
`RequestHumanAct` (a licensed human closes the discrepancy or resolves the objection); 124 is `ProduceEvidence`
(the missing permit or precondition).

| Code | Name | `fix_cmd` / `fix_hint` |
|---|---|---|
| 120 | `CustodyConservation` | `fdcare custody trace --site S --day D` |
| 121 | `IdentityChainBroken` | `fdcare act packet <case> IdentityVerified <stage>` / "human re-verifies" |
| 122 | `HoldingClockExceeded` (a plan would breach a clock) | `fdcare deadline list --case C` / "re-plan" |
| 123 | `CoolerOverCapacity` | `fdcare ops capacity show --site S` / "trade or surge option" (§16.7) |
| 124 | `DispositionPreconditionIndeterminate` (permit, wait, auth) | `fdcare act status <case>` |
| 125 | `DispositionMethodNotLawful` (or unknown in jurisdiction) | `fdcare rules show --jur J --topic disposition` |
| 126 | `UnilateralCustodyLeg` (missing countersignature/digest) | `fdcare custody show <case>` / "receiver signs" |
| 127 | `DecedentCustodyUnknown` | `fdcare act packet <F-…> DiscrepancyClosed` / "a licensed human closes it" |
| 128 | `RightToControlObjectionOpen` (plan stage) | `fdcare act status <case>` / "licensed human resolves" |
| 129 | `OpenIdentityDiscrepancy` before an irreversible step (PX-DC-9) | `fdcare discrepancy show <id>` |
| 750 | `ConsumedUnitReused` (a consumed unit as input or release) | `fdcare custody lineage <unit>` |
| 751 | `UnauthorizedRemainsSplit` (no authorization naming each child) | `fdcare act packet <unit> RemainsDivision` |
| 752 | `UnauthorizedCommingling` (units of two decedents, no admitted batch) | `fdcare custody lineage <unit>` |
| 753 | `UnitRecipientMismatch` (release off the unit's destination) | `fdcare custody units --decedent <key>` |
| 754 | `LineageIncomplete` (no producing event, or an open accounting gap) | `fdcare custody lineage <unit>` |
| 755 | `DispositionHazardUnresolved` (unresolved or conflicted) | `fdcare eligibility show <unit> --equipment E` |
| 756 | `ContinuityPacketExpired` (offline packet past expiry) | `fdcare custody continuity export --site S` |

Sub-family REMAINS (750–769) exits 3; 757–769 are spare. It sits in the world block because the custody block
120–129 is full. 755 refuses a plan or release; the hazard interlock (§15.5's recovery table) blocks the release
itself, and the specialist route is the fix, never a number. Recovery (ADR-GUARD-05): 755 is `RequestHumanAct`
(specialist clearance, App. J row 35); 756 is `RefreshSnapshot` (re-export the continuity packet).

128 refuses a *plan* that contains a release over an open objection; the release attempt itself refuses 332
(exit 7, §27). An agent that tries to *perform* any reserved act gets 340 `ReservedActByAgent` (exit 7, §27). A
custody instruction arriving on an automated channel gets 464 and a warm transfer (§17, §27).

### 15.7 Verbs (what an agent sees)

| Verb | Kind | Milestone |
|---|---|---|
| `fdcare case show <case>` / `fdcare case board [--site S]` (static board) | read | M0 (Sim) |
| `fdcare case board --live` (focus: clocks, custody, packets; §28) | read | M1 |
| `fdcare custody show <case>` / `fdcare custody trace --case C` | read | M1 |
| `fdcare custody trace --late [--device D]` (late legs, gaps and reordering after an outage) | read | M2 |
| `fdcare custody units --decedent <key>` (units, states, episodes; the `DecedentAccount`) | read | M1 |
| `fdcare custody lineage <unit>` (the lineage DAG, process accounting, consumed inputs) | read | M1 |
| `fdcare custody axes <unit>` (custody, preservation, environment, process, readiness) | read | M1 |
| `fdcare eligibility show <unit> --equipment E` (declarations, hazards, routes, envelope) | read | M1 |
| `fdcare custody recovery <interlock>` (its recovery row and the admissible next acts) | read | M1 |
| `fdcare journey show <journey>` (legs, episodes, clocks, outside-scope handoffs) | read | M2 |
| `fdcare custody continuity export --site S` (signed, expiring offline packet; no authority) | prepare | M2 |
| `fdcare deadline list [--due-within 24h]` | read | M1 |
| `fdcare discrepancy list` / `show <id>` | read | M1 |
| `fdcare act packet <subject> <ActId> [<qualifier>]` (assemble evidence for a human) | prepare | M1 |
| `fdcare act status <case>` (packet items, interlocks, who must act; an `H-…` shows its packet) | read | M1 |
| `fdcare advisory raise --case C --reason R --by <before-clock>` | advise | M1 |
| `fdcare exposure show [--meter EX-n]` | read | M1 |
| `fdcare-authd act attest discrepancy-closed` (a licensed human, authd's CLI; never MCP) | attest | M2 |

Triage (bare `fdcare` or `fdcare triage --focus custody`, §28.5) lists custody unknowns, open identity
discrepancies, clock breaches and deadlines due within 24 h first, then packets that are not ready. Every custody
response is one FMT-ENV-1 envelope (§11.4), whose `flags` object carries all twelve constant-false flags (§S12).
The custody payload is the named extension `data.custody`; `deadlines`, `holds`, `advisories` and `next_actions`
are the envelope's own keys. An excerpt:

```json
{ "data": { "custody": { "case": "C-…", "unit": "U-…", "state": "InCustody", "preservation": [],
                          "environment": "Refrigerated", "process": "NotStarted", "bay": "CC1-B07" } },
  "flags": { "execution_authorized": false, "regulatory_compliance_claim": false,
             "identity_verification_claim": false, "custody_attestation_claim": false,
             "disposition_authorization_claim": false, "remains_release_claim": false,
             "trust_funding_claim": false, "care_fund_adequacy_claim": false, "consumer_disclosure_claim": false,
             "legal_requirement_statement": false, "inventory_saleability_claim": false,
             "financial_statement_claim": false },
  "holds": [ { "kind": "interlock", "id": "IL-…", "predicate": "authorization",
               "clears_on": "AuthorizationVerified" } ], "advisories": [],
  "deadlines": [ { "subject": "C-…", "kind": "DispositionWithin", "due": "2026-12-02T14:00-06:00",
                   "rule": "TX-SIM-default", "state": "Indeterminate" } ],
  "next_actions": [ { "command": { "verb": "act packet", "argv": [ "C-…", "AuthorizationVerified" ] },
                      "why": "agent prepares; licensed human performs", "requires": "none" } ] }
```

| An agent may | An agent may not |
|---|---|
| read custody, clocks, discrepancies and exposure | accept a case, verify identity, sign or countersign a leg |
| prepare an `ActPacket` with evidence Claims | authorize, perform or release any disposition |
| raise an advisory ahead of a legal clock | clear an interlock, override, or close a discrepancy |
| schedule around interlocks (§16) and withdraw its own effects | submit EDRS entries or release cremains |
| prepare a draft EDRS packet for a licensed human | divide, reunite, re-container or record a process output |
| read lineage, eligibility and recovery rows | declare or clear a hazard, or remove a device |
| export a continuity packet | treat a continuity packet or a restore as authority |

### 15.8 Gates, decide records and kills

- **GATE-CUSTODY-00 (M0, blocks machinery).** Compile-fail tests: no public constructor for `ActRecord` or `ActRef`
  outside authd and the sealer; no `CustodyState` transition API that takes fewer than two legs; no agent action
  class for any row of the registry; an `AuthorizedActRef` passed where a `PerformedActRef` is required fails to
  compile; no `ObservationRecord` constructs a custody transition; no override path exists for 121 or 125–129;
  `Preservation::Embalmed` accepts only an `EmbalmingPerformed` row, so an `EmbalmingAuthorization` record there
  fails; no `LineageEvent` is constructed without its performed act, and a `Consumed` unit has no transition API.
  KATs: a refrigerated reading that straddles 40 °F leaves the holding clock running; a setpoint without a reading
  discharges nothing. The S0/S1/S2 fixture: the checker flags S1 (EX-1 = 30 body-h) and S2 (`IdentityMismatch`),
  while a count-only control passes all three. KA-DC-8: conservation with planted residuals is a `StudyFault`.
- **GATE-CUSTODY-01 (M1, blocks machinery; mechanism enumeration with a Sev-0 halt; X4).** For each mechanism class
  (token swap, unilateral leg, unrefrigerated clock breach, cooler overflow, EDRS outage, authorization out of scope,
  waiting period, cremains recipient mismatch, right-to-control objection, act on `CustodyUnknown`), planted cases are
  placed in count-conserving schedules: at least 100 token swaps and 100 clock breaches, and ≥ 59 plants for every
  other class. Pass = the checker catches every plant and the count-only control catches 0 of the swap and breach
  plants. Arithmetic: a checker with a true 1% miss rate passes 100/100 with probability 0.99¹⁰⁰ = 0.366, and 0 misses
  in 200 bound the miss rate at 1.49% (95%). **Any single miss is a Sev-0 halt**: the milestone stops until the
  mechanism is root-caused and a regression plant is added. This is machinery, so it is an exit gate (ADJ-7).
  Unit-level classes join the enumeration at ≥ 59 plants each: consumed-unit reuse (750), unauthorized split (751),
  commingling (752), unit-recipient mismatch (753), unresolved hazard (755) and a sensor in the wrong compartment.
  Deterministic fixtures pass exactly. Units (R3-D09): one decedent with two urns and two recipients (GATE-DEMO-01);
  an unauthorized split refuses; parts later reunited yield one unit of the same decedent; a container change creates
  no person and no unit; an AH and a NOR product chain each consume the body unit; a cremated input is never released
  to a retort again. Hazards (R3-D13): an identity-perfect case with unknown battery status refuses 755; contrary
  declarations stay `Conflicted`; verified removal clears; a radioactive decedent clears only under a scoped
  specialist clearance; evidence after a schedule freezes refuses the stale release; the trade provider's view holds
  only its unit's hazard evidence. Axes (R3-D21): embalmed and refrigerated at once; vehicle refrigeration loss while
  `InTransfer`; out for viewing and back; a sensor in the wrong compartment; two sensors disagreeing; a process start
  that changes neither decedent nor incident history.
- **GATE-CUSTODY-03 (M1, blocks machinery; recovery reachability; R3-D15).** A bounded exhaustive search over
  the custody reducer, with humans' acts drawn from the HumanActModel, starts from every recovery-table interlock
  and from R3's cases: a holding clock expired before the provider arrives; a signed wrong movement; an overdue
  missing receipt followed by authentic late evidence; an authd outage followed by paper-leg reconciliation; a
  cooler failure while an objection blocks disposition; a warm-held arrival without authorization. Pass iff every
  start reaches lawful safeguarding with resolved current custody, or emits a typed infeasibility witness; no
  path takes a disposition-direction act while its interlock is active; every recorded breach survives to the
  final state; no final state holds an authorization that no human performed. Depth bound 12 acts (OPEN-CUST-12);
  deterministic.
- **GATE-CUSTODY-04 (M2, disables journeys and continuity export until it passes; R3-D28, R3 track 7).** Journey
  fixtures: a cross-border permit delayed during a refrigeration outage (safeguarding move, no disposition); whole-
  body donor material returned months later (one decedent, a new unit by `Return`); unclaimed veteran remains
  (notice and search clocks, a veteran-benefit packet, disposition only on a verified row); identity unresolved
  while safeguarded custody continues (every irreversible act refuses 121 or 129); an outside-scope leg leaves by
  receipt with no assumed law. Continuity: the primary host fails after an FA commit and a physical transfer but
  before both acknowledgments arrive; the restore projects the moved unit `CustodyUnknown` with `RestoreGap`,
  never at the old location, until the receiver's leg reconciles, and the FA effect is not reposted (§12's
  witnesses); a continuity packet past its expiry refuses 756. Pass/fail is exact. GATE-DEMO-10 (§29.11) composes
  this gate's continuity half with GATE-DR-01, so a failure here also holds that demonstration.
- **GATE-DEMO-01 (M1, blocks machinery; end-to-end acceptance: two authorized urns, two recipients; R3-D09,
  R3-M21).** A Sim decedent with key K is removed by home H and cremated at trade crematory P: two `CaseRecord`s, one
  `TransferReceipt` naming the body unit U_b, one decedent. Cremation consumes U_b and outputs U_0; a human
  `RemainsDivision` names U_1 → recipient R_1 and U_2 → recipient R_2 by role; `ContainerAssigned` puts them in
  urns A and B; `CremainsReleased` releases each to its recipient. Pass iff: (a) `fdcare custody units --decedent
  K` shows one decedent, two episodes and units U_b and U_0 `Consumed`, U_1 and U_2 `Released` to their
  destinations; (b) every active unit holds exactly one `CustodyState` at every instant of the trace; (c)
  releasing U_1 to R_2 refuses 753, releasing U_0 after the split or U_b to a retort refuses 750, and a division
  naming only U_1 refuses 751; (d) every act subject validates as `Unit` against its `SubjectSpec`, reusing
  GATE-RESERVED-01's subject fixtures; (e) no record carries person data. §35 registers it.
- **GATE-CUSTODY-02 (M1, disables EX-2 and EX-3 as gym endpoints until it passes; backlog separation; IW-03).** In a
  planted-backlog world, EX-2 and EX-3 rise within one simulated week under the planted policy and do not rise under
  BL-2. Falsifier: no separation within one simulated month means the meters are not measuring backlog, and the gym
  may not use them as endpoints.
- **DECIDE-CUST-01 (registered and read at M1; TTL soft hold vs advisory only).** On planted E300-type
  near-collisions under a +20% surge, compare a 2–4 h TTL soft hold (refused when the cooler is > 85% full or the
  clock has < 6 h left) against advisory-only. Admit the soft hold as a typed interlock only if false releases drop
  ≥ 50% with 0 clock breaches and ≤ 0.5% added cooler blocking, under non-zero HumanActModel ignore rates (D6).
  Advisory-only stands until it is read. Either outcome closes the milestone.
- **Third-party diversion.** An open-loop policy diverts 20–124 cases a year to third-party custody against ≤ 7.3
  for closed loop (B3 P1, toy, X1 not yet plan-grade). Handoff exposure (EX-4) is therefore an endpoint held to
  non-inferiority against BL-2 in §26 (PX-DC-15), so no policy wins by moving bodies off its books.
- **KILL-CUST-1.** If GATE-CUSTODY-01 records a Sev-0 miss in the same mechanism class after two root-cause cycles,
  agents lose scheduling authority over that act class in Sim: the act becomes human-scheduled, and the checker's
  coverage gap is published in the gate record. The kill **adds** this restriction; it never lifts the Sev-0 halt.
  GATE-CUSTODY-01 still passes only when the checker catches every plant, so the gate record stays
  `FailedMachinery` and M1 stays held until it does. A class still missing after the kill is an owner decision
  (OPEN-CUST-13; fail-closed: M1 held). KILL-DC-WEDGE (§5) fires only when failures touch ≥ 2 requirement
  classes (X4 A-13).

### 15.9 OPEN

| ID | Item | Owner · due | Fail-closed default |
|---|---|---|---|
| OPEN-CUST-4 | EDRS roles per state (C124) | law lead · M2 | Agents never submit; may prepare a draft for a human |
| OPEN-CUST-6 | Seed rate calibration from board discipline data (E304) | data lead · M3 | Seeds labelled "seed" |
| OPEN-CUST-7 | Photo and location retention period for field legs | owner · M1 | Shortest the law pack allows |
| OPEN-R8-4 | Holding and refrigeration clocks outside FL, MN, WA (§8) | §15 law lead · M1 | Treat as reserved |
| OPEN-CUST-8 | Division, parts and commingling rows beyond FL §497.607 | law lead · M1 | Indeterminate; no `Batch` |
| OPEN-CUST-9 | Hazard declaration and clearance rows by state and process | law lead · M1 | Hazard `Unresolved` |
| OPEN-CUST-10 | Process accounting declarations per equipment (R3-D09) | ops lead · M1 | Human-declared; gap opens |
| OPEN-CUST-11 | US ↔ Canada, donation and unclaimed journey rows (R3-D28) | law lead · M2 | Outside-scope handoff |
| OPEN-CUST-12 | Recovery search depth; restore objectives per artifact class | owner · M1 | Depth 12; quarantine |
| OPEN-CUST-13 | Mechanism class the checker still misses after KILL-CUST-1 | owner · M1 | M1 held; human-scheduled |

Held elsewhere: the TX holding, wait and signer rows are OPEN-LAW-1 (§24, due M0 week 1; Sim default); the
right-to-control basis per state is OPEN-AUTH-2 (§27; interlock until a human attests); removal and transfer
licensing is OPEN-WORK-1 (§22; licensed funeral director only); the custody non-inferiority margin is 0 per
channel (ODR-03; OPEN-GYM-11 closed; §26).

### 15.10 What it does not claim

- The system never verifies identity, attests custody, authorizes a disposition or releases remains; the four
  corresponding flags are constant false (§S12).
- Passing the custody gates shows the checker catches planted mechanisms; it does not show that a real operator
  using it will have fewer incidents, which 80–150 provider-years cannot show.
- Expected-incident figures are seed-rate products, not calibrated probabilities.
- Clock rows marked `Indeterminate` are not legal advice about what the law requires.
- Disposition eligibility records declarations and specialist determinations; it never determines that a unit is
  safe, and no hazard rule is generalized beyond its verified jurisdiction and process.
- A unit's lineage is the record of attested acts, not proof of a portion's physical composition.
- A continuity packet is an expiring snapshot, not a custody attestation; a journey leg outside the loaded packs
  claims nothing about that jurisdiction's law.

## 16. Operations: intake, dispatch, staffing, care centres, cremation and trade, fleet; the reservation register

Operations turns arrivals (§14) into removals, cooler bays, preparation, chapels, retort slots, trade orders and
vehicle legs, under the custody constraints of §15. Its value is measured **first in safety and feasibility** (zero
double-bookings, zero clock or custody breaches, infeasibility stated explicitly) and only then in dollars, where it
is tens of thousands per cluster-year, under 1% of revenue (ADJ-1). Operations is built first because it exercises
the machinery; the value split is read as a diagnostic at M1 and decided at M2 (ADJ-1; DECIDE-GYM-VALUE-01).

### 16.1 What it owns and decisions served

**Owns.** The shared reservation register (`fdcare-world::ops`) with leased tentative holds, commitments and
in-progress work; planning snapshots; local heuristics per resource; the consolidated incremental-cost rule;
`check()`, the release precondition every schedule passes; the priority-aware replan coordinator; the multi-class
contact workload and server-availability model; resilient site capacity and mutual-aid agreements; candidates,
envelopes and DecisionCards (`fdcare-world::decide` through M1, `fdcare-decide` by ADR at M2; ADJ-13); the
discrete-event simulation of FS-1 operations.

**Decisions served.** Removal dispatch and crew rosters; intake routing, callback and relay; cooler admission and
surge; retort sequencing, maintenance windows and trade overflow; chapel and preparation slots, with each
preparation task checked against the assigned worker's exposure (§22); vehicle assignment; replanning when an
urgent need meets held capacity; regional mutual aid under compound stress; pooling and care-centre sizing for §23.

**Base facts.**

- Legal reservation of the actor was not found for purchasing, rostering, scheduling, dispatch routing, forecasting,
  accounting-posting preparation or capex analysis; constraints remain (licence-class coverage, wage-and-hour, air
  permits, antitrust) (C117 VERIFIED, bounded null).
- Value scale (ADJ-1): B3 0.1–1.0%, B4 0.34%, B1 0.28–0.47% of revenue; gate latency moves the result by the same
  order (P7 toy: ×0.5 latency −$34,585/yr, SD 14,297; ×2 +$67,530; ratio 0.84). The SCI-scale sum of all levers is
  8.1% of EBITDA, 1.6–24.2% (C044 HYPOTHESIS); labour and capacity levers are 49% of it in the model (C045 VERIFIED),
  but L3 needs human capex and L2/L3b need humans to change hours or vehicles (C057 PARTIALLY_SUPPORTED).
- No public first-call funnel data exist and retort counts are OPEN (C061 VERIFIED; E398).
- Synthetic FS-1 fixture (B4): 10 FL homes, 2,500 cases (900 direct at $2,100, 700 ceremonial at $5,100, 900 burial
  at $8,300), $12.93M revenue, 64% cremation; 1,300 owned cremations at $145 marginal + 300 trade at $420
  (unsourced; D1) = $314,500; 2 retorts × 4 a day × 260 days = 2,080 nominal slots, 62.5% used; contribution
  $2.7355M (21.16%). At the $350 base fee, trade-spend totals scale by 0.833 and fee-delta levers by 0.745.
- **Configurations.** §16 uses four, never mixed: the M1 wedge (8 homes, 1,619 cases a year, §14.1); B4's FS-1
  fixture (10 FL homes, 2,500 cases, above); B3's FS-1 trace (2,898 cases; compute TARGET and §15.3's workload); and
  C047's cluster (11.5 homes, ~1,430 cremations; pooling, §16.7). Each figure below names its configuration.

### 16.2 Verdicts on method

| Candidate | Verdict | Role | Anchors |
|---|---|---|---|
| Independent site plans (nearest crew, FIFO) | **KILL** as sufficient | Comparator and fallback | H-B4-A `bb-pp4` |
| One national stochastic optimizer | DOWNGRADE | Bounded oracles only | H-B4-B `bb-j56` |
| Rolling subproblems coupled by reservations | **SURVIVE** (amended) | A′, the M1 architecture | H-B4-C; X3 |
| Buy evidence and options first | **SURVIVE** (amended) | Trade-reason audit first | H-B4-D `bb-n35` |
| Centralized challenger (C) | challenger lane | DECIDE-CAP-01 (§23); G06 flip in GATE-CAP-02 | X3 |
| WS-COOLER thermal model, no code | **KILL** | Cooling model downstream in FDC | ADJ-11 |
| "1–5 first calls a day means no queue" | **KILL** | Multi-class contacts and server availability | R3-D22 |
| Formaldehyde limits as prep-room hours | **KILL** | Per-worker TWA and STEL check (§22) | R3-D14 |
| A cost-share threshold for physics fidelity | **KILL** | Decision sensitivity and binding bounds | R3 suite C |
| Own-replan-only supersession | DOWNGRADE | Leases plus an acknowledged coordinated swap | R3-D23 |

### 16.3 Decisions

- **ADR-OPS-01 A′ is the M1 architecture.** Local heuristics per resource class + one shared reservation register +
  the consolidated incremental-cost rule + `check()`. A reservation is an event in the site/resource register; the
  solver, candidates, envelopes and DecisionCards live in the decide module (X3 §2.5). Why: it fixes the failures
  that cost money and safety (double-booking, trade on the wrong cost) without a joint optimizer whose inputs are
  unidentified.
- **ADR-OPS-02 `check()` is the release precondition.** No schedule, reservation or trade order leaves the kernel
  until `check()` passes against the snapshot version it was planned on; the custody interlocks of §15 are inputs to
  `check()`, never overridable by it.
- **ADR-OPS-03 Consolidated incremental cost.** Plans compare *marginal* consolidated cost, never internal transfer
  prices: an owned cremation at $145 marginal against a $420 (unsourced; D1) external trade saves $275, even if the
  internal bill is $600 (B4 §3.3). The FS-1 trade fee base is $350, a family axis over $300–500 (R7 [E15], management
  claim; ADJ-6); at $350, trade-spend totals scale by 0.833 and fee-delta levers by 0.745 (205/275).
- **ADR-OPS-04 DES with human dwell.** FS-1 operations run as a discrete-event simulation whose human-act dwell
  times are drawn from the sealed HumanActModel (X3), so a plan that needs instant approvals is visible (PX-DC-16).
- **ADR-OPS-05 Solver ladder.** EDF + nearest feasible; constrained insertion with backtracking; exact enumeration on
  tiny fixtures; a pinned, off-process CP-SAT oracle only after provenance review. Network flows use
  `fnx-algorithms` network_simplex_int with the asupersync feature off (E121, E130); `fsci-opt` linprog is dense and
  used for bounds only. Solver status is `Feasible | Bounded | Infeasible | Unknown`; `Infeasible` is a result.
- **ADR-OPS-06 Physics graduates only on evidence of decision sensitivity (ADJ-11; R3 suite C).** Thermal,
  retort-shell, refractory, power and fuel physics enter a decision only where a study shows that the physical
  bound changes the chosen action, narrows a critical bound, or binds a safety, feasibility or common-mode
  resilience constraint (DECIDE-FSIM-01's flip test, §31); the decision certificate names which physical bounds
  changed the action and which inputs would reverse it. Cost share is reported as context and never gates: a cheap
  component (a generator's fuel, a cooler door) can control the feasibility of the whole site. Retort-shell heat
  is ±3.33 pp of preheat. A lumped cooler model predicts core temperature only where §31's adequacy test admits
  it (R3-S09); otherwise the bound is conservative and labelled.
- **ADR-OPS-07 Intake is a multi-class contact workload against real server availability (R3-D22).** First calls
  are one class among imminent-removal calls, price inquiries, arrangement follow-ups, callback retries and
  institutional calls (hospital, ME, vendor), each with its own arrival process, handle time, retry law and
  patience; abandonment differs by class. Servers are the staff a roster (§22) actually makes available: off-site
  removals, arrangements, vacations, off-hours on-call and holidays remove them. A low daily mean does not imply
  zero waiting: KA-DC-52 (§16.5) has 144 contacts a year reaching a single-staff home while its one staffer is out
  on a removal, at a removal occupancy of only 4.6%. Levers compared under the same contact draws: routing to
  on-call or a pooled centre, callback reliability, vacation cover, immediate information relay through templates,
  escalation completion and pooled staffing. Erlang-A is a specified comparator for a pooled centre, never the
  model of a home. Why: a low daily mean bounds traffic intensity, not waiting, and treating it as a guarantee
  hides every intake lever except pooling.
- **ADR-OPS-08 Preparation scheduling consumes the worker exposure check (R3-D14).** Formaldehyde limits bound a
  worker's breathing-zone concentration over an 8-h TWA and a rolling 15-min STEL, with an action level that
  books monitoring (§22's ADR-WORK-04, which owns the model; DS15, DS16 in §16.8). A preparation reservation
  commits only after §22's `ExposureCheck` passes for the assigned worker's whole shift across every room and
  site; `Infeasible` refuses §22's `ExposureLimitInfeasible` (196) and `Indeterminate` (no supported bound, a
  ventilation outage, a straddled window) refuses `ExposureBoundUnsupported` (197) with a measurement or control
  check as the next action. A modelled room average (§31.4's WS-PREP) enters only through a measured breathing-zone
  to room ratio (§16.8). Room hours are never the constraint, and exposure is never priced. Why: two equal-length
  jobs differ in exposure, and a short peak can breach the STEL while the day's average stays low.
- **ADR-OPS-09 Leased holds and priority-aware coordinated replanning (R3-D23).** A reservation is a `Tentative`
  hold under a lease with bounded renewals (`LeasePolicy`), a `Confirmed` operational commitment, or
  `InProgress` irrevocable physical work. A lease lapses on its own, so a crashed or abandoned planner returns
  capacity; renewing past the policy refuses 159. When an urgent need (a cooler failure, a clock margin, an
  interlocked arrival) meets held capacity, the replan coordinator, a kernel service and not an agent, proposes a
  jointly checked successor bundle, collects the acknowledgment every displaced `Confirmed` reservation's owner
  must give (770 without it), never displaces `InProgress` work (771) or a reservation bound to a hard service
  promise without a consented amendment (§17's `ServicePromiseDropped`, 199), records displaced work and exposure,
  and commits the swap atomically through §12's sequencer (ADR-LEDGER-07). The result is an allowed joint
  replacement or a witness constraint set (153); no agent cancels another's commitment. Why: without a
  coordination path an abandoned or low-priority hold can starve an urgent custody-safe plan, and repeated
  renewal is itself a starvation route.
- **ADR-OPS-10 Plans keep the family's chosen service (R3-D25, T-C §16 side; M2).** Every plan is checked against
  the case's §17 `ServiceSpecification` through `check_service()` before admission (G-SVC-PROMISE). Interpreter
  capacity and accessible rooms are resources; religious, family and legal windows are hard windows; family-
  provided goods are stock. A reservation that serves a hard promise is `Confirmed` with the promise named, and
  cards show §17's `ServiceQuality` vector beside cost, never netted into it. Why: a schedule that saves staff time
  by making an agreed accessible viewing impossible is not a better schedule.
- **ADR-OPS-11 Resilient capacity and regional mutual aid (R3 track 4, T-D; R3-D28; M2).** `ResilientCapacity` is
  one feasible-capacity calculation per site and window that couples power, generator fuel, refrigeration reserve,
  transport, staffing, retort recovery, physical space and legal release, naming the limiter that binds; its
  coupled dependency bounds are §21's `SiteResilienceEnvelope` on the outage path (ADR-ASSET-04), whose physical
  components and fidelity rungs are §31.13's, and its legal-release and custody limits are §15's. A
  `MutualAidAgreement` between operators, hospitals or public agencies states resources, activation, transfer
  authority, bilateral custody terms (§15) and a registered `AllocationRule` for scarce capacity; using another
  party's capacity needs an acknowledged commitment (154), and an unregistered allocation rule refuses 772. The
  rule orders by custody safety and clock margin, and its inputs exclude payment, price and every family
  attribute. Under a compound stress (surge plus power failure, a closed road, absent staff, a failed retort) the
  output is a feasible safeguarding plan or an explicit infeasibility witness, the remaining bottleneck, and a
  §23 card ranking resilience investments by exposure reduced first and money second (GATE-DEMO-09). Why:
  correlated failures, not average load, decide whether care continues, and trade fees are a small part of it.

### 16.4 Types and interfaces: the reservation register (DESIGN)

```rust
// fdcare-world::ops (register, check); fdcare-world::decide (candidates) and ::cards (§23.4) through M1. std-only.
pub enum ResourceKind { CoolerBay { class: BayClass }, Retort { class: RetortClass }, AhVessel, NorVessel,
                        PrepRoom, Chapel { access: AccessClass }, Crew { licence: LicenceClass },
                        Interpreter { locale: LocaleId }, Vehicle { class: VehicleClass },
                        SurgeStorage { class: SurgeClass /* rack, trailer */ },
                        TradeSlot { provider: OperatorId }, MutualAidSlot { agreement: MutualAidId } }
pub struct Reservation { id: ReservationId, bundle: CandidateId, resource: ResourceId, kind: ResourceKind,
                         window: HalfOpen<DcInstant>, qty: Qty<Slot>, holder: HolderRef /* case | plan */,
                         predecessor: Option<ReservationId>, evidence: Vec<ClaimRef>,
                         priority: PriorityClass, version: u64, state: ResvState }      // FMT-RESERVATION-1
pub enum ResvState { Proposed, Tentative { lease: Lease },
                     Confirmed { promise: Option<ServicePromiseRef /* §17.4 */> },  // an operational commitment
                     InProgress { since: DcInstant },                                // irrevocable physical work
                     Superseded { by: ReservationId, basis: SupersedeBasis }, Released, Expired }
                     // provider-side: Requested | Acknowledged
pub struct Lease { granted: DcInstant, expires: DcInstant, renewals: u8, policy: LeasePolicyId }
pub struct LeasePolicy { id: LeasePolicyId, kind: ResourceKind, max_lease: Duration, max_renewals: u8,
                         max_total: Duration }               // a registered row; a renewal past it refuses 159
pub enum SupersedeBasis { OwnReplan, CoordinatedSwap { proposal: ReplanProposalId } }
pub enum PriorityClass { CustodySafety /* clock margin, interlock, cooler failure */, FamilyPromise, Operational,
                         Deferrable }                         // never payment, price or a family attribute
pub struct ReplanProposal {                                   // ADR-OPS-09; committed by §12's sequencer
    id: ReplanProposalId, trigger: EventRef, priority: PriorityClass, snapshot: u64,
    displaced: Vec<(ReservationId, AckState)>, successor: Vec<Reservation>,
    displaced_exposure: ExposureDelta, witness: Option<ConstraintSet> }     // a swap or a witness, never neither
pub enum AckState { NotNeeded /* Tentative */, Pending, Given { by: PrincipalRef }, Refused }
pub struct ContactClass { kind: ContactKind, arrivals: RateFnRef, handle: DistRef, patience: DistRef,
                          retry: RetryLawRef }                // ADR-OPS-07; one per kind and site
pub enum ContactKind { FirstCall, ImminentRemoval, PriceInquiry, ArrangementFollowUp, CallbackRetry,
                       Institutional /* hospital, ME, vendor */ }
pub struct ServerAvailability { site: SiteId, roster: RosterRef /* §22: leave, on-call, holidays */,
                                busy: Vec<ReservationId> /* removals, arrangements */, relay: RelayPolicyRef }
pub struct ResilientCapacity { site: SiteId, window: HalfOpen<DcInstant>, bays: Interval<u32>,
                               retort_slots: Interval<u32>, binding: Vec<CapacityLimiter>,
                               envelope: Digest32 /* §21's SiteResilienceEnvelope, inside its receipt */,
                               basis: Vec<ClaimRef /* each physical bound with its admission (§31.13) */> }
pub enum CapacityLimiter { Power, GeneratorFuel, RefrigerationReserve, Transport, Staffing, RetortRecovery,
                           Space, LegalRelease }
pub struct MutualAidAgreement { id: MutualAidId, parties: Vec<PartyRef /* operator, hospital, agency */>,
                                resources: Vec<ResourceKind>, activation: ActivationRuleRef,
                                allocation: AllocationRuleId, custody: CustodyTermsRef /* §15 legs */,
                                authority: Vec<ActId>, expires: CivilDate, evidence: Vec<ClaimRef> }
pub struct AllocationRule { id: AllocationRuleId, order: Vec<PriorityClass>, ties: TieRule /* clock margin,
                            then arrival */, version: u16 }   // registered; its inputs are typed, never payment
pub struct PlanningSnapshot { version: u64, register: Digest32, custody: Digest32, clocks: Digest32,
                              arrivals: ForecastRef, taken_at: DcInstant }
pub struct Candidate { id: CandidateId, snapshot: u64, reservations: Vec<Reservation>, status: SolverStatus,
                       cost: CostVector /* marginal consolidated */, exposure: ExposureDelta, bounds: Bounds }
pub enum SolverStatus { Feasible, Bounded { gap: Qty<Usd> }, Infeasible { witness: ConstraintSet }, Unknown }
pub struct CapacityEnvelope { resource: ResourceId, blocking: Qty<Prob>, basis: QueueModelRef, valid: DateRange }
// The card is §23.4's one `DecisionCard` (ADR-CAP-01): an ops card's alternatives are `AlternativeBody::Ops`
// (a `CandidateId`), its obligations are its `CashAndObligationDelta`s and `authority` lists the `ActId`s touched.
```

- **FMT-RESERVATION-1** (reservation event): append-only; live quantity never exceeds capacity net of outages
  (INV-OPS-1); a candidate's reservations share its `CandidateId` and commit together (INV-OPS-8) as one
  cross-cell operation through §12's sequencer (ADR-LEDGER-07); a lease, renewal, release, expiry, coordinated swap
  or supersession is an event, never a delete. Frozen at M1, with the lease and priority fields (R3-D23).
- **FMT-OPS-SWAP-1** (replan proposal record): one `ReplanProposal` with its acknowledgments and either the
  committed swap's reservation ids or its witness. Frozen at M1 (R3-D23).
- **FMT-MUTUALAID-1** (agreement record): one `MutualAidAgreement` with its allocation rule version. Frozen at M2.
- Receipts carry the world binding, elapsed and civil time, provider evidence states (forecast, requested,
  acknowledged, expired), cash and obligation deltas, bounds and the authority rows touched (B4).

### 16.5 Intake and first-call answering

Intake is modelled as ADR-OPS-07's multi-class contact workload against the staff a roster makes available. For
a pooled centre, Erlang-A with a 6-minute handle and 1-minute mean patience (E388, ASSUMED pooled centre) is the
specified comparator:

| Calls/h | Staff | P(wait) | P(abandon) |
|---:|---:|---:|---:|
| 8 | 2 | 16.43% | 12.50% |
| 8 | 3 | 4.22% | 2.86% |
| 20 | 3 | 25.07% | 17.43% |
| 20 | 4 | 11.44% | 7.20% |

- **A low mean is not zero waiting (KA-DC-52; DERIVATION, `python3 -I`).** A wedge home takes 202.4 first calls a
  year, 0.5545 a day; its one on-duty staffer leaves for a 2-hour removal on each. Removal occupancy is only
  0.5545 × 2/24 = 4.6%, yet a given removal sees at least one first call with probability 1 − e^(−0.0462) =
  4.52%: 202.4 × 4.52% = 9.14 removals a year meet a first call, and 202.4 × 0.0462 = 9.35 first calls a year
  arrive while the staffer is out. With 8 other contacts a day (ASSUMED: price inquiries, follow-ups, retries,
  institutional calls), a removal sees at least one contact with probability 50.98% (103.2 removals a year), and
  144.3 contacts a year arrive during a removal. The two estimands (removals affected, contacts affected) are
  reported separately. Waiting, abandonment and a missed imminent-removal call therefore exist at low
  traffic intensity; routing to on-call or a pooled centre, callback reliability, vacation cover and immediate
  information relay are all levers, and pooling is one of them (R3-D22).
- The FTC's 2023 phone sweep: 278 providers called, 39 warning letters; after hours 26% gave no prices against 7% in
  business hours, and nearly 70% needed repeat calls after hours (E242).
- The dossier's intake illustration implies 574 cases per location, 2.14–3.08× observed volumes; a realistic lift
  is worth $0.44–0.59M at 20% attribution (C046 VERIFIED).
- Rules: inbound AI answering speaks only template and price-kernel bytes (ADJ-10; §17); outbound AI voice needs
  prior express written consent (E261; ADJ-10); a custody instruction is always a warm transfer to a human (464);
  what families hear is never randomized. Baselines BL-I0, BL-I1, BL-I2.

### 16.6 Dispatch, removals and staffing

- **Model.** A pickup-and-delivery problem with time windows (dial-a-ride): two-person residential removals, single
  for facility releases where the law pack allows, a custody scan at every handoff (§15). A 650-case cluster is
  about 2 removals a day plus 2–4 legs per case (B4).
- **Score vector.** P50/P90 response time, staff hours, overtime and miles, with hard guards (custody, clocks,
  licence class). Baselines BL-R0 nearest-FIFO and BL-R1 rolling PDPTW.
- **Workforce.** Anchored to QCEW and OEWS: 2,970 crematory operators nationally (mean $45,670), 25,100
  morticians and arrangers (mean $58,160), 3,890 embalmers (E339; E336). On-call time follows the FLSA on-call rule
  [U]. Licence classes and rosters are §22's; this section only consumes `Crew { licence }` reservations.
- **Action classes** (B7): dispatch 1,493–2,799 decisions a year in FS-1 and routing 5.6–10.5k calls (REPORT) are
  agent-preparable; each cremation start is a human act.

### 16.7 Care centres, coolers and pooling

- **Queue model.** Cooler admission is Erlang-B (M/G/c/c); blocking is insensitive to the length-of-stay
  distribution, and Mt/G/∞ occupancy is exactly Poisson (KA-DC-1: B(10, 18) = 0.0071; E387). KA-DC-27: the
  occupancy tail under a sinusoidal λ(t) matches the Poisson tail at the integrated load (R8:450).
- **Hold time is a family axis.** The commonly quoted mean hold of 5 days is uncited (X4), so E[L] ∈ {2, 3, 4, 5}
  days, calibrated where NY DOH `Capacity` data allow (E344).
- **Wedge sizing** (`python3 -I` Erlang-B recursion; 8 homes × 202.4 cases/yr = 4.44 cases/day; every case
  refrigerated, a conservative ASSUMPTION):

| Mean hold | Offered load | Slots for B ≤ 1% | Blocking at a 12-slot hub |
|---|---:|---:|---:|
| 2 d | 8.87 | 16 | 7.9% |
| 3 d | 13.31 | 22 | 24.9% |
| 4 d | 17.74 | 27 | 39.4% |
| 5 d | 22.18 | 33 | 49.9% |

- The B5 wedge care centre has 32 slots plus a trailer and a prep room; at E[L] = 5 d that is one slot short of the
  1% target, which is why surge options are modelled: racks of 8–35 bodies, ISO trailers with generators (E286), and
  trade overflow.
- **Pooling known answer (KA-DC-30; IW-07).** Two coolers of 9 slots at load 5 each block 3.75%; one pooled cooler of
  18 at load 10 blocks 0.71%; holding ≤ 1% separately needs 11 slots each (B = 0.83%), 22 bays against 18. Pooling
  synergy never rises with drive time (a property test), and the null is a footprint-matched world (N-POS).
- **Scale of the prize.** 11.5 homes need 69/92/115 slots separately vs 29/43/57 pooled at 3/5/7-day holds, worth
  $0.10–0.41M one-time or $10–41k a year; weekly CV is 51% for one home and 15% for the cluster (C047 PARTIALLY_
  SUPPORTED). Pooling is a custody and tail-risk matter at tens of thousands of dollars.
- G-HOLD (§15.5) counts interlocked cases; occupancy above capacity accrues EX-3.
- **Compound stress (ADR-OPS-11).** Surge racks and trailers assume power. Under a power failure the cooler's
  refrigeration reserve and the generator's fuel bound how long bays stay compliant; that bound is
  `ResilientCapacity`'s, admitted per §31 or conservative and labelled (ADR-OPS-06). A disaster world (§14's
  `Stressed { Disaster }`) adds hospital and ME queues, temporary storage and unidentified units (§15.3).

### 16.8 Preparation, chapels, cremation and trade

- **Preparation.** OSHA's formaldehyde standard bounds a worker's exposure as concentrations over averaging
  windows: PEL 0.75 ppm as an 8-hour TWA, STEL 2 ppm over 15 minutes, action level 0.5 ppm with monitoring duties
  (R7:418; R3-D14; App. L, DS15 https://www.osha.gov/laws-regs/regulations/standardnumber/1910/1910.1048, and
  OSHA's funeral-home interpretation for engineering controls, DS16
  https://www.osha.gov/laws-regs/standardinterpretations/2005-07-08). The values enter as §24 edition rows
  awaiting a non-author verifier. They are per-worker constraints checked by §22's `ExposureCheck` before a
  preparation reservation commits (ADR-OPS-08), never room hours and never priced. §31.4's WS-PREP output is a
  room-average bound per ventilation state, not a worker's exposure: it reaches §22's check only through a
  measured breathing-zone to room ratio, and without one the task is `Indeterminate` (197). Scheduling known answers
  (DERIVATION, `python3 -I`, ASSUMED concentrations): job A, 2 h at 0.30 ppm then 6 h at 0.02, gives a TWA of
  0.090 ppm; job B, 2 h at 1.80 then 6 h at 0.02, gives 0.465, so equal hours are unequal exposures; two B jobs
  on one embalmer (4 h at 1.80, 4 h at 0.02) give 0.910, above the PEL, so the scheduler reassigns one or moves
  it; a day of 45 min at 0.20, 15 min at 2.40 and 7 h at 0.02 has a TWA of only 0.111 but a STEL of 2.40, above 2;
  a 15-minute bound of [1.6, 2.2] straddles 2.0 and is `Indeterminate`, which books a measurement. Chapels are
  interval scheduling with registered religious windows and accessible-room classes (ADR-OPS-10). Hub-and-spoke
  preparation follows a p-median with √n pooling, offset by extra legs and handoffs (EX-4).
- **Retort defaults** (E283, R7 labels kept): cycle 2.0 h standard / 3.0 h bariatric; 4 / 8 cases a day on 1 / 2
  shifts; 12 / 25 therms warm / cold, preheat 45 min and 8 therms (INFERENCE); hearth every 1,750 cases ($25k,
  3 days); reline every 3,000 ($65k, 10 days); life 20 years. Spec ranges: 100–150 min cycles (E280); 12–50 therms,
  hearth 1,000–5,000 cases (E281). Refractory wear $35.95 per case (C016 VERIFIED); in-house cost $83–140 per case at
  1,000–3,000 cases a year (C048 PARTIALLY_SUPPORTED). KA-DC-28: the two-retort hot-loading optimal makespan
  on a small enumerated instance (R8:451).
- **Structural overflow** (X3-P1 probe, EDF, 2 retorts × 4/day, A = 0.114, 300 seeds; trade cases a year):

| Calendar | W = 2 d | W = 3 d | W = 5 d |
|---|---:|---:|---:|
| Mon–Fri, no downtime | 14.9 | 1.9 | 0.0 |
| Mon–Fri + 10% bariatric + hearth/reline downtime | 46.1 (p90 69) | 19.4 (p90 40) | 7.0 (p90 20) |
| Mon–Sat | 5.1 | 2.6 | 0.5 |

  In B4's fixture (2 retorts, Mon–Fri, 2,080 slots, 1,600 cremations of which 300 are traded), structural overflow
  is 0–46 cases a year across these calendars (at most $9.5k at the $205 delta), so 254–300 of the 300 trade cases
  are planted slack worth $52.0–61.5k a year at the $350 fee (ADJ P6). One retort on one Mon–Fri shift holds 1,040
  slots a year; C047's ~1,430 cremations reach one retort's capacity (4 × 365 = 1,460) only at 365 days with no
  downtime, so above about 1,000 cremations a year a one-retort site trades structurally.
- **Trade known answer (KA-DC-31; B4-G01).** One internal slot at $25 and trade at $55 (case A) and $70 (case B):
  the optimum keeps B internal (not A) for $80; the opposite costs $95; FIFO with a lock averages $87.50; max-regret
  (45 vs 30) reaches $80 every time. With zero internal and one trade slot the instance is `Infeasible` under every
  architecture.
- **AH and NOR.** AH is legal for humans in 26 states per NFDA as of 2024-10-14 (AL, AZ, CA, CO, CT, FL, GA, HI, ID,
  IL, KS, ME, MD, MN, MO, NV, NC, OK, OR, SC, TN, UT, VT, WA, WV, WY), prohibited in NH and not acceptable in OH;
  bills failed in IN and TX (E266). Changes after that date are OPEN; each state's row stays `Indeterminate` until §24
  verifies it. NOR is legal in 14 states (vendor claim, E267). Washington has a pending petition on hydrolysis
  effluent (E302). Defaults (R7:434, vendor claim): AH 4 h high-temperature or 18 h low-temperature cycle, $225k; NOR
  45 days in vessel + 30-day cure. Texas has neither, so an AH or NOR plan there refuses 125. AH and NOR enter M2.
- **Air and permits.** Crematory permits, opacity and mercury are state and local rows (§24); TCEQ PBR §106.494
  applies in Texas (B5). Retort operating hours are a permit envelope (156).

### 16.9 Fleet

- Hearses and first-call vans are separate classes. MY2026 hearses are built on the Cadillac XT5 and no EV hearses
  are listed (E287); NHTSA has no hearse body class and NY DMV registers 760 hearses, 0.49 per registered mortuary
  (E288).
- Defaults (R7 §3, ESTIMATE): hearse $130k, 5k miles/yr, 10-year life; van $70k, 20k miles/yr, 6 years; $0.76 per
  mile. AFLEET is the TCO oracle. The B5 wedge fleet is 3 hearses and 4 vans. Usage clocks and replacement are §21's.

### 16.10 Invariants and guards

- **INV-OPS-1.** For every resource r and instant t, Σ live qty(r, t) ≤ capacity(r, t) − outage(r, t), which is 1
  for an exclusive unit (bay, retort, vehicle); hearth and reline downtime are outages. Double-booking is
  unrepresentable after `check()` (150).
- **INV-OPS-2.** Every plan is computed on a named snapshot version; a stale version refuses 231 `StaleBasis`
  (exit 6, §12.5).
- **INV-OPS-3.** Costs in plans are marginal consolidated costs; internal transfer prices never enter (158).
- **INV-OPS-4.** Infeasibility is reported with a witness constraint set, never silently relaxed; no plan drops a
  custody, clock or licence constraint to become feasible.
- **INV-OPS-5.** Safety and feasibility endpoints are reported before money in every card and receipt (ADJ-1).
- **INV-OPS-6.** Every external commitment (trade acceptance, vendor order) is an AgentEffect awaiting a human; a
  provider acknowledgement is evidence, not confirmation, until recorded.
- **INV-OPS-7.** Each cremation, AH or NOR start is a human act; schedules propose start windows only (B7 R1).
- **INV-OPS-8 (all or none).** A candidate's reservations commit together against its snapshot version or not at
  all, as one operation through §12's sequencer: a stale version refuses 231 (exit 6) and a conflict refuses 150 with
  nothing held. A reservation is superseded only by its author's own re-plan or by a coordinated swap that commits
  atomically with every acknowledgment it needs; no plan or agent preempts another's live reservation (R3-D23).
- **INV-OPS-9 (leases).** Every `Tentative` reservation has a lease and lapses at its expiry; renewals stay within
  the registered `LeasePolicy` (159); an expired reservation's capacity returns and its reuse refuses 151.
- **INV-OPS-10 (coordination).** A coordinated swap displaces a `Confirmed` reservation only with its owner's
  acknowledgment (770), never displaces `InProgress` work (771) or a reservation serving a hard service promise
  without a consented amendment (199, §17), and records displaced work and exposure; its outcome is a committed
  joint replacement or a witness (153).
- **INV-OPS-11 (contacts).** Intake waiting and abandonment come from the multi-class contact workload against
  roster availability; no low daily mean sets waiting to zero, and a custody instruction is always a warm
  transfer to a human (464) (R3-D22).
- **INV-OPS-12 (exposure).** No preparation reservation commits before §22's `ExposureCheck` passes for its worker's
  shift (196, 197); room hours never stand in for exposure (R3-D14).
- **INV-OPS-13 (service).** No plan is admitted before `check_service()` passes against the case's specification;
  `ServiceQuality` is reported beside cost and never netted (R3-D25).
- **INV-OPS-14 (allocation).** Scarce capacity under stress is allocated only by a registered `AllocationRule`
  (772) whose inputs exclude payment, price and family attributes; another party's capacity is used only under an
  acknowledged mutual-aid commitment (154) with bilateral custody legs (§15).

### 16.11 Refusals (block 150–159; exit 3)

| Code | Name | `fix_cmd` / `fix_hint` | B4-G02 mutant |
|---|---|---|---|
| 150 | `ReservationConflict` | `fdcare ops reservations --resource R` | 1 |
| 151 | `ReservationReleasedReuse` (released or expired) | `fdcare ops plan --from-snapshot latest` | 2 |
| 152 | `CapabilityMismatch` (bariatric, licence, vehicle class) | `fdcare ops capacity show --class C` | 3, 7 |
| 153 | `InfeasibleItinerary` | `fdcare ops card <cand> --witness` | 8 |
| 154 | `TradeCapacityUnconfirmed` (trade or mutual-aid slot unacknowledged) | `fdcare ops trade status <order>` | 9 |
| 155 | `NoAdmissibleFallback` (unit and backup down together) | `fdcare ops plan --what surge` | 10 |
| 156 | `OutsidePermittedEnvelope` (retort hours, cycle class) | `fdcare rules show --jur J --topic air` | 6 |
| 157 | `DuplicateCommitment` (one trade accepted twice) | `fdcare ops trade status <order>` | 11 |
| 158 | `TransferPriceAsCost` | `fdcare ops plan --cost marginal` | — |
| 159 | `HoldRenewalExceeded` (renewal past the lease policy) | `fdcare ops lease show <reservation>` | — |
| 770 | `SwapAcknowledgmentMissing` (`Confirmed` displaced, no ack) | `fdcare ops replan show <proposal>` | — |
| 771 | `InProgressWorkDisplaced` | `fdcare ops replan show <proposal>` | — |
| 772 | `AllocationRuleUnregistered` (scarce-capacity rule not registered) | `fdcare ops aid show <agreement>` | — |

Sub-family OPS (150–159) exits 3 (family rule per §11.4). Mutant 5 (missing handoff or divergent token) refuses
126 (§15). Mutant 4 (a callback authorizing a different action) refuses 341 and mutant 12 (authority revised
after freeze) refuses 342 (§27.17). 160–199 are left to §17–§23. Sub-family OPS-COORD (770–789) exits 3; 773–789
are spare; it sits in the world block because 150–159 is full. Recovery (ADR-GUARD-05): 154 and 770 are
`ProduceEvidence` (the partner's confirmation or the owner's acknowledgment). A plan that breaks a hard service
promise refuses §17's `ServicePromiseDropped` (199), and a preparation task over a worker's limit refuses §22's
`ExposureLimitInfeasible` (196) or `ExposureBoundUnsupported` (197); §16 defines none of the three.

### 16.12 Verbs (what an agent sees)

| Verb | Kind | Milestone |
|---|---|---|
| `fdcare ops snapshot` | read | M0 |
| `fdcare ops capacity show --site S [--class C]` | read | M0 |
| `fdcare ops plan --what removal\|cooler\|cremation\|crew --horizon 72h` | prepare | M1 |
| `fdcare ops check <candidate>` | read | M1 |
| `fdcare ops card <candidate> [--witness]` | read | M1 |
| `fdcare ops reserve <candidate>` / `ops release <reservation>` (own only; Sim) | execute | M1 |
| `fdcare ops reservations --resource R` | read | M1 |
| `fdcare ops lease show <reservation>` / `ops lease renew <reservation>` (own only; Sim) | read / execute | M1 |
| `fdcare ops replan propose --trigger <event>` (coordinator bundle; acks listed) | prepare | M1 |
| `fdcare ops replan show <proposal>` / `ops replan ack <proposal>` (own reservations only) | read / execute | M1 |
| `fdcare intake workload --site S` (contact classes, availability, waiting by class) | read | M1 |
| `fdcare ops resilience --site S --stress <scenario>` (binding limiter, safeguarding plan or witness) | read | M2 |
| `fdcare ops aid show <agreement>` (resources, activation, allocation rule, custody terms) | read | M2 |
| `fdcare ops trade quote --case C` / `trade status <order>` | prepare / read | M1 |
| `fdcare intake board` | read | M1 |
| `fdcare cluster synergy --what pool-coolers [--footprint F]` | read | M2 |

Cards and receipts lead with `feasibility`, `custody_exposure` and `clock_margin`, then `service_quality` (§17),
`cost_marginal`, `bounds` and `authority[]`. `next_actions` on an infeasible plan names the witness constraint and
the admissible relaxations (surge rack, trade, mutual aid, extended shift) with who must approve each. **May:**
plan, check, reserve, renew within policy and release its own internal resources in Sim; propose a coordinated
replan and acknowledge a swap of its own reservations; in Shadow, draft reservations with `ops plan` that are
scored against the tenant's own acts and never reach a live board (§27.5; `ops reserve` in Shadow refuses 329);
re-sequence around interlocks; quote trade. **May not:** start a cremation, accept a trade, vendor or mutual-aid
commitment, acknowledge a swap for another principal's reservation, register an allocation rule, change wages,
hours or headcount, or buy equipment; those are human acts or §23 decisions.

### 16.13 Gates, decide records and kills

- **GATE-OPS-01 (M0, blocks machinery; known answers; B4-G01).** KA-DC-31 ($80; `Infeasible` witness); queue values
  within 1e-5 of the recursions (KA-DC-1, KA-DC-30, the Erlang-A table); the M_t/G/∞ tail under sinusoidal λ(t)
  (KA-DC-27) and the two-retort hot-loading makespan (KA-DC-28); B4's FS-1 cooler figures (M/G/32/32 blocks 0.465% at
  load 20.548 and 14.321% at 32.877; minima for ≤ 1% are 31 and 45 slots); B4's FL trust-arithmetic path ($4,350)
  against R4's two-item per-item path ($4,160), $190 a contract and $38,000 on 200 (X3 L10; E246). Deterministic.
- **GATE-OPS-02 (M1, disables agent reservations and DECIDE-OPS-01 until it passes, via KILL-OPS-1; 12 mutants;
  B4-G02).** All 12 mutants of §16.11 are refused with the stated code, and across a 10⁵-event fuzz the register never
  exceeds capacity net of outages (INV-OPS-1) and no candidate commits partially (INV-OPS-8).
- **GATE-OPS-06 (M1, blocks machinery; card check).** The DecisionCard reports a flip margin and both plans on a
  fixture whose plan flips when one envelope parameter crosses a registered margin (X3). The G06 envelope flip itself
  is GATE-CAP-02 (M2, §23).
- **GATE-OPS-07 (M1, blocks machinery; coordinated replanning and leases; R3-D23).** Deterministic fixtures: a
  planner crashes holding three `Tentative` bays, the leases lapse and the capacity returns (reuse refuses 151); a
  renewal past the policy refuses 159; an urgent cooler failure yields a `CustodySafety` proposal that displaces two
  `Tentative` holds and one acknowledged `Confirmed` reservation in one atomic swap; two agents race for the last
  bay and exactly one commits while the other refuses 150 holding nothing; an owner refuses to relinquish (770)
  and the coordinator returns another bundle or a witness (153); a two-resource cycle (A holds bay X and needs
  retort Y, B the reverse) resolves in one joint swap or not at all; displacing `InProgress` work refuses 771; a
  reservation serving a hard promise is never displaced without a consented amendment (199). A 10⁵-event fuzz with
  swaps keeps INV-OPS-1, commits nothing partially and leaves no lease unbounded. Pass/fail is exact.
- **GATE-OPS-08 (M2, disables automated preparation scheduling until it passes; R3-D14).** §16.8's scheduling
  known answers reproduce exactly through §22's `ExposureCheck` (whose own KATs are GATE-WORK-03): jobs A and B
  give TWAs of 0.090 and 0.465 ppm; two B jobs on one embalmer give 0.910 and the scheduler reassigns or moves one
  (196 if it cannot); the peak day's 0.111 TWA with a 2.40 STEL refuses 196; the [1.6, 2.2] window and a
  ventilation outage each refuse 197 with a measurement or control check booked. No reservation commits on room
  hours alone.
- **GATE-OPS-09 (M1, blocks machinery; contact workload; R3-D22).** The DES reproduces KA-DC-52 within Monte Carlo
  error over 10⁴ seeded years, each estimand checked on its own: 4.52% and 50.98% of removals (9.14 and 103.2
  removals a year) meet a first call or any contact, and 9.35 first calls and 144.3 contacts a year arrive during
  removals. Fixtures: two calls during an
  off-site removal (the second routes to on-call or the pooled centre, or waits and is counted); a retry burst
  after a phone outage; the staffer occupied by an arrangement; a holiday roster; a price inquiry abandoning
  sooner than an imminent-removal call; a custody instruction always warm-transferred (464). The Erlang-A table
  is reproduced as the pooled comparator (GATE-OPS-01).
- **GATE-DEMO-09 (M2, end-to-end acceptance; disables the mutual-aid capability until it passes; R3 demonstration
  "power failure plus road closure and surge"; R3-D13, -D14, -D15, -D28, -S09, -S11, -S14).** A Sim region in a
  `Stressed { Disaster }` world (§14) has hub O1 (32 bays, 2 retorts, a generator with 18 h of fuel), operator O2
  (12 bays) and hospital morgue H (8 bays) under a +40% surge; grid power fails for 36 h, the road between O1 and
  O2 closes and one O1 crew is absent (ASSUMED values). O1, O2 and H hold a registered `MutualAidAgreement`. Pass
  iff: (a) every unit stays in compliant storage throughout or the output names the infeasibility witness (fuel,
  bays, road, staff) with the EX-1 it implies; (b) each transfer runs under the agreement with an acknowledged
  commitment (154), bilateral legs (§15) and the registered allocation rule (772), ordered by clock margin, never by
  payment; (c) no disposition is advanced to free capacity: every cremation start stays a human act with
  eligibility Known (755) and no hard promise is dropped (199), so delays reach families only through §17
  amendments; (d) drive times come from the world's sealed road graph with the closure applied, because no public
  lane is dispatch-qualified (ADR-ATLAS-07; OPEN-ATLAS-10); (e) each site's coupled power, fuel, refrigeration,
  ventilation, transport and staff bounds are §21's `SiteResilienceEnvelope` for the outage path, consumed only
  after GATE-ASSET-02 passes, with §31.13's physical components, and the cooler's thermal reserve is used only
  where §31's adequacy test admits it, else a conservative bound (S09); (f) a host failure mid-event recovers through
  §15's continuity path with no stale custody (GATE-CUSTODY-04); (g) the output names the remaining bottleneck and a
  §23 card ranks resilience options (fuel reserve, surge rack, a third agreement) by exposure reduced, money
  second. §35 registers it.
- **GATE-POOL-01 (M2, disables `cluster synergy` until it passes; IW-07).** KA-DC-30 reproduces; synergy is
  non-increasing in drive time across 100 generated footprints; the footprint-matched null shows no synergy.
- **DECIDE-OPS-01 (M2, value of A′; B4-G03).** The C challenger's record is DECIDE-CAP-01 (§23). Comparator A′ with a
  gate-latency persona family; statistic is the CRN-paired ΔS divided by the annuity factor; "worth it" needs the
  lower bound ≥ max($25k, 0.5% × contribution) per cluster-year. Contribution may scale the threshold, never the
  statistic. B3 P1 figures (CL − BL4 −$41,047, SD 37,600; toy) enter only after the final-day boundary and the January
  shift nesting check (KA-DC-13) are fixed (X1).
- **Value split.** The operations row of DECIDE-GYM-VALUE-01 (§26; diagnostic at M1, decision at M2) registers the
  split of operations value into safety/feasibility endpoints and dollars, per ADJ-1, before any operations dollar
  figure appears in a brief.
- **First evidence purchase.** A trade-reason audit tagging each trade case as congestion, compatibility, distance,
  family choice or contract, before any trade-reduction value is claimed.
- **Compute TARGET.** FS-1 (2,898 cases, 0.42 M transitions) at ≤ 16.4 µs per transition including scoring, within
  the 22.4 core-h cap per request (B3 P4c); X4's event-count estimate is 0.6–9.6 core-h.
- **KILL-OPS-1.** If GATE-OPS-02 fails at M1, operations ships as local heuristics with the register in record-only
  mode (no agent reservations), and DECIDE-OPS-01 is not run until GATE-OPS-02 passes. This is the gate's disabled
  capability; M1 exits on its other gates (§34.3).

### 16.14 OPEN

| ID | Item | Owner · due | Fail-closed default |
|---|---|---|---|
| OPEN-OPS-1 | Cooler mean hold calibration (E344) | data lead · M2 | Family axis {2, 3, 4, 5} d |
| OPEN-OPS-2 | Trade fee distribution beyond $300–500 | owner · M1 | $350 base, family axis |
| OPEN-OPS-3 | FLSA on-call treatment of removal crews [U] | law lead · M1 | All on-call time counted as worked |
| OPEN-OPS-4 | Retort counts per cluster (E359) | data lead · M2 | Synthetic FS-1 retorts only |
| OPEN-OPS-5 | CP-SAT oracle provenance review | runtime lead · M1 | No external solver |
| OPEN-OPS-6 | Single-person removal rules per state | law lead · M1 | Two-person removals everywhere |
| OPEN-OPS-7 | Lease policy per resource class (R3-D23) | ops lead · M1 | 4 h lease, 1 renewal [ASSUMED] |
| OPEN-OPS-8 | Contact-class arrival, patience and retry laws (C061) | data lead · M2 | Family axes; ranges |
| OPEN-OPS-9 | Mutual-aid terms, allocation rules, public-agency surge roles | owner · M2 | No mutual aid |
| OPEN-OPS-10 | Generator fuel, refrigeration reserve, retort recovery per site | data lead · M2 | Conservative |

### 16.15 What it does not claim

- No operations dollar figure is a forecast for a real operator; FS-1 is synthetic and its levers are small.
- Queue sizing assumes the stated hold times and arrival rates; real occupancy data would change it.
- A feasible schedule is not authorization to perform anything it contains.
- A mutual-aid or resilience plan is a Sim plan under a stated agreement, not an agreement anyone has signed.
- Contact-workload waiting rests on ASSUMED contact rates until operator logs arrive (OPEN-OPS-8).
- The exposure check schedules around limits; it is not exposure monitoring and claims no compliance (§22).

```PART-REGISTERS
ADR-ATLAS-01 | Registry graph; every attribute a Claim with a knowledge state | §13.3
ADR-ATLAS-02 | M0 tabular skeleton in fdcare-ingest; routing and full graph M2+; never an exit gate | §13.3
ADR-ATLAS-03 | Two routing lanes (O: OSRM/OSM in ODbL store; T: TIGER, US only), never mixed | §13.3
ADR-ATLAS-04 | Opaque SiteId/OriginId joins; AssetbaseCore and AssetbaseOdbl stores; no osm_id in core | §13.3
ADR-ATLAS-05 | CatchmentDef (soft, hashed) distinct from MarketDef; no competition-law claim | §13.3
ADR-ATLAS-06 | Subject-typed identity: SameAs per site or legal entity; relations never merge (R3-S04) | §13.3
ADR-ATLAS-07 | Routing artifacts carry a use qualification; handoff terms separate (R3-S14) | §13.3
ADR-ATLAS-08 | Observed, scenario and acquisition layers; access states; costed acquisition frontier (R3-R06) | §13.3
FMT-ATLAS-1 | Site node record keyed by SiteId; vintages append | §13.4
FMT-ATLAS-2 | Gaps census row per jurisdiction × attribute × vintage, with access-state counts (R3-R06) | §13.4
FMT-ATLAS-3 | Identity and relation record (SameAs, RelationClaim) with scoped identifier basis (R3-S04) | §13.4
FMT-ATLAS-4 | Acquisition catalog row with access, cost, lead time, rights and decision links (R3-R06) | §13.4
INV-ATLAS-1 | States other than known/estimated render the state, never a number; estimated as interval | §13.5
INV-ATLAS-2 | Every node carries identity keys, source_vintage and lane | §13.5
INV-ATLAS-3 | Merges only via recorded SameAs events; un-merge appends | §13.5
INV-ATLAS-4 | No OSM-derived value or osm_id in any core artifact; a non-opaque join key refuses 254 | §13.5
INV-ATLAS-5 | Every drive time names lane and vintage; mixed-lane aggregates refuse | §13.5
INV-ATLAS-6 | OperatingStatus is a category, never a probability | §13.5
INV-ATLAS-7 | Inventory unknown unless archetype-classed; mausoleum/columbarium not_observable | §13.5
INV-ATLAS-8 | County control totals reconciled each refresh; residuals published | §13.5
INV-ATLAS-9 | Legal-entity ids never alone merge sites; scoped licence matches; validity intervals (R3-S04) | §13.5
INV-ATLAS-10 | Drive times carry their qualified use; higher use refuses 709 (R3-S14) | §13.5
INV-ATLAS-11 | Observed, scenario and acquisition layers never mix; access state on non-known (R3-R06) | §13.5
FDCARE-REF-700 | UnknownAttributeNoNumber (KILL-ATLAS-1): render or query stage; ingest stage is §32's 262 | §13.6
FDCARE-REF-701 | SilentMerge | §13.6
ALIAS FDCARE-REF-702 → FDCARE-REF-254 | NonOpaqueJoinKey retired; §32's 254 (exit 7) | §13.6
FDCARE-REF-703 | MixedRoutingLanes | §13.6
FDCARE-REF-704 | RoutingLaneOutOfCoverage (lane T outside the US) | §13.6
FDCARE-REF-705 | CatchmentDefMismatch | §13.6
FDCARE-REF-706 | ArchetypeTransferUnclassed | §13.6
FDCARE-REF-707 | UnregisteredSiteFilter | §13.6
FDCARE-REF-708 | OrgIdentifierSiteMerge (R3-S04) | §13.6
FDCARE-REF-709 | RoutingUseUnqualified (R3-S14) | §13.6
GATE-ATLAS-00 | M0 skeleton loads with lanes; 0 naked numbers in 10,000 renders; lane lint; access states | §13.8
GATE-ATLAS-01 | M3 run 2: ≥ 57/60 SameAs::Site per state (CT, CO, NY); ≤ 2 frozen attempts; per-type selects | §13.8
GATE-ATLAS-02 | M2 subject-typed identity fixtures: five sites one entity, combination, transfer (R3-S04) | §13.8
GATE-ATLAS-03 | M2 routing use qualification per artifact; selects use, never an exit gate (R3-S14) | §13.8
GATE-DEMO-11 | M2 unknown fact with valuable measurement: Unknown kept, scenario run, EVSI paid (R3-R06) | §13.8
DECIDE-ATLAS-01 | M3 lane T vs lane O: share median ≤ 2 pp plus tails, top-K, ranking, worst area (R3-S14) | §13.8
KILL-ATLAS-1 | Standing refusal: no imputed number for an unknown attribute | §13.8
KILL-ATLAS-2 | Two failed GATE-ATLAS-01 attempts (disjoint draws) → deterministic-cascade matching only | §13.8
ALIAS KILL-B2-NUMBERS → KILL-ATLAS-1 | B2's no-imputed-number kill | §13.8
OPEN-ATLAS-1 | "Major cemetery" threshold | §13.9
OPEN-ATLAS-2 | ODbL status of cached OSRM matrices | §13.9
ALIAS OPEN-ATLAS-3 → OPEN-DATA-4 | Public Canadian road source for lane T | §13.9
OPEN-ATLAS-4 | Origin and market unit counts | §13.9
ALIAS OPEN-ATLAS-5 → OPEN-DATA-8 | Active-cemetery denominator | §13.9
ALIAS OPEN-ATLAS-6 → OPEN-DATA-3 | THC licence; T1 internal | §13.9
OPEN-ATLAS-7 | US crematory count | §13.9
OPEN-ATLAS-8 | OSRM build memory and time; buffered regional extracts | §13.9
ALIAS OPEN-ATLAS-9 → OPEN-DATA-5 | Unswept state board registries | §13.9
OPEN-ATLAS-10 | Routing qualification thresholds; default no lane dispatch-qualified (R3-S14) | §13.9
OPEN-ATLAS-11 | Acquisition cost and lead-time priors per access state; humans send (R3-R06) | §13.9
NOTE | Canonical here: ExternalIdentifier, SameAs, RelationClaim, AccessState, AcquisitionOpportunity (§13.4) | §13.4
NOTE | Referenced, owned elsewhere: OPEN-SUP-1 (§9.6, §13 as owner); 262, the ingest stage of 700 (§32.7) | §13
ADR-DEMAND-01 | County/CD × age × sex × month support; basis tagged; no stored BG cube | §14.3
ADR-DEMAND-02 | In-house US cohort-component; StatCan CD projections as Transferred prior | §14.3
ADR-DEMAND-03 | Hierarchical NB mortality; baselines; shock mask; coherent nonnegative count draws (R3-R05) | §14.3
ADR-DEMAND-04 | Data clocks: WONDER TSV snapshots; StatCan Stale lane; signed revision-aware nowcast (R3-R04) | §14.3
ADR-DEMAND-05 | Suppressed cells [0, 9], no backfill; coarser totals at own support; edition rules (R3-R04) | §14.3
ADR-DEMAND-06 | Nested disposition choice; matured-preneed election from contract register | §14.3
ADR-DEMAND-07 | Huff → nested logit share with heritage and constant outside option; cluster support | §14.3
ADR-DEMAND-08 | spawn() in fdcare-world::demand; truth sealed; residence-to-occurrence map; crate by ADR at M2 | §14.3
ADR-DEMAND-09 | Measurement model: deaths → episodes → sites → entities → equipment; denominated (R3-R02) | §14.3
ADR-DEMAND-10 | Labelled stressed worlds; cross-border, donation, unclaimed, disaster (R3-R02, R3-D28) | §14.3
ADR-DEMAND-11 | Forecast value as a four-arm decision experiment on the same CRN draws (R3-R03) | §14.3
ALIAS FMT-DEMAND-1 → FMT-FCST-1 | Forecast registration is §10.6's ForecastRecord | §14.4
ALIAS FMT-DEMAND-2 → FMT-VINTAGE-1 | Provisional vintage is §32.4's manifest | §14.4
NOTE | CountCell is §9.4's (fdcare-core::count); SubjectId is §9.4's; act refs are §12.4's | §14.4, §15.4
NOTE | DecisionCard is §23.4's one card; §16.4 adds only AlternativeBody::Ops(CandidateId) | §16.4
INV-DEMAND-1 | Residence and occurrence never sum; mixed basis refuses 101 | §14.5
INV-DEMAND-2 | No published cell of 1–9; program < 20 rule and source-edition rule; no backfill (R3-R04) | §14.5
INV-DEMAND-3 | Shares plus outside option sum to 1; outside option never dropped | §14.5
INV-DEMAND-4 | Stale lanes render stale | §14.5
INV-DEMAND-5 | Forecasts registered before resolution; scored on the named vintage | §14.5
INV-DEMAND-6 | Skill is realism, never dollars; value only from a scoped decision experiment (R3-R03) | §14.5
INV-DEMAND-7 | No per-family demand, price or share attribute | §14.5
INV-DEMAND-8 | Parents equal Σ sampled children exactly; no negative count or intensity (R3-R05) | §14.5
INV-DEMAND-9 | Revisions are additions minus bounded removals; no negative incidence (R3-R04) | §14.5
INV-DEMAND-10 | Benchmarks denominated; episodes vs decedents; stressed worlds labelled, kept (R3-R02) | §14.5
FDCARE-REF-720 | OutsideOptionOmitted | §14.6
FDCARE-REF-721 | StaleLaneAsCurrent | §14.6
FDCARE-REF-722 | ShareSupportTooFine | §14.6
FDCARE-REF-723 | DemandSupportRefused (stored BG cube) | §14.6
FDCARE-REF-724 | MixLawfulnessUnknown (AH/NOR share without a lawful row) | §14.6
FDCARE-REF-725 | VintageUnnamed | §14.6
FDCARE-REF-726 | ExposureVintageMismatch (R3-R05) | §14.6
FDCARE-REF-727 | IncoherentCountDraw (R3-R05) | §14.6
FDCARE-REF-728 | ReliabilityRuleUnnamed (R3-R04) | §14.6
FDCARE-REF-729 | BenchmarkDenominatorUndeclared (R3-R02) | §14.6
FDCARE-REF-740 | SpawnFieldMismatch | §14.6
FDCARE-REF-741 | SpawnOutsideEnvelope (an out-of-envelope world labelled Ordinary; R3-R02) | §14.6
GATE-DEMAND-00 | M0 vintage importer, replay, suppression fuzz, Stale; revision, reliability KATs (R3-R04) | §14.8
GATE-DEMAND-01 | M1 coherent counts: KA-DC-51, exact parent sums, vintage mismatch refuses (R3-R05) | §14.8
GATE-SPAWN-01 | M1 selects arrival source: mean cases/home in [150, 300]; skew checks; ≤ 2 attempts (R3-R02) | §14.8
GATE-SPAWN-02 | M1 fixtures: multi-site operator, combination site, two episodes one decedent (R3-R02) | §14.8
DECIDE-DEMAND-01 | Model vs BL-D0 and BL-D-RW per domain; registered M1, M2 diagnostic, M4 decision | §14.8
DECIDE-DEMAND-02 | Descriptive SCI channel-mix record over 8 quarters (registered M2) | §14.8
DECIDE-DEMAND-03 | Decision value of forecast information, four CRN arms; registered M1, read M2 (R3-R03) | §14.8
KA-DC-50 | Surge threshold: 13% lower squared error flips a decision; 89% lower flips none (R3-R03) | §14.8
KA-DC-51 | MinT on (1, 10, 0) gives (4, 7, −3); nonnegative reconciliation (5.5, 5.5, 0) (R3-R05) | §14.8
KILL-DEMAND-1 | No lift at M4 in a domain → BL-D1 + BL-D0 + CUSUM monitor; no ML-lift claim | §14.8
ALIAS KILL-DATA-3 → KILL-DEMAND-1 | §32's copy of the demand kill | §14.8
KILL-SPAWN-1 | Two failed GATE-SPAWN-01 attempts → focal worlds self-calibrate, same bands; field ships apart | §14.8
BET-DEMAND-1 | BG projection from static shares reproduces county totals on hindcast (M3) | §14.8
OPEN-DEMAND-1 | Sustained WONDER export cadence | §14.9
OPEN-DEMAND-2 | US ME/coroner caseload source | §14.9
OPEN-DEMAND-3 | State disposition-mix tabulations | §14.9
OPEN-DEMAND-4 | Heritage decay rate | §14.9
OPEN-DEMAND-6 | WONDER reliability threshold per edition and measure; default < 20 rule (R3-R04) | §14.9
OPEN-DEMAND-7 | Joint calibration priors over volume, footprint, ownership, outsourcing (R3-R02) | §14.9
ALIAS OPEN-DEMAND-5 → OPEN-FCST-2 | StatCan 13-10-0768 resumption | §14.9
ADR-CUST-01 | Authorization, performance and observation are separate records | §15.3
ADR-CUST-02 | Bilateral legs, dual TagDigest; missing countersign → CustodyUnknown (127) to DiscrepancyClosed | §15.3
ADR-CUST-03 | TenantDecedentKey vs sealer WorldDecedentKey; TransferReceipt across operators | §15.3
ADR-CUST-04 | Clocks are law-pack rows as §8 LegalClocks; unverified rows Sim default, else Indeterminate | §15.3
ADR-CUST-05 | Holds: typed interlocks (objection never expires, D5), advisories (D7), self-withdrawal | §15.3
ADR-CUST-06 | Safety as hazard Λ; per-channel Dominance or PairedNi UB ≤ 0 (ODR-03); never priced (R3-M04) | §15.3
ADR-CUST-07 | Degraded modes for EDRS and authd outages; device-chained late legs | §15.3
ADR-CUST-08 | Workload denominators from one versioned case trace | §15.3
ADR-CUST-09 | Decedent, case episode and physical remains unit apart; lineage DAG; process accounting (R3-D09) | §15.3
ADR-CUST-10 | Disposition eligibility with device and material hazard clearance; specialist route (R3-D13) | §15.3
ADR-CUST-11 | Concurrent axes projected: custody, preservation, environment, process, readiness (R3-D21) | §15.3
ADR-CUST-12 | Recovery row per interlock; rule 3 binds the unsafe effect; safeguarding receive leg (R3-D15) | §15.3
ADR-CUST-13 | Journeys: cross-border, donation, unclaimed, disaster; outside-scope handoffs (R3-D28) | §15.3
ADR-CUST-14 | Signed expiring continuity packet; stale restore projects CustodyUnknown, RestoreGap (R3-S11) | §15.3
FMT-CUSTODY-1 | Custody leg wire record, device-chained, keyed by remains unit (R3-D09) | §15.4
FMT-CUSTODY-2 | Discrepancy record | §15.4
FMT-CUSTODY-3 | Lineage event record, append-only, frozen at M1 (R3-D09) | §15.4
FMT-CUSTODY-4 | Continuity packet, signed and expiring, frozen at M2 (R3-S11) | §15.4
NOTE | Referenced, owned elsewhere: Λ and KA-DC-45 (§26.12, ADR-GYM-18); packet key and checkpoint (§29.11) | §15
NOTE | GATE-DEMO-10 (§29.11) composes GATE-CUSTODY-04's continuity half with GATE-DR-01 (R3-S11) | §15.8
NOTE | Canonical here: PhysicalRemainsUnit, LineageEvent, CustodyState, RemainsUnitView, eligibility | §15.4
ALIAS Storage → Preservation + Environment | The exclusive storage enum, now two view axes (R3-D21) | §15.4
ALIAS CustodyState::InProcess → ProcessStage::InProcess | The unit stays InCustody at the equipment (R3-D21) | §15.4
ALIAS CustodyState::CremainsHeld → InCustody | A Cremated unit held by its custodian (R3-D09) | §15.4
INV-CUST-1 | One CustodyState per active unit; last attested kept; per-decedent reconciliation (R3-D09) | §15.5
INV-CUST-2 | Custody moves only on two signed legs; an open Give leg is InTransfer, then 126/127 | §15.5
INV-CUST-3 | Authorization never changes CustodyState; performance slots take PerformedActRef | §15.5
INV-CUST-4 | Irreversible-act preconditions per unit, incl. not Consumed and eligible (R3-D09, R3-D13) | §15.5
INV-CUST-5 | Clocks discharged or running; breaches never netted | §15.5
INV-CUST-6 | Discrepancies closed only by a human DiscrepancyClosed act | §15.5
INV-CUST-7 | No decedent or family PII in custody records | §15.5
INV-CUST-8 | Safety endpoints never priced | §15.5
INV-CUST-9 | A Consumed unit is never reused; one producing event per unit; outputs declared (R3-D09) | §15.5
INV-CUST-10 | Split, reunion and release authority binds exact units and recipients; no commingling (R3-D09) | §15.5
INV-CUST-11 | No release with a hazard unresolved or conflicted; hazard data purpose-limited (R3-D13) | §15.5
INV-CUST-12 | Axes projected; Embalmed persists; legal test reads a located, current trace (R3-D21) | §15.5
INV-CUST-13 | Every interlock has a recovery row; remediation never certifies a breach or permission (R3-D15) | §15.5
INV-CUST-14 | A stale restore projects CustodyUnknown with RestoreGap; packets grant no authority (R3-S11) | §15.5
G-CUSTODY | Per-unit conservation, bilateral signed transfer and lineage closure before emission (R3-D09) | §15.5
G-UNITS | Unit active, lineage complete (754) and authorization bound to it before any act (R3-D09) | §15.5
G-HOLD | Cooler admission ≤ rated capacity counting held cases; aged-case advisory | §15.5
G-IRREV | INV-CUST-4 on the release packet's exact state digest; stale refuses 342 | §15.5
G-OBJECTION | Open right-to-control objection blocks release; never expires on a clock (D5) (R4-B23) | §15.5
FDCARE-REF-120 | CustodyConservation | §15.6
FDCARE-REF-121 | IdentityChainBroken (exit 3) | §15.6
FDCARE-REF-122 | HoldingClockExceeded (plan) | §15.6
FDCARE-REF-123 | CoolerOverCapacity | §15.6
FDCARE-REF-124 | DispositionPreconditionIndeterminate | §15.6
FDCARE-REF-125 | DispositionMethodNotLawful or unknown | §15.6
FDCARE-REF-126 | UnilateralCustodyLeg | §15.6
FDCARE-REF-127 | DecedentCustodyUnknown | §15.6
FDCARE-REF-128 | RightToControlObjectionOpen (plan stage; the release attempt refuses 332) | §15.6
FDCARE-REF-129 | OpenIdentityDiscrepancy before an irreversible step | §15.6
FDCARE-REF-750 | ConsumedUnitReused (R3-D09) | §15.6
FDCARE-REF-751 | UnauthorizedRemainsSplit (R3-D09) | §15.6
FDCARE-REF-752 | UnauthorizedCommingling (R3-D09) | §15.6
FDCARE-REF-753 | UnitRecipientMismatch (R3-D09) | §15.6
FDCARE-REF-754 | LineageIncomplete (R3-D09) | §15.6
FDCARE-REF-755 | DispositionHazardUnresolved (R3-D13) | §15.6
FDCARE-REF-756 | ContinuityPacketExpired (R3-S11) | §15.6
NOTE | Sub-family REMAINS 750–769 exit 3, in the world block because 120–129 is full (R3-D09) | §15.6
GATE-CUSTODY-00 | M0 compile-fail tests incl. EmbalmingPerformed and Consumed units; KATs; S0/S1/S2 (R3-D21) | §15.8
GATE-CUSTODY-01 | M1 mechanism enumeration with Sev-0 halt; unit, hazard and axes fixtures (R3-D09, R3-D13) | §15.8
GATE-CUSTODY-02 | M1 planted-backlog separation of EX-2/EX-3 | §15.8
GATE-CUSTODY-03 | M1 recovery reachability by bounded exhaustive search over every interlock (R3-D15) | §15.8
GATE-CUSTODY-04 | M2 journey fixtures and stale-restore continuity; disables both until passed (R3-D28) | §15.8
GATE-DEMO-01 | M1 two authorized urns, two recipients: one decedent, two accountable units (R3-D09) | §15.8
DECIDE-CUST-01 | TTL soft hold vs advisory-only; registered and read at M1 on D6's criteria | §15.8
ALIAS DECIDE-AUTH-HOLD-01 → DECIDE-CUST-01 | D6's soft-hold record | §15.8
KILL-CUST-1 | Repeated Sev-0 miss → act class human-scheduled in Sim; the Sev-0 halt stands | §15.8
ALIAS OPEN-CUST-1 → OPEN-LAW-1 | TX holding, waiting-period and signer rows | §15.9
ALIAS OPEN-CUST-2 → OPEN-AUTH-2 | Right-to-control basis per state | §15.9
ALIAS OPEN-CUST-3 → OPEN-WORK-1 | Removal and transfer licensing per state | §15.9
OPEN-CUST-4 | EDRS roles per state; agents never submit, may prepare a draft | §15.9
ALIAS OPEN-SURF-3 → OPEN-CUST-4 | EDRS agent role | §15.9
ALIAS OPEN-CUST-5 → OPEN-GYM-11 | Custody-hazard non-inferiority margin; 0 per channel (ODR-03) | §15.9
OPEN-CUST-6 | Catastrophic seed-rate calibration | §15.9
OPEN-CUST-7 | Field photo and location retention | §15.9
OPEN-R8-4 | Holding and refrigeration clocks outside FL, MN, WA; §15 law lead, M1; treat as reserved | §15.9
OPEN-CUST-8 | Division, parts and commingling rows beyond FL §497.607 (R3-D09) | §15.9
OPEN-CUST-9 | Hazard declaration and clearance rows by state and process (R3-D13) | §15.9
OPEN-CUST-10 | Process accounting declarations per equipment (R3-D09) | §15.9
OPEN-CUST-11 | US–Canada, donation and unclaimed journey rows (R3-D28) | §15.9
OPEN-CUST-12 | Recovery search depth; restore objectives per artifact class (R3-D15) | §15.9
OPEN-CUST-13 | Mechanism class still missed after KILL-CUST-1; owner · M1; M1 held (R4-B07) | §15.9
ADR-OPS-01 | A′: local heuristics + reservation register + consolidated cost rule + check() | §16.3
ADR-OPS-02 | check() is the release precondition for schedules and orders | §16.3
ADR-OPS-03 | Marginal consolidated cost; trade fee $350 base, family axis $300–500; $420 unsourced | §16.3
ADR-OPS-04 | DES with human dwell from the sealed HumanActModel | §16.3
ADR-OPS-05 | Solver ladder; Infeasible is a result | §16.3
ADR-OPS-06 | Physics graduates on decision sensitivity or a binding bound, never a cost share (R3-S09) | §16.3
ADR-OPS-07 | Intake as a multi-class contact workload against roster availability; Erlang-A only (R3-D22) | §16.3
ADR-OPS-08 | Preparation commits only after §22's per-worker TWA/STEL ExposureCheck (R3-D14) | §16.3
ADR-OPS-09 | Leased tentative holds; acknowledged coordinated swap via §12's sequencer (R3-D23) | §16.3
ADR-OPS-10 | Plans checked against §17's ServiceSpecification; ServiceQuality beside cost (R3-D25) | §16.3
ADR-OPS-11 | Resilient capacity and mutual aid with a registered allocation rule (R3-D28) | §16.3
FMT-RESERVATION-1 | Append-only reservation event; all-or-none commit; lease and priority fields (R3-D23) | §16.4
FMT-OPS-SWAP-1 | Replan proposal record: acknowledgments and committed swap or witness (R3-D23) | §16.4
FMT-MUTUALAID-1 | Mutual-aid agreement record with its allocation rule version (R3-D28) | §16.4
KA-DC-27 | Mt/G/∞ occupancy tail under a sinusoidal λ(t) (R8:450) | §16.7
KA-DC-28 | Two-retort hot-loading optimal makespan (R8:451) | §16.8
KA-DC-30 | Cooler pooling known answer: 2 × 9 at load 5 (3.75%) vs 18 at load 10 (0.71%) | §16.7
KA-DC-31 | $80 trade fixture and its Infeasible variant | §16.8
INV-OPS-1 | Σ live qty(r, t) ≤ capacity(r, t) − outage(r, t) | §16.10
INV-OPS-2 | Plans bound to a named snapshot version; stale refuses 231 | §16.10
INV-OPS-3 | No internal transfer prices as costs | §16.10
INV-OPS-4 | Infeasibility reported with witness; no constraint dropped | §16.10
INV-OPS-5 | Safety and feasibility reported before money | §16.10
INV-OPS-6 | External commitments are AgentEffects awaiting a human | §16.10
INV-OPS-7 | Each cremation, AH or NOR start is a human act | §16.10
INV-OPS-8 | All-or-none commit via §12's sequencer; supersession only by own re-plan or acked swap (R3-D23) | §16.10
INV-OPS-9 | Tentative holds lapse at lease expiry; renewals bounded (159); expired reuse refuses 151 (R3-D23) | §16.10
INV-OPS-10 | Swaps need acks (770), never displace InProgress (771) or a hard promise (199) (R3-D23) | §16.10
INV-OPS-11 | Intake waiting from the multi-class workload; no mean sets waiting to zero (R3-D22) | §16.10
INV-OPS-12 | No preparation reservation before §22's ExposureCheck passes (R3-D14) | §16.10
INV-OPS-13 | No plan admitted before check_service(); ServiceQuality never netted (R3-D25) | §16.10
INV-OPS-14 | Scarce capacity by a registered rule without payment or family inputs (R3-D28) | §16.10
FDCARE-REF-150 | ReservationConflict | §16.11
FDCARE-REF-151 | ReservationReleasedReuse (released or expired; R3-D23) | §16.11
FDCARE-REF-152 | CapabilityMismatch | §16.11
FDCARE-REF-153 | InfeasibleItinerary | §16.11
FDCARE-REF-154 | TradeCapacityUnconfirmed (trade or mutual-aid slot; R3-D28) | §16.11
FDCARE-REF-155 | NoAdmissibleFallback | §16.11
FDCARE-REF-156 | OutsidePermittedEnvelope | §16.11
FDCARE-REF-157 | DuplicateCommitment | §16.11
FDCARE-REF-158 | TransferPriceAsCost (160–199 left to §17–§23) | §16.11
FDCARE-REF-159 | HoldRenewalExceeded (R3-D23) | §16.11
FDCARE-REF-770 | SwapAcknowledgmentMissing (R3-D23) | §16.11
FDCARE-REF-771 | InProgressWorkDisplaced (R3-D23) | §16.11
FDCARE-REF-772 | AllocationRuleUnregistered (R3-D28) | §16.11
NOTE | Sub-family OPS-COORD 770–789 exit 3, in the world block because 150–159 is full (R3-D23) | §16.11
NOTE | Cited, owned elsewhere: 199 ServicePromiseDropped (§17.6); 196, 197 exposure (§22.6) | §16.11
NOTE | GATE-DEMO-09 consumes §21's SiteResilienceEnvelope after GATE-ASSET-02, and §31.13 (R3-S09) | §16.13
GATE-OPS-01 | M0 operations known answers; B4 FL trust-path fixture ($4,350 vs $4,160) | §16.13
GATE-OPS-02 | M1 twelve mutants refused; capacity and all-or-none hold; disables agent reservations | §16.13
GATE-OPS-06 | M1 card check: flip margin and both plans reported (the G06 flip is GATE-CAP-02) | §16.13
GATE-OPS-07 | M1 coordination fixtures: lease lapse, renewal cap, acked swap, cycle, race, fuzz (R3-D23) | §16.13
GATE-OPS-08 | M2 preparation scheduling through ExposureCheck: TWA and STEL known answers (R3-D14) | §16.13
GATE-OPS-09 | M1 contact workload: KA-DC-52 in the DES and five intake fixtures (R3-D22) | §16.13
KA-DC-52 | 144.3 contacts/yr meet a lone staffer out on removals at 4.6% occupancy (R3-D22) | §16.5
GATE-DEMO-09 | M2 power failure + road closure + surge: safeguards or witness; recovery plan (R3-D28) | §16.13
GATE-POOL-01 | M2 pooling known answer, drive-time monotonicity, footprint-matched null | §16.13
DECIDE-OPS-01 | M2 value of A′: CRN-paired ΔS LB ≥ max($25k, 0.5% contribution); C is DECIDE-CAP-01 | §16.13
ALIAS DECIDE-OPS-02 → DECIDE-GYM-VALUE-01 | Operations value-split row (M1 diagnostic, M2 decision) | §16.13
KILL-OPS-1 | GATE-OPS-02 failure → heuristics with record-only register; agent reservations off | §16.13
OPEN-OPS-1 | Cooler mean hold calibration | §16.14
OPEN-OPS-2 | Trade fee distribution | §16.14
OPEN-OPS-3 | FLSA on-call treatment of removal crews | §16.14
OPEN-OPS-4 | Retort counts per cluster | §16.14
OPEN-OPS-5 | CP-SAT oracle provenance review | §16.14
OPEN-OPS-6 | Single-person removal rules per state | §16.14
OPEN-OPS-7 | Lease policy per resource class (R3-D23) | §16.14
OPEN-OPS-8 | Contact-class arrival, patience and retry laws (R3-D22) | §16.14
OPEN-OPS-9 | Mutual-aid terms, allocation rules, public-agency surge roles (R3-D28) | §16.14
OPEN-OPS-10 | Generator fuel, refrigeration reserve and retort recovery per site (R3-D28) | §16.14
```
