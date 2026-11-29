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

### 29.2 Verdicts on method

| Candidate | Verdict | Role here | Anchors |
|---|---|---|---|
| Mining's one graph on 0.6.2, fsqlite in main | DOWNGRADE | pattern; 0.6.2 only in satellites | H-B1-A; X2 §2 |
| One `=0.7.0` in `fdcare-runtime`, Cx-free kernels, airlocks | SURVIVE amended | the posture | H-B1-B; X2 §3.5 |
| Federation: every capability a pinned binary | DOWNGRADE | airlocks for runtime-bearing tools | H-B1-C; X2 §6 |
| Runtime-late: no asupersync in M0 | KILL | — | H-B1-D; E044 |
| FrankenSim as a Cargo dependency now | KILL | graduation only (§31.11) | C007; X2 §3.7 |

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
- **ADR-SUB-06 — Pin policy P-1…P-8 (§29.5).** Each sibling move becomes a reviewed row before it can break a build
  or a replay digest. *Rejected:* caret ranges; path dependencies.
- **ADR-SUB-07 — The licence rider is two owner decisions with fail-closed defaults (§29.7): OPEN-LIC-1a, a
  permission record for build-time use (M0 week 1, before agents build or run rider code), and OPEN-LIC-1b, release
  terms (M0 month 3).** Applying the rider is a legal reading the plan does not make. *Rejected:* one ruling at
  month 3 while builder agents run rider code from week 1; blocking M0 on release terms; SPDX-only licence checks
  (`Cargo.toml` says "MIT" over a rider LICENSE in frankenscipy, `:29`, and franken_mining, `:58`).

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
0.1.12, M2+, E138) and FD-MINE-00 (only if §7 rules a lift) are added when used.

| Row | Posture | Pin | Confined to | Admitted |
|---|---|---|---|---|
| FD-RUST-00 | — | `nightly-2026-08-31`; S0 crates also on stable 1.100 | workspace | M0 |
| FD-AS-00 | Consume | asupersync `=0.7.0`, checksum `dd9be531…` (E102) | `fdcare-runtime` | M0 |
| FD-FSCI-00 | Consume | fsci-stats, fsci-opt `=0.5.1` (no asupersync edge) | named modules | first use |
| FD-FSIM-LIFT | Lift | frankensim `09fa00f3ff`, per-file blob ids | `fdcare-core::lift` | M0 |
| FD-FSIM-DATA | Data | same rev, `git show <rev>:data/matdb/…` | `fdcare-world::cards` | M1 |
| FD-FSIM-BIN | Airlock | `frankensim` built from `git archive` of the rev | `fdcare-bridge::frankensim` | M2 |
| FD-FA-00 | Airlock | `fa` built at `a9b50b3e`; bin + exit-table digests | `fdcare-bridge::fa` | M2 lab |
| FD-OCR-00 | Airlock | `focr` 0.10.0 binary digest; pinned weights (E135) | `fdcare-bridge::focr` | M2 |
| FD-ASR-00 | Airlock | `fw` 0.12.1 binary digest (E136) | `fdcare-bridge::fw` | M2, Sim only |
| FD-FSQL-00 | Consume | fsqlite `=0.5.1`, read-only | `fdcare-ingest` | M0 |
| FD-FMCP-00 | Consume | fastmcp-rust `=0.14.0` | `fdcare-mcp` | M2 |

**Pin policy.** **P-1** Exact pins with registry checksums for Consume rows; git revisions only for Airlock and Lift
rows; never a path dependency. **P-2** One asupersync id per closure (`deny.toml`, GATE-SUB-01). **P-3** asupersync
with `default-features = false` and exactly ADR-SUB-02's features, `slim-runtime-profile` and `process`, recorded
on the FD-AS-00 row; never `sqlite`, `kafka`, `benchmark-adapters`, `proc-macros`, `test-internals` (in any
profile, dev included: Cargo unifies a package's features within one build, so `cargo test` would test another
runtime), or `--all-features` (E104). **P-4** No sibling type in a persisted format.
**P-5** No `#![feature]` in FDC code; no `?` on `Outcome` (E103). **P-6** Monthly review; a bump is due when a
0.7.x release contains `bafdd9972` (UA-AS-1), capped by GATE-PIN-BUMP. **P-7** A FrankenSim Cargo edge only after
GATE-FSIM-RECONV. **P-8** Siblings are read only at pinned commits through `git show`/`git archive`, never working
trees (FrankenSim had 210 dirty paths at this read, and its lock differs between tree and commit).

**Kernel closures.** Each BitwisePortable kernel's det/math closure (L-02 with `payne.rs` and `eft.rs`) is pinned
per kernel in `registries/kernels.toml` (§12; a kernel without a row refuses 242). OPEN-DET-1 (SIMD and reduction
status per kernel, M1) and OPEN-DET-2 (a second-ISA host, M1), registered in §12, are owned here.

**Projections (BET-SUB-2).** No projection database in main through M1; in-memory projections are budgeted at
≤ 512 MiB RSS for the M0–M1 wedge plus the sparse national skeleton (X2 §3.5). From M2, national fields are
immutable memory-mapped columnar files that main builds from FMT-CROSS-1 crossings in its own layout (no SQL, no
second id, no arrow/parquet); per-world budgets are §13's (ADJ-12).

### 29.6 The one `Cx`: types, invariants and guards

`KernelCtl` is §12.4's (`fdcare-core::kernelctl`): seed, `now: DcInstant`, budget, determinism class and a cancel
probe, and nothing else. This section adds only how the runtime fills it: the seed stream from the sealer, `now`
from the world clock or journal, the budget from the region, and `cancel` from asupersync cancellation.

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
appending to the custody cell under (a1) LabRuntime cancellation and an injected panic at every await point and
(a2) process kill at 1,000 seeded byte offsets with a fault-injecting `Store` (torn write, fsync error, ENOSPC),
each restart recovering a prefix-closed hash chain with no lost or duplicated custody event; and (b)
`EpisodeRegion` taking one sealed episode through open, run, cancel and close (no leaked task or obligation; close
only after `is_quiescent()`, `src/lab/runtime.rs:3355`). (a2) is FDC's own harness because the lab's crash faults
are network faults (§29.1). Seeds 0…999 in CI and 10⁴ nightly; one seed gives one trace digest within the pin, a
determinism check only (episode identity stays FDC's digest, INV-CX-8). Only the 12 fed oracles count (E110: task
leak, obligation leak, quiescence, loser drain, finalizer, region tree, deadline monotonicity, cancellation
protocol, cancellation-witness consistency, DOWN-message order, managed-supervisor restarts, GenServer replies),
re-listed by name from the pinned README in the gate record. `#[lab_test]` is not used (§29.1). `xtask
check-features` asserts that the asupersync feature set resolved for the lab harness and for `cargo test` equals
the production `fdcare` build's (512 otherwise). M0 does not exit without it. `fdcare-sealer` is std-only by
default (its FMT-SEALER-1 socket calls, §26.4, are synchronous), keeping the sealed side's closure minimal.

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
  differs from its row (514); G-RIDER refuses a build, lab or gym run whose declared `operator_class` has no row in
  `registries/licence_permissions.toml` (521; OPEN-LIC-1a). A binary cannot detect which vendor's model drives it,
  so G-RIDER checks the declaration. External export is §32's FDCARE-REF-259 DistributionRiderBlocked.

### 29.7 Airlocks, media lanes and the licence rider

Every airlock is a sans-I/O client in `fdcare-bridge` run by `BridgeRegion`. Each call checks its digests first
(514); request and reply bytes go to CAS; a worker that dies after the request was sent leaves the call
`OutcomeUnknown` (516), reconciled by request digest and never re-sent blind.

| Lane | Pin | Use | Output authority | Fail-closed default |
|---|---|---|---|---|
| FA | FD-FA-00 | lab parity M2; Shadow from M3 | FA certificate | outbox holds (§33) |
| Printed OCR | FD-OCR-00 | permits, certificates, contracts, GPLs | Assertion until two-key | human transcription |
| Handwriting | none (`trocr` planned, E135) | registers, interment cards | hint, `estimated` | human-in-the-loop |
| Phone ASR | FD-ASR-00 (asupersync 0.5.0 inside) | first-call notes, ≤ 4 speakers | advisory | off in Real |
| FrankenSim | FD-FSIM-BIN | scenes, oracle runs (§31.7) | ≤ Estimated | downstream models |
| Ingest | the `fdcare-ingest` bin at the same commit; xtask records its digest (514) | `data snapshot`, `data reconcile`, assetbase builds (§13, §32) | FMT-CROSS-1 crossings; claims keep their source's class | no new vintage; the lanes read it go Stale (234) |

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
  exists, agents draft code that uses rider-licensed crates but do not build, run or test it. **OPEN-LIC-1b**
  (owner and counsel; M0 month 3): release terms; until then no external release of the gym, its binaries or
  runnable receipts (§32's 259). `fdcare doctor` shows both states; M0 exits on 1b's default. Lifts L-01…L-04 copy
  rider-licensed FrankenSim files into `fdcare-core::lift`, which the kernels and scorer use, so FDC's own LICENSE
  carries the rider unmodified while any lift remains, and a ruling changes provenance and release terms, not only
  packaging. `cargo deny` uses `[licenses.clarify]` pinned to each LICENSE digest, since the SPDX metadata says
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

Codes 522–523, 528–529 and 542–544 are spare; 545–549 are held for the MCP satellite (§28). Exits follow the
family rule of §11.4: one exit per declared sub-family, here App. I.4's exit groups for §29. Verbs:
`fdcare doctor --component substrate` (M0; runtime id and checksum, toolchain, stack drift, lifts, rider 1a/1b,
`real: closed`),
`fdcare stack show [--row <id>]` (M0; posture, pin, `confined_to`, gate, fallback), `fdcare airlock show <lane>`
(M1; digests, last receipt, default, open `OutcomeUnknown` calls) and the builder checks `xtask
check-closure|check-cx|check-crossings|check-features|lab-run|stack drift` (M0). The binary embeds its resolved
stack digest, so `doctor` needs no cargo. `next_actions` name the lane default (515) or the reconcile command
(516). A builder agent may draft a stack row or pin-bump record; no agent adds a runtime, edits a lifted file,
re-sends an `OutcomeUnknown` call or writes to a sibling repository (INV-UA-1).

### 29.9 Gates, bets and kills

| Gate | Check | Pass criterion | When |
|---|---|---|---|
| GATE-SUB-01 | `cargo metadata` per closure; `xtask check-cx` | 1 id per closure; 0 banned or stray `Cx` | each PR |
| GATE-TOOLCHAIN-01 | `cargo check --workspace --all-targets` on FD-RUST-00 | receipt; S0 also on stable | M0 wk 1 |
| GATE-AS-RUN-01 | §29.6 (a1), (a2), (b); `check-features` | seeds 0…999 green; equal digests; one feature set | M0 |
| GATE-AS-SEC-01 | R5 INT-AS-SEC-001 (a)–(f) | all pass; (f) asserts no inheritance at 0.7.0 | M0; each bump |
| GATE-PIN-BUMP | coupled rows move together; lab seeds, goldens re-run | ≤ 1 agent-day, ≤ 8 crates | each bump |
| GATE-AIRLOCK-01 | pinned fixture worker: envelope, digest refusal, kill at 1,000 points | 0 blind re-sends | M1 |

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

Call-recording consent and bot disclosure are §17's OPEN-PRICE-2. The rider questions are OPEN-LIC-1a (build-time
permission, M0 week 1) and OPEN-LIC-1b (release terms, M0 month 3), App F; defaults as in §29.7. This section does
not claim that asupersync is production-proven (E101), that any media lane is accurate, or that the suite converges
on one toolchain or runtime on any schedule.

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
- **ADR-SCOPE-02 — Milestone-locked crate and verb allowlists are the control.** Main holds ≤ 12 crates through M1;
  a 13th needs an ADR naming what it replaces; after M1, more than 8 crates under active change raises an alarm,
  not a block. An unplanned crate or verb fails CI before review. *Rejected:* a blocking WIP cap (M0 needs 10).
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
`cards` to `fdcare-cards` at M2. A separate physics crate needs an ADR and a positive DECIDE-FSIM-01 (ADJ-11).

### 30.5 Layers and dependency law

| Layer | Crates or modules | May depend on |
|---|---|---|
| S0 | `fdcare-core` (`ids`, `units`, `money`, `time`, `count`, `acts`, `refusal`, `registry`, `kernelctl`, `lift`) | std only; stable-checkable; the only main crate the ingest closure may link |
| K | `fdcare-claim` → `fdcare-law` → `fdcare-world` → `fdcare-gym`, `fdcare-acct` | S0 and K rows to the left |
| S1 | `fdcare-ledger` (I/O through a `Store` trait implemented in E) | K, S0 |
| E | `fdcare-runtime`; `fdcare-bridge` (sans-I/O, executed by the runtime) | all below |
| U | `fdcare-cli`; `fdcare-mcp` via `fdcared`'s socket (FMT-MCPCALL-1, §28.9) | all above; no authority path |
| B | `fdcare-sealer`, `fdcare-authd` (own OS users) | S0, K (authd: also E); nothing depends on them |
| T | `xtask` | everything; never a production dependency |

`fdcare-gym::score` has no edge to `fdcare-acct::simfold` (ADJ-5). `xtask check-layers` reads `use` paths per
module, so the law holds before any split (GATE-LAYER-01). The modules due to split at M2, `fdcare-world::authz`,
`::effects` and `::utter`, use S0, `fdcare-claim`, `fdcare-law` and each other's public types only, never another
world module, so each split is a file move. Types every layer cites live in S0, not in a K crate: the act
vocabulary (`fdcare-core::acts`, §12.4), `SubjectId` and the count cell (`ids`, `count`, §9.4); this is what keeps
`fdcare-claim` and `fdcare-law` free of an edge up to `fdcare-world`.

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

Each crate's CONTRACT.md, and each boundary module's section, has nine headings checked by `xtask
check-contracts`: purpose, layer, closure and unlock; owns and does not own; public types and formats with versions
and determinism class; invariants and guards; refusals with exit and fix; no-claims; stack rows and lifts; verbs
and gates; split or retirement condition.

- **INV-SCOPE-1** No workspace member, crate directory, bin target or verb exists outside the active allowlist.
- **INV-SCOPE-2** A boundary module imports only from lower layers and its own submodules.
- **INV-SCOPE-3** A lifted file is never edited in place; a change is a new lift row or an analogue.

### 30.7 The lift registry

`registries/lifts.toml` (FMT-LIFT-1) holds `[[lift]]` and `[[analogue]]` rows with full repository paths (under
`crates/`) and origin blob ids; line counts are `git show 09fa00f3ff:<path> | wc -l` (re-run 2026-11-28).

| Id | Origin at frankensim `09fa00f3ff` | Target | Closure fact | Golden (bitwise) |
|---|---|---|---|---|
| L-01 | `crates/fs-blake3/src/lib.rs` (806 lines); `identity.rs` (6,498) out | `lift::hash` | no deps | BLAKE3 KATs |
| L-02 | `crates/fs-math/src/{det, det/extended, dd, eft, payne}.rs` (1,702) | `lift::det` | payne, eft | 10⁴ args |
| L-03 | `crates/fs-rand/src/philox.rs` (171) | `lift::philox` | self-contained | 10⁴ draws × 16 keys |
| L-04 | `crates/fs-eproc/src/{lib, bernoulli, hardening}.rs` (1,399) | `lift::eproc` | L-02 (`lib.rs:32`) | e-paths |

L-04 leaves out the tests that call `fs_obs` and the dev-dependencies `fs-obs`, `fs-surrogate` (X2 §3.7).
Analogues (Pattern, no code): A-01 fs-evidence colours → `fdcare-claim` (nightly fs-qty coupling); A-02 fs-voi
EVPI and fs-robust CVaR → `fdcare-world::decide` (both reach fs-evidence); A-03 fs-scenario `Violation{code, what,
fix}` → `fdcare-core::refusal` (R3 §2.2); A-04 `fs-g1-train` `reset(seed)`/`step(action)` → §26's interface (a
locomotion env without a sealer, C005); A-05 `fmine-gen/src/seal.rs` → §26's sealer types (in-process; INV-P1).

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
| GATE-LAYER-01 | `xtask check-layers` | 0 back-edges; 0 `score` → `simfold` edges | every PR |
| GATE-CONTRACT-01 | `xtask check-contracts` | nine headings everywhere; 0 dangling citations | every PR |
| GATE-LIFT-01 | lifts vs origin blob ids and goldens at the pin | every row equal | M0; each re-pin |

Planted negatives that must fail: `crates/fdcare-demand` at M1; an `fdcare-authd` bin at M0; an `fdcared` bin at
M1; a verb with
`milestone = "M3"` at M1; a 13th main crate at M1; `use fdcare_runtime` inside `fdcare-world`; a one-byte edit to
a lifted file. The checks are deterministic, so a correct tree always passes; a lift that fails its golden becomes
an analogue with its own known answers. **OPEN-SCOPE-1:** split `fdcare-world` before M2 if its build time blocks
agents? Owner ratifies at M1; default: no split before M2. The atlas is not the final crate set, and LOC predicts
nothing here.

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
  (ADJ-11), so the model reads the coil and doorway cards as Data and fits its own split-conformal surfaces.
  *Rejected:* a worker crate for a lumped ODE; waiting on UA-FSIM-25a/25b.
- **ADR-FSIM-05 — The retort study is preheat and hot-loading only.** Shell conduction governs morning preheat and
  idle cool-down; per-case time is set by combustion, which FrankenSim lacks. *Rejected:* using it to size retorts.
- **ADR-FSIM-06 — Every surface is ≤ Estimated with `NoRegulatoryCertification`; the gym reads surfaces, never the
  worker or binary; physics plans and never evidences a legal requirement.** FrankenSim's Estimated maps to FDC
  class ModelledUncalibrated (§7) until FDC's own forecast family for that output is scored on measured outcomes
  such as cooler energy or retort fuel logs (C014 PARTIALLY_SUPPORTED).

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
  well-mixed box C(t) = G/Q·(1 − e^(−Qt/V)) for prep-room ventilation screens (§21, §22). WS-VAULT (M3+): uplift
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
R3 §5.3; 25a/25b follow ADJ-11.

| Ask | Content | Oracle via existing law | Pri | Serves | Needed |
|---|---|---|---|---|---|
| UA-FSIM-01 | refractories: fireclay, high-alumina, IFB, castables | `LayeredWall` | P0 | WS-PREHEAT | M2 |
| UA-FSIM-02 | human reference proximate cards (owner first) | `ChoiOkosTable::from_card` | P0 | WS-COOLER-DC | M2 |
| UA-FSIM-09 | embalming chemicals: Antoine, Henry, density | Antoine; Henry partition | P0 | WS-PREP | M3 |
| UA-FSIM-06 | Hg thermochemistry, Hg(g) species | gas-phase speciation | P0 | emissions | M3 |
| UA-FSIM-07 | NO, NO₂, N₂O, HCl, Cl₂, HCN, CH₂O NASA-9 | Kp(T) vs JANAF | P1 | emissions | M3 |
| UA-FSIM-03 | tissue k, c_p, ρ (licence OPEN) | transient slab | P1 | WS-COOLER-DC | M2 |
| UA-FSIM-13 | measured soil dielectric and conductivity | `plane_wave` reflection | P1 | WS-GPR | M3+ |
| UA-FSIM-04/10/11/16 | energetics; KOH; monument stone; board, char | closure, beam, char | P1 | none yet | none |
| UA-FSIM-05/12/14/15/17 | hydroxyapatite; copper; implants; Li; steel | query or slab | P2–P3 | none yet | none |
| UA-FSIM-18 | oracle: body cooling on fs-conduction | measured curves | P2 | calibration | M3 |
| UA-FSIM-08 | non-kitchen stream basis (touches fs-ports v0) | well-mixed box | prop. | WS-PREP | none |
| UA-FSIM-19/20 | schema: population variability; categorical claims | — | P2 | body comp; soil | M2/M3 |
| UA-FSIM-21/22 | restricted corpus; `matdb-catalog --root` + prefixes | — | P1/P2 | logs; namespace | M3 |
| UA-FSIM-23/24 | deferred laws: aerobic composting; plume screen | — | P3 | NOR; dispersion | none |
| UA-FSIM-25a, UA-FSIM-25b | archetype namespace `FDCARE-[A-Z0-9-]+`; scene DOE | — | P1/P2 | surrogates | none |
| UA-FSIM-26 | reconvergence: registry asupersync, suite toolchain, L3 | — | P3 | graduation | none |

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
  cooler air node, which carries the coil and doorway cards. Outputs: core temperature over time, cooler load and
  kWh a day, hours to a bound after a power or door failure. The bound comes from the `fdcare-law` edition (E265).
  A trajectory is truncated where any input card's box ends (doorway T_cold ≤ 288.15 K, E181; coil T_box ≤
  293.15 K, E180): the output carries `valid_until` and an Indeterminate tail, never an extrapolation. Hours to
  FL's 277.6 K or WA's 282.0 K stay inside both boxes; long outages and post-restore pull-down leave them, and
  pull-down sizing above the box uses a declared conservative envelope (§21 KILL-ASSET-1) until a card covers it.
- **WS-PREHEAT.** Fuel and time per case against consecutive cases and idle gaps. Shell cool-down between cases is a
  `frankensim system` scene through card-backed thermal components (`system_command/materials.rs:1-8`) with
  UA-FSIM-01 refractories or their twin. Where FrankenSim can run the same lumped network with constant parameters
  (`system_command.rs:91`), its run is an Oracle check on FDC's model, never a production input.
- **Worker workspace (`fdcare-fsim-worker`, ADR only)** when a study needs library physics the binary cannot reach.
  Its buildability is OPEN (47 out-of-repo path manifests, E144); without it FDC fits surfaces by split conformal.
- **Budget.** Each run ≤ 16 GiB, ≤ 8 cores, ≤ 3,600 s (E157). WS-PREHEAT: 3 idle gaps × 4 loads × 3 start
  temperatures = 36 grid runs + 6 held out; at ≈ 10 s a run (ASSUMED) ≈ 7 min per pin.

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
    pub producer: Producer,           // Downstream{model, fdcare_build} | FrankenSim{rev, bin, scene}
    pub inputs: Vec<(InputKind, String, Digest32, LicenceRef)>, // by digest, with licence and attribution
    pub validity: ValidityBox, pub calibration: CalSplit,   // split-conformal split and coverage
    pub class: EvidenceClass,         // ≤ Estimated; ModelledUncalibrated in FDC terms (§7)
    pub authority: AuthorityTag,      // NoRegulatoryCertification, non-waivable
}
pub struct SurfaceArtifact { pub header: SurfaceHeader, pub axes: Vec<SurfaceAxis>, pub values: Vec<f64>,
                             pub digest: Digest32 }  // BLAKE3(canonical header ‖ 0x00 ‖ LE values)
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
- **G-CARD-BOX** refuses an off-box query before evaluation (533); **G-PHYS-NOT-LAW** refuses a card or surface
  cited as proof a bound was met (540) and compliance wording (537).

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

Exits follow the family rule of §11.4: one exit per declared sub-family, here App. I.4's groups for §31.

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
| GATE-SURF-01 | every surface's provenance | 7 of 7 fields; off-box query refuses (533) | M2 |
| GATE-WORKER-01 | only if the worker ADR passes: two runs at the pin | identical digests; golden reader equal | M2+ |
| GATE-FSIM-RECONV | quarterly; conditions (i)–(iii) below | all three | graduation |

GATE-PHYS-01 closed forms (inputs ASSUMED, test values only): T(t) = T_a + (T_0 − T_a)·e^(−t/τ) with τ = m·c_p/UA
(80 kg, 3,500 J/(kg·K), 10 W/K → τ = 28,000 s = 7.78 h); cooler warm-up t_b = τ_c·ln((T_amb − T_set)/(T_amb −
T_b)) (25 °C, 2 °C, 4.4 °C, τ_c = 10 h → 1.10 h); fuel per case under both E283 curves, 12 + 8/n and 12 + 13/n
therms (§31.4), each non-increasing in n. The wear-cost identity is §21's.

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
  deathcare program only if physics-sensitive cost ≥ 2% of FS-1 total cluster operating cost (baseline
  0.37–0.63%) or a surface binds a safety or legal constraint in ≥ 1 planted case; otherwise stay on cards plus
  downstream models.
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

No surface is a validated prediction; none certifies a permit, OSHA exposure, cooler compliance or a custody
clock. The plan assumes no pack is accepted and claims no physics for combustion of remains, emissions formation,
dispersion, groundwater or vehicles.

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
  (ADR-FA-08); every call checks them (514).
  Re-pin only with GATE-FA-DC-01 green at the new pin and no slot `OutcomeUnknown`.
- **ADR-FA-03 — Keys (FMT-FAKEY-1) start `fdcare1:`; the grammar is drafted at M2 entry and frozen before the first
  M3 post (spine §S1; §25's ADR-ACCT-03).** FA never erases (E090), so the first retained post fixes the format (X5
  §5.6); M2 lab books are synthetic and discarded if the draft changes. The longest key is 60 B, under FA's 64 B
  (§33.4). *Rejected:* R4's `fdc1:` (ADJ-14); an automatic generation advance on any FA conflict.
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
  split by FA's refusal id, and only a reviewed correction advances a generation (§25's ADR-ACCT-03).
- **ADR-FA-08 — The bridge can express only allowlisted FA commands.** `registries/fa_verbs.toml` (FMT-FAVERBS-1)
  lists each (verb, subcommand, flags) row the bridge may run and is digested into `FaPin`; `FaCommand` has one
  constructor per row and no raw argv (§33.6). Reads: `tb`, `statement`, `replay`, `certificate`, `entry show`,
  `explain`, `verify`, `doctor`. Writes: `document add` of an evidence manifest, `post --dry-run --plan-out` and
  `commit --plan`, from `Reviewed` slots only. Book-shaping and authority verbs (`book`, `entity`, `period`,
  `close`, `approve`, `capability`, `principal`, `payment`, `settle`, `allocate`, `document erase`) are run by a
  named human principal from a HumanAct-adopted BookPlan, never through the bridge. Rows are per subcommand, not
  FA's `writes` bit, which FA also sets on `tb`, `statement` and `explain` because they retain a certification.
  *Rejected:* relying on FA's SoD to stop an agent-prepared `fa approve` (HYPOTHESIS-grade until UA-FA-05).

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
  (≤ 3 B); generation 100 is refused (507 GenerationLimit). **Length (DERIVATION):** `fdcare1:` (8 B, with its
  colon) + book ≤ 12 + slot ≤ 6 + entity ≤ 9 + family ≤ 10 + `YYYY-MM` 7 + gen ≤ 3 + 5 separators = 60 B, under
  FA's 64 B, proved over the grammar by `xtask fakey max-len`. `fdcare1:BK-USD-SE:m:TR-FL-PNF:tr-earn:2027-03:g0`
  is 48 B.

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
only by §25's reviewed correction (ADR-ACCT-03), which marks the predecessor `Superseded`; `OutcomeUnknown` (506)
waits for reconciliation; `Drift` (514) freezes the bridge.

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
service principal and never uses FA's keyless `--as`.

### 33.6 Types

```rust
pub struct FaPin { pub rev: GitRev, pub fa_bin: Digest32, pub exit_table: Digest32, pub robot_schema: Digest32,
                   pub verb_allowlist: Digest32 }   // registries/fa_verbs.toml (FMT-FAVERBS-1)
pub struct FaKey(String);  // FMT-FAKEY-1; built only by FaKey::new(book, slot, entity, family, month, gen)
pub struct Gen(u8);        // 0..=99; FaKey::new refuses 100 (507 GenerationLimit)
pub enum FaCommand {       // one constructor per fa_verbs.toml row; no raw argv (ADR-FA-08, INV-FA-7)
    Read(FaReadVerb),      // tb, statement, replay, certificate, entry show, explain, verify, doctor
    DocumentManifest { slot: FaKey },                     // `document add` of FMT-EVIDMAN-1; Reviewed only
    DryRun { slot: FaKey }, Commit { slot: FaKey, plan: Digest32 } }  // Reviewed slots only
pub enum SlotState { Planned, Prepared, Reviewed, Imported, PlannedAtFa, Committed, Refused(RefusalCode),
                     Held(HoldReason), OutcomeUnknown, Superseded { by: FaKey }, Drift }
pub enum HoldReason { KeyReused, PlanChanged, Unmapped(FaRefusalId) }
pub struct OutboxRecord {  // FMT-FAOUTBOX-1
    pub key: FaKey, pub principal_scope: PrincipalRef, pub intent: Digest32, pub workpaper: Digest32,
    pub evidence: Vec<Digest32>, pub manifest: Option<Digest32>,   // the PostingManifest root, if any
    pub review: Option<HumanActRef>, pub state: SlotState, pub fa_reply: Option<Digest32>,
    pub certificate: Option<String>, pub pin: FaPin }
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
repacks whole jurisdictions within the per-book limits (it also covers ADJ-4's currency and jurisdiction rules);
505 corrects the effective date or entity, or documents a valid activation (a named human's `fa entity add` from
the adopted BookPlan, never the bridge; ADR-FA-08). 507 carries a typed reason, KeyReused, PlanChanged, Unmapped
(with FA's refusal id) or GenerationLimit, and its fix is to compare the recorded entry or fresh plan with the
intent and, only if needed, make a reviewed correction. 508 carries FaSide or PrincipalScope. Exits follow the
family rule of §11.4: one exit per declared sub-family, here App. I.4's groups (3: 503–505; 4: 502;
5: 509; 6: 507; 7: 508; 8: 501; 9: 506). Pack-semantic refusals are §25's.
Verbs (all M2 except the last): `fdcare fa pin show` (FD-FA-00 row, digests, verb allowlist, admission record,
open slots per state, last FA-HEAD rehearsal); `fdcare fa book-plan check [--world FS-3]` (entities per book,
spares, currency, basis, splits and packing witness, or 504 naming the rule); `fdcare fa slot list [--state <s>]
[--manifest <root>]` and `fdcare fa slot show <key>` (history, principal, evidence, manifest, FA reply); `fdcare fa
submit --prepare <intent>` (slot to Prepared, or 502 naming the missing member); `fdcare fa reconcile --key <key>`
(FA's answer under the slot's principal; slot to Committed, Planned or Held, with evidence; the only reconcile
verb, to which §25's `finance` verbs link by key); `fdcare ask list --repo franken_accounting` (M0; asks with
status and interim posture). A held slot's `next_actions` name the missing document, the hold reason and the
review request (§27); an agent that tries to record a review gets FDCARE-REF-340 ReservedActByAgent (exit 7).
Agents prepare, inspect and reconcile; they never approve a posting or manifest, adopt a book plan, create an
entity, re-send an `OutcomeUnknown` call or express an FA verb outside the allowlist (INV-FA-7).

### 33.9 The admission record at a pin

GATE-FA-DC-01 (INT-FA-DC-001) runs mining's FA-ACC-01…13, R4's FA-ACC-DC-01…14 and these bridge cases. (1) Every
verb used returns FA's envelope and a tabled exit, never 1. (2) One intent twice → `already_recorded`, same entry
refs. (3) Same key, other members → exit 6 FA-REF-032 → 507 KeyReused, slot Held, nothing posted, generation
unchanged. (4) External detail at 128 rows passes, at 129 is refused (E081). (5) An Original into a closed period
→ exit 7 → 508; an approved Adjusting entry is accepted. (6) `fa replay` of the trial balance is byte-identical.
(7) `.fab` plus `fa-verify` exits 0, and 8 after a one-byte tamper. (8) A 10⁵-entry release-build book: p99 per
post recorded against the 2 s TARGET. (9) `fa` killed between dry run and commit at 1,000 seeded points: no
duplicate; each slot ends `OutcomeUnknown` and is reconciled by `fa entry show` on its vid under the recorded
principal. (10) A 257-entity genesis and an undeclared `entity
add` are refused. (11) Only if `fad` is proposed: a second `fad` → exit 6. (12) A leg before a spare's `formed` →
505 before FA (KAT-ENT-1). (13) A USD+CAD plan → 504. (14) A publication between dry run and commit → exit 6
FA-REF-034 → re-dry-run at the same key and generation; no second entry, and no new review when `changed` names
head coordinates only (else 507 PlanChanged). (15) A principal rotation with a slot `OutcomeUnknown` is refused
(508 PrincipalScope); after reconcile under the original principal it proceeds, and no second entry exists. (16)
A crafted `approve`, `entity add` or `period close` argv is unrepresentable (`xtask check-fa-verbs` fails). (17) A
`document add` before `Reviewed`, or a manifest with a free-text field or a person's name, is refused (INV-FA-6;
213).

### 33.10 Gates, bets and kills

| Gate | Check | Pass criterion | When |
|---|---|---|---|
| GATE-FA-KEY-01 | FMT-FAKEY-1 over a 10-year synthetic FS-3 run (≈ 416k) | 0 collisions; ≤ 64 B | M2; M3 freeze |
| GATE-FA-TOPO-01 | FS-1, FS-2, FS-3 default, C2 plans; packing witness | 0 overflow or splits; negatives 504 | M2 |
| GATE-FA-LAB-01 | bridge cases (1)–(9), (14)–(17) on a synthetic lab book | all pass; KAT-DC-19 replay equal | M2 |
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
FDC never edits a sibling (INV-UA-1). UA-FSIM rows are in §31.6; UA-FA-01…20 follow R4 §6; UA-FA-21 is B6's.

| Ask | What | Pri | FDC until it lands | Needed |
|---|---|---|---|---|
| UA-FA-01 | CLI external rows accept every registered dimension kind | P0 | `PostEntry` + dims + Workpaper | none |
| UA-FA-02 | post-genesis entity lifecycle; cap well above 256 | P0 | regional books, ≥ 64 spares each | real FS-3 |
| UA-FA-03 | dimension kinds `disposition`, `cohort`, `jurisdiction`, `funding` | P0 | `department` = funding | none |
| UA-FA-04 | O(1)/O(tail) posting at 10⁵–10⁶ entries (V34, V38) | P0 | monthly summaries; KILL-ACCT-1 | M3 |
| UA-FA-05 | authenticated SoD; no keyless `--as` | P0 | dual control via `fdcare-authd` | before Real |
| UA-FA-06 | Canon `max`/`min`/comparison and constant tables | P1 | pack computes; Canon picks accounts | none |
| UA-FA-07 | fair-value law with security-price `Rate` documents | P1 | trustee marks as ordinary entries | none |
| UA-FA-08 | balanced count unit (`SPACE`) or single-sided lots | P1 | money-only relief; Statistical counts | none |
| UA-FA-09 | VIE-aware consolidation reading `CONTROLS` | P1 | trusts as entities; edge documented | none |
| UA-FA-10 | cross-book consolidation with translation and CTA | P1 | pack consolidation citing certificates | none |
| UA-FA-11 | registry-driven book-to-book reason codes | P1 | closed enum + Workpaper sub-codes | none |
| UA-FA-12/13 | TrusteeStatement, StateFiling kinds (no PII); forms | P2 | `Confirmation`/`Other`; renderers | none |
| UA-FA-14/15 | monotone principal; schedule supersession, impairment | P2 | control C4; pack charges | none |
| UA-FA-16/17 | `PostBatch` with external members; CloseRun cap > 16 | P2 | per-entry posting; 16-step close | none |
| UA-FA-18 | subject-key lifecycle and ErasureCut (defensive) | P2 | PII never enters FA | none |
| UA-FA-19/20 | REA kinds FirstCall, Interment, …; flag `--gaap` | P3 | `PostEntry`; `books.toml` naming | none |
| UA-FA-21 | refuse legs outside an entity's `formed`/`dissolved` span | P2 | G-FA-SPAN, refusal 505 | none |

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
ADR-SUB-06 | pin policy P-1…P-8 | §29.3
ADR-SUB-07 | rider: OPEN-LIC-1a build-time permission (M0 wk 1), OPEN-LIC-1b release terms (M0 mo 3) | §29.3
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
ADR-FA-01 | FA only by subprocess, CLI first; fad by ADR | §33.3
ADR-FA-02 | one pinned FA build moved only by a drift record | §33.3
ADR-FA-03 | idempotency keys fdcare1:, drafted at M2 entry, frozen before the first M3 post | §33.3
ADR-FA-04 | entities follow the instrument; one currency and basis per book; 4 US + 1 CAD (IFRS) by witness | §33.3
ADR-FA-05 | one summary per (book, entity, family, month) | §33.3
ADR-FA-06 | evidence triple and PostingApproved (controller or trustee role by book; one per manifest) first | §33.3
ADR-FA-07 | FA exits translated at the bridge; exit 6 split by refusal id; unknowns reconciled by key | §33.3
ADR-FA-08 | the bridge expresses only allowlisted FA commands (fa_verbs.toml); no raw argv | §33.3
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
NOTE | KernelCtl is §12.4's; §29.6 states only how the runtime fills it | §29.6
NOTE | Airlock row added: the fdcare-ingest bin (M0) for snapshot, reconcile and assetbase builds | §29.7
NOTE | S0 modules listed; fdcare-world::{authz, effects, utter} have no back-edges, so M2 splits are moves | §30.5
INV-SCOPE-1 | nothing exists outside the active allowlist | §30.6
INV-SCOPE-2 | boundary modules import only from lower layers | §30.6
INV-SCOPE-3 | lifted files never edited in place | §30.6
INV-CARD-1 | only packs landed at the pin are read as upstream | §31.9
INV-CARD-2 | validity box checked before any card or surface query | §31.9
INV-CARD-3 | no card carries a jurisdiction, legal threshold or spatial observation | §31.9
INV-WORKER-1 | gym calls recorded surfaces, never the binary or worker | §31.9
INV-PHYS-1 | physics plans but never evidences a legal requirement | §31.9
INV-UA-1 | FDC never writes to a sibling repository | §31.9
INV-FA-1 | no natural-person party and no PII document in FA | §33.7
INV-FA-2 | a book plan has one currency and whole jurisdictions | §33.7
INV-FA-3 | per-cemetery obligations tracked in FDC regardless of FA topology | §33.7
INV-FA-4 | no FA call unless all FaPin digests match | §33.7
INV-FA-5 | FA never on the Sim hot path | §33.7
INV-FA-6 | no FA document, post or commit call before Reviewed; document payload is a no-free-text manifest | §33.7
INV-FA-7 | the bridge emits only FaCommand values; off-allowlist verbs have no constructor | §33.7
G-ONE-RUNTIME | refuse a build or process start with ≠ 1 asupersync id or a checksum mismatch | §29.6
G-CX | refuse a stray runtime type outside fdcare-runtime | §29.6
G-AIRLOCK | refuse an airlock call on digest mismatch | §29.6
G-RIDER | refuse a run whose declared operator class lacks a permission record; export is §32's 259 | §29.6
G-CARD-BOX | refuse an off-box card or surface query | §31.9
G-PHYS-NOT-LAW | refuse physics cited as legal evidence or compliance | §31.9
G-FA-SPAN | refuse legs outside an entity's life span before FA | §33.7
G-FA-PRINCIPAL | refuse principal rotation with open slots, and calls under another principal (508) | §33.7
G-FA-PII | scan evidence manifests before fa document add (213) | §33.7
FDCARE-REF-501 | FaRefusalRelayed (exit 8); defined here, cited by §25.6 | §33.8
FDCARE-REF-502 | SummaryHeldPrepared (exit 4); defined here, cited by §25.6 | §33.8
FDCARE-REF-503 | PerContractPosting (exit 3); defined here, cited by §25.6 | §33.8
FDCARE-REF-504 | EntityPlanOverBudget (exit 3); defined here, cited by §25.6 | §33.8
FDCARE-REF-505 | EntityOutsideLifeSpan (exit 3); defined here, cited by §25.6 | §33.8
FDCARE-REF-506 | FaOutcomeUnknown (exit 9); defined here, cited by §25.6 | §33.8
FDCARE-REF-507 | FaKeyConflict (exit 6; KeyReused, PlanChanged, Unmapped, GenerationLimit) | §33.8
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
FDCARE-REF-524 | NotOnAllowlist (exit 8) | §30.8
FDCARE-REF-525 | LayerBackEdge (exit 8) | §30.8
FDCARE-REF-526 | ContractIncomplete (exit 8) | §30.8
FDCARE-REF-527 | LiftDrift (exit 8) | §30.8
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
GATE-SUB-01 | one asupersync id per closure, no banned edges, no stray Cx | §29.9
GATE-TOOLCHAIN-01 | M0 compile receipt on the suite nightly; S0 on stable | §29.9
GATE-AS-RUN-01 | LabRuntime harness: LedgerWriter (a1) cancel/panic, (a2) kill + faulty Store; EpisodeRegion | §29.6
GATE-AS-SEC-01 | capability, macaroon, IO-denial and inheritance assertions | §29.9
GATE-PIN-BUMP | coupled pin bump ≤ 1 agent-day, ≤ 8 crates | §29.9
GATE-AIRLOCK-01 | airlock envelope, digest refusal, kill at 1,000 points, on a pinned fixture worker (M1) | §29.9
GATE-OCR-01 | M2: printed OCR CER per field class on a consented corpus; thresholds OPEN-SUB-2 | §29.7
GATE-ASR-01 | M2: telephone ASR WER/DER on synthetic and consented 8 kHz audio; thresholds OPEN-SUB-2 | §29.7
GATE-SCOPE-01 | allowlist check; main ≤ 12 through M1 | §30.9
GATE-LAYER-01 | 0 layer back-edges; 0 score → simfold edges | §30.9
GATE-CONTRACT-01 | nine contract headings; 0 dangling citations | §30.9
GATE-LIFT-01 | lifts equal origin blob ids and goldens | §30.9
GATE-CARD-01 | matdb Data posture offline and pinned; box refusals | §31.11
GATE-PHYS-01 | closed forms reproduced; both E283 fuel curves monotone; outage runs truncate at the box | §31.11
GATE-SURF-01 | surfaces carry 7 provenance fields; off-box refuses | §31.11
GATE-WORKER-01 | optional worker reproducible at the pin | §31.11
GATE-FSIM-RECONV | FrankenSim reconvergence conditions (quarterly) | §31.11
GATE-FA-KEY-01 | key format collision-free and ≤ 64 B; precondition of the M3 freeze | §33.10
GATE-FA-TOPO-01 | book plans valid; per-book packing witness (closes OPEN-TRUST-8); S topology-invariant | §33.10
GATE-FA-LAB-01 | bridge cases (1)–(9) and (14)–(17) on a lab book at the pin | §33.10
GATE-FA-DC-01 | FA admission record at a pin (INT-FA-DC-001) | §33.9
DECIDE-FSIM-01 | does a physics surface flip a planted FS-1 decision (M2) | §31.11
DECIDE-FSIM-02 | graduation to a FrankenSim-hosted deathcare program (absorbs GATE-FSIM-GRAD) | §31.11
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
OPEN-SCOPE-1 | early split of fdcare-world | §30.9
OPEN-FSIM-1 | body-composition cards upstream | §31.12
OPEN-FSIM-2 | licences of IT'IS, NIST SRD 69, ICRP | §31.12
OPEN-FSIM-3 | surrogate asks accepted; worker buildable | §31.12
OPEN-FSIM-4 | shared soil-v1 corpus | §31.12
OPEN-FSIM-5 | restricted-corpus mechanics | §31.12
OPEN-FSIM-6 | FrankenSim-hosted deathcare-v1 corpus | §31.12
OPEN-FA-1 | FA pin and fad vs CLI | §33.12
OPEN-FA-2 | FA life-span enforcement (absorbs OPEN-ACCT-5) | §33.12
OPEN-FA-3 | SCI real entity inventory | §33.12
FMT-STACK-1 | franken-stack.lock rows | §29.5
FMT-LIFT-1 | registries/lifts.toml | §30.7
FMT-ALLOW-1 | registries/allowlist.toml | §30.6
FMT-CARDPIN-1 | matdb card pin manifest | §31.8
FMT-SURF-1 | reduced surface artifact | §31.8
FMT-FAKEY-1 | FA idempotency key fdcare1:…; grammar with m/e slots and g0–g99 | §33.4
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
UA-FA-01…20 | adopted from R4 §6 (20 FA capability asks); rows in §33.11 | §33.11
UA-FA-21 | enforce entity life spans at post time (adopted from B6) | §33.11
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
