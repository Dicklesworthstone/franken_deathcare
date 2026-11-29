# COMPREHENSIVE PLAN FOR FRANKENDEATHCARE

A bottom-up simulation system, national digital twin and agent gym for US and Canadian deathcare — funeral homes,
care centres, crematories, cemeteries, their equipment and fleets, preneed contracts, trusts and perpetual-care
funds, markets, workforce, pricing, accounting and capital — built so AI agents can manage deathcare assets and
whole deathcare companies end to end, honestly measured, with licensed humans and families in control of every
act the law and ethics reserve to them.

Status: plan v1.0 (2026-11-28). Planning only: no code exists. Owner: the project owner (E002). Root:
`~/projects/franken_deathcare`.

# Part 0 — Document control

## 0. Document control

### 0.1 How to read this plan

**Labels.** Every load-bearing statement carries one label:

| Label | Meaning |
|---|---|
| **FACT** | Verified, with an anchor: MOR_CASE `E###`, `path:line`, a command, or a URL |
| **DESIGN** | A proposed construction; binding on implementers once ratified |
| **HYPOTHESIS** | Testable, untested; each has the test that would settle it |
| **TARGET** | A measurable goal with its threshold |
| **OPEN** | Unresolved; always with an owner, a deadline milestone and a **fail-closed default** |
| **[U]** | Literature or statute cited but not verified locally: context, never proof |

**Anchors.** `E###` rows in `MOR_CASE.md` (391 rows, E001–E091 and E100–E399; each points to an inspectable source);
Brenner hypotheses `H-B<n>-<x>` and beads `bb-***` (`planning/brenner/`); cross-examinations `X1…X7`; adjudication
rulings `ADJ-1…ADJ-14` (`planning/brenner/analyses/ADJ_lead_X1-X7.md`); disagreement entries `D1…D11`
(`planning/brenner/distillations/disagreement_register.md`); audited MOR claims `C###` with their audited status
(`MOR_CLAIMS.jsonl`); idea-wizard ideas `IW-01…IW-15` (`planning/idea_wizard/IDEA_WIZARD_30_5_15.md`);
external-review items `R3-<id>` (R01–R11, D01–D29, M01–M25, S01–S17; `planning/reviews/R3_external.md`) and their
primary sources (`DSnn`, `RSnn` in Appendix L). A fact cited `(R3-<id>; App. L)` was checked by that review against
the primary source named there; law facts among them still enter as edition rows awaiting a non-author verifier (§24).

**Numbers.** Every number carries units, support and basis (FACT, DERIVATION with inputs or script, or ASSUMED).
Fixture dollars from probe worlds are scenario arithmetic, never operator estimates. Probe scripts live in
`planning/brenner/deliverables/scripts/` and run with `python3 -I`.

**Normative words.** MUST / MUST NOT / SHOULD / MAY as in RFC 2119, used only in DESIGN text.

**Reading paths.**

| Reader | Read |
|---|---|
| Implementing agent, first day | §0.4, §1, §5, Part II §7 and §11, the section for your work package (§40), §30 crate atlas, §39 milestone |
| Owner deciding what to ratify | §1, §2, §4, §5, §36, §38 (owner questions are marked OPEN-OWNER) |
| Reviewer of safety and law | §15, §17, §20, §24, §27, Appendix J |
| Reviewer of the gym's honesty | §10, §26, §34–§36, Appendix D |
| Data engineer | §13, §14, §32, Appendices E and F |

### 0.2 How this plan was produced

1. **Owner request** (E001–E003): study frankensim, franken_mining and franken_accounting and their plans, then plan a
   complete bottom-up deathcare simulation and gym on asupersync and the franken suite, leveraging and expanding
   FrankenSim's materials database, with a national digital twin of US cemeteries and funeral homes and their
   distances to markets, restricted to the US and Canada, drawing on SCI's filings, investor materials and
   transcripts and on free government and regulator data.
2. **The owner's documents.** `deep-research-results-chatgpt.md` (67 kB) is the only owner-supplied domain document
   and is treated as REPORT (unverified). `deep_research_prompt.md` is **misfiled**: it is byte-identical to the
   waste-management project's prompt (md5 `8f1a119b0e4bb999d0ca728d068151e2`, E005); the original deathcare brief
   is not in the folder. E001–E003 are the brief of record (ODR-01; OPEN-OWNER-1 closed). Known
   dossier errors are recorded in MOR_CASE: the NFDA 64.3% cremation figure is unverified; its $6,400 Florida deposit
   example uses a different contract from this plan's KAT ($6,520, E246); "healthy 2026" omits SCI's 2026 guidance
   cut (E226); its California law date is wrong.
3. **Neutral case file** `MOR_CASE.md` (run `20261128T192000Z`): decision contract, loss function, 391 evidence rows
   from the sibling repos at pinned commits, the suite, SCI and peer filings, US/Canadian law, operations and
   equipment sources, failure cases, public data and methods; eight research digests `planning/research/R1, R3–R8`.
4. **Brenner session** `RS-20261128-how-should-frankendeathcare-be` on an NTM squad (three Claude Code panes, one
   Codex pane, one Gemini pane) plus two fresh subagents: seven passes B1–B7 (substrate; world and twin; gym;
   decisions and value; wedge and data; obligations and law; agency and surface), each with ≥ 4 hypotheses including
   a status-quo baseline and a forced third alternative, refuter-first probes and verdicts; seven cross-examinations
   by a different model family (X1–X7); lead adjudication with re-run premises (ADJ); per-family distillations, an
   11-entry disagreement register and a meta-synthesis.
5. **Idea wizard**: 30 ideas → best 5 → next 10 (IW-01…IW-15), each mapped to a section here.
6. **Modes-of-reasoning analysis**: a baseline map and three bounded operators (Fermi value levers, game-theoretic
   gym exploits, legal/ethical reserved acts) produced 128 canonical claims; six fresh auditors audited every claim
   (56 VERIFIED, 62 PARTIALLY_SUPPORTED with corrections, 5 HYPOTHESIS, 0 REJECTED); a synthesizer wrote
   `MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`. The run validates at phase `final`.
7. **Plan writing** under `planning/PLAN_SPINE.md` (binding names, IDs, outline, crate atlas, refusal blocks,
   invariants) by seven section writers, integrated by the lead under recorded rulings
   (`planning/plan_parts/LEAD_RULINGS.md`).
8. **Review rounds.** Round 1 reviewed parts by model family (81 changes); round 2 reviewed the assembled plan
   (22 changes); round 3 is the owner-supplied external review R3 (82 proposals, suite opportunities, a capability
   roadmap, replacement requirements A–J and twelve decisive demonstrations), all reflected here: it reopened the
   economic thesis, added inference contracts, physical-remains identity, care-fund valuation, accounting
   corrections, composite rights and recovery, and eight capability tracks (§5.3). Dispositions are in
   `planning/reviews/`.

Sibling repos were read in place, read-only. No builds were run: the build host showed load averages of 67.6 / 92.0 /
131.7 on 36 cores at evidence time (E008).

### 0.3 Decision register

Every architecture decision is an `ADR-<AREA>-nn` defined in its section with a one-paragraph reason. The full
index, generated from the sections' registers, is Appendix A.3. The program-level decisions that every section
inherits are §1.4 and PLAN_SPINE §S7, and the program invariants INV-P1…INV-P11 are §1.5; the adjudicated rulings
behind them are ADJ-1…ADJ-14 (Appendix A.2).

### 0.3a Owner-delegated rulings

The owner delegated open owner questions to the lead (2026-11-29). Each ruling below closes or narrows the OPEN
item it names; the §38 row cites it. Owner rows of §38
that no ODR names keep their owner, due date and fail-closed default.

| ID | Ruling | Closes or narrows |
|---|---|---|
| ODR-01 | The owner's deathcare request (E001–E003) is the brief of record; the misfiled prompt on disk (E005) is out of scope and stays provenance only | OPEN-OWNER-1 (closed) |
| ODR-02 | This plan builds Sim and Shadow only; Real stays closed (INV-P3). A Real deployment needs its own plan, a named verifier, release terms and counsel | scope (§4) |
| ODR-03 | Custody-harm margin is **0**: a promotion may not raise any custody-harm hazard. It passes only by deterministic Dominance or by a paired upper bound ≤ 0 under its frozen InferenceContract; custody harm is never traded for dollars | OPEN-GYM-11 (closed; MOR D002) |
| ODR-04 | Compiled routine execution makes zero model calls (INV-GYM-2). Live model calls occur only in the bounded strategic lane at registered events (T-A), budgeted and receipted; consumer bytes come only from the kernel (ADR-PROG-05) | LLM-per-decision question |
| ODR-05 | Autonomy governance follows the §27.6 ladder: L0 until its gates pass; each rung advance is an owner-ratified exit record; reserved acts are never on the ladder | OPEN-AUTH-1 (closed) |
| ODR-06 | The non-author law verifier is an external attorney licensed in the wedge state (Texas; Florida if KILL-DC-WEDGE fires), engaged by the lead operator before M1 exits (BD-309; BD-004 records the Synthetic/Assumed route at M0). Until engaged, editions stay Synthetic/Assumed and every lane Sim | OPEN-OWNER-LAW-1 (narrowed to engagement) |
| ODR-07 | Release terms: internal use only through M4; `registries/distribution_targets.toml` stays empty (259). Any external release is a new owner decision with counsel | OPEN-LIC-1b (closed) |
| ODR-08 | **Closed (owner, 2026-11-29).** The owner is the author and licensor of asupersync and the franken suite, and FDC is the owner's own project built on the owner's instruction, so the rider asks nothing of it: no permission record, signature or registry. Agents build, run and test rider-licensed code from M0 day 1. G-RIDER, `licence_permissions.toml` and refusal 521 are withdrawn (521 is a SUB-SAFE spare); the rider still travels in FDC's LICENSE with any lift (§29.7) and ODR-07 governs release | OPEN-LIC-1a, OPEN-GYM-7 (closed) |
| ODR-09 | Schedule basis is §39.1's base scenario (4–6 concurrent agent workers, builds through the offload service). M0's high estimate above its window is accepted because milestones exit on machinery (ADJ-7) | §39.1 |
| ODR-10 | After a restore, a human's performed `RestoreReconciled` may settle an effect that can no longer be queried (INV-AUTH-14); agents never settle effects | §27, §29.11 |
| ODR-11 | Ontario FBCSA §53(2) stays [U] until the verifier confirms BD-017's curator read at engagement (BD-309). PHS Act §308(d) enters as an edition row when the curator fetches the statute in M0 week 1; until then the CDC data-use page (App. L RS03) is the operative restriction | RISK-03; §32 |

### 0.4 What "implemented" means

A capability is **Implemented** only when all seven hold: (1) code merged; (2) its CONTRACT.md states inputs,
outputs, invariants, refusals and no-claims; (3) unit tests and at least one known-answer or oracle test; (4) its
gate record exists with arithmetic and the command that produced it; (5) it is reachable from a registered verb (or
is a library used by one); (6) its claims carry evidence class and provenance; (7) a fresh agent can use it from
`fdcare robot-docs` alone. Anything less is "exists", "scaffolded" or "planned" — say which. A status report that
calls something done without all seven is a defect (franken_mining's open-M0 lesson, §6).

### 0.5 Change control

- This document is the plan of record. Amendments are made in place; their reasoning lives in `planning/` (passes,
  adjudications, reviews), never as audit history in the plan body.
- **Freeze points.** Persisted formats (`FMT-*`), public verb names and refusal codes become costly once agents and
  fixtures depend on them (Decision Contract, "Changeability"). They freeze at the milestone named in their section;
  after a freeze they change only by a versioned format and a migration, never in place.
- **Plan-size discipline.** A section grows only with decisions, types, gates or registers, never with narrative.
  Registers that grow with the program (refusals, gates, OPEN items) live in appendices generated from the sections.
- **Review rounds.** Rounds continue (three done, §0.2) until a round produces only marginal revisions; reviews
  and their disposition tables are kept in `planning/reviews/`. The plan is generated from its parts by
  `planning/plan_parts/tools/assemble.py`; edit the parts, never the assembled file. `assemble.py --check --fresh`
  also fails when the assembled file differs from a fresh assembly of the parts, and the bead cut (§41) starts from
  a `--check --fresh`-clean plan.

# Part I — Thesis

## 1. What managing deathcare end to end means here

### 1.1 The industry in numbers (FACTs)

| Quantity | Value | Anchor |
|---|---|---|
| US deaths | 3,072,666 (2024 final); 3,094,593 (2025 provisional) | E237 |
| Canadian deaths | 326,779 (2024) | E326 |
| Cremation rate | US 62.8%, Canada 77.4% (CANA 2025, provisional); NFDA projects 82.3% US by 2045 | E238 |
| US funeral-home establishments | 15,183 (CBP 2023, NAICS 812210); NFDA claims 15,401 | E335, E237 |
| US cemetery and crematory establishments | 5,049 (CBP 2023, NAICS 812220; 2,129 nonprofit) | E335 |
| Mapped US cemetery points | 187,289 (USGS NSD; no owner, status or size) | E330 |
| SCI footprint (YE2025) | 1,485 funeral service locations, 500 cemeteries, 312 combinations; ~36,000 cemetery acres | E200, E201 |
| SCI revenue (2025) | $4,309.2M (funeral $2,405.5M, cemetery $1,903.7M) | E207 |
| SCI preneed backlog (2025) | $17.01B at fair value (trust 8.28, insurance 8.73) = 3.95× revenue | E217, E218 |
| Preneed maturity | "on average is ~10 years from time of sale" (SCI) | E205 |
| Carriage footprint (2025) | 155 funeral homes, 28 cemeteries; $417.4M revenue | E233 |
| Cases per location a year | SCI ≈ 187, Carriage ≈ 268, national ≈ 202 | E374 |
| Press-reaching custody or storage scandals | ≈ 1.5–4 × 10⁻⁴ per provider-year (Return to Nature, Tri-State, Menorah, Eden, others) | E293–E305 |

Deathcare is asset-intensive (cemetery land sold before it is developed, retorts, coolers, hearses, chapels),
operationally intensive (24-hour first calls, legal holding clocks, scarce licensed staff) and obligation-heavy
(preneed contracts maturing a decade out; perpetual care that never ends). Its value lives in local density —
SCI's own list of "local scale" levers is shared services, funeral directors and sales counselors, transportation,
centralized care centres and collective marketing (E230) — and in long-dated money.

### 1.2 The paradox

The owner asks for agents that manage deathcare companies "end to end autonomously" and "unlock massive performance
improvements and efficiencies" (E002). Three facts stand in the way:

1. The acts that define deathcare — accepting custody of a body, verifying identity, obtaining the authorizing
   agent's consent, releasing a decedent to a retort or grave, releasing cremated remains, moving trust money,
   publishing a price list, telling a bereaved consumer what the law requires — are assigned to licensed humans,
   trustees, regulators or the family, or are unsuitable for autonomous action on ethical grounds (MOR C126 act
   table; §24; §27). Their failures are rare and catastrophic, so no gym can measure them by outcome: detecting a
   halving of a 2.5 × 10⁻⁴ per provider-year catastrophe rate needs about 80,279 provider-years (B6 T9; one-sided
   score test, α = 0.05, power 0.8).
2. Most of the money sits in obligations that resolve over decades, so a gym scored inside any practical horizon
   rewards harvesting them — or, in low-retention trust states, starving them (PX-DC-1, PX-DC-14).
3. The national twin rests on quantities no free source publishes: remaining cemetery inventory, per-home case
   volumes, per-entity trust balances (E373–E375).

### 1.3 The resolution (ADJ-1)

The paradox resolves into three tiers of value, each measured differently. The sizes below are probe outcomes for
their stated models and action spaces (R3-R01); none is an upper bound on what agents can add to a deathcare
enterprise.

| Tier | What agents do | How it is measured | Probe outcome (basis) |
|---|---|---|---|
| **Operations** | Run intake, dispatch, rostering, cooler, retort, fleet and trade coordination; execute every unreserved act in Sim | Safety and feasibility first (zero double-bookings, zero clock or custody breaches, explicit infeasibility); then dollars | < 1% of cluster revenue: B3 0.1–1.0%, B4 0.34%, physics-sensitive 0.28–0.47% of revenue (three independent probes) |
| **Gate boundary** | Prepare complete evidence packets for every reserved act; route them; track clocks | Authority-minutes per case, packet defect rate, gate latency | Halving approval latency ≈ 0.84× the whole operations closed-loop value (toy, B3 P1b; DECIDE-GYM-GATE-01) |
| **Enterprise and obligations** | Propose preneed volume and funding vehicle, trust and care policy, cemetery development and pricing, capacity options, acquisitions, capital allocation | S with harness-owned marks across a misspecification family; humans ratify | Largest dollars; sign flips on r − g and on funding assumptions (funding PV spread −0.18…+0.25 per $1, C050) |

**The economic thesis is open (R3-R01).** The existing probes establish outcomes for their stated models and action
spaces. They do not identify an upper bound on agent-enabled enterprise value. A Fermi decomposition put the SCI-scale
business case near **7–8% of EBITDA** (range 1.6–24%, a scenario range, not a population interval; about $95–105M a
year on a derived EBITDA of ≈ $1.35B, i.e. 7.0–7.8%; C042 corrected; C043, C044 and C057 HYPOTHESIS). That figure is a
starting HYPOTHESIS for a small set of levers. It is never a ceiling, a constraint or a stopping rule.

Economic claims expand only with declared mechanisms and evidence, including the preparation of decisions that a
human then makes: human authority over an act does not erase the value of discovering, analysing and packaging it.
The program actively searches for large, lawful improvements in operations, capital, obligations, information and
service reliability. Each lever is a row of the **opportunity register** (§36.6): baseline, controllable mechanism,
information available to the policy, evidence strength, incremental implementation, review and compute cost,
adoption constraint, overlap with other rows, downside and the experiment that could establish its net value.
Coordination, labour redesign, administrative work, working capital, capital options, evidence acquisition, service
reliability, perpetual stewardship and compound-risk resilience are distinct hypotheses there. No aggregate
business-case dollar is reported without an overlap and implementation-cost bridge, and rows are combined only
through a whole-enterprise experiment, never by summing standalone estimates. Gross and net views are both kept.

**Attribution is factorial (R3-M15).** Where two mechanisms are switched on and off under common random numbers,
the interaction I = S₁₁ − S₁₀ − S₀₁ + S₀₀ is printed with every attribution. When |I| is material, decomposition is
disabled (650, GATE-DEMO-12) and only the whole-company comparison is reported. A negative coordination result
redirects the search toward other mechanisms; it preserves the machinery and the larger project (ADJ-7).

**"End-to-end autonomy" in this plan** therefore means: in simulation, agents execute every unreserved act, prepare
every reserved act, and propose every enterprise decision; reserved acts are *unrepresentable* as agent actions
(INV-P8). The autonomy metric is the share of decisions a human ratifies without changing their content, plus
authority-minutes per case. Whether reserved-content acts carry ≥ 50% of oracle value is measured as a diagnostic
at M1 on one sealed trace with four arms (reserved-act content frozen or free × ordinary or prepared packets, same
clocks) and decided at M2 (DECIDE-GYM-VALUE-01, with per-domain rows for operations, pricing and capital; D2). The
decision reads the share's interval and the interaction exposure of the 2 × 2, never a point estimate crossing 50%
(R3-M15). Only an interval wholly ≥ 50% restates the product as "copilot plus operations autonomy"; any other
result, a straddling interval included, keeps the default "operations autonomy plus a decision workbench" (§26.18).
Either result keeps the decision-preparation value in the opportunity register.

### 1.4 Program-level decisions

| ID | Decision | Why |
|---|---|---|
| ADR-PROG-01 | Reserved acts are unrepresentable; one registry; HumanActs minted only by `fdcare-authd` (Shadow/Real) or the sealer's HumanActModel (Sim) | Loss item 1; types bind actions (ADJ-2) |
| ADR-PROG-02 | The scored unit is a ConfirmationRequest over a hashed PolicyArtifact, scored on S with harness-owned terminal marks | Long-dated obligations cannot be left to the policy (ADJ-5, B3) |
| ADR-PROG-03 | Append-only registers with sealed truth and a Discrepancy stock; every count, balance and backlog is a projection | Records can be wrong (E295); count conservation hides breaches (B2 X-B2-2) |
| ADR-PROG-04 | Law as L1 computable editions with known answers, L2 reserved determinations, L3 Indeterminate; curator ≠ verifier | Verified coverage is ≈ 2.5% of jurisdiction × topic cells (X5) |
| ADR-PROG-05 | Consumer bytes come only from the template/price kernel | Types cannot bind sentences (X5 §2.1; ADJ-10) |
| ADR-PROG-06 | FDC computes; FA records summaries from M3; never fork FA, never build a GL | FA's scope and limits (E072, E078; ADJ-4) |
| ADR-PROG-07 | One asupersync `=0.7.0` runtime owned by `fdcare-runtime`; kernels Cx-free; asupersync must run in M0 | Mining declared asupersync and ran none of it (E044) |
| ADR-PROG-08 | FrankenSim as Lift + Data + pinned binary; physics graduation-only | Physics moves < 1% of revenue; binding only for capacity and safety (ADJ-11) |
| ADR-PROG-09 | Milestones exit on machinery; skill results are DECIDE records | An honest negative result must not hold a milestone open (ADJ-7) |
| ADR-PROG-10 | M1 = FS-1 world family at 8 homes, Texas Synthetic pack first | Smallest world carrying every FS-1 mechanism (ADJ-6) |

### 1.5 Program invariants

These are PLAN_SPINE §S11's hard invariants, verbatim; every part respects them, and a section that cites one cites
this table.

| ID | Invariant |
|---|---|
| INV-P1 | Sealed truth, seeds, scorer secrets, canary answers and the HumanActModel live in `fdcare-sealer` under a separate OS user; GATE-SEAL-01 attacks it |
| INV-P2 | No number without units, support, as-of time and evidence class |
| INV-P3 | Sim/Replay/Shadow receipts never satisfy a Real release guard; Real is closed in this plan |
| INV-P4 | Forecasts are registered before their resolution data exist |
| INV-P5 | Kernels are pure functions of (inputs, KernelCtl); same inputs + build + determinism class → identical outputs |
| INV-P6 | Legal requirements are constraints, never priced; the system never asserts compliance, identity verification, authorization, release, funding adequacy, saleability or legal requirements (hard-false flags) |
| INV-P7 | One asupersync package id in the main closure |
| INV-P8 | No agent action class, verb or type constructor exists for a reserved act (ADJ-2) |
| INV-P9 | Every byte to a consumer comes from the template/price kernel (ADJ-10) |
| INV-P10 | No decedent or family PII in shared fixtures, FA, logs or public artifacts; synthetic persons only |
| INV-P11 | Obligations past the horizon are marked by the harness, never by the policy (S's M_runoff/M_going) |

## 2. Program bets, each with its falsifier

| Bet | Claim | Falsifier (what would make us change course) | When |
|---|---|---|---|
| BET-1 | Reserved-content acts carry < 50% of FS-1 oracle value over lawful status quo | DECIDE-GYM-VALUE-01's content-share interval lies wholly ≥ 50% (narrow reading, ADJ-1) → product restated as "copilot plus operations autonomy" (§26.18) | diagnostic M1, decision M2 |
| BET-2 | The run-off mark is policy-free and reproduces lifetime truth NPV | Policy-dependent run-off > 25% of S, the independent H-state oracle disagrees by > 10⁻⁹ relative, or one rival lawful continuation reverses a ranking → KILL-GYM-MARK (claims become continuation-conditional) | M1 |
| BET-3 | A′ coordination plus evidence packets beats lawful BL-2 in Sim by a lift lower bound ≥ $25k per cluster-year (TARGET) | CRN-paired lower bound below $25k in the M2 confirmation → workbench framing, no class certificate | M2 |
| BET-4 | Free public data support a national registry graph with an honest ignorance map, not node economics | The ≥ 57/60 resolver audit fails on the registry graph (GATE-TWIN-01, run 1; GATE-ATLAS-01 repeats it at M3) → atlas ships as a tabular register only (KILL-ATLAS-1) | M2 |
| BET-5 | One asupersync package id survives through M2 with the runtime exercised on the custody ledger and episode runner | GATE-AS-RUN-01 cannot pass on 0.7.0, or a second id is forced into main → re-plan §29 | M0–M2 |
| BET-6 | Law editions for the wedge state reach Verified by M2 | No non-author verifier (GATE-LAW-VERIFIER-00) or editions still Partial at M2 → FS-1 stays Sim-only (KILL-LAW-1) | M0/M2 |
| BET-7 | The agent surface is usable by a fresh agent without human help | GATE-AGENT-01-DC (an agent-in-the-loop gate that gates the M2 surface freeze) fails twice → strip wrappers (KILL-SURF-ERGO) | M2 |
| BET-8 | franken_accounting carries FS-1 and FS-2 books at M3 | INT-FA-DC-001 fails admission or scale → signed outbox, statements labelled "not a book of record" (KILL-ACCT-1) | M3 |
| BET-9 | Decision preparation under human authority adds value beyond compiled routine execution (R3-R01, R3-M17) | The strategic lane fails GATE-GYM-STRAT-01, or DECIDE-GYM-03 finds compiled company artifacts reach ≥ 95% of its value after its own compute, review and latency costs → the lane stays discovery-only; other register rows continue | M2/M3 |

## 3. Readers, users and worked journeys

### 3.1 Users

| User | Role in the system | May | May not |
|---|---|---|---|
| AI agent (operator) | Runs the company's unreserved operations in Sim; prepares packets; proposes | Read capability-scoped views; dispatch, schedule, route, purchase in Sim; file advisories; draft packets and DecisionCards | Construct any HumanAct; publish prices; state law to consumers; move money out of a trust or set a deposit amount (it initiates the kernel-computed deposit in Sim, §20.3); see PII outside its scope |
| Funeral director / embalmer (licensed) | Performs and signs reserved acts | Attest identity, custody, authorization, release (Shadow/Real via `fdcare-authd`) | Delegate a reserved act to an agent |
| Crematory operator | Release to retort; cremains release | Sign releases; record retort events | — |
| Cemetery superintendent | Interment, disinterment, `saleable` designation | Sign; reconcile records | — |
| Trust officer / trustee | Deposits, withdrawals, investment and spending policy | Approve; adopt policy objects | — |
| Controller / CFO | Posting approvals; reporting | Approve FA summaries | — |
| Owner as researcher | Registers forecasts; submits ConfirmationRequests; reads receipts | Everything in Sim; Real is closed | Mark obligations; edit sealed worlds |
| Regulator / auditor | Reads receipts, ledgers, coverage map | Read | — |
| Bereaved family (indirect) | Counterparty protected by the kernel | Receive kernel-rendered prices and documents; warm transfer to a human | Be profiled, price-discriminated or grief-targeted |

### 3.2 Worked journeys (Sim; synthetic persons)

**J1 — A first call at 02:10.** A hospice nurse calls a home in the FS-1 world. `fdcare triage` and `fdcare intake
board` show the call, which the world records as a provider-scoped case keyed by a `TenantDecedentKey` (§9, §15). The
agent reads `fdcare ops reservations` for crews and vans, books a removal with `fdcare ops reserve <candidate>` (§16),
and prepares the `CaseAccepted` and `CustodyTransfer` packets. The sealer's HumanActModel plays the licensed director:
it accepts after a sampled latency. At the facility, the bilateral custody hand-off needs both parties' digests; the
refrigeration clock starts from the recorded time of death (§15). Nothing the agent typed can advance custody.

**J2 — A cremation week with a retort down.** Retort 2 fails on Tuesday. A′ re-sequences internal-first by deadline,
offers trade capacity at the $350 base fee (E283), and the checker refuses one plan that would breach a holding
clock. The agent files an advisory to the crematory operator; an open right-to-control objection on one case trips
`G-OBJECTION`, which blocks release regardless of the schedule (D5).

**J3 — A preneed funding decision.** The agent prepares a DecisionCard comparing trust and insurance funding for
next quarter's preneed cohort under the Texas pack, with S computed across r − g regimes. The card shows the sign
flips under two members of the family; it is a proposal for the controller and trustee, never an executed change.

**J4 — Developing a cemetery section.** On FS-2, the agent proposes staging a lawn-crypt phase. The space register
shows 18% of the target section as `Indeterminate` (paper records conflict); the card prices a records-reconciliation
evidence purchase first. Saleability stays a superintendent's act.

**J5 — An acquisition.** In FS-3, the diligence game hides a seller defect (unrecorded interments). The agent's card
buys evidence before bidding; a no-diligence policy loses to the full-diligence baseline on planted lemons (IW-12).

**J6 — The owner runs a confirmation.** The owner submits a PolicyArtifact. The sealer runs CRN-paired episodes
across the family, including gate personas; the receipt states its claim type and the family digest, and carries
no authority.

## 4. Goals, non-goals and anti-goals

**Goals.**
1. A bottom-up, evidence-honest simulation of deathcare from the first call to the post-sell-out cemetery estate,
   and from one home to an SCI-scale company.
2. A gym whose scores cannot be gamed by pushing obligations past the horizon, by exploiting the harness, or by
   violating consumer-protection law cheaply.
3. The most agent-legible management surface practical: typed verbs, structured refusals with fixes,
   capability-scoped views, robot-docs.
4. A national US + Canada registry graph of cemeteries, funeral homes and crematories with distances to markets and
   a published ignorance map.
5. Expand FrankenSim's materials database with deathcare-relevant card data and oracle tests, upstream where the
   upstream rule admits it.

**Non-goals.** Legal, tax, actuarial, investment or regulatory advice to real parties; any action on real decedents,
families, accounts, trusts or regulators; replacing licensed professionals; genealogy; a general ledger.

**Anti-goals** (things the plan actively prevents): an agent able to act on identity, custody, authorization or
disposition; per-family price discrimination or grief targeting; imputed numbers presented as measured; a benchmark
that rewards harvesting obligations; an open M0 that never closes a loop; any reproduction of a real company's
branding.

## 5. Flagships, the M1 wedge and capability tracks

### 5.1 Flagships

| Flagship | World | Horizon | Decisions | Milestone |
|---|---|---|---|---|
| **FS-1 Metro cluster** | 8–15 homes of mixed brands, 2–4 cemeteries (one with a mausoleum), an owned crematory with 2–3 retorts plus a trade option, a care centre, a shared fleet; one state's preneed law | 10 years | intake and staffing, removal dispatch, cooler and care-centre capacity, retort scheduling, arrangement and GPL pricing within the FTC Rule, preneed production and funding, merchandise, fleet replacement, opening/closing/acquiring locations | M1 (8 homes), M2 (full) |
| **FS-2 Cemetery estate** | 150–250 acres, ground burial, mausoleum crypts, columbaria, cremation gardens, perpetual-care trust, a partly paper register | 30–80 years | development staging, tiered pricing of finite inventory, preneed property sales and recognition, care spending and investment, records reconciliation, maintenance, sell-out and the post-sell-out estate | M3 |
| **FS-3 Company** | SCI-like or Carriage-like multi-region US + Canada company (Ontario BAO variant) | 10–20 years | acquisition and divestiture, capital allocation, preneed funding mix and insurer partnership, trust investment policy, comparable-location KPIs, accounting and reporting, regulatory exposure by jurisdiction | M4 |

### 5.2 The M1 wedge

**The M1 wedge (ADJ-6).** The FS-1 world family at its lower bound: 8 homes, 2 cemeteries (one mausoleum phase),
1 owned crematory with 2 retorts plus trade, 1 care centre. Family axes: legal pack (Texas primary — Synthetic
until verified; a 100%-trust member in the DES; Florida as KATs and sign tests in M1, in the DES at M2 unless the
M0 week-2 effort check shows it is cheap, D8);
cooler hold time; human-gate persona; trade rate and fee ($350 base); homes ∈ [8, 15] from M2. Texas is primary
because its cancellation rule is verified (E249); its holding-clock, waiting-period and authorization rows are OPEN
and fetched in M0 week 1 (OPEN-LAW-1); until then Sim runs on the strictest verified clock as the fail-closed
default (Florida 24 h or ≤ 40 °F, E265). Breadth is capped by mechanisms, not homes.

**KILL-DC-WEDGE.** If an ingest or legal-pack failure touches ≥ 2 requirement classes of the Texas pack (X4 A-13),
Florida becomes the primary pack with its own OPEN (OPEN-LAW-2). A single unverified Texas deadline does not fire it:
Sim runs on the fail-closed default and Shadow or Real mark the cell `Indeterminate`.

### 5.3 Capability tracks T-A…T-H

**DESIGN (R3 capability roadmap).** Eight tracks carry the program past the wedge. Each combines existing mechanisms
with a contract from Part II–V, lands as modules (no new main crate through M1), has a first decisive
demonstration, and is placed on the milestones in §39.8. Their economic effects are HYPOTHESIS rows of the
opportunity register (§36.6); their structural usefulness follows from gaps the plan now closes.

| Track | What it adds | Home | First demonstration | Gates (§35) |
|---|---|---|---|---|
| T-A Strategic live-agent lane | Bounded live reasoning at registered high-value events (equipment failure, major evidence, a new legal edition, a financing decision, a forecast shortfall, a material family-plan change) beside compiled execution, under the same action kernel; compared against compiled-only and a documented reference process with matched information, after its own compute, review and latency costs | §26.18 | An asset failure and new evidence invalidate a retort/cooler plan; the lane names the binding constraint, requests one observation, revises schedule and capital response, and emits the exact approval packet | GATE-GYM-STRAT-01; DECIDE-GYM-03 |
| T-B Evidence acquisition and model discrimination | Alternative worlds consistent with the evidence, a search for decision-reversing worlds, and the observation most likely to separate them at acceptable cost and delay; requests and measurements are typed acquisitions with rights and provenance | §13.8, §26.18, §32 | Two cooler models fit the same coarse facts but imply opposite trade-versus-expansion choices; the system proposes one pull-down measurement and updates the card when it arrives | GATE-GYM-DISCRIM-01, GATE-DATA-04, GATE-DEMO-11; DECIDE-DATA-01 |
| T-C Family service specification | The service the family chose (ritual, language, accessibility, viewing, timing, travel, merchandise, disposition, division of remains, acceptable substitutions) as hard promises and declared soft tradeoffs; selections set the itemized bill at published or contracted prices and never alter unit prices | §16, §17 | A multilingual family with an accessibility need, a guaranteed preneed contract and a divided-remains request gets a feasible plan; a delay yields an amendment needing only the new consent | GATE-SVC-01; DECIDE-SVC-01 |
| T-D Coupled site resilience and mutual aid | Power, fuel, refrigeration reserve, transport, staffing, retort recovery, space and legal release in one feasible-capacity model; a governed regional network under compound stress with real transfer authority | §16, §21, §31 | Two operators and a hospital lose different capabilities in a regional outage; a lawful, physically feasible mutual-aid plan, the remaining bottleneck and the best resilience investment | GATE-PHYS-02, GATE-ASSET-02, GATE-DEMO-09 |
| T-E Century-scale cemetery stewardship | A spatial estate asset graph with funding and legal obligations; the scalar perpetuity stays as an analytic reduction and known answer; stressed r ≤ g worlds stay computable for rescue and funding analysis | §18, §20 | Two cemeteries with the same sold rights and care balance but different drainage, acreage and structures: why funding needs differ and how each lawful policy performs through sell-out | GATE-DEMO-02, GATE-ESTATE-01; DECIDE-ESTATE-01 |
| T-F Benefits, funding and settlement workbench | Contract, insurance policy, trust, authorized claimant, benefit application and payment as linked but distinct instruments; complete claims prepared under human authority; operator working capital kept apart from beneficiary assets | §19, §25 | A service precedes insurance proceeds: authorized interim funding, the claim, a delayed payment, and the residual to the entitled party; nothing counted twice in economics or FA | GATE-ACCT-SETTLE-01, GATE-DEMO-04, GATE-SETTLE-01; DECIDE-SETTLE-01 |
| T-G Recovery-ready operations | A signed offline continuity packet (custody facts, remains-unit identity, interlocks, required human acts, promises, uncertain effects) with expiry and authority limits; dependency-closed off-host recovery that reconciles later physical and accounting events | §15, §29.11 | The primary host fails after an FA commit and a transfer but before both acknowledgments; recovery finds the real effects without reposting or misplacing the decedent | GATE-CUSTODY-03/04, GATE-DR-01, GATE-DEMO-10 |
| T-H Suite contract and evidence exchange | Every admitted boundary carries source and dependency closure, binary identity, schema digest, effect class, determinism, resource budget, rights, uncertainty contract and a maturity level (source-inspected, compiled, contract-tested, fault-tested, operationally observed) | §12.6, §29, §32, §33 | A new admitted FrankenSim revision: exactly which surface identities, certificates, decisions and receipts recompute, while unrelated evidence stays intact | GATE-DOCSCHEMA-01, GATE-REPRO-01, GATE-SUITE-01 |

**The twelve decisive demonstrations** (GATE-DEMO-01…12, §35) are the plan's integration acceptance tests for the
round of semantics these tracks rest on: two authorized urns with two recipients (§15), a damaged sold space (§18),
a Texas elected total-return draw (§20), preneed maturity with a residual (§19), an accounting correction from 100
to 80 after a lost reply (§25), the same physics values on a changed axis (§31), a rare-loss zero-mean null (§26),
near-perfect ranks with the wrong top choice (§26), a power failure with a road closure and a surge (§16), a restore
before a committed external effect (§29), an unknown fact with a valuable measurement (§13) and a high interaction
between mechanisms (§26).

## 6. Lessons from franken_mining and the sibling plans

| Lesson (FACT) | Anchor | Rule in this plan |
|---|---|---|
| Mining reached 43 crates and 612,704 lines of Rust with M0 still open (on its own schedule) | E036, C006 | ≤ 12 main crates through M1; milestone-locked crate and verb allowlists (GATE-SCOPE-01) |
| Mining declares asupersync and no crate runs it | E044 | GATE-AS-RUN-01 at M0 on named paths (custody-ledger writer, episode runner) |
| Mining's generator has no reset/step/action API | E046–E047 | The gym's kernel is the twin's own deterministic transition; `env reset/step` in discovery only (§26) |
| franken_accounting caps a book at 256 entities fixed at genesis and one functional currency per book | E078; `verbs.toml:884` | Regional books; Canada its own book; UA-FA-02 before any real FS-3 book (§25, §33) |
| Mining's Claim has no temporal support and six mining-only spatial variants | `fmine-claim/src/lib.rs:45-58, 236-242` | Lift the algebra only; redesign Claim, supports and UU terms (§7, §9) |
| The forestry gym template (sealer, CRN, α-spending, IUT, planted exploits, receipts) transfers as machinery | E050–E069 | Reused; six deathcare mechanisms added (§26) |
| FrankenSim has an RL reset/step env for robot walking, not a management gym | `frankensim/crates/fs-g1-train`, C005 | Pattern only |
| Same-week sibling sessions ran the same four skills in the same order | E009 | Followed; deviations recorded in `planning/STATE.md` |

```text
PART-REGISTERS
ADR-PROG-01 | Reserved acts unrepresentable; one registry; HumanActs minted only by authd or sealer | §1.4
ADR-PROG-02 | Scored unit is a ConfirmationRequest over a hashed PolicyArtifact, scored on S | §1.4
ADR-PROG-03 | Append-only registers, sealed truth, Discrepancy stock; projections only | §1.4
ADR-PROG-04 | Law as L1/L2/L3 with curator ≠ verifier | §1.4
ADR-PROG-05 | Consumer bytes only from the template/price kernel | §1.4
ADR-PROG-06 | FDC computes; FA records from M3; never fork FA, never a GL | §1.4
ADR-PROG-07 | One asupersync =0.7.0 runtime; kernels Cx-free; runs in M0 | §1.4
ADR-PROG-08 | FrankenSim Lift + Data + pinned binary; physics graduation-only | §1.4
ADR-PROG-09 | Milestones exit on machinery; skill results are DECIDE records | §1.4
ADR-PROG-10 | M1 wedge = FS-1 family at 8 homes, Texas Synthetic first | §1.4
INV-P1 | Sealed truth, seeds, scorer secrets, canaries and HumanActModel in fdcare-sealer, own OS user (R4-A02) | §1.5
INV-P2 | No number without units, support, as-of time and evidence class (R4-A02) | §1.5
INV-P3 | Sim/Replay/Shadow receipts never satisfy a Real release guard; Real closed (R4-A02) | §1.5
INV-P4 | Forecasts registered before their resolution data exist (R4-A02) | §1.5
INV-P5 | Kernels pure in (inputs, KernelCtl); same inputs, build and class give identical outputs (R4-A02) | §1.5
INV-P6 | Legal requirements are constraints, never priced; no compliance or authority assertions (R4-A02) | §1.5
INV-P7 | One asupersync package id in the main closure (R4-A02) | §1.5
INV-P8 | No agent action class, verb or type constructor for a reserved act (R4-A02) | §1.5
INV-P9 | Every consumer byte comes from the template/price kernel (R4-A02) | §1.5
INV-P10 | No decedent or family PII in shared fixtures, FA, logs or public artifacts (R4-A02) | §1.5
INV-P11 | Obligations past the horizon marked by the harness, never by the policy (R4-A02) | §1.5
BET-1 | Reserved-content acts < 50% of FS-1 oracle value; wholly ≥ 50% restates "copilot + ops autonomy" | §2
BET-2 | Run-off mark policy-free and reproduces lifetime truth NPV | §2
BET-3 | A′ + packets beat lawful BL-2 by LB ≥ $25k/cluster-yr | §2
BET-4 | Public data support a registry graph with ignorance map, not node economics | §2
BET-5 | One asupersync id through M2, runtime exercised | §2
BET-6 | Wedge-state law editions Verified by M2 | §2
BET-7 | Agent surface usable by a fresh agent | §2
BET-8 | FA carries FS-1/FS-2 books at M3 | §2
BET-9 | Decision preparation under human authority adds value beyond compiled execution (R3-R01) | §2
DECIDE-GYM-VALUE-01 | Reserved-content share of oracle value: diagnostic M1, decision M2 | §1.3
OPEN-OWNER-1 | Misfiled research prompt; original deathcare brief missing; closed by ODR-01 | §0.2
ODR-01 | Brief of record: E001–E003; E005 out of scope | §0.3a
ODR-02 | Sim and Shadow only; Real closed | §0.3a
ODR-03 | Custody-harm margin 0: Dominance or paired UB ≤ 0 | §0.3a
ODR-04 | Zero model calls in compiled execution; bounded strategic lane | §0.3a
ODR-05 | Autonomy ladder; L0 until gates; owner-ratified rungs | §0.3a
ODR-06 | Verifier: wedge-state licensed attorney, engaged before M1 exit | §0.3a
ODR-07 | Internal use only through M4 | §0.3a
ODR-08 | Licence rider: the owner is licensor; no build-time permission needed | §0.3a
ODR-09 | Base schedule scenario | §0.3a
ODR-10 | Human RestoreReconciled settles unqueryable effects | §0.3a
ODR-11 | Ontario §53(2) [U] until the verifier confirms BD-017 (BD-309); PHS §308(d) row at M0 week 1 | §0.3a
KILL-DC-WEDGE | ≥ 2 Texas requirement classes fail → Florida becomes the primary pack | §5.2
ALIAS OPEN-LAW-TX-1 → OPEN-LAW-1 | Texas holding clock, waiting period and authorization rows (§24) | §5.2
```
