# CONTRACT — `fdcare-ingest`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Isolated public-data ingestion closure responsible for immutable Day-1 vintage snapshots
  (`FMT-VINTAGE-1` / `FMT-CROSS-1`), source mirrors, licence-lane separation (`AssetbaseCore` T0/T1 vs
  `AssetbaseOdbl` T1-SA joined only by opaque id), quarantine (`G-TERMS-DRIFT`), EDGAR public-company parsing, and M2
  routing (plan §29.4, §32).
- **Layer:** `INGEST` (satellite closure; plan §29.4, §30.5–§30.6). Links only S0 `fdcare-core` via in-repo path;
  never unified into the main workspace graph. `#![forbid(unsafe_code)]`.
- **Closure:** `ingest` (separate Cargo workspace under `closures/ingest/`, listed in root `[workspace] exclude` with
  its own `Cargo.lock` and `rust-toolchain.toml`).
- **Unlock:** `M0` (BD-002 empty bin shell; BD-009 adds `fdcare-ingest::snapshot`, `fdcare-ingest::vintage`, live/fixture
  snapshot CLI, and `FD-FSQL-00` read-only `fsqlite =0.5.1`; operator aggregate capture (`snapshot` subcommand,
  `fdcare-ingest::snapshot::aggregate`) adds no rider crate; BD-037 adds `fdcare-ingest::faults` and the
  `check-fault tape` probe, the ingest stage of `GATE-TAPE-01 (f)`).

## Owns and Does Not Own

- **Owns:** `snapshot` (aliased as `vintage`), `faults` (BD-037 planted-fault ingest stage), plus downstream M0/M2 modules `mirror`, `sources`, `lanes`, `quarantine`,
  `assetbase_core`, `assetbase_odbl`, `edgar`, `routing` (M2) (spine §S9).
- **Does not own:** Main-closure runtime (`fdcare-runtime`), domain kernels (`fdcare-claim`, `fdcare-law`,
  `fdcare-world`, `fdcare-gym`), ledger authority cells (`fdcare-ledger`), or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Shared native interpretation (BD-038/BD-045):** `wonder` preserves its existing
  public parser/type paths by reexporting `fdcare_core::rights::native_wonder`.
  The CLI and bounded file reads remain in this closure; main uses the same pure
  parser through S0. The `delimited` compatibility module similarly reexports the
  shared record reader for WONDER and StatCan. Native capture manifests, the five
  original input roles, normalization and revision semantics are unchanged. The
  parser's ten tests and the delimiter's three tests move with their implementation.
  This source change requires the normal ingest closure rebuild and admission
  checks; it does not update or attest a producer receipt.
- **Atlas writers (`assetbase_core`, `assetbase_odbl`, BD-043):** `CoreArtifact` and
  `OdblArtifact` produce the shared S0 `FMT-ASSETBASE-CORE-1` / `FMT-ASSETBASE-ODBL-1`
  crossings from `fdcare_core::rights::assetbase`: core CSV, separate ODbL JSONL, and
  the shared codec's exact manifests carrying `CrossingContract` fields. The proposed
  version-1 codec has no legacy dialect. Artifact identity is the manifest digest;
  the independently authenticated content and catalog digests remain distinct.
  `AtlasWriterContext` requires an independent source catalog/access mapping, the admitted
  snapshot store, exact source manifests and a supplied producer closure receipt. Its
  `verified_catalog` derives `AssetbaseCatalog` records and lineage from actual snapshots;
  callers cannot choose a separate rights/access label. Build checks catalog tier, access,
  complete rights, vintage and stored manifest/CAS bytes before publication. Core source
  bytes also pass the OSM lint. Output lives in separate `core/` and `odbl/`
  content-addressed stores; files are created without overwrite, synced and checked on reuse.
  Publication reuses the snapshotter's staged-and-synced hard-link publisher: incomplete
  staging never occupies a final digest path, so the same artifact remains retryable.
  The payload and the `FMT-LINEAGE-1` node the contract names (`<lane>/lineage/<node digest>.bin`) are
  durable before the manifest is published. `ArtifactReceipt` returns the
  artifact/content digests and their paths; each artifact exposes the exact verified catalog
  required by the main reader. `mint_site_id`, `mint_origin_id` and `mint_site_ids` reuse the
  shared catalog-gated identity mapping, reject personal/OSM identifier patterns and detect
  duplicate/colliding SiteIds within a batch. Static `AtlasWriterError` diagnostics preserve
  registered refusal codes without echoing source rows or keys.
- **Atlas commands (`assetbase_cli`, BD-043):** `fdcare-ingest assetbase` writes a core and
  `fdcare-ingest assetbase-odbl` writes the OpenStreetMap layer that joins it. Rows arrive in the
  shared codec with claims main has already committed (`rights::assetbase::read_core_rows`,
  `read_odbl_rows`); `--manifests` takes the same lines main reads through `FDCARE_ATLAS_SOURCES`,
  and `--access` states each source's access independently of its capture (265 when they differ).
  `--rows` may be repeated, up to 16 files; together they are one vintage, in any order, and sites
  past one artifact's bounds are published as parts with a list of them, each part before the list.
  Each file has at least one site and stays within those bounds itself (100,000 sites).
  The producer is this build's closure digest, never an argument. One JSON line names the artifact,
  content, catalog and producer digests, the number of parts (1 for one artifact) and both paths
  relative to `--out`. Every check comes before the first write, so a refusal publishes no manifest,
  except that a write that fails (235) can leave parts behind, each a sound core of its own sites;
  the same command completes them. 235 a listed snapshot the store does not hold as given, a changed core or an unsafe
  `--out`; 250 an absent input file or a source nobody listed; 251 malformed rows or manifests; 252 a
  wrong vintage; 253/254 OpenStreetMap data in the core, or in its source list, or an unknown join;
  514 a core from another build; 701 one site twice. Main accepts the result only while
  `registries/airlocks.toml` admits this closure digest. `tests/assetbase_process.rs` runs the
  executable on synthetic captures only.
- **Implemented Day-1 snapshotter (`fdcare_ingest::snapshot`, `fdcare_ingest::vintage`, BD-009):**
  - `SourceManifest` (`FMT-VINTAGE-1`, `schema = "fdcare.vintage/2"`, strict canonical JSONL with sorted keys,
    publisher `content_sha256` / `terms_sha256` via pure-Rust FIPS 180-4 `sha256_bytes`, CAS `cas_blake3` via S0
    `Digest32::blake3`, composite `SourceRights`, mandatory WONDER `SourceEditionId`, mandatory mortality `pop_vintage`,
    `AccessState`, `AcquisitionId`, `FreshnessState`, and explicit `CaptureStatus::{Captured, OperatorProvided, Fixture, Missing}`).
  - `CrossingManifest` (`FMT-CROSS-1`, `schema = "fdcare.crossing/1"`, line-0 `CrossingContract` header + `rows_blake3`
    + `FMT-VINTAGE-1` rows, N-1 reader compatibility for `fdcare.crossing/0` & `fdcare.vintage/0`).
    Generation, sealed parsing and public in-memory verification share the S0 derivation of joined
    rights and snapshot lineage; changing either header digest independently of its rows refuses `251`.
    Current-format manifest references must equal the exact canonical row identities. Explicit legacy
    parsing retains original header references and a private snapshot of decoded row identities, so
    N-1 replay does not invent migrated references and later in-memory mutation is detected. The strict
    artifact wrapper repeats the S0 bindings even when selecting an older independently pinned binary.
    Verification status remains a producer assertion; these checks create no independent attestation
    and introduce no format version or golden-byte change.
  - `SnapshotStore` (immutable BLAKE3 CAS under `cas/blake3/<hh>/<64-hex>`, immutable `manifests/`, append-only history,
    `quarantine/`, `verify_crossing`, `observe_missed_pull` with zero silent backfill).
    Native admission validates the existing canonical, LF-terminated JSONL history and its retained manifest
    bytes before publishing a new payload. History is bounded to 4,096 records and 8 MiB; each manifest is bounded
    to 16 KiB. Malformed, duplicate, inconsistent, unreadable or symlinked history and mismatched retained
    manifests refuse `251` without replacing committed history. A new backdated pull refuses `221` against
    the last matching source and tape lane, including when another lane intervenes. Admission publishes synced
    immutable payload and manifest files first, then atomically replaces history with the exact retained bytes
    plus the new canonical row and syncs the parent directory. Exact objects left by an interrupted admission
    can be reused; partial or conflicting final objects refuse. A completed duplicate capture remains a refusal.
    Archived `FMT-VINTAGE-1` v1 bytes and digests remain unchanged; no format or verb is added.
  - `SnapshotAdmissionGuard` is a non-cloneable RAII guard from `SnapshotStore::lock_admission`; it binds the
    live store instance and holds the common admission lock through history/terms checks and publication.
    `LaneGate::admit_with_guard` and guard-owned `admit_snapshot` retain all existing guards without recursive
    locking. Ordinary admission and test-only guard mutations acquire the same store lock internally.
  - `SourceCatalog` (`registries/sources.toml` loader refusing `250` unknown / `257` T3-excluded), `SnapshotReadOutcome`
    (`Fresh` exit `0` / `Stale` exit `4`), `SnapshotRefusal`, `ReadonlySqliteSummary`, `inspect_readonly_sqlite_index`
    (`FD-FSQL-00`, `SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only = ON`), `run_live_week1_capture`,
    `run_fixture_snapshot_set`, `run_fault_probe`.
- **Lane admission gate (`fdcare_ingest::lanes`, BD-036):** `LaneAdmission` (manifest, raw bytes, App. F.4
  sensitivity, `Shape`; `label()` builds the S0 `LaneLabel`), `LaneGate` (store, `SourceCatalog`, optional excluded
  source list, `DistributionPolicy`, pop-vintage requirement) with `admit` -> `LaneAdmitted` (manifest digest +
  `StoragePlacement`), `check_ingest_flow` (S0 flow guards on the `ingest` path), and `firewall_to_snapshot`
  (maps an S0 `FirewallRefusal` onto `SnapshotRefusal` with the registry's id, name, exit and fix text). `admit`
  runs, in order: `257` (excluded list, catalog, `storage_lane`), `258` (`detect_personal_data` over raw bytes and
  manifest text), `265` (`guard_265_lane_disagreement`), `260` (unconfirmed terms, then `guard_260_terms_drift`
  against the latest admitted manifest, writing a hold record), and only then `SnapshotStore::admit_snapshot`.
  `SnapshotStore::terms_drift_hold_path` names the quarantine hold file. Decisions are traced with ids and
  digests only.
- **Guard surface used by `GATE-TAPE-01 (f)` (BD-037, in `snapshot`):** `IngestGuard` (`SourcePresent` `250`,
  `ManifestIntact` `251`, `Vintaged` `252`, `FreshForGate` `234`, in that order), `SourceCatalog::lookup_registered`
  (`250` only; `require_admitted` adds `257`), `CrossingManifest::require_source` (`250`), `UnsealedCrossing`
  (`parse` then `verify_seal`; `CrossingManifest::from_jsonl_with_compat` is exactly the two in sequence),
  `SnapshotStore::read_cas_blob` (`251`), `guard_content_digest` (`251`), `guard_data_vintage` and
  `guard_pop_vintage` (`252`), and `read_threshold_days` (the `read` verb's default threshold). These are
  extractions of checks `validate_manifest_semantics`, `admit_snapshot`, `verify_crossing` and `read` already ran;
  their order and refusals are unchanged.
- **Planted faults (`fdcare_ingest::faults`, BD-037):** `IngestFault` (eight ids `<kind>/<variant>`: `missing/`
  `unregistered-source`, `missing/absent-gate-row`, `corrupt/blob-tampered`, `corrupt/truncated-manifest`,
  `unvintaged/no-data-vintage`, `unvintaged/no-pop-vintage`, `stale-unflagged/current-past-threshold`,
  `stale-unflagged/pending-past-threshold`), `run_tape_stage` returning `TapeStageOutcome::{Passed(TapePassReport),
  Refused(TapeRefusalReport)}` or `TapeSetupError`, `StagePhase`, `Footprint`, `GateRow`, `MonitorRead`. The stage
  builds the clean Day-1 fixture set under `<scratch>/staging/`, plants the faults with idempotent injectors, runs
  the four guards over the staged crossing (gate sources `1.02` and `2.04`, as-of 2026-11-30), prechecks every row,
  and only then admits the rows into `<scratch>/gate/` and writes `gate/tape_gate_manifest.jsonl`. Flagged-`Stale`
  committed rows (`1.22`) are read as plain monitoring reads (exit `4`). Report JSON lines carry no absolute paths
  or timings. The four `backdated/*` and `cross-domain-pooled/*` faults belong to `fdcare-ledger::tape_faults`.
- **Unified source manifest (`fdcare_core::rights::source_manifest`, fdc-4p59):** native snapshot and operator
  aggregate captures write the same `FMT-VINTAGE-1` version 2 schema. The aggregate profile carries frozen
  adapter, endpoint, release-availability bound, terms BLAKE3 and age policy in `resolver`; ordinary source
  captures carry null and never invent scoring eligibility. Operator file capture records `OperatorProvided`,
  not an HTTP success. V2 identities hash exact JSONL bytes including LF. Archived BD-009 capture v1 and flat
  aggregate v1 readers preserve their distinct original bytes and identities for replay; no archive is rewritten.
  Full rights/access/freshness types are shared S0 definitions. The registry and golden validator use this
  actual decoder, including native, aggregate and historical vectors. Unknown/duplicate fields, lost metadata,
  alternate encodings, mismatched length and altered rights refuse before any outcome is accepted.
- **Implemented adapter:** `aggregate-measurements-v1`, a bounded unquoted RFC4180 CSV subset. It accepts
  operator-prepared aggregate exports for the two WONDER provisional lanes, WONDER final, StatCan 13-10-0768,
  BLS SEGD02 and SCI/Carriage issuer KPI. It does not fetch or parse native provider documents. TX T2 inputs
  refuse 265 until a licensed adapter can preserve their obligations; ODbL and other sources are not admitted.
- **Native StatCan reader (`statcan`, BD-039):** `StatCanMetadata` decodes the bounded WDS SUCCESS envelope,
  verifies table 13-10-0768 and weekly reference frequency, and interprets Eastern release times with the pinned
  timezone database. The existing `snapshot-live` path uses this structured metadata: freshness comes from
  `cubeEndDate`, not download time or release time. Native vintage keys retain the cube end and exact release
  instant. Native manifest reads recompute that clock without rewriting the stored manifest and cannot override
  its 45-day policy with a read flag. Historical non-native vintage keys retain their established semantics.
  `StatCanBatch` reads the English full-table CSV with bounded quoting/BOM/CRLF support, preserves P/T, age,
  sex, reference week, vector and source symbols, and exposes observed integral `CountCell`s separately from
  confidentiality, missingness, unreliable and rounded-zero states. Missing weeks stay absent. `compare_since`
  examines the union of vector/week keys and retains complete typed endpoints for published, disappeared and
  revised observations, including changes only to quality, provisional/revised symbols or termination. Unchanged
  rows contribute to explicit comparison counts. A vector's support must agree across releases even when its
  reference weeks do not overlap. `revisions_since` remains the observed-count-only projection, with signed
  differences across the full `u64` range; both original batches remain untouched.
  `statcan-read --metadata WDS.json --data 13100768.csv --as-of YYYY-MM-DD [--gate-eligible]` validates the whole
  input before emitting sorted internal JSONL. Day 45 is current; later dates produce `Stale` with read exit 4,
  while gate-eligible use refuses 234/exit 6 before any rows. Changed cube identity refuses 250; it cannot mutate
  this lane. This read-only command creates no capture, witness, forecast registration or scoreable epoch.
  Native CSV observations are not automatically converted into the distinct `aggregate-measurements-v1` format.
- **Durable native StatCan captures (`statcan_capture`, BD-039):** `statcan-snapshot --root DIR --sources
  REGISTRY --metadata WDS.json --data TABLE.csv --terms TERMS.txt --pop-vintage VINTAGE --terms-confirmed
  --pii-stripped` validates the entire native batch before admitting an immutable `FMT-VINTAGE-1` V2 manifest.
  Source `1.22` must be registered, admitted and T1. The capture clock comes from the running process; a future
  publisher release refuses. The manifest carries `OperatorProvided`, `resolver = null`, the native cube-end and
  release vintage, the source-clock freshness and an attribution obligation. The required population vintage is an
  explicit operator declaration retained to satisfy the shared mortality-manifest guard; this adapter emits counts
  and makes no population or rate claim. Missing terms confirmation refuses `260`; missing PII declaration refuses
  `258`. Personal or credential data in the supplied source/metadata/terms refuse before publication.
  Its existing `FMT-LINEAGE-1` node binds the exact CSV (`ValueSource`), WDS metadata (`Selection`), terms
  (`Selection`) and source registry (`Selection`), in that order, with transform BLAKE3 of
  `fdcare:statcan-native-capture:v1\0` and `NotDerived` ODbL class. All four inputs and the node remain in CAS.
  This is a profile of existing formats, with no new persisted schema or alteration to the WONDER capture profile.
  The store-wide `SnapshotAdmissionGuard` spans complete-source-history validation, CAS publication and admission.
  Every retained native capture is reopened and authenticated before a new append or selected read. Corrupt or
  symlinked inputs, source identity changes, duplicate vintages and terms drift refuse before new payload bytes are
  published. Unrelated administrative registry edits do not invalidate earlier captures. History is bounded to
  4,096 records / 8 MiB, with a 512 MiB replay budget; CSV, metadata, terms and registry bounds are respectively
  64, 1, 1 and 2 MiB. Each append reserves its own future replay cost before admission.
  `statcan-replay --root DIR --sources REGISTRY --manifest DIGEST --as-of YYYY-MM-DD [--gate-eligible]`
  reopens retained inputs without accepting replacement interpretation files. An as-of date before the actual
  capture date refuses `234`. Cube coverage remains current through day 45 and stale thereafter (read exit 4);
  gate-eligible stale use refuses `234`/exit 6 without partial observation output. Reads do not rewrite manifest
  freshness. `statcan-revisions --root DIR --sources REGISTRY --from DIGEST --to DIGEST` requires increasing
  capture and source-release clocks and unchanged series support. Its deterministic JSONL reports every source
  change with complete before/after observations and explicit published/disappeared/revised kinds. The header
  includes compared/unchanged/emitted counts, both manifest identities, capture/release/coverage clocks, original
  source and metadata digests, lineage, normalized interpretation, terms and declared population vintage. These
  fields derive exclusively from authenticated retained inputs. Existing numeric `before`, `after` and signed
  string `delta` fields remain available; valueless endpoints and non-observed comparisons use `null`. A changed
  quality/symbol/termination flag on an otherwise equal observed count has delta `"0"`; new or disappeared counts,
  confidentiality, missingness, unreliability and rounded zero never become arithmetic inputs. The existing
  `statcan_revisions` library API retains its observed-count-only behavior, while `statcan_revision_report`
  exposes the complete comparison and both authenticated captures. Captures, replays and
  comparisons create no witnesses, forecast registrations, forecast resolutions or scoreable epochs; live batch
  and GATE-TAPE-01 completion claims remain separate.
- **Other crossings:** EDGAR document extraction, Parquet/GeoParquet, routing and full lineage
  crossings remain unimplemented. They are not accepted by the aggregate adapter.
- **Determinism class:** `Exact` canonical JSONL byte encoding and BLAKE3 crossing digests; external publisher bytes
  recorded with FIPS 180-4 SHA-256.

## Invariants and Guards

- **BD-043 atlas boundary:** Source provenance must match actual admitted snapshot bytes,
  not caller-chosen rights or access. Core sources require catalog tier T0/T1; geometry sources
  retain T1-SA and ODbL lineage. The ODbL artifact pins the exact core digest and only existing
  opaque SiteIds can join. Neither writer resolves claims, invents measurements or merges sites.
- **Native WONDER reader (`wonder`, BD-038):** `wonder-read --config <metadata.toml> --data <export.tsv>
  --counties <pinned-fips.txt> --terms <terms.txt>` reads bounded operator exports without scraping or writing
  source stores. `WonderMetadata::from_toml` requires basis, edition, data/population vintages and independent
  SHA-256 terms/county pins; `parse_export` checks the whole file before returning a `WonderBatch`. The shared
  delimited reader supports quoted cells, BOM and CRLF. Rows sort by county/month; duplicate or ragged rows,
  unknown county/month codes and metadata conflicts refuse `251`. Normalized BLAKE3 identity is independent
  of row order; raw source and publisher-note digests remain separate. The core contract lists what the shared
  reader takes from the provisional database's own layout: basis-named place columns, states, `Total` lines,
  confidence limits and the date the file states for itself.
- **WONDER source semantics:** residence and occurrence remain separate lanes (`101`). Released zero,
  suppressed mortality `[0,9]`, ordinary missingness and not-applicable values remain distinct. Withheld
  population denominators have no invented numeric interval. Rates retain suppression/unreliability flags
  or exact fixed-point millionths per 100,000; numeric rates cannot reveal suppressed/missing deaths (`255`).
  PII refuses `258` before any row reaches stdout. Terms drift refuses `260`; missing vintages refuse `252`.
  `WonderBatch::revisions_from` yields signed changes only for two exact observations, and requires increasing
  vintages, unchanged basis/edition/county/terms, and matching nonempty publisher query context. Protected and
  missing observations are never subtracted. Unknown or ambiguous query context prevents revision comparison.
- **WONDER reader scope:** output declares `metadata_basis = "operator-declared"` and `witnessed = false`.
  A read does not create a source capture, cross-closure manifest, forecast registration or witness, and cannot
  satisfy `GATE-TAPE-01 (b)`. The three real monthly witnessed batches and the native-to-tape importer remain
  separate requirements. Synthetic parser and executable fixtures do not count as live batches.

- **INV-SUB-1:** Artifacts cross from `ingest` to `main` strictly as content-addressed `FMT-CROSS-1` CAS objects whose
  BLAKE3 digests main re-derives on open; `fdcare-core` is the sole main crate linked.
- **INV-CX-4:** `fsqlite`'s transitive `asupersync 0.6.2` `Cx` is confined inside `closures/ingest` and never named
  in FDC source.
- **INV-TAPE-1 / Immutability:** Every pull carries `pull_date_utc`, `fetched`, `data_vintage`, `pop_vintage`,
  `content_sha256`, `terms_sha256`, and `cas_blake3`; manifests are never overwritten (`251`), and backdated pulls
  refuse (`221`).
- **G-TERMS-DRIFT (`260`):** Any pull whose `terms_sha256` differs from the last admitted manifest for that `source_id`
  is held in quarantine (`260`) without modifying earlier vintages. Through `LaneGate::admit` the hold record is
  written to `quarantine/<source>-<manifest digest>.terms-drift.jsonl` and nothing reaches the CAS store.
- **INV-DATA-1 / INV-DATA-4 / INV-DATA-6 / INV-DATA-8 / INV-DATA-11:** Stored lane agrees with `rights.derived_lane`
  (`265`); admission also holds the lane to the source's tier in `registries/sources.toml`, so that only T0 and T1 enter
  the public core and only T1-SA the ODbL lane (`265`); mortality claims require `pop_vintage` (`252`); T3 excluded sources hard-block (`257`); cross-domain pooling
  refuses (`226`); WONDER sources require `SourceEditionId` (`271`). `LaneGate::admit` additionally compares the
  manifest's stored lane with S0 `storage_lane` computed from the label (`265`) and refuses excluded sources before
  any byte is stored (`257`).
- **INV-DATA-7 / INV-P10 (`G-PII-INGEST`):** Direct identifiers, SSNs, street addresses, personal emails, and
  Find-a-Grave/parcel-owner columns are rejected before disk persistence (`258` ingest / `212` fixture).
  `LaneGate::admit` runs S0 `detect_personal_data` (also personal name/address/contact columns and day-precision
  birth/death dates) on the raw bytes and manifest text before the store is touched; a `258` leaves the store's
  file listing unchanged.
- **Staleness without backfill:** Missed operator pulls degrade to `FreshnessState::Stale { silent_days }` (exit `4` on
  plain read; `234` exit `6` on gate-eligible read or stale-unflagged manifest), never silent backfill.
- **GATE-TAPE-01 (f) ingest stage (BD-037):** guards run guard-major in the order `250 -> 251 -> 252 -> 234`, the
  first failing guard's refusal is returned, and a refusal leaves `<scratch>/gate/` absent (no manifest file, no CAS
  blob); the `Footprint` in every report is measured from disk. A staged crossing that does not parse refuses `251`
  regardless of guards. Disabling a guard is possible only through `IngestGuards`, whose disabling constructor and
  state exist under `cfg(test)` only; in every other build the type is zero-sized and `enforces` is the constant
  `true`. The probe builds its own fixture in a fresh scratch directory and never touches an operator store.
- **ADJ-12 / ODR-07:** ODbL (`T1-SA`) and core (`T0/T1`) records stay separated; external distribution stays closed
  (`FDCARE-REF-259`).

## Native WONDER capture and authenticated revisions (BD-038)

The native reader remains read-only. The separate capture path retains the original export and all inputs
needed to interpret it later, using the existing source-manifest, lineage and CAS codecs:

```sh
fdcare-ingest wonder-snapshot \
  --root /absolute/path/to/mortality-store \
  --sources registries/sources.toml \
  --config metadata.toml \
  --data export.tsv \
  --counties pinned-fips.txt \
  --terms terms.txt \
  --terms-confirmed \
  --pii-stripped

fdcare-ingest wonder-revisions \
  --root /absolute/path/to/mortality-store \
  --sources registries/sources.toml \
  --from EARLIER_MANIFEST_BLAKE3 \
  --to LATER_MANIFEST_BLAKE3
```

`wonder-snapshot` uses the unchanged six-string `WonderMetadata` TOML schema: `basis`, `edition`,
`data_vintage`, `pop_vintage`, `terms_sha256` and `county_catalog_sha256`. Both declaration flags
are explicit operator declarations; absent terms confirmation refuses `260` and absent PII-stripping declaration
refuses `258`. The parser validates every row before any observation is persisted. Personal or credential data in
the export, metadata, county support or terms refuse before CAS publication. Source `1.02` must still be
registered and admitted as T1. Captures use the actual process clock, with no caller-provided capture timestamp;
future declared data vintages refuse `221`. A duplicate source/lane/pull-date/data-vintage refuses `251`.

Each capture stores the exact TSV in the shared `SnapshotStore` and writes its canonical `FMT-VINTAGE-1` V2
manifest with `OperatorProvided` provenance, `resolver = null`, its explicit edition and population vintage,
and the existing NCHS-9 suppressed-source rights. Admission runs the shared manifest and licence-lane guards.
The manifest's `rights.lineage` addresses an existing canonical `FMT-LINEAGE-1` node with this exact input order:

| Position | Retained bytes | Existing input role |
|---|---|---|
| 1 | Original native TSV export | `ValueSource` |
| 2 | Original metadata TOML | `Selection` |
| 3 | Original pinned county catalog | `Selection` |
| 4 | Original confirmed terms | `Selection` |
| 5 | Original source registry | `Selection` |

Each input is addressed by its BLAKE3 digest; the node's transform is BLAKE3 of
`fdcare:wonder-native-capture:v1\0` and its ODbL class is `NotDerived`. The node and all five exact byte
sequences are retained in CAS. This is an adapter profile of existing formats, with no second vintage or
suppression-cell format. Changed unrelated registry rows do not invalidate a capture; the retained source ID,
name, publisher, acquisition method, tier and disposition must match that source's currently admitted row.

`read_wonder_capture` and `wonder-revisions` reopen the original retained inputs. They accept no replacement
metadata, terms or county files. Before reading selected captures or appending another one, the adapter validates
the bounded canonical history and reopens every native mortality capture for the source, including older entries.
It checks the stored manifest against the history, authenticates each CAS object, re-parses the native export,
and reconstructs the manifest, rights and interpretation binding. Corrupt, missing or symlinked retained inputs
refuse `251` without publishing a new source payload or partial revision output. Terms drift is checked across the
complete source history, not only its newest entry, and refuses `260` before new CAS bytes are published.
Native capture and replay retain a store-wide `SnapshotAdmissionGuard` across history validation, CAS
publication and final admission. The non-cloneable guard owns `snapshot-admission.lock` and is tied to its exact
live `SnapshotStore` instance. A private `PhantomData<Cell<()>>` makes it non-`Sync`: it may transfer to one
writer thread, but a shared guard cannot authorize concurrent writers. Regular-file checks run after opening
and after acquiring the lock; Unix additionally compares the opened handle's device/inode against the current
path and rechecks that identity at guarded admission. All ordinary snapshot and lane-gate writers acquire this same lock; already-guarded
admission verifies the guard's store identity and does not acquire a recursive lock. Existing law-source capture
also holds this guard before publishing terms. Native capture additionally serializes its own commands on
`mortality-capture.lock`. No writer can change accepted terms between native preflight and final admission, and
concurrent history appends cannot replace one another. The operator aggregate adapter owns a different
`objects/first/latest/terms` store under `snapshot.lock`; it does not write this snapshot history.

| Bounded input | Maximum |
|---|---|
| Native export | 16 MiB |
| Metadata TOML | 16 KiB |
| County catalog | 128 KiB |
| Terms | 1 MiB |
| Source registry | 2 MiB |
| Canonical history | 8 MiB and 4,096 records |
| Combined retained-input reads per replay | 512 MiB |

A capture reserves its own full future replay cost before admission, so it cannot append a record that makes its
history unreadable under the combined limit. Limits fail closed; no truncated history or partial batch is used.

The snapshot command emits one JSON receipt with the manifest, source, interpretation and normalized digests,
the actual capture time, row count and `witnessed = false`. It does not emit raw rows. The revision command emits
a summary followed by sorted county/month records. Two exact observed death counts produce a signed decimal
delta: `12 → 11` produces `-1`. Protected or missing observations emit only `protected_or_missing`; newly
published and no-longer-published rows keep distinct typed states. No protected count is recovered or subtracted.
Revision comparison requires increasing data vintages and capture times, unchanged basis, edition, population
vintage, county and terms support, and matching nonempty publisher query context. Changed population provenance
refuses `726 ExposureVintageMismatch` (exit 3), including captures with identical county/month rows. Explicitly changed support can be captured as a
new observation, but incompatible captures cannot be differenced.

The Rust surface is `mortality_capture::{CaptureDeclarations, WonderCaptureInput, MortalityCaptureReceipt,
VerifiedWonderCapture, capture_wonder, read_wonder_capture, wonder_revisions}`. Captures and revision reports create
no closure crossing, independent witness, forecast registration or scoreable epoch. The real monthly witnessed
batches, native-to-tape importer, edition-specific reliability calculations and forecast resolution remain
separate requirements; synthetic process tests do not satisfy live evidence gates.

## Refusals with Exit and Fix

- Atlas writers refuse corrupt or conflicting stored artifacts with `235` (exit 8), missing
  snapshots with `250` (exit 3), source-byte corruption with `251` (exit 8), wrong vintage with
  `252` (exit 3), OSM leakage/join keys with `253`/`254` (exit 7), invalid source rights/access
  with `265` (exit 7), and an absent producer closure receipt with `514` (exit 8).
- `FDCARE-REF-212` (`PiiInSharedFixture`, exit 7): personal-datum pattern in fixture manifest/bytes; fix:
  `replace the value with a synthetic id; personal data never enter a fixture`.
- `FDCARE-REF-221` (`RegisteredAfterAvailability`, exit 3): backdated pull or registration at/after availability
  cutoff; fix: `register before the next release (shown)`.
- `FDCARE-REF-226` (`PooledAuthorsOrLanes`, exit 3): cross-domain or cross-lane cohort pooling; fix:
  `` `fdcare forecast score <id> --author A` / "or `--lane L`; never pooled" ``.
- `FDCARE-REF-234` (`SourceStale`, exit 6): gate-eligible read on a `Stale` lane or stale-unflagged manifest (plain
  stale read returns exit `4` with `Stale`); fix:
  `` only gate-eligible scoring or resolution refuses; `fdcare tape status --source <id>` ``.
- `FDCARE-REF-250` (`SourceUnregisteredOrMissing`, exit 3): missing/unregistered source id; fix:
  `` `fdcare data snapshot --source <id>` ``.
- `FDCARE-REF-251` (`VintageManifestCorrupt`, exit 8): corrupt JSONL, CAS BLAKE3/SHA-256 mismatch, or overwrite
  attempt; fix: `` `fdcare data reconcile --source <id>` ``.
- `FDCARE-REF-252` (`PopVintageMissing`, exit 3): unvintaged pull or mortality claim missing `pop_vintage`; fix:
  `` `fdcare data status` names the pop vintage ``.
- `FDCARE-REF-257` (`ExcludedT3SourceBlocked`, exit 7): T3 or policy-excluded source; fix:
  `` Drop T3 source; inspect `fdcare data gaps` ``.
- `FDCARE-REF-258` (`PiiDetectedAtIngest`, exit 7): personal data detected at ingest; fix:
  `` Run `G-PII-INGEST` pre-persistence strip ``.
- `FDCARE-REF-259` (`DistributionRiderBlocked`, exit 7): external distribution attempt under ODR-07; fix:
  `Keep internal (ODR-07: internal through M4)`.
- `FDCARE-REF-260` (`UnlicensedSourceQuarantined`, exit 7): terms digest drifted (`G-TERMS-DRIFT`), terms
  unconfirmed, or an ingest flow that bypasses the airlock (`check_ingest_flow`); fix: `Confirm or re-read terms`.
- `FDCARE-REF-254` (`OdblJoinKeyViolation`, exit 7): `check_ingest_flow` sending share-alike raw bytes to a sink
  that would expose native keys; fix: `` Remap via opaque `SiteId`/`OriginId` ``.
- `FDCARE-REF-265` (`RightsLabelWeakened`, exit 7): stored lane disagrees with `SourceRights::derived_lane` or
  with S0 `storage_lane` for the admission label; fix:
  `` `fdcare data rights show --artifact <digest>` ``.
- `FDCARE-REF-271` (`EditionRuleMismatch`, exit 3): WONDER manifest missing `SourceEditionId`; fix:
  `Re-read the cell under its vintage's edition`.
- `FDCARE-REF-512` (`BannedDependency`, exit 8): unauthorized dependency or rider crate; fix: `its airlock row`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): linking any main crate other than S0 `fdcare-core`; fix:
  `move the type down`.

## No-Claims

- Atlas publication is not airlock admission: the caller supplies its admitted producer receipt;
  these writers do not synthesize one. Verification stays `SourceInspected`; synthetic snapshots
  remain identified by their original source manifests. There is no new national-data capture,
  entity-resolution assertion, operational-status inference or consumer-facing render here.
- Preserving a vintage snapshot records what a publisher served on a date; it makes no claim of publisher accuracy,
  completeness, or legal authority, nor any §S12 compliance/custody/financial claim. Missing pulls degrade to `Stale`,
  never silent backfill, and non-automatable lanes carry explicit `Missing` entries rather than synthetic stand-ins.
- This operator capture records when the prepared aggregate was first held here. It does not independently
  witness a provider's publication time or complete human-gated Day-1 capture. The operator supplies release
  availability and stripped aggregate declarations; the program validates the schema and pins the declaration
  to the exact content. It cannot prove arbitrary opaque identifiers contain no personal information.

## Operator law-source capture

```text
fdcare-ingest law-snapshot --root /absolute/trusted/law-sources --sources registries/sources.toml --config law-source.toml --data statute.txt --terms terms.txt
```

This bounded text importer records operator-supplied statutory bytes for the law-pack change monitor.
The selected registry row must be admitted T0 and name an HTTPS `source_url`, a positive
`cadence_days`, and nonempty `watched_by` bindings. The importer performs no network fetch and makes
no claim that the operator's file came from that URL. Both source and terms inputs must be valid
UTF-8. Maximum sizes are 16 MiB source text, 1 MiB terms, 16 KiB configuration and 2 MiB registry.
Personal-data patterns and credential markers refuse 258 before output storage is touched.

The strict flat configuration contains exactly these five fields:

```toml
source_id = "tx-statute-hs-716"
data_vintage = "2026-12-01"
expected_terms_sha256 = "<64 lowercase hex characters of the accepted terms file>"
terms_confirmed = true
pii_stripped = true
```

Both declarations are mandatory. The supplied terms must match the confirmed SHA-256, and any
later change from that source's admitted terms refuses 260 even when the operator edits the
checksum or supplies another vintage. No new source/terms CAS blob or history entry is published
for a refused terms change; earlier captures remain intact. The process clock supplies the capture
instant and UTC pull date. A repeated source/lane/pull-date/vintage tuple refuses 251; later
independent revisions require a distinct vintage or pull date.

The root must be absolute with no symlink components and no group/world write access. Capture
admission is serialized by `law-source.lock` and the shared snapshot admission guard. Staging and CAS bucket directories follow the same
private-directory checks as aggregate capture. Successful captures append the shared native
`FMT-VINTAGE-1` v2 manifest to `snapshot_history.jsonl` and retain its exact canonical bytes under
`manifests/<source-id>/<manifest-digest>.jsonl`. Source and confirmed terms bytes are immutable
objects at `cas/blake3/<first-two-hex>/<digest>`. The manifest records `OperatorProvided` provenance,
`OperatorControlled` access, the source and terms hashes, attribution, and only the declared
`RegulatoryRuleCuration` purpose. Export permissions are empty and resolver metadata is null.
Rights lineage binds the exact registered source ID and URL through S0's existing source-watch
identity digest. A current source ID cannot be redirected to another URL while reusing its stored
history; capture refuses 251 before publishing new bytes. This binding records the declared source
identity and does not independently prove where the operator obtained the supplied text.

Set `FDCARE_LAW_SNAPSHOT_ROOT` to this native store and `FDCARE_REGISTRIES_DIR` to the matching
registry directory when running `fdcare doctor --component law_pack --json`. Capture does not review or approve a
law-pack edition, interpret a legal change, invalidate shadow packets, produce a binary closure
receipt, admit a production crossing, or enable external distribution.

## Operator Aggregate Capture

```text
fdcare-ingest snapshot --root /absolute/trusted/ingest --config capture.toml --data aggregate.csv --terms terms.txt
```

The root must be an absolute directory without symlink components or group/world write access. Configure main's
`FDCARE_INGEST_ROOT` with that same trusted operator directory. No source file, category, or realized outcome is
accepted through the agent-facing forecast resolver. The resolver reads a precommitted source binding and maps
the authenticated integer measurement through its frozen cutpoints.

The capture configuration is a strict flat TOML subset. Unknown or repeated keys are refused. A minimal BLS
configuration is:

```toml
source_id = "2.04"
resolver_lane = "cpi-segd02"
data_vintage = "2026-11"
endpoint_url = "https://api.bls.gov/publicAPI/v2/timeseries/data/"
release_available_lo_micros = 1793491200000000
expected_terms_sha256 = "<64 lowercase hex characters of the accepted terms file>"
aggregate_only = true
pii_stripped = true
```

`pop_vintage` is required for mortality lanes and `edition` for WONDER; both are quoted opaque identifiers.
`acquisition` is an optional opaque identifier. Capture time and UTC pull date always come from the ingest
process clock. Release availability cannot be in the future. Source, endpoint host, rights, storage lane and
maximum age are checked against the supported catalog entries. Endpoints must be HTTPS on the corresponding
publisher host, without userinfo, query strings or fragments. The initial terms checksum is explicitly accepted
by the operator config and pinned source-wide. Any later change refuses 260, even for a new vintage; there is no
automatic terms acceptance or relaxation flow.

The aggregate header is exactly:

```csv
question,slot,measurand,region,horizon_days,value_microunits,status
```

Each row has the seven columns above. Identifiers are opaque ASCII letters/digits plus `_.:-`, at most 128
bytes. `horizon_days` is a canonical positive integer, at most 36,525. `observed` rows contain a signed i64
measurement in exact microunits of the named measurand; `suppressed`, `withdrawn` and `source-gone` rows have an
empty value. Suppression is never converted to zero or another point estimate. Quoting, free-text columns,
duplicate full selectors, unknown statuses, floats, NaN, exponent notation, signed zero and extra columns are
refused. Files end with LF, with LF or CRLF rows; maximum sizes are 16 MiB/100,000 observations, 1 MiB terms,
and 16 KiB configuration/manifest. Full row validation precedes publication of data or receipts.

WONDER is count-only in this adapter: each opaque measurand denotes a death count, and observed values must be
integral counts of at least ten (at least 10,000,000 microunits and divisible by 1,000,000). Values from zero through nine,
negative/fractional counts refuse 255. Suppressed rows carry no number. Mortality-rate
crossings need associated count/support evidence, which this adapter does not supply. Population vintage
remains mandatory provenance on WONDER captures.

Committed paths under the root are:

| Path | Meaning |
| --- | --- |
| `objects/<blake3>` | Immutable exact aggregate or terms bytes |
| `manifests/<blake3>.jsonl` | Immutable canonical source manifest |
| `first/<capture-key>.ref` | First manifest identity: 64 lowercase hex characters and LF |
| `latest/<capture-key>.ref` | Latest independently captured manifest identity |
| `terms/<blake3-of-source-id>.ref` | Original accepted terms SHA-256 and BLAKE3 separated by a space and LF |

The capture key is `capture_key(source_id, resolver_lane, data_vintage)` in shared S0; it hashes a versioned
domain and three length-prefixed values. An exclusive OS lock serializes capture admission. Content, terms and
manifest files and their directories are synced before first-marker publication. Immutable files/markers are
installed with a create-once hard link; existing bytes must match. The first marker is never overwritten;
later revisions only replace `latest` atomically. A crash leaves either no visible receipt or a fully readable
first receipt. Retrying safely fills a missing latest marker. `.pending` retains staging links for forensic
recovery; they never select captures and no automatic cleanup is performed. Readers authenticate every object
from the selected first marker and never infer first capture from directory order or caller timestamps.

## Retained SEC companyconcept reader (BD-006/BD-040 groundwork)

```text
fdcare-ingest edgar-read --manifest SOURCE_MANIFEST.jsonl --data COMPANYCONCEPT.json --as-of YYYY-MM-DD
```

The read-only `edgar` module interprets original SEC companyconcept captures already retained by
the snapshotter. Its public entry point is `read_companyconcept(manifest_bytes, data_bytes, as_of)`;
the immutable `CompanyConceptBatch` exposes provenance, exact facts and deterministic JSONL.
The executable reads every input and validates every fact before writing its first output byte.

This deliberately narrow native profile admits SCI source `7.02` (CIK 89089) and Carriage `7.03`
(CIK 1016281). A raw HTTP-200 `FMT-VINTAGE-1` v1/v2 capture must bind its original byte count,
SHA-256, CAS BLAKE3 and exact SEC companyconcept endpoint, including issuer, taxonomy and concept.
The manifest must retain the public-operators domain, issuer tape lane, CoreT0T1 storage,
BulkDownload access, confirmed public raw-data rights and nonempty provenance pins. Excluded,
held, nonpublic, fixture, missing or operator-file captures do not acquire HTTP-source evidence.
The manifest is supplied by the operator; these consistency checks create no SEC signature,
independent capture authentication, verified terms bytes or witness.

The native document has one USD array, at most 4,096 facts and 1 MiB of JSON; the manifest
limit is 16 KiB. Values are exact signed i64 source integers widened to i128, rendered as
decimal strings. Other unit arrays, fractional numbers, malformed or unknown fields, conflicting
or duplicate filing contexts, unsupported forms and future dates refuse the complete batch.
Periodic 10-K/10-Q filings and amendments retain accession, source row index, optional start,
end, filing date, fiscal reporting focus and optional frame. Refiled prior periods remain
separate facts. Fiscal year does not replace observation dates. Reported decimal precision
and comparable base year remain unavailable because the endpoint supplies neither.

`--as-of` is an inclusive UTC calendar-date cutoff. The retained capture must exist by that
date; all filing and period dates must exist by the capture day. Rows sort deterministically
by end, optional start and accession, while preserving their native JSON-pointer locators.
Each fact carries the canonical native-row digest and extraction digest binding manifest,
source bytes, locator and parser-source fingerprint. The header retains original rights,
terms pins and freshness; a retained Stale declaration yields exit 4, while other raw captures
report Unknown source freshness. A later read never certifies a live source as current.

Native malformed/inconsistent input refuses 251, missing/unregistered source 250,
unconfirmed or held terms 260, incompatible rights 265; these use their registered exit codes.
Normal CLI argument-shape errors exit 2. Tests use the existing retained 232-fact SCI
capture plus explicitly synthetic mutations, including source pins, alternate issuers,
unsupported units, refilings, integer extremes, cutoff dates and a failing final row.
Process tests verify deterministic reads, unchanged files and no partial successful output.

This reader adds no capture, ledger write, forecast resolution, frozen issuer-mirror format
or publication authority. In particular, exact companyconcept USD facts are not rounded
EX-99.1 cells: the retained 9M-2026 revenue fact is 3,307,004,000 USD. It does not complete
the eight FY2025 filing identities, the pinned EX-99.1 extraction denominator, independent
witnessing, first-publication verification, or `GATE-PUB-01`.

## Pinned SEC filing-cell reproduction (BD-006/BD-040)

```bash
fdcare-ingest edgar-reproduce --manifest SOURCE_MANIFEST.jsonl --data FILING.htm \
  --terms TERMS.txt --recipe RECIPE.json --recipe-digest "$RECIPE_DIGEST" --as-of YYYY-MM-DD
```

The six flags are required exactly once. `RECIPE_DIGEST` is the independently recorded BLAKE3 of the
complete reviewed recipe bytes. Recomputing that pin from an untrusted replacement recipe would remove
the independent check. The offline API is
`edgar::reproduce::reproduce_filing(manifest_bytes, filing_bytes, terms_bytes, recipe_bytes, expected_recipe_digest, as_of)`.
It returns an immutable `ReproductionReport` with cells, identities, separate conflicted residuals,
`to_jsonl()` and `exit_code()`. Every selected cell validates before any successful output is emitted.
CLI refusals write structured diagnostics to stderr and leave stdout empty.

The strict JSON recipe has schema `fdcare.edgar-reproduction/1` and requires these root fields:

| Fields | Meaning |
|---|---|
| `manifest_digest`, `document_blake3`, `document_sha256` | Canonical source-manifest pin and both hashes of the complete original filing |
| `issuer_cik`, `accession`, `filed`, `form`, `document_url` | One SCI/Carriage issuer and SEC Archives HTML document, filing date, and 8-K/10-K/10-Q form or amendment |
| `cells` | Complete pinned source cells and their separately pinned context labels |
| `identities` | Published totals and signed expressions that must foot |
| `residuals` | Separate signed expressions reported as `Conflicted`; never balancing inputs |

A downloaded page has to come from `document_url`. A page an operator saved has no address in its manifest,
so there the recipe is the only word on it. The report's `capture_status` is the manifest's: `Captured`,
`OperatorProvided` or `Fixture`.

Each cell requires `id`, `start`, `end`, `cell_blake3`, `context_start`, `context_end`, `context_blake3`,
`unit`, `support`, `period_start`, `period_end`, and `comparable_base_year`. Byte ranges use inclusive starts
and exclusive ends. Each range selects a complete explicit `td` or `th` within an HTML table row; numeric
and context cells are distinct. Offsets inside attributes, comments or raw script/style text cannot select
cells, and neither can a cell inside an element that is not displayed. The grammar accepts balanced `div`,
`p`, `span`, `b`, `strong`, `i`, `em`, and `font` wrappers with the quoted styles that filings give their
figures: fonts, colours, borders, padding, margins, line height and indents, each within bounds. Text in the
colour of its background, unknown attributes and styles, two lines or a raised mark in a number, and ambiguous
entities refuse instead of being guessed. A label may have line breaks, `sup` marks and a hanging indent.
A number in `ix:nonFraction` is read as printed, and refuses when its `scale` is not that of the declared unit.
The whole-document scanner skips `script` and `noscript` outside tables, which sec.gov adds to the pages it
serves, and refuses them inside one or around a comment. It refuses a style sheet that can hide or add text,
plaintext, select/template contexts, foreign-content roots, and internal DTD subsets. Quoted external doctype
identifiers cannot contribute cells. Accepted font sizes are 1–200 pt/px; decimal scaling is applied to both bounds.
Seven public filings from 2023 to 2026 were measured for this, 2,133 figures in all. The earlier profile
refused every one of them. The filings are not in the repository; the tests copy their markup.
The module documentation defines the complete recipe shape and accepted presentation profile.

Units are exactly `USD`, `USD_thousands`, `USD_millions`, `USD_billions`, or `count`; there is no implicit conversion.
A `count` is a whole number of things, such as services performed: a currency mark, a sign or decimals refuse `251`.
Signed amounts, parentheses, comma grouping, and 0–18 displayed decimal places use checked i128 arithmetic.
The output retains original text, exact decimal strings, trailing-zero precision, context labels, source
rights, cell/context hashes, and extraction hashes bound to the recipe and parser. Unknown, absent or
malformed numeric text never becomes zero. All periods must exist by the declared filing date; the filing
and retained capture must exist by the inclusive UTC `--as-of` date.

An identity is `{"id":"revenue-check","total":"total-cell","terms":[{"cell":"funeral-cell","sign":1},
{"cell":"cemetery-cell","sign":1}],"rounding":"exact"}`. Terms can only refer to original extracted cells,
with matching units, support, period and comparable base. `rounding:"last_digit"` explicitly declares a
rounded published total: the signed difference `total - sum(terms)` may be at most one unit of that total's
last displayed digit. It is returned as `RoundingResidual`, never absorbed into another cell. Larger or
undeclared differences refuse `144 PlugRow`. A residual entry has only `id`, `total`, and `terms`; it always
retains its own support and `Conflicted` state and cannot be referenced by an identity. Different comparable
base years, including a declared base mixed with an absent one, refuse `261` even if values happen to foot.

Bounds are 16 MiB of original HTML, 1 MiB each of recipe and terms, a 16 KiB manifest, 2,048 selected cells,
16 KiB per cell fragment, and 512 checks of each kind. Wrong independent/content pins refuse `235`, malformed
input, incompatible support or arithmetic overflow `251`, and mismatching retained terms `260`. The reader
checks both terms hashes against the manifest. A retained stale source or explicit conflicted residual gives
exit 4; successful exact or declared-rounding reproduction without those conditions gives exit 0.

The recipe supplies reviewed interpretation of the pinned bytes; it does not authenticate SEC authorship,
visually interpret a rendered document, prove first publication, confer binary admission or mint a witness.
The output explicitly marks these limits and never claims `GATE-PUB-01` passed. Tests use synthetic filing
fragments and exercise the real API and executable; they do not supply the still-required actual FY2025 or
9M-2026 pinned-cell corpus. This command performs no capture, ledger write, publication or repair.

## A filing page saved by hand (BD-040)

`edgar-snapshot --source 7.02|7.03 --data PAGE --terms TERMS --terms-confirmed` writes the source manifest
of a filing page to stdout and stores nothing. EDGAR's archive refuses automated clients that do not declare
an organization, and a person can save the page instead. It has to be saved as "HTML only": a browser's
complete page is rewritten and is not the document that was filed. The manifest says `OperatorProvided`. It
claims no download, no address and no witness. Its time is the time the command ran, which is no earlier than
the page was saved. The terms file is what was read and confirmed, and `edgar-retain` needs the same bytes. A
page with personal data refuses `258`, a source other than the two `250`.

## Finding a filing's figures by label (BD-040)

`edgar-locate --manifest PATH --data PATH --template PATH --template-digest BLAKE3 --filed DATE --as-of DATE
[--document-url URL]`
writes a reproduction recipe to stdout. The template (`fdcare.edgar-cell-template/1`, in the documentation of
`edgar::locate`) names each figure by texts of its table, the row's label, the heading the row stands under and
the headings of its column. It holds no amount, so it can be pinned before a filing exists. Extra keys refuse.
`--document-url` is for a page that was not downloaded, and is refused when a downloaded one came from
elsewhere.

A figure is taken only when exactly one place answers. stderr has one JSON line for every cell of the template,
in its order: `found` with the amount and unit, or `no_table`, `no_row`, `no_column`, `ambiguous`, `unreadable` or
`repeated`. Each identity that needed a missing cell follows as `left_out`. When cells are missing, the recipe holds
the others and the exit code is `4`. `235` is a template or filing other than the pinned one; `251` a
malformed template or a filing with none of its figures. Nothing is stored, and `edgar-retain` reads every
figure again from its bytes. `tests/edgar_locate.rs` runs the binary from a page through to the archive.

## Durable SEC reproduction retention and exact replay (BD-006/BD-040)

```bash
fdcare-ingest edgar-retain --root /absolute/path/to/sec-archive \
  --manifest SOURCE_MANIFEST.jsonl --data FILING.htm --terms TERMS.txt \
  --recipe RECIPE.json --recipe-digest "$RECIPE_DIGEST" --as-of YYYY-MM-DD
fdcare-ingest edgar-replay --root /absolute/path/to/sec-archive --bundle "$BUNDLE_DIGEST"
```

`edgar-retain` runs the pinned filing-cell reproduction above before publishing
anything. Its receipt identifies a durable bundle containing the exact original
manifest, filing, terms, independently pinned recipe, and complete reproduced
JSONL report. The bundle is a fixed five-input `FMT-LINEAGE-1` profile, with roles
Selection, ValueSource, Selection, Selection, and Rendering in that order,
transform `fdcare:edgar-retained-reproduction:v1\0`, and `NotDerived` class. The
returned `bundle_digest` addresses its canonical bytes, not a newly captured
filing or a source-admission record. Source-manifest bytes and acquisition clocks
remain unchanged.

All six objects use the existing immutable BLAKE3 CAS. The existing store admission
lock serializes retention; all preexisting targets authenticate before new objects
are published. Dependencies are synchronized before the root is published last.
An interrupted retention can leave unreferenced dependencies; an exact retry
reuses them without overwriting objects. Existing corrupt objects refuse. The
root must be an absolute, non-root path without parent traversal or symlinks;
its ancestors must be stable, operator-controlled directories. Archive objects
and directories must not be writable by other users. These checks do not claim
an adversarial filesystem sandbox.

`edgar-replay` is read-only and accepts only the archive root and independently
retained bundle digest. It authenticates every object's bytes and the exact
lineage profile, checks the retained reader version and source fingerprint, and
recovers the original `as_of` date from the pinned report. It reruns the source
reader using only those retained inputs and requires byte-for-byte agreement with
the entire original report before returning output. Replacement recipes, dates,
or source files cannot be passed to replay. A missing root or object refuses 250
without creating it; a content-address mismatch refuses 235; malformed profiles,
unsafe paths, or oversized objects refuse 251; reader or report divergence refuses
236. Refusals leave CLI stdout empty.

The original manifest/filing/terms/recipe limits still apply. Complete retained
reports are bounded to 64 MiB, lineage roots to 512 bytes, and report headers to
32 KiB. Retention and replay preserve exit 4 for stale sources or explicit
conflicted residuals, and exit 0 for otherwise successful reproduction. The
library exposes `edgar::archive::{retain_reproduction, replay_reproduction,
ReproductionInputs, RetentionReceipt}`. Twelve synthetic integration/process
cases and two unit cases cover complete retention, exact and idempotent replay,
every dependency's integrity, interrupted publication, corrupted targets,
coherently rehashed report/profile changes, source clocks, conflicts, rounding,
symlinks, and CLI replacement/duplicate-flag refusals. They do not provide the
actual FY2025/9M-2026 filing corpus, binary admission, a publisher witness, or a
`GATE-PUB-01` completion record.

## Pinned SEC corpus extraction coverage (BD-040)

`edgar-corpus --root DIR --recipe PATH --recipe-digest BLAKE3` compares a
complete, independently pinned list of expected filing cells with the output of
retained SEC reproduction bundles. It is read-only. The corpus recipe uses schema
`fdcare.edgar-corpus/1` and exact fields `schema`, `id`, `bundles`, and
`expected`. Each expected row pins an id, bundle digest, cell id, document BLAKE3,
byte start/end, cell/context/extraction digests, exact decimal value, unit, support,
period start/end, and comparable-base year. Unknown fields, duplicate identifiers,
repeated bundle/cell references, or repeated declared document ranges refuse.

Every listed bundle is authenticated and replayed before any comparison, including
bundles that supply no expected row. Replayed cells are checked against their typed
values and authenticated report metadata. Duplicate original document/byte-range
aliases across selected bundles also refuse, so a different capture or dishonest
expected range cannot inflate coverage. Same-source terms pins and terms status
must agree (260).

The denominator is the complete expected list. Missing cells stay missing; unequal
value, precision, dates, units, support, base, ranges, or hashes are reported as
mismatches with all differing fields. Unexpected cells are listed separately and
never increase the matched count. Coverage uses exact integer arithmetic
`matched * 100 >= expected * 95`. Any missing or mismatching cell returns exit 4,
including a 95%-or-higher result; stale or explicitly conflicted source reports
also preserve exit 4. An exact current, unconflicted match returns exit 0.

The output preserves every source report's header, identity/check records and
conflicted residuals, including its original observation and capture clocks.
Source rights are joined across every authenticated bundle. The derivation lineage
binds the corpus recipe as both an input and a selection, every replayed bundle,
and the corpus reader's source fingerprint. Raw filing HTML and cell/context text
are not copied into the coverage result. Refusals leave CLI stdout empty; the
complete output is constructed before it is written.

The bounded profile admits at most 32 bundles, 1,024 expected cells, a 1 MiB recipe,
128 MiB of combined replay reports, 32 KiB source headers, and 16 MiB output.
The existing reproduction reader and archive format remain byte-identical. This
command provides extraction coverage evidence; it does not grant binary admission,
supply the actual SCI filing corpus, or complete a publisher witness or
`GATE-PUB-01`.

## Issuer mirror of retained filings (BD-040, `FMT-ISSUER-MIRROR-1`)

`edgar-mirror --root DIR --recipe PATH --recipe-digest BLAKE3` writes one issuer mirror to stdout and
stores nothing. The recipe has schema `fdcare.issuer-mirror-recipe/1` and a `series` array of
`{"id","measure","cells":[{"bundle","cell"}]}`. It only groups cells. Each bundle it names is replayed
from the original filing, and values, units, supports, periods, base years and identities come from
that replay. Every cell of a named bundle has to be in exactly one series, so none is dropped quietly.
Each filing keeps the `capture` of its manifest, so a mirror of a test's documents says that it is one.

The codec is `fdcare_core::rights::issuer_mirror`, reachable here as `fdcare_ingest::issuer_mirror`. It
adds every identity up again before a byte is written. Refusals: `261` when figures on two comparable
base years meet in a series; `251` for an unlisted, absent or repeated cell, for two issuers, supports
or units in a series, and for a malformed recipe; `235` for a recipe that is not the pinned one; `250`
for a bundle that is not retained; `260` when filings were retained under different terms; `144` for an
identity that does not foot. Exit `4` still writes the mirror and says that a filing was stale or that
the issuer's own figures disagree. The mirror's digest is the BLAKE3 of the file.

No SEC filing is retained in this repository. `tests/edgar_mirror.rs` and `e2e:gate-pub-01` use
synthetic documents that carry published figures, so `GATE-PUB-01` stays open until the real ones are.

## Retained SEC balance roll-forwards (BD-006 / BD-040)

`edgar-rollforward --root DIR --recipe PATH --recipe-digest BLAKE3` checks
an opening balance plus signed period flows against a closing balance using only
typed cells from authenticated retained reproduction bundles. Its strict pinned
`fdcare.edgar-rollforward/1` recipe names the issuer, period start/end, unit,
support, comparable-base year, bundles, opening/closing cell references, signed
flows, and explicit `exact` or `last_digit` rounding. It accepts no caller-supplied
amounts, replacement source bytes, or observation-date override.

All listed bundles are replayed before any selection. The opening must be an
instant cell on the day before the declared period starts; flows must carry that
exact duration; the closing must be an instant cell on the period's last day.
Issuer, units, support and comparable base must agree. Comparable-base drift
refuses 261, and inconsistent terms for the same original source refuse 260.
Repeated references and physical document/byte-range aliases cannot be counted
twice.

Arithmetic uses checked scaled i128 integers, retaining each source decimal's
displayed precision. The identity is `opening + sum(signed flows) = closing`.
Exact discrepancies refuse 144. The optional `last_digit` profile permits only
a discrepancy no larger than one unit of the closing cell's last displayed digit;
it emits that residual explicitly. Arithmetic overflow refuses instead of
rounding through a floating-point value.

The report retains source observation/capture clocks, original source
identity/check rows and conflicted residuals. It joins rights across every bundle
and binds the recipe, all bundle pins and this transform's source fingerprint
into derivation lineage. Stale or conflicted inputs preserve exit 4. The original
filing reader and archive replay fingerprint are unchanged.

The profile bounds recipes to 128 KiB, bundles to 16, flows to 256 and output to
16 MiB. The command is read-only and buffers the full report before writing
stdout. Invalid flags return exit 2; data refusals leave stdout empty. This
implements the balance computation and its source binding; it does not supply
the actual SCI corpus, grant admission, or claim the public-data gate passed.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`, `closures/ingest/rust-toolchain.toml`).
- **Consume rows:** `FD-FSQL-00` (`fsqlite =0.5.1`, `default-features = false, features = ["native"]`, read-only via
  `SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only = ON`, admitted at BD-009). Operator aggregate capture uses no
  external dependency.
- **Lifts:** None (inherits S0 BLAKE3 lift `L-01` via `fdcare-core`).

## Verbs and Gates

- **Verbs:** None directly in `fdcare` CLI (invoked through `fdcare-ingest` airlock binary on M0 allowlist:
  `snapshot-live`, `snapshot-fixture`, `law-snapshot`, `edgar-read`, `wonder-snapshot`, `wonder-revisions`,
  `verify`, `read`, `check-fault`, `sqlite-index`). `check-fault tape
  [--inject <id[,id...]>] [--sources <path>] [--scratch <dir>]` (BD-037) runs the planted-fault ingest stage: exit
  `0` when every guard passed, the refusal's exit code when one refused, `2` on an unknown fault id, `5` when the
  stage could not be set up.
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-SUB-01`, `GATE-TAPE-01`
  (clause (a), the BD-009 clause (f) hooks, and the BD-037 clause (f) ingest stage driven by `xtask tape-faults`),
  `GATE-DATA-01`, `GATE-DATA-02`, `GATE-PUB-01`.

## Build-bound crossing producers

The build script hashes ingest and linked S0 inputs through `fdcare_core::rights::closure` and embeds
the source fingerprint. Live and fixture crossing writers use `producer::closure_digest()`; they
never use a fixed producer label or recompute a fingerprint from mutable files at runtime.
`SnapshotStore::verify_crossing` requires the current build's fingerprint. An explicitly pinned
historical producer can be checked with `verify_crossing_from` or
`verify --expected-producer <digest>`; a mismatch refuses `514 AirlockDigestMismatch` (exit 8).
Historical decoding and immutable source data remain unchanged. Fingerprint equality is not an
independent binary receipt or admission: the missing BD-225 airlock row must supply that boundary.

## Split or Retirement Condition

- **Closure exit condition (§29.4):** Remains an isolated workspace until `UA-FSQL-1` releases an `fsqlite` compatible
  with main's `asupersync` version AND a dedicated ADR approves review/reconvergence; otherwise permanent.
