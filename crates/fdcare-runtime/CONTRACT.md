# CONTRACT — `fdcare-runtime`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Sole owner of `asupersync` (`=0.7.0`, added in BD-011) in the main closure. Hosts the structured region
  tree (`ProcessRegion`, `AuthorityRegion`, `ComputeRegion`, `GymRegion`, `BridgeRegion`, `OperationsRegion`), explicit
  service handles, `Store` implementations for `fdcare-ledger`, `KernelCtl` population for Cx-free kernels, M2 column
  storage provider (`FMT-COLUMN-1`), and recovery checkpoints (`FMT-RECOVERY-1`) (plan §29.6, §29.11).
- **Layer:** `E` (plan §30.5). May depend on S0, K, and S1 crates below it; never depended on by S0, K, S1, or
  `fdcare-sealer`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell with zero rider crates; BD-011 adds `asupersync =0.7.0`, region tree, and never-shipped
  lab harness in `fdcare-runtime/lab/`).

## Owns and Does Not Own

- **Owns:** Region hierarchy, explicit service-handle passing (INV-CX-5), cancellation/quiescence protocol (INV-CX-6),
  `Store` implementations, airlock process execution, M2 column-mapping provider, recovery checkpoints.
- **Does not own:** Pure domain kernels (`fdcare-core`, `fdcare-claim`, `fdcare-law`, `fdcare-world`, `fdcare-gym`),
  sealed scorer truth or `HumanActModel` (`fdcare-sealer`), reserved-act minting (`fdcare-authd`, M2), or CLI surface
  (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty crate shell only; no `asupersync` dependency and no domain logic yet.
- **Planned public types & formats:** Region constructors (`ProcessRegion`, `AuthorityRegion`, `ComputeRegion`,
  `GymRegion`, `BridgeRegion`, `OperationsRegion`), `RecoveryCheckpoint` (`FMT-RECOVERY-1`), column provider
  (`FMT-COLUMN-1`, M2), `LabRuntime` driver harness (never shipped).
- **Determinism class:** Deterministic under seeded `LabRuntime` for GATE-AS-RUN-01; episode/replay identity always
  uses FDC's own digests, never `asupersync::trace_fingerprint` (INV-CX-8).

## Invariants and Guards

- **INV-P7 / G-ONE-RUNTIME:** Main closure resolves exactly one `asupersync` package id (`=0.7.0`) with
  `default-features = false` plus `slim-runtime-profile` and `process` only (ADR-SUB-02, P-2, P-3).
- **INV-CX-1 / G-CX:** Only `fdcare-runtime` may name `asupersync::{Cx, Scope, Budget, Outcome}`.
- **INV-CX-2:** No region grants `RANDOM`; seeds enter strictly from `fdcare-sealer`.
- **INV-CX-4:** Never names `franken_kernel::Cx`, `fs_exec::Cx`, or `fsqlite::Cx`.
- **INV-CX-5:** Service handles pass explicitly into every owned child region.
- **INV-CX-6:** Close and hand-over records require `is_quiescent()`, never `drain_root_region` alone.
- **INV-P3 / ODR-02:** Real deployment lane stays closed (Sim and Shadow only).

## Refusals with Exit and Fix

- `FDCARE-REF-510` (`RuntimeIdNotUnique`, exit 8): main resolves != 1 asupersync id or wrong checksum; fix:
  `drop or airlock it`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): non-runtime crate names a runtime type; fix: `take KernelCtl`.
- `FDCARE-REF-512` (`BannedDependency`, exit 8): banned crate/feature or lab != prod features; fix: `its airlock row`.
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
- **Consume rows:** None at BD-002; `FD-AS-00` (`asupersync =0.7.0`, `default-features = false`,
  `["slim-runtime-profile", "process"]`) admitted in BD-011/BD-020.
- **Lifts:** None.

## Verbs and Gates

- **Verbs:** None directly (exposed via `fdcare doctor --component substrate`, `fdcare stack show`, etc., in `fdcare-cli`).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SUB-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-AS-RUN-01`,
  `GATE-AS-SEC-01`, `GATE-PIN-BUMP`, `GATE-SHIP-01`.

## Split or Retirement Condition

- **Permanent runtime crate:** Never retired. Recovery checkpoints (§29.11) and suite contracts (§29.12) stay modules
  of `fdcare-runtime` so neither track adds a crate (§30.5).
