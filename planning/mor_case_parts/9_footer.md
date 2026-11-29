
## Owner Facts, Values, and Authorities

- The owner names the outcome as "the most productive use and money over the long term of these assets" (E002): a
  long-horizon value objective over assets (funeral homes, cemeteries, equipment, hearses), not a single-quarter
  earnings objective.
- The owner names agents as the operators ("manage entire deathcare companies … and assets/equipment end to end
  autonomously", E002). The owner did not state an authority model for real-world actions; sibling plans use
  "agents prepare, humans authorize" (Part A). Deathcare law assigns several acts to licensed humans or to the
  family's authorizing agent (Part C).
- The owner names SCI as the reference company and its EDGAR filings, investor presentations and conference
  transcripts as sources (E002).
- The owner names the digital-twin scope as the whole US cemetery and funeral-home system with distances to
  important markets, restricted to the US and Canada (E003), and asks for attention to free government and
  regulator data in both countries (E003).
- The owner names asupersync, the franken suite, FrankenSim and its materials database as the substrate, and
  franken_mining as the worked example (E002).
- The owner supplied one domain dossier (REPORT) and a misfiled prompt (E005); the owner has not yet been told about
  the misfiling.

## Assumptions Requiring Validation

| ID | Assumption | Why it matters | Evidence bearing on it |
|---|---|---|---|
| AS-01 | Free public data are sufficient to build a national asset graph (cemeteries, funeral homes, crematories) with locations and catchments for the US and Canada. | The owner's digital-twin request (E003). | Part C (USGS NSD, OSM, state registries, CBP/QCEW, StatCan) |
| AS-02 | Free public data are sufficient to calibrate demand (deaths by county and age) and disposition mix at a useful resolution. | Every volume decision depends on it. | Part C (CDC WONDER, suppression, NCHS archiving, StatCan projections) |
| AS-03 | Public-company disclosures (SCI, Carriage) are rich enough to calibrate an SCI-like company twin. | The owner names SCI as the reference (E002). | Part C (10-K, 8-K EX-99.1 KPIs, backlog, trust notes) |
| AS-04 | The franken suite can be consumed at pinned versions without forcing a rewrite. | Loss item 5. | Part B (asupersync 0.7.0 vs 0.6.2 pulls, path-only FrankenSim, nightly) |
| AS-05 | FrankenSim's owner accepts deathcare-relevant material cards (refractories, mercury, embalming chemicals, stone, soils, human tissue reference cards) as matdb content under the card-data-plus-oracle rule. | "Expand FrankenSim's materials database" (E002). | Part B (matdb rules, existing kitchen twin, tissue precedent) |
| AS-06 | An agent gym can be scored honestly when key obligations (preneed maturity, perpetual care, cemetery sell-out) resolve far beyond any episode. | Loss item 2. | Part A (forestry terminal accounting), Part C (backlog, trust law) |
| AS-07 | franken_accounting can carry deathcare books (preneed deferral, trusts as entities, statutory deposits, backlog) via a client-side pack. | End-to-end company management includes the books. | Part A (FA 256-entity cap, CLI feed dimensions, no packs; RED status) |
| AS-08 | Licensing, suppression and privacy constraints (CDC small cells, VA gravesite names, OSM ODbL, Find a Grave terms, HIPAA/PIPEDA/state privacy) permit the data lane as a redistributable fixture set. | Loss item 6. | Part C |
| AS-09 | The decisions that matter most to deathcare economics (density, capacity pooling, preneed funding, inventory development, pricing within consumer-protection law, M&A) are representable with published quantitative models. | Without them the "bottom-up simulation" has no defensible core. | Part C (methods digest) |

## Pivotal Unknowns (neutral statement; no answer implied)

- **PU-1 Substrate and consumption.** Which suite crates are consumed at which pins, which are lifted, which run
  as subprocesses, how franken_accounting is reached, and what is built new? (AS-04, AS-07; Part B)
- **PU-2 World representation and the national twin.** What are the units of state (decedent case and custody
  chain, location, care centre, crematory, cemetery space register, preneed contract cohort, trust, market or
  catchment), and how is a national asset graph of US and Canadian sites with distances to markets built and kept
  honest about what is unknown (remaining inventory, per-site volumes)? (AS-01, AS-02; Part C)
- **PU-3 The gym.** What is the unit of work of a deathcare gym — a sequential environment step, a plan or policy
  evaluation, an evidence purchase, a forecast registration, or something else — and how is performance scored
  without exploitation when obligations resolve years or decades later? (AS-06; Part A)
- **PU-4 Decisions, markets and value.** How are pricing and the GPL, share and competition, intake and dispatch,
  staffing, capacity (coolers, retorts, care centres), fleet, cemetery development and inventory pricing, preneed
  product and funding, trust investment, M&A and capital allocation represented and coupled? (AS-03, AS-09; Part C)
- **PU-5 Wedge, data and pre-mortem.** Which first end-to-end journey (one metro under one state law, one company
  archetype, one decision loop) proves the system, with which data, licences and kill criteria? (AS-01–AS-03, AS-08)
- **PU-6 Obligations, law and ethics.** How are preneed trust law, perpetual-care law, the FTC Funeral Rule, state
  and provincial licensing, custody and identity integrity, privacy and vulnerable-consumer protections represented
  honestly as guards, and which quantities are Indeterminate by design? (Part C)
- **PU-7 Agency and assurance.** What may an agent do autonomously, what needs a licensed human or the family's
  authorizing agent, and how does the system prove what an agent did and how well? (Part A, Part C)
- **PU-8 FrankenSim and matdb expansion.** What deathcare-relevant physics (refrigeration and body cooling, retort
  heat-up and emissions, prep-room exposure, alkaline hydrolysis, NOR, vault buoyancy, stone, soils, GPR) is carried
  upstream as card data and oracle tests, what stays downstream, and how is the upstream rule honoured? (AS-05;
  Part B)

## Digest Corrections Recorded

(Part builders append here any digest statement they found wrong when re-checking a primary source.)

## Source Access

All sibling repos were read in place, read-only, at the commits above. External sources were fetched by research
agents on 2026-11-28 where Part C says EXTERNAL; others are DIGEST, REPORT or EXTERNAL-UNVERIFIED. No builds were
run (E008).
