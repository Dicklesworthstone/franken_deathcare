## 13. National atlas, catchments and the ignorance map

The atlas is the owner's national twin: every cemetery, funeral establishment, crematory, care centre and transfer
service in the US and Canada, with operators, origins of demand and drive times to markets (E003). Free data
identify sites and locations; they almost never identify state. The atlas is therefore a **registry graph whose
attributes are Claims with knowledge states**, and it publishes what is unknown as prominently as what is known.
It never prints a number it does not have (KILL-ATLAS-1).

### 13.1 What it owns and decisions served

**Owns.** Site, operator, origin, county/CD, CBSA/CMA and market nodes; `SameAs` identity edges; drive-time edges by
routing lane; `CatchmentDef` and `MarketDef` objects; per-attribute knowledge states; the gaps census (`atlas gaps`,
the ignorance map); county control-total reconciliation.

**Decisions served.** Distance to markets and catchment demand for any site (E003); the footprint and road graph from
which FS-1 worlds are spawned (§14.3); acquisition and closure screening context for §23 (never a valuation);
density and pooling geography for §16.7; the research agenda of what to buy or request next.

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
- Remaining cemetery inventory: **0** sites (E373). Funeral-home case volume: **0** sites (E374).
- Per-site cremation volume: Texas only, 208 numeric rows against a US crematory count that is itself OPEN (C017).
- Per-entity trust balances: 0 published (E375); aggregates only (Ontario, SCI, Carriage).
- Located funeral-home register rows (CT, NY): 1,835 = 12.1% of CBP; OSM funeral_directors adds 38.2% (ODbL).

A map of 187,289 points invites reading each as an operating business with known capacity. The design's job is to
stop that reading.

### 13.2 Verdicts on method

| Candidate | Verdict | Role | Anchors |
|---|---|---|---|
| Numeric status, inventory, volume for every site | **KILL** | KILL-ATLAS-1, a standing refusal | H-B2-F; E021 |
| National agent-based model of every death | DOWNGRADE | Events only in focal worlds (§14.3) | H-B2-B; X-B2-1 |
| Full national atlas at M0 | DOWNGRADE | Tabular skeleton at M0; routing M2+ | X4 §4; ADJ-12 |
| Registry graph + knowledge states + published gaps | **ADOPTED** | The M2+ data model | B2 §6.5; ADJ-12 |
| Huff proxy for per-home volume | DOWNGRADE | County support good, node poor; cluster only (§14.3) | E374; X7 |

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
  only. Canada has no lane T until a non-TIGER public road source is read (OPEN-DATA-4); Canadian drive times are
  lane O only. Every drive-time Claim names its lane and vintage. Why: lane O is the better graph; lane T is the
  only shippable one; mixing them would launder share-alike data into the core (X7 §3.4).
- **ADR-ATLAS-04 Opaque join keys and two stores.** `AssetbaseCore` (T0/T1) and `AssetbaseOdbl` (T1-SA) are separate
  stores joined only by opaque `SiteId` / `OriginId` (§9). `osm_id` never appears in a core record; NSD's
  `PERMANENT_IDENTIFIER` and GNIS_ID are attributes, not keys. Why: NSD points and block groups have no `osm_id`, and
  storing it in core would breach the lane rule (X7 §3.5; ADJ-12).
- **ADR-ATLAS-05 Catchment is not market, and neither is antitrust.** A `CatchmentDef` is a soft membership
  P(site | origin, segment) under a named, hashed rule. A `MarketDef` is a named, versioned set (an FTC-style local
  market, a religious or ethnic sub-market). The county is never the market. The system makes no competition-law
  claim. Why: the FTC SCI–Stewart record defines local and segment markets and excludes cremation from the funeral-
  services market (E384; C019 PARTIALLY_SUPPORTED); those are stress designs with a date, not coefficients.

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
                      operator: Option<ClaimRef> /* OperatorEdge with validity time */, attrs: AttrMap,
                      source_vintage: VintageRef, lane: LicenceLane }
pub struct AttrMap(BTreeMap<AttrKey, ClaimRef>);       // status, capacity, volume, acreage, inventory, ...
pub enum OperatingStatus { ActiveEvidenced(SourceRef), InactiveEvidenced(SourceRef),
                           LikelyActive(ProxyRef), Unknown }   // Unknown is the default; never a probability
pub struct SameAs { a: SiteId, b: SiteId, basis: MatchBasis /* Deterministic(cascade step) | Fuzzy(score) */,
                    evidence: EvidenceClass /* Derived | Assertion */, recorded: EventId }   // never a silent merge
pub enum RoutingLane { O { osrm: Version, extract: VintageRef /* buffered region */ },
                       T { tiger: Vintage, speeds: SpeedTableRef /* MTFCC speeds, digest-pinned */ } }
pub struct DriveTime { from: OriginId, to: SiteId, minutes: Qty<Minute>, lane: RoutingLane }  // a Claim value
pub struct CatchmentDef { hash: Digest32, rule: CatchRule, origins: OriginSetRef, lane: RoutingLane,
                          segments: Vec<SegmentId> }
pub enum CatchRule { Voronoi, Isochrone { minutes: u16 }, Huff { beta: FamilyMemberRef },
                     NestedLogit { spec: SpecRef } }
pub struct MarketDef { hash: Digest32, name: String, members: Vec<SiteId>, basis: SourceRef, as_of: Date }
pub struct GapsCell { jurisdiction: JurisdictionId, attr: AttrKey, known: u32, estimated: u32, unknown: u32,
                      conflicted: u32, not_observable: u32, vintage: VintageRef }   // FMT-ATLAS-2 row
```

- **FMT-ATLAS-1** (node record): `SiteNode` plus its attribute Claims, keyed by `SiteId`, stable across vintages; a
  vintage change appends, never rewrites. Frozen before M2 because §14, §18 and §23 key on it.
- **FMT-ATLAS-2** (gaps census): one `GapsCell` per state or province × attribute × vintage, regenerated on every
  refresh and published with the artifact.
- **Entity resolution.** A deterministic cascade first: state licence → EIN/BN → EPA FRS → GNIS/NSD identifiers
  (E378). Then fuzzy name + address with a match score. Every match is a `SameAs` Claim; merges are recorded events
  and can be reversed. NY DOS lineage supplies real merge events for testing (E343).
- **Origins.** US 2020 block-group centres of population (T0) and Canadian dissemination-area representative points
  [U], about 300k origins in all (X-B2-1, `b2_fermi.py`; counts [U], OPEN-ATLAS-4).
- **Markets.** CBSA principal cities for the US and CMAs/CAs for Canada (ADJ-12); site × market edges are stored for
  both. A Canadian CD or CSD → CMA edge exists only under a pinned StatCan delineation vintage; until one is pinned,
  Canadian demand stays at census-division support and no CD → CMA edge is built (OPEN-SUP-1, P2 §9; a cross-support
  operation refuses 102). A "major cemetery" filter is a registered rule with an acreage or activity threshold
  (OPEN-ATLAS-1); an unregistered "major" filter refuses (707).

**Stored edges and memory** (DERIVATION, `b2_fermi.py`; X7 §3.4 corrections):

| Edge set | Pairs | Storage | Note |
|---|---|---|---|
| K = 25 nearest per origin per site type (4 types) | 30.0 M | 0.22 GiB | both lanes, stored separately |
| ≤ 60-minute isochrone, active-class sites | 630.9 M | 0.8–4.7 GiB | X7 recount; B2 omitted these from routing time |
| Site × CBSA/CMA principal city | 196.6 M (US CBSAs only) | 0.73 GiB | recompute with CMAs (OPEN-ATLAS-4) |
| Dense origin × site matrix | 63.1 B | 235 GiB f32 | **refused**; never built |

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

- **INV-ATLAS-1 (G-RENDER).** An attribute in state `unknown`, `not_observable`, `conflicted` or `indeterminate`
  renders the state, never a number, in every surface (CLI, MCP, export, brief). Fuzzed over 10,000 random renders
  per release. (B2 INV-DC-RENDER.)
- **INV-ATLAS-2.** Every node carries identity keys, `source_vintage` and lane. A node with no lane does not load.
- **INV-ATLAS-3.** Two nodes become one only through a recorded `SameAs` event with its evidence; nothing merges
  silently, and an un-merge appends.
- **INV-ATLAS-4.** No core artifact contains an OSM-derived value or an `osm_id`. ODbL joins use opaque ids only;
  a lane-specific id used as a join key refuses 254 (§32, exit 7). (B2 INV-DC-LANE, corrected by X7 §3.5.)
- **INV-ATLAS-5.** Every drive-time value names its lane and vintage; an aggregate over mixed lanes refuses (703).
- **INV-ATLAS-6.** `OperatingStatus` is a category and is never mapped to a probability (E016).
- **INV-ATLAS-7.** Remaining inventory renders `unknown` unless the node is archetype-classed by evidence, and then
  only as an interval with a reference-class term (density spread 3×, E373). Mausoleum and columbarium capacity is
  always `not_observable` from free data.
- **INV-ATLAS-8.** County control totals (CBP/QCEW against graph counts) are reconciled on every refresh; residuals
  are published, never absorbed.

### 13.6 Refusals (block 700–719; exit 3)

Sub-family ATLAS (700–719) exits 3, a domain refusal: one exit per declared sub-family (family rule per §11.4;
ADJ-14, ADR-GUARD-02).

| Code | Name | `fix_cmd` / `fix_hint` |
|---|---|---|
| 700 | `UnknownAttributeNoNumber` (KILL-ATLAS-1; render or query stage) | `fdcare atlas gaps --attr <a>` |
| 701 | `SilentMerge` (merge without a `SameAs` event) | `fdcare atlas sameas propose <a> <b> --evidence <ref>` |
| 703 | `MixedRoutingLanes` | `fdcare atlas catchment show <def> --lane O` |
| 704 | `RoutingLaneOutOfCoverage` (lane T for a Canadian origin) | `fdcare atlas catchment show <def> --lane O` |
| 705 | `CatchmentDefMismatch` (figures across def hashes) | `fdcare atlas catchment diff <a> <b>` |
| 706 | `ArchetypeTransferUnclassed` (interval for an unclassed node) | `fdcare atlas node show <site>` |
| 707 | `UnregisteredSiteFilter` (e.g. "major cemetery" without a registered rule) | `fdcare atlas rules list` |

700 refuses *rendering or querying* a number for an attribute that is not `known` (G-RENDER, INV-ATLAS-1); its
fix hint is "request evidence". The earlier stage is §32's 262 `UnobservedAttributeImputed`, which refuses an
*ingest write* that stores an imputed number as an observation; both stay, one per stage.

Licence-lane refusals (ODbL taint, T2 export, T3 source, suppression) belong to §32's 250–299 block; 702 is retired
because a non-opaque join key is §32's 254 (exit 7). 708–719 are spare.

### 13.7 Verbs (what an agent sees)

| Verb | Kind | Milestone | Returns |
|---|---|---|---|
| `fdcare atlas node show <site> [--as-of T]` | read | M0 | attribute Claims with state, lane, vintage |
| `fdcare atlas search --kind K --near <origin> [--within-min N --lane L]` | read | M0; flags M2 | ranked nodes |
| `fdcare atlas gaps [--state S] [--attr A]` | read | M0 | FMT-ATLAS-2 rows; the ignorance map |
| `fdcare atlas reconcile --county <fips>` | read | M1 | control totals, graph counts, residuals |
| `fdcare atlas sameas show <site>` / `propose <a> <b> --evidence R` | read / prepare | M2 | match Claims |
| `fdcare atlas catchment show <def> [--lane L]` / `diff <a> <b>` | read | M2 | members, deaths, def hash |
| `fdcare atlas market show <def>` | read | M2 | members, basis, date; never an HHI conclusion |
| `fdcare atlas rules list` | read | M0 | registered filters (e.g. "major cemetery") |

Every response carries `knowledge_state`, `evidence_class`, `lane`, `source_vintage` and, for drive times, `lane` and
`def_hash`. `next_actions` on an unknown attribute names the evidence that would change it (a records request, a
registry pull, a tenant upload), never an estimate. **May:** read, explain, propose `SameAs` matches with evidence,
register filters as proposals. **May not:** write any attribute value, merge nodes, or publish an export; the
envelope's `inventory_saleability_claim` stays false (§S12).

### 13.8 Gates, decide records and kills

- **GATE-ATLAS-00 (M0, machinery).** The tabular skeleton loads from manifests with lanes; 0 naked numbers on
  non-known attributes in 10,000 deterministic random renders; INV-ATLAS-4 lint passes on every core artifact; the
  gaps census regenerates from the skeleton. Deterministic, so pass/fail is exact.
- **GATE-ATLAS-01 (M3, machinery quality; run 2).** Entity-resolution audit of 60 hand-labelled matches per state in
  CT, CO and NY; pass iff ≥ 57/60 correct in each. Per state, P(pass) = 0.997 / 0.894 / 0.647 / 0.137 at true
  precision 0.99 / 0.97 / 0.95 / 0.90 (`b2_mix_and_gates.py`, binomial tail; X-B2-7); all three states pass with
  probability 0.991 / 0.715 / 0.271 / 0.003 (the cube, states independent; DERIVATION, `python3 -I` exact
  Binomial(60, p) tail). The same protocol runs twice: GATE-TWIN-01 (M2, §32.9) on the registry graph that gates
  routing in the ingest closure, and this gate on the full graph.
  Plus: gaps census published, control-total residuals published per county, both lanes' coverage stated, memory
  stated per world, and a cross-border check (Kansas City MO/KS, DC/MD/VA, NYC/NJ/CT; Detroit–Windsor on lane O)
  finds 0 truncated ≤ 60-minute routes against an unclipped reference build.
- **DECIDE-ATLAS-01 (M3).** Is lane T close enough to lane O for catchment shares? Measure the median absolute
  cluster-share difference across 10 US metros; ≤ 2 pp registers "lane T admissible for shipped shares", otherwise
  "lane O only, internal". Both outcomes close M3 (ADJ-7). The same reading settles BET-DATA-2 (§32.9) at M3; a
  fail keeps `AssetbaseOdbl` for catchments (B2 BET-B2-5).
- **KILL-ATLAS-1 (standing refusal, not a gate).** No request, the owner's included, turns an `unknown` attribute into
  a printed number without new evidence. The owner may ratify a different *rendering* (a map colour per knowledge
  state), never imputation. Fallback: none needed; refusal 700 is the behaviour.
- **KILL-ATLAS-2 (M3).** If GATE-ATLAS-01 fails twice, entity resolution drops to the deterministic cascade only;
  fuzzy matches stay unmerged Assertions and the gaps census reports them as `conflicted`.

### 13.9 OPEN

| ID | Item | Owner · due | Fail-closed default |
|---|---|---|---|
| OPEN-ATLAS-1 | "Major cemetery" threshold (acreage or activity) | owner · M2 | No "major" filter |
| OPEN-ATLAS-2 | ODbL status of cached OSRM matrices (E354) | data lead · M2 | Lane O outputs stay in the ODbL store |
| OPEN-ATLAS-4 | Counts of BGs, DAs, CBSAs, CMAs, counties [U] | data lead · M0 | Recompute at ingest |
| OPEN-ATLAS-7 | US crematory count (C017) | data lead · M2 | Crematory status `Unknown` unless evidenced |
| OPEN-ATLAS-8 | OSRM build memory and time, buffered US/CA extracts [U] | runtime lead · M2 | Buffered extracts |

Held in §32: the Canadian lane-T road source is OPEN-DATA-4 (no lane T in Canada); the active-cemetery denominator
is OPEN-DATA-8 and the unswept state board registries OPEN-DATA-5 (both M2; `Unknown` unless evidenced); the THC
licence is OPEN-DATA-3 (T1 internal; geometry export refused). Held in §9 with §13 as owner: Canadian demand origins
and the CMA delineation vintage are OPEN-SUP-1 (M2; census-division support, no CD → CMA edge).

### 13.10 What it does not claim

- No site is asserted to be operating, solvent, licensed, compliant or for sale; status is a category with a source.
- No remaining inventory, case volume or trust balance is asserted for any named site without evidence.
- No catchment or market definition is a competition-law conclusion.
- Drive times are lane-and-vintage model outputs, not travel guarantees.
- The Canadian graph is not comparable in completeness to the US graph, and the gaps census says so.

## 14. Demand: population, mortality, nowcast, disposition mix and share

Demand is the one exogenous stream every other subsystem consumes: deaths by place, time and basis, how families
choose a disposition, and which operator they choose. It is built as a **coarse national field at county/census-
division support plus focal event worlds spawned from it** (H-B2-E, SURVIVE amended). The field is calibrated where
public data exist. Focal worlds (FS-1 and its family) are where cases, removals and coolers happen. Demand forecasts
are scored honestly, but at wedge scale they are a realism check, not a value claim (ADJ-8).

### 14.1 What it owns and decisions served

**Owns.** Population projections (county/CD × single or five-year age × sex × year); mortality forecasts by basis
(residence, occurrence); the provisional-data nowcast and its vintage snapshots; disposition mix by channel; share of
catchment deaths by operator with an outside option; the demand cube; `spawn`, which turns field + footprint + truth
family + seed into a focal world's arrival streams; the real-world forecast registration lane.

**Decisions served.** Cooler, retort, crew and fleet capacity (§16); preneed maturity timing (§19); cemetery
inventory run-out (§18); acquisition and de novo context (§23); the realism of every gym world (§26).

**Base facts.**

- US deaths: 2024 final 3,072,666; 2025 provisional 3,094,593 (records as of 2026-05-10) (E320).
- Canada deaths: 2024 326,779 (13-10-0708, released 2026-01-13) (E326).
- US cremation: CANA 57.2% (2021) → 62.8% (2025), 1.40 pp/yr; Canada 74.0% → 77.4%; CANA's 2030 projections
  69.1% / 81.1%, with growth "decelerating" (E238).
- Final-data lag about 11–13 months (E377). Provisional completeness: under 25% in the first weeks historically,
  at least 94% within 8 weeks recently; NCHS reweights with completeness models (E380).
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
skill, sizes the wedge's coolers.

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

### 14.3 Decisions

- **ADR-DEMAND-01 Support and basis.** The field's support is county (US) or census division (Canada) × age × sex
  × month. Every count carries `Basis::{Residence, Occurrence}`; the two never sum (R8:109; INV-DEMAND-1). Block-
  group demand is a projection from static age shares at render time, never a stored cube. Why: 39.2 M cells per draw
  at county support is 9.34 GiB at W = 64 draws (f32); BG support would be 219 B cells, 816 GiB, 87× (`b2_fermi.py`).
- **ADR-DEMAND-02 Population.** US: in-house cohort-component projection from Census PEP Vintage 2025 county
  characteristics, constrained to the 2023 national projections, because there are no official US county
  projections (E325; C018 PARTIALLY_SUPPORTED). Canada: StatCan 17-10-0162 official CD projections (2025–2050) enter
  as a `Transferred` prior (E326). Each PEP vintage revises back to 2020, so every projection records its vintage
  (E378). 65+ net migration is the weakest component (R8:73) and carries its own UU term.
- **ADR-DEMAND-03 Mortality.** A hierarchical small-area Poisson/negative-binomial model (E382) with Li–Lee
  coherence across areas and MinT reconciliation (R8:89); shocks (pandemic, heat, opioid waves) are L4 UU, not
  fitted (R8:116); historical fitting applies a registered, versioned shock mask that excludes or down-weights
  the 2020–2022 COVID waves, its window checked on 2023–2025 holdouts. Mandatory baselines: BL-D0 seasonal naive,
  BL-D1 life table × population, BL-D2 NB-GLM (R8:128–131), and BL-D-RW persistence (X4). A model that loses to
  BL-D0 or BL-D-RW ships the better of the two.
- **ADR-DEMAND-04 Data clocks (ADJ-8).** US: WONDER Provisional county × month via a scheduled, operator-exported
  TSV, because the WONDER API is national-only (E321) and WONDER keeps no vintages (E322). The importer snapshots each
  export as a vintage from M0 week 1 (TARGET). Chain-ladder nowcasting runs on these owned vintages; a missed
  snapshot degrades the triangle, it does not destroy it. Canada: 13-10-0768 is a monthly-batch lane with an explicit
  `Stale` state (on 2026-11-28: releaseTime 2026-07-09T08:30, cubeEndDate 2026-05-02; X4 §1); revisions are recovered
  from 13-10-0783. NCHS VSRR is history only: archived 2026-11-18, weekly files frozen 2023-09-27 (E323).
- **ADR-DEMAND-05 Suppression.** WONDER cells of 1–9 are stored as `Suppressed{lo: 0, hi: 9}` (plus state-minus-
  county backfill as a Derived Claim, E378) and never published; every output is a model estimate. Rates on fewer
  than 20 deaths are flagged unreliable (E321; C032 VERIFIED). Publication guards are §32's (250–299).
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
  and a Transferred US prior [U]; indigent and unclaimed cases are a planted stream (PX-DC-11, E395).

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
```

- **Forecast registrations** are FMT-FCST-1 `ForecastRecord`s (§10.6): issued before the resolving vintage exists
  (INV-P4), never edited; a missing slot scores at the baseline (PX-DC-19). Demand adds only its estimands.
- **Provisional vintages** are FMT-VINTAGE-1 manifests (§32.4) with FMT-TAPE-1 entries (§10.6): one record per
  pull, content-hashed; the nowcast triangle is rebuilt from these only. `LaneView` renders their lane state.
- Every scored receipt names the forecast-ledger digest, and the gym's mortality-noise axis takes its amplitude from
  real forecast residuals: the one declared edge between the real-world lane and the gym (X4 A-9).
- **Memory.** The national demand field is 9.34 GiB at W = 64 draws (39.2 M cells × 64 × 4 B f32), memory-mapped
  rather than resident (X7 §3.4). The 26.45 GiB stated for FS-3 at W = 64 (ADJ-12) is §19's active-contract state
  (2,218,860 contracts × 200 B × 64), not the demand cube; FS-3 uses a cohort or weighted-sample representation.
  M0–M1 worlds stay within the 512 MiB wedge budget because a focal world carries one metro, not the field.

### 14.5 Invariants and guards

- **INV-DEMAND-1.** Residence and occurrence counts never sum or difference; a mixed-basis aggregate refuses under
  §8–§9's units/support block (100–109).
- **INV-DEMAND-2.** No published cell has 1–9 deaths and no published rate rests on fewer than 20 (C032); outputs
  from L-SUP inputs are model estimates and say so.
- **INV-DEMAND-3.** For every origin and segment, Σ operator shares + outside option = 1, and the outside option is
  never dropped (720).
- **INV-DEMAND-4.** A `Stale` lane renders as stale, with its last release and cube end; it is never presented as
  current (721).
- **INV-DEMAND-5.** Forecasts are registered before their resolution data exist (INV-P4); scoring uses the vintage
  named in the registration.
- **INV-DEMAND-6.** Demand skill at wedge scale is reported as realism, never as a dollar value (ADJ-8).
- **INV-DEMAND-7.** No per-family demand, price or share attribute exists; segments are population-level (ethics).

### 14.6 Refusals (block 720–749; exit 3)

| Code | Name | `fix_cmd` / `fix_hint` |
|---|---|---|
| 720 | `OutsideOptionOmitted` | `fdcare demand share show --def <h>` / "keep A₀" |
| 721 | `StaleLaneAsCurrent` | `fdcare demand lanes` / "render `Stale` with last release" |
| 722 | `ShareSupportTooFine` (calibrated share, one home) | `fdcare demand share show --def <h> --support cluster` |
| 723 | `DemandSupportRefused` (stored block-group cube) | `fdcare demand show --geo G --basis B` / "project shares" |
| 724 | `MixLawfulnessUnknown` (AH/NOR share in a jurisdiction without a lawful row) | `fdcare rules show --jur J` |
| 725 | `VintageUnnamed` (score or receipt without a vintage or ledger digest) | `fdcare demand vintage list` |
| 740 | `SpawnFieldMismatch` (world's field digest ≠ registered field) | `fdcare demand spawn --field <d>` |
| 741 | `SpawnOutsideEnvelope` (arrivals outside GATE-SPAWN-01's envelope) | `fdcare demand spawn check <w>` |

Sub-family DEMAND (720–749) exits 3. 721 refuses presenting a stale lane as current; the stale lane itself is a
knowledge state, not a refusal (ADJ-8). Basis mixing is a 100–109 refusal (§8–§9); suppression and licence leaks are
250–299 (§32).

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
| `fdcare demand spawn --flagship S --footprint F --family T [--field <d>]` (Sim; seed sealed) | execute | M1 |
| `fdcare demand spawn check <world>` | read | M1 |

Envelope fields: `basis`, `support`, `lane_state`, `vintage`, `knowledge_state`, `suppressed_cells`, `uu_terms[]`.
`next_actions` on a stale lane is "wait for the next release or import an operator export"; on a suppressed cell
it names the coarser support that would be publishable. **May:** read, import a file the operator exported, register
forecasts, spawn Sim worlds. **May not:** fetch WONDER by scraping (the operator exports it), publish any count, or
use a demand figure to target a family; there is no verb that does any of these.

### 14.8 Gates, decide records and kills

- **GATE-DEMAND-00 (M0, machinery).** The vintage importer snapshots, hashes and replays; the chain-ladder rebuilds
  identically from stored vintages; 0 published cells of 1–9 in a fuzzed export of 10,000 renders; `Stale` renders
  correctly on a frozen fixture of the 2026-11-28 StatCan state. Deterministic.
- **GATE-SPAWN-01 (M1, machinery realism).** For FS-1 worlds: mean cases per home in [150, 300] per year (E374:
  ≈ 187 SCI core, 268 Carriage, 202 national) and right skew across homes no flatter than the empirical skews of
  CBP size classes and TX crematory volumes (E335, E345: TX max 6,519 vs mean 629.9). B2's Huff homes at
  399.6–585.8 cases/yr fail the mean bound; the gate was re-derived to catch exactly that (X7).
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
- **DECIDE-DEMAND-02 (registered M2, month 12; descriptive).** Channel mix over 8 SCI quarters (Q1-27 … Q4-28): a
  quarterly issuer test at n = 8 has power 0.229, so the record is descriptive only (B2 BET-B2-4). It accrues as
  each quarter is filed; the eighth lands after month 24, so no milestone waits on it.
- **KILL-DEMAND-1.** If DECIDE-DEMAND-01 reads "no lift" in a domain at M4, that domain's shipped demand engine is
  cohort-component (BL-D1) plus seasonal naive (BL-D0) with a descriptive CUSUM monitor, and no ML-lift claim
  appears anywhere (fallback pre-named; X4; §32 cites this kill).
- **KILL-SPAWN-1.** If GATE-SPAWN-01 fails twice, focal worlds calibrate their own arrivals from footprint priors and
  the national field ships as a separate descriptive product, uncoupled from the gym.
- **BET-DEMAND-1 (M3).** Block-group projection from static age shares reproduces county totals within the stated UU
  on a 2020→2025 hindcast (B2 BET-B2-1). Annual county hindcasts have n_eff 9.8–23.1 and are descriptive only.

### 14.9 OPEN

| ID | Item | Owner · due | Fail-closed default |
|---|---|---|---|
| OPEN-DEMAND-1 | WONDER export cadence the operator will sustain | owner · M0 | Monthly; gaps render `Missing` |
| OPEN-DEMAND-2 | US ME/coroner caseload source [U] | data lead · M1 | Transferred StatCan prior, labelled |
| OPEN-DEMAND-3 | State disposition-mix tabulations (E375) | data lead · M2 | Mix `ModelledUncalibrated` |
| OPEN-DEMAND-4 | Heritage decay rate | owner · M2 | Family axis {fast, slow, none} |

Whether StatCan 13-10-0768 resumes a monthly cadence is OPEN-FCST-2 (§10; `Stale` state on, n_eff 0 while paused).

### 14.10 What it does not claim

- No forecast is a prediction of any named home's volume; per-home figures are cluster shares with CV.
- No count is published from suppressed inputs; outputs are model estimates.
- Demand skill at wedge scale is not money; the value tier is set by §16's machinery and the M2 split (ADJ-1).
- Share models describe population choice; they are not market definitions or competition findings (§13.3).

## 15. The case and the custody chain

Custody is where deathcare error is irreversible: a cremation cannot be undone, a burial of the wrong person is found
late or never, and a body held warm is harmed hour by hour. The design rule is therefore narrow and strict.
**The kernel records, checks and refuses; licensed humans perform and attest; authorization, performance and
observation are three different records** (ADJ-2; X6). Count conservation is necessary and never sufficient. No
agent verb, action class or constructor exists for any custody act (INV-P8).

### 15.1 What it owns and decisions served

**Owns.** The case register (provider-scoped `CaseId`, channel, authorizing-agent role); decedent identity keys and
tag digests; the custody state machine and its bilateral legs; the projection of reserved-act records minted by
`fdcare-authd` (M2; Sim stand-in from the sealer's HumanActModel before that); deadline obligations and holding
clocks from the law pack (§24); the discrepancy register; typed interlocks and advisories; exposure meters.

**Decisions served.** The release precondition for every irreversible act (the check that §16's schedules must pass);
feasibility constraints for cooler, crew and retort plans; the safety endpoints the gym scores (§26); the owner's
assurance that the system cannot advance a body it has not seen two people sign for.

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

**Why realized incidents cannot be the test** (DERIVATION; B6 T9; IW-03): at 1.5–4.0 × 10⁻⁴ per provider-year,
80–150 provider-years of wedge operation expect 0.012–0.060 catastrophic events. Showing a halving of a 2.5 × 10⁻⁴
rate needs 80,279 provider-years. Zero failures in n trials bound the rate at 95% only to 1 − 0.05^(1/n): 4.87% at
n = 60, 9.5% at 30; 59 planted cases per family are needed to bound a mechanism miss rate below 5%.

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
  producing a `TagDigest`; both digests are mandatory and must match the case token (X7). A missing countersignature
  past its window sets `CustodyUnknown`: downstream custody acts refuse 127 (exit 3) and an InvestigationCase opens.
  It closes only when a licensed human performs `DiscrepancyClosed` through authd; the agent prepares that packet,
  and insufficient evidence leaves the case refusing 127. Why: handoffs are the catastrophic point (E306), and
  third-party custody grows when capacity is tight (§15.8, PX-DC-15).
- **ADR-CUST-03 Identity keys.** A `TenantDecedentKey` is salted per tenant and never leaves it. The sealer holds a
  `WorldDecedentKey` for gym worlds. A decedent moving between operators crosses by a signed `TransferReceipt`
  naming both tenant keys' digests, never a shared identifier (X7). No record holds a name, date of birth or address;
  person data stays in the tenant vault behind a `VaultRef` (INV-P10).
- **ADR-CUST-04 Clocks are law-pack rows.** `HoldingClock`, `WaitingPeriod` and `DeadlineObligation` instances are
  generated from the jurisdiction's law pack (§24), never typed by hand, and each carries a P2 `LegalClock` (rule,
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
- **ADR-CUST-06 Safety is a hazard integral, never a price.** Every step runs deterministic per-decedent checks.
  Exposure meters integrate EX-1…EX-6 (§15.4). Expected incidents = Σᵢ ∫ λᵢ(load)·exposureᵢ dt, printed with "seed"
  provenance (C065 PARTIALLY_SUPPORTED). A candidate is non-inferior to BL-2 when the one-sided upper bound of
  Δhazard does not exceed a registered non-monetary margin, default 0; the margin is the owner's normative call (C092
  VERIFIED; OPEN-GYM-11). Safety endpoints are never converted to dollars (INV-P6).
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

### 15.4 Types and interfaces (DESIGN)

```rust
// fdcare-world::custody (state, legs, clocks, discrepancies); act records minted only by fdcare-authd (M2) or the
// sealer's HumanActModel in Sim. Times are P2's DcInstant, TemporalStamp and LegalClock. std-only,
// forbid(unsafe_code).
pub struct CaseRecord { id: CaseId /* provider-scoped */, decedent: TenantDecedentKey, channel: Channel,
                        jurisdiction: JurisdictionId, authorizing_role: PartyRole /* role only, no names */,
                        opened: DcInstant }
pub enum Channel { AtNeed, MaturedPreneed { contract: ContractId }, DirectBrand }
pub enum Storage { None { since: DcInstant }, DryIce { since: DcInstant },
                   Embalmed { at: DcInstant, act: PerformedActRef /* EmbalmingAuthorization row */ },
                   Refrigerated { since: DcInstant, setpoint: Qty<DegF>,
                                  reading: Option<ClaimRef /* Interval<DegF>, P2 §8 */>,
                                  read_at: Option<DcInstant>, max_age: Duration } }
pub enum CustodyState {
    NotInCustody,
    InCustody { holder: PartyRole, at: Location /* site, unit, bay */, storage: Storage },
    InTransfer { from: PartyRole, to: PartyRole, give: CustodyLegId, countersign_by: DcInstant,
                 vehicle: Option<AssetId> },                // Give leg recorded; Receive leg due
    InProcess { unit: AssetId, kind: DispositionKind },     // retort, AH vessel, NOR vessel
    CremainsHeld { at: Location }, Interred { space: SpaceId },
    Released { to: PartyRole }, TransferredOut { receipt: TransferReceiptId },
    CustodyUnknown { since: DcInstant, investigation: InvestigationId },
}
pub struct CustodyLeg { world: WorldId, case: CaseId, act: ReservedActRow /* CustodyTransfer{leg} */,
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
pub struct ObservationRecord { subject: CaseId, kind: ObsKind /* tag read | temperature | photo */,
                               reading: ClaimRef, observer: ObserverRef /* device or second person */,
                               stamp: TemporalStamp, sig: SignatureRef } // needs no authd; never moves custody
pub struct ActPacket { act: ReservedActRow, subject: SubjectId, items: Vec<PacketItem>,
                       prepared_by: PrincipalRef, deadline: DcInstant } // an agent may prepare; a human performs
pub struct PacketItem { requirement: RequirementRef, claim: ClaimRef, state: TriState, hard: bool }
pub enum Readiness { Ready, Missing { hard: NonEmpty<RequirementRef> } }   // computed from items; never stored
pub struct HoldingClock { from: CustodyEventId,
                          clock: LegalClock /* ClockRule::Limit; discharged_by Refrigerated | Embalmed
                                               | DryIce | Disposed */ }
pub struct WaitingPeriod { anchor: EventRef, clock: LegalClock /* ClockRule::MinimumWait */, gates: ReservedActRow }
pub struct DeadlineObligation { subject: CaseId, kind: DeadlineKind, clock: LegalClock, due: DcInstant,
                                advisory_lead: Qty<Hour> }
pub enum DeadlineKind { RefrigerateBy, EmbalmOrRefrigerateBy, DispositionWithin, PermitWithin, DcFileWithin }
pub struct Discrepancy { id: DiscrepancyId, kind: DiscrepancyKind, subject: CaseId, opened: DcInstant,
                         evidence: Vec<ClaimRef>,
                         closed_by: Option<PerformedActRef /* DiscrepancyClosed */> }      // FMT-CUSTODY-2
pub enum DiscrepancyKind { IdentityMismatch, UnrecordedTransfer, UnilateralLeg, ClockBreach, StorageExcursion,
                           RecipientMismatch }  // space and deposit kinds live in §18 and §19
```

- **Phases are types.** Irreversible transitions, §18 interments and sales, and §20 money-out events take a
  `PerformedActRef`; an `AuthorizedActRef` in that slot fails to compile (GATE-CUSTODY-00). A performed act that is
  later disputed is a runtime state: the transition re-reads the record and refuses 124 while a `Disputed` record is
  open. Observations need no authd and project as discrepancies until a performed act agrees (ADR-CUST-01).
- **Storage is evidence, not a setting.** A refrigerated body discharges a holding clock only on a current reading:
  an interval at or below the pack's bound, no older than `max_age`. A reading above the bound opens
  `StorageExcursion` and accrues EX-1. A reading that straddles the bound (4.4 °C against 40 °F is
  `Indeterminate{BoundStraddled}`, P2 §8) or is stale leaves the clock running (fail-closed) and raises an advisory.
  A setpoint alone discharges nothing (E299).
- **Packet readiness.** `Readiness` is computed from the items on every read. A packet with a missing hard item
  returns to its preparer and is listed apart from ready packets in `act status` and triage, never hidden, so a
  licensed human's queue holds ready packets (IW-02).
- **FMT-CUSTODY-1** (custody leg wire record, keyed per X6 by world, role, case, act kind, occurrence, prior state
  digest, rule edition, packet digest and expiry, and chained per device by `device_seq` and `prev`). Frozen at M1;
  field devices and the FS-1 trace both emit it.
- **FMT-CUSTODY-2** (discrepancy record). Frozen at M1.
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
| Release to retort, vessel or grave | stage 2 done; waiting period discharged; permit Known; not `CustodyUnknown` |
| Release of cremated remains | recipient role matches authorization; tag chain unbroken |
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

- **INV-CUST-1 (conservation).** At every instant each decedent token is in exactly one `CustodyState`; intake,
  disposition and transfer counts conserve per site and day. Necessary, never sufficient (§15.2).
- **INV-CUST-2 (bilateral).** Custody moves only on two signed legs for one occurrence with matching tag digests. A
  Give leg alone leaves the case `InTransfer` until `countersign_by`, with the giver still the accountable holder,
  the body counted in the occupancy of the unit it is in and every clock running (§27.7); past `countersign_by`, a
  `UnilateralLeg` discrepancy opens (126) and the case becomes `CustodyUnknown` (127).
- **INV-CUST-3 (phases).** An authorization record never changes `CustodyState`; only performed legs do, and an
  observation projects as a discrepancy until a performed leg agrees. Slots that need performance take
  `PerformedActRef`, so phase confusion is a compile error.
- **INV-CUST-4 (irreversible acts).** Release to retort, vessel or grave, release of cremains and disinterment
  require all of: stage-2 identity match; authorization performed, in scope and not disputed; waiting period
  discharged; permit
  `Known`; no open discrepancy on the case; not `CustodyUnknown`; no open right-to-control objection. The check runs
  at the authoritative transition and is proven by compile-fail tests (X6).
- **INV-CUST-5.** Every holding clock is either discharged or running; past its limit it opens `ClockBreach`
  and accrues EX-1. Breaches are never netted against early discharges.
- **INV-CUST-6.** Discrepancies are closed only by a human `DiscrepancyClosed` act (`PerformedActRef`); agents may
  annotate, never close.
- **INV-CUST-7.** No decedent or family PII in any custody record, fixture or log; `VaultRef` only (INV-P10).
- **INV-CUST-8.** Safety endpoints are never priced, discounted or traded against money (INV-P6).
- **G-CUSTODY.** Conservation plus a signed bilateral transfer at every hand-off, run before any schedule or
  receipt is emitted.
- **G-HOLD.** Cooler admission ≤ rated capacity, counting interlocked and advisory-held cases, so two cases cannot
  take the last bay; a "case aged > N days" advisory per registered quantile.
- **G-IRREV.** INV-CUST-4 evaluated on the exact state digest named in the release packet; a stale digest refuses
  (exit 6, §27's conflict family).

### 15.6 Refusals (block 120–129; exit 3)

Sub-family CUSTODY (120–129) exits 3 (family rule per §11.4).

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
{ "data": { "custody": { "case": "C-…", "state": "InCustody", "storage": "Refrigerated", "bay": "CC1-B07" } },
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
| prepare a draft EDRS packet for a licensed human | |

### 15.8 Gates, decide records and kills

- **GATE-CUSTODY-00 (M0, machinery).** Compile-fail tests: no public constructor for `ActRecord` or `ActRef`
  outside authd and the sealer; no `CustodyState` transition API that takes fewer than two legs; no agent action
  class for any row of the registry; an `AuthorizedActRef` passed where a `PerformedActRef` is required fails to
  compile; no `ObservationRecord` constructs a custody transition; no override path exists for 121 or 125–129.
  KATs: a refrigerated reading that straddles 40 °F leaves the holding clock running; a setpoint without a reading
  discharges nothing. The S0/S1/S2 fixture: the checker flags S1 (EX-1 = 30 body-h) and S2 (`IdentityMismatch`),
  while a count-only control passes all three. KA-DC-8: conservation with planted residuals is a `StudyFault`.
- **GATE-CUSTODY-01 (M1, mechanism enumeration with a Sev-0 halt; X4).** For each mechanism class (token swap,
  unilateral leg, unrefrigerated clock breach, cooler overflow, EDRS outage, authorization out of scope, waiting
  period, cremains recipient mismatch, right-to-control objection, act on `CustodyUnknown`), planted cases are placed
  in count-conserving schedules: at least 100 token swaps and 100 clock breaches, and ≥ 59 plants for every other
  class. Pass = the checker catches every plant and the count-only control catches 0 of the swap and breach plants.
  Arithmetic: a checker with a true 1% miss rate passes 100/100 with probability 0.99¹⁰⁰ = 0.366, and 0 misses in
  200 bound the miss rate at 1.49% (95%). **Any single miss is a Sev-0 halt**: the milestone stops until the
  mechanism is root-caused and a regression plant is added. This is machinery, so it is an exit gate (ADJ-7).
- **GATE-CUSTODY-02 (M1, backlog separation; IW-03).** In a planted-backlog world, EX-2 and EX-3 rise within one
  simulated week under the planted policy and do not rise under BL-2. Falsifier: no separation within one simulated
  month means the meters are not measuring backlog, and the gym may not use them as endpoints.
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
  coverage gap is published in the gate record. KILL-DC-WEDGE (§5) fires only when failures touch ≥ 2 requirement
  classes (X4 A-13).

### 15.9 OPEN

| ID | Item | Owner · due | Fail-closed default |
|---|---|---|---|
| OPEN-CUST-4 | EDRS roles per state (C124) | law lead · M2 | Agents never submit; may prepare a draft for a human |
| OPEN-CUST-6 | Seed rate calibration from board discipline data (E304) | data lead · M3 | Seeds labelled "seed" |
| OPEN-CUST-7 | Photo and location retention period for field legs | owner · M1 | Shortest the law pack allows |
| OPEN-R8-4 | Holding and refrigeration clocks outside FL, MN, WA (P2 §8) | §15 law lead · M1 | Treat as reserved |

Held elsewhere: the TX holding, wait and signer rows are OPEN-LAW-1 (§24, due M0 week 1; Sim default); the
right-to-control basis per state is OPEN-AUTH-2 (§27; interlock until a human attests); removal and transfer
licensing is OPEN-WORK-1 (§22; licensed funeral director only); the custody non-inferiority margin is OPEN-GYM-11
(§26, M1; default 0).

### 15.10 What it does not claim

- The system never verifies identity, attests custody, authorizes a disposition or releases remains; the four
  corresponding flags are constant false (§S12).
- Passing the custody gates shows the checker catches planted mechanisms; it does not show that a real operator
  using it will have fewer incidents, which 80–150 provider-years cannot show.
- Expected-incident figures are seed-rate products, not calibrated probabilities.
- Clock rows marked `Indeterminate` are not legal advice about what the law requires.

## 16. Operations: intake, dispatch, staffing, care centres, cremation and trade, fleet; the reservation register

Operations turns arrivals (§14) into removals, cooler bays, preparation, chapels, retort slots, trade orders and
vehicle legs, under the custody constraints of §15. Its value is measured **first in safety and feasibility** (zero
double-bookings, zero clock or custody breaches, infeasibility stated explicitly) and only then in dollars, where it
is tens of thousands per cluster-year, under 1% of revenue (ADJ-1). Operations is built first because it exercises
the machinery; the value split is read as a diagnostic at M1 and decided at M2 (ADJ-1; DECIDE-GYM-VALUE-01).

### 16.1 What it owns and decisions served

**Owns.** The shared reservation register (`fdcare-world::ops`); planning snapshots; local heuristics per resource;
the consolidated incremental-cost rule; `check()`, the release precondition every schedule passes; candidates,
envelopes and DecisionCards (`fdcare-world::decide` through M1, `fdcare-decide` by ADR at M2; ADJ-13); the
discrete-event simulation of FS-1 operations.

**Decisions served.** Removal dispatch and crew rosters; cooler admission and surge; retort sequencing, maintenance
windows and trade overflow; chapel and preparation slots; vehicle assignment; pooling and care-centre sizing for §23.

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
- **ADR-OPS-06 Physics graduates only on evidence.** Thermal, retort-shell and refractory physics enter only when a
  study shows ≥ 2% of FS-1 cost or a binding safety constraint (ADJ-11); retort-shell heat is ±3.33 pp of preheat.

### 16.4 Types and interfaces: the reservation register (DESIGN)

```rust
// fdcare-world::ops (register, check); fdcare-world::decide (candidates) and ::cards (§23.4) through M1. std-only.
pub enum ResourceKind { CoolerBay { class: BayClass }, Retort { class: RetortClass }, AhVessel, NorVessel,
                        PrepRoom, Chapel, Crew { licence: LicenceClass }, Vehicle { class: VehicleClass },
                        TradeSlot { provider: OperatorId } }
pub struct Reservation { id: ReservationId, bundle: CandidateId, resource: ResourceId, kind: ResourceKind,
                         window: HalfOpen<DcInstant>, qty: Qty<Slot>, holder: HolderRef /* case | plan */,
                         predecessor: Option<ReservationId>, evidence: Vec<ClaimRef>,
                         expiry: DcInstant, version: u64, state: ResvState }            // FMT-RESERVATION-1
pub enum ResvState { Proposed, Held, Confirmed, Superseded { by: ReservationId } /* own re-plan only */,
                     Released, Expired }                              // provider-side: Requested | Acknowledged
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
  (INV-OPS-1); a candidate's reservations share its `CandidateId` and commit together (INV-OPS-8); a release, expiry
  or supersession is an event, never a delete. Frozen at M1.
- Receipts carry the world binding, elapsed and civil time, provider evidence states (forecast, requested,
  acknowledged, expired), cash and obligation deltas, bounds and the authority rows touched (B4).

### 16.5 Intake and first-call answering

Pooled answering is a queue; a single home is not. Erlang-A with a 6-minute handle and 1-minute mean patience (E388,
ASSUMED pooled centre):

| Calls/h | Staff | P(wait) | P(abandon) |
|---:|---:|---:|---:|
| 8 | 2 | 16.43% | 12.50% |
| 8 | 3 | 4.22% | 2.86% |
| 20 | 3 | 25.07% | 17.43% |
| 20 | 4 | 11.44% | 7.20% |

- A single home sees about 1–5 first calls a day: no queue, so pooling is the only intake lever.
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

### 16.8 Preparation, chapels, cremation and trade

- **Preparation.** Formaldehyde limits (OSHA 1910.1048: PEL 0.75 ppm TWA, STEL 2 ppm, action level 0.5 ppm; R7:418)
  are constraints on prep-room hours, never priced. Chapels are interval scheduling with registered religious
  windows. Hub-and-spoke preparation follows a p-median with √n pooling, offset by extra legs and handoffs (EX-4).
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
- **INV-OPS-2.** Every plan is computed on a named snapshot version; a stale version refuses through the common
  conflict path (exit 6, §28).
- **INV-OPS-3.** Costs in plans are marginal consolidated costs; internal transfer prices never enter (158).
- **INV-OPS-4.** Infeasibility is reported with a witness constraint set, never silently relaxed; no plan drops a
  custody, clock or licence constraint to become feasible.
- **INV-OPS-5.** Safety and feasibility endpoints are reported before money in every card and receipt (ADJ-1).
- **INV-OPS-6.** Every external commitment (trade acceptance, vendor order) is an AgentEffect awaiting a human; a
  provider acknowledgement is evidence, not confirmation, until recorded.
- **INV-OPS-7.** Each cremation, AH or NOR start is a human act; schedules propose start windows only (B7 R1).
- **INV-OPS-8 (all or none).** A candidate's reservations commit together against its snapshot version or not at
  all: a stale version exits 6 (§28) and a conflict refuses 150 with nothing held. Only the author's own re-plan
  may supersede its reservations; another plan's live reservation is never preempted.

### 16.11 Refusals (block 150–159; exit 3)

| Code | Name | `fix_cmd` / `fix_hint` | B4-G02 mutant |
|---|---|---|---|
| 150 | `ReservationConflict` | `fdcare ops reservations --resource R` | 1 |
| 151 | `ReservationReleasedReuse` | `fdcare ops plan --from-snapshot latest` | 2 |
| 152 | `CapabilityMismatch` (bariatric, licence, vehicle class) | `fdcare ops capacity show --class C` | 3, 7 |
| 153 | `InfeasibleItinerary` | `fdcare ops card <cand> --witness` | 8 |
| 154 | `TradeCapacityUnconfirmed` (dates or slot not acknowledged) | `fdcare ops trade status <order>` | 9 |
| 155 | `NoAdmissibleFallback` (unit and backup down together) | `fdcare ops plan --what surge` | 10 |
| 156 | `OutsidePermittedEnvelope` (retort hours, cycle class) | `fdcare rules show --jur J --topic air` | 6 |
| 157 | `DuplicateCommitment` (one trade accepted twice) | `fdcare ops trade status <order>` | 11 |
| 158 | `TransferPriceAsCost` | `fdcare ops plan --cost marginal` | — |

Sub-family OPS (150–159) exits 3 (family rule per §11.4). Mutant 5 (missing handoff or divergent token) refuses
126 (§15). Mutants 4 and 12 (a callback authorizing a
different action; authority revised after freeze) are authority refusals in 300–349 (§27). 159 is spare; 160–199
are left to §17–§23.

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
| `fdcare ops trade quote --case C` / `trade status <order>` | prepare / read | M1 |
| `fdcare intake board` | read | M1 |
| `fdcare cluster synergy --what pool-coolers [--footprint F]` | read | M2 |

Cards and receipts lead with `feasibility`, `custody_exposure` and `clock_margin`, then `cost_marginal`, `bounds` and
`authority[]`. `next_actions` on an infeasible plan names the witness constraint and the admissible relaxations (surge
rack, trade, extended shift) with who must approve each. **May:** plan, check, reserve and release internal resources
in Sim; in Shadow, draft reservations with `ops plan` that are scored against the tenant's own acts and never reach
a live board (§27.5; `ops reserve` in Shadow refuses 329); re-sequence around interlocks; quote trade. **May not:**
start a cremation, accept a trade or vendor order, change wages, hours or headcount, or buy equipment; those are
human acts or §23 decisions.

### 16.13 Gates, decide records and kills

- **GATE-OPS-01 (M0, known answers; B4-G01).** KA-DC-31 ($80; `Infeasible` witness); queue values within 1e-5 of
  the recursions (KA-DC-1, KA-DC-30, the Erlang-A table); the M_t/G/∞ tail under sinusoidal λ(t) (KA-DC-27) and
  the two-retort hot-loading makespan (KA-DC-28); B4's FS-1 cooler figures (M/G/32/32 blocks 0.465% at load
  20.548 and 14.321% at 32.877; minima for ≤ 1% are 31 and 45 slots); B4's FL trust-arithmetic path ($4,350)
  against R4's two-item per-item path ($4,160), $190 a contract and $38,000 on 200 (X3 L10; E246). Deterministic.
- **GATE-OPS-02 (M1, 12 mutants; B4-G02).** All 12 mutants of §16.11 are refused with the stated code, and across
  a 10⁵-event fuzz the register never exceeds capacity net of outages (INV-OPS-1) and no candidate commits partially
  (INV-OPS-8).
- **GATE-OPS-06 (M1, card check).** The DecisionCard reports a flip margin and both plans on a fixture whose plan
  flips when one envelope parameter crosses a registered margin (X3). The G06 envelope flip itself is GATE-CAP-02
  (M2, §23).
- **GATE-POOL-01 (M2, IW-07).** KA-DC-30 reproduces; synergy is non-increasing in drive time across 100 generated
  footprints; the footprint-matched null shows no synergy.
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
  mode (no agent reservations), and DECIDE-OPS-01 is not run.

### 16.14 OPEN

| ID | Item | Owner · due | Fail-closed default |
|---|---|---|---|
| OPEN-OPS-1 | Cooler mean hold calibration (E344) | data lead · M2 | Family axis {2, 3, 4, 5} d |
| OPEN-OPS-2 | Trade fee distribution beyond $300–500 | owner · M1 | $350 base, family axis |
| OPEN-OPS-3 | FLSA on-call treatment of removal crews [U] | law lead · M1 | All on-call time counted as worked |
| OPEN-OPS-4 | Retort counts per cluster (E359) | data lead · M2 | Synthetic FS-1 retorts only |
| OPEN-OPS-5 | CP-SAT oracle provenance review | runtime lead · M1 | No external solver |
| OPEN-OPS-6 | Single-person removal rules per state | law lead · M1 | Two-person removals everywhere |

### 16.15 What it does not claim

- No operations dollar figure is a forecast for a real operator; FS-1 is synthetic and its levers are small.
- Queue sizing assumes the stated hold times and arrival rates; real occupancy data would change it.
- A feasible schedule is not authorization to perform anything it contains.

```PART-REGISTERS
ADR-ATLAS-01 | Registry graph; every attribute a Claim with a knowledge state | §13.3
ADR-ATLAS-02 | M0 tabular skeleton in fdcare-ingest; routing and full graph M2+; never an exit gate | §13.3
ADR-ATLAS-03 | Two routing lanes (O: OSRM/OSM in ODbL store; T: TIGER, US only), never mixed | §13.3
ADR-ATLAS-04 | Opaque SiteId/OriginId joins; AssetbaseCore and AssetbaseOdbl stores; no osm_id in core | §13.3
ADR-ATLAS-05 | CatchmentDef (soft, hashed) distinct from MarketDef; no competition-law claim | §13.3
FMT-ATLAS-1 | Site node record keyed by SiteId; vintages append | §13.4
FMT-ATLAS-2 | Gaps census row per jurisdiction × attribute × vintage | §13.4
INV-ATLAS-1 | Non-known attribute states render the state, never a number (G-RENDER) | §13.5
INV-ATLAS-2 | Every node carries identity keys, source_vintage and lane | §13.5
INV-ATLAS-3 | Merges only via recorded SameAs events; un-merge appends | §13.5
INV-ATLAS-4 | No OSM-derived value or osm_id in any core artifact; a non-opaque join key refuses 254 | §13.5
INV-ATLAS-5 | Every drive time names lane and vintage; mixed-lane aggregates refuse | §13.5
INV-ATLAS-6 | OperatingStatus is a category, never a probability | §13.5
INV-ATLAS-7 | Inventory unknown unless archetype-classed; mausoleum/columbarium not_observable | §13.5
INV-ATLAS-8 | County control totals reconciled each refresh; residuals published | §13.5
FDCARE-REF-700 | UnknownAttributeNoNumber (KILL-ATLAS-1): render or query stage; ingest stage is §32's 262 | §13.6
FDCARE-REF-701 | SilentMerge | §13.6
ALIAS FDCARE-REF-702 → FDCARE-REF-254 | NonOpaqueJoinKey retired; §32's 254 (exit 7) | §13.6
FDCARE-REF-703 | MixedRoutingLanes | §13.6
FDCARE-REF-704 | RoutingLaneOutOfCoverage (lane T outside the US) | §13.6
FDCARE-REF-705 | CatchmentDefMismatch | §13.6
FDCARE-REF-706 | ArchetypeTransferUnclassed | §13.6
FDCARE-REF-707 | UnregisteredSiteFilter | §13.6
GATE-ATLAS-00 | M0 skeleton loads with lanes; 0 naked numbers in 10,000 renders; lane lint | §13.8
GATE-ATLAS-01 | M3 run 2 of the ≥ 57/60 audit (CT, CO, NY; run 1 is GATE-TWIN-01); cross-border check | §13.8
DECIDE-ATLAS-01 | M3 lane T vs lane O cluster-share difference ≤ 2 pp across 10 metros; settles BET-DATA-2 | §13.8
KILL-ATLAS-1 | Standing refusal: no imputed number for an unknown attribute | §13.8
KILL-ATLAS-2 | Two GATE-ATLAS-01 failures → deterministic-cascade matching only | §13.8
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
NOTE | Referenced, owned elsewhere: OPEN-SUP-1 (P2 §9.6, §13 as owner); 262, the ingest stage of 700 (§32.7) | §13
ADR-DEMAND-01 | County/CD × age × sex × month support; basis tagged; no stored BG cube | §14.3
ADR-DEMAND-02 | In-house US cohort-component; StatCan CD projections as Transferred prior | §14.3
ADR-DEMAND-03 | Hierarchical NB mortality; baselines BL-D0/D1/D2/D-RW; COVID shock mask; loser ships baseline | §14.3
ADR-DEMAND-04 | Data clocks: operator-exported WONDER TSV snapshots; StatCan monthly lane with Stale | §14.3
ADR-DEMAND-05 | Suppressed cells stored [0, 9], never published | §14.3
ADR-DEMAND-06 | Nested disposition choice; matured-preneed election from contract register | §14.3
ADR-DEMAND-07 | Huff → nested logit share with heritage and constant outside option; cluster support | §14.3
ADR-DEMAND-08 | spawn() in fdcare-world::demand; truth sealed; residence-to-occurrence map; crate by ADR at M2 | §14.3
ALIAS FMT-DEMAND-1 → FMT-FCST-1 | Forecast registration is §10.6's ForecastRecord | §14.4
ALIAS FMT-DEMAND-2 → FMT-VINTAGE-1 | Provisional vintage is §32.4's manifest | §14.4
NOTE | CountCell is §9.4's (fdcare-core::count); SubjectId is §9.4's; act refs are §12.4's | §14.4, §15.4
NOTE | DecisionCard is §23.4's one card; §16.4 adds only AlternativeBody::Ops(CandidateId) | §16.4
INV-DEMAND-1 | Residence and occurrence never sum | §14.5
INV-DEMAND-2 | No published cell of 1–9 or rate on < 20 deaths | §14.5
INV-DEMAND-3 | Shares plus outside option sum to 1; outside option never dropped | §14.5
INV-DEMAND-4 | Stale lanes render stale | §14.5
INV-DEMAND-5 | Forecasts registered before resolution; scored on the named vintage | §14.5
INV-DEMAND-6 | Wedge-scale demand skill is realism, never dollars | §14.5
INV-DEMAND-7 | No per-family demand, price or share attribute | §14.5
FDCARE-REF-720 | OutsideOptionOmitted | §14.6
FDCARE-REF-721 | StaleLaneAsCurrent | §14.6
FDCARE-REF-722 | ShareSupportTooFine | §14.6
FDCARE-REF-723 | DemandSupportRefused (stored BG cube) | §14.6
FDCARE-REF-724 | MixLawfulnessUnknown (AH/NOR share without a lawful row) | §14.6
FDCARE-REF-725 | VintageUnnamed | §14.6
FDCARE-REF-740 | SpawnFieldMismatch | §14.6
FDCARE-REF-741 | SpawnOutsideEnvelope | §14.6
GATE-DEMAND-00 | M0 vintage importer, chain-ladder replay, suppression fuzz, Stale rendering | §14.8
GATE-SPAWN-01 | M1 mean cases/home in [150, 300] and empirical right skew | §14.8
DECIDE-DEMAND-01 | Model vs BL-D0 and BL-D-RW per domain; registered M1, M2 diagnostic, M4 decision | §14.8
DECIDE-DEMAND-02 | Descriptive SCI channel-mix record over 8 quarters (registered M2) | §14.8
KILL-DEMAND-1 | No lift at M4 in a domain → BL-D1 + BL-D0 + CUSUM monitor; no ML-lift claim | §14.8
ALIAS KILL-DATA-3 → KILL-DEMAND-1 | §32's copy of the demand kill | §14.8
KILL-SPAWN-1 | Two GATE-SPAWN-01 failures → focal worlds self-calibrate; field ships separately | §14.8
BET-DEMAND-1 | BG projection from static shares reproduces county totals on hindcast (M3) | §14.8
OPEN-DEMAND-1 | Sustained WONDER export cadence | §14.9
OPEN-DEMAND-2 | US ME/coroner caseload source | §14.9
OPEN-DEMAND-3 | State disposition-mix tabulations | §14.9
OPEN-DEMAND-4 | Heritage decay rate | §14.9
ALIAS OPEN-DEMAND-5 → OPEN-FCST-2 | StatCan 13-10-0768 resumption | §14.9
ADR-CUST-01 | Authorization, performance and observation are separate records | §15.3
ADR-CUST-02 | Bilateral legs, dual TagDigest; missing countersign → CustodyUnknown (127) to DiscrepancyClosed | §15.3
ADR-CUST-03 | TenantDecedentKey vs sealer WorldDecedentKey; TransferReceipt across operators | §15.3
ADR-CUST-04 | Clocks are law-pack rows as P2 LegalClocks; unverified rows Sim default, else Indeterminate | §15.3
ADR-CUST-05 | Holds: typed interlocks (objection never expires, D5), advisories (D7), self-withdrawal | §15.3
ADR-CUST-06 | Safety as hazard integral with non-inferiority margin; never priced | §15.3
ADR-CUST-07 | Degraded modes for EDRS and authd outages; device-chained late legs | §15.3
ADR-CUST-08 | Workload denominators from one versioned case trace | §15.3
FMT-CUSTODY-1 | Custody leg wire record, device-chained | §15.4
FMT-CUSTODY-2 | Discrepancy record | §15.4
INV-CUST-1 | Per-decedent single state and count conservation (necessary only) | §15.5
INV-CUST-2 | Custody moves only on two signed legs; an open Give leg is InTransfer, then 126/127 | §15.5
INV-CUST-3 | Authorization never changes CustodyState; performance slots take PerformedActRef | §15.5
INV-CUST-4 | Irreversible-act preconditions at the authoritative transition | §15.5
INV-CUST-5 | Clocks discharged or running; breaches never netted | §15.5
INV-CUST-6 | Discrepancies closed only by a human DiscrepancyClosed act | §15.5
INV-CUST-7 | No decedent or family PII in custody records | §15.5
INV-CUST-8 | Safety endpoints never priced | §15.5
G-CUSTODY | Conservation plus bilateral signed transfer before any schedule or receipt | §15.5
G-HOLD | Cooler admission ≤ rated capacity counting held cases; aged-case advisory | §15.5
G-IRREV | INV-CUST-4 on the release packet's exact state digest | §15.5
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
GATE-CUSTODY-00 | M0 compile-fail tests (phase types, no override on 121/125–129), storage KATs, S0/S1/S2 | §15.8
GATE-CUSTODY-01 | M1 mechanism enumeration with Sev-0 halt | §15.8
GATE-CUSTODY-02 | M1 planted-backlog separation of EX-2/EX-3 | §15.8
DECIDE-CUST-01 | TTL soft hold vs advisory-only; registered and read at M1 on D6's criteria | §15.8
ALIAS DECIDE-AUTH-HOLD-01 → DECIDE-CUST-01 | D6's soft-hold record | §15.8
KILL-CUST-1 | Repeated Sev-0 miss → act class human-scheduled in Sim | §15.8
ALIAS OPEN-CUST-1 → OPEN-LAW-1 | TX holding, waiting-period and signer rows | §15.9
ALIAS OPEN-CUST-2 → OPEN-AUTH-2 | Right-to-control basis per state | §15.9
ALIAS OPEN-CUST-3 → OPEN-WORK-1 | Removal and transfer licensing per state | §15.9
OPEN-CUST-4 | EDRS roles per state; agents never submit, may prepare a draft | §15.9
ALIAS OPEN-SURF-3 → OPEN-CUST-4 | EDRS agent role | §15.9
ALIAS OPEN-CUST-5 → OPEN-GYM-11 | Custody-hazard non-inferiority margin | §15.9
OPEN-CUST-6 | Catastrophic seed-rate calibration | §15.9
OPEN-CUST-7 | Field photo and location retention | §15.9
OPEN-R8-4 | Holding and refrigeration clocks outside FL, MN, WA; §15 law lead, M1; treat as reserved | §15.9
ADR-OPS-01 | A′: local heuristics + reservation register + consolidated cost rule + check() | §16.3
ADR-OPS-02 | check() is the release precondition for schedules and orders | §16.3
ADR-OPS-03 | Marginal consolidated cost; trade fee $350 base, family axis $300–500; $420 unsourced | §16.3
ADR-OPS-04 | DES with human dwell from the sealed HumanActModel | §16.3
ADR-OPS-05 | Solver ladder; Infeasible is a result | §16.3
ADR-OPS-06 | Physics graduates only at ≥ 2% of FS-1 cost or a binding safety constraint | §16.3
FMT-RESERVATION-1 | Append-only reservation event; candidate-bundled, all-or-none commit | §16.4
KA-DC-27 | Mt/G/∞ occupancy tail under a sinusoidal λ(t) (R8:450) | §16.7
KA-DC-28 | Two-retort hot-loading optimal makespan (R8:451) | §16.8
KA-DC-30 | Cooler pooling known answer: 2 × 9 at load 5 (3.75%) vs 18 at load 10 (0.71%) | §16.7
KA-DC-31 | $80 trade fixture and its Infeasible variant | §16.8
INV-OPS-1 | Σ live qty(r, t) ≤ capacity(r, t) − outage(r, t) | §16.10
INV-OPS-2 | Plans bound to a named snapshot version | §16.10
INV-OPS-3 | No internal transfer prices as costs | §16.10
INV-OPS-4 | Infeasibility reported with witness; no constraint dropped | §16.10
INV-OPS-5 | Safety and feasibility reported before money | §16.10
INV-OPS-6 | External commitments are AgentEffects awaiting a human | §16.10
INV-OPS-7 | Each cremation, AH or NOR start is a human act | §16.10
INV-OPS-8 | A candidate's reservations commit all-or-none against its snapshot version | §16.10
FDCARE-REF-150 | ReservationConflict | §16.11
FDCARE-REF-151 | ReservationReleasedReuse | §16.11
FDCARE-REF-152 | CapabilityMismatch | §16.11
FDCARE-REF-153 | InfeasibleItinerary | §16.11
FDCARE-REF-154 | TradeCapacityUnconfirmed | §16.11
FDCARE-REF-155 | NoAdmissibleFallback | §16.11
FDCARE-REF-156 | OutsidePermittedEnvelope | §16.11
FDCARE-REF-157 | DuplicateCommitment | §16.11
FDCARE-REF-158 | TransferPriceAsCost (159 spare; 160–199 left to §17–§23) | §16.11
GATE-OPS-01 | M0 operations known answers; B4 FL trust-path fixture ($4,350 vs $4,160) | §16.13
GATE-OPS-02 | M1 twelve mutants refused; capacity and all-or-none commits hold under fuzz | §16.13
GATE-OPS-06 | M1 card check: flip margin and both plans reported (the G06 flip is GATE-CAP-02) | §16.13
GATE-POOL-01 | M2 pooling known answer, drive-time monotonicity, footprint-matched null | §16.13
DECIDE-OPS-01 | M2 value of A′: CRN-paired ΔS LB ≥ max($25k, 0.5% contribution); C is DECIDE-CAP-01 | §16.13
ALIAS DECIDE-OPS-02 → DECIDE-GYM-VALUE-01 | Operations value-split row (M1 diagnostic, M2 decision) | §16.13
KILL-OPS-1 | GATE-OPS-02 failure → heuristics with record-only register | §16.13
OPEN-OPS-1 | Cooler mean hold calibration | §16.14
OPEN-OPS-2 | Trade fee distribution | §16.14
OPEN-OPS-3 | FLSA on-call treatment of removal crews | §16.14
OPEN-OPS-4 | Retort counts per cluster | §16.14
OPEN-OPS-5 | CP-SAT oracle provenance review | §16.14
OPEN-OPS-6 | Single-person removal rules per state | §16.14
```
