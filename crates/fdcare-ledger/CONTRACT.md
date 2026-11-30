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
- **Unlock:** `M0` (BD-002 shell; populated by BD-012, BD-031, BD-032, BD-033, BD-034, BD-042).

## Owns and Does Not Own

- **Owns:** `cas`, `ledger`, `witness`, `replay`, `forecast`, `tape` (spine §S9).
- **Does not own:** Direct OS filesystem/socket I/O (`fdcare-runtime` implements `Store`), async runtime
  (`fdcare-runtime`), domain world rules (`fdcare-world`, `fdcare-law`), sealed truth (`fdcare-sealer`, `CELL-GYM`),
  or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Implemented S1 modules (BD-012 + BD-031, Determinism class: `Exact` / `BitwisePortable`, hand-written
  little-endian codecs, zero `serde`, ADR-LEDGER-03):**
  - `fdcare-ledger::cas`:
    - `FMT-CAS-1` chunked content-addressed store: `CAS_CHUNK_SIZE = 4 MiB`, `CAS_MERKLE_FANOUT = 16`,
      `FMT_CAS_MAGIC = b"FDCS"`, `FMT_CAS_VERSION = 1`, `CasObject { root: Digest32, chunks: Vec<Digest32> }`,
      `CasManifest` (root encoded and persisted strictly last), `compute_merkle_root`, `merkle_tree_height`,
      `put_cas_chunked`, `put_cas_chunked_with_size` (dedup by BLAKE3 digest), `read_cas_verified`,
      `verify_stored_cas_body` (streaming chunk-by-chunk + total-size verification; mismatch refuses `235`),
      `expand_pinned_cas_closure`, `gc_unpinned_cas` (`CasGcReport`; objects reachable from committed heads
      stay pinned).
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
      new writer epoch and fencing stale epochs), `Anchor` (`FMT-ANCHOR-1`).
    - Register-before-resolve payloads (`INV-P4`): `RegistrationPayload` (`b"FDRG"`) and `ResolutionPayload`
      (`b"FDRS"`), enforced directly on `LedgerWriter::append` and `append_supersede` (`220`, `221`, `230`).
    - `FMT-OPJ-1` cross-cell operation journal & commit sequencer (`ADR-LEDGER-07`, `INV-LEDGER-7`):
      `OperationId`, `InvariantScopeId`, `BudgetLeaseId`, `CommitDecision`, `OperationJournalEntry` in `CELL-OPJ`,
      `PlannedCellWrite`, `PlannedOpEnvelope`, `BudgetSequencer`, `CommitSequencer` (`snapshot_read_vector`,
      `submit`, `submit_with_crash_after_publishes`, `recover_and_republish`).
    - High-water witness & recovery quarantine (`ADR-LEDGER-08`, `INV-LEDGER-8`): `WitnessedState`
      (`SpentAuthority | CampaignAlpha | HumanActNonce | EffectDedup | ErasureTombstone`), `HighWaterWitness`,
      `RestoreReconciliation` (bound strictly to Appendix J row 41 `RestoreReconciled` + enrolled `HumanRoleKey`),
      `check_recovery_quarantine`, `guard_action_authority`, `reconcile_restore`.
    - Sans-I/O persistence & engines: `Store` trait (multi-segment, handover, CAS GC, high-water witness),
      `InMemoryFaultStore`, `LedgerWriter` (configurable rotation threshold, default `64 MiB`,
      `open_with_rotation_bytes`, `append`, `append_with_prestored_body`, `append_supersede`,
      `handover_to_next_epoch`), `handover_cell_epoch`, `verify_cell`, `recover_cell`, `LedgerReader`
      (`snapshot_anchor`, `read_committed_records`, `read_at_anchor`), `LedgerTraceEvent`, `TraceSink`,
      `LedgerRefusal`.
  - `fdcare-ledger::replay`:
    - Deterministic replay engine: `ReplayKernel`, `KernelStepDigest`, `ReplayResult`, `replay_at_anchor`,
      `verify_replay_match` (`236 ReplayDivergence` naming the first diverging kernel and its `DeterminismClass`).
    - Authority guards (`INV-LEDGER-2`): `ProjectionHandle`, `ProjectionView<T>`, `AuthorityBasis`,
      `require_ledger_authority` (`243 ProjectionAsAuthority`).
    - Built-in `Exact` projection kernels: `CustodyProjectionKernel`, `ForecastProjectionKernel`,
      `OperationsProjectionKernel`.
- **Planned later M0 modules (BD-032, BD-033, BD-034, BD-042):** `witness` (git/remote anchor receipts),
  `forecast` (full `FMT-FCST-1` scoring domain), `tape` (`FMT-TAPE-1` vintage tape), frozen format goldens.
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
- **INV-DET-1:** Replay at the same anchor reproduces bit-identical output digests; any divergence refuses `236
  ReplayDivergence` (exit `8`), naming the first diverging kernel and its `DeterminismClass`.
- **Layer invariant (§30.5):** Zero direct `asupersync` imports; I/O only through `Store`.

## Refusals with Exit and Fix

- `FDCARE-REF-215` (`PiiInRegister`, exit `7`): direct identifier in register or CAS payload; fix:
  `write the TenantDecedentKey only; personal data stay in the tenant vault (INV-P10)`.
- `FDCARE-REF-216` (`MetadataUnlabelled`, exit `7`): pseudonymous metadata without protected label, purpose, or
  retention class; fix: `attach the protected label, purpose and retention class (ADR-LEDGER-06)`.
- `FDCARE-REF-220` (`UnregisteredForecast`, exit `3`): resolution attempted without a committed prior
  registration; fix: `` `fdcare forecast register …`; past outputs stay `Uncalibrated` ``.
- `FDCARE-REF-221` (`RegisteredAfterAvailability`, exit `3`): registration timestamp does not strictly precede the
  availability cutoff lower bound; fix: `register before the next release (shown)`.
- `FDCARE-REF-230` (`ForecastAmendmentForbidden`, exit `6`): attempt to edit, amend, or supersede a registered
  forecast; fix: `register a separate record on the same question`.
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
  `shows the first diverging kernel and its class`.
- `FDCARE-REF-243` (`ProjectionAsAuthority`, exit `3`): rebuildable projection consulted directly as truth; fix:
  `cite the ledger record and high-water mark`.
- `FDCARE-REF-244` (`CrossWorldMerge`, exit `3`): cross-world append or segment merge; fix:
  `worlds never merge (INV-P3)`.
- `FDCARE-REF-248` (`OversizeFrame` / `InvalidInput`, exit `3`): frame record outside `1..=16 MiB` or malformed
  canonical bytes; fix: supply valid canonical `FMT-LEDGER-1` / `FMT-CAS-1` / `FMT-OPJ-1` fields.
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
- Direct-identifier ingress scanning is a defense-in-depth register guard and does not certify statistical
  anonymization (which requires a recorded re-identification assessment per `ADR-LEDGER-06`).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None (zero external dependencies; depends solely on `fdcare-core` and `fdcare-claim`).
- **Lifts:** Consumes `L-01` (`fdcare-core::lift::hash`) and `L-03` (`fdcare-core::lift::philox` in tests) via
  `fdcare-core`; owns no direct lift files.

## Verbs and Gates

- **Verbs:** None directly (library crate; surfaced by `fdcare-cli` ledger/tape/replay verbs in BD-058).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-LEDGER-01`, `GATE-ANCHOR-01`,
  `GATE-TAPE-01`, `GATE-AS-RUN-01(a)`.

## Split or Retirement Condition

- **Permanent S1 storage crate:** Never retired. No split planned through M4.
