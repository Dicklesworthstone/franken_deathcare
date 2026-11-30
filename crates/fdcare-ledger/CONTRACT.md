# CONTRACT — `fdcare-ledger`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Append-only register storage abstraction, BLAKE3 hash chains, content-addressed object store (CAS),
  high-water witnesses, witnessed erasure tombstones, deterministic replay, register-before-resolve forecast registry,
  and vintage tape (plan §10, §12).
- **Layer:** `S1` (plan §30.5). Depends only on `fdcare-core` (S0) and `fdcare-claim` (K); all physical I/O passes
  exclusively through a `Store` trait implemented in layer E (`fdcare-runtime`). `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; populated by BD-012, BD-033, and WP-06/WP-08 beads).

## Owns and Does Not Own

- **Owns:** `cas`, `ledger`, `witness`, `replay`, `forecast`, `tape` (spine §S9).
- **Does not own:** Direct OS filesystem/socket I/O (`fdcare-runtime` implements `Store`), async runtime
  (`fdcare-runtime`), domain world rules (`fdcare-world`, `fdcare-law`), or sealed truth (`fdcare-sealer`).

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty crate shell only; no domain logic yet.
- **Planned public types & formats:** `Store` trait, `LedgerWriter` (sans-I/O protocol over `Store`), `Anchor`
  (`FMT-ANCHOR-1`), `Frame`, `HighWaterWitness`, `ErasureTombstone`, `VintageTape`, `ForecastRegistry`.
- **Determinism class:** `BitwisePortable` hash-chain and CAS serialization using lifted BLAKE3 (`L-01`).

## Invariants and Guards

- **INV-P4:** Forecasts are registered before their resolution data exist.
- **INV-P10:** No decedent or family PII in logs, shared fixtures, or public artifacts; persistent pseudonymous keys
  respect `ProtectedLabel` erasure rules.
- **Crash safety (GATE-LEDGER-01 / GATE-AS-RUN-01(a2)):** Recovery after torn write, fsync error, or ENOSPC yields a
  prefix-closed hash chain with zero lost or duplicated custody events.
- **Layer invariant (§30.5):** Zero direct `asupersync` imports; I/O only through `Store`.

## Refusals with Exit and Fix

- `FDCARE-REF-233` (`StaleAnchor`, exit 6): anchor stale or below a `HighWaterWitness` (recovery quarantine); fix:
  `fdcare ledger head`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): runtime type named in S1; fix: `take KernelCtl`.
- `FDCARE-REF-518` (`CloseWithoutQuiescence`, exit 6): hand-over or close recorded before quiescence; fix:
  `retry after quiescence`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): dependency on E, U, B, or T; fix: `move the type down`.

## No-Claims

- Hash-chain integrity proves tamper evidence of recorded bytes, never the factual truth, identity verification, or
  legal validity of the underlying real-world act (§S12 hard-false flags remain constant false).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002 (uses `fdcare-core::lift::hash` L-01 once lifted in BD-012).
- **Lifts:** Consumes `L-01` via `fdcare-core`; owns no direct lift files.

## Verbs and Gates

- **Verbs:** None directly (library crate; surfaced by `fdcare-cli` ledger/tape verbs).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-LEDGER-01`, `GATE-ANCHOR-01`,
  `GATE-TAPE-01`, `GATE-AS-RUN-01(a)`.

## Split or Retirement Condition

- **Permanent S1 storage crate:** Never retired. No split planned through M4.
