# Conflict detection and tail-hypothesis screen — run 20261128T192000Z

Inputs: `MOR_CLAIMS.jsonl` (128 claims, fully audited; statements carry auditor corrections), audit records in
`.mor/run-20261128T192000Z/audit/AUD01-AUD06*.jsonl` (read for C001, C015, C060, C092 and C122), `MOR_CASE.md`
(Decision Contract, owner facts, pivotal unknowns, selected E rows). Raw outputs were searched only for flagged
minority or tail positions (none flagged) and do not override the ledger. `planning/brenner` and
`planning/plan_parts` were not read.

Calculations: `python3 -I scratchpad/syn/conflict_checks.py` (session scratchpad; inputs are ledger figures only;
outputs quoted below as K1-K3). The Fermi script `scratchpad/p01_fq_levers.py` was inspected (grep) for the
trade-fill and trust-lever definitions; it was not modified.

## Part 1 — Genuine conflict detection (Prompt 6)

### Method

Compared: 123 claims with truth status (56 VERIFIED, 62 PARTIALLY_SUPPORTED, 5 HYPOTHESIS). The five dispositions
were checked and excluded: C003, C041 and C093 are NON_MATERIAL coverage or framing notes; C062 and C063 are
DUPLICATE summaries whose disposition reasons name the canonical carriers (C044, C045, C051, C054; C064-C091).
Claims were grouped by decision object (substrate and consumption; FA bridge; FrankenSim and matdb; data lane; value
magnitudes; gym scoring and exploits; law and authority; owner values and questions). Within and across groups each
candidate tension was compared on proposition/action, claim type, definitions, scope, horizon, assumptions, value
authority (owner values only from E001-E003; Decision Contract written by the lead and unratified per the C001
audit) and audit status. A conflict record is created only for GENUINE_FACTUAL_CONFLICT, GENUINE_CAUSAL_CONFLICT or
GENUINE_ACTION_TRADEOFF.

### Result

Two genuine conflicts, both GENUINE_ACTION_TRADEOFF with a value pivot. No genuine factual or causal conflict was
found: every apparent factual tension resolves as a scope, assumption, question or semantic difference (table
below), and the audits already folded the factual corrections into single canonical statements.

### D001 — Real-use authority: owner's end-to-end autonomy vs human gates on irreversible and family-facing acts

- **Type:** GENUINE_ACTION_TRADEOFF, conditional. It exists only in the Shadow/Pilot/Real branch of C036. In the
  Sim-only branch it is DIFFERENT_SCOPE (C122: "in Sim the gates are design choices"; C123: for Sim "the owner's
  literal wording is close to accurate").
- **Claim A (owner value):** agents that "manage entire deathcare companies ... and assets/equipment end to end
  autonomously" (E002; C001 PARTIALLY_SUPPORTED, C122(1) VERIFIED).
- **Claim B (agent-authored ethical judgments and a lead-authored criterion):** irreversible identity, custody and
  disposition acts should not be agent-attested in any real use (C112 VERIFIED, EL operator); an agent should not
  close preneed sales on its own in real use (C110 PARTIALLY_SUPPORTED); family-facing execution with no legal
  human reservation should still pass a deathcare-specific gate before real use (C125 VERIFIED); the lead's
  success criterion "human authority wherever identity, custody, disposition, trust money or consumer disclosure is
  at stake" (C122(2), unratified).
- **Aligned fields:** act classes = custody/disposition attestation and release, preneed sale closing, telephone
  price quoting, consented outbound communication, part of trust money; scope = a real deployment with a tenant;
  horizon = the 24-36 month program; assumption = the Decision Contract exclusions (also lead-authored) are lifted
  for that branch.
- **Value authority:** the decision owner (MOR_CASE.md:33). Claim A is owner-stated. Claim B is not owner-stated:
  C110, C112 and C125 are labelled EL-operator ethical judgments; C122(2) is lead text the owner neither stated nor
  ratified. Law does not settle it: no human reservation was found for telephone quoting, deposit computation,
  pricing, purchasing, scheduling or accounting (C122), and custody, authorization and disposition act law is
  unclassifiable on the evidence (C094, C124).
- **Pivotal premise:** the owner's authority model for any real deployment, and whether such a deployment is
  intended within the program (C036). Several of the claims themselves name E002 as the competing value the owner
  must weigh (C110, C112, C122).
- **Cheapest resolving step:** one owner clarification: (i) answer C036; (ii) ratify, narrow or reject C122(2) and
  the ethical gates in C110, C112, C125. No calculation or experiment can resolve a value tradeoff; evidence can only
  narrow the legal side (C124 pack fetches; C128 wording rule).
- **Outcome:** CONDITIONALIZED. Sim branch: no conflict; agents run class-C decisions end to end and obtain class-A
  and class-B acts by typed request (C114, C123). Real branch: unresolved until the owner answers.
- **Decision treatment (robust to both branches, all audited):** keep each gate's basis movable without renaming
  verbs or codes (C115 basis kinds, including OWNER_PREFERENCE and ETHICAL_POLICY); Indeterminate never means
  Compliant (C031, C114(d)); authority-model jobs from C029 (no agent-reachable Real effect, typed refusal or request
  for human-release acts, attribution of what an agent did, no reward for refuse-everything); plan text must not
  call unverified acts "legally reserved" (C128). Do not freeze Real-column defaults as law. C036's audit adds that a
  "yes" answer puts consent artifacts, confidentiality and provenance fields and release attestations into
  first-quarter schemas, so the question should be answered before those schemas freeze.

### D002 — Custody-harm tolerance in the Sim gym: margin 0 vs a positive margin

- **Type:** GENUINE_ACTION_TRADEOFF, value-pivoted, in scope now (Sim confirmation lane).
- **Claim A:** C065(c) (PARTIALLY_SUPPORTED design option): promotion requires the one-sided upper bound of
  delta-hazard(candidate - BL-2) to be at or below a registered non-monetary margin; "a margin of 0 (no increase over
  the status quo) is the default consistent with" loss item 1 (lead-authored, unratified).
- **Claim B:** C092 (VERIFIED value): the margin is a normative tolerance for the decision owner, who has stated
  nothing on it. The C092 audit records the competing value explicitly: "the lead's loss item 1 against the owner's
  'most productive use and money'". C064 (PARTIALLY_SUPPORTED causal) supplies the stake: if hazard is tied to
  agent-controllable load and detection is weak, staffing or load policies can buy score with undetected hazard
  increases.
- **Aligned fields:** same object (one registered margin), same lane, same horizon, same hazard-integral design
  (C065(b)).
- **Pivotal premise:** the owner's harm tolerance. A factual sub-premise was also open and is resolved here: what
  "margin 0" means operationally.
- **Resolving calculation K2 (one-sided upper bound at level alpha; estimate ~ N(true delta, SE)):**

  ```text
  alpha=0.05 (z=1.645): margin 0, true delta 0      -> P(pass) = 0.050
                        margin 0, true delta -1 SE  -> 0.260; -2 SE -> 0.639; -3 SE -> 0.912
                        true delta 0, margin 1 SE   -> 0.260; 2 SE -> 0.639; 2.5 SE -> 0.804; 3 SE -> 0.912
  alpha=0.025 (z=1.960): margin 0, true delta 0     -> 0.025; true delta -2 SE -> 0.516
  ```

  So "margin 0" is not "no increase": for any candidate whose paired hazard difference has sampling variance, it is
  a superiority test on hazard. A candidate with exactly the status-quo hazard passes with probability alpha; only
  candidates that leave the hazard path identical by construction (SE = 0 under CRN) or that reduce hazard by about
  2-3 SE pass reliably. A positive margin expressed in SE units admits hazard-neutral candidates at the rates shown.
  This matches C092's statement that gym power sets the smallest detectable margin. It narrows the parenthetical in
  C065(c); it does not reverse either claim.
- **Cheapest resolving step:** owner value clarification (C092), posed with K2's two readings: (a) margin 0 =
  "demonstrated hazard reduction for any load-changing policy"; (b) a small positive margin registered in units of
  the gym's detectable floor after a power check. Register the answer before any confirmation run (C092 audit).
- **Outcome:** CONDITIONALIZED. Branch (a): staffing, throughput and growth policies that change custody load promote
  only with demonstrated hazard reduction; expect few such promotions. Branch (b): hazard-neutral efficiency policies
  can promote; the planted load-to-hazard foil must still be refused 20/20 (C065 regression test).
- **Decision treatment:** robust actions are the C065 mechanism itself (hazard integral, fixed denominator,
  unmodelled hazard channel = unavailable action), the planted load-to-hazard foil, and the power check the C092
  audit asks for. The choice of margin is not made here. A rule "register the margin in detectable-floor units, or
  state that 0 means demonstrated reduction" is a new recommendation and goes to audit (report: candidate
  recommendations).

### Checked tensions that are not genuine conflicts

| # | Claims | Apparent tension | Classification | Why, and resolving step |
|---|---|---|---|---|
| 1 | C045 vs C052 | Trust levers total $4.2M (3.8%) of central value, yet 1 pp of trust return is $85M, more than any lever | DIFFERENT_QUESTION / DIFFERENT_ASSUMPTION | C052 measures exposure (market beta; independent trustees and in-group RIA decide); C045 measures an agent-addressable edge assumed at 3 bp x 70% capture. K1: L6 matches the L2 central ($20.1M) only at a risk-adjusted edge of 26-47 bp (capture 0.9-0.5), and the script's high case (15 bp x 0.9 = $11.5M) stays below L2. C078 shows a mean-preserving risk increase gains nothing under the unfloored score, so the edge would have to come from fees, tax drag or alpha, none in evidence. Pivot is the edge; C061's evidence purchase (trustee and adviser fees, trust-level tax drag) resolves it. |
| 2 | C065(c) vs C092 | Margin 0 called "no increase" vs margin bounded by detectability | SEMANTIC_AMBIGUITY (factual part of D002) | Resolved by K2 above. |
| 3 | C047 vs C060 | Trade fill ($135k central) listed as a first-class cluster lever vs retort capacity already near-full | DIFFERENT_ASSUMPTION | Script line 206 sets trade fill = 200/500/800 cases x $270/$270/$290 and notes "needs spare retort and demand"; no shift labour is netted. K3: one retort on one shift holds 1,460/yr against 1,430 in-house cremations (30 spare), so trade fill needs a second shift; net of one operator FTE ($59.4k, C048 basis) it is -$5.4k / +$75.6k / +$172.6k. This strengthens C047's negative conclusion (equipment-side levers are tens of $k per cluster). C060 is HYPOTHESIS; no audited claim depends on the gross figure. |
| 4 | C015 (HYPOTHESIS) vs C001 / C038 | Physics precision off the value critical path vs owner's "really leverage and expand on frankensim" | FACT_VS_VALUE | C015 is a belief about value of information; the owner's instruction is a value that governs whether to extend FrankenSim. C038 records acceptance of deathcare card data in principle (owner-stated, within FrankenSim's intake menu, C013). Both hold: extend card data on a parallel lane while the first value loop does not wait on physics precision. Screened as the tail hypothesis below. |
| 5 | C044, C054 (HYPOTHESIS) vs C001 | Single-digit-percent central value vs "unlock massive performance improvements" | FACT_VS_VALUE | The owner states an aim without a threshold; C044 labels "massive = 20-25% of EBITDA" an analyst operationalization. Affects thesis wording only. |
| 6 | C025, C056 vs C001 | Real-world value unmeasurable within the horizon vs the owner's improvement aim | FACT_VS_VALUE / DIFFERENT_SCOPE | C025 bounds what may be claimed (sim-relative, family-conditional); it does not oppose the aim. Partner-run location-level designs (C056) are the stated escape. |
| 7 | C027, C084 vs C035 / C001 | Compiled-policy confirmation vs agents that "manage ... end to end" | SEMANTIC_AMBIGUITY | E002 does not define "manage". C035 is the pivotal owner question; cheapest step is to ask. |
| 8 | C009 vs C001 | "Built on asupersync" as runtime use vs manifest declaration | SEMANTIC_AMBIGUITY | C009's assumption; retire the gate if the owner says manifest-level use suffices. |
| 9 | C033 vs C060 | First loop chosen for known answers (statutory arithmetic, SCI reconciliation, Erlang-B) vs for value (labour rostering, cemetery staging) | DIFFERENT_QUESTION | C033 is about verifiability; C060 (HYPOTHESIS) is about value ranking. They intersect at queueing/capacity pooling. Which criterion leads depends on the unratified loss ordering (C001: trusted loop, item 4, ranked above upside, item 8). Not two incompatible supported actions; no audited claim fixes the wedge. |
| 10 | C006 vs MOR_CASE loss item 4 example | "the model project's open-M0 state" cited as breadth failure vs M0 open on schedule | ONE_UNSUPPORTED (case example) | C006 shows mining's M0 is scheduled for months 0-3; the measured signal is phase ordering. Loss item 4 survives as a lead-authored value; its cited example is not evidence. |
| 11 | C028 vs C036 | Autonomy only in Sim/Replay/Shadow vs open deployment intent | DIFFERENT_ASSUMPTION | C028 is conditional on the lead-authored exclusions; C036 asks whether they hold. |
| 12 | C096 vs C123 | Real autonomy covers at most class B (through licensees) and C vs Sim wording "close to accurate" | DIFFERENT_SCOPE | Real vs Sim. |
| 13 | C118 vs sibling DESIGN (E399; R4 "agents prepare, humans authorize") | No legal or owner basis for class-C approval gates vs a sibling default | FACT_VS_VALUE | No audited claim requires class-C gates; C118 makes autonomy degree the owner's governance choice. |
| 14 | C100 vs C102, C125 | Agent may lawfully quote prices vs refuse-and-route and real-use gates | COMPLEMENTARY | C102 excludes the required GPL price disclosure from refusal; lawful-but-gated is consistent. The Real-use part sits inside D001. |
| 15 | C120 vs C056 | No per-family price randomization vs location-level staggered designs | DIFFERENT_SCOPE | Different randomization unit; C056's own assumption notes R8 rules out location-level randomization for price. |
| 16 | C072 vs C073 | R8 defences price family-facing harm vs requirement-based restriction | COMPLEMENTARY | C073 removes the price channel C072 identifies. |
| 17 | C064 vs C065(a), C114(d) | Zero tolerance blocks every candidate vs Indeterminate-means-refuse | DIFFERENT_QUESTION | Stochastic background harm (pooled slot) vs deterministic per-decedent rule checks (F-5); C065 keeps both. |
| 18 | C112 vs C113 | No agent attestation vs agent holds | COMPLEMENTARY | Delay-only acts allowed, charged a delay cost so hold-everything cannot score (also C029). |
| 19 | C013 vs C014 | No FrankenSim capability at L3/L4 vs deathcare outputs can become ModelledCalibrated | COMPLEMENTARY | FrankenSim's ladder gates FrankenSim's claims; downstream calibration is earned by deathcare's own scored forecasts. |
| 20 | C037 vs loss item 7 | Deathcare obligation sub-ledgers vs "duplicating suite capability" | DIFFERENT_QUESTION | FA lacks the features (C010, C011); KILL-1 is a template rule against a GL, not against sub-ledgers. |
| 21 | C007, C008, C009 | Disjoint pins vs "built on asupersync" | COMPLEMENTARY | Isolation (separate closures or processes) and a runtime-use gate on a named path coexist; forestry's posture is a worked precedent. |
| 22 | C049, C050, C051 | Funding-mix revenue swing vs EBITDA effect | COMPLEMENTARY after audit | C051 removed the "3x largest lever" comparison; all three agree on cohort-NPV scoring. |
| 23 | C021 vs C086 | Truncated score rewards or penalizes preneed sales vs harvest neutralized | COMPLEMENTARY | C021's sign depends on trusting share; C086 neutralizes via liabilities at the action at truth cost. |
| 24 | C053 vs C060 | Perpetual care removed from value levers vs listed as "guarded first, value later" | COMPLEMENTARY | Both treat it as a guard. |
| 25 | C001 vs Decision Contract scope | Canada in model scope vs Canada named only as a data source | SEMANTIC_AMBIGUITY | Owner question (C001 audit decision impact). |

## Part 2 — Tail-hypothesis screen (Prompt 8; at most 1)

Candidates examined: the five HYPOTHESIS claims (C015, C043, C044, C054, C060) and raw outputs searched for flagged
minority, radical or tail positions (none flagged). C043, C044 and C054 are model outputs from one assumption-driven
script path; C060 is a build-order design that depends on them. C015 is the one candidate whose acceptance would
move effort relative to an owner-stated emphasis, so it is the one screened.

### H001 — C015: FrankenSim physics precision is off the value critical path except crematory siting and permit-capped throughput

- **Decision:** ADMIT_FOR_TEST.
- **Mechanism:** at SCI scale, physics-linked annual cost lines (refractory wear about $8.3M if all ~231k cremations
  were in-house; cremation gas about $3-6M at an assumed $1/therm) are on the order of 1% of revenue, while
  commercial flows (preneed production, capex, M&A, buybacks) are one to two orders larger. Physics enters mainly
  through capacity, throughput, emissions permitting and cold-storage integrity, so physics-model precision rarely
  changes the chosen action.
- **Consistency with verified facts:** C016 (VERIFIED: refractory wear $35.95/case, 0.53% of core revenue per
  service), C045 (VERIFIED: cooler and retort-scheduling optimization $24k and $10k per cluster in the model), C047
  (PARTIALLY_SUPPORTED: cooler and retort optimization worth tens of $k per cluster), C012 (VERIFIED: FrankenSim
  carries coolers, refrigeration cycles, a tissue card, refractories; lacks outdoor dispersion, PCDD/F, soil,
  formaldehyde, mercury). K3 above is consistent. The C015 audit adds the defeater it keeps: emissions limits (E268)
  and permit throughput caps (E359) can make physics material for crematory siting and capacity.
- **Asymmetric value:** avoided loss — early-quarter effort spent on physics precision that does not move a value
  decision, at the cost of closing the first trusted loop; option value — the screen also names where physics does
  pay (crematory siting, permit-capped throughput, emissions), which is where FrankenSim and matdb extension earns
  its place. Neither branch implies dropping FrankenSim: the owner's "really leverage and expand" (E002) governs
  whether to extend it, and card data is within FrankenSim's accepted intake (C013, C038).
- **Bounded testing downside:** a desk value-of-information screen using existing FrankenSim carriers and the R7
  ESTIMATE ranges; no build, no sibling-repo change.
- **Disconfirmers:** a decision outside crematory siting and permit-capped throughput where resolving the
  FrankenSim-carried parameters (cooler heat load, retort heat-up and fuel, refractory life, emissions) changes the
  optimal action by more than resolving that decision's commercial parameters (volume, labour floors, trade demand).
- **Next test (C038 step 3):** for retort scheduling, cooler capacity, and emissions permitting or crematory siting,
  compute the expected value of perfect information for the physics parameter block and for the commercial
  parameter block over their stated ranges.
- **Promotion threshold (register before running):** physics EVPI below commercial EVPI in every screened decision
  except crematory siting and permit-capped throughput. Then C015 can be re-audited as an observation and FrankenSim
  work can run as a parallel card-data and oracle lane, not as a first-loop dependency.
- **Retirement threshold:** physics EVPI at or above commercial EVPI in any screened decision other than that
  exception. Then physics precision belongs on the first loop's critical path for that decision.
- **Status:** HYPOTHESIS; not part of the main conclusion.

Rejected for tail treatment: C043, C044, C054 (model outputs; their decision use is thesis wording and evidence
purchases, already carried by C061), C060 (a mainstream build-order hypothesis whose test is calibration of the top
levers, carried in the report as EXPERIMENT_FIRST, not as a tail).

## Appendix — calculation script and output (reproducible)

The script lived in the session scratchpad
(`/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-deathcare/efeb6a55-a7a1-40e3-9e2e-0ea3aab1c158/scratchpad/syn/conflict_checks.py`),
which may be cleared, so its full source is reproduced here. Run with `python3 -I conflict_checks.py`.

```python
from statistics import NormalDist
N = NormalDist()
print("== K1: trust-ALM edge needed for L6 to match other levers (C045 vs C052) ==")
trusts_musd = 8520.0           # $8.52B trusts (C052, E221)
L2_central = 20.1              # L2 central $M (C060; p01 out line 63)
naive_total_central = 110.1    # naive central sum $M (C043)
L6_central = trusts_musd * 0.0003 * 0.7
print(f"L6 central check: 8520 x 3bp x 0.7 = {L6_central:.2f} $M (ledger ~1.8)")
for cap in (0.5, 0.7, 0.9):
    be_L2 = L2_central / (trusts_musd * cap) * 1e4
    be_tot = naive_total_central / (trusts_musd * cap) * 1e4
    print(f"capture {cap:.1f}: edge for L6 = L2 central: {be_L2:5.1f} bp; edge for L6 = whole naive central sum: {be_tot:6.1f} bp")
print(f"script high case: 15 bp x 0.9 = {trusts_musd*0.0015*0.9:.1f} $M (< L2 central {L2_central})")
print("\n== K2: what 'margin 0' means for a one-sided upper bound (C065(c) vs C092) ==")
for alpha in (0.05, 0.025):
    z = N.inv_cdf(1 - alpha)
    print(f"alpha={alpha}: z={z:.3f}")
    for true_delta_in_se in (0.0, -1.0, -2.0, -3.0):
        p = N.cdf((0.0 - true_delta_in_se) - z)   # pass iff estimate + z*SE <= 0
        print(f"   margin 0, true delta = {true_delta_in_se:+.1f} SE -> P(pass) = {p:.3f}")
    for margin_in_se in (1.0, 2.0, 2.5, 3.0):
        p = N.cdf(margin_in_se - z)
        print(f"   margin {margin_in_se:.1f} SE, true delta = 0 -> P(pass) = {p:.3f}")
print("\n== K3: cluster crematory trade fill net of a second shift (C047 vs C060) ==")
inhouse = 1430                  # cluster cremations/yr (C047)
one_shift = 4 * 365             # R7 default 4 cases/day (C047, C048)
operator = 1.3 * 45670          # one operator FTE at 1.3x OEWS mean (C048)
print(f"one retort, one shift: {one_shift}/yr; spare = {one_shift - inhouse} cases")
for cases, contrib in ((200, 270), (500, 270), (800, 290)):
    gross = cases * contrib
    net = gross - operator if cases > (one_shift - inhouse) else gross
    print(f"trade cases {cases} at ${contrib}: gross ${gross/1e3:.1f}k; net after 2nd-shift operator ${net/1e3:.1f}k")
```

```text
== K1 ==
L6 central check: 8520 x 3bp x 0.7 = 1.79 $M (ledger ~1.8)
capture 0.5: edge for L6 = L2 central:  47.2 bp; edge for L6 = whole naive central sum:  258.5 bp
capture 0.7: edge for L6 = L2 central:  33.7 bp; edge for L6 = whole naive central sum:  184.6 bp
capture 0.9: edge for L6 = L2 central:  26.2 bp; edge for L6 = whole naive central sum:  143.6 bp
script high case: 15 bp x 0.9 = 11.5 $M (< L2 central 20.1)
== K2 ==
alpha=0.05: z=1.645
   margin 0, true delta = +0.0 SE -> P(pass) = 0.050
   margin 0, true delta = -1.0 SE -> P(pass) = 0.260
   margin 0, true delta = -2.0 SE -> P(pass) = 0.639
   margin 0, true delta = -3.0 SE -> P(pass) = 0.912
   margin 1.0 SE, true delta = 0 -> P(pass) = 0.260
   margin 2.0 SE, true delta = 0 -> P(pass) = 0.639
   margin 2.5 SE, true delta = 0 -> P(pass) = 0.804
   margin 3.0 SE, true delta = 0 -> P(pass) = 0.912
alpha=0.025: z=1.960
   margin 0, true delta = +0.0 SE -> P(pass) = 0.025
   margin 0, true delta = -1.0 SE -> P(pass) = 0.169
   margin 0, true delta = -2.0 SE -> P(pass) = 0.516
   margin 0, true delta = -3.0 SE -> P(pass) = 0.851
   margin 1.0 SE, true delta = 0 -> P(pass) = 0.169
   margin 2.0 SE, true delta = 0 -> P(pass) = 0.516
   margin 2.5 SE, true delta = 0 -> P(pass) = 0.705
   margin 3.0 SE, true delta = 0 -> P(pass) = 0.851
== K3 ==
one retort, one shift: 1460/yr; spare = 30 cases
trade cases 200 at $270: gross $54.0k; net after 2nd-shift operator $-5.4k
trade cases 500 at $270: gross $135.0k; net after 2nd-shift operator $75.6k
trade cases 800 at $290: gross $232.0k; net after 2nd-shift operator $172.6k
```

Limits of K1-K3: K1 treats the assumed capture shares as given and ignores tax and fee composition, which are not in
evidence. K2 assumes an approximately normal paired estimate; under CRN a candidate whose hazard path is identical
to BL-2 has SE = 0 and passes margin 0 exactly. K3 assumes a second shift needs one full operator FTE and that the
script's $270-290 contribution excludes shift labour (script line 206 nets no labour); part-time staffing or a
second retort would change the net figure. None of K1-K3 is an audited claim.
