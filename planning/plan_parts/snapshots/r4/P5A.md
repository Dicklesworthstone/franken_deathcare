## 29. Postures, closures, pins and the one `Cx`

### 29.1 What it owns and decisions served

This section owns how each dependency enters FrankenDeathcare: its posture, its closure (Cargo graph), its pin, its
licence ruling and the single route to asupersync's `Cx`. For any `Cargo.toml` line or subprocess it answers three
questions: may it enter, which build produces it, and does a sibling release force work. It guards losses 5 (a
substrate that forces rewrites) and 7 (duplicating FrankenSim) of the Decision Contract (P00) and serves the
owner's "on asupersync and the franken suite" (E002), read as runtime use on named load-bearing paths (C009
PARTIALLY_SUPPORTED; OPEN-SUB-4).

- **Base facts (FACT; sibling repos read 2026-11-28).** asupersync 0.7.0 is the newest release, checksum
  `dd9be531…7bf2`; its README says "Experimental, pre-1.0" (E102; E101). Owned child regions drop the caller's
  service handles in 0.6.0, 0.6.2 and 0.7.0, and the fix `bafdd9972` is untagged (E108). `drain_root_region` may
  report `Quiescent` early (`wcc1f5` open) and 12 of 24 lab oracles are fed (E109–E111). FA (0.5.0), fastmcp 0.14.0
  (0.6.2) and FrankenSim need pairwise-disjoint asupersync versions (C007 VERIFIED; E121). FrankenSim builds on
  `nightly-2026-07-06` with asupersync by path; its committed lock holds 0.6.2 and its dirty tree 0.7.0
  (`Cargo.toml:201`; `git show 09fa00f3ff:Cargo.lock`, unchanged at every later commit read on 2026-11-28). Mining
  declared asupersync, yet after ≈ 612,500 lines no crate ran it (E044; C006, C008 PARTIALLY_SUPPORTED).
- **Lab surface at v0.7.0 (FACT, `asupersync@v0.7.0`).** `lab`, `LabRuntime` and `LabConfig` are ungated
  (`src/lib.rs:215`; `src/lab/mod.rs:139, 250`). The `#[lab_test]` re-export needs the default feature
  `proc-macros` (`src/lib.rs:528`; `Cargo.toml:143, 273`) and expands to `asupersync::test_utils`
  (`asupersync-macros/src/lab_test.rs:226, 316`), which exists only under `cfg(any(test, feature =
  "test-internals"))` (`src/lib.rs:418-419`); `test-internals` is "NOT for production use" and enables
  `service-protocols` (`Cargo.toml:213-221`). The lab's `HostCrash`/`HostRestart` are simulated-network faults that
  clear a virtual host's inbox (`src/lab/network/network.rs:66-74, 369-380`); they tear no write and lose no fsync.
- **Pin provenance (FACT; local clones read 2026-11-29 with `git rev-parse`, `git merge-base --is-ancestor`, no
  fetch).** The short pins resolve locally to `frankensim@09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23` (2026-11-28
  14:34) and `franken_accounting@a9b50b3e8103141204a0dae0b9a08e32b66553ce` (2026-11-28 13:24 −0500); FrankenSim's
  later HEAD read is `d8ed294ae01e56839b76b2053f854a3670ed7faf`. Neither pin is an ancestor of any remote-tracking
  branch head in its clone as last fetched (FrankenSim `main` at `c885ee33f5…`; FA `main` and `master` at
  `f32c64a610…`), so both are local commits a remote reader cannot retrieve by id (R3-S01). This establishes a
  retrieval limit, not that the revisions are invalid; a pin therefore needs its archived bytes, not its id alone.
- **dsr (FACT, `dsr@e8c45e1f9868736cc862c7914b4105d62b09e773`, local clone, 2026-11-28 21:18).** Its README calls
  it "Fallback release infrastructure for when GitHub Actions is throttled" (`README.md:9`), says "Your GitHub
  Actions workflow is the source of truth" (`:82`) and "dsr is a fallback, not a replacement" (`:113`); it runs
  workflows locally through `act` and then uploads artifacts to GitHub Releases (`:25`). Nothing here assumes hosted
  CI exists (R3-S17).

### 29.2 Verdicts on method

| Candidate | Verdict | Role here | Anchors |
|---|---|---|---|
| Mining's one graph on 0.6.2, fsqlite in main | DOWNGRADE | pattern; 0.6.2 only in satellites | H-B1-A; X2 §2 |
| One `=0.7.0` in `fdcare-runtime`, Cx-free kernels, airlocks | SURVIVE amended | the posture | H-B1-B; X2 §3.5 |
| Federation: every capability a pinned binary | DOWNGRADE | airlocks for runtime-bearing tools | H-B1-C; X2 §6 |
| Runtime-late: no asupersync in M0 | KILL | — | H-B1-D; E044 |
| FrankenSim as a Cargo dependency now | KILL | graduation only (§31.11) | C007; X2 §3.7 |
| A short commit id or a locally built binary as a pin | KILL | full id + archived closure (ADR-SUB-08) | R3-S01 |
| One "unknown after send" rule for every airlock | AMEND | per-operation effect class (ADR-SUB-10) | R3-S12 |
| dsr or hosted Actions assumed to be CI | AMEND | a declared runner for `xtask` gates (ADR-SUB-09) | R3-S17 |

### 29.3 Decisions

- **ADR-SUB-01 — Six postures per dependency and closure (§29.4).** The suite resolves asupersync 0.5.0, 0.6.2 and
  0.7.0 on three toolchains (C007), so the checkable unit is a closure with one runtime id. *Rejected:* mining's
  single graph (H-B1-A); FDC as a FrankenSim domain.
- **ADR-SUB-02 — Main closure: `nightly-2026-08-31` and one registry asupersync `=0.7.0` with its checksum,
  `default-features = false` plus `slim-runtime-profile` and `process` (`asupersync@v0.7.0:Cargo.toml:186-199`),
  named only by `fdcare-runtime` (INV-P7).** fsci needs `portable_simd` (E122); only 0.7.0 has complete lab traces
  and commit-section rollback (`asupersync/CHANGELOG.md:308-345`), which GATE-AS-RUN-01 needs; nine types lost
  `UnwindSafe` (E105), so no asupersync value is held inside `catch_unwind`. Test and production builds resolve
  one feature set, so neither `proc-macros` nor `test-internals` enters any build (P-3). *Rejected:* 0.6.2; a HEAD
  git rev; `#[lab_test]` (it needs both features).
- **ADR-SUB-03 — asupersync runs in M0 on two named load-bearing paths; kernels never see a `Cx` (§29.6).** A gate
  that accepts any executed path passes on a token spawn (C009), and mining's runtime never ran (E044).
  *Rejected:* runtime-late (H-B1-D); `&Cx` in kernel signatures.
- **ADR-SUB-04 — Satellite closures.** `fdcare-ingest/` (M0) may link fsqlite `=0.5.1` read-only with its 0.6.2
  confined, emitting `AssetbaseCore` (T0/T1) and `AssetbaseOdbl` (T1-SA) joined by opaque id (ADJ-12).
  `fdcare-mcp/` (M2) runs fastmcp `=0.14.0` (E133) behind `fdcared`'s Unix socket, one FMT-MCPCALL-1 frame per
  call (§28.9). *Rejected:* either in main.
- **ADR-SUB-05 — Sibling postures.** FA only by subprocess `fa --json` at a pinned build (§33; FA links 0.5.0,
  E073). FrankenSim as Lift, Data and a pinned binary, with a worker workspace only by ADR from M2 (§31; forestry
  uses Lift + Data + worker, mining Lift only, C008). franken-kernel, -evidence and -decision are Pattern through
  M1; franken-decision may enter at M2 if none of its types persists (E116). *Rejected:* linking FA or FrankenSim.
- **ADR-SUB-06 — Pin policy P-1…P-9 (§29.5).** Each sibling move becomes a reviewed row before it can break a build
  or a replay digest. *Rejected:* caret ranges; path dependencies.
- **ADR-SUB-07 — The licence rider is two owner decisions with fail-closed defaults (§29.7): OPEN-LIC-1a, a permission
  record for build-time use (M0 week 1, before agents build or run rider code), and OPEN-LIC-1b, release terms (closed
  by ODR-07: internal use only through M4).** Applying the rider is a legal reading the plan does not make.
  *Rejected:* one ruling at month 3 while builder agents run rider code from week 1; blocking M0 on release terms;
  SPDX-only licence checks (`Cargo.toml` says "MIT" over a rider LICENSE in frankenscipy, `:29`, and franken_mining,
  `:58`).
- **ADR-SUB-08 — Every pin is a full 40-character id with a source-availability receipt and an archived closure; a
  binary is admitted only by a clean rebuild from that archive (R3-S01).** A `ClosureReceipt` (FMT-CLOSURE-1, §29.5)
  binds the source-tree digest, the dependency-closure digest (path-based sibling trees, `Cargo.lock`, toolchain,
  target, features, build scripts, environment constraints, licence digests), the command and environment digest
  and the output digest. The archive lives in FDC's CAS and an off-host replica; GATE-REPRO-01 rebuilds from it on a
  machine with no sibling working tree. Source provenance and published-release provenance stay distinct rows.
  *Rejected:* short ids; "it built here"; a copied binary as its own evidence.
- **ADR-SUB-09 — Gates run through `xtask` on a declared runner; dsr is a pinned Oracle runner and hosted Actions
  are not assumed (R3-S17).** The canonical gate graph is `xtask` commands with machine-readable receipts. FD-DSR-00
  pins dsr as an Oracle that can execute that graph on registered local builders (targets, artifact, signature and
  SBOM outputs, availability); OPEN-SUB-5 records whether hosted Actions may run at all, and until it closes no
  workflow trigger is relied on and any workflow YAML is an inert recipe. GATE-BUILD-01 proves a clean builder can
  run the gate graph, collect receipts and produce a reviewable release bundle. Publishing is a separate act
  authorized by a new owner decision with counsel (ODR-07 keeps use internal through M4), never a side effect of a
  build. *Rejected:* "CI" without a named runner.
- **ADR-SUB-10 — Each airlock operation has a locked effect class that fixes its result identity, retry rule,
  timeout semantics and evidence lookup (R3-S12; §29.7).** A vanished pure computation reruns under the same input
  and binary identity; an external effect is released only by a durable query of its outcome. Each lane also has a
  stdout, schema and size budget, CPU and memory deadlines and a filesystem and network capability envelope that
  an OS sandbox enforces, so "on-host and offline" is a checked property. *Rejected:* one unknown-after-send rule.
- **ADR-SUB-11 — Memory-mapped columns sit behind one storage provider in `fdcare-runtime` with a frozen layout
  (FMT-COLUMN-1) and full working-set accounting (R3-S13; §29.5).** Kernels stay `forbid(unsafe_code)` and std-only:
  they receive typed, bounds-checked column views from the provider, which owns mapping, immutability enforcement,
  page lifetime and corruption handling. *Rejected:* mapping inside a kernel; a size estimate without a layout.
- **ADR-SUB-12 — Each admitted closure has a trust-base inventory, and the shipped artifact is tested as shipped
  (R3-S15).** `registries/trust_base.toml` (FMT-TRUSTBASE-1) lists per closure its native and `unsafe` dependency
  capsules, build scripts, platform interfaces, clocks and entropy sources, threading and object-lifetime
  boundaries. The claim is safe kernel code plus explicit native boundary contracts, never a zero-unsafe process.
  Lab and production builds share features (512) and also panic strategy, optimization, target and allocator
  (`xtask check-profile`, 512); GATE-SHIP-01 runs crash, restart and boundary tests on the exact shipped binary.
  *Rejected:* inferring process safety from `forbid(unsafe_code)`; a larger target matrix without a named risk.

### 29.4 Postures and closures

| Posture | Meaning | Coupling | Admission |
|---|---|---|---|
| **Consume** | crates.io crate in one closure's graph | `=x.y.z` + registry checksum | stack row `admitted` |
| **Lift** | file copy from the origin repo | provenance header (E028), `lifts.toml` row | GATE-LIFT-01 |
| **Data** | matdb TSV read at a pinned commit | blob ids + BLAKE3 in a CardPin | GATE-CARD-01 |
| **Airlock** | pinned binary; JSON/NDJSON over a pipe; bytes in CAS | binary + exit-table digests | lane gate |
| **Oracle** | dev or lab tool; outputs hashed, never linked | version + binary digest | fixtures frozen |
| **Pattern** | design reused, no code (includes analogues) | none | cited in CONTRACT.md |

| Closure | Toolchain | asupersync | Members | Exit condition |
|---|---|---|---|---|
| **main** | nightly-2026-08-31 | one, `=0.7.0`, runtime only | the 12 crates of §30.4 | permanent |
| **ingest** | nightly-2026-08-31 | fsqlite's 0.6.2, never named | `fdcare-ingest` | UA-FSQL-1, then review |
| **mcp** (M2) | nightly-2026-08-25 | `=0.6.2` (fastmcp) | `fdcare-mcp` | UA-FMCP-1; stays a process |
| **scenes/worker** | FrankenSim's | FrankenSim's (path) | `fsim-scenes/`; worker by ADR | GATE-FSIM-RECONV |
| **FA** | FA's | none in any FDC graph | `fdcare-bridge::fa` runs `fa` | linking needs a new ADR |

- **Never in main:** any FrankenSim or FA crate, fsqlite, fastmcp, frankensearch, franken_markdown `batch`, the
  fnx asupersync feature, tokio (except the wasm-only edge), rusqlite, ort, arrow/parquet, pyo3, openssl-sys,
  aws-lc-sys (R5 §3.3). **Never named:** `franken_kernel::Cx`, `fs_exec`'s `Cx`, fsqlite's `Cx`.
- **INV-SUB-1** Only these cross a closure boundary, each in a frozen format with a golden-tested reader; files
  cross as CAS objects whose digests main re-derives on open (`xtask check-crossings`): `AssetbaseCore`,
  `AssetbaseOdbl` and vintage snapshots, written by the `fdcare-ingest` binary's snapshot, reconcile and assetbase
  runs (ingest → main; §13, §29.7, §32); the card cache (FMT-CARDPIN-1); reduced surfaces (FMT-SURF-1); FA
  intents, plans and replies (§25; FMT-FAOUTBOX-1); and, on a socket, the MCP request frame (FMT-MCPCALL-1, mcp →
  main) and the envelope (FMT-ENV-1, main → mcp; §11.4, §28.9). Ingest → main artifacts are canonical JSONL or
  RFC 4180 CSV (UTF-8, fixed column order) under a content-addressed manifest (FMT-CROSS-1, §32.4); Parquet and
  GeoParquet stay inside `fdcare-ingest`, and every crossing digest is BLAKE3 (L-01). The only main crate the
  ingest closure links is S0 `fdcare-core` (std-only; §30.5).

### 29.5 Stack lock and pin policy

`franken-stack.lock` (FMT-STACK-1, mining's format, E043) holds one row per foundation, `candidate` until its lock
line or binary digest is recorded, then `admitted`. FD-FK-00 (franken-kernel family, M2 by ADR), FD-TTS-00 (`ftts`
0.1.12, M2+, E138) are added when used; FD-MINE-00 carries the claim-algebra lift §7 rules (ADR-CLAIM-01, L-05).

| Row | Posture | Pin | Confined to | Admitted |
|---|---|---|---|---|
| FD-RUST-00 | — | `nightly-2026-08-31`; S0 crates also on stable 1.100 | workspace | M0 |
| FD-AS-00 | Consume | asupersync `=0.7.0`, checksum `dd9be531…` (E102) | `fdcare-runtime` | M0 |
| FD-FSCI-00 | Consume | fsci-stats, fsci-opt `=0.5.1` (no asupersync edge) | named modules | first use |
| FD-FSIM-LIFT | Lift | frankensim `09fa00f3ff`, per-file blob ids | `fdcare-core::lift` | M0 |
| FD-MINE-00 | Lift | franken_mining `0647adfd`, per-file blob ids (L-05) | `fdcare-claim` | M0 |
| FD-FSIM-DATA | Data | same rev, `git show <rev>:data/matdb/…` | `fdcare-world::cards` | M1 |
| FD-FSIM-BIN | Airlock | `frankensim` built from `git archive` of the rev | `fdcare-bridge::frankensim` | M2 |
| FD-FA-00 | Airlock | `fa` built at `a9b50b3e`; bin + exit-table digests | `fdcare-bridge::fa` | M2 lab |
| FD-OCR-00 | Airlock | `focr` 0.10.0 binary digest; pinned weights (E135) | `fdcare-bridge::focr` | M2 |
| FD-ASR-00 | Airlock | `fw` 0.12.1 binary digest (E136) | `fdcare-bridge::fw` | M2, Sim only |
| FD-FSQL-00 | Consume | fsqlite `=0.5.1`, read-only | `fdcare-ingest` | M0 |
| FD-FMCP-00 | Consume | fastmcp-rust `=0.14.0` | `fdcare-mcp` | M2 |
| FD-DSR-00 | Oracle | dsr at `e8c45e1f` (ADR-SUB-09); builder registry | gate runner only | M1 |

Rows record full 40-character ids (P-9); the table abbreviates them. At this read: FD-FSIM-* is
`09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23`, FD-MINE-00 is `0647adfd258ee9e36b2fdb3eae538a5edd8bbd53`, FD-FA-00 is
`a9b50b3e8103141204a0dae0b9a08e32b66553ce` and FD-DSR-00 is `e8c45e1f9868736cc862c7914b4105d62b09e773` (§29.1).

**Pin policy.** **P-1** Exact pins with registry checksums for Consume rows; git revisions only for Airlock and Lift
rows; never a path dependency. **P-2** One asupersync id per closure (`deny.toml`, GATE-SUB-01). **P-3** asupersync
with `default-features = false` and exactly ADR-SUB-02's features, `slim-runtime-profile` and `process`, recorded
on the FD-AS-00 row; never `sqlite`, `kafka`, `benchmark-adapters`, `proc-macros`, `test-internals` (in any
profile, dev included: Cargo unifies a package's features within one build, so `cargo test` would test another
runtime), or `--all-features` (E104). **P-4** No sibling type in a persisted format.
**P-5** No `#![feature]` in FDC code; no `?` on `Outcome` (E103). **P-6** Monthly review; a bump is due when a
0.7.x release contains `bafdd9972` (UA-AS-1), capped by GATE-PIN-BUMP. **P-7** A FrankenSim Cargo edge only after
GATE-FSIM-RECONV. **P-8** Siblings are read only at pinned commits through `git show`/`git archive`, never working
trees (FrankenSim had 210 dirty paths at this read, and its lock differs between tree and commit). **P-9** Every Git
pin is a full 40-character id with a source-availability receipt (where the bytes were retrieved, by whom, when,
and whether a remote reader can fetch them by id), and every Airlock or Lift row names its `ClosureReceipt`; a
local-only commit is admitted only from its archive (ADR-SUB-08).

**Closure receipts (FMT-CLOSURE-1).** `xtask closure archive <row>` writes the source tree (`git archive` at the
full id), every path-based sibling tree it reaches, `Cargo.lock`, the toolchain, target, features, build scripts,
environment constraints and licence digests into CAS, and `xtask closure rebuild <row>` rebuilds from that archive
alone in a clean directory. `ClosureReceipt { row, source_tree, dependency_closure, command_env, output, retrieval,
rebuilt_on }` binds the four digests; a rebuild whose output digest differs refuses 529 (FD-FSIM-BIN's 47 out-of-repo
path manifests, E144, make it the first test). §32.4's `CrossingContract.producer` is this receipt's digest.

**Kernel closures.** Each BitwisePortable kernel's det/math closure (L-02 with `payne.rs` and `eft.rs`) is pinned
per kernel in `registries/kernels.toml` (§12; a kernel without a row refuses 242). OPEN-DET-1 (SIMD and reduction
status per kernel, M1) and OPEN-DET-2 (a second-ISA host in `kernels.toml` `isas`; lead operator, M0 week 1;
while one ISA is listed the cross-ISA clauses select), registered in §12, are owned here.

**Projections (BET-SUB-2).** No projection database in main through M1; in-memory projections are budgeted at
≤ 512 MiB RSS for the M0–M1 wedge plus the sparse national skeleton (X2 §3.5). From M2, national fields are
immutable memory-mapped columnar files that main builds from FMT-CROSS-1 crossings in its own layout (no SQL, no
second id, no arrow/parquet); per-world budgets are §13's (ADJ-12).

**Storage boundary (ADR-SUB-11; FMT-COLUMN-1, M2).** A column file is magic `FDCL`, version, schema digest and an
array table (name, element type, count, offset, length, BLAKE3 per 4 MiB chunk); arrays are little-endian and
64-byte aligned; per-array element and per-file byte limits are schema fields checked at admission. Files are
immutable: a schema change is a new file rebuilt from crossings, never a migration in place, and readers accept
versions N and N−1. Admission copies the file into the provider's CAS directory, writable only by the runtime's OS
user, verifies every chunk and only then maps that copy read-only, so no other principal can truncate or rewrite a
mapped file; a chunk mismatch, a size change or a failed page-in refuses 528 and the view is never handed out.
Kernels get typed, bounds-checked views; the `unsafe` mapping call lives only in the provider, listed in the trust
base (ADR-SUB-12). The working set is reported in five parts: mapped address space, page-cache residency,
anonymous RSS, per-world mutable state and shared read-only columns. Columns are shared by all W = 64 worlds, never
copied per world; per-world state stays §13's and §19's (ADJ-12). Ingestion peak memory, sort and index memory,
rebuild disk (old and new file side by side) and cold reads are budgeted separately (GATE-STORE-01).

| §13.4's K = 25 row: 30.0 M pairs = 300,000 origins × 4 types × 25 (DERIVATION) | Per lane | Two lanes |
|---|---|---|
| Implicit dense index (fixed K): `u32` site index + `u32` seconds, 8 B a pair | 0.224 GiB | 0.447 GiB |
| Validity bitmap for missing neighbours, 1 bit a pair | 3.58 MiB | 7.15 MiB |
| Explicit: `u64` origin, `u64` SiteId, `u32` seconds, `u8` validity, padded to 24 B | 0.671 GiB | 1.341 GiB |

The implicit layout stores each 64-bit `SiteId` once in a site table, not per pair; the explicit layout is what a
naive design costs. Lane and vintage metadata are per file, not per pair.

### 29.6 The one `Cx`: types, invariants and guards

`KernelCtl` has one normative schema, §12.4's in `fdcare-core::kernelctl` (ADR-DET-03); this section restates none
of its fields, and any snippet of it shown here is generated from that source and checked by GATE-DOCSCHEMA-01
(R3-S03). The runtime fills it and nothing more: the seed stream from the sealer, `now` from the world clock or
journal, the budget from the region and the cancel probe from asupersync cancellation. It never chooses a
determinism class, which derives from the kernel's registered handle in `registries/kernels.toml`.

```text
ProcessRegion(fdcare; fdcared from M2)    rest_for_one     CapSet order: SPAWN, TIME, RANDOM, IO, REMOTE
├── AuthorityRegion                       rest_for_one
│   ├── LedgerWriter{cell}*  <0,1,0,1,0>  cells: custody/location, case, space, contract, trust, FA outbox
│   └── ObjectStore          <0,0,0,1,0>  CAS (lifted BLAKE3): scans, audio, airlock bytes, surfaces
├── ComputeRegion            <0,0,0,0,0>  Cx-free kernels: law, world, acct compiler, physics models
├── GymRegion                one_for_one  EpisodeRegion{id}*, Budget = DES ticks; sealer via Unix socket
├── BridgeRegion             <1,1,0,1,0>  airlock processes: fa, focr, fw, frankensim (local only)
└── OperationsRegion         <1,1,0,1,0>  CLI front door, doctor; MCP and fdcare-authd are other processes
```

Through M1 the tree runs in-process in the `fdcare` binary, owned by `fdcare-runtime`; `fdcared` is not on any
allowlist until M2, when it enters with `fdcare-authd` (§30.6) and brings the CLI socket.

**GATE-AS-RUN-01 (M0) names its paths and semantics (C009).** A harness bin in `fdcare-runtime/lab/` (on the M0
allowlist, never shipped), run by `xtask lab-run` and built with exactly ADR-SUB-02's features, constructs
`asupersync::lab::LabRuntime::new(LabConfig::new(seed))` directly (ungated, §29.1) and drives (a) `LedgerWriter`
appending to the custody cell under (a1) LabRuntime cancellation and an injected panic at every await point and (a2)
process kill at 1,000 seeded byte offsets with a fault-injecting `Store` (torn write, fsync error, ENOSPC), each
restart recovering a prefix-closed hash chain with no lost or duplicated custody event; and (b) `EpisodeRegion` taking
one sealed episode through open, run, cancel and close (no leaked task or obligation; close only after
`is_quiescent()`, `src/lab/runtime.rs:3355`). (a2) is FDC's own harness because the lab's crash faults are network
faults (§29.1). Seeds 0…999 on the declared runner (ADR-SUB-09) and 10⁴ nightly; one seed gives one trace digest
within the pin, a determinism check only (episode identity stays FDC's digest, INV-CX-8). Only the 12 fed oracles
count (E110: task leak, obligation leak, quiescence, loser drain, finalizer, region tree, deadline monotonicity,
cancellation protocol, cancellation-witness consistency, DOWN-message order, managed-supervisor restarts, GenServer
replies), re-listed by name from the pinned README in the gate record. `#[lab_test]` is not used (§29.1). `xtask
check-features` asserts that the asupersync feature set resolved for the lab harness and for `cargo test` equals the
production `fdcare` build's (512 otherwise). M0 does not exit without it. `fdcare-sealer` is std-only by default (its
FMT-SEALER-1 socket calls, §26.4, are synchronous), keeping the sealed side's closure minimal.

- **INV-CX-1** Only `fdcare-runtime` names `asupersync::{Cx, Scope, Budget, Outcome}` (`xtask check-cx`).
- **INV-CX-2** Kernels (`fdcare-law`, `fdcare-world`, `fdcare-gym` scoring, `fdcare-acct`) take `KernelCtl`, do no
  I/O and read no clock (INV-P5). No region grants RANDOM; seeds come from the sealer.
- **INV-CX-3** One region task per episode, replicate or ingest batch, never per DES event, draw or solver call:
  task-per-event costs 9.6–51 min of spawn per confirmation request against 1.1–5.7 ms (X-B1-17; E113).
- **INV-CX-4** Never in main: `franken_kernel::Cx`/`Budget` (E116), `fs_exec`'s `Cx`, fsqlite's `Cx`.
- **INV-CX-5** Service handles (registry, IoCap, evidence sink) pass explicitly into every owned child region;
  GATE-AS-SEC-01(f) asserts inheritance is absent at 0.7.0 and flips at the bump containing `bafdd9972`.
- **INV-CX-6** No "closed", "drained" or "shift reconciled" record rests on `drain_root_region` alone; it also needs
  `is_quiescent()` (E109), including custody hand-overs and episode close (518).
- **INV-CX-7** Authority tokens never use legacy third-party macaroon caveats (E112; tokens are §27's).
- **INV-CX-8** Episode and replay identity is FDC's own digest, never asupersync's `trace_fingerprint` (R5 §3.7).
- **Guards.** G-ONE-RUNTIME refuses a build or process start with ≠ 1 asupersync id or a checksum mismatch (510);
  G-CX refuses a stray runtime type at build (511); G-AIRLOCK refuses a call whose binary or exit-table digest
  differs from its row (514); G-RIDER refuses a build, lab or gym run whose closure contains a rider-licensed crate
  or lifted file (FD-AS-00, FD-FSIM-*, FD-FA-00, FD-FSQL-00, FD-FMCP-00, FD-FSCI-00, FD-MINE-00; §29.7) and whose
  declared `operator_class` has no row in `registries/licence_permissions.toml` (521; OPEN-LIC-1a). A clean-room
  shell builds without a row; once asupersync or a lift is in the main closure, every main-closure build is
  rider-bearing (§39.2). A binary cannot detect which vendor's model drives it,
  so G-RIDER checks the declaration. External export is §32's FDCARE-REF-259 DistributionRiderBlocked.

### 29.7 Airlocks, media lanes and the licence rider

Every airlock is a sans-I/O client in `fdcare-bridge` run by `BridgeRegion`. Each call checks its digests first
(514) and request and reply bytes go to CAS. What happens when a worker dies after the request was sent depends on
the operation's effect class (ADR-SUB-10), locked per (lane, operation) in `registries/airlocks.toml`:

| Effect class | Result identity | After a death or timeout post-send | Evidence lookup |
|---|---|---|---|
| Pure | input digest, `ClosureReceipt`, output schema | rerun; new execution receipt, same output | CAS by identity |
| IdempotentDurable | request digest in the worker's durable store | re-send the identical request | worker's store |
| QueryableExternal | external id (FA: `entry_vid`, §33.5) | `OutcomeUnknown` (516, 506) until queried | that query |
| IrreversibleUnqueryable | none outside FDC | `OutcomeUnknown`; never re-sent; a human records it | human record |

A Pure rerun must reproduce the admitted output digest; a mismatch is Drift (514), never a silent replacement. A
nondeterministic media result (OCR, ASR) is Pure only as a recorded artifact: the first accepted output is kept and
a rerun never overwrites it. Every lane also declares a stdout, schema and size budget, CPU and memory deadlines and
a capability envelope (readable and writable paths, no network for media and physics lanes), enforced by an OS
sandbox that the runtime starts the worker in; an access outside the envelope fails at the operating system and
refuses 522 (GATE-AIRLOCK-01). Which sandbox mechanism each target uses is [U] until that gate passes on both
targets.

| Lane | Pin | Use | Class | Output authority | Fail-closed default |
|---|---|---|---|---|---|
| FA | FD-FA-00 | lab parity M2; Shadow from M3 | Queryable | FA certificate | outbox holds (§33) |
| Printed OCR | FD-OCR-00 | permits, certificates, contracts, GPLs | Pure, kept | Assertion, two-key | transcription |
| Handwriting | none (`trocr`, E135) | registers, interment cards | Pure, kept | hint, `estimated` | human in loop |
| Phone ASR | FD-ASR-00 (asupersync 0.5.0) | first-call notes, ≤ 4 speakers | Pure, kept | advisory | off in Real |
| FrankenSim | FD-FSIM-BIN | scenes, oracle runs (§31.7) | Pure | ≤ Estimated | downstream models |
| Ingest | `fdcare-ingest`, same rev | snapshot, reconcile, assetbase (§13, §32) | Pure | its source's | Stale (234) |

"Pure, kept" is a recorded media artifact: the first accepted output stands; FA reads are Pure at a coordinate.

- No OCR, ASR or search output is evidence of identity, consent, custody or authorization (520); those are
  reserved acts or two-key human records (ADJ-2; §15, §27). Outbound AI voice needs prior express written consent
  and never a cloned voice (ADJ-10). Workers run on-host and offline; PII never reaches a model-provider prompt
  unredacted, FA or a shared fixture (INV-P10).
- Lanes are admitted at M2 by measurement, with thresholds OPEN under OPEN-SUB-2: GATE-OCR-01 (character error
  rate per field class on a sealed, consented corpus) and GATE-ASR-01 (WER and DER on synthetic and consented 8 kHz
  audio; E136 publishes no figure). No OCR or ASR lane runs in the M1 Sim wedge. Handwriting is expected to fail
  and stays human-in-the-loop.
- **Rider (FACT, `asupersync@v0.7.0:LICENSE`; E115; C040 VERIFIED).** Restricted Parties are OpenAI, Anthropic,
  their affiliates and anyone acting on behalf of, for the benefit of or under the direction of them, including
  any agent, contractor or service provider (`:18-22`); they hold no rights absent the licensor's express prior
  written permission (`:24-27`). "Use" includes executing, benchmarking, testing and analyzing the work and
  incorporating it into an "evaluation harness" (`:34-39`); any distribution of the work or a Derivative Work
  includes the rider unmodified (`:41-44`). FrankenSim, FA, fsqlite, fastmcp, frankenscipy and franken_mining carry
  the same rider LICENSE header (read 2026-11-28). The builders are agent panes and the gym is an evaluation
  harness.
- **Defaults (App F).** **OPEN-LIC-1a** (owner; M0 week 1): a written permission record, or a ruling that none is
  needed, for builder agents, gym operators and lab runs, kept in `registries/licence_permissions.toml`; until it
  exists, agents draft code that uses rider-licensed crates but do not build, run or test it. **OPEN-LIC-1b** (release
  terms) is closed by ODR-07: internal use only through M4, so no external release of the gym, its binaries or
  runnable receipts (§32's 259); an external release is a new owner decision with counsel. `fdcare doctor` shows the
  1a state and the ODR-07 posture. Lifts L-01…L-04 copy rider-licensed FrankenSim files into `fdcare-core::lift`,
  which the kernels and scorer use, and L-05 copies franken_mining's claim algebra into `fdcare-claim`, so FDC's own
  LICENSE carries the rider unmodified while any lift remains, and a ruling changes provenance and release terms, not
  only packaging. `cargo deny` uses `[licenses.clarify]` pinned to each LICENSE digest, since the SPDX metadata says
  "MIT" (ADR-SUB-07). OPEN-GYM-7 (§26) closes on the 1a ruling.

### 29.8 Refusals, verbs and what an agent sees

| FDCARE-REF- | Name | Fires when | Exit | Fix |
|---|---|---|---|---|
| 510 | RuntimeIdNotUnique | main resolves ≠ 1 asupersync id or another checksum | 8 | drop or airlock it |
| 511 | CxOutsideRuntime | a non-runtime crate names a runtime type | 8 | take `KernelCtl` |
| 512 | BannedDependency | a banned crate or feature (§29.4, P-3); test ≠ production features | 8 | its airlock row |
| 513 | StackLockDrift | a pin, checksum or digest differs from its row | 6 | `xtask stack drift` |
| 514 | AirlockDigestMismatch | binary or exit table is not the locked one | 8 | rebuild at the pin |
| 515 | AirlockUnavailable | the pinned binary is absent or does not start | 5 | the lane default |
| 516 | AirlockOutcomeUnknown | worker died or timed out after the request was sent | 9 | reconcile by digest |
| 517 | CrossingUnlisted | a file crosses a closure outside INV-SUB-1 | 3 | a listed format or ADR |
| 518 | CloseWithoutQuiescence | a close or hand-over record before `is_quiescent()` | 6 | retry after quiescence |
| 519 | LegacyCaveatRefused | a token uses legacy third-party caveats | 7 | protected delegation |
| 520 | MediaOutputAsAuthority | OCR/ASR/search output offered as identity or custody | 7 | two-key review |
| 521 | RiderGateClosed | a run's declared operator class has no permission record | 7 | ruling (OPEN-LIC-1a) |
| 522 | LaneCapabilityDenied | a worker reaches a path, socket or resource outside its envelope | 7 | envelope row |
| 523 | RecoveryCheckpointIncomplete | a checkpoint not dependency-closed, unsigned or below quorum | 8 | older one |
| 528 | ColumnArtifactRejected | a column file fails schema, digest or size, or changes while held | 8 | rebuild it |
| 529 | ClosureNotReproducible | a clean rebuild differs, or the archive is incomplete | 8 | archive the gap |

545–549 are held for the MCP satellite (§28). Exits follow the family rule of §11.4: one exit per declared
sub-family, App. I.4's exit groups for 510–521 and, for the codes added here, these sub-families: lane capability
(522) → exit 7; recovery checkpoint, column artifact and closure reproducibility (523, 528, 529) → exit 8. Verbs:
`fdcare doctor --component substrate` (M0; runtime id and checksum, toolchain, stack drift, lifts, rider 1a/1b,
`real: closed`), `fdcare stack show [--row <id>]` (M0; posture, pin, `confined_to`, gate, fallback), `fdcare airlock
show <lane>` (M1; digests, effect class per operation, envelope, last receipt, default, open `OutcomeUnknown`
calls), `fdcare recovery status` and `fdcare recovery drill --plan <p>` (M2, §29.11; the drill runs on lab or Sim
stores only), `fdcare suite status [--component <c>]` (M2, §29.12) and the builder checks `xtask
check-closure|check-cx|check-crossings|check-features|check-profile|check-trust-base|lab-run|stack drift` (M0),
`xtask closure archive|rebuild <row>` (M1) and `xtask evidence bundle` (M1, §29.12). The binary embeds its resolved
stack digest and its `ClosureReceipt`, so `doctor` needs no cargo. `next_actions` name the lane default (515) or the
reconcile command (516). A builder agent may draft a stack row or pin-bump record; no agent adds a runtime, edits a
lifted file, re-sends an `OutcomeUnknown` call or writes to a sibling repository (INV-UA-1).

### 29.9 Gates, bets and kills

| Gate | Check | Pass criterion | When |
|---|---|---|---|
| GATE-SUB-01 | `cargo metadata` per closure; `xtask check-cx` | 1 id per closure; 0 banned or stray `Cx` | each PR |
| GATE-TOOLCHAIN-01 | `cargo check --workspace --all-targets` on FD-RUST-00 | receipt; S0 also on stable | M0 wk 1 |
| GATE-AS-RUN-01 | §29.6 (a1), (a2), (b); `check-features` | seeds 0…999 green; equal digests; one feature set | M0 |
| GATE-AS-SEC-01 | R5 INT-AS-SEC-001 (a)–(f) | all pass; (f) asserts no inheritance at 0.7.0 | M0; each bump |
| GATE-PIN-BUMP | coupled rows move together; lab seeds, goldens re-run | ≤ 1 agent-day, ≤ 8 crates | each bump |
| GATE-AIRLOCK-01 | fixture worker per effect class; envelope, digests, kill at 1,000 points | as below | M1; M2 |
| GATE-REPRO-01 | rebuild Airlock and Lift rows from archives on a clean host | equal digests | M1; re-pin |
| GATE-BUILD-01 | a clean builder through FD-DSR-00 runs the `xtask` gate graph | receipts; bundle; 0 publishes | M1 |
| GATE-SHIP-01 | shipped binary: kill, restart, `panic = abort`, durable store, boundaries | lab-equal | M1; release |
| GATE-STORE-01 | real-size synthetic layouts; cold, warm replay; mutation; N, N−1 fixtures | as below | M2 |

GATE-AIRLOCK-01 passes when a Pure worker killed after send reruns to the same output digest under a new execution
receipt; an IdempotentDurable fixture answers a re-send once; FA killed after commit stays `OutcomeUnknown` until the
durable query of §33.5 releases it, with 0 blind re-sends; an IrreversibleUnqueryable fixture is never re-sent; and,
from M2, an unlisted file read and a network request from a media lane fail at the OS sandbox and refuse 522 on both
targets. GATE-STORE-01 prints measured bytes per pair and peak RSS for ingestion, sort and replay against the §29.5
layout (pass: within 10% of it), truncates and rewrites backing files during admission and while mapped (pass: each
refuses 528 before use, 0 reads of changed bytes), reads frozen N and N−1 binary fixtures, and reports the five
working-set parts at W = 64. GATE-SHIP-01 runs GATE-AS-RUN-01's (a2) kill schedule and the airlock boundary cases on
the release artifact rather than `cargo test`, and checks its embedded receipt, features and profile against the
trust-base row (ADR-SUB-12). GATE-REPRO-01 starts with FD-FSIM-BIN, whose 47 out-of-repo path manifests (E144) make it
the hard case. GATE-REPRO-01 blocks an Airlock pin's admission and each re-pin; a Lift row is admitted at M0 with its
origin blobs archived to CAS and the off-host replica and a source-availability receipt, and GATE-REPRO-01 re-proves
it from that archive at M1; GATE-BUILD-01 and GATE-SHIP-01 block M1 exit and each release; GATE-STORE-01 blocks
real-size replay at M2.

- **BET-SUB-1** One 0.7.0 id holds through M2 at ≤ 1 agent-day per bump. Falsifier: GATE-SUB-01 or GATE-PIN-BUMP
  fails twice. **BET-SUB-2** In-memory projections fit ≤ 512 MiB for the wedge and skeleton. Falsifier: M1 RSS.
- **KILL-SUB-1** A needed capability would bring a second id into main. Fallback: airlock it, freeze the pin, file
  an upstream ask; never a second runtime.
- **KILL-SUB-2** By M1, ≥ 2 M1 gates need SQL or FTS projections and no fsqlite release requires `^0.7` (FACT:
  fsqlite's tree moved to asupersync `0.7.0` in `2fd94f0f7`, 2026-11-27, but no tag contains it; `v0.5.1` pins
  `0.6.2`). Fallback: projections built inside the ingest closure on its fsqlite `=0.5.1` (0.6.2 never named;
  FD-FSQL-00 widens from read-only by ADR), whose outputs cross by INV-SUB-1 formats; else in-memory indexes. No
  crate or closure is added; fsqlite enters main only by an ADR amending §29.4, after UA-FSQL-1 is released and
  GATE-SUB-01 shows one asupersync id.

### 29.10 OPEN and what it does not claim

| OPEN | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-SUB-1 | First fsqlite release requiring asupersync `^0.7` | lead | M2 | no fsqlite in main |
| OPEN-SUB-2 | `fw` on 8 kHz audio; GATE-OCR-01/ASR-01 thresholds | lead | M2 | ASR off in Real; human OCR |
| OPEN-SUB-3 | Handwriting OCR for registers and interment cards | lead | M3 | human-in-the-loop |
| OPEN-SUB-4 | Does "on asupersync" mean runtime use on named paths (C009)? | owner | M0 | yes: GATE-AS-RUN-01 |
| OPEN-SUB-5 | May hosted Actions run; which local builders does dsr register? | owner | M0 | local `xtask` only |
| OPEN-SUB-6 | RPO and RTO per artifact class and fault domain (§29.11) | owner, ops lead | M2 | no Shadow tenant |
| OPEN-SUB-7 | Who are the key custodians, and what quorum? | owner | M2 | 2 of 3 named humans |

Call-recording consent and bot disclosure are §17's OPEN-PRICE-2. The rider questions are OPEN-LIC-1a (build-time
permission, M0 week 1) and OPEN-LIC-1b (release terms, closed by ODR-07: internal use only through M4), App F;
defaults as in §29.7. This section does not claim that asupersync is production-proven (E101), that any media lane is
accurate, or that the suite converges on one toolchain or runtime on any schedule. It claims safe kernel code and
explicit native boundaries, never a process free of `unsafe` (ADR-SUB-12); no RPO or RTO before GATE-DR-01 measures
one; and no CI beyond the declared runner.

### 29.11 Recovery beyond torn writes (T-G, substrate side)

**ADR-SUB-13 (DESIGN, M2; R3-S11, requirement H).** Recovery restores a signed, dependency-closed checkpoint into a
quarantine and returns action authority only after reconciliation. §12 owns the high-water witnesses, the
witnessed erasure tombstones and the quarantine refusal (ADR-LEDGER-08, 233); this section owns checkpoints, fault
domains, objectives, key custody, the restore procedure and the drill. Fault domains are the process, the host's
storage, the host, the site (a backup on the same site shares its fate), a key custodian and an external system (FA,
the sealer's host). Objectives are per artifact class, never one universal number: authority cells (custody,
HumanAct, FA and effect outboxes), CAS evidence, derived projections and columns (rebuilt from crossings, so only
an RTO applies), gym artifacts (rebuilt from seeds) and atlas crossings (re-ingested); the RPO and RTO TARGETs are
OPEN-SUB-6's. Off-host replicas sit in another fault domain than the primary and its site.

```rust
pub struct RecoveryCheckpoint {          // FMT-RECOVERY-1; fdcare-runtime::recovery; signed by k of n custodians
    pub anchor: Anchor,                  // §12.4: every cell head, closed under dependencies (FMT-ANCHOR-1)
    pub cas_roots: Vec<Digest32>,        // every CAS object the anchor reaches
    pub outboxes: Vec<(OutboxKind, u64, Digest32)>,         // FA outbox (§33.6) and effect outbox (§27) heads
    pub epochs: Vec<(EpochKind, u64)>,   // principal, policy and key-wrapper epochs
    pub effects: Vec<(EffectId, EffectClass, EffectState)>, // §27.4's state; class from §29.7
    pub keys: Vec<(KeyId, KeyState)>,    // Live | Destroyed { tombstone }; a destroyed key is never restored
    pub witnesses: Vec<WitnessReceiptId>,                   // §12's HighWaterWitness receipts at the cut
    pub writers: Vec<Digest32>,          // ClosureReceipts of the binaries that wrote the cut
    pub signatures: Vec<(CustodianId, Signature)> }
```

**Restore procedure.** (1) Verify the signatures against the custodian quorum (OPEN-SUB-7; a restore proceeds
with one custodian unavailable while k remain) and the closure of anchor, CAS roots and outboxes; a gap or a
damaged CAS chunk refuses 523, and the next older closed checkpoint is tried. (2) Restore into a store whose heads
are compared with §12's `HighWaterWitness` receipts (ADR-LEDGER-08): below any witness, the store is in recovery
quarantine, reads work and every action verb refuses 233; on the custody side the quarantine is §15's `RestoreGap`
projection. (3) Reconcile each external effect by its class: an FA slot by `fdcare fa reconcile
--key` under its recorded principal (§33.5), a queryable effect by its query, an irreversible one by a human
record; nothing is re-sent before its outcome is known. (4) Reconcile physical custody through §15: a unit whose
latest witnessed movement postdates the checkpoint is `CustodyUnknown` with a `RestoreGap`, never at its old
location (§15's ADR-CUST-14). (5) A named operations human performs `RestoreReconciled` (§27.7), the one act
admitted under quarantine, and only then does action authority resume. Erased subjects stay erased because
tombstones are witnessed and destroyed keys never return.
Suite D's offline packet is §15's `ContinuityPacket` (FMT-CUSTODY-4); this section supplies its signing key,
offline verification and its place in checkpoints, and on reconnection its entries enter as observations at their
own occurrence and knowledge times, never as replayed effects.

**GATE-DR-01 (M2, TARGET; disables Shadow tenants until it passes).** Destroy the primary disk of a lab store and
restore an off-host replica: (a) taken before a successful FA commit and a custody move, recovery finds the FA
entry by key, posts nothing, and shows the unit `CustodyUnknown` with its gap; (b) with one custodian unavailable
it still restores at quorum; (c) with one damaged CAS chunk it refuses 523 for that checkpoint and restores the
next closed one; (d) a hash-valid but stale checkpoint whose heads lie below a `HighWaterWitness` never resumes
authority by itself (233 until reconciled; ADR-LEDGER-08); (e) an erased test subject stays erased, because its
witnessed `ErasureTombstone` outlives the replica. Achieved RPO and RTO under the M2 load are measured per
artifact class and printed against OPEN-SUB-6's TARGETs.

**GATE-DEMO-10 (M2, end-to-end acceptance; disables continuity export and Shadow tenants until it passes: restore
before a committed external effect; R3-S11, R3-S12, R3-M18).** The primary host fails after an FA commit and a
physical transfer but before either acknowledgment arrives; the replica predates both. Pass iff recovery finds the
FA entry (`entry_vid` present, slot `Committed`, no second post), the effect outbox shows no duplicate publication,
the transfer is found through §15's records and the unit is never asserted at its old location, every action verb
refuses 233 until the human reconciliation record exists (the replica's heads lie below the `EffectDedup` and
`HumanActNonce` `HighWaterWitness` receipts the commit and the transfer wrote; ADR-LEDGER-08), and the audit trail
lists each step with its evidence. It composes GATE-DR-01, GATE-AIRLOCK-01's FA class and, for its custody half,
§15's GATE-CUSTODY-04.

### 29.12 Suite contract and evidence exchange (T-H)

**ADR-SUB-14 (DESIGN, M1 contract, M2 status view; R3 suite A, R3-R11, R3-S01).** Every boundary FDC admits (a
crossing, an airlock operation, a lift, a card pin) carries one `BoundaryContract`, and FDC's frozen crossings are
its first instances. The data fields and the maturity scale are §32.4's (`CrossingContract`, `VerificationStatus`,
in `fdcare-core::rights`); this section adds the build and operation fields, so the suite has one contract type
and one scale. The FA admission record (§33.9) is the first airlock instance and FMT-CROSS-1 the first data
instance. A version bump reruns only the proof and fixture graph its changed digests reach; previously admitted
artifacts stay reproducible from their archives.

```rust
pub struct BoundaryContract {            // fdcare-runtime::suite; one per admitted boundary
    pub data: CrossingContract,          // §32.4: schema, rights, lineage, manifests, determinism, producer,
                                         // uncertainty and VerificationStatus
    pub component: ComponentId,          // stack row or crossing format
    pub closure: Digest32,               // ClosureReceipt (FMT-CLOSURE-1); equals data.producer
    pub binary: Option<Digest32>,        // the admitted binary, for airlocks
    pub effect: Option<EffectClass>,     // §29.7, for airlock operations
    pub budget: ResourceBudget,          // stdout, schema and size limits, CPU, memory, deadline
    pub receipts: Vec<GateReceiptRef> }  // independent verification receipts with §12's VerificationClaim
pub struct EvidenceBundle {              // FMT-EVIDBUNDLE-1; `xtask evidence bundle`
    pub claims: Vec<(ClaimId, VerificationStatus, Vec<Digest32>)>,  // claim → evidence digests
    pub scripts: Vec<ScriptRun>,         // exact bytes, inputs, outputs, command and environment digests
    pub sources: Vec<SourceSnapshot>,    // snapshot or permitted retrieval manifest, full revisions
    pub schemas: Vec<Digest32> }         // executable schemas and registries the prose tables are generated from
```

Status is evidence, never a count of reviewers who agreed. An arithmetic check is a `ScriptRun` attached to a
`SourceInspected` claim, so the five-level scale stays §32.4's. Field names, units, enum variants, refusal
outcomes and algorithm versions are normative in executable schemas and registries; prose tables and examples are
generated from them, and §12's GATE-DOCSCHEMA-01 fails on drift (R3-R11). `fdcare suite status` shows each
component's contract, status per claim and the gates a pending bump would rerun.

**GATE-SUITE-01 (M2, TARGET; selects the rerun set for a bump).** (a) A clean reader rebuilds the evidence bundle
from its archives with no private working directory and reproduces three selected script runs byte for byte; (b)
swapping the FrankenSim binary digest lists exactly the surfaces and certificates whose `BoundaryContract` reaches
it, and their status falls to `Compiled` until their contract tests rerun, while unrelated surfaces keep theirs;
(c) a schema change regenerates every affected example and GATE-DOCSCHEMA-01 fails on a hand-edited one.

## 30. Crate atlas and scope control

### 30.1 What it owns and decisions served

This section owns which crates and binaries exist at each milestone, their layers and dependency law, the lift
registry and the controls that stop breadth outrunning closure. It guards the franken_mining failure: 43 crates
and ≈ 612,500 lines in ≈ 30 days (≈ 20,400 lines a day), 17 of 60 registry crates absent and M0 still open
(C006 PARTIALLY_SUPPORTED; E037; E048). Mining's constraint was closure, not typing speed.

- **Base facts.** Forestry builds modules first under milestone-locked crate and verb allowlists, ≤ 12 main crates
  through M1 (E067). The owner: "I don't care at all about LoC budgets, they are dumb" (E038). `fmine-claim` is
  11,302 lines over core, evidence and time, and `seal.rs` (142 lines) is a plausible lift (C039
  PARTIALLY_SUPPORTED). fs-math's `det.rs` and `dd.rs` call `crate::payne` and `crate::eft` (ADJ P4).

### 30.2 Verdicts on method

| Candidate | Verdict | Role here | Anchors |
|---|---|---|---|
| B1's map with `fdcare-cards` as matdb reader and the sealer in the gym | AMEND | spine §S9 atlas | X2 §3.6; ADJ-13 |
| `fdcare-atlas`, `fdcare-demand` as M1 crates | DOWNGRADE | modules of `fdcare-world` | ADJ-13 |
| A separate `fdc-fa-bridge` crate | DOWNGRADE | module `fdcare-bridge::fa` | X5 §5.6; ADJ-13 |
| "≤ 8 open crates" as a blocking cap | REJECT as control | alarm only, after M1 | B1 §6.4; E067 |
| LOC ceilings | KILL as control | reported only | E038 |

### 30.3 Decisions

- **ADR-SCOPE-01 — Modules first; a crate when its boundary is earned; the atlas is spine §S9.** A module is written
  with its future boundary (own CONTRACT section, no back-edges), so its split at the unlock milestone is
  mechanical. A crate needs its milestone open and its first gate test written. *Rejected:* a crate per concept.
- **ADR-SCOPE-02 — Milestone-locked crate and verb allowlists are the control.** Main holds ≤ 12 crates through M1; a
  13th needs an ADR naming what it replaces; after M1, more than 8 crates under active change raises an alarm, not a
  block. An unplanned crate or verb fails the declared runner's `xtask` graph before review. *Rejected:* a blocking
  WIP cap (M0 needs 10).
- **ADR-SCOPE-03 — LOC is reported, never a control.** Mining's 17 budget amendments made ceilings standing
  allowances (E038). *Rejected:* per-crate ceilings and amendments.
- **ADR-SCOPE-04 — Security boundaries are binaries under their own OS users: `fdcare-sealer` (M0) and
  `fdcare-authd` (M2).** Nothing in main depends on either; both link only S0/K crates (authd also the runtime).
  Each runs as its own role account (a `launchd` daemon on aarch64-darwin) and checks the peer's uid on every
  socket connection: `SO_PEERCRED` on x86_64-linux, `getpeereid` on aarch64-darwin. Where the split cannot be
  proven, the sealer refuses 618 on either target (§26.15).
  *Rejected:* the sealer as a gym module (crate-internal visibility is no boundary; X2 §3.6).
- **ADR-LIFT-01 — Lifts copy files from the FrankenSim origin at FD-FSIM-LIFT, never mining's copies; the fs-math
  lift is the five-file closure.** One provenance chain per file (path, commit, blob id) lets GATE-LIFT-01 detect
  drift with `git show` alone; B1's three-file list does not compile (ADJ P4). *Rejected:* fs-* crates as deps.
- **ADR-LIFT-02 — fs-evidence's colour algebra is an analogue; `fmine-claim` is a Lift candidate ruled by §7 at M0;
  `seal.rs` is Pattern.** fs-evidence drags nightly fs-qty (X-B1-11); the realistic mining lift is ≈ 11.5k lines,
  not 27k (C039); FDC's seal is a process boundary (INV-P1), mining's is in-process. *Rejected:* lifting fmine-gen.

### 30.4 The atlas (spine §S9)

| Crate | Created | Layer | Owner § | First gate test |
|---|---|---|---|---|
| `xtask` | M0 | T | §29–§30 | GATE-SCOPE-01 planted negatives |
| `fdcare-core` | M0 | S0 | §8–§9, §12.4 | money, time and id KATs on stable 1.100 |
| `fdcare-claim` | M0 | K | §7, §11 | no-laundering composition laws |
| `fdcare-ledger` | M0 | S1 | §12 | hash-chain replay; GATE-AS-RUN-01(a) |
| `fdcare-runtime` | M0 | E | §29 | GATE-AS-RUN-01, GATE-AS-SEC-01 |
| `fdcare-law` | M0 | K | §24 | first edition KAT bit-exact |
| `fdcare-world` | M0 | K | §13–§23 | custody conservation |
| `fdcare-gym` | M0 | K/E | §26 | known answers bitwise |
| `fdcare-sealer` | M0 | B (bin) | §26 | GATE-SEAL-01 |
| `fdcare-cli` | M0 | U | §28 | envelope golden; §S12 flags constant false |
| `fdcare-acct` | M1 | K | §25 | KAT-DC footing |
| `fdcare-bridge` | M1 | E (sans-I/O) | §29, §33 | airlock digest refusal (514) |

Outside main are the closures of §29.4; M2 unlocks `fdcare-authd`, `-authz`, `-effects`, `-demand`, `-decide` and
`-cards`. This part adds the module `fdcare-core::lift` (§30.7) and the sub-module `fdcare-world::cards::physics`
(matdb card reader, downstream physics models, surface reader; §31), beside §23's decision cards; both move with
`cards` to `fdcare-cards` at M2. A separate physics crate needs an ADR and a positive DECIDE-FSIM-01 (ADJ-11). §17–§20
add the `fdcare-world` modules `service` (M2), `settle` (settlement M2, workbench M3), `space::estate` (work packages
and remedies M2, graph M3) and `trust::care` (M1), and §32 adds S0's `rights`; none adds a crate.

### 30.5 Layers and dependency law

| Layer | Crates or modules | May depend on |
|---|---|---|
| S0 | `fdcare-core` (its modules are listed below) | std only; stable-checkable; the only main crate ingest links |
| K | `fdcare-claim` → `fdcare-law` → `fdcare-world` → `fdcare-gym`, `fdcare-acct` | S0 and K rows to the left |
| S1 | `fdcare-ledger` (I/O through a `Store` trait implemented in E) | K, S0 |
| E | `fdcare-runtime`; `fdcare-bridge` (sans-I/O, executed by the runtime) | all below |
| U | `fdcare-cli`; `fdcare-mcp` via `fdcared`'s socket (FMT-MCPCALL-1, §28.9) | all above; no authority path |
| B | `fdcare-sealer`, `fdcare-authd` (own OS users) | S0, K (authd: also E); nothing depends on them |
| T | `xtask` | everything; never a production dependency |

S0's modules are `ids`, `units`, `money`, `time`, `count`, `rights` (§32.4's `SourceRights`, `LineageNode`,
`WonderCell`, `CrossingContract`, `VerificationStatus`, `LicenceLane` and `DocRef`, beside `count`), `acts`,
`refusal`, `registry`, `kernelctl` and `lift`. Every opaque identifier or reference that a K-layer public type names
is an S0 newtype in `fdcare-core::ids` (`ClaimId`, `MeasurandId`, `ScenarioId`, `TrialDesignId`,
`AssignmentRecordRef`, `EditionId`, `RuleRef`, `ForecastId`, `PolicyRef`, `ModelFamilyId`, `VintageRef`, `SourceId`,
`SessionId`, `RoleId` and the rest of §7.4's list); `AnchorRef` (a digest of §12.4's `Anchor`) replaces `Anchor` in
`ClaimView`. The owning section defines what the id denotes and who may mint it; S0 holds only the newtype. `xtask
check-layers` fails a K type that names a non-S0 type. T-H's suite contract (§29.12) and T-G's recovery checkpoint
(§29.11) are modules of `fdcare-runtime`, so neither track adds a crate. `fdcare-gym::score` has no edge to
`fdcare-acct::simfold` (ADJ-5). `xtask check-layers` reads `use` paths per module, so the law holds before any split
(GATE-LAYER-01). The modules `fdcare-world::authz` and `::effects` (due to split at M2 into `fdcare-authz` and
`fdcare-effects`) and `::utter` (a module with no planned split) use S0, `fdcare-claim`, `fdcare-law` and each other's
public types only, never another world module, so each split is a file move and `utter` could split the same way.
`utter`'s sealed kinds are minted by sibling modules only through `utter::seal`, whose call sites `xtask check-seals`
restricts (`registries/seals.toml`; §17.4). Types every layer cites live in S0, not in a K crate: the act vocabulary
(`fdcare-core::acts`, §12.4), `SubjectId` and the count cell (`ids`, `count`, §9.4); this is what keeps `fdcare-claim`
and `fdcare-law` free of an edge up to `fdcare-world`.

### 30.6 Types, contracts and invariants

```rust
pub struct MilestoneAllowlist {            // FMT-ALLOW-1: registries/allowlist.toml
    pub milestone: Milestone,
    pub crates: BTreeMap<ClosureId, Vec<CrateName>>,
    pub bins: Vec<(CrateName, BinName)>,   // M0: fdcare, fdcare-sealer, fdcare-ingest (ingest closure), the
                                           // fdcare-runtime lab harness (never shipped); M2: fdcare-authd,
                                           // fdcared (a second fdcare-cli bin)
    pub max_main_crates: Option<u16>,      // Some(12) for M0 and M1
    pub verb_ceiling: Milestone,           // a verbs.toml row above it fails (§28 owns verbs.toml)
}
```

**Workspaces.** The root Cargo workspace is the main closure: the crates of §30.4 and `xtask`, with one
`Cargo.lock` and `rust-toolchain.toml`. Each satellite closure is its own workspace under `closures/` (`ingest` at
M0, `mcp` at M2) or `fsim-scenes/`, listed in the root's `exclude` so Cargo never unifies its graph with main's,
each with its own lock and toolchain file. `closures/ingest/` holds the `fdcare-ingest` package, which reaches S0
`fdcare-core` by an in-repo path at the same commit (P-1 forbids path edges to siblings, not inside the
repository). BD-002 creates both shells: the root workspace's M0 crates and `closures/ingest/` with an empty
`fdcare-ingest` bin and no fsqlite edge, so no rider crate is locked at BD-002; BD-009 adds the snapshot module
and FD-FSQL-00. `xtask check-closure` builds each workspace separately and records the ingest bin's digest for its
airlock row (§29.7).

Each crate's CONTRACT.md, and each boundary module's section, has nine headings checked by `xtask
check-contracts`: purpose, layer, closure and unlock; owns and does not own; public types and formats with versions
and determinism class; invariants and guards; refusals with exit and fix; no-claims; stack rows and lifts; verbs
and gates; split or retirement condition.

- **INV-SCOPE-1** No workspace member, crate directory, bin target or verb exists outside the active allowlist.
- **INV-SCOPE-2** A boundary module imports only from lower layers and its own submodules.
- **INV-SCOPE-3** A lifted file is never edited in place; a change is a new lift row or an analogue.

### 30.7 The lift registry

`registries/lifts.toml` (FMT-LIFT-1) holds `[[lift]]` and `[[analogue]]` rows with full repository paths (under
`crates/`), origin blob ids and each row's pin (FD-FSIM-LIFT for L-01…L-04, FD-MINE-00 for L-05); line counts are
`git show <pin>:<path> | wc -l` (re-run 2026-11-28; L-05 on 2026-11-29).

| Id | Origin at frankensim `09fa00f3ff` (L-05: franken_mining `0647adfd`) | Target | Closure fact | Golden |
|---|---|---|---|---|
| L-01 | `crates/fs-blake3/src/lib.rs` (806 lines); `identity.rs` (6,498) out | `lift::hash` | no deps | BLAKE3 KATs |
| L-02 | `crates/fs-math/src/{det, det/extended, dd, eft, payne}.rs` (1,702) | `lift::det` | payne, eft | 10⁴ args |
| L-03 | `crates/fs-rand/src/philox.rs` (171) | `lift::philox` | self-contained | 10⁴ draws × 16 keys |
| L-04 | `crates/fs-eproc/src/{lib, bernoulli, hardening}.rs` (1,399) | `lift::eproc` | L-02 (`lib.rs:32`) | e-paths |
| L-05 | `fmine-claim/src/{label, refclass, representation, dag{,/replay}, origin}.rs` | `fdcare-claim` | §7.3 | NL |

L-04 leaves out the tests that call `fs_obs` and the dev-dependencies `fs-obs`, `fs-surrogate` (X2 §3.7). L-05's six
files (under `crates/`; golden: the NL-1…NL-20 property set, not bitwise) are 4,968 lines (438 + 672 + 1,044 + 652 +
755 + 1,407), plus the epistemic enums of `fmine-evidence/src/epistemic.rs` (605); `dag.rs` lands as `cone` and
`origin.rs` as `evidence_origin`, and `reliance.rs` and `inspection.rs` stay behind (ADR-CLAIM-01). Analogues
(Pattern, no code): A-01 fs-evidence colours → `fdcare-claim` (nightly fs-qty coupling); A-02 fs-voi EVPI and
fs-robust CVaR → `fdcare-world::decide` (both reach fs-evidence); A-03 fs-scenario `Violation{code, what, fix}` →
`fdcare-core::refusal` (R3 §2.2); A-04 `fs-g1-train` `reset(seed)`/`step(action)` → §26's interface (a locomotion env
without a sealer, C005); A-05 `fmine-gen/src/seal.rs` → §26's sealer types (in-process; INV-P1).

### 30.8 Refusals, verbs and what an agent sees

| FDCARE-REF- | Name | Fires when | Exit | Fix |
|---|---|---|---|---|
| 524 | NotOnAllowlist | a member, crate, bin or verb of a later milestone | 8 | wait, or draft an amendment |
| 525 | LayerBackEdge | a module imports from a layer above it | 8 | move the type down |
| 526 | ContractIncomplete | a contract lacks a heading or cites an unknown code | 8 | the named heading |
| 527 | LiftDrift | a lifted file differs from its origin blob or golden | 8 | a new lift row or analogue |

The four codes form one sub-family with exit 8 (§11.4; App. I.4).

`fdcare scope status [--json]` (M0, read) shows the milestone, allowlists per closure, crates under active change
against the alarm, LOC per crate (reported only) and the next unlock with its gates. `fdcare crate contract <crate>`
(M0, read) returns the parsed contract linked to its verbs and gates. An agent may draft an allowlist amendment for
the owner to ratify; it may never add a later milestone's crate or verb.

### 30.9 Gates, OPEN and what it does not claim

| Gate | Check | Pass criterion | When |
|---|---|---|---|
| GATE-SCOPE-01 | `xtask check-allowlist`: members, `crates/*`, bins, verbs | 0 outside; main ≤ 12 to M1 | every PR |
| GATE-LAYER-01 | `xtask check-layers`, `xtask check-seals` | 0 back-edges; 0 `score` → `simfold` edges | every PR |
| GATE-CONTRACT-01 | `xtask check-contracts` | nine headings everywhere; 0 dangling citations | every PR |
| GATE-LIFT-01 | lifts vs origin blob ids and goldens at each row's pin | every row equal | M0; each re-pin |

Planted negatives that must fail: `crates/fdcare-demand` at M1; an `fdcare-authd` bin at M0; an `fdcared` bin at M1; a
verb with `milestone = "M3"` at M1; a 13th main crate at M1; `use fdcare_runtime` inside `fdcare-world`; `ClaimView {
at: fdcare_ledger::Anchor }` in `fdcare-claim`; a call to `utter::seal::contracted` from `fdcare-world::ops`; a
one-byte edit to a lifted file. The checks are deterministic, so a correct tree always passes; a lift that fails its
golden becomes an analogue with its own known answers. **OPEN-SCOPE-1:** split `fdcare-world` before M2 if its build
time blocks agents? Owner ratifies at M1; default: no split before M2. The atlas is not the final crate set, and LOC
predicts nothing here.

## 31. FrankenSim and matdb expansion program

### 31.1 What it owns and decisions served

This section owns how FrankenDeathcare uses and expands FrankenSim and its materials database: which cards go
upstream, how matdb data are read, which physics FDC models itself, what the pinned binary computes and when FDC
may link FrankenSim. It serves "really leverage and expand on frankensim and frankensim's existing elaborate
materials database" (E002) within FrankenSim's rules. Physics touches cooler hold after a power or door failure,
retort preheat and hot-loading, prep-room ventilation and, later, vault buoyancy and ground surveys; it sets
capacity and risk constraints here, not economics (§31.4).

- **Base facts (FACT; FrankenSim as read for MOR_CASE and rechecked 2026-11-28).** No file covers cremation,
  mortuaries, embalming, funerals, cemeteries or caskets (E184; C012 VERIFIED). Kitchen carriers exist: walk-in
  coil cards, the Gosney–Olama doorway, a PR-EOS refrigeration cycle and Choi–Okos (E180; E181; E185–E187). The
  coil card is valid for T_box 268.15–293.15 K, which holds FL ≤ 40 °F (277.6 K) and WA ≤ 48 °F (282.0 K) (E180;
  E265); Choi–Okos is valid −40…+150 °C and refuses outside −50…+250 °C (E185). matdb has 991 manifests, pack
  schema 8 and 97.2% of seed-v1 uncertainty rows `unstated`, read as NoClaim (E158; E160–E162); a manifest not
  `permitted` fails to compile and pack ids share one flat namespace (E163; E165). Until Component v1, accepted
  work is repairs, Components, adapters, slices, cards and oracle tests (E153; C013 VERIFIED); uncompiled source
  goes to the coordinator as a `git format-patch` marked UNCOMPILED (E156; `AGENTS.md:283-290`); RULE 1.1 caps a
  run at 16 GiB, 8 cores and 1 h (E157). `frankensim system` has no coil, infiltration or Choi–Okos element kind,
  and `surrogate compile` takes only `walkin_stage1_btu_wall` and `polynomial_doe` with ids `^(NSF|ARCH)-` (ADJ
  P2, P3; `system_command.rs:91`). Combustion of remains, soot, PCDD/F, Hg partitioning and dispersion are absent
  (E195; E199). Of 27 capabilities, 17 are at L2, 10 at L1 and none at L3 or above (E149).

### 31.2 Verdicts on method

| Candidate | Verdict | Role here | Anchors |
|---|---|---|---|
| Lift-only, nothing upstream | KILL as posture | its lift list is §30.7 | H-B1-E; X2 §4 |
| Cards upstream, models downstream, Data, surfaces ≤ Estimated | SURVIVE amended | the program | H-B1-F; ADJ-11 |
| No-code `frankensim system` WS-COOLER (BET-B1-4) | KILL | downstream model | ADJ-11; X2 §3.1 |
| WS-RETORT-SHELL flips add-a-retort (11–13 pp) | DOWNGRADE | preheat, hot-loading (±3.33 pp) | ADJ-11; X2 §3.2 |
| FrankenSim hosts a deathcare physics program | DOWNGRADE | graduation only | H-B1-G; X2 §6 |
| `fs-g1-train` RL env as the gym | REJECT | interface pattern (A-04) | C005 |
| A surface digest over header and values only | KILL | full semantic identity (ADR-FSIM-07) | R3-S02 |
| Split conformal as a way to fit surfaces | KILL | calibration of a fitted predictor (ADR-FSIM-08) | R3-S08 |
| One lumped body temperature reported as core | AMEND | adequacy envelope; core/shell (ADR-FSIM-09) | R3-S09 |
| A 2% cost share as the graduation test | AMEND | decision sensitivity; cost as context (DECIDE-FSIM-02) | R3-S09 |

### 31.3 Decisions

- **ADR-FSIM-01 — Upstream only physical-property card data plus oracle tests through an existing leaf law.** Each
  goes to FrankenSim's coordinator as a `git format-patch` marked UNCOMPILED; FDC never pushes (INV-UA-1). Both
  are on the accepted menu (E153), and Rule 2 keeps fitted values and recipes out (E156). *Rejected:* all deathcare
  cards upstream; a FrankenSim deathcare program now (H-B1-G).
- **ADR-FSIM-02 — FDC data-consumes seed-v1 and kitchen-v1 at a pinned commit.** `xtask cards sync --pin <rev>`
  reads `git show <rev>:data/matdb/…`, caches under `corpus/fsim/<rev>/` with BLAKE3 and blob ids, and fails
  offline on drift (GATE-CARD-01). One source per value; an upstream fix arrives by pin bump, never by hand edit.
  Every card consumer, §21's equipment cards included, reads through `fdcare-world::cards` (`fdcare-cards` from
  M2, §30.4) at FD-FSIM-DATA (FMT-CARDPIN-1); binary and worker runs go through `fdcare-bridge::frankensim` (M2)
  and reach the world only as FMT-SURF-1 surfaces, so no world → bridge edge exists (GATE-LAYER-01).
- **ADR-FSIM-03 — Biological, fitted, recipe, emission-factor, catalogue and economic cards are downstream, in a
  format-identical `fdcare-` corpus; legal thresholds are never cards.** OSHA limits, afterburner rules,
  refrigeration deadlines and setbacks are effective-dated `fdcare-law` editions (§24): matdb has no jurisdiction
  or effective-date axis, and a law is not a material property.
- **ADR-FSIM-04 — Body cooling and cooler load are a downstream Cx-free model in `fdcare-world::cards::physics`.**
  The `system` scene cannot bind coil, infiltration or Choi–Okos cards and `surrogate compile` has no scene driver
  (ADJ-11), so the model reads the coil and doorway cards as Data, fits its own surfaces from its own runs and
  calibrates their prediction sets under ADR-FSIM-08. *Rejected:* a worker crate for a lumped ODE; waiting on
  UA-FSIM-25a/25b.
- **ADR-FSIM-05 — The retort study is preheat and hot-loading only.** Shell conduction governs morning preheat and
  idle cool-down; per-case time is set by combustion, which FrankenSim lacks. *Rejected:* using it to size retorts.
- **ADR-FSIM-06 — Every surface is ≤ Estimated with `NoRegulatoryCertification`; the gym reads surfaces, never the
  worker or binary; physics plans and never evidences a legal requirement.** FrankenSim's Estimated maps to FDC
  class ModelledUncalibrated (§7) until FDC's own forecast family for that output is scored on measured outcomes
  such as cooler energy or retort fuel logs (C014 PARTIALLY_SUPPORTED).
- **ADR-FSIM-07 — A surface's identity is the digest of every semantic input to reading it (R3-S02; requirement
  F).** FMT-SURF-1 version 2 hashes, with BLAKE3 under the domain tag `fdcare:surf:v2`, a versioned and
  length-prefixed encoding of the header, each named axis with its unit, unit basis and coordinates, the shape and
  storage order, the interpolation and extrapolation policy, the output definition (measurand, unit, statistic),
  the values, the validity mask and the calibration contract, in that order, excluding only the digest field.
  Scalars follow §12's FMT-SCALAR-1: non-finite values are rejected rather than used as an informal unknown, −0 is
  stored as +0, masked points hold +0, and coordinates are finite and strictly increasing. The outer CAS digest
  protects the bytes received; the inner digest is the identity that certificates, `CardPin`-style references and
  receipts cite, and the reader recomputes it on open (542 on mismatch or an undecodable field). A round trip
  preserves the canonical bytes. *Rejected:* `header ‖ 0x00 ‖ values`, which leaves axes, units and order out.
- **ADR-FSIM-08 — Conformal calibration has a stated job: prediction sets around an existing predictor against
  named reference outcomes (R3-S08).** Each surface carries a `CalibrationContract`: the predictor, its fit design,
  the calibration population and its independent split, the target coverage, the score, the finite-sample
  correction, the coverage kind (marginal, per regime or simultaneous), the final validation set and the reference
  (the reference solver, or measured outcomes). For hours-to-bound the score is trajectory-level on the time to the
  bound, not a pointwise temperature residual. Coverage against a simulator is a statement about that simulator;
  interpolation error, real-world model discrepancy, population variation and sensor noise are separate terms. A
  fixed design grid is not assumed exchangeable with adaptively chosen deployment queries. With n calibration
  residuals the split-conformal quantile index is k = ⌈(n + 1)(1 − α)⌉; when k > n the radius is unbounded and the
  surface reports `Unbounded` (543), never a clamp to the largest residual (Angelopoulos and Bates, App. D; R3-S08;
  App. L; https://arxiv.org/html/2107.07511v6).
- **ADR-FSIM-09 — The thermal model predicts core temperature only inside a checked adequacy envelope (R3-S09).**
  Cooler air, body surface and body core are separate measurands, and a law threshold binds the measurand and
  location its edition names (§24's INV-LAW-9). The lumped body model reports `BodyLumped`; it may stand for
  `BodyCore` only where a Biot or timescale check passes (Bi = h·L_c/k < 0.1 [U]) or a comparison against measured
  curves or a multinode reference bounds the core error over the operating range. Elsewhere the model is a two-node
  core/shell network or a bounded higher-fidelity surrogate, and an unsupported core query refuses 544. Each run
  stores initial-condition uncertainty (core and shell starting temperatures) and the common-mode power and
  refrigeration failures it shares with §21's resilience envelope. Validation is on time to bound, not kWh or mean
  temperature. The check is §31.7's lumped-cooler adequacy test, and its `AdequacyCheck` digest is what §16 and
  §21 cite before reading a thermal reserve.

### 31.4 Where physics moves a decision

- **Share of value (DERIVATION).** Physics-sensitive opex (gas, refractory wear, cooler energy) is $57k–$185k a
  year, 0.28–0.47% of FS-1 revenue (X-B1-13), or 0.37–0.63% of total cluster cost at SCI's 2025 margins (X2 §3.2;
  E216). It earns its place only through constraints: clock-breach risk, capacity and scheduling.
- **Preheat vs cycle time (DERIVATION, X2 §3.2; ADJ-6's 2 retorts).** ±20 min/day of preheat × 2 retorts × 250 d
  = ±166.7 h against 5,000 retort-hours on one 10-h shift = ±3.33 pp of utilisation, the same for any retort
  count. Cycle-time error of ±0.5 h moves it 11–13 pp (X-B1-14), but that time is set by combustion, absent from
  FrankenSim (E195).
- **No add-a-retort flip under lawful baselines (DERIVATION; re-run on ADJ-6's 2 retorts).** On two shifts
  (16 h × 250 d × 2 retorts = 8,000 h) the high FS-1 case is 2,275 × (0.9 × 2.5 + 0.1 × 3.0) h = 5,801.25 h,
  72.5% a year and 87.0% at the × 1.2 peak. Peak load 580.1 h a month against X2 §3.2's 85% ceiling (566.7 h)
  overflows 13.4 h ≈ 5.3 cases a month, ≈ 11 cases over two winter months: ≈ $2.2k a year at the $350 trade fee
  (ADJ P8; E283) less $145 owned cost (≈ $3.7k gross), against $267k–$1.5M of capex plus air permitting (E268;
  E281). B4's $420 trade figure is unsourced and not used.
- **Batching is a real lever.** E283 gives preheat 8 therms (INFERENCE), a warm case 12 and a cold case 25, which
  conflict: 12 + 8 = 20, not 25. Fuel per case for n consecutive cases is therefore carried as two curves,
  12 + 8/n (20, 16, 14, 13 at n = 1, 2, 4, 8) and 12 + 13/n (25, 18.5, 15.25, 13.6), and GATE-PHYS-01 takes both
  as inputs until a measured fuel log settles which holds (WS-PREHEAT, M2).
- **Decisions served.** WS-COOLER-DC (M1 model, M2 surface): hours to the legal bound after a power or door
  failure, generator and surge sizing (§16, §21). WS-PREHEAT (M2): batching and hot-loading (§16). WS-PREP (M3):
  well-mixed box C(t) = G/Q·(1 − e^(−Qt/V)) gives room-average concentration bounds per ventilation state and
  emission bound; §22 reads them as a modelled breathing-zone bound only through a measured breathing-zone to room
  ratio, otherwise its exposure check is Indeterminate (§22's ADR-WORK-04). WS-VAULT (M3+): uplift
  ρ_w·g·V − W for flood-zone interment (§18). WS-GPR (M3+): reflection r = (Y_i − Y_t)/(Y_i + Y_t) for survey vs
  register reconciliation (§18). Emissions screens use NEI factors, Estimated (E358; M3).

### 31.5 The Data posture and the downstream corpus

- **M1 packs read at the pin.** `kitchen-v1/surfaces/lumped-cooling-coil-walkin` (`walkin_cooler_18k_btuh`:
  5,275 W, COP 2.65; E180) and `…/doorway-gosney-olama-infiltration` (C_d 0.663; E181) for WS-COOLER-DC;
  `seed-v1/tissue-density-stated-plos-pcbi1004907` (E177) for body thermal mass; Superwool, ProRox and alumina
  insulation plus air, N₂, O₂, CO₂ and H₂O (E174; E176) for WS-PREHEAT. Other seed-v1 packs are read only when a
  named decision cites them and the card changes that decision within its validity range (IW-15).
- **Refusal semantics.** A query outside a card's validity box refuses (533), never extrapolates: a 900 °C
  Choi–Okos query refuses and a 4 °C cooler query passes. 533 is the one off-box refusal for every card and
  surface consumer; §21's domain guard delegates to G-CARD-BOX. `Unstated` uncertainty maps to NoClaim (E161),
  so such a value cannot lift a decision claim above its weakest input (§7 NL rules).
- **Downstream corpus.** `data/matdb/fdcare-v1/<pack>/{manifest.tsv, properties.tsv | constitutive.tsv}` in
  FrankenSim's grammar at the pin, pack ids `fdcare-<topic>-v<n>` (one flat namespace, E165), law ids `fdcare-*`.
  FDC parses the TSV itself; format identity is checked by the pinned `xtask matdb-pack` in a separate clone with
  `CARGO_TARGET_DIR` outside FrankenSim, inside RULE 1.1.
- **Downstream families (all ≤ Estimated).** Body-composition populations [U]; post-mortem cooling correlations [U];
  retort process fits (time and fuel vs mass, fat fraction, container, start temperature), Indeterminate until a
  Shadow tenant's logs exist; refractory wear as a reference class (hearth 1,000–5,000 cases, E282); emission
  factors; AH and NOR recipes; vault and casket catalogues; fleet road-load [U].
- **Restricted data** (operator logs, vendor reports) live in a private tree, never compiled by the stock tool until
  UA-FSIM-21 lands and never exported (536).

### 31.6 Placement, upstream asks and the landing lane

The honest scale is about a dozen card packs plus schema and tooling asks: expansion in data, not engines. Only
body composition is deathcare-unique, and it waits on the owner (OPEN-FSIM-1). Every ask has a format-identical
downstream twin from day one, retired by a pin bump when the upstream pack lands (INV-CARD-1). Ids 01–24 follow
R3 §5.3; 25a/25b follow ADJ-11. A row naming several ids whose fields agree (04/10/11/16, 05/12/14/15/17) is
one FMT-ASK-1 row per id in `registries/upstream_asks.toml`, each with the row's priority, fallback and needed-by.

| Ask | Content | Oracle via existing law | Pri | Serves | Needed |
|---|---|---|---|---|---|
| UA-FSIM-01 | refractories: fireclay, high-alumina, IFB, castables | `LayeredWall` | P0 | WS-PREHEAT | M2 |
| UA-FSIM-02 | human reference proximate cards (owner first) | `ChoiOkosTable::from_card` | P0 | WS-COOLER-DC | M2 |
| UA-FSIM-09 | embalming chemicals: Antoine, Henry, density | Antoine; Henry partition | P0 | WS-PREP | M3 |
| UA-FSIM-06 | Hg thermochemistry, Hg(g) species | gas-phase speciation | P0 | emissions | M3 |
| UA-FSIM-07 | NO, NO₂, N₂O, HCl, Cl₂, HCN, CH₂O NASA-9 | Kp(T) vs JANAF | P1 | emissions | M3 |
| UA-FSIM-03 | tissue k, c_p, ρ (licence OPEN) | transient slab | P1 | WS-COOLER-DC | M2 |
| UA-FSIM-13 | measured soil dielectric and conductivity | `plane_wave` reflection | P1 | WS-GPR | M3 |
| UA-FSIM-04/10/11/16 | energetics; KOH; monument stone; board, char | closure, beam, char | P1 | none yet | none |
| UA-FSIM-05/12/14/15/17 | hydroxyapatite; copper; implants; Li; steel | query or slab | P2–P3 | none yet | none |
| UA-FSIM-18 | oracle: body cooling on fs-conduction | measured curves | P2 | calibration | M3 |
| UA-FSIM-08 | non-kitchen stream basis (touches fs-ports v0) | well-mixed box | prop. | WS-PREP | none |
| UA-FSIM-19 | schema: population variability | — | P2 | body comp | M2 |
| UA-FSIM-20 | schema: categorical claims | — | P2 | soil | M3 |
| UA-FSIM-21 | restricted corpus | — | P1 | logs | M3 |
| UA-FSIM-22 | `matdb-catalog --root` + prefixes | — | P2 | namespace | M3 |
| UA-FSIM-23 | deferred law: aerobic composting | — | P3 | NOR | none |
| UA-FSIM-24 | deferred law: plume screen | — | P3 | dispersion | none |
| UA-FSIM-25a | archetype namespace `FDCARE-[A-Z0-9-]+` | — | P1 | surrogates | none |
| UA-FSIM-25b | system-scene DOE driver | — | P2 | surrogates | none |
| UA-FSIM-26 | reconvergence: registry asupersync, suite toolchain, L3 | — | P3 | graduation | none |
| UA-FSIM-27 | a fetchable tag or branch containing `09fa00f3ff` (R3-S01) | — | P1 | closure archive | none |

Until a schema ask lands, population spread is a separate `_sd` claim (the FSRI precedent, R3 §3.3) and
categories are downstream enums. Not asked, by ruling: decomposition, cooling correlations, emission factors,
recipes, regulatory limits, catalogues, soil van Genuchten classes, economics.

**Landing lane.** A pack is a bundle: `manifest.tsv`, `properties.tsv` or `constitutive.tsv`, a page-cited guide
under a neutral name and an `xtask/tests/*` oracle through the named law. Upstream packs take seed-v1 naming; only
downstream packs carry `fdcare-`. Sources must honestly be `permitted` (E163); IT'IS, NIST SRD 69 and ICRP data
stay out until their licences are read (OPEN-FSIM-2). `fdcare card contribute --prepare` writes the patch to
`outbox/upstream/frankensim/`, the owner routes it, and the submission starts a 12-week clock (BET-FSIM-1).

### 31.7 Downstream models, studies and surfaces

- **WS-COOLER-DC.** The body is a lumped heat capacity (mass × c_p from body composition via Choi–Okos-form
  correlations, coefficients [U] until page-cited) behind a conductance network (wrap, tray, air film) to the
  cooler air node, which carries the coil and doorway cards. Outputs, each a named measurand: cooler air
  temperature, lumped body temperature (core only inside ADR-FSIM-09's envelope), cooler load and kWh a day, and
  hours to the bound after a power or door failure for the measurand the `fdcare-law` edition names (E265).
  **Adequacy (DERIVATION, `python3 -I`; inputs ASSUMED).** On GATE-PHYS-01's inputs (80 kg, UA = 10 W/K) with
  density 1,000 kg/m³ (V = 0.08 m³), surface area 1.9 m² and tissue conductivity 0.5 W/(m·K): L_c = V/A ≈ 0.042 m,
  h = UA/A ≈ 5.26 W/(m²·K) and Bi ≈ 0.44, above 0.1, so the one-node output is not a core temperature at these
  inputs and WS-COOLER-DC carries the two-node core/shell model from M1. Two starts with one mass-weighted mean
  (7.6 °C as 60% core at 10.0 °C and 40% shell at 4.0 °C, or uniform 7.6 °C; ASSUMED fractions) must give
  different core forecasts with their own bounds.
  **The lumped-cooler adequacy test (R3-S09; §16's ADR-OPS-06 and GATE-DEMO-09 (e), §21's ADR-ASSET-04 cite it).**
  Per case class (mass, body-composition band, wrap, tray, placement) and compartment state it returns one
  `ThermalAdequacy` verdict (§31.8). (1) Timescale check: Bi = h·L_c/k, the ratio of the internal conduction time
  L_c²/α to the external time τ = m·c_p/UA, bounded over the class's input intervals; `LumpedAdmitted` needs the
  upper bound of Bi below 0.1 [U], so a class whose Bi interval straddles 0.1 is not admitted by it. (2)
  Reference check: where (1) fails, the lumped output still stands for core if measured cooling curves or a
  multinode reference bound its core error in time to the bound over the operating range (door cycling, initial
  core/shell spread, power loss, pull-down) within the calibration contract's tolerance. (3) Otherwise
  `CoreShellRequired`: the two-node output with its stored initial-condition bounds is used. (4) With neither model
  supported for the class, `Indeterminate`: every consumer uses its declared conservative envelope (§21's
  KILL-ASSET-1). At GATE-PHYS-01's inputs the internal time is ≈ 12,410 s (3.45 h) against τ = 28,000 s (7.78 h),
  so Bi ≈ 0.44 and the 80 kg class is `CoreShellRequired` (DERIVATION, `python3 -I`). A thermal reserve that §16 or
  §21 reads cites its verdict's digest; one read from a lumped output without `LumpedAdmitted` refuses 544.
  A trajectory is truncated where any input card's box ends (doorway T_cold ≤ 288.15 K, E181; coil T_box ≤
  293.15 K, E180): the output carries `valid_until` and an Indeterminate tail, never an extrapolation. Hours to
  FL's 277.6 K or WA's 282.0 K stay inside both boxes; long outages and post-restore pull-down leave them, and
  pull-down sizing above the box uses a declared conservative envelope (§21 KILL-ASSET-1) until a card covers it.
- **WS-PREHEAT.** Fuel and time per case against consecutive cases and idle gaps. Shell cool-down between cases is a
  `frankensim system` scene through card-backed thermal components (`system_command/materials.rs:1-8`) with
  UA-FSIM-01 refractories or their twin. Where FrankenSim can run the same lumped network with constant parameters
  (`system_command.rs:91`), its run is an Oracle check on FDC's model, never a production input.
- **Worker workspace (`fdcare-fsim-worker`, ADR only)** when a study needs library physics the binary cannot reach.
  Its buildability is OPEN (47 out-of-repo path manifests, E144). Without it FDC fits surfaces from its own
  downstream model runs; conformal calibration then sets prediction intervals around that fitted predictor against
  reference runs and supplies no physics (ADR-FSIM-08).
- **Budget and calibration roles (DERIVATION, `python3 -I`).** Each run ≤ 16 GiB, ≤ 8 cores, ≤ 3,600 s (E157).
  WS-PREHEAT: 3 idle gaps × 4 loads × 3 start temperatures = 36 design runs fit the surface. Six held-out runs used
  as the calibration set would give k = ⌈7 × 0.95⌉ = 7 > 6, an unbounded 95% radius whose largest finite order
  statistic reaches only 6/7 ≈ 0.857 rank coverage; a finite 95% radius first exists at n = 19 (k = 19), a
  theoretical minimum, not a recommended size. So the plan is 36 fit runs, ≥ 19 independent calibration runs drawn
  from the deployment query distribution, and 6 final validation runs: 61 runs at ≈ 10 s (ASSUMED) ≈ 10 min a pin.

### 31.8 Types and interfaces

```rust
pub struct LicenceRef { pub licence: LicenceId, pub attribution: Option<String> } // the manifest's terms; App F.1
pub struct CardPin { pub fsim_rev: GitRev,                                        // FMT-CARDPIN-1
                     pub packs: Vec<(PackId, GitBlobId, Digest32, LicenceRef)> }
pub enum CardSource { Upstream { pack: PackId, rev: GitRev, line: u32 },
                      Downstream { pack: PackId, twin_of: Option<UpstreamAskId> } }
pub struct CardClaim { pub property: PropertyName, pub value: Qty, pub validity: ValidityBox,
                       pub uncertainty: CardUncertainty, pub class: EvidenceClass, pub source: CardSource }
pub struct SurfaceHeader {            // FMT-SURF-1: the seven provenance fields
    pub study: StudyId,               // "WS-COOLER-DC" | "WS-PREHEAT" | …
    pub producer: Producer,           // Downstream{model, fdcare_build} | FrankenSim{rev, bin, scene, closure}
    pub inputs: Vec<(InputKind, String, Digest32, LicenceRef)>, // by digest, with licence and attribution
    pub validity: ValidityBox, pub calibration: CalibrationContract,   // ADR-FSIM-08
    pub class: EvidenceClass,         // ≤ Estimated; ModelledUncalibrated in FDC terms (§7)
    pub authority: AuthorityTag,      // NoRegulatoryCertification, non-waivable
}
pub struct CalibrationContract {      // ADR-FSIM-08
    pub predictor: Digest32, pub fit_design: DesignId, pub calibration: (PopulationId, SplitSeed, u32 /* n */),
    pub target: Ratio, pub score: ScoreKind,        // e.g. TimeToBound trajectory score
    pub correction: FiniteSample,                   // SplitConformal { k = ⌈(n+1)(1−α)⌉ } | …
    pub kind: CoverageKind,                         // Marginal | PerRegime { regimes } | Simultaneous
    pub validation: (PopulationId, u32), pub reference: Reference,   // ReferenceSolver { closure } | Measured
    pub radius: Radius }                            // Finite(f64) | Unbounded (543); never clamped
pub struct SurfaceAxis { pub name: AxisName, pub unit: UnitRef, pub basis: UnitBasis, pub coords: Vec<f64> }
pub struct SurfaceArtifact {          // FMT-SURF-1 v2 (ADR-FSIM-07)
    pub header: SurfaceHeader, pub axes: Vec<SurfaceAxis>,   // axis order is the storage order
    pub shape: Vec<u32>, pub order: StorageOrder,            // RowMajor; strides derived, never stored
    pub interpolation: Interp, pub extrapolation: Extrap,    // Multilinear | …; Extrap::Refuse (533) only
    pub output: OutputDef,                                   // measurand, unit, basis, statistic (ADR-FSIM-09)
    pub values: Vec<f64>, pub mask: BitVec,                  // finite (FMT-SCALAR-1); a set bit marks invalid
    pub digest: Digest32 }   // BLAKE3("fdcare:surf:v2" ‖ for each field above in order: tag ‖ u64 len ‖ bytes)
pub enum Measurand { CoolerAir, BodySurface, BodyCore, BodyLumped, RoomAverage, BreathingZone, Stack }
pub struct AdequacyCheck {            // §31.7's lumped-cooler adequacy test (ADR-FSIM-09; R3-S09)
    pub class: CaseClassId, pub compartment: CompartmentStateId, pub inputs: Digest32,  // intervals, by digest
    pub verdict: ThermalAdequacy, pub digest: Digest32 }   // the digest a thermal reserve cites
pub enum ThermalAdequacy {
    LumpedAdmitted { bi_upper: Ratio, basis: AdequacyBasis /* Timescale | Reference { curves: Digest32 } */ },
    CoreShellRequired { bi_upper: Ratio }, Indeterminate { missing: Vec<InputKind> } }
```

### 31.9 Invariants and guards

- **INV-CARD-1** Only packs landed at the pin are read as upstream; a twin of an unlanded ask says so.
- **INV-CARD-2** Every query is checked against the validity box first; outside it, refuse (533).
- **INV-CARD-3** No card carries a jurisdiction, a legal threshold or a spatial observation.
- **INV-WORKER-1** A gym step calls recorded surfaces, never the binary or a worker (541).
- **INV-PHYS-1** A physics output may plan (when to refrigerate, how much surge capacity) but never evidences that a
  legal clock, temperature bound or exposure limit was met; that evidence is a sensor or custody record (§15, §24;
  540), and `regulatory_compliance_claim` stays false (§S12).
- **INV-UA-1** FDC never writes to a sibling repository; contributions are patches to its coordinator.
- **INV-SURF-1** A surface is cited only by its inner semantic digest, which covers every field that changes how
  it is read; a certificate that cites a surface is stale when that digest changes (§12's FMT-CERT-1 inputs).
- **INV-CAL-1** A calibration radius is finite only when k ≤ n for its contract; otherwise it is `Unbounded` and the
  consumer sees that state, never the largest residual.
- **INV-PHYS-2** A physics output names its measurand, and a law threshold or a §22 exposure check reads only the
  measurand and location its edition binds; a lumped body output stands for core only inside ADR-FSIM-09's
  envelope.
- **G-CARD-BOX** refuses an off-box query before evaluation (533); **G-PHYS-NOT-LAW** refuses a card or surface
  cited as proof a bound was met (540) and compliance wording (537); **G-SURF-DECODE** recomputes the inner digest
  and refuses a mismatch, a non-finite value or an unsupported field (542); **G-MEASURAND** refuses an output fed to
  a rule or check for another measurand (544).

### 31.10 Refusals, verbs and what an agent sees

| FDCARE-REF- | Name | Fires when | Exit | Fix |
|---|---|---|---|---|
| 530 | CardPinMismatch | a cached pack's BLAKE3 or blob id differs from the CardPin | 6 | `xtask cards sync` |
| 531 | CardBasisUnmapped | a consumed property has no unit or basis mapping | 3 | add the mapping row |
| 532 | CardIncompleteForLaw | a model meets a card missing a required claim | 3 | the missing claims |
| 533 | OutsideValidityBox | a card or surface is queried outside its box | 3 | nearest in-box point |
| 534 | SurfaceProvenanceMismatch | producer, rev or digest is not the locked one | 6 | re-run at the pin |
| 535 | UpstreamCardNotLanded | an upstream pack absent at the pin is named | 6 | the labelled twin id |
| 536 | RestrictedCardExported | a restricted-tree card would leave the host | 7 | keep it local |
| 537 | CertificationWording | output phrased as permit, OSHA or EPA compliance | 3 | the no-claim text |
| 538 | WorkerUnavailable | pinned binary or worker absent, or fails `--locked` | 5 | the recorded surface |
| 539 | CardRowMalformed | a TSV row fails grammar, unit or dimension parsing | 8 | pack, line and field |
| 540 | PhysicsAsLegalEvidence | a card or surface cited as proof a bound was met | 7 | sensor or custody record |
| 541 | GymCallsWorker | an episode invokes the binary or a worker | 8 | the recorded surface |
| 542 | SurfaceEncodingInvalid | inner digest mismatch, non-finite value or unsupported field | 8 | re-emit at v2 |
| 543 | CalibrationUnbounded | a bounded interval is asked of an `Unbounded` calibration | 4 | ≥ k residuals |
| 544 | MeasurandMismatch | an output feeds another measurand's rule, or lies outside adequacy | 3 | bound measurand |

Exits follow the family rule of §11.4: one exit per declared sub-family, here App. I.4's groups for 530–541 and,
for the codes added here, these sub-families: surface encoding (542) → exit 8; calibration insufficient (543) →
exit 4; measurand mismatch (544) → exit 3.

Verbs: `fdcare card show <pack> --property <p>` (M1; value, unit, validity, uncertainty, class, source, twin),
`fdcare card explain <pack> --model <m>` (M1; claims needed, present, and the completing asks), `fdcare card
verify --pin <rev>` (M1; GATE-CARD-01), `fdcare surface show|query <study> --at k=v,…` (M2; header and value, or
533 with the nearest point), `fdcare ask list --repo frankensim` (M0) and `fdcare card contribute --prepare <pack>`
(M1). An agent sees validity boxes and classes before values. A builder agent may prepare a pack; no agent pushes
to FrankenSim, edits the pinned cache or raises a card's class.

### 31.11 Gates, decide records, graduation, bets and kills

| Gate | Check | Pass criterion | When |
|---|---|---|---|
| GATE-CARD-01 | offline digests vs CardPin; grammar, units, boxes | 0 errors; 4 °C passes; 900 °C refuses | M1 |
| GATE-PHYS-01 | closed forms; outage past 288.15 K | rel. error ≤ 10⁻⁹; fuel non-increasing in n; truncated | M1 |
| GATE-SURF-01 | every surface's provenance; identity mutation suite | 7 of 7 fields; 533 off-box; as below | M2 |
| GATE-CONFORMAL-01 | calibration contracts and radii | n = 6 at 95% is `Unbounded` (543); n ≥ 19 finite | M2 |
| GATE-PHYS-02 | adequacy envelope, measurands, two-node core/shell | as below | M1 |
| GATE-WORKER-01 | only if the worker ADR passes: two runs at the pin | identical digests; golden reader equal | M2+ |
| GATE-FSIM-RECONV | quarterly; conditions (i)–(iii) below | all three | graduation |

GATE-PHYS-01 closed forms (inputs ASSUMED, test values only): T(t) = T_a + (T_0 − T_a)·e^(−t/τ) with τ = m·c_p/UA
(80 kg, 3,500 J/(kg·K), 10 W/K → τ = 28,000 s = 7.78 h); cooler warm-up t_b = τ_c·ln((T_amb − T_set)/(T_amb −
T_b)) (25 °C, 2 °C, 4.4 °C, τ_c = 10 h → 1.10 h); fuel per case under both E283 curves, 12 + 8/n and 12 + 13/n
therms (§31.4), each non-increasing in n. The wear-cost identity is §21's.

GATE-SURF-01's mutation suite holds `values` fixed and changes one coordinate, a unit, a unit basis, an axis name,
the axis order, the shape, the interpolation rule, the extrapolation rule, a mask bit, the output measurand and one
calibration-contract field: every change moves the inner digest; a non-finite value, −0 written raw or an unknown
field refuses 542; a round trip preserves the canonical bytes; and the outer CAS digest still detects a flipped
byte. GATE-CONFORMAL-01 also checks that the reported coverage kind and reference match the contract and that no
surface reports a finite radius from fewer than k residuals. GATE-PHYS-02 (inputs ASSUMED): the adequacy test of §31.7
returns `CoreShellRequired` for the 80 kg case (Bi ≈ 0.44), `LumpedAdmitted` for a planted class whose upper Bi is
below 0.1, and no admission for a planted class whose interval straddles 0.1; a thermal reserve read from a lumped
output without `LumpedAdmitted` refuses 544; the two-node model gives different core times
to the bound for the two starts with one 7.6 °C mean; a core query against an air-only bound refuses 544;
door-failure and pull-down trajectories near the card box keep their Indeterminate tails; and validation reports
time-to-bound error, not kWh or mean temperature. GATE-CONFORMAL-01 disables every finite calibration radius until it
passes (surfaces report `Unbounded`); GATE-PHYS-02 disables WS-COOLER-DC core-temperature outputs until it passes.

**GATE-DEMO-06 (M2, end-to-end acceptance; disables surface-backed decision cards until it passes: same values,
changed physics axis; R3-S02, R3-M23).** A WS-COOLER-DC surface S (axes ambient K, body mass kg, door-open s) backs
a generator-sizing card whose FMT-CERT-1 certificate C cites S's inner digest. S′ keeps every value of S and
changes only the body-mass axis (its coordinates rescaled to pounds and relabelled). Pass iff digest(S′) ≠
digest(S); C is reported stale for any decision reading S′ and the card recomputes or shows Indeterminate; a file
presenting S′'s fields under S's digest refuses 542; and replay of the card under S reproduces C bit for bit.

- **GATE-FSIM-RECONV.** (i) FrankenSim's committed lock holds the same registry asupersync package and checksum as
  FDC; (ii) its toolchain is the suite's; (iii) every capability FDC would call is ≥ L3 with a current receipt.
  ADJ records 1 of 3 met from the working-tree lock (one id, 0.7.0); the committed lock holds 0.6.2 by path at
  `09fa00f3ff` and at every later commit read (HEAD `d8ed294ae0` at 2026-11-28T19:28 −0500), so under P-8
  condition (i) is unmet until UA-FSIM-26. After RECONV, an optional
  `fdcare-simbridge` may join main by ADR (P-7) with no persisted FrankenSim type (P-4); earliest review M4.
- **DECIDE-FSIM-01 (M2; never an exit gate, ADJ-7).** Does WS-COOLER-DC or WS-PREHEAT flip ≥ 1 planted FS-1
  decision (generator and surge sizing; hot-loading schedule) against a handbook-range card (E283)? Baselines
  include two-shift staffing and trade overflow at $350 (ADJ P8). A "no" triggers KILL-FSIM-2.
- **DECIDE-FSIM-02 (after RECONV and Component v1; absorbs GATE-FSIM-GRAD).** Graduate to a FrankenSim-hosted
  deathcare program only on decision sensitivity: a study flips ≥ 1 planted FS-1 decision (DECIDE-FSIM-01's flip
  test), narrows a critical bound a decision reads, or binds a safety, legal, feasibility or common-mode resilience
  constraint in ≥ 1 planted case (§21's GATE-ASSET-02); otherwise stay on cards plus downstream models.
  Physics-sensitive cost and its share of FS-1 total cluster operating cost (baseline 0.37–0.63%) are reported as
  context only and never gate either way, because a cheap component such as generator fuel can control a site's
  feasibility (ADJ-11's graduation-only rule, unchanged in meaning; R3-S09; suite C).
- **BET-FSIM-1** FrankenSim lands ≥ 1 of UA-FSIM-01, -06, -09 within 12 weeks of submission. **KILL-FSIM-1** It
  fails. Fallback: twins become permanent; asks stay open; nothing FDC ships waits.
- **KILL-FSIM-2** DECIDE-FSIM-01 finds no flip for a study. Fallback: retire the study; keep its cards.
- **KILL-FSIM-3** An admitted worker fails GATE-WORKER-01 at two consecutive pins. Fallback: downstream handbook
  fits, Estimated.

### 31.12 OPEN and what it does not claim

| OPEN | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-FSIM-1 | Do human reference body-composition cards go upstream? | owner | M1 | downstream twin only |
| OPEN-FSIM-2 | IT'IS, NIST SRD 69 and ICRP licences vs `permitted` | lead | M1 | not submitted; restricted |
| OPEN-FSIM-3 | Are UA-FSIM-25a/25b accepted; can the worker be built? | FrankenSim owner | M2 | FDC conformal fits |
| OPEN-FSIM-4 | One `soil-v1` corpus shared with forestry and mining? | lead + siblings | M3 | FDC-local soil cards |
| OPEN-FSIM-5 | Restricted-corpus mechanics before UA-FSIM-21 | lead | M3 | private tree, never exported |
| OPEN-FSIM-6 | Would FrankenSim host a `deathcare-v1` corpus (C038)? | FrankenSim owner | M4 | `fdcare-` downstream |
| OPEN-FSIM-7 | Which measured body-cooling curves bound core error (UA-FSIM-18)? | lead | M2 | core Indeterminate |

No surface is a validated prediction; none certifies a permit, OSHA exposure, cooler compliance or a custody
clock. The plan assumes no pack is accepted and claims no physics for combustion of remains, emissions formation,
dispersion, groundwater or vehicles. Conformal coverage against a simulator is a claim about that simulator, and a
room-average concentration is never a breathing-zone exposure.

### 31.13 Coupled site resilience and evidence-priced fidelity (T-D, physics side)

**DESIGN (R3 suite C; R3-S09).** §21's `SiteResilienceEnvelope` (ADR-ASSET-04) couples cooler thermal reserve,
generator fuel, prep-room ventilation, staff, transport and equipment recovery on one outage path; this section
supplies its physical components. Each component starts at the cheapest rung that bounds it: a reference class,
then a card, a surface (FMT-SURF-1 v2) and only then an admitted FrankenSim closure through the airlock. A rung
rises only when the current bound flips the chosen action, the component is common-mode, or it guards an
irreversible custody or safety outcome; its cost share never decides it. FrankenSim supplies admitted physical
closures, FDC the operational state and FA the certified economic effects. The decision certificate lists which
physical bounds changed the chosen action and which inputs, moved by how much, would reverse it (§23.4's flip
margins), so a fidelity investment is priced by the decision it can change.

**Model discrepancy (suite E, physics side).** Each Shadow observation of a physics output writes one
`PhysicsDiscrepancy { output: Digest32, measurand: Measurand, forecast: Interval, observed: SensorRef, context:
ContextDigest, regime: RegimeId, missing: Vec<ChannelId> }` into §26's discrepancy observatory: context holds door
cycles, load, ambient, sensor health and missing channels. Records are observational and never causal; a regime
whose observed outcomes leave the forecast intervals beyond the contract's coverage raises a domain-shift alert and
returns that regime's outputs to ModelledUncalibrated until recalibrated. A prospective experiment needs a
registered estimand (§26). Cooling, equipment recovery and ventilation are the first families.

## 33. The franken_accounting bridge and upstream asks

### 33.1 What it owns and decisions served

§25 owns the accounting: the compiler from events to FA-format monthly intents, the 11 policy objects, SimFold,
statements, tax and the KAT-DC suite. This section owns everything between those intents and FA: the FA pin, the
book and entity plan as FA sees it, the outbox and slot automaton in `fdcare-bridge::fa`, the idempotency key,
exit translation, FA admission and the register of upstream asks (§33.11). FA is the sole book of record for
Shadow and Real from M3 (spine §S7 item 9): from M3, ADJ-4's staff-controlled Shadow FA posting runs under §25 and
this section; Real stays closed (INV-P3) and Shadow needs a tenant. Public data is
§32's.

- **Base facts (FACT; FA pin `a9b50b3e`, HEAD at 2026-11-28 13:24 −0500, E070; HEAD was `1a8b673b` by 18:40 the
  same day).** FA's self-status is RED, verified at an older
  commit, with performance (V34) and operability (V38) UNPROVEN (E071; E090); it links asupersync 0.5.0 by git
  `78b64636` (E073). A book declares ≤ 256 legal entities at genesis with no add-after-genesis path (E078; C010
  VERIFIED) and has "one functional currency per book" (ADJ P1; `verbs.toml:884`); balance holds per (unit,
  legal_entity) (E077). CLI external rows take only `source_digest, account, side, amount, entity, party` (E082).
  Canon has no min, max or comparison, and EACH and HOUR cannot be lot quantities (E087; E084; C010).
  Consolidation is single-book over `OWNS` edges (E088; C011 PARTIALLY_SUPPORTED). Exits are 0 and 2–8, 4 meaning
  "environment", never 1 and no 9 (E075); the envelope is `{v, event, book, coordinate, data, certificate,
  authority, warnings, next_actions}` (E076). Keys are ≤ 64 B (`limits.toml:34`), a second `fad` on a book is
  refused with exit 6 (E074), and the scale TARGET is p99 ≤ 2 s per post at 10⁵ entries against mining's 10 s
  kill trigger (E091; E033).
- **Bridge-relevant facts (FACT, `franken_accounting@a9b50b3e`).** Exit 6 covers "witness-validation abort after
  the configured retries, idempotency conflict, plan invalidated" (`registries/exit_codes.toml`, code 6); `commit`
  attaches the same intent planned again at the current head (`fresh_plan`, with `changed`) and "it is never
  committed for you" (`registries/verbs.toml:411`). The catalog names FA-REF-032 IDEMPOTENCY_CONFLICT, FA-REF-033
  EQUIVALENCE_UNVERIFIABLE and FA-REF-034 PLAN_INVALIDATED (`registries/refusal_catalog.toml:267-288`). An entry's
  id is `entry_vid(book, principal_scope, idempotency_key)` (`crates/fa-model/src/ids.rs:156-158`). 61 verbs are
  `writes = true`, among them `approve`, `capability`, `principal`, `period`, `close`, `payment`, `settle`,
  `allocate`, `entity` and `book`, and `erase` is an alias of `document erase` (`verbs.toml:1129-1130`). A document
  an agent uploads is `self_sourced`, and reviewer attestation before promotion is "not yet enforced"
  (`verbs.toml:1491`).
- **Correction routes (FACT, `franken_accounting@a9b50b3e`, read 2026-11-29 with `git show`).** `replace` commits
  "its exact Reversal and the corrected Replacement … as one pair, both or neither"; the replacement's key defaults
  to `replace:<vid>` and `--key` applies to the reversal; "A Closed correction still requires post_closed and an
  independent Replacement approval; a Locked period remains refused"; agent reviews "cannot publish trunk entries"
  (`verbs.toml:389-399`). `commit` admits "atomic Replace" plans (`:402-412`). `reverse` defaults its key to
  `reverse:<target vid>`, never chooses an open period automatically, and "Repeating the same request returns the
  original outcome" (`:426-436`); a Replacement posted alone is FA-REF-160 REPLACEMENT_UNPAIRED
  (`refusal_catalog.toml:408-409`). `post --prior-period-error <period>` posts an Adjusting entry "that corrects an
  immaterial prior-period error in the current period", and a material restatement runs as a `case` with
  independent approvals (`verbs.toml:254-277`). `intent_outcome_vid(book, principal_scope, key)` is "a common
  successful-intent namespace for ordinary posts, target-derived corrections/resolutions, and atomic batches"
  (`crates/fa-model/src/ids.rs:171`); no read verb at the pin returns an IntentOutcome by key (UA-FA-22).

### 33.2 Verdicts on method

| Candidate | Verdict | Role here | Anchors |
|---|---|---|---|
| FA the only book of record, by subprocess | SURVIVE amended | Shadow/Real from M3; not in Sim | H-B1-H; ADJ-4 |
| FDC builds its own GL | KILL | — | H-B1-I; E033 |
| One 216-entity USD+CAD master-trust book | KILL | — (currency rule) | X2 §3.3; ADJ-4 |
| Trusts as `fund` values in reporting entities (IW-10) | DOWNGRADE | configuration C2, a test only | ADJ-4; X5 §5.1 |
| A separate `fdc-fa-bridge` crate | DOWNGRADE | module of `fdcare-bridge` | X5 §5.6; ADJ-13 |

### 33.3 Decisions

- **ADR-FA-01 — FA only by subprocess, CLI first.** The bridge calls `fa … --json`; `fad` enters only by ADR after
  bridge case (11) passes (OPEN-FA-1). FA's 0.5.0 runtime stays out of every FDC graph, and one writer per call
  keeps reconciliation simple. *Rejected:* linking FA crates; `fad` before its lease semantics are tested.
- **ADR-FA-02 — One pinned FA build, moved only by a drift record.** FD-FA-00 holds the revision and the digests of
  `fa` (built from `git archive`), `exit_codes.toml`, `robot_schema/1.jsonl` and the bridge's verb allowlist
  (ADR-FA-08), and its `ClosureReceipt` (FMT-CLOSURE-1); every call checks the first four (514), admission all
  five.
  Re-pin only with GATE-FA-DC-01 green at the new pin and no slot `OutcomeUnknown`.
- **ADR-FA-03 — Keys (FMT-FAKEY-1) start `fdcare1:`; the grammar is drafted at M2 entry and frozen before the first
  M3 post (spine §S1; §25's ADR-ACCT-03).** FA never erases (E090), so the first retained post fixes the format (X5
  §5.6); M2 lab books are synthetic and discarded if the draft changes. The longest key is 61 B, under FA's 64 B,
  with the reversal suffix `r` reserved for an atomic pair (§33.4). *Rejected:* R4's `fdc1:` (ADJ-14); an
  automatic generation advance on any FA conflict.
- **ADR-FA-04 — FA entities follow the actual legal instrument; per-cemetery obligations are always tracked in
  FDC; one functional currency per book; each book declares its reporting basis.** FS-3's synthetic default is 4 US
  regional books and 1 CAD book (ADJ-4), proved book by book by GATE-FA-TOPO-01's packing witness; if no 4-book
  packing meets the per-book limits, the pre-named fallback is the minimal whole-jurisdiction n (5 expected), adopted
  by ADR. US books are US-GAAP; the synthetic CAD book defaults to IFRS, as Park Lawn reports (R4 §3.3), with ASPE a
  configuration adopted by `PolicyAdopted` (§25). A pooled care instrument is admitted only where a Verified edition
  permits it; until OPEN-TRUST-1 closes (M0 week 2) the default is one care instrument per cemetery (§20).
  *Rejected:* B1's 216-entity book; trusts as `fund` values by default (IW-10); a book count fixed by ⌈695/192⌉.
- **ADR-FA-05 — Grain is one summary per (book, entity, family, month); contract, case and payment detail never
  reach FA.** Discrete entries (acquisitions, construction completions, policy changes) are the exception.
  *Rejected:* per-contract posting (503); FA as the contract subledger.
- **ADR-FA-06 — A summary reaches FA only with its evidence triple and a `Reviewed` slot; nothing is written to FA
  before review.** The triple is a Workpaper, a non-self-sourced document (trustee, bank, insurer or completion
  certificate) and an independent human review (R4 §4.5): the reserved act `PostingApproved` (§27; ADJ-2), bound
  to the (intent, Workpaper, evidence-manifest) digests. Its holder is a role, never an agent and not a licensee:
  the authorized controller for operating-entity books and the trustee or its documented delegate for trust and
  care-fund entity books (§27.7); in a regional book holding both, the manifest's `holder_class` picks the holder,
  and members of different classes never share a manifest. One act covers each `PostingManifest` (FMT-POSTMAN-1):
  the digest list and Merkle root of N summaries for one (book, month, family group, holder class). Exceptions
  are reviewed one by one (an R1–R5 residual, a discrete event, generation > 0, an entity's first month, an amount
  above the materiality line adopted by `PolicyAdopted`), and a random sample of the rest, drawn from a seed
  sealed before the manifest freezes at a rate adopted the same way, is reviewed in full. FS-3's ≈ 3,467
  summaries a month (§33.4) thus need one act per manifest plus its exceptions, not one per summary. No agent
  moves a slot past `Prepared`. Raw third-party documents stay in FDC's CAS; after `Reviewed` the bridge imports
  only a PII-free evidence manifest (FMT-EVIDMAN-1; INV-FA-6), because FA never erases (E090 V18) and its
  self-sourced attestation is not yet enforced (§33.1). FA's own SoD evidence stays HYPOTHESIS-grade until
  UA-FA-05. *Rejected:* one act per summary inside a month-end window; documents in FA before review.
- **ADR-FA-07 — FA exits are translated at the bridge; an unknown outcome is reconciled by key (§33.5).** FA has no
  9 and its 4 means "environment" (E075); FDC's 9 means outcome unknown, never retried blindly (§S10). Exit 6 is
  split by FA's refusal id, and only a reviewed `CorrectionIntent` advances a generation (§25's ADR-ACCT-04).
- **ADR-FA-08 — The bridge can express only allowlisted FA commands.** `registries/fa_verbs.toml` (FMT-FAVERBS-1)
  lists each (verb, subcommand, flags) row the bridge may run and is digested into `FaPin`; `FaCommand` has one
  constructor per row and no raw argv (§33.6). Reads: `tb`, `statement`, `replay`, `certificate`, `entry show`,
  `explain`, `verify`, `doctor`. Writes: `document add` of an evidence manifest, `post --dry-run --plan-out`, `post
  --prior-period-error --dry-run --plan-out` (a `CurrentPeriodPriorError` correction, M2) and `commit --plan`, from
  `Reviewed` slots only; `replace` has no row until OPEN-ACCT-7 admits it, and `case` is a human route. Book-shaping
  and authority verbs (`book`, `entity`, `period`, `close`, `approve`, `capability`, `principal`, `payment`,
  `settle`, `allocate`, `document erase`) are run by a named human principal from a HumanAct-adopted BookPlan, never
  through the bridge. Rows are per subcommand, not FA's `writes` bit, which FA also sets on `tb`, `statement` and
  `explain` because they retain a certification. *Rejected:* relying on FA's SoD to stop an agent-prepared `fa
  approve` (HYPOTHESIS-grade until UA-FA-05).
- **ADR-FA-09 — A correction reaches FA only through its `CorrectionIntent`, and is reconciled by the identities of
  its route (§25's ADR-ACCT-04; R3-S10, requirement E).** `Delta` posts under the successor key (generation + 1)
  and reconciles by its `entry_vid`; `ZeroDelta` sends nothing; `ReversalReplacement`, once admitted, sends one
  sealed Replace plan whose reversal carries `g<n>r` and whose replacement carries `g<n>`, and reconciles by both
  members' `entry_vid`s. The predecessor's slot becomes `Superseded` only when the `CorrectionOutcome` is written. A
  `PriorPeriodCase`, or any correction FA requires `post_closed` for, is Held as `HumanRoute` for the named human
  who runs it in FA; the human records the principal scope used and the bridge reconciles by key under it. FA's
  agent-review restriction on trunk publication is why the bridge never runs those routes. *Rejected:* posting the
  revised summary alone under a new key; `replace` before its bridge case (21) passes at the pin.

### 33.4 Book and entity plan as FA sees it

| World | Books | Entities (DERIVATION) | Rule |
|---|---|---|---|
| FS-1 | 1 USD | ≤ 16: 1–3 OC, PNF, CMS, PRE, 2–4 PC (B6 §6.10) | one book |
| FS-2 | 1 USD; `BK-NP-<cem>` per nonprofit affiliate | 3–5 (X-B1-15) | `fund` only in nonprofit books |
| FS-3 default | 4 US regional USD + 1 CAD | US 84 OC + 46 PNF + 38 CMS + 489 PC + 1–38 PRE = 658–695 | witness |
| FS-3 CAD | 1 CAD | ≤ 41 (8 provinces, 17 cemeteries; B6 §6.10) | Canada alone; IFRS default |
| FS-3 C2 (test) | default's books; master trusts + `fund` + C4 | 84 + 46 + 38 + 38 + 1–38 = 207–244 | invariance |

- **Codes** (FA allows ≤ 32 B; these use ≤ 9 B): `OC-<ST>-FUN`, `OC-<ST>-CEM`, `TR-<ST>-PNF`, `TR-<ST>-CMS`,
  `TR-<ST>-PRE`, `PC-<ST>-<nnn>`, spares `SP-<nnnn>`. Jurisdictions are never split across books; each book uses
  ≤ 192 codes and declares ≥ 64 spares at genesis. Carriage-style trusts under 50% are not entities (E274).
- **Packing (DERIVATION).** ⌈695/192⌉ = 4 is a lower bound only: aggregate headroom is 4 × 192 − [695, 658] =
  [73, 110] codes, and whole jurisdictions must pack book by book (TX ≈ 70 is the largest state, X5 §5.1).
  GATE-FA-TOPO-01 prints the witness per book (used ≤ 192, spares ≥ 64) and OPEN-TRUST-8 (§20) closes on it, with
  ADJ-4's regional split as default; if no 4-book packing passes, the pre-named fallback is the minimal
  whole-jurisdiction n (5 expected), adopted by ADR (ADR-FA-04). C2 in one book would leave 256 − 244 = 12 to 49
  spares and fire 504, so C2 keeps the default's books (≈ 52–61 codes a book) and differs only in trust form.
- **Spares.** `fa entity add`, run by a named human from the adopted BookPlan (ADR-FA-08), gives a genesis-declared
  code its life span later (`verbs.toml:876-886`); FA appears not to refuse legs dated outside it, so FDC refuses
  first (G-FA-SPAN, 505) until UA-FA-21 (OPEN-FA-2).
- **Company totals** are §25's pack consolidation over certified per-book trial balances, labelled
  `pack-consolidated`. When UA-FA-02 or UA-FA-10 lands, new entities apply prospectively; books merge only by ADR.
- **Volume (DERIVATION).** ≈ 41.6k posts a year over the 4 US books (X5 §5.1), ≈ 3,467 a month, is ≈ 867
  summaries per book-month: 0.48 h at 2 s and 2.4 h at 10 s, both inside a 24 h window from evidence-complete
  (§33.10). Under mining's linear-latency HYPOTHESIS (+1.07 ms per prior entry, R4 §4.5) a 10⁵-entry book takes
  ≈ 107 s a post, so 867 posts take ≈ 25.8 h and miss the window; at ≈ 10.4k entries per book-year that point is
  ≈ 9.6 years out unless UA-FA-04 lands.
- **Key grammar (FMT-FAKEY-1; ABNF in the FMT).** `fdcare1:` book `:` slot `:` entity `:` family `:` `YYYY-MM`
  `:` gen. Book is `BK-` plus ≤ 9 of `[A-Z0-9-]` (≤ 12 B): `BK-<CCY>-<REG>` for regional books (`BK-USD-SE`,
  `BK-CAD-ON`) and `BK-NP-<cem>` for FS-2 affiliates. Slot is `m` (the monthly summary) or `e` plus a base32
  occurrence index of ≤ 5 characters registered in the outbox (≤ 6 B; §25's discrete events). Gen is `g0`…`g99`
  with an optional `r` that only an atomic pair's reversal member carries (≤ 4 B); generation 100 is refused (507
  GenerationLimit). **Length (DERIVATION, `python3 -I`):** `fdcare1:` (8 B, with its colon) + book ≤ 12 + slot ≤ 6
  + entity ≤ 9 + family ≤ 10 + `YYYY-MM` 7 + gen ≤ 4 + 5 separators = 61 B, under FA's 64 B, proved over the
  grammar by `xtask fakey max-len`. `fdcare1:BK-USD-SE:m:TR-FL-PNF:tr-earn:2027-03:g0` is 48 B and its pair
  reversal at `g1r` is 49 B.

### 33.5 The bridge: outbox, slots and exit translation

`fdcare-bridge::fa` is a sans-I/O state machine that emits `FaCommand` values, and nothing else is expressible
(ADR-FA-08); `BridgeRegion` runs `fa` with argv and stdin JSON, stores stdout NDJSON and the exit code in CAS, and
appends each transition to the FA outbox cell (FMT-FAOUTBOX-1, hash-chained in `fdcare-ledger`). Slots follow
mining's automaton (R4 §4.5) with review first: `Planned` (§25's compiler emits an intent; key and principal
scope assigned) → `Prepared` (Workpaper and third-party document assembled in FDC's CAS; an agent may prepare;
else held, 502) → `Reviewed` (`PostingApproved` on the (intent, Workpaper, evidence-manifest) digests, alone or
through a PostingManifest; the book's holder, ADR-FA-06) → `Imported` (the bridge's service principal runs `fa
document add` with the evidence manifest only, FMT-EVIDMAN-1: digests, institution codes, period, no free-text
field; G-FA-PII scans it first, 213) → `PlannedAtFa` (`post --dry-run --plan-out` accepted) → `Committed`
(`commit --plan` returns entry refs and a certificate). Side states: `Refused` (501, 508) returns to `Planned` at
the same generation once the compiler, contract or approval is fixed, and is reviewed again if its intent changed;
`Held` (507) waits for the book's holder and never advances a generation by itself; a generation advance is minted
only by §25's reviewed `CorrectionIntent` (ADR-ACCT-04), and the predecessor becomes `Superseded` only when its
`CorrectionOutcome` is written after the correction is known Committed; `OutcomeUnknown` (506) waits for
reconciliation; `Drift` (514) freezes the bridge.

| FA exit (E075) | FA meaning | FDC refusal | FDC exit | Slot |
|---|---|---|---|---|
| 0 | success | — | 0 | next state |
| 2, 3, 8 | usage; accounting-law refusal; verification | 501 FaRefusalRelayed | 8 | Refused (FDC defect) |
| 4, 5 | environment; foundation | 509 FaUnavailable | 5 | unchanged |
| 6, FA-REF-034 | plan invalidated; `fresh_plan` attached | — (internal) | — | re-dry-run, same key and gen |
| 6, FA-REF-032 or -033 | the key holds other content | 507 FaKeyConflict (KeyReused) | 6 | Held; nothing posted |
| 6, any other id | witness abort, lease or other conflict | 507 FaKeyConflict (Unmapped) | 6 | Held; id recorded |
| 7 | safety: period law, SoD, capability | 508 FaAuthorityRefusal | 7 | Refused; needs approval |
| killed, or timeout after send | — | 506 FaOutcomeUnknown | 9 | OutcomeUnknown |
| any code outside FA's table | — | 514 AirlockDigestMismatch | 8 | Drift; bridge frozen |

After FA-REF-034 the bridge re-runs the dry run for the same intent, key and generation and reads FA's `changed`
list: if it names head coordinates only, the review still binds (it covers intent, Workpaper and evidence, none of
which moved) and the slot re-enters `PlannedAtFa`; otherwise the slot is Held (507, PlanChanged) for the
book's holder to review the new certificate, as FA's fix asks. FA's `exit` and `refusal_id` travel verbatim in the
FDC envelope's `data.fa`. **Reconciliation.** An `OutcomeUnknown` slot is resolved under its recorded principal
by `fa entry show <vid-hex>` (`writes = false`, `verbs.toml:997-1005`) with vid = `entry_vid(book,
principal_scope, key)` (`ids.rs:156-158`), the derivation checked at the pin by bridge case (9). Found with the
intent's digests → `Committed`; absent → a re-send of the byte-identical intent under the same key and principal,
which FA answers `already_recorded` if it landed meanwhile; found with other content → Held (507, KeyReused).
Because the vid binds the principal, a re-send under another principal would post a second entry, so
G-FA-PRINCIPAL refuses it. A regenerated intent is a new generation, never a re-send. The bridge posts as one
service principal and never uses FA's keyless `--as`. **Corrections** (ADR-FA-09) reconcile the same way, by
route: a `Delta` by the successor key's `entry_vid` (found with the intent's digests → `Committed` and its
`CorrectionOutcome`; absent → byte-identical re-send; other content → Held, KeyReused); a `ReversalReplacement` by
both members' `entry_vid`s (both → `Committed`; neither → re-send of the same sealed plan, re-planned on FA-REF-034
as above; exactly one → `Drift`, 514, because FA commits the pair atomically and one alone is a contract breach). An
identical retry of a correction therefore finds its one outcome and never makes a second. Once UA-FA-22 lands, the
intent outcome is read directly by `intent_outcome_vid`.

### 33.6 Types

```rust
pub struct FaPin { pub rev: GitRev /* full 40-char id, P-9 */, pub fa_bin: Digest32, pub exit_table: Digest32,
                   pub robot_schema: Digest32, pub verb_allowlist: Digest32,  // registries/fa_verbs.toml
                   pub closure: Digest32 }          // ClosureReceipt (FMT-CLOSURE-1, §29.5)
pub struct FaKey(String);  // FMT-FAKEY-1; built only by FaKey::new(book, slot, entity, family, month, gen)
pub struct Gen(u8);        // 0..=99; FaKey::new refuses 100 (507 GenerationLimit)
pub enum FaCommand {       // one constructor per fa_verbs.toml row; no raw argv (ADR-FA-08, INV-FA-7)
    Read(FaReadVerb),      // tb, statement, replay, certificate, entry show, explain, verify, doctor
    DocumentManifest { slot: FaKey },                     // `document add` of FMT-EVIDMAN-1; Reviewed only
    DryRun { slot: FaKey }, Commit { slot: FaKey, plan: Digest32 },  // Reviewed slots only
    DryRunPriorPeriodError { slot: FaKey, error_period: FaPeriod } } // CurrentPeriodPriorError correction
    // no Replace constructor until OPEN-ACCT-7 admits it with its own fa_verbs.toml row (ADR-FA-09)
pub enum SlotState { Planned, Prepared, Reviewed, Imported, PlannedAtFa, Committed, Refused(RefusalCode),
                     Held(HoldReason), OutcomeUnknown, Superseded { by: FaKey, outcome: Digest32 }, Drift }
pub enum HoldReason { KeyReused, PlanChanged, Unmapped(FaRefusalId), NotHead,
                      HumanRoute { principal: Option<PrincipalRef> } }  // the human's scope, once recorded
pub struct OutboxRecord {  // FMT-FAOUTBOX-1
    pub key: FaKey, pub principal_scope: PrincipalRef, pub intent: Digest32, pub workpaper: Digest32,
    pub evidence: Vec<Digest32>, pub manifest: Option<Digest32>,   // the PostingManifest root, if any
    pub review: Option<HumanActRef>, pub state: SlotState, pub fa_reply: Option<Digest32>,
    pub certificate: Option<String>, pub pin: FaPin,
    pub correction: Option<Digest32> }  // the CorrectionIntent digest (§25.4) for generation > 0
pub struct PostingManifest {   // FMT-POSTMAN-1; one PostingApproved covers it (§27)
    pub book: BookCode, pub month: YearMonth, pub group: FamilyGroup,
    pub holder_class: HolderClass, // equals every member entity's `holder_class` (App H.13); picks the holder
    pub members: Vec<(FaKey, Digest32, Digest32, Digest32)>,   // key, intent, Workpaper, evidence manifest
    pub root: Digest32, pub exceptions: Vec<FaKey>, pub sample_seed: Digest32 }  // seed sealed before freeze
pub enum HolderClass { Operating /* authorized controller */, Trust, CareFund /* trustee or documented delegate */ }
pub struct EvidenceManifest {  // FMT-EVIDMAN-1; the only document payload FA receives; no free-text field
    pub period: YearMonth, pub documents: Vec<(InstitutionCode, DocKind, Digest32)> }
pub struct BookPlan {      // FMT-BOOKPLAN-1: registries/books.toml + entities.toml, adopted by HumanAct
    pub book: BookCode, pub functional_unit: Currency, pub basis: ReportingBasis,  // UsGaap | Ifrs | Aspe
    pub jurisdictions: Vec<Jurisdiction>, pub entities: Vec<EntityPlan>, pub spares: u16 }
```

### 33.7 Invariants and guards

- **INV-FA-1** No natural person (decedent, purchaser, next of kin) is ever an FA party, and no PII document goes to
  FA, which cannot erase (INV-P10; refusal 213, §11). `party` carries institutions only (trustees, insurers).
- **INV-FA-2** A book plan has one functional currency and whole jurisdictions, or it is refused before genesis (504).
- **INV-FA-3** Per-cemetery obligations (deposits per right sold, minimum funds, E253) are tracked in FDC's trust
  subledger whatever the FA topology.
- **INV-FA-4** No FA call runs unless all five `FaPin` digests match FD-FA-00.
- **INV-FA-5** FA is never on the Sim hot path: episodes read SimFold (§25); FA books exist only for lab parity (M2)
  and Shadow (M3) worlds (ADJ-5).
- **INV-FA-6** No `fa document`, `post` or `commit` call precedes the slot's `Reviewed` act, and the FA payload of
  any document call is an FMT-EVIDMAN-1 manifest, whose schema has no free-text field (bridge case (17)).
- **INV-FA-7** The bridge emits only `FaCommand` values; a verb outside `fa_verbs.toml` at the pin has no
  constructor (`xtask check-fa-verbs`; bridge case (16)).
- **INV-FA-8** A correction is reconciled by its route's identities (ADR-FA-09); a pair found with one member
  freezes the bridge (514), and no slot is `Superseded` without a `CorrectionOutcome` whose entries FA reports.
- **G-FA-SPAN** refuses a leg dated outside its entity's `formed`/`dissolved` span before FA sees it (505).
- **G-FA-PRINCIPAL** refuses a principal rotation while any slot is `PlannedAtFa` or `OutcomeUnknown`, and a
  reconcile or re-send under a principal other than the slot's recorded `principal_scope` (508, PrincipalScope).
- **G-FA-PII** scans every evidence manifest before `fa document add` and refuses a field outside the schema or a
  value matching a person pattern (213 PiiToFa, §11).

### 33.8 Refusals, verbs and what an agent sees

| FDCARE-REF- | Name | Fires when | Exit | Fix |
|---|---|---|---|---|
| 501 | FaRefusalRelayed | FA exits 2, 3 or 8 on an FDC request | 8 | read FA's reason; fix the named input |
| 502 | SummaryHeldPrepared | the evidence triple or its review is incomplete | 4 | attach the document; review |
| 503 | PerContractPosting | a per-contract, per-case or per-payment posting | 3 | recompile reviewed summaries |
| 504 | EntityPlanOverBudget | > 192 used codes, < 64 spares, split jurisdiction, 2 currencies | 3 | repack (below) |
| 505 | EntityOutsideLifeSpan | a leg dated outside the entity's life span | 3 | correct date/entity or activation |
| 506 | FaOutcomeUnknown | `fa` died or timed out after send | 9 | `fdcare fa reconcile --key` |
| 507 | FaKeyConflict | FA exit 6 other than FA-REF-034, a changed fresh plan, gen 100 | 6 | compare; reviewed fix |
| 508 | FaAuthorityRefusal | FA exits 7, or a call under a principal not the slot's | 7 | approved Adjusting entry |
| 509 | FaUnavailable | FA exits 4 or 5, or the binary is absent | 5 | the outbox holds; retry |

This table is the one definition of 501–509; §25.6 cites it. 503 recompiles the reviewed monthly summaries; 504
repacks whole jurisdictions within the per-book limits (it also covers ADJ-4's currency and jurisdiction rules); 505
corrects the effective date or entity, or documents a valid activation (a named human's `fa entity add` from the
adopted BookPlan, never the bridge; ADR-FA-08). 507 carries a typed reason, KeyReused, PlanChanged, Unmapped (with
FA's refusal id), GenerationLimit, NotHead (a correction whose predecessor is not the Committed head, or a second
open correction) or HumanRoute (a case or closed-period correction a named human runs in FA), and its fix is to
compare the recorded entry or fresh plan with the intent and, only if needed, make a reviewed correction. 508
carries FaSide (including a period state that does not admit the bound treatment) or PrincipalScope. Exits follow
the family rule of §11.4: one exit per declared sub-family, here App. I.4's groups (3: 503–505; 4: 502; 5: 509; 6:
507; 7: 508; 8: 501; 9: 506). Pack-semantic refusals are §25's. Verbs (all M2 except the last): `fdcare fa pin show`
(FD-FA-00 row, digests, verb allowlist, admission record, open slots per state, last FA-HEAD rehearsal); `fdcare fa
book-plan check [--world FS-3]` (entities per book, spares, currency, basis, splits and packing witness, or 504
naming the rule); `fdcare fa slot list [--state <s>] [--manifest <root>]` and `fdcare fa slot show <key>` (history,
principal, evidence, manifest, FA reply); `fdcare fa submit --prepare <intent>` (slot to Prepared, or 502 naming the
missing member); `fdcare fa reconcile --key <key>` (FA's answer under the slot's principal; slot to Committed,
Planned or Held, with evidence; the only reconcile verb, to which §25's `finance` verbs link by key); `fdcare ask
list --repo franken_accounting` (M0; asks with status and interim posture). A held slot's `next_actions` name the
missing document, the hold reason and the review request (§27); an agent that tries to record a review gets
FDCARE-REF-340 ReservedActByAgent (exit 7). Agents prepare, inspect and reconcile; they never approve a posting or
manifest, adopt a book plan, create an entity, re-send an `OutcomeUnknown` call or express an FA verb outside the
allowlist (INV-FA-7).

### 33.9 The admission record at a pin

The admission record is the first airlock `BoundaryContract` (§29.12): FA writes are QueryableExternal and FA reads
Pure at a recorded coordinate (§29.7), and its closure is FD-FA-00's `ClosureReceipt`. GATE-FA-DC-01 (INT-FA-DC-001)
runs mining's FA-ACC-01…13, R4's FA-ACC-DC-01…14 and these bridge cases. (1) Every verb used returns FA's envelope
and a tabled exit, never 1. (2) One intent twice → `already_recorded`, same entry refs. (3) Same key, other members
→ exit 6 FA-REF-032 → 507 KeyReused, slot Held, nothing posted, generation unchanged. (4) External detail at 128
rows passes, at 129 is refused (E081). (5) An Original into a closed period → exit 7 → 508; an approved Adjusting
entry is accepted. (6) `fa replay` of the trial balance is byte-identical. (7) `.fab` plus `fa-verify` exits 0, and
8 after a one-byte tamper. (8) A 10⁵-entry release-build book: p99 per post recorded against the 2 s TARGET. (9)
`fa` killed between dry run and commit at 1,000 seeded points: no duplicate; each slot ends `OutcomeUnknown` and is
reconciled by `fa entry show` on its vid under the recorded principal. (10) A 257-entity genesis and an undeclared
`entity add` are refused. (11) Only if `fad` is proposed: a second `fad` → exit 6. (12) A leg before a spare's
`formed` → 505 before FA (KAT-ENT-1). (13) A USD+CAD plan → 504. (14) A publication between dry run and commit →
exit 6 FA-REF-034 → re-dry-run at the same key and generation; no second entry, and no new review when `changed`
names head coordinates only (else 507 PlanChanged). (15) A principal rotation with a slot `OutcomeUnknown` is
refused (508 PrincipalScope); after reconcile under the original principal it proceeds, and no second entry exists.
(16) A crafted `approve`, `entity add` or `period close` argv is unrepresentable (`xtask check-fa-verbs` fails).
(17) A `document add` before `Reviewed`, or a manifest with a free-text field or a person's name, is refused
(INV-FA-6; 213). (18) A `Delta` correction 100 → 80 under g1 with `fa` killed after send: reconcile finds the g1
entry or re-sends it, the book nets 80 and one `CorrectionOutcome` exists (§25's GATE-DEMO-05). (19) A correction
against a non-head slot or with another correction open → 507 NotHead, nothing sent. (20) A correction
of a Closed period's summary as an Original → exit 7 → 508; as `CurrentPeriodPriorError` → an Adjusting entry in the
open period; a Locked period → 508; a `PriorPeriodCase` → Held HumanRoute and reconciled under the human's
recorded principal. (21) Only if OPEN-ACCT-7 proposes `replace`: the bridge's principal can commit a Replace plan at
the pin; `fa` killed at 1,000 seeded points between dry run and commit leaves both members or neither every time; a
Replacement alone → FA-REF-160 → 501.

### 33.10 Gates, bets and kills

| Gate | Check | Pass criterion | When |
|---|---|---|---|
| GATE-FA-KEY-01 | FMT-FAKEY-1 over a 10-year synthetic FS-3 run (≈ 416k) | 0 collisions; ≤ 64 B | M2; M3 freeze |
| GATE-FA-TOPO-01 | FS-1, FS-2, FS-3 default, C2 plans; packing witness | 0 overflow or splits; negatives 504 | M2 |
| GATE-FA-LAB-01 | bridge cases (1)–(9), (14)–(20) on a synthetic lab book | all pass; KAT-DC-19 replay equal | M2 |
| GATE-FA-DC-01 | §33.9 in full at the pin | functional cases pass; scale measured | M3; re-pin |

GATE-FA-TOPO-01 (absorbs GATE-ACCT-PACK-01) prints the whole-jurisdiction packing witness per book (§33.4), on
which OPEN-TRUST-8 (§20) closes and which §25's GATE-ACCT-FOOT-01 cites; it also requires S bit-identical between
the default topology and C2 on identical event streams (with §25's GATE-ACCT-INVAR-01 on every book basis). Its
planted negatives are a USD+CAD book, 193 used codes, a split TX and C2 packed into one book.

**FA-HEAD rehearsal (Oracle, weekly from M2).** `xtask fa-head-rehearsal` builds FA HEAD from `git archive`, runs
GATE-FA-LAB-01's cases in a scratch book that is then discarded, and writes a drift report per verb, exit and
refusal id against the pin's `fa_verbs.toml`, exit table and robot schema (`fdcare fa pin show` prints the last
one). It never re-pins or touches a Shadow book; a re-pin still needs ADR-FA-02's drift record.

- **BET-FA-1** FA certifies a month of FS-3-scale summaries (≈ 867 per book) at the pin within 24 h of the
  batch's evidence-complete time E, the later of the last required external document's receipt and the manifest's
  `PostingApproved` act, which moves its slots to `Reviewed`. Falsifier and kill: §25's KILL-ACCT-1 (INT-FA-DC-001
  fails, the 24 h window from E is missed, or p99 > 10 s at 10⁵ entries, E033; 2 s stays a TARGET, X5 §2.11).
  Document lateness and review latency are §25's DECIDE-ACCT-01, never this kill. The bridge's side of its
  fallback: no Shadow book is opened, the signed outbox keeps Workpapers and keys, and slots resume from
  `Prepared` once a pin passes. Never fork FA.

### 33.11 The upstream-ask register

**ADR-UA-01 — Every ask carries a fail-closed local path and a needed-by milestone (`none` when the local path is
complete).** An ask without a fallback is a hidden dependency on a schedule FDC does not control. Rows live in
`registries/upstream_asks.toml` (FMT-ASK-1), drafted by agents and routed by the lead with the owner's approval;
FDC never edits a sibling (INV-UA-1). UA-FSIM rows are in §31.6; UA-FA-01…20 follow R4 §6; UA-FA-21 is B6's;
UA-FA-22 and UA-FA-23 come from the correction and closure contracts (R3-S10, R3-S01). Needed-by is a milestone
M0–M4, `real` (before any Real world; none opens through M4) or `none`; a row naming two ids (12/13, 16/17, 19/20)
is one FMT-ASK-1 row per id with the same fields.

| Ask | What | Pri | FDC until it lands | Needed |
|---|---|---|---|---|
| UA-FA-01 | CLI external rows accept every registered dimension kind | P0 | `PostEntry` + dims + Workpaper | none |
| UA-FA-02 | post-genesis entity lifecycle; cap well above 256 | P0 | regional books, ≥ 64 spares each | M4 |
| UA-FA-03 | dimension kinds `disposition`, `cohort`, `jurisdiction`, `funding` | P0 | `department` = funding | none |
| UA-FA-04 | O(1)/O(tail) posting at 10⁵–10⁶ entries (V34, V38) | P0 | monthly summaries; KILL-ACCT-1 | M3 |
| UA-FA-05 | authenticated SoD; no keyless `--as` | P0 | dual control via `fdcare-authd` | real |
| UA-FA-06 | Canon `max`/`min`/comparison and constant tables | P1 | pack computes; Canon picks accounts | none |
| UA-FA-07 | fair-value law with security-price `Rate` documents | P1 | trustee marks as ordinary entries | none |
| UA-FA-08 | balanced count unit (`SPACE`) or single-sided lots | P1 | money-only relief; Statistical counts | none |
| UA-FA-09 | VIE-aware consolidation reading `CONTROLS` | P1 | trusts as entities; edge documented | none |
| UA-FA-10 | cross-book consolidation with translation and CTA | P1 | pack consolidation citing certificates | none |
| UA-FA-11 | registry-driven book-to-book reason codes | P1 | closed enum + Workpaper sub-codes | none |
| UA-FA-12/13 | TrusteeStatement, StateFiling kinds (no PII); forms | P2 | `Confirmation`/`Other`; renderers | none |
| UA-FA-14 | principal falls only by a permitted principal-source draw (INV-TRUST-2) | P2 | control C4 | none |
| UA-FA-15 | schedule supersession, impairment | P2 | pack charges | none |
| UA-FA-16/17 | `PostBatch` with external members; CloseRun cap > 16 | P2 | per-entry posting; 16-step close | none |
| UA-FA-18 | subject-key lifecycle and ErasureCut (defensive) | P2 | PII never enters FA | none |
| UA-FA-19/20 | REA kinds FirstCall, Interment, …; flag `--gaap` | P3 | `PostEntry`; `books.toml` naming | none |
| UA-FA-21 | refuse legs outside an entity's `formed`/`dissolved` span | P2 | G-FA-SPAN, refusal 505 | none |
| UA-FA-22 | a read verb for an IntentOutcome by (book, principal scope, key) | P1 | `entry show` per member | none |
| UA-FA-23 | a fetchable tag or branch containing the pinned revision | P1 | archived closure (ADR-SUB-08) | none |

| Ask | To | What | FDC until it lands | Needed |
|---|---|---|---|---|
| UA-AS-1 | asupersync | 0.7.x release with `bafdd9972` and the `wcc1f5` drain fix | INV-CX-5, INV-CX-6 | none |
| UA-AS-2 | asupersync | feed the 12 unfed LabRuntime oracles | count fed oracles only | none |
| UA-FSQL-1 | frankensqlite | a release of HEAD's asupersync 0.7.0 move (`2fd94f0f7`, no tag) | ingest closure | M2 |
| UA-FMCP-1 | fastmcp_rust | release on asupersync 0.7.x and the suite toolchain | MCP closure | none |
| UA-FNX-1, UA-FSRCH-1, UA-FMD-1 | fnx, fsfs, fmd | 0.7.x (`<0.8`; no default `ort`; `batch`) | features off | none |
| UA-FOCR-1 | franken_ocr | ship `trocr`; say whether historical cursive is in scope | human-in-the-loop | none |
| UA-FW-1 | franken_whisper | publish 8 kHz telephony WER and DER | ASR off in Real | none |
| UA-SUITE-1 | suite owners | Cargo `license` metadata that matches the rider LICENSE | clarify by digest | M0 |
| UA-SUITE-2 | suite owners | one toolchain (07-06 and 08-25 → 2026-08-31) | a closure per toolchain | none |

Not asked: an ASC 606 engine or `Recognize` schedules, which FA's plan places outside FA (R4 §6).

### 33.12 OPEN and what it does not claim

| OPEN | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-FA-1 | Which FA revision to pin at M2; CLI only or `fad` | lead | M2 | CLI only, `a9b50b3e` until re-pinned |
| OPEN-FA-2 | FA refuses legs outside an entity's life span? (OPEN-B6-2, OPEN-ACCT-5) | FA maintainers | M2 | 505 |
| OPEN-FA-3 | SCI's real trust and entity inventory (Exhibit 21; filings) | lead | M3 | synthetic regional plan only |

Nothing here makes an accounting, tax or GAAP judgment (E072); `financial_statement_claim` and
`trust_funding_claim` stay false (§S12). No consolidated FS-3 statement is claimed from FA while its consolidation
is single-book (E088), and nothing is claimed about SCI's actual book structure.

```PART-REGISTERS
ADR-SUB-01 | six postures per dependency and closure | §29.3
ADR-SUB-02 | main: nightly-2026-08-31, one asupersync =0.7.0 in fdcare-runtime, slim + process, 1 feature set | §29.3
ADR-SUB-03 | asupersync runs in M0 on two named paths; kernels Cx-free | §29.3
ADR-SUB-04 | satellite closures: ingest (M0) and MCP (M2, behind fdcared's socket) | §29.3
ADR-SUB-05 | sibling postures: FA subprocess; FrankenSim Lift + Data + binary; franken-kernel Pattern | §29.3
ADR-SUB-06 | pin policy P-1…P-9; P-9 full ids with source-availability receipts (R3-S01) | §29.3
ADR-SUB-07 | rider: OPEN-LIC-1a build-time permission (M0 wk 1); OPEN-LIC-1b closed by ODR-07 | §29.3
ADR-SUB-08 | full 40-char pins, archived closures, admission by clean rebuild from the archive (R3-S01) | §29.3
ADR-SUB-09 | gates run via xtask on a declared runner; dsr a pinned Oracle; no hosted Actions assumed (R3-S17) | §29.3
ADR-SUB-10 | locked effect class per airlock operation; per-lane budgets and OS-enforced sandbox (R3-S12) | §29.3
ADR-SUB-11 | one storage provider for mapped columns, FMT-COLUMN-1, five-part working set (R3-S13) | §29.3
ADR-SUB-12 | trust-base inventory per closure; shipped artifact tested as shipped (R3-S15) | §29.3
ADR-SUB-13 | signed dependency-closed checkpoints restored into quarantine; per-class objectives (R3-S11) | §29.11
ADR-SUB-14 | one BoundaryContract over §32's CrossingContract; evidence bundle; suite A, T-H (R3-R11) | §29.12
ADR-SCOPE-01 | modules first, crates when earned; atlas = spine §S9 | §30.3
ADR-SCOPE-02 | milestone-locked allowlists; main ≤ 12 through M1; alarm > 8 after M1 | §30.3
ADR-SCOPE-03 | LOC reported, never a control | §30.3
ADR-SCOPE-04 | sealer and authd are binaries under their own OS users | §30.3
ADR-LIFT-01 | lifts from FrankenSim origin at the pin; fs-math five-file closure | §30.3
ADR-LIFT-02 | fs-evidence analogue; fmine-claim lift candidate (§7); seal.rs Pattern | §30.3
ADR-FSIM-01 | upstream only physical card data plus oracle tests, as UNCOMPILED patches | §31.3
ADR-FSIM-02 | data-consume seed-v1/kitchen-v1 at a pinned commit | §31.3
ADR-FSIM-03 | biological/fitted/recipe cards downstream; legal thresholds never cards | §31.3
ADR-FSIM-04 | body cooling and cooler load are a downstream model in fdcare-world::cards::physics | §31.3
ADR-FSIM-05 | retort study is preheat and hot-loading only | §31.3
ADR-FSIM-06 | surfaces ≤ Estimated, NoRegulatoryCertification; physics never legal evidence | §31.3
ADR-FSIM-07 | surface identity is the digest of every semantic input; FMT-SURF-1 v2 (R3-S02) | §31.3
ADR-FSIM-08 | CalibrationContract: conformal sets around a fitted predictor; unbounded when k > n (R3-S08) | §31.3
ADR-FSIM-09 | core temperature only inside a checked adequacy envelope; separate measurands (R3-S09) | §31.3
NOTE | §31.7's lumped-cooler adequacy test returns ThermalAdequacy; §16 and §21 cite its digest (R3-S09) | §31.7
ADR-FA-01 | FA only by subprocess, CLI first; fad by ADR | §33.3
ADR-FA-02 | one pinned FA build moved only by a drift record | §33.3
ADR-FA-03 | idempotency keys fdcare1:, drafted at M2 entry, frozen before the first M3 post | §33.3
ADR-FA-04 | entities follow the instrument; one currency and basis per book; 4 US + 1 CAD (IFRS) by witness | §33.3
ADR-FA-05 | one summary per (book, entity, family, month) | §33.3
ADR-FA-06 | evidence triple and PostingApproved (controller or trustee role by book; one per manifest) first | §33.3
ADR-FA-07 | FA exits translated at the bridge; exit 6 split by refusal id; unknowns reconciled by key | §33.3
ADR-FA-08 | the bridge expresses only allowlisted FA commands (fa_verbs.toml); no raw argv | §33.3
ADR-FA-09 | corrections reach FA only via CorrectionIntent; reconciled by the route's identities (R3-S10) | §33.3
ADR-UA-01 | every upstream ask carries a fail-closed local path and needed-by | §33.11
INV-SUB-1 | only listed formats cross a closure boundary; ingest links only S0 fdcare-core | §29.4
INV-CX-1 | only fdcare-runtime names asupersync runtime types | §29.6
INV-CX-2 | kernels take KernelCtl; no I/O, no clock, no RANDOM | §29.6
INV-CX-3 | one task per episode, replicate or batch; never per DES event | §29.6
INV-CX-4 | no franken_kernel, fs_exec or fsqlite Cx in main | §29.6
INV-CX-5 | service handles passed explicitly into owned child regions | §29.6
INV-CX-6 | no close record on drain_root_region alone; needs is_quiescent() | §29.6
INV-CX-7 | no legacy third-party macaroon caveats | §29.6
INV-CX-8 | episode identity is FDC's digest, never trace_fingerprint | §29.6
NOTE | KernelCtl is §12.4's; §29.6 restates no field, never sets determinism; snippets generated (R3-S03) | §29.6
NOTE | Airlock row added: the fdcare-ingest bin (M0) for snapshot, reconcile and assetbase builds | §29.7
NOTE | S0 modules listed; fdcare-world::{authz, effects, utter} have no back-edges; authz, effects split at M2 | §30.5
NOTE | S0 gains module rights (§32.4's types); suite and recovery types are fdcare-runtime modules; no crate | §30.5
NOTE | Root workspace is main; closures/ingest and closures/mcp are excluded workspaces; BD-002 shells both | §30.6
NOTE | K-layer ids and refs are S0 newtypes in fdcare-core::ids; AnchorRef in ClaimView; check-seals (R4-A11) | §30.5
NOTE | FD-MINE-00 stack row and lift L-05 (franken_mining claim algebra); GATE-LIFT-01 per row pin (R4-C06) | §30.7
NOTE | FD-DSR-00 admitted M1; Lift rows archived at M0 admission, re-proved by GATE-REPRO-01 at M1 (R4-C03) | §29.5
NOTE | Ask needed-by: M0–M4, real or none; one FMT-ASK-1 row per id (R4-C17) | §33.11
INV-SCOPE-1 | nothing exists outside the active allowlist | §30.6
INV-SCOPE-2 | boundary modules import only from lower layers | §30.6
INV-SCOPE-3 | lifted files never edited in place | §30.6
INV-CARD-1 | only packs landed at the pin are read as upstream | §31.9
INV-CARD-2 | validity box checked before any card or surface query | §31.9
INV-CARD-3 | no card carries a jurisdiction, legal threshold or spatial observation | §31.9
INV-WORKER-1 | gym calls recorded surfaces, never the binary or worker | §31.9
INV-PHYS-1 | physics plans but never evidences a legal requirement | §31.9
INV-SURF-1 | surfaces cited only by inner semantic digest; a changed digest stales certificates (R3-S02) | §31.9
INV-CAL-1 | a calibration radius is finite only when k ≤ n; otherwise Unbounded, never clamped (R3-S08) | §31.9
INV-PHYS-2 | outputs name their measurand; rules read only the bound measurand and location (R3-S09) | §31.9
INV-UA-1 | FDC never writes to a sibling repository | §31.9
INV-FA-1 | no natural-person party and no PII document in FA | §33.7
INV-FA-2 | a book plan has one currency and whole jurisdictions | §33.7
INV-FA-3 | per-cemetery obligations tracked in FDC regardless of FA topology | §33.7
INV-FA-4 | no FA call unless all FaPin digests match | §33.7
INV-FA-5 | FA never on the Sim hot path | §33.7
INV-FA-6 | no FA document, post or commit call before Reviewed; document payload is a no-free-text manifest | §33.7
INV-FA-7 | the bridge emits only FaCommand values; off-allowlist verbs have no constructor | §33.7
INV-FA-8 | corrections reconciled by route identities; a half pair freezes the bridge (R3-S10) | §33.7
G-ONE-RUNTIME | refuse a build or process start with ≠ 1 asupersync id or a checksum mismatch | §29.6
G-CX | refuse a stray runtime type outside fdcare-runtime | §29.6
G-AIRLOCK | refuse an airlock call on digest mismatch | §29.6
G-RIDER | refuse a rider-closure build or run whose operator class has no permission record (R4-C05) | §29.6
G-CARD-BOX | refuse an off-box card or surface query | §31.9
G-PHYS-NOT-LAW | refuse physics cited as legal evidence or compliance | §31.9
G-SURF-DECODE | recompute the inner surface digest; refuse mismatch, non-finite or unknown field (R3-S02) | §31.9
G-MEASURAND | refuse an output fed to another measurand's rule or check (R3-S09) | §31.9
G-FA-SPAN | refuse legs outside an entity's life span before FA | §33.7
G-FA-PRINCIPAL | refuse principal rotation with open slots, and calls under another principal (508) | §33.7
G-FA-PII | scan evidence manifests before fa document add (213) | §33.7
FDCARE-REF-501 | FaRefusalRelayed (exit 8); defined here, cited by §25.6 | §33.8
FDCARE-REF-502 | SummaryHeldPrepared (exit 4); defined here, cited by §25.6 | §33.8
FDCARE-REF-503 | PerContractPosting (exit 3); defined here, cited by §25.6 | §33.8
FDCARE-REF-504 | EntityPlanOverBudget (exit 3); defined here, cited by §25.6 | §33.8
FDCARE-REF-505 | EntityOutsideLifeSpan (exit 3); defined here, cited by §25.6 | §33.8
FDCARE-REF-506 | FaOutcomeUnknown (exit 9); defined here, cited by §25.6 | §33.8
FDCARE-REF-507 | FaKeyConflict (KeyReused, PlanChanged, GenerationLimit, NotHead, HumanRoute; Unmapped) exit 6 | §33.8
FDCARE-REF-508 | FaAuthorityRefusal (exit 7; FaSide, PrincipalScope) | §33.8
FDCARE-REF-509 | FaUnavailable (exit 5) | §33.8
FDCARE-REF-510 | RuntimeIdNotUnique (exit 8) | §29.8
FDCARE-REF-511 | CxOutsideRuntime (exit 8) | §29.8
FDCARE-REF-512 | BannedDependency (exit 8); includes test ≠ production feature sets | §29.8
FDCARE-REF-513 | StackLockDrift (exit 6) | §29.8
FDCARE-REF-514 | AirlockDigestMismatch (exit 8) | §29.8
FDCARE-REF-515 | AirlockUnavailable (exit 5) | §29.8
FDCARE-REF-516 | AirlockOutcomeUnknown (exit 9) | §29.8
FDCARE-REF-517 | CrossingUnlisted (exit 3) | §29.8
FDCARE-REF-518 | CloseWithoutQuiescence (exit 6) | §29.8
FDCARE-REF-519 | LegacyCaveatRefused (exit 7) | §29.8
FDCARE-REF-520 | MediaOutputAsAuthority (exit 7) | §29.8
FDCARE-REF-521 | RiderGateClosed (exit 7); declared operator class without permission record | §29.8
FDCARE-REF-522 | LaneCapabilityDenied (exit 7) (R3-S12) | §29.8
FDCARE-REF-523 | RecoveryCheckpointIncomplete (exit 8) (R3-S11) | §29.8
FDCARE-REF-524 | NotOnAllowlist (exit 8) | §30.8
FDCARE-REF-525 | LayerBackEdge (exit 8) | §30.8
FDCARE-REF-526 | ContractIncomplete (exit 8) | §30.8
FDCARE-REF-527 | LiftDrift (exit 8) | §30.8
FDCARE-REF-528 | ColumnArtifactRejected (exit 8) (R3-S13) | §29.8
FDCARE-REF-529 | ClosureNotReproducible (exit 8) (R3-S01) | §29.8
FDCARE-REF-530 | CardPinMismatch (exit 6) | §31.10
FDCARE-REF-531 | CardBasisUnmapped (exit 3) | §31.10
FDCARE-REF-532 | CardIncompleteForLaw (exit 3) | §31.10
FDCARE-REF-533 | OutsideValidityBox (exit 3) | §31.10
FDCARE-REF-534 | SurfaceProvenanceMismatch (exit 6) | §31.10
FDCARE-REF-535 | UpstreamCardNotLanded (exit 6) | §31.10
FDCARE-REF-536 | RestrictedCardExported (exit 7) | §31.10
FDCARE-REF-537 | CertificationWording (exit 3) | §31.10
FDCARE-REF-538 | WorkerUnavailable (exit 5) | §31.10
FDCARE-REF-539 | CardRowMalformed (exit 8) | §31.10
FDCARE-REF-540 | PhysicsAsLegalEvidence (exit 7) | §31.10
FDCARE-REF-541 | GymCallsWorker (exit 8) | §31.10
FDCARE-REF-542 | SurfaceEncodingInvalid (exit 8) (R3-S02) | §31.10
FDCARE-REF-543 | CalibrationUnbounded (exit 4) (R3-S08) | §31.10
FDCARE-REF-544 | MeasurandMismatch (exit 3) (R3-S09) | §31.10
GATE-SUB-01 | one asupersync id per closure, no banned edges, no stray Cx | §29.9
GATE-TOOLCHAIN-01 | M0 compile receipt on the suite nightly; S0 on stable | §29.9
GATE-AS-RUN-01 | LabRuntime harness: LedgerWriter (a1) cancel/panic, (a2) kill + faulty Store; EpisodeRegion | §29.6
GATE-AS-SEC-01 | capability, macaroon, IO-denial and inheritance assertions | §29.9
GATE-PIN-BUMP | coupled pin bump ≤ 1 agent-day, ≤ 8 crates | §29.9
GATE-AIRLOCK-01 | per effect class: rerun, re-send, durable query, no re-send; OS sandbox denial 522 (R3-S12) | §29.9
GATE-REPRO-01 | clean-host rebuild of every Airlock and Lift row from its archive (R3-S01) | §29.9
GATE-BUILD-01 | a clean builder via dsr runs the xtask gate graph; reviewable bundle; 0 publishes (R3-S17) | §29.9
GATE-SHIP-01 | crash, restart and boundary tests on the exact shipped binary and profile (R3-S15) | §29.9
GATE-STORE-01 | real-size layouts, bytes per pair, peak RSS, mutation refusals, N/N−1 readers (R3-S13) | §29.9
GATE-DR-01 | M2 restore drill: no repost, quorum, bad chunk, checkpoint below a witness, RPO/RTO (R3-S11) | §29.11
GATE-DEMO-10 | M2 restore before a committed effect; 233 below HighWaterWitness; no repost (R3-S11) | §29.11
GATE-SUITE-01 | evidence bundle reproduced; a binary swap lists exactly the affected surfaces (R3-R11) | §29.12
GATE-OCR-01 | M2: printed OCR CER per field class on a consented corpus; thresholds OPEN-SUB-2 | §29.7
GATE-ASR-01 | M2: telephone ASR WER/DER on synthetic and consented 8 kHz audio; thresholds OPEN-SUB-2 | §29.7
GATE-SCOPE-01 | allowlist check; main ≤ 12 through M1 | §30.9
GATE-LAYER-01 | 0 layer back-edges; 0 score → simfold edges | §30.9
GATE-CONTRACT-01 | nine contract headings; 0 dangling citations | §30.9
GATE-LIFT-01 | lifts equal origin blob ids and goldens | §30.9
GATE-CARD-01 | matdb Data posture offline and pinned; box refusals | §31.11
GATE-PHYS-01 | closed forms reproduced; both E283 fuel curves monotone; outage runs truncate at the box | §31.11
GATE-SURF-01 | surfaces carry 7 provenance fields; off-box refuses; identity mutation suite (R3-S02) | §31.11
GATE-CONFORMAL-01 | calibration contracts; six residuals at 95% Unbounded, finite from k ≤ n (R3-S08) | §31.11
NOTE | GATE-CAL-01 is §10.8's forecast-interval gate; §31.11's conformal-radius gate is GATE-CONFORMAL-01 | §31.11
GATE-PHYS-02 | Adequacy verdicts, two-node core/shell, measurand refusals, time-to-bound validation (R3-S09) | §31.11
GATE-DEMO-06 | M2 end-to-end: same values, changed axis → new identity, prior certificate stale (R3-S02) | §31.11
GATE-WORKER-01 | optional worker reproducible at the pin | §31.11
GATE-FSIM-RECONV | FrankenSim reconvergence conditions (quarterly) | §31.11
GATE-FA-KEY-01 | key format collision-free and ≤ 64 B; precondition of the M3 freeze | §33.10
GATE-FA-TOPO-01 | book plans valid; per-book packing witness (closes OPEN-TRUST-8); S topology-invariant | §33.10
GATE-FA-LAB-01 | bridge cases (1)–(9) and (14)–(20) on a lab book at the pin; (18)–(20) corrections (R3-S10) | §33.10
GATE-FA-DC-01 | FA admission record at a pin (INT-FA-DC-001) | §33.9
DECIDE-FSIM-01 | does a physics surface flip a planted FS-1 decision (M2) | §31.11
DECIDE-FSIM-02 | graduate on a flip, narrowed bound or binding constraint; cost is context (R3-S09) | §31.11
BET-SUB-1 | one 0.7.0 id holds through M2 at ≤ 1 agent-day per bump | §29.9
BET-SUB-2 | in-memory projections ≤ 512 MiB for the M0–M1 wedge and skeleton | §29.9
BET-FSIM-1 | a P0 card pack lands within 12 weeks of submission | §31.11
BET-FA-1 | FA certifies a month of FS-3 summaries within 24 h of evidence-complete E | §33.10
KILL-SUB-1 | second runtime needed → airlock, freeze pin, never a second id | §29.9
KILL-SUB-2 | SQL needed at M1, no fsqlite ^0.7 release → projections in the ingest closure, no crate | §29.9
KILL-FSIM-1 | no P0 pack lands → permanent twins | §31.11
KILL-FSIM-2 | no decision flip → retire the study | §31.11
KILL-FSIM-3 | worker fails twice → downstream handbook fits | §31.11
OPEN-SUB-1 | fsqlite release on ^0.7 | §29.10
OPEN-SUB-2 | fw telephony quality; GATE-OCR-01/ASR-01 thresholds (recording consent is OPEN-PRICE-2) | §29.10
OPEN-SUB-3 | handwriting OCR for registers | §29.10
OPEN-SUB-4 | owner meaning of "on asupersync" | §29.10
OPEN-SUB-5 | hosted Actions allowed; dsr's registered builders (R3-S17) | §29.10
OPEN-SUB-6 | RPO and RTO per artifact class and fault domain (R3-S11) | §29.10
OPEN-SUB-7 | key custodians and quorum (R3-S11) | §29.10
OPEN-SCOPE-1 | early split of fdcare-world | §30.9
OPEN-FSIM-1 | body-composition cards upstream | §31.12
OPEN-FSIM-2 | licences of IT'IS, NIST SRD 69, ICRP | §31.12
OPEN-FSIM-3 | surrogate asks accepted; worker buildable | §31.12
OPEN-FSIM-4 | shared soil-v1 corpus | §31.12
OPEN-FSIM-5 | restricted-corpus mechanics | §31.12
OPEN-FSIM-6 | FrankenSim-hosted deathcare-v1 corpus | §31.12
OPEN-FSIM-7 | measured body-cooling curves that bound core error (R3-S09) | §31.12
OPEN-FA-1 | FA pin and fad vs CLI | §33.12
OPEN-FA-2 | FA life-span enforcement (absorbs OPEN-ACCT-5) | §33.12
OPEN-FA-3 | SCI real entity inventory | §33.12
FMT-STACK-1 | franken-stack.lock rows | §29.5
FMT-LIFT-1 | registries/lifts.toml | §30.7
FMT-ALLOW-1 | registries/allowlist.toml | §30.6
FMT-CARDPIN-1 | matdb card pin manifest | §31.8
FMT-SURF-1 | reduced surface artifact; v2 hashes every semantic field, digest excluded (R3-S02) | §31.8
FMT-CLOSURE-1 | ClosureReceipt: source tree, dependency closure, command/env and output digests (R3-S01) | §29.5
FMT-COLUMN-1 | immutable column file: FDCL, schema digest, aligned LE arrays, chunk digests (R3-S13) | §29.5
FMT-TRUSTBASE-1 | registries/trust_base.toml native and unsafe capsules per closure (R3-S15) | §29.3
FMT-RECOVERY-1 | signed dependency-closed RecoveryCheckpoint (R3-S11) | §29.11
FMT-EVIDBUNDLE-1 | evidence bundle: claims, script runs, sources, schemas (R3-R11) | §29.12
FMT-FAKEY-1 | FA idempotency key fdcare1:…; m/e slots, g0–g99, r for a pair's reversal, ≤ 61 B (R3-S10) | §33.4
FMT-FAOUTBOX-1 | FA outbox record | §33.6
FMT-BOOKPLAN-1 | books.toml + entities.toml book plan, with reporting basis | §33.6
FMT-POSTMAN-1 | PostingManifest: holder class, digest list and Merkle root under one PostingApproved | §33.6
FMT-EVIDMAN-1 | evidence manifest sent to FA: digests, institution codes, period; no free text | §33.6
FMT-FAVERBS-1 | registries/fa_verbs.toml bridge verb allowlist | §33.3
FMT-ASK-1 | registries/upstream_asks.toml | §33.11
UA-FSIM-01…24 | adopted from R3 §5.3 (24 card, schema, tooling and law asks); rows in §31.6 | §31.6
UA-FSIM-25a | surrogate archetype namespace (adopted from ADJ-11) | §31.6
UA-FSIM-25b | system-scene DOE driver for surrogate compile (adopted from ADJ-11) | §31.6
UA-FSIM-26 | reconvergence on registry asupersync, suite toolchain, L3 | §31.6
UA-FSIM-27 | a fetchable ref containing the FrankenSim pin (R3-S01) | §31.6
UA-FA-01…20 | adopted from R4 §6 (20 FA capability asks); rows in §33.11 | §33.11
NOTE | UA-FA-14 reads INV-TRUST-2: principal falls only by a permitted principal-source draw (R3-D01) | §33.11
UA-FA-21 | enforce entity life spans at post time (adopted from B6) | §33.11
UA-FA-22 | read an IntentOutcome by book, principal scope and key (R3-S10) | §33.11
UA-FA-23 | a fetchable ref containing the FA pin (R3-S01) | §33.11
UA-AS-1 | asupersync 0.7.x with bafdd9972 and the drain fix | §33.11
UA-AS-2 | feed unfed LabRuntime oracles | §33.11
UA-FSQL-1 | fsqlite release of HEAD's asupersync 0.7.0 move | §33.11
UA-FNX-1 | fnx-runtime release allowing <0.8 | §33.11
UA-FMCP-1 | fastmcp on asupersync 0.7.x | §33.11
UA-FSRCH-1 | frankensearch on 0.7.x without ort default | §33.11
UA-FMD-1 | franken_markdown batch on 0.7 | §33.11
UA-FOCR-1 | trocr handwriting lane | §33.11
UA-FW-1 | 8 kHz telephony WER/DER | §33.11
UA-SUITE-1 | Cargo licence metadata matches LICENSE | §33.11
UA-SUITE-2 | one suite toolchain | §33.11
ALIAS GATE-ACCT-PACK-01 → GATE-FA-TOPO-01 | D3's packing record; the witness is in TOPO-01 | §33.10
ALIAS GATE-FSIM-GRAD → DECIDE-FSIM-02 | FrankenSim graduation record | §31.11
ALIAS OPEN-ACCT-5 → OPEN-FA-2 | FA life-span enforcement | §33.12
```
