# CONTRACT — `fdcare-law`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Effective-dated jurisdictional law packs (`LawPack`), L1 computable editions with statutory known-answer
  tests (KATs), L2 reserved-determination registry, L3 `Indeterminate` coverage map, and legal conservation/guard
  checks (plan §24; Texas primary pack first, Synthetic/Assumed until independent verifier engagement per ODR-06).
- **Layer:** `K` (rank 1; plan §30.5). Depends only on `fdcare-core` (S0) and `fdcare-claim` (K rank 0); Cx-free and
  `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; populated by WP-10 beads).

## Owns and Does Not Own

- **Owns:** `edition`, `kernel`, `conserve`, `guard`, `reserved`, `coverage` (spine §S9).
- **Does not own:** S0 types (`fdcare-core`), claim algebra (`fdcare-claim`), world state or operations
  (`fdcare-world`), storage (`fdcare-ledger`), runtime/I/O (`fdcare-runtime`), or legal advice/compliance claims.

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty crate shell only; no domain logic yet.
- **Planned public types & formats:** `LawPack`, `Edition` (`FMT-EDITION-1`), `RuleOutcome` (`L1`, `L2`, `L3`
  `Indeterminate`), `CoverageMap`, statutory guard evaluators.
- **Determinism class:** `BitwisePortable` pure kernel functions over explicit inputs and `KernelCtl` (INV-P5).

## Invariants and Guards

- **INV-P5 / INV-CX-2:** Cx-free pure kernel; zero I/O, zero ambient clocks, zero `asupersync` dependency.
- **INV-P6:** Legal requirements are tri-state constraints, never priced; never asserts compliance or legal
  requirements.
- **INV-P8 / ADJ-2:** Missing or unverified statutory rows fail closed to `Indeterminate` / reserved.
- **ODR-06:** Editions stay `Synthetic`/`Assumed` until non-author curator ≠ verifier review is recorded.
- **Layer invariant (§30.5):** Never imports `fdcare-world`, `fdcare-gym`, `fdcare-ledger`, or `fdcare-runtime`.

## Refusals with Exit and Fix

- `FDCARE-REF-110` (`RuleEditionMissing`, exit 3): requested jurisdiction/topic/date edition absent; fix:
  `Inspect topic/date, request a cited edition`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempted a reserved statutory act; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): runtime type named in K layer; fix: `take KernelCtl`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): back-edge to a higher layer; fix: `move the type down`.

## No-Claims

- Does not provide legal advice, legal opinions, or compliance certifications. Every edition before independent
  verifier sign-off is explicitly labelled `Synthetic`/`Assumed` (ODR-06), and all §S12 hard-false flags remain false.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002.
- **Lifts:** None (uses S0 pure types and `fdcare-claim` only).

## Verbs and Gates

- **Verbs:** None directly (library crate; CLI exposes law inspection verbs in later beads).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-LAW-VERIFIER-00`, `GATE-LAW-KAT-01`,
  `GATE-LAW-APPLY-01`.

## Split or Retirement Condition

- **Permanent K-layer crate:** Never retired. Jurisdictions are data editions (`LawPack`), never separate crates.
