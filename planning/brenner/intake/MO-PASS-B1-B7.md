# Marching order: Brenner passes B1–B7 (Phases 3–4 merged per pass: propose → refuter-first test → self-attack)

Session `RS-20261128-how-should-frankendeathcare-be`. Workspace
`/Users/jemanuel/projects/franken_deathcare/planning/brenner`. Coordination mode: **ntm-inbox**. Do not register or
send Agent Mail, and never restart or repair it. Brenner operators in play: ◊ Paradox-Hunt, ✂ Exclusion-Test,
⊘ Level-Split, 𝓛 Recode, ⌂ Materialize, ⊞ Scale-Check, † Theory-Kill, and the forced third alternative.

## Your assignment

Find your pane (or subagent label) in the table and do only that pass. Write only your output file and your beads.

| Pane | Pass | Output file |
|---|---|---|
| cc_1 | B1 Substrate, consumption, FrankenSim/matdb expansion, accounting bridge | `analyses/B1_substrate_frankensim_fa.md` |
| cc_2 | B2 World representation, national twin, demand and mix | `analyses/B2_world_twin_demand.md` |
| cc_3 | B3 The gym | `analyses/B3_gym.md` |
| cod_1 | B4 Decisions, markets and value | `analyses/B4_decisions_markets_value.md` |
| agy_1 | B5 Wedge, data and pre-mortem | `analyses/B5_wedge_data_premortem.md` |
| sub_6 | B6 Obligations, law, ethics and the accounting pack | `analyses/B6_obligations_law_ethics.md` |
| sub_7 | B7 Agency, assurance and the agent surface | `analyses/B7_agency_assurance_surface.md` |

### Pivotal questions

- **B1 — PU-1/PU-8 Substrate, consumption, FrankenSim expansion, accounting bridge.** How exactly should
  FrankenDeathcare build on asupersync (v0.7.0 tag with known defects — owned child regions drop service handles,
  fixed only on main; `drain_root_region` false Quiescent; macaroon caveat stripping — MOR_CASE E100–E117), the franken
  suite (fsqlite, frankentui, franken_markdown, frankenmermaid, frankenscipy, frankenpandas, franken_networkx,
  fastmcp_rust, frankensearch, franken_ocr, franken_whisper … whose published versions cannot all resolve to one
  asupersync, E118–E139), FrankenSim (path-linked, nightly-2026-07-06, nothing above L2, last full receipt not green,
  card-data-plus-oracle-test rule, E140–E157) and franken_accounting (RED; 256-entity genesis cap; CLI feed dims;
  lot relief; no packs, ASC 606, fair value or VIE consolidation — E070–E091)? Decide the crate map (modules-first,
  ≤12 main crates through M1, E067), consume / lift / subprocess / oracle / data / worker posture per dependency,
  pin policy, how one asupersync `Cx` is reached, the prefix (`fdcare-` vs `fdeath-` vs `fdc-`; check crates.io and the
  suite), and the media lanes (printed OCR yes, handwriting human-in-the-loop, telephone ASR unverified). Decide the
  **matdb expansion**: which deathcare cards go upstream as card data + oracle tests on existing laws (refractories
  for retort linings, mercury and flue species, embalming-chemical physical data, KOH/caustic, stone, memorial
  bronze, soil dielectric, human reference proximate/tissue cards — E169–E184), which stay downstream (body-cooling
  correlations, retort cycle and fuel fits, emission factors, AH/NOR recipes, regulatory thresholds, product catalogs),
  the schema asks (population variability, categorical claims, restricted corpora, pack-id namespaces), and the
  worker studies whose reduced surfaces (≤ Estimated) feed the twin (retort, cooler, prep-room exposure, AH, NOR,
  vault buoyancy, GPR, monument) using carriers that exist (E185–E199). Decide the **FA bridge**: what FDC computes
  versus what FA records (monthly summaries? trusts as legal entities? off-balance insurance backlog?), and which
  upstream asks are blocking.
- **B2 — PU-2 World representation, the national twin, demand and mix.** What are the units of state? Candidates
  include: the decedent **case** with a custody/identity event chain (first call → removal → holding → prep →
  ceremony → disposition → return of remains) as an append-only ledger; **locations** (funeral home, care centre,
  crematory, cemetery, combo) with capacity resources (coolers, prep rooms, chapels, retorts, vehicles, staff
  rosters); the **cemetery space register** (land → dedicated → developable → developed → available → sold-unused →
  occupied, with rights of interment as contracts and a belief state over paper-vs-ground truth); **preneed
  contracts** and cohorts (vintage × funding × guarantee × state rule version); **trusts**; **markets and catchments**
  (drive-time Huff/nested-logit share over block groups; religious/ethnic sub-markets per the FTC SCI–Stewart record
  E384). How is the **national US + Canada asset graph** built from free data (USGS NSD 187,289 cemetery points, OSM
  polygons under ODbL, state registers, CBP/QCEW control totals, StatCan, E329–E352), kept honest where nothing is
  published (remaining inventory, per-home volumes, trust balances, active-cemetery denominator: E373–E376), and how
  are distances to markets computed (OSRM on OSM; block-group centroids)? What demand machinery runs on it
  (cohort-component deaths by county and age with suppression-aware hierarchical small-area estimation; nowcasting
  from provisional data and operator first calls; disposition mix diffusion with a weakly identified ceiling and the
  direct-vs-ceremonial split as the least-observed quantity; share dynamics with heritage state dependence — E320–E328,
  E380–E386)? How does state map to the `Claim` (support, additivity, evidence class, knowledge state)? Fermi the
  cost (sites × block groups × years × ensemble members). Use FS-1 and FS-2 as test cases.
- **B3 — PU-3 The gym.** Forestry's template scores a hashed policy artifact in sealed worlds and returns only a
  receipt (E050–E064); mining's generator has no responsive environment (E046–E047); no sibling has a working gym in
  code (E068). Is deathcare's decision problem genuinely sequential and partially observed (custody queues, cooler
  occupancy, retort backlog, preneed cohorts, inventory, reputation/heritage stocks) — test that, do not assume it.
  What is the unit of work and environment contract? Candidates: (A) a VecEnv with event/hour steps at location
  scale, day steps at cluster scale, month/quarter steps at company scale; (B) policy-artifact evaluation as in
  forestry; (C) evidence purchase (records survey, GPR, market study); (D) forecast registration scored against public
  data as it arrives (weekly deaths, SCI/Carriage quarterlies); and a forced third alternative. Specify observation
  and action spaces per scale; reserved acts as unrepresentable actions vs typed human-gated effects; time-step
  semantics; discounting; terminal accounting of long-dated obligations (preneed backlog at truth cost, care-fund
  adequacy, sold-unused rights, unsold inventory, reputation stock) via a harness-owned continuation mark; sealed
  truth worlds and misspecification families (mortality level/seasonality/shock, cremation ceiling and cohort speed,
  direct-vs-ceremonial split, elasticity and competitor response, online entrant, preneed lapse, trust-return regime,
  labour market, state-law change, record-corruption profile, M&A seller behaviour); baselines (status quo,
  Erlang-staffed + newsvendor merchandise, textbook OR, strong frozen adaptive, oracle as diagnostic); requirements vs
  rewards (custody, refrigeration deadlines, trust deposits, FTC disclosures as tri-state legal requirements, never
  priced); discovery/confirmation lanes (α_i = α/[i(i+1)]); planted exploits (preneed cash harvest, heritage harvest,
  care starvation, overselling uncertain plots, custody shortcuts, transfer pricing, broken commitments, data
  leakage — E395); power and cluster counts (E058); determinism and budgets; competing operators in one metro; and
  how an agent manages a whole company inside the gym (hierarchy of environments?).
- **B4 — PU-4 Decisions, markets and value.** How are the economic decision problems represented and coupled:
  intake and first-call coverage (Erlang-A pooling, E387–E388); removal dispatch and on-call rostering (PDPTW/DARP);
  care-centre, cooler and retort capacity and scheduling (Erlang-loss, Mt/G/∞; DES + CP-SAT); chapel and staff
  scheduling; fleet sizing and replacement (hearses, first-call vans, EV TCO; E287–E288); retort maintenance (hearth and
  reline intervals, E280–E284); merchandise and supply (caskets, vaults, urns; E292); pricing and the GPL under the
  FTC Rule (no per-family price discrimination; natural experiments E385–E386); share and competition; preneed product
  design, sales-force economics and funding choice (trust vs insurance; GA commissions; cancellation; E211–E214);
  trust ALM and investment policy; cemetery development staging and pricing of finite tiered inventory (exhaustible
  resource, real options); perpetual-care spending rules (E253–E255, E390); M&A screening, integration and synergies
  (density; SCI capital framework E222–E225); divestiture; capital structure. Which solvers exist in the suite or
  FrankenSim and which must be built? What are the mining analogues (Pushback plan certificates, Helm DecisionCards,
  Crucible) and where do they break? Work FS-1's economics end to end with numbers (cases, revenue per case, cost
  stack, capacity, margins, preneed and trust flows) and show where the value of an agent comes from.
- **B5 — PU-5 Wedge, data and pre-mortem.** Which first end-to-end journey proves the system: FS-1, FS-2, FS-3, the
  national asset graph, or a smaller wedge (one metro under one state law; "first call → custody → cremation queue →
  registered forecast"; "the public-lane twin: every cemetery and funeral home with catchments plus a registered
  county death forecast scored monthly")? What data feeds calibration and validation (MOR_CASE E320–E379: licences
  and tiers, suppression rules, PII in VA data, ODbL separation, excluded sources, the NCHS archiving change and the
  need to snapshot provisional vintages now)? Which validation corpora resolve fastest (weekly deaths, SCI and
  Carriage quarterlies, Texas crematory annual counts)? Build order with what is reachable at 3, 6, 12 and 24 months;
  kill criteria; gate arithmetic computed up front (the model project computed gates after the fact — Part A).
  Pre-mortem: assume 18 months later the program failed; give the five most likely causes and the earliest
  observable signal of each.
- **B6 — PU-6 Obligations, law, ethics and the accounting pack.** Preneed trust law by jurisdiction (FL per-item
  formula, TX retention, CA/NY/ON 100%, installment allocation, cancellation and refund, dormancy, escheat — E245–E252,
  E259), perpetual-care law and spending rules (E253–E255), §685 QFTs (E256–E257), the FTC Funeral Rule and its
  stalled rulemaking (E240–E244), licensing and custody law (refrigeration/embalming deadlines E265; right-to-control
  and authorizing agent; cremation waiting periods; AH/NOR legality E266–E267), environmental and worker-safety rules
  (crematory air permits E268, OSHA formaldehyde E269), privacy (HIPAA's limited reach, state privacy, TCPA AI voice,
  Colorado SB 26-189, PIPEDA/Québec Law 25 — E260–E263), vulnerable-consumer ethics, and the accounting of preneed
  (deferral, trusts as VIEs, backlog, recognition rate — E270–E279). How is each represented honestly: versioned
  cited rule packs, guards, tri-state legal requirements, refusals, never "compliant" claims? Which quantities are
  Indeterminate by design? Design the deathcare accounting pack on FA (what is computed, what is posted, trusts as
  entities, the 256-entity cap, known-answer tests that foot to SCI's public numbers). Use the failure catalogue
  (E293–E305) as the reference class for guards.
- **B7 — PU-7 Agency, assurance and the agent surface.** What may an agent do without human authority in simulation
  and in reality (scheduling, staffing, pricing proposals, preneed lead routing, purchasing, capital proposals)
  versus acts reserved to licensed humans or the authorizing agent (identity verification, custody signatures,
  cremation authorization, release to retort or grave, release of cremated remains, trust withdrawals, GPL
  publication, saleable-inventory designation — E399); the authority-token model and effect state machine (E063–E064);
  the agent surface (CLI, MCP, robot-docs, verbs, envelopes, refusals that teach the next command, E062, E065–E066);
  family-facing communication (AI intake under the FTC Rule; TCPA AI voice; dual-control conversations where τ²-bench
  shows a ~20% drop, E391); proof of what an agent did and how well (forecast ledger by author, scorecards,
  confidentiality canaries — CRMArena-Pro near-zero confidentiality awareness, E391); field interfaces (removal
  techs, crematory operators, cemetery crews, trustees, insurers, state EDRS systems and their outages, E301);
  conflicts of interest; quarantine of uploads and untrusted text (obituaries, emails); an agent-ergonomics gate;
  and how a company is run "end to end" by a chain of delegated agents (company → region → cluster → location) with
  accountability that decomposes.

## Read first (all)

1. `intake/question_of_record.md` (this workspace), including the flagship tasks FS-1, FS-2, FS-3.
2. `/Users/jemanuel/projects/franken_deathcare/MOR_CASE.md` — the neutral case file (E001–E399). Cite its E### IDs.
3. The digests relevant to your pass in `/Users/jemanuel/projects/franken_deathcare/planning/research/`:
   R1 (template + gym digest + mining code reality + deathcare transfer sketch), R3 (FrankenSim and matdb for
   deathcare), R4 (franken_accounting and a deathcare pack), R5 (asupersync and suite), R6 (free public data, plus
   `R6_public_data_catalog.csv`), R7 (SCI, peers, equipment, failures, archetypes), R8 (methods and SOTA). Digests are
   secondary and have known errors (MOR_CASE "Digest Corrections Recorded"); verify load-bearing facts in primary
   sources.
4. Primary sources as needed (read-only): `/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md`
   (830 KB — grep and read ranges, never whole), the mining repo, `/Users/jemanuel/projects/franken_forestry/COMPREHENSIVE_PLAN_FOR_FRANKEN_FORESTRY.md`
   (1.1 MB — grep and read ranges; §27 gym, §28 agency, §29 agent surface), `/Users/jemanuel/projects/frankensim`
   (plan, `docs/MATURITY_LEVELS.md`, `AGENTS.md`, `crates/*/CONTRACT.md`, `data/matdb/`), `/Users/jemanuel/projects/asupersync`,
   `/Users/jemanuel/projects/franken_accounting`, and the owner's dossier
   `/Users/jemanuel/projects/franken_deathcare/deep-research-results-chatgpt.md` (REPORT: figures unverified unless
   MOR_CASE says otherwise). Note: `franken_deathcare/deep_research_prompt.md` is a misfiled waste-management prompt
   (E005) — do not use it as deathcare scope. Never read a file over 1 MiB whole.

## Procedure

1. **Propose** at least four competing hypotheses (candidate designs or answers) for your pivotal question. One must
   be the status-quo or simplest baseline (for example "copy the mining/forestry design" or "use the incumbent
   tool"). One must be a **forced third alternative** outside the obvious binary, labelled `origin: third_alternative`.
   For each give: claim · mechanism · sharp falsifier · expected evidence · cheapest discriminating test.
2. **File beads** from this workspace directory (`cd /Users/jemanuel/projects/franken_deathcare/planning/brenner`):
   `br create "H-B<n>-<letter>: <one line>" --type=task --labels=hypothesis,pass-B<n> --priority=2 --external-ref=H-B<n>-<letter> --description="claim: ...\nmechanism: ...\nfalsifier: ...\nexpected_evidence: ...\ncategory: design\norigin: proposed|third_alternative\nconfidence: speculative|low|medium|high\nstate: active\nparent: Q-001"`.
   If `br` fails (lock contention is possible with several writers), wait 20 s and retry twice; then record the
   failure in your output file and continue. Never try to repair the database.
3. **Test, refuter-first.** Try to kill each hypothesis with evidence from code, data and documents before gathering
   support. Cite `path:line`, MOR_CASE E### ids, or the command you ran and its output. Bounded executions are
   encouraged (shell, `rg`, `jq`, small Python scripts under `deliverables/scripts/` run with `python3 -I`). **Do not
   run cargo builds** — the build host is heavily loaded (E008). Literature you cannot verify locally is marked
   **[U]**. Never invent a citation, number or result. A Fermi estimate shows its inputs.
4. **Self-attack.** Argue against the hypothesis you currently favour. Name the observation that would make you
   abandon it.
5. **Verdict table**: KILL / DOWNGRADE / SURVIVE (amended), one row per hypothesis, with its role in the final design.
   Update each bead's description to `state: killed|downgraded|survived` and its confidence (`br update <id> --description=...`).
6. **Recommended design**, as concrete as a plan section: data structures, crate or module boundaries, interfaces,
   invariants; claims labelled FACT (verified, cited), DESIGN (proposed), HYPOTHESIS (testable), TARGET (measurable
   goal) and OPEN (unresolved, each with a fail-closed default); bets, each with a falsifier and the milestone where
   it is tested; gates and kill criteria with their arithmetic stated up front.
7. **Flagship check.** How your answer serves FS-1, FS-2 and FS-3. Re-check falsifier (b) for your domain: which
   decisive quantities have, or lack, a published quantitative model and free data.
8. **Plan-ready summary** (last section, ≤ 60 lines): the crates, types, verbs, gates, kill criteria and OPEN items
   your pass contributes, so the plan author can integrate without rereading the whole file.

## Hard rules for every pass

- Deathcare-specific ethics: never propose an agent action that verifies identity, signs custody, authorizes or
  performs disposition, releases remains, withdraws trust money, publishes a price list or states a legal
  requirement to a consumer without a licensed human or the authorizing agent; never propose per-family price
  discrimination or targeting grief/vulnerability signals; decedent and family personal data never enter shared
  fixtures; no scraping of sites whose terms or robots.txt forbid it (Find a Grave, FamilySearch, BillionGraves, E367).
- Read-only on all sibling repos; write only your output file (and scripts under `deliverables/scripts/`) and beads.
- Do not delete files. Do not run cargo. Do not touch Agent Mail.

## Output file format

Start with a header table (pass, pane, pivotal question, inputs read, commits checked, beads filed, label legend),
then sections: 0 Verdict (one screen) · 1 The paradox in your terms · 2 Hypotheses · 3 Tests, refuter-first ·
4 Self-attack · 5 Verdicts and bead updates · 6 Recommended design · 7 Flagship check · 8 Plan-ready summary.
Typical length 400–800 lines. Write decisions, not essays. When finished, print exactly one line to your pane:
`DONE B<n> analyses/<file> beads=<ids>`.
