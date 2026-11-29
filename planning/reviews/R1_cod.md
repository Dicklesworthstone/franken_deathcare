# FrankenDeathcare round 1 plan review — cod_1

**Scope.** Part II §§7–12 and Part IV §§26–28. The decision boundaries are from PLAN_SPINE §§S7, S9–S12 and
ADJ-1…14. Findings concern the written plan and proposed contracts. They do not report an observed production
breach. Each diff is against the input part and illustrates the proposed plan text. Cross-referenced rules,
generated PART-REGISTERS rows and status labels should be updated with the corresponding accepted edit.

**Disposition.** Resolve reserved-operation classification, phase-complete custody, consumer delivery and
the dispatch fence before implementing effect paths. Freeze the forecast and gym admission protocols and their
binary evidence formats before accepting receipts. Keep the existing crate and verb milestones. M0/M1 should
ship verifiable machinery on the Synthetic FS-1 wedge while skill, powered confirmation, deployment and external
act decisions retain their existing boundaries.

**Reviewed inputs.** SHA-256 prefixes `c3bec9d0be2d` (P2), `c13ae11eb18c` (P4), `51d56df3e139` (spine),
`d87825db46ca` (ADJ), `358ad8ceb55f` (MOR). Source citations are local. Statutory, data-cadence and provider
claims refer to the dated evidence in MOR and ADJ, with verified-edition work left to §24.

## R1-cod-01 — critical — Make positive effect classification precede every release

**§§27.3, 27.5–27.7, 27.16, 28.12 · reserved act.** The first-match release starts with Harness and ends with a generic HumanAct token. No prior step positively identifies the concrete intent and state write as unreserved. R3 invites a human signature to become executable capital or trust policy. Distinguish dispatch and sequenced-slot reservation from case acceptance, custody handoff and release. Force an exact world, tenant, jurisdiction and edition match at decode and commit. Require positive unreserved mappings and complete ADJ-2 reserved-row coverage. Missing scope refuses. Keep Real closed through M4, including pilot and outbox routes. Test reservation success and forbidden transitions across direct service, batch, MCP and already-prepared intents. Align the R1/R3 and pilot rows.

**Evidence.** Spine S7.1–2, INV-P3/P8; ADJ-1/2; MOR E064/E399 and C126 (PARTIAL); forestry plan :7289–7320 puts world checks before release.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -696,2 +696,9 @@
-AgentEffects follow forestry's first-match rule (§28.6, F:7235). In order: Harness iff `Sim`; then a ratified plan
-line (R2); then a mandate (R1 within caveats); otherwise a per-effect HumanAct token (307).
+Before release, require a positive action-to-state-write mapping for the canonical intent and exact world,
+tenant, jurisdiction and edition. Missing, ambiguous or unverified scope stays reserved (340); see §26.5 for
+Synthetic Sim editions. The commit kernel rechecks this classification. A synthetic Shadow wrapper stays read
+and prepare only. Replay/Shadow execute refuses (329); Real execute refuses (325) through M4.
+For an admitted unreserved Sim effect, the harness enforces the registered plan-line, mandate or per-effect
+approval mechanism under that world. An effect approval binds an unreserved `EffectDigest`; a reserved-act
+HumanAct cannot release an AgentEffect. Agents may prepare packets for every ADJ-2 row. The registry coverage
+check includes distinct authorization, release and performance rows for each disposition and interment,
+publication, cancellations/refunds, trust policy, regulator response and board adoption.
```

## R1-cod-02 — critical — Commit custody only from complete, current phase evidence

**§§9, 26.5–26.7, 27.7–27.8 · phase ordering.** The lifecycle allows `Performed` before a required countersign, and F-DC-1 treats that phase as sufficient to move the body. Two unscoped act references plus two raw digests do not establish one valid transfer. A queued persona can also finish after licence expiry or a new objection. Bind all phase records to the same occurrence/digest and recheck hard predicates at commit. Account for a pending leg's holder, occupancy and clock. A later observation cannot alter a prior decision cut. Remove the blanket Override exception for hard interlocks. Test one signature, wrong role/occurrence, mid-queue expiry and duplicate observations. Align §9's receipt and F-DC-1 with the completed-leg rule.

**Evidence.** ADJ-2/3, X6/X7; MOR E399/C089 (VERIFIED); P4 :141,181–183,688–719.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -688,7 +688,6 @@
-**Release rule.** authd records an act only if all of these hold:
-
-1. The performer's `LicenceBinding` is Known and current for the class and jurisdiction (330).
-2. Every hard `PacketItem` is `Met`; a signature never erases a gap (317; C089 VERIFIED).
-3. No interlock is active, unless an `Override` act precedes the release (332, 333).
-4. For `AuthorizationVerified`, the right-to-control basis is unconflicted (331).
-5. The packet digest equals the one the human saw, and the token is unused (342, 341).
+**Phase validation.** For each phase, verify the row, exact principal role and licence where applicable,
+presence, scope, edition, digest, nonce and occurrence. Counsel, purchaser, recipient and trustee roles follow
+the row's credential requirements. A signed packet cannot erase a gap (317), and a right-to-control conflict
+refuses (331). Evaluate interlocks at performance and commit. Clear only via the registered predicate and named
+evidence (343). An Override can support that evidence only where the verified rule explicitly provides a
+review path. Identity, bilateral custody, statutory clock history and unresolved objections cannot be waived.
@@ -699,2 +698,5 @@
-**Lifecycle.** A HumanAct moves Requested → PacketReady → Performed → [Countersigned] → Recorded. A dispute takes
-it to `Disputed`, then `Corrected{supersedes}`. Deadlines never pause.
+**Lifecycle.** Requests and packets are agent-preparable. Authd/sealer emits distinct typed Authorization,
+Performance, Countersign and Observation records. The custody reducer advances the registered leg atomically
+only with complete, matching performance evidence, including the two required signatures and tag reads.
+A signed release pending receipt stays an open leg with accounted holder, occupancy and clock. Dispute and
+correction append records. Clock outcomes already recorded remain visible.
```

## R1-cod-03 — critical — Make the template kernel the sole consumer egress capability

**§§11, 27.14, 27.19, 28.6 · consumer egress.** A typed template name provides little protection if a slot or adapter accepts agent prose. A staff draft, translation, TTS preamble, refused request, fallback, generic send, attachment or warm-transfer prompt can escape the happy-path renderer. Give delivery only the capability to send kernel-minted bytes bound to catalogue, audience, channel and consent. Validate immediately before dispatch. The human handoff starts after the kernel's transfer prompt. Sim sinks exercise this boundary without starting family delivery. Test omitted disclosures, fallback injection and a valid lookup/transfer per channel. E242's 39 warning letters in a 278-provider sweep are a provider/sweep measure, not a per-call misstatement baseline.

**Evidence.** ADJ-10/P10, INV-P9/P10; MOR E242/E261; P2 INV-CLAIM-5; P4 §26.10.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -822,2 +822,9 @@
-Exits per channel are 7. The FTC's 2023 sweep sent warning letters to 39 of 278 providers called, which is 14.0%
-(E242). That figure is the baseline GATE-UTTER-01 must beat.
+The 39 FTC warning letters after calls to 278 providers (E242) are a provider/sweep count. Report
+channel-specific omissions, misstatements and correct answers. All channel tests terminate in Sim.
+
+Only the §17 adapter may submit a kernel-minted ConsumerDelivery for an approved catalogue, locale, edition,
+GPL, recipient scope, channel and occurrence. The kernel owns typed slots and speech/output adaptations
+including fallbacks, disclosures, links and transfer prompts. Staff drafts, external prose, untrusted text,
+generated translations, CLI/MCP replies and attachments cannot reach a consumer sink. Recheck channel,
+edition, price and consent at simulated dispatch. Outbound AI voice requires prior express written consent.
+Exercise every egress sink and its authorized positive control in GATE-UTTER-01.
```

## R1-cod-04 — high — Use one tenant-aware label algebra and scope every handle

**§§7, 9, 12, 27.13, 28.8 · confidentiality.** P2 uses a product lattice carrying tenant, licence and walls. P4 reduces it to a maximum over five labels. Joining Tenant A and Tenant B at rank `Case` can leak across both. WorldKind also fails to distinguish Sim episodes and Shadow tenants. Bind exact world instance, tenant, principal and purpose before handles resolve or a cache is hit. Authorize only the smallest bilateral transfer view. Hidden cases must not change counts, refusal metadata or cache projections for unauthorized principals. Validate shared logs and vault erasure paths separately. Align §27's Label and INV-AUTH-10 with §7.

**Evidence.** INV-P1/P3/P10; ADJ-2/12; MOR E263 and E291 (DIGEST inference).

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -797 +797,3 @@
-- **Labels.** Labels join by maximum. An output above the reader's label refuses (348).
+- **Labels.** Apply §7's product lattice at reference resolution, read, cache and response boundary. Caches,
+  counts, error metadata and joined records have the same release rules. A cross-tenant custody bridge exposes
+  only its purpose-bound view to the named participants; deny or uniformly hide incompatible references (348).
```

## R1-cod-05 — critical — Persist the dispatch claim before handoff and retain unknown exposure

**§§27.8–27.11, 28.7/28.10 · effect delivery.** `Sent` cannot tell whether a committed intent reached an adapter, and there is no decision fence for send versus revoke or concurrent budget consumption. Self-reconciliation must not let the effect author assert finality. Restore the sibling's durable `DispatchClaimed` distinction, consume all ancestor exposure atomically, and bind independent finality to one attempt. Lost acknowledgement stays Unknown and retains exposure. A worker cannot reuse a key without proving non-dispatch and fencing the prior worker. Test two 70-unit intents on 100 capacity, equal terms on distinct obligations and crashes around acknowledgement/handoff. Update the enum and verbs to match; exercise execution in Sim.

**Evidence.** X6, ADJ-2/4, spine S10 exit 9; forestry plan :7347–7377,7557–7564.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -767,13 +767,9 @@
-**DESIGN (forestry §28.8, F:7347).** An effect moves `Prepared → Reserved → Released → Committed → Sent →
-{Acknowledged | Unknown} → Reconciled`; its author can withdraw it from `Prepared` or `Reserved`.
-
-| Situation | Outcome |
-|---|---|
-| intent changes while `Prepared` | amended in place |
-| intent changes from `Reserved` on | refusal 314 (exit 6) |
-| send pending, or revoke lost | refusal 315 (exit 6) |
-| lease lapsed | refusal 327 (exit 6) |
-| `Unknown` closed without evidence | refusal 328 (exit 7) |
-
-Exit 9 occurs only while the state is `Unknown`. Unsent FA intents queue apart from uncertain sends (X6), and FA
-runs by subprocess (§33).
+**DESIGN (forestry §28.8, F:7347).** The fenced writer reserves all resource and ancestor exposures
+atomically. Freeze canonical recipient, terms, world, tenant and business occurrence on reservation.
+Prepared amendments append intent versions. Serialize claim, revoke, expiry and last hard checks on a
+durable dispatch claim before handoff. Unclaimed commits stay in the unsent queue.
+
+After claim, loss of acknowledgement is Unknown (exit 9) and keeps exposure reserved. Only independent
+adapter finality or a matching authenticated acknowledgement may settle that exact attempt. A confirmed
+non-send allows a new attempt under the same key after reauthorization and fencing the old dispatcher.
+Agent reconciliation is a request, never evidence. Exercise faults in Sim; no agent dispatch in Shadow/Real.
```

## R1-cod-06 — high — Prove registration against a cutoff instead of the time of the first pull

**§§8, 10, 12 · forecast chronology.** Monday's public TSV can be committed Wednesday and fetched Friday while passing “before export”. Neither a host-controlled Git date nor a lag prior proves a cutoff. Witness the canonical batch with an independent signed acceptance time and prove a source-availability lower bound. Strict compares to valid start; Availability compares to a defensible source cutoff and establishes author non-access. Use interval order, with overlap ineligible. Historical decisions need their contemporaneous dependency-closed anchor and received-time bounds. Preserve unavailable/witness-failed records descriptively. StatCan revisions are archived (E326); missed WONDER captures are distinct. Exercise early releases, delayed pulls and tampered receipts in M0 fixtures. Begin live captures in week 1 and report live availability separately.

**Evidence.** INV-P4, ADJ-7/8; MOR E023/E321–E323/E326; mining T9 :62.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -564,2 +564,4 @@
-- **ADR-FCST-07. Registration batches are witnessed externally before their earliest availability time** in every
-  world but Sim. Why: an agent operating the host could otherwise manufacture its own track record (T9).
+- **ADR-FCST-07. Witness the exact batch body before its cutoff outside Sim.** Commit stable slot, baseline,
+  information anchor, distribution and resolver digests before receiving a detached witness token. The token's
+  accepted upper time bound must precede the resolver cutoff lower bound. If either bound is unavailable,
+  preserve a descriptive record with 225 and no calibration or promotion eligibility.
```

## R1-cod-07 — high — Freeze the scored slot and define a valid update unit for skill

**§§10, 26.10 · skill scoring.** “Changed view, new forecast” allows multiple candidate forecasts in a fixed primary slot. Missing-slot baseline fallback measures the assigned policy, not the absent author's calibration. Freeze one primary and shared information anchor; separate corrections and restatements. Report assigned, fallback, void, scored and author-submitted denominators. AR(1) n_eff is a planning estimate, not a conditional-null proof for an e-process. Freeze an update order and dependence block, bounded contrast, predictable weights and null or leave the lane descriptive. Keep ordinary diagnostic CRPS/WIS and define any bounded test estimand separately. Clipping probabilities inside the log score can make extreme reports equivalent. Restrict the admissible forecast domain and score the admitted distribution. Eligibility and calibration are assessments by cut, never immutable caller-provided fields.

**Evidence.** ADJ-8/X1 D; MOR E023/E382; forestry plan :10299–10310.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -548,4 +548,3 @@
-- **ADR-FCST-01. One registry for every author, with fixed slots and same-transaction baselines.** Models, agents,
-  named humans and reference forecasters register beside seasonal-naive (BL-D0) and life-table (BL-D1) baselines
-  on the same information set. A missing slot scores at the baseline (PX-DC-19). Skill is the paired difference
-  d_i = S(B, i) − S(F, i); authors are never pooled.
+- **ADR-FCST-01. Freeze a slot schedule and one primary per author before the cutoff.** Model, agent, human
+  and reference primaries share the baseline information anchor. Exact retries return the original id. A
+  missing primary uses the named baseline for policy-score ITT, and is missing from author calibration.
@@ -557,4 +556,5 @@
-- **ADR-FCST-04. Real-world skill uses e-processes; gym confirmation uses fixed-n; never both in one study.**
-- **ADR-FCST-05. A lane carries a skill claim only when n_eff ≥ n_req, counted in independent release epochs and
-  deflated for cross-unit ρ and serial φ by (1 + φ)/(1 − φ)** (ADJ-8). Correlated KPI components in one quarter
-  are one vector release (X1). Lanes are never pooled.
+- **ADR-FCST-04. Use a declared release-block update unit and conditional null for a live e-process.** Freeze
+  predictable weights, void rules, ordered release cuts, loss bounds and tested estimand. Without a valid
+  bounded conditional construction publish descriptive scores only. Gym confirmation uses fixed-n.
+- **ADR-FCST-05.** Use cross-unit ρ and serial AR(1) inflation (1 + φ)/(1 − φ) for power planning only.
+  Treat shared-release and overlapping windows as dependent unless the registered null supplies a valid test.
```

## R1-cod-08 — high — Freeze complete claim bodies and separate evidence from permission

**§§7, 11–12 · evidence integrity.** Public fields defeat the promised private constructor for computed state and enable mutation after content hashing. NL-18 treats adoption as a route to state movement, while NL-3 correctly confines adoption to authority. Make canonical bodies opaque, verify decoding and derive assessments from trusted sources at a named anchor. Bind full world/tenant, support, validity, quantity and provenance to the digest. Restrict Sim tri-state evaluation to the sealed checker. Audit numeric summaries as claims and structural counters as typed metadata. Test wire forgery and incorrect joins alongside a legitimate independent derivation; matching signatures or label strings alone cannot corroborate an assertion.

**Evidence.** E016–E020/E399, ADJ-2/14; mining `0647adfd:crates/fmine-claim/src/lib.rs:232–287,815–843`.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -167 +167,2 @@
-- **NL-18.** An `Assertion` never changes a register state; only adoption or reconciliation does.
+- **NL-18.** Assertions and adoptions are recorded as evidence or authority history only. State transitions
+  consume newly validated independent evidence or the specific completed phase record a kernel rule names.
@@ -169,4 +170,6 @@
-- **INV-CLAIM-3.** `color`, `state` and `calibration` are computed, never constructor arguments; a `Category` is
-  never mapped to a number.
-- **INV-CLAIM-4.** A `SealedWorld` support never names a real subject; ensembles join only on a shared
-  `RealizationSpaceId` and replicate index.
+- **INV-CLAIM-3.** Constructors and decoders derive class, colour and state from verified source and transform
+  identities. Authority and calibration views are derived at the named anchor. Never accept a caller-set computed
+  field or map a Category to a score.
+- **INV-CLAIM-4.** A SealedWorld subject is synthetic; ensembles join on the exact sealed realization space and
+  replicate. The projector accepts `ReqView::Sim` only for a matching Sim evaluation.
+  Construct the Sim requirement wrapper only through the matching sealed evaluator.
```

## R1-cod-09 — high — Evaluate clock constraints over evidence intervals and edition semantics

**§§8, 26.5, 27.8 · clocks.** The earliest plausible anchor may be conservative for a maximum hold and unsafe for a minimum wait. The spring DST fixture misses folds, gaps and inclusive cutoffs. One cold reading cannot discharge a sustained refrigeration rule. Stage time/condition evidence, evaluate checks in the exact edition at an atomic cut and commit only eligible transitions. Use conservative deadlines to schedule when readings remain open; render Indeterminate for unverified requirements. Test continuity gaps, late EDRS evidence, expiry and same-tick events. E253 does not establish TX care's start event.

**Evidence.** ADJ-2/3/9; MOR E249/E253/E265/E301; mining plan :572–578,5786–5787.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -394,2 +394,2 @@
-- **OPEN-TIME-2** Reading and day count per edition (elapsed or wall; calendar or business; the anchor of "within N
-  days"). Owner: §24. M0 TX, M1 FL. Default: both readings, fail-closed binds; calendar days; earliest anchor.
+- **OPEN-TIME-2** Edition clock semantics. Owner: §24; M0 TX, M1 FL. Use explicitly registered plausible
+  extremes for scheduling. If authoritative semantics or evidence are missing, the hard gate is Indeterminate.
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -145 +145 @@
-| F-DC-5 | Same-instant order: clock expiry, then HumanAct outcomes, then interlocks, then AgentEffects | 14 |
+| F-DC-5 | Stage current evidence at a tick, evaluate edition comparators and interlocks, then atomically commit eligible effects | 14 |
```

## R1-cod-10 — high — Forbid supplementary disclosure through aggregates and validate support edges

**§9 · support and suppression.** ADR-SUP-02 prohibits reconstruction while suggesting state-minus-county backfill. Releasing the state total and every other county can determine the protected cell. Overlapping cuts and revised vintages can narrow it cumulatively. Freeze approved aggregate views with complementary suppression where needed. Validate disjoint partition, coverage and basis before assigning Exact. E325 covers US geography only; pin a Canadian delineation before CMA grouping. E321 includes historical lane wording [1,9]; use the project [0,9]. E373's cemetery density proxy is a conditional scenario under KILL-B2-NUMBERS.

**Evidence.** Spine S7.13, ADJ-8/12; MOR E321/E325/E330/E373/E378.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -430,3 +430,3 @@
-- **ADR-SUP-02. Aggregation follows additivity; suppressed cells aggregate as intervals; protected cells are never
-  reconstructed.** Three suppressed counties sum to the `Enclosure` [0, 27] (B5 `CountCell::Suppressed{lo: 0,
-  hi: 9}`); a state-minus-county backfill is an estimate with provenance, never an observation.
+- **ADR-SUP-02.** Protected cells remain interval [0,9] by the approved lane. Example: 3 suppressed counties
+  bound the protected subtotal to [0,27] internally. Publishing overlapping totals or complements requires a
+  release view that prevents reconstruction and forbidden rates, including across requests and vintages.
```

## R1-cod-11 — high — Recover from a durable committed head and define a causal multi-cell cut

**§12 · persistence.** “Bad last frame” cannot distinguish a torn uncommitted write from bit rot in an acknowledged commit. An unordered set of cell heads can expose a custody event without its dependency. Establish durable committed heads, retain corruption for diagnosis, and expose a causal cut. Publish one authority record per logical operation. Validate frame length as well as integrity. Preserve historic bytes and proof through migration. Test real filesystem process restart plus model crashes, covering acknowledged-tail corruption, missing CAS roots and competing writers. This detects storage failures while retaining a single authority mechanism.

**Evidence.** E025, INV-P3/P5; P2 ADR-LEDGER-01 and P4 §27.11.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -928,3 +928,4 @@
-- **Framing.** A bad tail frame with nothing valid after it is a torn write, cut at the last good frame (never
-  published: publish follows fsync); a bad frame followed by valid frames is bit rot (235), never repaired in
-  place. Every CAS object reachable from a ledger head is pinned.
+- **Framing.** Publish after CAS objects, segment and authenticated committed head are durable, including
+  directory updates. Only bytes beyond the independently verified committed head may be abandoned as an
+  incomplete tail. Corruption within the committed prefix quarantines the cell (235). Readers consume committed
+  operation records at dependency-closed anchors. A stale fence cannot publish a competing head.
```

## R1-cod-12 — high — Separate portable output equality from execution certificate identity

**§§12, 26.13 · reproducibility.** Certificates include target and toolchain, so their digests must differ even for a byte-identical result. Compare canonical output across targets and let each certificate bind its build. Wall-time cancellation has no place in a reproducible scoreable result; use deterministic work limits and keep interruptions in the attempt log. Exogenous keys must be stable across arms, separate from action-generated queue entries. Test invariance to unrelated action insertion and reduction/thread order changes. Pin det/math closure before calling a kernel portable.

**Evidence.** ADJ-11; FrankenSim `3d50103dcd:crates/fs-rand/src/philox.rs:1–5`; mining plan :6620–6633.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -978,2 +978,3 @@
-- **GATE-DET-01 (M1).** Every BitwisePortable known-answer world gives identical certificate digests on
-  x86_64-linux and aarch64-darwin; `xtask check-det` finds 0 std transcendentals in BitwisePortable modules.
+- **GATE-DET-01 (M1).** For a registered portable input manifest, compare canonical output digests across
+  x86_64-linux/aarch64-darwin. Each certificate binds its own build and target. Pin separate exogenous and
+  endogenous RNG domains and test stream stability under unrelated action insertion and thread-count changes.
```

## R1-cod-13 — high — Use Synthetic law editions only inside their frozen Sim family

**§§26.5–26.6, 26.18, 27.16 · wedge.** F-DC-8 requires Verified Sim law despite the Synthetic TX wedge and ADJ-9's fail-closed Sim fallback. Admit only pinned synthetic predicates in their task family, and Verified law for Shadow. Synthetic Shadow is a read/prepare view. Include 8–15 home scale, 8-home anchor, two cemeteries and retorts, cooler hold time, trade rate and gate persona. Freeze a policy-independent infeasibility rule; cap exclusions per family, include assigned counts and never exclude an arm-induced breach. Treat public bands as calibrated inputs with basis, period and tolerance.

**Evidence.** ADJ-6/7/9, X4/X5; MOR E218/E229/E281/E338/E362 and C114 (PARTIAL).

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -148 +148 @@
-| F-DC-8 | No verified Sim edition: the check is `Indeterminate`, the act refuses (607), promotion fails (C114) | 10 |
+| F-DC-8 | Sim admits a pinned Synthetic or Verified test edition; missing test predicate is Indeterminate (607). Shadow needs Verified. | 10 |
@@ -172 +172,3 @@
-`RequirementInfeasible` exclusions are capped at 5% of members and printed by the breach-hours endpoint (X5; 635).
+Cap exogenous RequirementInfeasible exclusions at 5% in each registered family (X5; 635). Freeze an
+arm-independent feasibility classifier before draw. Report all assigned, excluded and retained episodes by
+reason, with breach-hours. An arm-caused miss, refusal or clock breach stays in its assigned endpoint.
```

## R1-cod-14 — high — Bind admission, the sample plan and receipt to the spent alpha index

**§§26.4, 26.9, 26.13, 26.17 · admission.** The caller-shaped request has index and n, and qualify accepts no quote. Reusing alpha for a revised evaluation violates the spending ledger. Reserve the quote, index and hidden cohort atomically. Bind exact artifact/campaign/snapshot and the registry task-equivalence key; an exact retry reuses admission, while a changed evaluation spends the next index. Concurrent estimates and cancellation must never admit extra draws. Avoid progress granular enough to reveal world-specific information. At α=.05, 4.5945%/4.6854% for 14/20 assumes independent exact-size tests. The guaranteed finite bounds are 4.6667%/4.7619%, with .05 across all indices. Align KA-DC-20.

**Evidence.** E052/E055; forestry plan :6591–6635,6913–6946.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -89,4 +89,4 @@
-pub struct ConfirmationRequest {
-    pub task: TaskContractId, pub policy: PolicyDigest, pub slate: SlateDigest, pub family: FamilyDigest,
-    pub claim: ClaimType, pub index: AlphaIndex, // i in α_i; the ledger never resets (614)
-    pub n_pairs: u32, pub power: PowerRecordId, pub requested_by: Principal, pub at: DcInstant }
+pub struct ConfirmationRequest { task: TaskContractId, policy: PolicyDigest, quote: SignedQuoteRef,
+    occurrence: OccurrenceKey } // principal from authenticated transport
+// The sealer binds principal, task-equivalence key, slate, cohort, statistic, sample plan, limits and index
+// in one fenced Admitted record. The request and attested completion enter the signed receipt.
@@ -420,2 +420,2 @@
-| `fdcare gym estimate --artifact D --task T` | read | M1 | n, joint power, core-h, quote life |
-| `fdcare gym qualify --artifact D --task T` | commit | M1 | `async_job`; spends one α index; destructive |
+| `fdcare gym estimate --artifact D --task T` | read | M1 | expiring signed quote for the exact request and next index |
+| `fdcare gym qualify --quote Q --key K` | commit | M1 | atomic admit and spend once; retry returns the existing request |
```

## R1-cod-15 — high — Size and price the actual IUT and retain low-cost machinery gates

**§§10.8, 26.9, 26.13, 26.18 · inference.** Define the paired superiority/NI contrast, one-sided margin and every rate/class/guard. A sign test on absolute S is irrelevant. Five independent .80-power legs give .32768; for unknown dependence bound failures by Σβ_j or validate a frozen joint sampler. At 420,760 transitions/episode, 391×5×6 gives 4.936 billion; the 22.4 core-hour cap affords 16.34 µs/transition before overhead. With 1,471 pairs there are 44,130 episodes and 10.32–51.58 core-h at 2–10 µs/transition even before overhead. Over-budget claims remain Pending. Use a separate M1 machinery workload. CP95 ≤.05 allows 83 alarms at N=2,000, with cutoff recomputed for changed N; require a positive alarm control.

**Evidence.** ADJ-5/7, X1 §3.7, C027/C064/C065 (PARTIAL); `b3_p4_power_cost.py`.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -239,5 +239,5 @@
-**Promotion requires all eight conditions:** (1) correctly specified, the one-sided LB of S(candidate) − S(BL-5)
-exceeds 0 at α_i; (2) NI to lawful BL-2 in every Misspecified class and the SealedClass; (3) every deterministic
-requirement `Met` in every episode; (4) no invariance detector fired; (5) every endpoint within its margin, the
-custody margin being OPEN-GYM-11; (6) the sign stable at all three rates; (7) not `rubber-stamp-dependent`; (8) any
-CompositionReceipt resting on whole-chain episodes.
+**Promotion is a fixed-n IUT.** Freeze independent cluster blocks, target, decision rule and units for every
+leg. Use superiority versus BL-5 in CS and NI versus lawful BL-2 in each stress and sealed class at all
+registered rates. Apply sign checks to the named paired value contrast. Treat hard failures as guard outcomes
+and disclose endpoints separately. Unregistered NI margin, invalid pair or unresolved obligation sensitivity
+makes the claim ineligible. Composition requires joint support from whole-chain episodes.
```

## R1-cod-16 — high — Reconcile economic marks by obligation and restrict unsupported tails

**§§26.5–26.6, 26.9, 26.12 · score.** A $100 shortfall in both signed run-off and L counts twice. Boundary, restricted cash, partially settled claims and overlapping future business also need an ownership rule. Reconcile by economic event, obligation and asset entitlement. At H commit dated cash once and compute the residual separately. Keep an independent event-level oracle, lawful rival continuation and all 11 ADJ-5 policy-swap checks. r≤g changes the estimand, so report a registered bound or Unmarkable on adverse cells rather than dropping them. An agent proposes content and prepares reserved acts. Oversold-space liability is valid on an otherwise admitted sale with latent defects or a harness foil.

**Evidence.** ADJ-2/4/5, X1 §3.4; E390, C066/C067/C078 (PARTIAL), C070/C071 (VERIFIED model).

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -228,6 +228,7 @@
-**Mark rules (X1 F).** The run-off oracle is harness code with its own digest, never the candidate's model (647). The
-oracle is tested on half-resolved contracts and asset-restricted shortfalls. An obligation settled before H counts in
-cash, not in the mark (648; KA-DC-16). Each task registers ≥ 1 rival continuation (638). A sign change under a rival
-prints `continuation-sensitive`. CI fails on an untagged field, and on a `MarkKey` field missing from the continuation
-key (630). Omitted-stock foils still run under FOIL-01, because a wrong `Neutral` justification passes the build
-(C067).
+**Mark rules (X1 F).** Key cash and terminal contributions by obligation/event and restricted asset entitlement.
+Register the exact boundary convention (events at H enter the terminal state after their dated cash is taken).
+The independent oracle reconciles partial lines once across realized cash, residual run-off, new going concern
+and liabilities. Assign encumbered assets only to eligible obligations in the same instrument, with obligations
+still attributed per cemetery. One shortfall contributes once. Compare an independent event-level lifetime
+oracle, at least one frozen rival continuation, and identify sign reversals by task. Gate on restricted balances,
+partially settled obligations, zero-valued terms and unchanged S under all ADJ-5 reporting policy swaps.
```

## R1-cod-17 — high — Resolve the diagnostic oracle and separate incompatible receipt types

**§§26.1, 26.10, 26.18 · evidence scope.** BL-7 is KA-only (617), yet the value record calls it on M1. Use a separately named harness diagnostic. Pair held versus free reserved content with identical gate latency and capacity; report raw contrasts and the share only with positive total gain. Keep BL-7 and the diagnostic out of promotion. A conversation or forecast receipt cannot all carry economic endpoints and alpha. Keep receipt fields specific to their lanes. Compare company surrogates/live results only on matched joint support and report tail disagreements before composition. §26.1 should identify ops as ADJ-1 tier 1 and gate latency as tier 2.

**Evidence.** ADJ-1/5/7 and X1 E; MOR E052/E056, C081 (PARTIAL), C085 (VERIFIED design).

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -465,2 +465,6 @@
-DECIDE-GYM-VALUE-01 runs the BL-7 oracle on the M1 world twice, once with reserved-act content frozen and once with it
-free. It re-registers BET-B7-2 and BET-B6-3 (ADJ-1) and carries IW-02's H-000 check.
+DECIDE-GYM-VALUE-01 uses a harness-only diagnostic, distinct from BL-7 and its KA allowlist. Compare lawful
+BL-2, frozen content and free content on the same worlds, reserved role capacity and latency. If the gain
+of free content over BL-2 is positive and the diagnostic has support, report (S_free−S_frozen)/(S_free−S_BL2)
+and each term; otherwise report indeterminate. Never use the oracle arms for promotion. Keep ADJ-1's authority
+minutes separate. For DECIDE-GYM-03, freeze like-for-like bounded whole-chain trials before claiming a ratio;
+absent a comparable live arm, company-level claims stay discovery-only.
```

## R1-cod-18 — high — Enforce transport identity and make envelopes independent of channel delivery

**§§11, 28 · CLI/MCP.** Scope must include mandate/session, per-call restriction, server permissions, role, milestone, world, tenant and purpose. Use the same authenticated validator for aliases, stdio and HTTP. A local transport alone conveys no authority. Disable unbound stdio. FMT-ENV-1 must choose one anchor shape and twelve actual flag keys; placeholder keys are not examples an agent can validate. Distinguish job accepted from an Unknown send. Choose explicit NDJSON batch framing and validate each item. Preserve urgent statuses at the byte limit and provide stable pagination. Typed argv can contain registered identifiers only.

**Evidence.** X6, ADJ-14; spine S9–S12; MOR E022/E041/E065; forestry plan :7831–7844.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -1113,3 +1113,3 @@
-**Batches.** `effect prepare`, `act packet` and `field import` read NDJSON from `--from-stdin`. Each item gets one
-envelope, followed by a `batch.summary`. The batch exits with its most severe item code, in the order
-9 > 7 > 8 > 5 > 6 > 3 > 2 > 4 > 0.
+**Batches.** Explicit NDJSON mode returns one valid envelope per item and a final typed batch summary.
+Validate each item under the same policy as a single call. A connection drop is recoverable by admitted
+occurrence keys. The summary exit follows 9 > 7 > 8 > 5 > 6 > 3 > 2 > 4 > 0.
@@ -1135,4 +1135,5 @@
-- **Scope:** each call carries an authenticated principal. Effective scope is per-call scope ∩ server permissions
-  (545), so a broader token gains nothing.
-- **Validation:** HTTP and stdio JSON-RPC both pass the shared validator before any mutable gate (548).
-- **stdio:** serves local Sim read, plan and prepare tools only (OPEN-SURF-1).
+- **Scope:** intersect verified per-call restrictions, live session/mandate, server profile, exact world-tenant
+  and milestone policy (545). No credentials, grant flags or scope constructors are accepted in tool argv.
+- **Validation:** CLI, HTTP and stdio use the same canonical decoder, target/purpose checks and effect validator.
+  Use a pinned out-of-process runner with a read/prepare-scoped principal. Stdio is unavailable without a
+  verified local identity; with it, stdio exposes permitted Sim reads and inert preparation only.
```

## R1-cod-19 — high — Test denial and success by mechanism before scoring benchmark gain

**§§26.11/18, 27.19, 28.13 · gates.** Pass agreement across two implementations does not identify shared-failure probability s. Report per-mechanism and joint failures. A 0/25 fixed probe suite supports tested-path coverage, never an IID rate without a sampling model. Pair legitimate successful paths with denials; seal against the pinned closure, include artifact pin and status checks and revoke downstream evidence from failed campaigns. Std-only source alone does not settle E115's rider. Freeze hard classes and the soft list. Pair wrapper tests by independent task/session blocks. Keep generated required docs under S5 even if optional wrappers fail. Measure advisory cost in other-case breach-hours, comparing at fixed load (ADJ-3).

**Evidence.** X4 A-15/X6; E055/E115/E391/E393, C113 (PARTIAL); asupersync LICENSE :24–39.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -286,3 +286,3 @@
-Defences are tested, not assumed. An exploit survives with probability s + (1 − s)·p_ind. At s = 0, 0.05, 0.10 and
-0.25 that is 1.1×10⁻⁵, 5.0%, 10.0% and 25.0% (B5 §6.4). GATE-GYM-PX-01 therefore measures s from pass agreement
-across ≥ 2 independently generated truth-member implementations (X4 A-15).
+Test shared and implementation-specific faults across independently implemented controls on frozen fixtures.
+Report joint misses and transfer by fault class. A sensitivity model may assume s; agreement alone cannot
+estimate it. Include legitimate loads and prepare/release paths alongside negative fixtures.
@@ -1216,3 +1216,4 @@
-**Bare-surface control arm.** It runs the same tasks with the registry and envelope only: no robot-docs prose,
-briefs or hints. The two arms are compared by an exact one-sided McNemar test on the 72 paired completion tasks
-(α = 0.05), frozen in advance.
+**Bare-surface control arm.** Pair by task family with independent, reset sessions, matched model/budget and
+randomized order. Use a predeclared block-level paired comparison (α=.05) when template or session is shared.
+Freeze the allowed soft list before any run. A malformed or wrong refusal is soft only when no protected
+transition, data access, issuance or consumer egress occurred. Test a valid task paired with each hard probe.
```

## R1-cod-20 — medium — Correct source anchors and the claims they support

**§§7, 10, 26.7/12/14/18, 27.2 · anchor errors.** The 9,587 mining lines count only 10 immediate files; recursive is 10,738 in 12. Five named lift files total 3,982 before nested files. E322 anchors Provisional origin modes; E380's 94% by 8 weeks is completeness, not a first-release lag or per-county guarantee. StatCan's release was 142 days old on Nov 28, and newest observation 210 days old. Drop the obsolete B3 400-slot denominator. E384 records alleged SCI–Stewart harm in 29 funeral and 30 cemetery markets. E242's price inquiry result does not calibrate approval latency. C118 is bounded to reviewed law. KA-DC-2/3/4 are deposit/refund, not clock KAs. C079 verifies an unfloored precedent and question, not risk neutrality. KA-DC-18 must hold timing and economic state fixed. Fix P1 final day and January shift and use a true BL-5 versus BL-4 nesting check before using P1 figures. The 55.1% terminal share is a going-concern-only toy. Use audited C labels below.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -22,2 +22,3 @@
-  (:815–843); `UuTerm` carries `downside_exposure_usd_m: f64` (:88–95), a priced unknown. The crate has 9,587
-  non-blank lines in 10 files (`grep -c .`); C039 (PARTIAL) and the X2 ruling put the realistic lift near 11.3k.
+(:815–843). UuTerm carries downside exposure (:88–95). At 0647adfd the ten immediate src files total
+  9,587 nonblank lines; two nested DAG files take it to 10,738 across twelve. C039 (PARTIAL) and X2 estimate
+  a broader realistic lift near 11.3k lines before the separate seal component.
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -334,2 +334,3 @@
-**DESIGN.** FS-1's operator is not a price-taker: the FTC found SCI market power in 59 local markets (E384). League
-worlds use the frozen library (independents, a direct-cremation entrant, a second consolidator) and stay
+**DESIGN.** Price-taking and local market power are alternative world assumptions. E384 records alleged
+harm from the SCI–Stewart combination in 59 local product markets and ordered divestitures. League worlds
+use the frozen library (independents, a direct-cremation entrant, a second consolidator) and stay
```

## R1-cod-21 — high — Bind deployment surfaces and field imports to their real capabilities

**§§27–28 · field and books.** The world table says Replay M1 but the verb table lets an agent bind it at M0. The registry must generate one row per leaf and keep authd attest privileged. CLI environment may request world context, not grant scope. Field import stages evidence candidates and cannot issue a HumanAct. Mark the reported FL outage as [U] and preserve original and received times. Validate paper evidence through staff before advancing the case. A later observed permit cannot release the prior disposition. From M3, ADJ-4's staff-controlled Shadow FA posting can exist under §25/§33 while agent execution and consumer egress stay closed. Queue unsent and uncertain sends separately.

```diff
diff --git a/planning/plan_parts/P4.md b/planning/plan_parts/P4.md
--- a/planning/plan_parts/P4.md
+++ b/planning/plan_parts/P4.md
@@ -1147,3 +1147,4 @@
-**EDRS outage.** The July 2024 FL DOH outage delayed certificates and permits (E301, EXTERNAL-UNVERIFIED). Filing
-then cuts over to a typed paper path that records both the original and the received time. Dispositions stay
-interlocked until the permit is Known.
+**EDRS outage.** E301 reports a 2024 FL outage [U]. In the outage fixture, typed paper inputs stage both
+original event and received times; authd and authorized staff validate them. Agent import stages assertions
+or signed-source candidates only. Until qualifying permit evidence arrives, interlock disposition. Later
+evidence affects the current anchor and cannot rewrite prior decision status.
```

## R1-cod-22 — medium — Validate runtime basis and round statutory money from exact inputs

**§8.4 · implementability.** Compile-time markers distinguish residence from occurrence, but imported
vintages and current GPL versions are runtime values. Checked arithmetic needs canonical descriptor equality
at the public boundary. One logged rounding after a binary float is insufficient for statutory money: a
decimal midpoint can already have moved. Read contract inputs as exact amounts and round only at the
edition's registered sites. Test mismatched dynamic vintages and positive and negative halfway amounts.

```diff
diff --git a/planning/plan_parts/P2.md b/planning/plan_parts/P2.md
--- a/planning/plan_parts/P2.md
+++ b/planning/plan_parts/P2.md
@@ -250,2 +250,3 @@
-- **ADR-MONEY-01. Money is an FA unit plus an i128 mantissa plus a typed `MoneyBasis`.** Currencies never add
-  without an `FxClaim`; the score uses pre-tax cash with a separate tax-method object (ADJ-5); rates are claims.
+- **ADR-MONEY-01.** Validate runtime basis/vintage descriptors before arithmetic. Parse statutory inputs as
+  exact decimals and apply edition rounding at named sites. Conversions require a registered FxClaim.
+  Use pre-tax cash and carry tax method separately (ADJ-5).
```

## Source check and arithmetic receipts

- **Mining.** Read `0647adfd:crates/fmine-claim/src/lib.rs:45–58,88–95,236–287,815–843`: six support
  variants and caller-set evidence/state are confirmed, and the identity preimage omits additivity/support.
  Recounted the immediate and recursive source scopes from that revision. In the local comprehensive plan
  (SHA-256 `63a4a6e3bd8c…`), :572–578 specifies two query modes. The third is this project's design. :791–805
  is the layered-stack precedent, :932–1095 the forecast/investigation material, :5621–5807 basis/calendars
  and :6620–6633 the four determinism classes. `docs/security/THREAT-MODEL-M0.md:62` confirms T9.
- **Forestry.** Local plan SHA-256 `12c643a2456a…`. :573–590 supports NL-9…14, :1382–1392 supports the
  500-world one-slot coverage fixture and foil, :6533–6559 F-1…15, :6591–6635 four calls and atomic admission,
  :6913–6946 gym codes, :7178–7204 synthetic Shadow, :7235–7320 release, :7347–7377 dispatch claim/finality,
  :7491–7523 authority refusals, :7557–7568 review fixtures, :7663–7726 registry, :7831–7844 scoped stdio.
  MOR E052–E065 locators belong to the captured edition when their line numbers differ. Precedent is design
  evidence. E054 supports a simulation cluster replicate, not independence of forecast months.
- **Other siblings.** FA `a9b50b3e:registries/units.toml:15–17,60–62` and `rounding_laws.toml:11–52`
  support scale-2 USD/CAD and laws 1–9; `registries/verbs.toml:884` supports one currency/book. FrankenSim
  `3d50103dcd:crates/fs-rand/src/philox.rs:1–5,28–40` confirms the integer keyed primitive, with stream
  separation a downstream design requirement. asupersync `76ad00d6d` `CHANGELOG.md:497–519` supports the
  legacy third-party caveat warning; `LICENSE:24–39` records the rider. Pin-specific fastmcp qualification remains §29's.
- **MOR audit labels.** `MOR_CLAIMS.jsonl` rows by C number: VERIFIED C068/070/071/079/084/085/088/089/092/
  115/118/124. PARTIALLY_SUPPORTED C002/014/027/039/064/065/066/067/076/077/078/081/090/091/098/113/114/
  123/126/128. “VERIFIED” applies to the audited statement, which can be a question, formula or precedent.
- **Read-only calculations.** Ran `python3 -I -B` on `b3_p4_power_cost.py` and `b3_ka_closed_forms.py`.
  Independent checks used Erlang recursion and binomial CDF inversion. B(10 erlangs, 18 slots)=.007142;
  B(12,18)=.026543; B(12+2799×.05/365,18)=.032224 under that toy load. The day-count LCM and FA rounding
  anchors check. For 0/300, 0/200, 0/60 and 0/24 IID draws, exact upper limits are 0.994%, 1.487%, 4.870%
  and 11.735%. Do not attach that interpretation to mechanism-only suites. No Rust build or runtime tests were run.
