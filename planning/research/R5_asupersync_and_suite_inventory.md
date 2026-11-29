# R5: asupersync and FrankenSuite inventory for FrankenDeathcare

Date: 2026-11-28. Scope: a read-only survey of `~/projects/asupersync` and 49 sibling repos, plus the four accelerator
reports (forestry R5, oil-refining R4, pipelines R2, railroads R4). I checked their claims rather than trusting them.
Nothing outside this file was modified. Every git call was `log`, `tag`, `describe`, `show` or `rev-list`. I ran no cargo
command and no build. The crates.io and Debian lookups used a generic User-Agent (`crate-name-check/0.1`).

**Labels.** **FACT**: read in source, a manifest, a lockfile, git output or a command result, cited as
`repo/path:line @ <short HEAD>`. **INFERENCE**: my reasoning from facts. **HYPOTHESIS**: a testable guess that nobody
has measured. **OPEN**: something the owner or a later gate must decide or measure. **README-CLAIM**: what a repo says
about itself, which I did not verify. Recommendations are INFERENCE unless marked otherwise.

---

## 0. Executive summary

1. **asupersync** (FACT): HEAD is `22b64e628` (2026-11-27 22:01), `v0.7.0-231`. v0.7.0 was tagged at `d6364ac47` on 2026-11-21 and is on crates.io. The ten workspace crates are all at 0.7.0.
2. **Upgrade cost** (FACT): 0.7.0 has the same API as 0.6.2. The only breaks are nine types that lost `UnwindSafe`. The release that changed behaviour was **0.6.0**:
   - a child region keeps its opener's capabilities;
   - I/O is refused without the IO capability;
   - production now enforces poll quotas and budget deadlines;
   - the macaroon all-zero-signature bug is fixed.
3. **Sibling pins** (FACT): every newest sibling plan (forestry, pipelines, railroads, oil refining, chemistry) pins `=0.7.0` and gates on one asupersync package id.
   - Mining's plan text still says 0.5.0. Its code now links **0.6.2**, through fsqlite 0.5.1 and a `[patch]` to tag v0.6.2 (`franken_mining/Cargo.toml:77,87 @ f3134cb2`).
4. **Mining §31.4 defects at 0.7.0** (FACT):
   - (a) and (b) were fixed in 0.6.0.
   - (d) The CLI has refused plaintext ATP off loopback since 0.6.0.
   - (e) Durable ATP journaling shipped in 0.6.0.
   - (c) Third parties can still strip legacy third-party caveats.
   - New: in 0.7.0, owned child regions drop the caller's IoCap, evidence sink, macaroon and registry. This is fixed only on main (`bafdd9972`).
   - `drain_root_region` can still report a false `Quiescent` (bead `wcc1f5`, open).
   - Only 12 of 24 lab oracles are fed.
5. **Companion crates** (FACT): `franken-evidence`, `franken-decision` and `franken-kernel` are at 0.7.0 and depend only on serde. Their source has not changed since v0.5.0.
   - `franken_kernel` defines its **own** `Cx` and `Budget`. FrankenDeathcare must never use them.
6. **Main-closure traps** (FACT):
   - crates.io fsqlite 0.5.1 requires asupersync `^0.6.2`.
   - crates.io fnx-runtime 0.4.1 caps asupersync below 0.7.
   - franken_markdown's `batch` feature brings in 0.6.2.
   - fastmcp 0.14.0 pins `=0.6.2`.
   - frankensearch requires `^0.6.2` and pulls `ort` through its default fsfs features.
7. **Toolchain** (FACT): fsci-special/linalg/spatial, fp-frame, fnp-ufunc and ftui-simd all carry an unconditional `#![feature(portable_simd)]`. The workspace must therefore use the suite nightly, `nightly-2026-08-31`, which is rustc 1.100.0-nightly of 2026-08-30.
8. **Media lanes** (FACT): both run as **subprocess** workers.
   - OCR (`focr` 0.10.0) reads printed documents. Handwriting (`trocr`) is "planned", so **handwritten burial registers need a human-in-the-loop lane**.
   - ASR (`fw` 0.12.1, asupersync `=0.5.0`) has native Sortformer diarisation for up to four speakers. Telephone-audio quality is unverified.
9. **AVOID at M0** (FACT): drone/3D work (FDGR claims no reconstruction; franken_threed reports no measured speedup), franken_nlp (README in target tense), fgdb, frankenredis, the JS engines, frankenfs and frankengit. franken_trends is early-development scraping and belongs in a harvest satellite.
10. **Names** (FACT): `fdeath`, `fdc`, `fdcare`, `fdeathcare`, `franken_deathcare`/`-deathcare`, `frankendeathcare` and `fdc-core` are all free on crates.io. None collides with a binary on this Mac or in Debian trixie. Recommendation: prefix **`fdcare-`**; binaries `fdcare`, `fdcared`, `fdcare-mcp`, `fdcare-tui`.
11. **Licence** (FACT): nearly every sibling carries the MIT + OpenAI/Anthropic Rider. Several declare `license = "MIT"` in Cargo while their LICENSE file has the rider. OPEN-LIC: the rider's "evaluation harness" clause and the gym.
12. **Side finding** (FACT): `franken_deathcare/deep_research_prompt.md` is byte-identical to the waste-management prompt (md5 `8f1a119b…`). The ChatGPT result file is about deathcare.

---

## 1. asupersync now

### 1.1 Release ledger (FACT)

| Tag | Commit | Date | crates.io | Theme (`asupersync/CHANGELOG.md:18-60 @ 22b64e628`) |
|---|---|---|---|---|
| v0.4.11 | `9b114c1f2` | 2026-09-09 | yes | Cancellation and teardown, root-region drain |
| **v0.5.0** | `78b64636e` | 2026-09-12 | yes (9 crates) | Mining and FA pin. Capability-preserving context install, QUIC reclamation |
| **v0.6.0** | `f9e5c17e4` | 2026-11-01 | yes (10 crates; first `asupersync-zstd`) | ~3,384 commits after 0.5.0 (`git rev-list --count`). Durable ATP, protected macaroon delegation, clock capture and replay. Six source-breaking changes and about twelve behaviour changes. |
| v0.6.1 | `4d0ef0e79` | 2026-11-01 | `asupersync` only | Packaging fix only: two e2e feature modules were missing from the crate |
| v0.6.2 | `a5d23e8dd` | 2026-11-02 | `asupersync` only | QUIC retransmission storm fix, opt-in QUIC resume, outbound distributed work |
| **v0.7.0** | `d6364ac47` | 2026-11-21 | yes (all 10 at 0.7.0) | 418 commits after 0.6.2. Scoped gRPC, HTTP/3 CONNECT, ATP v2, **task-causal Lab DPOR**, signed CLI binaries |
| HEAD | `22b64e628` | 2026-11-27 22:01 | — | 231 commits after 0.7.0 (themes in §1.2) |

FACT, crates.io API (2026-11-28): asupersync max 0.7.0 (2026-11-21). franken-evidence, franken-decision, franken-kernel,
frankenlab and asupersync-macros are all at 0.7.0, and each also has 0.6.0 and 0.5.0 releases.

**Identity** (FACT):
- `edition = "2024"`; licence `LicenseRef-MIT-OpenAI-Anthropic-Rider` (`asupersync/Cargo.toml:23-26 @ 22b64e628`).
- Toolchain `nightly-2026-08-31` (`rust-toolchain.toml:7`).
- Default features build on stable ≥ 1.95. Only `?` on `Outcome` needs nightly (`README.md:899-912`).
- Default features: `proc-macros`, `nightly-outcome-try`, `runtime-core`, `native-runtime`, `process` and `service-protocols` (`Cargo.toml:143`).
  - `service-protocols` turns on `full-runtime`, which includes `full-governance`, which pulls in the three companion crates (`Cargo.toml:197-208`).
- Tokio enters only through `benchmark-adapters` (`Cargo.toml:475-477`).
- The `sqlite` feature pulls in **C rusqlite** (`Cargo.toml:385`).
- Source size: `src/` is about 2.89 M lines of `.rs`.
- Tracker (`.beads/issues.jsonl`, snapshot 2026-11-27 01:52): 722 open, 206 in progress, 31 blocked, 11,678 closed; 90 P0 items open or in progress.

**Maturity** (README-CLAIM):
- "⚠️ Experimental, pre-1.0; used in production by the author's own projects, no known independent production user" (`README.md:549`).
- On production readiness: "Not in the sense tokio is" (`README.md:3235-3262`).
- Spawn+join costs 4.4–10.7 µs, 12–23× tokio (`README.md:1232`).

### 1.2 Unreleased since v0.7.0 (FACT, `git log v0.7.0..HEAD`)

The 231 commits fall into these areas:
- **Fixes (counted by subject prefix).** runtime 15, atp 15, lab 9, browser 9, mysql 8, postgres 7, cx 6.
- **Features (counted by subject prefix).** http2 6, http 6, supervision 3.
- **CHANGELOG `[Unreleased]` additions** (`CHANGELOG.md:111-244`):
  - `JoinSet::join_next_cancellable`;
  - a DNS resolver for `Http2Client`;
  - transaction callbacks that borrow caller state on all three DB backends (`with_sqlite_transaction_with_state`, …);
  - `TransactionReplaySafety`;
  - many PostgreSQL, MySQL and SQLite cancellation fixes.
- **Runtime and lifecycle fixes that matter downstream:**
  - `bafdd9972` (11-23): owned child regions now inherit the caller's services;
  - `b986efbe2` (11-26): deferred cancel wakeups are published only after unlocking;
  - `5435609e8`: `scoped_cpu` admission wakes on panic or drain;
  - `a598dd19a`: masked cleanup can park until an external wake;
  - `9c64d5d89`, `12916d973`, `ebd6c3da5`: current-thread shutdown and drain;
  - `6d9584f76`, `a2805407c`, `d2ecfed6a`: region finalizer admission;
  - supervision: restarting and stopping owned child generations (`045c2ad78`, `035bf4c59`).

**Consequence (INFERENCE).** Shutdown, drain and finalizer semantics are still moving week to week. A 0.7.1 or 0.8.0
carrying these fixes is likely soon, so plan a monthly bump review (GATE-PIN-BUMP, §4.6). Never pin an untagged main
revision in the product closure.

### 1.3 What a downstream app observes, 0.5.0 → 0.6.x → 0.7.0 → HEAD

All FACT, `asupersync/CHANGELOG.md @ 22b64e628`, except the last column.

| Area | 0.5.0 | Change | Where | What FrankenDeathcare does (INFERENCE) |
|---|---|---|---|---|
| `Cx` and capability types | `Cx<Caps>`, `CapSet<SPAWN,TIME,RANDOM,IO,REMOTE>` | Unchanged shape. `cap::All`/`cap::None` at `src/cx/cap.rs:85-102`; `restrict::<NewCaps>()` at `src/cx/cx.rs:1621`; `with_ambient` at `src/cx/io_gate.rs:112` | — | Kernels take no `Cx`. Runtime regions get narrowed `Cx` rows (§4.4). |
| Child regions | `open_child_region` on `Cx<cap::None>` returned `Cx<cap::All>` | **0.6.0:** `ChildRegionOpening<Caps>`/`ChildRegion<Caps>` keep the opener's caps. A `compile_fail` doctest guards it. | `CHANGELOG.md:771-786`; `src/cx/cx.rs:5000-5060`, `src/cx/child_region.rs:187,298` | No longer an escalation. Keep a cheap lint anyway. |
| Child-region services | — | **0.7.0 defect.** The opened principal kept only RemoteCap and the blocking pool, and silently dropped the scoped registry, IoCap, evidence sink, macaroon, shared HTTP client and pressure override. Fixed on main only. | `git show bafdd9972` (2026-11-23; `git tag --contains` is empty) | At 0.7.0, pass service handles explicitly and never rely on inheritance. Test it in INT-AS-SEC-001(f). |
| I/O capability | I/O entry points without a `Cx` ignored capabilities | **0.6.0:** TCP, UDP, Unix sockets, DNS, `fs`, `File::open`, `process::Command::spawn`, signals and the HTTP client now refuse with `PermissionDenied`/`IoCapabilityDenied` `[ASUP-E009]` when the task lacks IO | `CHANGELOG.md:1002-1020` | Kernel and gym-scoring regions without IO cannot reach the disk or network. This is the exfiltration control for agent-supplied code. |
| Budget | `Budget{deadline, poll_quota, cost_quota, priority}`, `meet` | **0.6.0:** production enforces poll quotas (`CancelKind::PollQuota`). Deadlines are armed per task and cancel parked waits. Deadlines are instants on the runtime clock, so use `tightened_by_timeout`. Cleanup budgets remain advisory. | `src/types/budget.rs:177-187, 399, 592`; `CHANGELOG.md:980-1000, 1045-1069` | Gym fairness budgets use `cost_quota` (simulated steps). Wall deadlines are only an envelope. |
| Obligations | `SendPermit, Ack, Lease, IoOp, SemaphorePermit, Transaction` | Unchanged kinds. Leak response `Panic/Log/Silent/Recover`. Typestate `ObligationToken<K>` is invisible to the oracles. | `src/record/obligation.rs:56`; `src/runtime/config.rs:1379`; `src/obligation/graded.rs:875` | Durable domain obligations sit on top (§4.4). |
| Cancellation | request → drain → finalize; cooperative | Same protocol. `CancelKind` has 11 variants (`src/types/cancel.rs:273`). **0.6.0:** adaptive cancel streak is opt-in (fixed 16). A race drains whatever its losers spawned. **0.7.0:** masked-poll combinators no longer self-wake. | `CHANGELOG.md:1022-1043`; `:300-310` | Kernels poll an explicit checkpoint closure. A non-cooperative loop is never bounded. |
| LabRuntime / DPOR | seed, virtual time, chaos, DPOR with Foata dedup | **0.7.0:** task-causal DPOR guidance; exact causality for Notify, Semaphore, OnceCell, RwLock and Barrier; incomplete traces are rejected. **HEAD:** captured Pending/Ready boundaries enforced in replay. Still **12 of 24** oracles fed (`README.md:358-364`; bead `asupersync-52hxjz` open). | `src/lab/config.rs:123`, `src/lab/runtime.rs:2416`, `src/lab/explorer.rs:110,529,809` | Use the lab for daemon and protocol tests. Only fed oracles count as evidence. A trace fingerprint is only valid **within one asupersync version**. |
| Supervision (Spork) | `RestartPolicy::{OneForOne, OneForAll, RestForOne}`, `CompiledSupervisor` | **0.6.0:** `ManagedSupervisorReport.restart_storm_detected`. **HEAD:** owned child generations can be restarted and stopped. | `src/supervision.rs:193, 382-400, 1112`; `src/app.rs:2559` | One AppSpec for `fdcared`. A ledger writer is never silently restarted. |
| ATP / QUIC / RaptorQ | ATP over TCP or QUIC; RFC 6330 RaptorQ | **0.6.0:** durable sender/receiver journaling; plaintext TCP refused off loopback; QUIC protected close. **0.6.2:** opt-in QUIC resume (Unix receiver; at most 4,096 × 256 KiB). **0.7.0:** ATP v2 graph and manifest commitments. README: "production WAN reliability remain[s] open" (`README.md:1533`). | `CHANGELOG.md:384-450`, `:270-288` (v0.6.0 block) | Not needed at M0. Multi-location sync is a later topic. |
| Macaroon authz | `MacaroonToken`, `MacaroonKeyRing` | **0.6.0:** a zero signature with no retired key is rejected (`43aca3a0d`); protected third-party delegation (`add_protected_third_party_caveat`, XChaCha20-Poly1305). Legacy third-party caveats can still be stripped by the third party. Open LOW items: L2 (65 caveats serialize but do not parse), L3, L5, L6 (`SecurityConfig` `Debug` prints the key seed). `with_spawn_authorization_key` is checked only by `create_task_with_auth`. | `src/cx/macaroon.rs:585,661,872,931`; `CHANGELOG.md:497-519, 638-675` | Use only first-party caveats for service tokens. **Never model legal authority** (authorising agent, right of disposition) as a runtime macaroon. It is a domain fact with evidence. |
| Root drain | — | Open: `drain_root_region` can report `Quiescent` while a parked cancel batch is unpublished (`asupersync-wcc1f5`) | `CHANGELOG.md:665-670` | Check `is_quiescent()` before writing any "closed" record. |
| Wasm defaults | defaults lacked `native-runtime` | **0.6.0:** wasm32 builds need `default-features = false` | `CHANGELOG.md:786-803` | Only matters for a future browser family portal. |
| `UnwindSafe` | — | 0.6.0 and 0.7.0 each removed it from several types (nine in 0.7.0) | `CHANGELOG.md:254-270` | Wrap in `AssertUnwindSafe` where `catch_unwind` is used. |

### 1.4 API anchors at HEAD (FACT, `asupersync @ 22b64e628`)

| API | Anchor |
|---|---|
| `CapSet`, `cap::All`, `cap::None`, `SubsetOf` | `src/cx/cap.rs:85, 99, 102, 279` |
| `Cx::restrict`, `push_restriction`, `checkpoint`, `now`, `masked`, `random_u64`, `open_child_region` | `src/cx/cx.rs:1621, 1244, 3023, 3369, 3605, 3938, 5027` |
| `Cx::scoped_cpu(worker_cap, f)` (scoped OS threads; refuses beyond the cap) | `src/cx/scoped_cpu.rs:362` |
| `Budget` struct, `INFINITE`, `tightened_by_timeout`, `meet` | `src/types/budget.rs:177, 222, 399, 592` |
| `CancelKind` | `src/types/cancel.rs:273` |
| `ObligationKind`, `ObligationLeakResponse`, `ObligationToken<K>` | `src/record/obligation.rs:56`; `src/runtime/config.rs:1379`; `src/obligation/graded.rs:875` |
| `SupervisionStrategy`, `RestartPolicy`, `CompiledSupervisor`, `AppSpecV1` | `src/supervision.rs:193, 382, 1112`; `src/app.rs:2559` |
| `LabConfig`, `LabRuntime`, `ExplorerConfig`, `ScheduleExplorer`, `DporExplorer` | `src/lab/config.rs:123`; `src/lab/runtime.rs:2416`; `src/lab/explorer.rs:110, 529, 809` |
| `MacaroonKeyRing`, `MacaroonToken`, `add_third_party_caveat`, `add_protected_third_party_caveat` | `src/cx/macaroon.rs:585, 661, 872, 931` |

### 1.5 Companion crates: franken-evidence, franken-decision, franken-kernel (FACT, `asupersync @ 22b64e628`)

| Crate (0.7.0) | Dependencies | Public API (anchor) | Notes |
|---|---|---|---|
| `franken-evidence` | serde, serde_json | `EvidenceLedger` (`franken_evidence/src/lib.rs:62-98`). Fields `ts_unix_ms`, `component`, `action`, `posterior: Vec<f64>`, `expected_loss_by_action: BTreeMap`, `chosen_expected_loss`, `calibration_score`, `fallback_active`, `top_features`, serialised with short keys `ts,c,a,p,el,cel,cal,fb,tf`. `validate()` at `:316` checks that the posterior sums to ≈1 within 1e-6. `EvidenceLedgerBuilder` at `:457`. `render::{level0, level0_ansi, level1, level1_plain, level2, html, markdown}` (`render.rs:69, 85, 106, 172, 272, 568, 730`). `export::{RotationClock, WallClock, JsonlExporter, ExporterConfig, read_jsonl}` (`export.rs:58, 68, 88, 100, 275`). | The wall-clock `ts` and f64 posteriors make it **non-canonical** for golden hashes. Inject a `RotationClock`. |
| `franken-decision` | franken-kernel, franken-evidence, serde, serde_json, toml | `LossMatrix` (`lib.rs:247`; `expected_loss`, `bayes_action`); `Posterior` (`:418`; `bayesian_update`, `entropy`, `map_state`); `FallbackPolicy` (`:537`; `should_fallback(calibration, e_process, ci_width)`); trait `DecisionContract` (`:679-719`: `name`, `state_space`, `action_set`, `loss_matrix`, `update_posterior`, `choose_action`, `fallback_action`, `fallback_policy`); `DecisionAuditEntry` (`:731-752`) with `to_evidence_ledger` (`:800`); `DecisionOutcome` (`:856`); `EvalContext` (`:880`); `evaluate` (`:916`) | Fits deathcare "agent proposes, human authorises" decisions, such as the GPL-quote strategy or preneed-trust investment selection. |
| `franken-kernel` | serde, serde_json | `TraceId` (`:70`), `DecisionId` (`:186`), `PolicyId` (`:296`), `SchemaVersion` (`:350`), plus its **own** `Budget` (`:418`), `CapabilitySet` (`:479`), `NoCaps` (`:494`) and `Cx<'a, C>` (`:528`) | A third `Cx` type, distinct from `asupersync::Cx`. Never import it. Use only the id and version types if anything. |

- FACT: `git log v0.5.0..HEAD -- <crate>/src` returns **0 commits** for all three. The APIs mining relied on at 0.5.0 are byte-identical at 0.7.0.
- Types are still **distinct per minor version**. Exchange with any 0.5.0 process, such as FA, must go through the JSONL serde form, never through Rust types.
- REC: confine all three to `fdcare-decide`. A separate `fdcare-evidence` crate (no serde, S0) owns the canonical, schema-compatible types and deterministic hashing. `fdcare-decide` is the only round-trip-tested converter and renderer (the mining §27.5 pattern).

### 1.6 What the newest sibling plans pin, and why (FACT)

| Sibling | Pin | Where | Stated reason |
|---|---|---|---|
| franken_forestry (mtime 11-27 23:18) | `=0.7.0`, one package id, owned by `fforest-runtime`; kernels never see `Cx` | `franken_forestry/planning/PLAN_SPINE.md:69, 140, 186` | Brenner verdict B1 (INV-CX-1…4) |
| franken_pipelines (mtime 11-28 11:02) | FD-AS-00 crates.io `=0.7.0`, checksum `dd9be531…7bf2`; a five-clause "one-Cx rule"; satellites for fastmcp (0.6.2), FA (0.5.0) and simbridge (path) | `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md:11456, 11471-11505`; GATE-PIN-BUMP `:11507-11530` | fsqlite HEAD, ftui 0.11.1 and the numerics crates are on 0.7.0. It expects about 19–26 Cx-breaking bumps at ≤ 1 agent-day each. |
| franken_railroads (mtime 11-28 12:44) | FD-01 asupersync `=0.7.0` (registry; tag `d6364ac476`) in `forl-runtime` | `COMPREHENSIVE_PLAN_FOR_FRANKEN_RAILROADS.md:13238, 13477` | Anchors cite `asupersync@v0.7.0` `scoped_cpu` and `map_reduce` |
| franken_oil_refining (mtime 11-28 11:30) | CLI `forl` main workspace `=0.7.0` | `COMPREHENSIVE_PLAN_FOR_FRANKEN_OIL_REFINING.md:9563` | R4: the 0.6.0 security and behaviour fixes |
| franken_chemistry | "One asupersync package id per workspace (0.7.0), proven on every CI run" | `franken_chemistry/planning/PLAN_SPINE.md:158-159` | Its upstream ask UA-19 asks fastmcp, frankensearch and fgdb to move to 0.7.0 |
| franken_mining (git `f3134cb2`) | Plan text `=0.5.0` (§27.5, §31.4). **Code `asupersync_pin = "=0.6.2"`** with `[patch.crates-io]` to rev `a5d23e8dd` (tag v0.6.2) | plan `:5945-5976, 6342-6363, 7022-7050`; `Cargo.toml:77, 84-87`; `franken-stack.lock:12-18`; `Cargo.lock:99` | It linked fsqlite 0.5.1, which requires `^0.6.2` (commit `021a58e6`). No `fmine-*` crate names asupersync directly. |
| franken_robotics | Path `../asupersync`, lock at 0.7.0 | `franken_robotics/Cargo.toml:30 @ 6d5ca4a9` | Follows main by path |
| franken_distributor | No asupersync in the main closure. Toolchain **stable 1.99.0**. A spike pins `=0.6.2`. | `franken_distributor/rust-toolchain.toml`; `spikes/stack-admission/conformance/Cargo.toml:10 @ 02222df` | A synchronous OS of record so far |

INFERENCE on why 0.7.0 is right for FrankenDeathcare:
1. Every published sibling crate a deathcare M0 closure links can resolve to 0.7.0: fsqlite by git rev, ftui 0.11.1, and fsci/fp/fnx with asupersync features off.
2. 0.5.0 carries the defects in §1.3.
3. 0.7.0 is API-compatible with 0.6.2, so the eventual satellite moves are cheap.

### 1.7 Corrections to the accelerators

All FACT. I re-read each item at the HEADs in §2.

| Claim | Source | Status now |
|---|---|---|
| "`franken_mining/Cargo.lock` contains no asupersync … the `=0.5.0` pin has never been linked" | forestry R5 §0.2, §2.9; oil R4 §2.7 | **Superseded.** At `f3134cb2` the lock contains asupersync **0.6.2** (git `a5d23e8dd`), pulled by the `fsqlite*` 0.5.1 crates. The workspace metadata says `=0.6.2`. |
| "On the production runtime, budgets are advisory" | railroads R4 §1.2 | **Outdated since 0.6.0.** Poll quotas and deadlines are enforced; only cleanup budgets are advisory (`CHANGELOG.md:980-1069`). |
| asupersync "working tree `v0.7.0-197-g9c64d5d89`" | forestry R5 §0.1 | HEAD is now `v0.7.0-231-g22b64e628`, 34 commits later, including service inheritance for child regions. |
| fastmcp `=0.13.0` pins `=0.5.0`; ftui `=0.9.0` on 0.5.0 | mining plan §27.5 | fastmcp **0.14.0 pins `=0.6.2`** (`fastmcp_rust/Cargo.toml:44 @ 83e91863`). ftui **0.11.1 takes `^0.7.0`, optional** (`frankentui/crates/ftui-runtime/Cargo.toml:82 @ 0cfce8dd`). |
| Lab oracle census: "8 of 24" | bead `asupersync-52hxjz` title | The README says **12 of 24** are fed (`README.md:358-364`). The bead is still open. |
| franken_markdown: "Subprocess later" | forestry R5 table | Its library has asupersync only behind the `batch` feature (`franken_markdown/Cargo.toml:119, 145 @ 3f490dbd`). With default features off it can be **consumed** with no runtime. |
| frankenscipy "PIN, asupersync features off" | forestry R5 | Correct, but fsci-special/linalg/spatial/cluster/ndimage need **nightly** (`#![feature(portable_simd)]` at `frankenscipy/crates/fsci-special/src/lib.rs:1 @ f16c708bc`). fsci-stats depends on fsci-special. |
| FSS, frankengit and franken_threed on 0.5.0 | forestry R5 §2.8 | Confirmed. |

---

## 2. Suite inventory

All entries are FACT unless marked. HEADs are as of 2026-11-28, from `git log -1`. "Lock" is the asupersync versions found in
the repo's `Cargo.lock`. Maturity paraphrases the README's own status text, at the README line cited.

Posture codes (from mining §27):
- **C**: Consume, an exact pin in the main closure;
- **S**: Subprocess or satellite workspace;
- **L**: Lift;
- **O**: Oracle, dev or lab only;
- **P**: Pattern, copy the design, not the code;
- **D**: Data, sealed artefacts imported with provenance;
- **X**: avoid for now.

### 2.1 Requested repos

| # | Repo | HEAD | Crates / version (crates.io) | Toolchain | asupersync: manifest → lock | Maturity (README) | Licence | Deathcare use | Posture → confinement |
|---|---|---|---|---|---|---|---|---|---|
| 1 | asupersync | `22b64e628` 11-27 | 10 crates at 0.7.0 (yes) | nightly-2026-08-31 | — → 0.7.0 | Experimental, pre-1.0 (`README.md:549`) | Rider | Runtime, supervision, lab | **C `=0.7.0`** → `fdcare-runtime` (+ the Cx list in §4.4) |
| 2 | frankensqlite | `17176dfe4` 11-28 (`v0.5.1-605`) | `fsqlite*`, 27 crates at 0.5.1 (yes; **0.5.1 requires asupersync ^0.6.2**) | nightly-2026-08-31 | `0.7.0`, default-features off (`Cargo.toml:216`) → 0.7.0 at HEAD | Hybrid. Live compat pager; native/ECS partial; the CLI is a small shell (`README.md:25-27, 198-202`). FTS5, JSON1, R-tree/geopoly and ICU are live; built-in page encryption (`:69-71`). | Rider (`license-file`) | Projection store: cases, contracts, plots, inventory; FTS5 over notes; R-tree over plot polygons | **C by git rev ≥ `2fd94f0f7`** ("align asupersync with the 0.7.0 suite runtime", 11-27) → `fdcare-projection` only; never authority |
| 3 | frankengraphdb | `2be9e1312` 11-25 (no release tags) | `fgdb-*`, 31 crates at 0.0.1 (not on crates.io) | nightly-2026-08-31 | git `3d0151aec` labelled `=0.6.0` (really `v0.5.0-2983`, pre-tag) → 0.6.0 | README is written "as if the entire design … is fully realized" (`README.md:25`) | Rider | Kinship and right-of-disposition graph; ownership and title chains for plots | **X at M0.** At M2+, optional S projection through a bridge; KILL → fsqlite tables plus in-memory fnx |
| 4 | frankensearch | `59e8cb14` 11-28 | facade `frankensearch` 0.8.0, `frankensearch-fsfs` 1.13.0 (yes) | nightly-2026-08-31 | `0.6.2` (`Cargo.toml:72`) → 0.6.2; **`ort` via fastembed** in fsfs default features (`crates/frankensearch-fsfs/Cargo.toml:14, 20`) | Ops crate experimental (`README.md:1086`); latency receipts p50 0.40 ms (`:1489`) | Rider | Search over case files, obituaries, contracts, correspondence | **S**: `fsfs`, lexical-only build → `fdcare-retrieve` (sans-I/O). KILL → fsqlite FTS5. |
| 5 | fastmcp_rust | `83e91863` 11-22 (`v0.14.0`) | `fastmcp-rust` 0.14.0. **The crates.io name `fastmcp` is an unrelated project (0.0.0).** | **nightly-2026-08-25**; `rust-version = "1.100"` | `=0.6.2` (`Cargo.toml:44`) → 0.6.2 | "MCP 2026-07-28 support is under implementation and remains unverified" (`README.md:22`) | Rider + MIT file | Agent tool surface (MCP) | **S satellite workspace `fdcare-mcp`** ↔ `fdcared` socket. KILL → hand-written stdio JSON-RPC. |
| 6 | frankentui | `0cfce8dd` 11-28 (`v0.11.1-14`) | `ftui*`, 20 crates at 0.11.1 (yes) | nightly-2026-08-31 | `0.7.0`, optional, feature `asupersync-executor` (`crates/ftui-runtime/Cargo.toml:57, 82`) → 0.7.0 | Status badge "WIP" (`README.md:18`). Telemetry feature pulls opentelemetry, reqwest and tokio. `ftui-simd` is nightly-only (optional). | Rider | Operator console: case board, removal dispatch, gym runs | **C `=0.11.1`**, telemetry and simd off → `fdcare-tui`. KILL → CLI only. |
| 7 | franken_markdown | `3f490dbd` 11-27 (`v0.9.0-42`) | `franken_markdown` 0.9.0 (yes); bins `fmd`, `fmd-lsp` | nightly-2026-08-31 (`rust-version 1.88`) | `0.6.2`, optional, only via `batch` (`Cargo.toml:119, 145`) → 0.6.2 | Honest "Limitations" section (`README.md:1244`); HTML, PDF, SVG | Rider | Statements of goods and services, GPL, contract summaries, board packs | **C `=0.9.0`, `default-features = false`** (no `cli`, no `batch`) → `fdcare-report`; or S `fmd` |
| 8 | frankenmermaid | `8008746f` 11-27 (`v0.6.1-96`, preparing 0.7.0) | `fm-*`, 9 crates at 0.7.0. **Not on crates.io; the crates.io `fm-cli` is unrelated.** | nightly-2026-08-31 | none | 32 diagram types (`README.md:58`). `highs` (C++/CMake) and `webgpu` are opt-in, off by default. | Rider | Process maps, org charts, trust-flow diagrams in reports | **C by git rev**, default features → `fdcare-report` |
| 9 | frankenscipy | `f16c708bc` 11-28 (`v0.5.1-112`; ws 0.5.2) | `fsci-*` at 0.5.1 (yes; no asupersync in published `fsci-stats`) | nightly-2026-08-31; **portable_simd in special, linalg, spatial, cluster, ndimage** | `0.7.0`, only in fsci-conformance (`Cargo.toml:55`) → 0.7.0 | Pre-1.0, CPU only. Cargo says `license = "MIT"` but the LICENSE file has the rider. | Rider (Cargo metadata mismatch) | Mortality and volume forecasting, survival models, optimisation (staffing, pricing), interpolation | **C `=0.5.1`**, default off → `fdcare-numerics` |
| 10 | frankenpandas | `472ee911e` 11-27 (`v0.7.1-20`) | `fp-*` at 0.7.1 (yes) | nightly-2026-08-31; **`fp-frame` is portable_simd** | `0.7.0`, optional (`crates/fp-runtime/Cargo.toml:20`) → 0.7.0. **`fp-io` pulls arrow, parquet and rusqlite**; `fp-python` pulls pyo3. | No decimal dtype; Python bindings not drop-in (`README.md:1795`) | Rider | Analytics tables (call volumes, case mix), never money | **C `fp-frame`, `fp-columnar`, `fp-types` `=0.7.1`, no `fp-io`** → `fdcare-analytics` (reports and tooling only) |
| 11 | franken_numpy | `9e586244` 11-27 (`v0.6.0-25`) | `fnp-*` at 0.6.0 (yes) | nightly-2026-08-31; fnp-ufunc and fnp-linalg are portable_simd | `=0.7.0`, optional (`Cargo.toml:50`) → 0.7.0 | 499/499 `numpy.__all__` names claimed; Philox is 4x64 | Rider | RNG known-answer cross-checks; `.npy` interchange | **O** → `fdcare-lab` (dev-dependency only) |
| 12 | frankenjax | `fa93fb77` 10-26 (**no tags**) | `fj-*` at 0.1.0. **Not published; crates.io `fj-core` is Fornjot (0.49.0).** | nightly-2026-08-31 | `0.5.0` (`crates/fj-runtime/Cargo.toml:14`) → 0.5.0 | "reference implementation … not a replacement for JAX in production" (`README.md:53`) | Rider (Cargo says MIT) | Gradients for calibration, if ever needed | **X** (0.5.0 universe; name collision). Use finite differences or fsci-opt. |
| 13 | frankensympy | `37bcbb61` 11-27 (no tags) | `fsym-*`, 29 crates at 0.1.0 (not on crates.io) | **nightly-2026-08-20** | path `../asupersync` (`Cargo.toml:99`) → lock 0.6.0 (stale against the path at 0.7.0+) | "implementation in progress, pre-certification" (`README.md:6`) | Rider | Closed forms: preneed trust accretion, annuity and insurance actuarial formulas, LaTeX | **O / build-time only** → `fdcare-derive` (`fsym-core` only); never at runtime |
| 14 | franken_networkx | `16d42659c` 11-26 (`v0.4.1-126`) | `fnx-*` at 0.4.1 (yes; **published `fnx-runtime` 0.4.1 caps asupersync `<0.7`**, optional) | nightly-2026-08-31 | `>=0.3.4, <0.8`, optional at HEAD (`crates/fnx-runtime/Cargo.toml:19`) → 0.7.0 | Honest throughput caveats (`README.md:86`) | Rider | Removal and transfer routing between locations, crematories and cemeteries; referral networks; hospice and hospital source graph | **C `fnx-classes`/`fnx-algorithms` `=0.4.1`, no asupersync feature** → `fdcare-network` |
| 15 | frankenredis | `4152abce8` 11-28 (`v0.3.0-43`) | `fr-*` at 0.3.0 (prefix shared with franken_remote) | nightly-2026-08-31 | none | "Is FrankenRedis production-ready? No." (`README.md:1842-1844`) | Rider | None | **X** |
| 16 | franken_ocr | `8af3e325` 11-08 (`v0.10.0-1`) | `franken-ocr` 0.10.0 (yes); bin `focr` | **nightly-2026-08-25** | `0.5.0`, optional (`Cargo.toml:57`) plus `[patch] path ../asupersync` (`:225`) → lock 0.5.0 | Badge "working". Unlimited-OCR default; GOT-OCR2 (tables and forms); aggregate CER 0.193 on its 20-page corpus. **`trocr` handwriting: "planned … registered descriptors only"** (`README.md:704`). | Rider; weights MIT (Baidu) | Death certificates, permits, preneed contracts, deeds, GPLs. **Handwritten burial registers are not covered.** | **S worker `focr --robot`** → `fdcare-ocr-worker` (sans-I/O client) |
| 17 | franken_whisper | `7505ac34` 11-25 (`v0.12.1`) | `franken_whisper` 0.12.1 (**crates.io max 0.8.0**); bins `fw`, `franken_whisper` | nightly-2026-08-31; portable_simd in lib | `=0.5.0` (`Cargo.toml:98`) → 0.5.0 | In-process pure-Rust Whisper; native Sortformer diarisation for **up to 4 speakers** (`README.md:88`); robot NDJSON | Rider | First-call intake transcription and diarisation; arrangement-conference notes | **S worker `fw … --json`** → `fdcare-asr-worker` |
| 18 | frankentts | `548ca6b5` 11-21 (`v0.1.12`) | `ftts-*` at 0.1.12 (`ftts-core` on crates.io, **requires asupersync ^0.7.0**) | **nightly-2026-07-05** | `0.7.0` → 0.7.0 | Qwen3-TTS 0.6B; zero-shot voice cloning; "faster than real time" (`README.md:113`) | Rider | IVR prompts and reminders (M2+) | **S, deferred.** Policy: never clone a decedent's or family member's voice. |
| 19 | franken_nlp | `583cb0ac` 11-27 (no tags) | `franken_nlp` 0.1.0; bin `fnlp` | nightly-2026-08-31 | git `362dc5b17` (`v0.3.10-84`) → **two 0.3.10 copies** (git and registry) | README in target-state tense (`README.md:19`); one model, Nanbeige4.2-3B | Rider | Clause extraction, obituary drafting (later) | **X at M0**; later O or S |
| 20 | franken_agent_detection | `d42184d` 11-27 (`v0.4.1-15`) | `franken-agent-detection` 0.4.1 (yes) | nightly-2026-08-31 | `0.6.2`, optional → 0.6.2 | Library; honest "Limitations" section | **Plain MIT** | Gym harness provenance: which agent CLI produced a run | **O**, dev tooling only |
| 21 | franken_drone_geometry_reconstruction | `db45703` 10-26 (no tags) | `fdgr-*`, 33 crates at 0.0.1 | nightly-2026-08-31; `rust-version 1.100` | none | "does not yet claim": bundle adjustment, triangulation, mesh, … (`README.md:199-215`) | Rider | Cemetery survey: plot inventory and encroachments | **X.** P for its custody/evidence boundary; **D** for imported external orthomosaics |
| 22 | franken_threed | `49387e1` 11-27 (no tags) | `f3d-*`, 4 crates at 0.1.0 | nightly-2026-08-31 | `=0.5.0` (`crates/f3d-runtime/Cargo.toml:28`) → 0.5.0 | "Phase 0/1 … no speedup has been measured" (`README.md:27-29`) | Rider (Cargo says MIT) | 3-D cemetery viewer | **X** |
| 23 | franken_surveillance_system (FSS) | `130144e84` 11-27 | `fss-*`, 27 crates at 0.0.1 | nightly-2026-08-31 | `=0.5.0` (5 crates) → 0.5.0 | "unqualified reference implementation" (`README.md:9, 19`) | Rider | — | **P**: the nine-state knowledge vocabulary (`docs/AGENT_OPERATING_MODEL.md:398-413`); distinct packet, authority, cognition and effect planes (`README.md:277`); `SituationCapsule` and `AgentRequestEnvelope` (`:282-309`); anchors (`docs/ONE_VERSION_UNIVERSE.md`) |
| 24 | franken_trends | `c767d8a` 11-26 (25 commits, no tags) | `franken-trends*` 0.1.0 (not on crates.io) | none (rust-version 1.85) | none; `ureq` + rustls | "Early development" (`README.md:207-210`); undocumented Google endpoints | `license = "MIT"`, **no LICENSE file** | Local demand signals ("funeral home near me", "cremation cost" by DMA) | **S harvest satellite + D sealed panels** → `fdcare-harvest` |
| 25 | frankenfs | `b6a604b63` 11-27 (`v0.2.0-3935`) | `ffs-*`, 24 crates | nightly-2026-08-31 | `0.7.0` (`Cargo.toml:132`) → 0.7.0 | "All profiles remain experimental" (`README.md:31`) | Rider | None | **X** |
| 26 | frankengit | `4c56187b` 11-28 | `fgit-*`, 48 crates at 0.0.1 | nightly-2026-08-31 | `0.5.0` (`Cargo.toml:29`) → 0.5.0 | "not yet a general-purpose Git server" (`README.md:5`) | Rider | None | **X** |
| 27 | franken_engine | `95a9da85a` 11-27 (`v0.2.0-3503`) | `frankenengine-*` | **nightly-2026-09-21** | → 0.5.0; lock also has arrow and parquet (via `fp-io` 0.2.0) | "research-grade infrastructure, not a packaged product" (`README.md:36`) | Rider | None | **X** |
| 28 | franken_node | `e3c1504b0` 11-27 (`v0.2.0-896`) | `franken-node` 0.2.0 | **nightly-2026-09-21** | `0.7.0`, optional → **0.3.10, 0.6.2 and 0.7.0** (through fsqlite 0.1.19 and sqlmodel 0.6.0) | "pre-1.0" (`README.md:32`) | Rider | None | **X** (cautionary example of three runtimes in one lock) |
| 29 | frankenlife | `535108d` 11-28 (no tags) | `flife-*`, 14 crates at 0.0.1 | nightly-2026-08-31 | git `a5d23e8dd` (v0.6.2) → 0.6.2 | Foundations FL-001 to FL-013+; a headless ecology runs (`README.md:43-52`) | Rider | — | **P**: session owner, command book, checkpoint and fork for long-horizon twin runs |
| 30 | FrankenCA | `bae80b0` 11-04 | **no Cargo.toml**: a JS/WebGL cellular-automata app ("Smeared Life", bun) | — | none | Experimental (`README.md:1`) | Rider | None | **X** (not Rust) |
| 31 | franken_overlap | `4a9b438` 11-24 (no tags) | `fo-*` and `franken-overlap`, 6 crates at 0.1.0 | nightly-2026-08-31 | none. reqwest and tokio come only via `fo-corpus` | "promising and testable, not yet benchmark-proven" (`README.md:68`); covers edition comparison and OCR/historical-text alignment | Rider | Redlining signed vs template preneed contracts; GPL version lineage; aligning OCR output with registers | **M1: C `fo-core` by git rev** (prove the closure excludes `fo-corpus`) → `fdcare-provenance`; otherwise P |
| 32 | franken_remote | `3b7c333d` 11-22 (`v0.1.0-146`) | `fr-*`, 14 crates | nightly-2026-08-31 | git `0f955f9d8` labelled `=0.6.2` (really `v0.6.2-384`) → 0.6.2 | "early … not qualified for general use" (`README.md:5`) | Rider | None | **X** |
| 33 | franken_doppler_finder | `a31f2a9` 11-27 (no tags) | `fdop-*`, 5 crates at 0.1.0 | nightly-2026-08-31 | `0.6.2` → **0.5.0 and 0.6.2**; lock also has arrow, parquet and rusqlite (via fp-io 0.6.0) | "alpha · 1 real case validated" (`README.md:5, 41`) | Rider | None | **X** (its bench protocol is a P) |
| 34 | frankensim | `1db0c11699` 11-28 (no tags; 20,967 commits) | `fs-*`, 195 crates at 0.0.1 | **nightly-2026-07-06** (rustc 1.99.0-nightly); `generic_const_exprs` | path `../asupersync` (`Cargo.toml:201`; crates use `../../../asupersync`) → **0.7.0 (path) and 0.6.2** (via fsqlite 0.5.1) | Covered by another report | Rider | Physics: covered elsewhere | **L only, or X.** GATE-FSIM-RECONV is not met (toolchain, two runtimes, path deps). |

### 2.2 Extra siblings that matter to deathcare

| Repo | HEAD | Key facts | Deathcare posture |
|---|---|---|---|
| franken_accounting (FA) | `a9b50b3e` 11-28 | 31 `fa-*` crates at 0.0.1, including `fa-escrow`, `fa-docket`, `fa-mcp` and `fad`. asupersync git `78b64636e` `=0.5.0` (`Cargo.toml:64`). fastmcp-rust `=0.12.0` at rev `1fd4b6c4` with a patch (`:85`). README "Verified at 46e48c36102d (2026-11-23): RED". Substrate is fgdb. | **S**: `fa`/`fad` → `fdcare-fa-bridge` (sans-I/O) plus `fdcare-service`. Preneed trust and merchandise-trust ledgers, revenue recognition. OPEN: does `fa-escrow` fit statutory preneed trusts? |
| frankentorch | `ca6b730a` 11-27 | `ft-*` 0.1.0, asupersync `0.7.0` (`Cargo.toml:53`); no tags; not on crates.io | X at M0; later O for learned surrogates |
| franken_lean | `99f7b851f` 11-28 | `fln-*` 0.0.0; path `../asupersync` with `slim-runtime-profile`; lock 0.6.2 | X (formal anchors later) |
| franken_robotics | `6d5ca4a9` 11-28 | Gym spec (Cortex, VecEnv, Arena); path asupersync, lock 0.7.0 | **P**: gym episode and arena rules |
| franken_chemistry | plan only | Gym B3 design; single Cx owner (INV-SUB-04); RULE 1.1 envelopes | **P** |
| franken_distributor | `02222df` 11-28 | OS-of-record walking skeleton, `fdis-*`, **stable 1.99.0**, `license = "MIT"`, no LICENSE file | **P**: the closest analogue (money, evidence log, synthetic world) |
| franken_alignment | `d0d1628b` 11-27 | "Evidence-carrying control for powerful, potentially untrusted agents"; **floating `channel = "nightly"`** | **P** for gym governance; never link (floating toolchain) |
| mcp_agent_mail_rust / beads_rust | `a6f3a33f` / `0dcfa2bd` | asupersync 0.5.0 (git `2946438a5`) / both 0.5.0 and 0.6.2 | Dev coordination only, never in the product closure |
| fastapi_rust / sqlmodel_rust | `acd6a49` / `62a644b` | 0.6.0 on asupersync 0.7.0, licence **MIT OR Apache-2.0** / 0.6.0 on 0.6.2 | X at M0 (no web portal). Candidate for the M2 family portal (fastapi_rust). |
| toon_rust | `c3e8419` 11-20 | 0.3.0; asupersync `=0.6.2` optional; zero-dependency library feature | P (token-efficient robot output) |
| franken_snowflake, franken_manim, frankenterm | — | 0.5.0 / 0.6.2 git / 0.6.2 | X |

### 2.3 Absent repos

None. Every requested repo exists under `~/projects` (FACT, directory listing). FrankenCA exists but is not a Rust
project. `fastmcp-rust` lives at `~/projects/fastmcp_rust`.

---

## 3. Dependency hazards for a new workspace today

### 3.1 asupersync version universes (FACT, lockfiles at the HEADs in §2)

| Resolved version | Repos |
|---|---|
| none | frankenmermaid, frankenredis, FDGR, franken_trends, franken_overlap, franken_distributor (main) |
| 0.3.10 | franken_nlp (git `362dc5b17` and the registry copy) |
| 0.5.0 | FA (git `78b64636e`), franken_whisper, franken_ocr, frankenjax, frankengit, FSS, franken_threed, franken_snowflake, mcp_agent_mail_rust (git `2946438a5`) |
| 0.6.0 | frankengraphdb (git `3d0151aec`), frankensympy (lock, stale against its path dep) |
| 0.6.2 | fastmcp_rust, frankensearch, franken_markdown, franken_agent_detection, frankenlife and franken_manim (git `a5d23e8dd`), franken_remote (git `0f955f9d8`), franken_lean, frankenterm, sqlmodel_rust, toon_rust, **franken_mining** (git `a5d23e8dd` via patch) |
| 0.7.0 | frankensqlite (HEAD), frankentui, frankenscipy, frankenpandas, franken_numpy, franken_networkx, frankentts, frankenfs, frankentorch, franken_robotics (path), fastapi_rust |
| several copies | frankensim {0.6.2, 0.7.0}; franken_node {0.3.10, 0.6.2, 0.7.0}; franken_doppler_finder {0.5.0, 0.6.2}; beads_rust {0.5.0, 0.6.2}; franken_nlp {0.3.10 ×2} |

**Specific traps for a 0.7.0 deathcare closure** (FACT, published requirements from the crates.io API, 2026-11-28):

| Trap | Requirement | Avoidance (INFERENCE) |
|---|---|---|
| crates.io `fsqlite` 0.5.1 (2026-11-21) | `asupersync ^0.6.2`, required by `fsqlite-core` | Take fsqlite by **exact git rev** on its 0.7.0 line (≥ `2fd94f0f7`), or wait for the next fsqlite release and re-check its requirement |
| crates.io `fnx-runtime` 0.4.1 | `asupersync >=0.3.4, <0.7`, optional | Never enable fnx's asupersync feature. HEAD has `<0.8` but is unreleased. |
| `franken_markdown` 0.9.0 `batch` feature | `asupersync ^0.6.2`, optional | `default-features = false`, and never `batch` |
| `fastmcp-rust` 0.14.0 | `asupersync =0.6.2`, required | Satellite workspace only |
| `frankensearch` 0.8.0 | `asupersync ^0.6.2`, required; fsfs default → fastembed → `ort` | Subprocess `fsfs` built without default features, or FTS5 |
| `ftts-core` 0.1.12 | `asupersync ^0.7.0`, required | Compatible, but keep TTS out of process anyway (model weight, latency) |
| `franken-ocr` 0.10.0 | `asupersync ^0.5.0`, optional | Use the binary only |
| Git revisions with misleading version labels | fgdb `3d0151aec` says `=0.6.0` but is `v0.5.0-2983`; franken_remote `0f955f9d8` says `=0.6.2` but is `v0.6.2-384`; mcp_agent_mail `2946438a5` is `v0.5.0-266` | **Pin only tagged releases or registry checksums for asupersync.** INT-AS-001 checks the checksum. |

INFERENCE: Cargo treats 0.5, 0.6 and 0.7 as semver-incompatible and links them side by side **without warning**. You get
two `Cx` types, two runtimes and two sets of thread-locals, and a `Cx` from one is not a `Cx` of the other (fastmcp says so
at `Cargo.toml:42-44`). The one-package-id check must therefore be a CI gate (INT-AS-001), not a convention.

### 3.2 Toolchains (FACT)

| Toolchain | rustc (local `rustc +T --version`) | Repos |
|---|---|---|
| **nightly-2026-08-31** (suite) | 1.100.0-nightly (908501772, 2026-08-30) | asupersync, frankensqlite, frankentui, franken_markdown, frankenmermaid, frankenscipy, frankenpandas, franken_numpy, frankenjax, franken_networkx, frankenredis, frankensearch, franken_whisper, franken_nlp, franken_agent_detection, FDGR, franken_threed, FSS, frankenfs, frankengit, frankenlife, franken_overlap, franken_remote, franken_doppler_finder, FA, frankentorch, franken_lean, mcp_agent_mail_rust, beads_rust, franken_robotics, franken_snowflake, franken_manim, frankenterm, fastapi_rust, sqlmodel_rust, toon_rust, mining |
| nightly-2026-08-25 | 1.100.0-nightly (e7769602a) | fastmcp_rust (`rust-version = "1.100"`), franken_ocr |
| nightly-2026-08-20 | — | frankensympy |
| nightly-2026-07-06 | 1.99.0-nightly (3659db0d3) | frankensim |
| nightly-2026-07-05 | — | frankentts |
| nightly-2026-09-21 | 1.100.0-nightly (bba531001) | franken_engine, franken_node |
| stable 1.99.0 | 1.99.0 (2026-09-28) | franken_distributor |
| floating `nightly` | — | franken_alignment |
| none | — | franken_trends |

- Installed stable is 1.100.0 (2026-11-09).
- **Nightly is unavoidable for the main closure** (FACT). `#![feature(portable_simd)]` appears unconditionally in:
  - `frankenscipy/crates/{fsci-special,fsci-linalg,fsci-spatial,fsci-cluster,fsci-ndimage}/src/lib.rs:1`;
  - `frankenpandas/crates/fp-frame/src/lib.rs:6`;
  - `franken_numpy/crates/fnp-ufunc/src/lib.rs:31` and `fnp-linalg`;
  - `frankentui/crates/ftui-simd/src/lib.rs:2` (optional through `ftui-core/simd`).
  - asupersync, fsqlite, fnx, fastmcp, frankensearch, franken_markdown and frankenmermaid have **no** unconditional feature gates.
- REC: pin `nightly-2026-08-31` and record a week-1 compile receipt (INT-TOOLCHAIN-001).
- REC: keep S0 kernels (`fdcare-core`, `-units`, `-evidence`, domain laws) free of nightly features, so a stable 1.100 lane can check them.
- REC: do not use `?` on `Outcome` in kernels; it is nightly-only (`README.md:899-905`).

### 3.3 Heavy and foreign dependencies (FACT; `Cargo.lock` reverse edges)

| Dependency | Pulled by | Hazard for deathcare | Rule (INFERENCE) |
|---|---|---|---|
| `tokio` | In most repos only through `wasm-bindgen-futures` (wasm32 target only: fastmcp, fmd, fsci, fnp, fnx, ftts, fw, fmermaid). Through `opentelemetry_sdk`, `reqwest`, `hyper` and `quinn` in frankentui (`doctor_frankentui`, telemetry feature). `asupersync/benchmark-adapters`; `fo-corpus`. | A second runtime | Ban in the production closure. Allow the wasm-only edge. |
| `ort`/`ort-sys` | frankensearch via `fastembed` 7.1.0 (fsfs default `semantic-loaders`); frankenterm | ONNX Runtime C++ binary; nondeterminism | Never link. fsfs only with `--no-default-features`. |
| `arrow`/`parquet` | `fp-io` (frankenpandas 0.7.1, franken_engine via fp-io 0.2.0, franken_doppler_finder via fp-io 0.6.0) | Large closure; whole-file batch decode (mining OPEN-SUITE-4) | Never take `fp-io`. Write own CSV and Excel readers. |
| `rusqlite`/`libsqlite3-sys` (C) | asupersync `sqlite` feature; fp-io; fp-conformance; frankensqlite dev-dependencies; mcp_agent_mail | C SQLite beside fsqlite | Ban in production |
| `pyo3` | `fp-python`, `fnp-python`, `fnx-python`, frankenjax, frankensympy | Python ABI | Ban |
| `wgpu` | `ftui-extras`, `fm-render-canvas` (webgpu feature, off by default) | GPU stack | Ban |
| `aws-lc-sys`/`cmake` | frankentui (via `aws-lc-rs`), frankenjax, franken_overlap, mcp_agent_mail, beads_rust | C build | Ban. Use the asupersync `tls` = rustls with ring (`Cargo.toml:299-301`). |
| `openssl-sys` | frankensearch, mcp_agent_mail, frankenterm | System OpenSSL | Ban |
| `ring` | asupersync `tls`, franken_trends (rustls), many others | C and asm, but standard | Allowed, with reason, through asupersync `tls` only |

### 3.4 crates.io name checks (FACT, `GET https://crates.io/api/v1/crates/<name>`, 2026-11-28)

| Name | HTTP | Result |
|---|---|---|
| `fdeath` | 404 | free |
| `fdc` | 404 | free |
| `fdcare` | 404 | free |
| `fdeathcare` | 404 | free |
| `franken_deathcare` and `franken-deathcare` (crates.io treats `-` and `_` as the same name) | 404 | free |
| `frankendeathcare` | 404 | free |
| `fdc-core` | 404 | free |
| also checked: `fdcare-core`, `fdeath-core`, `fdeathcare-core`, `fdc-cli`, `fdcared`, `fdeathd`, `fdcd` | 404 | all free |

Near-collisions and suite collisions:
- FACT: a crates.io search for `fdc` returns `fdc1004`, `variegated-fdc1004`, `fdcan`, `fdcanusb`, `cyphal-fdcan` and `consortium-ipc-transport-fdcan*` (floppy-disk-controller emulators, CAN-FD drivers). A search for `deathcare` or `fdeath` returns nothing.
- FACT: crates.io `fj-core` is Fornjot (`hannobraun/fornjot`), not frankenjax. `fm-cli` is an unrelated file browser. `fastmcp` is an unrelated project.
- FACT: siblings already use the prefixes `fdgr-`, `fdis-`, `fdop-`, `fr-` (frankenredis **and** franken_remote), `fs-`, `fo-`, `ft-`, `ftts-`, `fmine-`, `fforest-`, `fpline-`, `forl-` and `fchem-`.
- INFERENCE: `fdc-` is short but overloaded. `fdeath-` reads badly in a product used around bereaved families.

**REC: crate prefix `fdcare-`.** Binaries `fdcare` (CLI), `fdcared` (daemon), `fdcare-mcp` and `fdcare-tui`. Environment
variables `FDCARE_*`. Format magic `FDCR`. Reserve the crates.io names `fdcare` and `fdcare-core` early.

### 3.5 Command-line names (FACT)

- **macOS (this host, Darwin 27.0).** `which` finds none of `fdeath`, `fdc`, `fdcare`, `fdeathcare`, `fdcd`, `fdeathd`, `fdcare-mcp`, `fdc-mcp`, `fdx`, `fdcx` or `fdct`.
  - A scan of `/usr/bin`, `/usr/sbin`, `/bin`, `/sbin`, `/usr/libexec`, `/opt/homebrew/{bin,sbin}`, `/usr/local/bin`, `~/.cargo/bin`, `~/.local/bin`, `~/go/bin` and `~/.bun/bin` finds nothing matching `^(fdc|fdeath|fdcare|fdeathcare|franken_?deathcare|frankendeathcare)`.
  - `fd` exists (`/opt/homebrew/bin/fd`, fd-find), so avoid `fd`.
- **Linux.** Debian trixie (stable) package-contents search, `mode=exactfilename`: no package ships a file named `fdc`, `fdcare`, `fdeath`, `fdcd`, `fdcared`, `fdcare-mcp` or `fdcare-tui`. The query was validated against `fdisk`, which correctly returns `/usr/sbin/fdisk`.
- **OPEN.** I did not check Ubuntu, Fedora or Homebrew formula names.

### 3.6 Licence hazards (FACT)

- **The rider.** The MIT + OpenAI/Anthropic Rider grants no rights to "Restricted Parties" (OpenAI, Anthropic, their affiliates, and anyone acting for them). Its definition of "use" includes incorporating the software into "any dataset, training corpus, evaluation harness, or pipeline for machine learning or other automated systems" (`asupersync/LICENSE:12-38`).
  - FrankenDeathcare is an agent gym, which is an evaluation harness.
  - **OPEN-LIC-1 (owner and counsel):** may agents from restricted vendors be evaluated in the gym, and may the product be offered to clients that use them? Mining recorded the same question as RISK-17.
- **Metadata mismatches.** Cargo metadata disagrees with the LICENSE file in:
  - `frankenscipy/Cargo.toml:29`, `frankenjax/Cargo.toml:27` and `franken_threed/Cargo.toml:28`: `license = "MIT"`, LICENSE has the rider;
  - `franken_manim/Cargo.toml:35`: same;
  - franken_trends and franken_distributor: `license = "MIT"` with no LICENSE file;
  - franken_agent_detection: genuinely plain MIT;
  - fastapi_rust: `MIT OR Apache-2.0`.
  - frankensqlite's comment calls the rider "restrictive … NOT permissive MIT" (`frankensqlite/Cargo.toml:37-40`).
  - REC: `cargo deny` should key on LICENSE file text, not the SPDX field.
- **Model weights.** Unlimited-OCR weights are MIT (Baidu) (`franken_ocr/README.md:1187`). Qwen3-TTS and Nanbeige carry their own licences: OPEN, to check per model before redistribution.

### 3.7 Other hazards

- **Packaging.** The crates.io packages of asupersync 0.5.0 and 0.6.0 fail to compile `channel-mpsc-select-e2e` and `obligation-cleanup-e2e`, which 0.6.1 fixed (`CHANGELOG.md:452-466`). Never enable `--all-features` on asupersync.
- **Lab fingerprints.** DPOR and causality changed in 0.7.0, so `trace_fingerprint` cannot serve as a durable episode identity across runtime bumps (INFERENCE, oil R4 §2.6 agrees).
- **Data-handling hazard (INFERENCE).** OCR and ASR inputs (death certificates, SSNs, cause of death, family phone calls) are the most sensitive data in the product.
  - Both workers run offline once weights are installed (README-CLAIM, `franken_ocr/README.md:77`; `fw --offline` install).
  - Keep them on-host, with inputs and outputs content-addressed in the evidence store, and never in model-provider prompts unless redacted (OPEN-PRIV).

---

## 4. Recommended stack and pins for FrankenDeathcare M0

### 4.1 Doctrine

All INFERENCE unless cited.
1. **Exactly one asupersync package id** (`=0.7.0`, registry checksum `dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2`, `frankensqlite/Cargo.lock:158-161 @ 17176dfe4`) in the main closure.
2. **Kernels are `Cx`-free.** Pricing, trust accretion, scheduling, custody laws and the gym DES clock take explicit `now`, seeds and a checkpoint closure.
3. **asupersync orchestrates.** It runs the daemon, supervision, worker fan-out, Monte Carlo replications and protocol lab tests. It is **not** the simulation clock: spawn+join is 12–23× tokio, and determinism has to come from the DES.
4. **Everything not on 0.7.0 runs out of process,** through sans-I/O adapter crates that `fdcare-service` executes (the pipelines §40.3 pattern).

### 4.2 Main-closure pins (FD rows)

| Row | Foundation | Pin | Features | Confined to | Gate | Kill / fallback |
|---|---|---|---|---|---|---|
| FD-RUST-00 | toolchain | `nightly-2026-08-31` | — | workspace | INT-TOOLCHAIN-001 | — |
| FD-AS-00 | asupersync | crates.io `=0.7.0`, checksum above; `[patch.crates-io]` not needed while fsqlite comes by git rev with the same requirement | `default-features = false` plus `proc-macros`, `tls`, `process`, as needed. Never `sqlite`, `kafka`, `benchmark-adapters`, `test-internals` (outside dev) or `--all-features`. | `fdcare-runtime`, `-ledger`, `-object`, `-projection`, `-service`, `-lab`, `-tui`, `-cli` (8 crates) | INT-AS-001, INT-AS-SEC-001, INT-AS-LAB-001 | KILL-AS: freeze on the current pin and file upstream asks; no second runtime ever |
| FD-EVD-00 | franken-evidence, franken-decision | `=0.7.0` | — | `fdcare-decide` only | part of INT-AS-001 | Own types in `fdcare-evidence` (already S0) |
| FD-KRN-00 | franken-kernel | not used directly (it arrives with franken-decision) | — | — | `xtask check-cx` bans `franken_kernel::Cx` and `::Budget` | — |
| FD-FSQL-00 | frankensqlite (`fsqlite`) | exact git rev ≥ `2fd94f0f7` (for example HEAD `17176dfe4`); move to the first crates.io release that requires `^0.7` | `default-features = false` plus `native`, `fts5`, `json`, `rtree`; `icu` OPEN | `fdcare-projection` | INT-FSQL-001 | KILL-FSQL: the ledger's JSONL segments plus in-memory indexes rebuilt on boot |
| FD-FTUI-00 | frankentui | `=0.11.1` | default; no `telemetry`, no `simd`; `asupersync-executor` only if blocking tasks are needed | `fdcare-tui` | INT-FTUI-001 | CLI only |
| FD-FMD-00 | franken_markdown | `=0.9.0` | `default-features = false` (no `cli`, no `batch`) | `fdcare-report` | INT-FMD-001 | Subprocess `fmd`, or plain HTML |
| FD-FMERM-00 | frankenmermaid | git rev (for example `8008746f`, or the v0.7.0 tag once it is cut) | default (no `highs`, no `webgpu`) | `fdcare-report` | INT-FMERM-001 | No diagrams |
| FD-FSCI-00 | frankenscipy | `=0.5.1` per leaf (`fsci-stats`, `-opt`, `-integrate`, `-interpolate`, `-special`) | default off | `fdcare-numerics` | INT-NUM-001 | Hand-rolled closed forms |
| FD-FP-00 | frankenpandas | `fp-frame`, `fp-columnar`, `fp-types` `=0.7.1`; **never** `fp-io` or `fp-python` | default off | `fdcare-analytics` (reports and tooling; never money or authority) | INT-NUM-001 | Plain Vec tables |
| FD-FNX-00 | franken_networkx | `fnx-classes`, `fnx-algorithms` `=0.4.1`, no asupersync feature; sort results before use | — | `fdcare-network` | INT-FNX-001 | In-house Dijkstra and min-cost flow |
| FD-FSYM-00 | frankensympy | `fsym-core` by git rev | — | `fdcare-derive` (build-time, separate toolchain if needed) | dev record only | Hand derivation plus tests |
| FD-FNP-00 | franken_numpy | `fnp-random` | — | `fdcare-lab` (dev-dependency) | dev record only | Golden vectors |

### 4.3 Out-of-process lanes (Subprocess, Satellite, Data)

| Row | Lane | Pin | Runs as | Deathcare scope | Gate | Kill / fallback |
|---|---|---|---|---|---|---|
| FD-FMCP-00 | MCP surface | fastmcp-rust `=0.14.0` (asupersync `=0.6.2`), satellite workspace `fdcare-mcp/` | process ↔ `fdcared` Unix socket; it links only `fdcare-envelope`, `-registry` and `-formats` (Cx-free) | Agent tools: case lookup, arrangement drafts, gym episodes | INT-FMCP-001 | KILL-MCP: hand-written stdio JSON-RPC over the same envelopes |
| FD-FA-00 | Accounting | `fa`/`fad` binaries at a git rev (FA is on 0.5.0) | subprocess; signed intent outbox | Preneed trust and merchandise trust, revenue recognition (at need vs preneed), cemetery perpetual care | INT-FA-001 | Shadow ledger in `fdcare-ledger` plus the outbox; reconcile later |
| FD-OCR-00 | OCR | `focr` v0.10.0 release binary (SHA256-verified) plus pinned model artefacts (Unlimited-OCR v0.7.0 recipe; GOT-OCR2 for tables and forms) | worker pool under `IngestRegion`, `--robot` NDJSON | Printed death certificates, permits, contracts, deeds, GPLs | INT-OCR-001 | HITL dual-key transcription queue. An external OCR service may be used as an **Oracle** only, outside the closure. |
| FD-OCR-HW | Handwriting | **none**: `trocr` is "planned" (`franken_ocr/README.md:704`) | — | Handwritten burial registers, interment cards, old plot maps | INT-OCR-HW-001 (measure Unlimited-OCR on a sealed register corpus; HYPOTHESIS: CER is too high for authority) | HITL transcription with OCR as a hint only. Results carry knowledge state `estimated` until two-key verified (the FSS vocabulary). |
| FD-ASR-00 | ASR and diarisation | `fw` v0.12.1 release binary (asupersync 0.5.0 inside) | worker, `transcribe --json`, robot NDJSON | First-call intake, arrangement conferences (≤ 4 speakers) | INT-ASR-001 | Staff notes; the transcript is advisory only, never the authority for the authorising agent's identity |
| FD-SEARCH-00 | Search | `fsfs` 1.13.0 built with `--no-default-features` (lexical) | subprocess | Search across case files and contracts | INT-SEARCH-001 | fsqlite FTS5 (the default at M0) |
| FD-TRENDS-00 | Demand signal | franken_trends at git rev `c767d8a` | harvest satellite, cached dated panels (D) | DMA-level interest series | INT-TRENDS-001 | No trends; census and CDC mortality baselines only |
| FD-TTS-00 | TTS | `ftts` 0.1.12 | subprocess, **M2+ only** | IVR, reminders | INT-TTS-001 (policy: no voice cloning) | Recorded prompts |
| FD-OVL-00 | Provenance | franken_overlap `fo-core` by git rev (M1) | C if its closure is clean, else S | Contract and GPL redlines; OCR-to-register alignment | INT-FO-001 | Pattern only |
| FD-FGDB-00 | Graph | not used at M0 | — | — | — | fsqlite plus fnx |
| FD-FSIM-00 | frankensim | lift-only, if anything | — | e.g. Philox, e-processes (another report decides) | GATE-FSIM-RECONV (fails today) | No lift |

### 4.4 Runtime posture sketch

All DESIGN/INFERENCE. It adapts mining §26.6 and the pipelines one-Cx rule to 0.7.0 semantics.

```text
ProcessRegion(fdcared)                                         supervisor: rest_for_one
├── AuthorityRegion                                            rest_for_one
│   ├── LedgerWriterRegion{location}*  CapSet<0,1,0,1,0>  hash-chained case/custody/trust log; TIME only as journaled evidence
│   └── ObjectStoreRegion              CapSet<0,0,0,1,0>  CAS: scans, audio, OCR/ASR outputs; stage→verify→root-last publish
├── IngestRegion                                               one_for_one
│   ├── OcrBridgeRegion                CapSet<0,1,0,1,0>  spawns focr workers; sealed inputs; robot NDJSON
│   └── AsrBridgeRegion                CapSet<0,1,0,1,0>  spawns fw workers
├── ComputeRegion                      CapSet<0,0,0,0,0>  Cx-free laws: Funeral Rule GPL, custody, trust accretion, pricing
├── GymRegion                                                  one_for_one
│   └── EpisodeRegion{id}*             Budget{cost_quota = DES ticks, wall = envelope}; agents in child regions; scoring has no IO
├── ProjectionRegion                   CapSet<1,0,0,1,0>  fsqlite projector (rebuildable)
├── FinanceBridgeRegion                CapSet<0,1,0,1,0>  fa/fad subprocess; local socket only
└── OperationsRegion                   CapSet<1,1,0,1,0>  CLI socket, doctor/repair, TUI feed; MCP is a separate process
```

**Domain obligations** sit above asupersync's `Ack`, `Lease` and `Transaction`. These are examples for the domain reports to
refine:
- `OB-CUSTODY`: every transfer of remains is acknowledged with an ID check.
- `OB-AUTH`: no disposition until the authorising agent's right is evidenced.
- `OB-PERMIT`: no cremation or burial before the permit.
- `OB-DC`: death certificate filed within the statutory window.
- `OB-TRUST`: a preneed deposit is trusted within the statutory days.
- `OB-GPL`: the price list is presented and recorded.
- `OB-POST`: an FA posting is recorded or refused.

**At 0.7.0** (§1.3):
- pass service handles explicitly into child regions;
- check `is_quiescent()` before writing "closed" records;
- count only the 12 fed lab oracles as evidence.

### 4.5 Admission gates (INT-*)

| Gate | Pass criterion | On failure |
|---|---|---|
| **INT-TOOLCHAIN-001** | `cargo check --workspace --all-targets` on `nightly-2026-08-31` for the full M0 closure; receipt stored | Drop the offending leaf; S0 stays stable-checkable |
| **INT-AS-001** | (a) `cargo metadata`: exactly one `asupersync` package id, registry source, with the checksum above. (b) No `tokio` (except the wasm-only edge), `hyper`, `reqwest`, `rusqlite`, `libsqlite3-sys`, `sqlx`, `ort`, `arrow`, `parquet`, `pyo3`, `wgpu`, `aws-lc-sys` or `openssl-sys` in any production closure. (c) `xtask check-cx`: only the eight crates in §4.2 name `asupersync::`, `Cx`, `Scope` or `Budget`; `franken_kernel::Cx` appears nowhere. (d) One package id each for `fsqlite` and `fnx-classes`. | Refuse the merge |
| **INT-AS-SEC-001** | (a) A copy of the `compile_fail` doctest: `Cx<cap::None>` cannot reach gated APIs through `open_child_region`. (b) Macaroon zero-signature regression. (c) Mint refuses legacy third-party caveats (first-party only, or the protected profile). (d) Plaintext ATP is refused. (e) Kernel and scoring regions get `IoCapabilityDenied` [ASUP-E009] on `File::open` and `TcpStream::connect`. (f) Child-region service inheritance is asserted. At 0.7.0 it is expected **absent**, so the design passes handles; when the bump includes `bafdd9972`, flip the assertion. | Block the bump or release |
| **INT-AS-LAB-001** | `#[lab_test]` suites for ingest backpressure, custody hand-offs, the FA posting bridge and gym episode lifecycle. Seeds 0..999 in CI and 10⁴ nightly with DPOR. Same seed gives the same trace digest *within the pinned version*. Only fed oracles count. | A failing seed keeps its CrashPack, and the bead stays open |
| **INT-FSQL-001** | (a) The projection rebuilds bit-identically from the ledger. (b) FTS5 and R-tree queries on synthetic data (10⁶ cases, 10⁵ plot polygons) at p99 ≤ 50 ms (TARGET). (c) Page encryption on the PII projection: OPEN-ENC, whether to rely on it or encrypt at the object layer. | KILL-FSQL |
| **INT-FTUI-001** | Snapshot tests of the case board and dispatch screens; no tokio in the `fdcare-tui` closure | CLI only |
| **INT-FMCP-001** | Satellite parity: each MCP tool maps 1:1 to a CLI or robot verb with the same envelope schema. A schema mismatch refuses at connect time. Protocol version pinned (`2024-11-05` compat or `2026-07-28` modern, which is unverified upstream). | KILL-MCP |
| **INT-FMD-001 / INT-FMERM-001** | A statement of goods and services, a GPL, and a contract summary render with byte-identical HTML and PDF digests across two runs and two hosts | Plain HTML templates |
| **INT-NUM-001** | Known answers for the fsci, fp and fnx functions used; results do not change with thread count; HashMap-ordered outputs sorted | In-house code for the failing function |
| **INT-OCR-001** | On a sealed, consented corpus of printed deathcare documents: CER ≤ X per field class (OPEN target); every page has a robot NDJSON receipt with model artefact digests | HITL queue |
| **INT-OCR-HW-001** | Measure CER on a sealed handwritten-register sample. Expected to fail (HYPOTHESIS). The plan treats handwriting as HITL. | HITL (the default) |
| **INT-ASR-001** | WER and DER on synthetic and consented 8 kHz telephone audio (OPEN: telephony support is undocumented); ≤ 4 speakers; the transcript links to audio CAS digests | Staff notes |
| **INT-FA-001** | FA conformance kit (FA-ACC) green at the pinned FA rev for preneed-trust, merchandise-trust and at-need revenue flows; the bridge is idempotent by key | Shadow ledger plus outbox |
| **INT-SEARCH-001** | `cargo tree` of the fsfs build shows no `ort` or `fastembed` | FTS5 |
| **INT-TRENDS-001** | Each panel is stored with fetch time, query, geo and response digest, and labelled a weak signal; a ToS/legal review is recorded (OPEN-LEGAL-TRENDS) | Drop trends |
| **INT-LIC-001** | Owner and counsel sign-off on the rider's effect on the gym and on client distribution (OPEN-LIC-1) | Rider-free substitutes for affected roles, or no external distribution |
| **GATE-PIN-BUMP** | Coupled rows FD-AS-00, FD-FSQL-00 and FD-FTUI-00 move together, and only when each has a release (or a rev) on the new asupersync. Monthly review. Lab seeds and golden receipts re-run. Cost ≤ 1 agent-day and ≤ 8 crates touched. | Freeze, file upstream asks |

### 4.6 Upstream asks to file

All INFERENCE.
1. frankensqlite: publish an fsqlite release that requires `^0.7.0`.
2. franken_networkx: publish fnx-runtime with `<0.8`.
3. fastmcp_rust and frankensearch: move to 0.7.0, as chemistry's UA-19 already asks.
4. franken_markdown: move the `batch` feature to 0.7.
5. franken_ocr: ship the `trocr` handwriting lane, and say whether historical cursive is in scope.
6. franken_whisper: document 8 kHz telephony performance.
7. asupersync: cut 0.7.1 with `bafdd9972` and the drain and finalizer fixes, and close `wcc1f5`.
8. Fix the Cargo `license` metadata in frankenscipy, frankenjax, franken_threed and franken_manim.

### 4.7 Open questions

- **OPEN-LIC-1**: the rider and the gym; agents from restricted vendors; client distribution.
- **OPEN-PRIV**: whether death-certificate data (SSN, cause of death) may appear in agent prompts at all, and the redaction contract.
- **OPEN-ENC**: fsqlite page encryption versus encryption at the object layer for PII projections.
- **OPEN-ASR-TEL**: fw quality on narrowband call audio; recording-consent rules for first calls (all-party-consent states).
- **OPEN-FA-ESCROW**: does `fa-escrow` model statutory preneed trusts (deposit windows, constructive receipt, state-specific percentages)?
- **OPEN-TRENDS**: whether scraping the Google Trends web endpoints is acceptable for a commercial product.
- **OPEN-NAMES**: reserve `fdcare` and `fdcare-core` on crates.io now; check Ubuntu, Fedora and Homebrew names.
- **OPEN-PROMPT**: `franken_deathcare/deep_research_prompt.md` holds the waste-management prompt (md5 `8f1a119b0e4bb999d0ca728d068151e2`, identical to `franken_waste_management/deep_research_prompt.md`). Recover the original deathcare brief that the ChatGPT result cites as "the attached brief".
