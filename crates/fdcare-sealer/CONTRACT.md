# CONTRACT — `fdcare-sealer`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Out-of-process security boundary holding sealed world truth, RNG seeds, scorer secrets, synthetic
  canaries, `WorldDecedentKey` mappings, and Sim `HumanActModel` personas under a dedicated OS user account so agent
  processes cannot inspect or tamper with evaluation truth (ADR-GYM-03, ADR-SCOPE-04, INV-P1).
- **Layer:** `B` (security-boundary binary; plan §30.5). Std-only; may depend only on S0 (`fdcare-core`) and K;
  nothing in the workspace may depend on `fdcare-sealer`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 empty bin shell; BD-010 implements `FMT-SEALER-1` protocol and peer-uid checks).

## Owns and Does Not Own

- **Owns:** `fdcare-sealer` binary, `FMT-SEALER-1` Unix-socket frame server (client socket 0660 and admin socket
  0600), peer-uid checks (`SO_PEERCRED` on Linux, `getpeereid` on macOS), sealed truth, seeds, scorer secrets,
  canaries, and Sim `HumanActModel`.
- **Does not own:** Policy evaluation harness (`fdcare-gym`), production authority (`fdcare-authd`, M2), async runtime
  (`fdcare-runtime`, stays std-only synchronous), or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty binary entry point only; no protocol or scoring logic yet.
- **Planned protocol & formats:** `FMT-SEALER-1` v1 framed binary messages (`u32` LE length <= 1 MiB, magic `FDCR`,
  `u16` LE version, hand-written canonical encoding, CRC-32C; never serde).
- **Determinism class:** `BitwisePortable` deterministic seed streams and canonical frame encoding.

## Invariants and Guards

- **INV-P1 / ADR-SCOPE-04:** Runs under a separate OS user; rejects client connections from its own uid (`618`) and
  rejects admin calls from any uid other than its own.
- **INV-P3:** Never mints Shadow or Real `HumanAct` tokens (Sim `HumanActModel` only).
- **INV-P8:** Agent actions never represent reserved human acts; only `HumanActModel` mints Sim human acts.
- **Layer invariant (§30.5):** Std-only closure; zero `asupersync` dependency; zero reverse dependencies from any
  other crate in main or satellites.

## Refusals with Exit and Fix

- `FDCARE-REF-325` (`Real closed`, exit 7): any request for a Real lane; fix: `fdcare world list`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): unauthorized reserved-act attempt; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): any crate depending on `fdcare-sealer` or sealer depending on E/U/T;
  fix: `move the type down`.
- `FDCARE-REF-618` (`Sealer separation absent`, exit 7): missing OS-user separation or peer uid check failure; fix:
  `fdcare doctor --component sealer`.

## No-Claims

- Process isolation defends against in-process and same-account tampering; it does not defend against a compromised
  root/host administrator. Sim `HumanActModel` outputs never certify real-world human compliance (§S12 flags constant
  false). Internal use only through M4 (ODR-07).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None (std-only).
- **Lifts & analogues:** `A-05` (`fmine-gen/src/seal.rs` Pattern analogue only, upgraded to process boundary per
  INV-P1; no lifted code).

## Verbs and Gates

- **Verbs:** None directly (binary `fdcare-sealer` on M0 allowlist; queried over Unix socket).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-SEAL-01` (re-run at
  every milestone).

## Split or Retirement Condition

- **Permanent security-boundary binary:** Never merged back into `fdcare-gym` or `fdcare-runtime`. Production Shadow
  authority is a separate M2 binary (`fdcare-authd`), not a split of `fdcare-sealer`.
