# B2 — World representation, the national twin, demand and mix (PU-2)

| Field | Value |
|---|---|
| Pass | B2 (pane cc_2), session `RS-20261128-how-should-frankendeathcare-be`, parent Q-001. Phases 3–4 merged: propose → refuter-first test → self-attack. |
| Pivotal question | PU-2: the units of state (decedent case and custody chain, locations and capacity resources, the cemetery space register, preneed contracts and cohorts, trusts, markets and catchments); how the national US + Canada asset graph is built from free data and kept honest where nothing is published; how distances to markets are computed; the demand machinery (deaths, nowcast, disposition mix, share); the mapping to `Claim`; and the cost. Test cases are FS-1 and FS-2, with FS-3 checked. |
| Inputs read | `intake/question_of_record.md`; `intake/MO-PASS-B1-B7.md`; `MOR_CASE.md` (header, Decision Contract, E010–E091, E200–E399, Assumptions, Pivotal Unknowns, Digest Corrections). Digests: `planning/research/R8_methods_sota.md:33-277, 459-594`; `R6_free_public_deathcare_data_us_canada.md:362-455`; `R1_template_and_gym_digest.md:1092-1141`; `R6_public_data_catalog.csv` (parsed). Primary sources: `franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md:600-760` (INV table, evidence classes, knowledge states, Claim sketch); `franken_mining/crates/fmine-claim/src/lib.rs:45-70, 236-262`; `franken_forestry/COMPREHENSIVE_PLAN_FOR_FRANKEN_FORESTRY.md:5714-5716`. Sibling pass read for interfaces: `analyses/B4_decisions_markets_value.md:172-177`. |
| Commits checked | franken_mining HEAD `c3ca2af88258e023693981295039d9cf85a57987` (2026-11-28; moved past MOR_CASE's `a19badef`/`366fec60`); only the files above were read. franken_forestry is not a git repository; plan lines are as of 2026-11-28 and can drift. |
| Probes | All under `deliverables/scripts/`, run as `python3 -I`, deterministic, no network. sha256 prefixes: **X-B2-1** `b2_fermi.py` `298a31130018`; **X-B2-2** `b2_custody_counterexample.py` `37b115cd9208`; **X-B2-3** `b2_huff_sensitivity.py` `8f492f608643`; **X-B2-4** `b2_space_register.py` `847de36397ff`; **X-B2-5** `b2_coverage_census.py` `c72ca54b0d44` (argument: the R6 catalog CSV); **X-B2-6/7** `b2_mix_and_gates.py` `224b306a4098`. |
| Beads filed | H-B2-A `bb-xwj` (simplest baseline), H-B2-B `bb-2zj`, H-B2-C `bb-mra`, H-B2-D `bb-l2o`, H-B2-E `bb-71w` (**third alternative**), H-B2-F `bb-rfa`. All six were updated in §5. |
| Label legend | **FACT**: verified here (`path:line`, MOR_CASE E###, or a probe with its output). **DESIGN**: proposed. **HYPOTHESIS**: testable, not yet tested. **TARGET**: a measurable goal. **OPEN**: unresolved, with a fail-closed default. **ASSUMED**: a planning input with no support. **[U]**: a count or literature fact not verified locally. **[REPORT]**: from the owner's dossier, unverified. |

## 0. Verdict (one screen)

| H | Proposal | Verdict | Conf. | Role in the final design |
|---|---|---|---|---|
| A `bb-xwj` | Copy the mining/forestry world model by renaming | **DOWNGRADE** | high | It survives as the **epistemic substrate**: Claim, evidence classes, knowledge states, NL rules, append-only authority, F-11/F-12. It dies as the **world model**. Mining's coded `SpatialSupport` has six mining-only variants and no temporal support (`fmine-claim/src/lib.rs:45-58, 236-242`). Count conservation, the template's custody law (R1:1104), passes an identity swap (X-B2-2). There is no contract, right or choice primitive. |
| B `bb-2zj` | National ABM of every death at every site | **DOWNGRADE** | high | Compute does not kill it: 65.7 B events and ≈3.6 CPU-h for W = 64 at an ASSUMED 200 ns/event (X-B2-1). Identifiability does. 0% of funeral homes and cemeteries have published volume or inventory, and 4.2% of NSD points at most have status evidence (X-B2-5). Event-level cases live only in focal worlds. |
| C `bb-mra` | Aggregate stock-flow at county or market level only | **DOWNGRADE** | high | It is the **national demand layer**: county/CD × age × sex × month, mix, share and cohort stocks. It is killed at location scale. Three schedules with identical daily aggregates hold one 24 h refrigeration breach and one identity swap, and count conservation passes all three (X-B2-2). |
| D `bb-l2o` | Ledger-first twin of record | **SURVIVE (amended)** | med | Its form is the **authority** form: append-only typed registers, with every count, balance and backlog a projection. Amendment: a register stores what the operator *recorded*. Every focal world also carries a sealed truth and a typed `Discrepancy` stock. Without them, the Menorah/Eden/Burr Oak failure class (E295–E296) cannot be represented. |
| E `bb-71w` (third alt.) | Coarse national field plus spawned focal event worlds, with a truth/belief split | **SURVIVE (amended, favoured)** | med-low | This is the design (§6), with four amendments (§4). Its untested core is the spawn coupling (GATE-SPAWN-01, M6) and the decision relevance of the record–truth gap (KILL-B2-TRUTHSPLIT, M6). |
| F `bb-rfa` | Every mapped site gets numeric status, inventory and volume | **KILL** as stated | high | Imputing numbers onto 187,289 NSD points with 0% inventory evidence violates G-EXEC (E021) and loss item 3. What survives is the **registry graph**: every site has identity, location, distances and per-attribute knowledge states. Numbers appear only where evidence or a declared archetype transfer with AOA exists, and `atlas gaps` publishes the census. |

**Answer (DESIGN).**
- **Units of state.** There are seven registers, each an append-only typed ledger:
  - **Decedent custody**: an opaque `DecedentKey` with identity-token binding.
  - **Case**: a provider-scoped engagement.
  - **Site and resource**: coolers, prep tables, chapels, retorts, AH and NOR vessels, vehicles, staff pools by licence class.
  - **Space and right**: per-space physical and legal state, plus rights of interment as contracts.
  - **Contract**: preneed and at-need, with items, funding, guarantee and the rule-pack version at sale.
  - **Trust**: corpus and income, valuation basis, rule pack.
  - **Market**: catchment and market definitions as hashed rules.

  Occupancy, backlog, cohorts, balances, inventory counts and catchment volumes are projections.
- **Truth vs belief.** Every focal world has a sealed truth (actual remains, ground occupancy, deposits) and operator records produced by an observation operator with a seeded `CorruptionProfile`. In real use, truth is unavailable and records plus evidence form a belief. The gap is a typed `Discrepancy` stock. It is never netted and never auto-resolved.
- **National twin.** A registry graph of about 210k sites over about 300k block-group and dissemination-area origins (X-B2-1). It holds:
  - a sparse drive-time graph: K-nearest per type is 30.0 M pairs and 0.22 GiB; a 60-minute isochrone is 0.1–0.6 B pairs;
  - a demand cube at county/CD × age × sex × month: 39.2 M cells, and 9.3 GiB for 64 draws.

  Block-group support is never stored, being 87× larger. It is projected on demand from static block-group age shares.
- **Demand.**
  - Cohort-component population, with Canada's official CD projections used as a Transferred prior.
  - Hierarchical small-area mortality, kept Li–Lee-coherent and MinT-reconciled.
  - A chain-ladder nowcast on snapshotted provisional vintages.
  - Mix modelled **per channel** (at-need vs matured preneed), with the elected disposition carried as contract state.
  - The direct-vs-ceremonial split as a family axis, because it has no free sub-national data.
  - Share via Huff, then nested logit, with population-level heritage stocks, an explicit outside option and segment sub-markets.
- **The robust support for volume is the cluster or catchment, not the home.** A β swing of 1.5 → 2.5 moves single-home volume by a median 17.8% (max 31.0%) but the 12-home cluster total by 2.1%. The Poisson floor is 4.6% (X-B2-3).

## 1. The paradox in B2's terms

- **The owner asks for every cemetery and funeral home with its distance to markets (E003). Free data identify identity and location, almost never state.**
  - NSD has 187,289 cemetery points with no ownership, active status or size (E330).
  - Direct per-site status evidence covers at most 7,795 points, 4.2% (X-B2-5).
  - Remaining inventory has 0 sites (E373). Funeral-home case volume has 0 sites (E374).
  - Crematory volume has one state, with 208 of an assumed ~3,000 sites (6.9%), and that list is T2 (R6csv row 3.03).
  - A national twin that prints numbers for these is a fabrication engine. One that prints nothing is not the twin the owner asked for.
- **Custody catastrophes are case-level and rare; free data are county-level and plentiful.**
  - The failures that define deathcare risk are identity and authorization handoffs (E306) and record-vs-ground divergence (E295–E296, E300). They are invisible to any aggregate (X-B2-2).
  - Deaths, by contrast, are free at county × month, but only above the 1–9 suppression floor (E321–E322).
- **The quantity that most drives revenue per case is the least observed.**
  - Revenue depends on cremation *subtype* more than on the cremation rate (R8:156).
  - The direct-vs-ceremonial split has no free sub-national source. The one quantitative anchor is SCI's brand channel: SCI Direct is ≈98.6% cremation and is 25.5% of SCI's comparable cremations (X-B2-6). Neither number says how many core-home cremations are direct.
- **The book lags the market by a decade.**
  - Matured preneed is 37.6% of SCI core volume (E210), and contracts mature about 10 years after sale (E205).
  - With a 1.40 pp/yr CANA trend (E238), a book that kept its sale-year mix would blend to 57.5% served cremation against a 62.8% market (X-B2-6). Mix is therefore contract state, not just a market parameter.

## 2. Hypotheses

| H | Claim | Mechanism | Sharp falsifier | Expected evidence | Cheapest discriminating test |
|---|---|---|---|---|---|
| A `bb-xwj` (simplest baseline) | Rename the mining/forestry world model: Claim, cells CASE/CREM/CEM/TRUST/PRICE, Strata-style belief, public-lane DB (R1 §5.1) | The template already has supports, classes, states, sealed generators and conservation | Deathcare needs ≥ 3 primitives that cannot be added as enum variants: identity-bound custody, rule-versioned contract obligations, rights-before-construction inventory with a records belief, endogenous choice over a road graph | Mining Support enum; R1's count-conservation custody law | Read `fmine-claim`; X-B2-2 |
| B `bb-2zj` | National ABM of ~3.42 M deaths/yr at ~210k sites | Bottom-up fidelity everywhere | Node parameters have no free data, so node outputs have no resolution stream; or compute/storage is prohibitive | E373–E376; X-B2-5; Fermi | X-B2-1, X-B2-5 |
| C `bb-mra` | Aggregate stock-flow only, at county/market | Cheap and identifiable at the support where free data exist | A legal requirement cannot be evaluated from aggregates: identical counts, different compliance or identity | FL 24 h rule (E265); mix-up catalogue (E300) | X-B2-2 |
| D `bb-l2o` | Ledger-first: typed append-only registers are authority, everything else is projection | Mining authority plane (E015, E025); FA stream (E071); reconciliation is the truth signal | Registers hold assertions, so without a truth/belief layer, paper-vs-ground divergence is unrepresentable | E295–E296, E314 [REPORT] | X-B2-4 |
| E `bb-71w` (**origin: third_alternative**) | Coarse national field plus focal event worlds spawned by conditional downscaling, with sealed truth vs operator records and a seeded gap | National questions need only identified quantities; individual state exists only where decided; catastrophes live in the record–truth gap | (i) Spawned arrivals miss public resolution streams; (ii) focal aggregates are support-inconsistent with the field; (iii) spawn cost is prohibitive; (iv) decisions are insensitive to the gap | X-B2-1/2/3/4 | X-B2-1–4 |
| F `bb-rfa` | Every mapped site carries numeric status, inventory and volume | Proxies plus archetype priors impute everything | Single-digit-percent direct evidence, so nearly every number is an imputed ModelledUncalibrated value with no resolution | E329–E353, E373–E376 | X-B2-5 |

The forced third alternative (E) lies outside the obvious binary of "individual microsimulation" (B) and "aggregate model" (C). It does not split by entity granularity. It splits by **where a decision is made** (resolution) and by **what the operator knows vs what is true** (epistemics).

## 3. Tests, refuter-first

### 3.1 Executions

| Probe | Command | Output (abridged) |
|---|---|---|
| X-B2-1 Fermi | `python3 -I deliverables/scripts/b2_fermi.py` | Sites 210,307 (US 205,472). Origins 300,271 [U counts]. Dense pairs 63.1 B = 235 GiB f32. K = 25 × 4 types: 30.0 M pairs, 0.22 GiB. ≤ 60 min at mean reach 500/1,500/3,000: 0.78/2.35/4.70 GiB. Site × CBSA: 196.6 M pairs. Routing 0.07–0.71 core-h at 10⁶–10⁵ routes/s [U]. Demand cube 39.2 M cells, × 64 = 2.51 B (9.34 GiB); BG support × 64 = 219 B cells (816 GiB, 87×). National ABM: 41.1 M events/yr, 1.03 B per 25-yr realization, 65.7 B for 64, 3.65 CPU-h at 200 ns/event (ASSUMED), 2.87 TiB if persisted. FS-1: 2,429 cases/yr, 291k events per 10-yr world, 0.83 GiB × 64; 1,503 preneed contracts/yr, ~15k active. FS-3: 221,886 contracts/yr, ~2.22 M active, 0.41 GiB/world; cohort key 211,200 cells. FS-2: 150k–300k spaces, 2.3–4.6 MiB × 64 two-bit; 960 monthly steps. |
| X-B2-2 custody | `… b2_custody_counterexample.py` | S0, S1 and S2 have identical daily (intake, disposed, occupancy, refrigerated) = [(3,0,3,2), (1,2,2,2), (0,2,0,0)]. Count conservation PASS for all three. S1: C2 30 h unrefrigerated (breaches the 24 h rule). S2: C1/C2 tokens swapped at disposition. |
| X-B2-3 Huff | `… b2_huff_sensitivity.py` | Cluster totals 5,775.2 / 5,715.6 / 5,658.4 at β = 1.5 / 2.0 / 2.5. Per-home range median 17.8%, max 31.0%. Cluster range 2.1%. Poisson CV median 4.6%. Outside option 0.15 / 0.30: cluster 50.0% / 41.2% of deaths (vs 58.8%). |
| X-B2-4 register | `… b2_space_register.py` | FS-2 at SCI ratios: 132 ac developed, 68 undeveloped, 11.1 unsold developed; 12,222 available, 74,800 undeveloped capacity (density HYP). SCI property revenue $2.08 M per cemetery → 521 spaces/yr at $4,000 (ASSUMED). At 600 / 1,200 / 1,800 sales a year, developed stock lasts 20.4 / 10.2 / 6.8 yr and sell-out comes at 145 / 72.5 / 48.3 yr. Phantom q = 0.5 / 1 / 2% → 61 / 122 / 244 expected double sales. Verifying 10% of sections finds 98 of 122 with a section belief vs 12 with a flat prior (clustered world). |
| X-B2-5 coverage | `… b2_coverage_census.py …/R6_public_data_catalog.csv` | Status evidence 7,795 = 4.2% of NSD (upper bound). Inventory 0%. TX crematory volume 208 = 6.9% of ~3,000 (HYP). Located funeral-home register rows 1,835 = 12.1% of CBP (+ OSM 38.2%, ODbL). Funeral-home volume 0%. Per-entity trust balances: 0. R6 catalog: 60 site-level rows (T0 16, T1 10, T1-SA 2, T2 25, T3 7); 1 mentions volume (3.03, T2), 3 mention status (3.01, 3.30, 4.07), 0 mention inventory. |
| X-B2-6 mix | `… b2_mix_and_gates.py` | Implied SCI Direct cremation rate 98.6% (98.1–99.2% across rounding edges). SCI Direct is 25.5% of SCI comparable cremations. CANA trend 1.40 pp/yr. Book-lag blend 57.5% (consistency only). |
| X-B2-7 gates | same script | Weekly nowcast power at a 10% WIS gain (ASSUMED sd 0.5, ρ 0.3): 0.61 / 0.86 / 0.95 at 26 / 52 / 78 weeks. Annual state-year blocks give n_eff 9.8–23.1. Share SE: cluster 0.44 pp/yr (1 pp drop in 1.2 yr); single home 1.53 pp/yr (14.6 yr). Erlang-B check B(10,18) = 0.0071 (matches E387). FS-1 cooler slots for B ≤ 1%: 22 / 30 / 38 at 2 / 3 / 4-day holds. Audit 57/60: P(pass) 0.894 at p = 0.97, 0.137 at p = 0.90. Coverage 45–57 of 64: P(pass) 0.960 at 0.80, 0.058 at 0.60. |

### 3.2 H-A: copy the template by renaming — try to kill it

- **FACT.** The coded `SpatialSupport` has six variants: PointCore, Composite, SmuBlock, MiningPolygon, PlantLot, PeriodAggregate (`franken_mining/crates/fmine-claim/src/lib.rs:45-58` @ `c3ca2af8`). The coded `Claim` holds `support: SpatialSupport` and no temporal support (`:236-242`). The plan's sketch has Spatial × Temporal (`…FRANKENMINING.md:684`). Deathcare needs a **temporal** support that the code lacks: MMWR week (WONDER, E322), month and contract life. It also needs Space, Section, Case, Contract, Catchment, BlockGroup, County and CD spatial supports.
- **FACT.** `AdditivityClass` has three values: ExtensiveAdditive, IntensiveWeighted, NonAdditive (`:62-70`). These are enough for ratios and counts, but not for two deathcare traps. Deaths are additive only within a basis (residence vs occurrence, R8:109) and a vintage (E378). Spaces are additive only within a kind, since a grave and a niche are different capacities (R8:472). Basis and vintage must therefore be part of the quantity type.
- **FACT (X-B2-2).** R1's custody law is a count-conservation equation, "custody(t) = custody(t−1) + intakes − dispositions ± transfers" (R1:1104). It passes a count-conserving identity swap and a 24 h breach. Copying the mass-balance idea (F-11, forestry plan:5714) to custody detects *lost* bodies, but not *wrong* bodies or *late* refrigeration. The real catalogue is mostly wrong bodies and late refrigeration: E299 storage above 40°F, E300 wrong decedent displayed or cremated.
- **FACT.** Mining has no responsive environment (E047). Forestry's kernel is stand-based, and F-12 ("a transfer changes the obligor, never the obligation", forestry plan:5716) is the one rule that transfers directly to contracts and rights.
- **Verdict: DOWNGRADE.** The epistemic substrate transfers: Claim fields, the 8 evidence classes (E017), the 9 knowledge states (E018), NL-1…NL-8 (E019), INV-008 register-before-resolve (E023), the append-only authority (E025) and F-11/F-12. The world model does not. Falsifier (a) of the question of record ("90% maps by renaming") is confirmed not to fire for B2.

### 3.3 H-B: national ABM — try to kill it

- **Cost does not kill it (X-B2-1).** 65.7 B events and ≈3.6 CPU-h at an ASSUMED 200 ns/event for 64 draws over 25 years. Storage at 2.87 TiB is the larger cost, but it can stream.
- **Identifiability kills it at the node level (X-B2-5).**
  - Every per-site parameter an ABM needs has 0% free evidence: case volume, heritage, price, staffing, inventory and trust.
  - The one per-site volume series is TX crematories at 6.9% of sites, and it is T2.
  - Per-home outputs would be ModelledUncalibrated forever, with no resolution stream. NL-4 says calibration is not inherited, so county calibration does not make home outputs calibrated.
- **Decision relevance.** No national question in scope needs individual cases: catchment demand, distance to markets, acquisition screening and mix trends are all county- or catchment-supported. B4's factoring `D(location, product, t) = eligible_deaths × chosen_disposition × provider_share` (B4:175) runs at catchment support.
- **Verdict: DOWNGRADE.** Event-level cases exist only inside focal worlds, with the same event schema as Real records.

### 3.4 H-C: aggregate only — try to kill it

- **FACT (X-B2-2).** Daily intake, disposition, occupancy and refrigerated-slot counts are identical across S0, S1 and S2. FL §497.386's pattern (E265) is "no hold beyond 24 h unless refrigerated or embalmed". It is a per-case clock: S1's breach is invisible to the aggregates. Identity integrity before cremation is a per-case token binding (E399): S2's swap is invisible too.
- Any aggregate that could see the breach (for example "max unrefrigerated wait") is a per-case statistic in disguise. It needs per-case state to compute.
- **County level holds.** Poisson CV at 5,000 deaths/yr is 1.4% (E381), so annual county planning is dominated by structure. Free data are at county × month (E321–E322).
- **Verdict: DOWNGRADE.** C is the **national demand layer** and the source of exogenous drivers for focal worlds. It is never a location-scale state.

### 3.5 H-D: ledger-first — try to kill it

- **The kill attempt.** Does a ledger of operator events represent the failures? Burr Oak (E296: plots resold, estimated burials of 140–148k against ~130k capacity), Menorah and Eden (E295) and the dossier's register-vs-ground disagreement (E314 [REPORT]) are all states where **the records were internally consistent and false**. A ledger that is the only authority makes "records say available" equal "available". That is the NL-3-style laundering in the cemetery domain: the paper is not the ground.
- **X-B2-4.** At q = 1% phantom availability, unverified selling of FS-2's 12,222-space legacy pool produces 122 expected double sales. A ledger alone carries no representation of q or of where it concentrates.
- **Rebuild cost does not kill it.** FS-1 holds 291k events per world (X-B2-1), and incremental projections are standard. B3 owns step semantics.
- **Verdict: SURVIVE (amended).** The registers are the authority for **what was recorded and signed**. Each focal world adds a sealed truth and a `Discrepancy` stock. In Real, truth is replaced by a belief over records plus evidence purchases (GPR, probing, audits; E397).

### 3.6 H-E: two resolutions with a truth/belief split — try to kill it

- **(iii) cost.** Spawning an FS-1 world is 291k events, and the coarse field per draw is 39.2 M cells (X-B2-1). Not a kill.
- **(ii) support consistency.** Catchment deaths are a projection: Σ over counties and age of D(c, a) × BG age share × P(site | BG). That is exact by construction if the BG shares and the choice model are the same objects in both layers. The real risk is the **basis**. Demand is residence-basis, while first calls happen at the place of death (occurrence; R8:109). A focal world therefore needs a second Claim, the place-of-death distribution (WONDER place of death, E321). The two bases must never be summed (§6.9, INV-DC-BASIS). Not a kill, but amendment 1.
- **(i) resolution streams.** Spawned arrivals must reproduce:
  - per-location annual volume in the archetype band: SCI ≈187, national ≈202, Carriage ≈268 (E338, E362);
  - weekly seasonality and noise: weekly CV ≈ 15% for an FS-1 cluster at 46 cases/week (Poisson, E381 arithmetic).

  These are checkable at M6 (GATE-SPAWN-01). Untested.
- **(iv) decision relevance of the gap.** X-B2-4 shows that when corruption is clustered by section, a section-level belief finds 98 of 122 phantoms with 10% of verification effort, against 12 with a flat prior. The record–truth gap changes which policy is right: verify-then-sell vs sell-from-records. The custody gap is legally required to be checked regardless of value (E399). It is a requirement, not a reward, so (iv) can only kill the *per-space* cemetery belief, not the custody binding. Kill criterion: KILL-B2-TRUTHSPLIT (§6.14).
- **Verdict: SURVIVE (amended, favoured), confidence med-low.** The spawn coupling and the gap's decision relevance are untested until M6.

### 3.7 H-F: fully attributed national graph — try to kill it

- **FACT (X-B2-5).** Status: 4.2% at most. Inventory: 0%. Funeral-home volume: 0%. Trust balance: 0 entities. In the R6 catalog, 0 of 60 site-level sources mention inventory.
- The R6 proxy (acreage × 1,000–1,200 graves/acre − interments; E373) has a density spread of 3× and cannot see mausoleums or columbaria. A per-site number from it is Transferred with no AOA validation.
- G-EXEC (E021) requires the knowledge state to render instead of a number unless the state is known or estimated. "Estimated" without a resolution stream or reference class fails G-UU (E021) on decision-facing use.
- **Verdict: KILL as stated.** The survivor is the registry graph with per-attribute knowledge states, plus a published `atlas gaps` census. Archetype-transferred estimates appear only for nodes classed by evidence (E239 archetypes) and only with intervals.

### 3.8 Falsifier (b) re-check for B2's decisive quantities

| Quantity | Published quantitative model? | Free data at decision support? | (b) status | Design consequence |
|---|---|---|---|---|
| Deaths, US county × age × sex × month | Yes: cohort-component; hierarchical small-area (Alexander–Zagheni–Barbieri, E382) | Yes, but WONDER suppresses 1–9 (E321); the API is national-only, so county pulls go through the web form (E321) | does not fire | Suppressed cells are stored as intervals; manual or terms-checked pulls (OPEN-B2-2) |
| Deaths, Canada CD × age × month | Yes | Provincial weekly and annual (E326); **CD deaths not evidenced** in MOR_CASE; CD projections to 2050 exist (E326) | partial | Downscale provincial deaths by CD population × provincial age rates; ModelledUncalibrated at CD (OPEN-B2-3) |
| US county population projections | Method yes; **no official county projections** (E325) | PEP V2025 estimates (E325) | partial | Build cohort-component; 65+ net migration is the hardest component (R8:73) |
| Disposition mix by state over time | Diffusion with ceiling (R8:159) | National annual (E238); one state vintage, NEI 29-2 ~2019–20 (E358); CANA state series member-only (E366) | **fires for state and county time series** | State mix is ModelledUncalibrated; calibrate nationally, on SCI/CSV footprints quarterly, and on TX (T2) annually |
| Direct vs ceremonial cremation split | No sub-national model found | **None.** Only SCI's brand channel (X-B2-6) | **fires** | Family axis with declared bounds; decisions whose sign flips render Indeterminate |
| Per-home case volume / share | Yes (Huff, nested logit) | **None per home** (E374) | **fires at node level** | Cluster or catchment support; per-home volume is family-stacked (X-B2-3) |
| Remaining cemetery inventory | Stock-flow ledger (R8:470) | **None** (E373) | **fires** | Nationally `unknown`; FS-2 synthetic or tenant |
| Per-entity trust balance | Deterministic rules (E245–E254) | **None** (E279, E375); aggregates (Ontario, SCI, Carriage) | **fires** | Company level only; FS-3 calibrated to aggregates |
| Record-corruption rates (custody, plots) | None | **None**: failure anecdotes only (E293–E300); 1% is a dossier illustration (E314) | **fires** | Misspecification family; never a real-world reconciliation-value claim from Sim |
| Drive times to markets | Yes (routing) | Yes: OSM (ODbL), TIGER/Line roads (public domain), Census centroids (E354; R6:251) | does not fire | Two routing lanes (§6.6) |

Five decisive B2 quantities lack free data. The session-level falsifier (b) still does not fire, because deaths, registers and operator disclosures exist. B2 nonetheless records that the **node-level** twin is malformed as a numeric object and well-formed only as a knowledge-state object.

## 4. Self-attack on the favoured design (E, amended)

- **"Two resolutions" may be B plus C, a breadth trap (loss item 4).**
  - Answer: the coarse field has no per-site state other than identity, location and distances. The focal worlds have no national scope. Both share one schema crate (`fdcare-world`) and one demand crate.
  - What would make me abandon it: the M3 build shows that maintaining the spawn coupling costs more than two independent products (public atlas vs gym worlds). The fallback is named in KILL-B2-SPAWN.
- **The downscaler drops local structure that drives first calls.**
  - Hospital, hospice and nursing-home concentration, ME/coroner cases (StatCan 13-10-0386/0387, E327) and county or indigent cases (PX-DC-11, E395) all shape the call mix.
  - Amendment 1: focal worlds carry occurrence-basis place-of-death shares and an institutional-source mix as separate Claims, never summed with residence-basis demand.
- **The corruption profile is invented.** No data exist (§3.8).
  - Amendment 2: the corruption profile is a misspecification axis with a range of [0, 3%] phantom and {uniform, section-clustered, era-clustered}.
  - No Sim result is ever stated as real reconciliation value: "Sim receipts" are receipts.
  - What would make me abandon the per-space belief: if FS-2 policy rankings never change across the axis (KILL-B2-TRUTHSPLIT).
- **"Case" is the wrong unit for custody.** One decedent can be held by a funeral home, a trade crematory and a cemetery: three operators and three cases.
  - Amendment 3: the custody unit is `DecedentKey` (opaque, tenant-salted). The commercial unit is the provider-scoped `Case`. Cross-operator handoffs are custody events with token scans at both ends.
  - With competing operators (B3), the key crosses operators but the records do not.
- **Heritage as household records is a PII and grief-targeting risk** (hard rules; E384 heritage).
  - Amendment 4: heritage is a **population-level stock** H[origin cell × segment, provider] with decay hazards (ownership change, director loss; R8:261). There are no household records in shared fixtures. Tenant-side linkage, if any, stays in the tenant boundary. B4 already treats brand and heritage as population-level (B4:175).
- **Favoured-design failure signal.** If tenant data ever give per-home volumes predicted within Poisson noise by a single-β Huff, the cluster-support rule becomes needlessly conservative. Node-level volume would then be ModelledCalibrated, and BET-B2-2 flips.

## 5. Verdicts and bead updates

| Bead | H | Verdict | Confidence | Updated description (state line) |
|---|---|---|---|---|
| `bb-xwj` | A | DOWNGRADE | high | `state: downgraded`: epistemic substrate kept; world model rejected (X-B2-2; fmine-claim:45-70) |
| `bb-2zj` | B | DOWNGRADE | high | `state: downgraded`: compute feasible (X-B2-1), node identifiability absent (X-B2-5); events only in focal worlds |
| `bb-mra` | C | DOWNGRADE | high | `state: downgraded`: national demand layer only; killed at location scale (X-B2-2) |
| `bb-l2o` | D | SURVIVE (amended) | medium | `state: survived`: authority form; plus sealed truth and Discrepancy stock |
| `bb-71w` | E | SURVIVE (amended, favoured) | low→medium-low | `state: survived`: four amendments; GATE-SPAWN-01 and KILL-B2-TRUTHSPLIT at M6 |
| `bb-rfa` | F | KILL as stated | high | `state: killed`: registry graph with knowledge states survives; numeric imputation for unknown attributes refused |

## 6. Recommended design

### 6.1 The answer (DESIGN)

The world has three layers, and each layer has one owner.

1. **Atlas (national, public lane).**
   - A registry graph of sites, operators, origins, markets and drive-time edges.
   - Every attribute is a Claim with a knowledge state.
   - Licence lanes: T0/T1 core; ODbL layer joined by id only; suppression-bound; internal T2 (E371).
2. **Field (national, public lane).**
   - County/CD × age × sex × month demand, mix by channel, and share over catchment definitions, held as ensembles on a shared realization index (W = 64 world-level draws).
   - Forecasts are registered before resolution (INV-008, E023).
3. **Worlds (focal, Sim or tenant).**
   - Event registers for custody, case, site and resource, space and right, contract, trust and market.
   - In Sim: a sealed truth and an observation operator that produces the records.
   - In Real: records plus evidence produce a belief.
   - Worlds are spawned from a field digest by conditional downscaling.

### 6.2 Units of state (DESIGN)

| Register | Unit | Authority content (append-only) | Projections | Truth vs record |
|---|---|---|---|---|
| Custody | `DecedentKey` (opaque) | `CustodyEvent{from, to, at, token_scan{src, dst}, act}`; reserved transitions need `act = HumanAct` | occupancy per resource; time-in-state clocks; chain-of-custody report | Sim: true identity and true refrigeration time vs recorded; `Discrepancy::{IdentityMismatch, UnrecordedTransfer, ClockBreach}` |
| Case | `CaseId` (provider-scoped) | arrangement, items selected, authorizing-agent role (no names), invoice lines, channel {at-need, matured preneed, direct brand} | volume by channel; revenue per case; mix | — |
| Site and resource | `SiteId`, `ResourceId` | kind; identity keys; operator edge with validity time; capacity Claims; calendars and reservations | capacity utilization; Erlang inputs (B4) | — |
| Space and right | `SpaceId` in Cemetery → Section → (Block → Lot) → Space; `RightId` | `SpaceEvent` (develop, designate saleable [HumanAct], sell [creates Right], inter k of n, disinter, reclaim [HumanAct]); `RightEvent` (issue, transfer, use, dormancy notice) | stock ledger per section × kind; sold-unused cohorts; remaining life in **sales** (E315) | Sim: true physical state per space vs recorded; `CorruptionProfile` per section; `Discrepancy::{PhantomAvailability, UnrecordedInterment, DoubleSale}` |
| Contract | `ContractId` | sale date; jurisdiction; `RulePackRef` in force (B6); funding {trust, insurance, other}; guarantee; items {service, merchandise(wholesale), cash advance, right(space)}; payment schedule; beneficiary {age band, sex}; elected disposition; status transitions | cohorts (vintage × funding × guarantee × jurisdiction × rule pack × product × age band); backlog; maturity profile; served-mix forecast | Sim: true lapse and death timing; records may miss transfers |
| Trust | `TrustId` | kind {preneed funeral, preneed merchandise, perpetual care, pre-construction mausoleum}; jurisdiction; rule pack; valuation basis; deposits, withdrawals [HumanAct], income, fees | required deposit (Derived from contract items × rule pack); funded ratio; care-fund adequacy K = m/(r − g) (E390) | Sim: true deposits vs recorded; `Discrepancy::DepositShortfall` |
| Market | `CatchmentDefId`, `MarketDefId` (hash of rule + inputs) | rule {Voronoi, isochrone(min), Huff(β member), nested logit(spec)}; origin set; routing lane and vintage; segment sub-markets (E384) | P(site \| origin, segment); catchment deaths; HHI-style summaries | — |

### 6.3 Truth, records and belief (DESIGN)

- **Sim.**
  - B3's sealer holds `WorldTruth`.
  - `ObservationOperator(truth, CorruptionProfile, process noise) → OperatorRecords`.
  - The agent sees only records and the evidence it purchases.
  - The harness scores against truth, and `Discrepancy` events exist only in truth until evidence reveals them.
- **Real.**
  - `Belief = f(records, evidence)`. For example, P(space occupied in truth) starts at a section-profile prior and is updated by map/deed consistency, GPR and probing (E397).
  - Reconciliation cases are prepared by agents and closed by humans (E024 pattern).
- **Never.**
  - A record becomes truth by attestation (NL-3).
  - `saleable` is set by an agent (E399).
  - A discrepancy is netted or auto-resolved.

### 6.4 Core types (DESIGN sketches; std-only, `#![forbid(unsafe_code)]`)

```rust
// fdcare-world::ids. Opaque, tenant-salted, never derived from a name (hard rule: no decedent PII in fixtures).
pub struct DecedentKey(Digest32);           // HMAC(tenant_salt, intake_nonce)
pub struct CaseId(Digest32);                // provider-scoped engagement
pub struct SiteId(u64);                     // atlas node; stable across vintages
pub struct SpaceId { site: SiteId, section: u32, local: u32 }

pub enum CustodyState {
    NotInCustody, InTransit { vehicle: ResourceId }, Holding { site: SiteId, refrig: Refrig },
    InPreparation { site: SiteId }, AwaitingDisposition { site: SiteId }, InProcess { unit: ResourceId },
    Interred { space: SpaceId }, CremainsHeld { site: SiteId }, Released { to: PartyRole }, TransferredOut { operator: OperatorId },
}
pub enum Refrig { None, Refrigerated { setpoint_f: i16 }, Embalmed, DryIce }

pub enum ActRef {
    Simulated { harness_role: HumanRole, draw: DrawId },  // Sim only; produced by harness humans with seeded error
    Recorded { system: RecordSource },                     // operator record without signature
    HumanAct { role: HumanRole, kind: ReservedAct, sig: SigRef }, // minted only outside agent reach (B7 authd)
}
pub enum ReservedAct { AcceptCustody, VerifyIdentity, SignTransfer, AuthorizeDisposition, ReleaseToProcess,
                       ReleaseRemains, DesignateSaleable, ReclaimRight, TrustWithdrawal, PublishGpl }

pub struct CustodyEvent {
    pub decedent: DecedentKey, pub case: Option<CaseId>,
    pub from: CustodyState, pub to: CustodyState,
    pub time: QuadTemporalStamp,             // mining E016 pattern
    pub scan: TokenScan { src: Option<TagDigest>, dst: Option<TagDigest> },
    pub act: ActRef, pub supersedes: Option<EventId>,
}

pub enum SpaceKind { Grave { double_depth: bool }, LawnCrypt { n: u8 }, Crypt { n: u8, tier: u8 }, Niche { n: u8 },
                     CremationPlot { n: u8 }, Ossuary, Scattering /* non-countable capacity */, GreenBurial }
pub enum PhysicalState { Undeveloped, Usable, Unusable { cause: UnusableCause }, Occupied { k: u8, of: u8 } } // truth
pub enum LegalState { Unsold, SoldUnused { right: RightId }, InUse { right: RightId, k: u8 }, Reclaimed { act: SigRef } }

pub struct Contract {
    pub id: ContractId, pub sale: Date, pub jurisdiction: Jurisdiction, pub rule_pack: RulePackRef,
    pub funding: Funding, pub guarantee: Guarantee, pub items: Vec<Item>, pub schedule: PaymentSchedule,
    pub beneficiary: Demog { age_band: AgeBand, sex: Sex }, pub elected: Disposition, pub status: ContractStatus,
}
pub enum Disposition { Burial, Entombment, CeremonialCremation, DirectCremation, AlkalineHydrolysis, Nor, Donation, Other }

pub struct DeathsKey { pub geo: GeoUnit /* County(fips) | Cd(uid) */, pub age: AgeBand, pub sex: Sex,
                       pub period: Period /* Month | MmwrWeek | Year */, pub basis: Basis /* Residence | Occurrence */,
                       pub vintage: DataVintage, pub pop_vintage: PopVintage }
```

### 6.5 The atlas: the national asset graph (DESIGN)

- **Nodes.**
  - `Site{kind}` with kinds Cemetery, FuneralEstablishment, Crematory, HydrolysisFacility, NorFacility, CareCentre, TransferService and Combination.
  - `Operator`, a legal entity keyed by EIN, BN, CIK and state licence.
  - `Origin`, a 2020 block-group centre of population or a DA representative point.
  - `County`/`Cd`, `Cbsa` and `Market`.
- **Seed layers.**
  - R6 rows 1, 2, 3, 6, 7 and 9 are the minimum for "every major cemetery with distance to markets" (E372).
  - Nodes: NSD 187,289 (E330), linked to GNIS 2021 IDs (E329).
  - Polygons (ODbL layer): OSM, plus THC and FGDL.
  - Operators: NY DOS, IL IDFPR, IRS (c)(13), CRA T3010, Census of Governments and VA.
  - Funeral homes: CT, CO and NY DOH (T2) registers, CA DCA, and OSM as ODbL.
  - Crematories: TX TFSC (T2), CO, CT, NY DOS flags, ECHO and Ontario ERO.
- **Identity resolution.**
  - A deterministic cascade first: licence → EIN/BN → FRS → GNIS/NSD (E378).
  - Then fuzzy name + address, with a match-confidence score. Each match is itself a Claim (`SameAs{a, b}` with evidence `Derived`, or `Assertion` if model-proposed). A match never merges nodes silently; merges are recorded.
  - NY DOS lineage gives real merge events (E343).
- **Operating status.** A `Category` label: {ActiveEvidenced(source), InactiveEvidenced(source), LikelyActive(proxy), Unknown}. **Unknown is the default.**
  - Proxies such as VA Gravesite activity (E334), IRS (c)(13) revenue and FGDL OPERATING produce `LikelyActive` with evidence `Transferred{aoa}`.
  - A category is never mapped to a probability (E016).
- **Remaining inventory.** Rendered as `unknown` unless the node is classed by evidence into an archetype (E239), then as an `Interval` with a REFCLASS UU term. The density spread is 3× (E373). Mausoleum and columbarium capacity is always `not_observable` from free data.
- **Honesty instruments.**
  - `atlas gaps` prints, per state and province, the count of nodes by knowledge state for each attribute.
  - Control-total reconciliation per county: CBP/QCEW counts (E335–E336) against graph counts, with residuals published.
  - Every node carries `source_vintage` and `licence_tier` (E372).
- **Canada.**
  - Ontario has 5,260 cemetery operators and 3,021 active sites, but the register is search-only (E350), so Ontario cemeteries enter as counts plus whatever NRCan CanVec provides (E353).
  - BC, Québec, Alberta and Manitoba are mostly lookup-only or OPEN (E351). The Canadian graph is thinner by design and says so.

### 6.6 Distances, catchments and markets (DESIGN)

- **Origins.** US 2020 block-group centres of population (R6:251, T0). Canada uses DA representative points [U]. There are about 300k origins (X-B2-1, [U] counts).
- **Two routing lanes.**
  - **Lane O.** OSRM v26.11.0 on Geofabrik OSM (E354). It gives the best road graph. All outputs live in the ODbL layer, because cached matrices may be Derivative Databases (E354, R6 inference).
  - **Lane T.** A public-domain router over TIGER/Line 2026 roads (E354), using MTFCC class speeds (ASSUMED). It gives a T0 shippable lane with lower accuracy.
  - Every drive-time Claim names its lane and vintage, and the lanes are never mixed in one aggregate.
  - BET-B2-5 tests whether lane T is good enough.
- **Stored edges.**
  - K = 25 nearest per origin per site type: 30.0 M pairs, 0.22 GiB.
  - ≤ 60-minute isochrone edges for active-class sites: 0.1–0.6 B pairs, 0.8–4.7 GiB.
  - Site × CBSA principal city: 196.6 M pairs, 0.73 GiB.
  - No dense matrix (235 GiB).
  - Routing cost: 0.07–0.71 core-hours at an [U] 10⁶–10⁵ routes/s.
- **Catchment ≠ market.**
  - A `CatchmentDef` is a soft membership P(site | origin, segment) under a named rule.
  - A `MarketDef` is a named, versioned set, such as an FTC-style local market or a segment sub-market (E384). The county is never the market (R8:263).
  - Neither is an antitrust conclusion, and the system makes no competition-law claim.

### 6.7 Demand machinery (DESIGN; methods from R8 §2–§4)

| Component | Authority support | Method | Strong arm vs baselines | Resolution stream |
|---|---|---|---|---|
| Population | County/CD × single age × sex × year | US: cohort-component from PEP V2025 (E325), with migration by age; Canada: StatCan 17-10-0162 CD projections as a `Transferred` prior (E326) | BL: carry the PEP structure forward with national survival | PEP vintages (annual) |
| Mortality rates | County × age × sex × year | Hierarchical small-area Poisson/NB (E382) pooled to state; Li–Lee coherence; MinT reconciliation (R8:89); shock classes in L4 UU, not L1 (R8:116) | BL-D0 seasonal naive; BL-D1 life table × population; BL-D2 NB-GLM (R8:128–131) | WONDER final (~11–13 months) |
| Nowcast | State and county × MMWR week/month | Chain-ladder on **snapshotted** provisional vintages (E380, E322); operator first calls as a covariate in focal worlds | chain-ladder is the baseline | WONDER Provisional, scored at the vintage + 8 weeks; StatCan 13-10-0768 |
| Disposition mix | State/province × year × **channel** | Cohort–religion–region diffusion c(t) = Σ_a w(a,t)·π(cohort, religion, region) (R8:174); ceiling stacked over {0.80, 0.88, 0.95} (R8:41); nested multinomial burial / ceremonial / direct / AH / NOR / donation; channel split at-need vs matured preneed, with the preneed elected disposition from the contract register | BL-M0 carry-forward; BL-M1 state logistic (R8:204) | National CANA/NFDA (annual); SCI/CSV cremation rates (quarterly, E209, E233); TX crematory totals ÷ TX deaths (annual, T2) |
| Direct vs ceremonial | Catchment × year | **Family axis** with bounds; anchor: SCI Direct ≈98.6% cremation, 25.5% of SCI cremations (X-B2-6) | — | No free stream (§3.8); flip margins only |
| Share | Cluster/catchment × year (authority); home is a projection | Huff (β family) → nested logit with heritage state dependence (R8:235), population-level heritage stocks, **outside option** (online direct cremation, unlicensed, out of area), segment sub-markets | BL-S0 Voronoi; BL-S1 Huff, literature β (R8:267) | Operator's own cases against the catchment-death denominator; Beta-binomial (E383) |

- **Arithmetic that shapes the design.** At an FS-1 cluster with 9,715 catchment deaths and s = 0.25, a 1 pp share drop is detectable in 1.2 years. At a single home (~800 catchment deaths) it takes 14.6 years (X-B2-7). An outside option of 15% shifts every in-graph volume by the same factor and is identifiable only from own cases against the denominator (X-B2-3).
- **Suppression.** Cells are stored as `Interval{lo, hi, Enclosure}`. Lo = 0 or 1 is OPEN-B2-1 (Digest correction 13; the fail-closed choice is [0, 9]). Cells of 1–9 are never published, and outputs are labelled model estimates (E321, E371). NEI-style state-minus-county backfill is an estimate with provenance (E358).

### 6.8 Spawning focal worlds (DESIGN)

- `spawn(field_digest, flagship, footprint, truth_family, seed) → (WorldTruth, OperatorRecords₀)`.
- Arrivals: catchment death intensity λ(t) from the field draw × endogenous share from the focal choice model × place-of-death occurrence mix → first-call events.
- Competitors are aggregate rival classes plus the outside option. B3 decides whether any competitor is itself an agent.
- The truth family axes B2 hands to B3:
  - mortality level, seasonality and shock;
  - mix ceiling and cohort speed;
  - the direct/ceremonial split;
  - Huff β, heritage decay and outside-option share;
  - the corruption profile;
  - the record-error rate of simulated humans, such as misidentification.
- The world-level draw is shared across all sites in a cluster. The cluster, not the location, is the replicate (E054).

### 6.9 Mapping to `Claim` (DESIGN; fields of E016, three additions marked ★)

| State quantity | Subject | Quantity (basis ★) | Support spatial × temporal ★ | Additivity | Typical evidence | Default state | Repr | UU form | Conf. |
|---|---|---|---|---|---|---|---|---|---|
| Deaths | County/CD | Deaths{Residence\|Occurrence, vintage} | County × Month/MmwrWeek | Extensive within basis + vintage | Measured (final), Derived (provisional, completeness-weighted) | known/estimated | Interval if suppressed | NotDecisionRelevant (history) | Public, suppression-bound |
| Death forecast | County/catchment | same | × Year/Month | Extensive within basis | ModelledUncalibrated → Calibrated after its own registered record (NL-4) | estimated | Ensemble (W = 64) | ReferenceClass ε (pandemic, heat) | Public |
| Cremation rate | State/catchment | Ratio{Cremations/Deaths, channel} | × Year/Quarter | IntensiveWeighted by deaths | Transferred/Modelled | estimated | Quantiles | CatchAll (new dispositions, R8:43) | Public |
| Direct share of cremations | Catchment | Ratio | × Year | IntensiveWeighted | Assumed (family) | indeterminate when the decision flips | Interval | FlipMargin | Public |
| Provider share | Cluster/site | Ratio{Cases/CatchmentDeaths; def hash} | Catchment × Year | IntensiveWeighted; refused across def hashes | ModelledUncalibrated | estimated | Ensemble | FlipMargin | Tenant if tenant cases |
| Custody state | DecedentKey | Category{CustodyState} | Case × Instant | NonAdditive | Measured (scan) / Assertion (unscanned) | known/conflicted | Category | NotDecisionRelevant | Tenant-restricted |
| Unrefrigerated clock | DecedentKey | Duration | Case × Instant | NonAdditive | Derived from events | known/conflicted | point | — (requirement input to B6) | Tenant-restricted |
| Cooler capacity | Resource | Count{slots} | Resource × Instant | Additive within refrigeration class | Measured / Attested (inspection; authority only) | known | point | NotDecisionRelevant | Tenant |
| Remaining inventory (atlas) | Cemetery | Count{spaces, kind} | Site × Year | Additive within kind only | Transferred{aoa} or none | **unknown** default | Interval | ReferenceClass (density 3×) | Public |
| P(space occupied) | Space | Probability{occupied} | Space × Instant | expected count additive within kind | ModelledUncalibrated | estimated | Closed(Bernoulli) | CatchAll | Tenant |
| Saleable | Space | Category | Space | NonAdditive | — (designation is authority, NL-3) | known | Category | — | Tenant |
| Contract obligation | Contract | Money{basis: GuaranteedCostAtFulfilment, ccy} | Contract × ContractLife | Extensive within ccy + basis + as-of | Derived | estimated | Ensemble (cost path) | ReferenceClass (NPS, E297) | Tenant |
| Deposit requirement | Trust | Money{basis: Statutory(rule pack)} | Trust × Month | Extensive | Derived (items × rule) | known if items known; never "compliant" | point | NotDecisionRelevant | Tenant |
| Trust balance | Trust | Money{basis: FairValue\|Cost, as-of} | Trust × Instant | Extensive within basis | Measured (trustee statement) | unknown nationally | point/Interval | — | Tenant/Public aggregate |
| Drive time | (Origin, Site) | Duration{lane, vintage} | Pair × Vintage | NonAdditive | Derived (router) | estimated | point + lane | NotDecisionRelevant | Public (lane T) / ODbL (lane O) |
| Operating status | Site | Category{…} | Site × Year | NonAdditive | per proxy | **unknown** default | Category | — | Public |

★ Additions to the mining Claim:
- **basis and vintage inside `QuantityKind`**, so a residence–occurrence or vintage mix refuses at type level;
- **temporal support**, which is coded nowhere in mining (`fmine-claim/src/lib.rs:236-242`);
- **deathcare spatial supports**: Space, Section, Site, Cluster, Catchment{def}, BlockGroup/DA, County/CD, State/Province, Nation, Case and Contract.

### 6.10 Crate and module map (DESIGN; prefix follows B1, `fdcare-` per B1's beads, which B1 decides)

| Crate | Modules | Depends on | Milestone | Notes |
|---|---|---|---|---|
| `fdcare-world` | ids, custody, case, site, resource, space, right, contract, trust, market, discrepancy, observe (observation operator), project (projections) | claim crate (B1), std | M0 schema, M1 projections | Persisted formats (custody, space, contract events) are costly to change (Decision Contract): freeze them by M1 |
| `fdcare-atlas` | nodes, resolve (entity resolution), lanes (licence tiers, ODbL store), route (OSRM subprocess adapter; TIGER router), catchment, gaps, crosswalk (CT planning regions, Canada 2021→2026) | world, claim | M0 | OSRM runs as a **subprocess** (BSD-2); the ODbL store is a separate database file joined by `osm_id` only |
| `fdcare-demand` | population, mortality, nowcast, mix, share, reconcile (MinT), register (forecast registration hooks), spawn | world, atlas, claim; stats from the suite per B1 | M0 nowcast and registration; M1 mix and share; M3 spawn | All model outputs are Claims; no naked numbers (E013) |

That is three crates of the ≤ 12 allowed through M1 (E067). The gym (B3), decisions (B4) and the FA bridge (B1/B6) consume `fdcare-world` projections; they do not reach into registers.

### 6.11 Invariants (each a test)

- **INV-DC-CUST-1.** In truth and in records separately, every `DecedentKey` is in exactly one `CustodyState` at every instant, and per-resource occupancy equals the count of keys in that resource. This is a property test. A residual is a `StudyFault` in Sim and a refused commit in Real.
- **INV-DC-CUST-2.** Every transfer event carries token scans at both ends. A mismatch produces `conflicted` and opens a reconciliation case. It is never auto-resolved. Gated by GATE-CUSTODY-01, where planted swaps must be detected 100/100 and the count-only control must detect 0/100.
- **INV-DC-CUST-3.** Transitions into `InProcess`, `Interred`, `Released` and `TransferredOut`, plus identity verification, are constructible only with `ActRef::HumanAct` (or `Simulated` in Sim). The agent API has no constructor for either (B7 enforces).
- **INV-DC-CLOCK.** Refrigeration and embalming clocks are computed per key from events. Requirement evaluation is per case and tri-state, owned by B6. It is never a daily aggregate.
- **INV-DC-SPACE-1.** Per section × kind per period: developed = available + sold-unused + in-use + unusable. This holds in truth and in records separately, and a residual opens a case.
- **INV-DC-SPACE-2.** Remaining life is computed from sales of rights, not interments (E315).
- **INV-DC-SPACE-3.** `saleable` requires `HumanAct::DesignateSaleable`. A space with an open discrepancy cannot be designated.
- **INV-DC-OBLIG.** A transfer of a contract, right or trust changes the obligor, never the obligation (forestry F-12, plan:5716).
- **INV-DC-RULE.** A deposit requirement is Derived from contract items × the `RulePackRef` recorded at sale. A rule-pack change creates a new version. It never rewrites the past.
- **INV-DC-BASIS.** Deaths of different basis or vintage never sum. Rates aggregate only weighted by deaths of matching basis. Violations yield `Refused(SupportMismatch)`.
- **INV-DC-SUPP.** No export contains a WONDER-derived count of 1–9 or a rate derived from one (E321). This is checked by an export fuzzer.
- **INV-DC-LANE.** No T0-lane artifact contains an OSM-derived value. ODbL-lane joins happen by id only (E331, E371).
- **INV-DC-PII.** No register field holds a name, a date of birth with day precision, or an address of a decedent or family member. Beneficiaries are age band + sex. Fixtures are synthetic. This is a schema lint.
- **INV-DC-SHARE.** For each origin and segment, Σ_site P + P(outside) = 1, and the outside option is never omitted.
- **INV-DC-RENDER.** An atlas attribute in state `unknown`, `not_observable` or `indeterminate` renders the state, never a number (G-EXEC, E021).

### 6.12 Cost (Fermi; X-B2-1, inputs labelled there)

| Item | Size | Time / storage |
|---|---|---|
| Atlas nodes | ~210k sites; ~300k origins | trivial |
| Drive-time graph | 30.0 M K-nearest pairs + ≤ 0.6 B isochrone pairs + 0.2 B market pairs | ≤ 5.7 GiB; ≤ 0.7 core-h routing [U] |
| Demand field | 39.2 M cells per draw; 2.51 B for W = 64 | 9.3 GiB f32; BG support projected on demand (816 GiB if stored, refused) |
| FS-1 world | 291k events per 10-yr world | 0.83 GiB for W = 64 |
| FS-2 world | 150k–300k spaces; 960 monthly steps | ≤ 4.6 MiB of two-bit state per 64 draws |
| FS-3 company | ~2.2 M active funeral contracts (SCI scale) | 0.41 GiB per world at 200 B/contract; cohort projection of 211k cells |
| National ABM (refused) | 65.7 B events per 64 draws | 3.6 CPU-h (ASSUMED 200 ns/event); 2.87 TiB |

### 6.13 Bets (each with a falsifier and a milestone)

| Bet | Statement | Falsifier | Milestone |
|---|---|---|---|
| BET-B2-1 | County × age × sex × month residence deaths are the authority support; BG support is a projection from static age shares | 2010 → 2020 Census BG age-share drift makes 10-year catchment deaths err by more than the Poisson noise of the catchment | M3 (Census 2010 vs 2020 BG shares) |
| BET-B2-2 | Cluster/catchment is the robust volume support; per-home volume stays family-stacked | Tenant data predict per-home volume within Poisson noise with one β | M6, if a tenant exists; else it stands |
| BET-B2-3 | The record–truth gap is decision-relevant in FS-2 | No FS-2 policy ranking changes across the corruption axis [0, 3%] × {uniform, clustered} | M6 (KILL-B2-TRUTHSPLIT) |
| BET-B2-4 | Channel-decomposed mix (preneed elected disposition + at-need diffusion) forecasts served mix better than market mix alone | Over 8 registered SCI quarters (Q1-27…Q4-28), the channel model's CRPS ≥ the market-only CRPS. Descriptive only: n = 8 has no promotion power | M12 |
| BET-B2-5 | Lane T (TIGER, public domain) is close enough to lane O for catchment shares | Median absolute cluster-share difference > 2 pp across 10 metros | M3 |

### 6.14 Gates and kill criteria (arithmetic stated up front; one claim type per gate)

- **GATE-ATLAS-01 (Reconciliation, M3).**
  - Every node carries identity keys, `source_vintage` and `licence_tier`. `atlas gaps` is published. 0 naked numbers occur on non-known attributes in 10,000 random renders (deterministic).
  - Entity-resolution audit: ≥ 57 of 60 correct per state in CT, CO and NY. P(pass) is 0.997, 0.894, 0.647 and 0.137 at true precision 0.99, 0.97, 0.95 and 0.90 (X-B2-7).
- **GATE-DEMAND-01 (Performance of registered forecasts, M3 → M6).**
  - Weekly state-level nowcasts are registered before resolution and scored at the vintage + 8 weeks against BL-D0 on WIS.
  - Promotion needs a ≥ 10% WIS reduction and 80% coverage within [0.75, 0.85].
  - Power at ASSUMED sd 0.5 and ρ 0.3 across 52 jurisdictions is 0.61 / 0.86 / 0.95 at 26 / 52 / 78 weeks. The gate reads at 52 weeks and again at 78.
  - Annual county hindcasts have only n_eff 9.8–23.1 state-year blocks (X-B2-7), so they are **descriptive only, never a promotion gate**.
- **GATE-CUSTODY-01 (Known answer, M1).**
  - 100 planted identity swaps and 100 planted clock breaches go into count-conserving schedules (the X-B2-2 generator). The custody checker must catch 100/100 of each, and the count-only control must catch 0/100.
  - A deterministic checker has a miss rate of 0 or ≥ 1/100. At 1/100, P(pass) = 0.366, so any miss fails visibly.
- **GATE-SPACE-01 (Known answer plus calibration, M6).**
  - FS-2 synthetic registers cross q ∈ {0.5, 1, 2%} with {uniform, clustered}.
  - X-B2-4's arithmetic is reproduced as a KA.
  - The belief layer's 80% interval for the phantom count covers truth in 45–57 of 64 worlds per cell. P(pass) is 0.960 at true coverage 0.80, 0.540 at 0.70 and 0.058 at 0.60 (X-B2-7).
- **GATE-SPAWN-01 (Reconciliation, M6).**
  - Spawned FS-1 arrivals match the field's catchment intensity, with Poisson deviance per world-year |z| < 3.
  - Per-location annual volume falls within [150, 300], the band spanning E362/E338's 187–268.
  - The weekly CV is consistent with NB dispersion fitted on provisional data.
- **KILL-B2-SPAWN.** If GATE-SPAWN-01 fails twice at M6, the fallback named now is that focal worlds run their own calibrated arrival processes and the atlas and field ship as a separate public product. No coupling claim is made.
- **KILL-B2-TRUTHSPLIT.** If BET-B2-3 is falsified at M6, per-space belief collapses to section-level aggregates. Custody token binding stays, because it is a legal requirement, not a value bet.
- **KILL-B2-NUMBERS.** This one is not a gate; it is a standing refusal. No request, owner preference included, turns an `unknown` atlas attribute into a printed number without new evidence. The owner may ratify a different **rendering**, such as a map colour per knowledge state, but never imputation.

### 6.15 OPEN items (fail-closed defaults)

| ID | Item | Fail-closed default |
|---|---|---|
| OPEN-B2-1 | WONDER: are zeros shown and only 1–9 suppressed, or 0–9 (Digest correction 13)? | Store [0, 9]; never publish |
| OPEN-B2-2 | The WONDER API is national-only (E321); county pulls need the web form, and the terms for scripted form queries are unchecked | Manual pulls recorded with vintage; no crawler until terms are checked |
| OPEN-B2-3 | Canada CD-level deaths | Downscale provincial deaths by CD population × provincial age rates; ModelledUncalibrated |
| OPEN-B2-4 | State vital-statistics disposition tables (E375) | State mix ModelledUncalibrated; calibrate nationally plus SCI/CSV/TX |
| OPEN-B2-5 | Active-cemetery denominator (E375–E376) | Status `Unknown` unless evidenced |
| OPEN-B2-6 | ODbL status of OSRM matrices (E354) | Lane O outputs stay in the ODbL store |
| OPEN-B2-7 | Counts of BGs (242,335), DAs (57,936), CBSAs (935) and US counties (3,144) [U] | Fermi only; recompute at ingest |
| OPEN-B2-8 | Residence vs occurrence for first calls | Two Claims; summing them is refused (INV-DC-BASIS) |
| OPEN-B2-9 | Record-corruption parameters | Family [0, 3%] × {uniform, section-, era-clustered}; decisions that flip render Indeterminate |
| OPEN-B2-10 | TX crematory volumes are T2 (R6csv 3.03) | Internal calibration only; publish aggregates |
| OPEN-B2-11 | Household linkage for heritage | Population-level heritage stocks only |
| OPEN-B2-12 | NCHS VSRR archived 2026-11-18 (E323) | Snapshot WONDER Provisional weekly from now (B5 owns the schedule) |
| OPEN-B2-13 | Lane T speeds (MTFCC class speeds) | ASSUMED; BET-B2-5 tests them |

### 6.16 Interfaces to other passes (DESIGN)

- **B3 (gym).**
  - B2 supplies `WorldSpec{field_digest, flagship, footprint, truth_family_axes, spawn_seed}` and the observation operator.
  - Registers whose stocks the harness must mark at H: sold-unused rights, backlog contracts by cohort, care-fund corpus vs K, unsold developed spaces, and open `Discrepancy` items, which are never netted (E059).
  - The cluster is the replicate.
- **B4 (decisions).** Catchment-support projections of eligible deaths × disposition × share (B4:175). The resource register for capacity. The space register by kind for finite-inventory pricing. Contract cohorts for preneed and ALM.
- **B6 (law and accounting).** A `RulePackRef` on every contract and trust. Per-case clocks for requirement evaluation. Requirement outputs are tri-state and never "compliant".
- **B7 (agency).** The `ReservedAct` set and `ActRef::HumanAct` minting live outside agent reach. B2 verbs are read, explain, plan and prepare only.

## 7. Flagship check

- **FS-1 (metro cluster; FL or TX law).**
  - **Field.** Catchment deaths ≈ 9,715/yr (12 homes × 202.4, at an ASSUMED share of 0.25) come from county cells × BG shares × the Huff/nested-logit family. A FL metro inherits the 24 h refrigeration clock (E265) and per-item preneed deposits (E245). A TX metro inherits ch. 154 retention (E249) and a public per-crematory volume prior (E345).
  - **World.**
    - About 2,429 cases/yr and 291k events per 10-year world.
    - A cooler of 22 / 30 / 38 slots for B ≤ 1% at 2 / 3 / 4-day holds (X-B2-7; holds ASSUMED).
    - About 1,503 preneed contracts/yr with elected dispositions, so book mix lags market.
    - Per-case custody clocks and token binding (X-B2-2).
  - **Honesty.** Share is authority at cluster support, where a 1 pp drop is detectable in 1.2 yr. Per-home volume is a projection with a median 17.8% structural spread, which is wider than its 4.6% Poisson noise (X-B2-3).
  - **Gaps.** Direct vs ceremonial split, outside-option share, corruption rates.
- **FS-2 (cemetery estate).**
  - The space register has 150k–300k spaces with physical and legal state, plus rights as contracts.
  - At SCI ratios FS-2 has 12,222 available developed spaces and 74,800 undeveloped capacity. Sell-out comes in 48–145 yr at 1,800–600 sales/yr, which falls in the 30–80 yr horizon only at higher sales. That is a planted horizon problem for B3.
  - The sold-unused base grows by S − I a year (E315).
  - With phantom q = 1%, unverified selling yields 122 expected double sales. The belief layer's section profile is the decision lever (98 vs 12 found at 10% effort).
  - Perpetual-care adequacy K = m/(r − g) (E390) reads from the trust register.
- **FS-3 (company).**
  - Contracts are one schema, with cohorts as a projection: about 2.2 M active contracts at SCI scale against 211k cohort cells.
  - The atlas provides acquisition-target catchments and distance to markets.
  - Trust balances are company-level only (§3.8). Ontario BAO variants use the 100% trusting rule (E252).
  - SCI/Carriage quarterly KPIs are the field-level resolution streams: comparable services, cremation rates, average revenue (E207–E209, E233).
- **Falsifier (b).** Five decisive B2 quantities lack free data (§3.8): node-level volume, remaining inventory, per-entity trust balances, direct-vs-ceremonial split and record-corruption rates. All five are represented as knowledge states, family axes or Indeterminate. None is hidden behind an imputed number.

## 8. Plan-ready summary

- **Verdict.** H-E (third alternative), amended, is the design. H-D supplies the authority form. H-C is the national demand layer. H-A supplies the epistemic substrate only. H-B is used only for focal worlds. H-F is killed: the registry graph survives with knowledge states.
- **Layers.**
  - **Atlas**: national registry graph and drive-time edges.
  - **Field**: county/CD × age × sex × month demand, channel mix and share; W = 64 draws; registered forecasts.
  - **Worlds**: event registers spawned from a field digest; sealed truth plus operator records in Sim; records plus evidence form a belief in Real.
- **Registers (append-only).**
  - custody (`DecedentKey`, token scans, `ActRef::HumanAct` for reserved acts);
  - case (provider-scoped);
  - site and resource;
  - space and right (Cemetery → Section → Space; physical × legal state);
  - contract (items, funding, guarantee, `RulePackRef` at sale, elected disposition);
  - trust;
  - market (`CatchmentDef` and `MarketDef` hashes).

  Everything else is a projection.
- **Discrepancy stock.** IdentityMismatch, ClockBreach, PhantomAvailability, UnrecordedInterment, DoubleSale, DepositShortfall. Never netted; closed by humans.
- **Crates (prefix per B1).** `fdcare-world`, `fdcare-atlas` (OSRM as a subprocess; TIGER router; ODbL store separate) and `fdcare-demand` (population, mortality, nowcast, mix, share, reconcile, register, spawn). That is 3 of the ≤ 12 allowed through M1. Freeze event formats by M1.
- **Claim additions.** Basis and vintage in `QuantityKind`; temporal support (MMWR week, month, contract life), which mining's code lacks (`fmine-claim/src/lib.rs:236-242`); and deathcare spatial supports (Space, Section, Site, Cluster, Catchment{def}, BG/DA, County/CD, State/Province, Case, Contract).
- **Invariants.** CUST-1/2/3, CLOCK, SPACE-1/2/3, OBLIG (F-12), RULE, BASIS, SUPP (never publish 1–9), LANE (ODbL by id only), PII (age band + sex only), SHARE (outside option mandatory), RENDER (states, not numbers).
- **Demand methods.**
  - Cohort-component population (US built; Canada 17-10-0162 as a prior).
  - Hierarchical small-area mortality with Li–Lee and MinT.
  - Chain-ladder nowcast on snapshotted provisional vintages.
  - Cohort–religion–region mix with a stacked ceiling, split by channel.
  - The direct-vs-ceremonial split as a family axis.
  - Huff → nested logit with population-level heritage, outside option and segment sub-markets.
- **Routing.** Lane O is OSRM on OSM (ODbL store). Lane T is a TIGER public-domain router (T0). Store K = 25 nearest per type (30 M pairs, 0.22 GiB), ≤ 60-minute edges (≤ 4.7 GiB) and site × CBSA (0.73 GiB); never a dense matrix (235 GiB).
- **Costs.** Field 9.3 GiB per 64 draws. FS-1 0.83 GiB. FS-2 under 5 MiB. FS-3 0.41 GiB per world. The national ABM is refused on identifiability, not compute (3.6 CPU-h, 2.87 TiB).
- **Gates.**
  - GATE-ATLAS-01 (M3): 57/60 audit; P(pass) 0.894 at p = 0.97, 0.137 at 0.90; 0 naked numbers.
  - GATE-DEMAND-01 (M3 → M6): 52 jurisdictions; power 0.86 at 52 weeks, 0.95 at 78; county annual hindcast descriptive only (n_eff ≤ 23).
  - GATE-CUSTODY-01 (M1): 100/100 planted swaps and breaches; count-only control 0/100.
  - GATE-SPACE-01 (M6): coverage 45–57 of 64; P(pass) 0.960 at 0.80, 0.058 at 0.60.
  - GATE-SPAWN-01 (M6): Poisson |z| < 3; per-location 150–300 cases/yr.
- **Kills.**
  - KILL-B2-SPAWN: decouple and ship the atlas/field as a separate product.
  - KILL-B2-TRUTHSPLIT: per-space belief becomes section aggregates; custody binding stays.
  - KILL-B2-NUMBERS: a standing refusal to impute unknown atlas attributes.
- **Bets.** BET-B2-1 BG projection (M3); BET-B2-2 cluster support (M6); BET-B2-3 the gap matters (M6); BET-B2-4 channel mix (M12, descriptive); BET-B2-5 lane T within 2 pp (M3).
- **Falsifier (b) for B2.** It fires for node-level volume, remaining inventory, per-entity trust balances, direct-vs-ceremonial split and record-corruption rates. All five become knowledge states, family axes or Indeterminate.
- **OPEN (fail-closed).** B2-1 suppression [0, 9]; B2-2 no WONDER crawler; B2-3 CD downscale; B2-4 state mix uncalibrated; B2-5 status Unknown; B2-6 OSRM in ODbL; B2-7 [U] counts; B2-8 two bases; B2-9 corruption family; B2-10 TX T2; B2-11 no household records; B2-12 snapshot provisional now; B2-13 lane T speeds.
- **Hand-offs.**
  - B3: WorldSpec, truth axes, terminal stocks to mark, cluster as replicate.
  - B4: catchment D × mix × share, resources, space register, cohorts.
  - B6: RulePackRef, per-case clocks, tri-state requirements.
  - B7: ReservedAct and HumanAct minting outside agent reach; B2 verbs read, explain, plan and prepare only.
