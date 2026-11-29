# R1-sub — Fresh review of P3C (§21–§25), P5A (§29–§31, §33) and P5B (§32, App E, App F)

Reviewer: fresh round-1 subagent. Date: 2026-11-28. Inputs read in full: `planning/PLAN_SPINE.md`,
`planning/brenner/analyses/ADJ_lead_X1-X7.md`, `planning/plan_parts/P3C.md`, `P5A.md`, `P5B.md`. Cross-checked
(grep/sed/`git show` only, no cargo): `MOR_CASE.md`, `MOR_CLAIMS.jsonl`, `planning/research/R6_public_data_catalog.csv`,
`planning/brenner/analyses/{X2,X5,B4}`, `plan_parts/{P2,P3A,P4,PA_appendices_ABCDG}.md`, and the sibling repos
`~/projects/asupersync` (tag `v0.7.0`), `~/projects/franken_accounting` (pin `a9b50b3e`),
`~/projects/frankensim` (pin `09fa00f3ff`, HEAD), `~/projects/franken_mining`, `~/projects/frankensqlite`, `~/projects/fastmcp_rust`.
The plan parts were not edited.

Severity: **critical** = the plan cannot pass its own M0/M3 gate or permits an irreversible wrong write;
**high** = cross-part/spine/ADJ contradiction, licence or terms mishandling, or an agent path to a reserved act or
book-of-record write; **medium** = under-specified or fragile; **low** = nits and small features. Each entry gives
evidence (`path:line` or command), rationale and a git-diff style change; `@@` headers name the plan section.

## Summary table

| ID | Sev | One line |
|---|---|---|
| R1-sub-01 | critical | `#[lab_test]` needs `proc-macros` + `test-internals`, which ADR-SUB-02/P-3 exclude; drive `LabRuntime` directly |
| R1-sub-02 | critical | `Imported` puts documents into FA before review; FA never erases; contradicts "only digests cross" |
| R1-sub-03 | critical | Every FA exit 6 → 507 → gen+1 is wrong: FA 6 = plan invalidated/witness abort/idempotency conflict |
| R1-sub-04 | high | Rider default misses builder agents, lifts make FDC a Derivative Work, G-RIDER undetectable |
| R1-sub-05 | high | GATE-TAPE-01 and DECIDE-DEMAND-01 defined twice with different rules; forecast verbs/refusals duplicated |
| R1-sub-06 | high | Crossing formats are Parquet, but arrow/parquet are banned in main |
| R1-sub-07 | high | ~3,467 per-summary HumanActs a month inside 24 h of month end; window anchored to the wrong clock |
| R1-sub-08 | high | No allowlist of FA verbs; FA has 61 write verbs incl. `approve`, `capability`, `period`, `erase` |
| R1-sub-09 | high | WONDER/NCHS purpose clause not modelled; NCHS decedent microdata in a shippable lane |
| R1-sub-10 | high | FA vid binds the principal; a principal rotation silently defeats idempotent re-send |
| R1-sub-11 | high | `verifier: Option<HumanRoleKey>` cannot enforce two distinct humans (INV-LAW-3, ADJ-9) |
| R1-sub-12 | high | GATE-DATA-01 omits PII and rider from its 100 cells, omits the LLM-prompt sink, has no positive controls |
| R1-sub-13 | medium | KILL-SUB-2 fallback puts fsqlite in main against §29.4; fsqlite HEAD already on asupersync 0.7.0 |
| R1-sub-14 | medium | Two card type families, duplicate refusals 181/533, matdb pin path is a K→E back-edge, dangling GATE-FSIM-GRAD |
| R1-sub-15 | medium | GATE-TWIN-01 states per-state pass probabilities; the three-state joint is 0.715 at p = 0.97 |
| R1-sub-16 | medium | GATE-PUB-01 makes M0 exit wait on SCI's Q4-2026 filing (February 2027) |
| R1-sub-17 | medium | 263 StaleUpstreamLane exit 6 with `--allow-stale` contradicts ADJ-8 and spine §S10 |
| R1-sub-18 | medium | THC 4.14 quarantine deviates from ADJ-12 ("THC is T1") in prose; route to lead |
| R1-sub-19 | medium | Licensee rosters (CT, CO, IL) carry living natural persons into the shippable lane |
| R1-sub-20 | medium | C2 test topology violates the ≥ 64-spare rule; US book count should come from a packing witness |
| R1-sub-21 | medium | CAD book has no accounting basis; the 11 policy objects are US-GAAP-shaped |
| R1-sub-22 | medium | Two verb families for the same bridge actions (`finance reconcile` vs `fa reconcile`) |
| R1-sub-23 | medium | GATE-AS-RUN-01 "crash and restart" is not something LabRuntime simulates; name the 12 fed oracles |
| R1-sub-24 | medium | Key grammar cannot carry discrete-event slots; `g<gen> ≤ 3 B` vs `u8`; book code budget |
| R1-sub-25 | medium | 9.09 lists `pytrends`, an unofficial scraper of Google Trends |
| R1-sub-26 | medium | New feature: statute-watch and terms-drift lanes on the existing snapshotter |
| R1-sub-27 | medium | WS-COOLER-DC trajectories leave the coil/doorway validity boxes; truncate, do not extrapolate |
| R1-sub-28 | medium | matdb data licences (kitchen-v1 coil card CC-BY-4.0) and attribution are not registered |
| R1-sub-29 | low | `MissingShutdown { interpolated_est: Option<f64> }` stores an imputed number in an observation |
| R1-sub-30 | low | Retort arithmetic uses 3 retorts (ADJ-6 fixes 2); $11k rests on B4's unsourced $420 |
| R1-sub-31 | low | Lift paths lack `crates/`; FrankenSim and FA HEADs moved after the read |
| R1-sub-32 | low | 17,106K residual missing; "$1K" vs exact footing; naked "≤ 4.2%"; power 0.58 not 0.60 |
| R1-sub-33 | low | Spine says C044 PARTIAL; MOR_CLAIMS has C044 and C043 HYPOTHESIS (P3C is right) |
| R1-sub-34 | low | Un-numbered kill/gate thresholds (KILL-LAW-3 budget, KILL-DATA-3 when StatCan is silent, §25.8 parity gate) |
| R1-sub-35 | low | Add TX first-year-floor and seller-solicited KATs from E249 |
| R1-sub-36 | low | WONDER TSV scope "state + top-50 metro counties" may miss the wedge's reference counties |
| R1-sub-37 | low | New feature: weekly FA-HEAD drift rehearsal (Oracle run of GATE-FA-LAB-01) |

Counts: critical 3, high 9, medium 16, low 9 (37 total).

---

## Critical

### R1-sub-01 — `#[lab_test]` is unreachable under the main closure's feature set (critical)

**Where.** P5A §29.3 ADR-SUB-02, §29.5 P-3, §29.6 GATE-AS-RUN-01, §33.11 UA-AS-2.

**Finding (FACT, `asupersync@v0.7.0`).** The macro is re-exported only under `cfg(feature = "proc-macros")`
(`src/lib.rs:528-531`), a default feature (`Cargo.toml:143, 273`) that ADR-SUB-02's selection drops. Its expansion
calls `::asupersync::test_utils::init_test_logging()` (`asupersync-macros/src/lab_test.rs:226, 316`), and
`test_utils` exists only under `cfg(any(test, feature = "test-internals"))` (`src/lib.rs:418-419`). `cfg(test)` does not
reach a downstream crate. `test-internals` is "NOT for production use" and enables `service-protocols`
(`Cargo.toml:213-221`), which undoes the slim profile (`src/lib.rs:212`). `LabRuntime`/`LabConfig` are **ungated**
(`src/lib.rs:215`; `src/lab/mod.rs:139, 250`; `is_quiescent` at `src/lab/runtime.rs:3355`).

**Why.** M0 does not exit without this gate. Putting the features in `[dev-dependencies]` is a trap: Cargo unifies
features per package within a build, so `cargo test --workspace` would test a runtime compiled differently from the
one that ships. The "one seed, one digest" evidence would then describe another binary.

```diff
--- a/planning/plan_parts/P5A.md  @@ §29.6 GATE-AS-RUN-01
-**GATE-AS-RUN-01 (M0) names its paths and semantics (C009).** `#[lab_test]` suites on the pinned 0.7.0 drive (a)
+**GATE-AS-RUN-01 (M0) names its paths and semantics (C009).** Harness `xtask lab-run` (a bin in
+`fdcare-runtime/lab/`, built with exactly ADR-SUB-02's features) constructs
+`asupersync::lab::LabRuntime::new(LabConfig::new(seed))` directly (ungated: `asupersync@v0.7.0:src/lib.rs:215`,
+`src/lab/mod.rs:139, 250`) and drives (a)
 `LedgerWriter` appending to the custody cell under cancel, crash and restart (no lost or duplicated custody event;
 hash chain intact) and (b) `EpisodeRegion` taking one sealed episode through open, run, cancel and close (no leaked
 task or obligation; close only after `is_quiescent()`). Seeds 0…999 in CI and 10⁴ nightly; one seed gives one trace
-digest within the pin; only the 12 fed oracles count (E110). M0 does not exit without it.
+digest within the pin; only the 12 fed oracles count (E110). `#[lab_test]` is not used: it needs `proc-macros`
+(`src/lib.rs:528`) and expands to `asupersync::test_utils`, which exists only under `test-internals`
+(`src/lib.rs:418-419`); both are outside ADR-SUB-02. `xtask check-features` asserts that the resolved feature set of
+asupersync in the lab harness build equals the production `fdcared` build (refusal 512 otherwise). The trace digest
+used here is a determinism check only; episode identity stays FDC's digest (INV-CX-8). M0 does not exit without it.
--- a/planning/plan_parts/P5A.md  @@ §29.5 Pin policy
-with `default-features = false` and named features; never `sqlite`, `kafka`, `benchmark-adapters`,
-`test-internals` outside dev, or `--all-features` (E104).
+with `default-features = false` and named features; never `sqlite`, `kafka`, `benchmark-adapters`,
+`proc-macros`, `test-internals` (in any profile, dev included, because Cargo unifies features per package within a
+build), or `--all-features` (E104).
```

### R1-sub-02 — `Imported` writes documents into FA before human review (critical)

**Where.** P5A §33.5 slot automaton, §33.3 ADR-FA-06, §33.7 INV-FA-1; P3C §25.4, §25.5.

**Finding.** P3C says only digests cross to FA. P5A's `Imported` puts the documents themselves in FA, and an agent
may drive a slot to `Imported`. FA records agent uploads as `self_sourced`, with reviewer attestation "not yet
enforced" (`franken_accounting@a9b50b3e:registries/verbs.toml:1491`). FA never erases (E090 V18). Trustee, bank and
insurer statements, the documents ADR-FA-06 requires, often list purchasers, which INV-FA-1 forbids. **Why.** As
written, an agent can make an irreversible, possibly PII-bearing write to the book of record before any human
review (INV-P10, INV-FA-1, ADJ-2). **Change.** Review comes first. After that, only the bridge principal imports,
and only a PII-free evidence manifest; raw documents stay in FDC's CAS.

```diff
--- a/planning/plan_parts/P5A.md  @@ §33.5
-compiler emits an intent; key assigned) → `Prepared` (Workpaper and third-party document assembled; an agent may
-prepare; else held, 502) → `Imported` (documents in FA with digests) → `Reviewed` (HumanAct "accounting posting
-approval" on `workpaper_digest`; licensed human only) → `PlannedAtFa` (`post --dry-run --plan-out` accepted) →
+compiler emits an intent; key assigned) → `Prepared` (Workpaper and third-party document assembled in FDC's CAS; an
+agent may prepare; else held, 502) → `Reviewed` (HumanAct "accounting posting approval" bound to
+`(intent_digest, workpaper_digest, evidence_manifest_digest)`; authorized controller only) → `Imported` (the bridge's
+service principal runs `fa document` for the **evidence manifest only**: digests, institution codes, period; never
+the raw statement; G-FA-PII scans it first, refusal 213) → `PlannedAtFa` (`post --dry-run --plan-out` accepted) →
--- a/planning/plan_parts/P5A.md  @@ §33.3 ADR-FA-06
-human review bound to the Workpaper digest (R4 §4.5). "Accounting posting approval" is a reserved act (ADJ-2), so
-no agent moves a slot past `Imported`. FA's own SoD evidence stays HYPOTHESIS-grade until UA-FA-05.
+human review bound to the Workpaper digest (R4 §4.5). "Accounting posting approval" is a reserved act (ADJ-2), so
+no agent moves a slot past `Prepared`, and nothing is written to FA before `Reviewed` (FA never erases, E090; FA's
+self-sourced attestation is "not yet enforced", `verbs.toml:1491`). Raw third-party documents never enter FA.
+FA's own SoD evidence stays HYPOTHESIS-grade until UA-FA-05.
--- a/planning/plan_parts/P5A.md  @@ §33.7
+- **INV-FA-6** No `fa document`, `post` or `commit` call precedes the slot's `Reviewed` HumanAct; the FA payload of
+  any document call is an FDC evidence manifest whose schema has no free-text field (GATE-FA-LAB-01 case (15)).
```

### R1-sub-03 — FA exit 6 is not always a key conflict; auto-bumping the generation can double-post (critical)

**Where.** P5A §33.5 exit table (`6 … | 507 FaKeyConflict | 6 | Replan, generation + 1`), §33.6 `Replan`, §33.8;
P3C §25.3 ADR-ACCT-03 ("an explicitly reviewed correction against a determinate predecessor"), §25.6.

**Finding (FACT).** FA's exit 6 means "witness-validation abort after the configured retries, idempotency conflict,
plan invalidated" (`franken_accounting@a9b50b3e:registries/exit_codes.toml`, code 6). Its `commit` verb states: "Any
intervening publication before the first commit invalidates the plan (exit 6). The refusal's detail carries the same
intent planned again at the current head (`fresh_plan`, with `changed` naming what differs …); it is never committed
for you" (`verbs.toml:411`). So exit 6 covers (1) plan invalidated or witness abort: nothing posted, re-plan the same intent under the same key;
and (2) idempotency conflict: the key already holds other members, so investigate. P5A auto-applies P3C's case,
a reviewed correction, to both. The key contains `g<gen>` (§33.4), so generation + 1 mints a **new** key. In case (2)
that posts beside the already committed entry, a **double post**. In case (1) it forces a new review over mere
contention. It also contradicts P3C ADR-ACCT-03. **Change.** Split exit 6 by FA's `refusal_id`. 507 keeps its number
and gains a typed reason (the 501–509 block is full). Only a reviewed correction advances the generation.

```diff
--- a/planning/plan_parts/P5A.md  @@ §33.5 exit table
-| 6 | conflict (idempotency, plan invalidated) | 507 FaKeyConflict | 6 | Replan, generation + 1 |
+| 6, `plan_invalidated` or witness abort | head moved; `fresh_plan` attached (`verbs.toml:411`) | — (internal) | — |
+  `PlannedAtFa` → re-dry-run, same key, same generation; auto only if `changed` names head coordinates only |
+| 6, `idempotency_conflict` | key exists with other members | 507 FaKeyConflict{reason: KeyReused} | 6 |
+  Held; human compares the recorded entry with the intent; a generation advance only via a reviewed correction |
--- a/planning/plan_parts/P5A.md  @@ §33.5 side states
-(507) return to `Planned` at generation + 1; `OutcomeUnknown` (506) waits for reconciliation; `Drift` (514)
+(507) is held for review (never an automatic generation advance); `Refused` (501, 508) returns to `Planned` at the
+same generation after the compiler or contract fix, and a generation advance is minted only by the reviewed
+correction HumanAct of P3C ADR-ACCT-03; `OutcomeUnknown` (506) waits for reconciliation; `Drift` (514)
--- a/planning/plan_parts/P5A.md  @@ §33.9 bridge cases
+(14) A publication between dry run and commit → exit 6 `plan_invalidated` → re-dry-run at the same key; no second
+entry, no new review. (15) An existing key with different members → 507 held; nothing posted; no generation change.
```

---
## High

### R1-sub-04 — The rider default covers gym release but not the build method; lifts make FDC a Derivative Work (high)

**Where.** P5A §29.7 "Rider (FACT)" and default; §29.6 G-RIDER (521); ADR-SUB-07; P5B F.1 and OPEN-LIC-1.

**Finding (FACT, `asupersync@v0.7.0:LICENSE`).** Restricted Parties include Anthropic, OpenAI, affiliates "and any
person or entity acting … on behalf of, for the benefit of, or under the direction of" them, "including any … agent,
… service provider" (`:18-22`). They have no rights without the licensor's "express prior written permission"
(`:24-27`). "Use" includes "executing, benchmarking, testing, analyzing, indexing" and incorporation into an
"evaluation harness" (`:34-39`). Distributions of Derivative Works must include the rider unmodified (`:41-44`).
FrankenSim, FA and mining carry the same LICENSE. Mining's Cargo says `license = "MIT"`
(`franken_mining/Cargo.toml:58`), the same SPDX trap as frankenscipy.

**Analysis (no legal reading made).** (1) The default does not cover the **build lane**. The builders are Claude Code
and Codex panes (`cc_*`, `cod_*`), and they execute and analyze rider code from M0 week 1, while OPEN-LIC-1 is due
"M0 Mo3". The licensor is named, so a written-permission record (or a ruling that none is needed) should come
*before* agents run rider code. (2) "The kernel and scorer are std-only, so a ruling changes packaging, not code" is
**false**: L-01…L-04 copy rider-licensed FrankenSim files into `fdcare-core::lift`, which the kernels use (PhiloxKey,
BLAKE3). FDC is a Derivative Work, and its LICENSE must carry the rider. (3) G-RIDER is unimplementable: a binary
cannot detect which vendor's model drives it.

**Change.**

```diff
--- a/planning/plan_parts/P5A.md  @@ §29.7 Rider
-harness. **Default until OPEN-LIC-1 (App F):** no external release of the gym, its binaries or runnable receipts and
-no run in which a Restricted Party's agent operates it; `fdcare doctor` shows the rider state. M0 still exits.
-The kernel and scorer are std-only, so a ruling changes packaging, not code. `cargo deny` reads LICENSE text.
+harness; "use" includes executing and testing (`LICENSE:34-39`). **OPEN-LIC-1a** (owner, M0 wk 1, before agents
+build or run rider code): written-permission record, or ruling that none is needed, for builder agents, gym
+operators and lab runs, kept in `registries/licence_permissions.toml`. **1b** (owner + counsel, M0): external
+release. **1c** (owner, M0): FDC's LICENSE carries the rider unmodified, since lifts L-01…L-04 make FDC a Derivative
+Work (`:41-44`); a ruling changes provenance, not only packaging. Until 1a, agents draft but do not run rider code;
+until 1b, no release. G-RIDER checks the declared `operator_class` against that registry. `cargo deny` uses
+`[licenses.clarify]` pinned to LICENSE digests (SPDX is wrong in frankenscipy and `franken_mining/Cargo.toml:58`).
--- a/planning/plan_parts/P5B.md  @@ F.1
-  Anthropic-Rider`, whose line 38 covers *"dataset, training corpus, evaluation harness, or pipeline"* for
-  Restricted Parties. **`OPEN-LIC-1`** (Owner · M0 Mo3): fail-closed default keeps
+  Anthropic-Rider`, whose lines 34-39 define "use" (incl. executing, testing, analyzing, and incorporation into an
+  "evaluation harness") for Restricted Parties. **`OPEN-LIC-1a/1b/1c`** (§29.7; 1a due M0 week 1): fail-closed
+  default keeps
+| FDC itself (lifts L-01…L-04) | Derivative Work of FrankenSim (rider) | LICENSE includes the rider unmodified |
+| `franken_mining` (`fmine-claim` lift candidate) | rider LICENSE; Cargo says "MIT" | clarify by LICENSE digest |
```

### R1-sub-05 — GATE-TAPE-01, DECIDE-DEMAND-01, forecast verbs and refusals are each defined twice (high)

**Where.** P5B §32.7–§32.9; P2 §10.7–§10.8; P3A §14.8.

**Finding (grep of the PART-REGISTERS blocks).**

| Item | P2 / P3A | P5B |
|---|---|---|
| GATE-TAPE-01 | P2 §10.8 (a)–(e): weekly tape, ≥ 3 WONDER batches, SCI KPI registered, StatCan `Stale`, 0 late | "Wk1 snapshot manifest + 12/12 fault probes" |
| DECIDE-DEMAND-01 | P3A §14.8: M14–M18; LB > 0 and ≥ 10%; KILL-DEMAND-1 | M2/M4; "> 2% WIS"; KILL-DATA-3 |
| Late registration | 221 (exit 3) | 264 (exit 6) |
| Stale source | 234 (exit 6) | 263 (exit 6) |
| `forecast register` | `--question --dist --rule --baseline` | `--domain --horizon-wk` |

One ID with two pass rules gives two M0 exits. Duplicate refusals break ADJ-14's single registry, and two verb
signatures break §28's generated registry.

**Change.** §10 (P2) owns the forecast registry and tape; §14 (P3A) owns demand decisions. §32 keeps only the
data-lane mechanics and contributes clauses to the owners' gates.

```diff
--- a/planning/plan_parts/P5B.md  @@ §32.9 table
-| `GATE-TAPE-01` | M0 | Exit | Wk1 snapshot manifest + 12/12 fault probes refuse | `KILL-DATA-1` |
+| `GATE-TAPE-01(f)` | M0 | Exit | clause added to §10.8's GATE-TAPE-01: 12/12 planted ingest faults refuse | `KILL-DATA-1` |
-| `DECIDE-DEMAND-01` | M2, M4 | Decide | Per-domain WIS/CRPS vs BL-D0/D-RW (HAC n_eff) | `KILL-DATA-3` |
+| (§14.8 `DECIDE-DEMAND-01`) | M14–M18 | Decide | owned by §14; §32 supplies per-domain tapes and n_eff | `KILL-DEMAND-1` |
--- a/planning/plan_parts/P5B.md  @@ §32.7
-| `FDCARE-REF-263` | `StaleUpstreamLane` | 6 | `EXTERNAL_AUTHORITY` | Pass `--allow-stale` or ingest new pull |
-| `FDCARE-REF-264` | `ForecastBackdatedOrUnproven` | 6 | `EXTERNAL_AUTHORITY` | Register proof before `valid_time` |
+(263 and 264 retired: stale sources are §10's 234 SourceStale; late or unproven registration is §10's 221.)
--- a/planning/plan_parts/P5B.md  @@ §32.8 verbs
-| `fdcare forecast register` | `--domain`, `--horizon-wk` | Appends `ForecastCohort` pre-valid (ref 264) |
-| `fdcare forecast score` | `--cohort`, `--vintage` | Scores vs BL-D0/D-RW/D1; emits gym digest |
-| `fdcare forecast tape` | `--domain`, `--as-of` | Read-only time-travel over vintage triangles |
+| (`fdcare forecast …`, `fdcare tape …`) | §10.8 | owned by §10; §32 adds `--domain` as a lane filter only |
-- **`KILL-DATA-3`:** `DECIDE-DEMAND-01` fails `> 2%` WIS skill over `BL-D0`/`BL-D-RW` in both US and Canada
-  at M4 -> ship deterministic `BL-D0`/`BL-D1` baseline + descriptive CUSUM monitor with zero ML lift claim.
+- (`KILL-DATA-3` retired into §14's KILL-DEMAND-1 and §10's KILL-FCST-1.)
```

### R1-sub-06 — The ingest → main crossing formats are Parquet, which main may not read (high)

**Finding.** P5B §32.4 makes three crossing formats "FDCR … Parquet". P5A §29.4 bans arrow/parquet in main, and
INV-SUB-1 has main re-derive crossing digests with a golden-tested reader. Main (`fdcare-world::atlas`) therefore
cannot read `AssetbaseCore`, vintages or suppression cells without a banned dependency or a hand-built Parquet reader
(codecs, page encodings). **Change.** One FDC-owned columnar crossing format; Parquet stays inside ingest.

```diff
--- a/planning/plan_parts/P5B.md  @@ §32.4 format table
-| `FMT-ASSETBASE-CORE-1` | FDCR Parquet + TOML | `fdcare-ingest::assetbase_core` | L-CORE; SiteId; zero osm_id. |
-| `FMT-ASSETBASE-ODBL-1` | FDCR Parquet + ODbL | `fdcare-ingest::assetbase_odbl` | L-ODBL; separate; joins by ID. |
-| `FMT-SUPP-CELL-1` | FDCR v1 Parquet | `fdcare-ingest::lanes` | L-SUP; [0, 9] intervals; no raw export. |
+| `FMT-COLS-1` | `FDCR` magic, TOML schema header, fixed-width LE columns, dictionary-coded strings, BLAKE3 per column; mmap-able; no compression | `fdcare-core::cols` (S0 reader, golden-tested) | the only crossing layout for tabular data (INV-SUB-1) |
+| `FMT-ASSETBASE-CORE-1` | `FMT-COLS-1` + manifest | `fdcare-ingest::assetbase_core` | L-CORE; SiteId; zero osm_id. |
+| `FMT-ASSETBASE-ODBL-1` | `FMT-COLS-1` + ODbL notice | `fdcare-ingest::assetbase_odbl` | L-ODBL; separate; joins by ID. |
+| `FMT-SUPP-CELL-1` | `FMT-COLS-1` (`lo`,`hi` u32) | `fdcare-ingest::lanes` | L-SUP; [0, 9] intervals; no raw export. |
+Parquet/GeoParquet are ingest-internal only (Overture input, scratch). Publisher checksums use SHA-256
+(`content_sha256`); every CAS id and crossing digest is BLAKE3 (lift L-01).
```

### R1-sub-07 — Posting approval: thousands of per-summary HumanActs inside 24 h of month end (high)

**Where.** P5A §33.3 ADR-FA-06, §33.4, §33.10 BET-FA-1; P3C §25.4, §25.8 KILL-ACCT-1.

**Finding (DERIVATION).** FS-3 runs about 41,600 summaries a year (`X5_cc2_on_B6.md:241`), about 3,467 a month.
Each needs a non-self-sourced document and a human review, all within 24 h of month end. Trustee statements arrive
after month end, so the window misses on the **document and human legs**, not on FA, and KILL-ACCT-1 fires for
non-FA reasons. Authority-minutes (ADJ-1 tier 2) balloon. The holder is "trustee or controller" (`P4.md:680`), not
a "licensed human". **Change.** One reserved act per reviewed **manifest**; the window runs from evidence
completeness; a close calendar raises advisories early.

```diff
--- a/planning/plan_parts/P5A.md  @@ §33.3 ADR-FA-06
-- **ADR-FA-06 — A summary reaches FA only with its evidence triple and a `Reviewed` HumanAct.** The triple is a
+- **ADR-FA-06 — A summary reaches FA only with its evidence triple and a `Reviewed` HumanAct.** The HumanAct may
+  cover a `PostingManifest` (FMT-POSTMAN-1): the Merkle root of the (intent, Workpaper, evidence) digests for one
+  (book, month, family group), with every exception reviewed individually (R1–R5 residual, discrete event,
+  generation > 0, first month of an entity, amount above the adopted materiality line) and a sealed random sample of
+  the rest (sample rate adopted by HumanAct). The holder is the authorized controller or trustee (§27 registry), not
+  a licensee. The triple is a
--- a/planning/plan_parts/P3C.md  @@ §25.8 KILL-ACCT-1
-**KILL-ACCT-1 (M3).** Stop live posting if `INT-FA-DC-001` fails, a monthly batch misses certification within
-24 hours of month-end, or pinned scale p99 exceeds 10 s per post at 100,000 entries.
+**KILL-ACCT-1 (M3).** Stop live posting if `INT-FA-DC-001` fails, a monthly batch misses certification within
+24 hours of its evidence-complete time E (the later of the last required external document's receipt and the
+manifest `Reviewed` act), or pinned scale p99 exceeds 10 s per post at 100,000 entries. Evidence lateness and
+review latency are reported per instrument as DECIDE-ACCT-01 (authority-minutes per book-month), never as a kill.
+**CloseCalendar (DESIGN).** Per book and instrument, the expected arrival day of each external document
+(trustee SLA); a missing document raises an ADJ-3 advisory to the controller before E's target.
```

### R1-sub-08 — No allowlist of FA verbs for the bridge (high)

**Where.** P5A §33.3–§33.8 (verbs only implied); P3C §25.4 (`fa allocate`); FD-FA-00 digests.

**Finding (FACT).** At the pin, `registries/verbs.toml` has 61 `writes = true` verbs, among them `approve`,
`capability`, `principal`, `period`, `close`, `erase`, `payment`, `settle`, `allocate`, `entity`, `book`. The bridge
is one service principal, and FA SoD is HYPOTHESIS-grade until UA-FA-05. An agent-prepared `fa approve` would satisfy
FA's controls from inside FDC and bypass the §27 HumanAct. P3C's `fa allocate` is outside the automaton. **Change.**
A pinned allowlist enforced by the type, INV-P8 style.

```diff
--- a/planning/plan_parts/P5A.md  @@ §33.6 Types
-pub struct FaPin { pub rev: GitRev, pub fa_bin: Digest32, pub exit_table: Digest32, pub robot_schema: Digest32 }
+pub struct FaPin { pub rev: GitRev, pub fa_bin: Digest32, pub exit_table: Digest32, pub robot_schema: Digest32,
+                   pub verb_allowlist: Digest32 }   // registries/fa_verbs.toml (FMT-FAVERBS-1)
+pub enum FaCommand {  // the only commands the bridge can emit; no generic `Raw(argv)`
+    Read(FaReadVerb),                                   // tb, statement, replay, certificate, entry, explain, verify, doctor
+    DocumentManifest { slot: FaKey },                   // only from a Reviewed slot (R1-sub-02)
+    DryRun { slot: FaKey }, Commit { slot: FaKey, plan: Digest32 },  // Reviewed slots only
+}  // `entity add`, `book create`, `period`, `close`, `approve`, `capability`, `principal`, `erase`, `payment`,
+   // `settle`, `allocate` … are run by a named human principal from a HumanAct-adopted BookPlan, never by the bridge
--- a/planning/plan_parts/P5A.md  @@ §33.7
+- **INV-FA-7** The bridge emits only `FaCommand` values; a verb outside `fa_verbs.toml` at the pin has no
+  constructor (`xtask check-fa-verbs`; GATE-FA-LAB-01 planted negative: a crafted `approve` argv is unrepresentable).
--- a/planning/plan_parts/P3C.md  @@ §25.4 table
-| Property delivery and cost allocation | Money-only relief, count separately, `fa allocate` for relative value |
+| Property delivery and cost allocation | Money-only relief, count separately; relative-value allocation is
+  computed in `fdcare-acct` and posted as an ordinary monthly summary (no `fa allocate` from the bridge) |
```

### R1-sub-09 — WONDER/NCHS purpose clause is not modelled; decedent microdata sits in a shippable lane (high)

**Where.** P5B §32.3 ADR-DATA-01/02, §32.6 INV-DATA-3, App E rows 1.01, 1.02, 1.07, 1.08; F.2.

**Finding.** The lane models WONDER suppression (E321) but not the **purpose** clause. As commonly stated, the data
"may be used only for the purpose of health statistical reporting and analysis", with no attempt to identify a person
or establishment (PHS Act §308(d)). **[U]**: not verified locally; R6 says only "WONDER terms" / "use terms" (rows
1.01, 1.02, 1.07, 1.08). Whether commercial deathcare forecasting qualifies is a legal reading the plan assumes
silently. Separately, 1.07 is record-level decedent microdata in `CORE/T1` ("Shippable w/ manifest", F.2), which
conflicts with INV-P10 and the no-reidentification term.

**Change.**

```diff
--- a/planning/plan_parts/P5B.md  @@ §32.10
+| `OPEN-DATA-9` | Counsel · M0 Mo1 | NCHS/WONDER purpose clause ([U], §308(d)) vs FDC uses | Sim/gym calibration and
+  realism only; no tenant-facing or Shadow output derived from L-SUP/1.07 until cleared |
--- a/planning/plan_parts/P5B.md  @@ §32.4 SourceManifest
     pub terms_sha256: [u8; 32],
+    pub purpose_restriction: Option<PurposeClause>,  // e.g. NchsHealthStatistical; checked by G-LANE per sink
--- a/planning/plan_parts/P5B.md  @@ E.1
-| 1.07 | NCHS public-use mortality microdata | Nation 2005+ · annual | CORE/T1 | V | CAL place/marital/educ mix |
+| 1.07 | NCHS public-use mortality microdata | Nation 2005+ · annual | INT/T2 | V | CAL mix; aggregates only cross (no
+  record-level rows in any fixture; OPEN-DATA-9) |
```

### R1-sub-10 — FA's idempotency id includes the principal; a principal rotation defeats safe re-send (high)

**Where.** P5A §33.5 reconciliation ("byte-identical intent under the same key … `already_recorded`"); UA-FA-05.

**Finding (FACT).** `entry_vid(book, principal_scope, idempotency_key)` (`franken_accounting@a9b50b3e:
crates/fa-model/src/ids.rs:158`). Suppose a slot goes `OutcomeUnknown` under principal P1, the principal then rotates
(key rollover, UA-FA-05, incident), and the "byte-identical re-send" goes out under P2. That is a new vid: FA posts a
second entry instead of answering `already_recorded`. The anti-double-post guarantee rests on an unstated condition.

**Change.**

```diff
--- a/planning/plan_parts/P5A.md  @@ §33.6 OutboxRecord
-    pub key: FaKey, pub intent: Digest32, pub workpaper: Digest32, pub evidence: Vec<Digest32>,
+    pub key: FaKey, pub principal_scope: PrincipalRef, pub intent: Digest32, pub workpaper: Digest32,
+    pub evidence: Vec<Digest32>,
--- a/planning/plan_parts/P5A.md  @@ §33.7
+- **G-FA-PRINCIPAL** refuses a principal rotation while any slot is `PlannedAtFa` or `OutcomeUnknown`, and refuses
+  a reconcile or re-send under any principal other than the slot's recorded `principal_scope` (exit 7, 508).
--- a/planning/plan_parts/P5A.md  @@ §33.9
+(16) Rotate the bridge principal with one slot `OutcomeUnknown` → refused; after reconcile under the original
+principal the rotation proceeds and no second entry exists.
```

### R1-sub-11 — The edition type cannot enforce "two distinct humans" (high)

**Where.** P3C §24.4 `Edition { curator: HumanRoleKey, verifier: Option<HumanRoleKey>, … }`; INV-LAW-3; ADJ-9.

**Finding.** `Option` lets an edition be marked Verified with no verifier. A *role* key also does not prove a
*different person*: one human can hold both curator and verifier roles. X5 specified `HumanId` for both. The settled
ADJ-9 control (curator ≠ verifier, non-author) is exactly the one the type leaves open, and it is the M0 Shadow
qualification.

**Change.** Make the illegal state unrepresentable and add the planted negative.

```diff
--- a/planning/plan_parts/P3C.md  @@ §24.4
-    curator: HumanRoleKey,
-    verifier: Option<HumanRoleKey>,
-    verification: VerificationState,
+    verification: VerificationState,   // the only place curator/verifier live
@@
+enum VerificationState {
+    Synthetic, Assumed, Unverified { curator: HumanId },
+    Verified { curator: HumanId, verifier: HumanId, coi: CoiDeclarationRef, read_digest: Digest32,
+               verified_at: CivilInstant },          // constructor refuses curator == verifier (person-level)
+    Superseded { by: EditionId },
+}
--- a/planning/plan_parts/P3C.md  @@ §24.8 GATE-LAW-EDITION-01
-refusals for bad version, date and world. Test overlapping effective periods and a stale Shadow packet.
+refusals for bad version, date and world. Test overlapping effective periods, a stale Shadow packet, and a planted
+edition whose curator and verifier roles resolve to the same `HumanId` (must stay Unverified).
```

### R1-sub-12 — GATE-DATA-01's 100 cells leave out PII, the rider and the agent-context sink (high)

**Where.** P5B §32.9 GATE-DATA-01 (5 lanes × 5 sinks × 2 × 2 = 100; "Every forbidden cell (… **PII, rider
export**) MUST refuse").

**Finding.** PII and the rider are not lanes, so the 100 cells omit them although the text forbids them. The sinks
also omit the **agent/LLM context** (§29.7: no PII in prompts), **public release** (where ODbL and rider obligations
bite), the **upstream patch outbox** (§31.6) and gym receipts. There are no positive controls, so the gate passes a
firewall that refuses everything.

**Change.**

```diff
--- a/planning/plan_parts/P5B.md  @@ §32.9 GATE-DATA-01
-- **`GATE-DATA-01` (`X4 A-6`):** Enumerates `5 lanes × 5 sinks` (fixture, FA outbox, MCP payload, log, error
-  text) `× 2 encodings` (raw, serialized/derived) `× 2 paths` (ingest, read) = `100` cells. Every forbidden
+- **`GATE-DATA-01` (`X4 A-6`):** Enumerates `7 classes` (5 lanes + `PII` + `RiderBound` artifact) `× 8 sinks`
+  (fixture, FA outbox, MCP payload, log, error text, agent/LLM context, public release, upstream patch) `× 2
+  encodings` (raw, serialized/derived) `× 2 paths` (ingest, read) = `224` cells, each labelled allowed or forbidden
+  in `registries/lane_sink_matrix.toml`. Every forbidden
@@
-  MUST refuse (`exit 7`, `0` escapes). If statistical leak bounds are sampled, `n >= 59/family` (`0/59` CP95
+  MUST refuse (`exit 7`, `0` escapes) and every allowed cell MUST pass (`0` false refusals). If statistical leak
+  bounds are sampled, `n >= 59/family` (`0/59` CP95
```

---
## Medium

**R1-sub-13 — KILL-SUB-2's fallback contradicts §29.4; fsqlite has already moved.** The fallback, "a projection-only
crate on fsqlite's 0.7 line", puts fsqlite in main (banned by §29.4) as a 13th crate (the atlas has 12 at M1). FACT:
frankensqlite HEAD moved to `asupersync = "0.7.0"` in `2fd94f0f7` (2026-11-27); `v0.5.1` still pins `0.6.2`.
```diff
-  a projection-only crate on fsqlite's 0.7 line by ADR (the 13th-crate rule, §30.3), else in-memory indexes.
+  a `projection` closure (own workspace like `ingest`, fsqlite on its 0.7 line) whose outputs cross by
+  INV-SUB-1 formats; fsqlite enters main only by an ADR that amends §29.4, after UA-FSQL-1 is released and
+  GATE-SUB-01 shows one asupersync id. (fsqlite HEAD `2fd94f0f7` already depends on 0.7.0; v0.5.1 does not.)
```

**R1-sub-14 — Unify the card vocabulary across P3C §21 and P5A §31.** P3C's `PhysicsCard { pin: CorpusPin }`, 181
CardOutsideSupport and G-ASSET-DOMAIN duplicate P5A's `CardPin`/`SurfaceArtifact`, 533 OutsideValidityBox and
G-CARD-BOX. P3C ADR-ASSET-02 pins matdb "through `fdcare-bridge::frankensim`". In P5A, data cards live in
`fdcare-world::cards` (`xtask cards sync`), and that bridge is the M2 binary airlock; world → bridge would also be a
GATE-LAYER-01 back-edge. "GATE-FSIM-GRAD" does not exist (P5A: DECIDE-FSIM-02).
```diff
--- P3C §21.3 ADR-ASSET-02
-Pin matdb cards and worker scenes through `fdcare-bridge::frankensim`.
+Read matdb cards through `fdcare-world::cards` at FD-FSIM-DATA (FMT-CARDPIN-1); worker scenes and binary runs go
+through `fdcare-bridge::frankensim` (M2) and reach the world only as FMT-SURF-1 surfaces.
--- P3C §21.4
-struct PhysicsCard {
-    pin: CorpusPin,
+struct EquipmentCard {          // a decision projection over FMT-SURF-1 surfaces and CardClaims (§31.8)
+    surfaces: Vec<Digest32>, cards: CardPin,
--- P3C §21.6
-| FDCARE-REF-181 | CardOutsideSupport | 3 | Use supported operating evidence or request verification |
+(181 retired: off-box queries are §31's 533 OutsideValidityBox; G-ASSET-DOMAIN delegates to G-CARD-BOX.)
--- P3C §21.8 DECIDE-ASSET-01
-constraint in a planted case (ADJ-11, GATE-FSIM-GRAD). Show affected and reference cost separately.
+constraint in a planted case (ADJ-11, DECIDE-FSIM-02). Show affected and reference cost separately.
```

**R1-sub-15 — GATE-TWIN-01's pass probability is per state; the gate is joint.** The per-state figures
(0.997/0.894/0.647/0.137) are correct, but all three states must pass: joint 0.991/0.715/0.271/0.003 (exact
binomial, re-run). A true 97% resolver fails 28.5% of the time; ≥ 56/60 per state gives 0.901 at 0.97, 0.020 at 0.90.
```diff
-random renders; entity-resolution audit `>= 57/60` per state in CT, CO, NY has exact binomial pass
-probability `0.997 / 0.894 / 0.647 / 0.137` at true precision `0.99 / 0.97 / 0.95 / 0.90`.
+random renders; entity-resolution audit `>= 56/60` in each of CT, CO, NY: joint exact-binomial pass probability
+`0.999 / 0.901 / 0.551 / 0.020` at true precision `0.99 / 0.97 / 0.95 / 0.90` (DERIVATION, independent states).
```

**R1-sub-16 — GATE-PUB-01 makes M0 exit wait on SCI's calendar.** The M0 exit needs "≥ 95% blind Q4-2026 EX-99.1
fidelity", a release P2 §10.8(c) dates to February 2027. Keep it blind, on a document that exists.
```diff
-| `GATE-PUB-01` | M0 | Exit | 8/8 `KAT-DC-19` + `KAT-DC-20` + >=95% Q4-26 fidelity | `KILL-DATA-2` |
+| `GATE-PUB-01` | M0 | Exit | 8/8 `KAT-DC-19` + `KAT-DC-20` + >=95% fidelity on a sealed holdout (Q3-26 SCI and
+  Carriage EX-99.1, hashed into the sealer at M0 wk 1, unseen by parser authors) | `KILL-DATA-2` |
+| `GATE-PUB-02` | M1 | Exit | >=95% on Q4-26 EX-99.1 within 10 business days of filing | `KILL-DATA-2` |
```

**R1-sub-17 — A stale lane is a knowledge state, not a conflict.** 263 (exit 6, "`--allow-stale`") contradicts ADJ-8
(`Stale` is a state) and spine §S10 (partial results exit 0 or 4), and the flag lets an agent silence a guard. Reads
return exit 4 with `freshness_state: Stale`; only gate-eligible scoring refuses (234). Diff: R1-sub-05 retires 263.

**R1-sub-18 — THC Atlas 4.14 deviates from ADJ-12 in prose.** ADJ-12 rules "THC is T1"; P5B quarantines it to L-INT.
With "no licence stated" (E353), fail-closed is right, but spine §S7 sends deviations to the lead.
```diff
-  internal calibration only — including **THC Atlas `4.14`**, catalog `T1` with no stated licence,
-  quarantined here until licence confirmation per `X4 A-14`, and **FL FGDL `4.15`** with Find-a-Grave
+  internal calibration only — including **FL FGDL `4.15`** with Find-a-Grave
+  ... **THC Atlas `4.14`** is T1 per ADJ-12; LEAD-ASK-DATA-1 (filed) proposes amending ADJ-12 to hold it in
+  `L-INT` until OPEN-DATA-3 confirms reuse terms. Until the lead rules, G-LANE treats it as `licence_confirmed =
+  false` (no export, no fixture), which is behaviour-equivalent and does not rewrite the ruling.
```

**R1-sub-19 — Licensee rosters bring living natural persons into the shippable lane.** CT 3.08 and CO 3.09 (T0) and
IL 3.06 (ODbL) list individual licensees, not only establishments. INV-DATA-7 strips only home addresses and parcel
owners, and L-CORE ships. INV-WORK-4 already wants opaque staff handles in public artifacts.
```diff
--- P5B §32.6 INV-DATA-7
-- **`INV-DATA-7` (Pre-persistence PII stripping):** Personal names, dates of birth/death, individual licensee
-  home addresses, parcel owner names, and scraped memorial fields MUST be stripped before disk persistence
+- **`INV-DATA-7` (Pre-persistence PII stripping):** Personal names, dates of birth/death, individual licensee
+  records (any row whose licence holder is a natural person: kept only in `L-INT` for §22 spot checks, never in
+  `L-CORE`, fixtures or releases), parcel owner names, and scraped memorial fields MUST be stripped before disk
+  persistence
```

**R1-sub-20 — The C2 test topology breaks the 64-spare rule; book count should come from packing.** FS-3 C2 is
207–244 entities with no book count; in one book that leaves 12–49 spares, so 504 fires on the test topology inside
GATE-FA-TOPO-01. "⌈695/192⌉ = 4" is only a lower bound: whole-jurisdiction packing has 73–110 spare codes in total.
TX ≈ 70 is the largest state (`X5_cc2_on_B6.md:241`), so 4 is likely; prove it.
```diff
-| FS-3 default | 4 US regional USD + 1 CAD | US 84 OC + 46 PNF + 38 CMS + 489 PC + 1–38 PRE = 658–695 | ⌈695/192⌉ |
+| FS-3 default | n US regional USD + 1 CAD; n = minimal whole-jurisdiction packing (expected 4; 5 pre-named) | US 84 OC
+  + 46 PNF + 38 CMS + 489 PC + 1–38 PRE = 658–695 | packing witness in GATE-FA-TOPO-01 |
-| FS-3 C2 (test) | master trusts + per-cemetery `fund` + C4 | US 84 + 46 + 38 + 38 + 1–38 = 207–244 | invariance |
+| FS-3 C2 (test) | same n regional books as default | 207–244 (≈ 52–61 per book) | invariance; only trust form differs |
```

**R1-sub-21 — The CAD book has no accounting basis.** The 11 policy objects are US-GAAP-shaped (ASC 606/810); Park
Lawn reports under IFRS (R4 §3) and private operators may use ASPE. GATE-ACCT-INVAR-01 never names the CAD book.
```diff
--- P5A §33.6 BookPlan
-    pub book: BookCode, pub functional_unit: Currency, pub jurisdictions: Vec<Jurisdiction>,
+    pub book: BookCode, pub functional_unit: Currency, pub basis: ReportingBasis /* UsGaap | Ifrs | Aspe */,
+    pub jurisdictions: Vec<Jurisdiction>,
--- P3C §25.8 GATE-ACCT-INVAR-01
-On each identical economic event tape, vary each of the 11 policy objects,
+On each identical economic event tape and on every book basis (US-GAAP books and the CAD book), vary each policy
+object applicable to that basis (`registries/policy_objects.toml` declares applicability),
```

**R1-sub-22 — Two verb families for the same bridge actions.** P3C §25.7 has `fdcare finance prepare --book --period`
and `finance reconcile --occurrence`. P5A §33.8 has `fdcare fa submit --prepare <intent>` and `fa reconcile --key`.
Robot-docs (§28) would list two reconcile paths with different keys for one slot.
```diff
--- P3C §25.7
-| `fdcare finance reconcile --occurrence ID` | Certified observed status, ambiguity or safe query with pin and key |
+| (`fdcare fa reconcile --key K`, §33.8) | the only reconcile verb; `finance explain` links to it by key |
-| `fdcare finance prepare --book ID --period YYYY-MM` | Workpaper and intent, blockers and review |
+| `fdcare finance compile --book ID --period YYYY-MM` | Workpaper and intents (slots `Planned`); `fa submit` prepares |
```

**R1-sub-23 — GATE-AS-RUN-01's "crash and restart" needs a process-level harness.** LabRuntime schedules, cancels and
injects panics in one process; it does not kill a process, tear a write or lose an fsync on the custody file. The
12 fed oracles are also unnamed (E110).
```diff
-`LedgerWriter` appending to the custody cell under cancel, crash and restart (no lost or duplicated custody event;
+`LedgerWriter` appending to the custody cell under (a1) LabRuntime cancellation and injected panic at every await
+point, and (a2) process kill at 1,000 seeded byte offsets with a fault-injecting `Store` (torn write, fsync error,
+ENOSPC), each restart recovering a prefix-closed hash chain (no lost or duplicated custody event;
@@
-digest within the pin; only the 12 fed oracles count (E110).
+digest within the pin; only the 12 fed oracles count (E110), listed by name in the gate record at the pin.
```

**R1-sub-24 — The key grammar is under-specified at the edges.** (i) P3C's "occurrence-specific slots" do not fit
`slot ≤ 6 B`. (ii) `g<gen> ≤ 3 B` caps at g99; `next_gen: u8` allows 255. (iii) `book ≤ 12 B` must encode currency and
region. Max 60 B holds (example 55 B, `printf | wc -c`).
```diff
-- **Key length (DERIVATION).** `fdcare1:` (8 B, with its colon) + book ≤ 12 + slot ≤ 6 + entity ≤ 9 + family ≤ 10
+- **Key grammar (FMT-FAKEY-1, ABNF in the FMT).** `fdcare1:` book (`BK-<CCY>-<REG>`, ≤ 12) `:` slot (`m` monthly |
+  `e` + base32 occurrence index ≤ 5, registered in the outbox) `:` entity ≤ 9 `:` family ≤ 10 `:` `YYYY-MM` `:`
+  `g` + 0–99 (gen ≥ 100 refused, 507). Max 60 B, proved by `xtask fakey max-len`. Length:
+  `fdcare1:` (8 B, with its colon) + book ≤ 12 + slot ≤ 6 + entity ≤ 9 + family ≤ 10
```

**R1-sub-25 — `pytrends` is an unofficial scraper.** Row 9.09 lists "Google Trends API / pytrends" (R6: "Google
ToS"); pytrends automates the consumer web UI, and INV-DATA-6 bans crawlers only for T3 and CAPTCHA portals.
```diff
-| 9.09 | Google Trends API / pytrends | State/DMA · 5-yr JSON | INT/T2 | V | DRV weak signal (manual) |
+| 9.09 | Google Trends API (alpha, by grant) or manual UI export | State/DMA · 5-yr JSON | INT/T2 | V | DRV weak
+  signal; `pytrends` and other unofficial clients are in `excluded_sources.toml` (as tooling, ref 257) |
```

**R1-sub-26 — New feature: statute-watch and terms-drift lanes.** ADR-LAW-02 says new source text "opens an edition
review" but nothing *detects* it (FL ch. 2026-50, OPEN-LAW-2), and nothing acts on a changed `terms_sha256`. Both can
reuse ADR-DATA-02's snapshotter.
```diff
--- P3C §24.3 ADR-LAW-02 (append)
+Every edition's `sources` are registered as snapshot sources (`fdcare-ingest::sources`, cadence per topic); a
+changed content digest opens an edition review automatically and marks dependent Shadow packets stale (114).
--- P5B §32.6 (new guard)
+**G-TERMS-DRIFT:** a pull whose `terms_sha256` differs from the last admitted one is quarantined (260) until a human
+re-reads the terms and re-admits the lane; earlier vintages stay valid under their own terms digest.
```

**R1-sub-27 — WS-COOLER-DC trajectories leave the card validity boxes.** Coil: T_box 268.15–293.15 K (E180);
doorway: T_cold 233.15–288.15 K (E181). Hours to FL's 277.6 K or WA's 282.0 K stay inside; long outages and
post-restore pull-down cross 288–293 K, where the cards refuse (533).
```diff
--- P5A §31.7 WS-COOLER-DC
-kWh a day, hours to a bound after a power or door failure. The bound comes from the `fdcare-law` edition (E265).
+kWh a day, hours to a bound after a power or door failure. The bound comes from the `fdcare-law` edition (E265).
+A trajectory is truncated where any input card's box ends (doorway 288.15 K, coil 293.15 K): the output carries
+`valid_until` and an Indeterminate tail, never an extrapolation; pull-down sizing above the box uses a declared
+conservative envelope (§21 KILL-ASSET-1) until a card covers it.
```

**R1-sub-28 — Register the matdb data licences.** F.1 lists software only, but the kitchen-v1 coil card is
"CC-BY-4.0-Literatur…" (E180), which needs attribution downstream; FMT-SURF-1 has no licence field.
```diff
--- P5B F.1 (new rows)
+| matdb `kitchen-v1` (coil, doorway) | per-manifest; coil CC-BY-4.0 (E180) | attribution carried into twins/surfaces |
+| matdb `seed-v1` packs read (§31.5) | per-manifest `redistribution` (E163) | only `permitted` packs leave the host |
--- P5A §31.8 SurfaceHeader
-    pub inputs: Vec<(InputKind, String, Digest32)>,   // card pins, scene and law editions by digest
+    pub inputs: Vec<(InputKind, String, Digest32, LicenceRef)>,   // + licence and attribution of each input
```

---

## Low

| ID | Finding (evidence) | Change |
|---|---|---|
| R1-sub-29 | `MissingShutdown { interpolated_est: Option<f64> }` puts an imputed float in an observation (INV-P2) | No number in the cell; interpolation is a separate ModelledUncalibrated Claim |
| R1-sub-30 | §31.4 uses 3 retorts; ADJ-6 fixes 2. At 2: 72.5% a year, 87.0% at the ×1.2 peak (re-run); the conclusion holds. "$11k" rests on B4's unsourced $420 (ADJ P8). E283 cold case is 25 therms vs 20 from 12 + 8/n | Re-derive on ADJ-6; drop the $420 figure; flag the preheat conflict in GATE-PHYS-01 inputs |
| R1-sub-31 | Lift paths omit `crates/` (`git show 09fa00f3ff:fs-blake3/src/lib.rs` fails). Line counts verified (806; 1,702; 171; 1,399). HEADs moved: FrankenSim `3d50103dcd` (plan `6949209bd1`), FA `1a8b673b` | Full paths in FMT-LIFT-1; timestamp "HEAD at read" |
| R1-sub-32 | P5B omits SCI's 17,106K residual (P3C §25.8 keeps it beside 14,559K). "$1K" footing (P5B) vs exact (P3C). "≤ 4.2%" (§32.1) is underived (E376: 8.3%). Power at n_eff 18.8 is 0.58, not 0.60 | Add 17,106K as `conflicted`; one ±1K rounding rule in both; derive or drop 4.2%; print 0.40–0.58 |
| R1-sub-33 | Spine §S7.1 cites "C044, PARTIAL"; MOR_CLAIMS has C044 and C043 **HYPOTHESIS** (P3C §23.1 is right) | Lead corrects the spine label |
| R1-sub-34 | KILL-LAW-3's "approved FS-3 budget" has no number; KILL-DATA-3 needs Canada while StatCan is silent since 2026-07-09; §25.8's parity gate has no ID | Budget in curator-hours per verified cell per quarter; Canada = Indeterminate; cite GATE-PUB-01 |
| R1-sub-35 | GATE-LAW-KAT-01 tests only the TX year-3 case; E249 also gives the year-1 floor and the seller-solicited full refund | Add KAT TX-02 and TX-03 |
| R1-sub-36 | WONDER TSV scope "state + top-50 metro counties" may miss the wedge's TX calibration counties (X4 A-9); small monthly cells suppress | Add the wedge counties; fall back to quarter × county where months suppress |
| R1-sub-37 | New feature: FA moved 1,121 commits past mining's pin (E070) and again today; drift shows only at re-pin | Weekly Oracle GATE-FA-LAB-01 run on FA HEAD in a scratch book; drift report per verb/exit |

---

## Checks that passed

FA at `a9b50b3e`: one currency per book (`verbs.toml:884`); 256 entities and 32-B codes (`genesis.rs:110-111`);
detail limits 128 rows, 32 legs, 8,192 B (`external_subledger.rs:38-40`); key ≤ 64 B (`limits.toml:34-35`); no exit
1 or 9. Arithmetic re-run: [73, 110] headroom; 658–695; 866.7 per book-month; 0.48 h, 2.41 h, 25.8 h; 55-B key;
E246, E249, E257, E273 identities; 2.49%; 82.4–88.3%; 13.9%; 0.997%; τ = 7.78 h; t_b = 1.10 h; 857.6 M. asupersync:
`bafdd9972` is in no tag; toolchain `nightly-2026-08-31`. Refusals: 180–195 do not collide with P3A/P3B; 501–509
numbers agree; 510–549 have no overlap. No verb here lets an agent move trust money or record a HumanAct; the
book-of-record write paths are the ones fixed by R1-sub-02, -03 and -08.
