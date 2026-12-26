# CONTRACT — `fdcare-runtime`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Sole owner of `asupersync` (`=0.7.0`, `FD-AS-00`, `ADR-SUB-02`) in the main closure. Hosts the
  structured region tree (`ProcessRegion`, `AuthorityRegion`, `ComputeRegion`, `GymRegion`, `BridgeRegion`,
  `OperationsRegion`), explicit service handles, `KernelCtl` cancellation bridging for Cx-free kernels, substrate
  guards (`G-ONE-RUNTIME`, `G-CX`, `GATE-SUB-01`), `Store` implementations for `fdcare-ledger`, M2 column storage
  provider (`FMT-COLUMN-1`), and recovery checkpoints (`FMT-RECOVERY-1`) (plan §29.5–§29.11).
- **Layer:** `E` (plan §30.5). May depend on S0, K, and S1 crates below it; never depended on by S0, K, S1, or
  `fdcare-sealer`. `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; BD-011 pins `asupersync =0.7.0`, implements `regions`, `guards`, and `GATE-SUB-01`;
  BD-023 implements `sec` capability, macaroon, plaintext-ATP, IO-denial, and `0.7.0` inheritance assertions for
  `GATE-AS-SEC-01`; BD-013 implements `lab` and the never-shipped `fdcare-lab` harness bin at
  `crates/fdcare-runtime/lab/main.rs` run by `xtask lab-run`; BD-014 implements `lab_a1` for `GATE-AS-RUN-01 (a1)`
  cancel and panic injection at every named custody-append await point across `seeds 0..=999`; BD-015 implements
  `lab_a2` for `GATE-AS-RUN-01 (a2)` Philox4x32-10-seeded process kills across 1,000 byte offsets with a
  fault-injecting `Store` covering torn write, fsync error, and ENOSPC; BD-016 implements `lab_b` for
  `GATE-AS-RUN-01 (b)` `EpisodeRegion` lifecycle verification across `seeds 0..=999` covering normal completion,
  cancel during run, native task panic during run, cancel during close, outliving child drain, `FMT-SEALER-1`
  episode framing, quiescence-checked close refusing `518`, explicit service handles, and single-task discipline).

## Owns and Does Not Own

- **Owns:** `regions` (region hierarchy, `CapSet` rows with zero `RANDOM`, explicit service-handle passing `INV-CX-5`,
  cancellation/quiescence protocol `INV-CX-6`, `KernelCtl` population `INV-CX-2`, FDC-digest episode ids `INV-CX-8`),
  `guards` (`G-ONE-RUNTIME`, `G-CX`, `GATE-SUB-01`), `sec` (`GATE-AS-SEC-01` R5 `INT-AS-SEC-001` (a)–(f), service-token
  caveat policy `INV-CX-7` / `FDCARE-REF-519`, ATP off-loopback plaintext guard, ambient IO-denial verification), `lab`
  (never-shipped `fdcare-lab` deterministic `LabRuntime` harness, 12 fed oracles `E110`, `FaultInjectingStore`, suites
  `a1`/`a2`/`b`/`sec`/`all`), `lab_a1` (`GATE-AS-RUN-01 (a1)` cancel/panic-per-await engine over `N = 64` custody
  events, 6 named await stages, 384 golden await points, planted-bug negative fixtures `ack-before-publish` /
  `leaked-guard` / `double-append`), `lab_a2` (`GATE-AS-RUN-01 (a2)` seeded process-kill + fault-injecting `Store`
  recovery engine over `N = 64` custody events, 1,000 distinct Philox4x32-10 byte offsets spanning `header`/`len`/`body`/
  `crc`/`head`/`dir_fsync`, `torn_write`/`fsync_error`/`enospc`, committed-prefix `235` quarantine verification,
  byte-identical `Store` image determinism, and planted-bug negative fixtures), `lab_b` (`GATE-AS-RUN-01 (b)`
  `EpisodeRegion` lifecycle verification: six-state `EpisodeLifecycleFsm`, byte-compatible `FMT-SEALER-1`
  `Episode::Open`/`Episode::Close` framing boundary `SealerEpisodeBoundary` with opaque handles and `618`
  double-close refusal, five mandatory lifecycle scenarios across `seeds 0..=999`, single-task episode and
  replicate/ingest batch checks `INV-CX-3`, explicit `ServiceHandles` isolation `INV-CX-5`, quiescence-checked
  close refusing `518` `INV-CX-6`, FDC-owned `EpisodeId` identity golden `INV-CX-8`, attempt-log records with
  zero scoreable output on cancel/panic, and five planted-bug negative fixtures), `Store` implementations, airlock process
  execution, M2 column-mapping provider, recovery checkpoints.
- **Does not own:** Pure domain kernels (`fdcare-core`, `fdcare-claim`, `fdcare-law`, `fdcare-world`, `fdcare-gym`),
  sealed scorer truth or `HumanActModel` (`fdcare-sealer`), legal authority token semantics (plan §27; runtime macaroons
  never model legal authority), reserved-act minting (`fdcare-authd`, M2), or CLI surface (`fdcare-cli`). `fdcared` is
  not created before M2.

## Public Types and Formats with Versions and Determinism Class

- **Authenticated atlas reads (`fdcare-runtime::atlas`, BD-043/BD-044):**
  `AtlasReadRequest`, `LoadedAtlas`, `AtlasReadError`, and `load_atlas` open the existing
  `core/manifests/<digest>.json` and `core/csv/<digest>.csv` crossing layout. Inputs are an
  already read-only `FilesystemStore`, its anchor cells, an absolute artifact root, explicit
  snapshot vintage, independently supplied manifest and admitted-producer pins, and a trusted
  `AssetbaseCatalog`. The adapter authenticates the canonical crossing before resolving its
  claim references through `ClaimLedgerView`, then applies the world's site, source, vintage,
  rights and evidence checks. The pin may name one core or the list of a vintage's parts; every
  part is read and verified first, and one missing or changed part refuses the whole (235). Outputs
  include the atlas and its exact anchor, manifest, content and catalog digests. This adds no persisted format or authority.
  Each load emits one `atlas_load` trace event: the manifest pin and either the content digest, anchored claim sequence,
  vintage, site count and catalog digest, or the refusal code and exit. No row, claim or site identity is logged.
  - A classed Sim inventory interval must cite the matching `CELL-SITE` witness by direct
    dependency, sequence, recorded time and input digest. Only that record at the same
    anchor supplies its descriptive reference model. Reads verify CAS bytes bounded at
    64 KiB per witness and 256 MiB combined. Missing or mismatched models leave the
    interval unsupported (706). The lab's unverified seven-site example stays in its partition.
  - `open_core` and `open_odbl` authenticate one crossing (`core/csv`, `odbl/jsonl`) by the same pins without a ledger,
    so they say nothing of its claims. `recorded_lineage` reads the node filed at `<lane>/lineage/<digest>.bin`: `None`
    when there is none under the digest the contract states, 235 when its bytes are others, 251 when they do not decode.
  - Reads reject writable handles (346), missing/uncommitted/corrupt artifacts or claims (235),
    malformed or oversized inputs (251), and an absent or mismatched producer (514); other
    ledger and atlas refusals retain their code. Symlinked paths, traversal and changed file
    identities fail closed. Canonical loaded claim bodies are bounded at 256 MiB for each artifact
    that holds sites.
  - Store locks remain shared during the complete load; corruption reporting cannot persist
    quarantine or repair files. The reader never provisions cells, captures sources or mints
    claims, and does not broaden the claim decoder's admitted producer types. Operator-owned
    directory ancestry remains a prerequisite; this is not a hostile-owner filesystem sandbox.
  - Determinism is exact at the selected artifact and ledger anchor. Integration tests use
    actual MAC-chained registers and claims and compare every stored byte before and after
    successful and failed reads. Public-source leaf admission, atlas refresh and publication
    remain separate work.
- **Durable data storage prerequisite for BD-061:** `fdcare-runtime::filesystem` exports
  `StoreIdentity`, `FilesystemStore`, `FilesystemStoreError`, and `MAX_FILESYSTEM_SEGMENT_BYTES`.
  `create`, `open_read_write`, and `open_read_only` require an explicit absolute base path, complete
  `WorldRef`, `TenantId`, and operator-provisioned nonzero `CellMacKey` map. No default world, environment
  authority, tenant inference, or deterministic test-key provisioning exists in the adapter. The full
  canonical identity selects a digest-named partition and domain-separates the effective per-cell keys.
  An immutable versioned identity manifest authenticates the exact key set without storing secrets.
  Required authenticated head, handover, and quarantine metadata distinguish an intentionally empty
  cell from missing or truncated state. These runtime envelopes contain the existing canonical
  `CommittedHead` and `EpochHandover` formats; ledger/CAS wire formats remain unchanged.
  - `Store` writes use real per-cell `File::try_lock` leases across processes and epochs. Lock inodes
    persist; dropping the store releases descriptors. Lease acquisition rechecks the authenticated
    epoch after taking the OS lock. `recover` and `handover` retain the lock across verification,
    tail abandonment, durability barriers, and fencing. Handover publication rechecks the head.
  - CAS objects are digest-checked, immutable, and fsynced before visibility. Segments support bounded
    rotation (at most 256 MiB per part); head publication follows segment fsync, uses a uniquely staged,
    fsynced file and atomic same-directory rename, and fsyncs the containing directory. An uncertain
    write/barrier error invalidates all leases on that store; callers reopen and recover before retrying.
    Missing CAS, corrupt/truncated committed prefixes, and missing/forged heads refuse `235` and retain
    evidence. Only bytes strictly beyond a verified committed prefix may be truncated.
    The existing `put_cas_chunked` producer now publishes canonical `FMT-CAS-1` manifests through
    this production adapter: raw bodies retain their BLAKE3 addresses, while a manifest must decode
    and recompute to its requested Merkle-root address. Under the existing exclusive CAS lock, root
    publication verifies every referenced raw chunk and the exact logical byte total, fsyncs the
    unique children and their directory, then publishes/fsyncs the immutable root last. Missing or
    corrupt children, inconsistent totals, wrong roots and existing-byte collisions refuse 235.
    `has_durable_cas_object` recognizes complete verified manifests after reopening and verifies
    child closure again before deduplication. Its read-only observation holds a shared lock on the
    same CAS lock file, so a root cannot be called durable between rename and the publisher's final
    directory barrier. Root publication uses private child verification and never recursively takes
    that shared lock. Empty objects, repeated chunk references and N/N-1 manifest decoding retain
    the existing format semantics; world/tenant isolation and read-only write denial are unchanged.
  - Read-only opens authenticate existing files and never provision or repair storage. Corruption
    diagnostics remain in memory on read-only handles. Shared OS locks on existing cell lock files
    retain a stable read snapshot for the lifetime of a read-only handle; busy writers return `231`
    and readers coexist. `register_projection` also locks its participating cells for the complete
    snapshot/replay when called on a writable handle, and replays actual CASE,
    CUST, SPACE, CONTRACT, TRUST, and OPJ records into a `ProjectionView<WorldRegisterProjection>` with
    its verified high-water mark; missing cell provisioning is an error, never a fabricated empty report.
    Register replay checks each recorded owner against the partition's tenant and world instance.
    A decision from a sibling Sim world refuses 231 even if the target authenticated all the bytes.
    Only Sim accepts synthetic maturity evidence and observed opening care balances.
    A read-only reopen preserves its case, beneficiary, occurrence, effective and performed instants.
    `BoundedCasReader` retains the same world/tenant identity and ordinary-file checks. Its caller
    limit is checked against opened-file metadata before body allocation, then enforced by a fixed
    buffer with one growth-detection byte. Oversized raw bodies/chunks are not materialized or hashed;
    concurrent growth cannot expand the buffer. General `Store` reads retain their existing limits.
  - Real opens refuse `325` (exit 7); Replay write/provision attempts refuse `329` (exit 7). Cross-kind
    accesses refuse `244`; competing/stale/foreign leases refuse `231`; authenticated corruption and
    filesystem failures preserve the ledger's `235` refusal. Projection-as-authority still refuses `243`.
  - External witness/restore certification and concurrent CAS garbage collection are not provisioned.
    Their mutation methods explicitly refuse instead of inheriting successful no-ops. Witness reads
    truthfully return none because this adapter has never accepted a witness. This data store therefore
    makes no rollback-proof authority or external-effect certification claim. Operators must retain
    exclusive ownership of the containing filesystem and use a local filesystem with supported locks,
    atomic same-directory rename, and durable directory fsync. Symlinks and special files are refused;
    this safe-std implementation is not a sandbox against a hostile filesystem owner replacing paths.
  - Tests exercise real close/reopen and sequenced register replay, OS contention in independent handles
    and a subprocess, world-instance/tenant isolation and head transplant rejection, read-only no-write
    behavior, rotation and epoch handover, torn tails, corrupt/truncated/missing heads and CAS, committed
    prefix preservation, lease invalidation after IO failure, and refusal of unsupported authority writes.

- **Implemented E-layer modules (BD-011, BD-023):**
  - `fdcare-runtime::regions`:
    - Capability type aliases (`CapSet<SPAWN, TIME, RANDOM, IO, REMOTE>`, all `RANDOM = false`): `ProcessCaps`,
      `AuthorityCaps`, `LedgerWriterCaps`, `ObjectStoreCaps`, `ComputeCaps`, `GymCaps`, `EpisodeCaps`, `BridgeCaps`,
      `OperationsCaps`; compile-time proofs `NoRandomCap`, `assert_no_random_cap`, `assert_valid_region_cap`.
    - Region specification & golden renderer: `RegionSupervision`, `CapTuple`, `RegionNodeSpec`, `RegionTreeSpec`
      (`m0_default`, `render_golden`, `has_zero_random_caps`), `AUTHORITY_LEDGER_CELLS`, `M0_HOST_BINARY`.
    - Explicit handle passing & kernel bridge: `ServiceHandles`, `ChildRegionContext<Caps>`,
      `AsupersyncCancelProbe<'a, Caps>`, `build_compute_kernel_ctl`.
    - Live & lab runtime control: `EpisodeId`, `CloseReceipt`, `close_runtime_root_checked`,
      `close_lab_region_checked`, `LabRegionTree`, `build_in_process_runtime`, `outcome_is_ok`.
    - Exact read adapter: `run_exact_read` takes a registry-minted kernel, explicit `DcInstant`,
      deterministic step budget, and a `KernelCtl` callback. It requires the registered Exact class
      (refusal 241 for weaker classes), uses the production cancellation bridge under zero-capability
      `ComputeCaps`, and requires bounded drain plus quiescence before returning the callback result.
      `KernelReadRefusal` preserves runtime refusals; a callback's domain error stays a domain result.
      Its unused zero Philox key is only for non-stochastic read kernels and confers no sealer seed,
      verifier upgrade, or authority receipt.
  - `fdcare-runtime::guards`:
    - `RuntimeRefusal` (`510`, `511`, `512`, `513`, `518`, `519`), `RuntimeTraceEvent`, `RuntimeTraceSink`,
      `NoopRuntimeTraceSink`, `VecRuntimeTraceSink`.
    - `SubstrateLockReport`, `verify_stack_lock_and_cargo_lock` (`G-ONE-RUNTIME`), `check_source_for_stray_cx`
      (`G-CX`), `ClosureMetadataSummary`, `GateSub01Receipt`, `inspect_closure_metadata`,
      `extract_asupersync_package_ids_from_metadata_json`, `verify_workspace_gate_sub_01`.
  - `fdcare-runtime::sec`:
    - Constants & capability types: `EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN` (`false` at `0.7.0`),
      `CHILD_INHERITANCE_FLIP_COMMIT` (`bafdd9972`), `ScoringCaps` (`<0,1,0,0,0>`, zero `IO`, zero `RANDOM`).
    - Suite verdicts & receipts: `SecAssertionId` (`A`..`F`), `SecAssertionVerdict`, `GateAsSec01Receipt`.
    - Service-token caveat helpers (`INV-CX-7`): `ServiceCaveatSpec`, `MacaroonCheckError`, `mint_service_macaroon`,
      `has_legacy_third_party_caveat`, `verify_service_macaroon`.
    - ATP plaintext & IO-denial guards: `AtpDirection`, `AtpTransportSecurity`, `AtpPolicyError`,
      `is_strict_loopback_ip`, `check_atp_transport_policy`, `extract_io_capability_denied`.
    - Assertion drivers & monotonicity proofs: `assert_sec_a`..`assert_sec_f`, `run_gate_as_sec_01_suite`,
      `verify_region_tree_cap_monotonicity`, `assert_monotone_child_cap`.
  - `fdcare-runtime::lab` & never-shipped binary `fdcare-lab` (`crates/fdcare-runtime/lab/main.rs`, BD-013):
    - Exact 12 fed oracle roster (`E110`): `FED_ORACLE_NAMES`, `verify_fed_oracle_roster`, `OracleVerdict`.
    - Fault-injecting `Store` (`fdcare_ledger::ledger::Store` impl): `FsyncTarget`, `SeededFaultRule` (`TornWrite`,
      `FsyncError`, `Enospc`), `InjectedFaultRecord`, `FaultInjectingStore`.
    - Harness runner & CLI: `LabSuite` (`A1`, `A2`, `B`, `Sec`, `All`), `LabRunConfig`, `SeedRunRecord`,
      `LabBatchSummary`, `LabHarnessError`, `run_seed_suite`, `run_seed_planted_leak`, `run_lab_batch`, `run_lab_cli`,
      `parse_seed_range`, `parse_lab_cli_args`.
    - Release-exclusion & feature-parity checks: `LAB_HARNESS_BIN_NAME`, `LAB_HARNESS_BIN_PATH`,
      `LabReleaseExclusionReport`, `verify_harness_adr_sub_02_features`,
      `verify_lab_bin_excluded_from_release_artifacts`.
  - `fdcare-runtime::lab_a1` (`GATE-AS-RUN-01 (a1)`, BD-014):
    - Golden await-point constants & types: `A1_SCRIPTED_EVENT_COUNT` (`64`), `A1_AWAIT_POINTS_PER_EVENT` (`6`),
      `A1_TOTAL_AWAIT_POINTS` (`384`), `A1_AWAIT_POINT_NAMES` (`obtain_cx`, `cas_put`, `segment_write`, `fsync`,
      `head_publish`, `ack`), `A1AwaitPoint`, `EnumeratedAwaitPoint`, `A1InjectionKind`, `A1PlantedBug`,
      `A1InjectionPlan`, `A1AssertionFailure`, `A1EnumerationReport`, `A1SingleRunReport`, `A1SeedReport`,
      `A1SeedLogMeta`, `A1BatchReport`.
    - Drivers & audits: `golden_a1_await_points`, `build_scripted_custody_sequence`, `enumerate_a1_await_points`,
      `seed_to_injection_plan`, `run_a1_single_injection`, `run_a1_seed`, `run_a1_seed_with_planted_bug`,
      `run_a1_batch`, `verify_no_catch_unwind_around_asupersync`.
  - `fdcare-runtime::lab_a2` (`GATE-AS-RUN-01 (a2)`, BD-015):
    - Constants & types: `A2_SCRIPTED_EVENT_COUNT` (`64`), `A2_STRUCTURAL_REGION_COUNT` (`6`),
      `A2_STRUCTURAL_REGION_NAMES` (`header`, `len`, `body`, `crc`, `head`, `dir_fsync`), `A2StructuralRegion`,
      `A2FaultKind` (`TornWrite`, `FsyncError`, `Enospc`), `A2PlantedBug` (`EarlyHeadPublish`, `WrongCrcSpan`,
      `InPlaceRepair`, `TruncateInsidePrefix`, `ForgedHead`, `KillWithoutRecoveryLeak`), `A2EventByteLayout`,
      `A2KillTarget`, `A2AssertionFailure`, `A2StoreImageSnapshot`, `A2CoverageHistogram`, `A2SeedLogMeta`,
      `A2SeedReport`, `A2BatchReport`.
    - Drivers & generators: `build_a2_custody_sequence`, `compute_a2_stream_layout`, `seed_to_a2_kill_target`,
      `compute_a2_offset_histogram`, `run_a2_seed`, `run_a2_seed_internal`, `run_a2_seed_with_defect`,
      `run_a2_batch`, `build_clean_reference_a2_store_image`.
  - `fdcare-runtime::lab_b` (`GATE-AS-RUN-01 (b)`, BD-016):
    - Constants & `FMT-SEALER-1` episode framing: `B_DES_EVENTS_PER_EPISODE` (`16`), `B_BATCH_ITEMS_PER_TASK` (`8`),
      `FMT_SEALER_MAGIC` (`FDCR`), `FMT_SEALER_VERSION` (`1`), `FMT_SEALER_MAX_FRAME_LEN` (`1 MiB`),
      `GOLDEN_IDENTITY_SEED` (`42`), `GOLDEN_IDENTITY_DIGEST_SEED_42`, `SealerEpisodeHandle`,
      `SealerEpisodeRequest`, `SealerEpisodeReply`, `SealerEpisodeBoundary`, `encode_sealer_episode_request_frame`,
      `decode_sealer_episode_request_frame`, `encode_sealer_episode_reply_frame`, `decode_sealer_episode_reply_frame`.
    - Lifecycle FSM, scenarios, bugs & reports: `EpisodeLifecycleState` (`Open`, `Running`, `Cancelling`, `Draining`,
      `Quiescent`, `Closed`), `EpisodeLifecycleFsm`, `LabBScenario` (`NormalCompletion`, `CancelDuringRun`,
      `PanicDuringRun`, `CancelDuringClose`, `OutlivingChildTask`), `SingleTaskBatchKind` (`Replicate`, `Ingest`),
      `LabBPlantedBug` (`DrainOnlyClose`, `StrayChildOutsideRegion`, `EarlyCloseReturn`, `TraceFingerprintIdentity`,
      `TaskPerEventSpawning`), `AttemptLogEntry`, `LabBAssertionFailure`, `BSeedLogMeta`, `LabBSeedReport`,
      `LabBBatchReport`.
    - Drivers: `derive_canonical_episode_id`, `run_single_task_batch_check`, `run_b_seed`, `run_b_seed_with_bug`,
      `run_b_scenario`, `run_b_batch`.
  - `fdcare-runtime::wp04_composed` (`e2e:wp-04-m0`, `fdc-program-upi.1.82`):
    - Single-`Cx` root uniqueness guard: `ActiveRootCx`, `SingleCxRegistry` (refuses second independent root `Cx` with
      `FDCARE-REF-510`, exit `8`, fix `"drop or airlock it"`).
    - Unified single-`Cx` composition driver: `SingleCxComposedReport`, `run_single_cx_composed_flow` (drives
      `sec` + `KernelCtl` + `a1` + `a2` + `b` + all 12 fed oracles inside ONE `LabRuntime` and ONE root
      `ProcessRegion(fdcare)` `Cx<ProcessCaps>` with explicit `sec_variant` `"full"` / `"offline_net_denied"`).
    - `fdcare-lab` WP-04 composed step & cross-component negative CLI driver: `run_wp04_lab_cli` (`--wp04-step`,
      `--wp04-neg` covering `510`, `511`, `513`, `518`, `519`, `235`, and `325`).
  - `fdcare-lab --register-operation-retry [dir]` opens a new Sim partition, loses one reply, then
    retries through a fresh engine and store. Independent reads check the original decision, exact
    publication count, historical receipt, current balance and a second occurrence with identical bytes.
    A changed credit under the first identity must refuse 231 even with a fresh basis. The filesystem
    store supplies its full authenticated world and tenant to the sequencer. Separate OS handles exercise
    contention before journal acquisition, after durable commitment and during recovery at every cut.
  - `fdcare-lab --register-restart-m0 <phase> <dir> [reference]` runs one fixed Sim phase
    per process on the `sim:W-custody` partition. Only `seed` creates a directory. The
    clean arm commits the five-register operation without delivering its reply. The fault
    arm first persists half of that operation's real journal frame and recovers the last
    committed prefix. A second interruption stops after eight of twelve cell writes.
    Reopening must refuse a partial projection and an incomplete retry. Recovery publishes
    the four missing writes exactly once. A historical retry must recover the same decision
    even after a third operation. The lab accepts no event bytes or authority from callers.
    Its synthetic act references demonstrate M0 behavior only. The resulting replay
    certificate covers all 32 records, including the three journal decisions.
  - `fdcare-lab --m0-reads-seed <dir> <registries>` (BD-058, binary-private module `lab/m0_reads.rs`): provisions
    the Sim partition `e2e:m0-reads-core` reads, since `xtask` never links this crate (`INV-CX-1`). It writes
    `catalog.toml` (`sim:W-reads`), `keys.toml`, a `FilesystemStore` partition holding the real §10.4 week-1 tape
    and an empty `CELL-CASE`, three stored replay certificates (one minted from a real replay of the tape, one over
    the claims as well, and the first with one certified-output bit flipped) and `ids.txt`. It fetches nothing and refuses an already-provisioned directory.
    It also commits `CELL-CLAIM` through `fdcare_ledger::claims::seed_week_1_claims` with `registries/sources.toml`
    rows (six lane leaves, the derived claim, an A2 none-found claim and a forged copy; Texas skipped `265`) and
    records the leaf, derived, absence and forged claim ids in `ids.txt`.
  - `fdcare-lab --m0-reads-seed <dir> --documented-demand` provisions a separate Sim partition for
    `e2e:demand-source-selection`. It commits two synthetic residence releases and one occurrence release
    with original aggregate payload, terms and manifest dependencies. The same original bytes populate
    a pinned aggregate archive under `archive/` for independent replay. It refuses an existing ledger.
  - `fdcare-lab --m0-reads-seed <dir> --units-probe` provisions a separate Sim partition (`sim:W-reads`, keys
    for `CELL-SITE` and `CELL-CLAIM` only) holding the two cooler-probe readings
    `fdcare_ledger::claims::seed_cooler_probe_claims` commits, and records their ids in `ids.txt` (`probe_p1`,
    `probe_p2`). `e2e:m0-reads-core` reads it with `units map`. It refuses an existing ledger.
  - `fdcare-lab --m0-reads-custody-seed <dir>` (BD-307, binary-private module `lab/m0_reads_custody.rs`): provisions
    the Sim partition `e2e:m0-reads-custody` reads. It writes `catalog.toml` (`sim:W-custody`), `keys.toml`
    (`CELL-OPJ` and the five register cells) and a `FilesystemStore` partition whose case and custody cells hold the
    §15.2 `S0` schedule (`fdcare_world::registers::build_s0_s1_s2_schedules`), committed event by event through
    `RegisterLedgerEngine`, up to the move that fills site 10's four-bay cooler (10 events, 4 cases, 4 units, all
    refrigerated). It invents no event, fetches nothing and refuses an already-provisioned directory.
    The optional `--timely-recovery` and `--late-recovery` cases branch just before the S0 move.
    Each proves that a refused late move leaves the projection and anchor unchanged, reuses the
    operation ID for a Sim loss and recovery, then verifies a fresh read-only replay. The deadlines
    are identical. The second recovery arrives one microsecond late.
  - `fdcare-lab --forecast-register-seed <dir>`, `--statcan-stale-seed <dir>`, `--statcan-stale-release <dir>`
    (BD-061 / BD-039, binary-private module `lab/forecast_register.rs`): provisions Sim forecast and vintage-tape
    `FilesystemStore` partitions (`CELL-FCST` + `CELL-TAPE`) and appends follow-on StatCan releases for
    `e2e:forecast-register` and `e2e:statcan-stale`, since `xtask` never links `fdcare-runtime` (`INV-CX-1`).
  - `fdcare-lab --atlas-seed <dir> <registries> <sites|places>` (BD-043, binary-private module `lab/atlas.rs`): writes
    what is true of each synthetic site to `truth.tsv`, commits its claims to a new Sim `FilesystemStore` partition
    and publishes the AssetbaseCore crossing over them. A number takes the first sites of the national rule;
    `places` takes seven written out by hand for `e2e:wp-09-m0`, and files beside them four altered copies that the
    importer has to refuse.
  - `fdcare-lab --linked-reads-seed <dir>` (WP-23, binary-private module `lab/linked_reads.rs`): for every store folder
    under `<dir>` that has a `plan.tsv`, commits the planned captures, forecasts, resolution and case record to a
    new `FilesystemStore` partition of the world and tenant the plan names, by default `sim:W-linked-reads` and
    `linked-reader`, and writes the forecast identities to `forecasts.tsv`. The captures are the files `xtask` wrote
    for `e2e:m0-linked-reads`; an unknown event refuses. A planned refusal has to come with its code and leave
    both ledger heads where they were.
  - `fdcare-lab --skeleton-m0-run <dir> <registries>` (BD-226, binary-private module `lab/skeleton_m0.rs`): runs
    the M0 Walking Skeleton v0 demonstration trace (`e2e:skeleton-m0`) across all eight §39.1 stages inside the
    sealed Sim world `sim:W-skel-m0` under explicitly `Synthetic` law (`US-TX-PRENEED-2026-SYNTH`), committing
    register events through `RegisterLedgerEngine`. The signed ledger uses the register's release instant
    and exercises two-leg `BilateralCustodyLedger` conservation
    (`CUSTODY_HARM_MARGIN == 0`, residual `0`). The run mints a real `FMT-CERT-1` `Exact` replay certificate stored in
    CAS and writes `stages.txt` (`demonstration=true`, `replaces_machinery_gate=false`, `consumer_facing_bytes=0`).
    Before certification, stage 7 compares the complete typed fold with the
    persisted and reopened projections and checks the same closed anchor.
    A separate canonical fold changes only the trustee. The historical read
    digest must agree and the full comparison must reject it at CELL-TRUST.
    Only the cell, source revision and input digests leave the comparison.
    It fetches nothing, writes zero consumer-facing bytes, refuses an already-provisioned directory, and replaces
    no machinery gate.
- **Planned later M0/M2 types:** `RecoveryCheckpoint` (`FMT-RECOVERY-1`), column provider (`FMT-COLUMN-1`, M2).
- **Determinism class:** Deterministic under seeded `LabRuntime` for GATE-AS-RUN-01; episode/replay identity always
  uses FDC's own BLAKE3 digests (`EpisodeId`), never `asupersync::trace_fingerprint` (`INV-CX-8`).

## Invariants and Guards

- **INV-P7 / G-ONE-RUNTIME:** Main closure resolves exactly one `asupersync` package id (`=0.7.0`, checksum
  `dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2`) with `default-features = false` plus
  `slim-runtime-profile` and `process` only (`ADR-SUB-02`, P-2, P-3).
- **INV-CX-1 / G-CX:** Only `fdcare-runtime` may name `asupersync::{Cx, Scope, Budget, Outcome}`.
- **INV-CX-2:** No region grants `RANDOM` (enforced at compile time by `NoRandomCap`); seeds enter strictly from
  `fdcare-sealer`; kernels receive only `KernelCtl`.
- **INV-CX-3:** One region task per episode/replicate/batch, never per DES event or draw.
- **INV-CX-4:** Never names `franken_kernel::Cx`/`Budget`, `fs_exec::Cx`, or `fsqlite::Cx`.
- **INV-CX-5:** Service handles pass explicitly into every owned child region (`ChildRegionContext::open_child`).
- **INV-CX-6:** Close and hand-over records require `is_quiescent()` in addition to `drain_root_region` (`518`).
- **INV-CX-7:** Runtime service macaroons use first-party caveats or the native protected third-party profile
  (XChaCha20-Poly1305) only; legacy XOR third-party caveats are refused at mint and verification (`519`, exit `7`).
  Legal authority is never modeled as a runtime macaroon.
- **INV-CX-8:** Episode and close receipt identities are FDC BLAKE3 digests, never `trace_fingerprint`.
- **INV-P3 / ODR-02:** Real deployment lane stays closed (Sim and Shadow only).

## Refusals with Exit and Fix

- `FDCARE-REF-510` (`RuntimeIdNotUnique`, exit 8): main resolves `!= 1` asupersync id or wrong checksum; fix:
  `drop or airlock it`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): non-runtime crate names `asupersync` or any crate names a forbidden
  foreign `Cx`; fix: `take KernelCtl`.
- `FDCARE-REF-512` (`BannedDependency`, exit 8): banned crate/feature or lab `!=` prod features; fix: `its airlock row`.
- `FDCARE-REF-513` (`StackLockDrift`, exit 6): `franken-stack.lock` malformed or drifted; fix: `xtask stack drift`.
- `FDCARE-REF-514` (`AirlockDigestMismatch`, exit 8): worker binary or exit-table digest mismatch; fix:
  `rebuild at the pin`.
- `FDCARE-REF-518` (`CloseWithoutQuiescence`, exit 6): close/hand-over before `is_quiescent()`; fix:
  `retry after quiescence`.
- `FDCARE-REF-519` (`LegacyCaveatRefused`, exit 7): legacy XOR third-party macaroon caveat rejected at mint or
  verification (`INV-CX-7`); fix: `protected delegation`.

## No-Claims

- Does not claim `asupersync` is production-proven (E101) or that the process is zero-unsafe once M2 native column
  mapping lands (claims explicit native boundary contracts in `registries/trust_base.toml`, ADR-SUB-12). All §S12
  hard-false flags remain constant false.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** `FD-AS-00` (`asupersync =0.7.0`, checksum
  `dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2`, `default-features = false`,
  `["slim-runtime-profile", "process"]`), admitted in `franken-stack.lock` and clarified in `deny.toml` (`ADR-SUB-07`).
- **Lifts:** None directly (consumes `L-01` via `fdcare-core`).

## Verbs and Gates

- **Verbs:** None directly (exposed via `fdcare doctor --component substrate`, `fdcare stack show`, etc., in `fdcare-cli`).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SUB-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-AS-RUN-01`,
  `GATE-AS-SEC-01`, `GATE-PIN-BUMP`, `GATE-SHIP-01`.

## Split or Retirement Condition

- **Permanent runtime crate:** Never retired. Recovery checkpoints (§29.11) and suite contracts (§29.12) stay modules
  of `fdcare-runtime` so neither track adds a crate (§30.5).
