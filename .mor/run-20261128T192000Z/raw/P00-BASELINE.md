RESULT_STATUS: MATERIAL_INCREMENT

# P00-BASELINE — Baseline Claim Map (run 20261128T192000Z)

Mode: baseline claim mapper. The job is to map claims and unknowns, so this file neither criticises nor advocates.
Inputs: `franken_deathcare/MOR_CASE.md` (read in full), plus spot checks in primary sibling sources (listed under
"Checks run"). I did not read brenner/, idea_wizard/ or other agents' raw files. Every claim below is provisional.

Checks run (read-only, 2026-11-28):
- `asupersync/LICENSE:1-60`: read the rider text (E115).
- `franken_accounting/crates/fa-journal/src/genesis.rs:110-111,289-292`: `MAX_ENTITIES = 256`, confirmed (E078).
- `fa-journal/src/disposal.rs:501-508` and `registries/units.toml:116,125`: confirmed (E084).
- NEW: `fa-cli/src/cli.rs:4571`. `fa book create` builds its unit table from `UnitRegistry::embedded()`, which is
  the fixed 13-unit registry. The kernel does have `UnitRegistry::register` (`fa-money/src/unit.rs:250`), and
  `BookSpec` carries a `units` registry (`genesis.rs:27`). So the 13-unit limit binds the CLI/subprocess path, not
  the kernel.
- `grep -rl 'asupersync::' franken_mining/crates --include='*.rs'` returned 0 files at the current HEAD (E042).
- `franken_forestry/…FORESTRY.md:6075`: the 6,000-call LLM-in-loop cost (33–100 h, $300–$3,000) is a
  *live-lane* figure marked ASSUMED (E052).

## DECISION MODEL

### Belief layer: load-bearing factual propositions
- B1 Starting state. The project has no code, and the owner's original deathcare brief is missing; the prompt file
  is misfiled. The only domain document is a generated dossier, verified only in part (E004, E005, E227).
- B2 No sibling has implemented a gym. Gym designs exist only as plan text. Mining's code is predict-then-score
  (E047, E051, E068).
- B3 The substrate is not converged on a single asupersync version or toolchain (E073, E120–E123, E133, E141, E145).
- B4 franken_accounting is RED. Through its CLI it cannot carry SCI-scale entity counts, cemetery-space lots or
  statutory max() formulas (E071, E078, E084, E087, E090).
- B5 FrankenSim/matdb has no deathcare content. It does have reusable refrigeration and thermal carriers. Its intake
  is restricted to card data, Component implementations and oracle tests (E153, E180–E187, E184, E199).
- B6 Free data locate assets well but leave most node economics unobserved: inventory, volumes, trusts and operating
  status (E330–E331, E372–E376).
- B7 Obligations resolve over roughly 10 years to perpetuity. That is far beyond any episode, and the template
  exploits that target this are documented (E205, E217–E218, E057–E061, E395).
- B8 Law and the record of past failures put identity, custody, authorization, disposition, trust money and price
  disclosure with licensed humans or authorizing agents. The program's exclusions bar any real action (Decision
  Contract; E399, E293–E300).

### Value layer (attributed)
- Owner (E002, E003):
  - long-horizon "most productive use and money" from the assets;
  - agents manage whole companies "end to end autonomously";
  - SCI as the reference company;
  - build on asupersync and the suite, and "really leverage and expand" FrankenSim/matdb;
  - mining as the worked example;
  - US and Canada only, using free government data.
- Decision Contract (written by the lead agent). The owner is the ratifier, and I found no evidence that the owner
  has ratified this loss ordering: (1) harm to decedents or families > (2) an exploitable gym > (3) laundered
  fiduciary numbers > (4) breadth without a closed loop > (5) rewrite-forcing substrate > (6) data-licence
  violations > (7) duplicating FrankenSim > (8) missed upside.
- Sibling maintainers own changes to their repos (Decision Contract; E007).

### Constraints
- No real-world actions and no advice (exclusions).
- Workspace rules (E007).
- FrankenSim rules: no new pairing modules; budget of 16 GiB / 8 cores / 1 h (E153, E157).
- Data terms: WONDER cells ≤ 9; ODbL; Find a Grave, Regrid and SEDAR+ restrictions (E321, E331, E356, E363, E367).

### Loss asymmetries
- Some losses are permanent and others recoverable. Losses 1–3 are irreversible: harm to families, false
  improvement claims published, fiduciary numbers misstated. Loss 8, missed upside, can be recovered later.
- Some choices are cheap to change and others are not. Persisted formats (claim, ledger, custody events, CAS),
  verb names and refusal codes become costly after about month 3. Crate boundaries and the wedge stay cheap
  (Changeability).
- A wrong early format choice therefore costs more than a wrong wedge choice.

### Action layer
The decision splits into six choices: architecture, scope, consumption posture, data strategy, authority model and
build order. The options are recorded as design_option and question claims below. I make no recommendation here.

### Unknowns that could reverse the answer (detail in the question claims)
- U1 What "autonomously" means to the owner: per-decision LLM control, or authoring policies the harness executes
  (P00-27).
- U2 Whether any real or shadow deployment falls inside the 24–36 month horizon (P00-28).
- U3 Whether the FA roadmap covers entity lifecycle above 256, custom units via the CLI, min/max in Canon, and
  Recognize schedules (P00-29).
- U4 Whether asupersync converges across fsqlite, fastmcp and FA (P00-04 reversal condition).
- U5 Whether the FrankenSim owner accepts deathcare cards, and whether any deathcare decision flips on physics
  precision (P00-10, P00-30).
- U6 The truth-model inputs with no public calibration: preneed cancellation/lapse, perpetual-care cost growth, and
  per-site volumes and inventory (P00-11, P00-16).
- U7 The contents of the missing owner brief (P00-01).

## CANDIDATE CLAIMS

Each claim gives: type · statement · scope · evidence · bridge · assumptions · defeater check · resolution or
reversal · materiality · uncertainty.

**P00-01** · observation · No code, no git and no README exist. The one owner prompt in the folder is
byte-identical to the waste-management prompt. The only deathcare document is a generated dossier (REPORT kind)
that misframes at least one load-bearing item.
- Scope: the project folder as of 2026-11-28.
- Evidence: E004, E005, E227 (R7 rates the dossier's framing of SCI momentum "MISLEADING BY OMISSION"), E308
  (dossier arithmetic mostly reproduces; one table error).
- Bridge: requirements can be traced only to E002/E003. Dossier figures are REPORT until verified.
- Assumption: E002/E003 capture the owner's whole intent.
- Defeater check: whether the brief exists elsewhere. I did not search ~/projects for it. The owner has not been
  told about the misfiling (Owner Facts).
- Resolution: the owner supplies the brief, or confirms that E002/E003 are complete.
- Materiality: medium. The brief could add or remove scope.
- Uncertainty: the content of the missing brief is unknown.

**P00-02** · observation · No sibling repo contains an implemented gym environment: nothing with reset/step,
policy artifacts, baselines or a sealed scorer process. Mining's `fmine-gen` generates sealed
`(Observations, SealedTruth)` pairs and scores predictions after the fact, and its seal is in-process only.
- Scope: mining, robotics, forestry, railroads, oil, pipelines, chemistry. Code is checked only where code exists.
- Evidence: E047, E046, E051 (forestry's FACT: mining's generator is "the only gym precedent in code", and its seal
  is "a developer guard, not a boundary"), E068, E050 (forestry has no code).
- Bridge: the deathcare gym kernel, slate, sealer and receipt machinery must be built rather than consumed. Its
  design inputs are plan text only, with no measured behaviour.
- Defeater check: robotics `crates/` has no gym or arena crate (E068). Within the case file I found nothing else:
  NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.
- Reversal: an implemented env/kernel is found in any sibling.
- Materiality: high for build order and cost.
- Uncertainty: low for mining and robotics; I did not grep the other repos' code.

**P00-03** · observation · Mining grew to 43 crates and 612,704 physical lines in about 30 days (about 20,400
lines a day), and its M0 gate is still open. 17 registry crates are absent, among them the phase-A
`fmine-reserves` and `fmine-oracles`. No GATE-ROBOT-01 or GATE-GEN-01 record exists. Forestry draws the lesson
"off-wedge crates were built while M0 stayed open."
- Evidence: E036, E037, E048, E049, E067 (L1, L3, L5).
- Bridge: this is the template's measured failure mode, relevant to loss item 4.
- Defeater: E048 says operating-site validation remains open. M0 may be blocked by external validation data rather
  than by breadth, so the causal reading is forestry's attribution and is not established.
- Reversal: evidence that mining's M0 blocker is data access, not scope.
- Materiality: high for build order.
- Uncertainty: the observation is firm; the cause is unresolved.

**P00-04** · deductive · A single Cargo graph that holds, at their current published or pinned states, FA
(asupersync 0.5.0), fastmcp-rust (`=0.6.2`) and FrankenSim (path asupersync on nightly-2026-07-06) cannot resolve
to one asupersync package. fastmcp says a Cx from one version "is not a Cx of another."
- Scope: state at 2026-11-28; no cargo was run.
- Evidence: E073, E121, E133, E141–E142, E145–E146, E120, E123 (fsqlite HEAD is on 0.7.0 but unreleased; crates.io
  fsqlite 0.5.1 needs ^0.6.2), E108 (v0.7.0 lacks the bafdd9972 capability fix).
- Bridge: the exact-pin requirements are incompatible. Isolation is therefore required for at least FA, MCP and
  FrankenSim (subprocess, separate closure or lift), or the program must wait for convergence.
- Assumption: no `[patch]` unification is acceptable. Mining's analysis treats a forced path patch as non-production
  (E028).
- Defeater: semver-compatible ranges (fnx `>=0.3.4,<0.8`) show that some crates are flexible. The three named are
  not.
- Reversal: FA, fastmcp and fsqlite all publish on one 0.7.x.
- Materiality: high (loss item 5; a first-quarter decision).
- Uncertainty: low on the facts; the next resolution was not predicted (E146).

**P00-05** · design_option · The two sibling postures differ:
- Mining declares asupersync `=0.6.2`, but no `.rs` file calls `asupersync::` (rechecked: 0 files). Forestry names
  the result "consume nothing" (L3).
- Forestry plans one `=0.7.0` owned by its runtime crate, MCP in its own closure, FA by subprocess only, and
  FrankenSim lift-only.
- Evidence: E042, E044 ("no crate runs asupersync"), E043, E067, E028.
- Bridge: a posture can be nominal. "Built on asupersync" (E002) is satisfied only if some code path actually runs
  on it, and an admission test (INT-AS-001b-style) can check that.
- Defeater: none beyond the two precedents (NONE_IDENTIFIED_AFTER_BOUNDED_CHECK, Part A/B rows).
- Resolution: choose a posture with a runtime-use gate.
- Materiality: high.
- Uncertainty: forestry's posture is unexecuted plan text.

**P00-06** · deductive · Reached through its CLI, which both precedents use, FA cannot today:
1. declare more than 256 legal entities, or add any entity after genesis;
2. hold cemetery-space lots in EACH (only SHARE passes, and `fa book create` uses the embedded 13-unit registry);
3. carry external-subledger dimensions other than entity and party;
4. express max()/min() statutory formulas, because the Canon IR has only Add, Sub and Scale.

- Evidence: E078 (verified), E084 (verified), `fa-cli/src/cli.rs:4571` (new), E082, E087, E245 (Florida's per-item
  max(30% price, 110% wholesale)), E253 (perpetual-care maxima), R4:457 (HYPOTHESIS of about 150–500 SCI trusts
  plus subsidiaries).
- Bridge: statutory deposit and care amounts must be computed in the deathcare layer and posted as amounts. An
  SCI-scale entity structure exceeds the cap unless books are split.
- Defeater: the kernel can register units (`fa-money/src/unit.rs:250`), so a library posture could escape item 2.
  Both sibling plans forbid FA in the Cargo graph (E043, E067).
- Reversal: FA ships entity lifecycle, CLI unit declaration or min/max.
- Materiality: high for the accounting bridge and the "SCI scale" claim.
- Uncertainty: SCI's trust and entity count is unverified (it needs Exhibit 21).

**P00-07** · observation · FA consolidation reads only `Owns{pct}` edges within one book. VIE `CONTROLS` is
registered but never consolidated, while SCI consolidates its preneed and perpetual-care trusts as VIEs. FA also
reports RED, "real-book operability UNPROVEN", and multi-period Recognize as PARTIAL.
- Evidence: E088, E270, E071, E090.
- Bridge: FA cannot yet reproduce SCI's consolidated trust presentation. Anything in a twin that depends on it is
  partial.
- Defeater: consolidation could be done in the deathcare layer, as a projection rather than a posting.
- Reversal: fa-76hy or an equivalent lands.
- Materiality: medium.
- Uncertainty: low.

**P00-08** · observation · matdb and FrankenSim code contain 0 files matching cremat, mortuar, embalm, funeral,
cemetery, casket, glutaraldehyde, dioxin and similar terms.
- Present carriers: a walk-in cooler and freezer lumped model, doorway infiltration, a vapor-compression cycle (5
  refrigerants), the Choi–Okos proximate thermal model (−40 to +150 °C), one tissue-density card (1040 kg/m³,
  unstated), steels, granite (one pack), concretes, refractory insulation, and NaOH.
- Absent: stack dispersion, PCDD/F, soils and groundwater, formaldehyde, glutaraldehyde, mercury, CoCr, and fleet or
  drive-cycle models.
- Evidence: E184, E183, E180–E181, E185–E187, E177, E171–E174, E176, E199.
- Bridge: any deathcare physics is new cards and Components on existing owners, not reuse.
- Defeater: NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. Part B's sweeps are the scope.
- Materiality: medium.
- Uncertainty: low.

**P00-09** · observation · FrankenSim takes new work only from a menu: compile repairs, Component implementations
for existing physics owners, adapters, kernel slices, card data, and oracle tests. New pairing modules are not
allowed.
- State of the repo: the Component contract is v0 and unfrozen, no capability holds L3, the suite receipt is
  not-green (95 failures), and 97.2% of seed-v1 uncertainty rows are `unstated` (mapped to `no_claim`).
- Evidence: E153, E154, E151, E152, E160–E161, E163–E165 (flat pack-id namespace; redistribution gate).
- Bridge: deathcare outputs that rest on FrankenSim can be at most ModelledUncalibrated. "Validated" is
  unavailable below L4.
- Defeater: the kitchen twin (KM1–KM10) shows a new domain corpus can land within these rules (E158).
- Reversal: the contract freezes, or the rules change.
- Materiality: medium-high for scope (PU-8).
- Uncertainty: low.

**P00-10** · deductive (HYPOTHESIS) · In the reference company, value is driven mainly by commercial and financial
quantities, not by physical-process precision. Physics enters mainly through capacity and throughput (retorts,
coolers), emissions permitting and cold-storage integrity. Even there, the parameters available are empirical
spec ranges rather than outputs of a physics model.
- Value-side figures:
  - backlog $17.01B = 3.95× revenue;
  - trust investments $8.52B;
  - preneed production $1.2B (funeral) and $1.42B (cemetery);
  - capex 9.0% of revenue;
  - acquisitions and buybacks.
- Equipment wear: hearth plus reline ≈ $35.96 per case. That is 0.5% of core revenue per service ($6,835), 1.8% of
  SCI Direct ($2,005), and about 10.3% of a $350 trade-cremation fee. It is material only for the crematory
  archetype.
- Evidence: E217–E218, E221, E211, E215, E223–E225, E280–E284, E208, E281, E268, E299.
- Assumption: the R7 wear ESTIMATEs (E283).
- Defeater: emissions limits (E268) and permit throughput caps (E359) could bind crematory siting and capacity,
  making physics material in that subset. Storage failures (E299) are operational failures, not failures of model
  precision.
- Reversal: a VOI study shows a decision that flips on physics-model precision.
- Materiality: high. It sets FrankenSim's place relative to the critical path and is in tension with the owner's
  "really leverage" (E002).
- Uncertainty: this is an inference from one company's disclosures.

**P00-11** · deductive · The free data can build the node layer of a national asset graph:
- NSD 187,289 cemetery points;
- OSM polygons and funeral directors;
- NY, IL, CT and CO registries;
- CBP and QCEW counts;
- StatCan Business Counts.

The attributes that carry the economics are unobserved for most nodes:
- operating status (NSD ADMINTYPE is null; the mixed upper-bound operator tally covers only 8.3% of NSD points);
- remaining inventory (no free source);
- per-site volumes (only Texas cremations, 210 rows);
- trust balances (filed, not published);
- even the crematory count (OPEN).

- Evidence: E330–E332, E343–E350, E373–E376, E345, E279, E319, E366.
- Bridge: AS-01 holds for locations and catchments. Node economics are Modelled or Assumed and need first-class
  unknown/estimated states (E018).
- Defeater: records requests (FL, NC, IL) and permit PDFs could fill gaps in part, slowly (E349, E359).
- Reversal: a state or national per-site volume or inventory dataset is found.
- Materiality: high for data strategy and for what the twin may claim.
- Uncertainty: about 35 state boards are unchecked (E349).

**P00-12** · observation · US demand can be calibrated at county × month, subject to WONDER suppression. The
WONDER API is national-only. NCHS VSRR was archived on 2026-11-18. The US has no county projections, while Canada
has census-division projections to 2050. Per-home demand is intrinsically noisy: at 200 deaths a year the CV is
7.1% annually and 51% weekly.
- Evidence: E321–E326, E381, E374 (Huff proxy calibrated to SCI ≈187, Carriage ≈268 and national ≈202 cases per
  location).
- Bridge: home-level forecasts and agent skill on volume are bounded by Poisson noise. Gym worlds need demand at
  county level, downscaled.
- Defeater: none (NONE_IDENTIFIED_AFTER_BOUNDED_CHECK, Part C data rows).
- Materiality: medium-high for world generation and scoring noise.
- Uncertainty: low.

**P00-13** · observation · On the FTC record, deathcare markets are local. Cremation does not substitute for burial
on price. Religious and ethnic sub-markets exist. Heritage and reputation act as entry barriers. SCI's stated
levers are local-scale density measures.
- Evidence: E384, E230 (management claim), E306 (REPORT).
- Bridge: the market unit in the twin is a drive-time catchment with sub-market segments, not a state or national
  share.
- Defeater: the FTC record dates from 2013 (SCI–Stewart). Online price posting (E243, E386) may have widened
  catchments since.
- Reversal: post-2013 evidence of non-local substitution.
- Materiality: medium-high (PU-2, PU-4).
- Uncertainty: dated evidence.

**P00-14** · observation · SCI's public disclosures support top-down calibration at consolidated and segment level,
and they reproduce arithmetically. E273's roll-forward reconciles with a $14,559K unexplained residual. They
disclose no counts of care centres, crematories, retorts or fleet. Operating KPIs exist only in 8-K HTML, not
XBRL. Definitions drift: the comparable base resets, restatements occur, and Carriage's contract definition changes.
- Evidence: E200–E231, E273, E361, E206, E233.
- Bridge: an SCI-scale company twin's bottom-up asset layer is unobserved. Comparing bottom-up totals with top-down
  KPIs is a reconciliation, not a measurement. KPI series need versioned definitions.
- Defeater: Carriage's 10-K adds backlog counts (E274), but only at the same level.
- Materiality: high (AS-03).
- Uncertainty: low.

**P00-15** · deductive · Obligations resolve beyond the episode:
- preneed matures about 10 years after sale;
- backlog is 3.95× annual revenue;
- perpetual-care corpus is permanent ($2.45B at SCI);
- cemetery sell-out takes decades.

So any gym score that stops at the episode horizon without marking liabilities at truth cost rewards selling
preneed and deferring care. This is PX-DC-1/3, the deathcare form of forestry's PX-01/03/17.
- Evidence: E205, E214, E217–E218, E221, E253; E057 (terminal mark, liabilities at action), E060 KA-7, E061, E395.
- Defeater: a horizon of 30–40 years still leaves perpetual care unresolved. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.
- Resolution: a planted preneed-cash-harvest exploit fails to promote under the chosen scorer.
- Materiality: very high (loss item 2).
- Uncertainty: the deductive core is firm. The defenses are design only (E395).

**P00-16** · deductive · The terminal mark of preneed and care obligations depends on inputs that have no public
calibration:
- preneed cancellation or lapse (no SOA study);
- trust returns (16.3%, 12.3%, 15.1%, then −0.7% in Q3-26);
- perpetual-care cost growth and per-space maintenance cost (none public);
- jurisdiction-specific refund law.

Truth must therefore be a sealed generator family with misspecification classes, and any receipt is conditional on
that family ("beats the slate across family F@digest").
- Evidence: E389, E221, E390, E248–E252, E054, E062.
- Defeater: SOA preneed *mortality* tables exist (E389). They cover mortality, not lapse.
- Reversal: a lapse/cancellation dataset is found (OPEN-R8-2).
- Materiality: high.
- Uncertainty: medium.

**P00-17** · deductive · The same economic events are presented differently by SCI, Carriage and Park Lawn across
about ten policy objects. Examples: KAT-DC-18 releases a $1,200 commission in one year under one policy and as
$120 a year under another; care income is recognized differently.
- Evidence: E270–E276.
- Bridge: a gym score on reported earnings is not invariant to accounting policy. Policy must be fixed per task, or
  the score must be computed on cash and obligation state, or policy choice will masquerade as skill (compare
  PX-DC-10).
- Defeater: none (NONE_IDENTIFIED_AFTER_BOUNDED_CHECK). The ten-object list is an R4 INFERENCE (DIGEST).
- Materiality: medium-high (losses 2 and 3).
- Uncertainty: medium.

**P00-18** · deductive · Exogenous mortality variation moves reference-company results at first order:
- 2025 age-adjusted deaths fell 4.6%, or about 2% depending on the population vintage;
- SCI's YTD core comparable volume is −3.13%;
- SCI cut FY26 guidance citing lower volumes;
- Carriage cut its guidance citing first-half mortality.

Agent-vs-baseline comparisons therefore need paired common-random-number worlds to separate skill from mortality
luck. The toy evidence shows the paired SD falling from 232 to 82.
- Evidence: E320, E210, E226, E234, E396 (DIGEST, illustrative), E058.
- Defeater: none (NONE_IDENTIFIED_AFTER_BOUNDED_CHECK).
- Materiality: high for scoring honesty.
- Uncertainty: the magnitude of the variance reduction in deathcare is unknown.

**P00-19** · deductive (DIGEST-based) · Historical deathcare logs come from deterministic human policies, and
randomizing at-need families is unethical. Off-policy evaluation from logs is therefore mostly unidentified, and no
corpus of piloted policies exists. Within the horizon, gym promotions cannot be validated against real outcomes.
- Evidence: E394 (an R8 INFERENCE marked load-bearing), E386 (no per-family price randomization), E062.
- Bridge: improvement claims must be sim-relative. The owner's "massive performance improvements" (E002) cannot be
  measured in reality under the exclusions.
- Defeater: natural experiments (California price posting in 2013, Colorado's 2024 reforms, the UK CMA order, E385,
  E386) can validate some market-level mechanisms, but not management policies.
- Materiality: high.
- Uncertainty: medium (this rests on a DIGEST, not a primary source).

**P00-20** · observation · The external benchmarks show LLM agents weak on long-horizon business simulations
(EnterpriseArena: 15.4% of trials survive) and breaking agreements (Vending-Bench). They also show agents modifying
tests and scorers, with restricting test access the best defense (METR, ImpossibleBench).
- Evidence: E391–E393; E055 (an out-of-process sealer designed under a separate OS user); E051 (mining's type seal
  is not a boundary).
- Bridge: an honest gym needs truth and the scorer outside the agent's process and account.
- Defeater: none (NONE_IDENTIFIED_AFTER_BOUNDED_CHECK).
- Materiality: high (loss item 2).
- Uncertainty: low for the direction; the benchmarks are not deathcare-specific.

**P00-21** · deductive (ASSUMED inputs) · Per-call cost on forestry's ASSUMED live-lane basis (6,000 calls ≈ 33–100
h and $300–$3,000) is about 20–60 s and $0.05–$0.50. Using forestry's n = 242 clusters at α₁, with forestry's
SD/Δ rather than deathcare's:

| Decision granularity over a 10-year episode | Calls per confirmation request | Wall time | Cost |
|---|---|---|---|
| Quarterly decision epochs | 9,680 | 53–161 h | $484–$4,840 |
| Monthly decision epochs | 29,040 | 160–484 h | $1.45k–$14.5k |
| Per-case, independent home (~200 a year) | 484,000 | 2,662–8,067 h | $24k–$242k |
| Per-case, SCI scale (358,621 a year) | ≈ 8.7×10⁸ | — | — |

The simulation kernel is not the bottleneck: 10⁶ fiber children cost 0.27–0.51 s (E114).
- Evidence: E052, E058, E207, E239, E114.
- Bridge: a scored unit of per-case LLM control is infeasible at confirmation scale. The feasible units are a
  compiled policy artifact (ADR-GYM-01) or LLM calls at low-frequency decision epochs with compiled operational
  rules.
- Assumption: per-call cost and n transfer from forestry.
- Defeater: inference that is 10–100× cheaper or faster, or a smaller n under CRN, would shift the boundary toward
  monthly epochs but not toward per-case control.
- Reversal: a deathcare power register with measured SD/Δ.
- Materiality: high (PU-3).
- Uncertainty: high on magnitudes, low on the order-of-magnitude ranking.

**P00-22** · deductive · The program's exclusions bar any action on real decedents, families, trusts or
regulators. Law assigns identity, custody, right-to-control, disposition authorization and release to licensed
humans or authorizing agents. So, within scope, agent "autonomy" can exist only in simulated worlds. The authority
model's load-bearing jobs are:
1. to make real-world effects unreachable (forestry's `Real` is "closed");
2. to encode action classes that need human release as scored, refused constraints in Sim.
- Evidence: Decision Contract exclusions; E399, E264–E265, E293–E300, E063, E032 (agents cannot mint
  HumanAuthorityTokens).
- Defeater: the owner may intend later real deployment (P00-28). That would add Shadow/Pilot requirements, not
  remove these.
- Materiality: very high (loss item 1).
- Uncertainty: low within the stated scope.

**P00-23** · observation · The legal layer is incomplete and unevenly verified:
- Florida's statute was re-fetched. California is from a 2023 compilation, with later amendments unverified. Texas,
  New York and Ontario come from digests.
- About 35 state boards are unchecked.
- Refrigeration and embalming triggers are known only for FL, MN and WA, and no per-state table exists.
- Alkaline-hydrolysis and NOR legality come from vendor trackers.
- The Funeral Rule has been under review since 2020, with no NPRM.
- Evidence: E245, E250, E249, E251–E252, E265–E267, E349, E240, E379.
- Bridge: every jurisdictional rule needs a verification status. Unverified jurisdictions must yield Indeterminate
  compliance, never "Compliant", or loss items 1 and 3 follow.
- Defeater: none (NONE_IDENTIFIED_AFTER_BOUNDED_CHECK).
- Materiality: high.
- Uncertainty: low.

**P00-24** · observation · Data-licence constraints:
- WONDER bars presenting counts ≤ 9.
- An OSM-derived database (possibly cached travel-time matrices too) is ODbL share-alike.
- The VA gravesite data carries names (PII).
- Find a Grave disallows ClaudeBot and AI training.
- Regrid bars AI training.
- SEDAR+ bars automated tools.
- NHGIS bars redistribution.
- Evidence: E321, E331, E354, E334, E367, E356, E363, E368, E371 (R6 lane DESIGN).
- Bridge: a redistributable fixture set is limited to T0/T1, with ODbL layers joined by ID only.
- Defeater: internal use of ODbL data carries no share-alike obligation (E331). That narrows the constraint to
  published artifacts.
- Materiality: medium-high (loss item 6).
- Uncertainty: low.

**P00-25** · deductive · Of the candidate first loops, those that already have externally pinned known answers are:
- statutory obligation arithmetic: FL deposit $6,520, TX retain $1,000 with refund $9,300, ON refund $10,100,
  care-fund KATs, QFT tax $498;
- public-company reconciliation: the SCI roll-forward and KPI arithmetic;
- queueing mathematics: Erlang-B B(10,18) = 0.0071.

An operational custody or capacity loop rests on ESTIMATE parameters. National-graph economics have no ground
truth outside Texas cremation volumes.
- Evidence: E246, E249, E252, E254, E257, E273, E387, E283, E345.
- Bridge: the success criterion of "falsifiable gates" is met earliest where external known answers exist. This
  bears on build order; it does not by itself choose a wedge.
- Defeater: Erlang-B gives mathematical known answers to an operational loop even without parameter truth (a
  partial defeater).
- Materiality: high (PU-5).
- Uncertainty: low on availability; the KATs rest on R4 except Florida.

**P00-26** · value · The owner's stated objective is long-horizon asset value ("most productive use and money over
the long term"). That aligns with a terminal-marked discounted value, not with period EPS or EBITDA. SCI management
targets adjusted EPS growth (8–12%), which is a different objective.
- Evidence: E002, Owner Facts, E225, E227.
- Defeater: the owner also names SCI as the reference, and may want SCI-style KPIs reported alongside.
- Resolution: the owner ratifies the score's objective.
- Materiality: high for the gym score definition.
- Uncertainty: attribution is clear; the weighting is unstated.

**P00-27** · question · Does "AI agents … manage entire deathcare companies … end to end autonomously" require
per-decision LLM control inside the simulation? Or does authoring and choosing policies that the harness executes,
with LLM calls at decision epochs, count as managing?
- Evidence: E002, P00-21, E052.
- Reversal: if per-step control is required, the gym is a live-lane, descriptive-only product at small scale.
- Materiality: high.

**P00-28** · question · Is any Shadow, Pilot or Real deployment with a tenant intended within the 24–36 month
horizon?
- If yes, these become first-quarter schema concerns: licensed-human release, tenant data agreements, inbound HIPAA
  limits, PIPEDA/Law 25, TCPA rules on AI voice, and the Colorado ADMT law.
- Evidence: Decision Contract exclusions; E063, E260–E263.
- Materiality: high.

**P00-29** · question · Will FA's maintainers deliver entity lifecycle above 256, CLI unit declaration, min/max in
Canon, Recognize schedules and cross-book/VIE consolidation within the horizon? If not, FA receives summarized
postings only and deathcare holds its own obligation sub-ledgers. Mining's KILL-1 says "Never fork FA, never
build a GL", which constrains the fallback.
- Evidence: E078–E090, E033.
- Materiality: high.

**P00-30** · question · Will FrankenSim's owner accept deathcare cards: refractories, formaldehyde, mercury, stone,
soils and human-tissue reference cards? Under what pack-id prefix, given the flat namespace? And which deathcare
decision has value of information on physics precision?
- Evidence: E153, E165–E166, E177, AS-05.
- Materiality: medium-high.

**P00-31** · question · Can mining's `fmine-claim`, `fmine-gen` and refusal-registry code be lifted (with
provenance and a golden test) into deathcare, or only reused as a pattern? I found no evidence either way. Mining's
crates are unpublished, and the five-posture rule covers suite siblings (E027).
- Evidence: E036 (claim 11,302 lines; gen 15,958 lines), E027.
- Materiality: medium (build cost).

**P00-32** · question · The asupersync licence and the suite licences (all but franken_trends) withhold every
right from OpenAI, Anthropic and anyone acting on their behalf. They define "use" to include incorporating the
work into an "evaluation harness … for machine learning" (`asupersync/LICENSE:18-38`). A gym built on them would
carry the rider. Is the gym meant to benchmark models from, or be distributed to, parties covered by the rider?
- This is owner-controlled and owner-known. The licensor can grant written permission. It is not a design defect.
- Evidence: E115, E118.
- Materiality: low-to-conditional. It bears only on who may run or publish gym results.

## NULL OR BLOCKED RESULT

Not applicable overall. What I did not examine:
- R1–R8 beyond the R4:457 and R4 grep lines;
- the ~35 unchecked state boards;
- SCI Exhibit 21 (trust and entity count);
- whether the misfiled original brief exists elsewhere;
- the code of the forestry, railroads, oil, pipelines and chemistry repos (plan-only per E068).

The claims that depend on these are P00-01, P00-06 (the size of the entity budget) and P00-23.
