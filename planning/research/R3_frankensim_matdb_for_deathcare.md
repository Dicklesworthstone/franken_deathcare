# R3 — FrankenSim and its materials database, surveyed for FrankenDeathcare

**Subject:** `/Users/jemanuel/projects/frankensim` at **HEAD `1db0c11699`** (`1db0c116997d5a8fcbd06483c1ecb48b9de44578`, 2026-11-28 11:46 −0500, "kitchen-web: the walk-in week, third look…").
**Survey date:** 2026-11-28. **Method:** read-only `git`, `grep`/`rg`, `sed`, `awk`, and three stdlib-only Python scripts that only read files (census of the TSV corpus, rough family classifier, Cargo dependency closure). No `cargo`, `rch`, `tmux`/`ntm` command was run; nothing outside this file was written.
**Citation convention.** Every **FACT** cites `path:line` and is **@ `1db0c116`** unless another commit is named. Paths are relative to `~/projects/frankensim` unless absolute.
**Labels.** **FACT** = observed in code/data/git at the cited place. **INFERENCE** = my reading of facts. **HYPOTHESIS** = domain knowledge or a proposal not verified here (all deathcare engineering numbers below are HYPOTHESIS until transcribed with a page citation; marked **[U]**). **OPEN** = a question this survey cannot settle.
**Accelerators used and re-verified:** forestry R3 (`~/projects/franken_forestry/planning/research/R3_frankensim_and_materials_database.md`, @`fa79f7eb05`), refining R1, pipelines R1, forestry plan §32, mining plan §13.9–13.10 and §27.1. FrankenSim moved 11 commits since their snapshot (`git rev-list --count fa79f7eb05..HEAD` = 11); **none touched `data/matdb`, `fs-matdb`, `fs-matdb-store` or `xtask/src/matdb_pack.rs`** (FACT, `git diff --stat fa79f7eb05 HEAD -- …` empty; last matdb commit `0c0b7c3244`, 2026-11-26), so sibling corpus counts are current.

---

## 0. Executive summary (≤20 lines)

1. **FrankenSim is healthy as a research engine, unfit as a Cargo dependency.** nightly-2026-07-06, 195 crate dirs (174 workspace `fs-*` members), `asupersync = { path = "../asupersync" }` (sibling now **0.7.0**; committed lock records the path package as 0.6.2; the *dirty* working lock has path 0.7.0 **and** registry 0.6.2 pulled by `fsqlite`). 27 capabilities: 17 L2, 10 L1, **0 at L3+**. Last suite receipt `not-green` (2026-08-01). Sibling ruling stands: lift / data-consume / out-of-process worker, no Cargo edge.
2. **Zero deathcare content exists** (no hit for cremat*, mortuar*, embalm*, funeral, cemetery, casket, aquamation, mausoleum). **But the commercial-kitchen twin is ~60% of a funeral-home physics twin already:** walk-in cooler coil cards, PR-EOS R-404A/R-448A refrigeration cycle Components, Gosney–Olama door infiltration, Choi–Okos composition thermophysics with freezing, Rosso cardinal microbial kinetics, a lethality/danger-zone time-integral probe, GRI-Mech 3.0 burner with WSGG radiation, hood/MUA plume capture, two-zone compartments, a pressure-cooker vessel, and a non-waivable `PreOperationalDesignScreen/NoRegulatoryCertification` authority tag.
3. **matdb is architecturally excellent and nearly empty for deathcare.** 991 manifests (873 seed-v1, 118 kitchen-v1), manifest grammar v1…v9, **pack schema 8 frozen** (`schema-policy.json:433-439`), ≈6,357 scalar+curve claims over 2,023 raw property names, **97.2% of uncertainty rows `unstated`** (→ `NoClaim`), compiler **refuses any manifest whose redistribution ≠ `permitted`**, no pack-id namespaces, sealed corpora via `seal_corpus`.
4. **Already useful:** 13 casket-wood species (FPL GTR-282), particleboard/MDF/OSB/plywood, A36/1018 steel, stainless 304/316, C11000 copper, three bronzes, Ti-6Al-4V (thermal), cobalt, 1 granite, 7 concretes incl. Quikrete-5000, brick/mortar/cal-sil, Superwool/ProRox/alumina, HDPE/PP/PVC/FRP, air/N₂/O₂/CO₂/CO/H₂O/SO₂/CH₄, NaOH(s), OH⁻(aq), human vocal-fold/lip/soft-tissue-density packs, 68 food proximate cards (meat ≈ tissue analogue), 5 refrigerants.
5. **Absent:** refractory brick/castables, marble/limestone, memorial bronze C83600, corrugated board, human tissue k/cp/combustion, body composition, Hg/HCl/NO cards, formaldehyde/glutaraldehyde/methanol/phenol liquids, KOH, hydroxyapatite, CoCr implant alloy, Li metal, **any soil**.
6. **Carrier strength by deathcare problem:** cooler & body cooling **strong**; vault/casket buoyancy **strong** (`fs-mbd-material::hydrostatic`); retort refractory heat-up/cool-down **strong**, retort combustion of remains **weak** (reduced first-order pyrolysis only), afterburner NOx/CO **partial** (0-D isobaric GRI reactor = Lagrangian plug-flow), Hg/PM/PCDD-F **absent**; prep-room formaldehyde **partial** (zone model exists, no CH₂O stream basis); aquamation & NOR **pattern** (pressure vessel; porous bed + Rosso card); GPR **screen only** (monochromatic layered plane wave); structures **pattern** (`fs-frame` Mander/Kanai–Tajimi fragility); stack dispersion **absent**; fleet **absent** (only an equivalent-circuit battery in `fs-phs`).
7. **Posture:** inherit sibling rulings — no Cargo dep before GATE-FSIM-RECONV; Lift `fs-evidence`/`fs-rand`/`fs-blake3`/`fs-math det`/`fs-sparse`, analogue `fs-eproc`/`fs-voi`/`fs-robust`/`fs-tropical`; data-consume seed-v1 + kitchen-v1 by pin + BLAKE3; downstream `fdeath-` corpus format-identical TSV; batch worker emits reduced surfaces ≤ Estimated; the gym never calls the worker.
8. **Expansion program:** 17 candidate packs (DC-P1…P17) and **24 upstream asks UA-FSIM-01…24** (12 card-data + oracle on existing leaf laws, 6 schema/tooling, 3 adapters, 3 deferred laws). Biological, recipe, emission-factor, regulatory and economic cards stay downstream.
9. **Honest gaps** (§6): condensed-phase combustion of remains, soot/PM, PCDD/F, Hg speciation, plume dispersion & odour, Richards/groundwater transport, consolidation/settlement, Mohr–Coulomb, GPR time domain, photogrammetry, vehicle dynamics, stone/bronze weathering kinetics. Fallbacks: correlation cards ≤ Estimated, reference classes, external oracles (AERSCREEN, MODFLOW, Cantera, FDS/CFAST, gprMax) out-of-process.

---

## 1. Sources read

| Source | What was used |
|---|---|
| `README.md`, `capability-maturity.json`, `suite-receipt.json`, `spine-e2e-summary.json`, `schema-policy.json`, `enumeration-ratchet.json`, `kitchen-claims.json`, `rust-toolchain.toml`, `Cargo.toml`, `Cargo.lock` (HEAD and working tree), `AGENTS.md:225-340` | status, health, doctrine |
| `COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:3,62-84,582,994-1068`; `COMPREHENSIVE_PLAN_FOR_COMMERCIAL_KITCHEN_DIGITAL_TWINS.md:9-20,527-576,740-750`; `COMPREHENSIVE_BRIDGE_PLAN_FOR_FRANKENSIM.md:1-12`; `docs/MATERIAL_PROPERTY_TAXONOMY.md`; `docs/FRANKENTEXTILES_INTEGRATION.md:18` | doctrine, the facility-twin analogue |
| `crates/fs-matdb/src/{lib,cards,pack,material_pack,model_pack,interface_pack,species_pack,query}.rs`, `crates/fs-matdb-store/src/lib.rs`, `crates/fs-mbd-material/src/*`, `xtask/src/matdb_pack.rs`, `xtask/src/matdb_pack/catalog.rs` | matdb in depth |
| `data/matdb/{seed-v1,kitchen-v1,textile-examples}` (all 991 manifests and their sources, by script) | counts, families, examples |
| ~45 crate headers/contracts (thermochem, gas, conduction, thermal, convection, airflow, multiphase, porous, atmo, em, asbuilt, rep-voxel, solid, frame, material, mbd-material, tribo, phs, nuclear, scenario, ports, system, evidence, eproc, voi, robust, uq, rand, plan, opt, ledger, casebook, govern, vvreg, schedule-e2e, tropical, cli) | crate map |
| Sibling digests and plans listed in the header; `~/projects/franken_mining/{franken-stack.lock,registries/lifts.toml}` | consumption precedents |
| `~/projects/franken_deathcare/{deep-research-results-chatgpt.md,deep_research_prompt.md}` | domain framing (see OPEN-DC-0) |

---

## 2. FrankenSim status

### 2.1 Repository and workspace facts

| Item | Value | Label / anchor |
|---|---|---|
| HEAD | `1db0c11699`, 2026-11-28; 20,967 commits; 32 commits since 2026-11-27 00:00 | FACT `git log` |
| Working tree | **dirty**: 162 modified/untracked paths incl. `Cargo.lock`, `.beads/issues.jsonl`, several `apps/*` and `crates/*/Cargo.toml` | FACT `git status --short` |
| Toolchain | `channel = "nightly-2026-07-06"` (rustc 1.99.0-nightly 3659db0d3), pinned deliberately (bead go7a) | FACT `rust-toolchain.toml:6-15` |
| Edition / resolver | 2024 / 3 | FACT `Cargo.toml:189`, `:2` |
| Crates | 195 tracked `fs-*` dirs, 195/195 with `CONTRACT.md`; 174 native workspace members + 21 standalone wasm/train workspaces; layer inventory UTIL 15, L0 7, L1 14, L2 22, L3 52, L4 34, L5 4, L6 46, TOOL 1 | FACT `README.md:40-45`; `find crates -name Cargo.toml` = 195; `Cargo.toml` members = 175 entries |
| asupersync | `asupersync = { path = "../asupersync" }`; sibling checkout `../asupersync` HEAD `22b64e628` (2026-11-27), `version = "0.7.0"` | FACT `Cargo.toml:201`; `~/projects/asupersync/Cargo.toml` |
| asupersync in lock | **HEAD lock:** one `asupersync` package, path, `0.6.2`. **Working-tree lock:** path `asupersync 0.7.0` *plus* registry `asupersync 0.6.2` (checksum `e5b2e20b…`) depended on by `fsqlite`, `fsqlite-core`, `-mvcc`, `-pager`, `-types`, `-vdbe`, `-vfs`, `-wal` | FACT `git show HEAD:Cargo.lock`; `Cargo.lock:115-119,167-170,3504-3808` |
| Out-of-repo path deps | 47 crate manifests reach `../../../` (asupersync 38, frankenscipy 12, frankensqlite 6, franken_networkx 6, franken_numpy 2, frankentorch 2) | FACT `grep` over `crates/*/Cargo.toml` |
| Capability maturity | 27 capabilities: **17 L2, 10 L1, 0 L3–L5**; `thermal.conduction-solve` demoted L3→L2 on 2026-11-24 (stale receipt) | FACT `capability-maturity.json` (`promotion_events`); `README.md:128-130` |
| matdb in maturity registry | only indirectly: `cli.cooling-cht` and `cli.electrothermal` list `fs-matdb` among crates (L2) | FACT `capability-maturity.json:519-572` |
| Full-suite receipt | `not-green`, 7,621 passed / 95 failed / 38 ignored, executed 2026-08-01 at dirty `88b1888336` | FACT `suite-receipt.json` |
| Spine e2e receipt | 2026-09-25 at `b98d4c1ff`, now flagged stale | FACT `spine-e2e-summary.json`; promotion event 2026-11-24 |
| Tests | 6,461 crate integration-test files (count ≠ green) | FACT `README.md:71` |
| Plan status | every comprehensive plan carries "superseded by convergence epic `frankensim-rc-1109-root-3gc12`" banner | FACT `COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:3`; `COMPREHENSIVE_BRIDGE_PLAN_FOR_FRANKENSIM.md:3` |
| Current activity | the last 11 commits are almost all kitchen-web "walk-in week" (case scheduling through a walk-in cooler) and fs-thermochem PR-stability fixes | FACT `git log fa79f7eb05..HEAD` |

**INFERENCE (dependency hazard).** The live checkout links two asupersync packages (0.7.0 path + 0.6.2 registry via fsqlite). Mining's E011 finding ("two asupersync packages, two `Budget` types, two runtimes") recurs one minor version higher. FrankenDeathcare will be "asupersync-based"; whatever asupersync version its suite pins, a Cargo edge to FrankenSim would import a third combination. **OPEN-DC-1:** which asupersync version franken_deathcare pins.

### 2.2 Doctrine a downstream consumer must honour

| Doctrine | Content | Anchor (FACT) | Deathcare consequence (INFERENCE) |
|---|---|---|---|
| Five Explicits | units, seeds, budgets, versions, capabilities are never implicit | `COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:82,582` | every gym episode/surface carries them |
| Three colours | `Color::{Verified{lo,hi}, Validated{regime,dataset}, Estimated{estimator,dispersion}}` | `crates/fs-evidence/src/color.rs:209-235` | no retort/cooler output is ever Validated without an external dataset in a stated regime |
| Composition never promotes | G0 battery "composition cannot outrank its weakest operand" | `capability-maturity.json` `evidence.colour-algebra` notes | one unstated card makes the whole KPI `NoClaim` |
| Numerical kinds | `NumericalKind::{Exact, Enclosure, Estimate, NoClaim}` | `crates/fs-evidence/src/lib.rs:183-194` | `Unstated` matdb uncertainty → `NoClaim` (`crates/fs-matdb/src/query.rs:1478-1490`) |
| Refusals carry fixes | `Violation{code, what, fix}` | `crates/fs-scenario/src/scenario.rs:279-286` | model on this for `FDEATH-REF-*` |
| Out-of-domain = refusal | `MatDbError::NoClaimInDomain`; no implicit extrapolation | `crates/fs-matdb/src/query.rs:1723-1729,1869`; `lib.rs:1003-1012` | a 1,100 °C retort query on a card valid to 1,000 °C refuses; refusals are first-class episode events |
| Authority tag | `PreOperationalDesignScreen` / `NoRegulatoryCertification` on burner, porous, lethality outputs | `crates/fs-gas/src/burner.rs:56-61`; `crates/fs-porous/src/lib.rs:26-28`; `crates/fs-conduction/src/component/lethality_probe.rs:15-18`; `kitchen-claims.json` doctrine | the deathcare analogue: **no EPA/state air-permit, OSHA, NFPA, FTC or cemetery-authority certification** may be implied |
| Claims registry | rows `(subsystem, numerical_image, qoi)`, gate `ungated|green|refused`, never deleted; RULE 1.1 budget ≤16 GiB, ≤8 cores, ≤3,600 s | `kitchen-claims.json` doctrine | copy as `deathcare-claims.json` downstream |
| Determinism ceilings | compose by weakest crate: one-host < same-isa < cross-isa | `kitchen-claims.json` doctrine; kitchen plan `:740-750` item 4 | gym replays must declare the ceiling |
| V&V registry | a family name is not a benchmark; `Registry::cite` fails closed with `CitationRefusal` | `crates/fs-vvreg/src/lib.rs:1-12` | any "validated against crematory test X" needs a pinned registry row |
| Capability maturity | a level needs recorded evidence; L3+ needs a current retained lane receipt | `capability-maturity.json` note; `README.md:118-130` | quote maturity, never crate count |
| Operating Rule 1 | compose, do not enumerate: Component / interface law / description+oracle; no new pairing modules or `*_with_*` entry points; ratchet counts may not rise | `AGENTS.md:238-266`; `enumeration-ratchet.json` (fs-material errors 303, traits 62…) | deathcare physics must be asked for as Components, cards or oracle tests |
| Until Component v1 | accepted menu: compile repairs, Components for existing owners, adapters, kernel slices, **card data**, **oracle tests for existing leaf laws** | `AGENTS.md:262-266`; `crates/fs-ports/CONTRACT.md:99-102` (Component contract **v0**) | shapes the UA-FSIM list (§5.5) |
| Operating Rule 2 | behaviour computed, never put in; fitted values named as fitted | `AGENTS.md:267-282` | cycle times, fuel per case, decomposition rates are *fitted cards*, never constants in code |
| Operating Rule 3 | never-compiled source does not land; patches go to the coordinator as `git format-patch` marked UNCOMPILED; a data file a test reads is covered | `AGENTS.md:283-297` | deathcare packs must ship with a compiling `xtask/tests/*` oracle, or as UNCOMPILED patches |
| Taxonomy doctrine | "Properties are functions, not constants"; "Populate on demand … Absent data is absent (query refusal)" | `docs/MATERIAL_PROPERTY_TAXONOMY.md:10-24,187-195` | |
| One material database | "No second material database … is introduced" (textiles) | `docs/FRANKENTEXTILES_INTEGRATION.md:18` | downstream corpus must be format-identical, not a new format |

### 2.3 Downstream consumption rules the siblings settled

| Ruling | Who | Anchor | Adopt for deathcare? |
|---|---|---|---|
| **Lift-only until re-convergence**; no Cargo dep; `franken-stack.lock` row `posture = "lift"`, pin, `confined_to`, `GATE-FSIM-DRIFT`, fallback KILL-3 | mining | `~/projects/franken_mining/franken-stack.lock:22-29`; plan §27.1 (`COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md:6187-6245`) | **Yes** (asupersync/toolchain mismatch persists, §2.1) |
| Lift mechanics: `//! Provenance: frankensim <path> @ <commit>; licence …; Changes; Left out`, `registries/lifts.toml` (14 lifts + 5 analogues), `xtask check-lifts`, golden-hash guard tests | mining | `~/projects/franken_mining/registries/lifts.toml` (counted 14/5) | **Yes**; licence `LicenseRef-MIT-OpenAI-Anthropic-Rider` (RISK) |
| R-1 no authority type mentions an fs type; R-2 kernels take `FnMut()->bool` cancellation; R-3 one optional `*-simbridge` only after RECONV | mining | plan §13.9 rules (`:1946-1956`) | **Yes** → `fdeath-simbridge` (post-RECONV only) |
| Per-crate postures Lift / Bridge / Pattern / Oracle / Don't | mining | plan §13.9 table (`:1912-1944`) | **Yes** (§4) |
| `fs-qty`: **Don't** (nightly `generic_const_exprs`); build a stable units crate | mining | plan §13.9 | **Yes** |
| Mining's "format-compatible" export is JSON+SHA-256 labelled `frankensim.matdb-manifest.v1` — **not** compatible | refining/pipelines | pipelines R1 §E.4 | **Avoid**; emit genuine TSV |
| Upstream only **physical-property card data + oracle tests**, via the landing lane, as UNCOMPILED patches; downstream never pushes (INV-UA-1) | forestry ADR-FSIM-01 | forestry plan §32.3, §32.7 (`COMPREHENSIVE_PLAN_FOR_FRANKEN_FORESTRY.md:7517-7603`) | **Yes** |
| Biological, economic, recipe cards **downstream**, format-identical (`material-tsv-v1`, `constitutive-v1`) | forestry ADR-FSIM-03, §32.5 | same | **Yes** → body composition distributions, decomposition, cycle recipes stay `fdeath-` |
| Soil van Genuchten and fuels downstream until an upstream law consumes them | forestry ADR-FSIM-04 | same | **Yes**, with one exception argued in §5.3 (soil EM packs have a consumer) |
| Data-consume seed bundles **at a pinned commit** via `git show <rev>:<path>`, BLAKE3 cache, offline gate | forestry ADR-FSIM-02, §32.5 | same | **Yes** (also kitchen-v1) |
| Worker studies → reduced surfaces, each ≤ Estimated; gym calls surfaces, never the worker (INV-WORKER-1) | forestry ADR-FSIM-05, §32.8 | same | **Yes** |
| No direct consumption M0–M3; graduation only via GATE-FSIM-01 | forestry ADR-FSIM-06 | same | **Yes** |
| Author genuine TSV in own tree, **reserved pack-id prefix**, compile with pinned `xtask matdb-pack` in a separate clone with `CARGO_TARGET_DIR` outside FrankenSim | refining R1 §2.12 | — | **Yes**, prefix `fdeath-` |
| Two-plane out-of-process (scene_request JSON → hash-pinned `frankensim system|surrogate|assimilate` → fs-checker-verified package → quantized surrogate pack) | kitchen/FLDT | `COMPREHENSIVE_PLAN_FOR_COMMERCIAL_KITCHEN_DIGITAL_TWINS.md:527-576`; verbs `crates/fs-cli/src/lib.rs:489-506` | **Yes** — it is the closest precedent for an operational facility twin |

---

## 3. The materials database in depth

### 3.1 Components, layers and dependency reach

| Component | Layer | Size | Default dependency closure (FACT, script; optional deps excluded) | Role |
|---|---|---|---|---|
| `fs-matdb` | L1 | 13,740 LOC in `src/*.rs` (+ `query/`, `surface/`) | 6 crates; **no asupersync, no fsqlite** | immutable typed claims, cards, pack codecs, query + receipts (`crates/fs-matdb/src/lib.rs:1-24`) |
| `xtask matdb-pack` | TOOL | `xtask/src/matdb_pack.rs` 8,951 lines; compiler semantics v13 (`:107`) | xtask | the **only** TSV→pack compiler (`:1-44`) |
| `fs-matdb-store` | L6 | `src/lib.rs` 76 KB | 41 crates incl. `fs-exec`, **asupersync**, **fsqlite** (path `../../../frankensqlite`, `Cargo.toml:17`) | FrankenSQLite index, `seal_corpus`, discover/evaluate (`src/lib.rs:1-31`) |
| `fs-material` | L3 | 633,720 LOC | 41 crates incl. asupersync | constitutive graph; consumes claims/cards (wood moisture law `src/wood_moisture.rs:1-10,142,281`) |
| `fs-mbd-material` | L3 | 26,890 LOC | 45 incl. asupersync | material+geometry → mass/inertia, **hydrostatics** (`src/hydrostatic.rs:1-15,172,255`) |
| `fs-thermochem` | L1 | 114,146 LOC | 7; no asupersync | Choi–Okos proximate, NASA-9, GRI-Mech 3.0, PR-EOS, IF97, aqueous equilibrium |
| `data/matdb/` | data | `seed-v1/` 873 manifests + 49 `.md` guides; `kitchen-v1/` 118; `textile-examples/` 0 | — | TSV sources only; packs are build outputs (`data/matdb/seed-v1/README.md:1-5`) |

### 3.2 Identity and keying

- **Material state** (FACT `crates/fs-matdb/src/cards.rs:428`): `MaterialStateId{chemistry, phase, process, revision}`; bound only at compile time by `--material-state C P PR REV`, turning `FSMATPK` into `FSMCDPK` (refining R1 §2.2, re-verified `material_pack.rs:27-33`).
- **Property key** (FACT `lib.rs:581-593`): `PropertyKey{name, QuantitySpec, …}`; names are raw manifest tokens (`density`, `thermal_conductivity`, …).
- **Content identity:** `ClaimId`, `ObservationId` are BLAKE3 hashes (`lib.rs:766-770`); corpus digest domain `org.frankensim.fs-matdb-store.corpus.v2` (`fs-matdb-store/src/lib.rs:49`).
- **No namespaces.** Pack ids are one flat unique set; a second ingest of the same id fails `StoreError::DuplicatePack` (`fs-matdb-store/src/lib.rs:513,1045,1076`). INFERENCE: franken_deathcare must reserve `fdeath-` and never mint a bare `concrete-…` id.

### 3.3 Claim schema, uncertainty and temperature dependence

| Element | FACT (anchor) | Notes |
|---|---|---|
| `Provenance{source, license, artifact}`; empty source → `MissingSource`, empty licence → `MissingLicense` | `lib.rs:739-761` | licence is load-bearing |
| `ObservationDataset{specimen, method, artifact, caveats, provenance}`; "a claim without observations is citation-only and can never be more than Estimated-class" | `lib.rs:772-794` | crematory test reports would enter as observations |
| `PropertyValue::{Scalar, Curve, Surface2D}` | `lib.rs:820-860` | curves over one declared axis; Surface2D over two (manifest v9) |
| `UncertaintyModel::{Unstated, HalfWidth{half_width,confidence}, RelativeHalfWidth{fraction,confidence}}` | `lib.rs:940-963` | **no population-variability model**, no distribution family |
| `InterpolationPolicy::{LinearInside, ConstantWithinValidity, TabulatedOnly}` | `lib.rs:1006-1018` | extrapolation never implicit |
| `PropertyClaim{key, value, validity: ValidityDomain, uncertainty, interpolation, observations, provenance}`; conflicting claims coexist | `lib.rs:1019-1045` | fusion is a query-time policy |
| `honest_certificates`: `Unstated` → `NumericalCertificate::no_claim()`; half-widths → `Estimate` | `query.rs:1478-1500` | a matdb value never becomes Verified |
| Receipts `FSMATUR` v2, `FSMATU3` typed-axis v3, `FSMATU4` surface v4 | `query.rs:48-67` | replayable "which claim answered" |
| Model cards: `MATDB_SCHEMA_VERSION = 1`; `ConstitutiveModelCard{law, law_version, parameters: BTreeMap<String, LawParameter{value,dims}>, …}` — **no per-parameter uncertainty** | `cards.rs:40`; refining R1 §2.4 | kitchen laws (Choi–Okos, Rosso, walk-in coil) travel as model cards |

**Temperature dependence, four carriers (FACT):** (1) `Curve` over an `absolute-temperature` axis, e.g. Superwool `thermal_conductivity` over `temperature` in °C with `linear` interpolation (`data/matdb/seed-v1/morgan-superwool-plus-128-2025/properties.tsv:25`); (2) `Surface2D` (manifest v9, `xtask/src/matdb_pack.rs:33-35`); (3) NASA-9 polynomials (`nasa9-v1`, 8 sources); (4) constitutive cards with T/P validity boxes (e.g. pork-belly proximate card `T 233.15–423.15 K`, `data/matdb/kitchen-v1/foods/pork-belly-raw/constitutive.tsv`).

**A convention worth copying for refractories (FACT).** The Superwool pack stores the ASTM C201 *mean-test-temperature* table as `tabulated` (`properties.tsv:14`) **and separately** a `thermal_conductivity`-over-`temperature` local model flagged by selector axes `engineering_reference_model` and `mean_test_temperature_as_local_model` (`manifest.tsv:17,22-24`; `properties.tsv:25`). INFERENCE: refractory vendor k-values (always mean-temperature) must be stored the same way, or a layered-wall solve silently treats a mean value as local.

**Population variability precedent (FACT).** FSRI packs store standard deviations as *separate claims* (`conductivity_sd` 46, `capacity_sd` 43, `specific_heat_sd` 41 occurrences; census). INFERENCE: body-composition and wall-thickness variability can follow this until a schema change (UA-FSIM-19).

### 3.4 Source grammar, manifests, packs and versions

| Item | FACT | Anchor |
|---|---|---|
| Manifest headers | `frankensim.matdb-manifest.v1` … `v9` (v2 mapped names, v3 typed axes, v4 hardness, v5 samples, v6 tensor, v7 strain, v8 stress, v9 surface) | `xtask/src/matdb_pack.rs:108-116` |
| Manifest fields | `pack_id`, `redistribution`, `citation`, `license`, `source <id> <path> <profile>`, v2+ `property`/`axis` maps | `matdb_pack.rs:17-28`; example `morgan-superwool-plus-128-2025/manifest.tsv:1-27` |
| **Redistribution gate** | `redistribution` field must equal `permitted` or compile fails `redistribution_refused` | `matdb_pack.rs:1221-1229` |
| Source profiles | `material-tsv-v1` (814 sources), `constitutive-v1` (116), `interface-tsv-v1` (35), `species-v1` (12), `nasa9-v1` (8), `contact-tsv-v1` (6), `kinetics-v1` (**0**) | `matdb_pack.rs:123-127`; census |
| Source rows (`material-tsv-v1`) | `observation`, `scalar`, `curve`, `sample`, `uncertainty`, `validity`, `frame`, `joint`; every number has its own unit field | `matdb_pack.rs:17-24` |
| `kinetics-v1` | exactly **one** first-order reaction `k = A exp(−T_a/T)` per pack | `matdb_pack.rs:36-39` |
| `species-v1` | one gas/ideal-gas association only | `matdb_pack.rs:40-44` |
| Pack families | `FSMATPK` claims (`pack.rs:38`), `FSMCDPK` material card (`material_pack.rs:33`), `FSINTPK` interface (`interface_pack.rs:22`), `FSMODPK` model (`model_pack.rs:26`), `FSSPCPK` species (`species_pack.rs:25`) | — |
| **Pack schema version** | `matdb.pack` current_version **8** (`MATDB_SURFACE_PACK_SCHEMA_VERSION`), lockstep v1…v7; major bump needs new integer + predecessor migration or named refusal | `schema-policy.json:433-475`; `crates/fs-matdb/src/pack.rs:20-34,746` |
| Absolute paths | accepted (`if path.is_absolute()`) → downstream trees can be compiled | `matdb_pack.rs:1029` |
| Catalog | `matdb-catalog` hard-wired to `data/matdb/seed-v1` | `xtask/src/matdb_pack/catalog.rs:365` |

**Manifest version census (FACT, all 991):** v1 346, v3 637, v5 3, v6 1, v9 4.

### 3.5 Store and sealing

FACT `crates/fs-matdb-store/src/lib.rs`: `open` (`:965`), `ingest_bundle` (`:1033`), `seal_corpus` (`:1198`) records a domain-separated BLAKE3 digest over every pack hash in canonical order; `require_sealed` (`:1215`) and every discovery/evaluation entry recompute it and refuse with `StoreError::CorpusChanged` (`:494`) — "a store that drifted from its sealed corpus answers nothing" (`:19-24`). Evaluation decodes the stored pack bytes and delegates to the same `ClaimSet::query` (`:7-17`), so the SQL index can only misdirect discovery, never poison an answer. `PackKind` has 5 variants (`:56`).
INFERENCE: sealing is exactly the episode-reproducibility primitive a gym needs ("episode used corpus digest X"), but the store lives at L6 with asupersync + fsqlite, so FrankenDeathcare should reproduce the *pattern* (sealed digest over its cached pin) rather than link the store.

### 3.6 Counts (FACT, census script over all 991 manifests)

| Measure | seed-v1 | kitchen-v1 |
|---|---|---|
| Manifests | 873 | 118 |
| `scalar` rows | 5,611 | — |
| `curve` rows | 746 | — |
| `observation` rows | 2,735 | — |
| `sample` / `surface2d` rows | 37 / 3 | — |
| `uncertainty` rows | 6,397 (**unstated 6,218 = 97.2%**, absolute 172, relative 5, bounded 2) | — |
| `validity` rows | 30,856 | 392 |
| model / parameter rows | (constitutive in 116 sources) | 208 / 2,466 |
| Distinct raw property names (scalar/curve) | 2,023; top: density 340, thermal_conductivity 263, specific_heat_capacity 211, hf 123, mass 109, gf 109, s0 104, tensile_strength 91 | — |
| Guides | 44 `MINING_*`, 2 `MINERAL_*`, 1 `CFAST`, 1 `VIOLIN`, README (no `FORESTRY_*` landed yet) | — |
| `xtask/tests` | 132 files, 62 mining/mineral | — |

**Licences (FACT, top):** Attributed-Numerical-Facts-Only 461; US-Government public use 112; Published-Scientific-Facts 103; CC0-USDA 76; NIST public information 55; CC-BY-4.0 variants ≈92; NASA NTRS 27+; FrankenSim-Original-Work 7; CC BY-NC-ND 2; Public-Domain-USDA-FSIS 2. All 991 `redistribution permitted` (required by the compiler).

### 3.7 Families (rough heuristic by pack id; FACT for counts, classifier is INFERENCE)

| Corpus | Family | Packs | Examples |
|---|---|---|---|
| seed-v1 | other / mixed | 183 | bond tests, AAC, adhesives |
| seed-v1 | wood & wood products | 147 | FPL GTR-282 species, FSRI panels, tonewood damping |
| seed-v1 | mineral/inorganic thermochem solids+gases (JANAF/NBS/USGS) | 92 | calcite, CaO, Ca(OH)₂, NaOH(s), SO₂(g) |
| seed-v1 | aqueous ions | 61 | OH⁻, Ca²⁺, Na⁺, carbonate |
| seed-v1 | polymers/composites/elastomers | 58 | HDPE, LDPE, PVC, PP, nylon, PET, EPDM, NBR, CFRP/GFRP |
| seed-v1 | other metals & solders | 46 | Pb, Sn, Zn, Ag, Au, solders |
| seed-v1 | interface/contact | 40 | tribology pairs |
| seed-v1 | aluminium | 36 | 2024/6061/7075 |
| seed-v1 | copper alloys | 32 | C11000, brasses, bronzes C93200/C95400/C65500 |
| seed-v1 | ceramics/glass/minerals | 32 | alumina AD96/AD995, granite, quartz, glasses |
| seed-v1 | gases/vapors (transport, NASA-9) | 31 | air, N₂, O₂, Ar, CO₂, H₂O(g) |
| seed-v1 | Ni/Co/Ti/refractory metals | 24 | Ti-6Al-4V, Ni 200/201, Inconel, cobalt |
| seed-v1 | insulation/foams | 23 | Superwool Plus 96/128/160, ProRox SL960, Pyrogel, cellulose |
| seed-v1 | concrete/masonry/gypsum/cement | 20 | Quikrete 5000, Moreno 2019 mixes, NISTIR 6475, CFAST brick/concrete/mortar |
| seed-v1 | carbon/alloy steel & iron | 20 | A36, 1018, 4130, A572, A500, A992 |
| seed-v1 | stainless | 14 | 301, 304, 304L, 310, 316, 347, 17-4PH |
| seed-v1 | human/animal tissue & fibres | 14 | human vocal fold (5 packs), lips (3), stated soft-tissue density, gut strings |
| kitchen-v1 | foods (USDA FDC proximate + transport closures) | 68 | beef, pork, chicken, fish, eggs, dairy |
| kitchen-v1 | surfaces/dielectrics/gases | 21 | walk-in & blast-chiller coils, Gosney–Olama doorway, cookware, LPG PR-EOS |
| kitchen-v1 | kinetics | 16 | collagen hydrolysis, myosin/actin denaturation, surface pyrolysis/charring, FSIS lethality, Rosso fermentation |
| kitchen-v1 | oils | 8 | lard/tallow, vegetable oils, butters |
| kitchen-v1 | refrigerants (PR-EOS) | 5 | R-290, R-134a, R-404A, R-448A, R-744 |

### 3.8 Deathcare-relevant inventory present (FACT, pack dirs; properties from `awk` over `properties.tsv`)

| Deathcare use | Packs present | Properties carried | Gaps for that use |
|---|---|---|---|
| Casket & urn woods | `cherry-black`, `walnut-black`, `oak-northern-red`, `oak-white`, `maple-sugar`, `maple-red`, `mahogany-african`, `mahogany-honduras`, `yellow-poplar`, `ash-white`, `birch-yellow`, `cottonwood-eastern`, pines (loblolly, longleaf, ponderosa, slash, sugar), cedars — all `*-fpl-gtr282` | density, SG, orthotropic E/G/ν ratios, bending MOE, shrinkage, FSP, `specific_heat_capacity`, `thermal_conductivity_transverse` (e.g. cherry) | heat of combustion, char rate, willow/aspen solid wood, finishes |
| Casket bodies / cremation containers | `egger-p5-particleboard-18mm/22mm-2026`, `fsri-particleboard-*`, `fsri-mdf-*`, `medite-mr-mdf`, `fsri-plywood-*`, `fsri-osb-*` | Egger: bending, internal bond, k, swelling, vapour resistance; FSRI: apparent/local k(T), cp, SDs | corrugated fibreboard, cardboard, combustion |
| Casket metals | `steel-a36-onlinemetals-reference`, `steel-1018-onlinemetals-reference`, `stainless-304*`, `stainless-316*`, `copper-c11000-mil-hdbk-698a`, bronzes `c93200`, `c95400`, `c65500` (CDA) | E, ν, yield/UTS (A36), k, cp, α | casket sheet spec (A1008 CS), commercial bronze C22000 sheet |
| Implants & hardware | `titanium-ti6al4v-nist-thermal-reference` (k, α only), `titanium-pure-*`, `cobalt-goodfellow-reference` (ρ, ρₑ, cp, k), stainless 316 | thermal only | CoCrMo F75, melting/solidus, UHMWPE, PMMA cement |
| Vault/crypt/mausoleum concrete | `quikrete-5000-concrete-1007-2022` (ρ 2242.5 kg/m³; f′c 10.3–34.4 MPa vs age), `concrete-*-wc045-moreno2019` (k, cp, diffusivity, porosity, E, flexural), `concrete-nsc-mix-iv-nistir6475`, `concrete-normalweight/lightweight-cfast-sp1041`, `cement-mortar-*`, `brick-clay/common-cfast-sp1041` | mechanical + thermal | precast vault mixes, rebar, frost resistance, permeability |
| Monuments | `granite-jining-chen-yin-2024` (ρ 2600, E 21.7 GPa *method unspecified*, ν 0.24, UCS 156 MPa) | 1 granite only | commercial memorial granites, marble, limestone, sandstone, slate |
| Retort insulation (backup) | `morgan-superwool-plus-96/128/160-2025` (k 0.05→0.25 W/m/K at 200→1000 °C), `rockwool-prorox-sl960-en-2020`, `calcium-silicate-board-cfast-sp1041`, `alumina-ad96/ad995-coorstek-reference` (dense technical alumina, not refractory brick), `aspen-pyrogel-xte` | k(T), ρ | **dense/insulating firebrick, castables, mortar, hearth tile** |
| Vault liners, urns, bags | `fsri-hdpe`, `hdpe-dr720-abbasgholi2022`, `ldpe/lldpe`, `polypropylene-mtps`, `fsri-pvc`, `fsri-frp-panel`, `fsri-nylon`, `fsri-pet` | thermal, some mechanical | ABS, polymer-concrete, PVC body bags |
| Gases / flue | air (`air-dry-ussa1976`, `nist-srm-1720-…`), N₂, O₂, Ar, CO₂, CO, H₂O(g), SO₂(g), methane, LPG propane/butane PR + species | thermo, transport | NO, NO₂, HCl, Hg, CH₂O as cards (NO/NO₂/CH₂O exist only inside GRI-Mech code) |
| Alkaline hydrolysis | `sodium-hydroxide-solid-nbs1989-thermochemistry`, `sodium-hydroxide-solid-nist-mining`, `hydroxide-ion-aqueous-*`, `sodium-ion-aqueous-nbs1989`, `calcium-*` | formation thermo | KOH, K⁺(aq), concentrated caustic solution properties, saponification |
| Tissue analogues | human `vocalfold-human-*` (5), `lip-*` (3), `tissue-density-stated-plos-pcbi1004907` ("about 1.04 g/cm³ … stated, not measured", unstated) | mechanical, density | thermal k/cp, combustion, composition |
| Body as food-like composite | 68 `kitchen-v1/foods/*` proximate cards (law `kitchen-food-proximate-porous`: water/protein/fat/carb/fibre/ash, bound water, T_f, permeability, van Genuchten, GAB) e.g. pork belly water 0.367 / fat 0.53 | composition → k, cp, ρ, ice fraction via Choi–Okos | no human card |
| Cooler | `kitchen-v1/surfaces/lumped-cooling-coil-walkin` (`walkin_cooler_18k_btuh`: q_nom 5,275 W, UA_evap 660 W/K, COP 2.65, SHR 0.78, defrost duty 0.06), `…-blast-chiller`, `doorway-gosney-olama-infiltration` (C_d 0.663; strip-curtain effectiveness 0.85), refrigerants R-404A/R-448A (PR cards) | lumped coil, door, refrigerant | mortuary rack/tray loads, body-bag thermal resistance |
| Kinetics templates | `kinetics/yeast-rosso-fermentation` (Rosso cardinal T_min/opt/max), `usda-fsis-listeria/salmonella-lethality` (P_T_ref^z), `meat-collagen-gelatin-hydrolysis` (A 6.4e17 s⁻¹, Ea 144 kJ/mol), `surface-pyrolysis-charring` (A 8.5e13, Ea 162 kJ/mol, char 0.24) | — | decomposition, NOR, AH digestion kinetics |

### 3.9 Absent (FACT, negative name search over all pack ids and a keyword sweep over `crates xtask data docs *.md`)

`cremat*` 0, `crematori*` 0, `funeral` 0, `mortuar*` 0, `morgue` 0, `corpse` 0, `embalm*` 0, `glutaraldehyde` 0, `aquamation` 0, `alkaline hydrolysis` 0, `organic reduction` 0, `compost` 0, `dental amalgam` 0, `dioxin` 0, `furan` 0, `cemetery` 0, `mausoleum` 0, `casket` 0, `headstone` 0, `human tissue` 0, `bioheat` 0 (FACT, `rg -i -l` counts). Hits for `retort` (10) are kitchen botulinum F₀; `formaldehyde` (3) are "no-added-formaldehyde" panel binders; `cadaver` (7) are cadaveric vocal folds; `tombstone` (41) are software tombstones; `coffin` (4) is Coffin–Manson fatigue.
Pack families absent: **refractory brick/castable/fireclay/mullite/IFB**, marble, limestone, sandstone, slate, basalt, vermiculite/perlite, corrugated board/cardboard, KOH, hydroxyapatite/calcium phosphate, triglycerides/proteins as species, mercury (any phase), HCl, NO/NO₂ cards, formaldehyde/methanol/phenol/glycerol liquids, CoCr, lithium metal, **all soils** (texture classes, SSURGO, van Genuchten, dielectric), bronze C83600, A1008 sheet steel. Heating values exist only for LPG (`kitchen-v1/gases/lpg-*-pr-eos/constitutive.tsv`: `lhv_mass`, `hhv_mass`).

### 3.10 Governance for adding packs (FACT + INFERENCE)

1. **Bundle shape** (mining `197a837fca`, forestry §32.7): `manifest.tsv` + `properties.tsv`/`constitutive.tsv` + a `*_*.md` guide (source identity, page/table, units, commands, what the resolver keeps/refuses) + an `xtask/tests/*.rs` oracle through the consuming law + README lines.
2. **Rules that bind it:** Rule 1 menu admits "card data" and "oracle tests for existing leaf laws" before Component v1 (`AGENTS.md:262-266`); Rule 3 covers "a data file that a test reads" (`AGENTS.md:296-297`); patches go UNCOMPILED to the coordinator if the author cannot compile (`AGENTS.md:288-293`).
3. **Licence gates:** empty licence refused at insertion (`lib.rs:750-761`); `redistribution` must be `permitted` at compile (`matdb_pack.rs:1221-1229`). INFERENCE: ASTM/ACI/NFPA tables, vendor data without a numerical-facts posture, and client crematory/cemetery data **cannot** be compiled by the stock tool; they need a private downstream corpus path (UA-FSIM-21).
4. **Schema changes** to `matdb.pack` need a new integer version + migration or named refusal in the same commit (`schema-policy.json:426-430,433-439`).
5. **Population strategy:** vocabulary first; absent data is a named refusal, "the demand signal of the population strategy" (`fs-matdb-store/src/lib.rs:26-29`; taxonomy `:187-195`).
6. **Domain sibling corpora are precedented** (kitchen-v1 with `kitchen-*` law ids, `kitchen-v1/surfaces/lumped-cooling-coil-walkin/constitutive.tsv`). INFERENCE: a `deathcare-v1` upstream corpus would only be appropriate if FrankenSim adopted a deathcare program; otherwise the forestry ruling (biological/recipe cards downstream) applies. **OPEN-DC-2.**

---

## 4. Deathcare physics → FrankenSim crate map

Column key: **Maturity** = registry level where one exists, else my reading (`unreg` = no capability entry; all such outputs are at most Estimated). **Posture** for FrankenDeathcare M0–M3: **Lift** (copy file + provenance + golden test), **Bridge** (post-RECONV `fdeath-simbridge` only), **Worker** (out-of-process batch study at a pinned rev emitting reduced surfaces — the forestry/kitchen realisation of "Bridge" before RECONV), **Pattern** (copy the design), **Oracle** (dev-only comparison), **Don't**. Closure = default-feature dependency count (FACT, script); every L3 crate below pulls asupersync via `fs-exec`.

### 4.1 Cremation retort

| Physics need | FrankenSim carrier (FACT anchor) | What it does | Maturity | Posture | Gap (INFERENCE) |
|---|---|---|---|---|---|
| Body thermophysics during heat-up/drying (water ≈ 60%, fat, protein, mineral) | `fs-thermochem::caloric::proximate` Choi–Okos (`crates/fs-thermochem/src/caloric/proximate.rs:1-45`; law id `choi-okos-proximate` `:63`; `ChoiOkosTable::from_card` `:1148`; `ChoiOkosEvaluator` `:1705`) | ρ(T), cp(T), apparent cp, k(T) (parallel/series/Krischer/Maxwell–Eucken), ice fraction, enthalpy from a 6-fraction vector; **valid −40…+150 °C**, warning to +250 °C, refuses outside −50…+250 °C | unreg; L1 crate, closure 7, asupersync-free | **Lift** (L1, Cx-free) or Worker | nothing above 250 °C; bone mineral is lumped into "ash"; no human card (DC-P1) |
| Condensed-phase decomposition of tissue, casket, container | `fs-thermal::enthalpy::pyrolysis` (`crates/fs-thermal/src/enthalpy/pyrolysis.rs:1-26`) `virgin → y_char char + (1−y_char) volatile`, implicit + moving-geometry slab; kitchen card `kinetics/surface-pyrolysis-charring` (A 8.5e13 s⁻¹, Ea 162 kJ/mol) | reduced first-order, fixed geometry or ALE slab, volatiles removed instantly | unreg | Worker / Pattern | "does not model pore gas transport, oxidation, cracking, flame chemistry or a validated PMMA/wood parameter set" (`:16-19`); **no fat-pool burning, no bone calcination, no heterogeneous char oxidation** |
| Gas-phase combustion & flame temperature (NG/propane burners) | `fs-gas::burner` (`crates/fs-gas/src/burner.rs:1-20`; `adiabatic_flame_equilibrium` `:698`; GRI-30 rich-CO audit `:1299`; WSGGM CO₂/H₂O 3-gray-gas `:16,149-150`; authority tag `:61`) over `fs-thermochem::kinetics::gri30` (53 species, 325 reactions, Cantera 3.2.0, includes NO, NO₂, N₂O, HCN, NNH, CH₂O, CH₃OH; `crates/fs-thermochem/src/kinetics/gri30.rs:1-25`) | equilibrium T_ad(φ), impinging jet + gas radiation heat split, LHV | unreg; closure 34 | Worker | kitchen burner geometry; no retort burner/nozzle cards; GRI "is not a soot model or a wood or PMMA volatile mechanism" (`gri30.rs:21-24`) |
| Afterburner residence time, CO burnout, thermal NO | `fs-gas::chemistry` sealed 0-D reactor, damped BE or L-stable SDIRK, `isobaric` H,p variant with `HeatBath` (`crates/fs-gas/src/chemistry.rs:1-18`; `chemistry/isobaric.rs:1-11,26`) | integrate a parcel at fixed p for τ seconds with wall heat loss | unreg | Worker (Lagrangian plug-flow parcel, INFERENCE) | no PSR/PFR with inflow; "No ignition, flame, transport or empirical mechanism claim" (`chemistry.rs:16-18`); no Cl/Hg/S chemistry in GRI beyond nothing (no Cl, no Hg) |
| Chamber radiation exchange (hearth, walls, load) | `fs-conduction::radiation::GrayDiffuseEnclosure` (`crates/fs-conduction/src/radiation.rs:1-12,1083`) | opaque gray-diffuse radiosity for an admitted view-factor matrix; nonlinear ambient radiation with Robin | thermal.conduction-solve **L2** | Worker | view factors must be supplied; no participating-gas radiation coupling except burner WSGGM |
| Refractory lining steady loss & shell temperature | `fs-conduction::layered::LayeredWall` (`crates/fs-conduction/src/layered.rs:1-12,148`), `RadialLayeredWall` (`layered/radial.rs:34`) | ordered stack with k(T) piecewise-linear, surface film resistances, internal generation | L2 (conduction) | **Worker** (or Pattern: trivially re-implementable) | needs refractory cards (DC-P5); "no lateral spreading, radiation, moisture transport or transient claim" (`layered.rs:11-12`) |
| Refractory heat-up, cool-down, cycle-to-cycle storage ("hot hearth") | `fs-conduction::transient` method of lines, θ-method (`crates/fs-conduction/src/transient.rs:1-12`; `TransientProblem` `:386`); `lumped` RC rung (`lumped.rs:1-12,90,495`); `component::enthalpy::EnthalpyBody` (`component/enthalpy.rs:1-12`) | transient P1 FEM; cheap lumped tier with validity gate | L2 core, transient unreg | **Worker** → surfaces WS-RETORT | refractory moisture dry-out, spalling, thermal shock not modelled |
| Cool-down of cremains before processing | `fs-conduction::reduced_slab` first-mode cooling `τ = L²/(π²α)` (`reduced_slab.rs:1-8`) | monotone cooling screen | unreg | **Lift/Pattern** (≈20 lines) | bone-fragment bed properties absent |
| Emissions: Hg (amalgam), PM, CO, NOx, PCDD/F, SO₂, HCl | Hg: none. PM/soot: none. PCDD/F: none. NOx/CO: GRI kinetics (above). SO₂: `sulfur-dioxide-gas-janaf-mining` card; ideal-gas Gibbs minimisation `min G/RT s.t. A n = b` after NASA RP-1311, HP-adiabatic closure, "No … condensed phases, finite-rate chemistry" (`crates/fs-thermochem/src/equilibrium/composition.rs:1-20`); single-reaction K(T) (`equilibrium.rs:1-10`) | gas-phase equilibrium speciation of declared species (Hg(g)/HgCl₂(g)/HCl/Cl₂ would fit once carded) | unreg | Pattern + downstream emission-factor cards | **Hg thermochem/speciation, PM formation, de novo PCDD/F, abatement (Se filters, activated carbon) absent** |
| Operator heat stress at the retort face | `fs-airflow::wbgt` ISO 7243 indoor WBGT (`crates/fs-airflow/src/wbgt.rs:1-12`) | coupled globe/natural-wet-bulb balances | unreg | Worker / Pattern | crematory MRT from door openings needs radiation inputs |
| Crematory room makeup air / draft | `fs-airflow` fan curves, loss networks, interval-Newton operating points (`README.md:67`); `stratified` openings (`stratified.rs:1-15`) | network operating point | unreg; default features pull fs-couple/fs-lbm/fs-material | Pattern | induced-draft fan + stack draft model is downstream |
| Fuel use per case & cycle time | composition of the above | — | — | **Worker → surface** (fuel, cycle time vs body mass, fat fraction, container, hearth start temperature) | must be calibrated to crematory logs; ≤ Estimated |
| Pacemaker/battery explosion, implants surviving | none (fs-phs battery is an equivalent circuit) | — | — | downstream hazard card | §4.13 |

**INFERENCE (physics a gym should exhibit).** With fat heat of combustion ≈ 37–39 MJ/kg and protein ≈ 23 MJ/kg against ≈ 2.6 MJ/kg to heat and evaporate water [U, USDA Agriculture Handbook 74 / Merrill & Watt 1973 for food energy factors], a lean, wet body is net endothermic while a high-BMI body becomes autothermal and can overheat the primary chamber and overload the afterburner (opacity/CO excursions). This emergent asymmetry is the core "behaviour computed, never put in" target for the retort Component (Rule 2), and is why fuel-per-case must be a function of composition, not a constant.

### 4.2 Stack plume, odour and permitting

| Need | Carrier | Maturity | Posture | Gap |
|---|---|---|---|---|
| Wind at stack height | `fs-atmo::FlatSiteLogLaw` log-law with `scenario_effective_z0`, displacement height; solenoidal turbulence; Philox streams (`crates/fs-atmo/src/lib.rs:1-30`) | unreg; L2, closure 3, Cx-free | **Lift/Pattern** | neutral only; "statistics carry NO claim" for amplitude decay (`:27-30`) |
| Buoyant plume (indoor) | `fs-airflow::hood_plume::evaluate_heskestad_plume` (`hood_plume.rs:1-13,418`); `fs-convection::fire` Heskestad correlations (`crates/fs-convection/src/fire.rs:1-14`) | unreg | Pattern | indoor fire plumes, not atmospheric plume rise |
| Gaussian dispersion, Briggs plume rise, stability classes, building downwash, odour threshold exceedance | **none** (`rg -i 'pasquill|gaussian plume|briggs|monin|obukhov|dispersion' crates/fs-atmo/src` → 0) | — | **Oracle**: EPA AERSCREEN/AERMOD (US-gov public domain) out-of-process | full gap (§6) |

### 4.3 Cold storage of remains, body cooling, decomposition

| Need | Carrier (FACT) | Maturity | Posture | Gap |
|---|---|---|---|---|
| Body thermal properties incl. freezing (long-term −10…−20 °C storage) | Choi–Okos evaluator with Chen–Heldman ice fraction & Kirchhoff-consistent enthalpy (`proximate.rs:12-35`) | unreg, Cx-free | **Lift** | human proximate card (DC-P1) |
| Core-temperature cooling curve | `fs-conduction::transient` (MOL) and `lumped` (RC); `reduced_slab` screen (`reduced_slab.rs:1-8`); natural convection `ChurchillChuHorizontalCylinder` / `ChurchillChuVerticalPlate` cards (`crates/fs-convection/src/lib.rs:57-87`) | conduction L2; convection unreg | **Worker** → WS-COOLER | body-bag/sheet thermal resistance, tray contact, geometry of a body (cylinder/slab equivalents are a screen) |
| Cooler refrigeration plant | `fs-multiphase::cycle` PR-EOS vapour-compression Components: compressor (`cycle.rs:1623`), condenser/evaporator with frost ODE (`:2205`), TXV; R-290/R-134a/R-404A/R-448A/R-744 (`cycle.rs:1-24`) | unreg; closure 15 | Worker / Pattern | mortuary cooler sizing cards (downstream) |
| Walk-in lumped coil and door infiltration | kitchen card `lumped-cooling-coil-walkin` (5,275 W, COP 2.65…); `fs-airflow::opening` Gosney–Olama (`crates/fs-airflow/src/opening.rs:1-15`); kitchen card `doorway-gosney-olama-infiltration` | unreg | **data-consume kitchen-v1 at pin** + Pattern | — |
| Facility description IR | `fs-scenario::kitchen` `KitchenAssembly` with `WalkInPhysicalSpec`, NEC circuits, NG/LPG headers (`crates/fs-scenario/src/kitchen.rs:1-20`) | unreg | **Pattern** → `FuneralHomeAssembly` IR | — |
| Time-above-threshold & kinetic index | `fs-conduction::component::lethality_probe` (USDA FSIS P_T_ref^z integral, FDA danger-zone residence time, Arrhenius browning; zero-energy signal probe; `lethality_probe.rs:1-18,368`) | unreg | **Pattern** → `DecompositionIndexProbe` (accumulated degree-hours above base, Arrhenius/Q₁₀ index) | the decomposition law itself is downstream (fitted) |
| Microbial growth vs temperature | Rosso cardinal model card (`kitchen-v1/kinetics/yeast-rosso-fermentation`); `fs-porous::kinetics` `FermentationCard`, `MicrobialSafetyCard`, `rosso_cardinal_factor` (`crates/fs-porous/CONTRACT.md:35-45`) | unreg | Pattern | no putrefaction/autolysis/gas-generation law |
| Cooler capacity scheduling ("walk-in week") | kitchen-web current work (`git log` top commits) | demo | Pattern (UX) | — |

**HYPOTHESIS (domain).** Mortuary coolers run ≈ 2–4 °C [U]; decomposition is commonly indexed by accumulated degree-days (ADD, base 0 °C) with total-body-score models (Megyesi et al. 2005) [U]; forensic cooling uses the Marshall–Hoare/Henssge double-exponential [U]. All are fitted correlations → **downstream** `fdeath-` cards ≤ Estimated (forestry ADR-FSIM-03 logic).

### 4.4 Prep-room ventilation and formaldehyde / glutaraldehyde exposure

| Need | Carrier (FACT) | Maturity | Posture | Gap |
|---|---|---|---|---|
| Room as well-mixed or two-layer zone with species | `fs-airflow::compartment` pressure-coupled networks of two-zone rooms, species via `fs-gas::multicomponent::compartment::TwoZone` (NIST TN 1889v1) (`crates/fs-airflow/src/compartment.rs:1-9`; `crates/fs-gas/src/multicomponent/compartment.rs:1-12,220`) | unreg | Worker | stream basis `kitchen_gas_v1` carries only `[H2O, C2H5OH, CO2, O2, N2, CH4, C3H8, CO, grease_vapor]` (`crates/fs-ports/src/component.rs:270-299`) — **no CH₂O, CH₃OH, glutaraldehyde, phenol** (UA-FSIM-08) |
| Local exhaust / downdraft table / MUA balance | `fs-airflow::hood_component` ASHRAE 154 capture & containment + MUA depressurisation (`hood_component.rs:1-13`) | unreg | Pattern | embalming-table downdraft capture is a different geometry |
| Duct losses | `fs-airflow` Colebrook / loss networks | unreg | Pattern | **`fs-duct` is a musical-instrument acoustic duct** (false friend; pipelines R1 §F.7) → **Don't** |
| Species thermochemistry | GRI-30 NASA-7 data contain CH₂O and CH₃OH (`grep` counts in `crates/fs-thermochem/src/kinetics/gri30/data.rs`: CH2O 91, CH3OH 26); Antoine law (DECHEMA mmHg/°C) (`crates/fs-thermochem/src/solution.rs:1178-1179`); NRTL/UNIQUAC (`solution/nrtl.rs`, `uniquac.rs`) | unreg | Lift (L1) | no formalin (CH₂O–H₂O–methylene-glycol) VLE card; no Henry constants for aldehydes (Henry precedent exists: `oxygen-water-henry-sander2023-rettich2000`) |
| Exposure metrics (8-h TWA, 15-min STEL, action level) | none; `fs-eproc` can monitor exceedance anytime-valid | — | downstream | regulatory thresholds are downstream cards: OSHA 29 CFR 1910.1048 formaldehyde PEL 0.75 ppm TWA, STEL 2 ppm, action level 0.5 ppm (task-provided; verify eCFR); glutaraldehyde NIOSH REL C 0.2 ppm, no OSHA PEL [U] |

### 4.5 Alkaline hydrolysis (aquamation)

| Need | Carrier (FACT) | Posture | Gap |
|---|---|---|---|
| Pressurised heated vessel, heat-up energy, boil-over | `fs-multiphase::vessel` stirred liquid/vapour vessel incl. pressure cookers, wall-heat & immersed-load heat-field ports, headspace pressure signal (`crates/fs-multiphase/src/vessel.rs:1-15`) | **Worker/Pattern** → WS-AH | vessel is kitchen-shaped; no caustic liquid properties |
| Water/steam properties to ~160 °C, 5 bar | `fs-thermochem::water` IAPWS-IF97 (used by proximate `proximate.rs:47-49`) | Lift | — |
| Caustic speciation, pH | `fs-thermochem::stoichiometry::thermodynamics::acid_base` coupled ideal acid/base + autoprotolysis (`acid_base.rs:1-12`); NaOH(s) & OH⁻(aq) cards | Lift | **ideal activities only**; KOH absent; no saponification or peptide-hydrolysis kinetics (no hit for `saponif` in thermochem) |
| Digestion kinetics (protein, fat, collagen) | template: kitchen `meat-collagen-gelatin-hydrolysis` card (A 6.4e17 s⁻¹, Ea 144 kJ/mol, 60–85 °C) | Pattern | alkaline digestion kinetics downstream (fitted) |
| Bone-mineral residue | no hydroxyapatite card | — | DC-P7 |
| Effluent (pH, BOD, temperature to sewer) | none | downstream | POTW discharge rules are downstream cards |

### 4.6 Natural organic reduction (human composting)

| Need | Carrier (FACT) | Posture | Gap |
|---|---|---|---|
| Porous bed heat, moisture, gas transport, shrinkage | `fs-porous` 1-D ALE deformable multiphase reactive porous solver: heat, capillary & Darcy liquid, Fickian gas, GAB sorption, freezing, ROS2 stiff kinetics, Slab/Cylinder/Sphere; optional 3-D ≤4,096 cells (`crates/fs-porous/CONTRACT.md:1-25,54-100`; `solver1d.rs:1304`; `component.rs:148`) | **Worker** → WS-NOR | state masses are `(m_s, m_sugar, m_w, m_ice, m_v, m_a, m_o, m_co2, m_etoh_l, m_etoh_v)` — **no separate O₂**, so aerobic O₂-limited heat release needs an adapter |
| Thermophilic microbial heat generation | Rosso cardinal card + `FermentationCard` with elementally audited glucose fermentation (`CONTRACT.md:78`) | Pattern | aerobic composting kinetics (O₂ uptake, Thornton heat ≈ 14 MJ/kg O₂ [U]) downstream |
| Pathogen reduction (time-at-temperature) | `MicrobialSafetyCard`, `pasteurization_step_s` (`CONTRACT.md:35-45`) | Pattern | regulatory PFRP (40 CFR 503: in-vessel ≥55 °C for 3 days [U]; state NOR rules [U]) as downstream cards |

### 4.7 Cemetery soils, drainage, groundwater, flooding, buoyancy, settlement

| Need | Carrier (FACT) | Maturity | Posture | Gap |
|---|---|---|---|---|
| Vault/casket uplift when the water table rises or floods | `fs-mbd-material::hydrostatic` `HydrostaticMedium`, `LayeredHydrostaticMedium`, `DensityProfileHydrostaticMedium`; buoyancy `F = −ρ_fluid V_sub g` at centroid; body mass from the material compiler; densities never conflated (`crates/fs-mbd-material/src/hydrostatic.rs:1-15,172,255`; `docs/MATERIAL_HYDROSTATICS.md`) | unreg; closure 45 | **Worker or Pattern** (the static balance is a few lines; the value is the material-compiled mass/centroid) | soil overburden, side friction, lid seal, suction (soil mechanics) downstream |
| Steady confined seepage | `fs-conduction` as an operator twin of Darcy (mining §13.9) | L2 | Worker | **unconfined/Richards absent** (mining E010, FD-FSIM-03; `rg 'richards equation|seepage|groundwater'` in crates → 0 relevant) |
| Unsaturated infiltration column | `fs-porous` 1-D with regularised van Genuchten capillary closure, Corey kr (`CONTRACT.md:63-67`) | unreg | Pattern only | food-shaped state, no gravity-driven Richards benchmark; forestry ADR-FSIM-04 keeps soil van Genuchten downstream |
| Frost depth (monument/vault foundations) | `fs-conduction::transient` + `EnthalpyBody` latent heat (`component/enthalpy.rs:1-12`) | L2 core | Worker | soil freezing curves & thermal properties absent |
| Settlement of graves & backfill, consolidation, slope stability | none (fs-solid is J2 only; Mohr–Coulomb asked by mining FD-FSIM-02) | — | **Don't** (downstream correlation cards) | full gap |
| Contaminant transport from graves (formaldehyde, arsenic from pre-1910 embalming, nutrients) | `fs-thermal::diffusion` canonical scalar diffusion operator for heat/moisture/species/charge (`crates/fs-thermal/src/diffusion.rs:1-27`) | unreg | Pattern | no advection–dispersion with sorption in soils; **Oracle**: USGS MODFLOW/MT3D (public domain) |

### 4.8 Ground-penetrating radar / EM for unmarked graves and plot verification

| Need | Carrier (FACT) | Posture | Gap |
|---|---|---|---|
| Reflection at soil/void/vault interfaces | `fs-em::plane_wave` exact monochromatic scattering at an isotropic interface with Debye, Lorentz, Ohmic-with-displacement-current laws (`crates/fs-em/src/plane_wave.rs:1-27`) | **Worker/Pattern** screen | "No roughness, magnetic loss, transient wave evolution or measured-material accuracy claim" (`:25-27`) |
| Layered earth (topsoil/backfill/native/vault lid) | `fs-em::plane_wave::layers` coherent multilayer R/T with stable propagation (`plane_wave/layers.rs:1-15`) | Worker screen → WS-GPR | normal-incidence 1-D only; a time-domain trace needs a frequency sweep + IFFT downstream (fs-fft exists) |
| B-scan hyperbolas, migration, 2-D/3-D scattering | none (no FDTD) | **Oracle**: gprMax (GPL-3.0, subprocess only) | full gap |
| Soil dielectric/conductivity data | none in matdb (kitchen dielectrics only: water, ice, beef, potato, oil, butter) | DC-P12 | Topp-type θ→εᵣ correlation is downstream |

### 4.9 LiDAR, photogrammetry, drone survey, as-built plot maps

| Need | Carrier (FACT) | Posture | Gap |
|---|---|---|---|
| Registration of a scan to the plot plan with datums | `fs-asbuilt`: closed-form 2-D rigid fit, Kabsch 3-D, Umeyama, datum frames, pose covariance; "registration is an optimization with error" (`crates/fs-asbuilt/src/lib.rs:1-20`; `rigid3.rs`, `datum.rs`, `uncertainty.rs`) | **Pattern** (mining did the same, §13.9) | no ICP, no LAS/LAZ ingest |
| Point clouds, normals, kNN | `fs-rep-voxel::PointCloud` `new`, `radius_query`, `knn`, `estimate_normals` (`crates/fs-rep-voxel/src/cloud.rs:12,39,79,110,132`) | Pattern | `DensityField` is a volume fraction (false friend) |
| Exact geometry, BVH, certified volumes | `fs-geom` (L2 `geometry.chart-conversion`), `fs-query`, `fs-geocon` (256³ cap, exact-distance charts only) | Pattern; geocon **Don't** for terrain (mining §13.9) | — |
| SfM/photogrammetry, DTM, orthomosaics | none | **Oracle**: OpenDroneMap/COLMAP out-of-process | full gap |

### 4.10 Mausoleum, columbarium, crypt, vault and monument structures

| Need | Carrier (FACT) | Maturity | Posture | Gap |
|---|---|---|---|---|
| Seismic fragility of a mausoleum frame/wall | `fs-frame` flagship: ground-structure layout, Euler sizing, fibre-hinge story model (Mander concrete + Menegotto–Pinto steel through fs-solid sections) under fs-scenario Kanai–Tajimi ensembles, Newmark; fragility by fs-eproc confidence sequences + fs-uq MLMC; CVaR mass minimisation (`crates/fs-frame/src/lib.rs:1-14`) | unreg (L6 demo, closure 87) | **Pattern** | URM/stone masonry, crypt-front panels, columbarium niche shelving |
| Ground-motion & gust ensembles | `fs-scenario::ensemble` Dryden and Kanai–Tajimi spectra (`crates/fs-scenario/src/ensemble.rs:1-3,43-53`) | unreg | Pattern | site hazard from USGS maps is downstream data |
| Linear/nonlinear solids, plates, trusses | `fs-solid` (217k LOC, J2 only), `fs-plate` DKT (orthotropic), `fs-truss` PDHG | thermal.conduction uses fs-solid (L2) | Worker | no concrete damage-plasticity; vault lid bending under backfill/equipment is a plate problem (Worker) |
| Brittle cracking of stone/concrete | `fs-material::brittle` fixed-plane crack bands with cohesive owner (`crates/fs-material/src/brittle.rs:1-15`) | unreg | Worker | — |
| Monument overturning/rocking in earthquakes | `fs-mbd` rigid bodies + `fs-contact` (capability-routed contact) | unreg | Worker (HYPOTHESIS: Housner rocking block is a natural oracle test) | — |
| Wind / snow / frost loads | `fs-atmo` wind profile; no code loads (ASCE 7 is copyrighted) | — | downstream load cards | — |

### 4.11 Memorial stone and bronze weathering; wear

| Need | Carrier (FACT) | Posture | Gap |
|---|---|---|---|
| Marble/limestone acid dissolution (equilibrium endpoint) | `fs-thermochem::stoichiometry::minerals` carbonate neutralisation `CO3²⁻ + 2H⁺ → CO2(aq) + H2O` from USGS PHREEQC; calcite NBS profile in a finite shared-calcium equilibrium (`crates/fs-thermochem/src/stoichiometry/minerals.rs:20-25`; `data/matdb/seed-v1/README.md:7-17`) | Lift (L1) / Pattern | **no dissolution rate**, no recession-rate damage function (e.g. NAPAP, Lipfert [U]) → downstream |
| Bronze patina, galvanic corrosion | none (no Tafel/Butler–Volmer; pipelines R1 §TL;DR-7) | **Don't** | full gap |
| Freeze–thaw, salt crystallisation | only `fs-material/examples/water_freeze_thaw.rs` (example) | Don't | full gap |
| Abrasive wear (mower strikes, foot traffic, sand-blasting lettering) | `fs-tribo::ArchardLaw` (`crates/fs-tribo/src/lib.rs:1980`) | **Lift/Pattern** (mining did) | wear coefficients downstream |

### 4.12 Fleet: hearses, removal vans, EV conversion

| Need | Carrier (FACT) | Posture | Gap |
|---|---|---|---|
| Road load, drive cycles, fuel economy | none (`rg 'drive.cycle|rolling resistance|vehicle'` → only rockets/flyer/legacy demos) | **Don't** | full gap; free data: EPA test-car-list A/B/C road-load coefficients, FTP-75/HWFET cycles, fueleconomy.gov [U] |
| EV battery energy & sag | `fs-phs::circuit::battery` finite battery: OCV/SOC, series R, one RC pair, bus capacitor, energy-exact discrete gradient; refuses exhaustion (`crates/fs-phs/src/circuit/battery.rs:1-19`); battery→converter→motor chain (`…/battery_motor.rs:1-12`) | **Pattern** | "Protection events, thermal drift, hysteresis, aging and charge-rate capacity effects require separate laws" (`battery.rs:18-19`) |
| Cabin/cargo cooling of remains during transport | Choi–Okos + lumped conduction | Worker/Pattern | vehicle HVAC absent |
| Routing & scheduling | (not physics) `fs-tropical` max-plus critical path; `fs-opt` IR | Lift (tropical) / Pattern | VRP is downstream |
| `fs-vessel` | "laminar-pour vessel" (pitcher), not a vehicle | **Don't** (false friend) | — |

### 4.13 Radiological and implant hazards (added; INFERENCE that the gym needs them)

| Need | Carrier (FACT) | Posture | Gap |
|---|---|---|---|
| Hold time before cremation of decedents with radiopharmaceuticals or brachytherapy seeds | `fs-nuclear::decay` parent/daughter populations & branch energy (`crates/fs-nuclear/src/lib.rs:1-17`); `fs-thermochem::decay` constant-hazard law, IAEA TECDOC 1741 (`crates/fs-thermochem/src/decay.rs:1-9`) | **Lift** (decay law is small) or Pattern | "this module supplies no isotope catalog" (`decay.rs:8-9`) → isotope cards downstream |
| Implant fate (Ti, CoCr, 316L survive; recycling value) | Ti-6Al-4V, cobalt, stainless thermal packs | data-consume | solidus/melting not carried; CoCr absent (DC-P14) |
| Pacemaker/ICD lithium cells | none | downstream hazard card (removal mandatory) | Li metal thermochem could be upstream (DC-P15) |

### 4.14 Decision, evidence and governance crates

| Crate | What (FACT anchor) | Closure / Cx | Posture | Deathcare use (INFERENCE) |
|---|---|---|---|---|
| `fs-evidence` | colours, claim classes, useful bounds (`src/color.rs:209-235`; `lib.rs:183-194`) | 3, Cx-free (nightly via fs-qty) | **Lift** types with stable `QuantitySpec` shim (mining wave 0) | every KPI (fuel/case, TWA, uplift factor) carries a colour |
| `fs-eproc` | betting e-processes, confidence sequences, e-BH (`src/lib.rs:1-8`; `observe :113`, `rejects_at :143`) | 1 | **Lift/analogue** | anytime-valid drift alarms on retort fuel/case, cooler temperature excursions, TWA monitoring |
| `fs-voi` | decision-changing VOI, `ranking_flip_probability` (`src/lib.rs:1-7,157`), `decision_posture :230` | 5 | Lift/analogue | which survey (GPR vs probe), which stack test, which sensor to buy |
| `fs-robust` | objective epistemics, finite-sample CVaR, `weakest_color` (`src/lib.rs:1-8`; `empirical_cvar :124`, `cvar :170`, `weakest_color :181`) | 4 | Lift/analogue | risk-averse capacity (retorts, cooler racks) and trust-fund policies |
| `fs-uq` | KL fields with captured-variance evidence, regression PCE, QMC, MLMC, Gaussian product copulas (`src/lib.rs:1-26,50`) | **37, asupersync** (via fs-bo/fs-modal) | **Oracle/Pattern** (not liftable cheaply now) | population sampling of body composition; soil property fields |
| `fs-rand` | counter-based Philox keyed by logical identity, `StreamKey` (`src/lib.rs:1-15,135`) | 1 | **Lift** | per-decedent, per-case reproducible streams |
| `fs-scenario` | typed BC/load algebra, `Violation{code,what,fix}` (`src/scenario.rs:279-286`), ensembles, entity identity, kitchen IR | 26, asupersync | **Pattern** | `FuneralHomeAssembly` IR, typed refusals |
| `fs-plan` | per-operator error + cost models, quantile cost P10/P50/P90, Error/Time ledgers (`src/lib.rs:1-10`) | 14, fsqlite | Pattern | worker study budgeting |
| `fs-schedule-e2e` | bounded makespan via fs-tropical + advisory VOI (`src/lib.rs:1-10`) | 7, Cx-free | Pattern | arrangement→removal→prep→service→disposition DAG makespan |
| `fs-tropical` | max-plus critical path, tropical eigenvalue throughput (`src/lib.rs:1-5`) | 0 | **Lift** | crematory and prep-room throughput, bottleneck circuit |
| `fs-opt` | optimisation problem IR, dims-checked (`src/lib.rs:1-7`) | 7, asupersync | Pattern | — |
| `fs-sparse` | CSR/COO/BSR/SELL, supernodal LDLᵀ+AMD, PCG, AMG; cross-format bitwise check (`capability-maturity.json` numerics.sparse-assembly L2) | 0 default (fnx/fnp optional) | **Lift** (mining wave 0) | downstream network solves |
| `fs-ledger` | Design Ledger on FrankenSQLite, Five Explicits frozen per op (`src/lib.rs:1-8`) | 9, fsqlite+asupersync; **L1** with 4 red GC tests | **Pattern** | episode ledger downstream on the suite's own fsqlite pin |
| `fs-casebook` | conformance-case harness, JSON-lines (`src/lib.rs:1-8`) | 0 | **Lift/Pattern** | `fdeath` conformance cases |
| `fs-govern` | machine-readable risk register R1–R10 with early-warning metrics (`src/lib.rs:1-8`) | 6 | Pattern | risk register for the deathcare program |
| `fs-vvreg` | V&V registry, fail-closed citation (`src/lib.rs:1-12`); 20 Level-A thermal, 5 Level-B, 4 Level-C records (`README.md:68`) | 4 | **Pattern** | registry of crematory/cooler/prep-room validation datasets |
| `fs-checker` / `fs-package` / `fs-crosswalk` | content-addressed evidence packages, solver-free recheck (L2 `evidence.packaging`) | 6/5/0 | **Lift checker** for out-of-process verification (kitchen two-plane) | verify worker outputs |
| `fs-assimilate` | linear-Gaussian, EnSRF | 9, asupersync (EnSRF core is Cx-free per mining) | Lift EnSRF file | calibrate cooler/retort parameters from logs |
| `fs-surrogate` | POD/DMD/EDMD in certified bands | 0 default | Pattern/Lift | reduced surfaces from worker studies |
| `fs-qty` | dims at compile time (nightly `generic_const_exprs`) | 1 | **Don't** | stable units crate downstream (°F, BTU, therms, ppm, gauge sizes) |

### 4.15 Posture summary (deathcare)

| Posture | Items |
|---|---|
| **Lift** (wave 0) | `fs-math/det.rs`, `fs-blake3`, `fs-rand` Philox, `fs-evidence` (color/claim_class/useful_bound + stable shim), `fs-sparse`, `fs-tropical`, `fs-thermochem/src/decay.rs`; optionally `fs-thermochem::caloric::proximate` (Cx-free; large; INFERENCE: lift only if the worker cannot serve WS-COOLER) |
| **Analogue** (original code, upstream counterpart named) | `fs-eproc`, `fs-voi`, `fs-robust` (mining precedent) |
| **Data-consume at pin** | `data/matdb/seed-v1/*` and `data/matdb/kitchen-v1/*` bundles listed in §3.8 |
| **Worker** (batch, pinned rev, reduced surfaces ≤ Estimated) | fs-conduction (layered, transient, lumped, radiation), fs-thermal pyrolysis, fs-gas burner + isobaric reactor, fs-multiphase cycle + vessel, fs-airflow compartment/opening/wbgt, fs-porous, fs-em plane_wave, fs-mbd-material hydrostatics |
| **Bridge** (post GATE-FSIM-RECONV only, `fdeath-simbridge`) | the same worker set, if and when a single asupersync package id is achievable |
| **Pattern** | fs-scenario kitchen IR, lethality probe, kitchen claims registry, fs-ledger, fs-vvreg, fs-govern, fs-asbuilt, fs-frame, fs-phs battery, fs-airflow hood, fs-matdb-store sealing |
| **Oracle** | fs-uq KL/PCE; external: AERSCREEN/AERMOD, MODFLOW, Cantera, NIST FDS/CFAST, gprMax, OpenDroneMap |
| **Don't** | fs-qty, fs-couple (frozen by ratchet), fs-duct (acoustic), fs-vessel (pitcher), fs-geocon for terrain, fs-control (d/q motor current control, `crates/fs-control/Cargo.toml` description), fs-lenia-wasm |

---

## 5. A deathcare matdb expansion program

### 5.1 Placement rule (derived from §2.3 sibling rulings; INFERENCE)

1. **Upstream (FrankenSim seed-v1)** only if all hold: (a) it is a *physical property* (measured or handbook) of a material, gas or species, (b) redistribution can honestly be `permitted`, (c) an **existing** FrankenSim leaf law or query reads it, so an `xtask/tests` oracle can be written now, (d) it is useful beyond deathcare. Delivered as `git format-patch` marked UNCOMPILED to the FrankenSim coordinator; franken_deathcare never pushes.
2. **Downstream (`fdeath-` corpus)**, format-identical (`material-tsv-v1`, `constitutive-v1`) and compiled by the pinned `xtask matdb-pack` in a separate clone: biological populations (body composition distributions), fitted correlations (cooling, decomposition, cycle time, fuel per case), emission factors, process recipes (aquamation, NOR, retort cycles), regulatory thresholds, product catalogs (casket gauges, vault models), economics, and anything with restricted redistribution.
3. **Twins:** every upstream ask has a labelled downstream twin from day one (forestry INV-CARD-1), retired by a pin bump when the upstream bundle lands.
4. **Human-remains sensitivity:** tissue data upstream is precedented (five `vocalfold-human-*` packs, three `lip-*` packs, `tissue-density-stated-…`), so generic human tissue thermophysics is upstream-eligible; decedent-derived or client data is never upstream. **OPEN-DC-3:** the owner's reading of whether "human body composition reference cards" belong upstream.

### 5.2 Candidate packs (DC-P1…P17)

Sources are free/authoritative candidates; licence status is **[U]** until checked against the compiler gate (`redistribution permitted`).

| ID | Pack (family) | Properties (minimum) | Free authoritative sources (HYPOTHESIS [U]) | Consuming law / query (FACT anchor) | Placement |
|---|---|---|---|---|---|
| **DC-P1** | Human reference body composition as Choi–Okos proximate cards (adult reference, lean, obese; neonate) | water, protein, fat, carbohydrate, ash/mineral fractions; bound water; freezing point; ρ | NHANES DXA body-composition files (CDC, public domain); ICRP Pub. 23/89 reference values (copyrighted — numerical facts only); Wang et al. 1992 five-level model | `ChoiOkosTable::from_card` / `ChoiOkosEvaluator` (`proximate.rs:1148,1705`) | **Reference cards upstream-eligible (OPEN-DC-3); population distributions downstream** |
| **DC-P2** | Human tissue thermophysics: muscle, fat, skin, cortical/cancellous bone, blood, organs (post-mortem: no perfusion) | k, cp, ρ (T where available); water content | IT'IS Foundation Tissue Properties DB v4.x (licence [U]); Duck 1990 (book; facts only); McIntosh & Anderson 2010 | fs-conduction transient material path; `reduced_slab` oracle (`reduced_slab.rs:1-8`) | **Upstream** (precedent: human tissue packs) |
| **DC-P3** | Body-constituent energetics: gross heats of combustion of fat, protein, carbohydrate, collagen; latent heat already in IF97 | HHV (J/kg), elemental composition C/H/N/O/S/P | USDA Agriculture Handbook 74 (Merrill & Watt 1973, public domain); NIST WebBook condensed-phase ΔcH for tripalmitin/triolein [U] | equilibrium enthalpy balance in fs-thermochem; LPG `hhv_mass` precedent (`kitchen-v1/gases/lpg-propane-pr-eos/constitutive.tsv`) | **Upstream** (species/standard-state) + downstream "body fuel card" |
| **DC-P4** | Bone mineral: hydroxyapatite Ca₁₀(PO₄)₆(OH)₂, β-TCP, CaO; carbonate apatite | ΔfH°, S°, Cp(T), ρ | NBS Tables of Chemical Thermodynamic Properties 1982 (US gov) — precedent `*-nbs1989-thermochemistry` packs; JANAF | aqueous one-solid precipitation closure, ideal activities, `M(z+) + w H2O → solid + z H+` (`crates/fs-thermochem/src/stoichiometry/thermodynamics/acid_base/precipitation.rs:1-12`); HAp's multi-ion stoichiometry exceeds that form and the gas-phase minimiser excludes condensed phases (`equilibrium/composition.rs:17-18`) → today the card is citation-only (INFERENCE) | **Upstream** (data), law gap noted |
| **DC-P5** | Refractories: dense fireclay (ASTM C27 classes), high-alumina 50/60/70/85/90%, insulating firebrick (ASTM C155 gr. 20–30), dense & insulating castables (C401), refractory mortar, silica, mullite; hearth tiles | ρ, porosity, k(T) **as mean-temperature table + local model** (Superwool convention), cp(T), emissivity, max service T, CCS/MOR at T, reheat change, thermal expansion | US Bureau of Mines / NBS refractory circulars (public); ORNL/DOE ITP refractory reports (public); manufacturer datasheets under `Attributed-Numerical-Facts-Only` (precedent Morgan) | `LayeredWall`/`RadialLayeredWall` (`layered.rs:148`; `layered/radial.rs:34`), `TransientProblem` (`transient.rs:386`) | **Upstream** (also wanted by refining R1: "refractory castables, firebrick absent") |
| **DC-P6** | Mercury & compounds: Hg(l), Hg(g), HgO(s), HgCl₂(s,g), HgS; amalgam phases (Ag₂Hg₃, Sn₇₋₈Hg) | ΔfH°, S°, Cp(T), vapour pressure; Hg(g) species-v1 | NIST-JANAF (public), NBS 1982 tables (precedent mining JANAF packs); NIST WebBook Hg vapour pressure | gas-phase Gibbs minimisation for Hg(g)/HgCl₂(g)/HgO(g)/HCl/Cl₂ speciation in flue gas (`equilibrium/composition.rs:1-20`); species-v1 (gas only, `xtask/src/matdb_pack.rs:40-44`); condensed Hg(l)/HgS/amalgams citation-only | **Upstream** |
| **DC-P7** | Flue species cards not yet carded: NO, NO₂, N₂O, HCl, Cl₂, HCN, CH₂O as NASA-9 cards | NASA-9 coefficients | McBride, Zehe & Gordon 2002 NASA/TP-2002-211556 (precedent `*-nasa9-mcbride2002` packs) | `nasa9-v1` + equilibrium | **Upstream** |
| **DC-P8** | Embalming chemicals as liquids/solutions: formaldehyde/formalin, glutaraldehyde, methanol, phenol, glycerol, ethanol, isopropanol | Antoine/vapour pressure, Henry constants (aq), ρ(T), viscosity, diffusivity in air, MW, flash point | Sander 2023 Henry's-law compilation (ACP, CC-BY-4.0; precedent `oxygen-water-henry-sander2023-rettich2000`); NIST WebBook (SRD 69) [U licence]; NIOSH Pocket Guide (public domain) for physical constants | Antoine law (`solution.rs:1178`); ideal gas/aqueous partition from formation Gibbs, `a_aq = K p/p_ref` (`crates/fs-thermochem/src/stoichiometry/thermodynamics/gas_liquid.rs:1-10`) | **Upstream** for physical data; **downstream** for exposure limits and arterial-fluid recipes |
| **DC-P9** | Caustic: KOH(s), K⁺(aq), concentrated NaOH/KOH solution density/heat capacity vs w and T; heat of dilution | ρ(w,T) as Surface2D, cp, ΔdilH | NBS 1982 (KOH, K⁺); CRC-type tables (facts only) [U] | acid/base equilibrium (`acid_base.rs:1-12`); fs-multiphase vessel | **Upstream** (physical); digestion kinetics downstream |
| **DC-P10** | Monument & building stone: granite (several commercial grades), marble (calcitic, dolomitic), limestone (oolitic), sandstone, slate | ρ, absorption, porosity, E, ν, UCS, MOR/flexural, α, k, cp | NBS/NIST stone durability & stone test wall publications (public); USGS dimension-stone reports (public); Indiana Limestone Institute handbook [U]; ASTM C615/C503/C568 minimums (copyrighted; facts only) | fs-solid elasticity; `fs-material::brittle`; matdb query | **Upstream** (physical); weathering damage functions downstream |
| **DC-P11** | Memorial & casket copper alloys: C83600 (85-5-5-5 statuary), C86500/C95400 already partly, C22000 commercial bronze sheet, C11000 sheet (present) | ρ, E, k, cp, α, UTS/YS, elongation | CDA/Copper.org data (precedent `*-cda-reference` packs) | conduction/solid | **Upstream** |
| **DC-P12** | Soil electromagnetic & thermal classes: εᵣ, σ (and Debye parameters) vs volumetric water for USDA texture classes; soil k, cp vs θ | εᵣ(θ), σ(θ), k(θ), cp | USDA-ARS / NRCS (public); Topp et al. 1980 (correlation → downstream); published dielectric datasets (CC-BY where available) | `fs-em::plane_wave` Ohmic/Debye laws (`plane_wave.rs:1-27`); fs-conduction | **Measured per-soil packs upstream** (they have a consumer — exception to ADR-FSIM-04); class-average correlations downstream |
| **DC-P13** | Soil hydraulic classes (12 USDA textures): van Genuchten α, n, θr, θs, Ksat; bulk density; frost-action class | — | Carsel & Parrish 1988 (EPA-funded) [U]; ROSETTA (USDA-ARS, public); SSURGO (public domain) | none upstream (fs-porous closure is food-shaped) | **Downstream**, shared `soil-v1` with forestry & mining (OPEN-DC-4) |
| **DC-P14** | Implant alloys & polymers: CoCrMo (ASTM F75/F1537), 316LVM (F138), Ti-6Al-4V ELI (F136), UHMWPE, PMMA bone cement, silicone gel | ρ, solidus/liquidus, k, cp; (recycling value downstream) | supplier datasheets (facts-only; precedent `cobalt-goodfellow-reference`); NIST Ti-6Al-4V (present) | matdb query (solidus vs hearth T), conduction | **Upstream** physical; downstream "survives cremation" predicate |
| **DC-P15** | Lithium & cell materials: Li(cr/l/g), Li₂O, LiI, LiOH; MnO₂, CFx, Ag₂V₄O₁₁ (ICD cells) | ΔfH°, S°, Cp, melting T | NIST-JANAF / NBS (public) | equilibrium | **Upstream** physical; explosion-hazard card downstream |
| **DC-P16** | Cremation containers & casket boards: corrugated fibreboard, kraft linerboard, cardboard, pressboard, canvas; casket fabric/liner; wood virgin→char cards | ρ, k, cp, EMC (via wood-moisture forms), HHV, pyrolysis (A, Ea, y_char) | USDA FPL corrugated-fibreboard reports (public); FSRI materials DB (precedent; licence noted per pack); shares forestry UA-FSIM-7 (wood char card on `fs-thermal` slab) | `fs-thermal::enthalpy::pyrolysis` (`pyrolysis.rs:1-26`); `WoodMoistureLaw` (`wood_moisture.rs:142`) | **Upstream** (physical); container catalog downstream |
| **DC-P17** | Casket sheet steel: A1008 CS Type B / SAE 1008–1010 cold-rolled; galvanneal; gasket elastomers (EPDM present `parker-e3609-epdm-2023`) | ρ, E, YS/UTS, k, cp | supplier datasheets (facts-only; precedent `steel-1018-onlinemetals-reference`) | fs-solid/fs-plate | **Upstream**; gauge tables (18/20/16 ga) are product data → downstream |

**Downstream-only cards (`fdeath-`; all ≤ Estimated, `constitutive-v1` with `fdeath-*` law ids):**

| Card family | Content | Free sources (HYPOTHESIS [U]) |
|---|---|---|
| Body-composition population | joint distribution of mass, height, fat fraction, BMC by age/sex | NHANES (CDC public domain) |
| Cooling | Marshall–Hoare/Henssge parameters; wrapped/unwrapped correction factors | forensic literature (facts only) |
| Decomposition | ADD/TBS models; Q₁₀; base temperatures; arrest threshold in cooler | Megyesi et al. 2005; Vass 2011 [U] |
| Retort process | cycle time & fuel vs body mass, fat fraction, container, hearth start T; cool-down; cremains mass fraction (≈3–5% of body mass [U]) | CANA statistics; manufacturer manuals; permit applications (public records) |
| Emission factors | per-case Hg, PM, CO, NOx, SO₂, HCl, PCDD/F TEQ; abatement efficiencies | state air-permit source tests (public records); EPA/UNEP Hg inventories; UK DEFRA/PG5/2 notes [U] |
| Afterburner rules | minimum secondary-chamber T, residence time, O₂ by jurisdiction (e.g. ≥1 s at ≥870–980 °C in many US permits; 850 °C/2 s/6% O₂ in UK PG5/2 [U]) | state rules, Canadian provincial rules |
| Exposure limits | OSHA/NIOSH/ACGIH limits for CH₂O, glutaraldehyde, methanol, phenol; per-embalming emission factors | eCFR 1910.1048; NIOSH Pocket Guide; NIOSH HHE reports |
| Aquamation recipes | T (93–98 °C low / 150–160 °C high [U]), P, KOH/NaOH %, water:body ratio, duration, effluent pH/BOD | patents (public), state statutes, vendor specs |
| NOR recipes | bulking agents (wood chips, alfalfa, straw), C:N, moisture, thermophilic hold (≥55 °C for 72 h [U]), duration (~30–60 d) | WA/CO/OR/VT/CA/NY rules; 40 CFR 503 PFRP |
| Cemetery siting | groundwater separation, setbacks (WHO 1998; UK EA guidance [U]); flood-zone rules | WHO, EA, FEMA NFHL (public) |
| Vault/casket products | dimensions, weights, internal volume, seal type; gauge tables | NPCA/vendor catalogs (facts only) |
| Weathering | marble recession (µm/yr) vs SO₂/rain acidity; bronze corrosion rates | NAPAP (US gov), Baedecker et al. 1992 [U] |
| Fleet | road-load A/B/C, curb/GVWR, fuel economy, EV pack kWh, charger power | EPA test car list & fueleconomy.gov (public) |
| Radiological | isotope half-lives (NNDC/ENSDF public), hold-time guidance | NRC/NCRP guidance [U] |

### 5.3 Upstream asks (UA-FSIM-*; franken_deathcare namespace)

Each data ask = bundle + `DEATHCARE_*.md` guide (or neutral name, e.g. `REFRACTORY_*.md`) + `xtask/tests/*` oracle through the named existing law. Cross-references to sibling asks are given where shared.

| ID | Ask | Kind (AGENTS menu item) | Consumer & oracle (FACT anchor for consumer) | Priority |
|---|---|---|---|---|
| UA-FSIM-01 | DC-P5 refractory packs, mean-T table + local model per Superwool convention | card data | `LayeredWall` steady analytic stack; `TransientProblem` vs semi-infinite erf solution (`layered.rs:148`; `transient.rs:386`) | **P0** (retort) — shared with refining |
| UA-FSIM-02 | DC-P1 human reference proximate cards | card data for existing leaf law | `ChoiOkosTable::from_card` + oracle: k, cp at 4 °C and −18 °C vs DC-P2 tissue values (`proximate.rs:1148`) | P0 (cooler) — OPEN-DC-3 |
| UA-FSIM-03 | DC-P2 human tissue thermophysics | card data | `reduced_slab` τ and transient MOL vs analytic slab (`reduced_slab.rs:1-8`) | P1 |
| UA-FSIM-04 | DC-P3 constituent energetics (ΔcH, composition) | card data | equilibrium enthalpy closure test: ΔcH reproduces formation-enthalpy balance on the `janaf-298.15K-formation` datum (`proximate.rs:30-35`) | P1 |
| UA-FSIM-05 | DC-P4 hydroxyapatite/β-TCP thermochem | card data | formation-property known-answer query test only; a condensed-phase or multi-ion solubility law is a separate post-v1 ask (see DC-P4) | P2 |
| UA-FSIM-06 | DC-P6 mercury thermochem + Hg(g) species | card data | Hg(g)/HgCl₂(g) NASA-9 Kp known answers vs JANAF and a flue-gas speciation case through `equilibrium/composition.rs:1-20` (Hg(l) vapour pressure is a condensed-phase quantity: tabulated curve claim, not computed) | **P0** (emissions) |
| UA-FSIM-07 | DC-P7 NO/NO₂/N₂O/HCl/Cl₂/HCN/CH₂O NASA-9 cards | card data | Kp(T) vs JANAF; cross-check vs embedded GRI-30 NASA-7 for NO/NO₂/CH₂O (`gri30.rs:12-16`) | P1 |
| UA-FSIM-08 | A declared, non-kitchen stream basis (e.g. `indoor_air_v1` incl. CH₂O, CH₃OH, glutaraldehyde, phenol; `flue_gas_v1` incl. NO, Hg, HCl, SO₂) or a generic `StreamBasis` constructor from a species list | adapter (touches fs-ports v0 public API) | `fs-airflow::compartment` species transport with an analytic well-mixed box oracle C(t)=G/Q(1−e^(−Qt/V)) | **P0** (prep room) — proposal only |
| UA-FSIM-09 | DC-P8 embalming-chemical physical data (Henry, Antoine, ρ) | card data | Antoine law reproduces NIST VP; Henry partial pressure over 37% formalin (`solution.rs:1178`) | P0 |
| UA-FSIM-10 | DC-P9 KOH/K⁺ and caustic solution Surface2D | card data | acid/base closure pH of 1 m KOH; surface interpolation test (`acid_base.rs`; manifest v9) | P1 |
| UA-FSIM-11 | DC-P10 stone packs | card data | cantilevered tablet under self-weight vs beam theory in fs-solid; brittle onset (`brittle.rs`) | P1 |
| UA-FSIM-12 | DC-P11 C83600/C22000 copper alloys | card data | conduction slab known-answer | P2 |
| UA-FSIM-13 | DC-P12 measured soil dielectric/conductivity packs | card data | `plane_wave` normal-incidence reflection vs analytic r=(Y_i−Y_t)/(Y_i+Y_t) (`plane_wave.rs:15-16`) and `layers` slab (`layers.rs`) | P1 — exception to forestry ADR-FSIM-04 (consumer exists) |
| UA-FSIM-14 | DC-P14 implant alloys incl. solidus/liquidus | card data | query test (solidus > 1,250 K) | P2 |
| UA-FSIM-15 | DC-P15 lithium thermochem | card data | ΔfH/S known-answer query test; gas-phase Li(g)/LiOH(g) speciation via `equilibrium/composition.rs` (condensed Li₂O refused) | P3 |
| UA-FSIM-16 | DC-P16 corrugated board + wood virgin→char cards | card data + oracle for existing leaf law | `fs-thermal` pyrolysis slab char-front oracle (`pyrolysis.rs:1-26`); `WoodMoistureLaw` EMC known answer (`wood_moisture.rs:142`) | P1 — **shared with forestry UA-FSIM-7** |
| UA-FSIM-17 | DC-P17 casket sheet steel | card data | plate bending known answer in fs-plate | P3 |
| UA-FSIM-18 | Oracle test: body-cooling (Marshall–Hoare-type data) on fs-conduction transient with a DC-P1/P2 card | oracle test for existing leaf law | measured cooling curves (licence permitting) | P2 |
| UA-FSIM-19 | **Schema**: population-variability uncertainty distinct from measurement uncertainty (CV + family, percentiles) | schema (pack v8 → v9) | — (`lib.rs:940-963`) | shared with forestry S-3 / UA-FSIM-10 |
| UA-FSIM-20 | **Schema**: categorical claims (soil texture, ASTM refractory class, vault class) | schema | — | shared with forestry S-4 / UA-FSIM-11 |
| UA-FSIM-21 | **Tooling**: compile a **restricted-redistribution** private corpus (flag carried into packs and store; export refused) instead of `redistribution_refused` | tooling (`matdb_pack.rs:1221-1229`) | — | P1 — mining FD-FSIM-01 asked for "sealed private corpus" support |
| UA-FSIM-22 | **Tooling**: `matdb-catalog --root <dir>` (today hard-wired to seed-v1, `catalog.rs:365`) and a pack-id prefix registry (`fdeath-`, `fchem-`, `fforest-`…) to pre-empt `DuplicatePack` | tooling | — | P2 — shared with refining |
| UA-FSIM-23 | **Deferred law (post Component v1)**: aerobic composting kinetics card family on fs-porous with an O₂ state mass | new law | — | P3 — downstream first |
| UA-FSIM-24 | **Deferred law (post v1)**: an atmospheric plume screen (Briggs rise + Gaussian, Pasquill–Gifford/AERMOD-style) as an fs-atmo Component with an AERSCREEN oracle | new law | — | P3 — downstream first |

Not asked (stays downstream by ruling): decomposition kinetics, cooling correlations, emission factors, process recipes, regulatory limits, product catalogs, soil van Genuchten classes, economics.

### 5.4 Downstream corpus design (INFERENCE, aligned with forestry §32.5–32.11)

| Element | Design |
|---|---|
| Location | `franken_deathcare/data/matdb/fdeath-v1/<pack-id>/{manifest.tsv, properties.tsv|constitutive.tsv}`; pack ids prefixed `fdeath-` |
| Format | genuine `frankensim.matdb-manifest.v3` (typed axes) TSV; `material-tsv-v1` for properties, `constitutive-v1` for fitted laws (law ids `fdeath-*`); compiled by pinned `xtask matdb-pack` with absolute paths (`matdb_pack.rs:1029`) in a separate clone with `CARGO_TARGET_DIR` outside FrankenSim |
| Pinning | `xtask cards sync --pin <rev>` reading `git show <rev>:data/matdb/...`; cache `corpus/fsim-seed-v1/<rev>/` and `corpus/fsim-kitchen-v1/<rev>/` with BLAKE3 + blob id; offline gate on every PR (forestry GATE-CARD-01a analogue) |
| Sealing | own sealed digest over cache + `fdeath-` packs (pattern of `seal_corpus`, `fs-matdb-store/src/lib.rs:1198`); episodes record the digest |
| Restricted data | client/vendor/test-report data that cannot be `permitted`: separate private tree, never compiled by stock xtask until UA-FSIM-21; JSON claims mirror with the same field set and a `restricted` flag (OPEN-DC-5) |
| Evidence cap | biological, emission-factor and recipe cards ≤ Estimated; Validated only via an `fs-vvreg`-style registry row naming a dataset and regime |
| Refusal codes (proposal) | `FDEATH-REF-6xx`: CardPinMismatch, CardBasisUnmapped, CardIncompleteForLaw, SurfaceOutsideValidity, SurfaceProvenanceMismatch, UpstreamCardNotLanded, RestrictedCardExported, RegulatoryClaimRefused (any output phrased as permit/OSHA/FTC compliance) |

### 5.5 Worker studies and reduced surfaces (proposal; forestry FMT-SURF-1 shape)

| Study | Carriers (FACT anchors §4) | Inputs | Output surfaces (each ≤ Estimated) | Gym use |
|---|---|---|---|---|
| WS-RETORT | fs-conduction layered/radial + transient + gray-diffuse enclosure; fs-gas burner equilibrium + isobaric reactor (GRI-30); fs-thermal pyrolysis slab; Choi–Okos | DC-P1/P3/P5/P16 cards; burner rating; hearth start T; body mass × fat fraction × container | primary/secondary T(t), fuel per case, cycle time, cool-down time, afterburner exit CO/NO vs (T, τ, O₂) | crematory scheduling, fuel cost, opacity-risk flags |
| WS-COOLER | Choi–Okos + fs-conduction transient/lumped + fs-convection natural-convection cards + kitchen walk-in coil + Gosney–Olama door + fs-multiphase cycle | body mass, wrap, tray, cooler setpoint, door openings/h, ambient | core-T(t) to 4 °C, cooler load & kWh/day, excursion probability | capacity, energy, compliance excursions |
| WS-PREP | fs-airflow compartment (after UA-FSIM-08) or downstream box model; hood capture | room V, ACH, downdraft table, emission rate per case | 8-h TWA, 15-min peak vs ACH/emission | OSHA exposure screening (never certification) |
| WS-AH | fs-multiphase vessel + IF97 + acid/base | load mass, water mass, KOH %, setpoint T/P | heat-up time, energy per case, cool-down | aquamation economics |
| WS-NOR | fs-porous slab/cylinder + Rosso-type downstream card | bed composition, moisture, aeration, ambient | T profile, days ≥55 °C, mass loss | NOR vessel throughput |
| WS-VAULT | fs-mbd-material hydrostatic | vault/casket material cards + geometry, soil cover, water-table level | uplift safety factor vs water level | flood-risk interments |
| WS-GPR | fs-em plane_wave layers | soil εᵣ/σ (DC-P12), depths, frequency band | reflection amplitude vs moisture/frequency/depth | survey VOI |
| WS-MONUMENT | fs-mbd rigid block + contact (or fs-frame for mausoleum) | stone cards (DC-P10), base geometry, Kanai–Tajimi ensemble | overturning probability vs PGA | maintenance & insurance |

Budget rule (FACT, RULE 1.1 via `kitchen-claims.json`): each study run ≤16 GiB, ≤8 cores, ≤3,600 s. INFERENCE: WS-RETORT at 5 masses × 4 fat fractions × 3 containers × 3 start temperatures = 180 grid runs + 18 held-out; at ~10 s/run ≈ 33 min per pin.

---

## 6. What FrankenSim cannot do for deathcare (honest gaps) and fallbacks

| Gap | Evidence (FACT) | Fallback (INFERENCE / HYPOTHESIS) |
|---|---|---|
| Combustion of human remains (fat pool fire, char oxidation, bone calcination, flame–solid coupling) | pyrolysis "does not model pore gas transport, oxidation, cracking, flame chemistry" (`pyrolysis.rs:16-19`); GRI "is not a soot model or a wood … volatile mechanism" (`gri30.rs:21-24`) | downstream reduced energy-balance retort model (water evaporation + staged volatile release with fitted rates) calibrated on crematory logs; **reference class** of cycle time/fuel by body-mass decile; Oracle: NIST FDS (public domain) for chamber CFD studies |
| Soot/PM, opacity | no soot model anywhere (`gri30.rs:21-24`) | emission-factor cards per case; opacity as event probability vs fat fraction & afterburner T |
| PCDD/F formation (de novo 250–450 °C) | 0 hits for dioxin/furan | emission-factor cards (TEQ/case) by abatement type; permit test reports as reference class |
| Hg partitioning & abatement | no Hg anywhere | mass balance: 100% of amalgam Hg volatilised [U]; per-case Hg from amalgam-count distribution; abatement efficiency cards; UA-FSIM-06 for thermochem |
| Plume dispersion, odour, permitting screens | fs-atmo has no dispersion (`fs-atmo/src/lib.rs` scope) | Oracle: EPA AERSCREEN/AERMOD out-of-process (public domain); store results as surfaces |
| Groundwater/unsaturated flow, contaminant transport from graves | no Richards; mining FD-FSIM-03 open | Oracle: USGS MODFLOW/MT3D-USGS (public domain); correlation cards for setbacks |
| Settlement, consolidation, slope, bearing | fs-solid J2 only; Mohr–Coulomb absent (mining FD-FSIM-02) | downstream correlation cards (settlement vs backfill type/compaction); reference class from maintenance records |
| GPR time domain, B-scans, migration | fs-em plane wave is monochromatic, normal stack only | Oracle: gprMax (GPL-3.0; subprocess only, licence isolated); VOI on survey choice with fs-voi analogue |
| Photogrammetry/SfM, LAS/LAZ | none | Oracle: OpenDroneMap/COLMAP; fs-asbuilt pattern for registration with datums |
| Vehicle dynamics, drive cycles, HVAC | none; `fs-vessel` is a pitcher | downstream road-load model with EPA A/B/C coefficients; fs-phs battery pattern for EV |
| Stone/bronze weathering kinetics, freeze–thaw, salt damage | only equilibrium carbonate stoichiometry; no electrode kinetics | damage-function cards (NAPAP-type) ≤ Estimated |
| Decomposition, putrefaction gases, autolysis | none (kitchen kinetics are cooking/food-safety) | ADD/TBS correlation cards; Arrhenius/Q₁₀ index probe pattern (§4.3) |
| Aquamation digestion & effluent chemistry | ideal acid/base only; no saponification | fitted digestion-time cards; effluent reference class |
| NOR aerobic kinetics | fs-porous state lacks O₂ | downstream 0-D/1-D compost model; UA-FSIM-23 deferred |
| Regulatory conformance (EPA/state air, OSHA, FTC Funeral Rule, cemetery boards) | doctrine forbids certification claims (`burner.rs:56-61`; kitchen plan `:740-744`) | downstream rule cards; outputs carry `NoRegulatoryCertification` |
| Validation above Estimated | no L3+ capability; matdb 97.2% unstated → NoClaim | fs-vvreg-style registry of crematory/cooler datasets; calibration windows; e-process drift monitors |
| Determinism across ISA | composes by weakest crate ceiling (`kitchen-claims.json`) | quantised integer surfaces at the airlock (kitchen two-plane) |

---

## 7. Uncertainty register and OPEN items

| ID | Item | Why it matters |
|---|---|---|
| OPEN-DC-0 | `franken_deathcare/deep_research_prompt.md` is **byte-identical** to `franken_waste_management/deep_research_prompt.md` (FACT, `cmp`), i.e. a waste-management prompt; only `deep-research-results-chatgpt.md` is deathcare | provenance hygiene for the planning corpus |
| OPEN-DC-1 | asupersync version franken_deathcare will pin vs FrankenSim's path 0.7.0 / fsqlite's registry 0.6.2 | decides whether GATE-FSIM-RECONV is even reachable |
| OPEN-DC-2 | whether FrankenSim would host a `deathcare-v1` sibling corpus (kitchen precedent) | changes placement of recipe/process cards |
| OPEN-DC-3 | owner reading on human body-composition reference cards upstream | DC-P1/UA-FSIM-02 |
| OPEN-DC-4 | a shared `soil-v1` downstream corpus across forestry, mining, pipelines, deathcare | avoids four soil corpora |
| OPEN-DC-5 | private/restricted corpus mechanics before UA-FSIM-21 lands | client crematory and cemetery data |
| OPEN-DC-6 | IT'IS, NIST WebBook (SRD 69), ICRP licence compatibility with `redistribution permitted` | DC-P1/P2/P8 |
| OPEN-DC-7 | whether the worker can be built at all on this host (FrankenSim requires sibling checkouts of asupersync, frankensqlite, frankenscipy, franken_numpy, franken_networkx, frankentorch: 47 `../../../` path deps) | WS-* feasibility |
| U-1 | All deathcare engineering numbers in §4–§5 marked [U] are memory-level literature values; each needs page-cited transcription before entering any card | honesty doctrine |
| U-2 | Family counts in §3.7 come from a name-regex classifier; "other" (183) hides some relevant packs | inventory |
| U-3 | Dependency closures exclude optional deps but include default features only for `[dependencies]` sections parsed by a simple script; `fs-airflow`'s default feature `coupled-networks` pulls fs-couple/fs-lbm/fs-material (FACT `crates/fs-airflow/Cargo.toml` features), so its real default closure is large | posture decisions |
| U-4 | I did not run any FrankenSim test; "unreg" carriers may contain never-compiled paths from before 2026-11-09 (pipelines R1 §F.3) | trust only after the worker's own test run |

---

## 8. File path index

**FrankenSim (`/Users/jemanuel/projects/frankensim`, @`1db0c116`):**
`README.md`; `AGENTS.md`; `Cargo.toml`; `Cargo.lock`; `rust-toolchain.toml`; `capability-maturity.json`; `suite-receipt.json`; `spine-e2e-summary.json`; `schema-policy.json`; `enumeration-ratchet.json`; `kitchen-claims.json`; `COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md`; `COMPREHENSIVE_PLAN_FOR_COMMERCIAL_KITCHEN_DIGITAL_TWINS.md`; `COMPREHENSIVE_BRIDGE_PLAN_FOR_FRANKENSIM.md`; `docs/MATERIAL_PROPERTY_TAXONOMY.md`; `docs/FRANKENTEXTILES_INTEGRATION.md`; `docs/MATERIAL_HYDROSTATICS.md`;
`crates/fs-matdb/src/{lib,cards,pack,material_pack,model_pack,interface_pack,species_pack,query}.rs`; `crates/fs-matdb-store/{Cargo.toml,src/lib.rs}`; `xtask/src/matdb_pack.rs`; `xtask/src/matdb_pack/catalog.rs`; `xtask/tests/`;
`data/matdb/seed-v1/` (e.g. `morgan-superwool-plus-128-2025/`, `quikrete-5000-concrete-1007-2022/`, `granite-jining-chen-yin-2024/`, `cherry-black-fpl-gtr282/`, `tissue-density-stated-plos-pcbi1004907/`, `README.md`); `data/matdb/kitchen-v1/{foods,kinetics,surfaces,refrigerants,gases,oils,dielectrics}/`;
`crates/fs-thermochem/src/{caloric/proximate.rs,kinetics/gri30.rs,kinetics/gri30/data.rs,equilibrium.rs,equilibrium/composition.rs,solution.rs,stoichiometry/minerals.rs,stoichiometry/thermodynamics/{acid_base.rs,gas_liquid.rs,acid_base/precipitation.rs},decay.rs}`;
`crates/fs-gas/src/{burner.rs,chemistry.rs,chemistry/isobaric.rs,multicomponent/compartment.rs}`;
`crates/fs-conduction/src/{transient.rs,layered.rs,layered/radial.rs,lumped.rs,reduced_slab.rs,radiation.rs,component/enthalpy.rs,component/lethality_probe.rs}`;
`crates/fs-thermal/src/{diffusion.rs,enthalpy/pyrolysis.rs}`; `crates/fs-convection/src/{lib.rs,fire.rs}`;
`crates/fs-airflow/src/{compartment.rs,opening.rs,hood_plume.rs,hood_component.rs,wbgt.rs,stratified.rs}`; `crates/fs-airflow/Cargo.toml`;
`crates/fs-multiphase/src/{cycle.rs,vessel.rs}`; `crates/fs-porous/{CONTRACT.md,src/lib.rs,src/solver1d.rs,src/component.rs}`;
`crates/fs-atmo/src/lib.rs`; `crates/fs-em/src/{plane_wave.rs,plane_wave/layers.rs}`; `crates/fs-asbuilt/src/lib.rs`; `crates/fs-rep-voxel/src/cloud.rs`;
`crates/fs-frame/src/lib.rs`; `crates/fs-material/src/{brittle.rs,wood_moisture.rs}`; `crates/fs-mbd-material/src/hydrostatic.rs`; `crates/fs-tribo/src/lib.rs`; `crates/fs-phs/src/circuit/battery.rs`; `crates/fs-nuclear/src/lib.rs`;
`crates/fs-scenario/src/{scenario.rs,ensemble.rs,kitchen.rs}`; `crates/fs-ports/{CONTRACT.md,src/component.rs}`; `crates/fs-evidence/src/{color.rs,lib.rs}`; `crates/fs-{eproc,voi,robust,uq,rand,plan,opt,ledger,casebook,govern,vvreg,schedule-e2e,tropical}/src/lib.rs`; `crates/fs-cli/src/lib.rs`.

**Siblings:** `/Users/jemanuel/projects/franken_mining/{COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md,franken-stack.lock,registries/lifts.toml}`; `/Users/jemanuel/projects/franken_forestry/{COMPREHENSIVE_PLAN_FOR_FRANKEN_FORESTRY.md,planning/research/R3_frankensim_and_materials_database.md}`; `/Users/jemanuel/projects/franken_oil_refining/planning/research/R1_frankensim_and_matdb_survey.md`; `/Users/jemanuel/projects/franken_pipelines/planning/research/R1_frankensim_and_matdb.md`.

**This project:** `/Users/jemanuel/projects/franken_deathcare/{deep-research-results-chatgpt.md,deep_research_prompt.md}`; output `/Users/jemanuel/projects/franken_deathcare/planning/research/R3_frankensim_matdb_for_deathcare.md`.

**Read-only helper scripts (scratch, not project files):** `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-deathcare/efeb6a55-a7a1-40e3-9e2e-0ea3aab1c158/scratchpad/scripts/census.py`, `…/closure.py`, `…/closure_default.py`, `…/family.py`; pack list `…/scratchpad/packs.tsv`.
