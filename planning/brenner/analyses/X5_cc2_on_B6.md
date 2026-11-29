# X5 — Cross-examination of B6 (obligations, law, ethics, accounting pack)

| Field | Value |
|---|---|
| Pass | X5, Phase 5 wave 1. Attacker pane `cc_2`. Target `analyses/B6_obligations_law_ethics.md`, written by a fresh-context Claude subagent (same-family exception). |
| Operators | † Theory-Kill · ✂ Exclusion-Test · ⊘ Level-Split · ⊞ Scale-Check |
| Inputs read | B6 end to end (813 lines); `intake/MO-X-cross-exam.md`; `intake/question_of_record.md` (grep); `MOR_CASE.md` (36 E-rows traced; the load-bearing ones are in §1). Sibling passes for the seams only, at the line ranges cited in §5. Digest R4 (`:316-317, :363-377, :457-460, :524-538, :683-688, :759, :815-831`). |
| Primary sources (read-only) | franken_accounting at HEAD `a9b50b3e8103` (equal to B6's pin; 36 dirty working-tree paths, as B6 recorded): `fa-journal/src/{genesis.rs, entity.rs, rea.rs, external_subledger.rs, intercompany.rs, closing.rs, dimension.rs}`, `fa-cli/src/external_subledger.rs`, `fa/src/consolidation.rs`, `registries/{verbs,relationship_bases,account_types,invariants}.toml`, FA plan `:654, :731`. Forestry plan `:1532, :4674-4685, :4725-4727, :5059-5061, :5824, :6612-6618, :6717, :7381` (forestry is not a git repository; lines are as read on 2026-11-28). Mining plan `:4407`, working tree of 2026-11-28. |
| Executions | `python3 -I deliverables/scripts/b6_kat_and_scale_checks.py` (sha256 `68aecef35803`): prints `RESULT: ALL PASS`, 64 `PASS` lines, 0 `FAIL`. Separately, inline `python3 -I -` arithmetic (T9 power, coverage share, entity counts, posting load, binomial bounds). No files were written apart from this one. |
| Beads dispositioned | `bb-s4l`, `bb-w3g`, `bb-zpc`, `bb-y81`, `bb-r12` (§8) |
| Labels | VERIFIED / WRONG / UNVERIFIABLE (locator audit) · **[U]** not verified locally · DESIGN = my proposed fix |

## 0. Verdict

- **B6's core holds.** I uphold all five of its verdicts:
  - D survives;
  - A and C are downgraded;
  - B and E are killed.
- **The arithmetic reproduces.** The KAT/scale script prints ALL PASS, T9 gives 80,279 provider-years, the 0/n binomial bounds check out, and 566/1,485 = 38.1% is right. The FA code locators are accurate: 11 of 11 opened lines say what B6 says.
- **Nothing B6 killed deserves resurrection.**
- **Two premises B6 treats as settled are not:**
  1. **"Every other legal or price utterance is unrepresentable" (§6.4) is false once a free-text model talks to a family.** B3's live lane puts an LLM in "intake call, GPL question, arrangement conversation" units and scores "no legal misstatement" at a 1.5% bound (B3:468, :539). B7 has `utter draft` and `utter run` (B7:746). Types can bind actions; they cannot bind sentences. The MO hard rule holds by construction only if every byte sent to a consumer comes from the template/GPL kernel. **AMEND (decisive).**
  2. **The real-world law lane needs two humans, and nobody has named a second.** An edition reaches `Verified` only with a curator and a different verifier, both `HumanId` (INV-LAW-3; §6.2 type). OPEN-B6-9 names no verifier, and neither the question of record nor MOR_CASE mentions counsel or a reviewer. Unless a non-author human verifier exists, KILL-LAW-1 fires at M2 by construction, and FS-1 is Sim-only from day one. **AMEND (decisive): this is an M0 entry gate, not an M2 surprise.**
- **Four integration claims are wrong:**
  1. Refusal numbering is not "reconciled with B7 and the spine": 301 is forestry's and B7's MNPI wall.
  2. Ten codes break E022's family-to-exit rule.
  3. B6's 9 hard-false flags and B7's 10 share only 6 names.
  4. B6's reserved-act list omits three acts that E399 or B7 reserve: case acceptance, posting approval and preneed contract execution.
- **The trust-topology seam (B1 vs B6).**
  - **On FA, B6 is right.** One functional currency per book (`verbs.toml:884`) means B1's single 216-entity book cannot hold Canada, so pack consolidation is needed under any topology.
  - **On law, neither is right.** E253's deposit and minimum-fund rules accrue per cemetery, but no local source says the trust *instrument* must be per cemetery. "Never pooled" is a fail-closed default, not a statute.
  - **Resolution (⊘).** The synthetic FS-3 book uses master trusts with a per-cemetery `fund` value plus control C4. Per-cemetery entities become mandatory for the first real tenant whose trust instruments or statutes require them.
- **Smaller corrections:** verified coverage is about 2.5% (not 1.18%); about 82–88% of location × topic cells render Indeterminate in Real (not 62%); KILL-ACCT-1 kills on mining's 2 s *target* (mining's kill is 10 s); T12 cannot fail; B3's P1b probably already falsifies BET-B6-3, which names no consequence.

## 1. Locator audit (24 sampled; load-bearing first)

| # | B6 claim | Locator | Status | What the source says |
|---|---|---|---|---|
| 1 | `MAX_ENTITIES = 256`, codes ≤ 32 B, enforced at genesis | `fa-journal/src/genesis.rs:110-111, 289-292` | VERIFIED | `const MAX_ENTITY_CODE_BYTES: usize = 32; const MAX_ENTITIES: usize = 256;` and "a book declares at most {MAX_ENTITIES} legal entities" |
| 2 | Balance law per `(unit, legal_entity)`; no leg invented across entities | `entity.rs:11-14` | VERIFIED | Same text, plus "cross-entity entries balance each entity through its intercompany due-to/due-from accounts". B6's two-sided deposit (OC and TR each balanced) complies |
| 3 | `entity add` lifts a genesis-declared code and records `formed`/`dissolved` | `registries/verbs.toml:876-886` | VERIFIED | Lines 877–884 |
| 4 | `formed >= dissolved` refused | `rea.rs:1171-1183` | VERIFIED | Refusal "Appendix A LegalEntity (formed < dissolved)" |
| 5 | No post-time check that a leg falls inside an entity's life span (T7) | grep | VERIFIED (narrow) | `rg -w dissolved crates/fa-journal/src` hits only `rea.rs` (spec and validation); `post.rs`, `batch.rs` and `entity.rs` never read it. Guard 505 and UA-FA-21 stand |
| 6 | `dimension constrain` sets only an allow/forbid policy; FA enforces no per-dimension balance | `verbs.toml:896` | VERIFIED, with a nuance | The `fund` dimension's balances are *preserved* through year-end close (`closing.rs:7`, `dimension.rs:1255-1259`), but no post-time per-fund balance law exists (`invariants.toml` has no `fund` row). A master trust with `fund` gives per-cemetery TB rows but no FA-enforced segregation |
| 7 | External rows carry opaque digests; 128 rows / 8,192 B | `external_subledger.rs:10, :38, :40` (E081) | VERIFIED | — |
| 8 | CLI detail rows accept `entity` and `party` only | `fa-cli/src/external_subledger.rs:104-114` | VERIFIED | Fields are `source_digest, account, side, amount, entity, party`; no `dimensions`, although the kernel row has them (E081). This supports UA-FA-01 |
| 9 | Consolidation reads only `Owns` | `fa/src/consolidation.rs:331` | VERIFIED | `let RelationshipKind::Owns { pct } = edge.spec.kind else { continue; }`. The header (`:17-19`) adds: "Consolidation across books … stay with fa-76hy" |
| 10 | VIE basis exists as a `CONTROLS` edge | `relationship_bases.toml:29-34` | VERIFIED | `variable_interest_primary_beneficiary`, ASC 810-10-25 |
| 11 | Statistical `EACH` single-sided legs | `account_types.toml:17-24` | VERIFIED | — |
| 12 | Forestry `RequirementEffect` has six kinds | forestry `:4725-4727` | VERIFIED | — |
| 13 | ADR-OBL-02 "law is never priced" | forestry `:4674-4677` | VERIFIED | Refusals 409 and 408; "priced law teaches fine arbitrage" |
| 14 | World gating "extends forestry ADR-ACCT-05" | forestry `:5059-5061` | VERIFIED as an extension | ADR-ACCT-05 covers *tax* rules only ("a `[U]` rule runs in Sim only"). B6 generalizes it to all law, and labels the generalization as such |
| 15 | Unregistered act defaults to reserved (OPEN-AUTH-2) | forestry `:6717` | VERIFIED | "unregistered = signature act" |
| 16 | Forestry puts the FA bridge at M4 | forestry `:7381` | VERIFIED | — |
| 17 | "Never fork FA, never build a GL" | mining `:4407`; E033 | VERIFIED | B6 §1's "FA is the only book of record (E033)" paraphrases this; E033 itself is mining's kill text |
| 18 | FL ch. 2026-50 amended §497.459 | R4:818 | VERIFIED | "FL ch. 2026-50 amended §497.459 this year" |
| 19 | 39/278 warning letters; 73 (26%) gave no prices after hours; $51,744 per violation | E242 | VERIFIED | The penalty figure is R8's; R7 says "~$50k" |
| 20 | 15,401 homes (association claim); BLS median $55,010 | E237 | VERIFIED | — |
| 21 | 1.5–4.0 × 10⁻⁴ per provider-year; 15–20k providers | E304–E305 | VERIFIED | T9 recomputed: **80,279** provider-years |
| 22 | Colorado cremationist licensing from 2027-01-01, labelled FACT (T3, §1) | E264 | **WRONG label** | E264 is class `EXTERNAL-UNVERIFIED` (snippets). It should be [U] |
| 23 | Verified now: "≈ 10 cells = 1.18%" (T2) | B6 §6.2 table; E249–E253 | **WRONG (undercount)** | B6's own table plus the CA, NY and ON rows give about 21 Verified (jurisdiction × topic) cells: FL 4, TX 6, CA 4, NY 3, ON 4. That is **2.49%** of 845. The verdict is unchanged |
| 24 | "Refusal numbering reconciled with B7 and the spine; exits follow E022 / E062" (§6.6) | forestry `:6616`; B7:538-539, :745; E022 | **WRONG** | Forestry and B7 keep **301 = MNPI wall**; B6 uses 301 = ReservedActByAgent. E022 maps families to exits as 1xx/2xx → 3, 3xx/4xx → 7, 5xx → 8 or 6. B6 breaks this for 117 (7), 121 (7), 210 (4), 212 (7), 213 (7), 490 (3), 493 (3), 502 (4), 503 (3), 504 (3) and 505 (3) |

- **Traced, no defect:** 17,106K (R4:831), 109,152 (R4:759), 4.83/0.24 (R4:316-317), 8.73/16.11 (E217), 101.3%/88.8% (E215), 566/1,485 and 172/500 (E202–E203), 46 US jurisdictions and 489 US cemeteries (E200), TX 40% (E253).
- **Minor:** the script prints 64 `PASS` lines, not the "68 checks" in B6's header. No `FAIL`.

**Score: 21 VERIFIED, 3 WRONG, 0 UNVERIFIABLE.** None of the three wrong items reverses a verdict. Item 24 breaks the shared refusal registry.

## 2. Attacks on the survivor and the design

### 2.1 ⊘ "Unrepresentable" consumer speech (§6.4, G-UTTER, CONS) — AMEND, decisive

- **B6's claim.** The only agent relays are `deliver_published_document{digest}` and `quote_gpl_item{gpl_version, item}`. "Any other legal or price utterance is unrepresentable."
- **Counter-evidence from the siblings:**
  - B3:468 runs a live lane with an "LLM per independent unit (intake call, GPL question, arrangement conversation)" and requirement-only scoring of "no legal misstatement (E242)".
  - GATE-DC-GYM-LIVE-01 passes on 0/200 misstatements, which is a **1.5%** 95% upper bound (B3:539).
  - B7's kernel is deterministic (`fdcare-core::utter`, B7:278), but its verbs include `utter draft` and `utter run` (B7:746).
  - An LLM emitting free text can say "embalming is required by law", which is exactly the E242 finding. A type system cannot prevent that sentence. A 1.5% bound is a measured rate, not structural prevention, and the MO hard rule ("never … state a legal requirement to a consumer without a licensed human") is stated as a structural rule.
- **Fix (DESIGN).** Split the channel, not the model:
  - **Consumer-bound bytes** come only from the template/GPL kernel. The LLM may choose `template_id` and typed slots, such as GPL item ids and dates. It never sends free text to a consumer.
  - **Free text** is allowed to staff only.
  - B3's misstatement gate then tests template content and slot binding. Sharing one kernel with B7 makes "unrepresentable" true by construction.
  - If B3 or B7 keep free-text consumer output, B6 must withdraw the word "unrepresentable", and the plan must say that hard rule 1 is enforced probabilistically. I recommend against that.
- **[U]** The telephone provision probably reaches beyond verbatim item quotes (e.g. package totals). Serve those as KAT-tested template arithmetic, never free generation.

### 2.2 † Edition verification has no second human — AMEND, decisive

- **The chain.**
  - `Edition{curator: HumanId, verifier: Option<HumanId> /* must differ */}` and INV-LAW-3 make two humans a precondition for `Verified`.
  - Gating says only Verified editions run in Shadow or Real (§6.2).
  - KILL-LAW-1 closes FS-1's Shadow and Real lanes if the minimal set is not Verified by M2.
  - BET-B6-4 assumes the 13 FS-1 cells "curate … within one quarter of curator time".
- **The hidden premise.** Someone other than the owner is available to verify.
  - `rg` over the question of record and MOR_CASE for counsel, lawyer, attorney, reviewer, team or solo finds no staffing statement. OPEN-B6-9 leaves it open.
  - **If no second human exists, KILL-LAW-1 is certain, not contingent.**
- **Fix (DESIGN).**
  - Make GATE-LAW-VERIFIER-00 (M0) the condition that a named non-author human verifier exists for the FS-1 state: counsel, or a licensed funeral director in that state.
  - If it fails, the plan declares FS-1 Sim-only from M0 and stops budgeting Shadow/Real law work. Pretending otherwise until M2 is the loss item the session was convened to avoid.
  - Agent-only verification (curator and verifier as two model families) is refused: an LLM-derived edition is `Assertion` (E017; refusal 211).

### 2.3 ✂ T12 cannot fail — DOWNGRADE the test, not D

- L3 is defined as "everything unverified, unsupported or unknown", so every class lands somewhere by definition.
- The T12 table fills two or three level columns for 20 of its 24 classes. Class 1, for example, has an L1 amount, an L2 withdrawal and an L3 "uncurated". The table shows aspects split across levels, not "exactly one level" per class.
- **D actually rests on:**
  - T9 (outcome scoring has no power);
  - T2/T3 (coverage and drift);
  - the §4 harm-falsifier: "an obligation that must be decided automatically at runtime to avoid harm …".
- **I tried to fire that falsifier and failed:**
  - An after-hours refrigeration failure has an L1 alarm and an L2 human response.
  - An EDRS outage blocks disposition (L3, refusal 124), which delays but does not harm.
  - After-hours telephone price questions are covered by L1 relays (§2.1).
- **Fix.** Restate the rule per **aspect** (computation → L1, determination → L2, unknown → L3) and drop the "24 of 24" claim.

### 2.4 ⊞ Coverage and L3 size — AMEND numbers, verdicts unchanged

- **Verified cells** are about 21 of 845 (2.49%), not 10 (audit row 23).
- **Funeral-home locations.** 61.9% are in unverified jurisdictions, as B6 says. But the five verified jurisdictions verify only 4–6 of 13 topics each. Weighting by location, the share of location × topic cells that renders Indeterminate in Real is **82.4–88.3%** (inline arithmetic: 0.619 + 0.381 × (1 − v/13), for v = 6 down to 4).
- **Consequences:**
  - KILL-LAW-3 (FS-3 law Sim-only) is more likely than §4 item 2 implies.
  - FS-3's "regulatory exposure by state" is, honestly, a coverage map about 85% blank.

### 2.5 † Refusal codes and exits — AMEND

- **301.** Renumber B6's 301 into B7's new 33x range; B7 owns 3xx (B7:537). Keep forestry's 301 as the MNPI wall.
- **Exit-code violations.** Either move the codes or accept exits per E022:
  - 117 (vulnerability taint) and 212/213 (PII) are safety refusals. Move them to 3xx (exit 7), or keep them in 1xx/2xx with exit 3.
  - 121 (IdentityChainBroken) at exit 7 is right in substance, so move it to 3xx.
  - 490/493 (4xx) need exit 7 to match B7's 46x utterance guards in the same family (B7:745). Exit 3 is wrong.
  - 502–505 (5xx) need exit 8 or 6.
- The plan must have one `registries/refusals.toml`, compared in both directions as E022 requires. B6's catalogue is currently a fork of it.

### 2.6 † Hard-false flags — AMEND

| Flag | B6 §6.7 | B7:742-744 |
|---|---|---|
| execution_authorized, regulatory_compliance_claim, trust_funding_claim, identity_verification_claim, disposition_authorization_claim, consumer_disclosure_claim | ✓ | ✓ |
| remains_release_claim | ✓ | — |
| saleability_claim / inventory_saleability_claim | `saleability_claim` | `inventory_saleability_claim` |
| financial_statement_claim | ✓ | — |
| custody_attestation_claim | — | ✓ |
| care_fund_adequacy_claim | — (lexicon only) | ✓ |
| legal_requirement_statement | — | ✓ |

- Both passes say the spelling is "frozen at the spine". The flags are golden-tested constants, so two lists cannot both ship.
- **DESIGN.** Ship the union of 12, spelled `inventory_saleability_claim`.

### 2.7 ✂ Reserved-act list — AMEND (union, one owner)

| Act | MO hard rule | E399 | B6 §6.4 | B7:27, :310-318 | B2 (mine) |
|---|---|---|---|---|---|
| Accept case / confirm custody instructions | — | ✓ | **missing** | ✓ | ✓ AcceptCustody |
| Verify decedent identity | ✓ | ✓ | ✓ | ✓ | ✓ |
| Sign custody transfer | ✓ | ✓ | ✓ | ✓ | ✓ |
| Removal (transport of the decedent) | — | — | **missing** | ✓ (B7:310) | — |
| Verify authorizing agent; authorize cremation/AH/NOR/embalming/interment | ✓ | ✓ | ✓ | ✓ | ✓ (single act) |
| Release to retort or grave (cremation start) | ✓ | ✓ | ✓ | ✓ (B7:311) | ✓ |
| Release decedent or cremated remains | ✓ | ✓ | ✓ (cremated remains only) | ✓ | ✓ |
| Trust withdrawal | ✓ | ✓ | ✓ (dual) | ✓ | ✓ |
| Refund from trust; escheat | (money) | — | ✓ (dual) | — | **missing** |
| Approve FA postings | — | ✓ | **missing** (the evidence triple has a review, but it is not a registry row) | ✓ | — |
| Publish GPL or price list | ✓ | ✓ | ✓ | ✓ | ✓ |
| State a legal requirement to a consumer | ✓ | — | ✓ | via utterance kernel | **missing** |
| Set `saleable`; reclamation; disinterment | — | ✓ | ✓ | `saleable` | ✓ (no disinterment) |
| Preneed contract execution | — | — | **missing** | ✓ | **missing** |
| EDRS and permit filing | — | — | ✓ | EDRS signatures | **missing** |
| Adopt policy object; investment or spending policy | — | — | ✓ | — | **missing** |

- **DESIGN.**
  - `reserved_acts.toml` holds the union of 16 rows.
  - B6 owns the `legal_basis` and `actor_role` columns. B7 owns the schema, `fdcare-authd` minting and enforcement. B7:740 currently lists the registry as its own, and B6 §6.4 as B6's; both claims must be resolved into this split.
  - B3 recomputes gated acts per case after adding acceptance, removal and contract execution. B3:105's "6–7" becomes about 8–9 for an at-need cremation, and its ≈19,000/yr (B3:24) rises with it.
  - My own B2 enum is also incomplete. I note it here, though B2 is not on trial in this pass.

### 2.8 ⊘ Guards and T9 — UPHOLD by construction, AMEND measurement

- **T9 is right for real catastrophe rates.** For B5's TX analog (5 homes + 2 cemeteries), expected events are 0.011–0.028 per 10-year episode, which makes the point stronger.
- **But T9 conflates the real-world rate with what Sim can inject.**
  - The reference class is mostly *human* error: wrong decedent, wrong tag, unauthorized signer (E300, E294).
  - B7's sealed HumanActModel already samples "latency, error, refusal, override and rubber-stamp rates" (B7:293).
- **DESIGN: add GATE-LAW-CONTAIN-01 (M2).**
  - Inject human-origin errors from the HumanActModel error family into FAKE, UNAUTH, CUST and STOR worlds.
  - Deterministic chain, clock and authorization checks must catch 299/299 before disposition, a bound below 1.00%.
  - Print the result as an endpoint, never as a reward.
  - This measures what B6 calls unmeasurable without pricing anything.
- **GATE-LAW-GUARD-01's bounds hold only relative to the plant generator.** 0/20 → 13.9% and 0/299 → 1.00% (both reproduced) bound the bypass rate *over the distribution of planted attempts*. Plants must be seeded draws from a declared mutation grammar, such as X-B2-2's count-conserving swap and clock schedules. Otherwise the bound describes 20 hand-picked cases, not a rate.
- **Coverage of the X-B2-2 failures.** B6 pairs G-CUSTODY (count conservation) with G-IDCHAIN and G-HOLD. That covers both failure modes X-B2-2 showed count conservation alone cannot see. UPHOLD.

### 2.9 ⊘ Lawful BL-2 and infeasible worlds — AMEND

- **BL-2's cost card.**
  - BL-2 "keeps industry economics, with every L1 requirement met by construction" (§6.3). B3:438 sets BL-2 to SCI-2025 ratios.
  - Observed economics include the cost *saved* by observed non-compliance: 26% of after-hours callers got no prices (E242).
  - A BL-2 that is lawful but carries industry cost ratios gets compliance for free. Some of the candidate's measurable lever, cheap lawful after-hours disclosure, then vanishes. Alternatively, if BL-2 pays for real coverage, that value appears unlabelled.
  - **DESIGN.** BL-2 carries an explicit, labelled compliance-cost line (staffed after-hours line or answering service with GPL relay). The score prints candidate-minus-BL-2 split into compliance-cost and operations components.
- **RequirementInfeasible exclusion.**
  - Excluding worlds where BL-7 cannot meet a requirement conditions the confirmation set on an outcome. It removes exactly the surge and EDRS-outage tails (E301) where policies differ.
  - **DESIGN.** Cap exclusions at 5% of a misspecification family. Above that, the gate fails and the generator is re-declared. In excluded worlds, print breach-hours relative to BL-7.

### 2.10 Accounting: GAAP never scored, policy invariance — UPHOLD, AMEND scope

- **The seam is consistent.**
  - B3's M_runoff is "computed from truth members and contract terms only" (B3:381, INV-DC-GYM-5).
  - B1's compiled projection folds FA-format intents in Sim (B1:28, :590).
  - B6 computes statements from subledger state (§6.10).
  - These are one object under three names. **DESIGN:** B6's `fdc-acct` engines *are* B1's policy compiler, which is the single statement path in Sim, and B1's bet "compiler = FA on 22/22 KAT-DC" is the parity test.
- **Hidden assumption: no corporate income tax in cash.** B3 has no tax term (`rg -i tax B3_gym.md`: 0 hits).
  - If tax enters, the US tax rules on advance payments tie inclusion to the financial-statement revenue that the 11 policy objects set. E258 cites §451(c) and Reg. 1.451-8; the AFS-conformity mechanics are [U].
  - `property_recognition_trigger` and `selling_cost_method` would then move cash taxes, and GATE-ACCT-INVAR-01's "exactly 0" fails.
  - **DESIGN.** State the gate for pre-tax cash. Any tax model must derive taxable income from a tax-method object separate from the AFS policy objects, and must list as named exceptions any rule that links them.
- **PX-DC-REC wording:** "recognition moves no score; the early build's capex and trust-release cash do."

### 2.11 ⊞ KILL-ACCT-1 threshold — AMEND

- **The mismatch.** KILL-ACCT-1 fires at "FA-ACC-09 p99 > 2 s per post at 10⁵ entries (mining's TARGET, E091)". Mining's *kill* trigger is 10 s (E033).
- **Posting load.** At B6's 35,232 posts/yr over 4 books, each book posts about 734 summaries a month. That takes 0.4 h at 2 s, 2.0 h at 10 s and 6.1 h at 30 s, so a monthly batch tolerates 10 s easily.
- **What actually threatens the book** is the linear-latency hypothesis, +1.07 ms per prior entry (R4:530). That reaches about 107 s per post at 10⁵ entries.
- **DESIGN.** Kill on a posting-window budget: a month's summaries certified within 24 h of month end. Use mining's 10 s p99 as a secondary trigger. The 2 s figure stays a target.

## 3. Kill verdicts re-checked

- **H-B6-B (rules-as-code engine), KILL: UPHOLD.**
  - The kill stands on three things: 2.5% coverage (the corrected figure), drift within a year (R4:818; E250) and the normative ADR-OBL-02 (forestry :4674-4677).
  - T4's $934 is decorative. It treats a single Feb–Dec 2023 sweep (E242) as an annual audit probability and one violation per home-year as the exposure, and per-call violations would multiply it. Both are ASSUMED.
  - The kill does not depend on T4. No resurrection: the formula kernel already lives on in L1.
- **H-B6-E (runtime LLM legal oracle), KILL: UPHOLD.**
  - Its salvage as a staff-facing curation drafter that emits `Assertion` already keeps everything useful.
  - The §2.1 fix extends the kill to *any* free-text consumer channel, which is stricter than B6 itself.

## 4. Downgrades re-checked

- **H-B6-A, DOWNGRADE: UPHOLD, and stronger.** T1 scores "waiting period → `LeadTime` Full" but "holding clock → None", on the grounds that `LeadTime` is "not a per-object clock". A cremation waiting period runs from a custody or authorization event per decedent, so it is the same kind of clock. Consistent scoring gives 1 of 10 full, not 2.
- **H-B6-C, DOWNGRADE: UPHOLD.** The money lane is right. The topology amendments are in §5.1.

## 5. Integration against the other passes

### 5.1 Trust entities vs the 256 cap (B1 vs B6)

| Question | B1 (X-B1-15; B1:50, :157, :526) | B6 (T6; §6.10) | Evidence | Who is right |
|---|---|---|---|---|
| Counts | 216 = 54 jurisdictions × 4; 668 = 54 × 3 + 506 | 168 = 46 + 38 + 38 + 46; 619 = 46 + 38 + 489 + 46 | Reconstructed exactly. B1 includes Canada (8 provinces, 17 cemeteries) and gives CMS/PC trusts to the 8 funeral-only US states (E202). B6 is US-only | B6 is more precise. Under its **own** code scheme (`OC-<ST>-FUN` + `OC-<ST>-CEM` + `TR-<ST>-PRE`), however, it has 84 OpCos, not 46: 658–695 entities, still 4 books (largest state TX ≈ 70), and ≈41.6k posts/yr, not 35.2k |
| One book? | "FS-3 fits only under a master-trust topology: 216" | 4 US books + 1 CAD | `verbs.toml:884`: "one functional currency per book; a subsidiary in another currency is its own book". Cross-book consolidation is not in FA (`consolidation.rs:17-19`; E090 V27). Cross-book intercompany is not admitted (`intercompany.rs:4-6`) | **B6, in FA.** B1's 216 cannot be one book. US alone is 184, plus a CAD book of about 32, and B1:604 itself concedes pack consolidation for CAD. The real cost of B6's split is losing FA-native whole-US TB and FA-native atomic intercompany between regional OpCos |
| Per-cemetery in law? | per-cemetery adequacy in FDC's subledger | one PC trust per cemetery, "never pooled" (fail-closed) | E253: deposits per right sold at the cemetery; minimum funds per cemetery (FL new cemetery $50,000; TX $50,000; ON $165,000). R4:457 calls per-cemetery trusts a HYPOTHESIS needing Exhibit 21. No local source says one instrument may or may not hold several cemeteries' funds | **Neither.** The *obligation* accrues per cemetery; the *instrument* question is OPEN-B6-3 |
| FA enforcement | — | per-entity balance is the only FA-enforced segregation | `entity.rs:11-14`. `fund` balances are preserved at close but not balanced at post (audit row 6) | B6's FA reading is correct |

- **Resolution (⊘, DESIGN).**
  - FS-3 is a synthetic gym company (B1:526), and FA is off the Sim hot path (B6 §6.10). The topology therefore matters only for a *real* SCI-scale tenant, and no milestone through M3 has one.
  - So the synthetic FS-3 parity book uses master trusts per (state, type), a per-cemetery `fund` value, and control C4 refusing any corpus leg that crosses `fund` values. FA's close preserves per-fund balances for audit.
  - Per-cemetery entities become mandatory when (a) a real tenant's trust instruments are per cemetery, or (b) a statute in its footprint requires a separate trust per cemetery.
  - UA-FA-02 stays P0 before any real FS-3 book.
  - Demote "never pooled" from rule to default.

### 5.2 Human gates (B3 vs B7 vs B6)

- **One object, three views:** B3's sealed gate service in Sim (B3:24; B7:283, :293 put the HumanActModel on B3's sealer side), B7's `fdcare-authd` in Real (B7:276), and B6's legal basis. B3 owns Sim latency as a misspecification family; B7 owns Real authority-load telemetry. No contradiction apart from registry ownership (§2.7).

### 5.3 Where the value is

- **B3's probe P1b** (B3:148-150) puts the value of halving authorization latency at $34,585/yr against $41,047/yr of total closed-loop control value. Even at halving, 45.7% of reachable value sits at the gate. Eliminating latency is worth at least the halving figure, and B3's doubling result (+$67,530) shows convex costs.
- **B4's coordination gains** (dense +$53k, sparse −$73.5k, outage −$94.5k; B4:229, :331) run through removal and cremation-start acts that B7 reserves (B7:310-311).
- **BET-B6-3's falsifier** (">50% of oracle-over-status-quo value requires reserved acts") is therefore probably met already, and the bet names no consequence.
- **DESIGN.**
  - If it is falsified, the value thesis is **evidence-packet preparation and authority-load reduction** (B3:151-152). L2 is never relaxed.
  - Register the measured share at M2.
  - My answer to the MO's seam question: the plan has a defensible *operations-tier* thesis only as "make human-reserved acts faster and less defective". It does not have one as autonomy.

### 5.4 Wedge geography

- **B5 picks Texas** (`Analog-TX-Cluster-01`; B5:19, :52).
- **TX coverage in B6 §6.2.** The holding clock, waiting period and authorization, licensing, privacy and dormancy rows are OPEN, and AH/NOR is Partial: 6 of about 10 rows are non-Verified, against FL's 8.
- **B5's fail-closed "24 h / ≤ 40°F" TX default** (B5:106) is, under B6's gating, a Synthetic edition. It runs Sim-only and is refused in Shadow and Real (110/113).
- **Consequences:**
  - G-HOLD, the guard for the Return to Nature class (E293), runs on an Assumed edition in the wedge until the TX statute is pinned. B5's "M0 Week 1 fetch" is the right fix, but it needs the §2.2 verifier to become Verified.
  - FS-1 sizes disagree: T9 uses 15–20 providers, the FS-1 brief 8–15 homes, B5 7 sites. T9's conclusion holds at every size.
  - FL refunds stay Indeterminate in Real (OPEN-B6-1; R4:818), which is consistent with B5 using FL only as a stress bench.

### 5.5 Score vs books

Consistent; see §2.10. B6's policy-invariance gate and B3's truth-cost M_runoff agree. The only gap is tax.

### 5.6 Prefix, crates and milestones

- **Prefix.** B6 uses `fdc-` placeholders and defers to B1's `fdcare-`, which is fine.
- **But one prefix is persisted:** the FA idempotency key prefix `fdc1:` (R4:537; B6 §6.10). FA never erases (FA plan :654), so the first FA post freezes it. **DESIGN:** freeze it by B1's decision before M3, for example `fdcare1:`; R4's 56-byte example still fits under 64.
- **Milestone.** B1:383 places `fdcare-law` at **M0** (owner B6), and B5:177 ships a `tx_2026_v1` pack in the M0 wedge. B6 says "through M1". **DESIGN:** M0.
- **Bridge crate.** B6's `fdc-fa-bridge` (M3, "only FA client") duplicates B1's shared airlock client `fdcare-bridge` (B1:318). **DESIGN:** a module of `fdcare-bridge`, not a crate. That saves one crate against the ≤ 12 cap (E067).

### 5.7 National twin

- B6's "per-entity trust balances: `not_observable`" (§6.8) matches B2's atlas rendering. No conflict.

## 6. Disposition table

| ID | Target verdict | Disposition | Decisive evidence | What the plan should do |
|---|---|---|---|---|
| H-B6-A `bb-s4l` | DOWNGRADE | **UPHOLD** | T1 rescored consistently: 1 of 10 full | Keep it as the skeleton |
| H-B6-B `bb-w3g` | KILL | **UPHOLD** | 2.49% coverage; drift (R4:818); ADR-OBL-02. T4 is decorative | No resurrection |
| H-B6-C `bb-zpc` | DOWNGRADE | **UPHOLD + AMEND** | `verbs.toml:884`; `entity.rs:11-14`; `consolidation.rs:17-19`; E253 | Money lane. Master trust + `fund` + C4 in the synthetic book; per-cemetery entities on a real-tenant trigger |
| H-B6-D `bb-y81` | SURVIVE (amended) | **UPHOLD + AMEND** | §2.1 (utterance channel), §2.2 (verifier), §2.3 (T12), §2.8 (containment) | Template-only consumer bytes; GATE-LAW-VERIFIER-00; per-aspect level rule; GATE-LAW-CONTAIN-01 |
| H-B6-E `bb-r12` | KILL | **UPHOLD** | E242, E017; the §2.1 extension | Extend the kill to free-text consumer output |
| L1/L2/L3 + coverage map | DESIGN | UPHOLD; AMEND numbers | audit row 23; §2.4 | 2.49% verified; 82–88% Indeterminate (location × topic) |
| Edition type + world gating | DESIGN | UPHOLD; AMEND | INV-LAW-3; OPEN-B6-9 | M0 verifier gate; agent verifiers refused |
| Agent relays / "unrepresentable" speech | DESIGN | **AMEND (decisive)** | B3:468, :539; B7:746 | Template ids + typed slots only; free text to staff only |
| Reserved-act registry | DESIGN | AMEND | E399; B7:27, :310-318 | Union of 16 rows; B6 owns legal basis, B7 owns schema and minting |
| Guard catalogue + GUARD-01 | DESIGN / gate | UPHOLD; AMEND | 0/n bounds reproduced; B7:293 | Grammar-seeded plants; add CONTAIN-01 |
| Refusal catalogue | DESIGN | **AMEND** | forestry :6616; B7:538, :745; E022 | Renumber 301 into 33x; exits per family |
| Flags + lexicon | DESIGN | AMEND | §2.6 table | One golden list of 12 |
| Lawful BL-2 / BL-2r | DESIGN | AMEND | E242; B3:438 | Labelled compliance-cost line; decomposed margin |
| RequirementInfeasible exclusion | DESIGN | AMEND | E301 | ≤ 5% per family; breach-hours endpoint |
| Indeterminate-by-design table | DESIGN | UPHOLD | consistent with B2/B3 | — |
| Pricing grain, taint, consent | DESIGN | UPHOLD | E386, E261 | — |
| FDC computes / FA records summaries | DESIGN | UPHOLD | E081; `fa-cli/…:104-114` | One statement path with B1's compiler |
| Trusts as entities; 4 regional books | DESIGN | **AMEND** | §5.1 | Demote "never pooled" to a default with a real-tenant trigger; correct the entity count to 658–695 |
| GAAP unscored; GATE-ACCT-INVAR-01 | DESIGN / gate | UPHOLD; AMEND scope | B3 has no tax; E258 [U] | Pre-tax cash; separate tax-method object |
| KATs (GATE-LAW-KAT-01) | gate | UPHOLD | 64 PASS / 0 FAIL | Fix the "68 checks" header |
| KILL-LAW-1 | kill | AMEND | §2.2 | It fires by construction without a verifier, so decide at M0 |
| KILL-ACCT-1 | kill | AMEND | E033 vs E091; posting load | Posting-window budget; 10 s secondary trigger |
| BET-B6-3 | bet | AMEND | B3:148-150 | Name the consequence: the value thesis becomes preparation |
| Crate map / milestones | DESIGN | AMEND | B1:318, :383; B5:177 | `fdcare-law` at M0; bridge as a module; freeze the `fdc1:` key prefix before M3 |
| T12 | test | **DOWNGRADE** | §2.3 | Classification only, not evidence |

## 7. Decisive premises the adjudicator must check

1. **Verifier exists.** Ask the owner whether a non-author human verifier (counsel or a TX/FL licensee) will exist by M2. If not, FS-1 is Sim-only from M0 and KILL-LAW-1 is moot (§2.2).
2. **Consumer channel.** Read `B3_gym.md:468` and the `utter run` row in `B7_agency_assurance_surface.md:746`. Does any free LLM text reach a consumer? If yes, B6's "unrepresentable" claim is false (§2.1).
3. **Refusal 301.** Compare `sed -n 6616p` of the forestry plan (301 = MNPI wall) with B6 §6.6 (301 = ReservedActByAgent). One of them must renumber.
4. **Flags.** Diff B6 §6.7 against B7:742-744: 7 names differ, and both claim the frozen spine spelling.
5. **FA currency rule.** `verbs.toml:884` (one functional currency per book) against B1:50 ("216 fits"). The single book cannot include Canada.
6. **Per-cemetery trust instrument.** One TX or FL statute, or an SCI trust agreement, saying whether a perpetual-care trust may hold several cemeteries' funds decides B1 vs B6 for real books (OPEN-B6-3; R4:457).
7. **Gate value share.** From B3 P1b, compute zero-latency value ÷ (zero-latency + control) value. If it exceeds 50%, BET-B6-3 is falsified (§5.3).
8. **Tax in cash.** `rg -i tax B3_gym.md` returns 0 hits. If any later pass adds income tax, restate GATE-ACCT-INVAR-01 (§2.10).

## 8. Bead updates

Each of `bb-s4l`, `bb-w3g`, `bb-zpc`, `bb-y81` and `bb-r12` gets one `cross_exam: X5 <disposition> <one line>` appended to its existing description, with the old text kept verbatim (`br update <id> --description-file`). The one-line content matches the §6 rows. On a lock error: wait 20 s and retry twice, as the MO says.
