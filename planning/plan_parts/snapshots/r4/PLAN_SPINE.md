# PLAN SPINE — FrankenDeathcare (binding conventions for every plan writer)

Status: v0.1 (2026-11-28). Owner of this file: lead operator. Every writer of
`COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md` follows it; deviations go back to the lead, not into prose. Rulings in
`planning/brenner/analyses/ADJ_lead_X1-X7.md` (ADJ-1…ADJ-14) are settled and override Brenner pass text.

## S1. Names (ADR-NAME-01)

- Product **FrankenDeathcare**. Repo `~/projects/franken_deathcare`.
- Crate prefix **`fdcare-`**; CLI binary **`fdcare`**; service `fdcared` (optional); **`fdcare-authd`** (authority;
  own OS user; M2); **`fdcare-sealer`** (sealed truth, seeds, scorer secrets, synthetic canaries, HumanActModel;
  own crate, own OS user; M0); **`fdcare-mcp`** (MCP satellite workspace; M2). Refusal codes **`FDCARE-REF-nnn`**;
  env vars `FDCARE_*`; file magic `FDCR`; matdb pack ids `fdcare-<topic>-v<n>`; FA idempotency-key prefix
  **`fdcare1:`** (frozen before the first FA post, M3).
- Why: `fdc` collides (R5 §3.4); `fdeath-` reads badly; crates.io `fdcare`, `fdcare-core`, `fdcare-world`,
  `fdcare-gym`, `fdcare-sealer`, `fdcare-authd`, `fdcare-law`, `fdcare-cli` all return 404 (checked 2026-11-28).
  Every `fdc-`, `fdeath-`, `FDC-REF-` in passes and the idea wizard is renamed.

## S2. Labels and tags (inherited from franken_mining)

- **FACT** verified, with `path:line`, command, URL, or MOR_CASE `E###`. **DESIGN** proposed. **HYPOTHESIS**
  testable, untested. **TARGET** measurable goal. **OPEN** unresolved, always with owner, deadline milestone and a
  **fail-closed default**. **[U]** literature or statute not verified locally (context, not proof).
- Anchors: MOR_CASE `E###`; Brenner hypotheses `H-B<n>-<x>` (beads `bb-***`); cross-exams `X<n>`; adjudication
  `ADJ-n`; MOR audited claims `C###` (cite only with their audited status: VERIFIED / PARTIAL / HYPOTHESIS);
  idea-wizard ideas `IW-nn`.
- Every number carries units, support, basis and whether it is FACT, DERIVATION (inputs shown or script cited) or
  ASSUMED. No naked numbers.

## S3. ID families

| Family | Form | Example |
|---|---|---|
| Architecture decisions | `ADR-<AREA>-nn` | ADR-GYM-03 |
| Invariants | `INV-<AREA>-n` | INV-CUST-2 |
| Guards | `G-<NAME>` | G-HOLD |
| Refusals | `FDCARE-REF-nnn` (blocks in §S10) | FDCARE-REF-340 |
| Gates | `GATE-<AREA>-nn` | GATE-CUSTODY-01 |
| Kills | `KILL-<AREA>-<n>` with a pre-named fallback | KILL-GYM-1 |
| Bets | `BET-<n>` (program) / `BET-<AREA>-n` | BET-3 |
| Decide records | `DECIDE-<AREA>-nn` (registered results that are never exit gates, ADJ-7) | DECIDE-GYM-01 |
| Open items | `OPEN-<AREA>-n` (owner, deadline, fail-closed default) | OPEN-LAW-2 |
| Risks / pre-mortem | `RISK-nn` / `PM-n` | PM-6 |
| Planted exploits | `PX-DC-nn` | PX-DC-14 |
| Known answers | `KA-DC-nn` (closed forms), `KAT-DC-nn` (statutory/accounting) | KAT-DC-07 |
| Work packages | `WP-nn` | WP-04 |
| Beads (plan) | `BD-nnn`, table `| Bead | Title | Depends on | Done when |` | BD-014 |
| Formats | `FMT-<NAME>-n` | FMT-EDITION-1 |
| Upstream asks | `UA-<REPO>-n` (`UA-FA-`, `UA-FSIM-`, `UA-AS-`) | UA-FA-21 |
| Milestones | `M0`…`M4`: M0 = months 0–3, M1 = 6, M2 = 12, M3 = 18, M4 = 24 | M2 |

## S4. Plan outline and ownership

Part 0 Document control · Part I Thesis · Part II Epistemic core · Part III Deathcare end to end · Part IV The gym,
agency and the agent surface · Part V Substrate, suite, FrankenSim and data · Part VI Verification, gates, kills and
risks · Part VII Milestones, work packages and beads · Appendices. Section numbers in §S8 are final.

## S5. "Implemented" (seven parts; inherited)

A capability is Implemented only when all hold: (1) code merged; (2) CONTRACT.md states inputs, outputs,
invariants, refusals and no-claims; (3) unit tests and at least one known-answer or oracle test; (4) its gate record
exists with arithmetic and the command that produced it; (5) it is reachable from a registered verb (or is a library
used by one); (6) its claims carry evidence class and provenance; (7) a fresh agent can use it from
`fdcare robot-docs` alone. Anything less is "exists", "scaffolded" or "planned" — say which.

## S6. Style

Decisions, not essays. Each subsystem section: **What it owns and decisions served** (base rates, FACTs) →
**Verdicts on method** (candidate | verdict | role, with H-/X-/ADJ- anchors) → **Decisions** (ADR, one-paragraph why)
→ **Types and interfaces** (Rust sketches, DESIGN; persisted types named) → **Invariants and guards** → **Refusals**
(codes from §S10, with exit code) → **Verbs** (`fdcare <noun> <verb>` and key flags; what an agent sees) → **Gates,
decide records and kills** (arithmetic shown or script cited; fallbacks pre-named) → **OPEN** → **What it does not
claim**. Lines ≤ 118 columns. No process history in body prose beyond anchor tags. Synthetic persons only in examples.

## S7. Program-level choices already settled

1. **Value thesis (ADJ-1).** Three tiers: operations (safety and feasibility first, then tens of $k per
   cluster-year), gate boundary (evidence packets; authority-minutes and latency), enterprise/obligations
   (largest dollars, model-conditional, scored on S across families, delivered as proposals). "End-to-end autonomy"
   = agents execute every unreserved act in Sim, prepare every reserved act, propose every enterprise decision.
   Agent-attributable value at SCI scale ≈ 8% of EBITDA central ($95–105M on ≈ $1.35B, i.e. 7.0–7.8%), 1.6–24%
   range (C044, HYPOTHESIS; C042 corrected).
2. **Reserved acts (ADJ-2).** One registry `registries/reserved_acts.toml`; HumanActs are unrepresentable as agent
   actions; minted only in `fdcare-authd` (Shadow/Real) or by the sealer's HumanActModel (Sim); authorization ≠
   performance ≠ observation; missing row ⇒ Indeterminate ⇒ reserved.
3. **Holds (ADJ-3).** Kernel-enforced typed interlocks + accountable advisories with delay cost; no discretionary
   standing agent blocks.
4. **Gym (B3 as amended by X1).** Scored unit: ConfirmationRequest over a hashed PolicyArtifact vs a baseline slate
   (BL-0…BL-7, N-POS), CRN-paired on sealed FS-1-family worlds across a misspecification family including gate
   personas; α_i = α/[i(i+1)]; IUT promotion with NI to lawful BL-2, custody certified on every exposure channel
   at margin 0 (ODR-03); every ConfirmationRequest binds an InferenceContract (R3-M01); five receipt types
   (ForecastRecord, ConversationCertificate, ClassCertificate, CompositionReceipt, StrategicReceipt for the bounded
   live-agent lane, R3-M17), none conveys authority and none converts into another.
   **Score S = Σ d(t)·cash + d(H)·[M_runoff + M_going − L]** on pre-tax cash (ADJ-5); requirements tri-state, never
   priced; endpoints printed, never netted.
5. **World (B2 as amended by X7).** Append-only registers (custody, case, site/resource, space/right, contract,
   trust, market); everything else is a projection; sealed truth vs operator records with a typed Discrepancy
   stock; `TenantDecedentKey` vs `WorldDecedentKey`; national atlas = registry graph with knowledge states, never
   imputed numbers (KILL-ATLAS-1; alias KILL-B2-NUMBERS).
6. **Coordination (ADJ X3).** A′ at M1: local heuristics + shared reservation register + consolidated
   incremental-cost rule + checker; optimizer/envelopes a challenger lane (G03, G06).
7. **Law (B6 as amended by X5).** L1 computable editions with KATs; L2 reserved determinations; L3 Indeterminate;
   editions Verified only with curator ≠ verifier (GATE-LAW-VERIFIER-00 records the Synthetic/Assumed route at M0
   and is re-recorded at the verifier's engagement before M1 exits, ODR-06); coverage map is published data.
8. **Consumer speech (ADJ-10).** Template ids + typed slots only; `price(gpl_version, item_id)`; LLM free text to
   staff only; no relationship-to-interred price attribute; outbound AI voice only with prior express written
   consent.
9. **Accounting (ADJ-4, ADJ-5).** FDC computes; `fdcare-acct` compiles events → FA-format monthly intents; SimFold
   is observation + KAT parity only; FA (subprocess `fa --json`) is the sole book of record for Shadow/Real from M3;
   trusts are entities per actual instrument; per-cemetery obligations always; Canada its own book; FS-3 default
   4 US regional books + 1 CAD (658–695 entities); never fork FA, never build a GL.
10. **Substrate (B1 as amended by X2).** Six postures (Consume, Lift, Data, Airlock, Oracle, Pattern); one
    asupersync `=0.7.0` in the main closure owned by `fdcare-runtime`; kernels Cx-free; GATE-AS-RUN-01 at M0 on the
    custody-ledger writer and episode runner; FrankenSim = Lift + Data + pinned binary/worker, graduation-only
    physics (ADJ-11).
11. **Wedge (ADJ-6).** One FS-1 world family; M1 at 8 homes; TX primary legal pack (Synthetic until verified), FL
    second, a 100%-trust member; family axes listed in ADJ-6.
12. **Milestone discipline (ADJ-7, B5).** Exits on machinery only; skill results are DECIDE records; milestone-locked
    crate and verb allowlists (`xtask check-allowlist`, GATE-SCOPE-01); ≤ 12 main crates through M1.
13. **Data (ADJ-8, ADJ-12, B5).** Rights are a composite `SourceRights` label (confidentiality, tenant scope,
    purposes, licence obligations, export, retention) from commit 1; the five storage lanes (T0/T1 core, T1-SA
    ODbL, T1-SUP WONDER, T2 internal, T3 excluded) are derived from it, never set (R3-S05). Day-1 vintage
    snapshotter; StatCan monthly-batch lane with `Stale`; WONDER county × month TSV lane under the source's
    versioned reliability rule (R3-R04); routing in the ingest closure from M2. Forecast value is read only from
    DECIDE-DEMAND-03, in Sim (R3-R03).

## S8. Section-level outline (final numbering)

- **Part 0 Document control** — §0.1 how to read · §0.2 how this plan was produced (MOR_CASE, Brenner B1–B7, X1–X7,
  ADJ, distillations, idea wizard, MOR claims/audit; the misfiled research prompt, E005) · §0.3 decision register ·
  §0.3a owner-delegated rulings (ODR-01…ODR-11) · §0.4 "Implemented" · §0.5 change control.
- **Part I Thesis** — §1 what "managing deathcare end to end" means; the paradox and its resolution (ADJ-1);
  program decisions (§1.4) and the program invariants of §S11 (§1.5) ·
  §2 program bets with falsifiers · §3 readers, users and worked journeys · §4 goals, non-goals, anti-goals ·
  §5 flagships FS-1/2/3 and the M1 wedge · §6 lessons from franken_mining and the sibling plans.
- **Part II Epistemic core** — §7 Claim, evidence classes, knowledge states, measurand families, absence classes, UU
  forms, NL rules · §8 units, money, time (legal clocks, MMWR weeks, contract life, as-of), bases · §9 spatial and
  entity support, identity keys (TenantDecedentKey/WorldDecedentKey, SiteId, OriginId, SpaceId) · §10 forecast
  registry, vintage tape, proper scores, monitors · §11 guards, refusals, exit codes, no-claim flags and lexicon ·
  §12 ledger, CAS, provenance, determinism classes, replay.
- **Part III Deathcare end to end** — §13 national atlas, catchments and the ignorance map · §14 demand: population,
  mortality, nowcast, disposition mix, share · §15 the case and the custody chain (first call, removal, identity,
  refrigeration and holding clocks, bilateral custody, discrepancies) · §16 operations: intake, dispatch, staffing,
  care centres and coolers, preparation, cremation (flame, AH, NOR) and trade, fleet; the reservation register ·
  §17 arrangement, merchandise and pricing under the FTC Funeral Rule; the consumer-speech kernel · §18 cemeteries:
  space register, inventory, development staging, interment/entombment, records reconciliation, sell-out and the
  post-sell-out estate · §19 preneed: contracts, cohorts, funding vehicle (trust vs insurance), cancellations,
  lapse, backlog · §20 trusts and perpetual care: statutory deposits, investment and spending, care adequacy,
  trust topology · §21 assets, equipment and fleet: usage clocks, maintenance, replacement, physics cards ·
  §22 workforce, licensing and labour models · §23 capital and the company tier: DecisionCards, M&A and the
  diligence game, development and growth capex, capital allocation · §24 law and regulation: LawPack, editions,
  coverage map, jurisdictions (US states, Canadian provinces) · §25 accounting, tax and the FA bridge.
- **Part IV The gym, agency and the agent surface** — §26 the gym (unit of work, kernel F-rules, worlds and
  misspecification families, HumanActModel personas, baselines, score and terminal marks, lanes, detectors, known
  answers, planted exploits, power and budgets, receipts) · §27 agency and assurance (worlds, action classes,
  reserved-act registry and HumanActs, interlocks and advisories, mandates, delegation chain, effect state machine,
  COI walls, confidentiality and quarantine, family-facing communication) · §28 the agent surface (verb registry,
  CLI, envelope, triage, robot-docs, refusals with fixes, MCP projection, degraded modes incl. EDRS outages,
  GATE-AGENT-01-DC).
- **Part V Substrate, suite, FrankenSim and data** — §29 postures, closures, pins, one `Cx` · §30 crate atlas and
  scope control · §31 FrankenSim and matdb expansion (UA-FSIM-*) · §32 the public-data lane (sources, licence lanes,
  vintages, mirrors, validation corpora) · §33 the franken_accounting bridge and upstream asks (UA-FA-*).
- **Part VI Verification, gates, kills and risks** — §34 verification doctrine · §35 gate register with arithmetic ·
  §36 decide records and kill criteria · §37 pre-mortem and risk register · §38 OPEN register.
- **Part VII Milestones, work packages and beads** — §39 milestones M0–M4 with exit criteria · §40 work packages ·
  §41 bead table.
- **Appendices** — A Brenner register · B idea-wizard outcomes · C MOR audited findings · D math compendium ·
  E public-data catalog · F licensing and confidentiality register · G glossary · H registry schemas ·
  I refusal catalog · J reserved-act registry (seed rows by jurisdiction).

## S9. Crate atlas (ADJ-13). Modules first; crates when a boundary is earned.

Control: milestone-locked crate + verb allowlists (`xtask check-allowlist`, GATE-SCOPE-01); main workspace
**≤ 12 crates through M1**; a 13th needs an ADR. A module is written with its future boundary (own CONTRACT
section, no back-edges) so the split at its unlock milestone is mechanical.

| Workspace | Crate (M0–M1) | Modules → later crate (unlock) | Owns |
|---|---|---|---|
| main | `xtask` | — | allowlists, lifts, registry generation, gate records, close-reason lint |
| main | `fdcare-core` | `ids`, `units`, `money`, `time`, `refusal`, `kernelctl`, `registry`, `acts`, `count`, `rights` (std-only; the only main crate the ingest closure links) | ids and keys, `Qty`, i128 money with currency, legal and calendar time, refusal types, KernelCtl, shared act and count types, composite rights labels (R3-S05) |
| main | `fdcare-claim` | `claim`, `measurand`, `absence`, `uu`, `guards`, `noclaim` | Claim, evidence classes, knowledge states, NL rules, guards, no-claim lexicon |
| main | `fdcare-ledger` | `cas`, `ledger`, `witness`, `replay`, `forecast`, `tape` | append-only registers' storage, CAS, register-before-resolve, vintage tape |
| main | `fdcare-runtime` | — | sole asupersync `=0.7.0` owner; regions, budgets, cancellation, explicit service handles |
| main | `fdcare-law` (M0) | `edition`, `kernel`, `conserve`, `guard`, `reserved`, `coverage` | L1 editions + KATs, L2 registry, L3 coverage map |
| main | `fdcare-world` | `registers`, `custody`, `space` (incl. `estate`), `contract`, `trust` (incl. `care`), `market`, `atlas` (reader), `demand` (→ `fdcare-demand` M2), `ops` (reservation register, A′), `service`, `settle`, `decide` (→ `fdcare-decide` M2), `cards` (→ `fdcare-cards` M2), `authz` (→ `fdcare-authz` M2), `effects` (→ `fdcare-effects` M2), `utter` | world state, event kernel, projections, discrepancy stock, decision cards, effect FSM, utterance kernel |
| main | `fdcare-gym` | `world_spec`, `policy`, `slate`, `score`, `mark`, `detect`, `ka`, `px`, `lane`, `receipt` | confirmation requests, baselines, S and marks, detectors, known answers, planted exploits |
| main | `fdcare-sealer` | bin; own OS user | sealed truth, seeds, scorer secrets, canaries, HumanActModel personas; FMT-SEALER-1 frame protocol |
| main | `fdcare-acct` | `compiler`, `policy_objects` (11), `simfold`, `subledger`, `backlog` | event → FA-format intent compiler; SimFold (observation + KAT parity only) |
| main | `fdcare-bridge` | `airlock`, `fa` (FA client), `focr`, `fw`, `frankensim` | pinned-binary airlocks, signed outbox, exit-code translation |
| main | `fdcare-cli` | `verbs` (generated), `envelope`, `robot_docs`, `triage` | binary `fdcare` |
| ingest | `fdcare-ingest` | `mirror`, `sources`, `lanes`, `snapshot`, `quarantine`, `assetbase_core`, `assetbase_odbl`, `edgar`, `routing` (M2) | separate closure (may link fsqlite `=0.5.1` read-only; asupersync 0.6.2 confined) |
| M2 unlock | `fdcare-authd` (bin, own OS user), `fdcare-authz`, `fdcare-effects`, `fdcare-demand`, `fdcare-decide`, `fdcare-cards` | | |
| satellite | `fdcare-mcp` (M2; fastmcp `=0.14.0`, asupersync 0.6.2) | | thin out-of-process projection of the verb registry |
| scenes/worker | `fsim-scenes/` data run by a pinned `frankensim` binary; optional `fdcare-fsim-worker` workspace by ADR (M2+) | | physics studies → reduced surfaces and cards |

## S10. Refusal blocks and exit codes

| Block | Meaning | Owner section |
|---|---|---|
| 100–109 | units, money, time, support mismatch | §8–§9 |
| 110–119 | law editions: missing, unverified, partial, stale, world-gated (B6 110–117) | §24 |
| 120–129 | custody and identity (B6 120–125) | §15 |
| 130–139 | space and inventory (B6 130–131) | §18 |
| 140–149 | trust, deposits, care (B6 140–144) | §19–§20 |
| 150–199 | operations, capacity, pricing kernel, preneed, assets, capital (allocate per section) | §16–§23 |
| 200–249 | evidence, provenance, PII (B6 210–213) | §7, §9.5, §10.7, §11, §12 |
| 250–299 | data lane: source, licence lane, suppression, T2/T3, rider (B5 201–209 renumbered here) | §32 |
| 300–349 | authority: forestry/B7 301–329 kept; B7 330–339; **340 ReservedActByAgent** (B6's 301 renumbered) | §27 |
| 400–489 | claim limits and utterance (B7 461–468) | §17, §27 |
| 490–499 | claim guards (B6 490–493) | §11 |
| 500–599 | integration: 501–509 FA (defined in §33.8; §25 cites), 510–549 substrate/airlocks/MCP | §25, §28.11, §29, §30.8, §31.10, §33 |
| 600–699 | gym (B3 6xx) | §26 |
| 700–799 | world, atlas, demand, spawn (B2); remains units and coordination (750–779) | §13–§16 |

Exit codes (franken_mining E022): 0 OK; 2 usage; 3 domain-law refusal; 4 degraded (partial result, reasons
listed); 5 foundation I/O; 6 conflict/stale; 7 safety/authorization (reserved act, missing token, mandate exceeded,
wall, consent, licence); 8 verification failure; 9 outcome unknown — never retry blindly (reconcile by occurrence id
with evidence). `Indeterminate` is a successful result (0 or 4), never 9. Never 1. FA's own exit table differs and
is translated at the bridge (§33). The exit code is carried by the declared
sub-family of a block (ADJ-14, ADR-GUARD-02), not by the hundreds digit.

## S11. Hard invariants every part respects (carried verbatim into the plan as §1.5)

- **INV-P1** Sealed truth, seeds, scorer secrets, canary answers and the HumanActModel live in `fdcare-sealer` under
  a separate OS user; GATE-SEAL-01 attacks it.
- **INV-P2** No number without units, support, as-of time and evidence class.
- **INV-P3** Sim/Replay/Shadow receipts never satisfy a Real release guard; Real is closed in this plan.
- **INV-P4** Forecasts are registered before their resolution data exist.
- **INV-P5** Kernels are pure functions of (inputs, KernelCtl); same inputs + build + determinism class → identical
  outputs.
- **INV-P6** Legal requirements are constraints, never priced; the system never asserts compliance, identity
  verification, authorization, release, funding adequacy, saleability or legal requirements (hard-false flags).
- **INV-P7** One asupersync package id in the main closure.
- **INV-P8** No agent action class, verb or type constructor exists for a reserved act (ADJ-2).
- **INV-P9** Every byte to a consumer comes from the template/price kernel (ADJ-10).
- **INV-P10** No decedent or family PII in shared fixtures, FA, logs or public artifacts; synthetic persons only.
- **INV-P11** Obligations past the horizon are marked by the harness, never by the policy (S's M_runoff/M_going).

## S12. Golden hard-false envelope flags (one list; ADJ-14)

`execution_authorized`, `regulatory_compliance_claim`, `identity_verification_claim`, `custody_attestation_claim`,
`disposition_authorization_claim`, `remains_release_claim`, `trust_funding_claim`, `care_fund_adequacy_claim`,
`consumer_disclosure_claim`, `legal_requirement_statement`, `inventory_saleability_claim`,
`financial_statement_claim`. Constant false in every envelope; linted.
