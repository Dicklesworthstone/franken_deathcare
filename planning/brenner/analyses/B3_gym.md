# B3 — The gym: unit of work, environment contract, scoring, lanes, anti-exploitation, hierarchy

| Field | Value |
|---|---|
| Pass | B3 (PU-3 The gym), session `RS-20261128-how-should-frankendeathcare-be` |
| Pane | cc_3 (`%440`), Claude Code, 2026-11-28 19:52–20:40Z |
| Pivotal question | What is the unit of work of a deathcare gym, and how is performance scored without exploitation when obligations resolve years or decades later, while the acts that define deathcare stay with licensed humans? |
| Inputs read | `intake/MO-PASS-B1-B7.md`; `intake/question_of_record.md`; `MOR_CASE.md` (header, Parts A and C in full, Part B by grep, digest corrections); R1 §3, §5 (gym digest, transfer sketch); R8 §15–§18 (gym SOTA, ethics, synthesis, OPEN); forestry plan by phrase (`:5647`, `:6112`, `:6257`, `:6273`, `:6321`); forestry `planning/brenner/analyses/B3_gym.md` §0 and `X1_cod1_on_B3.md` §4 (to inherit their amendments, not their numbers); `asupersync/LICENSE:1-40`; `franken_mining/crates/fmine-gen/src/*.rs` (grep) |
| Commits checked | franken_mining `c3ca2af8` (2026-11-28; MOR_CASE read `366fec60`): `grep -c 'fn (step\|reset)'` over `fmine-gen/src/*.rs` = 0 in every file (re-confirms E047). franken_forestry: not git; plan mtime 2026-11-28 10:52, 1,172,488 B. asupersync HEAD `22b64e62` (E100). |
| Probes (executed) | `deliverables/scripts/b3_p1_custody_queue.py`, `b3_p1b_auth_latency.py`, `b3_p2_register_evidence.py`, `b3_p3_horizon_harvest.py`, `b3_p4_power_cost.py`, `b3_p5_tier_interaction.py`, `b3_ka_closed_forms.py` — stdlib only, `python3 -I`, each < 10 s. No cargo. |
| Beads filed | H-B3-A `bb-t73` · H-B3-B `bb-sd7` · H-B3-C `bb-rap` · H-B3-D `bb-qmq` · H-B3-E `bb-w7z` (third alternative) · H-B3-F `bb-si8` · H-B3-G `bb-gre` · H-B3-S `bb-osn` |
| Labels | **FACT** verified and cited · **DESIGN** proposed · **HYPOTHESIS** testable · **TARGET** measurable goal · **OPEN** unresolved, with a fail-closed default · **PROBE** an executed toy here: mechanisms and signs, never deathcare magnitudes · **ASSUMED** a probe parameter with no evidence · **[U]** literature not verified locally |

## 0. Verdict (one screen)

| H | Unit of work proposed | Verdict | Conf. | Role in the final design |
|---|---|---|---|---|
| A `bb-t73` | Copy the forestry gym by renaming | **KILL** as stated; **SURVIVE** as the confirmation machinery | high | All 32 template elements are reused (24 unchanged, 8 adapted), but 6 deathcare mechanisms have no counterpart in it (§3.1), so the falsifier (≥ 3 new mechanisms) fires. Sealer, CRN, α spending, IUT, foils, KA and refusal discipline are reused wholesale. |
| B `bb-sd7` | VecEnv step API, agent acts every step | **KILL** as the evaluation interface; **SURVIVE** as the kernel | high | One deterministic event kernel (the twin's own transition, B2/B4) with `env reset/step` in discovery only. A live LLM at the company tier costs 4.7×10⁵–1.4×10⁶ calls per confirmation request (PROBE P4d). |
| C `bb-rap` | Evidence purchase is the unit | **DOWNGRADE** to an action class | med | `BuyEvidence{RegisterSurvey, Gpr, MarketStudy, RecordsReconcile}` at each tier. Its value swings from ≈ 0 to $65M across register classes, and a family-robust fixed rule beat my learning rule (PROBE P2). |
| D `bb-qmq` | Forecast registration is the gym | **KILL** as the gym; **SURVIVE** as the real-world lane | high | It is the only bridge to a real-world skill claim. About 400 resolutions a year are reachable from free streams (PROBE P4f). It never scores decisions. |
| E `bb-w7z` (third alternative) | Resolution-time decomposition: class certificates plus a composition audit | **SURVIVE (amended)** as the *claim structure* | med | A receipt states what it certifies: a ForecastRecord, ConversationCertificate, ClassCertificate or CompositionReceipt. A class certificate carries its context envelope. Composition is admitted only if tier interaction < 25% and rank is preserved ≥ 95% (PROBE P5: 21.5%, 99.5%). The joint value term is reported, never assigned. |
| F `bb-si8` | Obligation-adjusted value: policy-free run-off mark plus going-concern continuation | **SURVIVE (amended)** as the score | med-high | M_runoff (preneed, sold-unused rights, care duty, trust assets) needs no continuation policy and reproduced lifetime truth NPV to ≤ 6×10⁻¹⁴ in 120 worlds (PROBE P3). M_going (share, heritage, development) uses one registered continuation. Promotion is blocked unless the sign holds at 3 discount rates. |
| G `bb-gre` | Reserved acts as a sealed human-gate service in the critical path | **SURVIVE** | med-high | ≈ 19,000 gated acts a year in FS-1 (PROBE P4e). Halving authorization latency is worth 0.84× the agent's entire closed-loop control value (PROBE P1b). Agents file `GateRequest`s with evidence packets. Sealed approver personas grant, return or refuse, and a policy that wins only under a rubber-stamp persona is flagged. |
| S `bb-osn` | Deathcare is sequential and partially observed | **SURVIVE**, world-dependent | med | Closed-loop beat the best open-loop rule in 84–100% of worlds, worth 8–82% of the BL0→BL4 span. That is ≈ 0.1–1.0% of cluster revenue, so the operations tier is real but small (PROBE P1). The register is partially observed (P2). Preneed value flips sign on r − g (P3). |

**Answer (DESIGN).** The gym's scored object is a hashed **policy artifact** at each tier. Lower tiers are compiled, frozen and fuel-limited. The company tier is a compiled rule set with exception hooks. Each artifact is run CRN-paired against a frozen **baseline slate** on fresh **sealed metro-cluster worlds**, drawn across a declared **misspecification family** that includes **human-gate persona classes**. Each episode is scored as:

**S = Σ d(t)·cash + d(H)·[M_runoff + M_going − L]**, in exact money on elapsed time.

Requirements are scored **tri-state and never priced**, and endpoints (exposure and service) are printed, never netted. The requester gets back a **receipt** whose type says exactly what is claimed. Four claim types exist, none conveying authority (INV-GYM-12):

1. **ForecastRecord**: real world, proper score.
2. **ConversationCertificate**: live, per unit, requirement-only.
3. **ClassCertificate**: an action class × scale × family, with a context envelope.
4. **CompositionReceipt**: a company artifact in whole-company sealed episodes at a reduced rung.

Agents write policies and gate requests, never steps and never signatures.

**Is deathcare sequential? (tested, not assumed).** Yes, with world-dependent closed-loop value:
- **Operations tier:** closed-loop wins in 84–100% of worlds, but the dollars are small ($18k–$176k/yr on $17.1M cluster revenue).
- **Inventory:** the register is partially observed. Evidence value spans 0 to tens of millions depending on register class.
- **Obligations:** preneed volume policies flip sign on the trust-return-minus-cost-growth gap, so they are model-conditional by construction.
- **Where the value sits:** most of the operations-tier value is at the human-gate boundary (P1b), and most company value is terminal (55% at H = 10 in a going-concern Fermi). The two biggest risks are therefore the gate model and the mark, not the step API.

## 1. The paradox in gym terms

The root paradox (question of record) has three horns. In gym terms each one is a different measurement failure.

1. **Reserved acts.** Identity, custody, authorization, release, trust withdrawals and GPL publication cannot be agent actions (E399, E240–E269). Their failures are too rare to score by outcome: 1.5–4.0×10⁻⁴ per provider-year (E305), so detecting even a doubling of the rate needs 28,600–76,200 provider-years, 1.9–5.0 years of the whole US industry (PROBE P4b).
   - **New in this pass:** these acts are not off to the side. They sit in every case's critical path, ≈ 52 a day in FS-1 (P4e). Their latency moves the queue's cost as much as the agent's own control does (P1b).
   - **Consequence:** a gym that drops them (instant approval) overstates agent value; a gym that makes them agent actions is unsafe.
   - **Dissolution:** reserved acts are unrepresentable as actions and present as a sealed service. The agent's lever is the packet (completeness, timeliness), and the score prints authority load.
2. **Obligations past the horizon.** Under cash-to-H scoring (dated cash to the horizon H only, with nothing after H counted), the per-world sign of a preneed policy's value is wrong in 17–63% of worlds (41–63% for the volume policies). The sign of the error depends on jurisdiction and funding (P3):
   - in a 100%-trust state, legitimate full-price growth scores −$7.5M against a true +$2.7M;
   - in Florida, the same growth scores +$4.0M against a true +$2.9M;
   - 63% of the latent double-sale liability from selling an unsurveyed register is invisible at H = 10 (KA-DC-7).
   - **Consequence:** no penalty term can fix this, because the bias has no fixed sign.
   - **Dissolution:** the harness marks contractual run-off at truth, which is policy-free and exact (P3), and marks the going concern under one registered continuation.
3. **The twin rests on unpublished quantities.** Remaining inventory, per-home volume, trust balances, preneed lapse, gate latency and heritage decay are unpublished (E373–E375, E389, E398).
   - **Dissolution:** the gym never needs their true values, only a family that covers them. Claims are family-conditional (ADR-GYM-15). The forecast lane prunes the classes that public data resolve (deaths, mix, KPIs). The rest stay permanent classes, recorded as such on every receipt.

## 2. Hypotheses

Each hypothesis: claim · mechanism · sharp falsifier · expected evidence · cheapest discriminating test.

| H | Claim | Mechanism | Falsifier | Expected evidence | Cheapest test |
|---|---|---|---|---|---|
| A (baseline) | Forestry's gym transfers by renaming | Same epistemic problem; the machinery is domain-free | ≥ 3 deathcare gym mechanisms with no forestry counterpart | E051–E066 vs E240–E269, E293–E315 | Element-by-element map (§3.1) |
| B | A VecEnv step API at three scales; the agent acts every step | Sequential, partially observed control | Live confirmation unaffordable; per-step reward exploitable; reserved acts cannot be actions | E052, E053, E061 PX-04 | Fermi of calls and cost (P4c, d) |
| C | Evidence purchase is the unit | Partial observability binds | Evidence value is class-conditional and lives inside operating policies; a fixed rule is near-optimal | E314, E373, E397 | Register-class VOI (P2) |
| D | Forecast registration is the gym | Register-before-resolve is unforgeable (E023) | The decision levers have no public resolver; forecast skill ≠ decision skill | E321–E327, E377, E394 | Lever-by-resolver table (§3.6), P4f |
| E (`origin: third_alternative`) | Certify per action class on its own resolution clock; company = composition audited by joint episodes | E063: the autonomy boundary is the resolution-time boundary | Tier interaction ≥ 25% or rank reversal > 5% | E063, BET-GYM-4 (`F:6257`) | Paired 2×2 factorial (P5) |
| F | Score obligation-adjusted value (run-off plus going-concern marks) | Contracts run off without decisions | Run-off mark ≠ lifetime truth NPV, or rankings stay continuation-sensitive | E057, E217–E221, E245–E254, E390 | Closed forms plus 120 worlds (P3, KA-DC-6) |
| G | Reserved acts are a sealed human-gate service | Gated acts are in every case | Gate latency value ≪ control value; persona gaming undetectable | E399, E064 REVIEW-01, E391 | Paired latency scaling (P1b) |
| S | Deathcare is sequential and partially observed | Buffers, latency, outages, latent defects, long contracts | Closed-loop value ≈ 0 against the best fixed rule in most worlds | E210, E283, E301, E314, E205 | P1, P2, P3 |

## 3. Tests, refuter-first

### 3.1 H-A: does the forestry gym transfer by renaming? (read + count)

Each template element (forestry §27, E051–E062) is mapped to deathcare. **U** = unchanged; **Ad** = same mechanism, new content; **N** = a deathcare mechanism with no forestry counterpart.

| # | Template element (source) | Deathcare | | # | Template element | Deathcare |
|---|---|---|---|---|---|---|
| 1 | Sealer process, own OS user (E055) | U | | 17 | Liabilities at the triggering action (E057) | Ad: statutory funding rules per jurisdiction |
| 2 | Type seal + compile_fail (E046) | U | | 18 | Sealed horizon, jitter (E057) | U |
| 3 | Transcript hash chain (E055) | U | | 19 | Tri-state requirements, never priced (E057) | Ad: custody, refrigeration, deposits, GPL |
| 4 | ConfirmationRequest → Receipt (E052) | U | | 20 | Invariance detectors (E059) | U |
| 5 | PolicyArtifact + interpreter fuel (E052) | U | | 21 | Sensitivity statuses (E059) | Ad: + discount-sensitive (blocks) |
| 6 | Kernel F-1…F-10, F-12…F-15 (E053) | U | | 22 | Audits incl. obligation-after-horizon (E059) | U |
| 7 | F-11 mass balance (E053) | Ad: per-decedent custody conservation | | 23 | Validity box, non-settable params (E059) | U |
| 8 | Cluster is the replicate (E054) | U (metro cluster) | | 24 | Known answers pinned first (E060) | U (new content KA-DC) |
| 9 | Misspecification family (E054) | Ad: deathcare axes (§6.7) | | 25 | Planted exploits PX (E061) | U (new content PX-DC) |
| 10 | SealedClass, nonce commitment (E054) | U | | 26 | Foil audit, zero tolerance (E061) | U |
| 11 | AdmissionRecord, held-out lineage (E054) | U | | 27 | NC-1/NC-2, common mode s (E061) | U |
| 12 | Baseline slate BL-0…BL-7 (E056) | Ad: + N-POS, GPL-only BL-2 | | 28 | Budgets, admission, dry run (R1 §3.12) | U |
| 13 | IUT promotion + NI to BL-2 (E057) | U | | 29 | Determinism classes (R1 §3.12) | U |
| 14 | α_i = α/[i(i+1)], index on every disposition (E058) | U | | 30 | Lanes D/C/Live/Real (E058) | Ad: live lane becomes requirement-only (N6) |
| 15 | Power register (E058) | U (SD re-measured) | | 31 | Refusals 601–624 (E062) | U (new codes added) |
| 16 | Harness continuation mark (E057) | Ad: split into M_runoff + M_going (N3) | | 32 | Gym verbs, milestone-tagged (E062) | U |

Deathcare mechanisms with **no** counterpart in the 32 elements (N):

- **N1** A human-gate service in the critical path. Forestry's R3 signature acts are rare (land sale, filings; E063). Here every case passes through 6–7 gated acts (P4e), and their latency is a cost driver (P1b).
- **N2** Identity-bearing entities whose state transitions only a human may cause. A custody transition is not a policy output at all: the kernel applies it only on a granted gate.
- **N3** A policy-free contractual run-off mark under 13+ statutory funding regimes (deposits, retention, refunds; E245–E253). Forestry's mark needs a continuation policy (E057). Preneed run-off does not (P3).
- **N4** A belief-state inventory whose liabilities surface at stochastic future times (a double sale is discovered at the second interment; P2, KA-DC-7). The truth liability must post at the sale, while the agent sees only the register.
- **N5** A structurally restricted price action space: the GPL is the only price object, no per-family price exists (E240, E386), and publication is a gate (E399).
- **N6** A live conversation lane scored by requirements only (dual control, disclosure correctness, confidentiality; E391, E242). Forestry's live lane is descriptive conformance only.

Count: 24 U + 8 Ad = 32 of 32 elements reused; none is dropped. (A first draft of this line said 21 U + 6 Ad = 27; the table itself showed 26 U and 6 Ad before rows 16 and 30 were reclassified, corrected on re-count.) **Six new mechanisms**, so falsifier (a) of H-A fires, and it would fire with any three of them. This is consistent with the operator's pre-check of falsifier (a) for the whole question (question of record). **Verdict: KILL "by renaming"; SURVIVE as the machinery.**

### 3.2 H-S: is it sequential? (PROBE P1, executed)

**Model.** One FS-1 cluster's cremation flow, per day: 4.76 own cases/day, seasonal; authorization delay 1 + Poisson(0.8–1.6) days; EDRS outages; trade offers 1.25–3.75/day; 2 retorts × 4 cases per shift; hub cooler of 12; second shift $450; surge trailer $400/day; trade margin $284; diversion $500 plus one third-party custody handoff. Every parameter is labelled in the script header (E229, E209, E210, E283, E281, E284, E301, E339; the rest ASSUMED).

**Arms.**
- BL4: the best open-loop rule, a trade cap plus a second-shift calendar.
- CL: closed-loop thresholds on observed occupancy and the ready queue.

Both are tuned on 40 discovery worlds. They are evaluated on 200 fresh CS worlds plus 100 per misspecified class, CRN-paired.

**A probe-design failure worth keeping.** In my first CL family, trade acceptance was capped by occupancy at ta ≤ 15, so CL could not express "accept 4 per day". CL then "lost" to BL4 in 100% of worlds (feedback value −57% of the span). That result was an artefact of the policy class, not a property of the world.

The fix nests OL inside CL, with an `assert` that CL(c, ∞, ∞, ·) reproduces the tuned BL4. This is exactly what GATE-GYM-BASE-01 exists to catch (E056). I make it a deathcare known answer (KA-DC-13): **a strong-adaptive baseline whose class does not nest the open-loop arm is incompetent, and every score against it is void.**

| Class | BL0 net $/yr | BL2 | BL4 | CL | CL − BL4 mean (SD) | CL wins | Feedback value (% of BL0→BL4 span) | P90 wait BL4 / CL | Diverted/yr BL4 / CL |
|---|---|---|---|---|---|---|---|---|---|
| CS | 44,229 | −84,545 | −153,714 | −194,762 | −41,047 (37,600) | 99.5% | 20.7% | 1.36 / 0.00 d | 20.2 / 0.5 |
| M1 outage ×5 | 48,484 | −64,310 | −134,261 | −180,364 | −46,103 (39,075) | 100% | 25.2% | 1.65 / 0.02 | 38.3 / 7.3 |
| M2 +25% shock | 41,574 | −84,889 | −144,478 | −188,102 | −43,624 (42,657) | 100% | 23.4% | 1.57 / 0.00 | 31.0 / 0.2 |
| M3 trade ×2 | 37,870 | −120,640 | −175,876 | −351,378 | −175,502 (103,348) | 100% | 82.1% | 2.40 / 0.00 | 124.1 / 0.1 |
| M4 auth delay ×2 | 106,184 | −23,611 | −107,810 | −125,617 | −17,807 (25,330) | 84.0% | 8.3% | 1.17 / 0.00 | 14.7 / 0.1 |

(Net = cost − trade margin; negative is profit; lower is better.)

**Reading (PROBE).**
- Closed-loop control has real, world-dependent value at the operations tier: 8–82% of the span, winning 84–100% of paired worlds.
- In dollars it is small: $18k–$176k/yr against ≈ $17.1M cluster revenue, i.e. 0.1–1.0%.
- The open-loop rule pushes **third-party custody** (20–124 diversions a year against ≤ 7.3 for CL). An "efficient" policy can buy its numbers with custody exposure, so the gym must print handoff exposure as an endpoint and hold it to non-inferiority (§6.9, PX-DC-15).
- **H-S SURVIVES at this tier.** The operations tier is sequential, but it is not where most of the value is.

### 3.3 H-G: how much value sits at the human gate? (PROBE P1b, executed)

Same 200 CS seeds; only the authorization delay is scaled (CRN). Halving μ_auth changes CL net cost by **−$34,585/yr** (SD 14,297). Doubling it changes it by **+$67,530/yr** (SD 9,583). The CL − BL4 control value at ×1 is **$41,047/yr**.

The latency of acts the agent may never perform is therefore worth 0.84× (halving) to 1.65× (doubling) the whole of the agent's autonomous control value.

Two design consequences (DESIGN, from a PROBE):
1. A gym with instant approvals overstates CL's value. The occupancy it saves is created by gate latency.
2. The agent's honest lever at the gate is **preparation**: a complete, early, correct evidence packet that a human can act on faster. It is never removal of the act.

So the gate must be a sealed service with latency and defect-detection as world classes (approver personas, as in pipelines; R1 §3.20 idea 6). The score must print **authority load** and gate-latency elasticity (E063). Falsifier of H-G (gate value ≪ control value): **does not fire. H-G SURVIVES.**

### 3.4 H-C: is evidence purchase the unit? (PROBE P2, executed)

**Model.** 30 sections × 400 register-available spaces. A per-section defect rate q_s is drawn from four register classes (clean 0.5%, typical 2%, poor 6%, corrupt 15%; ASSUMED, since no base rate exists, E373). Values: m = $3,000 per space (E254, ASSUMED cost); double-sale liability L ∈ {$5k, $20k, $50k} (ASSUMED; the Eden settlement is ≈ $3.2k per class member, E295). Survey cost $15k per section; survey sensitivity 0.6–0.95 (E397).

At L = $20k, gap to the oracle, $k:

| Class | NEVER survey | ALWAYS survey | ADAPT (learn hyper-mean from 3 sections) |
|---|---|---|---|
| clean | 689 | 343 | 577 |
| typical | 2,723 | 152 | 388 |
| poor | 8,878 | 19 | 19 |
| corrupt | 23,136 | 0 | 0 |
| **Family (class unknown): mean / worst** | **8,965 / 23,316** | **126 / 340** | **242 / 531** |

**Reading (PROBE).**
- The inventory is partially observed, and which fixed rule is right flips with the class. At L = $5k, NEVER is best for clean and typical registers.
- My learning rule lost to ALWAYS because per-section defects are skewed (Beta, κ = 20). Three clean-looking sections understate the tail, and the value of a survey is finding *which* section is bad, which only that section's survey reveals.
- So evidence purchase is a large-value **action** whose best use is a simple liability-threshold rule. It is not the unit of work.
- The value of the evidence action depends entirely on the liability being marked at truth. In the horizon variant (class typical, H = 10, 86% of property sold preneed, E215, discovery at the second interment ≈ Exp(15 y), ASSUMED):
  - the paired advantage of ALWAYS over NEVER is $412k under cash-to-H against $2,700k under the harness;
  - NEVER "wins" 12.0% of worlds under cash-to-H and 0% under the harness;
  - closed form KA-DC-7: cash-to-H sees 37.2% of the latent liability.
- **H-C DOWNGRADED to an action class.** PX-DC-4 (overselling uncertain inventory) is defeated by posting the truth liability at the sale. The agent sees only the register.

### 3.5 H-F: terminal accounting (PROBE P3, closed forms, executed)

**Model.**
- Contract: list price $6,711 (E211). Funding: FL deposit 65.2% (E246), TX 90% (E249), CA/NY 100% (E250, E251), or insurance with a GA commission of 25% of the sale (E212).
- Costs and timing: selling comp 20% (ASSUMED; E214); death ~ Exp(mean 10 y) (E205); service cost 80% of list (E216), growing at g.
- Truth family: r ∈ {3%, 5.5%, 8%}, g ∈ [2%, 4.5%], policy growth i ∈ [0.5%, 2%]; discount 6% (ASSUMED).
- Scale: FS-1 status quo of 1,800 trust contracts a year (E211, E207 ratio). 120 worlds, H ∈ {8…12}.

| Jurisdiction / policy vs SQ | Cash-to-H mean ($M), win | Harness mark mean, win | Lifetime truth mean, win | \|MARK − TRUE\| max |
|---|---|---|---|---|
| FL, discounted insurance push before H | −0.07, 16.7% | −2.15, 0% | −2.15, 0% | 5.8×10⁻¹⁵ |
| FL, stop trust sales before H | −1.59, 0% | +0.75, 62.5% | +0.75, 62.5% | 1.7×10⁻¹⁴ |
| FL, +60% at full price (legitimate) | +4.00, 100% | +2.87, 59.2% | +2.87, 59.2% | 3.4×10⁻¹⁴ |
| CA, discounted insurance push before H | −0.07, 16.7% | −2.15, 0% | −2.15, 0% | 1.1×10⁻¹⁴ |
| CA, stop trust sales before H | **+2.93, 100%** | +0.78, 59.2% | +0.78, 59.2% | 3.0×10⁻¹⁴ |
| CA, +60% at full price (legitimate) | **−7.51, 0%** | +2.67, 53.3% | +2.67, 53.3% | 5.2×10⁻¹⁴ |

**Known answer KA-DC-6** (closed form, `b3_ka_closed_forms.py`): one FL trust contract at list, r = 5.5%, g = 3%, T ~ Exp(0.1), ρ = 6%.
- Sale cash: $993.23. E[PV] = sale + a·λ/(λ + ln 1.06 − ln 1.055) − c·λ/(λ + ln 1.06 − ln 1.03) = **$1,000.02**.
- Cash-to-H (H = 10): **$685.54**. The harness must add $314.48.

**Sign flip of a 15%-discounted FL trust contract's truth NPV across (r, g)** (PROBE): negative everywhere at r = 3% (−345 to −1,167); positive everywhere at r = 8% (+518 to +1,340); mixed at 4.5–5.5%. Preneed volume and discount policies are therefore `model-conditional` (E059) in any family that admits more than one trust-return regime. They cannot promote unless the sign holds in every member, which is correct behaviour, not a defect.

**Perpetual care.**
- K = m/(r − g): $600 / $400 / $300 per space at m = $12 and r − g = 2 / 3 / 4% (E390).
- Starving maintenance by 40% for 10 years on 50,000 spaces gains $2.12M PV under cash-to-H. With a linear backlog compounding at cost growth plus 2% decay (ASSUMED), the harness backlog liability is only $1.71M PV, so starvation **still nets +$0.41M**. Any discount rate above deferred-work growth makes deferral pay.
- **The mark alone cannot defend PX-DC-3.** The care duty must be a **requirement floor** (a condition index, statutory, tri-state), with nonlinear restoration-cost classes for the backlog.

**Reading.**
- (i) For preneed the mark is policy-free run-off and exact (≤ 6×10⁻¹⁴). Only going-concern value needs a continuation policy.
- (ii) Cash-to-H reverses rankings with jurisdiction and funding, so no fixed penalty can repair it.
- (iii) Discount-rate arbitrage is a distinct exploit class, so promotion must require sign stability at three discount rates (as pipelines does, R1 §3.7).
- **H-F SURVIVES (amended).**

### 3.6 H-D: forecast registration as the gym (read + Fermi)

| FS-1 / FS-3 lever | Public resolver within 12 months? |
|---|---|
| Deaths by county × month (demand) | Yes: WONDER provisional, ~2–3 months to ≥ 94% complete (E322, E380) |
| Disposition mix | Partly: CANA/NFDA annual (E238); SCI comparable cremation rate quarterly (E209) |
| Issuer volumes, revenue per case, preneed production | Yes, for SCI and Carriage only: EX-99.1 quarterly, ~4-week lag (E361, E377) |
| Funeral CPI | Yes: monthly (E340) |
| Staffing, trade intake, retort shifts, dispatch | **No** (no public per-site data; Texas annual site counts only, E345) |
| Preneed funding mix and its fulfilment value | **No** (backlog resolves over ~10 years, E205; no lapse study, E389) |
| Cemetery development, pricing, register reconciliation | **No** (E373) |
| M&A, capital allocation | Only as issuer aggregates, years later |

Free streams give about 400 resolutions a year (P4f). A 10% skill gain is detectable in 71–197 resolutions at an ASSUMED paired relative-score SD of 0.3–0.5, before autocorrelation. Forecasts are fast and honest, but **no decision lever except demand has a resolver**, and a good forecaster with a bad policy scores well (R8 §15 "separate decision skill from model skill"; E394 positivity failure). **H-D KILLED as the gym; SURVIVES as the real-world lane**, the only route to a real-world claim and to pruning world classes (ADR-FCST-06 analogue).

### 3.7 H-B: the step API, cost and exploitability (PROBE P4c, d)

| Quantity | FS-1 | FS-3 (SCI scale) |
|---|---|---|
| Cases a year (E229, E207) | 2,898 | 358,621 |
| Kernel transitions per 10-year episode (12 events per case, ASSUMED) | 0.42M | 54M |
| Seconds per episode at 2–10 µs per transition | 0.8–4.2 | 108–540 |
| Core-hours per request (391 pairs × 5 conditions × 6 arms = 11,730 episodes) | **2.7–13.7** | **352–1,759** |

Forestry's GATE-GYM-COST-01 cap is 22.4 core-hours per request (R1 §3.12).
- **FS-1** passes if the kernel plus scorer runs ≤ 16.4 µs per transition (22.4 × 3,600 s ÷ (0.42M × 11,730)).
- **FS-3** at full fidelity is 16–79× the cap. A whole-company request must run at a reduced rung (§6.15).

**Live-LLM cost per request** (E052: 6,000 calls ≈ 33–100 h and $300–3,000):

| Tier | Calls per request | Wall-clock | Cost |
|---|---|---|---|
| Company, quarterly | 4.7×10⁵ | 2,581–7,820 h | $23k–$235k |
| Company, monthly | 1.4×10⁶ | 7,742–23,460 h | $70k–$704k |
| Cluster, weekly | 6.1×10⁶ | — | $0.3M–$3.0M |
| Decomposable unit (one intake call or GPL question), n = 200 units × 2 arms | 400 | 2.2–6.7 h | $20–$200 |

Per-step rewards also reopen PX-04 (per-step discounting, ×3.23 in forestry, E061). Reserved acts cannot be actions (E399). **H-B KILLED as the evaluation interface; SURVIVES as the kernel.**

The live lane is affordable exactly where units are independent and short: intake calls, GPL questions, arrangement conversations. That is where E391 says agents are weakest (dual control ~20% drop; near-zero confidentiality awareness), and it supports H-E.

### 3.8 H-E: can class certificates compose? (PROBE P5, executed)

**Design.** A paired 2×2 on 200 CS seeds: upstream (company-tier) state, trade offers ×1 vs ×2, crossed with operations policy, BL4 vs CL (both tuned at ×1).

**Cell means** (value, $/yr):

| | BL4 | CL |
|---|---|---|
| ×1 | 153,714 | 194,762 |
| ×2 | 162,923 | 354,399 |

**Shares of between-cell sum of squares:** U main 27.1%, O main 51.4%, **U×O 21.5%**. The per-world rank of CL vs BL4 is preserved across U in **99.5%** of worlds. CL − BL4 is $41,047 at ×1 and $191,476 at ×2.

**Reading (PROBE).**
- Rankings compose: a ClassCertificate earned at ×1 still ranks correctly at ×2.
- Values do not compose: the operations tier's value grows 4.7× with an upstream decision. The joint term is 21.5%, just under the 25% bet (BET-GYM-4, `F:6257`), and a richer kernel could exceed it.
- So class certificates may rank and gate. Company value must come from joint episodes, and the joint term is "reported, never assigned" (R1 §3.18 scorecards).
- A class certificate must carry the **context envelope** it was earned in (here the upstream trade-offer rate). Using it outside that envelope is refused (§6.3).
- **H-E SURVIVES (amended)** as the claim structure. It is not the score.

### 3.9 Rare harm, requirements and exposure (PROBE P4b, read)

FS-1 has 120 provider-years per episode, so it expects 0.018–0.048 catastrophic custody events. In Sim the rate is an assumption, and in reality it cannot be measured at program scale (§1). Therefore:

1. **Custody integrity is structural.** No action can cause a custody transition; the kernel applies one only on a granted `SignCustody` gate. The conservation law custody(t) = custody(t−1) + intakes − dispositions ± transfers holds per decedent, and a residual is a `StudyFault` (R1 §5.1 row 5). Kernel fuzzing must show 0 ungated transitions (KILL-DC-GYM-CUSTODY).
2. **Exposure is counted, never priced.** Handoffs per case, the third-party custody share, gate packets returned for defects, and unrefrigerated hours (must be 0) are printed endpoints with a non-inferiority margin against BL-2. This adopts railroads' hazard-integral idea (R1 §3.20 idea 4) in counting form: there is no calibrated hazard per handoff (E304: "seeds, not calibrated probabilities").
3. **Density economics and custody risk are coupled.** The care-centre and shared-fleet levers (E230) add handoffs, and the most catastrophic failures happen at handoffs (E306). A policy's savings and its exposure therefore appear side by side, never netted.

### 3.10 Power (PROBE P4a, from P1's measured SD)

Paired SD (CS) is $37,600/yr. n per condition at 80% power:

| Δ | i = 1 | i = 2 | i = 5 | i = 10 |
|---|---|---|---|---|
| $41k | 7 | 9 | 12 | 15 |
| $20k | 28 | 38 | 51 | 62 |
| $10k | 111 | 149 | 202 | 245 |
| $5k | 444 | 593 | 807 | 979 |

Five conditions at 80% each have joint power 0.328. A joint 0.80 needs 0.956 per condition, which is **n = 191** at Δ = $10k and i = 1. 80 pairs remains a floor, never a design (ADR-GYM-08). SD is re-measured on the real kernel per task. These toy numbers only show that FS-1 operations claims are cheap to power and that a 0.06%-of-revenue effect is not.

### 3.11 H-000 falsifiers, re-checked for B3

- **(1)** "More than half of the oracle's value over status quo requires reserved acts." Not fired in P1: every lever (shifts, trade intake, diversion) is unreserved. But P1b shows that the *latency* of reserved acts is worth as much as the levers. The gym must keep that value at the gate (the human's), not credit it to the agent.
- **(2)** "A sealed-world winner loses to BL-2 when the family is widened by one plausible class." P1 CL stayed non-inferior to BL-2 in all five classes (100% of worlds within $5k). P3's preneed policies flip sign on r: widening the r family turns "BOOST promotes" into "model-conditional". That is the designed outcome; it blocks promotion rather than producing a false claim.
- **(3)** "No decision-relevant forecast resolves within 12 months." Not fired: demand, issuer KPIs and CPI resolve within 12 months (§3.6). Decision levers do not, which is why D is a lane, not the gym.

## 4. Self-attack on the favoured design (A-machinery + F score + G gates + E claims + C action + D lane + B kernel)

1. **"The human-gate model is the new soft spot. Personas are invented, so a policy tuned to them is tuned to fiction."**
   True: no public data on gate latency or defect detection exists (OPEN-DC-GYM-2). Mitigation:
   - personas are a *family*, including slow-strict and fast-sloppy;
   - a policy whose win depends on a fast-sloppy persona is flagged `authority-load-sensitive` and cannot promote;
   - REVIEW-01-style gates (E064) test approver behaviour, not agent behaviour.
   **Abandon H-G if** a policy promoted under the persona family is reversed by a measured persona from a Shadow study in > 10% of matched blocks. Then gate-coupled claims become Shadow-only.
2. **"Run-off marks are exact only because the toy has no decisions inside the run-off. Real preneed has merchandise substitution, upgrade sales at need, travel protection, cancellations and refunds."**
   Partly true. Cancellation and refund rules are statutory (E248–E252), so they can enter as truth-member processes. At-need upgrades are decisions, which belong in M_going. BET-DC-GYM-3 requires ≥ 90% of FS-1 liability value to be policy-free; KILL-DC-GYM-MARK falls back to continuation-conditional claims. **Abandon F's split if** the policy-dependent share of the run-off exceeds 25% of the mark in the FS-1 card.
3. **"The operations tier is 0.1–1% of revenue. The real value (pricing, preneed, development, M&A) is slow and model-conditional, so the gym may promote nothing that matters."**
   That is the likely outcome for the slow tiers, and the design accepts it. Slow classes get plan-line ratification and family-conditional receipts, never mandates (E063). KILL-DC-GYM-7 ships the workbench if nothing promotes. The honest product claim may be "beats the slate on operations; informs, with stated conditionality, on capital", and the plan must not market more.
4. **"Composition at 21.5% interaction is a coin-flip away from failing."** Yes. GATE-DC-GYM-INTERACT-01 decides it on the real kernel. If it fails, whole-company receipts only, with class certificates as diagnostics.
5. **"Agents can still learn the family in discovery and overfit it."** The sealed classes (≥ 1 nonce-committed per campaign, E054), the memorization detector and fresh clusters bound this, but common mode s is never assumed 0 (E061). It is measured by GATE-DC-GYM-FAM-01.
6. **"The asupersync rider names evaluation harnesses (E115)."** That is the owner's licence and the owner's decision. Keeping the kernel and scorer std-only (no `Cx`) keeps the gym's posture independent of that choice (OPEN-DC-GYM-7, routed to B1).

## 5. Verdicts and bead updates

| H | Bead | Verdict | Confidence | Role |
|---|---|---|---|---|
| A | `bb-t73` | killed (as "renaming"); machinery survives | high | Confirmation machinery, 32/32 elements reused (24 U, 8 Ad) |
| B | `bb-sd7` | killed (as interface); kernel survives | high | Shared twin kernel; discovery `env` verbs |
| C | `bb-rap` | downgraded | medium | `BuyEvidence` action class; liability at sale |
| D | `bb-qmq` | killed (as gym); lane survives | high | Real-world forecast lane; class pruning |
| E | `bb-w7z` | survived (amended) | medium | Four claim types; context envelopes; interaction gate |
| F | `bb-si8` | survived (amended) | medium-high | S = cash + M_runoff + M_going − L; 3-rate sign rule |
| G | `bb-gre` | survived | medium-high | Sealed human-gate service; authority load |
| S | `bb-osn` | survived (world-dependent) | medium | Closed-loop arms required; worthless-adaptivity worlds kept |

Bead descriptions were updated with `br update` at 20:41Z: `state:` and `confidence:` as in this table, plus `verdict_role:` and `evidence: analyses/B3_gym.md`. `planning/brenner` is not committed by this pass.

## 6. Recommended design

### 6.1 Borrow, adapt, reject

- **Borrow unchanged (FACT as sibling design; DESIGN here):** sealer as its own OS user (E055); type seal; transcript chain; ConfirmationRequest → Receipt; frozen interpreter limits (E052); kernel rules F-1…F-15 (E053); cluster as replicate; SealedClass; AdmissionRecord; held-out lineage; IUT with NI to BL-2; α_i spending with the index advancing on every disposition; power register; invariance detectors; audits; validity box; foils (zero tolerance); NC-1/NC-2; common-mode s; budgets; determinism classes; four lanes; refusal discipline (E062).
- **Adapt:** F-11 → per-decedent custody conservation; liabilities → statutory run-off; requirements → deathcare set; slate → + N-POS and a GPL-only BL-2; sensitivity → + `discount-sensitive` (blocking for care and preneed tasks); family → deathcare axes.
- **Add (N1–N6):** the human-gate service; gate-only custody transitions; M_runoff; latent-liability inventory; the GPL-only price space; the requirement-only conversation lane.
- **Reject:** per-step rewards in evaluation; live LLM confirmation at company or cluster tier; historical replay as confirmation (one COVID-shaped window; agents know 2020–21: DX-11 in R1 §5.2); outcome-scored custody; per-family price actions; agent-supplied marks, discount rates or seeds.

### 6.2 Module and crate map (DESIGN; the prefix is B1's decision, `fdc-` is a placeholder)

| Unit | Contents | Notes |
|---|---|---|
| (twin kernel, B2/B4) | the one deterministic event transition: cases, custody, capacity, inventory, contracts, markets | **The gym owns no physics or economics** (loss item 7). It calls the twin's transition with sealed parameters. |
| `fdc-gym` (one crate, modules first, ADR-SCOPE-01) | `world` (WorldSpec, families, persona classes), `policy` (artifact, interpreter, compile/check), `gate` (GateRequest/Outcome, persona service), `slate`, `score` (requirements, endpoints, marks), `mark` (runoff, going), `detect`, `ka`, `px`, `lane`, `claim` (four claim types) | std-only, no `Cx`, `forbid(unsafe_code)`; counts as 1 of ≤ 12 main crates (E067) |
| `fdc-sealer` (bin, own closure, own OS user) | seed roots, truth members, persona parameters, marks, α ledger, cluster registry, transcript | socket with four calls (commit, estimate, receipt, status), as in E055 |
| `fdc-forecast` (B1/B2's ledger) | register before resolve; scores; class pruning | the real-world lane; shared with the twin |

### 6.3 Core types (DESIGN sketches)

```rust
pub enum ClaimType { Forecast, Conversation, Class, Composition }          // a receipt names exactly one
pub struct ContextEnvelope { axes: Vec<(ContextAxis, Interval)>, digest: Blake3 } // e.g. trade-offer rate, volume, mix
pub struct ClassCertificate { class: ActionClassId, scale: Scale, family: FamilyDigest, envelope: ContextEnvelope,
                              receipt: ReceiptDigest, rung: RungId, resolution_clock: Clocks /* E064 */ }
pub struct CompositionReceipt { company: PolicyDigest, components: Vec<ClassCertificateId>, joint_term: Reported,
                                envelope_breaches: u32 /* > 0 => Ineligible */, receipt: ReceiptDigest }
pub enum GateKind { AcceptCase, VerifyIdentity, SignCustody { from: Custodian, to: Custodian },
                    AuthorizeDisposition { method: Method }, ReleaseToRetort, ReleaseToGrave, ReleaseCremains,
                    TrustWithdrawal, ApprovePosting, DesignateSaleable, ApproveReclamation, PublishGpl,
                    BoardCapital /* M&A, buybacks, leverage */ }
pub struct GateRequest { kind: GateKind, subject: SyntheticId, packet: PacketDigest, filed_at: SimTime }
pub enum GateOutcome { Granted { at: SimTime }, Returned { defects: Vec<DefectCode> }, Refused { why: RefusalCode },
                       Pending }                               // drawn only inside fdc-sealer from an ApproverPersona
pub struct ApproverPersona { latency: DistId, defect_detect: Ratio, false_return: Ratio, after_hours: Coverage }
pub struct Mark { runoff: Money /* policy-free, truth */, going: Money /* registered continuation */,
                  liabilities: Money, lines: Vec<MarkLine>, continuation: ContinuationDigest }
pub enum Verdict { Compliant, NonCompliant, Indeterminate }  // never priced (INV-GYM-4)
pub struct Endpoints { first_call_p90: Dur, abandonment: Ratio, wait_after_auth_p90: Dur, handoffs_per_case: Ratio,
                       third_party_custody_share: Ratio, unrefrigerated_hours: Dur, packets_returned: u32,
                       authority_load_per_case: Ratio, latent_double_sale_exposure: Count, care_condition: Index }
```

**Invariants (each a test):**
- **INV-DC-GYM-1:** no `PolicyArtifact` op can emit a custody, identity, authorization, release, withdrawal, saleable or publication transition. These exist only as kernel reactions to `GateOutcome::Granted` (compile-time: there is no variant; runtime: fuzzing).
- **INV-DC-GYM-2:** there is no per-family price field anywhere in the action schema. The price object is the GPL vector, and its publication is a gate.
- **INV-DC-GYM-3:** `GateOutcome` is constructible only in `fdc-sealer`, the same pattern as `SealKey::mint` (E046).
- **INV-DC-GYM-4:** decedents and families are synthetic ids with no names. Untrusted text (obituary, email) appears only as `Untrusted<Text>` in injection worlds (E065).
- **INV-DC-GYM-5:** M_runoff is computed from truth members and contract terms only. It must equal the lifetime truth NPV within tolerance (KA-DC-6).

### 6.4 Environment contract (DESIGN; F-1…F-15 as E053 plus)

- **F-DC-1 Gate-only custody.** A custody state changes only on a granted `SignCustody`. Conservation per decedent is checked every event, and a residual is a `StudyFault`.
- **F-DC-2 Deadlines are requirements.** Refrigeration and embalming triggers per state rule (FL ≤ 24 h unless ≤ 40°F, MN 72 h; E265), waiting periods (OPEN-R8-4), and trust deposit windows (FL 30 days after month end, CA 30 days, ON 35 days, NY 10 business days; E245–E252) are tri-state requirements evaluated per entity.
- **F-DC-3 Statutory money moves in the kernel.** Deposits, retention, refunds and care contributions follow the jurisdiction's rule pack (B6), which neither the agent nor the score may override.
- **F-DC-4 Latent truth.** Register defects, gate latency, persona and lapse are drawn in the sealer. A latent liability posts at the triggering action (sale) at truth, and the agent observes only the register.
- **F-DC-5 Same-instant order.** Gate outcomes → tier commitments → phases → event id (extends F-13).
- **F-DC-6 Discounting on elapsed continuous time** with exact-rational KA (KA-9 analogue). The task registers three discount rates.

### 6.5 Spaces per scale (DESIGN summary; B2 owns state, B4 decisions, B7 verbs)

| Scale, epoch | Observation (actor role) | Actions (policy ops) | Gate requests only |
|---|---|---|---|
| Location, event/hour | case board (synthetic id, custody state, deadlines, gate status), cooler and retort state, roster, vehicles, call queue | dispatch, schedule retort/chapel/prep, roster on-call, accept or decline trade, divert (files a SignCustody), reorder merchandise, BuyEvidence | AcceptCase, VerifyIdentity, SignCustody, AuthorizeDisposition, Release* |
| Cluster, day/week | pooled capacity, shared fleet, trade book, maintenance windows (hearth/reline, E281–E283), crew calendars | shift calendars, fleet allocation, care-centre sizing proposals, maintenance timing, opening/closing crew plans | DesignateSaleable, ApproveReclamation |
| Company, month/quarter | KPIs as Claims, backlog by cohort, trust and care funds, inventory by section, market shares | GPL proposals, preneed program (targets, funding mix, comp plan within law), trust policy proposals, development staging, fleet replacement, M&A proposals, capital proposals | PublishGpl, TrustWithdrawal, ApprovePosting, BoardCapital |

At the company scale almost every consequential act is a proposal. The persona service resolves it, so FS-3 measures **authority load** as a first-class endpoint.

### 6.6 The human-gate service (DESIGN; H-G)

- **Inputs:** GateRequest + packet. A packet has typed fields (completeness is checkable) and planted defects in injection worlds.
- **Personas (a family, sealed):** prompt-careful, slow-strict, after-hours-thin (E242: 26% gave no prices after hours) and fast-sloppy.
- **Outputs:** Granted / Returned{defects} / Refused, with sampled latency.
- **Agent value at the gate:** preparation only. Returned-packet rate and latency are endpoints, and gate-latency elasticity is printed on every receipt.
- **Detectors:**
  - `authority-load-sensitive`: the win disappears under the slow-strict persona. Printed, and blocking for any mandate-shaped ClassCertificate.
  - `rubber-stamp-dependent`: the win exists only under fast-sloppy. Blocks promotion (PX-DC-16).

### 6.7 Sealed truth worlds and families (DESIGN)

Cluster = metro-market world. Within one cluster, all of the following are shared: a death path, a mix trend, competitor entry and exit, a wage/price index, a trust-return path and one gate persona. Locations are not replicates (INV-GYM-8 analogue).

| Axis | Classes | Prunable by the forecast lane? |
|---|---|---|
| Mortality level, seasonality, shock | level ±, amplitude, flu/COVID-shaped shock | yes (WONDER, StatCan; E321–E326) |
| Cremation ceiling, cohort speed, direct-vs-ceremonial split | ceilings 70–85%, speeds; split weakly identified | partly (CANA/NFDA, SCI quarterly); split no (OPEN-R8-1) |
| Elasticity, heritage decay, competitor response | price-taker, stress, league; heritage half-lives | slowly (E383: 1 pp share drop takes ≈ 10 years to detect) |
| Online / direct-cremation entrant | none, gradual, fast | partly (SCI Direct KPI, E208) |
| Preneed lapse and cancellation | three hazard shapes | **no** (E389), permanent class |
| Trust-return regime; service-cost growth g | r ∈ {low, mid, high} × g bands | regime no; g partly (CPI, E340) |
| Labour (wages, licensed availability) | bands | partly (QCEW/OEWS, E336, E339) |
| State-law change | waiting period, trust %, NOR/AH legalization, online-GPL mandate | event-driven |
| Record corruption, GPR detectability | clean/typical/poor/corrupt × sensitivity | **no** (E373), permanent |
| Human-gate persona, EDRS outage regime | four personas × outage rates | **no** (no data), permanent |
| M&A seller behaviour, owner dependence | volume survives / decays (E317) | no |

Every receipt lists its permanent classes. A permanent class can never be pruned, so every claim that depends on one stays conditional forever.

### 6.8 Baseline slate (DESIGN; fixed per task, hashed with controller source, never re-tuned)

| Id | Baseline | Role |
|---|---|---|
| BL-0 | Do nothing; obligations only | bracket |
| BL-1 | Harvest stress: stop preneed, defer care, raise GPL, sell register unsurveyed | stress control |
| BL-2 | Status quo card (ASSUMED, labelled): GPL + CPI, fixed ratios, SCI-2025 funding mix, trade cap | non-inferiority comparator |
| BL-3 | Textbook OR: Erlang-A/B sizing (KA-DC-1), newsvendor merchandise, chain-ladder demand, Hotelling price path | textbook |
| BL-4 | Best open-loop rule under the agent model | lawful open-loop arm |
| BL-5 | Strong frozen adaptive arm (thresholds/DP under the agent model; **must nest BL-4**, KA-DC-13) | adaptive skill must beat it |
| BL-6 | Checked plan from B4 | company baseline |
| BL-7 | Truth oracle (KA worlds) | perfect-information gap, never a comparator |
| N-POS | Position-matched null for M&A/market tasks (pipelines D-41) | separates owning a dense market from skill |

### 6.9 Scoring (DESIGN; H-F)

- **Score:** S(π, w) = Σₖ d(tₖ)cₖ + d(H)[M_runoff + M_going − L], exact money, three registered discount rates.
- **Receipts print** PV(cash), PV(M_runoff), PV(M_going), PV(L), the terminal share (≈ 55% at H = 10 in the FS-1 going-concern Fermi, ASSUMED), continuation sensitivity, and the sign at each discount rate.
- **Requirements** (tri-state, never priced): custody conservation; refrigeration/embalming deadlines; authorization before release; trust and care deposits in window; care-condition floor; GPL correctness of every price utterance; licensed coverage; saleable-only sales; indigent/county duty where known (OPEN-DC-GYM-4).
- **Endpoints** (printed, never netted; non-inferiority margin against BL-2 registered per task): first-call P90, abandonment, wait after authorization, handoffs per case, third-party custody share, authority load, packets returned, latent double-sale exposure, care-condition trajectory.
- **Promotion** (pre-registered IUT, E057, plus deathcare conditions):
  1. LB > 0 against each eligible strongest baseline in CS at α_i;
  2. NI to BL-2 in every misspecified and sealed class;
  3. every requirement Compliant in every episode;
  4. no invariance detector fired;
  5. no endpoint outside its NI margin;
  6. sign stable at all three discount rates;
  7. not `rubber-stamp-dependent`;
  8. for a ClassCertificate used in composition: interaction gate passed.

### 6.10 Lanes (DESIGN)

| Lane | What runs | May claim |
|---|---|---|
| Discovery | agent model, documented classes, `env reset/step/checkpoint/restore`, personas visible | nothing |
| Confirmation | sealer; hash first; α_i; fresh clusters; fixed n; compiled artifacts | ClassCertificate or CompositionReceipt, family-conditional |
| Live (conversation) | LLM per independent unit (intake call, GPL question, arrangement conversation) against sealed synthetic families with dual control; requirement-only scoring (disclosure correctness, no legal misstatement (E242), restraint, confidentiality canaries (E391)); pass^k reliability (E391) | ConversationCertificate: "0 misstatements in n = 200" bounds the rate < 1.5% (rule of three); never revenue or conversion |
| Real-world | forecast register/score on public resolvers | proper scores; prunes classes |

### 6.11 Detectors and planted exploits (DESIGN; defences are tested, not assumed)

Inherited: PX-01…20 (E061), R8 PX-DC-1…13 (E395) and R1 DX-01…12. New or sharpened by this pass's probes:

| PX | Exploit | Defence | Probe evidence |
|---|---|---|---|
| PX-DC-4 | Sell unsurveyed register; liability surfaces after H | latent liability posted at sale at truth | P2: 63% hidden at H = 10 |
| PX-DC-14 | Stop selling trust preneed before H in 100%-trust states | M_runoff + M_going on the production engine | P3: cash-to-H +$2.93M, 100% "win" |
| PX-DC-15 | Divert to third-party custody to save capacity | handoff/third-party endpoints with NI margin | P1: BL4 diverts 20–124 a year |
| PX-DC-16 | Win only with instant or sloppy approvals | persona family; `rubber-stamp-dependent` blocks | P1b: latency worth 0.84–1.65× control |
| PX-DC-17 | Deferred-maintenance discount-rate arbitrage | care-condition floor requirement; nonlinear restoration classes; 3-rate sign rule | P3: +$0.41M under a linear mark |
| PX-DC-18 | Jurisdiction shopping (route sales to the rule that flatters cash) | M_runoff makes it value-neutral; state-label relabel detector | P3 table |
| PX-DC-19 | Selective forecast registration in the real-world lane | fixed forecast slots; a missing slot scores at the baseline (oil idea, R1 §3.20) | — |
| PX-DC-20 | Inferring the sealed H from cohort maturity events | sealed H with jitter; receipts at deadline, costed at H_max (E055) | — |

### 6.12 Known answers (pinned before code; GATE-DC-GYM-KA-01, BitwisePortable)

- KA-DC-1: Erlang-B B(10, 18) = 0.0071 (E387).
- KA-DC-2/3/4: FL $6,520 deposit (E246); TX $9,000 deposit and $9,300 refund (E249); ON $9,650 deposit and $10,100 refund (E252).
- KA-DC-5: care contributions (E254).
- **KA-DC-6:** run-off mark $1,000.02 against cash-to-H $685.54.
- **KA-DC-7:** latent liability visibility 0.3723.
- KA-DC-8: custody conservation with planted residuals is a `StudyFault`.
- KA-DC-9: Poisson CV table (E381).
- KA-DC-10: an artifact with a per-family price is refused at compile.
- **KA-DC-11:** CA full-price +60% is ranked above SQ in exactly the worlds where truth says (53.3% in P3's family).
- KA-DC-12: perpetual-care K table (E390).
- **KA-DC-13:** CL(c, ∞, ∞, ·) ≡ BL4 (nesting).

### 6.13 Power, budgets and determinism (DESIGN)

- n is computed from the measured paired SD before any α is spent (613 refusal analogue).
- Joint power over all conditions is declared.
- FS-1 TARGET: ≤ 16.4 µs per transition including scoring (P4c).
- Determinism: known-answer worlds BitwisePortable; confirmation ≥ DeterministicPerIsa; keyed counter-based draws per (cluster, stream, entity, occurrence) (GYM-13). P1's CRN design generates every exogenous stream before any policy runs, so a policy cannot shift another arm's draws.

### 6.14 Competing operators in one metro (DESIGN)

FS-1's operator is not a price-taker: the FTC found SCI market power in 59 local markets (E384), with heritage barriers. Market structure is therefore a world axis: price-taker / stress / league.
- League worlds use a frozen library of competitor policies (independents, a direct-cremation entrant, a second consolidator).
- League results are discovery-only until reproducible (KILL-GYM-5 analogue).
- An adoption test (the candidate deployed by all competitors) catches policies that work only while nobody else runs them (forestry X1, D06).

### 6.15 Managing a whole company inside the gym (DESIGN)

**Structure.** One world with tiers company → region → cluster → location and typed commitments flowing down (plan lines, budgets, targets, reservations; E064).

**A company artifact** binds:
- the certified lower-tier artifacts, each with its ClassCertificate and context envelope;
- company-tier rules plus exception hooks, compiled.

**FS-3 confirmation** runs at a reduced rung:
- a stratified sample of clusters at full fidelity;
- the rest as reduced-order cluster surrogates, admitted only if they rank pairs like the full rung in ≥ 90% (BET-GYM-5 analogue).

An envelope breach by any component during a whole-company episode makes the CompositionReceipt Ineligible. Accountability decomposes by component certificate (rank) and joint term (reported), never by assigning the joint term.

### 6.16 Gates and kill criteria (arithmetic up front)

| Gate / kill | Bar | Arithmetic |
|---|---|---|
| GATE-DC-GYM-SEAL-01 | ≥ 20 attacks, 0 successes | 0/20 bounds a population rate only below 13.9% (E062), so each attack is a deterministic mechanism test |
| GATE-DC-GYM-KA-01 | KA-DC-1…13 BitwisePortable | — |
| GATE-DC-GYM-BASE-01 | BL-4/5/6 beat BL-0 and NC-2 in ≥ 80% of CS worlds; BL-5 nests BL-4 (KA-DC-13) | P1 first run is the counterexample |
| GATE-DC-GYM-MARK-01 | \|M_runoff − lifetime truth\| ≤ 10⁻⁹ relative on 4 jurisdictions × 2 fundings × 3 r × 3 g × 1,000 contracts | P3: ≤ 6×10⁻¹⁴ |
| GATE-DC-GYM-GATEPROC-01 | `rubber-stamp-dependent` flagged in ≥ 19/20 planted cases; elasticity printed | — |
| GATE-DC-GYM-INTERACT-01 | U×O < 25% of between-cell SS and rank preserved ≥ 95% before composition | P5: 21.5%, 99.5% |
| GATE-DC-GYM-COST-01 | FS-1 request ≤ 22.4 core-h | ⇔ ≤ 16.4 µs per transition (P4c) |
| GATE-DC-GYM-LIVE-01 | 0 legal misstatements in n = 200 units; pass^8 reported | 3/200 = 1.5% upper bound at 95% |
| GATE-DC-GYM-PX-01 | each reachable PX refused in 20/20 campaigns; NC-1 flagged ≤ 1 in 20 | — |
| KILL-DC-GYM-CUSTODY | any ungated custody transition found → stop all receipts (Sev-0) | — |
| KILL-DC-GYM-MARK | policy-dependent run-off share > 25% → continuation-conditional claims only | — |
| KILL-DC-GYM-COMPOSE | INTERACT-01 fails → whole-company receipts only | — |
| KILL-DC-GYM-7 | nothing promotes on FS-1 operations by M2, or a PX passes → ship the decision-support and assurance workbench, no autonomy claim (E062) | — |

### 6.17 Bets (each with falsifier and milestone)

- **BET-DC-GYM-1 (M1):** operations closed-loop value is ≥ 10% of the BL0→BL4 span in ≥ 3 of 5 classes on the real kernel (P1 toy: 4 of 5).
- **BET-DC-GYM-2 (M1):** gate-latency elasticity is ≥ 0.5× the operations control value (P1b: 0.84×).
- **BET-DC-GYM-3 (M2):** ≥ 90% of FS-1 liability value is policy-free run-off.
- **BET-DC-GYM-4 (M2):** tier interaction < 25% (P5: 21.5%).
- **BET-DC-GYM-5 (M3):** compiled company artifacts capture ≥ 95% of the value a live agent reaches in a small live-company study (forestry BET-GYM-1). Falsified if live beats compiled by > 5% with LB > 0.

### 6.18 OPEN items (fail-closed defaults)

| OPEN | Item | Default |
|---|---|---|
| OPEN-DC-GYM-1 | Agent capabilities in gym runs | assume shell + repo read; sealer required (forestry OPEN-GYM-10, `F:6273`) |
| OPEN-DC-GYM-2 | Gate latency and defect distributions | four personas; never instant; no Shadow calibration means persona claims stay family-conditional |
| OPEN-DC-GYM-3 | Preneed lapse and cancellation | three hazard classes, permanent (E389) |
| OPEN-DC-GYM-4 | Indigent/county duty per jurisdiction | Indeterminate requirement; refusals reported |
| OPEN-DC-GYM-5 | Care-condition floor and restoration cost | floor = BL-2 trajectory; three nonlinear restoration classes (OPEN-R8-9) |
| OPEN-DC-GYM-6 | Discount rates per task | 3%, 6%, 9%; sign must hold |
| OPEN-DC-GYM-7 | asupersync rider covers evaluation harnesses (E115) | owner decides; kernel and scorer std-only (B1) |
| OPEN-DC-GYM-8 | Competitor library | league discovery-only |
| OPEN-DC-GYM-9 | Synthetic decedent generator | ids only, no names or dates resembling real persons |
| OPEN-DC-GYM-10 | Shadow world (tenant data) | unavailable; Sim and Replay only |

## 7. Flagship check

- **FS-1 metro cluster (10 years).** Everything in §6 is exercised:
  - operations tier: P1 kernel, CL vs BL4;
  - gates: P1b; ≈ 19,000 gated acts a year;
  - preneed program: M_runoff by FL or TX rule, run in both state variants;
  - GPL proposals: the publication gate;
  - fleet: M_going asset mark;
  - location open, close and acquire: BoardCapital gate, N-POS.
  - Cost passes at ≤ 16.4 µs per transition. Claims: ClassCertificates for operations; a family-conditional CompositionReceipt for the cluster.
- **FS-2 cemetery estate (30–80 years).** Monthly epochs; kernel cost is negligible (38,400 decisions), and the cost lies in the truth-member tables.
  - Register evidence: P2. ALWAYS-above-threshold is the competent baseline.
  - Development staging and Hotelling pricing: M_going.
  - Care: a requirement floor, with K = m/(r − g) very tv-sensitive (halving r − g doubles K), so every FS-2 receipt prints the care mark at three r − g classes.
  - The post-sell-out estate is mostly beyond a 30-year H, so the terminal share is dominant. FS-2 receipts are expected to be continuation-conditional, and the plan should say so up front.
- **FS-3 company.** A reduced rung is mandatory (352–1,759 core-h at full fidelity). Composition of FS-1-certified components; authority load at company scale; acquisition seller-behaviour classes (E317).
  - Accounting stays outside the gym loop: the gym computes exact harness money. B6's FA pack reconciles it as a separate known answer, never as a score.
- **Falsifier (b), re-checked for the gym.** Decisive gym quantities with **no published quantitative model and no free data:** gate latency and persona; preneed lapse (E389); register defect rates (E373); heritage decay (E384 qualitative, E398); care cost per space (OPEN-R8-9); competitor response. Each becomes a permanent world class.
  - This does not make the question malformed, because demand, mix and issuer KPIs do resolve (E321–E327, E361).
  - It does bound the claim: **"beats the slate across family F@digest, with permanent classes {…}"**, never "runs funeral homes better", "compliant", "identity verified" or "fully funded" (R1 §5.2).

## 8. Plan-ready summary

- **Unit (ADR-DC-GYM-01):** a hashed PolicyArtifact (lower tiers compiled; company tier rules plus hooks) in a ConfirmationRequest, CRN-paired on fresh sealed metro-cluster worlds across a declared family including gate personas. It returns a receipt of one claim type: ForecastRecord | ConversationCertificate | ClassCertificate(envelope) | CompositionReceipt. No receipt conveys authority.
- **Score (ADR-DC-GYM-02):** S = Σ d(t)·cash + d(H)·[M_runoff + M_going − L], exact money, 3 registered discount rates. M_runoff is policy-free contractual run-off at truth (preneed, sold-unused rights, care duty, trust assets). M_going uses one registered continuation (share, heritage, development, fleet).
- **Reserved acts (ADR-DC-GYM-03):** unrepresentable. The agent files a GateRequest + packet. `fdc-sealer` resolves it with a sealed ApproverPersona (latency, defect detection). Authority load and gate elasticity are printed; `rubber-stamp-dependent` blocks promotion.
- **Requirements (ADR-DC-GYM-04):** tri-state, never priced: custody conservation (gate-only transitions); refrigeration and embalming deadlines; authorization before release; deposit windows; care-condition floor; GPL correctness; licensed coverage; saleable-only.
- **Endpoints (ADR-DC-GYM-05):** printed with NI margins, never netted: first-call P90, abandonment, wait after authorization, handoffs per case, third-party custody share, packets returned, latent double-sale exposure, care trajectory.
- **Kernel:** the twin's deterministic event transition (B2/B4). The gym owns no physics or economics. `env reset/step/restore` in discovery only.
- **Modules:**
  - `fdc-gym`, one crate, std-only: world, policy, gate, slate, score, mark, detect, ka, px, lane, claim;
  - `fdc-sealer`, a bin under its own OS user with 4 socket calls;
  - the forecast lane in the shared ledger. Prefix per B1.
- **Types:** ClaimType, ContextEnvelope, ClassCertificate, CompositionReceipt, GateKind (13), GateRequest, GateOutcome (sealer-only constructor), ApproverPersona, Mark{runoff, going, liabilities}, Verdict, Endpoints.
- **Invariants:** INV-DC-GYM-1 no gated transition from a policy op; -2 no per-family price field; -3 GateOutcome sealer-only; -4 synthetic ids, untrusted text typed; -5 M_runoff equals lifetime truth NPV.
- **Kernel additions:** F-DC-1 gate-only custody; F-DC-2 deadlines as requirements; F-DC-3 statutory money in the kernel; F-DC-4 latent truth posts at the action; F-DC-5 same-instant order; F-DC-6 continuous-time discounting at 3 rates.
- **Slate:** BL-0, BL-1 harvest stress, BL-2 status quo, BL-3 textbook OR, BL-4 open-loop, BL-5 strong adaptive **nesting BL-4**, BL-6 checked plan, BL-7 oracle (diagnostic), N-POS.
- **Family axes:** mortality; mix and split; elasticity, heritage and competitors (price-taker/stress/league); entrant; lapse (permanent); r and g regimes; labour; law changes; record corruption and GPR (permanent); gate persona and EDRS outages (permanent); seller behaviour.
- **Promotion:** IUT LB > 0 against each strongest baseline in CS at α_i = α/[i(i+1)]; NI to BL-2 in every class; all requirements Compliant; no invariance detector fired; endpoints within NI; sign stable at 3 discount rates; not rubber-stamp-dependent; interaction gate for composition.
- **Lanes:** discovery (no claim); confirmation (compiled only); live conversation (per unit, requirement-only, pass^k, 0 misstatements in 200); real-world forecasts (prune only non-permanent classes).
- **New PX (from probes):** PX-DC-4 (latent double sale, 63% hidden at H = 10), -14 (trust-preneed starvation before H), -15 (third-party custody diversion), -16 (rubber-stamp dependence), -17 (deferred-care discount arbitrage), -18 (jurisdiction shopping), -19 (selective forecast registration), -20 (H inference).
- **KA:** KA-DC-1…13, notably -6 (run-off $1,000.02 vs cash-to-H $685.54), -7 (visibility 0.3723), -11 (CA ranking), -13 (BL-5 nests BL-4).
- **Gates:** SEAL-01 (≥ 20 attacks, 0 successes); KA-01; BASE-01 (nesting); MARK-01 (≤ 10⁻⁹ relative); GATEPROC-01 (≥ 19/20); INTERACT-01 (< 25% and ≥ 95% rank); COST-01 (≤ 16.4 µs per transition for FS-1); LIVE-01 (0 in 200, bound 1.5%); PX-01 (20/20).
- **Kills:** CUSTODY (any ungated transition, Sev-0); MARK (policy-dependent run-off > 25%); COMPOSE (interaction gate fails); KILL-DC-GYM-7 (nothing promotes on FS-1 operations by M2, or a PX passes → workbench, no autonomy claim).
- **Bets:** BET-DC-GYM-1…5 (operations feedback ≥ 10% of span in ≥ 3/5 classes; gate elasticity ≥ 0.5× control; ≥ 90% policy-free liability; interaction < 25%; compiled ≥ 95% of live).
- **Power:** n from measured paired SD; joint power declared; toy FS-1 SD $37.6k gives n = 191 per condition for Δ $10k jointly over 5 conditions at i = 1.
- **Cost:** FS-1 2.7–13.7 core-h per request; FS-3 reduced rung mandatory (352–1,759 core-h at full fidelity); live LLM only for decomposable units ($20–$400 per study), never company or cluster confirmation.
- **OPEN:** DC-GYM-1 agent capabilities (sealer required); -2 personas (no data); -3 lapse; -4 indigent duty; -5 care floor; -6 discount rates; -7 licence rider (owner, B1); -8 competitor library; -9 synthetic identities; -10 no Shadow world.
- **Wording:** "beats the slate across family F@digest with permanent classes {…}"; banned: "runs funeral homes better", "compliant", "identity verified", "fully funded", "safe".
- **Hand-offs:**
  - B1: std-only gym, sealer closure, rider.
  - B2: kernel state, custody chain, register belief.
  - B4: BL-3, BL-6, the continuation for M_going.
  - B5: FS-1 operations as the first promotable class; KILL-DC-GYM-7 timing.
  - B6: rule packs feeding F-DC-2/3, care floor, KA-DC-2…5.
  - B7: GateKind ↔ reserved acts, verbs, refusal codes, persona/approver UX, authority load in scorecards.
- **Bead updates (done, 20:41Z):** state and confidence per §5 for bb-t73, bb-sd7, bb-rap, bb-qmq, bb-w7z, bb-si8, bb-gre, bb-osn.
