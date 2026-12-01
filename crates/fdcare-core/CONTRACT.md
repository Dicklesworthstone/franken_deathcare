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
    - `rights::vintage` provides canonical `SourceManifest` (`FMT-VINTAGE-1`, version 1), source-derived public
      rights/lanes, `capture_key`, strict aggregate CSV `SourceObservation` decoding, and exact SHA-256 plus
      BLAKE3 authentication for content and terms. `ids::Sha256::digest` is a std-only FIPS 180-4 checksum helper;
      BLAKE3 remains the CAS identity. The `aggregate-measurements-v1` adapter carries typed integer microunits
      and valueless suppressed/withdrawn/source-gone states; no outcome category is supplied by ingest.
      WONDER measurements denote counts and require integral observed counts at least ten or valueless suppression;
      counts 0–9, negatives and fractional counts refuse 255. Rates require a separate support-count adapter. Its complete
      suppression/no-reidentification/attribution obligations survive canonical reconstruction. Public source
      admission is a fixed subset; T2 never downgrades to public. Source/domain errors 250/252 exit3, corrupt
      crossings251 exit8, and safety/rights255/265 exit7.
- **Remaining shell modules (populated by later M0 beads):** `fdcare-core::rights` lane-sink firewall derivation
  `storage_lane(label, shape)` (BD-036). (`lift` L-01..L-04 by BD-012/BD-022; `units` and `money` by BD-025; `refusal`
  by BD-028; `units::constants` and `MmwrWeek` by BD-030.)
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
- `FDCARE-REF-253` (`OdblCrossLayerTaint`, exit 7): ODbL data crossing into `L-CORE`, fixtures, or untagged sinks;
  fix: `` `fdcare data snapshot --lane odbl --source <id>` ``.
- `FDCARE-REF-254` (`OdblJoinKeyViolation`, exit 7): raw `osm_id`/ODbL key crossing out of `AssetbaseOdbl`; fix:
  `` Remap via opaque `SiteId`/`OriginId` ``.
- `FDCARE-REF-255` (`WonderSuppressionViolation`, exit 7): WONDER suppressed cell with `lo > hi` or `hi > 9`, or raw
  `Observed(1..=9)` on release check / `L-SUP` raw matrix cell; fix: `` Emit `Suppressed { lo: 0, hi: 9 }` ``.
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
- `FDCARE-REF-265` (`RightsLabelWeakened`, exit 7): flow lacking label purpose/export form or missing matrix cell;
  fix: `` `fdcare data rights show --artifact <digest>` ``.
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
  (`golden:lane-sink-matrix`), `audit:constants` (`planning/audits/constants-2026-11-30.md`,
  `target/test-logs/constants.jsonl`).

## Split or Retirement Condition

- **Permanent spine crate:** Never retired. No split is planned; if any module requires non-std dependencies, that
  dependency belongs in a higher layer (`K`, `S1`, `E`), never in `fdcare-core`.
