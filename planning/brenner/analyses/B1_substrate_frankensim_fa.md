# B1 — Substrate, consumption, FrankenSim/matdb expansion and the accounting bridge (PU-1 / PU-8)

| Field | Value |
|---|---|
| Pass | **B1**, pane cc_1, session `RS-20261128-how-should-frankendeathcare-be`, parent Q-001 |
| Pivotal question | How FrankenDeathcare (FDC) builds on asupersync, the franken suite, FrankenSim (with matdb) and franken_accounting (FA): crate map, posture per dependency, pin policy, how one asupersync `Cx` is reached, prefix, media lanes, matdb expansion and worker studies, and the FA bridge. |
| Inputs read | `intake/question_of_record.md`; `intake/MO-PASS-B1-B7.md`; `MOR_CASE.md` (header, Parts A and B in full; Part C rows E200–E239, E265–E292, E329–E352, E373–E376; corrections; unknowns); digests R3 (§0, §2.2–2.3, §4.15, §5, §6, §7), R4 (§0, §1.13, §2, §4, §6, §8, §9), R5 (§0, §3, §4); forestry's B1 and its cross-examination X2 (`franken_forestry/planning/brenner/analyses/B1_substrate_consumption_and_frankensim.md`, `X2_agy1_on_B1.md`) for lessons. Primary sources: listed per execution in §3.1. |
| Commits checked (`git log -1`, 2026-11-28 ≈20:00Z) | asupersync `a97b22e9c` (v0.7.0-240; MOR pin `22b64e628` is v0.7.0-231); frankensim `09fa00f3ff` (170 dirty paths); franken_accounting `a9b50b3e` (= MOR pin, 0 commits since); frankensqlite `25f5e5cce` (v0.5.1-613); frankensearch `cbd8e88c` (crates-v0.8.0-362); franken_markdown `a59ba096` (v0.9.0-43); fastmcp_rust v0.14.0; franken_ocr v0.10.0-1; franken_whisper v0.12.1. franken_forestry is not a git repo. |
| Beads filed | H-B1-A `bb-45e`, H-B1-B `bb-d7b`, H-B1-C `bb-e5x` (third alternative), H-B1-D `bb-27x`, H-B1-E `bb-x90`, H-B1-F `bb-pb3`, H-B1-G `bb-quq` (third alternative), H-B1-H `bb-8s9`, H-B1-I `bb-x5e`, H-B1-J `bb-jgp` (third alternative). Verdicts written back with `br update` (§5). |
| Probe script | `deliverables/scripts/b1_substrate_probe.py` (read-only, `python3 -I`; sections P1–P6). Run with the crates.io JSON cache as argument; output quoted in §3.1. No cargo was run. |
| Label legend | **FACT**: verified and cited (`path:line`, E###, or execution X-B1-n). **DESIGN**: proposed. **HYPOTHESIS**: testable; test named. **TARGET**: measurable goal. **OPEN**: unresolved, with a fail-closed default. **ASSUMED**: a stated Fermi input. **[U]**: literature or external fact not verified locally. |

---

## 0. Verdict

| ID | Hypothesis (one line) | Verdict | Conf. | Role in final design |
|---|---|---|---|---|
| H-B1-A | Copy mining: asupersync `=0.6.2`, fsqlite in the main graph, FrankenSim lift-only, FA subprocess | **DOWNGRADE** | medium | Pattern source (stack lock, lift registry, provenance headers, FA subprocess). 0.6.2 is allowed only inside the confined ingest workspace. |
| H-B1-B | One asupersync `=0.7.0` in `fdcare-runtime`, Cx-free kernels, airlocks, no fsqlite at M0 | **SURVIVE (amended)** | medium | **Core posture.** Amendments: asupersync must run in M0 (GATE-AS-RUN-01); service handles passed explicitly (0.7.0 child-region defect); in-memory projections through M2. |
| H-B1-C (`third_alternative`) | Federation: main links only std + asupersync + FDC; every capability is a pinned binary | **DOWNGRADE** | medium | Becomes the **airlock rule** for every runtime-bearing foundation (FA, OCR, ASR, MCP, search, and FrankenSim through its own `frankensim` binary). Killed for numerics (fsci has no binary and sits on hot paths). |
| H-B1-D | Runtime-late: no asupersync in M0 | **KILL** | high | — (mining shows it ends in "consume nothing"). Its "kernels are Cx-free" half lives in B. |
| H-B1-E | FrankenSim lift-only, nothing upstream | **KILL** (as posture) | high | Its lift list survives inside F. |
| H-B1-F | Upstream physical card data + oracle tests; downstream twins; Data posture; worker surfaces ≤ Estimated | **SURVIVE (amended)** | medium | **FrankenSim posture.** Amendments: the first worker is the pinned `frankensim` binary driven by scene files (no FDC worker crate); legal thresholds live in rule packs, not cards; studies ranked by decision value (WS-COOLER, WS-RETORT-SHELL first); new tooling ask UA-FSIM-25 (surrogate archetype namespace). |
| H-B1-G (`third_alternative`) | FrankenSim hosts a deathcare facility-physics program, like the kitchen twin | **DOWNGRADE** | medium | **Graduation path only**: after Component v1, GATE-FSIM-RECONV, and evidence that physics moves ≥ 2% of FS-1 cost or binds a safety constraint. Today physics-sensitive cost is 0.28–0.47% of FS-1 revenue (X-B1-13). |
| H-B1-H | FA is the only book of record via `fa`/`fad` subprocess; trusts as entities; no PII | **SURVIVE (amended)** | medium | **Book of record for Real/Shadow worlds**, merged with J. FA is not on the Sim/gym critical path. |
| H-B1-I | FDC builds its own GL | **KILL** | high | — ("Never fork FA, never build a GL", E033). |
| H-B1-J (`third_alternative`) | Accounting is a compiled projection: events → pure policy compiler → FA-format intents; Sim folds intents in-process; FA records Real/Shadow | **SURVIVE (amended)** | medium | **Accounting architecture.** Amendments: the Sim fold has no periods, corrections or certificates and is refused outside `WorldKind::Sim`; a KAT equivalence gate (compiler fold = FA trial balance, 0 differences). |

**Net answer (DESIGN).**

1. **Main closure** on `nightly-2026-08-31` with zero own `#![feature]`. Exactly one asupersync package id, `=0.7.0` (checksum `dd9be531…`, E102). Only `fdcare-runtime` names `asupersync::Cx`. Consumed in-process: fsci-stats/fsci-opt `=0.5.1` (no asupersync edge, X-B1-4). franken-decision/franken-evidence `=0.7.0` (serde only) are optional and not used before M2. No fsqlite, fastmcp, frankensearch, FA crate or FrankenSim crate in main.
2. **Six postures:** Consume (exact crates.io pin), Lift (file-level, provenance header), Data (FrankenSim matdb TSV read at a pinned commit), Airlock (pinned binary, robot NDJSON, content-addressed artifacts), Oracle (dev/lab only), Pattern.
3. **Workspaces.**
   - **main** (12 crates through M1).
   - **ingest:** `fdcare-ingest`. May link fsqlite `=0.5.1` read-only for GeoPackage, with asupersync 0.6.2 confined there. It emits a sealed, content-addressed **Assetbase** snapshot.
   - **mcp satellite** (M2; fastmcp `=0.14.0` / asupersync 0.6.2).
   - **scenes:** data, not a crate. These are `frankensim system` scene files run by a pinned `frankensim` binary.
4. **asupersync runs in M0.** The custody-ledger writer and the episode runner each carry a LabRuntime suite on the pinned 0.7.0 (GATE-AS-RUN-01), so FDC cannot repeat mining's "no crate runs asupersync" (E044).
5. **FrankenSim:**
   - Lift only runtime-free files: fs-blake3; fs-rand `philox.rs`; the fs-math det/extended/dd triple; fs-eproc.
   - Read matdb seed-v1 and kitchen-v1 as **Data**.
   - Contribute upstream only physical card data plus oracle tests on existing laws (refractories, mercury, flue species, embalming chemicals, reference body composition — the last pending the owner's ruling).
   - Drive the pinned `frankensim system` binary for two decision-relevant studies (body cooling/warm-up; retort shell heat-up). Every surface is ≤ Estimated and `NoRegulatoryCertification`.
6. **Accounting:**
   - FDC's event ledger is the authority for operational facts (custody, contracts, payments, deposits, deliveries, spaces).
   - `fdcare-acct` compiles events, under a versioned policy object and rule pack, into FA-format monthly summary intents.
   - Sealed worlds fold the intents in-process. FA, by subprocess, is the only book of record for Real/Shadow books.
   - No decedent or family PII ever reaches FA.
   - FS-1 and FS-2 fit FA's 256-entity cap. FS-3 fits only under a master-trust topology: 216 entities, versus 668 with a care trust per cemetery (X-B1-15).
7. **Prefix `fdcare-`** for crates, binaries (`fdcare`, `fdcared`, `fdcare-sealer`, `fdcare-mcp`) and matdb pack ids. Refusals are `FDCARE-REF-nnn`. crates.io `fdcare`, `fdcare-core` and `fdcared` return 404 (X-B1-4).
8. **Media lanes:**
   - Printed OCR (`focr` binary) is admitted, with outputs as `Assertion` until reviewed.
   - Handwriting is human-in-the-loop: `trocr` is descriptor-only (E135).
   - Telephone ASR (`fw` binary) is **unverified**: no 8 kHz WER or DER is published (E136). Transcripts are advisory only and never evidence of identity or authorization.

---

## 1. The paradox in B1's terms

The owner asks for one substrate: "built on asupersync and the franken suite", "really leverage and expand on frankensim" (E002). The suite is not one substrate today.

- **Four asupersync universes.**
  - 0.5.0: FA, franken_whisper, franken_ocr (E073, E120).
  - 0.6.2: crates.io fsqlite 0.5.1, fastmcp 0.14.0, frankensearch 0.8.0, franken_markdown `batch` (X-B1-4).
  - 0.7.0: frankentui, fsci, fp, fnp, ftts, fsqlite HEAD (E120, X-B1-6).
  - FrankenSim's working lock holds **two** ids at once, registry 0.6.2 and path 0.7.0 (X-B1-7).
- **Three toolchains:** suite `nightly-2026-08-31`; FrankenSim `nightly-2026-07-06`; fastmcp and focr `nightly-2026-08-25`.
- **Readiness.** FrankenSim has 0 capabilities at L3 or above and a not-green last suite receipt (E149, E152), and zero deathcare content (X-B1-7). FA self-reports RED, caps books at 256 entities and has no packs, ASC 606, fair value or VIE consolidation (E071, E078, E086–E088).

Either FDC links the suite into one graph and inherits its non-convergence, or it isolates everything and "built on" becomes "built beside". Mining took the second road by accident: its plan said "Consume, never fork", its code consumes nothing, and after 30 days and 612,704 lines no crate runs asupersync (E036, E042, E044; forestry lesson L3, E067).

Two further facts complicate B1:

- **FrankenSim's value is small.** Physics-sensitive operating cost in an FS-1 cluster (crematory gas, refractory wear, cooler energy) is 0.28–0.47% of cluster revenue (X-B1-13). So "really leverage FrankenSim" cannot honestly mean "physics is the core of the twin".
- **The gym needs the books before FA can certify them.** Sealed worlds need deterministic statements every episode, while FA is RED and lives on a third runtime.

The resolution has four parts:

1. Consume only where a closure is clean.
2. Airlock where it is not.
3. Make the FrankenSim expansion flow upstream as **data** (cards, oracle tests, scene files), not as Cargo edges.
4. Make accounting a compiled projection that FA records, not a service the gym waits on.

---

## 2. Hypotheses

Each hypothesis is listed with its claim, mechanism, falsifier, expected evidence and cheapest discriminating test (CDT). Full text is in the beads.

**Cluster R — runtime and consumption**

- **H-B1-A (baseline, `proposed`)** — *Copy mining.*
  - **Claim and mechanism:** one asupersync `=0.6.2`, the only universe in which crates.io fsqlite, fastmcp and frankensearch compose in-process today; fsqlite in main; FrankenSim lift-only; FA subprocess.
  - **Falsifier:** 0.6.2 is stranded, or lacks fixes FDC needs that 0.7.0 has.
  - **CDT:** a P1 universe table plus the v0.7.0 "Fixed" list, checked against FDC's needs (determinism gate, ledger writer).
- **H-B1-B (`proposed`)** — *Sibling-convergent 0.7.0 with airlocks.*
  - **Claim and mechanism:** one `=0.7.0` in `fdcare-runtime`, Cx-free kernels, no fsqlite in main at M0.
  - **Falsifier:** an M0 need for in-process SQL, MCP or search; or a second asupersync id enters indirectly.
  - **CDT:** a Fermi of M0 projection memory (P5), plus the published requirement table.
- **H-B1-C (`third_alternative`)** — *Federation of pinned binaries.*
  - **Claim and mechanism:** no library edges besides asupersync, so version universes stop mattering.
  - **Falsifier:** a hot path called ≥ 10⁵ times per episode goes over IPC; or a needed capability has no binary.
  - **CDT:** check binary existence for fsci; estimate the call rate of numerics in a DES episode.
- **H-B1-D (`proposed`)** — *Runtime-late.*
  - **Claim:** no asupersync in M0; adopt it at M1.
  - **Falsifier:** mining's outcome (E044), plus the owner's requirement (E002).
  - **CDT:** read mining's runtime admission record.

**Cluster S — FrankenSim and matdb**

- **H-B1-E (baseline, `proposed`)** — *Lift-only, nothing upstream.*
  - **Falsifier:** the owner asks to expand matdb, and cards with existing consuming laws are on FrankenSim's accepted-work menu (E153).
  - **CDT:** read Rule 1's menu; list candidate cards against their consuming laws (R3 §5.2).
- **H-B1-F (`proposed`)** — *Cards upstream, twins downstream, Data posture, worker surfaces ≤ Estimated, gym never calls the worker.*
  - **Falsifier:** (1) no upstream card lands within 12 weeks; (2) the worker cannot be built at a pin; (3) no surface changes any FS-1 decision.
  - **CDT:** can FrankenSim's existing CLI run a deathcare study as data (X-B1-9)? Does a cycle-time error flip a retort decision (P3)?
- **H-B1-G (`third_alternative`)** — *FrankenSim hosts a deathcare facility-physics program* (deathcare-v1 corpus, Components, claims registry), following the kitchen precedent.
  - **Falsifier:** physics value is too small to justify putting FDC's critical path inside another repo's convergence epic; Rule 1; FrankenSim maturity.
  - **CDT:** which crates FrankenSim added after the 2026-11-09 rules (X-B1-8), and the P2 value share.

**Cluster F — accounting bridge**

- **H-B1-H (`proposed`, R4)** — *FA is the sole book of record via subprocess, from M1.* Monthly summaries per (book, entity, family, month); trusts as entities; no PII.
  - **Falsifier:** the FA-ACC-DC kit fails at the pin; FS-3 exceeds 256 entities; FA is still RED at M3.
  - **CDT:** entity count per flagship (P4).
- **H-B1-I (`proposed`)** — *Own GL.*
  - **Falsifier:** mining KILL-1 (E033); loss item 7; FA's gaps are pack-side by design (E072).
  - **CDT:** classify R4's 21 parts by G/D/U.
- **H-B1-J (`third_alternative`)** — *Accounting as a compiled projection.*
  - **Claim:** the event ledger feeds a pure policy compiler that emits FA-format intents. Sim folds the intents in-process; FA records only Real/Shadow books.
  - **Falsifier:** the gym needs FA-only semantics inside episodes; or the fold and FA differ on any KAT.
  - **CDT:** list which accounting behaviours B3 scores inside an episode (period law, corrections), and whether a trial-balance fold reproduces R4's KAT-DC identities.

---

## 3. Tests, refuter-first

### 3.1 Executions

| ID | Command or read (read-only) | Result (FACT unless labelled) |
|---|---|---|
| X-B1-1 | `git -C asupersync log -1; describe --tags; tag --contains bafdd9972` | HEAD `a97b22e9c` (2026-11-28 12:17 −0500), `v0.7.0-240`. No tag contains `bafdd9972`. The child-region fix is unreleased. |
| X-B1-2 | `git log --diff-filter=A -- src/cx/child_region.rs`; for v0.6.0/v0.6.2/v0.7.0: `merge-base --is-ancestor 9e07b33b6 <tag>` and `git show <tag>:src/cx/child_region.rs \| grep -c -E 'parent_(remote\|blocking_pool): Option'` | Owned child regions arrived in `9e07b33b6` (2026-08-22). That commit is an ancestor of **all three** tags, and each tag's `child_region.rs` carries only the four `parent_remote`/`parent_blocking_pool` fields, against 0 at HEAD. **The service-handle-loss defect (E108) is in 0.6.0, 0.6.2 and 0.7.0 alike.** It does not discriminate A from B (MOR correction 1, §5). |
| X-B1-3 | `asupersync/CHANGELOG.md` v0.7.0 "Fixed" (`:308-345`) | 0.7.0 fixes, absent from 0.6.2: masked-poll combinators (`commit_section`, `resource_bracket`) "Fixes SQLite finishing-cancellation result precedence and cancelled transaction helper rollback completion" (`:310-316`); `RwLock` arrival order after writer cancellation (`:330`); "Complete lab traces … Determinism checks reject incomplete reference recaptures and comparison runs instead of accepting matching retained tails" (`:335-343`). |
| X-B1-4 | crates.io API GETs (UA `crate-name-check/0.1`, 2026-11-28 ≈20:00Z); cache in session scratchpad `cratesio/` | Max versions: asupersync 0.7.0, fsqlite 0.5.1, fastmcp-rust 0.14.0, frankensearch 0.8.0, franken_markdown 0.9.0, ftui-runtime 0.11.1, fnx-runtime 0.4.1, fp-runtime 0.7.1, fsci-stats/-opt 0.5.1, franken-kernel/-evidence/-decision 0.7.0. Normal-edge asupersync requirements:<br>• fsqlite-core 0.5.1 `^0.6.2` required<br>• fastmcp-rust `=0.6.2` required<br>• frankensearch `^0.6.2` required<br>• franken_markdown `^0.6.2` optional<br>• ftui-runtime and fp-runtime `^0.7.0` optional<br>• fnx-runtime `>=0.3.4, <0.7` optional<br>• fsci-opt, fsci-stats and franken-decision: none<br>HTTP 404 for `fdcare`, `fdcare-core`, `fdcared`, `fdeath`, `fdc`. |
| X-B1-5 | `python3 -I b1_substrate_probe.py <cache>` P1 | Cache re-check: 0 mismatches.<br>• **0.6.2:** 8 of 11 compatible in-process. Incompatible: ftui-runtime [opt], fp-runtime [opt], ftts-core. The only required edge forced out of process is `ftts-core`.<br>• **0.7.0:** 6 of 11 compatible. Required edges forced out of process: `fsqlite-core`, `fastmcp-rust`, `frankensearch`. |
| X-B1-6 | `git describe --tags` + `grep '^asupersync'` in suite manifests | frankensqlite `v0.5.1-613` declares `"0.7.0"`, unreleased. fastmcp_rust v0.14.0 `"=0.6.2"`. frankensearch HEAD workspace `"0.6.2"`. franken_markdown HEAD `"0.6.2"` optional. franken_ocr `"0.5.0"`. franken_whisper `"=0.5.0"`. Of the 0.6.2 crates, only fsqlite has moved to 0.7.0 at HEAD. |
| X-B1-7 | frankensim `git log -1`; `rust-toolchain.toml`; `status --porcelain \| wc -l`; `Cargo.lock` asupersync entries; `rg -i -l 'cremat\|mortuar\|funeral\|embalm\|casket\|mausoleum\|decedent' crates data xtask` | HEAD `09fa00f3ff` (2026-11-28 14:34 −0500), `nightly-2026-07-06`, 170 dirty paths. The working lock holds asupersync **0.6.2 (registry) and 0.7.0 (path)**, so two ids. Deathcare terms: **0 files**. |
| X-B1-8 | `git log --since=2026-11-09 --diff-filter=A -- 'crates/*/Cargo.toml'` | New crates since the Rule-1 review: `fs-porous`, `fs-system` (2026-11-09) and `fs-multiphase` (2026-11-26, commit `0c0b7c3244`, the kitchen program). FrankenSim does host new facility-physics owners after the rules, as Components. |
| X-B1-9 | `frankensim/crates/fs-cli/{Cargo.toml:14-15, src/lib.rs:477-510, src/system_command.rs:1-8, src/surrogate_command.rs:1-13,207}`; `crates/fs-system/src/elements.rs:1499,1650,1789,1905` | Binary `frankensim` with verbs `system`, `assimilate`, `surrogate`, `cooling-cht`, `electrothermal`, `kitchen-*`.<br>• `system`: "a device described as data, run on the composition kernel". Elements include `FlowSource`, `HeatCapacity`, `Conductance`, `Heater`.<br>• `surrogate compile <req.json> <ledger.db>`: exact-integer `fldt.physics.surrogate_pack.v1`, `n_train + n_calibration <= 2_000`, non-waivable `Color::Estimated` and `PreOperationalDesignScreen/NoRegulatoryCertification`. It enforces archetype ids `^(NSF\|ARCH)-[A-Z0-9-]+$`, which are kitchen-shaped. |
| X-B1-10 | `data/matdb/kitchen-v1/surfaces/lumped-cooling-coil-walkin/constitutive.tsv:15,31`; `crates/fs-thermochem/src/caloric/proximate.rs:14-18` | Walk-in cooler validity: T_box 268.15–293.15 K. Walk-in freezer: 238.15–268.15 K. Choi–Okos: valid −40 to +150 °C, warns to +250 °C, refuses outside −50 to +250 °C. Mortuary setpoints (FL ≤ 40 °F = 277.6 K; WA ≤ 48 °F = 282.0 K, E265) sit **inside** cooler validity. Retort chambers (secondary 850–950 °C, E281) are **refused** by Choi–Okos. |
| X-B1-11 | `Cargo.toml [dependencies]` and imports of fs-blake3, fs-math, fs-rand, fs-eproc, fs-evidence, fs-voi, fs-ivl | Dependencies by crate:<br>• fs-blake3: none; fs-math: none.<br>• fs-rand → fs-math, but `philox.rs` (171 lines) is self-contained apart from its test module.<br>• fs-eproc → `fs_math::det` (tests use `fs_rand::StreamKey`).<br>• `fs-math/src/det.rs` needs `det/extended.rs` and `dd.rs` (`det.rs:24`, `extended.rs:3`).<br>• fs-evidence → fs-blake3, fs-obs, **fs-qty**, which is nightly (E168): **not liftable whole**.<br>• fs-voi → fs-evidence: analogue only.<br>No `#![feature]` in any of these `lib.rs` files. |
| X-B1-12 | franken_accounting: `rev-list a9b50b3e..HEAD`; `genesis.rs:111`; `Cargo.lock:122-124`; `fa-cli/src/external_subledger.rs:107-112`; `README.md:16,26` | 0 commits since the MOR pin. `MAX_ENTITIES: usize = 256`. asupersync 0.5.0 by git `78b64636`. The CLI feed accepts exactly `source_digest, account, side, amount, entity, party`. Self-status "RED", "implementation in progress". |
| X-B1-13 | probe P2 (inputs: E229, E238, E280–E284, E180; gas and power prices and duty ASSUMED) | Physics-sensitive opex (gas + refractory wear + cooler energy) as a share of FS-1 revenue:<br>• **Low** (8 homes, 2 cemeteries; 1,932 services; 1,213 cremations; $20.6M revenue): $57k = **0.28%**.<br>• **High** (15 homes, 4 cemeteries; 3,622 services; 2,275 cremations; $39.5M): $185k = **0.47%**.<br>Cooler energy is $1.6–12.6k a year. |
| X-B1-14 | probe P3 (10 h shift × 250 days, 10% bariatric at 3.0 h; ASSUMED) | Retort utilisation:<br>• 2.0 h cycle: 51% (2 retorts) / 64% (3 retorts).<br>• 2.5 h cycle: 62% / 77%.<br>• 1.5 h cycle: 40% / 50%.<br>Each 0.5 h of cycle-time error moves utilisation 11–13 pp. With a +20% peak month (ASSUMED [U]), the high case runs 77% peak at 2.0 h against 92% at 2.5 h: the cycle-time estimate flips an add-a-retort decision (a ~$267k project, E281). |
| X-B1-15 | probe P4 (E078, E200; topology ASSUMED) | FS-1: 5–10 legal entities. FS-2: 3–5. FS-3 at SCI scale (54 jurisdictions, 506 cemeteries): **216** under master trusts per (jurisdiction, type), which fits; **668** with one care trust per cemetery, 2.6× the cap. |
| X-B1-16 | probe P5 (E330, E237, E352; crematory count and areas ASSUMED [U]) | In memory, the national asset graph needs:<br>• 507,864 nodes × 128 B = 62 MiB;<br>• 10.3M service-site × area pairs × 12 B = 118 MiB;<br>• 9.4M cemetery pairs = 107 MiB.<br>About 290 MiB in all: **no projection database is needed at M0**. |
| X-B1-17 | probe P6 (E113; n from E058; FS-1 events ASSUMED) | Per confirmation request: one task per episode costs 1.1–5.7 ms of spawn overhead; one task per DES event costs **9.6–51 min**. DES events must never be tasks. |
| X-B1-18 | `asupersync/franken_decision/src/lib.rs:247,418,679,916`; `franken_evidence/src/lib.rs:62` | franken-decision exposes `LossMatrix`, `Posterior`, `trait DecisionContract`, `fn evaluate`. franken-evidence exposes `EvidenceLedger`. Both are serde-only (E116); usable for decision cards at M2, but not as FDC's claim model. |
| X-B1-19 | `asupersync/LICENSE:12-38` (E115) | The rider's "use" includes incorporating the software "into any dataset, training corpus, evaluation harness, or pipeline for machine learning". The gym is an evaluation harness. OPEN-LIC-1 is the owner's to rule, as in mining (RISK-17) and R5 §3.6. |
| X-B1-20 | `br create … --external-ref=H-B1-<x>` from `planning/brenner` | 10 beads: `bb-45e bb-d7b bb-e5x bb-27x bb-x90 bb-pb3 bb-quq bb-8s9 bb-x5e bb-jgp`. |

### 3.2 Refutation attempts, hypothesis by hypothesis

**H-B1-A (copy mining, 0.6.2).** The strongest case *for* A is X-B1-5: at 0.6.2 every required runtime-bearing suite edge except TTS composes in-process from crates.io. At 0.7.0, fsqlite, fastmcp and frankensearch must be airlocked or pinned by git rev. Refutation attempts:

1. *Does 0.6.2 avoid the child-region defect?* No. It is in all three releases (X-B1-2), so this argument favours neither A nor B.
2. *Does 0.7.0 fix things FDC needs?* Yes, two of them (X-B1-3):
   - The lab-trace completeness fix is the difference between a determinism gate that can and cannot pass on an incomplete capture. FDC's gym and custody-ledger LabRuntime suites both depend on determinism checks.
   - The masked-poll and transaction-rollback fixes concern the commit sections a ledger writer uses.

   On 0.6.2 a GATE-DET would be a weaker claim.
3. *Direction of travel.* fsqlite HEAD moved to 0.7.0 on 2026-11-27 (E123, X-B1-6). FrankenSim's path dependency is 0.7.0 (E145). Every newest sibling plan pins 0.7.0 (E067, R5 §0.3). A 0.6.2 FDC would be the outlier at the first pin bump. Mining's own move to 0.6.2 was forced by fsqlite, not chosen (E044).

**Verdict DOWNGRADE.** Keep its patterns (stack lock, lift registry, subprocess FA, `deny.toml` multiple-versions=deny). Allow 0.6.2 only in the confined ingest workspace, where fsqlite reads GeoPackage (§6.1).

**H-B1-B (0.7.0 convergent).** Refutation attempts:

1. *Does M0 need fsqlite in main?* No:
   - The authority is the append-only ledger, and projections are rebuildable (mining E025).
   - The national asset graph fits in about 290 MiB (X-B1-16).
   - FS-2's space register (150–250 acres; ~1,000–1,200 gross graves per acre is R6's HYPOTHESIS, E373) gives 0.15–0.30M spaces. At 64 B each that is 9.2–18.3 MiB (DERIVATION).
   - Plot geometry queries can use an in-memory grid index.
   - FTS5 search is not an M0 requirement (B7 decides the surface).
2. *Does any M0 crate drag a second id?* The published table (X-B1-4) shows the risky edges are exactly fsqlite, fastmcp, frankensearch, franken_markdown `batch` and fnx's asupersync feature. Banning those five in main (GATE-SUB-01) closes the hole. ftui/fp asupersync features are optional, `^0.7.0`, and off.
3. *The 0.7.0 defects themselves:*
   - Child regions drop service handles (X-B1-2).
   - `drain_root_region` can return a false `Quiescent` (E109).
   - Legacy third-party macaroon caveats can be stripped (E112).

   Each has a design-level workaround (INV-CX-5…7). None blocks.

**Verdict SURVIVE, amended:**

- (a) asupersync must run in M0 (against D);
- (b) explicit handle passing into child regions;
- (c) no fsqlite in main before an fsqlite release requires `^0.7`.

**H-B1-C (federation).** Refutation attempts:

1. *Binary existence.* fsci-stats and fsci-opt are libraries with no asupersync edge (X-B1-4) and no CLI. Wrapping them in a binary is pure cost.
2. *Call rate.* A FS-1 decade episode has on the order of 10⁵–10⁶ events (P6 ASSUMED 5.4 × 10⁵). Each event can draw from fitted distributions or call a small solver. At even 10 µs of IPC per call, 5.4 × 10⁵ calls is 5.4 s per episode, × 242–532 episodes, which is 22–48 min per confirmation request of pure IPC (DERIVATION). That breaks the "Explicit budgets" doctrine.
3. *Where it is right.* For everything carrying a runtime — FA 0.5.0, focr 0.5.0, fw 0.5.0, fastmcp 0.6.2, FrankenSim with two ids — a process boundary is the only way to keep one `Cx` per process.

**Verdict DOWNGRADE**: it survives as the **airlock rule** inside B, including for FrankenSim, which already ships the `frankensim` binary (X-B1-9).

**H-B1-D (runtime-late).** Mining is the natural experiment:

- The plan required asupersync (E026).
- The code never ran it (E042).
- The runtime check is "PENDING, WP-05, M1", because "no crate runs asupersync" (E044).
- `fmine-runtime` wrote its own region types (E045).

The owner's requirement is explicit (E002). **KILL.** Kernels stay Cx-free inside B (INV-CX-2).

**H-B1-E (lift-only, nothing upstream).** Rule 1's menu explicitly admits "card data, and oracle tests for existing leaf laws" (E153). Deathcare has such cards with consuming laws (R3 §5.2):

| Card | Consuming law |
|---|---|
| Refractories | `LayeredWall` / `TransientProblem` |
| Hg(g) and flue species | Gibbs equilibrium |
| Embalming-chemical Antoine/Henry data | `solution.rs` |
| Stone | fs-solid |
| Soil dielectric | `plane_wave` |

The owner asked for expansion (E002). Refusing it is a scope failure, not prudence. **KILL as posture.** Its lift list lives on in F.

**H-B1-F (cards up, twins down, surfaces).** Refutation attempts:

1. *Can the worker be built?* Building a Rust worker crate against FrankenSim means compiling 47 crate manifests that reach out of the repo by path (E144), all at matching sibling revisions, on a different toolchain (E141). That is fragile (OPEN-DC-7 in R3). But X-B1-9 shows a cheaper lane already exists: FrankenSim's own `frankensim system` runs devices "described as data" from generic elements (`HeatCapacity`, `Conductance`, `Heater`, `FlowSource`). FDC can author **scene files** and run a pinned `frankensim` binary built once in a separate clone. No FDC worker crate is needed for lumped thermal studies. The remaining blocker: `surrogate compile` accepts only `NSF-`/`ARCH-` archetypes, so FDC needs an archetype-namespace ask (UA-FSIM-25).
2. *Does any surface change a decision?* X-B1-14: retort cycle time flips the add-a-retort decision in the high FS-1 case. Cooler warm-up after power loss sets generator and surge choices, and has a legal bound (refrigeration deadlines, E265). A HYPOTHESIS, to be tested at M2 under GATE-SURF-VOI.
3. *Opex value.* Only 0.28–0.47% (X-B1-13), so surfaces exist for **capacity and risk constraints, not cost**.
4. *Will cards land?* FrankenSim is busy (convergence epic, 170 dirty paths). So every upstream card has a downstream twin from day one, and nothing FDC ships waits on a landing (forestry INV-CARD-1).

**Verdict SURVIVE, amended** (§6.6).

**H-B1-G (FrankenSim-hosted program).** For: the kitchen program added `fs-multiphase` after the rules (X-B1-8), so FrankenSim does host facility twins. Against:

- Physics is under 0.5% of FS-1 cost (X-B1-13).
- FrankenSim has 0 L3 capabilities and a not-green receipt (E149, E152).
- FDC's critical path would sit inside another repo's convergence epic, against "No executive deliverable may be blocked by an unconverged sibling" (E027).

**Verdict DOWNGRADE** to a graduation path with three numeric conditions (§6.9, GATE-FSIM-GRAD).

**H-B1-H (FA sole book of record).** Refutation attempts:

1. *Entity cap.* FS-1 and FS-2 fit with a wide margin. FS-3 fits only with master trusts (216), and per-cemetery care trusts give 668 (X-B1-15). R4 already lists UA-FA-02 as P0.
2. *FA RED.* README RED (X-B1-12); scale unproven (E090 V34/V38).
3. *Runtime.* FA links 0.5.0 (X-B1-12), so the subprocess posture is forced (E067 ADR-SUB-06).
4. *Gym coupling.* If every sealed episode had to post into FA, the gym would inherit FA's latency and maturity. Mining's linear-latency hypothesis is +1.07 ms per prior entry (R4 §4.5, DIGEST).

H survives **for Real/Shadow books** but not as the gym's accounting engine.

**Verdict SURVIVE, amended**, merged with J.

**H-B1-I (own GL).** "Never fork FA, never build a GL" (E033). Of R4's 21 pack parts, the gaps are pack-side (D) or narrow upstream asks (U), not kernel absences (R4 §4.4; FA's own scope, E072). **KILL.**

**H-B1-J (compiled projection).** Refutation attempts:

1. *Does the gym need FA semantics inside episodes?* B3 owns the answer. The gym template scores money in exact units against a harness-owned continuation (E057). It needs statements and balances, not bitemporal corrections or certificates. A behaviour like "restatement quality" would need FA. No flagship task lists one (QoR FS-1…3).
2. *Divergence risk.* Two folds of the same intents can disagree. Guard: the KAT equivalence gate (fold = FA trial balance on every KAT-DC case, 0 differences), plus a type boundary so the Sim fold cannot leave `WorldKind::Sim`.
3. *Is the fold a GL by the back door?* It has no periods, no corrections, no certification, no persistence beyond the episode and no CLI outside Sim. It is a sum over legs by (account, entity, unit) of compiler output. A GL is the authority book. **SURVIVE, amended.**

---

## 4. Self-attack on the favoured design (B + C-as-airlock + F + J/H)

1. **B gives away free in-process fsqlite.** If B2's twin or B7's surface needs SQL, FTS5 or R-tree at M1, FDC hand-writes indexes or pins fsqlite by an unreleased git rev (HEAD `25f5e5cce`, 613 commits past v0.5.1). That is exactly the brittleness A avoids. A's best argument is that crates.io 0.6.2 resolves today and 0.7.0 does not.
   - **I abandon B for A if, by M1:** ≥ 2 M1 gates require SQL or FTS projections, no fsqlite release requires `^0.7`, and the git-rev pin fails INT-FSQL-001.
2. **F may be decoration.** With physics under 0.5% of FS-1 cost, the cooler and retort surfaces could be expensive ways to restate a handbook range: 2.0 h ± 0.5 h, 12–25 therms (E283). Only B4's numbers can tell whether cycle-time uncertainty dominates the retort decision.
   - **I retire the worker lane (keeping only cards) if** at M2 neither WS-COOLER nor WS-RETORT-SHELL flips a planted FS-1 decision against a handbook-range card (GATE-SURF-VOI).
3. **Upstream cards may be symbolic.** The owner wants FrankenSim "expanded". Twelve card packs are real expansion, but in data, not engines, and none are deathcare-unique except reference body composition, which itself awaits the owner's ruling (OPEN-DC-3). This is the honest scale of the expansion. Overclaiming it would be worse.
4. **J creates two accounting paths.** The fold could creep into a GL as agents ask for "just a balance". The `WorldKind::Sim` type boundary and G-DC-1 (no authoritative balance outside FA, R4 §8) must be enforced by `xtask`, not by convention.
   - **I abandon J for pure H if** B3 needs period-locked, correctable books inside episodes.
5. **One prefix everywhere (`fdcare-`) is a mild bet** that no unrelated `fdcare` crate appears before we reserve it. Cheap to settle: reserve at M0 (OPEN-NAMES).

---

## 5. Verdicts and bead updates

| Hypothesis | Bead | Verdict | Confidence after tests | State written |
|---|---|---|---|---|
| H-B1-A | `bb-45e` | DOWNGRADE | medium | `state: downgraded` |
| H-B1-B | `bb-d7b` | SURVIVE (amended) | medium | `state: survived` |
| H-B1-C | `bb-e5x` | DOWNGRADE (airlock rule) | medium | `state: downgraded` |
| H-B1-D | `bb-27x` | KILL | high | `state: killed` |
| H-B1-E | `bb-x90` | KILL (posture) | high | `state: killed` |
| H-B1-F | `bb-pb3` | SURVIVE (amended) | medium | `state: survived` |
| H-B1-G | `bb-quq` | DOWNGRADE (graduation path) | medium | `state: downgraded` |
| H-B1-H | `bb-8s9` | SURVIVE (amended, merged into J) | medium | `state: survived` |
| H-B1-I | `bb-x5e` | KILL | high | `state: killed` |
| H-B1-J | `bb-jgp` | SURVIVE (amended) | medium | `state: survived` |

**MOR / digest corrections from this pass.**

1. R5 §0 item 4 says "New: in 0.7.0, owned child regions drop the caller's IoCap…". The defect entered in `9e07b33b6` (2026-08-22) and is present in v0.6.0, v0.6.2 and v0.7.0 (X-B1-2). E108's own wording ("v0.7.0 ships without the fix") is correct. Nobody should infer that 0.6.2 avoids it.
2. Drift since MOR (not substance):
   - asupersync HEAD is `a97b22e9c` (v0.7.0-240), not `22b64e628`;
   - frankensim HEAD is `09fa00f3ff`;
   - frankensqlite HEAD is `25f5e5cce` (v0.5.1-613).
3. R3 §2.3 treats the kitchen two-plane lane as directly reusable. `surrogate compile` enforces `^(NSF|ARCH)-` archetypes (X-B1-9), so it needs UA-FSIM-25 first.
4. R3 §5.2 lists exposure limits, afterburner rules and cemetery siting as downstream matdb-format *cards*. B1 places legal thresholds in versioned rule packs (§6.6.4). This is a design correction, not a factual one.
5. The placeholder prefixes `fdeath-` (R3) and `fdc-` (R4) are superseded by `fdcare-`.

---

## 6. Recommended design

### 6.1 Postures and closures (DESIGN)

| Posture | Meaning | FDC members |
|---|---|---|
| **Consume** | exact crates.io pin, checksum in `franken-stack.lock` | asupersync `=0.7.0` (only `fdcare-runtime`); fsci-stats, fsci-opt `=0.5.1`; franken-decision/-evidence `=0.7.0` (M2, optional, `fdcare-gym` decision cards only) |
| **Lift** | file-level copy, provenance header, `registries/lifts.toml`, golden test | fs-blake3 (whole: 2 files); `fs-rand/src/philox.rs` (171 lines); `fs-math/src/{det.rs, det/extended.rs, dd.rs}`; fs-eproc (3 files, after det). Header `//! Provenance: frankensim <path> @ <commit>; licence LicenseRef-MIT-OpenAI-Anthropic-Rider; Changes: …; Left out: …` (mining E028) |
| **Analogue** | original code, upstream counterpart named | fs-voi (depends on fs-evidence), fs-robust |
| **Data** | read FrankenSim matdb TSV at a pinned commit via `git show <rev>:data/matdb/…`, BLAKE3 recorded, offline | seed-v1 and kitchen-v1 packs that FDC uses (§6.6.2) |
| **Airlock** | pinned binary, robot NDJSON or JSON, inputs and outputs content-addressed, sans-I/O client in `fdcare-bridge`, executed by `fdcare-runtime` | `fa`/`fad` (FA), `focr`, `fw`, `frankensim` (scene runner and surrogate compiler), `fsfs --no-default-features` (later), `ftts` (M2+) |
| **Oracle** | dev or lab only, never in a production closure | external tools for studies: AERSCREEN/AERMOD, MODFLOW, gprMax (GPL, subprocess only) [U]; FrankenSim fs-uq |
| **Pattern** | design reused, no code | mining Claim and refusal catalogue (E016–E022); FrankenSim colours (fs-evidence is not liftable, X-B1-11); kitchen claims registry; fs-scenario refusals with fixes |

**Workspaces (DESIGN).**

- **main**: `nightly-2026-08-31` (forced by fsci's unconditional `portable_simd`, E122), zero own `#![feature]`, one asupersync id. The S0 crates (`fdcare-core`, `fdcare-claim`, `fdcare-law` formats) also check on stable 1.100 as a second lane (R5 §3.2).
- **ingest** (`fdcare-ingest/`, M1, B2/B5 content). Public-data readers: USGS NSD GeoPackage (E330), OSM PBF kept ODbL-separate (E331), CDC WONDER, StatCan, state registers. It may link crates.io fsqlite `=0.5.1` **read-only** for GPKG, with asupersync 0.6.2 confined there. Output: a sealed, content-addressed **Assetbase** snapshot (sites, polygons, area units, distance pairs) that main reads as data. Main never sees a coordinate parser.
- **mcp satellite** (`fdcare-mcp/`, M2, B7 content): fastmcp `=0.14.0` (asupersync `=0.6.2`). It links only Cx-free `fdcare-envelope`/`-registry` types, and talks to `fdcared` over a Unix socket (forestry ADR-SUB-05, E067).
- **scenes** (`fsim-scenes/`, M1–M2): data files for `frankensim system`, plus surrogate requests, run by a `frankensim` binary built at a pinned commit in a separate clone with `CARGO_TARGET_DIR` outside FrankenSim, within RULE 1.1 (≤ 16 GiB, ≤ 8 cores, ≤ 1 h; E157).

**Never in main:** any FrankenSim crate, fsqlite, fastmcp, frankensearch, franken_markdown `batch`, the fnx asupersync feature, any FA crate, `franken_kernel::Cx`, tokio (except a wasm-only edge), rusqlite, ort, arrow/parquet, pyo3, openssl-sys, aws-lc-sys (R5 §3.3).

### 6.2 Version-pin policy (DESIGN)

- **P-1.** Exact pins (`=x.y.z`) with registry checksums for every Consume row. Git revisions only for Airlock binaries, each with a `franken-stack.lock` row (pin, posture, `confined_to`, gate, fallback). Path dependencies never.
- **P-2.** One asupersync id per workspace: `deny.toml` `multiple-versions = "deny"` for asupersync, plus GATE-SUB-01.
- **P-3.** asupersync `default-features = false` plus named features only. Never `sqlite`, `kafka`, `benchmark-adapters` or `--all-features` (E104; R5 §3.7).
- **P-4.** No sibling type in any persisted format. Formats live in `fdcare-core`/`fdcare-ledger` (S0) and carry their own schema version (mining E029).
- **P-5.** No `#![feature]` in FDC code. No `?` on `Outcome` (nightly-only, E103).
- **P-6.** Pin review monthly. A bump is due when a 0.7.x release containing `bafdd9972` appears (watch `asupersync-wcc1f5`, E111). GATE-PIN-BUMP: ≤ 1 agent-day and ≤ 8 crates touched. Expected: 2 (`fdcare-runtime`, `fdcare-bridge`).
- **P-7.** **FrankenSim graduation** (a Cargo edge or `fdcare-simbridge`) only after GATE-FSIM-RECONV:
  - (i) FrankenSim's lock holds one asupersync id equal to FDC's;
  - (ii) toolchain = the suite's;
  - (iii) every capability FDC would call is ≥ L3 with a current receipt.

  Today all three fail (X-B1-7; E141; E149).

### 6.3 How the one `Cx` is reached (DESIGN, invariants)

- **INV-CX-1.** Only `fdcare-runtime` names `asupersync::{Cx, Scope, Budget, Outcome}`. Enforced by `xtask check-cx` (grep plus `cargo metadata` dependency check).
- **INV-CX-2.** Kernels (`fdcare-law`, `fdcare-world`, `fdcare-gym` scoring, `fdcare-acct`) take `KernelCtl { seed: PhiloxKey, now: CivilInstant, budget: WorkBudget, cancel: &dyn CancelProbe }`. They never take a `Cx`, never do I/O and never read a wall clock.
- **INV-CX-3.** One region task per episode, replicate or ingest batch. DES events, draws and solver calls are never tasks: task-per-event costs 9.6–51 min per confirmation request against 1.1–5.7 ms (X-B1-17).
- **INV-CX-4.** Never in main: `franken_kernel::Cx`/`Budget` (E116), FrankenSim's `fs_exec` Cx, fsqlite's Cx.
- **INV-CX-5 (0.7.0 workaround).** Service handles (registry, IoCap, evidence sink) are passed explicitly into every owned child region. INT-AS-SEC-01(f) asserts that inheritance is **absent** at 0.7.0 and flips at the bump containing `bafdd9972` (X-B1-1, X-B1-2).
- **INV-CX-6.** No "closed", "drained" or "end-of-shift reconciled" record is written on the strength of `drain_root_region` alone. It must also see `is_quiescent()` (E109). This applies to custody shift handovers and episode close.
- **INV-CX-7.** FDC authority tokens never use legacy third-party macaroon caveats: first-party caveats or protected delegation only (E112). B7 owns the token model. `xtask` bans the legacy API.

Region tree (DESIGN; adapts R5 §4.4). CapSet order: SPAWN, TIME, RANDOM, IO, REMOTE.

```text
ProcessRegion(fdcared)                         rest_for_one
├── AuthorityRegion                            rest_for_one
│   ├── LedgerWriter{cell}*   CapSet<0,1,0,1,0>  cells: custody/location, contract, space/cemetery, trust/entity
│   └── ObjectStore           CapSet<0,0,0,1,0>  CAS (lifted BLAKE3): scans, audio, OCR/ASR outputs, surfaces
├── ComputeRegion             CapSet<0,0,0,0,0>  Cx-free laws, accounting compiler, Sim fold
├── GymRegion                                  one_for_one; EpisodeRegion{id}* Budget{cost=DES ticks}
├── BridgeRegion              CapSet<1,1,0,1,0>  airlock processes: fa/fad, focr, fw, frankensim (local only)
└── OperationsRegion          CapSet<1,1,0,1,0>  CLI socket, doctor; MCP is a separate process
```

GATE-AS-RUN-01 (M0) is the anti-mining test. `#[lab_test]` suites run on the pinned 0.7.0 for:

- (a) the custody `LedgerWriter` under cancel, crash and restart (no lost or duplicated custody event; hash chain intact);
- (b) the episode runner lifecycle (open, run, cancel, close; no leaked task or obligation).

Seeds 0…999 in CI and 10⁴ nightly. The same seed gives the same trace digest **within the pin**. Only the 12 fed oracles count (E110). M0 does not close without it.

### 6.4 Crate map through M1 (DESIGN; main ≤ 12, E067 ADR-SCOPE-02)

| # | Crate | Phase | Content owner | Contents (B1's boundary decisions) |
|---|---|---|---|---|
| 1 | `fdcare-core` | M0 | B1 | ids (CaseId, SiteId, ContractId, SpaceId, EntityCode ≤ 32 B), `CivilInstant` with time zone and business-day calendars, money in exact minor units, stable quantities (no fs-qty, which is nightly, E168), lifted BLAKE3 and Philox |
| 2 | `fdcare-claim` | M0 | B1/B2 | Claim, evidence classes, knowledge states, UuTerm, no-laundering laws (mining E016–E021 pattern); refusal value types |
| 3 | `fdcare-ledger` | M0 | B2/B7 | append-only hash-chained event cells, CAS, replay; S0 formats with schema versions |
| 4 | `fdcare-law` | M0 | B6 | Cx-free versioned rule packs (custody, refrigeration deadlines, GPL itemization, deposit formulas, exposure limits); tri-state requirements |
| 5 | `fdcare-world` | M0 | B2/B4 | state, registers and DES kernel under `KernelCtl`; reads the Assetbase snapshot and surfaces as data |
| 6 | `fdcare-gym` | M0–M1 | B3 | sealed worlds, baselines, harness, receipts; `fdcare-sealer` binary target under a separate OS user (forestry INV-P1, E055) |
| 7 | `fdcare-acct` | M1 | B6 | accounting-policy compiler (events → FA-format intents), Sim fold, KAT-DC suite |
| 8 | `fdcare-cards` | M1 | B1 | Data-posture reader for FrankenSim TSV and the `fdcare-` corpus; validity-checked queries; surface-pack reader; refusals FDCARE-REF-6xx |
| 9 | `fdcare-runtime` | M0 | B1 | the only asupersync crate: regions, supervision, LabRuntime suites |
| 10 | `fdcare-bridge` | M1 | B1/B6 | sans-I/O airlock clients (fa/fad intent outbox and slot automaton, focr, fw, frankensim), envelope parsing, digests |
| 11 | `fdcare-cli` | M0 | B7 | robot CLI generated from `registries/verbs.toml`; envelope; exit codes |
| 12 | `xtask` | M0 | B1 | check-cx, check-closure (one id, banned crates), check-lifts, gen-refusals, cards sync, stack-lock drift |

Outside main: `fdcare-ingest` (M1), `fdcare-mcp` (M2), `fsim-scenes/` (data).

**Scope rules.**

- **SCOPE-1.** A crate is created only when its phase is open and its first gate test exists.
- **SCOPE-2.** The M0/M1 list above is closed. A 13th main crate needs an ADR naming what it replaces.
- **SCOPE-3.** LOC is reported, never a control (owner quote, E038).

Forestry's "≤ 8 open crates" WIP cap is **not** adopted. X2 showed it deadlocks an M0 that needs about 11 mutually dependent crates (X2 E-02).

### 6.5 Airlocks and media lanes (DESIGN)

| Lane | Pin | Use in FDC | Authority of output | Gate | Fail-closed default |
|---|---|---|---|---|---|
| FA | `fa`/`fad` at a git rev (FA is 0.5.0) | Real/Shadow books only | FA certificate | INT-FA-DC-001 (§6.7) | intents held in the outbox; no Real book |
| Printed OCR | `focr` v0.10.0 release binary, SHA-256 verified, pinned model artifacts (Unlimited-OCR; GOT-OCR2 for forms; E135) | permits, death certificates, contracts, GPLs, deeds | `Assertion` (mining E017) until two-key human review; never identity evidence | INT-OCR-001 (CER per field class on a sealed, consented corpus; target OPEN) | human transcription queue |
| Handwriting | none: `trocr` "planned", descriptor-only (E135) | burial registers, interment cards, old plot maps (FS-2) | OCR as a hint only; knowledge state `estimated` until two-key verified | INT-OCR-HW-001 (expected to fail; HYPOTHESIS) | human-in-the-loop transcription (the default) |
| Telephone ASR | `fw` v0.12.1 binary (asupersync `=0.5.0` inside, E136) | first-call intake notes, arrangement-conference minutes (≤ 4 speakers) | advisory; never evidence of the authorizing agent's identity or consent | INT-ASR-001 (WER/DER on synthetic and consented 8 kHz audio; no published figure, E136) | off in Real; synthetic audio in Sim; recording consent per state (OPEN → B6/B7) |
| TTS | `ftts` 0.1.12, M2+ | reminders and IVR prompts only | — | INT-TTS-001 | **no voice cloning** in any family-facing use (frankentts offers zero-shot cloning, E138) |
| Search | `fsfs` `--no-default-features` (no `ort`, E134) | case and contract search | projection only | INT-SEARCH-001 | in-memory index |
| FrankenSim | `frankensim` binary at a pinned commit, separate clone | scene studies and surrogate packs (§6.6.5) | surfaces ≤ Estimated, `NoRegulatoryCertification` | GATE-SURF-01 | downstream handbook-range cards |

Privacy rule for every airlock (DESIGN; with B6): these workers run on-host, offline once weights are installed (R5 §3.7). Inputs and outputs are content-addressed in the CAS. Decedent and family PII never enters a model-provider prompt unredacted, an FA document, or a shared fixture (QoR hard rules; R4 doctrine 4).

### 6.6 FrankenSim consumption and matdb expansion (DESIGN)

**6.6.1 Role (FACT-grounded).** FrankenSim carries the facility physics that sets **capacity and risk constraints**: body cooling and warm-up, retort shell heat-up and preheat energy, prep-room air, and vault buoyancy. It does not carry the economics, since physics is 0.28–0.47% of FS-1 cost (X-B1-13). Combustion of remains, soot/PM, PCDD/F, Hg partitioning, plume dispersion, groundwater and vehicle dynamics are **absent** (E195, E199). Those become downstream fitted cards, reference classes or external oracles, never FrankenSim claims.

**6.6.2 Data posture (now).** `xtask cards sync --pin <rev>` reads `git show <rev>:data/matdb/{seed-v1,kitchen-v1}/<pack>/…`, caches it under `corpus/fsim/<rev>/` with BLAKE3 and blob id, and fails offline on drift (GATE-CARD-01).

First packs used:

- walk-in cooler and freezer coil cards (E180);
- Gosney–Olama door infiltration (E181);
- refrigerants (E179);
- Superwool, ProRox and alumina insulation (E174);
- stainless 304/316, A36/1018 steel, C11000 copper and bronzes (E171);
- casket-wood species (E169) and panel boards (E170);
- granite and concretes (E172–E173);
- gases (E176);
- NaOH and OH⁻ (E176);
- soft-tissue density (E177).

Queries outside a card's validity box refuse (`MatDbError::NoClaimInDomain` semantics; FDCARE-REF-6xx) and are never extrapolated. `Unstated` uncertainty maps to `NoClaim` (E161). With 97.2% of seed-v1 uncertainty rows unstated (E160), most matdb numbers enter FDC as values with a NoClaim uncertainty and cannot promote a decision claim above their weakest input (NL rules, E019).

**6.6.3 Upstream asks** (card data plus an oracle test through an existing law). Each is delivered as a `git format-patch` marked UNCOMPILED to the FrankenSim coordinator (E156 Rule 3). FDC never pushes. Each has a format-identical `fdcare-` twin from day one.

| Ask (R3 id) | Pack | Consuming law / oracle (anchor) | Priority | Shared with |
|---|---|---|---|---|
| UA-FSIM-01 | refractories: fireclay, high-alumina, insulating firebrick, castables; k(T) as mean-T table plus local model | `LayeredWall`, `TransientProblem` vs erf solution (`layered.rs:148`, `transient.rs:386`) | **P0** | refining |
| UA-FSIM-06 | Hg thermochem and Hg(g) species | gas-phase equilibrium speciation (`equilibrium/composition.rs:1-20`) | **P0** | mining (Hg) |
| UA-FSIM-09 | embalming-chemical physical data (CH₂O, glutaraldehyde, methanol, phenol: Antoine, Henry, ρ) | Antoine law, Henry partition (`solution.rs:1178`, `gas_liquid.rs:1-10`) | **P0** | — |
| UA-FSIM-02 | human reference proximate cards (adult reference, lean, obese) | `ChoiOkosTable::from_card` (`proximate.rs:1148`) | **P0, owner ruling first** (OPEN-DC-3) | — |
| UA-FSIM-07 | NO, NO₂, N₂O, HCl, Cl₂, HCN, CH₂O as NASA-9 cards | Kp(T) vs JANAF | P1 | refining |
| UA-FSIM-03 | tissue thermophysics (licence OPEN-DC-6) | transient slab | P1 | — |
| UA-FSIM-11 | monument stone (granite grades, marble, limestone, sandstone) | fs-solid beam known answer | P1 | — |
| UA-FSIM-13 | measured soil dielectric/conductivity | `plane_wave` reflection known answer | P1 | forestry/mining soil (OPEN-DC-4) |
| UA-FSIM-16 | corrugated board and wood char | pyrolysis slab char front | P1 | forestry UA-FSIM-7 |
| UA-FSIM-10, -12, -14, -15, -17, -05 | KOH, copper alloys, implants, lithium, casket steel, hydroxyapatite | as R3 §5.3 | P2–P3 | — |

Schema and tooling asks:

- **UA-FSIM-19:** population variability distinct from measurement uncertainty.
- **UA-FSIM-20:** categorical claims.
- **UA-FSIM-21:** restricted-redistribution corpus.
- **UA-FSIM-22:** `matdb-catalog --root` and a pack-id prefix registry (`fdcare-`, `fforest-`, `fchem-`…).
- **New UA-FSIM-25:** `surrogate compile` accepts a registered archetype namespace (e.g. `FDCARE-[A-Z0-9-]+`), not only `^(NSF|ARCH)-` (X-B1-9).
- **UA-FSIM-08** (non-kitchen stream basis) touches fs-ports v0, so it is a proposal only.

**6.6.4 Downstream `fdcare-` corpus** (format-identical `material-tsv-v1`/`constitutive-v1`, ≤ Estimated):

- body-composition populations (NHANES [U]);
- cooling correlations;
- decomposition (ADD/Q₁₀);
- retort process fits: cycle time and fuel vs mass, fat fraction, container and start temperature, calibrated on operator logs that no free source publishes, so Indeterminate until a Shadow tenant;
- refractory wear as a **reference class** (hearth 1,000–5,000 cases, reline ~3,000; E281–E282), not physics;
- emission factors (NEI cremation TSD [U]);
- AH/NOR recipes;
- product catalogs (vault and casket dimensions, gauges);
- weathering damage functions;
- fleet road-load (EPA test-car list [U]).

**Legal thresholds are not cards.** OSHA formaldehyde limits (E269), afterburner temperature and residence rules (E268), refrigeration deadlines (E265) and cemetery setbacks go in `fdcare-law` as cited, effective-dated, jurisdiction-keyed rule packs. matdb's claim model has no jurisdiction or effective-date axes, and a law is not a material property.

**6.6.5 Worker studies**, ranked by decision value (DESIGN; the gym reads surfaces, never the worker — forestry INV-WORKER-1):

| Study | Lane | Decision it informs (B4) | Phase |
|---|---|---|---|
| WS-COOLER | `frankensim system` scene: `HeatCapacity` (body, DC-P1 card or downstream twin) + `Conductance` (wrap, tray, air) + coil card (validity covers 277–282 K, X-B1-10) + door infiltration | hours to the legal temperature bound after a power or door failure; holding capacity per kW; generator and surge choices | M1 scene; M2 surface |
| WS-RETORT-SHELL | `frankensim system` / fs-conduction layered wall with UA-FSIM-01 refractories (downstream twin first) | preheat energy and time vs consecutive cases (UK ~10 m³ at 2 a day falling below 5 m³ at ≥ 6, E281), which feeds cycle-time and scheduling surfaces; it flips the add-a-retort decision in the high FS-1 case (X-B1-14) | M2 |
| WS-PREP | downstream well-mixed box model C(t) = G/Q(1−e^(−Qt/V)) until UA-FSIM-08 | ventilation adequacy **screen** (never OSHA compliance; `NoRegulatoryCertification`) | M3 |
| WS-VAULT | fs-mbd-material hydrostatics (E196) | flood-zone interment risk (FS-2) | M3+ |
| WS-GPR | fs-em plane wave (E197) screen; gprMax oracle out of process | value of a ground survey vs register reconciliation (FS-2) | M3+ |
| WS-AH, WS-NOR, WS-MONUMENT | — | low decision value at FS-1/FS-2 | deferred |

Each surface pack records:

- producer pin and binary digest;
- scene digest;
- input card digests;
- validity box;
- calibration split and coverage (surrogate packs use split-conformal calibration, X-B1-9);
- `Color::Estimated`;
- `NoRegulatoryCertification`.

The gym refuses a query outside the box (FDCARE-REF-6xx).

### 6.7 The franken_accounting bridge (DESIGN)

**Division of authority.**

- **FDC's event ledger** is the authority for operational and contract facts: custody events, contracts and line items, payments, statutory deposits made, trustee statements received (as third-party evidence), deliveries and services performed, cancellations, construction-completion attestations, and space assignments.
- **FA** is the authority for the book, in Real and Shadow worlds only.

**The compiler.** `fdcare-acct::compile(events, policy: AcctPolicy@ver, rules: RulePack@ver) -> Vec<JournalIntent>` is pure and deterministic.

- `JournalIntent { book, entity, family, month, legs, workpaper_digest, key }`.
- Granularity: one summary per (book, entity, family, month) (R4 §4.5).
- Keys follow R4's scheme with the new prefix, e.g. `fdcare1:BK-USD-GAAP:extsub:TR-FL-PNF:tr-earn:2027-03:g0` = 55 B, under FA's 64 B limit (E080).
- `AcctPolicy` carries the ten policy objects on which SCI, Carriage and Park Lawn differ (E276), so the simulator never hard-codes SCI.
- Statutory formulas (FL per item, TX, CA, NY, ON) come from `fdcare-law` rule packs (B6). FA's Canon cannot express `max`/`min` (E087), so FDC computes and FA records with a Workpaper (R4 §4.4, part 2).

**Sim.** `SimFold` sums the legs of the intents by (account, entity, unit) to produce trial balances and statements for scoring. It is refused outside `WorldKind::Sim`. It has no periods, corrections, certificates or persistence. Its outputs carry `authoritative: false` and are never shown as a balance outside the episode, which keeps FDC inside R4's G-DC-1 ("FDC computes or displays an authoritative balance" → refuse).

**Real/Shadow.** Intents go to an append-only **signed intent outbox**. `fdcare-bridge` drives `fa --json`/`fad` through mining's slot automaton: `Planned → Prepared → Imported → Reviewed → Planned@FA → Committed`, plus `Refused | Replan | Indeterminate | Drift` (R4 §4.5).

- An `Indeterminate` outcome is reconciled by key, never retried blindly (mining exit 9, E022).
- FA's exit table has no 9 and its 4 means "environment"; it is translated at the bridge (E075).

**Topology.**

- Trusts are legal entities in the operating book (R4 §4.2).
- FS-1 needs 5–10 entities and FS-2 3–5.
- FS-3's synthetic gym company uses master trusts per (jurisdiction, type): 216 entities, under the cap. Per-cemetery care-fund adequacy is computed in FDC's trust subledger regardless.
- Real SCI-scale books need UA-FA-02 (post-genesis entities, cap above 256) before per-cemetery care trusts can exist in FA (X-B1-15).

**Data rules.**

- No natural person (decedent, purchaser, next of kin) is ever an FA party.
- No PII document goes to FA; FA cannot erase (E090 V18; R4 doctrine 4, G-DC-1).
- The CLI feed carries only `entity`/`party` dimensions (X-B1-12). OpCo summaries go as `PostEntry` with dimensions plus Workpaper until UA-FA-01 lands.

**Upstream asks.** Adopt R4's UA-FA-01…20 unchanged. P0 for FDC: UA-FA-01 (feed dimensions), UA-FA-02 (entities, FS-3 only), UA-FA-04 (scale), UA-FA-05 (authenticated SoD on trust withdrawals: dual control matters here because these are reserved human acts, B7).

### 6.8 Naming (DESIGN, FACT-checked)

- Prefix: `fdcare-`.
- Binaries: `fdcare` (CLI), `fdcared` (daemon), `fdcare-sealer`, `fdcare-mcp`.
- Other names: env `FDCARE_*`; refusals `FDCARE-REF-nnn`; format magic `FDCR`; matdb pack ids `fdcare-…`.

Checks:

- crates.io 404 for `fdcare`, `fdcare-core`, `fdcared` (X-B1-4).
- No binary-name collision on this Mac or in Debian trixie (R5 §3.5, DIGEST).
- `fdc` collides with CAN-FD and floppy-controller crates (R5 §3.4).
- `fdeath-` reads badly in a product used around bereaved families (judgment).
- **OPEN-NAMES:** reserve `fdcare` and `fdcare-core` at M0 (owner action). Until then, nothing is published.

### 6.9 Bets, gates and kill criteria (arithmetic stated up front)

| ID | Statement | Test, milestone | Arithmetic / threshold | On failure |
|---|---|---|---|---|
| BET-B1-1 | one 0.7.0 id holds through M2, at ≤ 1 agent-day per bump | GATE-SUB-01 (M0); GATE-PIN-BUMP at each bump | binary: `cargo metadata` shows 1 asupersync id; bump touches ≤ 8 crates (expected 2) | freeze the pin and file upstream asks; never a second runtime |
| BET-B1-2 | in-memory projections suffice through M2 | M1 Assetbase load plus FS-2 register | RSS ≤ 512 MiB for national graph + one FS-2 estate (estimate ≈ 290 + 18 MiB, X-B1-16) | fsqlite by exact git rev on the 0.7 line in a projection-only crate, or wait for a `^0.7` release (§4 item 1) |
| BET-B1-3 | FrankenSim lands ≥ 1 P0 card pack within 12 weeks of submission | submission M1; check M1 + 12 weeks | count ≥ 1 of {UA-FSIM-01, -06, -09} landed | twins become permanent; no FDC deliverable waits (KILL-B1-UPSTREAM) |
| BET-B1-4 | `frankensim system` scenes express WS-COOLER without new FrankenSim code | M1 scene run on a pinned binary | scene runs; energy ledger closes (the kernel reports its energy, entropy and stream ledger, X-B1-9) | worker workspace with path deps at a pinned rev (forestry worker-fsim), else handbook-range cards (KILL-B1-WORKER) |
| BET-B1-5 | compiler fold = FA on every KAT-DC | compiler M1; FA M3 | 0 differences across R4's 22 KAT-DC cases | stop Real/Shadow posting; fix the compiler or policy, not FA |
| GATE-AS-RUN-01 | asupersync exercised in M0 | M0 | 2 lab suites green, seeds 0…999 | M0 stays open |
| GATE-AS-SEC-01 | R5 INT-AS-SEC-001 (a)–(f) plus INV-CX-5/6/7 | M0 | all pass; (f) asserts no inheritance at 0.7.0 | block the release |
| GATE-LIFT-01 | lifts bit-identical | M0 | golden vectors (BLAKE3 test vectors, Philox known answers, det transcendentals): 0 mismatches | drop the lift and write an analogue |
| GATE-CARD-01 | Data posture offline and pinned | M1 | drift 0; a 4 °C body-cooler query passes; a 900 °C Choi–Okos query refuses | block the merge |
| GATE-SURF-01 | every surface carries the §6.6.5 provenance | M2 | 7 of 7 fields present; out-of-box query refuses | surface not admitted |
| GATE-SURF-VOI | a surface must flip ≥ 1 planted FS-1 decision against a handbook-range card | M2 (with B3/B4) | ≥ 1 flip across the planted set (P3 predicts a flip in the high case) | retire that study (KILL-B1-SURF) |
| INT-FA-DC-001 | R4 FA-ACC-DC-01…14 plus mining FA-ACC-01…13 at the pinned FA rev | before any Real/Shadow posting (M3) | all pass; FA-ACC-09 p99 ≤ 2 s at 10⁵ entries (TARGET, E091); FDC volume ~24k entries a year at SCI scale (R4 §4.5, DIGEST) reaches 10⁵ in ~4 years | no Real/Shadow book; outbox holds; ship statements as compiler output labelled `not a book of record` (KILL-B1-FA) |
| GATE-FSIM-RECONV | P-7 (i)–(iii) | quarterly | 3 of 3 | stay Airlock / Data |
| GATE-FSIM-GRAD | graduation to H-B1-G | after RECONV and Component v1 | physics-sensitive share ≥ 2% of FS-1 cost, **or** a surface binds a safety or legal constraint in ≥ 1 planted case | stay with cards plus scenes |

### 6.10 OPEN items (each with a fail-closed default)

| ID | Item | Fail-closed default |
|---|---|---|
| OPEN-LIC-1 | Effect of the asupersync/suite rider ("evaluation harness", X-B1-19) on the gym, on agents from restricted vendors and on client distribution | owner and counsel decide; until then no external distribution of the gym and no claims about restricted vendors' agents |
| OPEN-DC-3 | Do human reference body-composition cards go upstream? | downstream `fdcare-` twin only |
| OPEN-DC-6 | IT'IS, NIST WebBook and ICRP licence compatibility with `redistribution permitted` | the pack is not submitted; restricted downstream corpus, never exported |
| OPEN-NAMES | Reserve `fdcare`, `fdcare-core` | no publication |
| OPEN-FSQL | First fsqlite release requiring `^0.7` | no fsqlite in main |
| OPEN-ASR-TEL | `fw` quality on 8 kHz audio; recording consent in all-party-consent states | ASR off in Real |
| OPEN-OCR-HW | Handwriting OCR for registers | human-in-the-loop |
| OPEN-SURR-ARCH | UA-FSIM-25 accepted? | scenes run with `frankensim system` only; surfaces fitted downstream by FDC's own conformal step in `fdcare-cards` |
| OPEN-FA-ENT | SCI's real trust and entity inventory (Exhibit 21; state filings) | gym uses the master-trust topology; per-cemetery care in FDC's subledger |
| OPEN-PROMPT | The misfiled `deep_research_prompt.md` (E005) | not used as scope |

---

## 7. Flagship check

- **FS-1 metro cluster.**
  - Main closure only, no FA in Sim: the compiler folds preneed collections, deposits (FL or TX rule packs), maturities and cremation revenue into statements every episode.
  - The 5–10 FA entities exist only when a Shadow tenant appears.
  - Cooler warm-up and retort shell surfaces inform the two capacity decisions where physics matters: generator and surge, and add-a-retort, which cycle time flips in the high case (X-B1-14).
  - Fleet uses downstream road-load cards (FrankenSim has no vehicle model, E199).
  - First-call ASR is off in Real.
- **FS-2 cemetery estate.**
  - The space register (0.15–0.30M spaces) is held in memory.
  - The paper register enters through the handwriting human-in-the-loop lane, with knowledge state `estimated` until two-key verified (OCR is a hint).
  - Vault buoyancy and GPR are M3+ screens (fs-mbd-material hydrostatics; plane-wave GPR; gprMax as an oracle).
  - Perpetual-care trust is one FA entity in Real.
  - Stone and bronze cards are upstream asks P1/P2, with downstream weathering damage functions.
- **FS-3 deathcare company.**
  - The synthetic company runs on the master-trust topology (216 entities).
  - Real SCI-scale books wait for UA-FA-02, because per-cemetery care trusts give 668 entities.
  - Canadian CAD books need UA-FA-10 (cross-book consolidation); until then the pack consolidates, citing certificates (R4 §4.2).
  - Comparable-location KPIs are compiler outputs with `rules_version` (R4 G-DC-7).

**Falsifier (b), re-checked for B1's domain.** Decisive substrate quantities are code facts — pins, requirements, caps, validity boxes — all verified here, so (b) does not fire for B1. For the physics:

| Quantity | Published model | Free data |
|---|---|---|
| Body cooling and warm-up | Choi–Okos plus a lumped network, in FrankenSim | none found for mortuary coolers [U] |
| Retort shell heat-up | layered conduction | none per unit |
| Retort cycle time, fuel per case and wear | vendor ranges only (E280–E282) | no per-case model; Texas publishes per-site annual counts only (E345) |
| Emission factors | — | free federal source (NEI TSD [U]) |

So the retort and cooler surfaces are capped at **Estimated**, and operator logs (a Shadow tenant) are required for anything stronger. That is a binding limit on what the twin can claim about crematory performance, stated now rather than discovered at M2.

---

## 8. Plan-ready summary (≤ 60 lines)

- **Postures (6):** Consume (exact crates.io pin + checksum) · Lift (file-level, provenance header, `registries/lifts.toml`, golden test) · Data (FrankenSim matdb TSV at a pinned commit) · Airlock (pinned binary, robot NDJSON, content-addressed) · Oracle (dev/lab only) · Pattern.
- **main workspace:** `nightly-2026-08-31`, zero own `#![feature]`, one asupersync `=0.7.0` (checksum `dd9be531…`) owned by `fdcare-runtime`; consumes fsci-stats/-opt `=0.5.1`; franken-decision/-evidence `=0.7.0` optional from M2.
- **Other workspaces:** `fdcare-ingest` (may link fsqlite `=0.5.1` read-only, asupersync 0.6.2 confined; emits a sealed Assetbase) · `fdcare-mcp` (M2, fastmcp `=0.14.0`) · `fsim-scenes/` (data run by a pinned `frankensim` binary).
- **Never in main:** FrankenSim crates, fsqlite, fastmcp, frankensearch, franken_markdown `batch`, the fnx asupersync feature, FA crates, `franken_kernel::Cx`, tokio, rusqlite, ort, arrow/parquet, pyo3, openssl-sys, aws-lc-sys.
- **Lifts:** fs-blake3; `fs-rand/src/philox.rs`; `fs-math/src/{det.rs, det/extended.rs, dd.rs}`; fs-eproc. fs-evidence is not liftable (nightly fs-qty), so pattern only. Analogues: fs-voi, fs-robust.
- **One `Cx` (INV-CX-1…7):** only `fdcare-runtime` names asupersync; kernels take `KernelCtl{seed, now, budget, cancel}`; one task per episode, never per DES event (9.6–51 min vs 1.1–5.7 ms per request); explicit service handles into child regions (defect in 0.6.0–0.7.0, fixed only at unreleased `bafdd9972`); `is_quiescent()` before any "closed" record; no legacy third-party macaroon caveats.
- **Crates through M1 (12):** core, claim, ledger, law, world, gym (+ `fdcare-sealer` bin), acct, cards, runtime, bridge, cli, xtask. A crate exists only with its first gate test; a 13th needs an ADR; LOC is reported, never a control; no WIP cap.
- **Pins:** P-1 exact · P-2 one id per workspace (`deny.toml`) · P-3 default-features off · P-4 no sibling type in formats · P-5 no `#![feature]` · P-6 monthly review, bump on a 0.7.x containing `bafdd9972` · P-7 FrankenSim Cargo edge only after RECONV (0 of 3 conditions met today).
- **Media:** printed OCR via `focr` (`Assertion` until two-key review) · handwriting human-in-the-loop (`trocr` descriptor-only) · telephone ASR via `fw` unverified, advisory, off in Real · TTS M2+, never voice cloning · search in-memory, later `fsfs` without default features.
- **FrankenSim role:** capacity and risk constraints, not economics. Physics is 0.28–0.47% of FS-1 revenue; each 0.5 h of retort cycle time moves utilisation 11–13 pp.
- **Upstream (UNCOMPILED patches, downstream twins from day one):** P0 UA-FSIM-01 refractories, -06 Hg, -09 embalming chemicals, -02 reference body composition (owner ruling first); P1 flue species, tissue, stone, soil dielectric, board/char. Schema asks UA-FSIM-19/20/21/22; new UA-FSIM-25 (surrogate archetype namespace).
- **Downstream `fdcare-` cards (≤ Estimated):** body-composition populations, cooling, decomposition, retort fits (Indeterminate until operator logs), wear reference classes, emission factors, recipes, catalogs, weathering, fleet road-load. Legal thresholds live in `fdcare-law` rule packs, never in cards.
- **Studies:** WS-COOLER (M1 scene, M2 surface) and WS-RETORT-SHELL (M2) first; WS-PREP screen M3; WS-VAULT, WS-GPR M3+; AH, NOR, monument deferred. The gym reads surfaces, never the worker.
- **Accounting:** the event ledger is the authority for facts. `fdcare-acct` is a pure compiler (events + `AcctPolicy@ver` + `RulePack@ver`) emitting FA-format monthly intents. `SimFold` serves the gym only (`authoritative: false`, G-DC-1). FA via `fa`/`fad`, with a signed outbox and slot automaton, is the sole book of record for Real/Shadow. Trusts are entities; no PII to FA; exit codes translated at the bridge.
- **FA entities:** FS-1 5–10 · FS-2 3–5 · FS-3 216 on master trusts (668 with per-cemetery care trusts, which needs UA-FA-02). Blocking asks: UA-FA-01, -02 (FS-3 only), -04, -05.
- **Naming:** `fdcare-*`; binaries `fdcare`, `fdcared`, `fdcare-sealer`, `fdcare-mcp`; `FDCARE-REF-nnn`; `FDCARE_*`; magic `FDCR`. Names are free on crates.io; reservation is OPEN.
- **Gates:** SUB-01, AS-RUN-01, AS-SEC-01, LIFT-01, PIN-BUMP, CARD-01, SURF-01, SURF-VOI, INT-FA-DC-001, FSIM-RECONV, FSIM-GRAD.
- **Bets:** (1) one 0.7.0 id through M2 · (2) in-memory projections ≤ 512 MiB · (3) a P0 card lands within 12 weeks · (4) scenes express WS-COOLER · (5) compiler = FA on 22/22 KAT-DC.
- **Kills:** UPSTREAM (no P0 pack in 12 weeks → permanent twins) · WORKER (scenes and pinned worker both fail → handbook cards) · SURF (no decision flip → retire the study) · FA (kit fails at M3 → no Real book; statements labelled "not a book of record"). Never build a GL; never a second runtime.
- **OPEN (fail-closed):** LIC-1 rider vs gym (no external distribution until ruled) · DC-3 · DC-6 · NAMES · FSQL · ASR-TEL · OCR-HW · SURR-ARCH · FA-ENT · PROMPT.
- **Corrections:** the child-region defect is not new in 0.7.0; the kitchen surrogate lane is archetype-gated; legal thresholds come out of R3's card list; `fdeath-`/`fdc-` are retired; sibling HEADs have drifted.

---

### Bead update log

Each bead was updated from `planning/brenner` with `br update <id> --description-file <file>` on 2026-11-28. The file is the bead's original description with its `state:` and `confidence:` lines replaced and `verdict:`, `verdict_reason:` and `verdict_ref:` lines appended. All 10 updates returned 0 on the first attempt. A read-back with `br show <id> --json` confirmed every value:

| Bead | state | confidence | verdict |
|---|---|---|---|
| `bb-45e` | downgraded | medium | DOWNGRADE → pattern source |
| `bb-d7b` | survived | medium | SURVIVE (amended) → core runtime posture |
| `bb-e5x` | downgraded | medium | DOWNGRADE → airlock rule inside B |
| `bb-27x` | killed | high | KILL |
| `bb-x90` | killed | high | KILL (as posture); lift list kept inside H-B1-F |
| `bb-pb3` | survived | medium | SURVIVE (amended) → FrankenSim posture |
| `bb-quq` | downgraded | medium | DOWNGRADE → graduation path only |
| `bb-8s9` | survived | medium | SURVIVE (amended), merged into H-B1-J |
| `bb-x5e` | killed | high | KILL |
| `bb-jgp` | survived | medium | SURVIVE (amended) → accounting architecture |
