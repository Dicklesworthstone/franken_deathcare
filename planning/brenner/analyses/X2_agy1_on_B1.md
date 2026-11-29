# X2 — Cross-Examination of B1 (`analyses/B1_substrate_frankensim_fa.md`)

| Field | Value |
|---|---|
| Attacker / Target | Pane `agy_1` (Gemini) attacking `analyses/B1_substrate_frankensim_fa.md` (pane `cc_1`, Claude; 10 beads `bb-45e`..`bb-jgp`) |
| Session / Workspace | `RS-20261128-how-should-frankendeathcare-be` · `/Users/jemanuel/projects/franken_deathcare/planning/brenner` |
| Operators | `† Theory-Kill`, `✂ Exclusion-Test`, `⊘ Level-Split`, `⊞ Scale-Check` |
| Inputs checked | `B1` (full); `b1_substrate_probe.py` (re-run via `python3 -I`, exit 0); `MO-X-cross-exam.md`; `question_of_record.md`; `MOR_CASE.md`; `B2`–`B7` (§0, §6, §8, seam anchors); primary files in `frankensim`, `asupersync`, `franken_accounting`, `frankensqlite`, `fastmcp_rust`, `frankensearch`, `franken_markdown`, `franken_ocr`, `franken_whisper` (all read-only; no cargo; no deletions). |
| Live repo drift | `frankensim` working tree now has **204** dirty paths (was 170 in `X-B1-7`), and `frankensim/Cargo.lock:117-120` now holds **one** `asupersync` id (`0.7.0` path), not two (`0.6.2` + `0.7.0`). |

---

## 0. Verdict (one screen)

B1's substrate spine holds: single `asupersync =0.7.0` in `fdcare-runtime`, `GATE-AS-RUN-01` in M0, process airlocks for mismatched runtimes, `fdcare-` prefix, conservative media lanes, compiled-projection separation from `franken_accounting` (FA), and all three `KILL` verdicts (`H-B1-D`, `H-B1-E`, `H-B1-I`).

Seven concrete failures break B1's recommended design and must be amended before synthesis:

1. **`BET-B1-4` and `H-B1-F`'s no-code worker amendment fail on FrankenSim's source (`†`).** `frankensim system` has **0** cooling-coil, walk-in, Gosney–Olama, or Choi–Okos element kinds (`system_command.rs:91, 1364-1497`; `system_command/materials.rs:1-46`). `surrogate compile` supports only `"walkin_stage1_btu_wall"` (kitchen 4-inch pans) and `"polynomial_doe"` (`surrogate_command.rs:48-61, 293-376`), so `UA-FSIM-25` alone cannot compile deathcare surrogates.
2. **`WS-RETORT-SHELL` cannot deliver `P3`'s add-a-retort flip (`⊘`, `✂`).** Refractory conduction governs morning preheat (±20 min/day = **±3.33 pp**), not per-case combustion/calcination cycle time (±0.5 h = 11–13 pp), which FrankenSim lacks (`E195`, `E199`). `P3`'s 92.8% peak is also an artifact of locking 1 shift × 10 h with zero trade overflow. B1 also misquotes its `P2` revenue share (`0.28–0.47%`) as "FS-1 cost" (`B1:240, 419, 568`).
3. **`P4`'s 216-entity master-trust topology breaks FA and perpetual-care law (`†`, B1↔B6).** Pooling 46 US (USD) + 8 CA (CAD) jurisdictions into one book violates FA's single-functional-unit rule (`fa/src/consolidation.rs:3-5, 18-20`) and contradicts `B1:604`. Pooling 65 TX or 64 FL cemeteries into one FA `legal_entity` defeats FA's `per-(unit, legal_entity)` balance law (`E077`) over inviolable per-cemetery care corpora (`E253`). B6's 4 regional US USD books (619 entities) + 1 CAD book wins.
4. **Feeding `SimFold` into "scoring" violates B3 and B6 (`⊘`, B1↔B3↔B6).** B3 scores `S = Σ d(t)·cash + d(H)[M_runoff + M_going − L]` (`B3:29, 448`), and B6 enforces `GATE-ACCT-INVAR-01` (swapping any of the 11 policy objects changes score by 0, `B6:444-445, 672, 780`). `SimFold` must feed agent `StepView` observation and KAT parity only.
5. **`P5` (`287 MiB`) / `BET-B1-2` (`≤ 512 MiB` through M2) collides with B2's `~16.2 GiB` twin, and one Assetbase snapshot violates ODbL (`⊞`, `✂`, B1↔B2↔B5).** Split `fdcare-ingest` into `AssetbaseCore` (T0/T1) + `AssetbaseOdbl` (T1-SA) joined by opaque ID; scope `≤ 512 MiB` to M0–M1 wedge + sparse skeleton (`0.22 GiB`).
6. **§6.4's closed 12-crate/binary map omits `fdcare-authd` (B7), bundles `fdcare-sealer` inside `fdcare-gym` (B3), and collides with B2's `fdcare-atlas`/`fdcare-demand` (`✂`).**
7. **B1's `fs-math` lift list does not compile (`†`).** `det.rs:159,178,203,443,781`, `det/extended.rs:32`, and `dd.rs:15` import `crate::payne` and `crate::eft`, both omitted from `X-B1-11`/`§6.1`/`§8`. `fs-eproc` unit tests also call `fs_obs::*` (`fs-eproc/src/lib.rs:515-534`), and `gas_liquid.rs:1-10` (`B1:444`) matches three files.

---

## 1. Locator audit

Twenty-two load-bearing FACT claims audited directly against primary files, commands, and `MOR_CASE.md`.

| # | B1 claim & locator | Source / command checked | Status | Finding |
|---|---|---|---|---|
| 1 | `X-B1-1` (`B1:143`): `asupersync` `a97b22e9c` (`v0.7.0-240`); no tag has `bafdd9972` | `git -C asupersync log -1; describe --tags; tag --contains bafdd9972` | **VERIFIED** | Exact commit, tag distance, and empty tag set confirmed. |
| 2 | `X-B1-2` (`B1:144`): child-region defect entered `9e07b33b6` and sits in `v0.6.0`/`v0.6.2`/`v0.7.0` | `git log --diff-filter=A -- src/cx/child_region.rs`; `git show <tag>:src/cx/child_region.rs` | **VERIFIED** | Ancestor of all 3 tags; 4 `parent_remote`/`parent_blocking_pool: Option` lines in each vs 0 at HEAD. |
| 3 | `X-B1-3` (`B1:145`): `v0.7.0` fixes `commit_section`, `RwLock`, complete lab traces | `asupersync/CHANGELOG.md:310-343` | **VERIFIED** | Quotes match `:310-316`, `:330`, `:335-343`. |
| 4 | `X-B1-4` (`B1:146`): crates.io max versions, reqs, 404 for `fdcare*` | Offline audit vs probe table & sibling `Cargo.toml`s | **UNVERIFIABLE** (live API) **[U]** | Local manifest versions match; live crates.io 404s not re-fetched. |
| 5 | `X-B1-5` (`B1:147`): P1 compatibility 8/11 at `0.6.2`, 6/11 at `0.7.0` | `python3 -I deliverables/scripts/b1_substrate_probe.py` (re-run, exit 0) | **VERIFIED** | Reproduced identically. |
| 6 | `X-B1-6` (`B1:148`): suite HEAD manifests (`fsqlite 0.7.0`, `fastmcp =0.6.2`, etc.) | `git describe` + `Cargo.toml` in all 6 sibling repos | **VERIFIED** | Exact tags/reqs confirmed across `frankensqlite`, `fastmcp_rust`, `frankensearch`, `franken_markdown`, `franken_ocr`, `franken_whisper`. |
| 7 | `X-B1-7` (`B1:149`): `frankensim` `09fa00f3ff`, `nightly-2026-07-06`, 0 deathcare hits, 170 dirty, 2 `asupersync` ids in `Cargo.lock` | `git status --porcelain \| wc -l`; `grep 'name = "asupersync"' -A 3 frankensim/Cargo.lock` | **STALE (LIVE DRIFT)** | Commit, toolchain, 0 hits verified. Now **204** dirty paths and **one** `asupersync` entry (`0.7.0` path, `Cargo.lock:117-120`), so `GATE-FSIM-RECONV` (i) already passes (1/3, not 0/3). |
| 8 | `X-B1-8` (`B1:150`): `fs-porous`, `fs-system`, `fs-multiphase` added since 2026-11-09 | `git -C frankensim log --since=2026-11-09 --diff-filter=A` | **VERIFIED** | `fs-system` (Nov 9), `fs-porous` & `fs-multiphase` (Nov 26). |
| 9 | `X-B1-9` (`B1:151`): `frankensim` verbs, `elements.rs:1499,1650,1789,1905`, `surrogate compile` regex `^(NSF\|ARCH)-` | `fs-cli/Cargo.toml:14-15`; `fs-cli/src/lib.rs:477-510`; `elements.rs`; `system_command.rs:91,1364-1497`; `surrogate_command.rs:48-61,207,293-376` | **PARTLY WRONG (CRITICAL OMISSION)** | Cited lines exist, **but** `system_command.rs` has 0 coil/walkin/Gosney–Olama/Choi–Okos kinds (`NO_CLAIM:91` states *"no material-card resolution"*), and `surrogate compile` supports only `"walkin_stage1_btu_wall"` and `"polynomial_doe"` (§3.1). |
| 10 | `X-B1-10` (`B1:152`): walk-in cooler 268.15–293.15 K; Choi–Okos −40..150 °C valid, refuses outside −50..250 °C | `kitchen-v1/surfaces/lumped-cooling-coil-walkin/constitutive.tsv:15,31`; `proximate.rs:14-18,1148` | **VERIFIED** | Exact bounds and `ChoiOkosTable::from_card` at `:1148` confirmed. |
| 11 | `X-B1-11` (`B1:153, 315`): `fs-math` lift `{det.rs, det/extended.rs, dd.rs}`; `fs-eproc` deps; `fs-evidence` unliftable | `fs-math/src/{det.rs, det/extended.rs, dd.rs, payne.rs, eft.rs}`; `fs-eproc/{Cargo.toml, src/lib.rs:515-534}` | **WRONG** | `det.rs:159,178,203,443,781`, `det/extended.rs:32`, and `dd.rs:15` unconditionally call `crate::payne` and `crate::eft` (both omitted — won't compile). `fs-eproc` unit tests also call `fs_obs::*` and dev-deps include `fs-surrogate`. `fs-evidence` unliftability verified. |
| 12 | `X-B1-12` (`B1:154`): FA 0 commits, `MAX_ENTITIES = 256`, `asupersync 0.5.0`, RED, 6 feed fields | `franken_accounting`: `rev-list`, `genesis.rs:110-111`, `Cargo.lock:122-125`, `README.md:16,26`, `external_subledger.rs:104-115` | **VERIFIED** | All five items confirmed verbatim. |
| 13 | `X-B1-13` (`B1:155` vs `240, 419, 568`): P2 `$57k–$185k = 0.28–0.47%` of revenue (later quoted as "of cost") | Re-ran P2 + checked against `E216` SCI margins (20.9% funeral, 33.6% cemetery) | **PARTLY WRONG** | Probe gives `0.28–0.47%` of **revenue**. `B1:240, 419` misquote it as `% of cost` (actual: `0.37–0.63%` of total cost; `0.55–0.96%` of funeral cost; `2.10–3.65%` of funeral GP). |
| 14 | `X-B1-14` (`B1:156, 232, 482`): P3 retort utilization 50/64/77% (peak 76 vs 93%); attributed to `WS-RETORT-SHELL` | Re-ran P3 + checked `E195`, `E199`, `E283` | **VERIFIED (math) / WRONG (attribution)** | Arithmetic reproduces, but shell conduction preheat is ±3.33 pp, not 11–13 pp, and 1-shift lock ignores 2-shift/trade overflow (§3.2). |
| 15 | `X-B1-15` (`B1:157, 526, 602`): P4 FS-3 master trusts 216 vs per-cemetery 668 | Re-ran P4 + `fa/src/consolidation.rs:3-5,18-20`, `E077`, `E200`, `E202`, `E253` | **VERIFIED (math) / WRONG (model)** | `54+54×3=216` reproduces, but illegally mixes USD+CAD in one book and breaches per-cemetery care inviolability (§3.3). |
| 16 | `X-B1-16` (`B1:158, 556`): P5 national graph 287 MiB proves `≤ 512 MiB` through M2 | Re-ran P5 vs `B2:421-428` (`X-B2-1`) | **VERIFIED (math) / WRONG (M2 scope)** | `287 MiB` reproduces, but omits B2's `9.3 GiB` demand cube, `≤ 5.7 GiB` drive-time graph, and active contract worlds (§3.5). |
| 17 | `X-B1-17` (`B1:159`): P6 spawn overhead `1.1–5.7 ms` vs `9.6–51 min` | Re-ran P6 | **VERIFIED** | Exact output: `1.1 ms / 9.6 min` and `5.7 ms / 51.2 min`. |
| 18 | `X-B1-18` (`B1:160`): `franken-decision`/`-evidence` symbols | `franken_decision/src/lib.rs:247,418,679,916`; `franken_evidence/src/lib.rs:62` | **VERIFIED** | Exact lines and symbols confirmed. |
| 19 | `X-B1-19` (`B1:161`): `asupersync/LICENSE:12-38` rider includes "evaluation harness" | `asupersync/LICENSE:36-39` | **VERIFIED** | Exact phrase confirmed. |
| 20 | `§6.6.3` (`B1:442-445`): oracle anchors incl. `gas_liquid.rs:1-10` | `find frankensim/crates` + reads | **PARTLY WRONG** | 5/6 verified; bare `gas_liquid.rs:1-10` (`B1:444`) matches **3** files under `fs-thermochem/src/stoichiometry/thermodynamics/`. |
| 21 | `B1:324`: S0 crates check on `stable 1.100` | `rustc +stable --version` | **VERIFIED** | `rustc 1.100.0 (0ef1bc386 2026-11-09)`. |
| 22 | `B1:512`: `AcctPolicy` holds "ten policy objects" (`E276`) | `MOR_CASE.md:505` vs `B6:633-634` | **STALE (vs B6)** | Matches E276, but B6 added `property_recognition_trigger` (P4) → **11** policy objects. |

---

## 2. Failed attacks (stated plainly)

1. **Resurrecting `H-B1-A` (`=0.6.2`):** Failed. `X-B1-2` proves child-region handle loss spans `0.6.0`/`0.6.2`/`0.7.0` alike; `X-B1-3` proves `0.7.0` fixes lab-trace completeness and commit sections needed by `GATE-DET` and `LedgerWriter`; `frankensqlite` HEAD and `frankensim`'s working lock are already on `0.7.0`.
2. **Breaking `INV-CX-1..7` or `P6`:** Failed. `P6` reproduces identically (`1.1–5.7 ms` vs `9.6–51.2 min`); `GATE-AS-RUN-01` closes mining's failure (`E044`); the wasm-only `tokio` edge (`B1:329`) is benign on native (`R5:327`).
3. **Attacking `fdcare-` prefix (`§6.8`):** Failed. `fdc` collides (`R5 §3.4`), `fdeath-` is poor UX around bereaved families, and `B2`/`B7` already adopted `fdcare-`.
4. **Attacking media-lane guardrails (`§6.5`):** Failed. `focr` as `Assertion`, handwriting human-in-the-loop (`E135`), `fw` off in Real (`E136`), and no `ftts` voice cloning (`E138`, `E261`) are strictly grounded.

---

## 3. Attacks that land

### 3.1 `frankensim system` and `surrogate compile` cannot run `WS-COOLER` or deathcare surrogates (`† Theory-Kill`)

**Target (`B1:24, 231, 459, 481, 558`).** B1 eliminates an FDC worker crate by claiming `frankensim system` runs `WS-COOLER` as data (`HeatCapacity` + `Conductance` + walk-in coil card + Gosney–Olama door infiltration) and `surrogate compile` needs only `UA-FSIM-25` (relaxing `^(NSF|ARCH)-`).

**Code refutation.**
1. **Zero cooler/infiltration/Choi–Okos kinds in `frankensim system`.** Across all 47 variants of `enum Kind` in `frankensim/crates/fs-cli/src/system_command.rs:1364-1497` and all 13 submodules in `system_command/`, `cooling_coil`, `walkin`, `gosney`, `infiltration`, `choi`, and `kitchen` appear **0 times**. Lumped elements (`heat_capacity`, `conductance`, `heater`, `flow_source`) carry `NO_CLAIM` (`system_command.rs:91`): *"constant parameters ... **no material-card resolution**, contact, friction, phase change or step-size error control."* Meanwhile `system_command/materials.rs:1-46` resolves compiled `FSMATPK` `NormalizedMaterialCardPack` scalar curves (`Cp`, `k`, `ρ`, `μ`) ONLY for `conduction_body`, `layer_conductor`, `resistor`, and `carreau_pipe` — **not** `kitchen-v1` `constitutive-v1` coil surfaces, Gosney–Olama infiltration, or `fs-thermochem` Choi–Okos proximate tables. Thus `WS-RETORT-SHELL` (`conduction_body`/`layer_conductor`) is partially expressible, whereas **`WS-COOLER` (`BET-B1-4`) cannot bind coil, infiltration, or Choi–Okos cards in `frankensim system` without new FrankenSim code**.
2. **`UA-FSIM-25` does not unlock `surrogate compile`.** `frankensim/crates/fs-cli/src/surrogate_command.rs:48-61, 293-376` hardcodes **only two scenarios**: `"walkin_stage1_btu_wall"` (hardcoded kitchen fields `naive_4in_pans`, `raw_entry_decidegf`, `door_open_min_per_hr`, `evap_capacity_btu_hr` calling `compile_walkin_stage1_pack`, `:484-496`) and `"polynomial_doe"` (compiles a caller-supplied Q32 polynomial, `:587`, NOT a `system` scene). Every other scenario returns `cli-surrogate-unknown-scenario` (`:373-375`). Opening the archetype regex leaves FDC with **zero** scene-to-surrogate compiler.

**Plan action:** **AMEND `H-B1-F`** and **KILL `BET-B1-4`'s no-code scene claim.** Implement `WS-COOLER` as a downstream lumped ODE + split-conformal surface builder in `fdcare-cards` reading `kitchen-v1` TSVs under Data posture (or admit a pinned `worker-fsim` workspace). Split `UA-FSIM-25` into `UA-FSIM-25a` (archetype namespace) + `UA-FSIM-25b` (generic `system`-scene DOE driver), keeping `OPEN-SURR-ARCH`'s downstream conformal fallback as the primary M1–M2 path.

---

### 3.2 `WS-RETORT-SHELL` vs `P3` (`X-B1-14`) is a level-split error + 1-shift fallacy (`⊘ Level-Split`, `✂ Exclusion-Test`)

**Target (`B1:156, 232, 482, 565, 592`).** B1 justifies `WS-RETORT-SHELL` under `GATE-SURF-VOI` by claiming `P3` shows ±0.5 h cycle-time error shifts utilization 11–13 pp (76.4% → 92.8% peak) and flips a ~$267k add-a-retort decision.

**Refutations.**
1. **Mechanism mismatch (`⊘`).** `WS-RETORT-SHELL` models refractory wall conduction — governing morning cold preheat (~45 min once/day, `E283`). Per-case cycle time (45–150 min, `E280`/`E283`) is set by remains combustion/calcination, body mass/adipose, container pyrolysis, and burner control — ALL absent from FrankenSim (`B1:419, 467`; `E195`, `E199`). A ±20 min/day shell-preheat uncertainty across 3 retorts × 250 days = ±250 h / 7,500 h = **±3.33 pp** (±4.00 pp peak) — under one-third of `P3`'s 11–13 pp.
2. **1-shift / zero-overflow lock (`✂`).** `P3` locks 1 shift × 10 h × 250 weekdays (`7,500 h/yr`), omitting:
   - *Second shift* (`E283`: 4 vs 8 cases/day on 1 vs 2 shifts): at 16 h/day (`12,000 h/yr`), high FS-1 at 2.5 h runs **48.3% annual / 58.0% peak** (at 20 h/day: **38.7% / 46.4%**) — no retort needed.
   - *Trade-crematory peak shaving* (`B4:204`: `$420` trade vs `$145` owned = `$275/case` incremental): at 2.5 h, peak-month load is `580.1 h/mo` vs an 85% 1-shift ceiling of `531.2 h/mo` → `48.9 h/mo` ≈ **19.2 cases/mo**. Overflowing ~40 cases over 2 winter months costs `~$11k/yr` incremental (`~$17k` gross) vs `$267k–$1.5M` capex + air permitting (`E268`, `E281`). On B5's 5-home TX wedge (`~1,005` cremations/yr), 2 retorts run ~42% even at 2.5 h.
3. **`P2` denominator swap (`B1:240, 419, 568`).** `b1_substrate_probe.py:134` computes `0.28–0.47%` of **total cluster revenue** (`$56.8k/$20.58M` and `$185.4k/$39.54M`), yet `B1:240, 419` quote it as `% of FS-1 cost` and `GATE-FSIM-GRAD` sets `≥ 2% of FS-1 cost`. Using `E216` SCI 2025 gross margins (20.9% funeral, 33.6% cemetery): physics is **0.37–0.63% of total cluster cost**, **0.55–0.96% of funeral cost**, and **2.10–3.65% of funeral gross profit**.

**Plan action:** **AMEND `H-B1-F`, `GATE-SURF-VOI`, `GATE-FSIM-GRAD`.** Re-scope `WS-RETORT-SHELL` honestly to preheat energy and hot-loading scheduling (`KA-DC-2`, `E281`/`E283`). Require `GATE-SURF-VOI` baselines to include 2-shift staffing and trade overflow. Fix `GATE-FSIM-GRAD` to cite `% of total cluster operating cost` (baseline `0.37–0.63%`).

---

### 3.3 `P4`'s 216-entity master-trust topology breaks FA and perpetual-care law (`† Theory-Kill`; B1↔B6 seam)

**Target (`B1:50, 157, 248, 526, 602`).** B1 fits FS-3 under FA's `MAX_ENTITIES = 256` via master trusts per `(jurisdiction, type)` (`54 + 54×3 = 216`), deferring per-cemetery care trusts (`668`) to `UA-FA-02`.

**Refutations.**
1. **Illegal USD+CAD pooling in FA (contradicts `B1:604`).** `b1_substrate_probe.py:161-165` sums `44 + 1 + 1 + 8 = 54` jurisdictions (46 US USD + 8 CA CAD) into ONE book. `franken_accounting/crates/fa/src/consolidation.rs:3-5, 18-20` restricts a multi-entity book to entities *"sharing its functional unit"*, leaving cross-book translation/CTA to `fa-76hy` (`UA-FA-10`, `E088`). `B1:604` itself states CAD books are separate.
2. **Defeats FA's balance law over inviolable per-cemetery corpora (B1 vs B6).** State/provincial statutes dedicate each cemetery's perpetual-care corpus to that cemetery with per-cemetery minimum funds (`$50,000` FL/TX, `$165,000` ON) and `"inviolable"` principal (`E253`, `MOR_CASE.md:482`; IRC §685(c) likewise bars pooling QFT beneficiaries, `E256`). FA's balance law (`E077`, `entity.rs:1-14`) holds per `(unit, legal_entity)`. Pooling 65 TX or 64 FL cemeteries (`E202`) into one FA entity destroys entity-level balance protection: cross-cemetery corpus invasion nets to zero inside that entity.
3. **Hygiene errors.** `P4` charges 3 trusts across funeral-only jurisdictions (`B6:180` counts 38 US cemetery jurisdictions, not 46; `E202` shows 0 SCI cemeteries in NY, MI, MA, NJ, CT, ME, RI, NH, ON, NS), omits pre-construction trusts (included for FS-1 at `P4:157`), and reserves **0 M&A spares** in a genesis-frozen book (`E078`).

**Why B6 wins (`B6:180-181, 623-632`).** B6 uses **4 regional US USD books** (jurisdictions whole; `≤ 192` used + `≥ 64` genesis spares per book) holding **619 US entities** (`46` OC + `46` PNF + `38` PNC + `489` per-cemetery PC trusts) plus **1 CAD book** (`8` provinces, `17` cemeteries, `≤ 41` entities), with pack consolidation citing certified per-book TBs. Works on FA **today** without `UA-FA-02` and preserves per-cemetery corpus isolation.

**Plan action:** **AMEND `H-B1-H` and `§6.7`/`§7`.** Kill the 216-entity master-trust topology; adopt B6's 4 regional US USD books + 1 CAD book. Downgrade `UA-FA-02` from FS-3 legality blocker to multi-book simplification.

---

### 3.4 `SimFold` feeding "scoring" violates B3 and B6 (`⊘ Level-Split`; B1↔B3↔B6 seam)

**Target (`B1:261, 515, 590`).** `B1:515` states `SimFold` produces *"trial balances and statements **for scoring**"*.

**Refutation.** `B3:29, 448` scores `S(π, w) = Σ d(t)·cash + d(H)[M_runoff + M_going − L]` directly from harness cash and run-off marks. `B6:444-445, 633-635, 672, 780` enforces `GATE-ACCT-INVAR-01`: *"GAAP is observed, never scored; switching any of the 11 policy objects must change the score by exactly 0."* Routing `SimFold` into `S` re-opens `PX-DC-REC` recognition/amortization gaming (`E276`). Also `B1:512` lists 10 policy objects vs B6's **11** (adding `property_recognition_trigger`, `B6:633-634`).

**Plan action:** **AMEND `H-B1-J` and `§6.7`.** Restrict `SimFold` strictly to agent `StepView` observation (with 11 policy objects) and KAT-DC parity (`BET-B1-5`); forbid any dependency from `fdcare-gym::score` onto `SimFold` via `xtask`.

---

### 3.5 `P5` (`287 MiB`) / `BET-B1-2` fails B2's twin, and one Assetbase snapshot taints T0 under ODbL (`⊞ Scale-Check`, `✂ Exclusion-Test`)

**Target (`B1:36, 158, 325, 556`).** `P5` (`287 MiB`) backs `BET-B1-2` (`≤ 512 MiB` through M2), and `fdcare-ingest` reads NSD (T0) + OSM PBF (T1-SA) to emit *"a sealed, content-addressed Assetbase snapshot (sites, polygons, area units, distance pairs)"*.

**Refutations.**
1. **~32× memory gap vs B2 (`⊞`).** Compare `B1 P5` (`305 MiB` incl. FS-2) against `B2:421-428` (`X-B2-1`):
   - Drive-time graph: `B1` `225 MiB` vs `B2` **≤ 5.7 GiB** (`30M` K=25 nearest = `0.22 GiB` + `≤ 0.6B` isochrones + `0.2B` market pairs).
   - National demand field (`W=64`): `B1` **0 (omitted)** vs `B2` **9.3 GiB** (`39.2M` cells × 64 `f32`).
   - Focal/company worlds: `B1` `18.3 MiB` (FS-2 only) vs `B2` `0.83 GiB` (FS-1 × 64) + `0.41 GiB/world` (FS-3, 2.2M contracts).
   - Total: **~16.2 GiB** — `BET-B1-2` (`≤ 512 MiB`) holds ONLY for M0–M1 single-metro wedge + sparse K-nearest skeleton (`0.22 GiB`), NOT through M2.
2. **ODbL taint (`✂`).** Packaging T0 NSD attributes with T1-SA OSM cemetery polygons (`E331`) and Lane-O OSRM pairs (`E354`) into **one** sealed Assetbase creates an ODbL Derivative Database, breaching `B2:414` (`INV-DC-LANE`) and `B5:27` (`GATE-DC-DATA-01`).

**Plan action:** **AMEND `H-B1-B`, `BET-B1-2`, `§6.1`.** Emit two separate ID-linked artifacts: `AssetbaseCore` (T0/T1: NSD, Census/StatCan, TIGER Lane-T, THC polygons) and `AssetbaseOdbl` (T1-SA: OSM polygons + Lane-O OSRM pairs, opaque `SiteId`/`OriginId` keys only). Scope `BET-B1-2` (`≤ 512 MiB`) to M0–M1 wedge + sparse skeleton; use immutable memory-mapped columnar/tiled files for M2's `9.3 GiB` field and `≤ 5.7 GiB` isochrones (zero SQL, zero second asupersync).

---

### 3.6 Closed 12-crate & binary map (`§6.4`, `§6.8`) omits `fdcare-authd`, weakens `fdcare-sealer`, and collides with B2 (`✂ Exclusion-Test`)

1. **Missing `fdcare-authd` (`B7:22, 276`).** B7 requires a separate-OS-user `fdcare-authd` binary holding asymmetric `HumanRoot` keys as the sole constructor of `HumanAct`/`Override`/`LicenceBinding`. Absent from `§6.3`, `§6.4`, and `§6.8` (`B1:51, 540`).
2. **`fdcare-sealer` inside `fdcare-gym` (`B1:385`).** B3 (`B3:348, 379`, `INV-DC-GYM-3`) requires `fdcare-sealer` in its **own closure and separate OS user** so agent-side code cannot reach `GateOutcome` or seed-root constructors via crate-internal visibility.
3. **B2 collision & slot misallocation (`B2:396-397, 536`).** B2 defines `fdcare-atlas` and `fdcare-demand` (pushing `§6.4` to 14 crates under `SCOPE-2`), while B1 allocates a main M1 crate to `fdcare-cards` (0.28–0.47% physics opex; surfaces deferred to M2) and counts tooling `xtask` inside the 12-crate cap.

**Plan action:** **AMEND `§6.4` and `§6.8`.** Add `fdcare-authd` (separate OS user, M2) and split `fdcare-sealer` into its own minimal-closure crate (`own OS user`). Exclude `xtask` from the runtime cap and keep `fdcare-cards` as a module inside `fdcare-world` until M2 `GATE-SURF-VOI` passes, freeing room to host or fold `fdcare-atlas`/`fdcare-demand` cleanly.

---

### 3.7 Broken `fs-math` lift closure and minor specification defects (`† Theory-Kill`)

1. **Uncompilable `fs-math` lift (`B1:153, 315, 626`).** `fs-math/src/det.rs:159,178,203,443` and `det/extended.rs:32` call `crate::payne::*`; `det.rs:781` and `dd.rs:15` call `crate::eft::*`; `payne.rs:17` calls `crate::dd::Dd`; `eft.rs` has 0 `crate::` imports. Amend the lift list to the exact **5-file** closure: `fs-math/src/{det.rs, det/extended.rs, dd.rs, payne.rs, eft.rs}`.
2. **`fs-eproc` test deps (`B1:153, 315`).** Unit tests (`fs-eproc/src/lib.rs:515-534`) call `fs_obs::*` and `[dev-dependencies]` (`Cargo.toml:17-19`) adds `fs-obs` + `fs-surrogate`. Document stripping `verdict()` and `conformal-hardening` in the lift header's `Left out:`.
3. **Ambiguous locator (`B1:444`).** Pin `gas_liquid.rs:1-10` to `crates/fs-thermochem/src/stoichiometry/thermodynamics/gas_liquid.rs` (3 matching files exist).
4. **Live `GATE-FSIM-RECONV` drift (`B1:344, 629`).** Condition (i) now passes (`frankensim/Cargo.lock:117-120` has 1 id `0.7.0`); 1 of 3 met today, not 0 of 3.

---

## 4. KILL verdicts: resurrection check

| Hypothesis | Bead | B1 verdict | Check | Disposition |
|---|---|---|---|---|
| **H-B1-D** Runtime-late | `bb-27x` | KILL | Mining's record (`E042`, `E044`, `E045`) + owner mandate (`E002`) leave zero resurrection grounds; Cx-free kernels live in `H-B1-B`. | **UPHOLD** |
| **H-B1-E** Lift-only, nothing upstream | `bb-x90` | KILL (posture) | Rule 1 admits card data + oracle tests (`E153`); 5 packs shared across suite; refusing violates `E002`. Fix surviving lift closure in `H-B1-F`. | **UPHOLD** |
| **H-B1-I** Own GL | `bb-x5e` | KILL | Mining KILL-1 (`E033`), loss item 7, FA pack boundary (`E072`). `H-B1-J` decouples the gym without forking a GL. | **UPHOLD** |

Downgrades: **UPHOLD** `H-B1-A` (`bb-45e`) and `H-B1-C` (`bb-e5x`); **AMEND** `H-B1-G` (`bb-quq`) to fix `GATE-FSIM-GRAD`'s cost denominator and `GATE-FSIM-RECONV`'s 1/3 status (§3.2, §3.7).

---

## 5. Integration seams across B1–B7

| Seam (`MO-X-cross-exam.md:31-53`) | Conflict / alignment with B1 | Adjudication |
|---|---|---|
| **Trust entities vs FA 256 cap (B1↔B6)** | B1 `P4` 216-entity USD+CAD master-trust book vs B6 619 US entities in 4 regional USD books (≤ 192 used + ≥ 64 spares, 1 PC trust/cemetery) + 1 CAD book. | **B6 wins** (§3.3). Preserves FA's single-currency book rule (`consolidation.rs:3-5`), M&A spares, and per-cemetery corpus inviolability (`E077`, `E253`). |
| **Score vs books (B1↔B3↔B6)** | `B1:515` feeds `SimFold` to scoring vs `B3:29` cash/run-off score and `B6:672` `GATE-ACCT-INVAR-01`. | **B3 + B6 win** (§3.4). `SimFold` is observation + KAT parity only; 11 policy objects. |
| **Where the value is (B1↔B3↔B4)** | B1 physics `0.28–0.47%` rev (`0.37–0.63%` cost); B3 ops closed-loop `0.1–1.0%` rev (`$18k–$176k / $17.1M`, `B3:140`), ~55% terminal (`B3:44`); B4 dense coord `+$53k / $15.63M = 0.34%` (`B4:229, 331`), `−$73.5k/−$94.5k` stresses. | **Convergent.** Ops/physics is a **0.1–1.0% rev** compliance/resilience wedge; major company value is terminal/capital/preneed/pricing. Do not spend M1 main-crate budget on `fdcare-cards` or `WS-RETORT-SHELL`. |
| **National twin memory & ODbL (B1↔B2↔B5)** | B1 `P5` `287 MiB` + single Assetbase vs B2 `~16.2 GiB` + `INV-DC-LANE` (`B2:414, 421-428`) and B5 wedge + 5-lane firewall (`B5:27, 73`). | **B2 + B5 win** (§3.5). Split `AssetbaseCore` + `AssetbaseOdbl`; scope `≤ 512 MiB` to M0–M1 wedge + sparse skeleton; mmap/tiled store at M2. |
| **Crates, binaries & authority (B1↔B2↔B3↔B7)** | B1 omits `fdcare-authd` (`B7:276`), bundles `fdcare-sealer` inside `fdcare-gym` (`B3:348`), collides with `fdcare-atlas`/`fdcare-demand` (`B2:396-397`). | **Amend B1 §6.4/§6.8** (§3.6). Add `fdcare-authd`, separate `fdcare-sealer` crate, demote `fdcare-cards` to module until M2, exclude `xtask` from runtime cap. |
| **Prefix & names (B1↔all)** | B1/B2/B7 use `fdcare-`; B3/B4/B6 use `fdc-`; R3 used `fdeath-`. | **B1 wins.** Standardize on `fdcare-` across all passes. |
| **Human gates & reserved acts (B1 touchpoints)** | `INV-CX-7` matches `B7:223` (no legacy third-party macaroon caveats); `UA-FA-05` matches `B7:228`. | **Aligned** once `fdcare-authd` enters B1's architecture (full reserved-act audit belongs to X1/X5/X6). |
| **Wedge size (B1↔B5)** | B1 FS-1 (8–15 homes) vs B5 `Analog-TX-Cluster-01` (5 homes, ~1,005 cremations/yr). | At 5 homes, 2 retorts run ~42% even at 2.5 h — further weakening B1's `P3` retort-flip case in M0–M1. |

---

## 6. Disposition table

| ID | Target verdict | X2 disposition | Decisive evidence | What the plan should do |
|---|---|---|---|---|
| **H-B1-A** (`bb-45e`) | DOWNGRADE | **UPHOLD** | `X-B1-2` (defect across 0.6.0–0.7.0), `X-B1-3` (0.7.0 fixes), `fsqlite` HEAD & `frankensim` lock on 0.7.0 | Keep as pattern source; confine `0.6.2` to `fdcare-ingest` and `fdcare-mcp`. |
| **H-B1-B** (`bb-d7b`) | SURVIVE (amended) | **AMEND** | `=0.7.0` single-Cx + `GATE-AS-RUN-01` holds, **but** `BET-B1-2` fails B2's `16.2 GiB` twin (`B2:421-428`), single Assetbase taints T0 under ODbL (`E331`, `E354`), `§6.4` omits `fdcare-authd` (`B7:276`) & bundles `fdcare-sealer` (`B3:348`). | Keep `=0.7.0` + `INV-CX-1..7` + `GATE-AS-RUN-01`. Scope `≤ 512 MiB` to M0–M1 wedge + skeleton; split `AssetbaseCore`/`AssetbaseOdbl`; add `fdcare-authd`, separate `fdcare-sealer` crate, reconcile B2 crates. |
| **H-B1-C** (`bb-e5x`) | DOWNGRADE | **UPHOLD** | `fsci` has no binary/asupersync edge; IPC breaks episode budgets (`B1:203`). | Keep as airlock rule for runtime-bearing tools (`fa`, `focr`, `fw`, `fsfs`, `ftts`, `frankensim`). |
| **H-B1-D** (`bb-27x`) | KILL | **UPHOLD** | Mining `E042`/`E044`/`E045` + owner mandate `E002`. | Keep killed; `INV-CX-2` keeps kernels Cx-free. |
| **H-B1-E** (`bb-x90`) | KILL (posture) | **UPHOLD** | Rule 1 admits cards + oracles (`E153`); `E002`. | Keep killed as posture; fix surviving lift list in `H-B1-F`. |
| **H-B1-F** (`bb-pb3`) | SURVIVE (amended) | **AMEND** | Upstream cards + Data + twins survive, **but** `BET-B1-4` fails on code (`system_command.rs:91,1364-1497` has 0 coil/infiltration/Choi–Okos kinds; `surrogate_command.rs:48-61,293-376` has no scene driver); `WS-RETORT-SHELL` preheat is ±3.33 pp not 11–13 pp (2-shift/trade erase flip); `fs-math` lift omits `payne.rs` + `eft.rs`; `fs-eproc` tests use `fs_obs`; `gas_liquid.rs` ambiguous. | Kill no-code `frankensim system` `WS-COOLER`; implement downstream in `fdcare-cards` (or pinned `worker-fsim`); split `UA-FSIM-25` (`25a` namespace + `25b` scene driver); re-scope `WS-RETORT-SHELL` to preheat/hot-loading; add 2-shift + trade to `GATE-SURF-VOI`; fix 5-file `fs-math` lift, `fs-eproc` test strip, `gas_liquid.rs` path. |
| **H-B1-G** (`bb-quq`) | DOWNGRADE | **AMEND** | Graduation-only holds (`0.37–0.63%` cost; 0 L3 caps), **but** `B1:240,419` misquote revenue as cost and `frankensim/Cargo.lock:117-120` meets RECONV (i) (1/3). | Keep downgraded; fix `GATE-FSIM-GRAD` cost denominator and update `GATE-FSIM-RECONV` to 1/3 met. |
| **H-B1-H** (`bb-8s9`) | SURVIVE (amended) | **AMEND** | FA Real/Shadow book of record holds, **but** `P4` 216-entity master-trust mixes USD+CAD (`consolidation.rs:3-5`), contradicts `B1:604`, omits spares/pre-con, and breaches per-cemetery care inviolability (`E253`, `E077`, `B6:627`). | Keep FA Real/Shadow + `INT-FA-DC-001` + `KILL-B1-FA`. Kill master-trust topology; adopt B6's 4 regional US USD books (619 entities) + 1 CAD book. |
| **H-B1-I** (`bb-x5e`) | KILL | **UPHOLD** | Mining KILL-1 (`E033`), FA scope (`E072`), R4 §4.4. | Keep killed; never build a GL. |
| **H-B1-J** (`bb-jgp`) | SURVIVE (amended) | **AMEND** | Compiled projection + `SimFold` separation holds, **but** `B1:515` wires `SimFold` to scoring (contradicting `B3:29` and `B6:672` `GATE-ACCT-INVAR-01`) and `B1:512` has 10 policy objects vs B6's 11. | Restrict `SimFold` strictly to agent `StepView` observation + KAT parity (zero edge to `S`); bump `AcctPolicy` to **11** policy objects. |
| **Design `§6.8` Naming** | `fdcare-` prefix | **UPHOLD** | `fdc` collides (`R5 §3.4`); `fdeath-` poor UX; B2/B7 adopted `fdcare-`. | Standardize on `fdcare-`; add `fdcare-authd` to binary list; reserve at M0 (`OPEN-NAMES`). |

---

## 7. Decisive premises for the adjudicator (≤ 8 cheap checks)

1. **`frankensim system` coil/infiltration absence:** `rg -i 'cooling_coil|walkin|gosney|infiltration|choi' frankensim/crates/fs-cli/src/system_command*` → expects **0 hits** (`BET-B1-4` fails).
2. **`surrogate compile` scenario lock:** Read `frankensim/crates/fs-cli/src/surrogate_command.rs:48-61, 293-376` → only `"walkin_stage1_btu_wall"` and `"polynomial_doe"` exist (`UA-FSIM-25` alone fails).
3. **`fs-math` lift compile closure:** `rg 'crate::(payne|eft)' frankensim/crates/fs-math/src/{det.rs,det/extended.rs,dd.rs}` → proves `payne.rs` and `eft.rs` are mandatory.
4. **`WS-RETORT-SHELL` vs `P3`:** Verify `±20 min/day × 750 / 7,500 h = ±3.33 pp` vs `11–13 pp`, and `2,275 × (0.9×2.5 + 0.1×3.0) / 12,000 × 1.2 = 58.0%` peak on 2 shifts (16 h).
5. **FA currency rule & perpetual-care inviolability:** Read `franken_accounting/crates/fa/src/consolidation.rs:3-5, 18-20` and `MOR_CASE.md:482` (E253) vs `B6:180-181, 623-632` → B6's 4 USD + 1 CAD books beat B1's 216-entity book.
6. **`SimFold` vs `GATE-ACCT-INVAR-01`:** Compare `B1:515` (*"statements for scoring"*) with `B3:29` and `B6:672, 780` (*"GAAP is observed, never scored"*).
7. **Twin memory & ODbL split:** Compare `B1:325, 556` (`287 MiB`, one Assetbase) with `B2:414, 421-428` (`~16.2 GiB`, `INV-DC-LANE`).
8. **Security-boundary binary split:** Compare `B1:385, 540` with `B7:276` (`fdcare-authd`) and `B3:348, 379` (`fdcare-sealer` own closure/OS user).
