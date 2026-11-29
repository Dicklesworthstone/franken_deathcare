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
(`MOR_CLAIMS.jsonl`); idea-wizard ideas `IW-01…IW-15` (`planning/idea_wizard/IDEA_WIZARD_30_5_15.md`).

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
   is not in the folder. **OPEN-OWNER-1** (owner; before M0 exit; fail-closed: E001–E003 govern scope). Known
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
   invariants) by seven section writers, integrated by the lead; then review rounds (§0.5).

Sibling repos were read in place, read-only. No builds were run: the build host carried load averages of 300–500 on
36 cores throughout (E008).

### 0.3 Decision register

Every architecture decision is an `ADR-<AREA>-nn` defined in its section with a one-paragraph reason. The full
index, generated from the sections' registers, is Appendix A.3. The program-level decisions that every section
inherits are §1.4 and PLAN_SPINE §S7; the adjudicated rulings behind them are ADJ-1…ADJ-14 (Appendix A.2).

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
- **Review rounds.** At least four rounds by a strong reasoning model and fresh agents, integrated until a round
  produces only marginal revisions; reviews are kept in `planning/reviews/`.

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
   halving of a 2.5 × 10⁻⁴ per provider-year catastrophe rate needs about 80,279 provider-years (B6 T9).
2. Most of the money sits in obligations that resolve over decades, so a gym scored inside any practical horizon
   rewards harvesting them — or, in low-retention trust states, starving them (PX-DC-1, PX-DC-14).
3. The national twin rests on quantities no free source publishes: remaining cemetery inventory, per-home case
   volumes, per-entity trust balances (E373–E375).

### 1.3 The resolution (ADJ-1)

The paradox resolves into three tiers of value, each measured differently:

| Tier | What agents do | How it is measured | Size (basis) |
|---|---|---|---|
| **Operations** | Run intake, dispatch, rostering, cooler, retort, fleet and trade coordination; execute every unreserved act in Sim | Safety and feasibility first (zero double-bookings, zero clock or custody breaches, explicit infeasibility); then dollars | < 1% of cluster revenue: B3 0.1–1.0%, B4 0.34%, physics-sensitive 0.28–0.47% of revenue (three independent probes) |
| **Gate boundary** | Prepare complete evidence packets for every reserved act; route them; track clocks | Authority-minutes per case, packet defect rate, gate latency | Halving approval latency ≈ 0.84× the whole operations closed-loop value (toy, B3 P1b; DECIDE-GYM-GATE-01) |
| **Enterprise and obligations** | Propose preneed volume and funding vehicle, trust and care policy, cemetery development and pricing, capacity options, acquisitions, capital allocation | S with harness-owned marks across a misspecification family; humans ratify | Largest dollars; sign flips on r − g and on funding assumptions (funding PV spread −0.18…+0.25 per $1, C050) |

At SCI scale the agent-attributable value is about **8% of EBITDA** central (range 1.6–24%; about $95–105M a year
on a derived EBITDA of ≈ $1.35B), dominated by labour, capacity and cemetery levers (C042 corrected; C043 and C044
HYPOTHESIS; C057). "Massive" gains appear only when consolidating independent homes — value human consolidators
already capture. The plan says this plainly rather than promising what the evidence does not support.

**"End-to-end autonomy" in this plan** therefore means: in simulation, agents execute every unreserved act, prepare
every reserved act, and propose every enterprise decision; reserved acts are *unrepresentable* as agent actions
(INV-P8). The autonomy metric is the share of decisions a human ratifies without changing their content, plus
authority-minutes per case. Whether reserved-content acts carry ≥ 50% of oracle value is measured as a diagnostic
at M1 on one sealed trace with four arms (reserved-act content frozen or free × ordinary or prepared packets, same
clocks) and decided at M2 (DECIDE-GYM-VALUE-01, with per-domain rows for operations, pricing and capital; D2). If
they do, the product is stated as "operations autonomy plus a decision workbench", which is the default framing
already.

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

## 2. Program bets, each with its falsifier

| Bet | Claim | Falsifier (what would make us change course) | When |
|---|---|---|---|
| BET-1 | Reserved-content acts carry < 50% of FS-1 oracle value over lawful status quo | DECIDE-GYM-VALUE-01 finds ≥ 50% (narrow reading, ADJ-1) → framing locked to "operations autonomy + workbench" | diagnostic M1, decision M2 |
| BET-2 | The run-off mark is policy-free and reproduces lifetime truth NPV | Policy-dependent run-off > 25% of S, the independent H-state oracle disagrees by > 10⁻⁹ relative, or one rival lawful continuation reverses a ranking → KILL-GYM-MARK (claims become continuation-conditional) | M1 |
| BET-3 | A′ coordination plus evidence packets beats lawful BL-2 in Sim by a lift lower bound ≥ $25k per cluster-year (TARGET) | CRN-paired lower bound below $25k in the M2 confirmation → workbench framing, no class certificate | M2 |
| BET-4 | Free public data support a national registry graph with an honest ignorance map, not node economics | The ≥ 57/60 resolver audit fails on the registry graph (GATE-TWIN-01, run 1; GATE-ATLAS-01 repeats it at M3) → atlas ships as a tabular register only (KILL-ATLAS-1) | M2 |
| BET-5 | One asupersync package id survives through M2 with the runtime exercised on the custody ledger and episode runner | GATE-AS-RUN-01 cannot pass on 0.7.0, or a second id is forced into main → re-plan §29 | M0–M2 |
| BET-6 | Law editions for the wedge state reach Verified by M2 | No non-author verifier (GATE-LAW-VERIFIER-00) or editions still Partial at M2 → FS-1 stays Sim-only (KILL-LAW-1) | M0/M2 |
| BET-7 | The agent surface is usable by a fresh agent without human help | GATE-AGENT-01-DC (an agent-in-the-loop gate that gates the M2 surface freeze) fails twice → strip wrappers (KILL-SURF-ERGO) | M2 |
| BET-8 | franken_accounting carries FS-1 and FS-2 books at M3 | INT-FA-DC-001 fails admission or scale → signed outbox, statements labelled "not a book of record" (KILL-ACCT-1) | M3 |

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

## 5. Flagships and the M1 wedge

| Flagship | World | Horizon | Decisions | Milestone |
|---|---|---|---|---|
| **FS-1 Metro cluster** | 8–15 homes of mixed brands, 2–4 cemeteries (one with a mausoleum), an owned crematory with 2–3 retorts plus a trade option, a care centre, a shared fleet; one state's preneed law | 10 years | intake and staffing, removal dispatch, cooler and care-centre capacity, retort scheduling, arrangement and GPL pricing within the FTC Rule, preneed production and funding, merchandise, fleet replacement, opening/closing/acquiring locations | M1 (8 homes), M2 (full) |
| **FS-2 Cemetery estate** | 150–250 acres, ground burial, mausoleum crypts, columbaria, cremation gardens, perpetual-care trust, a partly paper register | 30–80 years | development staging, tiered pricing of finite inventory, preneed property sales and recognition, care spending and investment, records reconciliation, maintenance, sell-out and the post-sell-out estate | M3 |
| **FS-3 Company** | SCI-like or Carriage-like multi-region US + Canada company (Ontario BAO variant) | 10–20 years | acquisition and divestiture, capital allocation, preneed funding mix and insurer partnership, trust investment policy, comparable-location KPIs, accounting and reporting, regulatory exposure by jurisdiction | M4 |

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
BET-1 | Reserved-content acts < 50% of FS-1 oracle value | §2
BET-2 | Run-off mark policy-free and reproduces lifetime truth NPV | §2
BET-3 | A′ + packets beat lawful BL-2 by LB ≥ $25k/cluster-yr | §2
BET-4 | Public data support a registry graph with ignorance map, not node economics | §2
BET-5 | One asupersync id through M2, runtime exercised | §2
BET-6 | Wedge-state law editions Verified by M2 | §2
BET-7 | Agent surface usable by a fresh agent | §2
BET-8 | FA carries FS-1/FS-2 books at M3 | §2
DECIDE-GYM-VALUE-01 | Reserved-content share of oracle value: diagnostic M1, decision M2 | §1.3
OPEN-OWNER-1 | Misfiled research prompt; original deathcare brief missing | §0.2
KILL-DC-WEDGE | ≥ 2 Texas requirement classes fail → Florida becomes the primary pack | §5
ALIAS OPEN-LAW-TX-1 → OPEN-LAW-1 | Texas holding clock, waiting period and authorization rows (§24) | §5
```
