# CONTRACT — `fdcare-ingest`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Isolated public-data ingestion closure responsible for immutable Day-1 vintage snapshots, source
  mirrors, licence-lane separation (`AssetbaseCore` T0/T1 vs `AssetbaseOdbl` T1-SA joined only by opaque id),
  quarantine, EDGAR public-company parsing, and M2 routing (plan §29.4, §32).
- **Layer:** `INGEST` (satellite closure; plan §29.4, §30.5–§30.6). Links only S0 `fdcare-core` via in-repo path;
  never unified into the main workspace graph. `#![forbid(unsafe_code)]`.
- **Closure:** `ingest` (separate Cargo workspace under `closures/ingest/`, listed in root `[workspace] exclude` with
  its own `Cargo.lock` and `rust-toolchain.toml`).
- **Unlock:** `M0` operator aggregate snapshot capture; zero rider crates. Provider fetching and the
  `FD-FSQL-00` reader remain separate additions.

## Owns and Does Not Own

- **Owns:** `mirror`, `sources`, `lanes`, `snapshot`, `quarantine`, `assetbase_core`, `assetbase_odbl`, `edgar`,
  `routing` (M2) (spine §S9).
- **Does not own:** Main-closure runtime (`fdcare-runtime`), domain kernels (`fdcare-claim`, `fdcare-law`,
  `fdcare-world`, `fdcare-gym`), ledger authority cells (`fdcare-ledger`), or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Implemented crossing:** `SourceManifest` (`FMT-VINTAGE-1`, version 1) is canonical JSONL, decoded in shared
  S0 `fdcare_core::rights::vintage` and re-exported by `fdcare_ingest::vintage`. Sorted fixed keys, decimal integer
  scalars, explicit null optionals, one trailing LF, and complete canonical S0 rights bytes in lowercase
  `rights_canonical` hex. Decoders reject unknown/duplicate fields, altered rights, alternate encodings and
  extra records. Both SHA-256 checksums and BLAKE3 CAS identities cover the exact aggregate and terms bytes.
- **Implemented adapter:** `aggregate-measurements-v1`, a bounded unquoted RFC4180 CSV subset. It accepts
  operator-prepared aggregate exports for the two WONDER provisional lanes, WONDER final, StatCan 13-10-0768,
  BLS SEGD02 and SCI/Carriage issuer KPI. It does not fetch or parse native provider documents. TX T2 inputs
  refuse 265 until a licensed adapter can preserve their obligations; ODbL and other sources are not admitted.
- **Other crossings:** Assetbase, EDGAR document extraction, Parquet/GeoParquet, routing and full lineage
  crossings remain unimplemented. They are not accepted by the aggregate adapter.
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
- This operator capture records when the prepared aggregate was first held here. It does not independently
  witness a provider's publication time or complete human-gated Day-1 capture. The operator supplies release
  availability and stripped aggregate declarations; the program validates the schema and pins the declaration
  to the exact content. It cannot prove arbitrary opaque identifiers contain no personal information.

## Operator Aggregate Capture

```text
fdcare-ingest snapshot --root /absolute/trusted/ingest --config capture.toml --data aggregate.csv --terms terms.txt
```

The root must be an absolute directory without symlink components or group/world write access. Configure main's
`FDCARE_INGEST_ROOT` with that same trusted operator directory. No source file, category, or realized outcome is
accepted through the agent-facing forecast resolver. The resolver reads a precommitted source binding and maps
the authenticated integer measurement through its frozen cutpoints.

The capture configuration is a strict flat TOML subset. Unknown or repeated keys are refused. A minimal BLS
configuration is:

```toml
source_id = "2.04"
resolver_lane = "cpi-segd02"
data_vintage = "2026-11"
endpoint_url = "https://api.bls.gov/publicAPI/v2/timeseries/data/"
release_available_lo_micros = 1793491200000000
expected_terms_sha256 = "<64 lowercase hex characters of the accepted terms file>"
aggregate_only = true
pii_stripped = true
```

`pop_vintage` is required for mortality lanes and `edition` for WONDER; both are quoted opaque identifiers.
`acquisition` is an optional opaque identifier. Capture time and UTC pull date always come from the ingest
process clock. Release availability cannot be in the future. Source, endpoint host, rights, storage lane and
maximum age are checked against the supported catalog entries. Endpoints must be HTTPS on the corresponding
publisher host, without userinfo, query strings or fragments. The initial terms checksum is explicitly accepted
by the operator config and pinned source-wide. Any later change refuses 260, even for a new vintage; there is no
automatic terms acceptance or relaxation flow.

The aggregate header is exactly:

```csv
question,slot,measurand,region,horizon_days,value_microunits,status
```

Each row has the seven columns above. Identifiers are opaque ASCII letters/digits plus `_.:-`, at most 128
bytes. `horizon_days` is a canonical positive integer, at most 36,525. `observed` rows contain a signed i64
measurement in exact microunits of the named measurand; `suppressed`, `withdrawn` and `source-gone` rows have an
empty value. Suppression is never converted to zero or another point estimate. Quoting, free-text columns,
duplicate full selectors, unknown statuses, floats, NaN, exponent notation, signed zero and extra columns are
refused. Files end with LF, with LF or CRLF rows; maximum sizes are 16 MiB/100,000 observations, 1 MiB terms,
and 16 KiB configuration/manifest. Full row validation precedes publication of data or receipts.

WONDER is count-only in this adapter: each opaque measurand denotes a death count, and observed values must be
integral counts of at least ten (at least 10,000,000 microunits and divisible by 1,000,000). Values from zero through nine,
negative/fractional counts refuse 255. Suppressed rows carry no number. Mortality-rate
crossings need associated count/support evidence, which this adapter does not supply. Population vintage
remains mandatory provenance on WONDER captures.

Committed paths under the root are:

| Path | Meaning |
| --- | --- |
| `objects/<blake3>` | Immutable exact aggregate or terms bytes |
| `manifests/<blake3>.jsonl` | Immutable canonical source manifest |
| `first/<capture-key>.ref` | First manifest identity: 64 lowercase hex characters and LF |
| `latest/<capture-key>.ref` | Latest independently captured manifest identity |
| `terms/<blake3-of-source-id>.ref` | Original accepted terms SHA-256 and BLAKE3 separated by a space and LF |

The capture key is `capture_key(source_id, resolver_lane, data_vintage)` in shared S0; it hashes a versioned
domain and three length-prefixed values. An exclusive OS lock serializes capture admission. Content, terms and
manifest files and their directories are synced before first-marker publication. Immutable files/markers are
installed with a create-once hard link; existing bytes must match. The first marker is never overwritten;
later revisions only replace `latest` atomically. A crash leaves either no visible receipt or a fully readable
first receipt. Retrying safely fills a missing latest marker. `.pending` retains staging links for forensic
recovery; they never select captures and no automatic cleanup is performed. Readers authenticate every object
from the selected first marker and never infer first capture from directory order or caller timestamps.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`, `closures/ingest/rust-toolchain.toml`).
- **Consume rows:** No external dependency is needed for operator aggregate capture. `FD-FSQL-00`
  (`fsqlite =0.5.1` read-only) is not used by this implementation.
- **Lifts:** None.

## Verbs and Gates

- **Verbs:** None directly in `fdcare` CLI (invoked through `fdcare-ingest` airlock binary on M0 allowlist).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-SUB-01`, `GATE-DATA-01`,
  `GATE-DATA-02`, `GATE-PUB-01`.

## Split or Retirement Condition

- **Closure exit condition (§29.4):** Remains an isolated workspace until `UA-FSQL-1` releases an `fsqlite` compatible
  with main's `asupersync` version AND a dedicated ADR approves review/reconvergence; otherwise permanent.
