# CONTRACT — `fdcare-ingest`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Isolated public-data ingestion closure responsible for immutable Day-1 vintage snapshots, source
  mirrors, licence-lane separation (`AssetbaseCore` T0/T1 vs `AssetbaseOdbl` T1-SA joined only by opaque id),
  quarantine, EDGAR public-company parsing, and M2 routing (plan §29.4, §32).
- **Layer:** `INGEST` (satellite closure; plan §29.4, §30.5–§30.6). Links only S0 `fdcare-core` via in-repo path;
  never unified into the main workspace graph. `#![forbid(unsafe_code)]`.
- **Closure:** `ingest` (separate Cargo workspace under `closures/ingest/`, listed in root `[workspace] exclude` with
  its own `Cargo.lock` and `rust-toolchain.toml`).
- **Unlock:** `M0` (BD-002 empty bin shell with zero rider crates; BD-009 adds `snapshot` and `FD-FSQL-00`).

## Owns and Does Not Own

- **Owns:** `mirror`, `sources`, `lanes`, `snapshot`, `quarantine`, `assetbase_core`, `assetbase_odbl`, `edgar`,
  `routing` (M2) (spine §S9).
- **Does not own:** Main-closure runtime (`fdcare-runtime`), domain kernels (`fdcare-claim`, `fdcare-law`,
  `fdcare-world`, `fdcare-gym`), ledger authority cells (`fdcare-ledger`), or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty library and empty `fdcare-ingest` binary only; no `fsqlite` edge and no domain logic.
- **Planned crossing formats (INV-SUB-1):** `SourceManifest` (`FMT-VINTAGE-1`), `FMT-CROSS-1` canonical JSONL / RFC
  4180 CSV crossings with BLAKE3 manifests (`AssetbaseCore`, `AssetbaseOdbl`, vintage snapshots); Parquet/GeoParquet
  stay strictly inside `fdcare-ingest`.
- **Determinism class:** Deterministic canonical byte encoding and BLAKE3 crossing digests; external publisher bytes
  recorded with SHA-256.

## Invariants and Guards

- **INV-SUB-1:** Artifacts cross from `ingest` to `main` strictly as content-addressed `FMT-CROSS-1` CAS objects whose
  BLAKE3 digests main re-derives on open; `fdcare-core` is the sole main crate linked.
- **INV-CX-4:** `fsqlite`'s transitive `asupersync 0.6.2` `Cx` is confined inside `closures/ingest` and never named
  in FDC source.
- **INV-P10:** Direct identifiers and personal data are stripped before storage; no PII in manifests or fixtures.
- **ADJ-12:** ODbL (`T1-SA`) and core (`T0/T1`) records stay separated by opaque `SiteId`/`OriginId` only.
- **ODR-07:** External distribution stays closed (`FDCARE-REF-259`).

## Refusals with Exit and Fix

- `FDCARE-REF-259` (`DistributionRiderBlocked`, exit 7): attempt to export externally under ODR-07; fix:
  `Keep internal (ODR-07: internal through M4)`.
- `FDCARE-REF-260` (`UnlicensedSourceQuarantined`, exit 7): terms digest drifted or source unlicensed; fix:
  `Confirm or re-read terms`.
- `FDCARE-REF-512` (`BannedDependency`, exit 8): unauthorized dependency or rider crate before stack-lock admission;
  fix: `its airlock row`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): linking any main crate other than S0 `fdcare-core`; fix:
  `move the type down`.

## No-Claims

- Preserving a vintage snapshot records what a publisher served on a date; it makes no claim of publisher accuracy,
  completeness, or legal authority. Missing pulls degrade to `Stale`, never silent backfill.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`, `closures/ingest/rust-toolchain.toml`).
- **Consume rows:** None at BD-002; `FD-FSQL-00` (`fsqlite =0.5.1` read-only) enters in BD-009.
- **Lifts:** None.

## Verbs and Gates

- **Verbs:** None directly in `fdcare` CLI (invoked through `fdcare-ingest` airlock binary on M0 allowlist).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-SUB-01`, `GATE-DATA-01`,
  `GATE-DATA-02`, `GATE-PUB-01`.

## Split or Retirement Condition

- **Closure exit condition (§29.4):** Remains an isolated workspace until `UA-FSQL-1` releases an `fsqlite` compatible
  with main's `asupersync` version AND a dedicated ADR approves review/reconvergence; otherwise permanent.
