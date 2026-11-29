# R4: franken_accounting as FrankenDeathcare's book of record, and the deathcare domain pack

**Question.** FrankenDeathcare (FDC, `franken_deathcare`) is an evidence-native, asupersync-based simulation system, digital twin and agent gym for US/Canadian deathcare companies (funeral homes, cemeteries, crematories, preneed sales and trusts, perpetual-care trusts, fleets, equipment) at SCI scale. Following FrankenMining (FM) and FrankenForestry (FF), it will use franken_accounting (FA) as its book of record through a subprocess (`fa --json`, `fad`), never as a crate. This report establishes (1) what FA is at HEAD, (2) what deathcare accounting requires (from primary sources), (3) the deathcare domain pack over FA, (4) a chart and dimension sketch, and (5) known-answer accounting tests.

**Sources read.**
- FA at HEAD `a9b50b3e` (2026-11-28; 4 commits past FF's `86f817fa`): `README.md`, the FA plan (cited "FA plan :line"), `registries/`, `franken-stack.lock`, and source in `fa-journal`, `fa-cli`, `fa`, `fa-model`, `fa-canon`, `fa-statements`, `fa-escrow`, `fad`.
- FM plan §21 (4260–4799) and §27.2 (6247–6257); FF R4 (FA at `86f817fa`). Every FA claim reused from them was re-checked at `a9b50b3e`.
- Primary deathcare sources (SEC EDGAR, state statutes, Ontario e-Laws, Cornell LII, IRS, SSA POMS), accessed 2026-11-28; URLs in §3.
- FDC `deep-research-results-chatgpt.md` (lines 122–175), for terminology only.

Nothing outside this file was modified.

**Labels.** **FACT** = read in source/registry at `@a9b50b3e` (cited `path:line`) or in a primary document (URL, accessed 2026-11-28). **INFERENCE** = derived from facts. **HYPOTHESIS** = plausible, untested. **DESIGN** = proposal for FDC. **OPEN** = unresolved. **UNVERIFIED** = a number a research pass could not confirm against the primary text.

---

## 0. Executive summary

1. **Fit (FACT).** FA `a9b50b3e` (README self-status RED at `46e48c36`) gives an exact, immutable, bitemporal, evidence-native journal with a per-(unit, legal_entity) balance law, certified replayable reads and `.fab` bundles. It has no domain-pack mechanism, no ASC 606/IFRS 15 engine (the five-step analysis is outside FA by design, FA plan :45), no fair-value law, and no VIE consolidation (a `variable_interest_primary_beneficiary` CONTROLS basis is registered, but consolidation reads only OWNS).
2. **Key design move (DESIGN).** Each consolidated preneed or perpetual-care trust is its own `legal_entity` in the operating book. The per-entity balance law then forces "trust assets = Deferred receipts held in trust / Care trusts' corpus". SCI's deposit reclassification becomes one two-entity entry, and no NCI or elimination is needed (beneficiary interests are liabilities, per SCI's SEC letters).
3. **Off-balance and counts (FACT).** Insurance-funded preneed (SCI $8.73B backlog) fits `OffBalance`/`Memo` accounts, which balance among themselves outside footing. Service, contract and space counts fit `Statistical` `EACH` accounts.
4. **New blockers (FACT).** (a) At most 256 legal entities, declared only at genesis (`fa-journal/src/genesis.rs:111`, `entity.rs:4`). (b) CLI external-subledger rows accept only `entity`/`party` (`fa-cli/src/external_subledger.rs:104-114`), though the kernel carries any dimension; this answers FF's OPEN in the negative. (c) Lot relief requires balanced units (`disposal.rs:501-508`), so cemetery spaces cannot use SpecificId in `EACH`.
5. **Pack (DESIGN).** 21 parts (§4) in placeholder crates `fdc-preneed`, `fdc-trust`, `fdc-acctpack`, `fdc-metrics`, `fdc-fa-bridge`. The pack computes every amount and trigger; FA records reviewed monthly summaries with trustee statements as third-party evidence.
6. **SCI FY2025 (FACT, 10-K filed 2026-02-12).** Trusts are VIEs. Deferred revenue, net $1,779,266K; Deferred receipts held in trust $5,784,398K; Care trusts' corpus $2,381,507K; backlog $17.01B (trust $8.28B + insurance $8.73B); GA revenue $292.1M; selling costs deferred to fulfillment.
7. **Comparators (FACT).** Carriage: trading plus a CFE mirror election, commissions straight-line over 10/8 years, 90/10 GA deferral. Park Lawn: IFRS 10 consolidation, FVTPL mirror liabilities, private since 2024-08-09.
8. **Statutes (FACT).** FL 70%/100%/max(30% retail, 110% wholesale) **per item** ($6,520 on $10,000). TX 10% retained from ≤½ of each payment; care max(15%, $1.75/sq ft). CA 100% trust; endowment max(10%, $250), cap $10,000. NY 100%; care 10% + 15% + $35. ON retain min(10%, $350); grave care max(40%, $290). §685 has had no contribution cap since 2008.
9. **Deliverables.** 20 upstream asks (5 P0), 22 known-answer tests (SCI public-lane identities foot exactly), 14 acceptance additions and 7 guards.

---

## 1. FA as it exists at `a9b50b3e`

### 1.1 Status, pins, size

| Item | Value | Label / cite |
|---|---|---|
| HEAD | `a9b50b3e8103` 2026-11-28; 3,405 commits; last 4 commits are security hardening (Book read ratchets, CLI pre-file-read leaks) | FACT `git log` |
| Self-verified status | "Verified at 46e48c36102d (2026-11-23): RED"; "implementation in progress" | FACT `README.md:16,26` |
| Toolchain | `nightly-2026-08-31` | FACT `rust-toolchain.toml` |
| asupersync | rev `78b64636…`, version **0.5.0**, `default-features = false`, pinned transitively via frankengraphdb | FACT `franken-stack.lock:14-24` |
| FrankenGraphDB | rev `1f854205…` (substrate: Chronicle commit stream, certified reads) | FACT `franken-stack.lock:26-35` |
| Other pins | franken_networkx `9d710b1c`, fastmcp-rust `=0.12.0` (fa-mcp only), frankensympy `9fd3a317` (exact rationals) | FACT `franken-stack.lock` |
| Workspace | 31 crates under `crates/` + `tools/{registry-check,xtask,case-fetch,dashboard,public-data}` | FACT `ls crates` |
| Vision rows | V09 Scheduled effects PARTIAL (`Recognize` remains); V13 Dimensions/subledgers PARTIAL (external detail acceptance remains); V18 Privacy PARTIAL (ErasureCut unavailable); V19 Authority/SoD PARTIAL (keyless `--as` bypass, `Approval.effects_digest` missing); V21 Canon PARTIAL; V27 Multi-book/consolidation PARTIAL (single-book only); V34 Performance **UNPROVEN** (0/20 SLOs); V38 Real-book operability **UNPROVEN** | FACT FA plan :1573, :1577, :1582, :1583, :1585, :1591, :1598, :1602 |

**INFERENCE.** As with FM and FF, FDC must pin an FA revision, run its own acceptance suite (§8), and keep a signed-intent outbox fallback. It must never fork FA and never build a GL (FM KILL-1, FM plan §21.3.7).

### 1.2 Architecture and doctrine

**Subsystems (FACT, unchanged since FF R4 §2.1).** Folio (sole-writer posting kernel), Abacus (exact `i128` money, laws), Almanac (periods, bitemporal selectors), Palimpsest (lineage, restatement), Docket (evidence, attestations), Canon (rules), Lantern (71 procedures, `registries/procedures.toml`), Concordat (statements, consolidation), Notary (MMR, `.fab`, `fa-verify`), Steward/Teller (authority, CLI, `fad`, MCP).

Deathcare leans hardest on Docket (trustee statements are strong third-party evidence), Almanac (late trustee statements; "as originally reported" state filings) and Lantern (lapping, tracing and Ponzi motifs are the classic preneed-trust frauds).

**Judgment boundary (FACT, FA plan :45).** "Questions that require professional judgment — materiality, which GAAP treatment applies, the five-step revenue-recognition analysis, whether a reserve is adequate, … the tax position of a transaction — are the province of agent skills and human professionals that *act on* this system."
- FA "never silently applies a judgment".
- **Anti-goals (FA plan :49):** not an ERP, not a tax engine, not a GAAP interpreter.
- **INFERENCE:** the ASC 606 engine, statutory trust formulas, cancellation law and trust fair-value marks are pack code by FA's design, not missing FA features.

### 1.3 Robot CLI, envelope, exit codes, `fad`, MCP

**Verbs.** There are 89 top-level verbs (FACT, `registries/verbs.toml`). The ones FDC uses (verbs.toml line in parentheses):

| Verbs | Function at HEAD (FACT) | FDC use |
|---|---|---|
| `book` (:86), `chart` (:98), `entity` (:876), `dimension` (:888) | Genesis with `--entity <code>[:<name>][:<unit>]`; chart install and roles; `entity` lifts "a code declared at book creation"; dimension values with `require`, `close`, `constrain` | Genesis must declare every entity |
| `post`, `batch`, `commit` | N-leg entries; ≤ 8,190-entry atomic batches (`limits.toml:100`); `--dry-run --plan-out`, then `commit --plan` | OpCo-side monthly summaries |
| `subledger` (:839) | Native AR/AP with party; external `detail`, `feed`, `verify-feed`, `reconcile-feed` | Trust feeds; insurer receivables |
| `accrue` (:330), `defer` (:342) | Adjusting entries from a Canon rule or two legs, with an optional scheduled reversal | Period-end accruals only |
| `schedule` (:7480), `depreciate` (:7778), `amortize` (:7790), `dispose` (:7683) | Immutable straight-line asset schedules; lot relief under FIFO/LIFO/SpecificId/WeightedAverage | Small fleets; merchandise |
| `allocate` (:463), `settle` (:475) | Law-bound allocation with reviews; open-item settlement | Section cost and PPA; insurer claims |
| `consolidate` (:647), `recon` (:7996), `fx` (:912) | Read-only single-book consolidation; adjustment layers and book-to-book bridge; certified translation | Tax/IFRS layers; CAD |
| `party` (:851), `instrument` (:863), `event` (:512), `rule` | REA vertices and edges; 8 event kinds; Canon lifecycle | Insurers, trustees; VIE CONTROLS edge |
| `statement` (:549), `cash-policy` (:7912) | Company layouts and cash-flow policies, each with dual approval | Corpus presentation; trust cash flows |
| `procedure`, `trace`, `sample`, `engagement`, `bundle`, `production`, `proof`, `replay`, `scenario`, `case`, `close`, `robot-docs` (:1058) | Forensics, audit, proofs, scenarios, CloseRun, agent docs | Controls; regulator bundles; loss-contract stress |

- **Envelope** (FACT, `registries/robot_schema/1.jsonl`): `--json` emits one JSON object per line, `{v, event, book, coordinate, data, certificate, authority, warnings, next_actions}`.
  - Keys are sorted. Amounts are exact strings with units, sequences are integers, dates are `YYYY-MM-DD`.
  - Every nonzero exit emits one error event with `class`, `exit` and `refusal_id`.
  - Daemon wire frames are flat protocol objects without this envelope.
- **Exit codes** (FACT, `registries/exit_codes.toml`): 0 success, 2 usage, 3 refusal (accounting law), 4 environment, 5 foundation, 6 conflict (idempotency, plan invalidated), 7 safety (period law, SoD, capability), 8 verification. Exit 1 is never used.
- **`fad`** (FACT, `crates/fad/src/main.rs:1-12`):
  - `fad serve --book <dir>` takes the book's writer lease and listens on `<dir>/fad.sock`. A second daemon on the same book is refused with `FA-REF-018`, exit 6.
  - Names, limits and flags come from the `[daemon]` table in `verbs.toml`.
- **Identity.** An idempotency key is at most 64 bytes (FACT, `registries/limits.toml:34`). FA's entry identity is `vid = H(book ‖ principal_scope ‖ key)` (FF R4 §2.2, unchanged).

### 1.4 Book and ledger model

| Element | At HEAD (FACT) | Deathcare consequence |
|---|---|---|
| Book basis | Plan: `gaap ∈ {USGAAP, IFRS, Tax, Statutory, Management, Custom}`, `mode ∈ {Full, AdjustmentLayer}` (FA plan :251); CLI `--gaap` is still "target fa-9ae" (`README.md:2452`) | Basis is a naming convention in FDC's `books.toml` until fa-9ae |
| Functional currency | One `base_unit` per book; entities may declare a functional unit | USD and CAD books |
| Legal entities | Declared **at genesis** (`fa-journal/src/entity.rs:4`); ≤ **256** (`genesis.rs:111,289-292`); code ≤ 32 bytes (`genesis.rs:110`); with >1 entity, `legal_entity` is mandatory on every leg and **balance holds per (unit, legal_entity)**; "no leg is ever invented across entities" (`entity.rs:1-14`) | Trusts-as-entities works structurally; entity count and acquisitions are blockers (UA-FA-02) |
| Account types | Asset, Liability, Equity, Revenue, Expense, **Memo, Statistical, OffBalance** (`registries/account_types.toml`). Memo/OffBalance legs balance among themselves; Statistical admits single-sided EACH/HOUR legs; all three appear in TB rows but are excluded from totals and statement footing (`account_types.toml:17-24`) | Insurance-funded backlog, surety-bonded backlog, service counts |
| Units | 13 rows: USD, EUR, GBP, JPY, CHF, **CAD**, AUD, KWD, BTC, ETH, SHARE (balanced), HOUR, **EACH** (both single-sided) (`registries/units.toml:13-124`) | Counts only as Statistical; no balanced "space" unit |
| Dimension kinds | 8 fixed: `cost_center, department, project, product, region, fund, grant, segment` (`fa-model/src/ids.rs:439-485`), plus `legal_entity` (id 1) and `party` (id 12); ≤ 64 per leg (`limits.toml:73`) | §5 map; no `cohort`/`jurisdiction`/`disposition` kinds |
| `fund` semantics | Year-end close preserves the `fund` dimension (`fa-journal/src/closing.rs:44,524,798`) | Correct home for **nonprofit** cemetery funds (NY permanent/current maintenance); wrong for for-profit trusts |
| Account roles | 17 roles incl. `receivable, payable, fixed_asset, inventory, cash, investment_in_subsidiary, noncontrolling_interest` (`registries/account_roles.toml`) | No deferred-revenue/trust roles (Lantern selects populations by role) |
| REA | Event kinds: Sale, Purchase, Receipt, Payment, Shipment, Return, Accrual, Depreciation (`fa-model/src/rea.rs:707-716`). Instrument kinds: BankAccount, CreditFacility, Card, Security, Loan, **Lease**, Contract, CustodyWallet, Deposit (`rea.rs:99-109`) | No Death/Interment/Delivery events (UA-FA-19) |
| Entry limits | ≤ 4,096 legs (`limits.toml:25`); ≤ 8 MiB (`:19`); ≤ 1,024 evidence refs (`:64`) | One state-month summary per family fits |

### 1.5 External-subledger detail format (`fa:external-subledger-detail:v1`)

- **Kernel** (FACT, `crates/fa-journal/src/external_subledger.rs`):
  - Format domain `fa:external-subledger-detail:v1` (:41); MIME `application/vnd.franken.subledger-detail.v1` (:37).
  - Limits: 128 detail rows, 32 summary legs, 8,192 bytes (:38-40).
  - Row struct `{source_digest[32], account, side, amount, dimensions: Vec<(u32,VId)>}` (:46-52).
  - "Source identifiers are opaque digests, not personal data" (:9-10).
- **CLI** (FACT, `crates/fa-cli/src/external_subledger.rs:104-114,124-135`):
  - Detail rows accept exactly `source_digest, account, side, amount, entity, party`. Any other field is refused as "unsupported field" with a usage error, exit 2 (:60-71).
  - **So location, segment, product, region and so on cannot ride an external feed today.**
  - This resolves FF R4's open question ("Does the CLI's external-detail JSON accept dimension kinds beyond `entity` and `party`?") in the negative.
- **Workflow** (FACT, FF R4 §4.1, unchanged): `subledger detail`, then `document add --kind Workpaper`, then independent `attest review`, then `subledger feed`, then `verify-feed`/`reconcile-feed`. Each `feed/batch_key` is consumed once.
- **Invariant status.** FA-INV-12's `core` and `external-feed` clauses are `live` (`registries/invariants.toml:195-198`, clauses ~:1040-1050).
- **Gap.** Native `subledger verify` "does not … validate external summary-feed detail digests" (`fa-03s`, `README.md:561-562`).
- **Deathcare consequence (INFERENCE).** Trust-side flows (deposits, earnings, withdrawals, fees) are naturally keyed by **trust entity**, so they fit the external-feed form today. OpCo-side flows need location, product and segment dimensions. Until UA-FA-01 lands they post as ordinary `PostEntry`/`PostBatch` with dimensions, Workpaper evidence and human review.

### 1.6 `.fab` bundles and `fa-verify`

- **Schema** (FACT, `registries/bundle_schema/fab.toml`):
  - Domain `fa:bundle:v1`; producer `fa-notary`; verifier `fa-verify`.
  - `max_inline_document_bytes` 16 MiB; `max_bundle_balances` 4,096.
  - Scope tags `Prefix | Account | Entries`.
  - Completeness tags `SeqRangeComplete | ScopeIndexComplete | FilterAttested`.
  - Signed production receipts.
- **Proof scope** (FA plan §13.1, :859): inclusion, consistency, recomputation and replay. Bundles do not prove that entries reflect reality.
- **FDC use (DESIGN).**
  - A state regulator or trust auditor receives a bundle scoped to one trust entity's accounts for a fiscal year, with the trustee statements embedded as documents.
  - An acquirer's due-diligence team receives a backlog/deferred-revenue bundle.
  - `fa-verify` runs air-gapped.

### 1.7 Revenue-recognition support

| Capability | At HEAD | Label |
|---|---|---|
| ASC 606 / IFRS 15 contract, performance-obligation, SSP or contract-liability objects | **None.** Only test fixtures mention ASC 606 (`fa/tests/restatement_case.rs:2449,2768`); deferred revenue is just a Liability account (`fa-demo/src/lib.rs:425`) | FACT |
| `Defer`/`Accrue` | Adjusting entries from a Canon rule or two legs, with an optional **scheduled reversal date** (`README.md:361-411`) | FACT |
| `Recognize` multi-period schedules | Open (V09/V21; FA plan :1573, :1585) | FACT |
| Canon arithmetic | `Literal, Resource, Input, Slot, Add, Sub, Scale(num/den constant, law)`; **no max/min, comparison, variable×variable, division or tables** (`fa-canon/src/ir.rs:58-82`); produces `Original | Adjusting` (`ir.rs:179-187`) | FACT |
| Book-to-book reason codes | Closed enum incl. `M1TemporaryUnearnedRevenue` (`fa-statements/src/concordat.rs:43-64`) | FACT |

**INFERENCE for deathcare.**
- Preneed recognition is **event-triggered** (at death, delivery, or construction completion), not time-based. `Recognize` schedules and `Defer`'s fixed reversal date are the wrong primitives. The pack's recognition engine emits Original entries when performance obligations are satisfied.
- Canon's constant `Scale` can express the 70% and 100% FL legs and the 10% FL care-fund leg. It cannot express `max(30% × retail, 110% × wholesale)`, TX `max($1.75×ft², 15%)` or CA `min(max(10%, $250), $10,000)`. That motivates UA-FA-06.

### 1.8 Investments, fair value, lots

| Capability | At HEAD (FACT) | Consequence |
|---|---|---|
| Fair-value remeasurement law | None. `Revaluation` is FX-only ("Cumulative, source-bound period-end FX revaluation", `fa-journal/src/revaluation.rs:1`) | Trust investment marks post as ordinary entries from trustee statements |
| ASC 320/321 classification | None. AFS/HTM appear only as FFIEC Call Report line labels (`fa-statements/src/regulatory.rs:236-237`) | Classification metadata is a pack attribute |
| Securities lots | `fa dispose` handles "inventory and securities lot disposal" with SHARE-like balanced units (`fa-journal/src/disposal.rs:1-12`); lot laws FIFO, LIFO (refused for IFRS, citing IAS 2.25), SpecificId, WeightedAverage (`registries/lot_laws.toml`) | Trustee holds lot detail; FA gets summaries |
| Lot quantity unit rule | "lot quantities must be registered balanced noncurrency units"; single-sided units are refused (`disposal.rs:501-508,560-568`) | Cemetery spaces cannot be lot-relieved in `EACH` (UA-FA-08) |
| Asset schedules | Finite straight-line from one acquisition debit, cumulative targets, immutable (`fa-journal/src/asset_cost.rs:1-9`) | Fleet and retorts only for small operators; no amendment or impairment |
| Allocation laws | LargestRemainder, ProRataResidualToNamed, Waterfall, Tiered, EqualSplitResidualFirst, ByUnitsThenValue (`registries/allocation_laws.toml`) | Relative-sales-value cost allocation; PPA |
| Balance limits / holds | `fa-escrow`: two-phase holds, lifetime/period balance limits, `Breach{Lower,Upper,Ceiling}` (`crates/fa-escrow/src/lib.rs:1-8`) | Non-negative trust cash floors; not "principal never decreases" (UA-FA-14) |
| Tracing laws | LIBR, FIFO (Clayton's), LIFO, pro-rata (Cunningham v. Brown), restitution order (`registries/tracing_laws.toml`) | Commingled-trust misappropriation forensics |

### 1.9 Multi-entity, consolidation, VIEs

- **Consolidation** (FACT, `crates/fa/src/consolidation.rs:1-20`): `fa consolidate` covers **one** multi-entity book with a shared functional unit and posts nothing.
  - It reads "the journaled `OWNS` edges", and it reads accounts by role.
  - Single-parent forests with partly owned intermediates work.
  - Refused or not modeled:
    - multi-parent ownership (:366);
    - cross-book consolidation, translation/CTA and posted eliminations ("stay with fa-76hy", :17-20, :275);
    - unrealized profit in inventory (:206);
    - goodwill and pre-acquisition retained earnings (:209).
- **VIE.** The relationship-basis registry includes `variable_interest_primary_beneficiary` with `edge_kind = "CONTROLS"` and `standard_ref = "ASC 810-10-25 (VIE)"` (FACT, `registries/relationship_bases.toml:29-34`; `fa-model/src/rea.rs:277-284`).
  - Consolidation pattern-matches only `RelationshipKind::Owns { pct }` (FACT, `consolidation.rs:331`), so CONTROLS/VIE edges are documentation only.
  - No "beneficiary interest as liability" presentation exists.
- **FX** (FACT, `crates/fa/src/fx_translation.rs:1-17`): current-rate translation and temporal remeasurement runs are certified and replayed. CTA recycling and remeasurement entries are "review calculations only — they publish nothing".
- **INFERENCE.** Deathcare VIE trust consolidation *does not need* FA's consolidation engine if trusts are entities in the operating book (§4.2). The whole-book trial balance is already SCI's consolidated presentation, because there is no NCI and no intercompany for the core flows. Canadian subsidiaries still need cross-book consolidation (UA-FA-10).

### 1.10 Statutory and regulatory reporting packs

- **FFIEC and FR Y-9C** (FACT, `crates/fa-statements/src/regulatory.rs:1-9`): FFIEC 031/041 Call Report Schedules RC/RI and FR Y-9C HC/HI are compiled with recorded instruction versions and "the versioned FFIEC validity and quality edits registry" (`registries/regulatory_edits/FFIEC041@2026Q1.toml`, `FRY9C@2026Q1.toml`). There is also a `us-bank-call-report` chart template (`templates/charts/`).
- **Company statement layouts** (FACT, `README.md:229-260`): editable TOML, linted for missing or doubly mapped accounts, activated by two independent Human approvers, certified and replayable.
- **INFERENCE.** FA's only regulatory-form precedent is banking, and it is compiled into FA. State preneed and endowment-care filings become pack-built `Custom` StatementDefinitions plus pack form renderers that cite FA certificates. A registry-driven non-bank form and edit-check mechanism is UA-FA-13 (P2).

### 1.11 Domain-pack mechanism

FA has **no plugin or domain-pack concept** (FACT: zero code hits for "domain pack"; FM plan §21.2 says the same; unchanged at HEAD). The pack is client-owned and has six pieces:
1. a chart spec and dimension map, applied by schema-control intents;
2. Canon account-determination rules and `StatementDefinition`s;
3. engines that compute every amount;
4. a bridge that turns engine output into reviewed, evidenced FA entries;
5. control procedures over certified reads;
6. upstream registry asks, each with an interim posture.

This is FM's apparatus, which FF copied. FDC inherits a design, not code: `fmine-fa-bridge` does not exist yet (FF R4 §3.2).

### 1.12 Acceptance tests (FA-ACC-*)

The FA-ACC-01…13 suite is FM's, not FA's (FM plan :4386-4398; admission gate INT-FA-001, :4743). It covers:
- the envelope and exit dictionary;
- idempotency and key conflict;
- the 128/129-row external-detail boundary;
- self-sourced Agent entries on trunk;
- `FA-REF-010` closed-period refusal;
- replay and bundle tamper;
- FA-ACC-09 scale (p99 ≤ 2 s per post at 10⁵ entries, a TARGET);
- `FA-REF-018` second-`fad` refusal;
- a kill between dry-run and commit;
- `PostBatch` with external members.

FDC adopts all 13 at its pin and adds FA-ACC-DC-01…14 (§8).

### 1.13 Implemented vs planned, for deathcare needs

| Need | Implemented at HEAD (FACT) | Planned / open (FACT) | Verdict |
|---|---|---|---|
| Per-trust self-balancing | Per-(unit, entity) balance law | — | **G** (general mechanism) |
| Trust and subsidiary entity count / lifecycle | ≤256, genesis-only | Not in plan rows found | **U** P0 (UA-FA-02) |
| Monthly trust feeds by entity | External feed, entity/party only | V13 external acceptance; fa-03s | **G** now for trust side |
| Location/product dims on feeds | Kernel yes, CLI no | — | **U** P0 (UA-FA-01) |
| Off-balance backlog | OffBalance/Memo | — | **G** |
| Counts (services, contracts, spaces) | Statistical EACH | — | **G** |
| ASC 606 engine | No (outside FA by design) | — | **D** (pack) |
| Event-triggered recognition | Ordinary Original entries | `Recognize` open | **D** |
| Statutory deposit formulas | Canon constant scale only | fa-c34 intent families | **D**, with UA-FA-06 for proof |
| Trust FV marks | Ordinary entries | No FV law planned | **D**, with UA-FA-07 |
| Space cost relief | Money-only legs; `allocate` | V37 lots/assets | **D**, with UA-FA-08 |
| VIE presentation | CONTROLS edge documentation only | fa-76hy | **D** now; UA-FA-09 |
| CAD consolidation | Certified translation reads only | fa-76hy, fa-q3cx | **U** (UA-FA-10) |
| Tax layer | AdjustmentLayer anchor/post/bridge; closed reason enum | V27 | **G** with UA-FA-11 |
| State filings | Custom statements; FFIEC precedent | — | **D**, with UA-FA-13 |
| SoD on trust withdrawals | Issued Human tokens; keyless `--as` bypass remains | V19 | **U** P0 (UA-FA-05) |
| Scale | Unproven | V34/V38 | **U** P0 (UA-FA-04) |

---

## 2. Doctrine for FDC over FA (DESIGN, inherited from FM §21.1 and FF §9)

1. **FA is the only book of record.** FDC never computes or displays an authoritative balance; it cites FA certificates (G-DC-1). At an operator that already runs an ERP, the ERP stays the statutory ledger and FA is a reconciling analytical book.
2. **FDC owns contracts, trusts, statutes and estimates; FA owns the mechanical record.** Every FDC computation that moves money enters FA as a `Workpaper` on the entry it supports. That covers statutory deposits, trust earnings allocation, cancellation refunds, cost relief, cancellation reserves, GA chargeback reserves and loss-contract tests.
3. **No second posting universe.** Contract, case, space and trustee-lot detail stays in FDC and enters FA only as reviewed monthly summaries.
4. **No personal data in FA (deathcare-specific).**
   - Decedents, purchasers, next of kin and beneficiaries are never FA parties.
   - Death certificates and contracts with PII are never FA documents.
   - FA parties are institutions: insurers, trustees, investment advisers, regulators, vendors and acquirees.
   - Contract IDs are pseudonymous, and `source_digest`s are opaque (FA `external_subledger.rs:9-10`).
   - Reason: FA is immutable, and its erasure cut is unavailable (V18, FA plan :1582).
5. **Judgment stays with humans.** Every policy choice is a named, versioned FDC policy object with an approver (§3.4 lists the variants observed between SCI, Carriage and Park Lawn).
6. **Agents prepare; humans authorize.** Service principals use `Production`/`Preparer` profiles with caveats, never `Agent` on trunk.

---

## 3. Deathcare accounting requirements (verified)

### 3.1 SCI FY2025 10-K (filed 2026-02-12) and Q4 2025 release

Sources:
- [SCI-10K] `https://www.sec.gov/Archives/edgar/data/89089/000162828026007695/sci-20251231.htm`
- [SCI-ER] `https://www.sec.gov/Archives/edgar/data/89089/000162828026007289/exhibit991sciq425earningsr.htm`
- SEC correspondence [C-2018a] `…/000008908918000031/filename1.htm`, [C-2018b] `…/000008908918000039/…`, [C-2020] `…/000008908920000070/…` (attaches the 2004 FIN 46R and 2008 FAS 160 letters), [C-2021] `…/000008908921000004/…`, all under `https://www.sec.gov/Archives/edgar/data/89089/`.

All accessed 2026-11-28; $K as filed.

**Policy facts (FACT).**

| Topic | SCI policy | Cite | Pack implication |
|---|---|---|---|
| Footprint | 1,485 funeral locations and 500 cemeteries (312 combination), in 44 states, 8 provinces, DC and Puerto Rico | 10-K Item 1 | Entity/region scale |
| Segments | Funeral and Cemetery; the CODM uses segment gross profit | Note 13 | `segment` dimension |
| VIE trusts | "merchandise and service trusts and cemetery perpetual care trusts in which we have a variable interest and are the primary beneficiary … The customers are the legal beneficiaries … their interests in these trusts represent a liability to us" | Note 2 | Trusts as entities; liability, not NCI |
| History | 2004: VIEs, with beneficiaries' interests a liability. 2008 (FAS 160/150): merchandise and service trust balances "unconditionally redeemable upon … death or refund"; care trusts relabelled "Care Trusts' corpus" outside equity | [C-2020] | Presentation policy |
| DR vs DRHIT | Deferred revenue, net is future revenue "not held in trust accounts"; amounts and net earnings held in trust are Deferred receipts held in trust | Note 3 | Two liability families split by entity |
| Deposit flow | On deposit, "reclassify the corresponding amount from Deferred revenue, net into Deferred receipts held in trust"; withdrawn on fulfillment | Note 2 | Journal pattern J2 (§4.3) |
| Netting | Gross deferred revenue $2,790,149K less amounts due on cancelable contracts $(1,010,883)K = $1,779,266K | Notes 2 and 3 | Record collections only |
| Recognition | Control transfers on delivery or performance; preneed deferred "generally at the time of need"; every merchandise item, service and interment right is a separate performance obligation; relative selling price allocation | Note 2; [C-2018a] | Part 8 engine |
| Interment rights | Recognized when "fully constructed and available for interment" and the receivable is collectible; pre-construction stays in DR | Note 2; Glossary | Part 6 trigger |
| Item rules | Markers recognized "upon delivery to the third-party storage facility or installation"; preneed urns deferred to time of need since 2024 ($11.6M effect); travel protection recognized net as agent at sale | Note 2; MD&A | Delivery and agency rules per item class |
| Trust earnings | Included in the transaction price as the only variable consideration; deferred until delivery; RIA fees recognized as earned | Note 2; [C-2018a] | Earnings follow the contract |
| Financing component | **Not found** in the FY2025/FY2024 10-K full text; only "Unearned finance charges" $(28,690)K against preneed receivables | Agent search | Policy object: SFC not applied (as disclosed) |
| Cancellations | Refund set by state or provincial law; SCI receives the trusted principal plus undistributed earnings, recognizes retained funds as revenue, and "may be obligated to fund any shortfall" | Note 2 | Part 12 state engine |
| Loss contracts | Charge if trust FV plus amounts due is below cost to deliver; "no such charge was required" at 2025-12-31 | Risk factors | Scenario test |
| Trust securities | Fixed income held "as trading securities" (moved from AFS in 2021, ASC 320-10-35-12); gains in Other income, net, "offset by a corresponding reclassification … to Deferred receipts held in trust and Care trusts' corpus" | Note 3; [C-2021] | Journal pattern J3 (gross-up and offset) |
| Fair value | Levels 1 and 2, plus NAV; unfunded private-equity commitments $435.7M | Note 3 | FV hierarchy schedule |
| Perpetual care | Required portion of proceeds "is not recognized as revenue"; earnings recognized in cemetery revenue when "legally distributable … generally when we have incurred maintenance expenses"; total return allowed in some states; $111.1M (2025), $96.4M (2024) | Note 2; Note 3; [C-2020] | Part 5 |
| GA revenue | Recognized when the insurance purchase completes; insurance-funded selling costs expensed; first-year chargeback estimate | Note 2 | Part 10 |
| Insurance off balance sheet | Not reflected in the balance sheet; executory, "not assets or liabilities" under CON 6 | Note 2; [C-2018b] | OffBalance memo |
| Selling costs | Incremental direct selling costs "deferred until fulfillment" ($230.9M recognized in 2025); others expensed | Note 2 | Part 11 (policy A) |
| Cemetery property | At cost; "Inventory costs and cemetery property are relieved using specific identification upon fulfillment"; merchandise at lower of average cost or NRV; includes CIP | Note 2; Glossary | Part 6 |
| Receivables | Credit-loss reserve; cemetery receivables collateralized by the property; no interest accrual when delinquent; trade receivables fully reserved at 180 days | Notes 2 and 3 | Part 13 |
| Unclaimed property | Florida agreement: SCI keeps trust earnings and escheats principal | Note 9 | Part 12 dormancy |

**Balances (FACT, $K).**

| Line | 2025-12-31 | 2024-12-31 |
|---|---|---|
| Trust investments at fair value | 7,965,010 | 7,084,723 |
| Insurance-backed fixed income and other | 232,560 | 237,868 |
| Less cemetery perpetual-care trust investments | (2,398,613) | (2,154,032) |
| Preneed trust investments | 5,798,957 | 5,168,559 |
| Preneed receivables, net | 1,561,836 | 1,570,773 |
| Cemetery property (undeveloped land 1,420,619; developed 781,348 in 2025) | 2,201,967 | 2,129,404 |
| Deferred incremental direct selling costs | 448,011 | 430,262 |
| Deferred revenue, net | 1,779,266 | 1,755,170 |
| Deferred receipts held in trust | 5,784,398 | 5,162,525 |
| Care trusts' corpus | 2,381,507 | 2,145,112 |
| Payable to perpetual care trust (other liabilities) | 207,459 | 171,977 |
| Customer refund obligation reserve | 34,252 | 35,354 |

Other balance facts:
- Trust investments at fair value had a cost of 6,672,828, with unrealized gains of 1,488,133 and unrealized losses of (195,951).
- Surety bonds totalled $493.8M: preneed funeral 209.2, cemetery merchandise and services 134.9, pre-construction 64.5 (irrevocable).

**Contract-liability roll-forward FY2025 (FACT, $K)**, for Deferred revenue, net plus Deferred receipts held in trust. Opening 6,917,695, then net preneed sales, acquisitions and net investment gains, less recognized revenue (backlog and current-period), amounts-due and reserve changes, and FX/other. **Closing 7,563,664**, which equals 1,779,266 + 5,784,398. The terms are itemized in KAT-DC-19.

**Backlog (FACT, $B, fair value / cost).**

| Component | Fair value | Cost |
|---|---|---|
| Deferred revenue, net | 1.78 | 1.78 |
| Amounts due on cancelable contracts | 1.01 | 1.01 |
| Deferred receipts held in trust | 5.78 | 4.83 |
| Cancellation allowance | (0.29) | (0.24) |
| **Trust-funded backlog** | **8.28** | 7.38 |
| Insurance and other funded (off balance sheet) | **8.73** | 8.73 |
| **Total** | **17.01** | 16.11 |

Split of the total: cemetery 5.04, funeral 11.97. Assets associated with backlog: 16.81.

**Revenue and production (FACT).**
- Revenue: funeral $2,405,530K and cemetery $1,903,704K, total $4,309,234K. Components are in KAT-DC-19.
- Comparable average revenue per service: $5,823 (excludes GA, non-funeral-home preneed and other revenue). Cremation rate: 64.4%.
- Production: cemetery preneed $1,421.0M; preneed funeral trust-funded $339.7M; insurance-funded $816.9M (160,342 contracts).
- Capex: cemetery development $167.9M; maintenance $328.2M.
- Adjusted EPS: $3.85. SCI labels no metric "free cash flow".

### 3.2 Carriage Services FY2025 10-K (filed 2026-02-26; still public, ticker CSV)

Source: `https://www.sec.gov/Archives/edgar/data/1016281/000101628126000021/csv-20251231.htm`; release `…/000101628126000016/pressrelease-q42025.htm` (accessed 2026-11-28).

| Topic | Carriage (FACT) | Differs from SCI? |
|---|---|---|
| Footprint | 155 funeral homes in 24 states; 28 cemeteries in 9 states; revenue $417,440K (funeral 269,212; cemetery 148,228, of which property 94,754) | — |
| Consolidation | VIE "primary beneficiary in the majority"; non-controlled trusts (<50%) carried at cost as "Receivables from preneed funeral trusts, net" $16,255K, matched in deferred revenue | **Yes**: two trust modes |
| Measurement | Trading, plus **collateralized financing entity** measurement (ASC 810): "fair value of the financial liabilities mirrors the fair value of the financial assets"; changes offset in Other, net | **Yes**: exact mirror (trust investments = receipts held in trust, e.g. funeral 115,416 = 115,416) |
| Care trusts' corpus | $93,425K, **inside** total liabilities ($1,091,129K) | **Yes**: presentation |
| Trust earnings | Recorded in "Other revenue" (trust earnings and CSV RIA fees; the RIA advises about 80% of assets) | **Yes**: revenue line |
| Perpetual-care income | Recognized "when realized by the trust and distributable"; $9,776K | ≈ |
| Selling costs | Capitalized and amortized **straight-line over 10 years (funeral) and 8 years (cemetery)**; interment-right selling costs expensed by specific identification; insurance-funded expensed | **Yes** |
| GA commissions | "recognize 90% … defer 10% … for twelve months"; Other revenue | **Yes** |
| Insurance-funded off balance sheet | $420.4M; backlog given in counts only (93,286 funeral, 65,681 cemetery contracts) | — |
| Non-GAAP | Adjusted free cash flow $45.7M = operating cash flow − capex incl. cemetery development; average revenue per funeral contract $5,693 excl. preneed interest | Metric definitions differ |

### 3.3 Park Lawn (IFRS; last audited annual is FY2023; private since 2024-08-09)

Sources: `https://www.parklawncorp.com/wp-content/uploads/2024/03/PLC_Financial_Statements_2023.pdf` and the closing release `https://www.parklawncorp.com/park-lawn-announces-completion-of-going-private-transaction-with-homesteaders-life-company-and-birch-hill-equity-partners/` (accessed 2026-11-28).

FACT:
- **Consolidation.** IFRS 10 control: "primary beneficiary of these trusts … directs the investment policies". Both pre-need and care-and-maintenance trusts are consolidated.
- **Measurement.** "Deferred pre-need receipts held in trust" and "Care and maintenance trusts' corpus" are FVTPL liabilities that mirror the trust assets (2023: $174,873,817 and $175,410,663 USD, exact mirrors).
- **IFRS 15.** Control-transfer wording matches SCI. Care-fund deposits are excluded ("Revenue is recorded net of these amounts").
- **Trust income.** Pre-need trust income is recognized in Sales on delivery. Care-fund income is recognized "as earned and withdrawn", deferred "to the extent it does not incur any allowable expenses", and shown on its own line ($9,958,758).
- **Financing.** Installment receivables carry a financing component (effective interest). No significant-financing-component adjustment is disclosed for advance payments.
- **Costs and property.** Deferred commissions are released as revenue is recognized. Cemetery property sits in IAS 2 inventory. Cemetery inventory spending is an **investing** cash flow.
- **Insurance.** Face value of insurance-funded contracts is off balance sheet: $572,843,945.
- **Free cash flow** = operating cash flow − maintenance capex − cemetery inventory additions − lease payments.
- **Not found:** no explicit Ontario FBCSA discussion; no dollar backlog figure. The Ontario treatment is OPEN.

### 3.4 Policy variants that must be FDC policy objects (INFERENCE from §3.1–3.3)

| Policy object | Variant A (SCI) | Variant B (Carriage) | Variant C (Park Lawn / IFRS) |
|---|---|---|---|
| `trust_consolidation` | VIE, all trusts | VIE majority; <50% at cost as receivable | IFRS 10 control |
| `trust_liability_measurement` | FV via trading plus offset reclass | CFE mirror (liability ≡ asset FV) | FVTPL mirror |
| `trust_income_line` | Segment revenue | Other revenue | Sales; care income on own line |
| `care_corpus_presentation` | Outside equity, no total-liabilities subtotal | Inside total liabilities | Non-current liability |
| `selling_cost_method` | Defer, release by specific identification at fulfillment | Straight-line 10y / 8y | Release as revenue is recognized |
| `ga_chargeback` | First-year chargeback estimate | 90% now, 10% after 12 months | Not disclosed |
| `care_income_recognition` | When distributable (≈ when maintenance cost incurred) | When realized and distributable | Deferred beyond allowable expenses |
| `significant_financing_component` | Not applied (disclosed none) | Installment interest only | Installment interest only |
| `cemetery_dev_cash_flow` | Capex (investing; SCI reports "cemetery development capex") | Capex | Investing ("cemetery inventory") |
| `preneed_trust_deposit_accrual` | No payable for merchandise and service trusts; **payable** for care trusts | ? | ? |

### 3.5 Statutory trust rules (FACT unless marked)

**URLs (accessed 2026-11-28):**
- FL: `https://www.leg.state.fl.us/statutes/index.cfm?App_mode=Display_Statute&URL=0400-0499/0497/Sections/0497.NNN.html`; rules: `https://www.law.cornell.edu/regulations/florida/Fla-Admin-Code-Ann-R-69K-7-NNN`
- TX: `https://statutes.capitol.texas.gov/Docs/FI/htm/FI.154.htm`, `…/HS/htm/HS.712.htm`
- CA: the Cemetery and Funeral Bureau compilation `https://www.cfb.ca.gov/laws_regs/ca_cemetery_23e.pdf` (2023 edition; leginfo blocked automated access, so **amendments after 2023 are UNVERIFIED**)
- NY: `https://www.nysenate.gov/legislation/laws/GBS/453`, `…/NPC/1507`, `…/NPC/1506-A`
- ON: `https://www.ontario.ca/laws/statute/02f33`, `https://www.ontario.ca/laws/regulation/110030` (O. Reg. 30/11, consolidated 2026-11-24)

**Preneed funeral (merchandise and services) trusting.**

| Jurisdiction | Trust deposit | Deadline | Seller retention / income | Cancellation | Cite |
|---|---|---|---|---|---|
| FL | 70% of price collected for services and facilities; 100% for cash advances; **per merchandise item** max(30% of price, 110% of wholesale) | 30 days after month end | Licensee is "settlor and beneficiary"; principal intact incl. FMV changes; on fulfillment withdraws deposit plus income (§497.469(1)); costs from income | ≤30 days: full refund. Later: services, facilities and cash advances refunded, licensee keeps earnings, merchandise refunded only if undelivered. Default (90 days + notice): purchaser gets services and cash-advance trust funds; licensee keeps merchandise trust | §§497.458(1)(a),(c),(f),(j); 497.459(1),(2),(5); 497.469; R. 69K-7.017 |
| FL alternative | §497.464 purchaser-settlor trust: all payments to the trustee; the licensee may take ≤10% current distribution and ≤10% liquidated damages in years 1–3 | — | Purchaser is grantor | — | §497.464(5),(6),(11) |
| TX | Remainder after retention, into a restricted account or trust | ≤30 days after collection | Seller retains ≤ ½ of each payment until it has received 10% of the total price | Refund of amount paid + ½ of earnings − retention; seller-solicited cancellation: everything plus all earnings; **first-year floor** = max(90% of paid, amount in trust) | Fin. Code §§154.252, .253, .155(b)-(e), .254, .263 |
| CA | **100%** | ≤30 days (§7737(a), operative 2023-01-01) | Annual fee ≤ 4% of (deposits + prior accumulated income) and ≤ prior-12-month income; revocation reserve ≤10% of corpus, funded from income; corpus never used for fees | Corpus + accrued income − revocation fee (≤ reserve) | B&P §§7735, 7737; 16 CCR §1265 |
| NY | **100%**; money "shall continue to be the money of the person making such payment" | ≤10 business days | Trust fee ≤ 0.75%; administrator fees ≤ net income credited | Revocable: repaid on demand with interest, no fee; SSI/Medicaid funds irrevocable; excess over the bill refunded to the payer | GBL §453(1)(a),(b),(d), (2), (3)(e)(iii), (13) |
| ON | **100%** (incl. admin fees) | ≤35 days after receipt | On or after day 30, may treat as non-trust the amount it could keep on cancellation | ≤30 days: full refund. Later: all money + max(income earned, income that would have been earned) − min(10%, $350) − amount already retained | FBCSA s.42(3), s.44, s.52; Reg 30/11 ss.78, 80, 81, 137, 140 |

**Perpetual / endowment care.**

| Jurisdiction | Deposit | Minimum fund / new cemetery | Income | Cite |
|---|---|---|---|---|
| FL | 10% of all payments for burial rights; ≥$25 per burial right (sales after 1993-09-30); $25 per free right; 100% of endowments; within 30 days after month end | $50,000 fund + $50,000 net worth | Net income method, or total return (rate × 3-year average FMV, ¼ per quarter); maintenance only (excludes monuments) | §§497.263, 497.267, 497.2675, 497.268 |
| TX | Ground: max($1.75/sq ft, 15%). Crypt: max($105, or $60 if access is through another crypt; 7%). Niche: max($35, 15%). Due ≤20 days after the month paid in full | $50,000 (chartered ≥1993-09-01) | Net income default; total return ≤5% of 3-year average FMV; principal "inviolable" | H&S §§712.004, .021, .028, .029, .0352–.0355; pre-construction mausoleum trust ≥40% (§712.063) |
| CA | Grave max(10%, $250); niche max(10%, $150); crypt max(10%, $250); **cap $10,000**; at or before completion of sale (operative 2024-01-01; 2023: 6%/$200/$100, cap $6,000) | $25,000, or $35,000 if established ≥1977 | Income only; unitrust ≤5% with approval | H&S §§8726, 8738, 8738.1 |
| NY | Permanent ≥10% of gross lot proceeds + $35 per interment; **current maintenance +15%**; ≤$5 per interment to the state abandoned-cemetery fund | — | Principal inviolate; ≤4% of FMV appropriation with a policy | N-PCL §1507(a),(h) |
| ON | Grave ≥24 sq ft: max(40%, $290); <24 sq ft: max(40%, $175); crypt max(20%, $830); niche max(15%, $165); markers: <173 sq in $0, ≥173 sq in $100, upright ≤4 ft $200, >4 ft $400; within 60 days | $165,000 | Income to the operator net of trustee fees; capital inviolate | Reg 30/11 ss.86, 87, 93, 166–168; Act s.53 |

**Structural rules.**
- NY N-PCL §1506-a bars cemetery corporations from being controlled by, commingling with, or cross-marketing with "funeral entities".
- Corporate funeral firm ownership in NY under PHL §3441 is partly verified. A broader corporate ban is UNVERIFIED.
- Not researched (OPEN): IL, PA, Quebec, BC.

### 3.6 Tax and benefits (FACT unless marked)

| Rule | Content | Source (accessed 2026-11-28) |
|---|---|---|
| IRC §685 QFT | Elective, for would-be grantor trusts with a funeral-trade seller; §1(e) rates with each beneficiary's interest a separate trust; no §642(b) exemption; Form 1041-QFT. **Contribution cap struck by Pub. L. 110-317 §9 (2008)**. 2026 brackets (Rev. Proc. 2025-32): 10% to $3,300; $330 + 24% to $11,700; $2,346 + 35% to $16,000; $3,851 + 37% above | `https://www.law.cornell.edu/uscode/text/26/685`; `https://www.irs.gov/pub/irs-pdf/i1041qft.pdf`; `https://www.irs.gov/pub/irs-drop/rp-25-32.pdf` |
| Rev. Rul. 87-127 | Purchasers of preneed funeral contracts are grantors, so trust income is taxable to them; contracts before 1988-01-29 grandfathered; Notice 98-6 gives preneed cemetery merchandise trusts QFT-equivalent treatment | Secondary only: `https://corporate.findlaw.com/law-library/simplified-rules-for-taxation-of-preneed-trusts.html` (primary text 1987-2 C.B. 156 is **OPEN**) |
| §642(i) | Distributions from a perpetual-care fund created under local law by a **taxable** cemetery corporation are deductible as distributions, up to $5 × gravesites sold before the year | `https://www.law.cornell.edu/uscode/text/26/642` |
| §501(c)(13) / §170(c)(5) | Nonprofit or mutual cemetery companies; no private inurement; no preferred stock after 1978-11-28; contributions deductible | Cornell LII §501, §170; Reg. §1.501(c)(13)-1 |
| Seller advance payments | §451(c) and Reg. §1.451-8: at most one-year deferral of advance payments. Rev. Proc. 2004-34 status and any cemetery "constructive delivery" rule are **OPEN** | `https://www.law.cornell.edu/cfr/text/26/1.451-8` |
| SSI/Medicaid | 42 U.S.C. §1382b(a)(2)(B): burial spaces excluded. §1382b(d): $1,500 burial-funds exclusion, reduced by irrevocable arrangements. POMS SI 01130.400 / .410 / .420 (revocability per state law; combined-contract examples E.1/E.2) | `https://www.law.cornell.edu/uscode/text/42/1382b`; `https://secure.ssa.gov/poms.nsf/lnx/0501130420` |
| Grantor vs licensee trusts (INFERENCE) | FL §497.458 trusts (licensee "settlor and beneficiary"; purchaser has "no interest whatsoever") are probably not purchaser-grantor trusts, so not QFT-eligible; §497.464 trusts are the natural QFT candidates. **OPEN** with tax counsel | — |

---

## 4. The deathcare domain pack over FA (DESIGN)

### 4.1 Crate split (placeholder prefix `fdc-`, pending FDC's crate-prefix decision)

| Crate | Owns |
|---|---|
| `fdc-preneed` | Contract subledger: contracts, line items, performance obligations, payments, status lifecycle |
| `fdc-trust` | Trust subledger, trustee-statement intake, statutory rule packs, perpetual care |
| `fdc-acctpack` | The 21 parts' journal derivation, policy objects, chart spec, Canon library, StatementDefinitions |
| `fdc-metrics` | Non-GAAP and operating metrics over certified reads |
| `fdc-fa-bridge` | The **only** FA client: `fa --json` and `fad`, signed intent outbox, slot automaton, Merkle fold (BLAKE3 MMR roots, matching FA) |

### 4.2 Book topology and the trust-as-entity pattern

| Book | Basis | Entities | Notes |
|---|---|---|---|
| `BK-USD-GAAP` | US GAAP, USD | US operating entities (state-level reporting entities) **plus every consolidated trust** | Whole-book TB = consolidated presentation; per-entity TB = trust-level GL for state filings |
| `BK-CAD-GAAP` | US GAAP, CAD (SCI-style Canadian operations) | Canadian operating entities + provincial trusts | Translation reads certified; pack-side consolidation until UA-FA-10 |
| `BK-CAD-IFRS` | IFRS, CAD (Park Lawn-style operator) | As above | IFRS 15 / IFRS 10 policy objects |
| `BK-*-TAX-<filer>` | AdjustmentLayer of the GAAP book | Filers | §451(c), cemetery property basis, depreciation |
| `BK-NP-<cemetery>` | Nonprofit cemetery affiliate (e.g. NY, 501(c)(13)) | One entity | **`fund` dimension** for permanent maintenance / current maintenance / general funds (fits FA's FundBalance close, `closing.rs:44`) |
| `BK-MGMT` | Management | Mirrors | Comparable-location and metric tagging |

**Why trusts-as-entities works (INFERENCE from FACTs in §1.4).**
- FA refuses any entry not balanced per (unit, legal_entity) and never invents cross-entity legs.
- A deposit entry has OpCo legs `Dr Deferred revenue / Cr Cash` and trust legs `Dr Trust investments / Cr Deferred receipts held in trust`. Each entity balances on its own, so no intercompany account is needed.
- The trust entity's balance sheet is then structurally `assets = beneficiaries' interest (+ payables)`, which is SCI's and Park Lawn's presentation.
- The CONTROLS edge with basis `variable_interest_primary_beneficiary` is journaled for each trust as documentation of the ASC 810 conclusion (`fa party relate`).
- Carriage's <50% non-consolidated trusts are **not** entities. They appear as an OpCo asset, "Receivable from preneed trusts", at cost.

**Entity budget (HYPOTHESIS; needs SCI Exhibit 21 and a trust inventory).** About 150 trusts (44 states × 3 types + 8 provinces × 2), up to 500 if perpetual-care trusts are per cemetery, plus hundreds of subsidiaries and yearly acquisitions. FA's 256-entity cap, fixed at genesis, binds.

**Interim posture (DESIGN).**
- **Reporting entity ≠ legal entity.** FDC's `entities.toml` maps legal subsidiaries to ≤ ~100 state-level reporting entities, with the legal-entity map held in the pack and cited in Workpapers. Trusts are master trusts per (state, type).
- **Spare entity codes.** Pre-declare spare codes for acquisitions at genesis. Whether `fa entity add` can give a pre-declared code a later life span is **OPEN**.
- **Split by region if needed.** Pack-side consolidation then cites FA certificates (FM §21.3.6's interim for tiered NCI).
- **Switch-over.** When UA-FA-02 lands, new entities apply prospectively.

### 4.3 Core journal patterns (DESIGN; amounts from the pack; each leg names its entity)

Abbreviations: `OC` = operating company entity; `TR` = preneed trust entity; `PC` = perpetual-care trust entity; DR = Deferred revenue, net; DRHIT = Deferred receipts held in trust; CTC = Care trusts' corpus.

| # | Event | OC legs | TR / PC legs | FA path |
|---|---|---|---|---|
| J1 | Collection on trust-funded preneed (cancelable) | Dr Cash / Cr DR (by item class, funding = trust) | — | OpCo summary (PostEntry with dims) |
| J2 | Statutory deposit made | Dr DR / Cr Cash | TR: Dr Trust investments—cash / Cr DRHIT | One two-entity entry; trust side can be an external feed |
| J3 | Trust earnings (monthly, trustee statement) | SCI: Dr Other income—offset / Cr Other income—trust gains (gross-up and offset); CFE mirror: nothing | TR: Dr Trust investments / Cr DRHIT | Trust feed |
| J4 | Maturity (death, service performed) | Dr Cash (withdrawal) + Dr DR (company-held) / Cr Revenue by item class; Dr Selling expense / Cr Deferred selling costs | TR: Dr DRHIT / Cr Trust investments | Monthly summary |
| J5 | Cancellation (state rule) | Dr Cash (from trust) + Dr DR / Cr Cash (refund) + Cr Revenue—retention (or Dr shortfall expense) | TR: Dr DRHIT / Cr Trust investments | Part 12 Workpaper |
| J6 | Constructed cemetery property, preneed | Dr Receivable / Cr Property revenue + Cr Payable to PC trust; Dr Cost / Cr Cemetery property | — | Monthly summary |
| J7 | Pre-construction sale | Dr Cash / Cr DR—pre-construction (+ Payable to PC trust); on completion Dr DR / Cr Revenue, plus cost relief | TR (e.g. TX ≥40%): Dr Inv / Cr DRHIT | Completion certificate (Attest) |
| J8 | Care deposit; income distributed | Dr Payable to PC trust / Cr Cash; Dr Cash / Cr Care income (or deferred, per policy) | PC: Dr Inv / Cr CTC; Dr CTC (income) / Cr Inv | PC feed |
| J9 | Insurance-funded preneed sale | Dr GA receivable (insurer) / Cr GA revenue; Dr GA revenue / Cr Chargeback liability | OffBalance: Dr Insurance backlog / Cr Insurance obligation | AR by insurer; memo pair |
| J10 | At-need with insurance assignment | Dr AR—insurer + Dr AR—family pool / Cr Revenue + Cr Cash-advance payable | — | Family receivables pooled |
| J11 | RIA fee charged to trust | Dr Cash / Cr RIA fee revenue | TR: Dr DRHIT / Cr Trust investments | Not eliminated (beneficiary interest is a liability) |
| J12 | Acquisition | Dr PP&E, property, intangibles, goodwill / Cr Cash, DR assumed, debt | TR: Dr Inv / Cr DRHIT | Discrete; `fa allocate` |

### 4.4 The 21 pack parts

Verdict codes: **G** = a general FA mechanism carries it (FDC supplies computation, policy and evidence); **D** = domain pack; **U** = needs an upstream change.

| # | Part | Pack computes / builds | FA supports today (FACT) | Upstream asks |
|---|---|---|---|---|
| 1 | **Preneed contract subledger** | Contracts and line items (item class, funding, cohort, rule version); installments; lifecycle sold → pre-construction → active → matured / cancelled / defaulted / transferred / dormant; Medicaid-irrevocable flag | Nothing at contract grain (by design); monthly `post`/`batch` summaries (≤4,096 legs); Statistical EACH counts | UA-FA-01, -03 — **D** |
| 2 | **Statutory trust-deposit engine** (FL, TX, CA, NY, ON first) | Per-payment deposit, due date, retention; per-item merchandise max; installment allocation (R. 69K-7.017); rule versions tied to statute revisions (FL ch. 2026-50) | Canon constant `Scale` (`ir.rs:75-80`); FA-INV-05 re-derivation | **UA-FA-06** — **D → G** |
| 3 | **Trust subledger and trustee-statement intake** | Principal, undistributed income, realized/unrealized gains, fees, withdrawals; per-contract earnings (TX pro rata §154.263, or actual); FV levels | External feed by **trust entity** (works today); trustee statement as `Confirmation`/`Other` (`ThirdPartySigned`/`Connector`) | UA-FA-07, -12 — **G + D** |
| 4 | **Statutory reconciliation and state filings** (contract → trustee → GL → filing) | R1–R5 below; FL monthly and annual reports; TX Banking reports; CA CFB reports; NY §453(12) audit; ON BAO | Per-entity certified TB; `Reconciled`/`RegisterEquals` attestations (`object_schemas/attestation.toml:15`); custom statements; `.fab` | UA-FA-13 — **D** |
| 5 | **Perpetual / endowment-care trusts** | Deposits per state formula (§3.5); net-income vs total-return/unitrust; capital-gain retention; recognition policy; §642(i) cap; inviolability check | PC entity self-balancing; Payable-to-PC leaf; external feed | UA-FA-14, -06 — **D** |
| 6 | **Cemetery property and inventory** | Land → CIP → developed spaces; capitalization; per-space cost (specific ID or relative value); constructed-and-available trigger; space register; LCNRV | `fa allocate` (LargestRemainder); money-only relief; EACH counts; `expense.capitalization` | **UA-FA-08** — **D** |
| 7 | **Merchandise inventory and delivery** | Caskets, urns, vaults/OBCs, markers; average cost / NRV; FL storage-is-not-delivery (§497.283(2)(b)); SCI marker-storage rule | `fa dispose` on balanced units only; `aging.inventory` | UA-FA-08 — **D** |
| 8 | **Revenue-recognition engine (ASC 606 / IFRS 15)** | Per-item performance obligations; relative SSP; trust earnings as variable consideration at delivery; agent items net; financing-component policy; loss-contract test | Original entries; five-step analysis outside FA (plan :45) | None — **D** |
| 9 | **Deferred revenue and backlog by funding type** | DR net of cancelable receivables; DRHIT; backlog at FV and cost; cancellation allowance; surety and insurance backlog; SCI backlog table; liability roll-forward | Leaves by funding (`department`); OffBalance memo; custom statements | — **G + D** |
| 10 | **Insurance-funded preneed and GA revenue** | Policy register; GA commission with chargeback reserve (SCI) or 90/10 (Carriage); insurer incentives; maturity proceeds | Native AR by insurer party (`README.md:510-562`); memo pair; insurer party allowed in feeds | — **G** |
| 11 | **Selling costs** | Incremental cost identification; release at fulfillment (SCI/PLC) or straight-line 10y/8y (Carriage); write-off on cancellation | Asset leaves; immutable single-leg schedules (`asset_cost.rs:1-9`) mean the pack computes | UA-FA-15 — **D** |
| 12 | **Cancellations, refunds, defaults, dormancy** | State engines (§3.5); refund-obligation reserve; trust allowance; escheat (FL: principal escheats, earnings retained, SCI Note 9); FL dormancy notices | Ordinary entries; `EstimateChange` true-ups; dual control needs V19 | UA-FA-05 — **D** |
| 13 | **At-need contracts and receivables** | Itemization (FTC Funeral Rule, 16 CFR 453: not verified this pass); insurance assignments and funding fees; pooled family receivables; aging; 180-day reserve | `fa settle` SpecificId; `aging.open_items`; native AR by insurer | — **G + D** |
| 14 | **Cash advances and agency items** | Pass-through items; principal-vs-agent policy; FL 100% trusting | "Cash advances payable" leaves | — **D** |
| 15 | **Acquisitions, divestitures, PPA** | Fair values; assumed backlog measured as if originated (ASU 2021-08 [verify]); acquired trusts become entities; goodwill; comparable-location registry | `fa allocate` conserves the price; goodwill is just a leaf in the acquirer's book (consolidation does not model it, `consolidation.rs:209`) | **UA-FA-02** — **D** |
| 16 | **Fixed assets: fleet, crematory, facilities** | Register (hearses, retorts with relining components, buildings); maintenance vs growth vs cemetery development capex; impairment | Schedules for small books; summaries at scale | UA-FA-15 — **D** |
| 17 | **Leases (ASC 842 / IFRS 16)** | ROU asset and liability, interest, remeasurement | `InstrumentKind::Lease` (`rea.rs:105`) with mirrored leaf | — **D** |
| 18 | **Trust investment governance and RIA** | Policy compliance (FL §497.458(5): no insurance or annuities, real estate ≤25%, borrowing ≤10%); RIA fees; unfunded commitments | `procedure`; `graph.related_party_exposure` | — **D** |
| 19 | **Tax** | §451(c); cemetery basis; Rev. Rul. 87-127 grantor statements; 1041-QFT; Notice 98-6; §642(i); 501(c)(13) affiliates; Canada (OPEN) | AdjustmentLayer, `recon book-to-book`; closed reason enum (`concordat.rs:43-64`) | UA-FA-11 — **D** |
| 20 | **Non-GAAP and operating metrics** | §4.6 definitions | Certified reads, EACH counts, custom statements | — **G** |
| 21 | **Chart spec, dimension map, Canon library, StatementDefinitions, close orchestrator and deathcare controls** | §5 chart; §4.5 close; controls C1–C12; Lantern reuse | `chart`, `dimension require`, `rule`, `statement`, `cash-policy`, CloseRun (≤16 tasks, `limits.toml:200`) | UA-FA-17 — **G** |

**Statutory reconciliation identities (part 4, DESIGN).** All are evaluated per trust entity at period end. R2–R5 cite FA certificates.

| Id | Identity |
|---|---|
| R1 | Σ over contracts of required deposit(rule version, payments to date) ≤ trustee principal + deposits in transit within the statutory window |
| R2 | Trustee FMV + in-transit deposits − in-transit withdrawals = FA register `Trust investments`(entity) |
| R3 | FA `Trust investments`(entity) − FA `DRHIT` or `CTC`(entity) = trust-level payables/receivables (expected 0 under the CFE/FVTPL mirror policy; SCI shows small differences, e.g. 5,798,957 vs 5,784,398) |
| R4 | State-filing totals = certified FA figures (certificate cited on the form), and contract counts = pack counts |
| R5 | Σ per-contract earnings allocations = trust earnings for the period (TX §154.263 pro-rata, or actual) |

### 4.5 Bridge mechanics, granularity, close

**Granularity (DESIGN).**
- One summary per (book, entity, family, month). Per-contract, per-case or per-payment posting is refused (G-DC-2).
- Families:
  - OpCo: `pn-sales`, `pn-collect`, `deposit`, `maturity`, `cancel`, `atneed`, `cem-prop`, `cem-relief`, `care-dep`, `ga`, `sellcost`, `inventory`, `fa-depr`, `lease`
  - Trust: `tr-earn`, `tr-wd`, `tr-fee`, `care-dist`
- Discrete entries: acquisitions, divestitures, construction completions, and policy changes.

**Volume (INFERENCE).**
- About 150 trusts × 4 families × 12 ≈ 7,200 trust feeds a year, plus 100 OpCo entities × 14 families × 12 ≈ 16,800 OpCo summaries: about 24k entries a year.
- These summarize roughly 340k core funeral services (1,978.7M ÷ $5,823) and over 160k insurance-funded contracts a year.
- Under FM's linear latency hypothesis (+1.07 ms per prior entry, debug build), the book reaches 10⁵ entries in about 4 years, so FA-ACC-09 at the pin is mandatory.
- KILL analog: if FA-ACC-09 fails, fall back to quarterly trust feeds and per-state-group books.

**Keys.** `fdc1:<book>:<slot>:<entity>:<family>:<YYYY-MM>:g<gen>`, for example `fdc1:BK-USD-GAAP:extsub:TR-FL-PNF:tr-earn:2027-03:g0` (56 bytes, under the 64-byte limit at `limits.toml:34`). Entity codes are ≤32 bytes. The slot automaton is FM's (§21.3.4): `Planned → Prepared → Imported → Reviewed → Planned@FA → Committed`, with `Refused`, `Replan`, `Indeterminate` and `Drift`.

**Evidence triple.** Each summary carries:
1. the FDC Workpaper (graded `Generated`), including the Merkle fold root;
2. a non-self-sourced document: trustee statement, bank statement (BAI2/camt/MT940/OFX/CSV via `fa bank`, `README.md:2549`), insurer commission statement, construction completion certificate, vendor invoice or state notice;
3. an independent Human `Reviewed{against: workpaper_digest}`.

Trust-side evidence is strong; at-need evidence is weak (internal case systems), so at-need summaries lean on bank deposits and `recon.lapping`.

**Close order.** These 16 steps exactly fill `max_close_run_tasks = 16`:

| # | Step | # | Step |
|---|---|---|---|
| 1 | Bank reconciliation | 9 | Care deposits and distributions |
| 2 | At-need billing and insurance assignments | 10 | Merchandise inventory and NRV |
| 3 | Preneed sales and collections | 11 | Fixed assets and leases |
| 4 | Statutory deposits, due vs made (R1) | 12 | GA commissions and chargebacks |
| 5 | Trustee statements; earnings and fair value (R2) | 13 | Accruals, payroll and tax |
| 6 | Maturities and recognition, withdrawals, selling-cost release | 14 | CAD FX and intercompany |
| 7 | Cancellations and reserves | 15 | R3–R5 and state-filing drafts |
| 8 | Cemetery construction, pre-construction releases, cost relief | 16 | Statements, backlog and metrics |

Acquisitions are event-driven and sit outside the close.

**Controls (part 21).**

| Id | Control | Basis |
|---|---|---|
| C1 | Deposit timeliness by state window (FL 30 days after month end; TX 30 days; CA 30 days; NY 10 business days; ON 35 days) | §3.5 |
| C2 | Principal-intact check (FL §497.458(3)(b): appreciation withdrawn only pro rata on death or cancellation) | §3.5 |
| C3 | Investment-policy limits (FL §497.458(5)) | §3.5 |
| C4 | Care-fund principal monotonicity | — |
| C5 | `recon.lapping` on trust deposits (a later contract's deposit covering an earlier shortfall) | Lantern |
| C6 | `trace.libr` for commingled trust shortfalls | Lantern |
| C7 | `ponzi.net_investment` / `graph.ponzi_motif` over trust flows | Lantern; 2008 Missouri preneed collapse as a case study (HYPOTHESIS; sources OPEN) |
| C8 | Cutoff (`cutoff.period_boundary`) for deliveries near month end | Lantern |
| C9 | Cemetery-development capitalization (`expense.capitalization`) | Lantern |
| C10 | Backlog roll-forward identity | KAT-DC-19 |
| C11 | Dormant-contract screening (FL §497.459(7)) | §3.5 |
| C12 | Medicaid-irrevocable contracts never refunded | §3.5, §3.6 |

### 4.6 Metric definitions (part 20, DESIGN; each metric carries `rules_version` and basis)

| Metric | Definition (source) |
|---|---|
| Comparable funeral / cemetery revenue | Revenue from locations owned for the entire comparison window (SCI: 1/1/2024–12/31/2025) |
| Average revenue per service | Comparable core funeral revenue, excluding GA revenue, non-funeral-home preneed sales revenue and other revenue, ÷ comparable services (SCI) |
| Preneed production | Funeral: trust-funded + insurance-funded + other third-party (SCI 339.7 + 816.9 + 41.5 $M). Cemetery preneed production (1,421.0) |
| Cemetery recognition rate | Core cemetery revenue ÷ (preneed + atneed production) (SCI-ER: 99.4% in Q4 2025) |
| Revenue per cemetery contract / interment right | Recognized property revenue ÷ rights sold (Carriage: $5,807 average preneed interment right) |
| FCF variants | Carriage: OCF − total capex; Park Lawn: OCF − maintenance capex − cemetery inventory − leases; FDC canonical: OCF − maintenance − cemetery development capex (SCI publishes components only) |
| Trust-adjusted net debt | Never offset debt with trust assets; show distributable trust earnings separately (FDC dossier :170–175) |

---

## 5. Chart of accounts and dimension sketch (DESIGN)

### 5.1 Dimension map

| FA dimension | FDC meaning | Notes |
|---|---|---|
| `legal_entity` (balancing) | State-level reporting entities; **each consolidated trust** (`TR-<ST>-PNF`, `TR-<ST>-CMS`, `PC-<ST>-<cem>`, `TR-<ST>-PRECON`) | ≤256, set at genesis (UA-FA-02) |
| `party` | Insurers, trustees, investment advisers, state regulators, vendors, acquirees | **Never** families or decedents |
| `region` | Country > state/province > market > location (funeral home, cemetery, combo, crematory, sales office) | Trust jurisdiction comes from the entity |
| `segment` | Funeral, Cemetery; core / non-core / non-funeral-home | ASC 280 |
| `cost_center` | Arrangement, preparation, removal/fleet, crematory, grounds, preneed sales, admin | |
| `product` | Services, facilities, prep, transport, casket, urn, vault/OBC, marker, cash advance, interment right (grave, crypt, niche, garden), opening/closing, travel protection | Drives performance obligations |
| `department` | **Funding type** (spare repurposed): trust, insurance, surety, third-party, company-held, at-need | As FM did |
| `project` | Acquisition, cemetery development (section, phase, mausoleum), new build | CIP leaves |
| `fund` | Nonprofit books only: permanent, current, general | FundBalance close (`closing.rs:44`) |
| *Pack-only until UA-FA-03* | Disposition (burial, cremation with service, direct cremation, entombment, green, alkaline hydrolysis, donation, ship-out); cohort; rule version | Workpaper rows and Statistical leaves |

### 5.2 Chart sketch (US GAAP, SCI-style captions)

| Range | Family | Leaves (examples) | Type |
|---|---|---|---|
| 1000 | Cash | Operating cash; trust cash (TR entities) | Asset |
| 1100 | At-need receivables | AR—insurance assignment (party insurer); AR—family pool; allowance; AR—GA commissions (party insurer) | Asset |
| 1150 | Preneed receivables | Funeral; cemetery; unearned finance charges (contra); credit-loss reserve | Asset |
| 1200 | Merchandise inventory | Caskets, urns, vaults, markers | Asset |
| 1300 | Cemetery property | Land; CIP pre-construction; CIP construction; developed lots, crypts, niches, cremation gardens | Asset |
| 1400 | Trust investments (TR/PC entities) | By asset class and FV level (L1 equity, L2 fixed income, NAV funds, money market) | Asset |
| 1450 | Receivable from non-consolidated trusts | Carriage-style, at cost | Asset |
| 1500 | PP&E | Land, buildings, vehicles (hearses, removal), crematory equipment, furniture; accumulated depreciation | Asset |
| 1600 | ROU assets | Operating; finance | Asset |
| 1700 | Deferred charges | Deferred incremental selling costs—funeral / cemetery | Asset |
| 1800 | Intangibles | Goodwill; trade names; non-compete; customer relationships | Asset |
| 2000 | Payables and accruals | AP; accrued; cash-advance payable; GA chargeback liability | Liability |
| 2100 | Payable to trusts | Payable to PC trust; (optional) payable to preneed trust | Liability |
| 2150 | Refund obligations | Customer refund obligation reserve | Liability |
| 2200 | Deferred revenue, net (OC) | By funding type × item class; pre-construction; contra: amounts due on cancelable contracts (presentation) | Liability |
| 2300 | Deferred receipts held in trust (TR) | By trust type; undistributed income; unrealized gain component | Liability |
| 2350 | Care trusts' corpus (PC) | Principal; undistributed income; retained capital gains | Liability (presentation policy) |
| 2400–2900 | Debt, leases, taxes | — | Liability |
| 3000 | Equity | Standard | Equity |
| 4000 | Funeral revenue | Atneed; matured preneed; GA; non-funeral-home preneed; trust income (Carriage) | Revenue |
| 4500 | Cemetery revenue | Atneed; preneed property; preneed merchandise and services; care-trust income, finance charges | Revenue |
| 5000–6900 | Costs | Merchandise; property cost relief; labor; facilities; fleet; selling; depreciation; G&A | Expense |
| 7000 | Other income, net | Trust realized gains (gross); trust unrealized gains (gross); offset reclass to DRHIT/CTC | Revenue / Expense |
| 8000 | OffBalance | Insurance-funded backlog / obligation pair (by insurer); surety-bonded backlog pair | OffBalance |
| 9000 | Statistical (EACH) | Services by disposition; preneed contracts sold by funding type; backlog contracts; interments; spaces sold / available by type | Statistical |

---

## 6. Upstream asks (UA-FA-*)

FA's bridge freeze holds back new verbs, so registry rows and narrow CLI changes are the lighter asks. Each ask has an interim posture that is correct now and stays correct after the switch.

| Id | Ask | Pri | Evidence (FACT) | Interim posture | Related |
|---|---|---|---|---|---|
| UA-FA-01 | CLI external-subledger rows accept every registered dimension kind (the kernel already carries them) | **P0** | `fa-cli/src/external_subledger.rs:104-114`; `fa-journal/src/external_subledger.rs:46-52` | Trust feeds by entity; OpCo as PostEntry with dimensions + Workpaper + review | FF OPEN |
| UA-FA-02 | Post-genesis entity lifecycle (add, merge, dissolve with valid time); MAX_ENTITIES well above 256 | **P0** at scale | `genesis.rs:111,289-292`; `entity.rs:4` | Reporting entities; master trusts; spare codes (OPEN); book split | New |
| UA-FA-03 | Custom dimension kinds: `disposition`, `cohort`, `jurisdiction`, `funding` | **P0** | 8 fixed kinds (`ids.rs:439-485`) | `department` = funding; others pack-only | FD-FA-03 |
| UA-FA-04 | Scale and operability (V34, V38): O(1)/O(tail) posting at 10⁵–10⁶ entries | **P0** | FA plan :1598, :1602 | Monthly (fall back to quarterly) summaries; FA-ACC-09 at pin | FD-FA-16 |
| UA-FA-05 | Authenticated SoD and approvals (`effects_digest`, no keyless `--as`) for trust withdrawals, cancellations and refunds | **P0** | V19 (FA plan :1583) | FDC-side dual control; FA SoD evidence labelled HYPOTHESIS-grade | FM OPEN-BULL-3 |
| UA-FA-06 | Canon `max`/`min`/comparison and constant tables, so statutory formulas re-derive at commit (FA-INV-05) | P1 | Constant `Scale` only (`fa-canon/src/ir.rs:58-82`) | Pack computes; Canon picks accounts | FD-FA-05 |
| UA-FA-07 | Fair-value law with security-price Rate documents and FV-level tags | P1 | FX-only `Revaluation` (`revaluation.rs:1`) | Trustee marks as ordinary entries | FD-FA-06 |
| UA-FA-08 | Balanced count unit (`SPACE`) or single-sided lot profile, for SpecificId relief of spaces and merchandise | P1 | `disposal.rs:501-508,560-568`; EACH single-sided | Money-only relief; Statistical counts | FD-FA-01 analog |
| UA-FA-09 | VIE-aware consolidation: read the VIE CONTROLS edge; beneficiary interest as liability; VIE disclosure | P1 | `relationship_bases.toml:29-34`; `consolidation.rs:331` | Trusts-as-entities | fa-76hy |
| UA-FA-10 | Cross-book consolidation with posted translation and CTA (Canada) | P1 | `consolidation.rs:17-20,275`; `fx_translation.rs:12-17` | Certified translation reads; pack consolidation | FD-FA-02; fa-q3cx |
| UA-FA-11 | Registry-driven book-to-book reason codes (§451(c), cemetery basis, grantor-trust income, QFT, IFRS↔GAAP) | P1 | Closed 9-code enum (`concordat.rs:43-64`) | `M1TemporaryUnearnedRevenue` + Workpaper sub-codes | FD-FA-10 |
| UA-FA-12 | Document kinds: TrusteeStatement, redacted PreneedContract, StateFiling, PolicyAssignment, SuretyBond, ConstructionCompletion, ProofOfDeathAttestation (no PII) | P2 | 22 fixed kinds (`evidence_policy.toml`) | `Confirmation`, `Contract`, `Other` | FF ask 10 analog |
| UA-FA-13 | Registry-driven non-bank regulatory forms and edit checks (state preneed, endowment care) | P2 | FFIEC/FR Y-9C only (`regulatory.rs:1-9`; `regulatory_edits/`) | Custom StatementDefinitions plus pack renderers citing certificates | — |
| UA-FA-14 | Monotone (non-decreasing) balance constraint for inviolable principal leaves | P2 | `fa-escrow` bounds are fixed lower/upper only (`lib.rs:18-46`) | Control C4 | — |
| UA-FA-15 | Asset-schedule supersession, components and impairment; pooled straight-line amortization (selling costs) | P2 | Schedules immutable, one acquisition leg (`asset_cost.rs:1-9`) | Pack-computed monthly charges | FD-FA-09 |
| UA-FA-16 | `PostBatch` with external-subledger members | P2 | FM FA-ACC-13 | Per-entry posting | FD-FA-15 |
| UA-FA-17 | CloseRun task cap above 16 and automatic task generation | P2 | `limits.toml:200`; fa-4o0 | 16-step merged close (§4.5) | FF ask 14 |
| UA-FA-18 | Subject-key lifecycle and ErasureCut (defensive) | P2 | V18, `FA-REF-088` | PII never enters FA (doctrine 4) | — |
| UA-FA-19 | Custom REA event kinds: FirstCall, ServicePerformed, Interment, Cremation, Delivery, Cancellation, ConstructionComplete | P3 | 8 kinds (`rea.rs:707-716`) | PostEntry; Shipment/Sale where they fit | FD-FA-04 |
| UA-FA-20 | Book basis flag `--gaap` | P3 | `README.md:2452` (fa-9ae) | `books.toml` naming | — |

**Explicitly not asked:**
- An ASC 606 engine: FA plan :45 places it outside FA.
- `Recognize` schedules: deathcare recognition is event-triggered.

---

## 7. Known-answer accounting test cases (KAT-DC-*)

Amounts are exact; "pack" means computed by FDC and posted to FA; "FA" means asserted by FA reads or refusals. The policy variant is stated where it changes the answer.

**KAT-DC-01…11: preneed trusting, cancellation and refunds by jurisdiction.** Base contract unless stated: $10,000 = services $6,000 + one merchandise item $3,000 (wholesale $1,200) + cash advance $1,000.

| Id | Case (cite) | Computation | Expected |
|---|---|---|---|
| 01 | FL lump sum, paid 2027-03-10 (§497.458(1)(a),(c); §497.456(2)) | 0.70×6,000 + 1.00×1,000 + max(0.30×3,000, 1.10×1,200) = 4,200 + 1,000 + 1,320 | Deposit **$6,520**, retained $3,480, due **2027-04-30**; CPTF fee **$5** expensed. FA after J1+J2: OC DR 3,480; TR-FL-PNF DRHIT 6,520 = TR investments; whole-book liability 10,000 |
| 02 | FL per item | Item A (2,000 / 1,000) → max(600, 1,100) = 1,100; item B (1,000 / 200) → max(300, 220) = 300 | **$1,400**, not the aggregate 1,320; aggregate computation refused |
| 03 | FL installments (R. 69K-7.017(3)(a)) | 6,520 / 10,000 = 65.2% (services 42.0, cash advance 10.0, merchandise 13.2) | $2,000 down → **$1,304**. With a $10,800 deferred price, trust 6,520/10,800 of each payment; cumulative **$6,520** at payoff (LargestRemainder) |
| 04 | FL cancel after day 30, paid in full, $300 earnings on services and cash-advance deposits (§497.459(2)) | Refund 6,000 + 1,000; TR releases 5,200 + 300 | Refund **$7,000**. OC: Dr Cash 5,500 + Dr DR 1,800 = Cr Cash 7,000 + Cr Revenue 300. The $1,320 merchandise deposit stays until delivery on request |
| 05 | FL default after 90 days + notice, $5,000 paid (trusted 2,100 / 500 / 660) (§497.459(5)) | Return the services and cash-advance trust funds; keep the merchandise trust as liquidated damages | Refund **$2,600**. OC: Dr Cash 3,260 + Dr DR 1,740 = Cr Cash 2,600 + Cr Revenue 2,400. Earnings on the refund **UNVERIFIED** (rule version must flag it) |
| 06 | FL ≤30 days (§497.459(1)) | — | Refund **$10,000**, less items used; revenue 0 |
| 07 | NY revocable, $9,000 (GBL §453) | Revoked in year 3 with $540 interest | Refund **$9,540**; retention and fees **$0**. Variant: bill 9,200 against fund 9,540 → revenue **9,200**, **340** refunded to payer. Medicaid-irrevocable → refund refused (C12) |
| 08 | TX lump sum (Fin. §§154.252–.253, .155) | Retain 10%; cancel in year 3 with $600 earnings: 10,000 + ½×600 − 1,000 | Retain **$1,000**, deposit **$9,000**; refund **$9,300** |
| 09 | TX installments on a $10,000 contract; first-year floor (§154.254) | Payments 1,000 / 500 / 500 → retain 500 / 250 / 250 (cap 1,000 reached); later payments 100% trusted | First-year cancel with $2,000 paid and $1,000 trusted → refund max(1,800, 1,000) = **$1,800**; seller funds 800 and nets 200 |
| 10 | CA 100%, $10,000 corpus (B&P §7735; 16 CCR §1265) | Fee ≤ min(4% × (deposits + prior income), prior-12-month income) | Income 300 → fee **$300**, revocation **$10,000**. Income 600 → fee **$400**, $200 to reserve, refund 10,000 + 200 − 200 = **$10,000** (corpus never reduced; INFERENCE) |
| 11 | ON, $10,000 paid (Reg 30/11 ss.78, 140) | Day 30: retain min(10%, 350); deposit within 35 days; $450 income | Retain **$350**, deposit $9,650; refund 10,000 + 450 − 350 = **$10,100**, all from trust; further deduction min(1,045, 350) − 350 = **$0** |

**KAT-DC-12: Perpetual-care deposits.**

| Case | Computation | Required |
|---|---|---|
| FL $4,000 burial right | 10% | **$400**, due within 30 days after month end |
| FL $150 right | max(15, 25) | **$25** |
| FL $1,000 down payment | 10% | **$100** |
| TX 40 sq ft grave at $2,000 | max(70, 300) | **$300** |
| TX $8,000 crypt | max(105, 560) | **$560** |
| CA $3,000 grave | max(300, 250) | **$300** |
| CA $1,200 niche | max(120, 150) | **$150** |
| CA $150,000 grave | min(max(15,000, 250), 10,000) | **$10,000** |
| NY $4,000 lot | 10% permanent + 15% current, plus $35 permanent per interment | **$400 + $600** |
| ON 24 sq ft grave at $5,000 | max(2,000, 290) | **$2,000** |
| ON $12,000 crypt | max(2,400, 830) | **$2,400** |
| ON flat marker 200 sq in | ≥173 sq in | **$100** |

- Revenue on the FL $4,000 right = **$3,600**. The $400 goes to Payable to PC trust and never to revenue (SCI Note 2).

**KAT-DC-13: Care income recognition and §642(i).**
- PC trust net income for the quarter is $50,000; allowable maintenance expense incurred is $42,000.
  - Park Lawn policy → recognize **$42,000**, defer $8,000.
  - SCI "when distributable" policy with distribution $50,000 → recognize **$50,000**.
- TX total return: 3-year average FMV $2,000,000 at 4% → **$80,000** distributable. 6% is refused (>5% cap).
- §642(i): a taxable cemetery corporation with 12,000 gravesites sold before the year → deduction cap **$60,000**.

**KAT-DC-14: TX pre-construction crypt (H&S §712.063, §712.028).**
- $12,000, paid in full. Pre-construction trust ≥40% = **$4,800**. Care deposit = max(105, 7% × 12,000 = 840) = **$840**, due ≤20 days after the month paid in full.
- Contract liability = 12,000 − 840 = **$11,160** (TR-TX-PRECON DRHIT 4,800; OC DR 6,360). No revenue before the completion certificate.
- On completion: recognize property revenue **$11,160**; cost relief **$4,200** (pack specific identification); TR releases 4,800 plus earnings. Revenue before completion is refused (G-DC-4).

**KAT-DC-15: Section cost allocation by relative sales value (`fa allocate`, LargestRemainder).**
- A section of 1,000 graves cost $1,500,000. 200 premium at $6,000 (sales value 1,200,000) and 800 standard at $3,000 (2,400,000). Cost ratio = 1.5M / 3.6M = 5/12.
- Per-space cost: premium **$2,500**, standard **$1,250**. Totals: 500,000 + 1,000,000 = 1,500,000, conserved exactly.
- Average-cost variant: **$1,500** per space.

**KAT-DC-16: Insurance-funded preneed and GA (policy variants).**
- Face $9,000 with an assumed 25% commission → GA **$2,250**.
  - SCI variant with an assumed 4% first-year chargeback estimate → net **$2,160**.
  - Carriage variant → **$2,025** now and **$225** after 12 months.
- Memo: OffBalance pair of **$9,000** per insurer. It is excluded from statement footing, appears in TB rows, and nets to zero in memo units (FA `account_types.toml:17-24`).
- At maturity with proceeds $9,800: revenue **$9,800** under a guaranteed contract (HYPOTHESIS: the excess-over-price rule varies by state; TX caps face at price + 5% unless disclosed, §154.2021). The memo pair is relieved.

**KAT-DC-17: At-need insurance assignment.**
- Bill $9,500 = services 6,000 + merchandise 3,000 + cash advances 500 (agent). Policy face $8,000 assigned.
- At service: Dr AR—insurer 8,000 + Dr AR—family pool 1,500 / Cr Revenue 9,000 + Cr Cash-advance payable 500.
- Insurer pays $7,950 (a $50 policy loan offset) → settle SpecificId 7,950; reclass **$50** to the family pool.
- Assignment-funding-company variant with an assumed 2.5% fee → Dr Cash 7,800 + Dr Fee 200 / Cr AR 8,000.

**KAT-DC-18: Selling costs (policy variants).** Commission $1,200 on a trust-funded funeral contract fulfilled in year 7.
- SCI: deferred, release **$1,200** in year 7.
- Carriage: **$120** a year straight-line over 10 years; the remaining $360 is not accelerated at contract maturity under portfolio amortization (INFERENCE; confirm with policy).
- Park Lawn: release with revenue, as SCI.

**KAT-DC-19: SCI public-lane identities (FY2025, $K; all must foot exactly).**
- Roll-forward: 6,917,695 + 1,321,645 + 10,614 + 562,045 − 565,688 − 671,862 − 19,609 + 975 + 7,849 = **7,563,664** = 1,779,266 + 5,784,398.
- Trust investments: 7,965,010 + 232,560 = 8,197,570; − 2,398,613 = **5,798,957**; + 1,561,836 = **7,360,793**.
- Fair value: 6,672,828 + 1,488,133 − 195,951 = **7,965,010**.
- Deferred revenue: 2,790,149 − 1,010,883 = **1,779,266**.
- Funeral revenue: 1,209,585 + 769,136 = 1,978,721; + 107,630 + 93,195 + 225,984 = **2,405,530**.
- Cemetery revenue: 435,682 + 896,166 + 421,696 = 1,753,544; + 150,160 = **1,903,704**.
- Total revenue = **4,309,234** = 4,095,100 + 214,134.
- Backlog ($B): 1.78 + 1.01 + 5.78 − 0.29 = **8.28**; + 8.73 = **17.01**.

**KAT-DC-20: Mirror-policy identities.**
- Carriage CFE: funeral trust investments 115,416 = receipts held in trust 115,416; cemetery 109,152 = 109,152.
- Park Lawn: 175,410,663 = 175,410,663 and 174,873,817 = 174,873,817.
- Under these policies, R3 must equal 0. Under SCI's policy, R3 for preneed trusts is 5,798,957 − 5,784,398 = **14,559** (explained by trust-level items; OPEN which ones).

**KAT-DC-21: SSI/Medicaid combined contracts (POMS SI 01130.420).**
- Example E.1 (cap $1,700; spaces 1,850; funds 1,000 revocable) → countable **$0**.
- Example E.2 (cap $1,600; spaces 1,150 irrevocable; funds 1,700, of which 450 irrevocable) → exclusion 1,500 − 450 = 1,050 → countable 1,250 − 1,050 = **$200**.

**KAT-DC-22: QFT per-beneficiary tax (2026, Rev. Proc. 2025-32).**
- A beneficiary interest with $4,000 of income → 330 + 24% × 700 = **$498**.
- Two thousand interests of $500 each → **$100,000** total (each taxed at 10%).
- Treating the pooled $1,000,000 as one trust is refused (§685(c) separate-trust rule).

**Statutory reconciliation fixture (part 4).**
- Required FL principal by contracts: $1,000,000. Trustee principal: $1,004,000; FMV: $1,100,000. Deposit in transit: $12,000 (made 2027-04-28 for March).
- FA TR investments: 1,112,000. R2: 1,100,000 + 12,000 = 1,112,000 ✓. R1: 1,004,000 ≥ 1,000,000 ✓ within the window.
- Moving the deposit to 2027-05-02 fails C1.

---

## 8. FDC acceptance additions and guards

**Admission.** INT-FA-DC-001 = FM's FA-ACC-01…13 plus the following, all at FDC's pinned FA revision.

| Id | Test | Pass (today) |
|---|---|---|
| FA-ACC-DC-01 | External detail row carrying `cost_center` | Exit 2 "unsupported field" (pins UA-FA-01; flips to accept later) |
| FA-ACC-DC-02 | Two-entity deposit entry (OC + TR), each entity balanced; a variant with only the TR credit | Accept; refuse per (unit, legal_entity) |
| FA-ACC-DC-03 | Genesis with 257 entities; `entity add` of an undeclared code | Both refused (pins UA-FA-02) |
| FA-ACC-DC-04 | OffBalance memo pair | In TB rows; excluded from totals and footing |
| FA-ACC-DC-05 | Statistical EACH single-sided legs; `fa dispose` with an EACH quantity | Accept; refuse (pins UA-FA-08) |
| FA-ACC-DC-06 | Canon rule `Scale 7/10` deriving the FL services leg; a rule needing `max` | Re-derives exactly at commit (FA-INV-05); does not compile (pins UA-FA-06) |
| FA-ACC-DC-07 | `fa allocate` of KAT-DC-15 | Conserves $1,500,000 to the cent |
| FA-ACC-DC-08 | Custom statement with Care trusts' corpus outside total liabilities; dual approval | Activates only with two independent Humans |
| FA-ACC-DC-09 | Cash-flow policy classing trust flows as operating (SCI) vs cemetery inventory as investing (Park Lawn) | Both certify and replay |
| FA-ACC-DC-10 | `recon.attested_register_compare` of a trustee statement vs TR register | Finding when R2 breaks |
| FA-ACC-DC-11 | `trace.libr` over a commingled trust fixture | Matches the hand-computed LIBR |
| FA-ACC-DC-12 | `.fab` scoped to one TR entity → `fa-verify`; one-byte tamper | Exit 0; exit 8 |
| FA-ACC-DC-13 | Late trustee statement: Original into a Closed period; Adjusting with approval | Exit 7; accepted |
| FA-ACC-DC-14 | KAT-DC-19 roll-forward reproduced in a synthetic FA book from public figures | Byte-identical replay; foots exactly |

| Guard | Condition | Action |
|---|---|---|
| G-DC-1 | FDC computes or displays an authoritative balance; or any natural-person family/decedent party, or a PII document, headed for FA | Refuse; cite the certificate; strip to pseudonymous digest |
| G-DC-2 | Per-contract, per-case or per-payment posting | Refuse (monthly summaries) |
| G-DC-3 | Trust summary without a trustee or bank statement and an independent human review | Hold in `Prepared` |
| G-DC-4 | Revenue on an undelivered obligation, or on pre-construction property before the completion attestation | Refuse |
| G-DC-5 | A statutory computation without a pinned rule version tied to statute revision and effective date | Refuse |
| G-DC-6 | Trust assets or backlog presented as enterprise cash or a net-debt offset | Refuse |
| G-DC-7 | A metric without `rules_version` and basis | Refuse |

---

## 9. Risks and OPEN items

**Risks.**
- **FA maturity.** README RED; V34/V38 UNPROVEN; SoD hypothesis-grade (V19). Mitigation: pin, run INT-FA-DC-001, keep the outbox, never fork.
- **Entity cap** (UA-FA-02). Without it, SCI-scale books split and lose native whole-company TBs.
- **PII.** FA cannot erase, so doctrine 4 and G-DC-1 are non-negotiable.
- **Statute drift.** FL ch. 2026-50 amended §497.459 this year. CA text is only verified to the 2023 compilation. Rule versions must be effective-dated and evidence-backed.
- **Policy divergence.** SCI, Carriage and Park Lawn differ on at least 9 policy objects (§3.4). The simulator must not hard-code SCI.

**OPEN.**
1. Exact trust inventory and legal-entity count at SCI (Exhibit 21; state trust filings).
2. Whether pre-declared entity codes can be activated later via `fa entity add` life spans.
3. Primary text of Rev. Rul. 87-127 and Notice 98-6. Status of Rev. Proc. 2004-34 and cemetery tax "constructive delivery".
4. Earnings on FL default refunds (§497.459(5)).
5. NY: whether purchaser-owned §453 funds are consolidated VIEs at all, given that "money of the person making such payment" suggests the seller may not be primary beneficiary.
6. Ontario presentation under IFRS (Park Lawn is silent on FBCSA) and Arbor Memorial (private).
7. FTC Funeral Rule itemization (16 CFR 453) and its effect on performance-obligation granularity.
8. IL, PA, QC and BC trusting rules.
9. ASU 2021-08 mechanics for acquired preneed backlog (re-fetch the primary source).
10. What explains SCI's 14,559K gap between preneed trust investments and receipts held in trust, and its 17,106K gap between perpetual-care investments and corpus.
11. Whether FDC should model insurance-funded preneed growth-above-price as revenue or refund, by state.
