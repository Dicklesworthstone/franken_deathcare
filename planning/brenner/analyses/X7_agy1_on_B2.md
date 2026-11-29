# X7 — Cross-Examination of B2 (`analyses/B2_world_twin_demand.md`)

| Field | Value |
|---|---|
| Attacker / Target | Pane `agy_1` (Gemini) attacking `analyses/B2_world_twin_demand.md` (pane `cc_2`, Claude; 6 beads `bb-xwj`..`bb-rfa`) |
| Session / Workspace | `RS-20261128-how-should-frankendeathcare-be` · `/Users/jemanuel/projects/franken_deathcare/planning/brenner` |
| Operators | `† Theory-Kill`, `✂ Exclusion-Test`, `⊘ Level-Split`, `⊞ Scale-Check` |
| Inputs checked | `B2` (full); all 6 `deliverables/scripts/b2_*.py` read in full, SHA-256 verified, re-run via `python3 -I` (exit 0); `MO-X-cross-exam.md`; `question_of_record.md`; `MOR_CASE.md`; `R1:1098-1114`; `R6_public_data_catalog.csv` (143 rows); `fmine-claim/src/lib.rs:45-70, 236-262`; `franken_mining` plan `:680-696`; `franken_forestry` plan `:5705-5730`; `B1`, `B3`–`B7` seam anchors. Read-only siblings; no cargo; no deletions. |
| Live repo drift | `franken_mining` HEAD moved to `11c5ca27a1dc` (2026-11-28 15:27 −0500) past B2's `c3ca2af88258`; `fmine-claim/src/lib.rs:45-70, 236-262` unchanged. |

---

## 0. Verdict (one screen)

B2's epistemic core holds: killing numeric imputation over 187,289 unattributed cemetery points (`H-B2-F` KILL, `KILL-B2-NUMBERS`), rejecting mining's world model (`H-B2-A`), downgrading a national ABM (`H-B2-B`) and aggregate-only location state (`H-B2-C`) via `X-B2-2`, adding basis/vintage + temporal support + deathcare spatial supports to `Claim`, separating `DecedentKey` from provider `CaseId`, and flagging channel-decomposed preneed lag (`X-B2-6`).

Seven concrete failures require amending `H-B2-D`, `H-B2-E`, and B2's gates/schemas before synthesis:

1. **`GATE-DEMAND-01` triple collapse (`†`, `⊞`).** Scheduled at `M3 → M6` (13–26 wk), yet reads at **52 and 78 weeks** with an 8-week lag (`60–86 wk ≈ M14–M20`; M6 has ≤ 18 resolved weeks). Worse, `b2_mix_and_gates.py:45` omits serial autocorrelation (`ρ_time = 0`) across 7-of-8-week overlapping windows: at modest AR(1) `φ = 0.5`, 52-wk power collapses **`0.86` → `0.47`** (needing **156 wk = 3 yr**; at `φ = 0.7`, power = **`0.31`**). And `phi(delta/se - 1.645)` tests `> 0%`, whereas B2's literal `≥ 10%` rule passes with probability `0.50` at true 10% gain.
2. **`X-B2-3` ("2.1% cluster robustness") is a 58.8%-monopoly artifact + outside-option tautology, and `GATE-SPAWN-01` fails B2's own Huff homes (`⊘`, `✂`).** `b2_huff_sensitivity.py:20-21` puts 12/20 homes (**58.8% share**, not FS-1's 25%) in the cluster. On B2's own grid, a 25% cluster (`5/20`) swings **`8.0%`**, and spatially concentrated 25% clusters swing **`25.3%` (inner-metro)** and **`17.4%` (outer-ring)** — worse than single homes. Line 56 hardcodes uniform outside-option scaling by tautology; a constant-utility outside option shifts home retention unevenly (`0.802–0.876`). Meanwhile B2's own Huff homes run `399.6–585.8` cases/yr — **100% fail `GATE-SPAWN-01`'s `[150, 300]` band**, which conflates corporate means (`187–268`) with site bounds.
3. **`X-B2-4`'s "98 vs 12" measures oracle VOPI, not realizable belief value (`⊘`).** `b2_space_register.py:57-58` gives the section-belief agent oracle knowledge of which 10 sections are bad before probing. Without an observable section-era covariate (missing from `SpaceId`/`Section`), an optimal 2-stage explorer over 100 sections (`p_bad = 8.0%`, `p_good = 0.22%`, 10% budget = `1,222` probes) peaks at `m = 6` probes/section and finds **`E[found] = 42.9 / 122`**.
4. **`X-B2-1` routing omits 3.34× of stored pairs, Lane T has 0% of Canada, and FS-3 hides `26.45 GiB` (`⊞`, `✂`).** `b2_fermi.py:77` times `256.7 M` pairs, omitting `630.9 M` `≤ 60-min` isochrone pairs (`857.6 M` total) + OSRM CH build cost. `Lane T` (`B2:323`) uses US-only TIGER/Line 2026 (`0%` of Canada's 57,936 DAs); `Site × CBSA` crosses US+CA sites with 935 US-only CBSAs (`0` Canadian CMAs). `B2:428` switches to `0.41 GiB/world`, hiding **`26.45 GiB`** at `W = 64`.
5. **Four-way `INV-DC-LANE` breach inside `B2:298-299, 396` (`†`, `✂`).** `B2:299` puts **IL IDFPR** (`R6 CSV 3.06`, `E347`: **ODbL**) in non-ODbL operators; `B2:298` puts **THC** (`4.14`, T1) in ODbL and raw **FGDL** (`4.15`, T2 with Find-a-Grave fields, `E353`) in ODbL; `B2:396` joins ODbL *"by `osm_id` only"*, breaking 187k NSD sites and 300k Block Groups (no `osm_id`) or leaking `osm_id` into T0.
6. **`DecedentKey` contradiction & ≥ 6 omitted Reserved Acts (`†`, B2↔B3↔B6↔B7).** `B2:176-177` requires `DecedentKey` to cross competing operators, yet `B2:243` salts it with `tenant_salt`. `B2:267` leaves both `TokenScan` fields `Option` (invalid inline Rust + weak `INV-DC-CUST-2`). `B2:255-261` flattens `Recorded`/`Simulated`/`HumanAct` and omits `Disinterment` (unguarded on `B2:219`), `PreneedContractExecuted`, `EdrsFiled`, `Override`, embalming auth (`Refrig::Embalmed`), and refund/attestation/posting approvals.
7. **M0 national-atlas phasing & 3-crate split collide with B1 and B5 (`✂`, `⊞`).** Full M0 `fdcare-atlas` (OSRM + TIGER + 210k sites) + `fdcare-demand` (3 of 12 crates) conflicts with B1's closed 12-crate map (`B1:376-398`) and B5's `H-B5-B` DOWNGRADE (M0–M1 is TX wedge + Day-1 vintage snapshotter + tabular T0/T1 skeleton; continental OSRM is M2+).

---

## 1. Locator audit

Twenty load-bearing FACT claims audited against primary files, `MOR_CASE.md`, `R6_public_data_catalog.csv`, and re-run probe scripts.

| # | B2 claim & locator | Source / command checked | Status | Finding |
|---|---|---|---|---|
| 1 | `B2:9`: 6 probe SHA-256 prefixes (`298a31130018`, `37b115cd9208`, `8f492f608643`, `847de36397ff`, `c72ca54b0d44`, `224b306a4098`) | `shasum -a 256 deliverables/scripts/b2_*.py` + `python3 -I` runs | **VERIFIED** | All 6 hashes match; all 6 exit 0 and reproduce every quoted number. |
| 2 | `B2:17, 97-98`: `fmine-claim` `SpatialSupport` (6 variants, no temporal support), `AdditivityClass`, `Claim` | `fmine-claim/src/lib.rs:45-70, 236-262` | **VERIFIED** | Exact lines/variants confirmed (`franken_mining` HEAD now `11c5ca27a1dc`). |
| 3 | `B2:97`: mining plan sketch has `Spatial × Temporal` (`:684`) | `franken_mining/COMPREHENSIVE_PLAN…md:684-685` | **VERIFIED** | Exact match. |
| 4 | `B2:99-100`: `R1:1104` custody conservation; forestry `F-11`/`F-12` (`:5714-5716`) | `R1:1104`; `franken_forestry` plan `:5714-5716` | **VERIFIED** | Exact quotes confirmed. |
| 5 | `X-B2-1` (`B2:87, 327-331, 424-428`): routing `0.07–0.71 core-h`; `≤ 5.7 GiB`; `9.3 GiB`; `0.41 GiB/world` FS-3 | `b2_fermi.py:60-78, 120-128` (re-run) | **VERIFIED (math) / WRONG (coverage)** | Omits `630.9 M` isochrone pairs (3.34×) + OSRM CH build; crosses CA sites with US-only CBSAs; hides `26.45 GiB` FS-3 at `W=64` (§3.4). |
| 6 | `X-B2-2` (`B2:88, 99, 115`): S0/S1/S2 identical daily aggregates; S1 30 h breach; S2 swap | `b2_custody_counterexample.py` (re-run) | **VERIFIED** | Exact counterexample holds cleanly. |
| 7 | `X-B2-3` (`B2:48, 89, 348`): Huff single-home median `17.8%`, cluster `2.1%`, uniform outside shift | `b2_huff_sensitivity.py:20-21, 55-60` (re-run) | **VERIFIED (math) / WRONG (inference)** | Cluster is 12/20 homes (**58.8%**); real 25% clusters swing `8.0–25.3%`. Line 56 hardcodes uniform outside scaling by tautology (§3.2). |
| 8 | `X-B2-4` (`B2:90, 123, 136`): FS-2 `12,222` avail, `122` phantoms, section belief `98 vs 12` | `b2_space_register.py:46-63` (re-run) | **VERIFIED (math) / WRONG (inference)** | `98` assumes oracle knowledge of the 10 bad sections (`:57-58`); non-oracle adaptive search peaks at `42.9/122` (§3.3). |
| 9 | `X-B2-5` (`B2:54, 91, 141`): status `≤ 4.2%`, inventory `0%`, TX `6.9%`, R6 CSV `60` site rows (`3` status) | `b2_coverage_census.py` + `R6_public_data_catalog.csv` | **PARTLY WRONG (minor bug)** | Upper bounds reproduce; CSV keyword filter `:51` misses row `4.15` (FGDL `OPERATING`) even though `:23` counts FGDL's `3,880` rows in `7,795`. |
| 10 | `X-B2-6` (`B2:63, 66, 92`): SCI Direct `98.6%`, `25.5%` share, CANA `1.40 pp/yr`, book lag `57.5%` | `b2_mix_and_gates.py:19-39` + `E205`, `E208–E210`, `E238` | **VERIFIED** | Exact inputs and arithmetic confirmed. |
| 11 | `X-B2-7` (`B2:93, 348, 445-457`): nowcast power `0.61/0.86/0.95`; Erlang-B `22/30/38`; binomial tails | `b2_mix_and_gates.py:41-90` (re-run) | **VERIFIED (math) / WRONG (nowcast model & clock)** | Erlang-B and audit/coverage tails verified. Nowcast `:45` omits serial autocorrelation (`ρ_time = 0`) and tests `> 0%` not `≥ 10%`; M3→M6 contradicts `52/78 wk` + 8-wk lag (§3.1). |
| 12 | `B2:298`: *"Polygons (ODbL layer): OSM, plus THC and FGDL"* | `E353` (`MOR:592`); `R6 CSV` rows `4.14`, `4.15` | **WRONG** | `4.14` THC is `T1` (non-ODbL); `4.15` FGDL is `T2` with Find-a-Grave fields (`E353`: *"drop them"*), NOT ODbL (§3.5). |
| 13 | `B2:299`: *"Operators: NY DOS, IL IDFPR..."* (non-ODbL) | `E347` (`MOR:586`); `R6 CSV` row `3.06` | **WRONG** | `3.06` IL IDFPR is **`T1-SA` / `ODbL`** — breaches `INV-DC-LANE` (§3.5). |
| 14 | `B2:323`: `Lane T` over TIGER/Line 2026 for US + Canada twin | `E354` (`MOR:593`); `R6 CSV` row `4.17` | **WRONG (incomplete)** | TIGER/Line 2026 covers US only — **0%** of Canada's 57,936 DAs and 4,835+ sites (§3.4). |
| 15 | `B2:396`: *"ODbL store ... joined by `osm_id` only"* | `E330–E332`, `E354` (`MOR:569-571`) | **WRONG** | 187k NSD sites and 300k BGs lack `osm_id`; storing `osm_id` in T0 violates `INV-DC-LANE` (§3.5). |
| 16 | `B2:176-177` vs `B2:243`: `DecedentKey` crosses operators vs `HMAC(tenant_salt, intake_nonce)` | Direct read (`B2:176-177, 243`) | **WRONG (self-contradiction)** | Tenant-salted keys cannot cross distinct operators (§3.6). |
| 17 | `B2:349, 470`: WONDER suppression `0–9` vs `1–9` (Digest correction 13) | `MOR_CASE.md:782` | **VERIFIED** | Fail-closed `[0, 9]` matches correction 13. |
| 18 | `B2:481`: NCHS VSRR archived 2026-11-18 (`E323`) | `MOR_CASE.md:562` | **VERIFIED** | Exact date confirmed. |
| 19 | `B2:320, 476`: US BG / CA DA / CBSA / county counts | Marked `[U]` in `OPEN-B2-7` | **VERIFIED** | Honestly labeled `[U]` pending ingest. |
| 20 | `B2:151, 341`: StatCan `17-10-0162` CD projections; CD deaths unevidenced | `MOR_CASE.md:565` (`E326`) | **VERIFIED** | Consistent with E326. |

---

## 2. Failed attacks (stated plainly)

1. **Resurrecting `H-B2-A` (mining world model rename):** Failed. `fmine-claim/src/lib.rs:45-70, 236-242` lacks temporal and deathcare supports; `X-B2-2` proves `R1:1104` count conservation passes both a 30 h breach and a dual-ID swap.
2. **Resurrecting `H-B2-B` (national ABM), `H-B2-C` (aggregate-only), or `H-B2-F` (impute all 187k sites):** Failed. `X-B2-5` (`0%` volume/inventory, `≤ 4.2%` status) kills ABM identifiability and `H-B2-F` under `G-EXEC` (`E021`); `X-B2-2` kills location-scale aggregates.
3. **Attacking `X-B2-6` (preneed channel lag) or `X-B2-7` Erlang-B / binomial tails:** Failed. SCI Direct `98.6%` (`25.5%` share), `57.5%` book-lag check, Erlang-B `B(10,18)=0.0071` (`22/30/38` slots), `57/60` audit power, and `45..57/64` coverage intervals all reproduce identically.

---

## 3. Attacks that land

### 3.1 `GATE-DEMAND-01` fails on calendar clock, zero autocorrelation, and test statistic (`† Theory-Kill`, `⊞ Scale-Check`)

**Target (`B2:93, 343, 446-450`).** Scheduled `M3 → M6`, scores weekly state nowcasts at `vintage + 8 weeks`, demands `≥ 10%` WIS reduction, and quotes power `0.61 / 0.86 / 0.95` at `26 / 52 / 78` weeks (`b2_mix_and_gates.py:43-48`).

**Refutations.**
1. **Calendar-clock impossibility (`⊞`).** `52 + 8 = 60 wk (~M14)` from Day 1 (or `~M17` if registration starts at M3); `78 + 8 = 86 wk (~M20)`. At `M6` (26 wk), even Day-1 snapshotting yields ≤ `18` resolved weeks.
2. **Zero-autocorrelation (`ρ_time = 0`) bug (`†`).** `b2_mix_and_gates.py:45` computes `n_eff = weeks * J / (1 + (J - 1) * rho)`, adjusting for cross-state correlation (`rho = 0.3`) while treating consecutive weeks as i.i.d. Yet 8-week-horizon nowcasts overlap by **7 of 8 weeks** (MA(7)/AR(1) persistence + multi-week respiratory/backlog waves). Under Bartlett's AR(1) factor `(1 + φ)/(1 - φ)`:

| Resolved weeks | `φ = 0.0` (B2 i.i.d.) `n_eff` / power | `φ = 0.5` (modest) `n_eff` / power | `φ = 0.7` (8-wk overlap) `n_eff` / power |
|---|---|---|---|
| **18 wk** (max at M6, Day-1 start) | `57.4` / `0.48` | `19.1` / **`0.23`** | `10.1` / **`0.16`** |
| **26 wk** | `82.9` / `0.61` | `27.6` / **`0.30`** | `14.6` / **`0.20`** |
| **52 wk** (M14 from Day 1) | `165.9` / `0.86` | `55.3` / **`0.47`** | `29.3` / **`0.31`** |
| **78 wk** (M20 from Day 1) | `248.8` / `0.95` | `82.9` / **`0.61`** | `43.9` / **`0.40`** |
| **156 wk** (3 yr) | `497.7` / `1.00` | `165.9` / **`0.86`** | `87.8` / **`0.63`** |

3. **Wrong test statistic (`†`).** `phi(delta/se - 1.645)` tests `H0: gain = 0%` at `α = 0.05` when true gain = 10%. Under `B2:448`'s literal rule (*"≥ 10% WIS reduction"*), a model with true 10% gain passes with probability **`0.50`** for any `n_eff`.

**Plan action:** **AMEND `GATE-DEMAND-01`.** Snapshot WONDER Provisional + StatCan `13-10-0768` from **Day 1** (per B5); move promotion read to **`M14–M18`** (`M3–M6` is plumbing/coverage sanity only); replace `:45` with a **Newey–West / block-bootstrap HAC SE** (block ≥ 8 wk); specify *"95% HAC lower bound > 0% AND point estimate ≥ 10% (powered for ≥ 15–20% true gain)"*.

---

### 3.2 `X-B2-3` is a 58.8%-monopoly artifact + outside-option tautology; `GATE-SPAWN-01` fails B2's own Huff homes (`⊘`, `✂`)

**Target (`B2:48, 89, 348, 460, 503`).** Anchors `BET-B2-2` on `X-B2-3`'s `2.1%` cluster range vs `17.8%` single-home median, claims an outside option shifts all homes identically, and sets `GATE-SPAWN-01` per-location volume to `[150, 300]`.

**Refutations on B2's exact 40×40 grid & LCG coordinates (`b2_huff_sensitivity.py`).**
1. **58.8% monopoly confounding (`✂`).** Lines 20–21 give the operator `12` of `20` homes (`5,715.6 / 9,715.2 = 58.8%` share, NOT FS-1's 25% at `B2:497`) drawn from the same radial law as rivals. Conservation guarantees a spatially symmetric 59% monopoly barely moves. Testing realistic **25% clusters (`5/20` homes)** across `β ∈ {1.5, 2.0, 2.5}` on B2's own grid:
   - `5/20` LCG homes: `2,262.2 / 2,345.1 / 2,443.5` → **`8.0%` range** (4× wider than `2.1%`, above `4.6%` Poisson noise).
   - `5/20` **inner-metro** homes: `2,437.7 / 2,202.4 / 1,946.0` → **`25.3%` range**!
   - `5/20` **outer-ring** homes: `2,173.2 / 2,348.6 / 2,552.3` → **`17.4%` range**!
   - Spatially clustered 25% footprints exhibit `β` sensitivity **matching or exceeding** single homes!
2. **Outside-option tautology (`†`).** Line 56 defines `att0 = (a0 / (1 - a0)) * sum(att)` in every cell, algebraically forcing constant retention `1 - a0 = 0.850` everywhere — then `B2:348` reports uniform scaling as a finding! With a real **constant-utility outside option** (`const_a0 = 0.0316`, same 15.0% overall outside share at `β = 2.0`), per-home retention spans **`0.802–0.876`** (inner-5 `0.863` vs outer-5 `0.823`) — online direct cremation steals disproportionately from sparser outer cells.
3. **`GATE-SPAWN-01` corporate-mean vs site-distribution fallacy (`⊘`).** `B2:460` enforces *"Per-location annual volume falls within `[150, 300]`, the band spanning E362/E338's 187–268."* Those numbers are **portfolio means**, not individual-site bounds. In fact, `b2_huff_sensitivity.py:77-79` itself generates home volumes of **`399.6–585.8` cases/yr** — **100% of B2's own synthetic homes fail `GATE-SPAWN-01`!** *(Also `b2_mix_and_gates.py:54-57`'s `1.2 yr` share-detection clock is a one-sample test against an exact known baseline; a two-sample year-over-year test doubles it to `2.4 yr` before WONDER's 11–13 mo final lag and Beta-binomial overdispersion, `E383`.)*

**Plan action:** **AMEND `BET-B2-2`, `X-B2-3`, `GATE-SPAWN-01`.** Keep `β` family-stacked at cluster support too whenever cluster share < 40% or spatially skewed; model the outside option with constant utility `A_0`; test `GATE-SPAWN-01` on the **cluster mean** (`[150, 300]`) plus an empirical right-skewed site-dispersion check (`E335`, `E345`).

---

### 3.3 `X-B2-4`'s "98 vs 12" measures oracle VOPI, not realizable belief value (`⊘ Level-Split`)

**Target (`B2:90, 136, 509`).** B2 cites `X-B2-4` (*"section-level belief finds 98 of 122 phantoms at 10% effort vs 12 with a flat prior"*) to justify per-space belief state (`BET-B2-3`).

**Refutation.** `b2_space_register.py:57-58` (`min(k, bad) * ph_bad`) gives the agent **100% oracle knowledge of which exact 10 of 100 sections hold 80% of phantoms before spending a single probe**. Without an observable section covariate (absent from `SpaceId`/`Section` at `B2:219, 246, 271-274`), an adaptive 2-stage explorer over 100 sections (`122.2` spaces/section; `p_bad = 8.0%`, `p_good = 0.22%`; 10% budget = `1,222` probes) probing `m` spaces/section then verifying flagged sections gets: `m = 3 → 24.3`, `m = 5 → 37.2`, **`m = 6` (optimum: `600` explore / `622` exploit, `P(hit|bad)=0.39`) → `E[found] = 42.9 / 122.2`**, `m = 10 → 23.3` — less than half of `98`.

**Plan action:** **AMEND `H-B2-D`, `H-B2-E`, `§6.4`.** Relabel `98 vs 12` honestly as **VOPI**, and add observable section risk covariates (`opened_era`, `register_medium`, `map_deed_conflict_flag`, `last_audit_at`) to `Section` so belief updating can approach high lift before M6's `KILL-B2-TRUTHSPLIT`.

---

### 3.4 `X-B2-1` routing undercount, Canada Lane-T blind spot, and FS-3 `26.45 GiB` unit switch (`⊞`, `✂`)

1. **3.34× routing pair omission (`b2_fermi.py:67-78`).** Line 77 times `cand = origins*200 + market_pairs = 256.7 M` pairs (`0.07–0.71 core-h`), omitting the `630.9 M` `≤ 60-min` isochrone pairs stored at `B2:328, 424` (`857.6 M` total = **3.34× larger**) plus multi-hour / high-RAM North America OSRM CH extract/contract preprocessing [U] and the engineering cost of building a continental TIGER router (no speed limits / incomplete turn rules).
2. **Canada unrouted in `Lane T` and missing from `Site × CBSA` (`B2:323, 329`).** US Census TIGER/Line 2026 (`R6 CSV 4.17`, `E354`) covers **0%** of Canada's `57,936` DAs and `4,835+` sites — no StatCan Road Network File (RNF) / NRCan NRN source is cited. Likewise `b2_fermi.py:73` crosses all `210,307` US+CA sites with **935 US-only CBSAs** (`0` Canadian CMAs/CAs).
3. **FS-3 `W = 64` unit switch (`B2:425-428`).** Table `§6.12` prints `× 64` totals for Field (`9.3 GiB`) and FS-1 (`0.83 GiB`), then switches to `0.41 GiB/world` for FS-3 — hiding **`26.45 GiB`** across 64 draws (`2,218,860 × 200 B × 64`).

**Plan action:** **AMEND `§6.6` and `§6.12`.** Add a Canadian OGL-Canada road source (StatCan RNF / NRCan NRN **[U]**) + Canadian CMAs/CAs (or scope `Lane T` explicitly US-only); include isochrone routing + OSRM build cost and defer continental routing to M2 (per B5); state FS-3's `26.45 GiB` (`W=64`) explicitly and mandate cohort/weighted-sample representation.

---

### 3.5 Four-way licensing & `INV-DC-LANE` breach inside `B2:298-299, 396` (`†`, `✂`)

1. **`IL IDFPR` misclassified into T0/T1 operators (`B2:299`).** `E347` (`MOR:586`) and `R6 CSV 3.06` prove IL IDFPR is **`T1-SA` / `ODbL`** — placing it alongside `NY DOS`/`IRS`/`VA` contaminates the clean core.
2. **`THC` misclassified into ODbL (`B2:298`).** `R6 CSV 4.14` (`E353`) is **`T1`** (non-ODbL); putting ~14k TX polygons in ODbL needlessly taints clean T1 data.
3. **Raw `FGDL` admitted to ODbL (`B2:298`).** `R6 CSV 4.15` (`T2`, `E353`) carries **Find-a-Grave fields** (`R6 INFERENCE: drop them`; noted in `b2_coverage_census.py:23` itself) — admitting raw FGDL leaks copyrighted T3 scraped fields.
4. **Broken `osm_id` join key (`B2:396`).** Joining the separate ODbL store *"by `osm_id` only"* fails for 187k NSD sites (`E330`) and 300k Block Groups (neither has `osm_id`) or forces `osm_id` into T0 core records, violating `INV-DC-LANE`.

**Plan action:** **AMEND `§6.5`, `§6.10`, `INV-DC-LANE`.** Move `IL IDFPR` to ODbL; keep `THC` in T0/T1; strip Find-a-Grave fields from `FGDL` at ingest; key `AssetbaseOdbl` exclusively by opaque `SiteId`/`OriginId` (never `osm_id` in T0).

---

### 3.6 `DecedentKey` contradiction, weak `TokenScan`, and ≥ 6 omitted Reserved Acts (`†`, B2↔B3↔B6↔B7)

1. **`DecedentKey` self-contradiction (`B2:176-177` vs `B2:243`).** Amendment 3 requires `DecedentKey` to cross competing operators (funeral home → trade crematory → cemetery), yet `B2:243` defines `HMAC(tenant_salt, intake_nonce)`. Distinct operators have distinct `tenant_salt`s and produce incompatible keys. Split sealer-only `WorldDecedentKey` from `TenantDecedentKey` linked across operators via a signed `TransferReceipt { transfer_id, tag_digest, from_op, to_op }`.
2. **Broken `TokenScan` (`B2:267`).** `pub scan: TokenScan { src: Option<TagDigest>, dst: Option<TagDigest> }` is invalid inline-struct Rust and lets a `Transfer` omit both scans without a compile error despite `INV-DC-CUST-2`. Use a typed enum requiring non-optional `(src, dst)` on transfers.
3. **Reserved-Act omissions (`B2:255-261` vs `B7:328-358`, `B6:258-281`, `B3:602`).** Flattening `Simulated`/`Recorded`/`HumanAct` into `ActRef` weakens `B7:347`'s non-interconvertible `EffectFamily::Agent | Human(HumanActRef)`. Worse, B2's 10 `ReservedAct` variants omit ≥ 6 acts touching B2's own registers: **`Disinterment`** (even unguarded on `B2:219` `SpaceEvent`!), **`PreneedContractExecuted`** (`B7:337`), **`EdrsFiled`** (`B7:338`), **`Override{hold}`** (`B7:339`), **embalming authorization** (`B6:267`, unguarded on `Refrig::Embalmed` at `B2:253`), and **pre-construction attestation / refund / posting / policy-object approvals** (`B6:260, 265, 281`, `B7:336`).

**Plan action:** **AMEND `H-B2-D` and `§6.4`.** Delete B2's duplicate `ReservedAct`/`ActRef` and import B7's canonical `EffectFamily` + `reserved_acts.toml`; separate `WorldDecedentKey` vs `TenantDecedentKey` + `TransferReceipt`; enforce non-optional dual `TagDigest` on transfers.

---

### 3.7 M0 national-atlas breadth trap & 3-crate collision (`✂`, `⊞`; B2↔B1↔B5 seam)

B2 schedules full `fdcare-atlas` (210k sites, OSRM + TIGER, entity resolution, CT/Canada crosswalks) + `fdcare-demand` in **M0** and claims **3 of 12** main crates (`B2:393-399`). This collides directly with B5's `H-B5-B` DOWNGRADE (`B5:22, 71-73`: M0–M1 is `Analog-TX-Cluster-01` + Day-1 mortality vintage snapshotter + tabular T0/T1 skeleton; continental OSRM is M2+) and B1's closed 12-crate map (`B1:376-398` gave B2 1 main crate + out-of-main `fdcare-ingest`, with `BET-B1-2` ≤ 512 MiB).

**Plan action:** **AMEND `H-B2-E` and `§6.10`.** Phase B2 per B5: **M0** = `fdcare-world` + Day-1 WONDER/StatCan vintage snapshotter + tabular T0/T1 node skeleton (inside `fdcare-ingest`); **M1** = TX metro cluster routing/catchment + `GATE-CUSTODY-01` + nowcast registration; **M2–M3** = continental `Lane O`/`Lane T` + mmap-backed `9.3 GiB` demand cube + `GATE-ATLAS-01`. Reconcile crates with B1 (atlas ingest in `fdcare-ingest`; `fdcare-demand` as modules or taking slots freed from `fdcare-cards` + non-runtime `xtask`, per X2).

---

## 4. KILL verdicts: resurrection check

| Hypothesis | Bead | B2 verdict | Check | Disposition |
|---|---|---|---|---|
| **H-B2-F** Fully attributed national graph | `bb-rfa` | **KILL as stated** | `X-B2-5` (`≤ 4.2%` status, `0%` inventory/volume/trusts) + `G-EXEC` (`E021`). Registry graph with knowledge states + `atlas gaps` captures every honest national capability. | **UPHOLD** |

Downgrades: **UPHOLD** `H-B2-A` (`bb-xwj`), `H-B2-B` (`bb-2zj`), and `H-B2-C` (`bb-mra`) — all three stand on primary code (`fmine-claim:45-70, 236-242`), `X-B2-2`, and `X-B2-5`.

---

## 5. Integration seams across B1–B7

| Seam (`MO-X-cross-exam.md:31-53`) | Conflict / alignment with B2 | Adjudication |
|---|---|---|
| **National twin timing & memory (B2↔B5↔B1)** | B2 schedules full `fdcare-atlas` (OSRM + TIGER) in M0 (`~15 GiB` + `26.45 GiB` FS-3 `W=64`); B5 defers continental GIS/OSRM out of M0–M1 (`B5:22, 73`); B1 caps RAM at `≤ 512 MiB` (`B1:556`). | **B5 wins M0–M1 phasing; B2 wins M2+ data model (amended).** M0–M1 = `fdcare-world` + Day-1 vintage snapshotter + tabular T0/T1 skeleton; M2+ = continental routing + mmap field + sampled/cohort FS-3. |
| **Reserved acts & Human gates (B2↔B3↔B6↔B7)** | `B2:255-261` has 10 `ReservedAct` variants + flat `ActRef` vs `B7:328-358` (14+ `HumanActs`, `EffectFamily`), `B6:258-281` (24-class L2), `B3:602` (13 `GateKind`). | **B7 + B6 win.** B2 imports B7's `EffectFamily`/`reserved_acts.toml`, closing all ≥ 6 omitted acts (§3.6). |
| **Wedge size & share power (B2↔B5↔B3)** | B2 sizes FS-1 at 12 homes (25% share) and tests Huff at 58.8%; B5 selects `Analog-TX-Cluster-01` (5 homes, ~1,600 cases/yr, TX law). | At 5 homes (~16% share), `β` sensitivity rises (`8–25%`) and two-sample share detection exceeds `2.4 yr` — keep `β` & outside option family-stacked at cluster support too. |
| **ODbL & data firewall (B2↔B1↔B5)** | B2's `INV-DC-LANE` aligns with B5's 5-lane firewall (`B5:27`), but `B2:298-299, 396` misplace IL IDFPR/THC/raw FGDL and join by `osm_id`. | **Unify under B5's 5-lane firewall + opaque `SiteId`/`OriginId` join keys** (§3.5). |
| **Prefix & crate map (B2↔B1)** | B2 adopted `fdcare-` (`B2:391`, aligned with B1), but 3 M0 crates collide with B1's closed 12-crate map. | **Aligned on prefix**; move atlas ingest to `fdcare-ingest` and reconcile `fdcare-demand` at synthesis (§3.7). |
| **Value thesis (B2↔B3↔B4)** | `X-B2-6` confirms direct-vs-ceremonial split is unobserved sub-nationally and preneed lags ~10 yr (`BET-B2-4` descriptive only at M12). | Reinforces B3/B4: major company value (pricing, mix, preneed, FS-2 sell-out) is model-conditional and must stay family-stacked. |

---

## 6. Disposition table

| ID | Target verdict | X7 disposition | Decisive evidence | What the plan should do |
|---|---|---|---|---|
| **H-B2-A** (`bb-xwj`) | DOWNGRADE | **UPHOLD** | `fmine-claim:45-70, 236-242` (no temporal support, 6 mining variants); `X-B2-2` (count conservation fails S1/S2). | Keep epistemic substrate (`Claim`, NL rules, F-11/F-12); reject mining world model. |
| **H-B2-B** (`bb-2zj`) | DOWNGRADE | **UPHOLD** | `X-B2-5` (`0%` volume/inventory, `≤ 4.2%` status); `NL-4`. | Keep event-level cases inside focal worlds only. |
| **H-B2-C** (`bb-mra`) | DOWNGRADE | **UPHOLD** | `X-B2-2` (daily aggregates hide 30 h breach and ID swap). | Keep as national demand layer only; never location-scale state. |
| **H-B2-D** (`bb-l2o`) | SURVIVE (amended) | **AMEND** | Ledger-first + truth/belief + `Discrepancy` holds, **but** `DecedentKey` `tenant_salt` contradicts cross-operator custody (`B2:176 vs 243`); `TokenScan` uses `Option`s (`B2:267`); `ReservedAct` omits ≥ 6 acts (`Disinterment`, `PreneedContractExecuted`, `EdrsFiled`, `Override`, embalming auth, refund/posting/attestation approvals); `X-B2-4` `98 vs 12` is oracle VOPI (`42.9` without covariates). | Keep ledger-first + truth/belief + `Discrepancy`. Split `TenantDecedentKey` + signed `TransferReceipt` from sealer `WorldDecedentKey`; enforce non-optional dual `TagDigest` on transfers; adopt B7 `EffectFamily`/`reserved_acts.toml`; add observable section-era/audit covariates to `Section`. |
| **H-B2-E** (`bb-71w`) | SURVIVE (amended, favoured) | **AMEND** | Two-resolution design survives, **but** `GATE-DEMAND-01` fails clock (`M3→M6` vs `60–86 wk`), AR(1) power (`0.86→0.47` at `φ=0.5`, `0.31` at `φ=0.7`), and test stat (`0.50` at literal `≥ 10%`); `X-B2-3` `2.1%` is a 58.8%-monopoly artifact (25% skewed clusters swing `17.4–25.3%`; outside option tautology); `GATE-SPAWN-01` `[150, 300]` fails 100% of B2's own Huff homes; `X-B2-1` omits `630.9 M` isochrone pairs (3.34×) & hides `26.45 GiB` FS-3 (`W=64`); `Lane T` has 0% of Canada; 4-way `INV-DC-LANE` breach (`B2:298-299, 396`); M0 full atlas collides with B1/B5. | Keep two-resolution architecture + 4 amendments. Fix `GATE-DEMAND-01` (Day-1 snapshots, `M14–M18` read, HAC SE, lower-CI > 0 + point ≥ 10%); keep `β` & constant-`A_0` outside option family-stacked at cluster support; test `GATE-SPAWN-01` on cluster mean + empirical site skew; fix 4-way licence/key bugs (`IL IDFPR` → ODbL, `THC` → T0/T1, strip FGDL Find-a-Grave, join by `SiteId`/`OriginId`); add Canadian RNF/NRN + CMAs (or scope `Lane T` US-only); defer continental OSRM/atlas to M2 (per B5); mandate cohort/sampled FS-3 + mmap field storage. |
| **H-B2-F** (`bb-rfa`) | KILL as stated | **UPHOLD** | `X-B2-5` (`≤ 4.2%` status, `0%` inventory/volume/trusts); `G-EXEC` (`E021`). | Keep killed (`KILL-B2-NUMBERS`); retain registry graph with knowledge states and `atlas gaps`. |

---

## 7. Decisive premises for the adjudicator (≤ 8 cheap checks)

1. **`GATE-DEMAND-01` clock & AR(1):** Read `b2_mix_and_gates.py:43-48` and `B2:446-450` → verify `M3 → M6` vs `52/78 wk + 8 wk lag`, missing `(1+φ)/(1-φ)` temporal inflation (`0.86 → 0.47` at `φ=0.5`), and `phi(delta/se - 1.645)` testing `> 0%` not `≥ 10%`.
2. **`X-B2-3` monopoly & tautology:** Read `b2_huff_sensitivity.py:20-21, 56, 77-79` → confirm `12/20` = 58.8% share (5/20 inner/outer clusters swing `25.3% / 17.4%`), `att0 ∝ sum(att)` tautology, and `399.6–585.8` homes failing `GATE-SPAWN-01`'s `[150, 300]`.
3. **`X-B2-4` oracle VOPI:** Read `b2_space_register.py:57-58` → confirm `min(k, bad) * ph_bad` assumes oracle knowledge of the 10 bad sections (non-oracle 2-stage search peaks at `42.9 / 122`).
4. **Routing undercount & Canada gap:** Read `b2_fermi.py:70-78, 124` and `B2:323, 329, 428` → confirm `cand = 256.7 M` omits `630.9 M` isochrone pairs (3.34×), TIGER/Line (`R6 CSV 4.17`) has 0% Canadian roads, `Site × CBSA` uses 935 US-only CBSAs, and FS-3 × 64 = `26.45 GiB`.
5. **Four-way `INV-DC-LANE` breach:** Compare `B2:298-299, 396` vs `R6_public_data_catalog.csv` rows `3.06` (`IL IDFPR` = `T1-SA` ODbL), `4.14` (`THC` = `T1`), `4.15` (`FGDL` = `T2`, Find-a-Grave fields per `E353`), and `E330` (NSD has no `osm_id`).
6. **`DecedentKey` contradiction:** Compare `B2:176-177` (*"the key crosses operators"*) vs `B2:243` (`HMAC(tenant_salt, intake_nonce)`).
7. **Reserved-act omissions:** Compare `B2:219, 253, 260-261` (10 variants; `disinter` & `Refrig::Embalmed` unguarded) vs `B7:328-341` and `B6:258-281`.
8. **M0 phasing & crate conflict:** Compare `B2:393-399` (M0 full `fdcare-atlas` + `fdcare-demand`, 3 crates) vs `B1:376-398` (12-crate cap) and `B5:22, 73` (`H-B5-B` DOWNGRADE).
