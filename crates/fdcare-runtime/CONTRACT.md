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
  BD-013…BD-015 add the never-shipped lab harness in `fdcare-runtime/lab/`).

## Owns and Does Not Own

- **Owns:** `regions` (region hierarchy, `CapSet` rows with zero `RANDOM`, explicit service-handle passing `INV-CX-5`,
  cancellation/quiescence protocol `INV-CX-6`, `KernelCtl` population `INV-CX-2`, FDC-digest episode ids `INV-CX-8`),
  `guards` (`G-ONE-RUNTIME`, `G-CX`, `GATE-SUB-01`), `Store` implementations, airlock process execution, M2
  column-mapping provider, recovery checkpoints.
- **Does not own:** Pure domain kernels (`fdcare-core`, `fdcare-claim`, `fdcare-law`, `fdcare-world`, `fdcare-gym`),
  sealed scorer truth or `HumanActModel` (`fdcare-sealer`), reserved-act minting (`fdcare-authd`, M2), or CLI surface
  (`fdcare-cli`). `fdcared` is not created before M2.

## Public Types and Formats with Versions and Determinism Class

- **Implemented E-layer modules (BD-011):**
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
  - `fdcare-runtime::guards`:
    - `RuntimeRefusal` (`510`, `511`, `512`, `513`, `518`), `RuntimeTraceEvent`, `RuntimeTraceSink`,
      `NoopRuntimeTraceSink`, `VecRuntimeTraceSink`.
    - `SubstrateLockReport`, `verify_stack_lock_and_cargo_lock` (`G-ONE-RUNTIME`), `check_source_for_stray_cx`
      (`G-CX`), `ClosureMetadataSummary`, `GateSub01Receipt`, `inspect_closure_metadata`,
      `extract_asupersync_package_ids_from_metadata_json`, `verify_workspace_gate_sub_01`.
- **Planned later M0/M2 types:** `LabRuntime` driver harness bin (BD-013, never shipped), `RecoveryCheckpoint`
  (`FMT-RECOVERY-1`), column provider (`FMT-COLUMN-1`, M2).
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
