# MOR Case — FrankenDeathcare

Run `20261128T192000Z`. Evidence cutoff: 2026-11-28 19:20 UTC. Built by the lead agent (header, E001–E009, owner
facts, assumptions, pivotal unknowns) and three read-only evidence builders (Parts A–C) before any design argument.
This is a neutral case file. It records what was observed and what is unknown; it does not argue for an
architecture. Every E### points to an inspectable artifact (`path:line`, paths relative to `~/projects/`), a
recorded execution, an attributable owner fact, a re-fetched external source, or a transparent derivation.
Kinds: OWNER, ARTIFACT, EXECUTION, DERIVATION, REPORT (a claim in the owner-supplied generated industry dossier
`franken_deathcare/deep-research-results-chatgpt.md`, not verified), DIGEST (supported only by an earlier agent
digest in `franken_deathcare/planning/research/R1–R8`), EXTERNAL (fetched 2026-11-28 by a research agent, URL
given in the digest), EXTERNAL-UNVERIFIED (published, not re-fetched; context, not proof).

Sibling commits read (read-only):

| Repo | Commit | Date | Working tree |
|---|---|---|---|
| frankensim | `1db0c116997d5a8fcbd06483c1ecb48b9de44578` | 2026-11-28 | 167 modified/untracked paths |
| asupersync | `22b64e628352d67ce047a466830877e89c08ed56` (v0.7.0 + 231) | 2026-11-27 | clean |
| franken_mining | `a19badef2be429589e9d944ac2e017bd89f37443` | 2026-11-28 | 4 paths |
| franken_accounting | `a9b50b3e8103141204a0dae0b9a08e32b66553ce` | 2026-11-28 | 36 paths |
| franken_robotics | `a8e899bc59d5e16be0cf6a7300c8870cc3b2e20d` | 2026-11-28 | 19 paths |
| franken_forestry | not a git repo (planning artifacts and plan only) | 2026-11-28 | — |

## Decision Contract

- **Primary question.** What architecture, scope boundaries, consumption posture toward asupersync, the franken
  suite, franken_accounting and FrankenSim (including its materials database), data strategy, authority model and
  build order should FrankenDeathcare adopt so that it delivers (a) a bottom-up simulation and digital twin of US
  and Canadian deathcare — decedents in custody, funeral homes, care centres, crematories, cemeteries and their
  inventories, fleets and equipment, preneed contracts and trusts, perpetual-care funds, markets and catchments,
  workforce, pricing, accounting and capital — and (b) a "gym" in which AI agents manage deathcare assets and
  whole deathcare companies (up to SCI scale) end to end, with performance that can be measured honestly?
- **Decision owner.** The project owner (E002). The plan proposes; the owner ratifies. Changes to sibling repos
  belong to those repos' maintainers and their AGENTS.md rules (E007, Part B).
- **Horizon.** Program: a 24–36 month build; the costliest-to-reverse decisions fall in the first quarter (claim,
  ledger and custody schemas; the case and inventory registers; the gym's unit of work; consumption posture; the
  authority model). Domain: operational decisions resolve in hours to weeks (first calls, removals, cremation
  queues), commercial ones in quarters (price, share, preneed production), and obligations over decades (a preneed
  contract matures about 10 years after sale on average; perpetual care is perpetual; a cemetery sells out over
  decades to a century).
- **Scope.** Architecture; the national asset graph and catchments; demand (deaths, disposition mix, share);
  first call, custody, preparation, refrigeration, cremation (flame, alkaline hydrolysis, natural organic
  reduction), burial and entombment; cemetery inventory, development and perpetual care; preneed sales, funding
  (trust vs insurance) and trust investment; merchandise; fleet and equipment; workforce and licensing; pricing and
  consumer-protection law; M&A and capital allocation; the accounting bridge; the gym; the agent surface;
  FrankenSim and matdb extension; the public-data lane; verification; build order.
- **Exclusions.** Writing implementation code now; legal, tax, actuarial, investment or regulatory advice to real
  parties; any action on real decedents, families, accounts, trusts or regulators; impersonating any real company;
  genealogy services; collection of personal data about real decedents beyond what a licensed operator already
  holds.
- **Success criterion.** A plan a fresh agent can implement without asking the owner what something means;
  load-bearing choices grounded in cited evidence; explicit no-claim boundaries; human authority wherever identity,
  custody, disposition, trust money or consumer disclosure is at stake; falsifiable gates and kill criteria.
- **Loss function (most costly first).**
  1. Harm to decedents or families made possible by the design: an agent able to act on identity, custody,
     authorization or disposition, or to misstate prices or legal requirements to a bereaved consumer.
  2. A gym or benchmark that agents can exploit, producing false claims of management improvement — notably by
     pushing preneed, perpetual-care and inventory obligations past the scoring horizon.
  3. Fiduciary numbers (trust balances, deposit requirements, deferred revenue, backlog) laundered from assumed to
     measured, or stated as compliant.
  4. Breadth that never closes one trusted end-to-end loop (the model project's open-M0 state, Part A).
  5. Substrate or dependency choices that force a rewrite (unconverged siblings, asupersync package-id splits).
  6. Licence, suppression or privacy violations in the data lane (decedent names, CDC small-cell suppression,
     terms of service of genealogy sites; Part C).
  7. Duplicating FrankenSim or suite capability instead of extending it.
  8. Missing the real upside (value an end-to-end agent could add through density, capacity pooling, preneed and
     trust management, inventory development and capital allocation).
- **Changeability.** Crate boundaries and wedge choice are cheap to change in months 0–3; persisted formats (claim,
  ledger, custody events, CAS), public verb names and refusal codes become costly once agents and fixtures depend
  on them.

## Project Identity and Non-Negotiables

- `~/projects/franken_deathcare` holds two owner-supplied documents and this planning tree; no code, Cargo
  workspace, README or git repository (E004). One of the two documents is misfiled (E005).
- Owner-stated requirements (E002, E003): a complete bottom-up simulation system and "gym" for doing and studying
  all aspects of deathcare management, to make the most productive use and money over the long term of these
  assets; the optimal agent-intuitive, agent-ergonomic, agent-legible system for AI agents to manage entire
  deathcare companies (SCI named) and assets and equipment end to end autonomously; built on asupersync and the
  franken suite; leverage and expand FrankenSim and its materials database; franken_mining as the worked example;
  a digital twin that could simulate the whole US cemetery and funeral-home system including distances to
  markets, restricted to the US and Canada; read SCI's EDGAR filings, investor presentations and conference
  transcripts; think about detailed free US and Canadian government and regulator data.
- Conventions every sibling plan inherits (Part A, Part B): memory-safe Rust; dependencies limited to the owner's
  Franken projects plus a short allowlist; determinism classes; explicit budgets; provenance-complete ledgers;
  agent-first typed interfaces with structured refusals; a CONTRACT.md per crate.

## Deployment and Use Context

- Primary users: AI agents (E002); humans who authorize, audit and own outcomes — funeral directors and embalmers
  (licensed), crematory operators, cemetery superintendents and sexton crews, preneed counselors (often
  insurance-licensed), location and market managers, trust officers and trustees, controllers and CFOs,
  acquisition teams, regulators (state funeral boards, banking/insurance departments, provincial bereavement
  authorities, the FTC), auditors and investors; and, indirectly, bereaved families (Part C).
- Reference hardware: Apple Silicon and many-core x86; builds go through `rch` (E007). At evidence time the build
  host was heavily loaded (E008).
- Machine-local rules: no deletion without the owner's explicit command; no destructive git; large scratch on
  `$BUILD_SSD`; signal only processes you started; never repair Agent Mail (E007).

## Evidence Index — Header (E001–E009)

| ID | Kind | Source | What it establishes |
|---|---|---|---|
| E001 | OWNER | first user message of session `efeb6a55` (2026-11-28) | The owner asked first to "study my projects in ~/projects: frankensim, franken_mining, franken_accounting. Look at the comprehensive plan docs for those", then to produce `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md` "using /planning-workflow, /idea-wizard, /modes-of-reasoning-project-analysis, and /brennerbot-with-ntm; only use those skills after you've done a thorough job of understanding the model projects". |
| E002 | OWNER | same message | Verbatim scope: "the death-care industry in the US-- cemeteries and funeral homes and related assets (equipment, hearses, etc) as we did for mining. A complete bottoms up simulation system and "gym" for doing and studying all aspects of deathcare management to make the most productive use and money over the long term of these assets; to be the optimal agent-intuitive, agent-ergonomic, agent-legible system for AI agents to manage entire deathcare companies (like Service Corp International, SCI-- reading their 10-K and other EDGAR filings would be a good source of information about their company, as well as their company investor presentations from their IR site and transcripts of them presenting at conferences and investor days) and assets/equipment end to end autonomously and unlock massive performance improvements and efficiencies". Built "on asupersync and the franken suite"; "really leverage and expand on frankensim and frankensim's existing elaborate materials database; franken_mining is a very good worked example. It's another asset intensive, operationally intensive industry with a lot of data". |
| E003 | OWNER | same message | "digital twin simulations (we could literally simulate an entire cemetery and funeral home system across the US, all the major existing cemeteries (they aren't making many more of them nowadays!) and so forth, how far each is to important markets, etc-- restrict your attention to those regions)"; "look at the deep research documents in this folder as well and read them; also think as you go about sources of detailed free data about deathcare assets the US and Canada from the government and various regulators and other entities." |
| E004 | EXECUTION | `ls -la ~/projects/franken_deathcare` (2026-11-28 19:15Z) | Contents: `deep_research_prompt.md` (26,971 B), `deep-research-results-chatgpt.md` (67,176 B), `.ee/`, `planning/` (digests R1, R3–R8 and the R6 catalog CSV written this session). Not a git repository. |
| E005 | EXECUTION | `md5 -q franken_deathcare/deep_research_prompt.md franken_waste_management/deep_research_prompt.md` → both `8f1a119b0e4bb999d0ca728d068151e2` | The prompt file in this folder is byte-identical to the waste-management project's prompt: it is misfiled. The original deathcare research brief is not present. `deep-research-results-chatgpt.md` is about deathcare and is the only owner-supplied domain document (REPORT kind). |
| E006 | EXECUTION | `git -C <repo> log -1 --format='%H %cs'`; `git status --porcelain | wc -l` | Commit table above. |
| E007 | ARTIFACT | `~/AGENTS.md`; `~/projects/AGENTS.md` | Workspace safety rules: no deletion without exact owner command; forbidden destructive git; signal only own processes; never restart/repair Agent Mail; never touch cass data; large scratch via `$BUILD_SSD`; cargo via the `rch` shim. |
| E008 | EXECUTION | `uptime` (2026-11-28 19:19Z); `sysctl hw.ncpu hw.memsize` | Load averages 67.6 / 92.0 / 131.7 on 36 cores, 256 GiB RAM; about 40 tmux sessions live, including sibling Brenner sessions (`franken_chemistry--brenner`, `franken_forestry--brenner`, `franken_oil_refining--brenner`). Builds are slow and contended at evidence time; no builds were run. |
| E009 | ARTIFACT | `franken_forestry/planning/STATE.md:1-80`; `franken_forestry/planning/brenner/.brenner_workspace/phase0_scope_decision.md` | Same-week siblings ran the same four skills in this order: MOR_CASE first (three part builders), then a live NTM Brenner squad (cc:3, cod:1, agy:1; ntm-inbox coordination after Agent Mail identity timeouts; two passes as fresh subagents), merged Phases 3–4 per pass, cross-examination by other model families, then idea wizard, MOR claims/audits/report, PLAN_SPINE, plan parts and review rounds. Forestry's Claude panes were parked on a weekly limit until 2026-12-04. |
