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

- **Shell state (BD-002):** Empty module shells only; no domain logic yet.
- **Planned public types & frozen formats:** `ids` opaque newtypes and `AnchorRef` (§9.4, BD-305); `units` `Qty` and
  bases, `money` `i128` minor-unit money (§8, BD-025); `time` `CivilDate`, `DcInstant`, legal clocks, MMWR weeks
  (§8, BD-026); `count` `CountCell` (`FMT-SUPP-CELL-1`, BD-305); `rights` `SourceRights`, `LicenceLane`, `LineageNode`,
  `CrossingContract`, `VerificationStatus`, `WonderCell`, `DocRef` (§32.4, BD-009); `acts` shared act vocabulary
  (§12.4); `refusal` `RefusalCode`, exit sub-families, `RecoveryClass` (§11.4, BD-028); `registry` TOML loaders
  (BD-007); `kernelctl` `KernelCtl` (§12.4, BD-011); `lift` L-01…L-04 (`hash`, `det`, `philox`, `eproc`, §30.7).
- **Determinism class:** `BitwisePortable` for all S0 pure types and lifts (ADR-DET-01); zero clock/entropy reads.

## Invariants and Guards

- **INV-P2:** No numeric quantity without units, support, as-of time, and evidence class.
- **INV-P5 / INV-CX-2:** Pure functions only; zero I/O, zero ambient clock, zero `asupersync` dependency.
- **INV-P10 / INV-ID-1:** No identifier derived from decedent or family names, addresses, or day-precision birth dates.
- **Layer invariant (§30.5):** `fdcare-core` has zero Cargo dependencies (`unit:xtask::workspace`, GATE-LAYER-01).
- **Pin policy P-5:** No `#![feature(...)]` attributes.

## Refusals with Exit and Fix

- `FDCARE-REF-100` (`UnregisteredUnit`, exit 3): cross-basis, currency, or unregistered unit mismatch; fix:
  `fdcare units dialect show <src>`.
- `FDCARE-REF-246` (`KeySpaceMismatch`, exit 3): cross-key-space join without `TransferReceipt`; fix:
  `fdcare key show <id>`.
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

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31` and stable `1.100`).
- **Consume rows:** None (zero external dependencies).
- **Lifts (added in later M0 beads, never edited in place per INV-SCOPE-3):**
  - `L-01` (`FD-FSIM-LIFT`): `fs-blake3/src/lib.rs` -> `fdcare-core::lift::hash`
  - `L-02` (`FD-FSIM-LIFT`): `fs-math/src/{det,det/extended,dd,eft,payne}.rs` -> `fdcare-core::lift::det`
  - `L-03` (`FD-FSIM-LIFT`): `fs-rand/src/philox.rs` -> `fdcare-core::lift::philox`
  - `L-04` (`FD-FSIM-LIFT`): `fs-eproc/src/{lib,bernoulli,hardening}.rs` -> `fdcare-core::lift::eproc`

## Verbs and Gates

- **Verbs:** None directly (library crate consumed by CLI verbs via higher layers).
- **Gates:** `GATE-TOOLCHAIN-01` (nightly workspace check + stable `1.100` S0 check), `GATE-LAYER-01`,
  `GATE-CONTRACT-01`, `GATE-UNIT-01`, `GATE-TIME-01`, `GATE-SCALAR-01`, `GATE-LIFT-01`.

## Split or Retirement Condition

- **Permanent spine crate:** Never retired. No split is planned; if any module requires non-std dependencies, that
  dependency belongs in a higher layer (`K`, `S1`, `E`), never in `fdcare-core`.
