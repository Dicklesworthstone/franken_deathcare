# CONTRACT — `fdcare-ledger`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Append-only register storage abstraction, BLAKE3 hash chains, content-addressed object store
  (`FMT-CAS-1` 4 MiB fanout-16 Merkle tree, root last), multi-segment rotation & epoch handovers, cross-cell
  operation journal (`CELL-OPJ`, `FMT-OPJ-1`), high-water witnesses & recovery quarantine, deterministic replay,
  register-before-resolve forecast guards, and vintage tape (plan §10, §12).
- **Layer:** `S1` (plan §30.5). Depends only on `fdcare-core` (S0) and `fdcare-claim` (K); all physical I/O passes
  exclusively through a `Store` trait implemented in layer E (`fdcare-runtime`). `#![forbid(unsafe_code)]`, zero
  `serde`, zero `asupersync`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; populated by BD-012, BD-031, BD-032, BD-033, BD-034, BD-037, BD-042, BD-220).

## Owns and Does Not Own

- **Owns:** `cas`, `cert`, `formats`, `ledger`, `witness`, `replay`, `scalar`, `score`, `forecast`, `tape`, `tape_faults` (spine §S9, §12.3–§12.4).
- **Does not own:** Direct OS filesystem/socket I/O (`fdcare-runtime` implements `Store`), async runtime
  (`fdcare-runtime`), domain world rules (`fdcare-world`, `fdcare-law`), sealed truth (`fdcare-sealer`, `CELL-GYM`),
  or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Implemented S1 modules (BD-012 + BD-031, Determinism class: `Exact` / `BitwisePortable`, hand-written
  little-endian codecs, zero `serde`, ADR-LEDGER-03):**
  - `fdcare-ledger::cas`:
    - `FMT-CAS-1` chunked content-addressed store: `CAS_CHUNK_SIZE = 4 MiB`, `CAS_MERKLE_FANOUT = 16`,
      `FMT_CAS_MAGIC = b"FDCS"`, `FMT_CAS_VERSION = 1` (`N = 1`, `N - 1 = 0`), `CasObject { root: Digest32, chunks: Vec<Digest32> }`,
      `CasManifest` (root encoded and persisted strictly last), `compute_merkle_root`, `merkle_tree_height`,
      `put_cas_chunked`, `put_cas_chunked_with_size` (dedup by BLAKE3 digest), `read_cas_verified`,
      `verify_stored_cas_body` (streaming chunk-by-chunk + total-size verification; mismatch refuses `235`),
      `expand_pinned_cas_closure`, `gc_unpinned_cas` (`CasGcReport`; objects reachable from committed heads
      stay pinned).
    - Duplicate-root publication reestablishes `fsync_cas` after exact-byte verification before
      returning a deduplication receipt;
      barrier failures propagate and read-only adapters cannot claim a successful publication.
    - `BoundedCasReader` and `read_cas_verified_bounded` add caller-specific payload/chunk budgets
      without changing `Store`, general CAS readers, or persisted formats. The storage boundary
      refuses known oversized bodies before allocation/read, permitting one growth-detection byte.
      The verifier bounds the root/manifest read, rejects declared totals and chunk counts before
      traversal, and gives each chunk only the remaining declared byte allowance before hashing.
      `BoundedCasReadError::LimitExceeded` distinguishes resource refusal from preserved ledger
      errors; missing objects, altered digests, wrong roots and short actual totals still refuse.
    - `DocRef` (`Stored`, `ReferenceOnly`, `TenantVault`) with `Url`, `DataShape`, `DerivedLane`, and
      `storage_lane` (deriving `LicenceLane` strictly from S0 `SourceRights`; T3 excluded refuses `257`;
      `DerivedLane` inner field private so writers cannot set `lane`).
    - Raw CAS helpers & guards: `compute_cas_digest`, `verify_cas_bytes`, `CasObjectMeta`,
      `scan_for_direct_identifiers` (`215 PiiInRegister`), `ProtectionLabel`, `RetentionClass`,
      `MetadataContract`, `MetadataLabelFailure`, `validate_metadata_contract`,
      `body_carries_pseudonymous_markers` (`216 MetadataUnlabelled`).
  - `fdcare-ledger::ledger`:
    - `FMT-LEDGER-1` canonical formats: `CellId` (all §12.3 non-sealed cells; `CELL-GYM` unrepresentable and
      refused on parse/decode per `INV-LEDGER-3`), `RecordKind`, `TimeEvidence`, `RecordTime`, `LedgerRecord`,
      `record_bytes_digest`, `SegmentHeader { magic: b"FDLG", version, cell, epoch }` (`N = 2`, `N - 1 = 1`),
      `Frame` (`len <= 16 MiB`, RFC 3720 CRC-32C framing only), `Tag`, `CellMacKey` (redacted `Debug`, kept
      outside segment files), `CommittedHead` (keyed BLAKE3 MAC), `EpochHandover` (keyed BLAKE3 MAC authorizing
      new writer epoch and fencing stale epochs), `Anchor` (`FMT-ANCHOR-1`, `FMT_ANCHOR_MAGIC = b"FDAN"`, `N = 1`,
      `N - 1 = 0`, bounded `MAX_ANCHOR_ENTRIES = 64`).
    - Register-before-resolve payloads (`INV-P4`): `RegistrationPayload` (`b"FDRG"`) and `ResolutionPayload`
      (`b"FDRS"`), enforced directly on `LedgerWriter::append` and `append_supersede` (`220`, `221`, `230`).
    - `FMT-OPJ-1` (`b"FDOP"`, `N = 1`, `N - 1 = 0`) cross-cell operation journal & commit sequencer (`ADR-LEDGER-07`, `INV-LEDGER-7`):
      `OperationId`, `InvariantScopeId`, `BudgetLeaseId`, `CommitDecision`, `OperationJournalEntry` in `CELL-OPJ`,
      `PlannedCellWrite`, `PlannedOpEnvelope`, `BudgetSequencer`, `CommitSequencer` (`snapshot_read_vector`,
      `submit`, `submit_with_crash_after_publishes`, `recover_and_republish`).
      Recovery preserves each planned occurrence, including identical bodies, by checking ordered
      per-cell publication prefixes and exact owning-operation membership before appending missing writes.
      Prior-operation dependencies do not transfer ownership; conflicts, reordering and excess writes refuse.
      Submission and recovery hold the journal writer from verified decision lookup and read validation
      through dependent publication. A committed operation binds the ordered write bodies, cells, kinds,
      dependencies, times, metadata, scopes, budget lease and read cells. The sequencer adds a reserved
      `fdcare:op-owner:v1:` scope for world and tenant, including the named world where the store supplies it.
      `RegisterLedgerEngine::reader` uses `LedgerReader::for_tenant` to check the store identity
      before reading a named partition. Register snapshots and replay check each visible journal
      owner against that same binding, including in stores without a named partition. An owner
      that differs, occurs twice or precedes another scope refuses 231. A different world kind
      refuses 244. A later owner mismatch cannot invalidate the earlier authenticated cut.
      The existing FMT-OPJ-1 encoding is unchanged. A legacy entry without that scope cannot grant a retry.
      Exact retransmission or a refresh of the same complete read vector returns the original verified
      receipt and historical heads without another posting. Different terms, mixed cuts, an occupied
      writer or unfinished publication refuse 231. Recover the latter before resubmitting. A precommit
      refusal leaves the identity available. Conflicting retained decisions refuse 235 and rollback
      quarantine refuses 233 even for previously successful submissions. The register engine preserves
      occurrence order within each cell and uses canonical cross-cell order for preview and persistence.
      Before a new decision the sequencer checks the publication order against committed
      prefixes and earlier occurrences in the same batch. A missing or forward dependency
      refuses 232 before any body is staged. A stale target epoch or an epoch without
      its required handover refuses 231 before verification can quarantine a healthy cell.
      Preflight verifies the committed bodies and transitive dependencies of declared reads,
      existing targets and referenced evidence, including targets written outside the journal.
      A damaged source is quarantined before a new journal entry or any missing publication.
      Direct writes and sequenced writes share
      forecast registration, resolution and amendment checks. Recovery checks all remaining
      bodies and dependencies before publishing the first missing occurrence. Receipts close
      over the transitive dependencies of each visible prefix at the required sequences.
      Retry and recovery also authenticate each committed decision's original read
      versions and their dependencies, even for cells that were never written. A read
      of a newer sequence than a published dependency does not enlarge that publication's
      anchor. Later writes to an evidence cell leave the original receipt unchanged.
      A journal read must identify the immediately preceding head, including a refused
      decision. Even a refusal witnesses its reads under the journal lease. A damaged
      read or transitive source is quarantined before recording that refusal. Later
      decisions cannot precede those heads, although a corrected request may reuse
      the refused ID. A refusal retains the proposed targets and digests, issues
      no publications and cannot name the journal as a target. Verify ownership
      on the proposed cells and on first use of a new target, even when the
      journal has never committed a write there. Inspection alone neither
      discards a direct writer's tail nor adds its head to the recovery anchor.
      Each publication must advance its cell beyond the observed
      sequence. Each decision's reads must agree with the transitive dependencies of
      every record in the observed prefixes. An implied version binds subsequent
      decisions even when only a refusal or a publication established it. An
      observation cannot depend on its own decision or a later journal position.
      A genuine digest from the wrong point in that order refuses 235.
      Retained decisions must use valid invariant scopes and time sources. Each
      planned write encodes its pseudonymous key flag as exactly 0 or 1.
      Register replay, retry and recovery refuse malformed plans with 235
      even when the journal and every published cell authenticate.
      The journal lease covers these checks before any tail cleanup. An
      inconsistent history preserves even uncommitted bytes. Recovery verifies
      the entire missing suffix before discarding tails, then rechecks each
      target head under its own lease. Submission and recovery retain the
      verified sequence and digest until each actual append, advancing the
      expected head only with their own committed occurrence. A direct writer
      finishing an occurrence during this interval causes refusal 231. Recovery
      then counts the matching publication once and resumes the remaining suffix.
    - High-water witness & recovery quarantine (`ADR-LEDGER-08`, `INV-LEDGER-8`): `WitnessedState`
      (`SpentAuthority | CampaignAlpha | HumanActNonce | EffectDedup | ErasureTombstone`), `HighWaterWitness`,
      `RestoreReconciliation` (bound strictly to Appendix J row 41 `RestoreReconciled` + enrolled `HumanRoleKey`),
      `check_recovery_quarantine`, `guard_action_authority`, `reconcile_restore`.
    - Sans-I/O persistence & engines: `Store` trait (multi-segment, handover, CAS GC, high-water witness),
      `InMemoryFaultStore`, `LedgerWriter` (configurable rotation threshold, default `64 MiB`,
      `open_with_rotation_bytes`, `append`, `append_with_prestored_body`, `append_supersede`,
      `handover_to_next_epoch`), `handover_cell_epoch`, `verify_cell`, `recover_cell`, `LedgerReader`
      (`snapshot_anchor`, `snapshot_closed_anchor`, `snapshot_closed_anchor_with_availability`,
      `read_committed_records`, `read_at_anchor`), `LedgerTraceEvent`, `TraceSink`,
      `LedgerRefusal`.
      On a stable read snapshot, the availability variant returns the same dependency-closed
      anchor and the largest `RecordTime::upper_bound_us()` over all verified committed records.
      It adds the timestamp and unsigned uncertainty in `i128` microseconds. Empty cuts return
      `None`. This bound applies to the complete cut and leaves individual dependency times intact.
  - `fdcare-ledger::registers`:
    - `RegisterLedgerEngine` validates typed domain events against authenticated history before committing
      them through the real `CommitSequencer`. `INV-SPACE-10` binds each `RecordInterment` one-to-one with
      `InterUnit` in the same atomic operation: exact remains unit, space, current stage-2 tag, provider case,
      performed-act reference and time must agree. Missing or inconsistent bindings refuse `121` before
      publication. The combined five-register replay rechecks this binding per operation, including histories
      committed through lower-level storage APIs. It matches every planned register publication against the
      committed journal's exact bodies, record kinds, clocks, dependencies and within-cell order; partial
      publication, including a crash before the first write, cannot appear as a complete operation.
      Replay checks the journal frame, decision order and each read digest and
      dependency available in the cut, including evidence outside the five
      registers. A historical receipt need not include a read-only source.
      An unreadable plan refuses 235 at its journal sequence.
      Historical reuse of a custody leg refuses 126 at the offending register
      sequence and body digest. Earlier valid prefixes remain readable.
    - Submission and five-register replay track every stage-2 act reference per
      unit in journal order, including confirmations tied with the first witness
      at one instant. A prior reference cannot clear a later tag conflict (121).
      A repeat that leaves a hold intact remains admissible. The projection keeps
      its first witness and the authenticated records supply the complete history.
    - Paired interment also requires a right effective at the physical instant and
      its exact unit and stage-2 tag in the occupied slot. A late registration
      cannot supply missing legal time. Cold replay reports the source cell,
      sequence and body digest for a space or linked-credit violation. The
      authenticated stream remains unchanged.
    - A principal posting requires its own committed operation, an effective
      time no later than the earliest possible registration and authenticated
      reads of its account and all source cells at the preceding cut. This
      includes the contract named by a right and empty heads for new sources.
      Same-operation space and contract writes fold before the trust posting.
      A source-free care opening is Sim only. Cold replay rejects an unowned
      posting or missing source read with 140 (exit 3). Exact retries retain
      the original receipt. A conflicting reuse refuses 231.
    - Contract admission checks the actual register frame before staging any member of a
      mixed operation, storing a chunked body or using a pre-stored CAS reference. The
      contract purpose, retention and protected label must match the typed event.
      Refusal 215 for direct identifiers takes precedence over an invalid cohort
      (175, exit 7). Both replay kernels identify the offending cell and sequence
      without echoing the cohort. Recovery checks contract bodies and metadata before
      republishing any missing suffix and attributes a legacy refusal to its journal
      sequence. Authenticated source bytes remain available for integrity verification.
    - M0 contract matching uses the same domain checks before sequencing and on cold replay.
      The observation, match and fulfilment require a committed operation in Sim and effective
      times no later than the earliest possible ledger registration. `FiveRegisterReplayKernel::for_world`
      binds replay to the store world. An unbound kernel refuses synthetic maturity authority (179).
      A case status must also be available by the earliest possible registration (120).
      Replay reconstructs disputes from the ordered case records before applying the contract
      writes in each operation. The evidence retains protected contract metadata for the
      beneficiary, case and decedent.
      Existing operation-journal recovery republishes the matching pair without creating a second occupancy.
  - `fdcare-ledger::replay`:
    - Deterministic replay engine: `ReplayKernel`, `KernelStepDigest`, `ReplayResult`, `replay_at_anchor`,
      `verify_replay_match` (`236 ReplayDivergence` naming the first diverging kernel and its `DeterminismClass`).
    - Authority guards (`INV-LEDGER-2`): `ProjectionHandle`, `ProjectionView<T>`, `AuthorityBasis`,
      `require_ledger_authority` (`243 ProjectionAsAuthority`).
    - Built-in `Exact` projection kernels: `CustodyProjectionKernel`, `ForecastProjectionKernel`,
      `OperationsProjectionKernel`, registered in `registries/kernels.toml` as `kernel-ledger-custody-proj`,
      `kernel-ledger-forecast-proj` and `kernel-ledger-ops-proj` (BD-058).
    - `replay::certified` (BD-058, `replay <certificate>`): `replay_and_certify` mints an `FMT-CERT-1`
      certificate for one replay (single input = the `AnchorRef` of the replayed anchor, kernels = registered
      refs with their closure digests, class = weakest registered class, output = combined digest);
      `store_replay_certificate` writes the `FMT-ANCHOR-1` bytes and the certificate as raw CAS objects (operator
      write); `read_certificate` reads one back by CAS digest; `replay_certificate` re-runs it on a store and
      returns the replay on a bit-identical match or `236` otherwise. `CertifiedReplayRefusal` carries `241`/`242`
      (kernel registry), `232` (anchor not stored), `235` (CAS corruption), `236` (divergence) and
      `NotLedgerReplay` (well-formed certificate of another shape; no catalogue code).
    - `claims` (BD-058, `claim show|why|trace|absence`, `units show`, `time show`): `commit_claim` appends one
      `ClaimCommit` record whose CAS body is exactly the claim's canonical `FMT-CLAIM-1` body, so the claim id
      is the content address (operator/seed write; agents never write). `ClaimLedgerView::open` snapshots a
      closed anchor and indexes `CELL-CLAIM` claims; `read` checks the raw CAS bytes hash to the id and
      re-derives the claim through the decoder, resolving register sources against the anchored cells, parents
      recursively (depth <= 64) and transforms through `m0_transform`. `ClaimReadError` maps to `346` (not
      committed), `235` (body), the decoder's `238`, or `232` (unresolved). `seed_week_1_claims` derives claims
      from the committed §10.4 week-1 tape with source metadata from `registries/sources.toml` (via
      `source_policy`): one snapshot-age leaf per admitted lane (`AuthenticatedRegisterLog` over `CELL-TAPE`),
      the oldest-age derived claim (parents in id order, `FlipMargin` UU), an `A2SensitiveNoneFound` claim for
      each lane with no capture inside its max-age window, and one forged copy of that body with its colour byte
      raised (committed raw for the tamper check). A lane without an admitted policy is skipped (`265`, Texas).
      `seed_cooler_probe_claims` (`units map`) appends one `Witness` record per `COOLER_PROBES` display to
      `CELL-SITE` (40.0 degF at 0.25 degF, 4.4 degC at 0.1 degC; Sim site S-10) and commits one
      `AuthenticatedRegisterLog` leaf per display over that register, an `Enclosure` interval in the display's
      unit, depending on its witness record, so a view without `CELL-SITE` is not a closed anchor.
  - `fdcare-ledger::tape` (`BD-033`, `GATE-TAPE-01 (a), (d)`):
    - `FMT-TAPE-1` (`b"FDTP"` v1) `TapeEntry` (all `INV-TAPE-1` fields: pull time `captured`, data `vintage`,
      `population_vintage`, `content_digest`, `terms_digest`, `manifest_digest` referencing `SourceManifest`
      `FMT-VINTAGE-1` by digest — no second snapshot record), `FMT-RESL-1` (`b"FDLR"` v1) `Resolution`
      (`First | Restated(u32) | Void(VoidReason)`), `SourceManifestRef`, `Section10Lane` (all 7 §10.4 lanes),
      `OutcomeVintageRule`, `LaneState` (`Live | Stale { since } | Moved { to }`), `StalenessMonitor { max_age }`
      (`STALE_READ_EXIT_CODE = 4`), `LaneStatusView`, `Week1SnapshotManifest`, append-only `TapeRegistry`
      persisted to `CELL-TAPE`, `TapeProjectionKernel` (`Exact`), `populate_section_10_4_week_1_tape`,
      `TapeRefusal`.
  - `fdcare-ledger::forecast` (`BD-033`, `GATE-TAPE-01 (e)`):
    - `FMT-FCST-1` (`b"FDFC"` v1) `ForecastRecord`, `FMT-WITN-1` (`b"FDWT"` v1) `WitnessTimeBound`,
      `FMT-FASM-1` (`b"FDFA"` v2) encapsulated `ForecastAssessment` (all fields private, zero public
      constructors/setters, wire decode recomputes at cut and refuses forged computed fields with `238`).
      Derived assessment v2 gives each power, sequential and calibration measurement an explicit
      absent/present tag; zero is a measurement, never a substitute for missing evidence. The v1
      reader preserves legacy numeric claims and refuses them when they disagree with recomputation.
      Registered forecast and tape formats retain their frozen versions.
    - §10.6 domain types: `SlotId`, `PrincipalKind`, `Principal`, `SegmentKey`, `WitnessReceiptId`,
      `RegistrationRule`, `CutoffRule`, `Ratio`, `LossSpan`, `ScoringRule` (`Log { min_mass }` refuses `< min_mass`
      at registration with `228`, zero post-resolution clipping), `TestRegime`, `ForecastPurpose`,
      `NullContract` (`ADR-FCST-08` validation -> `247`), `ForecastDistribution`, `DescriptiveReason`,
      `Eligibility`, five-field `LaneEvidence` and `CalibrationAssessment` (`ADR-FCST-09`), `Monitor`,
      `validate_skill_claim_wording` (`229`, `ADR-FCST-10`), `evaluate_eligibility`, `ForecastRegistry`
      persisted to `CELL-FCST` + `CELL-TAPE`, `ForecastRegistryProjectionKernel` (`Exact`), `ForecastRefusal`.
    - A slot retains its original registration and append-only `ProspectiveSecondaryView` history.
      `get_by_slot` always returns the original; `registrations_for_slot` returns every view in commit
      order. `validate_slot_successor` and authenticated reopen preserve the author, slot, resolver,
      outcome domain, cutoff, baselines and study contract (`230` on change); each view keeps its own
      content ID and exact retries never append. Secondary views remain descriptive even after the
      cutoff, cannot replace a primary score, and are excluded from actionable due queues. No
      persisted format version changes, calibration claims or new inference eligibility result.
    - Registered scoring dispatch validates the entire distribution/rule combination before admission and
      again before scoring. Categorical log/Brier/ordered-unit-category CRPS use integer/fixed-point
      arithmetic; CRPS spans must cover every admitted category. Numeric interval scores and WIS reuse
      the shared exact rational kernels and require the declared coverage endpoints (plus the median for
      WIS). Unsupported pairings, absent quantiles and output-range overflow refuse `228`; there is no
      Brier fallback for WIS/interval labels. Numeric source resolution preserves signed integer
      microunits through interval/WIS scoring and authenticated replay. `NullContract` checks both signs and nonnegative-wealth
      magnitude bounds for its entire lambda domain (`247`).
    - `ForecastRegistry::open_at_anchor`, `TapeRegistry::open_at_anchor` and
      `ForecastRegistry::assess_at_verified_cut` reconstruct authenticated historical prefixes,
      verify every named cell and transitive dependency, and keep later captures, witnesses and
      outcomes out of earlier assessments. A bare `AnchorRef` is accepted by `assess_at_cut` only
      for the forecast's own registration receipt; other opaque cuts refuse `232`.
    - `ForecastScoringView::open_at_anchor` binds read-only forecast and tape projections to that
      same authenticated cut, including per-author/per-lane proper-loss reports. Registrations,
      witness eligibility, first outcomes and freshness cannot come from separately opened heads.
      Registration-only cuts retain an empty tape; missing required dependencies still refuse `232`.
      A later refresh cannot make an earlier cut fresh, and restatements never replace its first score.
      Scoring also checks semantic availability and committed upper time bounds through the selected
      evidence's dependencies, including the capture used for freshness. An evaluation time preceding
      that evidence refuses `248`; the exact availability boundary remains admissible.
    - Descriptive scoring reports actual proper losses, scored slots, distinct release epochs and
      regions. Void and legacy unscored outcomes do not supply precision information. Meeting a
      count policy never mints calibration. Power, sequential e-values and the five calibration
      measurements remain `None` with `LaneEvidence::unavailable_evidence` diagnostics until the
      corresponding registered, executable studies are bound to this cohort. No loss clipping,
      assumed power/coverage, loss-as-sharpness or fabricated zero skill/value is published.
    - `LedgerGuard` (BD-037): `RegisteredBeforeCutoff` (`221`, the pre-cutoff check in `register`) and
      `SingleAuthorLane` (`226`, the author and lane checks in `score_lane_author`), in that order.
  - `fdcare-ledger::tape_faults` (`BD-037`, `GATE-TAPE-01 (f)` forecast-ledger stage): `LedgerFault` (four ids
    `backdated/registered-after-availability`, `backdated/witness-overlaps-cutoff`,
    `cross-domain-pooled/pooled-authors`, `cross-domain-pooled/pooled-lanes`), `GateCapture` (a committed ingest gate
    row as first-capture input), `run_ledger_stage` returning `LedgerStageOutcome::{Passed(LedgerPassReport),
    Refused(LedgerRefusalReport)}` or `LedgerSetupError`, `LedgerPhase`, `LedgerFootprint`, `ScoredRequest`,
    `CUTOFF_LO_SECS`, `GATE_LANES`. On a Sim `InMemoryFaultStore` it registers a baseline and a witnessed
    `ProspectivePrimary` per gate lane (`wonder-provisional-residence`, `cpi-segd02`), attempts the planted
    registrations, and, given gate captures, appends first-capture tape entries, resolves both primaries and the
    WONDER baseline, scores the clean single-author single-lane requests, then the planted pooled requests.
    Refusals are rendered through `RefusalCatalog::embedded_m0`. Deterministic (`Exact`): fixed clocks, no I/O.
  - `fdcare-ledger::source_resolver` accepts an operator-selected `SourceSnapshot` containing canonical
    S0 `SourceManifest` JSONL, aggregate measurement CSV and its original terms. `SourceResolverBinding`
    serializes canonical JSON with a terminating newline. `SourceOutcomeDomain::Categorical` retains
    byte-identical `fdcare-source-resolver-v1` bindings and increasing integer cutpoints; values at or above
    a cutpoint enter the next category. `NumericMicrounits` uses `fdcare-source-resolver-v2` with an explicit
    numeric outcome kind and no cutpoints, retaining the exact signed source measurement for an admitted
    interval or quantile forecast. The BLAKE3 binding digest must equal the immutable `config_digest`.
    Both versions fix source, lane, vintage, population vintage, adapter, terms SHA-256, question, slot,
    measurand, region and horizon. The Sim-only `resolve_source_snapshot` requires leased forecast and
    tape writers, verifies bytes and prior baseline bindings, derives the typed observation or void,
    preflights the proper score before publishing, and returns the durable `ForecastOutcomeRecord`.
    `ForecastRecord::outcome_release_lo` is the earliest release a lag rule accepts: for a WONDER lane 12
    weeks after the period, which ends `horizon_days` after its strict valid start (OPEN-FCST-1). An earlier
    release refuses `234`, whether it holds a count or a void; reopening a ledger that holds such an outcome
    refuses `235`. Registration does not compare a record's lag with its lane's default: the rule is the
    record's own.
    Numeric observations use tagged `FDCO` v2 evidence and require source provenance; categorical `FDCO`
    v1 remains readable. Replay rederives the exact observation, not only its loss, so different values
    with equal interval scores cannot substitute for each other. Observed zero is distinct from void.
    Payloads, terms, manifests, bindings and
    observation proofs are authenticated ledger bodies with dependencies, so restarted readers can repeat
    the derivation. Publication retries reuse the original capture and resolution, including after epoch
    handover. Source-backed lifecycles use the frozen slot. Imported tape vintages qualify the publisher's
    data vintage with its R6 source ID, so issuers sharing a lane retain separate first captures. Missing rows refuse 250, corrupt captures 251, changed terms 260, mismatched or stale source
    evidence 234, inconsistent baseline bindings 222, and registration after actual source availability 221.
    The application must select bytes through the ingest operator's immutable first-capture marker in its
    protected filesystem. Public measurements and operator clock records provide the source evidence for
    this Sim path.
    `forecast::kpi::KpiVector` builds the quarterly batch for one public operator (BD-042) from an
    `FMT-ISSUER-MIRROR-1` history and an author's quantiles: one question, resolver and set of references per
    figure. `commitment` is the batch a witness accepts, `register` checks all of it before the first write,
    and `observations` takes the outcome from the first filing that prints the quarter. A quarter already
    published refuses 221, time bounds that reach the release 225, a reference the history cannot give 222,
    a single number instead of a distribution 228, a figure on another comparable base 261, and a mirror with a
    test's filings outside Sim and Replay 308. It says nothing about skill: eight releases take two years.
    `read_source_capture` also reopens those original documents without a forecast or a write.
    It requires an authenticated `TapeRegistry` view paired with the same store/world/tenant snapshot,
    rejects metadata-only entries without committed document dependencies, rechecks every tape field
    against the shared manifest recipe, and verifies the original content and terms under source policy.
    `VerifiedSourceCapture` retains exact manifest/content/terms bytes, interpreted aggregate rows and
    the byte total for bounded history scans. Each read is capped before allocation by its document
    ceiling and the remaining caller budget; `InMemoryFaultStore` implements the same bounded-CAS
    contract used by the filesystem reader. Historical cuts cannot expose later captures. No publication,
    publisher witness, freshness inference or authorization is supplied. Missing dependencies or read
    limits refuse 235, tape/manifest disagreement 234, source-policy errors retain their codes, and Real
    refuses 325 (exit 7). Tests reopen both shared-current and legacy manifests through actual ledger
    records, preserve suppression, reject small released counts and altered documents, and verify that
    all reads leave the durability operation log unchanged.
  - `fdcare-ledger::witness` (`BD-032`, `GATE-ANCHOR-01`, `FMT-WITNESS-1`, `FMT-ANCHOR-1`, sans-I/O `Exact`):
    - `FMT-WITNESS-1` (`b"FDWT"`, version `N = 1`, N/N-1 reader accepting `0..=1`) `WitnessReceipt { body, head,
      witness, token, accepted }`, `WitnessReceiptId`, `WitnessKind` (`GitAnchor` at M0; `Rfc3161` deferred to
      `OPEN-LEDGER-1` M2), `AcceptedTimeSource` (`RemoteReceiveEvent | SignedPushCert | SimShimReceiveEvent |
      HostCommitDateOnly`), `WitnessVerifierKey` (redacted `Debug`, constant-time MAC), `GitAnchorToken` (`b"FDGT"`
      v1, recording commit author/committer dates for audit only and never using them for eligibility),
      `RegistrationBatchCommitment` (`ADR-FCST-07`), `canonicalize_anchor`, `encode_anchor_canonical`,
      `decode_anchor_canonical`, `AnchorFreshness`, `verify_anchor_dependency_closure`,
      `verify_anchor_against_ledger`, `verify_witness_receipt`, `verify_witness_receipt_against_ledger`,
      `CutoffSpec`, `is_witness_strictly_before_cutoff`, `DescriptiveReason`, `BatchEligibility`,
      `BatchWitnessAssessment`, `assess_batch_eligibility`, `GateAnchor01Outcome`, `evaluate_gate_anchor_01`,
      `AnchorDoctorSnapshot`, `AnchorDoctorReport`, `url_has_embedded_credentials`,
      `check_anchor_doctor_precondition`, `high_water_witness_for_receipt`, `WitnessTraceEvent`,
      `WitnessTraceSink`, `WitnessRefusal`.
  - `fdcare-ledger::scalar` (`BD-220`, `FMT-SCALAR-1`, `ADR-LEDGER-09`, `INV-LEDGER-9`, `G-SCALAR`,
    `GATE-SCALAR-01`, `OPEN-DET-2`, `BitwisePortable` across two real ISAs):
    - `FMT_SCALAR_MAGIC = b"FDSC"`, `FMT_SCALAR_VERSION = 1`, `MAX_SCALAR_ALLOC_BYTES = 65_536`,
      `MAX_SCALAR_VEC_LEN = 4_096`, `ScalarRule` (`NaN | Infinity | SignedZero | Order |
      ImproperDistribution | Support | I128Format | WireFormat | AllocationLimit`), `ScalarRefusal`
      (`248 NonCanonicalScalar`, exit `3`, guard `G-SCALAR`), `SignedZeroPolicy`
      (`CanonicalizeToPlusZero | RejectNegativeZero`), `SupportBounds`, `CanonicalF64` (finite IEEE 754
      `binary64` preserving all 52 subnormal bits with zero FTZ/DAZ), pure-Rust exact IEEE 754 hex-float
      formatter/parser (`format_canonical_hex_f64`, `parse_text_f64`), exact `i128` decimal string codec
      (`parse_i128_decimal_str`, `format_i128_decimal_str`), `CanonicalBound` (`Finite | Unbounded`),
      `ScalarValue` (`F64 | I128 | Bound | Interval | Quantiles | Categorical`) with
      `to_canonical_binary`, `to_canonical_text`, `canonical_digest`, `decode_binary_bounded`,
      `decode_text_bounded` (`AllocationStats` verified before allocating), NaN-safe bound evaluators
      (`evaluate_upper_bound`, `evaluate_interval_bound`, `BoundCheckOutcome`), `ScalarIsaSnapshot`,
      `execute_golden_scalar_corpus`, `run_scalar_decoder_fuzz`, `CrossIsaStatus`, `GateScalar01Report`,
      `evaluate_gate_scalar_01`, `parse_kernels_toml_host_isas`, `current_host_isa`.
  - `fdcare-ledger::score` (`BD-219`, `GATE-SCORE-01`, §10.6–§10.8, App. D.16, pure `i128` fixed-point &
    `ExactRational` arithmetic, zero floats):
    - `AdmissibleDomain::{EventLog, EventBrier}`, sealed `RegisteredEventForecast` (enforcing `min_mass` on every
      admissible outcome — both `p` and `1 - p` for binary — before resolution; refuses `228 ScoreOutsideLossSpan`,
      exit `3`), sealed `ResolvedScore` (zero `clamp`/`clip`/`saturate` methods, enforced by `compile_fail` doctests),
      `score_registered_event` (separating `P(event)` from `P(observed outcome)`), `verify_unclipped_post_resolution`
      (`UnclippedScoreReceipt`, refusing any post-resolution clip/modification with `228`),
      `refuse_post_resolution_clipped_log_score`, pure `i128` `neg_ln_femto`/`neg_ln_nanos`,
      `evaluate_clipping_counterexample_witness` (`0.000460517` vs `0.000560512`), exact rational
      `score_interval_exact` (`IS_0.2 = 23`), `score_wis_exact` (`WIS = 2.867`), `score_crps_empirical_exact`,
      `compute_randomized_pit_exact`, `evaluate_decision_value_ka_dc_50`, byte-identical
      `render_appendix_d16_markdown`, and selection/shared-void-mask audit (`audit_selection_cohort`,
      `validate_selection_skill_statement`, `evaluate_shared_void_mask_cohort`, enforcing `229 SkillClaimWording`).
  - `fdcare-ledger::cert` (`BD-034`, `FMT-CERT-1`, `ADR-LEDGER-03`, `INV-DET-1`, sans-I/O `Exact`):
    - `FMT_CERT_MAGIC = b"FDCT"`, `FMT_CERT_VERSION = 1` (`N = 1`, `N - 1 = 0`), `MAX_CERT_KERNELS = 128`,
      `MAX_CERT_STRING_BYTES = 1_024`, `Certificate { inputs, code_rev, toolchain, target, seed_plan, class,
      kernels, output }`, `CertificateRefusal` (refuses `DeterminismClass::ThreadVariant` with `241
      DeterminismClassInsufficient`, malformed/oversized frames with `235 DigestMismatch`),
      `Certificate::encode_canonical`, `to_canonical_bytes`, `to_v0_bytes_for_compat_test`, `decode_canonical`
      (bounded allocation verified before `Vec::with_capacity`, sorted unique kernels), `certificate_digest`.
  - `fdcare-ledger::formats` (`BD-034`, `golden:formats-m0`, `ADR-LEDGER-03`, `ADR-LEDGER-09`, sans-I/O `Exact`):
    - `FROZEN_M0_BINARY_FORMATS` (14 binary M0 formats and their 14 fuzz targets: `FMT-LEDGER-1`,
      `FMT-CAS-1`, `FMT-ANCHOR-1`, `FMT-WITNESS-1`, `FMT-CERT-1`, `FMT-OPJ-1`, `FMT-FCST-1`, `FMT-TAPE-1`,
      `FMT-SCALAR-1`, `FMT-SEALER-1`, `FMT-CLAIM-1`, `FMT-SUPP-CELL-1`, `FMT-LINEAGE-1`, `FMT-ATLAS-2`), `FormatVector`,
      `FormatGoldenBundle` (`render_golden_toml`, `n_minus_1_token`, `source_digest`, `schema_digest`),
      `N_MINUS_1_NONE_WEEK1_TOKEN`, `N_MINUS_1_NONE_TOKEN`, `build_fmt_lineage_1_bundle` (fdc-97uu; decoder
      `fdcare_core::rights::LineageNode::decode_canonical`, no `N-1` version), `build_fmt_atlas_2_bundle` (BD-044;
      censuses of synthetic atlases, decoder `fdcare_world::atlas::GapsCensus::decode`, no `N-1` version),
      `build_all_frozen_binary_bundles`,
      `verify_pinned_golden_toml`, `verify_bd034_scalar_fixtures`, `FuzzReport`, `run_all_binary_fuzzers`
      (Philox4x32-10 bounded zero-panic fuzzer per binary decoder), `FormatTraceEvent`, `FormatTraceSink`,
      `VecFormatTraceSink`, `FormatVerifyError`.
- **Planned later M0 modules (BD-042):** witnessed SCI KPI-vector registration.
- **Determinism class:** `Exact` / `BitwisePortable` hash-chain, Merkle CAS, OPJ, and replay serialization using
  lifted BLAKE3 (`L-01`).

## Invariants and Guards

- **INV-LEDGER-1:** Authority records are append-only, CRC-32C-framed, and BLAKE3 hash-chained across rotated
  segments and epoch handovers; one exclusive writer per `(world, cell, epoch)`; stale-fence competing writers
  and unhanded-over new epochs refuse `231`; monotonic contiguous `seq`; corrections append `RecordKind::Supersede`
  and keep historic bytes untouched.
- **INV-LEDGER-2:** Projections are rebuildable strictly from committed ledger records at an explicit
  dependency-closed `Anchor`; every answer states its high-water mark; consulting a projection directly as
  authority refuses `243 ProjectionAsAuthority` (exit `3`).
- **INV-LEDGER-3:** `CELL-GYM` is unrepresentable in `CellId` and refused on name parse or wire decode (`618`);
  agent-side storage never opens sealed truth cells.
- **INV-LEDGER-4:** `Sim`, `Replay`, and `Shadow` segments never merge into a `Real` ledger or across distinct
  `WorldKind` lanes (`244 CrossWorldMerge`, exit `3`).
- **INV-LEDGER-5 / INV-P10:** No direct personal identifier enters any ledger record or CAS object outside an
  encrypted tenant vault (`215 PiiInRegister`, exit `7`); persistent pseudonymous metadata carries a protected label,
  purpose, and retention class (`216 MetadataUnlabelled`, exit `7`). Zero PII enters structured trace events or logs.
- **INV-LEDGER-6 / Crash safety (`GATE-LEDGER-01`):** Publish executes in strict durability order: CAS chunks &
  root last -> segment bytes durable -> authenticated `CommittedHead` durable -> directory entries fsynced. On
  restart, only bytes strictly beyond the independently verified `CommittedHead` may be abandoned as an incomplete
  tail; any corruption, MAC forgery, missing CAS root, or truncation inside the committed prefix quarantines the
  cell (`235`, exit `8`) and preserves raw bytes untouched. Readers consume only committed records at
  dependency-closed anchors (`232`).
- **INV-LEDGER-7 (`ADR-LEDGER-07`):** No cell publishes a cross-cell write without a committed `CELL-OPJ` journal
  entry whose whole read-version vector validated and spanning invariant scopes passed; crashes between sequencer
  decision and cell publication republish committed operations exactly once; stale reads refuse `231`.
- **INV-LEDGER-8 (`ADR-LEDGER-08`):** A store restored below any external `HighWaterWitness` enters recovery
  quarantine: reads succeed while every action verb and mutating write refuses `233 StaleAnchor` (exit `6`) until
  a named operations human performs `RestoreReconciled` (Appendix J row 41).
- **INV-P4 (Register-before-resolve):** `RecordKind::Registration` must be committed and its head published at an
  anchor strictly preceding the resolution's availability cutoff lower bound before `RecordKind::Resolution` may
  append (`220 UnregisteredForecast`, `221 RegisteredAfterAvailability`); registered forecasts are never edited or
  superseded (`230 ForecastAmendmentForbidden`).
- **INV-TAPE-1 / G-TAPE (`GATE-TAPE-01 (a), (d)`):** Every release pull appends an immutable `FMT-TAPE-1`
  `TapeEntry` to `CELL-TAPE` carrying pull time, data vintage, population vintage (where denominators enter),
  content digest, terms digest, and a digest reference to the single `SourceManifest` (`FMT-VINTAGE-1`); entries
  are never rewritten or backdated (`230`); endpoint moves append a new entry with `LaneState::Moved { to }`.
  `ResolutionKind::First` resolves strictly from the vintage rule's first-capture snapshot on a non-stale lane
  (`234 SourceStale`, exit `6`, zero waiver); plain reads on a stale lane return `Stale` with CLI exit `4`.
- **INV-FCST-1..6 (`GATE-TAPE-01 (e)`, `ADR-FCST-08..10`):** Idempotent registration by `(question, slot, author)`;
  zero eligible registrations after or overlapping cutoff (`221` / `Descriptive`); `ForecastAssessment` computed
  fields are private and wire-verified (`238`); `Log { min_mass }` refuses `< min_mass` on any admissible outcome
  at registration (`228`, zero post-resolution clipping); scores never pool across authors or lanes (`226`),
  nor interval and quantile losses of two measurands, which are in two units;
  `NullContract` requires conditional filtration, matching `lambda` sign, and valid error allocation (`247`);
  void/suppressed slots preserve denominators and require `"on eligible public cells"` wording (`229`).
- **INV-DET-1:** Replay at the same anchor reproduces bit-identical output digests; any divergence refuses `236
  ReplayDivergence` (exit `8`), naming the first diverging kernel and its `DeterminismClass`.
- **INV-LEDGER-9 / G-SCALAR (`FMT-SCALAR-1`, `GATE-SCALAR-01`, `ADR-LEDGER-09`, `OPEN-DET-2`):** Every persisted
  or hashed `f64` is finite; `NaN` (quiet/signaling/negative/payload) and `±infinity` always refuse `248` (exit `3`);
  open interval sides use typed `CanonicalBound::Unbounded`; `-0.0` canonicalizes to `+0.0` where equal or refuses
  `248` where sign carries meaning; subnormals preserve all 52 significand bits with zero FTZ/DAZ; text emits exact
  round-trip hex floats and exact `i128` decimal strings; decoders enforce `max_alloc_bytes` and `MAX_SCALAR_VEC_LEN`
  BEFORE allocating; malformed/NaN bounds refuse `248` before any comparison and never reach `Met`. Under `OPEN-DET-2`,
  listing 1 ISA records cross-ISA absence and selects `DeterministicPerIsa` while every other clause still blocks;
  listing 2 ISAs requires bit-identical fixture digests across both real ISA executions to select `BitwisePortable`.
- **Scoring domain & no-clip-after-resolution (`GATE-SCORE-01`, `BD-219`):** Log-score forecasts with any
  admissible outcome mass `< min_mass` refuse `228` before resolution; resolved scores are sealed and never
  clipped, clamped, or saturated downstream (verified across 2,500 Philox4x32-10 trials + source lint + `compile_fail`
  doctests); Appendix D.16 regenerates byte-identical from §10.6 scorers; selection bounds and `"on eligible public cells"`
  wording (`229`) persist under shared void masks.
- **GATE-TAPE-01 (f) ledger stage (BD-037):** the planted `221` and `226` faults reach the same
  `ForecastRegistry::register` and `score_lane_author` code as every other caller; each refused call is measured
  against the store before and after it and appends no operation, segment byte or head move. Disabling a guard is
  possible only through `LedgerGuards` and `ForecastRegistry::with_guard_disabled`, which exist under `cfg(test)`
  only; in every other build `LedgerGuards` is zero-sized and `enforces` is the constant `true`.
- **Layer invariant (§30.5):** Zero direct `asupersync` imports; I/O only through `Store`.

## Refusals with Exit and Fix

- `FDCARE-REF-215` (`PiiInRegister`, exit `7`): direct identifier in register or CAS payload; fix:
  `write the TenantDecedentKey only; personal data stay in the tenant vault (INV-P10)`.
- `FDCARE-REF-216` (`MetadataUnlabelled`, exit `7`): pseudonymous metadata without protected label, purpose, or
  retention class; fix: `attach the protected label, purpose and retention class (ADR-LEDGER-06)`.
- `FDCARE-REF-220` (`UnregisteredForecast`, exit `3`): resolution or scoring attempted without a committed prior
  registration; fix: `` `fdcare forecast register …`; past outputs stay `Uncalibrated` ``.
- `FDCARE-REF-221` (`RegisteredAfterAvailability`, exit `3`): registration timestamp does not strictly precede the
  availability cutoff lower bound; fix: `register before the next release (shown)`.
- `FDCARE-REF-222` (`BaselineMissing`, exit `3`): primary prospective forecast missing required registered baseline;
  fix: `` `fdcare forecast register … --baseline B` ``.
- `FDCARE-REF-223` (`PrecisionPolicyUnmet`, exit `3`): lane resolved epochs or clusters below registered precision
  floor; fix: `wait until registered precision floor is met`.
- `FDCARE-REF-224` (`HindcastAsProspective`, exit `3`): retroactive hindcast submitted as prospective; fix:
  `hindcasts admit models only`.
- `FDCARE-REF-225` (`UnwitnessedForGate`, exit `3`): non-Sim forecast lacks verified witness or cutoff bound; fix:
  `kept descriptive; witness or cutoff bound missing or overlapping`.
- `FDCARE-REF-226` (`PooledAuthorsOrLanes`, exit `3`): scoring attempted across multiple authors, lanes or units of loss; fix:
  `` `fdcare forecast score <id> --author A` or `--lane L`; never pooled ``.
- `FDCARE-REF-227` (`MixedTestRegime`, exit `3`): e-process and fixed-n test regimes mixed in one study; fix:
  `split into an e-process study and a fixed-n study`.
- `FDCARE-REF-228` (`ScoreOutsideLossSpan`, exit `3`): log-score mass `< min_mass` or score outside declared loss
  span; fix: `declare a covering span, or an admissible domain, before resolution`.
- `FDCARE-REF-229` (`SkillClaimWording`, exit `3`): skill claim violates honesty-loop wording (including omitting
  `"on eligible public cells"` when void slots exist); fix: `use the honesty-loop wording`.
- `FDCARE-REF-230` (`ForecastAmendmentForbidden`, exit `6`): attempt to edit, amend, supersede a registered
  forecast, or overwrite/backdate a vintage tape entry; fix: `register a separate record on the same question`.
- `FDCARE-REF-234` (`SourceStale`, exit `6`): gate-eligible scoring or `First` resolution attempted on a stale lane
  or non-first snapshot; fix: `` only gate-eligible scoring or resolution refuses; `fdcare tape status --source <id>` ``.
- `FDCARE-REF-238` (`ForgedComputedField`, exit `8`): wire `ForecastAssessment` computed field (`eligible`,
  `calibration`, `lane_evidence`) disagreed with ledger recomputation; fix:
  `colour, state, calibration or eligibility arrived caller-set`.
- `FDCARE-REF-239` (`WitnessInvalid`, exit `8`): tampered witness token/receipt, host-date-only witness,
  unsupported witness version/kind, or agent-writable anchor remote/leaked push credentials detected by doctor
  (threat T9); fix: `re-anchor; the batch stays gate-ineligible`.
- `FDCARE-REF-325` (`Real closed`, exit `7`): witness/batch assessment targeting Real lane (closed through M4,
  `INV-P3`/`ODR-02`); fix: `` `fdcare world list` ``.
- `FDCARE-REF-247` (`NullContractInvalid`, exit `3`): marginal-mean-only filtration, wrong `lambda` sign, or invalid
  update block/allocation (`ADR-FCST-08`); fix:
  `declare a conditional null, filtration, λ sign and error allocation (ADR-FCST-08)`.
- `FDCARE-REF-231` (`StaleBasis` / `WriterConflict` / `SequenceViolation`, exit `6`): stale cross-cell read-version
  vector, competing/stale-fence writer, unhanded-over epoch, or non-contiguous `seq`; fix:
  `recompute at a fresh anchor; names the superseded dependency`.
- `FDCARE-REF-232` (`DanglingReference`, exit `6`): dependency or anchor reference missing or uncommitted; fix:
  `names the unresolvable id and its anchor`.
- `FDCARE-REF-233` (`StaleAnchor`, exit `6`): anchor stale or store restored below a `HighWaterWitness` (recovery
  quarantine); fix: `` `fdcare ledger head` ``.
- `FDCARE-REF-235` (`DigestMismatch`, exit `8`): body/chunk/prev/CRC/len corruption, forged `CommittedHead` or
  `EpochHandover` MAC, missing CAS root, torn committed prefix, or unsupported segment header version; quarantines
  cell and keeps bytes untouched; fix: `never repaired in place; fdcare ledger verify --cell <cell>`.
- `FDCARE-REF-236` (`ReplayDivergence`, exit `8`): replay output digest diverged at the same anchor; fix:
  `shows the first diverging kernel and its class`. A certified replay binds only the combined output, so its
  divergence names every certified kernel (joined by `+`) and the certified class.
- `FDCARE-REF-242` (`KernelUnregistered`, exit `3`): a replay certificate names a kernel with no active
  `registries/kernels.toml` row, a closure digest other than the row's, or no fdcare-ledger replay implementation;
  fix: `add the registries/kernels.toml row by bead`.
- `FDCARE-REF-241` (`DeterminismClassInsufficient`, exit `3`): `FMT-CERT-1` certificate constructed or decoded with
  `DeterminismClass::ThreadVariant` (`INV-DET-1`); fix: `re-run in the required class, or use stored outputs`.
- `FDCARE-REF-243` (`ProjectionAsAuthority`, exit `3`): rebuildable projection consulted directly as truth; fix:
  `cite the ledger record and high-water mark`.
- `FDCARE-REF-244` (`CrossWorldMerge`, exit `3`): cross-world append or segment merge; fix:
  `worlds never merge (INV-P3)`.
- `FDCARE-REF-248` (`NonCanonicalScalar`, exit `3`): non-canonical `FMT-SCALAR-1` scalar (`NaN` payload,
  `±infinity`, policy-rejected `-0.0`, unordered/duplicate/non-monotonic quantiles, improper categorical sum or
  negative probability, out-of-support quantity, invalid/overflowing `i128` decimal string, oversized frame outside
  `1..=16 MiB`, or allocation-limit/wire violation); fix: names the field and `FMT-SCALAR-1` rule (`NaN`,
  `infinity`, `order`, `signed zero`, `support`, `distribution`, `i128 decimal string`, `allocation bound`).
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit `8`): runtime type named in S1; fix: `take KernelCtl`.
- `FDCARE-REF-518` (`CloseWithoutQuiescence`, exit `6`): hand-over or close recorded before quiescence; fix:
  `retry after quiescence`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit `8`): dependency on E, U, B, or T; fix: `move the type down`.
- `FDCARE-REF-618` (`SealedCellForbidden`, exit `7`): attempt to access `CELL-GYM` from agent-side ledger code; fix:
  `CELL-GYM is sealer-only and unreachable from the agent account (INV-LEDGER-3)`.

## No-Claims

- Hash-chain integrity, `FMT-CAS-1` Merkle verification, CRC-32C framing, `CommittedHead`/`EpochHandover` MACs,
  and bit-identical replay prove tamper evidence and deterministic reproducibility of recorded bytes only — never
  the factual truth, identity verification, custody attestation, disposition authorization, remains release, trust
  funding, or legal validity of any underlying real-world act (§S12 hard-false flags remain constant false).
- `GATE-LEDGER-01` licenses strictly a bounded exhaustive claim over the listed crash boundaries and real-filesystem
  restart scenarios plus a property claim under the declared Philox4x32-10 seed generator `0..=999` (`ADR-LEDGER-10`);
  it does not claim arbitrary hardware or unreported mutation classes without extending the corpus.
- `GATE-TAPE-01 (a), (d), (e)` certifies append-only vintage tape recording, staleness detection on paused lanes,
  zero eligible registrations after or overlapping cutoff under Philox4x32-10 (`L-03`) seeds `0..3000`, and
  bit-identical `CELL-FCST`/`CELL-TAPE` replay (`ADR-LEDGER-10`); it makes no claim about live public-source
  forecasting skill or statistical accuracy on future external releases.
- A certified replay match (BD-058) shows that this build's registered projection kernels reproduce the certified
  combined digest over the committed records at the certified anchor. It says nothing about the producing build
  beyond the bytes it recorded, and nothing about the meaning of the replayed records. At M0 no runtime component
  mints replay certificates; `fdcare-lab --m0-reads-seed` mints them from a real replay for `e2e:m0-reads-core`.
- The seeded week-1 claims (BD-058) are facts about the Sim tape (snapshot ages at the cut, captures in a window),
  not about mortality or any real-world quantity. No M0 runtime path commits claims; only the seed does.
- `GATE-ANCHOR-01` (`BD-032`) certifies strict pre-cutoff ordering (`accepted.hi() < cutoff_lower`), non-eligibility
  of the four descriptive fixtures (`early-release`, `delayed-pull`, `tampered-token`, `overlapping-interval`),
  host-date-only refusal (`239`), byte-level token tamper detection (`239`), real BD-031 anchor head / stale /
  dependency-closure verification (`232`/`233`/`235`), and agent write-credential isolation (`doctor --component
  anchor`); automated `e2e:anchor` runs strictly against a local bare-repo stand-in labeled `SimWitness` and makes
  no claim about an operator's external git host until operator remote verification is recorded (`OPEN-LEDGER-1`).
- `GATE-SCALAR-01` (`BD-220`) certifies bit-identical `FMT-SCALAR-1` cross-decoder canonicalization and `248`
  refusal behavior across the 39 golden fixtures executed independently on two real ISAs (`x86_64-linux` and
  `aarch64-darwin`), `nan_bound_never_reaches_met`, bounded-allocation enforcement and cross-decoder round-trip
  invariance under Philox4x32-10 (`L-03`) seeds, and both 1-ISA (`OPEN-DET-2` `DeterministicPerIsa`) and 2-ISA
  (`BitwisePortable`) gate configurations (`ADR-LEDGER-10`); it makes no claim about unlisted third architectures
  until their real-ISA golden snapshot is executed and verified.
- `GATE-SCORE-01` (`BD-219`) certifies exact fixed-point/rational scoring domain admission (`228`), zero
  post-resolution clipping/saturation, byte-identical Appendix D.16 regeneration, and selection/shared-void-mask
  wording (`229`); it makes no claim about all-county forecasting skill where any cell is void/suppressed.
- `golden:formats-m0` (`BD-034`, `ADR-LEDGER-03`) certifies byte-exact canonical encoding, N/N-1 decoding,
  malformed-input refusal, bounded allocation, zero `serde` in binary-format crates, and zero-panic bounded Philox
  fuzzing across the 14 frozen M0 binary formats (`FMT-LEDGER-1`, `FMT-CAS-1`, `FMT-ANCHOR-1`, `FMT-WITNESS-1`,
  `FMT-CERT-1`, `FMT-OPJ-1`, `FMT-FCST-1`, `FMT-TAPE-1`, `FMT-SCALAR-1`, `FMT-SEALER-1`, `FMT-CLAIM-1`,
  `FMT-SUPP-CELL-1`, `FMT-LINEAGE-1`, `FMT-ATLAS-2`); it does not certify formats marked `pending` or `draft` in `registries/formats.toml` until
  their owning beads register and freeze them.
- `GATE-TAPE-01 (f)` (`BD-037`) licenses exactly the twelve enumerated planted faults (four of them in
  `tape_faults`) on the fixed Day-1 fixture and Sim timeline (`ADR-LEDGER-10`); it does not claim that every ingest
  or forecast defect is refused.
- Direct-identifier ingress scanning is a defense-in-depth register guard and does not certify statistical
  anonymization (which requires a recorded re-identification assessment per `ADR-LEDGER-06`).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None (zero external dependencies; depends solely on `fdcare-core` and `fdcare-claim`).
- **Lifts:** Consumes `L-01` (`fdcare-core::lift::hash`), `L-02` (`fdcare-core::lift::det`), `L-03`
  (`fdcare-core::lift::philox` in tests), and `L-04` (`fdcare-core::lift::eproc`) via `fdcare-core`; owns no direct
  lift files.

## Verbs and Gates

- **Verbs:** None directly (library crate; surfaced by `fdcare-cli` `ledger head|verify|anchor`, `cas get|verify`,
  `cert show`, `replay`, `claim show|why|trace|absence`, `units show` and `time show` in BD-058).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-LEDGER-01`, `GATE-ANCHOR-01`,
  `GATE-TAPE-01`, `GATE-SCORE-01`, `GATE-SCALAR-01`, `GATE-AS-RUN-01(a)`, `golden:formats-m0` (`xtask freeze-formats --check`).

## Split or Retirement Condition

- **Permanent S1 storage crate:** Never retired. No split planned through M4.
