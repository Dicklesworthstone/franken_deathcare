## 32. The public-data lane

### 32.1 What it owns and decisions served

The public-data lane owns US and Canadian public-data ingestion, the five-lane licence and privacy firewall,
Day-1 vintage snapshotting, the register-before-resolve public validation tape (`IW-06`), the issuer-neutral
public-company mirror (SCI and Carriage EX-99.1 plus `KAT-DC-19`/`KAT-DC-33`), the M0–M1 tabular national
asset skeleton, M2+ continental drive-time catchments and published ignorance map (`IW-13`), and live
public validation corpora (`E320`–`E379`, `ADJ-8`, `ADJ-12`).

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
- **Three national unobservables (`FACT`, `E373`–`E375`, `C017 [VERIFIED]`):** Zero free public sources
  report (1) remaining cemetery inventory (graves, crypts, niches), (2) per-funeral-home case volumes, or
  (3) per-entity preneed or perpetual-care trust balances. The twin MUST render knowledge states, never
  imputed node numbers (`KILL-ATLAS-1`, §13.8).
- **Mortality clocks (`FACT`, `E321`, `E323`, `C018 [PARTIAL]`, `C032 [VERIFIED]`, `ADJ P5`):** CDC WONDER
  Provisional provides county × month counts with `1–9` suppression (stored fail-closed as `[0, 9]`) via
  web query only (XML-POST API is national-only); NCHS VSRR dashboards were archived `2026-11-18`. Live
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

### 32.3 Decisions

- **`ADR-DATA-01` — Five licence/privacy lanes and opaque-ID Collective Database split (`DESIGN`, `ADJ-12`,
  `E331`, `E354`, `C032 [VERIFIED]`).** Every ingested artifact MUST belong to exactly one lane from commit
  1: `L-CORE` (`T0`/`T1`), `L-ODBL` (`T1-SA`: OSM PBFs, OSRM matrices/isochrones built from OSM, **IL IDFPR
  `3.06`**, Overture non-places themes), `L-SUP` (`T1-SUP`: CDC WONDER sub-national cells), `L-INT` (`T2`
  internal calibration only — including **FL FGDL `4.15`** with Find-a-Grave fields stripped at ingest per
  `E353`, NCHS record-level microdata `1.07` (aggregates only cross; `OPEN-DATA-9`) and natural-person licensee
  rows of `3.06`, `3.08` and `3.09` (`INV-DATA-7`)), and `L-BAN` (`T3` hard blocklist). **THC Atlas `4.14`**
  (catalog `T1`, no licence stated, `E353`) is `L-CORE` for internal use, as `ADJ-12` rules; its geometry is
  never exported, fixtured or released until `OPEN-DATA-3` confirms reuse terms (`FDCARE-REF-260`). WONDER
  cells and `1.07` carry a `purpose_restriction` that `G-LANE` checks per sink (`OPEN-DATA-9`). `fdcare-ingest`
  emits two independent content-addressed artifacts — **`AssetbaseCore`** (`L-CORE`) and **`AssetbaseOdbl`**
  (`L-ODBL`) — joined exclusively by opaque `SiteId` or `OriginId`. `osm_id` MUST NEVER appear in
  `AssetbaseCore`, preserving ODbL 1.0 Collective Database isolation (`E331`, `X7 §3.5`).

- **`ADR-DATA-02` — Day-1 vintage snapshotter and per-domain validation clocks (`DESIGN`, `IW-06`, `ADJ-8`,
  `ADJ P5`, `E320`–`E326`).** Every pull writes an immutable `SourceManifest` recording `pull_date_utc`, `fetched`,
  `data_vintage`, `pop_vintage`, `content_sha256`, `terms_sha256`, `licence_confirmed`, `purpose_restriction`,
  and `pii_stripped_attestation`. Starting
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
  Canadian CMAs/CAs alongside 935 US CBSAs. The `9.3 GiB` (`W=64`) national demand cube MUST be mmap-backed;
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
  CA DCA individual home addresses (`E348`), and FGDL Find-a-Grave columns (`E353`). Entity resolution uses
  a deterministic cascade (`state_licence_no -> EIN/CRA_BN -> FRS_RegistryID -> GNIS_ID/NSD_PERMANENT_ID ->
  geocoded fuzzy name+address with confidence`) and versioned geography crosswalks for CT 2022 planning
  regions, AK boroughs, and Canada 2021->2026 census boundaries (`E378`).

### 32.4 Types and persisted formats

```rust
// DESIGN — crate: fdcare-ingest (lanes, snapshot, assetbase_*), in the ingest closure; it links only S0
// fdcare-core (§30.5), whose CivilDate, DcInstant, Digest32, Sha256 and CountCell it uses. Forecast records, the
// vintage rule and tape entries are §10.6's (ForecastRecord FMT-FCST-1, OutcomeVintageRule, TapeEntry FMT-TAPE-1).
pub enum LicenceLane { CoreT0T1, OdblT1Sa, WonderSuppressed, InternalT2, ExcludedT3 }
pub enum FreshnessState { Current, MonthlyBatchPending, Stale { silent_days: u32 } } // → §10's LaneState
pub enum PurposeClause { NchsHealthStatistical }  // OPEN-DATA-9; G-LANE checks it per sink
pub struct SourceManifest {              // FMT-VINTAGE-1; also the first-capture snapshot record (§12.4)
    pub source_id: String,               // R6 catalog ID, e.g. "1.02", "4.02"
    pub lane: LicenceLane,
    pub pull_date_utc: CivilDate,        // §8.5; no chrono type crosses
    pub fetched: DcInstant,              // first-capture instant, read by the tape (§10.6)
    pub data_vintage: String,            // e.g. "2026-11", "CY2024", "FY2025-10K"
    pub pop_vintage: Option<String>,     // mandatory on all mortality-rate claims (E320)
    pub content_sha256: Sha256,          // publisher checksum; CAS ids are BLAKE3 (§12.4)
    pub terms_sha256: Sha256,            // a change is held by G-TERMS-DRIFT (260)
    pub licence_confirmed: bool,         // false: internal use only; export, fixture, release refuse (260)
    pub purpose_restriction: Option<PurposeClause>,
    pub pii_stripped_attestation: Option<Digest32>,
    pub freshness: FreshnessState,
}
// Counts are §9.4's `CountCell` (fdcare-core::count): Observed, Suppressed { lo: 0, hi: 9 } for WONDER
// sub-national cells (E321), MissingShutdown for CPI SEGD02 Oct-2025 (E340–E341). Ingest writes it as
// FMT-SUPP-CELL-1; main reads the same type.
pub struct AssetbaseCore {
    pub digest: Digest32,
    pub sites: Vec<CoreSiteRecord>,      // opaque SiteId/OriginId only; zero osm_id
    pub gaps: Vec<IgnoranceRow>,
}
pub struct AssetbaseOdbl {
    pub digest: Digest32,
    pub core_digest: Digest32,
    pub by_site: Vec<(SiteId, OdblGeom)>, // joined strictly by opaque SiteId/OriginId
}
```

| Format ID | Magic · Layout | Owner module | Lane & key invariant |
|---|---|---|---|
| `FMT-CROSS-1` | canonical JSONL or RFC 4180 CSV; UTF-8; fixed columns | `fdcare-ingest` | BLAKE3 manifest. |
| `FMT-VINTAGE-1` | CROSS-1 JSONL + SHA-256 | `fdcare-ingest::snapshot` | Append-only `SourceManifest`. |
| `FMT-ASSETBASE-CORE-1` | CROSS-1 CSV + manifest | `fdcare-ingest::assetbase_core` | L-CORE; SiteId; zero osm_id. |
| `FMT-ASSETBASE-ODBL-1` | CROSS-1 CSV + ODbL | `fdcare-ingest::assetbase_odbl` | L-ODBL; separate; joins by ID. |
| `FMT-SUPP-CELL-1` | CROSS-1 CSV lo/hi | `fdcare-ingest::lanes` | L-SUP; [0, 9] intervals; no raw export. |
| `FMT-ISSUER-MIRROR-1` | CROSS-1 JSONL + witness | `fdcare-ingest::edgar` | L-CORE EDGAR; base yr; KAT-DC-19/33. |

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

**Autocorrelation and wedge-scale discipline (`DERIVATION`, `X7 §3.1`, `X4 §2.3`–`§2.4`):**
- Ignoring AR(1) temporal correlation `(1+φ)/(1-φ)` overstates weekly US power (`0.86 -> 0.47` at `φ = 0.5`,
  `0.31` at `φ = 0.7` over 52 weeks, `X7 §3.1`). Under HAC/AR(1) `n_eff` (`11.7–18.8` at month 12, M2),
  one-sided `α = 0.025` power at `SNR = 0.5`, Φ(0.5·√n_eff − 1.96), is **`0.40–0.58`** at month 12 and
  `0.69–0.78` at `n_eff = 24–30` (month 24, M4; `X4 §2.4`, re-derived). Canadian errors within one release share
  that release's revision shock, bounding `n_eff` by release count (`<= 12/yr`, `0` since `2026-07-09`;
  `X4 §2.1`), so the Canadian domain reads `Indeterminate` while StatCan is silent.
- Quarterly operator tests (`n = 8`, `SNR = 0.5`, one-sided `α = 0.025`) have power `0.229` (`0.105` at
  `n = 4`; `X4 §2.5`), so SCI/Carriage series are strictly descriptive sanity checks and `KAT` witnesses.
- At wedge scale (`~1,600` cases/yr = `30.7` cases/wk, Poisson SD `5.5/wk`, `11.1/4-wk`), a `5%` county-mean
  skill gain cuts weekly cluster predictive SD by `0.13%–1.15%` (`X4 §2.3`), whereas `BL-D0` already captures
  the `+20%` winter seasonal shift (`2.2 SD`). Demand skill is therefore a **realism and class-pruning check**
  for the gym, not a wedge value claim (`ADJ-8`).

### 32.6 Invariants and guards

- **`INV-DATA-1` (Strict lane isolation):** Every ingested artifact and Claim carries exactly one
  `LicenceLane`; `L-ODBL`, `L-SUP`, `L-INT`, and `L-BAN` bytes MUST NEVER enter `L-CORE` or shipped fixtures.
- **`INV-DATA-2` (Opaque join-key barrier):** `AssetbaseOdbl` joins to `AssetbaseCore` exclusively via opaque
  `SiteId` or `OriginId`; `osm_id` and ODbL geometries MUST NEVER appear in `AssetbaseCore` (`ADJ-12`).
- **`INV-DATA-3` (WONDER suppression non-disclosure):** Sub-national WONDER counts `<= 9` (and rates on
  `< 20` deaths) are stored exclusively as `CountCell::Suppressed { lo: 0, hi: 9 }` and MUST NEVER be
  exported raw or back-solved from complementary state/county margins (`E321`, `C032 [VERIFIED]`). Overlapping
  totals or complements leave only through a frozen release view registered here, with complementary
  suppression across requests and vintages, so no release, alone or with earlier ones, reconstructs a protected
  cell or a rate derived from one (§9's `ADR-SUP-02`, `INV-SUP-2`).
- **`INV-DATA-4` (Mandatory population vintage):** Every mortality rate Claim MUST carry an explicit
  `pop_vintage` matching its denominator pull (`E320`, `E378`; 2025 declines vary `4.6%` vs `~2%` by vintage).
- **`INV-DATA-5` (Zero raw T2 redistribution):** `L-INT` sources feed calibration only; only derived summary
  moments or regression coefficients with provenance MAY cross into `L-CORE` (`E371`).
- **`INV-DATA-6` (Hard T3 exclusion):** Any source ID, domain, or URL in `registries/excluded_sources.toml`
  is blocked at config load and runtime; zero automated crawlers touch T3 or CAPTCHA-gated portals (`E367`).
- **`INV-DATA-7` (Pre-persistence PII stripping):** Personal names, dates of birth/death, individual licensee
  records (any row whose licence holder is a natural person: kept only in `L-INT` for §22 spot checks, never in
  `L-CORE`, fixtures or releases; IL `3.06` rows keep their ODbL obligations), parcel owner names, and scraped
  memorial fields MUST be stripped before disk persistence (`INV-P10`, `E334`, `E348`, `E353`, `E356`).
- **`INV-DATA-8` (Honest provenance and non-imputation):** Comparable-location issuer series MUST NOT splice
  across `comparable_base_year` resets (`E206`), forecast domains MUST NOT be pooled, and `Unknown` atlas
  attributes MUST render their knowledge state, never an imputed number (`KILL-ATLAS-1`).

**Enforced guards:** `G-LANE` (checks the class × sink matrix of `GATE-DATA-01`, `licence_confirmed` and
`purpose_restriction` before any write/export), `G-SUPP` (blocks raw/back-solved WONDER `0–9` counts or `< 20`
rate denominators), `G-PII-INGEST` (pre-persistence PII and Find-a-Grave column scrubber), `G-BASE-SPLICE`
(rejects cross-base-year EDGAR joins), `G-IGNORANCE` (refuses an ingest write that stores an imputed number in a
non-known atlas attribute, `262`; rendering one is §13.5's `G-RENDER`, `700`), and `G-TERMS-DRIFT` (a pull
whose `terms_sha256` differs from the last admitted one is held, `260`, until a human re-reads the terms and
re-admits the lane; earlier vintages stay valid under their own terms digest).

### 32.7 Refusals

All data-lane refusals live strictly inside spine §S10 block **`FDCARE-REF-250`–`FDCARE-REF-299`**. Exit
codes follow §S10 (never `1`) and the family rule of §11.4, one exit per declared sub-family (App. I.4's groups
for §32: 3: 250, 252, 261–262; 7: 253–260; 8: 251); basis kinds follow `C115 [VERIFIED]`.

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
| `FDCARE-REF-259` | `DistributionRiderBlocked` | 7 | `LEGAL_CITED` | Keep internal or clear `OPEN-LIC-1b` |
| `FDCARE-REF-260` | `UnlicensedSourceQuarantined` | 7 | `LEGAL_INDETERMINATE` | Confirm or re-read terms |
| `FDCARE-REF-261` | `ComparableBaseSpliceBlocked` | 3 | `EXTERNAL_AUTHORITY` | Use one base year; never splice |
| `FDCARE-REF-262` | `UnobservedAttributeImputed` | 3 | `EXTERNAL_AUTHORITY` | `fdcare data gaps --attribute <a>` |

263 and 264 are retired: a stale source is §10's `234 SourceStale` and a late or unproven registration is §10's
`221 RegisteredAfterAvailability`. A stale lane is a knowledge state (`ADJ-8`): reads return exit `4` with
`freshness_state: Stale`, and only gate-eligible scoring refuses (`234`); no flag silences it.

**Trigger notes:** `250`–`252` block missing snapshots, corrupt `FMT-VINTAGE-1` digests, or unvintaged death
rates; `253`–`254` guard `AssetbaseCore` against ODbL bytes or `osm_id` leakage (`254` is the one non-opaque
join-key refusal; §13.5 cites it); `255`–`257` enforce WONDER suppression (`<= 9` counts, `< 20` rates), `L-INT`
raw isolation, and `excluded_sources.toml`; `258` pairs with §11/§27 refusal `212` on fixtures to block
VA/parcel/DCA PII and FGDL Find-a-Grave columns before disk;
`259` enforces `OPEN-LIC-1b` (`E115`); `260` refuses export, fixture or shippable release of a source whose
terms are unconfirmed (THC `4.14`, used internally) or changed (`G-TERMS-DRIFT`), and holds a changed-terms
pull; `261` guards EDGAR base years. `262` guards `KILL-ATLAS-1` at the ingest-write stage: it refuses a write
that stores an imputed number as an observation of a non-known attribute. Rendering or querying a number for a
non-known attribute is the render stage, §13.6's `700 UnknownAttributeNoNumber` (`G-RENDER`); each cites the other.

### 32.8 Agent surface and verbs

Every verb emits one FMT-ENV-1 envelope (§11.4). Its payload is the named extension `data.sources`
(`source_manifests[]`, `lane_isolation_digest`, `freshness_state`, `knowledge_coverage`); the provenance fields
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
| `fdcare data verify-firewall` | `--matrix full`, `--out` | Runs 224-cell `GATE-DATA-01`; refusal and pass proof |
| `fdcare data status` | `--domain <name>` | Pull/pop vintage, `FreshnessState`, terms, purpose, next ops |
| `fdcare data gaps` | `--geo`, `--attribute` | Publishes `IW-13` ignorance map; zero imputed nums |
| `fdcare data reconcile` | `--state`, `--source`, `--sample 60` | Runs crosswalks, entity audit, SHA checks |
| `fdcare public reproduce` | `--issuer`, `--kat 19\|33` | `FMT-ISSUER-MIRROR-1` + witness (residuals conflicted) |
| (`fdcare forecast …`, `fdcare tape show\|status`) | §10.8 | Owned by §10; `--lane` filters by lane |

**Agent permissions:** Agents **MAY** inspect `L-CORE`, query `data status` and `data gaps`, register and
score forecasts through §10's verbs, and run `verify-firewall` / `public reproduce`. Agents **MUST NOT** fetch
T3 URLs, crawl CAPTCHA/lookup state boards, export raw `L-INT`/`L-SUP`/`L-ODBL` data into `L-CORE` or fixtures,
export or fixture a source with unconfirmed or changed terms (`4.14`), re-admit a lane after a terms change, or
modify `registries/excluded_sources.toml`, `lane_sink_matrix.toml` or `distribution_targets.toml`.

### 32.9 Gates, decide records, bets, and kills

Per `ADJ-7`, milestone exit gates verify **deterministic machinery only**. Forecast skill against baselines
is registered as a **DECIDE record**, never an exit gate.

| ID | Ms | Kind | Exact pass rule | Arms |
|---|---|---|---|---|
| `GATE-DATA-01` | M0 | Exit | 224-cell class×sink×enc×path matrix: 0 escapes, 0 false refusals | `KILL-DATA-1` |
| `GATE-TAPE-01` (f) | M0 | Exit | §10.8's gate: week-1 manifest (a); 12/12 ingest faults refuse (f) | `KILL-DATA-1` |
| `GATE-PUB-01` | M0 | Exit | 8/8 `KAT-DC-19` exact, 9M-26 identity, `KAT-DC-33`, >= 95% 9M cells | `KILL-DATA-2` |
| `DECIDE-PUB-01` | at filing | Decide | Blind Q4-2026 EX-99.1 extraction; recorded either way | `KILL-DATA-2` |
| `GATE-TWIN-01` | M2 | Exit | Run 1: 100% keys/vintage + 0/10k unknowns + >= 57/60 per state | `KILL-DATA-1` |

**Gate arithmetic and fallbacks (`DERIVATION`, `X4 §2.4`–`§2.5`, `B2 §6.14`):**
- **`GATE-DATA-01` (`X4 A-6`):** Enumerates `7 classes` (5 lanes + `PII` + `RiderBound` artifact) `× 8 sinks`
  (fixture, FA outbox, MCP payload, log, error text, agent/LLM context, public release, upstream patch) `× 2
  encodings` (raw, serialized/derived) `× 2 paths` (ingest, read) = `224` cells, each labelled allowed or
  forbidden in `registries/lane_sink_matrix.toml`. Every forbidden cell (`L-BAN`, raw/back-solved WONDER `<= 9`,
  raw `L-INT`, cross-layer `L-ODBL`/`osm_id`, PII, rider export, unconfirmed terms) MUST refuse (`exit 7`, `0`
  escapes) and every allowed cell MUST pass (`0` false refusals), so a firewall that refuses everything fails. If
  statistical leak bounds are sampled, `n >= 59/family` (`0/59` CP95 UB `<= 4.95%`, `X4 §2.5`).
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
- **`GATE-TWIN-01` (`B2 §6.14`, `ADJ-12`):** Run 1 of the one audit protocol; run 2 is §13.8's `GATE-ATLAS-01`
  (M3, full graph). This run is on the registry graph that gates routing in the ingest closure, and BET-4 reads
  it at M2. Zero naked numbers on non-known attributes across `10,000` random renders; entity-resolution audit
  `>= 57/60` in each of CT, CO and NY. Per-state exact-binomial pass probability is `0.997 / 0.894 / 0.647 /
  0.137` at true precision `0.99 / 0.97 / 0.95 / 0.90`; all three must pass, so the joint probability is `0.991
  / 0.715 / 0.271 / 0.003` (independent states): a true-97% resolver fails one run in 3.5. A `56/60` threshold
  would pass it at `0.901` but pass a 95% resolver at `0.551`.
- **Demand (§14.8):** `DECIDE-DEMAND-01` is one record, §14.8's (registered M1; M2 diagnostic, M4 decision),
  and `KILL-DEMAND-1` is its kill. §32 supplies the per-domain tapes it reads (US WONDER county × month TSVs
  with HAC/AR(1) `n_eff`; StatCan `13-10-0768` per release batch, separately) at `2–8 wk` horizons against
  `BL-D0` and `BL-D-RW`, the power record of §32.5, and the descriptive CUSUM monitor over those tapes. While
  StatCan is silent the Canadian domain reads `Indeterminate` (`n_eff = 0`), never "no lift".
- **`BET-DATA-1` (M0–M2):** Monthly signed WONDER TSVs + StatCan batch pulls build a lawful vintage triangle.
  *Falsifier:* `>= 2` consecutive missed monthly TSV pulls or WONDER terms disallow archived snapshots.
- **`BET-DATA-2` (read at M3 by §13.8's `DECIDE-ATLAS-01`):** Public-domain road routing (`TIGER` US +
  `RNF/NRN` CA) approximates ODbL OSRM catchment shares within `<= 2 pp` median across 10 metros (`B2 BET-B2-5`).
  *Falsifier:* `> 2 pp` -> keep `AssetbaseOdbl` for catchments.
- **`KILL-DATA-1`:** Any forbidden cell escapes `GATE-DATA-01` or licence revocation -> quarantine artifact,
  tombstone digest, halt export (`exit 7`), fall back to T0-only / synthetic core until re-passed.
- **`KILL-DATA-2`:** `DECIDE-PUB-01` records blind fidelity `< 80%` -> demote parser to manual quarterly
  fixtures.

### 32.10 Open items

| ID | Owner · Due | Unresolved item | Fail-closed default |
|---|---|---|---|
| `OPEN-DATA-1` | Data · M0 Wk2 | WONDER 0–9 vs 1–9 & form ToS (E321) | Store [0, 9]; manual TSV only |
| `OPEN-DATA-2` | Data · M0 Wk2 | ViSER/Socrata or Delphi archive (E323) | Nat API + monthly cty TSVs |
| `OPEN-DATA-3` | Data · M0 Mo2 | THC Atlas 4.14 reuse terms (E353; X4 A-14) | T1 internal use; no export (260) |
| `OPEN-DATA-4` | Data · M2 | CA RNF/NRN [U] & CD deaths (ADJ-12) | US Lane T; downscale prov deaths |
| `OPEN-DATA-5` | Data · M2 | 35-state sweep, disp tables, FOIA (E379) | 6 states + NEI + TX; Unknown |
| `OPEN-DATA-6` | Data · M0 Mo2 | FL DFS URL retires 2027-01-26 (E349) | Pin new URL; manual checks |
| `OPEN-DATA-7` | Data · M0 Mo3 | USGS WaterServices ends Q1 2027 (E355) | Ban legacy; OGC API host only |
| `OPEN-DATA-8` | Data · M2 | US active-cemetery denominator (E376) | Unknown unless registry/VA backed |
| `OPEN-DATA-9` | Counsel · M0 Mo1 | NCHS/WONDER purpose clause vs FDC uses ([U]) | Sim/gym calibration only |

`OPEN-DATA-9`: the clause is commonly stated as health-statistical reporting and analysis only, with no attempt
to identify a person or establishment (PHS Act §308(d)); this wording is `[U]` (R6 says only "WONDER terms" and
"use terms"). Until counsel rules, no tenant-facing or Shadow output derives from `L-SUP` or `1.07`.

### 32.11 What it does not claim

- Does **NOT** claim node-level knowledge of remaining cemetery inventory, per-funeral-home case volumes,
  or per-entity trust balances nationally (`E373`–`E375`, `KILL-ATLAS-1`).
- Does **NOT** claim sim-to-real validation (`SRCC = OPEN` until operator pilots exist, `E394`).
- Does **NOT** claim a live weekly Canadian mortality forecast while StatCan `13-10-0768` is silent (`P5`).
- Does **NOT** grant commercial or third-party distribution rights while `OPEN-LIC-1b` (`asupersync` rider,
  `E115`) remains unresolved, nor legal/compliance verification of any publisher's terms or purpose clause.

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
`L-BAN`. `†` `1.22` StatCan `13-10-0768` runs as monthly-batch `Stale` lane (`ADJ P5`); `‡` `3.06` IL IDFPR
is `L-ODBL` (`T1-SA`, `ADJ-12`); `*` `4.14` THC Atlas is catalog `T1` ("no licence stated", `E353`), `L-CORE`
for internal use only: export, fixture and release refuse (`260`) until `OPEN-DATA-3`; `§` `4.15` FL FGDL strips
Find-a-Grave fields at ingest (`E353`); `¶` natural-person licensee rows (`3.06`, `3.08`, `3.09`) are held in
`L-INT` (`INV-DATA-7`); `‖` `1.07` is record-level decedent microdata, catalog `T1`, held in `L-INT` with only
aggregates crossing. `L-SUP` rows and `1.07` carry the NCHS/WONDER purpose clause (`OPEN-DATA-9`).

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
| 4.01 | USGS GNIS 2021 Cemetery archive | Point · frozen Aug-21 | CORE/T0 | V | SEED 154,369 sites; GNIS ID |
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
| `asupersync` + suite crates | MIT OpenAI/Anthropic Rider (E115) | Internal (`OPEN-LIC-1b`, 259); build `1a` |
| FDC itself (lifts L-01…L-04) | Derivative Work of FrankenSim (rider) | LICENSE carries the rider unmodified |
| `franken_mining`, `frankenscipy` | rider LICENSE; Cargo says "MIT" (`:58`; `:29`) | `cargo deny` clarify by digest |
| matdb `kitchen-v1` coil, doorway | per manifest; coil CC-BY-4.0 (E180) | attribution carried into twins, surfaces |
| matdb `seed-v1` packs read (§31.5) | per-manifest `redistribution` (E163) | only `permitted` packs leave the host |
| OSRM/Valhalla/GH/ORS | BSD-2 / MIT / Apache-2 / GPL-3 (E354) | Self-host OSRM/Valhalla; avoid GPL |
| `gprMax` (GPR oracle) | GPL-3.0 [U] | Out-of-process dev oracle; no link |
| Overture Maps (4.16) | Places CDLA-P/Apache/CC0; rest ODbL | Places->L-CORE; others->L-ODBL |

- **Suite rider (`FACT`, `E115`, `C040 [VERIFIED]`; `asupersync@v0.7.0:LICENSE`):** `asupersync` (`=0.7.0`
  main, `0.6.2` ingest/MCP) and suite crates (`franken_accounting`, `FrankenSim`, `fsqlite`, `fastmcp`,
  `frankenscipy`, `franken_mining`) carry `LicenseRef-MIT-OpenAI-Anthropic-Rider`. Restricted Parties include
  anyone acting for OpenAI or Anthropic, "including any … agent, … service provider" (`:18-22`), and hold no
  rights without the licensor's express prior written permission (`:24-27`); lines 34-39 define "use" to include
  executing, testing, analyzing and incorporation into an "evaluation harness"; a Derivative Work's distribution
  includes the rider unmodified (`:41-44`). Lifts L-01…L-04 make FDC such a work (§29.7, §30.7).
- **`OPEN-LIC-1a`** (Owner · M0 Wk1): a written permission record, or a ruling that none is needed, for builder
  agents, gym operators and lab runs (`registries/licence_permissions.toml`). Fail-closed default: agents draft
  but do not build, run or test rider-licensed code; `G-RIDER` (`521`) checks each run's declared operator class.
  **`OPEN-LIC-1b`** (Owner + counsel · M0 Mo3): release terms. Fail-closed default keeps
  `registries/distribution_targets.toml` empty and refuses external export (`FDCARE-REF-259`, exit `7`).
- **Routing outputs (`FACT`, `E354`, `C032 [VERIFIED]`):** BSD-2/MIT engine code does NOT remove ODbL 1.0
  obligations from cached travel-time matrices or isochrones computed over OpenStreetMap road graphs.
- **matdb data (`FACT`, `E180`, `E181`, `E163`):** the kitchen-v1 coil card is licensed
  `CC-BY-4.0-Literature-Derived-Parameters`, so its attribution travels in each `LicenceRef` of `CardPin` and
  `SurfaceHeader` (§31.8); a manifest not `permitted` for redistribution does not compile (`E163`).

### F.2 Public-data licence lanes and redistribution matrix

| Lane | Tier | Store | Join & rule | Export rule | Ref |
|---|---|---|---|---|---|
| `L-CORE` | T0/T1 | `AssetbaseCore` | Opaque SiteId; zero osm_id | Shippable if terms confirmed | 250,252,259,260 |
| `L-ODBL` | T1-SA | `AssetbaseOdbl` | Separate; join SiteId only | ODbL 1.0 if public | 253,254 |
| `L-SUP` | T1-SUP | `FMT-SUPP-CELL-1` | [0, 9] cells; no back-solve | Intervals; no raw <=9 | 255 |
| `L-INT` | T2 | Local cal dir | Cal only; FGDL stripped; 1.07; ¶ rows | Moments/coeffs only | 256,260 |
| `L-BAN` | T3 | Blocklist only | Hard-blocked; zero scrape | Never store/export | 257 |

**ODbL 1.0 Collective Database compliance rules (`E331`, `E354`, `C032 [VERIFIED]`, `ADJ-12`):**
1. `AssetbaseOdbl` (OSM polygons/POIs, OSM-derived OSRM matrices/isochrones, **IL IDFPR `3.06`**, Overture
   non-places themes) MUST live in a distinct artifact directory and schema (`FMT-ASSETBASE-ODBL-1`).
2. Joins to `AssetbaseCore` use opaque `SiteId`/`OriginId` keys exclusively; `osm_id` and ODbL coordinates
   MUST NEVER be written back into `AssetbaseCore` (`INV-DATA-2`, `FDCARE-REF-254`).
3. If `AssetbaseOdbl` is ever distributed outside internal bounds, the entire `AssetbaseOdbl` database MUST
   be released under ODbL 1.0 with full OSM/IDFPR attribution.

### F.3 Excluded T3 sources register

Every source below is compiled into `registries/excluded_sources.toml` and refused via `FDCARE-REF-257`
(exit `7`):

| R6 | Source | Exclusion ground (`FACT`, `E356`, `E363`, `E367`–`E368`) |
|---|---|---|
| 1.12 | IPUMS NHGIS | Licence forbids redistribution without written permission. |
| 4.12 | VAC CVWM / Last Post Fund | Restrictive VAC terms; manual benefits context only. |
| 4.13 | Commonwealth War Graves Comm (CWGC) | Non-commercial use restriction. |
| 5.08 | Regrid parcels | Commercial terms forbid redistribution and AI training. |
| 7.07 | SEDAR+ | Restrictive CSA terms prohibit automated scraping. |
| 9.05 | Find a Grave (Ancestry) | ToS prohibits bots; `robots.txt` blocks AI (`ai-train=no`). |
| 9.06 | BillionGraves | Restrictive ToS (`HTTP 403`); memorial-scrape prohibition. |
| 9.07 | FamilySearch | Personal-use-only terms; no bulk download or scraping. |
| 9.08 | NTIS Limited Access Death Master File | Statutory certification required under `15 CFR 1110`. |
| 9.12 | Association member directories | Copyrighted directories (NFDA/ICCFA/CANA/FSAC); spot only. |
| (9.09) | `pytrends`, other unofficial Trends clients | Unofficial UI clients [U]; archived; Google ToS (R6). |
| — | ASCE frost-depth maps (`R6 §11`) | Copyrighted standard; use NOAA GHCN-Daily (`5.06`) proxy. |

### F.4 Confidentiality lattice, privacy law, and PII stripping

**Confidentiality lattice (`DESIGN`, `INV-P10`):** `Public` (`L-CORE` non-restricted aggregates) `< Internal`
(`L-INT`, `L-SUP`, calibration stores, Sim sealer inputs) `< Tenant` (single-operator Shadow/Real operational
records, COI-walled per §27) `< Vault(PII)` (raw decedent/family/authorizer identities, strictly excluded
from shared fixtures, logs, `franken_accounting` outboxes, and LLM prompts). Information moves upward only
via sanitized de-identification or explicit `HumanAct` authorization; downward leakage refuses
(`FDCARE-REF-258` at ingest; §11/§27 refusal `212` on fixtures).

| Regime | Scope & anchor (FACT / OPEN) | Binding operational rule |
|---|---|---|
| HIPAA 45 CFR 164.512(g)(2) | PHI 50 yr post-death; homes non-cov (E260) | Inbound PHI stays in `Vault(PII)` |
| TCPA 47 CFR 64.1200(f)(9) | AI voice = artificial (E261, ADJ P10) | Written consent mktg/preneed; UNCL |
| Colorado SB 26-189 | Eff. 2027-01-01 high-risk AI (E262) | Human-ratified proposals only |
| PIPEDA / AB PIPA / QC L25 | Pierson's; QC grief unless refused (E263) | Enforce refusal flags in Vault |
| WA MHMDA/BIPA/GLBA/CCPA | Unaudited rules (E263, `OPEN-PRIV-1`) | No biometrics/resale; Real closed |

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
   salted hashes (`§9`, `ADJ-12`). Any natural-person PII match fails `GATE-DATA-01` and CI (`exit 7`).

```PART-REGISTERS
ADR-DATA-01 | Five licence/privacy lanes, opaque-ID Core/Odbl split; THC 4.14 internal-only L-CORE | §32.3
ADR-DATA-02 | Day-1 snapshotter, per-domain clocks; WONDER wedge counties, quarter fallback; terms drift | §32.3
ADR-DATA-03 | Phased national atlas, 857.6 M-pair M2+ routing budget, CA roads, and ignorance map | §32.3
ADR-DATA-04 | Issuer-neutral SEC EDGAR EX-99.1 mirror with fixed comparable_base_year | §32.3
ADR-DATA-05 | Access etiquette, pre-persistence PII stripping, entity resolution, and geo crosswalks | §32.3
INV-DATA-1 | Every artifact carries one LicenceLane; non-core lanes never enter L-CORE or fixtures | §32.6
INV-DATA-2 | AssetbaseOdbl joins AssetbaseCore via opaque SiteId/OriginId only; never osm_id | §32.6
INV-DATA-3 | WONDER counts <= 9 stored as [0, 9]; never exported, back-solved or rebuilt across releases | §32.6
INV-DATA-4 | Every mortality rate Claim carries an explicit pop_vintage matching its denominator | §32.6
INV-DATA-5 | Raw L-INT (T2) bytes never redistribute; only derived summary moments cross with prov | §32.6
INV-DATA-6 | Excluded T3 sources in registries/excluded_sources.toml hard-blocked at load/fetch | §32.6
INV-DATA-7 | PII and FGDL FaG fields stripped pre-disk; natural-person licensee rows only in L-INT | §32.6
INV-DATA-8 | No cross-base-year EDGAR splice, no cross-domain forecast pool, no Unknown imputation | §32.6
G-LANE | Enforces the class x sink matrix, licence_confirmed and purpose_restriction before export | §32.6
G-SUPP | Blocks export or margin back-solving of WONDER <= 9 counts or < 20 rate denominators | §32.6
G-PII-INGEST | Pre-persistence scrubber stripping VA/parcel/DCA PII and FGDL Find-a-Grave fields | §32.6
G-BASE-SPLICE | Rejects joining comparable issuer KPIs across distinct comparable_base_year values | §32.6
G-IGNORANCE | Refuses an ingest write of an imputed number into a non-known attribute (262; render is 700) | §32.6
G-TERMS-DRIFT | Holds a pull whose terms_sha256 changed until a human re-reads and re-admits (260) | §32.6
FDCARE-REF-250 | SourceUnregisteredOrMissing (exit 3): unknown R6 source ID or missing snapshot | §32.7
FDCARE-REF-251 | VintageManifestCorrupt (exit 8): SHA-256 content or terms digest mismatch | §32.7
FDCARE-REF-252 | PopVintageMissing (exit 3): mortality rate Claim omits pop_vintage | §32.7
FDCARE-REF-253 | OdblCrossLayerTaint (exit 7): L-ODBL bytes targeted at L-CORE or fixtures | §32.7
FDCARE-REF-254 | OdblJoinKeyViolation (exit 7): osm_id in AssetbaseCore or non-opaque join | §32.7
FDCARE-REF-255 | WonderSuppressionViolation (exit 7): raw/back-solved WONDER <= 9 or < 20 rate | §32.7
FDCARE-REF-256 | InternalT2ExportBlocked (exit 7): raw L-INT bytes targeted at L-CORE or export | §32.7
FDCARE-REF-257 | ExcludedT3SourceBlocked (exit 7): fetch/ref hits excluded_sources.toml | §32.7
FDCARE-REF-258 | PiiDetectedAtIngest (exit 7): unstripped PII or FGDL FaG column at persistence | §32.7
FDCARE-REF-259 | DistributionRiderBlocked (exit 7): external export blocked by OPEN-LIC-1b | §32.7
FDCARE-REF-260 | UnlicensedSourceQuarantined (exit 7): unconfirmed or changed terms reach export | §32.7
FDCARE-REF-261 | ComparableBaseSpliceBlocked (exit 3): EDGAR series spliced across base years | §32.7
FDCARE-REF-262 | UnobservedAttributeImputed (exit 3): ingest write of an imputed number; render stage is 700 | §32.7
ALIAS FDCARE-REF-702 → FDCARE-REF-254 | §13's NonOpaqueJoinKey is §32's OdblJoinKeyViolation (exit 7) | §32.7
ALIAS FDCARE-REF-263 → FDCARE-REF-234 | Stale source is §10's SourceStale; reads exit 4 Stale | §32.7
ALIAS FDCARE-REF-264 → FDCARE-REF-221 | Late or unproven registration is §10's | §32.7
FMT-CROSS-1 | Ingest → main crossing: canonical JSONL or RFC 4180 CSV under a BLAKE3 manifest | §32.4
FMT-VINTAGE-1 | SourceManifest JSONL (FMT-CROSS-1) written by fdcare-ingest::snapshot | §32.4
FMT-ASSETBASE-CORE-1 | L-CORE national tabular asset skeleton and ignorance map, FMT-CROSS-1 CSV | §32.4
FMT-ASSETBASE-ODBL-1 | Separate L-ODBL geometry and catchment store joined by SiteId/OriginId | §32.4
FMT-SUPP-CELL-1 | L-SUP suppression-aware mortality table storing [0, 9] intervals | §32.4
FMT-ISSUER-MIRROR-1 | L-CORE SEC EDGAR EX-99.1 issuer table format with base year and KAT witness | §32.4
ALIAS FMT-DEMAND-1 → FMT-FCST-1 | Forecast registration is §10.6's ForecastRecord | §32.4
ALIAS FMT-DEMAND-2 → FMT-VINTAGE-1 | Provisional demand vintage is this section's SourceManifest | §32.4
NOTE | CountCell is §9.4's (fdcare-core::count, linked by both closures); ingest writes it, main reads it | §32.4
NOTE | SourceManifest absorbs FMT-SNAP-1 (adds `fetched`); dates CivilDate, digests Sha256/Digest32 | §32.4
GATE-DATA-01 | M0 224-cell class x sink x enc x path firewall: 0 escapes, 0 false refusals | §32.9
NOTE | GATE-TAPE-01 is §10.8's one record; §32 supplies clause (a)'s week-1 manifest and clause (f) | §32.9
GATE-PUB-01 | M0 8/8 KAT-DC-19 exact, 9M-2026 identity, KAT-DC-33, >= 95% of 9M cells; §25.8 rounding rule | §32.9
DECIDE-PUB-01 | Blind Q4-2026 EX-99.1 extraction run when the filing lands; arms KILL-DATA-2 | §32.9
GATE-TWIN-01 | M2 run 1 of the >= 57/60 audit (run 2 is GATE-ATLAS-01); joint pass probability | §32.9
NOTE | DECIDE-DEMAND-01 is §14.8's one record; §32 supplies per-domain tapes, n_eff and power | §32.9
BET-DATA-1 | Monthly WONDER TSVs + StatCan batch pulls build a lawful leak-free vintage triangle | §32.9
BET-DATA-2 | Public-domain routing matches ODbL OSRM shares within <= 2 pp; read by DECIDE-ATLAS-01 | §32.9
KILL-DATA-1 | Firewall leak or licence revocation quarantines artifact; T0/synthetic core fallback | §32.9
KILL-DATA-2 | DECIDE-PUB-01 fidelity < 80% demotes the mirror to manual quarterly transcription | §32.9
ALIAS KILL-DATA-3 → KILL-DEMAND-1 | §32's copy of the demand kill; trigger is §14.8's | §32.9
KAT-DC-19 | SCI FY2025 roll-forward, exact footing; $14,559K and $17,106K conflicted | §32.3
KAT-DC-33 | EDGAR comparable-location base-year non-splice invariant check | §32.3
NOTE | KAT-DC-20 keeps R4's meaning (mirror-policy identities); §32.3's non-splice check is KAT-DC-33 | §32.3
OPEN-DATA-1 | WONDER 0-9 vs 1-9 suppression edge and scripted form terms ([0, 9], manual TSV) | §32.10
OPEN-DATA-2 | Sub-national ViSER/Socrata or Delphi archive (default: monthly county TSVs) | §32.10
OPEN-DATA-3 | THC Atlas 4.14 reuse terms (default: T1 internal use, no export); absorbs OPEN-ATLAS-6 | §32.10
OPEN-DATA-4 | Canadian road graph RNF/NRN [U] and CD mortality (US-only Lane T); absorbs OPEN-ATLAS-3 | §32.10
OPEN-DATA-5 | 35-state board sweep, disposition tables, records requests; absorbs OPEN-ATLAS-9 | §32.10
OPEN-DATA-6 | Florida DFS lookup URL retirement on 2027-01-26 (pin replacement, manual only) | §32.10
OPEN-DATA-7 | USGS legacy WaterServices Q1 2027 decommission (default: OGC API host only) | §32.10
OPEN-DATA-8 | US active-cemetery denominator (default: Unknown unless evidenced); absorbs OPEN-ATLAS-5 | §32.10
OPEN-DATA-9 | NCHS/WONDER purpose clause vs FDC uses (default: Sim/gym calibration only) | §32.10
OPEN-LIC-1a | Build-time permission record for agents, gym operators, lab runs (M0 week 1) | App F.1
OPEN-LIC-1b | Release terms for the gym, binaries and receipts (M0 month 3; internal-only) | App F.1
ALIAS OPEN-LIC-1 → OPEN-LIC-1a, OPEN-LIC-1b | Rider question split: build-time use and release | App F.1
OPEN-PRIV-1 | Privacy audit: WA MHMDA, IL BIPA, GLBA, NAIC, CCPA, CO SB 26-189 preneed scope | App F.4
```
