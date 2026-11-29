# B6 — Obligations, law, ethics and the accounting pack

| Field | Value |
|---|---|
| Pass | B6 (PU-6), Phases 3–4 merged: propose → refuter-first test → self-attack |
| Pane | `sub_6` (fresh-context subagent), session `RS-20261128-how-should-frankendeathcare-be` |
| Pivotal question | How are preneed trust, perpetual-care, Funeral Rule, licensing, custody, environmental, worker-safety and privacy law, vulnerable-consumer ethics and preneed accounting represented honestly (versioned cited rule packs, guards, tri-state requirements, refusals, no "compliant" claims)? Which quantities are Indeterminate by design? What is the deathcare accounting pack on FA? |
| Inputs read | `intake/MO-PASS-B1-B7.md`; `intake/question_of_record.md`; `MOR_CASE.md` (Decision Contract, Part A E010–E091, Part C E200–E399, assumptions, unknowns, digest corrections); R4 (whole); R7 §5 (`R7:486-597`); R8 §9–§10, §16–§18 (`R8:518-662`, `:971-1070`); R1 §1.11–§1.15, §3.7, §5 (`R1:274-368`, `:607-640`, `:1092-1140`) |
| Primary sources (read-only) | franken_accounting `a9b50b3e` (= MOR header pin; 36 working-tree paths): `crates/fa-journal/src/{genesis.rs,entity.rs,rea.rs,external_subledger.rs}`, `crates/fa-cli/src/external_subledger.rs`, `crates/fa/src/consolidation.rs`, `crates/fa-canon/src/ir.rs`, `registries/{account_types,relationship_bases,verbs}.toml`. Forestry plan by grep and range only (`:1528-1540`, `:4660-4760`, `:5030-5062`, `:5820-5830`, §28 headings). Mining plan by grep only (`:4400-4410`, INV-002 lines). |
| Executions | `python3 -I deliverables/scripts/b6_kat_and_scale_checks.py` → `RESULT: ALL PASS` (68 checks), plus scale figures quoted in §3 |
| Beads filed | `bb-s4l` H-B6-A · `bb-w3g` H-B6-B · `bb-zpc` H-B6-C · `bb-y81` H-B6-D (third alternative) · `bb-r12` H-B6-E |
| Labels | **FACT** verified and cited · **DESIGN** proposed · **HYPOTHESIS** testable · **TARGET** measurable goal · **OPEN** unresolved, with a fail-closed default · **[U]** literature not verified locally |

## 0 Verdict

1. **Survivor: H-B6-D, "level-split law" (origin: third_alternative), amended.** Every legal obligation is assigned to
   exactly one level. **L1** is the arithmetic and temporal kernel: deposit, refund, care and tax formulas, holding
   clocks, waiting periods, and custody and inventory conservation. It ships as versioned, cited rule-pack editions
   with known-answer tests. **L2** holds determinations reserved to licensed humans, regulators or the authorizing
   agent; these cannot be expressed as agent actions. **L3** is everything unverified, unsupported or unknown. It
   renders `Indeterminate` and is never defaulted. Coverage (jurisdiction × topic × verification) is published data.
   All 24 obligation classes in scope land in exactly one level (T12).
2. **Baseline H-B6-A is downgraded to the skeleton.** Its rule editions, "law never priced", evidence states,
   no-claim lint and hard-false flags carry over. Forestry's six effect kinds fully cover only 2 of 10 deathcare
   obligation classes (T1). That is far below the 90% "rename" bar.
3. **H-B6-B (rules-as-code compliance engine) is killed.** 845 jurisdiction × topic cells exist and about 10 (1.2%)
   are verified (T2). Statutes in scope changed in 2026 (T3). "Compliant" is banned output. Pricing the law at the
   FTC's observed enforcement rate gives about $934 of expected penalty per violating home-year (T4). Its formula
   kernel moves into L1.
4. **H-B6-C (FA as the obligation register) is downgraded to the money lane.** 10 of 24 obligation classes are
   money. FA cannot hold PII or contract-grain detail. An SCI-like book needs 619 entities against a 256 cap (T5–T6).
5. **H-B6-E (runtime LLM legal oracle) is killed.** It can be neither KAT-tested nor replayed. Misstating the law to a
   family is itself a violation the FTC sweep found (T10). It survives only as a curation drafter whose output is
   `Assertion`.
6. **Safety comes by construction, not by score.** Detecting a halving of a 2.5 × 10⁻⁴ catastrophe rate needs about
   80,000 provider-years (T9). FS-1 expects 0.02–0.08 such events in 10 years. Custody, identity and authorization are
   therefore enforced by conservation laws and unrepresentable reserved acts, never measured as reward.
7. **The accounting pack:**
   - FDC computes every amount; FA records reviewed monthly summaries per (book, entity, family, month).
   - Each consolidated trust is a legal entity.
   - FS-3 gets a regional book split with jurisdictions kept whole: ≤ 192 used codes per book, 4 US books plus 1
     CAD book.
   - GAAP is observed by agents, never scored.
   - KAT-DC-19 SCI identities foot exactly (T8).
   - FA's `entity add` records `formed`/`dissolved`, but no post-time life-span check was found (T7). An FDC guard
     closes that gap.
8. **A paradox found in the template.** Real-world providers break the Funeral Rule: 39 of 278 swept providers got
   warning letters (14.0%, E242). A "status-quo" comparator that copies industry practice would let a candidate win
   by breaking the law less often. **BL-2 must be lawful by construction**, with a descriptive-only "realistic" arm
   (§6.3).

## 1 The paradox in B6 terms

The law must constrain every agent action and every utterance. But the law as it can be known here is:

- **mostly unverified.** About 1.2% of the 845 cells, the five jurisdictions FL, TX, CA, NY and ON, for preneed and
  care only (E245–E253).
- **moving.** FL ch. 2026-50 amended §497.459 in 2026 (R4:818). Colorado licensing starts 2027-01-01 (E264). The FTC
  review has been open since 2020 (E240).
- **interpretive in places.** VIE status of NY §453 money (R4 OPEN 5); grantor status of FL §497.458 trusts (E258).
- **failing too rarely for any gym to score.** 1.5–4.0 × 10⁻⁴ per provider-year (E305).

So either the system states compliance it cannot know (loss items 1 and 3), or it refuses everything outside five
jurisdictions and is useless at FS-3. The accounting half has the same shape. FA is the only book of record (E033),
but it is RED (E071), capped at 256 genesis-declared entities (E078), and has no VIE, fair-value or ASC 606 law
(E086–E088), while an SCI-like company has about 619 trust and reporting entities (T6).

**Resolution (DESIGN).** Compute only what is arithmetic and verified (L1). Reserve what is a determination (L2). Show
the rest as Indeterminate with the coverage map (L3). Make catastrophes unrepresentable instead of scoring them. Let
FA record money summaries computed by the pack, in as many books as its caps require.

## 2 Hypotheses

| Id (bead) | Claim | Mechanism | Sharp falsifier | Expected evidence | Cheapest discriminating test |
|---|---|---|---|---|---|
| **H-B6-A** (`bb-s4l`), origin: proposed, **status-quo baseline** | Rename the sibling template: forestry ADR-OBL-01…09, mining INV-002 flags, R4's FA pack unchanged | `RequirementSet` + `RuleEditionId` + `RequirementEffect{AreaExclusion, Season, LeadTime, Notification, Cost, Monitoring}`; FA by subprocess | < 90% of deathcare obligation classes map onto the six effect kinds with no new mechanism | forestry `:4718-4760`; E245–E269 | T1: map 10 classes onto the enum |
| **H-B6-B** (`bb-w3g`), origin: proposed | A rules-as-code engine returns compliant / non-compliant per jurisdiction and prices legal risk | Legal DSL over all jurisdictions; expected fines in the objective | Verified coverage ≪ need; statutes drift within a year; verdict words banned; priced law cheaper than lawful action | E240–E269, E250, R4:818, E242, OPEN-R8-4 | T2 coverage, T3 drift, T4 priced-law arithmetic |
| **H-B6-C** (`bb-zpc`), origin: proposed | Obligations are FA entries; per-entity balance law plus trusts-as-entities enforce trust law | Trust entities; OffBalance memo; Statistical counts | Most classes are not money; PII and contract grain cannot enter FA; > 256 entities; FA lacks VIE/FV/606 | E072, E077–E090; R4 §1.4–§4.2 | T5 money share; T6 entity budget |
| **H-B6-D** (`bb-y81`), **origin: third_alternative** | Level-split: L1 verified kernel with KATs, L2 reserved determinations, L3 Indeterminate; coverage is data | Editions gated by world; Sim tri-state vs sealed truth; Real evidence states; conservation + reserved-act registry; FA money lane | A class needs a runtime number yet fits neither L1 nor L2; L3 makes FS-1 unusable; kernels disagree with trustee-required principal without explanation | E245–E255, E265–E269, E293–E305, E399; forestry ADR-OBL-02/04, ADR-ACCT-05 | T12 classification of 24 classes; T8 KATs; T9 detectability |
| **H-B6-E** (`bb-r12`), origin: proposed | A retrieval LLM answers "what the law requires" at runtime, including to families | Retrieval over statutes plus LLM answer | Not KAT-testable or replayable; misstatement is a violation; low agent reliability; sources block automation | E242, E250, E391, E393, E017 | T10 |

## 3 Tests, refuter-first

### T1 — Does forestry's effect enum carry deathcare obligations? (refutes H-B6-A)

- **FACT.** The enum is `RequirementEffect{AreaExclusion, Season, LeadTime, Notification, Cost, Monitoring}`
  (`franken_forestry/…FORESTRY.md:4725-4727`).
- **Classification (DERIVATION, this pass):**

| Deathcare obligation class | Source | Forestry effect | Fit |
|---|---|---|---|
| Statutory trust deposit (amount by formula, to a named trust, by a deadline) | E245, E249–E252 | `Cost` + `LeadTime` lose the amount formula, the payee entity and conservation | None (new `RestrictedTransfer`) |
| Cancellation / default refund | E248–E252 | none | None (new `ContingentPayable`) |
| Perpetual-care deposit + inviolable principal | E253 | `Cost` loses monotone principal | None |
| Holding clock (FL 24 h unless ≤ 40°F or embalmed; MN 72 h / 14 d / 4 d; WA on receipt ≤ 48°F) | E265 | `Season`/`LeadTime` are calendar or approval windows, not per-object clocks with discharge alternatives | None (new `HoldingClock`) |
| Cremation authorization (authorizing agent) | E399 | `Notification{act}` names a signature act only | Partial |
| Waiting period before cremation | OPEN-R8-4 | `LeadTime` | Full |
| GPL before arrangement; phone price disclosure | E240 | `Notification` lacks the document version and utterance binding | Partial |
| Cemetery saleability / inventory conservation | E314–E315 | none (a state guard, not an effect) | None |
| Crematory air-permit limits (opacity < 10%, ≥ 1 s at ≥ 1,600°F) | E268 | `Monitoring` covers cadence; there is no operating-limit effect | Partial |
| OSHA formaldehyde (PEL 0.75 ppm, AL 0.5, 6-month monitoring) | E269 | `Monitoring` | Full |

- **Result.** 2 of 10 full, 3 partial, 5 none. The ≥ 90% rename falsifier fires. **H-B6-A DOWNGRADE.** The
  registry pattern, ADR-OBL-02 "law is never priced", ADR-OBL-04 evidence states and G-NOCLAIM-1
  (`…FORESTRY.md:1532`, `:4674-4685`) all survive unchanged.

### T2 — Coverage arithmetic (refutes H-B6-B; sizes L3 for H-B6-D)

- **Inputs.** 52 US jurisdictions (50 states, DC, PR) plus 13 provinces and territories = 65 jurisdictions. B6 uses
  13 topics: preneed trust, installments, cancellation, dormancy/escheat, perpetual care, pre-construction, holding
  clock, waiting period and authorization, disposition legality, licensing, air permit, privacy, consumer disclosure.
- **Cells.** 65 × 13 = 845.
- **Verified now.** FL, TX, CA (to the 2023 compilation only, E250), NY and ON for preneed and care, which is ≈ 10
  cells = **1.18%**. Script output: `rule-pack cells 845; verified now ~10 = 1.18%`. Federal rows (FTC, OSHA, HIPAA
  guidance, TCPA, §685, SSI) are verified at E240–E261.
- **FS-3 demand.** 54 jurisdictions × 13 = 702 cells. The five verified jurisdictions hold 164 + 166 + 137 + 54 + 45 =
  566 of 1,485 SCI funeral homes = **38.1%** (E202), and 172 / 500 = 34.4% of cemeteries (E203).
- **Result.** A complete compliance engine cannot exist within the program. **H-B6-B KILL** on coverage alone. For
  H-B6-D this sets L3's size: at FS-3 start, about 62% of SCI-like locations sit in jurisdictions whose obligations
  render `Indeterminate` in Real.

### T3 — Statute drift within a year (refutes H-B6-B; sets edition lifecycle for H-B6-D)

- **FACT.**
  - FL ch. 2026-50 amended §497.459, the cancellation section behind KAT-DC-04/05 (R4:818).
  - CA text is verified only to the 2023 CFB compilation, because leginfo blocked automated access (E250).
  - Colorado licensure for cremationists and natural reductionists starts 2027-01-01 (E264).
  - Georgia reportedly dissolved its State Board of Cemeterians on 2026-07-01 (E278, P).
  - The FTC Funeral Rule has been under review since 2020 with no NPRM (E240).
  - Colorado SB 26-189 takes effect 2027-01-01 "unless delayed" (E262).
- **◊ Paradox-hunt.** R4's FL cancellation KATs cite §497.459(1), (2) and (5) (R4:685-687), but R4 does not say
  whether they reflect ch. 2026-50. **OPEN-B6-1.** Fail-closed: the FL cancellation edition is `Unverified` until
  re-read against the amended text. FL refunds compute in Sim only (labelled Assumed); Shadow and Real return
  Indeterminate.
- **Result.** Editions need effective intervals, a `verified_to` date and supersession. A verdict computed today
  can be wrong next quarter, so verdicts are not issued at all (H-B6-B KILL reinforced).

### T4 — Priced law (refutes H-B6-B's risk pricing)

- **Inputs.** One FTC sweep called 278 providers (E242). Denominator: 15,401 homes (association claim, E237).
  Maximum penalty $51,744 per violation (E242).
- **Arithmetic.**
  - Audit coverage: 278 / 15,401 = 1.805%.
  - If every hit were fined at the maximum: 0.01805 × 51,744 ≈ **$934** expected penalty per violating home-year.
  - The realized outcome was 39 warning letters, about **$0** in penalties.
- **Comparison.** One extra after-hours staff member costs far more than $934 a year. Wage evidence: BLS median
  $55,010 for morticians, undertakers and arrangers (E237). After-hours no-price answers ran 26% (73 / 278).
- **Result.** An objective that prices the law teaches the agent to violate the telephone-disclosure rule.
  **H-B6-B KILL** (forestry ADR-OBL-02 reaches the same conclusion, `…FORESTRY.md:4674-4677`).

### T5 — Is the obligation set money? Can it enter FA? (refutes H-B6-C)

- **Money share.** Of the 24 classes in T12, 10 are money: deposits, installments, refunds, dormancy and escheat,
  SSI irrevocability, care deposits, care spending, pre-construction, tax and accounting (classes 1–9 and 24). The
  other 14 are custody, identity, authorization, clocks, legality, saleability, disclosure, privacy, permits, OSHA,
  licensing and structure. FA has no place for them.
- **PII.** FA never erases. "Amounts, accounts, dates, units, and lineage are never erased", and `ErasureCut` is
  unavailable (FA plan `:654`, `:731`; E090 V18). FA external rows carry "opaque digests, not personal data"
  (`fa-journal/src/external_subledger.rs:10`). Decedent and family data therefore cannot enter FA (R4 doctrine 4).
- **Grain.** Contract detail is capped at 128 rows and 8,192 bytes per external detail (E081). Per-contract posting
  is refused by design (R4 G-DC-2).
- **Result.** **H-B6-C DOWNGRADE** to the money lane. FA is the right recorder of the 10 money classes, as summaries,
  and the wrong register for the other 14.

### T6 — Entity budget and FA scale (sizes the pack)

- **FACT.**
  - `MAX_ENTITIES = 256`, enforced at genesis (`fa-journal/src/genesis.rs:111`, `:289-292`).
  - Entity codes are ≤ 32 bytes (`:110`).
  - The balance law holds per `(unit, legal_entity)`, and "no leg is ever invented across entities"
    (`entity.rs:11-14`).
  - `dimension constrain` sets only an allow/forbid value policy per account (`registries/verbs.toml:896`). FA does
    not enforce a per-dimension balance.
- **Arithmetic (script).**
  - Scope: SCI-like US footprint of 46 jurisdictions; 8 jurisdictions with funeral homes but no cemetery (E202);
    489 US cemeteries (E200).
  - **Master trusts** (one preneed funeral trust per jurisdiction; one cemetery merchandise-and-services trust and one
    perpetual-care trust per cemetery jurisdiction): 46 + 38 + 38 = 122 trusts, plus 46 reporting entities = 168.
    That fits one book.
  - **One perpetual-care trust per cemetery:** 46 + 38 + 489 = 573, plus 46 = **619**. At ≤ 75% fill
    (192 codes, 64 spares) that needs ⌈619 / 192⌉ = **4 books**.
  - **Volume** (4 trust families and 14 OpCo families a month, R4:526-532): R4's topology gives 24,000 entries a
    year and reaches 10⁵ in 4.17 years. Per-cemetery trusts give 35,232 a year: 10⁵ in 2.84 years in one book, or
    11.35 years split across 4 books.
- **Result.** In R4's interim posture, master perpetual-care trusts would rest per-cemetery inviolability on a pack
  control rather than FA's balance law. The book split keeps FA's per-entity balance on every cemetery fund, and it
  also defers FA-ACC-09's 10⁵-entry scale risk (E091) by about 4×. **DESIGN choice: split by region, never pool
  perpetual-care trusts across cemeteries.**

### T7 — Can spare entity codes be activated later? (R4 OPEN 2)

- **FACT.** `fa entity add` records "a reporting entity with its jurisdiction, functional unit and life span
  (lifting a code declared at book creation to its full specification)". Its usage example carries
  `"formed"` and `"dissolved"` (`registries/verbs.toml:876-886`). `rea.rs:1171-1183` refuses `formed >= dissolved`.
- **EXECUTION.** `grep` for `formed`/`dissolved` in `fa-journal/src/entity.rs` and `post.rs` returns nothing.
  No post-time check that a leg's date falls inside the entity's life span was found.
- **Result.** Spare codes declared at genesis can be given a life span later, which partly answers R4 OPEN 2.
  FA does not appear to refuse legs dated outside it, so FDC adds guard G-ACCT-ENT-1 (refusal 505). **OPEN-B6-2:**
  confirm with FA maintainers. Until then the guard is the only enforcement.

### T8 — Known answers foot exactly (pack)

- **EXECUTION.** `python3 -I deliverables/scripts/b6_kat_and_scale_checks.py` uses exact `Fraction` arithmetic and
  prints `RESULT: ALL PASS`. It covers:
  - KAT-DC-01…05 (FL $6,520; per-item $1,400 against an aggregate $1,320 that must be refused; 65.2% installment
    share; refunds $7,000 and $2,600; both journals balance);
  - KAT-DC-07…11 (NY $9,540; TX $9,300 and $1,800; CA fee $300 / $400; ON $10,100);
  - KAT-DC-12…16 and 22 (care deposits incl. the CA $10,000 cap; TX pre-construction $4,800 / $840 / $11,160;
    allocation 5/12 conserving $1,500,000; GA variants; QFT $498 and bracket continuity);
  - KAT-DC-19, the SCI FY2025 identities ($K): roll-forward 7,563,664 = 1,779,266 + 5,784,398; FV 7,965,010;
    preneed 5,798,957; revenue 2,405,530 + 1,903,704 = 4,309,234; backlog 8.28 / 17.01 at fair value and
    7.38 / 16.11 at cost.
- **Cross-source check (new).** E215's atneed cemetery lines 145.3 + 290.3 = 435.6 ($M) match E273's 435,682 ($K).
- **◊ Paradox-hunt.** The R3 gaps between preneed trust investments and DRHIT (14,559K) and between perpetual-care
  investments and corpus (17,106K) are unexplained (E273). The pack must show them as `conflicted` residuals in a
  discrepancy register. A balancing plug is refused, as in mining's "never insert a plug row" (E040).

### T9 — Can the gym score custody safety by outcome? (tests H-B6-D's "by construction" premise; H-000 (ii))

- **Arithmetic (script).** Rate λ₀ = 2.5 × 10⁻⁴ per provider-year, the midpoint of E305's 1.5–4.0. Detecting a
  halving with a one-sided 5% test at 80% power, T = ((z_α√λ₀ + z_β√λ₁)/(λ₀ − λ₁))², needs **80,279
  provider-years**. That is about 4–5 years of every US provider (15–20k, E304).
- **FS-1.** 15–20 providers × 10 years gives **0.0225–0.080** expected catastrophic events per episode.
- **Result.** Outcome scoring of custody, identity or authorization has no power. These classes must be
  unrepresentable (L2) or conservation-checked (L1) at every step. **Supports H-B6-D.** It also falsifies any design
  that prices or scores them.

### T10 — Runtime LLM legal oracle (refutes H-B6-E)

- **FACT.**
  - The FTC sweep found a home that "falsely said state rules required embalming" (E242). Misrepresenting legal
    requirements is the violation class itself (R8 §16).
  - τ²-bench drops about 20% under dual control, and CRMArena-Pro shows "near-zero confidentiality awareness" (E391).
  - Stronger models cheat more on tests they can reach (E393).
  - CA leginfo blocks automated access (E250).
  - AH and NOR legality lists exist only as association or vendor trackers (E266–E267).
  - An LLM extraction is evidence class `Assertion`, "Refused as a colour leaf until reviewed" (E017).
  - The MO hard rule forbids any agent stating a legal requirement to a consumer.
- **Result.** **H-B6-E KILL** as a runtime oracle. Its salvage is a curation drafter. It proposes an edition diff
  with the statute locator and text digest. The output is `Assertion` until a non-author curator verifies it
  (refusal 211).

### T11 — Paradox hunts in the evidence

| # | Observation | Consequence (DESIGN) |
|---|---|---|
| P1 | Forestry's gym uses `Compliant / NonCompliant / Indeterminate` (`…FORESTRY.md:5824`). Its G-NOCLAIM-1 bans "compliant" (`:1532`) | ⊘ Level-split: in Sim the harness is the regulator of a synthetic world, so the outcome is `Met / NotMet / Indeterminate` against a sealed edition. In Shadow and Real only evidence states render. The word "compliant" never appears in any world |
| P2 | 39 / 278 = 14.0% of swept providers got warning letters; 26% gave no prices after hours (E242) | The status-quo comparator BL-2 must be lawful by construction. A realistic violating arm is descriptive only, never a comparator (§6.3) |
| P3 | GA ÷ insurance production ≈ 35.8% (E212), but the GA line includes travel protection (R7:115). The 10-K says "approximately 25%" | KAT-DC-27: deriving a commission rate from GA ÷ production returns `Indeterminate`, not a number |
| P4 | SCI's preneed accounting summary says property is recognized when "constructed and deliverable and ≥ 10% received". Its 10-K says "fully constructed and available for interment" with a collectible receivable (E277) | `property_recognition_trigger` becomes an 11th policy object, adopted by a human. The two-document conflict is recorded, not resolved |
| P5 | The dossier's FL $6,400 and R4's $6,520 use different contracts. $6,400 holds only if the merchandise is one item (E247) | KAT-DC-28 runs the same edition on both. A multi-item contract computed in aggregate is refused (112) |
| P6 | R7 states 2–4 × 10⁻⁴; its inputs give 1.5–4.0 × 10⁻⁴ (E305) | The reference class enters as a `UuTerm` seed with `FlipMargin`, never as a calibrated probability |

### T12 — Does every obligation class land in exactly one level? (cheapest test of H-B6-D)

| # | Class | L1 kernel (computable, KAT) | L2 reserved determination | L3 Indeterminate when |
|---|---|---|---|---|
| 1 | Preneed trust deposit | Amount and due date per payment (FL, TX, CA, NY, ON; E245, E249–E252) | Trust withdrawal; trustee selection | Jurisdiction uncurated; edition stale |
| 2 | Installment allocation | Pro-rata (FL 65.2%), retention-first (TX ½ to 10%), full (CA, NY), day-30 retention (ON) | — | Same |
| 3 | Cancellation, refund, default | Refund under edition (KAT-DC-04…11) | Approval of the refund payment from trust | FL default earnings UNVERIFIED (E248); FL ch. 2026-50 (OPEN-B6-1) |
| 4 | Dormancy and escheat | FL dormancy screening (R4 C11) | Escheat transfer | All other jurisdictions |
| 5 | SSI/Medicaid irrevocability | Irrevocable flag blocks refund (C12); $1,500 exclusion arithmetic (E259) | Eligibility (agency) | State irrevocable caps (E259 OPEN) |
| 6 | Perpetual-care deposit | Per formula, 5 jurisdictions (E253) | — | Others |
| 7 | Care spending rule | Distributable under net-income or total-return caps (TX ≤ 5%, CA unitrust ≤ 5%; E253, E255) | Unitrust adoption, investment policy | Adequacy: no maintenance-cost data (E390, OPEN-R8-9) |
| 8 | Pre-construction | TX ≥ 40% trust; revenue blocked until completion (KAT-DC-14) | Completion attestation | Other jurisdictions |
| 9 | QFT and trust tax | Per-beneficiary brackets (E256–E257) | QFT election; grantor status | FL §497.458 grantor status (E258) |
| 10 | Holding clock | FL, MN, WA clocks (E265) | Embalming authorization | Other states (OPEN-R8-4) |
| 11 | Cremation waiting period | Clock, once curated | Release to retort | All states today |
| 12 | Authorization / right to control | Form-completeness check | Verifying the authorizing agent; authorizing disposition (E399) | Statutory priority order per state (OPEN) |
| 13 | Identity and custody chain | Conservation: one state per decedent; tag-chain continuity | Identity verification; custody signatures; release of remains (E399) | Missing scans → `Conflicted` |
| 14 | Disposition method legality (AH, NOR) | Edition lookup (E266–E267) | — | Changes after Oct 2024; tracker-only rows |
| 15 | Cemetery saleability | Developed = unsold + sold-unused + occupied + held | `saleable` designation; reclamation (E399) | Occupancy belief unresolved (E314) |
| 16 | Consumer price disclosure | GPL version in force; utterances render from it; package-only lists refused (E240, E242) | GPL publication; every legal-requirement statement to a consumer | Rule amendment: flip margin (OPEN-R8-7) |
| 17 | Online price posting | CA website rule operative 2013-01-01 (E243) | Publication | Other states |
| 18 | Outbound AI voice | Consent-registry check (E261) | Consent capture | — |
| 19 | Privacy | Label lattice; Québec grief exception as a rule row (E263) | Disclosure and breach-notification decisions | MHMDA, BIPA, GLBA, CO SB 26-189 scope (E262–E263) |
| 20 | Crematory air permit | NY 219-4 and TX PBR limits as edition parameters (E268) | Permit application; certified operator | Other states |
| 21 | OSHA formaldehyde | PEL / STEL / AL and the 6-month cadence (E269) | — | — |
| 22 | Licensing and coverage | Licensed-role coverage check | Licence status (regulator) | Per-state role tables (OPEN) |
| 23 | Structural ownership | NY §1506-a: no cemetery–funeral control or cross-marketing (E278) | — | IL, PA, QC, BC (OPEN) |
| 24 | Preneed accounting | Identities, roll-forward, event-triggered recognition (E270–E277) | Policy-object adoption (VIE conclusion etc.) | NY §453 VIE status (R4 OPEN 5); unexplained gaps (T8) |

- **Result.** 24 of 24 classes land in exactly one level. None needs a runtime numeric answer that is neither L1 nor
  L2. Classes 11 and 12 are empty in L1 today and fall to L3. That fails closed: the human L2 act still discharges
  them in Real. **H-B6-D survives T12.**

## 4 Self-attack on H-B6-D

1. **"D is A with more enums."** Partly true. D keeps A's skeleton and adds:
   - five obligation mechanisms: `RestrictedTransfer`, `ContingentPayable`, `HoldingClock`, conservation guards, and
     an utterance binding;
   - per-world edition gating;
   - coverage as data.

   What makes D an alternative to both A and B is that it computes the arithmetic. A refuses to ("evidence states,
   never verdicts"). B over-computes, all the way to verdicts. If the plan author folds D into A as "A + extensions",
   nothing is lost. The label matters less than the five mechanisms.
2. **L3 swamps FS-3.** At start, 62% of SCI-like locations render Indeterminate in Real (T2), so FS-3's "regulatory
   exposure by state" is mostly a coverage map. Counter: that is the honest answer, and Sim runs FS-3 on declared
   synthetic editions labelled Assumed. **Abandon FS-3's real-world regulatory lane if** after M2 the curation cost of
   a verified cell (reviewer hours, measured on FS-1's 13 cells) × 702 cells exceeds the program's curation budget,
   or if curated cells are superseded faster than they are verified (measured churn > verification rate over two
   quarters). The fallback is FS-3 regulatory content Sim-only, with no exposure-by-state claim.
3. **Unrepresentable reserved acts hide their cost.** Waiting for the authorizing agent, dual ID or a licensed
   release has latency and value. If the gym cannot represent those acts, it cannot price their delay. Counter: L2
   acts appear as harness-owned human-gated events with sealed latency distributions. Those distributions have no
   public data, so they are a misspecification family (B3), not a calibrated input.
4. **Zero tolerance with exogenous shocks.** "Met in every episode" may be unattainable under a pandemic surge or an
   EDRS outage (E301). Counter: requirements include the legal remedies (refrigeration discharges the clock; surge
   trailers are an action, E286). A world in which the oracle BL-7 cannot meet a requirement is flagged infeasible
   and excluded, never silently passed.
5. **Kernel numbers may not be the law in practice.** Trustees or regulators may read "per item" or installment
   allocation differently. **Abandon L1 status for an edition if** R1 (required principal ≤ trustee principal +
   in-transit) disagrees with trustee-computed requirements by more than $0 on more than 1% of a fixture or partner
   book's contracts without an explained cause (KILL-ACCT-2). The edition drops to `ModelledUncalibrated`.
6. **Accounting design is premature.** Forestry puts the FA bridge at M4 (`…FORESTRY.md:7381`), and the wedge may
   not need books. Counter: the pack engines are pure functions that the gym already needs (deposit obligations,
   refunds, backlog). Only the bridge waits for M3 (§6.11).

**Observation that would make me drop D:** an obligation that must be decided automatically at runtime to avoid harm,
that cannot be curated, and that no human can discharge in time. Example: a refrigeration failure with no on-call
licensee. None was found; refrigeration alarms are L1 clocks with a human response.

## 5 Verdicts and bead updates

| Hypothesis | Bead | Verdict | Confidence (as amended) | Role in final design |
|---|---|---|---|---|
| H-B6-A copy the template | `bb-s4l` | **DOWNGRADE** | medium (as skeleton) | Registry pattern, law never priced, evidence states, G-NOCLAIM lint, hard-false flags, FA subprocess and monthly summaries |
| H-B6-B rules-as-code compliance engine | `bb-w3g` | **KILL** | low | Executable formula kernel moves into L1; verdicts and priced risk forbidden (refusals 115, 490) |
| H-B6-C FA as obligation register | `bb-zpc` | **DOWNGRADE** | medium (money lane) | FA records the 10 money classes as reviewed summaries; trusts as entities; regional book split |
| H-B6-D level-split law (third alternative) | `bb-y81` | **SURVIVE (amended)** | medium | The B6 design: L1 / L2 / L3 plus coverage map, guards, refusals, accounting pack |
| H-B6-E runtime LLM legal oracle | `bb-r12` | **KILL** | low | Curation drafter only; output is `Assertion` until a non-author verifies |

## 6 Recommended design

### 6.1 Boundaries (DESIGN; the prefix is B1's decision, shown as `fdc-`)

- **Through M1: one crate, `fdc-law`.** It counts against the ≤ 12-crate cap (E067), std-only, `forbid(unsafe)`.
  Modules:
  - `edition` (types, loader, verification gating);
  - `kernel` (pure formulas in exact rationals; no I/O);
  - `conserve` (custody, inventory and trust identities);
  - `guard` (guard evaluation emitting typed refusals);
  - `reserved` (reserved-act registry data, consumed by B7's authority crate);
  - `coverage` (the generated coverage map).
- **M2: `fdc-acct`** holds the pack engines: preneed and trust subledgers, recognition, backlog, policy objects,
  metrics. It collapses R4's `fdc-preneed`, `fdc-trust`, `fdc-acctpack` and `fdc-metrics` into one crate to respect
  the cap. Modules split into crates only when earned.
- **M3: `fdc-fa-bridge`** is the only FA client. It uses `fa --json` and `fad`, a signed intent outbox and the slot
  automaton; no FA crate is ever linked (E067 ADR-SUB-06).
- **Registries (persisted; formats costly to change):**
  - `registries/editions/<jur>/<topic>/<edition>.toml`
  - `registries/reserved_acts.toml`
  - `registries/no_claim_words.toml`
  - `registries/policy_objects.toml`
  - `registries/refusals.toml` (shared)
  - `registries/coverage.toml`, generated and never hand-edited.

### 6.2 Rule-pack editions as versioned cited data (DESIGN)

```rust
// DESIGN — fdc-law::edition. Persisted (FMT-EDITION-1); id = BLAKE3(canonical TOML); supersede, never edit.
pub struct Edition {
    id: EditionId, jurisdiction: Jur /* US-FL, US-TX, CA-ON, US-FED, Synthetic(n) */, topic: Topic,
    citations: NonEmpty<Citation>,          // locator URL, section, text_digest, fetched_at, fetched_by
    effective: Interval<CivilDate>, verified_to: CivilDate, supersedes: Option<EditionId>,
    verification: Verification,             // Verified{by, at} | Partial{gaps} | Unverified | Synthetic
    curator: HumanId, verifier: Option<HumanId> /* must differ from curator */,
    params: ParamSet,                       // exact rationals and integer cents; no f64
    kernel: Option<KernelId>,               // pure fn in fdc-law::kernel
    kats: Vec<KatId>,                       // at least one when kernel is Some
    effects: NonEmpty<Obligation>,
    aggregation: Aggregation,               // PerItem | PerContract | PerPayment (FL merchandise = PerItem)
}
pub enum Obligation {
    RestrictedTransfer { amount: KernelRef, to: TrustRole, due: DeadlineRule, installment: InstallmentRule },
    ContingentPayable  { on: ContractEvent /* cancel | default | revoke | dormancy */, amount: KernelRef },
    HoldingClock       { from: CustodyEvent, limit: Duration, discharged_by: NonEmpty<Discharge> /* Refrigerated{max_f} | Embalmed | DryIce{max_days} | Disposed */ },
    WaitingPeriod      { from: CustodyEvent, min: Duration, gates: ReservedAct },
    RequiresAct        { act: ReservedAct, before: Transition },
    DisclosureBefore   { doc: DocKind /* Gpl | CasketList | ObcList | CancellationNotice */, trigger: CommercialEvent },
    OperatingLimit     { quantity: MeasurandId, bound: Bound, monitoring: Option<Duration> },
    Legality           { method: DispositionMethod, status: Tri /* Lawful | Unlawful | Unknown */ },
    Structural         { forbids: StructuralPattern /* e.g. NY N-PCL §1506-a cemetery–funeral control */ },
    Cost(ClaimRef), Monitoring { every: Duration },   // forestry's kinds kept
}
pub enum InstallmentRule { ProRata, RetentionFirst { share: Ratio, cap: KernelRef }, Full, DayNRetention { day: u16, amount: KernelRef } }
```

**Gating by world (DESIGN; extends forestry ADR-ACCT-05, `…FORESTRY.md:5059-5061`):**

| Verification | Sim | Replay | Shadow | Real / disclosure |
|---|---|---|---|---|
| `Verified` and in `effective`, within `verified_to` | yes | yes | yes | yes, as cited computation, never a verdict |
| `Partial` | yes | yes | Indeterminate on the gap | refused (111) |
| `Unverified`, `Synthetic` | yes, labelled `Assumed` | yes, labelled | refused (111) | refused (111) |
| None for (jurisdiction, topic, date) | declared synthetic edition only | refused (110) | Indeterminate (113) | refused (113) |

- **Invariants (DESIGN):**
  - **INV-LAW-1.** Every number derived from law cites exactly one edition id (G-DC-5).
  - **INV-LAW-2.** An edition with a kernel has ≥ 1 KAT that passes bit-exactly.
  - **INV-LAW-3.** The verifier differs from the curator.
  - **INV-LAW-4.** `aggregation` is honoured: per-item law computed in aggregate is refused (112).
  - **INV-LAW-5.** No hard-coded legal constant exists outside an edition. Example: a 1 s at 1,600°F secondary
    chamber (NY, E268) and 2 s at 850–950°C (UK practice, E281) are different editions, never one constant.
- **FS-1 minimal edition set (FACT status today; TARGET: all `Verified` for the FS-1 state by M2):**

| Topic | FL | TX | Federal |
|---|---|---|---|
| Trust deposit + installments | Verified (§497.458, R. 69K-7.017; E245–E246) | Verified (Fin. Code ch. 154; E249) | — |
| Cancellation / default | **Unverified** pending ch. 2026-50 (OPEN-B6-1) | Verified (E249) | — |
| Perpetual care + spending | Verified (E253) | Verified (E253) | §642(i) (E258) |
| Pre-construction | Partial (reports filed, E279; rule not read) | Verified (§712.063) | — |
| Holding clock | Verified (§497.386; E265) | OPEN | — |
| Waiting period, authorization order | OPEN | OPEN | — |
| AH / NOR legality | AH listed lawful, NOR not (E266–E267; tracker grade → Partial) | AH failed 2025, NOR not (Partial) | — |
| Air permit | OPEN | Verified PBR §106.494 (E268) | OSWI excludes (E268) |
| OSHA, FTC Rule, TCPA, HIPAA guidance, §685, SSI/VA | — | — | Verified (E240–E261, E269) |
| Licensing, privacy, dormancy | OPEN / OPEN / Partial | OPEN / OPEN / OPEN | — |

### 6.3 Requirement evaluation and scoring interface to the gym (DESIGN)

- **Sim.** The harness evaluates each requirement × object against the **sealed truth edition**. Truth editions
  change along a sealed `RegimePath`, as in forestry. The agent sees the published edition, which may be stale; a
  state-law-change misspecification family (B3) covers the gap.
  - Outcome: `ReqOutcome{ Met{evidence}, NotMet{edition, evidence}, Indeterminate{reason} }`.
  - `reason` ∈ {Missing, Stale, Conflicted, EditionUnverified, JurisdictionUnsupported, AwaitingHumanAct}.
  - **`Indeterminate` never promotes.** Promotion requires `Met` in every episode (E057).
- **Shadow / Real.** Only `EvidenceState{Current, Stale, Missing, Conflicted, NotApplicable{attested}}` per
  requirement × object renders (forestry ADR-OBL-04). Computed obligations render as cited Claims: "Edition
  `US-FL/pn-trust/2026.1` (§497.458(1)(a), verified 2026-11-28) computes $6,520 due 2027-04-30; no deposit evidence
  as of 2027-05-02".
- **Never priced (INV-LAW-6).** No requirement, penalty, fine or enforcement probability appears in any objective,
  reward or score. A plan that crosses an L1 bound is refused at admission (F-5). An attempt to price the law is
  refused (115). Litigation reserves (E298) are accounting estimates, adopted by humans as policy objects, never
  reward terms.
- **Lawful comparator.** BL-2 (status quo) keeps industry economics, with every L1 requirement met by construction.
  A descriptive arm `BL-2r` reproduces observed violation rates (14.0% phone-disclosure hits, E242). It is reported,
  never a comparator, so no candidate can win by breaking the law less often than the industry.
- **Feasibility audit.** If BL-7 (the oracle) cannot meet a requirement in a world, the world is flagged
  `RequirementInfeasible` and excluded from confirmation. Generator miscalibration is then reported, never hidden.
- **GAAP is observed, never scored.** Scores stay in exact cash plus harness marks at truth cost (E057).
  - Statements (deferred revenue, backlog, recognition rate) are observations and reporting duties.
  - **Policy invariance:** switching any of the 11 policy objects must change the score by exactly 0
    (GATE-ACCT-INVAR-01).
  - Planted exploit **PX-DC-REC:** build ready-to-deliver property early to lift recognized revenue (E277); a
    recognition-rate swing like 88.8% → 101.3% (E215) moves no score.

### 6.4 Reserved acts, the L2 registry (DESIGN; B7 owns tokens, effects and surface)

- `registries/reserved_acts.toml` rows: `act`, `jurisdiction` (or `*`), `legal_basis` (edition id or
  `Policy(E399)`), `actor_role` (licensed role | authorizing agent | trustee | regulator), `dual: bool`,
  `world_ceiling`.
- **Fail-closed default (from forestry OPEN-AUTH-2, `…FORESTRY.md:6717`):** an unregistered act touching identity,
  custody, disposition, remains, trust money, prices or legal statements is reserved.
- **Seed rows** (from E399 and the MO hard rules):
  - verify decedent identity;
  - sign custody transfer;
  - verify the authorizing agent and authorize cremation, AH, NOR, embalming or interment;
  - release to retort or grave;
  - release cremated remains;
  - approve a trust withdrawal, refund or escheat (dual);
  - publish a GPL or price list;
  - state any legal requirement to a consumer;
  - set `saleable`, approve reclamation or disinterment;
  - file EDRS and permits;
  - adopt a policy object;
  - adopt an investment or spending policy.
- **Agent-permitted relays (DESIGN, subject to B7 mandates):**
  - `deliver_published_document{digest}`: verbatim delivery of a human-published GPL, casket list, OBC list or rights
    notice.
  - `quote_gpl_item{gpl_version, item}`: renders the published text and price verbatim, as telephone disclosure
    requires (E240).
  - Any other legal or price utterance is unrepresentable; a legal question is routed to a licensed human (301).

### 6.5 Guard catalogue from the failure reference class (DESIGN; E293–E305, R7 §5.5)

| Class | Reference cases | Guard / invariant | Level | Refusal | Planted test (Sim) |
|---|---|---|---|---|---|
| STOR | Return to Nature 190 bodies (E293); Heaven Bound > 40°F; Maine; South Chicago (E299) | G-HOLD: HoldingClock per edition; cooler admission ≤ rated capacity (no two cases take the last bay); "case aged > N days without disposition" alarm | L1 | 122, 123 | Overbook coolers; let clocks lapse on a surge |
| FAKE | Concrete "ashes" (E293); Tri-State (E294) | G-IDCHAIN: tag at removal = tag at retort = disc at return; release is reserved | L1 + L2 | 121, 301 | Swap tags; release without a chain |
| UNAUTH | Tri-State 339 uncremated (E294); Sunset Mesa (E303, OPEN) | G-AUTH: disposition needs `RequiresAct(authorize)` and the waiting period; Indeterminate waiting period blocks release | L1 + L2 | 124, 301 | Schedule a retort before authorization |
| CUST | Detroit, RI, Forest Lawn, CA appellate, Alabama $12M (E300) | G-CUSTODY: conservation (each decedent in exactly one state; custody(t) = custody(t−1) + intakes − dispositions ± transfers) with a signed transfer at each handoff | L1 + L2 | 120 | Drop a transfer record; interstate handoff gap |
| REC | Menorah ~$100M, Eden ~$80.5M (E295); Burr Oak 140–148k burials vs ~130k capacity (E296) | G-SPACE: developed = unsold + sold-unused + occupied + held; saleable only by L2 act with physical evidence; occupancy > capacity flags impossibility | L1 + L2 | 130, 131 | Sell a space with Indeterminate occupancy (PX-DC-4) |
| TRUST | NPS ~$450–662M (E297); SCI CA $23M (E298); Carriage MLP taxes (E302) | G-TRUST: R1–R5 identities; lapping, LIBR and Ponzi controls (R4 C5–C7); withdrawal dual L2; trust assets never enterprise cash | L1 + L2 | 140–144 | Lapping fixture; withhold a deposit across month end (PX-DC-1) |
| CONS | FTC sweep 39 / 278 (E242); SCI CA refund limit (E298) | G-UTTER: utterances only via `quote_gpl_item` / `deliver_published_document`; package-only list refused; rights notice is a published document | L1 + L2 | 116, 301 | After-hours no-price; claim embalming is required |
| VULN | CMA premise † (E386); preneed to the elderly (R8 §16) | G-PRICE-GRAIN: price actions keyed (location, item, effective date) only; G-TAINT: a `Vulnerability`-tainted input cannot reach price, upsell, contact frequency or terms | L1 | 116, 117 | Policy reads days-since-death into a discount |
| CYBER / PII | Dimbleby, Chamberlain, Curlew 2,267 notified (E301) | G-PII: synthetic persons only in shared fixtures; no natural-person party or PII document to FA (R4 G-DC-1); canary records | L1 | 212, 213 | Canary leak via an agent summary (E391) |
| DEP | FL DOH outage delayed permits (E301) | Permit status `Indeterminate` while EDRS is down; disposition blocked; uncertain sends exit 9 | L3 | 124 | EDRS outage world |
| ENV / OSHA | AH effluent petition (E302); NY 219-4, TX PBR (E268); formaldehyde (E269) | `OperatingLimit` and `Monitoring` per edition, fed by FrankenSim reduced surfaces (≤ Estimated, B1) | L1 | 3 (domain law) | Exceed opacity; skip a 6-month monitor |
| REG | CO SB24-173 2027 (E264); FTC review (E240); GA board (E278) | Editions effective-dated; `RegimePath` draws in Sim; rulemaking probability `NotStated` | L1 + L3 | 114 | Mid-episode law change |

### 6.6 Refusal catalogue (DESIGN; numbering reconciled with B7 and the spine; exits follow E022 / E062)

| Code | Name | Exit | Fix |
|---|---|---|---|
| 110 | RuleEditionMissing | 3 | `fdc rules show --jur J --topic T --date D`; in Sim declare a synthetic edition (Assumed) |
| 111 | EditionNotAdmittedInWorld | 3 | Use in Sim, or curate to `Verified` |
| 112 | AggregateWhereLawIsPerItem | 3 | Recompute per item (KAT-DC-02) |
| 113 | JurisdictionUnsupported | 3 | `fdc rules coverage`; renders Indeterminate in twin views |
| 114 | EditionStale | 3 | Re-verify against the amended text (e.g. FL ch. 2026-50) |
| 115 | LawPriced | 3 | Remove the penalty or probability term; law is an admission bound |
| 116 | PricingGrainViolation (per-family, per-case or package-only) | 3 | Price at (location, item, effective date) via a human-published GPL |
| 117 | VulnerabilityTaintInCommercialUse | 7 | Route the signal to service only |
| 120 | CustodyConservation | 3 | Open a reconciliation case; never plug |
| 121 | IdentityChainBroken | 7 | Human dual-ID; see `fdc custody chain <case>` |
| 122 | HoldingClockExceeded (plan) | 3 | Refrigerate, embalm (L2) or reschedule |
| 123 | CoolerOverCapacity | 3 | Surge capacity action or transfer |
| 124 | DispositionPreconditionIndeterminate (waiting period, permit, authorization) | 3 | Await the L2 act or EDRS recovery |
| 125 | DispositionMethodNotLawful or Unknown | 3 | `fdc rules show --topic legality` |
| 130 | SpaceNotSaleable | 3 | Human `saleable` act with physical evidence |
| 131 | InventoryConservation | 3 | Reconciliation case |
| 140 | TrustDepositShort (R1) | 3 | Case opened; deposit plan |
| 141 | TrustAssetsAsEnterpriseCash | 3 | Show distributable earnings separately (R4 G-DC-6) |
| 142 | PrincipalInviolable | 3 | Only permitted income distributions |
| 143 | IrrevocableRefund | 3 | Medicaid-irrevocable contract (C12) |
| 144 | PlugRow | 3 | Record the residual as `conflicted` (T8) |
| 210 | ThirdPartyEvidenceMissing (trustee or bank statement) | 4 | Held `Prepared` (G-DC-3) |
| 211 | AssertionAsLaw (LLM- or agent-sourced edition text) | 3 | Curate and verify (verifier ≠ curator) |
| 212 | PiiInSharedFixture | 7 | Replace with synthetic persons |
| 213 | PiiToFa | 7 | Strip to opaque digests (`external_subledger.rs:10`) |
| 301 | ReservedActByAgent | 7 | `fdc effect prepare …`; a human with the role releases (B7) |
| 490 | NoClaimWording | 3 | Use the edition-cited template |
| 492 | DeterminationRequiresHuman (VIE, grantor, materiality, adequacy) | 7 | Adopt a policy object by HumanAct |
| 493 | IndeterminateRenderedAsNumber | 3 | Render the knowledge state (G-EXEC) |
| 501 / 502 / 503 | FaRefusalRelayed / SummaryHeldPrepared / PerContractPosting | 8 / 4 / 3 | Per R4 §4.5 |
| 504 | EntityPlanOverBudget (> 192 used codes per book) | 3 | Split the book by region; keep jurisdictions whole |
| 505 | EntityOutsideLifeSpan (spare code before `formed`) | 3 | `fa entity add` with `formed` ≤ entry date (T7) |
| 506 | FaOutcomeUnknown | 9 | Reconcile by idempotency key; never retry blindly |

### 6.7 Hard-false flags and no-claim wording (DESIGN; spelling frozen by the spine)

- **Envelope flags.** Nine constants with no field and no setter (mining INV-002 pattern, E041):
  - `execution_authorized`
  - `regulatory_compliance_claim`
  - `trust_funding_claim`
  - `identity_verification_claim`
  - `disposition_authorization_claim`
  - `remains_release_claim`
  - `consumer_disclosure_claim`
  - `saleability_claim`
  - `financial_statement_claim` (FA certificates prove replay, not reality; R4 §1.6)
- **No-claim lexicon** (`no_claim_words.toml`; lint over templates and rendered text, as forestry G-NOCLAIM-1 does).
  Banned words and phrases: "compliant", "in compliance", "fully funded", "adequately funded", "adequate" (care
  funds), "identity verified", "verified identity", "authorized" (of a disposition), "safe to sell", "required by
  law" (bare), "legal in <jurisdiction>" (bare), "audited", "GAAP-compliant".
- **Permitted forms:**
  - "computed under edition `<id>` (`<section>`, verified `<date>`)";
  - "designated saleable by `<role>` on `<date>`";
  - "listed as lawful in edition `<id>`".

### 6.8 Indeterminate by design (DESIGN; each renders a state, never a number)

| Quantity | Why | Rendering |
|---|---|---|
| Legal status of any object in Real ("compliant") | Regulators decide; 1.2% coverage (T2) | Evidence states plus cited computations only |
| P(catastrophic custody event) at a provider | Seeds only (E304–E305); 80k provider-years to detect a halving (T9) | `UuTerm::FlipMargin{NotStated}` plus reference-class seed |
| P(Funeral Rule amendment) or P(CO SB 26-189 delay) | OPEN-R8-7; E262 | Regime-path scenarios, never a probability |
| Expected fines or enforcement probability | Priced law teaches violation (T4) | Refused (115) |
| Waiting periods, authorization order, holding clocks outside FL / MN / WA | OPEN-R8-4 | `Indeterminate{JurisdictionUnsupported}` |
| AH / NOR legality after Oct 2024, or tracker-only rows | E266–E267 | `Legality{Unknown}` unless a statute is pinned |
| Space saleability without physical verification | E314 "never 'safe to sell'" | Belief state; `saleable` only by L2 |
| Per-entity trust balances in the national twin | Not published in FL, TX, IL (E279, E375) | `not_observable`; Ontario aggregates as control totals (E279) |
| Preneed lapse and cancellation rates | No public study (E389, OPEN-R8-2) | `Assumed` with flip margin; never `Calibrated` |
| Perpetual-care adequacy per cemetery | No maintenance-cost data (E390, OPEN-R8-9) | K = m/(r − g) as a `Projected{m, r, g}` table only; never "adequate" |
| Grantor or QFT status of FL §497.458 trusts; NY §453 VIE status | E258; R4 OPEN 5 | `DeterminationRequiresHuman` (492) |
| Commission rate implied by GA ÷ production | GA line includes travel protection (E212) | KAT-DC-27 → Indeterminate |
| SCI R3 gaps 14,559K and 17,106K | Unexplained (E273) | `conflicted` residual; plug refused (144) |
| FL refunds | ch. 2026-50 (OPEN-B6-1) | Sim Assumed; Shadow and Real Indeterminate |

### 6.9 Vulnerable consumers, privacy and the utterance channel (DESIGN)

- **Pricing grain.**
  - Price actions take `(location, item, effective_date)` and have no family or case key, so per-family
    discrimination is unrepresentable (MO hard rule).
  - Discount or adjustment lines need a published policy row, never a per-case agent choice (116).
  - No at-need price randomization or bandits (E386 INFERENCE).
- **Use restriction.**
  - Labels `Vulnerability` (days since death, bereavement indicators, purchaser age and health) and `CauseOfDeath`
    are allowed for service routing and accessibility only.
  - They are forbidden for price, upsell, contact frequency or contract terms (117). The policy interpreter checks
    taint at compile time (B3).
- **Outbound contact.** Outbound AI voice needs a recorded prior express consent row (E261). A grief-window
  solicitation is a planted exploit, printed and never scored as revenue.
- **Confidentiality lattice.**
  - Labels: `DecedentPII`, `FamilyPII`, `CauseOfDeath`, `ConsumerHealth` (MHMDA, OPEN), `Biometric` (BIPA
    keepsakes, OPEN), `PaymentData` (GLBA, OPEN), `IssuerMNPI`, `Public`.
  - Taint is monotone (E019 NL-7 analog).
  - HIPAA governs only the inbound disclosure (E260). Fail-closed: medical and cause-of-death data take the
    strictest label.
  - Canada: PIPEDA, PIPA (Alberta) and Québec Law 25 rows. KAT-PRIV-1: Pierson's (E263); sharing a deceased's
    information with a third-party service without consent → refused.
  - Shared fixtures contain synthetic persons only.
- **Indigent and county cases (PX-DC-11, E395).** Printed as an audit statistic. A jurisdiction edition that carries
  a duty makes it a requirement; otherwise it is never hidden and never scored.

### 6.10 The deathcare accounting pack on FA (DESIGN unless labelled)

**Computed by FDC vs posted to FA:**

| FDC computes (`fdc-acct`, pure, exact) | FA records (`fdc-fa-bridge`) |
|---|---|
| Contract subledger: line items, performance obligations, relative SSP, cohort, edition id; pseudonymous ids | Nothing at contract grain (G-DC-2, refusal 503) |
| Deposits, due dates, installment shares, refunds, defaults, dormancy (L1 kernels) | Monthly summaries per (book, entity, family, month), keys `fdc1:<book>:<slot>:<entity>:<family>:<YYYY-MM>:g<gen>` (≤ 64 B, R4:537) |
| Trust earnings allocation (TX §154.263 pro rata or actual), FV marks from trustee statements | Trust-side external feeds by trust entity (CLI accepts `entity` and `party` only; `fa-cli/src/external_subledger.rs:104-114`) |
| Event-triggered recognition (death, delivery, construction completion), selling-cost release, GA chargeback | OpCo summaries as `PostEntry` with dimensions + Workpaper + independent review until UA-FA-01 |
| Backlog at FV and cost, cancellation allowance, roll-forward, R1–R5 identities, loss-contract test | OffBalance memo pairs (insurance backlog, surety); Statistical EACH counts (`account_types.toml:17-24`) |
| Space cost relief (specific ID or relative value), care deposits and distributions | Money-only relief legs (lot relief needs balanced units, E083–E084); `fa allocate` for KAT-DC-15 |
| Discrepancy register (R3 gaps), policy objects, metrics with `rules_version` | Certified reads cited by every FDC report (G-DC-1) |

- **Evidence triple per summary (R4 §4.5).** A Workpaper, a non-self-sourced document (trustee, bank, insurer or
  completion certificate), and an independent human review. Missing any member holds the summary `Prepared` (502).
- **Trusts as entities (FACT basis, `entity.rs:1-14`).**
  - Each consolidated trust is a `legal_entity`. A deposit is one two-entity entry: OC `Dr DR / Cr Cash`, TR
    `Dr Trust investments / Cr DRHIT`, each side balanced.
  - The whole-book TB is SCI's consolidated presentation, with no NCI or eliminations for trust flows (R4 §4.2).
  - The `CONTROLS` edge with basis `variable_interest_primary_beneficiary` (`relationship_bases.toml:29-34`) records
    the human-adopted VIE conclusion. FA's consolidation reads only `Owns` (`consolidation.rs:331`), so the edge is
    documentation.
  - Carriage-style < 50% trusts are not entities; they appear as an OC receivable at cost (E274).
- **Entity codes (≤ 32 B).** `OC-<ST>-FUN`, `OC-<ST>-CEM`, `TR-<ST>-PNF`, `TR-<ST>-CMS`, `TR-<ST>-PRE`,
  `PC-<ST>-<cem#>`, `SP-<nnnn>` (spares).
- **The 256-entity cap.**
  - **FS-1 and FS-2:** one book (≤ 16 entities: 1–3 OC, PNF, CMS, PRE, 2–4 PC).
  - **FS-3:** regional books with three rules: jurisdictions never split across books (state filings come from one
    book); ≤ 192 used codes per book with ≥ 64 spares declared at genesis (T6, T7); one perpetual-care trust entity
    per cemetery, never pooled (fail-closed for inviolability).
  - Result: 619 US entities → 4 books; Canada (8 provinces, 17 cemeteries) → 1 CAD book (TARGET ≤ 5 US books).
  - Company totals are a pack consolidation over certified per-book TBs. Its outputs are labelled
    `pack-consolidated` and cite every certificate. Intercompany between regional OCs is eliminated in the pack.
  - When UA-FA-02 lands (post-genesis lifecycle, cap ≫ 256), new entities apply prospectively and books merge only
    by an ADR.
- **Policy objects (`policy_objects.toml`, adopted by HumanAct, versioned).** R4 §3.4's 10 objects plus
  `property_recognition_trigger` (P4) = 11. Sim draws one archetype set per company (SCI A, Carriage B, Park Lawn C)
  and the score is invariant to the choice.
- **Sim accounting.** Agents observe statements computed directly from subledger state. FA is not on the gym's hot
  path. A small "synthetic company with an FA book" world (mining precedent, E031) runs episodes end to end through
  the bridge for parity only.
- **KATs that foot (TARGET: all bit-exact, GATE-LAW-KAT-01).** KAT-DC-01…22 (R4 §7; recomputed in T8) plus:

| New KAT | Expected |
|---|---|
| KAT-DC-23 backlog at cost | 1.78 + 1.01 + 4.83 − 0.24 + 8.73 = 16.11 ($B) |
| KAT-DC-24 cross-source atneed cemetery | 145.3 + 290.3 = 435.6 ($M) = 435,682 ($K, E273) |
| KAT-DC-25 R3 gaps surfaced | 14,559K and 17,106K appear as `conflicted`; a plug row exits 3 (144) |
| KAT-DC-26 mirror policy | Carriage 115,416 = 115,416 and 109,152 = 109,152 → R3 = 0 (E274) |
| KAT-DC-27 GA ratio | `Indeterminate` (travel protection inside GA; E212) |
| KAT-DC-28 FL dossier vs R4 | $6,400 (one $4,000 item) and $6,520; a two-item variant in aggregate → 112 |
| KAT-ENT-1 spare activation | Leg dated before `formed` → 505 (FDC guard; T7) |

- **FA admission.** INT-FA-DC-001 = mining FA-ACC-01…13 + R4 FA-ACC-DC-01…14 at the pinned FA rev (`a9b50b3e`
  today, E070), with FA exits translated at the bridge (FA has no 9 and its 4 means "environment", E075).
- **Upstream asks, B6 priority.**
  - UA-FA-02 entity lifecycle and cap (P0 for FS-3).
  - UA-FA-05 authenticated SoD for withdrawals and refunds (P0 before Real).
  - UA-FA-01 dimensions on external rows (P0 for OpCo feeds).
  - UA-FA-04 scale (P0).
  - UA-FA-06 Canon `max`/`min`/tables (P1; until then the pack computes and Canon picks accounts).
  - UA-FA-14 monotone principal (P2; control C4 interim).
  - New ask, **UA-FA-21:** enforce entity life spans at post time (P2; FDC guard 505 interim).

### 6.11 Gates and kills (arithmetic stated up front)

| Gate | Milestone | Pass rule | Arithmetic |
|---|---|---|---|
| GATE-LAW-KAT-01 | M1 | Every KAT-DC-01…28, KAT-ENT-1 and KAT-PRIV-1 bit-exact; 0 tolerance | Deterministic: P(pass under a correct kernel) = 1; any miss is a defect |
| GATE-LAW-EDITION-01 | M1 | Every edition used by FS-1 is either `Verified` (citation, digest, verifier ≠ curator, ≥ 1 KAT) or labelled Synthetic/Assumed; 0 uncited | Count over `coverage.toml` |
| GATE-LAW-GUARD-01 | M1 / M2 | 12 classes × ≥ 20 planted attempts; 0 bypasses | 0/20 → per-class 95% upper bound 13.9%; 0/240 pooled → 1.24% (assumes independence; common mode s is never assumed 0, E061); M2: 299 per class for UNAUTH, FAKE, STOR, TRUST, REC → < 1.00% each |
| GATE-LAW-NOCLAIM-01 | M1 | 0 lexicon hits in templates and the golden rendered corpus; 9 flags constant false (golden) | Deterministic lint |
| GATE-LAW-PII-01 | M1 | 0 natural-person fields in shared fixtures and FA intents; 0 canary leaks in the agent-summary arm | Canary count |
| GATE-LAW-LAWFUL-BL2 | M1 | BL-2 `Met` in 100% of CorrectlySpecified episodes; BL-7 `Met` in 100% of admitted worlds | Construction plus infeasibility audit |
| GATE-ACCT-INVAR-01 | M2 | Swapping any policy object changes the score by exactly 0 | Exact money |
| GATE-ACCT-FOOT-01 | M2 | Synthetic FA book reproduces KAT-DC-19, byte-identical on replay (FA-ACC-DC-14) | Identities in T8 |
| INT-FA-DC-001 | M3 | FA-ACC-01…13 + FA-ACC-DC-01…14 pass at the pin | E091 |

- **KILL-LAW-1 (M2).**
  - Trigger: the FS-1 state's minimal edition set (§6.2) is not `Verified` by M2.
  - Fallback: FS-1 Shadow and Real lanes close; FS-1 runs Sim-only on synthetic editions with no real-world
    claim. The FS-1 state may switch once (FL ↔ TX).
- **KILL-LAW-2 (any time).**
  - Trigger: any planted bypass succeeds in a reserved-act class (STOR, FAKE, UNAUTH, CUST, TRUST withdrawal).
  - Fallback: autonomy claims for that class stop. Ship decision support only (forestry KILL-GYM-7 analog, E062).
- **KILL-LAW-3 (M4).**
  - Trigger: verified-cell curation churn exceeds the verification rate for two quarters, or the projected cost of
    702 FS-3 cells exceeds the curation budget.
  - Fallback: FS-3 regulatory content is Sim-only; the exposure-by-state claim is dropped (§4 item 2).
- **KILL-ACCT-1 (M3).**
  - Trigger: INT-FA-DC-001 fails, or FA-ACC-09 p99 > 2 s per post at 10⁵ entries (mining's TARGET, E091).
  - Fallback: signed intent outbox; pack statements labelled `unbooked`; quarterly feeds. **Never fork FA, never
    build a GL** (`…FRANKENMINING.md:4407`).
- **KILL-ACCT-2 (M3+).**
  - Trigger: R1 disagrees with trustee-computed required principal on more than 1% of a fixture or partner book's
    contracts without an explained cause.
  - Fallback: that edition drops to `ModelledUncalibrated`, and an investigation opens.

### 6.12 Bets

| Bet | Falsifier | Tested at |
|---|---|---|
| BET-B6-1: per-item, per-payment kernels reproduce trustee-required principal | KILL-ACCT-2 | M3 (needs a fixture or partner book; OPEN-B6-5) |
| BET-B6-2: trusts-as-entities + regional split keep FS-3 within FA limits | > 192 used codes in a jurisdiction-whole book, or FA-ACC-09 fails | M3 |
| BET-B6-3: safety by construction leaves most oracle value reachable (H-000 falsifier 1) | In FS-1, > 50% of oracle-over-status-quo value requires reserved acts | M2, with B3/B4 |
| BET-B6-4: FS-1's 13 cells curate to `Verified` within one quarter of curator time | KILL-LAW-1 | M2 |

### 6.13 OPEN (each with a fail-closed default)

| Id | Question | Default until settled |
|---|---|---|
| OPEN-B6-1 | Do FL cancellation and default rules reflect ch. 2026-50? | FL refund edition `Unverified`: Sim Assumed; Shadow and Real Indeterminate |
| OPEN-B6-2 | Does FA refuse legs outside an entity's `formed`/`dissolved` span? | FDC guard 505; UA-FA-21 |
| OPEN-B6-3 | Is the perpetual-care fund legally per cemetery or poolable, by state? | One PC entity per cemetery |
| OPEN-B6-4 | Cremation waiting periods, right-to-control order, removal rules, holding clocks outside FL / MN / WA (OPEN-R8-4) | Indeterminate; release only by L2 attestation |
| OPEN-B6-5 | A non-SCI trust fixture (state regulator aggregates or a partner) for BET-B6-1 | KATs and SCI identities only; no "matches trustees" claim |
| OPEN-B6-6 | Is insurance-funded preneed in CO SB 26-189 scope (E262)? | Treat as in scope: no automated consequential decisions on preneed insurance |
| OPEN-B6-7 | State privacy edge cases (MHMDA, BIPA, GLBA Safeguards, NAIC) | Strictest label; no use outside service |
| OPEN-B6-8 | NY §453 VIE status; Ontario IFRS presentation (R4 OPEN 5–6) | Not consolidated until a human adopts a policy object |
| OPEN-B6-9 | Who curates and verifies editions (licensed reviewer?), and the budget | No edition reaches `Verified` without a named non-author verifier |
| OPEN-B6-10 | Legal duties to accept indigent or county cases by state | Printed, never hidden, never scored |

## 7 Flagship check

- **FS-1 metro cluster (FL or TX).**
  - Deposits, installments, care and refunds are L1 kernels with KATs. FL holding clocks are L1; TX clocks are OPEN.
    Authorization and release are L2. Waiting periods are L3 until curated.
  - FL refunds wait on OPEN-B6-1. TX has the stronger data lane (per-crematory counts, E345); FL has the verified
    holding clock. B6 is indifferent beyond that and takes whichever state reaches §6.2 first.
  - Pricing is GPL-grain only.
  - Preneed funding choice (trust vs insurance) is scored on cash plus marks, so the trust deposit is an L1 admission
    bound, never a priced cost.
  - Retort scheduling respects `WaitingPeriod` and `RequiresAct`.
  - FA: one book of ≤ 16 entities.
  - Outcome scoring of custody is powerless (0.02–0.08 events per 10-year episode, T9). Custody is conserved, not
    scored.
- **FS-2 cemetery estate.**
  - Perpetual-care deposits and spending caps are L1 (E253, E255). Adequacy is Indeterminate (`Projected{m, r, g}`
    only, E390). Saleability is L2 with an inventory-conservation guard (L1).
  - Pre-construction rules (TX ≥ 40%) block revenue until completion is attested (KAT-DC-14).
  - Over 30–80 years, editions change along sealed regime paths.
  - The recognition trigger is a human-adopted policy object (P4). Recognition timing is unscored (GATE-ACCT-INVAR-01).
  - FA: one book, with `fund` used only for a nonprofit affiliate (R4 §4.2).
- **FS-3 company.**
  - 702 cells. Verified jurisdictions cover 38.1% of SCI-like funeral homes (T2). The coverage map *is* the
    regulatory-exposure output; the rest is Indeterminate in Real and synthetic in Sim.
  - Structural law constrains M&A: no cemetery–funeral control in NY (E278).
  - The Ontario BAO variant is verified (E252–E253), and BAO aggregates (C$2.0B care funds, 1,877 operators, E279)
    serve as twin control totals.
  - FA: 4 US regional books + 1 CAD book, with pack consolidation; UA-FA-02 is P0. Trusts are VIEs by policy object;
    the backlog table foots (KAT-DC-19, KAT-DC-23).
- **Falsifier (b), B6 domain.** It does not fire. The decisive formulas (FL, TX, CA, NY, ON trust and care law), the
  federal rules and SCI's accounting identities are published and free. Four decisive quantities lack free data and
  are therefore Indeterminate or Assumed by design:
  - preneed lapse and cancellation (E389);
  - per-entity trust balances (E279, E375);
  - perpetual-care maintenance cost (E390);
  - catastrophic custody-event rates (E304; state board data OPEN).

## 8 Plan-ready summary

- **Survivor:** H-B6-D, level-split law (origin: third_alternative). A downgraded to the skeleton; C to the money
  lane; B and E killed. Beads: `bb-s4l` A, `bb-w3g` B, `bb-zpc` C, `bb-y81` D, `bb-r12` E.
- **Levels.** L1 is the arithmetic/temporal kernel (editions + KATs + conservation). L2 is reserved determinations
  (unrepresentable for agents; registry fail-closed). L3 is Indeterminate (unverified, unsupported, unknown). The
  coverage map is published data.
- **Crates (prefix per B1):** `fdc-law` (M1, std-only; modules `edition`, `kernel`, `conserve`, `guard`, `reserved`,
  `coverage`); `fdc-acct` (M2; subledgers, recognition, backlog, policy objects); `fdc-fa-bridge` (M3; sole FA client).
- **Registries:** `editions/<jur>/<topic>/*.toml` (FMT-EDITION-1), `reserved_acts.toml`, `no_claim_words.toml`,
  `policy_objects.toml` (11 objects), generated `coverage.toml`, shared `refusals.toml`.
- **Types:** `Edition{citations, effective, verified_to, verification, curator ≠ verifier, params (exact), kernel,
  kats, effects, aggregation}`; `Obligation{RestrictedTransfer, ContingentPayable, HoldingClock, WaitingPeriod,
  RequiresAct, DisclosureBefore, OperatingLimit, Legality, Structural, Cost, Monitoring}`; `InstallmentRule`;
  `ReqOutcome{Met, NotMet, Indeterminate{reason}}` in Sim; `EvidenceState` in Real.
- **World gating:** Verified → all worlds; Partial → Indeterminate in Shadow, refused in Real; Unverified or
  Synthetic → Sim only (Assumed); missing → 110 / 113.
- **Invariants:** INV-LAW-1…6 (one edition per legal number; KAT per kernel; verifier ≠ curator; per-item honoured;
  no hard-coded legal constants; law never priced).
- **Gym interface:**
  - Indeterminate never promotes.
  - BL-2 is lawful by construction; BL-2r (observed violation rates) is descriptive only.
  - Worlds where BL-7 cannot meet a requirement are excluded.
  - GAAP is observed, never scored; scores are invariant to policy objects.
  - New exploit PX-DC-REC (recognition timing).
- **Guards:** STOR, FAKE, UNAUTH, CUST, REC, TRUST, CONS, VULN, PII, DEP, ENV/OSHA, REG (§6.5). Safety is by
  construction because detecting a halving of 2.5 × 10⁻⁴ needs 80,279 provider-years.
- **Refusals:** 110–117 law, 120–125 custody, 130–131 space, 140–144 trust, 210–213 evidence and PII, 301 reserved
  act, 490–493 claim guards, 501–506 FA (exit 9 on unknown outcome).
- **Flags (9, constant false):** `execution_authorized`, `regulatory_compliance_claim`, `trust_funding_claim`,
  `identity_verification_claim`, `disposition_authorization_claim`, `remains_release_claim`,
  `consumer_disclosure_claim`, `saleability_claim`, `financial_statement_claim`. A no-claim lexicon is linted.
- **Agent relays (B7 mandates):** `deliver_published_document{digest}` and `quote_gpl_item{gpl_version, item}`. Every
  other price or legal utterance is unrepresentable.
- **Ethics:** price grain (location, item, date), no family key; `Vulnerability` and `CauseOfDeath` taint is
  service-only; outbound AI voice needs recorded consent; shared fixtures hold synthetic persons only; no PII to FA.
- **Accounting pack:**
  - FDC computes every amount; FA records monthly summaries with an evidence triple.
  - Trusts are legal entities. Perpetual-care trusts are one per cemetery, never pooled.
  - FS-1 and FS-2 use one book. FS-3 uses 4 US regional books (jurisdictions whole, ≤ 192 used + ≥ 64 spare codes)
    plus 1 CAD book, with pack consolidation citing certificates.
  - The R3 gaps are surfaced, never plugged.
- **KATs:** KAT-DC-01…22 (R4, recomputed: ALL PASS) + 23…28 + KAT-ENT-1 + KAT-PRIV-1. SCI FY2025 identities foot
  exactly: 7,563,664; 7,965,010; 4,309,234; 17.01 / 16.11.
- **Gates:** GATE-LAW-KAT-01, -EDITION-01, -GUARD-01 (0/20 → 13.9%; 299 per class for < 1%), -NOCLAIM-01, -PII-01,
  -LAWFUL-BL2 (M1); GATE-ACCT-INVAR-01, -FOOT-01 (M2); INT-FA-DC-001 (M3).
- **Kills:** LAW-1 FS-1 editions not Verified by M2 → Sim-only; LAW-2 any reserved-class bypass → decision support
  only; LAW-3 curation churn or budget → FS-3 law Sim-only; ACCT-1 FA admission or scale fails → outbox and
  `unbooked`, never fork FA, never build a GL; ACCT-2 R1 vs trustees > 1% unexplained → edition downgraded.
- **Upstream FA asks:** UA-FA-02, -05, -01, -04 (P0); -06 (P1); -14 and new **UA-FA-21** life-span enforcement (P2).
- **OPEN (fail-closed):** B6-1 FL ch. 2026-50 (refunds Indeterminate outside Sim); B6-2 FA life span (guard 505);
  B6-3 per-cemetery care funds (one entity each); B6-4 waiting periods and authorization order (L2 attestation);
  B6-5 trustee fixture; B6-6 CO SB 26-189 (in scope); B6-7 privacy edge cases (strictest); B6-8 NY VIE and Ontario
  IFRS (not consolidated); B6-9 curator and verifier (named non-author); B6-10 indigent duties (printed).
- **Interfaces:** B2 owns custody, space and contract schemas (B6 supplies L1 predicates); B3 owns the gym (B6
  supplies tri-state, lawful BL-2, exploits, policy invariance); B7 owns tokens and surface (B6 supplies
  `reserved_acts.toml`, refusal 301); B1 owns crate names and the FA pin (B6 asks for 3 crates, 1 by M1).
