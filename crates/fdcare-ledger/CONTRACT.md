# CONTRACT — `fdcare-ledger`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Append-only register storage abstraction, BLAKE3 hash chains, content-addressed object store (CAS),
  high-water witnesses, witnessed erasure tombstones, deterministic replay, register-before-resolve forecast registry,
  and vintage tape (plan §10, §12).
- **Layer:** `S1` (plan §30.5). Depends only on `fdcare-core` (S0) and `fdcare-claim` (K); all physical I/O passes
  exclusively through a `Store` trait implemented in layer E (`fdcare-runtime`). `#![forbid(unsafe_code)]`, zero
  `serde`, zero `asupersync`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; populated by BD-012, BD-031, BD-033, BD-034, BD-042).

## Owns and Does Not Own

- **Owns:** `cas`, `ledger`, `witness`, `replay`, `forecast`, `tape` (spine §S9).
- **Does not own:** Direct OS filesystem/socket I/O (`fdcare-runtime` implements `Store`), async runtime
  (`fdcare-runtime`), domain world rules (`fdcare-world`, `fdcare-law`), sealed truth (`fdcare-sealer`, `CELL-GYM`),
  or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Implemented S1 modules (BD-012, Determinism class: `Exact` / `BitwisePortable`, hand-written little-endian
  codecs, zero `serde`, ADR-LEDGER-03):**
  - `fdcare-ledger::cas`:
    - Content-addressed BLAKE3 body digest helpers (`compute_cas_digest`, `verify_cas_bytes`, `CasObjectMeta`,
      `MAX_CAS_OBJECT_BYTES = 16 MiB`) backed by lifted `L-01` (`fdcare-core::lift::hash`).
    - Direct-identifier ingress scanner (`scan_for_direct_identifiers`) enforcing `INV-LEDGER-5` / `INV-P10`
      (`215 PiiInRegister`).
    - Pseudonymous metadata contract types (`ProtectionLabel`, `RetentionClass`, `MetadataContract`,
      `MetadataLabelFailure`, `validate_metadata_contract`, `body_carries_pseudonymous_markers`) binding S0
      `ProtectedLabel` keys and enforcing `ADR-LEDGER-06` (`216 MetadataUnlabelled`).
  - `fdcare-ledger::ledger`:
    - `FMT-LEDGER-1` canonical formats:
      - `CellId` (all §12.3 non-sealed cells; `CELL-GYM` intentionally omitted and refused on parse/decode per
        `INV-LEDGER-3`), `RecordKind` (`ClaimCommit | Supersede | Registration | Resolution | TapeEntry | HumanAct |
        Witness`), `TimeEvidence`, `RecordTime`, `LedgerRecord`, `record_bytes_digest`.
      - `SegmentHeader { magic: b"FDLG", version: u16, cell, epoch }` (`SEGMENT_VERSION_CURRENT = 2`,
        `SEGMENT_VERSION_PREV = 1`; readers accept `N` and `N - 1` and refuse `< N - 1` or `>= N + 1`).
      - `Frame { len: u32 LE <= 16 MiB, record, crc32c }` with pure-Rust RFC 3720 CRC-32C (`crc32c`, framing only)
        and `FrameDecodeError`.
      - `Tag([u8; 32])`, `CellMacKey([u8; 32])` (redacted `Debug`, kept outside every segment file), `CommittedHead`
        (keyed BLAKE3 MAC verified in constant time over `(world, cell, epoch, seq, digest)`).
      - `Anchor(Vec<(CellId, u64, Digest32)>)` converting canonically to S0 `AnchorRef` (`FMT-ANCHOR-1`).
    - Sans-I/O persistence & test harness: `Store` trait, `WriterLease`, `QuarantineInfo`, `StoreOp`, `StoreFault`,
      `InMemoryFaultStore`.
    - Protocol engines: `LedgerWriter` (`open`, `append`, `append_supersede`, `validate_segment_merge_source`,
      `close`), `AppendRequest`, `CommittedRecord`, `verify_cell` (`VerifyReport`), `recover_cell`
      (`RecoveryReport`), `LedgerReader` (`snapshot_anchor`, `read_committed_records`, `read_at_anchor`).
    - Structured non-PII tracing: `LedgerTraceEvent` (`to_jsonl`), `TraceSink`, `NoopTraceSink`, `VecTraceSink`.
    - Local refusals (migrated onto `fdcare-core::refusal::Refusal` in BD-028): `LedgerRefusal`.
- **Planned later M0 modules (BD-031, BD-033, BD-034, BD-042):** 4 MiB fanout-16 Merkle `CasObject` (`FMT-CAS-1`),
  segment rotation, `OperationJournalEntry` (`FMT-OPJ-1`), `HighWaterWitness`, `ErasureTombstone`, `replay`,
  `VintageTape` (`FMT-TAPE-1`), `ForecastRegistry` (`FMT-FCST-1`).
- **Determinism class:** `Exact` / `BitwisePortable` hash-chain and CAS serialization using lifted BLAKE3 (`L-01`).

## Invariants and Guards

- **INV-LEDGER-1:** Authority records are append-only, CRC-32C-framed, and BLAKE3 hash-chained; one exclusive writer
  per `(world, cell, epoch)`; monotonic contiguous `seq`; corrections append `RecordKind::Supersede` and keep
  historic bytes untouched.
- **INV-LEDGER-3:** `CELL-GYM` is unrepresentable in `CellId` and refused on name parse or wire decode; agent-side
  storage never opens sealed truth cells.
- **INV-LEDGER-4:** `Sim`, `Replay`, and `Shadow` segments never merge into a `Real` ledger or across distinct
  `WorldKind` lanes (`244 CrossWorldMerge`, exit `3`).
- **INV-LEDGER-5 / INV-P10:** No direct personal identifier enters any ledger record or CAS object outside an
  encrypted tenant vault (`215 PiiInRegister`, exit `7`); persistent pseudonymous metadata carries a protected label,
  purpose, and retention class (`216 MetadataUnlabelled`, exit `7`). Zero PII enters structured trace events or logs.
- **INV-LEDGER-6 / Crash safety (GATE-LEDGER-01 / GATE-AS-RUN-01(a2)):** Publish executes in strict durability order:
  CAS durable -> segment bytes durable -> authenticated `CommittedHead` durable -> directory entries fsynced. On
  restart, only bytes strictly beyond the independently verified `CommittedHead` may be abandoned as an incomplete
  tail; any corruption, MAC forgery, or truncation inside the committed prefix quarantines the cell (`235`, exit `8`)
  and preserves raw bytes untouched. Readers consume only committed records at dependency-closed anchors (`232`).
- **INV-P4:** Forecasts are registered before their resolution data exist (enforced in BD-033).
- **Layer invariant (§30.5):** Zero direct `asupersync` imports; I/O only through `Store`.

## Refusals with Exit and Fix

- `FDCARE-REF-215` (`PiiInRegister`, exit `7`): direct identifier in register or CAS payload; fix:
  `write the TenantDecedentKey only; personal data stay in the tenant vault (INV-P10)`.
- `FDCARE-REF-216` (`MetadataUnlabelled`, exit `7`): pseudonymous metadata without protected label, purpose, or
  retention class; fix: `attach the protected label, purpose and retention class (ADR-LEDGER-06)`.
- `FDCARE-REF-231` (`WriterConflict` / `SequenceViolation`, exit `6`): competing writer on the same `(world, cell,
  epoch)` or non-contiguous/reused `seq`; fix: release/fence competing writer or append at contiguous `seq`.
- `FDCARE-REF-232` (`DanglingReference`, exit `6`): dependency or anchor reference missing or uncommitted; fix:
  names the unresolvable `(cell, seq)` and its anchor (`AnchorRef`).
- `FDCARE-REF-233` (`StaleAnchor`, exit `6`): anchor stale or below a `HighWaterWitness` (recovery quarantine); fix:
  `fdcare ledger head`.
- `FDCARE-REF-235` (`DigestMismatch`, exit `8`): body/prev/CRC/len corruption, forged `CommittedHead` MAC, torn
  committed prefix, or unsupported segment header version; quarantines cell and keeps bytes untouched; fix:
  `never repaired in place; fdcare ledger verify --cell <cell>`.
- `FDCARE-REF-244` (`CrossWorldMerge`, exit `3`): cross-world append or segment merge; fix:
  `worlds never merge (INV-P3)`.
- `FDCARE-REF-248` (`OversizeFrame` / `InvalidInput`, exit `3`): frame record outside `1..=16 MiB` or malformed
  canonical bytes; fix: supply valid canonical `FMT-LEDGER-1` frame within 16 MiB.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit `8`): runtime type named in S1; fix: `take KernelCtl`.
- `FDCARE-REF-518` (`CloseWithoutQuiescence`, exit `6`): hand-over or close recorded before quiescence; fix:
  `retry after quiescence`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit `8`): dependency on E, U, B, or T; fix: `move the type down`.
- `FDCARE-REF-618` (`SealedCellForbidden`, exit `8`): attempt to access `CELL-GYM` from agent-side ledger code; fix:
  `CELL-GYM is sealer-only and unreachable from the agent account (INV-LEDGER-3)`.

## No-Claims

- Hash-chain integrity, CRC-32C framing, and `CommittedHead` MAC verification prove tamper evidence of recorded bytes
  only — never the factual truth, identity verification, custody attestation, disposition authorization, remains
  release, trust funding, or legal validity of the underlying real-world act (§S12 hard-false flags remain constant
  false).
- Direct-identifier ingress scanning is a defense-in-depth register guard and does not certify statistical
  anonymization (which requires a recorded re-identification assessment per `ADR-LEDGER-06`).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None (zero external dependencies; depends solely on `fdcare-core` and `fdcare-claim`).
- **Lifts:** Consumes `L-01` (`fdcare-core::lift::hash`) via `fdcare-core`; owns no direct lift files.

## Verbs and Gates

- **Verbs:** None directly (library crate; surfaced by `fdcare-cli` ledger/tape verbs in BD-058).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-LEDGER-01`, `GATE-ANCHOR-01`,
  `GATE-TAPE-01`, `GATE-AS-RUN-01(a)`.

## Split or Retirement Condition

- **Permanent S1 storage crate:** Never retired. No split planned through M4.
