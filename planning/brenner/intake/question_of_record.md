# Question of Record — RS-20261128-how-should-frankendeathcare-be

## Question
How should FrankenDeathcare be architected, and in what order built, so that it is (a) a bottom-up, evidence-honest
simulation and national digital twin of US and Canadian deathcare — decedents in custody, funeral homes, care
centres, crematories (flame, alkaline hydrolysis, natural organic reduction), cemeteries and their finite
inventories, fleets and equipment, preneed contracts and trusts, perpetual-care funds, markets and catchments,
workforce, pricing under consumer-protection law, accounting and capital — and (b) a gym in which AI agents manage
deathcare assets and whole deathcare companies (up to SCI scale) end to end and their performance can be measured
without being gamed, built on asupersync, the franken suite, franken_accounting and FrankenSim with its materials
database?

## Paradox
The owner asks for agents that run deathcare companies "end to end autonomously" and unlock "massive" efficiency
(MOR_CASE E002). But the acts that define deathcare — taking custody of a body, verifying identity, obtaining the
authorizing agent's consent, releasing a decedent to a retort or a grave, moving a family's trust money, telling a
bereaved consumer the price and what the law requires — are legally assigned to licensed humans or to the family
(Part C, E240–E269), and failures there are rare and catastrophic (a press-reaching custody or storage scandal at
roughly 1.5–4 × 10⁻⁴ per provider-year, E293–E305), so no gym can measure them by outcome. Meanwhile most of the
economic value sits in obligations that resolve over decades — SCI's $17.01B preneed backlog maturing about ten years
after sale, perpetual care that never ends, cemeteries that sell out over a century (E205, E217–E221, E253) — so a gym scored
inside any practical horizon rewards harvesting them (sell preneed now, starve care, oversell uncertain plots). And
the national twin the owner wants (E003) rests on quantities no free source publishes: remaining cemetery
inventory, per-home case volumes, per-entity trust balances (E373–E375). Either agents are autonomous and the
system is unsafe and unmeasurable, or the system is safe and agents are clerks — unless a hidden mechanism makes
autonomy, honesty and measurability compatible.

## Falsifier
The session stops if either holds:
- (a) **Already answered.** franken_mining's plan (or the forestry gym template) transfers to deathcare by renaming
  alone: at least 90% of its subsystems and gym machinery map with no new mechanism. Check: MOR_CASE Part A
  (E010–E091). *Pre-check (operator, 2026-11-28 19:45Z): does not fire* — deathcare needs mechanisms neither has:
  a custody chain of human remains with identity integrity and legally reserved human acts; consumer-protection
  law that constrains every price utterance; contract liabilities funded in statutory trusts or insurance that
  mature over decades; finite, differentiated cemetery inventory sold before it is built; density economics across
  co-located homes, care centres and crematories; and a responsive environment the mining generator lacks (it has
  no reset/step/action API, E046–E047).
- (b) **Malformed.** No US state or Canadian province has free sub-annual sub-state death counts, a free operator
  or crematory register with locations, and a public operator disclosure that could calibrate a company twin.
  *Pre-check: does not fire* — CDC WONDER Provisional gives county × month counts (1–9 suppressed, E321–E323),
  Statistics Canada publishes weekly deaths and census-division projections to 2050 (E326–E327), Texas publishes
  per-crematory annual counts (E345), several states publish licensee registers with addresses (E343–E348), and SCI
  and Carriage publish quarterly operating KPIs (E207–E216, E233, E362). Each pane must still re-check (b) for its own domain: if
  a decisive quantity in your pass has no published quantitative model and no free data, say so.

## Flagship tasks (concrete test cases for every pass; not a wedge decision)
- **FS-1 Metro cluster.** One metro under one state's preneed law (candidates: a Florida or Texas metro), about 8–15
  funeral homes of mixed brands, 2–4 cemeteries (one with a mausoleum), one owned crematory with 2–3 retorts plus a
  trade-crematory option, a centralized care centre and shared fleet — SCI's "local scale" model (E230). 10
  simulated years. Decisions: first-call intake coverage and staffing, removal dispatch, care-centre and cooler
  capacity, retort scheduling, arrangement and pricing (GPL) within the FTC Funeral Rule, preneed production and
  funding choice (trust vs insurance), merchandise, fleet replacement, location opening/closing/acquisition.
- **FS-2 Cemetery estate.** A large established cemetery (about 150–250 acres, ground burial plus mausoleum crypts,
  columbaria and cremation gardens) with a perpetual-care trust and an uncertain, partly paper plot register;
  30–80 simulated years. Decisions: development staging (sections, lawn crypts, mausoleum phases, cremation
  features), tiered pricing of finite inventory, preneed property sales and recognition, perpetual-care spending
  and investment policy, records reconciliation (register vs ground truth), maintenance, sell-out and the
  post-sell-out estate.
- **FS-3 Deathcare company.** An SCI-like (or Carriage-like) multi-region company in the US and Canada: acquisition
  and divestiture program, capital allocation (maintenance, cemetery development, growth capex, buybacks,
  leverage), preneed funding mix and insurer partnership, trust investment policy, comparable-location KPIs,
  accounting and reporting (preneed deferral, trusts as VIEs, backlog), and regulatory exposure by state and
  province (including an Ontario BAO variant).

## Scope
- Architecture and crate map; consumption posture toward asupersync, the suite, franken_accounting and FrankenSim.
- World representation: case and custody chain, locations and facilities, cemetery space register, preneed
  contracts and cohorts, trusts, catchments and markets; the national US + Canada asset graph and its unknowns.
- Demand (deaths by geography and age, disposition mix, share) and its forecasting and assimilation.
- The gym: unit of work, spaces, scoring, lanes, anti-exploitation, long-horizon obligations, agent surface.
- Decisions and value across operations, commercial, cemetery, preneed/trust, fleet/equipment and capital.
- Obligations, law and ethics: trust and perpetual-care law, the FTC Funeral Rule, licensing, custody and identity
  integrity, privacy, vulnerable consumers; the accounting bridge.
- Agency and assurance: autonomy levels, authority, audit of agent actions, family-facing communication.
- FrankenSim and matdb expansion (refrigeration and body cooling, retorts and emissions, prep-room exposure,
  hydrolysis, NOR, vaults, stone, soils, GPR) and the public-data lane.
- Wedge, build order, kill criteria, pre-mortem.

## Out of Scope
- Writing implementation code in this session (bounded probes and scripts in `deliverables/scripts/` are allowed).
- Legal, tax, actuarial, investment or regulatory advice to real parties; any action on real decedents, families,
  accounts, trusts or regulators.
- Impersonating or reproducing any real company's branding; SCI is a calibration reference from public filings.
- Collecting personal data about real decedents (genealogy sites, obituaries scraped at scale).
- Editing any sibling repository (FrankenSim, mining, FA, asupersync, forestry): read-only.

## Mode
fresh-question (design-space investigation over code and documents).

## Provenance
Owner request (MOR_CASE E001–E003). Evidence base: `/Users/jemanuel/projects/franken_deathcare/MOR_CASE.md`
(E001–E399). Digests: `/Users/jemanuel/projects/franken_deathcare/planning/research/R1, R3–R8` (+ R6 catalog CSV).

## Stakes
The answer fixes the costliest-to-reverse choices (claim, ledger and custody schemas; the case, space and contract
registers; the gym's unit of work; the authority model; substrate posture) and the build order of a 24–36-month
program. A wrong authority model is unsafe; a wrong gym design produces false claims that agents manage deathcare
companies better; a wrong substrate choice forces a rewrite; a wrong wedge repeats the model project's open-M0
breadth problem.

## Initial paradox bead

H-000 (origin: anomaly_spawned, state: proposed):

```yaml
claim: Deathcare autonomy, safety and measurability are compatible only if (i) legally reserved and irreversible
  acts (identity, custody, authorization, disposition, trust withdrawals, consumer disclosures) are unrepresentable
  as agent actions and appear instead as typed human-gated effects, (ii) agents are scored in sealed worlds whose
  harness owns the terminal value of every long-dated obligation (preneed backlog, care funds, unsold and
  sold-unused inventory) registered before any draw, across a declared family of misspecified truth models, and
  (iii) every consequential forecast (deaths, mix, volume, share, trust returns) is registered before resolution
  and scored against public data as it arrives.
mechanism: Agents get end-to-end authority over everything reversible and commercial, which is where most
  efficiency lives; irreversible acts stay human-signed with agent-prepared evidence; harvesting obligations past
  the horizon is neutralized because the harness, not the agent, marks them; fast public resolution streams
  (weekly deaths, quarterly operator KPIs) build an unforgeable score record.
falsifier: (1) In the FS-1 cluster, more than half of the value an oracle policy captures over status quo requires
  acts in the reserved set; or (2) an agent policy that wins in sealed worlds loses to the status-quo baseline when
  the truth family is widened by one plausible misspecification class in a majority of planted cases; or (3) no
  decision-relevant forecast can be resolved against public data within 12 months.
expected_evidence: Published operating levers (SCI local-scale list, E230) are scheduling, staffing, pooling,
  pricing, sales and capital decisions, not reserved acts; trust and perpetual-care formulas are deterministic and
  checkable (E245–E254); weekly/monthly death counts and quarterly KPIs resolve fast (E321–E327, E207–E216).
category: phenomenological
origin: anomaly_spawned
confidence: speculative
parent: Q-001
session: RS-20261128-how-should-frankendeathcare-be
```

---

## Self-test
1. [x] Out of Scope names read-only siblings, no-code, no real-world action; hard to misread.
2. [x] Falsifier (a) and (b) are checkable from MOR_CASE in under an hour; both pre-checked.
3. [x] Scope bullets are each bound to a named pass (MO-PASS-B1-B7.md).
