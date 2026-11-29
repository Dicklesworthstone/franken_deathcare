## 32. The public-data lane

### 32.1 What it owns and decisions served

The public-data lane owns US and Canadian public-data ingestion, the five-lane licence and privacy firewall,
Day-1 vintage snapshotting, the register-before-resolve public validation tape (`IW-06`), the issuer-neutral
public-company mirror (SCI and Carriage EX-99.1 plus `KAT-DC-19`/`KAT-DC-33`), the M0–M1 tabular national
asset skeleton, M2+ continental drive-time catchments and published ignorance map (`IW-13`), and live
public validation corpora (`E320`–`E379`, `ADJ-8`, `ADJ-12`). It also owns the rights and identity contracts that
every admitted artifact carries (requirement G): the composite `SourceRights` label and the storage lane derived
from it (`ADR-DATA-06`), transformation lineage and ODbL derivation classes (`ADR-DATA-07`), terms rows by theme ×
source × region × release (`ADR-DATA-08`), the versioned CDC source-edition adapter (`ADR-DATA-09`), the source
rows' benchmark denominators (`ADR-DATA-10`), review-then-import of acquired evidence, the data side of track T-B
and of the rights-aware decision information market (`ADR-DATA-11`), the field-level release contract with
bounded release timing (`ADR-DATA-12`), and the data side of the suite crossing contract (`ADR-DATA-13`, T-H). It
runs the ingest side of §13's subject-typed cascades (`ADR-ATLAS-06`) and builds §13's use-qualified routing
artifacts (`ADR-ATLAS-07`); §13 owns the acquisition catalog (`ADR-ATLAS-08`, FMT-ATLAS-4) and §14 the benchmark
specs (`ADR-DEMAND-09`).

**Crate home (§S9):** Ingestion, mirrors, lane classifiers, PII strippers, and M2+ routing live in the
separate ingest workspace crate **`fdcare-ingest`** (`mirror`, `sources`, `lanes`, `snapshot`, `quarantine`,
`assetbase_core`, `assetbase_odbl`, `edgar`, `routing` [M2]). `fdcare-ingest` MAY link `fsqlite =0.5.1`
read-only with `asupersync 0.6.2` confined inside the ingest closure (`INV-P7`). Vintage manifests
(`FMT-VINTAGE-1`) are written by `fdcare-ingest::snapshot` and cross to main in listed formats (`INV-SUB-1`).
The forecast registry, the vintage tape and resolution are §10's (`fdcare-ledger::forecast`, `::tape`) and demand
decisions are §14's; this section feeds them. The main workspace consumes published artifacts read-only via
**`fdcare-world::atlas`**.

**Base rates and audited facts served:**
- **Catalog census (`FACT`, `E370`, Appendix E):** 143 curated US + Canada sources (`T0: 64`, `T1: 32`,
  `T1-SA: 2`, `T2: 35`, `T3: 10`; verified `V: 97`, partial `P: 29`, `V/P: 9`, unverified `U: 7`, `V/U: 1`).
- **Node layer vs. active denominator (`FACT`, `E330`, `E376`, `C017 [VERIFIED]`):** USGS NSD holds
  `187,289` cemetery points; the sum of commercial (`5,049` CBP NAICS 812220), nonprofit (`9,643` IRS
  501(c)(13)), and public/special-district (`~775` QCEW/CoG overlap) operators yields an upper bound of
  `<= 15,467` (`8.3%` of NSD points). The sets overlap and count operators, not operated cemeteries (`E376`), so
  the share of mapped cemeteries with public operational status is not derivable here (`OPEN-DATA-8`).
- **Denominators differ by source (`FACT`, R3-R02; App. L, Census CBP glossary):** CBP counts employer
  establishments, each classified by its primary activity, and its employee-size classes measure employment, not
  case volume; a combination funeral home and cemetery is one establishment under one NAICS code, so `15,183`
  (812210) and `5,049` (812220) do not partition the provider network. Texas crematory throughput (`3.03`) counts
  cremations at the crematory, a different service stage from the funeral case. One death may legitimately yield
  a funeral case, a trade cremation and a cemetery service: three linked episodes, one decedent (`ADR-DATA-10`;
  §14's `ADR-DEMAND-09`).
- **Three national unobservables (`FACT`, `E373`–`E375`, `C017 [VERIFIED]`):** Zero free public sources
  report (1) remaining cemetery inventory (graves, crypts, niches), (2) per-funeral-home case volumes, or
  (3) per-entity preneed or perpetual-care trust balances. The twin MUST render knowledge states, never
  imputed node numbers (`KILL-ATLAS-1`, §13.8).
- **Mortality clocks (`FACT`, `E321`, `E323`, `C018 [PARTIAL]`, `C032 [VERIFIED]`, `ADJ P5`):** CDC WONDER
  Provisional provides county × month counts with `1–9` suppression (stored fail-closed as `[0, 9]`) via
  web query only (XML-POST API is national-only); NCHS VSRR dashboards were archived `2026-11-18`. The current
  WONDER help (R3-R04; App. L, read `2026-11-29`) flags a rate unreliable when the relative width of its 95%
  confidence interval exceeds `160%` of the rate; the fewer-than-20-deaths rule applied before the February 2026
  release of 2024 final data; provisional counts for earlier weeks "may increase or decrease" on revision; infant
  age groups keep their own rules (rates not shown below 20 infant deaths; for 0–9 infant deaths the matching live
  births are suppressed too). The page states `1–9` in one place and `0–9` in another (`OPEN-DATA-1`). Its
  data-use terms permit statistical reporting and analysis only, forbid any attempt to learn the identity of a
  person or establishment or to research re-identification, and forbid presenting statistics, rates included,
  that represent nine or fewer deaths (R3-R04; App. L; reading against FDC uses: `OPEN-DATA-9`). Live
  StatCan WDS metadata (`2026-11-28`, `13-10-0768`) showed `releaseTime 2026-07-09T08:30` and `cubeEndDate
  2026-05-02` (20 weeks silent; revisions archived in `13-10-0783`).
- **Public operator calibration (`FACT`, `E206`, `E273`, `E361`, `C020 [PARTIAL]`, `C033 [VERIFIED]`):**
  SCI (CIK `89089`) and Carriage (CIK `1016281`) disclose operating KPIs in 8-K EX-99.1 HTML tables absent
  from XBRL; SCI's FY2025 contract-liability roll-forward foots exactly (`$7,563,664K = $1,779,266K +
  $5,784,398K`, `E273`), holding the `$14,559K` preneed-trust and `$17,106K` perpetual-care differences
  (`E273`; `R4:831`) as `conflicted` residuals.
- **Declared edge into the gym (`DESIGN`, `X4 A-9`):** Resolved real-world forecast residuals calibrate the
  amplitude and prune misspecified classes of the gym's mortality-misspecification axis; every gym receipt
  cites the forecast-ledger digest it conditioned on.

### 32.2 Verdicts on method

| Candidate | Verdict | Role in this plan | Anchors |
|---|---|---|---|
| Issuer mirror as wedge | KILL (wedge) | M0 sanity mirror + `KAT-DC-19/33` footing | `H-B5-A` (`bb-9ul`), X4 |
| Full national twin in M0 | DOWNGRADE | M0–M1 skeleton + tape; M2+ routing | `H-B5-B` (`bb-pun`), ADJ-12 |
| Fully attributed graph | KILL | Registry graph + knowledge states + gaps | `H-B2-F` (`bb-rfa`), X7 |
| Day-0 archive & tape | ADOPT (am.) | M0 Wk1 TARGET; WONDER TSV + StatCan Stale | `IW-06`, X4 A-5, ADJ-8 |
| Asset graph + gaps map | ADOPT (ph.) | Tabular M0–M1; M2+ 857.6 M + CA roads/CMAs | `IW-13`, X7 §3.4, ADJ-12 |
| Pooled 0/40; outcome gate | KILL | Mechanism `GATE-DATA-01`; `DECIDE-DEMAND-01` | X4 A-4/A-6, ADJ-7 |
| One exclusive lane per artifact | REPLACE | `SourceRights` product; lane derived (`ADR-DATA-06`) | R3-S05, Req. G |
| Opaque key as ODbL independence | KILL | Lineage + derivation class + ODbL bundle (`-07`) | R3-S06, Req. G |
| Overture Places / non-Places split | REPLACE | Theme × source × region × release rows (`-08`) | R3-S07 |
| One monotone `< 20` WONDER rule | REPLACE | Source-edition adapter; `< 20` kept as policy (`-09`) | R3-R04 |
| Id cascade as site `SameAs` | REPLACE | Two typed cascades at ingest (`-05`; ATLAS-06) | R3-S04, Req. G |
| Road lines as a routable network | DOWNGRADE | Use-qualified artifacts (`-03`; ATLAS-07) | R3-S14 |
| Benchmarks as one denominator | REPLACE | Denominators on source rows (`-10`; DEMAND-09) | R3-R02 |
| Gaps as permanent ignorance | EXTEND | Review-then-import of acquisitions (`-11`) | R3-R06, D04, suite B |
| Pseudonymous fields as anonymous | KILL | Field-level release contract; timing slots (`-12`) | R3-M19, M20 |

### 32.3 Decisions

- **`ADR-DATA-01` — Five licence/privacy lanes as derived storage, and the opaque-ID store split (`DESIGN`,
  `ADJ-12`, `E331`, `E354`, `C032 [VERIFIED]`).** From commit 1 every ingested artifact is stored in exactly one
  lane, and that lane is **derived** from its complete `SourceRights` label (`ADR-DATA-06`), never set:
  `L-CORE` (`T0`/`T1`), `L-ODBL` (`T1-SA`: OSM PBFs, OSRM matrices/isochrones built from OSM, **IL IDFPR
  `3.06`** establishment rows, and the Overture themes whose terms rows say ODbL — Base, Buildings, Divisions,
  Transportation — `ADR-DATA-08`), `L-SUP` (`T1-SUP`: CDC WONDER sub-national cells), `L-INT` (`T2`
  internal calibration only — including **FL FGDL `4.15`** with Find-a-Grave fields stripped at ingest per
  `E353`, NCHS record-level microdata `1.07` (aggregates only cross; `OPEN-DATA-9`) and natural-person licensee
  rows of `3.06`, `3.08` and `3.09` (`INV-DATA-7`), the IL rows keeping their ODbL obligations in the label).
  `L-BAN` is the `T3` blocklist: an exclusion is a policy disposition that holds no bytes, not a licence
  (`SourceDisposition::Excluded`). **THC Atlas `4.14`** (catalog `T1`, no licence stated, `E353`) is `L-CORE`
  for internal use, as `ADJ-12` rules; its label's terms stay `Unconfirmed`, so its geometry is never exported,
  fixtured or released until `OPEN-DATA-3` confirms reuse terms (`FDCARE-REF-260`). WONDER cells and `1.07`
  carry purposes `{StatisticalReportingAnalysis}` that `G-LANE` checks per sink (`OPEN-DATA-9`). Overture Places
  and Addresses rows carry their per-provider or per-source permissive terms as attribution obligations in
  `L-CORE`. `fdcare-ingest` emits two independent content-addressed artifacts — **`AssetbaseCore`** (`L-CORE`)
  and **`AssetbaseOdbl`** (`L-ODBL`) — joined exclusively by opaque `SiteId` or `OriginId`. `osm_id` MUST NEVER
  appear in `AssetbaseCore` (`E331`, `X7 §3.5`). The opaque key is necessary, not sufficient: whether a core layer
  is independent of ODbL inputs is decided by its lineage (`ADR-DATA-07`), not by its store or its keys.

- **`ADR-DATA-02` — Day-1 vintage snapshotter and per-domain validation clocks (`DESIGN`, `IW-06`, `ADJ-8`,
  `ADJ P5`, `E320`–`E326`).** Every pull writes an immutable `SourceManifest` recording `pull_date_utc`, `fetched`,
  `data_vintage`, `pop_vintage`, `content_sha256`, `terms_sha256`, the complete `rights` label (terms status,
  purposes, obligations, export, retention; `ADR-DATA-06`), its `lineage` (`ADR-DATA-07`), the source `edition`
  whose rules interpret it (`ADR-DATA-09`), the source's `access` state and, when it answers one, the
  `acquisition` it resolves (`ADR-DATA-11`), and `pii_stripped_attestation`. Starting
  snapshots in M0 Week 1 is a **TARGET** (`ADJ-8`), not an irreversibility claim. Cadences follow verified
  endpoint mechanics: (1) US national WONDER XML-POST automated weekly; (2) US state, top-50 metro-county and
  the wedge's calibration counties (`X4 A-9`, §14) via signed monthly operator-exported WONDER Provisional TSV
  manifests (zero automated web-form scraping, `E321`), falling back to quarter × county where monthly cells
  suppress; (3) StatCan `13-10-0768` via WDS REST API as a **monthly-batch nowcast lane** carrying an
  explicit `KnowledgeState::Stale` state whenever `cubeEndDate` lags beyond the declared staleness threshold
  (`P5`; revision history recovered from `13-10-0783`). Missed operator pulls degrade to `Stale`, never
  silent backfill. A pull whose `terms_sha256` differs from the last admitted one is held (`G-TERMS-DRIFT`).
  The same snapshotter (`fdcare-ingest::sources`) may register a law edition's sources (§24), so a changed
  content digest is detected rather than awaited.

- **`ADR-DATA-03` — Phased national twin, continental routing budget, and ignorance map (`DESIGN`, `IW-13`,
  `ADJ-12`, `X7 §3.4`, `KILL-ATLAS-1`).** M0–M1 delivers the tabular `L-CORE` site skeleton and published
  `atlas gaps` ignorance map inside `fdcare-ingest` within the M0–M1 `<= 512 MiB` memory envelope (`X2`,
  `ADJ-12`), keeping continental GIS off M0/M1 gates. M2+ builds continental catchments inside
  `fdcare-ingest`, budgeting all **`857.6 M` stored OD pairs** (`30.0 M` K=25 nearest sites + `<= 630.9 M`
  `<= 60`-min isochrone pairs + `196.6 M` site × market pairs; `DERIVATION`, `X7 §3.4`), adding a non-TIGER
  Canadian road graph (StatCan RNF or NRCan NRN `[U]`, `OPEN-DATA-4`) alongside US TIGER/Line (`4.17`) and
  Canadian CMAs/CAs alongside 935 US CBSAs. `fdcare-ingest::routing` builds each artifact under §13's use
  qualification (`ADR-ATLAS-07`; R3-S14: `RoutingQualification`, `709`, GATE-ATLAS-03). The StatCan RNF lacks
  one-way streets, dead ends and other obstacles and is not recommended for emergency dispatch (App. L, StatCan
  2025 RNF guide), so `OPEN-DATA-4` closes on topology and use fitness, not on availability; a permissive licence
  plus road lines is not a routable operational network.
  The `9.3 GiB` (`W=64`) national demand cube MUST be mmap-backed;
  FS-3 contract memory is budgeted explicitly per world (`0.41 GiB/world`, `26.45 GiB` at `W=64`, `ADJ-12`).
  Every atlas attribute carries a knowledge state; zero numeric imputation on unmeasured attributes.

- **`ADR-DATA-04` — Issuer-neutral EDGAR mirror and fixed comparable base (`DESIGN`, `E206`, `E273`, `E361`,
  `C020 [PARTIAL]`, `C033 [VERIFIED]`).** `fdcare-ingest::edgar` polls SEC EDGAR at `<= 10 req/s` with a
  declared org `User-Agent`, parsing SCI (`CIK 89089`) and Carriage (`CIK 1016281`) 8-K EX-99.1 HTML tables
  plus XBRL deferred-revenue and trust facts. Each comparable-location series MUST carry its
  `comparable_base_year`; splicing rows across SCI's annual comparable-base reset is refused
  (`FDCARE-REF-261`). `KAT-DC-19` verifies SCI's FY2025 contract-liability roll-forward, footing exactly
  (`$7,563,664K = $1,779,266K + $5,784,398K`, `E273`), with the `$14,559K` and `$17,106K` gaps carried as
  `conflicted` R3 residuals (`R4:831`); `KAT-DC-33` verifies non-splicing (`KAT-DC-20` keeps R4's meaning,
  the mirror-policy identities).
  Hillenbrand is excluded as an operating issuer (sold Batesville `2023-02-01`, `E236`, `X4 #26`).

- **`ADR-DATA-05` — Access etiquette, PII stripping, entity resolution, and crosswalks (`DESIGN`, `E325`,
  `E334`, `E340`, `E348`, `E355`, `E378`, `INV-P10`).** Ingestors MUST enforce publisher limits: Census bulk
  `www2` or keyed API (keyless redirects to `missing_key.html`, `E325`); BLS API v1/v2 (flat downloads 403,
  `E340`); Oct-2025 CPI `SEGD02` shutdown gap stored as `CountCell::MissingShutdown`, with no number in the
  cell (`E340`–`E341`; any interpolation is a separate `ModelledUncalibrated` Claim, §7); USGS
  OGC API `api.waterdata.usgs.gov` only (legacy WaterServices retires Q1 2027, `E355`); SSURGO dig index
  derived from Shallow Excavations + Animal Mortality Burial (no cemetery interpretation exists, `E355`);
  lookup-only state registries limited to manual spot-checks (zero crawlers). An isolated pre-persistence
  stripper deletes VA Gravesite decedent names/dates (`3u66-fxug`, `E334`), parcel owner names (`E356`),
  CA DCA individual home addresses (`E348`), and FGDL Find-a-Grave columns (`E353`). Entity resolution runs
  §13's two typed cascades (`ADR-ATLAS-06`; R3-S04, requirement G), never one: *site identity* — a state
  establishment or crematory licence scoped to its jurisdiction, licence class and subject kind, then
  `FRS_RegistryID`, then `GNIS_ID`/`NSD_PERMANENT_ID`, then geocoded fuzzy name + address with a score — and
  *legal entity* — `EIN`/`CRA_BN`, then state corporation registry ids, then fuzzy legal name. Ingest writes each
  identifier as §13.4's `ExternalIdentifier` (issuer, namespace, subject kind, validity interval) and each match
  as a proposed `SameAs::Site`, `SameAs::LegalEntity` or `RelationClaim` (`OperatesAt`, `CoLocatedWith`,
  `SuccessorTo`, `PermitAppliesTo`; FMT-ATLAS-3). An EIN or BN resolves a legal entity and never alone proposes a
  site merge (`708`; App. L, IRS valid EINs and Publication 4485): one entity with five premises stays five
  `SiteId`s. Natural-person licensee rows stay in `L-INT` and yield no core relation (`INV-DATA-7`). Versioned
  geography crosswalks cover CT 2022 planning regions, AK boroughs, and Canada 2021->2026 census boundaries
  (`E378`).

- **`ADR-DATA-06` — Rights are a product of independently enforceable attributes (`DESIGN`, R3-S05,
  requirement G, `ADJ-12`).** An admitted artifact's label is §7.4's `Label` — sensitivity, tenant set and walls —
  whose licence component is this section's `SourceRights`: a `BTreeSet<LicenceObligation>` with source-specific
  attribution, the allowed `purposes`, the permitted `export` forms, `retention` constraints, the `terms` status
  and `lineage`. Each attribute is enforced on its own; none stands in for another. Derivation and joins never
  weaken: obligations and retention constraints unite, purposes and export forms intersect, terms are `Confirmed`
  only when every input's are, sensitivity follows §7's join (NL-7, NL-14). The storage lane is a function of the
  complete label (`storage_lane`, §32.4), and a storage location is never itself proof of independence or lawful
  reuse: `G-LANE` decides every sink from the label, not from the store. Natural-person IL rows are therefore
  `Internal`, purpose-limited to §22 spot checks and ODbL at once (class R-04, App. F.2). A derived moment that
  crosses under `INV-DATA-5` keeps its inputs' obligations and intersected purposes; an obligation is released
  for a class of derivation only by a dated ruling (`OPEN-DATA-10`). Why: one mutually exclusive lane cannot
  carry Internal × ODbL or restricted-purpose × share-alike, so enforcement would rest on an unstated exception.

- **`ADR-DATA-07` — Transformation lineage decides ODbL derivation; share-alike is a product route (`DESIGN`,
  R3-S06; App. L, ODbL 1.0 definitions and §§4.4/4.6, OSMF horizontal-layer and collective-database guidance).**
  Every artifact records a lineage node (`FMT-LINEAGE-1`) naming each input digest and its role: selection,
  deduplication, entity match, coordinate correction, value source, routing, key-only join or rendering. An
  artifact with an ODbL input in any role but a key-only join over keys minted from non-ODbL sources is a
  Derivative Database and carries the ODbL obligations whatever its store or key: filling NSD coordinates from
  OSM, building a "non-OSM cemeteries" layer by subtracting OSM matches, deduplicating against OSM polygons, or a
  `SiteId` minted for a node known only from OSM all make the result ODbL. A core layer is a Collective Database
  component only when its lineage shows independence. A rendering is a Produced Work; public use of a Derivative
  Database or of a Produced Work from one triggers the licence's share-alike and offer obligations, not only
  distribution of the database. Uncertain transformations take a dated ruling (`OPEN-DATA-10`; default:
  Derivative). The ODbL release bundle (`FMT-RELEASE-1`: database or alteration file in machine-readable form,
  licence text, attribution, produced-work notice) is a first-class release route, not a quarantine.

- **`ADR-DATA-08` — Terms rows by theme × source × region × release (`DESIGN`, R3-S07; App. L, Overture
  attribution and Places guide, read `2026-11-29`).** A multi-licence source registers one `TermsRow`
  (`FMT-TERMS-1`) per theme × provider/source × region × release, each with its licence, obligations and terms
  digest. Overture today: Places per provider (CDLA-Permissive-2.0, Apache-2.0 or CC0 1.0); Addresses per country
  or US state, all permissive, some with special terms or attribution; Base, Buildings, Divisions and
  Transportation are ODbL as themes with per-source rows inside (one Transportation source states no licence,
  `OPEN-DATA-11`). An unrecognized combination or a changed release is held (`G-TERMS-DRIFT`, `260`) until a
  named reader admits it. Why: a Places/non-Places binary over-restricts reusable address data and misattributes.

- **`ADR-DATA-09` — Versioned CDC source-edition adapter (`DESIGN`, R3-R04; App. L, CDC provisional help and
  data-use page).** Every WONDER cell is read through the `WonderEdition` in force for its vintage, with distinct
  fields for released count, source-suppressed support, unreliable or not-shown rate, population vintage,
  reporting lag, coding version, signed revision and withdrawn status (`WonderCell`, §32.4; `FMT-SUPP-CELL-1`).
  Reliability is the edition's rule — `MaxRelativeCiWidth { pct: 160 }` from the February 2026 release of 2024
  final data, `MinDeaths(20)` before it — and infant age groups keep their own rules. The project interval
  `[0, 9]` stays the stored fail-closed form but is never called the source's exact support, which the cell
  records separately. A released zero is `Observed(0)`, distinct from a suppressed cell; both stay unpublished
  under the data-use terms. Counts may fall between vintages: a signed revision is stored as such and each
  snapshot keeps its earlier published interpretation; the split into late reports and signed removals is §14's
  revision-aware nowcast (`ADR-DEMAND-04`), never a negative-incidence cell. §14 derives its `ReliabilityTag`
  from the cell's edition (`728` refuses a rate without one); this adapter refuses an ingest write that binds a
  cell to another edition's rules or records program policy as the source's verdict (`271`). **Program rate
  floor:** independent of the edition, no rate on fewer than 20 deaths is published as reliable; this is FDC
  policy (`INV-DEMAND-2`), stricter than the current source rule (exact Poisson 95% intervals: 7 deaths → width
  `166%`, flagged; 8 → `154%`, reliable at source, withheld by the floor; 20 → `93%`; `DERIVATION`, §32.9). A
  coarser total the source releases stays usable at its own support; no derivation narrows or recovers a
  protected cell (`INV-DATA-3`; §14's `ADR-DEMAND-05` withdraws state-minus-county backfill).

- **`ADR-DATA-10` — Source rows carry the denominators §14's benchmark specs need (`DESIGN`, R3-R02; App. L,
  Census CBP glossary).** Every catalog row used as a calibration or validation benchmark carries, in
  `registries/sources.toml`, the fields of §14.4's `BenchmarkSpec`: its `Denominator` (deaths, service episodes
  by stage, establishments by primary activity, sites, legal entities, brands, equipment or employees), coverage,
  reference date and selection mechanism (table in §32.5). A benchmark row without them cannot be read by spawn
  (`729`). The joint calibration from deaths to episodes, sites, entities and equipment, and the stressed-world
  labels, are §14's (`ADR-DEMAND-09`, `ADR-DEMAND-10`); this section supplies the denominators as source facts.

- **`ADR-DATA-11` — Review-then-import of acquired evidence (`DESIGN`, track T-B §32 side, R3 suite B, R3-R06,
  R3-D04; App. L, Texas HSC ch. 712).** §13's acquisition catalog (`ADR-ATLAS-08`, `AcquisitionOpportunity`,
  FMT-ATLAS-4) proposes public-record and records requests, operator log requests, roster checks, measurements,
  licensed datasets and routing validations; agents prepare, humans send, pay or sign (`OPEN-ATLAS-11`). What
  comes back enters only through this section: it is snapshotted as a `SourceManifest` naming the
  `acquisition`, its `access` state (§13.4's `AccessState`), the rights it actually carries — never the rights
  the opportunity expected — and only what it measures (subject, period, scope, redactions), then reviewed by a
  named human before any attribute moves (`ImportReview`, `FMT-IMPORT-1`). Example: Texas HSC §712.041 requires an
  annual statement for each cemetery's fund and subsection (d) makes a copy available to the public on request
  (edition row awaiting a non-author verifier, §24); a retrieved statement enters with its source and period, its
  reuse terms stay `Unconfirmed` until read, and contract-level balances are never inferred from it (`262`). A
  tenant- or partner-labelled result (class R-11) stays in §12's tenant compartment: it may make a tenant view
  `known` but never changes a public artifact's count, state or release time (`ADR-DATA-12`). An excluded source
  records its ground — `PolicyForbidden` or `LicenceRequired` (App. F.3) — and stays unfetched under either (257);
  a negotiated licence is a new source row whose terms are admitted here (260 until then). An import without its
  review, or under rights other than those received, refuses (`270`). Decision regret is recomputed by §26 and
  the cards; this section's measure is decision-relevant closures per acquisition dollar (`DECIDE-DATA-01`).

- **`ADR-DATA-12` — Field-level release contract and bounded release timing (`DESIGN`, R3-M19, R3-M20; App. L,
  OPC PIPEDA interpretation bulletin).** Every field of every sink format is classed `DirectIdentifier`,
  `Pseudonym`, `QuasiIdentifier` (exact times, small sites, rare dispositions, small-cell categories),
  `ProtectedCount`, `Aggregate` or `PublicFact`, with purpose and retention (`ReleaseField`, `FMT-RELEASE-1`).
  A persistent pseudonym is potentially personal information, not anonymization: a public release admits only
  `PublicFact` and `Aggregate` fields, an aggregate only after a recorded re-identification assessment
  (`OPEN-DATA-12`), and event times only at the release support. Release timing is bounded: releases follow a
  published calendar slot, never a data-dependent trigger (a cell crossing 9 → 10 does not move its release),
  and public artifacts are computed from public-label evidence only, so a tenant's acquisition never changes a
  public count, state or release time. The release register lists every export so §12's erasure closure can
  reach it. Red-team tests use synthetic tenants and FDC's own release candidates, never `L-SUP` or `1.07` data,
  whose terms forbid re-identification research (`OPEN-DATA-9`). A release is a plan for a human, never a send.

- **`ADR-DATA-13` — Crossings carry the data side of the suite exchange contract (`DESIGN`, track T-H, R3
  suite A).** Each FMT-CROSS-1 manifest carries a `CrossingContract`: schema digest, rights digest, lineage root,
  source manifests, determinism class (§12.4), producer `ClosureReceipt` (§29.5), uncertainty form and a verification
  status (`SourceInspected` < `Compiled` < `ContractTested` < `FaultTested` < `OperationallyObserved`). A changed
  input digest — a new vintage, a terms change, a revised edition — invalidates exactly the crossings in its
  lineage closure; unrelated crossings keep their evidence. The suite-level contract and compatibility view are
  §29's and §33's; this section fills the fields for every ingest crossing. `CrossingContract` and
  `VerificationStatus` are the suite's one data contract and one maturity scale: §29.12's `BoundaryContract` wraps
  them with its `closure` equal to `producer`, and an arithmetic reproduction is a `ScriptRun` attached to a
  `SourceInspected` claim, not a level of its own. A further level, if ever needed, is added to this enum, never
  to a second one (R3-R11).

### 32.4 Types and persisted formats

```rust
// DESIGN — crate: fdcare-ingest (lanes, snapshot, assetbase_*), in the ingest closure; it links only S0
// fdcare-core (§30.5), whose CivilDate, DcInstant, Digest32, Sha256 and CountCell it uses. Forecast records, the
// vintage rule and tape entries are §10.6's (ForecastRecord FMT-FCST-1, OutcomeVintageRule, TapeEntry FMT-TAPE-1).
// Types both closures read (SourceRights, LineageNode, WonderCell, CrossingContract) live in S0 fdcare-core
// (module `rights`, beside `count`); §32 owns them.
pub enum LicenceLane { CoreT0T1, OdblT1Sa, WonderSuppressed, InternalT2 } // S0 `rights`; derived (ADR-DATA-01)
pub enum FreshnessState { Current, MonthlyBatchPending, Stale { silent_days: u32 } } // → §10's LaneState
pub struct SourceManifest {              // FMT-VINTAGE-1; also the first-capture snapshot record (§12.4)
    pub source_id: String,               // R6 catalog ID, e.g. "1.02", "4.02"
    pub lane: LicenceLane,               // = storage_lane(label, shape); a stored value that disagrees refuses 265
    pub pull_date_utc: CivilDate,        // §8.5; no chrono type crosses
    pub fetched: DcInstant,              // first-capture instant, read by the tape (§10.6)
    pub data_vintage: String,            // e.g. "2026-11", "CY2024", "FY2025-10K"
    pub pop_vintage: Option<String>,     // mandatory on all mortality-rate claims (E320)
    pub content_sha256: Sha256,          // publisher checksum; CAS ids are BLAKE3 (§12.4)
    pub terms_sha256: Sha256,            // a change is held by G-TERMS-DRIFT (260)
    pub rights: SourceRights,            // ADR-DATA-06; absorbs licence_confirmed (→ terms), purpose_restriction
    pub edition: Option<SourceEditionId>,// ADR-DATA-09; mandatory for WONDER sources
    pub access: AccessState,             // §13.4's; the source's access state (ADR-ATLAS-08)
    pub acquisition: Option<AcquisitionId>, // set when the pull answers a §13 AcquisitionOpportunity (ADR-DATA-11)
    pub pii_stripped_attestation: Option<Digest32>,
    pub freshness: FreshnessState,
}
// Counts are §9.4's `CountCell` (fdcare-core::count): Observed, Suppressed { lo: 0, hi: 9 } for WONDER
// sub-national cells (E321), MissingShutdown for CPI SEGD02 Oct-2025 (E340–E341). Ingest writes it as
// FMT-SUPP-CELL-1; main reads the same type.
pub struct AssetbaseCore {
    pub digest: Digest32,
    pub sites: Vec<CoreSiteRecord>,      // opaque SiteId/OriginId only; zero osm_id; lineage shows independence
    pub gaps: Vec<IgnoranceRow>,
}
pub struct AssetbaseOdbl {
    pub digest: Digest32,
    pub core_digest: Digest32,
    pub by_site: Vec<(SiteId, OdblGeom)>, // joined strictly by opaque SiteId/OriginId
}
```

**Composite rights and lineage** (`ADR-DATA-06`, `ADR-DATA-07`; R3-S05, R3-S06; requirement G):

```rust
// §7.4's Label = { rights: SourceRights, tenants, sensitivity, walls }; this is its licence component.
pub enum LicenceObligation {             // a set: every element binds every derivative until a dated ruling
    Attribution { text: Digest32 },      // source- or provider-specific text from its FMT-TERMS-1 row
    ShareAlike { licence: ShareAlikeLicence },  // Odbl10 today; public use triggers the offer duties
    Suppression { rule: SuppressionRuleId },    // NCHS: no statistic or rate on nine or fewer deaths
    NoReidentification,                  // WONDER data-use terms; also bars re-identification research
    NoRedistribution, NoMarketingUse, NoAiTraining,
    AgreementTerms { agreement: Digest32 },     // a tenant or partner data-sharing agreement (R-11)
}
pub enum Purpose { Any, StatisticalReportingAnalysis, Calibration, LicensingSpotCheck, Declared(PurposeId) }
pub enum ExportForm { Raw, ReleaseView, Aggregates, Moments }  // what may leave; ∅ = nothing leaves
pub enum RetentionRule { Indefinite, CurrentVintageOnly, UntilAgreementEnds(Digest32), ErasableOnRequest }
pub enum TermsStatus { Confirmed(TermsKey), Unconfirmed, Held { since: DcInstant } }  // Held: G-TERMS-DRIFT
pub struct SourceRights {
    pub obligations: BTreeSet<LicenceObligation>,   // join: union
    pub purposes: BTreeSet<Purpose>,                 // join: intersection (`Any` is the identity)
    pub export: BTreeSet<ExportForm>,                // join: intersection
    pub retention: BTreeSet<RetentionRule>,          // join: union; every constraint binds
    pub terms: TermsStatus,                          // join: Confirmed only if every input is
    pub lineage: LineageRef,                         // FMT-LINEAGE-1 root; opaque-id substitution keeps it
}
pub enum SourceDisposition { Admitted, Excluded { ground: ExclusionGround } }  // a policy, not a licence
pub enum ExclusionGround { PolicyForbidden { reason: String }, LicenceRequired { licensor: String } }
pub enum Shape { CountTable, RecordLevel, Geometry, Matrix, Document }
// storage_lane(label, shape), first match: sensitivity ≥ Tenant → §12's tenant compartment, never a public lane;
// Suppression ∧ CountTable → WonderSuppressed; sensitivity ≥ Internal → InternalT2; ShareAlike → OdblT1Sa;
// otherwise CoreT0T1. Excluded sources never reach it (257). The lane is where bytes sit, not what they may do.
pub struct LineageNode {                 // FMT-LINEAGE-1, content-addressed (§12.4)
    pub inputs: Vec<(Digest32, InputRole)>, pub transform: Digest32 /* registered transform */,
    pub odbl: OdblClass,                 // computed from inputs and roles; a mismatch refuses 266
}
pub enum InputRole { Selection, Deduplication, EntityMatch, CoordinateCorrection, ValueSource, Routing,
                     KeyOnlyJoin, Rendering }
pub enum OdblClass { NotDerived, CollectiveComponent, DerivativeDatabase, ProducedWork { from: Digest32 },
                     RulingPending }     // RulingPending is treated as DerivativeDatabase (OPEN-DATA-10)
pub struct TermsRow {                    // FMT-TERMS-1: one row per source × theme × provider × region × release
    pub source_id: String, pub theme: Option<String>, pub provider: Option<String>,
    pub region: Option<String>, pub release: Option<String>, pub licence: String,
    pub obligations: BTreeSet<LicenceObligation>, pub terms_sha256: Sha256, pub admitted_by: HumanRoleKey,
}
```

**CDC source-edition adapter** (`ADR-DATA-09`; R3-R04):

```rust
pub struct SourceEditionId { source: String, edition: String /* database release + help-page digest */ }
pub enum ReliabilityRule { MinDeaths(u32), MaxRelativeCiWidth { pct: u32 } } // 20 before Feb 2026; 160 after
pub struct WonderEdition { id: SourceEditionId, effective_from: CivilDate,
    suppressed_display: (u64, u64),      // the source's own rule: (1, 9); the page also says (0, 9) (OPEN-DATA-1)
    reliability: ReliabilityRule, infant: InfantRules, revisions: RevisionSemantics /* Signed */ }
pub struct WonderCell {                  // FMT-SUPP-CELL-1 row; one per cell per vintage, never rewritten
    key: CellKey /* geo × period × stratum */, vintage: Digest32 /* SourceManifest */, edition: SourceEditionId,
    count: CountCell,                    // §9.4; Suppressed { lo: 0, hi: 9 } is the project form
    source_support: Option<(u64, u64)>,  // what the source's rule implies, kept apart from the project interval
    status: CellStatus,                  // Released | SuppressedBySource | NotShown(NotShownReason) | Withdrawn
    rate: RateCell,                      // Released { value, ci95 } | UnreliableBySource | NotShown(reason)
    pop_vintage: String, report_lag_weeks: u16, coding: CodingVersion,
    revision: Option<i64>,               // signed change against the previous vintage; 12 → 11 is −1
}
// The program 20-death floor is applied by the release view, never written into RateCell (271 if it is); §14's
// ReliabilityTag (§14.4) reads both the edition's rule and the program rule.
```

**Identity, routing and benchmarks** are typed elsewhere and written here: §13.4's `ExternalIdentifier`, `SameAs`,
`RelationClaim` (FMT-ATLAS-3), `RoutingQualification` and `AccessState`; §14.4's `BenchmarkSpec` and
`Denominator`. Ingest fills them from source rows (`ADR-DATA-05`, `ADR-DATA-03`, `ADR-DATA-10`).

**Import, release, crossing** (`ADR-DATA-11`–`ADR-DATA-13`; T-B, suite B, R3-M19, R3-M20, T-H):

```rust
pub struct ImportReview {                // FMT-IMPORT-1, append-only; review-then-import of acquired evidence
    manifest: Digest32 /* SourceManifest */, acquisition: AcquisitionId /* §13.4 FMT-ATLAS-4 */,
    received_rights: SourceRights,       // what the response actually carries; never the opportunity's guess
    measures: Vec<(SubjectAttr, CivilDate /* period */)>, redactions: Vec<String>,
    reviewer: HumanRoleKey,              // a human; agent principals cannot construct this record (270)
    verdict: ImportVerdict }             // Admitted | Rejected { reason } | PartlyAdmitted { attrs }
pub enum FieldClass { DirectIdentifier, Pseudonym, QuasiIdentifier, ProtectedCount, Aggregate, PublicFact }
pub struct ReleaseField { name: String, class: FieldClass, purposes: BTreeSet<Purpose>,
    retention: BTreeSet<RetentionRule>, support: Support /* §9.4; times coarsened to the release support */ }
pub struct ReleasePlan {                 // FMT-RELEASE-1; a plan for a human, never a send (ODR-07)
    id: Digest32, sink: Sink, fields: Vec<ReleaseField>, inputs: LineageRef, slot: CalendarSlot,
    reid_assessment: Option<Digest32>, odbl_bundle: Option<Digest32> }
pub enum VerificationStatus { SourceInspected, Compiled, ContractTested, FaultTested, OperationallyObserved }
pub struct CrossingContract {            // header of every FMT-CROSS-1 manifest
    schema: Digest32, rights: Digest32, lineage: LineageRef, manifests: Vec<Digest32>,
    determinism: DeterminismClass /* §12.4 */, producer: Digest32 /* §29.5 ClosureReceipt, FMT-CLOSURE-1 */,
    uncertainty: UncertaintyForm /* §7 */, status: VerificationStatus }
```

| Format ID | Magic · Layout | Owner module | Lane & key invariant |
|---|---|---|---|
| `FMT-CROSS-1` | JSONL or RFC 4180 CSV; UTF-8; fixed cols | `fdcare-ingest` | BLAKE3 manifest; `CrossingContract`. |
| `FMT-VINTAGE-1` | CROSS-1 JSONL + SHA-256 | `fdcare-ingest::snapshot` | Append-only `SourceManifest`. |
| `FMT-ASSETBASE-CORE-1` | CROSS-1 CSV + manifest | `fdcare-ingest::assetbase_core` | L-CORE; SiteId; zero osm_id. |
| `FMT-ASSETBASE-ODBL-1` | CROSS-1 CSV + ODbL | `fdcare-ingest::assetbase_odbl` | L-ODBL; separate; joins by ID. |
| `FMT-SUPP-CELL-1` | CROSS-1 CSV `WonderCell` | `fdcare-ingest::lanes` | L-SUP; edition-bound; no raw export. |
| `FMT-ISSUER-MIRROR-1` | CROSS-1 JSONL + witness | `fdcare-ingest::edgar` | L-CORE EDGAR; base yr; KAT-DC-19/33. |
| `FMT-LINEAGE-1` | CAS node: inputs × roles | `fdcare-ingest::lineage` | Never erased by key swap; 266. |
| `FMT-TERMS-1` | TOML `TermsRow` | `fdcare-ingest::sources` | Theme × source × region × release. |
| `FMT-IMPORT-1` | append-only JSONL | `fdcare-ingest::snapshot` (M2) | Human review before import; 270. |
| `FMT-RELEASE-1` | CROSS-1 JSONL + bundle | `fdcare-ingest::release` (M2) | Field contract; calendar slot. |

Parquet and GeoParquet are ingest-internal only (Overture input, scratch); main reads crossings with its
golden-tested reader and builds its own mmap files from them (§29.5). Publisher checksums use SHA-256
(`content_sha256`, `terms_sha256`); every CAS id and crossing digest is BLAKE3 (lift L-01). The tape (§10.6)
records each manifest as a `TapeEntry` and projects `FreshnessState` into `LaneState` (`Stale` stays `Stale`).

### 32.5 Validation corpora and per-domain clocks

Every validation corpus is scored strictly inside its own domain; cross-domain pooling is prohibited
(`INV-DATA-8`). Baselines are `BL-D0` (seasonal-naive), `BL-D-RW` (persistence with widening intervals,
`X4 A-8`), and `BL-D1` (cohort-component). Demand horizons align to operational capacity lead times
(`2–8 weeks` for surge trailers or second shifts, `ASSUMED` pending §16 registration; `X4 A-8`).

| Domain | Source (R6) | Granularity · Cadence · Lag | Clock & statistical role |
|---|---|---|---|
| US Mortality (live) | WONDER Prov (1.02) | State/top-50 + wedge cty × mo | Primary clock; score v+12w |
| US Mortality (final) | WONDER Final (1.01) | Cty×age×sex; yr (~12m) | Hindcast n_eff 9.8–23.1; desc |
| CA Mortality (live) | StatCan 13-10-0768 | P/T×age; mo-batch (Stale>45d) | Batch nowcast; n_eff <=12/yr |
| CA Final & Pop | StatCan 1.20–1.27 | P/T & CD; annual (~13m) | Pop check; CD deaths downscaled |
| Public Operators | SCI (7.02), CSV (7.03) | Company; quarterly (~4w) | n=8 pwr 0.229; `KAT-DC-19/33` |
| Cremation & Mix | TX TFSC, CANA, NFDA | Site (TX) / nation; annual | 131k TX CY24; CANA/NFDA 0.6pp |
| Prices & Labour | CPI 2.04, PPI, QCEW/OEWS | Nation mo / cty qtr-yr | Drivers; Oct-25 MissingShutdown |
| Veteran & NP | VA NCA 4.05, 990, T3010 | Nation / entity; annual | 174,398 VA; 9,643 501(c)(13) |

**Benchmark denominators (`ADR-DATA-10`; R3-R02; App. L, Census CBP glossary).** Each benchmark the world
generator or a validation corpus reads is a §14.4 `BenchmarkSpec` whose denominator, coverage, date and selection
come from its source row; §14's `729` refuses one that does not name them.

| Benchmark (R6) | `Denominator` (§14.4) | Coverage and selection | Not a measure of |
|---|---|---|---|
| CBP 2.01 (NAICS 812210/812220) | `Establishments { by: PrimaryActivity }` | Employer establishments | Case volume; sites |
| Nonemployer 2.06 | `NonemployerFirms` | Nonemployer businesses by tax filing | Establishments, sites |
| QCEW 2.02 | `Establishments`, `Employees` | Covered employment × ownership, quarterly | Operated cemeteries |
| TX TFSC 3.03 | `ServiceEpisodes { stage: Cremation }` | 208 numeric of 210 rows, CY2024 | Funeral cases per home |
| SCI 7.02, Carriage 7.03 | `ServiceEpisodes { stage: Funeral }` | Comparable locations of one issuer | National volume mix |
| IRS 7.09/7.10 501(c)(13) | `LegalEntities` (exempt) | One row per organization | Cemeteries or sites |
| NSD 4.02, GNIS 4.01 | `MapFeatures { kind }` | Mapped points, any status | Operating cemeteries |
| WONDER 1.01/1.02 | `Deaths` | Residence- or occurrence-based cells | Service episodes |
| CANA 9.02, NFDA 9.01 | `Deaths` (disposition share) | National / state, annual | Per-site cremation mix |

One death may produce several linked service episodes (funeral case, trade cremation, interment); episodes are
compared with episode benchmarks and deaths with death benchmarks, never summed into deaths.

**Autocorrelation and wedge-scale discipline (`DERIVATION`, `X7 §3.1`, `X4 §2.3`–`§2.4`):**
- Ignoring AR(1) temporal correlation `(1+φ)/(1-φ)` overstates weekly US power (`0.86 -> 0.47` at `φ = 0.5`, `0.31` at
  `φ = 0.7` over 52 weeks, `X7 §3.1`; one-sided `α = 0.05`, weekly standardized effect ≈ `0.378`). Under HAC/AR(1)
  `n_eff` (`11.7–18.8` at month 12, M2), one-sided `α = 0.025` power at `SNR = 0.5`, Φ(0.5·√n_eff − 1.96), is
  **`0.40–0.58`** at month 12 and `0.69–0.78` at `n_eff = 24–30` (month 24, M4; `X4 §2.4`, re-derived). Canadian
  errors within one release share that release's revision shock, bounding `n_eff` by release count (`<= 12/yr`, `0`
  since `2026-07-09`; `X4 §2.1`), so the Canadian domain reads `Indeterminate` while StatCan is silent.
- Quarterly operator tests (`n = 8`, `SNR = 0.5`, one-sided `α = 0.025`) have power `0.229` (`0.105` at
  `n = 4`; `X4 §2.5`), so SCI/Carriage series are strictly descriptive sanity checks and `KAT` witnesses.
- At wedge scale (`~1,600` cases/yr = `30.7` cases/wk, Poisson SD `5.5/wk`, `11.1/4-wk`), a `5%` county-mean
  skill gain cuts weekly cluster predictive SD by `0.13%–1.15%` (`X4 §2.3`), whereas `BL-D0` already captures
  the `+20%` winter seasonal shift (`2.2 SD`). Demand skill is therefore a **realism and class-pruning check**
  for the gym, not a wedge value claim (`ADJ-8`).

### 32.6 Invariants and guards

- **`INV-DATA-1` (Complete label, derived lane):** Every ingested artifact and Claim carries one complete
  `SourceRights` label inside §7.4's `Label`, and is stored in exactly the one lane `storage_lane` derives from it
  (R3-S05); `L-ODBL`, `L-SUP`, `L-INT` and excluded bytes MUST NEVER enter `L-CORE` or shipped fixtures, and a
  stored lane that disagrees with the derived one refuses (`265`).
- **`INV-DATA-2` (Opaque join-key barrier):** `AssetbaseOdbl` joins to `AssetbaseCore` exclusively via opaque
  `SiteId` or `OriginId`; `osm_id` and ODbL geometries MUST NEVER appear in `AssetbaseCore` (`ADJ-12`). The
  barrier is necessary, not sufficient: independence is a property of lineage (`INV-DATA-10`).
- **`INV-DATA-3` (WONDER suppression non-disclosure):** Sub-national WONDER counts `<= 9` are stored
  exclusively as `CountCell::Suppressed { lo: 0, hi: 9 }` and MUST NEVER be exported raw or back-solved from
  complementary state/county margins (`E321`, `C032 [VERIFIED]`). No release presents a count or a rate based on
  nine or fewer deaths (data-use terms), a rate its source edition marks unreliable, or, under the stricter
  program floor of `ADR-DATA-09`, a rate on fewer than 20 deaths (R3-R04). Overlapping totals or complements leave
  only through a frozen release view registered here, with complementary suppression across requests and
  vintages, so no release, alone or with earlier ones, reconstructs a protected cell or a rate derived from one
  (§9's `ADR-SUP-02`, `INV-SUP-2`). Protection is a property of derivation and release, not of rendering: a
  coarser total the source releases is used at its own support, and no derivation narrows a protected cell's
  interval or gives it a point (`255`).
- **`INV-DATA-4` (Mandatory population vintage):** Every mortality rate Claim MUST carry an explicit
  `pop_vintage` matching its denominator pull (`E320`, `E378`; 2025 declines vary `4.6%` vs `~2%` by vintage).
- **`INV-DATA-5` (Zero raw T2 redistribution):** `L-INT` sources feed calibration only; only derived summary
  moments or regression coefficients with provenance MAY cross into `L-CORE` (`E371`), and each keeps its
  inputs' obligations and intersected purposes; a public sink opens for it only when every obligation allows or
  a dated ruling releases one for that derivation class (`OPEN-DATA-10`; R3-S05).
- **`INV-DATA-6` (Hard T3 exclusion):** Any source ID, domain, or URL in `registries/excluded_sources.toml`
  is blocked at config load and runtime; zero automated crawlers touch T3 or CAPTCHA-gated portals (`E367`). An
  exclusion's ground (`PolicyForbidden` or `LicenceRequired`) is recorded; neither ground permits a fetch.
- **`INV-DATA-7` (Pre-persistence PII stripping):** Personal names, dates of birth/death, individual licensee
  records (any row whose licence holder is a natural person: kept only in `L-INT` for §22 spot checks, never in
  `L-CORE`, fixtures or releases; IL `3.06` rows keep their ODbL obligations; label classes R-04 and R-05 with
  `CurrentVintageOnly` retention), parcel owner names, and scraped memorial fields MUST be stripped before disk
  persistence (`INV-P10`, `E334`, `E348`, `E353`, `E356`).
- **`INV-DATA-8` (Honest provenance and non-imputation):** Comparable-location issuer series MUST NOT splice
  across `comparable_base_year` resets (`E206`), forecast domains MUST NOT be pooled, and `Unknown` atlas
  attributes MUST render their knowledge state, never an imputed number (`KILL-ATLAS-1`).
- **`INV-DATA-9` (Derivation never weakens a label):** A derived or joined artifact's obligations and retention
  constraints contain every input's, its purposes and export forms are within every input's, and its terms are
  `Confirmed` only if every input's are; dropping any component refuses (`265`; confidentiality below the join is
  §11.4's `214`) (R3-S05, requirement G).
- **`INV-DATA-10` (Lineage survives key substitution):** An artifact with an ODbL input in any role but a
  key-only join over non-ODbL keys carries the ODbL obligations, wherever it is stored and whatever key it uses;
  a `SiteId` resting only on an ODbL node is ODbL lineage; an untagged one refuses (`266`) (R3-S06).
- **`INV-DATA-11` (Edition-bound semantics):** A WONDER cell's suppression, reliability, infant and revision
  semantics are those of the source edition in force for its vintage; program policy is applied by the release
  view and never written as the source's verdict, and a decrease between vintages is stored as a signed revision,
  never as negative incidence (`271`; §14's `INV-DEMAND-9`) (R3-R04).
- **`INV-DATA-12` (Field-level release contract):** Every field of a sink format has a `FieldClass`, purpose and
  retention; direct identifiers, pseudonyms and quasi-identifiers never reach a public release; an aggregate
  reaches one only after a recorded re-identification assessment (`268`); a release's time is its published
  calendar slot and never depends on a protected value or a tenant-labelled input (`269`) (R3-M19, R3-M20).
- **`INV-DATA-13` (Import only after review):** Acquired evidence enters only as a `SourceManifest` naming its
  acquisition, under the rights it actually carries, and moves no attribute before a named human's
  `ImportReview`; an acquisition names no excluded source (`270`, `257`) (track T-B, R3 suite B).

Identity, routing and benchmark rules hold at ingest as §13's and §14's invariants: an organization identifier
never alone proposes a site merge (`INV-ATLAS-9`, `708`), a routing artifact is built and labelled for the uses
its qualification record admits (`INV-ATLAS-10`, `709`), and a benchmark row carries its denominator
(`INV-DEMAND-10`, `729`). This section's ingest writes nothing those rules would refuse.

**Enforced guards:** `G-LANE` (computes each cell of the class × sink matrix of `GATE-DATA-01` as the meet of the
label's components — obligations, purposes, export forms, retention and terms — before any write/export, `265`),
`G-SUPP` (blocks raw/back-solved WONDER `0–9` counts, any narrowing of a protected interval, and any rate the
release view withholds: source-unreliable or under the program's 20-death floor), `G-PII-INGEST`
(pre-persistence PII and Find-a-Grave column scrubber), `G-BASE-SPLICE` (rejects cross-base-year EDGAR joins),
`G-IGNORANCE` (refuses an ingest write that stores an imputed number in a non-known attribute, `262`;
rendering one is §13.5's `G-RENDER`, `700`), `G-TERMS-DRIFT` (a pull whose `terms_sha256` differs from the
last admitted one, or an unrecognized FMT-TERMS-1 combination, is held, `260`, until a human re-reads the terms
and re-admits the lane; earlier vintages stay valid under their own terms digest), `G-LINEAGE` (recomputes
`OdblClass` from FMT-LINEAGE-1 before a core write or a release; a missing or mismatched node refuses `266`, a
public use of a Derivative Database without its ODbL release bundle `267`), `G-EDITION` (binds each WONDER cell
to its edition's rules, `271`), `G-RELEASE` (field contract, assessment and calendar slot, `268`/`269`) and
`G-IMPORT` (an import needs its `ImportReview` by a human principal and the received rights; no excluded source,
`270`/`257`).

### 32.7 Refusals

All data-lane refusals live strictly inside spine §S10 block **`FDCARE-REF-250`–`FDCARE-REF-299`**. Exit
codes follow §S10 (never `1`) and the family rule of §11.4, one exit per declared sub-family (App. I.4's groups
for §32: 3: 250, 252, 261–262; 7: 253–260; 8: 251); basis kinds follow `C115 [VERIFIED]`. The rights, lineage,
release and import codes form sub-family DATA-RIGHTS (265–270), which exits 7 like the lane firewall it extends;
sub-family DATA-EDITION (271) exits 3, a domain refusal like the base-year splice.

| Code | Name | Ex | Basis kind | Actionable `fix_cmd` / remedy |
|---|---|---|---|---|
| `FDCARE-REF-250` | `SourceUnregisteredOrMissing` | 3 | `EXTERNAL_AUTHORITY` | `fdcare data snapshot --source <id>` |
| `FDCARE-REF-251` | `VintageManifestCorrupt` | 8 | `EXTERNAL_AUTHORITY` | `fdcare data reconcile --source <id>` |
| `FDCARE-REF-252` | `PopVintageMissing` | 3 | `EXTERNAL_AUTHORITY` | `fdcare data status` names the pop vintage |
| `FDCARE-REF-253` | `OdblCrossLayerTaint` | 7 | `LEGAL_CITED` | `fdcare data snapshot --lane odbl --source <id>` |
| `FDCARE-REF-254` | `OdblJoinKeyViolation` | 7 | `LEGAL_CITED` | Remap via opaque `SiteId`/`OriginId` |
| `FDCARE-REF-255` | `WonderSuppressionViolation` | 7 | `LEGAL_CITED` | Emit `Suppressed { lo: 0, hi: 9 }` |
| `FDCARE-REF-256` | `InternalT2ExportBlocked` | 7 | `LEGAL_CITED` | Export approved aggregate moments only |
| `FDCARE-REF-257` | `ExcludedT3SourceBlocked` | 7 | `LEGAL_CITED` | Drop T3 source; inspect `fdcare data gaps` |
| `FDCARE-REF-258` | `PiiDetectedAtIngest` | 7 | `LEGAL_CITED` | Run `G-PII-INGEST` pre-persistence strip |
| `FDCARE-REF-259` | `DistributionRiderBlocked` | 7 | `LEGAL_CITED` | Keep internal (ODR-07: internal through M4) |
| `FDCARE-REF-260` | `UnlicensedSourceQuarantined` | 7 | `LEGAL_INDETERMINATE` | Confirm or re-read terms |
| `FDCARE-REF-261` | `ComparableBaseSpliceBlocked` | 3 | `EXTERNAL_AUTHORITY` | Use one base year; never splice |
| `FDCARE-REF-262` | `UnobservedAttributeImputed` | 3 | `EXTERNAL_AUTHORITY` | `fdcare data gaps --attribute <a>` |
| `FDCARE-REF-265` | `RightsLabelWeakened` | 7 | `LEGAL_CITED` | `fdcare data rights show --artifact <digest>` |
| `FDCARE-REF-266` | `OdblLineageMissing` | 7 | `LEGAL_CITED` | Record the FMT-LINEAGE-1 node; `data rights show` |
| `FDCARE-REF-267` | `OdblReleaseBundleMissing` | 7 | `LEGAL_CITED` | `fdcare data release plan --odbl-bundle` |
| `FDCARE-REF-268` | `ReleaseFieldUnassessed` | 7 | `LEGAL_CITED` | `fdcare data release plan` names each field |
| `FDCARE-REF-269` | `ReleaseTimingDataDependent` | 7 | `ETHICAL_POLICY` | Release at the published calendar slot |
| `FDCARE-REF-270` | `ImportWithoutReview` | 7 | `ETHICAL_POLICY` | A human runs `fdcare data import review` |
| `FDCARE-REF-271` | `EditionRuleMismatch` | 3 | `EXTERNAL_AUTHORITY` | Re-read the cell under its vintage's edition |

263 and 264 are retired: a stale source is §10's `234 SourceStale` and a late or unproven registration is §10's
`221 RegisteredAfterAvailability`. A stale lane is a knowledge state (`ADJ-8`): reads return exit `4` with
`freshness_state: Stale`, and only gate-eligible scoring refuses (`234`); no flag silences it.

**Trigger notes:** `250`–`252` block missing snapshots, corrupt `FMT-VINTAGE-1` digests, or unvintaged death rates;
`253`–`254` guard `AssetbaseCore` against ODbL bytes or `osm_id` leakage (`254` is the one non-opaque join-key
refusal; §13.5 cites it); `255`–`257` enforce WONDER suppression (`<= 9` counts, `< 20` rates), `L-INT` raw isolation,
and `excluded_sources.toml`; `258` pairs with §11/§27 refusal `212` on fixtures to block VA/parcel/DCA PII and FGDL
Find-a-Grave columns before disk; `259` enforces ODR-07's internal-only release terms (`OPEN-LIC-1b` closed; `E115`);
`260` refuses export, fixture or shippable release of a source whose terms are unconfirmed (THC `4.14`, used
internally) or changed (`G-TERMS-DRIFT`), and holds a changed-terms pull; `261` guards EDGAR base years. `262` guards
`KILL-ATLAS-1` at the ingest-write stage: it refuses a write that stores an imputed number as an observation of a
non-known attribute. Rendering or querying a number for a non-known attribute is the render stage, §13.6's `700
UnknownAttributeNoNumber` (`G-RENDER`); each cites the other. `265` refuses a stored lane that disagrees with
`storage_lane`, a label missing a component, and a derivation or join whose label drops an input's obligation or
retention constraint or widens its purposes, export forms or terms (R3-S05; confidentiality below the join is §11.4's
`214`). `266` refuses a core write or release whose lineage node is missing or whose recorded `OdblClass` differs from
the one recomputed from its inputs and roles, including a `SiteId` resting only on an ODbL node; `267` refuses public
use of a Derivative Database, or of a Produced Work from one, without its ODbL release bundle (R3-S06). `268` refuses
a sink field without class, purpose or retention, a direct identifier, pseudonym or quasi-identifier in a public
release, and an aggregate released without its re-identification assessment (R3-M19); `269` refuses a release
scheduled off its calendar slot or computed from a tenant-labelled input (R3-M20). `270` refuses an import that moves
an attribute without a human `ImportReview`, or under rights other than those received, and an acquisition that names
an excluded source refuses `257` (track T-B). `271` refuses an ingest write that binds a WONDER cell to another
edition's rules, records the program floor as the source's reliability verdict, or stores a decrease between vintages
as a negative count (R3-R04). `271` is the ingest side of §14's `728` `ReliabilityRuleUnnamed`, which refuses a
forecast rate without its source-edition and program rules; each cites the other. Identity, routing and benchmark
refusals are §13's `708` and `709` and §14's `728` and `729`; ingest raises them where its writes would breach them.

### 32.8 Agent surface and verbs

Every verb emits one FMT-ENV-1 envelope (§11.4). Its payload is the named extension `data.sources`
(`source_manifests[]`, `rights[]` — each artifact's label components, derived lane and `OdblClass` —
`lane_isolation_digest`, `freshness_state`, `knowledge_coverage`); the provenance fields
also fold into `epistemic.provenance`, and `next_actions[]` holds typed commands. `data snapshot` and
`data reconcile` run in the `fdcare-ingest` binary through the ingest airlock (§29.7), so main sees only their
FMT-CROSS-1 crossings. The envelope carries all **12 golden hard-false flags (§S12)**
constant `false` (`execution_authorized`, `regulatory_compliance_claim`, `identity_verification_claim`,
`custody_attestation_claim`, `disposition_authorization_claim`, `remains_release_claim`,
`trust_funding_claim`, `care_fund_adequacy_claim`, `consumer_disclosure_claim`,
`legal_requirement_statement`, `inventory_saleability_claim`, `financial_statement_claim`).

| Verb | Key flags | What an agent sees & guard enforced |
|---|---|---|
| `fdcare data snapshot` | `--lane`, `--source`, `--tsv` | Writes `FMT-VINTAGE-1` + SHA; refuses 257/258/260 |
| `fdcare data verify-firewall` | `--matrix full`, `--out` | Runs `GATE-DATA-01`'s arms; refusal and pass proof |
| `fdcare data rights show` (M0) | `--artifact <digest>`, `--sink` | Label, lane, lineage class, per-sink verdict (265) |
| `fdcare data release plan` (M2) | `--sink`, `--odbl-bundle` | FMT-RELEASE-1 plan for a human; never sends (268/269) |
| `fdcare data import review` (M2) | `--manifest <digest>` | Human principals admit; agents see the queue (270) |
| `fdcare data status` | `--domain <name>` | Pull/pop vintage, `FreshnessState`, terms, purpose, next ops |
| `fdcare data gaps` | `--geo`, `--attribute` | Publishes `IW-13` ignorance map; zero imputed nums |
| `fdcare data reconcile` | `--state`, `--source`, `--sample 60` | Runs crosswalks, entity audit, SHA checks |
| `fdcare public reproduce` | `--issuer`, `--kat 19\|33` | `FMT-ISSUER-MIRROR-1` + witness (residuals conflicted) |
| (`fdcare forecast …`, `fdcare tape show\|status`) | §10.8 | Owned by §10; `--lane` filters by lane |

**Agent permissions:** Agents **MAY** inspect `L-CORE`, query `data status` and `data gaps`, register and
score forecasts through §10's verbs, and run `verify-firewall` / `public reproduce`. Agents **MUST NOT** fetch
T3 URLs, crawl CAPTCHA/lookup state boards, export raw `L-INT`/`L-SUP`/`L-ODBL` data into `L-CORE` or fixtures,
export or fixture a source with unconfirmed or changed terms (`4.14`), re-admit a lane after a terms change, or
modify `registries/excluded_sources.toml`, `lane_sink_matrix.toml` or `distribution_targets.toml`. Agents MAY run
`data rights show` and prepare `data release plan` and §13's acquisition packets; they MUST NOT construct an
`ImportReview`, run `data import review`, send, pay for or sign an acquisition, schedule a release off its
calendar slot, or ask a tenant view to change a public artifact (`270`, `269`; `OPEN-ATLAS-11`).

### 32.9 Gates, decide records, bets, and kills

Per `ADJ-7`, milestone exit gates verify **deterministic machinery only**. Forecast skill against baselines
is registered as a **DECIDE record**, never an exit gate. Each row states its effect (requirement J): it
**blocks** machinery, **disables** a capability until it passes, **selects** an evaluation or product route, or
records a **diagnostic**. A correct negative reading is never turned into a machinery failure.

| ID | Ms | Kind · effect | Exact pass rule | Arms |
|---|---|---|---|---|
| `GATE-DATA-01` | M0 | Exit · blocks | Arms A–D: 224 + 384 cells, 47/47 mutants, 9/9 lineage and terms | `KILL-DATA-1` |
| `GATE-DATA-02` | M0 | Exit · blocks | CDC adapter: 7/7 synthetic edition cases exact | `KILL-DATA-1` |
| `GATE-TAPE-01` (f) | M0 | Exit · blocks | §10.8's gate: week-1 manifest (a); 12/12 ingest faults refuse (f) | `KILL-DATA-1` |
| `GATE-PUB-01` | M0 | Exit · blocks | 8/8 `KAT-DC-19` exact, 9M-26 identity, `KAT-DC-33`, >= 95% 9M cells | `KILL-DATA-2` |
| `DECIDE-PUB-01` | at filing | Decide · diagnostic | Blind Q4-2026 EX-99.1 extraction; recorded either way | `KILL-DATA-2` |
| `GATE-TWIN-01` | M2 | Exit · blocks; selects | Run 1: keys/vintage, 0/10k unknowns, >= 57/60 per state; per-type | `KILL-DATA-1` |
| `GATE-DATA-03` | M2 | Admission · disables | Release and exchange: fields, re-id, timing, ODbL bundle, crossings | `KILL-DATA-1` |
| `GATE-DATA-04` | M2 | Admission · disables | Review-then-import: 5/5 fixture sets exact | `KILL-DATA-1` |
| `DECIDE-DATA-01` | M3 | Decide · diagnostic | Closures per acquisition dollar vs public layers; recorded either way | `BET-DATA-3` |

**Gate arithmetic and fallbacks (`DERIVATION`, `X4 §2.4`–`§2.5`, `B2 §6.14`):**
- **`GATE-DATA-01` (`X4 A-6`; R3-S05, R3-S06, R3-S07; requirement G).** *Arm A* enumerates `7 classes` (5 lanes
  + `PII` + `RiderBound` artifact) `× 8 sinks` (fixture, FA outbox, MCP payload, log, error text, agent/LLM
  context, public release, upstream patch) `× 2 encodings` (raw, serialized/derived) `× 2 paths` (ingest, read) =
  `224` cells, each labelled allowed or forbidden in `registries/lane_sink_matrix.toml`. *Arm B* crosses the 12
  label classes of App. F.2 — every combination the catalog holds, Internal × ODbL (R-04) and restricted purpose ×
  share-alike (R-12) included — with the same sinks, encodings and paths: `12 × 8 × 2 × 2 = 384` cells, each
  expected verdict computed as the meet of the class's label components, not listed by hand. *Arm C* removes each
  non-default component of each class in turn (`0, 1, 2, 6, 4, 5, 5, 4, 5, 2, 6, 7` for R-01…R-12 = `47`
  mutants); every mutant MUST refuse `265`. *Arm D* runs 9 lineage and terms fixtures: a core layer selected by
  subtracting OSM matches, one with OSM-filled coordinates and a `SiteId` minted from an OSM-only node, each
  untagged, refuse `266`; a public map from a Derivative Database refuses `267` without its bundle and passes
  with it; an independent NSD record passes as `CollectiveComponent`; an Overture Addresses row lands in `L-CORE`
  with its attribution, a Transportation row in `L-ODBL`, and an unrecognized theme × release is held (`260`).
  Every forbidden cell (`L-BAN`, raw/back-solved WONDER `<= 9`, raw `L-INT`, cross-layer `L-ODBL`/`osm_id`, PII,
  rider export, unconfirmed terms, a purpose or export form the label lacks) MUST refuse (`exit 7`, `0` escapes)
  and every allowed cell MUST pass (`0` false refusals), so a firewall that refuses everything fails. If
  statistical leak bounds are sampled, `n >= 59/family` (`0/59` CP95 UB `<= 4.95%`, `X4 §2.5`). Deterministic.
- **`GATE-DATA-02` (M0, machinery; R3-R04; synthetic cells only, never a real protected count).** Under
  FMT-SUPP-CELL-1: (a) a count `12 → 11` between vintages is stored as a signed revision `−1`, the earlier
  snapshot keeps `12`, and no cell is negative; (b) one synthetic cell read under the pre-February-2026 edition is
  flagged by `MinDeaths(20)` and under the current edition by `MaxRelativeCiWidth { pct: 160 }`; (c) a released
  zero is `Observed(0)`, distinct from a suppressed cell, and neither is published; (d) infant and all-age rules
  stay distinct in one table; (e) two complements — a state total minus the other counties, and the same cell
  across two vintages — cannot recover a protected cell (`255`); (f) a coarser released total is used at its own
  support with the cell's interval unchanged; (g) a rate on 8 deaths is reliable at source and withheld by the
  release view, and writing the floor into `RateCell` refuses `271`. Arithmetic (`DERIVATION`, exact Garwood
  Poisson 95% limits): 7 deaths → `[2.814, 14.423]`, relative width `166%`, flagged; 8 → `[3.454, 15.763]`,
  `154%`, reliable; 20 → `[12.217, 30.888]`, `93%`. The current rule therefore flags 7 or fewer deaths, and the
  program floor withholds 8–19. Pass/fail is exact.
- **`GATE-TAPE-01`** is one record, §10.8's. §32 supplies clause (a)'s week-1 snapshot manifest and clause (f):
  `12/12` planted ingest faults, two each of missing, corrupt, unvintaged, backdated, stale-unflagged and
  cross-domain-pooled, refuse with `250`, `251`, `252`, `221`, `234` (the stale read itself returns exit `4`,
  `Stale`) and `226`. Deterministic: `P(pass | bad) = 0`.
- **`GATE-PUB-01`** reproduces figures already published: `8/8` `KAT-DC-19` SCI FY2025 identities foot exactly
  (`E273`; R4's KAT-DC-19 "all must foot exactly"), with `$14,559K` and `$17,106K` carried as `conflicted`
  residuals; `KAT-DC-33` non-splice passes; the published 9M-2026 revenue cells foot (`1,838.0 + 1,469.0 =
  3,307.0` USD M, `E207`); and `>= 95%` of the pinned 9M-2026 SCI EX-99.1 cells extract correctly. §25.8's
  accounting clause is part of this gate, and its one rounding rule holds here: identities foot exactly on the
  published cells; where a published total is itself rounded and differs from its components' sum by at most
  one unit of its last digit, the difference is a recorded rounding residual, never absorbed. No clause waits on
  an external filing date. **`DECIDE-PUB-01`** runs the blind Q4-2026 EX-99.1 extraction when that filing lands
  (expected February 2027, B5) and records the fidelity either way.
- **`GATE-TWIN-01` (`B2 §6.14`, `ADJ-12`):** Run 1 of the one audit protocol; run 2 is §13.8's `GATE-ATLAS-01` (M3,
  full graph). This run is on the registry graph that gates routing in the ingest closure, and BET-4 reads it at M2.
  Zero naked numbers on non-known attributes across `10,000` random renders; entity-resolution audit `>= 57/60` in
  each of CT, CO and NY. Per-state exact-binomial pass probability is `0.997 / 0.894 / 0.647 / 0.137` at true
  precision `0.99 / 0.97 / 0.95 / 0.90`; all three must pass, so the joint probability is `0.991 / 0.715 / 0.271 /
  0.003` (independent states): a true-97% resolver fails one run in 3.5. A `56/60` threshold would pass it at `0.901`
  but pass a 95% resolver at `0.551`. The 60 are `SameAs::Site` proposals, and pass/fail reads them only;
  `SameAs::LegalEntity` and `OperatesAt` each get their own 60-label sample per state (180 labels a state), with
  precision and its exact binomial interval published per relation type (R3-S04, as in `GATE-ATLAS-01`). The matcher
  and thresholds are frozen and hashed before labels are drawn. These samples *select*: a type below `57/60` keeps its
  fuzzy matches as unmerged Assertions; it does not fail the run.
- **`GATE-DATA-03` (M2, capability admission; disables public release and crossing admission until it passes;
  R3-M19, R3-M20, R3-S06, track T-H).** (a) Every field of every sink format has a class, purpose and retention
  (`0` unclassed; `268`). (b) A red-team linkage attack on synthetic tenants and FDC's own release candidates,
  using synthetic obituaries, unique times and small sites, stays below the preregistered advantage threshold
  within its observation budget (`OPEN-DATA-12`); no `L-SUP` or `1.07` data is used. (c) In 200 paired synthetic
  runs differing only in a protected value (a cell `9 → 10`) or a tenant-labelled input, every release lands in
  the same calendar slot, and the tenant pairs' public artifacts are byte-identical (`269`). (d) A public map from
  `L-ODBL` ships with its ODbL bundle and notice. (e) Changing one input digest in a fixture crossing graph
  invalidates exactly its lineage closure: `0` missed and `0` extra invalidations. Deterministic except (b), whose
  threshold and budget are registered before the attack runs.
- **`GATE-DATA-04` (M2, capability admission; disables import of acquired evidence until it passes; track T-B,
  R3 suite B, R3-D04).** Fixtures: (a) an acquired manifest moves no attribute before a human `ImportReview`, and
  an agent principal's attempt refuses `270`; (b) received rights narrower than the opportunity expected label
  the import; (c) an acquisition naming an excluded source refuses `257` under either ground; (d) a
  tenant-labelled result makes the tenant view `known` (an exact label; an observation with error enters
  `estimated` with its error, as in `GATE-DEMO-11` (d)) while every public artifact stays byte-identical; (e) a
  synthetic public-on-request care-fund statement enters with its source and period, terms `Unconfirmed`, and no
  contract-level balance (`262`), while a fixture of other financial information the statute keeps confidential
  never enters as public. This is §32's side of `GATE-DEMO-11` clause (d). Pass/fail is exact.
- **`DECIDE-DATA-01` (M3, diagnostic; R3 suite B, T-B).** Do typed acquisitions close decision-relevant gaps
  faster per dollar than new public layers? Count, over M2–M3, attributes that became `known` through
  review-then-import and changed a card's choice or narrowed its regret interval by the registered amount, per
  acquisition dollar, against the same count per dollar of public-layer ingestion. Recorded either way; both
  outcomes close M3 (`ADJ-7`). It reads `BET-DATA-3`.
- **Demand (§14.8):** `DECIDE-DEMAND-01` is one record, §14.8's (registered M1; M2 diagnostic, M4 decision),
  and `KILL-DEMAND-1` is its kill. §32 supplies the per-domain tapes it reads (US WONDER county × month TSVs
  with HAC/AR(1) `n_eff`; StatCan `13-10-0768` per release batch, separately) at `2–8 wk` horizons against
  `BL-D0` and `BL-D-RW`, the power record of §32.5, and the descriptive CUSUM monitor over those tapes. While
  StatCan is silent the Canadian domain reads `Indeterminate` (`n_eff = 0`), never "no lift".
- **`BET-DATA-1` (M0–M2):** Monthly signed WONDER TSVs + StatCan batch pulls build a lawful vintage triangle.
  *Falsifier:* `>= 2` consecutive missed monthly TSV pulls or WONDER terms disallow archived snapshots.
- **`BET-DATA-2` (read at M3 by §13.8's `DECIDE-ATLAS-01`; R3-S14):** Public-domain road routing (`TIGER` US +
  `RNF/NRN` CA) approximates ODbL OSRM catchments across 10 metros: share median `<= 2 pp` *and* the registered
  95th-percentile drive-time, top-5 recall, top-1 ranking and worst-area thresholds (`OPEN-ATLAS-10`;
  `B2 BET-B2-5`). *Falsifier:* any registered threshold fails -> keep `AssetbaseOdbl` for catchments; a median
  alone never settles it. Dispatch use is separate and needs `GATE-ATLAS-03`.
- **`BET-DATA-3` (read at M3 by `DECIDE-DATA-01`; R3 suite B):** Typed acquisitions with review-then-import close
  more decision-relevant gaps per dollar than further low-information national public layers. *Falsifier:*
  closures per acquisition dollar `<=` closures per public-layer dollar over M2–M3 -> acquisitions stay a
  per-card tool and the catalog's growth returns to public layers.
- **`KILL-DATA-1`:** Any forbidden cell escapes `GATE-DATA-01` or licence revocation -> quarantine artifact,
  tombstone digest, halt export (`exit 7`), fall back to T0-only / synthetic core until re-passed.
- **`KILL-DATA-2`:** `DECIDE-PUB-01` records blind fidelity `< 80%` -> demote parser to manual quarterly
  fixtures.

### 32.10 Open items

| ID | Owner · Due | Unresolved item | Fail-closed default |
|---|---|---|---|
| `OPEN-DATA-1` | Data · M0 Wk2 | WONDER page says 1–9 and 0–9; form ToS (E321; R3-R04) | Store [0, 9]; support apart |
| `OPEN-DATA-2` | Data · M0 Wk2 | ViSER/Socrata or Delphi archive (E323) | Nat API + monthly cty TSVs |
| `OPEN-DATA-3` | Data · M0 Mo2 | THC Atlas 4.14 reuse terms (E353; X4 A-14) | T1 internal use; no export (260) |
| `OPEN-DATA-4` | Data · M2 | CA RNF/NRN topology, use fitness & CD deaths (R3-S14) | US Lane T; no CA dispatch |
| `OPEN-DATA-5` | Data · M2 | 35-state sweep, disp tables, FOIA (E379) | 6 states + NEI + TX; Unknown |
| `OPEN-DATA-6` | Data · M0 Mo2 | FL DFS URL retires 2027-01-26 (E349) | Pin new URL; manual checks |
| `OPEN-DATA-7` | Data · M0 Mo3 | USGS WaterServices ends Q1 2027 (E355) | Ban legacy; OGC API host only |
| `OPEN-DATA-8` | Data · M2 | US active-cemetery denominator (E376) | Unknown unless registry/VA backed |
| `OPEN-DATA-9` | Counsel · M0 Mo1 | NCHS/WONDER purpose clause vs FDC uses | Sim/gym calibration only |
| `OPEN-DATA-10` | Counsel · M2 | ODbL class of uncertain transformations (R3-S06) | `RulingPending` = Derivative |
| `OPEN-DATA-11` | Data · M0 Mo2 | Overture source rows without a stated licence (R3-S07) | Held (260); not admitted |
| `OPEN-DATA-12` | Privacy · M2 | Re-id assessment method, threshold, budget (R3-M19) | No public aggregate release |

`OPEN-DATA-9`: the CDC data-use page (R3-R04; App. L, read `2026-11-29`) permits statistical reporting and
analysis only, forbids any attempt to learn the identity of a person or establishment and re-identification
research, and forbids presenting statistics on nine or fewer deaths; its statutory basis (PHS Act §308(d)) is an
edition row awaiting a non-author verifier (§24). What stays open is how Sim calibration, Shadow and tenant-facing
outputs read against that purpose. Until counsel rules, no tenant-facing or Shadow output derives from `L-SUP` or
`1.07`, and no re-identification test uses them (`ADR-DATA-12`).

`OPEN-DATA-10`: until a dated ruling classes a transformation, its `OdblClass` is `RulingPending`, treated as a
Derivative Database. `OPEN-DATA-11`: a terms row the reader cannot complete stays held; the theme's other rows are
unaffected. `OPEN-DATA-12`: the assessment names the attack model, the auxiliary data assumed (obituaries, unique
times, small sites), the advantage threshold and the observation budget before `GATE-DATA-03` (b) runs.

### 32.11 What it does not claim

- Does **NOT** claim node-level knowledge of remaining cemetery inventory, per-funeral-home case volumes,
  or per-entity trust balances nationally (`E373`–`E375`, `KILL-ATLAS-1`).
- Does **NOT** claim sim-to-real validation (`SRCC = OPEN` until operator pilots exist, `E394`).
- Does **NOT** claim a live weekly Canadian mortality forecast while StatCan `13-10-0768` is silent (`P5`).
- Does **NOT** grant commercial or third-party distribution rights: use stays internal through M4 (ODR-07;
  `asupersync` rider, `E115`); nor legal/compliance verification of any publisher's terms or purpose clause.
- Does **NOT** claim that a storage lane or an opaque key proves independence or lawful reuse; an `OdblClass` is
  an engineering classification from recorded lineage, and uncertain cases wait for a dated ruling
  (`OPEN-DATA-10`), not a legal opinion (R3-S05, R3-S06).
- Does **NOT** claim that pseudonymous metadata or a released aggregate is anonymous, or that release timing leaks
  nothing: a release met its registered re-identification threshold within its budget (`OPEN-DATA-12`), and its
  time is a published slot independent of protected and tenant inputs (R3-M19, R3-M20).
- Does **NOT** claim the CDC's exact suppression support for a cell; `[0, 9]` is the project's fail-closed form,
  and no test reconstructs, or attempts to reconstruct, a real protected count (R3-R04).
- Does **NOT** send, pay for or sign any acquisition, nor assume a public-on-request record's reuse terms before
  a named human reads them (track T-B).

---

## Appendix E. Public-data catalog

**Catalog census (`FACT`, verified `2026-11-28` from `planning/research/R6_public_data_catalog.csv`, `E370`):**
`143` sources across 9 domains. By tier: `T0: 64`, `T1: 32`, `T1-SA: 2` (`3.06` IL IDFPR, `4.03` OSM),
`T2: 35`, `T3: 10`. By verification status: `V: 97`, `P: 29`, `V/P: 9`, `U: 7`, `V/U: 1`.
**M0 minimal seed layers (`R6 §10(a)`):** (1) US cemetery nodes (`4.01`–`4.02`), (2) polygons (`4.03` `ODBL`,
`4.14` `CORE*`), (3) regulated operators (`3.01`, `3.06` `ODBL`, `4.07`, `7.09`, `7.12`–`7.13`), (4) funeral
homes (`3.02`, `3.04`, `3.08`–`3.10`, `4.03`, `4.16`), (5) crematories (`3.03`, `3.08`–`3.09`, `6.01`, `6.12`),
(6) control totals (`2.01`–`2.02`, `2.06`, `2.11`, `3.30`), (7) mortality (`1.01`–`1.02`, `1.06`, `1.09`–`1.10`,
`1.21`–`1.22`, `1.24`, `1.27`), (8) disposition mix (`6.04`, `1.11`, `1.30`–`1.31`, `9.01`–`9.02`), (9) M2+
catchments (`4.17`–`4.19`, `4.03`), (10) economics (`2.02`–`2.05`, `8.06`), (11) site overlays (`5.01`–`5.02`,
`5.05`, `5.07`), (12) EDGAR calibration (`7.01`–`7.03`).
**Lane key & footnotes:** `CORE` = `L-CORE`, `ODBL` = `L-ODBL`, `SUP` = `L-SUP`, `INT` = `L-INT`, `BAN` =
`L-BAN`. The lane column is the storage lane derived from the source's full label (`ADR-DATA-06`), and App.
F.2's class R-01…R-12 names the label. `†` `1.22` StatCan `13-10-0768` runs as monthly-batch `Stale` lane
(`ADJ P5`); `‡` `3.06` IL IDFPR establishment rows are `L-ODBL` (`T1-SA`, `ADJ-12`) and its natural-person rows
are class R-04, `Internal` and ODbL at once; `*` `4.14` THC Atlas is catalog `T1` ("no licence stated", `E353`),
`L-CORE`
for internal use only: export, fixture and release refuse (`260`) until `OPEN-DATA-3`; `§` `4.15` FL FGDL strips
Find-a-Grave fields at ingest (`E353`); `¶` natural-person licensee rows (`3.06`, `3.08`, `3.09`) are held in
`L-INT` (`INV-DATA-7`); `‖` `1.07` is record-level decedent microdata, catalog `T1`, held in `L-INT` with only
aggregates crossing. `L-SUP` rows and `1.07` carry the NCHS/WONDER purpose clause (`OPEN-DATA-9`).
**Row contracts (R3):** WONDER rows `1.01`–`1.02` are read through the source edition in force for each vintage
(`ADR-DATA-09`); `4.16` Overture registers one terms row per theme × provider × region × release (`ADR-DATA-08`):
Places rows are permissive per provider, an Addresses row would be `L-CORE` with its attribution, and Base,
Buildings, Divisions and Transportation rows are `L-ODBL`; `4.17`–`4.19` routing artifacts carry the use they
are qualified for (§13's `ADR-ATLAS-07`); every row read as a benchmark carries its `Denominator`, coverage, date
and selection (`ADR-DATA-10`, §32.5); every row carries §13.4's `AccessState`. Evidence reachable only by
request — public-on-request records such as Texas care-fund statements (HSC §712.041(d)), operator logs, roster
checks, measurements — is not a catalog row: §13's acquisition catalog (FMT-ATLAS-4) lists it, and each response
enters as a new source row through review-then-import (`ADR-DATA-11`), so the census above stays `143`.

### E.1 Demand, mortality, population, and covariates (26 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 1.01 | CDC WONDER Underlying/Multi Final | Nat-cty · yr 1999–24 | SUP/T1 | V | SEED;CAL cty×age×sex rates, place |
| 1.02 | CDC WONDER Provisional Mortality | Nat-cty · mo TSV 2018+ | SUP/T1 | V | VAL primary US scoring corpus |
| 1.03 | NCHS VSRR quarterly + Socrata | Nat-st · frozen Nov-26 | CORE/T0 | V | VAL(hist) 2020–25Q3 backtest |
| 1.04 | ViSER Vital Statistics Early Rel. | Nation · mo dashboard | CORE/T0 | P | DRV national trend cross-check |
| 1.05 | NCHS Data Brief 548 / VSRR 44 | Nation · annual PDF | CORE/T0 | V | VAL 24: 3,072,666; 25p: 3,094,593 |
| 1.06 | US Life Tables 2024 NVSR 75-5 | Nation · yr (~20m lag) | CORE/T0 | V | CAL q_x preneed & cohort engine |
| 1.07 | NCHS public-use mortality microdata‖ | Nation 2005+ · annual | INT/T1 | V | CAL mix; aggregates only |
| 1.08 | CDC WONDER Natality / Fetal deaths | Nat-cty(100k+) · yr | SUP/T1 | P | CAL infant & fetal service line |
| 1.09 | Census PEP V2025 cc-est2025 | Cty×age×sex×race · yr | CORE/T0 | V | SEED;DRV denominators (pop_vintage) |
| 1.10 | Census 2023 Nat Pop Projections | Nation to 2100 · CSV | CORE/T0 | V | DRV long-run nat deaths (no cty) |
| 1.11 | American Community Survey 2025 | Tract-cty · yr API | CORE/T0 | V/P | CAL mix/price covs, vet share |
| 1.12 | IPUMS NHGIS (Univ. of Minnesota) | Tract-cty hist · API | BAN/T3 | V | Excluded (no redistribution) |
| 1.13 | SSA OACT life tables & Trustees | Nation · yr (403 bots) | CORE/T0 | U | CAL cohort q_x & improvement |
| 1.14 | SOA Quarterly Mortality Report | Nation · qtrly PDF | INT/T2 | P | VAL excess-mortality cross-check |
| 1.20 | StatCan 13-10-0708-01 Deaths/mo | P/T · yr 1991–24 WDS | CORE/T1 | V | VAL 2024 Canada deaths 326,779 |
| 1.21 | StatCan 13-10-0710-01 Rates/age | P/T×age×sex · yr WDS | CORE/T1 | V | CAL Canada age-specific rates |
| 1.22 | StatCan 13-10-0768-01 Prov wkly† | P/T×age · mo-batch WDS | CORE/T1 | V | VAL CA nowcast (Stale; rev 0783) |
| 1.23 | StatCan 13-10-0707/0715/0711 place | P/T · yr 1991–24 WDS | CORE/T1 | V | CAL CA removal/place-of-death |
| 1.24 | StatCan 17-10-0005-01 Pop July 1 | P/T×age · yr WDS | CORE/T1 | V | DRV provincial denominators |
| 1.25 | StatCan 17-10-0152/0155/0148 CD | CD/CSD/CMA · yr WDS | CORE/T1 | V | SEED;DRV small-area CA denoms |
| 1.26 | StatCan 17-10-0057-01 Proj 25–75 | P/T · WDS bulk CSV | CORE/T1 | V | DRV long-run P/T projections |
| 1.27 | StatCan 17-10-0162-01 CD proj | CD/CSD×age · WDS CSV | CORE/T1 | V | DRV;VAL sub-prov CA demand 25–50 |
| 1.28 | StatCan 13-10-0837 Life tables | P/T · yr 1980–24 WDS | CORE/T1 | V | CAL Canada q_x life tables |
| 1.29 | StatCan 13-10-0386/0387 Coroner | P/T · yr 2006–24 WDS | CORE/T1 | V | CAL coroner-hold share |
| 1.30 | US Religion Census 2020 (ASARB) | Cty-st · decennial | INT/T2 | V | CAL burial/crem covs (no mkt) |
| 1.31 | ARDA RCMSCY20 county file | County · 2020/2026-09 | INT/T2 | V | CAL religious-tradition covs |

### E.2 Industry structure, wages, and prices (12 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 2.01 | County Business Patterns 2023+ZIP | Nat-ZIP · yr CSV | CORE/T0 | V | SEED;CAL 812210: 15,183; 220: 5,049 |
| 2.02 | QCEW NAICS 812210/812220 (BLS) | Nat-cty×own · qtr CSV | CORE/T0 | V | DRV;CAL pub/priv (703 loc gov) |
| 2.03 | OEWS May 2025 SOC 11-9171, 39-40x | Nat-MSA · yr API JSON | CORE/T0 | V | CAL deathcare staffing & wages |
| 2.04 | CPI Funeral CUUR0000SEGD02 (BLS) | Nation · mo (Oct-25 -) | CORE/T0 | V | DRV escalation (MissingShutdown) |
| 2.05 | PPI caskets & burial vaults (BLS) | Nation · mo API JSON | CORE/T0 | V | DRV merchandise COGS escalation |
| 2.06 | Nonemployer Statistics 2024 | Nat-cty · yr CSV | CORE/T0 | V | SEED 81221: 12,813 nonemployers |
| 2.07 | SUSB 2022 enterprise size | Nat-cty · yr CSV/XLSX | CORE/T0 | V | CAL consolidation by firm size |
| 2.08 | Economic Census 2022 NAICS 8122 | Nat-st · 5-yr CSV | CORE/T0 | P | CAL revenue mix by product line |
| 2.09 | Annual Integrated Econ Survey 24 | Nation · yr CSV | CORE/T0 | P | CAL annual national rev bench |
| 2.10 | BEA PCE Funeral/burial NIPA 2.4.5U | Nation · yr/mo CSV | CORE/T0 | U | VAL top-down consumer spend |
| 2.11 | Canadian Bus Counts `33-10-1174` | P/T (CMA) · semi-yr | CORE/T1 | V | SEED 1,265 homes; 329 cem staff |
| 2.12 | StatCan Personal Svc `21-10-0108` | Canada · dead 2012 | CORE/T1 | V | Gap marker (no CA rev survey) |

### E.3 State and provincial licensing registries (27 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 3.01 | NY DOS Public Cemeteries 5wzh-jq4n | Site lat/lon · Nov-26 | CORE/T1 | V | SEED 1,945 corps; crem/CEMID |
| 3.02 | NY DOH Registered Mortuaries | Site lat/lon · Jul-26 | INT/T2 | V | SEED 1,544 firms w/ cooler cap |
| 3.03 | TX TFSC Annual Crematory Report | Crematory · yr PDF | INT/T2 | V | CAL;VAL 210 sites, 131,025 CY24 |
| 3.04 | TX TFSC Licence Lookup + $35 list | Estab · ongoing XLSX | INT/T2 | V | SEED TX homes & crematories |
| 3.05 | TX DOB Prepaid Sellers p576-5udu | Entity · stale 2022-07 | INT/T2 | V | SEED 336 TX preneed sellers |
| 3.06 | IL IDFPR Licensing pzzh-kp68‡¶ | City/ZIP · wkly CSV | ODBL/T1-SA | V | SEED IL cem & FDs (ODbL!) |
| 3.07 | IL Comptroller PLACE Search | Entity · web lookup | INT/T2 | V | SEED IL crem, care, preneed |
| 3.08 | CT State Licenses ngch-56tr¶ | Address · daily CSV | CORE/T0 | V | SEED 291 homes, 24 crematories |
| 3.09 | CO DORA Licenses 7s5z-vewr¶ | City/ZIP · daily CSV | CORE/T0 | V | SEED FES 263, CRM 90, NOF 43 |
| 3.10 | CA DCA CFB Licensee Lists + Search | County · mo CSV | INT/T2 | P | SEED CA sites (strip indiv addr) |
| 3.11 | FL DFS Funeral/Cemetery Search | Licensee · URL chg '27 | INT/T2 | V | SEED FL cinerators/preneed |
| 3.12 | PA State Board Funeral Dir PALS | Licensee · lookup | INT/T2 | P | SEED PA manual spot checks |
| 3.13 | OH Embalmers & Funeral eLicense | Licensee · lookup | INT/T2 | P | SEED OH homes & crematories |
| 3.14 | GA SOS Cemeteries / Funeral Board | Licensee · lookup | INT/T2 | P | SEED GA perpetual care & preneed |
| 3.15 | NC Board of Funeral Service | Licensee · mo on req | INT/T2 | P | SEED;VAL 167 permits; FOIA mo |
| 3.16 | MI LARA Mortuary Science MiCLEAR | Licensee · lookup | INT/T2 | P | SEED MI manual spot checks |
| 3.17 | NJ Cemetery / Mortuary Science | Licensee · lookup | INT/T2 | P | SEED NJ manual spot checks |
| 3.18 | WA DOL Funeral/Cem + a2n7-rij5 | Licensee/cty · ongoing | INT/T2 | P | SEED includes NOR facilities |
| 3.19 | AZ ADHS Funeral + AZ ADRE DB | Licensee · lookup | INT/T2 | V/P | SEED AZ cemetery certificates |
| 3.20 | MO Endowed Care / Embalmers | Licensee/cty · lists | INT/T2 | P | SEED endowed/exempt cem, preneed |
| 3.21 | OR Mortuary & Cemetery actions | Licensee · mo PDF OPEN | INT/T2 | P | SEED actions (guessed URL 404) |
| 3.22 | MN MDH Mortuary Science (403) | Estab · roster [U] | CORE/T1 | P | SEED includes AH & NOR sites |
| 3.30 | Bereavement Auth of Ontario (BAO) | Site lot · yr report | INT/T2 | V | SEED;VAL 550 FE1, 3,021, C$2B |
| 3.31 | Consumer Protection BC (CPBC) | City · CAPTCHA lookup | INT/T2 | V | SEED BC licences (manual only) |
| 3.32 | Saskatchewan FCSCS / FCAA411 | Licensee · lookup | INT/T2 | P | SEED SK commercial cemeteries |
| 3.33 | Alberta Funeral Services Reg Bd | Licensee · HTTP 403 | INT/T2 | U | SEED AB manual (OPEN-DATA-5) |
| 3.34 | Quebec MSSS funeral permits | Licensee · not found | INT/T2 | U | SEED QC permits (OPEN-DATA-5) |

### E.4 Geography, asset locations, and routing (19 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 4.01 | USGS GNIS 2021 Cemetery archive | Point · frozen Aug-21 | CORE/T0 | V | SEED 154,369 pts; GNIS ID |
| 4.02 | USGS National Structures Cem. | Point+addr · Feb-26 | CORE/T0 | V | SEED 187,289 pts; master T0 |
| 4.03 | OpenStreetMap Geofabrik/Overpass | Poly/pt · daily PBF | ODBL/T1-SA | V | SEED US 137k + CA 12k polys |
| 4.04 | HIFLD Open / DataLumos archive | Layer · retired Aug-25 | CORE/T0 | V/U | No cemetery layer evidenced |
| 4.05 | VA NCA facts and grants pages | Cem/nation · yr HTML | CORE/T0 | V | VAL;CON 283 sites; 174,398 |
| 4.06 | VA NCA Gravesite Loc 3u66-fxug | Lat/lon · frozen 22-11 | CORE/T0 | V | CAL 8.42M rec (DROP PII) |
| 4.07 | VA cemeteries space 53xn-r2pz | Cemetery · 2019 CSV | CORE/T0 | V | SEED 170 VA open/closed |
| 4.08 | NPS national cemeteries (NPS) | Cemetery · static HTML | CORE/T0 | V | SEED 14 historic NPS sites |
| 4.09 | ABMC burial database (overseas) | Overseas · lookup | CORE/T0 | V | Out of scope (overseas) |
| 4.10 | Canadian Geog Names DB (NRCan) | Point · wkly bulk/API | CORE/T1 | V | No cemetery generic class |
| 4.11 | NRCan CanVec Manmade cemeteries | Poly/pt · FTP/WMS | CORE/T1 | V | SEED CA cem polygons (OGL-CA) |
| 4.12 | Veterans Affairs Canada CVWM/LPF | Record · lookup | BAN/T3 | P | Excluded (VAC terms) |
| 4.13 | Commonwealth War Graves (CWGC) | Record · lookup | BAN/T3 | V | Excluded (non-commercial) |
| 4.14 | TX Historical Comm Atlas Cem.* | Poly · Nov-26 GDB/SHP | CORE*/T1 | V | VAL TX truth (internal only) |
| 4.15 | Florida FGDL GC_CEMETERY DEC24§ | Pt/poly · Dec-24 SHP | INT/T2 | V | CAL;VAL 3,880 FL (STRIP FaG) |
| 4.16 | Overture Maps places | POI · mo GeoParquet | CORE/T1 | P | SEED funeral/crem POIs (T1) |
| 4.17 | TIGER/Line 2026 roads (Census) | US roads · yr SHP | CORE/T0 | P | SEED M2 US public road graph |
| 4.18 | OSRM / Valhalla / ORS / GH | Engine · 2026 OSS | CORE/T0 | V | SEED M2 routing (OSM -> ODBL) |
| 4.19 | Census 2020 centroids & Geocoder | BG/addr · bulk/API | CORE/T0 | P | SEED origins & geocoding |

### E.5 Site hazards, soils, terrain, and parcels (13 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 5.01 | FEMA Flood Hazard Layer NFHL | Poly · cont REST/SHP | CORE/T0 | V | CON flood share of cem polys |
| 5.02 | NRCS SSURGO Soil Data Access | Map unit · Oct-26 REST | CORE/T0 | V | CON;CAL dig index (exc+burial) |
| 5.03 | gSSURGO 10 m grid (USDA NRCS) | 10 m grid · yr FGDB | CORE/T0 | U | CON raster soil overlay |
| 5.04 | USGS Water Data OGC groundwater | Well · cont OGC JSON | CORE/T0 | V | CON water-table (ends Q1-27) |
| 5.05 | NOAA 1991–2020 Climate Normals | Station · decadal CSV | CORE/T0 | V | DRV;CON freeze & winter dig |
| 5.06 | GHCN-Daily frozen-ground | Station · daily TXT | CORE/T0 | P | CON frost-depth proxy |
| 5.07 | USGS 3DEP lidar / S1M | 1 m · Sep-26 COG/LAZ | CORE/T0 | V | CON slope & usable acreage |
| 5.08 | Regrid parcels (commercial) | Parcel · licensed | BAN/T3 | V | Excluded (no redistr / AI) |
| 5.09 | Wisconsin Statewide Parcels V12 | Parcel · yr GDB/REST | CORE/T1 | P | SEED;CAL WI (strip owners) |
| 5.10 | NRCan HRDEM CanElevation | 1–2 m · STAC/COG | CORE/T1 | V | CON Canada slope (OGL-CA) |
| 5.11 | Soil Landscapes of Canada v3.2 | 1:1M · 2011 SHP [U] | CORE/T1 | P | CON regional CA soil prior |
| 5.12 | Canada Flood Map Inventory | Index · Jul-26 FGDB | CORE/T1 | V | CON locate prov flood maps |
| 5.13 | ParcelMap BC Parcel Fabric | Parcel · cont FGDB | CORE/T1 | V | SEED BC parcels (strip PII) |

### E.6 Environment, emissions, and occupational safety (12 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 6.01 | EPA ECHO / Exporter / ICIS-Air | Facility · wkly CSV | CORE/T0 | V | SEED;CON 1,837 812220 (skewed) |
| 6.02 | EPA Facility Registry Service | Facility · bulk CSV | CORE/T0 | V/P | SEED RegistryID crosswalk |
| 6.03 | EPA AP-42 legacy ch13/s06 | Static · FTP PDFs | CORE/T0 | P | CAL test reports (no crem sec) |
| 6.04 | EPA 2020 NEI TSD Sec 29 Crem. | Cty/st · 2023 PDF | CORE/T0 | V | CAL emissions & Tbl 29-2 mix |
| 6.05 | OSWI 40 CFR 60 Subpart EEEE | Rule · eCFR HTML | CORE/T0 | P | CON pathological exclusion |
| 6.06 | TCEQ PBR 106.494 crematories | TX facility · HTML | CORE/T0 | V | CON TX crematory air permit |
| 6.07 | NY DEC 6 NYCRR Subpart 219-4 | NY facility · 2020 PDF | CORE/T0 | V | CON PM, temp, residence caps |
| 6.08 | SCAQMD / PA / SDAPCD / OH / CT | Permit · ongoing | CORE/T1 | V/P | SEED retort counts & caps |
| 6.09 | OSHA establishment search | Estab · daily lookup | CORE/T0 | V | VAL;CON inspection base rates |
| 6.10 | DOL Open Data API v4 OSHA | Inspect · keyed API | CORE/T0 | V | CAL HCHO 1910.1048 & BBP |
| 6.11 | Canada NPRI (ECCC) | Facility · yr CSV | CORE/T1 | P | CON CA crematoria (OPEN) |
| 6.12 | Ontario ERO crematorium ECAs | ON facility · HTML | CORE/T1 | V | SEED;VAL ON retort adds |

### E.7 Public issuers, nonprofits, and public districts (13 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 7.01 | SEC EDGAR APIs + full-text | Company · real-time | CORE/T0 | V | VAL;CAL EX-99.1 (<=10 rps, UA) |
| 7.02 | Service Corp Intl (CIK 89089) | US+CA · qtrly HTML | CORE/T0 | V | VAL;CAL 83,638 Q3-26; 65% crem |
| 7.03 | Carriage Services (1016281) | US · qtrly HTML | CORE/T0 | V | VAL 10,374 Q3-26; $5,930/ctr |
| 7.04 | Matthews Intl (CIK 63296) | US · qtrly HTML | CORE/T0 | V/P | DRV casketed-death proxy |
| 7.05 | Security National Fin. (318673) | US · qtrly HTML | CORE/T0 | V | CAL small-operator benchmark |
| 7.06 | StoneMor historical (1753886) | US · dereg 2022 HTML | CORE/T0 | V | CAL historical trust norms |
| 7.07 | SEDAR+ (Canadian Sec Admin) | Issuer · web PDF | BAN/T3 | V/P | Excluded (ToS bans scrape) |
| 7.08 | IRS Form 990 e-file XML | Org · 2019–26 XML | CORE/T0 | V | CAL nonprofit rev & Sch. D |
| 7.09 | IRS EO BMF extract | Org addr · mo CSV | CORE/T0 | V | SEED SUBSECTION=13 / NTEE Y5% |
| 7.10 | IRS Data Book Table 2-6 FY25 | Nation · yr XLSX | CORE/T0 | V | VAL 9,643 501(c)(13) orgs |
| 7.11 | ProPublica Nonprofit API v2 | Org · ongoing JSON | INT/T2 | V | CAL convenience (PP terms) |
| 7.12 | CRA Charities / T3010 (CRA) | Charity · yr CSV | CORE/T1 | V | SEED;CAL 0070-0001, 0200-0006 |
| 7.13 | Census of Govts 2022 districts | District · 5-yr XLSX | CORE/T0 | V | SEED 1,674 cem dist (26 OPEN) |

### E.8 Consumer rules, prices, and public benefits (9 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 8.01 | FTC Funeral Rule, ANPR, PRA | Nation · HTML/PDF | CORE/T0 | V | CON 16 CFR 453 (no NPRM) |
| 8.02 | FTC phone sweep report 2024 | Sample · one-off HTML | CORE/T0 | V | CAL;VAL 278 calls; opacity |
| 8.03 | CA B&P Code 7685 online GPL | Sites · manual sample | INT/T2 | V/P | SEED;CAL public GPLs (biz) |
| 8.04 | Funeral Consumers Alliance | Home-local · yr PDF | INT/T2 | V | CAL;VAL GPL dispersion (c) |
| 8.05 | Consumer Fed of America rep. | Sample · ad hoc PDF | INT/T2 | V | CAL online disclosure rates |
| 8.06 | VA burial allowance rates | Nation · yr Oct-1 | CORE/T0 | V | DRV $1,032 eff. 2026-10-01 |
| 8.07 | VA NCA burial/memorial ben. | Nation · ongoing HTML | CORE/T0 | V/P | DRV free vet burial share |
| 8.08 | SSA lump-sum death CRS R43637 | Nation · yr HTML/PDF | CORE/T0 | P | VAL $255; 875,279 pmts (23) |
| 8.09 | POMS SI 01130.410 exclusion | Nation · policy HTML | CORE/T0 | V/P | CON $1,500 (Medicaid OPEN) |

### E.9 Trade statistics, memorial blocks, trends, and fleet (12 sources)

| ID | Source | Geo · Cadence | Lane/Tier | St | FDC use |
|---|---|---|---|---|---|
| 9.01 | NFDA Cremation/Burial Report | Nat/st · yr ($175) | INT/T2 | V | VAL 63.4% US crem 2025p (c) |
| 9.02 | CANA Industry Statistics | Nation · yr HTML/PDF | INT/T2 | V | VAL US 62.8%, CA 77.4% (25) |
| 9.03 | NOR legal tracker (Earth Fun.) | State · ongoing HTML | INT/T2 | P | CON 14 states (verify law) |
| 9.04 | Alkaline Hydrolysis (NFDA) | State · 2024-10 PDF | INT/T2 | V | CON 26 states; NH prohibits |
| 9.05 | Find a Grave (Ancestry) | Memorial · no bots | BAN/T3 | V | Excluded (ToS + robots AI) |
| 9.06 | BillionGraves | Memorial · HTTP 403 | BAN/T3 | U | Excluded (restrictive ToS) |
| 9.07 | FamilySearch | Record · personal use | BAN/T3 | V | Excluded (no bulk/scrape) |
| 9.08 | NTIS LADMF Death Master File | Record · cert sub | BAN/T3 | V | Excluded (15 CFR 1110) |
| 9.09 | Google Trends API (alpha, by grant) | State/DMA · 5-yr JSON | INT/T2 | V | DRV weak signal (manual) |
| 9.10 | NHTSA vPIC VIN decoder | VIN · API & DB | CORE/T0 | V | CAL no Hearse; base chassis |
| 9.11 | NY DMV Regs w4pv-hbkt (NY) | ZIP/cty · Nov-26 CSV | CORE/T1 | V | CAL 760 HRSE (~0.49/home) |
| 9.12 | Association member directories | Member · web | BAN/T3 | U | Excluded (copyright; spot) |

---

## Appendix F. Licensing and confidentiality register

### F.1 Software, suite, and external oracle licence register

| Component | Licence (FACT / [U]) | Binding FDC posture |
|---|---|---|
| `asupersync` + suite crates | MIT OpenAI/Anthropic Rider (E115) | Internal (ODR-07, 259); build `1a` |
| FDC itself (lifts L-01…L-05) | Derivative Work of FrankenSim, franken_mining (rider) | LICENSE carries the rider |
| `franken_mining`, `frankenscipy` | rider LICENSE; Cargo says "MIT" (`:58`; `:29`) | `cargo deny` clarify by digest |
| matdb `kitchen-v1` coil, doorway | per manifest; coil CC-BY-4.0 (E180) | attribution carried into twins, surfaces |
| matdb `seed-v1` packs read (§31.5) | per-manifest `redistribution` (E163) | only `permitted` packs leave the host |
| OSRM/Valhalla/GH/ORS | BSD-2 / MIT / Apache-2 / GPL-3 (E354) | Self-host OSRM/Valhalla; avoid GPL |
| `gprMax` (GPR oracle) | GPL-3.0 [U] | Out-of-process dev oracle; no link |
| Overture Maps (4.16) | Per theme × provider × region × release | Places, Addresses->L-CORE; ODbL themes->L-ODBL |

- **Suite rider (`FACT`, `E115`, `C040 [VERIFIED]`; `asupersync@v0.7.0:LICENSE`):** `asupersync` (`=0.7.0`
  main, `0.6.2` ingest/MCP) and suite crates (`franken_accounting`, `FrankenSim`, `fsqlite`, `fastmcp`,
  `frankenscipy`, `franken_mining`) carry `LicenseRef-MIT-OpenAI-Anthropic-Rider`. Restricted Parties include
  anyone acting for OpenAI or Anthropic, "including any … agent, … service provider" (`:18-22`), and hold no
  rights without the licensor's express prior written permission (`:24-27`); lines 34-39 define "use" to include
  executing, testing, analyzing and incorporation into an "evaluation harness"; a Derivative Work's distribution
  includes the rider unmodified (`:41-44`). Lifts L-01…L-05 make FDC such a work (§29.7, §30.7).
- **`OPEN-LIC-1a`** (Owner · M0 Wk1): a written permission record, or a ruling that none is needed, for builder
  agents, gym operators and lab runs (`registries/licence_permissions.toml`). Fail-closed default: agents draft
  but do not build, run or test rider-licensed code; `G-RIDER` (`521`) checks each run's declared operator class.
  **`OPEN-LIC-1b`** (closed by ODR-07): internal use only through M4; `registries/distribution_targets.toml`
  stays empty and external export refuses (`FDCARE-REF-259`, exit `7`). An external release is a new owner
  decision with counsel.
- **Routing outputs (`FACT`, `E354`, `C032 [VERIFIED]`):** BSD-2/MIT engine code does NOT remove ODbL 1.0
  obligations from cached travel-time matrices or isochrones computed over OpenStreetMap road graphs.
- **Overture terms (`FACT`, R3-S07; App. L, Overture attribution and Places guide, read `2026-11-29`):** Places
  rows carry per-provider licences (CDLA-Permissive-2.0, Apache-2.0, CC0 1.0); Addresses rows carry per-country
  or per-US-state permissive terms, some with special terms or attribution; Base, Buildings, Divisions and
  Transportation are ODbL themes with per-source attribution. Each combination is one FMT-TERMS-1 row; an
  unrecognized combination or release is held (`260`, `OPEN-DATA-11`).
- **Canadian road network (`FACT`, R3-S14; App. L, StatCan 2025 RNF guide):** the RNF lacks one-way streets, dead
  ends and other street obstacles and is not recommended for emergency dispatch. A permissive licence plus road
  lines is not an operational network: an RNF-built artifact carries only the uses its §13 qualification admits
  (`ADR-ATLAS-07`, `OPEN-DATA-4`).
- **matdb data (`FACT`, `E180`, `E181`, `E163`):** the kitchen-v1 coil card is licensed
  `CC-BY-4.0-Literature-Derived-Parameters`, so its attribution travels in each `LicenceRef` of `CardPin` and
  `SurfaceHeader` (§31.8); a manifest not `permitted` for redistribution does not compile (`E163`).

### F.2 Public-data licence lanes and redistribution matrix

The lane table is the storage view: each lane is derived from the complete label by `storage_lane` (§32.4,
`ADR-DATA-06`). The label classes below it decide every sink; `G-LANE` reads the class, never the store.

| Lane | Tier | Store | Join & rule | Export rule | Ref |
|---|---|---|---|---|---|
| `L-CORE` | T0/T1 | `AssetbaseCore` | Opaque SiteId; zero osm_id; lineage independent | If terms confirmed and purposes allow | 250,252,259,260,265 |
| `L-ODBL` | T1-SA | `AssetbaseOdbl` | Separate; join SiteId only | ODbL bundle on public use | 253,254,266,267 |
| `L-SUP` | T1-SUP | `FMT-SUPP-CELL-1` | [0, 9] cells; edition-bound; no back-solve | Release view only; no raw <=9 | 255,271 |
| `L-INT` | T2 | Local cal dir | Cal only; FGDL stripped; 1.07; ¶ rows | Moments/coeffs only, obligations kept | 256,260,265 |
| `L-BAN` | T3 | Blocklist only | Hard-blocked; zero scrape; ground recorded | Never store/export | 257 |

**Label classes (`DESIGN`, R3-S05, requirement G).** Every combination the catalog holds; `GATE-DATA-01` arm B
crosses each with every sink, and arm C drops each non-default component in turn.

| Class | Example sources | Sensitivity | Obligations | Purposes | Export | Retention | Lane |
|---|---|---|---|---|---|---|---|
| R-01 | T0 public domain (NSD 4.02, TIGER 4.17) | Public | — | Any | all | Indefinite | L-CORE |
| R-02 | Attribution only (Overture Places/Addresses, CanVec 4.11) | Public | Attribution | Any | all | Indefinite | L-CORE |
| R-03 | ODbL (OSM 4.03, IL 3.06 establishments, Overture ODbL themes) | Public | Attribution, ShareAlike | Any | all | Indefinite | L-ODBL |
| R-04 | IL 3.06 natural-person rows | Internal | Attribution, ShareAlike | LicensingSpotCheck | none | CurrentVintageOnly | L-INT |
| R-05 | CT 3.08, CO 3.09 natural-person rows | Internal | — | LicensingSpotCheck | none | CurrentVintageOnly | L-INT |
| R-06 | WONDER cells 1.01, 1.02, 1.08 | Internal | Suppression, NoReidentification | StatisticalReportingAnalysis | ReleaseView | Indefinite | L-SUP |
| R-07 | NCHS record-level microdata 1.07 | Internal | Suppression, NoReidentification | StatisticalReportingAnalysis | Aggregates | Indefinite | L-INT |
| R-08 | T2 internal (state registries, 1.14, 1.31, 7.11, 9.01–9.02) | Internal | NoRedistribution | Calibration, LicensingSpotCheck | Moments | Indefinite | L-INT |
| R-09 | T2 with a no-market clause (1.30) | Internal | NoRedistribution, NoMarketingUse | Calibration | Moments | Indefinite | L-INT |
| R-10 | Terms unconfirmed (THC 4.14) | Public | — (terms `Unconfirmed`) | Any | none | Indefinite | L-CORE |
| R-11 | Tenant or partner data, acquired operator logs | Tenant | AgreementTerms | Declared | none | UntilAgreementEnds | tenant compartment |
| R-12 | Derived: WONDER rates on ODbL catchments | Internal | Suppression, NoReidentification, Attribution, ShareAlike | StatisticalReportingAnalysis | ReleaseView | Indefinite | L-SUP |

**ODbL 1.0 compliance rules (`E331`, `E354`, `C032 [VERIFIED]`, `ADJ-12`; R3-S06; App. L, ODbL 1.0
definitions and §§4.4/4.6, OSMF horizontal-layer and collective-database guidance):**
1. `AssetbaseOdbl` (OSM polygons/POIs, OSM-derived OSRM matrices/isochrones, **IL IDFPR `3.06`**, and the
   Overture Base, Buildings, Divisions and Transportation rows) MUST live in a distinct artifact directory and
   schema (`FMT-ASSETBASE-ODBL-1`).
2. Joins to `AssetbaseCore` use opaque `SiteId`/`OriginId` keys exclusively; `osm_id` and ODbL coordinates
   MUST NEVER be written back into `AssetbaseCore` (`INV-DATA-2`, `FDCARE-REF-254`).
3. Separation is necessary, not sufficient. An artifact's ODbL class comes from its lineage (FMT-LINEAGE-1,
   `INV-DATA-10`): an ODbL input used for selection, deduplication, entity matching, coordinate correction,
   values or routing makes it a Derivative Database wherever it is stored (`266`). Only a key-only join over keys
   minted from non-ODbL sources leaves a Collective Database component; an independent public-domain record
   whose lineage shows that stays usable on its own.
4. Public use — not only distribution — of a Derivative Database, or of a Produced Work from one, carries the
   licence's share-alike and offer obligations. It ships through the ODbL release bundle (`FMT-RELEASE-1`): the
   database, or a file of its alterations or the method of making them, in machine-readable form; the licence
   text; OSM, IDFPR and Overture attribution; and the produced-work notice (`267`). The bundle is a release route.
5. A transformation whose class is uncertain is `RulingPending`, treated as Derivative until a dated ruling
   (`OPEN-DATA-10`).

### F.3 Excluded T3 sources register

Every source below is compiled into `registries/excluded_sources.toml` and refused via `FDCARE-REF-257`
(exit `7`). Exclusion is a policy disposition (`SourceDisposition::Excluded`), not a licence, and each row records
its ground (R3 suite B): `PolicyForbidden` — FDC policy bars the source whatever its terms (decedent records,
bot-barred memorial sites, scraping bans) — or `LicenceRequired` — reuse needs a licence FDC does not hold. Every
row stays excluded and unfetched under either ground. A negotiated licence never re-admits a row here: it is a
new source row with its own signed terms, admitted by a named human (`260` until then); a `PolicyForbidden` row
has no such route.

| R6 | Source | Ground | Exclusion basis (`FACT`, `E356`, `E363`, `E367`–`E368`) |
|---|---|---|---|
| 1.12 | IPUMS NHGIS | LicenceRequired | Licence forbids redistribution without written permission. |
| 4.12 | VAC CVWM / Last Post Fund | PolicyForbidden | Restrictive VAC terms; manual benefits context only. |
| 4.13 | Commonwealth War Graves Comm (CWGC) | LicenceRequired | Non-commercial use restriction. |
| 5.08 | Regrid parcels | LicenceRequired | Commercial terms forbid redistribution and AI training. |
| 7.07 | SEDAR+ | PolicyForbidden | Restrictive CSA terms prohibit automated scraping. |
| 9.05 | Find a Grave (Ancestry) | PolicyForbidden | ToS prohibits bots; `robots.txt` blocks AI (`ai-train=no`). |
| 9.06 | BillionGraves | PolicyForbidden | Restrictive ToS (`HTTP 403`); memorial-scrape prohibition. |
| 9.07 | FamilySearch | PolicyForbidden | Personal-use-only terms; no bulk download or scraping. |
| 9.08 | NTIS Limited Access Death Master File | PolicyForbidden | Decedent records; certification under `15 CFR 1110`. |
| 9.12 | Association member directories | LicenceRequired | Copyrighted directories (NFDA/ICCFA/CANA/FSAC); spot only. |
| (9.09) | `pytrends`, other unofficial Trends clients | PolicyForbidden | Unofficial UI clients [U]; Google ToS (R6). |
| — | ASCE frost-depth maps (`R6 §11`) | LicenceRequired | Copyrighted standard; NOAA GHCN-Daily (`5.06`) proxy. |

### F.4 Confidentiality lattice, privacy law, and PII stripping

**Confidentiality lattice (`DESIGN`, `INV-P10`; R3-S05, R3-M19):** sensitivity is one component of §7.4's
`Label`, held beside the tenant set, walls and `SourceRights` (`ADR-DATA-06`), each enforced on its own:
`Public` (`L-CORE` non-restricted aggregates) `< Internal` (`L-INT`, `L-SUP`, calibration stores, Sim sealer
inputs) `< Tenant` (single-operator Shadow/Real operational records, COI-walled per §27) `< Vault(PII)` (raw
decedent/family/authorizer identities, strictly excluded from shared fixtures, logs, `franken_accounting`
outboxes, and LLM prompts). A join takes the highest input sensitivity (NL-7) and keeps every licence obligation
(NL-14, `INV-DATA-9`). Nothing reaches a lower level by relabelling: a value leaves its level only as a release
field of class `Aggregate` or `PublicFact` after the recorded re-identification assessment (`ADR-DATA-12`), or by
explicit `HumanAct` authorization. A persistent pseudonym or quasi-identifier (exact time, small site, rare
disposition) is potentially personal information and never `Public`. Downward leakage refuses (`FDCARE-REF-258`
at ingest; §11/§27 refusal `212` on fixtures; `268` and `269` at release).

**Persistent keys are `Pseudonym` fields (`DESIGN`, §9.5's `INV-ID-4`; R3-M19).** `TenantDecedentKey`,
`TenantPartyKey`, `RemainsUnitId`, `TagDigest` and `CaseId` are classed `FieldClass::Pseudonym` (§32.4) wherever a
sink format carries them, however opaque or salted: each carries a protected label, purpose and retention like the
record it keys, never appears in a public release (`268`), never leaves `Tenant` or `Vault(PII)` for a lower level
by relabelling, and reaches an `Aggregate` field only after the recorded re-identification assessment
(`ADR-DATA-12`, `OPEN-DATA-12`). Erasure of the record a key indexes reaches every release that carried the key
(§12's erasure closure, through `ADR-DATA-12`'s release register).

| Regime | Scope & anchor (FACT / OPEN) | Binding operational rule |
|---|---|---|
| HIPAA 45 CFR 164.512(g)(2) | PHI 50 yr post-death; homes non-cov (E260) | Inbound PHI stays in `Vault(PII)` |
| TCPA 47 CFR 64.1200(f)(9) | AI voice = artificial (E261, ADJ P10) | Written consent mktg/preneed; UNCL |
| Colorado SB 26-189 | Eff. 2027-01-01 high-risk AI (E262) | Human-ratified proposals only |
| PIPEDA / AB PIPA / QC L25 | Pierson's; QC grief unless refused (E263) | Enforce refusal flags in Vault |
| WA MHMDA/BIPA/GLBA/CCPA | Unaudited rules (E263, `OPEN-PRIV-1`) | No biometrics/resale; Real closed |
| OPC PIPEDA bulletin | De-identified ≠ anonymous if linkage is a serious possibility (R3-M19; App. L) [U] | Field classes; re-id assessment (`OPEN-DATA-12`) |
| CDC WONDER data use | Statistical reporting only; no re-id; no stats on <= 9 deaths (R3-R04; App. L) | `L-SUP` purposes; release view; synthetic red-team |

- **TCPA & Canada UNCL (`ADJ-10`, `ADJ P10`):** Outbound AI-voice telemarketing (including preneed follow-up)
  requires **prior express written consent**; non-marketing calls require prior express consent; Canada UNCL
  applies; zero grief-targeting features and zero voice cloning are permitted anywhere in the system.
- **`OPEN-PRIV-1` (Legal Lead · M2):** Complete privacy audit covering WA MHMDA, IL BIPA, GLBA Safeguards,
  NAIC Model Bulletin, CCPA/CPRA, and CO `SB 26-189` preneed scope. Fail-closed default: zero biometric
  collection, zero consumer data resale, and `Real` closed until audit passes.

**Mandatory pre-persistence PII scrubbing (`INV-P10`, `G-PII-INGEST`, `FDCARE-REF-258`):**
1. **VA Gravesite Locator (`4.06`, `3u66-fxug`, `E334`):** Strip decedent names, DOB, DOD, and service branch
   before disk write; persist only cemetery-level aggregate counts and date-span activity proxies.
2. **Free statewide/provincial parcels (`5.09`, `5.13`, `E356`):** Strip `OWNER_NAME` and taxpayer mailing
   fields at ingest; retain only parcel geometry, acreage, land-use/exempt class, and anonymized parcel ID.
3. **State licensing rosters (`3.10` CA DCA, `E348`):** Strip individual licensee residential addresses;
   retain only establishment records and business locations. Natural-person licensee rows of `3.06` IL IDFPR,
   `3.08` CT and `3.09` CO stay in `L-INT` for §22 spot checks, never in `L-CORE`, fixtures or releases; IL rows
   keep their ODbL obligations (`INV-DATA-7`).
4. **FL FGDL (`4.15`, `E353`):** Strip all Find-a-Grave-derived memorial columns prior to writing `L-INT`.
5. **Fixtures, logs, and FA outbox (`INV-P10`):** Synthetic persons only; `TenantDecedentKey` uses opaque
   salted hashes (`§9`, `ADJ-12`), which keep it a `Pseudonym` field, never an anonymous one (`INV-ID-4`). Any
   natural-person PII match fails `GATE-DATA-01` on the declared runner (`exit 7`).

```PART-REGISTERS
ADR-DATA-01 | Five lanes derived from the full label; opaque-ID Core/Odbl split; THC 4.14 internal (R3-S05) | §32.3
ADR-DATA-02 | Day-1 snapshotter, per-domain clocks; manifest carries rights, lineage, edition, access (R3-S05) | §32.3
ADR-DATA-03 | Phased atlas, 857.6 M-pair M2+ routing budget; routing under §13's use qualification (R3-S14) | §32.3
ADR-DATA-04 | Issuer-neutral SEC EDGAR EX-99.1 mirror with fixed comparable_base_year | §32.3
ADR-DATA-05 | Access etiquette, PII stripping, two subject-typed id cascades at ingest, crosswalks (R3-S04) | §32.3
ADR-DATA-06 | Rights as a product: SourceRights in §7.4's Label; obligations unite, purposes meet (R3-S05) | §32.3
ADR-DATA-07 | Lineage decides ODbL class; public use triggers duties; ODbL bundle is a route (R3-S06) | §32.3
ADR-DATA-08 | Terms rows per theme x source x region x release; Addresses not ODbL; drift held (R3-S07) | §32.3
ADR-DATA-09 | Versioned CDC source-edition adapter; 160% CI-width rule; < 20 kept as program policy (R3-R04) | §32.3
ADR-DATA-10 | Source rows carry the denominators §14's BenchmarkSpec needs (729 without them) (R3-R02) | §32.3
ADR-DATA-11 | Review-then-import of acquired evidence; received rights only; exclusion grounds (R3-R06) | §32.3
ADR-DATA-12 | Field-level release contract; pseudonyms not anonymous; calendar-slot release timing (R3-M19) | §32.3
ADR-DATA-13 | Crossings carry a CrossingContract with verification status (R3-S01, suite A) | §32.3
INV-DATA-1 | One complete label per artifact; stored lane derived from it; non-core never in L-CORE (R3-S05) | §32.6
INV-DATA-2 | AssetbaseOdbl joins AssetbaseCore by opaque SiteId/OriginId only; not sufficient (R3-S06) | §32.6
INV-DATA-3 | WONDER <= 9 stored as [0, 9]; no back-solve; unreliable and < 20 rates withheld (R3-R04) | §32.6
INV-DATA-4 | Every mortality rate Claim carries an explicit pop_vintage matching its denominator | §32.6
INV-DATA-5 | Raw L-INT bytes never redistribute; derived moments cross keeping obligations, purposes (R3-S05) | §32.6
INV-DATA-6 | Excluded T3 sources hard-blocked at load/fetch; ground recorded; neither ground fetches (R3-S05) | §32.6
INV-DATA-7 | PII and FGDL FaG fields stripped pre-disk; natural-person licensee rows only in L-INT | §32.6
INV-DATA-8 | No cross-base-year EDGAR splice, no cross-domain forecast pool, no Unknown imputation | §32.6
INV-DATA-9 | Derivation never weakens a label: obligations unite; purposes, export intersect (R3-S05) | §32.6
INV-DATA-10 | Lineage survives key substitution; ODbL input in any non-key role carries ODbL (R3-S06) | §32.6
INV-DATA-11 | WONDER semantics are the edition's; program policy at release; signed revisions (R3-R04) | §32.6
INV-DATA-12 | Field-level release contract; re-id assessment; release time is its calendar slot (R3-M19) | §32.6
INV-DATA-13 | Acquired evidence enters only after a human ImportReview, under received rights (R3-R06) | §32.6
G-LANE | Computes each class x sink cell as the meet of the label's components before write/export (R3-S05) | §32.6
G-SUPP | Blocks raw/back-solved WONDER <= 9, interval narrowing, and rates the release view withholds (R3-R04) | §32.6
G-PII-INGEST | Pre-persistence scrubber stripping VA/parcel/DCA PII and FGDL Find-a-Grave fields | §32.6
G-BASE-SPLICE | Rejects joining comparable issuer KPIs across distinct comparable_base_year values | §32.6
G-IGNORANCE | Refuses an ingest write of an imputed number into a non-known attribute (262; render is 700) | §32.6
G-TERMS-DRIFT | Holds a changed terms_sha256 or an unknown terms row until re-admitted (260) (R3-S07) | §32.6
G-LINEAGE | Recomputes OdblClass from FMT-LINEAGE-1 before core write or release (266, 267; R3-S06) | §32.6
G-EDITION | Binds each WONDER cell to its source edition's rules (271; R3-R04) | §32.6
G-RELEASE | Field contract, re-id assessment and calendar slot at every release (268, 269; R3-M19) | §32.6
G-IMPORT | Import needs a human ImportReview and the received rights; no excluded source (270; R3-R06) | §32.6
FDCARE-REF-250 | SourceUnregisteredOrMissing (exit 3): unknown R6 source ID or missing snapshot | §32.7
FDCARE-REF-251 | VintageManifestCorrupt (exit 8): SHA-256 content or terms digest mismatch | §32.7
FDCARE-REF-252 | PopVintageMissing (exit 3): mortality rate Claim omits pop_vintage | §32.7
FDCARE-REF-253 | OdblCrossLayerTaint (exit 7): L-ODBL bytes targeted at L-CORE or fixtures | §32.7
FDCARE-REF-254 | OdblJoinKeyViolation (exit 7): osm_id in AssetbaseCore or non-opaque join | §32.7
FDCARE-REF-255 | WonderSuppressionViolation (exit 7): raw/back-solved WONDER <= 9 or < 20 rate | §32.7
FDCARE-REF-256 | InternalT2ExportBlocked (exit 7): raw L-INT bytes targeted at L-CORE or export | §32.7
FDCARE-REF-257 | ExcludedT3SourceBlocked (exit 7): fetch/ref hits excluded_sources.toml | §32.7
FDCARE-REF-258 | PiiDetectedAtIngest (exit 7): unstripped PII or FGDL FaG column at persistence | §32.7
FDCARE-REF-259 | DistributionRiderBlocked (exit 7): external export blocked; internal only (ODR-07) | §32.7
FDCARE-REF-260 | UnlicensedSourceQuarantined (exit 7): unconfirmed or changed terms reach export | §32.7
FDCARE-REF-261 | ComparableBaseSpliceBlocked (exit 3): EDGAR series spliced across base years | §32.7
FDCARE-REF-262 | UnobservedAttributeImputed (exit 3): ingest write of an imputed number; render stage is 700 | §32.7
FDCARE-REF-265 | RightsLabelWeakened (exit 7): lane disagrees with label, or derivation weakens it (R3-S05) | §32.7
FDCARE-REF-266 | OdblLineageMissing (exit 7): lineage node missing or OdblClass mismatched (R3-S06) | §32.7
FDCARE-REF-267 | OdblReleaseBundleMissing (exit 7): public use of a Derivative without bundle (R3-S06) | §32.7
FDCARE-REF-268 | ReleaseFieldUnassessed (exit 7): unclassed field, pseudonym, no re-id record (R3-M19) | §32.7
FDCARE-REF-269 | ReleaseTimingDataDependent (exit 7): release off its slot or from tenant input (R3-M20) | §32.7
FDCARE-REF-270 | ImportWithoutReview (exit 7): import without human review or under other rights (R3-R06) | §32.7
FDCARE-REF-271 | EditionRuleMismatch (exit 3): another edition's rules, or policy as verdict (R3-R04) | §32.7
NOTE | Sub-families: DATA-RIGHTS 265–270 exit 7; DATA-EDITION 271 exit 3 | §32.7
NOTE | 271 (ingest) and §14's 728 (forecast) are two stages of one edition rule; each cites the other (R3-R04) | §32.7
ALIAS FDCARE-REF-702 → FDCARE-REF-254 | §13's NonOpaqueJoinKey is §32's OdblJoinKeyViolation (exit 7) | §32.7
ALIAS FDCARE-REF-263 → FDCARE-REF-234 | Stale source is §10's SourceStale; reads exit 4 Stale | §32.7
ALIAS FDCARE-REF-264 → FDCARE-REF-221 | Late or unproven registration is §10's | §32.7
FMT-CROSS-1 | Ingest → main crossing: JSONL or CSV, BLAKE3 manifest, CrossingContract header (R3-S01) | §32.4
FMT-VINTAGE-1 | SourceManifest JSONL (FMT-CROSS-1); carries rights, edition, access, acquisition (R3-S05) | §32.4
FMT-ASSETBASE-CORE-1 | L-CORE national tabular asset skeleton and ignorance map, FMT-CROSS-1 CSV | §32.4
FMT-ASSETBASE-ODBL-1 | Separate L-ODBL geometry and catchment store joined by SiteId/OriginId | §32.4
FMT-SUPP-CELL-1 | L-SUP WonderCell table: [0, 9] intervals, source support, edition, signed revision (R3-R04) | §32.4
FMT-ISSUER-MIRROR-1 | L-CORE SEC EDGAR EX-99.1 issuer table format with base year and KAT witness | §32.4
FMT-LINEAGE-1 | Content-addressed lineage node: input digests x roles, transform, OdblClass (R3-S06) | §32.4
FMT-TERMS-1 | TermsRow per source x theme x provider x region x release with obligations (R3-S07) | §32.4
FMT-IMPORT-1 | Append-only ImportReview: manifest, acquisition, received rights, human reviewer (R3-R06) | §32.4
FMT-RELEASE-1 | ReleasePlan: field classes, calendar slot, re-id record, ODbL bundle; never a send (R3-M19) | §32.4
ALIAS FMT-DEMAND-1 → FMT-FCST-1 | Forecast registration is §10.6's ForecastRecord | §32.4
ALIAS FMT-DEMAND-2 → FMT-VINTAGE-1 | Provisional demand vintage is this section's SourceManifest | §32.4
NOTE | CountCell is §9.4's (fdcare-core::count, linked by both closures); ingest writes it, main reads it | §32.4
NOTE | Canonical: CrossingContract, VerificationStatus; §29.12 wraps them; producer is ClosureReceipt (R3-R11) | §32.4
NOTE | §32.5 benchmarks use §14.4's MapFeatures (NSD, GNIS) and NonemployerFirms denominators (R3-R02) | §32.5
NOTE | SourceManifest absorbs FMT-SNAP-1 (adds `fetched`); dates CivilDate, digests Sha256/Digest32 | §32.4
GATE-DATA-01 | M0 arms A–D: 224 + 384 cells, 47 drop-one mutants, 9 lineage/terms fixtures; 0 escapes (R3-S05) | §32.9
GATE-DATA-02 | M0 CDC adapter: 7 synthetic edition cases exact; Garwood 7/8/20 widths (R3-R04) | §32.9
NOTE | GATE-TAPE-01 is §10.8's one record; §32 supplies clause (a)'s week-1 manifest and clause (f) | §32.9
GATE-PUB-01 | M0 8/8 KAT-DC-19 exact, 9M-2026 identity, KAT-DC-33, >= 95% of 9M cells; §25.8 rounding rule | §32.9
DECIDE-PUB-01 | Blind Q4-2026 EX-99.1 extraction run when the filing lands; arms KILL-DATA-2 | §32.9
GATE-TWIN-01 | M2 run 1 of the >= 57/60 audit (run 2 is GATE-ATLAS-01); per-relation-type sample (R3-S04) | §32.9
GATE-DATA-03 | M2 admission: release fields, re-id, slot timing, ODbL bundle, crossings (R3-M19) | §32.9
GATE-DATA-04 | M2 admission: review-then-import fixtures; tenant results never move public artifacts (R3-R06) | §32.9
DECIDE-DATA-01 | M3 decision-relevant closures per acquisition dollar vs public layers (R3-R06) | §32.9
NOTE | DECIDE-DEMAND-01 is §14.8's one record; §32 supplies per-domain tapes, n_eff and power | §32.9
BET-DATA-1 | Monthly WONDER TSVs + StatCan batch pulls build a lawful leak-free vintage triangle | §32.9
BET-DATA-2 | Public routing within <= 2 pp median plus tail, recall, ranking; DECIDE-ATLAS-01 (R3-S14) | §32.9
BET-DATA-3 | Typed acquisitions close more decision-relevant gaps per dollar than public layers (R3-R06) | §32.9
KILL-DATA-1 | Firewall leak or licence revocation quarantines artifact; T0/synthetic core fallback | §32.9
KILL-DATA-2 | DECIDE-PUB-01 fidelity < 80% demotes the mirror to manual quarterly transcription | §32.9
ALIAS KILL-DATA-3 → KILL-DEMAND-1 | §32's copy of the demand kill; trigger is §14.8's | §32.9
KAT-DC-19 | SCI FY2025 roll-forward, exact footing; $14,559K and $17,106K conflicted | §32.3
KAT-DC-33 | EDGAR comparable-location base-year non-splice invariant check | §32.3
NOTE | KAT-DC-20 keeps R4's meaning (mirror-policy identities); §32.3's non-splice check is KAT-DC-33 | §32.3
OPEN-DATA-1 | WONDER page states 1-9 and 0-9; scripted form terms ([0, 9]; source support apart) (R3-R04) | §32.10
OPEN-DATA-2 | Sub-national ViSER/Socrata or Delphi archive (default: monthly county TSVs) | §32.10
OPEN-DATA-3 | THC Atlas 4.14 reuse terms (default: T1 internal use, no export); absorbs OPEN-ATLAS-6 | §32.10
OPEN-DATA-4 | CA road topology, use fitness, CD mortality; no CA dispatch; absorbs OPEN-ATLAS-3 (R3-S14) | §32.10
OPEN-DATA-5 | 35-state board sweep, disposition tables, records requests; absorbs OPEN-ATLAS-9 | §32.10
OPEN-DATA-6 | Florida DFS lookup URL retirement on 2027-01-26 (pin replacement, manual only) | §32.10
OPEN-DATA-7 | USGS legacy WaterServices Q1 2027 decommission (default: OGC API host only) | §32.10
OPEN-DATA-8 | US active-cemetery denominator (default: Unknown unless evidenced); absorbs OPEN-ATLAS-5 | §32.10
OPEN-DATA-9 | NCHS/WONDER purpose clause vs FDC uses (default: Sim/gym calibration only) (R3-R04) | §32.10
OPEN-DATA-10 | ODbL class of uncertain transformations (default: RulingPending = Derivative) (R3-S06) | §32.10
OPEN-DATA-11 | Overture source rows without a stated licence (default: held, 260) (R3-S07) | §32.10
OPEN-DATA-12 | Re-identification assessment method, threshold, budget (default: no public aggregate) (R3-M19) | §32.10
OPEN-LIC-1a | Build-time permission record for agents, gym operators, lab runs (M0 week 1) | App F.1
OPEN-LIC-1b | Release terms for the gym, binaries and receipts (closed by ODR-07: internal through M4) | App F.1
ALIAS OPEN-LIC-1 → OPEN-LIC-1a, OPEN-LIC-1b | Rider question split: build-time use and release | App F.1
OPEN-PRIV-1 | Privacy audit: WA MHMDA, IL BIPA, GLBA, NAIC, CCPA, CO SB 26-189 preneed scope | App F.4
NOTE | Persistent keys of INV-ID-4 are Pseudonym fields wherever a sink carries them (R3-M19) | App F.4
```
