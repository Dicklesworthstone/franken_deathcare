# X3 · cc_1 cross-examines B4 (decisions, markets, value)

| Item | Record |
|---|---|
| Pass | X3, wave 1, pane `cc_1`, session `RS-20261128-how-should-frankendeathcare-be` |
| Target | `analyses/B4_decisions_markets_value.md` (Codex, `cod_1`), beads `bb-pp4` (A), `bb-j56` (B), `bb-ks7` (C), `bb-n35` (D) |
| Operators used | † Theory-Kill (C, §0 hypothesis), ✂ Exclusion-Test (A vs A′, slack vs congestion), ⊘ Level-Split (ops / gate / obligation tiers), ⊞ Scale-Check (value shares, structural overflow) |
| Inputs read | B4 in full; `intake/MO-X-cross-exam.md`; `intake/question_of_record.md`; MOR rows cited by B4 plus its corrections; R4 (`planning/research/R4_…pack.md:393,457-460,520-536,800-808`); §0 of B2, B3, B5, B6, B7; `B6:170-184,620-630`; B1 |
| Executions | X3-E1: `python3 -I deliverables/scripts/b4_fs1_probe.py` (all values reproduced). X3-E2: Erlang-A/B re-derived by different methods. X3-E3: `b3_p1b_auth_latency.py`. X3-P1: new overflow probe, run inline (Appendix A). `git show` at B4's pins. One web read of four 2026 Florida Statutes pages. No cargo, no sibling writes. |
| Conflict of interest | I wrote B1. Where a seam involves B1 (trust topology, crate map), I state the evidence against it explicitly. |
| Labels | **VERIFIED**, **WRONG**, **UNVERIFIABLE** (locator audit). **DERIVATION**: arithmetic on cited inputs. **ASSUMED**: my Fermi input. **[U]**: not verified here. |

---

## 0. Bottom line

1. **B4's arithmetic is clean.**
   - 32 sampled locators: 29 VERIFIED, 0 WRONG, 1 conflict already recorded in MOR (L31), 1 unverifiable here (L32), and 1 unsourced fixture input (L14) that B4 does not claim is sourced (§1).
   - Every probe number reproduces. The queue tables also reproduce to 10⁻⁶ by two independent methods (X3-E2).
   - Both statute claims hold against the 2026 Florida Statutes: §497.458(1)(a) per-item maximum, and §497.268 10% / $25.
2. **The decisive weakness is inference, not citation.** B4's case for its funded architecture (C) is that independent site plans double-book a slot. That kills only plans *without shared state*. A local heuristic plus a shared reservation ledger and a consolidated-cost rule (call it **A′**) also fixes double-booking:
   - In B4's own two-arrival fixture, a one-line max-regret rule reaches the $80 optimum exactly.
   - FIFO with a lock is off by $7.50 per conflicting pair in expectation.
3. **B4's fixture contains its own planted slack.** It sends 300 cremations to trade at $420 while 780 of 2,080 nominal internal slots sit idle.
   - My probe X3-P1 runs B4's capacity (2 retorts × 4 a day, E283) with seasonality from E210, 10% bariatric load and E283 downtime.
   - Structural overflow is **0.5–46 cases a year** (p90 ≤ 69), not 300.
   - So the "+$33k scheduling" lever is recovered by internal-first earliest-deadline dispatch, not by a coupled optimizer.
   - B4 rejects "annual-average capacity arguments" but derives its own scheduling value from one.
4. **The §0 HYPOTHESIS ("economically material coordination") is contradicted by B4's own numbers and by two sibling passes.**

   | Source | Operations-tier value |
   |---|---|
   | B4 §6.8, dense state | 0.34% of fixture revenue |
   | B3 P1 | 0.1–1.0% |
   | B1 X-B1-13 (physics-sensitive cost) | 0.28–0.47% |

   B4's material numbers sit elsewhere:
   - a ±$1.1M NPV swing on a capacity build;
   - about $57k present value per preneed cohort in trust-funding shortfall;
   - ±$60k a year on one 5% price move.

   B3 also finds that halving human-gate latency is worth 0.84× the whole closed-loop control value; I reproduced it in X3-E3. B4 names authorization steps in its dwell model (§6.4), but none of its fixtures or gates carries a gate-latency term.
5. **Dispositions (full table §5).** A: AMEND / partial RESURRECT as A′, the funded M1 architecture. B: UPHOLD. C: DOWNGRADE (its integrity core *is* A′; the optimizer and the untested cross-tier envelopes become a challenger lane). D: UPHOLD + AMEND (ground the option in FS-1; first evidence purchase is a trade-reason audit). §0 value hypothesis: DOWNGRADE.

6. **One ethics hazard.** Pricing "demand for adjacency" (§6.5, cemetery markets) uses the presence of an interred relative as a price signal. That is a grief and vulnerability signal under the hard rules, so it should be made unrepresentable.

---

## 1. Locator audit (32 sampled; load-bearing first)

| # | B4 claim (location) | Source opened | Result |
|---|---|---|---|
| L1–L4 | SCI 1,485 / 500 / 312 combinations at YE2025; $17.0B preneed backlog; Carriage 155 / 28; SCI comparable cohort resets, core vs direct (§0) | E200, E217 (17.01 at fair value), E233, E206/E208 | **VERIFIED** (4 claims) |
| L5 | Erlang-A table 16.43/12.50 … 11.44/7.20% (§3.1) | E388; X3-E1; X3-E2 (power iteration, uniformized CTMC) | **VERIFIED** to 10⁻⁶ by an independent method |
| L6 | Cooler blocking 0.465% → 14.321%; minimum slots 31 / 45 (§3.1) | X3-E1; X3-E2 (direct log-sum Erlang-B); E387 | **VERIFIED** |
| L7 | $80 exact two-arrival optimum; empty set under outage (§3.1) | X3-E1 assertions | **VERIFIED** (arithmetic). The inference is attacked in §2.1. |
| L8 | +$59,692.50 / −$24,840; break-even 90.50%, ε ≈ 1.90 (§3.2) | X3-E1; by hand: 1,000/1,105 = 0.9050, (1 − 0.905)/0.05 = 1.90 | **VERIFIED** |
| L9 | FL §497.458(1)(a) per-merchandise-item maximum (§3.3) | E245 (re-fetched): "…whichever is greater, for each item of merchandise sold" | **VERIFIED** |
| L10 | $4,350 vs $4,160; $190 per contract; $38,000 for 200 (§3.3, §6.8) | X3-E1; E246 (R4's two-item variant) | **VERIFIED** |
| L11 | Care deposit 10% of burial-right sums, $25 floor, FL §497.268 (§6.6, §6.8) | 2026 Florida Statutes §497.268(1)(a), catchline "Care and maintenance trust fund, percentage of payments for burial rights to be deposited"; E253 | **VERIFIED**. Note: B5 cites §497.263 for care, which is the licensure section (a $50,000 fund for a *new* cemetery). B4's cite is the correct one. |
| L12 | Capacity option: −$694,790 / +$412,373 / −$141,209 / +$170,914; break-even 1,176.52 (§3.4) | X3-E1; annuity 6.7101 by hand | **VERIFIED** |
| L13 | 4 modeled runs per retort-day (§6.8) | E283 "4 / 8 cases a day on 1 / 2 shifts" | **VERIFIED**. The 260 operating days are an unstated fixture input. |
| L14 | Trade $420 vs internal $145 (§3.3, §6.8) | E281 and E283 give a trade fee of about $350 (single 2021 source) | **Fixture, not sourced.** If the $70 difference is not transport, the saving per shifted case is $205, not $275 (×0.745). |
| L15 | 64% cremation, 250 cases a home (§6.8) | E209 (SCI comparable 64.4%), E238 (CANA 62.8%), E229 (241.5 a location) | **VERIFIED** as plausible anchors |
| L16 | Contribution 21.16% / 21.34%; dense = 0.34% of revenue, 1.59% of contribution (§6.8) | by hand: 2.7355/12.93; 3.3355/15.63; 53/15,630; 53/3,335.5 | **VERIFIED** |
| L17 | $5,913 vs $5,303 → about $611 short (§6.8) | 4,400·1.03¹⁰ = 5,913.2; 4,350·1.02¹⁰ = 5,302.6 | **VERIFIED** |
| L18 | K = m/(r − g): $300 corpus → $12 at 4%, $6 at 2% (§6.6) | E390 | **VERIFIED** |
| L19 | 299 zero-failure units bound a rate below 1% (§6.10) | 1 − 0.05^(1/299) = 0.00997; n = 298 gives 0.01000 | **VERIFIED** |
| L20–L22 | Mining `fmine-decide/src/lib.rs:22–30,123,244`; `fmine-core/CONTRACT.md:63`; `fmine-plant/CONTRACT.md:5–11` @ `c3ca2af8` (§3.5) | `git show c3ca2af8:…` | **VERIFIED**: `FlipMargin` (:22), `rank_voi_campaigns` (:123), `DecisionCard` (:244); "three-gap mine-plan certificate"; "refuses unclosed unit or whole-plant balances" |
| L23 | `fnx-algorithms` integer network simplex @ `24ade9a0` (§6.9) | `git ls-tree` | **VERIFIED**: `crates/fnx-algorithms/src/network_simplex_int.rs` |
| L24 | `fsci-opt/src/linprog.rs` @ `60b91bf1` (§6.9) | `git show` | **VERIFIED**: `pub fn linprog` (:208). The API is dense (`a_ub: &[Vec<f64>]`, :210), so B4's "diagnostic bound only" posture is correct. |
| L25 | FrankenSim refrigeration loop, doorway, conduction, burner, hydrostatics (§6.9, E186–E197) | E186, E187, E194, E190, E196 | **VERIFIED** |
| L26 | FrankenSim pin `09fa00f3ff76…`, FA pin `a9b50b3e8103…` (header) | `git rev-parse HEAD` | **VERIFIED** |
| L27–L30 | FTC telephone price disclosure; SCI–Stewart local markets and divestitures; SCI local-scale levers; Texas per-site report fields (§2, §3.2, §7) | E240; E384 (59 markets; 53 homes, 38 cemeteries); E230 (management claim); E345 | **VERIFIED** (4 claims) |
| L31 | CDC WONDER suppresses "one through nine" (§7) | E321 says sub-national 0–9; MOR correction 13 | **CONFLICT, already recorded** (0–9 vs 1–9 unreconciled). Not load-bearing in B4. |
| L32 | SEC URLs and OR-Tools CP-SAT URL | not fetched. SEC blocks automated agents without a contact header, which I will not send. | **UNVERIFIABLE** here. SEC content is VERIFIED through E200/E217/E233. CP-SAT is not load-bearing. |

**Audit verdict:** no invented citation and no wrong number. The weakest locators are L14 (trade $420 against an anchor of about $350) and the unsourced 260-day operating calendar. Both feed the coordination value.

---

## 2. Attacks on SURVIVE verdicts and design elements

### 2.1 H-B4-C, "couple rolling subproblems through reservations and the consolidated ledger" (SURVIVE, amended)

Beyond a shared ledger, C claims two things: finite-horizon schedulers coupled by *dated reservations*, and an *enterprise↔cluster envelope* coupling (cash restrictions and obligations down; capacity and delivery envelopes up).

**Attack 1: the CDT does not discriminate C from A′ (✂).** B4's test for C is "the exact $80 two-arrival optimum, simultaneous revision and outage controls" (§2). Internal costs $25 per case; trade costs $55 (case 1) and $70 (case 2).

| Policy | Cost |
|---|---|
| Optimum | $80 |
| FIFO + lock, case 1 first (takes internal; case 2 trades) | $95 |
| FIFO + lock, case 2 first | $80 |
| FIFO + lock, expected over orderings | **$87.50 (gap $7.50)** |
| Max-regret (internal to the larger trade − internal delta, 45 vs 30) | $80 always |

The outage mutation is infeasible for *every* architecture. So the CDT separates shared from unshared state, **not** C from A′. C's own falsifier ("fails to produce positive net held-out value versus strong decomposed OR") remains untested.

**Attack 2: the fixture's scheduling value is planted slack (⊞, ✂).**
§6.8 sends 300 cremations to trade at $420 while internal use is 1,300 / 2,080 = 62.5%. The "dense" lever redirects 120 "verified shiftable" cases for +$33,000, with no reason given why the other 180 cannot shift. X3-P1 (Appendix A) simulates B4's own capacity: 2 retorts × 4 a day (E283); seasonality fitted to SCI's Q1/Q3 = 1.172 (E210); 10% bariatric at 1.5 slots (ASSUMED); hearth (p = 0.46 per retort-year, 3 days) and reline (p = 0.27, 10 days) outages from E283 intervals at ≈800 cases per retort-year; release-to-cremation window W.

  | Calendar | W = 2 d | W = 3 d | W = 5 d |
  |---|---|---|---|
  | Mon–Fri, no downtime | 14.9 / yr | 1.9 | 0.0 |
  | Mon–Fri, + bariatric + downtime | **46.1** (p90 69) | 19.4 (p90 40) | 7.0 (p90 20) |
  | Mon–Sat, + bariatric + downtime | 5.1 | 2.6 | 0.5 |

- Structural trade is 0.5–46 cases a year against 300 assumed. The recoverable 254–300 cases are worth $70–82k a year at B4's $275 delta ($52–62k at E281's $350 fee). A trivial internal-first earliest-deadline rule recovers them: a **comparator capability, not C's value**.
- This inverts B4's own self-criticism: it "reject[s] … annual-average capacity arguments" (§0), yet its scheduling lever is one (shiftable × $275, no peak model).
- Caveat: if trade is used for *distance*, not congestion, shifting raises transport (B4's sparse state, $90k). The trade *reason* is then the decisive unknown (§2.2).
- Legal bound to model: FL §497.607(1), "The cremation must be performed within 48 hours after a specified time which has been agreed to in writing by the person authorizing the cremation" (2026 edition). A scheduling commitment, not a free queue; it bounds peak smoothing through cooler dwell.

**Attack 3: the cross-tier envelope coupling is untested (†).** B4's distinctive mechanism ("Enterprise states pass cash restrictions and obligations downward and receive feasible capacity/delivery envelopes", §2, §6.1) appears in no fixture, gate or KAT where an envelope flips a cluster decision. The one cross-segment case (§3.3: $600 internal bill vs $420 trade vs $145 marginal) is solved by an **accounting rule**: evaluate at consolidated incremental cost and eliminate internal transfers. No optimizer coupling is needed. G03 is cluster-only. Without a planted case where coupling changes an action, the coupling is unfalsifiable as specified.

**Attack 4: the floor arithmetic (⊞).** G03 needs a lower confidence bound above `max($25,000, 0.5% × contribution)`, which is $25k for FS-1 (0.5% × $3.3355M = $16.7k). Dense +$53k gross leaves $28k for software, oversight and replanning (B4 §6.10). In sparse and outage states the right policy is "do not pool or shift", worth 0 (§2.4). After Attack 2, C's value over A′ in the retort mechanism is about 0.

**Disposition: DOWNGRADE.** **UPHOLD** the integrity core: versioned reservations, at most one live reservation per resource, the uncertain-send freeze, the cash/obligation bridge and the independent first-action check. That core *is* A′ plus B7's effect machine. **DOWNGRADE** the optimizer and envelope coupling to a challenger lane, funded only once a planted envelope case exists (new B4-G06) and G03 has been run against A′.

### 2.2 H-B4-D, "buy evidence and reversible options" (SURVIVE, amended, low)

**Attack 1: the option example is not FS-1's problem (⊞).** §3.4 prices a $1.5M build against 800–1,400 *shiftable* annual cases. The FS-1 fixture has 300 trade cases, 780 idle nominal slots and structural overflow of 0.5–46 a year (X3-P1). A build pays only if the cluster sells trade cremation to *third parties*: a different business, with a permit question (E268) B4 never states. The arithmetic is right (L12); the scenario is not FS-1's.

**Attack 2: price evidence channels are constrained (⊘).** D's "smallest sufficient aggregate measurement" of price response cannot be an agent experiment, because GPL publication is a reserved human act and per-family variation is banned. Admissible evidence is (i) a human-authorized schedule-wide uniform change observed before and after, or (ii) natural experiments (competitor entry or exit, CA 2013 posting, UK CMA; E386). Both take months to years, so for price D usually reduces to *hold*. B4 half-says this (§6.5); D should say it outright.

**Failed attack:** D's EVSI arithmetic does not overstate value. The $170,914 is an explicit upper bound with assumed weights and the delay caveat (§3.4, HYPOTHESIS).

**Disposition: UPHOLD with AMEND.**
- Re-ground the option example in FS-1: trade reservation vs internal-first vs an add-a-retort decision driven by outage tails, using B1's X-B1-14 cycle-time sensitivity.
- Make the **first evidence purchase a trade-reason audit**: tag each of the 300 trade cases as congestion, compatibility, distance, family choice or contract. It is cheaper than any optimizer and dominates C's value (Attack 2 above).

### 2.3 B4 §0 HYPOTHESIS, "the near-term opportunity is economically material coordination"

| Tier | B4 (own fixture) | Sibling evidence | Who acts |
|---|---|---|---|
| Ops coordination (crew, cooler, retort, transport) | ≤ +$53k a year = 0.34% of revenue, mostly capturable by A′ (§2.1) | B3 P1: 0.1–1.0% of cluster revenue; B1 X-B1-13: physics-sensitive cost 0.28–0.47% | agent proposes; per-case release is a HumanAct (B7) |
| Human-gate latency | named in §6.4 dwell; absent from every fixture and gate | B3 P1b: halving latency = 0.84× all closed-loop control value (X3-E3: −$34,585 vs −$41,047 a year) | humans act; agents improve ActPacket completeness (B7) |
| Price schedule | +$59.7k or −$24.8k a year on a 5% direct-cremation move | B7: price lookup has no caller argument | human publishes |
| Preneed funding and product | ≈ $611 nominal Y10 shortfall per trust contract → 200 × $611 / 1.08¹⁰ ≈ **$56.6k PV per cohort** (DERIVATION) | B3 P3: preneed value flips sign on r − g | human executes the contract |
| Lumpy capital and evidence | ±$1.1M NPV swing; EVSI ≤ $171k | B3 P2: register evidence $0–$65M by class | human approves |

B4's own §6.8 concedes the dense saving is "insufficient to assert a large industry value pool", which contradicts §0's "economically material". **Disposition: DOWNGRADE.** The defensible thesis is stated in §4.1.

### 2.4 Framing of "+$53k / −$73.5k / −$94.5k"

These are values of a **forced action** (pool and shift) in three states, not outcomes of coordination. A coordinator that observes the state takes max(0, ·) = +$53k / 0 / 0 (density is observable; outage exposure partly). "Reject unconditional pooling" is a valid existence argument, but nobody proposed unconditional pooling. Read the MO seam as "the sign of naive pooling depends on state", not "coordination loses money in stress". **AMEND (framing).**

### 2.5 Design elements

- **§6.1 types and `check()`. AMEND (ownership).** `Reservation`, `PlanningSnapshot` and `check(candidate, latest_snapshot)` duplicate B2's site/resource register (B2 §0) and B7's effect machine with its uncertain-send ledger (B7 §0.1). Three owners of "at most one live reservation" will drift. Reservation is an event in B2's register; `check()` is B7's release precondition; B4 owns the solver, `Candidate`, envelopes and `DecisionCard`. B4 already defers the send side to B7 (§6.1) and should defer the commit side too.
- **§6.2 objective. UPHOLD + AMEND.** "Discounted consolidated unrestricted cash flow plus a harness-owned net continuation value" matches B3's S (trust assets and care duty in M_runoff) and B6's never-score-statements rule. Define G03's "paired net annualized value" in B3's units (CRN-paired ΔS ÷ annuity factor), or G03 and B3's lanes measure different things.
- **§6.4 cooler and retort. AMEND (hidden assumption).** Dwell is a stationary mean (3 or 4 days) and retort eligibility is a token. Neither carries the latency of the 6–7 gated acts per case (B3 P4e) or the FL §497.607(1) 48-hour-after-agreed-time window. B7 specifies a sealed `HumanActModel` with sampled latency in Sim (B7 §0.8). B4's DES should draw dwell from it. Otherwise it optimizes only the visible part of the problem and misses a lever B3 measured at about the size of all control.
- **§6.5 pricing. UPHOLD + ethics AMEND.** Uniform schedules, human GPL review, no family personalization and per-tier quotes are right and match B7's caller-free price lookup. **Hazard:** "Estimate demand for adjacency or prestige" (cemetery markets). Adjacency to an *occupied family grave* is a price attribute faced only by relatives of an interred person, so it prices lock-in created by a death. Make relationship-to-an-interred-person unrepresentable as a price or tier attribute (physical attributes such as section, view and frontage stay allowed), and add it to B6 L2 / B7's forbidden attributes.
- **§6.6 perpetual care. UPHOLD.** L11 is verified, and K = m/(r − g) is a screen, never "adequate" (`B6:565`).
- **§6.9 solver posture. UPHOLD.** The off-process CP-SAT oracle after provenance and B1 approval matches B1's Oracle posture. fsci-opt is dense (L24) and used only for bounds. fnx must be consumed with its asupersync feature off (crates.io 0.4.1 caps it `<0.7`, E121/E130).
- **§6.10 gates. AMEND.** G01 adds the wedge jurisdiction's known answers (§4.2). G03's comparator must be **A′**, with a gate-latency family in the misspecification set. New **B4-G06** requires at least one planted case where an enterprise envelope flips a cluster action; otherwise remove the coupling.
- **§0 reserved list. AMEND.** B4 lists price publication, custody, disposition, trust withdrawal and legal-requirement statements. It omits eight of B7's twelve HumanActs: identity verification, case acceptance, authorization verification, release of cremated remains, posting approvals, `saleable`, preneed contract execution, EDRS signatures. This bites in §6.6, which blocks unknown geometry from "bookable" without saying only a human declares `saleable`. Import B7's list by reference.
- **§7 falsifier (b). UPHOLD.** It honestly concludes there is no public-only basis for operational, pricing or trust policy at named properties (E373–E376).

---

## 3. KILL check

- **H-B4-A (KILL): partial RESURRECT as A′.** The double-booking counterexample (§3.1) kills the bead's literal claim ("Independent local rules with fixed tariffs and transfer prices"). It does not kill the realistic industry baseline: dispatch-board heuristics + a shared reservation ledger + consolidated-cost evaluation. That baseline hits the fixture optimum with max-regret (§2.1) and recovers all of the fixture's recoverable trade with internal-first EDF (X3-P1). B4 keeps "a typed site heuristic as comparator and an admitted fallback". Upgrade it to the **funded M1 architecture**, with C's optimizer as challenger. It is cheaper, fits B1's 12-crate M1 cap without a planning service, and matches B5's Attack 5 (classical OR may capture almost all lawful reversible value).
- **H-B4-B (DOWNGRADE): no resurrection.** The two-tariff test (L8) is a correct identification argument, and the nonstationary-occupancy CDT reproduces through the cooler table (L6). Keep B as a bounded exact oracle.

---

## 4. Integration seams

### 4.1 Where the value is (B1 / B3 / B4)

- **Consensus.** Three independent passes put operations-tier value under 1% of FS-1 revenue: B4 dense 0.34%, B3 0.1–1.0%, B1 physics-sensitive cost 0.28–0.47%. None supports a commercial thesis of "agentic operations".
- **What the plan can defend** (DESIGN, falsifiable):
  - **Ops tier: feasibility and safety, not dollars.** Zero double-bookings, deadline and custody invariants, explicit infeasibility. A′ + B7 delivers it, and it is measured in breaches avoided (B6 safety by construction).
  - **Gate boundary: authority load and latency.** Agents prepare complete `ActPacket`s and humans sign faster. Measured by B7's authority load and B3's latency lever (0.84× control).
  - **Obligation and enterprise tier: decision quality on lumpy, slow-resolving commitments.** Preneed funding under r − g, care adequacy, capacity options, register-evidence purchases. These dominate the fixture dollars in B4 and B3, but are model-conditional (B3 P3). Score them through B3's M_runoff/M_going, never through margin.
- **H-000 falsifier (1)** ("more than half of the value an oracle policy captures over status quo requires acts in the reserved set"):
  - *Broad* reading: every cremation needs a human "release to retort", so 100% "requires" reserved acts and the falsifier fires trivially. Useless.
  - *Narrow* reading: value that needs a reserved act's **content** to change (a new GPL; a different funding choice in executed contracts). B4's fixture then splits annual oracle value roughly as price ≤ $59.7k, funding ≈ $56.6k PV per cohort, coordination ≤ $53k. About two-thirds sits behind reserved-content acts (DERIVATION; fixture inputs, only roughly commensurable).
  - **The lead must fix the reading before B3 calibrates.** Under the narrow reading the falsifier is near the firing line.

### 4.2 Wedge geography and size (B4 / B5 / B6 / QoR)

- B4's fixture is a synthetic **Florida** metro: 10 homes, 3 cemeteries, 2,500 cases, 2 retorts. That is inside QoR FS-1 (8–15 homes, 2–4 cemeteries).
- B5's wedge `Analog-TX-Cluster-01` is **Texas**, with 5 homes, 2 cemeteries and about 1,600 cases. 5 homes is **below** QoR FS-1's 8–15.
- B4's trust known-answer (the $190 per-item trap) is Florida-specific. Texas retention is "Seller retains ≤ ½ of each payment until it has received 10% of the total price", with the remainder in trust (R4:393). That rule has no per-item merchandise maximum ([U] beyond R4; verify TX Fin. Code ch. 154).
- **AMEND:** G01 must carry the wedge jurisdiction's deposit known answers (TX ch. 154; B6 verified FL, TX, CA, NY, ON). Florida stays as the second edition, and is B5's named fallback (`B5:148`).
- B4's 2,500-case fixture and B5's 1,600 differ by 1.56×. Both should be scenario rows in one FS-1 family, not two flagships.

### 4.3 Trust entities vs the 256 cap (B1 / B6). Evidence against my own B1.

- **Law (Florida).** §497.268(1): "Each cemetery company shall set aside and deposit in **its** care and maintenance trust fund…" (2026 edition). §497.263(3)(a) requires at least $50,000 in a fund before a *new* cemetery is licensed. So a care fund attaches to each licensed cemetery company. Whether a multi-cemetery company holds one licence per cemetery is **[U]**.
- **FA.** FA has a `fund` dimension kind (E080) but "does not enforce a per-dimension balance" (`B6:172-173`, citing `registries/verbs.toml:896`). FA-certified per-fund balances therefore need a per-cemetery *entity*.
- **Verdict.** For perpetual care, B6's fail-closed rule (one entity per cemetery, never pooled: 619 entities, 4 US books + 1 CAD book) is better grounded than my B1's master-trust topology. B1's "216 under master trusts" is correct arithmetic, but is lawful only where a state permits a multi-cemetery care instrument ([U]); R4 marks master trusts HYPOTHESIS (R4:457-460). B1 should adopt B6's care-trust topology and keep master trusts only for preneed funeral trusts where law permits. B4 takes no side and needs no change.

### 4.4 Human gates (B3 / B7 / B4)

- B3's sealed human-gate service with approver personas and B7's HumanActs (minted only in `fdcare-authd`, with a sealed `HumanActModel` in Sim) are the **same object at two levels**: B7 defines the act and its authority, B3 its simulated latency and error. **Latency ownership:** B3 owns the distribution (persona family), B7 the act; B4 must consume it as a stochastic delay in its dispatch, cooler and retort DES, which none of its fixtures do (§2.5).
- **Reserved-act lists.** B4 names four of B7's twelve HumanActs (GPL publication, custody, disposition, trust withdrawal), mentions "trustees and controllers" generically (§8), and omits eight (§2.5). B3's ≈19,000 gated acts a year (≈52 a day, 6–7 per case, P4e) implies ≈7.6 per case on B4's 2,500 cases, which is consistent. I found no contradiction between B6 L2 and B7 on the acts B4 touches.

### 4.5 Score vs books, national twin, names

- **Score vs books.** B4 §6.2 matches B3's S and B6's invariance rule. B1's SimFold (`authoritative: false`) is the right home for B4's `Candidate` ledger bridge. AMEND: G03 may *scale* on operating contribution but must never use it as the *statistic*.
- **National twin.** B4 needs only a versioned cluster route matrix (§6.9) and defers the national layer (§6.10). This is consistent with B5's M0 skeleton. No conflict.
- **Names.** B4 names no crates (no conflict with `fdcare-`). **Seam in my own B1:** B1's 12-crate M1 map has no home for B4's planners or `DecisionCard` (mining has `fmine-decide`). Keep them as `fdcare-world` modules through M1, then make an `fdcare-decide` crate by ADR at M2.

---

## 5. Disposition table

| ID | Target verdict | X3 disposition | Decisive evidence | What the plan should do |
|---|---|---|---|---|
| H-B4-A `bb-pp4` | KILL | **AMEND / partial RESURRECT (A′)** | Kill valid only for no-shared-state plans; max-regret rule hits the $80 optimum; internal-first EDF recovers the fixture's trade slack (X3-P1) | Fund A′ (local heuristics + shared reservation register + consolidated incremental cost + checker) as the M1 architecture; keep literal A killed |
| H-B4-B `bb-j56` | DOWNGRADE | **UPHOLD** | Two-tariff identification (L8); cooler nonstationarity (L6) | Bounded exact oracle and stress tool only |
| H-B4-C `bb-ks7` | SURVIVE (amended) | **DOWNGRADE** | CDT does not separate C from A′; scheduling value is planted slack; envelope coupling untested; floor arithmetic ≤ $28k headroom in the best state | Keep the integrity core (it *is* A′ + B7); optimizer and envelopes become a challenger lane gated by G03-vs-A′ and new G06 |
| H-B4-D `bb-n35` | SURVIVE (amended, low) | **UPHOLD + AMEND** | EVSI arithmetic sound; option example not FS-1's problem; price evidence channels limited to human-authorized uniform changes and natural experiments | Re-ground the option in FS-1 outage tails; first evidence purchase = trade-reason audit |
| §0 HYPOTHESIS (material coordination) | asserted | **DOWNGRADE** | 0.34% (B4) / 0.1–1.0% (B3) / 0.28–0.47% (B1); B3 P1b gate lever 0.84× | Value thesis per §4.1: ops = safety; gate = latency; enterprise = decision quality on obligations |
| §0/§6.8 stress triple | "reject unconditional pooling" | **AMEND (framing)** | Values of forced actions; adaptive value = max(0, ·) | Report adaptive and forced values side by side |
| §3.3 FL per-item trap | FACT | **UPHOLD + AMEND** | L9 verified; TX has no per-item max (R4:393) | G01 carries the wedge jurisdiction (TX) plus FL |
| §6.1 types / `check()` | DESIGN | **AMEND (ownership)** | Overlaps B2 site register and B7 effect machine | Reservation in B2, check in B7, solver and cards in B4 |
| §6.2 objective | DESIGN | **UPHOLD + AMEND** | Consistent with B3 S and B6 invariance | Define G03 statistic as CRN-paired ΔS ÷ annuity |
| §6.4 cooler/retort DES | DESIGN | **AMEND** | No gate latency; FL §497.607(1) 48 h window | Draw dwell from B7 `HumanActModel` and B3 personas; encode the window in L1 rule packs |
| §6.5 pricing | DESIGN | **UPHOLD + AMEND (ethics)** | Adjacency-to-family-grave is a grief signal | Ban relationship-to-interred-person as a price attribute |
| §6.6 perpetual care | DESIGN | **UPHOLD** | L11 verified (§497.268) | — |
| §6.9 solver posture | DESIGN | **UPHOLD** | L23–L24; B1 Oracle posture | fnx consumed with asupersync feature off |
| §6.10 gates G01–G05 | TARGET | **AMEND** | Comparator too weak; coupling ungated | G03 vs A′ with a gate-latency family; add G06 envelope-flip gate |
| §0 reserved list | DESIGN | **AMEND** | Omits 8 of B7's 12 HumanActs | Import B7's list by reference |
| §7 falsifier (b) | re-check | **UPHOLD** | E373–E376 | — |

---

## 6. Decisive premises the adjudicator must check (each one cheap check)

1. **Planted slack.** Run Appendix A (stdlib, ≈10 s). Structural overflow ≤ 50 a year against B4's 300 trade cases means the fixture's scheduling value belongs to an internal-first rule.
2. **A′ reaches the optimum.** By hand: internal to the larger trade − internal delta (45 vs 30) gives B4's $80 optimum; FIFO + lock averages $87.50.
3. **Florida care-fund unit.** Is each cemetery separately licensed as a "cemetery company" under ch. 497 Part II? If so, §497.268's "its care and maintenance trust fund" makes B6's per-cemetery entity the lawful default and B1's master-trust count only arithmetic.
4. **Texas deposit rule.** Confirm TX Fin. Code ch. 154 has no per-item merchandise maximum (R4:393). If so, B4's $190 trap is Florida-only and G01 must add Texas known answers.
5. **H-000 falsifier (1) reading.** Decide broad vs narrow "requires acts in the reserved set". Under the narrow reading, B4's own fixture puts about two-thirds of annual oracle value behind reserved-content acts (§4.1).
6. **Gate-latency lever.** Re-run `b3_p1b_auth_latency.py`. Expect −$34,585 a year at ×0.5 latency against −$41,047 closed-loop control value, ratio 0.84. If it holds, B4's DES must consume gate latency.
7. **Envelope coupling.** Search B4 for any fixture where an enterprise cash or obligation envelope changes a cluster action. I found none. If none exists, C's distinctive mechanism is unfalsifiable as specified.
8. **Trade fee anchor.** E281 and E283 give trade at about $350 a case, against B4's $420. Confirm whether the $70 is transport. If not, every scheduling and pooling dollar in §6.8 scales by 0.745.

---

## 7. Bead updates

On 2026-11-28 I appended a `cross_exam: X3 …` line to each target bead, run from `planning/brenner`, keeping each existing description verbatim:

| Bead | Appended line |
|---|---|
| `bb-pp4` | `cross_exam: X3 AMEND/RESURRECT-partial — kill holds only for no-shared-state plans; fund A′ (heuristics + shared reservation register + consolidated cost + checker) as M1 architecture` |
| `bb-j56` | `cross_exam: X3 UPHOLD — two-tariff identification and cooler nonstationarity reproduced; keep as bounded exact oracle` |
| `bb-ks7` | `cross_exam: X3 DOWNGRADE — CDT does not separate C from A′; fixture trade value is planted slack (structural overflow 0.5–46/yr vs 300); envelope coupling untested (add B4-G06)` |
| `bb-n35` | `cross_exam: X3 UPHOLD+AMEND — EVSI sound; re-ground option in FS-1 outage tails; first evidence purchase is a trade-reason audit` |

---

## Appendix A · X3-P1 structural-overflow probe (run inline; stdlib)

```python
import math, random, statistics
A = 0.114  # cos amplitude fitted so Q1/Q3 arrivals = 1.172 (E210)
def poisson(rng, lam):
    L = math.exp(-lam); k = 0; p = rng.random()
    while p > L: k += 1; p *= rng.random()
    return k
def run(seed, W, opdays, bari=0.10, annual=1600, per_retort=4, retorts=2):
    rng = random.Random(seed)
    down = [set() for _ in range(retorts)]   # E283: hearth/1,750 cases (3 d), reline/3,000 (10 d); ~800 cases/retort/yr
    for r in range(retorts):
        for p, length in ((0.46, 3), (0.27, 10)):
            if rng.random() < p:
                s = rng.randrange(0, 365)
                down[r].update([d for d in range(s, 395) if d % 7 in opdays][:length])
    q = []; trade = 0
    for d in range(365 + W):
        if d < 365:
            for _ in range(poisson(rng, annual/365*(1 + A*math.cos(2*math.pi*(d-15)/365)))):
                q.append((d + W, 1.5 if rng.random() < bari else 1.0))   # (deadline, slot use)
        q.sort()                                                          # earliest deadline first
        if d % 7 in opdays:
            slots = sum(per_retort for r in range(retorts) if d not in down[r]); keep = []
            for job in q:
                if slots >= job[1]: slots -= job[1]
                else: keep.append(job)
            q = keep
        trade += sum(1 for j in q if j[0] <= d); q = [j for j in q if j[0] > d]  # missed window -> trade
    return trade
for opdays, label in (({0,1,2,3,4}, "Mon-Fri"), ({0,1,2,3,4,5}, "Mon-Sat")):
    for W in (2, 3, 5):
        tr = [run(s, W, opdays) for s in range(300)]
        print(label, W, round(statistics.fmean(tr), 1), sorted(tr)[269], max(tr))
```

Output (2026-11-28): Mon–Fri W=2/3/5 → mean 46.1 / 19.4 / 7.0, p90 69 / 40 / 20. Mon–Sat → 5.1 / 2.6 / 0.5.

The same model without bariatric load or downtime gives Mon–Fri 14.9 / 1.9 / 0.0. These inputs are ASSUMED: bariatric share, slot use, outage probabilities, unlimited trade and cooler, and capacity fixed at one shift.
