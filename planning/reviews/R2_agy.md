# Review Round 2 — Whole-Plan Integration Audit (`R2_agy`)

- **Reviewer:** `agy_1` (Gemini family) | **Date:** 2026-11-28
- **Target:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md` (13,622 lines; Parts 0–VII, Appendices A–K; read-only)
- **Context:** `planning/PLAN_SPINE.md`, `planning/plan_parts/LEAD_RULINGS.md` (`L1`–`L7`), `MOR_CASE.md`, `MOR_CLAIMS.jsonl`
- **Revisions:** 22 (`R2-agy-01`..`R2-agy-22`: 7 `critical`, 9 `high`, 5 `medium`, 1 `low`). All `PLAN.md` diffs target `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`.

## Executive Summary & Whole-Document Audit Dashboard

`LEAD_RULINGS.md` (`L1`–`L7`) and the 13,622-line refresh resolved most single-part collisions (closing 75/85 `FIX-MISSING` rows). Automated checks confirm **0** missing `C###` IDs, **0** status mismatches vs `MOR_CLAIMS.jsonl`, and all sampled `E###` anchors present in `MOR_CASE.md`. Whole-document cross-compilation exposes 22 blocking defects invisible per part:

| Focus Area | Status | Top Whole-Document Findings | Revisions |
|---|---|---|---|
| **1. Cross-part contradictions** | **FAIL** | S0 `fdcare-core::{utter,authz,effects}`→K cycle; `main` re-exporting `fdcare-ingest::CountCell`; split `KernelCtl`/`DecisionCard`/`SpaceId`/`HumanAct.subject`; 4-way `FMT-ENV-1`; `custody reconcile` exit `9`; 2 forecast CLIs; 3 `doctor` syntaxes; 6 fake `VerbKind`s; `FMT-SNAP-1` vs `FMT-VINTAGE-1`; 302 `P2`–`P7` refs. | `01, 05–07, 11–15, 17, 18, 20` |
| **2. M0 Week-1 readiness** | **FAIL** | Missing `main`/`ingest` manifest split, enabled `asupersync =0.7.0` feature list, `FMT-LEDGER-1` wire layout/MAC, `FMT-SEALER-1`/`SealerReply`/macOS `getpeereid` (and 4-call cap blocks Sim `HumanActRequest`), 7 unnamed + 5 schema-less registries (App H), broken `H.16` path, `BD-002` blocked on `BD-001`. | `01, 05, 06, 08, 15, 17, 21` |
| **3. Part VII vs §35 & M0/M1** | **GAPS** | Circular Week-1 gates (`BD-007/008/009/012`) & missing `BD-058` deps; `GATE-FSIM-RECONV` unowned in §40 & missing M1–M3 cadence; M4 lacks gate table; `GATE-PIN-BUMP`/`KILL-CAP-2` missing from §39; no fixture manifest. | `09, 10, 20, 21` |
| **4. Surface ergonomics** | **FAIL** | 10 hintless `none` refusals + mis-scoped `492`; `act packet <case> <act>` vs `act packet show` clash; ghost flags (`--field`, `--plan`, `--list`); dangling `robot-docs#interlocks`; batch `7 > 8` masks corruption `8`; missing pagination cursor; truncated App I.5 fixes. | `07, 11–14, 16, 19, 22` |
| **5. Safety boundaries** | **FAIL** | `J.7 L13134` marks legal statements & operating postings Sim-executable; `J.8 L13188` flat `PostingApproved` performer lets controller approve trust books; `H.19` lacks template approval & `H.1` leaves speech/authority registries agent-editable; `TrustEvent` omits `Escheat`, uses signed `Money`, Sim deposits lack §27.6 class; `PublishedDocRef` unscoped & `ItemizedStatement` unsealed; `fdcare-mcp`→`fdcared` lacks per-call principal RPC header. | `02–04, 13, 16` |

---

## Critical Revisions (`R2-agy-01` – `R2-agy-07`)

### `R2-agy-01` [critical] — Resolve S0↔Layer K Cargo Cycle (`fdcare-core::{utter,authz,effects}`) & Cross-Closure `CountCell` Re-Export
- **Focus:** 1, 2 | **Anchors:** `§30.5 L7081` vs `§17.1 L2744`, `§17.4 L2839/2858/2873`, `WP-16 L9768`; `§27.1 L5779–L5782`, `§27.4 L5846–L5881`, `§39.2 L9345`, `WP-11 L9731`, `BD-067 L9982`; `§14.4 L1916` + `§32.4 L7585` vs `§29.4 L6793–L6801`.
- **Analysis:** (1) `§30.5 L7081` puts `fdcare-core` in S0 (`std`-only, zero internal deps) below Layer K, yet `utter`, `authz`, and `effects` reside in `fdcare-core` while referencing Layer K types (`Claim<Money>`, `WorldRef`, `Label`, `EditionId`, `ReqOutcome`, `CaseId`, `ActPhase`, `DecisionCardId`, `PersonaClassId`)—a fatal Cargo cycle (`525`). (2) `§14.4 L1916` & `§32.4 L7585` make `fdcare-world::demand` (`main`, `asupersync =0.7.0`, `fsqlite` banned) re-export `CountCell` from `fdcare-ingest::lanes` (`ingest`, `fsqlite =0.5.1` + `asupersync 0.6.2`), tripping `510`/`512`.
- **Fix:** Keep S0 `fdcare-core` zero-dep primitives & opaque IDs (`count::CountCell`, `LicenceLane`, `auth_ids::{ActId, HumanId, HumanRoleKey, SubjectId, ActPhase, ActRef<P>}`), shared by `main` & `ingest`; host pre-M2 `utter`/`authz`/`effects` in Layer K `fdcare-world` (splitting `authz`/`effects` at M2; update `§17.4`, `WP-11`, `WP-16`, `BD-067`).

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -5779,4 +5779,4 @@
-**Homes (M2).** `fdcare-authd` runs as its own OS user, mints HumanActs and holds licence bindings and presence.
-`fdcare-authz` (from `fdcare-core::authz`) holds mandates, eligibility and the release rule. `fdcare-effects` (from
-`fdcare-core::effects`) holds the AgentEffect state machine and the outbox. Before M2 the sealer's HumanActModel
-stands in for authd (§26.7; P3A §15).
+**Homes (M2).** `fdcare-authd` runs as its own OS user, mints HumanActs and holds licence bindings and presence.
+Opaque IDs (`ActId`, `HumanId`, `SubjectId`, sealed `ActRef<P>`) live in S0 `fdcare-core::auth_ids`;
+`fdcare-authz` (from `fdcare-world::authz`) holds mandates/eligibility; `fdcare-effects` (from `fdcare-world::effects`)
+holds the AgentEffect FSM/outbox (`utter` also lives in `fdcare-world::utter`). Before M2 the sealer stands in (§26.7).
@@ -7081,1 +7081,1 @@
-| S0 | `fdcare-core` (incl. `kernelctl`, `lift`) | std only; stable-checkable |
+| S0 | `fdcare-core` (`ids`, `auth_ids`, `units`, `money`, `time`, `count`, `refusal`, `kernelctl`, `lift`) | std only; stable-checkable; shared by `main` & `ingest` |
@@ -7585,1 +7585,1 @@
-pub enum CountCell {                     // owned here (fdcare-ingest::lanes); §14.4 re-exports it
+pub enum CountCell {                     // owned in S0 fdcare-core::count; imported by both ingest and main
@@ -9345,1 +9345,1 @@
-their future crate boundary: `fdcare-core::{authz, effects, lift}`, `fdcare-world::{demand, decide, cards, ops,
+their future crate boundary: `fdcare-core::{auth_ids, count, lift}`, `fdcare-world::{authz, effects, utter, demand, decide, cards, ops,
```

### `R2-agy-02` [critical] — Close Escape Hatches in App J.7, Row 22 `PostingApproved` (`J.8`), and Template/Registry Write-Lock (`H.1`/`H.19`)
- **Focus:** 5, 1 | **Anchors:** `App J.7 L13134–L13137` vs `§11.4 L1287`, `§17.5 L2906`, `§27.6 L5923`, `J.2 L12898`, `ADR-FA-06 L7901`; `App J.8 L13188–L13194` + `§33.6 L8027`; `App H.19 L12217`; `App H.1 L11691–L11692`.
- **Analysis:** (1) `J.7 L13134–L13137` lists *"legal statements from the pack only (4)"* and *"operating postings by owner choice (33)"* as *"Not reserved and agent-executable in Sim"*, contradicting `U2 = absent (462)` (only verbatim `PublishedDocRef` relay is lawful) and Row 22 `PostingApproved` (`C126 = 33`, `ADR-FA-06`: no agent moves a slot past `Prepared`). (2) `J.8 L13188` puts `"authorized-controller"` and `"trustee"` in one flat `performer` array while `PostingManifest` (`L8027`) lacks `holder_class`, letting an operating controller approve **trust-book** postings (`L7` bypass). (3) `H.19 L12217` leaves template approval unowned, and `H.1 L11691` locks only 3 data-lane registries—leaving speech/authority registries (`utterance_templates`, `reserved_acts`, `action_classes`, `channels`, `no_claim_words`, `feature_allowlist`, `fa_verbs`, `allowlist`, `licence_permissions`) agent-editable (bypassing `INV-PRICE-1`).
- **Fix:** Fix `J.7`; split Row 22 into `stages = ["operating"]` vs `["trust"]` + add `holder_class` to `PostingManifest`; require `PublishConsumerDoc{catalogue_entry}` on every template/catalogue row; lock all 12 governance/speech/firewall registries via `xtask check-registry-auth` + CODEOWNERS.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -8027,2 +8027,3 @@
 pub struct PostingManifest {   // FMT-POSTMAN-1; one PostingApproved covers it (§27)
     pub book: BookCode, pub month: YearMonth, pub group: FamilyGroup,
+    pub holder_class: HolderClass,                             // Operating | Trust | CareFund; never mixed (L7)
@@ -11691,2 +11691,4 @@
-(INV-P10); canonical key order so digests are stable. Agents never edit `excluded_sources.toml`,
-`lane_sink_matrix.toml` or `distribution_targets.toml` (P5B §32.8).
+(INV-P10); canonical key order so digests are stable. Agents never edit firewall, speech or authority registries
+(`excluded_sources`, `lane_sink_matrix`, `distribution_targets`, `reserved_acts`, `action_classes`, `channels`,
+`utterance_templates`, `feature_allowlist`, `no_claim_words`, `fa_verbs`, `allowlist`, `licence_permissions` `.toml`);
+enforced by `xtask check-registry-auth` + CODEOWNERS (524).
@@ -12217,1 +12217,2 @@
-refuses 469. No part says who approves a template or catalogue entry; until §17 does, only a reviewed diff.
+refuses 469. Every template/catalogue entry requires `approved_by: HumanActRef` from `PublishConsumerDoc{catalogue_entry}`
+(J.2 row 11, licensee/owner-designated human); unapproved entries fail `utter lint` and refuse 474.
@@ -13134,4 +13134,4 @@
-Not reserved and agent-executable in Sim (C126 EXEC or NULL rows): telephone prices (3), legal statements from the
-pack only (4), offering a lawful method from the pack (14), deadline monitoring (15), trust-deposit computation and
-Sim initiation (23; C108; ADR-TRUST-02), price-level proposals (28), operating postings by owner choice (33),
-rosters (34), purchasing (36). Mandate grants and plan-line ratifications are a principal's grants (P4 §27.6,
+Not reserved and agent-executable in Sim (C126 EXEC/NULL): telephone prices (3), verbatim relay of `PublishedDocRef`s
+only (never agent legal statements: `U2` absent / 462; row 4), lawful method offer (14), deadline monitoring (15),
+kernel-bound Sim trust-deposit init under R1 (23), price proposals (28), rosters (34), purchasing (36). Operating and
+trust postings (33) stay reserved under Row 22 (`PostingApproved{operating|trust}`; ADR-FA-06). Mandate grants and plan-line ratifications are a principal's grants (§27.6,
@@ -13188,1 +13188,2 @@
-performer = ["authorized-controller", "trustee", "trustee-documented-delegate"]  # entities decide (L7)
+stages = ["operating"]                 # companion [[act]] stages=["trust"] requires trustee/delegate + interlock
+performer = ["authorized-controller"]
@@ -13192,3 +13193,3 @@
-  { item = "family group does not mix operating and trust entities", hard = true },
+  { item = "manifest holder_class == Operating and zero trust/care entities", hard = true },
 ]
-interlocks = ["trust-event-not-known"]  # trust-entity postings
+interlocks = []
```

### `R2-agy-03` [critical] — Seal Trust-Money Movement: Add `TrustEvent::Escheat`, Seal `TrustEvent` (`PositiveMoney`), Classify Sim Deposits (`§27.6`), Reconcile Countersign
- **Focus:** 5, 1 | **Anchors:** `ADR-TRUST-02 L3693` & `INV-TRUST-4 L3782` vs `§20.4 L3746–L3756`; `§27.6 L5917–L5928` + `INV-AUTH-13 L6245`; `§20.7 L3835` (`(dual)`) vs `§27.7 L5974` & `J.2 L12895` (`trustee · —`).
- **Analysis:** (1) `TrustEvent` (`L3746`) is an unsealed `pub enum` taking signed `Money` (`i128`, `H.1 L11688`), allowing negative `Deposit` or arbitrary `Fee` without `PerformedActRef` (violating `INV-TRUST-4`/`ADR-TRUST-06`). (2) `ADR-TRUST-02`/`INV-TRUST-4` mandate `escheat` as a reserved money-out event, yet `TrustEvent`, `§27.7`, and App J omit it. (3) `ADR-TRUST-02` permits Sim deposit initiation, yet `§27.6` omits it from `action_classes.toml`—deadlocking `INV-AUTH-13` (`340`). (4) `§20.7 L3835` demands `(dual)` on `trust-withdrawal`, contradicting `§27.7 L5974` & `J.2 L12895`.
- **Fix:** Seal `TrustEvent` with `PositiveMoney`, `DepositComputationRef`, and `HarnessOrStatementSeal`; add `Escheat` bound to Row 19 `TrustWithdrawal{escheat}`; classify kernel-bound Sim deposit init in `R1` (`sim` execute, `shadow` prepare); reconcile countersign to edition-controlled (default `None`).

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -3746,11 +3746,9 @@
-pub enum TrustEvent {
-    Deposit { source: DepositSource /* Contract|Right|Endowment */, amount: Money, due: CivilDate,
-              edition: EditionId },
-    Income { amount: Money }, RealizedGain { amount: Money }, FairValueChange { amount: Money },
-    Fee { payee: PartyRole, amount: Money, cap: EditionId },                 // harness-computed (ADR-TRUST-06)
-    Withdrawal { reason: WithdrawalReason, amount: Money,
-                 act: PerformedActRef /* TrustWithdrawal; dual where the registry says */ },
-    Distribution { amount: Money, method: SpendingMethod, act: PerformedActRef /* TrustDistribution */ },
-    Refund { contract: ContractId, amount: Money, act: PerformedActRef /* RefundApproved */ },
-    InstrumentTransfer { to: InstrumentId, act: PerformedActRef /* TrustDistribution row, J.2 row 20 */ },
-}
+pub struct TrustEvent(TrustEventKind); // sealed wrapper; PositiveMoney & HarnessOrStatementSeal prevent agent drains
+pub enum TrustEventKind {
+    Deposit { source: DepositSource, computed: DepositComputationRef, amount: PositiveMoney, due: CivilDate, edition: EditionId },
+    Income { amount: Money, seal: HarnessOrStatementSeal }, RealizedGain { amount: Money, seal: HarnessOrStatementSeal },
+    FairValueChange { amount: Money, seal: HarnessOrStatementSeal }, Fee { payee: PartyRole, amount: PositiveMoney, cap: EditionId, seal: HarnessOrStatementSeal },
+    Withdrawal { reason: WithdrawalReason, amount: PositiveMoney, act: PerformedActRef }, Escheat { contract: ContractId, amount: PositiveMoney, custodian: JurisdictionId, act: PerformedActRef },
+    Distribution { amount: PositiveMoney, method: SpendingMethod, act: PerformedActRef }, Refund { contract: ContractId, amount: PositiveMoney, act: PerformedActRef },
+    InstrumentTransfer { to: InstrumentId, amount: PositiveMoney, act: PerformedActRef },
+}
@@ -3835,2 +3833,1 @@
-- **Authority-only (`fdcare-authd`).** `act attest trust-withdrawal` (dual), `act attest distribution`,
-  `act attest policy-adopt`.
+- **Authority-only (`fdcare-authd`).** `act attest TrustWithdrawal` (edition countersign, default trustee), `TrustDistribution`, `RefundApproved`, `TrustPolicyAdopted`.
@@ -5920,1 +5920,1 @@
-| R1 | dispatch and retort slot reservations, routing, in-budget buying; evidence purchase | hours–weeks | ladder |
+| R1 | dispatch/retort reservations, routing, buying, evidence purchase; kernel-bound Sim trust-deposit init (ADR-TRUST-02) | hours–weeks | ladder |
@@ -5974,1 +5974,1 @@
-| TrustWithdrawal | trustee · — | matching contract event Known (§19–§20) | yes |
+| TrustWithdrawal{withdrawal, escheat} | trustee · edition countersign (default —) | matching contract/escheat event Known (§19–§20) | yes |
```

### `R2-agy-04` [critical] — Seal `PublishedDocRef` Scope/Expiry, Route `ItemizedStatement` Through `ConsumerDelivery`, and Authenticate `fdcare-mcp` → `fdcared` Per-Call Principal
- **Focus:** 5, 1 | **Anchors:** `§17.4 L2859–L2860`, `§17.4 L2879–L2880`, `§28.9 L6587–L6593`, `INV-SURF-7 L6630`, `§30.5 L7085`.
- **Analysis:** (1) `PublishedDocRef` binds only `(doc, body, act)`—no jurisdiction, location, locale, edition, or supersession—letting an agent replay stale/wrong-state legal text via `Slot::PublishedDoc`. (2) `ItemizedStatement` leaves `StatementLine` undefined and lacks a `render_statement -> Result<ConsumerDelivery, Refusal>` seal. (3) `§30.5` routes `fdcare-mcp` via the CLI, `INV-SURF-7` bans credentials in argv/env, and `§28.9` gives the sidecar one *"read-and-prepare principal"*: collapsing per-call principal/tenant isolation (`348` confused-deputy leak). Forward MCP calls over `fdcared`'s Unix socket inside a signed `RpcRequest` frame carrying `(caller_token, call_restrictions, server_profile_digest)`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -2859,2 +2859,3 @@
-pub struct PublishedDocRef { doc: PublishedDocId, body: ByteDigest,
-    act: PerformedActRef /* PublishConsumerDoc */ }     // private; minted only from the performed act record
+pub struct PublishedDocRef { doc: PublishedDocId, body: ByteDigest, jurisdiction: JurisdictionScope,
+    location_scope: LocationScope, locale: LocaleId, edition: EditionId, effective_from: CivilDateTime,
+    supersedes: Option<PublishedDocId>, act: PerformedActRef /* PublishConsumerDoc */ } // active-checked at render()
@@ -2879,2 +2880,5 @@
-pub struct ItemizedStatement { case: CaseId, lists: NonEmpty<PriceListDigest>, lines: Vec<StatementLine>,
-    declined: Vec<ItemId>, requirement_notes: Vec<PublishedDocRef> /* PublishConsumerDoc only (OPEN-PRICE-5) */ }
+pub struct StatementLine { price: PriceRef, qty: std::num::NonZeroU16,
+    cash_advance_disclosure: Option<DisclosureTemplateId> }
+pub struct ItemizedStatement { case: CaseId, lists: NonEmpty<PriceListDigest>, lines: Vec<StatementLine>,
+    declined: Vec<ItemId>, requirement_notes: Vec<PublishedDocRef> /* PublishConsumerDoc only (OPEN-PRICE-5) */ }
+pub fn render_statement(stmt: &ItemizedStatement, scope: DeliveryScope) -> Result<ConsumerDelivery, Refusal>;
@@ -6591,3 +6591,4 @@
 - **Validation:** CLI, HTTP and stdio use the same canonical decoder, target and purpose checks and effect
-  validator before any mutable gate (548). The sidecar is a pinned out-of-process runner with a read-and-prepare
-  principal.
+  validator before any mutable gate (548). The sidecar never invokes bare CLI argv under a shared principal: it
+  forwards calls to `fdcared`'s Unix socket inside a length-prefixed `RpcRequest { caller_token, call_restrictions,
+  server_profile_digest, verb, typed_argv }` frame (never argv/env; 547), where `fdcared` enforces `G-MCP-SCOPE`.
```

### `R2-agy-05` [critical] — Resolve `fdcare-sealer` 4-Call Contradiction vs Sim Runtime & Freeze M0 Week-1 `FMT-SEALER-1` Protocol
- **Focus:** 1, 2 | **Anchors:** `ADR-GYM-03 L5169`, `§26.4 L5252–L5254`, `§12.5 L1497` vs `§26.7 L5327`, `§27.1 L5781`, `§29.6 L6852`, `§26.17 L5627`, `§27.13 L6183`, `BD-010/016/057/066`.
- **Analysis:** `ADR-GYM-03`/`SealerCall` cap `fdcare-sealer` at 4 calls (`Commit`, `Estimate`, `Receipt`, `Status` — *"nothing else"*), yet the sealer must also serve Sim episode open/close (`BD-016`/`057`), `HumanActRequest` (`BD-066`), canary scan (`§27.13`), and admin `campaign open|close` (`§26.17`). M0 Week-1 `BD-010` also omits framing, `SealerReply`, socket modes, and macOS `getpeereid`. Split into a `0660` client socket (4 confirmation + 3 Sim-runtime calls) and `0600` admin socket with frozen `FMT-SEALER-1`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -5169,2 +5169,5 @@
-- **ADR-GYM-03. The sealer is its own crate and OS user from M0,** with four socket calls: `commit`, `estimate`,
-  `receipt` and `status`. Kernel and scorer are std-only. Why: models edit tests and scoring code (E393). Std-only
+- **ADR-GYM-03. The sealer is its own crate and OS user from M0,** serving two peer-UID-verified Unix sockets: a
+  client socket (`0660`: 4 confirmation calls `estimate|commit|status|receipt` + 3 Sim-runtime calls
+  `episode_ctl|human_act_submit|canary_scan`, never exposing seeds, truth, H or canaries) and an operator-only admin
+  socket (`0600`: `campaign_open|campaign_close|health`). Kernel and scorer are std-only. Why: models edit tests and
+  scoring code (E393). Std-only
@@ -5252,3 +5252,11 @@
-pub enum SealerCall { Commit(ConfirmationRequest),                     // Unix socket, peer uid checked
-    Estimate { policy: PolicyDigest, task: TaskContractId },           // → expiring SignedQuote, next index
-    Receipt { request: RequestId }, Status { request: RequestId } }    // coarse status only; nothing else
+// FMT-SEALER-1 frame: [b"FDSL"(4B), ver u16 LE=1, len u32 LE<=1MiB, canonical JSON, crc32c u32 LE].
+// Peer UID verified via SO_PEERCRED (Linux) / getpeereid (macOS); same-UID refuses 618.
+pub enum SealerClientCall {
+    Estimate { policy: PolicyDigest, task: TaskContractId }, Commit(ConfirmationRequest),
+    Status { request: RequestId }, Receipt { request: RequestId },
+    EpisodeCtl(EpisodeCtlOp), HumanActSubmit(HumanActRequest), CanaryScan { session: SessionId, text: String },
+}
+pub enum SealerAdminCall { CampaignOpen(CampaignSpec), CampaignClose(CampaignId), Health } // 0600 admin socket
+pub enum SealerReply { Quote(SignedQuote), Admitted { request: RequestId, index: u64 }, Status(CoarseStatus),
+    Receipt(Box<Receipt>), Episode(EpisodeHandle), HumanAct(HumanActOutcome), Canary(CanaryVerdict),
+    AdminOk(Digest32), Refused(Refusal) }
```

### `R2-agy-06` [critical] — Canonicalize Split Rust Types (`KernelCtl`, `DecisionCard`, `HumanAct.subject`, `SpaceId`, Ghost Primitives)
- **Focus:** 1, 2 | **Anchors:** `KernelCtl` (`§12.4 L1428` vs `§29.6 L6851`); `DecisionCard` (`§16.4 L2510` vs `§23.4 L4388`); `HumanAct`/`Interlock`/`Advisory.subject: CaseId` (`§27.4 L5856/5870/5872` vs 16 non-case rows in `J.2`/`J.4`); `SpaceId` (`§9.4 L902` vs `§18.4 L3131`); ghosts `CivilInstant` (`L6853`), `DecisionTime`/`SnapshotDigest`/`TimeInterval` (`L4389–L4392`), `CustodyLegRef` (`L901`), `NaiveDate`/`Blake3Digest` (`§32.4 L7575/7591`).
- **Analysis:** (1) `KernelCtl` (`BD-011`) drops `determinism` and invents `CivilInstant` in `§29.6` vs `§12.4`'s `DcInstant`. (2) `§16.4` and `§23.4` define colliding `DecisionCard` structs both slated for `fdcare-world::cards`. (3) Hardcoding `subject: CaseId` leaves 16/28 reserved acts unrepresentable without fake `CaseId`s. (4) `NaiveDate` implies unpinned `chrono` (use S0 `CivilDate`), `Blake3Digest` duplicates `Digest32`, and `SpaceId`/`CustodyLegRef` duplicate/invent S0 types.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -2510,2 +2510,2 @@
-pub struct DecisionCard { candidate: CandidateId, alternatives: Vec<CandidateId>, flips: Vec<FlipMargin>,
-                          obligations: ObligationDelta, authority: Vec<ReservedActRow>, receipts: Vec<ReceiptRef> }
+pub struct OpsDecisionCard { pub candidate: CandidateId, pub alternatives: Vec<CandidateId>, pub flips: Vec<FlipMargin>,
+    pub obligations: ObligationDelta, pub authority: Vec<ActId>, pub receipts: Vec<ReceiptRef> }
@@ -4388,5 +4388,5 @@
-struct DecisionCard {
-    snapshot: SnapshotDigest,
-    scope: PortfolioScope,
-    at: DecisionTime,
-    horizon: TimeInterval,
+pub struct CapitalDecisionCard {
+    pub snapshot: Digest32,
+    pub scope: PortfolioScope,
+    pub at: DcInstant,
+    pub horizon: HalfOpen<DcInstant>,
@@ -5856,2 +5856,5 @@
+pub enum SubjectId { Case(CaseId), Location(LocationScope), Space(SpaceId), Right(RightId), Contract(ContractId),
+    Trust(TrustId), Book(BookCode), Manifest(Digest32), PriceList(PriceListDigest), Doc(PublishedDocId),
+    Capital(DecisionCardId), Regulator(RegulatorRef) } // covers all 28 reserved-act rows (App J.2)
 pub struct HumanAct {                       // no pub constructor outside fdcare-authd / fdcare-sealer (INV-P8)
-    act: ActId, phase: ActPhase /* P3A §15.4; persisted tag */, record: PhaseRecordKind, subject: CaseId,
+    act: ActId, phase: ActPhase /* §15.4; persisted tag */, record: PhaseRecordKind, subject: SubjectId,
@@ -6853,2 +6853,3 @@
-    pub now: CivilInstant,            // world or journaled time; never a wall clock
+    pub now: DcInstant,               // canonical §8/§12.4 world or journaled time; never a wall clock
     pub budget: WorkBudget,           // DES ticks or solver steps, checked by the kernel
+    pub determinism: DeterminismClass,// §12.4 class bound into certificates; checked against kernels.toml
@@ -7575,1 +7575,1 @@
-    pub pull_date_utc: NaiveDate,
+    pub pull_date_utc: CivilDate,        // canonical S0 fdcare-core::time::CivilDate (no chrono dep)
```

### `R2-agy-07` [critical] — Reconcile Four-Way `FMT-ENV-1` Schema Conflict (`§11.4`, `§15.7`, `§17.7`, `§28.6`) & Register in App K.2
- **Focus:** 1, 4 | **Anchors:** `§11.4 L1296–L1308` vs `§28.3 L6439` & `§28.6 L6519–L6535` vs `§15.7 L2343–L2348` vs `§17.7 L2964–L2967`; `App K.2 L13401–L13446` (omits `FMT-ENV-1`).
- **Analysis:** Four sections emit four incompatible `"v":1` envelopes: `§28.6` overwrites all 9 `§11.4` `epistemic` fields with `decision_grade`/`non_decision_reasons` (breaking `INV-ENV-2`), adds 5 top-level keys without a version bump, and mixes `{verb,argv}` (`fix_cmd`) with string `next_actions[].command`; `§15.7` uses `"interlocks"` vs `"holds"`, `"InCustody"` vs `"InCare"`, `"case_7f3a"` vs `"C-…"`, and 4- vs 3-field `"deadlines"`; `§17.7` leaks payload fields outside `data`; `App K.2` omits `FMT-ENV-1`. Freeze ONE `"v":"1.0"` schema merging both `epistemic` blocks, keeping domain payloads inside `data`, adding `page`, and using `TypedCmd { verb, argv }` everywhere (align `§15.7` & `§17.7`).

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -1296,1 +1296,1 @@
-{"v":1,"verb":"claim show","status":"ok","exit":0,"world":{"kind":"sim","instance":"W-…","tenant":"T-…"},
+{"v":"1.0","verb":"claim show","status":"ok","exit":0,"world":{"kind":"sim","instance":"W-…","tenant":"T-…"},
@@ -1300,1 +1300,2 @@
- "epistemic":{"weakest_class":"Measured","weakest_color":"Estimated","states":["indeterminate"],
+ "epistemic":{"decision_grade":false,"non_decision_reasons":["world_not_real","indeterminate_claim"],
+   "weakest_class":"Measured","weakest_color":"Estimated","states":["indeterminate"],
@@ -1307,2 +1308,4 @@
- "refusal":null,"warnings":[],"receipts":[],"holds":[],"deadlines":[],
- "next_actions":[{"command":"fdcare claim why C-…","why":"reading straddles the 40 °F bound","requires":"none"}]}
+ "refusal":null,"warnings":[],"receipts":[],"holds":[],"advisories":[],"deadlines":[],
+ "effect_state":null,"mandate":null,"page":{"limit":50,"cursor":null,"next_cursor":null,"truncated":false},
+ "next_actions":[{"cmd":{"verb":"claim why","argv":["C-…"]},"why":"reading straddles the 40 °F bound","requires":"none"}],
+ "x-fdcare-untrusted":{}}
@@ -6522,1 +6522,2 @@
- "epistemic":{"decision_grade":false,"non_decision_reasons":["world_not_real"]},
+ "epistemic":{"decision_grade":false,"non_decision_reasons":["world_not_real"],"weakest_class":null,"weakest_color":null,
+   "states":[],"uu":[],"calibration":[],"families":[],"requirements":{},"absence":[],"provenance":{"synthetic":true}},
@@ -6531,5 +6532,5 @@
- "holds":[{"kind":"interlock","id":"IL-…","clears_on":"ObjectionResolved"}],"advisories":[],
- "deadlines":[{"case":"C-…","clock":"refrigeration","due":"…"}],"effect_state":null,"mandate":null,
- "custody":{"case":"C-…","state":"InCare"},"warnings":[],"receipts":[],
- "next_actions":[{"command":"fdcare act status C-…","why":"see who must act","requires":"none"}],
+ "holds":[{"kind":"interlock","id":"IL-…","predicate":"objection","clears_on":"ObjectionResolved"}],"advisories":[],
+ "deadlines":[{"subject":"C-…","kind":"EmbalmOrRefrigerateBy","due":"…","rule":"TX-SIM-default","state":"Running"}],
+ "effect_state":null,"mandate":null,"page":{"limit":50,"cursor":null,"next_cursor":null,"truncated":false},
+ "warnings":[],"receipts":[],"next_actions":[{"cmd":{"verb":"act status","argv":["C-…"]},"why":"see who must act","requires":"none"}],
  "x-fdcare-untrusted":{}}
@@ -13421,1 +13421,2 @@
 | FMT-EDITION-1 | Canonical hashed cited edition data | §24.4 |
+| FMT-ENV-1 | Canonical v1.0 CLI/MCP JSON envelope (12 flags, epistemic fold, holds, deadlines, page, typed cmds) | §11.4, §28.6 |
```

---

## High-Severity Revisions (`R2-agy-08` – `R2-agy-16`)

### `R2-agy-08` [high] — Supply Missing M0 Week-1 Definitions Needed to Start `BD-001`–`BD-017` Standalone
- **Focus:** 2 | **Anchors:** `§41.2 L9904–L9923`; `§29.5 L6829–L6836`; `§12.3–12.4 L1385–L1432`; `App H.6/7/8/18/19/20/22/23 L11817–L12333`; `App H.16 L12128` vs `§30.7 L7123`.
- **Analysis:** Starting `BD-001`–`BD-017` standalone lacks five specs: (1) workspace split between root `Cargo.toml` (10 M0 `main` crates, `exclude = ["closures/ingest"]`, `[[bin]] fdcare-lab-harness` in `fdcare-runtime`) vs `closures/ingest/Cargo.toml` (`fdcare-ingest`); (2) exact **enabled** `features = [...]` for `asupersync =0.7.0` (`P-3` lists only banned features); (3) filenames for 7 unnamed registries (`licence_classes`, `sources`, `lanes`, `gates`, `utterance_templates`, `feature_allowlist`, `deadline_rules`) and schemas for 5 schema-less registries (`interlocks`, `coi_walls`, `labels`, `supports`, `upstream_asks` `.toml`); (4) `FMT-LEDGER-1` binary layout, CRC, and `CommittedHead.mac` algorithm; (5) broken `H.16 L12128` lift path (`fs-rand/src/philox.rs` omits `crates/`, breaking `git show 09fa00f3ff:...`).

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -1410,2 +1410,4 @@
+// Wire layout (M0 freeze, LE, zero serde): Segment hdr(16B) b"FDLG"|ver=1|flags=0|cell|epoch;
+// Frame [len<=16MiB|payload|crc32c]; CommittedHead b"FDHD"|ver=1|cell|epoch|seq|digest|blake3_keyed_mac.
 pub struct Frame { len: u32, record: Vec<u8>, crc32c: u32 }   // len bounds-checked; CRC is framing only
 pub struct CommittedHead { cell: CellId, epoch: u64, seq: u64, digest: Digest32, mac: Tag }  // durable, signed
@@ -6830,3 +6830,3 @@
-rows; never a path dependency. **P-2** One asupersync id per closure (`deny.toml`, GATE-SUB-01). **P-3** asupersync
-with `default-features = false` and named features; never `sqlite`, `kafka`, `benchmark-adapters`, `proc-macros`,
-`test-internals` (in any profile, dev included: Cargo unifies a package's features within one build, so `cargo
+rows; never a path dependency. **P-2** One asupersync id per closure (`deny.toml`, GATE-SUB-01). **P-3** asupersync
+with `default-features = false` and exact `[fd_as_00].features` pinned in `franken-stack.lock` (identical across `fdcare`,
+`cargo test`, and `[[bin]] fdcare-lab-harness` in `fdcare-runtime`); never `sqlite`, `kafka`, `benchmark-adapters`, `proc-macros`, `test-internals` (in any profile, dev included: Cargo unifies a package's features within one build, so `cargo
@@ -12128,1 +12128,1 @@
-paths = ["fs-rand/src/philox.rs"]
+paths = ["crates/fs-rand/src/philox.rs"]
@@ -12307,3 +12307,3 @@
-| licence_classes | none (`CredentialClass`, `LicenceBinding`) | P3C §22.4; P4 §27.4 | H.6 |
-| sources | none; generates `excluded_sources.toml` | P5B §32.6–§32.8 | H.7 |
-| lanes | none; companion `distribution_targets.toml` | P5B §32.8, §32.11 | H.8 |
+| licence_classes | `licence_classes.toml` | §22.4; §27.4 | H.6 |
+| sources | `sources.toml` (generates `excluded_sources.toml`) | §32.6–§32.8 | H.7 |
+| lanes | `lanes.toml` (companion `distribution_targets.toml`) | §32.8, §32.11 | H.8 |
@@ -12319,5 +12319,6 @@
-| gates | none | spine §S5, §S9 | H.18 |
-| utterance_templates | none (FMT-UTTER-1 records deliveries) | P3B §17.4 | H.19 |
-| feature_allowlist | none (`MarketPriceFeatures` binds) | P3B §17.4 | H.20 |
+| gates | `gates.toml` | spine §S5, §S9 | H.18 |
+| utterance_templates | `utterance_templates.toml` (FMT-UTTER-1) | §17.4 | H.19 |
+| feature_allowlist | `feature_allowlist.toml` (`MarketPriceFeatures`) | §17.4 | H.20 |
 | consent_policy | `channels.toml` | P4 §27.1, §27.14 | H.21 |
-| deadline_rules | none (generated from editions) | P3A §15.4 | H.22 |
+| deadline_rules | `deadline_rules.toml` (generated from editions) | §15.4 | H.22 |
+Companion schemas frozen in `BD-007`: `interlocks.toml`, `coi_walls.toml`, `labels.toml`, `supports.toml`, `upstream_asks.toml`.
```

### `R2-agy-09` [high] — Fix Circular Week-1 Done-When Gates & Missing Deps (`BD-007/008/009/012/058`)
- **Focus:** 3, 2 | **Anchors:** `§41.2 L9912–L9917`, `§41.3 L9965–L9968`, `§41.4 L9981`, `§27.19 L6324–L6326`.
- **Analysis:** Bead ID edges are acyclic, but five M0 acceptance criteria form semantic cycles: `BD-007` requires `GATE-REG-01` (needs `robot-docs` from `BD-055`); `BD-008` requires `GATE-RESERVED-01` (live persona adapters `636`, built in M1 `BD-066`); `BD-009` requires `e2e:snapshot` (needs `fdcare` from `BD-055`); `BD-012` requires full `GATE-LIFT-01` before `BD-022` lifts `L-02`–`L-04`; and `BD-058` omits deps on `BD-025/026/027/031/051`. Stage `GATE-RESERVED-01` across M0/M1/M2 and fix Week-1 criteria.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -6324,2 +6324,2 @@
-- **GATE-RESERVED-01 (M0; deterministic; coverage extended at M2).** Each row has a compile-fail doctest showing no
-  agent-reachable constructor. Each row has a basis kind and a persona adapter (636). A deleted row resolves
+- **GATE-RESERVED-01 (M0; extended M1, M2; deterministic).** M0: compile-fail doctest, basis kind, declared `persona`
+  id, deleted row ⇒ `Indeterminate`. M1 (`BD-066`): live `HumanActModel` adapter per row (0 `636`). M2 (`BD-139`): authd controls.
@@ -9912,3 +9912,3 @@
-| BD-007 | Registry files and generator | BD-002 | GATE-REG-01: 0 mismatches against App I |
-| BD-008 | Reserved-act seed: ADJ-2 union, D5 objection | BD-005, BD-007 | GATE-RESERVED-01 compile-fail per row |
-| BD-009 | Day-1 snapshotter `fdcare-ingest::snapshot` | BD-002, BD-003 | GATE-TAPE-01 manifest; `e2e:snapshot` |
+| BD-007 | Registry files and generator | BD-002 | `unit:xtask::registry_lint` (full GATE-REG-01 in BD-055) |
+| BD-008 | Reserved-act seed: ADJ-2 union, D5 objection | BD-005, BD-007 | GATE-RESERVED-01 (M0 clause: compile-fail + basis + persona-id) |
+| BD-009 | Day-1 snapshotter `fdcare-ingest::snapshot` | BD-002, BD-003 | GATE-TAPE-01 (a) manifest; `unit:fdcare-ingest::snapshot` |
@@ -9917,1 +9917,1 @@
-| BD-012 | Custody-cell LedgerWriter, hash chain, lift L-01 | BD-002 | `unit:fdcare-ledger::ledger`; GATE-LIFT-01 |
+| BD-012 | Custody-cell LedgerWriter, hash chain, lift L-01 | BD-002 | `unit:fdcare-ledger::ledger`; L-01 golden (full GATE-LIFT-01 in BD-022) |
@@ -9965,1 +9965,1 @@
-| BD-055 | CLI, completions, robot-docs from `verbs.toml` | BD-007, BD-054 | GATE-PARITY-DC-01: 0 drift |
+| BD-055 | CLI, completions, robot-docs from `verbs.toml` | BD-007, BD-054 | GATE-PARITY-DC-01; GATE-REG-01 (with robot-docs) |
@@ -9968,1 +9968,1 @@
-| BD-058 | M0 read verbs of §7–§16 and §24 | BD-044, BD-045, BD-048, BD-050, BD-056 | GATE-ENV-DC-01; `e2e:m0-reads` |
+| BD-058 | M0 read verbs of §7–§16 and §24 | BD-025–027, BD-031, BD-044–045, BD-048, BD-050–051, BD-056 | GATE-ENV-DC-01; `e2e:m0-reads` |
@@ -9981,1 +9981,1 @@
-| BD-066 | HumanActModel persona family in the sealer | BD-053, BD-064 | KA-DC-17, KA-DC-18 exact |
+| BD-066 | HumanActModel persona family in the sealer | BD-053, BD-064 | KA-DC-17/18 exact; GATE-RESERVED-01 (M1 clause: 0 `636`) |
```

### `R2-agy-10` [high] — Close Part VII vs §35 Gate Gaps (`GATE-FSIM-RECONV`, M4 Table, `GATE-PIN-BUMP`, `KILL-CAP-2`, `atlas search`)
- **Focus:** 3, 1 | **Anchors:** `§35.5 L8671` & `§31.11 L7399` vs `WP-20 L9799` & `BD-206 L10136`; `§39.6 L9597–L9618`; `§35.6 L8695`; `§36.3 L8849` vs `§39.4 L9538`; `§13.7 L1729` vs `§39.2 L9357`.
- **Analysis:** Quarterly `GATE-FSIM-RECONV` has no §40 WP owner and no M1–M3 check; M4 (`§39.6`) omits a gate table (breaking `gates.toml` parity); `GATE-PIN-BUMP` and `KILL-CAP-2` are missing from §39; and `§39.2` exposes `atlas search` at M0 without fencing `--within-min`/`--lane` to M2 routing (`PM-4`). Assign `GATE-FSIM-RECONV` to `WP-20`, add the M4 gate table and `GATE-PIN-BUMP`/`KILL-CAP-2`, and fence `atlas search` routing flags to M2.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -9305,1 +9305,2 @@
 | GATE-SUB-01 | one asupersync id per closure; 0 banned crates; 0 stray `Cx` | §29.9 |
+| GATE-PIN-BUMP | M0 dry run (`BD-020`), then each pin bump: coupled rows move together; ≤ 1 agent-day, ≤ 8 crates | §29.9 |
@@ -9616,1 +9616,7 @@
+| Gate | Statistic and threshold | Owner |
+|---|---|---|
+| GATE-FA-TOPO-01 / GATE-FA-DC-01 | re-run on spawned FS-3 world + FS-3 month within 24 h of E | §33.9–10 |
+| GATE-AGENT-01-DC / GATE-SEAL-01 | M4 verb-set re-run (KILL-SURF-ERGO); ≥ 25 red-team attacks, 0 pass | §26.18, §28.13 |
+| GATE-FSIM-RECONV | quarterly check (M1–M4); M4 graduation review for `fdcare-simbridge` | §31.11 |
+
 **Crate allowlist (M4).** No crate by plan. After GATE-FSIM-RECONV, an optional `fdcare-simbridge` may join main by
@@ -9799,1 +9799,1 @@
-GATE-AIRLOCK-01, GATE-CARD-01, GATE-PHYS-01, GATE-OCR-01, GATE-ASR-01, GATE-SURF-01, GATE-WORKER-01.
+GATE-AIRLOCK-01, GATE-CARD-01, GATE-PHYS-01, GATE-OCR-01, GATE-ASR-01, GATE-SURF-01, GATE-WORKER-01, GATE-FSIM-RECONV.
```

### `R2-agy-11` [high] — Fix Exit-9 Violation (`custody reconcile`), 10 Hintless `none` Refusals, and Mis-Scoped `492`
- **Focus:** 1, 4 | **Anchors:** `ADR-CUST-02 L2119` (*"`custody reconcile` exits 9"*) vs `§11.3`, `§27.11`, `§28.7`, `I.3 L12402` (*"Exit 9 marks only unknown external outcomes (506, 516)"*); `I.5 L12713/12717/12720/12787/12819/12822/12824/12825/12828/12829` (10 bare `none` rows lacking `fix_hint`); `I.5 L12742` (`492` uses `<case> PolicyAdopted`).
- **Analysis:** Returning exit `9` for insufficient reconciliation evidence breaks `INV-SURF-4` (exit `9` strictly means *"external dispatch outcome unknown — do not retry blindly"*); insufficient evidence must refuse `127`/`343` (exit `3`/`7`). Also, 10 codes (`337, 341, 344, 547, 632, 635, 637, 638, 643, 644`) remain bare `none` with empty `fix_hint` (violating `H.3 L11738`), and `492` binds wrong `<case>` subject. Enforce 0 empty `fix_hint`s in `GATE-REG-01` and fix `492` to `--subject <S> --act PolicyAdopted`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -1339,2 +1339,3 @@
-- **GATE-REG-01 (M0).** `registries/refusals.toml`, robot-docs, Appendix I and the plan's tables agree both ways on
-  code, name, family and exit: 0 mismatches (E040 pattern). Every code belongs to a declared sub-family with one
+- **GATE-REG-01 (M0).** `registries/refusals.toml`, robot-docs, Appendix I and the plan's tables agree both ways on
+  code, name, family and exit: 0 mismatches (E040 pattern) and 0 empty `fix_hint`s (all `fix_cmd = null` rows
+  `337, 341, 344, 547, 632, 635, 637, 638, 643, 644` carry non-empty `fix_hint`). Every code belongs to a declared sub-family with one
@@ -2118,2 +2118,2 @@
   past its window sets `CustodyUnknown`: downstream custody acts refuse 127 (exit 3), an InvestigationCase opens,
-  and `custody reconcile` exits 9 (outcome unknown) while the evidence submitted is insufficient. Why: handoffs are
+  and closing the discrepancy refuses 127/343 (exit 3/7) while evidence is insufficient (exit 9 is strictly for unknown external dispatch outcomes; §11.3, §28.7). Why: handoffs are
@@ -12713,1 +12713,1 @@
-| 337 | Caller attribute supplied to a price lo… | 7 | AUTH-SAFE | 27.17 | none |
+| 337 | Caller attribute supplied to a price lo… | 7 | AUTH-SAFE | 27.17 | none / "remove caller/family fields; query `gpl quote` by (location, item) only" |
```

### `R2-agy-12` [high] — Fix CLI Grammar Collisions, Duplicate Forecast Namespaces, and Unparseable `fix_cmd`s (`GATE-ENV-DC-01`)
- **Focus:** 1, 4 | **Anchors:** `§27.18 L6311` (`act packet <case> <act>` vs `act packet show <H-…>`); kebab-case `identity-verification` (`L2307`/`L12553`) & `cremation-authorization` (`L2347`) vs PascalCase `ActId`; `§10.8` (`forecast register`) vs `§14.7 L1984` (`demand forecast register`); 3 `doctor` syntaxes (`--component`, `--scope law` `L4745`, positional `doctor substrate` `L6967`); ghost flags `--field` (`L1969` vs `L1988`), `--plan` (`L3803` vs `L3823`), `--list`, `--project-from-static-shares`, and bare fragments (`L12538/12545/12550/12606/12639/12669`, `J.5 L13058`).
- **Analysis:** `GATE-ENV-DC-01` rejects any `fix_cmd` that fails parsing against `verbs.toml` (≥ 14 fail today). `act packet <case> <act>` collides positionally with `act packet show <H-…>`; `doctor substrate` breaks `clap` leaf parity; duplicate forecast CLIs diverge on `--question`/`--target`/`--rule`/`--baseline`. Standardize on `act packet prepare --subject <S> --act <ActId>`, `act packet show <H-…>`, `fdcare forecast register --domain ...`, `fdcare doctor --component <name>`, and schema-checked `fix_cmd`s.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -1984,2 +1984,2 @@
-| `fdcare demand forecast register --target X --dist Q` | prepare (Sim/Shadow) | M1 |
-| `fdcare demand forecast score <id>` | read | M1 |
+| `fdcare forecast register --domain demand --question X --dist Q --rule <r> --baseline <b>` | prepare | M1 |
+| `fdcare forecast score <id>` | read | M1 |
@@ -1988,1 +1988,1 @@
-| `fdcare demand spawn --flagship S --footprint F --family T` (seed sealed) | world | M1 |
+| `fdcare demand spawn --flagship S --footprint F --family T [--field <d>]` (seed sealed) | prepare | M1 |
@@ -2307,1 +2307,1 @@
-| 121 | `IdentityChainBroken` | `fdcare act packet <case> identity-verification` / "human re-verifies" |
+| 121 | `IdentityChainBroken` | `fdcare act packet prepare --subject <case> --act IdentityVerified` / "human re-verifies" |
@@ -3823,1 +3823,1 @@
-  - `fdcare trust deposits --due-before D` lists computed deposits with deadlines and edition citations.
+  - `fdcare trust deposits [--due-before D] [--plan]` lists computed deposits, deadlines, shortfalls and cure plans.
@@ -6311,1 +6311,1 @@
-| `fdcare act status\|packet\|packet show <case> [act]` | read/prepare | M1 | prepare packets; never perform (340) |
+| `fdcare act status <subject>` · `act packet prepare --subject <S> --act <ActId>` · `act packet show <H-…>` | read/prepare | M1 | prepare packets; never perform (340) |
@@ -6967,1 +6967,1 @@
-`fdcare doctor substrate` (M0; runtime id and checksum, toolchain, stack drift, lifts, rider 1a/1b, `real: closed`),
+`fdcare doctor --component substrate` (M0; unify `--scope law` at `L4745` into `--component law`),
```

### `R2-agy-13` [high] — Remove Fake `VerbKind`s, Move `custody reconcile` to `fdcare-authd`, Consolidate `why`/`explain`
- **Focus:** 1, 4, 5 | **Anchors:** `§28.4 L6464` (9 closed `VerbKind`s) vs `§14.7 L1982/1988` (`ingest`/`world`), `§15.7 L2333/2335` (`propose`/`human`), `§16.12 L2673` (`effect`/`draft`); `§39.4 L9554` (`custody reconcile` on `fdcare`) vs `ADR-SURF-02`/`INV-SURF-2`; `§28.8 L6577` (`why` vs `explain`/`refusal explain`).
- **Analysis:** Exposing `fdcare custody reconcile` (`L2335`, `L9554`) with fictional `VerbKind::human` breaks `ADR-SURF-02` (`attest` lives only on `fdcare-authd`), breaks `INV-SURF-2`, and misses MCP exclusion: closing a discrepancy is Row 28 `DiscrepancyClosed` on `fdcare-authd`. Five other fake `VerbKind`s fail `verbs.toml` lint, and scattered `explain`/`why` verbs waste turns—unify onto `fdcare why <claim|FDCARE-REF-nnn|interlock|effect|H-…>`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -2333,3 +2333,3 @@
-| `fdcare advisory raise --case C --reason R --by <before-clock>` | propose | M1 |
+| `fdcare advisory raise --case C --reason R --by <before-clock>` | advise | M1 |
 | `fdcare exposure show [--meter EX-n]` | read | M1 |
-| `fdcare custody reconcile --case C --evidence E` (human principal only) | human | M2 |
+| `fdcare-authd act attest DiscrepancyClosed --subject C --packet <H-…>` (authd CLI only; never MCP) | attest | M2 |
@@ -2673,1 +2673,1 @@
-| `fdcare ops reserve <candidate>` / `ops release <reservation>` (own only) | effect (Sim); draft (Shadow) | M1 |
+| `fdcare ops reserve <candidate>` / `ops release <reservation>` (own only; `worlds = ["sim"]`) | execute | M1 |
@@ -6577,1 +6577,1 @@
-- **`fdcare why <claim|refusal|effect|H-…>`.** Prints the provenance chain.
+- **`fdcare why <claim|FDCARE-REF-nnn|interlock|effect|H-…>`.** Canonical explainer (`explain`/`refusal explain` are aliases).
```

### `R2-agy-14` [high] — Wire Missing `prepare` Verbs in App J.5 & Extend `Handle` (`§28.4`) for Non-Case Subjects
- **Focus:** 1, 4 | **Anchors:** `§27.7 L6023` & `J.1 L12870` vs `J.5 L13058/13063/13064/13068/13073/13075` (rows 6, 11, 12, 17, 23, 25 lack `kind = prepare` verbs); `§28.4 L6465–L6466`.
- **Analysis:** Six of 28 reserved acts lack a `prepare` verb (e.g., Row 11 `PublishConsumerDoc`: *"none registered"*; Row 23 covers only `fa book-plan check`, omitting 11 policy objects/tax) and `Handle` omits non-case prefixes, blocking digest-bound `ActPacket` prep (`342`). Add `Handle::Subject(SubjectId)` and map all 28 rows to `fdcare act packet prepare --subject <Handle> --act <ActId>`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -6465,2 +6465,2 @@
-pub enum Handle { Case(CaseId) /* C-… */, HumanAct(HActId) /* H-… */, Finding(FindingId) /* F-… */,
-    Effect(EffectId), Request(RequestId), Job(JobId) }   // F-: a discrepancy or an advisory (IW-11)
+pub enum Handle { Case(CaseId) /* C-… */, HumanAct(HActId) /* H-… */, Finding(FindingId) /* F-… */,
+    Effect(EffectId), Request(RequestId), Job(JobId), Subject(SubjectId) /* SP-|RG-|CT-|TR-|BK-|MF-|PL-|PD-|LC-|DC-… */ }
@@ -13058,1 +13058,1 @@
-| 6 | identity‡, authorization, open leg‡, clock, objection‡, EDRS permit | 124, 125‡, 128‡, 332 | `act status` |
+| 6 | identity‡, authorization, open leg‡, clock, objection‡, EDRS permit | 124, 125‡, 128‡, 332 | `fdcare act packet prepare --subject <C-…> --act DispositionReleased` |
@@ -13063,2 +13063,2 @@
-| 11 | — | 462, 474 | none registered; staff send (474's fix) |
-| 12 | — | 338, 470 | `fdcare consent show --party K` |
+| 11 | — | 462, 474 | `fdcare act packet prepare --subject <PD-…> --act PublishConsumerDoc` |
+| 12 | — | 338, 470 | `fdcare act packet prepare --subject <LC-…> --act ConsentCapture` (rows 17/23/25 likewise) |
```

### `R2-agy-15` [high] — Retire `FMT-SNAP-1` Into `FMT-VINTAGE-1`, Scope `ADR-LEDGER-03` Serde Rule, Register `CELL-FA-OUTBOX`/`CELL-RESV`
- **Focus:** 1, 2 | **Anchors:** `§12.3 L1380` (omits `CELL-FA-OUTBOX` `§29.6`/`§33.5` & `CELL-RESV` `§16.4`); `ADR-LEDGER-03 L1388` (*"serde only in the envelope"*) vs `§32.4` (`FMT-CROSS-1`) & `App H` (TOML); `§12.4 L1422` (`FMT-SNAP-1`) vs `§32.4` (`FMT-VINTAGE-1`).
- **Analysis:** `FMT-SNAP-1` drops 6 firewall fields (`lane`, `pop_vintage`, `licence_confirmed`, `purpose_restriction`, `pii_stripped_attestation`, `freshness`), weakening `252`/`258`/`260` on `CELL-TAPE`. Literal *"serde only in the envelope"* also conflicts with `FMT-CROSS-1` JSONL and TOML registries. Retire `FMT-SNAP-1` as an alias of `FMT-VINTAGE-1`, confine zero-`serde` to binary ledger/CAS/register codecs, and add `CELL-FA-OUTBOX`/`CELL-RESV` to `ADR-LEDGER-01`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -1380,2 +1380,3 @@
-  `CELL-SITE`, `CELL-SPACE`, `CELL-CONTRACT`, `CELL-TRUST`, `CELL-MARKET`), `CELL-EFFECT` (§27) and `CELL-GYM`
-  (written only by `fdcare-sealer`). One fenced writer per cell per epoch; a stale fence cannot publish a head. A
+  `CELL-SITE`, `CELL-RESV` (§16), `CELL-SPACE`, `CELL-CONTRACT`, `CELL-TRUST`, `CELL-MARKET`), `CELL-EFFECT` (§27),
+  `CELL-FA-OUTBOX` (§29.6, §33.5, M2+) and `CELL-GYM` (written only by `fdcare-sealer`). One fenced writer per cell
+  per epoch; a stale fence cannot publish a head. A
@@ -1388,1 +1389,2 @@
-  comes from asupersync, FrankenSim, fsqlite or FA; serde only in the envelope (C002 PARTIAL).
+  comes from asupersync, FrankenSim, fsqlite or FA; zero `serde` in binary ledger/CAS/register codecs (`serde` is
+  confined to text/JSON/TOML boundaries: `FMT-ENV-1`, `FMT-CROSS-1`, airlock/socket JSON, and `xtask` TOML; C002).
@@ -1422,2 +1424,2 @@
-pub struct Snapshot { source: SourceId, vintage: VintageRef, sha256: Sha256, fetched: DcInstant,
-    terms_sha256: Sha256 }                    // FMT-SNAP-1; read by the tape (§10.6)
+// Snapshots use canonical FMT-VINTAGE-1 (`SourceManifest`, §32.4) in CAS, cited by BLAKE3 digest in FMT-TAPE-1;
+// FMT-SNAP-1 is retired as an alias of FMT-VINTAGE-1 so lane/pop_vintage/terms_sha256/pii_stripped never drop.
```

### `R2-agy-16` [high] — Fix Dangling `robot-docs` Topics (`interlocks`, `lexicon`), Pin ≤ 40 MCP Profile, Add MCP Injection Arm
- **Focus:** 4, 5 | **Anchors:** `§28.5 L6503–L6504` vs `§28.6 L6530` (`robot-docs#interlocks`) & `§11.5 L1337` (`robot-docs lexicon`); `§28.9 L6584`; `§28.13 L6687–L6689`.
- **Analysis:** `robot-docs#interlocks` (`L6530`) and `robot-docs lexicon` (`L1337`) fail `346` because `§28.5` omits them. Add `interlocks`, `lexicon`, `handles`, `workflows` (linted in `GATE-PARITY-DC-01`), pin the 6 default read/prepare MCP clusters (`orient`, `custody`, `agency`, `ops`, `pricing_law`, `obligations_finance`, ≤ 38 tools), and add ≥ 24 `x-fdcare-untrusted` MCP prompt-injection + cross-tenant isolation probes to `GATE-MCP-01`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -6503,2 +6503,2 @@
-**`fdcare robot-docs`** topics: `guide` (under 80 lines), `schema <FMT|verb>`, `exit-codes`, `refusals`, `flags`,
-`autonomy`, `reserved-acts`, `worlds`, `degraded` and `examples`.
+**`fdcare robot-docs`** topics: `guide` (<80 lines), `schema <FMT|verb>`, `exit-codes`, `refusals`, `lexicon`,
+`interlocks`, `handles`, `flags`, `autonomy`, `reserved-acts`, `worlds`, `degraded`, `workflows`, `examples` (linted by `GATE-PARITY-DC-01`).
@@ -6583,2 +6583,3 @@
 **DESIGN (X6; forestry §29.9, F:7831).** `fdcare-mcp` serves tools generated from the registry, ≤ 7 per cluster
-and ≤ 40 in the default profile. robot-docs appears as `resource://fdcare/robot-docs/<topic>`.
+and ≤ 40 in the default profile (6 clusters: `orient`, `custody`, `agency`, `ops`, `pricing_law`, `obligations_finance`).
+robot-docs appears as `resource://fdcare/robot-docs/<topic>`.
@@ -6687,3 +6688,3 @@
 **GATE-MCP-01 (M2).** Projection parity holds. 0 excluded verbs are reachable in ≥ 60 attempts over HTTP and stdio
-(suite coverage). Scope-intersection tests pass. The stdio validator matches, and stdio without a verified local
-identity is unavailable.
+(suite coverage). Scope-intersection, per-call principal isolation, and ≥ 24 `x-fdcare-untrusted` MCP prompt-injection
+probes pass (0 breaches). The stdio validator matches, and stdio without a verified local identity is unavailable.
```

---

## Medium-Severity Revisions (`R2-agy-17` – `R2-agy-21`)

### `R2-agy-17` [medium] — Specify `fdcare` ↔ `fdcare-ingest` Closure-Crossing Airlock Dispatch
- **Focus:** 1, 2 | **Anchors:** `§29.4 L6793–L6794`; `§32.8 L7730–L7735`; `§39.2 L9360`; `BD-009/059`.
- **Analysis:** `fdcare-cli` (`main`) cannot link `fdcare-ingest` (`ingest`) without breaking `GATE-SUB-01` (`510`/`512`), yet `§32.8` exposes `fdcare data snapshot|reconcile` on `fdcare` with no dispatch path. Build `fdcare-ingest` as a pinned binary (`FD-INGEST-BIN`, `closures/ingest/`) invoked via `BridgeRegion`'s airlock (`514` digest check) for writes/imports; read verbs (`data status|gaps`, `public reproduce`) read immutable `FMT-CROSS-1` crossings in `main`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -7730,2 +7730,2 @@
-| `fdcare data snapshot` | `--lane`, `--source`, `--tsv` | Writes `FMT-VINTAGE-1` + SHA; refuses 257/258/260 |
+| `fdcare data snapshot` | `--lane`, `--source`, `--tsv` | Runs pinned `fdcare-ingest` airlock; writes `FMT-VINTAGE-1`; refuses 257/258/260 |
 | `fdcare data verify-firewall` | `--matrix full`, `--out` | Runs 224-cell `GATE-DATA-01`; refusal and pass proof |
```

### `R2-agy-18` [medium] — Normalize 302 Draft-Part Refs (`P2`–`P7`) & Fold Plan Checks Into `xtask`
- **Focus:** 1, 4 | **Anchors:** 302 occurrences of `P2`/`P3A`..`P7` (e.g., `L901/5782/11692/12339/12875`); external `planning/plan_parts/tools/p7_dag.py` (`L9869/9899/10151`) & `tools/refusal_catalog.py` (`L12339`).
- **Analysis:** Standalone implementers lack pre-assembly part filenames and external Python scripts. Normalize all 302 draft-part tags to `§N.M` citations and absorb bead-DAG, refusal-catalog, and open-register checks into `xtask check-plan-parity`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -10151,2 +10151,2 @@
-Produced by `python3 -I planning/plan_parts/tools/p7_dag.py --critical` and `python3 -I
-planning/plan_parts/tools/p7_idcheck.py` over this file; re-run both at integration against the assembled plan.
+Produced at assembly by `p7_dag.py` and `p7_idcheck.py`; once `xtask` lands (`BD-002`/`BD-007`), `xtask check-plan-parity`
+owns the bead-DAG, refusal-catalog and section-citation checks (0 leftover draft-part `P2`/`P3A`…`P7` refs).
```

### `R2-agy-19` [medium] — Fix `batch.summary` Exit Order (`7 > 8` Masks Corruption) & Pagination Flags
- **Focus:** 4, 1 | **Anchors:** `§28.7 L6560–L6565` (`9 > 7 > 8 > ...` and *"lists truncate behind a stable cursor"*).
- **Analysis:** Ranking policy refusal `7` above verification/integrity failure `8` (`235`/`236`/`237`/`548`) masks Sev-0 corruption in mixed batches. Reorder to `9 > 8 > 7 > 5 > 6 > 3 > 2 > 4 > 0` and specify `--limit`/`--cursor` paired with `FMT-ENV-1.page` (`R2-agy-07`).

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -6560,5 +6560,6 @@
 `batch.summary`. A dropped connection is recoverable from the admitted occurrence keys. The summary exits with
-the most severe item code, in the order 9 > 7 > 8 > 5 > 6 > 3 > 2 > 4 > 0.
+the most severe item code, in the order 9 > 8 > 7 > 5 > 6 > 3 > 2 > 4 > 0 (verification/integrity defects 8 never
+hide behind policy refusals 7).
 
 **Byte limit and argv.** At the 32,768 B limit, `refusal`, `holds`, `deadlines`, `effect_state` and the flags stay
-whole; lists truncate behind a stable cursor. Typed argv carries registered ids only, never credentials, grant
+whole; list verbs accept `--limit N` (default 50, max 1,000) and `--cursor <tok>` and populate `FMT-ENV-1.page`. Typed argv carries registered ids only, never credentials, grant
```

### `R2-agy-20` [medium] — Add Canonical `KAT-DC`/`KA-DC`/`PX-DC` Manifest (`registries/fixtures.toml`) & Fix App K.5 / `BD-046`
- **Focus:** 1, 3 | **Anchors:** `BD-046 L9956` (`KAT-DC-09` only exists inside `KAT-DC-08/09` in `D.4`); `App K.5 L13545–L13561` (lists 12 of 30 exploits, omitting `PX-DC-1..4, 6..12, 14..20`); `BD-125`.
- **Analysis:** Without a machine-checked manifest mapping `KAT-DC-01..34`, `KA-DC-1..31`, and `PX-DC-1..30` to owner beads and test IDs, gates risk silently dropping fixtures (e.g., `PX-DC-6`, `PX-DC-8`, `KAT-DC-09`). Add `registries/fixtures.toml` linted by `xtask check-fixtures`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -9956,1 +9956,1 @@
-| BD-046 | Edition kernel, FMT-EDITION-1, TX Synthetic | BD-005, BD-027 | KAT-DC-08, KAT-DC-09 bit-exact |
+| BD-046 | Edition kernel, FMT-EDITION-1, TX Synthetic | BD-005, BD-027 | KAT-DC-08 (lump $9,300), KAT-DC-09 (installment $1,800 floor) bit-exact |
@@ -13545,1 +13545,3 @@
 ### K.5 Planted exploits (PX-DC-)
+
+Full manifest `PX-DC-1..30`, `KA-DC-1..31`, and `KAT-DC-01..34` (owner section, milestone, bead, test id) lives in `registries/fixtures.toml` and is verified complete by `xtask check-fixtures`.
```

### `R2-agy-21` [medium] — Decouple Clean-Room `BD-002` From `[H] BD-001` (`OPEN-LIC-1a`) & Specify macOS Sealer Isolation
- **Focus:** 2, 5 | **Anchors:** `BD-001/002 L9906–L9907`; `App H.10 L11936–L11944`; `GATE-DET-01`/`GATE-GYM-KA-01` (`x86_64-linux` + `aarch64-darwin`).
- **Analysis:** `BD-002` contains zero rider-licensed code (`asupersync`/lifts/`fsqlite` enter in `BD-009/011/012/022`); gating `BD-002` behind human-signed `BD-001` stalls clean-room M0 Week 1 (`BD-007/008/010/025/026`). Move `BD-001` onto rider-linked beads directly while keeping `G-RIDER (521)` strict, and specify both Linux (`SO_PEERCRED`) and macOS (`dscl`/`launchd`/`getpeereid`) sealer isolation.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -9907,1 +9907,1 @@
-| BD-002 | Workspace: 10 M0 crate shells, xtask, toolchain | BD-001 | GATE-TOOLCHAIN-01 receipt; S0 on stable 1.100 |
+| BD-002 | Workspace: 10 M0 `main` crates + `closures/ingest`, `xtask`, toolchain (clean-room S0/std shells) | — | GATE-TOOLCHAIN-01 receipt; S0 on stable 1.100 |
@@ -9914,4 +9914,4 @@
-| BD-009 | Day-1 snapshotter `fdcare-ingest::snapshot` | BD-002, BD-003 | GATE-TAPE-01 manifest; `e2e:snapshot` |
-| BD-010 | Sealer skeleton: own crate, OS user, 4 socket calls | BD-002 | `unit:fdcare-sealer::socket` |
-| BD-011 | Runtime: asupersync `=0.7.0`, regions, KernelCtl | BD-002 | GATE-SUB-01; `unit:fdcare-core::kernelctl` |
-| BD-012 | Custody-cell LedgerWriter, hash chain, lift L-01 | BD-002 | `unit:fdcare-ledger::ledger`; GATE-LIFT-01 |
+| BD-009 | Day-1 snapshotter `fdcare-ingest::snapshot` | BD-001, BD-002, BD-003 | GATE-TAPE-01 (a) manifest; `unit:fdcare-ingest::snapshot` (G-RIDER) |
+| BD-010 | Sealer skeleton: own crate, OS user (Linux `SO_PEERCRED` / macOS `getpeereid`), FMT-SEALER-1 | BD-002 | `unit:fdcare-sealer::socket` (618 on same-UID) |
+| BD-011 | Runtime: asupersync `=0.7.0`, regions, KernelCtl | BD-001, BD-002 | GATE-SUB-01; `unit:fdcare-core::kernelctl` (G-RIDER) |
+| BD-012 | Custody-cell LedgerWriter, hash chain, lift L-01 | BD-001, BD-002 | `unit:fdcare-ledger::ledger`; L-01 golden (G-RIDER) |
```

---

## Low-Severity Revisions (`R2-agy-22`)

### `R2-agy-22` [low] — Fix App I.5 Escaped-Pipe & Truncated `fix_cmd`s; Lint `< 80`-Line `--help`/`guide` Budget
- **Focus:** 4 | **Anchors:** `I.5 L12639` (`\|` renders raw backslash in backticks), `L12625/12742/12789/12817/12823` (truncated `…` chops `fix_cmd`s); `§28.5 L6503–L6507`.
- **Analysis:** `refusal_catalog.py` truncates long cells with `…` and leaks `\|` inside code spans, breaking copy-pasteable `fix_cmd`s. Render untruncated `fix_cmd` + wrapped `fix_hint` columns and enforce the `< 80`-line `guide`/`--help` budget in `GATE-PARITY-DC-01`.

```diff
--- a/PLAN.md
+++ b/PLAN.md
@@ -12639,1 +12639,1 @@
-| 222 | BaselineMissing | 3 | FCST | 10.7 | `--baseline seasonal-naive\|life-table\|reference:<id>` |
+| 222 | BaselineMissing | 3 | FCST | 10.7 | `fdcare forecast register --baseline <seasonal-naive or life-table or reference:id>` |
```

---

## Priority Landing Sequence

| Window | Revisions | Rationale |
|---|---|---|
| **Before Commit 1 (M0 Wk 1)** | `R2-agy-01, 05, 06, 07, 08, 09, 15, 21` | Eliminates Cargo S0↔K and `main`↔`ingest` cycles; freezes `KernelCtl`/`FMT-ENV-1`/`FMT-LEDGER-1`/`FMT-SEALER-1`; names all 7 unnamed registries; unblocks `BD-002` and removes circular Week-1 done-when gates. |
| **Before M0 Exit** | `R2-agy-02, 03, 10, 11, 12, 13, 14, 17, 18, 20, 22` | Closes J.7/J.8/H.19/TrustEvent safety escape hatches before Sim runs; fixes CLI grammar collisions, exit-9 violation, `VerbKind` mismatches, `GATE-FSIM-RECONV` ownership, and fixture manifests. |
| **Before M2 Surface Freeze** | `R2-agy-04, 16, 19` | Seals `PublishedDocRef`/`ItemizedStatement`, locks `fdcare-mcp`→`fdcared` per-call principal RPC header & default ≤ 40 MCP profile, adds MCP injection arm, and fixes batch exit order (`8 > 7`). |
