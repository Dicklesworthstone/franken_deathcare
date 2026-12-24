# CONTRACT — `fdcare-core`

## Purpose, Layer, Closure and Unlock

- **Purpose:** S0 spine crate holding shared opaque identifiers, units, exact `i128` money, legal and calendar time,
  suppression-aware count cells, composite `SourceRights` labels, shared act vocabulary, refusal types, registry
  loaders, `KernelCtl`, and audited std-only math/hash lifts (`lift`).
- **Layer:** `S0` (plan §30.5). Zero Cargo dependencies (std-only), `#![forbid(unsafe_code)]`, and checked on both
  `nightly-2026-08-31` (FD-RUST-00) and stable `1.100` (`cargo +1.100 check -p fdcare-core`).
- **Closure:** `main` (and the sole main crate linked by the `ingest` closure via in-repo path).
- **Unlock:** `M0` (BD-002 shell; populated by BD-007, BD-009, BD-011, BD-012, BD-025, BD-026, BD-028, BD-305).

## Owns and Does Not Own

- **Owns:** `ids`, `units`, `money`, `time`, `count`, `rights`, `acts`, `refusal`, `registry`, `kernelctl`, `lift`.
- **Does not own:** I/O, network, filesystem, async runtimes, `asupersync::Cx`, claim algebra (`fdcare-claim`),
  append-only storage (`fdcare-ledger`), statutory rule evaluation (`fdcare-law`), world registers (`fdcare-world`),
  or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Shared native mortality reader (BD-038/BD-045):**
  `rights::native_wonder::{WonderMetadata, WonderBatch, WonderRow, SourceCount,
  SourceRate, parse_export}` contains the same pure bounded WONDER county/month
  interpretation used by the ingest closure. It verifies the pinned county and
  terms bytes, retains source query support and notes by digest, distinguishes
  observed zero, suppressed intervals, missing counts and source rate states,
  and preserves canonical row ordering and normalized identities. Revision comparisons
  require the same population vintage as well as basis, edition, county, terms and
  query support; changed population provenance refuses `726 ExposureVintageMismatch`
  (exit 3), even for identical county/month rows. The ingest compatibility reexport
  and authenticated `wonder-revisions` command share this check.
  It reads the provisional database's own layout: place columns headed `Residence` or
  `Occurrence` (the other basis than the sidecar's refuses `101`), a state beside or
  instead of the counties, both 95% limits of a rate or neither, and the criteria from
  which `WonderBatch::age_scope` tells all ages, infants and other selections apart. A
  state is its FIPS code with county `000`, listed in the pinned catalog. Of the
  `Total` lines only a state's own total for one month is a cell. The file's `Title:`
  is no part of the query's identity, and a "Deaths occurring through … as of …"
  caveat must name the sidecar's data vintage (`251`).
  `rights::native_delimited` supplies the shared bounded CSV/TSV record reader;
  the ingest compatibility path also serves its existing StatCan adapter.
  `rights::native_statcan` now owns the same native WDS/weekly CSV parser,
  source-clock freshness and complete source revisions used by that adapter.
  It retains exact Canadian GEO/DGUID, age, sex, vector and coordinate support;
  confidentiality, rounded zero and unavailable states have no invented numeric
  interval. The pure writer targets caller-owned bytes; the ingest compatibility
  wrapper retains external I/O and its existing command/API.
  No filesystem, network, runtime or ingest dependency enters S0. Moving the
  parser changes no capture format and grants no acquisition, witness, rate
  reliability, release or operational authority.
- **Implemented S0 modules (BD-305):**
  - `fdcare-core::ids` (Determinism class: `Exact`, hand-written little-endian canonical codecs, zero serde):
    - Digests: `Digest32` (BLAKE3), `Sha256` (external-bytes SHA-256 newtype). *Swap note:* until `BD-012` lands
      the lifted `fs-blake3` implementation in `fdcare-core::lift::hash`, `Digest32::blake3` and
      `Digest32::blake3_keyed` use an in-module pure-Rust `#![forbid(unsafe_code)]` spec-exact BLAKE3
      implementation verified against official `b3sum` vectors; once `BD-012` lands, they delegate to
      `crate::lift::hash` with zero digest drift.
    - Anchor: `AnchorEntry`, `AnchorRef(Digest32)` (BLAKE3 digest of canonical `FMT-ANCHOR-1` bytes, magic `b"FDAN"`,
      v1) replacing `fdcare-ledger::Anchor` inside K-layer `ClaimView`.
    - Complete §7.4 opaque identifier list (27 types; private fields, no `From<u64>` / `From<&str>` / `From<String>`):
      `ClaimId`, `AnchorRef`, `MeasurandId`, `ScenarioId`, `TrialDesignId`, `AssignmentRecordRef`, `EditionId`,
      `RuleRef`, `ForecastId`, `PolicyRef`, `ModelFamilyId`, `VintageRef`, `SourceId`, `SessionId`, `RoleId`,
      `CalibRecordId`, `EstimatorRef`, `ModuleRef`, `ProjectionPolicyId`, `ProtocolId`, `RealizationSpaceId`,
      `RegisterRef`, `SensorId`, `ToolRef`, `VintageSplitId`, `WorldInstance` (with `WorldKind`, `WorldRef`),
      `TenantId`, `EntityId`.
    - §9.4 domain/atlas/support opaque identifiers (zero `osm_id`, `INV-ID-3`): `SiteId`, `OriginId`, `SectionId`,
      `SpaceId { site, section, local }`, `RemainsUnitId`, `CaseId`, `ContractId`, `TrustId`, `RightId`,
      `ObjectionId`, `DiscrepancyId`, `InterlockId`, `TransferId`, `OccurrenceId`, `CustodyLegId`, `OperatorId`,
      `ResourceId`, `ClusterId`, `DecisionCardId`, `BenefitClaimId`, `DrawId`, `TagDigest`, `FamilyDigest`,
      `PriceListDigest`, `CatchmentDefId`, `MarketDefId`, `PublishedDocId`, `BgId`, `DaId`, `Fips`, `CdUid`,
      `CbsaId`, `CmaId`, `StateCode`, `ProvCode`, `Country`, `SiteCalendarId`, `IssuerId`, `PeriodId`, `CohortKey`,
      `MixRuleId`.
    - Pseudonymous keys & bridges (`INV-ID-1`, `INV-ID-2`, `INV-ID-4`): `ProtectedLabel` marker trait (implemented
      for `TenantDecedentKey`, `TenantPartyKey`, `RemainsUnitId`, `TagDigest`, `CaseId`), `TenantDecedentKey`
      (keyed BLAKE3 over tenant salt + intake nonce), `TenantPartyKey` (crosses no tenant), `WorldDecedentKey`
      (sealer-only; intentionally implements none of `Display`, `Debug`, `Ord`, `PartialOrd`, or `Hash`),
      `UnitHandoff` (non-optional release/receipt `TagDigest`s, distinct `give`/`receive` legs), `TransferReceipt`
      (non-empty units, distinct operators/keys, no partial constructor), `KeySpace`, `validate_key_space_join`,
      `validate_decedent_key_bridge`.
    - Subject algebra (`INV-ID-5`): `SubjectId` (all 21 §9.4 variants; alias `SubjectRef`), `SubjectKind`,
      `SubjectMembers`, `SubjectCardinality`, `SubjectScope`, `BindTarget`, `PhaseBinding`, `SubjectSpec::validate`
      (order-independent sorted BLAKE3 set digests; duplicate/empty sets refuse `341`).
  - `fdcare-core::count` (Determinism class: `Exact`, `FMT-SUPP-CELL-1` v1 magic `b"FDSC"`, hand-written LE codec):
    - `CountCell = Observed(u64) | Suppressed { lo: u64, hi: u64 } | MissingShutdown`, `CountLane { General, Wonder }`,
      `CountError`, checked interval addition (`checked_add`, `checked_sum`; `MissingShutdown` poisons; overflow
      refuses), WONDER `[0, 9]` enforcement (`WONDER_SUPPRESSED_LO = 0`, `WONDER_SUPPRESSED_HI = 9`, `INV-SUP-2`).
  - `fdcare-core::registry` (BD-007, BD-035; Determinism class: `Exact`, std-only, zero serde, stable-1.100 compatible):
    - Std-only TOML subset parser (`TomlDocument`, `TomlValue` with `i128` integers and explicit `Float` preservation,
      `parse_toml`), canonical TOML renderer (`canonicalize_toml`), domain-separated BLAKE3 digester
      (`REGISTRY_DIGEST_DOMAIN`, `canonical_bytes`, `canonical_digest`, `canonical_digest_str` delegating to
      `Digest32::blake3`), H.1 metadata & value types (`RegistryMeta`, `EditMode`, `RowStatus`, `Milestone`,
      `CurrencyCode`, `MoneyLiteral`, `RegistryError`, `is_valid_schema_id`, `row_is_compiled`), typed compiled
      loaders (`load_meta`, `load_refusal_families`, `load_refusals`, `load_no_claim_words`, `load_verbs`,
      `load_kernels`, `load_lifts`, `load_upstream_asks`, `load_sources`, `load_excluded_sources`,
      `load_distribution_targets`), and App. H.9 `lane_sink_matrix.toml` firewall matrix types & fail-closed
      evaluator (`LANE_SINK_CELL_COUNT = 224`, `LaneClass`, `SinkKind`, `DataEncoding`, `DataPath`, `CellVerdict`,
      `LaneSinkKey`, `LaneSinkCell`, `PositiveControlFixture`, `LaneSinkDecision`, `LaneSinkAxisCount`,
      `LaneSinkHistogram`, `LaneSinkMatrix`, `load_lane_sink_matrix`).
  - `fdcare-core::kernelctl` (BD-011; Determinism class: `Exact`, `ADR-DET-03`, `INV-CX-2`, std-only, stable `1.100`):
    - Normative `KernelCtl<'a> { kernel: RegisteredKernel, seed: PhiloxKey, now: DcInstant, budget: WorkBudget,
      cancel: &'a dyn CancelProbe }`, `RegisteredKernel` (private fields, no setter; minted solely by
      `KernelRegistry::lookup` against `registries/kernels.toml` + `registries/lifts.toml`, refusing `242` if absent),
      `DeterminismClass`, `KernelId`, `NeverCancelProbe`, `AtomicCancelProbe`, `KernelCtlRefusal` (`241`, `242`).
      Re-exports `DcInstant` from `fdcare-core::time`.
  - `fdcare-core::time` (BD-026; Determinism class: `Exact`, std-only, zero `chrono`, zero OS tz lookup, stable `1.100`):
    - Exact checked instants & spans: `DcInstant(i64)` (µs since Unix epoch, moved from `kernelctl`, lossless `From`/`Into`
      with `money::AsOfInstant`, fail-closed sub-µs rounding via `TimestampRoundingRole`), `Duration(i64)`, `Interval<T>`,
      `HalfOpen<T>`.
    - Proleptic Gregorian civil calendar & pinned tzdata (`FD-TZDATA-00`, `data/time/tzdata_us_ca.toml`, 15 US/CA zones):
      `CivilDate`, `CivilTime`, `Weekday`, `UtcOffset`, `ZoneRef`, `LocalResolution`, `CivilDateTime` (refuses `109` on
      nonexistent spring gaps and ambiguous fall folds without explicit offset; verified against `PO-TIME-1` over all
      109,938 days `1900-01-01..=2200-12-31`).
    - Exact day-count fractions (`ADR-TIME-01`): `YearFraction { num: i128, den: NonZeroU64 }` enforcing
      `L = 138_506_112_000_000_000 % den == 0` (`DayCountConvention`: `Thirty360Us`, `Act365Fixed`, `Act366`, `ActActIsda`).
    - Quad-temporal stamps & anchor ordering (`ADR-TIME-02`, `INV-TIME-1`, `INV-TIME-2`): `RecordRef`, `AnchorCut`,
      `CausalOrder`, `compare_records_by_anchor`, `TemporalStamp`, `StampedRecord<T>`, `as_of_decision`,
      `verify_as_of_decision_inputs`, `for_period`, `as_published`, `ReportingLagSchedule` (schedules follow-up only,
      never fills `available`).
    - Legal clocks & continuous discharge (`ADR-TIME-03`, `INV-TIME-3`, `NL-16`): `LegalClock`, `ClockRule`
      (`Limit`, `MinimumWait`, `CivilDeadline`), `CivilAnchor`, `LegalDayCount`, `HolidayCalendarId`, `HolidayCalendar`,
      `Reading`, `CutoffComparator`, `EditionSemanticsStatus`, `Discharge`, `TimedTemperatureReading`, `PermitEvidence`,
      `EdrsEvidence`, `ClockEvidence`, `BoundDeadlines`, `DischargeStatus`, `IndeterminateReason`, `ClockOutcome`,
      `ClockEvaluation`, `evaluate_continuous_refrigeration`, TX audit presets (`tx_cremation_wait_48h`,
      `tx_holding_limit_24h_unread_default`).
    - CDC MMWR epidemiological weeks (`BD-030`, `OPEN-TIME-1`, `GATE-TIME-01`, `fdcare-core::time::mmwr`):
      `MmwrWeek { year: i16, week: u8 }` (Sunday–Saturday, week 1 has `>= 4` days in calendar year, pure civil
      calendar with zero OS timezone), `MmwrWeekOrigin::{SourceLabelled, Computed}`, `LabelledMmwrWeek`,
      `MmwrOraclePin::{Absent, Pinned}`, `MmwrOracleTable` pinned against `data/time/mmwr_oracle_2000_2030.toml`
      (11,323 days `2000-01-01..=2030-12-31`, archived CDC `MMWR_Week_overview.pdf` CAS blob). When
      `MmwrOraclePin::Absent`, computed weeks refuse `109 CalendarMismatch(MmwrOracleAbsent)` while source-labelled
      weeks remain accepted. `MmwrWeek::aggregate_to_month` always refuses `102 SupportMismatch`.
    - Contract lifetime allocation (`§8.5`, `102`): `ContractLife`, `ContractEnd`, `RecognitionRule`, `AllocationMethod`,
      `PeriodAllocation` (refuses `102 SupportMismatch` without a registered `RecognitionRule`).
  - `fdcare-core::units::constants` (`crates/fdcare-core/src/constants.rs`, BD-030; `ADR-UNIT-02`, `OPEN-UNIT-1`):
    - Exact rational definitional constants only (`1 ft = 381/1250 m`, `1 lb = 45_359_237/100_000_000 kg`,
      `degC = (degF - 32) * 5/9`, derived `40 degF = 40/9 degC`, `48 degF = 80/9 degC`, `K = degC + 5463/20`),
      backed by curated `registries/constants.toml` (`FMT-CONST-1`) and archived NIST SP 811 CAS blobs under
      `data/constants/cas/`. Zero float literals permitted in code (`scan_rust_source_for_constant_float_literals`).
      `ConstantsRegistry`, `ConstantRow`, `ConstantLaw`, `ConstantReadStatus::{Read, Unread}`: any `Unread` constant
      defaults to no conversion (`104 UnregisteredConversion`). Verified by `audit:constants` (`target/test-logs/constants.jsonl`).
  - `fdcare-core::acts` (BD-008; Determinism class: `Exact`, std-only, `#![forbid(unsafe_code)]`, stable `1.100`):
    - Shared act vocabulary (`§12.4`, `§27.4`, App. H.4, App. J): `ActId`, `HumanId`, `HumanRoleKey`, `RoleSlot`,
      `ActPhase`, `PhaseRecordKind`, phase-typed `ActRef<P>` (`AuthorizedActRef`, `PerformedActRef`, `HumanActRef`),
      sealed `ReservedActKind` trait and all 41 Appendix J zero-sized act marker structs (each with a per-row
      `compile_fail` doctest proving `HumanAct<K>` has no agent-reachable constructor, `INV-P8`), disjoint
      `AgentActionClass` (omitting `U2` and `Reserved`) + `AgentEffect`, `APPENDIX_J_ACT_SPECS`, `ReservedActRow`,
      `InterlockRow`, `ReservedActRegistry`, `ActResolution::{Reserved, Indeterminate}` (deleted/missing row resolves
      `Indeterminate => reserved`, `ADJ-2`), and `ActsRefusal` (`118`, `317`, `318`, `332`, `340`, `341`, `526`, `636`).
  - `fdcare-core::refusal` (BD-028; Determinism class: `Exact`, std-only, `#![forbid(unsafe_code)]`, stable `1.100`):
    - Authoritative typed refusal protocol (`§11.3–§11.5`, App. H.3, App. I, `ADR-GUARD-01`, `ADR-GUARD-02`,
      `ADR-GUARD-05`, `ADJ-14`, X6): `RefusalCode` (`FDCARE-REF-nnn`, zero-panic `parse_canonical`/`parse_flexible`),
      `ExitCode` (`2..=9`, never `0`/`1`), `Locator`, `RegistryRef`, `DocAnchor`, `RefusalBasis` (all eight §11.3
      variants with `From<acts::RefusalBasis>`), `CommandTemplate` (`{program, verb, argv}`; rejects shell metachars
      and prose), `RecoveryClass` (all nine §11.4 variants), `Recovery` (private fields, no public constructor/setter),
      `RaiseContext`, `Refusal` (all fields private, compile-fail proved `E0616`/`E0451`/`E0599`, minted solely via
      `RefusalCatalog::raise`; renders deterministic `FMT-ENV-1` JSON with 21 ordered keys and twelve constant-false
      §S12 flags), `RefusalCatalog` (`embedded_m0()` + `from_toml`, validating 360 active rows, 4 tombstones, 71
      families, zero `exit` fields on rows, non-empty non-`"none"` `fix_hint`, `Terminal` non-rule-changing commands,
      exit-9 `Reconcile`-only, mutual stage pairs `128`/`332` and `262`/`700`, single §33.8 `501..=509` block, X6
      milestone verb gating), `WhyExplanation`, `UnknownCodeRefusal` (`FDCARE-REF-346` exit `2` with nearest valid
      codes), and `render_robot_docs_refusals_json` / `render_robot_docs_exit_codes_json`.
    - `UnitRefusal` (`units`, codes `100..=107`) migrates onto `Refusal` via `to_refusal` / `From<UnitRefusal>`.
  - `fdcare-core::lift::hash` (BD-012; Lift `L-01`, `FD-FSIM-LIFT`, `BitwisePortable`):
    - Lifted `frankensim` `crates/fs-blake3/src/lib.rs` at `09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23` (`identity.rs`
      excluded; authoritative row in `registries/lifts.toml`); `Digest32::blake3` delegates to `lift::hash::hash_bytes`.
  - `fdcare-core::rights` (BD-027 + BD-009 S0 pure data types; extended by BD-036 firewall; std-only, stable `1.100`):
    - Composite rights lattice (`ADR-DATA-06`, NL-7/NL-14): `LicenceLane` (`CoreT0T1`, `OdblT1Sa`, `WonderSuppressed`,
      `InternalT2`), `ShareAlikeLicence`, `LicenceObligation`, `Purpose`, `ExportForm`, `RetentionRule`, `TermsStatus`,
      `ExclusionGround`, `SourceDisposition`, `SourceRights` (`join`, `dominates`, `derived_lane`), `Shape`, `DocRef`.
    - Lineage, crossing contract & maturity scale (`ADR-DATA-07`, `ADR-DATA-13`, `FMT-LINEAGE-1`, `FMT-CROSS-1`):
      `LineageRef`, `InputRole`, `OdblClass`, `LineageNode`, `VerificationStatus` (`SourceInspected < Compiled <
      ContractTested < FaultTested < OperationallyObserved`), `UncertaintyForm`, `CrossingContract`.
    - Snapshot & WONDER edition semantics (`ADR-DATA-09`, `ADR-ATLAS-08`, `ADR-DATA-11`): `FreshnessState` (`Current`,
      `MonthlyBatchPending`, `Stale { silent_days }`), `AccessState` (all 9 §13.4 variants), `AcquisitionId`,
      `SourceEditionId`, `ReliabilityRule`, `NotShownReason`, `CellStatus`, `RateCell` (exact micros per 100k),
      `CodingVersion`, `CellKey`, `WonderCell` (carries `CountCell`, signed `revision`, canonical BLAKE3 `digest`).
    - `rights::source_manifest` owns the single current `FMT-VINTAGE-1` version 2 codec shared by both closures.
      Native captures and the operator aggregate profile retain complete rights, typed access/freshness, capture
      provenance and optional frozen resolver metadata. Version 2 hashes exact JSONL including LF; archived
      BD-009 version 1 retains its original no-LF identity. Strict readers reject unknown/duplicate fields.
    - `rights::vintage` provides the admitted aggregate profile of that codec, source-derived public
      rights/lanes, `capture_key`, strict aggregate CSV `SourceObservation` decoding, and exact SHA-256 plus
      BLAKE3 authentication for content and terms. `ids::Sha256::digest` is a std-only FIPS 180-4 checksum helper;
      BLAKE3 remains the CAS identity. The `aggregate-measurements-v1` adapter carries typed integer microunits
      and valueless suppressed/withdrawn/source-gone states; no outcome category is supplied by ingest.
      WONDER measurements denote counts and require integral observed counts at least ten or valueless suppression;
      counts 1–9, negatives and fractional counts refuse 255; released zero remains observed. Rates require a separate support-count adapter. Its complete
      suppression/no-reidentification/attribution obligations survive canonical reconstruction. Public source
      admission is a fixed subset; T2 never downgrades to public. Source/domain errors 250/252 exit3, corrupt
      crossings251 exit8, and safety/rights255/265 exit7.
    - `rights::assetbase` (BD-043) supplies bounded v1 core CSV and separate ODbL JSONL crossings, `AssetbaseCatalog`,
      `CatalogSource`, `CoreSiteRecord`, `AttributeRef`, `AssetbaseCore`, `AssetbaseOdbl`, and deterministic opaque
      `SiteId`/`OriginId` minting. Core records contain ClaimIds, never caller-assigned knowledge states or values.
      `read_core_rows` and `read_odbl_rows` decode proposed rows for the ingest writer; they are no crossing until built.
      `CatalogSource::from_snapshot` is the one recipe from a source snapshot to its catalog entry, for the writer and
      every reader; it admits nothing by itself.
      A vintage past one artifact's bounds (`MAX_SITES`, `MAX_CONTENT_BYTES`) is a core whose content lists its parts
      (`PARTS_HEADER`, then each part's manifest digest and site count) in place of rows: 2 to `MAX_PARTS` ordinary
      artifacts of one catalog and one producer, in ascending and disjoint ranges of site ids. `build_vintage` divides
      sites, `join` seals a list, and `open_with` verifies every part before it returns a row; `open` refuses a list
      251. Refusals: 235 a changed part or list; 251 one part, an overlap, wrong order, a false count or a list in a
      list; 514 different producers; 701 one site in two parts. `join` refuses
      parts of different source vintages 252; in a list such a part is already another catalog's, 235. A part that is
      not there is the caller's own refusal. An ODbL layer joins the whole vintage by the list's digest.
      `provenance()` of a core, a part or a layer is its `ArtifactProvenance`: the `FMT-LINEAGE-1` node its contract
      names by digest, every input with its licence standing, the joined rights and the lane, computed from the rows and
      the pinned catalog on writing and again on opening. `check_recorded` holds a node read from a store to it: 266 when
      there is none, or when it names other inputs, roles, another class or another transform.
      Opening rehashes manifest, content and catalog, reconstructs the complete `CrossingContract`, and rejects
      noncanonical metadata. Catalog access, terms, rights and lineage are pinned; ODbL geometry is separately
      bound to one core digest and joins only through typed opaque site IDs. Refusals include 235 (digest mismatch),
      253/254 (ODbL taint/non-opaque joins), 250/252 (source/vintage), and 257/260/265 (rights). Version 1 of
      `FMT-ASSETBASE-CORE-1` and `FMT-ASSETBASE-ODBL-1` is frozen (`CORE_SCHEMA_SIGNATURE`, `ODBL_SCHEMA_SIGNATURE`,
      `goldens/formats/`). It is their first version, so there is no `N-1` reader and version 0 refuses 251. Freezing
      the bytes does not activate additional CLI capabilities. `fuzz:assetbase-csv` (unit tests in
      `rights/assetbase/tests.rs`) runs seeded structural mutants of a real core CSV, part list and ODbL JSONL: none
      panics a decoder, every refusal is an assetbase code, and a manifest written for mutated bytes seals them only
      when they are the canonical encoding. Each size bound (content, record, sites, attributes, manifest) refuses 251.
    - `rights::issuer_mirror` (BD-040) is the codec of `FMT-ISSUER-MIRROR-1`: SCI and Carriage figures, each with
      its filing, byte range and digests. `IssuerMirror::build` checks `Parts`, orders them and derives the lineage
      and `CrossingContract`; `open` takes the file and its pinned digest and accepts only bytes that `encode` would
      write. Each published identity is added up again from the rows in exact decimals: `exact`, `last_digit` (one
      unit of the total's last digit, recorded) or `conflicted` (carried, `degraded`). A comparable series has one
      base year and every row repeats it; `history` needs that year named. Refusals: 235 pinned file or rows changed;
      251 shape, version, unknown issuer, period after filing, repeated cell; 261 two bases in a series or a sum, or no
      base named; 144 an identity that does not foot or a residual that is not the one left; 250 no such history; 265
      lane or rights other than public core. Each filing carries its manifest's word on how it was obtained:
      `Captured`, `OperatorProvided` or `Fixture`. `holds_fixtures` is for readers, which take figures from a test's
      filings in Sim and Replay only. A mirror says what was read from a filing's bytes. It does not say who
      published them, and it converts, rounds and fills in nothing. Version 1 is the first, so version 0 refuses 251.
    - `rights::firewall` (BD-036; pure functions, no I/O): `Sensitivity` (App. F.4 `Public < Internal < Tenant <
      Vault`), `LaneLabel` (`SourceRights` + sensitivity + §7.4 tenant set (BD-223) + distribution riders; `join`
      unions tenants and riders, `dominates` also requires the other label's tenants as a subset, `join_labels`),
      `StoragePlacement` (`Lane(LicenceLane)` or `TenantCompartment`), `storage_lane(label, shape)` (first match:
      `Excluded` -> `257`; sensitivity `>= Tenant` -> tenant compartment; `Suppression` on a count table -> `L-SUP`;
      sensitivity `>= Internal` -> `L-INT`; `ShareAlike` -> `L-ODBL`; else `L-CORE`), `matrix_class`, `Flow`
      (sink, encoding, path), `DistributionPolicy` (from `distribution_targets.toml`; closed when empty), `FlowCheck`,
      `FirewallRefusal` (registry code + guard name + id-only detail; `raise` takes name, exit and fix text from the
      embedded refusal registry), `FirewallVerdict`.
    - Flow guards (`FLOW_GUARDS`, first refusal wins; each one condition, one code): `guard_257_excluded_source`,
      `guard_212_pii_fixture`, `guard_213_pii_fa_outbox`, `guard_258_pii_detected`, `guard_259_rider_bound`,
      `guard_253_odbl_cross_layer`, `guard_255_suppressed_cells`, `guard_256_internal_export`,
      `guard_259_distribution_closed`, `guard_260_export_terms`, `guard_254_odbl_join_key_exposed`, `guard_265_purpose_lacking`,
      `guard_265_export_form_lacking`, `guard_265_retention_lacking`, `guard_265_sink_form`,
      `guard_260_terms_unconfirmed`, `guard_260_airlock_bypass`; `evaluate_flow`, `evaluate_flow_with_payload`.
      OPEN-DATA-3 binds source 4.14 to T1 internal use. `SourceRights::for_source` removes every export
      form and binds the internal-use ruling as a digest in the obligation set. Internal terms confirmation
      and drift checks still apply. The obligation survives joins. Unconfirmed export terms independently
      refuse 260 even when closed distribution takes precedence with 259.
      Label-level guards for ingest, derivations and arms B–D: `guard_265_lane_disagreement`,
      `guard_265_label_weakened`, `guard_214_sensitivity_dropped`, `guard_214_tenants_dropped` (BD-223,
      `G-LANE-TENANT-JOIN`), `DERIVATION_GUARDS` / `guard_derivation` (INV-DATA-9 in order `214` sensitivity, `214`
      tenants, `265` rights; first refusal wins), `guard_260_terms_drift`, `guard_254_join_key`
      (`JoinKey::{SiteId, OriginId, Column}`), `guard_255_back_solve` (`CountRelease` of `ReleasedCell`s and
      `ReleasedMargin`s, exact offsets by vintage and full `CellKey`, conservatively shared unresolved keys
      across vintages, bounded integer feasibility for every protected value `0..=9`; fail closed).
    - Payload inspection: `detect_personal_data` (SSN, street address, personal email, labelled markers, personal
      name/address/contact fields, day-precision birth/death dates; returns the pattern name only) and
      `inspect_payload` (bounded JSON or `key=value` text: personal data -> `212`/`213`/`258` by sink, `osm*` keys ->
      `254`, suppression-labelled counts `1..=9` or a non-`{0, 9}` `Suppressed` cell -> `255`, declared lane/export
      form/purpose/obligations the label lacks -> `265`, unconfirmed terms -> `260`).
    - GATE-DATA-01 arm A: `arm_a_label(class)` (App. F.2 R-01, R-03, R-06, R-08, an `Excluded` source, R-01 at `Vault`,
      R-01 with a rider), `observe_arm_a_cell`, `evaluate_arm_a(matrix, policy)` -> `ArmAReport` (`ArmACellRecord`
      per cell, `ArmASummary`, canonical JSONL via `to_jsonl`).
    - `rights::label_classes` (BD-223; pure, the matrix is passed in): `LABEL_CLASSES` (App. F.2 R-01..R-12 as
      data, plus each class's §7.4 tenant set, non-empty only for R-11), `LabelClass::label`, `default_label` (R-01's
      components), `LabelComponent` (`sensitivity`, `tenants`, each obligation, `purposes`, `export`, `retention`,
      `terms`; `drop_from`, `expected_code`), `non_default_components`. Arm B: `component_rules(class)` (per
      component value: a `lane_sink_matrix.toml` lane row, a cited forbidden-flow list, or unrestricted, each with
      its plan source; `PURPOSE_REQUIREMENTS`), `expected_forbidding` (the meet), `observe_arm_b_cell`,
      `evaluate_arm_b(matrix, policy)` -> `ArmBReport` (class records, 384 cell records, `ArmBSummary`, JSONL).
      Arm C: `derivation_refusals`, `observe_arm_c_mutant`, `evaluate_arm_c()` -> `ArmCReport` (identity controls,
      mutant records with dropped component, expected and observed code, `ArmCSummary`, JSONL).
    - `rights::lineage` (BD-223; pure): `classify_lineage(&[LineageInput])` (ODbL rules 3 and 5: an ODbL input in
      a selection, dedup, entity-match, coordinate, value or routing role -> `DerivativeDatabase`; a key-only join
      over keys minted from an ODbL node -> `DerivativeDatabase`, over non-ODbL keys -> `CollectiveComponent`,
      unknown key origin -> `RulingPending`; rendering an ODbL input -> `ProducedWork`; uncertain inputs ->
      `RulingPending`), `guard_266_lineage(LineageArtifact)` (`G-LINEAGE`), `guard_267_public_use(PublicUse)`
      (`G-LINEAGE-BUNDLE`, `OdblReleaseBundle`), `route_overture(rows, theme, release, shape)` (`OvertureTheme`,
      `OvertureTermsRow`), arm D: `arm_d_fixtures`, `arm_d_record`, `evaluate_arm_d()` -> `ArmDReport`, and
      `evaluate_arm_d_over(&[ArmDFixture])`, the same evaluation over given fixtures.
    - `FMT-LINEAGE-1` codec (fdc-97uu; frozen at version 1, which has no `N-1` version; `Exact`):
      `FMT_LINEAGE_1_DOMAIN`, `FMT_LINEAGE_1_VERSION`, `InputRole::from_tag`, `OdblClass::decode_canonical`,
      `LineageNode::to_canonical_bytes`, `LineageNode::decode_canonical` (the exact inverse of `encode_canonical`),
      `LineageDecodeError` (truncation, a bad or other-version domain, an input count the remaining bytes cannot
      hold, refused before allocation, an unknown role or class tag, trailing bytes).
    - `rights::terms` (fdc-97uu; `FMT-TERMS-1` frozen at version 1 with an `N-1` header reader; pure,
      `BitwisePortable` text): `TermsRow` (plan §32.4), `TermsDocument` (`new`, `rows`, `to_canonical_toml`,
      `to_v0_toml_for_compat_test`, `decode_canonical`, `decode_with_compat`), `TermsWireVersion`, `TermsError`,
      `FMT_TERMS_1_SCHEMA`, `FMT_TERMS_1_FORMAT`, `FMT_TERMS_0_SCHEMA`, `FMT_TERMS_0_FORMAT`,
      `FMT_TERMS_1_SCHEMA_SIGNATURE`, `MAX_TERMS_FIELD_LEN`; strict decode over `registry::parse_toml`.
- **Remaining shell modules (populated by later M0 beads):** none in `rights`. (`lift` L-01..L-04 by BD-012/BD-022;
  `units` and `money` by BD-025; `refusal` by BD-028; `units::constants` and `MmwrWeek` by BD-030.)
- **Determinism class:** `Exact` / `BitwisePortable` for all S0 pure types and lifts (ADR-DET-01); zero clock/entropy reads.

## Invariants and Guards

- **INV-P2:** No numeric quantity without units, support, as-of time, and evidence class.
- **INV-P5 / INV-CX-2:** Pure functions only; zero I/O, zero ambient clock, zero `asupersync` dependency.
- **INV-P10 / INV-ID-1:** No identifier derived from decedent or family names, addresses, or day-precision birth dates.
- **INV-ID-2:** Cross-tenant `TenantDecedentKey` joins require a complete `TransferReceipt` (non-empty `UnitHandoff`s,
  both tag digests non-optional, distinct opposite-sided custody legs); `TenantPartyKey` crosses no tenant (`246`);
  `WorldDecedentKey` is sealer-only and never printable or indexable outside the sealer.
- **INV-ID-3:** ODbL-lane joins use opaque `SiteId` / `OriginId` only; no `osm_id` field exists in S0.
- **INV-ID-4:** Persistent pseudonymous keys (`TenantDecedentKey`, `TenantPartyKey`, `RemainsUnitId`, `TagDigest`,
  `CaseId`) carry `ProtectedLabel` and require a protected label, purpose, and retention in the ledger.
- **INV-ID-5:** Every subject validates against its row's `SubjectSpec` (kind, cardinality, max, scope, sorted BLAKE3
  member digest) before any phase is minted (`341`).
- **INV-SUP-2:** WONDER suppressed cells are stored as `Suppressed { lo: 0, hi: 9 }` and aggregate strictly as
  intervals; `MissingShutdown` poisons sums; no point conversion exists in S0.
- **INV-TIME-1:** `DcInstant` arithmetic is exact and checked; no floating-point time enters stamps, ordering, or
  digests; records in different cells are ordered by `AnchorCut` anchors, never wall clocks.
- **INV-TIME-2:** `as_of_decision(t, anchor)` never returns a record with `available > t`, even when `valid <= t`;
  paper outage re-entry keeps original time in `collected` and entry time in `recorded`; lags schedule work and never
  fill `available`.
- **INV-TIME-3:** Legal clocks evaluate per decedent at one atomic cut under every reading the edition leaves open;
  `Limit` binds at the earlier reading from the earliest plausible anchor, `MinimumWait` at the later reading from the
  latest plausible anchor (`ADR-TIME-03`); missing edition semantics, missing cutoff comparators, or gapped
  refrigeration evidence (`NL-16`) yield `Indeterminate`.
- **INV-DATA-1 / App. H.9 (`LaneSinkMatrix`):** `registries/lane_sink_matrix.toml` enumerates all `7 × 8 × 2 × 2 = 224`
  `(class, sink, encoding, path)` cells explicitly with zero wildcards, zero duplicates, and zero defaults to allowed;
  `L-BAN`, `RiderBound`, `PII`, `L-SUP` raw, `L-INT` raw, and `plan_gap = true` cells are never `Allowed`; every
  `Allowed` cell names an existing positive-control fixture; `LaneSinkMatrix::evaluate` fails closed.
- **G-LANE firewall (BD-036, `rights::firewall`):** verdicts are computed from the label's components and the flow
  axes only; no guard reads `lane_sink_matrix.toml` or its `verdict`/`refusal` fields (`LaneSinkMatrix::evaluate`
  is a lookup and is not a guard). `evaluate_arm_a` reads the matrix only to compare afterwards and to fetch an
  allowed flow's positive-control payload by key. Precedence: `257`, PII (`212`/`213`/`258`), rider `259`,
  share-alike `253`, suppression `255`, no-redistribution `256`, closed distribution `259`, join key `254`,
  purpose/export/retention/sink form `265`, terms `260`; else allowed.
- **INV-DATA-1/2/3/5/7/9 as guards:** share-alike bytes never reach a fixture, upstream patch, log or error text
  (`253`) and leave with native keys nowhere (`254`); suppressed counts leave only as the release view and no
  published margins narrow a protected cell's program support `[0, 9]` (`255`); `NoRedistribution` data leave only as moments read by an agent
  conduit (`256`); personal data reach no sink (`212`/`213`/`258`); a derived label never drops an obligation,
  retention rule or rider or widens a purpose or export form (`265`), and never lowers sensitivity or narrows the
  tenant set below the join of its inputs (`214`).
- **Bounded suppression proof (ADR-SUP-02, INV-DATA-3, ADR-DEMAND-05 / INV-DEMAND-2):** the program interval is
  `[0, 9]` even when a source reports zero explicitly. A release passes only if every integer in that interval
  remains feasible for every protected cell after combining all supplied margins; merely retaining two possible
  values is insufficient. An exact occurrence of a protected full `CellKey` anywhere in the supplied history
  refuses, including a different vintage and releases without margins. Exact counts and margin totals `1..=9`
  refuse; exact zero remains admissible. Unknown or shutdown cells are nonnegative unknowns, never assumed zero.
  Each exact offset belongs to its own vintage; revisions never discard a published margin. The existing
  release contract conservatively couples unresolved members by full `CellKey` across vintages. Different
  periods or strata remain distinct. Conflicting observations within one vintage and repeated members within
  a margin refuse; identical repeated facts are harmless. All source `u64` counts are handled with checked
  `i128` arithmetic. Limits are 16,384 cells, 4,096 margins, 65,536 member references, 128 unresolved variables,
  4,096 bytes per nonempty key field, and 2 MiB of key bytes including repeated references. The complete proof
  shares 200,000 search nodes and 4,000,000 domain/constraint work units; exhaustion refuses `255`, never allows.
  Bounded inputs and at most 128 branch levels bound auxiliary allocation and stack depth. Positive controls
  include fully protected complementary sums, consistent changed-vintage offsets and full-range `u64` totals.
- **GATE-DATA-01 arm B (BD-223):** a cell's expected verdict is the meet of its class's component rules (allowed iff
  no component forbids the flow); the expected side never calls a guard, and lane rows are read from
  `lane_sink_matrix.toml`, never edited to fit. The observed side is `evaluate_flow`. Pass = 384 cells, 0 escapes,
  0 false refusals, every observed code named by a forbidding component, every refusal exit 7, every class's table
  lane equal to `storage_lane`, and the meet has both allowed and forbidden cells.
- **GATE-DATA-01 arm C (BD-223):** mutants are derived from the class labels (`non_default_components`, compared
  with `default_label`); the derived total must equal 47. Each mutant is a derivation of its catalog label and must
  refuse through `DERIVATION_GUARDS` with its INV-DATA-9 code (`214` for sensitivity and tenants, `265` for every
  rights component) by exactly one guard; each identity derivation must pass.
- **INV-DATA-10 / ODbL rules 1, 3–5 (BD-223, `rights::lineage`):** the ODbL class is recomputed from the inputs and
  roles, never trusted from the node; a derivative (or `RulingPending`) artifact must be tagged in its node and its
  label (`ShareAlike`) and never placed in `L-CORE` (`266`); its public use, or that of a Produced Work from it,
  needs the complete FMT-RELEASE-1 bundle for the same database (`267`); an Overture theme x release without an
  admitted FMT-TERMS-1 row is held (`260`).
- **FMT-LINEAGE-1 / FMT-TERMS-1 codecs (fdc-97uu):** each decoder is the exact inverse of its encoder (an accepted
  lineage byte string re-encodes to itself; a decoded terms document re-renders to its canonical text). Lineage
  inputs are positional, so order and repetition are part of the content address and are never normalized; terms
  obligations and rows are sets in canonical order, so unsorted or repeated entries are refused, as are unknown or
  missing keys, non-lowercase hex and the `N-1` header unless the caller accepts it.
- **Layer invariant (§30.5):** `fdcare-core` has zero Cargo dependencies (`unit:xtask::workspace`, GATE-LAYER-01).
- **Pin policy P-5:** No `#![feature(...)]` attributes.

## Refusals with Exit and Fix

- `FDCARE-REF-100` (`UnregisteredUnit`, exit 3): cross-basis, currency, or unregistered unit mismatch; fix:
  `fdcare units dialect show <src>`.
- `FDCARE-REF-102` (`SupportMismatch`, exit 3): incompatible temporal supports (`MmwrWeek -> Month` is Never) or
  `ContractLife` allocated to calendar periods without a registered `RecognitionRule`; fix: `fdcare support check …`.
- `FDCARE-REF-104` (`UnregisteredConversion`, exit 3): ad-hoc conversion factor, card outside its validity box, float
  literal in `registries/constants.toml`, or `Unread` definitional constant (`OPEN-UNIT-1` default: no conversion);
  fix: `fdcare units cards`.
- `FDCARE-REF-108` (`AvailabilityLookahead`, exit 3): record with `available > t_dec` offered to an as-of decision cut;
  fix: `re-run --as-of`.
- `FDCARE-REF-109` (`CalendarMismatch`, exit 3): nonexistent spring-gap local stamp, ambiguous fall-fold stamp without
  offset, unknown zone, invalid date/time/interval, non-divisor `YearFraction` denominator, holiday calendar mismatch,
  computed MMWR week with absent or mismatched CDC oracle digest (`OPEN-TIME-1`), invalid MMWR week number, or checked
  arithmetic overflow; fix: `fdcare calendar show --site S`.
- `FDCARE-REF-241` (`DeterminismClassInsufficient`, exit 3): registered kernel determinism class weaker than required
  or `ThreadVariant`; fix: `re-run in the required class, or use stored outputs`.
- `FDCARE-REF-242` (`KernelUnregistered`, exit 3): kernel id absent from `registries/kernels.toml` or cites an
  unregistered lift closure; fix: `add the registries/kernels.toml row by bead`.
- `FDCARE-REF-246` (`KeySpaceMismatch`, exit 3): cross-key-space join without `TransferReceipt`; fix:
  `fdcare key show <id>`.
- `FDCARE-REF-212` (`PiiInSharedFixture`, exit 7): vault-sensitivity data or a personal-data pattern flowing into a
  shared fixture (`rights::firewall`); fix: `replace the value with a synthetic id; personal data never enter a
  fixture`.
- `FDCARE-REF-213` (`PiiToFa`, exit 7): vault-sensitivity data or a personal-data pattern flowing into the FA
  outbox; fix: `the manifest carries institutions and digests only; personal data stay in the vault`.
- `FDCARE-REF-214` (`ConfidentialityJoinViolated`, exit 7): a derived label whose sensitivity is below the join of
  its inputs (`guard_214_sensitivity_dropped`) or whose tenant set omits a tenant of an input
  (`guard_214_tenants_dropped`; arm C's sensitivity and tenant mutants); fix: ``the label is derived as the join
  (NL-7), never set; `claim why <id>` ``.
- `FDCARE-REF-253` (`OdblCrossLayerTaint`, exit 7): ODbL data crossing into `L-CORE`, fixtures, or untagged sinks;
  fix: `` `fdcare data snapshot --lane odbl --source <id>` ``.
- `FDCARE-REF-254` (`OdblJoinKeyViolation`, exit 7): raw `osm_id`/ODbL key crossing out of `AssetbaseOdbl`; fix:
  `` Remap via opaque `SiteId`/`OriginId` ``.
- `FDCARE-REF-255` (`WonderSuppressionViolation`, exit 7): noncanonical WONDER suppression; raw exact count or
  released margin total `1..=9`; exact disclosure or any narrowing of a protected program interval; inconsistent,
  ambiguous or unprovable release constraints; or `L-SUP` raw matrix cell. Fix: retain
  `Suppressed { lo: 0, hi: 9 }` and withhold any margins whose combined complete-support proof fails.
- `FDCARE-REF-256` (`InternalT2ExportBlocked`, exit 7): raw or unapproved `L-INT` export; fix:
  `Export approved aggregate moments only`.
- `FDCARE-REF-257` (`ExcludedT3SourceBlocked`, exit 7): `L-BAN` excluded T3 source on any sink; fix:
  `` Drop T3 source; inspect `fdcare data gaps` ``.
- `FDCARE-REF-258` (`PiiDetectedAtIngest`, exit 7): personal data (`PII`) at ingest or non-fixture/FA sinks; fix:
  `` Run `G-PII-INGEST` pre-persistence strip ``.
- `FDCARE-REF-259` (`DistributionRiderBlocked`, exit 7): `RiderBound` or external `public_release`/`upstream_patch`
  flow while ODR-07 holds internal-only through M4; fix: `Keep internal (ODR-07: internal through M4)`.
- `FDCARE-REF-260` (`UnlicensedSourceQuarantined`, exit 7): unverified ingest path or unconfirmed source terms; fix:
  `Confirm or re-read terms`.
- `FDCARE-REF-265` (`RightsLabelWeakened`, exit 7): flow needing a purpose, export form or retention the label
  lacks, or a form the sink does not admit; stored lane disagreeing with `storage_lane`; derived label weaker than
  the join of its inputs (arm C's obligation, purpose, export, retention and terms mutants); payload declaring a
  lane, export form, purpose or obligation set the label lacks; or a missing matrix cell; fix:
  `` `fdcare data rights show --artifact <digest>` ``.
- `FDCARE-REF-266` (`OdblLineageMissing`, exit 7): an artifact with no FMT-LINEAGE-1 node, a node naming other
  inputs or roles or recording another ODbL class than the inputs compute (untagged), a derivative or
  `RulingPending` artifact whose label lacks `ShareAlike`, or one placed in `L-CORE` (`guard_266_lineage`); fix:
  ``Record the FMT-LINEAGE-1 node; `data rights show` ``.
- `FDCARE-REF-267` (`OdblReleaseBundleMissing`, exit 7): public use of a Derivative Database (or `RulingPending`
  artifact) or of a Produced Work from one without its bundle, with a bundle for another database, missing an owed
  attribution, or (Produced Work) missing the produced-work notice (`guard_267_public_use`); fix:
  `` `fdcare data release plan --odbl-bundle` ``.
- `FDCARE-REF-346` (`Unknown verb, flag or id`, exit 2): unknown or malformed refusal code passed to `why`; fix:
  `edit-distance-1 non-mutating command` (names nearest valid codes).
- `FDCARE-REF-341` (`SubjectSpec` mismatch, exit 7): wrong subject kind, cardinality, max, scope, duplicate/empty
  members, or mismatched sorted member digest; fix: supply a `SubjectId` and member list matching the row's
  `SubjectSpec`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempted to perform a reserved or indeterminate human act;
  fix: `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-318` (`SoD violation`, exit 7): same `HumanId` assigned to separated `distinct_person_groups` slots;
  fix: `an independent role acts (§27.10)`.
- `FDCARE-REF-636` (`MissingPersonaAdapter`, exit 3): reserved-act row lacks a declared persona class; fix:
  `the act stays reserved`.
- `FDCARE-REF-512` (`BannedDependency`, exit 8): any external or rider dependency added to S0; fix: `its airlock row`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): any dependency from S0 to a higher layer; fix: `move the type down`.
- `FDCARE-REF-527` (`LiftDrift`, exit 8): any in-place edit to a lifted file under `lift`; fix:
  `a new lift row or analogue`.

## No-Claims

- S0 provides data representations and exact conversions/refusals only; it makes no claim of legal compliance,
  identity verification, custody attestation, disposition authorization, remains release, trust funding, care-fund
  adequacy, consumer disclosure, legal requirement, inventory saleability, financial statement, or execution
  authorization (§S12).
- Never converts a `Suppressed` count cell into a point estimate.
- `rights::firewall` arm A checks one representative App. F.2 label per class against the 224 labelled cells. For
  the 42 `plan_gap` cells the guards encode the matrix's recorded gap rationale, not a fixed plan rule.
- Arms B–D (BD-223) check synthetic labels and fixtures built from App. F.2 and §32.9, not live sources. Arm B's
  component rules are the plan's per-lane and per-component rules as cited in `component_rules`; where a component
  has no sink rule of its own it is `Unrestricted` with the reason cited, so the meet is only as strong as the
  lane rows and cited lists. Arm C's codes follow INV-DATA-9 with the owner ruling (sensitivity and tenants `214`,
  rights `265`), not §32.9's "each refuses 265". The tenant set is the label component only: reader clearance
  (`348`) is not modelled here. `classify_lineage` is only as accurate as the roles and licence standing recorded
  for each input; `route_overture` covers the six themes the plan classes and holds any other theme or release.
  None of this claims an ODbL ruling, a terms reading or a release.
  `detect_personal_data` is pattern-based and does not prove a payload free of personal data;
  `guard_255_back_solve` covers only the supplied complete release history and declared linear member relations.
  It does not infer geographic or query overlap, authenticate declared relationships, discover external auxiliary
  data, select a publication view or grant release authority. Native WONDER replay does not supply this missing
  publication proof; the CLI's conservative whole-lane numeric withholding remains in force.
- Never claims a displayed temperature proves a legal bound, never treats an unread constant as convertible
  (`OPEN-UNIT-1`), never computes MMWR weeks without a pinned oracle digest (`OPEN-TIME-1`), and never aggregates
  MMWR weeks into calendar months (`102`).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31` and stable `1.100`).
- **Consume rows:** None (zero external dependencies).
- **Pinned data rows:**
  - `FD-TZDATA-00` (IANA tzdata `2026f`, `data/time/tzdata_us_ca.toml`, 15 US/CA zones; zero OS tz lookup).
  - `registries/constants.toml` (`FMT-CONST-1`, `OPEN-UNIT-1`: 4 exact rational definitional constants backed by NIST SP 811 CAS blobs under `data/constants/cas/`).
  - `data/time/mmwr_oracle_2000_2030.toml` (`CDC-MMWR-2000-2030`, `OPEN-TIME-1`: 11,323 days `2000-01-01..=2030-12-31`, backed by archived CDC NNDSS `MMWR_Week_overview.pdf` CAS blob).
- **Lifts (added in later M0 beads, never edited in place per INV-SCOPE-3):**
  - `L-01` (`FD-FSIM-LIFT`): `fs-blake3/src/lib.rs` -> `fdcare-core::lift::hash`
  - `L-02` (`FD-FSIM-LIFT`): `fs-math/src/{det,det/extended,dd,eft,payne}.rs` -> `fdcare-core::lift::det`
  - `L-03` (`FD-FSIM-LIFT`): `fs-rand/src/philox.rs` -> `fdcare-core::lift::philox`
  - `L-04` (`FD-FSIM-LIFT`): `fs-eproc/src/{lib,bernoulli,hardening}.rs` -> `fdcare-core::lift::eproc`

## Verbs and Gates

- **Verbs:** None directly (library crate consumed by CLI verbs via higher layers).
- **Gates & Audits:** `GATE-TOOLCHAIN-01` (nightly workspace check + stable `1.100` S0 check), `GATE-LAYER-01`,
  `GATE-CONTRACT-01`, `GATE-REG-01` (`refusals.toml` / `robot-docs` / App. I / plan tables both ways), `GATE-UNIT-01`,
  `GATE-TIME-01` (incl. MMWR clause), `GATE-RESERVED-01`, `GATE-SCALAR-01`, `GATE-LIFT-01`, `GATE-DATA-01` Arm A
  (`golden:lane-sink-matrix`; the 224 cells evaluated through the real guards by `rights::firewall::evaluate_arm_a`,
  run by `xtask verify-firewall --matrix arm-a` and `e2e:firewall-arm-a`), `GATE-DATA-01` Arms B, C, D (BD-223;
  `rights::label_classes::evaluate_arm_b` / `evaluate_arm_c` and `rights::lineage::evaluate_arm_d`, run by
  `xtask verify-firewall --matrix arm-b|arm-c|arm-d` and `e2e:firewall-arms-bcd`), `audit:constants` (`planning/audits/constants-2026-11-30.md`,
  `target/test-logs/constants.jsonl`).

## Ingest source-closure fingerprint

`rights::closure` accepts complete repository-relative path/byte pairs and returns a domain-separated
BLAKE3 v2 source fingerprint. Inputs cover the ingest workspace and lockfile, linked S0 source tree,
inherited workspace manifest/toolchain, and licence. Order and target artifacts do not affect the
digest; duplicate paths, ambiguous paths and missing required inputs are errors. The codec performs
no I/O. It does not attest an executable, witness a build, or admit an airlock.

## Split or Retirement Condition

- **Permanent spine crate:** Never retired. No split is planned; if any module requires non-std dependencies, that
  dependency belongs in a higher layer (`K`, `S1`, `E`), never in `fdcare-core`.


### BD-047 source-watch bindings

`registry::source_watch` parses bounded `fdcare.law_sources/1` source/topic rows for both the
isolated ingest closure and law diagnostics. Source IDs and URLs are a bijection; each source/topic
pair has one positive cadence. Unknown fields, ambiguous IDs, credential-bearing/non-HTTPS URLs,
and oversized registries fail closed. `source_identity()` domain-separates the source ID and exact
URL; changing a cadence does not change previously archived bytes' identity. Rows confer neither
terms confirmation nor legal verification. Unit tests cover shared sources, cadence and URL changes,
ambiguous bindings, invalid cadences, duplicate fields and input bounds.
