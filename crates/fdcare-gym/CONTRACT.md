# CONTRACT — `fdcare-gym`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Confirmation-request evaluation gym implementing world specs, hashed `PolicyArtifact` handling, the
  baseline slate (BL-0…BL-7, N-POS), pre-tax cash and terminal-mark scoring `S`, exploit detectors, known answers
  (`KA-DC-*`), planted exploits (`PX-DC-*`), evaluation lanes, and the five non-authoritative receipt types (plan §26).
- **Layer:** `K/E` (K rank 3; plan §30.5). Scoring kernels are Cx-free and depend only on `fdcare-core`,
  `fdcare-claim`, `fdcare-law`, and `fdcare-world`; `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; populated by WP-19 M0+ beads).

## Owns and Does Not Own

- **Owns:** `world_spec`, `policy`, `slate`, `score`, `mark`, `detect`, `ka`, `px`, `lane`, `receipt` (spine §S9).
- **Does not own:** Sealed truth, seeds, scorer secrets, canary answers, or `HumanActModel` (`fdcare-sealer`, own OS
  user), `asupersync` runtime (`fdcare-runtime`), `SimFold` (`fdcare-acct::simfold`), or production authority.

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty crate shell only; no domain logic yet.
- **Planned public types & formats:** `ConfirmationRequest`, `PolicyArtifact`, `InferenceContract`, `ScoreCard`,
  `ForecastRecord`, `ConversationCertificate`, `ClassCertificate`, `CompositionReceipt`, `StrategicReceipt`.
- **Determinism class:** `BitwisePortable` for scoring, mark, and known-answer kernels (INV-P5).

## Invariants and Guards

- **INV-P1:** Never links or reads `fdcare-sealer` state in-process; communicates only across the process boundary.
- **INV-P3 / ODR-02:** Sim/Replay/Shadow gym receipts never satisfy a Real release guard; Real stays closed.
- **INV-P11:** Obligations past the horizon are marked by the harness, never by the policy.
- **ODR-03:** Custody-harm promotion margin is 0 across every exposure channel.
- **Layer invariant (§30.5, ADJ-5):** `fdcare-gym::score` has zero edges to `fdcare-acct::simfold`; gym never calls
  an external physics worker directly.

## Refusals with Exit and Fix

- `FDCARE-REF-325` (`Real closed`, exit 7): attempt to promote or execute in Real lane; fix:
  `fdcare world list` ("Real stays closed through M4").
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): runtime type named inside scoring kernels; fix: `take KernelCtl`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): edge to `fdcare-sealer`, `fdcare-runtime`, or `fdcare-acct::simfold`;
  fix: `move the type down`.
- `FDCARE-REF-618` (`Sealer separation absent`, exit 7): sealer boundary missing or same-uid; fix:
  `fdcare doctor --component sealer`.

## No-Claims

- None of the five gym receipt types conveys operational authority or converts into another receipt type (§S7 item 4).
- Does not claim real-world policy performance from synthetic worlds alone; all §S12 hard-false flags stay constant
  false. Under ODR-07, gym binaries and runnable receipts remain internal through M4 (`FDCARE-REF-259`).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002.
- **Lifts & analogues:** `A-04` (`fs-g1-train` reset/step interface pattern, no code); `A-05` (`fmine-gen/src/seal.rs`
  pattern only, replaced by process-isolated `fdcare-sealer`).

## Verbs and Gates

- **Verbs:** None directly (library crate; exposed via `fdcare-cli`).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-GYM-KA-01`, `GATE-GYM-MARK-01`,
  `GATE-GYM-INFER-01`, `GATE-SEAL-01`.

## Split or Retirement Condition

- **Permanent gym crate:** Never retired. No crate split planned; sealed state stays permanently isolated in
  `fdcare-sealer`.
