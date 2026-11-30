# CONTRACT — `fdcare-claim`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Epistemic spine implementing `Claim`, evidence classes, knowledge states, measurand families, absence
  classes, uncertainty/unknown forms, no-laundering (NL-1…NL-20) composition laws, claim guards, and the no-claim
  lexicon (plan §7, §11).
- **Layer:** `K` (rank 0; plan §30.5). Depends only on S0 (`fdcare-core`); Cx-free and `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; populated by WP-04 and WP-05 M0 beads).

## Owns and Does Not Own

- **Owns:** `claim`, `measurand`, `absence`, `uu`, `guards`, `noclaim` (spine §S9).
- **Does not own:** S0 primitives (`fdcare-core`), append-only ledger storage (`fdcare-ledger`), law editions
  (`fdcare-law`), world registers (`fdcare-world`), async runtime (`fdcare-runtime`), or I/O.

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty crate shell only; no domain logic yet.
- **Planned public types:** `Claim`, `ClaimView` (citing `fdcare_core::ids::AnchorRef`, never `fdcare_ledger::Anchor`),
  evidence classes, knowledge states, measurand families, absence classes, no-claim guard results.
- **Determinism class:** `BitwisePortable` pure kernel functions taking explicit inputs and `KernelCtl` (INV-P5).

## Invariants and Guards

- **INV-P2:** Every numerical claim carries units, support, as-of time, and evidence class.
- **INV-P5 / INV-CX-2:** Cx-free pure kernel; zero I/O, zero ambient clocks, zero `asupersync` dependency.
- **Layer invariant (§30.5):** Public types name only S0 types from `fdcare-core`; never imports `fdcare-law`,
  `fdcare-world`, `fdcare-gym`, `fdcare-ledger`, or `fdcare-runtime`.
- **No-laundering (NL-1…NL-20):** Composition never upgrades evidence class or erases absence/no-claim provenance.

## Refusals with Exit and Fix

- `FDCARE-REF-200` (`NoClaimInDomain`, exit 3): claim validity edge breached; fix:
  `names the validity edge; fdcare claim why <id>`.
- `FDCARE-REF-210` (`ThirdPartyEvidenceMissing`, exit 3): required external evidence absent; fix:
  `attach the trustee or bank statement`.
- `FDCARE-REF-490` (`NoClaimWording`, exit 7): forbidden compliance/attestation wording detected; fix:
  `fdcare robot-docs lexicon`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): runtime type named in K layer; fix: `take KernelCtl`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): import from layer above K rank 0; fix: `move the type down`.

## No-Claims

- Enforces the twelve constant-false hard-false flags of §S12; never asserts regulatory compliance, identity
  verification, custody attestation, disposition authorization, remains release, trust funding, care-fund adequacy,
  consumer disclosure, legal requirement, inventory saleability, financial statement, or execution authorization.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002.
- **Lifts & analogues (added in later M0 beads; never edited in place per INV-SCOPE-3):**
  - `L-05` (`FD-MINE-00`): `fmine-claim` claim-algebra files (`label`, `refclass`, `representation`, `dag` -> `cone`,
    `origin` -> `evidence_origin`) + `fmine-evidence/src/epistemic.rs` (§30.7).
  - `A-01` (Pattern, no code): `fs-evidence` colour algebra analogue.

## Verbs and Gates

- **Verbs:** None directly (library crate; surfaced by `fdcare-cli` verbs at M0+).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-CLAIM-01`, `GATE-NOCLAIM-01`,
  `GATE-LIFT-01`.

## Split or Retirement Condition

- **Permanent K-layer crate:** Never retired. No split planned through M4.
